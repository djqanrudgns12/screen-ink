//! 캡처 핀(R-CAP-29) · 클립보드 붙이기(`pin` / `pinToggle`) 창 어댑터:
//! Tauri 창 `ink-pin-<id>` + 그림 주소 `ink://localhost/pin/<id>`.
//!
//! - 상태 원본(`visible`·목록·그림·텍스트·배정 테마)은 `InkService`가 쥐고, 잠금 순서는 `Ink → PinStore`만 허용한다.
//! - macOS에서는 `TaoPanel`(`Role::Pin`, `PIN_LEVEL = 3`, `ALL_SPACES`)을 생성 시점부터 할당해 `object_setClass` KVO
//!   손상 없이 `orderFrontRegardless` / `orderOut` / `make_key`로 Space 점프·앱 활성화 없이 띄우고 숨긴다.
//! - Windows에서는 `WS_EX_TOOLWINDOW` + `SetIsVisible(true)` + `SW_SHOWNOACTIVATE` / `SW_HIDE`로 제어한다.

use ink_app::{PinOpenKind, PinOpenSpec};
use ink_domain::geometry::{LogicalRect, MonitorLayout, PhysPoint, PhysRect};
use ink_domain::pin::{
    compute_pin_resize, next_zoom, rescue_pin_to_layout, zoom_rect_logical, ParsedColor, PinChromeInsets, PinContentKind, ResizeDir, ResizeSessionInput,
    COLOR_USER_MAX_LOGICAL, COLOR_USER_MIN_LOGICAL, IMAGE_USER_MIN_LOGICAL, TEXT_USER_MIN_LOGICAL,
};
use ink_domain::resample::downsample_bgra_lanczos3;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::Duration;
#[cfg(not(windows))]
use tauri::menu::{IsMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::{AppHandle, Emitter, Manager, Runtime, WebviewUrl, WindowEvent};
#[cfg(not(any(windows, target_os = "macos")))]
use tauri::{PhysicalPosition, PhysicalSize};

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

pub const EVT_PIN_STYLE: &str = "screen-ink://pin-style";
pub const EVT_PIN_IMAGE_READY: &str = "screen-ink://pin-image-ready";
pub const EVT_PIN_ACTIVATE: &str = "screen-ink://pin-activate";

const STANDBY_REPLENISH_DELAY: Duration = Duration::from_millis(350);
const STANDBY_INIT_SIZE: (f64, f64) = (240.0, 180.0);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum StandbyPinState {
    #[default]
    Idle,
    Building { id: u64, awaited: bool },
    Ready { id: u64 },
}

#[derive(Clone)]
pub(crate) enum StandbyBuildReady {
    Activate(PinEntry),
    Parked,
    Discard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OpenStandbyPlan {
    UseReady,
    AwaitBuilding,
    ColdBuild { destroy_stale_ready: Option<u64> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PrewarmClaim {
    Skip,
    Start { target_id: u64, destroy_stale_ready: Option<u64> },
}

#[derive(Default)]
struct StandbySlot {
    state: StandbyPinState,
    highest_opened_id: u64,
    shutting_down: bool,
}

type SharedPngCache = Arc<OnceLock<Option<Arc<Vec<u8>>>>>;
type BgPngEncodeTask = (u32, u32, Arc<Vec<u8>>, SharedPngCache);

/// 휠·크기 조절이 이어지는 동안 축소 작업을 미루는 시간(마지막 단계만 실제로 줄인다).
const DISPLAY_DEBOUNCE: Duration = Duration::from_millis(120);

#[derive(Clone)]
pub struct DisplayCache {
    pub rev: u64,
    pub content_type: &'static str,
    pub bytes: Arc<Vec<u8>>,
    /// 화면이 불러갈 주소(`…/pin/<id>?dw=..&dh=..&rev=..`).
    pub url: String,
}

/// 표시본 결정(`PinDisplay::plan`).
#[derive(Debug, PartialEq)]
enum DisplayPlan {
    /// 화면이 이미 원본을 보이고 있다(다시 불러오지 않는다 — 큰 그림의 원본 BMP 재인코딩·재디코딩 방지).
    Keep,
    /// 원본으로 돌아가라고 화면에 알린다.
    ShowOriginal { rev: u64 },
    /// `dst` 크기 축소본을 만들어 알린다.
    Downsample { rev: u64, dst: (u32, u32) },
}

/// 핀 그림 표시본 상태(원본 또는 축소본). 세대(`rev`)로 늦게 끝난 축소 작업을 버리고, 첫 축소본을 기다리는 동안
/// 화면이 거대한 원본을 먼저 불러오지 않도록 `pending`을 알린다.
#[derive(Clone, Default)]
pub struct PinDisplay {
    cache: Arc<Mutex<Option<DisplayCache>>>,
    gen: Arc<AtomicU64>,
    pending: Arc<AtomicBool>,
}

impl PinDisplay {
    fn lock_cache(&self) -> MutexGuard<'_, Option<DisplayCache>> {
        self.cache.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn is_current(&self, rev: u64) -> bool {
        self.gen.load(Ordering::SeqCst) == rev
    }

    /// 원본 `src`를 물리 px 칸 `slot`에 그릴 때의 표시본을 정한다(새 세대를 열어 진행 중인 이전 작업은 버린다).
    fn plan(&self, src: (u32, u32), slot: (u32, u32)) -> DisplayPlan {
        let rev = self.gen.fetch_add(1, Ordering::SeqCst) + 1;
        match ink_domain::pin::display_downsample_size(src, slot) {
            Some(dst) => {
                self.pending.store(true, Ordering::SeqCst);
                DisplayPlan::Downsample { rev, dst }
            }
            None => {
                let had_cache = self.lock_cache().take().is_some();
                let was_pending = self.pending.swap(false, Ordering::SeqCst);
                if had_cache || was_pending {
                    DisplayPlan::ShowOriginal { rev }
                } else {
                    DisplayPlan::Keep
                }
            }
        }
    }

    /// 100% 복원: 진행 중인 작업을 버리고 원본으로 돌린다. 화면에 알릴 세대.
    fn reset(&self) -> u64 {
        let rev = self.gen.fetch_add(1, Ordering::SeqCst) + 1;
        *self.lock_cache() = None;
        self.pending.store(false, Ordering::SeqCst);
        rev
    }

    /// 축소 작업 결과를 반영한다. 여전히 최신 세대면 화면에 알릴 주소(실패면 원본 주소)를 돌려준다.
    fn finish(&self, id: u64, rev: u64, out: Option<(&'static str, Vec<u8>, (u32, u32))>) -> Option<String> {
        let mut cache = self.lock_cache();
        if !self.is_current(rev) {
            return None;
        }
        self.pending.store(false, Ordering::SeqCst);
        match out {
            Some((content_type, bytes, (w, h))) => {
                let url = format!("{}?dw={w}&dh={h}&rev={rev}", pin_url(id));
                *cache = Some(DisplayCache { rev, content_type, bytes: Arc::new(bytes), url: url.clone() });
                Some(url)
            }
            None => {
                *cache = None;
                Some(pin_url(id))
            }
        }
    }

    /// `ink://…/pin/<id>?rev=N` 요청에 줄 축소본(세대가 맞을 때만).
    pub fn cached(&self, rev: u64) -> Option<(&'static str, Arc<Vec<u8>>)> {
        self.lock_cache()
            .as_ref()
            .filter(|c| c.rev == rev)
            .map(|c| (c.content_type, c.bytes.clone()))
    }

    /// 화면이 지금 그릴 주소, 첫 축소본 대기 여부, 그 주소의 세대(원본이면 0).
    fn current(&self, id: u64) -> (String, bool, u64) {
        let cache = self.lock_cache();
        match cache.as_ref() {
            Some(c) => (c.url.clone(), false, c.rev),
            None => (pin_url(id), self.pending.load(Ordering::SeqCst), 0),
        }
    }
}

#[derive(Clone)]
struct ActiveResize {
    kind: PinContentKind,
    dir: ResizeDir,
    insets: PinChromeInsets,
    monitor: ink_domain::geometry::Monitor,
    start_rect_l: LogicalRect,
    natural_logical: (f64, f64),
    work_rect_l: LogicalRect,
    min_size: (f64, f64),
    max_size: (f64, f64),
    start_cursor_l: (f64, f64),
    last_rect_l: LogicalRect,
    last_phys: PhysRect,
}

#[derive(Clone)]
pub enum PinEntryKind {
    Image {
        w: u32,
        h: u32,
        bgra: Arc<Vec<u8>>,
        has_alpha: bool,
        encoded_png: SharedPngCache,
        display: PinDisplay,
    },
    Color {
        color: ParsedColor,
    },
    Text {
        display: String,
        truncated_lines: u32,
        truncated_chars: bool,
        await_fit: bool,
        provisional_fit: bool,
    },
}

#[derive(Clone)]
pub struct PinEntry {
    pub kind: PinEntryKind,
    pub rect: PhysRect,
    pub natural_logical: (f64, f64),
    pub base_logical: (f64, f64),
    /// 지금 배율(%)
    pub zoom: u32,
    pub visible: bool,
    pub window_ready: bool,
    pub theme_id: String,
    pub image_frame: String,
    pub layout_rev: u64,
}

/// 핀 콘텐츠와 배율·표시 상태 저장소(잠금 순서: `Ink → PinStore`만 허용).
#[derive(Clone, Default)]
pub struct PinStore {
    entries: Arc<Mutex<HashMap<u64, PinEntry>>>,
    resizes: Arc<Mutex<HashMap<u64, ActiveResize>>>,
    /// 진행 중인 끌어 옮기기(`pin_drag`).
    pub(crate) drags: crate::pin_drag::PinDragSessions,
    standby: Arc<Mutex<StandbySlot>>,
    standby_id: Arc<AtomicU64>,
}

static TEXT_FIT_WARMED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn text_fit_timeout_ms() -> u64 {
    if TEXT_FIT_WARMED.load(std::sync::atomic::Ordering::Relaxed) {
        800
    } else {
        2000
    }
}

impl PinStore {
    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<u64, PinEntry>> {
        self.entries.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[cfg(test)]
    pub fn put(&self, id: u64, e: PinEntry) {
        self.lock().insert(id, e);
    }

    pub fn get(&self, id: u64) -> Option<PinEntry> {
        self.lock().get(&id).cloned()
    }

    pub(crate) fn standby_id(&self) -> Option<u64> {
        let id = self.standby_id.load(Ordering::Acquire);
        (id != 0).then_some(id)
    }

    fn sync_standby_atomic(&self, state: StandbyPinState) {
        let raw = match state {
            StandbyPinState::Idle => 0,
            StandbyPinState::Building { id, .. } | StandbyPinState::Ready { id } => id,
        };
        self.standby_id.store(raw, Ordering::Release);
    }

    pub(crate) fn claim_prewarm(&self, requested_id: u64) -> PrewarmClaim {
        let mut slot = self.standby.lock().unwrap_or_else(|e| e.into_inner());
        if slot.shutting_down {
            return PrewarmClaim::Skip;
        }
        let target_id = requested_id.max(slot.highest_opened_id.saturating_add(1));
        if self.lock().contains_key(&target_id) {
            return PrewarmClaim::Skip;
        }
        match slot.state {
            StandbyPinState::Idle => {
                slot.state = StandbyPinState::Building {
                    id: target_id,
                    awaited: false,
                };
                self.sync_standby_atomic(slot.state);
                PrewarmClaim::Start {
                    target_id,
                    destroy_stale_ready: None,
                }
            }
            StandbyPinState::Building { .. } => PrewarmClaim::Skip,
            StandbyPinState::Ready { id: cur } if cur >= target_id => PrewarmClaim::Skip,
            StandbyPinState::Ready { id: cur } => {
                slot.state = StandbyPinState::Building {
                    id: target_id,
                    awaited: false,
                };
                self.sync_standby_atomic(slot.state);
                PrewarmClaim::Start {
                    target_id,
                    destroy_stale_ready: Some(cur),
                }
            }
        }
    }

    /// 핀 엔트리 등록과 예열 슬롯 소비/대기 전환을 단일 `standby` 잠금 안에서 원자적으로 처리한다.
    pub(crate) fn open_and_take_standby(&self, id: u64, entry: PinEntry) -> OpenStandbyPlan {
        let mut slot = self.standby.lock().unwrap_or_else(|e| e.into_inner());
        slot.highest_opened_id = slot.highest_opened_id.max(id);
        let plan = match slot.state {
            StandbyPinState::Ready { id: cur } if cur == id => {
                slot.state = StandbyPinState::Idle;
                self.sync_standby_atomic(slot.state);
                OpenStandbyPlan::UseReady
            }
            StandbyPinState::Building { id: cur, .. } if cur == id => {
                slot.state = StandbyPinState::Building {
                    id: cur,
                    awaited: true,
                };
                OpenStandbyPlan::AwaitBuilding
            }
            StandbyPinState::Ready { id: cur } => {
                slot.state = StandbyPinState::Idle;
                self.sync_standby_atomic(slot.state);
                OpenStandbyPlan::ColdBuild {
                    destroy_stale_ready: Some(cur),
                }
            }
            StandbyPinState::Building { .. } | StandbyPinState::Idle => {
                slot.state = StandbyPinState::Idle;
                self.sync_standby_atomic(slot.state);
                OpenStandbyPlan::ColdBuild {
                    destroy_stale_ready: None,
                }
            }
        };
        self.lock().insert(id, entry);
        plan
    }

    pub(crate) fn complete_standby_build(&self, id: u64) -> StandbyBuildReady {
        let mut slot = self.standby.lock().unwrap_or_else(|e| e.into_inner());
        if slot.shutting_down {
            if matches!(slot.state, StandbyPinState::Building { id: cur, .. } if cur == id) {
                slot.state = StandbyPinState::Idle;
                self.sync_standby_atomic(slot.state);
            }
            return StandbyBuildReady::Discard;
        }
        let StandbyPinState::Building { id: cur, awaited } = slot.state else {
            return StandbyBuildReady::Discard;
        };
        if cur != id {
            return StandbyBuildReady::Discard;
        }
        if let Some(entry) = self.lock().get(&id).cloned() {
            slot.state = StandbyPinState::Idle;
            self.sync_standby_atomic(slot.state);
            StandbyBuildReady::Activate(entry)
        } else if awaited {
            // AwaitBuilding 전환 뒤 창 완성 전에 close된 경우이므로 Ready로 재사용하지 않고 폐기한다.
            slot.state = StandbyPinState::Idle;
            self.sync_standby_atomic(slot.state);
            StandbyBuildReady::Discard
        } else {
            slot.state = StandbyPinState::Ready { id };
            self.sync_standby_atomic(slot.state);
            StandbyBuildReady::Parked
        }
    }

    pub(crate) fn clear_standby_if_id(&self, id: u64) {
        let mut slot = self.standby.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(
            slot.state,
            StandbyPinState::Building { id: cur, .. } | StandbyPinState::Ready { id: cur } if cur == id
        ) {
            slot.state = StandbyPinState::Idle;
            self.sync_standby_atomic(slot.state);
        }
    }

    pub(crate) fn take_standby_for_shutdown(&self) -> Option<u64> {
        let mut slot = self.standby.lock().unwrap_or_else(|e| e.into_inner());
        slot.shutting_down = true;
        let existing = match slot.state {
            StandbyPinState::Building { id, .. } | StandbyPinState::Ready { id } => Some(id),
            StandbyPinState::Idle => None,
        };
        slot.state = StandbyPinState::Idle;
        self.sync_standby_atomic(slot.state);
        existing
    }

    #[cfg(test)]
    fn standby_state(&self) -> StandbyPinState {
        self.standby.lock().unwrap_or_else(|e| e.into_inner()).state
    }

    pub(crate) fn remove_if_present(&self, id: u64) -> bool {
        self.resizes.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
        self.drags.finish(id, None);
        self.lock().remove(&id).is_some()
    }

    pub(crate) fn abort_standby_build(&self, id: u64) -> bool {
        let was_awaited = {
            let mut slot = self.standby.lock().unwrap_or_else(|e| e.into_inner());
            match slot.state {
                StandbyPinState::Building { id: cur, awaited } if cur == id => {
                    slot.state = StandbyPinState::Idle;
                    self.sync_standby_atomic(slot.state);
                    awaited
                }
                StandbyPinState::Ready { id: cur } if cur == id => {
                    slot.state = StandbyPinState::Idle;
                    self.sync_standby_atomic(slot.state);
                    false
                }
                _ => false,
            }
        };
        if was_awaited {
            self.remove_if_present(id)
        } else {
            false
        }
    }

    fn set_zoom(&self, id: u64, zoom: u32) {
        if let Some(e) = self.lock().get_mut(&id) {
            e.zoom = zoom;
        }
    }

    pub(crate) fn set_rect(&self, id: u64, rect: PhysRect) {
        if let Some(e) = self.lock().get_mut(&id) {
            e.rect = rect;
        }
    }

    fn set_visible(&self, id: u64, visible: bool) {
        if let Some(e) = self.lock().get_mut(&id) {
            e.visible = visible;
        }
    }

    fn set_window_ready(&self, id: u64, ready: bool) {
        if let Some(e) = self.lock().get_mut(&id) {
            e.window_ready = ready;
        }
    }

    fn finish_fit(&self, id: u64, base_logical: (f64, f64), rect: PhysRect, provisional: bool) {
        if let Some(e) = self.lock().get_mut(&id) {
            e.natural_logical = base_logical;
            e.base_logical = base_logical;
            e.rect = rect;
            if let PinEntryKind::Text {
                await_fit,
                provisional_fit,
                ..
            } = &mut e.kind
            {
                *provisional_fit = provisional;
                if !provisional {
                    *await_fit = false;
                    TEXT_FIT_WARMED.store(true, std::sync::atomic::Ordering::Relaxed);
                }
            }
        }
    }

    fn apply_resized(&self, id: u64, base_logical: (f64, f64), rect: PhysRect, zoom: u32) {
        if let Some(e) = self.lock().get_mut(&id) {
            e.base_logical = base_logical;
            e.rect = rect;
            e.zoom = zoom;
        }
    }

    fn finish_reflow(&self, id: u64, base_logical: (f64, f64), rect: PhysRect, layout_rev: u64) -> bool {
        if let Some(e) = self.lock().get_mut(&id) {
            if e.layout_rev == layout_rev {
                e.base_logical = base_logical;
                e.rect = rect;
                return true;
            }
        }
        false
    }

    fn apply_style_updates(&self, updates: &[(u64, String, String, u64)]) {
        let mut g = self.lock();
        for (id, theme_id, image_frame, layout_rev) in updates {
            if let Some(e) = g.get_mut(id) {
                if *layout_rev >= e.layout_rev {
                    e.theme_id = theme_id.clone();
                    e.image_frame = image_frame.clone();
                    e.layout_rev = *layout_rev;
                }
            }
        }
    }

    #[cfg(any(target_os = "macos", test))]
    fn visible_ids(&self) -> Vec<u64> {
        self.lock()
            .iter()
            .filter_map(|(&id, e)| {
                let waiting = matches!(e.kind, PinEntryKind::Text { await_fit: true, .. });
                (e.window_ready && e.visible && !waiting).then_some(id)
            })
            .collect()
    }

    fn visible_snapshot_origins(&self) -> Vec<PhysPoint> {
        self.lock()
            .values()
            .filter_map(|e| {
                let waiting = matches!(e.kind, PinEntryKind::Text { await_fit: true, .. });
                (e.visible && !waiting).then_some(PhysPoint { x: e.rect.x, y: e.rect.y })
            })
            .collect()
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
        /// 지금 그릴 주소(축소본이 있으면 축소본).
        url: String,
        /// 첫 축소본을 만드는 중이면 true — 화면은 거대한 원본을 먼저 불러오지 말고 `pin-image-ready`를 기다린다.
        display_pending: bool,
        /// `url`의 표시본 세대(원본이면 0). 이보다 오래된 `pin-image-ready`는 버린다.
        display_rev: u64,
        zoom: u32,
        base_w: f64,
        base_h: f64,
        natural_w: f64,
        natural_h: f64,
        has_alpha: bool,
        theme_id: String,
        image_frame: String,
        layout_rev: u64,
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
        natural_w: f64,
        natural_h: f64,
        theme_id: String,
        image_frame: String,
        layout_rev: u64,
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
        natural_w: f64,
        natural_h: f64,
        theme_id: String,
        image_frame: String,
        layout_rev: u64,
    },
}

pub fn view(store: &PinStore, id: u64) -> Option<PinView> {
    let e = store.get(id)?;
    let (base_w, base_h) = e.base_logical;
    let (natural_w, natural_h) = e.natural_logical;
    Some(match e.kind {
        PinEntryKind::Image { w, h, has_alpha, display, .. } => {
            let (url, display_pending, display_rev) = display.current(id);
            PinView::Image {
                w,
                h,
                url,
                display_pending,
                display_rev,
                zoom: e.zoom,
                base_w,
                base_h,
                natural_w,
                natural_h,
                has_alpha,
                theme_id: e.theme_id,
                image_frame: e.image_frame,
                layout_rev: e.layout_rev,
            }
        }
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
            natural_w,
            natural_h,
            theme_id: e.theme_id,
            image_frame: e.image_frame,
            layout_rev: e.layout_rev,
        },
        PinEntryKind::Text {
            display,
            truncated_lines,
            truncated_chars,
            await_fit,
            ..
        } => PinView::Text {
            text: display,
            truncated_lines,
            truncated_chars,
            await_fit,
            zoom: e.zoom,
            base_w,
            base_h,
            natural_w,
            natural_h,
            theme_id: e.theme_id,
            image_frame: e.image_frame,
            layout_rev: e.layout_rev,
        },
    })
}

pub(crate) fn current_window_rect<R: Runtime>(win: &tauri::WebviewWindow<R>) -> Option<PhysRect> {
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
        if !win
            .ns_window()
            .is_ok_and(|ns| ink_platform_macos::window::place_rect(ns, &space, rect))
        {
            let _ = win.set_position(tauri::PhysicalPosition::new(rect.x, rect.y));
            let _ = win.set_size(tauri::PhysicalSize::new(rect.w.max(1) as u32, rect.h.max(1) as u32));
        }
    }
    #[cfg(windows)]
    {
        if let Ok(hwnd) = win.hwnd() {
            let _ = ink_platform_windows::events::set_window_rect_atomic(
                hwnd.0 as isize,
                rect.x,
                rect.y,
                rect.w.max(1),
                rect.h.max(1),
                true,
            );
        }
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = win.set_position(PhysicalPosition::new(rect.x, rect.y));
        let _ = win.set_size(PhysicalSize::new(rect.w.max(1) as u32, rect.h.max(1) as u32));
    }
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

/// 단일 가시성 조정기(메인 스레드 전용): `window_ready && visible`이고 미실측 초기 대기(`await_fit && !provisional_fit`)가 아닐 때만 표시한다.
fn reconcile_pin_window<R: Runtime>(app: &AppHandle<R>, store: &PinStore, id: u64) {
    let Some(w) = app.get_webview_window(&label(id)) else { return };
    let show_this = store.get(id).is_some_and(|e| {
        let hide_for_fit = matches!(
            e.kind,
            PinEntryKind::Text {
                await_fit: true,
                provisional_fit: false,
                ..
            }
        );
        e.window_ready && e.visible && !hide_for_fit
    });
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
        #[cfg(windows)]
        if show_this {
            let _ = w.with_webview(move |view| unsafe {
                if let Err(e) = view.controller().SetIsVisible(true) {
                    log::debug!("pin {id} webview SetIsVisible(true) failed: {e}");
                }
            });
        }
        if let Err(e) = crate::overlay::show_raw(&w, show_this) {
            log::debug!("pin {id} show_raw({show_this}) failed: {e}");
        }
    }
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
        let mut bg_encode: Option<BgPngEncodeTask> = None;
        let kind = match spec.kind {
            PinOpenKind::Image { w, h, bgra, has_alpha, encoded_png } => {
                let cell = Arc::new(OnceLock::new());
                // 처음부터 축소본을 보일 그림이면 원본 PNG는 원본이 필요해질 때(`ink://` 요청) 만든다
                let shows_downsample =
                    ink_domain::pin::display_downsample_size((w, h), (spec.rect.w.max(1) as u32, spec.rect.h.max(1) as u32)).is_some();
                if let Some(pre) = encoded_png {
                    let _ = cell.set(Some(pre));
                } else if has_alpha && !shows_downsample {
                    bg_encode = Some((w, h, bgra.clone(), cell.clone()));
                }
                PinEntryKind::Image {
                    w,
                    h,
                    bgra,
                    has_alpha,
                    encoded_png: cell,
                    display: PinDisplay::default(),
                }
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
                provisional_fit: false,
            },
        };

        // 엔트리 등록과 예열 슬롯 소비/대기 전환을 원자적으로 수행해 예열 실패와의 경합을 막는다.
        let plan = self.store.open_and_take_standby(
            id,
            PinEntry {
                kind,
                rect: spec.rect,
                natural_logical: spec.base_logical,
                base_logical: spec.base_logical,
                zoom: spec.zoom,
                visible: spec.show_immediately,
                window_ready: false,
                theme_id: spec.theme_id,
                image_frame: spec.image_frame,
                layout_rev: spec.layout_rev,
            },
        );
        if let Some((w, h, bgra_bg, cell_bg)) = bg_encode {
            std::thread::spawn(move || {
                cell_bg.get_or_init(|| {
                    crate::adapters::encode_png_preserving_alpha(w, h, &bgra_bg, true)
                        .ok()
                        .map(Arc::new)
                });
            });
        }

        // 클립보드의 큰 그림은 10~90%로 열린다. 원본을 그대로 주면 WebView가 수천만 화소 원본(BMP 수십 MB)을 받아
        // 매번 줄여 그리느라 핀 전체(표시·끌기·크기 조절)가 굼떴다 → 창이 뜨기 전에 창 크기 축소본부터 만든다.
        schedule_display(
            self.app.clone(),
            self.store.clone(),
            id,
            (spec.rect.w.max(1) as u32, spec.rect.h.max(1) as u32),
            Duration::ZERO,
        );

        let scale = spec.target_scale.max(0.5);
        let init_w = (spec.rect.w as f64 / scale).max(1.0);
        let init_h = (spec.rect.h as f64 / scale).max(1.0);

        match plan {
            OpenStandbyPlan::UseReady => {
                let store = self.store.clone();
                crate::overlay::defer(&self.app, move |app| {
                    let Some(entry) = store.get(id) else {
                        destroy_pin_window_quiet(app, id);
                        return;
                    };
                    if let Some(win) = app.get_webview_window(&label(id)) {
                        #[cfg(windows)]
                        let _ = win.with_webview(move |view| unsafe {
                            if let Err(e) = view.controller().SetIsVisible(true) {
                                log::warn!("pin {id} webview SetIsVisible failed: {e}");
                            }
                        });
                        activate_pin_window_on_main(app, &store, &win, id, &entry, true);
                    } else {
                        finish_use_ready_fallback(
                            id,
                            spawn_cold_pin_window(app.clone(), store.clone(), id, init_w, init_h),
                            |failed_id| {
                                app.state::<crate::Ink>().lock().on_pin_open_failed(failed_id);
                            },
                        );
                    }
                });
            }
            OpenStandbyPlan::AwaitBuilding => {
                // 이미 동일 id의 standby 창이 빌드 중이다 — 빌드가 완료되는 즉시 메인 스레드에서 엔트리를 감지해 활성화한다.
            }
            OpenStandbyPlan::ColdBuild { destroy_stale_ready } => {
                if let Some(stale_id) = destroy_stale_ready {
                    let store_drop = self.store.clone();
                    crate::overlay::defer(&self.app, move |app| {
                        if store_drop.get(stale_id).is_none() {
                            destroy_pin_window_quiet(app, stale_id);
                        }
                    });
                }
                spawn_cold_pin_window(self.app.clone(), self.store.clone(), id, init_w, init_h)
                    .map_err(|e| e.message)?;
            }
        }
        Ok(())
    }

    fn close(&mut self, id: u64) {
        self.store.remove_if_present(id);
        let store = self.store.clone();
        // 이벤트 핸들러/메뉴 트래킹 중 재진입 파괴를 막기 위해 다음 런루프 턴에서 메뉴 중단 → order_out → destroy 순으로 닫는다.
        crate::overlay::defer(&self.app, move |app| {
            crate::pin_toolbar::on_pin_closed(app, id);
            #[cfg(target_os = "macos")]
            ink_platform_macos::window::cancel_active_menus();
            if let Some(w) = app.get_webview_window(&label(id)) {
                #[cfg(target_os = "macos")]
                if let Ok(ns) = w.ns_window() {
                    ink_platform_macos::window::order_out(ns);
                }
                let _ = w.destroy();
            }
            #[cfg(target_os = "macos")]
            sync_visible_pin_windows(&store, app);
            #[cfg(not(target_os = "macos"))]
            let _ = &store;
        });
    }

    fn set_visible(&mut self, ids: &[u64], visible: bool) {
        for &id in ids {
            self.store.set_visible(id, visible);
        }
        let ids_vec = ids.to_vec();
        let store = self.store.clone();
        crate::overlay::defer(&self.app, move |app| {
            if !visible {
                crate::pin_toolbar::on_pins_hidden(app);
            }
            for id in ids_vec {
                reconcile_pin_window(app, &store, id);
            }
            #[cfg(target_os = "macos")]
            sync_visible_pin_windows(&store, app);
        });
    }

    fn visible_origins(&self) -> Vec<PhysPoint> {
        self.store.visible_snapshot_origins()
    }

    fn current_rect_and_zoom(&self, id: u64) -> Option<(PhysRect, u32)> {
        self.store.get(id).map(|e| (e.rect, e.zoom))
    }

    fn rescue(&mut self, layout: &MonitorLayout) {
        let mut updates = Vec::new();
        for (id, entry) in self.store.lock().iter() {
            if let Some(fixed) = rescue_pin_to_layout(entry.rect, entry.base_logical, entry.zoom, layout) {
                updates.push((*id, fixed));
            }
        }
        if updates.is_empty() {
            return;
        }
        for (id, fixed) in &updates {
            self.store.set_rect(*id, *fixed);
        }
        crate::overlay::defer(&self.app, move |app| {
            for (id, fixed) in updates {
                if let Some(w) = app.get_webview_window(&label(id)) {
                    place_window_phys(&w, fixed);
                }
            }
        });
    }

    fn apply_fit(&mut self, id: u64, rect: PhysRect, base_logical: (f64, f64), show: bool, provisional: bool) {
        self.store.finish_fit(id, base_logical, rect, provisional);
        if show {
            self.store.set_visible(id, true);
        }
        let store = self.store.clone();
        crate::overlay::defer(&self.app, move |app| {
            if let Some(w) = app.get_webview_window(&label(id)) {
                place_window_phys(&w, rect);
                reconcile_pin_window(app, &store, id);
                #[cfg(target_os = "macos")]
                sync_visible_pin_windows(&store, app);
            }
        });
    }

    fn apply_reflow(&mut self, id: u64, rect: PhysRect, base_logical: (f64, f64), layout_rev: u64) {
        if !self.store.finish_reflow(id, base_logical, rect, layout_rev) {
            return;
        }
        crate::overlay::defer(&self.app, move |app| {
            if let Some(w) = app.get_webview_window(&label(id)) {
                place_window_phys(&w, rect);
            }
        });
    }

    fn apply_resize(&mut self, id: u64, rect: PhysRect, base_logical: (f64, f64), zoom: u32) {
        self.store.apply_resized(id, base_logical, rect, zoom);
        crate::overlay::defer(&self.app, move |app| {
            if let Some(w) = app.get_webview_window(&label(id)) {
                place_window_phys(&w, rect);
            }
        });
    }

    fn update_style(&mut self, updates: &[(u64, String, String, u64)]) {
        if updates.is_empty() {
            return;
        }
        self.store.apply_style_updates(updates);
        let list = updates.to_vec();
        crate::overlay::defer(&self.app, move |app| {
            for (id, theme_id, image_frame, layout_rev) in list {
                let target_label = label(id);
                if app.get_webview_window(&target_label).is_some() {
                    let _ = app.emit_to(
                        target_label.as_str(),
                        EVT_PIN_STYLE,
                        serde_json::json!({
                            "id": id,
                            "themeId": theme_id,
                            "imageFrame": image_frame,
                            "layoutRev": layout_rev,
                        }),
                    );
                }
            }
        });
    }
}

fn destroy_pin_window_quiet<R: Runtime>(app: &AppHandle<R>, id: u64) {
    if let Some(w) = app.get_webview_window(&label(id)) {
        #[cfg(target_os = "macos")]
        if let Ok(ns) = w.ns_window() {
            ink_platform_macos::window::order_out(ns);
        }
        let _ = w.destroy();
    }
}

fn attach_pin_window_events<R: Runtime>(win: &tauri::WebviewWindow<R>, app: &AppHandle<R>, store: &PinStore, id: u64) {
    let ev_app = app.clone();
    let ev_store = store.clone();
    win.on_window_event(move |event| match event {
        // 단일 닫힘 게이트: 활성 핀만 OS 닫기(⌘W·Alt+F4)를 서비스 close로 우회하고, Standby 창은 앱 종료 시 자연스럽게 닫히게 한다.
        WindowEvent::CloseRequested { api, .. } => {
            if ev_store.get(id).is_some() {
                api.prevent_close();
                crate::overlay::defer(&ev_app, move |app| {
                    app.state::<crate::Ink>().lock().pin_close(id);
                });
            }
        }
        WindowEvent::Moved(_) => {
            if ev_store.get(id).is_some() {
                if let Some(w) = ev_app.get_webview_window(&label(id)) {
                    if let Some(r) = current_window_rect(&w) {
                        ev_store.set_rect(id, r);
                    }
                }
                // 끌기 중에는 틱마다 툴바 숨김·재부착 예약을 만들지 않는다(끝날 때 `pin_drag::end`가 한 번 붙인다)
                if !ev_store.drags.is_dragging(id) {
                    crate::pin_toolbar::on_pin_moved(&ev_app, id);
                }
            }
        }
        WindowEvent::Focused(false) => {
            if ev_store.get(id).is_some() {
                crate::pin_toolbar::on_pin_blurred(&ev_app, id);
            }
        }
        // 잠금 순서(`Ink → PinStore`) 준수: Destroyed에서는 PinStore만 잠그고 Ink는 defer로 알린다.
        WindowEvent::Destroyed => {
            let removed = cleanup_on_window_destroyed(&ev_store, id, |lbl| {
                if let Some(sls) = ev_app.try_state::<crate::surfaces::SelfLayoutStore>() {
                    sls.remove_label(lbl);
                }
            });
            if removed {
                #[cfg(target_os = "macos")]
                sync_visible_pin_windows(&ev_store, &ev_app);
                crate::overlay::defer(&ev_app, move |app| {
                    app.state::<crate::Ink>().lock().on_pin_window_destroyed(id);
                });
            }
        }
        _ => {}
    });
}

fn configure_pin_window_native<R: Runtime>(win: &tauri::WebviewWindow<R>, id: u64) {
    crate::chrome::apply_class_b(win, true);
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
    #[cfg(not(windows))]
    let _ = id;
}

fn activate_pin_window_on_main<R: Runtime>(
    app: &AppHandle<R>,
    store: &PinStore,
    win: &tauri::WebviewWindow<R>,
    id: u64,
    entry: &PinEntry,
    emit_activate: bool,
) {
    let _ = win.set_ignore_cursor_events(false);
    place_window_phys(win, entry.rect);
    store.set_window_ready(id, true);
    if emit_activate {
        let target_label = label(id);
        let _ = app.emit_to(target_label.clone(), EVT_PIN_ACTIVATE, id);
        crate::overlay::defer(app, move |app| {
            if let Some(ink) = app.try_state::<crate::Ink>() {
                let st = ink.lock().state();
                let _ = app.emit_to(target_label, crate::EVT_STATE, &st);
            }
        });
    }
    reconcile_pin_window(app, store, id);
    #[cfg(target_os = "macos")]
    sync_visible_pin_windows(store, app);

    let await_fit = matches!(
        entry.kind,
        PinEntryKind::Text {
            await_fit: true,
            provisional_fit: false,
            ..
        }
    );
    if await_fit {
        let app_wd = app.clone();
        let store_wd = store.clone();
        let timeout_ms = text_fit_timeout_ms();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(timeout_ms));
            if matches!(
                store_wd.get(id),
                Some(PinEntry {
                    kind: PinEntryKind::Text {
                        await_fit: true,
                        provisional_fit: false,
                        ..
                    },
                    ..
                })
            ) {
                log::warn!("pin {id} fit timed out; applying provisional fallback");
                crate::overlay::defer(&app_wd, move |app| {
                    app.state::<crate::Ink>().lock().pin_fit_provisional(id, 320.0, 140.0);
                });
            }
        });
    }

    schedule_prewarm_pin_window(app, store, id.saturating_add(1), STANDBY_REPLENISH_DELAY);
}

fn cleanup_on_window_destroyed(store: &PinStore, id: u64, remove_layout: impl FnOnce(&str)) -> bool {
    store.clear_standby_if_id(id);
    remove_layout(&label(id));
    store.remove_if_present(id)
}

#[derive(Debug, PartialEq, Eq)]
struct ColdSpawnError {
    message: String,
    removed: bool,
}

fn run_cold_spawn_with_spawner(
    store: &PinStore,
    id: u64,
    spawn_fn: impl FnOnce() -> std::io::Result<()>,
) -> Result<(), ColdSpawnError> {
    if let Err(e) = spawn_fn() {
        log::warn!("pin window {id} build thread spawn failed: {e}");
        let removed = store.remove_if_present(id);
        return Err(ColdSpawnError {
            message: e.to_string(),
            removed,
        });
    }
    Ok(())
}

fn finish_use_ready_fallback(
    id: u64,
    res: Result<(), ColdSpawnError>,
    on_open_failed: impl FnOnce(u64),
) {
    if let Err(e) = res {
        log::warn!("pin {id} standby fallback cold spawn failed: {}", e.message);
        if e.removed {
            on_open_failed(id);
        }
    }
}

fn cleanup_on_main_dispatch_failure(
    store: &PinStore,
    id: u64,
    standby: bool,
    destroy_win: impl FnOnce() -> Result<(), String>,
) -> bool {
    if let Err(de) = destroy_win() {
        log::debug!("pin window {id} destroy after main thread dispatch failure: {de}");
    }
    if standby {
        store.abort_standby_build(id)
    } else {
        store.remove_if_present(id)
    }
}

fn spawn_cold_pin_window<R: Runtime>(app: AppHandle<R>, store: PinStore, id: u64, init_w: f64, init_h: f64) -> Result<(), ColdSpawnError> {
    // 창 만들기는 메인 스레드 밖에서 호출해 Windows WebView2 교착을 피한다.
    let thread_store = store.clone();
    run_cold_spawn_with_spawner(&store, id, move || {
        std::thread::Builder::new()
            .name(format!("ink-pin-build-{id}"))
            .spawn(move || {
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
                let builder = builder
                    .tabbing_identifier(ink_platform_macos::window::PANEL_KEY_TAG)
                    .accept_first_mouse(true);

                match builder.build() {
                    Ok(win) => {
                        if thread_store.get(id).is_none() {
                            let app_drop = app.clone();
                            let _ = app_drop.run_on_main_thread(move || {
                                let _ = win.destroy();
                            });
                            return;
                        }
                        attach_pin_window_events(&win, &app, &thread_store, id);
                        let app_main = app.clone();
                        let store_main = thread_store.clone();
                        let win_err = win.clone();
                        if let Err(e) = app.run_on_main_thread(move || {
                            let Some(entry) = store_main.get(id) else {
                                let _ = win.destroy();
                                return;
                            };
                            configure_pin_window_native(&win, id);
                            activate_pin_window_on_main(&app_main, &store_main, &win, id, &entry, false);
                        }) {
                            log::warn!("pin window {id} main thread dispatch failed: {e}");
                            cleanup_on_main_dispatch_failure(&thread_store, id, false, || {
                                win_err.destroy().map_err(|err| err.to_string())
                            });
                        }
                    }
                    Err(e) => {
                        log::warn!("pin window {id} build failed: {e}");
                        if thread_store.remove_if_present(id) {
                            crate::overlay::defer(&app, move |app| {
                                app.state::<crate::Ink>().lock().on_pin_open_failed(id);
                            });
                        }
                    }
                }
            })
            .map(|_| ())
    })
}

/// 지정 지연 뒤에 다음 핀 번호용 숨김 Standby 창 1개를 백그라운드로 사전 예열한다.
pub fn schedule_prewarm_pin_window<R: Runtime>(app: &AppHandle<R>, store: &PinStore, id: u64, delay: Duration) {
    let app = app.clone();
    let store = store.clone();
    tauri::async_runtime::spawn(async move {
        if !delay.is_zero() {
            tokio::time::sleep(delay).await;
        }
        prewarm_pin_window(app, store, id);
    });
}

fn run_prewarm_with_spawner(
    store: &PinStore,
    requested_id: u64,
    on_stale_ready: impl FnOnce(u64),
    spawn_fn: impl FnOnce(u64) -> std::io::Result<()>,
    on_open_rollback: impl FnOnce(u64),
) {
    let (id, stale_ready) = match store.claim_prewarm(requested_id) {
        PrewarmClaim::Skip => return,
        PrewarmClaim::Start {
            target_id,
            destroy_stale_ready,
        } => (target_id, destroy_stale_ready),
    };
    if let Some(stale_id) = stale_ready {
        on_stale_ready(stale_id);
    }
    if let Err(e) = spawn_fn(id) {
        log::warn!("standby pin window {id} prewarm thread spawn failed: {e}");
        if store.abort_standby_build(id) {
            on_open_rollback(id);
        }
    }
}

fn prewarm_pin_window<R: Runtime>(app: AppHandle<R>, store: PinStore, requested_id: u64) {
    let app_stale = app.clone();
    let store_stale = store.clone();
    let app_spawn = app.clone();
    let store_spawn = store.clone();
    let app_rb = app.clone();
    run_prewarm_with_spawner(
        &store,
        requested_id,
        move |stale_id| {
            crate::overlay::defer(&app_stale, move |app| {
                if store_stale.get(stale_id).is_none() {
                    destroy_pin_window_quiet(app, stale_id);
                }
            });
        },
        move |id| {
            std::thread::Builder::new()
                .name(format!("ink-pin-prewarm-{id}"))
                .spawn(move || {
                    let builder = crate::app_window(
                        &app_spawn,
                        label(id),
                        WebviewUrl::App(format!("index.html?view=pin&pin={id}&standby=1").into()),
                    )
                    .title(crate::tr(&app_spawn, "plugin.window.pin"))
                    .decorations(false)
                    .transparent(true)
                    .shadow(false)
                    .resizable(false)
                    .always_on_top(true)
                    .skip_taskbar(true)
                    .visible(false)
                    .focused(false)
                    .inner_size(STANDBY_INIT_SIZE.0, STANDBY_INIT_SIZE.1);
                    #[cfg(target_os = "macos")]
                    let builder = builder
                        .tabbing_identifier(ink_platform_macos::window::PANEL_KEY_TAG)
                        .accept_first_mouse(true);

                    match builder.build() {
                        Ok(win) => {
                            attach_pin_window_events(&win, &app_spawn, &store_spawn, id);
                            let app_main = app_spawn.clone();
                            let store_main = store_spawn.clone();
                            let win_err = win.clone();
                            if let Err(e) = app_spawn.run_on_main_thread(move || {
                                configure_pin_window_native(&win, id);
                                match store_main.complete_standby_build(id) {
                                    StandbyBuildReady::Activate(entry) => {
                                        activate_pin_window_on_main(&app_main, &store_main, &win, id, &entry, true);
                                    }
                                    StandbyBuildReady::Parked => {}
                                    StandbyBuildReady::Discard => {
                                        let _ = win.destroy();
                                    }
                                }
                            }) {
                                log::warn!("standby pin window {id} main thread dispatch failed: {e}");
                                cleanup_on_main_dispatch_failure(&store_spawn, id, true, || {
                                    win_err.destroy().map_err(|err| err.to_string())
                                });
                            }
                        }
                        Err(e) => {
                            log::debug!("standby pin window {id} prewarm skipped: {e}");
                            if store_spawn.abort_standby_build(id) {
                                crate::overlay::defer(&app_spawn, move |app| {
                                    app.state::<crate::Ink>().lock().on_pin_open_failed(id);
                                });
                            }
                        }
                    }
                })
                .map(|_| ())
        },
        move |id| {
            crate::overlay::defer(&app_rb, move |app| {
                app.state::<crate::Ink>().lock().on_pin_open_failed(id);
            });
        },
    );
}

/// 앱 종료 시 대기 중인 Standby 핀 창이 남아 있으면 정리하고 추가 예열을 차단한다.
pub fn shutdown_standby<R: Runtime>(app: &AppHandle<R>) {
    let Some(store) = app.try_state::<PinStore>() else { return };
    if let Some(standby_id) = store.take_standby_for_shutdown() {
        if store.get(standby_id).is_none() {
            destroy_pin_window_quiet(app, standby_id);
        }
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
            if matches!(e.kind, PinEntryKind::Image { .. }) {
                schedule_display(win.app_handle().clone(), store.clone(), id, (phys.w.max(1) as u32, phys.h.max(1) as u32), DISPLAY_DEBOUNCE);
            }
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
        place_window_phys(win, next_phys);
        store.set_rect(id, next_phys);
        store.set_zoom(id, next);
        if matches!(e.kind, PinEntryKind::Image { .. }) {
            schedule_display(
                win.app_handle().clone(),
                store.clone(),
                id,
                (next_phys.w.max(1) as u32, next_phys.h.max(1) as u32),
                DISPLAY_DEBOUNCE,
            );
        }
        Some(next)
    }
}

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PinResizeStepPayload {
    pub w: f64,
    pub h: f64,
    pub scale_pct: u32,
    pub snapped_100: bool,
    pub aspect_free: bool,
}

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PinResizeEndPayload {
    pub w: f64,
    pub h: f64,
    pub zoom: u32,
}

fn cursor_logical_for_resize(scale: f64) -> (f64, f64) {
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

fn logical_bounds_for_monitor(mon: &ink_domain::geometry::Monitor, rect: PhysRect) -> (LogicalRect, LogicalRect) {
    #[cfg(target_os = "macos")]
    {
        let space = ink_platform_macos::space();
        let r = space.rect_to_points(rect);
        let w = space.rect_to_points(mon.work);
        (
            LogicalRect { x: r.x, y: r.y, w: r.w, h: r.h },
            LogicalRect { x: w.x, y: w.y, w: w.w, h: w.h },
        )
    }
    #[cfg(not(target_os = "macos"))]
    {
        let scale = mon.scale.max(0.5);
        (
            LogicalRect {
                x: (rect.x - mon.bounds.x) as f64 / scale,
                y: (rect.y - mon.bounds.y) as f64 / scale,
                w: rect.w as f64 / scale,
                h: rect.h as f64 / scale,
            },
            LogicalRect {
                x: (mon.work.x - mon.bounds.x) as f64 / scale,
                y: (mon.work.y - mon.bounds.y) as f64 / scale,
                w: mon.work.w as f64 / scale,
                h: mon.work.h as f64 / scale,
            },
        )
    }
}

fn logical_to_phys_for_monitor(mon: &ink_domain::geometry::Monitor, rect_l: LogicalRect) -> PhysRect {
    #[cfg(target_os = "macos")]
    {
        let _ = mon;
        let space = ink_platform_macos::space();
        space.rect_to_phys(ink_platform_macos::coords::RectF::new(rect_l.x, rect_l.y, rect_l.w, rect_l.h))
    }
    #[cfg(not(target_os = "macos"))]
    {
        let scale = mon.scale.max(0.5);
        PhysRect::new(
            (mon.bounds.x as f64 + rect_l.x * scale).round() as i32,
            (mon.bounds.y as f64 + rect_l.y * scale).round() as i32,
            (rect_l.w * scale).round().max(1.0) as i32,
            (rect_l.h * scale).round().max(1.0) as i32,
        )
    }
}

pub fn resize_start<R: Runtime>(
    app: &AppHandle<R>,
    win: &tauri::WebviewWindow<R>,
    store: &PinStore,
    id: u64,
    dir: ResizeDir,
    insets: PinChromeInsets,
) -> bool {
    if win.label() != label(id) {
        return false;
    }
    let Some(entry) = store.get(id) else {
        return false;
    };
    let cur_phys = current_window_rect(win).unwrap_or(entry.rect);
    let layout = crate::current_monitors();
    let center = PhysPoint {
        x: cur_phys.x + cur_phys.w / 2,
        y: cur_phys.y + cur_phys.h / 2,
    };
    let Some(mon) = layout
        .monitor_at(center)
        .or_else(|| layout.nearest(center))
        .or_else(|| layout.primary())
        .cloned()
    else {
        return false;
    };

    let (start_rect_l, work_rect_l) = logical_bounds_for_monitor(&mon, cur_phys);
    let (kind, min_size, max_size) = match entry.kind {
        PinEntryKind::Image { .. } => (
            PinContentKind::Image,
            (IMAGE_USER_MIN_LOGICAL.0 + insets.horiz(), IMAGE_USER_MIN_LOGICAL.1 + insets.vert()),
            (work_rect_l.w * 0.92, work_rect_l.h * 0.92),
        ),
        PinEntryKind::Color { .. } => (PinContentKind::Color, COLOR_USER_MIN_LOGICAL, COLOR_USER_MAX_LOGICAL),
        PinEntryKind::Text { .. } => (PinContentKind::Text, TEXT_USER_MIN_LOGICAL, (work_rect_l.w * 0.90, work_rect_l.h * 0.90)),
    };
    let start_cursor_l = cursor_logical_for_resize(mon.scale);
    store.resizes.lock().unwrap_or_else(|e| e.into_inner()).insert(
        id,
        ActiveResize {
            kind,
            dir,
            insets,
            monitor: mon,
            start_rect_l,
            natural_logical: entry.natural_logical,
            work_rect_l,
            min_size,
            max_size,
            start_cursor_l,
            last_rect_l: start_rect_l,
            last_phys: cur_phys,
        },
    );
    crate::pin_toolbar::on_pin_move_or_resize_start(app, id);
    true
}

pub fn resize_step<R: Runtime>(
    win: &tauri::WebviewWindow<R>,
    store: &PinStore,
    id: u64,
    shift_free: bool,
) -> Option<PinResizeStepPayload> {
    if win.label() != label(id) {
        return None;
    }
    let snapshot = store.resizes.lock().unwrap_or_else(|e| e.into_inner()).get(&id).cloned()?;
    let cur = cursor_logical_for_resize(snapshot.monitor.scale);
    let dx = cur.0 - snapshot.start_cursor_l.0;
    let dy = cur.1 - snapshot.start_cursor_l.1;
    let res = compute_pin_resize(
        &ResizeSessionInput {
            kind: snapshot.kind,
            dir: snapshot.dir,
            start_rect: snapshot.start_rect_l,
            natural_size: snapshot.natural_logical,
            work_rect: snapshot.work_rect_l,
            insets: snapshot.insets,
            min_size: snapshot.min_size,
            max_size: snapshot.max_size,
        },
        dx,
        dy,
        shift_free,
    );
    let next_phys = logical_to_phys_for_monitor(&snapshot.monitor, res.rect);
    place_window_phys(win, next_phys);
    if let Some(s) = store.resizes.lock().unwrap_or_else(|e| e.into_inner()).get_mut(&id) {
        s.last_rect_l = res.rect;
        s.last_phys = next_phys;
    }
    store.apply_resized(id, (res.rect.w, res.rect.h), next_phys, 100);
    Some(PinResizeStepPayload {
        w: res.rect.w,
        h: res.rect.h,
        scale_pct: res.scale_pct,
        snapped_100: res.snapped_100,
        aspect_free: res.aspect_free,
    })
}

pub fn resize_end<R: Runtime>(app: &AppHandle<R>, store: &PinStore, id: u64) -> Option<PinResizeEndPayload> {
    let session = store.resizes.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
    let entry = store.get(id)?;
    let (base_w, base_h) = session.as_ref().map_or(entry.base_logical, |s| (s.last_rect_l.w, s.last_rect_l.h));
    let phys = session.as_ref().map_or(entry.rect, |s| s.last_phys);
    store.apply_resized(id, (base_w, base_h), phys, 100);
    app.state::<crate::Ink>().lock().pin_resize_commit(id, (base_w, base_h));

    if matches!(entry.kind, PinEntryKind::Image { .. }) {
        let target_dw = session
            .as_ref()
            .map_or(phys.w.max(1) as u32, |s| {
                ((base_w - s.insets.horiz()).max(1.0) * s.monitor.scale.max(0.5)).round().max(1.0) as u32
            });
        let target_dh = session
            .as_ref()
            .map_or(phys.h.max(1) as u32, |s| {
                ((base_h - s.insets.vert()).max(1.0) * s.monitor.scale.max(0.5)).round().max(1.0) as u32
            });
        schedule_display(app.clone(), store.clone(), id, (target_dw, target_dh), DISPLAY_DEBOUNCE);
    }

    crate::pin_toolbar::on_pin_resize_end(app, id);
    Some(PinResizeEndPayload { w: base_w, h: base_h, zoom: 100 })
}

pub fn reset_size<R: Runtime>(app: &AppHandle<R>, store: &PinStore, id: u64) -> Option<PinResizeEndPayload> {
    let (_rect, nat) = app.state::<crate::Ink>().lock().pin_reset_size(id)?;
    if let Some(PinEntry {
        kind: PinEntryKind::Image { display, .. },
        ..
    }) = store.get(id)
    {
        let rev = display.reset();
        emit_display(app, id, pin_url(id), rev);
    }
    crate::pin_toolbar::on_pin_resize_end(app, id);
    Some(PinResizeEndPayload { w: nat.0, h: nat.1, zoom: 100 })
}

fn emit_display<R: Runtime>(app: &AppHandle<R>, id: u64, url: String, rev: u64) {
    let label_str = label(id);
    if app.get_webview_window(&label_str).is_some() {
        let _ = app.emit_to(
            label_str.as_str(),
            EVT_PIN_IMAGE_READY,
            serde_json::json!({ "id": id, "url": url, "rev": rev }),
        );
    }
}

/// 그림 핀을 물리 px 칸 `slot`에 그릴 표시본을 정한다: 원본의 65% 미만이면 `delay` 뒤 작업 스레드에서 원본 비율 그대로
/// Lanczos3 축소본을 만들어 알리고, 원본으로 돌아갈 때는 화면이 이미 원본을 보이고 있지 않을 때만 알린다.
fn schedule_display<R: Runtime>(app: AppHandle<R>, store: PinStore, id: u64, slot: (u32, u32), delay: Duration) {
    let Some(PinEntry {
        kind: PinEntryKind::Image { w, h, bgra, has_alpha, display, .. },
        ..
    }) = store.get(id)
    else {
        return;
    };
    let (rev, (dst_w, dst_h)) = match display.plan((w, h), slot) {
        DisplayPlan::Keep => return,
        DisplayPlan::ShowOriginal { rev } => {
            emit_display(&app, id, pin_url(id), rev);
            return;
        }
        DisplayPlan::Downsample { rev, dst } => (rev, dst),
    };

    std::thread::spawn(move || {
        if !delay.is_zero() {
            std::thread::sleep(delay);
        }
        if !display.is_current(rev) || store.get(id).is_none() {
            return;
        }
        let resampled = downsample_bgra_lanczos3(w, h, &bgra, dst_w, dst_h, has_alpha);
        if !display.is_current(rev) || store.get(id).is_none() {
            return;
        }
        let out = resampled.and_then(|px| {
            if has_alpha {
                crate::adapters::encode_png_preserving_alpha(dst_w, dst_h, &px, true)
                    .ok()
                    .map(|png| ("image/png", png, (dst_w, dst_h)))
            } else {
                Some(("image/bmp", ink_domain::bmp::encode(dst_w, dst_h, &px), (dst_w, dst_h)))
            }
        });
        if out.is_none() {
            log::warn!("pin {id} display downsample {w}x{h} -> {dst_w}x{dst_h} failed; showing original");
        }
        if let Some(url) = display.finish(id, rev, out) {
            emit_display(&app, id, url, rev);
        }
    });
}

/// 오른쪽 클릭 메뉴(이미지/색상/텍스트 핀별 동작 구분) — 고르면 `pin:<동작>:<id>` 메뉴 사건.
#[cfg(not(windows))]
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

/// Windows 오른쪽 클릭 메뉴(비-WebView2 전용 호스트 HWND로 `MoveFocus` 경합을 피한다).
#[cfg(windows)]
pub fn popup_menu_windows<R: Runtime>(win: &tauri::WebviewWindow<R>, store: &PinStore, id: u64) -> Result<(Option<&'static str>, bool), String> {
    use ink_platform_windows::events::{show_popup_menu, PopupMenuEntry};

    let app = win.app_handle();
    let lang = crate::lang_of(app);
    let kind = store.get(id).map(|e| e.kind);
    let specs: &[(&'static str, &'static str)] = match kind {
        Some(PinEntryKind::Color { .. }) => &[
            ("copy", "plugin.pinMenu.copyHex"),
            ("copyRgb", "plugin.pinMenu.copyRgb"),
            ("", ""),
            ("hideAll", "plugin.pinMenu.hideAll"),
            ("close", "plugin.pinMenu.close"),
            ("closeAll", "plugin.pinMenu.closeAll"),
        ],
        Some(PinEntryKind::Text { .. }) => &[
            ("copy", "plugin.pinMenu.copyText"),
            ("", ""),
            ("hideAll", "plugin.pinMenu.hideAll"),
            ("close", "plugin.pinMenu.close"),
            ("closeAll", "plugin.pinMenu.closeAll"),
        ],
        _ => &[
            ("copy", "plugin.pinMenu.copy"),
            ("save", "plugin.pinMenu.save"),
            ("", ""),
            ("hideAll", "plugin.pinMenu.hideAll"),
            ("close", "plugin.pinMenu.close"),
            ("closeAll", "plugin.pinMenu.closeAll"),
        ],
    };

    let mut actions: Vec<&'static str> = Vec::with_capacity(specs.len());
    let mut rows: Vec<Option<(u32, String)>> = Vec::with_capacity(specs.len());
    for &(action, key) in specs {
        if action.is_empty() {
            rows.push(None);
        } else {
            actions.push(action);
            rows.push(Some((actions.len() as u32, crate::tr_for(lang, key))));
        }
    }
    let entries: Vec<PopupMenuEntry<'_>> = rows
        .iter()
        .map(|row| match row {
            None => PopupMenuEntry::Separator,
            Some((item_id, label)) => PopupMenuEntry::Item {
                id: *item_id,
                label: label.as_str(),
            },
        })
        .collect();

    let outcome = show_popup_menu(&entries)?;
    let selected = outcome
        .selected
        .and_then(|cmd| usize::try_from(cmd).ok()?.checked_sub(1))
        .and_then(|idx| actions.get(idx).copied());
    Ok((selected, outcome.host_still_foreground))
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
                    encoded_png: Arc::new(OnceLock::new()),
                    display: PinDisplay::default(),
                },
                rect: PhysRect::new(0, 0, 4, 2),
                natural_logical: (4.0, 2.0),
                base_logical: (4.0, 2.0),
                zoom: 100,
                visible: true,
                window_ready: true,
                theme_id: "frosted-tahoe".into(),
                image_frame: "auto".into(),
                layout_rev: 1,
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
                display_pending: false,
                display_rev: 0,
                zoom: 150,
                base_w: 4.0,
                base_h: 2.0,
                natural_w: 4.0,
                natural_h: 2.0,
                has_alpha: false,
                theme_id: "frosted-tahoe".into(),
                image_frame: "auto".into(),
                layout_rev: 1,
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
                    provisional_fit: false,
                },
                rect: PhysRect::new(0, 0, 200, 100),
                natural_logical: (200.0, 100.0),
                base_logical: (200.0, 100.0),
                zoom: 100,
                visible: false,
                window_ready: true,
                theme_id: "butter-note".into(),
                image_frame: "auto".into(),
                layout_rev: 1,
            },
        );
        assert_eq!(s.visible_ids(), vec![1]);
        s.finish_fit(2, (320.0, 140.0), PhysRect::new(10, 20, 320, 140), true);
        assert!(matches!(
            s.get(2).map(|e| e.kind),
            Some(PinEntryKind::Text {
                await_fit: true,
                provisional_fit: true,
                ..
            })
        ));
        s.finish_fit(2, (240.0, 64.0), PhysRect::new(10, 20, 240, 64), false);
        assert!(matches!(
            s.get(2).map(|e| e.kind),
            Some(PinEntryKind::Text {
                await_fit: false,
                provisional_fit: false,
                ..
            })
        ));
        s.set_visible(2, true);
        let mut vis = s.visible_ids();
        vis.sort();
        assert_eq!(vis, vec![1, 2]);
        assert!(s.remove_if_present(1));
        assert!(!s.remove_if_present(1));
        assert!(view(&s, 1).is_none());
    }

    #[test]
    fn 표시본은_필요할_때만_축소하고_원본을_다시_불러오지_않는다() {
        let d = PinDisplay::default();
        // 100%로 그리는 그림(일반 캡처 핀): 아무것도 하지 않는다
        assert_eq!(d.plan((800, 600), (800, 600)), DisplayPlan::Keep);
        assert_eq!(d.current(5), (pin_url(5), false, 0));

        // 클립보드 큰 그림을 10%로 열면 축소본을 만들고, 만드는 동안 화면은 원본을 먼저 불러오지 않는다
        let DisplayPlan::Downsample { rev, dst } = d.plan((1528, 13232), (153, 1323)) else { panic!("축소본이 필요") };
        assert_eq!(dst, (153, 1325));
        assert_eq!(d.current(5), (pin_url(5), true, 0));

        // 끝나면 축소본 주소·세대를 알리고 `?rev=`로 그 바이트를 준다
        let url = d.finish(5, rev, Some(("image/bmp", vec![1, 2, 3], dst))).unwrap();
        assert!(url.ends_with(&format!("/pin/5?dw=153&dh=1325&rev={rev}")));
        assert_eq!(d.current(5), (url.clone(), false, rev));
        assert_eq!(d.cached(rev).map(|(ct, b)| (ct, b.to_vec())), Some(("image/bmp", vec![1, 2, 3])));
        assert!(d.cached(rev + 1).is_none());

        // 휠로 연속 확대: 앞선 작업은 늦게 끝나도 버려진다
        let DisplayPlan::Downsample { rev: r1, .. } = d.plan((1528, 13232), (306, 2646)) else { panic!() };
        let DisplayPlan::Downsample { rev: r2, .. } = d.plan((1528, 13232), (459, 3970)) else { panic!() };
        assert!(d.finish(5, r1, Some(("image/bmp", vec![9], (306, 2646)))).is_none());
        // 새 작업이 끝나기 전에는 이전 축소본을 계속 보인다(대기 표시 없음)
        assert_eq!(d.current(5), (url, false, rev));

        // 65% 이상으로 키우면 원본으로 한 번만 알리고, 이미 원본이면 다시 알리지 않는다(원본 BMP 재전송 방지)
        let DisplayPlan::ShowOriginal { rev: r3 } = d.plan((1528, 13232), (1100, 9530)) else { panic!("원본으로 돌아가야") };
        assert!(r3 > r2);
        assert!(d.finish(5, r2, Some(("image/bmp", vec![7], (459, 3970)))).is_none());
        assert_eq!(d.current(5), (pin_url(5), false, 0));
        assert_eq!(d.plan((1528, 13232), (1300, 11000)), DisplayPlan::Keep);

        // 축소 실패는 원본 주소로 알려 화면이 빈 채로 남지 않게 한다
        let DisplayPlan::Downsample { rev: r4, .. } = d.plan((1528, 13232), (153, 1323)) else { panic!() };
        assert_eq!(d.finish(5, r4, None), Some(pin_url(5)));
        assert_eq!(d.current(5), (pin_url(5), false, 0));

        // 100% 복원은 진행 중인 작업을 버린다
        let DisplayPlan::Downsample { rev: r5, .. } = d.plan((1528, 13232), (153, 1323)) else { panic!() };
        let r6 = d.reset();
        assert!(r6 > r5);
        assert!(d.finish(5, r5, Some(("image/bmp", vec![1], (153, 1325)))).is_none());
        assert_eq!(d.current(5), (pin_url(5), false, 0));
    }

    #[test]
    fn 핀을_닫으면_진행_중인_끌기도_끝난다() {
        let s = PinStore::default();
        let anchor = ink_domain::pin::PinDragAnchor { origin: (0.0, 0.0), size: (10.0, 10.0), cursor: (1.0, 1.0) };
        let gen = s.drags.begin(3, anchor, std::time::Instant::now());
        assert!(s.drags.get(3, gen).is_some());
        assert!(!s.remove_if_present(3));
        assert!(!s.drags.is_dragging(3));
    }

    #[test]
    fn standby_예열_상태기계는_즉시활성화_빌드중경합_구세대교체_종료를_안전하게_처리한다() {
        let s = PinStore::default();
        assert_eq!(s.standby_state(), StandbyPinState::Idle);

        // 1) 초기 예열(1) -> Building(1) -> Ready(1) -> open(1) 시 UseReady
        assert_eq!(
            s.claim_prewarm(1),
            PrewarmClaim::Start {
                target_id: 1,
                destroy_stale_ready: None,
            }
        );
        assert_eq!(s.claim_prewarm(1), PrewarmClaim::Skip);
        assert!(matches!(s.complete_standby_build(1), StandbyBuildReady::Parked));
        assert_eq!(s.standby_state(), StandbyPinState::Ready { id: 1 });
        assert_eq!(s.open_and_take_standby(1, sample_color_entry()), OpenStandbyPlan::UseReady);
        assert_eq!(s.standby_state(), StandbyPinState::Idle);

        // 이미 소비된 번호(1)로 뒤늦게 초기 타이머가 깨어나도 자동으로 다음 번호(2)로 진전한다.
        assert_eq!(
            s.claim_prewarm(1),
            PrewarmClaim::Start {
                target_id: 2,
                destroy_stale_ready: None,
            }
        );
        // 2) Building(2) 도중 open(2) 도착 시 중복 빌드 없이 AwaitBuilding 및 awaited 표시
        assert_eq!(s.open_and_take_standby(2, sample_color_entry()), OpenStandbyPlan::AwaitBuilding);
        assert_eq!(s.standby_state(), StandbyPinState::Building { id: 2, awaited: true });
        assert!(matches!(s.complete_standby_build(2), StandbyBuildReady::Activate(_)));
        assert_eq!(s.standby_state(), StandbyPinState::Idle);

        // 3) Ready(3) 상태에서 open(4)가 먼저 들어오면 구세대(3)를 파괴 목록으로 넘기고 ColdBuild
        assert_eq!(
            s.claim_prewarm(3),
            PrewarmClaim::Start {
                target_id: 3,
                destroy_stale_ready: None,
            }
        );
        assert!(matches!(s.complete_standby_build(3), StandbyBuildReady::Parked));
        assert_eq!(
            s.open_and_take_standby(4, sample_color_entry()),
            OpenStandbyPlan::ColdBuild {
                destroy_stale_ready: Some(3),
            }
        );
        assert_eq!(s.standby_state(), StandbyPinState::Idle);

        // 4) 종료 시 기존 슬롯 회수 및 신규 예열 차단
        assert_eq!(
            s.claim_prewarm(5),
            PrewarmClaim::Start {
                target_id: 5,
                destroy_stale_ready: None,
            }
        );
        assert_eq!(s.take_standby_for_shutdown(), Some(5));
        assert!(matches!(s.complete_standby_build(5), StandbyBuildReady::Discard));
        assert_eq!(s.claim_prewarm(6), PrewarmClaim::Skip);
    }

    fn sample_color_entry() -> PinEntry {
        PinEntry {
            kind: PinEntryKind::Color {
                color: ParsedColor {
                    hex: "#112233".into(),
                    rgb: "rgb(17, 34, 51)".into(),
                    r: 17,
                    g: 34,
                    b: 51,
                    a: 255,
                },
            },
            rect: PhysRect::new(0, 0, 120, 120),
            natural_logical: (120.0, 120.0),
            base_logical: (120.0, 120.0),
            zoom: 100,
            visible: true,
            window_ready: true,
            theme_id: "frosted-tahoe".into(),
            image_frame: "auto".into(),
            layout_rev: 1,
        }
    }

    #[test]
    fn 예열_스레드_생성_실패시_대기슬롯과_등록을_되돌리고_일반생성으로_내려간다() {
        let s = PinStore::default();
        let mut rolled_back = Vec::new();
        run_prewarm_with_spawner(
            &s,
            1,
            |_| {},
            |_| Err(std::io::Error::new(std::io::ErrorKind::WouldBlock, "thread limit")),
            |id| rolled_back.push(id),
        );
        assert_eq!(s.standby_state(), StandbyPinState::Idle);
        assert_eq!(s.standby_id(), None);
        assert!(rolled_back.is_empty());
        assert_eq!(
            s.open_and_take_standby(1, sample_color_entry()),
            OpenStandbyPlan::ColdBuild {
                destroy_stale_ready: None,
            }
        );

        // open(2)가 AwaitBuilding으로 진입해 store에 등록한 뒤 예열 스레드 생성이 실패하는 경합
        let s2 = PinStore::default();
        let mut rolled_back_2 = Vec::new();
        run_prewarm_with_spawner(
            &s2,
            2,
            |_| {},
            |id| {
                assert_eq!(
                    s2.open_and_take_standby(id, sample_color_entry()),
                    OpenStandbyPlan::AwaitBuilding
                );
                Err(std::io::Error::new(std::io::ErrorKind::WouldBlock, "thread limit"))
            },
            |id| rolled_back_2.push(id),
        );
        assert_eq!(s2.standby_state(), StandbyPinState::Idle);
        assert!(s2.get(2).is_none());
        assert_eq!(rolled_back_2, vec![2]);

        // 일반 생성(cold spawn) 스레드 생성 실패 시에도 store 등록을 되돌리고 Err(removed=true)를 반환한다
        let s3 = PinStore::default();
        s3.put(3, sample_color_entry());
        let cold_res = run_cold_spawn_with_spawner(&s3, 3, || {
            Err(std::io::Error::new(std::io::ErrorKind::WouldBlock, "thread limit"))
        });
        assert!(matches!(cold_res, Err(ColdSpawnError { removed: true, .. })));
        assert!(s3.get(3).is_none());
    }

    #[test]
    fn use_ready_폴백_스레드_생성_실패시_예산을_정확히_한번_회수하고_이중회수가_없다() {
        let s = PinStore::default();
        s.put(1, sample_color_entry());
        let mut rollbacks = Vec::new();
        let res = run_cold_spawn_with_spawner(&s, 1, || {
            Err(std::io::Error::new(std::io::ErrorKind::WouldBlock, "thread limit"))
        });
        finish_use_ready_fallback(1, res, |id| rollbacks.push(id));
        assert_eq!(rollbacks, vec![1], "UseReady 폴백 실패는 예산을 정확히 한 번 회수해야 한다");
        assert!(s.get(1).is_none());
        assert!(!cleanup_on_window_destroyed(&s, 1, |_| {}));

        // 동시 close()로 이미 제거된 상태에서 폴백 실패 시에는 예산을 이중 회수하지 않는다
        let s_closed = PinStore::default();
        s_closed.put(2, sample_color_entry());
        assert!(s_closed.remove_if_present(2));
        let mut rollbacks_closed = Vec::new();
        let res_closed = run_cold_spawn_with_spawner(&s_closed, 2, || {
            Err(std::io::Error::new(std::io::ErrorKind::WouldBlock, "thread limit"))
        });
        finish_use_ready_fallback(2, res_closed, |id| rollbacks_closed.push(id));
        assert!(rollbacks_closed.is_empty());
    }

    #[test]
    fn 예열_실패가_open_등록과_경합해도_일반생성_엔트리를_지우지_않고_일반생성으로_내려간다() {
        let s = PinStore::default();
        assert_eq!(
            s.claim_prewarm(1),
            PrewarmClaim::Start {
                target_id: 1,
                destroy_stale_ready: None,
            }
        );
        // 예열 빌드가 open(1) 이전에 실패하면 abort_standby_build는 false이며, 이어서 open(1)은 ColdBuild로 내려간다
        assert!(!s.abort_standby_build(1));
        assert_eq!(
            s.open_and_take_standby(1, sample_color_entry()),
            OpenStandbyPlan::ColdBuild {
                destroy_stale_ready: None,
            }
        );
        assert!(s.get(1).is_some());

        // Building(2) 중 open(2)이 AwaitBuilding으로 진입한 뒤 예열이 실패하면 1회 롤백한다
        let s2 = PinStore::default();
        assert_eq!(
            s2.claim_prewarm(2),
            PrewarmClaim::Start {
                target_id: 2,
                destroy_stale_ready: None,
            }
        );
        assert_eq!(s2.open_and_take_standby(2, sample_color_entry()), OpenStandbyPlan::AwaitBuilding);
        assert!(s2.abort_standby_build(2));
        assert!(s2.get(2).is_none());

        // AwaitBuilding 뒤 close()가 먼저 실행되었으면 예열 완료는 Discard로 폐기한다
        let s3 = PinStore::default();
        assert_eq!(
            s3.claim_prewarm(3),
            PrewarmClaim::Start {
                target_id: 3,
                destroy_stale_ready: None,
            }
        );
        assert_eq!(s3.open_and_take_standby(3, sample_color_entry()), OpenStandbyPlan::AwaitBuilding);
        assert!(s3.remove_if_present(3));
        assert!(matches!(s3.complete_standby_build(3), StandbyBuildReady::Discard));
        assert_eq!(s3.standby_state(), StandbyPinState::Idle);
    }

    #[test]
    fn 메인스레드_디스패치_실패시_창을_파괴하고_저장소를_정리한다() {
        // 일반 생성 경로
        let s1 = PinStore::default();
        s1.put(1, sample_color_entry());
        let mut destroyed1 = false;
        let removed1 = cleanup_on_main_dispatch_failure(&s1, 1, false, || {
            destroyed1 = true;
            Ok(())
        });
        assert!(destroyed1);
        assert!(removed1);
        assert!(s1.get(1).is_none());

        // 대기 중 예열(AwaitBuilding) 경로
        let s2 = PinStore::default();
        let _ = s2.claim_prewarm(2);
        assert_eq!(s2.open_and_take_standby(2, sample_color_entry()), OpenStandbyPlan::AwaitBuilding);
        let mut destroyed2 = false;
        let removed2 = cleanup_on_main_dispatch_failure(&s2, 2, true, || {
            destroyed2 = true;
            Ok(())
        });
        assert!(destroyed2);
        assert!(removed2);
        assert!(s2.get(2).is_none());
        assert_eq!(s2.standby_state(), StandbyPinState::Idle);

        // 미대기 예열(Building, awaited=false) 경로
        let s3 = PinStore::default();
        let _ = s3.claim_prewarm(3);
        let mut destroyed3 = false;
        let removed3 = cleanup_on_main_dispatch_failure(&s3, 3, true, || {
            destroyed3 = true;
            Ok(())
        });
        assert!(destroyed3);
        assert!(!removed3);
        assert_eq!(s3.standby_state(), StandbyPinState::Idle);
    }

    #[test]
    fn 닫은뒤_파괴되어도_배치정보가_지워진다() {
        let s = PinStore::default();
        let mut layouts = std::collections::HashSet::new();
        for id in 1..=50_u64 {
            s.put(id, sample_color_entry());
            layouts.insert(label(id));
        }

        // 정상 닫기 순서(47개): close()가 먼저 remove_if_present를 수행한 뒤 창 Destroyed 도착
        for id in 1..=47_u64 {
            assert!(s.remove_if_present(id));
            let removed = cleanup_on_window_destroyed(&s, id, |lbl| {
                layouts.remove(lbl);
            });
            assert!(!removed);
        }
        assert_eq!(layouts.len(), 3);

        // OS 단축키 등으로 창이 먼저 파괴된 경우(1개): Destroyed가 remove_if_present + 배치 제거 모두 수행
        assert!(cleanup_on_window_destroyed(&s, 48, |lbl| {
            layouts.remove(lbl);
        }));
        assert!(s.get(48).is_none());
        assert_eq!(layouts.len(), 2);

        // 나머지 2개도 닫기 후 파괴
        for id in 49..=50_u64 {
            assert!(s.remove_if_present(id));
            assert!(!cleanup_on_window_destroyed(&s, id, |lbl| {
                layouts.remove(lbl);
            }));
        }
        assert_eq!(layouts.len(), 0);
    }
}
