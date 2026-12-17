//! 다중 독립 타이머 창(`ink-timer-*`), 계단식 배치, 캡처·녹화 제외 및 틱/종료음 조정(PRD §7.1~7.2).

use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, Runtime, State, WebviewUrl, WebviewWindow, WindowEvent};

pub const PREFIX: &str = "ink-timer-";
#[cfg(any(windows, target_os = "macos"))]
pub const EVT_POWER: &str = "screen-ink://system-power";
pub const EVT_AUDIO_OWNER: &str = "screen-ink://timer-audio-owner";
pub const EVT_CLOSE_ALL: &str = "screen-ink://timer-close-all";
pub const EVT_MODE_CHANGED: &str = "screen-ink://timer-mode-changed";

/// 처음 열리는 크기. 화면 쪽 `DEFAULT_NORMAL_BOUNDS`(`windowBounds.js`)와 같아야 한다.
pub(crate) const DEFAULT_W: f64 = 720.0;
pub(crate) const DEFAULT_H: f64 = 490.0;
pub(crate) const MIN_W: f64 = 220.0;
pub(crate) const MIN_H: f64 = 124.0;
const CASCADE_STEP: f64 = 32.0;
const END_SOUND_DEDUP_MS: u64 = 500;
const SHOW_FALLBACK_MS: u64 = 1500;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TimerWindowMode {
    #[default]
    Normal,
    Widget,
    Maximized,
    Fullscreen,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SavedTimerFrame {
    pub phys_x: i32,
    pub phys_y: i32,
    pub phys_w: i32,
    pub phys_h: i32,
    pub log_x: f64,
    pub log_y: f64,
    pub log_w: f64,
    pub log_h: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogicalBoundsInput {
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimerModeResult {
    pub mode: TimerWindowMode,
    pub pre_expand_mode: TimerWindowMode,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub always_on_top: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimerBoundsPayload {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DragExpandRestore {
    pub target_mode: TimerWindowMode,
    pub saved_frame: Option<SavedTimerFrame>,
    pub always_on_top: bool,
}

#[derive(Clone, Debug)]
pub struct TimerEntry {
    pub label: String,
    pub exclude_from_capture: bool,
    pub effective_exclude: bool,
    pub native_wid: Option<u32>,
    pub last_focus_seq: u64,
    pub has_active_session: bool,
    pub shown: bool,
    pub window_mode: TimerWindowMode,
    pub pre_expand_mode: TimerWindowMode,
    pub saved_normal_frame: Option<SavedTimerFrame>,
    pub saved_widget_frame: Option<SavedTimerFrame>,
    pub pre_fullscreen_always_on_top: Option<bool>,
    pub always_on_top: bool,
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

/// 열린 타이머 창 상태 및 오디오 소유권·드래그·리사이즈 저장소.
#[derive(Clone, Default)]
pub struct TimerStore {
    inner: Arc<Mutex<TimerStoreInner>>,
    pub(crate) drags: crate::timer_drag::TimerDragSessions,
    pub(crate) resizes: crate::timer_resize::TimerResizeSessions,
}

impl TimerStore {
    pub fn effective_exclude(&self, label: &str) -> bool {
        self.lock().entries.get(label).is_some_and(|e| e.effective_exclude)
    }

    #[cfg(target_os = "macos")]
    pub(crate) fn update_native_wid(&self, label: &str, wid: Option<u32>) {
        if let Some(e) = self.lock().entries.get_mut(label) {
            e.native_wid = wid;
        }
    }

    pub(crate) fn window_mode(&self, label: &str) -> TimerWindowMode {
        self.lock()
            .entries
            .get(label)
            .map_or(TimerWindowMode::Normal, |e| e.window_mode)
    }

    pub(crate) fn is_expanded(&self, label: &str) -> bool {
        matches!(
            self.window_mode(label),
            TimerWindowMode::Maximized | TimerWindowMode::Fullscreen
        )
    }

    pub(crate) fn always_on_top(&self, label: &str) -> bool {
        self.lock()
            .entries
            .get(label)
            .is_some_and(|e| e.always_on_top)
    }

    pub(crate) fn record_frame_if_not_expanded(&self, label: &str, frame: SavedTimerFrame) {
        if let Some(e) = self.lock().entries.get_mut(label) {
            match e.window_mode {
                TimerWindowMode::Normal => e.saved_normal_frame = Some(frame),
                TimerWindowMode::Widget => e.saved_widget_frame = Some(frame),
                TimerWindowMode::Maximized | TimerWindowMode::Fullscreen => {}
            }
        }
    }

    pub(crate) fn take_expand_restore_for_drag(&self, label: &str) -> Option<DragExpandRestore> {
        let mut g = self.lock();
        let e = g.entries.get_mut(label)?;
        if !matches!(e.window_mode, TimerWindowMode::Maximized | TimerWindowMode::Fullscreen) {
            return None;
        }
        let target_mode = if matches!(e.pre_expand_mode, TimerWindowMode::Widget) {
            TimerWindowMode::Widget
        } else {
            TimerWindowMode::Normal
        };
        if e.window_mode == TimerWindowMode::Fullscreen {
            if let Some(prev_aot) = e.pre_fullscreen_always_on_top.take() {
                e.always_on_top = prev_aot;
            }
        }
        e.window_mode = target_mode;
        let saved_frame = match target_mode {
            TimerWindowMode::Widget => e.saved_widget_frame.or(e.saved_normal_frame),
            _ => e.saved_normal_frame,
        };
        Some(DragExpandRestore {
            target_mode,
            saved_frame,
            always_on_top: e.always_on_top,
        })
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, TimerStoreInner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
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

/// OS API 결과와 요청/QA 플래그를 합쳐 실제 캡처 제외 적용 여부를 결정한다.
/// 사용자가 제외를 껐으면 OS 호출(`setSharingType(1)`/`SetWindowDisplayAffinity(NONE)`)이 성공해도 `false`여야 한다.
pub(crate) fn resolve_effective_exclude(requested: bool, qa_capturable: bool, api_ok: bool) -> bool {
    if qa_capturable || !requested {
        false
    } else {
        api_ok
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
    let api_ok = win
        .ns_window()
        .is_ok_and(|ns| ink_platform_macos::window::set_capture_excluded(ns, exclude));
    #[cfg(windows)]
    let api_ok = win
        .hwnd()
        .is_ok_and(|h| ink_platform_windows::events::exclude_from_capture(h.0 as isize, exclude));
    #[cfg(all(not(target_os = "macos"), not(windows)))]
    let api_ok = {
        let _ = win;
        false
    };

    (resolve_effective_exclude(exclude, false, api_ok), wid)
}

fn apply_capture_exclude_all_on_main<R: Runtime>(app: &AppHandle<R>, store: &TimerStore, exclude: bool) -> (bool, usize) {
    let qa = crate::qa_capturable();
    let mut all_api_ok = true;
    let mut count = 0usize;
    let mut g = store.lock();
    for (lbl, w) in app.webview_windows() {
        if !lbl.starts_with(PREFIX) {
            continue;
        }
        let (eff, wid) = apply_window_capture_exclude(&w, exclude);
        count += 1;
        if exclude {
            all_api_ok &= eff;
        }
        if let Some(e) = g.entries.get_mut(&lbl) {
            e.exclude_from_capture = exclude;
            e.effective_exclude = eff;
            e.native_wid = wid;
        }
    }
    drop(g);
    sync_platform_capture_lists(store);
    let effective = if exclude {
        if count == 0 {
            !qa
        } else {
            resolve_effective_exclude(true, qa, all_api_ok)
        }
    } else {
        false
    };
    (effective, count)
}

/// 타이머 창을 표시·포커스하고 macOS에서는 표시 직후 확정된 `windowNumber`를 캡처 목록에 즉시 동기화한다.
fn show_and_sync_timer_window<R: Runtime>(w: &WebviewWindow<R>, store: &TimerStore, label: &str) {
    let _ = w.unminimize();
    let _ = w.show();
    let _ = w.set_focus();
    #[cfg(target_os = "macos")]
    {
        let wid = w
            .ns_window()
            .ok()
            .and_then(ink_platform_macos::window::window_number);
        if let Some(id) = wid {
            store.update_native_wid(label, Some(id));
        }
        sync_platform_capture_lists(store);
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = store;
        let _ = label;
    }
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
    let expanded = store.is_expanded(w.label());
    crate::chrome::apply_timer_chrome_for_mode(w, crate::chrome::is_dark_for_app(app), expanded);
    show_and_sync_timer_window(w, store, w.label());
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
    // Windows: Class B 투명 캔버스(resizable=false, shadow=false, transparent=true)로 WS_THICKFRAME 유령 테두리 0px.
    // macOS: 보더리스 transparent + CALayer cornerRadius=20 + OS 네이티브 그림자, 타이틀바·리사이즈는 Rust가 전담.
    let mut builder = crate::app_window(app, label, WebviewUrl::App(url.into()))
        .title(title)
        .inner_size(DEFAULT_W, DEFAULT_H)
        // 낮은 해상도·높은 배율 화면에서는 작업 영역에 맞춰 줄인다.
        .prevent_overflow()
        .resizable(false)
        .minimizable(true)
        .maximizable(false)
        .decorations(false)
        .transparent(true)
        .visible(false);

    #[cfg(target_os = "macos")]
    {
        builder = builder.shadow(true).accept_first_mouse(true);
    }
    #[cfg(not(target_os = "macos"))]
    {
        builder = builder.shadow(false);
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
            let initial_frame = capture_saved_frame(&w);
            let show_now = store.register(TimerEntry {
                label: label.clone(),
                exclude_from_capture: exclude_default,
                effective_exclude: effective,
                native_wid,
                last_focus_seq: 0,
                has_active_session: false,
                shown: false,
                window_mode: TimerWindowMode::Normal,
                pre_expand_mode: TimerWindowMode::Normal,
                saved_normal_frame: initial_frame,
                saved_widget_frame: None,
                pre_fullscreen_always_on_top: None,
                always_on_top: false,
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
                    store_ev.drags.cancel(&lbl_ev);
                    store_ev.resizes.cancel(&lbl_ev);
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
                show_and_sync_timer_window(&w, store, &label);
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
                                show_and_sync_timer_window(&w_fb, &store_fb, &lbl_fb);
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

/// 이미 열린 타이머가 있으면 가장 최근 창을 복원·포커스하고, 없으면 새로 연다(타이머 단축키·트레이 공통).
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
#[cfg(any(windows, target_os = "macos"))]
pub fn on_system_resume<R: Runtime>(app: &AppHandle<R>) {
    emit_to_all_timers(app, EVT_POWER, serde_json::json!({ "kind": "resume" }));
}

/// 테마·시스템 이벤트 복구 뒤 열린 타이머 창의 네이티브 크롬을 동기화한다.
pub fn sync_theme<R: Runtime>(app: &AppHandle<R>, dark: bool) {
    let store = app.try_state::<TimerStore>();
    for (label, w) in app.webview_windows() {
        if label.starts_with(PREFIX) {
            let expanded = store.as_ref().is_some_and(|s| s.is_expanded(&label));
            crate::chrome::apply_timer_chrome_for_mode(&w, dark, expanded);
        }
    }
}

pub(crate) fn current_logical_bounds<R: Runtime>(w: &WebviewWindow<R>) -> Option<TimerBoundsPayload> {
    #[cfg(target_os = "macos")]
    if let Ok(ns) = w.ns_window() {
        if let Some(f) = ink_platform_macos::window::frame_logical(ns) {
            return Some(TimerBoundsPayload {
                x: f.x,
                y: f.y,
                width: f.w,
                height: f.h,
            });
        }
    }
    let pos = w.outer_position().ok()?;
    let size = w.outer_size().ok()?;
    let fallback_scale = w.scale_factor().ok().unwrap_or(1.0);
    let layout = crate::current_monitors();
    let center = ink_domain::geometry::PhysPoint {
        x: pos.x + (size.width as i32) / 2,
        y: pos.y + (size.height as i32) / 2,
    };
    let scale = layout
        .monitor_at(center)
        .or_else(|| layout.nearest(center))
        .or_else(|| layout.primary())
        .map(|m| m.scale)
        .unwrap_or(fallback_scale)
        .max(0.5);
    Some(TimerBoundsPayload {
        x: pos.x as f64 / scale,
        y: pos.y as f64 / scale,
        width: size.width as f64 / scale,
        height: size.height as f64 / scale,
    })
}

pub(crate) const MINIMIZED_COORD_SENTINEL: i32 = -30_000;

pub(crate) fn is_minimized_phys_frame(x: i32, y: i32, w: i32, h: i32) -> bool {
    x <= MINIMIZED_COORD_SENTINEL || y <= MINIMIZED_COORD_SENTINEL || w <= 0 || h <= 0
}

#[cfg(any(not(target_os = "macos"), test))]
pub(crate) fn build_saved_frame_from_phys(
    pos: (i32, i32),
    size: (u32, u32),
    layout: &ink_domain::geometry::MonitorLayout,
    fallback_scale: f64,
) -> Option<SavedTimerFrame> {
    let pw = size.0 as i32;
    let ph = size.1 as i32;
    if is_minimized_phys_frame(pos.0, pos.1, pw, ph) {
        return None;
    }
    let center = ink_domain::geometry::PhysPoint {
        x: pos.0 + pw / 2,
        y: pos.1 + ph / 2,
    };
    let scale = layout
        .monitor_at(center)
        .or_else(|| layout.nearest(center))
        .or_else(|| layout.primary())
        .map(|m| m.scale)
        .unwrap_or(fallback_scale)
        .max(0.5);
    Some(SavedTimerFrame {
        phys_x: pos.0,
        phys_y: pos.1,
        phys_w: pw.max(1),
        phys_h: ph.max(1),
        log_x: pos.0 as f64 / scale,
        log_y: pos.1 as f64 / scale,
        log_w: (size.0 as f64 / scale).max(MIN_W),
        log_h: (size.1 as f64 / scale).max(MIN_H),
    })
}

pub(crate) fn capture_saved_frame<R: Runtime>(w: &WebviewWindow<R>) -> Option<SavedTimerFrame> {
    if w.is_minimized().unwrap_or(false) {
        return None;
    }
    #[cfg(target_os = "macos")]
    {
        let ns = w.ns_window().ok()?;
        let log = ink_platform_macos::window::frame_logical(ns)?;
        if log.w <= 0.0 || log.h <= 0.0 {
            return None;
        }
        let space = ink_platform_macos::space();
        let phys = ink_platform_macos::window::frame_phys(ns, &space).unwrap_or_default();
        Some(SavedTimerFrame {
            phys_x: phys.x,
            phys_y: phys.y,
            phys_w: phys.w,
            phys_h: phys.h,
            log_x: log.x,
            log_y: log.y,
            log_w: log.w.max(MIN_W),
            log_h: log.h.max(MIN_H),
        })
    }
    #[cfg(not(target_os = "macos"))]
    {
        let pos = w.outer_position().ok()?;
        let size = w.outer_size().ok()?;
        let fallback_scale = w.scale_factor().ok().unwrap_or(1.0);
        let layout = crate::current_monitors();
        build_saved_frame_from_phys((pos.x, pos.y), (size.width, size.height), &layout, fallback_scale)
    }
}

fn apply_native_always_on_top<R: Runtime>(
    w: &WebviewWindow<R>,
    always_on_top: bool,
    fullscreen_override: bool,
) {
    #[cfg(target_os = "macos")]
    if let Ok(ns) = w.ns_window() {
        let level = if fullscreen_override {
            ink_platform_macos::window::FULLSCREEN_TIMER_LEVEL
        } else if always_on_top {
            ink_platform_macos::window::PIN_LEVEL
        } else {
            ink_platform_macos::window::NORMAL_LEVEL
        };
        ink_platform_macos::window::set_window_level(ns, level);
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = w.set_always_on_top(always_on_top || fullscreen_override);
    }
}

#[cfg(target_os = "macos")]
fn clamp_logical_in_rect(
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    work: (f64, f64, f64, f64),
) -> (f64, f64, f64, f64) {
    let cw = w.max(MIN_W).min(work.2.max(MIN_W));
    let ch = h.max(MIN_H).min(work.3.max(MIN_H));
    let max_x = (work.0 + work.2 - cw).max(work.0);
    let max_y = (work.1 + work.3 - ch).max(work.1);
    (x.clamp(work.0, max_x), y.clamp(work.1, max_y), cw, ch)
}

#[cfg(target_os = "macos")]
fn macos_screen_for_point(cx: f64, cy: f64) -> Option<ink_platform_macos::coords::ScreenInfo> {
    let screens = ink_platform_macos::display::screens();
    screens
        .iter()
        .find(|s| cx >= s.frame.x && cx < s.frame.right() && cy >= s.frame.y && cy < s.frame.bottom())
        .or_else(|| {
            screens.iter().min_by(|a, b| {
                let da = {
                    let dx = (a.frame.x - cx).max(0.0).max(cx - a.frame.right());
                    let dy = (a.frame.y - cy).max(0.0).max(cy - a.frame.bottom());
                    dx * dx + dy * dy
                };
                let db = {
                    let dx = (b.frame.x - cx).max(0.0).max(cx - b.frame.right());
                    let dy = (b.frame.y - cy).max(0.0).max(cy - b.frame.bottom());
                    dx * dx + dy * dy
                };
                da.total_cmp(&db)
            })
        })
        .or_else(|| screens.iter().find(|s| s.primary))
        .or_else(|| screens.first())
        .copied()
}

#[cfg(any(not(target_os = "macos"), test))]
fn clamp_phys_in_rect(
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    work: ink_domain::geometry::PhysRect,
    scale: f64,
) -> ink_domain::geometry::PhysRect {
    let min_pw = (MIN_W * scale).round().max(1.0) as i32;
    let min_ph = (MIN_H * scale).round().max(1.0) as i32;
    let cw = w.max(min_pw).min(work.w.max(min_pw));
    let ch = h.max(min_ph).min(work.h.max(min_ph));
    let max_x = (work.right() - cw).max(work.x);
    let max_y = (work.bottom() - ch).max(work.y);
    ink_domain::geometry::PhysRect::new(x.clamp(work.x, max_x), y.clamp(work.y, max_y), cw, ch)
}

#[cfg(any(not(target_os = "macos"), test))]
pub(crate) fn resolve_phys_mode_frame(
    layout: &ink_domain::geometry::MonitorLayout,
    cur_frame: SavedTimerFrame,
    prev_mode: TimerWindowMode,
    target_mode: TimerWindowMode,
    restored_frame: Option<SavedTimerFrame>,
    target_bounds: Option<LogicalBoundsInput>,
) -> (ink_domain::geometry::PhysRect, f64) {
    let cur_center = ink_domain::geometry::PhysPoint {
        x: cur_frame.phys_x + cur_frame.phys_w / 2,
        y: cur_frame.phys_y + cur_frame.phys_h / 2,
    };
    let cur_mon = layout
        .monitor_at(cur_center)
        .or_else(|| layout.nearest(cur_center))
        .or_else(|| layout.primary())
        .cloned();
    match target_mode {
        TimerWindowMode::Fullscreen => {
            if let Some(m) = cur_mon.as_ref() {
                (m.bounds, m.scale.max(0.5))
            } else {
                (
                    ink_domain::geometry::PhysRect::new(cur_frame.phys_x, cur_frame.phys_y, cur_frame.phys_w, cur_frame.phys_h),
                    1.0,
                )
            }
        }
        TimerWindowMode::Maximized => {
            if let Some(m) = cur_mon.as_ref() {
                (m.work, m.scale.max(0.5))
            } else {
                (
                    ink_domain::geometry::PhysRect::new(cur_frame.phys_x, cur_frame.phys_y, cur_frame.phys_w, cur_frame.phys_h),
                    1.0,
                )
            }
        }
        TimerWindowMode::Normal | TimerWindowMode::Widget => {
            // 저장된 물리 프레임(saved_normal_frame / saved_widget_frame)이 있고
            // target_bounds가 비어 있거나 Widget/Expanded -> Normal 복원이면 물리 좌표를 최우선으로 사용한다.
            let prefer_saved = restored_frame.is_some()
                && (target_bounds.is_none() || (target_mode == TimerWindowMode::Normal && prev_mode != TimerWindowMode::Normal));

            if prefer_saved {
                let sf = restored_frame.expect("checked above");
                let sf_center = ink_domain::geometry::PhysPoint {
                    x: sf.phys_x + sf.phys_w / 2,
                    y: sf.phys_y + sf.phys_h / 2,
                };
                let dest_mon = layout
                    .monitor_at(sf_center)
                    .or_else(|| layout.nearest(sf_center))
                    .or(cur_mon.as_ref())
                    .cloned();
                let s = dest_mon.as_ref().map_or(1.0, |m| m.scale.max(0.5));
                let clamped = if let Some(m) = dest_mon.as_ref() {
                    clamp_phys_in_rect(sf.phys_x, sf.phys_y, sf.phys_w, sf.phys_h, m.work, s)
                } else {
                    ink_domain::geometry::PhysRect::new(sf.phys_x, sf.phys_y, sf.phys_w, sf.phys_h)
                };
                (clamped, s)
            } else if let Some(tb) = target_bounds {
                if let (Some(lx), Some(ly)) = (tb.x, tb.y) {
                    let matching_mon = cur_mon
                        .iter()
                        .chain(layout.monitors.iter())
                        .find(|m| {
                            let ms = m.scale.max(0.5);
                            let pt = ink_domain::geometry::PhysPoint {
                                x: ((lx + tb.width / 2.0) * ms).round() as i32,
                                y: ((ly + tb.height / 2.0) * ms).round() as i32,
                            };
                            m.bounds.contains(pt)
                        })
                        .cloned()
                        .or(cur_mon.clone());
                    let s = matching_mon.as_ref().map_or(1.0, |m| m.scale.max(0.5));
                    let pw = (tb.width.max(MIN_W) * s).round().max(1.0) as i32;
                    let ph = (tb.height.max(MIN_H) * s).round().max(1.0) as i32;
                    let px = (lx * s).round() as i32;
                    let py = (ly * s).round() as i32;
                    let clamped = if let Some(m) = matching_mon.as_ref() {
                        clamp_phys_in_rect(px, py, pw, ph, m.work, s)
                    } else {
                        ink_domain::geometry::PhysRect::new(px, py, pw, ph)
                    };
                    (clamped, s)
                } else {
                    let anchor = if matches!(prev_mode, TimerWindowMode::Maximized | TimerWindowMode::Fullscreen) {
                        restored_frame.unwrap_or(cur_frame)
                    } else {
                        cur_frame
                    };
                    let anchor_center = ink_domain::geometry::PhysPoint {
                        x: anchor.phys_x + anchor.phys_w / 2,
                        y: anchor.phys_y + anchor.phys_h / 2,
                    };
                    let base_mon = layout
                        .monitor_at(anchor_center)
                        .or_else(|| layout.nearest(anchor_center))
                        .or(cur_mon.as_ref())
                        .cloned();
                    let s = base_mon.as_ref().map_or(1.0, |m| m.scale.max(0.5));
                    let pw = (tb.width.max(MIN_W) * s).round().max(1.0) as i32;
                    let ph = (tb.height.max(MIN_H) * s).round().max(1.0) as i32;
                    let clamped = if let Some(m) = base_mon.as_ref() {
                        clamp_phys_in_rect(anchor.phys_x, anchor.phys_y, pw, ph, m.work, s)
                    } else {
                        ink_domain::geometry::PhysRect::new(anchor.phys_x, anchor.phys_y, pw, ph)
                    };
                    (clamped, s)
                }
            } else {
                let s = cur_mon.as_ref().map_or(1.0, |m| m.scale.max(0.5));
                let clamped = if let Some(m) = cur_mon.as_ref() {
                    clamp_phys_in_rect(cur_frame.phys_x, cur_frame.phys_y, cur_frame.phys_w, cur_frame.phys_h, m.work, s)
                } else {
                    ink_domain::geometry::PhysRect::new(cur_frame.phys_x, cur_frame.phys_y, cur_frame.phys_w, cur_frame.phys_h)
                };
                (clamped, s)
            }
        }
    }
}

fn place_mode_frame<R: Runtime>(
    w: &WebviewWindow<R>,
    cur_frame: SavedTimerFrame,
    prev_mode: TimerWindowMode,
    target_mode: TimerWindowMode,
    restored_frame: Option<SavedTimerFrame>,
    target_bounds: Option<LogicalBoundsInput>,
    always_on_top: bool,
) -> TimerBoundsPayload {
    #[cfg(target_os = "macos")]
    {
        let _ = always_on_top;
        let cur_cx = cur_frame.log_x + cur_frame.log_w / 2.0;
        let cur_cy = cur_frame.log_y + cur_frame.log_h / 2.0;
        let cur_screen = macos_screen_for_point(cur_cx, cur_cy);
        let prefer_saved = restored_frame.is_some()
            && (target_bounds.is_none() || (target_mode == TimerWindowMode::Normal && prev_mode != TimerWindowMode::Normal));
        let (rx, ry, rw, rh) = match target_mode {
            TimerWindowMode::Fullscreen => {
                if let Some(s) = cur_screen {
                    (s.frame.x, s.frame.y, s.frame.w, s.frame.h)
                } else {
                    (cur_frame.log_x, cur_frame.log_y, cur_frame.log_w, cur_frame.log_h)
                }
            }
            TimerWindowMode::Maximized => {
                if let Some(s) = cur_screen {
                    (s.visible.x, s.visible.y, s.visible.w, s.visible.h)
                } else {
                    (cur_frame.log_x, cur_frame.log_y, cur_frame.log_w, cur_frame.log_h)
                }
            }
            TimerWindowMode::Normal | TimerWindowMode::Widget => {
                if prefer_saved {
                    let sf = restored_frame.expect("checked above");
                    let ref_screen = macos_screen_for_point(sf.log_x + sf.log_w / 2.0, sf.log_y + sf.log_h / 2.0).or(cur_screen);
                    if let Some(s) = ref_screen {
                        clamp_logical_in_rect(sf.log_x, sf.log_y, sf.log_w, sf.log_h, (s.visible.x, s.visible.y, s.visible.w, s.visible.h))
                    } else {
                        (sf.log_x, sf.log_y, sf.log_w, sf.log_h)
                    }
                } else if let Some(tb) = target_bounds {
                    let tx = tb.x.unwrap_or(cur_frame.log_x);
                    let ty = tb.y.unwrap_or(cur_frame.log_y);
                    let ref_screen = macos_screen_for_point(tx + tb.width / 2.0, ty + tb.height / 2.0).or(cur_screen);
                    if let Some(s) = ref_screen {
                        clamp_logical_in_rect(tx, ty, tb.width, tb.height, (s.visible.x, s.visible.y, s.visible.w, s.visible.h))
                    } else {
                        (tx, ty, tb.width.max(MIN_W), tb.height.max(MIN_H))
                    }
                } else {
                    (cur_frame.log_x, cur_frame.log_y, cur_frame.log_w, cur_frame.log_h)
                }
            }
        };
        if let Ok(ns) = w.ns_window() {
            let _ = ink_platform_macos::window::place_rect_logical(
                ns,
                ink_platform_macos::coords::RectF::new(rx, ry, rw, rh),
            );
        }
        TimerBoundsPayload {
            x: rx,
            y: ry,
            width: rw,
            height: rh,
        }
    }

    #[cfg(not(target_os = "macos"))]
    {
        let layout = crate::current_monitors();
        let (target_phys, target_scale) = resolve_phys_mode_frame(
            &layout,
            cur_frame,
            prev_mode,
            target_mode,
            restored_frame,
            target_bounds,
        );
        #[cfg(windows)]
        {
            let topmost = always_on_top || target_mode == TimerWindowMode::Fullscreen;
            if let Ok(hwnd) = w.hwnd() {
                let h = hwnd.0 as isize;
                let _ = ink_platform_windows::events::move_window_nosize(h, target_phys.x, target_phys.y, topmost);
                let _ = ink_platform_windows::events::set_window_rect_atomic(
                    h,
                    target_phys.x,
                    target_phys.y,
                    target_phys.w,
                    target_phys.h,
                    topmost,
                );
            }
        }
        #[cfg(not(windows))]
        {
            let _ = always_on_top;
            let _ = w.set_position(tauri::PhysicalPosition::new(target_phys.x, target_phys.y));
            let _ = w.set_size(tauri::PhysicalSize::new(target_phys.w.max(1) as u32, target_phys.h.max(1) as u32));
        }
        TimerBoundsPayload {
            x: target_phys.x as f64 / target_scale,
            y: target_phys.y as f64 / target_scale,
            width: target_phys.w as f64 / target_scale,
            height: target_phys.h as f64 / target_scale,
        }
    }
}

/// 순수 상태 전이 계산: 4상태(`normal`/`widget`/`maximized`/`fullscreen`) 전환 시 저장/복구 정책을 결정한다.
pub(crate) fn transition_entry_mode(
    entry: &mut TimerEntry,
    target_mode: TimerWindowMode,
    cur_frame: Option<SavedTimerFrame>,
    always_on_top_arg: Option<bool>,
) -> Option<SavedTimerFrame> {
    let prev = entry.window_mode;
    match prev {
        TimerWindowMode::Normal => {
            if let Some(f) = cur_frame {
                entry.saved_normal_frame = Some(f);
            }
        }
        TimerWindowMode::Widget => {
            if let Some(f) = cur_frame {
                entry.saved_widget_frame = Some(f);
            }
        }
        TimerWindowMode::Maximized | TimerWindowMode::Fullscreen => {}
    }

    if matches!(prev, TimerWindowMode::Normal | TimerWindowMode::Widget)
        && matches!(target_mode, TimerWindowMode::Maximized | TimerWindowMode::Fullscreen)
    {
        entry.pre_expand_mode = prev;
    }

    if prev == TimerWindowMode::Fullscreen && target_mode != TimerWindowMode::Fullscreen {
        if let Some(prev_aot) = entry.pre_fullscreen_always_on_top.take() {
            entry.always_on_top = prev_aot;
        }
    }

    if let Some(aot) = always_on_top_arg {
        entry.always_on_top = aot;
        if target_mode == TimerWindowMode::Fullscreen {
            entry.pre_fullscreen_always_on_top = Some(aot);
        }
    } else if target_mode == TimerWindowMode::Fullscreen && entry.pre_fullscreen_always_on_top.is_none() {
        entry.pre_fullscreen_always_on_top = Some(entry.always_on_top);
    }

    entry.window_mode = target_mode;
    match target_mode {
        TimerWindowMode::Normal => {
            entry.pre_expand_mode = TimerWindowMode::Normal;
            entry.saved_normal_frame
        }
        TimerWindowMode::Widget => {
            entry.pre_expand_mode = TimerWindowMode::Widget;
            entry.saved_widget_frame.or(entry.saved_normal_frame)
        }
        TimerWindowMode::Maximized | TimerWindowMode::Fullscreen => None,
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
            show_and_sync_timer_window(&w, &store_c, &lbl_c);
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
            if !lbl.starts_with(PREFIX) || lbl == me || w.is_minimized().unwrap_or(false) {
                continue;
            }
            let (Ok(pos), Ok(size)) = (w.outer_position(), w.outer_size()) else { continue };
            if is_minimized_phys_frame(pos.x, pos.y, size.width as i32, size.height as i32) {
                continue;
            }
            let Some(bounds) = current_logical_bounds(&w) else { continue };
            out.push(TimerRect {
                label: lbl,
                x: bounds.x,
                y: bounds.y,
                width: bounds.width,
                height: bounds.height,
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

#[tauri::command]
pub async fn timer_set_always_on_top<R: Runtime>(
    app: AppHandle<R>,
    window: WebviewWindow<R>,
    store: State<'_, TimerStore>,
    always_on_top: bool,
) -> Result<bool, String> {
    let label = ensure_timer_label(&window)?;
    let store_c = store.inner().clone();
    crate::on_main_thread(&app, move |h| {
        let Some(w) = h.get_webview_window(&label) else {
            return Err("timer window gone".to_string());
        };
        let is_fs = {
            let mut g = store_c.lock();
            if let Some(e) = g.entries.get_mut(&label) {
                e.always_on_top = always_on_top;
                if e.window_mode == TimerWindowMode::Fullscreen {
                    e.pre_fullscreen_always_on_top = Some(always_on_top);
                    true
                } else {
                    false
                }
            } else {
                false
            }
        };
        apply_native_always_on_top(&w, always_on_top, is_fs);
        Ok(always_on_top)
    })
    .await?
}

#[tauri::command]
pub async fn timer_set_window_mode<R: Runtime>(
    app: AppHandle<R>,
    window: WebviewWindow<R>,
    store: State<'_, TimerStore>,
    mode: TimerWindowMode,
    target_bounds: Option<LogicalBoundsInput>,
    always_on_top: Option<bool>,
) -> Result<TimerModeResult, String> {
    let label = ensure_timer_label(&window)?;
    let store_c = store.inner().clone();
    crate::on_main_thread(&app, move |h| {
        let Some(w) = h.get_webview_window(&label) else {
            return Err("timer window gone".to_string());
        };
        store_c.drags.cancel(&label);
        store_c.resizes.cancel(&label);

        let captured_frame = capture_saved_frame(&w);
        let (prev_mode, restored_frame, next_aot, pre_expand_mode) = {
            let mut g = store_c.lock();
            if let Some(e) = g.entries.get_mut(&label) {
                let prev = e.window_mode;
                let rf = transition_entry_mode(e, mode, captured_frame, always_on_top);
                (prev, rf, e.always_on_top, e.pre_expand_mode)
            } else {
                (TimerWindowMode::Normal, None, always_on_top.unwrap_or(false), TimerWindowMode::Normal)
            }
        };
        let cur_frame = captured_frame.or(restored_frame).unwrap_or(SavedTimerFrame {
            phys_x: 120,
            phys_y: 80,
            phys_w: DEFAULT_W as i32,
            phys_h: DEFAULT_H as i32,
            log_x: 120.0,
            log_y: 80.0,
            log_w: DEFAULT_W,
            log_h: DEFAULT_H,
        });

        let is_fs = mode == TimerWindowMode::Fullscreen;
        let is_expanded = matches!(mode, TimerWindowMode::Maximized | TimerWindowMode::Fullscreen);

        apply_native_always_on_top(&w, next_aot, is_fs);
        let placed = place_mode_frame(&w, cur_frame, prev_mode, mode, restored_frame, target_bounds, next_aot);
        crate::chrome::apply_timer_chrome_for_mode(&w, crate::chrome::is_dark_for_app(h), is_expanded);

        if matches!(mode, TimerWindowMode::Normal | TimerWindowMode::Widget) {
            if let Some(post_frame) = capture_saved_frame(&w) {
                store_c.record_frame_if_not_expanded(&label, post_frame);
            }
        }

        let res = TimerModeResult {
            mode,
            pre_expand_mode,
            x: placed.x,
            y: placed.y,
            width: placed.width,
            height: placed.height,
            always_on_top: next_aot,
        };
        let _ = h.emit_to(&label, EVT_MODE_CHANGED, &res);
        Ok(res)
    })
    .await?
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
            window_mode: TimerWindowMode::Normal,
            pre_expand_mode: TimerWindowMode::Normal,
            saved_normal_frame: None,
            saved_widget_frame: None,
            pre_fullscreen_always_on_top: None,
            always_on_top: false,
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
            window_mode: TimerWindowMode::Normal,
            pre_expand_mode: TimerWindowMode::Normal,
            saved_normal_frame: None,
            saved_widget_frame: None,
            pre_fullscreen_always_on_top: None,
            always_on_top: false,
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

        // 1) 정상 순서: register -> timer_ready (캡처 제외 꺼짐이면 effective=false로 캡처 대상에 남는다)
        assert!(!store.register(entry("ink-timer-1", 101, false)));
        let (show_on_ready, owner) = store.on_ready_arrived("ink-timer-1", false, Some(101));
        assert!(show_on_ready);
        assert_eq!(owner.as_deref(), Some("ink-timer-1"));
        assert!(!store.effective_exclude("ink-timer-1"));
        let (inc, exc) = store.macos_capture_lists();
        assert_eq!(inc, vec![101]);
        assert!(exc.is_empty());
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

    #[test]
    fn f1_캡처_제외_꺼짐이면_os_호출이_성공해도_실효_제외는_false여야_한다() {
        assert!(!resolve_effective_exclude(false, false, true));
        assert!(!resolve_effective_exclude(false, false, false));
        assert!(!resolve_effective_exclude(true, true, true));
        assert!(resolve_effective_exclude(true, false, true));
        assert!(!resolve_effective_exclude(true, false, false));
    }

    #[test]
    fn 창_모드_전이시_일반_위젯_크기및_항상위_상태를_손실없이_복원한다() {
        let mut e = entry("ink-timer-9", 909, false);
        let norm = SavedTimerFrame {
            phys_x: 100,
            phys_y: 80,
            phys_w: 560,
            phys_h: 380,
            log_x: 100.0,
            log_y: 80.0,
            log_w: 560.0,
            log_h: 380.0,
        };
        let widg = SavedTimerFrame {
            phys_x: 100,
            phys_y: 80,
            phys_w: 320,
            phys_h: 220,
            log_x: 100.0,
            log_y: 80.0,
            log_w: 320.0,
            log_h: 220.0,
        };

        // 1) Normal -> Widget: Normal 프레임 보존
        transition_entry_mode(&mut e, TimerWindowMode::Widget, Some(norm), Some(true));
        assert_eq!(e.window_mode, TimerWindowMode::Widget);
        assert_eq!(e.saved_normal_frame, Some(norm));
        assert!(e.always_on_top);

        // 2) Widget -> Maximized -> Fullscreen -> Widget: Widget 프레임과 pre_expand_mode 유지
        transition_entry_mode(&mut e, TimerWindowMode::Maximized, Some(widg), None);
        assert_eq!(e.pre_expand_mode, TimerWindowMode::Widget);
        assert_eq!(e.saved_widget_frame, Some(widg));

        transition_entry_mode(&mut e, TimerWindowMode::Fullscreen, None, None);
        assert_eq!(e.pre_expand_mode, TimerWindowMode::Widget);
        assert_eq!(e.pre_fullscreen_always_on_top, Some(true));

        let rf_widg = transition_entry_mode(&mut e, TimerWindowMode::Widget, None, None);
        assert_eq!(rf_widg, Some(widg));
        assert_eq!(e.window_mode, TimerWindowMode::Widget);
        assert!(e.always_on_top);

        // 3) Normal(always_on_top=false) -> Fullscreen -> Normal 복귀 시 topmost 누출 없음
        let mut e2 = entry("ink-timer-10", 910, false);
        e2.always_on_top = false;
        transition_entry_mode(&mut e2, TimerWindowMode::Fullscreen, Some(norm), None);
        assert_eq!(e2.pre_fullscreen_always_on_top, Some(false));
        let rf_norm = transition_entry_mode(&mut e2, TimerWindowMode::Normal, None, None);
        assert_eq!(rf_norm, Some(norm));
        assert!(!e2.always_on_top);
    }

    fn mixed_dpi_layout() -> ink_domain::geometry::MonitorLayout {
        use ink_domain::geometry::{Monitor, MonitorLayout, PhysRect};
        MonitorLayout::new(vec![
            Monitor {
                id: 0,
                bounds: PhysRect::new(-1920, 0, 1920, 1080),
                work: PhysRect::new(-1920, 0, 1920, 1040),
                scale: 1.0,
                primary: false,
            },
            Monitor {
                id: 1,
                bounds: PhysRect::new(0, 0, 2880, 1800),
                work: PhysRect::new(0, 0, 2880, 1740),
                scale: 1.5,
                primary: true,
            },
        ])
    }

    #[test]
    fn 혼합_dpi_음수_좌표_모니터에서_위젯_복원시_saved_normal_frame_물리좌표로_정확히_복귀한다() {
        use ink_domain::geometry::PhysRect;
        let layout = mixed_dpi_layout();

        // 1) 왼쪽 모니터(-1920..0, 100%)에서 Normal -> 주 모니터(0..2880, 150%)로 위젯 이동 후 복원
        let saved_left_norm = SavedTimerFrame {
            phys_x: -1600,
            phys_y: 120,
            phys_w: 560,
            phys_h: 380,
            log_x: -1600.0,
            log_y: 120.0,
            log_w: 560.0,
            log_h: 380.0,
        };
        let cur_on_primary_widget = SavedTimerFrame {
            phys_x: 1200,
            phys_y: 300,
            phys_w: 480,
            phys_h: 330,
            log_x: 800.0,
            log_y: 200.0,
            log_w: 320.0,
            log_h: 220.0,
        };
        let (rect_none, scale_none) = resolve_phys_mode_frame(
            &layout,
            cur_on_primary_widget,
            TimerWindowMode::Widget,
            TimerWindowMode::Normal,
            Some(saved_left_norm),
            None,
        );
        assert_eq!(rect_none, PhysRect::new(-1600, 120, 560, 380));
        assert!((scale_none - 1.0).abs() < 0.01);

        // 프론트가 논리 targetBounds를 함께 넘겨도 saved_normal_frame 물리 좌표를 우선 사용해야 한다
        let (rect_with_tb, scale_with_tb) = resolve_phys_mode_frame(
            &layout,
            cur_on_primary_widget,
            TimerWindowMode::Widget,
            TimerWindowMode::Normal,
            Some(saved_left_norm),
            Some(LogicalBoundsInput {
                x: Some(-1600.0),
                y: Some(120.0),
                width: 560.0,
                height: 380.0,
            }),
        );
        assert_eq!(rect_with_tb, PhysRect::new(-1600, 120, 560, 380));
        assert!((scale_with_tb - 1.0).abs() < 0.01);

        // 2) 역방향: 주 모니터(150%) Normal(600, 180, 840x570) -> 왼쪽 모니터(100%) 위젯 -> 복원
        let saved_primary_norm = SavedTimerFrame {
            phys_x: 600,
            phys_y: 180,
            phys_w: 840,
            phys_h: 570,
            log_x: 400.0,
            log_y: 120.0,
            log_w: 560.0,
            log_h: 380.0,
        };
        let cur_on_left_widget = SavedTimerFrame {
            phys_x: -1000,
            phys_y: 200,
            phys_w: 320,
            phys_h: 220,
            log_x: -1000.0,
            log_y: 200.0,
            log_w: 320.0,
            log_h: 220.0,
        };
        let (rect_back, scale_back) = resolve_phys_mode_frame(
            &layout,
            cur_on_left_widget,
            TimerWindowMode::Widget,
            TimerWindowMode::Normal,
            Some(saved_primary_norm),
            Some(LogicalBoundsInput {
                x: Some(400.0),
                y: Some(120.0),
                width: 560.0,
                height: 380.0,
            }),
        );
        assert_eq!(rect_back, PhysRect::new(600, 180, 840, 570));
        assert!((scale_back - 1.5).abs() < 0.01);
    }

    #[test]
    fn capture_saved_frame은_최소화_좌표를_스킵하고_모니터_배율을_사용한다() {
        let layout = mixed_dpi_layout();

        assert!(build_saved_frame_from_phys((-32000, -32000), (160, 28), &layout, 1.5).is_none());
        assert!(build_saved_frame_from_phys((100, 100), (0, 0), &layout, 1.0).is_none());

        // fallback_scale이 1.5여도 왼쪽 100% 모니터에서는 mon.scale(1.0)을 사용해야 한다
        let left_frame = build_saved_frame_from_phys((-1600, 120), (560, 380), &layout, 1.5).unwrap();
        assert!((left_frame.log_x - (-1600.0)).abs() < 0.01);
        assert!((left_frame.log_w - 560.0).abs() < 0.01);

        // fallback_scale이 1.0이어도 주 150% 모니터에서는 mon.scale(1.5)를 사용해야 한다
        let right_frame = build_saved_frame_from_phys((600, 180), (840, 570), &layout, 1.0).unwrap();
        assert!((right_frame.log_x - 400.0).abs() < 0.01);
        assert!((right_frame.log_w - 560.0).abs() < 0.01);
        assert!((right_frame.log_h - 380.0).abs() < 0.01);
    }
}
