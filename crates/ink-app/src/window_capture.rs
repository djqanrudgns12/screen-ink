//! F2 창 캡처(단계 6.1, R-WIN-1~3, 02 §2): 커서 아래 창 하나만 강조 → 클릭 = 그 창만(가려진 부분 포함).
//!
//! 사슬: 어댑터 WGC(첫 프레임 150 ms, 보호 화면이면 `WINDOW_PROTECTED`) → 검정·실패면 정지 스냅숏에서 창 사각형 자르기 →
//! 그것도 RGB 전부 0이면 "이 창은 가져올 수 없어요"(빈 이미지는 클립보드에 넣지 않는다). 고르는 동안 커서 아래 창이
//! 바뀔 때마다 어댑터가 item·pool·session을 미리 만들어 둔다(spikes §1: ≈15 ms 숨김).

use crate::capture::{CaptureHandoff, CaptureInput, LastCapture};
use crate::ports::{Frame, NO_SCREEN_PERMISSION, WINDOW_PROTECTED};
use crate::service::InkService;
use crate::state::{CaptureToastKind, CaptureToastSource, CaptureView, IslandEvent, IslandKind};
use ink_domain::geometry::PhysPoint;
use ink_domain::image::{self, Blankness, FrameRef};
use ink_domain::mode::Mode;
use ink_domain::modekeys::{self, CaptureKeys};
use ink_domain::selection::{Button, Command, Input, Phase, SelectionView};
use ink_domain::settings::ExcludedApp;
use ink_domain::shortcuts::Platform;
use ink_domain::snapshot::{filter_windows_with_surfaces, CaptureKind, WindowInfo};
use ink_domain::windowshot::{self, ShotNext};
use std::sync::Arc;
use std::time::Instant;

enum GrabError {
    NoScreenPermission,
    ProtectedOrBlank,
}

/// 창 목록의 실행 파일 이름과 맥 번들 식별자만 표시 이름의 근거로 쓴다.
fn window_label(exe: &str, class: &str, platform: Platform) -> String {
    let exe = exe.trim();
    if platform == Platform::Mac {
        let bundle_name = class.rsplit('.').next().unwrap_or_default();
        if !bundle_name.is_empty() && (exe.is_empty() || bundle_name.eq_ignore_ascii_case(exe)) {
            return ink_domain::topmost::display_name(bundle_name);
        }
    }
    ink_domain::topmost::display_name(exe)
}

impl InkService {
    pub(crate) fn window_picking(&self) -> bool {
        matches!(self.mode, Mode::Capture { kind: CaptureKind::Window, .. }) && self.snapshot.is_some()
    }

    /// F2 오버레이 입력: 이동 = 창 강조, 왼쪽 클릭·Enter·툴바 = 찍기, 오른쪽 클릭·Esc = 취소.
    pub(crate) fn window_input(&mut self, input: CaptureInput) {
        let keys = CaptureKeys::from_lookup(|id| self.settings.shortcut(id).to_string());
        match Input::from(input) {
            Input::Move(p) | Input::MoveWithAlt { point: p, .. } | Input::MoveWithMods { point: p, .. } => self.hover_window(p, false),
            Input::Down(_, Button::Right)
            | Input::DownWithAlt { button: Button::Right, .. }
            | Input::DownWithMods { button: Button::Right, .. } => self.end_capture(),
            Input::Up(p, Button::Left)
            | Input::UpWithAlt { point: p, button: Button::Left, .. }
            | Input::UpWithMods { point: p, button: Button::Left, .. } => {
                self.hover_window(p, false);
                self.shoot_hovered(false);
            }
            Input::Key(k) => {
                if modekeys::matches(&keys.cancel, &k) {
                    self.end_capture();
                } else if modekeys::matches(&keys.copy, &k) {
                    self.shoot_hovered(false);
                } else if modekeys::matches(&keys.save, &k) || modekeys::matches(&keys.quick, &k) {
                    self.shoot_hovered(true);
                }
            }
            Input::Command(Command::Cancel) => self.end_capture(),
            Input::Command(Command::Save | Command::QuickSave) => self.shoot_hovered(true),
            Input::Command(Command::Copy) => self.shoot_hovered(false),
            Input::Command(Command::Pin) => {}
            _ => {}
        }
    }

    /// 커서 아래 창(덮개 의심 창 건너뜀)을 강조하고 창 캡처를 미리 준비한다. 바뀔 때만(`force` = 진입 직후).
    pub(crate) fn hover_window(&mut self, p: PhysPoint, force: bool) {
        let Mode::Capture { session, .. } = self.mode else { return };
        let Some(snap) = self.snapshot.as_ref() else { return };
        let hit = snap.window_at(p, true);
        let handle = hit.map(|w| w.handle);
        let rect = hit.map(|w| w.rect);
        let island_monitor = snap.island_monitor(rect, p).cloned();
        let monitor_id = island_monitor.as_ref().map(|m| m.id);
        if !force && handle == self.rec.hovered && monitor_id == self.rec.hovered_monitor && rect == self.cap.drawn {
            return;
        }
        if force || handle != self.rec.hovered {
            self.ports.screen.prepare_window(handle);
        }
        let prev_rect = self.cap.prev_broadcast_rect;
        let target_monitors = self.affected_monitor_ids(prev_rect, rect, p);
        self.rec.hovered = handle;
        self.rec.hovered_monitor = monitor_id;
        self.cap.drawn = rect;
        self.cap.prev_broadcast_rect = rect;
        let name = hit
            .map(|w| {
                if w.is_self_surface {
                    self.t("common.appTitle")
                } else {
                    window_label(&w.exe, &w.class, self.platform)
                }
            })
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| self.t("island.window.pathWindow"));
        self.ports.overlay.highlight(session, rect);
        let view = SelectionView { phase: Phase::Hover, rect, path: vec![name], level: 0, guides: Vec::new(), magnet: true, cursor_included: false, help: false, evidence: Vec::new() };
        let view_seq = self.next_capture_view_seq();
        self.ports.notifier.capture(&CaptureView {
            island_monitor,
            target_monitors,
            session,
            view_seq,
            selection: view,
            annot_tool: None,
            annot_can_undo: false,
            annot_can_redo: false,
            seq: Some(self.cap.last_input_seq),
            gesture_id: None,
            gesture_seq: None,
            snap_state: None,
            cursor: Some(p),
            gesture: None,
        });
    }

    fn shoot_hovered(&mut self, save: bool) {
        let Some(snap) = self.snapshot.as_ref() else { return };
        let Some(w) = self.rec.hovered.and_then(|h| snap.windows.iter().find(|w| w.handle == h)).cloned() else {
            self.island(IslandEvent::new(IslandKind::Info, self.t("island.window.none")));
            return;
        };
        self.shoot_window_with(w, save, true, CaptureToastSource::WindowPick);
    }

    /// `Shift+F2`·F2 두 번(R-WIN-2): 지금 활성 창을 고르기 없이 바로.
    pub fn capture_active_window(&mut self) {
        self.capture_active_window_with(None, false);
    }

    /// `fallback_handle` = 트레이 클릭 등으로 포커스를 잃기 직전 창 핸들, `quick_policy` = F2 빠른 캡처 정책 사용 여부.
    pub fn capture_active_window_with(&mut self, fallback_handle: Option<u64>, quick_policy: bool) {
        self.cancel_delay_quiet();
        if self.secure_blocked() {
            return;
        }
        self.end_zoom_settled();
        self.end_capture();
        self.end_draw_for_switch();
        self.ports.overlay.cancel_afterimage();
        self.prepare_overlays();
        let layout = self.ports.monitors.layout();
        let raw = self.ports.windows.windows();
        let surfaces = self.ports.windows.surfaces();
        let excluded: Vec<ExcludedApp> = self.settings.get("capture.excluded").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        // 최소화·숨김·우리 창은 거른다(F2 목록과 같은 규칙)
        let windows = filter_windows_with_surfaces(&raw, &layout, std::process::id(), &excluded, &surfaces, false);
        let fg = self.ports.probe.foreground_window();
        let chosen = fg
            .and_then(|h| windows.iter().find(|w| w.handle == h).cloned())
            .or_else(|| fallback_handle.and_then(|h| windows.iter().find(|w| w.handle == h).cloned()));
        let Some(w) = chosen else {
            self.island(IslandEvent::new(IslandKind::Info, self.t("island.window.noActive")));
            return;
        };
        self.clear_discarded_capture();
        self.shoot_window_with(w, false, quick_policy, CaptureToastSource::ActiveWindow);
    }

    /// 찍기 → 결과(복사·저장·프리뷰 카드). 보호 화면이나 권한 거부는 안내만.
    pub(crate) fn shoot_window_with(&mut self, w: WindowInfo, save: bool, quick_policy: bool, source: CaptureToastSource) {
        let t = Instant::now();
        match self.grab_window(&w) {
            Ok(grab) => {
                // 진단: 방식·크기·시간만(창 제목 없음, R-LOG-1)
                log::info!("window shot {} {}x{} in {:.0} ms", grab.method, grab.w, grab.h, t.elapsed().as_secs_f64() * 1000.0);
                self.deliver_window(&w, grab.w, grab.h, grab.bgra, grab.method, grab.has_alpha, grab.effective_scale, save, quick_policy, source);
            }
            Err(GrabError::NoScreenPermission) => {
                log::warn!("window shot failed: screen recording permission missing");
                self.track_error("capture", "no_permission");
                self.end_capture();
                self.dismiss_capture_toast();
                self.island(self.no_screen_permission_island());
            }
            Err(GrabError::ProtectedOrBlank) => {
                log::info!("window shot refused: protected or blank");
                let quick_mode = if source == CaptureToastSource::ActiveWindow { "active" } else { "pick" };
                self.track(
                    crate::ports::TelemetryEvent::activity("capture_quick_completed", Some("capture_quick"))
                        .prop("mode", quick_mode)
                        .prop("fallback", "none")
                        .prop("blocked", true),
                );
                self.end_capture();
                self.dismiss_capture_toast();
                self.island(IslandEvent::new(IslandKind::Problem, self.t("island.window.protected")).detail(self.t("island.window.protectedDetail")));
            }
        }
    }
}

/// `grab_window` 반환 payload(`clippy::type_complexity` 회피).
struct GrabbedWindow {
    w: u32,
    h: u32,
    bgra: Vec<u8>,
    method: &'static str,
    has_alpha: bool,
    effective_scale: Option<f64>,
}

impl InkService {
    /// WGC → 정지 스냅숏(F2) 또는 지금 화면(Shift+F2) 자르기.
    fn grab_window(&mut self, w: &WindowInfo) -> Result<GrabbedWindow, GrabError> {
        match self.ports.screen.capture_window(w.handle, w.rect) {
            Ok(mut s) if s.width > 0 && s.height > 0 && image::blankness(&s.bgra) == Blankness::Content => {
                // 사용자 결정: 귀만 투명 — 창 안 반투명(아크릴 등)은 불투명으로, 둥근 모서리 바깥만 알파 0
                image::make_opaque(&mut s.bgra);
                let has_alpha = s.corner_radius > 0;
                if has_alpha {
                    image::mask_round_corners(&mut s.bgra, s.width, s.height, s.corner_radius);
                }
                return Ok(GrabbedWindow {
                    w: s.width,
                    h: s.height,
                    bgra: s.bgra,
                    method: s.method,
                    has_alpha,
                    effective_scale: s.effective_scale,
                });
            }
            Err(e) if e.starts_with(WINDOW_PROTECTED) => return Err(GrabError::ProtectedOrBlank),
            Err(e) if e.starts_with(NO_SCREEN_PERMISSION) && self.cap.frames.is_empty() => return Err(GrabError::NoScreenPermission),
            Ok(s) => log::info!("window capture {} gave a blank frame, cropping the snapshot", s.method),
            Err(e) => log::info!("window capture unavailable ({e}), cropping the snapshot"),
        }
        let layout = self.snapshot.as_ref().map(|s| s.layout.clone()).unwrap_or_else(|| self.ports.monitors.layout());
        let fresh: Vec<Frame>;
        let used_fresh_capture = self.cap.frames.is_empty();
        let frames: &[Frame] = if used_fresh_capture {
            self.ports.overlay.cancel_afterimage();
            fresh = match self.ports.screen.capture(&layout) {
                Ok(f) => f,
                Err(e) if e.starts_with(NO_SCREEN_PERMISSION) => return Err(GrabError::NoScreenPermission),
                Err(_) => return Err(GrabError::ProtectedOrBlank),
            };
            &fresh
        } else {
            &self.cap.frames
        };
        let refs: Vec<FrameRef> = frames
            .iter()
            .filter_map(|f| layout.monitors.iter().find(|m| m.id == f.monitor_id).map(|m| FrameRef { bounds: m.bounds, w: f.width, h: f.height, bgra: &f.bgra }))
            .collect();
        let (cw, ch, px) = image::crop(&refs, w.rect);
        if used_fresh_capture {
            self.ports.screen.clear_cached_frames();
        }
        match windowshot::after_fallback(image::blankness(&px)) {
            ShotNext::Use => Ok(GrabbedWindow {
                w: cw,
                h: ch,
                bgra: px,
                method: "snapshot",
                has_alpha: false,
                effective_scale: None,
            }),
            _ => Err(GrabError::ProtectedOrBlank),
        }
    }

    /// F1 확정과 같은 결과 길(R-OUT): 화면을 먼저 돌려주고 → 클립보드·저장 → 우측 하단 완료 프리뷰 카드.
    #[allow(clippy::too_many_arguments)]
    fn deliver_window(
        &mut self,
        w: &WindowInfo,
        cw: u32,
        ch: u32,
        px: Vec<u8>,
        method: &str,
        has_alpha: bool,
        eff_scale: Option<f64>,
        save: bool,
        quick_policy: bool,
        source: CaptureToastSource,
    ) {
        let app = Some(w.exe.trim_end_matches(".exe").to_string()).filter(|s| !s.is_empty());
        let is_overlay_capture = matches!(self.mode, Mode::Capture { .. });
        let layout = self.snapshot.as_ref().map(|s| s.layout.clone()).unwrap_or_else(|| self.ports.monitors.layout());
        let feedback_session = self.session().unwrap_or_else(|| {
            self.session_seq += 1;
            self.session_seq
        });
        let use_shutter_flash = !is_overlay_capture || matches!(source, CaptureToastSource::ActiveWindow | CaptureToastSource::QuickScreen | CaptureToastSource::LastRange);
        let center = PhysPoint { x: w.rect.x + w.rect.w / 2, y: w.rect.y + w.rect.h / 2 };
        let mon = layout.monitor_at(center).or_else(|| layout.nearest(center));
        let monitor_id = mon.map(|m| m.id);
        let handoff = monitor_id.map(|id| CaptureHandoff {
            rect: w.rect,
            monitor_id: id,
            layout_fingerprint: layout.fingerprint(),
            frame: self.cap.frames.iter().find(|f| f.monitor_id == id).cloned(),
            at: Instant::now(),
        });
        if self.snapshot.is_some() {
            // Shift+F1 "직전 범위"가 이 창 자리를 다시 찍을 수 있게
            self.remember_range(w.rect);
        }
        let target_folder = self.resolve_capture_folder(quick_policy);
        let (mut source_scale, mut scale_known, spans_mixed_dpi) = Self::capture_scale_for_rect(w.rect, &layout);
        if let Some(es) = eff_scale {
            if es.is_finite() && es > 0.0 {
                source_scale = es;
                scale_known = true;
            }
        } else if method != "snapshot" && scale_known && !spans_mixed_dpi {
            let ratio = cw as f64 / w.rect.w.max(1) as f64;
            source_scale = (source_scale * ratio).max(0.1);
        }
        self.cap.capture_seq += 1;
        let cap_id = self.cap.capture_seq;
        let mut capture = LastCapture {
            id: cap_id,
            w: cw,
            h: ch,
            bgra: Arc::new(px),
            app,
            hex: None,
            source,
            target_folder,
            saved_path: None,
            saved_name: None,
            saved_bytes: None,
            saved_format: None,
            saved_width: None,
            saved_height: None,
            saved_quality: None,
            saved_scale_mode: None,
            thumb_url: None,
            copied: false,
            occluded_included: method != "snapshot",
            monitor_id,
            has_alpha,
            source_scale,
            scale_known,
            spans_mixed_dpi,
        };
        self.cap.repeat = Some(if source == CaptureToastSource::ActiveWindow {
            crate::capture_extra::RepeatTarget::ActiveWindow { quick_policy }
        } else {
            crate::capture_extra::RepeatTarget::Window { handle: w.handle, pid: w.pid, quick_policy }
        });
        let recent_thumb = self.remember_capture(&capture);
        let thumb_url = self.preview_thumbnail(capture.w, capture.h, &capture.bgra, recent_thumb);
        capture.thumb_url = Some(thumb_url);
        self.cap.last = Some(capture);
        if is_overlay_capture {
            self.end_capture();
        } else {
            self.emit_state();
        }
        if use_shutter_flash {
            self.ports.overlay.flash_shutter(feedback_session, w.rect, &layout);
        } else {
            self.ports.overlay.flash_afterimage(feedback_session, w.rect, &layout);
        }
        self.maybe_play_shutter_sound();
        let can_draw = handoff.is_some();
        self.cap.handoff = handoff;
        let quick_mode = if source == CaptureToastSource::ActiveWindow { "active" } else { "pick" };
        let quick_fallback = match method {
            "wgc" | "wgc_win" => "wgc",
            "printwindow" | "print_window" => "printwindow",
            "bitblt" | "gdi" => "bitblt",
            _ => "none",
        };
        self.track(
            crate::ports::TelemetryEvent::activity("capture_quick_completed", Some("capture_quick"))
                .prop("mode", quick_mode)
                .prop("fallback", quick_fallback)
                .prop("blocked", false),
        );

        let result = self.resolve_capture_result(quick_policy);
        let do_copy = !save && result != "save";
        let do_save = save || result == "save" || result == "both";
        let mut copied = false;
        if do_copy {
            let Some(last) = self.cap.last.clone() else { return };
            let copy_res = if last.has_alpha {
                self.ports.clipboard.set_image_preserving_alpha(last.w, last.h, &last.bgra)
            } else {
                self.ports.clipboard.set_image(last.w, last.h, &last.bgra)
            };
            match copy_res {
                Ok(()) => {
                    copied = true;
                    if let Some(cur) = self.cap.last.as_mut() {
                        cur.copied = true;
                    }
                }
                Err(e) => {
                    log::warn!("clipboard: {e}");
                    self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.copyError")));
                    return;
                }
            }
        }
        if do_save {
            let Some(last) = self.cap.last.clone() else { return };
            let opts = self.current_save_opts(&last, None);
            let target = self.next_save_target_in_with_ext(&last.target_folder, last.app.clone(), opts.format.ext());
            self.cap.save_req_seq += 1;
            let ticket = crate::capture::ImageSaveTicket {
                req_seq: self.cap.save_req_seq,
                capture_id: last.id,
                pin_id: None,
                kind: crate::capture::SaveTicketKind::InitialCapture,
                folder: target.folder,
                stem: target.stem,
                date_dir: target.date_dir,
                w: last.w,
                h: last.h,
                bgra: last.bgra.clone(),
                app: last.app.clone(),
                hex: last.hex.clone(),
                thumb_url: last.thumb_url.clone(),
                occluded_included: last.occluded_included,
                monitor_id: last.monitor_id,
                opts,
                source: last.source,
                target_folder: last.target_folder.clone(),
                can_draw,
                copied,
                is_toast_trigger: false,
                expected_toast_id: None,
            };
            self.dispatch_image_save(ticket);
            return;
        }
        let Some(last) = self.cap.last.clone() else { return };
        let ev = self.make_toast_event(CaptureToastKind::Copy, &last, false, false, can_draw);
        self.emit_capture_toast(ev);
    }
}

#[cfg(test)]
mod tests {
    use super::window_label;
    use ink_domain::shortcuts::Platform;

    #[test]
    fn 창_고르기에는_앱_이름만_쓴다() {
        assert_eq!(window_label("notepad.exe", "Notepad", Platform::Win), "Notepad");
        assert_eq!(window_label("safari", "com.apple.Safari", Platform::Mac), "Safari");
        assert_eq!(window_label("textedit", "com.apple.TextEdit", Platform::Mac), "TextEdit");
        assert_eq!(window_label("", "com.apple.TextEdit", Platform::Mac), "TextEdit");
        assert_eq!(window_label("", "임의의 창 클래스", Platform::Win), "");
        assert_eq!(window_label("", "", Platform::Mac), "");
    }
}
