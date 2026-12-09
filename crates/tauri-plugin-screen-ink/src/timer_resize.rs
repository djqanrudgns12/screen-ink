//! 타이머 위젯 창 120Hz 8방향 자유 리사이즈(macOS · Windows).
//!
//! - 반대편 모서리 고정(opposite-edge anchoring)과 최소 크기(220×124)·작업 영역 클램프를 순수 계산으로 보장한다.
//! - Windows에서 `resizable(false)` + 투명 캔버스를 유지한 채 단일 `SetWindowPos`로 8방향 리사이즈를 수행해
//!   `WS_THICKFRAME` 유령 테두리와 리사이즈 지터를 동시에 제거한다.

use crate::timer::{TimerBoundsPayload, TimerStore, TimerWindowMode, MIN_H, MIN_W, PREFIX};
use ink_domain::geometry::{LogicalRect, Monitor, PhysPoint, PhysRect};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, Runtime, State, WebviewWindow};

#[cfg(any(target_os = "macos", windows))]
const TICK: Duration = Duration::from_millis(8);
const MAX_RESIZE: Duration = Duration::from_secs(30);
pub(crate) const EVT_RESIZE_END: &str = "screen-ink://timer-resize-end";

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum TimerResizeDir {
    #[serde(rename = "n", alias = "North")]
    N,
    #[serde(rename = "s", alias = "South")]
    S,
    #[serde(rename = "e", alias = "East")]
    E,
    #[serde(rename = "w", alias = "West")]
    W,
    #[serde(rename = "nw", alias = "NorthWest")]
    Nw,
    #[serde(rename = "ne", alias = "NorthEast")]
    Ne,
    #[serde(rename = "sw", alias = "SouthWest")]
    Sw,
    #[serde(rename = "se", alias = "SouthEast")]
    Se,
}

impl TimerResizeDir {
    pub const fn has_north(self) -> bool {
        matches!(self, Self::N | Self::Nw | Self::Ne)
    }

    pub const fn has_south(self) -> bool {
        matches!(self, Self::S | Self::Sw | Self::Se)
    }

    pub const fn has_west(self) -> bool {
        matches!(self, Self::W | Self::Nw | Self::Sw)
    }

    pub const fn has_east(self) -> bool {
        matches!(self, Self::E | Self::Ne | Self::Se)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct ResizeSession {
    pub gen: u64,
    pub dir: TimerResizeDir,
    #[allow(dead_code)]
    pub monitor: Monitor,
    pub start_rect_l: LogicalRect,
    pub work_rect_l: LogicalRect,
    pub start_cursor_l: (f64, f64),
    pub last_rect_l: LogicalRect,
    pub last_phys: PhysRect,
    pub always_on_top: bool,
    pub started: Instant,
}

#[derive(Clone, Default)]
pub struct TimerResizeSessions {
    inner: Arc<Mutex<HashMap<String, ResizeSession>>>,
    next_gen: Arc<AtomicU64>,
}

impl TimerResizeSessions {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, ResizeSession>> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn begin(
        &self,
        label: &str,
        dir: TimerResizeDir,
        monitor: Monitor,
        start_rect_l: LogicalRect,
        work_rect_l: LogicalRect,
        start_cursor_l: (f64, f64),
        start_phys: PhysRect,
        always_on_top: bool,
        now: Instant,
    ) -> u64 {
        let gen = self.next_gen.fetch_add(1, Ordering::SeqCst) + 1;
        self.lock().insert(
            label.to_string(),
            ResizeSession {
                gen,
                dir,
                monitor,
                start_rect_l,
                work_rect_l,
                start_cursor_l,
                last_rect_l: start_rect_l,
                last_phys: start_phys,
                always_on_top,
                started: now,
            },
        );
        gen
    }

    pub(crate) fn get(&self, label: &str, gen: u64) -> Option<ResizeSession> {
        self.lock().get(label).cloned().filter(|s| s.gen == gen)
    }

    pub(crate) fn apply_step(
        &self,
        label: &str,
        gen: u64,
        rect_l: LogicalRect,
        phys: PhysRect,
    ) -> bool {
        let mut g = self.lock();
        let Some(s) = g.get_mut(label).filter(|s| s.gen == gen) else {
            return false;
        };
        if s.last_phys == phys {
            return false;
        }
        s.last_rect_l = rect_l;
        s.last_phys = phys;
        true
    }

    pub(crate) fn finish(&self, label: &str, gen: Option<u64>) -> Option<ResizeSession> {
        let mut g = self.lock();
        let matches = match (g.get(label), gen) {
            (Some(_), None) => true,
            (Some(s), Some(want)) => s.gen == want,
            (None, _) => false,
        };
        if matches {
            g.remove(label)
        } else {
            None
        }
    }

    pub(crate) fn cancel(&self, label: &str) -> bool {
        self.lock().remove(label).is_some()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ResizeTick {
    Continue,
    End,
}

pub(crate) fn decide(session: &ResizeSession, button_down: bool, now: Instant) -> ResizeTick {
    if !button_down || now.saturating_duration_since(session.started) >= MAX_RESIZE {
        ResizeTick::End
    } else {
        ResizeTick::Continue
    }
}

/// 8방향 리사이즈 논리 사각형을 순수 계산한다(반대편 모서리 고정 + 최소 크기 + 작업 영역 클램프).
pub(crate) fn compute_timer_resize_rect(
    dir: TimerResizeDir,
    start: LogicalRect,
    dx: f64,
    dy: f64,
    min_w: f64,
    min_h: f64,
    work: LogicalRect,
) -> LogicalRect {
    let min_w = min_w.max(1.0);
    let min_h = min_h.max(1.0);
    let start_left = start.x;
    let start_top = start.y;
    let start_right = start.x + start.w.max(min_w);
    let start_bottom = start.y + start.h.max(min_h);

    let (x, w) = if dir.has_west() {
        let anchor_right = start_right;
        let min_left = work.x.min(start_left);
        let max_left = (anchor_right - min_w).max(min_left);
        let nx = (start_left + dx).clamp(min_left, max_left);
        (nx, (anchor_right - nx).max(min_w))
    } else if dir.has_east() {
        let anchor_left = start_left;
        let max_right = (work.x + work.w).max(start_right);
        let min_right = anchor_left + min_w;
        let nr = (start_right + dx).clamp(min_right, max_right.max(min_right));
        (anchor_left, (nr - anchor_left).max(min_w))
    } else {
        (start_left, start.w.max(min_w))
    };

    let (y, h) = if dir.has_north() {
        let anchor_bottom = start_bottom;
        let min_top = work.y.min(start_top);
        let max_top = (anchor_bottom - min_h).max(min_top);
        let ny = (start_top + dy).clamp(min_top, max_top);
        (ny, (anchor_bottom - ny).max(min_h))
    } else if dir.has_south() {
        let anchor_top = start_top;
        let max_bottom = (work.y + work.h).max(start_bottom);
        let min_bottom = anchor_top + min_h;
        let nb = (start_bottom + dy).clamp(min_bottom, max_bottom.max(min_bottom));
        (anchor_top, (nb - anchor_top).max(min_h))
    } else {
        (start_top, start.h.max(min_h))
    };

    LogicalRect { x, y, w, h }
}

mod host {
    use super::*;

    #[cfg(any(target_os = "macos", windows))]
    pub(super) fn button_down() -> bool {
        #[cfg(target_os = "macos")]
        {
            ink_platform_macos::display::left_button_down()
        }
        #[cfg(windows)]
        {
            ink_platform_windows::events::primary_button_down()
        }
    }

    #[cfg(any(target_os = "macos", windows))]
    pub(super) fn cursor_logical(scale: f64) -> (f64, f64) {
        #[cfg(target_os = "macos")]
        {
            let _ = scale;
            ink_platform_macos::display::cursor_pt()
        }
        #[cfg(windows)]
        {
            let p = ink_platform_windows::screen::cursor_pos();
            let s = scale.max(0.5);
            (p.x as f64 / s, p.y as f64 / s)
        }
    }

    #[cfg(any(target_os = "macos", windows))]
    pub(super) fn read_start_geometry<R: Runtime>(
        win: &WebviewWindow<R>,
    ) -> Option<(Monitor, LogicalRect, LogicalRect, PhysRect)> {
        #[cfg(target_os = "macos")]
        {
            let ns = win.ns_window().ok()?;
            let log = ink_platform_macos::window::frame_logical(ns)?;
            let space = ink_platform_macos::space();
            let phys = ink_platform_macos::window::frame_phys(ns, &space).unwrap_or_default();
            let screens = ink_platform_macos::display::screens();
            let cx = log.x + log.w / 2.0;
            let cy = log.y + log.h / 2.0;
            let scr = screens
                .iter()
                .find(|s| cx >= s.frame.x && cx < s.frame.right() && cy >= s.frame.y && cy < s.frame.bottom())
                .or_else(|| screens.iter().find(|s| s.primary))
                .or_else(|| screens.first())?;
            let layout = crate::current_monitors();
            let center = PhysPoint {
                x: phys.x + phys.w / 2,
                y: phys.y + phys.h / 2,
            };
            let mon = layout
                .monitor_at(center)
                .or_else(|| layout.nearest(center))
                .or_else(|| layout.primary())
                .cloned()
                .unwrap_or(Monitor {
                    id: 0,
                    bounds: PhysRect::new(0, 0, scr.frame.w.round() as i32, scr.frame.h.round() as i32),
                    work: PhysRect::new(0, 0, scr.visible.w.round() as i32, scr.visible.h.round() as i32),
                    scale: scr.scale,
                    primary: scr.primary,
                });
            Some((
                mon,
                LogicalRect {
                    x: log.x,
                    y: log.y,
                    w: log.w,
                    h: log.h,
                },
                LogicalRect {
                    x: scr.visible.x,
                    y: scr.visible.y,
                    w: scr.visible.w,
                    h: scr.visible.h,
                },
                phys,
            ))
        }
        #[cfg(windows)]
        {
            let pos = win.outer_position().ok()?;
            let size = win.outer_size().ok()?;
            let phys = PhysRect::new(pos.x, pos.y, size.width as i32, size.height as i32);
            let center = PhysPoint {
                x: phys.x + phys.w / 2,
                y: phys.y + phys.h / 2,
            };
            let layout = crate::current_monitors();
            let mon = layout
                .monitor_at(center)
                .or_else(|| layout.nearest(center))
                .or_else(|| layout.primary())
                .cloned()?;
            let s = mon.scale.max(0.5);
            let start_l = LogicalRect {
                x: (phys.x - mon.bounds.x) as f64 / s,
                y: (phys.y - mon.bounds.y) as f64 / s,
                w: phys.w as f64 / s,
                h: phys.h as f64 / s,
            };
            let work_l = LogicalRect {
                x: (mon.work.x - mon.bounds.x) as f64 / s,
                y: (mon.work.y - mon.bounds.y) as f64 / s,
                w: mon.work.w as f64 / s,
                h: mon.work.h as f64 / s,
            };
            Some((mon, start_l, work_l, phys))
        }
    }

    #[cfg(any(target_os = "macos", windows))]
    pub(super) fn logical_to_phys(mon: &Monitor, r: LogicalRect) -> PhysRect {
        #[cfg(target_os = "macos")]
        {
            let _ = mon;
            let space = ink_platform_macos::space();
            space.rect_to_phys(ink_platform_macos::coords::RectF::new(r.x, r.y, r.w, r.h))
        }
        #[cfg(windows)]
        {
            let s = mon.scale.max(0.5);
            PhysRect::new(
                (mon.bounds.x as f64 + r.x * s).round() as i32,
                (mon.bounds.y as f64 + r.y * s).round() as i32,
                (r.w * s).round().max(1.0) as i32,
                (r.h * s).round().max(1.0) as i32,
            )
        }
    }

    #[cfg(any(target_os = "macos", windows))]
    pub(super) fn place<R: Runtime>(
        win: &WebviewWindow<R>,
        rect_l: LogicalRect,
        phys: PhysRect,
        always_on_top: bool,
    ) {
        #[cfg(target_os = "macos")]
        {
            let _ = (phys, always_on_top);
            if let Ok(ns) = win.ns_window() {
                let _ = ink_platform_macos::window::place_rect_logical(
                    ns,
                    ink_platform_macos::coords::RectF::new(rect_l.x, rect_l.y, rect_l.w, rect_l.h),
                );
            }
        }
        #[cfg(windows)]
        {
            let _ = rect_l;
            if let Ok(hwnd) = win.hwnd() {
                let _ = ink_platform_windows::events::set_window_rect_atomic(
                    hwnd.0 as isize,
                    phys.x,
                    phys.y,
                    phys.w,
                    phys.h,
                    always_on_top,
                );
            }
        }
    }
}

#[cfg(any(target_os = "macos", windows))]
fn spawn_ticker<R: Runtime>(app: &AppHandle<R>, store: TimerStore, label: String, gen: u64) {
    use std::sync::atomic::AtomicBool;
    let busy = Arc::new(AtomicBool::new(false));
    let thread_app = app.clone();
    let thread_store = store.clone();
    let lbl_thread = label.clone();
    let spawned = std::thread::Builder::new()
        .name("ink-timer-resize".into())
        .spawn(move || loop {
            std::thread::sleep(TICK);
            let Some(session) = thread_store.resizes.get(&lbl_thread, gen) else {
                break;
            };
            if session.started.elapsed() >= MAX_RESIZE + Duration::from_secs(2) {
                let end_app = thread_app.clone();
                let end_lbl = lbl_thread.clone();
                let _ = thread_app.run_on_main_thread(move || {
                    end_on_main(&end_app, &end_lbl, Some(gen));
                });
                break;
            }
            if busy.swap(true, Ordering::AcqRel) {
                continue;
            }
            let busy_tick = busy.clone();
            let h = thread_app.clone();
            let lbl_tick = lbl_thread.clone();
            if thread_app
                .run_on_main_thread(move || {
                    tick_on_main(&h, &lbl_tick, gen);
                    busy_tick.store(false, Ordering::Release);
                })
                .is_err()
            {
                thread_store.resizes.finish(&lbl_thread, Some(gen));
                break;
            }
        });
    if let Err(e) = spawned {
        log::warn!("timer {label} resize ticker failed: {e}");
        end_on_main(app, &label, Some(gen));
    }
}

#[cfg(any(target_os = "macos", windows))]
fn tick_on_main<R: Runtime>(app: &AppHandle<R>, label: &str, gen: u64) {
    let store = app.state::<TimerStore>();
    let Some(session) = store.resizes.get(label, gen) else {
        return;
    };
    let Some(win) = app.get_webview_window(label) else {
        store.resizes.finish(label, Some(gen));
        return;
    };
    if decide(&session, host::button_down(), Instant::now()) == ResizeTick::End {
        end_on_main(app, label, Some(gen));
        return;
    }
    let cur = host::cursor_logical(session.monitor.scale);
    let dx = cur.0 - session.start_cursor_l.0;
    let dy = cur.1 - session.start_cursor_l.1;
    let rect_l = compute_timer_resize_rect(
        session.dir,
        session.start_rect_l,
        dx,
        dy,
        MIN_W,
        MIN_H,
        session.work_rect_l,
    );
    let phys = host::logical_to_phys(&session.monitor, rect_l);
    if store.resizes.apply_step(label, gen, rect_l, phys) {
        host::place(&win, rect_l, phys, session.always_on_top);
    }
}

pub(crate) fn end_on_main<R: Runtime>(app: &AppHandle<R>, label: &str, gen: Option<u64>) {
    let store = app.state::<TimerStore>();
    if store.resizes.finish(label, gen).is_none() {
        return;
    }
    let Some(win) = app.get_webview_window(label) else {
        return;
    };
    #[cfg(target_os = "macos")]
    crate::chrome::invalidate_macos_shadow(&win);

    if let Some(frame) = crate::timer::capture_saved_frame(&win) {
        store.record_frame_if_not_expanded(label, frame);
    }
    let bounds = crate::timer::current_logical_bounds(&win).unwrap_or(TimerBoundsPayload {
        x: 0.0,
        y: 0.0,
        width: crate::timer::DEFAULT_W,
        height: crate::timer::DEFAULT_H,
    });
    let _ = app.emit_to(label, EVT_RESIZE_END, bounds);
}

#[tauri::command]
pub async fn timer_resize_start<R: Runtime>(
    app: AppHandle<R>,
    window: WebviewWindow<R>,
    store: State<'_, TimerStore>,
    dir: TimerResizeDir,
) -> Result<(), String> {
    let label = window.label().to_string();
    if !label.starts_with(PREFIX) {
        return Err("timer command called from non-timer window".into());
    }
    let store_c = store.inner().clone();
    let lbl_c = label.clone();
    crate::on_main_thread(&app, move |h| {
        let Some(win) = h.get_webview_window(&lbl_c) else {
            return Err("timer window gone".to_string());
        };
        store_c.drags.cancel(&lbl_c);

        let mode = store_c.window_mode(&lbl_c);
        if matches!(mode, TimerWindowMode::Maximized | TimerWindowMode::Fullscreen) {
            let bounds = crate::timer::current_logical_bounds(&win).unwrap_or(TimerBoundsPayload {
                x: 0.0,
                y: 0.0,
                width: crate::timer::DEFAULT_W,
                height: crate::timer::DEFAULT_H,
            });
            let _ = h.emit_to(&lbl_c, EVT_RESIZE_END, bounds);
            return Ok(());
        }

        #[cfg(not(any(target_os = "macos", windows)))]
        {
            let _ = dir;
            let bounds = crate::timer::current_logical_bounds(&win).unwrap_or(TimerBoundsPayload {
                x: 0.0,
                y: 0.0,
                width: crate::timer::DEFAULT_W,
                height: crate::timer::DEFAULT_H,
            });
            let _ = h.emit_to(&lbl_c, EVT_RESIZE_END, bounds);
            return Ok(());
        }

        #[cfg(any(target_os = "macos", windows))]
        {
            if !host::button_down() {
                let bounds = crate::timer::current_logical_bounds(&win).unwrap_or(TimerBoundsPayload {
                    x: 0.0,
                    y: 0.0,
                    width: crate::timer::DEFAULT_W,
                    height: crate::timer::DEFAULT_H,
                });
                let _ = h.emit_to(&lbl_c, EVT_RESIZE_END, bounds);
                return Ok(());
            }

            let Some((mon, start_rect_l, work_rect_l, start_phys)) =
                host::read_start_geometry(&win)
            else {
                return Err("timer geometry unavailable".into());
            };
            let start_cursor_l = host::cursor_logical(mon.scale);
            let always_on_top = store_c.always_on_top(&lbl_c);
            let gen = store_c.resizes.begin(
                &lbl_c,
                dir,
                mon,
                start_rect_l,
                work_rect_l,
                start_cursor_l,
                start_phys,
                always_on_top,
                Instant::now(),
            );
            spawn_ticker(h, store_c.clone(), lbl_c, gen);
            Ok(())
        }
    })
    .await?
}

#[tauri::command]
pub async fn timer_resize_end<R: Runtime>(
    app: AppHandle<R>,
    window: WebviewWindow<R>,
) -> Result<(), String> {
    let label = window.label().to_string();
    if !label.starts_with(PREFIX) {
        return Err("timer command called from non-timer window".into());
    }
    crate::on_main_thread(&app, move |h| {
        end_on_main(h, &label, None);
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: LogicalRect = LogicalRect {
        x: 300.0,
        y: 200.0,
        w: 560.0,
        h: 380.0,
    };
    const WORK: LogicalRect = LogicalRect {
        x: 0.0,
        y: 25.0,
        w: 1440.0,
        h: 875.0,
    };

    #[test]
    fn 리사이즈_8방향_모두_반대편_모서리를_고정한채_크기를_변경한다() {
        let start_right = START.x + START.w;
        let start_bottom = START.y + START.h;

        // West: right 고정
        let w = compute_timer_resize_rect(TimerResizeDir::W, START, -80.0, 40.0, MIN_W, MIN_H, WORK);
        assert_eq!(w.x, 220.0);
        assert_eq!(w.x + w.w, start_right);
        assert_eq!(w.y, START.y);
        assert_eq!(w.h, START.h);

        // NorthWest: right + bottom 동시 고정
        let nw = compute_timer_resize_rect(TimerResizeDir::Nw, START, 50.0, 60.0, MIN_W, MIN_H, WORK);
        assert_eq!(nw.x, 350.0);
        assert_eq!(nw.y, 260.0);
        assert_eq!(nw.x + nw.w, start_right);
        assert_eq!(nw.y + nw.h, start_bottom);

        // NorthEast: left + bottom 고정
        let ne = compute_timer_resize_rect(TimerResizeDir::Ne, START, 100.0, -50.0, MIN_W, MIN_H, WORK);
        assert_eq!(ne.x, START.x);
        assert_eq!(ne.y, 150.0);
        assert_eq!(ne.w, 660.0);
        assert_eq!(ne.y + ne.h, start_bottom);

        // SouthWest: right + top 고정
        let sw = compute_timer_resize_rect(TimerResizeDir::Sw, START, -40.0, 90.0, MIN_W, MIN_H, WORK);
        assert_eq!(sw.x, 260.0);
        assert_eq!(sw.x + sw.w, start_right);
        assert_eq!(sw.y, START.y);
        assert_eq!(sw.h, 470.0);

        // SouthEast: left + top 고정
        let se = compute_timer_resize_rect(TimerResizeDir::Se, START, 70.0, 80.0, MIN_W, MIN_H, WORK);
        assert_eq!(se.x, START.x);
        assert_eq!(se.y, START.y);
        assert_eq!(se.w, 630.0);
        assert_eq!(se.h, 460.0);
    }

    #[test]
    fn 최소크기_클램프에서도_반대편_고정_모서리가_밀려나지_않는다() {
        let start_right = START.x + START.w;
        let start_bottom = START.y + START.h;

        let clamped_nw =
            compute_timer_resize_rect(TimerResizeDir::Nw, START, 900.0, 900.0, MIN_W, MIN_H, WORK);
        assert_eq!(clamped_nw.w, MIN_W);
        assert_eq!(clamped_nw.h, MIN_H);
        assert_eq!(clamped_nw.x + clamped_nw.w, start_right);
        assert_eq!(clamped_nw.y + clamped_nw.h, start_bottom);
    }

    #[test]
    fn 음수_좌표_보조_모니터에서도_작업영역_바깥으로_넘치지_않는다() {
        let neg_work = LogicalRect {
            x: -1920.0,
            y: 0.0,
            w: 1920.0,
            h: 1040.0,
        };
        let neg_start = LogicalRect {
            x: -1700.0,
            y: 120.0,
            w: 560.0,
            h: 380.0,
        };
        let r = compute_timer_resize_rect(
            TimerResizeDir::Nw,
            neg_start,
            -900.0,
            -500.0,
            MIN_W,
            MIN_H,
            neg_work,
        );
        assert_eq!(r.x, -1920.0);
        assert_eq!(r.y, 0.0);
        assert_eq!(r.x + r.w, neg_start.x + neg_start.w);
        assert_eq!(r.y + r.h, neg_start.y + neg_start.h);
    }
}
