use crate::actions::{release_capture_frame_later, release_discarded_capture_later, ACTION_TO_DRAW};
use crate::island::{
    hide_capture_toast_at, island_placement, monitor_island_placement,
    resolve_capture_toast_placement, set_island_dock, should_schedule_island_fallback,
    show_capture_toast, show_island, CaptureToastState, IslandGen,
};
use crate::tray::{light_taskbar, refresh_window_titles, set_tray_icon, tooltip};
use crate::tray_art::TrayMode;
use crate::{
    adapters, chrome, island_hit, overlay, pin_toolbar, rec_frame, state_lang, timer, update,
    zoom_hud, Ink, CAPTURE_TOAST, EVT_CAPTURE, EVT_CAPTURE_COMMAND, EVT_CAPTURE_GESTURE,
    EVT_CAPTURE_TOAST, EVT_DRAW, EVT_DRAW_COMMAND, EVT_ISLAND, EVT_ISLAND_GEN, EVT_STATE, ISLAND,
    TRAY_ID, WIZARD,
};
use ink_app::{InkState, IslandEvent, IslandKind, IslandStage, Notifier};
use ink_domain::geometry::PhysRect;
use ink_domain::i18n::Lang;
use ink_domain::selection::Phase;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, Runtime};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ModeIslandKey {
    pub(crate) variant: String,
    pub(crate) monitor_id: Option<u32>,
    pub(crate) avoid_rect: Option<PhysRect>,
}

fn can_skip_island_reposition(
    was_mode_active: bool,
    prev: Option<&ModeIslandKey>,
    event: &IslandEvent,
) -> bool {
    if !was_mode_active || event.kind != IslandKind::Mode {
        return false;
    }
    let Some(variant) = event.variant.as_deref() else {
        return false;
    };
    // 판서·칠판은 패치마다 다시 표시해 섬의 Z 순서를 오버레이 위로 세운다(활성화된 판서 창이 섬을 덮는 것 방지).
    if !matches!(variant, "zoom") {
        return false;
    }
    prev.is_some_and(|p| {
        p.variant == variant && p.monitor_id == event.monitor_id && p.avoid_rect == event.avoid_rect
    })
}

fn island_event_targets(
    kind: IslandKind,
    wizard_open: bool,
    capture_toast_present: bool,
) -> Vec<&'static str> {
    let mut targets = vec![ISLAND];
    if kind == IslandKind::Problem && capture_toast_present {
        targets.push(CAPTURE_TOAST);
    }
    if kind == IslandKind::Result && wizard_open {
        targets.push(WIZARD);
    }
    targets
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IslandStagePlan {
    Commit { force_show: bool },
    PrepareHidden,
    CancelHidden,
    Ignore,
}

fn plan_island_stage(stage: IslandStage, island_shown: bool, was_staged: bool) -> IslandStagePlan {
    match stage {
        IslandStage::Prepare => {
            if island_shown {
                IslandStagePlan::Ignore
            } else {
                IslandStagePlan::PrepareHidden
            }
        }
        IslandStage::CancelPrepare => {
            if was_staged && !island_shown {
                IslandStagePlan::CancelHidden
            } else {
                IslandStagePlan::Ignore
            }
        }
        IslandStage::Commit => IslandStagePlan::Commit {
            force_show: was_staged,
        },
    }
}

#[cfg_attr(not(test), allow(dead_code))]
fn dispatch_island_placement<T>(
    mode_island_active: &AtomicBool,
    last_mode_variant: &Mutex<Option<ModeIslandKey>>,
    event: &IslandEvent,
    place_fn: impl FnOnce() -> T,
    show_fn: impl FnOnce(T, bool),
) {
    dispatch_island_placement_with_force(
        mode_island_active,
        last_mode_variant,
        event,
        false,
        place_fn,
        show_fn,
    );
}

fn dispatch_island_placement_with_force<T>(
    mode_island_active: &AtomicBool,
    last_mode_variant: &Mutex<Option<ModeIslandKey>>,
    event: &IslandEvent,
    force_show: bool,
    place_fn: impl FnOnce() -> T,
    show_fn: impl FnOnce(T, bool),
) {
    if event.kind == IslandKind::End {
        mode_island_active.store(false, Ordering::SeqCst);
        *last_mode_variant.lock().unwrap_or_else(|e| e.into_inner()) = None;
        return;
    }
    let was_mode_active = if event.kind == IslandKind::Mode {
        mode_island_active.swap(true, Ordering::SeqCst)
    } else {
        mode_island_active.load(Ordering::SeqCst)
    };
    let prev_key = if event.kind == IslandKind::Mode {
        let next_key = event.variant.as_ref().map(|variant| ModeIslandKey {
            variant: variant.clone(),
            monitor_id: event.monitor_id,
            avoid_rect: event.avoid_rect,
        });
        let mut guard = last_mode_variant.lock().unwrap_or_else(|e| e.into_inner());
        let prev = guard.clone();
        *guard = next_key;
        prev
    } else {
        *last_mode_variant.lock().unwrap_or_else(|e| e.into_inner()) = None;
        None
    };
    if force_show || !can_skip_island_reposition(was_mode_active, prev_key.as_ref(), event) {
        let mode_active = mode_island_active.load(Ordering::SeqCst);
        let keep_open = !should_schedule_island_fallback(event.kind, mode_active);
        let placed = place_fn();
        show_fn(placed, keep_open);
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct IslandCaptureKey {
    session: u64,
    phase: Phase,
    path: Vec<String>,
    level: i32,
    magnet: bool,
    cursor_included: bool,
    help: bool,
}

pub(crate) type IslandCaptureSnapshot = (IslandCaptureKey, Option<(i32, i32)>, Instant);

pub(crate) struct TauriNotifier<R: Runtime> {
    pub(crate) app: AppHandle<R>,
    /// 마지막으로 그린 (상태, 밝은 작업 표시줄) — 같으면 아이콘을 다시 그리지 않는다
    pub(crate) tray_mode: Mutex<Option<(TrayMode, bool)>>,
    /// 마지막으로 설정한 트레이 툴팁 — 바뀌거나 언어가 바뀔 때만 갱신
    pub(crate) tray_tooltip: Mutex<Option<String>>,
    /// 마지막으로 창 제목에 반영한 언어 — 언어가 바뀌면 열린 창 제목도 갱신
    pub(crate) last_lang: Mutex<Option<Lang>>,
    /// 같은 자리에 머무는 동안에는 네이티브 창을 다시 옮기지 않는다.
    pub(crate) capture_island_rect: Mutex<Option<PhysRect>>,
    /// 모드 섬에 마지막으로 보낸 캡처 상태 지문 + 크기 + 시각(델타·100ms 스로틀).
    pub(crate) last_island_state: Mutex<Option<IslandCaptureSnapshot>>,
    /// 마지막으로 네이티브 Class A 창에 반영한 다크 여부(서비스 잠금 밖에서 동기화).
    pub(crate) last_dark: Mutex<Option<bool>>,
    /// 모드 섬(판서·칠판·확대·녹화·캡처)이 떠 있는 동안 8초 안전 숨김을 걸지 않는다.
    pub(crate) mode_island_active: AtomicBool,
    /// 직전 모드 섬의 배치 키(variant·모니터·회피 사각형) — 같은 상태 갱신 중 불필요한 모니터 탐색·SetWindowPos 생략.
    pub(crate) last_mode_variant: Mutex<Option<ModeIslandKey>>,
}

impl<R: Runtime> Notifier for TauriNotifier<R> {
    fn state(&self, state: &InkState) {
        island_hit::mode(&self.app, state.mode);
        let app_mode = self.app.clone();
        let next_mode = state.mode;
        overlay::defer(&self.app, move |_| {
            pin_toolbar::on_mode_changed(&app_mode, next_mode);
        });
        perf_emit!(EVT_STATE, "*", json: state);
        let _ = self.app.emit(EVT_STATE, state);
        update::on_mode_idle(&self.app, state.mode == ink_domain::mode::Mode::Idle);
        let dark = chrome::resolve_dark(&state.theme);
        let dark_changed = {
            let mut last = self.last_dark.lock().unwrap_or_else(|e| e.into_inner());
            if *last != Some(dark) {
                *last = Some(dark);
                true
            } else {
                false
            }
        };
        if dark_changed {
            // 지연 실행 시점의 최신 테마를 메인 스레드에서 다시 읽어 역전(A→B 레이스)을 방지한다.
            overlay::defer(&self.app, move |app| {
                let dark = chrome::is_dark_for_app(app);
                chrome::sync_class_a_theme(app, dark);
                timer::sync_theme(app, dark);
            });
        }
        // 녹화 범위 꺾쇠 창(단계 6.4) — 녹화 중이면 그 모니터를 덮고, 아니면 숨김
        rec_frame::sync(&self.app, &state.recording);
        let mode = if state.recording.active {
            TrayMode::Recording
        } else if state.hotkeys_enabled {
            TrayMode::Ready
        } else {
            TrayMode::Off
        };
        let light = light_taskbar();
        let key = (mode, light);
        let icon_changed = {
            let mut last = self.tray_mode.lock().unwrap_or_else(|e| e.into_inner());
            if *last != Some(key) {
                *last = Some(key);
                true
            } else {
                false
            }
        };
        if icon_changed {
            set_tray_icon(&self.app, mode, light);
        }
        let tip = tooltip(state);
        let tip_changed = {
            let mut last = self.tray_tooltip.lock().unwrap_or_else(|e| e.into_inner());
            if last.as_deref() != Some(tip.as_str()) {
                *last = Some(tip.clone());
                true
            } else {
                false
            }
        };
        if tip_changed {
            if let Some(tray) = self.app.tray_by_id(TRAY_ID) {
                let _ = tray.set_tooltip(Some(tip));
            }
        }
        let lang = state_lang(state);
        let lang_changed = {
            let mut last = self.last_lang.lock().unwrap_or_else(|e| e.into_inner());
            if *last != Some(lang) {
                *last = Some(lang);
                true
            } else {
                false
            }
        };
        if lang_changed {
            refresh_window_titles(&self.app, lang);
        }
    }

    fn island(&self, event: &IslandEvent) {
        log::debug!("island {:?} stage={:?}", event.kind, event.stage);
        let island_gen = self.app.state::<IslandGen>();
        let force_show = match plan_island_stage(event.stage, island_gen.is_shown(), island_gen.is_staged()) {
            IslandStagePlan::Ignore => {
                if event.stage == IslandStage::CancelPrepare {
                    island_gen.set_staged(false);
                }
                return;
            }
            IslandStagePlan::PrepareHidden => {
                island_gen.set_staged(true);
                perf_emit!(EVT_ISLAND, ISLAND, json: event);
                let _ = self.app.emit_to(ISLAND, EVT_ISLAND, event);
                return;
            }
            IslandStagePlan::CancelHidden => {
                island_gen.set_staged(false);
                perf_emit!(EVT_ISLAND, ISLAND, json: event);
                let _ = self.app.emit_to(ISLAND, EVT_ISLAND, event);
                return;
            }
            IslandStagePlan::Commit { force_show } => {
                island_gen.take_staged();
                force_show
            }
        };
        // 모드 끝은 거두기만 — 창을 새로 보이지 않는다(UI가 섬을 치우면 창도 숨김)
        if event.kind == IslandKind::End {
            self.mode_island_active.store(false, Ordering::SeqCst);
            *self.last_mode_variant.lock().unwrap_or_else(|e| e.into_inner()) = None;
            *self.last_island_state.lock().unwrap_or_else(|e| e.into_inner()) = None;
            if self.capture_island_rect.lock().unwrap_or_else(|e| e.into_inner()).take().is_some() {
                let g = self.app.state::<IslandGen>().0.fetch_add(1, Ordering::SeqCst) + 1;
                let _ = self.app.emit_to(ISLAND, EVT_ISLAND_GEN, g);
            }
        } else {
            let capture_mode = event.kind == IslandKind::Mode && matches!(event.variant.as_deref(), Some("region" | "window"));
            dispatch_island_placement_with_force(
                &self.mode_island_active,
                &self.last_mode_variant,
                event,
                force_show,
                || monitor_island_placement(&self.app, event.monitor_id, event.avoid_rect),
                |placement, keep_open| {
                    if let Some((_, dock)) = placement {
                        set_island_dock(&self.app, dock);
                    }
                    let target = placement.map(|(r, _)| r);
                    *self.capture_island_rect.lock().unwrap_or_else(|e| e.into_inner()) = target.filter(|_| capture_mode);
                    show_island(&self.app, target, keep_open);
                },
            );
        }
        if event.secondary_button.as_ref().is_some_and(|b| b.action == ACTION_TO_DRAW) {
            release_capture_frame_later(&self.app);
        }
        if event.button.as_ref().is_some_and(|b| b.action == ink_app::capture::ACTION_CAPTURE_RESTORE) {
            release_discarded_capture_later(&self.app);
        }
        let targets = island_event_targets(
            event.kind,
            self.app.get_webview_window(WIZARD).is_some(),
            self.app.get_webview_window(CAPTURE_TOAST).is_some(),
        );
        for target in targets {
            perf_emit!(EVT_ISLAND, target, json: event);
            let _ = self.app.emit_to(target, EVT_ISLAND, event);
        }
    }

    fn capture(&self, view: &ink_app::CaptureView) {
        // 드래그 중에는 섬 창 이동·도크 전환 SetWindowPos를 보류해 창 이동 경합을 없앤다(Confirmed/Hover 시 복귀).
        if view.selection.phase != ink_domain::selection::Phase::Drag {
            if let Some(monitor) = &view.island_monitor {
                let (next, dock) = island_placement(monitor, view.selection.rect);
                set_island_dock(&self.app, dock);
                let previous = self.capture_island_rect.lock().unwrap_or_else(|e| e.into_inner()).replace(next);
                if previous != Some(next) {
                    show_island(&self.app, Some(next), true);
                }
            }
        }
        // 모드 섬(`ink-island`)에는 상태/경로 전이 또는 크기 변경(드래그 중 100ms 이상 경과) 시에만 델타 송신
        let next_key = IslandCaptureKey {
            session: view.session,
            phase: view.selection.phase.clone(),
            path: view.selection.path.clone(),
            level: view.selection.level,
            magnet: view.selection.magnet,
            cursor_included: view.selection.cursor_included,
            help: view.selection.help,
        };
        let next_size = view.selection.rect.map(|r| (r.w, r.h));
        let now = Instant::now();
        let emit_island = {
            let mut guard = self.last_island_state.lock().unwrap_or_else(|e| e.into_inner());
            let send = match guard.as_ref() {
                None => true,
                Some((prev_key, prev_size, prev_at)) => {
                    if prev_key != &next_key {
                        true
                    } else if *prev_size != next_size {
                        next_key.phase != Phase::Drag || now.saturating_duration_since(*prev_at) >= Duration::from_millis(100)
                    } else {
                        false
                    }
                }
            };
            if send {
                *guard = Some((next_key, next_size, now));
            }
            send
        };
        if emit_island {
            perf_emit!(EVT_CAPTURE, ISLAND, json: view);
            let _ = self.app.emit_to(ISLAND, EVT_CAPTURE, view);
        }

        // 오버레이 창에는 Tauri Channel을 우선 사용하고, 미등록 창만 창 지정 emit_to로 폴백한다(전역 emit 제거)
        let channels = self.app.try_state::<overlay::CaptureChannels>();
        let mut targets: Vec<u32> = if let Some(ids) = &view.target_monitors {
            ids.clone()
        } else {
            let mut all_ids: Vec<u32> = self
                .app
                .webview_windows()
                .keys()
                .filter_map(|l| overlay::monitor_of(l))
                .collect();
            if let Some(ch) = &channels {
                for id in ch.monitor_ids() {
                    if !all_ids.contains(&id) {
                        all_ids.push(id);
                    }
                }
            }
            all_ids
        };
        targets.sort_unstable();
        targets.dedup();
        for mon_id in targets {
            let sent_via_ch = channels.as_ref().is_some_and(|ch| ch.send_view(mon_id, view));
            if !sent_via_ch {
                let target_label = overlay::label(mon_id);
                perf_emit!(EVT_CAPTURE, &target_label, json: view);
                let _ = self.app.emit_to(target_label, EVT_CAPTURE, view);
            }
        }
    }

    fn capture_gesture(&self, monitor_id: Option<u32>, gesture: &ink_app::state::CaptureGestureContext) {
        let ch = self.app.try_state::<overlay::CaptureChannels>();
        let emit_fallback = |id: u32| {
            let _ = self.app.emit_to(overlay::label(id), EVT_CAPTURE_GESTURE, gesture);
        };
        if let Some(id) = monitor_id {
            if !ch.as_ref().is_some_and(|c| c.send_gesture(id, gesture)) {
                emit_fallback(id);
            }
        } else {
            let mut ids: Vec<u32> = ch.as_ref().map(|c| c.monitor_ids()).unwrap_or_default();
            for (l, _) in self.app.webview_windows() {
                if let Some(id) = overlay::monitor_of(&l) {
                    ids.push(id);
                }
            }
            ids.sort_unstable();
            ids.dedup();
            for id in ids {
                if !ch.as_ref().is_some_and(|c| c.send_gesture(id, gesture)) {
                    emit_fallback(id);
                }
            }
        }
    }

    fn capture_command(&self, session: u64, monitor_id: u32, command: &str) {
        let _ = self.app.emit(EVT_CAPTURE_COMMAND, serde_json::json!({ "session": session, "monitorId": monitor_id, "command": command }));
    }

    fn draw(&self, session: &ink_app::DrawSession) {
        perf_emit!(EVT_DRAW, "*", json: session);
        let _ = self.app.emit(EVT_DRAW, session);
    }

    fn draw_command(&self, session: u64, command: &str) {
        let payload = serde_json::json!({ "session": session, "command": command });
        perf_emit!(EVT_DRAW_COMMAND, "*", json: &payload);
        let _ = self.app.emit(EVT_DRAW_COMMAND, payload);
    }

    fn zoom(&self, state: Option<&ink_app::LiveZoomState>) {
        zoom_hud::emit(&self.app, state);
    }

    fn record_frame(&self, rect: Option<ink_domain::geometry::PhysRect>) {
        rec_frame::set_rect(&self.app, rect);
    }

    fn capture_toast(&self, event: Option<&ink_app::CaptureToastEvent>) {
        match event {
            Some(ev) => {
                if ev.can_draw {
                    release_capture_frame_later(&self.app);
                }
                let target = resolve_capture_toast_placement(&self.app, ev.monitor_id);
                show_capture_toast(&self.app, target, &ev.duration, ev.morphed, ev.id);
                let _ = self.app.emit(EVT_CAPTURE_TOAST, Some(ev));
            }
            None => {
                if let Some(st) = self.app.try_state::<CaptureToastState>() {
                    st.active_id.store(0, Ordering::SeqCst);
                    let generation = st.gen.fetch_add(1, Ordering::SeqCst) + 1;
                    st.paused.store(false, Ordering::SeqCst);
                    hide_capture_toast_at(&self.app, generation, None);
                }
                let _ = self.app.emit(EVT_CAPTURE_TOAST, None::<ink_app::CaptureToastEvent>);
            }
        }
    }

    fn play_shutter_sound(&self) {
        #[cfg(target_os = "macos")]
        {
            let _ = self.app.run_on_main_thread(ink_platform_macos::sound::play_shutter);
        }
        #[cfg(windows)]
        {
            ink_platform_windows::sound::play_shutter();
        }
    }

    fn spawn_image_save(&self, ticket: ink_app::ImageSaveTicket) -> bool {
        let app = self.app.clone();
        let pictures = adapters::pictures_dir(&app);
        tauri::async_runtime::spawn(async move {
            let t_ticket = ticket.clone();
            let res = match tauri::async_runtime::spawn_blocking(move || adapters::run_image_save_blocking(&pictures, &t_ticket)).await {
                Ok(r) => r,
                Err(e) => Err(format!("save worker panicked: {e}")),
            };
            let h = app.clone();
            let _ = app.run_on_main_thread(move || {
                if let Some(ink) = h.try_state::<Ink>() {
                    ink.lock().complete_image_save(ticket, res);
                }
            });
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mode_event(variant: &str, monitor_id: Option<u32>, avoid_rect: Option<PhysRect>) -> IslandEvent {
        let mut ev = IslandEvent::new(IslandKind::Mode, "test").variant(variant);
        ev.monitor_id = monitor_id;
        ev.avoid_rect = avoid_rect;
        ev
    }

    #[test]
    fn draw_and_board_reposition_every_patch_zoom_skips_same_placement() {
        use std::sync::atomic::AtomicUsize;

        let active = AtomicBool::new(false);
        let last = Mutex::new(None);
        let place_count = AtomicUsize::new(0);
        let show_count = AtomicUsize::new(0);
        let send = |ev: &IslandEvent| {
            dispatch_island_placement(
                &active,
                &last,
                ev,
                || {
                    place_count.fetch_add(1, Ordering::SeqCst);
                    ev.monitor_id
                },
                |_placed, _keep_open| {
                    show_count.fetch_add(1, Ordering::SeqCst);
                },
            );
        };
        let counts = || {
            (
                place_count.load(Ordering::SeqCst),
                show_count.load(Ordering::SeqCst),
            )
        };

        // 1. 첫 draw 진입 시 1회 배치
        send(&mode_event("draw", Some(1), None));
        assert_eq!(counts(), (1, 1));

        // 2. draw 패치는 매번 다시 표시한다(섬 Z 순서 유지)
        for _ in 0..20 {
            let mut patch = mode_event("draw", Some(1), None);
            patch.avoid = Some(true);
            patch.idle_dim = Some(false);
            send(&patch);
        }
        assert_eq!(counts(), (21, 21));

        // 3. board도 패치마다 다시 표시
        send(&mode_event("board", Some(1), None));
        assert_eq!(counts(), (22, 22));
        for _ in 0..10 {
            send(&mode_event("board", Some(1), None));
        }
        assert_eq!(counts(), (32, 32));

        // 4. 모니터 변경 또는 avoid_rect 변경 시 재배치
        send(&mode_event("board", Some(2), None));
        assert_eq!(counts(), (33, 33));
        send(&mode_event("board", Some(2), Some(PhysRect::new(0, 0, 100, 50))));
        assert_eq!(counts(), (34, 34));

        // 5. zoom도 동일 배치만 생략, 모니터 변경 시 재배치
        send(&mode_event("zoom", Some(2), None));
        assert_eq!(counts(), (35, 35));
        send(&mode_event("zoom", Some(2), None));
        assert_eq!(counts(), (35, 35));
        send(&mode_event("zoom", Some(1), None));
        assert_eq!(counts(), (36, 36));

        // 6. 판서 중 Info 알림(모두 지우기 [되돌리기]) 수신 시 mode_island_active 유지 + last_mode_variant 초기화
        let info = IslandEvent::new(IslandKind::Info, "판서를 모두 지웠어요").button("되돌리기", "draw.undo", None);
        send(&info);
        assert_eq!(counts(), (37, 37));
        assert!(active.load(Ordering::SeqCst));
        assert!(last.lock().unwrap().is_none());

        // 다음 Mode 이벤트는 다시 1회 배치
        send(&mode_event("draw", Some(1), None));
        assert_eq!(counts(), (38, 38));

        // 7. End 수신 시 상태 초기화 및 추가 배치 없음
        send(&IslandEvent::new(IslandKind::End, ""));
        assert!(!active.load(Ordering::SeqCst));
        assert!(last.lock().unwrap().is_none());
        assert_eq!(counts(), (38, 38));
    }

    #[test]
    fn island_event_targets_limits_broadcast_to_subscribers() {
        assert_eq!(island_event_targets(IslandKind::Mode, true, true), vec![ISLAND]);
        assert_eq!(island_event_targets(IslandKind::Info, true, true), vec![ISLAND]);
        assert_eq!(island_event_targets(IslandKind::End, true, true), vec![ISLAND]);
        assert_eq!(island_event_targets(IslandKind::Off, true, true), vec![ISLAND]);
        assert_eq!(
            island_event_targets(IslandKind::Problem, false, false),
            vec![ISLAND]
        );
        assert_eq!(
            island_event_targets(IslandKind::Problem, true, true),
            vec![ISLAND, CAPTURE_TOAST]
        );
        assert_eq!(
            island_event_targets(IslandKind::Result, false, true),
            vec![ISLAND]
        );
        assert_eq!(
            island_event_targets(IslandKind::Result, true, true),
            vec![ISLAND, WIZARD]
        );
    }

    #[test]
    fn plan_island_stage_truth_table() {
        assert_eq!(
            plan_island_stage(IslandStage::Prepare, false, false),
            IslandStagePlan::PrepareHidden
        );
        assert_eq!(
            plan_island_stage(IslandStage::Prepare, true, false),
            IslandStagePlan::Ignore
        );
        assert_eq!(
            plan_island_stage(IslandStage::CancelPrepare, false, true),
            IslandStagePlan::CancelHidden
        );
        assert_eq!(
            plan_island_stage(IslandStage::CancelPrepare, false, false),
            IslandStagePlan::Ignore
        );
        assert_eq!(
            plan_island_stage(IslandStage::CancelPrepare, true, true),
            IslandStagePlan::Ignore
        );
        assert_eq!(
            plan_island_stage(IslandStage::Commit, false, true),
            IslandStagePlan::Commit { force_show: true }
        );
        assert_eq!(
            plan_island_stage(IslandStage::Commit, false, false),
            IslandStagePlan::Commit { force_show: false }
        );
        assert_eq!(
            plan_island_stage(IslandStage::Commit, true, false),
            IslandStagePlan::Commit { force_show: false }
        );
    }

    #[test]
    fn force_show_after_prepare_never_skips_show_even_when_key_matches() {
        use std::sync::atomic::AtomicUsize;

        let active = AtomicBool::new(true);
        let last = Mutex::new(Some(ModeIslandKey {
            variant: "zoom".into(),
            monitor_id: Some(1),
            avoid_rect: None,
        }));
        let show_count = AtomicUsize::new(0);
        let zoom_ev = mode_event("zoom", Some(1), None);

        // force_show=false면 동일 키이므로 생략된다
        dispatch_island_placement_with_force(
            &active,
            &last,
            &zoom_ev,
            false,
            || Some(1u32),
            |_placed, _keep_open| {
                show_count.fetch_add(1, Ordering::SeqCst);
            },
        );
        assert_eq!(show_count.load(Ordering::SeqCst), 0);

        // force_show=true(Prepare->Commit 복구)이면 동일 키여도 show_fn을 반드시 호출한다
        dispatch_island_placement_with_force(
            &active,
            &last,
            &zoom_ev,
            true,
            || Some(1u32),
            |_placed, _keep_open| {
                show_count.fetch_add(1, Ordering::SeqCst);
            },
        );
        assert_eq!(show_count.load(Ordering::SeqCst), 1);
    }
}
