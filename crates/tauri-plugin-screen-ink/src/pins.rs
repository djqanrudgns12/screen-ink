//! 캡처 핀(R-CAP-29) · 전역 화면 고정(`pin` / `pinToggle`) 창 어댑터:
//! Tauri 창 `ink-pin-<id>` + 그림 주소 `ink://localhost/pin/<id>`.
//!
//! - 상태 원본(`visible`·목록·그림·텍스트)은 `InkService`가 쥐고, 잠금 순서는 `Ink → PinStore`만 허용한다.
//! - macOS에서는 `Role::Pin`(`ScreenInkKeyPanel`, `PIN_LEVEL = 3`, `ALL_SPACES`)과 `orderFrontRegardless` / `orderOut` /
//!   `make_key`로 Space 점프·앱 활성화·포커스 탈취 없이 띄우고 숨긴다.
//! - Windows에서는 `WS_EX_TOOLWINDOW` + `SW_SHOWNOACTIVATE` / `SW_HIDE`로 작업 표시줄·포커스 전환 없이 제어한다.

use ink_app::{PinOpenKind, PinOpenSpec};
use ink_domain::geometry::{LogicalRect, MonitorLayout, PhysPoint, PhysRect};
use ink_domain::pin::{next_zoom, rescue_rect_to_layout, zoom_rect_logical, ParsedColor};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tauri::menu::{IsMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, Runtime, WebviewUrl, WindowEvent};

pub const PREFIX: &str = "ink-pin-";
/// 메뉴 항목 id 앞머리: `pin:<동작>:<핀 id>`
pub const MENU_PREFIX: &str = "pin:";

pub fn label(id: u64) -> String {
    format!("{PREFIX}{id}")
}

/// 그림 주소(핀 화면의 `<img>`).
pub fn pin_url(id: u64) -> String {
    if cfg!(windows) || cfg!(target_os = "android") {
        format!("http://{}.localhost/pin/{id}", crate::overlay::SCHEME)
    } else {
        format!("{}://localhost/pin/{id}", crate::overlay::SCHEME)
    }
}

#[derive(Clone)]
pub enum PinEntryKind {
    Image {
        w: u32,
        h: u32,
        bgra: Arc<Vec<u8>>,
        has_alpha: bool,
        encoded_png: Option<Arc<Vec<u8>>>,
    },
    Color {
        color: ParsedColor,
    },
    Text {
        display: String,
        truncated_lines: u32,
        truncated_chars: bool,
        await_fit: bool,
    },
}

#[derive(Clone)]
pub struct PinEntry {
    pub kind: PinEntryKind,
    pub rect: PhysRect,
    pub base_logical: (f64, f64),
    /// 지금 배율(%)
    pub zoom: u32,
    pub visible: bool,
}

/// 핀 콘텐츠와 배율·표시 상태 저장소(잠금 순서: `Ink → PinStore`만 허용).
#[derive(Clone, Default)]
pub struct PinStore(Arc<Mutex<HashMap<u64, PinEntry>>>);

impl PinStore {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<u64, PinEntry>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn put(&self, id: u64, e: PinEntry) {
        self.lock().insert(id, e);
    }

    pub fn get(&self, id: u64) -> Option<PinEntry> {
        self.lock().get(&id).cloned()
    }

    pub fn remove_if_present(&self, id: u64) -> bool {
        self.lock().remove(&id).is_some()
    }

    fn set_zoom(&self, id: u64, zoom: u32) {
        if let Some(e) = self.lock().get_mut(&id) {
            e.zoom = zoom;
        }
    }

    fn set_rect(&self, id: u64, rect: PhysRect) {
        if let Some(e) = self.lock().get_mut(&id) {
            e.rect = rect;
        }
    }

    fn set_visible(&self, id: u64, visible: bool) {
        if let Some(e) = self.lock().get_mut(&id) {
            e.visible = visible;
        }
    }

    fn finish_fit(&self, id: u64, base_logical: (f64, f64), rect: PhysRect) {
        if let Some(e) = self.lock().get_mut(&id) {
            e.base_logical = base_logical;
            e.rect = rect;
            if let PinEntryKind::Text { await_fit, .. } = &mut e.kind {
                *await_fit = false;
            }
        }
    }

    pub fn set_encoded_png(&self, id: u64, png: Arc<Vec<u8>>) {
        if let Some(e) = self.lock().get_mut(&id) {
            if let PinEntryKind::Image { encoded_png, .. } = &mut e.kind {
                *encoded_png = Some(png);
            }
        }
    }

    fn visible_ids(&self) -> Vec<u64> {
        self.lock()
            .iter()
            .filter_map(|(&id, e)| {
                let waiting = matches!(e.kind, PinEntryKind::Text { await_fit: true, .. });
                (e.visible && !waiting).then_some(id)
            })
            .collect()
    }

    fn ids(&self) -> Vec<u64> {
        self.lock().keys().copied().collect()
    }
}

/// 핀 화면이 처음 묻는 것.
#[derive(Debug, PartialEq, serde::Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PinView {
    #[serde(rename_all = "camelCase")]
    Image {
        w: u32,
        h: u32,
        url: String,
        zoom: u32,
        base_w: f64,
        base_h: f64,
        has_alpha: bool,
    },
    #[serde(rename_all = "camelCase")]
    Color {
        hex: String,
        rgb: String,
        r: u8,
        g: u8,
        b: u8,
        a: u8,
        zoom: u32,
        base_w: f64,
        base_h: f64,
    },
    #[serde(rename_all = "camelCase")]
    Text {
        text: String,
        truncated_lines: u32,
        truncated_chars: bool,
        await_fit: bool,
        zoom: u32,
        base_w: f64,
        base_h: f64,
    },
}

pub fn view(store: &PinStore, id: u64) -> Option<PinView> {
    let e = store.get(id)?;
    let (base_w, base_h) = e.base_logical;
    Some(match e.kind {
        PinEntryKind::Image { w, h, has_alpha, .. } => PinView::Image {
            w,
            h,
            url: pin_url(id),
            zoom: e.zoom,
            base_w,
            base_h,
            has_alpha,
        },
        PinEntryKind::Color { color } => PinView::Color {
            hex: color.hex,
            rgb: color.rgb,
            r: color.r,
            g: color.g,
            b: color.b,
            a: color.a,
            zoom: e.zoom,
            base_w,
            base_h,
        },
        PinEntryKind::Text {
            display,
            truncated_lines,
            truncated_chars,
            await_fit,
        } => PinView::Text {
            text: display,
            truncated_lines,
            truncated_chars,
            await_fit,
            zoom: e.zoom,
            base_w,
            base_h,
        },
    })
}

fn current_window_rect<R: Runtime>(win: &tauri::WebviewWindow<R>) -> Option<PhysRect> {
    #[cfg(target_os = "macos")]
    {
        let space = ink_platform_macos::space();
        if let Some(r) = win.ns_window().ok().and_then(|ns| ink_platform_macos::window::frame_phys(ns, &space)) {
            return Some(r);
        }
    }
    let pos = win.outer_position().ok()?;
    let size = win.outer_size().ok()?;
    Some(PhysRect::new(pos.x, pos.y, size.width as i32, size.height as i32))
}

fn place_window_phys<R: Runtime>(win: &tauri::WebviewWindow<R>, rect: PhysRect) {
    #[cfg(target_os = "macos")]
    {
        let space = ink_platform_macos::space();
        if win
            .ns_window()
            .is_ok_and(|ns| ink_platform_macos::window::place_rect(ns, &space, rect))
        {
            return;
        }
    }
    let _ = win.set_position(PhysicalPosition::new(rect.x, rect.y));
    let _ = win.set_size(PhysicalSize::new(rect.w.max(1) as u32, rect.h.max(1) as u32));
}

#[cfg(target_os = "macos")]
fn sync_visible_pin_windows<R: Runtime>(store: &PinStore, app: &AppHandle<R>) {
    let mut wids = Vec::new();
    for id in store.visible_ids() {
        let Some(w) = app.get_webview_window(&label(id)) else { continue };
        if let Ok(ns) = w.ns_window() {
            if let Some(wid) = ink_platform_macos::window::window_number(ns) {
                wids.push(wid);
            }
        }
    }
    ink_platform_macos::capture::set_visible_pin_windows(wids);
}

pub struct TauriPinHost<R: Runtime> {
    app: AppHandle<R>,
    store: PinStore,
}

impl<R: Runtime> TauriPinHost<R> {
    pub fn new(app: AppHandle<R>, store: PinStore) -> Self {
        Self { app, store }
    }
}

impl<R: Runtime> ink_app::PinHost for TauriPinHost<R> {
    fn open(&mut self, id: u64, spec: PinOpenSpec) -> Result<(), String> {
        let kind = match spec.kind {
            PinOpenKind::Image { w, h, bgra, has_alpha, encoded_png } => {
                if has_alpha && encoded_png.is_none() {
                    let store_bg = self.store.clone();
                    let bgra_bg = bgra.clone();
                    std::thread::spawn(move || {
                        if let Ok(bytes) = crate::adapters::encode_png_preserving_alpha(w, h, &bgra_bg, true) {
                            store_bg.set_encoded_png(id, Arc::new(bytes));
                        }
                    });
                }
                PinEntryKind::Image { w, h, bgra, has_alpha, encoded_png }
            }
            PinOpenKind::Color { color } => PinEntryKind::Color { color },
            PinOpenKind::Text {
                display,
                truncated_lines,
                truncated_chars,
                await_fit,
            } => PinEntryKind::Text {
                display,
                truncated_lines,
                truncated_chars,
                await_fit,
            },
        };

        self.store.put(
            id,
            PinEntry {
                kind,
                rect: spec.rect,
                base_logical: spec.base_logical,
                zoom: spec.zoom,
                visible: spec.show_immediately,
            },
        );

        let scale = spec.target_scale.max(0.5);
        let init_w = (spec.rect.w as f64 / scale).max(1.0);
        let init_h = (spec.rect.h as f64 / scale).max(1.0);
        let app = self.app.clone();
        let store = self.store.clone();

        // 창 만들기는 메인 스레드 밖에서 호출해 Windows WebView2 교착을 피한다.
        std::thread::spawn(move || {
            let builder = crate::app_window(&app, label(id), WebviewUrl::App(format!("index.html?view=pin&pin={id}").into()))
                .title(crate::tr(&app, "plugin.window.pin"))
                .decorations(false)
                .transparent(true)
                .shadow(false)
                .resizable(false)
                .always_on_top(true)
                .skip_taskbar(true)
                .visible(false)
                .focused(false)
                .inner_size(init_w, init_h);
            #[cfg(target_os = "macos")]
            let builder = builder.accept_first_mouse(true);

            match builder.build() {
                Ok(win) => {
                    if store.get(id).is_none() {
                        let _ = win.destroy();
                        return;
                    }
                    let ev_app = app.clone();
                    let ev_store = store.clone();
                    win.on_window_event(move |event| {
                        // 잠금 순서(`Ink → PinStore`) 준수: Destroyed에서는 PinStore만 잠그고,
                        // 외부 OS 닫힘(⌘W·Alt+F4)인 경우에만 별도 스레드 → 메인 스레드로 Ink에 알린다.
                        if matches!(event, WindowEvent::Destroyed) && ev_store.remove_if_present(id) {
                            #[cfg(target_os = "macos")]
                            sync_visible_pin_windows(&ev_store, &ev_app);
                            let app_sync = ev_app.clone();
                            std::thread::spawn(move || {
                                let h = app_sync.clone();
                                let _ = app_sync.run_on_main_thread(move || {
                                    h.state::<crate::Ink>().lock().on_pin_window_destroyed(id);
                                });
                            });
                        }
                    });

                    #[cfg(target_os = "macos")]
                    let app_main = app.clone();
                    let app_wd = app.clone();
                    let store_main = store.clone();
                    let _ = app.run_on_main_thread(move || {
                        let Some(entry) = store_main.get(id) else {
                            let _ = win.destroy();
                            return;
                        };
                        crate::chrome::apply_class_b(&win, true);
                        #[cfg(target_os = "macos")]
                        if let Ok(ns) = win.ns_window() {
                            ink_platform_macos::window::configure(ns, ink_platform_macos::window::Role::Pin);
                        }
                        #[cfg(windows)]
                        {
                            let _ = win.with_webview(move |view| unsafe {
                                if let Err(e) = view.controller().SetIsVisible(true) {
                                    log::warn!("pin {id} webview SetIsVisible failed: {e}");
                                }
                            });
                            if let Ok(h) = win.hwnd() {
                                ink_platform_windows::events::apply_pin_toolwindow(h.0 as isize);
                            }
                        }
                        let _ = win.set_ignore_cursor_events(false);
                        place_window_phys(&win, entry.rect);
                        let await_fit = matches!(entry.kind, PinEntryKind::Text { await_fit: true, .. });
                        let should_show = entry.visible && !await_fit;
                        if should_show {
                            #[cfg(target_os = "macos")]
                            if let Ok(ns) = win.ns_window() {
                                ink_platform_macos::window::order_front(ns);
                            }
                            #[cfg(not(target_os = "macos"))]
                            {
                                let _ = crate::overlay::show_raw(&win, true);
                            }
                            #[cfg(target_os = "macos")]
                            sync_visible_pin_windows(&store_main, &app_main);
                        } else if await_fit {
                            let store_wd = store_main.clone();
                            std::thread::spawn(move || {
                                std::thread::sleep(std::time::Duration::from_millis(800));
                                if matches!(store_wd.get(id), Some(PinEntry { kind: PinEntryKind::Text { await_fit: true, .. }, .. })) {
                                    log::warn!("pin {id} fit timed out; applying fallback");
                                    let h = app_wd.clone();
                                    let _ = app_wd.run_on_main_thread(move || {
                                        h.state::<crate::Ink>().lock().pin_fit(id, 320.0, 140.0);
                                    });
                                }
                            });
                        }
                    });
                }
                Err(e) => log::warn!("pin window {id}: {e}"),
            }
        });
        Ok(())
    }

    fn close(&mut self, id: u64) {
        self.store.remove_if_present(id);
        let app = self.app.clone();
        #[cfg(target_os = "macos")]
        let store = self.store.clone();
        let _ = self.app.run_on_main_thread(move || {
            if let Some(w) = app.get_webview_window(&label(id)) {
                let _ = w.destroy();
            }
            #[cfg(target_os = "macos")]
            sync_visible_pin_windows(&store, &app);
        });
    }

    fn set_visible(&mut self, ids: &[u64], visible: bool) {
        for &id in ids {
            self.store.set_visible(id, visible);
        }
        let ids_vec = ids.to_vec();
        let app = self.app.clone();
        let store = self.store.clone();
        let _ = self.app.run_on_main_thread(move || {
            for id in ids_vec {
                let Some(w) = app.get_webview_window(&label(id)) else { continue };
                let show_this = visible
                    && store
                        .get(id)
                        .is_some_and(|e| e.visible && !matches!(e.kind, PinEntryKind::Text { await_fit: true, .. }));
                #[cfg(target_os = "macos")]
                if let Ok(ns) = w.ns_window() {
                    if show_this {
                        ink_platform_macos::window::order_front(ns);
                    } else {
                        ink_platform_macos::window::order_out(ns);
                    }
                }
                #[cfg(not(target_os = "macos"))]
                {
                    let _ = crate::overlay::show_raw(&w, show_this);
                }
            }
            #[cfg(target_os = "macos")]
            sync_visible_pin_windows(&store, &app);
        });
    }

    fn visible_origins(&self) -> Vec<PhysPoint> {
        let mut out = Vec::new();
        for id in self.store.visible_ids() {
            if let Some(w) = self.app.get_webview_window(&label(id)) {
                if let Some(r) = current_window_rect(&w) {
                    out.push(PhysPoint { x: r.x, y: r.y });
                    continue;
                }
            }
            if let Some(e) = self.store.get(id) {
                out.push(PhysPoint { x: e.rect.x, y: e.rect.y });
            }
        }
        out
    }

    fn rescue(&mut self, layout: &MonitorLayout) {
        for id in self.store.ids() {
            let Some(w) = self.app.get_webview_window(&label(id)) else { continue };
            let Some(cur) = current_window_rect(&w) else { continue };
            if let Some(fixed) = rescue_rect_to_layout(cur, layout) {
                self.store.set_rect(id, fixed);
                place_window_phys(&w, fixed);
            }
        }
    }

    fn apply_fit(&mut self, id: u64, rect: PhysRect, base_logical: (f64, f64), show: bool) {
        self.store.finish_fit(id, base_logical, rect);
        if show {
            self.store.set_visible(id, true);
        }
        let app = self.app.clone();
        let store = self.store.clone();
        let _ = self.app.run_on_main_thread(move || {
            let Some(w) = app.get_webview_window(&label(id)) else { return };
            place_window_phys(&w, rect);
            if show && store.get(id).is_some_and(|e| e.visible) {
                #[cfg(target_os = "macos")]
                if let Ok(ns) = w.ns_window() {
                    ink_platform_macos::window::order_front(ns);
                }
                #[cfg(not(target_os = "macos"))]
                {
                    let _ = crate::overlay::show_raw(&w, true);
                }
                #[cfg(target_os = "macos")]
                sync_visible_pin_windows(&store, &app);
            }
        });
    }
}

/// 휠 한 칸 확대·축소: `base_logical`(100% 기준 논리 크기)과 커서 비율(`fx`·`fy`)을 유지하며 창 크기·자리를 바꾼다.
pub fn zoom<R: Runtime>(win: &tauri::WebviewWindow<R>, store: &PinStore, id: u64, dy: i32, fx: f64, fy: f64) -> Option<u32> {
    if win.label() != label(id) {
        return None;
    }
    let e = store.get(id)?;
    let next = next_zoom(e.zoom, dy);
    if next == e.zoom {
        return Some(next);
    }
    #[cfg(target_os = "macos")]
    {
        let ns = win.ns_window().ok()?;
        let cur = ink_platform_macos::window::frame_logical(ns)?;
        let cur_l = LogicalRect { x: cur.x, y: cur.y, w: cur.w, h: cur.h };
        let next_l = zoom_rect_logical(cur_l, e.base_logical, next, (fx, fy));
        let target = ink_platform_macos::coords::RectF::new(next_l.x, next_l.y, next_l.w, next_l.h);
        if !ink_platform_macos::window::place_rect_logical(ns, target) {
            return None;
        }
        if let Some(phys) = ink_platform_macos::window::frame_phys(ns, &ink_platform_macos::space()) {
            store.set_rect(id, phys);
        }
        store.set_zoom(id, next);
        Some(next)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let scale = win.scale_factor().unwrap_or(1.0).max(0.5);
        let pos = win.outer_position().ok()?;
        let size = win.outer_size().ok()?;
        let cur_l = LogicalRect {
            x: pos.x as f64 / scale,
            y: pos.y as f64 / scale,
            w: size.width as f64 / scale,
            h: size.height as f64 / scale,
        };
        let next_l = zoom_rect_logical(cur_l, e.base_logical, next, (fx, fy));
        let next_phys = PhysRect::new(
            (next_l.x * scale).round() as i32,
            (next_l.y * scale).round() as i32,
            (next_l.w * scale).round().max(1.0) as i32,
            (next_l.h * scale).round().max(1.0) as i32,
        );
        let _ = win.set_size(PhysicalSize::new(next_phys.w as u32, next_phys.h as u32));
        let _ = win.set_position(PhysicalPosition::new(next_phys.x, next_phys.y));
        store.set_rect(id, next_phys);
        store.set_zoom(id, next);
        Some(next)
    }
}

/// 오른쪽 클릭 메뉴(이미지/색상/텍스트 핀별 동작 구분) — 고르면 `pin:<동작>:<id>` 메뉴 사건.
pub fn popup_menu<R: Runtime>(win: &tauri::WebviewWindow<R>, store: &PinStore, id: u64) -> tauri::Result<()> {
    let app = win.app_handle();
    let lang = crate::lang_of(app);
    let item = |action: &str, key: &str| MenuItem::with_id(app, format!("{MENU_PREFIX}{action}:{id}"), crate::tr_for(lang, key), true, None::<&str>);
    let kind = store.get(id).map(|e| e.kind);
    let sep = PredefinedMenuItem::separator(app)?;
    let hide_all = item("hideAll", "plugin.pinMenu.hideAll")?;
    let close = item("close", "plugin.pinMenu.close")?;
    let close_all = item("closeAll", "plugin.pinMenu.closeAll")?;

    match kind {
        Some(PinEntryKind::Color { .. }) => {
            let copy_hex = item("copy", "plugin.pinMenu.copyHex")?;
            let copy_rgb = item("copyRgb", "plugin.pinMenu.copyRgb")?;
            let items: [&dyn IsMenuItem<R>; 6] = [&copy_hex, &copy_rgb, &sep, &hide_all, &close, &close_all];
            let menu = Menu::with_items(app, &items)?;
            win.popup_menu(&menu)
        }
        Some(PinEntryKind::Text { .. }) => {
            let copy_text = item("copy", "plugin.pinMenu.copyText")?;
            let items: [&dyn IsMenuItem<R>; 5] = [&copy_text, &sep, &hide_all, &close, &close_all];
            let menu = Menu::with_items(app, &items)?;
            win.popup_menu(&menu)
        }
        _ => {
            let copy = item("copy", "plugin.pinMenu.copy")?;
            let save = item("save", "plugin.pinMenu.save")?;
            let items: [&dyn IsMenuItem<R>; 6] = [&copy, &save, &sep, &hide_all, &close, &close_all];
            let menu = Menu::with_items(app, &items)?;
            win.popup_menu(&menu)
        }
    }
}

/// 메뉴 항목 id → (동작, 핀 id).
pub fn parse_menu_id(id: &str) -> Option<(&str, u64)> {
    let rest = id.strip_prefix(MENU_PREFIX)?;
    let (action, n) = rest.rsplit_once(':')?;
    match action {
        "copy" | "copyRgb" | "save" | "hideAll" | "close" | "closeAll" => Some((action, n.parse().ok()?)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 핀_이름과_메뉴_id() {
        assert_eq!(label(3), "ink-pin-3");
        assert!(pin_url(3).ends_with("/pin/3"));
        assert_eq!(parse_menu_id("pin:closeAll:12"), Some(("closeAll", 12)));
        assert_eq!(parse_menu_id("pin:copyRgb:7"), Some(("copyRgb", 7)));
        assert_eq!(parse_menu_id("pin:hideAll:7"), Some(("hideAll", 7)));
        assert_eq!(parse_menu_id("pin:unknown:7"), None);
        assert_eq!(parse_menu_id("pin:copy:x"), None);
        assert_eq!(parse_menu_id("tray:quit"), None);
    }

    #[test]
    fn 저장소는_배율_가시성_텍스트_fit_상태를_관리한다() {
        let s = PinStore::default();
        s.put(
            1,
            PinEntry {
                kind: PinEntryKind::Image {
                    w: 4,
                    h: 2,
                    bgra: Arc::new(vec![0; 32]),
                    has_alpha: false,
                    encoded_png: None,
                },
                rect: PhysRect::new(0, 0, 4, 2),
                base_logical: (4.0, 2.0),
                zoom: 100,
                visible: true,
            },
        );
        s.set_zoom(1, 150);
        let v = view(&s, 1).unwrap();
        assert_eq!(
            v,
            PinView::Image {
                w: 4,
                h: 2,
                url: pin_url(1),
                zoom: 150,
                base_w: 4.0,
                base_h: 2.0,
                has_alpha: false,
            }
        );

        s.put(
            2,
            PinEntry {
                kind: PinEntryKind::Text {
                    display: "hello".into(),
                    truncated_lines: 0,
                    truncated_chars: false,
                    await_fit: true,
                },
                rect: PhysRect::new(0, 0, 200, 100),
                base_logical: (200.0, 100.0),
                zoom: 100,
                visible: false,
            },
        );
        assert_eq!(s.visible_ids(), vec![1]);
        s.finish_fit(2, (240.0, 64.0), PhysRect::new(10, 20, 240, 64));
        s.set_visible(2, true);
        let mut vis = s.visible_ids();
        vis.sort();
        assert_eq!(vis, vec![1, 2]);
        assert!(s.remove_if_present(1));
        assert!(!s.remove_if_present(1));
        assert!(view(&s, 1).is_none());
    }
}
