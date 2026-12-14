use crate::actions::{release_capture_frame_later, release_discarded_capture_later, ACTION_TO_DRAW};
use crate::island::{
    hide_capture_toast_at, island_fallback_duration, island_placement, monitor_island_placement,
    resolve_capture_toast_placement, set_island_dock, show_capture_toast, show_island,
    CaptureToastState, IslandGen, ISLAND_FALLBACK,
};
use crate::tray::{light_taskbar, refresh_window_titles, set_tray_icon, tooltip_base, with_update_line};
use crate::tray_art::TrayMode;
use crate::{
    adapters, chrome, island_hit, overlay, pin_toolbar, pins, rec_frame, state_lang, timer, update,
    zoom_hud, Ink, CAPTURE_TOAST, EVT_CAPTURE, EVT_CAPTURE_COMMAND, EVT_CAPTURE_GESTURE,
    EVT_CAPTURE_TOAST, EVT_DRAW, EVT_DRAW_CAPTURE_REQUEST, EVT_DRAW_COMMAND, EVT_ISLAND, EVT_ISLAND_GEN, EVT_STATE, ISLAND,
    TRAY_ID, WIZARD,
};
pub(crate) use ink_app::presentation::ModeIslandKey;
use ink_app::presentation::{
    dispatch_island_placement_with_force, island_event_targets, plan_island_stage,
    should_emit_state_to_label, IslandStagePlan, StateFilterCtx,
};
use ink_app::{InkState, IslandEvent, IslandKind, IslandStage, Notifier};
use ink_domain::geometry::PhysRect;
use ink_domain::i18n::Lang;
use ink_domain::mode::Mode;
use ink_domain::selection::Phase;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, Runtime};

const TASKBAR_LIGHT_TTL: Duration = Duration::from_secs(2);
static TASKBAR_LIGHT_EPOCH: AtomicU64 = AtomicU64::new(0);

/// 마지막으로 그린 툴팁의 바탕(언어·상태 줄). 업데이트 상태만 바뀌었을 때 툴팁을 다시 맞추는 데 쓴다.
static TRAY_TOOLTIP_BASE: Mutex<Option<(Lang, String)>> = Mutex::new(None);

/// 업데이트 후보가 바뀌면 트레이 툴팁 첫 줄(새 버전)을 다시 계산한다. 바뀐 경우에만 메인 스레드로 보낸다.
#[cfg(any(target_os = "macos", all(windows, any(feature = "exe-updater", feature = "store-build"))))]
pub(crate) fn refresh_tray_tooltip<R: Runtime>(app: &AppHandle<R>) {
    let Some((lang, base)) = TRAY_TOOLTIP_BASE.lock().unwrap_or_else(|e| e.into_inner()).clone() else {
        return;
    };
    let Some(notifier) = app.try_state::<std::sync::Arc<TauriNotifier<R>>>() else {
        return;
    };
    let tip = with_update_line(lang, base, update::tray_update_version().as_deref());
    if notifier.remember_tooltip(&tip) {
        let h = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Some(tray) = h.tray_by_id(TRAY_ID) {
                let _ = tray.set_tooltip(Some(tip));
            }
        });
    }
}

impl<R: Runtime> TauriNotifier<R> {
    /// 새 툴팁을 기억하고 바뀌었는지 돌려준다.
    fn remember_tooltip(&self, tip: &str) -> bool {
        let mut last = self.tray_tooltip.lock().unwrap_or_else(|e| e.into_inner());
        if last.as_deref() != Some(tip) {
            *last = Some(tip.to_string());
            true
        } else {
            false
        }
    }
}

pub(crate) fn invalidate_taskbar_light_cache() {
    TASKBAR_LIGHT_EPOCH.fetch_add(1, Ordering::SeqCst);
}

fn resolve_taskbar_light(
    cache: &Mutex<Option<(u64, Instant, bool)>>,
    now: Instant,
    probe: impl FnOnce() -> bool,
) -> bool {
    let epoch = TASKBAR_LIGHT_EPOCH.load(Ordering::SeqCst);
    {
        let guard = cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((cached_epoch, cached_at, val)) = *guard {
            if cached_epoch == epoch && now.saturating_duration_since(cached_at) < TASKBAR_LIGHT_TTL {
                return val;
            }
        }
    }
    let val = probe();
    *cache.lock().unwrap_or_else(|e| e.into_inner()) = Some((epoch, now, val));
    val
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
    /// `light_taskbar()` 2초 TTL 캐시 `(epoch, 조회 시각, 값)`.
    pub(crate) taskbar_light_cache: Mutex<Option<(u64, Instant, bool)>>,
    /// 직전 `state()` 송신 메타 `(settings_revision, mode)` — 휴면 보조 창 깨움 생략 판정에 사용.
    pub(crate) last_state_meta: Mutex<Option<(u64, Mode)>>,
}

impl<R: Runtime> Notifier for TauriNotifier<R> {
    fn state(&self, state: &InkState) {
        island_hit::mode(&self.app, state.mode);
        let (settings_changed, mode_changed, prev_mode) = {
            let mut meta = self.last_state_meta.lock().unwrap_or_else(|e| e.into_inner());
            let prev = *meta;
            *meta = Some((state.settings_revision, state.mode));
            (
                prev.is_none_or(|(rev, _)| rev != state.settings_revision),
                prev.is_none_or(|(_, m)| m != state.mode),
                prev.map(|(_, m)| m),
            )
        };
        if mode_changed {
            let app_mode = self.app.clone();
            let next_mode = state.mode;
            overlay::defer(&self.app, move |_| {
                pin_toolbar::on_mode_changed(&app_mode, next_mode);
            });
        }
        let filter_ctx = StateFilterCtx {
            settings_changed,
            mode_changed,
            zoom_mode_edge: matches!(prev_mode, Some(Mode::LiveZoom { .. }))
                || matches!(state.mode, Mode::LiveZoom { .. }),
            overlay_mode_active: matches!(state.mode, Mode::Capture { .. } | Mode::Draw { .. }),
            recording_active: state.recording.active,
            popover_open: crate::windows::is_popover_open(),
            island_active: self
                .app
                .try_state::<IslandGen>()
                .is_some_and(|g| g.is_shown() || g.is_staged()),
            toast_active: self
                .app
                .try_state::<CaptureToastState>()
                .is_some_and(|st| st.is_active()),
            pin_toolbar_open: self
                .app
                .try_state::<pin_toolbar::PinToolbarStore>()
                .is_some_and(|s| s.is_open()),
            update_open: update::is_window_open(),
            standby_pin_id: self
                .app
                .try_state::<pins::PinStore>()
                .and_then(|ps| ps.standby_id()),
        };
        adapters::display_capture(&self.app, state, move |app, state| {
            for label in app.webview_windows().into_keys() {
                if should_emit_state_to_label(&label, filter_ctx) {
                    perf_emit!(EVT_STATE, &label, json: state);
                    let _ = app.emit_to(label.as_str(), EVT_STATE, state);
                }
            }
        });
        update::on_mode_idle(&self.app, state.mode == Mode::Idle);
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
        // 녹화 범위 꺾쇠 창(단계 6.4) + 팝오버 녹화 일시 제외 — `Ink::lock()` 바깥 메인 스레드에서 동기화(macOS dispatch_sync 교착 방지)
        let rec_snapshot = state.recording.clone();
        overlay::defer(&self.app, move |app| {
            rec_frame::sync(app, &rec_snapshot);
            crate::windows::sync_popover_recording_exclusion(app, rec_snapshot.active);
        });
        let mode = if state.recording.active {
            TrayMode::Recording
        } else if state.hotkeys_enabled {
            TrayMode::Ready
        } else {
            TrayMode::Off
        };
        let light = resolve_taskbar_light(&self.taskbar_light_cache, Instant::now(), light_taskbar);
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
        let base = tooltip_base(state);
        *TRAY_TOOLTIP_BASE.lock().unwrap_or_else(|e| e.into_inner()) = Some((state_lang(state), base.clone()));
        let tip = with_update_line(state_lang(state), base, update::tray_update_version().as_deref());
        if self.remember_tooltip(&tip) {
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
            overlay::defer(&self.app, move |app| {
                let latest_lang = crate::lang_of(app);
                refresh_window_titles(app, latest_lang);
            });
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
                adapters::display_capture(&self.app, &g, |app, gen| {
                    let _ = app.emit_to(ISLAND, EVT_ISLAND_GEN, gen);
                });
            }
        } else {
            let capture_mode = event.kind == IslandKind::Mode && matches!(event.variant.as_deref(), Some("region" | "window"));
            let placed_now = dispatch_island_placement_with_force(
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
                    show_island(&self.app, target, keep_open, island_fallback_duration(event.duration_ms));
                },
            );
            #[cfg(windows)]
            if !placed_now
                && event.kind == IslandKind::Mode
                && matches!(event.variant.as_deref(), Some("draw" | "board"))
            {
                // 모니터 열거·위치 이동 SetWindowPos 없이 활성화된 판서 창 위로 섬 Z-order만 경량 보장한다.
                overlay::defer(&self.app, |app| {
                    if let Some(w) = app.get_webview_window(ISLAND) {
                        if let Ok(h) = w.hwnd() {
                            ink_platform_windows::screen::show_island(h.0 as isize, None);
                        }
                    }
                });
            }
            #[cfg(not(windows))]
            let _ = placed_now;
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
        adapters::display_capture(&self.app, event, move |app, event| {
            for target in targets {
                perf_emit!(EVT_ISLAND, target, json: event);
                let _ = app.emit_to(target, EVT_ISLAND, event);
            }
        });
    }

    fn capture(&self, view: &ink_app::CaptureView) {
        // 드래그 중에는 섬 창 이동·도크 전환 SetWindowPos를 보류해 창 이동 경합을 없앤다(Confirmed/Hover 시 복귀).
        if view.selection.phase != ink_domain::selection::Phase::Drag {
            if let Some(monitor) = &view.island_monitor {
                let (next, dock) = island_placement(monitor, view.selection.rect);
                set_island_dock(&self.app, dock);
                let previous = self.capture_island_rect.lock().unwrap_or_else(|e| e.into_inner()).replace(next);
                if previous != Some(next) {
                    show_island(&self.app, Some(next), true, ISLAND_FALLBACK);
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
        let payload = serde_json::json!({ "session": session, "monitorId": monitor_id, "command": command });
        let _ = crate::emit_to_labels(&self.app, EVT_CAPTURE_COMMAND, payload, overlay::is_overlay_label);
    }

    fn draw(&self, session: &ink_app::DrawSession) {
        perf_emit!(EVT_DRAW, "ink-overlay-*", json: session);
        let _ = crate::emit_to_labels(&self.app, EVT_DRAW, session, overlay::is_overlay_label);
    }

    fn draw_command(&self, session: u64, command: &str) {
        let payload = serde_json::json!({ "session": session, "command": command });
        perf_emit!(EVT_DRAW_COMMAND, "ink-overlay-*", json: &payload);
        let _ = crate::emit_to_labels(&self.app, EVT_DRAW_COMMAND, payload, overlay::is_overlay_label);
    }

    fn zoom(&self, state: Option<&ink_app::LiveZoomState>) {
        zoom_hud::emit(&self.app, state);
    }

    fn record_frame(&self, rect: Option<ink_domain::geometry::PhysRect>) {
        rec_frame::set_rect(&self.app, rect);
    }

    fn capture_toast(&self, event: Option<&ink_app::CaptureToastEvent>) {
        adapters::display_capture(&self.app, &event.cloned(), |app, event| {
            if let Some(ev) = event {
                if ev.can_draw {
                    release_capture_frame_later(app);
                }
                let target = resolve_capture_toast_placement(app, ev.monitor_id);
                show_capture_toast(app, target, &ev.duration, ev.morphed, ev.id);
            } else if let Some(st) = app.try_state::<CaptureToastState>() {
                st.active_id.store(0, Ordering::SeqCst);
                let generation = st.gen.fetch_add(1, Ordering::SeqCst) + 1;
                st.paused.store(false, Ordering::SeqCst);
                hide_capture_toast_at(app, generation, None);
            }
            let _ = crate::emit_to_labels(app, EVT_CAPTURE_TOAST, event, |label| {
                matches!(label, CAPTURE_TOAST | WIZARD)
            });
        });
    }

    fn play_shutter_sound(&self) {
        adapters::display_capture(&self.app, &(), |_app, _| {
            #[cfg(target_os = "macos")]
            let _ = _app.run_on_main_thread(ink_platform_macos::sound::play_shutter);
            #[cfg(windows)]
            ink_platform_windows::sound::play_shutter();
        });
    }

    fn spawn_rect_render(
        &self,
        job: ink_app::capture::RectRenderJob,
    ) -> Result<(), ink_app::capture::RectRenderJob> {
        adapters::render_rect(&self.app, job);
        Ok(())
    }

    fn spawn_image_save(&self, ticket: ink_app::ImageSaveTicket) -> bool {
        let app = self.app.clone();
        let pictures = adapters::pictures_dir(&app);
        tauri::async_runtime::spawn(async move {
            let fallback = ticket.clone();
            // 워커가 정한 파일 이름·순번을 담은 티켓으로 완료를 반영한다.
            let worker = tauri::async_runtime::spawn_blocking(move || {
                let mut t_ticket = ticket;
                let res = adapters::run_image_save_blocking(&pictures, &mut t_ticket);
                (t_ticket, res)
            });
            let (ticket, res) = match worker.await {
                Ok(done) => done,
                Err(e) => (fallback, Err(format!("save worker panicked: {e}"))),
            };
            let h = app.clone();
            let _ = app.run_on_main_thread(move || {
                if let Some(ink) = h.try_state::<Ink>() {
                    adapters::commit_capture(|| ink.lock().complete_image_save(ticket, res));
                }
            });
        });
        true
    }

    fn request_save_as(&self, req: ink_app::capture::SaveAsRequest) -> Result<(), Box<ink_app::capture::SaveAsRequest>> {
        // 서비스 잠금 안에서 불린다 — 대화상자는 비동기 작업에서 열고 결과는 메인 스레드로 돌려준다
        tauri::async_runtime::spawn(crate::export::run_toolbar_save_as(self.app.clone(), req));
        Ok(())
    }

    fn request_draw_capture(&self, req: ink_app::DrawCaptureRequest) -> bool {
        let label = overlay::label(req.monitor_id);
        if self.app.get_webview_window(&label).is_none() {
            return false;
        }
        if let Err(e) = self.app.emit_to(&label, EVT_DRAW_CAPTURE_REQUEST, &req) {
            log::warn!("emit_to {label} draw capture request failed: {e}");
            return false;
        }
        let app = self.app.clone();
        let seq = req.seq;
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(1500)).await;
            let h = app.clone();
            let _ = app.run_on_main_thread(move || {
                if let Some(ink) = h.try_state::<Ink>() {
                    ink.lock().timeout_draw_capture(seq);
                }
            });
        });
        true
    }
}

/// `TauriNotifier`를 앱 상태와 서비스 포트가 함께 공유해 잠금 밖 알림 발행에 쓴다.
pub(crate) struct SharedNotifier<R: Runtime>(pub std::sync::Arc<TauriNotifier<R>>);

impl<R: Runtime> Notifier for SharedNotifier<R> {
    fn state(&self, state: &InkState) {
        self.0.state(state);
    }
    fn island(&self, event: &IslandEvent) {
        self.0.island(event);
    }
    fn capture(&self, view: &ink_app::CaptureView) {
        self.0.capture(view);
    }
    fn capture_gesture(&self, monitor_id: Option<u32>, gesture: &ink_app::state::CaptureGestureContext) {
        self.0.capture_gesture(monitor_id, gesture);
    }
    fn capture_command(&self, session: u64, monitor_id: u32, command: &str) {
        self.0.capture_command(session, monitor_id, command);
    }
    fn draw(&self, session: &ink_app::DrawSession) {
        self.0.draw(session);
    }
    fn draw_command(&self, session: u64, command: &str) {
        self.0.draw_command(session, command);
    }
    fn zoom(&self, state: Option<&ink_app::LiveZoomState>) {
        self.0.zoom(state);
    }
    fn record_frame(&self, rect: Option<ink_domain::geometry::PhysRect>) {
        self.0.record_frame(rect);
    }
    fn capture_toast(&self, event: Option<&ink_app::CaptureToastEvent>) {
        self.0.capture_toast(event);
    }
    fn play_shutter_sound(&self) {
        self.0.play_shutter_sound();
    }
    fn spawn_rect_render(
        &self,
        job: ink_app::capture::RectRenderJob,
    ) -> Result<(), ink_app::capture::RectRenderJob> {
        self.0.spawn_rect_render(job)
    }
    fn spawn_image_save(&self, ticket: ink_app::ImageSaveTicket) -> bool {
        self.0.spawn_image_save(ticket)
    }
    fn request_save_as(&self, req: ink_app::capture::SaveAsRequest) -> Result<(), Box<ink_app::capture::SaveAsRequest>> {
        self.0.request_save_as(req)
    }
    fn request_draw_capture(&self, req: ink_app::DrawCaptureRequest) -> bool {
        self.0.request_draw_capture(req)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 토스트를_닫으면_닫기_이벤트로_빈_카드를_전송한다() {
        use tauri::Listener;

        let app = tauri::test::mock_app();
        let notifier = TauriNotifier {
            app: app.handle().clone(),
            tray_mode: Default::default(),
            tray_tooltip: Default::default(),
            last_lang: Default::default(),
            capture_island_rect: Default::default(),
            last_island_state: Default::default(),
            last_dark: Default::default(),
            mode_island_active: Default::default(),
            last_mode_variant: Default::default(),
            taskbar_light_cache: Default::default(),
            last_state_meta: Default::default(),
        };
        let toast_win =
            tauri::WebviewWindowBuilder::new(&app, CAPTURE_TOAST, tauri::WebviewUrl::default())
                .build()
                .expect("capture toast test window");
        let other_win =
            tauri::WebviewWindowBuilder::new(&app, crate::POPOVER, tauri::WebviewUrl::default())
                .build()
                .expect("popover test window");
        let (tx, rx) = std::sync::mpsc::channel();
        toast_win.listen(EVT_CAPTURE_TOAST, move |event| {
            tx.send(event.payload().to_owned()).unwrap();
        });
        let (other_tx, other_rx) = std::sync::mpsc::channel();
        other_win.listen(EVT_CAPTURE_TOAST, move |event| {
            other_tx.send(event.payload().to_owned()).unwrap();
        });
        adapters::commit_capture(|| {
            notifier.capture_toast(None);
            assert!(rx.try_recv().is_err());
        });
        assert_eq!(rx.try_recv().expect("닫기 이벤트"), "null");
        assert!(other_rx.try_recv().is_err(), "비대상 창에는 토스트 이벤트가 전달되지 않아야 한다");
    }

    #[test]
    fn taskbar_light_ttl_cache() {
        use std::sync::atomic::AtomicUsize;

        let cache = Mutex::new(None);
        let calls = AtomicUsize::new(0);
        let t0 = Instant::now();

        assert!(resolve_taskbar_light(&cache, t0, || {
            calls.fetch_add(1, Ordering::SeqCst);
            true
        }));
        assert!(resolve_taskbar_light(&cache, t0 + Duration::from_millis(500), || {
            calls.fetch_add(1, Ordering::SeqCst);
            false
        }));
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        // 2초 TTL 경과 후 재조회
        assert!(!resolve_taskbar_light(&cache, t0 + Duration::from_millis(2100), || {
            calls.fetch_add(1, Ordering::SeqCst);
            false
        }));
        assert_eq!(calls.load(Ordering::SeqCst), 2);

        // OS 테마 이벤트 무효화 시 즉시 재조회
        invalidate_taskbar_light_cache();
        assert!(resolve_taskbar_light(&cache, t0 + Duration::from_millis(2200), || {
            calls.fetch_add(1, Ordering::SeqCst);
            true
        }));
        assert_eq!(calls.load(Ordering::SeqCst), 3);
    }
}
