//! 확대 틱 VSync 박자(CVDisplayLink) — 실시간 확대 틱을 그 화면의 실제 주사(VSync)에 맞춘다.
//!
//! 전에는 틱이 16 ms(100 Hz 이상 8 ms) 고정 sleep이라 화면 주기 16.67 ms(8.33 ms)와 어긋나
//! 0.4 s(0.2 s) 주기로 한 프레임에 표본이 둘 들거나 표본 나이가 0~16 ms 톱니로 흔들렸다(확대 커서 이펙트 출렁임).
//! 여기서는 그 화면의 CVDisplayLink 출력 콜백(프레임마다 한 번)으로 틱을 부르므로 주기·위상이 화면과 같다.
//! ProMotion처럼 주사율이 바뀌어도 CVDisplayLink가 그 화면 박자를 그대로 따른다.
//!
//! - 링크는 프로세스에 하나(필요할 때 만들고, 쉬면 멈춘다). 다른 화면이면 새로 만든다.
//! - 콜백 문맥은 정적 슬롯이라 링크를 멈춘 뒤 늦게 도는 콜백이 있어도 해제된 메모리를 만지지 않는다.
//! - 틱이 `false`(그만)를 돌려주면 슬롯을 비우고 **다른 스레드에서** 링크를 멈춘다(출력 콜백 안에서
//!   `CVDisplayLinkStop`을 부르면 교착할 수 있다). 콜백은 슬롯 잠금만 잡고 링크 잠금은 잡지 않는다.
//! - CVDisplayLink는 macOS 15에서 사용 중단 예고지만 동작한다(최소 지원 14.0). 못 만들면 호출자가 타이머로 폴백한다.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// 틱 주사율 범위(Windows `1e9/monitor_refresh_hz` 경로와 같은 60~240 Hz).
pub const MIN_TICK_HZ: f64 = 60.0;
pub const MAX_TICK_HZ: f64 = 240.0;

/// 틱 하나. `false`를 돌려주면 그 뒤로 부르지 않는다(링크는 쉬게 된다).
pub type VsyncTick = Arc<dyn Fn() -> bool + Send + Sync>;

/// 주사율(Hz) → 틱 주기(정확히 1/hz, 60~240 Hz로 자름). 모르면 60 Hz.
pub fn period_for_hz(hz: f64) -> Duration {
    let hz = if hz.is_finite() && hz > 1.0 { hz } else { MIN_TICK_HZ };
    Duration::from_nanos((1e9 / hz.clamp(MIN_TICK_HZ, MAX_TICK_HZ)).round() as u64)
}

/// 틱 주사율 고르기: `NSScreen.maximumFramesPerSecond`(ProMotion 120 등 실제 최대) → `CGDisplayMode`
/// 주사율(내장 화면은 0을 주기도 한다) → 60 Hz.
pub fn pick_refresh_hz(screen_max_fps: Option<f64>, mode_hz: Option<f64>) -> f64 {
    let ok = |v: Option<f64>| v.filter(|h| h.is_finite() && *h > 1.0);
    ok(screen_max_fps).or(ok(mode_hz)).unwrap_or(MIN_TICK_HZ)
}

/// `CVTime`(값/눈금, 플래그 bit0 = 무한) → 주기.
fn period_from_cvtime(value: i64, scale: i32, flags: i32) -> Option<Duration> {
    if flags & 1 != 0 || value <= 0 || scale <= 0 {
        return None;
    }
    let s = value as f64 / f64::from(scale);
    (s.is_finite() && s > 0.0).then(|| Duration::from_secs_f64(s))
}

type CVDisplayLinkRef = *mut c_void;
type CVReturn = i32;

#[repr(C)]
#[derive(Clone, Copy)]
struct CVTime {
    time_value: i64,
    time_scale: i32,
    flags: i32,
}

type OutputCallback = unsafe extern "C" fn(CVDisplayLinkRef, *const c_void, *const c_void, u64, *mut u64, *mut c_void) -> CVReturn;

#[link(name = "CoreVideo", kind = "framework")]
extern "C" {
    fn CVDisplayLinkCreateWithCGDisplay(display: u32, out: *mut CVDisplayLinkRef) -> CVReturn;
    fn CVDisplayLinkSetOutputCallback(link: CVDisplayLinkRef, callback: Option<OutputCallback>, ctx: *mut c_void) -> CVReturn;
    fn CVDisplayLinkStart(link: CVDisplayLinkRef) -> CVReturn;
    fn CVDisplayLinkStop(link: CVDisplayLinkRef) -> CVReturn;
    fn CVDisplayLinkIsRunning(link: CVDisplayLinkRef) -> u8;
    fn CVDisplayLinkGetNominalOutputVideoRefreshPeriod(link: CVDisplayLinkRef) -> CVTime;
    fn CVDisplayLinkGetActualOutputVideoRefreshPeriod(link: CVDisplayLinkRef) -> f64;
    fn CVDisplayLinkRelease(link: CVDisplayLinkRef);
}

struct LinkState {
    link: CVDisplayLinkRef,
    display: u32,
}

// SAFETY: CVDisplayLink 함수는 스레드 안전하다. 이 값은 `LINK` 잠금 안에서만 다룬다.
unsafe impl Send for LinkState {}

/// 지금 틱(콜백이 부를 것). 콜백은 이 잠금만 잡는다.
static SLOT: Mutex<Option<VsyncTick>> = Mutex::new(None);
/// 링크 하나. 시작·멈춤·교체는 이 잠금 안에서(콜백은 잡지 않는다).
static LINK: Mutex<Option<LinkState>> = Mutex::new(None);
/// 콜백이 멈춤을 이미 부탁했는지(멈춤 스레드를 거듭 띄우지 않게).
static STOP_PENDING: AtomicBool = AtomicBool::new(false);
/// 콜백 횟수(진단·시험).
static FIRES: AtomicU64 = AtomicU64::new(0);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

extern "C" fn on_vsync(_link: CVDisplayLinkRef, _now: *const c_void, _out: *const c_void, _flags_in: u64, _flags_out: *mut u64, _ctx: *mut c_void) -> CVReturn {
    ffi_guard!("vsync_tick", 0, {
        FIRES.fetch_add(1, Ordering::Relaxed);
        let tick = lock(&SLOT).clone();
        let keep = tick.as_ref().is_some_and(|t| t());
        if !keep {
            if let Some(t) = tick.as_ref() {
                // 그만둔 그 틱일 때만 비운다(그 사이 새 세션이 넣은 틱은 둔다)
                let mut g = lock(&SLOT);
                if g.as_ref().is_some_and(|cur| Arc::ptr_eq(cur, t)) {
                    *g = None;
                }
            }
            if !STOP_PENDING.swap(true, Ordering::SeqCst) {
                let spawned = std::thread::Builder::new().name("ink-vsync-stop".into()).spawn(stop_if_idle);
                if spawned.is_err() {
                    STOP_PENDING.store(false, Ordering::SeqCst);
                }
            }
        }
        0
    })
}

/// 콜백이 부탁한 멈춤: 그 사이 새 틱이 들어왔으면 멈추지 않는다.
fn stop_if_idle() {
    let g = lock(&LINK);
    let idle = lock(&SLOT).is_none();
    if idle {
        if let Some(st) = g.as_ref() {
            // SAFETY: 살아 있는 링크(LINK 잠금 안).
            unsafe { CVDisplayLinkStop(st.link) };
        }
    }
    STOP_PENDING.store(false, Ordering::SeqCst);
}

fn release(st: LinkState) {
    // SAFETY: 우리가 만든 링크 — 멈춘 뒤 놓는다. 콜백 문맥은 정적이라 늦은 콜백도 안전하다.
    unsafe {
        CVDisplayLinkStop(st.link);
        CVDisplayLinkRelease(st.link);
    }
}

fn create(display: u32) -> Result<LinkState, String> {
    let mut link: CVDisplayLinkRef = std::ptr::null_mut();
    // SAFETY: 출력 포인터를 넘긴다.
    let r = unsafe { CVDisplayLinkCreateWithCGDisplay(display, &mut link) };
    if r != 0 || link.is_null() {
        return Err(format!("CVDisplayLinkCreateWithCGDisplay({display}) = {r}"));
    }
    // SAFETY: 방금 만든 링크, 문맥은 쓰지 않는다(정적 슬롯).
    let r = unsafe { CVDisplayLinkSetOutputCallback(link, Some(on_vsync), std::ptr::null_mut()) };
    if r != 0 {
        // SAFETY: 시작하지 않은 우리 링크.
        unsafe { CVDisplayLinkRelease(link) };
        return Err(format!("CVDisplayLinkSetOutputCallback = {r}"));
    }
    Ok(LinkState { link, display })
}

fn link_period(link: CVDisplayLinkRef) -> Option<Duration> {
    // SAFETY: 살아 있는 링크.
    let actual = unsafe { CVDisplayLinkGetActualOutputVideoRefreshPeriod(link) };
    if actual.is_finite() && actual > 0.0 {
        return Some(Duration::from_secs_f64(actual));
    }
    // SAFETY: 살아 있는 링크.
    let t = unsafe { CVDisplayLinkGetNominalOutputVideoRefreshPeriod(link) };
    period_from_cvtime(t.time_value, t.time_scale, t.flags)
}

/// `display` 화면의 VSync마다 `tick`을 부르기 시작한다(이전 틱은 바꾼다). 돌려주는 값 = 그 화면 주기(모르면 None).
/// 실패하면(화면 없음 등) 호출자가 타이머로 폴백한다.
pub fn start(display: u32, tick: VsyncTick) -> Result<Option<Duration>, String> {
    let mut g = lock(&LINK);
    if g.as_ref().is_some_and(|st| st.display != display) {
        if let Some(old) = g.take() {
            release(old);
        }
    }
    if g.is_none() {
        *g = Some(create(display)?);
    }
    let Some(st) = g.as_ref() else { return Err("display link missing".into()) };
    *lock(&SLOT) = Some(tick);
    // SAFETY: 살아 있는 링크.
    if unsafe { CVDisplayLinkIsRunning(st.link) } == 0 {
        // SAFETY: 살아 있는 링크.
        let r = unsafe { CVDisplayLinkStart(st.link) };
        if r != 0 {
            *lock(&SLOT) = None;
            return Err(format!("CVDisplayLinkStart = {r}"));
        }
    }
    Ok(link_period(st.link))
}

/// 틱을 거두고 링크를 멈춘다(링크는 다음 시작에 다시 쓴다). 메인 등 콜백 밖에서 부른다.
pub fn stop() {
    let g = lock(&LINK);
    *lock(&SLOT) = None;
    if let Some(st) = g.as_ref() {
        // SAFETY: 살아 있는 링크. 콜백은 LINK 잠금을 잡지 않으므로 여기서 기다려도 교착하지 않는다.
        unsafe { CVDisplayLinkStop(st.link) };
    }
}

/// 화면 구성·주사율이 바뀌었을 때(쉬는 중이면) 링크를 버려 다음 시작에 새로 만든다. 돌고 있으면 그대로 둔다
/// (CVDisplayLink가 그 화면의 바뀐 박자를 스스로 따른다).
pub fn invalidate() {
    let mut g = lock(&LINK);
    let idle = lock(&SLOT).is_none();
    if idle {
        if let Some(old) = g.take() {
            release(old);
        }
    }
}

/// 링크가 돌고 있는지(진단·시험).
pub fn is_running() -> bool {
    let g = lock(&LINK);
    // SAFETY: 살아 있는 링크.
    g.as_ref().is_some_and(|st| unsafe { CVDisplayLinkIsRunning(st.link) } != 0)
}

/// 지금 링크의 화면 주기(실측 → 명목 순).
pub fn current_period() -> Option<Duration> {
    let g = lock(&LINK);
    g.as_ref().and_then(|st| link_period(st.link))
}

/// 지금까지 콜백 횟수(진단·시험).
pub fn fires() -> u64 {
    FIRES.load(Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::time::Instant;

    #[test]
    fn 주사율은_정확한_주기로_바꾸고_60에서_240hz로_자른다() {
        assert_eq!(period_for_hz(60.0), Duration::from_nanos(16_666_667));
        assert_eq!(period_for_hz(120.0), Duration::from_nanos(8_333_333));
        assert_eq!(period_for_hz(144.0), Duration::from_nanos(6_944_444));
        assert_eq!(period_for_hz(59.94), Duration::from_nanos(16_666_667), "60 Hz 아래는 60 Hz로");
        assert_eq!(period_for_hz(500.0), Duration::from_nanos(4_166_667));
        assert_eq!(period_for_hz(0.0), Duration::from_nanos(16_666_667));
        assert_eq!(period_for_hz(f64::NAN), Duration::from_nanos(16_666_667));
        // 전 고정값(16 ms·8 ms)과 다르다 — 화면과 어긋나 톱니를 만들던 값
        assert_ne!(period_for_hz(60.0), Duration::from_millis(16));
        assert_ne!(period_for_hz(120.0), Duration::from_millis(8));
    }

    #[test]
    fn 주사율은_nsscreen_최대_fps를_먼저_다음은_디스플레이_모드_없으면_60() {
        assert_eq!(pick_refresh_hz(Some(120.0), Some(60.0)), 120.0);
        assert_eq!(pick_refresh_hz(None, Some(59.94)), 59.94);
        assert_eq!(pick_refresh_hz(Some(0.0), Some(144.0)), 144.0, "0 = 모름");
        assert_eq!(pick_refresh_hz(Some(0.0), Some(0.0)), 60.0);
        assert_eq!(pick_refresh_hz(None, None), 60.0);
        assert_eq!(pick_refresh_hz(Some(f64::INFINITY), None), 60.0);
    }

    #[test]
    fn cvtime_주기_변환() {
        assert_eq!(period_from_cvtime(1001, 60000, 0), Some(Duration::from_secs_f64(1001.0 / 60000.0)));
        assert_eq!(period_from_cvtime(1, 120, 0), Some(Duration::from_secs_f64(1.0 / 120.0)));
        assert_eq!(period_from_cvtime(1, 60, 1), None, "무한 플래그");
        assert_eq!(period_from_cvtime(0, 60, 0), None);
        assert_eq!(period_from_cvtime(1, 0, 0), None);
    }

    /// 실제 화면 VSync로 틱이 오고, 멈추면 끊기며, 틱이 그만두면 링크가 스스로 쉰다.
    /// 화면이 없는 환경(헤드리스)이면 링크를 못 만들어 건너뛴다.
    #[test]
    fn 디스플레이_링크_틱은_화면_박자로_오고_멈추거나_그만두면_끊긴다() {
        let display = objc2_core_graphics::CGMainDisplayID();
        let count = Arc::new(AtomicUsize::new(0));
        let c = count.clone();
        let started = start(display, Arc::new(move || {
            c.fetch_add(1, Ordering::SeqCst);
            true
        }));
        let period = match started {
            Ok(p) => p,
            Err(e) => {
                eprintln!("디스플레이 링크 없음 — 건너뜀: {e}");
                return;
            }
        };
        let t0 = Instant::now();
        std::thread::sleep(Duration::from_millis(400));
        let n = count.load(Ordering::SeqCst);
        let elapsed = t0.elapsed().as_secs_f64();
        eprintln!("vsync ticks {n} in {elapsed:.3}s, period {period:?}, actual {:?}", current_period());
        assert!(is_running());
        if n == 0 {
            // 화면이 잠들었거나 가상 화면이면 콜백이 오지 않을 수 있다
            eprintln!("콜백 없음(화면 잠듦·가상) — 박자 단언 건너뜀");
            stop();
            return;
        }
        let hz = n as f64 / elapsed;
        assert!((20.0..=260.0).contains(&hz), "VSync 박자 {hz:.1} Hz");
        if let Some(p) = current_period() {
            let ms = p.as_secs_f64() * 1000.0;
            assert!((3.5..=50.0).contains(&ms), "화면 주기 {ms:.2} ms");
        }

        // 멈추면 그 뒤로 (늦게 돌던 하나 말고는) 오지 않는다
        stop();
        let after_stop = count.load(Ordering::SeqCst);
        std::thread::sleep(Duration::from_millis(150));
        assert!(count.load(Ordering::SeqCst) <= after_stop + 1, "멈춘 뒤 틱");
        assert!(!is_running());

        // 틱이 false를 돌려주면 슬롯을 비우고 링크가 스스로 쉰다
        let quits = Arc::new(AtomicUsize::new(0));
        let q = quits.clone();
        start(display, Arc::new(move || {
            q.fetch_add(1, Ordering::SeqCst);
            false
        }))
        .expect("다시 시작");
        let deadline = Instant::now() + Duration::from_secs(2);
        while is_running() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!is_running(), "그만둔 틱 뒤 링크가 쉰다");
        assert!(quits.load(Ordering::SeqCst) <= 2, "그만둔 뒤 다시 부르지 않는다");
        invalidate();
    }
}
