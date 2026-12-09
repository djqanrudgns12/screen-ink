//! 정지 캡처(M2): ScreenCaptureKit `SCScreenshotManager`로 모니터마다 한 장.
//! - **우리 앱 창은 빼고** 찍는다(`SCContentFilter` 제외 앱).
//! - 크기 = 계약 모니터 `bounds.w·h`(물리 px), 색 = sRGB, BGRA, 알파 255, 커서 없음.
//! - 공유 가능한 내용(`SCShareableContent`) 조회가 느려(수십 ms) 한 번 받아 두고, 디스플레이가 바뀌면 다시 받는다.
//! - 완료 처리기는 SCK 일꾼 큐에서 돈다 → 부른 스레드(메인)는 채널로 기다리기만 한다(교착 없음).
//! - SCK가 준 그림(`CGImage`)은 정지 화면 창이 그대로 층 내용으로 쓰게 모니터별로 잠시 쥔다([`take_image`]).

use crate::coords::Space;
use crate::pixels;
use block2::RcBlock;
use ink_app::Frame;
use ink_domain::geometry::MonitorLayout;
use objc2::rc::Retained;
use objc2::AnyThread;
use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGImage, CGPreflightScreenCaptureAccess, CGRequestScreenCaptureAccess};
use objc2_foundation::{NSArray, NSError};
use objc2_screen_capture_kit::{
    SCCaptureResolutionType, SCContentFilter, SCDisplay, SCRunningApplication, SCScreenshotManager,
    SCShareableContent, SCStreamConfiguration, SCWindow,
};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// 권한이 없을 때 돌려주는 오류(서비스가 권한 안내를 띄운다, M10).
pub use ink_app::NO_SCREEN_PERMISSION as NO_PERMISSION;

/// 한 장의 원시 캡처 결과(SCK 콜백 큐에서는 retain만 수행하고 픽셀 변환은 호출측 스레드에서 병렬 실행).
struct RawShot {
    image: Shared<CFRetained<CGImage>>,
    sck_ms: f64,
}

/// 한 장의 결과.
struct Shot {
    w: u32,
    h: u32,
    bgra: Vec<u8>,
    image: Shared<CFRetained<CGImage>>,
    /// 요청 → 그림 도착, 도착 → BGRA
    sck_ms: f64,
    convert_ms: f64,
}

fn decode_shot(raw: RawShot) -> Result<Shot, String> {
    let t = Instant::now();
    pixels::opaque_bgra(&raw.image.0)
        .map(|(w, h, bgra)| Shot {
            w,
            h,
            bgra,
            image: raw.image,
            sck_ms: raw.sck_ms,
            convert_ms: ms(t.elapsed()),
        })
        .ok_or_else(|| "unreadable CGImage".to_string())
}

/// `c.me.is_none()` 폴백 스냅샷은 이후 새로 열린 자사 창이 `own_windows`에서 빠질 수 있으므로 캐시 재사용하지 않는다(`NEON-04`).
fn can_reuse_cached_content(has_me: bool) -> bool {
    has_me
}

const WAIT: Duration = Duration::from_secs(3);

/// SCK 객체를 스레드 사이로 넘기기 위한 껍데기. SCShareableContent·SCDisplay 등은 불변 값 객체다.
struct Shared<T>(T);
// SAFETY: 담는 것은 만든 뒤 바뀌지 않는 SCK 값 객체(내용 목록·디스플레이·앱)뿐이다.
unsafe impl<T> Send for Shared<T> {}

struct Content {
    displays: Vec<(u32, Retained<SCDisplay>)>,
    me: Option<Retained<SCRunningApplication>>,
    pin_windows: Vec<(u32, Retained<SCWindow>)>,
    own_windows: Vec<(u32, Retained<SCWindow>)>,
}

struct FlightState {
    outcome: Option<Result<(), String>>,
    #[cfg(test)]
    waiters: usize,
}

struct Flight {
    state: Mutex<FlightState>,
    cv: Condvar,
}

impl Flight {
    fn new() -> Self {
        Self {
            state: Mutex::new(FlightState {
                outcome: None,
                #[cfg(test)]
                waiters: 0,
            }),
            cv: Condvar::new(),
        }
    }

    fn wait(&self) -> Result<(), String> {
        let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
        #[cfg(test)]
        {
            g.waiters += 1;
            self.cv.notify_all();
        }
        loop {
            if let Some(outcome) = g.outcome.as_ref() {
                return outcome.clone();
            }
            g = self.cv.wait(g).unwrap_or_else(|e| e.into_inner());
        }
    }

    #[cfg(test)]
    fn wait_until_waiters(&self, expected: usize, timeout: Duration) -> bool {
        let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let deadline = Instant::now() + timeout;
        while g.waiters < expected {
            let Some(rem) = deadline.checked_duration_since(Instant::now()) else {
                return false;
            };
            let (next, res) = self
                .cv
                .wait_timeout(g, rem)
                .unwrap_or_else(|e| e.into_inner());
            g = next;
            if res.timed_out() {
                return g.waiters >= expected;
            }
        }
        true
    }

    fn finish(&self, outcome: Result<(), String>) {
        let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if g.outcome.is_none() {
            g.outcome = Some(outcome);
            self.cv.notify_all();
        }
    }
}

struct CacheState<T> {
    value: Option<T>,
    in_flight: Option<Arc<Flight>>,
    generation: u64,
}

impl<T> CacheState<T> {
    const fn new() -> Self {
        Self {
            value: None,
            in_flight: None,
            generation: 0,
        }
    }
}

struct FetchGuard<'a, T> {
    cache: &'a ContentCache<T>,
    flight: Arc<Flight>,
    finished: bool,
}

impl<'a, T> FetchGuard<'a, T> {
    fn finish_ok(mut self, start_gen: u64, fresh: T) {
        {
            let mut g = self.cache.inner.lock().unwrap_or_else(|e| e.into_inner());
            if g.generation == start_gen {
                g.value = Some(fresh);
                g.generation = g.generation.wrapping_add(1);
            }
            if g.in_flight
                .as_ref()
                .is_some_and(|cur| Arc::ptr_eq(cur, &self.flight))
            {
                g.in_flight = None;
            }
        }
        self.finished = true;
        self.flight.finish(Ok(()));
    }

    fn finish_err(mut self, err: String) {
        {
            let mut g = self.cache.inner.lock().unwrap_or_else(|e| e.into_inner());
            if g.in_flight
                .as_ref()
                .is_some_and(|cur| Arc::ptr_eq(cur, &self.flight))
            {
                g.in_flight = None;
            }
        }
        self.finished = true;
        self.flight.finish(Err(err));
    }
}

impl<T> Drop for FetchGuard<'_, T> {
    fn drop(&mut self) {
        if self.finished {
            return;
        }
        {
            let mut g = self.cache.inner.lock().unwrap_or_else(|e| e.into_inner());
            if g.in_flight
                .as_ref()
                .is_some_and(|cur| Arc::ptr_eq(cur, &self.flight))
            {
                g.in_flight = None;
            }
        }
        self.flight
            .finish(Err("SCShareableContent fetch aborted".to_string()));
    }
}

/// 공유 콘텐츠 스냅샷 캐시.
/// 외부 조회는 항상 잠금 밖에서 실행하고, 동시 미스는 진행 중인 조회 완료를 기다려 단일 획득으로 병합한다.
pub(crate) struct ContentCache<T> {
    inner: Mutex<CacheState<T>>,
}

impl<T> ContentCache<T> {
    const fn new() -> Self {
        Self {
            inner: Mutex::new(CacheState::new()),
        }
    }

    fn peek<R>(&self, f: impl FnOnce(Option<&T>) -> R) -> R {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        f(g.value.as_ref())
    }

    fn invalidate(&self) {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.value = None;
        g.generation = g.generation.wrapping_add(1);
    }

    #[cfg(test)]
    fn wait_for_in_flight_waiters(&self, expected: usize, timeout: Duration) -> bool {
        let flight = {
            let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.in_flight.as_ref().map(Arc::clone)
        };
        flight.is_some_and(|f| f.wait_until_waiters(expected, timeout))
    }

    fn get_or_fetch_with<P, E, F, R>(&self, is_fresh: P, extract: E, fetch: F) -> Result<R, String>
    where
        P: Fn(&T) -> bool,
        E: Fn(&T) -> Result<R, String>,
        F: FnOnce() -> Result<T, String>,
    {
        let (start_gen, flight) = loop {
            let existing = {
                let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(v) = g.value.as_ref().filter(|v| is_fresh(v)) {
                    return extract(v);
                }
                if let Some(existing) = g.in_flight.as_ref().map(Arc::clone) {
                    existing
                } else {
                    let flight = Arc::new(Flight::new());
                    g.in_flight = Some(Arc::clone(&flight));
                    break (g.generation, flight);
                }
            };
            existing.wait()?;
        };

        let guard = FetchGuard {
            cache: self,
            flight,
            finished: false,
        };
        match fetch() {
            Ok(fresh) => {
                let out = extract(&fresh);
                guard.finish_ok(start_gen, fresh);
                out
            }
            Err(err) => {
                guard.finish_err(err.clone());
                Err(err)
            }
        }
    }
}

static CACHE: ContentCache<Shared<Content>> = ContentCache::new();
/// 정지 캡처에 예외적으로 포함할(보이는) 우리 핀 창 `CGWindowID` 목록.
static PIN_WINDOW_IDS: Mutex<Vec<u32>> = Mutex::new(Vec::new());
/// 정지 캡처에 예외적으로 포함할(보이고 캡처 제외가 꺼진) 타이머 창 `CGWindowID` 목록.
static TIMER_INCLUDE_WINDOW_IDS: Mutex<Vec<u32>> = Mutex::new(Vec::new());
/// 정지 캡처에 예외적으로 포함할(설정·업데이트·지연 팝오버 등) 우리 앱 창 `CGWindowID` 목록.
static APP_SURFACE_WINDOW_IDS: Mutex<Vec<u32>> = Mutex::new(Vec::new());
/// 녹화(`excludingWindows`)에서 뺄(캡처 제외가 켜진) 타이머 창 `CGWindowID` 목록.
static RECORDER_EXCLUDE_WINDOW_IDS: Mutex<Vec<u32>> = Mutex::new(Vec::new());
static ASKED: AtomicBool = AtomicBool::new(false);
static WARMING: AtomicBool = AtomicBool::new(false);
static WARM_DIRTY: AtomicBool = AtomicBool::new(false);

struct WarmGuard;
impl Drop for WarmGuard {
    fn drop(&mut self) {
        WARMING.store(false, Ordering::SeqCst);
    }
}
/// 마지막 캡처의 모니터별 그림(정지 화면 창이 가져간다).
static IMAGES: Mutex<Vec<(u32, Shared<CFRetained<CGImage>>)>> = Mutex::new(Vec::new());

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

/// 화면 기록 권한이 있는지(묻지 않음).
pub fn has_permission() -> bool {
    CGPreflightScreenCaptureAccess()
}

/// 권한 요청 창을 한 번만 띄운다(시스템 설정에 앱을 올림). 이미 물었으면 false.
pub fn request_permission_once() -> bool {
    if ASKED.swap(true, Ordering::SeqCst) {
        return false;
    }
    CGRequestScreenCaptureAccess()
}

fn fetch_content() -> Result<Content, String> {
    let (tx, rx) = mpsc::channel::<Result<Shared<Retained<SCShareableContent>>, String>>();
    let block = RcBlock::new(move |content: *mut SCShareableContent, err: *mut NSError| {
        // SAFETY: SCK가 넘긴 포인터는 이 호출 동안 유효하다. retain으로 붙잡는다.
        let r = match unsafe { Retained::retain(content) } {
            Some(c) => Ok(Shared(c)),
            None => Err(unsafe { err.as_ref() }
                .map(|e| format!("SCShareableContent: {}", e.code()))
                .unwrap_or_else(|| "SCShareableContent: none".into())),
        };
        let _ = tx.send(r);
    });
    // SAFETY: 처리기는 'static이고 SCK가 복사해 둔다.
    unsafe {
        SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(false, false, &block)
    };
    let content = rx
        .recv_timeout(WAIT)
        .map_err(|_| "SCShareableContent timeout".to_string())??
        .0;
    let pid = std::process::id() as i32;
    // SAFETY: 읽기 전용 속성들.
    unsafe {
        let displays = content
            .displays()
            .iter()
            .map(|d| (d.displayID(), d))
            .collect();
        let me = content.applications().iter().find(|a| a.processID() == pid);
        let pin_ids = PIN_WINDOW_IDS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let timer_inc = TIMER_INCLUDE_WINDOW_IDS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let app_inc = APP_SURFACE_WINDOW_IDS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let rec_exc = RECORDER_EXCLUDE_WINDOW_IDS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let pin_windows = if pin_ids.is_empty()
            && timer_inc.is_empty()
            && app_inc.is_empty()
            && rec_exc.is_empty()
        {
            Vec::new()
        } else {
            content
                .windows()
                .iter()
                .filter_map(|w| {
                    let wid = w.windowID();
                    (pin_ids.contains(&wid)
                        || timer_inc.contains(&wid)
                        || app_inc.contains(&wid)
                        || rec_exc.contains(&wid))
                    .then_some((wid, w))
                })
                .collect()
        };
        let own_windows = if me.is_none() {
            content
                .windows()
                .iter()
                .filter_map(|w| {
                    let owned = w.owningApplication().is_some_and(|a| a.processID() == pid);
                    let wid = w.windowID();
                    owned.then_some((wid, w))
                })
                .collect()
        } else {
            Vec::new()
        };
        Ok(Content {
            displays,
            me,
            pin_windows,
            own_windows,
        })
    }
}

fn capture_one(
    display: &SCDisplay,
    me: Option<&Retained<SCRunningApplication>>,
    except_pins: &[Retained<SCWindow>],
    fallback_exclude: &[Retained<SCWindow>],
    w: u32,
    h: u32,
    source_rect: Option<CGRect>,
) -> mpsc::Receiver<Result<RawShot, String>> {
    let (tx, rx) = mpsc::channel();
    // SAFETY: 필터·설정은 만든 뒤 SCK에 넘기기만 한다. 처리기는 'static.
    unsafe {
        let filter = match me {
            Some(a) => {
                let apps = NSArray::from_retained_slice(std::slice::from_ref(a));
                let wins: Retained<NSArray<SCWindow>> = if except_pins.is_empty() {
                    NSArray::new()
                } else {
                    NSArray::from_retained_slice(except_pins)
                };
                SCContentFilter::initWithDisplay_excludingApplications_exceptingWindows(
                    SCContentFilter::alloc(),
                    display,
                    &apps,
                    &wins,
                )
            }
            None => {
                // `me` 조회 실패 시에도 자사 PID 창 목록으로 폴백 제외해 ReadOnly 확대·HUD 창 자가 오염을 막는다.
                let exc: Retained<NSArray<SCWindow>> = if fallback_exclude.is_empty() {
                    NSArray::new()
                } else {
                    NSArray::from_retained_slice(fallback_exclude)
                };
                SCContentFilter::initWithDisplay_excludingWindows(
                    SCContentFilter::alloc(),
                    display,
                    &exc,
                )
            }
        };
        let config = SCStreamConfiguration::new();
        config.setWidth(w as usize);
        config.setHeight(h as usize);
        if let Some(r) = source_rect {
            config.setSourceRect(r);
        }
        config.setShowsCursor(false);
        config.setPixelFormat(u32::from_be_bytes(*b"BGRA"));
        config.setColorSpaceName(objc2_core_graphics::kCGColorSpaceSRGB);
        config.setCaptureResolution(SCCaptureResolutionType::Best);
        let asked = Instant::now();
        let block = RcBlock::new(move |img: *mut CGImage, err: *mut NSError| {
            let r = match NonNull::new(img) {
                Some(img) => {
                    let sck_ms = ms(asked.elapsed());
                    // SAFETY: SCK가 넘긴 그림은 이 호출 동안 유효하다. retain만 수행해 SCK 직렬 콜백 큐 점유를 즉시 끝낸다.
                    let image = CFRetained::retain(img);
                    Ok(RawShot {
                        image: Shared(image),
                        sck_ms,
                    })
                }
                None => Err(err
                    .as_ref()
                    .map(|e| format!("SCScreenshotManager: {}", e.code()))
                    .unwrap_or_else(|| "SCScreenshotManager: none".into())),
            };
            let _ = tx.send(r);
        });
        SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(
            &filter,
            &config,
            Some(&block),
        );
    }
    rx
}

/// 녹화용 공유 가능한 디스플레이 — 받아 둔 내용 목록에서(없으면 새로 받는다).
pub(crate) fn shareable_display(display: u32) -> Result<Retained<SCDisplay>, String> {
    CACHE.get_or_fetch_with(
        |c| c.0.displays.iter().any(|(id, _)| *id == display),
        |c| {
            c.0.displays
                .iter()
                .find(|(id, _)| *id == display)
                .map(|(_, d)| d.clone())
                .ok_or_else(|| "display not shareable".to_string())
        },
        || fetch_content().map(Shared),
    )
}

/// 확대 시작 시 디스플레이와 자사 앱 핸들을 단일 조회로 가져온다.
/// 자사 앱이 누락된 경우 추가 재시도 없이 즉시 오류를 반환한다.
pub(crate) fn resolve_zoom_shareables_with<T, D, M>(
    cache: &ContentCache<T>,
    has_display: impl Fn(&T) -> bool,
    extract_display: impl Fn(&T) -> Result<D, String>,
    extract_me: impl Fn(&T) -> Option<M>,
    fetch: impl FnOnce() -> Result<T, String>,
) -> Result<(D, M), String> {
    cache.get_or_fetch_with(
        |c| has_display(c) && extract_me(c).is_some(),
        |c| {
            let display = extract_display(c)?;
            let me = extract_me(c)
                .ok_or_else(|| "zoom: cannot exclude self application from capture".to_string())?;
            Ok((display, me))
        },
        fetch,
    )
}

/// 실시간 확대용 대상 디스플레이와 자사 앱 핸들을 단일 캐시/조회로 함께 확보한다.
pub(crate) fn shareable_display_and_me(
    display: u32,
) -> Result<(Retained<SCDisplay>, Retained<SCRunningApplication>), String> {
    resolve_zoom_shareables_with(
        &CACHE,
        |c| c.0.displays.iter().any(|(id, _)| *id == display),
        |c| {
            c.0.displays
                .iter()
                .find(|(id, _)| *id == display)
                .map(|(_, d)| d.clone())
                .ok_or_else(|| "display not shareable".to_string())
        },
        |c| c.0.me.clone(),
        || fetch_content().map(Shared),
    )
}

/// 모니터마다 정지 이미지. 크기가 어긋나면(배율이 그 사이 바뀜) 실패로 알린다.
pub fn capture(layout: &MonitorLayout, space: &Space) -> Result<Vec<Frame>, String> {
    if !has_permission() {
        request_permission_once();
        return Err(NO_PERMISSION.into());
    }
    let mut include_ids = PIN_WINDOW_IDS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    include_ids.extend(
        TIMER_INCLUDE_WINDOW_IDS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .copied(),
    );
    include_ids.extend(
        APP_SURFACE_WINDOW_IDS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .copied(),
    );
    let need_displays = |c: &Content| {
        layout.monitors.iter().all(|m| {
            space
                .screen_of(m.bounds)
                .is_some_and(|s| c.displays.iter().any(|(id, _)| *id == s.display))
        })
    };
    let need_pins = |c: &Content| {
        include_ids
            .iter()
            .all(|id| c.pin_windows.iter().any(|(wid, _)| wid == id))
    };

    struct CaptureSnapshot {
        me: Option<Retained<SCRunningApplication>>,
        except_pins: Vec<Retained<SCWindow>>,
        fallback_exclude: Vec<Retained<SCWindow>>,
        targets: Vec<(u32, ink_domain::geometry::PhysRect, Retained<SCDisplay>)>,
    }

    let extract_snapshot = |c: &Content| -> Result<CaptureSnapshot, String> {
        let except_pins: Vec<Retained<SCWindow>> = c
            .pin_windows
            .iter()
            .filter(|(wid, _)| include_ids.contains(wid))
            .map(|(_, w)| w.clone())
            .collect();
        let fallback_exclude: Vec<Retained<SCWindow>> = if c.me.is_none() {
            c.own_windows
                .iter()
                .filter(|(wid, _)| !include_ids.contains(wid))
                .map(|(_, w)| w.clone())
                .collect()
        } else {
            Vec::new()
        };
        let targets = layout
            .monitors
            .iter()
            .map(|m| {
                let s = space.screen_of(m.bounds).ok_or("monitor not in space")?;
                let (_, d) = c
                    .displays
                    .iter()
                    .find(|(id, _)| *id == s.display)
                    .ok_or("display not shareable")?;
                Ok::<_, String>((m.id, m.bounds, d.clone()))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(CaptureSnapshot {
            me: c.me.clone(),
            except_pins,
            fallback_exclude,
            targets,
        })
    };

    let CaptureSnapshot {
        me,
        except_pins,
        fallback_exclude,
        targets,
    } = CACHE.get_or_fetch_with(
        |c| can_reuse_cached_content(c.0.me.is_some()) && need_displays(&c.0) && need_pins(&c.0),
        |c| extract_snapshot(&c.0),
        || fetch_content().map(Shared),
    )?;

    let jobs: Vec<_> = targets
        .into_iter()
        .map(|(id, b, d)| {
            (
                id,
                b,
                capture_one(
                    &d,
                    me.as_ref(),
                    &except_pins,
                    &fallback_exclude,
                    b.w as u32,
                    b.h as u32,
                    None,
                ),
            )
        })
        .collect();
    let recv_and_decode = |rx: mpsc::Receiver<Result<RawShot, String>>| -> Result<Shot, String> {
        let raw = rx
            .recv_timeout(WAIT)
            .map_err(|_| "capture timeout".to_string())??;
        decode_shot(raw)
    };
    let decoded: Vec<(u32, ink_domain::geometry::PhysRect, Result<Shot, String>)> =
        if jobs.len() <= 1 {
            jobs.into_iter()
                .map(|(id, b, rx)| (id, b, recv_and_decode(rx)))
                .collect()
        } else {
            std::thread::scope(|s| {
                let mut iter = jobs.into_iter();
                let (first_id, first_b, first_rx) = iter.next().expect("jobs.len() >= 2");
                let handles: Vec<_> = iter
                    .map(|(id, b, rx)| s.spawn(move || (id, b, recv_and_decode(rx))))
                    .collect();
                let first = (first_id, first_b, recv_and_decode(first_rx));
                let mut results = Vec::with_capacity(handles.len() + 1);
                results.push(first);
                for h in handles {
                    let item = h.join().unwrap_or_else(|_| {
                        (
                            0,
                            ink_domain::geometry::PhysRect::new(0, 0, 0, 0),
                            Err("capture worker panicked".into()),
                        )
                    });
                    results.push(item);
                }
                results
            })
        };

    let mut out = Vec::with_capacity(decoded.len());
    let mut images = Vec::with_capacity(decoded.len());
    for (id, b, res) in decoded {
        let shot = res?;
        let (w, h) = (shot.w, shot.h);
        if (w, h) != (b.w as u32, b.h as u32) {
            // 다음 진입에서 내용 목록을 다시 받게
            CACHE.invalidate();
            return Err(format!("frame size {w}x{h} != monitor {}x{}", b.w, b.h));
        }
        log::debug!(
            "capture monitor {id} {w}x{h}: sck {:.0} ms, convert {:.0} ms",
            shot.sck_ms,
            shot.convert_ms
        );
        images.push((id, shot.image));
        out.push(Frame {
            monitor_id: id,
            width: w,
            height: h,
            bgra: std::sync::Arc::new(shot.bgra),
        });
    }
    *IMAGES.lock().unwrap_or_else(|e| e.into_inner()) = images;
    Ok(out)
}

/// 정수 포인트 경계로 바깥 정렬한 SCK 영역 캡처 명세.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AlignedRegionCapture {
    /// 디스플레이 로컬 포인트 좌표(정수 경계).
    pub source_pt: crate::coords::RectF,
    /// 1:1 출력 픽셀 크기(`source_pt * scale`).
    pub capture_w: u32,
    pub capture_h: u32,
    /// 캡처 결과 버퍼가 덮는 가상 화면 물리 사각형.
    pub captured_bounds: ink_domain::geometry::PhysRect,
}

/// 소수점 `sourceRect`로 인한 SCK 재샘플링을 피하기 위해 물리 사각형을 정수 포인트 경계로 바깥 정렬한다.
/// 정수 배율이 아니거나 모니터 논리 크기가 정수로 떨어지지 않으면 `None`(전체 캡처 후 자르기 폴백).
pub(crate) fn align_region_capture(
    monitor_bounds: ink_domain::geometry::PhysRect,
    scale: f64,
    rect: ink_domain::geometry::PhysRect,
) -> Option<AlignedRegionCapture> {
    if monitor_bounds.intersect(&rect) != Some(rect) || rect.is_empty() {
        return None;
    }
    if !scale.is_finite() || scale < 1.0 || (scale - scale.round()).abs() > 1e-6 {
        return None;
    }
    let scale_i = scale.round() as i32;
    if scale_i <= 0 || monitor_bounds.w % scale_i != 0 || monitor_bounds.h % scale_i != 0 {
        return None;
    }
    let rel_x0 = rect.x - monitor_bounds.x;
    let rel_y0 = rect.y - monitor_bounds.y;
    let rel_x1 = rel_x0 + rect.w;
    let rel_y1 = rel_y0 + rect.h;
    let pt_x0 = rel_x0 / scale_i;
    let pt_y0 = rel_y0 / scale_i;
    let pt_x1 = (rel_x1 + scale_i - 1) / scale_i;
    let pt_y1 = (rel_y1 + scale_i - 1) / scale_i;
    let pt_w = pt_x1 - pt_x0;
    let pt_h = pt_y1 - pt_y0;
    let capture_w = u32::try_from(pt_w * scale_i).ok()?;
    let capture_h = u32::try_from(pt_h * scale_i).ok()?;
    let captured_bounds = ink_domain::geometry::PhysRect::new(
        monitor_bounds.x + pt_x0 * scale_i,
        monitor_bounds.y + pt_y0 * scale_i,
        capture_w as i32,
        capture_h as i32,
    );
    Some(AlignedRegionCapture {
        source_pt: crate::coords::RectF::new(pt_x0 as f64, pt_y0 as f64, pt_w as f64, pt_h as f64),
        capture_w,
        capture_h,
        captured_bounds,
    })
}

/// 지정한 모니터 안의 물리 사각형만 `sourceRect`로 찍는다(스크롤 캡처용 — `IMAGES` 캐시를 건드리지 않는다).
pub fn capture_region(
    monitor: &ink_domain::geometry::Monitor,
    rect: ink_domain::geometry::PhysRect,
    space: &Space,
) -> Result<Vec<u8>, String> {
    if !has_permission() {
        request_permission_once();
        return Err(NO_PERMISSION.into());
    }
    if monitor.bounds.intersect(&rect) != Some(rect) || rect.is_empty() {
        return Err("capture region outside monitor".into());
    }
    let mut include_ids = PIN_WINDOW_IDS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    include_ids.extend(
        TIMER_INCLUDE_WINDOW_IDS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .copied(),
    );
    include_ids.extend(
        APP_SURFACE_WINDOW_IDS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .copied(),
    );

    let s = space
        .screen_of(monitor.bounds)
        .ok_or("monitor not in space")?;
    let need_ok = |c: &Content| {
        can_reuse_cached_content(c.me.is_some())
            && c.displays.iter().any(|(id, _)| *id == s.display)
            && include_ids
                .iter()
                .all(|id| c.pin_windows.iter().any(|(wid, _)| wid == id))
    };
    let extract = |c: &Content| -> Result<_, String> {
        let except_pins: Vec<Retained<SCWindow>> = c
            .pin_windows
            .iter()
            .filter(|(wid, _)| include_ids.contains(wid))
            .map(|(_, w)| w.clone())
            .collect();
        let fallback_exclude: Vec<Retained<SCWindow>> = if c.me.is_none() {
            c.own_windows
                .iter()
                .filter(|(wid, _)| !include_ids.contains(wid))
                .map(|(_, w)| w.clone())
                .collect()
        } else {
            Vec::new()
        };
        let (_, d) = c
            .displays
            .iter()
            .find(|(id, _)| *id == s.display)
            .ok_or("display not shareable")?;
        Ok((c.me.clone(), except_pins, fallback_exclude, d.clone()))
    };
    let (me, except_pins, fallback_exclude, d) = CACHE.get_or_fetch_with(
        |c| need_ok(&c.0),
        |c| extract(&c.0),
        || fetch_content().map(Shared),
    )?;

    if let Some(aligned) = align_region_capture(monitor.bounds, s.scale, rect) {
        let src = CGRect::new(
            CGPoint::new(aligned.source_pt.x, aligned.source_pt.y),
            CGSize::new(aligned.source_pt.w, aligned.source_pt.h),
        );
        let rx = capture_one(
            &d,
            me.as_ref(),
            &except_pins,
            &fallback_exclude,
            aligned.capture_w,
            aligned.capture_h,
            Some(src),
        );
        let raw = rx
            .recv_timeout(WAIT)
            .map_err(|_| "capture timeout".to_string())??;
        let shot = decode_shot(raw)?;
        if (shot.w, shot.h) == (aligned.capture_w, aligned.capture_h) {
            if aligned.captured_bounds == rect {
                return Ok(shot.bgra);
            }
            let (_, _, cropped) = ink_domain::image::crop(
                &[ink_domain::image::FrameRef {
                    bounds: aligned.captured_bounds,
                    w: shot.w,
                    h: shot.h,
                    bgra: &shot.bgra,
                }],
                rect,
            );
            return Ok(cropped);
        }
    }
    // 비정수 배율 등으로 정수 포인트 정렬이 안 되거나 SCK 결과 크기가 다르면 전체 모니터 캡처 후 자르기로 폴백한다.
    let frames = capture(&MonitorLayout::new(vec![monitor.clone()]), space)?;
    clear_images();
    let frame = frames
        .into_iter()
        .find(|f| f.monitor_id == monitor.id)
        .ok_or("monitor frame missing")?;
    let (_, _, cropped) = ink_domain::image::crop(
        &[ink_domain::image::FrameRef {
            bounds: monitor.bounds,
            w: frame.width,
            h: frame.height,
            bgra: &frame.bgra,
        }],
        rect,
    );
    Ok(cropped)
}

/// 마지막 캡처의 그 모니터 그림(크기가 같을 때만). 한 번 가져가면 비운다.
pub(crate) fn take_image(monitor: u32, w: u32, h: u32) -> Option<CFRetained<CGImage>> {
    let mut g = IMAGES.lock().unwrap_or_else(|e| e.into_inner());
    let i = g.iter().position(|(id, _)| *id == monitor)?;
    let img = g.swap_remove(i).1 .0;
    (CGImage::width(Some(&img)) == w as usize && CGImage::height(Some(&img)) == h as usize)
        .then_some(img)
}

/// 쥐고 있던 그림을 놓는다(모드 끝).
pub fn clear_images() {
    IMAGES.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

fn all_tracked_window_ids() -> Vec<u32> {
    let mut ids = PIN_WINDOW_IDS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    ids.extend(
        TIMER_INCLUDE_WINDOW_IDS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .copied(),
    );
    ids.extend(
        APP_SURFACE_WINDOW_IDS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .copied(),
    );
    ids.extend(
        RECORDER_EXCLUDE_WINDOW_IDS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .copied(),
    );
    ids.sort_unstable();
    ids.dedup();
    ids
}

/// 내용 목록을 미리 받아 둔다(첫 진입이 수십 ms 늦지 않게). 권한이 없거나 이미 있거나 받는 중이면 그대로.
pub fn warm() {
    let valid_cached =
        CACHE.peek(|c| c.is_some_and(|c| can_reuse_cached_content(c.0.me.is_some())));
    if !has_permission() || valid_cached || WARMING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        let _guard = WarmGuard;
        let t = Instant::now();
        match CACHE.get_or_fetch_with(
            |c| can_reuse_cached_content(c.0.me.is_some()),
            |_| Ok(()),
            || fetch_content().map(Shared),
        ) {
            Ok(()) => {
                log::debug!("shareable content warmed in {:.0} ms", ms(t.elapsed()));
            }
            Err(e) => log::debug!("shareable content warm failed: {e}"),
        }
        while WARM_DIRTY.swap(false, Ordering::SeqCst) {
            let tracked = all_tracked_window_ids();
            let _ = CACHE.get_or_fetch_with(
                |c| {
                    can_reuse_cached_content(c.0.me.is_some())
                        && tracked
                            .iter()
                            .all(|id| c.0.pin_windows.iter().any(|(wid, _)| wid == id))
                },
                |_| Ok(()),
                || fetch_content().map(Shared),
            );
        }
    });
}

/// 디스플레이가 바뀌면 다음 캡처에서 내용 목록을 새로 받는다.
pub fn invalidate() {
    CACHE.invalidate();
}

pub(crate) fn should_warm_if_cached(
    has_permission: bool,
    cache_populated: bool,
    cache_valid_and_has_ids: bool,
) -> bool {
    has_permission && cache_populated && !cache_valid_and_has_ids
}

fn spawn_warm_window_ids() {
    if WARMING.swap(true, Ordering::SeqCst) {
        WARM_DIRTY.store(true, Ordering::SeqCst);
        return;
    }
    std::thread::spawn(|| {
        let _guard = WarmGuard;
        loop {
            WARM_DIRTY.store(false, Ordering::SeqCst);
            let tracked = all_tracked_window_ids();
            if let Err(e) = CACHE.get_or_fetch_with(
                |c| {
                    can_reuse_cached_content(c.0.me.is_some())
                        && tracked
                            .iter()
                            .all(|id| c.0.pin_windows.iter().any(|(wid, _)| wid == id))
                },
                |_| Ok(()),
                || fetch_content().map(Shared),
            ) {
                log::debug!("shareable content window warm failed: {e}");
            }
            if !WARM_DIRTY.load(Ordering::SeqCst) {
                break;
            }
        }
    });
}

/// 이미 `SCShareableContent` 캐시가 채워진 세션에서만 백그라운드 예열을 수행한다.
/// 미예열 세션에서 트레이 열기만으로 macOS 권한 재확인 팝업이 뜨는 것을 막는다.
fn warm_window_ids_if_cached(ids: &[u32]) {
    if ids.is_empty() {
        return;
    }
    let (cache_populated, already_cached) = CACHE.peek(|g| match g {
        Some(c) => {
            let ready = can_reuse_cached_content(c.0.me.is_some())
                && ids
                    .iter()
                    .all(|id| c.0.pin_windows.iter().any(|(wid, _)| wid == id));
            (true, ready)
        }
        None => (false, false),
    });
    if !should_warm_if_cached(has_permission(), cache_populated, already_cached) {
        return;
    }
    spawn_warm_window_ids();
}

/// 현재 화면에 보이는 핀 창 `CGWindowID` 목록을 갱신한다.
/// 보이는 핀이 생기면 백그라운드에서 `SCShareableContent`를 다시 예열해 F1 진입 지연을 0으로 유지한다.
pub fn set_visible_pin_windows(mut ids: Vec<u32>) {
    ids.sort_unstable();
    ids.dedup();
    let changed = {
        let mut g = PIN_WINDOW_IDS.lock().unwrap_or_else(|e| e.into_inner());
        if *g == ids {
            false
        } else {
            *g = ids.clone();
            true
        }
    };
    if changed {
        warm_window_ids_if_cached(&ids);
    }
}

/// 캡처 제외가 꺼진(`excludeFromCapture == false`) 타이머 창 `CGWindowID` 목록을 갱신한다.
pub fn set_timer_capture_windows(mut ids: Vec<u32>) {
    ids.sort_unstable();
    ids.dedup();
    let changed = {
        let mut g = TIMER_INCLUDE_WINDOW_IDS
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if *g == ids {
            false
        } else {
            *g = ids.clone();
            true
        }
    };
    if changed {
        warm_window_ids_if_cached(&ids);
    }
}

/// 정지 캡처에 예외적으로 포함할 우리 앱 창(설정·업데이트·임시 메뉴) `CGWindowID` 목록을 갱신한다.
pub fn set_app_surface_windows(mut ids: Vec<u32>) {
    ids.sort_unstable();
    ids.dedup();
    let changed = {
        let mut g = APP_SURFACE_WINDOW_IDS
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if *g == ids {
            false
        } else {
            *g = ids.clone();
            true
        }
    };
    if changed {
        warm_window_ids_if_cached(&ids);
    }
}

/// 녹화(`excludingWindows`)에서 뺄 타이머 창 `CGWindowID` 목록을 동기화한다.
pub(crate) fn set_recorder_exclude_ids(mut ids: Vec<u32>) {
    ids.sort_unstable();
    ids.dedup();
    let changed = {
        let mut g = RECORDER_EXCLUDE_WINDOW_IDS
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if *g == ids {
            false
        } else {
            *g = ids.clone();
            true
        }
    };
    if changed {
        warm_window_ids_if_cached(&ids);
    }
}

/// 요청한 `CGWindowID` 목록에 해당하는 `SCWindow` 객체들을 캐시 또는 `SCShareableContent`에서 꺼낸다.
pub(crate) fn windows_for_ids(ids: &[u32]) -> Result<Vec<Retained<SCWindow>>, String> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let has_all = |c: &Content| {
        ids.iter()
            .all(|id| c.pin_windows.iter().any(|(wid, _)| wid == id))
    };
    let extract = |c: &Content| -> Vec<Retained<SCWindow>> {
        c.pin_windows
            .iter()
            .filter(|(wid, _)| ids.contains(wid))
            .map(|(_, w)| w.clone())
            .collect()
    };
    CACHE.get_or_fetch_with(
        |c| has_all(&c.0),
        |c| Ok(extract(&c.0)),
        || fetch_content().map(Shared),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coords::RectF;
    use ink_domain::geometry::PhysRect;

    #[test]
    fn 자사앱_핸들_폴백_스냅샷은_캐시로_재사용하지_않는다() {
        assert!(!can_reuse_cached_content(false));
        assert!(can_reuse_cached_content(true));
    }

    #[test]
    fn 정수_포인트_바깥_정렬이_소수_영역과_경계와_비정수_배율을_처리한다() {
        let primary = PhysRect::new(0, 0, 3024, 1964);

        // 1) 2x 짝수 rect -> 패딩 없이 1:1
        let even = align_region_capture(primary, 2.0, PhysRect::new(100, 200, 400, 600)).unwrap();
        assert_eq!(even.source_pt, RectF::new(50.0, 100.0, 200.0, 300.0));
        assert_eq!((even.capture_w, even.capture_h), (400, 600));
        assert_eq!(even.captured_bounds, PhysRect::new(100, 200, 400, 600));

        // 2) 2x 홀수 크기 rect(실기 재현 사각형 424,270,1527,1711) -> 바깥 정수 pt 정렬
        let odd_size = align_region_capture(
            PhysRect::new(0, 0, 3840, 2160),
            2.0,
            PhysRect::new(424, 270, 1527, 1711),
        )
        .unwrap();
        assert_eq!(odd_size.source_pt, RectF::new(212.0, 135.0, 764.0, 856.0));
        assert_eq!((odd_size.capture_w, odd_size.capture_h), (1528, 1712));
        assert_eq!(
            odd_size.captured_bounds,
            PhysRect::new(424, 270, 1528, 1712)
        );

        // 3) 2x 홀수 원점 + 홀수 크기 -> 왼쪽/위도 내림, 오른쪽/아래도 올림 (425+101=526 -> 263pt, 271+201=472 -> 236pt)
        let odd_origin =
            align_region_capture(primary, 2.0, PhysRect::new(425, 271, 101, 201)).unwrap();
        assert_eq!(odd_origin.source_pt, RectF::new(212.0, 135.0, 51.0, 101.0));
        assert_eq!((odd_origin.capture_w, odd_origin.capture_h), (102, 202));
        assert_eq!(
            odd_origin.captured_bounds,
            PhysRect::new(424, 270, 102, 202)
        );

        // 4) 1x 배율 -> 그대로
        let one_x = align_region_capture(
            PhysRect::new(3024, 0, 1920, 1080),
            1.0,
            PhysRect::new(3100, 50, 333, 445),
        )
        .unwrap();
        assert_eq!(one_x.source_pt, RectF::new(76.0, 50.0, 333.0, 445.0));
        assert_eq!((one_x.capture_w, one_x.capture_h), (333, 445));
        assert_eq!(one_x.captured_bounds, PhysRect::new(3100, 50, 333, 445));

        // 5) 보조 모니터(음수 원점 포함) 우하단 경계 -> 모니터 밖으로 넘치지 않는다
        let left_2x = PhysRect::new(-3840, 0, 3840, 2160);
        let edge = align_region_capture(left_2x, 2.0, PhysRect::new(-101, 2059, 101, 101)).unwrap();
        assert_eq!(edge.source_pt, RectF::new(1869.0, 1029.0, 51.0, 51.0));
        assert_eq!(
            left_2x.intersect(&edge.captured_bounds),
            Some(edge.captured_bounds)
        );
        assert_eq!(
            edge.captured_bounds
                .intersect(&PhysRect::new(-101, 2059, 101, 101)),
            Some(PhysRect::new(-101, 2059, 101, 101))
        );

        // 6) 비정수 배율 또는 모니터 밖/빈 사각형 -> None(폴백)
        assert_eq!(
            align_region_capture(
                PhysRect::new(0, 0, 1500, 900),
                1.5,
                PhysRect::new(10, 10, 100, 100)
            ),
            None
        );
        assert_eq!(
            align_region_capture(primary, 2.0, PhysRect::new(-1, 0, 100, 100)),
            None
        );
        assert_eq!(
            align_region_capture(primary, 2.0, PhysRect::new(10, 10, 0, 100)),
            None
        );
    }

    #[test]
    fn 정렬된_영역에서_자른_결과가_원본_사각형과_바이트_단위로_같다() {
        let monitor = PhysRect::new(0, 0, 400, 300);
        let rect = PhysRect::new(21, 17, 73, 55);
        let aligned = align_region_capture(monitor, 2.0, rect).unwrap();
        assert_eq!(aligned.captured_bounds, PhysRect::new(20, 16, 74, 56));

        let full: Vec<u8> = (0..monitor.h)
            .flat_map(|y| {
                (0..monitor.w).flat_map(move |x| {
                    [
                        ((x * 7 + y) & 0xFF) as u8,
                        ((y * 13) & 0xFF) as u8,
                        ((x ^ y) & 0xFF) as u8,
                        255,
                    ]
                })
            })
            .collect();
        let (_, _, direct_crop) = ink_domain::image::crop(
            &[ink_domain::image::FrameRef {
                bounds: monitor,
                w: monitor.w as u32,
                h: monitor.h as u32,
                bgra: &full,
            }],
            rect,
        );
        let (_, _, aligned_buf) = ink_domain::image::crop(
            &[ink_domain::image::FrameRef {
                bounds: monitor,
                w: monitor.w as u32,
                h: monitor.h as u32,
                bgra: &full,
            }],
            aligned.captured_bounds,
        );
        let (_, _, from_aligned) = ink_domain::image::crop(
            &[ink_domain::image::FrameRef {
                bounds: aligned.captured_bounds,
                w: aligned.capture_w,
                h: aligned.capture_h,
                bgra: &aligned_buf,
            }],
            rect,
        );
        assert_eq!(from_aligned, direct_crop);
    }

    #[derive(Clone)]
    struct FakeContent {
        display_id: u32,
        has_me: bool,
    }

    #[test]
    fn 동시_조회_요청은_단일_획득으로_병합된다() {
        use std::sync::{atomic::AtomicUsize, Arc, Barrier};

        let cache = Arc::new(ContentCache::<FakeContent>::new());
        let fetches = Arc::new(AtomicUsize::new(0));
        let barrier = Arc::new(Barrier::new(2));

        let mut handles = Vec::new();
        for _ in 0..2 {
            let cache = cache.clone();
            let fetches = fetches.clone();
            let barrier = barrier.clone();
            handles.push(std::thread::spawn(move || {
                barrier.wait();
                cache.get_or_fetch_with(
                    |c| c.display_id == 1 && c.has_me,
                    |c| Ok(c.display_id),
                    || {
                        fetches.fetch_add(1, Ordering::SeqCst);
                        std::thread::sleep(Duration::from_millis(80));
                        Ok(FakeContent {
                            display_id: 1,
                            has_me: true,
                        })
                    },
                )
            }));
        }

        for h in handles {
            assert_eq!(h.join().unwrap(), Ok(1));
        }
        assert_eq!(
            fetches.load(Ordering::SeqCst),
            1,
            "동시 미스는 외부 조회 1회로 병합되어야 한다"
        );
    }

    #[test]
    fn 조회_대기중에도_캐시_잠금을_점유하지_않고_교착하지_않는다() {
        use std::sync::{Arc, Barrier};

        let cache = Arc::new(ContentCache::<FakeContent>::new());
        let started = Arc::new(Barrier::new(2));
        let done_tx = cache.clone();
        let started_bg = started.clone();

        let fetcher = std::thread::spawn(move || {
            done_tx.get_or_fetch_with(
                |c| c.display_id == 7,
                |c| Ok(c.display_id),
                || {
                    started_bg.wait();
                    // fetch 내부에서 캐시를 읽기 조회해도 교착하지 않아야 한다.
                    let seen = done_tx.peek(|c| c.is_some());
                    assert!(!seen);
                    std::thread::sleep(Duration::from_millis(150));
                    Ok(FakeContent {
                        display_id: 7,
                        has_me: true,
                    })
                },
            )
        });

        started.wait();
        let t0 = Instant::now();
        let peeked = cache.peek(|c| c.is_some());
        let peek_elapsed = t0.elapsed();
        assert!(!peeked);
        assert!(
            peek_elapsed <= Duration::from_millis(50),
            "XPC 대기 중 캐시 잠금 점유가 너무 긺: {peek_elapsed:?}"
        );

        assert_eq!(fetcher.join().unwrap(), Ok(7));
        assert!(cache.peek(|c| c.is_some_and(|v| v.display_id == 7)));
    }

    #[test]
    fn 자사_앱_누락시_재조회는_한_번만_수행한다() {
        use std::sync::atomic::AtomicUsize;

        let cache = ContentCache::<FakeContent>::new();
        let fetches = AtomicUsize::new(0);
        let res = resolve_zoom_shareables_with(
            &cache,
            |c| c.display_id == 1 && c.has_me,
            |c| {
                if c.display_id == 1 {
                    Ok(c.display_id)
                } else {
                    Err("missing display".into())
                }
            },
            |c| c.has_me.then_some(42u32),
            || {
                fetches.fetch_add(1, Ordering::SeqCst);
                Ok(FakeContent {
                    display_id: 1,
                    has_me: false,
                })
            },
        );
        assert!(
            res.is_err(),
            "자사 앱 제외 대상을 찾지 못하면 실패해야 한다"
        );
        assert_eq!(
            fetches.load(Ordering::SeqCst),
            1,
            "자사 앱 누락 시 전체 조회는 1회만 수행해야 한다"
        );
    }

    #[test]
    fn 동시_조회_실패는_대기자에게_전파되어_재조회하지_않는다() {
        use std::sync::{atomic::AtomicUsize, Arc, Barrier};

        let cache = Arc::new(ContentCache::<FakeContent>::new());
        let fetches = Arc::new(AtomicUsize::new(0));
        let started = Arc::new(Barrier::new(2));

        let fetcher_cache = cache.clone();
        let fetcher_wait_cache = cache.clone();
        let fetcher_fetches = fetches.clone();
        let fetcher_started = started.clone();
        let fetcher = std::thread::spawn(move || {
            fetcher_cache.get_or_fetch_with(
                |c| c.display_id == 1 && c.has_me,
                |c| Ok(c.display_id),
                || {
                    fetcher_fetches.fetch_add(1, Ordering::SeqCst);
                    fetcher_started.wait();
                    assert!(
                        fetcher_wait_cache.wait_for_in_flight_waiters(1, Duration::from_secs(5)),
                        "두 번째 스레드가 진행 중인 조회 대기에 들어가야 한다"
                    );
                    Err("SCShareableContent timeout".to_string())
                },
            )
        });

        started.wait();
        let waiter_res = cache.get_or_fetch_with(
            |c| c.display_id == 1 && c.has_me,
            |c| Ok(c.display_id),
            || {
                fetches.fetch_add(1, Ordering::SeqCst);
                Err("unexpected second fetch".to_string())
            },
        );

        assert_eq!(
            fetcher.join().unwrap(),
            Err("SCShareableContent timeout".to_string())
        );
        assert_eq!(waiter_res, Err("SCShareableContent timeout".to_string()));
        assert_eq!(
            fetches.load(Ordering::SeqCst),
            1,
            "동시 조회가 실패하면 대기자도 같은 실패를 받고 재조회하지 않아야 한다"
        );

        let recovered = cache.get_or_fetch_with(
            |c| c.display_id == 1 && c.has_me,
            |c| Ok(c.display_id),
            || {
                fetches.fetch_add(1, Ordering::SeqCst);
                Ok(FakeContent {
                    display_id: 1,
                    has_me: true,
                })
            },
        );
        assert_eq!(recovered, Ok(1));
        assert_eq!(
            fetches.load(Ordering::SeqCst),
            2,
            "실패는 다음 세대 호출까지 캐시되지 않고 재시도되어야 한다"
        );
    }

    #[test]
    fn 예열과_포그라운드_동시_조회는_단일_획득으로_병합된다() {
        use std::sync::{atomic::AtomicUsize, Arc, Barrier};

        let cache = Arc::new(ContentCache::<FakeContent>::new());
        let fetches = Arc::new(AtomicUsize::new(0));
        let barrier = Arc::new(Barrier::new(2));

        let warm_cache = cache.clone();
        let warm_fetches = fetches.clone();
        let warm_barrier = barrier.clone();
        let warmer = std::thread::spawn(move || {
            warm_barrier.wait();
            warm_cache.get_or_fetch_with(
                |c| c.has_me,
                |_| Ok(()),
                || {
                    warm_fetches.fetch_add(1, Ordering::SeqCst);
                    std::thread::sleep(Duration::from_millis(80));
                    Ok(FakeContent {
                        display_id: 3,
                        has_me: true,
                    })
                },
            )
        });

        barrier.wait();
        let fg = cache.get_or_fetch_with(
            |c| c.display_id == 3 && c.has_me,
            |c| Ok(c.display_id),
            || {
                fetches.fetch_add(1, Ordering::SeqCst);
                Ok(FakeContent {
                    display_id: 3,
                    has_me: true,
                })
            },
        );

        assert_eq!(warmer.join().unwrap(), Ok(()));
        assert_eq!(fg, Ok(3));
        assert_eq!(
            fetches.load(Ordering::SeqCst),
            1,
            "예열과 포그라운드 동시 조회는 단일 획득으로 병합되어야 한다"
        );
    }

    #[test]
    fn 캐시가_채워진_세션에서만_표면_창_예열을_허용한다() {
        assert!(!should_warm_if_cached(false, true, false));
        assert!(!should_warm_if_cached(true, false, false));
        assert!(!should_warm_if_cached(true, true, true));
        assert!(should_warm_if_cached(true, true, false));
    }
}
