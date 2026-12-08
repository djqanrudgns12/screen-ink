//! 검증된 NSIS `.exe`를 실행 직전 해시 재확인(TOCTOU 방어) 후 분리 실행한다.
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// 방금 내려받은 설치 파일이 실시간 백신 검사 등으로 일시 잠겼을 때의 재시도 대기(ms).
/// 총 4회 시도(최초 즉시 + 3회 재시도, 누적 대기 최대 900ms).
pub const APPLY_LOCK_RETRY_DELAYS_MS: &[u64] = &[150, 300, 450];

const WIN_ERROR_ACCESS_DENIED: i32 = 5;
const WIN_ERROR_SHARING_VIOLATION: i32 = 32;
const WIN_ERROR_LOCK_VIOLATION: i32 = 33;

pub fn is_transient_lock_error(err: &io::Error) -> bool {
    err.kind() == io::ErrorKind::PermissionDenied
        || matches!(
            err.raw_os_error(),
            Some(WIN_ERROR_ACCESS_DENIED | WIN_ERROR_SHARING_VIOLATION | WIN_ERROR_LOCK_VIOLATION)
        )
}

fn retry_transient_lock<T>(
    delays_ms: &[u64],
    mut op: impl FnMut() -> io::Result<T>,
    mut wait_ms: impl FnMut(u64),
) -> io::Result<T> {
    let mut iter = delays_ms.iter().copied();
    loop {
        match op() {
            Ok(v) => return Ok(v),
            Err(e) if is_transient_lock_error(&e) => match iter.next() {
                Some(ms) => wait_ms(ms),
                None => return Err(e),
            },
            Err(e) => return Err(e),
        }
    }
}

pub fn sha256_file_io(path: &Path) -> io::Result<String> {
    retry_transient_lock(
        APPLY_LOCK_RETRY_DELAYS_MS,
        || hash_file(path),
        |ms| std::thread::sleep(Duration::from_millis(ms)),
    )
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    sha256_file_io(path).map_err(|e| format!("설치 파일 읽기 실패: {e}"))
}

fn hash_file(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(hex, "{b:02x}");
    }
    Ok(hex)
}

const MAX_STRIPPED_WIN_PATH: usize = 248;

fn strip_unc_prefix(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        if !stripped.starts_with(r"UNC\") && stripped.encode_utf16().count() < MAX_STRIPPED_WIN_PATH {
            return PathBuf::from(stripped);
        }
    }
    path.to_path_buf()
}

#[derive(Debug)]
pub enum LaunchNsisError {
    Missing,
    IntegrityMismatch,
    Read(io::Error),
    Launch(io::Error),
}

impl std::fmt::Display for LaunchNsisError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing => write!(f, "검증된 설치 파일을 찾을 수 없어요"),
            Self::IntegrityMismatch => write!(f, "실행 직전 설치 파일 무결성이 바뀌어 중단했어요"),
            Self::Read(e) => write!(f, "설치 파일 읽기 실패: {e}"),
            Self::Launch(e) => write!(f, "설치 프로그램을 시작하지 못했어요: {e}"),
        }
    }
}

fn launch_nsis_update_with(
    staged_path: &Path,
    expected_sha256: &str,
    delays_ms: &[u64],
    mut compute_hash: impl FnMut(&Path) -> io::Result<String>,
    mut spawn_installer: impl FnMut(&Path) -> io::Result<()>,
    mut wait_ms: impl FnMut(u64),
) -> Result<(), LaunchNsisError> {
    let current_sha = retry_transient_lock(delays_ms, || compute_hash(staged_path), &mut wait_ms).map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => LaunchNsisError::Missing,
        _ => LaunchNsisError::Read(e),
    })?;
    if !current_sha.eq_ignore_ascii_case(expected_sha256) {
        return Err(LaunchNsisError::IntegrityMismatch);
    }
    let clean_path = strip_unc_prefix(&staged_path.canonicalize().unwrap_or_else(|_| staged_path.to_path_buf()));
    retry_transient_lock(delays_ms, || spawn_installer(&clean_path), &mut wait_ms).map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => LaunchNsisError::Missing,
        _ => LaunchNsisError::Launch(e),
    })
}

/// 검증된 NSIS 설치본의 해시를 실행 직전에 한 번 더 확인한 뒤 `/P /UPDATE /R` 모드로 실행한다.
/// 백신 실시간 검사 등으로 파일이 일시 잠긴 경우 짧게 재시도한다.
pub fn launch_nsis_update(staged_path: &Path, expected_sha256: &str) -> Result<(), LaunchNsisError> {
    launch_nsis_update_with(
        staged_path,
        expected_sha256,
        APPLY_LOCK_RETRY_DELAYS_MS,
        hash_file,
        |clean_path| {
            Command::new(clean_path).args(["/P", "/UPDATE", "/R"]).spawn()?;
            Ok(())
        },
        |ms| std::thread::sleep(Duration::from_millis(ms)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 짧은_경로만_unc_접두어를_제거하고_긴_경로는_보존한다() {
        let short = Path::new(r"\\?\C:\Users\demo\setup.exe");
        assert_eq!(strip_unc_prefix(short), PathBuf::from(r"C:\Users\demo\setup.exe"));

        let long_tail = "a".repeat(260);
        let long_raw = format!(r"\\?\C:\{long_tail}\setup.exe");
        let long_path = Path::new(&long_raw);
        assert_eq!(strip_unc_prefix(long_path), long_path.to_path_buf());

        let unc_share = Path::new(r"\\?\UNC\server\share\setup.exe");
        assert_eq!(strip_unc_prefix(unc_share), unc_share.to_path_buf());
    }

    #[test]
    fn 일시_잠금_오류는_재시도_후_성공하고_누락과_무결성_불일치는_즉시_실패한다() {
        let expected = "a".repeat(64);
        let path = Path::new("setup.exe");

        // 1) 해시 읽기 1회 공유 위반(32) + 실행 2회 접근 거부(PermissionDenied) → 재시도 후 성공
        let mut hash_calls = 0usize;
        let mut spawn_calls = 0usize;
        let mut waits = Vec::new();
        let res = launch_nsis_update_with(
            path,
            &expected,
            APPLY_LOCK_RETRY_DELAYS_MS,
            |_| {
                hash_calls += 1;
                if hash_calls == 1 {
                    Err(io::Error::from_raw_os_error(WIN_ERROR_SHARING_VIOLATION))
                } else {
                    Ok(expected.clone())
                }
            },
            |_| {
                spawn_calls += 1;
                if spawn_calls <= 2 {
                    Err(io::Error::from(io::ErrorKind::PermissionDenied))
                } else {
                    Ok(())
                }
            },
            |ms| waits.push(ms),
        );
        assert!(res.is_ok());
        assert_eq!(hash_calls, 2);
        assert_eq!(spawn_calls, 3);
        assert_eq!(waits, vec![150, 150, 300]);

        // 2) 파일 없음(NotFound)은 재시도 없이 즉시 Missing 반환
        let mut not_found_waits = Vec::new();
        let err_missing = launch_nsis_update_with(
            path,
            &expected,
            APPLY_LOCK_RETRY_DELAYS_MS,
            |_| Err(io::Error::from(io::ErrorKind::NotFound)),
            |_| Ok(()),
            |ms| not_found_waits.push(ms),
        )
        .unwrap_err();
        assert!(matches!(err_missing, LaunchNsisError::Missing));
        assert!(not_found_waits.is_empty());

        // 3) 해시 불일치는 실행 시도·재시도 없이 즉시 IntegrityMismatch 반환
        let mut mismatch_spawns = 0usize;
        let mut mismatch_waits = Vec::new();
        let err_mismatch = launch_nsis_update_with(
            path,
            &expected,
            APPLY_LOCK_RETRY_DELAYS_MS,
            |_| Ok("b".repeat(64)),
            |_| {
                mismatch_spawns += 1;
                Ok(())
            },
            |ms| mismatch_waits.push(ms),
        )
        .unwrap_err();
        assert!(matches!(err_mismatch, LaunchNsisError::IntegrityMismatch));
        assert_eq!(mismatch_spawns, 0);
        assert!(mismatch_waits.is_empty());

        // 4) 실행 잠금이 끝까지 안 풀리면 예정된 대기 모두 소진 후 Launch 오류 반환
        let mut exhausted_calls = 0usize;
        let mut exhausted_waits = Vec::new();
        let err_launch = launch_nsis_update_with(
            path,
            &expected,
            APPLY_LOCK_RETRY_DELAYS_MS,
            |_| Ok(expected.clone()),
            |_| {
                exhausted_calls += 1;
                Err(io::Error::from_raw_os_error(WIN_ERROR_LOCK_VIOLATION))
            },
            |ms| exhausted_waits.push(ms),
        )
        .unwrap_err();
        assert!(matches!(err_launch, LaunchNsisError::Launch(_)));
        assert_eq!(exhausted_calls, APPLY_LOCK_RETRY_DELAYS_MS.len() + 1);
        assert_eq!(exhausted_waits, APPLY_LOCK_RETRY_DELAYS_MS);
    }
}
