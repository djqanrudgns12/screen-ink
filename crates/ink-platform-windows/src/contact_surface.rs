//! 섬과 토스트의 실제 적중 영역에만 두는 입력 전용 소유 팝업.
//! 웹뷰의 투명 여백과 그림자는 그대로 두고, 호버 전의 첫 펜·터치 접촉도 Windows가 적중시킨다.

use ink_domain::geometry::LogicalRect;
use std::cell::Cell;
use std::ptr::{null, null_mut};
use std::rc::Rc;
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::*,
    System::SystemServices::SS_NOTIFY,
    UI::{
        HiDpi::GetDpiForWindow,
        Input::{
            KeyboardAndMouse::{ReleaseCapture, SetCapture},
            Pointer::*,
        },
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

struct Contact {
    owner: HWND,
    has_bounds: Cell<bool>,
    pressed: Cell<Option<u32>>,
    report: Box<dyn Fn(&'static str, f64, f64)>,
}

const SYNC_VISIBILITY: u32 = WM_APP + 1;

impl Contact {
    unsafe fn sync_visibility(&self, hwnd: HWND) {
        let owner_ignores = GetWindowLongW(self.owner, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT != 0;
        let show = self.has_bounds.get()
            && IsWindowVisible(self.owner) != 0
            && (owner_ignores || self.pressed.get().is_some());
        if show != (IsWindowVisible(hwnd) != 0) {
            ShowWindow(hwnd, if show { SW_SHOWNOACTIVATE } else { SW_HIDE });
        }
    }

    fn cancel(&self) {
        if self.pressed.take().is_some() {
            (self.report)("cancel", 0.0, 0.0);
        }
    }

    unsafe fn report_at(&self, phase: &'static str, mut screen: POINT) {
        let dpi = GetDpiForWindow(self.owner);
        if dpi != 0 && ScreenToClient(self.owner, &mut screen) != 0 {
            let scale = 96.0 / f64::from(dpi);
            (self.report)(
                phase,
                f64::from(screen.x) * scale,
                f64::from(screen.y) * scale,
            );
        } else {
            self.cancel();
        }
    }
}

unsafe extern "system" fn procedure(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _: usize,
    data: usize,
) -> LRESULT {
    ffi_guard!("contact_surface", 0, {
        // 상태는 소유 창과 같은 UI 스레드에서만 접근하고 WM_NCDESTROY에서 회수한다.
        // ShowWindow와 입력 콜백은 창 절차에 재진입할 수 있다.
        let ptr = data as *const Contact;
        Rc::increment_strong_count(ptr);
        let state = Rc::from_raw(ptr);
        let id = u32::from(w as u16);
        match msg {
            SYNC_VISIBILITY => {
                if w != 0 {
                    state.has_bounds.set(l != 0);
                }
                state.sync_visibility(hwnd);
                return 0;
            }
            WM_NCHITTEST => return HTCLIENT as isize,
            WM_MOUSEACTIVATE => return MA_NOACTIVATE as isize,
            WM_POINTERACTIVATE => return PA_NOACTIVATE as isize,
            WM_POINTERDOWN | WM_POINTERUP | WM_POINTERUPDATE => {
                let mut info: POINTER_INFO = std::mem::zeroed();
                if GetPointerInfo(id, &mut info) == 0
                    || info.pointerFlags & POINTER_FLAG_CANCELED != 0
                {
                    if state.pressed.get() == Some(id) {
                        state.cancel();
                        state.sync_visibility(hwnd);
                    }
                    return 0;
                }
                if matches!(info.pointerType, PT_TOUCH | PT_PEN)
                    && info.pointerFlags & POINTER_FLAG_PRIMARY != 0
                {
                    if msg == WM_POINTERDOWN && info.pointerFlags & POINTER_FLAG_FIRSTBUTTON != 0 {
                        state.pressed.set(Some(id));
                        state.report_at("down", info.ptPixelLocation);
                    } else if msg == WM_POINTERUP && state.pressed.get() == Some(id) {
                        state.report_at("up", info.ptPixelLocation);
                        state.pressed.set(None);
                        state.sync_visibility(hwnd);
                    }
                    return 0;
                }
            }
            WM_POINTERCAPTURECHANGED if state.pressed.get() == Some(id) => {
                state.cancel();
                state.sync_visibility(hwnd);
            }
            // 마우스도 첫 호버 틱보다 빨리 눌릴 수 있다. 포인터를 처리한 경우의 승격 클릭은 발생시키지 않는다.
            WM_LBUTTONDOWN | WM_LBUTTONUP => {
                let mut pt = POINT {
                    x: l as i16 as i32,
                    y: (l >> 16) as i16 as i32,
                };
                if ClientToScreen(hwnd, &mut pt) == 0 {
                    state.cancel();
                    return 0;
                }
                if msg == WM_LBUTTONDOWN {
                    SetCapture(hwnd);
                    state.pressed.set(Some(u32::MAX));
                    state.report_at("down", pt);
                } else if state.pressed.get() == Some(u32::MAX) {
                    state.report_at("up", pt);
                    state.pressed.set(None);
                    ReleaseCapture();
                    state.sync_visibility(hwnd);
                }
                return 0;
            }
            WM_CAPTURECHANGED if state.pressed.get() == Some(u32::MAX) => {
                state.cancel();
                state.sync_visibility(hwnd);
            }
            WM_SHOWWINDOW if w == 0 => state.cancel(),
            WM_NCDESTROY => drop(Rc::from_raw(ptr)),
            _ => {}
        }
        DefSubclassProc(hwnd, msg, w, l)
    })
}

/// 터치·펜이 없는 데스크톱은 기존 마우스 창만 사용한다. 표시·배치가 바뀔 때 다시 확인한다.
pub fn has_digitizer() -> bool {
    let devices = unsafe { GetSystemMetrics(SM_DIGITIZER) } as u32;
    devices & (NID_INTEGRATED_TOUCH | NID_EXTERNAL_TOUCH | NID_INTEGRATED_PEN | NID_EXTERNAL_PEN)
        != 0
}

/// UI 스레드에서 호출한다. 소유 창이 파괴될 때 Windows가 이 팝업도 함께 파괴한다.
pub fn create(
    owner: isize,
    report: impl Fn(&'static str, f64, f64) + 'static,
) -> std::io::Result<isize> {
    let owner = owner as HWND;
    unsafe {
        let class = windows_sys::w!("STATIC");
        let hwnd = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            class,
            null(),
            WS_POPUP | SS_NOTIFY,
            0,
            0,
            0,
            0,
            owner,
            null_mut(),
            null_mut(),
            null(),
        );
        if hwnd.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        let state = Rc::new(Contact {
            has_bounds: Cell::new(false),
            owner,
            pressed: Cell::new(None),
            report: Box::new(report),
        });
        if SetWindowSubclass(
            hwnd,
            Some(procedure),
            1,
            (&*state as *const Contact) as usize,
        ) == 0
        {
            let error = std::io::Error::last_os_error();
            DestroyWindow(hwnd);
            return Err(error);
        }
        let _ = Rc::into_raw(state);
        Ok(hwnd as isize)
    }
}

/// 웹뷰가 마우스 입력을 받기 시작하면 진행 중인 접촉이 끝난 뒤 입력 창을 숨긴다.
pub fn owner_input_changed(surface: isize) {
    unsafe {
        SendMessageW(surface as HWND, SYNC_VISIBILITY, 0, 0);
    }
}

/// 소유 창 클라이언트의 논리 사각형을 현재 배율로 환산한다. 실패하면 이전 적중 영역을 숨긴다.
pub fn place(surface: isize, rects: &[LogicalRect]) -> std::io::Result<()> {
    let hwnd = surface as HWND;
    unsafe {
        let owner = GetWindow(hwnd, GW_OWNER);
        if rects.is_empty() || IsWindowVisible(owner) == 0 {
            SendMessageW(hwnd, SYNC_VISIBILITY, 1, 0);
            return Ok(());
        }
        let mut origin = POINT { x: 0, y: 0 };
        let mut client: RECT = std::mem::zeroed();
        let mut ok =
            ClientToScreen(owner, &mut origin) != 0 && GetClientRect(owner, &mut client) != 0;
        let scale = f64::from(GetDpiForWindow(owner)) / 96.0;
        ok &= scale > 0.0;
        let region = CreateRectRgn(0, 0, 0, 0);
        ok &= !region.is_null();
        for r in rects {
            if !ok {
                break;
            }
            let piece = CreateRectRgn(
                ((r.x * scale).floor() as i32).clamp(0, client.right),
                ((r.y * scale).floor() as i32).clamp(0, client.bottom),
                (((r.x + r.w) * scale).ceil() as i32).clamp(0, client.right),
                (((r.y + r.h) * scale).ceil() as i32).clamp(0, client.bottom),
            );
            ok = !piece.is_null() && CombineRgn(region, region, piece, RGN_OR) != ERROR;
            if !piece.is_null() {
                DeleteObject(piece);
            }
        }
        if ok && SetWindowRgn(hwnd, region, 0) != 0 {
            // SetWindowRgn 성공 뒤에는 시스템이 region을 소유한다.
            if SetWindowPos(
                hwnd,
                null_mut(),
                origin.x,
                origin.y,
                client.right,
                client.bottom,
                SWP_NOACTIVATE | SWP_NOZORDER,
            ) != 0
            {
                SendMessageW(hwnd, SYNC_VISIBILITY, 1, 1);
                return Ok(());
            }
        } else if !region.is_null() {
            DeleteObject(region);
        }
        let error = std::io::Error::last_os_error();
        SendMessageW(hwnd, SYNC_VISIBILITY, 1, 0);
        Err(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_contact_has_native_targets_before_hover_and_no_target_in_the_gap() {
        // 별도 테스트 창만 조회한다. 실제 사용자의 커서나 터치를 움직이지 않는다.
        unsafe {
            let owner = CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW,
                windows_sys::w!("STATIC"),
                null(),
                WS_POPUP,
                -20000,
                -20000,
                256,
                128,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            );
            assert!(!owner.is_null());
            struct Owner(HWND);
            impl Drop for Owner {
                fn drop(&mut self) {
                    unsafe {
                        DestroyWindow(self.0);
                    }
                }
            }
            let owner_guard = Owner(owner);
            ShowWindow(owner, SW_SHOWNOACTIVATE);
            let surface = create(owner as isize, |_, _, _| {}).unwrap();
            place(
                surface,
                &[
                    LogicalRect {
                        x: 5.0,
                        y: 5.0,
                        w: 10.0,
                        h: 10.0,
                    },
                    LogicalRect {
                        x: 30.0,
                        y: 5.0,
                        w: 10.0,
                        h: 10.0,
                    },
                ],
            )
            .unwrap();
            assert_ne!(IsWindowVisible(surface as HWND), 0);
            let region = CreateRectRgn(0, 0, 0, 0);
            let kind = GetWindowRgn(surface as HWND, region);
            let scale = f64::from(GetDpiForWindow(owner)) / 96.0;
            let hit = |x: f64| PtInRegion(region, (x * scale) as i32, (10.0 * scale) as i32) != 0;
            let hits = [hit(10.0), hit(22.0), hit(35.0)];
            DeleteObject(region);
            assert_eq!(kind, COMPLEXREGION);
            assert_eq!(hits, [true, false, true]);
            // 표시 중인 카드가 이동하면 이전 위치의 접촉 영역도 함께 사라진다.
            assert_ne!(
                SetWindowPos(
                    owner,
                    null_mut(),
                    -19000,
                    -19500,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER
                ),
                0
            );
            place(
                surface,
                &[LogicalRect {
                    x: 5.0,
                    y: 5.0,
                    w: 10.0,
                    h: 10.0,
                }],
            )
            .unwrap();
            let mut origin = POINT { x: 0, y: 0 };
            let mut surface_rect: RECT = std::mem::zeroed();
            assert_ne!(ClientToScreen(owner, &mut origin), 0);
            assert_ne!(GetWindowRect(surface as HWND, &mut surface_rect), 0);
            assert_eq!((surface_rect.left, surface_rect.top), (origin.x, origin.y));
            place(surface, &[]).unwrap();
            assert_eq!(IsWindowVisible(surface as HWND), 0);
            drop(owner_guard);
            assert_eq!(IsWindow(surface as HWND), 0);
        }
    }
}
