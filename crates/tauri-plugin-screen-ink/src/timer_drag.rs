//! 타이머 위젯 창 120Hz 끌어 옮기기(macOS · Windows).
//!
//! 순수 세션·혼합 DPI 히스테리시스·자석 스냅 기하는 `ink_domain::window_drag::timer`에 두고,
//! 이 모듈은 전역 커서·단추 조회와 네이티브 창 배치 어댑터만 맡는다.

use crate::timer::{TimerBoundsPayload, TimerStore, PREFIX};
#[cfg(any(target_os = "macos", windows))]
use crate::timer::EVT_MODE_CHANGED;
pub use ink_domain::window_drag::timer::TimerDragSessions;
use tauri::{AppHandle, Emitter, Manager, Runtime, State, WebviewWindow};

#[cfg(any(target_os = "macos", windows))]
use ink_domain::window_drag::{
    timer::{decide, DragAnchor, DragSession, DragTick},
    MAX_DRAG, TICK,
};
#[cfg(any(target_os = "macos", windows))]
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
#[cfg(any(target_os = "macos", windows))]
use std::time::{Duration, Instant};

pub(crate) const EVT_DRAG_END: &str = "screen-ink://timer-drag-end";

#[cfg(target_os = "macos")]
mod host {
    use super::*;
    use ink_domain::geometry::LogicalRect;
    use ink_domain::window_drag::{
        timer::{compute_grab_ratio, compute_unmaximized_origin, snap_and_clamp_logical, LogicalScreen},
        SNAP_THRESHOLD_LOGICAL,
    };

    pub(super) fn button_down() -> bool {
        ink_platform_macos::display::left_button_down()
    }

    pub(super) fn cursor_logical() -> (f64, f64) {
        ink_platform_macos::display::cursor_pt()
    }

    pub(super) fn read_anchor<R: Runtime>(win: &WebviewWindow<R>) -> Option<(DragAnchor, Option<u32>)> {
        let ns = win.ns_window().ok()?;
        let f = ink_platform_macos::window::frame_logical(ns)?;
        let cur = cursor_logical();
        let ratio = compute_grab_ratio(cur, (f.x, f.y), (f.w, f.h));
        Some((
            DragAnchor {
                origin: (f.x, f.y),
                logical_size: (f.w, f.h),
                cursor: cur,
                grab_ratio: ratio,
            },
            None,
        ))
    }

    pub(super) fn restore_expanded_at_cursor<R: Runtime>(
        win: &WebviewWindow<R>,
        size: (f64, f64),
        ratio: (f64, f64),
        always_on_top: bool,
    ) -> Option<TimerBoundsPayload> {
        let cur = cursor_logical();
        let screens = ink_platform_macos::display::screens();
        let screen = screens
            .iter()
            .find(|s| {
                cur.0 >= s.frame.x
                    && cur.0 < s.frame.right()
                    && cur.1 >= s.frame.y
                    && cur.1 < s.frame.bottom()
            })
            .or_else(|| screens.iter().find(|s| s.primary))
            .or_else(|| screens.first())?;
        let work = (
            screen.visible.x,
            screen.visible.y,
            screen.visible.w,
            screen.visible.h,
        );
        let (ox, oy) = compute_unmaximized_origin(cur, size, work, ratio);
        let ns = win.ns_window().ok()?;
        ink_platform_macos::window::place_rect_logical(
            ns,
            ink_platform_macos::coords::RectF::new(ox, oy, size.0, size.1),
        );
        crate::chrome::apply_timer_chrome_for_mode(win, false, false);
        let level = if always_on_top {
            ink_platform_macos::window::PIN_LEVEL
        } else {
            ink_platform_macos::window::NORMAL_LEVEL
        };
        ink_platform_macos::window::set_window_level(ns, level);
        Some(TimerBoundsPayload {
            x: ox,
            y: oy,
            width: size.0,
            height: size.1,
        })
    }

    pub(super) fn follow_tick<R: Runtime>(
        app: &AppHandle<R>,
        win: &WebviewWindow<R>,
        label: &str,
        gen: u64,
        session: &DragSession,
    ) {
        let cur = cursor_logical();
        let origin = (
            session.anchor.origin.0 + (cur.0 - session.anchor.cursor.0),
            session.anchor.origin.1 + (cur.1 - session.anchor.cursor.1),
        );
        let store = app.state::<TimerStore>();
        if store.drags.advance(label, gen, origin, None) {
            if let Ok(ns) = win.ns_window() {
                let _ = ink_platform_macos::window::move_top_left_logical(ns, origin.0, origin.1);
            }
        }
    }

    pub(super) fn snap_after_drag<R: Runtime>(
        app: &AppHandle<R>,
        win: &WebviewWindow<R>,
        label: &str,
        _session: &DragSession,
    ) {
        if win.is_minimized().unwrap_or(false) {
            return;
        }
        let Ok(ns) = win.ns_window() else { return };
        let Some(f) = ink_platform_macos::window::frame_logical(ns) else { return };
        let screens: Vec<LogicalScreen> = ink_platform_macos::display::screens()
            .into_iter()
            .map(|s| LogicalScreen {
                frame: LogicalRect {
                    x: s.frame.x,
                    y: s.frame.y,
                    w: s.frame.w,
                    h: s.frame.h,
                },
                visible: LogicalRect {
                    x: s.visible.x,
                    y: s.visible.y,
                    w: s.visible.w,
                    h: s.visible.h,
                },
                primary: s.primary,
            })
            .collect();
        let mut others = Vec::new();
        for (lbl, w) in app.webview_windows() {
            if !lbl.starts_with(PREFIX) || lbl == label || w.is_minimized().unwrap_or(false) {
                continue;
            }
            if let Ok(ons) = w.ns_window() {
                if let Some(of) = ink_platform_macos::window::frame_logical(ons) {
                    others.push(LogicalRect {
                        x: of.x,
                        y: of.y,
                        w: of.w,
                        h: of.h,
                    });
                }
            }
        }
        let cur = LogicalRect {
            x: f.x,
            y: f.y,
            w: f.w,
            h: f.h,
        };
        if let Some(snapped) = snap_and_clamp_logical(cur, &screens, &others, SNAP_THRESHOLD_LOGICAL) {
            if (snapped.x - cur.x).abs() > 0.5 || (snapped.y - cur.y).abs() > 0.5 {
                let _ = ink_platform_macos::window::move_top_left_logical(ns, snapped.x, snapped.y);
            }
        }
    }

    pub(super) fn on_end<R: Runtime>(win: &WebviewWindow<R>) {
        crate::chrome::invalidate_macos_shadow(win);
    }
}

#[cfg(windows)]
mod host {
    use super::*;
    use crate::timer::{MIN_H, MIN_W};
    use ink_domain::geometry::{PhysPoint, PhysRect};
    use ink_domain::window_drag::{
        timer::{
            compute_grab_ratio, compute_unmaximized_origin,
            resolve_drag_position_with_dpi_hysteresis, snap_and_clamp_phys,
        },
        DPI_HYSTERESIS_PX, SNAP_THRESHOLD_LOGICAL,
    };

    pub(super) fn button_down() -> bool {
        ink_platform_windows::events::primary_button_down()
    }

    pub(super) fn read_anchor<R: Runtime>(win: &WebviewWindow<R>) -> Option<(DragAnchor, Option<u32>)> {
        let pos = win.outer_position().ok()?;
        let size = win.outer_size().ok()?;
        let center = PhysPoint {
            x: pos.x + (size.width as i32) / 2,
            y: pos.y + (size.height as i32) / 2,
        };
        let layout = crate::current_monitors();
        let mon = layout
            .monitor_at(center)
            .or_else(|| layout.nearest(center))
            .or_else(|| layout.primary());
        let scale = mon
            .map(|m| m.scale)
            .or_else(|| win.scale_factor().ok())
            .unwrap_or(1.0)
            .max(0.5);
        let logical_size = (
            (size.width as f64 / scale).max(MIN_W),
            (size.height as f64 / scale).max(MIN_H),
        );
        let cur = ink_platform_windows::screen::cursor_pos();
        let ratio = compute_grab_ratio(
            (cur.x as f64, cur.y as f64),
            (pos.x as f64, pos.y as f64),
            (size.width as f64, size.height as f64),
        );
        Some((
            DragAnchor {
                origin: (pos.x as f64, pos.y as f64),
                logical_size,
                cursor: (cur.x as f64, cur.y as f64),
                grab_ratio: ratio,
            },
            mon.map(|m| m.id),
        ))
    }

    pub(super) fn restore_expanded_at_cursor<R: Runtime>(
        win: &WebviewWindow<R>,
        size: (f64, f64),
        ratio: (f64, f64),
        always_on_top: bool,
    ) -> Option<TimerBoundsPayload> {
        let cur = ink_platform_windows::screen::cursor_pos();
        let layout = crate::current_monitors();
        let mon = layout
            .monitor_at(cur)
            .or_else(|| layout.nearest(cur))
            .or_else(|| layout.primary())?;
        let scale = mon.scale.max(0.5);
        let rw = (size.0.max(MIN_W) * scale).round();
        let rh = (size.1.max(MIN_H) * scale).round();
        let work = (
            mon.work.x as f64,
            mon.work.y as f64,
            mon.work.w as f64,
            mon.work.h as f64,
        );
        let (ox, oy) = compute_unmaximized_origin((cur.x as f64, cur.y as f64), (rw, rh), work, ratio);
        let px = ox.round() as i32;
        let py = oy.round() as i32;
        let pw = rw.round().max(1.0) as i32;
        let ph = rh.round().max(1.0) as i32;
        let _ = win.set_always_on_top(always_on_top);
        if let Ok(hwnd) = win.hwnd() {
            let h = hwnd.0 as isize;
            let _ = ink_platform_windows::events::move_window_nosize(h, px, py, always_on_top);
            let _ = ink_platform_windows::events::set_window_rect_atomic(h, px, py, pw, ph, always_on_top);
        }
        crate::chrome::apply_timer_chrome_for_mode(win, false, false);
        Some(TimerBoundsPayload {
            x: px as f64 / scale,
            y: py as f64 / scale,
            width: pw as f64 / scale,
            height: ph as f64 / scale,
        })
    }

    pub(super) fn follow_tick<R: Runtime>(
        app: &AppHandle<R>,
        win: &WebviewWindow<R>,
        label: &str,
        gen: u64,
        session: &DragSession,
    ) {
        let cur = ink_platform_windows::screen::cursor_pos();
        let layout = crate::current_monitors();
        let Some((rect, mon_id, scale_changed)) = resolve_drag_position_with_dpi_hysteresis(
            cur,
            session.anchor.grab_ratio,
            session.anchor.logical_size,
            &layout,
            session.prev_monitor_id,
            DPI_HYSTERESIS_PX,
        ) else {
            return;
        };
        let store = app.state::<TimerStore>();
        if store
            .drags
            .advance(label, gen, (rect.x as f64, rect.y as f64), Some(mon_id))
        {
            if let Ok(hwnd) = win.hwnd() {
                let h = hwnd.0 as isize;
                if scale_changed {
                    let _ = ink_platform_windows::events::move_window_nosize(h, rect.x, rect.y, session.always_on_top);
                    let _ = ink_platform_windows::events::set_window_rect_atomic(
                        h,
                        rect.x,
                        rect.y,
                        rect.w,
                        rect.h,
                        session.always_on_top,
                    );
                } else {
                    let _ = ink_platform_windows::events::move_window_to(h, rect.x, rect.y);
                }
            }
        }
    }

    pub(super) fn snap_after_drag<R: Runtime>(
        app: &AppHandle<R>,
        win: &WebviewWindow<R>,
        label: &str,
        session: &DragSession,
    ) {
        if win.is_minimized().unwrap_or(false) {
            return;
        }
        let (Ok(pos), Ok(size)) = (win.outer_position(), win.outer_size()) else { return };
        if crate::timer::is_minimized_phys_frame(pos.x, pos.y, size.width as i32, size.height as i32) {
            return;
        }
        let cur = PhysRect::new(pos.x, pos.y, size.width as i32, size.height as i32);
        let layout = crate::current_monitors();
        let mut others = Vec::new();
        for (lbl, w) in app.webview_windows() {
            if !lbl.starts_with(PREFIX) || lbl == label || w.is_minimized().unwrap_or(false) {
                continue;
            }
            if let (Ok(opos), Ok(osize)) = (w.outer_position(), w.outer_size()) {
                if !crate::timer::is_minimized_phys_frame(opos.x, opos.y, osize.width as i32, osize.height as i32) {
                    others.push(PhysRect::new(opos.x, opos.y, osize.width as i32, osize.height as i32));
                }
            }
        }
        let Some(snapped) = snap_and_clamp_phys(
            cur,
            session.anchor.logical_size,
            &layout,
            &others,
            SNAP_THRESHOLD_LOGICAL,
        ) else {
            return;
        };
        if snapped != cur {
            if let Ok(hwnd) = win.hwnd() {
                let h = hwnd.0 as isize;
                let _ = ink_platform_windows::events::move_window_nosize(h, snapped.x, snapped.y, session.always_on_top);
                let _ = ink_platform_windows::events::set_window_rect_atomic(
                    h,
                    snapped.x,
                    snapped.y,
                    snapped.w,
                    snapped.h,
                    session.always_on_top,
                );
            }
        }
    }

    pub(super) fn on_end<R: Runtime>(_win: &WebviewWindow<R>) {}
}

#[cfg(any(target_os = "macos", windows))]
fn spawn_ticker<R: Runtime>(app: &AppHandle<R>, store: TimerStore, label: String, gen: u64) {
    let busy = Arc::new(AtomicBool::new(false));
    let thread_app = app.clone();
    let thread_store = store.clone();
    let lbl_thread = label.clone();
    let spawned = std::thread::Builder::new()
        .name("ink-timer-drag".into())
        .spawn(move || loop {
            std::thread::sleep(TICK);
            let Some(session) = thread_store.drags.get(&lbl_thread, gen) else {
                break;
            };
            if session.started.elapsed() >= MAX_DRAG + Duration::from_secs(2) {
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
                thread_store.drags.finish(&lbl_thread, Some(gen));
                break;
            }
        });
    if let Err(e) = spawned {
        log::warn!("timer {label} drag ticker failed: {e}");
        end_on_main(app, &label, Some(gen));
    }
}

#[cfg(any(target_os = "macos", windows))]
fn tick_on_main<R: Runtime>(app: &AppHandle<R>, label: &str, gen: u64) {
    let store = app.state::<TimerStore>();
    let Some(session) = store.drags.get(label, gen) else {
        return;
    };
    let Some(win) = app.get_webview_window(label) else {
        store.drags.finish(label, Some(gen));
        return;
    };
    if decide(&session, host::button_down(), Instant::now()) == DragTick::End {
        end_on_main(app, label, Some(gen));
        return;
    }
    host::follow_tick(app, &win, label, gen, &session);
}

pub(crate) fn end_on_main<R: Runtime>(app: &AppHandle<R>, label: &str, gen: Option<u64>) {
    let store = app.state::<TimerStore>();
    let Some(session) = store.drags.finish(label, gen) else {
        return;
    };
    let Some(win) = app.get_webview_window(label) else {
        return;
    };
    #[cfg(any(target_os = "macos", windows))]
    {
        if !store.is_expanded(label) {
            host::snap_after_drag(app, &win, label, &session);
        }
        host::on_end(&win);
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    let _ = session;
    if let Some(frame) = crate::timer::capture_saved_frame(&win) {
        store.record_frame_if_not_expanded(label, frame);
    }
    let bounds = crate::timer::current_logical_bounds(&win).unwrap_or(TimerBoundsPayload {
        x: 0.0,
        y: 0.0,
        width: crate::timer::DEFAULT_W,
        height: crate::timer::DEFAULT_H,
    });
    let _ = app.emit_to(label, EVT_DRAG_END, bounds);
}

#[tauri::command]
pub async fn timer_drag_start<R: Runtime>(
    app: AppHandle<R>,
    window: WebviewWindow<R>,
    store: State<'_, TimerStore>,
    unmaximize_ratio_x: Option<f64>,
    unmaximize_ratio_y: Option<f64>,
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
        store_c.resizes.cancel(&lbl_c);

        #[cfg(not(any(target_os = "macos", windows)))]
        {
            let _ = (win, unmaximize_ratio_x, unmaximize_ratio_y);
            let _ = h.emit_to(&lbl_c, EVT_DRAG_END, TimerBoundsPayload {
                x: 0.0,
                y: 0.0,
                width: crate::timer::DEFAULT_W,
                height: crate::timer::DEFAULT_H,
            });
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
                let _ = h.emit_to(&lbl_c, EVT_DRAG_END, bounds);
                return Ok(());
            }

            if let Some(restored) = store_c.take_expand_restore_for_drag(&lbl_c) {
                let size = restored
                    .saved_frame
                    .map(|f| (f.log_w, f.log_h))
                    .unwrap_or((crate::timer::DEFAULT_W, crate::timer::DEFAULT_H));
                let ratio = (
                    unmaximize_ratio_x.unwrap_or(0.5),
                    unmaximize_ratio_y.unwrap_or(0.08),
                );
                if let Some(bounds) =
                    host::restore_expanded_at_cursor(&win, size, ratio, restored.always_on_top)
                {
                    let payload = crate::timer::TimerModeResult {
                        mode: restored.target_mode,
                        pre_expand_mode: restored.target_mode,
                        x: bounds.x,
                        y: bounds.y,
                        width: bounds.width,
                        height: bounds.height,
                        always_on_top: restored.always_on_top,
                    };
                    let _ = h.emit_to(&lbl_c, EVT_MODE_CHANGED, payload);
                }
            }

            let Some((anchor, mon_id)) = host::read_anchor(&win) else {
                return Err("timer frame unavailable".into());
            };
            let always_on_top = store_c.always_on_top(&lbl_c);
            let gen = store_c
                .drags
                .begin(&lbl_c, anchor, mon_id, always_on_top, Instant::now());
            spawn_ticker(h, store_c.clone(), lbl_c, gen);
            Ok(())
        }
    })
    .await?
}

#[tauri::command]
pub async fn timer_drag_end<R: Runtime>(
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
