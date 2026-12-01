//! 업데이트 확인 쿨다운·서버 백오프 상태의 캐시 디렉터리 분리 저장(`app_cache_dir/update-check-state.json`).
//!
//! `settings.json` mtime/리비전/백업을 건드리지 않기 위해(`B-08`) `last_success_utc`와 `retry_not_before_utc`만
//! 이 파일에 원자 저장하며, ETag·피드 본문·노트·URL은 절대 저장하지 않는다.

#![cfg_attr(all(windows, not(feature = "exe-updater")), allow(dead_code))]

use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::Write;
use std::path::Path;

pub const STATE_FILE_NAME: &str = "update-check-state.json";
const CURRENT_VERSION: u32 = 1;
const CLOCK_SKEW_TOLERANCE_SECS: u64 = 60;
const MAX_PLAUSIBLE_BACKOFF_SECS: u64 = 86_400;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateCheckState {
    pub version: u32,
    #[serde(default)]
    pub last_success_utc: u64,
    #[serde(default)]
    pub retry_not_before_utc: u64,
}

impl Default for UpdateCheckState {
    fn default() -> Self {
        Self {
            version: CURRENT_VERSION,
            last_success_utc: 0,
            retry_not_before_utc: 0,
        }
    }
}

impl UpdateCheckState {
    /// 시계 역행(`prev > now + 60`) 및 비현실적 백오프를 감지해 쿨다운을 즉시 자가 복구한다.
    pub fn heal_clock_skew(&mut self, now_unix: u64) -> bool {
        let mut changed = false;
        if self.last_success_utc > now_unix.saturating_add(CLOCK_SKEW_TOLERANCE_SECS) {
            self.last_success_utc = 0;
            changed = true;
        }
        if self.retry_not_before_utc > now_unix.saturating_add(MAX_PLAUSIBLE_BACKOFF_SECS) {
            self.retry_not_before_utc = 0;
            changed = true;
        }
        changed
    }

    /// 성공 시각을 기록한다(시계가 되돌아간 뒤라면 더 작은 값이라도 덮어써 교정한다).
    #[allow(dead_code)]
    pub fn record_success(&mut self, now_unix: u64) {
        self.last_success_utc = now_unix;
        if self.retry_not_before_utc <= now_unix || self.retry_not_before_utc > now_unix.saturating_add(MAX_PLAUSIBLE_BACKOFF_SECS) {
            self.retry_not_before_utc = 0;
        }
    }
}

/// 캐시 상태 파일을 읽거나(최초 1회 `legacy_last_check_at` 승계), 시계 역행을 교정해 반환한다.
pub fn load_or_migrate(path: &Path, legacy_last_check_at: u64, now_unix: u64, readonly: bool) -> (UpdateCheckState, bool) {
    let mut state = match fs::read(path) {
        Ok(bytes) => match serde_json::from_slice::<UpdateCheckState>(&bytes) {
            Ok(parsed) if parsed.version == CURRENT_VERSION => parsed,
            _ => UpdateCheckState::default(),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => UpdateCheckState {
            version: CURRENT_VERSION,
            last_success_utc: legacy_last_check_at,
            retry_not_before_utc: 0,
        },
        Err(_) => UpdateCheckState::default(),
    };

    let healed = state.heal_clock_skew(now_unix);
    let migrated = !path.exists() && legacy_last_check_at > 0 && state.last_success_utc > 0;
    if (healed || migrated) && !readonly {
        let _ = save_atomic(path, &state, readonly);
    }
    (state, healed)
}

/// 상태 파일을 원자적으로 저장한다(`readonly == true`면 디스크에 전혀 기록하지 않는다).
pub fn save_atomic(path: &Path, state: &UpdateCheckState, readonly: bool) -> Result<(), String> {
    if readonly {
        return Ok(());
    }
    let Some(parent) = path.parent() else {
        return Err("상태 파일 상위 폴더가 없어요".into());
    };
    fs::create_dir_all(parent).map_err(|e| format!("상태 캐시 폴더 생성 실패: {e}"))?;

    let tmp_name = format!(
        ".{}.tmp-{}",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("update-check-state.json"),
        std::process::id()
    );
    let tmp_path = parent.join(tmp_name);
    let bytes = serde_json::to_vec(state).map_err(|e| format!("상태 직렬화 실패: {e}"))?;

    {
        let mut f = File::create(&tmp_path).map_err(|e| format!("임시 상태 파일 생성 실패: {e}"))?;
        f.write_all(&bytes).map_err(|e| format!("임시 상태 파일 쓰기 실패: {e}"))?;
        f.sync_all().map_err(|e| format!("임시 상태 파일 동기화 실패: {e}"))?;
    }

    if let Err(e) = fs::rename(&tmp_path, path) {
        #[cfg(windows)]
        {
            let _ = fs::remove_file(path);
            if fs::rename(&tmp_path, path).is_ok() {
                return Ok(());
            }
        }
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("상태 파일 교체 실패: {e}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEST_SEQ: AtomicU64 = AtomicU64::new(1);

    struct TempDir(PathBuf);
    impl TempDir {
        fn new() -> Self {
            let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
            let p = std::env::temp_dir().join(format!("shookshok-state-file-test-{}-{seq}", std::process::id()));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir_all(&p).unwrap();
            Self(p)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn 원자적_저장과_재로드는_허용된_세_필드만_보존한다() {
        let dir = TempDir::new();
        let path = dir.path().join("cache").join(STATE_FILE_NAME);
        let state = UpdateCheckState {
            version: 1,
            last_success_utc: 1_760_000_100,
            retry_not_before_utc: 1_760_000_500,
        };
        save_atomic(&path, &state, false).unwrap();

        let raw: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let obj = raw.as_object().unwrap();
        assert_eq!(obj.len(), 3);
        assert!(obj.contains_key("version"));
        assert!(obj.contains_key("last_success_utc"));
        assert!(obj.contains_key("retry_not_before_utc"));

        let (loaded, healed) = load_or_migrate(&path, 0, 1_760_000_200, false);
        assert!(!healed);
        assert_eq!(loaded, state);
    }

    #[test]
    fn 손상된_상태_파일은_안전하게_초기화_복구된다() {
        let dir = TempDir::new();
        let path = dir.path().join(STATE_FILE_NAME);
        fs::write(&path, b"{not valid json").unwrap();
        let (loaded, _) = load_or_migrate(&path, 1_700_000_000, 1_760_000_000, false);
        assert_eq!(loaded, UpdateCheckState::default());
    }

    #[test]
    fn 최초_실행_시_legacy_last_check_at을_1회_승계한다() {
        let dir = TempDir::new();
        let path = dir.path().join(STATE_FILE_NAME);
        let now = 1_760_000_200;
        let legacy = 1_760_000_150;
        let (loaded, _) = load_or_migrate(&path, legacy, now, false);
        assert_eq!(loaded.last_success_utc, legacy);
        assert!(path.is_file(), "승계 후 캐시 파일이 생성되어야 한다");
    }

    #[test]
    fn 시계_역행_감지_시_쿨다운을_해제하고_더_작은_시각으로_교정_저장한다() {
        let dir = TempDir::new();
        let path = dir.path().join(STATE_FILE_NAME);
        let future_state = UpdateCheckState {
            version: 1,
            last_success_utc: 2_000_000_000,
            retry_not_before_utc: 2_000_001_000,
        };
        save_atomic(&path, &future_state, false).unwrap();

        let now = 1_760_000_000;
        let (mut loaded, healed) = load_or_migrate(&path, 0, now, false);
        assert!(healed);
        assert_eq!(loaded.last_success_utc, 0);
        assert_eq!(loaded.retry_not_before_utc, 0);

        loaded.record_success(now);
        save_atomic(&path, &loaded, false).unwrap();
        let (reloaded, healed2) = load_or_migrate(&path, 0, now + 10, false);
        assert!(!healed2);
        assert_eq!(reloaded.last_success_utc, now);
    }

    #[test]
    fn 읽기_전용_모드에서는_디스크에_파일이나_폴더를_생성하지_않는다() {
        let dir = TempDir::new();
        let nested = dir.path().join("readonly-cache");
        let path = nested.join(STATE_FILE_NAME);
        let (mut loaded, _) = load_or_migrate(&path, 1_760_000_000, 1_760_000_100, true);
        assert_eq!(loaded.last_success_utc, 1_760_000_000);
        loaded.record_success(1_760_000_200);
        save_atomic(&path, &loaded, true).unwrap();
        assert!(!nested.exists());
    }
}
