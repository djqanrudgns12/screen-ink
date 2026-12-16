//! 모니터별 오버레이 창(`ink-overlay-<id>`)과 정지 이미지 프로토콜(`ink://frame/<세션>/<모니터>`).
//!
//! - 창은 미리 만들어 숨겨 둔다(R-CAP-1). 만들기는 언제나 이벤트 루프 대기열로 미룬다 — 플러그인
//!   초기화·동기 명령 안에서 창을 만들면 교착된다.
//! - 정지 이미지는 base64로 보내지 않는다. 메모리의 BMP를 프로토콜이 바로 내주고, 모드가 끝나면 버린다(03 §4).
//! - 보일 때마다 웹뷰 배경 투명을 다시 지정한다(R-SYS-6).

use ink_app::state::CaptureGestureContext;
use ink_app::{CaptureView, Frame, OverlayHost, OverlaySession};
use ink_domain::geometry::{Monitor, MonitorLayout, PhysPoint, PhysRect};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::http::{Request, Response};
use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, Runtime, WebviewUrl};

pub const SCHEME: &str = "ink";
pub const EVT_OVERLAY: &str = "screen-ink://overlay";
pub const EVT_AFTERIMAGE: &str = "screen-ink://afterimage";
/// 캡처 주석(4.9): 주석 층을 보내 달라는 부탁(오버레이 → `capture_commit_annotated`로 답).
pub const EVT_CAPTURE_COMMIT: &str = "screen-ink://capture-commit";
/// 확정 직후 고른 자리 주황 잔상 지속 시간(R-CAP-26 · 10 §6).
pub const AFTERIMAGE_DURATION_MS: u64 = 400;
/// 즉시 캡처(F2·Shift+F1·Shift+F2) 셔터 플래시 지속 시간.
pub const SHUTTER_FLASH_DURATION_MS: u64 = 320;
pub(crate) const PREFIX: &str = "ink-overlay-";

#[derive(Default)]
struct PrewarmGateInner {
    held: bool,
    pending: Option<MonitorLayout>,
}

/// 시작 마법사 초기화 동안 오버레이 창 프리워밍(`WebView2` 생성 경합·포그라운드 간섭)을 잠시 보류한다.
#[derive(Default)]
pub(crate) struct OverlayPrewarmGate(Mutex<PrewarmGateInner>);

impl OverlayPrewarmGate {
    pub(crate) fn hold(&self) {
        let mut guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        guard.held = true;
    }

    pub(crate) fn prepare_or_defer(&self, layout: &MonitorLayout) -> bool {
        let mut guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if guard.held {
            guard.pending = Some(layout.clone());
            true
        } else {
            false
        }
    }

    pub(crate) fn release<R: Runtime>(&self, app: &AppHandle<R>) {
        let pending = {
            let mut guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
            guard.held = false;
            guard.pending.take()
        };
        if let Some(layout) = pending {
            defer(app, move |app| ensure_overlays(app, &layout));
        }
    }
}

/// 잔상 알림 — 창마다 그 창 CSS 사각형을 담아 `emit_to`로 보낸다. 오버레이 화면(`CaptureOverlay.svelte`)이
/// `SelectionFrame state="afterimage"`(또는 `flash == true`일 때 셔터 플래시)로 그리고, `prefers-reduced-motion: reduce`면 화면 쪽에서 건너뛴다.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AfterimagePayload {
    pub session: u64,
    pub rect: PhysRect,
    pub duration_ms: u64,
    /// 이 알림을 받는 오버레이 창의 모니터
    pub monitor_id: u32,
    /// 그 창 기준 CSS 사각형
    pub css: CssRect,
    /// 세대(늦게 끝난 타이머가 새 잔상을 지우지 않게)
    pub token: u64,
    /// 즉시 캡처 셔터 깜빡임 여부(`false`면 JSON 생략)
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flash: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct CssRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// 확정 사각형(물리 px)이 겹치는 모니터마다 오버레이 창 안 CSS 좌표를 구한다.
pub fn afterimage_targets(rect: PhysRect, layout: &MonitorLayout) -> Vec<(u32, CssRect)> {
    if rect.w <= 0 || rect.h <= 0 {
        return Vec::new();
    }
    layout
        .monitors
        .iter()
        .filter_map(|m| {
            rect.intersect(&m.bounds)?;
            let scale = if m.scale.is_finite() && m.scale > 0.0 { m.scale } else { 1.0 };
            Some((
                m.id,
                CssRect {
                    x: f64::from(rect.x - m.bounds.x) / scale,
                    y: f64::from(rect.y - m.bounds.y) / scale,
                    w: f64::from(rect.w) / scale,
                    h: f64::from(rect.h) / scale,
                },
            ))
        })
        .collect()
}

/// 잔상/셔터 플래시 대상 창마다 보낼 알림(창 이름, 알림). 순수 함수 — 시험은 모든 OS에서 돈다.
pub fn afterimage_payloads_with(session: u64, rect: PhysRect, layout: &MonitorLayout, token: u64, flash: bool, duration_ms: u64) -> Vec<(String, AfterimagePayload)> {
    afterimage_targets(rect, layout)
        .into_iter()
        .map(|(monitor_id, css)| (label(monitor_id), AfterimagePayload { session, rect, duration_ms, monitor_id, css, token, flash }))
        .collect()
}

/// 잔상 대상 창마다 보낼 알림(창 이름, 알림). 순수 함수 — 시험은 모든 OS에서 돈다.
#[allow(dead_code)]
pub fn afterimage_payloads(session: u64, rect: PhysRect, layout: &MonitorLayout, token: u64) -> Vec<(String, AfterimagePayload)> {
    afterimage_payloads_with(session, rect, layout, token, false, AFTERIMAGE_DURATION_MS)
}

pub fn label(monitor: u32) -> String {
    format!("{PREFIX}{monitor}")
}

/// 오버레이 창 주소. `primary`는 플랫폼이 정한 주 모니터(Windows `MONITORINFOF_PRIMARY`, macOS 주 화면) 여부 —
/// 모니터 id는 x좌표 순이라 0번이 주 모니터라는 보장이 없어 웹뷰 예열 대상 판정에 따로 넘긴다.
/// 어느 모니터도 주 표시가 없으면 `MonitorLayout::primary()`처럼 첫 모니터를 주로 본다.
fn overlay_url(m: &Monitor, layout: &MonitorLayout) -> String {
    let primary = layout.primary().is_some_and(|p| p.id == m.id);
    format!("index.html?view=overlay&monitor={}&primary={}", m.id, u8::from(primary))
}

pub(crate) fn is_overlay_label(label: &str) -> bool {
    label.starts_with(PREFIX)
}

/// 오버레이 창 이름 → 모니터 id(`label`의 반대). 오버레이 창이 아니면 None.
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
pub fn monitor_of(label: &str) -> Option<u32> {
    label.strip_prefix(PREFIX)?.parse().ok()
}

/// Tauri Channel로 오버레이 창에 전달하는 고빈도 캡처 이벤트.
#[derive(Clone, Debug, serde::Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum CaptureStreamEvent {
    View { view: Box<CaptureView> },
    Gesture { gesture: CaptureGestureContext },
}

/// 모니터별 오버레이 WebView Channel 저장소.
/// 전역 broadcast 대신 대상 모니터(oldRect ∪ newRect ∪ cursor) 채널로만 직송한다.
#[derive(Default, Clone)]
pub struct CaptureChannels(Arc<Mutex<HashMap<u32, Channel<CaptureStreamEvent>>>>);

impl CaptureChannels {
    pub fn register(&self, monitor_id: u32, channel: Channel<CaptureStreamEvent>) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).insert(monitor_id, channel);
    }

    pub fn retain(&self, ids: &[u32]) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).retain(|id, _| ids.contains(id));
    }

    pub fn monitor_ids(&self) -> Vec<u32> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).keys().copied().collect()
    }

    pub fn send_view(&self, monitor_id: u32, view: &CaptureView) -> bool {
        let mut map = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let Some(ch) = map.get(&monitor_id) else {
            return false;
        };
        if ch.send(CaptureStreamEvent::View { view: Box::new(view.clone()) }).is_err() {
            map.remove(&monitor_id);
            return false;
        }
        true
    }

    pub fn send_gesture(&self, monitor_id: u32, gesture: &CaptureGestureContext) -> bool {
        let mut map = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let Some(ch) = map.get(&monitor_id) else {
            return false;
        };
        if ch.send(CaptureStreamEvent::Gesture { gesture: gesture.clone() }).is_err() {
            map.remove(&monitor_id);
            return false;
        }
        true
    }
}

/// 소유 모니터 밖에서 관측된 마지막 실제 OS 커서 위치(모니터별).
/// IPC 지연으로 놓기(`Up`/`GestureUp`) 직전 소유 모니터로 되돌아온 경우 스냅백을 방지한다.
#[derive(Default, Clone)]
pub struct LastOutsideCursor(pub Arc<Mutex<HashMap<u32, PhysPoint>>>);

/// 오버레이가 보낸 포인터 점이 자기 모니터 밖이면 `actual_cursor()`로 교정한다.
/// - `Move` / `MoveBatch` / `GestureDown` / `GestureUp` / `Down` / `Up` / `Dblclick` 모두 처리한다.
/// - Windows/macOS 양쪽에서 호출되는 OS 독립 순수 함수.
pub fn resolve_cross_monitor_input(
    input: ink_app::CaptureInput,
    owner_bounds: PhysRect,
    last_outside: &mut Option<PhysPoint>,
    mut actual_cursor: impl FnMut() -> PhysPoint,
) -> ink_app::CaptureInput {
    use ink_app::CaptureInput as I;
    let mut cached_cursor: Option<PhysPoint> = None;
    let resolve_pt = |x: i32,
                      y: i32,
                      cache: &mut Option<PhysPoint>,
                      last_out: &mut Option<PhysPoint>,
                      cursor_fn: &mut dyn FnMut() -> PhysPoint|
     -> (i32, i32, bool) {
        let p = PhysPoint { x, y };
        if owner_bounds.contains(p) {
            (x, y, true)
        } else {
            let cur = *cache.get_or_insert_with(cursor_fn);
            *last_out = Some(cur);
            (cur.x, cur.y, false)
        }
    };

    let resolve_tail = |tail: Vec<ink_app::capture::MoveSample>,
                        cache: &mut Option<PhysPoint>,
                        last_out: &mut Option<PhysPoint>,
                        cursor_fn: &mut dyn FnMut() -> PhysPoint| {
        let mut res = Vec::with_capacity(tail.len());
        for mut s in tail {
            if !owner_bounds.contains(PhysPoint { x: s.x, y: s.y }) {
                let cur = *cache.get_or_insert_with(&mut *cursor_fn);
                *last_out = Some(cur);
                s.x = cur.x;
                s.y = cur.y;
            } else {
                *last_out = None;
            }
            res.push(s);
        }
        res
    };

    let resolve_up_pt = |x: i32,
                         y: i32,
                         cache: &mut Option<PhysPoint>,
                         last_out: &mut Option<PhysPoint>,
                         cursor_fn: &mut dyn FnMut() -> PhysPoint|
     -> (i32, i32) {
        if owner_bounds.contains(PhysPoint { x, y }) {
            (x, y)
        } else {
            let cur = *cache.get_or_insert_with(cursor_fn);
            if owner_bounds.contains(cur) {
                if let Some(prev) = *last_out { (prev.x, prev.y) } else { (cur.x, cur.y) }
            } else {
                (cur.x, cur.y)
            }
        }
    };

    match input {
        I::Move { x, y } => {
            let (rx, ry, inside) = resolve_pt(x, y, &mut cached_cursor, last_outside, &mut actual_cursor);
            if inside {
                *last_outside = None;
            }
            I::Move { x: rx, y: ry }
        }
        I::MoveBatch { session, gesture_id, samples } => {
            let resolved = resolve_tail(samples, &mut cached_cursor, last_outside, &mut actual_cursor);
            I::MoveBatch { session, gesture_id, samples: resolved }
        }
        I::Down { x, y, button } => {
            let (rx, ry, _) = resolve_pt(x, y, &mut cached_cursor, last_outside, &mut actual_cursor);
            *last_outside = None;
            I::Down { x: rx, y: ry, button }
        }
        I::GestureDown { x, y, button, alt, shift, seq, gesture_id } => {
            let (rx, ry, _) = resolve_pt(x, y, &mut cached_cursor, last_outside, &mut actual_cursor);
            *last_outside = None;
            I::GestureDown { x: rx, y: ry, button, alt, shift, seq, gesture_id }
        }
        I::Up { x, y, button } => {
            let (rx, ry) = resolve_up_pt(x, y, &mut cached_cursor, last_outside, &mut actual_cursor);
            *last_outside = None;
            I::Up { x: rx, y: ry, button }
        }
        I::GestureUp { x, y, button, alt, shift, seq, gesture_id, tail_moves } => {
            let tail_moves = resolve_tail(tail_moves, &mut cached_cursor, last_outside, &mut actual_cursor);
            let (rx, ry) = resolve_up_pt(x, y, &mut cached_cursor, last_outside, &mut actual_cursor);
            *last_outside = None;
            I::GestureUp { x: rx, y: ry, button, alt, shift, seq, gesture_id, tail_moves }
        }
        I::Dblclick { x, y } => {
            let (rx, ry, _) = resolve_pt(x, y, &mut cached_cursor, last_outside, &mut actual_cursor);
            *last_outside = None;
            I::Dblclick { x: rx, y: ry }
        }
        I::CancelGesture { gesture_id } => {
            *last_outside = None;
            I::CancelGesture { gesture_id }
        }
        other => other,
    }
}

/// 오버레이가 보낸 포인터 점이 자기 모니터 밖이면 `outside()`(실제 커서 등)로 바꾼다.
/// 맥은 누른 모니터의 웹뷰가 창 밖 이동까지 받고 자기 배율로 환산하므로, 배율이 다른 옆 모니터에서는 점이 어긋난다.
#[cfg(test)]
pub fn pointer_inside(input: ink_app::CaptureInput, monitor: PhysRect, outside: impl FnMut() -> PhysPoint) -> ink_app::CaptureInput {
    let mut last = None;
    resolve_cross_monitor_input(input, monitor, &mut last, outside)
}

/// 웹뷰에서 쓸 이미지 주소(Windows WebView2는 `http://<scheme>.localhost/`로 사용자 프로토콜을 연다).
pub fn frame_url(session: u64, monitor: u32) -> String {
    if cfg!(windows) || cfg!(target_os = "android") {
        format!("http://{SCHEME}.localhost/frame/{session}/{monitor}")
    } else {
        format!("{SCHEME}://localhost/frame/{session}/{monitor}")
    }
}

type FrameMap = HashMap<(u64, u32), Frame>;

/// (세션, 모니터) → 정지 이미지(BGRA). 지금 세션 것만 둔다. 픽셀은 `Arc`라 복사 없이 함께 쓴다.
#[derive(Default, Clone)]
pub struct FrameStore(Arc<Mutex<FrameMap>>);

impl FrameStore {
    fn put(&self, session: u64, frames: &[Frame]) {
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        m.clear();
        for f in frames {
            m.insert((session, f.monitor_id), f.clone());
        }
    }

    fn drop_session(&self, session: u64) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).retain(|(s, _), _| *s != session);
    }

    pub fn get(&self, session: u64, monitor: u32) -> Option<Frame> {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).get(&(session, monitor)).cloned()
    }
}

#[cfg(windows)]
pub(crate) use windows_webview::{post_draw_frame, prefetch_draw_frame, track_webview_memory};

#[cfg(windows)]
mod windows_webview {
    use super::{Frame, FrameStore, PREFIX};
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::os::windows::io::{AsRawHandle, BorrowedHandle, OwnedHandle};
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
    use std::sync::{Arc, Mutex, OnceLock};
    use std::time::Duration;
    use tauri::{AppHandle, Manager, Runtime, WebviewWindow};
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2Environment12, ICoreWebView2SharedBuffer, ICoreWebView2_17, ICoreWebView2_19,
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL, COREWEBVIEW2_SHARED_BUFFER_ACCESS_READ_ONLY,
    };
    use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::Memory::{MapViewOfFile, UnmapViewOfFile, FILE_MAP_WRITE};
    use windows::Win32::UI::Shell::{DefSubclassProc, GetWindowSubclass, RemoveWindowSubclass, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{
        IsWindowVisible, SWP_HIDEWINDOW, SWP_SHOWWINDOW, WINDOWPOS, WM_NCDESTROY, WM_WINDOWPOSCHANGED,
    };
    use windows_core::{Interface, HSTRING};

    const DEFAULT_SUBCLASS_ID: usize = 1;
    pub(super) const OVERLAY_SUBCLASS_ID: usize = 2;
    pub(super) const DEFERRED_LOW_SUBCLASS_ID: usize = 3;
    const OVERLAY_IDLE_LOW_DELAY_MS: u64 = 30_000;
    const DEFAULT_IDLE_LOW_DELAY_MS: u64 = 1_500;

    const LEVEL_UNKNOWN: u8 = 0;
    const LEVEL_LOW: u8 = 1;
    const LEVEL_NORMAL: u8 = 2;

    pub(super) fn memory_subclass_id(label: &str) -> usize {
        if label.starts_with(PREFIX) {
            OVERLAY_SUBCLASS_ID
        } else if matches!(label, crate::ISLAND | "ink-zoom-hud" | crate::CAPTURE_TOAST) {
            DEFERRED_LOW_SUBCLASS_ID
        } else {
            DEFAULT_SUBCLASS_ID
        }
    }

    #[inline]
    pub(super) fn idle_low_delay_ms(subclass_id: usize) -> u64 {
        if subclass_id == OVERLAY_SUBCLASS_ID || subclass_id == DEFERRED_LOW_SUBCLASS_ID {
            OVERLAY_IDLE_LOW_DELAY_MS
        } else {
            DEFAULT_IDLE_LOW_DELAY_MS
        }
    }

    type MemoryScheduleFn = Box<dyn Fn(u64, bool) + Send + Sync>;

    struct MemoryDispatcher {
        label: String,
        subclass_id: usize,
        gen: AtomicU64,
        applied_level: AtomicU8,
        schedule: Mutex<Option<MemoryScheduleFn>>,
    }

    impl MemoryDispatcher {
        fn notify_visibility(&self, visible: bool) {
            if !visible && self.subclass_id == OVERLAY_SUBCLASS_ID && KEEP_WARM.load(Ordering::SeqCst) {
                self.gen.fetch_add(1, Ordering::SeqCst);
                return;
            }
            let next_gen = self.gen.fetch_add(1, Ordering::SeqCst) + 1;
            if let Some(schedule) = self.schedule.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                schedule(next_gen, visible);
            }
        }
    }

    static OVERLAY_DISPATCHERS: OnceLock<Mutex<HashMap<String, Arc<MemoryDispatcher>>>> = OnceLock::new();

    fn overlay_dispatchers() -> &'static Mutex<HashMap<String, Arc<MemoryDispatcher>>> {
        OVERLAY_DISPATCHERS.get_or_init(|| Mutex::new(HashMap::new()))
    }

    // 네이티브 오버레이·확대 창은 Tauri를 거치지 않고도 표시가 바뀐다.
    // `WM_WINDOWPOSCHANGED` 내부에서는 동기 `with_webview`·COM 호출을 일절 수행하지 않고,
    // 표시 시 `defer` 다음 메인 루프 턴에 `Normal`을 적용하며, 숨김 시 디바운스(오버레이·섬·HUD·토스트 30s,
    // 일반 보조 창 1.5s) 후 여전히 비표시일 때만 `Low`로 전환해 `flash_afterimage`·연속 캡처 시 V8/GPU 스래싱을 막는다.
    pub(crate) fn track_webview_memory<R: Runtime>(window: &WebviewWindow<R>) {
        let Ok(hwnd) = window.hwnd() else { return };
        let label = window.label().to_string();
        let subclass_id = memory_subclass_id(&label);
        unsafe {
            if GetWindowSubclass(hwnd, Some(visibility_changed), subclass_id, None).as_bool() {
                return;
            }
        }
        let dispatcher = Arc::new(MemoryDispatcher {
            label: label.clone(),
            subclass_id,
            gen: AtomicU64::new(0),
            applied_level: AtomicU8::new(LEVEL_UNKNOWN),
            schedule: Mutex::new(None),
        });
        let disp_weak = Arc::downgrade(&dispatcher);
        let app = window.app_handle().clone();
        let win_label = label.clone();
        let delay_ms = idle_low_delay_ms(subclass_id);
        *dispatcher.schedule.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(move |expected_gen, want_visible| {
            let Some(disp) = disp_weak.upgrade() else { return };
            if want_visible {
                let win_label = win_label.clone();
                super::defer(&app, move |app| {
                    apply_memory_target_on_main(app, &win_label, &disp, expected_gen, true);
                });
            } else {
                let app_bg = app.clone();
                let win_label = win_label.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                    if disp.gen.load(Ordering::SeqCst) != expected_gen {
                        return;
                    }
                    let h = app_bg.clone();
                    let _ = app_bg.run_on_main_thread(move || {
                        apply_memory_target_on_main(&h, &win_label, &disp, expected_gen, false);
                    });
                });
            }
        }));

        let raw = Arc::into_raw(dispatcher.clone()) as usize;
        let installed = unsafe { SetWindowSubclass(hwnd, Some(visibility_changed), subclass_id, raw).as_bool() };
        if !installed {
            unsafe {
                drop(Arc::from_raw(raw as *const MemoryDispatcher));
            }
            return;
        }
        if subclass_id == OVERLAY_SUBCLASS_ID {
            overlay_dispatchers()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(label, dispatcher.clone());
        }
        let initially_visible = unsafe { IsWindowVisible(hwnd).as_bool() };
        dispatcher.notify_visibility(initially_visible);
    }

    static KEEP_WARM: AtomicBool = AtomicBool::new(false);

    pub(crate) fn set_keep_warm<R: Runtime>(_app: &AppHandle<R>, warm: bool) {
        let prev = KEEP_WARM.swap(warm, Ordering::SeqCst);
        if !warm && prev {
            let list: Vec<Arc<MemoryDispatcher>> = overlay_dispatchers()
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .values()
                .cloned()
                .collect();
            for disp in list {
                disp.notify_visibility(false);
            }
        }
    }

    fn apply_memory_target_on_main<R: Runtime>(
        app: &AppHandle<R>,
        label: &str,
        disp: &Arc<MemoryDispatcher>,
        expected_gen: u64,
        want_visible: bool,
    ) {
        if disp.gen.load(Ordering::SeqCst) != expected_gen {
            return;
        }
        let Some(win) = app.get_webview_window(label) else { return };
        let Ok(hwnd) = win.hwnd() else { return };
        let visible_now = unsafe { IsWindowVisible(hwnd).as_bool() };
        if visible_now != want_visible {
            return;
        }
        if !visible_now && disp.subclass_id == OVERLAY_SUBCLASS_ID && KEEP_WARM.load(Ordering::SeqCst) {
            return;
        }
        let desired_tag = if visible_now { LEVEL_NORMAL } else { LEVEL_LOW };
        if disp.applied_level.load(Ordering::SeqCst) == desired_tag {
            return;
        }
        let disp_inner = disp.clone();
        let subclass_id = disp.subclass_id;
        let _ = win.with_webview(move |view| unsafe {
            if disp_inner.gen.load(Ordering::SeqCst) != expected_gen {
                return;
            }
            let Ok(web) = view.controller().CoreWebView2().and_then(|web| web.cast::<ICoreWebView2_19>()) else {
                return;
            };
            let level = if visible_now {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
            } else {
                COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
            };
            match web.SetMemoryUsageTargetLevel(level) {
                Ok(()) => {
                    disp_inner.applied_level.store(desired_tag, Ordering::SeqCst);
                    log::debug!(
                        "웹뷰 메모리 목표 전환: subclass={subclass_id} -> {}",
                        if visible_now { "NORMAL" } else { "LOW" }
                    );
                }
                Err(e) => {
                    log::debug!("웹뷰 메모리 목표 변경 실패: {e}");
                }
            }
        });
    }

    unsafe extern "system" fn visibility_changed(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, id: usize, data: usize) -> LRESULT {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            if msg == WM_WINDOWPOSCHANGED {
                if lp.0 != 0 && data != 0 {
                    let flags = (*(lp.0 as *const WINDOWPOS)).flags;
                    if flags.contains(SWP_SHOWWINDOW) || flags.contains(SWP_HIDEWINDOW) {
                        let disp = &*(data as *const MemoryDispatcher);
                        let visible = IsWindowVisible(hwnd).as_bool();
                        disp.notify_visibility(visible);
                    }
                }
            } else if msg == WM_NCDESTROY {
                let _ = RemoveWindowSubclass(hwnd, Some(visibility_changed), id);
                if data != 0 {
                    let disp = Arc::from_raw(data as *const MemoryDispatcher);
                    disp.gen.fetch_add(1, Ordering::SeqCst);
                    *disp.schedule.lock().unwrap_or_else(|e| e.into_inner()) = None;
                    if id == OVERLAY_SUBCLASS_ID {
                        overlay_dispatchers()
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .remove(&disp.label);
                    }
                }
            }
        }));
        DefSubclassProc(hwnd, msg, wp, lp)
    }

    // COM 참조는 생성한 UI 스레드에서만 사용·해제한다. 버퍼마다 동시에 살아 있는 주소가 고유하다.
    thread_local! {
        static TRANSFERS: RefCell<HashMap<usize, (ICoreWebView2_17, ICoreWebView2SharedBuffer)>> = RefCell::default();
    }

    type InflightWaiters = Vec<tauri::async_runtime::Sender<Result<(), String>>>;

    fn inflight_transfers() -> &'static Mutex<HashMap<(u64, u32), InflightWaiters>> {
        static MAP: OnceLock<Mutex<HashMap<(u64, u32), InflightWaiters>>> = OnceLock::new();
        MAP.get_or_init(Default::default)
    }

    fn finish_inflight(key: (u64, u32), result: Result<(), String>) {
        let waiters = inflight_transfers().lock().unwrap_or_else(|e| e.into_inner()).remove(&key).unwrap_or_default();
        for tx in waiters {
            let _ = tx.try_send(result.clone());
        }
    }

    fn allocate(view: tauri::webview::PlatformWebview, size: usize) -> windows_core::Result<(usize, OwnedHandle)> {
        unsafe {
            let env: ICoreWebView2Environment12 = view.environment().cast()?;
            let web = view.controller().CoreWebView2()?.cast::<ICoreWebView2_17>()?;
            let buffer = env.CreateSharedBuffer(size as u64)?;
            let mut mapping = HANDLE::default();
            buffer.FileMappingHandle(&mut mapping)?;
            let owned = BorrowedHandle::borrow_raw(mapping.0).try_clone_to_owned()?;
            let key = buffer.as_raw() as usize;
            TRANSFERS.with_borrow_mut(|pending| pending.insert(key, (web, buffer)));
            Ok((key, owned))
        }
    }

    fn write_pixels(mapping: OwnedHandle, bgra: &[u8]) -> windows_core::Result<()> {
        unsafe {
            let view = MapViewOfFile(HANDLE(mapping.as_raw_handle()), FILE_MAP_WRITE, 0, 0, bgra.len());
            if view.Value.is_null() {
                return Err(windows_core::Error::from_thread());
            }
            // Packed BGRA8 원본을 단일 메모리 복사로 기록하고 GPU `FLAG_SWIZZLE_BGRA`에서 0비용 치환한다.
            let dst = std::slice::from_raw_parts_mut(view.Value.cast::<u8>(), bgra.len());
            dst.copy_from_slice(bgra);
            UnmapViewOfFile(view)
        }
    }

    fn start_draw_frame_transfer<R: Runtime>(
        window: WebviewWindow<R>,
        session: u64,
        frame: Frame,
        waiter: Option<tauri::async_runtime::Sender<Result<(), String>>>,
    ) {
        let transfer_key = (session, frame.monitor_id);
        {
            let mut map = inflight_transfers().lock().unwrap_or_else(|e| e.into_inner());
            if let Some(waiters) = map.get_mut(&transfer_key) {
                if let Some(tx) = waiter {
                    waiters.push(tx);
                }
                return;
            }
            map.insert(transfer_key, waiter.into_iter().collect());
        }
        let app = window.app_handle().clone();
        let store = window.state::<FrameStore>().inner().clone();
        if let Err(e) = window.with_webview(move |view| {
            let size = frame.bgra.len();
            let (key, mapping) = match allocate(view, size) {
                Ok(transfer) => transfer,
                Err(e) => {
                    finish_inflight(transfer_key, Err(e.to_string()));
                    return;
                }
            };
            tauri::async_runtime::spawn_blocking(move || {
                struct TransferCleanup<R: Runtime> {
                    app: AppHandle<R>,
                    key: usize,
                    transfer_key: (u64, u32),
                    disarmed: bool,
                }
                impl<R: Runtime> Drop for TransferCleanup<R> {
                    fn drop(&mut self) {
                        if !self.disarmed {
                            let key = self.key;
                            let transfer_key = self.transfer_key;
                            let _ = self.app.run_on_main_thread(move || {
                                TRANSFERS.with_borrow_mut(|pending| {
                                    let _ = pending.remove(&key);
                                });
                                finish_inflight(transfer_key, Err("판서 공유 전송이 중단되었습니다".into()));
                            });
                        }
                    }
                }
                // `write_pixels` 중 패닉이나 오류 경로에서도 `TRANSFERS`와 `INFLIGHT` 참조를 반드시 해제한다.
                let mut cleanup = TransferCleanup {
                    app: app.clone(),
                    key,
                    transfer_key,
                    disarmed: false,
                };
                let started = std::time::Instant::now();
                let written = write_pixels(mapping, &frame.bgra);
                let write_ms = started.elapsed().as_secs_f64() * 1000.0;
                let monitor = frame.monitor_id;
                let metadata = HSTRING::from(format!(
                    r#"{{"session":{session},"width":{},"height":{},"format":"bgra8"}}"#,
                    frame.width, frame.height
                ));
                drop(frame);
                if app
                    .run_on_main_thread(move || {
                        let Some((web, buffer)) = TRANSFERS.with_borrow_mut(|pending| pending.remove(&key)) else {
                            finish_inflight(transfer_key, Err("판서 공유 버퍼를 찾지 못했습니다".into()));
                            return;
                        };
                        let result = if store.get(session, monitor).is_none() {
                            Err("종료된 판서입니다".into())
                        } else {
                            written
                                .and_then(|()| unsafe { web.PostSharedBufferToScript(&buffer, COREWEBVIEW2_SHARED_BUFFER_ACCESS_READ_ONLY, &metadata) })
                                .map_err(|e| e.to_string())
                        };
                        if result.is_ok() {
                            log::debug!("판서 공유 {session}: 원본 {size}바이트, 일꾼 변환·쓰기 {write_ms:.1} ms, 웹뷰 게시 완료");
                        }
                        finish_inflight(transfer_key, result);
                    })
                    .is_ok()
                {
                    cleanup.disarmed = true;
                }
            });
        }) {
            finish_inflight(transfer_key, Err(e.to_string()));
        }
    }

    /// `show_draw` 시점에 JS 마운트·IPC 요청을 기다리지 않고 SharedBuffer 전송을 선제 시작한다.
    pub(crate) fn prefetch_draw_frame<R: Runtime>(window: &WebviewWindow<R>, session: u64, frame: Frame) {
        start_draw_frame_transfer(window.clone(), session, frame, None);
    }

    pub(crate) async fn post_draw_frame<R: Runtime>(window: WebviewWindow<R>, session: u64, frame: Frame) -> Result<(), String> {
        let (tx, mut rx) = tauri::async_runtime::channel(1);
        start_draw_frame_transfer(window, session, frame, Some(tx));
        rx.recv().await.ok_or("판서 창이 닫혔습니다")?
    }
}

const VAULT_ASSET_CACHE_CONTROL: &str = "private, max-age=300";

/// 핀 그림은 캐시에 남기지 않는다. 주소·ETag가 핀 번호와 세대로만 정해져, 앱을 다시 켜거나
/// 같은 번호가 다시 열리면 다른 그림과 겹칠 수 있다(이전 캡처가 보이는 사고 방지).
const PIN_IMAGE_CACHE_CONTROL: &str = "no-store";

fn build_vault_asset_response(mime: &'static str, bytes: Vec<u8>) -> Option<Response<Vec<u8>>> {
    Response::builder()
        .header("Content-Type", mime)
        .header("Cache-Control", VAULT_ASSET_CACHE_CONTROL)
        .header("Access-Control-Allow-Origin", "*")
        .body(bytes)
        .ok()
}

fn etag_matches(req: &Request<Vec<u8>>, etag: &str) -> bool {
    req.headers()
        .get("if-none-match")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|raw| raw.split(',').map(str::trim).any(|item| item == etag || item == "*"))
}

fn not_modified_pin_response(etag: &str, cache_control: &'static str) -> Option<Response<Vec<u8>>> {
    Response::builder()
        .status(304)
        .header("ETag", etag)
        .header("Cache-Control", cache_control)
        .header("Access-Control-Allow-Origin", "*")
        .body(Vec::new())
        .ok()
}

fn serve_pin_image_response(
    id: u64,
    img: &crate::pins::PinImageSource,
    req: &Request<Vec<u8>>,
) -> Option<Response<Vec<u8>>> {
    if let Some(q) = req.uri().query() {
        let req_rev = q
            .split('&')
            .find_map(|kv| kv.strip_prefix("rev="))
            .and_then(|s| s.parse::<u64>().ok());
        if let Some((rev, (content_type, bytes))) =
            req_rev.and_then(|rev| img.display.cached(rev).map(|hit| (rev, hit)))
        {
            let etag = format!("\"pin-{id}-r{rev}\"");
            if etag_matches(req, &etag) {
                return not_modified_pin_response(&etag, PIN_IMAGE_CACHE_CONTROL);
            }
            return Response::builder()
                .header("Content-Type", content_type)
                .header("Cache-Control", PIN_IMAGE_CACHE_CONTROL)
                .header("ETag", etag)
                .header("Access-Control-Allow-Origin", "*")
                .body(bytes.as_slice().to_vec())
                .ok();
        }
    }
    let etag = format!("\"pin-{id}-orig\"");
    if etag_matches(req, &etag) {
        return not_modified_pin_response(&etag, PIN_IMAGE_CACHE_CONTROL);
    }
    if img.has_alpha {
        let arc = img
            .encoded_png
            .get_or_init(|| {
                crate::adapters::encode_png_preserving_alpha(img.w, img.h, &img.bgra, true)
                    .ok()
                    .map(std::sync::Arc::new)
            })
            .as_ref()?;
        return Response::builder()
            .header("Content-Type", "image/png")
            .header("Cache-Control", PIN_IMAGE_CACHE_CONTROL)
            .header("ETag", etag)
            .header("Access-Control-Allow-Origin", "*")
            .body(arc.as_slice().to_vec())
            .ok();
    }
    Response::builder()
        .header("Content-Type", "image/bmp")
        .header("Cache-Control", PIN_IMAGE_CACHE_CONTROL)
        .header("ETag", etag)
        .header("Access-Control-Allow-Origin", "*")
        .body(ink_domain::bmp::encode(img.w, img.h, &img.bgra))
        .ok()
}

/// `ink://` 프로토콜 비동기 처리기(`spawn_blocking` 워커에서 호출해 UI 메인 스레드를 막지 않는다).
pub fn serve_async<R: Runtime>(app: &AppHandle<R>, req: &Request<Vec<u8>>) -> Response<Vec<u8>> {
    let not_found = || Response::builder().status(404).body(Vec::new()).unwrap();
    let host = req.uri().host();
    let path = req.uri().path().trim_start_matches('/');
    let mut parts = path.split('/');
    let first = parts.next();
    if first == Some("el") || host == Some("el") {
        let raw_id = if host == Some("el") {
            path.to_string()
        } else {
            parts.collect::<Vec<_>>().join("/")
        };
        let id = crate::commands::draw::percent_decode_utf8(&raw_id);
        let Some(svc) = app.try_state::<std::sync::Arc<crate::elements::ElementService>>() else {
            return not_found();
        };
        let Ok((content_type, body)) = svc.load_asset(&id) else {
            return not_found();
        };
        return Response::builder()
            .header("Content-Type", content_type)
            .header("Cache-Control", "public, max-age=31536000, immutable")
            .header("X-Content-Type-Options", "nosniff")
            .header("Content-Security-Policy", "default-src 'none'; img-src 'self' data:; style-src 'unsafe-inline'")
            .header("Access-Control-Allow-Origin", "*")
            .body(body)
            .unwrap_or_else(|_| not_found());
    }
    if first == Some("blob") || host == Some("blob") {
        let raw_hash = if host == Some("blob") {
            path.to_string()
        } else {
            parts.next().unwrap_or_default().to_string()
        };
        let Some(store) = app.try_state::<std::sync::Arc<crate::elements::ElementBlobStore>>() else {
            return not_found();
        };
        let Some((content_type, body)) = store.get(&raw_hash) else {
            return not_found();
        };
        return Response::builder()
            .header("Content-Type", content_type)
            .header("Cache-Control", "private, max-age=3600")
            .header("X-Content-Type-Options", "nosniff")
            .header("Content-Security-Policy", "default-src 'none'; img-src 'self' data:; style-src 'unsafe-inline'")
            .header("Access-Control-Allow-Origin", "*")
            .body(body)
            .unwrap_or_else(|_| not_found());
    }
    if matches!(first, Some("thumb" | "recent")) {
        let Some(id) = parts.next().and_then(|s| s.parse::<u64>().ok()) else { return not_found() };
        let bmp = if first == Some("recent") {
            app.try_state::<ink_app::RecentThumbStore>()
                .and_then(|store| store.bmp(id))
        } else {
            app.try_state::<crate::adapters::ThumbStore>().and_then(|t| t.bmp(id))
        };
        let Some(bmp) = bmp else { return not_found() };
        return Response::builder().header("Content-Type", "image/bmp").header("Cache-Control", "no-store").header("Access-Control-Allow-Origin", "*").body(bmp).unwrap_or_else(|_| not_found());
    }
    if first == Some("vault") {
        let (Some(kind), Some(id)) = (parts.next(), parts.next()) else { return not_found() };
        let Some((mime, bytes)) = crate::clipboard_vault::read_asset(app, kind, id) else { return not_found() };
        return build_vault_asset_response(mime, bytes).unwrap_or_else(not_found);
    }
    if first == Some("pin") {
        let Some(id) = parts.next().and_then(|s| s.parse::<u64>().ok()) else { return not_found() };
        let Some(store) = app.try_state::<crate::pins::PinStore>() else { return not_found() };
        let Some(img) = store.get_image_source(id) else { return not_found() };
        return serve_pin_image_response(id, &img, req).unwrap_or_else(not_found);
    }
    let (Some("frame"), Some(s), Some(m)) = (first, parts.next(), parts.next()) else { return not_found() };
    let (Ok(session), Ok(monitor)) = (s.parse::<u64>(), m.parse::<u32>()) else { return not_found() };
    let Some(store) = app.try_state::<FrameStore>() else { return not_found() };
    let Some(f) = store.get(session, monitor) else { return not_found() };
    #[cfg(target_os = "macos")]
    let body = if req.uri().query() == Some("rgb=24") {
        ink_platform_macos::freeze::draw_bmp(&f).unwrap_or_else(|| ink_domain::bmp::encode(f.width, f.height, &f.bgra))
    } else {
        ink_domain::bmp::encode(f.width, f.height, &f.bgra)
    };
    #[cfg(not(target_os = "macos"))]
    let body = ink_domain::bmp::encode(f.width, f.height, &f.bgra);
    Response::builder()
        .header("Content-Type", "image/bmp")
        .header("Cache-Control", "no-store")
        // 확대경이 캔버스로 픽셀을 읽을 수 있게(crossorigin="anonymous")
        .header("Access-Control-Allow-Origin", "*")
        .body(body)
        .unwrap_or_else(|_| not_found())
}

/// 배치에 맞춰 오버레이 창을 만들고(없으면)·옮기고·남는 창을 닫는다. 메인 스레드 대기열에서만 부른다.
pub fn ensure_overlays<R: Runtime>(app: &AppHandle<R>, layout: &MonitorLayout) {
    #[cfg(target_os = "macos")]
    let space = ink_platform_macos::space();
    for m in &layout.monitors {
        let l = label(m.id);
        let w = match app.get_webview_window(&l) {
            Some(w) => w,
            None => {
                let ov_builder = crate::app_window(app, &l, WebviewUrl::App(overlay_url(m, layout).into()))
                    .title(crate::tr(app, "plugin.window.overlay"))
                    .decorations(false)
                    .transparent(true)
                    .shadow(false)
                    .resizable(false)
                    .always_on_top(true)
                    .skip_taskbar(true)
                    .visible(false)
                    .focused(false);
                #[cfg(target_os = "macos")]
                let ov_builder = ov_builder.tabbing_identifier(ink_platform_macos::window::PANEL_KEY_TAG);
                match ov_builder.build() {
                    Ok(w) => {
                        // 맥: 프리웜 show() 전에 Role::Overlay 및 모니터 배치를 적용해 일반 창/타 Space 노출을 막는다.
                        #[cfg(target_os = "macos")]
                        if let Ok(ns) = w.ns_window() {
                            // 화면을 덮는 창 — 우리가 올리지 않았는데 떠 있으면 내린다(`cover`).
                            ink_platform_macos::cover::register_named(&l, ns, "overlay");
                            ink_platform_macos::window::configure(ns, ink_platform_macos::window::Role::Overlay);
                            let _ = ink_platform_macos::window::place(ns, &space, m.bounds);
                        }
                        // 프리워밍 직전 투명 캔버스·Class B DWM 속성을 먼저 적용해 첫 프레임 흰 테두리 깜빡임을 막는다.
                        crate::chrome::apply_class_b(&w, true);
                        // Windows: Tauri show()는 MARKER_DONT_FOCUS를 끄고 SW_SHOW로 포그라운드를 훔칠 수 있어 WebView2 가시성만 켠다.
                        #[cfg(windows)]
                        {
                            let l_err = l.clone();
                            if let Err(e) = w.with_webview(move |view| unsafe {
                                if let Err(err) = view.controller().SetIsVisible(true) {
                                    log::warn!("오버레이 웹뷰 표시 준비 실패 ({l_err}): {err}");
                                }
                            }) {
                                log::warn!("오버레이 with_webview 실패 ({l}): {e}");
                            }
                            let _ = show_raw(&w, false);
                        }
                        #[cfg(target_os = "macos")]
                        {
                            if let Ok(ns) = w.ns_window() {
                                ink_platform_macos::window::order_front(ns);
                                ink_platform_macos::window::order_out(ns);
                            }
                        }
                        #[cfg(all(not(windows), not(target_os = "macos")))]
                        {
                            let _ = w.show();
                            let _ = show_raw(&w, false);
                        }
                        w
                    }
                    Err(e) => {
                        log::error!("overlay window {l}: {e}");
                        continue;
                    }
                }
            }
        };
        // 맥: 계약 물리 px → 그 화면 포인트로 직접 놓는다(혼합 배율 배치는 Tauri 물리 좌표와 다르다).
        // 메뉴 막대·Dock 위 층, 모든 Space·전체 화면 앱 위
        #[cfg(target_os = "macos")]
        let placed = w.ns_window().is_ok_and(|ns| {
            ink_platform_macos::window::configure(ns, ink_platform_macos::window::Role::Overlay);
            ink_platform_macos::window::place(ns, &space, m.bounds)
        });
        #[cfg(not(target_os = "macos"))]
        let placed = false;
        if !placed {
            // 위치 먼저(그 모니터 배율을 받게) → 크기
            let _ = w.set_position(PhysicalPosition::new(m.bounds.x, m.bounds.y));
            let _ = w.set_size(PhysicalSize::new(m.bounds.w as u32, m.bounds.h as u32));
        }
        crate::chrome::apply_class_b(&w, true);
    }
    #[cfg(target_os = "macos")]
    ink_platform_macos::freeze::prepare(&layout.monitors.iter().map(|m| m.id).collect::<Vec<_>>());
    let keep: Vec<String> = layout.monitors.iter().map(|m| label(m.id)).collect();
    for (l, w) in app.webview_windows() {
        if l.starts_with(PREFIX) && !keep.contains(&l) {
            #[cfg(target_os = "macos")]
            if let Ok(ns) = w.ns_window() {
                ink_platform_macos::window::order_out(ns);
                ink_platform_macos::cover::forget(ns);
            }
            let _ = w.destroy();
        }
    }
    if let Some(ch) = app.try_state::<CaptureChannels>() {
        ch.retain(&layout.monitors.iter().map(|m| m.id).collect::<Vec<_>>());
    }
}

/// 다른 스레드에서 메인 스레드 대기열로(즉시 실행이 아니라 이벤트 루프가 돈 뒤에).
pub fn defer<R: Runtime>(app: &AppHandle<R>, f: impl FnOnce(&AppHandle<R>) + Send + 'static) {
    let h = app.clone();
    tauri::async_runtime::spawn(async move {
        let inner = h.clone();
        if let Err(e) = h.run_on_main_thread(move || f(&inner)) {
            log::error!("defer to main thread failed: {e}");
        }
    });
}

pub struct TauriOverlayHost<R: Runtime> {
    pub app: AppHandle<R>,
    pub frames: FrameStore,
    #[cfg(windows)]
    pub freeze: ink_platform_windows::freeze::Freeze,
    #[cfg(windows)]
    window_capture_origin: Option<ink_platform_windows::events::ForegroundWindow>,
    /// 지금 세션의 모니터 배치(강조를 모니터별로 나눌 때)
    layout: Option<MonitorLayout>,
    /// 지금 세션의 단일 표면(A-1) 모드 여부 — true면 네이티브 창은 순수 원본만 표시
    single_surface: bool,
    thumbs: crate::adapters::ThumbStore,
    /// 잔상 400 ms 타이머 세대 — 새 세션 시작·숨기기가 오면 이전 타이머는 무시
    afterimage_gen: Arc<AtomicU64>,
    /// 현재 잔상/셔터 플래시로 오버레이 창이 떠 있는지 여부
    afterimage_active: Arc<AtomicBool>,
    /// 판서 진입 네이티브 덮개 세대 — `draw_ready`·숨김·새 세션이 오면 이전 1.5s 워치독/지연 표시를 무효화
    draw_cover_gen: Arc<AtomicU64>,
    /// 지금 캡처 세션에서 키를 받는 모니터(커서 모니터) — 멈춘 화면을 다시 띄운 뒤 키 창을 되돌릴 때
    focus_monitor: Option<u32>,
}

/// 판서 덮개 안전 시한이 아직 자기 세대인지. 새 캡처·판서 세션, 숨김, `draw_ready`가 세대를 올리면 거짓이다.
fn draw_cover_current(gen: &AtomicU64, cover_gen: u64) -> bool {
    gen.load(Ordering::SeqCst) == cover_gen
}

/// 썸네일 주소(`frame_url`과 같은 규칙).
fn thumbnail_url(kind: &str, id: u64) -> String {
    if cfg!(windows) || cfg!(target_os = "android") {
        format!("http://{SCHEME}.localhost/{kind}/{id}")
    } else {
        format!("{SCHEME}://localhost/{kind}/{id}")
    }
}

impl<R: Runtime> TauriOverlayHost<R> {
    pub fn new(app: AppHandle<R>, frames: FrameStore, thumbs: crate::adapters::ThumbStore) -> Self {
        Self {
            app,
            frames,
            #[cfg(windows)]
            freeze: Default::default(),
            #[cfg(windows)]
            window_capture_origin: None,
            layout: None,
            single_surface: false,
            thumbs,
            afterimage_gen: Arc::new(AtomicU64::new(0)),
            afterimage_active: Arc::new(AtomicBool::new(false)),
            draw_cover_gen: Arc::new(AtomicU64::new(0)),
            focus_monitor: None,
        }
    }

    fn bump_afterimage_gen(&self) -> u64 {
        self.afterimage_active.store(false, Ordering::SeqCst);
        self.afterimage_gen.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn bump_draw_cover_gen(&self) -> u64 {
        self.draw_cover_gen.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn flash_feedback(&mut self, session: u64, rect: PhysRect, layout: &MonitorLayout, flash: bool, duration_ms: u64) {
        if afterimage_targets(rect, layout).is_empty() {
            return;
        }
        let token = self.bump_afterimage_gen();
        let targets = afterimage_payloads_with(session, rect, layout, token, flash, duration_ms);
        let gen = self.afterimage_gen.clone();
        let active = self.afterimage_active.clone();
        crate::adapters::display_capture(&self.app, &targets, move |app, targets| {
            if gen.load(Ordering::SeqCst) != token {
                return;
            }
            // 시작 마법사는 캡처 연습 완료를 이 신호로 판정한다. 화면 쪽 구독이 자기 창 대상만 받으므로
            // 마법사가 열려 있으면 캡처마다 한 번 따로 보낸다(오버레이 그리기와 무관, 내용은 보지 않음).
            if let Some((_, first)) = targets.first() {
                if app.get_webview_window(crate::WIZARD).is_some() {
                    let _ = app.emit_to(crate::WIZARD, EVT_AFTERIMAGE, first);
                }
            }
            let mut shown_labels = Vec::with_capacity(targets.len());
            for (l, payload) in targets {
                let Some(w) = app.get_webview_window(l) else {
                    continue;
                };
                let _ = w.set_ignore_cursor_events(true);
                crate::chrome::apply_class_b(&w, true);
                // 그 창 기준 CSS 사각형을 그 창에만 — 화면(CaptureOverlay)이 SelectionFrame/셔터 플래시로 그린다
                let _ = app.emit_to(l.as_str(), EVT_AFTERIMAGE, payload);
                if show_raw(&w, true).is_ok() {
                    shown_labels.push(l.clone());
                } else {
                    let _ = w.set_ignore_cursor_events(false);
                }
            }
            if shown_labels.is_empty() {
                return;
            }
            active.store(true, Ordering::SeqCst);
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_millis(duration_ms)).await;
                if gen.load(Ordering::SeqCst) != token {
                    return;
                }
                let h = app.clone();
                let _ = app.run_on_main_thread(move || {
                    if gen.load(Ordering::SeqCst) != token {
                        return;
                    }
                    active.store(false, Ordering::SeqCst);
                    for l in &shown_labels {
                        if let Some(w) = h.get_webview_window(l) {
                            #[cfg(not(windows))]
                            let _ = show_raw(&w, false);
                            let _ = w.set_ignore_cursor_events(false);
                            crate::chrome::apply_class_b(&w, true);
                            // 클릭 통과 해제가 창 스타일을 다시 적용한다. 잔상 창은 그 뒤에 숨겨야 입력이 돌아간다.
                            #[cfg(windows)]
                            let _ = show_raw(&w, false);
                        }
                    }
                });
            });
        });
    }

    /// 정지 화면을 네이티브 창에 바로 그린다(Windows GDI·맥 CALayer). 모든 모니터에 그렸으면 true.
    /// `session.single_surface`가 true면 순수 원본 정지 프레임만 그려 WebView 단일 표면이 스크림과 틀을 전담한다.
    fn paint_native(&mut self, session: &OverlaySession, frames: &[Frame]) -> bool {
        #[cfg(windows)]
        {
            let mut all = !frames.is_empty();
            for f in frames {
                let Some(m) = session.monitors.iter().find(|m| m.id == f.monitor_id) else { continue };
                if session.single_surface {
                    all &= self.freeze.show_bright(m.id, m.bounds, f.bgra.clone(), f.width, f.height);
                } else {
                    let local = session.highlight.and_then(|r| r.intersect(&m.bounds)).map(|r| PhysRect::new(r.x - m.bounds.x, r.y - m.bounds.y, r.w, r.h));
                    all &= self.freeze.show(m.id, m.bounds, f.bgra.clone(), f.width, f.height, local);
                }
            }
            if !all {
                self.freeze.hide_all();
            }
            all
        }
        #[cfg(target_os = "macos")]
        {
            use ink_platform_macos::freeze;
            let space = ink_platform_macos::space();
            let mut all = !frames.is_empty();
            for f in frames {
                let Some(m) = session.monitors.iter().find(|m| m.id == f.monitor_id) else { continue };
                if session.single_surface {
                    all &= freeze::show_bright(m.id, &space, m.bounds, f.width, f.height, &f.bgra, freeze::FreezeShare::Excluded);
                } else {
                    let local = session.highlight.and_then(|r| r.intersect(&m.bounds)).map(|r| PhysRect::new(r.x - m.bounds.x, r.y - m.bounds.y, r.w, r.h));
                    all &= freeze::show(m.id, &space, m.bounds, f.width, f.height, &f.bgra, local, freeze::FreezeShare::Excluded);
                }
            }
            if !all {
                freeze::hide_all();
            }
            all
        }
        #[cfg(all(not(windows), not(target_os = "macos")))]
        {
            let _ = (session, frames);
            false
        }
    }

    fn hide_windows(&mut self) {
        self.bump_afterimage_gen();
        self.bump_draw_cover_gen();
        #[cfg(windows)]
        {
            // F2를 두 번 누르면 숨기기가 끝난 직후 전경 창을 읽는다. 그 전에 캡처 창이 가져간 포커스를 돌려준다.
            if let Some(origin) = self.window_capture_origin.take() {
                origin.restore_from(
                    self.app
                        .webview_windows()
                        .into_iter()
                        .filter(|(label, _)| label.starts_with(PREFIX) || label == crate::ISLAND)
                        .filter_map(|(_, window)| window.hwnd().ok().map(|hwnd| hwnd.0 as isize)),
                );
            }
            self.freeze.hide_all();
        }
        // 맥: 창을 숨기기 전에 커서를 화살표로(판서 `cursor: none`·캡처 십자가 숨긴 뒤에도 남지 않게).
        // on_main은 아래 Tauri hide()보다 먼저 메인 대기열에 들어간다.
        #[cfg(target_os = "macos")]
        on_main(&self.app, || {
            ink_platform_macos::window::reset_cursor();
            ink_platform_macos::freeze::hide_all();
        });
        for (l, w) in self.app.webview_windows() {
            if l.starts_with(PREFIX) {
                let _ = show_raw(&w, false);
                let _ = w.set_ignore_cursor_events(false);
                // R-SYS-6: 투명 배경·Class B 속성 다시 지정은 숨긴 뒤에(다음 진입의 시간을 쓰지 않게)
                crate::chrome::apply_class_b(&w, true);
            }
        }
        // 맥: 설정 창을 쓰는 중이 아니면 포커스를 원래 앱으로(전체 화면 앱에서 키가 계속 먹게)
        #[cfg(target_os = "macos")]
        if !self.app.get_webview_window(crate::SETTINGS).is_some_and(|w| w.is_visible().unwrap_or(false)) {
            ink_platform_macos::window::deactivate();
        }
        crate::pins::schedule_first_idle_prewarm(&self.app);
    }
}

/// 맥: 정지 화면 창은 메인 스레드에서만 만진다 — 다른 스레드면 메인 대기열로 넘긴다.
#[cfg(target_os = "macos")]
fn on_main<R: Runtime>(app: &AppHandle<R>, f: impl FnOnce() + Send + 'static) {
    if ink_platform_macos::freeze::on_main_thread() {
        f();
    } else if let Err(e) = app.run_on_main_thread(f) {
        log::error!("freeze to main thread failed: {e}");
    }
}

impl<R: Runtime> OverlayHost for TauriOverlayHost<R> {
    fn prepare(&mut self, layout: &MonitorLayout) {
        #[cfg(windows)]
        self.freeze.retain(&layout.monitors.iter().map(|m| m.id).collect::<Vec<_>>());
        if let Some(gate) = self.app.try_state::<OverlayPrewarmGate>() {
            if gate.prepare_or_defer(layout) {
                return;
            }
        }
        let layout = layout.clone();
        defer(&self.app, move |app| ensure_overlays(app, &layout));
    }

    fn recent_thumbnail_url(&self, id: u64) -> String {
        thumbnail_url("recent", id)
    }

    fn thumbnail(&mut self, w: u32, h: u32, bgra: Vec<u8>) -> Option<String> {
        (w > 0 && h > 0).then(|| thumbnail_url("thumb", self.thumbs.put(w, h, bgra)))
    }

    fn highlight(&mut self, session: u64, rect: Option<PhysRect>) {
        let _ = session;
        if self.single_surface {
            return;
        }
        #[cfg(windows)]
        if let Some(layout) = self.layout.clone() {
            for m in &layout.monitors {
                let local = rect.and_then(|r| r.intersect(&m.bounds)).map(|r| PhysRect::new(r.x - m.bounds.x, r.y - m.bounds.y, r.w, r.h));
                self.freeze.set_highlight(m.id, local);
            }
        }
        #[cfg(target_os = "macos")]
        if let Some(layout) = self.layout.clone() {
            on_main(&self.app, move || {
                for m in &layout.monitors {
                    let local = rect.and_then(|r| r.intersect(&m.bounds)).map(|r| PhysRect::new(r.x - m.bounds.x, r.y - m.bounds.y, r.w, r.h));
                    ink_platform_macos::freeze::set_highlight(m.id, local);
                }
            });
        }
        #[cfg(all(not(windows), not(target_os = "macos")))]
        let _ = rect;
    }

    fn show(&mut self, session: &OverlaySession, frames: Vec<Frame>) -> Result<Option<std::time::Instant>, String> {
        // 진행 중인 0.4초 잔상 타이머를 즉시 취소하고 클릭 통과를 푼다
        self.bump_afterimage_gen();
        // 판서에서 바로 캡처로 넘어오면 같은 네이티브 정지 창을 캡처 배경으로 다시 쓴다 — 판서 덮개 3초 시한이 이 배경을 숨기지 않게 무효화
        self.bump_draw_cover_gen();
        let windows: Vec<_> = session.monitors.iter().map(|m| (m, self.app.get_webview_window(&label(m.id)))).collect();
        if windows.iter().any(|(_, w)| w.is_none()) {
            // 아직 창을 만드는 중(시작 직후·모니터를 막 꽂음) — 다음 진입부터 된다
            self.prepare(&MonitorLayout::new(session.monitors.iter().map(|m| ink_domain::geometry::Monitor { id: m.id, bounds: m.bounds, work: m.work, scale: m.scale, primary: m.primary }).collect()));
            return Err("overlay windows not ready".into());
        }
        #[cfg(windows)]
        if session.kind == ink_domain::snapshot::CaptureKind::Window {
            self.window_capture_origin = ink_platform_windows::events::ForegroundWindow::current_external();
        }
        // 화면 쪽 잔상은 새 `overlay` 알림을 받으면 스스로 걷는다
        for (l, w) in self.app.webview_windows() {
            if l.starts_with(PREFIX) {
                let _ = w.set_ignore_cursor_events(false);
            }
        }
        self.frames.put(session.session, &frames);
        self.layout = Some(MonitorLayout::new(
            session.monitors.iter().map(|m| ink_domain::geometry::Monitor { id: m.id, bounds: m.bounds, work: m.work, scale: m.scale, primary: m.primary }).collect(),
        ));
        self.single_surface = session.single_surface;
        // 1) 정지 화면(어둡게 + 강조만 밝게)을 네이티브 창에 바로 그린다 — 눈에 보이는 첫 변화(진입 시간의 끝점)
        let native = self.paint_native(session, &frames);
        let painted_at = native.then(std::time::Instant::now);
        let mut payload = session.clone();
        payload.native_frame = native;
        for m in &mut payload.monitors {
            m.frame_url = Some(frame_url(session.session, m.id));
        }
        // 2) 웹뷰 오버레이(투명: 어둡게·선택·확대경)를 그 위에. 위치·크기·투명 배경은 prepare·hide에서 미리 맞춰 둠
        crate::emit_to_labels(&self.app, EVT_OVERLAY, &payload, |l| l.starts_with(PREFIX))
            .map_err(|e| e.to_string())?;
        let cursor = session.cursor;
        for (_, w) in &windows {
            show_raw(w.as_ref().expect("checked above"), true).map_err(|e| e.to_string())?;
        }
        let focus = session.monitors.iter().find(|m| m.bounds.contains(cursor)).or(session.monitors.first());
        self.focus_monitor = focus.map(|m| m.id);
        if let Some(m) = focus {
            if let Some(w) = self.app.get_webview_window(&label(m.id)) {
                focus_raw(&w);
            }
        }
        Ok(painted_at)
    }

    fn show_draw(&mut self, session: &ink_app::DrawSession, frame: Option<Frame>) -> Result<Option<String>, String> {
        self.show_draw_with_cover(session, frame, None)
    }

    fn show_draw_with_cover(
        &mut self,
        session: &ink_app::DrawSession,
        frame: Option<Frame>,
        cover: Option<&Frame>,
    ) -> Result<Option<String>, String> {
        let m = &session.monitor;
        // 창은 prepare(배치가 바뀌면 다시 맞춤)가 미리 만들어 둔다 — 아직이면 다음 진입부터
        let w = self.app.get_webview_window(&label(m.id)).ok_or("overlay window not ready")?;
        // 확정 직후 0.4초 잔상 중에 판서가 열릴 수 있다([판서로]·Alt+1을 바로 누름) — 잔상 타이머가 이 창을 숨기지 않게
        // 취소하고 클릭 통과를 푼다. 잔상 그림은 화면(CaptureOverlay)이 `screen-ink://draw` 알림을 받으면 스스로 걷는다.
        // 다른 모니터의 잔상 창은 여기서 바로 숨긴다.
        self.bump_afterimage_gen();
        let target = label(m.id);
        for (l, other) in self.app.webview_windows() {
            if !l.starts_with(PREFIX) {
                continue;
            }
            let _ = other.set_ignore_cursor_events(false);
            if l != target {
                let _ = show_raw(&other, false);
            }
        }
        // 판서는 네이티브 정지 창·강조를 쓰지 않는다(배경도 확대·이동과 같은 변환으로 웹뷰가 그림, A §2.5)
        self.layout = None;
        let url = match &frame {
            Some(f) => {
                self.frames.put(session.session, std::slice::from_ref(f));
                let url = frame_url(session.session, m.id);
                #[cfg(target_os = "macos")]
                let url = format!("{url}?rgb=24");
                Some(url)
            }
            None => {
                self.frames.put(session.session, &[]);
                None
            }
        };
        // 확대 연계 판서(`zoom_linked`)는 동결 배경(`FrozenBackdrop`)을 기본으로 쓰되,
        // 동결 배경이 없어 코어가 사전 샘플링 덮개(`cover`)를 전달했거나 일반 화면 판서일 때는
        // 웹뷰 첫 페인트가 뜰 때까지 네이티브 정지 덮개로 1× 실화면·검정 번쩍임을 막는다.
        let cover_gen = self.bump_draw_cover_gen();
        let cover_frame = cover.or_else(|| (!session.zoom_linked).then_some(frame.as_ref()).flatten());
        let has_cover = cover_frame.is_some();
        if let Some(cf) = cover_frame {
            #[cfg(windows)]
            let _ = self.freeze.show_bright(m.id, m.bounds, cf.bgra.clone(), cf.width, cf.height);
            #[cfg(target_os = "macos")]
            {
                let gen_ref = self.draw_cover_gen.clone();
                let monitor_id = m.id;
                let bounds = m.bounds;
                let w_px = cf.width;
                let h_px = cf.height;
                let bgra = cf.bgra.clone();
                on_main(&self.app, move || {
                    if draw_cover_current(&gen_ref, cover_gen) {
                        let space = ink_platform_macos::space();
                        let _ = ink_platform_macos::freeze::show_bright(
                            monitor_id,
                            &space,
                            bounds,
                            w_px,
                            h_px,
                            &bgra,
                            ink_platform_macos::freeze::FreezeShare::Shared,
                        );
                    }
                });
            }
            #[cfg(all(not(windows), not(target_os = "macos")))]
            let _ = (cf, cover_gen);
        }
        // 투명 창을 먼저 보여도 화면은 그대로다(배경 = 방금 찍은 그 화면). 세션 알림은 서비스가 곧 보낸다.
        if let Err(e) = show_raw(&w, true) {
            if has_cover {
                self.hide_draw_cover();
            }
            return Err(e.to_string());
        }
        #[cfg(windows)]
        if let Some(f) = &frame {
            prefetch_draw_frame(&w, session.session, f.clone());
        }
        focus_raw(&w);
        #[cfg(windows)]
        if log::log_enabled!(log::Level::Debug) {
            log::debug!("draw enter cursor_probe={:?}", ink_platform_windows::events::cursor_probe());
        }
        if has_cover {
            let app = self.app.clone();
            let gen_ref = self.draw_cover_gen.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_millis(3000)).await;
                if !draw_cover_current(&gen_ref, cover_gen) {
                    return;
                }
                // 메인 스레드 대기열에 있는 동안 새 덮개·캡처 배경이 그려졌을 수 있다 — 숨기기 직전에 한 번 더 본다
                #[cfg(target_os = "macos")]
                on_main(&app, move || {
                    if draw_cover_current(&gen_ref, cover_gen) {
                        ink_platform_macos::freeze::hide_all();
                    }
                });
                #[cfg(windows)]
                let _ = app.run_on_main_thread(move || {
                    if draw_cover_current(&gen_ref, cover_gen) {
                        ink_platform_windows::freeze::hide_all_active();
                    }
                });
                #[cfg(all(not(windows), not(target_os = "macos")))]
                let _ = &app;
            });
        }
        let session_id = session.session;
        let app_timeout = self.app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_millis(3000)).await;
            let h = app_timeout.clone();
            let _ = app_timeout.run_on_main_thread(move || {
                if let Some(ink) = h.try_state::<crate::Ink>() {
                    let mut s = ink.lock();
                    if s.timeout_draw_ready(session_id) {
                        s.emit_state();
                    }
                }
            });
        });
        Ok(url)
    }

    fn hide_draw_cover(&mut self) {
        self.bump_draw_cover_gen();
        #[cfg(windows)]
        self.freeze.hide_all();
        #[cfg(target_os = "macos")]
        on_main(&self.app, || {
            ink_platform_macos::freeze::hide_all();
        });
    }

    fn hide(&mut self, session: u64) {
        self.hide_windows();
        self.frames.drop_session(session);
    }

    fn recover_stalled(&mut self, session: u64) -> Option<String> {
        let _ = session;
        let layout = self.layout.clone()?;
        let mut notes = Vec::new();
        for m in &layout.monitors {
            let Some(w) = self.app.get_webview_window(&label(m.id)) else { continue };
            // 맥: 지금 Space에 다시 끼운다(정책 비웠다 되돌리기 — 웹뷰가 다시 보이는 페이지가 되어 그리기를 재개한다)
            #[cfg(target_os = "macos")]
            if let Ok(ns) = w.ns_window() {
                let before = ink_platform_macos::space_join::panel_state(ns).map_or_else(|| "unknown".to_string(), |s| s.to_string());
                let restuck = ink_platform_macos::space_join::rejoin(ns);
                let _ = ink_platform_macos::window::place(ns, &ink_platform_macos::space(), m.bounds);
                notes.push(format!("monitor {}: {before}; restuck {restuck}", m.id));
                continue;
            }
            let _ = show_raw(&w, true);
            notes.push(format!("monitor {}: re-shown", m.id));
        }
        if let Some(w) = self.focus_monitor.and_then(|id| self.app.get_webview_window(&label(id))) {
            focus_raw(&w);
        }
        Some(notes.join("; "))
    }

    fn hide_keep_frames(&mut self, _session: u64) {
        self.hide_windows();
    }

    fn drop_held_frames(&mut self, session: u64) {
        self.frames.drop_session(session);
    }

    fn flash_afterimage(&mut self, session: u64, rect: PhysRect, layout: &MonitorLayout) {
        self.flash_feedback(session, rect, layout, false, AFTERIMAGE_DURATION_MS);
    }

    fn flash_shutter(&mut self, session: u64, rect: PhysRect, layout: &MonitorLayout) {
        self.flash_feedback(session, rect, layout, true, SHUTTER_FLASH_DURATION_MS);
    }

    fn cancel_afterimage(&mut self) {
        if !self.afterimage_active.swap(false, Ordering::SeqCst) {
            return;
        }
        self.bump_afterimage_gen();
        for (l, w) in self.app.webview_windows() {
            if l.starts_with(PREFIX) {
                #[cfg(not(windows))]
                let _ = show_raw(&w, false);
                let _ = w.set_ignore_cursor_events(false);
                crate::chrome::apply_class_b(&w, true);
                #[cfg(windows)]
                let _ = show_raw(&w, false);
            }
        }
    }

    fn request_commit(&mut self, request: &ink_app::capture::CommitRequest) -> bool {
        // 이 세션의 오버레이 창마다(주석을 쥔 창만 답한다)
        let labels: Vec<String> = match &self.layout {
            Some(layout) => layout.monitors.iter().map(|m| label(m.id)).collect(),
            None => return false,
        };
        let mut sent = false;
        for l in labels {
            if self.app.get_webview_window(&l).is_some() {
                sent |= self.app.emit_to(l.as_str(), EVT_CAPTURE_COMMIT, request).is_ok();
            }
        }
        sent
    }

    fn overlay_window_handle(&self, monitor_id: u32) -> Option<isize> {
        #[cfg(windows)]
        {
            self.app.get_webview_window(&label(monitor_id)).and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize)
        }
        #[cfg(not(windows))]
        {
            let _ = monitor_id;
            None
        }
    }

    fn set_keep_warm(&mut self, warm: bool) {
        #[cfg(windows)]
        windows_webview::set_keep_warm(&self.app, warm);
        #[cfg(not(windows))]
        let _ = warm;
    }
}

/// Windows: 창만 보이기·숨기기(웹뷰 렌더러는 깨어 있게). 다른 곳: Tauri 기본.
pub(crate) fn show_raw<R: Runtime>(w: &tauri::WebviewWindow<R>, show: bool) -> tauri::Result<()> {
    #[cfg(windows)]
    {
        let h = w.hwnd()?;
        ink_platform_windows::events::set_window_shown(h.0 as isize, show);
        Ok(())
    }
    // 맥: Tauri show()는 맨 앞으로 올리기를 나중으로 미룬다 → 그 전에 활성화하면 우리 창이 있던 다른 Space로
    // 넘어간다. 지금 Space에 바로 올리고 Tauri show() 중복 호출은 피한다.
    #[cfg(target_os = "macos")]
    if show {
        if let Ok(ns) = w.ns_window() {
            ink_platform_macos::window::order_front(ns);
            return Ok(());
        }
    } else {
        // 숨기기는 작업 스레드에서도 온다 — 메인 스레드에 창을 묻지 않고 이름으로 의도만 적는다(덮개 창만 해당).
        ink_platform_macos::cover::set_intent_named(w.label(), false);
    }
    #[cfg(not(windows))]
    {
        if show {
            w.show()
        } else {
            w.hide()
        }
    }
}

pub(crate) fn focus_raw<R: Runtime>(w: &tauri::WebviewWindow<R>) {
    #[cfg(windows)]
    {
        let mut focused = false;
        if let Ok(h) = w.hwnd() {
            focused = ink_platform_windows::events::focus_window(h.0 as isize);
        }
        if !focused {
            let _ = w.set_focus();
        }
        // Alt+2 → Alt+1 전환 직후에도 WebView2 컨트롤러가 즉시 키 입력(Ctrl+드래그 도형·단축키)을 받게 한다.
        let _ = w.with_webview(|view| unsafe {
            use webview2_com::Microsoft::Web::WebView2::Win32::COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC;
            if let Err(e) = view.controller().MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC) {
                log::debug!("webview MoveFocus skipped: {e}");
            }
        });
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(ns) = w.ns_window() {
            ink_platform_macos::window::make_key(ns);
            return;
        }
        let _ = w.set_focus();
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = w.set_focus();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 자기_모니터_밖_점만_실제_커서로() {
        use ink_app::CaptureInput as I;
        use ink_domain::geometry::PhysPoint;
        let mon = PhysRect::new(0, 0, 3840, 2160);
        let cursor = || PhysPoint { x: 3940, y: 300 };
        // 모니터 안: 그대로(커서를 읽지 않는다)
        let kept = pointer_inside(I::Down { x: 3000, y: 1000, button: 0 }, mon, || panic!("안쪽 점은 커서를 읽지 않는다"));
        assert!(matches!(kept, I::Down { x: 3000, y: 1000, button: 0 }));
        // 4K(2배) 웹뷰가 옆 FHD(1배) 점을 자기 배율로 환산한 값 → 실제 커서
        assert!(matches!(pointer_inside(I::Move { x: 4040, y: 600 }, mon, cursor), I::Move { x: 3940, y: 300 }));
        assert!(matches!(pointer_inside(I::Up { x: 4040, y: 600, button: 0 }, mon, cursor), I::Up { x: 3940, y: 300, button: 0 }));
        // 점이 없는 입력은 그대로
        assert!(matches!(pointer_inside(I::Wheel { dy: 1 }, mon, || panic!("점 없음")), I::Wheel { dy: 1 }));
        assert_eq!(monitor_of(&label(1)), Some(1));
        assert_eq!(monitor_of("ink-island"), None);
    }

    #[test]
    fn 캡처_화면을_띄우면_앞_판서의_덮개_시한은_더_이상_배경을_숨기지_않는다() {
        let app = tauri::test::mock_app();
        let mut host = TauriOverlayHost::new(app.handle().clone(), FrameStore::default(), crate::adapters::ThumbStore::default());
        // 판서가 네이티브 덮개를 띄우며 받은 세대 — 3초 시한은 이 세대일 때만 정지 창을 숨긴다
        let cover_gen = host.bump_draw_cover_gen();
        assert!(draw_cover_current(&host.draw_cover_gen, cover_gen));

        // draw_ready 전에 F1로 넘어가 같은 정지 창을 캡처 배경으로 띄운다
        let session = OverlaySession {
            session: 7,
            kind: ink_domain::snapshot::CaptureKind::Region,
            monitors: Vec::new(),
            cursor: PhysPoint { x: 0, y: 0 },
            native_frame: false,
            single_surface: false,
            magnet_enabled: false,
            epoch: 0,
            highlight: None,
            fixed_size: None,
            restored_annotations: None,
        };
        let _ = host.show(&session, Vec::new());
        assert!(!draw_cover_current(&host.draw_cover_gen, cover_gen), "캡처 배경이 뜬 뒤 앞 판서의 시한은 무효여야 한다");

        // 다음 판서 덮개는 새 세대로 다시 유효하다
        let next = host.bump_draw_cover_gen();
        assert!(draw_cover_current(&host.draw_cover_gen, next));
        assert!(!draw_cover_current(&host.draw_cover_gen, cover_gen));
    }

    #[test]
    fn 이미지_주소와_창_이름() {
        assert_eq!(label(1), "ink-overlay-1");
        let u = frame_url(7, 1);
        assert!(u.ends_with("/frame/7/1"));
        if cfg!(windows) {
            assert_eq!(u, "http://ink.localhost/frame/7/1");
        }
    }

    #[test]
    fn 오버레이_주소는_플랫폼_주_모니터를_알린다() {
        let mon = |id: u32, x: i32, primary: bool| Monitor {
            id,
            bounds: PhysRect::new(x, 0, 1920, 1080),
            work: PhysRect::new(x, 0, 1920, 1040),
            scale: 1.0,
            primary,
        };
        // Windows처럼 id가 x좌표 순이면 주 모니터가 0번이 아닐 수 있다(왼쪽 보조 · 오른쪽 주)
        let layout = MonitorLayout::new(vec![mon(0, -1920, false), mon(1, 0, true)]);
        assert_eq!(overlay_url(&layout.monitors[0], &layout), "index.html?view=overlay&monitor=0&primary=0");
        assert_eq!(overlay_url(&layout.monitors[1], &layout), "index.html?view=overlay&monitor=1&primary=1");
        // 주 표시가 없으면 첫 모니터를 주로 본다(MonitorLayout::primary와 같음)
        let none = MonitorLayout::new(vec![mon(0, 0, false), mon(1, 1920, false)]);
        assert_eq!(overlay_url(&none.monitors[0], &none), "index.html?view=overlay&monitor=0&primary=1");
        assert_eq!(overlay_url(&none.monitors[1], &none), "index.html?view=overlay&monitor=1&primary=0");
    }

    #[test]
    fn 프레임은_지금_세션만_쥔다() {
        let s = FrameStore::default();
        s.put(1, &[Frame { monitor_id: 0, width: 1, height: 1, bgra: Arc::new(vec![1]) }]);
        s.put(2, &[Frame { monitor_id: 0, width: 1, height: 1, bgra: Arc::new(vec![2]) }]);
        assert!(s.get(1, 0).is_none());
        assert_eq!(s.get(2, 0).unwrap().bgra.as_slice(), &[2]);
        // 되살리기 대기 중 다른 세션으로 drop_session을 불러도 지금 세션(2)은 남고, 자기 세션(2)이나 새 put으로 비워진다
        s.drop_session(1);
        assert_eq!(s.get(2, 0).unwrap().bgra.as_slice(), &[2]);
        s.drop_session(2);
        assert!(s.get(2, 0).is_none());
    }

    #[test]
    fn 잔상_대상_모니터와_혼합_배율_좌표() {
        use ink_domain::geometry::Monitor;
        let layout = MonitorLayout::new(vec![
            Monitor { id: 0, bounds: PhysRect::new(0, 0, 1920, 1080), work: PhysRect::new(0, 0, 1920, 1040), scale: 1.0, primary: true },
            Monitor { id: 1, bounds: PhysRect::new(1920, 0, 2880, 1800), work: PhysRect::new(1920, 0, 2880, 1728), scale: 1.5, primary: false },
        ]);
        // 두 모니터에 걸친 사각형
        let targets = afterimage_targets(PhysRect::new(1820, 300, 400, 150), &layout);
        assert_eq!(targets.len(), 2);
        assert_eq!(targets[0], (0, CssRect { x: 1820.0, y: 300.0, w: 400.0, h: 150.0 }));
        assert_eq!(targets[1].0, 1);
        assert!((targets[1].1.x - (-100.0 / 1.5)).abs() < 1e-6);
        assert!((targets[1].1.y - 200.0).abs() < 1e-6);
        assert!((targets[1].1.w - (400.0 / 1.5)).abs() < 1e-6);
        assert!((targets[1].1.h - 100.0).abs() < 1e-6);
        // 빈 사각형은 대상 없음
        assert!(afterimage_targets(PhysRect::new(0, 0, 0, 10), &layout).is_empty());
        // 창마다 그 창 CSS 사각형을 담은 알림(eval 스크립트 없음 — 화면이 SelectionFrame으로 그림)
        let sent = afterimage_payloads(4, PhysRect::new(1820, 300, 400, 150), &layout, 9);
        assert_eq!(sent.iter().map(|(l, _)| l.as_str()).collect::<Vec<_>>(), ["ink-overlay-0", "ink-overlay-1"]);
        assert_eq!(sent[1].1.monitor_id, 1);
        assert_eq!(sent[1].1.css, targets[1].1);
        let json = serde_json::to_value(&sent[0].1).unwrap();
        assert_eq!(
            json,
            serde_json::json!({ "session": 4, "rect": { "x": 1820, "y": 300, "w": 400, "h": 150 }, "durationMs": 400, "monitorId": 0, "css": { "x": 1820.0, "y": 300.0, "w": 400.0, "h": 150.0 }, "token": 9 })
        );
        assert!(afterimage_payloads(4, PhysRect::new(0, 0, 0, 10), &layout, 9).is_empty());

        let shutter = afterimage_payloads_with(5, PhysRect::new(0, 0, 1920, 1080), &layout, 12, true, SHUTTER_FLASH_DURATION_MS);
        assert_eq!(shutter.len(), 1);
        assert_eq!(shutter[0].0, "ink-overlay-0");
        assert!(shutter[0].1.flash);
        assert_eq!(shutter[0].1.duration_ms, SHUTTER_FLASH_DURATION_MS);
        let shutter_json = serde_json::to_value(&shutter[0].1).unwrap();
        assert_eq!(shutter_json["flash"], true);
        assert_eq!(shutter_json["durationMs"], SHUTTER_FLASH_DURATION_MS);
    }

    #[test]
    fn 크로스_모니터_배치와_늦은_놓기_스냅백_방지() {
        use ink_app::capture::MoveSample;
        use ink_app::CaptureInput as I;
        use ink_domain::geometry::PhysPoint;

        let owner = PhysRect::new(0, 0, 3840, 2160);
        let mut last_outside = None;

        // 1) 음수 좌표 보조 모니터에서 이동 묶음: 안쪽 표본은 유지, 바깥 표본은 실제 커서(-420, 300)로 교정
        let mut step = 0;
        let resolved = resolve_cross_monitor_input(
            I::MoveBatch {
                session: Some(1),
                gesture_id: Some(1),
                samples: vec![
                    MoveSample { x: 100, y: 100, alt: Some(false), shift: Some(false), seq: Some(1) },
                    MoveSample { x: -800, y: 600, alt: Some(false), shift: Some(false), seq: Some(2) },
                ],
            },
            owner,
            &mut last_outside,
            || {
                step += 1;
                PhysPoint { x: -420, y: 300 }
            },
        );
        assert_eq!(step, 1);
        assert_eq!(last_outside, Some(PhysPoint { x: -420, y: 300 }));
        let I::MoveBatch { samples, .. } = resolved else { panic!("expected MoveBatch") };
        assert_eq!(samples[0].x, 100);
        assert_eq!(samples[1].x, -420);
        assert_eq!(samples[1].y, 300);

        // 2) 놓기 시점이 늦어 커서가 owner로 돌아온 상태여도 webview 좌표가 밖이면 last_outside 유지(스냅백 방지)
        let up_resolved = resolve_cross_monitor_input(
            I::GestureUp {
                x: -810,
                y: 610,
                button: 0,
                alt: Some(false),
                shift: Some(false),
                seq: Some(3),
                gesture_id: Some(1),
                tail_moves: vec![],
            },
            owner,
            &mut last_outside,
            || PhysPoint { x: 50, y: 50 },
        );
        let I::GestureUp { x, y, .. } = up_resolved else { panic!("expected GestureUp") };
        assert_eq!((x, y), (-420, 300));
        assert_eq!(last_outside, None);
    }

    #[cfg(windows)]
    #[test]
    fn memory_subclass_id_routes_deferred_windows_and_overlays() {
        use super::windows_webview::{memory_subclass_id, DEFERRED_LOW_SUBCLASS_ID, OVERLAY_SUBCLASS_ID};

        assert_eq!(memory_subclass_id("ink-overlay-0"), OVERLAY_SUBCLASS_ID);
        assert_eq!(memory_subclass_id("ink-overlay-2"), OVERLAY_SUBCLASS_ID);
        assert_eq!(memory_subclass_id(crate::ISLAND), DEFERRED_LOW_SUBCLASS_ID);
        assert_eq!(memory_subclass_id("ink-zoom-hud"), DEFERRED_LOW_SUBCLASS_ID);
        assert_eq!(memory_subclass_id(crate::CAPTURE_TOAST), DEFERRED_LOW_SUBCLASS_ID);
        assert_ne!(memory_subclass_id("settings"), OVERLAY_SUBCLASS_ID);
        assert_ne!(memory_subclass_id("settings"), DEFERRED_LOW_SUBCLASS_ID);
        assert_ne!(memory_subclass_id(crate::POPOVER), DEFERRED_LOW_SUBCLASS_ID);
    }

    #[test]
    fn vault_asset_responses_use_private_cache_control() {
        assert_eq!(VAULT_ASSET_CACHE_CONTROL, "private, max-age=300");
        let resp = build_vault_asset_response("image/webp", b"webp".to_vec()).unwrap();
        assert_eq!(
            resp.headers().get("cache-control").and_then(|v| v.to_str().ok()),
            Some("private, max-age=300")
        );
        assert_eq!(
            resp.headers().get("content-type").and_then(|v| v.to_str().ok()),
            Some("image/webp")
        );
        assert_eq!(resp.body().as_slice(), b"webp");
    }

    #[test]
    fn pin_image_response_revalidates_etag_without_recloning_body() {
        let img = crate::pins::PinImageSource {
            w: 2,
            h: 2,
            bgra: Arc::new(vec![10, 20, 30, 128, 40, 50, 60, 255, 70, 80, 90, 255, 100, 110, 120, 200]),
            has_alpha: true,
            encoded_png: Arc::new(std::sync::OnceLock::new()),
            display: crate::pins::PinDisplay::default(),
        };
        let req1 = Request::builder()
            .uri("http://ink.localhost/pin/42")
            .body(Vec::new())
            .unwrap();
        let resp1 = serve_pin_image_response(42, &img, &req1).expect("cold png response");
        assert_eq!(resp1.status(), 200);
        assert!(!resp1.body().is_empty());
        let etag = resp1
            .headers()
            .get("etag")
            .and_then(|v| v.to_str().ok())
            .expect("etag header")
            .to_string();
        assert_eq!(etag, "\"pin-42-orig\"");
        assert_eq!(
            resp1.headers().get("cache-control").and_then(|v| v.to_str().ok()),
            Some("no-store"),
            "핀 그림은 재실행·같은 번호 재사용 때 겹치지 않게 캐시하지 않는다"
        );

        let req2 = Request::builder()
            .uri("http://ink.localhost/pin/42")
            .header("if-none-match", &etag)
            .body(Vec::new())
            .unwrap();
        let resp2 = serve_pin_image_response(42, &img, &req2).expect("304 response");
        assert_eq!(resp2.status(), 304);
        assert!(resp2.body().is_empty(), "304 revalidation must not clone image bytes");
    }
}
