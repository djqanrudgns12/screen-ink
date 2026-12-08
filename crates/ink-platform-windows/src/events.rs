//! 시스템 사건(잠금·절전·디스플레이 변경·테마)과 보안 데스크톱·캡처 제외(R-SYS-3, R-UI-5).
//! 사건은 숨은 최상위 창 하나(전용 스레드 + 메시지 루프)로 받는다 — 방송 메시지는 메시지 전용 창에 오지 않는다.

use ink_app::SystemEvent;
use std::collections::HashMap;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Power::{RegisterPowerSettingNotification, UnregisterPowerSettingNotification, POWERBROADCAST_SETTING};
use windows_sys::Win32::System::RemoteDesktop::{
    WTSRegisterSessionNotification, WTSUnRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
};
use windows_sys::Win32::System::StationsAndDesktops::{CloseDesktop, GetUserObjectInformationW, OpenInputDesktop, UOI_NAME};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, PostMessageW, PostQuitMessage, RegisterClassW,
    SetWindowDisplayAffinity, TranslateMessage, DEVICE_NOTIFY_WINDOW_HANDLE, MSG, WNDCLASSW,
};

const WM_CLOSE: u32 = 0x0010;
const WM_DESTROY: u32 = 0x0002;
const WM_DISPLAYCHANGE: u32 = 0x007E;
const WM_SETTINGCHANGE: u32 = 0x001A;
const WM_DPICHANGED: u32 = 0x02E0;
const WM_WTSSESSION_CHANGE: u32 = 0x02B1;
const WM_POWERBROADCAST: u32 = 0x0218;
const WTS_CONSOLE_CONNECT: usize = 0x1;
const WTS_CONSOLE_DISCONNECT: usize = 0x2;
const WTS_REMOTE_CONNECT: usize = 0x3;
const WTS_REMOTE_DISCONNECT: usize = 0x4;
const WTS_SESSION_LOGOFF: usize = 0x6;
const WTS_SESSION_LOCK: usize = 0x7;
const WTS_SESSION_UNLOCK: usize = 0x8;
const SPI_SETWORKAREA: usize = 0x002F;
const SPI_SETLOGICALDPIOVERRIDE: usize = 0x009F;
const PBT_APMSUSPEND: usize = 0x4;
const PBT_APMRESUMESUSPEND: usize = 0x7;
const PBT_APMRESUMEAUTOMATIC: usize = 0x12;
const PBT_POWERSETTINGCHANGE: usize = 0x8013;
const WDA_NONE: u32 = 0x0;
const WDA_EXCLUDEFROMCAPTURE: u32 = 0x11;

const GUID_CONSOLE_DISPLAY_STATE: GUID = GUID {
    data1: 0x6FE6_9556,
    data2: 0x704A,
    data3: 0x47A0,
    data4: [0x8F, 0x24, 0xC2, 0x8D, 0x93, 0x6F, 0xDA, 0x47],
};

static PREV_DISPLAY_STATE: AtomicU32 = AtomicU32::new(u32::MAX);
static EVENT_HWND: AtomicIsize = AtomicIsize::new(0);

type Callback = Box<dyn Fn(SystemEvent) + Send + Sync>;
static CALLBACK: OnceLock<Callback> = OnceLock::new();

fn guid_eq(a: &GUID, b: &GUID) -> bool {
    a.data1 == b.data1 && a.data2 == b.data2 && a.data3 == b.data3 && a.data4 == b.data4
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn fire(ev: SystemEvent) {
    if let Some(cb) = CALLBACK.get() {
        cb(ev);
    }
}

pub(crate) fn map_wts_event(w: usize, session_locked: bool) -> Option<SystemEvent> {
    match w {
        WTS_SESSION_LOCK | WTS_CONSOLE_DISCONNECT | WTS_REMOTE_DISCONNECT | WTS_SESSION_LOGOFF => Some(SystemEvent::Lock),
        WTS_SESSION_UNLOCK => Some(SystemEvent::Unlock),
        WTS_CONSOLE_CONNECT | WTS_REMOTE_CONNECT => (!session_locked).then_some(SystemEvent::Unlock),
        _ => None,
    }
}

pub(crate) fn map_setting_change(w: usize, area: &str) -> Option<SystemEvent> {
    if area == "ImmersiveColorSet" {
        return Some(SystemEvent::ThemeChange);
    }
    if w == SPI_SETWORKAREA || w == SPI_SETLOGICALDPIOVERRIDE || (w == 0 && area.is_empty()) {
        return Some(SystemEvent::DisplayChange);
    }
    None
}

unsafe extern "system" fn wndproc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    ffi_guard!("events_wndproc", unsafe { DefWindowProcW(h, msg, w, l) }, {
        match msg {
            WM_DISPLAYCHANGE | WM_DPICHANGED => fire(SystemEvent::DisplayChange),
            WM_SETTINGCHANGE => {
                // 테마 변경과 작업 영역·DPI 관련 변경만 반영해 무관한 설정 변경의 불필요한 재탐색을 막는다.
                let area = if l != 0 { read_wide(l as *const u16) } else { String::new() };
                if let Some(ev) = map_setting_change(w, &area) {
                    fire(ev);
                }
            }
            WM_WTSSESSION_CHANGE => {
                let locked = matches!(w, WTS_CONSOLE_CONNECT | WTS_REMOTE_CONNECT) && secure_desktop_active();
                if let Some(ev) = map_wts_event(w, locked) {
                    fire(ev);
                }
            }
            WM_CLOSE => {
                EVENT_HWND.compare_exchange(h as isize, 0, Ordering::AcqRel, Ordering::Acquire).ok();
                WTSUnRegisterSessionNotification(h);
                DestroyWindow(h);
                return 0;
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                return 0;
            }
            WM_POWERBROADCAST => {
                match w {
                    PBT_APMSUSPEND => fire(SystemEvent::Suspend),
                    PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND => fire(SystemEvent::Resume),
                    PBT_POWERSETTINGCHANGE if l != 0 => {
                        // SAFETY: `PBT_POWERSETTINGCHANGE`의 `lParam`은 `POWERBROADCAST_SETTING*`이며, `Data`는 가변 길이 바이트 버퍼다.
                        let setting_ptr = l as *const POWERBROADCAST_SETTING;
                        let setting = &*setting_ptr;
                        if guid_eq(&setting.PowerSetting, &GUID_CONSOLE_DISPLAY_STATE) && setting.DataLength >= 4 {
                            let next = std::ptr::read_unaligned(std::ptr::addr_of!((*setting_ptr).Data).cast::<u32>());
                            let prev = PREV_DISPLAY_STATE.swap(next, Ordering::AcqRel);
                            // 등록 직후 OS가 즉시 보내는 초기 현재 상태(`prev == u32::MAX`)는 무시하고 꺼짐(0/2) -> 켜짐(1) 전환만 발행한다.
                            if prev != u32::MAX && prev != 1 && next == 1 {
                                fire(SystemEvent::Resume);
                            }
                        }
                    }
                    _ => {}
                }
                return 1;
            }
            _ => {}
        }
        DefWindowProcW(h, msg, w, l)
    })
}

unsafe fn read_wide(p: *const u16) -> String {
    let mut n = 0;
    while n < 256 && *p.add(n) != 0 {
        n += 1;
    }
    String::from_utf16_lossy(std::slice::from_raw_parts(p, n))
}

/// 사건 듣기를 시작한다(한 번만). `cb`는 메시지 스레드에서 불리므로 빨리 돌아와야 한다.
pub fn listen(cb: impl Fn(SystemEvent) + Send + Sync + 'static) -> bool {
    if CALLBACK.set(Box::new(cb)).is_err() {
        return false;
    }
    std::thread::Builder::new()
        .name("screen-ink-system-events".into())
        .spawn(|| {
            // SAFETY: 창 클래스·창·메시지 루프는 이 스레드 안에서만 쓴다.
            unsafe {
                let inst = GetModuleHandleW(null());
                let class = wide("ScreenInkSystemEvents");
                let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst, lpszClassName: class.as_ptr(), ..std::mem::zeroed() };
                RegisterClassW(&wc);
                // 보이지 않는 최상위 창(WS_OVERLAPPED, 크기 0) — 방송 메시지를 받으려면 최상위여야 한다
                let hwnd = CreateWindowExW(0, class.as_ptr(), class.as_ptr(), 0, 0, 0, 0, 0, null_mut(), null_mut(), inst, null());
                if hwnd.is_null() {
                    log::warn!("system event window failed");
                    return;
                }
                EVENT_HWND.store(hwnd as isize, Ordering::Release);
                WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
                let power_handle = RegisterPowerSettingNotification(hwnd.cast(), &GUID_CONSOLE_DISPLAY_STATE, DEVICE_NOTIFY_WINDOW_HANDLE);
                let mut msg: MSG = std::mem::zeroed();
                while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                if power_handle != 0 {
                    UnregisterPowerSettingNotification(power_handle);
                }
                if EVENT_HWND.swap(0, Ordering::AcqRel) != 0 {
                    WTSUnRegisterSessionNotification(hwnd);
                    DestroyWindow(hwnd);
                }
            }
        })
        .is_ok()
}

/// 시스템 사건 수신 창과 메시지 루프를 종료한다.
pub fn shutdown() {
    let raw = EVENT_HWND.swap(0, Ordering::AcqRel);
    if raw != 0 {
        // SAFETY: `listen`이 만든 숨김 메시지 창에 종료 메시지를 보낸다.
        unsafe {
            let _ = PostMessageW(raw as HWND, WM_CLOSE, 0, 0);
        }
    }
}

/// UAC·잠금 화면 같은 보안 데스크톱이 입력을 쥐고 있는지. 입력 데스크톱을 못 열거나 이름이 Default가 아니면 true.
pub fn secure_desktop_active() -> bool {
    // SAFETY: 데스크톱 핸들은 열고 바로 닫는다. 이름 버퍼 크기를 함께 넘긴다.
    unsafe {
        let desk = OpenInputDesktop(0, 0, 0x0001 /* DESKTOP_READOBJECTS */);
        if desk.is_null() {
            return true;
        }
        let mut name = [0u16; 64];
        let mut needed = 0u32;
        let ok = GetUserObjectInformationW(desk, UOI_NAME, name.as_mut_ptr().cast(), (name.len() * 2) as u32, &mut needed) != 0;
        CloseDesktop(desk);
        if !ok {
            return false;
        }
        let len = name.iter().position(|&c| c == 0).unwrap_or(name.len());
        !String::from_utf16_lossy(&name[..len]).eq_ignore_ascii_case("Default")
    }
}

/// 오버레이 창을 Win32로 직접 보이기·숨기기. Tauri의 숨기기는 WebView2 컨트롤러 표시 상태까지 꺼서
/// 렌더러를 멈추고, 보일 때 깨우는 데 창마다 수십 ms가 든다. 여기서는 창만 숨겨 웹뷰는 계속 '보이는 중'으로 두어,
/// 숨은 동안에도 다음 정지 이미지를 받아 그려 둘 수 있게 한다(진입 시간 M1).
pub fn set_window_shown(hwnd: isize, show: bool) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowPos, ShowWindow, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_HIDE};
    // SAFETY: 창 핸들 하나의 표시 상태만 바꾼다.
    unsafe {
        if show {
            SetWindowPos(hwnd as HWND, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) != 0
        } else {
            // `ShowWindow(SW_HIDE)`는 이전 가시성을 반환하므로 이미 숨겨진 창에서도 오류가 아니다.
            let _ = ShowWindow(hwnd as HWND, SW_HIDE);
            true
        }
    }
}

/// 키 입력을 받도록 앞으로(단축키 또는 마우스 훅 경로에서 전경 잠금을 우회해 `DrawOverlay`에 포커스를 준다).
pub fn focus_window(hwnd: isize) -> bool {
    use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, GetForegroundWindow, GetWindowThreadProcessId, IsHungAppWindow, SetForegroundWindow,
    };
    let target = hwnd as HWND;
    // SAFETY: 대상 창 핸들과 현재 포그라운드 창 스레드 간 입력 연결만 잠시 붙였다 뗀다.
    unsafe {
        if SetForegroundWindow(target) != 0 {
            return true;
        }
        let fg = GetForegroundWindow();
        if fg.is_null() || IsHungAppWindow(fg) != 0 {
            return false;
        }
        let fg_tid = GetWindowThreadProcessId(fg, null_mut());
        let my_tid = GetCurrentThreadId();
        if fg_tid != 0 && fg_tid != my_tid && AttachThreadInput(my_tid, fg_tid, 1) != 0 {
            let _ = BringWindowToTop(target);
            let ok = SetForegroundWindow(target) != 0;
            let _ = AttachThreadInput(my_tid, fg_tid, 0);
            return ok;
        }
        false
    }
}

/// 창 캡처를 열기 직전 전경에 있던 외부 창. 창 제목은 읽지 않는다.
pub struct ForegroundWindow {
    hwnd: isize,
    process: u32,
    thread: u32,
}

impl ForegroundWindow {
    pub fn current_external() -> Option<Self> {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
        let mut process = 0;
        // SAFETY: 전경 창의 핸들과 스레드·프로세스 번호를 읽기만 한다.
        let (hwnd, thread) = unsafe {
            let hwnd = GetForegroundWindow();
            (hwnd, GetWindowThreadProcessId(hwnd, &mut process))
        };
        (thread != 0 && process != 0 && process != std::process::id()).then_some(Self { hwnd: hwnd as isize, process, thread })
    }

    /// 캡처 창이 여전히 입력을 받는 경우에만 창을 돌려준다. 사용자가 그 사이 다른 창을 열었다면 그대로 둔다.
    pub fn restore_from(self, capture_windows: impl IntoIterator<Item = isize>) {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindowVisible};
        // SAFETY: 현재 전경 창과 보관했던 창의 표시 상태·소유자를 읽는다.
        unsafe {
            let active = GetForegroundWindow() as isize;
            if !capture_windows.into_iter().any(|hwnd| hwnd == active) {
                return;
            }
            let hwnd = self.hwnd as HWND;
            let mut process = 0;
            if GetWindowThreadProcessId(hwnd, &mut process) != self.thread
                || process != self.process
                || IsWindowVisible(hwnd) == 0
                || IsIconic(hwnd) != 0
                || crate::screen::cloaked(hwnd)
            {
                return;
            }
        }
        focus_window(self.hwnd);
    }
}

static OWN_EXCLUDED: crate::magnifier::ExcludedWindowRegistry = crate::magnifier::ExcludedWindowRegistry::new();

/// 직접 `SetWindowDisplayAffinity`를 다루는 모듈에서 캡처 제외 창 등록 상태를 동기화한다.
pub fn record_capture_excluded(hwnd: isize, exclude: bool) {
    OWN_EXCLUDED.record(hwnd, exclude);
}

/// 창을 화면 캡처·녹화에서 뺀다(Windows 10 2004+). 섬·팝오버·녹화 테두리·고정 테두리에 쓴다.
pub fn exclude_from_capture(hwnd: isize, exclude: bool) -> bool {
    // SAFETY: 창 핸들 하나에 표시 속성만 바꾼다.
    let ok = unsafe { SetWindowDisplayAffinity(hwnd as HWND, if exclude { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE }) != 0 };
    if ok {
        OWN_EXCLUDED.record(hwnd, exclude);
    }
    ok
}

/// 팝오버를 숨긴 직후 DWM 합성 1프레임이 반영될 때까지 기다려 닫히는 잔상 촬영을 막는다.
pub fn settle_window_hide_for_capture() {
    let started = Instant::now();
    // SAFETY: 인자 없는 DWM VSync 대기 호출.
    let dwm_ok = unsafe { DwmFlush() } >= 0;
    if crate::chrome::should_fallback_sleep_after_dwm(dwm_ok, started.elapsed()) {
        std::thread::sleep(Duration::from_millis(32));
    }
}

/// Phase 0 실측용 Win32 커서·히트 창 진단 표본(핫패스 외 진입/종료/1Hz 샘플링에만 사용).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CursorProbe {
    pub flags: u32,
    pub kind: &'static str,
    pub hit_hwnd: isize,
    pub hit_pid: u32,
    pub hit_class: String,
    pub is_self: bool,
}

/// 현재 전역 OS 커서 모양과 `WindowFromPoint` 대상 창을 읽는다(모달/블로킹 없음).
pub fn cursor_probe() -> CursorProbe {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetCursorInfo, GetWindowThreadProcessId, LoadCursorW, WindowFromPoint, CURSORINFO, IDC_APPSTARTING, IDC_ARROW, IDC_HAND,
        IDC_IBEAM, IDC_WAIT,
    };
    let me = std::process::id();
    // SAFETY: Win32 커서 상태·히트 창 클래스 읽기 전용 질의.
    unsafe {
        let mut ci: CURSORINFO = std::mem::zeroed();
        ci.cbSize = std::mem::size_of::<CURSORINFO>() as u32;
        if GetCursorInfo(&mut ci) == 0 {
            return CursorProbe { flags: 0, kind: "Err", hit_hwnd: 0, hit_pid: 0, hit_class: String::new(), is_self: false };
        }
        let kind = if ci.flags == 0 {
            "Hidden"
        } else if ci.hCursor == LoadCursorW(null_mut(), IDC_ARROW) {
            "Arrow"
        } else if ci.hCursor == LoadCursorW(null_mut(), IDC_IBEAM) {
            "IBeam"
        } else if ci.hCursor == LoadCursorW(null_mut(), IDC_HAND) {
            "Hand"
        } else if ci.hCursor == LoadCursorW(null_mut(), IDC_APPSTARTING) {
            "AppStarting"
        } else if ci.hCursor == LoadCursorW(null_mut(), IDC_WAIT) {
            "Wait"
        } else {
            "Other"
        };
        let hit = WindowFromPoint(POINT { x: ci.ptScreenPos.x, y: ci.ptScreenPos.y });
        let mut hit_pid = 0u32;
        let hit_class = if !hit.is_null() {
            GetWindowThreadProcessId(hit, &mut hit_pid);
            let mut buf = [0u16; 128];
            let len = GetClassNameW(hit, buf.as_mut_ptr(), buf.len() as i32);
            if len > 0 {
                String::from_utf16_lossy(&buf[..len as usize])
            } else {
                String::new()
            }
        } else {
            String::new()
        };
        CursorProbe {
            flags: ci.flags,
            kind,
            hit_hwnd: hit as isize,
            hit_pid,
            hit_class,
            is_self: hit_pid == me,
        }
    }
}

fn is_own_excluded_window(hwnd: isize, my_pid: u32) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowDisplayAffinity, GetWindowThreadProcessId, IsWindow};
    if hwnd == 0 {
        return false;
    }
    // SAFETY: 단일 창 핸들의 생존 여부·소유 PID·표시 제외 속성만 읽기 전용으로 확인한다.
    unsafe {
        let h = hwnd as HWND;
        if IsWindow(h) == 0 {
            return false;
        }
        let mut pid = 0u32;
        let _ = GetWindowThreadProcessId(h, &mut pid);
        if pid != my_pid {
            return false;
        }
        let mut aff = WDA_NONE;
        GetWindowDisplayAffinity(h, &mut aff) != 0 && aff != WDA_NONE
    }
}

#[cfg(test)]
thread_local! {
    static ENUM_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// 호출 중 콜백과 그 데이터가 유효해야 한다.
pub(crate) unsafe fn enum_top_windows(callback: windows_sys::Win32::UI::WindowsAndMessaging::WNDENUMPROC, data: LPARAM) {
    #[cfg(test)]
    ENUM_CALLS.set(ENUM_CALLS.get() + 1);
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::EnumWindows(callback, data) };
}

/// 현재 프로세스의 모든 최상위 창 중 `GetWindowDisplayAffinity != WDA_NONE`인 창(캡처 제외 창)을 OS 열거로 수집한다.
#[cfg(test)]
pub(crate) fn enum_own_capture_excluded_hwnds_via_os() -> Vec<isize> {
    use windows_sys::Win32::Foundation::BOOL;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowDisplayAffinity, GetWindowThreadProcessId};
    struct Ctx {
        pid: u32,
        out: Vec<isize>,
    }
    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
        ffi_guard!("own_capture_excluded_enum", 1, {
            // SAFETY: 호출자가 `EnumWindows` 동안 스택 `Ctx` 포인터를 유효하게 유지한다.
            let ctx = unsafe { &mut *(lparam as *mut Ctx) };
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
            if pid == ctx.pid {
                let mut aff = WDA_NONE;
                if unsafe { GetWindowDisplayAffinity(hwnd, &mut aff) != 0 } && aff != WDA_NONE {
                    ctx.out.push(hwnd as isize);
                }
            }
            1
        })
    }
    let mut ctx = Ctx { pid: std::process::id(), out: Vec::new() };
    // SAFETY: 콜백 완료까지 `ctx`는 스택에 고정된다.
    unsafe {
        enum_top_windows(Some(collect), (&mut ctx as *mut Ctx) as LPARAM);
    }
    ctx.out
}

/// 현재 프로세스의 캡처 제외 등록 창 중 지금도 유효한 핸들을 수집한다(외부 프로세스 창 열거 0회).
/// `WC_MAGNIFIER`가 WDA 우회 확대를 하지 않도록 `MagSetWindowFilterList` 동적 제외 목록에 넣는다.
pub fn own_capture_excluded_hwnds() -> Vec<isize> {
    let me = std::process::id();
    OWN_EXCLUDED.snapshot_verified(|h| is_own_excluded_window(h, me))
}

/// 핀 창을 Alt+Tab 전환 목록에서 제외한다(`WS_EX_TOOLWINDOW`, macOS `IgnoresCycle` 대칭).
pub fn apply_pin_toolwindow(hwnd: isize) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowLongW, SetWindowLongW, GWL_EXSTYLE, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW};
    // SAFETY: 창 핸들 하나의 확장 스타일 비트만 갱신한다.
    unsafe {
        let style = GetWindowLongW(hwnd as HWND, GWL_EXSTYLE);
        if style == 0 {
            return false;
        }
        let next = (style | WS_EX_TOOLWINDOW as i32) & !(WS_EX_APPWINDOW as i32);
        if next == style {
            return true;
        }
        SetWindowLongW(hwnd as HWND, GWL_EXSTYLE, next) != 0
    }
}

/// 핀·외부 서식 툴바 창의 위치와 크기를 단일 `SetWindowPos` 호출로 원자 적용한다(8방향 리사이즈 지터 0).
pub fn set_window_rect_atomic(hwnd: isize, x: i32, y: i32, w: i32, h: i32, topmost: bool) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOZORDER};
    let insert_after = if topmost { HWND_TOPMOST } else { null_mut() };
    let mut flags = SWP_NOACTIVATE;
    if !topmost {
        flags |= SWP_NOZORDER;
    }
    // SAFETY: 단일 HWND의 위치·크기만 비활성화로 원자 갱신한다.
    unsafe { SetWindowPos(hwnd as HWND, insert_after, x, y, w.max(1), h.max(1), flags) != 0 }
}

/// 이전 크기를 유지한 채 창 위치만 물리 px `(x, y)`로 옮겨 `WM_DPICHANGED`가 새 크기를 덮어쓰지 않게 한다.
pub fn move_window_nosize(hwnd: isize, x: i32, y: i32, topmost: bool) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowPos, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER};
    if hwnd == 0 {
        return false;
    }
    let insert_after = if topmost { HWND_TOPMOST } else { null_mut() };
    let mut flags = SWP_NOACTIVATE | SWP_NOSIZE;
    if !topmost {
        flags |= SWP_NOZORDER;
    }
    // SAFETY: 단일 HWND의 위치만 비활성화로 갱신한다.
    unsafe { SetWindowPos(hwnd as HWND, insert_after, x, y, 0, 0, flags) != 0 }
}

/// 크기·Z 순서·활성 상태는 그대로 두고 창 왼쪽 위만 물리 px `(x, y)`로 옮긴다(핀 끌기 틱).
pub fn move_window_to(hwnd: isize, x: i32, y: i32) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SetWindowPos, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER};
    if hwnd == 0 {
        return false;
    }
    // SAFETY: 단일 HWND의 위치만 비활성화로 갱신한다.
    unsafe { SetWindowPos(hwnd as HWND, null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) != 0 }
}

/// 좌우 단추 바꿈(`SM_SWAPBUTTON`)을 반영한 주 단추의 물리 가상 키(`GetAsyncKeyState`는 물리 단추를 읽는다).
pub(crate) fn primary_button_vk(swapped: bool) -> u16 {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_LBUTTON, VK_RBUTTON};
    if swapped {
        VK_RBUTTON
    } else {
        VK_LBUTTON
    }
}

/// 주 마우스 단추(왼손잡이 설정이면 물리 오른쪽)를 지금 누르고 있는지(핀 끌기 끝 판정).
pub fn primary_button_down() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON};
    // SAFETY: 읽기 전용 시스템 지표·비동기 단추 상태 조회.
    unsafe {
        let swapped = GetSystemMetrics(SM_SWAPBUTTON) != 0;
        GetAsyncKeyState(i32::from(primary_button_vk(swapped))) < 0
    }
}

const PIN_TOOLBAR_SUBCLASS_ID: usize = 0x5349_5054;
static PIN_TOOLBAR_HWND: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
static PIN_TOOLBAR_NOACTIVATE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

unsafe extern "system" fn pin_toolbar_subclass_proc(
    h: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    uid_subclass: usize,
    _dw_ref_data: usize,
) -> LRESULT {
    use std::sync::atomic::Ordering;
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{MA_NOACTIVATE, WM_MOUSEACTIVATE};
    const WM_NCDESTROY: u32 = 0x0082;

    ffi_guard!("pin_toolbar_subclass_proc", unsafe { DefSubclassProc(h, msg, w, l) }, {
        if msg == WM_MOUSEACTIVATE && PIN_TOOLBAR_NOACTIVATE.load(Ordering::SeqCst) {
            return MA_NOACTIVATE as LRESULT;
        }
        if msg == WM_NCDESTROY {
            let _ = RemoveWindowSubclass(h, Some(pin_toolbar_subclass_proc), uid_subclass);
            let _ = PIN_TOOLBAR_HWND.compare_exchange(h as isize, 0, Ordering::SeqCst, Ordering::SeqCst);
        }
        DefSubclassProc(h, msg, w, l)
    })
}

/// 확장 스타일(`GWL_EXSTYLE`) 변경 후 포커스를 빼앗지 않고 프레임 캐시를 갱신하는 `SetWindowPos` 플래그(A-05·C2-15).
pub const EXSTYLE_FRAMECHANGED_FLAGS: u32 = {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    };
    SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED
};

pub(crate) fn next_exstyle_click_through(style: i32, ignore: bool) -> i32 {
    use windows_sys::Win32::UI::WindowsAndMessaging::WS_EX_TRANSPARENT;
    let bit = WS_EX_TRANSPARENT as i32;
    if ignore {
        style | bit
    } else {
        style & !bit
    }
}

pub(crate) fn next_exstyle_noactivate(style: i32, noactivate: bool) -> i32 {
    use windows_sys::Win32::UI::WindowsAndMessaging::WS_EX_NOACTIVATE;
    let bit = WS_EX_NOACTIVATE as i32;
    if noactivate {
        style | bit
    } else {
        style & !bit
    }
}

/// UI 스레드 단일 진입점: `WS_EX_TRANSPARENT` 비트만 갱신하고 `SWP_FRAMECHANGED`로 캐시를 반영한다(C2-15).
pub fn set_window_click_through(hwnd: isize, ignore: bool) -> Result<(), String> {
    use windows_sys::Win32::Foundation::{GetLastError, SetLastError};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongW, SetWindowLongW, SetWindowPos, GWL_EXSTYLE,
    };
    if hwnd == 0 {
        return Err("invalid hwnd".into());
    }
    // SAFETY: UI 스레드에서 단일 HWND의 `WS_EX_TRANSPARENT` 비트만 토글하고 `SWP_FRAMECHANGED`를 호출한다.
    unsafe {
        SetLastError(0);
        let style = GetWindowLongW(hwnd as HWND, GWL_EXSTYLE);
        if style == 0 && GetLastError() != 0 {
            return Err(std::io::Error::last_os_error().to_string());
        }
        let next = next_exstyle_click_through(style, ignore);
        if next != style {
            SetLastError(0);
            if SetWindowLongW(hwnd as HWND, GWL_EXSTYLE, next) == 0 && GetLastError() != 0 {
                return Err(std::io::Error::last_os_error().to_string());
            }
            if SetWindowPos(hwnd as HWND, null_mut(), 0, 0, 0, 0, EXSTYLE_FRAMECHANGED_FLAGS) == 0 {
                return Err(std::io::Error::last_os_error().to_string());
            }
        }
    }
    Ok(())
}

/// 현재 물리 마우스 버튼(좌·우·가운데) 중 하나라도 눌려 있는지 확인한다(A-05 끌기 통과 판정).
pub fn any_mouse_button_down() -> bool {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, VK_LBUTTON, VK_MBUTTON, VK_RBUTTON,
    };
    // SAFETY: 읽기 전용 키/버튼 비동기 상태 조회.
    unsafe {
        GetAsyncKeyState(i32::from(VK_LBUTTON)) < 0
            || GetAsyncKeyState(i32::from(VK_RBUTTON)) < 0
            || GetAsyncKeyState(i32::from(VK_MBUTTON)) < 0
    }
}

/// 외부 서식 팝업(`ink-pinbar`)을 비활성화 도구 창(`WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE`)으로 만들고
/// `WM_MOUSEACTIVATE -> MA_NOACTIVATE` 서브클래스를 설치해 일반 클릭 시 노트 포커스·텍스트 선택을 보호한다.
pub fn apply_pin_toolbar_window(hwnd: isize) -> bool {
    use std::sync::atomic::Ordering;
    use windows_sys::Win32::UI::Shell::SetWindowSubclass;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongW, SetWindowLongW, SetWindowPos, GWL_EXSTYLE, WS_EX_APPWINDOW,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
    };
    if hwnd == 0 {
        return false;
    }
    // SAFETY: 단일 `ink-pinbar` HWND의 확장 스타일 및 Shell 서브클래스를 메인 스레드에서 갱신한다.
    unsafe {
        let style = GetWindowLongW(hwnd as HWND, GWL_EXSTYLE);
        if style != 0 {
            let next = (style | WS_EX_TOOLWINDOW as i32 | WS_EX_NOACTIVATE as i32) & !(WS_EX_APPWINDOW as i32);
            if next != style {
                let _ = SetWindowLongW(hwnd as HWND, GWL_EXSTYLE, next);
                let _ = SetWindowPos(hwnd as HWND, null_mut(), 0, 0, 0, 0, EXSTYLE_FRAMECHANGED_FLAGS);
            }
        }
        PIN_TOOLBAR_NOACTIVATE.store(true, Ordering::SeqCst);
        if PIN_TOOLBAR_HWND.load(Ordering::SeqCst) != hwnd
            && SetWindowSubclass(hwnd as HWND, Some(pin_toolbar_subclass_proc), PIN_TOOLBAR_SUBCLASS_ID, 0) != 0
        {
            PIN_TOOLBAR_HWND.store(hwnd, Ordering::SeqCst);
        }
    }
    true
}

/// 외부 서식 팝업(`<input>` 글꼴 검색·크기 입력 시에만 `noactivate=false`)의 활성 허용 여부를 전환한다.
pub fn set_pin_toolbar_noactivate(hwnd: isize, noactivate: bool) -> bool {
    use std::sync::atomic::Ordering;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowLongW, SetWindowLongW, SetWindowPos, GWL_EXSTYLE,
    };
    if hwnd == 0 {
        return false;
    }
    PIN_TOOLBAR_NOACTIVATE.store(noactivate, Ordering::SeqCst);
    // SAFETY: 확장 스타일 비트(`WS_EX_NOACTIVATE`) 갱신 후 입력 모드면 전경 포커스를 부여한다.
    let ok = unsafe {
        let style = GetWindowLongW(hwnd as HWND, GWL_EXSTYLE);
        if style == 0 {
            false
        } else {
            let next = next_exstyle_noactivate(style, noactivate);
            if next != style {
                let updated = SetWindowLongW(hwnd as HWND, GWL_EXSTYLE, next) != 0;
                if updated {
                    let _ = SetWindowPos(hwnd as HWND, null_mut(), 0, 0, 0, 0, EXSTYLE_FRAMECHANGED_FLAGS);
                }
                updated
            } else {
                true
            }
        }
    };
    if !noactivate {
        let _ = focus_window(hwnd);
    }
    ok
}

pub enum PopupMenuEntry<'a> {
    Item { id: u32, label: &'a str },
    Separator,
}

pub struct PopupMenuOutcome {
    pub selected: Option<u32>,
    pub host_still_foreground: bool,
}

fn ensure_pin_menu_host() -> Result<HWND, String> {
    use std::sync::Once;
    use windows_sys::Win32::UI::WindowsAndMessaging::{IsWindow, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_OVERLAPPED};

    static CLASS_INIT: Once = Once::new();
    thread_local! {
        static PIN_MENU_HOST: std::cell::Cell<HWND> = const { std::cell::Cell::new(null_mut()) };
    }

    PIN_MENU_HOST.with(|cell| {
        let existing = cell.get();
        // SAFETY: 동일 UI 스레드에서 생성한 HWND 유효성만 조회한다.
        if !existing.is_null() && unsafe { IsWindow(existing) != 0 } {
            return Ok(existing);
        }
        let class_name = wide("ShookshokPinMenuHost");
        // SAFETY: 프로세스 내 1회 클래스 등록과 숨김 도구 창 생성만 수행한다.
        unsafe {
            let inst = GetModuleHandleW(null());
            CLASS_INIT.call_once(|| {
                let wc = WNDCLASSW {
                    lpfnWndProc: Some(DefWindowProcW),
                    hInstance: inst,
                    lpszClassName: class_name.as_ptr(),
                    ..std::mem::zeroed()
                };
                RegisterClassW(&wc);
            });
            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_TRANSPARENT | WS_EX_LAYERED,
                class_name.as_ptr(),
                null(),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                inst,
                null(),
            );
            if hwnd.is_null() {
                return Err(format!("CreateWindowExW failed: {}", std::io::Error::last_os_error()));
            }
            cell.set(hwnd);
            Ok(hwnd)
        }
    })
}

/// WebView2와 분리된 전용 Win32 숨김 창을 전경·소유자로 삼아 컨텍스트 메뉴를 띄운다.
pub fn show_popup_menu(entries: &[PopupMenuEntry<'_>]) -> Result<PopupMenuOutcome, String> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, GetForegroundWindow, PostMessageW, TrackPopupMenuEx, HMENU, MF_SEPARATOR,
        MF_STRING, TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, TPM_TOPALIGN, WM_NULL,
    };

    struct MenuGuard(HMENU);
    impl Drop for MenuGuard {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: `CreatePopupMenu`로 생성한 메뉴 핸들 정리.
                unsafe {
                    let _ = DestroyMenu(self.0);
                }
            }
        }
    }

    let host_hwnd = ensure_pin_menu_host()?;
    // SAFETY: UI 스레드에서 메뉴 핸들 생성·구축 및 `TrackPopupMenuEx` 모달 추적을 수행한다.
    let hmenu = unsafe { CreatePopupMenu() };
    if hmenu.is_null() {
        return Err(format!("CreatePopupMenu failed: {}", std::io::Error::last_os_error()));
    }
    let _menu_guard = MenuGuard(hmenu);

    for entry in entries {
        match entry {
            PopupMenuEntry::Separator => unsafe {
                if AppendMenuW(hmenu, MF_SEPARATOR, 0, null()) == 0 {
                    return Err(format!("AppendMenuW separator failed: {}", std::io::Error::last_os_error()));
                }
            },
            PopupMenuEntry::Item { id, label } => {
                debug_assert!(*id > 0, "popup menu item id must be non-zero");
                let text = wide(label);
                unsafe {
                    if AppendMenuW(hmenu, MF_STRING, *id as usize, text.as_ptr()) == 0 {
                        return Err(format!("AppendMenuW item failed: {}", std::io::Error::last_os_error()));
                    }
                }
            }
        }
    }

    let mut pt = POINT { x: 0, y: 0 };
    // SAFETY: 커서 화면 좌표 조회, 스레드 마우스 캡처 해제, 비-WebView2 호스트 전경 전환 뒤 메뉴를 띄운다.
    unsafe {
        if GetCursorPos(&mut pt) == 0 {
            return Err(format!("GetCursorPos failed: {}", std::io::Error::last_os_error()));
        }
        let _ = ReleaseCapture();
        let _ = focus_window(host_hwnd as isize);
        let cmd = TrackPopupMenuEx(hmenu, TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RIGHTBUTTON | TPM_RETURNCMD, pt.x, pt.y, host_hwnd, null());
        let _ = PostMessageW(host_hwnd, WM_NULL, 0, 0);
        let host_still_foreground = GetForegroundWindow() == host_hwnd;
        Ok(PopupMenuOutcome {
            selected: (cmd > 0).then_some(cmd as u32),
            host_still_foreground,
        })
    }
}

struct HandleGuard(windows_sys::Win32::Foundation::HANDLE);

impl Drop for HandleGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: 열린 프로세스·토큰 핸들을 한 번만 닫는다.
            unsafe {
                let _ = windows_sys::Win32::Foundation::CloseHandle(self.0);
            }
        }
    }
}

/// 대상 프로세스 토큰의 무결성 수준 RID를 조회한다. 접근 거부(상위 권한·보호 프로세스)는 `u32::MAX`로 본다.
pub fn query_process_integrity_rid(pid: u32) -> Option<u32> {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ACCESS_DENIED, HANDLE};
    use windows_sys::Win32::Security::{
        GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, TokenIntegrityLevel, TOKEN_MANDATORY_LABEL, TOKEN_QUERY,
    };
    use windows_sys::Win32::System::Threading::{OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION};

    if pid == 0 {
        return None;
    }
    // SAFETY: 제한된 조회 권한으로 프로세스와 토큰의 무결성 수준 SID만 읽는다.
    unsafe {
        let proc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if proc.is_null() {
            if GetLastError() == ERROR_ACCESS_DENIED {
                return Some(u32::MAX);
            }
            return None;
        }
        let _proc_guard = HandleGuard(proc);
        let mut token: HANDLE = null_mut();
        if OpenProcessToken(proc, TOKEN_QUERY, &mut token) == 0 {
            if GetLastError() == ERROR_ACCESS_DENIED {
                return Some(u32::MAX);
            }
            return None;
        }
        let _tok_guard = HandleGuard(token);
        let mut needed = 0u32;
        let _ = GetTokenInformation(token, TokenIntegrityLevel, null_mut(), 0, &mut needed);
        if needed < std::mem::size_of::<TOKEN_MANDATORY_LABEL>() as u32 {
            return None;
        }
        let word_count = (needed as usize).div_ceil(std::mem::size_of::<usize>());
        let mut buf = vec![0usize; word_count];
        let buf_len = u32::try_from(buf.len().saturating_mul(std::mem::size_of::<usize>())).ok()?;
        let mut returned = 0u32;
        if GetTokenInformation(token, TokenIntegrityLevel, buf.as_mut_ptr().cast(), buf_len, &mut returned) == 0 {
            return None;
        }
        if (returned as usize) < std::mem::size_of::<TOKEN_MANDATORY_LABEL>() {
            return None;
        }
        // SAFETY: `buf`는 `usize` 정렬과 충분한 길이를 보장하며 `read_unaligned`로 안전하게 복사한다.
        let label = std::ptr::read_unaligned(buf.as_ptr().cast::<TOKEN_MANDATORY_LABEL>());
        let sid = label.Label.Sid;
        if sid.is_null() {
            return None;
        }
        let count_ptr = GetSidSubAuthorityCount(sid);
        if count_ptr.is_null() || *count_ptr == 0 {
            return None;
        }
        let sub_ptr = GetSidSubAuthority(sid, u32::from(*count_ptr - 1));
        if sub_ptr.is_null() {
            return None;
        }
        Some(*sub_ptr)
    }
}

/// PID별 프로세스 무결성 수준 비교 결과를 짧은 TTL로 캐시해 UIPI 경계 위 훅 무응답 오탐을 판정한다.
pub struct ProcessIntegrityCache {
    self_pid: u32,
    self_rid: Option<u32>,
    ttl: Duration,
    max_entries: usize,
    entries: HashMap<u32, (Instant, bool)>,
}

impl Default for ProcessIntegrityCache {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessIntegrityCache {
    pub fn new() -> Self {
        let self_pid = std::process::id();
        Self::with_self(self_pid, query_process_integrity_rid(self_pid), Duration::from_secs(30), 256)
    }

    pub fn with_self(self_pid: u32, self_rid: Option<u32>, ttl: Duration, max_entries: usize) -> Self {
        Self {
            self_pid,
            self_rid,
            ttl,
            max_entries: max_entries.max(1),
            entries: HashMap::new(),
        }
    }

    pub fn is_pid_higher_with(&mut self, pid: u32, now: Instant, probe: impl FnOnce(u32) -> Option<u32>) -> bool {
        if pid == 0 || pid == self.self_pid {
            return false;
        }
        let Some(self_rid) = self.self_rid else {
            return false;
        };
        if let Some(&(ts, cached)) = self.entries.get(&pid) {
            if now.saturating_duration_since(ts) < self.ttl {
                return cached;
            }
        }
        let higher = probe(pid).is_some_and(|target| target > self_rid);
        if self.entries.len() >= self.max_entries {
            self.entries.retain(|_, (ts, _)| now.saturating_duration_since(*ts) < self.ttl);
            if self.entries.len() >= self.max_entries {
                self.entries.clear();
            }
        }
        self.entries.insert(pid, (now, higher));
        higher
    }

    pub fn is_pid_higher(&mut self, pid: u32) -> bool {
        self.is_pid_higher_with(pid, Instant::now(), query_process_integrity_rid)
    }

    /// 현재 커서 위치 아래 창이 자신보다 높은 무결성 수준의 프로세스 소속인지 반환한다.
    pub fn cursor_over_higher_integrity_window(&mut self, x: i32, y: i32) -> bool {
        use windows_sys::Win32::Foundation::POINT;
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetWindowThreadProcessId, WindowFromPoint};
        // SAFETY: 커서 좌표 아래 창 핸들과 소유 프로세스 ID만 조회한다.
        let pid = unsafe {
            let hwnd = WindowFromPoint(POINT { x, y });
            if hwnd.is_null() {
                return false;
            }
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, &mut pid);
            pid
        };
        self.is_pid_higher(pid)
    }
}

/// 훅 재설치 시 아직 짝을 이루지 못한 버튼 업 대기가 남아 있으면 일시 상태 초기화를 미룬다.
pub fn should_defer_hook_transient_reset(pending_ups_mask: u8) -> bool {
    pending_ups_mask != 0
}

#[cfg(test)]
mod tests {
    #[test]
    fn 지금은_보안_화면이_아니다() {
        assert!(!super::secure_desktop_active());
    }

    #[test]
    fn 주_단추는_좌우_바꿈_설정을_따른다() {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{VK_LBUTTON, VK_RBUTTON};
        assert_eq!(super::primary_button_vk(false), VK_LBUTTON);
        assert_eq!(super::primary_button_vk(true), VK_RBUTTON);
    }

    #[test]
    fn exstyle_플래그와_비트_토글은_포커스_탈취_없이_기존_속성을_보존한다() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
            WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
        };
        let flags = super::EXSTYLE_FRAMECHANGED_FLAGS;
        assert_ne!(flags & SWP_NOMOVE, 0);
        assert_ne!(flags & SWP_NOSIZE, 0);
        assert_ne!(flags & SWP_NOZORDER, 0);
        assert_ne!(flags & SWP_NOACTIVATE, 0);
        assert_ne!(flags & SWP_FRAMECHANGED, 0);
        assert_eq!(flags & SWP_SHOWWINDOW, 0);

        let base = (WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE) as i32;
        let with_trans = super::next_exstyle_click_through(base, true);
        assert_eq!(with_trans, base | WS_EX_TRANSPARENT as i32);
        assert_eq!(super::next_exstyle_click_through(with_trans, false), base);

        let base_trans = (WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW) as i32;
        let with_noact = super::next_exstyle_noactivate(base_trans, true);
        assert_eq!(with_noact, base_trans | WS_EX_NOACTIVATE as i32);
        assert_eq!(super::next_exstyle_noactivate(with_noact, false), base_trans);
    }

    #[test]
    fn 커서_프로브와_캡처제외_창수집은_안전하게_동작한다() {
        let probe = super::cursor_probe();
        assert!(matches!(probe.kind, "Hidden" | "Arrow" | "IBeam" | "Hand" | "AppStarting" | "Wait" | "Other" | "Err"));
        let before = super::ENUM_CALLS.get();
        let _excluded = super::own_capture_excluded_hwnds();
        assert_eq!(super::ENUM_CALLS.get(), before);
        super::enum_own_capture_excluded_hwnds_via_os();
        assert_eq!(super::ENUM_CALLS.get(), before + 1);
    }

    #[test]
    fn own_excluded_등록부는_enumwindows와_같다() {
        use std::collections::BTreeSet;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, RegisterClassW, WS_EX_TOOLWINDOW, WS_POPUP,
        };
        struct TempWin(super::HWND);
        impl Drop for TempWin {
            fn drop(&mut self) {
                if !self.0.is_null() {
                    unsafe {
                        let _ = DestroyWindow(self.0);
                    }
                }
            }
        }
        let cls = super::wide("ScreenInkOwnExcludedTestWin");
        let hwnd = unsafe {
            let inst = super::GetModuleHandleW(std::ptr::null());
            let wc = super::WNDCLASSW {
                lpfnWndProc: Some(DefWindowProcW),
                hInstance: inst,
                lpszClassName: cls.as_ptr(),
                ..std::mem::zeroed()
            };
            let _ = RegisterClassW(&wc);
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                cls.as_ptr(),
                cls.as_ptr(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                inst,
                std::ptr::null(),
            )
        };
        assert!(!hwnd.is_null(), "test window creation failed");
        let win = TempWin(hwnd);
        let h = win.0 as isize;
        let applied = super::exclude_from_capture(h, true);

        let reg_set: BTreeSet<isize> = super::own_capture_excluded_hwnds().into_iter().collect();
        let os_set: BTreeSet<isize> = super::enum_own_capture_excluded_hwnds_via_os().into_iter().collect();
        assert_eq!(reg_set, os_set, "제외 창 등록부와 OS 열거 결과가 일치해야 한다");
        if applied {
            assert!(reg_set.contains(&h));
        }

        let _ = super::exclude_from_capture(h, false);
        let reg_after: BTreeSet<isize> = super::own_capture_excluded_hwnds().into_iter().collect();
        let os_after: BTreeSet<isize> = super::enum_own_capture_excluded_hwnds_via_os().into_iter().collect();
        assert_eq!(reg_after, os_after);
        assert!(!reg_after.contains(&h));

        // 파괴 전 다시 제외 등록해 둔 뒤 창 파괴 시 자동 정리되는지 확인
        let _ = super::exclude_from_capture(h, true);
        drop(win);
        let reg_destroyed: BTreeSet<isize> = super::own_capture_excluded_hwnds().into_iter().collect();
        let os_destroyed: BTreeSet<isize> = super::enum_own_capture_excluded_hwnds_via_os().into_iter().collect();
        assert_eq!(reg_destroyed, os_destroyed);
        assert!(!reg_destroyed.contains(&h));
    }

    #[test]
    fn wts_세션_전환과_원격_해제는_잠금과_해제로_매핑된다() {
        use ink_app::SystemEvent;
        assert_eq!(super::map_wts_event(super::WTS_SESSION_LOCK, false), Some(SystemEvent::Lock));
        assert_eq!(super::map_wts_event(super::WTS_CONSOLE_DISCONNECT, false), Some(SystemEvent::Lock));
        assert_eq!(super::map_wts_event(super::WTS_REMOTE_DISCONNECT, false), Some(SystemEvent::Lock));
        assert_eq!(super::map_wts_event(super::WTS_SESSION_LOGOFF, false), Some(SystemEvent::Lock));
        assert_eq!(super::map_wts_event(super::WTS_SESSION_UNLOCK, true), Some(SystemEvent::Unlock));
        assert_eq!(super::map_wts_event(super::WTS_CONSOLE_CONNECT, false), Some(SystemEvent::Unlock));
        assert_eq!(super::map_wts_event(super::WTS_REMOTE_CONNECT, false), Some(SystemEvent::Unlock));
        assert_eq!(super::map_wts_event(super::WTS_CONSOLE_CONNECT, true), None);
        assert_eq!(super::map_wts_event(super::WTS_REMOTE_CONNECT, true), None);
        assert_eq!(super::map_wts_event(0x99, false), None);
    }

    #[test]
    fn wm_settingchange는_테마와_작업영역_변경만_통과시킨다() {
        use ink_app::SystemEvent;
        assert_eq!(super::map_setting_change(0, "ImmersiveColorSet"), Some(SystemEvent::ThemeChange));
        assert_eq!(super::map_setting_change(super::SPI_SETWORKAREA, ""), Some(SystemEvent::DisplayChange));
        assert_eq!(super::map_setting_change(super::SPI_SETLOGICALDPIOVERRIDE, ""), Some(SystemEvent::DisplayChange));
        assert_eq!(super::map_setting_change(0, ""), Some(SystemEvent::DisplayChange));
        assert_eq!(super::map_setting_change(0, "Environment"), None);
        assert_eq!(super::map_setting_change(0, "Policy"), None);
    }

    #[test]
    fn 무결성_캐시_ttl과_조회_실패_폴백을_검증한다() {
        use std::time::{Duration, Instant};
        let mut cache = super::ProcessIntegrityCache::with_self(100, Some(0x2000), Duration::from_secs(30), 16);
        let t0 = Instant::now();
        let mut calls = 0usize;

        assert!(cache.is_pid_higher_with(200, t0, |_| {
            calls += 1;
            Some(0x3000)
        }));

        // TTL 내 동일 PID 재조회는 캐시를 사용해 probe를 다시 부르지 않는다.
        assert!(cache.is_pid_higher_with(200, t0 + Duration::from_secs(5), |_| {
            calls += 1;
            Some(0x1000)
        }));
        assert_eq!(calls, 1);

        // TTL 만료 후에는 다시 조회한다.
        assert!(!cache.is_pid_higher_with(200, t0 + Duration::from_secs(31), |_| {
            calls += 1;
            Some(0x2000)
        }));
        assert_eq!(calls, 2);

        // 조회 실패나 낮은 무결성, 자기 자신 PID는 false로 판정한다.
        assert!(!cache.is_pid_higher_with(300, t0, |_| None));
        assert!(!cache.is_pid_higher_with(100, t0, |_| Some(0x4000)));
    }

    #[test]
    fn 버튼_업_대기_마스크_보존_헬퍼를_검증한다() {
        assert!(!super::should_defer_hook_transient_reset(0));
        assert!(super::should_defer_hook_transient_reset(0b01));
        assert!(super::should_defer_hook_transient_reset(0b10));
        assert!(super::should_defer_hook_transient_reset(0b11));
    }
}
