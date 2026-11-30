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
use std::sync::mpsc;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

type CFTypeRef = *const c_void;
type Callback = Arc<dyn Fn(TapEvent) + Send + Sync>;

/// 탭이 넘기는 것.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TapEvent {
    /// 마우스 휠 칸(음수 = 위 = 더 확대)
    Notches { dy: i32, session: u64, cursor: PhysPoint },
    /// 트랙패드 연속 스크롤(칸의 소수배, 부호 같음)
    Scroll { notches: f64, session: u64, cursor: PhysPoint },
    /// 좌클릭 고정
    Lock { session: u64, cursor: PhysPoint },
    /// 우클릭 해제
    Unlock { session: u64, cursor: PhysPoint },
    /// 보조 키 없는 Esc
    Escape { session: u64 },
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
    fn CGEventTapCreate(tap: u32, place: u32, options: u32, mask: u64, callback: extern "C" fn(CFTypeRef, u32, CFTypeRef, *mut c_void) -> CFTypeRef, user: *mut c_void) -> CFTypeRef;
    fn CGEventTapEnable(tap: CFTypeRef, enable: bool);
    fn CGEventGetIntegerValueField(event: CFTypeRef, field: u32) -> i64;
    fn CGEventGetFlags(event: CFTypeRef) -> u64;
    fn CGEventGetLocation(event: CFTypeRef) -> CGPoint;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFRunLoopCommonModes: CFTypeRef;
    fn CFMachPortCreateRunLoopSource(alloc: CFTypeRef, port: CFTypeRef, order: isize) -> CFTypeRef;
    fn CFRunLoopGetCurrent() -> CFTypeRef;
    fn CFRunLoopAddSource(rl: CFTypeRef, source: CFTypeRef, mode: CFTypeRef);
    fn CFRunLoopRun();
    fn CFRunLoopStop(rl: CFTypeRef);
    fn CFRelease(cf: CFTypeRef);
}

/// 맥 클릭/휠 결정 상태 기계(결정 1 A안).
pub struct TapMachine {
    monitor: PhysRect,
    swallow_left_up: bool,
    swallow_right_up: bool,
}

impl TapMachine {
    pub fn new(monitor: PhysRect) -> Self {
        Self { monitor, swallow_left_up: false, swallow_right_up: false }
    }

    /// 빠른 좌/우 클릭 교차에서 잠금/해제 이벤트가 유실되지 않게 항상 순서대로 발행한다(중복 제거는 서비스 담당).
    /// `draining` 중에는 새 입력을 통과시키고 이미 소비한 버튼의 `up`만 마저 삼킨다.
    pub fn on_button(&mut self, kind: u32, cursor: PhysPoint, session: u64, draining: bool) -> (bool, Option<TapEvent>) {
        match kind {
            LEFT_MOUSE_DOWN => {
                if draining || !self.monitor.contains(cursor) {
                    return (false, None);
                }
                self.swallow_left_up = true;
                (true, Some(TapEvent::Lock { session, cursor }))
            }
            LEFT_MOUSE_UP => (std::mem::take(&mut self.swallow_left_up), None),
            RIGHT_MOUSE_DOWN => {
                if draining || !self.monitor.contains(cursor) {
                    return (false, None);
                }
                self.swallow_right_up = true;
                (true, Some(TapEvent::Unlock { session, cursor }))
            }
            RIGHT_MOUSE_UP => (std::mem::take(&mut self.swallow_right_up), None),
            _ => (false, None),
        }
    }

    pub fn pending_ups_mask(&self) -> u8 {
        u8::from(self.swallow_left_up) | (u8::from(self.swallow_right_up) << 1)
    }
}

struct Ctx {
    cb: Callback,
    machine: TapMachine,
    space: Space,
    session: Arc<AtomicU64>,
    draining: Arc<AtomicBool>,
    pending_ups: Arc<AtomicU8>,
    tap: CFTypeRef,
}

/// 쥐고 있는 동안 탭이 돈다. 놓으면(Drop) 실행 고리를 멈추고 스레드가 끝난다.
pub struct WheelTap {
    run_loop: usize,
    draining: Arc<AtomicBool>,
    pending_ups: Arc<AtomicU8>,
    thread: Option<JoinHandle<()>>,
}

extern "C" fn tap_cb(_proxy: CFTypeRef, kind: u32, event: CFTypeRef, user: *mut c_void) -> CFTypeRef {
    // SAFETY: user는 이 탭의 스레드가 쥔 Ctx(탭이 사는 동안 유효), 이 콜백은 그 스레드에서만 불린다.
    let ctx = unsafe { &mut *(user as *mut Ctx) };
    if kind == TAP_DISABLED_BY_TIMEOUT || kind == TAP_DISABLED_BY_USER {
        // SAFETY: 살아 있는 탭을 다시 켠다.
        unsafe { CGEventTapEnable(ctx.tap, true) };
        return event;
    }
    let draining = ctx.draining.load(Ordering::SeqCst);
    if kind == KEY_DOWN {
        if draining {
            return event;
        }
        // SAFETY: 살아 있는 사건의 값 읽기.
        let (code, flags) = unsafe { (CGEventGetIntegerValueField(event, FIELD_KEYCODE), CGEventGetFlags(event)) };
        if code == KEY_ESCAPE && flags & FLAG_MODIFIERS == 0 {
            let session = ctx.session.load(Ordering::SeqCst);
            (ctx.cb)(TapEvent::Escape { session });
            return std::ptr::null();
        }
        return event;
    }
    if matches!(kind, LEFT_MOUSE_DOWN | LEFT_MOUSE_UP | RIGHT_MOUSE_DOWN | RIGHT_MOUSE_UP) {
        // SAFETY: 살아 있는 사건의 위치 읽기.
        let at = unsafe { CGEventGetLocation(event) };
        let cursor = ctx.space.to_phys(at.x, at.y);
        let session = ctx.session.load(Ordering::SeqCst);
        let (eat, maybe_ev) = ctx.machine.on_button(kind, cursor, session, draining);
        ctx.pending_ups.store(ctx.machine.pending_ups_mask(), Ordering::SeqCst);
        if let Some(ev) = maybe_ev {
            (ctx.cb)(ev);
        }
        return if eat { std::ptr::null() } else { event };
    }
    if draining || kind != SCROLL_WHEEL {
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
    let inside = ctx.machine.monitor.contains(cursor);
    if shift || !inside {
        return event;
    }
    let session = ctx.session.load(Ordering::SeqCst);
    if let Some(ev) = to_event(continuous, lines, points, session, cursor) {
        (ctx.cb)(ev);
    }
    // 먹는다 — 아래 앱은 이 휠을 받지 않는다(0 값 사건 = 관성 끝 등도 함께)
    std::ptr::null()
}

/// 스크롤 사건 값 → 서비스 입력(위 = 음수). 움직임이 없으면 None.
pub fn to_event(continuous: bool, lines: i64, points: i64, session: u64, cursor: PhysPoint) -> Option<TapEvent> {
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

/// 확대 모니터 `monitor`(물리 px)에서 휠·좌우 클릭·Esc를 가로챈다. 권한이 없으면 None.
pub fn start(monitor: PhysRect, session: Arc<AtomicU64>, cb: impl Fn(TapEvent) + Send + Sync + 'static) -> Option<WheelTap> {
    let (tx, rx) = mpsc::channel::<Option<usize>>();
    let cb: Callback = Arc::new(cb);
    let draining = Arc::new(AtomicBool::new(false));
    let draining_bg = draining.clone();
    let pending_ups = Arc::new(AtomicU8::new(0));
    let pending_bg = pending_ups.clone();
    let space = crate::space();
    let thread = std::thread::Builder::new()
        .name("ink-zoom-wheel".into())
        .spawn(move || {
            let ctx = Box::into_raw(Box::new(Ctx {
                cb,
                machine: TapMachine::new(monitor),
                space,
                session,
                draining: draining_bg,
                pending_ups: pending_bg,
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
                let both = CGEventTapCreate(1, 0, 0, mouse_mask | (1u64 << KEY_DOWN), tap_cb, ctx as *mut c_void);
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
                let rl = CFRunLoopGetCurrent();
                CFRunLoopAddSource(rl, src, kCFRunLoopCommonModes);
                CGEventTapEnable(tap, true);
                let _ = tx.send(Some(rl as usize));
                CFRunLoopRun();
                CGEventTapEnable(tap, false);
                CFRelease(src);
                CFRelease(tap);
                drop(Box::from_raw(ctx));
            }
        })
        .ok()?;
    match rx.recv() {
        Ok(Some(rl)) => Some(WheelTap {
            run_loop: rl,
            draining,
            pending_ups,
            thread: Some(thread),
        }),
        _ => {
            let _ = thread.join();
            None
        }
    }
}

impl Drop for WheelTap {
    fn drop(&mut self) {
        self.draining.store(true, Ordering::SeqCst);
        let rl = self.run_loop;
        let Some(t) = self.thread.take() else { return };
        if self.pending_ups.load(Ordering::SeqCst) == 0 {
            // SAFETY: 그 스레드의 실행 고리를 멈춘다(다른 스레드에서 불러도 된다).
            unsafe { CFRunLoopStop(rl as CFTypeRef) };
            let _ = t.join();
            return;
        }
        // 누른 채 종료 시 새 입력은 통과시키고 짝 mouse-up만 마저 삼킨 뒤 실행 고리를 멈춘다.
        let pending = self.pending_ups.clone();
        let _ = std::thread::Builder::new().name("ink-tap-drain".into()).spawn(move || {
            let deadline = Instant::now() + Duration::from_millis(250);
            while pending.load(Ordering::SeqCst) != 0 && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(5));
            }
            unsafe { CFRunLoopStop(rl as CFTypeRef) };
            let _ = t.join();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 위로_굴리면_음수_더_확대이고_트랙패드는_40포인트가_한_칸() {
        let p = PhysPoint { x: 100, y: 200 };
        assert_eq!(to_event(false, 1, 0, 7, p), Some(TapEvent::Notches { dy: -1, session: 7, cursor: p }));
        assert_eq!(to_event(false, -3, 0, 7, p), Some(TapEvent::Notches { dy: 3, session: 7, cursor: p }));
        assert_eq!(to_event(true, 0, 20, 7, p), Some(TapEvent::Scroll { notches: -0.5, session: 7, cursor: p }));
        assert_eq!(to_event(true, 0, -80, 7, p), Some(TapEvent::Scroll { notches: 2.0, session: 7, cursor: p }));
        assert_eq!(to_event(true, 0, 0, 7, p), None);
        assert_eq!(to_event(false, 0, 7, 7, p), None);
    }

    #[test]
    fn 맥_마우스_탭_고정_해제_상태기계() {
        let mut m = TapMachine::new(PhysRect::new(0, 0, 1920, 1080));
        let p = PhysPoint { x: 400, y: 300 };
        let out = PhysPoint { x: -100, y: 300 };
        assert_eq!(m.on_button(LEFT_MOUSE_UP, p, 3, false), (false, None));
        assert_eq!(m.on_button(RIGHT_MOUSE_DOWN, p, 3, false), (true, Some(TapEvent::Unlock { session: 3, cursor: p })));
        assert_eq!(m.on_button(RIGHT_MOUSE_UP, p, 3, false), (true, None));
        assert_eq!(m.on_button(LEFT_MOUSE_DOWN, p, 3, false), (true, Some(TapEvent::Lock { session: 3, cursor: p })));
        assert_eq!(m.on_button(LEFT_MOUSE_UP, out, 3, true), (true, None));
        assert_eq!(m.on_button(RIGHT_MOUSE_DOWN, p, 3, false), (true, Some(TapEvent::Unlock { session: 3, cursor: p })));
        assert_eq!(m.on_button(RIGHT_MOUSE_UP, p, 3, false), (true, None));
        assert_eq!(m.on_button(LEFT_MOUSE_DOWN, out, 3, false), (false, None));
    }
}
