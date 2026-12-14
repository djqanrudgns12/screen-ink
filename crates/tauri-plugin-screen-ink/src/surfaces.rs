//! v3: 우리 앱 창 역할(`SurfaceRegistry`)과 비식별 자체 DOM(`SelfLayoutStore`) 어댑터.
//!
//! - 창 제목·텍스트·속성 문자열은 전혀 수집하지 않는다.
//! - 잠금 순서: `Ink → PinStore / TimerStore / SelfLayoutStore` (역방향 호출 금지).

use ink_app::WindowCatalog;
use ink_domain::geometry::PhysRect;
use ink_domain::snapshot::{RawWindow, SelfDomNode, SelfSemanticRole, SurfaceRecord, SurfaceRole, SurfaceSnapshot};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager, Runtime, WebviewWindow};

/// 웹뷰(`selfLayoutReporter.js`)가 `rAF` 1회로 푸시하는 비식별 레이아웃 박스(CSS 논리 px).
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportedDomBox {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub role: SelfSemanticRole,
    #[serde(default)]
    pub interactive: bool,
    #[serde(default)]
    pub split_axis: Option<u8>,
    #[serde(default)]
    pub depth: u8,
    #[serde(default)]
    pub stable_id: u32,
}

/// 창 라벨별 최신 DOM 스냅숏(물리 px로 변환 완료 + 세대 번호 + 기록 당시 창 위치·바깥 크기).
#[derive(Clone, Debug, Default)]
struct StoredSelfLayout {
    geometry_rev: u64,
    inner_origin: (i32, i32),
    outer_size: (i32, i32),
    nodes: Vec<SelfDomNode>,
}

/// 자체 창 비식별 DOM 레이아웃 저장소.
#[derive(Clone, Default)]
pub struct SelfLayoutStore {
    inner: Arc<Mutex<HashMap<String, StoredSelfLayout>>>,
    handle_labels: Arc<Mutex<HashMap<u64, String>>>,
}

impl SelfLayoutStore {
    /// CSS 논리 px 박스들을 창 원점·유효 배율로 독립 반올림 물리 변환해 저장한다.
    pub fn record(
        &self,
        label: &str,
        geometry_rev: u64,
        inner_origin: (i32, i32),
        outer_size: (i32, i32),
        scale: f64,
        boxes: &[ReportedDomBox],
    ) {
        if outer_size.0 <= 0 || outer_size.1 <= 0 || !scale.is_finite() || scale <= 0.0 {
            return;
        }
        let mut nodes = Vec::with_capacity(boxes.len().min(512));
        for b in boxes.iter().take(512) {
            if !b.x.is_finite() || !b.y.is_finite() || !b.w.is_finite() || !b.h.is_finite() || b.w <= 0.0 || b.h <= 0.0 {
                continue;
            }
            let x0 = (inner_origin.0 as f64 + b.x * scale).round() as i32;
            let y0 = (inner_origin.1 as f64 + b.y * scale).round() as i32;
            let x1 = (inner_origin.0 as f64 + (b.x + b.w) * scale).round() as i32;
            let y1 = (inner_origin.1 as f64 + (b.y + b.h) * scale).round() as i32;
            let rect = PhysRect::from_edges(x0, y0, x1.max(x0 + 1), y1.max(y0 + 1));
            if rect.w < 2 || rect.h < 2 {
                continue;
            }
            nodes.push(SelfDomNode {
                rect,
                role: b.role,
                interactive: b.interactive,
                split_axis: b.split_axis,
                depth: b.depth,
                stable_id: b.stable_id,
            });
        }
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let prev_rev = g.get(label).map(|s| s.geometry_rev).unwrap_or(0);
        if geometry_rev >= prev_rev {
            g.insert(label.to_string(), StoredSelfLayout { geometry_rev, inner_origin, outer_size, nodes });
        }
    }

    pub fn remove_label(&self, label: &str) {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).remove(label);
    }

    pub fn label_for_handle(&self, handle: u64) -> Option<String> {
        self.handle_labels.lock().unwrap_or_else(|e| e.into_inner()).get(&handle).cloned()
    }

    fn record_handles(&self, pairs: Vec<(u64, String)>) {
        // NEW-18: 락 밖에서 새 맵을 완성한 뒤 원자적으로 교체한다.
        let mut next = HashMap::with_capacity(pairs.len());
        for (h, l) in pairs {
            next.insert(h, l);
        }
        let mut g = self.handle_labels.lock().unwrap_or_else(|e| e.into_inner());
        *g = next;
    }

    fn root_bounds(&self, label: &str, cur_inner_origin: (i32, i32), cur_outer_size: (i32, i32)) -> Option<PhysRect> {
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let stored = g.get(label)?;
        if (stored.outer_size.0 - cur_outer_size.0).abs() > 6 || (stored.outer_size.1 - cur_outer_size.1).abs() > 6 {
            return None;
        }
        let dx = cur_inner_origin.0 - stored.inner_origin.0;
        let dy = cur_inner_origin.1 - stored.inner_origin.1;
        let r = stored.nodes.iter().find(|n| n.role == SelfSemanticRole::WindowRoot).map(|n| n.rect)?;
        Some(PhysRect::new(r.x + dx, r.y + dy, r.w, r.h))
    }

    fn revision(&self, label: &str) -> u64 {
        self.inner.lock().unwrap_or_else(|e| e.into_inner()).get(label).map(|s| s.geometry_rev).unwrap_or(0)
    }

    fn self_dom_disabled() -> bool {
        #[cfg(not(test))]
        {
            static DISABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); // audit-ok(P-07): immutable process env flag
            *DISABLED.get_or_init(|| std::env::var_os("SCREEN_INK_SELF_DOM").is_some_and(|v| v == "0"))
        }
        #[cfg(test)]
        {
            std::env::var_os("SCREEN_INK_SELF_DOM").is_some_and(|v| v == "0")
        }
    }

    #[cfg(test)]
    fn dom_for_handle(
        &self,
        handle: u64,
        cur_inner_origin: Option<(i32, i32)>,
        cur_outer_size: Option<(i32, i32)>,
        expected_frame: PhysRect,
    ) -> Vec<SelfDomNode> {
        if Self::self_dom_disabled() {
            return Vec::new();
        }
        let Some(label) = self.label_for_handle(handle) else { return Vec::new() };
        self.dom_for_label(&label, cur_inner_origin, cur_outer_size, expected_frame)
    }

    fn dom_for_label(
        &self,
        label: &str,
        cur_inner_origin: Option<(i32, i32)>,
        cur_outer_size: Option<(i32, i32)>,
        expected_frame: PhysRect,
    ) -> Vec<SelfDomNode> {
        if Self::self_dom_disabled() {
            return Vec::new();
        }
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let Some(stored) = g.get(label) else { return Vec::new() };
        let root_rect = stored.nodes.iter().find(|n| n.role == SelfSemanticRole::WindowRoot).map(|n| n.rect);
        // 실시간 창 크기가 있으면 outer_size로 대조하고(핀·타이머처럼 WindowRoot가 창보다 작을 때 안전),
        // 없을 때만 WindowRoot 또는 stored.outer_size와 expected_frame을 비교해 리사이즈·DPI 경주 시 W+V 폴백.
        let size_ok = if let Some((ow, oh)) = cur_outer_size {
            (stored.outer_size.0 - ow).abs() <= 6 && (stored.outer_size.1 - oh).abs() <= 6
        } else {
            let ref_size = root_rect.map(|r| (r.w, r.h)).unwrap_or(stored.outer_size);
            (ref_size.0 - expected_frame.w).abs() <= 6 && (ref_size.1 - expected_frame.h).abs() <= 6
        };
        if !size_ok {
            return Vec::new();
        }
        let (dx, dy) = if let Some((ix, iy)) = cur_inner_origin {
            (ix - stored.inner_origin.0, iy - stored.inner_origin.1)
        } else if let Some(r) = root_rect {
            (expected_frame.x - r.x, expected_frame.y - r.y)
        } else {
            (expected_frame.x - stored.inner_origin.0, expected_frame.y - stored.inner_origin.1)
        };
        if dx == 0 && dy == 0 {
            return stored.nodes.clone();
        }
        stored
            .nodes
            .iter()
            .map(|n| {
                let mut m = *n;
                m.rect = PhysRect::new(n.rect.x + dx, n.rect.y + dy, n.rect.w, n.rect.h);
                m
            })
            .collect()
    }
}

pub fn classify_label(label: &str) -> SurfaceRole {
    if label == crate::SETTINGS || label == crate::WIZARD {
        SurfaceRole::UserSettings
    } else if label == crate::UPDATE {
        SurfaceRole::UserUpdater
    } else if label == crate::POPOVER {
        SurfaceRole::TransientMenu
    } else if label.starts_with(crate::pins::PREFIX) {
        SurfaceRole::UserPin
    } else if label.starts_with(crate::timer::PREFIX) {
        SurfaceRole::UserTimer
    } else {
        SurfaceRole::CaptureInfra
    }
}

fn is_popover_capturable_on_current_space<R: Runtime>(win: &WebviewWindow<R>) -> bool {
    let visible = !crate::windows::is_popover_recording_excluded() && win.is_visible().unwrap_or(false);
    #[cfg(target_os = "macos")]
    {
        visible && win.ns_window().is_ok_and(ink_platform_macos::window::on_active_space)
    }
    #[cfg(not(target_os = "macos"))]
    {
        visible
    }
}

fn native_handle<R: Runtime>(win: &WebviewWindow<R>) -> Option<u64> {
    #[cfg(windows)]
    {
        win.hwnd().ok().map(|h| h.0 as usize as u64)
    }
    #[cfg(target_os = "macos")]
    {
        win.ns_window()
            .ok()
            .and_then(ink_platform_macos::window::window_number)
            .map(|id| id as u64)
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = win;
        None
    }
}

pub(crate) type WindowPhysGeometry = ((i32, i32), (i32, i32), f64);

/// 창 원점·크기·중심 배율을 단일 계약으로 읽는다(`CORE-04` + `NEW-16`).
///
/// - macOS: `ink_platform_macos::space()` 캐시 + `frame_phys_and_scale`로 읽고,
///   실패(비-메인 스레드 등) 시 tao 좌표(`inner_position`/`outer_size`/`scale_factor`)로 **절대 폴백하지 않는다**.
/// - Windows/기타: Tauri PMv2 물리 좌표·배율을 사용한다.
pub(crate) fn window_phys_geometry<R: Runtime>(
    win: &WebviewWindow<R>,
    fallback_scale: Option<f64>,
) -> Option<WindowPhysGeometry> {
    #[cfg(target_os = "macos")]
    {
        let _ = fallback_scale;
        let ns = win.ns_window().ok()?;
        let space = ink_platform_macos::space();
        let (r, scale) = ink_platform_macos::window::frame_phys_and_scale(ns, &space)?;
        if r.w <= 0 || r.h <= 0 || !scale.is_finite() || scale <= 0.0 {
            return None;
        }
        Some(((r.x, r.y), (r.w, r.h), scale))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let inner_origin = win
            .inner_position()
            .or_else(|_| win.outer_position())
            .map(|p| (p.x, p.y))
            .ok()?;
        let outer_size = win
            .outer_size()
            .map(|s| (s.width as i32, s.height as i32))
            .ok()?;
        if outer_size.0 <= 0 || outer_size.1 <= 0 {
            return None;
        }
        let eff_scale = win
            .scale_factor()
            .ok()
            .or(fallback_scale)
            .filter(|s| s.is_finite() && *s > 0.0)
            .unwrap_or(1.0);
        Some((inner_origin, outer_size, eff_scale))
    }
}

pub(crate) fn user_timer_surface_excluded(visible: bool, store_excluded: bool) -> bool {
    !visible || store_excluded
}

/// macOS `SCContentFilter(exceptingWindows:)`용 사용자 앱 창(`UserSettings`·`UserUpdater`·`UserTimer` 등) ID 동기화.
#[cfg(target_os = "macos")]
pub fn sync_macos_app_surfaces<R: Runtime>(app: &AppHandle<R>) {
    let mut ids = Vec::new();
    let mut timer_include_ids = Vec::new();
    let mut timer_exclude_ids = Vec::new();
    let timer_store = app.try_state::<crate::timer::TimerStore>();
    for (label, win) in app.webview_windows() {
        let role = classify_label(&label);
        match role {
            SurfaceRole::UserSettings | SurfaceRole::UserUpdater | SurfaceRole::TransientMenu => {
                let visible = if role == SurfaceRole::TransientMenu {
                    is_popover_capturable_on_current_space(&win)
                } else {
                    win.is_visible().unwrap_or(false)
                };
                if !visible {
                    continue;
                }
                if let Ok(ns) = win.ns_window() {
                    if let Some(wid) = ink_platform_macos::window::window_number(ns) {
                        ids.push(wid);
                    }
                }
            }
            SurfaceRole::UserTimer => {
                if !win.is_visible().unwrap_or(false) {
                    continue;
                }
                if let Ok(ns) = win.ns_window() {
                    if let Some(wid) = ink_platform_macos::window::window_number(ns) {
                        let excluded = timer_store
                            .as_ref()
                            .is_some_and(|ts| ts.effective_exclude(&label));
                        if excluded {
                            timer_exclude_ids.push(wid);
                        } else {
                            timer_include_ids.push(wid);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    ink_platform_macos::capture::set_app_surface_windows(ids);
    ink_platform_macos::capture::set_timer_capture_windows(timer_include_ids);
    ink_platform_macos::recorder::set_timer_recorder_exclude_windows(timer_exclude_ids);
}

#[cfg(not(target_os = "macos"))]
#[allow(dead_code)]
pub fn sync_macos_app_surfaces<R: Runtime>(_app: &AppHandle<R>) {}

/// 플랫폼 `WindowCatalog`에 우리 앱 창 역할·실체 경계·비식별 DOM을 얹은 래퍼.
pub struct TauriWindowCatalog<R: Runtime> {
    app: AppHandle<R>,
    inner: Box<dyn WindowCatalog>,
    store: SelfLayoutStore,
    main_thread: std::thread::ThreadId,
    last_surfaces: Arc<Mutex<SurfaceSnapshot>>,
}

impl<R: Runtime> TauriWindowCatalog<R> {
    pub fn new(app: AppHandle<R>, inner: Box<dyn WindowCatalog>, store: SelfLayoutStore) -> Self {
        Self {
            app,
            inner,
            store,
            main_thread: std::thread::current().id(),
            last_surfaces: Arc::new(Mutex::new(SurfaceSnapshot::default())),
        }
    }

    fn on_main_thread(&self) -> bool {
        let same = std::thread::current().id() == self.main_thread;
        #[cfg(target_os = "macos")]
        {
            same && ink_platform_macos::freeze::on_main_thread()
        }
        #[cfg(not(target_os = "macos"))]
        {
            same
        }
    }
}

impl<R: Runtime> WindowCatalog for TauriWindowCatalog<R> {
    fn windows(&self) -> Vec<RawWindow> {
        self.inner.windows()
    }

    fn children(&self, window: u64) -> Vec<PhysRect> {
        self.inner.children(window)
    }

    fn surfaces(&self) -> SurfaceSnapshot {
        // 비-메인 스레드 호출은 Tauri/tao getter에서 이벤트 루프 재진입 교착을 일으키므로 즉시 차단하고 직전 스냅숏을 돌려준다(CORE-01/NEW-01).
        if !self.on_main_thread() {
            debug_assert!(false, "TauriWindowCatalog::surfaces() must run on main thread");
            log::error!("TauriWindowCatalog::surfaces() called off main thread; returning cached snapshot");
            return self.last_surfaces.lock().unwrap_or_else(|e| e.into_inner()).clone();
        }
        #[cfg(target_os = "macos")]
        sync_macos_app_surfaces(&self.app);

        let pin_store = self.app.try_state::<crate::pins::PinStore>();
        let timer_store = self.app.try_state::<crate::timer::TimerStore>();
        let mut records = Vec::new();
        let mut handle_pairs = Vec::new();
        for (label, win) in self.app.webview_windows() {
            let Some(handle) = native_handle(&win) else { continue };
            let role = classify_label(&label);
            let root_bounds = window_phys_geometry(&win, None)
                .and_then(|(inner_origin, outer_size, _)| self.store.root_bounds(&label, inner_origin, outer_size));
            let (effective_exclude, content_bounds) = match role {
                SurfaceRole::UserPin => {
                    let id = label.strip_prefix(crate::pins::PREFIX).and_then(|s| s.parse::<u64>().ok());
                    let pin = id.and_then(|i| pin_store.as_ref().and_then(|ps| ps.get(i)));
                    let ex = pin.as_ref().is_none_or(|e| !e.visible);
                    let cb = root_bounds.or_else(|| pin.map(|e| e.rect));
                    (ex, cb)
                }
                SurfaceRole::UserTimer => {
                    let visible = win.is_visible().unwrap_or(false);
                    let store_ex = timer_store
                        .as_ref()
                        .is_some_and(|ts| ts.effective_exclude(&label));
                    (user_timer_surface_excluded(visible, store_ex), root_bounds)
                }
                SurfaceRole::CaptureInfra => (true, None),
                SurfaceRole::UserSettings | SurfaceRole::UserUpdater => {
                    let visible = win.is_visible().unwrap_or(false);
                    (!visible, root_bounds)
                }
                SurfaceRole::TransientMenu => {
                    let visible = is_popover_capturable_on_current_space(&win);
                    (!visible, root_bounds)
                }
            };
            let geometry_rev = self.store.revision(&label);
            handle_pairs.push((handle, label.clone()));
            records.push(SurfaceRecord {
                handle,
                label,
                role,
                content_bounds,
                effective_exclude,
                geometry_rev,
            });
        }
        self.store.record_handles(handle_pairs);
        let snap = SurfaceSnapshot { records };
        *self.last_surfaces.lock().unwrap_or_else(|e| e.into_inner()) = snap.clone();
        snap
    }

    fn self_dom(&self, window: u64, expected_frame: PhysRect) -> Vec<SelfDomNode> {
        let Some(label) = self.store.label_for_handle(window) else {
            return Vec::new();
        };
        let Some(win) = self.app.get_webview_window(&label) else {
            return Vec::new();
        };
        let Some((cur_inner_origin, cur_outer_size, _)) = window_phys_geometry(&win, None) else {
            return Vec::new();
        };
        self.store
            .dom_for_label(&label, Some(cur_inner_origin), Some(cur_outer_size), expected_frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn box_item(x: f64, y: f64, w: f64, h: f64, role: SelfSemanticRole) -> ReportedDomBox {
        ReportedDomBox { x, y, w, h, role, interactive: false, split_axis: None, depth: 0, stable_id: 1 }
    }

    #[test]
    fn self_layout_창_이동_후에도_현재_창_위치에_맞춰_좌표를_평행이동한다() {
        let store = SelfLayoutStore::default();
        store.record(
            "ink-settings",
            1,
            (100, 100),
            (980, 680),
            1.5,
            &[
                box_item(0.0, 0.0, 653.3, 453.3, SelfSemanticRole::WindowRoot),
                box_item(16.0, 16.0, 140.0, 420.0, SelfSemanticRole::SidebarPanel),
            ],
        );
        store.record_handles(vec![(42, "ink-settings".into())]);

        let moved_root = store.root_bounds("ink-settings", (400, 220), (980, 680)).unwrap();
        assert_eq!(moved_root.x, 400);
        assert_eq!(moved_root.y, 220);

        let moved_nodes = store.dom_for_handle(42, Some((400, 220)), Some((980, 680)), moved_root);
        assert_eq!(moved_nodes.len(), 2);
        assert_eq!(moved_nodes[1].rect.x, 424);
        assert_eq!(moved_nodes[1].rect.y, 244);
    }

    #[test]
    fn self_layout_핀_투명_외곽창이_내용보다_커도_outer_size로_정상_매칭한다() {
        let store = SelfLayoutStore::default();
        store.record(
            "ink-pin-1",
            1,
            (200, 150),
            (368, 288),
            1.0,
            &[
                box_item(24.0, 24.0, 320.0, 240.0, SelfSemanticRole::WindowRoot),
                box_item(40.0, 220.0, 80.0, 28.0, SelfSemanticRole::InteractiveControl),
            ],
        );
        store.record_handles(vec![(77, "ink-pin-1".into())]);

        // filter_windows_with_surfaces가 창 사각형을 WindowRoot(320x240)로 줄인 경우
        let content_bounds = store.root_bounds("ink-pin-1", (200, 150), (368, 288)).unwrap();
        assert_eq!(content_bounds, PhysRect::new(224, 174, 320, 240));

        let dom = store.dom_for_handle(77, Some((200, 150)), Some((368, 288)), content_bounds);
        assert_eq!(dom.len(), 2);
        assert_eq!(dom[1].rect, PhysRect::new(240, 370, 80, 28));
    }

    #[test]
    fn record_handles는_이전_맵을_원자적으로_교체한다() {
        let store = SelfLayoutStore::default();
        store.record_handles(vec![(1, "ink-pin-1".into()), (2, "ink-settings".into())]);
        assert_eq!(store.label_for_handle(1).as_deref(), Some("ink-pin-1"));
        assert_eq!(store.label_for_handle(2).as_deref(), Some("ink-settings"));

        store.record_handles(vec![(2, "ink-settings".into()), (3, "ink-timer-1".into())]);
        assert_eq!(store.label_for_handle(1), None);
        assert_eq!(store.label_for_handle(2).as_deref(), Some("ink-settings"));
        assert_eq!(store.label_for_handle(3).as_deref(), Some("ink-timer-1"));
    }

    #[test]
    fn 타이머_표면은_보이고_캡처제외_꺼짐일_때만_캡처에_포함된다() {
        assert!(!user_timer_surface_excluded(true, false));
        assert!(user_timer_surface_excluded(false, false));
        assert!(user_timer_surface_excluded(true, true));
        assert!(user_timer_surface_excluded(false, true));
    }

    #[test]
    fn 팝오버만_transient_menu로_분류하고_핀툴바는_인프라로_격리한다() {
        assert_eq!(classify_label(crate::POPOVER), SurfaceRole::TransientMenu);
        assert_eq!(classify_label(crate::pin_toolbar::PIN_TOOLBAR), SurfaceRole::CaptureInfra);
    }
}
