//! 녹화 범위 표시 창(단계 6.4, 04 S11): 네 귀 빨간 꺾쇠 + 바깥 22% 어둡게(`SelectionFrame state="recording"`).
//!
//! - 서비스 잠금 밖에서 필요할 때 창을 만들고, 각 창이 구독을 마치면 마지막 배치를 다시 보낸다.
//! - 클릭 통과·포커스 없음·`WDA_EXCLUDEFROMCAPTURE`(영상에 안 찍힘, R-REC-2). 녹화하는 모니터 전체를 덮고,
//!   범위는 그 창 안 논리 px로 `screen-ink://recframe` 이벤트에 실어 보낸다(UI는 좌표를 바꾸지 않는다, R-DPI-1).
//! - 창 추적 녹화(단계 6.4): 대상 창이 움직이거나 크기가 바뀌면 녹화기의 자리 변화 알림으로 꺾쇠 창을 옮기고,
//!   최소화·다른 Space로 숨으면 꺾쇠를 숨긴다.

use ink_domain::geometry::PhysRect;
use std::sync::Mutex;
#[cfg(not(target_os = "macos"))]
use tauri::{PhysicalPosition, PhysicalSize};
use tauri::{AppHandle, Emitter, Manager, Runtime, WebviewUrl};

pub const REC_FRAME: &str = "ink-rec-frame";
const REC_FRAME_PREFIX: &str = "ink-rec-frame-";
const EVT_REC_FRAME: &str = "screen-ink://recframe";

pub(crate) fn is_rec_frame_label(label: &str) -> bool {
    label == REC_FRAME || label.starts_with(REC_FRAME_PREFIX)
}

#[cfg(target_os = "macos")]
fn slot_label(index: usize) -> String {
    if index == 0 {
        REC_FRAME.to_string()
    } else {
        format!("{REC_FRAME_PREFIX}{index}")
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Shown {
    rect: PhysRect,
    #[cfg(target_os = "macos")]
    tracking: bool,
    #[cfg(target_os = "macos")]
    slot_count: usize,
    #[cfg(windows)]
    bounds: PhysRect,
    #[cfg(windows)]
    tracking: bool,
}

/// 지금 보이는 범위와 모니터(같으면 다시 하지 않는다).
static SHOWN: Mutex<Option<Shown>> = Mutex::new(None);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SyncAction {
    Set(Option<PhysRect>),
    Keep,
}

pub(crate) fn sync_action(active: bool, target: Option<&str>, rect: Option<PhysRect>) -> SyncAction {
    if !active {
        SyncAction::Set(None)
    } else if target == Some("window") {
        SyncAction::Keep
    } else {
        SyncAction::Set(rect)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub(crate) struct FrameEdges {
    pub(crate) top: bool,
    pub(crate) right: bool,
    pub(crate) bottom: bool,
    pub(crate) left: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub(crate) struct FrameCorners {
    pub(crate) tl: bool,
    pub(crate) tr: bool,
    pub(crate) bl: bool,
    pub(crate) br: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct FramePlace {
    /// 창 안 논리 px
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    aligned: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    edges: Option<FrameEdges>,
    #[serde(skip_serializing_if = "Option::is_none")]
    corners: Option<FrameCorners>,
    #[serde(skip_serializing_if = "Option::is_none")]
    global_width: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    global_height: Option<f64>,
}

#[cfg(any(target_os = "macos", test))]
type ScreenSliceInput = (u32, PhysRect, (f64, f64, f64, f64));

#[cfg(any(target_os = "macos", test))]
fn compute_monitor_slices(
    win_pt: (f64, f64, f64, f64),
    screens: &[ScreenSliceInput],
    aligned: bool,
) -> Vec<(u32, PhysRect, FramePlace)> {
    const EDGE_EPS: f64 = 0.5;
    let (wx, wy, ww, wh) = win_pt;
    if ww <= 0.0 || wh <= 0.0 {
        return Vec::new();
    }
    let wr = wx + ww;
    let wb = wy + wh;
    let mut out = Vec::new();
    for &(id, phys, (sx, sy, sw, sh)) in screens {
        let ix0 = wx.max(sx);
        let iy0 = wy.max(sy);
        let ix1 = wr.min(sx + sw);
        let iy1 = wb.min(sy + sh);
        if ix1 <= ix0 + 0.25 || iy1 <= iy0 + 0.25 {
            continue;
        }
        let top = (iy0 - wy).abs() < EDGE_EPS;
        let bottom = (iy1 - wb).abs() < EDGE_EPS;
        let left = (ix0 - wx).abs() < EDGE_EPS;
        let right = (ix1 - wr).abs() < EDGE_EPS;
        out.push((
            id,
            phys,
            FramePlace {
                x: ix0 - sx,
                y: iy0 - sy,
                width: ix1 - ix0,
                height: iy1 - iy0,
                aligned,
                edges: Some(FrameEdges { top, right, bottom, left }),
                corners: Some(FrameCorners {
                    tl: top && left,
                    tr: top && right,
                    bl: bottom && left,
                    br: bottom && right,
                }),
                global_width: Some(ww),
                global_height: Some(wh),
            },
        ));
    }
    out
}

fn build_rec_window<R: Runtime>(app: &AppHandle<R>, label: &str) -> tauri::Result<tauri::WebviewWindow<R>> {
    let rf_builder = crate::app_window(app, label, WebviewUrl::App("index.html?view=recframe".into()))
        .title(crate::tr(app, "plugin.window.recFrame"))
        .inner_size(320.0, 200.0)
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
    let rf_builder = rf_builder.tabbing_identifier(ink_platform_macos::window::PANEL_NOKEY_TAG);
    let w = rf_builder.build()?;
    // 아래 앱을 그대로 쓸 수 있게(판서·클릭은 녹화 대상 앱으로)
    let _ = w.set_ignore_cursor_events(true);
    crate::chrome::apply_class_b(&w, true);
    crate::setup::exclude_from_capture(app, label);
    // 맥: 활성화하지 않는 패널 · 모든 Space · 메뉴 막대 위(그림자 없음 Role::RecordFrame)
    #[cfg(target_os = "macos")]
    if let Ok(ns) = w.ns_window() {
        ink_platform_macos::window::configure(ns, ink_platform_macos::window::Role::RecordFrame);
    }
    Ok(w)
}

/// 같은 영역의 갱신은 생략되므로 새 구독자에게는 SHOWN 판정과 무관하게 해당 슬롯을 전달한다.
pub(crate) fn replay_current<R: Runtime>(app: &AppHandle<R>, label: &str) -> Result<(), String> {
    let place = LAST_PLACES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .and_then(|m| m.get(label).copied());
    if let Some(place) = place {
        app.emit_to(label, EVT_REC_FRAME, place)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

static LAST_PLACES: Mutex<Option<std::collections::HashMap<String, FramePlace>>> = Mutex::new(None);

fn store_and_emit_place<R: Runtime>(app: &AppHandle<R>, label: &str, place: FramePlace) {
    LAST_PLACES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get_or_insert_with(std::collections::HashMap::new)
        .insert(label.to_string(), place);
    let _ = app.emit_to(label, EVT_REC_FRAME, place);
}

fn clear_stored_places() {
    if let Some(map) = LAST_PLACES.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
        map.clear();
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn ensure_windows<R: Runtime>(app: &AppHandle<R>) {
    // 녹화 테두리가 실제로 켜져 있을 때만 모니터 변경에 맞춰 부족한 슬롯을 보충한다.
    if SHOWN.lock().unwrap_or_else(|e| e.into_inner()).is_none() {
        return;
    }
    let count = ink_platform_macos::space().screens.len().max(1);
    crate::overlay::defer(app, move |app| {
        if SHOWN.lock().unwrap_or_else(|e| e.into_inner()).is_none() {
            return;
        }
        for idx in 0..count {
            let label = slot_label(idx);
            if app.get_webview_window(&label).is_none() {
                if let Err(e) = build_rec_window(app, &label) {
                    log::warn!("rec frame ensure {label} failed: {e}");
                }
            }
        }
    });
}

/// 상태가 바뀔 때마다(`Notifier::state`): 녹화 중이면 그 모니터를 덮고 범위를 알린다, 아니면 숨긴다.
/// 창 추적(`window`) 중에는 상태 틱마다 덮지 않고 `Notifier::record_frame` → `set_rect`만 따른다.
pub fn sync<R: Runtime>(app: &AppHandle<R>, rec: &ink_app::state::Recording) {
    if let SyncAction::Set(want) = sync_action(rec.active, rec.target, rec.rect) {
        #[cfg(windows)]
        queue_windows_rect(app, want.map(|r| (r, false)));
        #[cfg(target_os = "macos")]
        queue_macos_rect(app, want.map(|r| (r, false)));
        #[cfg(all(not(windows), not(target_os = "macos")))]
        set_rect(app, want);
    }
}

/// 녹화 꺾쇠 창의 범위·보임 상태를 맞춘다(`None` = 숨김).
pub fn set_rect<R: Runtime>(app: &AppHandle<R>, want: Option<PhysRect>) {
    #[cfg(windows)]
    queue_windows_rect(app, want.map(|r| (r, true)));
    #[cfg(target_os = "macos")]
    queue_macos_rect(app, want.map(|r| (r, true)));
    #[cfg(all(not(windows), not(target_os = "macos")))]
    apply_rect(app, want);
}

#[cfg(windows)]
fn queue_windows_rect<R: Runtime>(app: &AppHandle<R>, want: Option<(PhysRect, bool)>) {
    struct Request {
        frame: Option<(PhysRect, bool)>,
        queued: bool,
    }
    static REQUEST: Mutex<Request> = Mutex::new(Request { frame: None, queued: false });
    let mut request = REQUEST.lock().unwrap_or_else(|e| e.into_inner());
    let previous = std::mem::replace(&mut request.frame, want);
    if request.queued || (previous == want && SHOWN.lock().unwrap_or_else(|e| e.into_inner()).map(|s| (s.rect, s.tracking)) == want) {
        return;
    }
    request.queued = true;
    drop(request);
    // 서비스 잠금을 놓고 창을 옮긴다. 그사이 새 요청이 오면 마지막 요청만 반영한다.
    crate::overlay::defer(app, |app| {
        let frame = {
            let mut request = REQUEST.lock().unwrap_or_else(|e| e.into_inner());
            request.queued = false;
            request.frame
        };
        apply_windows_rect(app, frame);
    });
}

#[cfg(windows)]
fn apply_windows_rect<R: Runtime>(app: &AppHandle<R>, frame: Option<(PhysRect, bool)>) {
    let prev = *SHOWN.lock().unwrap_or_else(|e| e.into_inner());
    let Some((rect, tracking)) = frame else {
        clear_stored_places();
        if let Some(w) = app.get_webview_window(REC_FRAME) {
            if let Ok(hwnd) = w.hwnd() {
                ink_platform_windows::events::set_window_shown(hwnd.0 as isize, false);
            }
        }
        *SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = None;
        return;
    };
    let (w, cold_built) = match app.get_webview_window(REC_FRAME) {
        Some(existing) => (existing, false),
        None => match build_rec_window(app, REC_FRAME) {
            Ok(built) => (built, true),
            Err(e) => {
                log::warn!("rec frame lazy build failed: {e}");
                return;
            }
        },
    };
    let Ok(hwnd) = w.hwnd() else { return };
    let next = (|| {
        let bounds = if tracking {
            // 두 모니터에 걸친 창도 양쪽 꺾쇠가 보이도록 겹치는 모니터를 함께 덮는다.
            ink_platform_windows::screen::monitor_layout().monitors.into_iter()
                .map(|m| m.bounds)
                .filter(|b| b.intersect(&rect).is_some())
                .reduce(|a, b| a.union(&b))?
        } else {
            let m = w.monitor_from_point((rect.x + rect.w / 2) as f64, (rect.y + rect.h / 2) as f64).ok().flatten()?;
            PhysRect::new(m.position().x, m.position().y, m.size().width as i32, m.size().height as i32)
        };
        Some(Shown { rect, bounds, tracking })
    })();
    if next == prev && !cold_built {
        return;
    }
    let Some(Shown { rect, bounds, tracking }) = next else {
        clear_stored_places();
        ink_platform_windows::events::set_window_shown(hwnd.0 as isize, false);
        *SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = None;
        return;
    };
    if prev.map(|s| s.bounds) != Some(bounds) {
        let _ = w.set_position(PhysicalPosition::new(bounds.x, bounds.y));
        let _ = w.set_size(PhysicalSize::new(bounds.w as u32, bounds.h as u32));
    }
    // 두 모니터에 걸쳐도 좌표는 웹뷰 창 한 개의 물리 원점과 실제 배율로 바꾼다.
    let Ok(pos) = w.inner_position() else { return };
    let Ok(scale) = w.scale_factor() else { return };
    let place = FramePlace {
        x: (rect.x - pos.x) as f64 / scale,
        y: (rect.y - pos.y) as f64 / scale,
        width: rect.w as f64 / scale,
        height: rect.h as f64 / scale,
        aligned: tracking,
        edges: None,
        corners: None,
        global_width: None,
        global_height: None,
    };
    store_and_emit_place(app, REC_FRAME, place);
    if prev.is_none() {
        crate::chrome::apply_class_b(&w, true);
    }
    if prev.is_some() || ink_platform_windows::events::set_window_shown(hwnd.0 as isize, true) {
        *SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = next;
    }
}

#[cfg(target_os = "macos")]
fn queue_macos_rect<R: Runtime>(app: &AppHandle<R>, want: Option<(PhysRect, bool)>) {
    struct Request {
        frame: Option<(PhysRect, bool)>,
        queued: bool,
    }
    static REQUEST: Mutex<Request> = Mutex::new(Request { frame: None, queued: false });
    let mut request = REQUEST.lock().unwrap_or_else(|e| e.into_inner());
    let previous = std::mem::replace(&mut request.frame, want);
    if request.queued
        || (previous == want
            && SHOWN
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .as_ref()
                .map(|s| (s.rect, s.tracking))
                == want)
    {
        return;
    }
    request.queued = true;
    drop(request);
    crate::overlay::defer(app, |app| {
        let frame = {
            let mut request = REQUEST.lock().unwrap_or_else(|e| e.into_inner());
            request.queued = false;
            request.frame
        };
        apply_macos_rect(app, frame);
    });
}

#[cfg(target_os = "macos")]
fn hide_macos_slots_from<R: Runtime>(app: &AppHandle<R>, start_idx: usize, max_slots: usize) {
    for idx in start_idx..max_slots {
        let label = slot_label(idx);
        if let Some(meta) = LAST_PLACES.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            meta.remove(&label);
        }
        if let Some(w) = app.get_webview_window(&label) {
            if let Ok(ns) = w.ns_window() {
                ink_platform_macos::window::order_out(ns);
            }
        }
    }
}

#[cfg(target_os = "macos")]
fn apply_macos_rect<R: Runtime>(app: &AppHandle<R>, frame: Option<(PhysRect, bool)>) {
    let prev = *SHOWN.lock().unwrap_or_else(|e| e.into_inner());
    let Some((rect, tracking)) = frame else {
        clear_stored_places();
        if let Some(prev_shown) = prev {
            hide_macos_slots_from(app, 0, prev_shown.slot_count.max(1));
            *SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = None;
        } else {
            hide_macos_slots_from(app, 0, 1);
        }
        return;
    };
    if prev.as_ref().is_some_and(|s| s.rect == rect && s.tracking == tracking) {
        return;
    }
    let space = ink_platform_macos::space();
    let pt = space.rect_to_points(rect);
    let screens: Vec<_> = space
        .screens
        .iter()
        .map(|s| (s.id, s.phys, (s.pt.x, s.pt.y, s.pt.w, s.pt.h)))
        .collect();
    let slices = compute_monitor_slices((pt.x, pt.y, pt.w, pt.h), &screens, tracking);
    if slices.is_empty() {
        clear_stored_places();
        let prev_slots = prev.as_ref().map_or(1, |s| s.slot_count.max(1));
        hide_macos_slots_from(app, 0, prev_slots);
        *SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = None;
        return;
    }

    let mut active_slots = 0usize;
    for (idx, (_, mon_bounds, place)) in slices.iter().enumerate() {
        let label = slot_label(idx);
        let win = match app.get_webview_window(&label) {
            Some(w) => w,
            None => match build_rec_window(app, &label) {
                Ok(w) => w,
                Err(e) => {
                    log::warn!("rec frame slot {label} lazy build failed: {e}");
                    continue;
                }
            },
        };
        if let Ok(ns) = win.ns_window() {
            if ink_platform_macos::window::place(ns, &space, *mon_bounds) {
                store_and_emit_place(app, &label, *place);
                ink_platform_macos::window::order_front(ns);
                active_slots = active_slots.max(idx + 1);
            }
        }
    }
    let prev_slots = prev.as_ref().map_or(1, |s| s.slot_count);
    if prev_slots > active_slots {
        hide_macos_slots_from(app, active_slots, prev_slots);
    }
    *SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = Some(Shown {
        rect,
        tracking,
        slot_count: active_slots,
    });
}

#[cfg(all(not(windows), not(target_os = "macos")))]
fn apply_rect<R: Runtime>(app: &AppHandle<R>, want: Option<PhysRect>) {
    {
        let mut shown = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
        if shown.as_ref().map(|s| s.rect) == want {
            return;
        }
        if want.is_none() {
            *shown = None;
        }
    }
    let Some(r) = want else {
        clear_stored_places();
        if let Some(w) = app.get_webview_window(REC_FRAME) {
            let _ = w.hide();
        }
        return;
    };
    let handle = app.clone();
    crate::overlay::defer(app, move |app| {
        let w = match app.get_webview_window(REC_FRAME) {
            Some(existing) => existing,
            None => match build_rec_window(app, REC_FRAME) {
                Ok(built) => built,
                Err(e) => {
                    log::warn!("rec frame lazy build failed: {e}");
                    return;
                }
            },
        };
        let (cx, cy) = ((r.x + r.w / 2) as f64, (r.y + r.h / 2) as f64);
        let Some(m) = w.monitor_from_point(cx, cy).ok().flatten().or_else(|| w.primary_monitor().ok().flatten()) else { return };
        *SHOWN.lock().unwrap_or_else(|e| e.into_inner()) = Some(Shown { rect: r });
        let (pos, size, scale) = (*m.position(), *m.size(), m.scale_factor().max(0.5));
        let _ = w.set_position(PhysicalPosition::new(pos.x, pos.y));
        let _ = w.set_size(PhysicalSize::new(size.width, size.height));
        let place = FramePlace {
            x: (r.x - pos.x) as f64 / scale,
            y: (r.y - pos.y) as f64 / scale,
            width: r.w as f64 / scale,
            height: r.h as f64 / scale,
            aligned: false,
            edges: None,
            corners: None,
            global_width: None,
            global_height: None,
        };
        store_and_emit_place(&handle, REC_FRAME, place);
        let _ = w.show();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 늦게_준비된_녹화_창에만_마지막_위치를_보내고_종료_뒤에는_보내지_않는다() {
        use tauri::Listener;

        let app = tauri::test::mock_app();
        let label = "ink-rec-frame-2";
        let slot = tauri::WebviewWindowBuilder::new(&app, label, Default::default())
            .build()
            .unwrap();
        let other = tauri::WebviewWindowBuilder::new(&app, REC_FRAME, Default::default())
            .build()
            .unwrap();
        let place = FramePlace {
            x: 20.0,
            y: 40.0,
            width: 600.0,
            height: 300.0,
            aligned: true,
            edges: None,
            corners: None,
            global_width: None,
            global_height: None,
        };
        store_and_emit_place(app.handle(), REC_FRAME, place);
        let moved = FramePlace { x: 80.0, ..place };
        store_and_emit_place(app.handle(), label, moved);
        let (tx, rx) = std::sync::mpsc::channel();
        slot.listen(EVT_REC_FRAME, move |e| {
            tx.send(e.payload().to_owned()).unwrap()
        });
        let (other_tx, other_rx) = std::sync::mpsc::channel();
        other.listen(EVT_REC_FRAME, move |_| other_tx.send(()).unwrap());

        tauri::async_runtime::block_on(crate::commands::window_content_ready(
            slot.clone(),
            app.handle().clone(),
        ))
        .unwrap();
        assert_eq!(
            rx.try_recv().unwrap(),
            serde_json::to_string(&moved).unwrap()
        );
        assert!(other_rx.try_recv().is_err());
        clear_stored_places();
        tauri::async_runtime::block_on(crate::commands::window_content_ready(
            slot.clone(),
            app.handle().clone(),
        ))
        .unwrap();
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn 창_추적과_일반_녹화의_상태_동기화_판정() {
        let r = PhysRect::new(10, 20, 300, 200);
        assert_eq!(sync_action(false, Some("window"), Some(r)), SyncAction::Set(None));
        assert_eq!(sync_action(false, Some("region"), Some(r)), SyncAction::Set(None));
        assert_eq!(sync_action(true, Some("region"), Some(r)), SyncAction::Set(Some(r)));
        assert_eq!(sync_action(true, Some("monitor"), Some(r)), SyncAction::Set(Some(r)));
        assert_eq!(sync_action(true, Some("window"), Some(r)), SyncAction::Keep);
    }

    #[test]
    fn 두_화면에_걸친_창은_양쪽_모니터에_외곽_변과_모서리만_나눠_그린다() {
        let screens = [
            (0, PhysRect::new(0, 0, 3840, 2160), (0.0, 0.0, 1920.0, 1080.0)),
            (1, PhysRect::new(3840, 0, 1920, 1080), (1920.0, 0.0, 1920.0, 1080.0)),
        ];
        // 왼쪽 1720..1920 (200pt) + 오른쪽 1920..2220 (300pt)
        let slices = compute_monitor_slices((1720.0, 100.0, 500.0, 400.0), &screens, true);
        assert_eq!(slices.len(), 2, "두 화면에 모두 슬라이스가 나와야 한다");

        assert_eq!(slices[0].0, 0);
        assert_eq!(slices[0].2.x, 1720.0);
        assert_eq!(slices[0].2.y, 100.0);
        assert_eq!(slices[0].2.width, 200.0);
        assert_eq!(slices[0].2.height, 400.0);
        assert_eq!(slices[0].2.edges, Some(FrameEdges { top: true, right: false, bottom: true, left: true }));
        assert_eq!(slices[0].2.corners, Some(FrameCorners { tl: true, tr: false, bl: true, br: false }));

        assert_eq!(slices[1].0, 1);
        assert_eq!(slices[1].2.x, 0.0);
        assert_eq!(slices[1].2.y, 100.0);
        assert_eq!(slices[1].2.width, 300.0);
        assert_eq!(slices[1].2.height, 400.0);
        assert_eq!(slices[1].2.edges, Some(FrameEdges { top: true, right: true, bottom: true, left: false }));
        assert_eq!(slices[1].2.corners, Some(FrameCorners { tl: false, tr: true, bl: false, br: true }));

        // 경계를 완전히 넘어가면 1개 모니터에만 네 모서리 모두 표시
        let single = compute_monitor_slices((2000.0, 100.0, 500.0, 400.0), &screens, true);
        assert_eq!(single.len(), 1);
        assert_eq!(single[0].0, 1);
        assert_eq!(single[0].2.corners, Some(FrameCorners { tl: true, tr: true, bl: true, br: true }));

        // 세 모니터 횡단(음수 원점 좌측 + 중앙 + 우측): 가운데 모니터는 모서리 0개, 좌측 tl/bl, 우측 tr/br만 표시
        let three_screens = [
            (
                10,
                PhysRect::new(-1920, 0, 1920, 1080),
                (-1920.0, 0.0, 1920.0, 1080.0),
            ),
            (
                11,
                PhysRect::new(0, 0, 1920, 1080),
                (0.0, 0.0, 1920.0, 1080.0),
            ),
            (
                12,
                PhysRect::new(1920, 0, 1920, 1080),
                (1920.0, 0.0, 1920.0, 1080.0),
            ),
        ];
        let three = compute_monitor_slices((-200.0, 100.0, 2320.0, 400.0), &three_screens, true);
        assert_eq!(three.len(), 3);
        assert_eq!(three[0].2.x, 1720.0);
        assert_eq!(three[0].2.width, 200.0);
        assert_eq!(
            three[0].2.corners,
            Some(FrameCorners {
                tl: true,
                tr: false,
                bl: true,
                br: false
            })
        );
        assert_eq!(three[1].2.x, 0.0);
        assert_eq!(three[1].2.width, 1920.0);
        assert_eq!(
            three[1].2.edges,
            Some(FrameEdges {
                top: true,
                right: false,
                bottom: true,
                left: false
            })
        );
        assert_eq!(
            three[1].2.corners,
            Some(FrameCorners {
                tl: false,
                tr: false,
                bl: false,
                br: false
            })
        );
        assert_eq!(three[2].2.x, 0.0);
        assert_eq!(three[2].2.width, 200.0);
        assert_eq!(
            three[2].2.corners,
            Some(FrameCorners {
                tl: false,
                tr: true,
                bl: false,
                br: true
            })
        );

        // 상하 2모니터 횡단(음수 Y 상단 + 하단)
        let stacked = [
            (
                20,
                PhysRect::new(0, -1080, 1920, 1080),
                (0.0, -1080.0, 1920.0, 1080.0),
            ),
            (
                21,
                PhysRect::new(0, 0, 1920, 1080),
                (0.0, 0.0, 1920.0, 1080.0),
            ),
        ];
        let vertical = compute_monitor_slices((100.0, -150.0, 600.0, 400.0), &stacked, true);
        assert_eq!(vertical.len(), 2);
        assert_eq!(
            vertical[0].2.corners,
            Some(FrameCorners {
                tl: true,
                tr: true,
                bl: false,
                br: false
            })
        );
        assert_eq!(
            vertical[1].2.corners,
            Some(FrameCorners {
                tl: false,
                tr: false,
                bl: true,
                br: true
            })
        );

        // 0 크기 및 0.25pt 이하 미세 걸침 무시
        assert!(compute_monitor_slices((0.0, 0.0, 0.0, 100.0), &screens, true).is_empty());
        let tiny_overlap = compute_monitor_slices((1919.8, 100.0, 200.0, 200.0), &screens, true);
        assert_eq!(tiny_overlap.len(), 1);
        assert_eq!(tiny_overlap[0].0, 1);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn 혼합_배율_맥에서_왕복_좌표로_나눈_두_화면_슬라이스가_0pt_오차로_일치한다() {
        use ink_platform_macos::coords::{RectF, ScreenInfo, Space};
        let space = Space::new(&[
            ScreenInfo { display: 1, frame: RectF::new(0.0, 0.0, 1920.0, 1080.0), visible: RectF::new(0.0, 25.0, 1920.0, 1055.0), scale: 2.0, primary: true },
            ScreenInfo { display: 2, frame: RectF::new(1920.0, 0.0, 1920.0, 1080.0), visible: RectF::new(1920.0, 0.0, 1920.0, 1080.0), scale: 1.0, primary: false },
        ]);
        // 중심이 오른쪽(1.0x) 화면에 있는 걸침 창(CG 1700..2300, 폭 600pt)
        let phys = space.rect_to_phys(RectF::new(1700.0, 100.0, 600.0, 400.0));
        let pt = space.rect_to_points(phys);
        let screens: Vec<_> = space.screens.iter().map(|s| (s.id, s.phys, (s.pt.x, s.pt.y, s.pt.w, s.pt.h))).collect();
        let slices = compute_monitor_slices((pt.x, pt.y, pt.w, pt.h), &screens, true);
        assert_eq!(slices.len(), 2);
        assert!((slices[0].2.x - 1700.0).abs() < 0.01);
        assert!((slices[0].2.width - 220.0).abs() < 0.01);
        assert!((slices[1].2.x - 0.0).abs() < 0.01);
        assert!((slices[1].2.width - 380.0).abs() < 0.01);
    }
}
