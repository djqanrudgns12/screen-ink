//! 전체 데스크톱, 고정·자유형 영역, 스크롤 및 직전 캡처 반복.

use crate::service::InkService;
use crate::state::{CaptureToastSource, IslandEvent, IslandKind};
use ink_domain::geometry::{Monitor, MonitorLayout, PhysPoint, PhysRect};
use ink_domain::image::{self, FrameRef};
use ink_domain::snapshot::{filter_windows, CaptureKind};

const MAX_CAPTURE_PIXELS: i64 = 64_000_000;
const MAX_SCROLL_HEIGHT: u32 = 16_383;
const MAX_SCROLL_STEPS: u32 = 80;
const SCROLL_SETTLE_MS: u64 = 350;

#[derive(Clone)]
pub(crate) enum RepeatTarget {
    Desktop,
    QuickScreen,
    ActiveWindow {
        quick_policy: bool,
    },
    Window {
        handle: u64,
        pid: u32,
    },
    Region {
        rect: PhysRect,
        layout: String,
        source: CaptureToastSource,
        quick_policy: bool,
        polygon: Option<Vec<PhysPoint>>,
    },
    Scroll {
        rect: PhysRect,
        layout: String,
    },
}

pub(crate) struct ScrollSession {
    rect: PhysRect,
    monitor: Monitor,
    layout: String,
    cursor: PhysPoint,
    original_cursor: PhysPoint,
    foreground: Option<u64>,
    app: Option<String>,
    due_ms: u64,
    steps: u32,
    unchanged: u8,
    paused_since: Option<u64>,
    previous: Vec<u8>,
    image: Vec<u8>,
}

impl InkService {
    pub(crate) fn fixed_capture_size(&self) -> (i32, i32) {
        let size = |path, default| {
            self.settings
                .get(path)
                .and_then(|v| v.as_i64())
                .unwrap_or(default)
                .clamp(1, 8192) as i32
        };
        (
            size("capture.fixedWidth", 640),
            size("capture.fixedHeight", 480),
        )
    }

    pub(crate) fn capture_desktop(&mut self) {
        if self.secure_blocked() {
            return;
        }
        self.end_zoom_settled();
        self.end_capture();
        self.end_draw_for_switch();
        let layout = self.ports.monitors.layout();
        let rect = layout.virtual_bounds();
        if rect.is_empty() || rect.area() > MAX_CAPTURE_PIXELS {
            self.island(IslandEvent::new(
                IslandKind::Problem,
                self.t("island.capture.screenError"),
            ));
            return;
        }
        self.capture_rect_now(rect, layout, false, CaptureToastSource::Desktop);
    }

    pub fn repeat_capture(&mut self, fallback_handle: Option<u64>) {
        let Some(target) = self.cap.repeat.clone() else {
            self.island(IslandEvent::new(
                IslandKind::Info,
                self.t("island.capture.noRecent"),
            ));
            return;
        };
        if self.secure_blocked() {
            return;
        }
        match target {
            RepeatTarget::Desktop => self.capture_desktop(),
            RepeatTarget::QuickScreen => self.capture_quick_screen(),
            RepeatTarget::ActiveWindow { quick_policy } => {
                self.capture_active_window_with(fallback_handle, quick_policy)
            }
            RepeatTarget::Window { handle, pid } => {
                self.end_zoom_settled();
                self.end_capture();
                self.end_draw_for_switch();
                let layout = self.ports.monitors.layout();
                let windows = filter_windows(
                    &self.ports.windows.windows(),
                    &layout,
                    std::process::id(),
                    &self.excluded_apps(),
                );
                if let Some(window) = windows
                    .into_iter()
                    .find(|w| w.handle == handle && w.pid == pid)
                {
                    self.shoot_window_with(window, false, true, CaptureToastSource::WindowPick);
                } else {
                    self.island(IslandEvent::new(
                        IslandKind::Info,
                        self.t("island.window.none"),
                    ));
                }
            }
            RepeatTarget::Region {
                rect,
                layout,
                source,
                quick_policy,
                polygon,
            } => {
                let current = self.ports.monitors.layout();
                if layout != current.fingerprint() {
                    self.island(IslandEvent::new(
                        IslandKind::Info,
                        self.t("island.capture.displayChanged"),
                    ));
                    return;
                }
                self.end_zoom_settled();
                self.end_capture();
                self.end_draw_for_switch();
                self.capture_shape_now(rect, current, quick_policy, source, polygon);
            }
            RepeatTarget::Scroll { rect, layout } => {
                let current = self.ports.monitors.layout();
                if layout != current.fingerprint() {
                    self.island(IslandEvent::new(
                        IslandKind::Info,
                        self.t("island.capture.displayChanged"),
                    ));
                    return;
                }
                self.end_zoom_settled();
                self.end_capture();
                self.end_draw_for_switch();
                self.start_scroll_capture(rect, current);
            }
        }
    }

    pub(crate) fn finish_custom_selection(&mut self, id: u64, points: Vec<PhysPoint>) {
        let Some(snap) = self
            .snapshot
            .as_ref()
            .filter(|s| s.id == id && s.kind.uses_custom_selection())
        else {
            return;
        };
        if self.session() != Some(id) {
            return;
        }
        let Some(start) = points.first().copied() else {
            return;
        };
        let Some(mon) = snap.layout.monitor_at(start) else {
            return;
        };
        let bounds = mon.bounds;
        match snap.kind {
            CaptureKind::Fixed if points.len() == 1 => {
                let (w, h) = self.fixed_capture_size();
                let (w, h) = (w.min(bounds.w), h.min(bounds.h));
                let x = (start.x - w / 2).clamp(bounds.x, bounds.right() - w);
                let y = (start.y - h / 2).clamp(bounds.y, bounds.bottom() - h);
                self.finish_shape(
                    PhysRect::new(x, y, w, h),
                    false,
                    false,
                    CaptureToastSource::Fixed,
                    None,
                );
            }
            CaptureKind::Freehand if (3..=4096).contains(&points.len()) => {
                let points: Vec<_> = points.into_iter().map(|p| clamp_point(bounds, p)).collect();
                let rect = points.iter().fold(PhysRect::default(), |r, &p| {
                    r.union(&PhysRect::new(p.x, p.y, 1, 1))
                });
                if rect.w > 1 && rect.h > 1 && rect.area() <= MAX_CAPTURE_PIXELS {
                    self.finish_shape(
                        rect,
                        false,
                        false,
                        CaptureToastSource::Freehand,
                        Some(points),
                    );
                }
            }
            CaptureKind::Scroll if points.len() == 2 => {
                let rect = PhysRect::spanning(start, clamp_point(bounds, points[1]));
                if rect.w >= 32 && rect.h >= 96 && rect.area() <= MAX_CAPTURE_PIXELS {
                    self.start_scroll_capture(rect, snap.layout.clone());
                } else {
                    self.island(IslandEvent::new(
                        IslandKind::Info,
                        self.t("island.capture.scrollBounds"),
                    ));
                }
            }
            _ => {}
        }
    }

    fn start_scroll_capture(&mut self, rect: PhysRect, layout: MonitorLayout) {
        let center = PhysPoint {
            x: rect.x + rect.w / 2,
            y: rect.y + rect.h / 2,
        };
        let Some(monitor) = layout
            .monitor_at(center)
            .filter(|m| m.bounds.intersect(&rect) == Some(rect))
            .cloned()
        else {
            return;
        };
        let app = filter_windows(
            &self.ports.windows.windows(),
            &layout,
            std::process::id(),
            &[],
        )
        .into_iter()
        .find(|w| w.rect.contains(center))
        .map(|w| w.exe.trim_end_matches(".exe").to_owned());
        self.end_capture_quiet();
        self.dismiss_capture_toast();
        self.ports.overlay.cancel_afterimage();
        let original_cursor = self.ports.monitors.cursor();
        self.ports.monitors.set_cursor(center);
        let cursor = self.ports.monitors.cursor();
        if !rect.contains(cursor) {
            self.island(IslandEvent::new(
                IslandKind::Info,
                self.t("island.capture.scrollNoMovement"),
            ));
            return;
        }
        self.cap.scroll = Some(ScrollSession {
            rect,
            monitor,
            layout: layout.fingerprint(),
            app,
            original_cursor,
            cursor,
            foreground: None,
            due_ms: self.clock_ms() + SCROLL_SETTLE_MS,
            steps: 0,
            unchanged: 0,
            paused_since: None,
            previous: Vec::new(),
            image: Vec::new(),
        });
        let key = self.key_text("scroll");
        self.island(
            IslandEvent::new(IslandKind::Mode, self.t("island.capture.scrolling"))
                .variant("scroll")
                .button(
                    &self.t("island.capture.scrollFinish"),
                    "capture.scrollFinish",
                    key.as_deref(),
                )
                .secondary(
                    &self.t("island.capture.scrollCancel"),
                    "capture.scrollCancel",
                    None,
                ),
        );
    }

    pub(crate) fn tick_scroll_capture(&mut self, now: u64) {
        if !self.cap.scroll.as_ref().is_some_and(|s| now >= s.due_ms) {
            return;
        }
        let Some(mut session) = self.cap.scroll.take() else {
            return;
        };
        let cursor = self.ports.monitors.cursor();
        let foreground = self.ports.probe.foreground_window();
        if self.ports.probe.secure_desktop()
            || self.ports.monitors.layout().fingerprint() != session.layout
        {
            self.island(IslandEvent::new(IslandKind::End, ""));
            return;
        }
        let moved =
            cursor.x.abs_diff(session.cursor.x) > 3 || cursor.y.abs_diff(session.cursor.y) > 3;
        if moved || (session.steps > 0 && session.foreground != foreground) {
            let since = *session.paused_since.get_or_insert(now);
            if now.saturating_sub(since) >= 2000 {
                self.deliver_scroll(session, false);
            } else {
                self.cap.scroll = Some(session);
            }
            return;
        }
        session.paused_since = None;
        session.foreground = foreground;
        let frames = self
            .ports
            .screen
            .capture(&MonitorLayout::new(vec![session.monitor.clone()]));
        self.ports.screen.clear_cached_frames();
        let Some(frame) = frames.ok().and_then(|frames| {
            frames
                .into_iter()
                .find(|f| f.monitor_id == session.monitor.id)
        }) else {
            self.deliver_scroll(session, true);
            return;
        };
        let bounds = session.monitor.bounds;
        let (_, _, pixels) = image::crop(
            &[FrameRef {
                bounds,
                w: frame.width,
                h: frame.height,
                bgra: &frame.bgra,
            }],
            session.rect,
        );
        let (w, h) = (session.rect.w as u32, session.rect.h as u32);
        let stride = w as usize * 4;
        if session.previous.is_empty() {
            session.image = pixels.clone();
        } else {
            match image::vertical_scroll_offset(w, h, &session.previous, &pixels) {
                Some(0) => {
                    session.unchanged += 1;
                    if session.unchanged >= 2 {
                        self.deliver_scroll(session, false);
                        return;
                    }
                }
                Some(offset) => {
                    let output_height = session.image.len() / stride + offset as usize;
                    if output_height > MAX_SCROLL_HEIGHT as usize
                        || output_height as i64 * w as i64 > MAX_CAPTURE_PIXELS
                    {
                        self.deliver_scroll(session, true);
                        return;
                    }
                    session.unchanged = 0;
                    // 겹친 부분 가운데에서 이어 붙이면 이전 프레임 아래·다음 프레임 위의 고정 요소가 덜 남는다.
                    let overlap = (h - offset) as usize;
                    let seam = overlap / 2;
                    session
                        .image
                        .truncate(session.image.len() - (overlap - seam) * stride);
                    session.image.extend_from_slice(&pixels[seam * stride..]);
                }
                None => {
                    self.deliver_scroll(session, true);
                    return;
                }
            }
        }
        session.previous = pixels;
        if session.steps >= MAX_SCROLL_STEPS || self.ports.monitors.scroll_down().is_err() {
            self.deliver_scroll(session, true);
            return;
        }
        session.steps += 1;
        session.due_ms = self.clock_ms() + SCROLL_SETTLE_MS;
        self.cap.scroll = Some(session);
    }

    pub fn cancel_scroll_capture(&mut self) {
        if let Some(session) = self.cap.scroll.take() {
            self.restore_scroll_cursor(&session);
            self.island(IslandEvent::new(IslandKind::End, ""));
        }
    }

    pub fn finish_scroll_capture(&mut self) {
        if let Some(session) = self.cap.scroll.take() {
            self.deliver_scroll(session, false);
        }
    }

    fn deliver_scroll(&mut self, session: ScrollSession, incomplete: bool) {
        self.island(IslandEvent::new(IslandKind::End, ""));
        self.restore_scroll_cursor(&session);
        let w = session.rect.w as u32;
        let h = (session.image.len() / (w as usize * 4)) as u32;
        if h <= session.rect.h as u32 {
            self.island(IslandEvent::new(
                IslandKind::Info,
                self.t("island.capture.scrollNoMovement"),
            ));
            return;
        }
        self.cap.repeat = Some(RepeatTarget::Scroll {
            rect: session.rect,
            layout: session.layout,
        });
        self.deliver_rect(
            session.rect,
            (w, h, session.image, session.app),
            false,
            false,
            CaptureToastSource::Scroll,
            None,
        );
        if incomplete {
            self.island(IslandEvent::new(
                IslandKind::Info,
                self.t("island.capture.scrollPartial"),
            ));
        }
    }

    fn restore_scroll_cursor(&self, session: &ScrollSession) {
        let p = self.ports.monitors.cursor();
        if p.x.abs_diff(session.cursor.x) <= 3 && p.y.abs_diff(session.cursor.y) <= 3 {
            self.ports.monitors.set_cursor(session.original_cursor);
        }
    }
}

fn clamp_point(bounds: PhysRect, point: PhysPoint) -> PhysPoint {
    PhysPoint {
        x: point.x.clamp(bounds.x, bounds.right() - 1),
        y: point.y.clamp(bounds.y, bounds.bottom() - 1),
    }
}
