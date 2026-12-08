//! 바로 캡처 키(단계 6.2, R-CAP-13·R-KEY-5):
//! `last`(Shift+F1) 직전 범위 · `active`(Shift+F2) 활성 창 · `delay`(Alt+F1) 지연 캡처 · `window`(F2 빠른 캡처).
//! 고르기 화면 없이 지금 화면을 찍어 F1 확정과 같은 결과(복사·저장·기록·우측 하단 프리뷰 카드)로 끝낸다.

use crate::ports::NO_SCREEN_PERMISSION;
use crate::service::InkService;
use crate::state::{CaptureToastSource, IslandEvent, IslandHint, IslandKind};
use ink_domain::geometry::{MonitorLayout, PhysRect};
use ink_domain::settings::ExcludedApp;
use ink_domain::shortcuts::{spoken_for, to_accelerator, Platform};
use ink_domain::snapshot::{filter_windows_with_surfaces, CaptureKind, Snapshot};

/// 지연 캡처: 서비스 시계로 끝나는 때와 섬에 보인 남은 초.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Delay {
    pub due_ms: u64,
    pub shown: u32,
}

impl InkService {
    /// 트레이·명령에서 바로 캡처(단축키가 꺼져 있거나 비워 두어도):
    /// `quick`·`active`·`last`·`delay`·`desktop`(모든 모니터)·`repeat`(직전 캡처 반복)·`pickWindow`(창 고르기).
    pub fn start_quick(&mut self, slot: &str) {
        self.quick_hotkey_with(slot, false);
    }

    pub(crate) fn quick_hotkey(&mut self, slot: &str) {
        self.quick_hotkey_with(slot, true);
    }

    fn quick_hotkey_with(&mut self, slot: &str, from_hotkey: bool) {
        match slot {
            "last" => self.capture_last_range(),
            "desktop" => self.capture_desktop(),
            "repeat" => self.repeat_capture(None),
            "pickWindow" => {
                self.window_notice_jit_armed = false;
                if from_hotkey {
                    self.start_capture_with_detail(CaptureKind::Window, "hotkey", true);
                } else {
                    self.start_capture(CaptureKind::Window);
                }
            }
            "quick" | "window" => {
                self.window_notice_jit_armed = self.window_key_notice_pending();
                self.trigger_quick_capture_with(None, from_hotkey);
            }
            "active" => {
                self.window_notice_jit_armed = false;
                self.end_capture();
                self.capture_active_window();
            }
            "delay" => self.toggle_delay(),
            _ => {}
        }
    }

    /// 보안 데스크톱이면 조용히(1회 안내) 막는다(R-SYS-3).
    pub(crate) fn secure_blocked(&mut self) -> bool {
        if !self.ports.probe.secure_desktop() {
            return false;
        }
        if !self.secure_notified {
            self.secure_notified = true;
            self.island(IslandEvent::new(IslandKind::Off, self.t("island.security")).variant("security"));
        }
        true
    }

    /// `Shift+F1`: 지금 모니터 구성에서 쓴 마지막 범위.
    pub fn capture_last_range(&mut self) {
        self.window_notice_jit_armed = false;
        if self.secure_blocked() {
            return;
        }
        if !self.prepare_zoom_for_capture() {
            return;
        }
        self.end_capture();
        self.end_draw_for_switch();
        let layout = self.ports.monitors.layout();
        let Some(rect) = self.cap.ranges.for_layout(&layout.fingerprint()).first().copied() else {
            self.island(IslandEvent::new(IslandKind::Info, self.t("island.capture.noRecent")));
            return;
        };
        self.capture_rect_now(rect, layout, false, CaptureToastSource::LastRange);
    }

    /// `F2` 빠른 캡처(`capture.quickMode = "screen"`): 커서가 있는 모니터 전체(작업 표시줄 포함).
    pub fn capture_quick_screen(&mut self) {
        if self.secure_blocked() {
            self.window_notice_jit_armed = false;
            return;
        }
        if !self.prepare_zoom_for_capture() {
            self.window_notice_jit_armed = false;
            return;
        }
        self.end_capture();
        self.end_draw_for_switch();
        let layout = self.ports.monitors.layout();
        let cursor = self.ports.monitors.cursor();
        let Some(rect) = layout.monitor_at(cursor).or_else(|| layout.nearest(cursor)).map(|m| m.bounds) else {
            self.window_notice_jit_armed = false;
            self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.screenError")));
            return;
        };
        self.capture_rect_now(rect, layout, true, CaptureToastSource::QuickScreen);
    }

    /// 지금 화면을 찍어 F1 확정과 같은 길(`finish_with`)로 — 잠깐 스냅숏을 쥐었다가 버린다.
    pub(crate) fn capture_rect_now(&mut self, rect: PhysRect, layout: MonitorLayout, quick_policy: bool, source: CaptureToastSource) {
        self.capture_shape_now(rect, layout, quick_policy, source, None);
    }

    pub(crate) fn capture_rect_with_frames(
        &mut self,
        rect: PhysRect,
        layout: MonitorLayout,
        frames: Vec<crate::Frame>,
        quick_policy: bool,
        source: CaptureToastSource,
        synthetic: bool,
    ) {
        self.cancel_delay_quiet();
        self.clear_discarded_capture();
        self.prepare_overlays();
        self.ports.overlay.cancel_afterimage();
        self.deliver_rect_frames(rect, layout, frames, quick_policy, source, None, None, synthetic);
    }

    pub(crate) fn capture_shape_now(
        &mut self,
        rect: PhysRect,
        layout: MonitorLayout,
        quick_policy: bool,
        source: CaptureToastSource,
        polygon: Option<Vec<ink_domain::geometry::PhysPoint>>,
    ) {
        self.cancel_delay_quiet();
        self.clear_discarded_capture();
        self.prepare_overlays();
        self.ports.overlay.cancel_afterimage();
        // macOS `APP_SURFACE_WINDOW_IDS`가 항상 최신 상태로 제외·포함되도록 캡처보다 먼저 호출한다(CORE-05/NEW-02).
        let surfaces = self.ports.windows.surfaces();
        let frames = match self.ports.screen.capture(&layout) {
            Ok(f) if !f.is_empty() => f,
            Err(e) if e.starts_with(NO_SCREEN_PERMISSION) => {
                self.window_notice_jit_armed = false;
                log::warn!("capture failed: {e}");
                self.dismiss_capture_toast();
                self.island(self.no_screen_permission_island());
                return;
            }
            other => {
                self.window_notice_jit_armed = false;
                log::warn!("capture failed: {}", other.err().as_deref().unwrap_or("no frames"));
                self.dismiss_capture_toast();
                self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.screenError")));
                return;
            }
        };
        self.deliver_rect_frames(rect, layout, frames, quick_policy, source, polygon, Some(surfaces), false);
    }

    #[allow(clippy::too_many_arguments)]
    fn deliver_rect_frames(
        &mut self,
        rect: PhysRect,
        layout: MonitorLayout,
        frames: Vec<crate::Frame>,
        quick_policy: bool,
        source: CaptureToastSource,
        polygon: Option<Vec<ink_domain::geometry::PhysPoint>>,
        prefetched_surfaces: Option<ink_domain::snapshot::SurfaceSnapshot>,
        synthetic: bool,
    ) {
        self.cap.cursor = if synthetic { None } else { self.ports.screen.cursor_sprite() };
        let windows = if synthetic {
            Vec::new()
        } else {
            let surfaces = prefetched_surfaces.unwrap_or_else(|| self.ports.windows.surfaces());
            let raw = self.ports.windows.windows();
            let excluded: Vec<ExcludedApp> = self.settings.get("capture.excluded").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
            filter_windows_with_surfaces(&raw, &layout, std::process::id(), &excluded, &surfaces, false)
        };
        let cursor = self.ports.monitors.cursor();
        let saved_synthetic = std::mem::take(&mut self.cap.synthetic_monitors);
        if synthetic {
            let center = ink_domain::geometry::PhysPoint { x: rect.x + rect.w / 2, y: rect.y + rect.h / 2 };
            if let Some(m) = layout.monitor_at(center).or_else(|| layout.nearest(center)) {
                self.cap.synthetic_monitors.insert(m.id);
            }
        }
        self.session_seq += 1;
        self.snapshot = Some(Snapshot { id: self.session_seq, kind: CaptureKind::Region, layout, windows, cursor });
        self.cap.frames = frames;
        self.finish_shape(rect, false, quick_policy, source, polygon);
        self.cap.synthetic_monitors = saved_synthetic;
        // 빠른 캡처 통계는 F2 화면·Shift+F1 직전 범위만 — 모든 모니터·반복 캡처를 "screen"으로 잘못 세지 않는다
        let quick_mode = match source {
            CaptureToastSource::QuickScreen => Some("screen"),
            CaptureToastSource::LastRange => Some("last_range"),
            _ => None,
        };
        if let Some(quick_mode) = quick_mode {
            self.track(
                crate::ports::TelemetryEvent::activity("capture_quick_completed", Some("capture_quick"))
                    .prop("mode", quick_mode)
                    .prop("fallback", "none")
                    .prop("blocked", false),
            );
        }
        // 고르기 모드가 아니라 `end_capture`가 비우지 않는다
        self.snapshot = None;
        self.cap.frames.clear();
        self.cap.cursor = None;
        self.ports.screen.clear_cached_frames();
    }

    /// `Alt+F1`: 3·5·10초(`capture.delay`) 뒤 F1. 카운트다운 중 같은 키 = 취소.
    pub fn toggle_delay(&mut self) {
        self.window_notice_jit_armed = false;
        if self.rec.delay.is_some() {
            self.cancel_delay_with_notice();
            return;
        }
        if self.secure_blocked() {
            return;
        }
        if !self.prepare_zoom_for_capture() {
            return;
        }
        self.end_capture();
        self.end_draw_for_switch();
        self.clear_discarded_capture();
        let secs = self.settings.get("capture.delay").and_then(|v| v.as_u64()).unwrap_or(3).clamp(1, 60) as u32;
        self.rec.delay = Some(Delay { due_ms: self.clock_ms() + secs as u64 * 1000, shown: secs });
        self.hold_cancel_esc();
        self.island(self.delay_island(secs));
    }

    /// 대기 중인 캡처 흐름(지연 카운트다운·스크롤 캡처)을 조용히 끝낸다. 다른 모드 시작·잠금·단축키 정지·단축키 녹화가 부른다.
    pub(crate) fn cancel_delay_quiet(&mut self) {
        self.cancel_scroll_capture();
        let had_delay = self.rec.delay.take().is_some();
        self.release_delay_esc();
        if had_delay {
            self.island(IslandEvent::new(IslandKind::End, ""));
        }
    }

    pub(crate) fn cancel_delay_with_notice(&mut self) {
        let had_delay = self.rec.delay.take().is_some();
        self.release_delay_esc();
        if had_delay {
            self.island(IslandEvent::new(IslandKind::End, ""));
            self.island(IslandEvent::new(IslandKind::Info, self.t("island.delay.cancelled")));
        }
    }

    /// 사용자 결정: 지연 카운트다운·스크롤 캡처 동안만 Esc를 전용 임시 칸으로 전역 점유한다(게이트 이전 처리).
    /// 이미 사용자가 바인딩한 전역 키와 겹치면 중복 등록하지 않고 기존 칸 경로로 처리한다. 두 흐름은 동시에 돌지 않는다.
    pub(crate) fn hold_cancel_esc(&mut self) {
        if self.rec.delay_esc.is_some() {
            return;
        }
        let combo = self.settings.shortcut("c-cancel").to_string();
        let combo = if combo.is_empty() { "Esc".to_string() } else { combo };
        let Some(accel) = to_accelerator(&combo, self.platform) else { return };
        if self.registered.values().any(|a| *a == accel) {
            return;
        }
        match self.ports.hotkeys.register(crate::service::DELAY_CANCEL_SLOT, &accel) {
            Ok(()) => self.rec.delay_esc = Some(accel),
            Err(e) => log::info!("delay cancel key not registered: {e}"),
        }
    }

    pub(crate) fn release_delay_esc(&mut self) {
        if let Some(accel) = self.rec.delay_esc.take() {
            self.ports.hotkeys.unregister(&accel);
        }
    }

    pub fn delay_pending(&self) -> Option<Delay> {
        self.rec.delay
    }

    pub(crate) fn delay_island(&self, left: u32) -> IslandEvent {
        let mut ev = IslandEvent::new(IslandKind::Mode, self.t("island.delay.title")).variant("delay");
        ev.countdown = Some(left);
        ev.mode = Some("delay".into());
        let key = if self.rec.delay_esc.is_some() { self.settings.shortcut("c-cancel") } else { self.settings.shortcut("delay") };
        if !key.is_empty() {
            let key_disp = if self.platform == Platform::Mac { spoken_for(key, self.platform, self.lang()) } else { key.to_string() };
            ev.hints = vec![IslandHint { key: key_disp, label: self.t("island.hint.cancel") }];
        }
        ev
    }

    /// 카운트다운 — 초가 바뀔 때만 섬을 다시, 0이 되면 섬을 거두고 F1(섬은 캡처 제외 창이라 결과에 안 찍힘).
    pub(crate) fn tick_delay(&mut self, now: u64) {
        let Some(d) = self.rec.delay else { return };
        if now >= d.due_ms {
            self.rec.delay = None;
            self.release_delay_esc();
            self.island(IslandEvent::new(IslandKind::End, ""));
            // 지연 촬영 만료(Alt+F1) 시에는 열려 있는 TransientMenu(ink-popover 등)도 함께 캡처 허용
            self.start_capture_with_detail(CaptureKind::Region, "delay", true);
            return;
        }
        let left = (d.due_ms - now).div_ceil(1000) as u32;
        if left != d.shown {
            self.rec.delay = Some(Delay { shown: left, ..d });
            self.island(self.delay_island(left));
        }
    }
}
