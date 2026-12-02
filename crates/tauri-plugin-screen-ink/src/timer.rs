//! 다중 독립 타이머 창(`ink-timer-*`), 계단식 배치, 캡처·녹화 제외 및 틱/종료음 조정(PRD §7.1~7.2).

use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, Runtime, State, WebviewUrl, WebviewWindow, WindowEvent};

pub const PREFIX: &str = "ink-timer-";
pub const EVT_POWER: &str = "screen-ink://system-power";
pub const EVT_AUDIO_OWNER: &str = "screen-ink://timer-audio-owner";
pub const EVT_CLOSE_ALL: &str = "screen-ink://timer-close-all";

const DEFAULT_W: f64 = 920.0;
const DEFAULT_H: f64 = 620.0;
const MIN_W: f64 = 220.0;
const MIN_H: f64 = 140.0;
const CASCADE_STEP: f64 = 32.0;
const END_SOUND_DEDUP_MS: u64 = 500;
const SHOW_FALLBACK_MS: u64 = 1500;

#[derive(Clone, Debug)]
pub struct TimerEntry {
    pub label: String,
    pub exclude_from_capture: bool,
    pub effective_exclude: bool,
    pub native_wid: Option<u32>,
    pub last_focus_seq: u64,
    pub has_active_session: bool,
    pub shown: bool,
}

#[derive(Default)]
struct TimerStoreInner {
    next_id: u64,
    closed_through_id: u64,
    focus_seq: u64,
    opening: bool,
    audio_owner: Option<String>,
    last_end_sound_at: Option<Instant>,
    entries: HashMap<String, TimerEntry>,
    ready_labels: HashSet<String>,
}

/// 열린 타이머 창 상태 및 오디오 소유권 저장소.
#[derive(Clone, Default)]
pub struct TimerStore(Arc<Mutex<TimerStoreInner>>);

impl TimerStore {
    pub fn effective_exclude(&self, label: &str) -> bool {
        self.lock().entries.get(label).is_some_and(|e| e.effective_exclude)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, TimerStoreInner> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn try_begin_open(&self) -> Option<u64> {
        let mut g = self.lock();
        if g.opening {
            return None;
        }
        g.opening = true;
        g.next_id += 1;
        Some(g.next_id)
    }

    fn finish_open(&self) {
        self.lock().opening = false;
    }

    // ID는 창 생성을 요청할 때 발급한다. 아직 등록되지 않은 창도 닫기 세대에 포함한다.
    fn begin_force_close(&self) {
        let mut g = self.lock();
        g.closed_through_id = g.next_id;
    }

    fn was_force_closed(&self, label: &str) -> bool {
        label.strip_prefix(PREFIX)
            .and_then(|suffix| suffix.parse::<u64>().ok())
            .is_some_and(|id| id <= self.lock().closed_through_id)
    }

    fn is_ready(&self, label: &str) -> bool {
        self.lock().ready_labels.contains(label)
    }

    /// `finish_timer_open_on_main`에서 위치·크롬 반영 후 호출. `timer_ready`가 먼저 도착했으면 `true`를 반환한다.
    fn register(&self, mut item: TimerEntry) -> bool {
        let mut g = self.lock();
        let ready_early = g.ready_labels.contains(&item.label);
        g.focus_seq += 1;
        let seq = g.focus_seq;
        item.last_focus_seq = seq;
        item.shown = ready_early;
        let lbl = item.label.clone();
        g.audio_owner = Some(lbl.clone());
        g.entries.insert(lbl, item);
        ready_early
    }

    /// `timer_ready` 도착 시 호출. 이미 `register`된 창이면 `(최초 표시 여부, audio_owner)`를 반환하고,
    /// 아직 `finish_timer_open_on_main` 이전이면 대기 집합에만 기록하고 `false`를 반환해 미배치 노출을 막는다.
    fn on_ready_arrived(&self, label: &str, effective: bool, wid: Option<u32>) -> (bool, Option<String>) {
        let mut g = self.lock();
        if g.audio_owner.is_none() {
            g.audio_owner = Some(label.to_string());
        }
        let owner = g.audio_owner.clone();
        g.ready_labels.insert(label.to_string());
        if let Some(e) = g.entries.get_mut(label) {
            e.effective_exclude = effective;
            e.native_wid = wid;
            let show_now = !e.shown;
            e.shown = true;
            (show_now, owner)
        } else {
            (false, owner)
        }
    }

    fn claim_fallback_show(&self, label: &str) -> bool {
        let mut g = self.lock();
        if let Some(e) = g.entries.get_mut(label) {
            if !e.shown {
                e.shown = true;
                return true;
            }
        }
        false
    }

    fn focus(&self, label: &str) -> Option<String> {
        let mut g = self.lock();
        g.focus_seq += 1;
        let seq = g.focus_seq;
        let e = g.entries.get_mut(label)?;
        e.last_focus_seq = seq;
        e.shown = true;
        g.audio_owner = Some(label.to_string());
        g.audio_owner.clone()
    }

    fn remove(&self, label: &str) -> Option<String> {
        let mut g = self.lock();
        g.ready_labels.remove(label);
        g.entries.remove(label);
        if g.audio_owner.as_deref() == Some(label) {
            g.audio_owner = g
                .entries
                .values()
                .max_by_key(|e| e.last_focus_seq)
                .map(|e| e.label.clone());
        }
        g.audio_owner.clone()
    }

    fn most_recent_label(&self) -> Option<String> {
        let g = self.lock();
        g.entries
            .values()
            .max_by_key(|e| e.last_focus_seq)
            .map(|e| e.label.clone())
    }

    fn most_recent_active_label(&self) -> Option<String> {
        let g = self.lock();
        g.entries
            .values()
            .filter(|e| e.has_active_session)
            .max_by_key(|e| e.last_focus_seq)
            .map(|e| e.label.clone())
    }

    fn set_active(&self, label: &str, active: bool) {
        if let Some(e) = self.lock().entries.get_mut(label) {
            e.has_active_session = active;
        }
    }

    fn ordered_labels(&self) -> Vec<String> {
        let g = self.lock();
        let mut list: Vec<&TimerEntry> = g.entries.values().collect();
        list.sort_by_key(|e| std::cmp::Reverse(e.last_focus_seq));
        list.into_iter().map(|e| e.label.clone()).collect()
    }

    fn claim_audio(&self, label: &str, kind: &str, now: Instant) -> AudioClaimResult {
        let mut g = self.lock();
        match kind {
            "tick" => {
                g.audio_owner = Some(label.to_string());
                AudioClaimResult {
                    allowed: true,
                    owner: g.audio_owner.clone(),
                }
            }
            "tick_check" => {
                if g.audio_owner.is_none() && g.entries.contains_key(label) {
                    g.audio_owner = Some(label.to_string());
                }
                AudioClaimResult {
                    allowed: g.audio_owner.as_deref() == Some(label),
                    owner: g.audio_owner.clone(),
                }
            }
            "end" => {
                let blocked = g
                    .last_end_sound_at
                    .is_some_and(|prev| now.saturating_duration_since(prev) < Duration::from_millis(END_SOUND_DEDUP_MS));
                if !blocked {
                    g.last_end_sound_at = Some(now);
                }
                AudioClaimResult {
                    allowed: !blocked,
                    owner: g.audio_owner.clone(),
                }
            }
            _ => AudioClaimResult {
                allowed: false,
                owner: g.audio_owner.clone(),
            },
        }
    }

    #[cfg(any(target_os = "macos", test))]
    fn macos_capture_lists(&self) -> (Vec<u32>, Vec<u32>) {
        let g = self.lock();
        let mut include = Vec::new();
        let mut exclude = Vec::new();
        for e in g.entries.values() {
            if let Some(wid) = e.native_wid {
                if e.effective_exclude {
                    exclude.push(wid);
                } else {
                    include.push(wid);
                }
            }
        }
        (include, exclude)
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimerReadyInfo {
    pub window_label: String,
    pub exclude_requested: bool,
    pub exclude_effective: bool,
    pub audio_owner: Option<String>,
    pub platform: &'static str,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureExcludeResult {
    pub requested: bool,
    pub effective: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimerRect {
    pub label: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub phys_x: f64,
    pub phys_y: f64,
    pub phys_w: f64,
    pub phys_h: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioClaimResult {
    pub allowed: bool,
    pub owner: Option<String>,
}

fn platform_name() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(windows) {
        "windows"
    } else {
        "other"
    }
}

fn emit_to_all_timers<R: Runtime, S: Serialize + Clone>(app: &AppHandle<R>, event: &str, payload: S) {
    for label in app.webview_windows().keys() {
        if label.starts_with(PREFIX) {
            let _ = app.emit_to(label, event, payload.clone());
        }
    }
}

fn apply_window_capture_exclude<R: Runtime>(win: &WebviewWindow<R>, exclude: bool) -> (bool, Option<u32>) {
    #[cfg(target_os = "macos")]
    let wid = win
        .ns_window()
        .ok()
        .and_then(ink_platform_macos::window::window_number);
    #[cfg(not(target_os = "macos"))]
    let wid = None;

    if crate::qa_capturable() {
        return (false, wid);
    }

    #[cfg(target_os = "macos")]
    let effective = win
        .ns_window()
        .is_ok_and(|ns| ink_platform_macos::window::set_capture_excluded(ns, exclude));
    #[cfg(windows)]
    let effective = win
        .hwnd()
        .is_ok_and(|h| ink_platform_windows::events::exclude_from_capture(h.0 as isize, exclude));
    #[cfg(all(not(target_os = "macos"), not(windows)))]
    let effective = false;

    (effective, wid)
}

fn apply_capture_exclude_all_on_main<R: Runtime>(app: &AppHandle<R>, store: &TimerStore, exclude: bool) -> (bool, usize) {
    let mut effective_any = true;
    let mut count = 0usize;
    let mut g = store.lock();
    for (lbl, w) in app.webview_windows() {
        if !lbl.starts_with(PREFIX) {
            continue;
        }
        let (eff, wid) = apply_window_capture_exclude(&w, exclude);
        count += 1;
        effective_any &= eff;
        if let Some(e) = g.entries.get_mut(&lbl) {
            e.exclude_from_capture = exclude;
            e.effective_exclude = eff;
            e.native_wid = wid;
        }
    }
    drop(g);
    sync_platform_capture_lists(store);
    if count == 0 {
        effective_any = !crate::qa_capturable();
    }
    (effective_any, count)
}

/// 설정 변경(`timer.excludeFromCapture`) 등 창 밖에서 호출될 때 열린 모든 타이머 창에 캡처 제외를 일괄 적용한다.
pub fn apply_capture_exclude_all<R: Runtime>(app: &AppHandle<R>, exclude: bool) {
    let h = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(store) = h.try_state::<TimerStore>() {
            let _ = apply_capture_exclude_all_on_main(&h, &store, exclude);
        }
    });
}

fn sync_platform_capture_lists(store: &TimerStore) {
    #[cfg(target_os = "macos")]
    {
        let (include_wids, exclude_wids) = store.macos_capture_lists();
        ink_platform_macos::capture::set_timer_capture_windows(include_wids);
        ink_platform_macos::recorder::set_timer_recorder_exclude_windows(exclude_wids);
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = store;
    }
}

fn default_exclude_setting<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.try_state::<crate::Ink>()
        .map(|ink| ink.lock().settings().bool("timer.excludeFromCapture"))
        .unwrap_or(false)
}

#[cfg(not(windows))]
fn cascade_origin_logical<R: Runtime>(app: &AppHandle<R>, anchor_label: Option<&str>) -> Option<(f64, f64)> {
    let anchor = anchor_label.and_then(|l| app.get_webview_window(l))?;
    let scale = anchor.scale_factor().ok()?.max(0.5);
    let pos = anchor.outer_position().ok()?;
    let cur_x = pos.x as f64 / scale;
    let cur_y = pos.y as f64 / scale;
    let mon = anchor
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| app.primary_monitor().ok().flatten())?;
    let mscale = mon.scale_factor().max(0.5);
    let wa = mon.work_area();
    let wa_x = wa.position.x as f64 / mscale;
    let wa_y = wa.position.y as f64 / mscale;
    let wa_w = wa.size.width as f64 / mscale;
    let wa_h = wa.size.height as f64 / mscale;
    Some(clamp_cascade((cur_x, cur_y), (DEFAULT_W, DEFAULT_H), (wa_x, wa_y, wa_w, wa_h)))
}

#[cfg(windows)]
fn cascade_origin_physical<R: Runtime>(app: &AppHandle<R>, anchor_label: Option<&str>) -> Option<(i32, i32)> {
    let anchor = anchor_label.and_then(|l| app.get_webview_window(l))?;
    let pos = anchor.outer_position().ok()?;
    let mon = anchor
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| app.primary_monitor().ok().flatten())?;
    let mscale = mon.scale_factor().max(0.5);
    let wa = mon.work_area();
    let step = CASCADE_STEP * mscale;
    let win_w = DEFAULT_W * mscale;
    let win_h = DEFAULT_H * mscale;
    let (nx, ny) = clamp_cascade_step(
        (pos.x as f64, pos.y as f64),
        (win_w, win_h),
        (wa.position.x as f64, wa.position.y as f64, wa.size.width as f64, wa.size.height as f64),
        step,
        48.0 * mscale,
    );
    Some((nx.round() as i32, ny.round() as i32))
}

#[cfg(any(not(windows), test))]
fn clamp_cascade(cur: (f64, f64), win: (f64, f64), work: (f64, f64, f64, f64)) -> (f64, f64) {
    clamp_cascade_step(cur, win, work, CASCADE_STEP, 48.0)
}

fn clamp_cascade_step(cur: (f64, f64), win: (f64, f64), work: (f64, f64, f64, f64), step: f64, wrap_pad: f64) -> (f64, f64) {
    let (cur_x, cur_y) = cur;
    let (win_w, win_h) = win;
    let (wa_x, wa_y, wa_w, wa_h) = work;
    let max_x = (wa_x + wa_w - win_w).max(wa_x);
    let max_y = (wa_y + wa_h - win_h).max(wa_y);
    let mut nx = cur_x + step;
    let mut ny = cur_y + step;
    if nx > max_x || ny > max_y {
        nx = wa_x + wrap_pad;
        ny = wa_y + wrap_pad;
    }
    (nx.clamp(wa_x, max_x), ny.clamp(wa_y, max_y))
}

fn focus_existing<R: Runtime>(app: &AppHandle<R>, w: &WebviewWindow<R>, store: &TimerStore) {
    crate::chrome::apply_timer_chrome(w, crate::chrome::is_dark_for_app(app));
    let _ = w.unminimize();
    let _ = w.show();
    let _ = w.set_focus();
    if let Some(owner) = store.focus(w.label()) {
        emit_to_all_timers(app, EVT_AUDIO_OWNER, serde_json::json!({ "owner": owner }));
    }
}

fn build_timer_webview<R: Runtime>(
    app: &AppHandle<R>,
    label: &str,
    url: &str,
    title: &str,
    logical_origin: Option<(f64, f64)>,
    phys_origin: Option<(i32, i32)>,
) -> tauri::Result<WebviewWindow<R>> {
    let mut builder = crate::app_window(app, label, WebviewUrl::App(url.into()))
        .title(title)
        .inner_size(DEFAULT_W, DEFAULT_H)
        .min_inner_size(MIN_W, MIN_H)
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

    #[cfg(not(windows))]
    {
        let _ = phys_origin;
        if let Some((cx, cy)) = logical_origin {
            builder = builder.position(cx, cy);
        } else {
            builder = builder.center();
        }
    }
    #[cfg(windows)]
    {
        let _ = logical_origin;
        if phys_origin.is_none() {
            builder = builder.center();
        }
    }

    builder.build()
}

#[allow(clippy::too_many_arguments)]
fn finish_timer_open_on_main<R: Runtime>(
    app: &AppHandle<R>,
    store: &TimerStore,
    label: String,
    action: &'static str,
    dark: bool,
    exclude_default: bool,
    phys_origin: Option<(i32, i32)>,
    built: tauri::Result<WebviewWindow<R>>,
) {
    store.finish_open();
    #[cfg(not(windows))]
    let _ = phys_origin;
    match built {
        Ok(w) => {
            if store.was_force_closed(&label) {
                store.remove(&label);
                let _ = w.destroy();
                return;
            }
            #[cfg(windows)]
            if let Some((px, py)) = phys_origin {
                let _ = w.set_position(tauri::PhysicalPosition::new(px, py));
            }
            crate::chrome::apply_timer_chrome(&w, dark);
            // 창을 만드는 동안 사용자가 '캡처 제외'를 바꿨을 수 있으니 빌드 전에 복사한 값 대신 지금 값을 쓴다
            // (서비스를 못 읽으면 빌드 전 값).
            let exclude_default = app
                .try_state::<crate::Ink>()
                .map(|ink| ink.lock().settings().bool("timer.excludeFromCapture"))
                .unwrap_or(exclude_default);
            let (effective, native_wid) = apply_window_capture_exclude(&w, exclude_default);
            let show_now = store.register(TimerEntry {
                label: label.clone(),
                exclude_from_capture: exclude_default,
                effective_exclude: effective,
                native_wid,
                last_focus_seq: 0,
                has_active_session: false,
                shown: false,
            });
            sync_platform_capture_lists(store);
            emit_to_all_timers(app, EVT_AUDIO_OWNER, serde_json::json!({ "owner": &label }));
            crate::telemetry::record_app(
                app,
                ink_app::TelemetryEvent::activity("timer_window_action", Some("timer")).prop("action", action),
            );

            let app_ev = app.clone();
            let store_ev = store.clone();
            let lbl_ev = label.clone();
            w.on_window_event(move |e| match e {
                WindowEvent::Focused(true) => {
                    if let Some(owner) = store_ev.focus(&lbl_ev) {
                        emit_to_all_timers(&app_ev, EVT_AUDIO_OWNER, serde_json::json!({ "owner": owner }));
                    }
                }
                WindowEvent::Destroyed => {
                    if let Some(sls) = app_ev.try_state::<crate::surfaces::SelfLayoutStore>() {
                        sls.remove_label(&lbl_ev);
                    }
                    let next_owner = store_ev.remove(&lbl_ev);
                    sync_platform_capture_lists(&store_ev);
                    emit_to_all_timers(&app_ev, EVT_AUDIO_OWNER, serde_json::json!({ "owner": next_owner }));
                }
                _ => {}
            });

            if show_now {
                let _ = w.show();
                let _ = w.set_focus();
            } else {
                let app_fb = app.clone();
                let store_fb = store.clone();
                let lbl_fb = label;
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(SHOW_FALLBACK_MS)).await;
                    let h = app_fb.clone();
                    let _ = app_fb.run_on_main_thread(move || {
                        if !store_fb.was_force_closed(&lbl_fb) && store_fb.claim_fallback_show(&lbl_fb) {
                            if let Some(w_fb) = h.get_webview_window(&lbl_fb) {
                                let _ = w_fb.show();
                                let _ = w_fb.set_focus();
                            }
                        }
                    });
                });
            }
        }
        Err(e) => {
            store.remove(&label);
            log::warn!("timer window open failed: {e}");
        }
    }
}

fn open_new_on_main<R: Runtime>(app: &AppHandle<R>, action: &'static str) {
    let Some(store) = app.try_state::<TimerStore>() else { return };
    let store = store.inner().clone();
    let Some(id) = store.try_begin_open() else {
        return;
    };
    let anchor = store
        .ordered_labels()
        .into_iter()
        .find(|lbl| app.get_webview_window(lbl).is_some());
    let label = format!("{PREFIX}{id}");
    let url = format!("index.html?view=timer&id={id}");
    let title = crate::tr(app, "plugin.window.timer");
    let dark = crate::chrome::is_dark_for_app(app);
    let exclude_default = default_exclude_setting(app);

    #[cfg(not(windows))]
    let logical_origin = cascade_origin_logical(app, anchor.as_deref());
    #[cfg(windows)]
    let logical_origin: Option<(f64, f64)> = None;

    #[cfg(windows)]
    let phys_origin = cascade_origin_physical(app, anchor.as_deref());
    #[cfg(not(windows))]
    let phys_origin: Option<(i32, i32)> = None;

    #[cfg(target_os = "macos")]
    {
        let built = build_timer_webview(app, &label, &url, &title, logical_origin, phys_origin);
        finish_timer_open_on_main(app, &store, label, action, dark, exclude_default, phys_origin, built);
    }
    #[cfg(not(target_os = "macos"))]
    {
        // Windows WebView2는 메인 스레드 콜백 내부에서 동기 `builder.build()` 호출 시 재진입 교착이 발생할 수 있으므로
        // 백그라운드 스레드에서 창을 생성한 뒤 메인 스레드에서 등록·배치·이벤트 연결을 마무리한다.
        let app_bg = app.clone();
        let store_bg = store.clone();
        if std::thread::Builder::new()
            .name("shookshok-timer-open".into())
            .spawn(move || {
                let built = build_timer_webview(&app_bg, &label, &url, &title, logical_origin, phys_origin);
                let app_done = app_bg.clone();
                let store_done = store_bg.clone();
                if app_bg
                    .run_on_main_thread(move || {
                        finish_timer_open_on_main(&app_done, &store_done, label, action, dark, exclude_default, phys_origin, built);
                    })
                    .is_err()
                {
                    store_bg.finish_open();
                }
            })
            .is_err()
        {
            store.finish_open();
        }
    }
}

/// 이미 열린 타이머가 있으면 가장 최근 창을 복원·포커스하고, 없으면 새로 연다(`⌥4`·트레이 공통).
pub fn open_or_focus<R: Runtime>(app: &AppHandle<R>) {
    let h = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(store) = h.try_state::<TimerStore>() else { return };
        let store = store.inner().clone();
        if let Some(lbl) = store.ordered_labels().into_iter().find(|l| h.get_webview_window(l).is_some()) {
            if let Some(w) = h.get_webview_window(&lbl) {
                focus_existing(&h, &w, &store);
                crate::telemetry::record_app(
                    &h,
                    ink_app::TelemetryEvent::activity("timer_window_action", Some("timer")).prop("action", "open"),
                );
                return;
            }
        }
        open_new_on_main(&h, "open");
    });
}

/// 기존 창과 겹치지 않는 계단식 위치에 새 독립 타이머 창을 연다.
pub fn open_new<R: Runtime>(app: &AppHandle<R>) {
    let h = app.clone();
    let _ = app.run_on_main_thread(move || open_new_on_main(&h, "new"));
}

fn force_close_on_main<R: Runtime>(app: &AppHandle<R>, store: &TimerStore) {
    store.begin_force_close();
    for (label, window) in app.webview_windows() {
        if !label.starts_with(PREFIX) {
            continue;
        }
        if store.is_ready(&label) {
            let _ = app.emit_to(&label, EVT_CLOSE_ALL, serde_json::json!({ "promptOwner": null, "force": true }));
        } else {
            let _ = window.destroy();
        }
    }
}

/// 열린 모든 타이머 창에 일괄 닫기 요청 이벤트를 보낸다(활성 창이 있으면 확인 후 일괄 종료, 없으면 즉시 종료).
pub fn close_all<R: Runtime>(app: &AppHandle<R>) {
    let h = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(store) = h.try_state::<TimerStore>() else { return };
        let any_label = store.most_recent_label();
        if any_label.is_some() {
            crate::telemetry::record_app(
                &h,
                ink_app::TelemetryEvent::activity("timer_window_action", Some("timer")).prop("action", "close_all"),
            );
        }
        if let Some(active_lbl) = store
            .most_recent_active_label()
            .filter(|lbl| h.get_webview_window(lbl).is_some())
        {
            if let Some(w) = h.get_webview_window(&active_lbl) {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
            let _ = h.emit_to(&active_lbl, EVT_CLOSE_ALL, serde_json::json!({ "promptOwner": active_lbl, "force": false }));
        } else {
            force_close_on_main(&h, &store);
        }
    });
}

/// 절전 복귀 시 모든 타이머 창에 monotonic 시계 오차 보정·알람 복구 이벤트를 보낸다.
pub fn on_system_resume<R: Runtime>(app: &AppHandle<R>) {
    emit_to_all_timers(app, EVT_POWER, serde_json::json!({ "kind": "resume" }));
}

/// 테마·시스템 이벤트 복구 뒤 열린 타이머 창의 네이티브 크롬을 동기화한다.
pub fn sync_theme<R: Runtime>(app: &AppHandle<R>, dark: bool) {
    for (label, w) in app.webview_windows() {
        if label.starts_with(PREFIX) {
            crate::chrome::apply_timer_chrome(&w, dark);
        }
    }
}

fn ensure_timer_label(window: &WebviewWindow<impl Runtime>) -> Result<String, String> {
    let lbl = window.label().to_string();
    if !lbl.starts_with(PREFIX) {
        return Err("timer command called from non-timer window".into());
    }
    Ok(lbl)
}

#[tauri::command]
pub async fn timer_ready<R: Runtime>(
    app: AppHandle<R>,
    window: WebviewWindow<R>,
    store: State<'_, TimerStore>,
) -> Result<TimerReadyInfo, String> {
    let label = ensure_timer_label(&window)?;
    let store_c = store.inner().clone();
    let lbl_c = label.clone();
    crate::on_main_thread(&app, move |h| {
        let Some(w) = h.get_webview_window(&lbl_c) else {
            return Err("timer window gone".to_string());
        };
        if store_c.was_force_closed(&lbl_c) {
            let _ = w.destroy();
            return Err("timer window closed".into());
        }
        let default_exclude = default_exclude_setting(h);
        let (requested, is_registered) = {
            let g = store_c.lock();
            let entry = g.entries.get(&lbl_c);
            (
                entry.map(|e| e.exclude_from_capture).unwrap_or(default_exclude),
                entry.is_some(),
            )
        };
        let (effective, wid) = apply_window_capture_exclude(&w, requested);
        let (should_show, owner) = store_c.on_ready_arrived(&lbl_c, effective, wid);
        if is_registered {
            sync_platform_capture_lists(&store_c);
        }
        if should_show {
            let _ = w.show();
            let _ = w.set_focus();
        }
        Ok(TimerReadyInfo {
            window_label: lbl_c,
            exclude_requested: requested,
            exclude_effective: effective,
            audio_owner: owner,
            platform: platform_name(),
        })
    })
    .await?
}

#[tauri::command]
pub async fn timer_set_capture_exclude<R: Runtime>(
    app: AppHandle<R>,
    window: WebviewWindow<R>,
    store: State<'_, TimerStore>,
    exclude: bool,
) -> Result<CaptureExcludeResult, String> {
    let _ = ensure_timer_label(&window)?;
    let store_c = store.inner().clone();
    crate::on_main_thread(&app, move |h| {
        let (effective, _) = apply_capture_exclude_all_on_main(h, &store_c, exclude);
        crate::telemetry::record_app(
            h,
            ink_app::TelemetryEvent::activity("timer_window_action", Some("timer"))
                .prop("action", if exclude { "capture_exclude_on" } else { "capture_exclude_off" }),
        );
        Ok(CaptureExcludeResult {
            requested: exclude,
            effective,
        })
    })
    .await?
}

#[tauri::command]
pub async fn timer_other_rects<R: Runtime>(
    app: AppHandle<R>,
    window: WebviewWindow<R>,
) -> Result<Vec<TimerRect>, String> {
    let me = ensure_timer_label(&window)?;
    crate::on_main_thread(&app, move |h| {
        let mut out = Vec::new();
        for (lbl, w) in h.webview_windows() {
            if !lbl.starts_with(PREFIX) || lbl == me {
                continue;
            }
            let Ok(scale) = w.scale_factor() else { continue };
            let scale = scale.max(0.5);
            let (Ok(pos), Ok(size)) = (w.outer_position(), w.outer_size()) else { continue };
            out.push(TimerRect {
                label: lbl,
                x: pos.x as f64 / scale,
                y: pos.y as f64 / scale,
                width: size.width as f64 / scale,
                height: size.height as f64 / scale,
                phys_x: pos.x as f64,
                phys_y: pos.y as f64,
                phys_w: size.width as f64,
                phys_h: size.height as f64,
            });
        }
        out
    })
    .await
}

#[tauri::command]
pub fn timer_claim_audio<R: Runtime>(
    app: AppHandle<R>,
    window: WebviewWindow<R>,
    store: State<'_, TimerStore>,
    kind: String,
) -> Result<AudioClaimResult, String> {
    let label = ensure_timer_label(&window)?;
    let res = store.claim_audio(&label, &kind, Instant::now());
    if kind == "tick" {
        if let Some(ref owner) = res.owner {
            emit_to_all_timers(&app, EVT_AUDIO_OWNER, serde_json::json!({ "owner": owner }));
        }
    }
    Ok(res)
}

#[tauri::command]
pub fn timer_set_active<R: Runtime>(
    window: WebviewWindow<R>,
    store: State<'_, TimerStore>,
    active: bool,
) -> Result<(), String> {
    let label = ensure_timer_label(&window)?;
    store.set_active(&label, active);
    Ok(())
}

#[tauri::command]
pub async fn timer_force_close_all<R: Runtime>(app: AppHandle<R>) -> Result<(), String> {
    crate::on_main_thread(&app, |h| {
        force_close_on_main(h, &h.state::<TimerStore>());
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(lbl: &str, wid: u32, exclude: bool) -> TimerEntry {
        TimerEntry {
            label: lbl.into(),
            exclude_from_capture: exclude,
            effective_exclude: exclude,
            native_wid: Some(wid),
            last_focus_seq: 0,
            has_active_session: false,
            shown: false,
        }
    }

    #[test]
    fn 타이머_초기화전_강제_일괄닫기_세대_정합() {
        let store = TimerStore::default();
        let id = store.try_begin_open().unwrap();
        let label = format!("{PREFIX}{id}");
        store.register(entry(&label, 100, false));
        store.finish_open();
        assert!(store.claim_fallback_show(&label));
        assert!(!store.is_ready(&label));
        let pending = format!("{PREFIX}{}", store.try_begin_open().unwrap());
        store.begin_force_close();
        assert!(store.was_force_closed(&label));
        assert!(store.was_force_closed(&pending));
        store.finish_open();
        let next = format!("{PREFIX}{}", store.try_begin_open().unwrap());
        assert!(!store.was_force_closed(&next));
        store.register(entry(&next, 101, false));
        store.on_ready_arrived(&next, true, Some(101));
        assert!(store.is_ready(&next));
    }

    #[test]
    fn 타이머_저장소_포커스_삭제_오디오_소유권_전환() {
        let store = TimerStore::default();
        store.register(entry("ink-timer-1", 101, false));
        store.register(entry("ink-timer-2", 102, true));
        assert_eq!(store.most_recent_label().as_deref(), Some("ink-timer-2"));
        assert!(store.claim_audio("ink-timer-2", "tick_check", Instant::now()).allowed);
        assert!(!store.claim_audio("ink-timer-1", "tick_check", Instant::now()).allowed);

        assert!(store.claim_audio("ink-timer-1", "tick", Instant::now()).allowed);
        assert!(store.claim_audio("ink-timer-1", "tick_check", Instant::now()).allowed);
        assert!(!store.claim_audio("ink-timer-2", "tick_check", Instant::now()).allowed);

        let (inc, exc) = store.macos_capture_lists();
        assert_eq!(inc, vec![101]);
        assert_eq!(exc, vec![102]);

        let next = store.remove("ink-timer-1");
        assert_eq!(next.as_deref(), Some("ink-timer-2"));
    }

    #[test]
    fn 캡처_제외_목록은_effective_exclude를_기준으로_분류하고_활성_확인_창을_고른다() {
        let store = TimerStore::default();
        store.register(TimerEntry {
            label: "ink-timer-1".into(),
            exclude_from_capture: true,
            effective_exclude: false,
            native_wid: Some(201),
            last_focus_seq: 0,
            has_active_session: false,
            shown: false,
        });
        store.register(entry("ink-timer-2", 202, true));
        let (inc, exc) = store.macos_capture_lists();
        assert_eq!(inc, vec![201]);
        assert_eq!(exc, vec![202]);

        assert!(store.most_recent_active_label().is_none());
        store.set_active("ink-timer-1", true);
        assert_eq!(store.most_recent_active_label().as_deref(), Some("ink-timer-1"));
        store.set_active("ink-timer-2", true);
        assert_eq!(store.most_recent_active_label().as_deref(), Some("ink-timer-2"));
    }

    #[test]
    fn 동시_종료음은_500ms_이내_1회만_허용한다() {
        let store = TimerStore::default();
        store.register(entry("ink-timer-1", 101, false));
        store.register(entry("ink-timer-2", 102, false));
        let t0 = Instant::now();
        assert!(store.claim_audio("ink-timer-1", "end", t0).allowed);
        assert!(!store.claim_audio("ink-timer-2", "end", t0 + Duration::from_millis(200)).allowed);
        assert!(store.claim_audio("ink-timer-2", "end", t0 + Duration::from_millis(550)).allowed);
    }

    #[test]
    fn 계단식_좌표는_작업영역_밖으로_넘치지_않는다() {
        let (x, y) = clamp_cascade((1050.0, 480.0), (920.0, 620.0), (0.0, 0.0, 1920.0, 1080.0));
        assert!(x <= 1000.0 && y <= 460.0);
    }

    #[test]
    fn 타이머_창_생성중에는_중복_생성을_막고_완료후_다음_번호를_발급한다() {
        let store = TimerStore::default();
        assert_eq!(store.try_begin_open(), Some(1));
        assert_eq!(store.try_begin_open(), None);
        store.finish_open();
        assert_eq!(store.try_begin_open(), Some(2));
        store.finish_open();
    }

    #[test]
    fn timer_ready와_register_도착_순서_역전_및_폴백_표시_직렬화() {
        let store = TimerStore::default();

        // 1) 정상 순서: register -> timer_ready (register 시점엔 숨김 유지, ready에서 1회 표시, 폴백은 무시)
        assert!(!store.register(entry("ink-timer-1", 101, false)));
        let (show_on_ready, owner) = store.on_ready_arrived("ink-timer-1", true, Some(101));
        assert!(show_on_ready);
        assert_eq!(owner.as_deref(), Some("ink-timer-1"));
        assert!(store.effective_exclude("ink-timer-1"));
        assert!(!store.claim_fallback_show("ink-timer-1"));

        // 2) 역전 레이스: timer_ready -> register (ready에서는 미표시, register 완료 시점에 즉시 표시)
        let (show_early, owner2) = store.on_ready_arrived("ink-timer-2", true, Some(102));
        assert!(!show_early);
        assert_eq!(owner2.as_deref(), Some("ink-timer-1"));
        assert!(store.register(entry("ink-timer-2", 102, true)));
        assert!(!store.claim_fallback_show("ink-timer-2"));

        // 3) IPC 누락 시 1.5초 폴백이 정확히 1회만 창을 띄우고, 이미 닫힌 창은 띄우지 않는다
        assert!(!store.register(entry("ink-timer-3", 103, false)));
        assert!(store.claim_fallback_show("ink-timer-3"));
        assert!(!store.claim_fallback_show("ink-timer-3"));

        assert!(!store.register(entry("ink-timer-4", 104, false)));
        store.remove("ink-timer-4");
        assert!(!store.claim_fallback_show("ink-timer-4"));
    }
}
