//! 시작 마법사 창 가시성·포그라운드 승격·네이티브 오류 대화상자(Windows 전용).
//!
//! `events.rs`와 분리해 마법사 창 생명주기 전용 Win32 호출만 보관한다.

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    FlashWindowEx, GetForegroundWindow, IsIconic, MessageBoxW, SetWindowPos, ShowWindow,
    FLASHWINFO, FLASHW_TIMERNOFG, FLASHW_TRAY, HWND_NOTOPMOST, HWND_TOPMOST, MB_ICONERROR,
    MB_OK, MB_SETFOREGROUND, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_RESTORE,
};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 대상 HWND가 현재 전경 창인지 확인한다.
pub fn is_window_foreground(hwnd: isize) -> bool {
    if hwnd == 0 {
        return false;
    }
    // SAFETY: 현재 전경 창 핸들과 정수 값만 비교한다.
    unsafe { GetForegroundWindow() == hwnd as HWND }
}

/// DWM에 의해 창이 숨겨졌는지(`DWMWA_CLOAKED != 0`, 가상 데스크톱 전환 등) 확인한다.
pub fn is_window_cloaked(hwnd: isize) -> bool {
    if hwnd == 0 {
        return false;
    }
    crate::screen::cloaked(hwnd as HWND)
}

/// 시작 마법사를 앞으로 올린다.
///
/// 전경 잠금으로 OS가 포그라운드 승격을 거부해 `GetForegroundWindow() != hwnd`이면 `false`를 반환하며,
/// 이때 다른 창 뒤에 묻히지 않도록 일시적으로 `HWND_TOPMOST` + 작업 표시줄 플래시(`FLASHW_TRAY`)를 건다.
/// 호출자는 포커스 획득 시 또는 5초 뒤 [`demote_wizard_topmost`]를 호출해야 한다.
pub fn promote_wizard_foreground(hwnd: isize) -> bool {
    if hwnd == 0 {
        return false;
    }
    let target = hwnd as HWND;
    // SAFETY: 유효한 자체 창 HWND에 대해 최소화 복원만 먼저 시도한다.
    unsafe {
        if IsIconic(target) != 0 {
            let _ = ShowWindow(target, SW_RESTORE);
        }
    }
    let _ = crate::events::focus_window(hwnd);
    if is_window_foreground(hwnd) {
        return true;
    }
    // SAFETY: 포그라운드 획득 실패 시 가려짐 방지를 위해 일시 최상위(TOPMOST)와 작업 표시줄 알림만 건다.
    unsafe {
        let _ = SetWindowPos(
            target,
            HWND_TOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
        let info = FLASHWINFO {
            cbSize: std::mem::size_of::<FLASHWINFO>() as u32,
            hwnd: target,
            dwFlags: FLASHW_TRAY | FLASHW_TIMERNOFG,
            uCount: 3,
            dwTimeout: 0,
        };
        let _ = FlashWindowEx(&info);
    }
    false
}

/// 일시적으로 올렸던 `HWND_TOPMOST`를 해제한다(`HWND_NOTOPMOST`).
pub fn demote_wizard_topmost(hwnd: isize) {
    if hwnd == 0 {
        return;
    }
    // SAFETY: 자체 마법사 창 HWND의 z-order 최상위 플래그만 해제한다.
    unsafe {
        let _ = SetWindowPos(
            hwnd as HWND,
            HWND_NOTOPMOST,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

/// WebView2 누락 등 마법사 창 생성 자체가 실패했을 때 네이티브 오류 대화상자를 띄운다.
pub fn show_native_error_dialog(title: &str, message: &str) {
    let title_w = wide(title);
    let message_w = wide(message);
    // SAFETY: NUL 종료 UTF-16 문자열을 소유자 없는 모달 메시지 상자에 전달한다.
    unsafe {
        let _ = MessageBoxW(
            std::ptr::null_mut(),
            message_w.as_ptr(),
            title_w.as_ptr(),
            MB_OK | MB_ICONERROR | MB_SETFOREGROUND,
        );
    }
}
