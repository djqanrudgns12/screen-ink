use crate::{
    app_window, chrome, surfaces, tr, update, Ink, EVT_SETTINGS_TAB, EVT_WIZARD_REPLAY, SETTINGS,
    WIZARD,
};
use ink_app::{service::WizardOpenRequest, WindowLayoutSave};
#[cfg(windows)]
use ink_app::{IslandEvent, IslandKind};
use ink_domain::geometry::{MonitorLayout, PhysPoint, PhysRect};
use ink_domain::window_layout::{self, SettingsWindowLayout};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, Runtime, WebviewUrl, WindowEvent};

#[derive(Default)]
pub(crate) struct DebounceState {
    deadline: Option<Instant>,
    gen: u64,
    seq: u64,
}

#[derive(Default)]
struct WizardRuntimeInner {
    building: bool,
    pending_open: Option<(u8, bool)>,
    session_gen: u64,
    opened_at: Option<Instant>,
    replay: bool,
    #[cfg(any(windows, test))]
    topmost_ticket: u64,
    #[cfg(any(windows, test))]
    topmost_active: bool,
    rendered_received: bool,
    seen_committed: bool,
    ended: bool,
    replay_nonce: u64,
    requested_step: u8,
}

fn try_claim_wizard_build(st: &mut WizardRuntimeInner, step: u8, replay: bool) -> bool {
    if st.building {
        let merged_replay = st.pending_open.map_or(replay, |(_, prev_replay)| prev_replay && replay);
        st.pending_open = Some((step, merged_replay));
        return false;
    }
    st.building = true;
    st.pending_open = None;
    true
}

fn finish_claim_wizard_build(st: &mut WizardRuntimeInner) -> Option<(u8, bool)> {
    st.building = false;
    st.pending_open.take()
}

/// 시작 마법사(`ink-wizard`)의 visual ACK·재실행 nonce·Windows TOPMOST 폴백 수명 상태.
#[derive(Default)]
pub(crate) struct WizardRuntimeState(Mutex<WizardRuntimeInner>);

#[derive(Clone, serde::Serialize)]
struct WizardView {
    step: u8,
    replay: bool,
    generation: u64,
    nonce: u64,
}

impl WizardRuntimeState {
    fn snapshot(&self) -> WizardView {
        let st = self.0.lock().unwrap_or_else(|e| e.into_inner());
        WizardView { step: st.requested_step, replay: st.replay, generation: st.session_gen, nonce: st.replay_nonce }
    }

    pub(crate) fn is_replay(&self) -> bool {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).replay
    }

    fn reopen(&self, step: u8, requested_replay: bool, begin_official: impl FnOnce() -> bool) {
        // 열기 요청은 메인 스레드에서 직렬 처리한다. 서비스 호출 동안 창 상태 잠금을 풀어 둔다.
        let promote = !requested_replay && self.is_replay() && begin_official();
        let mut guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        guard.requested_step = step;
        guard.replay_nonce = guard.replay_nonce.wrapping_add(1).max(1);
        if promote {
            guard.replay = false;
            guard.session_gen = guard.session_gen.wrapping_add(1).max(1);
            guard.opened_at = Some(Instant::now());
            guard.rendered_received = false;
            guard.seen_committed = false;
            guard.ended = false;
        }
    }

    pub(crate) fn start_session(&self, step: u8, replay: bool) -> u64 {
        let mut guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        guard.session_gen = guard.session_gen.wrapping_add(1).max(1);
        guard.opened_at = Some(Instant::now());
        guard.requested_step = step;
        guard.replay_nonce = 0;
        guard.replay = replay;
        #[cfg(any(windows, test))]
        {
            guard.topmost_active = false;
        }
        guard.rendered_received = false;
        guard.seen_committed = false;
        guard.ended = false;
        guard.session_gen
    }

    /// `wizard.rendered` 최초 1회 수신을 기록하고 `(session_gen, elapsed_ms)`를 돌려준다(`replay == true`면 `None`).
    pub(crate) fn mark_rendered(&self) -> Option<(u64, u64)> {
        let mut guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if guard.replay || guard.rendered_received || guard.ended {
            return None;
        }
        guard.rendered_received = true;
        let elapsed = guard
            .opened_at
            .map_or(0, |t| t.elapsed().as_millis().min(u128::from(u64::MAX)) as u64);
        Some((guard.session_gen, elapsed))
    }

    /// 3초 visual ACK 타이머가 만료했을 때 같은 세션이고 아직 미확정이면 확정 처리하고 `elapsed_ms`를 돌려준다.
    pub(crate) fn mark_seen_if_gen(&self, expected_gen: u64) -> Option<u64> {
        let mut guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if guard.session_gen != expected_gen || guard.replay || guard.seen_committed || guard.ended {
            return None;
        }
        guard.seen_committed = true;
        let elapsed = guard
            .opened_at
            .map_or(0, |t| t.elapsed().as_millis().min(u128::from(u64::MAX)) as u64);
        Some(elapsed)
    }

    /// 사용자 상호작용(`wizard.step`/`complete`/`close` 등) 시점에 현재 세션을 `seen`으로 표시하고 `(should_log_seen, elapsed_ms)`를 반환한다.
    pub(crate) fn mark_interacted(&self) -> (bool, u64) {
        let mut guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let elapsed = guard
            .opened_at
            .map_or(0, |t| t.elapsed().as_millis().min(u128::from(u64::MAX)) as u64);
        if guard.replay {
            return (false, elapsed);
        }
        let first_seen = !guard.seen_committed;
        guard.seen_committed = true;
        (first_seen, elapsed)
    }

    pub(crate) fn mark_ended(&self) -> (bool, u64) {
        let mut guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let elapsed = guard
            .opened_at
            .map_or(0, |t| t.elapsed().as_millis().min(u128::from(u64::MAX)) as u64);
        if guard.replay || guard.ended {
            return (false, elapsed);
        }
        guard.ended = true;
        guard.seen_committed = true;
        (true, elapsed)
    }

    pub(crate) fn consume_dismiss_on_close(&self) -> Option<u64> {
        let mut guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if guard.replay || !guard.rendered_received || guard.seen_committed || guard.ended {
            guard.ended = true;
            return None;
        }
        guard.ended = true;
        guard.seen_committed = true;
        let elapsed = guard
            .opened_at
            .map_or(0, |t| t.elapsed().as_millis().min(u128::from(u64::MAX)) as u64);
        Some(elapsed)
    }

    #[cfg(any(windows, test))]
    fn mark_topmost(&self) -> u64 {
        let mut guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        guard.topmost_ticket = guard.topmost_ticket.wrapping_add(1);
        guard.topmost_active = true;
        guard.topmost_ticket
    }

    #[cfg(windows)]
    pub(crate) fn clear_topmost_if_active(&self) -> bool {
        let mut guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if guard.topmost_active {
            guard.topmost_active = false;
            true
        } else {
            false
        }
    }

    #[cfg(any(windows, test))]
    fn take_topmost_if_gen(&self, ticket: u64) -> bool {
        let mut guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if guard.topmost_ticket == ticket && guard.topmost_active {
            guard.topmost_active = false;
            true
        } else {
            false
        }
    }
}

pub(crate) fn is_wizard_visually_present<R: Runtime>(app: &AppHandle<R>) -> bool {
    let Some(w) = app.get_webview_window(WIZARD) else {
        return false;
    };
    let visible = !w.is_minimized().unwrap_or(false) && w.is_visible().unwrap_or(false);
    #[cfg(windows)]
    {
        visible && !w.hwnd().is_ok_and(|h| ink_platform_windows::wizard::is_window_cloaked(h.0 as isize))
    }
    #[cfg(not(windows))]
    {
        visible
    }
}

pub(crate) fn record_onboarding_stage<R: Runtime>(app: &AppHandle<R>, stage: &'static str) {
    if let Some(tel) = app.try_state::<Arc<crate::telemetry::NativeTelemetry>>() {
        ink_app::TelemetrySink::record(
            &**tel,
            ink_app::TelemetryEvent::passive("onboarding_state", Some("system_ui")).prop("stage", stage),
        );
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn restore_macos_accessory_policy<R: Runtime>(app: &AppHandle<R>) {
    if app.get_webview_window(WIZARD).is_none() {
        let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);
    }
    crate::surfaces::sync_macos_app_surfaces(app);
}

#[derive(Default)]
pub(crate) struct SettingsTrackerState {
    pub(crate) generation: u64,
    pub(crate) onboarding_gen: Option<u64>,
    pub(crate) debounce_seq: u64,
    pub(crate) restoring: bool,
    pub(crate) closing: bool,
    pub(crate) building: bool,
    pub(crate) pending_open_first_run: Option<bool>,
    pub(crate) pending_open_tab: Option<String>,
    pub(crate) ui_ready: bool,
    pub(crate) deferred_tab: Option<String>,
    pub(crate) reopen_on_destroy: Option<bool>,
    pub(crate) reopen_tab: Option<String>,
    pub(crate) pending_display_reconcile: bool,
    pub(crate) last_normal: Option<SettingsWindowLayout>,
    pub(crate) pending: Option<SettingsWindowLayout>,
    pub(crate) last_persisted: Option<SettingsWindowLayout>,
    pub(crate) last_min_size: Option<(f64, f64)>,
    pub(crate) frame_insets_phys: (i32, i32),
    pub(crate) cached_monitors: Option<MonitorLayout>,
    pub(crate) worker_started: bool,
}

/// 설정 창(`ink-settings`)의 리사이즈·이동 단일 디바운스 워커, 세대 토큰, 정상 프레임 기억.
#[derive(Default)]
pub(crate) struct SettingsTracker {
    pub(crate) inner: Mutex<SettingsTrackerState>,
    pub(crate) debounce: Arc<(Mutex<DebounceState>, Condvar)>,
}

pub(crate) fn current_monitors() -> MonitorLayout {
    #[cfg(windows)]
    {
        ink_platform_windows::screen::monitor_layout()
    }
    #[cfg(target_os = "macos")]
    {
        ink_platform_macos::space().layout()
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        MonitorLayout::default()
    }
}

fn monitors_for_settings<R: Runtime>(app: &AppHandle<R>, refresh: bool) -> MonitorLayout {
    if !refresh {
        if let Some(tracker) = app.try_state::<SettingsTracker>() {
            let st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(ref cached) = st.cached_monitors {
                return cached.clone();
            }
        }
    }
    let fresh = current_monitors();
    if let Some(tracker) = app.try_state::<SettingsTracker>() {
        let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
        st.cached_monitors = Some(fresh.clone());
    }
    fresh
}

fn schedule_settings_debounce<R: Runtime>(app: &AppHandle<R>, gen: u64, seq: u64) {
    let Some(tracker) = app.try_state::<SettingsTracker>() else { return };
    {
        let (lock, cvar) = &*tracker.debounce;
        let mut slot = lock.lock().unwrap_or_else(|e| e.into_inner());
        slot.deadline = Some(Instant::now() + Duration::from_millis(300));
        slot.gen = gen;
        slot.seq = seq;
        cvar.notify_one();
    }
    let need_spawn = {
        let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
        if st.worker_started {
            false
        } else {
            st.worker_started = true;
            true
        }
    };
    if need_spawn {
        let deb = Arc::clone(&tracker.debounce);
        let h = app.clone();
        std::thread::spawn(move || {
            let (lock, cvar) = &*deb;
            loop {
                let (gen, seq) = {
                    let mut slot = lock.lock().unwrap_or_else(|e| e.into_inner());
                    loop {
                        match slot.deadline {
                            None => slot = cvar.wait(slot).unwrap_or_else(|e| e.into_inner()),
                            Some(dl) => {
                                let now = Instant::now();
                                if now >= dl {
                                    slot.deadline = None;
                                    break (slot.gen, slot.seq);
                                }
                                let (next, _) = cvar.wait_timeout(slot, dl - now).unwrap_or_else(|e| e.into_inner());
                                slot = next;
                            }
                        }
                    }
                };
                let h_flush = h.clone();
                if h.run_on_main_thread(move || flush_settings_layout(&h_flush, Some(gen), Some(seq))).is_err() {
                    break;
                }
            }
        });
    }
}

fn read_settings_outer<R: Runtime>(w: &tauri::WebviewWindow<R>) -> Option<(PhysPoint, (u32, u32))> {
    #[cfg(target_os = "macos")]
    if let Ok(ns) = w.ns_window() {
        let space = ink_platform_macos::space();
        if let Some(r) = ink_platform_macos::window::frame_phys(ns, &space) {
            if r.w > 0 && r.h > 0 {
                return Some((PhysPoint { x: r.x, y: r.y }, (r.w as u32, r.h as u32)));
            }
        }
    }
    let pos = w.outer_position().ok()?;
    let size = w.outer_size().ok()?;
    Some((PhysPoint { x: pos.x, y: pos.y }, (size.width, size.height)))
}

fn position_settings_window<R: Runtime>(w: &tauri::WebviewWindow<R>, rect: PhysRect) {
    #[cfg(target_os = "macos")]
    if let Ok(ns) = w.ns_window() {
        let space = ink_platform_macos::space();
        if ink_platform_macos::window::place_rect(ns, &space, rect) {
            return;
        }
    }
    let _ = w.set_position(PhysicalPosition::new(rect.x, rect.y));
}

#[cfg(windows)]
fn windows_placement_flags<R: Runtime>(w: &tauri::WebviewWindow<R>) -> Option<(bool, bool)> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowPlacement, WINDOWPLACEMENT, SW_SHOWMAXIMIZED, SW_SHOWMINIMIZED};
    let raw = w.hwnd().ok()?;
    let mut wp = WINDOWPLACEMENT {
        length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    unsafe { GetWindowPlacement(HWND(raw.0), &mut wp) }.ok()?;
    let is_min = wp.showCmd == SW_SHOWMINIMIZED.0 as u32;
    let is_max = wp.showCmd == SW_SHOWMAXIMIZED.0 as u32;
    Some((is_min, is_max))
}

fn sync_settings_min_size<R: Runtime>(app: &AppHandle<R>, w: &tauri::WebviewWindow<R>) {
    let monitors = monitors_for_settings(app, false);
    let target = read_settings_outer(w)
        .and_then(|(pos, size)| {
            let center = PhysPoint {
                x: pos.x.saturating_add((size.0 / 2) as i32),
                y: pos.y.saturating_add((size.1 / 2) as i32),
            };
            monitors.nearest(center)
        })
        .or_else(|| monitors.primary());
    let Some(mon) = target else { return };
    let next_min = window_layout::effective_min_size(mon.work, mon.scale);
    if let Some(tracker) = app.try_state::<SettingsTracker>() {
        let st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
        if st.last_min_size == Some(next_min) {
            return;
        }
    }
    if w.set_min_size(Some(tauri::LogicalSize::new(next_min.0, next_min.1))).is_ok() {
        if let Some(tracker) = app.try_state::<SettingsTracker>() {
            let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
            st.last_min_size = Some(next_min);
        }
    }
}

fn capture_settings_snapshot<R: Runtime>(
    w: &tauri::WebviewWindow<R>,
    monitors: &MonitorLayout,
    prev_normal: Option<&SettingsWindowLayout>,
) -> Option<(SettingsWindowLayout, Option<(i32, i32)>)> {
    if w.is_minimized().ok()? {
        return None;
    }
    let base_max = w.is_maximized().ok()?;
    #[cfg(windows)]
    let maximized = if let Some((wp_min, wp_max)) = windows_placement_flags(w) {
        if wp_min {
            return None;
        }
        base_max || wp_max
    } else {
        base_max
    };
    #[cfg(not(windows))]
    let maximized = base_max;
    let (outer_pos, outer_size) = read_settings_outer(w)?;
    let inner = w.inner_size().ok()?;
    let window_scale = w.scale_factor().ok()?;
    let insets = if !maximized {
        Some((
            outer_size.0.saturating_sub(inner.width) as i32,
            outer_size.1.saturating_sub(inner.height) as i32,
        ))
    } else {
        None
    };
    let layout = window_layout::capture_layout(
        outer_pos,
        (inner.width, inner.height),
        outer_size,
        window_scale,
        maximized,
        monitors,
        prev_normal,
    )?;
    Some((layout, insets))
}

fn record_settings_snapshot<R: Runtime>(app: &AppHandle<R>, w: &tauri::WebviewWindow<R>, expected_gen: u64, debounce: bool) -> bool {
    let Some(tracker) = app.try_state::<SettingsTracker>() else { return false };
    let prev_normal = {
        let st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
        if st.generation != expected_gen {
            return false;
        }
        st.last_normal.clone()
    };
    let monitors = monitors_for_settings(app, false);
    let Some((snap, insets)) = capture_settings_snapshot(w, &monitors, prev_normal.as_ref()) else {
        return false;
    };
    let seq_to_schedule = {
        let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
        if st.generation != expected_gen {
            return false;
        }
        if let Some(ins) = insets {
            st.frame_insets_phys = ins;
        }
        if !snap.maximized {
            st.last_normal = Some(snap.clone());
        }
        if st.pending.as_ref() == Some(&snap) || (st.pending.is_none() && st.last_persisted.as_ref() == Some(&snap)) {
            return false;
        }
        st.pending = Some(snap);
        st.debounce_seq = st.debounce_seq.wrapping_add(1);
        st.debounce_seq
    };
    if debounce {
        schedule_settings_debounce(app, expected_gen, seq_to_schedule);
    }
    true
}

fn flush_settings_layout<R: Runtime>(app: &AppHandle<R>, expected_gen: Option<u64>, expected_seq: Option<u64>) {
    let Some(tracker) = app.try_state::<SettingsTracker>() else { return };
    let candidate = {
        let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
        if expected_gen.is_some_and(|g| st.generation != g) {
            return;
        }
        if expected_seq.is_some_and(|s| st.debounce_seq != s) {
            return;
        }
        let Some(layout) = st.pending.take() else { return };
        if st.last_persisted.as_ref() == Some(&layout) {
            return;
        }
        layout
    };
    let outcome = if let Some(ink) = app.try_state::<Ink>() {
        ink.lock().save_settings_window_layout(candidate.clone())
    } else {
        return;
    };
    let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
    if expected_gen.map_or(true, |g| st.generation == g) {
        match outcome {
            WindowLayoutSave::Saved | WindowLayoutSave::Unchanged => {
                st.last_persisted = Some(candidate);
            }
            WindowLayoutSave::Readonly => {
                st.last_persisted = Some(candidate);
            }
            WindowLayoutSave::Failed => {
                if st.pending.is_none() {
                    st.pending = Some(candidate);
                }
            }
        }
    }
}

pub(crate) fn capture_and_flush_settings<R: Runtime>(app: &AppHandle<R>) {
    let Some(w) = app.get_webview_window(SETTINGS) else { return };
    let Some(tracker) = app.try_state::<SettingsTracker>() else { return };
    let gen = {
        let st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
        st.generation
    };
    if w.is_visible().unwrap_or(false) {
        let _ = record_settings_snapshot(app, &w, gen, false);
    }
    flush_settings_layout(app, Some(gen), None);
}

pub(crate) fn reconcile_settings_window_on_display_change<R: Runtime>(app: &AppHandle<R>) {
    let monitors = monitors_for_settings(app, true);
    let Some(w) = app.get_webview_window(SETTINGS) else { return };
    if w.is_minimized().unwrap_or(false) || !w.is_visible().unwrap_or(false) {
        if let Some(tracker) = app.try_state::<SettingsTracker>() {
            let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
            st.pending_display_reconcile = true;
        }
        return;
    }
    let insets = if let Some(tracker) = app.try_state::<SettingsTracker>() {
        let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
        st.pending_display_reconcile = false;
        st.frame_insets_phys
    } else {
        (0, 0)
    };
    sync_settings_min_size(app, &w);
    let Some((pos, size)) = read_settings_outer(&w) else { return };
    let current_outer = PhysRect::new(pos.x, pos.y, size.0 as i32, size.1 as i32);
    if let Some(next_rect) = window_layout::ensure_visible_on_display_change(current_outer, &monitors, insets) {
        if w.is_maximized().unwrap_or(false) {
            let _ = w.unmaximize();
        }
        position_settings_window(&w, next_rect);
        if next_rect.w != current_outer.w || next_rect.h != current_outer.h {
            let inner_w = (next_rect.w - insets.0.max(0)).max(1) as u32;
            let inner_h = (next_rect.h - insets.1.max(0)).max(1) as u32;
            let _ = w.set_size(tauri::PhysicalSize::new(inner_w, inner_h));
        }
    }
}

/// 설정 창(S02~S05). 이미 있으면 앞으로(05 §11-1 단일 창).
pub fn open_settings<R: Runtime>(app: &AppHandle<R>) {
    open_settings_with(app, false);
}

/// 설정 창을 열고 지정한 탭으로 전환한다(이미 열려 있으면 앞으로 가져온 뒤 탭 전환 이벤트를 보낸다).
pub fn open_settings_tab<R: Runtime>(app: &AppHandle<R>, tab: &str) {
    let clean: String = tab
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    if clean.is_empty() {
        open_settings(app);
        return;
    }
    let app_main = app.clone();
    if let Err(e) = app.run_on_main_thread(move || open_settings_on_main_with(&app_main, false, Some(&clean))) {
        log::error!("settings window main-thread dispatch failed: {e}");
    }
}

/// 단일 인스턴스 중복 실행 콜백: 실행 중인 채널(Store vs 일반)과 다른 채널이 켜지려 하면 공존 안내 후 설정 창을 연다.
pub fn handle_second_instance<R: Runtime>(app: &AppHandle<R>, argv: &[String]) {
    #[cfg(windows)]
    {
        let second_is_store = argv
            .first()
            .is_some_and(|p| p.to_ascii_lowercase().contains("\\windowsapps\\"));
        let current_is_store = app.state::<Ink>().lock().install_channel().is_packaged();
        if !argv.is_empty() && second_is_store != current_is_store {
            let msg = tr(app, "update.coexistenceNotice");
            let h = app.clone();
            let _ = app.run_on_main_thread(move || {
                h.state::<Ink>().lock().island(IslandEvent::new(IslandKind::Info, msg));
            });
        }
    }
    #[cfg(not(windows))]
    let _ = argv;
    let h = app.clone();
    if app
        .run_on_main_thread(move || {
            let wizard_step = h.state::<Ink>().lock().should_route_second_instance_to_wizard();
            if let Some(step) = wizard_step {
                open_wizard_on_main(&h, step, WizardOrigin::User);
            } else if let Some(w) = h.get_webview_window(WIZARD) {
                bring_wizard_front(&h, &w, chrome::is_dark_for_app(&h));
            } else {
                open_settings_on_main(&h, false);
            }
        })
        .is_err()
    {
        open_settings(app);
    }
}

pub(crate) fn compute_wizard_window_size(work: PhysRect, scale: f64) -> (f64, f64, f64, f64) {
    let s = if scale.is_finite() && scale > 0.25 && scale <= 8.0 { scale } else { 1.0 };
    let avail_w = (f64::from(work.w.max(0)) / s).floor().max(1.0);
    let avail_h = (f64::from(work.h.max(0)) / s).floor().max(1.0);
    let fit_dim = |ideal: f64, std_min: f64, avail: f64| -> f64 {
        if avail >= std_min {
            ideal.min((avail * 0.92).round().max(std_min)).min(avail)
        } else {
            (avail * 0.96).floor().max(1.0).min(avail)
        }
    };
    let w = fit_dim(1000.0, 820.0, avail_w);
    let h = fit_dim(640.0, 560.0, avail_h);
    let min_w = 820.0_f64.min(w).max(1.0);
    let min_h = 560.0_f64.min(h).max(1.0);
    (w, h, min_w, min_h)
}

pub(crate) fn centered_work_rect_phys(work: PhysRect, w_logical: f64, h_logical: f64, scale: f64) -> PhysRect {
    let s = if scale.is_finite() && scale > 0.25 && scale <= 8.0 { scale } else { 1.0 };
    let pw = ((w_logical * s).round() as i32).clamp(1, work.w.max(1));
    let ph = ((h_logical * s).round() as i32).clamp(1, work.h.max(1));
    let px = work.x + (work.w - pw).max(0) / 2;
    let py = work.y + (work.h - ph).max(0) / 2;
    PhysRect::new(px, py, pw, ph)
}

fn wizard_window_size<R: Runtime>(app: &AppHandle<R>) -> ((f64, f64, f64, f64), Option<PhysRect>) {
    let layout = monitors_for_settings(app, true);
    if let Some(m) = layout.primary() {
        let size = compute_wizard_window_size(m.work, m.scale);
        let rect = centered_work_rect_phys(m.work, size.0, size.1, m.scale);
        (size, Some(rect))
    } else {
        ((1000.0, 640.0, 820.0, 560.0), None)
    }
}

#[cfg(any(windows, target_os = "macos", test))]
pub(crate) fn window_fits_in_work_area(
    pos_x: i32,
    pos_y: i32,
    w: i32,
    h: i32,
    work: PhysRect,
) -> bool {
    pos_x >= work.x
        && pos_y >= work.y
        && pos_x.saturating_add(w) <= work.right()
        && pos_y.saturating_add(h) <= work.bottom()
}

#[cfg(any(windows, target_os = "macos"))]
pub(crate) fn reconcile_wizard_window_on_display_change<R: Runtime>(app: &AppHandle<R>) {
    let Some(w) = app.get_webview_window(WIZARD) else { return };
    if w.is_minimized().unwrap_or(false) || !w.is_visible().unwrap_or(false) {
        return;
    }
    let monitors = monitors_for_settings(app, true);
    let target = read_settings_outer(&w)
        .and_then(|(pos, size)| {
            let center = PhysPoint {
                x: pos.x.saturating_add((size.0 / 2) as i32),
                y: pos.y.saturating_add((size.1 / 2) as i32),
            };
            monitors.nearest(center)
        })
        .or_else(|| monitors.primary());
    let Some(mon) = target else { return };
    let (want_w, want_h, min_w, min_h) = compute_wizard_window_size(mon.work, mon.scale);
    let _ = w.set_min_size(Some(tauri::LogicalSize::new(min_w, min_h)));
    let need_reposition = read_settings_outer(&w).map_or(true, |(pos, size)| {
        !window_fits_in_work_area(pos.x, pos.y, size.0 as i32, size.1 as i32, mon.work)
    });
    if need_reposition {
        let rect = centered_work_rect_phys(mon.work, want_w, want_h, mon.scale);
        let _ = w.set_size(tauri::LogicalSize::new(want_w, want_h));
        position_settings_window(&w, rect);
    }
}

fn bring_wizard_front<R: Runtime>(app: &AppHandle<R>, w: &tauri::WebviewWindow<R>, dark: bool) {
    #[cfg(target_os = "macos")]
    {
        let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
        chrome::apply_wizard_chrome(w, dark);
        let _ = w.unminimize();
        let _ = w.show();
        if let Ok(ns) = w.ns_window() {
            ink_platform_macos::window::activate_and_order_front(ns);
        }
        let _ = w.set_focus();
        crate::surfaces::sync_macos_app_surfaces(app);
    }
    #[cfg(windows)]
    {
        chrome::apply_wizard_chrome(w, dark);
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        if let Ok(hwnd) = w.hwnd() {
            if !ink_platform_windows::wizard::promote_wizard_foreground(hwnd.0 as isize) {
                let ticket = app.state::<WizardRuntimeState>().mark_topmost();
                let h = app.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(Duration::from_secs(5)).await;
                    let main = h.clone();
                    let _ = h.run_on_main_thread(move || {
                        if main.state::<WizardRuntimeState>().take_topmost_if_gen(ticket) {
                            if let Some(hwnd) = main.get_webview_window(WIZARD).and_then(|w| w.hwnd().ok()) {
                                ink_platform_windows::wizard::demote_wizard_topmost(hwnd.0 as isize);
                            }
                        }
                    });
                });
            }
        }
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = app;
        chrome::apply_wizard_chrome(w, dark);
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

fn build_wizard_webview<R: Runtime>(
    app: &AppHandle<R>,
    title: &str,
    size: (f64, f64, f64, f64),
    center_fallback: bool,
    step: u8,
    replay: bool,
    dark: bool,
) -> tauri::Result<tauri::WebviewWindow<R>> {
    let (w_logical, h_logical, min_w, min_h) = size;
    let url = format!("index.html?view=wizard&step={step}&replay={}", if replay { 1 } else { 0 });
    let mut builder = app_window(app, WIZARD, WebviewUrl::App(url.into()))
        .title(title)
        .inner_size(w_logical, h_logical)
        .min_inner_size(min_w, min_h)
        .resizable(true)
        .minimizable(true)
        .maximizable(false)
        .decorations(false)
        .shadow(true)
        .visible(false);
    if center_fallback {
        builder = builder.center();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = dark;
        builder = builder.transparent(true);
    }
    #[cfg(windows)]
    {
        builder = builder
            .transparent(false)
            .background_color(chrome::wizard_bg(dark));
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = dark;
        builder = builder.transparent(false);
    }
    builder.build()
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum WizardOrigin {
    Startup,
    User,
    Deferred,
}

pub(crate) fn open_wizard_window<R: Runtime>(app: &AppHandle<R>, step: u8, origin: WizardOrigin) {
    let h = app.clone();
    if let Err(e) = app.run_on_main_thread(move || open_wizard_on_main(&h, step, origin)) {
        log::error!("wizard window main-thread dispatch failed: {e}");
    }
}

struct WizardBuildSpec {
    step: u8,
    dark: bool,
    size: (f64, f64, f64, f64),
    work_rect: Option<PhysRect>,
    title: String,
}

fn notify_wizard_open<R: Runtime>(app: &AppHandle<R>, step: u8, requested_replay: bool) {
    let rt = app.state::<WizardRuntimeState>();
    rt.reopen(step, requested_replay, || {
        let attempt = app.state::<Ink>().lock().record_wizard_attempt();
        matches!(attempt, ink_app::WizardAttemptResult::Proceed(_))
    });
    send_wizard_view(app);
}

pub(crate) fn send_wizard_view<R: Runtime>(app: &AppHandle<R>) {
    let view = app.state::<WizardRuntimeState>().snapshot();
    if let Err(e) = app.emit_to(WIZARD, EVT_WIZARD_REPLAY, view) {
        log::warn!("wizard view sync failed: {e}");
    }
}

fn prepare_wizard_build_on_main<R: Runtime>(
    app: &AppHandle<R>,
    step: u8,
    replay: bool,
) -> Option<WizardBuildSpec> {
    crate::windows::hide_popover(app);
    let rt = app.state::<WizardRuntimeState>();
    {
        let mut guard = rt.0.lock().unwrap_or_else(|e| e.into_inner());
        if !try_claim_wizard_build(&mut guard, step, replay) {
            return None;
        }
    }
    let dark = chrome::is_dark_for_app(app);
    if let Some(w) = app.get_webview_window(WIZARD) {
        finish_claim_wizard_build(&mut rt.0.lock().unwrap_or_else(|e| e.into_inner()));
        update::set_onboarding_open(app, true);
        notify_wizard_open(app, step, replay);
        bring_wizard_front(app, &w, dark);
        return None;
    }

    if !replay {
        let attempt = app.state::<Ink>().lock().record_wizard_attempt();
        if matches!(attempt, ink_app::WizardAttemptResult::Exhausted) {
            if let Some(rt) = app.try_state::<WizardRuntimeState>() {
                let mut guard = rt.0.lock().unwrap_or_else(|e| e.into_inner());
                let _ = finish_claim_wizard_build(&mut guard);
            }
            log::info!("wizard_ack stage=exhausted elapsed_ms=0");
            record_onboarding_stage(app, "exhausted");
            update::set_onboarding_open(app, false);
            if let Some(gate) = app.try_state::<crate::overlay::OverlayPrewarmGate>() {
                gate.release(app);
            }
            app.state::<Ink>().lock().emit_startup_onboarding_nudge(false);
            return None;
        }
    }

    // WebView가 빌드 종료 콜백보다 먼저 IPC를 보내도 렌더링 확인을 잃지 않는다.
    rt.start_session(step, replay);
    update::set_onboarding_open(app, true);
    let (size, work_rect) = wizard_window_size(app);
    let title = tr(app, "plugin.window.wizard");
    Some(WizardBuildSpec { step, dark, size, work_rect, title })
}

fn open_wizard_on_main<R: Runtime>(app: &AppHandle<R>, requested_step: u8, origin: WizardOrigin) {
    let request = app.state::<Ink>().lock().wizard_open_request(requested_step);
    let (step, replay) = match request {
        WizardOpenRequest::Official(step) => (step, false),
        WizardOpenRequest::Replay(step) if origin == WizardOrigin::User => (step, true),
        WizardOpenRequest::Replay(_) => return,
    };
    let Some(spec) = prepare_wizard_build_on_main(app, step, replay) else { return };
    if origin == WizardOrigin::Startup {
        // 첫 시도는 보조 창보다 먼저 동기 생성한다. 재시도는 같은 시작 시도로 계산한다.
        let built = build_wizard_webview(app, &spec.title, spec.size, spec.work_rect.is_none(), step, replay, spec.dark);
        match built {
            Ok(win) => finish_wizard_build_on_main(app, Ok(win), spec.work_rect, replay, spec.dark, origin),
            Err(e) => {
                log::warn!("retrying wizard window after 300 ms: {e}");
                let h = app.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(300)).await;
                    let main = h.clone();
                    if let Err(e) = h.run_on_main_thread(move || dispatch_wizard_build(&main, spec, replay, origin)) {
                        abandon_wizard_build(&h);
                        log::error!("wizard retry dispatch failed: {e}");
                    }
                });
            }
        }
    } else {
        dispatch_wizard_build(app, spec, replay, origin);
    }
}

fn abandon_wizard_build<R: Runtime>(app: &AppHandle<R>) {
    let rt = app.state::<WizardRuntimeState>();
    finish_claim_wizard_build(&mut rt.0.lock().unwrap_or_else(|e| e.into_inner()));
    rt.mark_ended();
    app.state::<Ink>().lock().end_wizard_session();
    update::set_onboarding_open(app, false);
    if let Some(gate) = app.try_state::<crate::overlay::OverlayPrewarmGate>() {
        gate.release(app);
    }
}

fn dispatch_wizard_build<R: Runtime>(app: &AppHandle<R>, spec: WizardBuildSpec, replay: bool, origin: WizardOrigin) {
    let WizardBuildSpec { step, dark, size, work_rect, title } = spec;
    let app_mac = app.clone();
    let app_bg = app.clone();
    let title_mac = title.clone();
    dispatch_open_settings_with(
        cfg!(target_os = "macos"),
        move || {
            let built = build_wizard_webview(&app_mac, &title_mac, size, work_rect.is_none(), step, replay, dark);
            finish_wizard_build_on_main(&app_mac, built, work_rect, replay, dark, origin);
        },
        move || {
            let app_fallback = app_bg.clone();
            let thread = std::thread::Builder::new()
                .name("shookshok-wizard-open".into())
                .spawn(move || {
                    let built = build_wizard_webview(&app_bg, &title, size, work_rect.is_none(), step, replay, dark);
                    let app_done = app_bg.clone();
                    if app_bg
                        .run_on_main_thread(move || {
                            finish_wizard_build_on_main(&app_done, built, work_rect, replay, dark, origin);
                        })
                        .is_err()
                    {
                        abandon_wizard_build(&app_bg);
                    }
                });
            if let Err(e) = thread {
                finish_wizard_build_on_main(&app_fallback, Err(e.into()), work_rect, replay, dark, origin);
            }
        },
    );
}

fn wizard_error_body_key(windows: bool, runtime_unavailable: bool) -> &'static str {
    if windows && runtime_unavailable { "plugin.wizard.webviewErrorBody" } else { "plugin.wizard.openErrorBody" }
}

fn finish_wizard_build_on_main<R: Runtime>(
    app: &AppHandle<R>,
    built: tauri::Result<tauri::WebviewWindow<R>>,
    work_rect: Option<PhysRect>,
    replay: bool,
    dark: bool,
    origin: WizardOrigin,
) {
    let pending_open = app.try_state::<WizardRuntimeState>().and_then(|rt| {
        let mut guard = rt.0.lock().unwrap_or_else(|e| e.into_inner());
        finish_claim_wizard_build(&mut guard)
    });

    match built {
        Ok(win) => {
            if !replay {
                record_onboarding_stage(app, "window_built");
            }
            let h = app.clone();
            win.on_window_event(move |e| {
                if matches!(e, WindowEvent::Focused(false) | WindowEvent::CloseRequested { .. } | WindowEvent::Destroyed) {
                    let h2 = h.clone();
                    let _ = h.run_on_main_thread(move || {
                        if let Some(ink) = h2.try_state::<Ink>() {
                            ink.lock().end_shortcut_capture();
                        }
                        update::set_shortcut_capture(&h2, false);
                    });
                }
                match e {
                    #[cfg(windows)]
                    WindowEvent::Focused(true) => {
                        if h.try_state::<WizardRuntimeState>()
                            .is_some_and(|s| s.clear_topmost_if_active())
                        {
                            if let Some(w_cur) = h.get_webview_window(WIZARD) {
                                if let Ok(hwnd) = w_cur.hwnd() {
                                    ink_platform_windows::wizard::demote_wizard_topmost(hwnd.0 as isize);
                                }
                            }
                        }
                    }
                    WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                        #[cfg(target_os = "macos")]
                        if let Some(w_cur) = h.get_webview_window(WIZARD) {
                            chrome::invalidate_macos_shadow(&w_cur);
                        }
                    }
                    WindowEvent::CloseRequested { .. } => {
                        update::set_onboarding_open(&h, false);
                        if let Some(elapsed) = h
                            .try_state::<WizardRuntimeState>()
                            .and_then(|s| s.consume_dismiss_on_close())
                        {
                            if let Some(ink) = h.try_state::<Ink>() {
                                let _ = ink.lock().dismiss_wizard();
                            }
                            log::info!("wizard_ack stage=dismissed elapsed_ms={elapsed}");
                            record_onboarding_stage(&h, "dismissed");
                        }
                        if let Some(gate) = h.try_state::<crate::overlay::OverlayPrewarmGate>() {
                            gate.release(&h);
                        }
                        #[cfg(target_os = "macos")]
                        {
                            let h_mac = h.clone();
                            let _ = h.run_on_main_thread(move || {
                                if let Some(w_cur) = h_mac.get_webview_window(WIZARD) {
                                    let _ = w_cur.hide();
                                }
                                let _ = h_mac.set_activation_policy(tauri::ActivationPolicy::Accessory);
                                crate::surfaces::sync_macos_app_surfaces(&h_mac);
                            });
                        }
                    }
                    WindowEvent::Destroyed => {
                        h.state::<WizardRuntimeState>().mark_ended();
                        h.state::<Ink>().lock().end_wizard_session();
                        // 첫 장에서 창을 그냥 닫았으면(Alt+F4 등) 바탕화면 바로가기 기본값(켜짐)을 적용한다(작업 스레드).
                        crate::desktop_shortcut::apply_pending_offer(&h);
                        update::set_onboarding_open(&h, false);
                        if let Some(gate) = h.try_state::<crate::overlay::OverlayPrewarmGate>() {
                            gate.release(&h);
                        }
                        if let Some(sls) = h.try_state::<surfaces::SelfLayoutStore>() {
                            sls.remove_label(WIZARD);
                        }
                        #[cfg(target_os = "macos")]
                        restore_macos_accessory_policy(&h);
                    }
                    _ => {}
                }
            });

            if let Some((pending_step, pending_replay)) = pending_open {
                notify_wizard_open(app, pending_step, pending_replay);
            }
            if let Some(rect) = work_rect {
                position_settings_window(&win, rect);
            }
            bring_wizard_front(app, &win, dark);

            // 권한·마이크·대체 앱은 탐지 일꾼이 잠금 밖에서 다시 읽는다. 바뀌면 그때 상태를 보낸다.
            // (1.8.6: 여기서 UI 스레드가 마이크 권한 서비스를 기다리다 마법사가 "응답 없음"이 됐다)
            if let Some(env_probe) = app.try_state::<crate::env_probe::EnvProbeWorker>() {
                env_probe.request(ink_app::EnvRefresh::Full);
            }
            crate::desktop_shortcut::refresh(app);
        }
        Err(e) => {
            abandon_wizard_build(app);
            log::error!("wizard window: {e}");
            let title = tr(app, "plugin.wizard.webviewErrorTitle");
            let windows = cfg!(windows);
            let body = tr(app, wizard_error_body_key(windows, windows && tauri::webview_version().is_err()));
            #[cfg(windows)]
            {
                ink_platform_windows::wizard::show_native_error_dialog(&title, &body);
                if origin == WizardOrigin::Startup {
                    app.exit(1);
                }
            }
            #[cfg(not(windows))]
            {
                use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
                let h = app.clone();
                app.dialog().message(body).title(title).kind(MessageDialogKind::Error).show(move |_| {
                    if origin == WizardOrigin::Startup {
                        h.exit(1);
                    }
                });
            }
        }
    }
}

/// `settings` 창 웹뷰 URL(`view=settings`, 선택적 `first=1`·`tab=...`)을 조립한다.
pub(crate) fn settings_webview_url(first_run: bool, initial_tab: Option<&str>) -> String {
    let mut url = String::from("index.html?view=settings");
    if first_run {
        url.push_str("&first=1");
    }
    if let Some(tab) = initial_tab.filter(|t| !t.is_empty()) {
        url.push_str("&tab=");
        url.push_str(tab);
    }
    url
}

/// `first_run`이면 첫 실행 시트(S06)를 위에 띄운다.
/// - 이미 열린 설정 창 포커스 전환과 상태 점검은 메인 스레드에서 처리한다.
/// - 새 `ink-settings` 창을 만들어야 할 때 macOS는 메인 스레드(AppKit 규약)에서 `build()`하고,
///   Windows는 메인 스레드 `WebMessageReceived` 재진입 교착을 막기 위해 전용 백그라운드 스레드에서 `build()`한 뒤
///   `run_on_main_thread`로 이벤트·배치·표시를 마무리한다.
pub(crate) fn open_settings_with<R: Runtime>(app: &AppHandle<R>, first_run: bool) {
    let app_main = app.clone();
    if let Err(e) = app.run_on_main_thread(move || open_settings_on_main_with(&app_main, first_run, None)) {
        log::error!("settings window main-thread dispatch failed: {e}");
    }
}

#[cfg(test)]
fn try_claim_settings_build(st: &mut SettingsTrackerState, first_run: bool) -> bool {
    try_claim_settings_build_with_tab(st, first_run, None)
}

fn try_claim_settings_build_with_tab(
    st: &mut SettingsTrackerState,
    first_run: bool,
    initial_tab: Option<&str>,
) -> bool {
    if st.closing {
        st.reopen_on_destroy = Some(st.reopen_on_destroy.unwrap_or(false) || first_run);
        if let Some(tab) = initial_tab.filter(|t| !t.is_empty()) {
            st.reopen_tab = Some(tab.to_string());
        }
        return false;
    }
    if st.building {
        st.pending_open_first_run = Some(st.pending_open_first_run.unwrap_or(false) || first_run);
        if let Some(tab) = initial_tab.filter(|t| !t.is_empty()) {
            st.pending_open_tab = Some(tab.to_string());
        }
        return false;
    }
    st.building = true;
    st.pending_open_first_run = None;
    st.pending_open_tab = None;
    st.ui_ready = false;
    st.deferred_tab = None;
    true
}

/// 이미 존재하는 설정 창에 탭 전환 요청이 왔을 때 즉시 이벤트 발송 가능 여부를 반환한다.
/// UI가 아직 준비(`take_pending_settings_tab`) 전이면 `deferred_tab`에 보관하고 `false`를 반환한다.
pub(crate) fn record_settings_tab_request(st: &mut SettingsTrackerState, tab: &str) -> bool {
    let trimmed = tab.trim();
    if trimmed.is_empty() {
        return false;
    }
    if st.ui_ready {
        true
    } else {
        st.deferred_tab = Some(trimmed.to_string());
        false
    }
}

/// 설정 창 UI가 이벤트 구독을 마친 뒤 준비 완료를 표시하고 대기 중이던 탭을 한 번 꺼낸다.
pub(crate) fn mark_settings_ui_ready_and_take_tab(st: &mut SettingsTrackerState) -> Option<String> {
    st.ui_ready = true;
    st.deferred_tab.take()
}

fn build_settings_webview<R: Runtime>(
    app: &AppHandle<R>,
    title: &str,
    placement: &window_layout::ResolvedPlacement,
    first_run: bool,
    initial_tab: Option<&str>,
) -> tauri::Result<tauri::WebviewWindow<R>> {
    let url = settings_webview_url(first_run, initial_tab);
    let mut builder = app_window(app, SETTINGS, WebviewUrl::App(url.into()))
        .title(title)
        .inner_size(placement.inner_w_logical, placement.inner_h_logical)
        .min_inner_size(placement.min_w_logical, placement.min_h_logical)
        .resizable(true)
        .minimizable(true)
        .maximizable(true)
        .decorations(false)
        .shadow(true)
        .visible(false);
    #[cfg(target_os = "macos")]
    {
        builder = builder.transparent(true);
    }
    #[cfg(not(target_os = "macos"))]
    {
        builder = builder.transparent(false);
    }
    if placement.centered_fallback {
        builder = builder.center();
    }
    builder.build()
}

fn open_settings_on_main<R: Runtime>(app: &AppHandle<R>, first_run: bool) {
    open_settings_on_main_with(app, first_run, None);
}

fn open_settings_on_main_with<R: Runtime>(app: &AppHandle<R>, first_run: bool, initial_tab: Option<&str>) {
    crate::windows::hide_popover(app);
    // 설정을 연 순간도 사용자가 돌아온 신호다(오래 확인하지 않았으면 업데이트를 바로 확인한다).
    crate::update::note_user_return(app);
    let dark = chrome::is_dark_for_app(app);
    if let Some(w) = app.get_webview_window(SETTINGS) {
        let closing = if let Some(tracker) = app.try_state::<SettingsTracker>() {
            let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
            if st.closing {
                st.reopen_on_destroy = Some(st.reopen_on_destroy.unwrap_or(false) || first_run);
                if let Some(tab) = initial_tab.filter(|t| !t.is_empty()) {
                    st.reopen_tab = Some(tab.to_string());
                }
                true
            } else {
                false
            }
        } else {
            false
        };
        if closing {
            return;
        }
        chrome::apply_class_a(&w, false, dark);
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        if let Some(tab) = initial_tab.filter(|t| !t.is_empty()) {
            let emit_now = if let Some(tracker) = app.try_state::<SettingsTracker>() {
                let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
                record_settings_tab_request(&mut st, tab)
            } else {
                true
            };
            if emit_now {
                let _ = app.emit_to(SETTINGS, EVT_SETTINGS_TAB, tab);
            }
        }
        let need_reconcile = if let Some(tracker) = app.try_state::<SettingsTracker>() {
            tracker.inner.lock().unwrap_or_else(|e| e.into_inner()).pending_display_reconcile
        } else {
            false
        };
        if need_reconcile {
            reconcile_settings_window_on_display_change(app);
        }
        #[cfg(target_os = "macos")]
        crate::surfaces::sync_macos_app_surfaces(app);
        return;
    }

    let insets = if let Some(tracker) = app.try_state::<SettingsTracker>() {
        let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
        if !try_claim_settings_build_with_tab(&mut st, first_run, initial_tab) {
            return;
        }
        st.frame_insets_phys
    } else {
        (0, 0)
    };

    let saved = app.try_state::<Ink>().and_then(|ink| ink.lock().settings_window_layout());
    let monitors = monitors_for_settings(app, true);
    let placement = window_layout::resolve_placement(saved.as_ref(), &monitors, insets);
    let title = tr(app, "plugin.window.settings");

    let app_mac = app.clone();
    let app_bg = app.clone();
    let saved_mac = saved.clone();
    let placement_mac = placement.clone();
    let title_mac = title.clone();
    let initial_tab_mac = initial_tab.map(str::to_string);
    let initial_tab_bg = initial_tab.map(str::to_string);
    dispatch_open_settings_with(
        cfg!(target_os = "macos"),
        move || {
            let built = build_settings_webview(&app_mac, &title_mac, &placement_mac, first_run, initial_tab_mac.as_deref());
            finish_settings_build_on_main(&app_mac, built, saved_mac, placement_mac, first_run, initial_tab_mac.as_deref(), dark);
        },
        move || {
            let app_fallback = app_bg.clone();
            if std::thread::Builder::new()
                .name("shookshok-settings-open".into())
                .spawn(move || {
                    let built = build_settings_webview(&app_bg, &title, &placement, first_run, initial_tab_bg.as_deref());
                    let app_done = app_bg.clone();
                    if app_bg
                        .run_on_main_thread(move || {
                            finish_settings_build_on_main(&app_done, built, saved, placement, first_run, initial_tab_bg.as_deref(), dark);
                        })
                        .is_err()
                    {
                        if let Some(tracker) = app_bg.try_state::<SettingsTracker>() {
                            let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
                            st.building = false;
                            st.pending_open_first_run = None;
                            st.pending_open_tab = None;
                        }
                    }
                })
                .is_err()
            {
                if let Some(tracker) = app_fallback.try_state::<SettingsTracker>() {
                    let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
                    st.building = false;
                    st.pending_open_first_run = None;
                    st.pending_open_tab = None;
                }
            }
        },
    );
}

fn finish_settings_build_on_main<R: Runtime>(
    app: &AppHandle<R>,
    built: tauri::Result<tauri::WebviewWindow<R>>,
    saved: Option<SettingsWindowLayout>,
    placement: window_layout::ResolvedPlacement,
    first_run: bool,
    initial_tab: Option<&str>,
    dark: bool,
) {
    let (effective_first_run, deferred_tab) = if let Some(tracker) = app.try_state::<SettingsTracker>() {
        let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
        st.building = false;
        let fr = first_run || st.pending_open_first_run.take().unwrap_or(false);
        let deferred = st.pending_open_tab.take().filter(|t| Some(t.as_str()) != initial_tab);
        (fr, deferred)
    } else {
        (first_run, None)
    };

    match built {
        Ok(w) => {
            let init_normal = saved.as_ref().map(|s| SettingsWindowLayout { maximized: false, ..s.clone() });
            let gen = if let Some(tracker) = app.try_state::<SettingsTracker>() {
                let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
                st.generation = st.generation.wrapping_add(1);
                let g = st.generation;
                st.onboarding_gen = effective_first_run.then_some(g);
                st.debounce_seq = st.debounce_seq.wrapping_add(1);
                st.restoring = true;
                st.closing = false;
                st.ui_ready = false;
                st.deferred_tab = deferred_tab;
                st.reopen_on_destroy = None;
                st.reopen_tab = None;
                st.pending_display_reconcile = false;
                st.last_normal = init_normal;
                st.last_persisted = saved;
                st.pending = None;
                st.last_min_size = Some((placement.min_w_logical, placement.min_h_logical));
                g
            } else {
                1
            };
            if effective_first_run {
                update::set_onboarding_open(app, true);
            }

            // 녹화 중 설정 창이 뒤로 가거나 닫히면 전역 키를 바로 되살린다(R2-KEY-REC-2).
            // 창 표시·배치 전에 이벤트 리스너를 먼저 연결해 초기 복원·빠른 조작 이벤트를 빠뜨리지 않는다.
            let h = app.clone();
            w.on_window_event(move |e| {
                if matches!(e, WindowEvent::Focused(false) | WindowEvent::Destroyed | WindowEvent::CloseRequested { .. }) {
                    let h2 = h.clone();
                    let _ = h.run_on_main_thread(move || {
                        if let Some(ink) = h2.try_state::<Ink>() {
                            ink.lock().end_shortcut_capture();
                        }
                        update::set_shortcut_capture(&h2, false);
                    });
                }
                match e {
                    WindowEvent::Moved(_) | WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                        #[cfg(target_os = "macos")]
                        if matches!(e, WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }) {
                            if let Some(win) = h.get_webview_window(SETTINGS) {
                                chrome::invalidate_macos_shadow(&win);
                            }
                        }
                        if matches!(e, WindowEvent::Moved(_) | WindowEvent::ScaleFactorChanged { .. }) {
                            if let Some(win) = h.get_webview_window(SETTINGS) {
                                sync_settings_min_size(&h, &win);
                            }
                        }
                        let Some(tracker) = h.try_state::<SettingsTracker>() else { return };
                        let (cur_gen, restoring) = {
                            let st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
                            (st.generation, st.restoring)
                        };
                        if restoring || cur_gen != gen {
                            return;
                        }
                        if let Some(win) = h.get_webview_window(SETTINGS) {
                            let _ = record_settings_snapshot(&h, &win, gen, true);
                        }
                    }
                    WindowEvent::CloseRequested { .. } => {
                        if let Some(win) = h.get_webview_window(SETTINGS) {
                            if win.is_visible().unwrap_or(false) {
                                let _ = record_settings_snapshot(&h, &win, gen, false);
                            }
                        }
                        // CloseRequested 콜백 안에서 Ink::lock()을 잡지 않고 다음 메인 루프 턴으로 넘겨 재진입 교착을 막는다.
                        let h_flush = h.clone();
                        let _ = h.run_on_main_thread(move || flush_settings_layout(&h_flush, Some(gen), None));
                        let clear_onboarding = if let Some(tracker) = h.try_state::<SettingsTracker>() {
                            let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
                            if st.generation == gen {
                                st.closing = true;
                            }
                            if st.onboarding_gen == Some(gen) {
                                st.onboarding_gen = None;
                                true
                            } else {
                                false
                            }
                        } else {
                            false
                        };
                        if clear_onboarding && h.get_webview_window(WIZARD).is_none() {
                            update::set_onboarding_open(&h, false);
                        }
                        #[cfg(target_os = "macos")]
                        crate::surfaces::sync_macos_app_surfaces(&h);
                    }
                    WindowEvent::Destroyed => {
                        let (reopen, reopen_tab, clear_onboarding) = if let Some(tracker) = h.try_state::<SettingsTracker>() {
                            let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
                            if st.generation == gen {
                                st.closing = false;
                                st.restoring = false;
                                st.ui_ready = false;
                                st.deferred_tab = None;
                            }
                            let reopen = st.reopen_on_destroy.take();
                            let reopen_tab = st.reopen_tab.take();
                            let clear = if st.onboarding_gen == Some(gen) && reopen != Some(true) {
                                st.onboarding_gen = None;
                                true
                            } else {
                                false
                            };
                            (reopen, reopen_tab, clear)
                        } else {
                            (None, None, false)
                        };
                        if let Some(sls) = h.try_state::<surfaces::SelfLayoutStore>() {
                            sls.remove_label(SETTINGS);
                        }
                        #[cfg(target_os = "macos")]
                        crate::surfaces::sync_macos_app_surfaces(&h);
                        if let Some(fr) = reopen {
                            let h_reopen = h.clone();
                            let _ = h.run_on_main_thread(move || open_settings_on_main_with(&h_reopen, fr, reopen_tab.as_deref()));
                        } else if clear_onboarding && h.get_webview_window(WIZARD).is_none() {
                            update::set_onboarding_open(&h, false);
                        }
                    }
                    // 설정 창이 앞으로 올 때마다 바탕화면 바로가기가 아직 있는지 다시 본다(창을 연 채 바탕화면에서 지운 경우).
                    WindowEvent::Focused(true) => crate::desktop_shortcut::refresh(&h),
                    _ => {}
                }
            });

            #[cfg(target_os = "macos")]
            {
                chrome::apply_class_a(&w, false, dark);
                if !placement.centered_fallback {
                    position_settings_window(&w, placement.outer_rect_phys);
                }
                let _ = w.show();
                let _ = w.set_focus();
                if placement.maximized {
                    let _ = w.maximize();
                }
                crate::surfaces::sync_macos_app_surfaces(app);
            }
            #[cfg(not(target_os = "macos"))]
            {
                chrome::apply_class_a(&w, false, dark);
                if !placement.centered_fallback {
                    position_settings_window(&w, placement.outer_rect_phys);
                    if !placement.maximized {
                        let _ = w.set_size(tauri::LogicalSize::new(placement.inner_w_logical, placement.inner_h_logical));
                    }
                }
                if placement.maximized {
                    let _ = w.maximize();
                }
                let _ = w.show();
                let _ = w.set_focus();
            }

            // 초기 위치·크기·최대화 적용 중 발생하는 OS 이벤트 유예 후 실제 창 상태를 한 번 확정 캡처한다.
            let settle_app = app.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_millis(150)).await;
                let settle_main = settle_app.clone();
                if settle_app
                    .run_on_main_thread(move || {
                        if let Some(tracker) = settle_main.try_state::<SettingsTracker>() {
                            let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
                            if st.generation != gen {
                                return;
                            }
                            st.restoring = false;
                        }
                        if let Some(win) = settle_main.get_webview_window(SETTINGS) {
                            sync_settings_min_size(&settle_main, &win);
                            let _ = record_settings_snapshot(&settle_main, &win, gen, true);
                        }
                    })
                    .is_err()
                {
                    if let Some(tracker) = settle_app.try_state::<SettingsTracker>() {
                        let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
                        if st.generation == gen {
                            st.restoring = false;
                        }
                    }
                }
            });

            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                let resync = {
                    let ink = handle.state::<Ink>();
                    let mut s = ink.lock();
                    s.begin_settings_session();
                    s.take_runtime_resync()
                };
                if resync {
                    crate::runtime_sync::reconcile(&handle, false);
                }
            });
            crate::desktop_shortcut::refresh(app);
        }
        Err(e) => {
            if let Some(tracker) = app.try_state::<SettingsTracker>() {
                let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
                st.closing = false;
                st.ui_ready = false;
                st.deferred_tab = None;
                if effective_first_run {
                    st.onboarding_gen = None;
                }
            }
            if effective_first_run {
                update::set_onboarding_open(app, false);
            }
            log::error!("settings window: {e}");
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SettingsOpenDispatch {
    MainThreadBuild,
    BackgroundBuild,
}

fn settings_open_dispatch(is_macos: bool) -> SettingsOpenDispatch {
    if is_macos {
        SettingsOpenDispatch::MainThreadBuild
    } else {
        SettingsOpenDispatch::BackgroundBuild
    }
}

fn dispatch_open_settings_with<FMain, FBg>(
    is_macos: bool,
    build_on_main: FMain,
    build_in_background: FBg,
) where
    FMain: FnOnce(),
    FBg: FnOnce(),
{
    match settings_open_dispatch(is_macos) {
        SettingsOpenDispatch::MainThreadBuild => build_on_main(),
        SettingsOpenDispatch::BackgroundBuild => build_in_background(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macos_builds_settings_on_main_while_windows_builds_in_background() {
        assert_eq!(settings_open_dispatch(true), SettingsOpenDispatch::MainThreadBuild);
        assert_eq!(settings_open_dispatch(false), SettingsOpenDispatch::BackgroundBuild);

        let mut main_calls = 0usize;
        let mut bg_calls = 0usize;
        dispatch_open_settings_with(
            true,
            || main_calls += 1,
            || bg_calls += 1,
        );
        assert_eq!((main_calls, bg_calls), (1, 0));

        dispatch_open_settings_with(
            false,
            || main_calls += 1,
            || bg_calls += 1,
        );
        assert_eq!((main_calls, bg_calls), (1, 1));
    }

    #[test]
    fn 중복_설정창_생성은_병합되고_닫히는_중이면_재오픈으로_예약된다() {
        let mut st = SettingsTrackerState::default();
        assert!(try_claim_settings_build(&mut st, false));
        assert!(st.building);

        // 생성 중 들어온 중복 요청은 차단하되 first_run 요청은 보존
        assert!(!try_claim_settings_build(&mut st, false));
        assert_eq!(st.pending_open_first_run, Some(false));
        assert!(!try_claim_settings_build(&mut st, true));
        assert_eq!(st.pending_open_first_run, Some(true));

        st.building = false;
        st.pending_open_first_run = None;
        st.closing = true;
        assert!(!try_claim_settings_build(&mut st, true));
        assert_eq!(st.reopen_on_destroy, Some(true));

        let mut tab_st = SettingsTrackerState::default();
        assert!(try_claim_settings_build_with_tab(&mut tab_st, false, None));
        assert!(!try_claim_settings_build_with_tab(&mut tab_st, false, Some("shortcuts")));
        assert_eq!(tab_st.pending_open_tab.as_deref(), Some("shortcuts"));
        tab_st.building = false;
        tab_st.closing = true;
        assert!(!try_claim_settings_build_with_tab(&mut tab_st, false, Some("shortcuts")));
        assert_eq!(tab_st.reopen_tab.as_deref(), Some("shortcuts"));
    }

    #[test]
    fn 설정_ui_준비_전_대기_탭은_pull로_한번만_소비되고_준비_후에는_즉시_전달된다() {
        let mut st = SettingsTrackerState::default();
        assert!(!st.ui_ready);

        // UI가 준비되기 전 요청은 즉시 emit하지 않고 deferred_tab에 최신 값만 보관한다
        assert!(!record_settings_tab_request(&mut st, "shortcuts"));
        assert!(!record_settings_tab_request(&mut st, "clipboard"));
        assert_eq!(st.deferred_tab.as_deref(), Some("clipboard"));

        // UI가 준비되면 대기 탭을 한 번만 꺼내 주고, 재조회 시에는 None이다
        assert_eq!(mark_settings_ui_ready_and_take_tab(&mut st).as_deref(), Some("clipboard"));
        assert!(st.ui_ready);
        assert_eq!(mark_settings_ui_ready_and_take_tab(&mut st), None);

        // UI 준비 이후 요청은 즉시 emit 대상(true)으로 판정한다
        assert!(record_settings_tab_request(&mut st, "general"));
        assert_eq!(st.deferred_tab, None);

        // 새 창 빌드가 시작되면 다시 미준비 상태로 초기화된다
        assert!(try_claim_settings_build_with_tab(&mut st, false, Some("capture")));
        assert!(!st.ui_ready);
        assert_eq!(st.deferred_tab, None);
    }

    #[test]
    fn 리스너_등록_전_승격도_조회하면_최신_단계와_세대가_복구된다() {
        let rt = WizardRuntimeState::default();
        let old = rt.start_session(1, true);
        rt.reopen(4, false, || true);
        let view = rt.snapshot();
        assert!(!view.replay);
        assert_eq!(view.step, 4);
        assert_ne!(view.generation, old);
        assert_eq!(view.nonce, 1);
    }

    #[test]
    fn 웹뷰_원인을_확인한_윈도우에만_런타임_복구를_안내한다() {
        assert_eq!(wizard_error_body_key(false, true), "plugin.wizard.openErrorBody");
        assert_eq!(wizard_error_body_key(true, false), "plugin.wizard.openErrorBody");
        assert_eq!(wizard_error_body_key(true, true), "plugin.wizard.webviewErrorBody");
    }

    #[test]
    fn 열린_정식_세션은_다시_보기_요청으로_바뀌지_않는다() {
        let rt = WizardRuntimeState::default();
        let gen = rt.start_session(0, false);
        rt.reopen(0, true, || panic!("정식 세션은 횟수를 다시 쓰지 않는다"));
        assert!(!rt.is_replay());
        assert_eq!(rt.mark_rendered().map(|(session, _)| session), Some(gen));
    }

    #[test]
    fn 열린_다시_보기를_정식으로_올리면_새_세션만_화면_확인을_기록한다() {
        let rt = WizardRuntimeState::default();
        let previous = rt.start_session(0, true);
        assert_eq!(rt.mark_rendered(), None);
        rt.reopen(0, false, || false);
        assert!(rt.is_replay());
        rt.reopen(0, false, || true);
        assert!(!rt.is_replay());
        let (gen, _) = rt.mark_rendered().unwrap();
        assert_ne!(gen, previous);
        assert_eq!(rt.mark_seen_if_gen(previous), None);
        assert!(rt.mark_seen_if_gen(gen).is_some());
        assert_eq!(rt.mark_rendered(), None);
    }

    #[test]
    fn 다시_앞으로_부르면_마지막_최상위_표시만_해제한다() {
        let rt = WizardRuntimeState::default();
        rt.start_session(0, false);
        let previous = rt.mark_topmost();
        let current = rt.mark_topmost();
        assert!(!rt.take_topmost_if_gen(previous));
        assert!(rt.take_topmost_if_gen(current));
        assert!(!rt.take_topmost_if_gen(current));
    }

    #[test]
    fn 마법사_창_중복_생성은_단일_빌드로_병합되고_replay_거짓_우선순위를_보존한다() {
        let mut st = WizardRuntimeInner::default();
        assert!(try_claim_wizard_build(&mut st, 0, true));
        assert!(st.building);
        assert_eq!(st.pending_open, None);

        // 빌드 도중 재요청은 차단하고 마지막 단계를 예약하되, 비-리플레이(초기 온보딩) 성격을 잃지 않는다
        assert!(!try_claim_wizard_build(&mut st, 2, true));
        assert_eq!(st.pending_open, Some((2, true)));
        assert!(!try_claim_wizard_build(&mut st, 4, false));
        assert_eq!(st.pending_open, Some((4, false)));
        assert!(!try_claim_wizard_build(&mut st, 5, true));
        assert_eq!(st.pending_open, Some((5, false)));

        assert_eq!(finish_claim_wizard_build(&mut st), Some((5, false)));
        assert!(!st.building);
        assert_eq!(st.pending_open, None);
    }

    #[test]
    fn 작은_화면에서도_마법사_창은_작업_영역_안에_들어간다() {
        // 1920x1080@100% (작업표시줄 40px 제외): 기존 기본 크기 유지
        assert_eq!(
            compute_wizard_window_size(PhysRect::new(0, 0, 1920, 1040), 1.0),
            (1000.0, 640.0, 820.0, 560.0)
        );

        let small_cases = [
            // 1366x768@125% (작업표시줄 50px 제외)
            (PhysRect::new(0, 0, 1366, 718), 1.25),
            // 1280x720@150% (작업표시줄 60px 제외)
            (PhysRect::new(0, 0, 1280, 660), 1.5),
            // 1280x800@200% (작업표시줄 80px 제외)
            (PhysRect::new(0, 0, 1280, 720), 2.0),
            // 음수 원점 보조 모니터
            (PhysRect::new(-1280, -200, 1280, 660), 1.5),
            // 초소형 작업 영역
            (PhysRect::new(0, 0, 800, 500), 2.0),
        ];
        for (work, scale) in small_cases {
            let (w, h, min_w, min_h) = compute_wizard_window_size(work, scale);
            let avail_w = f64::from(work.w) / scale;
            let avail_h = f64::from(work.h) / scale;
            assert!(w <= avail_w, "width {w} > avail_w {avail_w} for {work:?}@{scale}");
            assert!(h <= avail_h, "height {h} > avail_h {avail_h} for {work:?}@{scale}");
            assert!(min_w <= w && min_h <= h);
            let placed = centered_work_rect_phys(work, w, h, scale);
            assert!(window_fits_in_work_area(
                placed.x, placed.y, placed.w, placed.h, work
            ));
        }

        // 비정상 배율은 1.0으로 안전하게 폴백한다.
        for bad_scale in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            let (w, h, min_w, min_h) =
                compute_wizard_window_size(PhysRect::new(0, 0, 1280, 660), bad_scale);
            assert!(w <= 1280.0 && h <= 660.0 && min_w <= w && min_h <= h);
        }

        // DisplayChange로 작업 영역이 줄어들면 기존 큰 창은 재정렬 대상이 되고 재계산 결과는 안에 들어간다.
        let small = PhysRect::new(0, 0, 1280, 660);
        assert!(!window_fits_in_work_area(140, 20, 1500, 960, small));
        let (nw, nh, _, _) = compute_wizard_window_size(small, 1.5);
        let refit = centered_work_rect_phys(small, nw, nh, 1.5);
        assert!(window_fits_in_work_area(
            refit.x, refit.y, refit.w, refit.h, small
        ));
    }
}
