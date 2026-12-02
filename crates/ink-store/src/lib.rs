//! 설정 파일 하나에 구역 여러 개: `{ "schemaVersion": 3, "sections": { "<이름>": { "revision": n, "data": {...} } } }`.
//!
//! - 쓰기: 임시 파일 → fsync → 이름 바꾸기(원자적). 반쯤 쓴 파일이 남지 않는다(05 §11-3).
//! - 백업: 열 때와 5분마다 `settings.json.bak` 교대. 새 파일이 이전 백업의 절반 이하로 줄면 백업을 덮지 않는다.
//! - 손상: 원본을 `settings.json.broken-<시각>`으로 보관 → 백업으로 복구 → 그것도 안 되면 첫 실행처럼.
//! - 위치: 실행 파일 옆 `Shookshok.portable`(또는 옛 `screen-ink.portable`)이 있으면 그 옆 `data\`, 아니면 사용자 설정 폴더(R-SET-1).

use ink_app::{LoadOutcome, Loaded, SettingsStore, StoreError, StoreLocation};
use ink_domain::package::{resolve_storage_policy, InstallChannel, StoragePolicy};
use serde_json::{json, Value};
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

static TMP_FILE_SEQ: AtomicU64 = AtomicU64::new(0);
const IO_RETRY_BACKOFF_MS: [u64; 5] = [50, 100, 150, 250, 450];
const PROBE_RETRY_DELAY: Duration = Duration::from_millis(50);

enum ReadError {
    Corrupt(String),
    Io(std::io::Error),
}

struct TempFileGuard(Option<PathBuf>);

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if let Some(p) = self.0.take() {
            let _ = fs::remove_file(p);
        }
    }
}

/// 대상과 같은 폴더에 임시 파일을 배타(`create_new`)로 써 `sync_all` 뒤 원자 교체한다.
pub fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|e| format!("상위 폴더 생성 실패: {e}"))?;
    let pid = std::process::id();
    let mut last_err = None;
    for _ in 0..16 {
        let seq = TMP_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
        let tmp = parent.join(format!(".shookshok-tmp-{pid}-{seq}"));
        match fs::OpenOptions::new().write(true).create_new(true).open(&tmp) {
            Ok(mut f) => {
                let mut guard = TempFileGuard(Some(tmp.clone()));
                f.write_all(bytes).map_err(|e| format!("임시 파일 쓰기 실패: {e}"))?;
                f.sync_all().map_err(|e| format!("임시 파일 동기화 실패: {e}"))?;
                drop(f);
                fs::rename(&tmp, path).map_err(|e| format!("파일 교체 실패: {e}"))?;
                guard.0 = None;
                return Ok(());
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                last_err = Some(e);
                continue;
            }
            Err(e) => return Err(format!("임시 파일 생성 실패: {e}")),
        }
    }
    Err(last_err
        .map(|e| format!("임시 파일 충돌: {e}"))
        .unwrap_or_else(|| "임시 파일 충돌".into()))
}

pub const FILE_NAME: &str = "settings.json";
pub const PORTABLE_MARKER: &str = "Shookshok.portable";
/// 소문자 표기(대소문자 구분 파일 시스템 대비).
pub const PORTABLE_MARKER_LOWER: &str = "shookshok.portable";
/// 이름을 바꾸기 전 표시 파일 — 이것도 포터블로 본다.
pub const LEGACY_PORTABLE_MARKER: &str = "screen-ink.portable";
const BACKUP_EVERY: Duration = Duration::from_secs(5 * 60);

/// 실행 파일 폴더에 포터블 표시 파일(새 이름·옛 이름)이 있는지 확인한다.
pub fn has_portable_marker(exe_dir: &Path) -> bool {
    exe_dir.join(PORTABLE_MARKER).is_file() || exe_dir.join(PORTABLE_MARKER_LOWER).is_file() || exe_dir.join(LEGACY_PORTABLE_MARKER).is_file()
}

/// 설정 폴더와 저장 정책 정하기. `channel`이 MSIX 패키지이면 포터블 표시 파일을 무시한다.
pub fn resolve_dir_for(exe_dir: &Path, user_config: &Path, channel: InstallChannel) -> (PathBuf, StoragePolicy) {
    let policy = resolve_storage_policy(channel, has_portable_marker(exe_dir));
    let dir = if policy.use_portable_dir { exe_dir.join("data") } else { user_config.to_path_buf() };
    (dir, policy)
}

/// 설정 폴더 정하기. `exe_dir` = 실행 파일 폴더, `user_config` = `%APPDATA%\Shookshok` 같은 사용자 폴더.
/// 패키지 모드(`MsixStore`·`MsixDirect`)에서는 `resolve_storage_policy` 규칙에 따라 포터블 표시 파일을 무시한다.
pub fn resolve_dir(exe_dir: &Path, user_config: &Path, channel: InstallChannel) -> (PathBuf, bool) {
    let (dir, policy) = resolve_dir_for(exe_dir, user_config, channel);
    (dir, policy.use_portable_dir)
}

struct WorkerState {
    latest_seq: u64,
    flushed_seq: u64,
    pending: Option<Value>,
    last_error: Option<StoreError>,
    last_backup: Option<Instant>,
    shutdown: bool,
    worker_exited: bool,
}

struct SharedWriter {
    state: Mutex<WorkerState>,
    wake_worker: Condvar,
    wake_flusher: Condvar,
}

struct AsyncWriter {
    shared: Arc<SharedWriter>,
    thread: Option<JoinHandle<()>>,
}

impl AsyncWriter {
    fn spawn(dir: PathBuf, initial_last_backup: Option<Instant>) -> Option<Self> {
        let shared = Arc::new(SharedWriter {
            state: Mutex::new(WorkerState {
                latest_seq: 0,
                flushed_seq: 0,
                pending: None,
                last_error: None,
                last_backup: initial_last_backup,
                shutdown: false,
                worker_exited: false,
            }),
            wake_worker: Condvar::new(),
            wake_flusher: Condvar::new(),
        });
        let worker_shared = Arc::clone(&shared);
        match std::thread::Builder::new()
            .name("shookshok-store".into())
            .spawn(move || worker_loop(dir, worker_shared))
        {
            Ok(thread) => Some(AsyncWriter { shared, thread: Some(thread) }),
            Err(e) => {
                log::warn!("failed to spawn shookshok-store writer, falling back to sync: {e}");
                None
            }
        }
    }

    fn enqueue(&self, snapshot: Value) {
        let mut guard = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.latest_seq += 1;
        guard.pending = Some(snapshot);
        self.shared.wake_worker.notify_one();
    }

    fn sync_last_backup(&self, last_backup: Option<Instant>) {
        let mut guard = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        guard.last_backup = last_backup;
    }

    fn flush(&self) -> Result<(), StoreError> {
        let mut guard = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
        let target = guard.latest_seq;
        while guard.flushed_seq < target && !guard.worker_exited {
            guard = self.shared.wake_flusher.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
        if let Some(err) = guard.last_error.take() {
            return Err(err);
        }
        if guard.flushed_seq < target {
            return Err(StoreError::Io("store worker exited before flush completed".into()));
        }
        Ok(())
    }

    fn shutdown_and_join(&mut self) {
        {
            let mut guard = self.shared.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.shutdown = true;
            self.shared.wake_worker.notify_one();
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

fn write_atomic_in_dir(dir: &Path, value: &Value) -> Result<(), StoreError> {
    let encoded = serde_json::to_string_pretty(value).map_err(|e| StoreError::Io(e.to_string()))?;
    write_bytes_atomic(&dir.join(FILE_NAME), encoded.as_bytes()).map_err(StoreError::Io)
}

fn rotate_backup_in_dir(dir: &Path) -> Option<Instant> {
    let main = dir.join(FILE_NAME);
    let bak = dir.join(format!("{FILE_NAME}.bak"));
    let (Ok(m), b) = (fs::metadata(&main), fs::metadata(&bak)) else { return None };
    if let Ok(b) = b {
        if m.len() * 2 <= b.len() {
            log::warn!("settings backup kept: new {} bytes <= half of backup {} bytes", m.len(), b.len());
            return None;
        }
    }
    if let Err(e) = fs::copy(&main, &bak) {
        log::warn!("settings backup failed: {e}");
    }
    Some(Instant::now())
}

fn worker_loop(dir: PathBuf, shared: Arc<SharedWriter>) {
    struct ExitGuard(Arc<SharedWriter>);
    impl Drop for ExitGuard {
        fn drop(&mut self) {
            let mut guard = self.0.state.lock().unwrap_or_else(|e| e.into_inner());
            guard.worker_exited = true;
            self.0.wake_flusher.notify_all();
        }
    }
    let _exit_guard = ExitGuard(Arc::clone(&shared));

    let mut guard = shared.state.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        while guard.pending.is_none() && !guard.shutdown {
            guard = shared.wake_worker.wait(guard).unwrap_or_else(|e| e.into_inner());
        }
        let Some(snapshot) = guard.pending.take() else {
            return;
        };
        let target_seq = guard.latest_seq;
        let last_backup = guard.last_backup;
        drop(guard);

        let res = write_atomic_in_dir(&dir, &snapshot);
        let new_backup = if res.is_ok() && last_backup.map_or(true, |t| t.elapsed() >= BACKUP_EVERY) {
            rotate_backup_in_dir(&dir)
        } else {
            None
        };

        guard = shared.state.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(at) = new_backup {
            guard.last_backup = Some(at);
        }
        match res {
            Ok(()) => guard.last_error = None,
            Err(e) => {
                log::warn!("async settings store write failed: {e}");
                guard.last_error = Some(e);
            }
        }
        guard.flushed_seq = target_seq;
        shared.wake_flusher.notify_all();
    }
}

pub struct JsonFileStore {
    dir: PathBuf,
    portable: bool,
    read_only: bool,
    external_legacy_artifact: bool,
    file: Value,
    last_backup: Option<Instant>,
    async_writer: Option<AsyncWriter>,
}

impl Drop for JsonFileStore {
    fn drop(&mut self) {
        if let Some(mut writer) = self.async_writer.take() {
            writer.shutdown_and_join();
        }
    }
}

impl JsonFileStore {
    pub fn new(dir: impl Into<PathBuf>, portable: bool) -> Self {
        let dir = dir.into();
        let read_only = !is_writable_dir(&dir);
        JsonFileStore {
            dir,
            portable,
            read_only,
            external_legacy_artifact: false,
            file: json!({ "schemaVersion": 3, "sections": {} }),
            last_backup: None,
            async_writer: None,
        }
    }

    /// 백그라운드 전용 Writer 스레드(`shookshok-store`)를 활성화해 `save_section`을 비차단 병합(Coalescing) 모드로 전환한다.
    pub fn with_async_flush(mut self) -> Self {
        if self.async_writer.is_none() {
            self.async_writer = AsyncWriter::spawn(self.dir.clone(), self.last_backup);
        }
        self
    }

    /// 대기 중이거나 현재 기록 중인 스냅샷이 디스크 및 백업에 완전히 반영될 때까지 대기한다.
    pub fn flush(&mut self) -> Result<(), StoreError> {
        match &self.async_writer {
            Some(writer) => writer.flush(),
            None => Ok(()),
        }
    }

    pub fn with_external_legacy_artifact(mut self, has_artifact: bool) -> Self {
        self.external_legacy_artifact |= has_artifact;
        self
    }

    pub fn path(&self) -> PathBuf {
        self.dir.join(FILE_NAME)
    }

    fn backup_path(&self) -> PathBuf {
        self.dir.join(format!("{FILE_NAME}.bak"))
    }

    fn parse_settings_bytes(bytes: &[u8]) -> Result<Value, String> {
        let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes); // 메모장 BOM
        let v: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if v.get("schemaVersion").is_none() {
            return Err("missing schemaVersion".into());
        }
        Ok(v)
    }

    fn read_classified(path: &Path) -> Result<Option<Value>, ReadError> {
        for (idx, delay_ms) in IO_RETRY_BACKOFF_MS.iter().enumerate() {
            match fs::read(path) {
                Ok(bytes) => {
                    return Self::parse_settings_bytes(&bytes)
                        .map(Some)
                        .map_err(ReadError::Corrupt);
                }
                Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
                Err(e) if idx + 1 < IO_RETRY_BACKOFF_MS.len() => {
                    let _ = e;
                    std::thread::sleep(Duration::from_millis(*delay_ms));
                }
                Err(e) => return Err(ReadError::Io(e)),
            }
        }
        unreachable!("IO_RETRY_BACKOFF_MS non-empty")
    }

    /// 대상 폴더에 `.bak` / `.broken-*` / `settings.pre-*.json` 같은 이전 사용 흔적이 남아 있는지 검사한다.
    pub fn detect_dir_legacy_artifact(dir: &Path) -> bool {
        let Ok(entries) = fs::read_dir(dir) else {
            return false;
        };
        entries.filter_map(Result::ok).any(|entry| {
            let name = entry.file_name();
            let s = name.to_string_lossy();
            s == "settings.json.bak"
                || s.starts_with("settings.json.broken-")
                || (s.starts_with("settings.pre-") && s.ends_with(".json"))
        })
    }

    fn unique_broken_path(&self) -> PathBuf {
        let ts = now_stamp();
        let base = self.dir.join(format!("{FILE_NAME}.broken-{ts}"));
        if !base.exists() {
            return base;
        }
        let seq = TMP_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
        self.dir.join(format!("{FILE_NAME}.broken-{ts}-{seq}"))
    }

    /// 백업 교대 — 새 파일이 이전 백업의 절반 이하로 줄었으면(뭔가 날아감) 덮지 않는다.
    fn rotate_backup(&mut self) {
        if let Some(at) = rotate_backup_in_dir(&self.dir) {
            self.last_backup = Some(at);
            if let Some(writer) = &self.async_writer {
                writer.sync_last_backup(self.last_backup);
            }
        }
    }

    fn write_atomic(&self, value: &Value) -> Result<(), StoreError> {
        write_atomic_in_dir(&self.dir, value)
    }
}

pub fn is_writable_dir(dir: &Path) -> bool {
    for attempt in 0..3 {
        if fs::create_dir_all(dir).is_ok() && probe_writable(dir) {
            return true;
        }
        if attempt < 2 {
            std::thread::sleep(PROBE_RETRY_DELAY);
        }
    }
    false
}

fn probe_writable(dir: &Path) -> bool {
    let pid = std::process::id();
    let seq = TMP_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
    let p = dir.join(format!(".write-test-{pid}-{seq}"));
    let ok = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&p)
        .and_then(|mut f| f.write_all(b"ok"))
        .is_ok();
    let _ = fs::remove_file(&p);
    ok
}

fn now_stamp() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// 업데이트 적용 직전 `settings.json` 사본(`settings.pre-<from>.json`)을 원자적으로 남긴다.
pub fn backup_pre_update(settings_path: &Path, from_version: &str) -> Result<PathBuf, String> {
    if !settings_path.is_file() {
        return Err("설정 파일이 아직 없어 백업을 건너뜁니다".into());
    }
    let dir = settings_path.parent().ok_or_else(|| "설정 폴더를 찾을 수 없어요".to_string())?;
    let clean_ver: String = from_version
        .trim()
        .trim_start_matches(['v', 'V'])
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' })
        .collect();
    let suffix = if clean_ver.is_empty() { "unknown" } else { clean_ver.as_str() };
    let dest = dir.join(format!("settings.pre-{suffix}.json"));
    let bytes = fs::read(settings_path).map_err(|e| format!("설정 백업 읽기 실패: {e}"))?;
    write_bytes_atomic(&dest, &bytes).map_err(|e| format!("설정 백업 저장 실패: {e}"))?;
    Ok(dest)
}

fn newer_schema(file: &Value) -> bool {
    file["schemaVersion"].as_u64().is_some_and(|v| v > u64::from(ink_domain::settings::SCHEMA_VERSION))
}

impl SettingsStore for JsonFileStore {
    fn load(&mut self) -> Loaded {
        let _ = self.flush();
        let main = self.path();
        let bak = self.backup_path();
        let recover_backup = |store: &mut Self| -> Option<Loaded> {
            match Self::read_classified(&bak) {
                Ok(Some(v)) => {
                    store.read_only |= newer_schema(&v);
                    store.file = v.clone();
                    if !store.read_only {
                        let _ = store.write_atomic(&v);
                    }
                    Some(Loaded {
                        file: Some(v),
                        notice: Some("store.notice.recoveredBackup".into()),
                        outcome: LoadOutcome::RecoveredBackup,
                        has_legacy_artifact: true,
                    })
                }
                _ => None,
            }
        };

        match Self::read_classified(&main) {
            Ok(None) => {
                let dir_artifact = Self::detect_dir_legacy_artifact(&self.dir);
                if bak.is_file() {
                    if let Some(recovered) = recover_backup(self) {
                        return recovered;
                    }
                }
                Loaded {
                    file: None,
                    notice: None,
                    outcome: LoadOutcome::NotFound,
                    has_legacy_artifact: self.external_legacy_artifact || dir_artifact,
                }
            }
            Ok(Some(v)) => {
                self.read_only |= newer_schema(&v);
                self.file = v.clone();
                if !self.read_only {
                    self.rotate_backup();
                }
                Loaded {
                    file: Some(v),
                    notice: None,
                    outcome: LoadOutcome::Loaded,
                    has_legacy_artifact: true,
                }
            }
            Err(ReadError::Io(err)) => {
                log::warn!("settings locked/unreadable (preserving file, session read-only): {err}");
                // 일시/외부 잠금 오류에서는 절대 `.broken-*`로 이름을 바꾸지 않고 원본을 보존한 채 읽기 전용으로 둔다.
                self.read_only = true;
                Loaded {
                    file: None,
                    notice: Some("store.notice.ioLocked".into()),
                    outcome: LoadOutcome::IoError,
                    has_legacy_artifact: true,
                }
            }
            Err(ReadError::Corrupt(err)) => {
                log::warn!("settings corrupt: {err}");
                let broken = self.unique_broken_path();
                let kept = fs::rename(&main, &broken).is_ok();
                if let Some(recovered) = recover_backup(self) {
                    return recovered;
                }
                Loaded {
                    file: None,
                    notice: Some(if kept { "store.notice.resetKeptBroken" } else { "store.notice.reset" }.into()),
                    outcome: LoadOutcome::CorruptNoBackup,
                    has_legacy_artifact: true,
                }
            }
        }
    }

    fn save_section(&mut self, name: &str, data: &Value) -> Result<(), StoreError> {
        if self.read_only {
            return Err(StoreError::Io("read-only".into()));
        }
        let mut next = self.file.clone();
        next["schemaVersion"] = json!(3);
        if !next["sections"].is_object() {
            next["sections"] = json!({});
        }
        let revision = next["sections"][name]["revision"].as_u64().unwrap_or(0) + 1;
        next["sections"][name] = json!({ "revision": revision, "data": data });
        if let Some(writer) = &self.async_writer {
            self.file = next.clone();
            writer.enqueue(next);
            return Ok(());
        }
        self.write_atomic(&next)?;
        self.file = next;
        if self.last_backup.map_or(true, |t| t.elapsed() >= BACKUP_EVERY) {
            self.rotate_backup();
        }
        Ok(())
    }

    fn location(&self) -> StoreLocation {
        StoreLocation { path: self.path().to_string_lossy().into_owned(), portable: self.portable, read_only: self.read_only }
    }

    fn flush(&mut self) -> Result<(), StoreError> {
        JsonFileStore::flush(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("screen-ink-store-{name}-{}-{}", std::process::id(), now_stamp()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn 상위_스키마의_원본_바이트와_수정_시각을_보존한다() {
        let dir = temp_dir("future");
        let mut store = JsonFileStore::new(&dir, false);
        let original = br#"{"schemaVersion":4,"future":true}"#;
        fs::write(store.path(), original).unwrap();
        let modified = fs::metadata(store.path()).unwrap().modified().unwrap();
        store.load();
        assert!(store.save_section("history", &json!({})).is_err());
        assert_eq!(fs::read(store.path()).unwrap(), original);
        assert_eq!(fs::metadata(store.path()).unwrap().modified().unwrap(), modified);
        assert!(!store.backup_path().exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn 첫_실행은_파일_없음_저장하면_구역과_revision() {
        let d = temp_dir("first");
        let mut s = JsonFileStore::new(&d, false);
        assert!(s.load().file.is_none());
        s.save_section("settings", &json!({ "values": { "a": 1 } })).unwrap();
        s.save_section("settings", &json!({ "values": { "a": 2 } })).unwrap();
        let v: Value = serde_json::from_slice(&fs::read(s.path()).unwrap()).unwrap();
        assert_eq!(v["schemaVersion"], 3);
        assert_eq!(v["sections"]["settings"]["revision"], 2);
        assert_eq!(v["sections"]["settings"]["data"]["values"]["a"], 2);
        assert!(!d.join("settings.json.tmp").exists(), "임시 파일이 남지 않는다");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn 손상되면_보관하고_백업으로_되살린다() {
        let d = temp_dir("broken");
        let mut s = JsonFileStore::new(&d, false);
        s.save_section("settings", &json!({ "values": { "a": 1 } })).unwrap(); // 첫 저장 때 백업도 생김
        fs::write(s.path(), b"{ not json").unwrap();
        let mut s2 = JsonFileStore::new(&d, false);
        let loaded = s2.load();
        assert_eq!(loaded.file.unwrap()["sections"]["settings"]["data"]["values"]["a"], 1);
        let notice = loaded.notice.unwrap();
        assert_eq!(notice, "store.notice.recoveredBackup");
        assert!(ink_domain::i18n::tr(ink_domain::i18n::Lang::Ko, &notice).contains("백업"));
        assert!(ink_domain::i18n::tr(ink_domain::i18n::Lang::En, &notice).contains("backup"));
        assert!(fs::read_dir(&d).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().starts_with("settings.json.broken-")));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn 백업도_없으면_처음_값으로() {
        let d = temp_dir("nobak");
        fs::write(d.join(FILE_NAME), b"garbage").unwrap();
        let mut s = JsonFileStore::new(&d, false);
        let loaded = s.load();
        assert!(loaded.file.is_none());
        let notice = loaded.notice.unwrap();
        assert_eq!(notice, "store.notice.resetKeptBroken");
        assert!(ink_domain::i18n::tr(ink_domain::i18n::Lang::Ko, &notice).contains("기본값"));
        assert!(ink_domain::i18n::tr(ink_domain::i18n::Lang::En, &notice).contains("defaults"));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn 크게_줄어든_파일은_백업을_덮지_않는다() {
        let d = temp_dir("shrink");
        let mut s = JsonFileStore::new(&d, false);
        let big: Vec<i32> = (0..500).collect();
        s.save_section("settings", &json!({ "big": big })).unwrap();
        let bak_len = fs::metadata(s.backup_path()).unwrap().len();
        s.last_backup = None; // 5분이 지났다고 치고
        s.save_section("settings", &json!({})).unwrap();
        assert_eq!(fs::metadata(s.backup_path()).unwrap().len(), bak_len);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn 포터블_표시_파일이_있으면_실행_파일_옆_data_패키지에서는_무시() {
        let d = temp_dir("portable");
        let user = d.join("user");
        assert_eq!(resolve_dir(&d, &user, InstallChannel::Unpackaged), (user.clone(), false));

        fs::write(d.join(PORTABLE_MARKER), b"").unwrap();
        assert_eq!(resolve_dir(&d, &user, InstallChannel::Unpackaged), (d.join("data"), true));
        // MSIX 패키지 모드에서는 표시 파일이 있어도 무시하고 사용자(가상화) 폴더를 쓴다.
        assert_eq!(resolve_dir(&d, &user, InstallChannel::MsixStore), (user.clone(), false));
        assert_eq!(resolve_dir(&d, &user, InstallChannel::MsixDirect), (user.clone(), false));
        let (_, policy) = resolve_dir_for(&d, &user, InstallChannel::MsixStore);
        assert_eq!(policy.label_ko, "스토어 앱");
        assert_eq!(policy.label(ink_domain::i18n::Lang::En), "Store app");

        // 옛 이름의 표시 파일도 비패키지에서는 포터블, 패키지에서는 무시
        fs::remove_file(d.join(PORTABLE_MARKER)).unwrap();
        fs::write(d.join(LEGACY_PORTABLE_MARKER), b"").unwrap();
        assert_eq!(resolve_dir(&d, &user, InstallChannel::Unpackaged), (d.join("data"), true));
        assert_eq!(resolve_dir(&d, &user, InstallChannel::MsixDirect), (user.clone(), false));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn 업데이트_직전_설정_백업을_원자적으로_남긴다() {
        let d = temp_dir("pre-update");
        let mut s = JsonFileStore::new(&d, false);
        s.save_section("settings", &json!({ "values": { "draw.width": 8 } })).unwrap();
        let backup = backup_pre_update(&s.path(), "v1.0.0").unwrap();
        assert_eq!(backup.file_name().and_then(|n| n.to_str()), Some("settings.pre-1.0.0.json"));
        assert_eq!(fs::read(&backup).unwrap(), fs::read(s.path()).unwrap());
        assert!(!d.join("settings.pre-1.0.0.json.tmp").exists());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn 손상_백업_부재_및_이전_흔적_탐지를_구분한다() {
        // 1) 손상 + 백업 없음 -> CorruptNoBackup + has_legacy_artifact=true
        let d1 = temp_dir("corrupt-nobak");
        fs::write(d1.join(FILE_NAME), b"{broken").unwrap();
        let mut s1 = JsonFileStore::new(&d1, false);
        let l1 = s1.load();
        assert_eq!(l1.outcome, LoadOutcome::CorruptNoBackup);
        assert!(l1.has_legacy_artifact);
        assert!(l1.file.is_none());
        let _ = fs::remove_dir_all(&d1);

        // 2) 본 파일 소실 + .bak만 존재 -> 백업 복구(RecoveredBackup)
        let d2 = temp_dir("only-bak");
        let mut s2_seed = JsonFileStore::new(&d2, false);
        s2_seed.save_section("settings", &json!({ "values": { "draw.width": 9 } })).unwrap();
        fs::remove_file(s2_seed.path()).unwrap();
        let mut s2 = JsonFileStore::new(&d2, false);
        let l2 = s2.load();
        assert_eq!(l2.outcome, LoadOutcome::RecoveredBackup);
        assert!(l2.has_legacy_artifact);
        assert_eq!(l2.file.unwrap()["sections"]["settings"]["data"]["values"]["draw.width"], 9);
        let _ = fs::remove_dir_all(&d2);

        // 3) 본 파일 없음 + pre-update 흔적 또는 외부 Store 흔적 -> NotFound + has_legacy_artifact=true
        let d3 = temp_dir("pre-artifact");
        fs::write(d3.join("settings.pre-1.8.0.json"), b"{}").unwrap();
        let mut s3 = JsonFileStore::new(&d3, false);
        let l3 = s3.load();
        assert_eq!(l3.outcome, LoadOutcome::NotFound);
        assert!(l3.has_legacy_artifact);
        let _ = fs::remove_dir_all(&d3);

        let d4 = temp_dir("ext-artifact");
        let mut s4 = JsonFileStore::new(&d4, false).with_external_legacy_artifact(true);
        let l4 = s4.load();
        assert_eq!(l4.outcome, LoadOutcome::NotFound);
        assert!(l4.has_legacy_artifact);
        let _ = fs::remove_dir_all(&d4);
    }

    #[cfg(windows)]
    #[test]
    fn 배타적으로_잠긴_설정파일은_이름을_바꾸지_않고_io_오류로_보존한다() {
        use std::os::windows::fs::OpenOptionsExt;

        let d = temp_dir("io-locked");
        let mut seed = JsonFileStore::new(&d, false);
        seed.save_section("settings", &json!({ "values": { "draw.width": 7 } })).unwrap();
        let original = fs::read(seed.path()).unwrap();

        // FILE_SHARE_NONE(0)으로 파일을 배타적으로 점유한다.
        let lock_guard = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .share_mode(0)
            .open(seed.path())
            .unwrap();

        let mut store = JsonFileStore::new(&d, false);
        let loaded = store.load();
        assert_eq!(loaded.outcome, LoadOutcome::IoError);
        assert!(loaded.has_legacy_artifact);
        assert!(loaded.file.is_none());
        assert_eq!(loaded.notice.as_deref(), Some("store.notice.ioLocked"));
        assert!(store.location().read_only);
        assert!(store.save_section("settings", &json!({})).is_err());

        // .broken-* 파일이 생성되지 않아야 한다.
        assert!(!fs::read_dir(&d)
            .unwrap()
            .any(|e| e.unwrap().file_name().to_string_lossy().contains(".broken-")));

        drop(lock_guard);
        assert_eq!(fs::read(seed.path()).unwrap(), original);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn 비동기_병합_저장은_연속_갱신을_합쳐_flush와_drop에서_무손실_반영한다() {
        // 1) 연속 다중 구역 저장 병합 + 명시적 flush() 검증
        let d = temp_dir("async-coalesce");
        let path = d.join(FILE_NAME);
        let bak = d.join(format!("{FILE_NAME}.bak"));
        let mut s = JsonFileStore::new(&d, false).with_async_flush();
        assert!(s.load().file.is_none());
        for i in 1..=50 {
            s.save_section("settings", &json!({ "step": i })).unwrap();
            if i % 5 == 0 {
                s.save_section("history", &json!({ "count": i / 5 })).unwrap();
            }
        }
        s.flush().unwrap();

        let v: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(v["schemaVersion"], 3);
        assert_eq!(v["sections"]["settings"]["revision"], 50);
        assert_eq!(v["sections"]["settings"]["data"]["step"], 50);
        assert_eq!(v["sections"]["history"]["revision"], 10);
        assert_eq!(v["sections"]["history"]["data"]["count"], 10);
        assert!(bak.is_file(), "첫 비동기 flush 시 백업 파일도 생성되어야 한다");
        assert!(!fs::read_dir(&d)
            .unwrap()
            .any(|e| e.unwrap().file_name().to_string_lossy().starts_with(".shookshok-tmp-")));

        // 2) 명시적 flush() 없이 Drop만 되어도 마지막 스냅샷이 디스크에 완전히 기록된다
        for i in 51..=75 {
            s.save_section("settings", &json!({ "step": i })).unwrap();
        }
        drop(s);

        let after_drop: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(after_drop["sections"]["settings"]["revision"], 75);
        assert_eq!(after_drop["sections"]["settings"]["data"]["step"], 75);
        assert_eq!(after_drop["sections"]["history"]["revision"], 10);
        let _ = fs::remove_dir_all(&d);

        // 3) 상위 스키마로 read-only 전환된 비동기 저장소는 save_section을 즉시 거부하고 원본을 보존한다
        let d_ro = temp_dir("async-readonly");
        let original = br#"{"schemaVersion":4,"future":true}"#;
        fs::write(d_ro.join(FILE_NAME), original).unwrap();
        let mut ro = JsonFileStore::new(&d_ro, false).with_async_flush();
        ro.load();
        assert!(ro.save_section("settings", &json!({ "a": 1 })).is_err());
        ro.flush().unwrap();
        assert_eq!(fs::read(d_ro.join(FILE_NAME)).unwrap(), original);
        drop(ro);
        let _ = fs::remove_dir_all(&d_ro);
    }
}
