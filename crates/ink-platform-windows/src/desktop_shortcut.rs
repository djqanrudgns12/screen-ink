//! MSIX판 바탕화면 바로가기(앱이 직접 만든다).
//!
//! 매니페스트 `desktop7:Shortcut`은 설치 폴더의 exe를 직접 가리켜, 눌렀을 때 패키지 정체성 없이 실행될 수 있고
//! Windows 10 22H2에서는 만들어지지도 않는다. 그래서 시작 메뉴 항목과 같은 `shell:AppsFolder\<AUMID>` 항목을
//! 가리키는 바로가기를 앱이 만든다 — 늘 패키지로 활성화되고, 아이콘도 업데이트 뒤 패키지에서 다시 읽힌다.
//!
//! 셸 이름 공간을 거치는 호출이라 UI 스레드나 `Ink` 잠금 안에서 부르지 않는다(작업 스레드 전용).

use std::path::PathBuf;
use windows::core::{Interface, PCWSTR};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
    COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::{FOLDERID_Desktop, IShellLinkW, SHGetKnownFolderPath, SHParseDisplayName, ShellLink, KF_FLAG_DEFAULT};

/// 바탕화면에 만드는 파일 이름. NSIS판(`Shookshok.lnk`)과 겹치지 않게 시작 메뉴 표시 이름을 쓴다.
pub const SHORTCUT_FILE_NAME: &str = "슉쇽 (ShookShok).lnk";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 이 스레드에서 COM을 연 경우에만 닫는다(이미 다른 모드로 열려 있으면 그대로 쓴다).
struct ComScope(bool);

impl ComScope {
    fn enter() -> Self {
        // SAFETY: 현재 작업 스레드에서 COM을 STA로 연다. 성공(S_OK·S_FALSE)일 때만 Drop에서 짝을 맞춘다.
        Self(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
    }
}

impl Drop for ComScope {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: 같은 스레드에서 성공한 `CoInitializeEx`와 짝을 맞춘다.
            unsafe { CoUninitialize() };
        }
    }
}

/// 현재 사용자 바탕화면의 바로가기 경로.
pub fn path() -> Option<PathBuf> {
    // SAFETY: 알려진 폴더 경로를 받아 문자열로 복사한 뒤 셸 할당자로 해제한다.
    unsafe {
        let raw = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None).ok()?;
        let dir = raw.to_string();
        CoTaskMemFree(Some(raw.as_ptr().cast()));
        Some(PathBuf::from(dir.ok()?).join(SHORTCUT_FILE_NAME))
    }
}

/// 바탕화면에 바로가기가 있는지.
pub fn exists() -> bool {
    path().is_some_and(|p| p.is_file())
}

/// `shell:AppsFolder\<aumid>`를 가리키는 바로가기를 바탕화면에 만든다(이미 있으면 덮어쓴다).
pub fn create(aumid: &str) -> Result<(), String> {
    if aumid.is_empty() || !aumid.contains('!') {
        return Err(format!("invalid AUMID: {aumid}"));
    }
    let target = path().ok_or("desktop folder not found")?;
    let _com = ComScope::enter();
    let parse_name = wide(&format!("shell:AppsFolder\\{aumid}"));
    let target_w = wide(&target.to_string_lossy());
    // SAFETY: 같은 스레드의 COM 안에서 셸 링크를 만들고, 파싱한 PIDL은 링크에 복사한 뒤 바로 해제한다.
    unsafe {
        let mut pidl: *mut ITEMIDLIST = std::ptr::null_mut();
        SHParseDisplayName(PCWSTR(parse_name.as_ptr()), None, &mut pidl, 0, None).map_err(|e| format!("parse AppsFolder item: {e}"))?;
        let link: windows::core::Result<IShellLinkW> = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER);
        let result = link.and_then(|link| {
            link.SetIDList(pidl)?;
            link.cast::<IPersistFile>()?.Save(PCWSTR(target_w.as_ptr()), true)
        });
        CoTaskMemFree(Some(pidl.cast_const().cast()));
        result.map_err(|e| format!("save shortcut: {e}"))
    }
}

/// 바탕화면 바로가기를 지운다(없으면 그대로 성공).
pub fn remove() -> Result<(), String> {
    let Some(target) = path() else { return Ok(()) };
    match std::fs::remove_file(&target) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("remove shortcut: {e}")),
    }
}

/// 현재 프로세스의 앱 사용자 모델 ID(`PackageFamilyName!AppId`). 패키지가 아니면 `None`.
pub fn current_aumid() -> Option<String> {
    crate::package::current_application_user_model_id()
}
