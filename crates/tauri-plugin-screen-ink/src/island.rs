use crate::{island_hit, Ink, CAPTURE_TOAST, EVT_ISLAND_DOCK, EVT_ISLAND_GEN, ISLAND};
#[cfg(windows)]
use crate::{chrome, overlay};
use ink_app::IslandKind;
use ink_domain::geometry::PhysRect;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;
#[cfg(not(windows))]
use tauri::PhysicalPosition;
use tauri::{AppHandle, Emitter, Manager, Runtime};

/// 본체 윗여백(상·하단 도킹 모두 창 안 top: 40px) · 최대 본체 크기(520×68) · 그림자(`0 14px 36px`, 3σ=54px)가 잘리지 않는 투명 여백.
pub(crate) const ISLAND_TOP_INSET: f64 = 14.0;
pub(crate) const ISLAND_BODY_MAX_SIZE: (f64, f64) = (520.0, 68.0);
pub(crate) const ISLAND_SHADOW_PAD_X: f64 = 54.0;
pub(crate) const ISLAND_SHADOW_PAD_TOP: f64 = 40.0;
pub(crate) const ISLAND_SHADOW_PAD_BOTTOM: f64 = 68.0;
pub(crate) const ISLAND_SIZE: (f64, f64) = (
    ISLAND_BODY_MAX_SIZE.0 + ISLAND_SHADOW_PAD_X * 2.0,
    ISLAND_SHADOW_PAD_TOP + ISLAND_BODY_MAX_SIZE.1 + ISLAND_SHADOW_PAD_BOTTOM,
);
/// 우측 하단 캡처 완료 프리뷰 카드(시안 C 최종, 420×118 카드 + 그림자 투명 여백 = 484×194).
pub(crate) const CAPTURE_TOAST_CARD_SIZE: (f64, f64) = (420.0, 118.0);
pub(crate) const CAPTURE_TOAST_PAD_X: f64 = 32.0;
pub(crate) const CAPTURE_TOAST_PAD_TOP: f64 = 28.0;
pub(crate) const CAPTURE_TOAST_PAD_BOTTOM: f64 = 48.0;
pub(crate) const CAPTURE_TOAST_MARGIN: f64 = 16.0;
pub(crate) const CAPTURE_TOAST_SIZE: (f64, f64) = (
    CAPTURE_TOAST_CARD_SIZE.0 + CAPTURE_TOAST_PAD_X * 2.0,
    CAPTURE_TOAST_PAD_TOP + CAPTURE_TOAST_CARD_SIZE.1 + CAPTURE_TOAST_PAD_BOTTOM,
);

/// 섬 창을 UI가 닫아 주지 않을 때의 안전 시간
pub(crate) const ISLAND_FALLBACK: Duration = Duration::from_secs(8);

/// 섬 창 세대 및 호스트 표시/준비 상태 — (세대, 네이티브 창 표시 여부, 숨김 사전 준비 여부).
#[derive(Default)]
pub(crate) struct IslandGen(pub(crate) AtomicU64, pub(crate) AtomicBool, pub(crate) AtomicBool);

impl IslandGen {
    pub(crate) fn is_shown(&self) -> bool {
        self.1.load(Ordering::SeqCst)
    }

    pub(crate) fn set_shown(&self, shown: bool) {
        self.1.store(shown, Ordering::SeqCst);
    }

    pub(crate) fn is_staged(&self) -> bool {
        self.2.load(Ordering::SeqCst)
    }

    pub(crate) fn set_staged(&self, staged: bool) {
        self.2.store(staged, Ordering::SeqCst);
    }

    pub(crate) fn take_staged(&self) -> bool {
        self.2.swap(false, Ordering::SeqCst)
    }
}

/// 캡처 프리뷰 카드 세대·활성 ID·일시정지(마우스 올림 · 다른 이름으로 저장 대화상자).
#[derive(Default)]
pub(crate) struct CaptureToastState {
    pub(crate) gen: AtomicU64,
    pub(crate) active_id: AtomicU64,
    pub(crate) shown: AtomicBool,
    pub(crate) paused: AtomicBool,
    pub(crate) save_as_open: AtomicBool,
}

impl CaptureToastState {
    pub(crate) fn is_active(&self) -> bool {
        self.shown.load(Ordering::Acquire) || self.active_id.load(Ordering::SeqCst) != 0
    }
}

/// 마지막으로 섬 웹뷰에 보낸 도킹 위치(업데이터 포함 단일 상태).
#[derive(Default)]
pub(crate) struct IslandDockState(Mutex<Option<IslandDock>>);

pub(crate) fn set_island_dock<R: Runtime>(app: &AppHandle<R>, dock: IslandDock) {
    let changed = if let Some(st) = app.try_state::<IslandDockState>() {
        let mut last = st.0.lock().unwrap_or_else(|e| e.into_inner());
        if *last != Some(dock) {
            *last = Some(dock);
            true
        } else {
            false
        }
    } else {
        true
    };
    if changed {
        let _ = app.emit_to(ISLAND, EVT_ISLAND_DOCK, dock.as_str());
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IslandDock {
    Top,
    Bottom,
}

impl IslandDock {
    fn as_str(self) -> &'static str {
        match self {
            Self::Top => "top",
            Self::Bottom => "bottom",
        }
    }
}

pub(crate) fn overlap_area(a: PhysRect, b: PhysRect) -> i64 {
    a.intersect(&b).map_or(0, |r| i64::from(r.w) * i64::from(r.h))
}

/// 섬 웹뷰 창(`ink-island`)의 물리 픽셀 자리와 도킹 위치.
/// 상·하단 모두 본체 위쪽 `ISLAND_SHADOW_PAD_TOP(40pt)` + 좌우 `54pt` + 아래 `68pt` 여백을 확보한다.
/// 상단 도킹 시 `desired_body_y(work.y + 14pt)`에서 위로 `top_inset(40pt)` 올린 자리에 창을 놓아
/// 본체 위치와 히트박스를 그대로 유지하면서 위쪽 그림자 26pt 잘림도 함께 없앤다.
pub(crate) fn island_placement(monitor: &ink_domain::geometry::Monitor, avoid: Option<PhysRect>) -> (PhysRect, IslandDock) {
    let work = monitor.work;
    let px = |logical: f64| (logical * monitor.scale).round() as i32;
    let w = px(ISLAND_SIZE.0).min(work.w);
    let h = px(ISLAND_SIZE.1).min(work.h);
    let body_w = px(ISLAND_BODY_MAX_SIZE.0).min(work.w);
    let body_h = px(ISLAND_BODY_MAX_SIZE.1).min(work.h);
    let top_inset = px(ISLAND_SHADOW_PAD_TOP).min((h - body_h).max(0));
    let desired_body_y = work.y + px(ISLAND_TOP_INSET).min((work.h - body_h).max(0));
    let win_x = work.x + (work.w - w) / 2;
    let top_win = PhysRect::new(win_x, desired_body_y - top_inset, w, h);
    let body_x = work.x + (work.w - body_w) / 2;
    let top_body = PhysRect::new(body_x, desired_body_y, body_w, body_h);
    let Some(avoid_rect) = avoid else {
        return (top_win, IslandDock::Top);
    };
    let top_overlap = overlap_area(top_body, avoid_rect);
    if top_overlap == 0 {
        return (top_win, IslandDock::Top);
    }
    let bottom_win = PhysRect::new(win_x, work.bottom() - h, w, h);
    let bottom_body = PhysRect::new(body_x, bottom_win.y + top_inset, body_w, body_h);
    let bottom_overlap = overlap_area(bottom_body, avoid_rect);
    if bottom_overlap < top_overlap {
        (bottom_win, IslandDock::Bottom)
    } else {
        (top_win, IslandDock::Top)
    }
}

#[cfg(test)]
pub(crate) fn island_window_rect(monitor: &ink_domain::geometry::Monitor, avoid: Option<PhysRect>) -> PhysRect {
    island_placement(monitor, avoid).0
}

#[cfg(test)]
pub(crate) fn island_body_top_y(monitor: &ink_domain::geometry::Monitor, window: PhysRect) -> i32 {
    window.y + (ISLAND_SHADOW_PAD_TOP * monitor.scale).round() as i32
}

/// 모드 섬이나 활성 모드 위 일시 알림은 UI가 닫을 때까지 창을 유지하므로 8초 안전 숨김을 걸지 않는다.
pub(crate) fn should_schedule_island_fallback(kind: IslandKind, mode_active: bool) -> bool {
    kind != IslandKind::Mode && kind != IslandKind::End && !mode_active
}

/// 일시 섬의 안전 자동 숨김 시간. `duration_ms`가 기본(8초)보다 길면 UI 타이머+4초 여유까지 보장한다.
pub(crate) fn island_fallback_duration(duration_ms: Option<u32>) -> Duration {
    duration_ms
        .map(|ms| Duration::from_millis(u64::from(ms)).saturating_add(Duration::from_secs(4)))
        .unwrap_or(ISLAND_FALLBACK)
        .max(ISLAND_FALLBACK)
}

/// 지정된 모니터 id에 섬을 핀 고정한다(LiveZoom ↔ ZoomDraw 멀티 모니터 점프 방지).
/// `monitor_id`가 없거나 해당 모니터를 찾지 못하면 커서 모니터로 폴백한다.
pub(crate) fn monitor_island_placement<R: Runtime>(app: &AppHandle<R>, monitor_id: Option<u32>, avoid: Option<PhysRect>) -> Option<(PhysRect, IslandDock)> {
    if let Some(id) = monitor_id {
        #[cfg(windows)]
        {
            if let Some(m) = ink_platform_windows::screen::monitor_layout().monitors.iter().find(|m| m.id == id) {
                return Some(island_placement(m, avoid));
            }
        }
        #[cfg(target_os = "macos")]
        {
            let space = ink_platform_macos::space();
            if let Some(m) = space.layout().monitors.iter().find(|m| m.id == id) {
                return Some(island_placement(m, avoid));
            }
        }
    }
    cursor_island_placement(app, avoid)
}

/// 새 섬의 기본 모니터는 커서가 있는 화면이다. 캡처 중에는 고르기 알림이 주는 모니터를 쓴다.
pub(crate) fn cursor_island_placement<R: Runtime>(_app: &AppHandle<R>, avoid: Option<PhysRect>) -> Option<(PhysRect, IslandDock)> {
    #[cfg(windows)]
    {
        use ink_platform_windows::screen;
        screen::monitor_layout().nearest(screen::cursor_pos()).map(|m| island_placement(m, avoid))
    }
    #[cfg(target_os = "macos")]
    {
        let space = ink_platform_macos::space();
        space.layout().nearest(ink_platform_macos::display::cursor(&space)).map(|m| island_placement(m, avoid))
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let w = _app.get_webview_window(ISLAND)?;
        let m = _app.cursor_position().ok().and_then(|p| w.monitor_from_point(p.x, p.y).ok().flatten()).or_else(|| w.primary_monitor().ok().flatten())?;
        let wa = m.work_area();
        let work = PhysRect::new(wa.position.x, wa.position.y, wa.size.width as i32, wa.size.height as i32);
        let monitor = ink_domain::geometry::Monitor { id: 0, work, bounds: work, scale: m.scale_factor(), primary: false };
        Some(island_placement(&monitor, avoid))
    }
}

pub(crate) fn show_island<R: Runtime>(app: &AppHandle<R>, target: Option<PhysRect>, keep_open: bool, fallback: Duration) {
    let state = app.state::<IslandGen>();
    let gen = state.0.fetch_add(1, Ordering::SeqCst) + 1;
    state.set_shown(true);
    let _ = app.emit_to(ISLAND, EVT_ISLAND_GEN, gen);
    #[cfg(windows)]
    {
        // SetWindowPos는 WebView2 창 절차에 재진입한다. 서비스 잠금을 놓은 다음 창을 옮긴다.
        overlay::defer(app, move |app| {
            if app.state::<IslandGen>().0.load(Ordering::SeqCst) != gen {
                return;
            }
            if let Some(w) = app.get_webview_window(ISLAND) {
                chrome::apply_class_b(&w, true);
                if let Ok(h) = w.hwnd() {
                    ink_platform_windows::screen::show_island(h.0 as isize, target);
                    island_hit::shown(&w);
                }
            }
        });
    }
    #[cfg(not(windows))]
    {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            if handle.state::<IslandGen>().0.load(Ordering::SeqCst) == gen {
                if let Some(w) = handle.get_webview_window(ISLAND) {
                    place_island(&w, target);
                    island_hit::shown(&w);
                }
            }
        });
    }
    // 모드 섬이 떠 있는 동안에는 범위를 오래 손보거나 판서·녹화·확대 중이라도 섬을 유지한다. 종료 알림에서 거둔다.
    if keep_open {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(fallback).await;
        hide_island_at(&app, gen);
    });
}

/// `"island.hidden"` 요청을 세대 CAS로 판정한다(매칭 시 증가된 새 세대 반환, 구세대 요청이면 `None`).
pub(crate) fn resolve_island_hidden_cas(gen_state: &AtomicU64, expected: Option<u64>) -> Option<u64> {
    if let Some(exp) = expected {
        match gen_state.compare_exchange(exp, exp + 1, Ordering::SeqCst, Ordering::SeqCst) {
            Ok(prev) => Some(prev + 1),
            Err(cur) => {
                log::debug!("island.hidden stale ignored: ui_gen={exp} current_gen={cur}");
                None
            }
        }
    } else {
        Some(gen_state.fetch_add(1, Ordering::SeqCst) + 1)
    }
}

pub(crate) fn hide_island_at<R: Runtime>(app: &AppHandle<R>, generation: u64) {
    let h = app.clone();
    let _ = app.run_on_main_thread(move || {
        let state = h.state::<IslandGen>();
        if state.0.load(Ordering::SeqCst) == generation {
            state.set_shown(false);
            if let Some(window) = h.get_webview_window(ISLAND) {
                hide_island(&window);
            }
        }
    });
}

pub(crate) fn hide_island<R: Runtime>(window: &tauri::WebviewWindow<R>) {
    island_hit::hidden(window);
    #[cfg(not(windows))]
    let _ = window.hide();
    #[cfg(windows)]
    if let Ok(hwnd) = window.hwnd() {
        ink_platform_windows::events::set_window_shown(hwnd.0 as isize, false);
    }
}

/// 우측 하단 캡처 프리뷰 카드 창(`ink-capture-toast`)의 물리 픽셀 배치(`work_area` 우측 하단 16px 여백 + 그림자 여백).
pub(crate) fn capture_toast_placement(monitor: &ink_domain::geometry::Monitor) -> PhysRect {
    let work = monitor.work;
    let px = |logical: f64| (logical * monitor.scale).round() as i32;
    let w = px(CAPTURE_TOAST_SIZE.0).min(monitor.bounds.w.max(1));
    let h = px(CAPTURE_TOAST_SIZE.1).min(monitor.bounds.h.max(1));
    let card_w = px(CAPTURE_TOAST_CARD_SIZE.0).min(work.w.max(1));
    let card_h = px(CAPTURE_TOAST_CARD_SIZE.1).min(work.h.max(1));
    let pad_x = px(CAPTURE_TOAST_PAD_X);
    let pad_top = px(CAPTURE_TOAST_PAD_TOP);
    let margin = px(CAPTURE_TOAST_MARGIN);
    let card_x = (work.right() - margin - card_w).max(work.x);
    let card_y = (work.bottom() - margin - card_h).max(work.y);
    PhysRect::new(card_x - pad_x, card_y - pad_top, w, h)
}

pub(crate) fn capture_toast_fallback_ms(duration: &str, morphed: bool) -> Option<u64> {
    if duration == "stay" {
        return None;
    }
    if duration == "off" {
        return Some(3_000);
    }
    if morphed {
        return Some(2_500 + 3_000);
    }
    let ui_ms = match duration {
        "3s" => 3_000,
        "5s" => 5_000,
        "10s" => 10_000,
        "15s" => 15_000,
        _ => 5_000,
    };
    Some(ui_ms + 3_000)
}

pub(crate) fn resolve_capture_toast_placement<R: Runtime>(_app: &AppHandle<R>, monitor_id: Option<u32>) -> Option<PhysRect> {
    #[cfg(windows)]
    {
        use ink_platform_windows::screen;
        let layout = screen::monitor_layout();
        monitor_id
            .and_then(|id| layout.monitors.iter().find(|m| m.id == id))
            .or_else(|| layout.nearest(screen::cursor_pos()))
            .map(capture_toast_placement)
    }
    #[cfg(target_os = "macos")]
    {
        let space = ink_platform_macos::space();
        let layout = space.layout();
        monitor_id
            .and_then(|id| layout.monitors.iter().find(|m| m.id == id))
            .or_else(|| layout.nearest(ink_platform_macos::display::cursor(&space)))
            .map(capture_toast_placement)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = monitor_id;
        let w = _app.get_webview_window(CAPTURE_TOAST)?;
        let m = _app
            .cursor_position()
            .ok()
            .and_then(|p| w.monitor_from_point(p.x, p.y).ok().flatten())
            .or_else(|| w.primary_monitor().ok().flatten())?;
        let wa = m.work_area();
        let work = PhysRect::new(wa.position.x, wa.position.y, wa.size.width as i32, wa.size.height as i32);
        let monitor = ink_domain::geometry::Monitor { id: 0, work, bounds: work, scale: m.scale_factor(), primary: false };
        Some(capture_toast_placement(&monitor))
    }
}

pub(crate) fn show_capture_toast<R: Runtime>(app: &AppHandle<R>, target: Option<PhysRect>, duration: &str, morphed: bool, toast_id: u64) {
    let st = app.state::<CaptureToastState>();
    st.active_id.store(toast_id, Ordering::SeqCst);
    st.shown.store(true, Ordering::Release);
    st.paused.store(false, Ordering::SeqCst);
    let gen = st.gen.fetch_add(1, Ordering::SeqCst) + 1;
    #[cfg(windows)]
    {
        overlay::defer(app, move |app| {
            if app.state::<CaptureToastState>().gen.load(Ordering::SeqCst) != gen {
                return;
            }
            if let Some(w) = app.get_webview_window(CAPTURE_TOAST) {
                chrome::apply_class_b(&w, true);
                if let Ok(h) = w.hwnd() {
                    ink_platform_windows::screen::show_island(h.0 as isize, target);
                    island_hit::shown(&w);
                }
            }
        });
    }
    #[cfg(not(windows))]
    {
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            if handle.state::<CaptureToastState>().gen.load(Ordering::SeqCst) == gen {
                if let Some(w) = handle.get_webview_window(CAPTURE_TOAST) {
                    place_island(&w, target);
                    island_hit::shown(&w);
                }
            }
        });
    }
    let Some(fallback_ms) = capture_toast_fallback_ms(duration, morphed) else {
        return;
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut active_ms = 0u64;
        while active_ms < fallback_ms {
            tokio::time::sleep(Duration::from_millis(250)).await;
            let Some(st) = app.try_state::<CaptureToastState>() else { return };
            if st.gen.load(Ordering::SeqCst) != gen {
                return;
            }
            if !st.paused.load(Ordering::SeqCst) {
                active_ms += 250;
            }
        }
        hide_capture_toast_at(&app, gen, Some(toast_id));
    });
}

pub(crate) fn hide_capture_toast_at<R: Runtime>(app: &AppHandle<R>, generation: u64, clear_id: Option<u64>) {
    let h = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(st) = h.try_state::<CaptureToastState>() {
            if st.gen.load(Ordering::SeqCst) == generation {
                st.shown.store(false, Ordering::Release);
                if let Some(window) = h.get_webview_window(CAPTURE_TOAST) {
                    let _ = window.set_focusable(false);
                    hide_island(&window);
                }
                if let Some(cid) = clear_id {
                    let _ = st.active_id.compare_exchange(cid, 0, Ordering::SeqCst, Ordering::SeqCst);
                    if let Some(ink) = h.try_state::<Ink>() {
                        ink.lock().clear_capture_toast(Some(cid));
                    }
                }
            }
        }
    });
}

#[cfg(not(windows))]
pub(crate) fn place_island<R: Runtime>(w: &tauri::WebviewWindow<R>, target: Option<PhysRect>) {
    if let Some(r) = target {
        #[cfg(target_os = "macos")]
        let placed = w.ns_window().is_ok_and(|ns| ink_platform_macos::window::place_rect(ns, &ink_platform_macos::space(), r));
        #[cfg(not(target_os = "macos"))]
        let placed = false;
        if !placed {
            let _ = w.set_position(PhysicalPosition::new(r.x, r.y));
            let _ = w.set_size(tauri::PhysicalSize::new(r.w as u32, r.h as u32));
        }
    }
    // 맥: 지금 Space(전체 화면 앱 포함)에 바로 올린다(Tauri show는 NSWindow 수준에서 중복 호출하지 않는다)
    #[cfg(target_os = "macos")]
    if let Ok(ns) = w.ns_window() {
        ink_platform_macos::window::order_front(ns);
        return;
    }
    let _ = w.show();
}
