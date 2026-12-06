//! 실시간 확대 중 휠·Esc 가로채기(M13, R-ZOOM-2): `CGEventTap`(손쉬운 사용 필요).
//! 확대 모니터 안에서 Shift 없이 굴리면 먹고 배율로 넘긴다. Shift+휠·모니터 밖은 아래 앱으로 그대로.
//! 마우스 휠(줄 단위)은 한 줄 = 한 칸(격자), 트랙패드(연속)는 40 pt = 한 칸의 소수배(연속 배율).
//! 부호는 서비스 규약(`ZoomInput::Wheel`): 위로 굴림(사건 값 +) = 음수 = 더 확대.
//! 보조 키 없는 Esc도 먹고 끝내기로 넘긴다 — 전역 단축키(Esc)가 다른 앱과 겹쳐 등록되지 않았을 때의 대비.
//! 탭은 전용 스레드의 실행 고리에서 돈다(메인 스레드가 바빠도 휠이 늦지 않게). 권한이 없으면 만들지 못하고 None.

use crate::coords::Space;
use ink_domain::geometry::{PhysPoint, PhysRect};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

type CFTypeRef = *const c_void;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PreparedScrollTarget {
    window_handle: u64,
    cursor: PhysPoint,
}

static SCROLL_TARGET: Mutex<Option<PreparedScrollTarget>> = Mutex::new(None);

fn find_scroll_target_window(
    windows: &[ink_domain::snapshot::RawWindow],
    cursor: PhysPoint,
    own_pid: u32,
) -> Result<u64, String> {
    let hit = windows.iter().find(|w| {
        // 우리 앱의 떠 있는 패널(모드 섬 등)이나 완전 투명 창은 건너뛰어 아래 대상 창을 찾는다.
        if w.pid == own_pid && w.topmost {
            return false;
        }
        if w.layered_alpha == Some(0) {
            return false;
        }
        w.rect.contains(cursor)
    });
    match hit {
        None => Err("no window under the pointer".into()),
        Some(w) if w.pid == own_pid => Err("scroll target is our own window".into()),
        Some(w) => Ok(w.handle),
    }
}

fn verify_scroll_target_at(
    prepared: Option<PreparedScrollTarget>,
    expected_cursor: PhysPoint,
    slop: u32,
    current_cursor: PhysPoint,
    current_window: Result<u64, String>,
) -> Result<bool, String> {
    let Some(target) = prepared else {
        return Err("scroll target was not prepared".into());
    };
    let moved_expected = current_cursor.x.abs_diff(expected_cursor.x) > slop
        || current_cursor.y.abs_diff(expected_cursor.y) > slop;
    let moved_prepared = current_cursor.x.abs_diff(target.cursor.x) > slop
        || current_cursor.y.abs_diff(target.cursor.y) > slop;
    if moved_expected || moved_prepared {
        return Ok(false);
    }
    let handle = current_window?;
    if handle != target.window_handle {
        return Err("scroll target changed".into());
    }
    Ok(true)
}

/// 스크롤 캡처 준비: 입력 보내기 권한(손쉬운 사용)과 포인터 아래 창이 우리 앱 창이 아닌지 확인하고 대상과 좌표를 기록한다.
pub(crate) fn prepare_scroll_target_at(expected_cursor: PhysPoint, slop: u32) -> Result<(), String> {
    *SCROLL_TARGET.lock().unwrap_or_else(|e| e.into_inner()) = None;
    if !objc2_core_graphics::CGPreflightPostEventAccess() {
        return Err(format!(
            "{}: posting scroll events needs accessibility",
            ink_app::NO_ACCESSIBILITY_PERMISSION
        ));
    }
    let space = crate::space();
    let cursor = crate::display::cursor(&space);
    if cursor.x.abs_diff(expected_cursor.x) > slop || cursor.y.abs_diff(expected_cursor.y) > slop {
        return Err("pointer moved before scroll prepare".into());
    }
    let windows = crate::windows::top_windows(&space);
    let handle = find_scroll_target_window(&windows, cursor, std::process::id())?;
    *SCROLL_TARGET.lock().unwrap_or_else(|e| e.into_inner()) = Some(PreparedScrollTarget {
        window_handle: handle,
        cursor,
    });
    Ok(())
}

/// 스크롤 캡처 준비: 현재 커서 위치 기준으로 대상을 확인·기록한다(`scroll_probe` 등 직접 호출용).
pub(crate) fn prepare_scroll_target() -> Result<(), String> {
    let space = crate::space();
    let cursor = crate::display::cursor(&space);
    prepare_scroll_target_at(cursor, u32::MAX)
}

/// 맥 스크롤 캡처 휠 한 칸 크기(포인트).
pub(crate) const SCROLL_STEP_PT: i32 = 72;

/// 대상 모니터 배율에 따른 예상 스크롤 이동량(물리 px).
pub(crate) fn scroll_step_px(monitor: &ink_domain::geometry::Monitor) -> Option<u32> {
    (monitor.scale.is_finite() && monitor.scale > 0.0)
        .then(|| (f64::from(SCROLL_STEP_PT) * monitor.scale).round() as u32)
}

fn resolve_scroll_target_sample(
    prepared: Option<PreparedScrollTarget>,
    expected_cursor: PhysPoint,
    slop: u32,
    space: &Space,
    mut read_cursor_pt: impl FnMut() -> (f64, f64),
    find_window: impl FnOnce(PhysPoint) -> Result<u64, String>,
) -> Result<Option<(f64, f64)>, String> {
    let pt = read_cursor_pt();
    let cur_phys = space.to_phys(pt.0, pt.1);
    let cur_win = find_window(cur_phys);
    if !verify_scroll_target_at(prepared, expected_cursor, slop, cur_phys, cur_win)? {
        return Ok(None);
    }
    Ok(Some(pt))
}

/// 준비 당시 대상과 기대 포인터 좌표를 직전에 다시 대조하고, 일치할 때만 아래로 72 pt 스크롤 사건을 보낸다.
pub(crate) fn scroll_down_at(expected_cursor: PhysPoint, slop: u32) -> Result<bool, String> {
    use objc2_core_foundation::CGPoint;
    use objc2_core_graphics::{
        CGEvent, CGEventFlags, CGEventTapLocation, CGPreflightPostEventAccess, CGScrollEventUnit,
    };

    if !CGPreflightPostEventAccess() {
        return Err(format!(
            "{}: posting scroll events needs accessibility",
            ink_app::NO_ACCESSIBILITY_PERMISSION
        ));
    }
    if crate::display::any_modifier_down() {
        return Ok(false);
    }
    let prepared = *SCROLL_TARGET.lock().unwrap_or_else(|e| e.into_inner());
    let space = crate::space();
    let own_pid = std::process::id();
    let Some((x, y)) = resolve_scroll_target_sample(
        prepared,
        expected_cursor,
        slop,
        &space,
        || crate::display::cursor_pt_with_primary_height(space.primary_height),
        |cur_phys| find_scroll_target_window(&crate::windows::top_windows(&space), cur_phys, own_pid),
    )?
    else {
        return Ok(false);
    };
    let event =
        CGEvent::new_scroll_wheel_event2(None, CGScrollEventUnit::Pixel, 1, -SCROLL_STEP_PT, 0, 0)
            .ok_or_else(|| "could not create scroll event".to_string())?;
    // CapsLock 등 잔여 플래그가 섞여 줌/가로 스크롤로 오인되지 않도록 플래그를 비운다.
    CGEvent::set_flags(Some(&event), CGEventFlags(0));
    CGEvent::set_location(Some(&event), CGPoint { x, y });
    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
    Ok(true)
}

/// 커서 위치에 아래로 72 pt 스크롤 사건을 보낸다(`scroll_probe` 등 직접 호출용).
pub(crate) fn scroll_down() -> Result<bool, String> {
    let prepared = *SCROLL_TARGET.lock().unwrap_or_else(|e| e.into_inner());
    let expected = prepared.map_or_else(|| crate::display::cursor(&crate::space()), |t| t.cursor);
    scroll_down_at(expected, 3)
}

type Callback = Arc<dyn Fn(TapEvent) + Send + Sync>;

/// 탭이 넘기는 것.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TapEvent {
    /// 마우스 휠 칸(음수 = 위 = 더 확대)
    Notches {
        dy: i32,
        session: u64,
        cursor: PhysPoint,
    },
    /// 트랙패드 연속 스크롤(칸의 소수배, 부호 같음)
    Scroll {
        notches: f64,
        session: u64,
        cursor: PhysPoint,
    },
    /// 좌클릭 고정
    Lock { session: u64, cursor: PhysPoint },
    /// 우클릭 해제
    Unlock { session: u64, cursor: PhysPoint },
    /// 보조 키 없는 Esc
    Escape { session: u64 },
    /// 전환 안전망(5s) 만료 통지(A-02)
    TransitionTimedOut { session: u64 },
}

/// 트랙패드 연속 스크롤에서 한 칸으로 볼 포인트(판서 휠 문턱과 같음).
const POINTS_PER_NOTCH: f64 = 40.0;
const LEFT_MOUSE_DOWN: u32 = 1;
const LEFT_MOUSE_UP: u32 = 2;
const RIGHT_MOUSE_DOWN: u32 = 3;
const RIGHT_MOUSE_UP: u32 = 4;
const KEY_DOWN: u32 = 10;
const SCROLL_WHEEL: u32 = 22;
const FIELD_KEYCODE: u32 = 9;
const KEY_ESCAPE: i64 = 53;
/// Shift·Control·Option·Command
const FLAG_MODIFIERS: u64 = 0x0002_0000 | 0x0004_0000 | 0x0008_0000 | 0x0010_0000;
const TAP_DISABLED_BY_TIMEOUT: u32 = 0xFFFF_FFFE;
const TAP_DISABLED_BY_USER: u32 = 0xFFFF_FFFF;
const FIELD_DELTA_AXIS1: u32 = 11;
const FIELD_POINT_DELTA_AXIS1: u32 = 96;
const FIELD_IS_CONTINUOUS: u32 = 88;
const FLAG_SHIFT: u64 = 0x0002_0000;

#[repr(C)]
#[derive(Clone, Copy)]
struct CGPoint {
    x: f64,
    y: f64,
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventTapCreate(
        tap: u32,
        place: u32,
        options: u32,
        mask: u64,
        callback: extern "C" fn(CFTypeRef, u32, CFTypeRef, *mut c_void) -> CFTypeRef,
        user: *mut c_void,
    ) -> CFTypeRef;
    fn CGEventTapEnable(tap: CFTypeRef, enable: bool);
    fn CGEventTapIsEnabled(tap: CFTypeRef) -> bool;
    fn CGEventGetIntegerValueField(event: CFTypeRef, field: u32) -> i64;
    fn CGEventGetFlags(event: CFTypeRef) -> u64;
    fn CGEventGetLocation(event: CFTypeRef) -> CGPoint;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFRunLoopCommonModes: CFTypeRef;
    static kCFRunLoopDefaultMode: CFTypeRef;
    fn CFMachPortCreateRunLoopSource(alloc: CFTypeRef, port: CFTypeRef, order: isize) -> CFTypeRef;
    fn CFMachPortInvalidate(port: CFTypeRef);
    fn CFRunLoopGetCurrent() -> CFTypeRef;
    fn CFRunLoopAddSource(rl: CFTypeRef, source: CFTypeRef, mode: CFTypeRef);
    fn CFRunLoopRunInMode(mode: CFTypeRef, seconds: f64, return_after_source_handled: u8) -> i32;
    fn CFRunLoopStop(rl: CFTypeRef);
    fn CFRunLoopWakeUp(rl: CFTypeRef);
    fn CFRunLoopSourceInvalidate(source: CFTypeRef);
    fn CFRetain(cf: CFTypeRef) -> CFTypeRef;
    fn CFRelease(cf: CFTypeRef);
}

/// `Transitioning` 최후 안전 워치독 상한(A-02: 느린 웹뷰 표시 허용 + 시스템 입력 잠금 최후 안전망 5 s).
pub const TRANSITION_TIMEOUT_MS: u64 = 5000;
pub const RIGHT_DEBOUNCE_MS: u64 = 220;
const START_WAIT_MS: u64 = 300;
const DRAIN_WAIT_MS: u64 = 100;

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
    fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Transitioning,
            2 => Self::Paused,
            _ => Self::Active,
        }
    }
}

/// 맥 클릭/휠/Esc 결정 상태 기계(3-State `Active` / `Transitioning` / `Paused`).
pub struct TapMachine {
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
}

impl TapMachine {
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
        }
    }

    pub fn mode(&self) -> HookMode {
        self.mode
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
        // `swallow_left_up` 유지(500 ms 홀드 LeftUp 흡수용).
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
        // DZ-04: TapMachine이 삼킨 RightDown이 살아 있지 않다면 RightUp을 억지로 삼키지 않는다(짝 불변식).
        self.right_debounce_until_ms = until_ms;
    }

    /// `TAP_DISABLED_BY_*` 재활성 시 과도 버튼·전환 상태를 초기화한다(`NEW-17`).
    pub fn reset_transient(&mut self) {
        self.swallow_left_up = false;
        self.swallow_right_up = false;
        self.right_debounce_until_ms = 0;
        self.cancel_transition();
    }

    fn effective_mode(&mut self, now_ms: u64) -> (HookMode, bool) {
        let mut timed_out = false;
        if self.mode == HookMode::Transitioning {
            if let Some(since) = self.transition_since_ms {
                if self.epoch == self.transition_epoch
                    && now_ms.saturating_sub(since) >= TRANSITION_TIMEOUT_MS
                {
                    // A-02: 최후 안전망 — 동일 에폭 5000ms 경과 시 Active 복구 + swallow 정리.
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

    pub fn poll_transition_timeout(&mut self, now_ms: u64, session: u64) -> Option<TapEvent> {
        self.effective_mode(now_ms)
            .1
            .then_some(TapEvent::TransitionTimedOut { session })
    }

    fn eat_right_down(&mut self) -> (bool, Option<TapEvent>) {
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

    pub fn should_intercept_key(&mut self, draining: bool, now_ms: u64) -> bool {
        let (mode, timed_out) = self.effective_mode(now_ms);
        !draining && !timed_out && mode == HookMode::Active
    }

    /// 반환: `(이벤트를 삼킬지, 휠 이벤트를 발행할지)`.
    pub fn should_intercept_scroll(
        &mut self,
        cursor: PhysPoint,
        shift: bool,
        draining: bool,
        now_ms: u64,
    ) -> (bool, bool) {
        if draining || shift || !self.monitor.contains(cursor) {
            return (false, false);
        }
        let (mode, timed_out) = self.effective_mode(now_ms);
        if timed_out {
            return (false, false);
        }
        match mode {
            HookMode::Active => (true, true),
            HookMode::Transitioning => (true, false),
            HookMode::Paused => (false, false),
        }
    }

    pub fn on_button(
        &mut self,
        kind: u32,
        cursor: PhysPoint,
        session: u64,
        draining: bool,
    ) -> (bool, Option<TapEvent>) {
        self.on_button_at(kind, cursor, session, draining, 0)
    }

    pub fn on_button_at(
        &mut self,
        kind: u32,
        cursor: PhysPoint,
        session: u64,
        draining: bool,
        now_ms: u64,
    ) -> (bool, Option<TapEvent>) {
        if draining {
            return match kind {
                LEFT_MOUSE_UP if std::mem::take(&mut self.swallow_left_up) => (true, None),
                RIGHT_MOUSE_UP => (self.take_right_up(), None),
                _ => (false, None),
            };
        }

        let (mode, timed_out) = self.effective_mode(now_ms);
        if timed_out {
            return (false, Some(TapEvent::TransitionTimedOut { session }));
        }

        match mode {
            HookMode::Transitioning => match kind {
                LEFT_MOUSE_DOWN => {
                    if self.monitor.contains(cursor) {
                        self.swallow_left_up = true;
                        (true, None)
                    } else {
                        (false, None)
                    }
                }
                LEFT_MOUSE_UP => (std::mem::take(&mut self.swallow_left_up), None),
                RIGHT_MOUSE_DOWN => {
                    if self.monitor.contains(cursor) {
                        self.eat_right_down()
                    } else {
                        (false, None)
                    }
                }
                RIGHT_MOUSE_UP => (self.take_right_up(), None),
                _ => (false, None),
            },
            HookMode::Paused => match kind {
                LEFT_MOUSE_DOWN => {
                    // A-02: Paused에서 새 좌클릭 Down이 들어오면 잔류 swallow_left_up 해제.
                    self.swallow_left_up = false;
                    (false, None)
                }
                LEFT_MOUSE_UP => (std::mem::take(&mut self.swallow_left_up), None),
                RIGHT_MOUSE_DOWN => {
                    self.swallow_right_up = false;
                    (false, None)
                }
                RIGHT_MOUSE_UP => (self.take_right_up(), None),
                _ => (false, None),
            },
            HookMode::Active => match kind {
                LEFT_MOUSE_DOWN => {
                    if !self.monitor.contains(cursor) {
                        return (false, None);
                    }
                    self.swallow_left_up = true;
                    self.epoch = self.epoch.wrapping_add(1);
                    self.mode = HookMode::Transitioning;
                    self.transition_since_ms = Some(now_ms);
                    self.transition_epoch = self.epoch;
                    (true, Some(TapEvent::Lock { session, cursor }))
                }
                LEFT_MOUSE_UP => (std::mem::take(&mut self.swallow_left_up), None),
                RIGHT_MOUSE_DOWN => {
                    if !self.monitor.contains(cursor) && now_ms >= self.right_debounce_until_ms {
                        return (false, None);
                    }
                    // LiveZoom에서는 우클릭 시 배경 앱 컨텍스트 메뉴만 차단한다(Unlock 미발행).
                    self.eat_right_down()
                }
                RIGHT_MOUSE_UP => (self.take_right_up(), None),
                _ => (false, None),
            },
        }
    }

    pub fn pending_ups_mask(&self) -> u8 {
        u8::from(self.swallow_left_up) | (u8::from(self.swallow_right_up) << 1)
    }

    #[cfg(test)]
    pub fn swallowed_right_counts(&self) -> (u64, u64) {
        (
            self.swallowed_right_down_count,
            self.swallowed_right_up_count,
        )
    }
}

struct Ctx {
    cb: Callback,
    machine: TapMachine,
    space: Space,
    session: Arc<AtomicU64>,
    enabled: Arc<AtomicBool>,
    draining: Arc<AtomicBool>,
    pending_ups: Arc<AtomicU8>,
    mode: Arc<AtomicU8>,
    host_epoch: Arc<AtomicU64>,
    last_epoch: u64,
    transition_at: Arc<AtomicU64>,
    arm_right_up: Arc<AtomicBool>,
    right_debounce_until: Arc<AtomicU64>,
    tap: CFTypeRef,
}

impl Ctx {
    fn sync_host_state(&mut self) {
        let epoch = self.host_epoch.load(Ordering::Acquire);
        if epoch == self.last_epoch {
            return;
        }
        self.last_epoch = epoch;
        if self.arm_right_up.swap(false, Ordering::SeqCst) {
            self.machine
                .arm_return_from_draw_until(self.right_debounce_until.load(Ordering::SeqCst));
        }
        match HookMode::from_u8(self.mode.load(Ordering::Acquire)) {
            HookMode::Active => {
                if self.machine.mode() == HookMode::Transitioning {
                    self.machine.cancel_transition();
                } else if self.machine.mode() != HookMode::Active {
                    self.machine.set_active();
                }
            }
            HookMode::Transitioning => {
                if self.machine.mode() == HookMode::Active {
                    self.machine
                        .set_transitioning(self.transition_at.load(Ordering::SeqCst));
                }
            }
            HookMode::Paused => self.machine.mark_draw_visible(),
        }
    }
}

/// 쥐고 있는 동안 탭이 돈다. 놓으면(Drop) 실행 고리를 멈추고 스레드가 끝난다.
pub struct WheelTap {
    run_loop: usize,
    stop_flag: Arc<AtomicBool>,
    enabled: Arc<AtomicBool>,
    draining: Arc<AtomicBool>,
    pending_ups: Arc<AtomicU8>,
    mode: Arc<AtomicU8>,
    host_epoch: Arc<AtomicU64>,
    transition_at: Arc<AtomicU64>,
    arm_right_up: Arc<AtomicBool>,
    right_debounce_until: Arc<AtomicU64>,
    thread: Option<JoinHandle<()>>,
}

impl WheelTap {
    pub fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::SeqCst)
    }

    pub fn set_transitioning(&self) {
        self.transition_at.store(monotonic_ms(), Ordering::SeqCst);
        self.mode
            .store(HookMode::Transitioning as u8, Ordering::SeqCst);
        self.host_epoch.fetch_add(1, Ordering::Release);
    }

    pub fn cancel_transition(&self) {
        if self.mode.load(Ordering::Acquire) != HookMode::Paused as u8 {
            self.mode.store(HookMode::Active as u8, Ordering::SeqCst);
            self.host_epoch.fetch_add(1, Ordering::Release);
        }
    }

    pub fn mark_draw_visible(&self) {
        self.mode.store(HookMode::Paused as u8, Ordering::SeqCst);
        self.host_epoch.fetch_add(1, Ordering::Release);
    }

    pub fn arm_return_from_draw(&self) {
        let until = monotonic_ms().saturating_add(RIGHT_DEBOUNCE_MS);
        self.right_debounce_until.store(until, Ordering::SeqCst);
        self.arm_right_up.store(true, Ordering::SeqCst);
        self.mode.store(HookMode::Active as u8, Ordering::SeqCst);
        self.host_epoch.fetch_add(1, Ordering::Release);
    }
}

extern "C" fn tap_cb(
    _proxy: CFTypeRef,
    kind: u32,
    event: CFTypeRef,
    user: *mut c_void,
) -> CFTypeRef {
    ffi_guard!("wheel_tap_cb", event, {
        if user.is_null() {
            return event;
        }
        // SAFETY: user는 이 탭의 스레드가 쥔 Ctx(탭이 사는 동안 유효), 이 콜백은 그 스레드에서만 불린다.
        let ctx = unsafe { &mut *(user as *mut Ctx) };
        if kind == TAP_DISABLED_BY_TIMEOUT || kind == TAP_DISABLED_BY_USER {
            // NEW-17 + DZ-16: 탭 재활성화 직전 과도 버튼/전환 상태를 지우고 실제 활성 여부를 기록한다.
            ctx.machine.reset_transient();
            ctx.pending_ups
                .store(ctx.machine.pending_ups_mask(), Ordering::SeqCst);
            // SAFETY: 살아 있는 탭을 다시 켜고 실제 활성 상태를 읽는다.
            let alive = unsafe {
                CGEventTapEnable(ctx.tap, true);
                CGEventTapIsEnabled(ctx.tap)
            };
            ctx.enabled.store(alive, Ordering::SeqCst);
            return event;
        }
        let now_ms = monotonic_ms();
        ctx.sync_host_state();
        let draining = ctx.draining.load(Ordering::SeqCst);
        let session = ctx.session.load(Ordering::SeqCst);
        if !draining {
            if let Some(ev) = ctx.machine.poll_transition_timeout(now_ms, session) {
                ctx.pending_ups
                    .store(ctx.machine.pending_ups_mask(), Ordering::SeqCst);
                (ctx.cb)(ev);
                return event;
            }
        }
        if kind == KEY_DOWN {
            if !ctx.machine.should_intercept_key(draining, now_ms) {
                return event;
            }
            // SAFETY: 살아 있는 사건의 값 읽기.
            let (code, flags) = unsafe {
                (
                    CGEventGetIntegerValueField(event, FIELD_KEYCODE),
                    CGEventGetFlags(event),
                )
            };
            if code == KEY_ESCAPE && flags & FLAG_MODIFIERS == 0 {
                (ctx.cb)(TapEvent::Escape { session });
                return std::ptr::null();
            }
            return event;
        }
        if matches!(
            kind,
            LEFT_MOUSE_DOWN | LEFT_MOUSE_UP | RIGHT_MOUSE_DOWN | RIGHT_MOUSE_UP
        ) {
            // SAFETY: 살아 있는 사건의 위치 읽기.
            let at = unsafe { CGEventGetLocation(event) };
            let cursor = ctx.space.to_phys(at.x, at.y);
            let (eat, maybe_ev) = ctx
                .machine
                .on_button_at(kind, cursor, session, draining, now_ms);
            ctx.pending_ups
                .store(ctx.machine.pending_ups_mask(), Ordering::SeqCst);
            if let Some(ev) = maybe_ev {
                (ctx.cb)(ev);
            }
            return if eat { std::ptr::null() } else { event };
        }
        if kind != SCROLL_WHEEL {
            return event;
        }
        // SAFETY: 살아 있는 사건의 값 읽기.
        let (shift, at, continuous, lines, points) = unsafe {
            (
                CGEventGetFlags(event) & FLAG_SHIFT != 0,
                CGEventGetLocation(event),
                CGEventGetIntegerValueField(event, FIELD_IS_CONTINUOUS) != 0,
                CGEventGetIntegerValueField(event, FIELD_DELTA_AXIS1),
                CGEventGetIntegerValueField(event, FIELD_POINT_DELTA_AXIS1),
            )
        };
        let cursor = ctx.space.to_phys(at.x, at.y);
        let (eat, emit_ev) = ctx
            .machine
            .should_intercept_scroll(cursor, shift, draining, now_ms);
        if !eat {
            return event;
        }
        if emit_ev {
            let session = ctx.session.load(Ordering::SeqCst);
            if let Some(ev) = to_event(continuous, lines, points, session, cursor) {
                (ctx.cb)(ev);
            }
        }
        // 먹는다 — 아래 앱은 이 휠을 받지 않는다(0 값 사건 = 관성 끝 등도 함께)
        std::ptr::null()
    })
}

/// 스크롤 사건 값 → 서비스 입력(위 = 음수). 움직임이 없으면 None.
pub fn to_event(
    continuous: bool,
    lines: i64,
    points: i64,
    session: u64,
    cursor: PhysPoint,
) -> Option<TapEvent> {
    if continuous {
        (points != 0).then(|| TapEvent::Scroll {
            notches: -(points as f64) / POINTS_PER_NOTCH,
            session,
            cursor,
        })
    } else {
        (lines != 0).then(|| TapEvent::Notches {
            dy: -(lines.clamp(-100, 100) as i32),
            session,
            cursor,
        })
    }
}

/// 현재 스레드의 `CFRunLoop`을 `stop_flag`가 켜질 때까지 50 ms 단위로 돌린다(C2-03: stop-before-run 교착 방지).
unsafe fn run_loop_until_stopped(stop_flag: &AtomicBool) {
    while !stop_flag.load(Ordering::Acquire) {
        // SAFETY: `kCFRunLoopDefaultMode`는 정적 상수이며, 현재 스레드 런루프만 실행한다.
        // 1 = kCFRunLoopRunFinished: 탭 소스가 무효화돼 더 돌릴 것이 없다 → 공회전(CPU 100%) 대신 끝낸다
        if unsafe { CFRunLoopRunInMode(kCFRunLoopDefaultMode, 0.05, 0) } == 1 {
            break;
        }
    }
}

/// 보유한 `CFRunLoopRef`를 멈추고 깨운 뒤 참조를 해제한다.
unsafe fn stop_and_release_run_loop(rl: usize, stop_flag: &AtomicBool) {
    stop_flag.store(true, Ordering::Release);
    if rl != 0 {
        // SAFETY: start에서 CFRetain으로 소유권을 확보한 CFRunLoopRef.
        unsafe {
            CFRunLoopStop(rl as CFTypeRef);
            CFRunLoopWakeUp(rl as CFTypeRef);
            CFRelease(rl as CFTypeRef);
        }
    }
}

fn wait_tap_start<T, F>(
    rx: mpsc::Receiver<Option<T>>,
    timeout: Duration,
    stop_flag: &Arc<AtomicBool>,
    on_late_ready: F,
    thread: JoinHandle<()>,
) -> Option<(T, JoinHandle<()>)>
where
    T: Send + 'static,
    F: FnOnce(T, &Arc<AtomicBool>) + Send + 'static,
{
    match rx.recv_timeout(timeout) {
        Ok(Some(rl)) => Some((rl, thread)),
        Ok(None) | Err(mpsc::RecvTimeoutError::Disconnected) => {
            let _ = thread.join();
            None
        }
        Err(mpsc::RecvTimeoutError::Timeout) => {
            log::warn!(
                "zoom wheel tap start timed out ({}ms); reclaiming thread in background and continuing without tap",
                timeout.as_millis()
            );
            stop_flag.store(true, Ordering::Release);
            let mut on_late_ready = Some(on_late_ready);
            if let Some(rl) = rx.try_recv().ok().flatten() {
                if let Some(f) = on_late_ready.take() {
                    f(rl, stop_flag);
                }
            }
            let stop_bg = stop_flag.clone();
            if let Err(e) = std::thread::Builder::new()
                .name("ink-tap-reap".into())
                .spawn(move || {
                    let _ = thread.join();
                    if let Some(rl) = rx.try_recv().ok().flatten() {
                        if let Some(f) = on_late_ready.take() {
                            f(rl, &stop_bg);
                        }
                    }
                })
            {
                log::warn!("zoom wheel tap reaper spawn failed ({e}); detaching timed-out thread");
            }
            None
        }
    }
}

/// 확대 모니터 `monitor`(물리 px)에서 휠·좌우 클릭·Esc를 가로챈다. 권한이 없으면 None.
pub fn start(
    monitor: PhysRect,
    session: Arc<AtomicU64>,
    cb: impl Fn(TapEvent) + Send + Sync + 'static,
) -> Option<WheelTap> {
    let (tx, rx) = mpsc::channel::<Option<usize>>();
    let cb: Callback = Arc::new(cb);
    let stop_flag = Arc::new(AtomicBool::new(false));
    let stop_bg = stop_flag.clone();
    let enabled = Arc::new(AtomicBool::new(true));
    let enabled_bg = enabled.clone();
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
    let space = crate::space();
    let thread = std::thread::Builder::new()
        .name("ink-zoom-wheel".into())
        .spawn(move || {
            let ctx = Box::into_raw(Box::new(Ctx {
                cb,
                machine: TapMachine::new(monitor),
                space,
                session,
                enabled: enabled_bg,
                draining: draining_bg,
                pending_ups: pending_bg,
                mode: mode_bg,
                host_epoch: epoch_bg,
                last_epoch: 0,
                transition_at: transition_bg,
                arm_right_up: arm_bg,
                right_debounce_until: debounce_bg,
                tap: std::ptr::null(),
            }));
            let mouse_mask = (1u64 << SCROLL_WHEEL)
                | (1u64 << LEFT_MOUSE_DOWN)
                | (1u64 << LEFT_MOUSE_UP)
                | (1u64 << RIGHT_MOUSE_DOWN)
                | (1u64 << RIGHT_MOUSE_UP);
            // SAFETY: 세션 탭(1)·머리(0)·기본(0 = 고칠 수 있음). 콜백은 이 스레드 실행 고리에서 돈다.
            // 키 사건을 못 받게 막혀 있으면(입력 모니터링) 스크롤·클릭만이라도.
            let tap = unsafe {
                let both = CGEventTapCreate(
                    1,
                    0,
                    0,
                    mouse_mask | (1u64 << KEY_DOWN),
                    tap_cb,
                    ctx as *mut c_void,
                );
                if both.is_null() {
                    CGEventTapCreate(1, 0, 0, mouse_mask, tap_cb, ctx as *mut c_void)
                } else {
                    both
                }
            };
            if tap.is_null() {
                log::info!("zoom wheel tap unavailable (accessibility not granted?)");
                // SAFETY: 위에서 만든 Box를 되돌려 놓는다.
                drop(unsafe { Box::from_raw(ctx) });
                let _ = tx.send(None);
                return;
            }
            // SAFETY: 살아 있는 탭·실행 고리. 소스는 실행 고리가 쥔다.
            unsafe {
                (*ctx).tap = tap;
                let src = CFMachPortCreateRunLoopSource(std::ptr::null(), tap, 0);
                if src.is_null() {
                    log::warn!("zoom wheel tap source creation failed");
                    CFMachPortInvalidate(tap);
                    CFRelease(tap);
                    drop(Box::from_raw(ctx));
                    let _ = tx.send(None);
                    return;
                }
                let rl = CFRunLoopGetCurrent();
                CFRunLoopAddSource(rl, src, kCFRunLoopCommonModes);
                CGEventTapEnable(tap, true);
                let rl_retained = CFRetain(rl);
                if stop_bg.load(Ordering::Acquire) || tx.send(Some(rl_retained as usize)).is_err() {
                    CFRelease(rl_retained);
                } else {
                    run_loop_until_stopped(&stop_bg);
                }
                CGEventTapEnable(tap, false);
                CFRunLoopSourceInvalidate(src);
                CFMachPortInvalidate(tap);
                CFRelease(src);
                CFRelease(tap);
                drop(Box::from_raw(ctx));
            }
        })
        .ok()?;
    let (rl, thread) = wait_tap_start(
        rx,
        Duration::from_millis(START_WAIT_MS),
        &stop_flag,
        |rl, flag| {
            // SAFETY: 막 도착한 rl 소유권을 여기서 회수해 정지·해제한다.
            unsafe { stop_and_release_run_loop(rl, flag) };
        },
        thread,
    )?;
    Some(WheelTap {
        run_loop: rl,
        stop_flag,
        enabled,
        draining,
        pending_ups,
        mode,
        host_epoch,
        transition_at,
        arm_right_up,
        right_debounce_until,
        thread: Some(thread),
    })
}

impl Drop for WheelTap {
    fn drop(&mut self) {
        self.draining.store(true, Ordering::SeqCst);
        let rl = self.run_loop;
        self.run_loop = 0;
        let Some(t) = self.thread.take() else {
            // SAFETY: thread가 없으면 소유 중인 rl만 정리한다.
            unsafe { stop_and_release_run_loop(rl, &self.stop_flag) };
            return;
        };
        if self.pending_ups.load(Ordering::SeqCst) == 0 {
            // SAFETY: stop_flag 설정 + CFRunLoopStop + CFRunLoopWakeUp + CFRelease 후 join.
            unsafe { stop_and_release_run_loop(rl, &self.stop_flag) };
            let _ = t.join();
            return;
        }
        // 누른 채 종료 시 새 입력은 통과시키고 짝 mouse-up만 마저 삼킨 뒤 실행 고리를 멈춘다(DZ-04: 100ms 상한).
        let (pending, stop_flag) = (self.pending_ups.clone(), self.stop_flag.clone());
        let thread_slot = Arc::new(std::sync::Mutex::new(Some(t)));
        let thread_bg = thread_slot.clone();
        match std::thread::Builder::new()
            .name("ink-tap-drain".into())
            .spawn(move || {
                let deadline = Instant::now() + Duration::from_millis(DRAIN_WAIT_MS);
                while pending.load(Ordering::SeqCst) != 0 && Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(5));
                }
                // SAFETY: start에서 CFRetain으로 보유해 두었으므로 스레드 종료 여부와 무관하게 UAF가 나지 않는다.
                unsafe { stop_and_release_run_loop(rl, &stop_flag) };
                if let Some(handle) = thread_bg.lock().unwrap_or_else(|e| e.into_inner()).take() {
                    let _ = handle.join();
                }
            }) {
            Ok(_) => {}
            Err(e) => {
                // 드레인 스레드 생성 실패 시에도 이벤트 탭·스레드가 남지 않도록 즉시 동기 정지한다(C2-03).
                log::warn!("wheel tap drain spawn failed ({e}) — stopping synchronously");
                // SAFETY: 위와 같음.
                unsafe { stop_and_release_run_loop(rl, &self.stop_flag) };
                if let Some(handle) = thread_slot.lock().unwrap_or_else(|e| e.into_inner()).take() {
                    let _ = handle.join();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 위로_굴리면_음수_더_확대이고_트랙패드는_40포인트가_한_칸() {
        let p = PhysPoint { x: 100, y: 200 };
        assert_eq!(
            to_event(false, 1, 0, 7, p),
            Some(TapEvent::Notches {
                dy: -1,
                session: 7,
                cursor: p
            })
        );
        assert_eq!(
            to_event(false, -3, 0, 7, p),
            Some(TapEvent::Notches {
                dy: 3,
                session: 7,
                cursor: p
            })
        );
        assert_eq!(
            to_event(true, 0, 20, 7, p),
            Some(TapEvent::Scroll {
                notches: -0.5,
                session: 7,
                cursor: p
            })
        );
        assert_eq!(
            to_event(true, 0, -80, 7, p),
            Some(TapEvent::Scroll {
                notches: 2.0,
                session: 7,
                cursor: p
            })
        );
        assert_eq!(to_event(true, 0, 0, 7, p), None);
        assert_eq!(to_event(false, 0, 7, 7, p), None);
    }

    #[test]
    fn 맥_마우스_탭_3상태_전환_및_esc_통과() {
        let mut m = TapMachine::new(PhysRect::new(0, 0, 1920, 1080));
        let p = PhysPoint { x: 400, y: 300 };
        let out = PhysPoint { x: -100, y: 300 };
        assert_eq!(
            m.on_button_at(LEFT_MOUSE_UP, p, 3, false, 10),
            (false, None)
        );
        assert!(m.should_intercept_key(false, 10));
        assert_eq!(m.should_intercept_scroll(p, false, false, 10), (true, true));

        // Active 우클릭은 컨텍스트 메뉴 방지를 위해 흡수(Unlock 미발행)
        assert_eq!(
            m.on_button_at(RIGHT_MOUSE_DOWN, p, 3, false, 20),
            (true, None)
        );
        assert_eq!(
            m.on_button_at(RIGHT_MOUSE_UP, p, 3, false, 30),
            (true, None)
        );

        // Active 좌클릭 -> Lock + Transitioning, 고속 더블 좌클릭 흡수
        assert_eq!(
            m.on_button_at(LEFT_MOUSE_DOWN, p, 3, false, 100),
            (
                true,
                Some(TapEvent::Lock {
                    session: 3,
                    cursor: p
                })
            )
        );
        assert_eq!(m.mode(), HookMode::Transitioning);
        assert!(!m.should_intercept_key(false, 120));
        assert_eq!(
            m.should_intercept_scroll(p, false, false, 120),
            (true, false)
        );
        assert_eq!(
            m.on_button_at(LEFT_MOUSE_DOWN, p, 3, false, 150),
            (true, None)
        );
        assert_eq!(
            m.on_button_at(LEFT_MOUSE_UP, out, 3, false, 160),
            (true, None)
        );

        // Paused(ZoomDraw 중): S05(500 ms 홀드 LeftUp) 1회 흡수, 나머지 마우스·휠·Esc는 DrawOverlay로 통과
        m.arm_return_from_draw(200);
        assert_eq!(
            m.on_button_at(LEFT_MOUSE_DOWN, p, 4, false, 300),
            (
                true,
                Some(TapEvent::Lock {
                    session: 4,
                    cursor: p
                })
            )
        );
        m.mark_draw_visible();
        assert_eq!(m.mode(), HookMode::Paused);
        assert!(
            !m.should_intercept_key(false, 800),
            "ZoomDraw 중에는 Esc를 DrawOverlay로 통과"
        );
        assert_eq!(
            m.should_intercept_scroll(p, false, false, 800),
            (false, false)
        );
        assert_eq!(
            m.on_button_at(LEFT_MOUSE_UP, p, 4, false, 800),
            (true, None)
        );
        assert_eq!(
            m.on_button_at(LEFT_MOUSE_UP, p, 4, false, 810),
            (false, None)
        );
        assert_eq!(
            m.on_button_at(RIGHT_MOUSE_DOWN, p, 4, false, 820),
            (false, None)
        );

        // S08 복귀 무장 -> 미매칭 RightUp은 통과(짝 불변식) + 220ms 디바운스 내 RightDown은 흡수 및 그 RightUp 짝 흡수
        m.arm_return_from_draw(900);
        assert_eq!(m.mode(), HookMode::Active);
        assert!(m.should_intercept_key(false, 950));
        assert_eq!(
            m.on_button_at(RIGHT_MOUSE_UP, p, 5, false, 950),
            (false, None)
        );
        assert_eq!(
            m.on_button_at(RIGHT_MOUSE_DOWN, out, 5, false, 1050),
            (true, None)
        );
        assert_eq!(
            m.on_button_at(RIGHT_MOUSE_UP, out, 5, false, 1060),
            (true, None)
        );
        assert_eq!(
            m.on_button_at(RIGHT_MOUSE_DOWN, out, 5, false, 1130),
            (false, None)
        );

        // DZ-02 / A-02: 2500ms 콜드 판서 진입 중에도 Transitioning 유지, 5000ms+에폭 워치독으로 Active 복구 + TransitionTimedOut 통지
        assert!(m.on_button_at(LEFT_MOUSE_DOWN, p, 6, false, 2000).0);
        assert_eq!(m.mode(), HookMode::Transitioning);
        assert_eq!(
            m.should_intercept_scroll(p, false, false, 4500),
            (true, false)
        );
        assert_eq!(m.mode(), HookMode::Transitioning);
        assert_eq!(
            m.on_button_at(LEFT_MOUSE_DOWN, p, 6, false, 4500),
            (true, None)
        );
        assert_eq!(
            m.on_button_at(LEFT_MOUSE_UP, p, 6, false, 4510),
            (true, None)
        );
        assert_eq!(m.mode(), HookMode::Transitioning);
        // 5000ms 경과 시 Active(LiveZoom)로 최후 안전 복구 + TransitionTimedOut 발행
        assert_eq!(
            m.on_button_at(RIGHT_MOUSE_UP, p, 6, false, 7000),
            (false, Some(TapEvent::TransitionTimedOut { session: 6 }))
        );
        assert_eq!(m.mode(), HookMode::Active);
        assert_eq!(m.pending_ups_mask(), 0);

        // draining 중 짝 LeftUp·RightUp 흡수
        m.arm_return_from_draw(8000);
        assert!(m.on_button_at(LEFT_MOUSE_DOWN, p, 7, false, 8010).0);
        assert!(m.on_button_at(RIGHT_MOUSE_DOWN, p, 7, false, 8012).0);
        assert_eq!(m.on_button(RIGHT_MOUSE_UP, out, 7, true), (true, None));
        assert_eq!(m.on_button(LEFT_MOUSE_UP, out, 7, true), (true, None));
        assert_eq!(m.pending_ups_mask(), 0);
        assert_eq!(
            m.on_button_at(LEFT_MOUSE_DOWN, out, 7, false, 8100),
            (false, None)
        );
        let (rd, ru) = m.swallowed_right_counts();
        assert_eq!(rd, ru, "우클릭 Down/Up 짝 불변식");
    }

    #[test]
    fn sim7_tap_machine_에폭_워치독_명시취소_및_미매칭_우클릭_불변식() {
        let mut m = TapMachine::new(PhysRect::new(0, 0, 1920, 1080));
        let p = PhysPoint { x: 400, y: 300 };

        // 1) 명시 실패/취소 시 500ms 이전에도 즉시 Active 복귀
        assert!(m.on_button_at(LEFT_MOUSE_DOWN, p, 1, false, 100).0);
        assert_eq!(m.mode(), HookMode::Transitioning);
        m.cancel_transition();
        assert_eq!(m.mode(), HookMode::Active);
        assert_eq!(
            m.on_button_at(LEFT_MOUSE_UP, p, 1, false, 120),
            (true, None)
        );

        // 2) 에폭 일치 시에만 2000ms 워치독 발동(이미 Paused 전환 시 무시)
        assert!(m.on_button_at(LEFT_MOUSE_DOWN, p, 2, false, 1000).0);
        m.mark_draw_visible();
        assert_eq!(m.mode(), HookMode::Paused);
        assert_eq!(
            m.should_intercept_scroll(p, false, false, 5000),
            (false, false)
        );
        assert_eq!(m.mode(), HookMode::Paused);
        assert_eq!(
            m.on_button_at(LEFT_MOUSE_UP, p, 2, false, 5001),
            (true, None)
        );

        // 3) 삼킨 RightDown이 살아있는 동안 arm_return_from_draw가 불려도 짝 RightUp은 반드시 삼킴(DZ-04)
        m.arm_return_from_draw(6000);
        assert_eq!(
            m.on_button_at(RIGHT_MOUSE_DOWN, p, 3, false, 6010),
            (true, None)
        );
        m.arm_return_from_draw(6050);
        assert_eq!(
            m.on_button_at(RIGHT_MOUSE_UP, p, 3, false, 6060),
            (true, None)
        );
        assert_eq!(
            m.on_button_at(RIGHT_MOUSE_UP, p, 3, false, 6070),
            (false, None)
        );

        // 4) NEW-17: reset_transient는 과도 버튼/Transitioning을 정리
        assert!(m.on_button_at(LEFT_MOUSE_DOWN, p, 4, false, 7000).0);
        assert!(m.on_button_at(RIGHT_MOUSE_DOWN, p, 4, false, 7010).0);
        m.reset_transient();
        assert_eq!(m.mode(), HookMode::Active);
        assert_eq!(m.pending_ups_mask(), 0);
    }

    #[test]
    fn 스크롤_예상_이동량_힌트는_72pt에_모니터_배율을_곱한다() {
        let mut mon = ink_domain::geometry::Monitor {
            id: 0,
            bounds: PhysRect::new(0, 0, 2880, 1800),
            work: PhysRect::new(0, 0, 2880, 1800),
            scale: 2.0,
            primary: true,
        };
        assert_eq!(scroll_step_px(&mon), Some(144));
        mon.scale = 1.0;
        assert_eq!(scroll_step_px(&mon), Some(72));
        mon.scale = 1.5;
        assert_eq!(scroll_step_px(&mon), Some(108));
        mon.scale = 0.0;
        assert_eq!(scroll_step_px(&mon), None);
        mon.scale = f64::NAN;
        assert_eq!(scroll_step_px(&mon), None);
    }

    #[test]
    fn c2_03_런루프_정지_플래그는_stop_before_run_경합에서도_교착하지_않는다() {
        for _ in 0..200 {
            let stop_flag = Arc::new(AtomicBool::new(false));
            let stop_bg = stop_flag.clone();
            let (tx, rx) = mpsc::channel::<usize>();
            let handle = std::thread::spawn(move || {
                // SAFETY: 현재 스레드 런루프 참조를 보유·해제하고 정지 플래그로 루프를 제어한다.
                unsafe {
                    let rl = CFRunLoopGetCurrent();
                    let retained = CFRetain(rl) as usize;
                    if stop_bg.load(Ordering::Acquire) || tx.send(retained).is_err() {
                        CFRelease(retained as CFTypeRef);
                        return;
                    }
                    run_loop_until_stopped(&stop_bg);
                }
            });
            let rl = rx
                .recv_timeout(Duration::from_secs(1))
                .expect("run loop handle");
            // SAFETY: 보유한 런루프 참조를 정지·해제한다.
            unsafe { stop_and_release_run_loop(rl, &stop_flag) };
            handle
                .join()
                .expect("run loop thread joined without deadlock");
        }
    }

    #[test]
    fn mac_tap_paused_new_click_never_swallows_up_and_timeout_is_5s() {
        assert_eq!(TRANSITION_TIMEOUT_MS, 5000);
        let mut m = TapMachine::new(PhysRect::new(0, 0, 1920, 1080));
        let p = PhysPoint { x: 400, y: 300 };
        assert!(m.on_button_at(LEFT_MOUSE_DOWN, p, 1, false, 100).0);
        m.mark_draw_visible();
        assert_eq!(
            m.on_button_at(LEFT_MOUSE_DOWN, p, 1, false, 200),
            (false, None)
        );
        assert_eq!(
            m.on_button_at(LEFT_MOUSE_UP, p, 1, false, 250),
            (false, None)
        );

        // 5s 안전망은 TransitionTimedOut을 발행하고 입력을 통과시킨다
        m.arm_return_from_draw(300);
        assert!(m.on_button_at(LEFT_MOUSE_DOWN, p, 2, false, 1000).0);
        assert_eq!(m.poll_transition_timeout(3500, 2), None);
        assert_eq!(m.mode(), HookMode::Transitioning);
        assert_eq!(
            m.poll_transition_timeout(6000, 2),
            Some(TapEvent::TransitionTimedOut { session: 2 })
        );
        assert_eq!(m.mode(), HookMode::Active);
        assert_eq!(m.pending_ups_mask(), 0);
    }

    #[test]
    fn 휠_탭_시작_시간_초과시_메인_스레드를_붙잡지_않는다() {
        use std::sync::{Condvar, Mutex};

        assert_eq!(START_WAIT_MS, 300);

        let run_blocked = |timeout: Duration, block: Duration, limit: Duration| {
            let (tx, rx) = mpsc::channel::<Option<usize>>();
            let stop_flag = Arc::new(AtomicBool::new(false));
            let released = Arc::new((Mutex::new(false), Condvar::new()));
            let released_bg = released.clone();
            let thread = std::thread::spawn(move || {
                let _ = &tx;
                let (lock, cv) = &*released_bg;
                let g = lock.lock().unwrap();
                let (mut g, _) = cv.wait_timeout(g, block).unwrap();
                *g = true;
                cv.notify_all();
            });
            let t0 = Instant::now();
            let res = wait_tap_start(rx, timeout, &stop_flag, |_, _| {}, thread);
            let elapsed = t0.elapsed();
            assert!(res.is_none());
            assert!(stop_flag.load(Ordering::Acquire));
            assert!(
                elapsed < limit,
                "시간 초과 시 메인 스레드가 종료를 기다리지 않고 {limit:?} 안에 반환해야 한다 (실제: {elapsed:?})"
            );
            // 백그라운드 회수가 정상 완료될 때까지 시험 종료 전 대기
            let (lock, cv) = &*released;
            let mut g = lock.lock().unwrap();
            while !*g {
                g = cv.wait(g).unwrap();
            }
        };

        run_blocked(
            Duration::from_millis(50),
            Duration::from_millis(600),
            Duration::from_millis(200),
        );
        run_blocked(
            Duration::from_millis(START_WAIT_MS),
            Duration::from_millis(900),
            Duration::from_millis(450),
        );
    }

    #[test]
    fn 스크롤_휠_직전_포인터나_대상창이_바뀌면_건너뛰거나_중단한다() {
        let own_pid = 100;
        let target = PhysPoint { x: 200, y: 200 };
        let windows = vec![
            ink_domain::snapshot::RawWindow {
                handle: 1,
                pid: own_pid,
                rect: PhysRect::new(0, 0, 400, 400),
                visible: true,
                topmost: true,
                ..Default::default()
            },
            ink_domain::snapshot::RawWindow {
                handle: 10,
                pid: 200,
                rect: PhysRect::new(0, 0, 500, 500),
                visible: true,
                ..Default::default()
            },
            ink_domain::snapshot::RawWindow {
                handle: 20,
                pid: 300,
                rect: PhysRect::new(600, 0, 500, 500),
                visible: true,
                ..Default::default()
            },
        ];

        let prepared = PreparedScrollTarget {
            window_handle: find_scroll_target_window(&windows, target, own_pid).unwrap(),
            cursor: target,
        };
        assert_eq!(prepared.window_handle, 10);

        // 1) 허용 오차(slop=3) 이내 + 같은 창 → 전송 허용
        let cur_win = find_scroll_target_window(&windows, PhysPoint { x: 202, y: 198 }, own_pid);
        assert_eq!(
            verify_scroll_target_at(Some(prepared), target, 3, PhysPoint { x: 202, y: 198 }, cur_win),
            Ok(true)
        );

        // 2) 포인터가 다른 창(handle=20)으로 이동 → 휠 전송 건너뜀(Ok(false))
        let moved = PhysPoint { x: 700, y: 200 };
        let moved_win = find_scroll_target_window(&windows, moved, own_pid);
        assert_eq!(
            verify_scroll_target_at(Some(prepared), target, 3, moved, moved_win),
            Ok(false)
        );

        // 3) 포인터는 그대로인데 아래 창이 다른 창으로 바뀜 → 오류로 중단
        let changed_win = Ok(99);
        assert!(verify_scroll_target_at(Some(prepared), target, 3, target, changed_win).is_err());

        // 4) 준비되지 않은 상태 → 오류
        assert!(verify_scroll_target_at(None, target, 3, target, Ok(10)).is_err());
    }

    #[test]
    fn 스크롤_휠_좌표와_대상창_검증은_단일_포인터_표본만_사용한다() {
        use crate::coords::{RectF, ScreenInfo};

        let space = Space::new(&[ScreenInfo {
            display: 1,
            frame: RectF::new(0.0, 0.0, 1000.0, 800.0),
            visible: RectF::new(0.0, 0.0, 1000.0, 800.0),
            scale: 2.0,
            primary: true,
        }]);
        let own_pid = 100;
        let win_a = ink_domain::snapshot::RawWindow {
            handle: 10,
            pid: 200,
            rect: PhysRect::new(0, 0, 500, 500),
            visible: true,
            ..Default::default()
        };
        let win_b = ink_domain::snapshot::RawWindow {
            handle: 20,
            pid: 300,
            rect: PhysRect::new(600, 0, 500, 500),
            visible: true,
            ..Default::default()
        };
        let windows = vec![win_a, win_b];
        // 창 A 경계 안 (200pt, 200pt) -> scale 2.0에서 물리 (400, 400)
        let expected = PhysPoint { x: 400, y: 400 };
        let prepared = PreparedScrollTarget { window_handle: 10, cursor: expected };

        // 만약 포인터를 두 번 읽는다면 2회차에는 창 B 안 (350pt, 200pt)을 돌려주는 시뮬레이션
        let mut reads = 0usize;
        let pt = resolve_scroll_target_sample(
            Some(prepared),
            expected,
            3,
            &space,
            || {
                reads += 1;
                if reads == 1 {
                    (200.0, 200.0)
                } else {
                    (350.0, 200.0)
                }
            },
            |cur_phys| find_scroll_target_window(&windows, cur_phys, own_pid),
        )
        .unwrap();

        assert_eq!(reads, 1, "포인터 좌표는 정확히 한 번만 읽어야 한다");
        assert_eq!(pt, Some((200.0, 200.0)), "검사를 통과한 창 A 표본의 좌표를 그대로 써야 한다");
    }
}
