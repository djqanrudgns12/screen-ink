//! 타이머 위젯 창 120Hz 8방향 자유 리사이즈(macOS · Windows).
//!
//! 반대편 모서리 고정·최소 크기·작업 영역 클램프 및 세션 관리는 `ink_domain::window_drag::timer_resize`에 두고,
//! 이 모듈은 전역 커서·단추 조회와 네이티브 창 크기 적용 어댑터만 맡는다.

use crate::timer::{TimerBoundsPayload, TimerStore, TimerWindowMode, PREFIX};
pub use ink_domain::window_drag::timer_resize::{TimerResizeDir, TimerResizeSessions};
use tauri::{AppHandle, Emitter, Manager, Runtime, State, WebviewWindow};

#[cfg(any(target_os = "macos", windows))]
use crate::timer::{MIN_H, MIN_W};
#[cfg(any(target_os = "macos", windows))]
use ink_domain::window_drag::{
    timer_resize::{compute_timer_resize_rect, decide, ResizeTick, MAX_RESIZE},
    TICK,
};
#[cfg(any(target_os = "macos", windows))]
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
#[cfg(any(target_os = "macos", windows))]
use std::time::{Duration, Instant};

pub(crate) const EVT_RESIZE_END: &str = "screen-ink://timer-resize-end";

#[cfg(any(target_os = "macos", windows))]
mod host {
    use ink_domain::geometry::{LogicalRect, Monitor, PhysPoint, PhysRect};
    use tauri::{Runtime, WebviewWindow};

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
