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
use ink_domain::pin::{place_pin_toolbar, ToolbarPlacementInput, ToolbarSide};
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
    last_placement_bar_offset: (f64, f64),
    last_window_rect_logical: Option<LogicalRect>,
    last_card_rect_logical: Option<LogicalRect>,
    last_scale: f64,
    drag: Option<DragSession>,
    was_open_before_move: Option<u64>,
    blur_gen: Arc<AtomicU64>,
    move_gen: Arc<AtomicU64>,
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
        let scale = mon.scale.max(0.5);
        let phys = PhysRect::new(
            (mon.bounds.x as f64 + rect_l.x * scale).round() as i32,
            (mon.bounds.y as f64 + rect_l.y * scale).round() as i32,
            (rect_l.w * scale).round().max(1.0) as i32,
            (rect_l.h * scale).round().max(1.0) as i32,
        );
        if let Ok(hwnd) = win.hwnd() {
            ink_platform_windows::events::set_window_rect_atomic(hwnd.0 as isize, phys.x, phys.y, phys.w, phys.h, true);
            // 혼합 DPI 모니터 전환 후 실제 배율이 달라졌다면 2패스 보정
            let actual_scale = win.scale_factor().unwrap_or(scale).max(0.5);
            if (actual_scale - scale).abs() > 0.02 {
                let adj_w = (rect_l.w * actual_scale).round().max(1.0) as i32;
                let adj_h = (rect_l.h * actual_scale).round().max(1.0) as i32;
                ink_platform_windows::events::set_window_rect_atomic(hwnd.0 as isize, phys.x, phys.y, adj_w, adj_h, true);
            }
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
        g.last_placement_bar_offset = placement.bar_offset;
        g.last_window_rect_logical = Some(placement.window_rect);
        g.last_card_rect_logical = Some(card_rect_l);
        g.last_scale = mon.scale.max(0.5);

        let payload = serde_json::json!({
            "pinId": pin_id,
            "sessionSeq": g.session_seq,
            "mode": g.mode,
            "themeId": g.theme_id,
            "format": g.format,
            "canUndo": g.can_undo,
            "canRedo": g.can_redo,
            "hasSelection": g.has_selection,
            "closeSub": force_close_sub,
            "side": placement.side,
            "subDir": placement.sub_dir,
            "barOffset": { "x": placement.bar_offset.0, "y": placement.bar_offset.1 },
            "subOffset": placement.sub_offset.map(|(x, y)| serde_json::json!({ "x": x, "y": y })),
            "pad": TOOLBAR_PAD_PT,
        });
        let pstate = (g.session_seq, g.mode.clone(), g.focus_borrowed, g.sub_open);
        (placement, payload, pstate)
    };

    if let Some(evt) = emit_kind {
        let _ = app.emit_to(PIN_TOOLBAR, evt, event_payload);
    }
    place_toolbar_window(&win, &mon, placement.window_rect);
    emit_state_to_pin(app, pin_id, pin_state.0, true, &pin_state.1, pin_state.2, pin_state.3);
    true
}

/// 앱 시작 시 비모달 서식 도구막대 창(`ink-pinbar`)을 1회 프리워밍 생성한다.
pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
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

    apply_toolbar_focusable(app, false);
    hide_toolbar_window(app);
    let _ = app.emit_to(PIN_TOOLBAR, EVT_HIDE, serde_json::json!({ "sessionSeq": closed.2 }));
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
        if let (Some(win_r), Some(card_r)) = (g.last_window_rect_logical, g.last_card_rect_logical) {
            let bx = win_r.x + g.last_placement_bar_offset.0;
            let by = win_r.y + g.last_placement_bar_offset.1;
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
