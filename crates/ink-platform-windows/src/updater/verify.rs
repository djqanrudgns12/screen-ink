//! 다운로드 자산의 크기 · SHA-256 · minisign 서명 · 네이티브 Windows Authenticode(`WinVerifyTrust`) 검증.
use super::keys::TrustedKeySet;
use std::ffi::c_void;
use std::path::Path;
use windows::core::{GUID, PCWSTR};
use windows::Win32::Foundation::{HANDLE, HWND};
use windows::Win32::Security::Cryptography::{CertGetCertificateContextProperty, CERT_SHA256_HASH_PROP_ID};
use windows::Win32::Security::WinTrust::{
    WTHelperGetProvCertFromChain, WTHelperGetProvSignerFromChain, WTHelperProvDataFromStateData, WinVerifyTrust, WINTRUST_ACTION_GENERIC_VERIFY_V2,
    WINTRUST_DATA, WINTRUST_DATA_0, WINTRUST_FILE_INFO, WTD_CACHE_ONLY_URL_RETRIEVAL, WTD_CHOICE_FILE, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE,
    WTD_STATEACTION_VERIFY, WTD_UI_NONE,
};

/// SignPath 정식 인증서 SHA-256 지문 허용 목록(Phase 2 승인 후 실제 지문을 고정한다).
/// 비어 있으면 OS 신뢰 체인 + 타임스탬프 유효성만 확인한다.
pub const ALLOWED_CERT_SHA256_THUMBPRINTS: &[&str] = &[];

struct WvtStateGuard {
    action: GUID,
    data: WINTRUST_DATA,
    verified: bool,
}

impl Drop for WvtStateGuard {
    fn drop(&mut self) {
        if self.verified {
            self.data.dwStateAction = WTD_STATEACTION_CLOSE;
            unsafe {
                WinVerifyTrust(HWND::default(), &mut self.action, (&mut self.data as *mut WINTRUST_DATA).cast::<c_void>());
            }
        }
    }
}

fn format_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(out, "{b:02x}");
    }
    out
}

/// PowerShell 없이 `wintrust.dll` `WinVerifyTrust`로 Authenticode 신뢰 체인·타임스탬프·서명자 지문을 검증한다.
pub fn verify_authenticode(path: &Path, allowed_thumbprints: &[&str]) -> Result<String, String> {
    let wide_path: Vec<u16> = path.as_os_str().to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
    let mut file_info = WINTRUST_FILE_INFO {
        cbStruct: std::mem::size_of::<WINTRUST_FILE_INFO>() as u32,
        pcwszFilePath: PCWSTR(wide_path.as_ptr()),
        hFile: HANDLE::default(),
        pgKnownSubject: std::ptr::null_mut(),
    };
    let action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
    let wvt_data = WINTRUST_DATA {
        cbStruct: std::mem::size_of::<WINTRUST_DATA>() as u32,
        pPolicyCallbackData: std::ptr::null_mut(),
        pSIPClientData: std::ptr::null_mut(),
        dwUIChoice: WTD_UI_NONE,
        fdwRevocationChecks: WTD_REVOKE_NONE,
        dwUnionChoice: WTD_CHOICE_FILE,
        Anonymous: WINTRUST_DATA_0 { pFile: &mut file_info },
        dwStateAction: WTD_STATEACTION_VERIFY,
        hWVTStateData: HANDLE::default(),
        pwszURLReference: windows::core::PWSTR::null(),
        dwProvFlags: WTD_CACHE_ONLY_URL_RETRIEVAL,
        dwUIContext: Default::default(),
        pSignatureSettings: std::ptr::null_mut(),
    };

    let mut guard = WvtStateGuard {
        action,
        data: wvt_data,
        verified: false,
    };
    let status = unsafe { WinVerifyTrust(HWND::default(), &mut guard.action, (&mut guard.data as *mut WINTRUST_DATA).cast::<c_void>()) };
    guard.verified = !guard.data.hWVTStateData.is_invalid() && !guard.data.hWVTStateData.0.is_null();
    if status != 0 {
        return Err(format!("Authenticode 서명 검증에 실패했어요 (0x{:08x})", status as u32));
    }

    let prov_data = unsafe { WTHelperProvDataFromStateData(guard.data.hWVTStateData) };
    if prov_data.is_null() {
        return Err("Authenticode 인증 데이터를 읽지 못했어요".into());
    }
    let signer = unsafe { WTHelperGetProvSignerFromChain(prov_data, 0, false, 0) };
    if signer.is_null() {
        return Err("Authenticode 서명자 정보가 없어요".into());
    }
    let has_timestamp = unsafe { (*signer).csCounterSigners > 0 };
    if !has_timestamp {
        return Err("Authenticode 타임스탬프가 없는 서명이에요".into());
    }
    let prov_cert = unsafe { WTHelperGetProvCertFromChain(signer, 0) };
    if prov_cert.is_null() || unsafe { (*prov_cert).pCert.is_null() } {
        return Err("Authenticode 서명 인증서를 읽지 못했어요".into());
    }
    let cert_ctx = unsafe { (*prov_cert).pCert };
    let mut hash_len: u32 = 32;
    let mut hash_buf = [0u8; 32];
    unsafe { CertGetCertificateContextProperty(cert_ctx, CERT_SHA256_HASH_PROP_ID, Some(hash_buf.as_mut_ptr().cast()), &mut hash_len) }
        .map_err(|e| format!("서명 인증서 지문을 읽지 못했어요: {e}"))?;
    let thumbprint = format_hex(&hash_buf[..hash_len as usize]);

    if !allowed_thumbprints.is_empty() && !allowed_thumbprints.iter().any(|t| t.eq_ignore_ascii_case(&thumbprint)) {
        return Err(format!("허용된 게시자 인증서 지문과 달라요({thumbprint})"));
    }
    Ok(thumbprint)
}

fn system_directory_path() -> Option<std::path::PathBuf> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;

    let mut buf = vec![0u16; 260];
    // SAFETY: OS 시스템 디렉터리 경로를 UTF-16 버퍼에 읽기만 한다.
    let len = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    if len == 0 {
        return None;
    }
    let actual_len = if len >= buf.len() {
        buf.resize(len, 0);
        // SAFETY: OS가 요구한 길이 이상으로 재할당한 버퍼에 다시 읽는다.
        let retry = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
        if retry == 0 || retry >= buf.len() {
            return None;
        }
        retry
    } else {
        len
    };
    Some(std::path::PathBuf::from(OsString::from_wide(&buf[..actual_len])))
}

fn resolve_tar_exe_path(system_dir: Option<&Path>) -> std::path::PathBuf {
    match system_dir {
        Some(dir) if !dir.as_os_str().is_empty() => dir.join("tar.exe"),
        _ => std::path::PathBuf::from(r"C:\Windows\System32\tar.exe"),
    }
}

/// 포터블 ZIP은 컨테이너 자체가 WinVerifyTrust를 지원하지 않으므로, 임시 폴더에 내부 `Shookshok.exe`만 추출해 검증한다.
pub(crate) fn verify_portable_zip_authenticode(zip_path: &Path, allowed_thumbprints: &[&str]) -> Result<String, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let parent = zip_path.parent().unwrap_or_else(|| Path::new("."));
    let tmp_dir = tempfile::Builder::new()
        .prefix("verify-pe-")
        .tempdir_in(parent)
        .map_err(|e| format!("포터블 검증 임시 폴더 생성 실패: {e}"))?;
    let tar_exe = resolve_tar_exe_path(system_directory_path().as_deref());
    let mut cmd = std::process::Command::new(tar_exe);
    cmd.creation_flags(CREATE_NO_WINDOW)
        .arg("-xf")
        .arg(zip_path)
        .arg("-C")
        .arg(tmp_dir.path())
        .arg("Shookshok.exe");
    let out = cmd.output().map_err(|e| format!("포터블 압축 해제 실행 실패: {e}"))?;
    if !out.status.success() {
        return Err("포터블 ZIP에서 Shookshok.exe를 꺼내지 못했어요".into());
    }
    let exe_path = tmp_dir.path().join("Shookshok.exe");
    let meta = std::fs::symlink_metadata(&exe_path).map_err(|_| "포터블 ZIP에 Shookshok.exe가 없어요".to_string())?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err("포터블 ZIP 내부 실행 파일 형식이 올바르지 않아요".into());
    }
    let root_canon = tmp_dir.path().canonicalize().map_err(|e| format!("검증 경로 확인 실패: {e}"))?;
    let exe_canon = exe_path.canonicalize().map_err(|e| format!("실행 파일 경로 확인 실패: {e}"))?;
    if !exe_canon.starts_with(&root_canon) {
        return Err("포터블 ZIP 경로가 검증 폴더를 벗어났어요".into());
    }
    verify_authenticode(&exe_canon, allowed_thumbprints)
}

#[allow(clippy::too_many_arguments)]
pub fn verify_downloaded_asset(
    path: &Path,
    actual_size: u64,
    actual_sha256: &str,
    expected_size: u64,
    expected_sha256: &str,
    sig_text: &str,
    expected_comment: &str,
    keys: &TrustedKeySet,
    require_authenticode: bool,
    allowed_thumbprints: &[&str],
    is_portable_zip: bool,
) -> Result<(), String> {
    if expected_size > 0 && actual_size != expected_size {
        return Err(format!("파일 크기({actual_size})가 피드({expected_size})와 달라요"));
    }
    if !actual_sha256.eq_ignore_ascii_case(expected_sha256) {
        return Err("설치 파일 SHA-256 해시가 피드와 일치하지 않아요".into());
    }
    keys.verify_file_stream(path, sig_text, expected_comment)?;
    if require_authenticode {
        if is_portable_zip {
            verify_portable_zip_authenticode(path, allowed_thumbprints)?;
        } else {
            verify_authenticode(path, allowed_thumbprints)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{resolve_tar_exe_path, system_directory_path};
    use std::path::{Path, PathBuf};

    #[test]
    fn tar_경로는_시스템_디렉터리를_따르고_비면_기본값을_쓴다() {
        assert_eq!(resolve_tar_exe_path(Some(Path::new(r"D:\Windows\System32"))), PathBuf::from(r"D:\Windows\System32\tar.exe"));
        assert_eq!(resolve_tar_exe_path(Some(Path::new(""))), PathBuf::from(r"C:\Windows\System32\tar.exe"));
        assert_eq!(resolve_tar_exe_path(None), PathBuf::from(r"C:\Windows\System32\tar.exe"));
        let resolved = resolve_tar_exe_path(system_directory_path().as_deref());
        assert!(resolved.is_absolute());
        assert_eq!(resolved.file_name().and_then(|n| n.to_str()), Some("tar.exe"));
    }
}
