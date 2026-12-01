//! tauri-plugin-screen-ink — 앱 핵심(InkService)을 Tauri에 붙인다(03 §2·§6).
//!
//! - 명령 `plugin:screen-ink|…` = `InkClient` 메서드(packages/ink-client/src/tauri.js와 1:1)
//! - 이벤트 `screen-ink://state` · `screen-ink://island` · `screen-ink://draw`(판서 세션)
//! - 창: `ink-popover`(트레이 팝오버 S01) · `ink-settings`(S02~S05) · `ink-island`(섬 S17)
//! - 전역 단축키 = tauri-plugin-global-shortcut 어댑터, 트레이 아이콘 = 코드로 그림(tray_art)
//!
//! 스레드 규칙: 서비스는 메인 스레드에서만 만진다(동기 명령·트레이·단축키 처리). 창을 새로 만드는
//! 명령(`run`)만 비동기로 두고(Windows WebView2 교착 회피) 서비스 일은 메인 스레드로 넘긴다.

#[cfg(all(feature = "store-build", feature = "exe-updater"))]
compile_error!("store-build and exe-updater features cannot be enabled together");

mod adapters;
mod chrome;
mod island_hit;
mod overlay;
mod pin_toolbar;
mod pins;
mod rec_frame;
mod surfaces;
mod timer;
mod tray_art;
mod zoom_hud;
mod update;
mod telemetry;

use ink_app::{
    HotkeyError, HotkeyOutcome, HotkeyRegistry, ImportPreview, InkService, InkState, IslandEvent, IslandKind, MonitorProbe, Notifier, Ports, PreviewResult, ScreenSource,
    SetShortcutResult, SystemProbe, UpdateResult, WindowCatalog, WindowLayoutSave,
};
#[cfg(any(windows, target_os = "macos"))]
use ink_app::SystemEvent;
#[cfg(all(not(windows), not(target_os = "macos")))]
use ink_domain::shortcuts::LiveBinding;
use ink_domain::geometry::{MonitorLayout, PhysPoint, PhysRect};
use ink_domain::i18n::Lang;
use ink_domain::selection::Phase;
use ink_domain::shortcuts::{catalog, Platform};
use ink_domain::snapshot::CaptureKind;
use ink_domain::window_layout::{self, SettingsWindowLayout};
use overlay::{FrameStore, TauriOverlayHost};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::image::Image;
use tauri::plugin::{Builder as PluginBuilder, TauriPlugin};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, Rect, RunEvent, Runtime, State, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use tray_art::TrayMode;

// 모든 슉쇽 창이 같은 WebView2 환경을 쓰도록 브라우저 인자를 한 곳에서 정한다.
fn app_window<R: Runtime>(app: &AppHandle<R>, label: impl Into<String>, url: WebviewUrl) -> WebviewWindowBuilder<'_, R, AppHandle<R>> {
    let builder = WebviewWindowBuilder::new(app, label, url)
        .background_throttling(tauri::utils::config::BackgroundThrottlingPolicy::Disabled);
    #[cfg(windows)]
    let builder = builder.additional_browser_args(concat!(
        // 인자를 직접 주면 Wry 기본값이 교체되므로 메뉴·SmartScreen과 자동 재생 설정을 유지한다.
        "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection ",
        "--autoplay-policy=no-user-gesture-required ",
        "--disable-background-networking --disable-component-update --disable-domain-reliability --no-pings --disable-sync ",
        // 웹뷰는 로컬 자원만 쓴다. 시스템 프록시 자동 탐색과 외부 이름 조회도 건너뛴다.
        // 앱 업데이트 확인은 웹뷰 밖의 Windows 업데이터가 맡는다.
        "--no-proxy-server --host-resolver-rules=\"MAP * ~NOTFOUND, EXCLUDE localhost, EXCLUDE *.localhost, EXCLUDE 127.0.0.1, EXCLUDE [::1]\""
    )).on_page_load(|window, page| {
        if matches!(page.event(), tauri::webview::PageLoadEvent::Finished) {
            overlay::track_webview_memory(&window);
        }
    });
    builder
}

pub const POPOVER: &str = "ink-popover";
pub const SETTINGS: &str = "ink-settings";
pub const WIZARD: &str = "ink-wizard";
pub const ISLAND: &str = "ink-island";
pub const CAPTURE_TOAST: &str = "ink-capture-toast";
pub const UPDATE: &str = "ink-update";
/// 본체 윗여백(상·하단 도킹 모두 창 안 top: 40px) · 최대 본체 크기(520×68) · 그림자(`0 14px 36px`, 3σ=54px)가 잘리지 않는 투명 여백.
const ISLAND_TOP_INSET: f64 = 14.0;
const ISLAND_BODY_MAX_SIZE: (f64, f64) = (520.0, 68.0);
const ISLAND_SHADOW_PAD_X: f64 = 54.0;
const ISLAND_SHADOW_PAD_TOP: f64 = 40.0;
const ISLAND_SHADOW_PAD_BOTTOM: f64 = 68.0;
const ISLAND_SIZE: (f64, f64) = (
    ISLAND_BODY_MAX_SIZE.0 + ISLAND_SHADOW_PAD_X * 2.0,
    ISLAND_SHADOW_PAD_TOP + ISLAND_BODY_MAX_SIZE.1 + ISLAND_SHADOW_PAD_BOTTOM,
);
/// 우측 하단 캡처 완료 프리뷰 카드(시안 C 최종, 420×118 카드 + 그림자 투명 여백 = 484×194).
const CAPTURE_TOAST_CARD_SIZE: (f64, f64) = (420.0, 118.0);
const CAPTURE_TOAST_PAD_X: f64 = 32.0;
const CAPTURE_TOAST_PAD_TOP: f64 = 28.0;
const CAPTURE_TOAST_PAD_BOTTOM: f64 = 48.0;
const CAPTURE_TOAST_MARGIN: f64 = 16.0;
const CAPTURE_TOAST_SIZE: (f64, f64) = (
    CAPTURE_TOAST_CARD_SIZE.0 + CAPTURE_TOAST_PAD_X * 2.0,
    CAPTURE_TOAST_PAD_TOP + CAPTURE_TOAST_CARD_SIZE.1 + CAPTURE_TOAST_PAD_BOTTOM,
);
const TRAY_ID: &str = "screen-ink";
/// 화면에 보이는 앱 이름(docs/brand/README.md). 내부 식별자(플러그인·이벤트·트레이 ID)는 `screen-ink` 그대로.
pub const APP_NAME: &str = "슉쇽";
/// 폴더·파일 이름에 쓰는 영문 이름(사진\Shookshok, %APPDATA%\Shookshok). 화면에 보이는 영문은 `ShookShok`.
pub const APP_DIR: &str = "Shookshok";
/// 이름을 바꾸기 전 설정 폴더 — 새 폴더가 없으면 한 번 옮긴다.
const LEGACY_DIR: &str = "screen-ink";
const EVT_STATE: &str = "screen-ink://state";
const EVT_ISLAND: &str = "screen-ink://island";
const EVT_ISLAND_DOCK: &str = "screen-ink://island-dock";
const EVT_ISLAND_GEN: &str = "screen-ink://island-gen";
const EVT_CAPTURE_TOAST: &str = "screen-ink://capture-toast";
const EVT_CAPTURE_TOAST_DIALOG: &str = "screen-ink://capture-toast-dialog";
const EVT_CAPTURE: &str = "screen-ink://capture";
const EVT_CAPTURE_GESTURE: &str = "screen-ink://capture-gesture";
const EVT_CAPTURE_COMMAND: &str = "screen-ink://capture-command";
const EVT_DRAW: &str = "screen-ink://draw";
#[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]
const EVT_UPDATE: &str = "screen-ink://update";
/// 다시 시작(화면 기록 권한 반영, M10)
const ACTION_RELAUNCH: &str = "app.relaunch";
/// 권한을 켜러 간 사용자를 기다리는 시간(손쉬운 사용 1초 확인·안내 섬)
#[cfg(target_os = "macos")]
const PERMISSION_WAIT: Duration = Duration::from_secs(120);
const EVT_DRAW_COMMAND: &str = "screen-ink://draw-command";
/// 이미 열린 시작 마법사 창(`ink-wizard`)으로 단계·다시 보기 상태를 전달한다
const EVT_WIZARD_REPLAY: &str = "screen-ink://wizard-replay";
/// 섬 창을 UI가 닫아 주지 않을 때의 안전 시간
const ISLAND_FALLBACK: Duration = Duration::from_secs(8);

/// 관리 상태: 서비스 하나.
pub struct Ink(Mutex<InkService>);

impl Ink {
    fn lock(&self) -> MutexGuard<'_, InkService> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// 팝오버가 포커스를 잃어 막 닫혔는지(트레이 아이콘 클릭이 곧바로 다시 여는 것 막기).
#[derive(Default)]
struct PopoverClock(Mutex<Option<Instant>>);

/// 트레이 아이콘 왼쪽 더블클릭 판정 창(숨겨진 트레이 창이 첫 클릭에 닫히지 않도록 싱글 클릭을 잠깐 보류).
const TRAY_DOUBLE_CLICK_WINDOW: Duration = Duration::from_millis(300);
/// 더블클릭 확정 직후 따라오는 두 번째 Left Up 1회를 무시하는 안전 상한.
const TRAY_DOUBLE_CLICK_UP_SUPPRESS: Duration = Duration::from_millis(500);
/// 같은 더블클릭에서 중복 이벤트가 겹칠 때 설정 창을 한 번만 열기 위한 짧은 디바운스.
const TRAY_DOUBLE_CLICK_DEBOUNCE: Duration = Duration::from_millis(150);

#[derive(Clone, Copy)]
struct PendingTrayClick {
    gen: u64,
    rect: Rect,
}

#[derive(Debug, Clone, Copy)]
enum TrayClickAction {
    None,
    TogglePopover(Rect),
    ScheduleSingleClick { gen: u64, delay: Duration },
    OpenSettings,
}

/// 트레이 아이콘 싱글 클릭(팝오버)과 왼쪽 더블클릭(설정 창)을 구분하는 상태 머신.
struct TrayClickState {
    double_click_window: Duration,
    pending_gen: u64,
    pending_click: Option<PendingTrayClick>,
    last_left_up: Option<Instant>,
    suppress_left_up_until: Option<Instant>,
    last_open_settings: Option<Instant>,
}

impl Default for TrayClickState {
    fn default() -> Self {
        Self::new(TRAY_DOUBLE_CLICK_WINDOW)
    }
}

impl TrayClickState {
    fn new(double_click_window: Duration) -> Self {
        Self {
            double_click_window,
            pending_gen: 0,
            pending_click: None,
            last_left_up: None,
            suppress_left_up_until: None,
            last_open_settings: None,
        }
    }

    fn cancel_pending(&mut self) {
        self.pending_gen = self.pending_gen.wrapping_add(1);
        self.pending_click = None;
    }

    fn trigger_open_settings(&mut self, now: Instant) -> TrayClickAction {
        self.cancel_pending();
        self.last_left_up = None;
        self.suppress_left_up_until = Some(now + TRAY_DOUBLE_CLICK_UP_SUPPRESS);
        if self.last_open_settings.is_some_and(|t| now.saturating_duration_since(t) < TRAY_DOUBLE_CLICK_DEBOUNCE) {
            return TrayClickAction::None;
        }
        self.last_open_settings = Some(now);
        TrayClickAction::OpenSettings
    }

    fn on_left_down(&mut self, now: Instant) -> TrayClickAction {
        if self.last_left_up.is_some_and(|t| now.saturating_duration_since(t) <= self.double_click_window) {
            return self.trigger_open_settings(now);
        }
        TrayClickAction::None
    }

    fn on_left_up(&mut self, now: Instant, rect: Rect, popover_active_or_just_closed: bool) -> TrayClickAction {
        if let Some(until) = self.suppress_left_up_until.take() {
            if now <= until {
                return TrayClickAction::None;
            }
        }
        self.last_left_up = Some(now);
        if popover_active_or_just_closed {
            self.cancel_pending();
            return TrayClickAction::TogglePopover(rect);
        }
        self.pending_gen = self.pending_gen.wrapping_add(1);
        let gen = self.pending_gen;
        self.pending_click = Some(PendingTrayClick { gen, rect });
        TrayClickAction::ScheduleSingleClick { gen, delay: self.double_click_window }
    }

    fn on_left_double_click(&mut self, now: Instant) -> TrayClickAction {
        self.trigger_open_settings(now)
    }

    fn on_other_button_up(&mut self, rect: Rect) -> TrayClickAction {
        self.cancel_pending();
        self.last_left_up = None;
        self.suppress_left_up_until = None;
        TrayClickAction::TogglePopover(rect)
    }

    fn on_timer(&mut self, gen: u64) -> Option<Rect> {
        let pending = self.pending_click?;
        if pending.gen != gen {
            return None;
        }
        self.pending_click = None;
        Some(pending.rect)
    }
}

/// 트레이가 포커스를 받기 직전의 창. 명령 실행 때 프로세스와 속성을 다시 확인한다.
#[cfg(windows)]
#[derive(Default)]
struct TrayPinTarget {
    before_click: Option<(u64, u32)>,
    pending: Option<(u64, u32)>,
    opened: Option<(u64, u32)>,
}

/// Windows: 마지막으로 팝오버를 연 트레이 아이콘 사각형(창 크기·배율 바뀔 때 재정렬용).
#[cfg(windows)]
#[derive(Default)]
struct PopoverAnchorWin(Mutex<Option<Rect>>);

/// 맥: 팝오버를 붙인 메뉴 막대 아이콘(CG 전역 포인트). 카드 크기가 바뀌면 다시 붙인다.
#[cfg(target_os = "macos")]
#[derive(Default)]
struct PopoverAnchor(Mutex<Option<ink_platform_macos::coords::RectF>>);

/// 맥 팝오버: 카드 둘레 투명 여백(0pt — 네이티브 레이어 클립+그림자)과 메뉴 막대 아래 틈(pt).
#[cfg(target_os = "macos")]
const POPOVER_PAD: f64 = 0.0;
#[cfg(target_os = "macos")]
const POPOVER_GAP: f64 = 5.0;

#[cfg(target_os = "macos")]
fn anchor_popover<R: Runtime>(app: &AppHandle<R>) {
    let Some(icon) = *app.state::<PopoverAnchor>().0.lock().unwrap_or_else(|e| e.into_inner()) else { return };
    if let Some(ns) = app.get_webview_window(POPOVER).and_then(|w| w.ns_window().ok()) {
        ink_platform_macos::window::place_below(ns, &ink_platform_macos::space(), icon, POPOVER_PAD, POPOVER_GAP);
    }
}

/// 섬 창 세대 — 새 섬이 오면 이전 안전 타이머는 무시.
#[derive(Default)]
struct IslandGen(AtomicU64);

/// 캡처 프리뷰 카드 세대·활성 ID·일시정지(마우스 올림 · 다른 이름으로 저장 대화상자).
#[derive(Default)]
struct CaptureToastState {
    gen: AtomicU64,
    active_id: AtomicU64,
    paused: AtomicBool,
    save_as_open: AtomicBool,
}

/// 마지막으로 섬 웹뷰에 보낸 도킹 위치(업데이터 포함 단일 상태).
#[derive(Default)]
struct IslandDockState(Mutex<Option<IslandDock>>);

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

// ───────────────────────── 어댑터 ─────────────────────────

/// 단축키 ID → 칸. 전역 단축키 플러그인 처리기가 읽는다(관리 상태라 플러그인 순서와 무관).
#[derive(Default)]
struct HotkeySlots(Mutex<HashMap<u32, String>>);

struct TauriHotkeys<R: Runtime> {
    app: AppHandle<R>,
}

impl<R: Runtime> HotkeyRegistry for TauriHotkeys<R> {
    fn register(&mut self, slot: &str, accelerator: &str) -> Result<(), HotkeyError> {
        let sc: Shortcut = accelerator.parse().map_err(|_| HotkeyError::Unsupported)?;
        self.app.global_shortcut().register(sc).map_err(|e| {
            log::info!("hotkey refused: {accelerator} ({e})");
            HotkeyError::Taken
        })?;
        self.app.state::<HotkeySlots>().0.lock().unwrap_or_else(|e| e.into_inner()).insert(sc.id(), slot.to_string());
        Ok(())
    }

    fn unregister(&mut self, accelerator: &str) {
        if let Ok(sc) = accelerator.parse::<Shortcut>() {
            let _ = self.app.global_shortcut().unregister(sc);
            self.app.state::<HotkeySlots>().0.lock().unwrap_or_else(|e| e.into_inner()).remove(&sc.id());
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct IslandCaptureKey {
    session: u64,
    phase: Phase,
    path: Vec<String>,
    level: i32,
    magnet: bool,
    cursor_included: bool,
    help: bool,
}

type IslandCaptureSnapshot = (IslandCaptureKey, Option<(i32, i32)>, Instant);

struct TauriNotifier<R: Runtime> {
    app: AppHandle<R>,
    /// 마지막으로 그린 (상태, 밝은 작업 표시줄) — 같으면 아이콘을 다시 그리지 않는다
    tray_mode: Mutex<Option<(TrayMode, bool)>>,
    /// 마지막으로 설정한 트레이 툴팁 — 바뀌거나 언어가 바뀔 때만 갱신
    tray_tooltip: Mutex<Option<String>>,
    /// 마지막으로 창 제목에 반영한 언어 — 언어가 바뀌면 열린 창 제목도 갱신
    last_lang: Mutex<Option<Lang>>,
    /// 같은 자리에 머무는 동안에는 네이티브 창을 다시 옮기지 않는다.
    capture_island_rect: Mutex<Option<PhysRect>>,
    /// 모드 섬에 마지막으로 보낸 캡처 상태 지문 + 크기 + 시각(델타·100ms 스로틀).
    last_island_state: Mutex<Option<IslandCaptureSnapshot>>,
    /// 마지막으로 네이티브 Class A 창에 반영한 다크 여부(서비스 잠금 밖에서 동기화).
    last_dark: Mutex<Option<bool>>,
    /// 모드 섬(판서·칠판·확대·녹화·캡처)이 떠 있는 동안 8초 안전 숨김을 걸지 않는다.
    mode_island_active: AtomicBool,
    /// 직전 모드 섬의 variant("zoom" 등) — 같은 모드 섬 갱신 중 불필요한 모니터 탐색·SetWindowPos 생략.
    last_mode_variant: Mutex<Option<String>>,
}

impl<R: Runtime> Notifier for TauriNotifier<R> {
    fn state(&self, state: &InkState) {
        island_hit::mode(&self.app, state.mode);
        let app_mode = self.app.clone();
        let next_mode = state.mode;
        overlay::defer(&self.app, move |_| {
            pin_toolbar::on_mode_changed(&app_mode, next_mode);
        });
        let _ = self.app.emit(EVT_STATE, state);
        update::on_mode_idle(&self.app, state.mode == ink_domain::mode::Mode::Idle);
        let dark = chrome::resolve_dark(&state.theme);
        let dark_changed = {
            let mut last = self.last_dark.lock().unwrap_or_else(|e| e.into_inner());
            if *last != Some(dark) {
                *last = Some(dark);
                true
            } else {
                false
            }
        };
        if dark_changed {
            // 지연 실행 시점의 최신 테마를 메인 스레드에서 다시 읽어 역전(A→B 레이스)을 방지한다.
            overlay::defer(&self.app, move |app| {
                let dark = chrome::is_dark_for_app(app);
                chrome::sync_class_a_theme(app, dark);
                timer::sync_theme(app, dark);
            });
        }
        // 녹화 범위 꺾쇠 창(단계 6.4) — 녹화 중이면 그 모니터를 덮고, 아니면 숨김
        rec_frame::sync(&self.app, &state.recording);
        let mode = if state.recording.active {
            TrayMode::Recording
        } else if state.hotkeys_enabled {
            TrayMode::Ready
        } else {
            TrayMode::Off
        };
        let light = light_taskbar();
        let key = (mode, light);
        let icon_changed = {
            let mut last = self.tray_mode.lock().unwrap_or_else(|e| e.into_inner());
            if *last != Some(key) {
                *last = Some(key);
                true
            } else {
                false
            }
        };
        if icon_changed {
            set_tray_icon(&self.app, mode, light);
        }
        let tip = tooltip(state);
        let tip_changed = {
            let mut last = self.tray_tooltip.lock().unwrap_or_else(|e| e.into_inner());
            if last.as_deref() != Some(tip.as_str()) {
                *last = Some(tip.clone());
                true
            } else {
                false
            }
        };
        if tip_changed {
            if let Some(tray) = self.app.tray_by_id(TRAY_ID) {
                let _ = tray.set_tooltip(Some(tip));
            }
        }
        let lang = state_lang(state);
        let lang_changed = {
            let mut last = self.last_lang.lock().unwrap_or_else(|e| e.into_inner());
            if *last != Some(lang) {
                *last = Some(lang);
                true
            } else {
                false
            }
        };
        if lang_changed {
            refresh_window_titles(&self.app, lang);
        }
    }

    fn island(&self, event: &IslandEvent) {
        log::debug!("island {:?}", event.kind);
        // 모드 끝은 거두기만 — 창을 새로 보이지 않는다(UI가 섬을 치우면 창도 숨김)
        if event.kind == IslandKind::End {
            self.mode_island_active.store(false, Ordering::SeqCst);
            *self.last_mode_variant.lock().unwrap_or_else(|e| e.into_inner()) = None;
            *self.last_island_state.lock().unwrap_or_else(|e| e.into_inner()) = None;
            if self.capture_island_rect.lock().unwrap_or_else(|e| e.into_inner()).take().is_some() {
                let g = self.app.state::<IslandGen>().0.fetch_add(1, Ordering::SeqCst) + 1;
                let _ = self.app.emit_to(ISLAND, EVT_ISLAND_GEN, g);
            }
        } else {
            let was_mode_active = if event.kind == IslandKind::Mode {
                self.mode_island_active.swap(true, Ordering::SeqCst)
            } else {
                self.mode_island_active.load(Ordering::SeqCst)
            };
            let prev_variant = if event.kind == IslandKind::Mode {
                let mut guard = self.last_mode_variant.lock().unwrap_or_else(|e| e.into_inner());
                let prev = guard.clone();
                *guard = event.variant.clone();
                prev
            } else {
                None
            };
            let same_zoom_island = was_mode_active
                && event.kind == IslandKind::Mode
                && event.variant.as_deref() == Some("zoom")
                && prev_variant.as_deref() == Some("zoom");
            if !same_zoom_island {
                let mode_active = self.mode_island_active.load(Ordering::SeqCst);
                let keep_open = !should_schedule_island_fallback(event.kind, mode_active);
                let capture_mode = event.kind == IslandKind::Mode && matches!(event.variant.as_deref(), Some("region" | "window"));
                let placement = monitor_island_placement(&self.app, event.monitor_id, event.avoid_rect);
                if let Some((_, dock)) = placement {
                    set_island_dock(&self.app, dock);
                }
                let target = placement.map(|(r, _)| r);
                *self.capture_island_rect.lock().unwrap_or_else(|e| e.into_inner()) = target.filter(|_| capture_mode);
                show_island(&self.app, target, keep_open);
            }
        }
        if event.secondary_button.as_ref().is_some_and(|b| b.action == ACTION_TO_DRAW) {
            release_capture_frame_later(&self.app);
        }
        if event.button.as_ref().is_some_and(|b| b.action == ink_app::capture::ACTION_CAPTURE_RESTORE) {
            release_discarded_capture_later(&self.app);
        }
        let _ = self.app.emit(EVT_ISLAND, event);
    }

    fn capture(&self, view: &ink_app::CaptureView) {
        // 드래그 중에는 섬 창 이동·도크 전환 SetWindowPos를 보류해 창 이동 경합을 없앤다(Confirmed/Hover 시 복귀).
        if view.selection.phase != ink_domain::selection::Phase::Drag {
            if let Some(monitor) = &view.island_monitor {
                let (next, dock) = island_placement(monitor, view.selection.rect);
                set_island_dock(&self.app, dock);
                let previous = self.capture_island_rect.lock().unwrap_or_else(|e| e.into_inner()).replace(next);
                if previous != Some(next) {
                    show_island(&self.app, Some(next), true);
                }
            }
        }
        // 모드 섬(`ink-island`)에는 상태/경로 전이 또는 크기 변경(드래그 중 100ms 이상 경과) 시에만 델타 송신
        let next_key = IslandCaptureKey {
            session: view.session,
            phase: view.selection.phase.clone(),
            path: view.selection.path.clone(),
            level: view.selection.level,
            magnet: view.selection.magnet,
            cursor_included: view.selection.cursor_included,
            help: view.selection.help,
        };
        let next_size = view.selection.rect.map(|r| (r.w, r.h));
        let now = Instant::now();
        let emit_island = {
            let mut guard = self.last_island_state.lock().unwrap_or_else(|e| e.into_inner());
            let send = match guard.as_ref() {
                None => true,
                Some((prev_key, prev_size, prev_at)) => {
                    if prev_key != &next_key {
                        true
                    } else if *prev_size != next_size {
                        next_key.phase != Phase::Drag || now.saturating_duration_since(*prev_at) >= Duration::from_millis(100)
                    } else {
                        false
                    }
                }
            };
            if send {
                *guard = Some((next_key, next_size, now));
            }
            send
        };
        if emit_island {
            let _ = self.app.emit_to(ISLAND, EVT_CAPTURE, view);
        }

        // 오버레이 창에는 Tauri Channel을 우선 사용하고, 미등록 창만 창 지정 emit_to로 폴백한다(전역 emit 제거)
        let channels = self.app.try_state::<overlay::CaptureChannels>();
        let mut targets: Vec<u32> = if let Some(ids) = &view.target_monitors {
            ids.clone()
        } else {
            let mut all_ids: Vec<u32> = self
                .app
                .webview_windows()
                .keys()
                .filter_map(|l| overlay::monitor_of(l))
                .collect();
            if let Some(ch) = &channels {
                for id in ch.monitor_ids() {
                    if !all_ids.contains(&id) {
                        all_ids.push(id);
                    }
                }
            }
            all_ids
        };
        targets.sort_unstable();
        targets.dedup();
        for mon_id in targets {
            let sent_via_ch = channels.as_ref().is_some_and(|ch| ch.send_view(mon_id, view));
            if !sent_via_ch {
                let _ = self.app.emit_to(overlay::label(mon_id), EVT_CAPTURE, view);
            }
        }
    }

    fn capture_gesture(&self, monitor_id: Option<u32>, gesture: &ink_app::state::CaptureGestureContext) {
        let ch = self.app.try_state::<overlay::CaptureChannels>();
        let emit_fallback = |id: u32| {
            let _ = self.app.emit_to(overlay::label(id), EVT_CAPTURE_GESTURE, gesture);
        };
        if let Some(id) = monitor_id {
            if !ch.as_ref().is_some_and(|c| c.send_gesture(id, gesture)) {
                emit_fallback(id);
            }
        } else {
            let mut ids: Vec<u32> = ch.as_ref().map(|c| c.monitor_ids()).unwrap_or_default();
            for (l, _) in self.app.webview_windows() {
                if let Some(id) = overlay::monitor_of(&l) {
                    ids.push(id);
                }
            }
            ids.sort_unstable();
            ids.dedup();
            for id in ids {
                if !ch.as_ref().is_some_and(|c| c.send_gesture(id, gesture)) {
                    emit_fallback(id);
                }
            }
        }
    }

    fn capture_command(&self, session: u64, monitor_id: u32, command: &str) {
        let _ = self.app.emit(EVT_CAPTURE_COMMAND, serde_json::json!({ "session": session, "monitorId": monitor_id, "command": command }));
    }

    fn draw(&self, session: &ink_app::DrawSession) {
        let _ = self.app.emit(EVT_DRAW, session);
    }

    fn draw_command(&self, session: u64, command: &str) {
        let _ = self.app.emit(EVT_DRAW_COMMAND, serde_json::json!({ "session": session, "command": command }));
    }

    fn zoom(&self, state: Option<&ink_app::LiveZoomState>) {
        zoom_hud::emit(&self.app, state);
    }

    fn record_frame(&self, rect: Option<ink_domain::geometry::PhysRect>) {
        rec_frame::set_rect(&self.app, rect);
    }

    fn capture_toast(&self, event: Option<&ink_app::CaptureToastEvent>) {
        match event {
            Some(ev) => {
                if ev.can_draw {
                    release_capture_frame_later(&self.app);
                }
                let target = resolve_capture_toast_placement(&self.app, ev.monitor_id);
                show_capture_toast(&self.app, target, &ev.duration, ev.morphed, ev.id);
                let _ = self.app.emit(EVT_CAPTURE_TOAST, Some(ev));
            }
            None => {
                if let Some(st) = self.app.try_state::<CaptureToastState>() {
                    st.active_id.store(0, Ordering::SeqCst);
                    let generation = st.gen.fetch_add(1, Ordering::SeqCst) + 1;
                    st.paused.store(false, Ordering::SeqCst);
                    hide_capture_toast_at(&self.app, generation, None);
                }
                let _ = self.app.emit(EVT_CAPTURE_TOAST, None::<ink_app::CaptureToastEvent>);
            }
        }
    }

    fn play_shutter_sound(&self) {
        #[cfg(target_os = "macos")]
        {
            let _ = self.app.run_on_main_thread(ink_platform_macos::sound::play_shutter);
        }
        #[cfg(windows)]
        {
            ink_platform_windows::sound::play_shutter();
        }
    }

    fn spawn_image_save(&self, ticket: ink_app::ImageSaveTicket) -> bool {
        let app = self.app.clone();
        let pictures = adapters::pictures_dir(&app);
        tauri::async_runtime::spawn(async move {
            let t_ticket = ticket.clone();
            let res = match tauri::async_runtime::spawn_blocking(move || adapters::run_image_save_blocking(&pictures, &t_ticket)).await {
                Ok(r) => r,
                Err(e) => Err(format!("save worker panicked: {e}")),
            };
            let h = app.clone();
            let _ = app.run_on_main_thread(move || {
                if let Some(ink) = h.try_state::<Ink>() {
                    ink.lock().complete_image_save(ticket, res);
                }
            });
        });
        true
    }
}

/// A 근거 어댑터: Windows = UIA 색인 일꾼, 맥 = AX 색인 일꾼(끝나면 메인 스레드에서 서비스에 알림), 그 밖 = 없음.
fn element_source<R: Runtime>(app: &AppHandle<R>) -> Box<dyn ink_app::ElementSource> {
    #[cfg(windows)]
    {
        let handle = app.clone();
        Box::new(ink_platform_windows::uia::UiaIndex::spawn(move |window, exe, took| {
            // 끝난 순간(일꾼 스레드) — 메인 스레드로 넘어오는 지연과 나눠 잰다
            let at = std::time::Instant::now();
            let h = handle.clone();
            let _ = handle.run_on_main_thread(move || {
                if let Some(ink) = h.try_state::<Ink>() {
                    ink.lock().on_elements_ready_at(window, &exe, took, at);
                }
            });
        }))
    }
    // 맥: AX 색인 일꾼(M9) — 끝나면 같은 길로 서비스에 알린다
    #[cfg(target_os = "macos")]
    {
        let handle = app.clone();
        Box::new(ink_platform_macos::ax::AxIndex::spawn(move |window, exe, took| {
            let at = std::time::Instant::now();
            let h = handle.clone();
            let _ = handle.run_on_main_thread(move || {
                if let Some(ink) = h.try_state::<Ink>() {
                    ink.lock().on_elements_ready_at(window, &exe, took, at);
                }
            });
        }))
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = app;
        Box::new(NoElements)
    }
}

/// V 근거: 전처리가 끝날 때마다 메인 스레드에서 강조 사슬을 다시 만든다.
fn vision_source<R: Runtime>(app: &AppHandle<R>) -> Box<dyn ink_app::VisionSource> {
    let handle = app.clone();
    Box::new(ink_app::VisionEngine::new(move || {
        let at = std::time::Instant::now();
        let h = handle.clone();
        let _ = handle.run_on_main_thread(move || {
            if let Some(ink) = h.try_state::<Ink>() {
                ink.lock().on_vision_ready_at(at);
            }
        });
    }))
}

#[cfg(all(not(windows), not(target_os = "macos")))]
struct NoElements;

#[cfg(all(not(windows), not(target_os = "macos")))]
impl ink_app::ElementSource for NoElements {
    fn request(&self, _window: u64, _exe: &str) {}
    fn elements_at(&self, _window: u64, _p: ink_domain::geometry::PhysPoint) -> Vec<ink_domain::recog::ElementCand> {
        Vec::new()
    }
    fn clear(&self) {}
}

/// 화면 어댑터가 없는 곳(Windows·맥 밖) — 캡처는 실패로 알린다.
#[cfg(all(not(windows), not(target_os = "macos")))]
struct NullScreen;

#[cfg(all(not(windows), not(target_os = "macos")))]
impl ScreenSource for NullScreen {
    fn capture(&mut self, _layout: &ink_domain::geometry::MonitorLayout) -> Result<Vec<ink_app::Frame>, String> {
        Err("screen capture not implemented on this platform yet".into())
    }
}

#[cfg(all(not(windows), not(target_os = "macos")))]
impl WindowCatalog for NullScreen {
    fn windows(&self) -> Vec<ink_domain::snapshot::RawWindow> {
        Vec::new()
    }
}

#[cfg(all(not(windows), not(target_os = "macos")))]
impl MonitorProbe for NullScreen {
    fn layout(&self) -> ink_domain::geometry::MonitorLayout {
        ink_domain::geometry::MonitorLayout::default()
    }

    fn cursor(&self) -> ink_domain::geometry::PhysPoint {
        ink_domain::geometry::PhysPoint::default()
    }
}

fn screen_ports() -> (Box<dyn ScreenSource>, Box<dyn WindowCatalog>, Box<dyn MonitorProbe>) {
    #[cfg(windows)]
    {
        use ink_platform_windows::screen::WindowsScreen;
        // 정지 캡처는 GDI 그대로 + F2 창 캡처는 WGC(단계 6.1)
        (Box::new(ink_platform_windows::wgc_window::WgcScreen::new()), Box::new(WindowsScreen), Box::new(WindowsScreen))
    }
    #[cfg(target_os = "macos")]
    {
        use ink_platform_macos::MacScreen;
        (Box::new(MacScreen), Box::new(MacScreen), Box::new(MacScreen))
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        (Box::new(NullScreen), Box::new(NullScreen), Box::new(NullScreen))
    }
}

/// 시험 전용: `SCREEN_INK_QA_CAPTURABLE=1`이면 섬·팝오버·확대 HUD·녹화 꺾쇠를 캡처에서 빼지 않는다 —
/// 캡처 제외 창의 겉모습(크기·색·위치)을 스크린숏으로 판정하려고. 기본(변수 없음)은 늘 뺀다.
pub(crate) fn qa_capturable() -> bool {
    std::env::var("SCREEN_INK_QA_CAPTURABLE").is_ok_and(|v| v == "1")
}

/// 섬·팝오버는 캡처·녹화에 안 찍힌다(R-UI-5, S11).
fn exclude_from_capture<R: Runtime>(app: &AppHandle<R>, label: &str) {
    if qa_capturable() {
        log::warn!("QA: {label} stays capturable (SCREEN_INK_QA_CAPTURABLE=1)");
        return;
    }
    #[cfg(windows)]
    if let Some(w) = app.get_webview_window(label) {
        if let Ok(h) = w.hwnd() {
            if !ink_platform_windows::events::exclude_from_capture(h.0 as isize, true) {
                log::info!("exclude from capture not available for {label}");
            }
        }
    }
    #[cfg(target_os = "macos")]
    if let Some(w) = app.get_webview_window(label) {
        if !w.ns_window().is_ok_and(ink_platform_macos::window::exclude_from_capture) {
            log::info!("exclude from capture not available for {label}");
        }
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let _ = (app, label);
}

/// 어댑터가 없는 곳(Windows·맥 밖) — 아무 앱도 없다고 본다.
#[cfg(all(not(windows), not(target_os = "macos")))]
struct NullProbe;

#[cfg(all(not(windows), not(target_os = "macos")))]
impl SystemProbe for NullProbe {
    fn running_apps(&self) -> Vec<String> {
        Vec::new()
    }

    fn live_bindings(&self) -> Option<Vec<LiveBinding>> {
        Some(Vec::new())
    }
}

fn probe() -> Box<dyn SystemProbe> {
    #[cfg(windows)]
    {
        Box::new(ink_platform_windows::WindowsProbe::new())
    }
    #[cfg(target_os = "macos")]
    {
        Box::new(ink_platform_macos::MacProbe)
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        Box::new(NullProbe)
    }
}

fn light_taskbar() -> bool {
    #[cfg(windows)]
    {
        ink_platform_windows::taskbar_is_light()
    }
    #[cfg(target_os = "macos")]
    {
        ink_platform_macos::events::menu_bar_is_light()
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        false
    }
}

// ───────────────────────── 트레이 · 창 ─────────────────────────

fn tray_image(mode: TrayMode, light: bool) -> Image<'static> {
    let (rgba, w, h) = tray_art::render(mode, light);
    Image::new_owned(rgba, w, h)
}

fn tooltip_for(lang: Lang, hotkeys_enabled: bool, conflicts: usize, pinned_count: u32) -> String {
    let mut t = tr_for(lang, "common.appTitle");
    if !hotkeys_enabled {
        t.push_str(" · ");
        t.push_str(&tr_for(lang, "plugin.tray.paused"));
    } else if conflicts == 1 {
        t.push_str(" · ");
        t.push_str(&tr_for(lang, "plugin.tray.conflicts.one"));
    } else if conflicts > 1 {
        t.push_str(" · ");
        t.push_str(&trf_for(lang, "plugin.tray.conflicts.other", &[("n", &conflicts)]));
    }
    if pinned_count == 1 {
        t.push_str(" · ");
        t.push_str(&tr_for(lang, "plugin.tray.topmost.one"));
    } else if pinned_count > 1 {
        t.push_str(" · ");
        t.push_str(&trf_for(lang, "plugin.tray.topmost.other", &[("n", &pinned_count)]));
    }
    t
}

fn tooltip(state: &InkState) -> String {
    tooltip_for(state_lang(state), state.hotkeys_enabled, state.conflicts.count, state.pinned_count)
}

fn set_tray_icon<R: Runtime>(app: &AppHandle<R>, mode: TrayMode, light: bool) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_icon(Some(tray_image(mode, light)));
    }
}

fn refresh_window_titles<R: Runtime>(app: &AppHandle<R>, lang: Lang) {
    for (label, key) in [
        (POPOVER, "plugin.window.popover"),
        (ISLAND, "plugin.window.island"),
        (CAPTURE_TOAST, "plugin.window.captureToast"),
        (pin_toolbar::PIN_TOOLBAR, "plugin.window.pinToolbar"),
        (SETTINGS, "plugin.window.settings"),
        (WIZARD, "plugin.window.wizard"),
        (UPDATE, "plugin.window.update"),
        (rec_frame::REC_FRAME, "plugin.window.recFrame"),
        (zoom_hud::LABEL, "plugin.window.zoomHud"),
    ] {
        if let Some(w) = app.get_webview_window(label) {
            let _ = w.set_title(&tr_for(lang, key));
        }
    }
    for (label, w) in app.webview_windows() {
        if overlay::is_overlay_label(&label) {
            let _ = w.set_title(&tr_for(lang, "plugin.window.overlay"));
        } else if label.starts_with(pins::PREFIX) {
            let _ = w.set_title(&tr_for(lang, "plugin.window.pin"));
        } else if label.starts_with(timer::PREFIX) {
            let _ = w.set_title(&tr_for(lang, "plugin.window.timer"));
        }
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

fn overlap_area(a: PhysRect, b: PhysRect) -> i64 {
    a.intersect(&b).map_or(0, |r| i64::from(r.w) * i64::from(r.h))
}

/// 섬 웹뷰 창(`ink-island`)의 물리 픽셀 자리와 도킹 위치.
/// 상·하단 모두 본체 위쪽 `ISLAND_SHADOW_PAD_TOP(40pt)` + 좌우 `54pt` + 아래 `68pt` 여백을 확보한다.
/// 상단 도킹 시 `desired_body_y(work.y + 14pt)`에서 위로 `top_inset(40pt)` 올린 자리에 창을 놓아
/// 본체 위치와 히트박스를 그대로 유지하면서 위쪽 그림자 26pt 잘림도 함께 없앤다.
fn island_placement(monitor: &ink_domain::geometry::Monitor, avoid: Option<PhysRect>) -> (PhysRect, IslandDock) {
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
fn island_window_rect(monitor: &ink_domain::geometry::Monitor, avoid: Option<PhysRect>) -> PhysRect {
    island_placement(monitor, avoid).0
}

#[cfg(test)]
fn island_body_top_y(monitor: &ink_domain::geometry::Monitor, window: PhysRect) -> i32 {
    window.y + (ISLAND_SHADOW_PAD_TOP * monitor.scale).round() as i32
}

/// 모드 섬이나 활성 모드 위 일시 알림은 UI가 닫을 때까지 창을 유지하므로 8초 안전 숨김을 걸지 않는다.
fn should_schedule_island_fallback(kind: IslandKind, mode_active: bool) -> bool {
    kind != IslandKind::Mode && kind != IslandKind::End && !mode_active
}

/// 지정된 모니터 id에 섬을 핀 고정한다(LiveZoom ↔ ZoomDraw 멀티 모니터 점프 방지).
/// `monitor_id`가 없거나 해당 모니터를 찾지 못하면 커서 모니터로 폴백한다.
fn monitor_island_placement<R: Runtime>(app: &AppHandle<R>, monitor_id: Option<u32>, avoid: Option<PhysRect>) -> Option<(PhysRect, IslandDock)> {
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
fn cursor_island_placement<R: Runtime>(_app: &AppHandle<R>, avoid: Option<PhysRect>) -> Option<(PhysRect, IslandDock)> {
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

fn show_island<R: Runtime>(app: &AppHandle<R>, target: Option<PhysRect>, keep_open: bool) {
    let gen = app.state::<IslandGen>().0.fetch_add(1, Ordering::SeqCst) + 1;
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
        tokio::time::sleep(ISLAND_FALLBACK).await;
        hide_island_at(&app, gen);
    });
}

/// `"island.hidden"` 요청을 세대 CAS로 판정한다(매칭 시 증가된 새 세대 반환, 구세대 요청이면 `None`).
fn resolve_island_hidden_cas(gen_state: &AtomicU64, expected: Option<u64>) -> Option<u64> {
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

fn hide_island_at<R: Runtime>(app: &AppHandle<R>, generation: u64) {
    let h = app.clone();
    let _ = app.run_on_main_thread(move || {
        if h.state::<IslandGen>().0.load(Ordering::SeqCst) == generation {
            if let Some(window) = h.get_webview_window(ISLAND) {
                hide_island(&window);
            }
        }
    });
}

fn hide_island<R: Runtime>(window: &tauri::WebviewWindow<R>) {
    island_hit::hidden(window);
    #[cfg(not(windows))]
    let _ = window.hide();
    #[cfg(windows)]
    if let Ok(hwnd) = window.hwnd() {
        ink_platform_windows::events::set_window_shown(hwnd.0 as isize, false);
    }
}

/// 우측 하단 캡처 프리뷰 카드 창(`ink-capture-toast`)의 물리 픽셀 배치(`work_area` 우측 하단 16px 여백 + 그림자 여백).
fn capture_toast_placement(monitor: &ink_domain::geometry::Monitor) -> PhysRect {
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

fn capture_toast_fallback_ms(duration: &str, morphed: bool) -> Option<u64> {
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

fn resolve_capture_toast_placement<R: Runtime>(_app: &AppHandle<R>, monitor_id: Option<u32>) -> Option<PhysRect> {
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

fn show_capture_toast<R: Runtime>(app: &AppHandle<R>, target: Option<PhysRect>, duration: &str, morphed: bool, toast_id: u64) {
    let st = app.state::<CaptureToastState>();
    st.active_id.store(toast_id, Ordering::SeqCst);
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

fn hide_capture_toast_at<R: Runtime>(app: &AppHandle<R>, generation: u64, clear_id: Option<u64>) {
    let h = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(st) = h.try_state::<CaptureToastState>() {
            if st.gen.load(Ordering::SeqCst) == generation {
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
fn place_island<R: Runtime>(w: &tauri::WebviewWindow<R>, target: Option<PhysRect>) {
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

fn build_static_windows<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let dark = chrome::is_dark_for_app(app);
    let mut pop_builder = app_window(app, POPOVER, WebviewUrl::App("index.html?view=popover".into()))
        .title(tr(app, "plugin.window.popover"))
        // 네이티브 라운드+그림자(Class A): 창 = 카드 영역(Windows 불투명 · macOS AppKit 레이어 라운드)
        .inner_size(252.0, 440.0)
        .resizable(false)
        .decorations(false)
        .shadow(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false);
    #[cfg(target_os = "macos")]
    {
        pop_builder = pop_builder
            .transparent(true)
            .accept_first_mouse(true)
            .tabbing_identifier(ink_platform_macos::window::PANEL_KEY_TAG);
    }
    #[cfg(not(target_os = "macos"))]
    {
        pop_builder = pop_builder.transparent(false);
    }
    let popover = pop_builder.build()?;
    chrome::apply_class_a(&popover, true, dark);
    let handle = app.clone();
    popover.on_window_event(move |e| {
        #[cfg(target_os = "macos")]
        if matches!(e, WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }) {
            anchor_popover(&handle);
            if let Some(w) = handle.get_webview_window(POPOVER) {
                chrome::invalidate_macos_shadow(&w);
            }
        }
        #[cfg(windows)]
        if matches!(e, WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }) {
            if let Some(w) = handle.get_webview_window(POPOVER) {
                if w.is_visible().unwrap_or(false) {
                    if let Some(tray_rect) = *handle.state::<PopoverAnchorWin>().0.lock().unwrap_or_else(|e| e.into_inner()) {
                        place_popover_near(&w, tray_rect);
                    }
                }
            }
        }
        if let WindowEvent::Focused(false) = e {
            if let Some(w) = handle.get_webview_window(POPOVER) {
                let _ = w.hide();
            }
            *handle.state::<PopoverClock>().0.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
        }
    });

    let island_builder = app_window(app, ISLAND, WebviewUrl::App("index.html?view=island".into()))
        .title(tr(app, "plugin.window.island"))
        .inner_size(ISLAND_SIZE.0, ISLAND_SIZE.1)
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
    let island_builder = island_builder.tabbing_identifier(ink_platform_macos::window::PANEL_NOKEY_TAG);
    let island = island_builder.build()?;
    chrome::apply_class_b(&island, true);
    island_hit::install(&island)?;
    #[cfg(windows)]
    // 웹뷰는 한 번 켜 놓고 최상위 창만 Win32로 보이거나 숨긴다. Tauri show는 뒤에 다시 열 때 포커스를 가져간다.
    island.with_webview(|view| unsafe {
        if let Err(e) = view.controller().SetIsVisible(true) {
            log::warn!("섬 웹뷰 표시 준비 실패: {e}");
        }
    })?;

    let toast_builder = app_window(app, CAPTURE_TOAST, WebviewUrl::App("index.html?view=capture-toast".into()))
        .title(tr(app, "plugin.window.captureToast"))
        .inner_size(CAPTURE_TOAST_SIZE.0, CAPTURE_TOAST_SIZE.1)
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
    let toast_builder = toast_builder.tabbing_identifier(ink_platform_macos::window::PANEL_NOKEY_TAG);
    let capture_toast = toast_builder.build()?;
    chrome::apply_class_b(&capture_toast, true);
    island_hit::install_for(&capture_toast, "screen-ink://capture-toast-bounds")?;
    #[cfg(windows)]
    capture_toast.with_webview(|view| unsafe {
        if let Err(e) = view.controller().SetIsVisible(true) {
            log::warn!("캡처 토스트 웹뷰 표시 준비 실패: {e}");
        }
    })?;
    pin_toolbar::build(app)?;
    rec_frame::build(app)?;
    Ok(())
}

/// 트레이 팝오버가 지금 보이는 중이거나 막 포커스를 잃어 닫힌 직후(250 ms)인지 확인한다.
fn popover_active_or_just_closed<R: Runtime>(app: &AppHandle<R>) -> bool {
    let visible_on_space = app.get_webview_window(POPOVER).is_some_and(|w| {
        let visible = w.is_visible().unwrap_or(false);
        #[cfg(target_os = "macos")]
        let on_space = w.ns_window().is_ok_and(ink_platform_macos::window::on_active_space);
        #[cfg(not(target_os = "macos"))]
        let on_space = true;
        visible && on_space
    });
    if visible_on_space {
        return true;
    }
    app.state::<PopoverClock>()
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .is_some_and(|t| t.elapsed() < Duration::from_millis(250))
}

/// 트레이 팝오버 열기·닫기. 위치: Windows = 아이콘 위(작업 표시줄이 위면 아래), 맥 = 메뉴 막대 아이콘 바로 아래.
fn toggle_popover<R: Runtime>(app: &AppHandle<R>, tray_rect: Rect) {
    #[cfg(windows)]
    let clicked = std::time::Instant::now();
    let Some(w) = app.get_webview_window(POPOVER) else { return };
    let visible = w.is_visible().unwrap_or(false);
    // 맥: 다른 Space(전체 화면 앱 등)에서 "보임"으로 남은 팝오버는 숨기지 않고 지금 Space로 데려온다(R2-BUG-TRAY-3)
    #[cfg(target_os = "macos")]
    let on_space = w.ns_window().is_ok_and(ink_platform_macos::window::on_active_space);
    #[cfg(not(target_os = "macos"))]
    let on_space = true;
    if visible && on_space {
        log::info!("tray click: hide (visible on this space)");
        let _ = w.hide();
        return;
    }
    let just_closed = app.state::<PopoverClock>().0.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|t| t.elapsed() < Duration::from_millis(250));
    if just_closed {
        log::info!("tray click: ignored (closed {} ms ago)", app.state::<PopoverClock>().0.lock().unwrap_or_else(|e| e.into_inner()).map_or(0, |t| t.elapsed().as_millis()));
        return;
    }
    #[cfg(windows)]
    {
        *app.state::<PopoverAnchorWin>().0.lock().unwrap_or_else(|e| e.into_inner()) = Some(tray_rect);
    }
    // 맥: tray-icon 사각형은 OS/Tauri 위치 표현(Logical vs Physical)을 안전하게 포인트로 정규화한다
    #[cfg(target_os = "macos")]
    {
        let cursor = ink_platform_macos::display::cursor_pt();
        let space = ink_platform_macos::space();
        let icon = match (tray_rect.position, tray_rect.size) {
            (tauri::Position::Logical(p), tauri::Size::Logical(z)) => {
                ink_platform_macos::coords::RectF::new(p.x, p.y, z.width, z.height)
            }
            _ => {
                let scale = space.scale_for_rect(ink_platform_macos::coords::RectF::new(cursor.0, cursor.1, 1.0, 1.0));
                let p = tray_rect.position.to_physical::<f64>(scale);
                let z = tray_rect.size.to_physical::<f64>(scale);
                space.unscale_rect(p.x, p.y, z.width, z.height, Some(cursor))
            }
        };
        *app.state::<PopoverAnchor>().0.lock().unwrap_or_else(|e| e.into_inner()) = Some(icon);
        anchor_popover(app);
    }
    #[cfg(not(target_os = "macos"))]
    place_popover_near(&w, tray_rect);
    #[cfg(windows)]
    {
        let target = app.state::<Ink>().lock().foreground_for_tray();
        let state = app.state::<Mutex<TrayPinTarget>>();
        let mut saved = state.lock().unwrap_or_else(|e| e.into_inner());
        let pending = saved.pending.take();
        let before = saved.before_click.take();
        saved.opened = target.or(before).or(pending);
    }
    let dark = {
        let ink = app.state::<Ink>();
        let mut s = ink.lock();
        s.refresh_environment();
        let st = s.state();
        let dark = chrome::resolve_dark(&st.theme);
        let _ = app.emit_to(POPOVER, EVT_STATE, &st);
        dark
    };
    chrome::apply_class_a(&w, true, dark);
    // 맥: 활성화하지 않는 패널을 지금 Space(전체 화면 앱 포함)에 올리고 키 창으로만 — 앱을 활성화하면 Space가 넘어간다.
    // Tauri `show()`는 부르지 않는다(층·순서를 다시 써 전체 화면 창 뒤로 갈 수 있다 — R2-BUG-TRAY-4). 창 보임은 NSWindow가 판단한다.
    // 클릭마다 판단 근거를 한 줄 남긴다(R2-BUG-TRAY-1 — 숫자·참거짓만): 재발하면 이 줄로 가설을 가린다.
    #[cfg(target_os = "macos")]
    if let Ok(ns) = w.ns_window() {
        use ink_platform_macos::window as mw;
        let active_before = mw::app_active();
        mw::order_front(ns);
        mw::make_key(ns);
        log::info!(
            "tray click: show (was visible {visible}, on space {on_space}, app active {active_before}->{}, key {}, on space now {}, level {})",
            mw::app_active(),
            mw::is_key(ns),
            mw::on_active_space(ns),
            mw::level(ns)
        );
        return;
    }
    let shown = w.show();
    #[cfg(windows)]
    if shown.is_ok() {
        // 표시 직후 유효해진 DWMWA_EXTENDED_FRAME_BOUNDS 기준으로 보이는 테두리(V)를 최종 수렴시킨다.
        place_popover_near(&w, tray_rect);
        log::info!("트레이 팝오버 표시 [{:.1} ms]", clicked.elapsed().as_secs_f64() * 1000.0);
    }
    let _ = shown;
    let _ = w.set_focus();
}

/// 트레이 아이콘 위(작업 표시줄이 위면 아래)에 보이는 테두리(V) 기준으로 정렬한다(Windows).
#[cfg(windows)]
fn place_popover_near<R: Runtime>(w: &tauri::WebviewWindow<R>, tray_rect: Rect) {
    use ink_platform_windows::chrome::{compute_popover_origin, frame_metrics, FrameMetrics};

    let scale_hint = w.scale_factor().unwrap_or(1.0);
    let pos = tray_rect.position.to_physical::<i32>(scale_hint);
    let size = tray_rect.size.to_physical::<i32>(scale_hint);
    let tray = PhysRect::new(pos.x, pos.y, size.width.max(1), size.height.max(1));
    let center = ink_domain::geometry::PhysPoint { x: tray.x + tray.w / 2, y: tray.y + tray.h / 2 };

    let layout = ink_platform_windows::screen::monitor_layout();
    let (work, scale) = if let Some(m) = layout.monitor_at(center).or_else(|| layout.nearest(center)) {
        (m.work, m.scale)
    } else if let Ok(Some(m)) = w.monitor_from_point(f64::from(center.x), f64::from(center.y)) {
        let wa = m.work_area();
        (PhysRect::new(wa.position.x, wa.position.y, wa.size.width as i32, wa.size.height as i32), m.scale_factor())
    } else {
        return;
    };
    let gap = (6.0 * scale).round() as i32;
    let Ok(hwnd) = w.hwnd() else { return };
    for _ in 0..2 {
        let metrics = frame_metrics(hwnd.0 as isize).or_else(|| {
            let op = w.outer_position().ok()?;
            let os = w.outer_size().ok()?;
            let r = PhysRect::new(op.x, op.y, os.width as i32, os.height as i32);
            Some(FrameMetrics { window: r, visible: r, client: r })
        });
        let Some(metrics) = metrics else { break };
        let (x, y) = compute_popover_origin(tray, work, metrics, gap);
        if x == metrics.window.x && y == metrics.window.y {
            break;
        }
        let _ = w.set_position(PhysicalPosition::new(x, y));
    }
}

#[cfg(all(not(windows), not(target_os = "macos")))]
fn place_popover_near<R: Runtime>(w: &tauri::WebviewWindow<R>, tray_rect: Rect) {
    let scale = w.scale_factor().unwrap_or(1.0);
    let pos = tray_rect.position.to_physical::<i32>(scale);
    let size = tray_rect.size.to_physical::<i32>(scale);
    if let Ok(win) = w.outer_size() {
        let (ww, wh) = (win.width as i32, win.height as i32);
        let gap = (6.0 * scale).round() as i32;
        let ideal_x = pos.x + size.width / 2 - ww / 2;
        let mut ideal_y = pos.y - wh - gap;
        if let Ok(Some(m)) = w.monitor_from_point(pos.x as f64, pos.y as f64) {
            let wa = m.work_area();
            let (left, top) = (wa.position.x, wa.position.y);
            let (right, bottom) = (left + wa.size.width as i32, top + wa.size.height as i32);
            if ideal_y < top {
                ideal_y = pos.y + size.height + gap;
            }
            let min_x = left + gap;
            let max_x = right - ww - gap;
            let x = if min_x <= max_x {
                ideal_x.clamp(min_x, max_x)
            } else if left <= right - ww {
                ideal_x.clamp(left, right - ww)
            } else {
                left
            };
            let y = if top <= bottom - wh { ideal_y.clamp(top, bottom - wh) } else { top };
            let _ = w.set_position(PhysicalPosition::new(x, y));
            return;
        }
        let _ = w.set_position(PhysicalPosition::new(ideal_x, ideal_y));
    }
}

#[derive(Default)]
struct DebounceState {
    deadline: Option<Instant>,
    gen: u64,
    seq: u64,
}

#[derive(Default)]
struct SettingsTrackerState {
    generation: u64,
    onboarding_gen: Option<u64>,
    debounce_seq: u64,
    restoring: bool,
    closing: bool,
    reopen_on_destroy: Option<bool>,
    pending_display_reconcile: bool,
    last_normal: Option<SettingsWindowLayout>,
    pending: Option<SettingsWindowLayout>,
    last_persisted: Option<SettingsWindowLayout>,
    last_min_size: Option<(f64, f64)>,
    frame_insets_phys: (i32, i32),
    cached_monitors: Option<MonitorLayout>,
    worker_started: bool,
}

/// 설정 창(`ink-settings`)의 리사이즈·이동 단일 디바운스 워커, 세대 토큰, 정상 프레임 기억.
#[derive(Default)]
struct SettingsTracker {
    inner: Mutex<SettingsTrackerState>,
    debounce: Arc<(Mutex<DebounceState>, Condvar)>,
}

fn current_monitors() -> MonitorLayout {
    #[cfg(windows)]
    {
        ink_platform_windows::screen::monitor_layout()
    }
    #[cfg(target_os = "macos")]
    {
        ink_platform_macos::space().layout()
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        MonitorLayout::default()
    }
}

fn monitors_for_settings<R: Runtime>(app: &AppHandle<R>, refresh: bool) -> MonitorLayout {
    if !refresh {
        if let Some(tracker) = app.try_state::<SettingsTracker>() {
            let st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(ref cached) = st.cached_monitors {
                return cached.clone();
            }
        }
    }
    let fresh = current_monitors();
    if let Some(tracker) = app.try_state::<SettingsTracker>() {
        let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
        st.cached_monitors = Some(fresh.clone());
    }
    fresh
}

fn schedule_settings_debounce<R: Runtime>(app: &AppHandle<R>, gen: u64, seq: u64) {
    let Some(tracker) = app.try_state::<SettingsTracker>() else { return };
    {
        let (lock, cvar) = &*tracker.debounce;
        let mut slot = lock.lock().unwrap_or_else(|e| e.into_inner());
        slot.deadline = Some(Instant::now() + Duration::from_millis(300));
        slot.gen = gen;
        slot.seq = seq;
        cvar.notify_one();
    }
    let need_spawn = {
        let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
        if st.worker_started {
            false
        } else {
            st.worker_started = true;
            true
        }
    };
    if need_spawn {
        let deb = Arc::clone(&tracker.debounce);
        let h = app.clone();
        std::thread::spawn(move || {
            let (lock, cvar) = &*deb;
            loop {
                let (gen, seq) = {
                    let mut slot = lock.lock().unwrap_or_else(|e| e.into_inner());
                    loop {
                        match slot.deadline {
                            None => slot = cvar.wait(slot).unwrap_or_else(|e| e.into_inner()),
                            Some(dl) => {
                                let now = Instant::now();
                                if now >= dl {
                                    slot.deadline = None;
                                    break (slot.gen, slot.seq);
                                }
                                let (next, _) = cvar.wait_timeout(slot, dl - now).unwrap_or_else(|e| e.into_inner());
                                slot = next;
                            }
                        }
                    }
                };
                let h_flush = h.clone();
                if h.run_on_main_thread(move || flush_settings_layout(&h_flush, Some(gen), Some(seq))).is_err() {
                    break;
                }
            }
        });
    }
}

fn read_settings_outer<R: Runtime>(w: &tauri::WebviewWindow<R>) -> Option<(PhysPoint, (u32, u32))> {
    #[cfg(target_os = "macos")]
    if let Ok(ns) = w.ns_window() {
        let space = ink_platform_macos::space();
        if let Some(r) = ink_platform_macos::window::frame_phys(ns, &space) {
            if r.w > 0 && r.h > 0 {
                return Some((PhysPoint { x: r.x, y: r.y }, (r.w as u32, r.h as u32)));
            }
        }
    }
    let pos = w.outer_position().ok()?;
    let size = w.outer_size().ok()?;
    Some((PhysPoint { x: pos.x, y: pos.y }, (size.width, size.height)))
}

fn position_settings_window<R: Runtime>(w: &tauri::WebviewWindow<R>, rect: PhysRect) {
    #[cfg(target_os = "macos")]
    if let Ok(ns) = w.ns_window() {
        let space = ink_platform_macos::space();
        if ink_platform_macos::window::place_rect(ns, &space, rect) {
            return;
        }
    }
    let _ = w.set_position(PhysicalPosition::new(rect.x, rect.y));
}

#[cfg(windows)]
fn windows_placement_flags<R: Runtime>(w: &tauri::WebviewWindow<R>) -> Option<(bool, bool)> {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowPlacement, WINDOWPLACEMENT, SW_SHOWMAXIMIZED, SW_SHOWMINIMIZED};
    let raw = w.hwnd().ok()?;
    let mut wp = WINDOWPLACEMENT {
        length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
        ..Default::default()
    };
    unsafe { GetWindowPlacement(HWND(raw.0), &mut wp) }.ok()?;
    let is_min = wp.showCmd == SW_SHOWMINIMIZED.0 as u32;
    let is_max = wp.showCmd == SW_SHOWMAXIMIZED.0 as u32;
    Some((is_min, is_max))
}

fn sync_settings_min_size<R: Runtime>(app: &AppHandle<R>, w: &tauri::WebviewWindow<R>) {
    let monitors = monitors_for_settings(app, false);
    let target = read_settings_outer(w)
        .and_then(|(pos, size)| {
            let center = PhysPoint {
                x: pos.x.saturating_add((size.0 / 2) as i32),
                y: pos.y.saturating_add((size.1 / 2) as i32),
            };
            monitors.nearest(center)
        })
        .or_else(|| monitors.primary());
    let Some(mon) = target else { return };
    let next_min = window_layout::effective_min_size(mon.work, mon.scale);
    if let Some(tracker) = app.try_state::<SettingsTracker>() {
        let st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
        if st.last_min_size == Some(next_min) {
            return;
        }
    }
    if w.set_min_size(Some(tauri::LogicalSize::new(next_min.0, next_min.1))).is_ok() {
        if let Some(tracker) = app.try_state::<SettingsTracker>() {
            let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
            st.last_min_size = Some(next_min);
        }
    }
}

fn capture_settings_snapshot<R: Runtime>(
    w: &tauri::WebviewWindow<R>,
    monitors: &MonitorLayout,
    prev_normal: Option<&SettingsWindowLayout>,
) -> Option<(SettingsWindowLayout, Option<(i32, i32)>)> {
    if w.is_minimized().ok()? {
        return None;
    }
    let base_max = w.is_maximized().ok()?;
    #[cfg(windows)]
    let maximized = if let Some((wp_min, wp_max)) = windows_placement_flags(w) {
        if wp_min {
            return None;
        }
        base_max || wp_max
    } else {
        base_max
    };
    #[cfg(not(windows))]
    let maximized = base_max;
    let (outer_pos, outer_size) = read_settings_outer(w)?;
    let inner = w.inner_size().ok()?;
    let window_scale = w.scale_factor().ok()?;
    let insets = if !maximized {
        Some((
            outer_size.0.saturating_sub(inner.width) as i32,
            outer_size.1.saturating_sub(inner.height) as i32,
        ))
    } else {
        None
    };
    let layout = window_layout::capture_layout(
        outer_pos,
        (inner.width, inner.height),
        outer_size,
        window_scale,
        maximized,
        monitors,
        prev_normal,
    )?;
    Some((layout, insets))
}

fn record_settings_snapshot<R: Runtime>(app: &AppHandle<R>, w: &tauri::WebviewWindow<R>, expected_gen: u64, debounce: bool) -> bool {
    let Some(tracker) = app.try_state::<SettingsTracker>() else { return false };
    let prev_normal = {
        let st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
        if st.generation != expected_gen {
            return false;
        }
        st.last_normal.clone()
    };
    let monitors = monitors_for_settings(app, false);
    let Some((snap, insets)) = capture_settings_snapshot(w, &monitors, prev_normal.as_ref()) else {
        return false;
    };
    let seq_to_schedule = {
        let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
        if st.generation != expected_gen {
            return false;
        }
        if let Some(ins) = insets {
            st.frame_insets_phys = ins;
        }
        if !snap.maximized {
            st.last_normal = Some(snap.clone());
        }
        if st.pending.as_ref() == Some(&snap) || (st.pending.is_none() && st.last_persisted.as_ref() == Some(&snap)) {
            return false;
        }
        st.pending = Some(snap);
        st.debounce_seq = st.debounce_seq.wrapping_add(1);
        st.debounce_seq
    };
    if debounce {
        schedule_settings_debounce(app, expected_gen, seq_to_schedule);
    }
    true
}

fn flush_settings_layout<R: Runtime>(app: &AppHandle<R>, expected_gen: Option<u64>, expected_seq: Option<u64>) {
    let Some(tracker) = app.try_state::<SettingsTracker>() else { return };
    let candidate = {
        let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
        if expected_gen.is_some_and(|g| st.generation != g) {
            return;
        }
        if expected_seq.is_some_and(|s| st.debounce_seq != s) {
            return;
        }
        let Some(layout) = st.pending.take() else { return };
        if st.last_persisted.as_ref() == Some(&layout) {
            return;
        }
        layout
    };
    let outcome = if let Some(ink) = app.try_state::<Ink>() {
        ink.lock().save_settings_window_layout(candidate.clone())
    } else {
        return;
    };
    let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
    if expected_gen.map_or(true, |g| st.generation == g) {
        match outcome {
            WindowLayoutSave::Saved | WindowLayoutSave::Unchanged => {
                st.last_persisted = Some(candidate);
            }
            WindowLayoutSave::Readonly => {
                st.last_persisted = Some(candidate);
            }
            WindowLayoutSave::Failed => {
                if st.pending.is_none() {
                    st.pending = Some(candidate);
                }
            }
        }
    }
}

pub(crate) fn capture_and_flush_settings<R: Runtime>(app: &AppHandle<R>) {
    let Some(w) = app.get_webview_window(SETTINGS) else { return };
    let Some(tracker) = app.try_state::<SettingsTracker>() else { return };
    let gen = {
        let st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
        st.generation
    };
    if w.is_visible().unwrap_or(false) {
        let _ = record_settings_snapshot(app, &w, gen, false);
    }
    flush_settings_layout(app, Some(gen), None);
}

fn reconcile_settings_window_on_display_change<R: Runtime>(app: &AppHandle<R>) {
    let monitors = monitors_for_settings(app, true);
    let Some(w) = app.get_webview_window(SETTINGS) else { return };
    if w.is_minimized().unwrap_or(false) || !w.is_visible().unwrap_or(false) {
        if let Some(tracker) = app.try_state::<SettingsTracker>() {
            let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
            st.pending_display_reconcile = true;
        }
        return;
    }
    let insets = if let Some(tracker) = app.try_state::<SettingsTracker>() {
        let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
        st.pending_display_reconcile = false;
        st.frame_insets_phys
    } else {
        (0, 0)
    };
    sync_settings_min_size(app, &w);
    let Some((pos, size)) = read_settings_outer(&w) else { return };
    let current_outer = PhysRect::new(pos.x, pos.y, size.0 as i32, size.1 as i32);
    if let Some(next_rect) = window_layout::ensure_visible_on_display_change(current_outer, &monitors, insets) {
        if w.is_maximized().unwrap_or(false) {
            let _ = w.unmaximize();
        }
        position_settings_window(&w, next_rect);
        if next_rect.w != current_outer.w || next_rect.h != current_outer.h {
            let inner_w = (next_rect.w - insets.0.max(0)).max(1) as u32;
            let inner_h = (next_rect.h - insets.1.max(0)).max(1) as u32;
            let _ = w.set_size(tauri::PhysicalSize::new(inner_w, inner_h));
        }
    }
}

/// 설정 창(S02~S05). 이미 있으면 앞으로(05 §11-1 단일 창).
pub fn open_settings<R: Runtime>(app: &AppHandle<R>) {
    open_settings_with(app, false);
}

/// 단일 인스턴스 중복 실행 콜백: 실행 중인 채널(Store vs 일반)과 다른 채널이 켜지려 하면 공존 안내 후 설정 창을 연다.
pub fn handle_second_instance<R: Runtime>(app: &AppHandle<R>, argv: &[String]) {
    #[cfg(windows)]
    {
        let second_is_store = argv
            .first()
            .is_some_and(|p| p.to_ascii_lowercase().contains("\\windowsapps\\"));
        let current_is_store = app.state::<Ink>().lock().install_channel().is_packaged();
        if !argv.is_empty() && second_is_store != current_is_store {
            let msg = tr(app, "update.coexistenceNotice");
            let h = app.clone();
            let _ = app.run_on_main_thread(move || {
                h.state::<Ink>().lock().island(IslandEvent::new(IslandKind::Info, msg));
            });
        }
    }
    #[cfg(not(windows))]
    let _ = argv;
    if let Some(w) = app.get_webview_window(WIZARD) {
        let dark = chrome::is_dark_for_app(app);
        #[cfg(target_os = "macos")]
        {
            let w2 = w.clone();
            let _ = app.run_on_main_thread(move || {
                chrome::apply_class_a(&w2, false, dark);
                let _ = w2.unminimize();
                let _ = w2.show();
                let _ = w2.set_focus();
            });
        }
        #[cfg(not(target_os = "macos"))]
        {
            chrome::apply_class_a(&w, false, dark);
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
        }
        return;
    }
    open_settings(app);
}

fn wizard_window_size<R: Runtime>(app: &AppHandle<R>) -> (f64, f64, f64, f64) {
    let layout = monitors_for_settings(app, true);
    if let Some(m) = layout.primary() {
        let scale = m.scale.max(1.0);
        let avail_w = (f64::from(m.work.w) / scale).max(640.0);
        let avail_h = (f64::from(m.work.h) / scale).max(480.0);
        let w = 1000.0_f64.min(avail_w * 0.92).max(820.0_f64.min(avail_w)).round();
        let h = 640.0_f64.min(avail_h * 0.92).max(560.0_f64.min(avail_h)).round();
        let min_w = 820.0_f64.min(w);
        let min_h = 560.0_f64.min(h);
        (w, h, min_w, min_h)
    } else {
        (1000.0, 640.0, 820.0, 560.0)
    }
}

/// 독립 시작 마법사 창(`ink-wizard`, 1000×640 · 작은 화면 92% 클램프)을 열거나 앞으로 가져온다.
fn open_wizard_window<R: Runtime>(app: &AppHandle<R>, start_step: u8, replay: bool) {
    if let Some(p) = app.get_webview_window(POPOVER) {
        let _ = p.hide();
    }
    let step = start_step.min(5);
    let dark = chrome::is_dark_for_app(app);
    if let Some(w) = app.get_webview_window(WIZARD) {
        update::set_onboarding_open(app, true);
        let _ = app.emit_to(WIZARD, EVT_WIZARD_REPLAY, serde_json::json!({ "step": step, "replay": replay }));
        #[cfg(target_os = "macos")]
        {
            let w2 = w.clone();
            let _ = app.run_on_main_thread(move || {
                chrome::apply_class_a(&w2, false, dark);
                let _ = w2.unminimize();
                let _ = w2.show();
                let _ = w2.set_focus();
            });
        }
        #[cfg(not(target_os = "macos"))]
        {
            chrome::apply_class_a(&w, false, dark);
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
        }
        return;
    }

    let (w_logical, h_logical, min_w, min_h) = wizard_window_size(app);
    let url = format!("index.html?view=wizard&step={step}&replay={}", if replay { 1 } else { 0 });
    let mut builder = app_window(app, WIZARD, WebviewUrl::App(url.into()))
        .title(tr(app, "plugin.window.wizard"))
        .inner_size(w_logical, h_logical)
        .min_inner_size(min_w, min_h)
        .resizable(true)
        .minimizable(true)
        .maximizable(false)
        .decorations(false)
        .shadow(true)
        .visible(false)
        .center();
    #[cfg(target_os = "macos")]
    {
        builder = builder.transparent(true);
    }
    #[cfg(not(target_os = "macos"))]
    {
        builder = builder.transparent(false);
    }

    match builder.build() {
        Ok(win) => {
            update::set_onboarding_open(app, true);
            let h = app.clone();
            win.on_window_event(move |e| {
                if matches!(e, WindowEvent::Focused(false) | WindowEvent::CloseRequested { .. } | WindowEvent::Destroyed) {
                    let h2 = h.clone();
                    let _ = h.run_on_main_thread(move || {
                        if let Some(ink) = h2.try_state::<Ink>() {
                            ink.lock().end_shortcut_capture();
                        }
                        update::set_shortcut_capture(&h2, false);
                    });
                }
                match e {
                    WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                        #[cfg(target_os = "macos")]
                        if let Some(w_cur) = h.get_webview_window(WIZARD) {
                            chrome::invalidate_macos_shadow(&w_cur);
                        }
                    }
                    WindowEvent::CloseRequested { .. } => {
                        update::set_onboarding_open(&h, false);
                    }
                    WindowEvent::Destroyed => {
                        update::set_onboarding_open(&h, false);
                        if let Some(sls) = h.try_state::<surfaces::SelfLayoutStore>() {
                            sls.remove_label(WIZARD);
                        }
                    }
                    _ => {}
                }
            });

            #[cfg(target_os = "macos")]
            {
                let w2 = win.clone();
                let _ = app.run_on_main_thread(move || {
                    chrome::apply_class_a(&w2, false, dark);
                    let _ = w2.show();
                    let _ = w2.set_focus();
                });
            }
            #[cfg(not(target_os = "macos"))]
            {
                chrome::apply_class_a(&win, false, dark);
                let _ = win.show();
                let _ = win.set_focus();
            }
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || handle.state::<Ink>().lock().refresh_environment());
        }
        Err(e) => {
            update::set_onboarding_open(app, false);
            log::error!("wizard window: {e}");
        }
    }
}

/// `first_run`이면 첫 실행 시트(S06)를 위에 띄운다.
fn open_settings_with<R: Runtime>(app: &AppHandle<R>, first_run: bool) {
    if let Some(p) = app.get_webview_window(POPOVER) {
        let _ = p.hide();
    }
    let dark = chrome::is_dark_for_app(app);
    if let Some(w) = app.get_webview_window(SETTINGS) {
        let closing = if let Some(tracker) = app.try_state::<SettingsTracker>() {
            let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
            if st.closing {
                st.reopen_on_destroy = Some(first_run);
                true
            } else {
                false
            }
        } else {
            false
        };
        if closing {
            return;
        }
        let show_existing = move |win: &tauri::WebviewWindow<R>, app_h: &AppHandle<R>| {
            chrome::apply_class_a(win, false, dark);
            let _ = win.unminimize();
            let _ = win.show();
            let _ = win.set_focus();
            let need_reconcile = if let Some(tracker) = app_h.try_state::<SettingsTracker>() {
                tracker.inner.lock().unwrap_or_else(|e| e.into_inner()).pending_display_reconcile
            } else {
                false
            };
            if need_reconcile {
                reconcile_settings_window_on_display_change(app_h);
            }
            #[cfg(target_os = "macos")]
            crate::surfaces::sync_macos_app_surfaces(app_h);
        };
        #[cfg(target_os = "macos")]
        {
            let w2 = w.clone();
            let app2 = app.clone();
            let _ = app.run_on_main_thread(move || show_existing(&w2, &app2));
        }
        #[cfg(not(target_os = "macos"))]
        {
            show_existing(&w, app);
        }
        return;
    }
    let saved = app.try_state::<Ink>().and_then(|ink| ink.lock().settings_window_layout());
    let monitors = monitors_for_settings(app, true);
    let insets = if let Some(tracker) = app.try_state::<SettingsTracker>() {
        tracker.inner.lock().unwrap_or_else(|e| e.into_inner()).frame_insets_phys
    } else {
        (0, 0)
    };
    let placement = window_layout::resolve_placement(saved.as_ref(), &monitors, insets);

    let url = if first_run { "index.html?view=settings&first=1" } else { "index.html?view=settings" };
    let mut builder = app_window(app, SETTINGS, WebviewUrl::App(url.into()))
        .title(tr(app, "plugin.window.settings"))
        .inner_size(placement.inner_w_logical, placement.inner_h_logical)
        .min_inner_size(placement.min_w_logical, placement.min_h_logical)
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
    if placement.centered_fallback {
        builder = builder.center();
    }
    let built = builder.build();
    match built {
        Ok(w) => {
            let init_normal = saved.as_ref().map(|s| SettingsWindowLayout { maximized: false, ..s.clone() });
            let gen = if let Some(tracker) = app.try_state::<SettingsTracker>() {
                let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
                st.generation = st.generation.wrapping_add(1);
                let g = st.generation;
                st.onboarding_gen = first_run.then_some(g);
                st.debounce_seq = st.debounce_seq.wrapping_add(1);
                st.restoring = true;
                st.closing = false;
                st.reopen_on_destroy = None;
                st.pending_display_reconcile = false;
                st.last_normal = init_normal;
                st.last_persisted = saved;
                st.pending = None;
                st.last_min_size = Some((placement.min_w_logical, placement.min_h_logical));
                g
            } else {
                1
            };
            if first_run {
                update::set_onboarding_open(app, true);
            }

            // 녹화 중 설정 창이 뒤로 가거나 닫히면 전역 키를 바로 되살린다(R2-KEY-REC-2).
            // 창 표시·배치 전에 이벤트 리스너를 먼저 연결해 초기 복원·빠른 조작 이벤트를 빠뜨리지 않는다.
            let h = app.clone();
            w.on_window_event(move |e| {
                if matches!(e, WindowEvent::Focused(false) | WindowEvent::Destroyed | WindowEvent::CloseRequested { .. }) {
                    let h2 = h.clone();
                    let _ = h.run_on_main_thread(move || {
                        if let Some(ink) = h2.try_state::<Ink>() {
                            ink.lock().end_shortcut_capture();
                        }
                        update::set_shortcut_capture(&h2, false);
                    });
                }
                match e {
                    WindowEvent::Moved(_) | WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. } => {
                        #[cfg(target_os = "macos")]
                        if matches!(e, WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }) {
                            if let Some(win) = h.get_webview_window(SETTINGS) {
                                chrome::invalidate_macos_shadow(&win);
                            }
                        }
                        if matches!(e, WindowEvent::Moved(_) | WindowEvent::ScaleFactorChanged { .. }) {
                            if let Some(win) = h.get_webview_window(SETTINGS) {
                                sync_settings_min_size(&h, &win);
                            }
                        }
                        let Some(tracker) = h.try_state::<SettingsTracker>() else { return };
                        let (cur_gen, restoring) = {
                            let st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
                            (st.generation, st.restoring)
                        };
                        if restoring || cur_gen != gen {
                            return;
                        }
                        if let Some(win) = h.get_webview_window(SETTINGS) {
                            let _ = record_settings_snapshot(&h, &win, gen, true);
                        }
                    }
                    WindowEvent::CloseRequested { .. } => {
                        capture_and_flush_settings(&h);
                        let clear_onboarding = if let Some(tracker) = h.try_state::<SettingsTracker>() {
                            let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
                            if st.generation == gen {
                                st.closing = true;
                            }
                            if st.onboarding_gen == Some(gen) {
                                st.onboarding_gen = None;
                                true
                            } else {
                                false
                            }
                        } else {
                            false
                        };
                        if clear_onboarding && h.get_webview_window(WIZARD).is_none() {
                            update::set_onboarding_open(&h, false);
                        }
                        #[cfg(target_os = "macos")]
                        crate::surfaces::sync_macos_app_surfaces(&h);
                    }
                    WindowEvent::Destroyed => {
                        let (reopen, clear_onboarding) = if let Some(tracker) = h.try_state::<SettingsTracker>() {
                            let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
                            if st.generation == gen {
                                st.closing = false;
                                st.restoring = false;
                            }
                            let reopen = st.reopen_on_destroy.take();
                            let clear = if st.onboarding_gen == Some(gen) && reopen != Some(true) {
                                st.onboarding_gen = None;
                                true
                            } else {
                                false
                            };
                            (reopen, clear)
                        } else {
                            (None, false)
                        };
                        if let Some(sls) = h.try_state::<surfaces::SelfLayoutStore>() {
                            sls.remove_label(SETTINGS);
                        }
                        #[cfg(target_os = "macos")]
                        crate::surfaces::sync_macos_app_surfaces(&h);
                        if let Some(fr) = reopen {
                            let h_reopen = h.clone();
                            let _ = h.run_on_main_thread(move || open_settings_with(&h_reopen, fr));
                        } else if clear_onboarding && h.get_webview_window(WIZARD).is_none() {
                            update::set_onboarding_open(&h, false);
                        }
                    }
                    _ => {}
                }
            });

            #[cfg(target_os = "macos")]
            {
                let w2 = w.clone();
                let app2 = app.clone();
                let outer_rect = placement.outer_rect_phys;
                let centered = placement.centered_fallback;
                let maximized = placement.maximized;
                let _ = app.run_on_main_thread(move || {
                    chrome::apply_class_a(&w2, false, dark);
                    if !centered {
                        position_settings_window(&w2, outer_rect);
                    }
                    let _ = w2.show();
                    let _ = w2.set_focus();
                    if maximized {
                        let _ = w2.maximize();
                    }
                    crate::surfaces::sync_macos_app_surfaces(&app2);
                });
            }
            #[cfg(not(target_os = "macos"))]
            {
                chrome::apply_class_a(&w, false, dark);
                if !placement.centered_fallback {
                    position_settings_window(&w, placement.outer_rect_phys);
                    if !placement.maximized {
                        let _ = w.set_size(tauri::LogicalSize::new(placement.inner_w_logical, placement.inner_h_logical));
                    }
                }
                if placement.maximized {
                    let _ = w.maximize();
                }
                let _ = w.show();
                let _ = w.set_focus();
            }

            // 초기 위치·크기·최대화 적용 중 발생하는 OS 이벤트 유예 후 실제 창 상태를 한 번 확정 캡처한다.
            let settle_app = app.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(Duration::from_millis(150)).await;
                let settle_main = settle_app.clone();
                if settle_app
                    .run_on_main_thread(move || {
                        if let Some(tracker) = settle_main.try_state::<SettingsTracker>() {
                            let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
                            if st.generation != gen {
                                return;
                            }
                            st.restoring = false;
                        }
                        if let Some(win) = settle_main.get_webview_window(SETTINGS) {
                            sync_settings_min_size(&settle_main, &win);
                            let _ = record_settings_snapshot(&settle_main, &win, gen, true);
                        }
                    })
                    .is_err()
                {
                    if let Some(tracker) = settle_app.try_state::<SettingsTracker>() {
                        let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
                        if st.generation == gen {
                            st.restoring = false;
                        }
                    }
                }
            });

            let handle = app.clone();
            let _ = app.run_on_main_thread(move || handle.state::<Ink>().lock().begin_settings_session());
        }
        Err(e) => {
            if let Some(tracker) = app.try_state::<SettingsTracker>() {
                let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
                st.closing = false;
                if first_run {
                    st.onboarding_gen = None;
                }
            }
            if first_run {
                update::set_onboarding_open(app, false);
            }
            log::error!("settings window: {e}");
        }
    }
}

fn output_folder<R: Runtime>(app: &AppHandle<R>) -> Option<std::path::PathBuf> {
    let configured = app.state::<Ink>().lock().settings().str("output.folder").to_string();
    if !configured.is_empty() {
        return Some(configured.into());
    }
    app.path().picture_dir().ok().map(|p| p.join(APP_DIR))
}

/// 파일이면 그 파일을 고른 채로 폴더를 연다(맥 Finder `open -R`, Windows 셸 COM 선택). 폴더면 그 폴더.
pub(crate) fn reveal_path(path: &std::path::Path) -> bool {
    if !path.is_file() {
        open_folder(path);
        return path.exists();
    }
    #[cfg(windows)]
    {
        ink_platform_windows::shell::reveal_file(path);
        true
    }
    #[cfg(not(windows))]
    {
        #[cfg(target_os = "macos")]
        let r = std::process::Command::new("open").arg("-R").arg(path).spawn();
        #[cfg(not(target_os = "macos"))]
        let r = std::process::Command::new("xdg-open").arg(path.parent().unwrap_or(path)).spawn();
        match r {
            Ok(_) => true,
            Err(e) => {
                log::warn!("reveal failed: {e}");
                false
            }
        }
    }
}

/// 파일을 그 OS의 기본 앱으로 연다.
fn open_file(path: &std::path::Path) {
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(path).spawn();
    #[cfg(windows)]
    let r = std::process::Command::new("explorer")
        .arg(ink_platform_windows::shell::normalize_explorer_path(path))
        .spawn();
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(path).spawn();
    if let Err(e) = r {
        log::warn!("open file failed: {e}");
    }
}

fn open_folder(path: &std::path::Path) {
    let _ = std::fs::create_dir_all(path);
    #[cfg(windows)]
    let res = std::process::Command::new("explorer")
        .arg(ink_platform_windows::shell::normalize_explorer_path(path))
        .spawn();
    #[cfg(target_os = "macos")]
    let res = std::process::Command::new("open").arg(path).spawn();
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let res = std::process::Command::new("xdg-open").arg(path).spawn();
    if let Err(e) = res {
        log::warn!("open folder failed: {e}");
    }
}

/// 결과 섬 [판서로](3e-handoff) 동작 이름 — `InkClient.run('capture.toDraw')`.
const ACTION_TO_DRAW: &str = "capture.toDraw";

/// [판서로]가 쥔 정지 프레임(모니터 한 장, 4K ≈ 33 MB)을 30초 뒤에 놓는다(B §5, M3 대기 메모리).
/// 서비스 잠금을 쥔 채 불린다 — 여기서는 비동기 태스크만 예약하고, 놓기는 그 뒤 메인 스레드에서(새 결과면 서비스가 나이로 거른다).
fn release_capture_frame_later<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(ink_app::capture::CAPTURE_FRAME_TTL + Duration::from_millis(200)).await;
        let h = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Some(ink) = h.try_state::<Ink>() {
                if ink.lock().expire_capture_frame() {
                    log::debug!("capture frame released (to-draw idle)");
                }
            }
        });
    });
}

/// 주석을 버린 뒤 띄운 5초 [되살리기] 대기가 끝나면 정지 프레임을 놓는다(R2-UNDO-1).
fn release_discarded_capture_later<R: Runtime>(app: &AppHandle<R>) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(ink_app::capture::CAPTURE_UNDO_TTL + Duration::from_millis(100)).await;
        let h = app.clone();
        let _ = app.run_on_main_thread(move || {
            if let Some(ink) = h.try_state::<Ink>() {
                if ink.lock().expire_discarded_capture() {
                    log::debug!("discarded capture frames released (undo ttl expired)");
                }
            }
        });
    });
}

/// 아직 만들지 않은 모드(단계 2 이후) — 눌린 것은 알려 준다.
fn not_ready<R: Runtime>(app: &AppHandle<R>, slot_or_action: &str) {
    let ink = app.state::<Ink>();
    let s = ink.lock();
    let lang = s.lang();
    let label = catalog().slot_label(slot_or_action, lang).unwrap_or_else(|| slot_or_action.to_string());
    s.island(IslandEvent::new(IslandKind::Info, tr_for(lang, "plugin.notReady")).detail(label));
}

fn on_hotkey<R: Runtime>(app: &AppHandle<R>, slot: &str, pressed: Instant) {
    log::debug!("hotkey {slot}");
    let outcome = app.state::<Ink>().lock().on_hotkey_at(slot, pressed);
    match outcome {
        HotkeyOutcome::Start(slot) => not_ready(app, &slot),
        HotkeyOutcome::Timer => timer::open_or_focus(app),
        HotkeyOutcome::PinFromClipboard(ticket) => app.state::<adapters::ClipboardWorker>().enqueue(ticket),
        HotkeyOutcome::Captured | HotkeyOutcome::Zoom | HotkeyOutcome::Topmost | HotkeyOutcome::Pin | HotkeyOutcome::Toggled(_) | HotkeyOutcome::Ignored | HotkeyOutcome::Draw => {}
    }
}

/// 트레이·명령에서 캡처 시작(단축키가 꺼져 있어도).
fn start_capture<R: Runtime>(app: &AppHandle<R>, kind: CaptureKind) {
    if let Some(p) = app.get_webview_window(POPOVER) {
        let _ = p.hide();
    }
    app.state::<Ink>().lock().start_capture(kind);
}

/// 트레이·명령에서 판서·칠판·직전 판서 열기(단축키가 꺼져 있어도).
fn start_draw<R: Runtime>(app: &AppHandle<R>, kind: ink_app::DrawKind) {
    if let Some(p) = app.get_webview_window(POPOVER) {
        let _ = p.hide();
    }
    app.state::<Ink>().lock().start_draw(kind);
}

/// `draw_export` 머리글 → 메타(머리글 이름은 소문자, 값은 글자).
fn export_meta(headers: &tauri::http::HeaderMap) -> Result<ink_app::DrawExportMeta, String> {
    ink_app::DrawExportMeta::parse(|name| headers.get(name).and_then(|v| v.to_str().ok()).map(str::to_string))
}

/// 비동기 명령에서 메인 스레드 전용 작업(서비스 잠금·클립보드 핸들 등록)을 짧은 일감으로 실행하고 결과를 기다린다.
pub(crate) async fn on_main_thread<R: Runtime, T: Send + 'static>(
    app: &AppHandle<R>,
    f: impl FnOnce(&AppHandle<R>) -> T + Send + 'static,
) -> Result<T, String> {
    let (tx, mut rx) = tauri::async_runtime::channel(1);
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let _ = tx.try_send(f(&handle));
    })
    .map_err(|e| e.to_string())?;
    rx.recv().await.ok_or_else(|| "main thread dropped task".to_string())
}

enum PreparedExportOutput {
    Copy {
        thumb: (u32, u32, Vec<u8>),
        clipboard: Result<adapters::PreparedClipboardImage, String>,
    },
    Save {
        thumb: (u32, u32, Vec<u8>),
        saved: Result<ink_app::SavedFile, String>,
    },
}

/// 작업 스레드에서 순수 픽셀 변환·PNG 인코딩·DIB 생성(또는 디스크 저장)을 수행한다.
fn run_export_blocking(
    ticket: &ink_app::DrawExportTicket,
    px: Vec<u8>,
    pictures: Option<std::path::PathBuf>,
) -> Result<PreparedExportOutput, &'static str> {
    let prep = ink_app::prepare_draw_export(ticket.meta, px)?;
    let thumb = (prep.thumb_w, prep.thumb_h, prep.thumb_bgra);
    match ticket.meta.action {
        ink_app::ExportAction::Copy => {
            let png = adapters::encode_png(prep.meta.w, prep.meta.h, &prep.bgra).ok();
            let clipboard = adapters::prepare_clipboard_image(prep.meta.w, prep.meta.h, &prep.bgra, png);
            Ok(PreparedExportOutput::Copy { thumb, clipboard })
        }
        ink_app::ExportAction::Save => {
            let saved = match (ticket.save_target.as_ref(), pictures.as_deref()) {
                (Some(target), Some(pic_dir)) => adapters::encode_image(prep.meta.w, prep.meta.h, &prep.bgra, &target.opts, true)
                    .and_then(|enc| adapters::save_image_bytes(pic_dir, &target.folder, &target.stem, enc.format.ext(), target.date_dir.as_deref(), &enc.bytes)),
                _ => Err("missing save target".into()),
            };
            Ok(PreparedExportOutput::Save { thumb, saved })
        }
    }
}

enum CopyAttempt<P> {
    Done(ink_app::DrawExported),
    Retry { prepared: P, thumb: (u32, u32, Vec<u8>) },
}

fn run_copy_attempt_on_main<P>(
    attempt: usize,
    valid: Result<(), &'static str>,
    mut prepared: P,
    thumb: (u32, u32, Vec<u8>),
    try_put: impl FnOnce(&mut P) -> Result<(), adapters::ClipboardPutError>,
    complete: impl FnOnce((u32, u32, Vec<u8>), Result<(), String>) -> ink_app::DrawExported,
) -> CopyAttempt<P> {
    if let Err(reason) = valid {
        return CopyAttempt::Done(ink_app::DrawExported::fail(reason));
    }
    match try_put(&mut prepared) {
        Ok(()) => CopyAttempt::Done(complete(thumb, Ok(()))),
        Err(adapters::ClipboardPutError::Busy) if attempt < 3 => CopyAttempt::Retry { prepared, thumb },
        Err(adapters::ClipboardPutError::Busy) => CopyAttempt::Done(complete(thumb, Err("clipboard busy".into()))),
        Err(adapters::ClipboardPutError::Failed(msg)) => CopyAttempt::Done(complete(thumb, Err(msg))),
    }
}

async fn drive_prepared_copy<P, M, MFut, S, SFut>(
    mut prepared: P,
    mut thumb: (u32, u32, Vec<u8>),
    mut on_main: M,
    mut sleep: S,
) -> Result<ink_app::DrawExported, String>
where
    M: FnMut(usize, P, (u32, u32, Vec<u8>)) -> MFut,
    MFut: std::future::Future<Output = Result<CopyAttempt<P>, String>>,
    S: FnMut() -> SFut,
    SFut: std::future::Future<Output = ()>,
{
    for attempt in 0..4 {
        match on_main(attempt, prepared, thumb).await? {
            CopyAttempt::Done(exported) => return Ok(exported),
            CopyAttempt::Retry { prepared: p, thumb: t } => {
                prepared = p;
                thumb = t;
                sleep().await;
            }
        }
    }
    unreachable!()
}

/// 준비된 클립보드 이미지를 메인 스레드에서 등록한다.
/// 성공 또는 비-`Busy` 실패 시 같은 메인 스레드 호출·서비스 잠금 안에서 상태와 섬 알림까지 완료하고, `Busy`일 때만 밖에서 50 ms 대기 후 최대 3회 재시도한다.
async fn finish_prepared_copy<R: Runtime>(
    app: &AppHandle<R>,
    ticket: ink_app::DrawExportTicket,
    thumb: (u32, u32, Vec<u8>),
    prepared: adapters::PreparedClipboardImage,
) -> Result<ink_app::DrawExported, String> {
    drive_prepared_copy(
        prepared,
        thumb,
        move |attempt, prepared, thumb| {
            let t = ticket.clone();
            on_main_thread(app, move |h| {
                let ink = h.state::<Ink>();
                let mut s = ink.lock();
                run_copy_attempt_on_main(
                    attempt,
                    s.draw_export_valid(&t),
                    prepared,
                    thumb,
                    |p| adapters::try_put_prepared_clipboard(h, p),
                    |thumb, res| s.complete_draw_export_copy(&t, thumb, res),
                )
            })
        },
        || async {
            let _ = tauri::async_runtime::spawn_blocking(|| std::thread::sleep(Duration::from_millis(50))).await;
        },
    )
    .await
}

async fn resolve_worker_export_outcome<O, C, CFut, F, FFut>(
    worker_result: Result<Result<O, &'static str>, String>,
    on_ready: C,
    on_failure: F,
) -> Result<ink_app::DrawExported, String>
where
    C: FnOnce(O) -> CFut,
    CFut: std::future::Future<Output = Result<ink_app::DrawExported, String>>,
    F: FnOnce(String) -> FFut,
    FFut: std::future::Future<Output = Result<ink_app::DrawExported, String>>,
{
    match worker_result {
        Ok(Ok(output)) => match on_ready(output).await {
            Ok(exported) => Ok(exported),
            Err(err) => on_failure(err).await,
        },
        Ok(Err(reason)) => on_failure(reason.to_string()).await,
        Err(join_err) => on_failure(join_err).await,
    }
}

async fn report_draw_export_failure<R: Runtime>(
    app: &AppHandle<R>,
    ticket: Option<ink_app::DrawExportTicket>,
    action: ink_app::ExportAction,
    reason: String,
) -> Result<ink_app::DrawExported, String> {
    let r = reason.clone();
    match on_main_thread(app, move |h| {
        let ink = h.state::<Ink>();
        let mut s = ink.lock();
        match ticket.as_ref() {
            Some(t) => match action {
                ink_app::ExportAction::Copy => s.complete_draw_export_copy(t, (0, 0, Vec::new()), Err(r)),
                ink_app::ExportAction::Save => s.complete_draw_export_save(t, (0, 0, Vec::new()), Err(r)),
            },
            None => s.notify_draw_export_error(action, &r),
        }
    })
    .await
    {
        Ok(exported) => Ok(exported),
        Err(dispatch_err) => {
            log::error!("draw export failure notification dropped ({reason}): {dispatch_err}");
            Err(dispatch_err)
        }
    }
}

#[cfg(not(debug_assertions))]
fn sync_autostart<R: Runtime>(app: &AppHandle<R>, on: bool) {
    let channel = app.state::<Ink>().lock().install_channel();
    match ink_domain::package::autostart_backend(channel) {
        ink_domain::package::AutostartBackend::StartupTask => {
            let (lang, res) = {
                let ink = app.state::<Ink>();
                let mut s = ink.lock();
                (s.lang(), s.sync_autostart_via_port(on))
            };
            match res {
                Ok(notice) => {
                    if let Some(msg) = notice.guidance(lang) {
                        log::info!("startup task notice: {msg}");
                    }
                }
                Err(e) => log::warn!("startup task sync failed: {e}"),
            }
        }
        ink_domain::package::AutostartBackend::RegistryRun => {
            app.state::<Ink>().lock().set_autostart_notice(None);
            use tauri_plugin_autostart::ManagerExt;
            let m = app.autolaunch();
            let now = m.is_enabled().unwrap_or(false);
            let r = match (on, now) {
                (true, false) => m.enable(),
                (false, true) => m.disable(),
                _ => Ok(()),
            };
            if let Err(e) = r {
                log::warn!("autostart sync failed: {e}");
            }
        }
    }
}

/// 개발 빌드는 이 PC 로그인 항목을 건드리지 않는다.
#[cfg(debug_assertions)]
fn sync_autostart<R: Runtime>(_app: &AppHandle<R>, on: bool) {
    log::debug!("autostart sync skipped in debug build (want {on})");
}

// ───────────────────────── 명령 ─────────────────────────

#[tauri::command]
fn get_state(ink: State<'_, Ink>) -> InkState {
    ink.lock().state()
}

fn sync_runtime_toggles<R: Runtime>(app: &AppHandle<R>, old_auto: bool, new_auto: bool, old_tel: bool, new_tel: bool) {
    if old_auto != new_auto {
        update::set_auto_enabled(app, new_auto);
    }
    if old_tel != new_tel {
        if let Some(t) = app.try_state::<Arc<telemetry::NativeTelemetry>>() {
            t.set_enabled(new_tel);
        }
    }
}

#[tauri::command]
async fn get_storage_stats<R: Runtime>(app: AppHandle<R>) -> adapters::StorageStats {
    let dir = output_folder(&app).unwrap_or_else(|| adapters::pictures_dir(&app));
    tauri::async_runtime::spawn_blocking(move || adapters::scan_storage_stats(&dir))
        .await
        .unwrap_or_default()
}

#[tauri::command]
fn update_setting<R: Runtime>(app: AppHandle<R>, ink: State<'_, Ink>, path: String, value: Value) -> UpdateResult {
    if ink_domain::settings::is_internal_runtime_key(&path) {
        return UpdateResult {
            ok: false,
            error: Some("내부 업데이트 운영 설정은 직접 수정할 수 없어요".into()),
            state: ink.lock().state(),
        };
    }
    let (old_auto, old_tel, mut r, new_auto, new_tel) = {
        let mut s = ink.lock();
        let old_auto = s.settings().bool("update.auto");
        let old_tel = s.settings().bool("telemetry.enabled");
        let r = s.update_setting(&path, &value);
        let new_auto = s.settings().bool("update.auto");
        let new_tel = s.settings().bool("telemetry.enabled");
        (old_auto, old_tel, r, new_auto, new_tel)
    };
    if r.ok && path == "general.autostart" {
        sync_autostart(&app, value.as_bool().unwrap_or(false));
        r.state = ink.lock().state();
    } else if r.ok && path == "timer.excludeFromCapture" {
        timer::apply_capture_exclude_all(&app, value.as_bool().unwrap_or(false));
    } else if r.ok && path == "general.theme" {
        #[cfg(any(windows, target_os = "macos"))]
        LAST_THEME_DARK.store(i8::from(chrome::resolve_dark(&r.state.theme)), std::sync::atomic::Ordering::SeqCst);
    }
    if r.ok {
        sync_runtime_toggles(&app, old_auto, new_auto, old_tel, new_tel);
    }
    r
}

#[tauri::command]
fn preview_shortcut(ink: State<'_, Ink>, id: String, combo: String) -> PreviewResult {
    ink.lock().preview_shortcut(&id, &combo)
}

#[tauri::command]
fn set_shortcut(ink: State<'_, Ink>, id: String, combo: String) -> SetShortcutResult {
    ink.lock().set_shortcut(&id, &combo)
}

#[tauri::command]
fn reset_shortcut_group(ink: State<'_, Ink>, group: String) -> InkState {
    ink.lock().reset_shortcut_group(&group)
}

#[tauri::command]
fn undo<R: Runtime>(app: AppHandle<R>, ink: State<'_, Ink>) -> UpdateResult {
    let (old_auto, old_tel, r, new_auto, new_tel) = {
        let mut s = ink.lock();
        let old_auto = s.settings().bool("update.auto");
        let old_tel = s.settings().bool("telemetry.enabled");
        let r = s.undo();
        let new_auto = s.settings().bool("update.auto");
        let new_tel = s.settings().bool("telemetry.enabled");
        (old_auto, old_tel, r, new_auto, new_tel)
    };
    if r.ok {
        sync_runtime_toggles(&app, old_auto, new_auto, old_tel, new_tel);
    }
    r
}

#[tauri::command]
fn set_hotkeys_enabled(ink: State<'_, Ink>, enabled: bool) -> InkState {
    ink.lock().set_hotkeys_enabled(enabled)
}

/// 단축키 녹화가 이 시간보다 길면 전역 키를 되살린다(R2-KEY-REC-2 — 웹뷰가 끝을 못 알려도 갇히지 않게).
const SHORTCUT_CAPTURE_LIMIT: Duration = Duration::from_secs(20);
/// 녹화 세대 — 새 녹화가 시작되면 지난 시간 제한은 무시된다.
static SHORTCUT_CAPTURE_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// 설정 › 단축키 녹화 칸이 키를 받는 동안 전역 키를 조용히 푼다(true) / 다시 등록한다(false).
#[tauri::command]
fn shortcut_capture<R: Runtime>(app: AppHandle<R>, ink: State<'_, Ink>, active: bool) {
    use std::sync::atomic::Ordering;
    let gen = SHORTCUT_CAPTURE_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    if !active {
        ink.lock().end_shortcut_capture();
        update::set_shortcut_capture(&app, false);
        return;
    }
    ink.lock().begin_shortcut_capture();
    update::set_shortcut_capture(&app, true);
    std::thread::spawn(move || {
        std::thread::sleep(SHORTCUT_CAPTURE_LIMIT);
        if SHORTCUT_CAPTURE_GEN.load(Ordering::SeqCst) != gen {
            return;
        }
        let h = app.clone();
        let _ = app.run_on_main_thread(move || {
            if SHORTCUT_CAPTURE_GEN.load(Ordering::SeqCst) != gen {
                return;
            }
            let mut restored = false;
            if let Some(ink) = h.try_state::<Ink>() {
                let mut ink = ink.lock();
                if ink.capturing_shortcut() {
                    log::info!("shortcut capture timed out — hotkeys restored");
                    ink.end_shortcut_capture();
                    restored = true;
                }
            }
            if restored {
                update::set_shortcut_capture(&h, false);
            }
        });
    });
}

#[tauri::command]
fn reset_all<R: Runtime>(app: AppHandle<R>, ink: State<'_, Ink>) -> InkState {
    let (old_auto, old_tel, state, new_auto, new_tel) = {
        let mut s = ink.lock();
        let old_auto = s.settings().bool("update.auto");
        let old_tel = s.settings().bool("telemetry.enabled");
        let state = s.reset_all();
        let new_auto = s.settings().bool("update.auto");
        let new_tel = s.settings().bool("telemetry.enabled");
        (old_auto, old_tel, state, new_auto, new_tel)
    };
    sync_runtime_toggles(&app, old_auto, new_auto, old_tel, new_tel);
    state
}

/// 오버레이가 정지 이미지를 그렸다 → 진입 계측(M1) 한 줄.
#[tauri::command]
fn overlay_ready(ink: State<'_, Ink>, session: u64, monitor_id: Option<u32>, epoch: Option<u64>, load_ms: Option<f64>, paint_ms: Option<f64>) {
    ink.lock().overlay_ready_monitor(session, monitor_id, epoch, load_ms, paint_ms);
}

/// 오버레이 창이 고빈도 캡처 동기화 채널(`CaptureStreamEvent`)을 구독한다.
#[tauri::command]
fn capture_channel(channels: State<'_, overlay::CaptureChannels>, monitor_id: u32, on_event: tauri::ipc::Channel<overlay::CaptureStreamEvent>) {
    channels.register(monitor_id, on_event);
}

/// 오버레이 입력 한 건(포인터·휠·키). 판단은 서비스의 고르기 상태 기계가 한다.
#[tauri::command]
fn capture_input<R: Runtime>(
    window: tauri::WebviewWindow<R>,
    ink: State<'_, Ink>,
    outside: State<'_, overlay::LastOutsideCursor>,
    input: ink_app::CaptureInput,
) {
    // 창 밖 포인터 점이 들어오면 실제 OS 커서로 교정한다(macOS·Windows 크로스 모니터 배율·지연 놓기 스냅백 방지).
    let mon_id = overlay::monitor_of(window.label());
    let mut service = ink.lock();
    let input = match mon_id.and_then(|id| service.capture_monitor_bounds(id).map(|b| (id, b))) {
        Some((id, bounds)) => {
            let mut map = outside.0.lock().unwrap_or_else(|e| e.into_inner());
            let mut last = map.get(&id).copied();
            let resolved = overlay::resolve_cross_monitor_input(input, bounds, &mut last, || {
                #[cfg(target_os = "macos")]
                {
                    let space = ink_platform_macos::space();
                    ink_platform_macos::display::cursor(&space)
                }
                #[cfg(not(target_os = "macos"))]
                {
                    service.current_cursor()
                }
            });
            match last {
                Some(p) => {
                    map.insert(id, p);
                }
                None => {
                    map.remove(&id);
                }
            }
            resolved
        }
        None => input,
    };
    service.capture_input(input);
}

/// 캡처 주석(4.9): 오버레이 창(모니터)이 자기 주석 개수와 되살리기용 주석 데이터를 알린다.
#[tauri::command]
fn capture_annotations(ink: State<'_, Ink>, session: u64, monitor_id: u32, items: u32, data: Option<Value>) {
    ink.lock().capture_annotations_with_data(session, monitor_id, items, data);
}

/// 캡처 주석(4.9): `screen-ink://capture-commit` 부탁에 대한 답 — 원본 바이트 본문
/// `[머리 길이 u32 LE][머리 JSON][주석 층 RGBA]`(base64 없음, B §2.1). 합성·복사·저장·핀은 서비스가.
#[tauri::command]
async fn capture_commit_annotated<R: Runtime>(app: AppHandle<R>, request: tauri::ipc::Request<'_>) -> Result<(), String> {
    let tauri::ipc::InvokeBody::Raw(body) = request.body() else {
        return Err("annotation layer must be sent as raw bytes".into());
    };
    let raw = body.clone();
    let commit = tauri::async_runtime::spawn_blocking(move || ink_app::capture::AnnotatedCommit::decode(&raw))
        .await
        .map_err(|e| format!("annotation decode failed: {e}"))??;
    on_main_thread(&app, move |h| h.state::<Ink>().lock().capture_commit_annotated(commit)).await
}

/// 글 상자가 초점을 받았다(R2-TXT-0 맥 한글 조합): 그 창의 웹뷰 입력 문맥을 지금 입력 문맥으로 바로잡는다
/// (`ink_platform_macos::window::ensure_text_input`). 바로잡았을 때만 기록 한 줄, 개발 실행이면 뒤 상태도 한 줄.
/// 창 제목·입력한 글자는 담지 않는다. Windows는 할 일 없음(TSF가 창 초점을 따른다).
#[tauri::command]
fn text_focus<R: Runtime>(app: AppHandle<R>, window: tauri::WebviewWindow<R>, place: String) {
    #[cfg(target_os = "macos")]
    {
        let from = window.label().to_string();
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            let Some(window) = handle.get_webview_window(&from) else { return };
            if !window.is_visible().unwrap_or(false) {
                return;
            }
            let Ok(ptr) = window.ns_window() else { return };
            if let Some(before) = ink_platform_macos::window::ensure_text_input(ptr) {
                log::info!("text input context fixed [{place}] on {from}: {before}");
            }
            if cfg!(debug_assertions) {
                let (_, info) = ink_platform_macos::window::input_state();
                log::info!("input state [{place}] on {from}: {info}");
            }
        });
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, window, place);
}

/// 이 컴퓨터 글꼴 집 이름(글자 도구 글꼴 고르기 R2-TXT-4) — 이름만, 화면에만(로그·파일에 쓰지 않는다).
/// 맥 = `NSFontManager.availableFontFamilies`, Windows = 레지스트리 글꼴 목록에서 집 이름만. 숨은 글꼴(`.`으로 시작)은 뺀다.
#[tauri::command]
async fn system_fonts<R: Runtime>(app: AppHandle<R>) -> Vec<String> {
    #[cfg(target_os = "macos")]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = app.run_on_main_thread(move || {
            let _ = tx.send(ink_platform_macos::fonts::families());
        });
        let mut v = rx.recv_timeout(Duration::from_secs(3)).unwrap_or_default();
        tidy_font_names(&mut v);
        v
    }
    #[cfg(windows)]
    {
        let _ = app;
        let mut v = tauri::async_runtime::spawn_blocking(windows_font_families)
            .await
            .unwrap_or_default();
        tidy_font_names(&mut v);
        v
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = app;
        Vec::new()
    }
}

/// 정렬·중복 제거·숨은 글꼴 빼기.
fn tidy_font_names(v: &mut Vec<String>) {
    v.retain(|n| !n.is_empty() && !n.starts_with('.') && !n.starts_with('#'));
    v.sort_by_key(|n| n.to_lowercase());
    v.dedup();
}

#[derive(serde::Serialize)]
struct AudioInput {
    id: String,
    label: String,
}

/// 이 컴퓨터 마이크 장치 목록(설정 › 녹화). 이름만 화면에 쓰고 로그·기록에 남기지 않는다.
#[tauri::command]
async fn audio_inputs<R: Runtime>(app: AppHandle<R>) -> Vec<AudioInput> {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Ink>()
            .lock()
            .audio_inputs()
            .into_iter()
            .map(|(id, label)| AudioInput { id, label })
            .collect()
    })
    .await
    .unwrap_or_default()
}

/// `HKLM\…\Fonts` 값 이름("Malgun Gothic Bold (TrueType)", "Segoe UI & Segoe UI Semilight (TrueType)")에서 집 이름만.
#[cfg(any(windows, test))]
fn windows_family_names(value_name: &str) -> Vec<String> {
    const STYLES: [&str; 12] = [" Bold Italic", " Bold", " Italic", " Semibold", " SemiBold", " Semilight", " Light", " Black", " ExtraLight", " Regular", " Medium", " Oblique"];
    let mut out = Vec::new();
    let name = value_name.split(" (").next().unwrap_or(value_name);
    for part in name.split(" & ") {
        let mut family = part.trim();
        for style in STYLES {
            if let Some(base) = family.strip_suffix(style) {
                family = base;
            }
        }
        if !family.is_empty() {
            out.push(family.to_owned());
        }
    }
    out
}

#[cfg(windows)]
fn windows_font_families() -> Vec<String> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, REG_SZ};
    use winreg::RegKey;
    let mut all = Vec::new();
    for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        let Ok(key) = RegKey::predef(root).open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts") else { continue };
        for (name, value) in key.enum_values().flatten() {
            if value.vtype == REG_SZ {
                all.extend(windows_family_names(&name));
            }
        }
    }
    all
}

/// 마지막으로 저장한 PDF(저장 섬 [열기]가 연다).
static LAST_PDF: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);
const ACTION_PDF_OPEN: &str = "pdf.open";
/// 마지막으로 저장한 문제 보고용 기록 zip(저장 섬 [폴더 열기]가 선택해 연다).
static LAST_DIAG_ZIP: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);
const ACTION_DIAG_OPEN_FOLDER: &str = "diag.openFolder";

// ───────────────────────── 문제 보고용 기록 묶기(R2-DIAG-1) ─────────────────────────

mod diag {
    use ink_domain::geometry::MonitorLayout;
    use ink_domain::i18n::Lang;
    use ink_domain::package::InstallChannel;
    use serde_json::{json, Value};
    use std::io::Read;
    use std::path::Path;

    const MAX_LOG_BYTES_PER_FILE: usize = 2 * 1024 * 1024;
    const MAX_LOG_FILES: usize = 5;

    pub(crate) struct DiagInput<'a> {
        pub version: &'a str,
        pub channel: InstallChannel,
        pub lang: Lang,
        pub layout: &'a MonitorLayout,
        pub exported_settings: &'a Value,
        pub include_shortcuts: bool,
        pub logs: &'a [String],
        pub date: &'a str,
    }

    pub(crate) fn diag_zip_name(lang: Lang, date: &str) -> String {
        match lang {
            Lang::Ko => format!("{}-기록-{date}.zip", crate::APP_DIR),
            Lang::En => format!("{}-logs-{date}.zip", crate::APP_DIR),
        }
    }

    /// 설정 JSON에서 폴더 경로·파일 이름 패턴·예외 앱 목록 같은 개인정보 가능 항목을 가린다.
    pub(crate) fn sanitize_settings_for_diag(exported: &Value, include_shortcuts: bool) -> Value {
        let mut root = exported.clone();
        if let Some(settings) = root.get_mut("settings").and_then(Value::as_object_mut) {
            if !include_shortcuts {
                settings.remove("shortcuts");
            }
            if let Some(values) = settings.get_mut("values").and_then(Value::as_object_mut) {
                for key in ["output.folder", "output.template", "record.micDevice", "annotate.font"] {
                    if let Some(v) = values.get_mut(key) {
                        if v.as_str().is_some_and(|s| !s.is_empty()) {
                            *v = Value::String("<redacted>".into());
                        }
                    }
                }
                if let Some(excluded) = values.get_mut("capture.excluded") {
                    if let Some(arr) = excluded.as_array() {
                        let count = arr.len();
                        *excluded = Value::Array(Vec::new());
                        values.insert("capture.excludedCount".into(), json!(count));
                    }
                }
            }
        }
        if let Some(obj) = root.as_object_mut() {
            obj.insert("shortcutsIncluded".into(), Value::Bool(include_shortcuts));
        }
        root
    }

    /// 따옴표 없는 경로에는 공백도 들어갈 수 있어 첫 홈 경로부터 줄 끝까지 가린다.
    /// 한 줄에 홈 경로가 여럿이면 각 경로의 OS 구분만 남긴다.
    fn redact_home_paths(line: &str) -> String {
        let normalized = line.to_ascii_lowercase().replace('\\', "/");
        let mut out = String::new();
        for (start, _) in normalized.match_indices('/') {
            let tail = &normalized[start..];
            let Some(root) = ["/users/", "/home/"].into_iter().find(|root| tail.starts_with(root)) else { continue };
            if out.is_empty() {
                out.push_str(&line[..start]);
            } else {
                out.push(' ');
            }
            let end = start + root.len();
            out.push_str(&line[start..end]);
            out.push_str("<user>");
            out.push(line.as_bytes()[end - 1] as char);
            out.push('…');
        }
        if out.is_empty() { line.to_owned() } else { out }
    }

    /// 로그에서 창 제목 관련 줄과 OS 경로 안의 사용자 이름을 가린다.
    pub(crate) fn sanitize_log_text(raw: &str) -> String {
        let mut lines = Vec::new();
        for line in raw.lines() {
            let lower = line.to_ascii_lowercase();
            if lower.contains("window_title") || lower.contains("windowtitle") || lower.contains("title=") {
                continue;
            }
            lines.push(redact_home_paths(line));
        }
        let mut out = lines.join("\n");
        if !out.is_empty() && raw.ends_with('\n') {
            out.push('\n');
        }
        out
    }

    pub(crate) fn build_diag_entries(input: &DiagInput<'_>) -> Vec<(String, Vec<u8>)> {
        let scales: Vec<f64> = input.layout.monitors.iter().map(|m| m.scale).collect();
        let resolutions: Vec<Value> = input
            .layout
            .monitors
            .iter()
            .map(|m| json!({ "w": m.bounds.w, "h": m.bounds.h, "scale": m.scale, "primary": m.primary }))
            .collect();
        let env_json = json!({
            "app": "ShookShok",
            "version": input.version,
            "os": std::env::consts::OS,
            "arch": std::env::consts::ARCH,
            "channel": input.channel,
            "lang": input.lang.code(),
            "monitors": {
                "count": input.layout.monitors.len(),
                "scales": scales,
                "resolutions": resolutions,
            },
            "generatedDate": input.date,
        });
        let settings_json = sanitize_settings_for_diag(input.exported_settings, input.include_shortcuts);
        let mut entries = vec![
            ("environment.json".to_string(), serde_json::to_vec_pretty(&env_json).unwrap_or_default()),
            ("settings.json".to_string(), serde_json::to_vec_pretty(&settings_json).unwrap_or_default()),
        ];
        for (idx, raw) in input.logs.iter().enumerate() {
            let clean = sanitize_log_text(raw);
            entries.push((format!("logs/shookshok-{}.log", idx + 1), clean.into_bytes()));
        }
        entries
    }

    const fn make_crc32_table() -> [u32; 256] {
        let mut table = [0u32; 256];
        let mut i = 0usize;
        while i < 256 {
            let mut c = i as u32;
            let mut j = 0;
            while j < 8 {
                let mask = (c & 1).wrapping_neg();
                c = (c >> 1) ^ (0xEDB8_8320 & mask);
                j += 1;
            }
            table[i] = c;
            i += 1;
        }
        table
    }

    const CRC32_TABLE: [u32; 256] = make_crc32_table();

    pub(crate) fn crc32(data: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in data {
            crc = (crc >> 8) ^ CRC32_TABLE[((crc ^ u32::from(b)) & 0xFF) as usize];
        }
        !crc
    }

    /// 외부 의존성 없이 순수 Rust로 PKZIP(Stored, Method 0, UTF-8 이름)을 만든다.
    pub(crate) fn encode_zip_stored(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();
        for (name, data) in entries {
            let name_bytes = name.as_bytes();
            let name_len = name_bytes.len().min(u16::MAX as usize) as u16;
            let data_len = data.len().min(u32::MAX as usize) as u32;
            let crc = crc32(&data[..data_len as usize]);
            let offset = out.len() as u32;

            // Local File Header (30 bytes + name)
            out.extend_from_slice(&0x0403_4B50u32.to_le_bytes());
            out.extend_from_slice(&20u16.to_le_bytes()); // version needed
            out.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 flag
            out.extend_from_slice(&0u16.to_le_bytes()); // method = Stored
            out.extend_from_slice(&0u16.to_le_bytes()); // mod time
            out.extend_from_slice(&0u16.to_le_bytes()); // mod date
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&data_len.to_le_bytes());
            out.extend_from_slice(&data_len.to_le_bytes());
            out.extend_from_slice(&name_len.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes()); // extra len
            out.extend_from_slice(&name_bytes[..name_len as usize]);
            out.extend_from_slice(&data[..data_len as usize]);

            // Central Directory Header (46 bytes + name)
            central.extend_from_slice(&0x0201_4B50u32.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes()); // version made by
            central.extend_from_slice(&20u16.to_le_bytes()); // version needed
            central.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 flag
            central.extend_from_slice(&0u16.to_le_bytes()); // method = Stored
            central.extend_from_slice(&0u16.to_le_bytes()); // mod time
            central.extend_from_slice(&0u16.to_le_bytes()); // mod date
            central.extend_from_slice(&crc.to_le_bytes());
            central.extend_from_slice(&data_len.to_le_bytes());
            central.extend_from_slice(&data_len.to_le_bytes());
            central.extend_from_slice(&name_len.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes()); // extra len
            central.extend_from_slice(&0u16.to_le_bytes()); // comment len
            central.extend_from_slice(&0u16.to_le_bytes()); // disk number start
            central.extend_from_slice(&0u16.to_le_bytes()); // internal file attrs
            central.extend_from_slice(&0u32.to_le_bytes()); // external file attrs
            central.extend_from_slice(&offset.to_le_bytes());
            central.extend_from_slice(&name_bytes[..name_len as usize]);
        }

        let cd_offset = out.len() as u32;
        let cd_size = central.len() as u32;
        let count = entries.len().min(u16::MAX as usize) as u16;
        out.extend_from_slice(&central);

        // End of Central Directory (22 bytes)
        out.extend_from_slice(&0x0605_4B50u32.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // disk number
        out.extend_from_slice(&0u16.to_le_bytes()); // start disk
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // comment len
        out
    }

    pub(crate) fn build_diag_zip(input: &DiagInput<'_>) -> Vec<u8> {
        encode_zip_stored(&build_diag_entries(input))
    }

    fn read_log_tail(path: &Path) -> Option<String> {
        let mut f = std::fs::File::open(path).ok()?;
        let len = f.metadata().ok()?.len() as usize;
        let mut buf = Vec::new();
        if len > MAX_LOG_BYTES_PER_FILE {
            use std::io::{Seek, SeekFrom};
            f.seek(SeekFrom::End(-(MAX_LOG_BYTES_PER_FILE as i64))).ok()?;
            f.read_to_end(&mut buf).ok()?;
            let s = String::from_utf8_lossy(&buf);
            Some(s.split_once('\n').map(|(_, rest)| rest.to_string()).unwrap_or_else(|| s.into_owned()))
        } else {
            f.read_to_end(&mut buf).ok()?;
            Some(String::from_utf8_lossy(&buf).into_owned())
        }
    }

    /// 로그 폴더에서 최근 `.log` 파일 내용을 읽는다(원래 파일 이름은 쓰지 않는다).
    pub(crate) fn collect_log_texts(log_dir: &Path) -> Vec<String> {
        let Ok(rd) = std::fs::read_dir(log_dir) else { return Vec::new() };
        let mut files: Vec<(std::time::SystemTime, String, std::path::PathBuf)> = rd
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let p = e.path();
                if !p.is_file() || p.extension().and_then(|s| s.to_str()) != Some("log") {
                    return None;
                }
                let modified = e.metadata().ok().and_then(|m| m.modified().ok()).unwrap_or(std::time::UNIX_EPOCH);
                let name = p.file_name()?.to_string_lossy().into_owned();
                Some((modified, name, p))
            })
            .collect();
        files.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        files.truncate(MAX_LOG_FILES);
        files.into_iter().filter_map(|(_, _, p)| read_log_tail(&p)).collect()
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct DiagExportResult {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

fn write_unique_zip(dir: &std::path::Path, file_name: &str, bytes: &[u8]) -> std::io::Result<std::path::PathBuf> {
    std::fs::create_dir_all(dir)?;
    let stem = file_name.strip_suffix(".zip").unwrap_or(file_name);
    let unique = ink_domain::naming::unique_file_name(stem, "zip", |n| dir.join(n).exists());
    let path = dir.join(unique);
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(&path)?;
    std::io::Write::write_all(&mut f, bytes)?;
    Ok(path)
}

/// 설정 › 정보(일반) [기록 묶기](R2-DIAG-1): 앱 로그·환경·설정을 zip 하나로 다운로드 폴더에 저장한다. 통신 없음.
#[tauri::command]
async fn export_diagnostics<R: Runtime>(app: AppHandle<R>, include_shortcuts: Option<bool>) -> DiagExportResult {
    let include = include_shortcuts.unwrap_or(true);
    let (version, channel, lang, exported_settings, layout) = {
        let ink = app.state::<Ink>();
        let s = ink.lock();
        let st = s.state();
        (st.version, st.channel, s.lang(), s.export_file(), s.monitor_layout())
    };
    let log_dir = app.path().app_log_dir().ok();
    let download_dir = app
        .path()
        .download_dir()
        .or_else(|_| app.path().document_dir())
        .or_else(|_| app.path().home_dir())
        .map_err(|e| e.to_string());
    let saved = tauri::async_runtime::spawn_blocking(move || {
        let logs = log_dir.map(|d| diag::collect_log_texts(&d)).unwrap_or_default();
        let date = today();
        let bytes = diag::build_diag_zip(&diag::DiagInput {
            version: &version,
            channel,
            lang,
            layout: &layout,
            exported_settings: &exported_settings,
            include_shortcuts: include,
            logs: &logs,
            date: &date,
        });
        download_dir.and_then(|d| {
            let wanted = diag::diag_zip_name(lang, &date);
            write_unique_zip(&d, &wanted, &bytes).map_err(|e| e.to_string())
        })
    })
    .await
    .map_err(|e| format!("diag worker panicked: {e}"))
    .and_then(|r| r);
    match saved {
        Ok(path) => {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            *LAST_DIAG_ZIP.lock().unwrap_or_else(|e| e.into_inner()) = Some(path);
            let h = app.clone();
            let detail = name.clone();
            let _ = app.run_on_main_thread(move || {
                let ink = h.state::<Ink>();
                let s = ink.lock();
                let l = s.lang();
                let ev = IslandEvent::new(IslandKind::Result, tr_for(l, "island.diag.saved"))
                    .variant("result")
                    .detail(detail)
                    .button(&tr_for(l, "island.action.openFolder"), ACTION_DIAG_OPEN_FOLDER, None);
                s.island(ev);
            });
            telemetry::record_app(
                &app,
                ink_app::TelemetryEvent::activity("settings_action", Some("system_ui")).prop("action", "diag_zip"),
            );
            DiagExportResult { ok: true, name: Some(name), error: None }
        }
        Err(e) => {
            log::warn!("diag export failed: {e}");
            let h = app.clone();
            let _ = app.run_on_main_thread(move || {
                let ink = h.state::<Ink>();
                let s = ink.lock();
                s.island(IslandEvent::new(IslandKind::Problem, tr_for(s.lang(), "island.diag.failed")));
            });
            DiagExportResult { ok: false, name: None, error: Some(e) }
        }
    }
}

pub(crate) fn state_lang(state: &InkState) -> Lang {
    state.settings.get("general.lang").and_then(|v| v.as_str()).map(Lang::from_setting).unwrap_or(Lang::Ko)
}

pub(crate) fn lang_of<R: Runtime>(app: &AppHandle<R>) -> Lang {
    app.state::<Ink>().lock().lang()
}

pub(crate) fn tr_for(lang: Lang, key: &str) -> String {
    ink_domain::i18n::tr_os(lang, Platform::current(), key)
}

pub(crate) fn trf_for(lang: Lang, key: &str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    ink_domain::i18n::trf_os(lang, Platform::current(), key, args)
}

/// 지금 언어·OS의 글(플러그인이 만드는 섬·대화상자 글 — R2-I18N).
pub(crate) fn tr<R: Runtime>(app: &AppHandle<R>, key: &str) -> String {
    tr_for(lang_of(app), key)
}

/// 화면이 만든 PDF(내 단축키 한 장, R2-PDF)를 저장 대화상자로 받아 쓴다. 이름은 화면이 정하고(경로 글자는 지움),
/// 기본 위치는 저장 폴더. 저장하면 섬 + [열기]. 취소하면 아무 일도 없다.
#[tauri::command]
async fn save_pdf<R: Runtime>(app: AppHandle<R>, bytes: Vec<u8>, name: String) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;
    if !bytes.starts_with(b"%PDF-") {
        return Err("not a pdf".into());
    }
    let safe: String = name.chars().filter(|c| !matches!(c, '/' | '\\' | ':' | '\0')).take(120).collect();
    let safe = if safe.to_ascii_lowercase().ends_with(".pdf") { safe } else { format!("{safe}.pdf") };
    let mut dialog = app.dialog().file().add_filter(tr(&app, "file.pdf.filter"), &["pdf"]).set_file_name(&safe);
    if let Some(dir) = output_folder(&app) {
        let _ = std::fs::create_dir_all(&dir);
        dialog = dialog.set_directory(dir);
    }
    let Some(picked) = tauri::async_runtime::spawn_blocking(move || dialog.blocking_save_file())
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(false);
    };
    let path = picked.into_path().map_err(|e| e.to_string())?;
    let path_for_write = path.clone();
    let ok = tauri::async_runtime::spawn_blocking(move || std::fs::write(&path_for_write, &bytes).is_ok())
        .await
        .unwrap_or(false);
    if ok {
        *LAST_PDF.lock().unwrap_or_else(|e| e.into_inner()) = Some(path);
        telemetry::record_app(&app, ink_app::TelemetryEvent::activity("shortcut_pdf_exported", Some("system_ui")));
    }
    let (saved, failed, open) = (tr(&app, "file.pdf.saved"), tr(&app, "file.pdf.failed"), tr(&app, "file.open"));
    let h = app.clone();
    app.run_on_main_thread(move || {
        let ev = if ok { IslandEvent::new(IslandKind::Result, saved).button(&open, ACTION_PDF_OPEN, None) } else { IslandEvent::new(IslandKind::Problem, failed) };
        h.state::<Ink>().lock().island(ev);
    })
    .map_err(|e| e.to_string())?;
    Ok(ok)
}

/// 화면(웹뷰)에서 난 오류를 앱 로그로(진단용 — 사용자 문제를 로그 하나로 볼 수 있게). 400자까지, 창 이름만 붙인다.
#[tauri::command]
fn ui_log<R: Runtime>(window: tauri::WebviewWindow<R>, level: String, message: String) {
    let msg: String = message.chars().take(400).collect();
    if level == "error" {
        log::error!("ui {}: {msg}", window.label());
    } else {
        log::warn!("ui {}: {msg}", window.label());
    }
}

/// 판서 원본을 요청한 모니터의 웹뷰에만 보낸다. 미지원 환경은 기존 이미지 주소를 쓴다.
#[tauri::command]
async fn draw_frame<R: Runtime>(window: tauri::WebviewWindow<R>, session: u64) -> Result<(), String> {
    #[cfg(windows)]
    {
        let monitor = overlay::monitor_of(window.label()).ok_or("판서 창을 찾지 못했습니다")?;
        let frame = window.state::<overlay::FrameStore>().get(session, monitor).ok_or("종료된 판서입니다")?;
        overlay::post_draw_frame(window, session, frame).await
    }
    #[cfg(not(windows))]
    {
        let _ = (window, session);
        Err("공유 메모리를 지원하지 않습니다".into())
    }
}

/// 판서 배경을 그렸다 → 진입 계측(M4) `mode enter draw [N ms]` 한 줄.
#[tauri::command]
fn draw_ready(ink: State<'_, Ink>, session: u64, paint_ms: Option<f64>, load_ms: Option<f64>, render_ms: Option<f64>) {
    if ink.lock().draw_ready(session, paint_ms).is_some() {
        if let (Some(ui), Some(load), Some(render)) = (paint_ms, load_ms, render_ms) {
            log::debug!("판서 첫 그림 {session}: 원본 준비 {load:.1} ms, 그리기 대기 {:.1} ms, 캔버스 {render:.1} ms", (ui - load - render).max(0.0));
        }
    }
}

/// 판서 끝(Esc·우클릭 1×) 또는 Rust가 먼저 끝낸 세션의 늦은 끝 — 항목이 있으면 보관.
#[tauri::command]
fn draw_finish(ink: State<'_, Ink>, payload: ink_app::DrawFinish, summary: Option<Value>) {
    ink.lock().draw_finish_with_summary(payload, summary);
}

/// Ctrl+Shift+R · Alt+Shift+1 복원 판정(모니터·배율 규칙).
#[tauri::command]
fn draw_restore(ink: State<'_, Ink>, session: u64) -> ink_app::DrawRestoreResult {
    ink.lock().draw_restore(session)
}

/// 입력 시점 내보내기 예약(`Ctrl+C` / `Ctrl+S`): 비동기 에셋 디코딩 직후 `Esc`로 닫혀도 완료를 허용한다.
#[tauri::command]
fn draw_export_reserve(ink: State<'_, Ink>, action: String, w: u32, h: u32, session: Option<u64>) -> ink_app::DrawExportReservation {
    let act = match action.trim() {
        "copy" => ink_app::ExportAction::Copy,
        "save" => ink_app::ExportAction::Save,
        other => {
            return ink_app::DrawExportReservation {
                ok: false,
                ticket: None,
                error: Some(format!("unknown export action: {other}")),
            };
        }
    };
    match ink.lock().reserve_draw_export(act, w, h, session) {
        Ok(ticket) => ink_app::DrawExportReservation { ok: true, ticket: Some(ticket.seq), error: None },
        Err(failed) => ink_app::DrawExportReservation { ok: false, ticket: None, error: failed.error },
    }
}

/// 합성 결과 원본 바이트(base64 아님, 03 §4) — 본문 = RGBA, 머리글 `x-ink-action`·`x-ink-w`·`x-ink-h`.
/// 무거운 순수 변환·인코딩·DIB 생성·파일 쓰기는 작업 스레드로 내리고, 메인 스레드에는 검증·클립보드 핸들 등록·서비스 상태 갱신만 남긴다.
#[tauri::command]
async fn draw_export<R: Runtime>(app: AppHandle<R>, request: tauri::ipc::Request<'_>) -> Result<ink_app::DrawExported, String> {
    let meta = export_meta(request.headers())?;
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("draw_export expects raw bytes".into());
    };
    let byte_len = bytes.len();
    let px = bytes.clone();

    let ticket = match on_main_thread(&app, move |h| h.state::<Ink>().lock().begin_draw_export(meta, byte_len)).await {
        Ok(Ok(t)) => t,
        Ok(Err(failed)) => return Ok(failed),
        Err(e) => return report_draw_export_failure(&app, None, meta.action, format!("main thread: {e}")).await,
    };

    let pictures = (meta.action == ink_app::ExportAction::Save).then(|| adapters::pictures_dir(&app));
    let ticket_for_worker = ticket.clone();
    let worker_res = tauri::async_runtime::spawn_blocking(move || run_export_blocking(&ticket_for_worker, px, pictures))
        .await
        .map_err(|e| format!("worker panicked: {e}"));

    let ticket_for_err = ticket.clone();
    let app_ready = app.clone();
    let app_fail = app.clone();
    resolve_worker_export_outcome(
        worker_res,
        move |output| async move {
            match output {
                PreparedExportOutput::Copy { thumb, clipboard: Ok(prepared) } => finish_prepared_copy(&app_ready, ticket, thumb, prepared).await,
                PreparedExportOutput::Copy { thumb, clipboard: Err(e) } => {
                    on_main_thread(&app_ready, move |h| h.state::<Ink>().lock().complete_draw_export_copy(&ticket, thumb, Err(e))).await
                }
                PreparedExportOutput::Save { thumb, saved } => {
                    on_main_thread(&app_ready, move |h| h.state::<Ink>().lock().complete_draw_export_save(&ticket, thumb, saved)).await
                }
            }
        },
        move |reason| async move { report_draw_export_failure(&app_fail, Some(ticket_for_err), meta.action, reason).await },
    )
    .await
}

/// 판서 섬 한 줄 갱신(색·도구·굵기·배율·쪽·안내).
#[tauri::command]
fn draw_island(ink: State<'_, Ink>, patch: ink_app::DrawIslandPatch) {
    ink.lock().draw_island(patch);
}

/// 펜 지연(M5) 요약을 로그 한 줄로.
#[tauri::command]
fn draw_pen_metrics(ink: State<'_, Ink>, sample: ink_app::PenSample) {
    ink.lock().draw_pen_metrics(sample);
}

/// 실시간 확대 입력(휠·확대 안 키·끝) — HUD·미리보기용. 실제 앱의 휠은 돋보기 훅이 넘긴다.
#[tauri::command]
fn zoom_input(ink: State<'_, Ink>, input: ink_app::ZoomInput) {
    ink.lock().zoom_input(input);
}

/// 핀 화면이 처음 묻는 것: 그림 크기·주소·배율(R-CAP-29).
#[tauri::command]
fn pin_info(store: State<'_, pins::PinStore>, id: u64) -> Option<pins::PinView> {
    pins::view(&store, id)
}

/// 핀 오른쪽 클릭 메뉴 동작을 다음 런루프 턴에서 안전 실행한다(`app.on_menu_event`·Windows 팝업 호스트 공용).
pub(crate) fn dispatch_pin_menu_action<R: Runtime>(app: &AppHandle<R>, id: u64, action: String) {
    if action != "closeAll" && app.state::<pins::PinStore>().get(id).is_none() {
        return;
    }
    crate::overlay::defer(app, move |app| {
        if action != "closeAll" && app.state::<pins::PinStore>().get(id).is_none() {
            return;
        }
        let mut ink = app.state::<Ink>().inner().lock();
        match action.as_str() {
            "copy" => {
                let _ = ink.pin_copy(id);
            }
            "copyRgb" => {
                let _ = ink.pin_copy_rgb(id);
            }
            "save" => ink.pin_save(id),
            "hideAll" => {
                ink.hide_all_pins();
            }
            "close" => ink.pin_close(id),
            "closeAll" => {
                ink.pin_close_all();
            }
            _ => {}
        }
    });
}

/// 핀 화면 동작: close · closeAll · hideAll · copy · copyRgb · save · drag(끌어 옮기기) · menu(오른쪽 클릭 메뉴).
#[tauri::command]
async fn pin_action<R: Runtime>(
    window: tauri::WebviewWindow<R>,
    id: u64,
    action: String,
) -> Result<(), String> {
    if window.label() != pins::label(id) {
        return Err("pin window mismatch".into());
    }
    if action == "menu" {
        // 동기 커맨드 안에서 모달 NSMenu 루프를 돌리면 AppManager::plugins 락을 쥔 채
        // MainEventsCleared -> plugins.lock() 재진입으로 자기 데드락이 걸린다.
        // async 커맨드에서 플러그인 락을 놓은 뒤 메인 스레드 태스크로 메뉴를 띄운다.
        let app = window.app_handle().clone();
        let h = app.clone();
        app.run_on_main_thread(move || {
            let Some(win) = h.get_webview_window(&pins::label(id)) else {
                return;
            };
            pin_toolbar::on_pin_menu_opened(&h, id);
            // macOS: NSApp 활성화·Space 점프 없이 키 패널만 앞으로 올려 우클릭 메뉴를 연다.
            // Windows: focus_raw로 전경 전환 후 메뉴를 띄워 바깥 클릭 시 닫히게 한다.
            #[cfg(target_os = "macos")]
            if let Ok(ns) = win.ns_window() {
                ink_platform_macos::window::order_front(ns);
                ink_platform_macos::window::make_key(ns);
            }
            #[cfg(target_os = "macos")]
            {
                let store = h.state::<pins::PinStore>();
                if let Err(e) = pins::popup_menu(&win, &store, id) {
                    log::warn!("pin {id} menu: {e}");
                }
            }
            #[cfg(windows)]
            {
                let store = h.state::<pins::PinStore>();
                match pins::popup_menu_windows(&win, &store, id) {
                    Ok((selected, host_still_foreground)) => {
                        if let Some(action) = selected {
                            crate::dispatch_pin_menu_action(&h, id, action.to_string());
                        }
                        if matches!(selected, Some("copy" | "copyRgb")) || (selected.is_none() && host_still_foreground) {
                            if let Ok(hwnd) = win.hwnd() {
                                ink_platform_windows::events::focus_window(hwnd.0 as isize);
                            }
                        }
                    }
                    Err(e) => log::warn!("pin {id} menu: {e}"),
                }
            }
            #[cfg(all(not(windows), not(target_os = "macos")))]
            {
                crate::overlay::focus_raw(&win);
                let store = h.state::<pins::PinStore>();
                if let Err(e) = pins::popup_menu(&win, &store, id) {
                    log::warn!("pin {id} menu: {e}");
                }
            }
        })
        .map_err(|e| {
            log::warn!("pin {id} menu dispatch: {e}");
            e.to_string()
        })?;
        return Ok(());
    }
    if !matches!(action.as_str(), "close" | "closeAll" | "hideAll" | "copy" | "copyRgb" | "save" | "drag") {
        return Err(format!("unknown pin action: {action}"));
    }
    crate::on_main_thread(window.app_handle(), move |h| -> Result<(), String> {
        let ink = h.state::<Ink>();
        match action.as_str() {
            "close" => ink.lock().pin_close(id),
            "closeAll" => {
                ink.lock().pin_close_all();
            }
            "hideAll" => {
                ink.lock().hide_all_pins();
            }
            "copy" => ink.lock().pin_copy(id)?,
            "copyRgb" => ink.lock().pin_copy_rgb(id)?,
            "save" => ink.lock().pin_save(id),
            "drag" => {
                let Some(win) = h.get_webview_window(&pins::label(id)) else {
                    return Ok(());
                };
                pin_toolbar::on_pin_move_or_resize_start(h, id);
                win.start_dragging().map_err(|e| {
                    log::warn!("pin {id} drag: {e}");
                    e.to_string()
                })?;
            }
            _ => unreachable!(),
        }
        Ok(())
    })
    .await?
}

/// 핀 휠 한 칸 확대·축소(커서 자리 `fx`·`fy` = 창 안 비율). 새 배율(%).
/// WebView2 `WebMessageReceived` 콜백 안에서 `SetWindowPos` 재진입으로 앱이 굳지 않도록 async로 분리한다.
#[tauri::command]
async fn pin_zoom<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::WebviewWindow<R>,
    id: u64,
    dy: i32,
    fx: f64,
    fy: f64,
) -> Option<u32> {
    if window.label() != pins::label(id) {
        return None;
    }
    on_main_thread(&app, move |h| pins::zoom(&window, &h.state::<pins::PinStore>(), id, dy, fx, fy))
        .await
        .ok()
        .flatten()
}

/// 텍스트 핀 WebView DOM 실측 크기를 반영해 1회 배치·표시한다.
#[tauri::command]
async fn pin_fit<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::WebviewWindow<R>,
    id: u64,
    width: f64,
    height: f64,
) -> Result<(), String> {
    if window.label() != pins::label(id) {
        return Err("pin window mismatch".into());
    }
    on_main_thread(&app, move |h| h.state::<Ink>().lock().pin_fit(id, width, height)).await
}

/// 테마·이미지 프레임 설정 변경 뒤 텍스트 핀의 새 DOM 실측 크기를 반영해 제자리 크기만 갱신한다.
#[tauri::command]
async fn pin_reflow<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::WebviewWindow<R>,
    id: u64,
    layout_rev: u64,
    width: f64,
    height: f64,
) -> Result<(), String> {
    if window.label() != pins::label(id) {
        return Err("pin window mismatch".into());
    }
    on_main_thread(&app, move |h| h.state::<Ink>().lock().pin_reflow(id, layout_rev, width, height)).await
}

/// 8방향 드래그 리사이즈 시작(OS 커서·원본 비율 스냅숏).
#[tauri::command]
async fn pin_resize_start<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::WebviewWindow<R>,
    id: u64,
    dir: ink_domain::pin::ResizeDir,
    insets: Option<ink_domain::pin::PinChromeInsets>,
) -> Result<bool, String> {
    if window.label() != pins::label(id) {
        return Err("pin window mismatch".into());
    }
    on_main_thread(&app, move |h| {
        pins::resize_start(h, &window, &h.state::<pins::PinStore>(), id, dir, insets.unwrap_or_default())
    })
    .await
}

/// 8방향 드래그 리사이즈 60fps 단계(실시간 OS 커서 + Shift 자유 비율 반영, 원자 창 위치·크기 갱신).
#[tauri::command]
async fn pin_resize_step<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::WebviewWindow<R>,
    id: u64,
    shift_free: bool,
) -> Result<Option<pins::PinResizeStepPayload>, String> {
    if window.label() != pins::label(id) {
        return Err("pin window mismatch".into());
    }
    on_main_thread(&app, move |h| {
        pins::resize_step(&window, &h.state::<pins::PinStore>(), id, shift_free)
    })
    .await
}

/// 8방향 드래그 리사이즈 종료(100% 기준 크기 커밋 + <65% 이미지 120ms Lanczos3 다운샘플 예약 + 툴바 재부착).
#[tauri::command]
async fn pin_resize_end<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::WebviewWindow<R>,
    id: u64,
) -> Result<Option<pins::PinResizeEndPayload>, String> {
    if window.label() != pins::label(id) {
        return Err("pin window mismatch".into());
    }
    on_main_thread(&app, move |h| pins::resize_end(h, &h.state::<pins::PinStore>(), id)).await
}

/// 핀 크기·배율 100% 원복(더블탭/`0`/`1`).
#[tauri::command]
async fn pin_reset_size<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::WebviewWindow<R>,
    id: u64,
) -> Result<Option<pins::PinResizeEndPayload>, String> {
    if window.label() != pins::label(id) {
        return Err("pin window mismatch".into());
    }
    on_main_thread(&app, move |h| pins::reset_size(h, &h.state::<pins::PinStore>(), id)).await
}

/// 텍스트 핀 선택 영역(또는 전체) OS 클립보드 복사.
#[tauri::command]
fn pin_copy_text<R: Runtime>(window: tauri::WebviewWindow<R>, ink: State<'_, Ink>, id: u64, text: String) -> Result<(), String> {
    if window.label() != pins::label(id) {
        return Err("pin window mismatch".into());
    }
    ink.lock().pin_copy_text_slice(id, &text)
}

/// 외부 서식 팝업(`ink-pinbar`) 열기(노트 카드 바깥쪽 하단 1순위 자동 배치).
#[tauri::command]
async fn pin_toolbar_open<R: Runtime>(
    app: AppHandle<R>,
    pin_id: u64,
    payload: pin_toolbar::PinToolbarOpenPayload,
) -> Result<u64, String> {
    on_main_thread(&app, move |h| pin_toolbar::open(h, pin_id, payload)).await
}

/// 외부 서식 팝업(`ink-pinbar`) 서식·상태·선택 영역 동기화.
#[tauri::command]
async fn pin_toolbar_sync<R: Runtime>(
    app: AppHandle<R>,
    pin_id: u64,
    payload: pin_toolbar::PinToolbarSyncPayload,
) -> Result<(), String> {
    on_main_thread(&app, move |h| pin_toolbar::sync(h, pin_id, payload)).await
}

/// 외부 서식 팝업(`ink-pinbar`) 닫기.
#[tauri::command]
async fn pin_toolbar_close<R: Runtime>(app: AppHandle<R>, pin_id: Option<u64>) -> Result<(), String> {
    on_main_thread(&app, move |h| pin_toolbar::close(h, pin_id)).await
}

/// 외부 서식 팝업(`ink-pinbar`) 버튼 명령을 활성 핀 창으로 전달.
#[tauri::command]
fn pin_toolbar_command<R: Runtime>(app: AppHandle<R>, session_seq: u64, cmd: Value) -> Result<(), String> {
    pin_toolbar::command(&app, session_seq, cmd)
}

/// 외부 서식 팝업(`ink-pinbar`) 메인 바/서브 팝오버 크기 보고 → 단일 창 동적 확장 및 재배치.
#[tauri::command]
async fn pin_toolbar_layout<R: Runtime>(
    app: AppHandle<R>,
    session_seq: u64,
    bar_w: f64,
    bar_h: f64,
    sub_open: bool,
    sub_w: Option<f64>,
    sub_h: Option<f64>,
) -> Result<(), String> {
    on_main_thread(&app, move |h| pin_toolbar::layout(h, session_seq, bar_w, bar_h, sub_open, sub_w, sub_h)).await
}

/// 외부 서식 팝업(`<input>` 글꼴 검색·크기 직접 입력) 2-트랙 포커스 대여 전환.
#[tauri::command]
async fn pin_toolbar_set_focusable<R: Runtime>(app: AppHandle<R>, session_seq: u64, focusable: bool) -> Result<(), String> {
    on_main_thread(&app, move |h| pin_toolbar::set_focusable(h, session_seq, focusable)).await
}

/// 외부 서식 팝업 그립(`[⠿]`) 드래그 시작 또는 더블클릭 자동 배치 복원.
#[tauri::command]
async fn pin_toolbar_drag_start<R: Runtime>(app: AppHandle<R>, session_seq: u64, reset_to_auto: Option<bool>) -> Result<(), String> {
    on_main_thread(&app, move |h| pin_toolbar::drag_start(h, session_seq, reset_to_auto.unwrap_or(false))).await
}

/// 외부 서식 팝업 그립 드래그 스텝(실시간 OS 커서).
#[tauri::command]
async fn pin_toolbar_drag_step<R: Runtime>(app: AppHandle<R>, session_seq: u64) -> Result<(), String> {
    on_main_thread(&app, move |h| pin_toolbar::drag_step(h, session_seq)).await
}

/// 외부 서식 팝업 그립 드래그 종료.
#[tauri::command]
async fn pin_toolbar_drag_end<R: Runtime>(app: AppHandle<R>, session_seq: u64) -> Result<(), String> {
    on_main_thread(&app, move |h| pin_toolbar::drag_end(h, session_seq)).await
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportPick {
    /// 사용자가 파일 고르기를 취소함
    cancelled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    #[serde(flatten)]
    preview: Option<ImportPreview>,
}

fn read_json_file(path: &std::path::Path, lang: Lang) -> Result<Value, String> {
    let bytes = std::fs::read(path).map_err(|_| tr_for(lang, "plugin.settings.readError"))?;
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    serde_json::from_slice(bytes).map_err(|_| tr_for(lang, "error.settings.notSettings"))
}

/// 가져오기 1단계: 파일 고르기 → 무엇이 바뀌는지(시트). 저장은 하지 않는다.
#[tauri::command]
async fn preview_import<R: Runtime>(app: AppHandle<R>) -> Result<ImportPick, String> {
    use tauri_plugin_dialog::DialogExt;
    let lang = lang_of(&app);
    let dialog = app.dialog().file().add_filter(tr_for(lang, "plugin.settings.fileFilter"), &["json"]);
    let Some(picked) = tauri::async_runtime::spawn_blocking(move || dialog.blocking_pick_file())
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(ImportPick { cancelled: true, path: None, preview: None });
    };
    let path = picked.into_path().map_err(|e| e.to_string())?;
    let path_for_read = path.clone();
    let read_res = tauri::async_runtime::spawn_blocking(move || read_json_file(&path_for_read, lang))
        .await
        .map_err(|e| e.to_string())?;
    let preview = match read_res {
        Ok(file) => app.state::<Ink>().lock().preview_import(&file),
        Err(e) => ImportPreview { ok: false, error: Some(e), changes: vec![], warnings: vec![] },
    };
    Ok(ImportPick { cancelled: false, path: Some(path.to_string_lossy().into_owned()), preview: Some(preview) })
}

/// 가져오기 2단계: 시트에서 [가져오기]를 눌렀을 때.
#[tauri::command]
fn apply_import<R: Runtime>(app: AppHandle<R>, ink: State<'_, Ink>, path: String) -> UpdateResult {
    let lang = ink.lock().lang();
    match read_json_file(std::path::Path::new(&path), lang) {
        Ok(file) => {
            let (old_auto, old_tel, r, new_auto, new_tel) = {
                let mut s = ink.lock();
                let old_auto = s.settings().bool("update.auto");
                let old_tel = s.settings().bool("telemetry.enabled");
                let r = s.apply_import(&file);
                let new_auto = s.settings().bool("update.auto");
                let new_tel = s.settings().bool("telemetry.enabled");
                (old_auto, old_tel, r, new_auto, new_tel)
            };
            if r.ok {
                sync_runtime_toggles(&app, old_auto, new_auto, old_tel, new_tel);
            }
            r
        }
        Err(e) => UpdateResult { ok: false, error: Some(e), state: ink.lock().state() },
    }
}

/// UTC 날짜(내보내기 파일 이름용) — 1970-01-01부터의 날 수 → 연·월·일(Hinnant).
pub(crate) fn today() -> String {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() / 86_400).unwrap_or(0) as i64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

async fn export_settings<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    use tauri_plugin_dialog::DialogExt;
    let name = format!("{APP_DIR}-settings-{}.json", today());
    let dialog = app
        .dialog()
        .file()
        .add_filter(tr(app, "plugin.settings.fileFilter"), &["json"])
        .set_file_name(&name);
    let Some(picked) = tauri::async_runtime::spawn_blocking(move || dialog.blocking_save_file())
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(());
    };
    let path = picked.into_path().map_err(|e| e.to_string())?;
    let body = serde_json::to_string_pretty(&app.state::<Ink>().lock().export_file()).map_err(|e| e.to_string())?;
    let ok = tauri::async_runtime::spawn_blocking(move || std::fs::write(&path, body).is_ok())
        .await
        .unwrap_or(false);
    let h = app.clone();
    app.run_on_main_thread(move || {
        let ink = h.state::<Ink>();
        let s = ink.lock();
        let lang = s.lang();
        let ev = if ok {
            IslandEvent::new(IslandKind::Result, tr_for(lang, "plugin.settings.exported"))
        } else {
            IslandEvent::new(IslandKind::Problem, tr_for(lang, "plugin.settings.exportFailed"))
        };
        s.island(ev);
    })
    .map_err(|e| e.to_string())
}

async fn pick_output_folder<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    use tauri_plugin_dialog::DialogExt;
    let dialog = app.dialog().file();
    let Some(picked) = tauri::async_runtime::spawn_blocking(move || dialog.blocking_pick_folder())
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(());
    };
    let path = picked.into_path().map_err(|e| e.to_string())?.to_string_lossy().into_owned();
    let h = app.clone();
    app.run_on_main_thread(move || {
        h.state::<Ink>().lock().update_setting("output.folder", &Value::String(path));
    })
    .map_err(|e| e.to_string())
}

async fn pick_quick_folder<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    use tauri_plugin_dialog::DialogExt;
    let dialog = app.dialog().file();
    let Some(picked) = tauri::async_runtime::spawn_blocking(move || dialog.blocking_pick_folder())
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(());
    };
    let path = picked.into_path().map_err(|e| e.to_string())?.to_string_lossy().into_owned();
    let h = app.clone();
    app.run_on_main_thread(move || {
        h.state::<Ink>().lock().update_setting("capture.quickFolder", &Value::String(path));
    })
    .map_err(|e| e.to_string())
}

fn quick_output_folder<R: Runtime>(app: &AppHandle<R>) -> Option<std::path::PathBuf> {
    let configured = app.state::<Ink>().lock().settings().str("capture.quickFolder").trim().to_string();
    if !configured.is_empty() {
        return Some(configured.into());
    }
    output_folder(app)
}

fn set_capture_toast_dialog_pause<R: Runtime>(app: &AppHandle<R>, open: bool) {
    if let Some(st) = app.try_state::<CaptureToastState>() {
        st.paused.store(open, Ordering::SeqCst);
    }
    let _ = app.emit_to(CAPTURE_TOAST, EVT_CAPTURE_TOAST_DIALOG, serde_json::json!({ "open": open }));
}

async fn save_last_as<R: Runtime>(
    app: &AppHandle<R>,
    toast_id: Option<u64>,
    opts: Option<ink_domain::output::SaveImageOverride>,
) -> Result<(), String> {
    #[cfg(windows)]
    use ink_domain::output::ImageFormat;
    use tauri_plugin_dialog::DialogExt;
    if let Some(st) = app.try_state::<CaptureToastState>() {
        if st.save_as_open.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
            return Ok(());
        }
    }
    struct SaveAsGuard<'a, R: Runtime>(&'a AppHandle<R>);
    impl<R: Runtime> Drop for SaveAsGuard<'_, R> {
        fn drop(&mut self) {
            if let Some(st) = self.0.try_state::<CaptureToastState>() {
                st.save_as_open.store(false, Ordering::SeqCst);
            }
        }
    }
    let _guard = SaveAsGuard(app);
    set_capture_toast_dialog_pause(app, true);
    let ticket_opt = on_main_thread(app, move |h| h.state::<Ink>().lock().begin_save_last_as(toast_id, opts)).await;
    let res = match ticket_opt {
        Ok(Some((ticket, folder, file_name))) => {
            let mut dialog = app.dialog().file().set_file_name(&file_name);
            #[cfg(windows)]
            {
                let ordered = match ticket.opts.format {
                    ImageFormat::Png => [("PNG", &["png"][..]), ("JPEG", &["jpg", "jpeg"]), ("WebP", &["webp"])],
                    ImageFormat::Jpg => [("JPEG", &["jpg", "jpeg"][..]), ("PNG", &["png"]), ("WebP", &["webp"])],
                    ImageFormat::Webp => [("WebP", &["webp"][..]), ("PNG", &["png"]), ("JPEG", &["jpg", "jpeg"])],
                };
                for (label, exts) in ordered {
                    dialog = dialog.add_filter(label, exts);
                }
            }
            #[cfg(not(windows))]
            {
                dialog = dialog.add_filter("Image", &["png", "jpg", "jpeg", "webp"]);
            }
            let dir_path = if !folder.trim().is_empty() && std::path::Path::new(&folder).is_dir() {
                Some(std::path::PathBuf::from(&folder))
            } else {
                output_folder(app).filter(|p| p.is_dir())
            };
            if let Some(dir) = dir_path {
                dialog = dialog.set_directory(dir);
            }
            if let Some(picked) = tauri::async_runtime::spawn_blocking(move || dialog.blocking_save_file())
                .await
                .map_err(|e| e.to_string())?
            {
                match picked.into_path() {
                    Ok(p) => {
                        let path = p.to_string_lossy().into_owned();
                        let t_ticket = ticket.clone();
                        let save_res = match tauri::async_runtime::spawn_blocking(move || {
                            adapters::run_image_save_to_path_blocking(&path, &t_ticket)
                        })
                        .await
                        {
                            Ok(r) => r,
                            Err(e) => Err(format!("save-as worker panicked: {e}")),
                        };
                        on_main_thread(app, move |h| h.state::<Ink>().lock().complete_image_save(ticket, save_res))
                            .await
                            .map(|_| ())
                    }
                    Err(e) => Err(e.to_string()),
                }
            } else {
                Ok(())
            }
        }
        Ok(None) => Ok(()),
        Err(e) => Err(e),
    };
    set_capture_toast_dialog_pause(app, false);
    res
}

#[tauri::command]
async fn save_last_with<R: Runtime>(
    app: AppHandle<R>,
    toast_id: Option<u64>,
    opts: Option<ink_domain::output::SaveImageOverride>,
    save_as: Option<bool>,
) -> Result<(), String> {
    if save_as.unwrap_or(false) {
        return save_last_as(&app, toast_id, opts).await;
    }
    let h = app.clone();
    app.run_on_main_thread(move || {
        h.state::<Ink>().lock().save_last_for(toast_id, opts);
    })
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_capture_toast_focusable<R: Runtime>(app: AppHandle<R>, focusable: bool) -> Result<(), String> {
    let h = app.clone();
    app.run_on_main_thread(move || {
        if let Some(w) = h.get_webview_window(CAPTURE_TOAST) {
            let _ = w.set_focusable(focusable);
            if focusable {
                #[cfg(target_os = "macos")]
                if let Ok(ns) = w.ns_window() {
                    ink_platform_macos::window::order_front(ns);
                    ink_platform_macos::window::make_key(ns);
                    return;
                }
                let _ = w.set_focus();
            }
        }
    })
    .map_err(|e| e.to_string())
}

fn take_tray_fallback_window<R: Runtime>(_app: &AppHandle<R>) -> Option<u64> {
    #[cfg(windows)]
    {
        _app.state::<Mutex<TrayPinTarget>>()
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .opened
            .take()
            .map(|(hwnd, _)| hwnd)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// 화면 동작(`InkAction`). 창을 만들 수 있어 비동기, 서비스 일은 메인 스레드로.
#[tauri::command]
async fn run<R: Runtime>(
    app: AppHandle<R>,
    action: String,
    id: Option<u64>,
    offer_id: Option<String>,
    request_id: Option<String>,
) -> Result<(), String> {
    let hide = |label: &str| {
        if let Some(w) = app.get_webview_window(label) {
            let _ = w.hide();
        }
    };
    match action.as_str() {
        "settings.open" | "snipaste.howto" => open_settings(&app),
        "wizard.open" | "firstRun.open" => {
            let step = id.unwrap_or(0).min(5) as u8;
            let h = app.clone();
            app.run_on_main_thread(move || open_wizard_window(&h, step, true))
                .map_err(|e| e.to_string())?;
        }
        "wizard.step" => {
            if let Some(step) = id {
                let handle = app.clone();
                app.run_on_main_thread(move || {
                    if let Some(ink) = handle.try_state::<Ink>() {
                        ink.lock().set_wizard_step(step.min(5) as u8);
                    }
                })
                .map_err(|e| e.to_string())?;
            }
        }
        "wizard.complete" => {
            let handle = app.clone();
            app.run_on_main_thread(move || {
                if let Some(ink) = handle.try_state::<Ink>() {
                    let mut svc = ink.lock();
                    svc.end_shortcut_capture();
                    svc.complete_wizard();
                }
                update::set_shortcut_capture(&handle, false);
                update::set_onboarding_open(&handle, false);
                if let Some(w) = handle.get_webview_window(WIZARD) {
                    let _ = w.close();
                }
            })
            .map_err(|e| e.to_string())?;
        }
        "wizard.close" | "firstRun.closed" => {
            if let Some(tracker) = app.try_state::<SettingsTracker>() {
                tracker.inner.lock().unwrap_or_else(|e| e.into_inner()).onboarding_gen = None;
            }
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                if let Some(ink) = handle.try_state::<Ink>() {
                    ink.lock().end_shortcut_capture();
                }
                update::set_shortcut_capture(&handle, false);
                update::set_onboarding_open(&handle, false);
                if let Some(w) = handle.get_webview_window(WIZARD) {
                    let _ = w.close();
                }
            });
        }
        "wizard.openSettings" => {
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                if let Some(ink) = handle.try_state::<Ink>() {
                    ink.lock().end_shortcut_capture();
                }
                update::set_shortcut_capture(&handle, false);
                update::set_onboarding_open(&handle, false);
                if let Some(w) = handle.get_webview_window(WIZARD) {
                    let _ = w.close();
                }
                open_settings(&handle);
            });
        }
        "wizard.relaunchForPerm" => {
            let step = id.unwrap_or(5).min(5) as u8;
            let handle = app.clone();
            app.run_on_main_thread(move || {
                if let Some(ink) = handle.try_state::<Ink>() {
                    ink.lock().mark_wizard_resume_once(step);
                }
                handle.restart();
            })
            .map_err(|e| e.to_string())?;
        }
        "settings.close" => {
            if let Some(tracker) = app.try_state::<SettingsTracker>() {
                tracker.inner.lock().unwrap_or_else(|e| e.into_inner()).closing = true;
            }
            let h = app.clone();
            let _ = app.run_on_main_thread(move || {
                capture_and_flush_settings(&h);
                if let Some(w) = h.get_webview_window(SETTINGS) {
                    let _ = w.close();
                } else if let Some(tracker) = h.try_state::<SettingsTracker>() {
                    let reopen = {
                        let mut st = tracker.inner.lock().unwrap_or_else(|e| e.into_inner());
                        st.closing = false;
                        st.reopen_on_destroy.take()
                    };
                    if let Some(fr) = reopen {
                        open_settings_with(&h, fr);
                    }
                }
            });
        }
        "popover.close" => hide(POPOVER),
        #[cfg(windows)]
        "island.ready" => {
            let handle = app.clone();
            app.run_on_main_thread(move || handle.state::<Ink>().lock().announce_topmost_cleanup()).map_err(|e| e.to_string())?;
        }
        #[cfg(windows)]
        "pin.toggle" | "pin.releaseAll" => {
            let handle = app.clone();
            app.run_on_main_thread(move || {
                if let Some(w) = handle.get_webview_window(POPOVER) { let _ = w.hide(); }
                let ink = handle.state::<Ink>();
                let mut service = ink.lock();
                if action == "pin.releaseAll" {
                    service.unpin_all(true);
                } else {
                    let target = handle.state::<Mutex<TrayPinTarget>>().lock().unwrap_or_else(|e| e.into_inner()).opened.take();
                    service.toggle_tray_target(target);
                }
            }).map_err(|e| e.to_string())?;
        }
        "island.hidden" => {
            if let Some(next_gen) = resolve_island_hidden_cas(&app.state::<IslandGen>().0, id) {
                log::debug!("island hidden by ui (gen -> {next_gen})");
                hide_island_at(&app, next_gen);
            }
        }
        "captureToast.hidden" => {
            if let Some(st) = app.try_state::<CaptureToastState>() {
                if let Some(cid) = id {
                    let h = app.clone();
                    let _ = app.run_on_main_thread(move || {
                        if let Some(ink) = h.try_state::<Ink>() {
                            ink.lock().clear_capture_toast(Some(cid));
                        }
                    });
                    if st.active_id.compare_exchange(cid, 0, Ordering::SeqCst, Ordering::SeqCst).is_err() {
                        return Ok(());
                    }
                    let generation = st.gen.fetch_add(1, Ordering::SeqCst) + 1;
                    st.paused.store(false, Ordering::SeqCst);
                    hide_capture_toast_at(&app, generation, Some(cid));
                } else {
                    st.active_id.store(0, Ordering::SeqCst);
                    let generation = st.gen.fetch_add(1, Ordering::SeqCst) + 1;
                    st.paused.store(false, Ordering::SeqCst);
                    hide_capture_toast_at(&app, generation, None);
                    let h = app.clone();
                    let _ = app.run_on_main_thread(move || {
                        if let Some(ink) = h.try_state::<Ink>() {
                            ink.lock().clear_capture_toast(None);
                        }
                    });
                }
            }
        }
        "captureToast.pause" => {
            if let Some(st) = app.try_state::<CaptureToastState>() {
                if id.map_or(true, |cid| st.active_id.load(Ordering::SeqCst) == cid) {
                    st.paused.store(true, Ordering::SeqCst);
                }
            }
        }
        "captureToast.resume" => {
            if let Some(st) = app.try_state::<CaptureToastState>() {
                if id.map_or(true, |cid| st.active_id.load(Ordering::SeqCst) == cid) {
                    st.paused.store(false, Ordering::SeqCst);
                }
            }
        }
        "folder.open" => {
            hide(POPOVER);
            if let Some(p) = output_folder(&app) {
                open_folder(&p);
            }
        }
        "folder.openQuick" => {
            hide(POPOVER);
            if let Some(p) = quick_output_folder(&app) {
                open_folder(&p);
            }
        }
        "folder.pickQuick" => pick_quick_folder(&app).await?,
        "folder.resetQuick" => {
            let h = app.clone();
            app.run_on_main_thread(move || {
                h.state::<Ink>().lock().update_setting("capture.quickFolder", &Value::String(String::new()));
            })
            .map_err(|e| e.to_string())?;
        }
        // 자동 업데이트(R2-UPD): 모든 확인·전송·적용·창 제어는 코디네이터/스텁을 통해 처리
        update::ACTION_CHECK => update::check_with_request(&app, true, request_id),
        update::ACTION_OPEN => update::open_window(&app),
        update::ACTION_INSTALL | update::ACTION_RETRY => update::install(&app, offer_id),
        update::ACTION_RELAUNCH => update::relaunch(&app, offer_id),
        update::ACTION_CANCEL => update::cancel_transfer(&app),
        update::ACTION_SNOOZE => update::snooze(&app),
        update::ACTION_HIDE => update::hide_window(&app),
        update::ACTION_OPEN_NOTES => update::open_release_notes(&app),
        ACTION_PDF_OPEN => {
            if let Some(p) = LAST_PDF.lock().unwrap_or_else(|e| e.into_inner()).clone() {
                open_file(&p);
            }
        }
        ACTION_DIAG_OPEN_FOLDER => {
            let last = LAST_DIAG_ZIP.lock().unwrap_or_else(|e| e.into_inner()).clone();
            if let Some(p) = last {
                reveal_path(&p);
            } else if let Ok(dir) = app.path().download_dir() {
                open_folder(&dir);
            }
        }
        ink_app::capture::ACTION_CAPTURE_RESTORE => {
            hide(POPOVER);
            let h = app.clone();
            app.run_on_main_thread(move || {
                h.state::<Ink>().lock().restore_discarded_capture();
            })
            .map_err(|e| e.to_string())?;
        }
        // 설정 › 일반 › 설정 위치 [열기](R2-FIX-1): 저장 폴더가 아니라 설정 파일이 있는 곳을 그 파일을 고른 채로
        "settings.reveal" => {
            let path = app.state::<Ink>().lock().store_path();
            reveal_path(std::path::Path::new(&path));
        }
        "folder.pick" => pick_output_folder(&app).await?,
        "settings.export" => export_settings(&app).await?,
        "logs.open" => {
            if let Ok(dir) = app.path().app_log_dir() {
                open_folder(&dir);
            }
        }
        "capture.history.clear" => {
            let h = app.clone();
            app.run_on_main_thread(move || {
                let ink = h.state::<Ink>();
                let mut s = ink.lock();
                let lang = s.lang();
                let n = s.clear_ranges();
                let text = match n {
                    0 => tr_for(lang, "plugin.history.empty"),
                    1 => tr_for(lang, "plugin.history.cleared.one"),
                    _ => trf_for(lang, "plugin.history.cleared.other", &[("n", &n)]),
                };
                s.island(IslandEvent::new(IslandKind::Info, text));
            })
            .map_err(|e| e.to_string())?;
        }
        "capture.reopen" => {
            let id = id.ok_or("캡처 번호가 필요합니다")?;
            hide(POPOVER);
            let h = app.clone();
            app.run_on_main_thread(move || h.state::<Ink>().lock().reopen_capture(id)).map_err(|e| e.to_string())?;
        }
        "capture.saveLast" => {
            let h = app.clone();
            app.run_on_main_thread(move || h.state::<Ink>().lock().save_last_for(id, None)).map_err(|e| e.to_string())?;
        }
        "capture.copyLast" => {
            let h = app.clone();
            app.run_on_main_thread(move || h.state::<Ink>().lock().copy_last()).map_err(|e| e.to_string())?;
        }
        "capture.saveLastAs" => save_last_as(&app, id, None).await?,
        "capture.openLastSaved" => {
            let saved_path = on_main_thread(&app, |h| h.state::<Ink>().lock().last_saved_path()).await?;
            if let Some(path) = saved_path {
                reveal_path(std::path::Path::new(&path));
            } else if let Some(dir) = output_folder(&app) {
                open_folder(&dir);
            }
        }
        "capture.copyHex" => {
            let h = app.clone();
            app.run_on_main_thread(move || h.state::<Ink>().lock().copy_last_hex()).map_err(|e| e.to_string())?;
        }
        // 결과 섬 [판서로]: 방금 고른 범위를 확대한 채 그 모니터 판서로(정지 프레임 재사용, ≤ 150 ms)
        ACTION_TO_DRAW => {
            hide(POPOVER);
            let pressed = Instant::now();
            let h = app.clone();
            app.run_on_main_thread(move || h.state::<Ink>().lock().capture_to_draw_at(pressed)).map_err(|e| e.to_string())?;
        }
        "app.quit" => {
            let _ = app.global_shortcut().unregister_all();
            app.exit(0);
        }
        "undo" => {
            let h = app.clone();
            app.run_on_main_thread(move || {
                let ink = h.state::<Ink>();
                let (old_auto, old_tel, r, new_auto, new_tel) = {
                    let mut s = ink.lock();
                    let old_auto = s.settings().bool("update.auto");
                    let old_tel = s.settings().bool("telemetry.enabled");
                    let r = s.undo();
                    let new_auto = s.settings().bool("update.auto");
                    let new_tel = s.settings().bool("telemetry.enabled");
                    (old_auto, old_tel, r, new_auto, new_tel)
                };
                if r.ok {
                    sync_runtime_toggles(&h, old_auto, new_auto, old_tel, new_tel);
                }
            })
            .map_err(|e| e.to_string())?;
        }
        "capture.region" | "capture.fixed" | "capture.freehand" | "capture.scroll" => {
            let kind = CaptureKind::from_slot(&action["capture.".len()..]).expect("capture selection action");
            let h = app.clone();
            app.run_on_main_thread(move || start_capture(&h, kind)).map_err(|e| e.to_string())?;
        }
        "capture.repeat" => {
            let h = app.clone();
            app.run_on_main_thread(move || {
                if let Some(w) = h.get_webview_window(POPOVER) {
                    let _ = w.hide();
                }
                let fallback = take_tray_fallback_window(&h);
                h.state::<Ink>().lock().repeat_capture(fallback);
            }).map_err(|e| e.to_string())?;
        }
        "capture.desktop" | "capture.pickWindow" | "capture.last" | "capture.delay" => {
            let slot = action["capture.".len()..].to_owned();
            let h = app.clone();
            app.run_on_main_thread(move || {
                if let Some(w) = h.get_webview_window(POPOVER) {
                    let _ = w.hide();
                }
                h.state::<Ink>().lock().start_quick(&slot);
            }).map_err(|e| e.to_string())?;
        }
        "capture.scrollFinish" | "capture.scrollCancel" => {
            let finish = action == "capture.scrollFinish";
            let h = app.clone();
            app.run_on_main_thread(move || {
                let ink = h.state::<Ink>();
                let mut service = ink.lock();
                if finish {
                    service.finish_scroll_capture();
                } else {
                    service.cancel_scroll_capture();
                }
            }).map_err(|e| e.to_string())?;
        }
        "capture.window" => {
            let h = app.clone();
            app.run_on_main_thread(move || {
                if let Some(w) = h.get_webview_window(POPOVER) {
                    let _ = w.hide();
                }
                let fallback = take_tray_fallback_window(&h);
                h.state::<Ink>().lock().trigger_quick_capture(fallback);
            })
            .map_err(|e| e.to_string())?;
        }
        "capture.active" => {
            let h = app.clone();
            app.run_on_main_thread(move || {
                if let Some(w) = h.get_webview_window(POPOVER) {
                    let _ = w.hide();
                }
                let fallback = take_tray_fallback_window(&h);
                h.state::<Ink>().lock().capture_active_window_with(fallback, false);
            })
            .map_err(|e| e.to_string())?;
        }
        "draw" | "board" | "draw.restore" => {
            let kind = match action.as_str() {
                "draw" => ink_app::DrawKind::Draw,
                "board" => ink_app::DrawKind::Board,
                _ => ink_app::DrawKind::Restore,
            };
            let h = app.clone();
            app.run_on_main_thread(move || start_draw(&h, kind)).map_err(|e| e.to_string())?;
        }
        // 섬 단추 → 판서 엔진(멈춤 도형 [바꾸기] · 모두 지우기 [되돌리기])
        "draw.acceptSuggestion" | "draw.undo" => {
            let command = action.trim_start_matches("draw.").to_string();
            let h = app.clone();
            app.run_on_main_thread(move || {
                h.state::<Ink>().lock().draw_command(&command);
            })
            .map_err(|e| e.to_string())?;
        }
        // 녹화(단계 6.3·6.5): 트레이 시작·중지 · 녹화 섬 [중지]·[버리기] · 복구 섬 [저장 시도]·[지우기]
        "record.toggle" | "record.stop" | "record.discard" | "record.recoverSave" | "record.recoverDelete" => {
            hide(POPOVER);
            let h = app.clone();
            let action = action.clone();
            app.run_on_main_thread(move || {
                let ink = h.state::<Ink>();
                let mut s = ink.lock();
                match action.as_str() {
                    "record.toggle" => s.toggle_record(),
                    "record.stop" => s.stop_recording(),
                    "record.discard" => s.discard_recording(),
                    "record.recoverSave" => s.recover_leftovers(true),
                    _ => s.recover_leftovers(false),
                }
            })
            .map_err(|e| e.to_string())?;
        }
        "pins.closeAll" => {
            let h = app.clone();
            app.run_on_main_thread(move || {
                h.state::<Ink>().lock().pin_close_all();
            })
            .map_err(|e| e.to_string())?;
        }
        "pins.toggleVisibility" => {
            let h = app.clone();
            app.run_on_main_thread(move || {
                h.state::<Ink>().lock().toggle_pins_visibility();
            })
            .map_err(|e| e.to_string())?;
        }
        "pins.fromClipboard" => {
            hide(POPOVER);
            let h = app.clone();
            app.run_on_main_thread(move || {
                let outcome = h.state::<Ink>().lock().request_clipboard_pin(Instant::now());
                if let HotkeyOutcome::PinFromClipboard(ticket) = outcome {
                    h.state::<adapters::ClipboardWorker>().enqueue(ticket);
                }
            })
            .map_err(|e| e.to_string())?;
        }
        "capture.cancel" => {
            let h = app.clone();
            app.run_on_main_thread(move || h.state::<Ink>().lock().end_capture()).map_err(|e| e.to_string())?;
        }
        "zoom" => {
            hide(POPOVER);
            let h = app.clone();
            app.run_on_main_thread(move || h.state::<Ink>().lock().start_zoom()).map_err(|e| e.to_string())?;
        }
        "timer.open" => {
            hide(POPOVER);
            timer::open_or_focus(&app);
        }
        "timer.new" => {
            hide(POPOVER);
            timer::open_new(&app);
        }
        "timer.closeAll" => {
            hide(POPOVER);
            timer::close_all(&app);
        }
        // 첫 실행 카드·설정 점검이 1초마다(R2-ONB-2): 권한을 다시 읽고 바뀌었을 때만 상태를 보낸다(두 OS — Windows는 아무 일도 없음)
        ink_app::ACTION_PERM_REFRESH => {
            let h = app.clone();
            app.run_on_main_thread(move || {
                h.state::<Ink>().lock().poll_permissions();
            })
            .map_err(|e| e.to_string())?;
        }
        // 맥 권한(M10): 단추 하나로 요청 + 정확한 설정 칸 열기. 켜는 것은 사용자가 한다
        #[cfg(target_os = "macos")]
        ink_app::ACTION_PERM_SCREEN => {
            hide(POPOVER);
            let h = app.clone();
            app.run_on_main_thread(move || {
                let ink = h.state::<Ink>();
                let mut s = ink.lock();
                let lang = s.lang();
                s.end_capture();
                ink_platform_macos::permissions::request_screen();
                // 켠 뒤에는 다시 시작해야 반영된다(그 순간 macOS도 "종료 후 다시 열기"를 묻는다)
                s.island(
                    IslandEvent::new(IslandKind::Info, tr_for(lang, "plugin.perm.screenGuide"))
                        .detail(tr_for(lang, "plugin.perm.relaunchDetail"))
                        .button(&tr_for(lang, "plugin.perm.relaunchBtn"), ACTION_RELAUNCH, None)
                        .duration_ms(PERMISSION_WAIT.as_millis() as u32),
                );
            })
            .map_err(|e| e.to_string())?;
        }
        #[cfg(target_os = "macos")]
        ink_app::ACTION_PERM_AX => {
            hide(POPOVER);
            let h = app.clone();
            app.run_on_main_thread(move || {
                let ink = h.state::<Ink>();
                let mut s = ink.lock();
                let lang = s.lang();
                s.end_capture();
                ink_platform_macos::permissions::request_accessibility();
                s.island(
                    IslandEvent::new(IslandKind::Info, tr_for(lang, "plugin.perm.axGuide"))
                        .detail(tr_for(lang, "plugin.perm.axDetail"))
                        .duration_ms(PERMISSION_WAIT.as_millis() as u32),
                );
            })
            .map_err(|e| e.to_string())?;
            // 손쉬운 사용은 켜자마자 반영된다 → 1초마다 보고 켜지면 알린다(다시 시작 필요 없음)
            let h = app.clone();
            tauri::async_runtime::spawn(async move {
                let until = Instant::now() + PERMISSION_WAIT;
                while Instant::now() < until {
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    if ink_platform_macos::permissions::accessibility() {
                        let app = h.clone();
                        let _ = h.run_on_main_thread(move || {
                            let ink = app.state::<Ink>();
                            let mut s = ink.lock();
                            let lang = s.lang();
                            s.refresh_permissions();
                            s.island(IslandEvent::new(IslandKind::Result, tr_for(lang, "plugin.perm.axGranted")));
                            let _ = app.emit(EVT_STATE, &s.state());
                        });
                        return;
                    }
                }
            });
        }
        #[cfg(target_os = "macos")]
        ink_app::ACTION_PERM_MIC => {
            hide(POPOVER);
            // 아직 묻지 않았으면 macOS 허용 창, 이미 정해졌으면(꺼짐) 시스템 설정 › 마이크 칸
            let asked = app.state::<Ink>().lock().request_microphone_if_undetermined();
            if !asked {
                ink_platform_macos::permissions::open_microphone_settings();
            }
        }
        #[cfg(windows)]
        ink_app::ACTION_PERM_MIC => {
            hide(POPOVER);
            ink_platform_windows::microphone::open_settings()?;
        }
        ink_app::ACTION_FKEY_VERIFY => {
            let h = app.clone();
            app.run_on_main_thread(move || {
                h.state::<Ink>().lock().mark_fkey_verified();
            })
            .map_err(|e| e.to_string())?;
        }
        ink_app::ACTION_FKEY_RESET => {
            let h = app.clone();
            app.run_on_main_thread(move || {
                h.state::<Ink>().lock().clear_fkey_verified();
            })
            .map_err(|e| e.to_string())?;
        }
        ink_app::ACTION_FKEY_OPEN_SETTINGS => {
            #[cfg(target_os = "macos")]
            ink_platform_macos::keyboard::open_keyboard_settings();
        }
        ink_app::ACTION_FKEY_OPEN_LOGI => {
            #[cfg(target_os = "macos")]
            {
                let _ = ink_platform_macos::keyboard::open_logi_options();
            }
            #[cfg(windows)]
            {
                let _ = ink_platform_windows::keyboard::open_logi_options();
            }
        }
        ACTION_RELAUNCH => app.restart(),
        other => {
            hide(POPOVER);
            let h = app.clone();
            let other = other.to_string();
            app.run_on_main_thread(move || not_ready(&h, &other)).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

// ───────────────────────── 조립 ─────────────────────────

#[cfg(any(target_os = "macos", test))]
#[derive(Default)]
struct TrackedRectSlot {
    latest: Option<Option<ink_domain::geometry::PhysRect>>,
    scheduled: bool,
}

/// 창 추적 녹화 위치 갱신을 한 칸으로 병합해 지연 작업이 한 번에 하나만 돌도록 묶는다.
#[cfg(any(target_os = "macos", test))]
#[derive(Default)]
struct TrackedWindowRectQueue {
    state: Mutex<TrackedRectSlot>,
}

#[cfg(any(target_os = "macos", test))]
impl TrackedWindowRectQueue {
    fn push(&self, rect: Option<ink_domain::geometry::PhysRect>) -> bool {
        let mut slot = self.state.lock().unwrap_or_else(|e| e.into_inner());
        slot.latest = Some(rect);
        if slot.scheduled {
            return false;
        }
        slot.scheduled = true;
        true
    }

    fn take(&self) -> Option<Option<ink_domain::geometry::PhysRect>> {
        let mut slot = self.state.lock().unwrap_or_else(|e| e.into_inner());
        slot.scheduled = false;
        slot.latest.take()
    }
}

fn package_runtime() -> Box<dyn ink_app::PackageRuntime> {
    #[cfg(windows)]
    {
        Box::new(ink_platform_windows::package::WindowsPackageRuntime)
    }
    #[cfg(not(windows))]
    {
        Box::new(ink_app::UnpackagedRuntime)
    }
}

fn setup<R: Runtime>(app: &AppHandle<R>) -> Result<(), Box<dyn std::error::Error>> {
    let started = Instant::now();
    app.manage(PopoverClock::default());
    app.manage(Mutex::new(TrayClickState::default()));
    #[cfg(windows)]
    app.manage(PopoverAnchorWin::default());
    #[cfg(windows)]
    app.manage(Mutex::new(TrayPinTarget::default()));
    #[cfg(target_os = "macos")]
    app.manage(PopoverAnchor::default());
    app.manage(IslandGen::default());
    app.manage(CaptureToastState::default());
    app.manage(IslandDockState::default());
    app.manage(SettingsTracker::default());
    app.manage(HotkeySlots::default());
    let frames = FrameStore::default();
    app.manage(frames.clone());
    let thumbs = adapters::ThumbStore::default();
    app.manage(thumbs.clone());
    let pin_store = pins::PinStore::default();
    app.manage(pin_store.clone());
    app.manage(pin_toolbar::PinToolbarStore::default());
    app.manage(timer::TimerStore::default());
    app.manage(adapters::ClipboardWorker::new(app.clone()));
    // 핀 오른쪽 클릭 메뉴(pin:<동작>:<id>) → 메뉴 트래킹 종료 뒤 다음 런루프 턴에서 안전 실행
    app.on_menu_event(|app, event| {
        let Some((action, id)) = pins::parse_menu_id(event.id().as_ref()) else { return };
        dispatch_pin_menu_action(app, id, action.to_string());
    });

    let exe_dir = std::env::current_exe()?.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let config_dir = app.path().config_dir()?;
    let user_dir = config_dir.join(APP_DIR);
    let legacy = config_dir.join(LEGACY_DIR);
    if !user_dir.exists() && legacy.is_dir() {
        // 이름 바꾸기 전에 쓰던 설정을 그대로 가져간다. 실패하면 새 폴더에서 처음부터.
        let _ = std::fs::rename(&legacy, &user_dir);
    }
    let pkg_runtime = package_runtime();
    let channel = pkg_runtime.channel();
    let (dir, portable) = ink_store::resolve_dir(&exe_dir, &user_dir, channel);
    let telemetry_dir = dir.clone();
    let (screen, raw_windows, monitors) = screen_ports();
    let self_layout = surfaces::SelfLayoutStore::default();
    app.manage(self_layout.clone());
    let windows: Box<dyn WindowCatalog> = Box::new(surfaces::TauriWindowCatalog::new(app.clone(), raw_windows, self_layout));
    let ports = Ports {
        hotkeys: Box::new(TauriHotkeys { app: app.clone() }),
        probe: probe(),
        store: Box::new(ink_store::JsonFileStore::new(dir, portable)),
        notifier: Box::new(TauriNotifier {
            app: app.clone(),
            tray_mode: Mutex::new(None),
            tray_tooltip: Mutex::new(None),
            last_lang: Mutex::new(None),
            capture_island_rect: Mutex::new(None),
            last_island_state: Mutex::new(None),
            last_dark: Mutex::new(None),
            mode_island_active: AtomicBool::new(false),
            last_mode_variant: Mutex::new(None),
        }),
        screen,
        windows,
        monitors,
        overlay: Box::new(TauriOverlayHost::new(app.clone(), frames, thumbs)),
        elements: element_source(app),
        vision: vision_source(app),
        clipboard: Box::new(adapters::TauriClipboard { app: app.clone() }),
        files: Box::new(adapters::TauriFiles { app: app.clone() }),
        clock: Box::new(adapters::SystemClock),
        pins: Box::new(pins::TauriPinHost::new(app.clone(), pin_store)),
    };
    let mut service = InkService::new(ports, Platform::current(), app.package_info().version.to_string());
    #[cfg(windows)]
    {
        service.set_window_pinner(Box::new(ink_platform_windows::topmost::WinWindowPinner::default()));
        service.cleanup_on_start();
    }
    service.set_package_runtime(pkg_runtime);
    #[cfg(windows)]
    if channel.is_packaged() {
        service.set_autostart(Box::new(ink_platform_windows::package::WindowsStartupTaskAutostart::default()));
    }
    // 실시간 확대(Alt+2): Windows = Magnification API + HUD, 맥 = SCStream 돋보기 + HUD(M13), 그 밖 = 없음
    service.set_magnifier(zoom_hud::magnifier(app));
    // 녹화(단계 6.3): 임시 파일은 %TEMP%의 shookshok 폴더, 저장 폴더가 비면 사진 폴더의 shookshok
    #[cfg(windows)]
    {
        let pictures = app.path().picture_dir().unwrap_or_else(|_| std::env::temp_dir()).join(APP_DIR);
        service.set_recorder(Box::new(ink_platform_windows::recorder::WinRecorder::new(std::env::temp_dir().join(APP_DIR), pictures)));
    }
    // 맥 녹화(M15): SCStream → AVAssetWriter(H.264 + AAC). 임시 폴더 = $TMPDIR/Shookshok, 기본 저장 = 사진/Shookshok
    #[cfg(target_os = "macos")]
    {
        let pictures = app.path().picture_dir().unwrap_or_else(|_| std::env::temp_dir()).join(APP_DIR);
        let h = app.clone();
        let rect_queue = std::sync::Arc::new(TrackedWindowRectQueue::default());
        let rec = ink_platform_macos::recorder::MacRecorder::new(std::env::temp_dir().join(APP_DIR), pictures).with_window_rect_callback(move |rect| {
            // 녹화 시작은 메인 스레드에서 서비스 잠금을 쥔 채 처음 자리를 알린다. `run_on_main_thread`는 메인 스레드에서
            // 부르면 그 자리에서 실행되어 같은 잠금을 다시 잡고 앱 전체가 멈췄다(2026-11-28 맥 창 녹화 실기).
            // 최신 값 한 칸 + 대기 표시로 병합해 지연 작업을 한 번에 하나만 띄우고 최신 rect만 반영한다.
            if !rect_queue.push(rect) {
                return;
            }
            let q = rect_queue.clone();
            crate::overlay::defer(&h, move |app| {
                if let Some(ink) = app.try_state::<Ink>() {
                    let mut s = ink.lock();
                    if let Some(latest) = q.take() {
                        s.on_tracked_window_rect(latest);
                    }
                } else {
                    let _ = q.take();
                }
            });
        });
        service.set_recorder(Box::new(rec));
    }
    // 개발용 사람 정답 도구: 확정할 때마다 인식 시험 사례를 쓴다(시험 문서 화면에서만, 08 §5.2)
    if let Ok(dir) = std::env::var("SCREEN_INK_CASE_DIR") {
        log::warn!("recognition cases will be written on every confirm");
        service.set_case_dir(Some(dir));
    }
    let failed = service.start();
    let wizard_trigger = service.startup_wizard_trigger();
    let autostart = service.settings().bool("general.autostart");
    let telemetry_enabled = service.settings().bool("telemetry.enabled");
    let telemetry = telemetry::NativeTelemetry::start(
        telemetry_dir,
        telemetry::channel_wire_label(channel, portable).to_string(),
        app.package_info().version.to_string(),
        telemetry_enabled,
    );
    ink_app::TelemetrySink::record(
        &*telemetry,
        ink_app::TelemetryEvent::passive("app_started", None).prop("autostart", autostart),
    );
    service.set_telemetry(telemetry.clone());
    app.manage(telemetry);
    let initial = service.state();
    log::info!("ShookShok ready: {} hotkey(s) not registered", failed);
    app.manage(overlay::CaptureChannels::default());
    app.manage(overlay::LastOutsideCursor::default());
    app.manage(Ink(Mutex::new(service)));

    // 창·트레이는 플러그인 초기화가 끝난 뒤 이벤트 루프에서 만든다. 플러그인 setup은 플러그인 목록
    // 잠금을 쥔 채 돌고, 창을 만들면 창 생성 훅이 같은 잠금을 잡아 교착된다. 다른 스레드에서
    // run_on_main_thread를 부르면 즉시 실행이 아니라 이벤트 루프 대기열로 들어간다.
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let h = handle.clone();
        if let Err(e) = handle.run_on_main_thread(move || {
            if let Err(e) = finish_setup(&h, initial, wizard_trigger, autostart, started) {
                log::error!("ShookShok setup failed: {e}");
            }
        }) {
            log::error!("ShookShok setup could not be scheduled: {e}");
        }
    });
    Ok(())
}

fn presentation_probe() -> std::sync::Arc<dyn ink_app::ports::PresentationProbe> {
    #[cfg(all(windows, feature = "exe-updater"))]
    {
        std::sync::Arc::new(ink_platform_windows::package::WindowsPresentationProbe)
    }
    #[cfg(target_os = "macos")]
    {
        std::sync::Arc::new(ink_platform_macos::MacPresentationProbe)
    }
    #[cfg(not(any(target_os = "macos", all(windows, feature = "exe-updater"))))]
    {
        std::sync::Arc::new(ink_app::ports::NoopPresentationProbe)
    }
}

fn finish_setup<R: Runtime>(app: &AppHandle<R>, initial: InkState, wizard_trigger: ink_app::StartupWizardTrigger, autostart: bool, started: Instant) -> tauri::Result<()> {
    build_static_windows(app)?;
    // 업데이트·재서명 뒤 화면 기록 권한이 풀렸는지(M10) — 섬 화면이 준비된 뒤에 알린다
    let h = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let app = h.clone();
        let _ = h.run_on_main_thread(move || app.state::<Ink>().lock().startup_permission_check());
    });
    if let Err(e) = zoom_hud::build(app) {
        log::error!("zoom hud window: {e}");
    }
    // B-20: 시작 마법사 예정 시 온보딩 플래그를 스케줄러 시작 전에 먼저 세워 초기 팝업 경합을 막는다.
    if wizard_trigger != ink_app::StartupWizardTrigger::Silent {
        update::set_onboarding_open(app, true);
    }
    // 자동 업데이트: 실행 시(적응형 지연)와 약 1시간마다(설정에서 끄면 자동 통신 0)
    update::schedule(app, presentation_probe());
    // 맥: 독 아이콘 없이 메뉴 막대에만(트레이 앱), 섬은 오버레이 위·모든 Space
    #[cfg(target_os = "macos")]
    {
        let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);
        use ink_platform_macos::window::{configure, Role};
        let dark = chrome::is_dark_for_app(app);
        for (label, role) in [
            (ISLAND, Role::Island),
            (CAPTURE_TOAST, Role::Island),
            (pin_toolbar::PIN_TOOLBAR, Role::PinToolbar),
            (POPOVER, Role::Popover),
        ] {
            if let Some(w) = app.get_webview_window(label) {
                if let Ok(ns) = w.ns_window() {
                    configure(ns, role);
                }
                if label == POPOVER {
                    chrome::apply_class_a(&w, true, dark);
                } else {
                    chrome::apply_class_b(&w, true);
                }
            }
        }
    }
    exclude_from_capture(app, ISLAND);
    exclude_from_capture(app, CAPTURE_TOAST);
    exclude_from_capture(app, pin_toolbar::PIN_TOOLBAR);
    exclude_from_capture(app, POPOVER);
    exclude_from_capture(app, rec_frame::REC_FRAME);
    listen_system_events(app);
    start_ticker(app);
    let mode = if initial.hotkeys_enabled { TrayMode::Ready } else { TrayMode::Off };
    let _tray = TrayIconBuilder::with_id(TRAY_ID)
        .icon(tray_image(mode, light_taskbar()))
        .tooltip(tooltip(&initial))
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            // 클릭하면 작업 표시줄이 먼저 활성화될 수 있어 아이콘에 들어온 순간의 대상도 기억한다.
            #[cfg(windows)]
            if matches!(event, TrayIconEvent::Enter { .. } | TrayIconEvent::Leave { .. }) {
                let app = tray.app_handle();
                let target = if matches!(event, TrayIconEvent::Enter { .. }) {
                    app.state::<Ink>().lock().foreground_for_tray()
                } else {
                    None
                };
                app.state::<Mutex<TrayPinTarget>>().lock().unwrap_or_else(|e| e.into_inner()).before_click = target;
            }
            // 왼쪽 싱글 클릭 = 팝오버(더블클릭 대기), 왼쪽 더블클릭 = 설정 창, 오른쪽·가운데 클릭 = 즉시 팝오버
            let app = tray.app_handle();
            let now = Instant::now();
            let action = match event {
                TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Down, .. } => {
                    app.state::<Mutex<TrayClickState>>().lock().unwrap_or_else(|e| e.into_inner()).on_left_down(now)
                }
                TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, rect, .. } => {
                    let active_or_just_closed = popover_active_or_just_closed(app);
                    app.state::<Mutex<TrayClickState>>()
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .on_left_up(now, rect, active_or_just_closed)
                }
                TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } => {
                    app.state::<Mutex<TrayClickState>>().lock().unwrap_or_else(|e| e.into_inner()).on_left_double_click(now)
                }
                TrayIconEvent::Click { button_state: MouseButtonState::Up, rect, .. } => {
                    app.state::<Mutex<TrayClickState>>().lock().unwrap_or_else(|e| e.into_inner()).on_other_button_up(rect)
                }
                _ => TrayClickAction::None,
            };
            match action {
                TrayClickAction::None => {}
                TrayClickAction::TogglePopover(rect) => {
                    toggle_popover(app, rect);
                }
                TrayClickAction::ScheduleSingleClick { gen, delay } => {
                    #[cfg(windows)]
                    {
                        let target = app.state::<Ink>().lock().foreground_for_tray();
                        let state = app.state::<Mutex<TrayPinTarget>>();
                        let mut saved = state.lock().unwrap_or_else(|e| e.into_inner());
                        saved.pending = target.or(saved.before_click);
                    }
                    let h = app.clone();
                    let _ = std::thread::Builder::new().name("shookshok-tray-click".into()).spawn(move || {
                        std::thread::sleep(delay);
                        let h_main = h.clone();
                        let _ = h.run_on_main_thread(move || {
                            let rect = h_main
                                .state::<Mutex<TrayClickState>>()
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .on_timer(gen);
                            if let Some(rect) = rect {
                                toggle_popover(&h_main, rect);
                            }
                        });
                    });
                }
                TrayClickAction::OpenSettings => {
                    #[cfg(windows)]
                    {
                        app.state::<Mutex<TrayPinTarget>>()
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .pending = None;
                    }
                    log::info!("tray double-click: open settings");
                    let h = app.clone();
                    let _ = app.run_on_main_thread(move || open_settings(&h));
                }
            }
        })
        .build(app)?;
    #[cfg(target_os = "macos")]
    if let Err(e) = _tray.with_inner_tray_icon(|tray| {
        if let Some(item) = tray.ns_status_item() {
            ink_platform_macos::events::observe_menu_bar(&item);
        }
    }) {
        log::warn!("메뉴 막대 단추의 모양을 관찰하지 못했습니다: {e}");
    }

    sync_autostart(app, autostart);
    // 계측 줄(05 §9): 창 제목·파일 이름 없이 시간만
    log::info!("launch time {} ms", started.elapsed().as_millis());
    match wizard_trigger {
        ink_app::StartupWizardTrigger::FreshInstall => {
            app.state::<Ink>().lock().commit_wizard_opened();
            open_wizard_window(app, 0, false);
        }
        ink_app::StartupWizardTrigger::ResumeOnce(step) => {
            open_wizard_window(app, step, false);
        }
        ink_app::StartupWizardTrigger::Silent => {}
    }
    Ok(())
}

/// 서비스 틱(250 ms): 지연 캡처 카운트다운 · 녹화 섬 경과 · 녹화기 스스로 멈춤 · 남은 녹화 복구 제안(단계 6).
/// 창이 다 만들어진 뒤에 시작해 첫 틱의 복구 섬이 섬 창에 닿게 한다.
fn start_ticker<R: Runtime>(app: &AppHandle<R>) {
    let handle = app.clone();
    let _ = std::thread::Builder::new().name("shookshok-tick".into()).spawn(move || loop {
        std::thread::sleep(Duration::from_millis(250));
        let h = handle.clone();
        let sent = handle.run_on_main_thread(move || {
            if let Some(ink) = h.try_state::<Ink>() {
                ink.lock().tick();
            }
        });
        if sent.is_err() {
            break;
        }
    });
}

#[cfg(any(windows, target_os = "macos"))]
static LAST_THEME_DARK: std::sync::atomic::AtomicI8 = std::sync::atomic::AtomicI8::new(-1);

#[cfg(any(windows, target_os = "macos"))]
fn record_last_theme_dark<R: Runtime>(app: &AppHandle<R>) {
    let pref = app.state::<Ink>().lock().settings().str("general.theme").to_string();
    LAST_THEME_DARK.store(i8::from(chrome::resolve_dark(&pref)), std::sync::atomic::Ordering::SeqCst);
}

#[cfg(any(windows, target_os = "macos"))]
fn handle_system_event<R: Runtime>(h: &AppHandle<R>, ev: SystemEvent) {
    if matches!(ev, SystemEvent::TrayAppearanceChange) {
        log::debug!("system event {ev:?}");
        h.state::<Ink>().lock().on_system_event(ev);
        return;
    }
    #[cfg(target_os = "macos")]
    if matches!(ev, SystemEvent::ThemeChange) {
        let pref = h.state::<Ink>().lock().settings().str("general.theme").to_string();
        let next = i8::from(chrome::resolve_dark(&pref));
        if LAST_THEME_DARK.swap(next, std::sync::atomic::Ordering::SeqCst) == next {
            return;
        }
    }
    log::info!("system event {ev:?}");
    let is_display = matches!(ev, SystemEvent::DisplayChange);
    let theme_pref = {
        let ink = h.state::<Ink>();
        let mut s = ink.lock();
        s.on_system_event(ev);
        s.settings().str("general.theme").to_string()
    };
    if is_display {
        reconcile_settings_window_on_display_change(h);
    }
    match ev {
        SystemEvent::ThemeChange | SystemEvent::Resume | SystemEvent::Unlock | SystemEvent::DisplayChange => {
            let dark = chrome::resolve_dark(&theme_pref);
            LAST_THEME_DARK.store(i8::from(dark), std::sync::atomic::Ordering::SeqCst);
            chrome::sync_class_a_theme(h, dark);
            chrome::restore_all_transparent_windows(h);
            timer::sync_theme(h, dark);
            if matches!(ev, SystemEvent::Resume) {
                timer::on_system_resume(h);
            }
        }
        _ => {}
    }
    update::on_system_event(h, ev);
}

/// 잠금·절전·디스플레이 변경·테마(R-SYS-3). 사건 스레드 → 메인 스레드로 넘겨 서비스에.
fn listen_system_events<R: Runtime>(app: &AppHandle<R>) {
    #[cfg(any(windows, target_os = "macos"))]
    record_last_theme_dark(app);
    #[cfg(windows)]
    {
        let handle = app.clone();
        ink_platform_windows::events::listen(move |ev: SystemEvent| {
            let h = handle.clone();
            let _ = handle.run_on_main_thread(move || handle_system_event(&h, ev));
        });
    }
    #[cfg(target_os = "macos")]
    {
        let handle = app.clone();
        ink_platform_macos::events::listen(move |ev: SystemEvent| {
            let h = handle.clone();
            let _ = handle.run_on_main_thread(move || handle_system_event(&h, ev));
        });
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let _ = app;
}

/// 전역 단축키 플러그인(처리기 = 눌린 칸을 서비스로). screen-ink 플러그인보다 **먼저** 붙여야 한다.
pub fn global_shortcut<R: Runtime>() -> TauriPlugin<R> {
    tauri_plugin_global_shortcut::Builder::new()
        .with_handler(|app, shortcut, event| {
            if event.state() != ShortcutState::Pressed {
                return;
            }
            // 진입 계측(M1)의 시작점 = 키 메시지를 받은 이 순간
            let pressed = Instant::now();
            let Some(slots) = app.try_state::<HotkeySlots>() else { return };
            let slot = slots.0.lock().unwrap_or_else(|e| e.into_inner()).get(&shortcut.id()).cloned();
            if let Some(slot) = slot {
                let h = app.clone();
                let _ = app.run_on_main_thread(move || on_hotkey(&h, &slot, pressed));
            }
        })
        .build()
}

/// 앱에 붙이는 문 — 필요한 플러그인을 순서대로 붙인다(플러그인 setup 안에서 `app.plugin()`을 부르면
/// 플러그인 목록 잠금을 다시 잡아 교착되므로 Builder 단계에서). Tidy도 같은 한 줄로 붙인다.
pub fn install<R: Runtime>(builder: tauri::Builder<R>) -> tauri::Builder<R> {
    builder
        .plugin(global_shortcut())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        .plugin(tauri_plugin_dialog::init())
        .plugin(init())
}

#[tauri::command]
fn get_update_state() -> update::UpdateStateEnvelope {
    update::current_state_envelope()
}

#[tauri::command]
fn get_update_check_result(request_id: String) -> Option<update::UpdateCheckFinishedPayload> {
    update::get_update_check_result(&request_id)
}

#[tauri::command]
fn report_self_layout<R: Runtime>(
    win: tauri::WebviewWindow<R>,
    app: AppHandle<R>,
    boxes: Vec<surfaces::ReportedDomBox>,
    rev: Option<u64>,
    scale: Option<f64>,
    label: Option<String>,
) {
    let win_label = win.label().to_string();
    let lbl = if win_label.is_empty() { label.unwrap_or_default() } else { win_label };
    if lbl.is_empty() {
        return;
    }
    let Some((inner_origin, outer_size, eff_scale)) = surfaces::window_phys_geometry(&win, scale) else {
        return;
    };
    let geometry_rev = rev.unwrap_or(1);
    if let Some(sls) = app.try_state::<surfaces::SelfLayoutStore>() {
        sls.record(&lbl, geometry_rev, inner_origin, outer_size, eff_scale, &boxes);
    }
}

/// screen-ink 플러그인 자체. 보통은 [`install`]을 쓴다.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    PluginBuilder::new("screen-ink")
        .invoke_handler(tauri::generate_handler![
            get_state,
            get_storage_stats,
            get_update_state,
            get_update_check_result,
            update_setting,
            preview_shortcut,
            set_shortcut,
            reset_shortcut_group,
            undo,
            set_hotkeys_enabled,
            shortcut_capture,
            save_pdf,
            system_fonts,
            audio_inputs,
            text_focus,
            run,
            preview_import,
            apply_import,
            reset_all,
            overlay_ready,
            capture_channel,
            capture_input,
            pin_info,
            pin_action,
            pin_zoom,
            pin_fit,
            pin_reflow,
            pin_resize_start,
            pin_resize_step,
            pin_resize_end,
            pin_reset_size,
            pin_copy_text,
            pin_toolbar_open,
            pin_toolbar_sync,
            pin_toolbar_close,
            pin_toolbar_command,
            pin_toolbar_layout,
            pin_toolbar_set_focusable,
            pin_toolbar_drag_start,
            pin_toolbar_drag_step,
            pin_toolbar_drag_end,
            draw_ready,
            draw_frame,
            draw_finish,
            draw_restore,
            draw_export,
            draw_export_reserve,
            draw_island,
            draw_pen_metrics,
            zoom_input,
            capture_annotations,
            capture_commit_annotated,
            export_diagnostics,
            ui_log,
            timer::timer_ready,
            timer::timer_set_capture_exclude,
            timer::timer_other_rects,
            timer::timer_claim_audio,
            timer::timer_set_active,
            timer::timer_force_close_all,
            save_last_with,
            set_capture_toast_focusable,
            report_self_layout,
            telemetry::analytics_track,
            telemetry::get_telemetry_preview
        ])
        .register_asynchronous_uri_scheme_protocol(overlay::SCHEME, |ctx, req, responder| {
            let app = ctx.app_handle().clone();
            tauri::async_runtime::spawn_blocking(move || {
                responder.respond(overlay::serve_async(&app, &req));
            });
        })
        .setup(|app, _api| setup(app))
        .on_event(|_app, event| {
            if matches!(event, RunEvent::ExitRequested { code: Some(_), .. }) {
                update::begin_shutdown(_app);
            }
            if matches!(event, RunEvent::ExitRequested { code: Some(_), .. } | RunEvent::Exit) {
                if let Some(t) = _app.try_state::<Arc<telemetry::NativeTelemetry>>() {
                    t.flush_shutdown();
                }
            }
            if matches!(event, RunEvent::Exit) {
                update::flush_shutdown(_app);
            }
            if matches!(event, RunEvent::ExitRequested { code: Some(_), .. } | RunEvent::Exit) {
                capture_and_flush_settings(_app);
                #[cfg(windows)]
                if let Some(ink) = _app.try_state::<Ink>() { ink.lock().unpin_all(false); }
            }
            // 트레이 상주 앱: 마지막 창을 닫아도 끝나지 않는다(끝내기는 팝오버 [끝내기] = exit(0))
            if let RunEvent::ExitRequested { api, code, .. } = event {
                if code.is_none() {
                    api.prevent_exit();
                }
            }
        })
        .build()
}

#[cfg(test)]
mod tests {
    #[test]
    fn windows_글꼴_목록에서_집_이름만() {
        let names = ["Malgun Gothic (TrueType)", "Malgun Gothic Bold (TrueType)", "Segoe UI & Segoe UI Semilight (TrueType)"];
        let mut v = names.into_iter().flat_map(super::windows_family_names).collect();
        super::tidy_font_names(&mut v);
        assert_eq!(v, ["Malgun Gothic", "Segoe UI"]);
        assert_eq!(super::windows_family_names("맑은 고딕 Bold (TrueType)"), ["맑은 고딕"]);
    }

    use super::*;
    use tauri::http::{HeaderMap, HeaderName, HeaderValue};

    #[test]
    fn 내보내기_머리글은_대소문자와_무관하게_읽는다() {
        let mut h = HeaderMap::new();
        for (k, v) in [("X-Ink-Action", "save"), ("X-INK-W", "1920"), ("x-ink-h", "1080"), ("X-Ink-Session", "4")] {
            h.insert(HeaderName::from_bytes(k.as_bytes()).unwrap(), HeaderValue::from_static(v));
        }
        let m = export_meta(&h).unwrap();
        assert_eq!((m.action, m.w, m.h, m.session, m.bgra), (ink_app::ExportAction::Save, 1920, 1080, Some(4), false));
        h.remove("x-ink-w");
        assert!(export_meta(&h).is_err());
    }

    #[test]
    fn 트레이_툴팁은_언어와_상태에_따라_바뀐다() {
        assert_eq!(tooltip_for(Lang::Ko, true, 0, 0), "슉쇽");
        assert_eq!(tooltip_for(Lang::En, true, 0, 0), "ShookShok");
        assert_eq!(tooltip_for(Lang::Ko, false, 2, 1), "슉쇽 · 단축키 꺼짐 · 맨 위 창 1개");
        assert_eq!(tooltip_for(Lang::En, false, 2, 1), "ShookShok · Shortcuts paused · 1 window on top");
        assert_eq!(tooltip_for(Lang::Ko, true, 1, 3), "슉쇽 · 키 1개 겹침 · 맨 위 창 3개");
        assert_eq!(tooltip_for(Lang::En, true, 2, 2), "ShookShok · 2 key conflicts · 2 windows on top");
    }

    #[test]
    fn 플러그인_번역_키가_모두_카탈로그에_있다() {
        let keys = [
            "common.appTitle",
            "error.settings.notSettings",
            "island.action.openFolder",
            "island.capture.annotDiscarded",
            "island.capture.annotRestoreBtn",
            "island.diag.failed",
            "island.diag.saved",
            "plugin.history.cleared.one",
            "plugin.history.cleared.other",
            "plugin.history.empty",
            "plugin.notReady",
            "plugin.perm.axDetail",
            "plugin.perm.axGranted",
            "plugin.perm.axGuide",
            "plugin.perm.relaunchBtn",
            "plugin.perm.relaunchDetail",
            "plugin.perm.screenGuide",
            "plugin.pinMenu.close",
            "plugin.pinMenu.closeAll",
            "plugin.pinMenu.copy",
            "plugin.pinMenu.save",
            "plugin.settings.exportFailed",
            "plugin.settings.exported",
            "plugin.settings.fileFilter",
            "plugin.settings.readError",
            "plugin.tray.conflicts.one",
            "plugin.tray.conflicts.other",
            "plugin.tray.paused",
            "plugin.tray.topmost.one",
            "plugin.tray.topmost.other",
            "plugin.window.island",
            "plugin.window.captureToast",
            "plugin.window.overlay",
            "plugin.window.pin",
            "plugin.window.pinToolbar",
            "plugin.window.popover",
            "plugin.window.recFrame",
            "plugin.window.settings",
            "plugin.window.wizard",
            "plugin.window.zoomHud",
        ];
        for key in keys {
            let ko = tr_for(Lang::Ko, key);
            let en = tr_for(Lang::En, key);
            assert_ne!(ko, key, "ko missing: {key}");
            assert_ne!(en, key, "en missing: {key}");
            assert!(!en.chars().any(|c| ('가'..='힣').contains(&c)), "en has hangul for {key}: {en}");
        }
    }

    #[test]
    fn 진단_로그에서_홈_이름과_하위_경로를_가린다() {
        for path in [
            "/Users/alice", "/home/alice/개인 문서", r"C:\Users\bob",
            r"C:\Users\Kim Minsoo\개인 문서", "C:/Users/bob/개인 문서",
            r"C:\\Users\\bob\\개인 문서",
        ] {
            let log = diag::sanitize_log_text(&format!("경고 {path}\n다음 줄"));
            assert!(log.starts_with("경고 ") && log.ends_with("\n다음 줄"));
            for private in ["alice", "bob", "Kim", "Minsoo", "개인", "문서"] {
                assert!(!log.contains(private), "{log}");
            }
        }
    }

    #[test]
    fn 진단_zip은_언어별_이름과_개인정보_제외_규칙을_지킨다() {
        use ink_domain::geometry::{Monitor, MonitorLayout, PhysRect};
        use ink_domain::package::InstallChannel;

        assert_eq!(diag::diag_zip_name(Lang::Ko, "2026-11-27"), "Shookshok-기록-2026-11-27.zip");
        assert_eq!(diag::diag_zip_name(Lang::En, "2026-11-27"), "Shookshok-logs-2026-11-27.zip");

        let layout = MonitorLayout::new(vec![
            Monitor { id: 0, bounds: PhysRect::new(0, 0, 2560, 1440), work: PhysRect::new(0, 0, 2560, 1400), scale: 2.0, primary: true },
        ]);
        let exported = serde_json::json!({
            "schemaVersion": 1,
            "app": "shookshok",
            "settings": {
                "values": {
                    "output.folder": "/Users/alice/Pictures/SecretClass",
                    "output.template": "비밀수업_{n}",
                    "record.micDevice": "Alice AirPods",
                    "annotate.font": "개인 서체",
                    "capture.excluded": [{ "exe": "SecretApp", "mode": "exclude", "auto": false }],
                    "general.lang": "ko"
                },
                "shortcuts": { "region": "Option+F1" }
            }
        });
        let logs = vec![
            "[INFO] capture ready 12 ms\n[DEBUG] window_title=개인정보문서\n[WARN] failed /Users/alice/Desktop/a.png and C:\\Users\\bob\\doc.hwp\n".to_string(),
        ];

        // 단축키 제외 옵션
        let entries_no_sc = diag::build_diag_entries(&diag::DiagInput {
            version: "0.2.0",
            channel: InstallChannel::Unpackaged,
            lang: Lang::Ko,
            layout: &layout,
            exported_settings: &exported,
            include_shortcuts: false,
            logs: &logs,
            date: "2026-11-27",
        });
        let names: Vec<&str> = entries_no_sc.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["environment.json", "settings.json", "logs/shookshok-1.log"]);

        let env_v: Value = serde_json::from_slice(&entries_no_sc[0].1).unwrap();
        assert_eq!(env_v["version"], "0.2.0");
        assert_eq!(env_v["monitors"]["count"], 1);
        assert_eq!(env_v["monitors"]["scales"], serde_json::json!([2.0]));
        assert_eq!(env_v["os"], std::env::consts::OS);

        let set_v: Value = serde_json::from_slice(&entries_no_sc[1].1).unwrap();
        assert_eq!(set_v["shortcutsIncluded"], false);
        assert!(set_v["settings"].get("shortcuts").is_none());
        assert_eq!(set_v["settings"]["values"]["output.folder"], "<redacted>");
        assert_eq!(set_v["settings"]["values"]["output.template"], "<redacted>");
        assert_eq!(set_v["settings"]["values"]["record.micDevice"], "<redacted>");
        assert_eq!(set_v["settings"]["values"]["annotate.font"], "<redacted>");
        assert_eq!(set_v["settings"]["values"]["capture.excludedCount"], 1);
        let set_raw = String::from_utf8(entries_no_sc[1].1.clone()).unwrap();
        assert!(!set_raw.contains("alice") && !set_raw.contains("SecretClass") && !set_raw.contains("SecretApp"));

        let log_raw = String::from_utf8(entries_no_sc[2].1.clone()).unwrap();
        assert!(!log_raw.contains("개인정보문서"));
        assert!(!log_raw.contains("/Users/alice/"));
        assert!(!log_raw.contains("\\Users\\bob\\"));
        assert!(log_raw.contains("/Users/<user>/"));
        assert!(log_raw.contains("\\Users\\<user>\\"));

        // 단축키 포함 + ZIP 포맷 검증(로컬 헤더·중앙 디렉터리·EOCD·CRC32)
        let zip = diag::build_diag_zip(&diag::DiagInput {
            version: "0.2.0",
            channel: InstallChannel::Unpackaged,
            lang: Lang::En,
            layout: &layout,
            exported_settings: &exported,
            include_shortcuts: true,
            logs: &logs,
            date: "2026-11-27",
        });
        assert_eq!(&zip[0..4], &[0x50, 0x4B, 0x03, 0x04]);
        let eocd = zip.windows(4).rposition(|w| w == [0x50, 0x4B, 0x05, 0x06]).expect("EOCD");
        let total_entries = u16::from_le_bytes([zip[eocd + 10], zip[eocd + 11]]);
        assert_eq!(total_entries, 3);
        let cd_offset = u32::from_le_bytes([zip[eocd + 16], zip[eocd + 17], zip[eocd + 18], zip[eocd + 19]]) as usize;
        assert_eq!(&zip[cd_offset..cd_offset + 4], &[0x50, 0x4B, 0x01, 0x02]);
        // 첫 번째 파일(environment.json) 크기·CRC 검증
        let crc_stored = u32::from_le_bytes([zip[14], zip[15], zip[16], zip[17]]);
        let size_stored = u32::from_le_bytes([zip[18], zip[19], zip[20], zip[21]]) as usize;
        let name_len = u16::from_le_bytes([zip[26], zip[27]]) as usize;
        let data_start = 30 + name_len;
        assert_eq!(&zip[30..data_start], b"environment.json");
        assert_eq!(diag::crc32(&zip[data_start..data_start + size_stored]), crc_stored);
    }

    #[test]
    fn 맥_창_녹화_추적_큐는_연속_갱신을_한_번으로_묶어_최종_none을_반영한다() {
        use ink_domain::geometry::PhysRect;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Arc;

        let queue = Arc::new(TrackedWindowRectQueue::default());
        let scheduled = Arc::new(AtomicUsize::new(0));
        let applied = Arc::new(Mutex::new(Vec::<Option<PhysRect>>::new()));
        let r1 = PhysRect::new(10, 20, 400, 300);
        let r2 = PhysRect::new(40, 50, 420, 320);

        let push_one = |rect: Option<PhysRect>| {
            if queue.push(rect) {
                scheduled.fetch_add(1, Ordering::SeqCst);
            }
        };
        push_one(Some(r1));
        push_one(Some(r2));
        push_one(None);

        assert_eq!(scheduled.load(Ordering::SeqCst), 1, "연속 갱신은 지연 작업을 한 번만 예약해야 한다");
        if let Some(latest) = queue.take() {
            applied.lock().unwrap().push(latest);
        }
        assert_eq!(*applied.lock().unwrap(), vec![None], "중간 r1·r2를 건너뛰고 최종 None만 반영해야 한다");

        // 드레인 뒤에는 새 갱신이 다시 예약된다.
        let r3 = PhysRect::new(100, 120, 500, 400);
        push_one(Some(r3));
        assert_eq!(scheduled.load(Ordering::SeqCst), 2);
        assert_eq!(queue.take(), Some(Some(r3)));
    }

    #[test]
    fn p2_복사_등록과_상태_반영은_성공과_즉시_실패에서_메인_스레드를_한_번만_탄다() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        // 1. 성공 시: on_main 1회, sleep 0회, complete까지 같은 호출 안에서 끝난다.
        let main_calls = AtomicUsize::new(0);
        let sleeps = AtomicUsize::new(0);
        let completed = Mutex::new(Vec::<Result<(), String>>::new());
        let main_ref = &main_calls;
        let sleeps_ref = &sleeps;
        let completed_ref = &completed;
        let res = tauri::async_runtime::block_on(drive_prepared_copy(
            7u8,
            (1, 1, vec![0; 4]),
            |attempt, prepared, thumb| {
                main_ref.fetch_add(1, Ordering::SeqCst);
                async move {
                    Ok(run_copy_attempt_on_main(
                        attempt,
                        Ok(()),
                        prepared,
                        thumb,
                        |_| Ok(()),
                        |_thumb, outcome| {
                            completed_ref.lock().unwrap().push(outcome);
                            ink_app::DrawExported { ok: true, name: None, error: None }
                        },
                    ))
                }
            },
            || {
                sleeps_ref.fetch_add(1, Ordering::SeqCst);
                async {}
            },
        ))
        .unwrap();
        assert!(res.ok);
        assert_eq!(main_calls.load(Ordering::SeqCst), 1);
        assert_eq!(sleeps.load(Ordering::SeqCst), 0);
        assert_eq!(*completed.lock().unwrap(), vec![Ok(())]);

        // 2. Busy 2회 후 성공: on_main 3회, sleep 2회.
        let main_calls = AtomicUsize::new(0);
        let sleeps = AtomicUsize::new(0);
        let completed = Mutex::new(Vec::<Result<(), String>>::new());
        let main_ref = &main_calls;
        let sleeps_ref = &sleeps;
        let completed_ref = &completed;
        let res = tauri::async_runtime::block_on(drive_prepared_copy(
            7u8,
            (1, 1, vec![0; 4]),
            |attempt, prepared, thumb| {
                let n = main_ref.fetch_add(1, Ordering::SeqCst);
                async move {
                    Ok(run_copy_attempt_on_main(
                        attempt,
                        Ok(()),
                        prepared,
                        thumb,
                        |_| if n < 2 { Err(adapters::ClipboardPutError::Busy) } else { Ok(()) },
                        |_thumb, outcome| {
                            completed_ref.lock().unwrap().push(outcome);
                            ink_app::DrawExported { ok: true, name: None, error: None }
                        },
                    ))
                }
            },
            || {
                sleeps_ref.fetch_add(1, Ordering::SeqCst);
                async {}
            },
        ))
        .unwrap();
        assert!(res.ok);
        assert_eq!(main_calls.load(Ordering::SeqCst), 3);
        assert_eq!(sleeps.load(Ordering::SeqCst), 2);
        assert_eq!(*completed.lock().unwrap(), vec![Ok(())]);

        // 3. Busy 4회 소진: on_main 4회, sleep 3회 후 오류 완료.
        let main_calls = AtomicUsize::new(0);
        let sleeps = AtomicUsize::new(0);
        let completed = Mutex::new(Vec::<Result<(), String>>::new());
        let main_ref = &main_calls;
        let sleeps_ref = &sleeps;
        let completed_ref = &completed;
        let res = tauri::async_runtime::block_on(drive_prepared_copy(
            7u8,
            (1, 1, vec![0; 4]),
            |attempt, prepared, thumb| {
                main_ref.fetch_add(1, Ordering::SeqCst);
                async move {
                    Ok(run_copy_attempt_on_main(
                        attempt,
                        Ok(()),
                        prepared,
                        thumb,
                        |_| Err(adapters::ClipboardPutError::Busy),
                        |_thumb, outcome| {
                            completed_ref.lock().unwrap().push(outcome);
                            ink_app::DrawExported::fail("clipboard")
                        },
                    ))
                }
            },
            || {
                sleeps_ref.fetch_add(1, Ordering::SeqCst);
                async {}
            },
        ))
        .unwrap();
        assert!(!res.ok);
        assert_eq!(main_calls.load(Ordering::SeqCst), 4);
        assert_eq!(sleeps.load(Ordering::SeqCst), 3);
        assert_eq!(*completed.lock().unwrap(), vec![Err("clipboard busy".to_string())]);

        // 4. 비-Busy 실패는 재시도 없이 같은 on_main에서 즉시 오류 완료.
        let main_calls = AtomicUsize::new(0);
        let sleeps = AtomicUsize::new(0);
        let completed = Mutex::new(Vec::<Result<(), String>>::new());
        let main_ref = &main_calls;
        let sleeps_ref = &sleeps;
        let completed_ref = &completed;
        let res = tauri::async_runtime::block_on(drive_prepared_copy(
            7u8,
            (1, 1, vec![0; 4]),
            |attempt, prepared, thumb| {
                main_ref.fetch_add(1, Ordering::SeqCst);
                async move {
                    Ok(run_copy_attempt_on_main(
                        attempt,
                        Ok(()),
                        prepared,
                        thumb,
                        |_| Err(adapters::ClipboardPutError::Failed("refused".into())),
                        |_thumb, outcome| {
                            completed_ref.lock().unwrap().push(outcome);
                            ink_app::DrawExported::fail("clipboard")
                        },
                    ))
                }
            },
            || {
                sleeps_ref.fetch_add(1, Ordering::SeqCst);
                async {}
            },
        ))
        .unwrap();
        assert!(!res.ok);
        assert_eq!(main_calls.load(Ordering::SeqCst), 1);
        assert_eq!(sleeps.load(Ordering::SeqCst), 0);
        assert_eq!(*completed.lock().unwrap(), vec![Err("refused".to_string())]);

        // 5. superseded 시 try_put·complete를 부르지 않고 즉시 거절한다.
        let main_calls = AtomicUsize::new(0);
        let put_calls = AtomicUsize::new(0);
        let complete_calls = AtomicUsize::new(0);
        let main_ref = &main_calls;
        let put_ref = &put_calls;
        let complete_ref = &complete_calls;
        let res = tauri::async_runtime::block_on(drive_prepared_copy(
            7u8,
            (1, 1, vec![0; 4]),
            |attempt, prepared, thumb| {
                main_ref.fetch_add(1, Ordering::SeqCst);
                async move {
                    Ok(run_copy_attempt_on_main(
                        attempt,
                        Err("superseded"),
                        prepared,
                        thumb,
                        |_| {
                            put_ref.fetch_add(1, Ordering::SeqCst);
                            Ok(())
                        },
                        |_thumb, _outcome| {
                            complete_ref.fetch_add(1, Ordering::SeqCst);
                            ink_app::DrawExported { ok: true, name: None, error: None }
                        },
                    ))
                }
            },
            || async {},
        ))
        .unwrap();
        assert!(!res.ok);
        assert_eq!(res.error.as_deref(), Some("superseded"));
        assert_eq!(main_calls.load(Ordering::SeqCst), 1);
        assert_eq!(put_calls.load(Ordering::SeqCst), 0);
        assert_eq!(complete_calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn p1_판서_내보내기_패닉과_준비_실패와_디스패치_실패는_실패_알림_경로를_탄다() {
        let reported = Mutex::new(Vec::<String>::new());
        let rep_ref = &reported;

        // 1. 작업 스레드 패닉(JoinError)
        let r1 = tauri::async_runtime::block_on(resolve_worker_export_outcome(
            Err("worker panicked".to_string()),
            |_out: ()| async { Ok(ink_app::DrawExported { ok: true, name: None, error: None }) },
            |reason| async move {
                rep_ref.lock().unwrap().push(reason);
                Ok(ink_app::DrawExported::fail("clipboard"))
            },
        ))
        .unwrap();
        assert!(!r1.ok);

        // 2. 준비 실패(prepare_draw_export 오류)
        let r2 = tauri::async_runtime::block_on(resolve_worker_export_outcome::<(), _, _, _, _>(
            Ok(Err("size mismatch")),
            |_out| async { Ok(ink_app::DrawExported { ok: true, name: None, error: None }) },
            |reason| async move {
                rep_ref.lock().unwrap().push(reason);
                Ok(ink_app::DrawExported::fail("clipboard"))
            },
        ))
        .unwrap();
        assert!(!r2.ok);

        // 3. 완료 단계의 메인 스레드 디스패치 실패
        let r3 = tauri::async_runtime::block_on(resolve_worker_export_outcome(
            Ok(Ok(())),
            |_| async { Err("main thread dropped task".to_string()) },
            |reason| async move {
                rep_ref.lock().unwrap().push(reason);
                Ok(ink_app::DrawExported::fail("save failed"))
            },
        ))
        .unwrap();
        assert!(!r3.ok);

        assert_eq!(
            *reported.lock().unwrap(),
            vec![
                "worker panicked".to_string(),
                "size mismatch".to_string(),
                "main thread dropped task".to_string(),
            ]
        );
    }

    #[test]
    fn g4f_공통_섬_위_여백은_모든_모니터에서_본체_윗변이_작업영역_위_14논리px() {
        use ink_domain::geometry::Monitor;
        // Windows 4K 200% (520 + 54*2 = 628pt = 1256px, 40 + 68 + 68 = 176pt = 352px, 위 그림자 보정 -26pt = -52px)
        let m_4k = Monitor { id: 0, bounds: PhysRect::new(0, 0, 3840, 2160), work: PhysRect::new(0, 0, 3840, 2064), scale: 2.0, primary: true };
        let (r_4k, dock_4k) = island_placement(&m_4k, None);
        assert_eq!(dock_4k, IslandDock::Top);
        assert_eq!(r_4k, PhysRect::new(1292, -52, 1256, 352));
        assert_eq!(island_body_top_y(&m_4k, r_4k), 28);

        // Windows FHD 100% (오른쪽 모니터)
        let m_fhd = Monitor { id: 1, bounds: PhysRect::new(3840, 0, 1920, 1080), work: PhysRect::new(3840, 0, 1920, 1032), scale: 1.0, primary: false };
        let r_fhd = island_window_rect(&m_fhd, None);
        assert_eq!(r_fhd, PhysRect::new(4486, -26, 628, 176));
        assert_eq!(island_body_top_y(&m_fhd, r_fhd), 14);

        // Windows 150%
        let m_150 = Monitor { id: 0, bounds: PhysRect::new(0, 0, 2880, 1800), work: PhysRect::new(0, 0, 2880, 1728), scale: 1.5, primary: true };
        let r_150 = island_window_rect(&m_150, None);
        assert_eq!(r_150.y, 21 - 60);
        assert_eq!(island_body_top_y(&m_150, r_150), 21);

        // macOS Retina 2x (메뉴 막대 37pt = 74px → 창 원점 74 - 52 = 22px, 본체 윗변 = 102px)
        let m_mac2 = Monitor { id: 0, bounds: PhysRect::new(0, 0, 3024, 1964), work: PhysRect::new(0, 74, 3024, 1890), scale: 2.0, primary: true };
        let r_mac2 = island_window_rect(&m_mac2, None);
        assert_eq!(r_mac2.y, 22);
        assert_eq!(island_body_top_y(&m_mac2, r_mac2), 102);

        // macOS 1x (메뉴 막대 25pt → 창 원점 25 - 26 = -1px, 본체 윗변 = 39px)
        let m_mac1 = Monitor { id: 1, bounds: PhysRect::new(3024, 0, 1920, 1080), work: PhysRect::new(3024, 25, 1920, 1055), scale: 1.0, primary: false };
        let r_mac1 = island_window_rect(&m_mac1, None);
        assert_eq!(r_mac1.y, -1);
        assert_eq!(island_body_top_y(&m_mac1, r_mac1), 39);

        // 상단 겹침 시 작업 영역 아래로 회피(40 + 68 + 68 = 176pt = 352px @2x)
        let (r_avoid, dock_avoid) = island_placement(&m_4k, Some(PhysRect::new(1280, 20, 820, 320)));
        assert_eq!(dock_avoid, IslandDock::Bottom);
        assert_eq!(r_avoid, PhysRect::new(1292, 2064 - 352, 1256, 352));
        // 안 겹치면 상단 유지
        let (r_keep, dock_keep) = island_placement(&m_4k, Some(PhysRect::new(1280, 240, 820, 320)));
        assert_eq!(dock_keep, IslandDock::Top);
        assert_eq!(r_keep, r_4k);
    }

    #[test]
    fn g4g_섬_창은_그림자_여백을_충분히_확보하고_본체_영역만으로_회피를_판정한다() {
        use ink_domain::geometry::Monitor;
        // 0 14px 36px(가우시안 sigma=18pt, 3sigma=54pt): 위 40pt, 아래 68pt, 좌우 54pt 확보
        let pad_x = (ISLAND_SIZE.0 - ISLAND_BODY_MAX_SIZE.0) / 2.0;
        let pad_top = ISLAND_SIZE.1 - ISLAND_BODY_MAX_SIZE.1 - ISLAND_SHADOW_PAD_BOTTOM;
        let pad_bottom = ISLAND_SIZE.1 - ISLAND_SHADOW_PAD_TOP - ISLAND_BODY_MAX_SIZE.1;
        assert!(pad_x >= 54.0, "좌우 그림자 여백 부족: {pad_x}");
        assert!(pad_top >= 40.0, "위 그림자 여백 부족: {pad_top}");
        assert!(pad_bottom >= 68.0, "아래 그림자 여백 부족: {pad_bottom}");

        // 본체(14..82pt = 28..164px @2x) 아래 투명 그림자 여백에만 닿는 선택은 상단 유지
        let m_4k = Monitor { id: 0, bounds: PhysRect::new(0, 0, 3840, 2160), work: PhysRect::new(0, 0, 3840, 2064), scale: 2.0, primary: true };
        let top = island_window_rect(&m_4k, None);
        let below_body = PhysRect::new(1400, 180, 1000, 300);
        assert_eq!(island_window_rect(&m_4k, Some(below_body)), top);

        // 상단·하단 모두 겹치면 겹치는 면적이 더 작은 쪽 선택(전체 화면 선택은 동률 → 상단 유지)
        let (r_full, dock_full) = island_placement(&m_4k, Some(m_4k.work));
        assert_eq!(dock_full, IslandDock::Top);
        assert_eq!(r_full, top);

        // 상단은 전부 덮고 하단은 10px만 스치면 하단 선택
        let mostly_top = PhysRect::new(1000, 0, 1600, 1802);
        let (_r_bot, dock_bot) = island_placement(&m_4k, Some(mostly_top));
        assert_eq!(dock_bot, IslandDock::Bottom);
    }

    #[test]
    fn g4f_모드_섬은_8초_안전_숨김을_걸지_않는다() {
        assert!(!should_schedule_island_fallback(IslandKind::Mode, true));
        assert!(!should_schedule_island_fallback(IslandKind::Result, true));
        assert!(should_schedule_island_fallback(IslandKind::Result, false));
        assert!(should_schedule_island_fallback(IslandKind::Info, false));
        assert!(should_schedule_island_fallback(IslandKind::Problem, false));
        assert!(should_schedule_island_fallback(IslandKind::Off, false));
        // 결함 E: 모드 진입 → 모드 중 알림 → 모드 종료(End) 이후 결과 섬 흐름 검증
        assert!(!should_schedule_island_fallback(IslandKind::Mode, true));
        assert!(!should_schedule_island_fallback(IslandKind::Info, true));
        assert!(!should_schedule_island_fallback(IslandKind::End, false));
        assert!(should_schedule_island_fallback(IslandKind::Result, false));
    }

    #[test]
    fn 진단_내보내기에_설정창_배치_좌표와_모니터_식별자가_유출되지_않는다() {
        use ink_app::SettingsStore;
        use ink_domain::settings::{self, Settings};
        use ink_domain::window_layout::{self, MonitorHint, SettingsWindowLayout};

        struct TempDirGuard(std::path::PathBuf);
        impl Drop for TempDirGuard {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }

        let dir = std::env::temp_dir().join(format!("screen_ink_diag_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let _guard = TempDirGuard(dir.clone());

        let s = Settings::defaults(Platform::Win);
        let raw_disk = serde_json::json!({
            "schemaVersion": 3,
            "sections": {
                "settings": { "revision": 1, "data": s.to_data() },
                "window": {
                    "revision": 1,
                    "data": window_layout::WindowSection {
                        version: window_layout::WINDOW_LAYOUT_VERSION,
                        settings: Some(SettingsWindowLayout {
                            width: 1024.0,
                            height: 680.0,
                            offset_x: 123.0,
                            offset_y: 456.0,
                            maximized: false,
                            monitor: Some(MonitorHint {
                                id: 777,
                                work_x_phys: -1920,
                                work_y_phys: -120,
                                work_w_phys: 1920,
                                work_h_phys: 1040,
                                scale_milli: 1250,
                            }),
                        }),
                    }
                }
            }
        });
        std::fs::write(dir.join("settings.json"), serde_json::to_vec_pretty(&raw_disk).unwrap()).unwrap();

        let mut store = ink_store::JsonFileStore::new(dir, false);
        let loaded = store.load();
        let file = loaded.file.as_ref().expect("settings.json loaded from disk");
        let parsed_win = window_layout::parse_window_section(Some(file));
        assert!(parsed_win.settings.is_some());

        let data = settings::migrate(file).unwrap();
        let (reloaded_settings, _) = Settings::from_data(&data, Platform::Win);
        let exported = settings::export_file(&reloaded_settings);
        let sanitized = diag::sanitize_settings_for_diag(&exported, true);
        let serialized = serde_json::to_string(&sanitized).unwrap();
        assert!(sanitized.get("window").is_none());
        assert!(sanitized.get("sections").is_none());
        assert!(!serialized.contains("offsetX"));
        assert!(!serialized.contains("workXPhys"));
        assert!(!serialized.contains("777"));
        assert!(!serialized.contains("1024"));
    }

    #[test]
    fn capture_toast_배치와_대체_타이머를_검증한다() {
        use ink_domain::geometry::Monitor;

        // 1) 100% 1920x1080, 아래 작업표시줄(40px): 카드 우하단 = (1920 - 16 - 420, 1040 - 16 - 118)
        let m_1x = Monitor {
            id: 0,
            bounds: PhysRect::new(0, 0, 1920, 1080),
            work: PhysRect::new(0, 0, 1920, 1040),
            scale: 1.0,
            primary: true,
        };
        let r_1x = capture_toast_placement(&m_1x);
        assert_eq!(r_1x, PhysRect::new(1484 - 32, 906 - 28, 484, 194));

        // 2) 150% 4K + 음수 좌표 보조 모니터 + 왼쪽 작업표시줄(80px)
        let m_15x = Monitor {
            id: 1,
            bounds: PhysRect::new(-2880, 0, 2880, 1620),
            work: PhysRect::new(-2800, 0, 2800, 1620),
            scale: 1.5,
            primary: false,
        };
        let r_15x = capture_toast_placement(&m_15x);
        assert_eq!(r_15x.w, (CAPTURE_TOAST_SIZE.0 * 1.5).round() as i32);
        assert_eq!(r_15x.h, (CAPTURE_TOAST_SIZE.1 * 1.5).round() as i32);
        let card_right = r_15x.x + 48 + (CAPTURE_TOAST_CARD_SIZE.0 * 1.5).round() as i32;
        let card_bottom = r_15x.y + 42 + (CAPTURE_TOAST_CARD_SIZE.1 * 1.5).round() as i32;
        assert_eq!(card_right, m_15x.work.right() - 24);
        assert_eq!(card_bottom, m_15x.work.bottom() - 24);

        // 3) 200% 위쪽 작업표시줄
        let m_2x = Monitor {
            id: 2,
            bounds: PhysRect::new(0, 0, 3840, 2160),
            work: PhysRect::new(0, 80, 3840, 2080),
            scale: 2.0,
            primary: false,
        };
        let r_2x = capture_toast_placement(&m_2x);
        assert_eq!(r_2x.w, 968);
        assert_eq!(r_2x.h, 388);
        assert_eq!(r_2x.y, 2160 - 32 - 236 - 56);

        // 4) 대체 타이머: stay는 None, 나머지는 UI 타이머 + 3초 여유
        assert_eq!(capture_toast_fallback_ms("stay", false), None);
        assert_eq!(capture_toast_fallback_ms("stay", true), None);
        assert_eq!(capture_toast_fallback_ms("3s", false), Some(6_000));
        assert_eq!(capture_toast_fallback_ms("5s", false), Some(8_000));
        assert_eq!(capture_toast_fallback_ms("10s", false), Some(13_000));
        assert_eq!(capture_toast_fallback_ms("15s", false), Some(18_000));
        assert_eq!(capture_toast_fallback_ms("5s", true), Some(5_500));
    }

    #[cfg(windows)]
    #[test]
    fn windows_explorer_경로_구분자를_정규화한다() {
        use std::path::Path;
        assert_eq!(
            ink_platform_windows::shell::normalize_explorer_path(Path::new("C:/Users/alice/exports/shot.png")),
            "C:\\Users\\alice\\exports\\shot.png"
        );
        assert_eq!(
            ink_platform_windows::shell::normalize_explorer_path(Path::new(r"C:\Users\alice\exports\shot.png")),
            r"C:\Users\alice\exports\shot.png"
        );
        assert_eq!(
            ink_platform_windows::shell::normalize_explorer_path(Path::new("//server/share/exports/shot.png")),
            r"\\server\share\exports\shot.png"
        );
    }

    #[test]
    fn 트레이_아이콘_싱글클릭과_더블클릭_상태_머신을_검증한다() {
        let rect = Rect {
            position: tauri::Position::Physical(PhysicalPosition::new(100, 200)),
            size: tauri::Size::Physical(tauri::PhysicalSize::new(32, 32)),
        };
        let t0 = Instant::now();

        // 1) Windows 정상 더블클릭: Down -> Up(예약) -> DoubleClick(설정 창) -> 후속 Up 무시 -> 이전 타이머 무효
        let mut s = TrayClickState::default();
        assert!(matches!(s.on_left_down(t0), TrayClickAction::None));
        let gen = match s.on_left_up(t0 + Duration::from_millis(40), rect, false) {
            TrayClickAction::ScheduleSingleClick { gen, delay } => {
                assert_eq!(delay, TRAY_DOUBLE_CLICK_WINDOW);
                gen
            }
            other => panic!("expected ScheduleSingleClick, got {other:?}"),
        };
        assert!(matches!(s.on_left_double_click(t0 + Duration::from_millis(150)), TrayClickAction::OpenSettings));
        assert!(matches!(s.on_left_up(t0 + Duration::from_millis(190), rect, false), TrayClickAction::None));
        assert!(s.on_timer(gen).is_none());

        // 2) 싱글 클릭은 대기 시간 뒤 타이머 만료 시 팝오버를 연다
        let mut s = TrayClickState::default();
        let gen = match s.on_left_up(t0, rect, false) {
            TrayClickAction::ScheduleSingleClick { gen, .. } => gen,
            other => panic!("expected ScheduleSingleClick, got {other:?}"),
        };
        assert!(s.on_timer(gen).is_some());
        assert!(s.on_timer(gen).is_none());

        // 3) DoubleClick 없이 연속 Left Down으로 들어오는 더블클릭(macOS 등)도 설정 창을 연다
        let mut s = TrayClickState::default();
        let gen = match s.on_left_up(t0, rect, false) {
            TrayClickAction::ScheduleSingleClick { gen, .. } => gen,
            other => panic!("expected ScheduleSingleClick, got {other:?}"),
        };
        assert!(matches!(s.on_left_down(t0 + Duration::from_millis(160)), TrayClickAction::OpenSettings));
        assert!(matches!(s.on_left_up(t0 + Duration::from_millis(200), rect, false), TrayClickAction::None));
        assert!(s.on_timer(gen).is_none());

        // 4) 팝오버가 이미 열려 있거나 막 닫힌 직후의 왼쪽 클릭은 지연 없이 즉시 처리하되, 이어지는 더블클릭은 설정 창을 연다
        let mut s = TrayClickState::default();
        assert!(matches!(s.on_left_up(t0, rect, true), TrayClickAction::TogglePopover(_)));
        assert!(matches!(s.on_left_double_click(t0 + Duration::from_millis(120)), TrayClickAction::OpenSettings));
        assert!(matches!(s.on_left_up(t0 + Duration::from_millis(150), rect, false), TrayClickAction::None));

        // 5) 오른쪽 클릭은 대기 중인 왼쪽 싱글 클릭을 취소하고 즉시 팝오버를 토글한다
        let mut s = TrayClickState::default();
        let gen = match s.on_left_up(t0, rect, false) {
            TrayClickAction::ScheduleSingleClick { gen, .. } => gen,
            other => panic!("expected ScheduleSingleClick, got {other:?}"),
        };
        assert!(matches!(s.on_other_button_up(rect), TrayClickAction::TogglePopover(_)));
        assert!(s.on_timer(gen).is_none());

        // 6) 더블클릭 직후 2번째 Up이 오지 않더라도 억제 시간(500 ms) 후 다음 싱글 클릭은 정상 동작한다
        let mut s = TrayClickState::default();
        assert!(matches!(s.on_left_double_click(t0), TrayClickAction::OpenSettings));
        assert!(matches!(
            s.on_left_up(t0 + TRAY_DOUBLE_CLICK_UP_SUPPRESS + Duration::from_millis(10), rect, false),
            TrayClickAction::ScheduleSingleClick { .. }
        ));

        // 7) 같은 더블클릭에서 Down과 DoubleClick이 겹쳐도 설정 창 열기는 한 번만 발생한다
        let mut s = TrayClickState::default();
        let _ = s.on_left_up(t0, rect, false);
        assert!(matches!(s.on_left_down(t0 + Duration::from_millis(120)), TrayClickAction::OpenSettings));
        assert!(matches!(s.on_left_double_click(t0 + Duration::from_millis(122)), TrayClickAction::None));
    }

    #[test]
    fn 섬_숨김_세대_cas는_구세대_늦은_요청을_거부하고_일치_세대만_통과시킨다() {
        let g = AtomicU64::new(5);
        assert_eq!(resolve_island_hidden_cas(&g, Some(4)), None);
        assert_eq!(g.load(Ordering::SeqCst), 5);
        assert_eq!(resolve_island_hidden_cas(&g, Some(5)), Some(6));
        assert_eq!(g.load(Ordering::SeqCst), 6);
        assert_eq!(resolve_island_hidden_cas(&g, Some(5)), None);
        assert_eq!(resolve_island_hidden_cas(&g, None), Some(7));
    }
}
