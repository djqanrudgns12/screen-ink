//! 검증된 NSIS `.exe`를 실행 직전 해시 재확인(TOCTOU 방어) 후 분리 실행한다.
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("설치 파일 열기 실패: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| format!("설치 파일 읽기 실패: {e}"))?;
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

fn strip_unc_prefix(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();
    if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        PathBuf::from(stripped)
    } else {
        path.to_path_buf()
    }
}

/// 검증된 NSIS 설치본의 해시를 실행 직전에 한 번 더 확인한 뒤 `/P /UPDATE /R` 모드로 실행한다.
pub fn launch_nsis_update(staged_path: &Path, expected_sha256: &str) -> Result<(), String> {
    if !staged_path.is_file() {
        return Err("검증된 설치 파일을 찾을 수 없어요".into());
    }
    let current_sha = sha256_file(staged_path)?;
    if !current_sha.eq_ignore_ascii_case(expected_sha256) {
        return Err("실행 직전 설치 파일 무결성이 바뀌어 중단했어요".into());
    }
    let clean_path = strip_unc_prefix(&staged_path.canonicalize().unwrap_or_else(|_| staged_path.to_path_buf()));
    Command::new(&clean_path)
        .args(["/P", "/UPDATE", "/R"])
        .spawn()
        .map_err(|e| format!("설치 프로그램을 시작하지 못했어요: {e}"))?;
    Ok(())
}
