use crate::{
    app_window, chrome, surfaces, tr, update, Ink, EVT_WIZARD_REPLAY, POPOVER, SETTINGS, WIZARD,
};
use ink_app::WindowLayoutSave;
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
pub(crate) struct SettingsTrackerState {
    pub(crate) generation: u64,
    pub(crate) onboarding_gen: Option<u64>,
    pub(crate) debounce_seq: u64,
    pub(crate) restoring: bool,
    pub(crate) closing: bool,
    pub(crate) reopen_on_destroy: Option<bool>,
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
    if let Some(w) = app.get_webview_window(WIZARD) {
        let dark = chrome::is_dark_for_app(app);
        #[cfg(target_os = "macos")]
        {
            let w2 = w.clone();
            let _ = app.run_on_main_thread(move || {
                chrome::apply_class_a(&w2, false, dark);
                let _ = w2.unminimize();
                let _ = w2.show();
                let _ = w2.set_focus();
            });
        }
        #[cfg(not(target_os = "macos"))]
        {
            chrome::apply_class_a(&w, false, dark);
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
        }
        return;
    }
    open_settings(app);
}

fn wizard_window_size<R: Runtime>(app: &AppHandle<R>) -> (f64, f64, f64, f64) {
    let layout = monitors_for_settings(app, true);
    if let Some(m) = layout.primary() {
        let scale = m.scale.max(1.0);
        let avail_w = (f64::from(m.work.w) / scale).max(640.0);
        let avail_h = (f64::from(m.work.h) / scale).max(480.0);
        let w = 1000.0_f64.min(avail_w * 0.92).max(820.0_f64.min(avail_w)).round();
        let h = 640.0_f64.min(avail_h * 0.92).max(560.0_f64.min(avail_h)).round();
        let min_w = 820.0_f64.min(w);
        let min_h = 560.0_f64.min(h);
        (w, h, min_w, min_h)
    } else {
        (1000.0, 640.0, 820.0, 560.0)
    }
}

/// 독립 시작 마법사 창(`ink-wizard`, 1000×640 · 작은 화면 92% 클램프)을 열거나 앞으로 가져온다.
pub(crate) fn open_wizard_window<R: Runtime>(app: &AppHandle<R>, start_step: u8, replay: bool) {
    if let Some(p) = app.get_webview_window(POPOVER) {
        let _ = p.hide();
    }
    let step = start_step.min(5);
    let dark = chrome::is_dark_for_app(app);
    if let Some(w) = app.get_webview_window(WIZARD) {
        update::set_onboarding_open(app, true);
        let _ = app.emit_to(WIZARD, EVT_WIZARD_REPLAY, serde_json::json!({ "step": step, "replay": replay }));
        #[cfg(target_os = "macos")]
        {
            let w2 = w.clone();
            let _ = app.run_on_main_thread(move || {
                chrome::apply_class_a(&w2, false, dark);
                let _ = w2.unminimize();
                let _ = w2.show();
                let _ = w2.set_focus();
            });
        }
        #[cfg(not(target_os = "macos"))]
        {
            chrome::apply_class_a(&w, false, dark);
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
        }
        return;
    }

    let (w_logical, h_logical, min_w, min_h) = wizard_window_size(app);
    let url = format!("index.html?view=wizard&step={step}&replay={}", if replay { 1 } else { 0 });
    let mut builder = app_window(app, WIZARD, WebviewUrl::App(url.into()))
        .title(tr(app, "plugin.window.wizard"))
        .inner_size(w_logical, h_logical)
        .min_inner_size(min_w, min_h)
        .resizable(true)
        .minimizable(true)
        .maximizable(false)
        .decorations(false)
        .shadow(true)
        .visible(false)
        .center();
    #[cfg(target_os = "macos")]
    {
        builder = builder.transparent(true);
    }
    #[cfg(not(target_os = "macos"))]
    {
        builder = builder.transparent(false);
    }

    match builder.build() {
        Ok(win) => {
            update::set_onboarding_open(app, true);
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
                    WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                        #[cfg(target_os = "macos")]
                        if let Some(w_cur) = h.get_webview_window(WIZARD) {
                            chrome::invalidate_macos_shadow(&w_cur);
                        }
                    }
                    WindowEvent::CloseRequested { .. } => {
                        update::set_onboarding_open(&h, false);
                    }
                    WindowEvent::Destroyed => {
                        update::set_onboarding_open(&h, false);
                        if let Some(sls) = h.try_state::<surfaces::SelfLayoutStore>() {
                            sls.remove_label(WIZARD);
                        }
                    }
                    _ => {}
                }
            });

            #[cfg(target_os = "macos")]
            {
                let w2 = win.clone();
                let _ = app.run_on_main_thread(move || {
                    chrome::apply_class_a(&w2, false, dark);
                    let _ = w2.show();
                    let _ = w2.set_focus();
                });
            }
            #[cfg(not(target_os = "macos"))]
            {
                chrome::apply_class_a(&win, false, dark);
                let _ = win.show();
                let _ = win.set_focus();
            }
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || handle.state::<Ink>().lock().refresh_environment());
        }
        Err(e) => {
            update::set_onboarding_open(app, false);
            log::error!("wizard window: {e}");
        }
    }
}

/// `first_run`이면 첫 실행 시트(S06)를 위에 띄운다.
pub(crate) fn open_settings_with<R: Runtime>(app: &AppHandle<R>, first_run: bool) {
    let app_main = app.clone();
    let app_inline = app.clone();
    dispatch_open_settings_with(
        cfg!(target_os = "macos"),
        move || {
            if let Err(e) = app.run_on_main_thread(move || open_settings_with_impl(&app_main, first_run)) {
                log::error!("settings window main-thread dispatch failed: {e}");
            }
        },
        move || open_settings_with_impl(&app_inline, first_run),
    );
}

fn open_settings_with_impl<R: Runtime>(app: &AppHandle<R>, first_run: bool) {
    if let Some(p) = app.get_webview_window(POPOVER) {
        let _ = p.hide();
    }
    let dark = chrome::is_dark_for_app(app);
    if let Some(w) = app.get_webview_window(SETTINGS) {
        let closing = if let Some(tracker) = app.try_state::<SettingsTracker>() {
            let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
            if st.closing {
                st.reopen_on_destroy = Some(first_run);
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
    let saved = app.try_state::<Ink>().and_then(|ink| ink.lock().settings_window_layout());
    let monitors = monitors_for_settings(app, true);
    let insets = if let Some(tracker) = app.try_state::<SettingsTracker>() {
        tracker.inner.lock().unwrap_or_else(|e| e.into_inner()).frame_insets_phys
    } else {
        (0, 0)
    };
    let placement = window_layout::resolve_placement(saved.as_ref(), &monitors, insets);

    let url = if first_run { "index.html?view=settings&first=1" } else { "index.html?view=settings" };
    let mut builder = app_window(app, SETTINGS, WebviewUrl::App(url.into()))
        .title(tr(app, "plugin.window.settings"))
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
    let built = builder.build();
    match built {
        Ok(w) => {
            let init_normal = saved.as_ref().map(|s| SettingsWindowLayout { maximized: false, ..s.clone() });
            let gen = if let Some(tracker) = app.try_state::<SettingsTracker>() {
                let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
                st.generation = st.generation.wrapping_add(1);
                let g = st.generation;
                st.onboarding_gen = first_run.then_some(g);
                st.debounce_seq = st.debounce_seq.wrapping_add(1);
                st.restoring = true;
                st.closing = false;
                st.reopen_on_destroy = None;
                st.pending_display_reconcile = false;
                st.last_normal = init_normal;
                st.last_persisted = saved;
                st.pending = None;
                st.last_min_size = Some((placement.min_w_logical, placement.min_h_logical));
                g
            } else {
                1
            };
            if first_run {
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
                        let (reopen, clear_onboarding) = if let Some(tracker) = h.try_state::<SettingsTracker>() {
                            let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
                            if st.generation == gen {
                                st.closing = false;
                                st.restoring = false;
                            }
                            let reopen = st.reopen_on_destroy.take();
                            let clear = if st.onboarding_gen == Some(gen) && reopen != Some(true) {
                                st.onboarding_gen = None;
                                true
                            } else {
                                false
                            };
                            (reopen, clear)
                        } else {
                            (None, false)
                        };
                        if let Some(sls) = h.try_state::<surfaces::SelfLayoutStore>() {
                            sls.remove_label(SETTINGS);
                        }
                        #[cfg(target_os = "macos")]
                        crate::surfaces::sync_macos_app_surfaces(&h);
                        if let Some(fr) = reopen {
                            let h_reopen = h.clone();
                            let _ = h.run_on_main_thread(move || open_settings_with(&h_reopen, fr));
                        } else if clear_onboarding && h.get_webview_window(WIZARD).is_none() {
                            update::set_onboarding_open(&h, false);
                        }
                    }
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
            let _ = app.run_on_main_thread(move || handle.state::<Ink>().lock().begin_settings_session());
        }
        Err(e) => {
            if let Some(tracker) = app.try_state::<SettingsTracker>() {
                let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
                st.closing = false;
                if first_run {
                    st.onboarding_gen = None;
                }
            }
            if first_run {
                update::set_onboarding_open(app, false);
            }
            log::error!("settings window: {e}");
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SettingsOpenDispatch {
    MainThreadAsync,
    Inline,
}

fn settings_open_dispatch(is_macos: bool) -> SettingsOpenDispatch {
    if is_macos {
        SettingsOpenDispatch::MainThreadAsync
    } else {
        SettingsOpenDispatch::Inline
    }
}

fn dispatch_open_settings_with<FMain, FInline>(
    is_macos: bool,
    schedule_main: FMain,
    run_inline: FInline,
) where
    FMain: FnOnce(),
    FInline: FnOnce(),
{
    match settings_open_dispatch(is_macos) {
        SettingsOpenDispatch::MainThreadAsync => schedule_main(),
        SettingsOpenDispatch::Inline => run_inline(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macos_settings_open_dispatches_to_main_thread_while_windows_stays_inline() {
        assert_eq!(settings_open_dispatch(true), SettingsOpenDispatch::MainThreadAsync);
        assert_eq!(settings_open_dispatch(false), SettingsOpenDispatch::Inline);

        let mut main_calls = 0usize;
        let mut inline_calls = 0usize;
        dispatch_open_settings_with(
            true,
            || main_calls += 1,
            || inline_calls += 1,
        );
        assert_eq!((main_calls, inline_calls), (1, 0));

        dispatch_open_settings_with(
            false,
            || main_calls += 1,
            || inline_calls += 1,
        );
        assert_eq!((main_calls, inline_calls), (1, 1));
    }
}
