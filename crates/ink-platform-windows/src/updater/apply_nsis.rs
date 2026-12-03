//! 검증된 NSIS `.exe`를 실행 직전 해시 재확인(TOCTOU 방어) 후 분리 실행한다.
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn sha256_file_io(path: &Path) -> io::Result<String> {
    hash_file(path)
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    hash_file(path).map_err(|e| format!("설치 파일 읽기 실패: {e}"))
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

/// 검증된 NSIS 설치본의 해시를 실행 직전에 한 번 더 확인한 뒤 `/P /UPDATE /R` 모드로 실행한다.
pub fn launch_nsis_update(staged_path: &Path, expected_sha256: &str) -> Result<(), LaunchNsisError> {
    let current_sha = hash_file(staged_path).map_err(|e| match e.kind() {
        io::ErrorKind::NotFound => LaunchNsisError::Missing,
        _ => LaunchNsisError::Read(e),
    })?;
    if !current_sha.eq_ignore_ascii_case(expected_sha256) {
        return Err(LaunchNsisError::IntegrityMismatch);
    }
    let clean_path = strip_unc_prefix(&staged_path.canonicalize().unwrap_or_else(|_| staged_path.to_path_buf()));
    Command::new(&clean_path)
        .args(["/P", "/UPDATE", "/R"])
        .spawn()
        .map_err(|e| match e.kind() {
            io::ErrorKind::NotFound => LaunchNsisError::Missing,
            _ => LaunchNsisError::Launch(e),
        })?;
    Ok(())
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
}
