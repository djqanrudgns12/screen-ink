//! 외부 비모달 플로팅 서식 팝업(`ink-pinbar`):
//! 텍스트 핀 블록 선택 시 / 헤더 [Aa] 클릭 시 노트 카드 **바깥쪽**(하단 1순위 캐스케이드)에 띄운다.
//!
//! - 창 이름은 `ink-pinbar`로 `pins::PREFIX`("ink-pin-")와 분리한다.
//! - 잠금 순서 엄수: `Ink → PinStore → PinToolbarStore` (이 모듈 안에서는 절대 역방향 잠금을 잡지 않는다).
//! - Windows: `WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE` + `WM_MOUSEACTIVATE => MA_NOACTIVATE`로
//!   일반 클릭 시 노트 창의 텍스트 선택과 포커스를 보호하고, `<input>` 편집 시에만 `focus_borrowed`를 허용한다.
//! - macOS: `TaoPanel(PANEL_NOKEY_TAG, Role::PinToolbar, PIN_TOOLBAR_LEVEL = 4)`.

use ink_domain::geometry::{LogicalRect, Monitor, MonitorLayout, PhysPoint, PhysRect};
use ink_domain::mode::Mode;
use ink_domain::pin::{place_pin_toolbar, ToolbarPlacement, ToolbarPlacementInput, ToolbarSide};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, Runtime, WebviewUrl, WindowEvent};

pub const PIN_TOOLBAR: &str = "ink-pinbar";

pub const EVT_OPEN: &str = "screen-ink://pin-toolbar-open";
pub const EVT_SYNC: &str = "screen-ink://pin-toolbar-sync";
pub const EVT_HIDE: &str = "screen-ink://pin-toolbar-hide";
pub const EVT_CMD: &str = "screen-ink://pin-toolbar-cmd";
pub const EVT_STATE: &str = "screen-ink://pin-toolbar-state";
pub const EVT_BOUNDS: &str = "screen-ink://pin-toolbar-bounds";

const DEFAULT_BAR_SIZE: (f64, f64) = (448.0, 38.0);
const TOOLBAR_GAP_PT: f64 = 10.0;
const TOOLBAR_PAD_PT: f64 = 24.0;
const TOOLBAR_SUB_GAP_PT: f64 = 6.0;
const BLUR_GRACE_MS: u64 = 60;
const MOVE_REATTACH_MS: u64 = 80;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PinToolbarOpenPayload {
    pub mode: String,
    #[serde(default)]
    pub anchor_rect: Option<LogicalRect>,
    #[serde(default)]
    pub theme_id: Option<String>,
    #[serde(default)]
    pub format: Option<Value>,
    #[serde(default)]
    pub can_undo: Option<bool>,
    #[serde(default)]
    pub can_redo: Option<bool>,
    #[serde(default)]
    pub has_selection: Option<bool>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PinToolbarSyncPayload {
    #[serde(default)]
    pub mode: Option<String>,
    #[serde(default)]
    pub anchor_rect: Option<LogicalRect>,
    #[serde(default)]
    pub theme_id: Option<String>,
    #[serde(default)]
    pub format: Option<Value>,
    #[serde(default)]
    pub can_undo: Option<bool>,
    #[serde(default)]
    pub can_redo: Option<bool>,
    #[serde(default)]
    pub has_selection: Option<bool>,
    #[serde(default)]
    pub close_sub: Option<bool>,
}

#[derive(Clone, Debug)]
struct DragSession {
    session_seq: u64,
    start_cursor_logical: (f64, f64),
    start_offset: (f64, f64),
    scale: f64,
    monitors: MonitorLayout,
}

#[derive(Default)]
struct ToolbarInner {
    active_pin_id: Option<u64>,
    mode: String,
    session_seq: u64,
    open: bool,
    focus_borrowed: bool,
    focus_grace_until: Option<Instant>,
    sub_open: bool,
    sub_size: Option<(f64, f64)>,
    bar_size: (f64, f64),
    anchor_local: Option<LogicalRect>,
    theme_id: String,
    format: Value,
    can_undo: bool,
    can_redo: bool,
    has_selection: bool,
    last_side: Option<ToolbarSide>,
    manual_offset: Option<(f64, f64)>,
    last_placement: Option<ToolbarPlacement>,
    last_card_rect_logical: Option<LogicalRect>,
    last_scale: f64,
    drag: Option<DragSession>,
    was_open_before_move: Option<u64>,
    blur_gen: Arc<AtomicU64>,
    move_gen: Arc<AtomicU64>,
}

impl ToolbarInner {
    fn payload(&self, force_close_sub: bool) -> Option<Value> {
        if !self.open {
            return None;
        }
        let pin_id = self.active_pin_id?;
        let placement = self.last_placement?;
        Some(serde_json::json!({
            "pinId": pin_id,
            "sessionSeq": self.session_seq,
            "mode": self.mode,
            "themeId": self.theme_id,
            "format": self.format,
            "canUndo": self.can_undo,
            "canRedo": self.can_redo,
            "hasSelection": self.has_selection,
            "closeSub": force_close_sub,
            "side": placement.side,
            "subDir": placement.sub_dir,
            "barOffset": { "x": placement.bar_offset.0, "y": placement.bar_offset.1 },
            "subOffset": placement.sub_offset.map(|(x, y)| serde_json::json!({ "x": x, "y": y })),
            "pad": TOOLBAR_PAD_PT,
        }))
    }
}

/// 외부 서식 도구막대(`ink-pinbar`) 상태 저장소(잠금 순서 최하위: `Ink → PinStore → PinToolbarStore`).
#[derive(Clone, Default)]
pub struct PinToolbarStore {
    inner: Arc<Mutex<ToolbarInner>>,
    open_flag: Arc<AtomicBool>,
}

impl PinToolbarStore {
    fn lock(&self) -> std::sync::MutexGuard<'_, ToolbarInner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn is_open(&self) -> bool {
        self.open_flag.load(Ordering::Acquire)
    }
}

fn current_mode_accepts_toolbar<R: Runtime>(app: &AppHandle<R>) -> bool {
    let mode = app
        .try_state::<crate::Ink>()
        .map_or(Mode::Idle, |ink| ink.lock().mode());
    matches!(mode, Mode::Idle | Mode::Recording { .. })
}

fn monitor_for_pin(layout: &MonitorLayout, pin_rect: PhysRect) -> Option<Monitor> {
    let center = PhysPoint {
        x: pin_rect.x + pin_rect.w / 2,
        y: pin_rect.y + pin_rect.h / 2,
    };
    layout
        .monitor_at(center)
        .or_else(|| layout.nearest(center))
        .or_else(|| layout.primary())
        .cloned()
}

fn cursor_logical_for_scale(scale: f64) -> (f64, f64) {
    #[cfg(target_os = "macos")]
    {
        let _ = scale;
        ink_platform_macos::display::cursor_pt()
    }
    #[cfg(windows)]
    {
        let p = ink_platform_windows::screen::cursor_pos();
        let s = scale.max(0.5);
        (p.x as f64 / s, p.y as f64 / s)
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = scale;
        (0.0, 0.0)
    }
}

fn pin_window_focused<R: Runtime>(app: &AppHandle<R>, pin_id: u64) -> bool {
    app.get_webview_window(&crate::pins::label(pin_id))
        .is_some_and(|w| w.is_focused().unwrap_or(false))
}

fn toolbar_window_focused<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.get_webview_window(PIN_TOOLBAR)
        .is_some_and(|w| w.is_focused().unwrap_or(false))
}

fn apply_toolbar_focusable<R: Runtime>(app: &AppHandle<R>, focusable: bool) {
    let Some(w) = app.get_webview_window(PIN_TOOLBAR) else {
        return;
    };
    #[cfg(windows)]
    {
        if let Ok(hwnd) = w.hwnd() {
            ink_platform_windows::events::set_pin_toolbar_noactivate(hwnd.0 as isize, !focusable);
        }
        if focusable {
            crate::overlay::focus_raw(&w);
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = w.set_focusable(focusable);
        if focusable {
            if let Ok(ns) = w.ns_window() {
                ink_platform_macos::window::order_front(ns);
                ink_platform_macos::window::make_key(ns);
                return;
            }
            let _ = w.set_focus();
        }
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = w.set_focusable(focusable);
        if focusable {
            let _ = w.set_focus();
        }
    }
}

#[cfg(any(windows, test))]
fn place_toolbar_windows_passes(
    mon: &Monitor,
    rect_l: LogicalRect,
    mut move_only: impl FnMut(i32, i32),
    mut set_rect: impl FnMut(i32, i32, i32, i32),
    mut read_scale: impl FnMut() -> Option<f64>,
    mut read_outer_size: impl FnMut() -> Option<(u32, u32)>,
) {
    let scale = mon.scale.max(0.5);
    let phys_x = (mon.bounds.x as f64 + rect_l.x * scale).round() as i32;
    let phys_y = (mon.bounds.y as f64 + rect_l.y * scale).round() as i32;
    // 1단계: 이전 크기 그대로 모니터 경계를 건너 WM_DPICHANGED가 새 크기를 다시 스케일링하지 않게 한다.
    move_only(phys_x, phys_y);

    // 2단계: 먼저 목표 모니터 배율 기준으로 물리 크기를 지정한다.
    // 창이 큰 모니터 쪽에 반쯤 걸려 있어도 목표 크기로 줄어들며 경계 안으로 들어오도록 한다.
    let want_w = (rect_l.w * scale).round().max(1.0) as i32;
    let want_h = (rect_l.h * scale).round().max(1.0) as i32;
    set_rect(phys_x, phys_y, want_w, want_h);

    // 3단계: OS가 물리 크기를 다시 조정했거나 실제 창 배율이 목표 배율과 다르면 최종 크기를 맞춘다.
    let after_scale = read_scale().unwrap_or(scale).max(0.5);
    let adj_w = (rect_l.w * after_scale).round().max(1.0) as i32;
    let adj_h = (rect_l.h * after_scale).round().max(1.0) as i32;
    let size_mismatch = read_outer_size().is_some_and(|(cur_w, cur_h)| {
        (cur_w as i32 - adj_w).abs() > 1 || (cur_h as i32 - adj_h).abs() > 1
    });
    if size_mismatch || (after_scale - scale).abs() > 0.02 {
        set_rect(phys_x, phys_y, adj_w, adj_h);
    }
}

fn place_toolbar_window<R: Runtime>(win: &tauri::WebviewWindow<R>, mon: &Monitor, rect_l: LogicalRect) {
    #[cfg(target_os = "macos")]
    {
        let _ = mon;
        let rf = ink_platform_macos::coords::RectF::new(rect_l.x, rect_l.y, rect_l.w, rect_l.h);
        if let Ok(ns) = win.ns_window() {
            ink_platform_macos::window::place_rect_logical(ns, rf);
            ink_platform_macos::window::order_front(ns);
        }
        crate::island_hit::shown(win);
    }
    #[cfg(windows)]
    {
        if let Ok(hwnd) = win.hwnd() {
            let h = hwnd.0 as isize;
            place_toolbar_windows_passes(
                mon,
                rect_l,
                |x, y| {
                    let _ = ink_platform_windows::events::move_window_nosize(h, x, y, true);
                },
                |x, y, w, h_px| {
                    let _ = ink_platform_windows::events::set_window_rect_atomic(h, x, y, w, h_px, true);
                },
                || win.scale_factor().ok(),
                || win.outer_size().ok().map(|s| (s.width, s.height)),
            );
        }
        let _ = crate::overlay::show_raw(win, true);
        crate::island_hit::shown(win);
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = mon;
        let scale = win.scale_factor().unwrap_or(1.0).max(0.5);
        let phys = PhysRect::new(
            (rect_l.x * scale).round() as i32,
            (rect_l.y * scale).round() as i32,
            (rect_l.w * scale).round().max(1.0) as i32,
            (rect_l.h * scale).round().max(1.0) as i32,
        );
        let _ = win.set_position(tauri::PhysicalPosition::new(phys.x, phys.y));
        let _ = win.set_size(tauri::PhysicalSize::new(phys.w as u32, phys.h as u32));
        let _ = win.show();
        crate::island_hit::shown(win);
    }
}

fn hide_toolbar_window<R: Runtime>(app: &AppHandle<R>) {
    let Some(w) = app.get_webview_window(PIN_TOOLBAR) else {
        return;
    };
    crate::island_hit::hidden(&w);
    #[cfg(target_os = "macos")]
    if let Ok(ns) = w.ns_window() {
        ink_platform_macos::window::order_out(ns);
        return;
    }
    let _ = crate::overlay::show_raw(&w, false);
}

fn emit_state_to_pin<R: Runtime>(
    app: &AppHandle<R>,
    pin_id: u64,
    session_seq: u64,
    open: bool,
    mode: &str,
    focus_borrowed: bool,
    sub_open: bool,
) {
    let label = crate::pins::label(pin_id);
    if app.get_webview_window(&label).is_some() {
        let _ = app.emit_to(
            label.as_str(),
            EVT_STATE,
            serde_json::json!({
                "pinId": pin_id,
                "sessionSeq": session_seq,
                "open": open,
                "mode": mode,
                "focusBorrowed": focus_borrowed,
                "subOpen": sub_open,
            }),
        );
    }
}

fn compute_and_place_for_pin<R: Runtime>(app: &AppHandle<R>, pin_id: u64, emit_kind: Option<&'static str>, force_close_sub: bool) -> bool {
    compute_and_place_for_pin_with_layout(app, pin_id, emit_kind, force_close_sub, None)
}

fn compute_and_place_for_pin_with_layout<R: Runtime>(
    app: &AppHandle<R>,
    pin_id: u64,
    emit_kind: Option<&'static str>,
    force_close_sub: bool,
    cached_layout: Option<&MonitorLayout>,
) -> bool {
    // 잠금 순서: PinStore(읽기 후 즉시 해제) → PinToolbarStore
    let pin_entry = app.state::<crate::pins::PinStore>().get(pin_id);
    let Some(entry) = pin_entry else {
        close(app, Some(pin_id));
        return false;
    };
    if !entry.visible {
        close(app, Some(pin_id));
        return false;
    }
    let owned_layout;
    let layout = match cached_layout {
        Some(l) => l,
        None => {
            owned_layout = crate::current_monitors();
            &owned_layout
        }
    };
    let Some(mon) = monitor_for_pin(layout, entry.rect) else {
        return false;
    };
    let Some(win) = app.get_webview_window(PIN_TOOLBAR) else {
        return false;
    };

    #[cfg(target_os = "macos")]
    let (card_rect_l, work_rect_l) = {
        let space = ink_platform_macos::space();
        let c = space.rect_to_points(entry.rect);
        let w = space.rect_to_points(mon.work);
        (
            LogicalRect { x: c.x, y: c.y, w: c.w, h: c.h },
            LogicalRect { x: w.x, y: w.y, w: w.w, h: w.h },
        )
    };
    #[cfg(not(target_os = "macos"))]
    let (card_rect_l, work_rect_l) = {
        let scale = mon.scale.max(0.5);
        (
            LogicalRect {
                x: (entry.rect.x - mon.bounds.x) as f64 / scale,
                y: (entry.rect.y - mon.bounds.y) as f64 / scale,
                w: entry.rect.w as f64 / scale,
                h: entry.rect.h as f64 / scale,
            },
            LogicalRect {
                x: (mon.work.x - mon.bounds.x) as f64 / scale,
                y: (mon.work.y - mon.bounds.y) as f64 / scale,
                w: mon.work.w as f64 / scale,
                h: mon.work.h as f64 / scale,
            },
        )
    };

    let (placement, event_payload, pin_state) = {
        let store = app.state::<PinToolbarStore>();
        let mut g = store.lock();
        if !g.open || g.active_pin_id != Some(pin_id) {
            return false;
        }
        let anchor_world = g.anchor_local.map(|a| LogicalRect {
            x: card_rect_l.x + a.x,
            y: card_rect_l.y + a.y,
            w: a.w,
            h: a.h,
        });
        let bar_size = if g.bar_size.0 >= 120.0 && g.bar_size.1 >= 28.0 {
            g.bar_size
        } else {
            DEFAULT_BAR_SIZE
        };
        let sub_size = if g.sub_open { g.sub_size } else { None };
        let placement = place_pin_toolbar(&ToolbarPlacementInput {
            card_rect: card_rect_l,
            anchor_rect: anchor_world,
            work_rect: work_rect_l,
            bar_size,
            sub_size,
            gap: TOOLBAR_GAP_PT,
            pad: TOOLBAR_PAD_PT,
            sub_gap: TOOLBAR_SUB_GAP_PT,
            preferred_side: g.last_side,
            manual_offset: g.manual_offset,
        });

        g.last_side = Some(placement.side);
        g.last_placement = Some(placement);
        g.last_card_rect_logical = Some(card_rect_l);
        g.last_scale = mon.scale.max(0.5);

        let payload = emit_kind.and_then(|_| g.payload(force_close_sub));
        let pstate = (g.session_seq, g.mode.clone(), g.focus_borrowed, g.sub_open);
        (placement, payload, pstate)
    };

    if let (Some(evt), Some(event_payload)) = (emit_kind, event_payload) {
        let _ = app.emit_to(PIN_TOOLBAR, evt, event_payload);
    }
    place_toolbar_window(&win, &mon, placement.window_rect);
    emit_state_to_pin(app, pin_id, pin_state.0, true, &pin_state.1, pin_state.2, pin_state.3);
    true
}

/// 비모달 서식 도구막대 창(`ink-pinbar`)을 처음 필요해질 때 1회 지연 생성한다.
pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<tauri::WebviewWindow<R>> {
    let builder = crate::app_window(app, PIN_TOOLBAR, WebviewUrl::App("index.html?view=pin-toolbar".into()))
        .title(crate::tr(app, "plugin.window.pinToolbar"))
        .inner_size(DEFAULT_BAR_SIZE.0 + TOOLBAR_PAD_PT * 2.0, DEFAULT_BAR_SIZE.1 + TOOLBAR_PAD_PT * 2.0)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focusable(false)
        .focused(false)
        .visible(false);
    #[cfg(target_os = "macos")]
    let builder = builder
        .tabbing_identifier(ink_platform_macos::window::PANEL_NOKEY_TAG)
        .accept_first_mouse(true);

    let win = builder.build()?;
    crate::chrome::apply_class_b(&win, true);
    crate::island_hit::install_for(&win, EVT_BOUNDS)?;
    crate::exclude_from_capture(app, PIN_TOOLBAR);

    #[cfg(target_os = "macos")]
    if let Ok(ns) = win.ns_window() {
        ink_platform_macos::window::configure(ns, ink_platform_macos::window::Role::PinToolbar);
    }

    #[cfg(windows)]
    {
        let _ = win.with_webview(|view| unsafe {
            if let Err(e) = view.controller().SetIsVisible(true) {
                log::warn!("ink-pinbar webview SetIsVisible failed: {e}");
            }
        });
        if let Ok(hwnd) = win.hwnd() {
            ink_platform_windows::events::apply_pin_toolbar_window(hwnd.0 as isize);
        }
    }

    let ev_app = app.clone();
    win.on_window_event(move |event| {
        if let WindowEvent::Focused(false) = event {
            let h = ev_app.clone();
            crate::overlay::defer(&ev_app, move |app| {
                let (should_unborrow, pin_id, seq) = {
                    let store = app.state::<PinToolbarStore>();
                    let mut g = store.lock();
                    if !g.open {
                        return;
                    }
                    let borrowed = g.focus_borrowed;
                    g.focus_borrowed = false;
                    (borrowed, g.active_pin_id, g.session_seq)
                };
                if should_unborrow {
                    apply_toolbar_focusable(app, false);
                    if let Some(pid) = pin_id {
                        let (mode, sub_open) = {
                            let st = app.state::<PinToolbarStore>();
                            let g = st.lock();
                            (g.mode.clone(), g.sub_open)
                        };
                        emit_state_to_pin(app, pid, seq, true, &mode, false, sub_open);
                    }
                }
                schedule_blur_close(&h, seq);
            });
        }
    });

    Ok(win)
}

/// 첫 핀이 열리거나 서식 툴바가 필요해질 때 메인 스레드(`Ink::lock()` 밖)에서 `ink-pinbar`를 보장한다.
pub(crate) fn ensure_window<R: Runtime>(app: &AppHandle<R>) -> Option<tauri::WebviewWindow<R>> {
    app.get_webview_window(PIN_TOOLBAR).or_else(|| {
        build(app)
            .map_err(|e| log::error!("pin toolbar window lazy build failed: {e}"))
            .ok()
    })
}

/// 미리 만든 창도 구독이 늦을 수 있다. 창을 다시 배치하거나 포커스를 건드리지 않는다.
pub(crate) fn replay_current<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let payload = app.state::<PinToolbarStore>().lock().payload(false);
    if let Some(payload) = payload {
        app.emit_to(PIN_TOOLBAR, EVT_OPEN, payload)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn schedule_blur_close<R: Runtime>(app: &AppHandle<R>, seq: u64) {
    let gen = {
        let store = app.state::<PinToolbarStore>();
        let g = store.lock();
        g.blur_gen.fetch_add(1, Ordering::SeqCst) + 1
    };
    let h = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(BLUR_GRACE_MS)).await;
        let main_h = h.clone();
        let _ = h.run_on_main_thread(move || {
            let (pin_id, still_same, focus_borrowed, in_grace) = {
                let store = main_h.state::<PinToolbarStore>();
                let g = store.lock();
                if g.blur_gen.load(Ordering::SeqCst) != gen {
                    return;
                }
                if !g.open || g.session_seq != seq {
                    return;
                }
                let in_grace = g.focus_grace_until.is_some_and(|t| Instant::now() < t);
                (g.active_pin_id, true, g.focus_borrowed, in_grace)
            };
            if !still_same || focus_borrowed || in_grace {
                return;
            }
            if toolbar_window_focused(&main_h) {
                return;
            }
            if let Some(pid) = pin_id {
                if pin_window_focused(&main_h, pid) {
                    return;
                }
            }
            close(&main_h, None);
        });
    });
}

pub fn open<R: Runtime>(app: &AppHandle<R>, pin_id: u64, payload: PinToolbarOpenPayload) -> u64 {
    if !current_mode_accepts_toolbar(app) {
        return 0;
    }
    if app.state::<crate::pins::PinStore>().get(pin_id).is_none() {
        return 0;
    }
    if ensure_window(app).is_none() {
        return 0;
    }

    let (prev_pin, seq) = {
        let store = app.state::<PinToolbarStore>();
        let mut g = store.lock();
        let prev = if g.open && g.active_pin_id != Some(pin_id) {
            g.active_pin_id
        } else {
            None
        };
        if g.active_pin_id != Some(pin_id) {
            g.manual_offset = None;
            g.last_side = None;
            g.sub_open = false;
            g.sub_size = None;
        }
        g.session_seq += 1;
        let seq = g.session_seq;
        g.active_pin_id = Some(pin_id);
        g.mode = if payload.mode == "card" { "card".into() } else { "selection".into() };
        g.open = true;
        g.last_placement = None;
        store.open_flag.store(true, Ordering::Release);
        g.focus_borrowed = false;
        g.focus_grace_until = Some(Instant::now() + Duration::from_millis(180));
        g.was_open_before_move = None;
        g.drag = None;
        g.anchor_local = payload.anchor_rect;
        if let Some(t) = payload.theme_id {
            g.theme_id = t;
        }
        if let Some(f) = payload.format {
            g.format = f;
        }
        if let Some(u) = payload.can_undo {
            g.can_undo = u;
        }
        if let Some(r) = payload.can_redo {
            g.can_redo = r;
        }
        if let Some(s) = payload.has_selection {
            g.has_selection = s;
        }
        if g.bar_size.0 <= 0.0 || g.bar_size.1 <= 0.0 {
            g.bar_size = DEFAULT_BAR_SIZE;
        }
        (prev, seq)
    };

    if let Some(old_pin) = prev_pin {
        emit_state_to_pin(app, old_pin, seq, false, "selection", false, false);
    }

    apply_toolbar_focusable(app, false);
    compute_and_place_for_pin(app, pin_id, Some(EVT_OPEN), false);
    seq
}

pub fn sync<R: Runtime>(app: &AppHandle<R>, pin_id: u64, payload: PinToolbarSyncPayload) {
    let close_sub = payload.close_sub == Some(true);
    let should_emit = {
        let store = app.state::<PinToolbarStore>();
        let mut g = store.lock();
        if !g.open || g.active_pin_id != Some(pin_id) {
            false
        } else {
            if let Some(m) = payload.mode {
                g.mode = if m == "card" { "card".into() } else { "selection".into() };
            }
            if payload.anchor_rect.is_some() {
                g.anchor_local = payload.anchor_rect;
            }
            if let Some(t) = payload.theme_id {
                g.theme_id = t;
            }
            if let Some(f) = payload.format {
                g.format = f;
            }
            if let Some(u) = payload.can_undo {
                g.can_undo = u;
            }
            if let Some(r) = payload.can_redo {
                g.can_redo = r;
            }
            if let Some(s) = payload.has_selection {
                g.has_selection = s;
            }
            if close_sub {
                g.sub_open = false;
                g.sub_size = None;
            }
            true
        }
    };
    if should_emit {
        compute_and_place_for_pin(app, pin_id, Some(EVT_SYNC), close_sub);
    }
}

pub fn close<R: Runtime>(app: &AppHandle<R>, only_if_pin: Option<u64>) {
    let closed = {
        let store = app.state::<PinToolbarStore>();
        let mut g = store.lock();
        if let Some(target) = only_if_pin {
            if g.active_pin_id != Some(target) {
                return;
            }
        }
        let was_open = g.open;
        let prev_pin = g.active_pin_id;
        let seq = g.session_seq;
        g.open = false;
        g.last_placement = None;
        store.open_flag.store(false, Ordering::Release);
        g.focus_borrowed = false;
        g.sub_open = false;
        g.sub_size = None;
        g.drag = None;
        g.was_open_before_move = None;
        g.blur_gen.fetch_add(1, Ordering::SeqCst);
        g.move_gen.fetch_add(1, Ordering::SeqCst);
        (was_open, prev_pin, seq)
    };

    if app.get_webview_window(PIN_TOOLBAR).is_some() {
        apply_toolbar_focusable(app, false);
        hide_toolbar_window(app);
        let _ = app.emit_to(PIN_TOOLBAR, EVT_HIDE, serde_json::json!({ "sessionSeq": closed.2 }));
    }
    if closed.0 {
        if let Some(pid) = closed.1 {
            emit_state_to_pin(app, pid, closed.2, false, "selection", false, false);
        }
    }
}

pub fn command<R: Runtime>(app: &AppHandle<R>, session_seq: u64, cmd: Value) -> Result<(), String> {
    let target_pin = {
        let store = app.state::<PinToolbarStore>();
        let g = store.lock();
        if !g.open || g.session_seq != session_seq {
            return Ok(());
        }
        g.active_pin_id
    };
    let Some(pin_id) = target_pin else {
        return Ok(());
    };
    let label = crate::pins::label(pin_id);
    if app.get_webview_window(&label).is_some() {
        app.emit_to(
            label.as_str(),
            EVT_CMD,
            serde_json::json!({
                "sessionSeq": session_seq,
                "pinId": pin_id,
                "cmd": cmd,
            }),
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn layout<R: Runtime>(
    app: &AppHandle<R>,
    session_seq: u64,
    bar_w: f64,
    bar_h: f64,
    sub_open: bool,
    sub_w: Option<f64>,
    sub_h: Option<f64>,
) {
    let pin_id = {
        let store = app.state::<PinToolbarStore>();
        let mut g = store.lock();
        if !g.open || g.session_seq != session_seq {
            return;
        }
        if bar_w.is_finite() && bar_w >= 120.0 && bar_h.is_finite() && bar_h >= 28.0 {
            g.bar_size = (bar_w.ceil(), bar_h.ceil());
        }
        g.sub_open = sub_open;
        g.sub_size = if sub_open {
            match (sub_w, sub_h) {
                (Some(w), Some(h)) if w.is_finite() && h.is_finite() && w > 20.0 && h > 20.0 => Some((w.ceil(), h.ceil())),
                _ => g.sub_size,
            }
        } else {
            None
        };
        g.active_pin_id
    };
    if let Some(pid) = pin_id {
        compute_and_place_for_pin(app, pid, Some(EVT_SYNC), false);
    }
}

pub fn set_focusable<R: Runtime>(app: &AppHandle<R>, session_seq: u64, focusable: bool) {
    let state_info = {
        let store = app.state::<PinToolbarStore>();
        let mut g = store.lock();
        if !g.open || g.session_seq != session_seq {
            return;
        }
        g.focus_borrowed = focusable;
        g.focus_grace_until = Some(Instant::now() + Duration::from_millis(160));
        (g.active_pin_id, g.mode.clone(), g.sub_open)
    };
    apply_toolbar_focusable(app, focusable);
    if !focusable {
        if let Some(pid) = state_info.0 {
            if let Some(pw) = app.get_webview_window(&crate::pins::label(pid)) {
                crate::overlay::focus_raw(&pw);
            }
        }
    }
    if let Some(pid) = state_info.0 {
        emit_state_to_pin(app, pid, session_seq, true, &state_info.1, focusable, state_info.2);
    }
}

pub fn drag_start<R: Runtime>(app: &AppHandle<R>, session_seq: u64, reset_to_auto: bool) {
    if reset_to_auto {
        let pin_id = {
            let store = app.state::<PinToolbarStore>();
            let mut g = store.lock();
            if !g.open || g.session_seq != session_seq {
                return;
            }
            g.manual_offset = None;
            g.drag = None;
            g.active_pin_id
        };
        if let Some(pid) = pin_id {
            compute_and_place_for_pin(app, pid, Some(EVT_SYNC), false);
        }
        return;
    }

    let monitors = crate::current_monitors();
    let store = app.state::<PinToolbarStore>();
    let mut g = store.lock();
    if !g.open || g.session_seq != session_seq {
        return;
    }
    let scale = g.last_scale.max(0.5);
    let cursor_l = cursor_logical_for_scale(scale);
    let current_offset = g.manual_offset.unwrap_or_else(|| {
        if let (Some(placement), Some(card_r)) = (g.last_placement, g.last_card_rect_logical) {
            let bx = placement.window_rect.x + placement.bar_offset.0;
            let by = placement.window_rect.y + placement.bar_offset.1;
            return (bx - card_r.x, by - card_r.y);
        }
        (0.0, g.last_card_rect_logical.map_or(160.0, |c| c.h) + TOOLBAR_GAP_PT)
    });
    g.drag = Some(DragSession {
        session_seq,
        start_cursor_logical: cursor_l,
        start_offset: current_offset,
        scale,
        monitors,
    });
}

pub fn drag_step<R: Runtime>(app: &AppHandle<R>, session_seq: u64) {
    let (pin_id, monitors) = {
        let store = app.state::<PinToolbarStore>();
        let mut g = store.lock();
        let Some((drag_seq, drag_scale, drag_start_cursor, drag_start_offset, monitors)) = g
            .drag
            .as_ref()
            .map(|d| (d.session_seq, d.scale, d.start_cursor_logical, d.start_offset, d.monitors.clone()))
        else {
            return;
        };
        if !g.open || drag_seq != session_seq {
            return;
        }
        let cur = cursor_logical_for_scale(drag_scale);
        let dx = cur.0 - drag_start_cursor.0;
        let dy = cur.1 - drag_start_cursor.1;
        g.manual_offset = Some((drag_start_offset.0 + dx, drag_start_offset.1 + dy));
        (g.active_pin_id, monitors)
    };
    if let Some(pid) = pin_id {
        compute_and_place_for_pin_with_layout(app, pid, None, false, Some(&monitors));
    }
}

pub fn drag_end<R: Runtime>(app: &AppHandle<R>, session_seq: u64) {
    let pin_id = {
        let store = app.state::<PinToolbarStore>();
        let mut g = store.lock();
        if g.drag.as_ref().is_some_and(|d| d.session_seq == session_seq) {
            g.drag = None;
        }
        if g.open && g.session_seq == session_seq {
            g.active_pin_id
        } else {
            None
        }
    };
    if let Some(pid) = pin_id {
        compute_and_place_for_pin(app, pid, Some(EVT_SYNC), false);
    }
}

pub fn on_pin_move_or_resize_start<R: Runtime>(app: &AppHandle<R>, pin_id: u64) {
    let store = app.state::<PinToolbarStore>();
    let mut g = store.lock();
    if g.open && g.active_pin_id == Some(pin_id) {
        g.was_open_before_move = Some(pin_id);
        g.move_gen.fetch_add(1, Ordering::SeqCst);
        drop(g);
        hide_toolbar_window(app);
    }
}

pub fn on_pin_moved<R: Runtime>(app: &AppHandle<R>, pin_id: u64) {
    let (should_schedule, gen) = {
        let store = app.state::<PinToolbarStore>();
        let mut g = store.lock();
        if !g.open || g.active_pin_id != Some(pin_id) {
            return;
        }
        g.was_open_before_move = Some(pin_id);
        let gen = g.move_gen.fetch_add(1, Ordering::SeqCst) + 1;
        (true, gen)
    };
    if !should_schedule {
        return;
    }
    hide_toolbar_window(app);
    let h = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(MOVE_REATTACH_MS)).await;
        let main_h = h.clone();
        let _ = h.run_on_main_thread(move || {
            let reopen = {
                let store = main_h.state::<PinToolbarStore>();
                let mut g = store.lock();
                if g.move_gen.load(Ordering::SeqCst) != gen {
                    return;
                }
                if g.open && g.active_pin_id == Some(pin_id) && g.was_open_before_move == Some(pin_id) {
                    g.was_open_before_move = None;
                    true
                } else {
                    false
                }
            };
            if reopen {
                compute_and_place_for_pin(&main_h, pin_id, Some(EVT_SYNC), false);
            }
        });
    });
}

pub fn on_pin_resize_end<R: Runtime>(app: &AppHandle<R>, pin_id: u64) {
    let reopen = {
        let store = app.state::<PinToolbarStore>();
        let mut g = store.lock();
        if g.open && g.active_pin_id == Some(pin_id) {
            g.was_open_before_move = None;
            g.move_gen.fetch_add(1, Ordering::SeqCst);
            true
        } else {
            false
        }
    };
    if reopen {
        compute_and_place_for_pin(app, pin_id, Some(EVT_SYNC), false);
    }
}

pub fn on_pin_blurred<R: Runtime>(app: &AppHandle<R>, pin_id: u64) {
    let seq = {
        let store = app.state::<PinToolbarStore>();
        let g = store.lock();
        if !g.open || g.active_pin_id != Some(pin_id) {
            return;
        }
        g.session_seq
    };
    schedule_blur_close(app, seq);
}

pub fn on_pin_closed<R: Runtime>(app: &AppHandle<R>, pin_id: u64) {
    close(app, Some(pin_id));
}

pub fn on_pins_hidden<R: Runtime>(app: &AppHandle<R>) {
    close(app, None);
}

pub fn on_mode_changed<R: Runtime>(app: &AppHandle<R>, mode: Mode) {
    if !matches!(mode, Mode::Idle | Mode::Recording { .. }) {
        close(app, None);
    }
}

pub fn on_pin_menu_opened<R: Runtime>(app: &AppHandle<R>, pin_id: u64) {
    close(app, Some(pin_id));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 늦게_준비된_툴바는_열린_핀의_최신_서식과_배치를_받는다() {
        use tauri::Listener;

        let app = tauri::test::mock_app();
        let store = PinToolbarStore::default();
        app.manage(store.clone());
        let toolbar = tauri::WebviewWindowBuilder::new(&app, PIN_TOOLBAR, Default::default())
            .build()
            .unwrap();
        let other = tauri::WebviewWindowBuilder::new(&app, crate::ISLAND, Default::default())
            .build()
            .unwrap();
        {
            let mut g = store.lock();
            g.open = true;
            g.session_seq = 3;
            g.active_pin_id = Some(7);
            g.format = serde_json::json!({ "fontSize": 27 });
            g.last_placement = Some(ToolbarPlacement {
                window_rect: LogicalRect {
                    x: 20.0,
                    y: 30.0,
                    w: 500.0,
                    h: 82.0,
                },
                bar_offset: (24.0, 24.0),
                sub_offset: None,
                side: ToolbarSide::Below,
                sub_dir: ink_domain::pin::SubPopoverDir::Down,
            });
        }
        let (tx, rx) = std::sync::mpsc::channel();
        toolbar.listen(EVT_OPEN, move |e| tx.send(e.payload().to_owned()).unwrap());
        let ready = |window| {
            tauri::async_runtime::block_on(crate::commands::window_content_ready(
                window,
                app.handle().clone(),
            ))
        };
        assert!(ready(other).is_err());
        assert!(rx.try_recv().is_err());
        ready(toolbar.clone()).unwrap();
        let payload: Value = serde_json::from_str(&rx.try_recv().unwrap()).unwrap();
        assert_eq!(payload["sessionSeq"], 3);
        assert_eq!(payload["pinId"], 7);
        assert_eq!(payload["format"]["fontSize"], 27);
        assert_eq!(payload["barOffset"]["x"], 24.0);
        store.lock().open = false;
        ready(toolbar).unwrap();
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn 혼합_dpi_전환시_서식_막대는_먼저_이동한_뒤_실제_물리_크기를_일치시킨다() {
        // 왼쪽 모니터: 150% (0..1920), 오른쪽 모니터: 100% (1920..3840)
        let mon_100 = Monitor {
            id: 1,
            bounds: PhysRect::new(1920, 0, 1920, 1080),
            work: PhysRect::new(1920, 0, 1920, 1040),
            scale: 1.0,
            primary: false,
        };
        let mon_150 = Monitor {
            id: 0,
            bounds: PhysRect::new(0, 0, 1920, 1080),
            work: PhysRect::new(0, 0, 1920, 1040),
            scale: 1.5,
            primary: true,
        };
        let rect_l = LogicalRect { x: 100.0, y: 200.0, w: 496.0, h: 86.0 };

        // 150% -> 100% 전환 시, 크기까지 한 번에 옮기면 WM_DPICHANGED가 새 물리 크기를
        // (1.0 / 1.5)로 다시 축소하는 OS 동작을 모사한다.
        struct FakeWin {
            x: i32,
            scale: f64,
            w: i32,
            h: i32,
        }
        impl FakeWin {
            fn move_only(&mut self, nx: i32) {
                let prev_scale = self.scale;
                let next_scale = if nx >= 1920 { 1.0 } else { 1.5 };
                self.x = nx;
                if (next_scale - prev_scale).abs() > 0.01 {
                    self.w = ((self.w as f64) * next_scale / prev_scale).round() as i32;
                    self.h = ((self.h as f64) * next_scale / prev_scale).round() as i32;
                    self.scale = next_scale;
                }
            }
            fn set_rect(&mut self, nx: i32, nw: i32, nh: i32) {
                let prev_scale = self.scale;
                let next_scale = if nx >= 1920 { 1.0 } else { 1.5 };
                self.x = nx;
                if (next_scale - prev_scale).abs() > 0.01 {
                    // 모니터 경계를 크기 지정과 동시에 넘기면 WM_DPICHANGED가 방금 넘긴 크기에 재적용된다.
                    self.w = ((nw as f64) * next_scale / prev_scale).round() as i32;
                    self.h = ((nh as f64) * next_scale / prev_scale).round() as i32;
                    self.scale = next_scale;
                } else {
                    self.w = nw;
                    self.h = nh;
                }
            }
        }

        // 150% -> 100%
        let win_a = std::cell::RefCell::new(FakeWin {
            x: 100,
            scale: 1.5,
            w: (rect_l.w * 1.5).round() as i32,
            h: (rect_l.h * 1.5).round() as i32,
        });
        place_toolbar_windows_passes(
            &mon_100,
            rect_l,
            |x, _y| win_a.borrow_mut().move_only(x),
            |x, _y, w, h| win_a.borrow_mut().set_rect(x, w, h),
            || Some(win_a.borrow().scale),
            || {
                let g = win_a.borrow();
                Some((g.w as u32, g.h as u32))
            },
        );
        assert_eq!((win_a.borrow().w, win_a.borrow().h), (496, 86));

        // 100% -> 150%
        let win_b = std::cell::RefCell::new(FakeWin {
            x: 2020,
            scale: 1.0,
            w: 496,
            h: 86,
        });
        place_toolbar_windows_passes(
            &mon_150,
            rect_l,
            |x, _y| win_b.borrow_mut().move_only(x),
            |x, _y, w, h| win_b.borrow_mut().set_rect(x, w, h),
            || Some(win_b.borrow().scale),
            || {
                let g = win_b.borrow();
                Some((g.w as u32, g.h as u32))
            },
        );
        assert_eq!((win_b.borrow().w, win_b.borrow().h), (744, 129));
    }

    #[test]
    fn 혼합_dpi_경계_근접_이동시_모니터_겹침과반에_속지_않고_목표_크기를_맞춘다() {
        // 좌측 음수 원점 100% (-1920..0), 우측 주 모니터 200% (0..3840)
        let mon_100_neg = Monitor {
            id: 1,
            bounds: PhysRect::new(-1920, 0, 1920, 1080),
            work: PhysRect::new(-1920, 0, 1920, 1040),
            scale: 1.0,
            primary: false,
        };
        let mon_200 = Monitor {
            id: 0,
            bounds: PhysRect::new(0, 0, 3840, 2160),
            work: PhysRect::new(0, 0, 3840, 2080),
            scale: 2.0,
            primary: true,
        };
        let rect_l = LogicalRect {
            x: 1425.0,
            y: 200.0,
            w: 496.0,
            h: 86.0,
        };

        // 창이 두 화면에 걸치면 더 많이 겹친 화면의 배율이 돌아온다.
        // 이전 폭 992로 -495에 옮긴 순간에는 여전히 오른쪽 화면의 배율이 200%다.
        let x = std::cell::Cell::new(100);
        let size = std::cell::Cell::new((992, 172));
        place_toolbar_windows_passes(
            &mon_100_neg,
            rect_l,
            |left, _| x.set(left),
            |left, _, w, h| {
                x.set(left);
                size.set((w, h));
            },
            || {
                let width = size.get().0;
                let overlap = |m: &Monitor| {
                    ((x.get() + width).min(m.bounds.right()) - x.get().max(m.bounds.x)).max(0)
                };
                Some(if overlap(&mon_200) > overlap(&mon_100_neg) {
                    mon_200.scale
                } else {
                    mon_100_neg.scale
                })
            },
            || Some((size.get().0 as u32, size.get().1 as u32)),
        );
        assert_eq!((x.get(), size.get()), (-495, (496, 86)));

        for (scale, expected) in [(1.25, (620, 108)), (1.5, (744, 129))] {
            let monitor = Monitor {
                scale,
                ..mon_100_neg.clone()
            };
            place_toolbar_windows_passes(
                &monitor,
                rect_l,
                |_, _| {},
                |_, _, w, h| size.set((w, h)),
                || Some(scale),
                || Some((size.get().0 as u32, size.get().1 as u32)),
            );
            assert_eq!(size.get(), expected);
        }
    }
}
