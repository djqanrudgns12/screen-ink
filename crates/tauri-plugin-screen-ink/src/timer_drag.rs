//! 타이머 위젯 창 120Hz 끌어 옮기기(macOS · Windows).
//!
//! - 창 테두리 없는 위젯 상단 바·빈 여백을 잡았을 때 전역 커서를 약 120Hz로 따라간다.
//! - 최대화/전체화면 상태에서 끌기를 시작하면 커서 비율 위치로 즉시 일반/위젯 크기로 복원(drag-to-unmaximize)한다.
//! - Windows 혼합 DPI 모니터 경계에서는 10px 히스테리시스로 크기 점프 진동을 막고,
//!   비고정 창의 `always_on_top` 상태를 오염시키지 않는다.

use crate::timer::{TimerBoundsPayload, TimerStore, TimerWindowMode, EVT_MODE_CHANGED, MIN_H, MIN_W, PREFIX};
#[cfg(any(target_os = "macos", test))]
use ink_domain::geometry::LogicalRect;
use ink_domain::geometry::{MonitorLayout, PhysPoint, PhysRect};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, Runtime, State, WebviewWindow};

#[cfg(any(target_os = "macos", windows))]
const TICK: Duration = Duration::from_millis(8);
const MAX_DRAG: Duration = Duration::from_secs(30);
pub(crate) const EVT_DRAG_END: &str = "screen-ink://timer-drag-end";
#[cfg(any(windows, test))]
pub(crate) const DPI_HYSTERESIS_PX: i32 = 10;
pub(crate) const SNAP_THRESHOLD_LOGICAL: f64 = 12.0;

pub(crate) fn compute_grab_ratio(cursor: (f64, f64), origin: (f64, f64), size: (f64, f64)) -> (f64, f64) {
    (
        ((cursor.0 - origin.0) / size.0.max(1.0)).clamp(0.0, 1.0),
        ((cursor.1 - origin.1) / size.1.max(1.0)).clamp(0.0, 1.0),
    )
}

#[cfg(any(windows, test))]
pub(crate) fn snap_and_clamp_phys(
    cur: PhysRect,
    logical_size: (f64, f64),
    layout: &MonitorLayout,
    others: &[PhysRect],
    threshold_logical: f64,
) -> Option<PhysRect> {
    if cur.is_empty() || layout.monitors.is_empty() {
        return None;
    }
    let center = PhysPoint {
        x: cur.x + cur.w / 2,
        y: cur.y + cur.h / 2,
    };
    let mon = layout
        .monitor_at(center)
        .or_else(|| layout.nearest(center))
        .or_else(|| layout.primary())?;
    let scale = mon.scale.max(0.5);
    let w = (logical_size.0.max(MIN_W) * scale).round().max(1.0) as i32;
    let h = (logical_size.1.max(MIN_H) * scale).round().max(1.0) as i32;
    let work = mon.work;
    let threshold = (threshold_logical * scale).round().max(8.0) as i32;
    let near_pad = (32.0 * scale).round().max(16.0) as i32;

    let mut x = cur.x;
    let mut y = cur.y;

    if (x - work.x).abs() <= threshold {
        x = work.x;
    } else if (x + w - work.right()).abs() <= threshold {
        x = work.right() - w;
    }

    if (y - work.y).abs() <= threshold {
        y = work.y;
    } else if (y + h - work.bottom()).abs() <= threshold {
        y = work.bottom() - h;
    }

    for o in others {
        if o.is_empty() {
            continue;
        }
        let y_near = y + h >= o.y - near_pad && y <= o.bottom() + near_pad;
        let x_near = x + w >= o.x - near_pad && x <= o.right() + near_pad;
        if y_near {
            if (x - o.right()).abs() <= threshold {
                x = o.right();
            } else if (x + w - o.x).abs() <= threshold {
                x = o.x - w;
            }
        }
        if x_near {
            if (y - o.bottom()).abs() <= threshold {
                y = o.bottom();
            } else if (y + h - o.y).abs() <= threshold {
                y = o.y - h;
            }
        }
    }

    let cw = w.min(work.w.max(1));
    let ch = h.min(work.h.max(1));
    let max_x = (work.right() - cw).max(work.x);
    let max_y = (work.bottom() - ch).max(work.y);
    Some(PhysRect::new(x.clamp(work.x, max_x), y.clamp(work.y, max_y), cw, ch))
}

#[cfg(any(target_os = "macos", test))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LogicalScreen {
    pub frame: LogicalRect,
    pub visible: LogicalRect,
    pub primary: bool,
}

#[cfg(any(target_os = "macos", test))]
fn select_logical_screen(screens: &[LogicalScreen], cx: f64, cy: f64) -> Option<LogicalScreen> {
    screens
        .iter()
        .find(|s| {
            cx >= s.frame.x
                && cx < s.frame.x + s.frame.w
                && cy >= s.frame.y
                && cy < s.frame.y + s.frame.h
        })
        .or_else(|| {
            screens.iter().min_by(|a, b| {
                let da = {
                    let dx = (a.frame.x - cx).max(0.0).max(cx - (a.frame.x + a.frame.w));
                    let dy = (a.frame.y - cy).max(0.0).max(cy - (a.frame.y + a.frame.h));
                    dx * dx + dy * dy
                };
                let db = {
                    let dx = (b.frame.x - cx).max(0.0).max(cx - (b.frame.x + b.frame.w));
                    let dy = (b.frame.y - cy).max(0.0).max(cy - (b.frame.y + b.frame.h));
                    dx * dx + dy * dy
                };
                da.total_cmp(&db)
            })
        })
        .or_else(|| screens.iter().find(|s| s.primary))
        .or_else(|| screens.first())
        .copied()
}

#[cfg(any(target_os = "macos", test))]
pub(crate) fn snap_and_clamp_logical(
    cur: LogicalRect,
    screens: &[LogicalScreen],
    others: &[LogicalRect],
    threshold: f64,
) -> Option<LogicalRect> {
    if cur.w <= 0.0 || cur.h <= 0.0 || screens.is_empty() {
        return None;
    }
    let scr = select_logical_screen(screens, cur.x + cur.w / 2.0, cur.y + cur.h / 2.0)?;
    let work = scr.visible;
    let w = cur.w.max(MIN_W).min(work.w.max(MIN_W));
    let h = cur.h.max(MIN_H).min(work.h.max(MIN_H));
    let mut x = cur.x;
    let mut y = cur.y;

    if (x - work.x).abs() <= threshold {
        x = work.x;
    } else if (x + w - (work.x + work.w)).abs() <= threshold {
        x = work.x + work.w - w;
    }

    if (y - work.y).abs() <= threshold {
        y = work.y;
    } else if (y + h - (work.y + work.h)).abs() <= threshold {
        y = work.y + work.h - h;
    }

    for o in others {
        if o.w <= 0.0 || o.h <= 0.0 {
            continue;
        }
        let y_near = y + h >= o.y - 32.0 && y <= o.y + o.h + 32.0;
        let x_near = x + w >= o.x - 32.0 && x <= o.x + o.w + 32.0;
        if y_near {
            if (x - (o.x + o.w)).abs() <= threshold {
                x = o.x + o.w;
            } else if (x + w - o.x).abs() <= threshold {
                x = o.x - w;
            }
        }
        if x_near {
            if (y - (o.y + o.h)).abs() <= threshold {
                y = o.y + o.h;
            } else if (y + h - o.y).abs() <= threshold {
                y = o.y - h;
            }
        }
    }

    let max_x = (work.x + work.w - w).max(work.x);
    let max_y = (work.y + work.h - h).max(work.y);
    Some(LogicalRect {
        x: x.clamp(work.x, max_x),
        y: y.clamp(work.y, max_y),
        w,
        h,
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DragAnchor {
    /// macOS: CG 전역 포인트 (x, y), Windows: 물리 px 원점 (x, y)
    pub origin: (f64, f64),
    /// macOS: 논리 크기 (w, h), Windows: 논리 크기 (w, h)
    pub logical_size: (f64, f64),
    /// macOS: 시작 커서 CG 포인트, Windows: 시작 커서 물리 px
    pub cursor: (f64, f64),
    /// Windows 혼합 DPI에서 커서가 창 안에서 잡은 상대 비율 (0..1 안팎)
    pub grab_ratio: (f64, f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DragSession {
    pub gen: u64,
    pub anchor: DragAnchor,
    pub prev_monitor_id: Option<u32>,
    pub always_on_top: bool,
    pub last_sent_origin: Option<(f64, f64)>,
    pub started: Instant,
}

#[derive(Clone, Default)]
pub struct TimerDragSessions {
    inner: Arc<Mutex<HashMap<String, DragSession>>>,
    next_gen: Arc<AtomicU64>,
}

impl TimerDragSessions {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, DragSession>> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn begin(
        &self,
        label: &str,
        anchor: DragAnchor,
        prev_monitor_id: Option<u32>,
        always_on_top: bool,
        now: Instant,
    ) -> u64 {
        let gen = self.next_gen.fetch_add(1, Ordering::SeqCst) + 1;
        self.lock().insert(
            label.to_string(),
            DragSession {
                gen,
                anchor,
                prev_monitor_id,
                always_on_top,
                last_sent_origin: None,
                started: now,
            },
        );
        gen
    }

    pub(crate) fn get(&self, label: &str, gen: u64) -> Option<DragSession> {
        self.lock().get(label).copied().filter(|s| s.gen == gen)
    }

    pub(crate) fn advance(&self, label: &str, gen: u64, origin: (f64, f64), monitor_id: Option<u32>) -> bool {
        let mut g = self.lock();
        let Some(s) = g.get_mut(label).filter(|s| s.gen == gen) else {
            return false;
        };
        let same = s
            .last_sent_origin
            .is_some_and(|l| (l.0 - origin.0).abs() < 0.1 && (l.1 - origin.1).abs() < 0.1)
            && s.prev_monitor_id == monitor_id;
        if same {
            return false;
        }
        s.last_sent_origin = Some(origin);
        s.prev_monitor_id = monitor_id;
        true
    }

    pub(crate) fn finish(&self, label: &str, gen: Option<u64>) -> Option<DragSession> {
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
pub(crate) enum DragTick {
    Follow,
    End,
}

pub(crate) fn decide(session: &DragSession, button_down: bool, now: Instant) -> DragTick {
    if !button_down || now.saturating_duration_since(session.started) >= MAX_DRAG {
        DragTick::End
    } else {
        DragTick::Follow
    }
}

/// 최대화/전체화면 창을 끌기 시작할 때 커서 위치 아래로 복원할 좌상단 원점을 계산한다.
pub(crate) fn compute_unmaximized_origin(
    cursor: (f64, f64),
    restored_size: (f64, f64),
    work: (f64, f64, f64, f64),
    ratio: (f64, f64),
) -> (f64, f64) {
    let rw = restored_size.0.max(MIN_W);
    let rh = restored_size.1.max(MIN_H);
    let rx = ratio.0.clamp(0.1, 0.9);
    let ry = ratio.1.clamp(0.04, 0.5);
    let raw_x = cursor.0 - rw * rx;
    let raw_y = cursor.1 - rh * ry;
    let max_x = (work.0 + work.2 - rw).max(work.0);
    let max_y = (work.1 + work.3 - rh).max(work.1);
    (raw_x.clamp(work.0, max_x), raw_y.clamp(work.1, max_y))
}

/// Windows 혼합 DPI 모니터 경계에서 10px 히스테리시스를 적용해 새 창 물리 위치·크기와 활성 모니터를 구한다.
/// 반환: `(새 물리 Rect, 새 monitor.id, 배율 변경 여부)`.
#[allow(dead_code)]
pub(crate) fn resolve_drag_position_with_dpi_hysteresis(
    cursor_phys: PhysPoint,
    grab_ratio: (f64, f64),
    win_logical_size: (f64, f64),
    layout: &MonitorLayout,
    prev_monitor_id: Option<u32>,
    hysteresis_px: i32,
) -> Option<(PhysRect, u32, bool)> {
    let prev_mon = prev_monitor_id.and_then(|id| layout.monitors.iter().find(|m| m.id == id));
    let keep_prev = prev_mon.is_some_and(|m| {
        let pad = hysteresis_px.max(0);
        let expanded = PhysRect::from_edges(
            m.bounds.x - pad,
            m.bounds.y - pad,
            m.bounds.right() + pad,
            m.bounds.bottom() + pad,
        );
        expanded.contains(cursor_phys)
    });

    let active_mon = if keep_prev {
        prev_mon?
    } else {
        layout
            .monitor_at(cursor_phys)
            .or_else(|| layout.nearest(cursor_phys))
            .or(prev_mon)
            .or_else(|| layout.primary())?
    };

    let rx = grab_ratio.0.clamp(0.0, 1.0);
    let ry = grab_ratio.1.clamp(0.0, 1.0);
    let tw = (win_logical_size.0.max(MIN_W) * active_mon.scale)
        .round()
        .max(1.0) as i32;
    let th = (win_logical_size.1.max(MIN_H) * active_mon.scale)
        .round()
        .max(1.0) as i32;
    let tx = (cursor_phys.x as f64 - rx * tw as f64).round() as i32;
    let ty = (cursor_phys.y as f64 - ry * th as f64).round() as i32;
    let scale_changed = prev_mon.is_some_and(|pm| (pm.scale - active_mon.scale).abs() > 0.01);

    Some((PhysRect::new(tx, ty, tw, th), active_mon.id, scale_changed))
}

#[cfg(target_os = "macos")]
mod host {
    use super::*;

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
    use std::sync::atomic::AtomicBool;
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

#[allow(dead_code)]
fn _mode_type_used(_: TimerWindowMode) {}

#[cfg(test)]
mod tests {
    use super::*;
    use ink_domain::geometry::Monitor;

    fn sample_layout() -> MonitorLayout {
        MonitorLayout::new(vec![
            Monitor {
                id: 0,
                bounds: PhysRect::new(-1920, 0, 1920, 1080),
                work: PhysRect::new(-1920, 0, 1920, 1040),
                scale: 1.0,
                primary: false,
            },
            Monitor {
                id: 1,
                bounds: PhysRect::new(0, 0, 3840, 2160),
                work: PhysRect::new(0, 0, 3840, 2088),
                scale: 2.0,
                primary: true,
            },
        ])
    }

    #[test]
    fn 혼합_dpi_히스테리시스는_10px_경계_왕복에서_배율을_유지하고_완전_진입시에만_전환한다() {
        let layout = sample_layout();
        let win_log = (560.0, 380.0);
        let grab = (0.5, 0.1);

        // 1) 모니터 1(2.0x)에서 출발해 경계 5px 넘어 모니터 0 쪽(-5px)에 살짝 걸침 -> 2.0x 유지
        let (r_hold, mon_hold, changed_hold) = resolve_drag_position_with_dpi_hysteresis(
            PhysPoint { x: -5, y: 200 },
            grab,
            win_log,
            &layout,
            Some(1),
            DPI_HYSTERESIS_PX,
        )
        .unwrap();
        assert_eq!(mon_hold, 1);
        assert!(!changed_hold);
        assert_eq!(r_hold.w, 1120);
        assert_eq!(r_hold.h, 760);

        // 2) 히스테리시스(10px)를 완전히 넘어 -20px 진입 -> 모니터 0(1.0x)으로 전환
        let (r_switch, mon_switch, changed_switch) = resolve_drag_position_with_dpi_hysteresis(
            PhysPoint { x: -20, y: 200 },
            grab,
            win_log,
            &layout,
            Some(1),
            DPI_HYSTERESIS_PX,
        )
        .unwrap();
        assert_eq!(mon_switch, 0);
        assert!(changed_switch);
        assert_eq!(r_switch.w, 560);
        assert_eq!(r_switch.h, 380);
        assert_eq!(r_switch.x, -20 - 280);
    }

    #[test]
    fn 최대화에서_드래그_복원시_커서_비율_좌표를_작업영역_안에_맞춘다() {
        let work = (0.0, 25.0, 1440.0, 875.0);
        let (x, y) = compute_unmaximized_origin((720.0, 40.0), (560.0, 380.0), work, (0.5, 0.04));
        assert!((x - 440.0).abs() < 0.01);
        assert_eq!(y, 25.0);

        // 우측 가장자리에서 끌기 시 작업 영역 오른쪽 밖으로 나가지 않는다
        let (rx, ry) = compute_unmaximized_origin((1430.0, 890.0), (560.0, 380.0), work, (0.2, 0.2));
        assert!(rx + 560.0 <= work.0 + work.2);
        assert!(ry + 380.0 <= work.1 + work.3);
    }

    #[test]
    fn 드래그_세대_충돌과_버튼해제_30초상한을_정확히_판정한다() {
        let s = TimerDragSessions::default();
        let t0 = Instant::now();
        let anchor = DragAnchor {
            origin: (100.0, 100.0),
            logical_size: (560.0, 380.0),
            cursor: (150.0, 110.0),
            grab_ratio: (0.1, 0.05),
        };
        let g1 = s.begin("ink-timer-1", anchor, Some(0), false, t0);
        let g2 = s.begin("ink-timer-1", anchor, Some(0), false, t0);
        assert_ne!(g1, g2);
        assert!(s.get("ink-timer-1", g1).is_none());
        assert!(!s.advance("ink-timer-1", g1, (105.0, 105.0), Some(0)));
        assert!(s.advance("ink-timer-1", g2, (105.0, 105.0), Some(0)));
        assert!(!s.advance("ink-timer-1", g2, (105.0, 105.0), Some(0)));

        let cur = s.get("ink-timer-1", g2).unwrap();
        assert_eq!(decide(&cur, true, t0 + Duration::from_secs(5)), DragTick::Follow);
        assert_eq!(decide(&cur, false, t0 + Duration::from_millis(20)), DragTick::End);
        assert_eq!(decide(&cur, true, t0 + MAX_DRAG), DragTick::End);
    }

    #[test]
    fn 드래그_종료_클램프는_음수_모니터_상단_초과_헤더를_주모니터로_송환하지_않고_작업영역에_맞춘다() {
        let layout = MonitorLayout::new(vec![
            Monitor {
                id: 0,
                bounds: PhysRect::new(-1920, 0, 1920, 1080),
                work: PhysRect::new(-1920, 0, 1920, 1040),
                scale: 1.0,
                primary: false,
            },
            Monitor {
                id: 1,
                bounds: PhysRect::new(0, 0, 2880, 1800),
                work: PhysRect::new(0, 0, 2880, 1740),
                scale: 1.5,
                primary: true,
            },
        ]);

        // 왼쪽 음수 좌표 모니터에서 헤더가 화면 위(-45px, -250px)로 넘어간 상태
        for raw_y in [-45, -250] {
            let clamped = snap_and_clamp_phys(
                PhysRect::new(-1200, raw_y, 560, 380),
                (560.0, 380.0),
                &layout,
                &[],
                SNAP_THRESHOLD_LOGICAL,
            )
            .unwrap();
            assert_eq!(clamped.x, -1200);
            assert_eq!(clamped.y, 0);
            assert_eq!((clamped.w, clamped.h), (560, 380));
        }

        // 모니터 정보가 비어 있으면 0,0,1440,900으로 송환하지 않고 None을 반환한다
        let empty = MonitorLayout::new(vec![]);
        assert!(snap_and_clamp_phys(
            PhysRect::new(-1200, 100, 560, 380),
            (560.0, 380.0),
            &empty,
            &[],
            SNAP_THRESHOLD_LOGICAL,
        )
        .is_none());

        // 혼합 DPI 경계 근처 다른 창과의 자석 스냅 + 대상 모니터 배율(1.5x) 크기 유지
        let other = PhysRect::new(800, 120, 840, 570);
        let snapped = snap_and_clamp_phys(
            PhysRect::new(1650, 125, 840, 570),
            (560.0, 380.0),
            &layout,
            &[other],
            SNAP_THRESHOLD_LOGICAL,
        )
        .unwrap();
        assert_eq!(snapped.x, 1640);
        assert_eq!((snapped.w, snapped.h), (840, 570));
    }

    #[test]
    fn 논리_드래그_종료_클램프도_음수_보조화면에서_상단_메뉴막대_아래로_클램프한다() {
        let screens = vec![
            LogicalScreen {
                frame: LogicalRect { x: -1920.0, y: 0.0, w: 1920.0, h: 1080.0 },
                visible: LogicalRect { x: -1920.0, y: 25.0, w: 1920.0, h: 1015.0 },
                primary: false,
            },
            LogicalScreen {
                frame: LogicalRect { x: 0.0, y: 0.0, w: 1440.0, h: 900.0 },
                visible: LogicalRect { x: 0.0, y: 25.0, w: 1440.0, h: 835.0 },
                primary: true,
            },
        ];
        let clamped = snap_and_clamp_logical(
            LogicalRect { x: -1200.0, y: -30.0, w: 560.0, h: 380.0 },
            &screens,
            &[],
            SNAP_THRESHOLD_LOGICAL,
        )
        .unwrap();
        assert_eq!(clamped.x, -1200.0);
        assert_eq!(clamped.y, 25.0);
        assert!(snap_and_clamp_logical(
            LogicalRect { x: -1200.0, y: 100.0, w: 560.0, h: 380.0 },
            &[],
            &[],
            SNAP_THRESHOLD_LOGICAL,
        )
        .is_none());
    }

    #[test]
    fn grab_ratio는_창_바깥_커서에서도_0에서_1로_클램프된다() {
        assert_eq!(compute_grab_ratio((50.0, 40.0), (100.0, 80.0), (560.0, 380.0)), (0.0, 0.0));
        assert_eq!(compute_grab_ratio((900.0, 700.0), (100.0, 80.0), (560.0, 380.0)), (1.0, 1.0));
        let mid = compute_grab_ratio((380.0, 270.0), (100.0, 80.0), (560.0, 380.0));
        assert!((mid.0 - 0.5).abs() < 0.001 && (mid.1 - 0.5).abs() < 0.001);
    }
}
