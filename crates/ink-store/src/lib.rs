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
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub mod worker;
pub use worker::{StoreHandle, StoreWorker};

static TMP_FILE_SEQ: AtomicU64 = AtomicU64::new(0);
const RENAME_BACKOFF_MS: [u64; 5] = [10, 20, 30, 40, 50];
/// 시작 읽기 일시 I/O 오류 재시도 간격(합계 0.55초 — 백신 검사·동기화 도구가 잠시 잡는 경우를 넘긴다).
/// 재시도는 이 한 층뿐이다(`read`는 한 번만 읽는다). 더 길게 잠기면 백업으로 읽기 전용 시작 뒤 워커가 다시 읽는다.
const READ_IO_BACKOFF_MS: [u64; 4] = [50, 100, 150, 250];
/// 쓰기 가능 검사 재시도 간격(폴더가 막 만들어지거나 백신이 잠시 잡는 경우).
const PROBE_RETRY_DELAY: Duration = Duration::from_millis(50);
/// 시작 읽기가 I/O 오류로 끝나 읽기 전용으로 시작했을 때의 알림(권한 없음과 구분).
pub const NOTICE_READ_IO: &str = ink_app::STORE_NOTICE_READ_IO;

struct TempFileGuard(Option<PathBuf>);

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        if let Some(p) = self.0.take() {
            let _ = fs::remove_file(p);
        }
    }
}

fn is_retryable_rename_error(e: &std::io::Error) -> bool {
    if matches!(
        e.kind(),
        std::io::ErrorKind::PermissionDenied
            | std::io::ErrorKind::WouldBlock
            | std::io::ErrorKind::Interrupted
    ) {
        return true;
    }
    #[cfg(windows)]
    if matches!(e.raw_os_error(), Some(5 | 32 | 33)) {
        // ERROR_ACCESS_DENIED(5), ERROR_SHARING_VIOLATION(32), ERROR_LOCK_VIOLATION(33)
        return true;
    }
    false
}

fn rename_with_retry_fn<F>(delays_ms: &[u64], mut rename_op: F) -> std::io::Result<()>
where
    F: FnMut(usize) -> std::io::Result<()>,
{
    for attempt in 0..=delays_ms.len() {
        match rename_op(attempt) {
            Ok(()) => return Ok(()),
            Err(e) if attempt < delays_ms.len() && is_retryable_rename_error(&e) => {
                let ms = delays_ms[attempt];
                if ms > 0 {
                    std::thread::sleep(Duration::from_millis(ms));
                }
            }
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}

fn rename_with_retry(from: &Path, to: &Path) -> std::io::Result<()> {
    rename_with_retry_fn(&RENAME_BACKOFF_MS, |_| fs::rename(from, to))
}

/// 대상과 같은 폴더에 임시 파일을 배타(`create_new`)로 써 `sync_all` 뒤 원자 교체한다.
pub fn write_bytes_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    ink_app::lock_guard::assert_no_ink_lock("ink_store::write_bytes_atomic");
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
                rename_with_retry(&tmp, path).map_err(|e| format!("파일 교체 실패: {e}"))?;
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

#[derive(Debug)]
pub enum ReadError {
    Corrupt(String),
    Io(std::io::Error),
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Corrupt(msg) => write!(f, "corrupt settings: {msg}"),
            Self::Io(err) => write!(f, "io error: {err}"),
        }
    }
}

pub struct JsonFileStore {
    dir: PathBuf,
    portable: bool,
    read_only: bool,
    /// 바깥(Store 가상 폴더 등)에서 찾은 이전 사용 흔적 — 본 파일이 없어도 처음 설치로 보지 않는다.
    external_legacy_artifact: bool,
    file: Value,
    last_backup: Option<Instant>,
    /// 시작 읽기가 I/O 오류여서 백업(또는 빈 값)으로 읽기 전용 시작 — 원본을 다시 읽으면 회복한다.
    io_fallback: bool,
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
            io_fallback: false,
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

    /// 아직 없는 손상 사본 이름. 같은 초에 다른 실행이 남긴 사본이 있어도 덮지 않게 프로세스 번호·순번을 붙여 비어 있는 것을 찾는다.
    fn unique_broken_path(&self) -> PathBuf {
        let ts = now_stamp();
        let base = self.dir.join(format!("{FILE_NAME}.broken-{ts}"));
        if !base.exists() {
            return base;
        }
        let pid = std::process::id();
        loop {
            let seq = TMP_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
            let cand = self.dir.join(format!("{FILE_NAME}.broken-{ts}-{pid}-{seq}"));
            if !cand.exists() {
                return cand;
            }
        }
    }

    /// 깨진 설정 파일을 읽은 실행에서는 다음 백업 교대를 한 주기 미룬다(곧 이어질 기본값 저장이 정상 백업을 덮지 않게).
    fn hold_backup(&mut self) {
        self.last_backup = Some(Instant::now());
    }

    /// 백업에서 되살린다. 손상·소실된 원본 자리에 백업 내용을 다시 쓴다(읽기 전용이면 메모리만).
    fn recover_from_backup<F>(&mut self, reader: &mut F) -> Option<Loaded>
    where
        F: FnMut(&Path) -> Result<Option<Value>, ReadError>,
    {
        match reader(&self.backup_path()) {
            Ok(Some(v)) => {
                self.read_only |= newer_schema(&v);
                self.file = v.clone();
                if !self.read_only {
                    let _ = self.write_atomic(&v);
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
    }

    pub fn read(path: &Path) -> Result<Option<Value>, ReadError> {
        match fs::read(path) {
            Ok(bytes) => {
                let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes); // 메모장 BOM
                let v: Value = serde_json::from_slice(bytes).map_err(|e| ReadError::Corrupt(e.to_string()))?;
                if !v.is_object() || v.get("schemaVersion").is_none() {
                    return Err(ReadError::Corrupt("missing schemaVersion".into()));
                }
                Ok(Some(v))
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(ReadError::Io(e)),
        }
    }

    fn load_with_reader<F>(&mut self, mut reader: F) -> Loaded
    where
        F: FnMut(&Path) -> Result<Option<Value>, ReadError>,
    {
        let main = self.path();
        let mut res = reader(&main);
        if matches!(res, Err(ReadError::Io(_))) {
            for &ms in &READ_IO_BACKOFF_MS {
                std::thread::sleep(Duration::from_millis(ms));
                res = reader(&main);
                if !matches!(res, Err(ReadError::Io(_))) {
                    break;
                }
            }
        }
        match res {
            Ok(None) => {
                let dir_artifact = Self::detect_dir_legacy_artifact(&self.dir);
                if self.backup_path().is_file() {
                    if let Some(recovered) = self.recover_from_backup(&mut reader) {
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
                let malformed = !self.read_only && ink_domain::settings::settings_section_malformed(&v);
                if malformed {
                    // 설정 구역 모양이 깨져 서비스가 기본값으로 시작한다 — 다음 저장이 덮기 전에 원본 사본을 남기고,
                    // 깨진 파일로 정상 백업을 덮지 않게 이번 백업 교대는 건너뛴다.
                    self.keep_broken_copy(&main);
                    self.hold_backup();
                }
                self.file = v.clone();
                if !self.read_only && !malformed {
                    self.rotate_backup();
                }
                Loaded { file: Some(v), notice: None, outcome: LoadOutcome::Loaded, has_legacy_artifact: true }
            }
            Err(ReadError::Io(err)) => {
                // 일시/권한 I/O 오류는 파일 손상이 아니므로 .broken-* 이동·기본값 초기화를 하지 않는다.
                // 이번 실행은 읽기 전용으로 두고 백업 값으로 시작한다(처음 값으로 OS 설정을 덮지 않게).
                // 워커가 원본을 다시 읽어 보다가 성공하면 쓰기 가능으로 돌아온다.
                log::warn!("settings io error (keeping original file, read-only fallback): {err}");
                self.read_only = true;
                self.io_fallback = true;
                let notice = Some(NOTICE_READ_IO.to_string());
                let file = match reader(&self.backup_path()) {
                    Ok(Some(v)) => {
                        self.file = v.clone();
                        Some(v)
                    }
                    _ => None,
                };
                Loaded { file, notice, outcome: LoadOutcome::IoError, has_legacy_artifact: true }
            }
            Err(ReadError::Corrupt(err)) => {
                log::warn!("settings corrupt: {err}");
                let broken = self.unique_broken_path();
                let kept = rename_with_retry(&main, &broken).is_ok();
                if let Some(recovered) = self.recover_from_backup(&mut reader) {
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

    /// 원본은 그대로 두고 `settings.json.broken-<시각>` 사본을 남긴다.
    fn keep_broken_copy(&self, main: &Path) {
        let broken = self.unique_broken_path();
        match fs::read(main).map_err(|e| e.to_string()).and_then(|bytes| write_bytes_atomic(&broken, &bytes)) {
            Ok(()) => log::warn!("settings section malformed; kept copy {}", broken.display()),
            Err(e) => log::warn!("settings broken copy failed: {e}"),
        }
    }

    /// I/O 오류로 읽기 전용 시작한 뒤 원본을 다시 읽어 본다. 읽히면 쓰기 가능 여부를 다시 정하고 파일을 돌려준다.
    fn retry_load_with_reader<F>(&mut self, mut reader: F) -> Option<Loaded>
    where
        F: FnMut(&Path) -> Result<Option<Value>, ReadError>,
    {
        if !self.io_fallback {
            return None;
        }
        match reader(&self.path()) {
            Err(ReadError::Io(_)) => None,
            Err(ReadError::Corrupt(err)) => {
                // 이제 읽히지만 손상됨 — 이번 실행에서는 손대지 않고 읽기 전용을 유지한다(다음 시작 때 손상 복구 경로).
                log::warn!("settings recovered read is corrupt, staying read-only: {err}");
                self.io_fallback = false;
                None
            }
            Ok(found) => {
                self.io_fallback = false;
                let newer = found.as_ref().is_some_and(newer_schema);
                self.read_only = newer || !is_writable_dir(&self.dir);
                if self.read_only {
                    log::warn!("settings recovered read but folder stays read-only");
                    return None;
                }
                if let Some(v) = &found {
                    self.file = v.clone();
                    if ink_domain::settings::settings_section_malformed(v) {
                        // 시작 로드와 같이, 회복 뒤 다시 저장이 깨진 설정 구역을 덮기 전에 원본 사본을 남기고 백업은 그대로 둔다.
                        self.keep_broken_copy(&self.path());
                        self.hold_backup();
                    } else {
                        self.rotate_backup();
                    }
                }
                log::info!("settings io error recovered; store writable again");
                let outcome = if found.is_some() { LoadOutcome::Loaded } else { LoadOutcome::NotFound };
                Some(Loaded { file: found, notice: None, outcome, has_legacy_artifact: true })
            }
        }
    }

    /// 백업 교대 — 새 파일이 이전 백업의 절반 이하로 줄었으면(뭔가 날아감) 덮지 않는다.
    fn rotate_backup(&mut self) {
        let main = self.path();
        let bak = self.backup_path();
        let (Ok(m), b) = (fs::metadata(&main), fs::metadata(&bak)) else { return };
        if let Ok(b) = b {
            if m.len() * 2 <= b.len() {
                log::warn!("settings backup kept: new {} bytes <= half of backup {} bytes", m.len(), b.len());
                return;
            }
        }
        match fs::read(&main).map_err(|e| e.to_string()).and_then(|bytes| write_bytes_atomic(&bak, &bytes)) {
            Ok(()) => {
                self.last_backup = Some(Instant::now());
            }
            Err(e) => {
                log::warn!("settings backup failed: {e}");
            }
        }
    }

    fn write_atomic(&self, value: &Value) -> Result<(), StoreError> {
        let encoded = serde_json::to_string_pretty(value).map_err(|e| StoreError::Io(e.to_string()))?;
        write_bytes_atomic(&self.path(), encoded.as_bytes()).map_err(StoreError::Io)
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
    for _ in 0..8 {
        let seq = TMP_FILE_SEQ.fetch_add(1, Ordering::Relaxed);
        let p = dir.join(format!(".shookshok-probe-{pid}-{seq}"));
        match fs::OpenOptions::new().write(true).create_new(true).open(&p) {
            Ok(mut f) => {
                let ok = f.write_all(b"ok").is_ok();
                drop(f);
                let _ = fs::remove_file(&p);
                return ok;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return false,
        }
    }
    false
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
        self.load_with_reader(Self::read)
    }

    fn save_section(&mut self, name: &str, data: &Value) -> Result<(), StoreError> {
        ink_app::lock_guard::assert_no_ink_lock("JsonFileStore::save_section");
        if self.read_only {
            return Err(StoreError::Io("read-only".into()));
        }
        // 설정 구역이 아직 없는 파일에 창 배치·범위 기록만 먼저 쓰지 않는다 — 그런 파일은 다음 실행에서 '설정 아님'으로
        // 읽혀 손상 처리되고 새 사용자에게 시작 마법사가 뜨지 않는다. 저장 워커는 이 쓰기를 밀어 두었다가
        // 설정 구역 쓰기가 성공한 뒤 다시 쓴다.
        if name != "settings" && !self.file["sections"]["settings"].is_object() {
            return Err(StoreError::Io("settings section not written yet".into()));
        }
        let mut next = self.file.clone();
        next["schemaVersion"] = json!(3);
        if !next["sections"].is_object() {
            next["sections"] = json!({});
        }
        let revision = next["sections"][name]["revision"].as_u64().unwrap_or(0) + 1;
        next["sections"][name] = json!({ "revision": revision, "data": data });
        self.write_atomic(&next)?;
        self.file = next;
        if self.last_backup.map_or(true, |t| t.elapsed() >= BACKUP_EVERY) {
            self.rotate_backup();
        }
        Ok(())
    }

    fn recovering(&self) -> bool {
        self.io_fallback
    }

    fn retry_load(&mut self) -> Option<Loaded> {
        self.retry_load_with_reader(Self::read)
    }

    fn location(&self) -> StoreLocation {
        StoreLocation { path: self.path().to_string_lossy().into_owned(), portable: self.portable, read_only: self.read_only }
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

        // 5) 아무 흔적 없음 -> 진짜 처음 설치
        let d5 = temp_dir("fresh");
        let l5 = JsonFileStore::new(&d5, false).load();
        assert_eq!(l5.outcome, LoadOutcome::NotFound);
        assert!(!l5.has_legacy_artifact);
        let _ = fs::remove_dir_all(&d5);
    }

    #[cfg(windows)]
    #[test]
    fn 배타적으로_잠긴_설정파일은_이름을_바꾸지_않고_io_오류로_보존한다() {
        use std::os::windows::fs::OpenOptionsExt;

        let d = temp_dir("io-locked");
        let mut seed = JsonFileStore::new(&d, false);
        seed.save_section("settings", &json!({ "values": { "draw.width": 7 } })).unwrap();
        let original = fs::read(seed.path()).unwrap();
        let backup: Value = serde_json::from_slice(&fs::read(seed.backup_path()).unwrap()).unwrap();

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
        assert_eq!(loaded.file, Some(backup), "잠긴 동안은 백업 값으로 시작한다");
        assert_eq!(loaded.notice.as_deref(), Some(NOTICE_READ_IO));
        assert!(store.location().read_only);
        assert!(store.recovering());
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
    fn rename_일시_오류는_백오프_재시도로_성공하고_초과_시_실패한다() {
        let mut attempts = 0usize;
        let ok = rename_with_retry_fn(&[0, 0, 0, 0, 0], |_| {
            attempts += 1;
            if attempts <= 2 {
                Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied))
            } else {
                Ok(())
            }
        });
        assert!(ok.is_ok());
        assert_eq!(attempts, 3);

        let mut fail_attempts = 0usize;
        let err = rename_with_retry_fn(&[0, 0, 0, 0, 0], |_| {
            fail_attempts += 1;
            Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied))
        });
        assert!(err.is_err());
        assert_eq!(fail_attempts, 6);
    }

    #[test]
    fn 일시_io_오류는_손상_초기화하지_않고_지속_io_오류도_원본을_보존한다() {
        let d = temp_dir("io-err");
        let path = d.join(FILE_NAME);
        let original = br#"{"schemaVersion":3,"sections":{"settings":{"revision":1,"data":{"values":{"draw.width":9}}}}}"#;
        fs::write(&path, original).unwrap();

        // 1회 일시 PermissionDenied 뒤 성공 → 정상 로드, broken 파일 없음
        let mut calls = 0usize;
        let mut s1 = JsonFileStore::new(&d, false);
        let loaded = s1.load_with_reader(|p| {
            calls += 1;
            if calls == 1 {
                Err(ReadError::Io(std::io::Error::from(std::io::ErrorKind::PermissionDenied)))
            } else {
                JsonFileStore::read(p)
            }
        });
        assert_eq!(loaded.file.unwrap()["sections"]["settings"]["data"]["values"]["draw.width"], 9);
        assert!(loaded.notice.is_none());
        assert!(!s1.read_only);
        assert!(!fs::read_dir(&d).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().contains(".broken-")));

        // 지속 PermissionDenied → broken 이동/초기화 없이 read_only 전환 및 원본 보존
        let mut s2 = JsonFileStore::new(&d, false);
        let loaded2 = s2.load_with_reader(|_| Err(ReadError::Io(std::io::Error::from(std::io::ErrorKind::PermissionDenied))));
        assert!(s2.read_only);
        assert_eq!(fs::read(&path).unwrap(), original);
        assert!(!fs::read_dir(&d).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().contains(".broken-")));
        assert_eq!(loaded2.notice.as_deref(), Some(NOTICE_READ_IO), "권한 없음과 다른 I/O 알림");
        assert!(s2.recovering());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn 수백_ms_이어지는_일시_io_오류도_재시도로_정상_로드한다() {
        let d = temp_dir("io-err-long");
        let original = br#"{"schemaVersion":3,"sections":{"settings":{"revision":1,"data":{"values":{"draw.width":11}}}}}"#;
        fs::write(d.join(FILE_NAME), original).unwrap();
        let start = Instant::now();
        let mut s = JsonFileStore::new(&d, false);
        let loaded = s.load_with_reader(|p| {
            if start.elapsed() < Duration::from_millis(300) {
                Err(ReadError::Io(std::io::Error::from(std::io::ErrorKind::PermissionDenied)))
            } else {
                JsonFileStore::read(p)
            }
        });
        assert_eq!(loaded.file.unwrap()["sections"]["settings"]["data"]["values"]["draw.width"], 11);
        assert!(loaded.notice.is_none());
        assert!(!s.read_only && !s.recovering());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn io_오류로_읽기_전용_시작한_뒤_원본이_읽히면_쓰기_가능으로_회복한다() {
        let d = temp_dir("io-recover");
        let original = br#"{"schemaVersion":3,"sections":{"settings":{"revision":1,"data":{"values":{"draw.width":12}}}}}"#;
        fs::write(d.join(FILE_NAME), original).unwrap();
        let mut s = JsonFileStore::new(&d, false);
        let loaded = s.load_with_reader(|_| Err(ReadError::Io(std::io::Error::from(std::io::ErrorKind::PermissionDenied))));
        assert!(loaded.file.is_none() && s.read_only && s.recovering());
        assert!(s.save_section("settings", &json!({})).is_err(), "회복 전에는 쓰지 않는다");

        // 아직 잠겨 있으면 그대로
        assert!(s.retry_load_with_reader(|_| Err(ReadError::Io(std::io::Error::from(std::io::ErrorKind::PermissionDenied)))).is_none());
        assert!(s.recovering());
        // 풀리면 원본을 돌려주고 쓰기 가능
        let back = s.retry_load().expect("회복");
        assert_eq!(back.file.unwrap()["sections"]["settings"]["data"]["values"]["draw.width"], 12);
        assert!(!s.read_only && !s.recovering());
        s.save_section("history", &json!({ "entries": [] })).unwrap();
        let v: Value = serde_json::from_slice(&fs::read(s.path()).unwrap()).unwrap();
        assert_eq!(v["sections"]["settings"]["data"]["values"]["draw.width"], 12, "원본 다른 구역은 그대로");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn 설정_구역_모양이_깨졌으면_덮기_전에_broken_사본을_남긴다() {
        let d = temp_dir("malformed-values");
        let original = br#"{"schemaVersion":3,"sections":{"settings":{"revision":3,"data":{"values":[1,2,3],"shortcuts":{"region":"F1"}}}}}"#;
        fs::write(d.join(FILE_NAME), original).unwrap();
        let mut s = JsonFileStore::new(&d, false);
        let loaded = s.load();
        assert!(loaded.file.is_some());
        let copies: Vec<PathBuf> = fs::read_dir(&d)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("settings.json.broken-"))
            .collect();
        assert_eq!(copies.len(), 1, "깨진 설정 사본 하나");
        assert_eq!(fs::read(&copies[0]).unwrap(), original);
        assert_eq!(fs::read(s.path()).unwrap(), original, "원본은 그대로(이름 바꾸기 아님)");

        // 정상 파일은 사본을 만들지 않는다
        let d2 = temp_dir("wellformed-values");
        fs::write(d2.join(FILE_NAME), br#"{"schemaVersion":3,"sections":{"settings":{"revision":1,"data":{"values":{},"shortcuts":{}}}}}"#).unwrap();
        let _ = JsonFileStore::new(&d2, false).load();
        assert!(!fs::read_dir(&d2).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().contains(".broken-")));
        let _ = fs::remove_dir_all(&d);
        let _ = fs::remove_dir_all(&d2);
    }

    #[test]
    fn 백업_교대_실패_시_last_backup을_갱신하지_않는다() {
        let d = temp_dir("backup-fail");
        let mut s = JsonFileStore::new(&d, false);
        s.save_section("settings", &json!({ "values": { "a": 1 } })).unwrap();
        // backup_path 위치에 디렉터리를 만들어 쓰기를 실패하게 만든다
        let _ = fs::remove_file(s.backup_path());
        fs::create_dir_all(s.backup_path()).unwrap();
        s.last_backup = None;
        s.rotate_backup();
        assert!(s.last_backup.is_none());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    #[should_panic(expected = "Ink::lock()")]
    fn 잠금_보유_중_write_bytes_atomic_호출을_차단한다() {
        let d = temp_dir("lock-guard-atomic");
        let _guard = ink_app::lock_guard::InkLockScope::enter();
        let _ = write_bytes_atomic(&d.join("a.json"), b"{}");
    }

    fn io_err() -> ReadError {
        ReadError::Io(std::io::Error::from(std::io::ErrorKind::PermissionDenied))
    }

    #[test]
    fn 잠긴_원본은_백업으로_읽고_io_오류로_표시한다() {
        let d = temp_dir("locked-reads-bak");
        let mut seed = JsonFileStore::new(&d, false);
        seed.save_section("settings", &json!({ "values": { "telemetry.enabled": false, "general.autostart": false } })).unwrap();
        // 백업은 첫 저장 때 값으로 두고 원본만 바꾼다.
        seed.last_backup = Some(Instant::now());
        seed.save_section("settings", &json!({ "values": { "telemetry.enabled": false, "general.autostart": false, "draw.width": 9 } }))
            .unwrap();
        let main = seed.path();
        let original = fs::read(&main).unwrap();
        let bak: Value = serde_json::from_slice(&fs::read(seed.backup_path()).unwrap()).unwrap();

        let mut s = JsonFileStore::new(&d, false);
        let loaded = s.load_with_reader(|p| if p == main.as_path() { Err(io_err()) } else { JsonFileStore::read(p) });
        assert_eq!(loaded.outcome, LoadOutcome::IoError);
        assert!(loaded.has_legacy_artifact, "잠김은 처음 설치가 아니다");
        assert_eq!(loaded.file, Some(bak), "처음 값이 아니라 백업 값으로 시작한다(끈 설정이 켜진 값으로 바뀌지 않게)");
        assert_eq!(loaded.notice.as_deref(), Some(NOTICE_READ_IO));
        assert!(s.read_only && s.recovering());
        assert!(s.save_section("settings", &json!({})).is_err(), "잠긴 동안은 쓰지 않는다");
        assert_eq!(fs::read(&main).unwrap(), original, "원본은 그대로");

        // 백업도 못 읽으면 파일 없이 시작하지만 여전히 처음 설치로 보지 않는다.
        let mut s2 = JsonFileStore::new(&d, false);
        let l2 = s2.load_with_reader(|_| Err(io_err()));
        assert_eq!(l2.outcome, LoadOutcome::IoError);
        assert!(l2.file.is_none() && l2.has_legacy_artifact);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn 설정_구역이_없으면_다른_구역은_쓰지_않는다() {
        let d = temp_dir("no-settings-section");
        let mut s = JsonFileStore::new(&d, false);
        assert!(s.load().file.is_none());
        assert!(s.save_section("window", &json!({ "version": 1 })).is_err(), "설정 구역 없이 창 배치만 쓰지 않는다");
        assert!(s.save_section("history", &json!({ "entries": [] })).is_err(), "범위 기록도 마찬가지");
        assert!(!s.path().exists(), "다음 실행이 손상으로 볼 파일을 만들지 않는다");

        s.save_section("settings", &json!({ "values": {}, "shortcuts": {} })).unwrap();
        s.save_section("window", &json!({ "version": 1 })).unwrap();
        s.save_section("history", &json!({ "entries": [] })).unwrap();
        let v: Value = serde_json::from_slice(&fs::read(s.path()).unwrap()).unwrap();
        assert!(v["sections"]["settings"].is_object());
        assert!(v["sections"]["window"].is_object());
        assert!(v["sections"]["history"].is_object());
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn 시작_읽기_재시도는_한_층이고_0_6초_이내다() {
        let d = temp_dir("read-retry-one-layer");
        fs::write(d.join(FILE_NAME), br#"{"schemaVersion":3,"sections":{}}"#).unwrap();
        let main = d.join(FILE_NAME);
        let mut main_reads = 0usize;
        let start = Instant::now();
        let mut s = JsonFileStore::new(&d, false);
        let loaded = s.load_with_reader(|p| {
            if p == main.as_path() {
                main_reads += 1;
            }
            Err(io_err())
        });
        let took = start.elapsed();
        assert_eq!(loaded.outcome, LoadOutcome::IoError);
        assert_eq!(main_reads, 1 + READ_IO_BACKOFF_MS.len(), "재시도는 이 한 층뿐(원본 읽기 = 처음 한 번 + 물러서기 칸 수)");
        assert!(READ_IO_BACKOFF_MS.iter().sum::<u64>() <= 600, "물러서기 합이 0.6초 이내");
        // 실제 시간은 타이머 해상도·부하로 흔들리므로 넉넉히 — 두 층이 겹치던 회귀(2초 이상)만 잡는다.
        assert!(took <= Duration::from_millis(1_500), "잠김 시작 대기 {took:?}");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn 회복_다시_읽기도_설정_구역이_깨졌으면_덮기_전에_사본을_남긴다() {
        let d = temp_dir("recover-malformed");
        let original = br#"{"schemaVersion":3,"sections":{"settings":{"revision":3,"data":{"values":[1,2,3],"shortcuts":{"region":"F1"}}}}}"#;
        fs::write(d.join(FILE_NAME), original).unwrap();
        let mut s = JsonFileStore::new(&d, false);
        let _ = s.load_with_reader(|_| Err(io_err()));
        assert!(s.recovering());
        let back = s.retry_load().expect("회복");
        assert!(back.file.is_some());
        let copies: Vec<PathBuf> = fs::read_dir(&d)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("settings.json.broken-"))
            .collect();
        assert_eq!(copies.len(), 1, "회복 뒤 다시 저장이 덮기 전에 깨진 원본 사본 하나");
        assert_eq!(fs::read(&copies[0]).unwrap(), original);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn 깨진_설정_구역을_읽어도_정상_백업을_덮지_않는다() {
        let d = temp_dir("malformed-keeps-bak");
        let mut seed = JsonFileStore::new(&d, false);
        seed.save_section("settings", &json!({ "values": { "draw.width": 9 }, "shortcuts": {} })).unwrap();
        let good_bak = fs::read(seed.backup_path()).unwrap();
        // 설정 구역 모양만 깨진(값이 배열) 큰 파일 — 백업 크기의 절반을 넘는다.
        let filler: Vec<u32> = (0..400).collect();
        let broken = json!({ "schemaVersion": 3, "sections": { "settings": { "revision": 2, "data": { "values": filler, "shortcuts": {} } } } });
        fs::write(seed.path(), serde_json::to_vec_pretty(&broken).unwrap()).unwrap();

        let mut s = JsonFileStore::new(&d, false);
        let _ = s.load();
        assert_eq!(fs::read(s.backup_path()).unwrap(), good_bak, "시작 읽기: 깨진 파일로 정상 백업을 덮지 않는다");

        // 잠겼다가 다시 읽을 때도 마찬가지
        let mut s2 = JsonFileStore::new(&d, false);
        let _ = s2.load_with_reader(|_| Err(io_err()));
        let _ = s2.retry_load().expect("회복");
        assert_eq!(fs::read(s2.backup_path()).unwrap(), good_bak, "회복 읽기: 깨진 파일로 정상 백업을 덮지 않는다");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn 손상_사본_이름은_이미_있는_파일을_피한다() {
        let d = temp_dir("broken-name-unique");
        let s = JsonFileStore::new(&d, false);
        for _ in 0..3 {
            let ts = now_stamp();
            // 같은 초에 다른 실행이 남긴 사본들(앞 번호부터 차 있음)
            fs::write(d.join(format!("{FILE_NAME}.broken-{ts}")), b"x").unwrap();
            let next = TMP_FILE_SEQ.load(Ordering::Relaxed);
            for n in next..next + 8 {
                fs::write(d.join(format!("{FILE_NAME}.broken-{ts}-{n}")), b"x").unwrap();
            }
            let p = s.unique_broken_path();
            if now_stamp() != ts {
                continue; // 초가 바뀌었으면 다시
            }
            assert!(!p.exists(), "이미 있는 사본을 덮지 않는다: {}", p.display());
            let _ = fs::remove_dir_all(&d);
            return;
        }
        panic!("초 경계에서 세 번 연속 바뀜");
    }

    /// 정상 백업을 만든 뒤 원본의 설정 구역 모양만 깨뜨린다(값이 배열). 백업 바이트를 돌려준다.
    fn seed_good_backup_then_break_main(d: &Path) -> (PathBuf, Vec<u8>, Vec<u8>) {
        let mut seed = JsonFileStore::new(d, false);
        seed.save_section("settings", &json!({ "values": { "draw.width": 9 }, "shortcuts": {} })).unwrap();
        let good_bak = fs::read(seed.backup_path()).unwrap();
        let broken = serde_json::to_vec_pretty(&json!({
            "schemaVersion": 3,
            "sections": { "settings": { "revision": 2, "data": { "values": [1, 2, 3], "shortcuts": {} } } }
        }))
        .unwrap();
        fs::write(seed.path(), &broken).unwrap();
        (seed.path(), good_bak, broken)
    }

    fn broken_copies(d: &Path) -> Vec<PathBuf> {
        fs::read_dir(d)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("settings.json.broken-"))
            .collect()
    }

    #[test]
    #[ignore = "깨진 설정 구역 복구 보정 전 — 다음 커밋에서 켠다"]
    fn 깨진_설정_구역은_정상_백업에서_되살린다_시작_읽기() {
        let d = temp_dir("malformed-recovers-bak-start");
        let (main, good_bak, broken) = seed_good_backup_then_break_main(&d);
        let mut s = JsonFileStore::new(&d, false);
        let loaded = s.load();
        assert_eq!(loaded.outcome, LoadOutcome::RecoveredBackup, "JSON이 깨진 파일과 같은 손상으로 본다");
        assert_eq!(loaded.notice.as_deref(), Some("store.notice.recoveredBackup"));
        assert_eq!(loaded.file.as_ref().unwrap()["sections"]["settings"]["data"]["values"]["draw.width"], 9);
        let copies = broken_copies(&d);
        assert_eq!(copies.len(), 1, "손상 사본 하나");
        assert_eq!(fs::read(&copies[0]).unwrap(), broken);
        assert_eq!(fs::read(s.backup_path()).unwrap(), good_bak, "정상 백업은 덮지 않는다");
        let now: Value = serde_json::from_slice(&fs::read(&main).unwrap()).unwrap();
        assert_eq!(now["sections"]["settings"]["data"]["values"]["draw.width"], 9, "원본 자리는 백업 값으로");

        // 백업도 깨졌으면 지금처럼 기본값으로 시작한다(손상 사본은 남긴다).
        let d2 = temp_dir("malformed-bak-also-malformed");
        let (_, _, broken2) = seed_good_backup_then_break_main(&d2);
        fs::write(d2.join(format!("{FILE_NAME}.bak")), &broken2).unwrap();
        let l2 = JsonFileStore::new(&d2, false).load();
        assert_eq!(l2.outcome, LoadOutcome::CorruptNoBackup);
        assert!(l2.file.is_none());
        assert_eq!(broken_copies(&d2).len(), 1);
        let _ = fs::remove_dir_all(&d);
        let _ = fs::remove_dir_all(&d2);
    }

    #[test]
    #[ignore = "깨진 설정 구역 복구 보정 전 — 다음 커밋에서 켠다"]
    fn 깨진_설정_구역은_정상_백업에서_되살린다_회복_읽기() {
        let d = temp_dir("malformed-recovers-bak-retry");
        let (main, good_bak, broken) = seed_good_backup_then_break_main(&d);
        let mut s = JsonFileStore::new(&d, false);
        let _ = s.load_with_reader(|_| Err(io_err()));
        assert!(s.recovering());
        let back = s.retry_load().expect("회복");
        assert_eq!(back.outcome, LoadOutcome::RecoveredBackup);
        assert_eq!(back.file.as_ref().unwrap()["sections"]["settings"]["data"]["values"]["draw.width"], 9);
        let copies = broken_copies(&d);
        assert_eq!(copies.len(), 1, "손상 사본 하나");
        assert_eq!(fs::read(&copies[0]).unwrap(), broken);
        assert_eq!(fs::read(s.backup_path()).unwrap(), good_bak, "정상 백업은 덮지 않는다");
        let now: Value = serde_json::from_slice(&fs::read(&main).unwrap()).unwrap();
        assert_eq!(now["sections"]["settings"]["data"]["values"]["draw.width"], 9);
        assert!(!s.read_only && !s.recovering());
        let _ = fs::remove_dir_all(&d);
    }
}
