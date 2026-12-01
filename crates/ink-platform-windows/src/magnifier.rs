//! 실시간 확대(5.1, R-ZOOM-1·4) — Windows Magnification API 돋보기 어댑터.
//!
//! 스파이크 실측(spikes/REPORT.md §3)에 맞춘 구조:
//! - **돋보기 스레드 하나가 창을 쥔다**: 호스트 창(맨 위·클릭 통과·활성화 안 함) + 자식 `WC_MAGNIFIER`(확대 커서).
//!   Mag* 호출은 창을 만든 그 스레드에서만. 첫 `WC_MAGNIFIER` 생성이 약 0.9 s(이후도 약 145 ms)라
//!   **앱 시작 때 숨겨서 한 번 만들어 두고**(`prewarm`) 확대마다 그 모니터로 옮겨 보이기·숨기기만 한다.
//! - **프레임 박자 = `MagSetWindowSource`**: 한 번이 화면 주사율만큼(60 Hz ≈ 16.6 ms) 막히므로 따로 자지 않고
//!   프레임마다 부른다(안 막히는 환경이면 16 ms로 보정). 서비스는 `update`로 최신 원본·배율만 넘긴다(잠금 하나).
//! - **휠 훅은 따로 도는 스레드**(`WH_MOUSE_LL`, 확대 중에만): 프레임 루프가 막히는 스레드에 훅을 두면 시스템 전체
//!   마우스가 그만큼 늦어진다. 확대 모니터 안 세로 휠만 먹고, **Shift+휠은 아래 앱으로 넘긴다**(사용자 결정 2026-11-26).
//!   저수준 *키보드* 훅은 쓰지 않는다(R-KEY-1).
//! - 자기 창(호스트는 자동, HUD·섬·팝오버는 명시)을 `MagSetWindowFilterList(EXCLUDE)`로 원본에서 뺀다(무한 거울 0).
//! - 서비스가 3초 넘게 갱신하지 않으면(멈춤·교착) 스스로 숨기고 커서를 되돌린다 → 다음 `update`가 `Err`.
//! - **`stop`은 숨긴 창이 화면 합성에서 빠질 때까지(`DwmFlush`, 한 프레임) 기다린 뒤 돌아온다** — 곧바로 GDI로
//!   정지 캡처를 하는 5.3(Alt+1 판서 이어받기)·확대 중 캡처 키에서 확대 화면이 찍히지 않게. 그래서
//!   `Magnifier::wait_hidden`은 기본(할 일 없음) 그대로 둔다(HUD 묶음 `zoom_hud::HudMagnifier`도 그대로 맞다).

use ink_domain::geometry::{PhysPoint, PhysRect};
use ink_domain::zoom::FollowMode;
use std::sync::OnceLock;
#[cfg(windows)]
use std::time::Duration;
use std::time::Instant;

#[cfg(windows)]
use ink_app::MagnifierFrame;
#[cfg(windows)]
use std::cell::RefCell;
#[cfg(windows)]
use std::collections::VecDeque;
#[cfg(windows)]
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, AtomicU8, Ordering};
#[cfg(windows)]
use std::sync::{mpsc, Arc, Mutex};
#[cfg(windows)]
use std::thread::JoinHandle;
#[cfg(windows)]
use windows_sys::core::{w, PCWSTR};
#[cfg(windows)]
use windows_sys::Win32::Foundation::{GetLastError, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
#[cfg(windows)]
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
#[cfg(windows)]
use windows_sys::Win32::Graphics::Gdi::{InvalidateRect, UpdateWindow};
#[cfg(windows)]
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
#[cfg(windows)]
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
#[cfg(windows)]
use windows_sys::Win32::UI::HiDpi::{SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
#[cfg(windows)]
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_SHIFT};
#[cfg(windows)]
use windows_sys::Win32::UI::Magnification::{
    MagInitialize, MagSetWindowFilterList, MagSetWindowSource, MagSetWindowTransform, MagShowSystemCursor, MagUninitialize, MAGTRANSFORM,
    MW_FILTERMODE_EXCLUDE, WC_MAGNIFIER,
};
#[cfg(windows)]
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, KillTimer, PeekMessageW, PostMessageW,
    PostThreadMessageW, RegisterClassExW, SetLayeredWindowAttributes, SetTimer, SetWindowPos, SetWindowsHookExW, ShowWindow, TranslateMessage,
    UnhookWindowsHookEx, HC_ACTION, HWND_TOPMOST, LWA_ALPHA, MSG, MSLLHOOKSTRUCT, PM_NOREMOVE, PM_REMOVE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE, SW_SHOWNOACTIVATE, WH_MOUSE_LL, WM_APP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEWHEEL, WM_QUIT, WM_RBUTTONDOWN,
    WM_RBUTTONUP, WNDCLASSEXW, WS_CHILD, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP, WS_VISIBLE,
};

/// 프레임 하나의 목표(≈60 Hz) — `MagSetWindowSource`가 막지 않는 환경에서만 이만큼 쉰다.
#[cfg(windows)]
const FRAME: Duration = Duration::from_millis(16);
/// 이보다 빨리 돌아오면 "막지 않았다"로 본다.
#[cfg(windows)]
const NO_BLOCK: Duration = Duration::from_millis(2);
/// 서비스가 이만큼 갱신하지 않으면 스스로 숨긴다.
#[cfg(windows)]
const WATCHDOG: Duration = Duration::from_secs(3);
/// 첫 진입이 미리 만들기보다 빠르면 기다리는 한도(첫 `WC_MAGNIFIER` ≈ 0.9 s).
#[cfg(windows)]
const INIT_TIMEOUT: Duration = Duration::from_secs(3);
#[cfg(windows)]
const CMD_TIMEOUT: Duration = Duration::from_secs(1);
/// 돋보기 스레드 깨우기(명령이 대기열에 있음) · 끝내기.
#[cfg(windows)]
const WM_WAKE: u32 = WM_APP + 0x51;
#[cfg(windows)]
const WM_EXIT: u32 = WM_APP + 0x52;
/// 커서가 확대 모니터 안이면 시스템 커서를 숨기고 돋보기 안 확대 커서만 보인다(커서 둘 방지).
/// [확인 필요] 실기에서 확대 커서가 같이 사라지면 false로.
#[cfg(windows)]
const HIDE_SYSTEM_CURSOR: bool = true;
#[cfg(windows)]
const CLASS: PCWSTR = w!("ScreenInkMagnifierHost");
/// 휠 한 칸(`WHEEL_DELTA`).
pub const WHEEL_NOTCH: i32 = 120;

// ───────────── 순수 계산(시험은 화면 없이) ─────────────

/// 휠 누적: 고해상도 휠·터치패드는 120보다 작은 값을 여러 번 보낸다. 방향이 바뀌면 누적을 버린다.
/// 돌려주는 것 = (새 누적, 칸 수). 칸 수는 서비스 규약대로 **음수 = 위(더 확대)**.
pub fn wheel_steps(acc: i32, delta: i32) -> (i32, i32) {
    let acc = if acc != 0 && delta != 0 && acc.signum() != delta.signum() { 0 } else { acc };
    let sum = acc.saturating_add(delta);
    let notches = sum / WHEEL_NOTCH;
    (sum - notches * WHEEL_NOTCH, -notches)
}

/// 휠을 배율로 먹을지: 확대 모니터 안 + Shift를 누르지 않음. Shift+휠은 아래 앱으로(사용자 결정).
pub fn eats_wheel(inside_monitor: bool, shift_down: bool) -> bool {
    inside_monitor && !shift_down
}

/// `WinMagnifier` 커서 정책: `MS_SHOWMAGNIFIEDCURSOR`는 배율 비대화를 막기 위해 항상 끄고,
/// `Smooth`/`Instant` 비고정 추적 중에만 어긋난 시스템 커서를 숨긴다(`ZoomHud`가 1× 벡터 커서 표시).
pub fn should_hide_system_cursor(locked: bool, follow: FollowMode) -> bool {
    !locked && follow != FollowMode::Pointer
}

/// 배율 → 3×3 확대 행렬(이동 없음 — 위치는 원본 사각형이 정한다).
pub fn transform(scale: f64) -> [f32; 9] {
    let s = scale as f32;
    [s, 0.0, 0.0, 0.0, s, 0.0, 0.0, 0.0, 1.0]
}

/// 원본에서 뺄 창: 호스트가 맨 앞, 0·중복 없음.
pub fn filter_list(host: isize, exclude: &[isize]) -> Vec<isize> {
    let mut out = vec![host];
    for &h in exclude {
        if h != 0 && !out.contains(&h) {
            out.push(h);
        }
    }
    out
}

#[cfg(windows)]
pub fn rect(r: PhysRect) -> RECT {
    RECT { left: r.x, top: r.y, right: r.right(), bottom: r.bottom() }
}

/// 마우스 훅이 메인 스레드로 넘기는 사건(휠 배율 · 좌클릭 고정 · 우클릭 해제).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoomHookEvent {
    Wheel { dy: i32, session: u64, cursor: PhysPoint },
    Lock { session: u64, cursor: PhysPoint },
    Unlock { session: u64, cursor: PhysPoint },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseHookInput {
    Wheel { cursor: PhysPoint, delta: i32, shift: bool },
    LeftDown { cursor: PhysPoint },
    LeftUp,
    RightDown { cursor: PhysPoint },
    RightUp,
}

/// 훅 전환 안전 타임아웃(DZ-02: 콜드 판서 진입 중 500ms 맹목 롤백 금지, 최후 안전망 2000ms).
pub const TRANSITION_TIMEOUT_MS: u64 = 2000;
#[cfg(windows)]
const DRAIN_WAIT_MS: u64 = 100;
/// `ZoomDraw → LiveZoom` 복귀 직후 지연 도착하는 우클릭·더블 우클릭 흡수 시간(P0-1).
pub const RIGHT_DEBOUNCE_MS: u64 = 220;

#[cfg_attr(not(windows), allow(dead_code))]
fn monotonic_ms() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookMode {
    Active = 0,
    Transitioning = 1,
    Paused = 2,
}

impl HookMode {
    #[cfg_attr(not(windows), allow(dead_code))]
    fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Transitioning,
            2 => Self::Paused,
            _ => Self::Active,
        }
    }
}

/// 훅 스레드의 순수 결정 상태 기계(3-State `Active` / `Transitioning` / `Paused`):
/// - `Active`: 모니터 안 휠·좌클릭(`Lock`, 즉시 `Transitioning`)·우클릭(흡수 no-op, 컨텍스트 메뉴 차단).
/// - `Transitioning`: `show_draw()` 완료 전까지 모니터 안 휠·클릭 흡수(500 ms 초과 시 `Paused` 자가 복구).
/// - `Paused` (`ZoomDraw` 중): 짝 `LeftUp`/`RightUp`만 1회씩 마저 삼키고 나머지 모든 입력을 `DrawOverlay`로 통과.
pub struct MouseHookMachine {
    monitor: PhysRect,
    mode: HookMode,
    epoch: u64,
    transition_epoch: u64,
    swallow_left_up: bool,
    swallow_right_up: bool,
    swallowed_right_down_count: u64,
    swallowed_right_up_count: u64,
    transition_since_ms: Option<u64>,
    right_debounce_until_ms: u64,
    acc: i32,
}

impl MouseHookMachine {
    pub fn new(monitor: PhysRect) -> Self {
        Self {
            monitor,
            mode: HookMode::Active,
            epoch: 0,
            transition_epoch: 0,
            swallow_left_up: false,
            swallow_right_up: false,
            swallowed_right_down_count: 0,
            swallowed_right_up_count: 0,
            transition_since_ms: None,
            right_debounce_until_ms: 0,
            acc: 0,
        }
    }

    pub fn mode(&self) -> HookMode {
        self.mode
    }

    pub fn transition_since_ms(&self) -> Option<u64> {
        self.transition_since_ms
    }

    pub fn set_transitioning(&mut self, now_ms: u64) {
        self.epoch = self.epoch.wrapping_add(1);
        self.mode = HookMode::Transitioning;
        self.transition_since_ms = Some(now_ms);
        self.transition_epoch = self.epoch;
    }

    pub fn set_active(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.mode = HookMode::Active;
        self.transition_since_ms = None;
    }

    /// 판서 진입 실패/취소 명시 신호 시 `Transitioning → Active` 즉시 복귀(`DZ-02`).
    pub fn cancel_transition(&mut self) {
        if self.mode == HookMode::Transitioning {
            self.mode = HookMode::Active;
            self.transition_since_ms = None;
            self.epoch = self.epoch.wrapping_add(1);
        }
    }

    pub fn mark_draw_visible(&mut self) {
        // 주의: `swallow_left_up`은 그대로 유지한다(500 ms 길게 누른 채 진입한 LeftUp 1회 흡수용).
        self.epoch = self.epoch.wrapping_add(1);
        self.mode = HookMode::Paused;
        self.transition_since_ms = None;
    }

    pub fn arm_return_from_draw(&mut self, now_ms: u64) {
        self.arm_return_from_draw_until(now_ms.saturating_add(RIGHT_DEBOUNCE_MS));
    }

    pub fn arm_return_from_draw_until(&mut self, until_ms: u64) {
        self.epoch = self.epoch.wrapping_add(1);
        self.mode = HookMode::Active;
        self.transition_since_ms = None;
        // DZ-04: 미매칭 RightDown이 없으면 false를 유지하고, 삼킨 RightDown이 살아 있으면 짝 RightUp 흡수를 보존한다.
        self.right_debounce_until_ms = until_ms;
    }

    fn effective_mode(&mut self, now_ms: u64) -> HookMode {
        if self.mode == HookMode::Transitioning {
            if let Some(since) = self.transition_since_ms {
                if self.epoch == self.transition_epoch && now_ms.saturating_sub(since) >= TRANSITION_TIMEOUT_MS {
                    self.mode = HookMode::Active;
                    self.transition_since_ms = None;
                    self.epoch = self.epoch.wrapping_add(1);
                }
            }
        }
        self.mode
    }

    fn eat_right_down(&mut self) -> (bool, Option<(ZoomHookEvent, usize)>) {
        self.swallow_right_up = true;
        self.swallowed_right_down_count = self.swallowed_right_down_count.wrapping_add(1);
        (true, None)
    }

    fn take_right_up(&mut self) -> bool {
        let ate = std::mem::take(&mut self.swallow_right_up);
        if ate {
            self.swallowed_right_up_count = self.swallowed_right_up_count.wrapping_add(1);
        }
        ate
    }

    pub fn step(&mut self, input: MouseHookInput, session: u64, draining: bool) -> (bool, Option<(ZoomHookEvent, usize)>) {
        self.step_at(input, session, draining, 0)
    }

    /// 반환: `(이 사건을 먹을지, 보낼 (ZoomHookEvent, 반복 수))`.
    pub fn step_at(&mut self, input: MouseHookInput, session: u64, draining: bool, now_ms: u64) -> (bool, Option<(ZoomHookEvent, usize)>) {
        if draining {
            return match input {
                MouseHookInput::LeftUp if std::mem::take(&mut self.swallow_left_up) => (true, None),
                MouseHookInput::RightUp => (self.take_right_up(), None),
                MouseHookInput::Wheel { .. } => {
                    self.acc = 0;
                    (false, None)
                }
                _ => (false, None),
            };
        }

        match self.effective_mode(now_ms) {
            HookMode::Transitioning => match input {
                MouseHookInput::Wheel { cursor, shift, .. } => {
                    self.acc = 0;
                    (eats_wheel(self.monitor.contains(cursor), shift), None)
                }
                MouseHookInput::LeftDown { cursor } => {
                    if self.monitor.contains(cursor) {
                        self.swallow_left_up = true;
                        (true, None)
                    } else {
                        (false, None)
                    }
                }
                MouseHookInput::LeftUp => (std::mem::take(&mut self.swallow_left_up), None),
                MouseHookInput::RightDown { cursor } => {
                    if self.monitor.contains(cursor) {
                        self.eat_right_down()
                    } else {
                        (false, None)
                    }
                }
                MouseHookInput::RightUp => (self.take_right_up(), None),
            },
            HookMode::Paused => match input {
                MouseHookInput::LeftUp => (std::mem::take(&mut self.swallow_left_up), None),
                MouseHookInput::RightUp => (self.take_right_up(), None),
                MouseHookInput::Wheel { .. } => {
                    self.acc = 0;
                    (false, None)
                }
                _ => (false, None),
            },
            HookMode::Active => match input {
                MouseHookInput::Wheel { cursor, delta, shift } => {
                    if !eats_wheel(self.monitor.contains(cursor), shift) {
                        self.acc = 0;
                        return (false, None);
                    }
                    let (acc, dy) = wheel_steps(self.acc, delta);
                    self.acc = acc;
                    if dy != 0 {
                        (true, Some((ZoomHookEvent::Wheel { dy: dy.signum(), session, cursor }, dy.unsigned_abs() as usize)))
                    } else {
                        (true, None)
                    }
                }
                MouseHookInput::LeftDown { cursor } => {
                    if !self.monitor.contains(cursor) {
                        return (false, None);
                    }
                    self.swallow_left_up = true;
                    self.epoch = self.epoch.wrapping_add(1);
                    self.mode = HookMode::Transitioning;
                    self.transition_since_ms = Some(now_ms);
                    self.transition_epoch = self.epoch;
                    (true, Some((ZoomHookEvent::Lock { session, cursor }, 1)))
                }
                MouseHookInput::LeftUp => (std::mem::take(&mut self.swallow_left_up), None),
                MouseHookInput::RightDown { cursor } => {
                    if !self.monitor.contains(cursor) && now_ms >= self.right_debounce_until_ms {
                        return (false, None);
                    }
                    // LiveZoom에서는 우클릭 시 배경 앱 컨텍스트 메뉴만 차단한다(Unlock 미발행).
                    self.eat_right_down()
                }
                MouseHookInput::RightUp => (self.take_right_up(), None),
            },
        }
    }

    pub fn pending_ups_mask(&self) -> u8 {
        u8::from(self.swallow_left_up) | (u8::from(self.swallow_right_up) << 1)
    }

    #[cfg(test)]
    pub fn swallowed_right_counts(&self) -> (u64, u64) {
        (self.swallowed_right_down_count, self.swallowed_right_up_count)
    }
}

// ───────────── 어댑터 ─────────────

#[cfg(windows)]
mod win_impl {
    use super::*;

#[derive(Clone, Copy)]
struct Latest {
    source: PhysRect,
    scale: f64,
    locked: bool,
    follow: FollowMode,
    heartbeat: Instant,
}

enum Cmd {
    Show { monitor: PhysRect, exclude: Vec<isize>, reply: mpsc::Sender<Result<(), String>> },
    Hide { reply: mpsc::Sender<()> },
}

struct Shared {
    latest: Mutex<Latest>,
    cmds: Mutex<VecDeque<Cmd>>,
    /// 보이는 중 멈춤 감시가 숨김 — 서비스가 확대를 끝내야 한다
    lost: AtomicBool,
    /// 돋보기 스레드가 끝남(초기화 실패 포함) — 다음 시작 때 다시 만든다
    dead: AtomicBool,
    /// `Drop`에서 취소 요청(창 핸들이 생기기 전에도 스레드를 종료한다)
    cancel: AtomicBool,
    /// 타임아웃/`Drop` 시 메시지 루프를 깨우기 위한 호스트 스레드 ID
    thread_id: AtomicU32,
    /// 타임아웃/`Drop` 시 `WM_EXIT`를 보내기 위한 호스트 창 핸들
    hwnd: AtomicIsize,
}

impl Shared {
    fn latest(&self) -> Latest {
        *self.latest.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn set_latest(&self, source: PhysRect, scale: f64, locked: bool, follow: FollowMode) {
        *self.latest.lock().unwrap_or_else(|e| e.into_inner()) = Latest {
            source,
            scale,
            locked,
            follow,
            heartbeat: Instant::now(),
        };
    }

    fn take_cmd(&self) -> Option<Cmd> {
        self.cmds.lock().unwrap_or_else(|e| e.into_inner()).pop_front()
    }
}

/// 미리 만든 돋보기 스레드.
struct Host {
    shared: Arc<Shared>,
    /// 초기화 결과(호스트 HWND) — 처음 한 번 받는다
    init: Option<mpsc::Receiver<Result<isize, String>>>,
    hwnd: Option<isize>,
    join: Option<JoinHandle<()>>,
}

impl Drop for Host {
    fn drop(&mut self) {
        self.shared.cancel.store(true, Ordering::SeqCst);
        let h = self.hwnd.take().unwrap_or_else(|| self.shared.hwnd.load(Ordering::SeqCst));
        if h != 0 {
            // SAFETY: 창 핸들 하나에 종료 메시지만 넣는다.
            unsafe { PostMessageW(h as HWND, WM_EXIT, 0, 0) };
        }
        let tid = self.shared.thread_id.load(Ordering::SeqCst);
        if tid != 0 {
            // SAFETY: 메시지 루프가 `GetMessageW`에 걸려 있어도 깨어나 `cancel`을 보도록 한다.
            unsafe { PostThreadMessageW(tid, WM_QUIT, 0, 0) };
        }
        drop(self.init.take());
        if let Some(j) = self.join.take() {
            let deadline = Instant::now() + Duration::from_millis(200);
            while !self.shared.dead.load(Ordering::SeqCst) && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(5));
            }
            if self.shared.dead.load(Ordering::SeqCst) {
                let _ = j.join();
            } else {
                // 초기화 블로킹 중인 스레드도 백그라운드에서 정리 완료까지 수거한다.
                let shared = self.shared.clone();
                let _ = std::thread::Builder::new().name("ink-mag-reap".into()).spawn(move || {
                    let h2 = shared.hwnd.load(Ordering::SeqCst);
                    if h2 != 0 {
                        unsafe { PostMessageW(h2 as HWND, WM_EXIT, 0, 0) };
                    }
                    let tid2 = shared.thread_id.load(Ordering::SeqCst);
                    if tid2 != 0 {
                        unsafe { PostThreadMessageW(tid2, WM_QUIT, 0, 0) };
                    }
                    let _ = j.join();
                });
            }
        }
    }
}

pub(crate) type HookFn = Arc<dyn Fn(ZoomHookEvent) + Send + Sync>;

/// 확대 중에만 도는 마우스 훅 스레드(휠 + 좌/우클릭).
pub(crate) struct MouseHook {
    thread_id: u32,
    aborted: Arc<AtomicBool>,
    draining: Arc<AtomicBool>,
    pending_ups: Arc<AtomicU8>,
    mode: Arc<AtomicU8>,
    host_epoch: Arc<AtomicU64>,
    transition_at: Arc<AtomicU64>,
    arm_right_up: Arc<AtomicBool>,
    right_debounce_until: Arc<AtomicU64>,
    join: Option<JoinHandle<()>>,
}

impl MouseHook {
    pub(crate) fn set_transitioning(&self) {
        self.transition_at.store(monotonic_ms(), Ordering::SeqCst);
        self.mode.store(HookMode::Transitioning as u8, Ordering::SeqCst);
        self.host_epoch.fetch_add(1, Ordering::Release);
    }

    pub(crate) fn cancel_transition(&self) {
        if self.mode.load(Ordering::Acquire) != HookMode::Paused as u8 {
            self.mode.store(HookMode::Active as u8, Ordering::SeqCst);
            self.host_epoch.fetch_add(1, Ordering::Release);
        }
    }

    pub(crate) fn mark_draw_visible(&self) {
        self.mode.store(HookMode::Paused as u8, Ordering::SeqCst);
        self.host_epoch.fetch_add(1, Ordering::Release);
    }

    pub(crate) fn arm_return_from_draw(&self) {
        let until = monotonic_ms().saturating_add(RIGHT_DEBOUNCE_MS);
        self.right_debounce_until.store(until, Ordering::SeqCst);
        self.arm_right_up.store(true, Ordering::SeqCst);
        self.mode.store(HookMode::Active as u8, Ordering::SeqCst);
        self.host_epoch.fetch_add(1, Ordering::Release);
    }

    fn shutdown(&mut self) {
        self.draining.store(true, Ordering::SeqCst);
        let tid = self.thread_id;
        let Some(j) = self.join.take() else { return };
        if self.pending_ups.load(Ordering::SeqCst) == 0 {
            self.aborted.store(true, Ordering::SeqCst);
            if tid != 0 {
                // SAFETY: 스레드 메시지 대기열에 종료 신호를 보낸다.
                unsafe { PostThreadMessageW(tid, WM_QUIT, 0, 0) };
            }
            let _ = j.join();
            return;
        }
        // 버튼을 누른 채 확대를 종료한 경우: 새 입력/휠은 통과시키고 짝 mouse-up만 마저 삼킨 뒤 훅을 내린다(DZ-04: 100ms 상한).
        let (aborted, pending_ups) = (self.aborted.clone(), self.pending_ups.clone());
        let join_slot = Arc::new(Mutex::new(Some(j)));
        let join_bg = join_slot.clone();
        match std::thread::Builder::new().name("ink-hook-drain".into()).spawn(move || {
            let deadline = Instant::now() + Duration::from_millis(DRAIN_WAIT_MS);
            while pending_ups.load(Ordering::SeqCst) != 0 && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(5));
            }
            aborted.store(true, Ordering::SeqCst);
            if tid != 0 {
                unsafe { PostThreadMessageW(tid, WM_QUIT, 0, 0) };
            }
            if let Some(handle) = join_bg.lock().unwrap_or_else(|e| e.into_inner()).take() {
                let _ = handle.join();
            }
        }) {
            Ok(_) => {}
            Err(e) => {
                // 드레인 스레드 생성 실패 시에도 훅이 남지 않도록 즉시 동기 언훅한다(B-16).
                log::warn!("mouse hook drain spawn failed ({e}) — unhooking synchronously");
                self.aborted.store(true, Ordering::SeqCst);
                if tid != 0 {
                    // SAFETY: 위와 같음.
                    unsafe { PostThreadMessageW(tid, WM_QUIT, 0, 0) };
                }
                if let Some(handle) = join_slot.lock().unwrap_or_else(|e| e.into_inner()).take() {
                    let _ = handle.join();
                }
            }
        }
    }

    pub(crate) fn stop(mut self) {
        self.shutdown();
    }
}

impl Drop for MouseHook {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// `ink_app::Magnifier` 구현(`WinMagnifier`).
/// 단독으로 쓸 때(`new`)는 훅을 쥐고, `WinZoomMagnifier` 아래에서는 `new_headless`로 훅을 공유한다.
pub struct WinMagnifier {
    on_hook: Option<HookFn>,
    exclude: Vec<isize>,
    host: Option<Host>,
    hook: Option<MouseHook>,
    session: Arc<AtomicU64>,
    locked: Arc<AtomicBool>,
    follow: FollowMode,
    showing: bool,
    paused: bool,
    last_monitor: Option<PhysRect>,
}

impl WinMagnifier {
    pub fn new(on_wheel: impl Fn(i32) + Send + Sync + 'static) -> Self {
        let on_wheel = Arc::new(on_wheel);
        let on_hook: HookFn = Arc::new(move |ev| {
            if let ZoomHookEvent::Wheel { dy, .. } = ev {
                on_wheel(dy);
            }
        });
        WinMagnifier {
            on_hook: Some(on_hook),
            exclude: Vec::new(),
            host: None,
            hook: None,
            session: Arc::new(AtomicU64::new(0)),
            locked: Arc::new(AtomicBool::new(false)),
            follow: FollowMode::Pointer,
            showing: false,
            paused: false,
            last_monitor: None,
        }
    }

    /// 공용 훅(`WinZoomMagnifier`)이 입력을 맡을 때 쓰는 훅 없는 `WinMagnifier`.
    pub(crate) fn new_headless() -> Self {
        WinMagnifier {
            on_hook: None,
            exclude: Vec::new(),
            host: None,
            hook: None,
            session: Arc::new(AtomicU64::new(0)),
            locked: Arc::new(AtomicBool::new(false)),
            follow: FollowMode::Pointer,
            showing: false,
            paused: false,
            last_monitor: None,
        }
    }

    /// 돋보기 스레드와 숨긴 창을 지금 만든다(기다리지 않음). 첫 Alt+2가 0.9 s 늦지 않게 앱 시작 때 부른다.
    pub fn prewarm(&mut self) {
        if self.host.as_ref().is_some_and(|h| !h.shared.dead.load(Ordering::SeqCst)) {
            return;
        }
        let shared = Arc::new(Shared {
            latest: Mutex::new(Latest {
                source: PhysRect::new(0, 0, 1, 1),
                scale: 1.0,
                locked: false,
                follow: FollowMode::Pointer,
                heartbeat: Instant::now(),
            }),
            cmds: Mutex::new(VecDeque::new()),
            lost: AtomicBool::new(false),
            dead: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
            thread_id: AtomicU32::new(0),
            hwnd: AtomicIsize::new(0),
        });
        let (init_tx, init_rx) = mpsc::channel();
        let s = shared.clone();
        let spawned = std::thread::Builder::new().name("ink-magnifier".into()).spawn(move || {
            run_host(&s, init_tx);
            s.dead.store(true, Ordering::SeqCst);
        });
        match spawned {
            Ok(join) => self.host = Some(Host { shared, init: Some(init_rx), hwnd: None, join: Some(join) }),
            Err(e) => log::warn!("magnifier thread: {e}"),
        }
    }

    /// 다음 `start`부터 원본에서 뺄 우리 창(HUD·섬·팝오버 HWND).
    pub fn set_exclude(&mut self, hwnds: Vec<isize>) {
        self.exclude = hwnds;
    }

    /// 돋보기 스레드가 창을 다 만들 때까지(처음 한 번) 기다린다.
    fn ready_host(&mut self) -> Result<(Arc<Shared>, isize), String> {
        self.prewarm();
        let host = self.host.as_mut().ok_or("magnifier thread not started")?;
        if host.hwnd.is_none() {
            let rx = host.init.take().ok_or("magnifier init lost")?;
            match rx.recv_timeout(INIT_TIMEOUT) {
                Ok(Ok(h)) => host.hwnd = Some(h),
                Ok(Err(e)) => {
                    self.host = None;
                    return Err(e);
                }
                Err(_) => {
                    host.shared.cancel.store(true, Ordering::SeqCst);
                    self.host = None;
                    return Err("magnifier init timed out".into());
                }
            }
        }
        let host = self.host.as_ref().ok_or("magnifier thread not started")?;
        Ok((host.shared.clone(), host.hwnd.unwrap_or_default()))
    }

    fn send(shared: &Shared, hwnd: isize, cmd: Cmd) -> bool {
        shared.cmds.lock().unwrap_or_else(|e| e.into_inner()).push_back(cmd);
        // SAFETY: 창 핸들 하나에 메시지만 넣는다(없어졌으면 실패할 뿐).
        unsafe { PostMessageW(hwnd as HWND, WM_WAKE, 0, 0) != 0 }
    }

    fn stop_hook(&mut self) {
        if let Some(h) = self.hook.take() {
            h.stop();
        }
    }
}

impl Drop for WinMagnifier {
    fn drop(&mut self) {
        ink_app::Magnifier::stop(self);
        // `Host::drop`이 cancel · WM_EXIT · WM_QUIT · bounded join / 배경 수거를 담당한다.
        drop(self.host.take());
    }
}

impl ink_app::Magnifier for WinMagnifier {
    fn start(&mut self, monitor: PhysRect, source: PhysRect, scale: f64) -> Result<(), String> {
        let frame = MagnifierFrame {
            session: 0,
            monitor_id: 0,
            source,
            viewport: ink_domain::zoom::ViewportF {
                ox: (source.x - monitor.x) as f64,
                oy: (source.y - monitor.y) as f64,
                scale,
            },
            locked: false,
            follow: ink_domain::zoom::FollowMode::Pointer,
            crisp_text: true,
        };
        ink_app::Magnifier::start_frame(self, monitor, frame)
    }

    fn start_frame(&mut self, monitor: PhysRect, frame: MagnifierFrame) -> Result<(), String> {
        self.stop();
        if monitor.is_empty() {
            return Err("empty monitor".into());
        }
        let (shared, hwnd) = self.ready_host()?;
        self.follow = frame.follow;
        shared.set_latest(frame.source, frame.viewport.scale, frame.locked, frame.follow);
        shared.lost.store(false, Ordering::SeqCst);
        self.session.store(frame.session, Ordering::SeqCst);
        self.locked.store(frame.locked, Ordering::SeqCst);
        let (tx, rx) = mpsc::channel();
        if !Self::send(&shared, hwnd, Cmd::Show { monitor, exclude: self.exclude.clone(), reply: tx }) {
            self.host = None;
            return Err("magnifier thread gone".into());
        }
        match rx.recv_timeout(CMD_TIMEOUT) {
            Ok(Ok(())) => {}
            Ok(Err(e)) => return Err(e),
            Err(_) => return Err("magnifier show timed out".into()),
        }
        self.showing = true;
        self.paused = false;
        self.last_monitor = Some(monitor);
        if let Some(cb) = &self.on_hook {
            self.hook = spawn_mouse_hook(monitor, self.session.clone(), cb.clone());
            if self.hook.is_none() {
                log::warn!("mouse hook unavailable — wheel zoom off, keys still work");
            }
        }
        Ok(())
    }

    fn update(&mut self, source: PhysRect, scale: f64) -> Result<(), String> {
        let Some(host) = self.host.as_ref().filter(|_| self.showing) else { return Err("magnifier not showing".into()) };
        if host.shared.lost.load(Ordering::SeqCst) || host.shared.dead.load(Ordering::SeqCst) {
            self.stop();
            return Err("magnifier stopped".into());
        }
        let locked = self.locked.load(Ordering::SeqCst);
        host.shared.set_latest(source, scale, locked, self.follow);
        Ok(())
    }

    fn update_frame(&mut self, frame: MagnifierFrame) -> Result<(), String> {
        let Some(host) = self.host.as_ref().filter(|_| self.showing) else { return Err("magnifier not showing".into()) };
        if host.shared.lost.load(Ordering::SeqCst) || host.shared.dead.load(Ordering::SeqCst) {
            self.stop();
            return Err("magnifier stopped".into());
        }
        self.session.store(frame.session, Ordering::SeqCst);
        self.locked.store(frame.locked, Ordering::SeqCst);
        self.follow = frame.follow;
        host.shared.set_latest(frame.source, frame.viewport.scale, frame.locked, frame.follow);
        Ok(())
    }

    fn needs_hud_pointer(&self, locked: bool, follow: FollowMode) -> bool {
        should_hide_system_cursor(locked, follow)
    }

    fn pause(&mut self) -> Result<ink_app::PauseOutcome, String> {
        if let Some(h) = &self.hook {
            h.set_transitioning();
        }
        if self.showing {
            if let Some((shared, hwnd)) = self.host.as_ref().and_then(|h| h.hwnd.map(|w| (h.shared.clone(), w))) {
                let (tx, rx) = mpsc::channel();
                if !Self::send(&shared, hwnd, Cmd::Hide { reply: tx }) {
                    self.showing = false;
                    return Err("magnifier thread gone".into());
                }
                if rx.recv_timeout(CMD_TIMEOUT).is_err() {
                    return Err("magnifier pause hide timed out".into());
                }
                wait_composed();
            }
            self.showing = false;
        }
        self.paused = true;
        Ok(ink_app::PauseOutcome::HiddenWarm)
    }

    fn mark_draw_visible(&mut self) {
        if let Some(h) = &self.hook {
            h.mark_draw_visible();
        }
    }

    fn cancel_transition(&mut self) {
        if let Some(h) = &self.hook {
            h.cancel_transition();
        }
    }

    fn resume_frame(&mut self, frame: MagnifierFrame, _overlay_hint: Option<isize>) -> Result<(), String> {
        if !self.paused {
            return Err("magnifier not paused".into());
        }
        if self.last_monitor.is_none() {
            return Err("magnifier monitor missing".into());
        }
        let Some(host) = self.host.as_ref() else {
            return Err("magnifier host missing".into());
        };
        if host.shared.lost.load(Ordering::SeqCst) || host.shared.dead.load(Ordering::SeqCst) {
            return Err("magnifier host lost".into());
        }
        self.session.store(frame.session, Ordering::SeqCst);
        self.locked.store(frame.locked, Ordering::SeqCst);
        self.follow = frame.follow;
        host.shared.set_latest(frame.source, frame.viewport.scale, frame.locked, frame.follow);
        if let Some(h) = &self.hook {
            h.arm_return_from_draw();
        }
        Ok(())
    }

    fn finish_resume(&mut self, frame: MagnifierFrame) -> Result<(), String> {
        let Some(monitor) = self.last_monitor else {
            return Err("magnifier monitor missing".into());
        };
        let Some((shared, hwnd)) = self.host.as_ref().and_then(|h| h.hwnd.map(|w| (h.shared.clone(), w))) else {
            return Err("magnifier host missing".into());
        };
        self.session.store(frame.session, Ordering::SeqCst);
        self.locked.store(frame.locked, Ordering::SeqCst);
        self.follow = frame.follow;
        shared.set_latest(frame.source, frame.viewport.scale, frame.locked, frame.follow);
        shared.lost.store(false, Ordering::SeqCst);
        let (tx, rx) = mpsc::channel();
        if !Self::send(&shared, hwnd, Cmd::Show { monitor, exclude: self.exclude.clone(), reply: tx }) {
            return Err("magnifier thread gone".into());
        }
        match rx.recv_timeout(CMD_TIMEOUT) {
            Ok(Ok(())) => {
                self.showing = true;
                self.paused = false;
                Ok(())
            }
            Ok(Err(e)) => Err(e),
            Err(_) => Err("magnifier finish_resume timed out".into()),
        }
    }

    fn supports_click_draw(&self) -> bool {
        self.hook.is_some() || self.on_hook.is_none()
    }

    fn stop(&mut self) {
        self.stop_hook();
        self.paused = false;
        self.last_monitor = None;
        if !std::mem::take(&mut self.showing) {
            return;
        }
        let Some((shared, hwnd)) = self.host.as_ref().and_then(|h| h.hwnd.map(|w| (h.shared.clone(), w))) else { return };
        let (tx, rx) = mpsc::channel();
        if !Self::send(&shared, hwnd, Cmd::Hide { reply: tx }) {
            return;
        }
        if rx.recv_timeout(CMD_TIMEOUT).is_err() {
            log::warn!("magnifier hide timed out");
            return;
        }
        wait_composed();
    }
}

/// 숨긴 돋보기가 빠진 화면이 한 번 합성될 때까지(다음 DWM present) 기다린다 — 그 뒤의 GDI 캡처에는 돋보기가 없다.
/// 60 Hz에서 0~16.7 ms. [실기 확인 필요] Windows 실기에서 Alt+2 → Alt+1 판서 배경에 확대 화면이 겹쳐 찍히지 않는지.
fn wait_composed() {
    let t = Instant::now();
    // SAFETY: 인자 없는 동기 호출. 실패(합성 꺼짐 등)는 기다리지 않은 것과 같다.
    let hr = unsafe { DwmFlush() };
    if hr < 0 {
        log::debug!("DwmFlush failed (0x{hr:08X})");
    } else {
        log::debug!("magnifier hidden, composed in {} ms", t.elapsed().as_millis());
    }
}

// ───────────── 마우스 훅 스레드(휠 + 좌/우클릭) ─────────────

struct HookCtx {
    machine: MouseHookMachine,
    session: Arc<AtomicU64>,
    draining: Arc<AtomicBool>,
    pending_ups: Arc<AtomicU8>,
    mode: Arc<AtomicU8>,
    host_epoch: Arc<AtomicU64>,
    last_epoch: u64,
    transition_at: Arc<AtomicU64>,
    arm_right_up: Arc<AtomicBool>,
    right_debounce_until: Arc<AtomicU64>,
    cb: HookFn,
}

thread_local! {
    static HOOK: RefCell<Option<HookCtx>> = const { RefCell::new(None) };
}

/// 확대 모니터 안 세로 휠(Shift 없이)·좌우 클릭을 상태 기계 규약대로 처리한다.
unsafe extern "system" fn mouse_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    ffi_guard!("mouse_hook", unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }, {
        if code == HC_ACTION as i32 && lparam != 0 {
            // SAFETY: WH_MOUSE_LL의 lParam은 MSLLHOOKSTRUCT를 가리킨다(이 호출 동안 유효).
            let info = unsafe { &*(lparam as *const MSLLHOOKSTRUCT) };
            let pt = PhysPoint { x: info.pt.x, y: info.pt.y };
            let msg = wparam as u32;
            let input = match msg {
                WM_MOUSEWHEEL => {
                    let delta = (info.mouseData >> 16) as u16 as i16 as i32;
                    // SAFETY: 키 상태 읽기만.
                    let shift = unsafe { GetAsyncKeyState(VK_SHIFT as i32) } as u16 & 0x8000 != 0;
                    Some(MouseHookInput::Wheel { cursor: pt, delta, shift })
                }
                WM_LBUTTONDOWN => Some(MouseHookInput::LeftDown { cursor: pt }),
                WM_LBUTTONUP => Some(MouseHookInput::LeftUp),
                WM_RBUTTONDOWN => Some(MouseHookInput::RightDown { cursor: pt }),
                WM_RBUTTONUP => Some(MouseHookInput::RightUp),
                _ => None,
            };
            if let Some(input) = input {
                let now_ms = monotonic_ms();
                let (eaten, emit) = HOOK.with(|h| {
                    // 재진입 시 borrow_mut 패닉 대신 통과 처리한다(C2-24).
                    let Ok(mut h) = h.try_borrow_mut() else { return (false, None) };
                    let Some(ctx) = h.as_mut() else { return (false, None) };
                    let epoch = ctx.host_epoch.load(Ordering::Acquire);
                    if epoch != ctx.last_epoch {
                        ctx.last_epoch = epoch;
                        if ctx.arm_right_up.swap(false, Ordering::SeqCst) {
                            ctx.machine.arm_return_from_draw_until(ctx.right_debounce_until.load(Ordering::SeqCst));
                        }
                        match HookMode::from_u8(ctx.mode.load(Ordering::Acquire)) {
                            HookMode::Active => {
                                if ctx.machine.mode() == HookMode::Transitioning {
                                    ctx.machine.cancel_transition();
                                } else if ctx.machine.mode() != HookMode::Active {
                                    ctx.machine.set_active();
                                }
                            }
                            HookMode::Transitioning => {
                                if ctx.machine.mode() == HookMode::Active {
                                    ctx.machine.set_transitioning(ctx.transition_at.load(Ordering::SeqCst));
                                }
                            }
                            HookMode::Paused => ctx.machine.mark_draw_visible(),
                        }
                    }
                    let session = ctx.session.load(Ordering::SeqCst);
                    let draining = ctx.draining.load(Ordering::SeqCst);
                    let (eat, maybe_ev) = ctx.machine.step_at(input, session, draining, now_ms);
                    ctx.pending_ups.store(ctx.machine.pending_ups_mask(), Ordering::SeqCst);
                    let emit = maybe_ev.map(|(ev, count)| (ev, count, ctx.cb.clone()));
                    (eat, emit)
                });
                // RefCell 가드를 푼 뒤 콜백을 호출해 재진입 패닉을 막는다.
                if let Some((ev, count, cb)) = emit {
                    for _ in 0..count {
                        cb(ev);
                    }
                }
                if eaten {
                    return 1;
                }
            }
        }
        // SAFETY: 훅 사슬 다음으로 그대로 넘긴다.
        unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
    })
}

/// 마우스 훅만 도는 스레드(메시지를 곧바로 돌려 마우스가 늦지 않게). 훅을 못 걸면 `None`.
pub(crate) fn spawn_mouse_hook(monitor: PhysRect, session: Arc<AtomicU64>, cb: HookFn) -> Option<MouseHook> {
    let (tx, rx) = mpsc::channel::<Option<u32>>();
    let aborted = Arc::new(AtomicBool::new(false));
    let aborted_bg = aborted.clone();
    let draining = Arc::new(AtomicBool::new(false));
    let draining_bg = draining.clone();
    let pending_ups = Arc::new(AtomicU8::new(0));
    let pending_bg = pending_ups.clone();
    let mode = Arc::new(AtomicU8::new(HookMode::Active as u8));
    let mode_bg = mode.clone();
    let host_epoch = Arc::new(AtomicU64::new(0));
    let epoch_bg = host_epoch.clone();
    let transition_at = Arc::new(AtomicU64::new(0));
    let transition_bg = transition_at.clone();
    let arm_right_up = Arc::new(AtomicBool::new(false));
    let arm_bg = arm_right_up.clone();
    let right_debounce_until = Arc::new(AtomicU64::new(0));
    let debounce_bg = right_debounce_until.clone();
    let tid_cell = Arc::new(AtomicU32::new(0));
    let tid_bg = tid_cell.clone();
    let join = std::thread::Builder::new()
        .name("ink-zoom-wheel".into())
        .spawn(move || {
            // SAFETY: 이 스레드의 훅·메시지 대기열만 다룬다. 끝나기 전에 훅을 푼다.
            unsafe {
                let mut msg: MSG = std::mem::zeroed();
                PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
                let tid = GetCurrentThreadId();
                tid_bg.store(tid, Ordering::SeqCst);
                if aborted_bg.load(Ordering::SeqCst) {
                    return;
                }
                HOOK.with(|h| {
                    *h.borrow_mut() = Some(HookCtx {
                        machine: MouseHookMachine::new(monitor),
                        session,
                        draining: draining_bg,
                        pending_ups: pending_bg,
                        mode: mode_bg,
                        host_epoch: epoch_bg,
                        last_epoch: 0,
                        transition_at: transition_bg,
                        arm_right_up: arm_bg,
                        right_debounce_until: debounce_bg,
                        cb,
                    });
                });
                let hook = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), GetModuleHandleW(std::ptr::null()), 0);
                if hook.is_null() {
                    log::warn!("SetWindowsHookExW(WH_MOUSE_LL) failed ({})", GetLastError());
                    HOOK.with(|h| *h.borrow_mut() = None);
                    let _ = tx.send(None);
                    return;
                }
                if aborted_bg.load(Ordering::SeqCst) || tx.send(Some(tid)).is_err() {
                    UnhookWindowsHookEx(hook);
                    HOOK.with(|h| *h.borrow_mut() = None);
                    return;
                }
                // WM_QUIT가 GetMessageW 진입 전 누락돼도 최대 50ms마다 aborted_bg를 확인한다.
                let timer_id = SetTimer(std::ptr::null_mut(), 0, 50, None);
                while !aborted_bg.load(Ordering::SeqCst) && GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                if timer_id != 0 {
                    KillTimer(std::ptr::null_mut(), timer_id);
                }
                UnhookWindowsHookEx(hook);
                HOOK.with(|h| *h.borrow_mut() = None);
            }
        })
        .ok()?;
    match rx.recv_timeout(CMD_TIMEOUT) {
        Ok(Some(thread_id)) => Some(MouseHook {
            thread_id,
            aborted,
            draining,
            pending_ups,
            mode,
            host_epoch,
            transition_at,
            arm_right_up,
            right_debounce_until,
            join: Some(join),
        }),
        Ok(None) | Err(mpsc::RecvTimeoutError::Disconnected) => {
            let _ = join.join();
            None
        }
        Err(mpsc::RecvTimeoutError::Timeout) => {
            aborted.store(true, Ordering::SeqCst);
            let got_tid = rx.try_recv().ok().flatten().unwrap_or_else(|| tid_cell.load(Ordering::SeqCst));
            drop(rx);
            if got_tid != 0 {
                // SAFETY: 타임아웃 시 대기 중인 스레드 루프를 깨워 메인 스레드 멈춤을 방지한다.
                unsafe { PostThreadMessageW(got_tid, WM_QUIT, 0, 0) };
            }
            let _ = std::thread::Builder::new().name("ink-hook-reap".into()).spawn(move || {
                let t = tid_cell.load(Ordering::SeqCst);
                if t != 0 {
                    unsafe { PostThreadMessageW(t, WM_QUIT, 0, 0) };
                }
                let _ = join.join();
            });
            None
        }
    }
}

// ───────────── 돋보기 스레드 ─────────────

unsafe extern "system" fn host_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // SAFETY: 기본 창 처리.
    ffi_guard!("host_proc", unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }, {
        unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
    })
}

/// 시스템 커서 숨김 상태(바뀔 때만 부른다 — 숨길 때 반드시 되돌린다).
#[derive(Default)]
struct CursorState {
    hidden: bool,
}

impl CursorState {
    unsafe fn sync(&mut self, monitor: PhysRect) {
        let mut p = POINT { x: 0, y: 0 };
        // SAFETY: 출력 점 하나.
        let inside = unsafe { GetCursorPos(&mut p) } != 0 && monitor.contains(PhysPoint { x: p.x, y: p.y });
        if inside != self.hidden {
            // SAFETY: 이 프로세스의 확대 런타임 안에서 커서 표시만 바꾼다.
            unsafe { MagShowSystemCursor(if inside { 0 } else { 1 }) };
            self.hidden = inside;
        }
    }

    unsafe fn restore(&mut self) {
        if self.hidden {
            // SAFETY: 위와 같음.
            unsafe { MagShowSystemCursor(1) };
            self.hidden = false;
        }
    }
}

/// 타이머 간격 통계(앱 로그용 — 진짜 화면 fps는 PresentMon으로, bench/m6-zoom.ps1).
struct FrameStats {
    started: Instant,
    last: Option<Instant>,
    frames: u64,
    max_gap: Duration,
}

impl FrameStats {
    fn new() -> Self {
        FrameStats { started: Instant::now(), last: None, frames: 0, max_gap: Duration::ZERO }
    }

    fn frame(&mut self) {
        let now = Instant::now();
        if let Some(l) = self.last {
            self.max_gap = self.max_gap.max(now - l);
        }
        self.last = Some(now);
        self.frames += 1;
    }

    fn line(&self) -> String {
        let secs = self.started.elapsed().as_secs_f64().max(1e-3);
        format!("zoom frames {} in {:.1} s (avg {:.1} fps, max gap {} ms)", self.frames, secs, self.frames as f64 / secs, self.max_gap.as_millis())
    }
}

unsafe fn register_class(inst: HINSTANCE) {
    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        style: 0,
        lpfnWndProc: Some(host_proc),
        cbClsExtra: 0,
        cbWndExtra: 0,
        hInstance: inst,
        hIcon: std::ptr::null_mut(),
        hCursor: std::ptr::null_mut(),
        hbrBackground: std::ptr::null_mut(),
        lpszMenuName: std::ptr::null(),
        lpszClassName: CLASS,
        hIconSm: std::ptr::null_mut(),
    };
    // SAFETY: 구조체는 지역 변수, 클래스 이름은 정적 문자열. 두 번째부터는 이미 있다(실패 무시).
    unsafe { RegisterClassExW(&wc) };
}

/// 보이는 동안의 상태.
struct Showing {
    monitor: PhysRect,
    scale: Option<f64>,
    src_err_streak: u32,
    cursor: CursorState,
    stats: FrameStats,
}

/// 돋보기 스레드 본체: 숨긴 창을 만들고 → (명령을 기다림 ⇄ 보이는 동안 프레임 루프) → 끝나면 정리.
fn run_host(shared: &Shared, init: mpsc::Sender<Result<isize, String>>) {
    // SAFETY: 이 스레드가 만든 창만 다루고, 끝나기 전에 없앤다. 포인터는 모두 지역 변수.
    unsafe {
        let t0 = Instant::now();
        let mut msg: MSG = std::mem::zeroed();
        PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
        shared.thread_id.store(GetCurrentThreadId(), Ordering::SeqCst);
        // 물리 px로 놓고 원본도 물리 px(혼합 배율). 프로세스가 이미 PMv2여도 해가 없다.
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if shared.cancel.load(Ordering::SeqCst) {
            return;
        }
        if MagInitialize() == 0 {
            let _ = init.send(Err(format!("MagInitialize failed ({})", GetLastError())));
            return;
        }
        let inst = GetModuleHandleW(std::ptr::null());
        register_class(inst);
        // 숨긴 채 1×1로 만든다(WS_VISIBLE 없음) — 확대할 때 모니터로 옮긴다
        let host = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            CLASS,
            w!("screen-ink magnifier"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            inst,
            std::ptr::null(),
        );
        if host.is_null() {
            let e = GetLastError();
            MagUninitialize();
            let _ = init.send(Err(format!("magnifier host window failed ({e})")));
            return;
        }
        shared.hwnd.store(host as isize, Ordering::SeqCst);
        SetLayeredWindowAttributes(host, 0, 255, LWA_ALPHA);
        let mag = CreateWindowExW(
            0,
            WC_MAGNIFIER,
            w!("screen-ink magnifier view"),
            WS_CHILD | WS_VISIBLE,
            0,
            0,
            1,
            1,
            host,
            std::ptr::null_mut(),
            inst,
            std::ptr::null(),
        );
        if mag.is_null() {
            let e = GetLastError();
            shared.hwnd.store(0, Ordering::SeqCst);
            DestroyWindow(host);
            MagUninitialize();
            let _ = init.send(Err(format!("WC_MAGNIFIER failed ({e})")));
            return;
        }
        if shared.cancel.load(Ordering::SeqCst) || init.send(Ok(host as isize)).is_err() {
            shared.hwnd.store(0, Ordering::SeqCst);
            DestroyWindow(host);
            MagUninitialize();
            return;
        }
        log::info!("magnifier prewarmed in {} ms", t0.elapsed().as_millis());

        let mut showing: Option<Showing> = None;
        'run: loop {
            if shared.cancel.load(Ordering::SeqCst) {
                break 'run;
            }
            // 숨긴 동안은 메시지를 기다리고, 보이는 동안은 쌓인 것만 돌린다
            if showing.is_none() {
                let r = GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0);
                if r == 0 || r == -1 {
                    break 'run;
                }
                if !handle(shared, host, mag, &msg, &mut showing) {
                    break 'run;
                }
                continue;
            }
            while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                if msg.message == WM_QUIT || !handle(shared, host, mag, &msg, &mut showing) {
                    break 'run;
                }
            }
            let Some(s) = showing.as_mut() else { continue };
            let l = shared.latest();
            if l.heartbeat.elapsed() > WATCHDOG {
                log::warn!("magnifier watchdog: no heartbeat for {} ms — hiding", l.heartbeat.elapsed().as_millis());
                shared.lost.store(true, Ordering::SeqCst);
                hide(host, &mut showing);
                continue;
            }
            if s.scale != Some(l.scale) {
                let mut t = MAGTRANSFORM { v: transform(l.scale) };
                if MagSetWindowTransform(mag, &mut t) != 0 {
                    s.scale = Some(l.scale);
                } else {
                    log::warn!("MagSetWindowTransform failed ({})", GetLastError());
                }
            }
            if HIDE_SYSTEM_CURSOR && should_hide_system_cursor(l.locked, l.follow) {
                s.cursor.sync(s.monitor);
            } else {
                s.cursor.restore();
            }
            // 원본을 다시 비춘다 — 이 호출이 주사율만큼 막혀 프레임 박자가 된다(REPORT §3)
            let t = Instant::now();
            if MagSetWindowSource(mag, rect(l.source)) == 0 {
                s.src_err_streak += 1;
                if s.src_err_streak == 1 {
                    log::warn!("MagSetWindowSource failed ({})", GetLastError());
                }
                if s.src_err_streak >= 30 {
                    shared.lost.store(true, Ordering::SeqCst);
                    hide(host, &mut showing);
                    continue;
                }
            } else {
                s.src_err_streak = 0;
            }
            InvalidateRect(mag, std::ptr::null(), 0);
            s.stats.frame();
            let took = t.elapsed();
            if took < NO_BLOCK {
                std::thread::sleep(FRAME - took);
            }
        }

        hide(host, &mut showing);
        shared.hwnd.store(0, Ordering::SeqCst);
        DestroyWindow(host);
        MagUninitialize();
    }
}

/// 메시지 하나. `false` = 스레드를 끝낸다.
unsafe fn handle(shared: &Shared, host: HWND, mag: HWND, msg: &MSG, showing: &mut Option<Showing>) -> bool {
    match msg.message {
        WM_EXIT => false,
        WM_WAKE => {
            while let Some(cmd) = shared.take_cmd() {
                match cmd {
                    // SAFETY: 이 스레드가 만든 창.
                    Cmd::Show { monitor, exclude, reply } => {
                        let r = unsafe { show(shared, host, mag, monitor, &exclude, showing) };
                        let _ = reply.send(r);
                    }
                    Cmd::Hide { reply } => {
                        // SAFETY: 위와 같음.
                        unsafe { hide(host, showing) };
                        let _ = reply.send(());
                    }
                }
            }
            true
        }
        _ => {
            // SAFETY: 이 스레드 대기열의 메시지.
            unsafe {
                TranslateMessage(msg);
                DispatchMessageW(msg);
            }
            true
        }
    }
}

/// 그 모니터로 옮기고 → 제외 목록·배율·원본 검증 후 → 보이고 맨 위로. 첫 그림까지 한 프레임.
unsafe fn show(shared: &Shared, host: HWND, mag: HWND, m: PhysRect, exclude: &[isize], showing: &mut Option<Showing>) -> Result<(), String> {
    // SAFETY: 이 스레드가 만든 창, 버퍼는 지역 변수.
    unsafe {
        hide(host, showing);
        if SetWindowPos(host, HWND_TOPMOST, m.x, m.y, m.w, m.h, SWP_NOACTIVATE) == 0 {
            return Err(format!("magnifier move failed ({})", GetLastError()));
        }
        SetWindowPos(mag, std::ptr::null_mut(), 0, 0, m.w, m.h, SWP_NOACTIVATE | SWP_NOZORDER);
        // 자기 창 제외(무한 거울 0, R-ZOOM-4). 호스트는 자동으로 빠지지만 함께 넣어 둔다.
        let mut filter: Vec<HWND> = filter_list(host as isize, exclude).into_iter().map(|h| h as HWND).collect();
        if MagSetWindowFilterList(mag, MW_FILTERMODE_EXCLUDE, filter.len() as i32, filter.as_mut_ptr()) == 0 {
            log::warn!("MagSetWindowFilterList failed ({})", GetLastError());
        }
        let l = shared.latest();
        let mut t = MAGTRANSFORM { v: transform(l.scale) };
        if MagSetWindowTransform(mag, &mut t) == 0 {
            return Err(format!("MagSetWindowTransform failed ({})", GetLastError()));
        }
        if MagSetWindowSource(mag, rect(l.source)) == 0 {
            return Err(format!("MagSetWindowSource failed ({})", GetLastError()));
        }
        ShowWindow(host, SW_SHOWNOACTIVATE);
        SetWindowPos(host, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOSIZE | SWP_NOMOVE);
        InvalidateRect(mag, std::ptr::null(), 0);
        UpdateWindow(mag);
        let mut s = Showing {
            monitor: m,
            scale: Some(l.scale),
            src_err_streak: 0,
            cursor: CursorState::default(),
            stats: FrameStats::new(),
        };
        if HIDE_SYSTEM_CURSOR && should_hide_system_cursor(l.locked, l.follow) {
            s.cursor.sync(m);
        }
        *showing = Some(s);
        Ok(())
    }
}

unsafe fn hide(host: HWND, showing: &mut Option<Showing>) {
    let Some(mut s) = showing.take() else { return };
    // SAFETY: 이 스레드가 만든 창.
    unsafe {
        ShowWindow(host, SW_HIDE);
        s.cursor.restore();
    }
    log::info!("{}", s.stats.line());
}
} // mod win_impl

#[cfg(windows)]
pub(crate) use win_impl::{spawn_mouse_hook, HookFn, MouseHook};
#[cfg(windows)]
pub use win_impl::WinMagnifier;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 휠_누적_120마다_한_칸_위는_음수() {
        assert_eq!(wheel_steps(0, 120), (0, -1));
        assert_eq!(wheel_steps(0, -120), (0, 1));
        assert_eq!(wheel_steps(0, 240), (0, -2));
        // 고해상도 휠: 40씩 세 번 = 한 칸
        let (a, d) = wheel_steps(0, 40);
        assert_eq!((a, d), (40, 0));
        let (a, d) = wheel_steps(a, 40);
        assert_eq!((a, d), (80, 0));
        assert_eq!(wheel_steps(a, 40), (0, -1));
        // 방향이 바뀌면 누적을 버린다
        assert_eq!(wheel_steps(100, -30), (-30, 0));
        assert_eq!(wheel_steps(0, 0), (0, 0));
    }

    #[test]
    fn 시프트_휠과_다른_모니터_휠은_넘긴다() {
        assert!(eats_wheel(true, false));
        assert!(!eats_wheel(true, true), "Shift+휠은 아래 앱으로(사용자 결정)");
        assert!(!eats_wheel(false, false));
        assert!(!eats_wheel(false, true));
    }

    #[test]
    fn 확대_행렬과_원본_사각형() {
        assert_eq!(transform(2.5), [2.5, 0.0, 0.0, 0.0, 2.5, 0.0, 0.0, 0.0, 1.0]);
        #[cfg(windows)]
        {
            let r = rect(PhysRect::new(-1920, -200, 640, 360));
            assert_eq!((r.left, r.top, r.right, r.bottom), (-1920, -200, -1280, 160));
        }
    }

    #[test]
    fn 제외_목록은_호스트가_맨_앞이고_중복_없음() {
        assert_eq!(filter_list(7, &[3, 0, 7, 3, 9]), vec![7, 3, 9]);
        assert_eq!(filter_list(7, &[]), vec![7]);
    }

    #[test]
    fn 마우스_훅_3상태_전환_및_경계밖_우클릭_흡수_디바운스() {
        let mon = PhysRect::new(0, 0, 1920, 1080);
        let mut m = MouseHookMachine::new(mon);
        let inside = PhysPoint { x: 500, y: 400 };
        let outside = PhysPoint { x: 2100, y: 400 };

        // 1) 진입 전 눌린 up은 통과
        assert_eq!(m.step_at(MouseHookInput::LeftUp, 1, false, 10), (false, None));
        assert_eq!(m.step_at(MouseHookInput::RightUp, 1, false, 10), (false, None));

        // 2) Active 중 우클릭 → 컨텍스트 메뉴 차단을 위해 흡수만(Unlock 미발행)
        assert_eq!(m.step_at(MouseHookInput::RightDown { cursor: inside }, 1, false, 20), (true, None));
        assert_eq!(m.step_at(MouseHookInput::RightUp, 1, false, 30), (true, None));

        // 3) 휠 → 소비 및 세션 스탬프 전달
        assert_eq!(
            m.step_at(MouseHookInput::Wheel { cursor: inside, delta: 120, shift: false }, 1, false, 40),
            (true, Some((ZoomHookEvent::Wheel { dy: -1, session: 1, cursor: inside }, 1)))
        );

        // 4) 좌클릭 → Lock 발행 후 즉시 Transitioning 전이, 50 ms 고속 더블 좌클릭(S06)은 훅이 흡수
        assert_eq!(
            m.step_at(MouseHookInput::LeftDown { cursor: inside }, 1, false, 100),
            (true, Some((ZoomHookEvent::Lock { session: 1, cursor: inside }, 1)))
        );
        assert_eq!(m.mode(), HookMode::Transitioning);
        assert_eq!(m.step_at(MouseHookInput::LeftUp, 1, false, 120), (true, None));
        assert_eq!(m.step_at(MouseHookInput::LeftDown { cursor: inside }, 1, false, 150), (true, None));
        assert_eq!(m.step_at(MouseHookInput::LeftUp, 1, false, 160), (true, None));

        // 5) Paused 상태에서 짝 없는 입력은 모두 통과, 짝 LeftUp 1회(S05)는 Paused에서도 흡수
        m.arm_return_from_draw(200);
        assert_eq!(m.step_at(MouseHookInput::LeftDown { cursor: inside }, 2, false, 300), (true, Some((ZoomHookEvent::Lock { session: 2, cursor: inside }, 1))));
        m.mark_draw_visible();
        assert_eq!(m.mode(), HookMode::Paused);
        // S05: 500ms 홀드 뒤 Paused에서 LeftUp이 도착해도 1회 깔끔히 삼킴
        assert_eq!(m.step_at(MouseHookInput::LeftUp, 2, false, 800), (true, None));
        assert_eq!(m.step_at(MouseHookInput::LeftUp, 2, false, 810), (false, None));
        assert_eq!(m.step_at(MouseHookInput::LeftDown { cursor: inside }, 2, false, 820), (false, None));
        assert_eq!(m.step_at(MouseHookInput::RightDown { cursor: inside }, 2, false, 830), (false, None));

        // 6) S08/P1-4: arm_return_from_draw 직후 짝 없는 RightUp은 OS에 통과(VK_RBUTTON 잔류 방지), 220ms 디바운스 내 RightDown은 흡수
        m.arm_return_from_draw(900);
        assert_eq!(m.mode(), HookMode::Active);
        assert_eq!(m.step_at(MouseHookInput::RightUp, 3, false, 950), (false, None));
        assert_eq!(m.step_at(MouseHookInput::RightDown { cursor: outside }, 3, false, 1050), (true, None));
        assert_eq!(m.step_at(MouseHookInput::RightUp, 3, false, 1060), (true, None));
        assert_eq!(m.step_at(MouseHookInput::RightDown { cursor: outside }, 3, false, 1130), (false, None));

        // 7) DZ-02: 600ms 콜드 판서 진입 중 확대 훅 부활 0건, 2000ms+에폭 워치독으로 Active 복구
        assert!(m.step_at(MouseHookInput::LeftDown { cursor: inside }, 4, false, 2000).0);
        assert_eq!(m.mode(), HookMode::Transitioning);
        assert_eq!(m.step_at(MouseHookInput::Wheel { cursor: inside, delta: 120, shift: false }, 4, false, 2600), (true, None));
        assert_eq!(m.mode(), HookMode::Transitioning);
        assert_eq!(m.step_at(MouseHookInput::LeftDown { cursor: inside }, 4, false, 4000), (true, Some((ZoomHookEvent::Lock { session: 4, cursor: inside }, 1))));
        assert_eq!(m.mode(), HookMode::Transitioning);
        m.cancel_transition();
        assert_eq!(m.mode(), HookMode::Active);
        assert_eq!(m.step_at(MouseHookInput::LeftUp, 4, false, 4020), (true, None));

        // 8) draining 중에는 실제 down과 짝을 이룬 LeftUp·RightUp만 마저 삼키고 새 입력은 통과
        m.arm_return_from_draw(5000);
        assert!(m.step_at(MouseHookInput::LeftDown { cursor: inside }, 5, false, 5010).0);
        assert!(m.step_at(MouseHookInput::RightDown { cursor: inside }, 5, false, 5012).0);
        assert_eq!(m.step(MouseHookInput::LeftDown { cursor: inside }, 5, true), (false, None));
        assert_eq!(m.step(MouseHookInput::RightUp, 5, true), (true, None));
        assert_eq!(m.step(MouseHookInput::LeftUp, 5, true), (true, None));
        assert_eq!(m.pending_ups_mask(), 0);
        let (rd, ru) = m.swallowed_right_counts();
        assert_eq!(rd, ru, "우클릭 Down/Up 짝 불변식");

        // 9) 모니터 밖 클릭·Shift+휠 → 통과
        assert_eq!(m.step_at(MouseHookInput::LeftDown { cursor: outside }, 6, false, 6000), (false, None));
        assert_eq!(m.step_at(MouseHookInput::Wheel { cursor: inside, delta: 120, shift: true }, 6, false, 6000), (false, None));
    }

    #[test]
    fn 커서_숨김과_hud_포인터_정책() {
        assert!(!should_hide_system_cursor(false, FollowMode::Pointer));
        assert!(!should_hide_system_cursor(true, FollowMode::Pointer));
        assert!(should_hide_system_cursor(false, FollowMode::Smooth));
        assert!(!should_hide_system_cursor(true, FollowMode::Smooth));
        assert!(should_hide_system_cursor(false, FollowMode::Instant));
        assert!(!should_hide_system_cursor(true, FollowMode::Instant));
    }
}
