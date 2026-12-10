//! 실시간 확대(5.1, R-ZOOM-1·4) — Windows Magnification API 돋보기 어댑터.
//!
//! 스파이크 실측(spikes/REPORT.md §3)에 맞춘 구조:
//! - **돋보기 스레드 하나가 창을 쥔다**: 호스트 창(맨 위·클릭 통과·활성화 안 함) + 자식 `WC_MAGNIFIER`(확대 커서).
//!   Mag* 호출은 창을 만든 그 스레드에서만. 첫 `WC_MAGNIFIER` 생성이 약 0.9 s(이후도 약 145 ms)라
//!   **앱 시작 때 숨겨서 한 번 만들어 두고**(`prewarm`) 확대마다 그 모니터로 옮겨 보이기·숨기기만 한다.
//! - **배율과 위치는 행렬 하나로, 원본은 보일 때 한 번만**: 원본 사각형은 모니터 전체로 `show`에서 한 번 정하고
//!   이후 배율·위치는 `MAGTRANSFORM`(배율 + 이동 성분) 한 번의 호출로만 바꾼다. 실측(2026-12-03, 격자·커서 고정 휠):
//!   - 배율(`MagSetWindowTransform`)과 원본(`MagSetWindowSource`)을 따로 바꾸면 각 호출이 화면에 합성돼
//!     "새 배율 + 이전 원본" 프레임이 끼어 휠 한 칸마다 화면이 최대 80 px 튄다.
//!   - 돋보기는 원본을 정할 때의 배율 `k`로 원본 원점 오프셋(`k·원점`)을 기억해 두고, 배율을 바꾸는 호출의 그림에
//!     그 값을 그대로 쓴다. 프레임마다 원본을 다시 정하면 원점이 (0,0)이 아닌 모니터(왼쪽·위 보조 모니터)에서
//!     배율이 바뀐 한 프레임이 `(k−s)·원점`만큼 밀린다(최대 77 px). 그래서 원본은 다시 정하지 않고
//!     이동 성분에서 그 차이를 미리 보정한다(`transform`). 결과: 두 모니터 모두 1 px 이내.
//!   - 실수 원점을 그대로 쓰므로 정수 원본 반올림 떨림도 없다.
//! - **보이는 화면은 창별 DWM 썸네일 합성이 기본**(2026-12-10, [`crate::thumb_lens`]): `WC_MAGNIFIER`는 최근접 확대라
//!   1.2배처럼 살짝 키우면 1px 획이 약 34% 흔들린다. 호스트 창 안에 화면의 창들을 '클라이언트만' 썸네일로 배율대로 겹치면
//!   DWM이 쌍선형으로 늘려 변동이 3.5%로 준다(실앱 1.5배 0.1%). 호스트는 캡처 제외가 아니라 녹화·공유에도 그대로 찍힌다.
//!   아래 깔린 확대기는 보일 때 한 번만 그리고, 고정(Freeze) 때 멈춘 그림을 만들며, 합성을 못 쓰면 예전처럼 매 프레임 그린다.
//! - **프레임 = (합성: 바뀐 겹만 갱신 | 확대기: `InvalidateRect`) + `DwmFlush`**: 박자는 합성 주기에 맞춘다
//!   (합성 대기가 짧으면 모니터 주기에 맞춰 쉬고 원격 세션에서는 30 Hz 이하로 제한한다). 서비스는 `update`로 최신 뷰포트만 넘긴다(잠금 하나).
//! - **휠 훅은 따로 도는 스레드**(`WH_MOUSE_LL`, 확대 중에만): 프레임 루프가 막히는 스레드에 훅을 두면 시스템 전체
//!   마우스가 그만큼 늦어진다. 확대 모니터 안 세로 휠만 먹고, **Shift+휠은 아래 앱으로 넘긴다**(사용자 결정 2026-11-26).
//!   저수준 *키보드* 훅은 쓰지 않는다(R-KEY-1).
//! - 자기 창(호스트는 자동, HUD·섬·팝오버는 명시)을 `MagSetWindowFilterList(EXCLUDE)`로 원본에서 뺀다(무한 거울 0).
//! - 서비스가 3초 넘게 갱신하지 않으면(멈춤·교착) 스스로 숨기고 커서를 되돌린다 → 다음 `update`가 `Err`.
//! - `stop`은 숨김을 요청하고 즉시 돌아온다. 바로 화면을 찍는 경로는 `wait_hidden`에서 숨김과 합성을 확인한다.

use ink_domain::geometry::{PhysPoint, PhysRect};
use ink_domain::zoom::ViewportF;
use std::sync::atomic::{AtomicBool as StdAtomicBool, AtomicU64 as StdAtomicU64, Ordering as StdOrdering};
use std::sync::{mpsc as std_mpsc, Mutex as StdMutex, OnceLock};
use std::time::{Duration, Instant};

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
use windows_sys::core::{s, w, PCWSTR};
#[cfg(windows)]
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WAIT_FAILED, WPARAM};
#[cfg(windows)]
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
#[cfg(windows)]
use windows_sys::Win32::Graphics::Gdi::{InvalidateRect, UpdateWindow};
#[cfg(windows)]
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
#[cfg(windows)]
use windows_sys::Win32::System::Threading::{GetCurrentThreadId, SetWaitableTimer, CREATE_WAITABLE_TIMER_HIGH_RESOLUTION};
#[cfg(windows)]
use windows_sys::Win32::UI::HiDpi::{SetThreadDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
#[cfg(windows)]
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_SHIFT};
#[cfg(windows)]
use windows_sys::Win32::UI::Magnification::{
    MagInitialize, MagSetWindowFilterList, MagSetWindowSource, MagSetWindowTransform, MagUninitialize, MAGTRANSFORM, MW_FILTERMODE_EXCLUDE,
    WC_MAGNIFIER,
};
#[cfg(windows)]
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, GetSystemMetrics,
    GetWindowDisplayAffinity, IsWindowVisible, KillTimer, LoadCursorW, MsgWaitForMultipleObjectsEx, PeekMessageW, PostMessageW, PostThreadMessageW,
    RegisterClassExW, SetLayeredWindowAttributes, SetTimer, SetWindowDisplayAffinity, SetWindowPos, SetWindowsHookExW, ShowWindow,
    TranslateMessage, UnhookWindowsHookEx, HC_ACTION, HWND_TOPMOST, IDC_ARROW, LWA_ALPHA, MSG, MSLLHOOKSTRUCT, MWMO_INPUTAVAILABLE,
    PM_NOREMOVE, PM_REMOVE, QS_ALLINPUT, SM_REMOTESESSION, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE,
    SW_SHOWNOACTIVATE, WH_MOUSE_LL, WM_APP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEWHEEL, WM_NULL, WM_QUIT, WM_RBUTTONDOWN, WM_RBUTTONUP, WNDCLASSEXW,
    WS_CHILD, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP, WS_VISIBLE,
};

#[cfg(windows)]
const WDA_NONE: u32 = 0x0;
#[cfg(windows)]
const WDA_EXCLUDEFROMCAPTURE: u32 = 0x11;
/// 서비스가 이만큼 갱신하지 않으면 스스로 숨긴다.
#[cfg(windows)]
const WATCHDOG: Duration = Duration::from_secs(3);
/// 첫 진입이 미리 만들기보다 빠르면 기다리는 한도(첫 `WC_MAGNIFIER` ≈ 0.9 s).
#[cfg(windows)]
const INIT_TIMEOUT: Duration = Duration::from_secs(3);
#[cfg(windows)]
const CMD_TIMEOUT: Duration = Duration::from_secs(1);
/// 돋보기 스레드 깨우기(명령이 대기열에 있음) · 끝내기 · 훅 재설치.
#[cfg(windows)]
const WM_WAKE: u32 = WM_APP + 0x51;
#[cfg(windows)]
const WM_EXIT: u32 = WM_APP + 0x52;
#[cfg(windows)]
const WM_REINSTALL_HOOK: u32 = WM_APP + 0x53;
#[cfg(windows)]
const WM_DRAIN_HOOK: u32 = WM_APP + 0x54;
#[cfg(windows)]
const CLASS: PCWSTR = w!("ScreenInkMagnifierHost");
/// 휠 한 칸(`WHEEL_DELTA`).
pub const WHEEL_NOTCH: i32 = 120;

// ───────────── 순수 계산(시험은 화면 없이) ─────────────

/// 프레임 루프 한 바퀴의 목표 주기(60 Hz 근사).
pub const FRAME_PERIOD: Duration = Duration::from_millis(16);

/// `DwmFlush`가 이보다 짧게 기다렸으면 합성 박자를 기다리지 않고 곧바로 돌아온 것으로 본다.
/// 360 Hz에서도 정상 대기는 이보다 길고, 원격 데스크톱·모니터 절전의 즉시 반환은 수 µs다.
pub const DWM_MIN_WAIT: Duration = Duration::from_micros(500);

/// 프레임 루프가 막힘 없이 돌았을 때 더 잘 시간. 판정은 `DwmFlush` 자체의 대기 시간(`flush_took`)으로 한다.
/// 실패했거나 `DWM_MIN_WAIT`보다 짧게 돌아오면 한 바퀴 전체(`loop_took`)를 뺀 남은 주기만큼 쉰다.
/// 정상 DWM 대기면 0.
pub fn remaining_frame_sleep(loop_took: Duration, flush_took: Duration, frame: Duration, dwm_ok: bool) -> Duration {
    if dwm_ok && flush_took >= DWM_MIN_WAIT {
        return Duration::ZERO;
    }
    frame.saturating_sub(loop_took)
}

pub const PACER_NO_BLOCK: Duration = Duration::from_millis(2);
pub const PACER_FAST_STREAK_LIMIT: u32 = 3;
pub const PACER_DWM_PROBE_INTERVAL: Duration = Duration::from_secs(2);
pub const REMOTE_MIN_PERIOD: Duration = Duration::from_nanos(33_333_333);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PacerMode {
    Source,
    Dwm,
    Timer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameWait {
    None,
    DwmFlush,
    Sleep(Duration),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PacerModeCounts {
    pub source: u64,
    pub dwm: u64,
    pub timer: u64,
}

pub struct FramePacer {
    remote: bool,
    mode: PacerMode,
    period: Duration,
    fast_streak: u32,
    next_probe: Option<Instant>,
    counts: PacerModeCounts,
}

impl FramePacer {
    pub fn new(refresh_period: Duration, remote_session: bool) -> Self {
        let period = if remote_session { refresh_period.max(REMOTE_MIN_PERIOD) } else { refresh_period };
        Self {
            remote: remote_session,
            mode: if remote_session { PacerMode::Timer } else { PacerMode::Dwm },
            period,
            fast_streak: 0,
            next_probe: None,
            counts: PacerModeCounts::default(),
        }
    }

    pub fn set_period(&mut self, refresh_period: Duration) {
        self.period = if self.remote { refresh_period.max(REMOTE_MIN_PERIOD) } else { refresh_period };
    }

    pub fn mode(&self) -> PacerMode {
        self.mode
    }

    pub fn period(&self) -> Duration {
        self.period
    }

    pub fn counts(&self) -> PacerModeCounts {
        self.counts
    }

    pub fn after_source(&mut self, src_took: Duration, now: Instant) -> FrameWait {
        if self.remote {
            self.mode = PacerMode::Timer;
            self.counts.timer += 1;
            return FrameWait::Sleep(self.period.saturating_sub(src_took));
        }
        if src_took >= PACER_NO_BLOCK {
            self.mode = PacerMode::Source;
            self.fast_streak = 0;
            self.next_probe = None;
            self.counts.source += 1;
            return FrameWait::None;
        }
        if self.mode == PacerMode::Timer {
            if self.next_probe.is_some_and(|t| now >= t) {
                self.next_probe = Some(now + PACER_DWM_PROBE_INTERVAL);
                return FrameWait::DwmFlush;
            }
            self.counts.timer += 1;
            return FrameWait::Sleep(self.period.saturating_sub(src_took));
        }
        FrameWait::DwmFlush
    }

    pub fn after_dwm(&mut self, src_took: Duration, flush_took: Duration, dwm_ok: bool, now: Instant) -> Duration {
        let rest = remaining_frame_sleep(src_took + flush_took, flush_took, self.period, dwm_ok);
        if rest.is_zero() {
            self.mode = PacerMode::Dwm;
            self.fast_streak = 0;
            self.next_probe = None;
            self.counts.dwm += 1;
            Duration::ZERO
        } else {
            self.fast_streak = self.fast_streak.saturating_add(1);
            if self.mode == PacerMode::Timer || self.fast_streak >= PACER_FAST_STREAK_LIMIT {
                self.mode = PacerMode::Timer;
                self.next_probe = Some(now + PACER_DWM_PROBE_INTERVAL);
                self.counts.timer += 1;
            } else {
                self.counts.dwm += 1;
            }
            rest
        }
    }
}

#[cfg(any(windows, test))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FrameWaitAction {
    Dispatch,
    Control,
    Frame,
    Wait,
}

#[cfg(any(windows, test))]
fn frame_wait_action(remaining: Duration, control: bool, message: bool) -> FrameWaitAction {
    if control {
        FrameWaitAction::Control
    } else if remaining.is_zero() {
        FrameWaitAction::Frame
    } else if message {
        FrameWaitAction::Dispatch
    } else {
        FrameWaitAction::Wait
    }
}

pub trait FrameWaiter {
    fn now(&self) -> Instant;
    fn dwm_flush(&mut self) -> (bool, Duration);
    fn sleep(&mut self, dur: Duration);
}

pub fn run_paced_frame<W: FrameWaiter>(pacer: &mut FramePacer, waiter: &mut W, src_took: Duration) {
    let wait = pacer.after_source(src_took, waiter.now());
    match wait {
        FrameWait::None => {}
        FrameWait::DwmFlush => {
            let (ok, flush_took) = waiter.dwm_flush();
            let rest = pacer.after_dwm(src_took, flush_took, ok, waiter.now());
            if !rest.is_zero() {
                waiter.sleep(rest);
            }
        }
        FrameWait::Sleep(d) => {
            if !d.is_zero() {
                waiter.sleep(d);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopKind {
    None,
    Win,
    Gpu,
}

#[derive(Clone, Debug)]
pub struct HideSettleState {
    active_showing: bool,
    paused_visible: bool,
    needs_settle: bool,
}

impl Default for HideSettleState {
    fn default() -> Self {
        Self::new()
    }
}

impl HideSettleState {
    pub fn new() -> Self {
        Self {
            active_showing: false,
            paused_visible: false,
            needs_settle: false,
        }
    }

    pub fn on_shown(&mut self) {
        self.active_showing = true;
        self.paused_visible = false;
        self.needs_settle = false;
    }

    pub fn on_stop_async(&mut self, kind: StopKind) {
        let was_visible = self.active_showing || self.paused_visible;
        self.active_showing = false;
        self.paused_visible = false;
        self.needs_settle |= was_visible && kind == StopKind::Win;
    }

    pub fn on_pause_settled(&mut self) {
        self.active_showing = false;
        self.paused_visible = false;
        self.needs_settle = false;
    }

    pub fn on_freeze_fallback_settled(&mut self) {
        self.active_showing = false;
        self.paused_visible = false;
        self.needs_settle = false;
    }

    pub fn on_hide_paused_async(&mut self) {
        if self.paused_visible {
            self.paused_visible = false;
            self.needs_settle = true;
        }
    }

    pub fn mark_paused_visible(&mut self) {
        self.active_showing = false;
        self.paused_visible = true;
    }

    pub fn confirm(&mut self, settle: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
        if self.needs_settle {
            settle()?;
            self.needs_settle = false;
        }
        Ok(())
    }

}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CmdLinkError {
    Stalled,
    Timeout,
    Disconnected,
}

pub struct CmdLinkState {
    timed_out_seq: StdAtomicU64,
    sent_seq: StdAtomicU64,
    done_seq: StdAtomicU64,
}

impl Default for CmdLinkState {
    fn default() -> Self {
        Self::new()
    }
}

impl CmdLinkState {
    pub const fn new() -> Self {
        Self {
            timed_out_seq: StdAtomicU64::new(0),
            sent_seq: StdAtomicU64::new(0),
            done_seq: StdAtomicU64::new(0),
        }
    }

    pub fn is_stalled(&self) -> bool {
        self.timed_out_seq.load(StdOrdering::Acquire) > self.done_seq()
    }

    pub fn next_seq(&self) -> u64 {
        self.sent_seq.fetch_add(1, StdOrdering::AcqRel) + 1
    }

    pub fn mark_done(&self, seq: u64) {
        self.done_seq.fetch_max(seq, StdOrdering::AcqRel);
    }

    pub fn done_seq(&self) -> u64 {
        self.done_seq.load(StdOrdering::Acquire)
    }

    pub fn call_sync<T, F>(&self, timeout: Duration, send_fn: F) -> Result<T, CmdLinkError>
    where
        F: FnOnce(u64, std_mpsc::Sender<T>) -> bool,
    {
        if self.is_stalled() {
            return Err(CmdLinkError::Stalled);
        }
        let seq = self.next_seq();
        let (tx, rx) = std_mpsc::channel();
        if !send_fn(seq, tx) {
            return Err(CmdLinkError::Disconnected);
        }
        match rx.recv_timeout(timeout) {
            Ok(v) => Ok(v),
            Err(std_mpsc::RecvTimeoutError::Timeout) => {
                self.timed_out_seq.fetch_max(seq, StdOrdering::AcqRel);
                Err(CmdLinkError::Timeout)
            }
            Err(std_mpsc::RecvTimeoutError::Disconnected) => Err(CmdLinkError::Disconnected),
        }
    }

    #[cfg(any(windows, test))]
    fn call_visual<T>(
        &self,
        timeout: Duration,
        send: impl FnOnce(u64, std_mpsc::Sender<T>) -> bool,
        hide: impl FnOnce(),
    ) -> Result<T, CmdLinkError> {
        let result = self.call_sync(timeout, send);
        if matches!(result, Err(CmdLinkError::Timeout)) {
            // 이미 적용 중인 명령도 같은 FIFO에서 다음 세션의 표시보다 먼저 되돌린다.
            hide();
        }
        result
    }

    #[cfg(any(windows, test))]
    fn apply_visual<T>(&self, generation: u64, action: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        if generation <= self.timed_out_seq.load(StdOrdering::Acquire) {
            return Err("expired magnifier command".into());
        }
        action()
    }

    pub fn send_async<F>(&self, send_fn: F) -> bool
    where
        F: FnOnce(u64) -> bool,
    {
        let seq = self.next_seq();
        send_fn(seq)
    }
}

#[cfg(any(windows, test))]
fn settled_after_hide_timeout(done_seq: u64, hide_seq: u64, hidden: impl FnOnce() -> bool, wait_two_frames: impl FnOnce()) -> bool {
    if done_seq < hide_seq || !hidden() {
        return false;
    }
    wait_two_frames();
    true
}

pub const SHOW_TIMEOUT: Duration = Duration::from_millis(300);

/// 판서·캡처 전환의 고정(`Freeze`) 명령 상한. 창별 썸네일 합성이 켜져 있으면 고정 때 확대기로 마지막 화면을
/// 한 번 동기로 다시 그리고 DWM 합성을 기다리므로(큰 모니터·느린 GPU에서 수십 ms), 프레임 예산(최소 50 ms)만 주면
/// 시간 초과로 전환이 실패했다(2.0.6, "화면을 가져오지 못했어요"). 표시와 같은 상한까지 기다린다.
pub fn freeze_cmd_budget(frame_budget: Duration) -> Duration {
    frame_budget.max(SHOW_TIMEOUT)
}

pub fn frame_cmd_budget(period: Duration) -> Duration {
    period.saturating_mul(3).max(Duration::from_millis(50)).min(Duration::from_millis(300))
}

pub fn hook_alive(aborted: bool, dead: bool) -> bool {
    !aborted && !dead
}

pub fn try_reinstall_hook<F: FnMut() -> bool>(dead: &StdAtomicBool, mut reinstall: F) -> bool {
    let ok = reinstall();
    if !ok {
        dead.store(true, StdOrdering::Release);
    }
    ok
}

pub const REFRESH_MIN_HZ: u32 = 24;
pub const REFRESH_MAX_HZ: u32 = 240;
pub const DEFAULT_REFRESH_PERIOD: Duration = Duration::from_nanos(16_666_667);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefreshSource {
    QueryDisplayConfig { num: u32, den: u32 },
    DevMode { hz: u32 },
    Default,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RefreshTiming {
    pub period: Duration,
    pub source: RefreshSource,
}

pub fn clamp_refresh_hz(hz: u32) -> u32 {
    hz.clamp(REFRESH_MIN_HZ, REFRESH_MAX_HZ)
}

pub fn refresh_period_from_hz(hz: u32) -> Duration {
    let clamped = clamp_refresh_hz(hz);
    Duration::from_nanos((1_000_000_000u64 / u64::from(clamped)).max(1))
}

pub fn refresh_period_from_rational(num: u32, den: u32) -> Option<Duration> {
    if num == 0 || den == 0 {
        return None;
    }
    let hz = (f64::from(num) / f64::from(den)).clamp(f64::from(REFRESH_MIN_HZ), f64::from(REFRESH_MAX_HZ));
    if !hz.is_finite() || hz <= 0.0 {
        return None;
    }
    let ns = (1_000_000_000.0 / hz).round().max(1.0) as u64;
    Some(Duration::from_nanos(ns))
}

pub fn swapchain_wait_budget_ms(period: Duration) -> u32 {
    (period.as_nanos().saturating_mul(2)).div_ceil(1_000_000).clamp(16, 200) as u32
}

struct RefreshCacheState {
    gen: u64,
    entries: Vec<(PhysRect, RefreshTiming)>,
}

pub struct RefreshCache {
    gen: StdAtomicU64,
    state: StdMutex<RefreshCacheState>,
}

impl Default for RefreshCache {
    fn default() -> Self {
        Self::new()
    }
}

impl RefreshCache {
    pub const fn new() -> Self {
        Self {
            gen: StdAtomicU64::new(0),
            state: StdMutex::new(RefreshCacheState {
                gen: 0,
                entries: Vec::new(),
            }),
        }
    }

    pub fn generation(&self) -> u64 {
        self.gen.load(StdOrdering::Acquire)
    }

    pub fn invalidate(&self) {
        self.gen.fetch_add(1, StdOrdering::AcqRel);
    }

    pub fn get_or_query<F>(&self, monitor: PhysRect, query: F) -> RefreshTiming
    where
        F: FnOnce(PhysRect) -> RefreshTiming,
    {
        let gen_before = self.gen.load(StdOrdering::Acquire);
        {
            let g = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if g.gen == gen_before {
                if let Some(&(_, timing)) = g.entries.iter().find(|(m, _)| *m == monitor) {
                    return timing;
                }
            }
        }
        let timing = query(monitor);
        let gen_after = self.gen.load(StdOrdering::Acquire);
        if gen_after == gen_before {
            let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
            if g.gen != gen_before {
                g.entries.clear();
                g.gen = gen_before;
            }
            if let Some(slot) = g.entries.iter_mut().find(|(m, _)| *m == monitor) {
                slot.1 = timing;
            } else {
                g.entries.push((monitor, timing));
            }
        }
        timing
    }
}

pub struct ExcludedWindowRegistry {
    hwnds: StdMutex<Vec<(isize, u64)>>,
    generation: StdAtomicU64,
}

impl Default for ExcludedWindowRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ExcludedWindowRegistry {
    pub const fn new() -> Self {
        Self {
            hwnds: StdMutex::new(Vec::new()),
            generation: StdAtomicU64::new(0),
        }
    }

    pub fn record(&self, hwnd: isize, excluded: bool) {
        if hwnd == 0 {
            return;
        }
        let mut g = self.hwnds.lock().unwrap_or_else(|e| e.into_inner());
        g.retain(|&(h, _)| h != hwnd);
        if excluded {
            g.push((hwnd, self.generation.fetch_add(1, StdOrdering::Relaxed)));
        }
    }

    pub fn len(&self) -> usize {
        self.hwnds.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn snapshot_verified<F>(&self, mut is_valid_excluded: F) -> Vec<isize>
    where
        F: FnMut(isize) -> bool,
    {
        let candidates = self.hwnds.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let mut valid = Vec::with_capacity(candidates.len());
        let mut stale = Vec::new();
        for (h, generation) in candidates {
            if is_valid_excluded(h) {
                valid.push(h);
            } else {
                stale.push((h, generation));
            }
        }
        if !stale.is_empty() {
            let mut g = self.hwnds.lock().unwrap_or_else(|e| e.into_inner());
            g.retain(|h| !stale.contains(h));
        }
        valid
    }
}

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

/// 뷰포트 → 3×3 확대 행렬(배율 + 이동). 원본 사각형이 모니터 전체일 때 모니터 기준 실수 원점 `(ox, oy)`가
/// 창 왼쪽 위에 오도록 `-ox·s`만큼 옮긴다 — 배율과 위치가 한 번의 호출로 함께 바뀐다.
/// `source_scale`은 원본을 정할 때의 배율: 돋보기가 기억한 `source_scale·원점` 오프셋과의 차이를 함께 보정한다.
pub fn transform(v: ViewportF, monitor: PhysRect, source_scale: f64) -> [f32; 9] {
    let s = v.scale;
    let tx = -v.ox * s + (source_scale - s) * monitor.x as f64;
    let ty = -v.oy * s + (source_scale - s) * monitor.y as f64;
    [s as f32, 0.0, tx as f32, 0.0, s as f32, ty as f32, 0.0, 0.0, 1.0]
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

/// 마우스 훅이 메인 스레드로 넘기는 사건(휠 배율 · 좌클릭 고정 · 우클릭 해제 · 전환 시간 초과).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoomHookEvent {
    Wheel { dy: i32, session: u64, cursor: PhysPoint },
    Lock { session: u64, cursor: PhysPoint },
    Unlock { session: u64, cursor: PhysPoint },
    TransitionTimedOut { session: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseHookInput {
    Wheel { cursor: PhysPoint, delta: i32, shift: bool },
    LeftDown { cursor: PhysPoint },
    LeftUp,
    RightDown { cursor: PhysPoint },
    RightUp,
}

/// 훅 전환 안전 타임아웃(A-02: 느린 웹뷰 표시 허용 + 시스템 입력 잠금 최후 안전망 5 s).
pub const TRANSITION_TIMEOUT_MS: u64 = 5000;
/// 커서가 연속 이동하는 동안 이 시간(ms) 이상 훅 이벤트가 없으면 무음 언훅으로 판정한다.
pub const HOOK_STALE_MS: u64 = 1500;
/// 훅 재설치 최소 재시도 간격(ms).
/// 커서 정지 후 간헐 이동 오탐을 막기 위해 첫 이동에서는 기준 시각만 찍고 이후 재이동까지 훅 미갱신 시 재설치한다.
pub const HOOK_REINSTALL_COOLDOWN_MS: u64 = 3000;
/// 훅 스레드가 짝 `Up` 입력을 마저 기다리는 최대 시간(ms).
#[cfg(windows)]
const DRAIN_WAIT_MS: u64 = 100;
#[cfg(windows)]
const DRAIN_TICK_MS: u32 = 10;
/// 비우기 상한을 넘긴 작업자에게 `WM_QUIT`를 보낸 뒤 언훅·종료 표시를 기다리는 추가 상한(ms).
/// 타이머 해상도(약 15.6 ms)와 스케줄링 지연 때문에 비우기 마감 직후의 종료가 첫 대기 상한을 넘을 수 있다.
#[cfg(windows)]
const QUIT_GRACE_MS: u32 = 50;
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
    reinstalled_buttons: u8,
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
            reinstalled_buttons: 0,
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
        self.mark_draw_visible_with_buttons(true, true);
    }

    /// `ZoomDraw` 진입 시 물리 버튼 상태를 반영해 이미 떼어진 버튼의 잔류 swallow를 정리한다(A-02).
    pub fn mark_draw_visible_with_buttons(&mut self, left_down: bool, right_down: bool) {
        if !left_down {
            self.swallow_left_up = false;
        }
        if !right_down {
            self.swallow_right_up = false;
        }
        // 주의: 물리 버튼이 눌려 있으면 `swallow_left_up`을 유지한다(길게 누른 채 진입한 LeftUp 1회 흡수용).
        self.epoch = self.epoch.wrapping_add(1);
        self.mode = HookMode::Paused;
        self.transition_since_ms = None;
    }

    /// 재설치 전 삼킨 Down의 표지는 다음 같은 버튼의 사건까지 유지한다.
    pub fn reset_transient(&mut self) {
        self.reinstalled_buttons = self.pending_ups_mask();
        self.right_debounce_until_ms = 0;
        self.acc = 0;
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

    fn effective_mode(&mut self, now_ms: u64) -> (HookMode, bool) {
        let mut timed_out = false;
        if self.mode == HookMode::Transitioning {
            if let Some(since) = self.transition_since_ms {
                if self.epoch == self.transition_epoch && now_ms.saturating_sub(since) >= TRANSITION_TIMEOUT_MS {
                    self.mode = HookMode::Active;
                    self.transition_since_ms = None;
                    self.swallow_left_up = false;
                    self.swallow_right_up = false;
                    self.epoch = self.epoch.wrapping_add(1);
                    timed_out = true;
                }
            }
        }
        (self.mode, timed_out)
    }

    fn eat_right_down(&mut self) -> (bool, Option<ZoomHookEvent>) {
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

    pub fn step(&mut self, input: MouseHookInput, session: u64, draining: bool) -> (bool, Option<ZoomHookEvent>) {
        self.step_at(input, session, draining, 0)
    }

    /// 반환: `(이 사건을 먹을지, 보낼 단일 ZoomHookEvent)`.
    pub fn step_at(&mut self, input: MouseHookInput, session: u64, draining: bool, now_ms: u64) -> (bool, Option<ZoomHookEvent>) {
        // 훅이 끊긴 동안 Up이 지나갔다면 새 Down이 이전 짝을 끝낸다.
        // 새 Down을 흡수하는 경로만 아래에서 다시 표지를 세운다.
        match input {
            MouseHookInput::LeftDown { .. } if self.reinstalled_buttons & 1 != 0 => {
                self.reinstalled_buttons &= !1;
                self.swallow_left_up = false;
            }
            MouseHookInput::RightDown { .. } if self.reinstalled_buttons & 2 != 0 => {
                self.reinstalled_buttons &= !2;
                self.swallow_right_up = false;
            }
            MouseHookInput::LeftUp => self.reinstalled_buttons &= !1,
            MouseHookInput::RightUp => self.reinstalled_buttons &= !2,
            _ => {}
        }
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

        let (mode, timed_out) = self.effective_mode(now_ms);
        if timed_out {
            // A-02: 5s 안전망 만료 시 입력은 즉시 통과시키고 메인에 양쪽 상태 정리를 요청한다.
            return (false, Some(ZoomHookEvent::TransitionTimedOut { session }));
        }

        match mode {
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
                MouseHookInput::LeftDown { .. } => {
                    self.swallow_left_up = false;
                    (false, None)
                }
                MouseHookInput::RightDown { .. } => {
                    self.swallow_right_up = false;
                    (false, None)
                }
                MouseHookInput::LeftUp => (std::mem::take(&mut self.swallow_left_up), None),
                MouseHookInput::RightUp => (self.take_right_up(), None),
                MouseHookInput::Wheel { .. } => {
                    self.acc = 0;
                    (false, None)
                }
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
                        (true, Some(ZoomHookEvent::Wheel { dy, session, cursor }))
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
                    (true, Some(ZoomHookEvent::Lock { session, cursor }))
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

/// Windows `LowLevelHooksTimeout` 무음 언훅 감지기(커서 이동 중 훅 무응답 감지).
#[derive(Default)]
pub struct HookHealthWatchdog {
    last_cursor: Option<PhysPoint>,
    stale_since_ms: Option<u64>,
    last_reinstall_ms: Option<u64>,
}

impl HookHealthWatchdog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.stale_since_ms = None;
    }

    /// 커서 이동과 마지막 훅 이벤트 시각을 비교해 훅 재설치가 필요하면 `true`를 반환한다.
    pub fn observe(&mut self, cursor: PhysPoint, now_ms: u64, last_hook_ms: u64) -> bool {
        let moved = self.last_cursor.is_some_and(|prev| prev != cursor);
        self.last_cursor = Some(cursor);
        if !moved {
            return false;
        }
        if last_hook_ms >= self.stale_since_ms.unwrap_or(u64::MAX)
            || now_ms.saturating_sub(last_hook_ms) < HOOK_STALE_MS
        {
            self.stale_since_ms = None;
            return false;
        }
        let Some(since) = self.stale_since_ms else {
            // 첫 이동 1틱에서는 기준 시각만 찍고 오탐을 방지한다.
            self.stale_since_ms = Some(now_ms);
            return false;
        };
        if now_ms.saturating_sub(since) < HOOK_STALE_MS {
            return false;
        }
        if let Some(last_reinstall) = self.last_reinstall_ms {
            if now_ms.saturating_sub(last_reinstall) < HOOK_REINSTALL_COOLDOWN_MS {
                return false;
            }
        }
        self.last_reinstall_ms = Some(now_ms);
        self.stale_since_ms = None;
        true
    }
}

// ───────────── 어댑터 ─────────────

/// 모든 표시 호출과 종료 후의 가시성 확인이 같은 창을 가리키게 한다.
#[cfg(windows)]
#[derive(Default)]
pub(crate) struct ZoomWindow(Mutex<isize>);

#[cfg(windows)]
impl ZoomWindow {
    pub(crate) fn show(&self, hwnd: isize, stopping: &AtomicBool, show: impl FnOnce()) -> bool {
        let mut window = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if stopping.load(Ordering::Acquire) { return false; }
        *window = hwnd;
        show();
        if stopping.load(Ordering::Acquire) {
            unsafe { ShowWindow(hwnd as HWND, SW_HIDE) };
        }
        true
    }

    pub(crate) fn hidden(&self) -> bool {
        let window = match self.0.try_lock() {
            Ok(window) => window,
            Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner(),
            Err(std::sync::TryLockError::WouldBlock) => return false,
        };
        unsafe { IsWindowVisible(*window as HWND) == 0 }
    }

    pub(crate) fn request_hide(&self) {
        if let Ok(window) = self.0.try_lock() {
            if *window != 0 {
                unsafe { windows_sys::Win32::UI::WindowsAndMessaging::ShowWindowAsync(*window as HWND, SW_HIDE) };
            }
        }
    }

    #[cfg(test)]
    pub(crate) fn with_handle(hwnd: isize) -> Arc<Self> {
        Arc::new(Self(Mutex::new(hwnd)))
    }
}

#[cfg(windows)]
mod win_impl {
    use super::*;

#[derive(Clone, Copy)]
struct Latest {
    view: ViewportF,
    heartbeat: Instant,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ShowMeta {
    pub(crate) filter_applied: bool,
}

enum Cmd {
    Show {
        seq: u64,
        monitor: PhysRect,
        exclude: Vec<isize>,
        reply: mpsc::Sender<Result<ShowMeta, String>>,
    },
    Hide {
        seq: u64,
        settle: bool,
        reply: Option<mpsc::Sender<bool>>,
    },
    Freeze {
        seq: u64,
        exclude: bool,
        reply: mpsc::Sender<Result<bool, String>>,
    },
    SetExcludeAffinity {
        seq: u64,
        exclude: bool,
        reply: Option<mpsc::Sender<()>>,
    },
}

struct Shared {
    window: ZoomWindow,
    latest: Mutex<Latest>,
    cmds: Mutex<VecDeque<Cmd>>,
    link: CmdLinkState,
    // 창을 실제로 숨긴 명령 번호. 합성 대기가 늦어도 앞선 Show의 완료와 숨김을 함께 증명한다.
    hide_done_seq: AtomicU64,
    last_period_ns: AtomicU64,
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
    fn new() -> Self {
        Self {
            window: ZoomWindow::default(),
            latest: Mutex::new(Latest {
                view: ViewportF { ox: 0.0, oy: 0.0, scale: 1.0 },
                heartbeat: Instant::now(),
            }),
            cmds: Mutex::new(VecDeque::new()),
            link: CmdLinkState::new(),
            hide_done_seq: AtomicU64::new(0),
            last_period_ns: AtomicU64::new(DEFAULT_REFRESH_PERIOD.as_nanos() as u64),
            lost: AtomicBool::new(false),
            dead: AtomicBool::new(false),
            cancel: AtomicBool::new(false),
            thread_id: AtomicU32::new(0),
            hwnd: AtomicIsize::new(0),
        }
    }

    fn latest(&self) -> Latest {
        *self.latest.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn last_period(&self) -> Duration {
        Duration::from_nanos(self.last_period_ns.load(Ordering::Acquire).max(1))
    }

    fn set_latest(&self, view: ViewportF) {
        *self.latest.lock().unwrap_or_else(|e| e.into_inner()) = Latest {
            view,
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
    pending_hide: Option<(u64, mpsc::Receiver<bool>, Instant)>,
    spawned_at: Instant,
    join: Option<JoinHandle<()>>,
}

impl Drop for Host {
    fn drop(&mut self) {
        if self.shared.dead.load(Ordering::Acquire) {
            if let Some(worker) = self.join.take() {
                let _ = worker.join();
            }
            return;
        }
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
    dead: Arc<AtomicBool>,
    reaper: mpsc::Sender<JoinHandle<()>>,
    pending_ups: Arc<AtomicU8>,
    mode: Arc<AtomicU8>,
    host_epoch: Arc<AtomicU64>,
    transition_at: Arc<AtomicU64>,
    arm_right_up: Arc<AtomicBool>,
    right_debounce_until: Arc<AtomicU64>,
    buttons_at_pause: Arc<AtomicU8>,
    last_hook_ms: Arc<AtomicU64>,
    watchdog: HookHealthWatchdog,
    join: Option<JoinHandle<()>>,
}

impl MouseHook {
    #[cfg(test)]
    pub(crate) fn with_worker(join: JoinHandle<()>) -> Self {
        Self {
            thread_id: 0,
            aborted: Arc::default(),
            dead: Arc::default(),
            reaper: hook_reaper().unwrap(),
            pending_ups: Arc::default(),
            mode: Arc::default(),
            host_epoch: Arc::default(),
            transition_at: Arc::default(),
            arm_right_up: Arc::default(),
            right_debounce_until: Arc::default(),
            buttons_at_pause: Arc::default(),
            last_hook_ms: Arc::default(),
            watchdog: HookHealthWatchdog::new(),
            join: Some(join),
        }
    }

    #[cfg(test)]
    pub(crate) fn retired_flag(&self) -> Arc<AtomicBool> {
        self.dead.clone()
    }

    pub(crate) fn pending_buttons(&self) -> u8 {
        self.pending_ups.load(Ordering::Acquire)
    }

    pub(crate) fn alive(&self) -> bool {
        hook_alive(self.aborted.load(Ordering::Acquire), self.dead.load(Ordering::Acquire))
    }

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
        // 훅이 먹은 Down은 비동기 키 상태를 갱신하지 않아 GetAsyncKeyState로는 "누름"을 알 수 없다.
        // 진입 클릭의 짝 Up 흡수(S05)를 유지하고, 남은 흡수는 Paused의 새 Down이 정리한다(A-02).
        let mask = 0b11u8;
        self.buttons_at_pause.store(mask, Ordering::Release);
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

    /// `LowLevelHooksTimeout` 무음 해제를 감지하면 훅 스레드에 재설치를 요청한다.
    pub(crate) fn check_health(&mut self, cursor: PhysPoint) -> bool {
        if self.thread_id == 0 || !self.alive() {
            return false;
        }
        let now_ms = monotonic_ms();
        let last_ms = self.last_hook_ms.load(Ordering::Acquire);
        if self.watchdog.observe(cursor, now_ms, last_ms) {
            // SAFETY: 살아 있는 훅 스레드 메시지 대기열에 재설치 메시지를 보낸다.
            unsafe { PostThreadMessageW(self.thread_id, WM_REINSTALL_HOOK, 0, 0) };
        }
        true
    }

    fn shutdown(&mut self) {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::{Foundation::WAIT_OBJECT_0, System::Threading::WaitForSingleObject};

        let Some(worker) = self.join.take() else { return };
        let dead = self.dead.load(Ordering::Acquire);
        let posted = !dead && self.thread_id != 0
            && unsafe { PostThreadMessageW(self.thread_id, WM_DRAIN_HOOK, 0, 0) } != 0;
        // 정상 종료는 실제 언훅·스레드 반환까지 기다린다. 응답 없는 작업자는 입력을 통과시킨다.
        let budget = if posted {
            DRAIN_WAIT_MS as u32 + 2 * DRAIN_TICK_MS
        } else if self.thread_id != 0 {
            // 큐가 닫힌 뒤에도 스레드가 훅 소유권을 반납하는 중일 수 있다.
            50
        } else {
            0
        };
        if unsafe { WaitForSingleObject(worker.as_raw_handle(), budget) } == WAIT_OBJECT_0 {
            let _ = worker.join();
            return;
        }
        self.aborted.store(true, Ordering::Release);
        // 비우기 마감은 작업자의 다음 메시지에서야 판정되므로 첫 상한을 조금 넘길 수 있다.
        // 큐가 살아 있으면 WM_QUIT로 깨워 언훅·종료 표시까지 한 번 더 상한 있게 기다린다.
        let quit = posted && !self.dead.load(Ordering::Acquire)
            && unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, 0, 0) } != 0;
        if quit && unsafe { WaitForSingleObject(worker.as_raw_handle(), QUIT_GRACE_MS) } == WAIT_OBJECT_0 {
            let _ = worker.join();
        } else {
            let _ = self.reaper.send(worker);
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
    showing: bool,
    paused: bool,
    paused_visible: bool,
    filter_applied: bool,
    last_monitor: Option<PhysRect>,
    settle: HideSettleState,
    hook_recreate_tried: bool,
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
            showing: false,
            paused: false,
            paused_visible: false,
            filter_applied: false,
            last_monitor: None,
            settle: HideSettleState::new(),
            hook_recreate_tried: false,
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
            showing: false,
            paused: false,
            paused_visible: false,
            filter_applied: false,
            last_monitor: None,
            settle: HideSettleState::new(),
            hook_recreate_tried: false,
        }
    }

    #[cfg(test)]
    pub(crate) fn simulate_showing(&mut self) -> impl FnOnce() {
        let shared = Arc::new(Shared::new());
        // HWND가 NULL인 PostMessageW는 시험 스레드 자신의 큐로 보낸다.
        let mut msg: MSG = unsafe { std::mem::zeroed() };
        unsafe { PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE) };
        self.host = Some(Host {
            shared: shared.clone(),
            hwnd: Some(0),
            pending_hide: None,
            init: None,
            spawned_at: Instant::now(),
            join: None,
        });
        self.showing = true;
        self.settle.on_shown();
        move || {
            assert!(matches!(
                shared.take_cmd(),
                Some(Cmd::Hide {
                    settle: false,
                    reply: None,
                    ..
                })
            ));
            assert!(shared.take_cmd().is_none());
            let mut msg: MSG = unsafe { std::mem::zeroed() };
            assert_ne!(
                unsafe { PeekMessageW(&mut msg, std::ptr::null_mut(), WM_WAKE, WM_WAKE, PM_REMOVE) },
                0
            );
        }
    }

    /// 돋보기 스레드와 숨긴 창을 지금 만든다(기다리지 않음). 첫 Alt+2가 0.9 s 늦지 않게 앱 시작 때 부른다.
    pub fn prewarm(&mut self) {
        if self.host.as_ref().is_some_and(|h| !h.shared.dead.load(Ordering::SeqCst)) {
            return;
        }
        let shared = Arc::new(Shared::new());
        let (init_tx, init_rx) = mpsc::channel();
        let s = shared.clone();
        let spawned_at = Instant::now();
        let spawned = std::thread::Builder::new().name("ink-magnifier".into()).spawn(move || {
            let _dead_guard = WorkerExit(&s.dead);
            run_host(&s, init_tx);
        });
        match spawned {
            Ok(join) => {
                self.host = Some(Host {
                    shared,
                    init: Some(init_rx),
                    hwnd: None,
                    pending_hide: None,
                    spawned_at,
                    join: Some(join),
                })
            }
            Err(e) => log::warn!("magnifier thread: {e}"),
        }
    }

    /// 다음 `start`부터 원본에서 뺄 우리 창(HUD·섬·팝오버 HWND).
    pub fn set_exclude(&mut self, hwnds: Vec<isize>) {
        self.exclude = hwnds;
    }

    /// 돋보기 스레드가 창을 다 만들었는지 비차단으로 확인한다(예열 중이면 기다리지 않고 즉시 반환).
    fn ready_host(&mut self) -> Result<(Arc<Shared>, isize), String> {
        if self.host.as_ref().is_some_and(|h| h.shared.cancel.load(Ordering::Acquire)) {
            Self::retire_disconnected(&mut self.host)?;
        }
        self.prewarm();
        let host = self.host.as_mut().ok_or("magnifier thread not started")?;
        if host.hwnd.is_none() {
            let rx = host.init.take().ok_or("magnifier init lost")?;
            match rx.try_recv() {
                Ok(Ok(h)) => host.hwnd = Some(h),
                Ok(Err(e)) => {
                    self.host = None;
                    return Err(e);
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.host = None;
                    return Err("magnifier init lost".into());
                }
                Err(mpsc::TryRecvError::Empty) => {
                    if host.spawned_at.elapsed() >= INIT_TIMEOUT {
                        host.shared.cancel.store(true, Ordering::SeqCst);
                        self.host = None;
                        return Err("magnifier init timed out".into());
                    }
                    host.init = Some(rx);
                    return Err("magnifier prewarming".into());
                }
            }
        }
        let host = self.host.as_ref().ok_or("magnifier thread not started")?;
        Ok((host.shared.clone(), host.hwnd.unwrap_or_default()))
    }

    pub(crate) fn filter_applied(&self) -> bool {
        self.filter_applied
    }

    #[cfg(test)]
    pub(crate) fn is_prewarmed(&self) -> bool {
        self.host.as_ref().is_some_and(|h| !h.shared.dead.load(Ordering::SeqCst))
    }

    /// 확대 프레임을 화면에 고정한 채 순간 `WDA_EXCLUDEFROMCAPTURE`를 적용해 클린 캡처에 대비한다.
    pub(crate) fn freeze(&mut self, exclude: bool) -> Result<bool, String> {
        let Some((shared, hwnd)) = self.host.as_ref().and_then(|h| h.hwnd.map(|w| (h.shared.clone(), w))) else {
            return Err("magnifier host missing".into());
        };
        if !self.showing {
            return Err("magnifier not showing".into());
        }
        let frame_budget = frame_cmd_budget(shared.last_period());
        let budget = freeze_cmd_budget(frame_budget);
        let started = std::time::Instant::now();
        let result = shared
            .link
            .call_visual(budget, |seq, tx| Self::send(&shared, hwnd, Cmd::Freeze { seq, exclude, reply: tx }), || Self::queue_hide(&shared, hwnd));
        let took = started.elapsed();
        if took > frame_budget {
            log::warn!(
                "magnifier freeze took {:.0} ms (frame budget {:.0} ms, limit {:.0} ms)",
                took.as_secs_f64() * 1000.0,
                frame_budget.as_secs_f64() * 1000.0,
                budget.as_secs_f64() * 1000.0
            );
        }
        match result {
            Ok(Ok(kept_visible)) => {
                self.showing = false;
                self.paused = true;
                self.paused_visible = kept_visible;
                if kept_visible {
                    self.settle.mark_paused_visible();
                } else {
                    self.settle.on_freeze_fallback_settled();
                }
                Ok(kept_visible)
            }
            Ok(Err(e)) => Err(e),
            Err(CmdLinkError::Disconnected) => Err("magnifier thread gone".into()),
            Err(CmdLinkError::Stalled | CmdLinkError::Timeout) => Err("magnifier freeze timed out".into()),
        }
    }

    pub(crate) fn set_exclude_affinity(&mut self, exclude: bool) {
        let Some((shared, hwnd)) = self.host.as_ref().and_then(|h| h.hwnd.map(|w| (h.shared.clone(), w))) else { return };
        if !exclude {
            let _ = shared
                .link
                .send_async(|seq| Self::send(&shared, hwnd, Cmd::SetExcludeAffinity { seq, exclude: false, reply: None }));
            return;
        }
        let budget = frame_cmd_budget(shared.last_period());
        let _ = shared.link.call_sync(budget, |seq, tx| {
            Self::send(&shared, hwnd, Cmd::SetExcludeAffinity { seq, exclude: true, reply: Some(tx) })
        });
    }

    pub(crate) fn hide_paused_backdrop(&mut self) {
        if !std::mem::take(&mut self.paused_visible) {
            return;
        }
        self.settle.on_hide_paused_async();
        if let Some((shared, hwnd)) = self.host.as_ref().and_then(|h| h.hwnd.map(|w| (h.shared.clone(), w))) {
            Self::queue_hide(&shared, hwnd);
        }
    }

    fn retire_disconnected(slot: &mut Option<Host>) -> Result<(), String> {
        if let Some(host) = slot {
            host.shared.cancel.store(true, Ordering::Release);
            if let Some(hwnd) = host.hwnd {
                // 실행 중인 표시가 끝나고 창이 숨겨졌으면 드라이버 정리를 기다리지 않는다.
                if !host.shared.dead.load(Ordering::Acquire) {
                    unsafe { PostMessageW(hwnd as HWND, WM_EXIT, 0, 0) };
                    if !host.shared.window.hidden() {
                        host.shared.window.request_hide();
                        return Err(format!("{}: magnifier host stopping", ink_app::ZOOM_HIDE_PENDING));
                    }
                    if let Some(worker) = host.join.take() {
                        let _ = std::thread::Builder::new().name("ink-mag-reap".into()).spawn(move || {
                            let _ = worker.join();
                        });
                    }
                }
                std::thread::sleep(host.shared.last_period() * 2);
            }
        }
        *slot = None;
        Ok(())
    }

    fn show_frame(&mut self, shared: &Shared, hwnd: isize, monitor: PhysRect, frame: MagnifierFrame) -> Result<(), String> {
        self.session.store(frame.session, Ordering::SeqCst);
        shared.set_latest(frame.viewport);
        shared.lost.store(false, Ordering::SeqCst);
        let exclude = self.exclude.clone();
        self.filter_applied = false;
        let result = shared.link.call_visual(
            SHOW_TIMEOUT,
            |seq, reply| Self::send(shared, hwnd, Cmd::Show { seq, monitor, exclude, reply }),
            || {
                // 이전 Hide의 성공 응답은 그 뒤 시도한 Show의 취소를 증명하지 않는다.
                // 최초 마감은 보존하고, Show 뒤에 들어간 Hide의 응답으로 바꾼다.
                if let Some(pending) = self.host.as_mut().and_then(|h| h.pending_hide.as_mut()) {
                    let seq = shared.link.next_seq();
                    let (tx, rx) = mpsc::channel();
                    Self::send(shared, hwnd, Cmd::Hide { seq, settle: true, reply: Some(tx) });
                    *pending = (seq, rx, pending.2);
                } else {
                    Self::queue_hide(shared, hwnd);
                }
            },
        );
        match result {
            Ok(Ok(meta)) => {
                if let Some(host) = &mut self.host {
                    host.pending_hide = None;
                }
                self.filter_applied = meta.filter_applied;
                self.showing = true;
                self.paused = false;
                self.paused_visible = false;
                self.last_monitor = Some(monitor);
                self.settle.on_shown();
                self.hook_recreate_tried = false;
                Ok(())
            }
            Ok(Err(error)) => Err(error),
            Err(CmdLinkError::Disconnected) => {
                let _ = Self::retire_disconnected(&mut self.host);
                self.settle.needs_settle = true;
                Err("magnifier thread gone".into())
            }
            Err(CmdLinkError::Stalled | CmdLinkError::Timeout) => {
                self.settle.needs_settle = true;
                Err("magnifier show timed out".into())
            }
        }
    }

    fn queue_hide(shared: &Shared, hwnd: isize) {
        shared.link.send_async(|seq| Self::send(shared, hwnd, Cmd::Hide { seq, settle: false, reply: None }));
    }

    fn send(shared: &Shared, hwnd: isize, cmd: Cmd) -> bool {
        let mut queue = shared.cmds.lock().unwrap_or_else(|e| e.into_inner());
        queue.push_back(cmd);
        if unsafe { PostMessageW(hwnd as HWND, WM_WAKE, 0, 0) } == 0 {
            queue.pop_back();
            return false;
        }
        true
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
        self.show_frame(&shared, hwnd, monitor, frame)?;
        if let Some(cb) = &self.on_hook {
            self.hook = spawn_mouse_hook(monitor, self.session.clone(), cb.clone(), 0);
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
        let m = self.last_monitor.unwrap_or(source);
        host.shared.set_latest(ViewportF {
            ox: (source.x - m.x) as f64,
            oy: (source.y - m.y) as f64,
            scale,
        });
        Ok(())
    }

    fn update_frame(&mut self, frame: MagnifierFrame) -> Result<(), String> {
        let Some(host) = self.host.as_ref().filter(|_| self.showing) else { return Err("magnifier not showing".into()) };
        if host.shared.lost.load(Ordering::SeqCst) || host.shared.dead.load(Ordering::SeqCst) {
            self.stop();
            return Err("magnifier stopped".into());
        }
        self.session.store(frame.session, Ordering::SeqCst);
        let tick_cursor = ink_app::live_zoom::current_tick_cursor();
        host.shared.set_latest(frame.viewport);
        if let (Some(mon), Some(cb)) = (self.last_monitor, &self.on_hook) {
            recover_mouse_hook(&mut self.hook, &mut self.hook_recreate_tried, mon, &self.session, cb);
        }
        if let Some(h) = self.hook.as_mut() {
            if let Some(pt) = tick_cursor {
                h.check_health(pt);
            } else {
                let mut pt = POINT { x: 0, y: 0 };
                // SAFETY: 틱 문맥 밖 호출 시에만 커서 위치를 읽는다.
                if unsafe { GetCursorPos(&mut pt) } != 0 {
                    h.check_health(PhysPoint { x: pt.x, y: pt.y });
                }
            }
        }
        Ok(())
    }

    fn pause(&mut self) -> Result<ink_app::PauseOutcome, String> {
        if let Some(h) = &self.hook {
            h.set_transitioning();
        }
        if self.showing || self.paused_visible {
            if let Some((shared, hwnd)) = self.host.as_ref().and_then(|h| h.hwnd.map(|w| (h.shared.clone(), w))) {
                let budget = frame_cmd_budget(shared.last_period());
                match shared.link.call_sync(budget, |seq, tx| {
                    Self::send(&shared, hwnd, Cmd::Hide { seq, settle: true, reply: Some(tx) })
                }) {
                    Ok(true) => self.settle.on_pause_settled(),
                    Ok(false) => return Err("magnifier window still visible".into()),
                    Err(CmdLinkError::Disconnected) => {
                        return Err("magnifier thread gone".into());
                    }
                    Err(CmdLinkError::Stalled | CmdLinkError::Timeout) => {
                        return Err("magnifier pause hide timed out".into());
                    }
                }
            } else {
                return Err("magnifier host missing".into());
            }
            self.showing = false;
            self.paused_visible = false;
        }
        self.paused = true;
        Ok(ink_app::PauseOutcome::HiddenWarm)
    }

    fn hide_paused(&mut self) {
        self.hide_paused_backdrop();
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
        host.shared.set_latest(frame.viewport);
        if let Some(h) = &self.hook {
            h.arm_return_from_draw();
        }
        Ok(())
    }

    fn finish_resume(&mut self, frame: MagnifierFrame) -> Result<(), String> {
        let Some(monitor) = self.last_monitor else {
            return Err("magnifier monitor missing".into());
        };
        let Some(host) = self.host.as_mut() else { return Err("magnifier host missing".into()) };
        let hwnd = host.hwnd.ok_or("magnifier host missing")?;
        let shared = host.shared.clone();
        self.show_frame(&shared, hwnd, monitor, frame)
    }

    fn supports_click_draw(&self) -> bool {
        self.hook.as_ref().is_some_and(MouseHook::alive) || self.on_hook.is_none()
    }

    fn stop(&mut self) {
        self.stop_hook();
        self.paused = false;
        self.filter_applied = false;
        self.last_monitor = None;
        let was_showing = std::mem::take(&mut self.showing);
        let was_paused_visible = std::mem::take(&mut self.paused_visible);
        if !was_showing && !was_paused_visible {
            return;
        }
        self.settle.on_stop_async(StopKind::Win);
        if let Some((shared, hwnd)) = self.host.as_ref().and_then(|h| h.hwnd.map(|w| (h.shared.clone(), w))) {
            Self::queue_hide(&shared, hwnd);
        }
    }

    fn wait_hidden(&mut self) -> Result<(), String> {
        self.settle.confirm(|| {
            let Some(host) = self.host.as_mut() else {
                return Ok(());
            };
            if host.shared.dead.load(Ordering::Acquire) || host.shared.cancel.load(Ordering::Acquire) {
                return Self::retire_disconnected(&mut self.host);
            }
            // 예열 중인 창은 첫 Show 전까지 보이지 않는다.
            let Some(hwnd) = host.hwnd else { return Ok(()) };
            // 같은 숨김은 한 번만 기다린다. 후속 요청은 늦은 응답만 확인한다.
            let (seq, reply, started, budget) = if let Some((seq, reply, started)) = host.pending_hide.take() {
                (seq, reply, started, Duration::ZERO)
            } else {
                let (tx, rx) = mpsc::channel();
                let shared = &host.shared;
                let seq = shared.link.next_seq();
                if !Self::send(
                    shared,
                    hwnd,
                    Cmd::Hide {
                        seq,
                        settle: true,
                        reply: Some(tx),
                    },
                ) {
                    return Self::retire_disconnected(&mut self.host);
                }
                (seq, rx, Instant::now(), frame_cmd_budget(shared.last_period()))
            };
            match reply.recv_timeout(budget) {
                Ok(true) => Ok(()),
                Ok(false) | Err(mpsc::RecvTimeoutError::Disconnected) => {
                    Self::retire_disconnected(&mut self.host)
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    if settled_after_hide_timeout(
                        host.shared.hide_done_seq.load(Ordering::Acquire),
                        seq,
                        || unsafe { IsWindowVisible(hwnd as HWND) == 0 },
                        || std::thread::sleep(host.shared.last_period() * 2),
                    ) {
                        return Ok(());
                    }
                    if started.elapsed() >= CMD_TIMEOUT {
                        return Self::retire_disconnected(&mut self.host);
                    }
                    host.pending_hide = Some((seq, reply, started));
                    Err("magnifier hide unconfirmed".into())
                }
            }
        })
    }
}

// ───────────── 마우스 훅 스레드(휠 + 좌/우클릭) ─────────────

struct HookCtx {
    machine: MouseHookMachine,
    session: Arc<AtomicU64>,
    draining: bool,
    aborted: Arc<AtomicBool>,
    last_hook_ms: Arc<AtomicU64>,
    pending_ups: Arc<AtomicU8>,
    mode: Arc<AtomicU8>,
    host_epoch: Arc<AtomicU64>,
    last_epoch: u64,
    transition_at: Arc<AtomicU64>,
    arm_right_up: Arc<AtomicBool>,
    right_debounce_until: Arc<AtomicU64>,
    buttons_at_pause: Arc<AtomicU8>,
    cb: HookFn,
}

fn hook_reaper() -> Option<mpsc::Sender<JoinHandle<()>>> {
    static REAPER: OnceLock<mpsc::Sender<JoinHandle<()>>> = OnceLock::new();
    if let Some(tx) = REAPER.get() { return Some(tx.clone()); }
    let (tx, rx) = mpsc::channel::<JoinHandle<()>>();
    std::thread::Builder::new().name("ink-hook-reap".into()).spawn(move || {
        for worker in rx { let _ = worker.join(); }
    }).ok()?;
    Some(REAPER.get_or_init(|| tx).clone())
}

thread_local! {
    static HOOK: RefCell<Option<HookCtx>> = const { RefCell::new(None) };
}

/// 확대 모니터 안 세로 휠(Shift 없이)·좌우 클릭을 상태 기계 규약대로 처리한다.
unsafe extern "system" fn mouse_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    ffi_guard!("mouse_hook", unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }, {
        if code == HC_ACTION as i32 && lparam != 0 {
            let now_ms = monotonic_ms();
            // 이동만 있어도 이 훅의 감시 시각을 갱신한다.
            let active = HOOK.with(|h| {
                let Ok(h) = h.try_borrow() else { return false };
                let Some(ctx) = h.as_ref() else { return false };
                if ctx.aborted.load(Ordering::Acquire) { return false; }
                ctx.last_hook_ms.store(now_ms, Ordering::Release);
                true
            });
            if !active { return unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }; }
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
                            HookMode::Paused => {
                                let mask = ctx.buttons_at_pause.load(Ordering::Acquire);
                                ctx.machine.mark_draw_visible_with_buttons(mask & 1 != 0, mask & 2 != 0);
                            }
                        }
                    }
                    let session = ctx.session.load(Ordering::SeqCst);
                    let draining = ctx.draining;
                    let (eat, maybe_ev) = ctx.machine.step_at(input, session, draining, now_ms);
                    let pending = ctx.machine.pending_ups_mask();
                    ctx.pending_ups.store(pending, Ordering::SeqCst);
                    if draining && eat && pending == 0 {
                        unsafe { PostThreadMessageW(GetCurrentThreadId(), WM_NULL, 0, 0) };
                    }
                    let emit = maybe_ev.map(|ev| (ev, ctx.cb.clone()));
                    (eat, emit)
                });
                // RefCell 가드를 푼 뒤 콜백을 호출해 재진입 패닉을 막는다(휠도 단일 병합 이벤트 1회).
                if let Some((ev, cb)) = emit {
                    cb(ev);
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

struct WorkerExit<'a>(&'a AtomicBool);

impl Drop for WorkerExit<'_> {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

static HOOK_OWNER: Mutex<()> = Mutex::new(());

/// 앞선 훅이 정리 중이면 프레임을 그대로 진행하고 소유권을 얻을 수 있는 틱에 한 번 복구한다.
pub(crate) fn recover_mouse_hook(
    hook: &mut Option<MouseHook>, tried: &mut bool, monitor: PhysRect, session: &Arc<AtomicU64>, cb: &HookFn,
) {
    if hook.as_ref().is_some_and(MouseHook::alive) { return; }
    if *tried {
        drop(hook.take());
        return;
    }
    if matches!(HOOK_OWNER.try_lock(), Err(std::sync::TryLockError::WouldBlock)) { return; }
    let pending = hook.as_ref().map_or(0, MouseHook::pending_buttons);
    drop(hook.take());
    *tried = true;
    *hook = spawn_mouse_hook(monitor, session.clone(), cb.clone(), pending);
}

/// 마우스 훅만 도는 스레드(메시지를 곧바로 돌려 마우스가 늦지 않게). 훅을 못 걸면 `None`.
pub(crate) fn spawn_mouse_hook(monitor: PhysRect, session: Arc<AtomicU64>, cb: HookFn, pending_buttons: u8) -> Option<MouseHook> {
    let (tx, rx) = mpsc::channel::<Option<u32>>();
    let aborted = Arc::new(AtomicBool::new(false));
    let aborted_bg = aborted.clone();
    let dead = Arc::new(AtomicBool::new(false));
    let dead_bg = dead.clone();
    let reaper = hook_reaper()?;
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
    let buttons_at_pause = Arc::new(AtomicU8::new(0));
    let buttons_bg = buttons_at_pause.clone();
    let tid_cell = Arc::new(AtomicU32::new(0));
    let tid_bg = tid_cell.clone();
    let last_hook_ms = Arc::new(AtomicU64::new(monotonic_ms()));
    let last_hook_bg = last_hook_ms.clone();
    let join = std::thread::Builder::new()
        .name("ink-zoom-wheel".into())
        .spawn(move || {
            let _dead_guard = WorkerExit(&dead_bg);
            // 이전 훅이 종료 상한을 넘겨도 두 저수준 훅을 동시에 설치하지 않는다.
            let deadline = Instant::now() + Duration::from_millis(75);
            let _owner = loop {
                match HOOK_OWNER.try_lock() {
                    Ok(owner) => break owner,
                    Err(std::sync::TryLockError::Poisoned(e)) => break e.into_inner(),
                    Err(std::sync::TryLockError::WouldBlock) if Instant::now() < deadline => {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => return,
                }
            };
            // SAFETY: 이 스레드의 훅·메시지 대기열만 다룬다. 끝나기 전에 훅을 푼다.
            unsafe {
                let mut msg: MSG = std::mem::zeroed();
                PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
                let tid = GetCurrentThreadId();
                tid_bg.store(tid, Ordering::SeqCst);
                if aborted_bg.load(Ordering::SeqCst) {
                    return;
                }
                pending_bg.store(pending_buttons, Ordering::Release);
                HOOK.with(|h| {
                    *h.borrow_mut() = Some(HookCtx {
                        machine: MouseHookMachine {
                            reinstalled_buttons: pending_buttons,
                            swallow_left_up: pending_buttons & 1 != 0,
                            swallow_right_up: pending_buttons & 2 != 0,
                            ..MouseHookMachine::new(monitor)
                        },
                        session,
                        draining: false,
                        aborted: aborted_bg.clone(),
                        last_hook_ms: last_hook_bg.clone(),
                        pending_ups: pending_bg.clone(),
                        mode: mode_bg,
                        host_epoch: epoch_bg,
                        last_epoch: 0,
                        transition_at: transition_bg,
                        arm_right_up: arm_bg,
                        right_debounce_until: debounce_bg,
                        buttons_at_pause: buttons_bg,
                        cb,
                    });
                });
                let inst = GetModuleHandleW(std::ptr::null());
                let mut hook = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), inst, 0);
                if hook.is_null() {
                    log::warn!("SetWindowsHookExW(WH_MOUSE_LL) failed ({})", GetLastError());
                    HOOK.with(|h| *h.borrow_mut() = None);
                    let _ = tx.send(None);
                    return;
                }
                last_hook_bg.store(monotonic_ms(), Ordering::Release);
                if aborted_bg.load(Ordering::SeqCst) || tx.send(Some(tid)).is_err() {
                    UnhookWindowsHookEx(hook);
                    HOOK.with(|h| *h.borrow_mut() = None);
                    return;
                }
                let mut reinstall_count: u32 = 0;
                let mut drain_until = None;
                let mut timer_id = SetTimer(std::ptr::null_mut(), 0, 50, None);
                while !aborted_bg.load(Ordering::SeqCst) && GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                    if msg.message == WM_DRAIN_HOOK {
                        HOOK.with(|h| { if let Some(ctx) = h.borrow_mut().as_mut() { ctx.draining = true; } });
                        if pending_bg.load(Ordering::Acquire) == 0 { break; }
                        let drain_timer = SetTimer(std::ptr::null_mut(), timer_id, DRAIN_TICK_MS, None);
                        // 재설정에 실패해도 마지막 Up은 큐를 깨우고, 호출자가 종료 상한을 지킨다.
                        if drain_timer != 0 { timer_id = drain_timer; }
                        drain_until = Some(Instant::now() + Duration::from_millis(DRAIN_WAIT_MS));
                    }
                    if let Some(until) = drain_until {
                        if pending_bg.load(Ordering::Acquire) == 0 || Instant::now() >= until {
                            break;
                        }
                        continue;
                    }
                    if msg.message == WM_REINSTALL_HOOK {
                        UnhookWindowsHookEx(hook);
                        HOOK.with(|h| {
                            if let Ok(mut g) = h.try_borrow_mut() {
                                if let Some(ctx) = g.as_mut() {
                                    ctx.machine.reset_transient();
                                    ctx.pending_ups.store(ctx.machine.pending_ups_mask(), Ordering::SeqCst);
                                }
                            }
                        });
                        let ok = try_reinstall_hook(&dead_bg, || {
                            hook = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), inst, 0);
                            !hook.is_null()
                        });
                        reinstall_count = reinstall_count.wrapping_add(1);
                        let now_ms = monotonic_ms();
                        last_hook_bg.store(now_ms, Ordering::Release);
                        if !ok {
                            log::warn!("WH_MOUSE_LL silent unhook detected — reinstall failed ({}, count={})", GetLastError(), reinstall_count);
                            break;
                        }
                        log::warn!("WH_MOUSE_LL silent unhook detected — reinstalled (count={})", reinstall_count);
                        continue;
                    }
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                if timer_id != 0 {
                    KillTimer(std::ptr::null_mut(), timer_id);
                }
                if !hook.is_null() {
                    UnhookWindowsHookEx(hook);
                }
                HOOK.with(|h| *h.borrow_mut() = None);
            }
        })
        .ok()?;
    match rx.recv_timeout(CMD_TIMEOUT) {
        Ok(Some(thread_id)) => Some(MouseHook {
            thread_id,
            aborted,
            dead,
            reaper,
            pending_ups,
            mode,
            host_epoch,
            transition_at,
            arm_right_up,
            right_debounce_until,
            buttons_at_pause,
            last_hook_ms,
            watchdog: HookHealthWatchdog::new(),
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
            let _ = reaper.send(join);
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

struct MagRuntimeGuard;

impl Drop for MagRuntimeGuard {
    fn drop(&mut self) {
        // SAFETY: `MagInitialize()`와 1:1 짝 해제.
        unsafe { MagUninitialize() };
    }
}

struct WaitablePacerTimer(HANDLE);

impl WaitablePacerTimer {
    fn new() -> Self {
        #[link(name = "kernel32")]
        extern "system" {
            fn CreateWaitableTimerExW(
                lp_timer_attributes: *const std::ffi::c_void,
                lp_timer_name: *const u16,
                dw_flags: u32,
                dw_desired_access: u32,
            ) -> HANDLE;
        }
        const TIMER_ALL_ACCESS: u32 = 0x001F_0003;
        // SAFETY: 자동/수동 타이머 핸들 생성(고해상도 타이머 미지원 OS는 일반 타이머로 폴백).
        let mut h = unsafe { CreateWaitableTimerExW(std::ptr::null(), std::ptr::null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS) };
        if h.is_null() {
            h = unsafe { CreateWaitableTimerExW(std::ptr::null(), std::ptr::null(), 0, TIMER_ALL_ACCESS) };
        }
        Self(h)
    }

    fn wait(&self, dur: Duration) -> Option<MSG> {
        if dur.is_zero() {
            return None;
        }
        let deadline = Instant::now() + dur;
        let due = -((dur.as_nanos() / 100).clamp(1, i64::MAX as u128) as i64);
        let armed = !self.0.is_null() && unsafe { SetWaitableTimer(self.0, &due, 0, None, std::ptr::null(), 0) } != 0;
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            let mut msg: MSG = unsafe { std::mem::zeroed() };
            let queued = !remaining.is_zero() && unsafe { PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) } != 0;
            let control = queued && matches!(msg.message, WM_WAKE | WM_EXIT | WM_QUIT);
            match frame_wait_action(remaining, control, queued) {
                FrameWaitAction::Control => return Some(msg),
                FrameWaitAction::Frame => return None,
                FrameWaitAction::Dispatch => unsafe {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                },
                FrameWaitAction::Wait => {
                    let ms = remaining.as_nanos().div_ceil(1_000_000).min(u32::MAX as u128 - 1) as u32;
                    let result = unsafe { MsgWaitForMultipleObjectsEx(u32::from(armed), &self.0, ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
                    if result == WAIT_FAILED {
                        std::thread::sleep(deadline.saturating_duration_since(Instant::now()));
                        return None;
                    }
                }
            }
        }
    }
}

impl Drop for WaitablePacerTimer {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: 이 구조체가 소유한 타이머 핸들을 닫는다.
            unsafe {
                let _ = CloseHandle(self.0);
            }
            self.0 = std::ptr::null_mut();
        }
    }
}

fn is_remote_session() -> bool {
    // SAFETY: 읽기 전용 시스템 지표 조회.
    unsafe { GetSystemMetrics(SM_REMOTESESSION) != 0 }
}

/// 타이머 간격 통계(앱 로그용 — 진짜 화면 fps는 PresentMon으로).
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

    fn line(&self, counts: PacerModeCounts) -> String {
        let secs = self.started.elapsed().as_secs_f64().max(1e-3);
        format!(
            "zoom frames {} in {:.1} s (avg {:.1} fps, max gap {} ms, src={} dwm={} timer={})",
            self.frames,
            secs,
            self.frames as f64 / secs,
            self.max_gap.as_millis(),
            counts.source,
            counts.dwm,
            counts.timer
        )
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
        // 레이어드+투명 창이지만 클래스 기본 커서를 화살표로 명시해 일관성을 유지한다.
        hCursor: unsafe { LoadCursorW(std::ptr::null_mut(), IDC_ARROW) },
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
    /// 원본 사각형(모니터 전체, 보이는 동안 고정)
    monitor: PhysRect,
    /// 원본을 정할 때의 배율(`transform` 보정 기준)
    source_scale: f64,
    /// 마지막으로 적용한 행렬의 뷰포트
    view: Option<ViewportF>,
    err_streak: u32,
    frozen: bool,
    stats: FrameStats,
    pacer: FramePacer,
    /// 창별 썸네일 합성(기본). `None`이면 확대기가 매 프레임 그린다. 숨길 때 함께 떨어져 등록이 풀린다.
    thumbs: Option<crate::thumb_lens::ThumbCompositor>,
}

/// 시스템 확대기의 비트맵 부드럽게 그리기(`MagSetLensUseBitmapSmoothing`)를 켠다. 호출이 성공하면 `true`.
///
/// `WC_MAGNIFIER`는 최근접 이웃으로 확대해서, 분수 배율에서 1px 획이 위치마다 1↔2 px로 갈린다(획 진하기 변동 약 34%).
/// 공개 문서에는 없는 `magnification.dll` 내보내기로, Windows 돋보기와 PowerToys ZoomIt 라이브 줌이 같은 방식
/// (`GetProcAddress`, 기본 켬)으로 부른다. 권한이 필요 없고, 함수가 없으면 아무것도 바꾸지 않으며, 프레임 비용도 없다.
///
/// 주의(2026-12-10 실기 측정, Windows 11 26H2 빌드 26300): 호출은 성공하지만 **화면 캡처**(녹화·화상회의 공유에
/// 찍히는 모습)에는 변화가 없다. 창 확대·전체 화면 확대, 일반·레이어드 창 모두 그대로 최근접이었다.
/// 모니터 표시나 다른 Windows 판의 효과는 `scripts/win-magnifier-smoothing-check.ps1`로 잰다.
/// 그래서 이 호출을 화질 개선의 근거로 삼지 않는다. 손해 없이 OS 돋보기와 같은 상태를 맞추는 용도로만 둔다.
#[cfg(windows)]
fn enable_lens_smoothing(mag: HWND) -> bool {
    type SetLensSmoothing = unsafe extern "system" fn(HWND, i32) -> i32;
    static PROC: OnceLock<Option<SetLensSmoothing>> = OnceLock::new();
    let set = *PROC.get_or_init(|| {
        // SAFETY: `MagInitialize`가 이미 올린 시스템 DLL에서 이름으로 주소만 찾는다.
        let module = unsafe { GetModuleHandleW(w!("magnification.dll")) };
        if module.is_null() {
            return None;
        }
        // SAFETY: 위 모듈 핸들과 NUL로 끝나는 상수 이름.
        let proc_addr = unsafe { GetProcAddress(module, s!("MagSetLensUseBitmapSmoothing")) }?;
        // SAFETY: ZoomIt 선언과 같은 `BOOL (__stdcall *)(HWND, BOOL)` 서명이다.
        Some(unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, SetLensSmoothing>(proc_addr) })
    });
    // SAFETY: 이 스레드가 만든 확대 창 핸들만 넘긴다. 잘못된 핸들이어도 OS가 FALSE를 돌려줄 뿐이다.
    set.is_some_and(|f| unsafe { f(mag, 1) } != 0)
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
        let _mag_rt = MagRuntimeGuard;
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
            let _ = init.send(Err(format!("magnifier host window failed ({e})")));
            return;
        }
        shared.hwnd.store(host as isize, Ordering::SeqCst);
        SetLayeredWindowAttributes(host, 0, 255, LWA_ALPHA);
        crate::chrome::apply_transparent_canvas(host as isize, true);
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
            let _ = init.send(Err(format!("WC_MAGNIFIER failed ({e})")));
            return;
        }
        let smoothing = enable_lens_smoothing(mag);
        if shared.cancel.load(Ordering::SeqCst) || init.send(Ok(host as isize)).is_err() {
            shared.hwnd.store(0, Ordering::SeqCst);
            DestroyWindow(host);
            return;
        }
        log::info!(
            "magnifier prewarmed in {} ms (lens smoothing {})",
            t0.elapsed().as_millis(),
            if smoothing { "on" } else { "unavailable" }
        );

        let pacer_timer = WaitablePacerTimer::new();
        let mut showing: Option<Showing> = None;
        'run: loop {
            if shared.cancel.load(Ordering::SeqCst) {
                break 'run;
            }
            // 숨김 중이거나 동결 상태에서는 프레임을 갱신하지 않고 메시지만 대기한다.
            if match showing.as_ref() {
                None => true,
                Some(s) => s.frozen,
            } {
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
            if s.frozen {
                continue;
            }
            let l = shared.latest();
            if l.heartbeat.elapsed() > WATCHDOG {
                log::warn!("magnifier watchdog: no heartbeat for {} ms — hiding", l.heartbeat.elapsed().as_millis());
                shared.lost.store(true, Ordering::SeqCst);
                hide(host, &mut showing);
                continue;
            }
            let t = Instant::now();
            if let Some(c) = s.thumbs.as_mut() {
                // 합성: 창 목록·위치·뷰포트가 바뀐 겹만 DWM에 넘긴다(정지 화면이면 갱신 0). 확대기는 다시 그리지 않는다.
                if !c.frame(l.view) {
                    log::warn!("magnifier compositor lost every layer — falling back to magnifier frames");
                    s.thumbs = None;
                    s.view = None;
                }
            }
            // 배율·위치는 이 호출 하나로 함께 바뀐다. 원본은 `show`에서 정한 그대로 둔다 — 다시 정하면 섞인 프레임이 낀다.
            if s.thumbs.is_none() && s.view != Some(l.view) {
                let mut m = MAGTRANSFORM { v: transform(l.view, s.monitor, s.source_scale) };
                if MagSetWindowTransform(mag, &mut m) != 0 {
                    s.view = Some(l.view);
                    s.err_streak = 0;
                } else {
                    s.err_streak += 1;
                    if s.err_streak == 1 {
                        log::warn!("MagSetWindowTransform failed ({})", GetLastError());
                    }
                    if s.err_streak >= 30 {
                        shared.lost.store(true, Ordering::SeqCst);
                        hide(host, &mut showing);
                        continue;
                    }
                }
            }
            // 원본을 다시 비춘다(다음 메시지 펌프의 WM_PAINT) — 합성 중에는 확대기가 썸네일 아래라 다시 그리지 않는다
            if s.thumbs.is_none() {
                InvalidateRect(mag, std::ptr::null(), 0);
            }
            s.stats.frame();
            let took = t.elapsed();
            let prev_mode = s.pacer.mode();
            let now = Instant::now();
            let rest = match s.pacer.after_source(took, now) {
                FrameWait::None => Duration::ZERO,
                FrameWait::DwmFlush => {
                    let t_flush = Instant::now();
                    let dwm_ok = DwmFlush() >= 0;
                    let flush_took = t_flush.elapsed();
                    s.pacer.after_dwm(took, flush_took, dwm_ok, Instant::now())
                }
                FrameWait::Sleep(rest) => rest,
            };
            let next_mode = s.pacer.mode();
            if next_mode != prev_mode {
                log::info!("magnifier pacer mode: {:?} -> {:?}", prev_mode, next_mode);
            }
            if let Some(msg) = pacer_timer.wait(rest) {
                if msg.message == WM_QUIT || !handle(shared, host, mag, &msg, &mut showing) {
                    break 'run;
                }
            }
        }

        hide(host, &mut showing);
        shared.hwnd.store(0, Ordering::SeqCst);
        DestroyWindow(host);
    }
}

/// 메시지 하나. `false` = 스레드를 끝낸다.
unsafe fn handle(shared: &Shared, host: HWND, mag: HWND, msg: &MSG, showing: &mut Option<Showing>) -> bool {
    match msg.message {
        WM_EXIT => false,
        WM_WAKE => {
            while let Some(cmd) = shared.take_cmd() {
                if shared.cancel.load(Ordering::Acquire) {
                    return false;
                }
                match cmd {
                    // SAFETY: 이 스레드가 만든 창.
                    Cmd::Show { seq, monitor, exclude, reply } => {
                        let r = shared.link.apply_visual(seq, || unsafe { show(shared, host, mag, monitor, &exclude, showing) });
                        let ok = r.is_ok();
                        if reply.send(r).is_err() {
                            unsafe { hide(host, showing) };
                        } else if ok {
                            let period = crate::wgc_magnifier::cached_refresh_period(monitor).period;
                            shared
                                .last_period_ns
                                .store(period.as_nanos().min(u64::MAX as u128) as u64, Ordering::Release);
                            if let Some(s) = showing.as_mut() {
                                s.pacer.set_period(period);
                            }
                        }
                        shared.link.mark_done(seq);
                    }
                    Cmd::Hide { seq, settle, reply } => {
                        // SAFETY: 위와 같음.
                        unsafe { hide(host, showing) };
                        shared.hide_done_seq.store(seq, Ordering::Release);
                        let hidden = !settle || confirm_hidden_window(host, shared.last_period());
                        if let Some(tx) = reply {
                            let _ = tx.send(hidden);
                        }
                        shared.link.mark_done(seq);
                    }
                    Cmd::Freeze { seq, exclude, reply } => {
                        let r = shared.link.apply_visual(seq, || unsafe { freeze_host(host, mag, showing, exclude, shared.last_period()) });
                        if reply.send(r).is_err() {
                            unsafe { hide(host, showing) };
                        }
                        shared.link.mark_done(seq);
                    }
                    Cmd::SetExcludeAffinity { seq, exclude, reply } => {
                        unsafe { SetWindowDisplayAffinity(host, if exclude { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE }) };
                        if let Some(tx) = reply {
                            let _ = tx.send(());
                        }
                        shared.link.mark_done(seq);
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

fn confirm_hidden_window(host: HWND, period: Duration) -> bool {
    if unsafe { IsWindowVisible(host) } != 0 {
        return false;
    }
    if unsafe { DwmFlush() } < 0 {
        std::thread::sleep(period * 2);
    }
    true
}

/// 시험 전용: `SCREEN_INK_QA_FREEZE_DELAY_MS`(최대 2000)만큼 고정 처리를 늦춰, 느린 기기의 고정 시간 초과를 실기에서 재현한다.
fn qa_freeze_delay() -> Option<Duration> {
    static DELAY: std::sync::OnceLock<Option<Duration>> = std::sync::OnceLock::new();
    *DELAY.get_or_init(|| {
        let ms = std::env::var("SCREEN_INK_QA_FREEZE_DELAY_MS").ok()?.trim().parse::<u64>().ok()?.min(2000);
        (ms > 0).then(|| {
            log::warn!("QA: magnifier freeze delayed {ms} ms (SCREEN_INK_QA_FREEZE_DELAY_MS)");
            Duration::from_millis(ms)
        })
    })
}

unsafe fn freeze_host(host: HWND, mag: HWND, showing: &mut Option<Showing>, exclude: bool, period: Duration) -> Result<bool, String> {
    let Some(s) = showing.as_mut() else {
        return Err("magnifier not showing".into());
    };
    if let Some(delay) = qa_freeze_delay() {
        std::thread::sleep(delay);
    }
    s.frozen = true;
    if let Some(c) = s.thumbs.as_mut() {
        // 썸네일은 살아 있는 화면이라 멈출 수 없다: 마지막 뷰포트를 아래 확대기로 한 번 그리고 합성이 끝난 뒤 썸네일을 숨긴다.
        // SAFETY: 이 스레드가 만든 확대 창, 행렬은 지역 변수.
        unsafe {
            if let Some(v) = c.last_view() {
                let mut m = MAGTRANSFORM { v: transform(v, s.monitor, s.source_scale) };
                if MagSetWindowTransform(mag, &mut m) != 0 {
                    s.view = Some(v);
                }
            }
            InvalidateRect(mag, std::ptr::null(), 0);
            UpdateWindow(mag);
            DwmFlush();
        }
        c.hide_all();
    }
    if !exclude {
        return Ok(true);
    }
    unsafe {
        let _ = SetWindowDisplayAffinity(host, WDA_EXCLUDEFROMCAPTURE);
        let mut aff = WDA_NONE;
        if GetWindowDisplayAffinity(host, &mut aff) != 0 && aff == WDA_EXCLUDEFROMCAPTURE {
            Ok(true)
        } else {
            // Win10 2004 미만 등에서 WDA_MONITOR(검정 창) 폴백 위험 시 안전하게 숨기고 DWM 합성을 기다린다.
            hide(host, showing);
            if !confirm_hidden_window(host, period) {
                return Err("magnifier window still visible".into());
            }
            Ok(false)
        }
    }
}

/// 그 모니터로 옮기고 → 제외 목록·배율·원본 검증 후 → 보이고 맨 위로. 첫 그림까지 한 프레임.
unsafe fn show(
    shared: &Shared,
    host: HWND,
    mag: HWND,
    m: PhysRect,
    exclude: &[isize],
    showing: &mut Option<Showing>,
) -> Result<ShowMeta, String> {
    // SAFETY: 이 스레드가 만든 창, 버퍼는 지역 변수.
    unsafe {
        hide(host, showing);
        let _ = SetWindowDisplayAffinity(host, WDA_NONE);
        if SetWindowPos(host, HWND_TOPMOST, m.x, m.y, m.w, m.h, SWP_NOACTIVATE) == 0 {
            return Err(format!("magnifier move failed ({})", GetLastError()));
        }
        SetWindowPos(mag, std::ptr::null_mut(), 0, 0, m.w, m.h, SWP_NOACTIVATE | SWP_NOZORDER);
        // 자기 창 제외(무한 거울 0, R-ZOOM-4). 호스트는 자동으로 빠지지만 함께 넣어 둔다.
        let mut filter: Vec<HWND> = filter_list(host as isize, exclude).into_iter().map(|h| h as HWND).collect();
        let filter_applied = MagSetWindowFilterList(mag, MW_FILTERMODE_EXCLUDE, filter.len() as i32, filter.as_mut_ptr()) != 0;
        if !filter_applied {
            log::warn!("MagSetWindowFilterList failed ({})", GetLastError());
        }
        let l = shared.latest();
        // 원본을 정하는 지금의 배율이 보정 기준 — 보정 0인 행렬을 먼저 두고 원본을 정한다
        let mut t = MAGTRANSFORM { v: transform(l.view, m, l.view.scale) };
        if MagSetWindowTransform(mag, &mut t) == 0 {
            return Err(format!("MagSetWindowTransform failed ({})", GetLastError()));
        }
        if MagSetWindowSource(mag, rect(m)) == 0 {
            return Err(format!("MagSetWindowSource failed ({})", GetLastError()));
        }
        // 다시 보일 때 OS 돋보기와 같은 부드럽게 그리기 상태를 맞춘다(호출 1회, 캡처 효과는 위 주석 참고).
        enable_lens_smoothing(mag);
        // 창별 썸네일 합성을 보이기 전에 등록·배치해 첫 프레임부터 부드럽게 보인다. 못 쓰면 확대기가 그린다.
        let thumbs = if crate::thumb_lens::compositor_enabled() {
            crate::thumb_lens::ThumbCompositor::begin(host, m, exclude, l.view)
        } else {
            None
        };
        if !shared.window.show(host as isize, &shared.cancel, || {
            ShowWindow(host, SW_SHOWNOACTIVATE);
            SetWindowPos(host, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_NOSIZE | SWP_NOMOVE);
        }) {
            return Err("magnifier host stopping".into());
        }
        InvalidateRect(mag, std::ptr::null(), 0);
        UpdateWindow(mag);
        let s = Showing {
            monitor: m,
            source_scale: l.view.scale,
            view: Some(l.view),
            err_streak: 0,
            frozen: false,
            stats: FrameStats::new(),
            pacer: FramePacer::new(DEFAULT_REFRESH_PERIOD, is_remote_session()),
            thumbs,
        };
        *showing = Some(s);
        Ok(ShowMeta { filter_applied })
    }
}

unsafe fn hide(host: HWND, showing: &mut Option<Showing>) {
    let Some(s) = showing.take() else { return };
    // SAFETY: 이 스레드가 만든 창.
    unsafe {
        let _ = SetWindowDisplayAffinity(host, WDA_NONE);
        ShowWindow(host, SW_HIDE);
    }
    log::info!("{}", s.stats.line(s.pacer.counts()));
}

#[cfg(test)]
mod host_tests {
    use super::*;
    use ink_app::Magnifier;

    #[test]
    #[ignore = "실제 Windows 데스크톱과 DWM이 필요"]
    fn 응답이_늦은_실제_확대_창은_숨김_명령_뒤에만_캡처를_허용한다() {
        let mut zoom = WinMagnifier::new_headless();
        zoom.prewarm();
        let host = zoom.host.as_mut().unwrap();
        let hwnd = host.init.take().unwrap().recv_timeout(INIT_TIMEOUT).unwrap().unwrap();
        host.hwnd = Some(hwnd);
        let shared = host.shared.clone();
        let monitor = PhysRect::new(0, 0, 240, 160);
        zoom.start(monitor, monitor, 2.0).unwrap();
        assert_ne!(unsafe { IsWindowVisible(hwnd as HWND) }, 0);
        zoom.stop();

        // 앞선 비동기 숨김은 실제 작업자가 처리하게 하고, 다음 숨김의 응답 전달만 늦춘다.
        let (tx, rx) = mpsc::channel();
        let seq = shared.link.next_seq();
        assert!(WinMagnifier::send(&shared, hwnd, Cmd::Hide { seq, settle: false, reply: Some(tx) }));
        assert!(rx.recv_timeout(CMD_TIMEOUT).unwrap());
        assert_eq!(unsafe { IsWindowVisible(hwnd as HWND) }, 0);
        let next = shared.link.next_seq();
        let (_held, late) = mpsc::channel();
        zoom.host.as_mut().unwrap().pending_hide = Some((next, late, Instant::now()));
        assert!(zoom.wait_hidden().is_err());

        let (tx, rx) = mpsc::channel();
        assert!(WinMagnifier::send(&shared, hwnd, Cmd::Hide { seq: next, settle: true, reply: Some(tx) }));
        assert!(rx.recv_timeout(CMD_TIMEOUT).unwrap());
        let start = Instant::now();
        zoom.wait_hidden().unwrap();
        assert!(start.elapsed() >= shared.last_period() * 2);
    }

    #[test]
    fn 확대회귀_호스트_준비가_숨김_마감을_초기화하지_않는다() {
        let mut zoom = WinMagnifier::new_headless();
        let (_tx, rx) = mpsc::channel();
        let started = Instant::now() - CMD_TIMEOUT;
        zoom.host = Some(Host {
            shared: Arc::new(Shared::new()), init: None, hwnd: Some(0),
            pending_hide: Some((1, rx, started)), spawned_at: started, join: None,
        });
        zoom.ready_host().unwrap();
        assert_eq!(zoom.host.as_ref().unwrap().pending_hide.as_ref().map(|p| p.2), Some(started));
    }

    #[test]
    fn 확대회귀_종료중인_숨은_호스트가_캡처를_영구_차단하지_않는다() {
        let mut zoom = WinMagnifier::new_headless();
        let shared = Arc::new(Shared::new());
        shared.cancel.store(true, Ordering::Release);
        zoom.host = Some(Host {
            shared, init: None, hwnd: Some(0), pending_hide: None, spawned_at: Instant::now(), join: None,
        });
        zoom.settle.needs_settle = true;
        zoom.wait_hidden().unwrap();
        assert!(zoom.host.is_none());
    }

    #[test]
    fn 확대회귀_복귀_명령이_끊긴_호스트는_종료하고_숨김을_확인한다() {
        let mut zoom = WinMagnifier::new_headless();
        let monitor = PhysRect::new(0, 0, 100, 100);
        zoom.last_monitor = Some(monitor);
        let shared = Arc::new(Shared::new());
        zoom.host = Some(Host {
            shared: shared.clone(), init: None, hwnd: Some(0x7fff1234),
            pending_hide: None, spawned_at: Instant::now(), join: None,
        });
        let frame = MagnifierFrame { session: 1, monitor_id: 0, source: monitor,
            viewport: ink_domain::zoom::ViewportF { ox: 0.0, oy: 0.0, scale: 2.0 },
            locked: false, crisp_text: true };
        assert!(zoom.finish_resume(frame).is_err());
        assert!(shared.cancel.load(Ordering::Acquire));
        assert!(zoom.settle.needs_settle);
    }

    #[test]
    fn 확대회귀_종료_메시지는_진행_중인_버튼_콜백_뒤에_처리한다() {
        let (ready, tid) = mpsc::channel();
        let (observed, result) = mpsc::channel();
        let j = std::thread::spawn(move || unsafe {
            let mut msg: MSG = std::mem::zeroed();
            PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
            ready.send(GetCurrentThreadId()).unwrap();
            // 아직 pending_ups를 게시하지 않은 콜백의 메시지 큐.
            let received = GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0);
            observed.send(received > 0).unwrap();
        });
        let mut hook = MouseHook::with_worker(j);
        hook.thread_id = tid.recv().unwrap();
        hook.stop();
        assert!(result.recv_timeout(CMD_TIMEOUT).unwrap(), "짝 Up을 검사하기 전에 WM_QUIT");
    }

    #[test]
    fn 숨겨진_호스트의_드라이버_정리는_호출자_반환_뒤에도_계속된다() {
        let (release, worker) = mpsc::channel::<()>();
        let shared = Arc::new(Shared::new());
        let cleanup = std::thread::spawn(move || {
            let _ = worker.recv_timeout(Duration::from_millis(180));
        });
        let mut slot = Some(Host {
            shared, init: None, hwnd: Some(0), pending_hide: None,
            spawned_at: Instant::now(), join: Some(cleanup),
        });
        WinMagnifier::retire_disconnected(&mut slot).unwrap();
        assert!(slot.is_none());
        assert!(release.send(()).is_ok(), "호출자가 드라이버 정리를 기다림");
    }

    #[test]
    fn 활성_세션에서_시작할_때_빠진_훅을_복구한다() {
        let mut zoom = WinMagnifier::new(|_| {});
        let _check_hide = zoom.simulate_showing();
        let monitor = PhysRect::new(0, 0, 0, 0);
        zoom.last_monitor = Some(monitor);
        let frame = MagnifierFrame { session: 1, monitor_id: 0, source: monitor,
            viewport: ViewportF::default(), locked: false, crisp_text: true };
        zoom.update_frame(frame).unwrap();
        assert!(zoom.hook.as_ref().is_some_and(MouseHook::alive));
    }

    #[test]
    fn 훅_교대_중_닫힌_큐의_작업자는_정리를_마친다() {
        let (release, worker) = mpsc::channel();
        let join = std::thread::spawn(move || {
            worker.recv().unwrap();
            std::thread::sleep(Duration::from_millis(15));
        });
        let mut hook = MouseHook::with_worker(join);
        hook.thread_id = u32::MAX;
        let aborted = hook.aborted.clone();
        release.send(()).unwrap();
        hook.stop();
        assert!(!aborted.load(Ordering::Acquire));
    }

    #[test]
    fn 훅_교대_중_이전_소유자가_나가면_새_훅을_설치한다() {
        let monitor = PhysRect::new(0, 0, 0, 0);
        let old = spawn_mouse_hook(monitor, Arc::default(), Arc::new(|_| {}), 0).unwrap();
        let retire = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(25));
            old.stop();
        });
        let next = spawn_mouse_hook(monitor, Arc::default(), Arc::new(|_| {}), 0);
        retire.join().unwrap();
        assert!(next.as_ref().is_some_and(MouseHook::alive));
    }

    #[test]
    fn 훅_교대_중_마지막_up이_메시지_큐를_깨운다() {
        let mut machine = MouseHookMachine::new(PhysRect::new(0, 0, 100, 100));
        assert!(machine.step(MouseHookInput::LeftDown { cursor: PhysPoint { x: 1, y: 1 } }, 1, false).0);
        HOOK.with(|h| *h.borrow_mut() = Some(HookCtx {
            machine, draining: true, session: Arc::default(), aborted: Arc::default(),
            last_hook_ms: Arc::default(), pending_ups: Arc::new(AtomicU8::new(1)),
            mode: Arc::default(), host_epoch: Arc::default(), last_epoch: 0,
            transition_at: Arc::default(), arm_right_up: Arc::default(),
            right_debounce_until: Arc::default(), buttons_at_pause: Arc::default(), cb: Arc::new(|_| {}),
        }));
        unsafe {
            let mut msg: MSG = std::mem::zeroed();
            PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
            let info: MSLLHOOKSTRUCT = std::mem::zeroed();
            assert_eq!(mouse_hook(HC_ACTION as i32, WM_LBUTTONUP as usize, &info as *const _ as isize), 1);
            HOOK.with(|h| h.borrow_mut().take());
            assert_ne!(PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE), 0);
            assert_eq!(msg.message, WM_NULL);
        }
    }

    #[test]
    fn 확대회귀_훅_종료는_정상_작업자의_언훅까지_기다린다() {
        let hook = spawn_mouse_hook(PhysRect::new(0, 0, 0, 0), Arc::default(), Arc::new(|_| {}), 1).unwrap();
        let dead = hook.retired_flag();
        hook.stop();
        assert!(dead.load(Ordering::Acquire));
    }

    #[test]
    fn 확대회귀_비우기_상한을_넘긴_작업자도_종료_표시까지_기다린다() {
        // 비우기 마감을 넘겨서야 메시지 루프를 빠져나오는 작업자: WM_QUIT 전까지는 끝나지 않는다.
        let dead = Arc::new(AtomicBool::new(false));
        let dead_bg = dead.clone();
        let (tid_tx, tid_rx) = mpsc::channel();
        let join = std::thread::spawn(move || {
            let _exit = WorkerExit(&dead_bg);
            unsafe {
                let mut msg: MSG = std::mem::zeroed();
                PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
                tid_tx.send(GetCurrentThreadId()).unwrap();
                while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {}
            }
            // 언훅에 걸리는 시간.
            std::thread::sleep(Duration::from_millis(5));
        });
        let mut hook = MouseHook::with_worker(join);
        hook.thread_id = tid_rx.recv().unwrap();
        hook.dead = dead.clone();
        hook.stop();
        assert!(dead.load(Ordering::Acquire));
    }

    #[test]
    fn 작업자가_패닉으로_끝나도_재예열_중인_창은_캡처를_막지_않는다() {
        let mut zoom = WinMagnifier::new_headless();
        let shared = Arc::new(Shared::new());
        let worker = shared.clone();
        let result = std::thread::spawn(move || {
            let _exit = WorkerExit(&worker.dead);
            panic!("작업자 종료");
        })
        .join();
        assert!(result.is_err());
        assert!(shared.dead.load(Ordering::Acquire));
        zoom.host = Some(Host {
            shared,
            init: None,
            hwnd: None,
            pending_hide: None,
            spawned_at: Instant::now(),
            join: None,
        });
        zoom.settle.needs_settle = true;
        zoom.wait_hidden().unwrap();
        assert!(zoom.host.is_none());

        let (tx, rx) = mpsc::channel();
        zoom.host = Some(Host {
            shared: Arc::new(Shared::new()),
            init: Some(rx),
            hwnd: None,
            pending_hide: None,
            spawned_at: Instant::now(),
            join: None,
        });
        zoom.settle.needs_settle = true;
        zoom.wait_hidden().unwrap();
        // 다음 시작은 같은 작업자의 초기화 응답을 정상적으로 받는다.
        tx.send(Ok(0)).unwrap();
        assert!(zoom.ready_host().is_ok());
    }
}
} // mod win_impl

#[cfg(windows)]
pub(crate) use win_impl::{recover_mouse_hook, spawn_mouse_hook, HookFn, MouseHook};
#[cfg(windows)]
pub use win_impl::WinMagnifier;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 고정_명령은_고주사율에서도_프레임_예산보다_넉넉히_기다린다() {
        // 2.0.6: 165 Hz·60 Hz 모두 프레임 예산이 50 ms라 썸네일 합성의 동기 재그리기가 넘치면 판서 전환이 실패했다.
        for hz in [30u64, 60, 144, 165, 240] {
            let period = Duration::from_nanos(1_000_000_000 / hz);
            let frame = frame_cmd_budget(period);
            assert!(frame <= Duration::from_millis(300), "{hz} Hz");
            assert_eq!(freeze_cmd_budget(frame), SHOW_TIMEOUT, "{hz} Hz");
        }
    }

    #[test]
    fn frame_pacer_dwmflush가_즉시_돌아오면_남은_주기만큼_잔다() {
        let f = Duration::from_millis(16);
        let us = Duration::from_micros;
        assert_eq!(remaining_frame_sleep(us(100), us(20), f, true), us(15_900));
        assert_eq!(remaining_frame_sleep(Duration::from_millis(1), us(20), f, false), Duration::from_millis(15));
        assert_eq!(remaining_frame_sleep(Duration::from_millis(20), us(20), f, false), Duration::ZERO);
    }

    #[test]
    fn frame_pacer_작업이_2ms에_가까워도_dwmflush가_즉시_돌아오면_쉰다() {
        // 작업 1.9 ms + 즉시 반환 0.2 ms: 한 바퀴 합은 2 ms를 넘지만 합성 박자를 기다린 것이 아니다.
        let f = Duration::from_millis(16);
        let us = Duration::from_micros;
        assert_eq!(remaining_frame_sleep(us(2_100), us(200), f, true), us(13_900));
    }

    #[test]
    fn frame_pacer_정상_dwm_대기면_추가_sleep_없음() {
        let f = Duration::from_millis(16);
        let us = Duration::from_micros;
        // 60 Hz: 작업 1 ms 뒤 15 ms 대기, 360 Hz: 작업 1.9 ms 뒤 0.9 ms 대기
        assert_eq!(remaining_frame_sleep(Duration::from_millis(16), Duration::from_millis(15), f, true), Duration::ZERO);
        assert_eq!(remaining_frame_sleep(us(2_800), us(900), f, true), Duration::ZERO);
    }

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
        let primary = PhysRect::new(0, 0, 1920, 1080);
        let v = |ox, oy, scale| ViewportF { ox, oy, scale };
        assert_eq!(transform(v(0.0, 0.0, 2.5), primary, 2.5), [2.5, 0.0, 0.0, 0.0, 2.5, 0.0, 0.0, 0.0, 1.0]);
        // 원점은 이동 성분으로: 모니터 (100.5, 40)이 창 왼쪽 위에 온다
        assert_eq!(transform(v(100.5, 40.0, 2.0), primary, 2.0), [2.0, 0.0, -201.0, 0.0, 2.0, -80.0, 0.0, 0.0, 1.0]);
        // 원점이 (0,0)인 모니터는 원본을 정한 배율과 상관없다
        assert_eq!(transform(v(100.5, 40.0, 2.0), primary, 1.5), transform(v(100.5, 40.0, 2.0), primary, 2.0));
        // 왼쪽·위 보조 모니터: 원본을 1.5배에서 정했으면 2배에서는 (1.5−2)·원점만큼 더 옮긴다
        let left = PhysRect::new(-1920, -78, 1920, 1080);
        assert_eq!(transform(v(100.0, 40.0, 2.0), left, 1.5), [2.0, 0.0, -200.0 + 960.0, 0.0, 2.0, -80.0 + 39.0, 0.0, 0.0, 1.0]);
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
            (true, Some(ZoomHookEvent::Wheel { dy: -1, session: 1, cursor: inside }))
        );

        // 4) 좌클릭 → Lock 발행 후 즉시 Transitioning 전이, 50 ms 고속 더블 좌클릭(S06)은 훅이 흡수
        assert_eq!(
            m.step_at(MouseHookInput::LeftDown { cursor: inside }, 1, false, 100),
            (true, Some(ZoomHookEvent::Lock { session: 1, cursor: inside }))
        );
        assert_eq!(m.mode(), HookMode::Transitioning);
        assert_eq!(m.step_at(MouseHookInput::LeftUp, 1, false, 120), (true, None));
        assert_eq!(m.step_at(MouseHookInput::LeftDown { cursor: inside }, 1, false, 150), (true, None));
        assert_eq!(m.step_at(MouseHookInput::LeftUp, 1, false, 160), (true, None));

        // 5) Paused 상태에서 짝 없는 입력은 모두 통과, 짝 LeftUp 1회(S05)는 Paused에서도 흡수
        m.arm_return_from_draw(200);
        assert_eq!(m.step_at(MouseHookInput::LeftDown { cursor: inside }, 2, false, 300), (true, Some(ZoomHookEvent::Lock { session: 2, cursor: inside })));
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

        // 7) A-02: 2500ms 느린 판서 진입 중에도 Transitioning 유지, 5000ms+에폭 워치독으로 Active 복구 + TransitionTimedOut 통지
        assert!(m.step_at(MouseHookInput::LeftDown { cursor: inside }, 4, false, 2000).0);
        assert_eq!(m.mode(), HookMode::Transitioning);
        assert_eq!(m.step_at(MouseHookInput::Wheel { cursor: inside, delta: 120, shift: false }, 4, false, 4500), (true, None));
        assert_eq!(m.mode(), HookMode::Transitioning);
        assert_eq!(
            m.step_at(MouseHookInput::LeftDown { cursor: inside }, 4, false, 7000),
            (false, Some(ZoomHookEvent::TransitionTimedOut { session: 4 }))
        );
        assert_eq!(m.mode(), HookMode::Active);
        assert_eq!(
            m.step_at(MouseHookInput::LeftDown { cursor: inside }, 4, false, 7010),
            (true, Some(ZoomHookEvent::Lock { session: 4, cursor: inside }))
        );
        assert_eq!(m.mode(), HookMode::Transitioning);
        m.cancel_transition();
        assert_eq!(m.mode(), HookMode::Active);
        assert_eq!(m.step_at(MouseHookInput::LeftUp, 4, false, 7020), (true, None));

        // 8) draining 중에는 실제 down과 짝을 이룬 LeftUp·RightUp만 마저 삼키고 새 입력은 통과
        m.arm_return_from_draw(8000);
        assert!(m.step_at(MouseHookInput::LeftDown { cursor: inside }, 5, false, 8010).0);
        assert!(m.step_at(MouseHookInput::RightDown { cursor: inside }, 5, false, 8012).0);
        assert_eq!(m.step(MouseHookInput::LeftDown { cursor: inside }, 5, true), (false, None));
        assert_eq!(m.step(MouseHookInput::RightUp, 5, true), (true, None));
        assert_eq!(m.step(MouseHookInput::LeftUp, 5, true), (true, None));
        assert_eq!(m.pending_ups_mask(), 0);
        let (rd, ru) = m.swallowed_right_counts();
        assert_eq!(rd, ru, "우클릭 Down/Up 짝 불변식");

        // 9) 모니터 밖 클릭·Shift+휠 → 통과
        assert_eq!(m.step_at(MouseHookInput::LeftDown { cursor: outside }, 6, false, 9000), (false, None));
        assert_eq!(m.step_at(MouseHookInput::Wheel { cursor: inside, delta: 120, shift: true }, 6, false, 9000), (false, None));
    }

    #[test]
    fn win_hook_paused_new_click_never_swallows_up() {
        let mon = PhysRect::new(0, 0, 1920, 1080);
        let p = PhysPoint { x: 400, y: 300 };
        let mut m = MouseHookMachine::new(mon);

        // 진입 LeftDown 뒤 LeftUp이 유실된 상태로 Paused(ZoomDraw) 진입
        assert!(m.step_at(MouseHookInput::LeftDown { cursor: p }, 1, false, 100).0);
        m.mark_draw_visible();
        assert_eq!(m.mode(), HookMode::Paused);

        // 판서 창에서 새 좌클릭 획을 시작(LeftDown)하면 이전 잔류 swallow_left_up이 해제되어 첫 획 Up이 절대 삼켜지지 않는다.
        assert_eq!(m.step_at(MouseHookInput::LeftDown { cursor: p }, 1, false, 200), (false, None));
        assert_eq!(
            m.step_at(MouseHookInput::LeftUp, 1, false, 260),
            (false, None),
            "Paused에서 새 LeftDown 뒤 첫 획 LeftUp은 삼키면 안 된다"
        );

        // 우클릭 잔류 swallow도 Paused에서 새 RightDown으로 해제된다.
        m.arm_return_from_draw(290);
        assert!(m.step_at(MouseHookInput::LeftDown { cursor: p }, 2, false, 300).0);
        assert!(m.step_at(MouseHookInput::RightDown { cursor: p }, 2, false, 310).0);
        m.mark_draw_visible();
        assert_eq!(m.step_at(MouseHookInput::RightDown { cursor: p }, 2, false, 320), (false, None));
        assert_eq!(m.step_at(MouseHookInput::RightUp, 2, false, 340), (false, None));

        // 정상 500ms 홀드(Paused에서 새 LeftDown 없이 바로 LeftUp 도착)는 여전히 1회 흡수한다.
        m.arm_return_from_draw(400);
        assert!(m.step_at(MouseHookInput::LeftDown { cursor: p }, 3, false, 500).0);
        m.mark_draw_visible();
        assert_eq!(m.step_at(MouseHookInput::LeftUp, 3, false, 1000), (true, None));
        assert_eq!(m.step_at(MouseHookInput::LeftUp, 3, false, 1020), (false, None));
    }

    #[test]
    fn win_hook_mark_draw_visible_reconciles_physical_buttons() {
        let mon = PhysRect::new(0, 0, 1920, 1080);
        let p = PhysPoint { x: 400, y: 300 };
        let mut m = MouseHookMachine::new(mon);
        assert!(m.step_at(MouseHookInput::LeftDown { cursor: p }, 1, false, 100).0);
        assert!(m.step_at(MouseHookInput::RightDown { cursor: p }, 1, false, 110).0);
        assert_eq!(m.pending_ups_mask(), 0b11);
        m.mark_draw_visible_with_buttons(false, false);
        assert_eq!(m.mode(), HookMode::Paused);
        assert_eq!(m.pending_ups_mask(), 0);
        assert_eq!(m.step_at(MouseHookInput::LeftUp, 1, false, 200), (false, None));
        assert_eq!(m.step_at(MouseHookInput::RightUp, 1, false, 210), (false, None));
    }

    #[test]
    fn win_hook_transition_timeout_5s_notifies_and_recovers_input() {
        assert_eq!(TRANSITION_TIMEOUT_MS, 5000);
        let mon = PhysRect::new(0, 0, 1920, 1080);
        let p = PhysPoint { x: 400, y: 300 };
        let mut m = MouseHookMachine::new(mon);
        assert_eq!(
            m.step_at(MouseHookInput::LeftDown { cursor: p }, 9, false, 1000),
            (true, Some(ZoomHookEvent::Lock { session: 9, cursor: p }))
        );
        // 2.5초 경과 시 아직 Transitioning 유지(느린 웹뷰 표시 허용)
        assert_eq!(m.step_at(MouseHookInput::Wheel { cursor: p, delta: 120, shift: false }, 9, false, 3500), (true, None));
        assert_eq!(m.mode(), HookMode::Transitioning);
        // 5초 만료 시 Active 복귀 + TransitionTimedOut 통지 + 입력 통과
        assert_eq!(
            m.step_at(MouseHookInput::LeftUp, 9, false, 6000),
            (false, Some(ZoomHookEvent::TransitionTimedOut { session: 9 }))
        );
        assert_eq!(m.mode(), HookMode::Active);
        assert_eq!(m.pending_ups_mask(), 0);
    }

    #[test]
    fn win_hook_wheel_10_notches_coalesced_into_single_event() {
        let mon = PhysRect::new(0, 0, 1920, 1080);
        let p = PhysPoint { x: 400, y: 300 };
        let mut m = MouseHookMachine::new(mon);
        assert_eq!(
            m.step_at(MouseHookInput::Wheel { cursor: p, delta: 1200, shift: false }, 3, false, 10),
            (true, Some(ZoomHookEvent::Wheel { dy: -10, session: 3, cursor: p }))
        );
    }

    #[test]
    fn win_hook_watchdog_detects_silent_unhook_without_false_positive() {
        let mut wd = HookHealthWatchdog::new();
        // 정지 상태에서는 훅 이벤트가 없어도 미발동
        assert!(!wd.observe(PhysPoint { x: 100, y: 100 }, 0, 0));
        assert!(!wd.observe(PhysPoint { x: 100, y: 100 }, 5000, 0));

        // 오랜 정지 뒤 첫 이동 1틱에서는 기준만 잡고 오탐 없음
        assert!(!wd.observe(PhysPoint { x: 110, y: 100 }, 6000, 0));
        // 훅이 정상이면(최근 갱신) 리셋
        assert!(!wd.observe(PhysPoint { x: 120, y: 100 }, 6020, 6015));

        // 훅 무응답 상태에서 연속 이동 시작(t=10_000) -> 1500ms 미만 미발동, >=1500ms 시 재설치 발동
        assert!(!wd.observe(PhysPoint { x: 130, y: 100 }, 10_000, 6015));
        assert!(!wd.observe(PhysPoint { x: 140, y: 100 }, 10_400, 6015));
        assert!(!wd.observe(PhysPoint { x: 150, y: 100 }, 11_400, 6015));
        assert!(wd.observe(PhysPoint { x: 160, y: 100 }, 11_500, 6015));

        // 쿨다운(3000ms) 동안은 재발동 금지
        assert!(!wd.observe(PhysPoint { x: 170, y: 100 }, 11_700, 6015));
        assert!(!wd.observe(PhysPoint { x: 180, y: 100 }, 13_300, 6015));
        // 쿨다운 이후 다시 1500ms 무응답 시 재발동
        assert!(!wd.observe(PhysPoint { x: 190, y: 100 }, 13_600, 6015));
        assert!(wd.observe(PhysPoint { x: 200, y: 100 }, 15_100, 6015));
    }

    struct MockWaiter {
        now: Instant,
        src_took: Duration,
        dwm_ok: bool,
        dwm_took: Duration,
        dwm_calls: usize,
        sleep_calls: usize,
        slept_total: Duration,
    }

    impl MockWaiter {
        fn new(now: Instant, src_took: Duration, dwm_ok: bool, dwm_took: Duration) -> Self {
            Self {
                now,
                src_took,
                dwm_ok,
                dwm_took,
                dwm_calls: 0,
                sleep_calls: 0,
                slept_total: Duration::ZERO,
            }
        }
    }

    impl FrameWaiter for MockWaiter {
        fn now(&self) -> Instant {
            self.now
        }

        fn dwm_flush(&mut self) -> (bool, Duration) {
            self.dwm_calls += 1;
            self.now += self.dwm_took;
            (self.dwm_ok, self.dwm_took)
        }

        fn sleep(&mut self, dur: Duration) {
            self.sleep_calls += 1;
            self.slept_total += dur;
            self.now += dur;
        }
    }

    #[test]
    fn frame_pacer_원격_세션은_33ms_타이머로_시작() {
        let mut pacer = FramePacer::new(Duration::from_nanos(16_666_667), true);
        assert_eq!(pacer.mode(), PacerMode::Timer);
        assert!(pacer.period() >= REMOTE_MIN_PERIOD);
        let t0 = Instant::now();
        assert_eq!(pacer.after_source(Duration::from_millis(1), t0), FrameWait::Sleep(pacer.period() - Duration::from_millis(1)));
    }

    #[test]
    fn frame_pacer_타이머_모드는_2초마다_dwm_재시험() {
        let t0 = Instant::now();
        let mut now = t0;
        let period = Duration::from_nanos(16_666_667);
        let mut pacer = FramePacer::new(period, false);

        // 3프레임 연속 즉시 반환 → Timer 모드로 전환
        for _ in 0..PACER_FAST_STREAK_LIMIT {
            assert_eq!(pacer.after_source(Duration::from_micros(200), now), FrameWait::DwmFlush);
            let rest = pacer.after_dwm(Duration::from_micros(200), Duration::from_micros(50), true, now);
            assert!(rest > Duration::ZERO);
            now += period;
        }
        assert_eq!(pacer.mode(), PacerMode::Timer);

        // 2초 미만 동안에는 DwmFlush 재시험 없이 Sleep만 반환
        for _ in 0..10 {
            let wait = pacer.after_source(Duration::from_micros(200), now);
            assert!(matches!(wait, FrameWait::Sleep(_)), "expected Sleep before probe, got {wait:?}");
            now += Duration::from_millis(16);
        }

        // 2초 경과 시 DwmFlush 1회 재시험 → 정상 대기 복귀 시 Dwm 모드 복귀
        now = t0 + Duration::from_secs(3);
        assert_eq!(pacer.after_source(Duration::from_micros(200), now), FrameWait::DwmFlush);
        let rest = pacer.after_dwm(Duration::from_micros(200), Duration::from_millis(15), true, now);
        assert_eq!(rest, Duration::ZERO);
        assert_eq!(pacer.mode(), PacerMode::Dwm);
    }

    #[test]
    fn frame_pacer_1초_모의_루프_반복_주사율_플러스_2_이하() {
        let start = Instant::now();
        let period = Duration::from_nanos(16_666_667);
        let mut pacer = FramePacer::new(period, false);
        let mut waiter = MockWaiter::new(start, Duration::from_micros(150), true, Duration::from_micros(20));
        let mut iters = 0usize;
        let src_took = waiter.src_took;
        while waiter.now.duration_since(start) < Duration::from_secs(1) {
            waiter.now += src_took;
            run_paced_frame(&mut pacer, &mut waiter, src_took);
            iters += 1;
            assert!(iters < 200, "runaway spin loop detected");
        }
        assert!(iters <= 62, "60 Hz 1초 반복 횟수는 62 이하: {iters}");
        assert!(waiter.dwm_calls <= 5, "Timer 전환 뒤 불필요한 DwmFlush 최소화: {}", waiter.dwm_calls);

        // 원격 세션(60 Hz 입력) → 최소 33.33 ms 타이머로 ≤ 32회
        let mut remote_pacer = FramePacer::new(period, true);
        let mut remote_waiter = MockWaiter::new(start, Duration::from_micros(150), true, Duration::from_micros(20));
        let remote_src = remote_waiter.src_took;
        let mut remote_iters = 0usize;
        while remote_waiter.now.duration_since(start) < Duration::from_secs(1) {
            remote_waiter.now += remote_src;
            run_paced_frame(&mut remote_pacer, &mut remote_waiter, remote_src);
            remote_iters += 1;
        }
        assert!(remote_iters <= 32, "원격 세션 1초 반복은 32 이하: {remote_iters}");
        assert_eq!(remote_waiter.dwm_calls, 0);

        // 프레임 준비가 이미 16 ms 걸렸다면 추가 대기 0
        let mut blocked_waiter = MockWaiter::new(start, Duration::from_millis(16), true, Duration::ZERO);
        let blocked_src = blocked_waiter.src_took;
        run_paced_frame(&mut pacer, &mut blocked_waiter, blocked_src);
        assert_eq!(blocked_waiter.dwm_calls, 0);
        assert_eq!(blocked_waiter.sleep_calls, 0);
    }

    #[test]
    fn 확대_중_캡처는_합성_대기_1회() {
        let mut st = HideSettleState::new();
        st.on_shown();
        st.on_stop_async(StopKind::Win);
        let mut calls = 0;
        assert!(st.confirm(|| Err("timeout".into())).is_err());
        for _ in 0..2 {
            st.confirm(|| {
                calls += 1;
                Ok(())
            })
            .unwrap();
        }
        assert_eq!(calls, 1);

        let mut gpu = HideSettleState::new();
        gpu.on_shown();
        gpu.on_stop_async(StopKind::Gpu);
        gpu.confirm(|| panic!("GPU 종료 뒤 중복 대기")).unwrap();
        HideSettleState::new().confirm(|| panic!("유휴 중 대기")).unwrap();
    }

    #[test]
    fn pause_및_hide_paused_뒤_wait_hidden_중복_없음() {
        // pause()가 동기 숨김 + 합성을 끝냈으면 wait_hidden은 0회
        let mut p = HideSettleState::new();
        p.on_shown();
        p.on_pause_settled();
        p.confirm(|| panic!("중복 대기")).unwrap();

        // freeze 실패 폴백도 스레드에서 숨김 + 합성을 끝냈으므로 0회
        let mut f = HideSettleState::new();
        f.on_shown();
        f.on_freeze_fallback_settled();
        f.confirm(|| panic!("중복 대기")).unwrap();

        // hide_paused() 비동기 전송 뒤 wait_hidden은 딱 1회만 대기
        let mut hp = HideSettleState::new();
        hp.on_shown();
        hp.mark_paused_visible();
        hp.on_hide_paused_async();
        let mut waited = false;
        hp.confirm(|| {
            waited = true;
            Ok(())
        })
        .unwrap();
        assert!(waited);
        hp.confirm(|| panic!("중복 대기")).unwrap();
    }

    #[test]
    fn cmd_link_늦으면_첫_호출만_예산_대기_다음은_즉시_실패() {
        let link = std::sync::Arc::new(CmdLinkState::new());
        let (work_tx, work_rx) = std_mpsc::channel::<(u64, std_mpsc::Sender<u32>)>();
        let (release, blocked) = std_mpsc::channel();
        let link_bg = link.clone();
        let handle = std::thread::spawn(move || {
            while let Ok((seq, reply)) = work_rx.recv() {
                if seq == 1 {
                    blocked.recv().unwrap();
                }
                let _ = reply.send(seq as u32);
                link_bg.mark_done(seq);
            }
        });

        let r1 = link.call_sync(Duration::from_millis(25), |seq, tx| work_tx.send((seq, tx)).is_ok());
        assert_eq!(r1, Err(CmdLinkError::Timeout));
        assert!(link.is_stalled());

        let r2 = link.call_sync::<u32, _>(Duration::from_millis(200), |_, _| panic!("막힌 동안 송신됨"));
        assert_eq!(r2, Err(CmdLinkError::Stalled));
        release.send(()).unwrap();

        // 1차 명령이 끝나면 차단이 풀린다
        let deadline = Instant::now() + Duration::from_millis(500);
        while link.is_stalled() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!link.is_stalled());

        let r3 = link.call_sync(Duration::from_millis(100), |seq, tx| work_tx.send((seq, tx)).is_ok());
        assert_eq!(r3, Ok(2));

        drop(work_tx);
        let _ = handle.join();
    }

    #[test]
    fn 재설치_실패면_훅_생존_거짓() {
        let dead = StdAtomicBool::new(false);
        assert!(hook_alive(false, dead.load(StdOrdering::Acquire)));
        let ok = try_reinstall_hook(&dead, || false);
        assert!(!ok);
        assert!(!hook_alive(false, dead.load(StdOrdering::Acquire)));
    }

    #[test]
    fn 분수_주사율_30hz와_24hz_및_스왑체인_대기_예산() {
        let p30 = refresh_period_from_rational(30, 1).expect("30 Hz");
        assert!((p30.as_nanos() as i64 - 33_333_333).abs() <= 2);
        let p24 = refresh_period_from_rational(24, 1).expect("24 Hz");
        assert!((p24.as_nanos() as i64 - 41_666_667).abs() <= 2);
        let p_low = refresh_period_from_rational(10, 1).expect("clamped 24 Hz");
        assert_eq!(p_low, Duration::from_nanos(41_666_667));
        assert_eq!(refresh_period_from_hz(30), Duration::from_nanos(33_333_333));

        assert!(swapchain_wait_budget_ms(p30) > 33, "30 Hz 스왑체인 대기는 33 ms 초과여야 한다");
        assert_eq!(swapchain_wait_budget_ms(Duration::from_nanos(16_666_667)), 34);
    }

    #[test]
    fn refresh_cache는_디스플레이_세대에서만_재조회() {
        let cache = RefreshCache::new();
        let m1 = PhysRect::new(0, 0, 1920, 1080);
        let m2 = PhysRect::new(1920, 0, 2560, 1440);
        let mut calls = 0usize;

        for _ in 0..5 {
            let t = cache.get_or_query(m1, |_| {
                calls += 1;
                RefreshTiming {
                    period: Duration::from_nanos(16_666_667),
                    source: RefreshSource::DevMode { hz: 60 },
                }
            });
            assert_eq!(t.period, Duration::from_nanos(16_666_667));
        }
        assert_eq!(calls, 1, "같은 모니터 반복 조회는 캐시를 써야 한다");

        let t2 = cache.get_or_query(m2, |_| {
            calls += 1;
            RefreshTiming {
                period: Duration::from_nanos(6_944_444),
                source: RefreshSource::DevMode { hz: 144 },
            }
        });
        assert_eq!(t2.period, Duration::from_nanos(6_944_444));
        assert_eq!(calls, 2);

        cache.invalidate();
        let t3 = cache.get_or_query(m1, |_| {
            calls += 1;
            RefreshTiming {
                period: Duration::from_nanos(8_333_333),
                source: RefreshSource::DevMode { hz: 120 },
            }
        });
        assert_eq!(t3.period, Duration::from_nanos(8_333_333));
        assert_eq!(calls, 3);
    }

    #[test]
    fn refresh_cache_조회중_무효화되면_낡은값을_캐시하지_않는다() {
        let cache = RefreshCache::new();
        let m = PhysRect::new(0, 0, 1920, 1080);
        let mut calls = 0usize;

        let t1 = cache.get_or_query(m, |_| {
            calls += 1;
            // 조회 도중 디스플레이 변경 무효화 발생
            cache.invalidate();
            RefreshTiming {
                period: Duration::from_nanos(16_666_667),
                source: RefreshSource::DevMode { hz: 60 },
            }
        });
        assert_eq!(t1.source, RefreshSource::DevMode { hz: 60 });
        assert_eq!(calls, 1);

        let t2 = cache.get_or_query(m, |_| {
            calls += 1;
            RefreshTiming {
                period: Duration::from_nanos(8_333_333),
                source: RefreshSource::DevMode { hz: 120 },
            }
        });
        assert_eq!(t2.source, RefreshSource::DevMode { hz: 120 });
        assert_eq!(calls, 2, "조회 중 무효화된 값은 저장하지 않고 다시 조회해야 한다");

        let t3 = cache.get_or_query(m, |_| {
            calls += 1;
            RefreshTiming {
                period: Duration::from_nanos(4_166_667),
                source: RefreshSource::DevMode { hz: 240 },
            }
        });
        assert_eq!(t3.source, RefreshSource::DevMode { hz: 120 });
        assert_eq!(calls, 2);
    }

    #[test]
    fn 제외_창_등록부는_무효한_항목을_제거한다() {
        let reg = ExcludedWindowRegistry::new();
        reg.record(101, true);
        reg.record(102, true);
        reg.record(103, true);
        reg.record(102, false);
        assert_eq!(reg.len(), 2);

        let active = reg.snapshot_verified(|h| h == 101);
        assert_eq!(active, vec![101]);
        assert_eq!(reg.len(), 1, "파괴된 창은 검증 중 등록부에서 정리되어야 한다");
    }
    #[test]
    fn 이전_완료가_시간초과된_다음_명령을_풀지_않는다() {
        let link = CmdLinkState::new();
        let earlier = link.next_seq();
        let mut held = None;
        assert_eq!(
            link.call_sync(Duration::ZERO, |_, tx| {
                held = Some(tx);
                true
            }),
            Err::<(), _>(CmdLinkError::Timeout)
        );
        link.mark_done(earlier);
        assert!(link.is_stalled());
    }

    #[test]
    fn 완료가_시간초과_기록보다_앞서도_연결은_복구된다() {
        let link = CmdLinkState::new();
        let mut held = None;
        assert_eq!(
            link.call_sync(Duration::ZERO, |seq, tx| {
                link.mark_done(seq);
                held = Some(tx);
                true
            }),
            Err::<(), _>(CmdLinkError::Timeout)
        );
        assert!(!link.is_stalled());
    }

    #[test]
    fn 회귀_숨김_응답이_늦으면_해당_명령과_두_프레임을_확인한다() {
        let link = CmdLinkState::new();
        let show = link.next_seq();
        let hide = link.next_seq();
        let waits = std::cell::Cell::new(0);
        let waited = || waits.set(waits.get() + 1);
        link.mark_done(show);
        assert!(!settled_after_hide_timeout(link.done_seq(), hide, || true, waited));
        link.mark_done(hide);
        assert!(!settled_after_hide_timeout(link.done_seq(), hide, || false, waited));
        assert_eq!(waits.get(), 0);
        assert!(settled_after_hide_timeout(link.done_seq(), hide, || true, waited));
        assert_eq!(waits.get(), 1);
    }

    #[test]
    fn 확대회귀_훅_재설치가_판서_전환을_취소하지_않는다() {
        let cursor = PhysPoint { x: 1, y: 1 };
        let mut m = MouseHookMachine::new(PhysRect::new(0, 0, 10, 10));
        m.step_at(MouseHookInput::LeftDown { cursor }, 1, false, 10);
        m.reset_transient();
        let wheel = MouseHookInput::Wheel { cursor, delta: 120, shift: false };
        assert_eq!(m.step_at(wheel, 1, false, 20), (true, None));
        assert_eq!(m.step_at(wheel, 1, false, 10 + TRANSITION_TIMEOUT_MS).1,
            Some(ZoomHookEvent::TransitionTimedOut { session: 1 }));
    }

    #[test]
    fn 회귀_재설치_뒤_첫_동일_버튼_사건으로_짝을_판정한다() {
        let inside = PhysPoint { x: 1, y: 1 };
        let outside = PhysPoint { x: -1, y: -1 };
        for draining in [false, true] {
            let mut machine = MouseHookMachine::new(PhysRect::new(0, 0, 100, 100));
            assert!(machine.step(MouseHookInput::LeftDown { cursor: inside }, 1, false).0);
            assert!(machine.step(MouseHookInput::RightDown { cursor: inside }, 1, false).0);
            machine.reset_transient();
            assert!(!machine.step(MouseHookInput::RightDown { cursor: outside }, 1, draining).0);
            assert!(machine.step(MouseHookInput::LeftUp, 1, draining).0);
            assert!(!machine.step(MouseHookInput::RightUp, 1, draining).0);
            assert!(!machine.step(MouseHookInput::LeftUp, 1, draining).0);
        }
    }

    #[test]
    fn 재설치_뒤에도_삼킨_버튼의_짝을_처리한다() {
        let mut machine = MouseHookMachine::new(PhysRect::new(0, 0, 100, 100));
        assert!(
            machine
                .step(
                    MouseHookInput::RightDown {
                        cursor: PhysPoint { x: 1, y: 1 }
                    },
                    1,
                    false
                )
                .0
        );
        machine.reset_transient();
        assert!(machine.step(MouseHookInput::RightUp, 1, false).0);
        assert!(!machine.step(MouseHookInput::RightUp, 1, false).0);
    }

    #[test]
    fn 훅이_끊긴_동안_놓은_버튼은_다음_up을_통과시킨다() {
        let mut machine = MouseHookMachine::new(PhysRect::new(0, 0, 100, 100));
        let right = MouseHookInput::RightDown {
            cursor: PhysPoint { x: 1, y: 1 },
        };
        assert!(machine.step(right, 1, false).0);
        machine.reset_transient();
        assert!(!machine.step(MouseHookInput::RightDown { cursor: PhysPoint { x: -1, y: -1 } }, 2, false).0);
        assert!(!machine.step(MouseHookInput::RightUp, 2, false).0);
    }

    #[test]
    fn 검사_도중_재등록된_창은_다음_조회에_남는다() {
        let reg = ExcludedWindowRegistry::new();
        reg.record(101, true);
        assert!(reg
            .snapshot_verified(|h| {
                reg.record(h, false);
                reg.record(h, true);
                false
            })
            .is_empty());
        assert_eq!(reg.snapshot_verified(|_| true), vec![101]);
    }

    #[test]
    fn 일반_메시지는_프레임_마감을_당기지_않는다() {
        let remaining = Duration::from_millis(30);
        assert_eq!(frame_wait_action(remaining, false, true), FrameWaitAction::Dispatch);
        assert_eq!(frame_wait_action(remaining, false, false), FrameWaitAction::Wait);
        assert_eq!(frame_wait_action(Duration::ZERO, false, true), FrameWaitAction::Frame);
        assert_eq!(frame_wait_action(remaining, true, true), FrameWaitAction::Control);
    }

    #[test]
    fn 만료된_표시와_동결은_실행되지_않고_진행중인_표시는_숨긴다() {
        let link = CmdLinkState::new();
        let mut queued = None;
        let mut hide_queued = false;
        let res = link.call_visual(
            Duration::ZERO,
            |generation, reply| {
                queued = Some((generation, reply));
                true
            },
            || hide_queued = true,
        );
        assert_eq!(res, Err::<(), _>(CmdLinkError::Timeout));
        let (generation, _reply) = queued.unwrap();
        let mut applied = false;
        let result = link.apply_visual(generation, || {
            applied = true;
            Ok(())
        });
        assert!(result.is_err() && !applied);
        assert!(hide_queued);
    }

}
