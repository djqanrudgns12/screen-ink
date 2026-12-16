use crate::commands::pin::dispatch_pin_menu_action;
use crate::island::{CaptureToastState, IslandDockState, IslandGen};
use crate::notifier::TauriNotifier;
use crate::overlay::{FrameStore, OverlayPrewarmGate, TauriOverlayHost};
use crate::settings_window::{
    open_settings, open_wizard_window, SettingsTracker, WizardOrigin, WizardRuntimeState,
};
#[cfg(any(windows, target_os = "macos"))]
use crate::settings_window::{
    reconcile_settings_window_on_display_change, reconcile_wizard_window_on_display_change,
};
use crate::tray::{light_taskbar, tooltip, tray_image, TrayClickAction, TrayClickState};
#[cfg(windows)]
use crate::tray::TrayPinTarget;
use crate::tray_art::TrayMode;
use crate::windows::{build_static_windows, popover_active_or_just_closed, toggle_popover, PopoverClock};
#[cfg(windows)]
use crate::windows::PopoverAnchorWin;
#[cfg(target_os = "macos")]
use crate::windows::PopoverAnchor;
#[cfg(any(windows, target_os = "macos"))]
use crate::chrome;
use crate::{
    adapters, overlay, pin_toolbar, pins, surfaces, telemetry, timer, update, zoom_hud,
    Ink, APP_DIR, CAPTURE_TOAST, ISLAND, LEGACY_DIR, TRAY_ID,
};
use ink_app::ports::PresentationState;
use ink_app::{
    HotkeyError, HotkeyRegistry, InkService, InkState, MonitorProbe, Ports, ScreenSource,
    StartupContext, StartupWizardDecision, StartupWizardTrigger, SystemProbe, WindowCatalog,
};
#[cfg(any(windows, target_os = "macos"))]
use ink_app::SystemEvent;
#[cfg(all(not(windows), not(target_os = "macos")))]
use ink_domain::shortcuts::LiveBinding;
use ink_domain::shortcuts::Platform;
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Listener, Manager, Runtime};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

/// 단축키 ID → 칸. 전역 단축키 플러그인 처리기가 읽는다(관리 상태라 플러그인 순서와 무관).
#[derive(Default)]
pub(crate) struct HotkeySlots(pub(crate) Mutex<HashMap<u32, String>>);

pub(crate) struct TauriHotkeys<R: Runtime> {
    pub(crate) app: AppHandle<R>,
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

#[cfg(any(test, all(not(windows), not(target_os = "macos"))))]
const SYNTHETIC_DESKTOP_W: i32 = 1920;
#[cfg(any(test, all(not(windows), not(target_os = "macos"))))]
const SYNTHETIC_DESKTOP_H: i32 = 1080;

/// 비-Win/Mac 개발 모드 합성 BGRA8 패턴(격자 + 샘플 카드 영역).
#[cfg(any(test, all(not(windows), not(target_os = "macos"))))]
fn build_synthetic_bgra_pattern(width: u32, height: u32) -> Vec<u8> {
    let w = width.max(1) as usize;
    let h = height.max(1) as usize;
    let mut bgra = vec![0u8; w * h * 4];
    let card_x0 = w / 5;
    let card_x1 = (w * 4) / 5;
    let card_y0 = h / 5;
    let card_y1 = (h * 4) / 5;

    for y in 0..h {
        let gy = ((y * 28) / h.max(1)) as u8;
        let in_card_y = y >= card_y0 && y < card_y1;
        let is_major_y = y % 64 == 0;
        for x in 0..w {
            let gx = ((x * 24) / w.max(1)) as u8;
            let in_card = in_card_y && x >= card_x0 && x < card_x1;
            let on_card_border = in_card
                && (x == card_x0 || x + 1 == card_x1 || y == card_y0 || y + 1 == card_y1);
            let (b, g, r) = if on_card_border {
                (235u8, 165u8, 72u8)
            } else if in_card {
                let stripe = ((y - card_y0) / 36) % 2 == 0;
                if stripe {
                    (250u8, 248u8, 245u8)
                } else {
                    (240u8, 238u8, 233u8)
                }
            } else if is_major_y || x % 64 == 0 {
                (72u8.saturating_add(gx / 2), 62u8.saturating_add(gy / 2), 54u8)
            } else {
                (44u8.saturating_add(gx), 38u8.saturating_add(gy), 32u8)
            };
            let idx = (y * w + x) * 4;
            bgra[idx] = b;
            bgra[idx + 1] = g;
            bgra[idx + 2] = r;
            bgra[idx + 3] = 255;
        }
    }
    bgra
}

#[cfg(all(not(windows), not(target_os = "macos")))]
fn fake_desktop_enabled() -> bool {
    match std::env::var("SCREEN_INK_FAKE_DESKTOP").ok().as_deref() {
        Some("1") => true,
        Some("0") => false,
        _ => cfg!(debug_assertions),
    }
}

#[cfg(all(not(windows), not(target_os = "macos")))]
fn synthetic_default_monitor() -> ink_domain::geometry::Monitor {
    ink_domain::geometry::Monitor {
        id: 1,
        bounds: ink_domain::geometry::PhysRect::new(0, 0, SYNTHETIC_DESKTOP_W, SYNTHETIC_DESKTOP_H),
        work: ink_domain::geometry::PhysRect::new(0, 0, SYNTHETIC_DESKTOP_W, SYNTHETIC_DESKTOP_H - 40),
        scale: 1.0,
        primary: true,
    }
}

#[cfg(all(not(windows), not(target_os = "macos")))]
fn cached_default_synthetic_bgra() -> Arc<Vec<u8>> {
    static DEFAULT_BGRA: std::sync::OnceLock<Arc<Vec<u8>>> = std::sync::OnceLock::new();
    DEFAULT_BGRA
        .get_or_init(|| {
            Arc::new(build_synthetic_bgra_pattern(SYNTHETIC_DESKTOP_W as u32, SYNTHETIC_DESKTOP_H as u32))
        })
        .clone()
}

/// 화면 어댑터가 없는 곳(Windows·맥 밖) — 개발 모드 또는 `SCREEN_INK_FAKE_DESKTOP=1`에서는
/// 가벼운 합성 데스크톱 프레임/모니터를 돌려 캡처·판서·핀 UI 흐름 전체를 시험할 수 있게 한다.
#[cfg(all(not(windows), not(target_os = "macos")))]
struct NullScreen;

#[cfg(all(not(windows), not(target_os = "macos")))]
impl ScreenSource for NullScreen {
    fn capture(&mut self, layout: &ink_domain::geometry::MonitorLayout) -> Result<Vec<ink_app::Frame>, String> {
        if !fake_desktop_enabled() {
            return Err("screen capture not implemented on this platform yet".into());
        }
        let fallback;
        let monitors: &[ink_domain::geometry::Monitor] = if layout.monitors.is_empty() {
            fallback = [synthetic_default_monitor()];
            &fallback
        } else {
            &layout.monitors
        };
        let mut frames = Vec::with_capacity(monitors.len());
        for mon in monitors {
            let w = mon.bounds.w.max(1) as u32;
            let h = mon.bounds.h.max(1) as u32;
            let bgra = if w == SYNTHETIC_DESKTOP_W as u32 && h == SYNTHETIC_DESKTOP_H as u32 {
                cached_default_synthetic_bgra()
            } else {
                Arc::new(build_synthetic_bgra_pattern(w, h))
            };
            frames.push(ink_app::Frame {
                monitor_id: mon.id,
                width: w,
                height: h,
                bgra,
            });
        }
        Ok(frames)
    }
}

#[cfg(all(not(windows), not(target_os = "macos")))]
impl WindowCatalog for NullScreen {
    fn windows(&self) -> Vec<ink_domain::snapshot::RawWindow> {
        if !fake_desktop_enabled() {
            return Vec::new();
        }
        vec![ink_domain::snapshot::RawWindow {
            handle: 1,
            pid: 0,
            rect: ink_domain::geometry::PhysRect::new(
                SYNTHETIC_DESKTOP_W / 5,
                SYNTHETIC_DESKTOP_H / 5,
                (SYNTHETIC_DESKTOP_W * 3) / 5,
                (SYNTHETIC_DESKTOP_H * 3) / 5,
            ),
            exe: "synthetic-demo".into(),
            class: String::new(),
            visible: true,
            minimized: false,
            maximized: false,
            cloaked: false,
            hung: false,
            click_through: false,
            layered_alpha: None,
            topmost: false,
            tool: false,
        }]
    }
}

#[cfg(all(not(windows), not(target_os = "macos")))]
impl MonitorProbe for NullScreen {
    fn layout(&self) -> ink_domain::geometry::MonitorLayout {
        if !fake_desktop_enabled() {
            return ink_domain::geometry::MonitorLayout::default();
        }
        ink_domain::geometry::MonitorLayout {
            monitors: vec![synthetic_default_monitor()],
        }
    }

    fn cursor(&self) -> ink_domain::geometry::PhysPoint {
        if !fake_desktop_enabled() {
            return ink_domain::geometry::PhysPoint::default();
        }
        ink_domain::geometry::PhysPoint {
            x: SYNTHETIC_DESKTOP_W / 2,
            y: SYNTHETIC_DESKTOP_H / 2,
        }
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

/// 시작할 때 함께 만들어 두는 보조 창 중 캡처·녹화에 안 찍혀야 하는 창. 창을 다 만든 뒤 한 번 적용한다.
/// 생성 함수가 창을 만든 직후 스스로 제외하는 창(보관함 `clipboard_vault::build_window`, 핀 서식 막대 `pin_toolbar::build`,
/// 녹화 테두리 `rec_frame::build_rec_window`, 확대 표시 `zoom_hud::build`)은 두지 않는다 —
/// 처음 쓸 때 만드는 창은 시작 시점에 없어 여기서는 아무 일도 하지 않는다.
const STARTUP_CAPTURE_EXCLUDED_WINDOWS: &[&str] = &[ISLAND, CAPTURE_TOAST];

/// 섬·캡처 토스트·핀 툴바 같은 보조 창은 캡처·녹화에 안 찍힌다.
pub(crate) fn exclude_from_capture<R: Runtime>(app: &AppHandle<R>, label: &str) {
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

/// 기존 자동 실행 등록 값에 `--autostart` 인자가 빠져 있으면 추가 대상으로 판정한다(릴리스 마이그레이션용).
#[cfg(any(windows, target_os = "macos", test))]
pub(crate) fn autostart_value_needs_arg_migration(entry: &str) -> bool {
    let trimmed = entry.trim();
    if trimmed.is_empty() {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    if !lower.contains("shookshok") && !lower.contains("screen-ink") {
        return false;
    }
    !trimmed
        .split(|c: char| c.is_whitespace() || c == '<' || c == '>')
        .any(|tok| tok.trim_matches('"') == "--autostart")
}

struct StartupRuntimePlan {
    autostart: Option<bool>,
    telemetry_mode: telemetry::TelemetryMode,
}

fn startup_runtime_plan(held: bool, settings: &ink_domain::settings::Settings) -> StartupRuntimePlan {
    StartupRuntimePlan {
        autostart: (!held).then(|| settings.bool("general.autostart")),
        telemetry_mode: if held { telemetry::TelemetryMode::Held } else { settings.bool("telemetry.enabled").into() },
    }
}

struct AutostartQueue<T> {
    pending: Option<T>,
    generation: u64,
    applied_generation: u64,
    running: bool,
    stopped: bool,
}

struct AutostartWorker<T> {
    queue: Arc<(Mutex<AutostartQueue<T>>, Condvar)>,
    apply: Arc<dyn Fn(T, u64) + Send + Sync>,
}

impl<T: Send + 'static> AutostartWorker<T> {
    fn new(apply: impl Fn(T, u64) + Send + Sync + 'static) -> Self {
        let state = AutostartQueue { pending: None, generation: 0, applied_generation: 0, running: false, stopped: false };
        Self { queue: Arc::new((Mutex::new(state), Condvar::new())), apply: Arc::new(apply) }
    }

    fn request(&self, request: T) -> std::io::Result<()> {
        let (lock, wake) = &*self.queue;
        let mut state = lock.lock().unwrap_or_else(|e| e.into_inner());
        if !state.running {
            let queue = self.queue.clone();
            let apply = self.apply.clone();
            std::thread::Builder::new().name("shookshok-autostart-sync".into()).spawn(move || {
                let (lock, wake) = &*queue;
                loop {
                    let state = lock.lock().unwrap_or_else(|e| e.into_inner());
                    let mut state = wake.wait_while(state, |s| s.pending.is_none() && !s.stopped)
                        .unwrap_or_else(|e| e.into_inner());
                    let Some(request) = state.pending.take() else { return };
                    let generation = state.generation;
                    drop(state);
                    apply(request, generation);
                    lock.lock().unwrap_or_else(|e| e.into_inner()).applied_generation = generation;
                    wake.notify_all();
                }
            })?;
            state.running = true;
        }
        state.generation = state.generation.wrapping_add(1);
        state.pending = Some(request);
        wake.notify_all();
        Ok(())
    }

    fn drain(&self, timeout: Duration) -> bool {
        let (lock, wake) = &*self.queue;
        let state = lock.lock().unwrap_or_else(|e| e.into_inner());
        let (state, _) = wake.wait_timeout_while(state, timeout, |s| s.generation != s.applied_generation)
            .unwrap_or_else(|e| e.into_inner());
        state.generation == state.applied_generation
    }

    fn is_current(&self, generation: u64) -> bool {
        self.queue.0.lock().unwrap_or_else(|e| e.into_inner()).generation == generation
    }
}

impl<T> Drop for AutostartWorker<T> {
    fn drop(&mut self) {
        self.queue.0.lock().unwrap_or_else(|e| e.into_inner()).stopped = true;
        self.queue.1.notify_one();
    }
}

type AppAutostart<R> = AutostartWorker<(AppHandle<R>, bool)>;

pub(crate) fn drain_autostart<R: Runtime>(app: &AppHandle<R>) {
    let Some(worker) = app.try_state::<AppAutostart<R>>() else {
        return;
    };
    if !worker.drain(Duration::from_millis(1500)) {
        log::warn!("자동 실행 마지막 요청 적용 대기 시간 초과");
    }
}

pub(crate) fn sync_autostart<R: Runtime>(app: &AppHandle<R>, startup: bool) {
    if cfg!(debug_assertions) {
        return;
    }
    // 서비스 락 안에서 최신 설정을 읽고 큐에 넣어, 늦게 돌아온 명령이 옛 값으로 덮지 않게 한다.
    let ink = app.state::<Ink>();
    let svc = ink.lock();
    let on = if startup {
        startup_runtime_plan(svc.runtime_effects_held(), svc.settings()).autostart
    } else {
        Some(svc.settings().bool("general.autostart"))
    };
    if let Some(on) = on {
        if let Err(e) = app.state::<AppAutostart<R>>().request((app.clone(), on)) {
            log::warn!("autostart worker spawn failed: {e}");
        }
    }
}

/// 정해 둔 값으로 OS 자동 실행을 요청한다. 서비스를 다시 읽지 않는다 — OS 효과 맞추기가 기록한 값과
/// 실제로 요청한 값이 늘 같게(다시 읽으면 그사이 다른 명령의 미확정 값이 나갈 수 있다).
pub(crate) fn request_autostart<R: Runtime>(app: &AppHandle<R>, on: bool) {
    if cfg!(debug_assertions) {
        return;
    }
    if let Err(e) = app.state::<AppAutostart<R>>().request((app.clone(), on)) {
        log::warn!("autostart worker spawn failed: {e}");
    }
}

#[cfg(any(windows, test))]
fn retry_startup_task(
    mut apply: impl FnMut() -> Result<ink_domain::package::AutostartNotice, String>,
    current: impl Fn() -> bool,
) -> Option<Result<ink_domain::package::AutostartNotice, String>> {
    if !current() { return None; }
    match apply() {
        Err(_) if current() => Some(apply()),
        result => Some(result),
    }
}

fn apply_autostart<R: Runtime>((app, on): (AppHandle<R>, bool), generation: u64) {
    let worker = app.state::<AppAutostart<R>>();
    #[cfg(windows)]
    {
        let channel = app.state::<Ink>().lock().install_channel();
        if ink_domain::package::autostart_backend(channel) == ink_domain::package::AutostartBackend::StartupTask {
            use ink_app::AutostartControl;
            let mut ctrl = ink_platform_windows::package::WindowsStartupTaskAutostart::default();
            let result = retry_startup_task(|| {
                let notice = ctrl.set_enabled(on)?;
                if !notice.blocked_by_user && !notice.blocked_by_policy && ctrl.is_enabled()? != on {
                    return Err("StartupTask 적용 뒤 상태 불일치".into());
                }
                Ok(notice)
            }, || worker.is_current(generation));
            if let Some(result) = result {
                let h = app.clone();
                let _ = app.run_on_main_thread(move || {
                    let ink = h.state::<Ink>();
                    let mut svc = ink.lock();
                    if h.state::<AppAutostart<R>>().is_current(generation) {
                        let notice = result.unwrap_or_else(|e| {
                            log::warn!("StartupTask 적용 실패: {e}");
                            ink_domain::package::AutostartNotice {
                                effective_enabled: false,
                                blocked_by_user: false,
                                blocked_by_policy: false,
                                guidance_ko: Some(crate::tr_for(svc.lang(), "plugin.autostart.syncError")),
                            }
                        });
                        svc.set_autostart_notice(Some(notice));
                    }
                });
            }
            return;
        }
    }
    #[cfg(windows)]
    let manager = {
        let Some(manager) = windows_user_autolaunch(&app) else {
            return;
        };
        if !move_machine_autostart_to_user(&app, &manager, on) {
            return;
        }
        manager
    };
    #[cfg(not(windows))]
    let manager = {
        use tauri_plugin_autostart::ManagerExt;
        app.autolaunch()
    };
    for attempt in 0..2 {
        let result = match manager.is_enabled() {
            Ok(true) if !on => manager.disable(),
            Ok(false) if on => manager.enable(),
            Ok(true) if on && autostart_needs_migration(&app) => manager.enable(),
            Ok(_) => Ok(()),
            Err(e) => Err(e),
        };
        if let Err(e) = result {
            log::warn!("autostart sync failed: {e}");
        }
        if manager.is_enabled().ok() == Some(on) || !worker.is_current(generation) {
            break;
        }
        if attempt == 1 {
            log::warn!("autostart state differs after retry");
        }
    }
}

/// Windows 직접 설치본·포터블의 자동 실행 등록기. 자동 실행 플러그인과 이름·경로·인자가 같고, 등록은 현재 사용자 키(HKCU)에만 한다.
///
/// 플러그인 기본값(`Dynamic`)은 관리자 권한으로 돌면 컴퓨터 전체 키(HKLM)에 쓴다. 관리자 앱 위에서 쓰려고 한 번 관리자 권한으로
/// 켜면 그 뒤 일반 권한에서는 설정의 자동 실행을 꺼도 HKLM 값을 지우지 못해 계속 자동 실행되고, 제거해도 값이 남았다(노드 실측).
#[cfg(windows)]
fn windows_user_autolaunch<R: Runtime>(app: &AppHandle<R>) -> Option<auto_launch::AutoLaunch> {
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => {
            log::warn!("autostart: current_exe failed: {e}");
            return None;
        }
    };
    let mut builder = auto_launch::AutoLaunchBuilder::new();
    builder
        .set_app_name(&app.package_info().name)
        .set_app_path(&exe.display().to_string())
        .set_args(&["--autostart"])
        .set_windows_enable_mode(auto_launch::WindowsEnableMode::CurrentUser);
    match builder.build() {
        Ok(manager) => Some(manager),
        Err(e) => {
            log::warn!("autostart: builder failed: {e}");
            None
        }
    }
}

/// 옛 판이 HKLM에 쓴 이 앱의 자동 실행 값을 현재 사용자 키로 옮긴다. 계속 진행해도 되면 `true`.
///
/// 지우기는 관리자 권한일 때만 된다(`disable`이 HKLM·HKCU를 함께 지우고 HKLM 거부는 넘긴다). 켜야 하는데 HKLM 값을 못 지웠으면
/// HKCU에 또 쓰지 않는다 — 로그인 때 두 번 뜬다. 그 값이 이미 자동 실행을 맡고 있다.
#[cfg(windows)]
fn move_machine_autostart_to_user<R: Runtime>(app: &AppHandle<R>, manager: &auto_launch::AutoLaunch, on: bool) -> bool {
    let name = &app.package_info().name;
    let ours = |v: &str| {
        std::env::current_exe().is_ok_and(|exe| v.to_ascii_lowercase().contains(&exe.display().to_string().to_ascii_lowercase()))
    };
    if !ink_platform_windows::package::hklm_run_value(name).is_some_and(|v| ours(&v)) {
        return true;
    }
    let _ = manager.disable();
    if ink_platform_windows::package::hklm_run_value(name).is_none() {
        log::info!("autostart: moved machine-wide Run value to current user");
        return true;
    }
    if on {
        log::info!("autostart: machine-wide Run value kept (not elevated); it already starts the app");
        false
    } else {
        log::warn!("autostart: machine-wide Run value needs admin rights to remove");
        true
    }
}

fn autostart_needs_migration<R: Runtime>(app: &AppHandle<R>) -> bool {
    #[cfg(windows)]
    {
        ink_platform_windows::package::hkcu_run_value(&app.package_info().name)
            .is_some_and(|v| autostart_value_needs_arg_migration(&v))
    }
    #[cfg(target_os = "macos")]
    {
        app.path().home_dir().is_ok_and(|home| {
            let agents = home.join("Library").join("LaunchAgents");
            [&app.package_info().name, &app.config().identifier].iter().any(|name| {
                std::fs::read_to_string(agents.join(format!("{name}.plist")))
                    .is_ok_and(|content| autostart_value_needs_arg_migration(&content))
            })
        })
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = app;
        false
    }
}

#[cfg(any(target_os = "macos", test))]
#[derive(Default)]
struct TrackedRectSlot {
    latest: Option<Option<ink_domain::geometry::PhysRect>>,
    scheduled: bool,
}

/// 창 추적 녹화 위치 갱신을 한 칸으로 병합해 지연 작업이 한 번에 하나만 돌도록 묶는다.
#[cfg(any(target_os = "macos", test))]
#[derive(Default)]
pub(crate) struct TrackedWindowRectQueue {
    state: Mutex<TrackedRectSlot>,
}

#[cfg(any(target_os = "macos", test))]
impl TrackedWindowRectQueue {
    pub(crate) fn push(&self, rect: Option<ink_domain::geometry::PhysRect>) -> bool {
        let mut slot = self.state.lock().unwrap_or_else(|e| e.into_inner());
        slot.latest = Some(rect);
        if slot.scheduled {
            return false;
        }
        slot.scheduled = true;
        true
    }

    pub(crate) fn take(&self) -> Option<Option<ink_domain::geometry::PhysRect>> {
        let mut slot = self.state.lock().unwrap_or_else(|e| e.into_inner());
        slot.scheduled = false;
        slot.latest.take()
    }
}

#[cfg(any(target_os = "macos", test))]
fn dispatch_tracked_window_rect<F>(ink: &Ink, queue: &TrackedWindowRectQueue, emit: F)
where
    F: FnOnce(ink_app::record::DeferredRecordEffects),
{
    let effects = {
        let mut s = ink.lock();
        queue.take().and_then(|latest| s.on_tracked_window_rect_deferred(latest))
    };
    if let Some(effects) = effects {
        emit(effects);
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

pub(crate) fn setup<R: Runtime>(app: &AppHandle<R>) -> Result<(), Box<dyn std::error::Error>> {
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
    app.manage(WizardRuntimeState::default());
    let wizard = app.clone();
    app.listen("screen-ink://wizard-sync", move |_| crate::settings_window::send_wizard_view(&wizard));
    app.manage(AppAutostart::new(apply_autostart::<R>));
    let prewarm_gate = OverlayPrewarmGate::default();
    prewarm_gate.hold();
    app.manage(prewarm_gate);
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
    #[cfg(feature = "qa-harness")]
    let config_dir = match std::env::var_os("SCREEN_INK_QA_CONFIG_DIR")
        .map(std::path::PathBuf::from)
        .filter(|p| !p.as_os_str().is_empty())
    {
        Some(dir) => dir,
        None => app.path().config_dir()?,
    };
    #[cfg(not(feature = "qa-harness"))]
    let config_dir = app.path().config_dir()?;
    let user_dir = config_dir.join(APP_DIR);
    let legacy = config_dir.join(LEGACY_DIR);
    let legacy_dir_existed = legacy.is_dir();
    if !user_dir.exists() && legacy_dir_existed {
        // 이름 바꾸기 전에 쓰던 설정을 그대로 가져간다. 실패 시 settings.json/.bak 사본 복사로 폴백한다.
        if std::fs::rename(&legacy, &user_dir).is_err() && std::fs::create_dir_all(&user_dir).is_ok() {
            for fname in ["settings.json", "settings.json.bak"] {
                let src = legacy.join(fname);
                let dst = user_dir.join(fname);
                if src.is_file() && !dst.exists() {
                    let _ = std::fs::copy(&src, &dst);
                }
            }
        }
    }
    let pkg_runtime = package_runtime();
    let channel = pkg_runtime.channel();
    let (dir, portable) = ink_store::resolve_dir(&exe_dir, &user_dir, channel);
    let telemetry_dir = dir.clone();
    let vault_dir = dir.clone();
    app.manage(crate::admin_stats::AdminStatsState::new(&dir));
    let probe_arc = presentation_probe();
    let presentation_blocked = probe_arc.probe() == PresentationState::Blocked;
    let autostart_launch = is_autostart_launch();
    #[cfg(windows)]
    let store_to_nsis = !channel.is_packaged() && ink_platform_windows::package::store_vfs_settings_exist();
    #[cfg(not(windows))]
    let store_to_nsis = false;
    #[cfg(windows)]
    let policy_disabled = ink_platform_windows::package::is_onboarding_disabled_by_policy(Some(&dir));
    #[cfg(not(windows))]
    let policy_disabled = dir.join(".disable-onboarding").is_file();
    let startup_ctx = StartupContext {
        autostart_launch,
        presentation_blocked,
        store_to_nsis,
        policy_disabled,
    };
    // 모든 설정 쓰기는 저장 워커 한 줄로 직렬화한다(잠금 안에서 디스크를 건드리지 않게). 옛 폴더 흔적 표시를 넘겨
    // 본 파일이 없어도 이전 사용자를 처음 설치로 보지 않게 한다.
    let (store_worker, store_handle) = ink_store::StoreWorker::new(Box::new(
        ink_store::JsonFileStore::new(dir, portable).with_external_legacy_artifact(legacy_dir_existed),
    ));
    app.manage(store_handle);
    let (screen, raw_windows, monitors) = screen_ports();
    let self_layout = surfaces::SelfLayoutStore::default();
    app.manage(self_layout.clone());
    let windows: Box<dyn WindowCatalog> = Box::new(crate::SafeWindowCatalog::new(
        surfaces::TauriWindowCatalog::new(app.clone(), raw_windows, self_layout),
    ));
    let notifier = std::sync::Arc::new(TauriNotifier {
        app: app.clone(),
        tray_mode: Mutex::new(None),
        tray_tooltip: Mutex::new(None),
        last_lang: Mutex::new(None),
        capture_island_rect: Mutex::new(None),
        last_island_state: Mutex::new(None),
        last_dark: Mutex::new(None),
        mode_island_active: AtomicBool::new(false),
        last_mode_variant: Mutex::new(None),
        taskbar_light_cache: Mutex::new(None),
        last_state_meta: Mutex::new(None),
    });
    app.manage(notifier.clone());
    let ports = Ports {
        hotkeys: Box::new(TauriHotkeys { app: app.clone() }),
        probe: probe(),
        store: Box::new(store_worker),
        notifier: Box::new(crate::notifier::SharedNotifier(notifier)),
        screen,
        windows,
        monitors,
        overlay: Box::new(TauriOverlayHost::new(app.clone(), frames, thumbs)),
        elements: element_source(app),
        vision: vision_source(app),
        clipboard: Box::new(adapters::TauriClipboard { app: app.clone() }),
        files: Box::new(adapters::TauriFiles::new(app.clone())),
        clock: Box::new(adapters::SystemClock),
        pins: Box::new(pins::TauriPinHost::new(app.clone(), pin_store)),
    };
    let mut service = InkService::new_with_context(
        ports,
        Platform::current(),
        app.package_info().version.to_string(),
        startup_ctx,
    );
    service.set_presentation_probe(probe_arc);
    #[cfg(windows)]
    {
        service.set_window_pinner(Box::new(ink_platform_windows::topmost::WinWindowPinner::default()));
        service.cleanup_on_start();
    }
    service.set_clipboard_writer(app.state::<adapters::ClipboardWorker>().writer());
    service.set_package_runtime(pkg_runtime);
    // 권한·마이크·대체 앱 탐지는 잠금 밖 전용 스레드에서(1.8.6 스토어판 응답 없음). 서비스와 별도 탐지기를 쓴다.
    let env_probe = crate::env_probe::EnvProbeWorker::start(app.clone(), probe());
    service.set_env_refresher(Box::new(env_probe.clone()));
    app.manage(env_probe.clone());
    #[cfg(windows)]
    if channel.is_packaged() {
        service.set_autostart(Box::new(ink_platform_windows::package::WindowsStartupTaskAutostart::default()));
    }
    // 실시간 확대(Alt+2): Windows = Magnification API + HUD, 맥 = SCStream 돋보기 + HUD(M13), 그 밖 = 없음
    service.set_magnifier(zoom_hud::magnifier(app));
    // 녹화(단계 6.3): 임시 파일은 %TEMP%의 shookshok 폴더, 저장 폴더가 비면 사진 폴더의 shookshok
    #[cfg(windows)]
    {
        let temp = std::env::temp_dir().join(APP_DIR);
        let pictures = app.path().picture_dir().unwrap_or_else(|_| std::env::temp_dir()).join(APP_DIR);
        let make = move || -> Box<dyn ink_app::Recorder> {
            Box::new(ink_platform_windows::recorder::WinRecorder::new(temp.clone(), pictures.clone()))
        };
        service.set_recorder(make());
        service.set_recorder_factory(make);
    }
    // 맥 녹화(M15): SCStream → AVAssetWriter(H.264 + AAC). 임시 폴더 = $TMPDIR/Shookshok, 기본 저장 = 사진/Shookshok
    #[cfg(target_os = "macos")]
    {
        let temp = std::env::temp_dir().join(APP_DIR);
        let pictures = app.path().picture_dir().unwrap_or_else(|_| std::env::temp_dir()).join(APP_DIR);
        let h = app.clone();
        let rect_queue = std::sync::Arc::new(TrackedWindowRectQueue::default());
        let make = move || -> Box<dyn ink_app::Recorder> {
            let h = h.clone();
            let rect_queue = rect_queue.clone();
            let rec = ink_platform_macos::recorder::MacRecorder::new(temp.clone(), pictures.clone()).with_window_rect_callback(move |rect| {
                // 녹화 시작은 메인 스레드에서 서비스 잠금을 쥔 채 처음 자리를 알린다. `run_on_main_thread`는 메인 스레드에서
                // 부르면 그 자리에서 실행되어 같은 잠금을 다시 잡고 앱 전체가 멈췄다(2026-11-28 맥 창 녹화 실기).
                // 최신 값 한 칸 + 대기 표시로 병합해 지연 작업을 한 번에 하나만 띄우고 최신 rect만 반영한다.
                if !rect_queue.push(rect) {
                    return;
                }
                let q = rect_queue.clone();
                crate::overlay::defer(&h, move |app| {
                    if let Some(ink) = app.try_state::<Ink>() {
                        dispatch_tracked_window_rect(&ink, &q, |effects| {
                            crate::actions::emit_record_effects(app, effects, None);
                        });
                    } else {
                        let _ = q.take();
                    }
                });
            });
            Box::new(rec)
        };
        service.set_recorder(make());
        service.set_recorder_factory(make);
    }
    // 스크롤 캡처 대상 준비·영역 캡처·이어 붙이기·휠은 잠금 밖 워커에서 처리한다. 워커를 못 띄우면 기존 동기 경로.
    #[cfg(windows)]
    let scroll_worker = service.set_scroll_port(Box::new(ink_app::ScreenScrollPort(ink_platform_windows::screen::WindowsScreen)));
    #[cfg(target_os = "macos")]
    let scroll_worker = service.set_scroll_port(Box::new(ink_app::ScreenScrollPort(ink_platform_macos::MacScreen)));
    #[cfg(any(windows, target_os = "macos"))]
    if !scroll_worker {
        log::warn!("scroll capture worker could not start; using the synchronous path");
    }
    // 개발용 사람 정답 도구: 확정할 때마다 인식 시험 사례를 쓴다(시험 문서 화면에서만, 08 §5.2)
    if let Ok(dir) = std::env::var("SCREEN_INK_CASE_DIR") {
        log::warn!("recognition cases will be written on every confirm");
        service.set_case_dir(Some(dir));
    }
    let failed = service.start();
    let wizard_decision = service.startup_wizard_decision();
    let wizard_trigger = wizard_decision.trigger;
    if wizard_trigger == StartupWizardTrigger::Silent {
        app.state::<OverlayPrewarmGate>().release(app);
    }
    let autostart = service.settings().bool("general.autostart");
    let plan = startup_runtime_plan(service.runtime_effects_held(), service.settings());
    if service.runtime_effects_held() {
        log::info!("runtime effects held after settings read error");
    }
    // 시작 때 OS에 반영하는 값(보류한 키는 모름)을 기억해 두고, 이후 명령·회복 때 다른 것만 다시 맞춘다.
    app.manage(crate::runtime_sync::RuntimeSync::new(
        crate::runtime_sync::AppliedEffects::at_startup(
            &crate::runtime_sync::RuntimeSettingsSnapshot::capture(&service),
            crate::runtime_sync::HeldKeys::of(&service),
        ),
        service.is_readonly(),
    ));
    let ch_label = telemetry::channel_wire_label(channel, portable);
    let telemetry = telemetry::NativeTelemetry::start(
        telemetry_dir,
        ch_label.to_string(),
        app.package_info().version.to_string(),
        plan.telemetry_mode,
        service.is_onboarding_pending(),
    );
    ink_app::TelemetrySink::record(
        &*telemetry,
        ink_app::TelemetryEvent::passive("app_started", None).prop("autostart", autostart),
    );
    let initial = service.state();
    log::info!(
        "wizard_decision trigger={:?} reason={:?} channel={} portable={} readonly={} autostart_launch={} attempt={}",
        wizard_decision.trigger,
        wizard_decision.reason,
        ch_label,
        portable,
        initial.readonly,
        autostart_launch,
        wizard_decision.attempt,
    );
    ink_app::TelemetrySink::record(
        &*telemetry,
        ink_app::TelemetryEvent::passive("onboarding_decision", Some("system_ui"))
            .prop("reason", wizard_decision.reason.as_str())
            .prop("channel", ch_label)
            .prop("portable", portable)
            .prop("readonly", initial.readonly)
            .prop("autostart_launch", autostart_launch),
    );
    if wizard_trigger != StartupWizardTrigger::Silent {
        ink_app::TelemetrySink::record(
            &*telemetry,
            ink_app::TelemetryEvent::passive("onboarding_state", Some("system_ui")).prop("stage", "triggered"),
        );
    }
    service.set_telemetry(telemetry.clone());
    app.manage(telemetry);
    log::info!("Shookshok ready: {} hotkey(s) not registered", failed);
    app.manage(overlay::CaptureChannels::default());
    app.manage(overlay::LastOutsideCursor::default());
    app.manage(std::sync::Arc::new(crate::elements::ElementBlobStore::default()));
    app.manage(std::sync::Arc::new(crate::elements::ElementService::new(resolve_elements_dir(app))));
    app.manage(Ink(Mutex::new(service)));
    crate::clipboard_vault::init_on_setup(app, &vault_dir);
    // 시작 때 건너뛴 마이크 권한을 채운다(반영은 이벤트 루프가 돌기 시작한 뒤).
    env_probe.request(ink_app::EnvRefresh::Full);
    // MSIX판 바탕화면 바로가기: 첫 실행이면 만들고, 있는지 상태에 싣는다(작업 스레드).
    crate::desktop_shortcut::sync_on_startup(app);

    // 창·트레이는 플러그인 초기화가 끝난 뒤 이벤트 루프에서 만든다. 플러그인 setup은 플러그인 목록
    // 잠금을 쥔 채 돌고, 창을 만들면 창 생성 훅이 같은 잠금을 잡아 교착된다. 다른 스레드에서
    // run_on_main_thread를 부르면 즉시 실행이 아니라 이벤트 루프 대기열로 들어간다.
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        let h = handle.clone();
        if let Err(e) = handle.run_on_main_thread(move || {
            if let Err(e) = finish_setup(&h, initial, wizard_decision, started, autostart_launch) {
                log::error!("Shookshok setup failed: {e}");
            }
        }) {
            log::error!("Shookshok setup could not be scheduled: {e}");
        }
    });
    Ok(())
}

fn resolve_elements_dir<R: Runtime>(app: &AppHandle<R>) -> std::path::PathBuf {
    let mut candidates = Vec::new();
    if let Ok(res_dir) = app.path().resource_dir() {
        candidates.push(res_dir.join("elements"));
        candidates.push(res_dir.join("resources").join("elements"));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            candidates.push(parent.join("elements"));
        }
    }
    #[cfg(debug_assertions)]
    {
        let dev_dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../apps/screen-ink/src-tauri/resources/elements");
        candidates.push(dev_dir);
    }
    for c in &candidates {
        if c.join("elements-manifest.json").exists() || c.join("THIRD-PARTY-NOTICES.txt").exists() {
            return c.clone();
        }
    }
    candidates.into_iter().next().unwrap_or_else(|| std::path::PathBuf::from("elements"))
}

/// 사용자가 직접 켰는데 보이는 것이 하나도 없는 시작인가(마법사를 이미 마침·로그인 자동 시작 아님·업데이트 뒤 재시작 아님).
/// Windows 11은 새 트레이 아이콘을 작업 표시줄 ^ 안에 숨겨서, 이때 아무것도 띄우지 않으면 Store '열기'가 "안 켜짐"으로 보인다.
fn announce_running_on_manual_launch(
    trigger: StartupWizardTrigger,
    autostart_launch: bool,
    restarted_after_update: bool,
) -> bool {
    trigger == StartupWizardTrigger::Silent && !autostart_launch && !restarted_after_update
}

fn is_autostart_launch() -> bool {
    let has_flag = std::env::args_os().any(|a| a == "--autostart");
    #[cfg(windows)]
    {
        has_flag || ink_platform_windows::package::is_startup_task_activation()
    }
    #[cfg(not(windows))]
    {
        has_flag
    }
}

pub(crate) fn presentation_probe() -> std::sync::Arc<dyn ink_app::ports::PresentationProbe> {
    #[cfg(windows)]
    {
        std::sync::Arc::new(ink_platform_windows::package::WindowsPresentationProbe)
    }
    #[cfg(target_os = "macos")]
    {
        std::sync::Arc::new(ink_platform_macos::MacPresentationProbe)
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        std::sync::Arc::new(ink_app::ports::NoopPresentationProbe)
    }
}

fn tray_click_at_mouse_up(rect: tauri::Rect) -> crate::tray::TrayClick {
    #[cfg(target_os = "macos")]
    let click_pt = Some(ink_platform_macos::display::cursor_pt());
    #[cfg(not(target_os = "macos"))]
    let click_pt = None;
    crate::tray::TrayClick { rect, click_pt }
}

fn try_build_tray<R: Runtime>(app: &AppHandle<R>, initial: &InkState) -> tauri::Result<()> {
    let mode = if initial.hotkeys_enabled { TrayMode::Ready } else { TrayMode::Off };
    let _tray = TrayIconBuilder::with_id(TRAY_ID)
        .icon(tray_image(mode, light_taskbar()))
        .tooltip(tooltip(initial))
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
            // 왼쪽 싱글 클릭 = 팝오버(더블클릭 대기), 왼쪽 더블클릭 = 설정 창(또는 대기 중인 마법사), 오른쪽·가운데 클릭 = 즉시 팝오버
            let app = tray.app_handle();
            let now = Instant::now();
            let action = match event {
                TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Down, .. } => {
                    // 맥: 우리가 내린 덮개가 화면에 남아 있으면 트레이를 누르는 순간 내린다(빠져나올 길).
                    #[cfg(target_os = "macos")]
                    ink_platform_macos::cover::enforce("tray click");
                    app.state::<Mutex<TrayClickState>>().lock().unwrap_or_else(|e| e.into_inner()).on_left_down(now)
                }
                TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, rect, .. } => {
                    let click = tray_click_at_mouse_up(rect);
                    let active_or_just_closed = popover_active_or_just_closed(app);
                    app.state::<Mutex<TrayClickState>>()
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .on_left_up(now, click, active_or_just_closed)
                }
                TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } => {
                    app.state::<Mutex<TrayClickState>>().lock().unwrap_or_else(|e| e.into_inner()).on_left_double_click(now)
                }
                TrayIconEvent::Click { button_state: MouseButtonState::Up, rect, .. } => {
                    let click = tray_click_at_mouse_up(rect);
                    app.state::<Mutex<TrayClickState>>()
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .on_other_button_up(click)
                }
                _ => TrayClickAction::None,
            };
            match action {
                TrayClickAction::None => {}
                TrayClickAction::TogglePopover(click) => {
                    toggle_popover(app, click.rect, click.click_pt);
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
                    tauri::async_runtime::spawn(async move {
                        tokio::time::sleep(delay).await;
                        let h_main = h.clone();
                        let _ = h.run_on_main_thread(move || {
                            let click = h_main
                                .state::<Mutex<TrayClickState>>()
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .on_timer(gen);
                            if let Some(click) = click {
                                toggle_popover(&h_main, click.rect, click.click_pt);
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
                    log::info!("tray double-click: open settings/wizard");
                    let h = app.clone();
                    let _ = app.run_on_main_thread(move || {
                        let wizard_step = h.state::<Ink>().lock().should_route_second_instance_to_wizard();
                        if let Some(step) = wizard_step {
                            open_wizard_window(&h, step, WizardOrigin::User);
                        } else {
                            open_settings(&h);
                        }
                    });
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
    Ok(())
}

fn finish_setup<R: Runtime>(
    app: &AppHandle<R>,
    initial: InkState,
    wizard_decision: StartupWizardDecision,
    started: Instant,
    autostart_launch: bool,
) -> tauri::Result<()> {
    let wizard_trigger = wizard_decision.trigger;
    let announce_running = cfg!(windows)
        && announce_running_on_manual_launch(
            wizard_trigger,
            autostart_launch,
            std::env::args_os().any(|a| a == "--restarted-after-update"),
        );
    // B-20: 시작 마법사 예정 시 온보딩 플래그를 스케줄러·보조 창보다 먼저 세워 초기 팝업 경합을 막는다.
    if wizard_trigger != StartupWizardTrigger::Silent {
        update::set_onboarding_open(app, true);
    }
    // 자동 업데이트: 실행 시(적응형 지연)와 약 1시간마다(설정에서 끄면 자동 통신 0)
    update::schedule(app, presentation_probe());

    // macOS 기본 트레이 정책은 미리 적용하고, 마법사가 열릴 때는 open_wizard_window가 Regular로 승격한다.
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);

    // 1순위: 시작 마법사 오픈을 보조 창·트레이·자동실행 동기화보다 먼저 실행해 WebView2 초기화/포그라운드 양보를 막는다.
    match wizard_trigger {
        StartupWizardTrigger::FreshInstall => {
            open_wizard_window(app, 0, WizardOrigin::Startup);
        }
        StartupWizardTrigger::ResumeOnce(step) => {
            open_wizard_window(app, step, WizardOrigin::Startup);
        }
        StartupWizardTrigger::Silent => {}
    }
    if wizard_trigger != StartupWizardTrigger::Silent {
        let h_gate = app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(Duration::from_secs(2)).await;
            let h_rel = h_gate.clone();
            let _ = h_gate.run_on_main_thread(move || {
                if let Some(gate) = h_rel.try_state::<OverlayPrewarmGate>() {
                    gate.release(&h_rel);
                }
            });
        });
    }

    if let Err(e) = build_static_windows(app) {
        log::error!("static windows build failed (isolated): {e}");
    }
    // 업데이트·재서명 뒤 화면 기록 권한 확인(M10) + 1회성 온보딩 안내 섬 — 섬 창 준비 후 실행
    let h = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let app = h.clone();
        let blocked = presentation_probe().probe() == PresentationState::Blocked;
        let _ = h.run_on_main_thread(move || {
            let ink_state = app.state::<Ink>();
            let mut ink = ink_state.lock();
            ink.startup_permission_check();
            if !ink.emit_startup_onboarding_nudge(blocked) && !crate::desktop_shortcut::is_startup_announce_active() {
                // 기존 사용자 1회 질문은 한 번에 하나만 — 빠른 캡처 키 안내가 먼저, 기본 단축키 2판은 그다음 기회에.
                if !ink.emit_window_key_notice_island(blocked, true)
                    && !ink.emit_defaults_notice_island(blocked, true)
                    && announce_running
                {
                    // 서비스 잠금을 쥔 채라 `crate::tr`(다시 잠금)이 아니라 쥔 서비스의 언어로 글을 만든다.
                    let msg = crate::tr_for(ink.lang(), "island.launch.running");
                    // 기본 안내 1.2초로는 긴 문구를 읽을 수 없어 6초 둔다(마우스를 올리면 멈춘다).
                    ink.island(ink_app::IslandEvent::new(ink_app::IslandKind::Info, msg).duration_ms(6_000));
                }
            }
        });
    });
    if let Err(e) = zoom_hud::build(app) {
        log::error!("zoom hud window: {e}");
    }
    #[cfg(target_os = "macos")]
    {
        use ink_platform_macos::window::{configure, Role};
        let dark = chrome::is_dark_for_app(app);
        for (label, role) in [
            (ISLAND, Role::Island),
            (CAPTURE_TOAST, Role::Island),
            (pin_toolbar::PIN_TOOLBAR, Role::PinToolbar),
            (crate::POPOVER, Role::Popover),
        ] {
            if let Some(w) = app.get_webview_window(label) {
                if let Ok(ns) = w.ns_window() {
                    configure(ns, role);
                }
                if label == crate::POPOVER {
                    chrome::apply_class_a(&w, true, dark);
                    // 녹화 필터의 팝오버 제외는 시작부터 걸어 둔다(녹화 중 필터 교체가 마이크 오디오를 깨므로).
                    if let Ok(ns) = w.ns_window() {
                        ink_platform_macos::recorder::set_popover_recorder_exclude_window(
                            crate::windows::popover_recorder_exclude_id(
                                crate::qa_capturable(),
                                ink_platform_macos::window::window_number(ns),
                            ),
                        );
                    }
                } else {
                    chrome::apply_class_b(&w, true);
                }
            }
        }
    }
    for label in STARTUP_CAPTURE_EXCLUDED_WINDOWS {
        exclude_from_capture(app, label);
    }
    listen_system_events(app);
    start_ticker(app);
    #[cfg(feature = "perf-trace")]
    crate::perf::start(app);
    #[cfg(feature = "qa-harness")]
    crate::qa::start_from_env(app);

    if let Err(e) = try_build_tray(app, &initial) {
        log::warn!("tray build failed on first try (scheduling backoff retry): {e}");
        let h_tray = app.clone();
        let initial_tray = initial.clone();
        tauri::async_runtime::spawn(async move {
            for delay_ms in [500u64, 1500, 3000] {
                tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                let (tx, rx) = std::sync::mpsc::sync_channel(1);
                let h_try = h_tray.clone();
                let st_try = initial_tray.clone();
                if h_tray
                    .run_on_main_thread(move || {
                        let ok = h_try.tray_by_id(TRAY_ID).is_some() || try_build_tray(&h_try, &st_try).is_ok();
                        let _ = tx.send(ok);
                    })
                    .is_err()
                {
                    break;
                }
                if rx.recv_timeout(Duration::from_secs(2)).unwrap_or(false) {
                    log::info!("tray build succeeded on retry after {delay_ms} ms");
                    break;
                }
            }
        });
    }

    sync_autostart(app, true);
    if wizard_decision.deferred_presentation {
        let h_pres = app.clone();
        tauri::async_runtime::spawn(async move {
            for _ in 0..120 {
                tokio::time::sleep(Duration::from_secs(5)).await;
                if presentation_probe().probe() == PresentationState::Blocked {
                    continue;
                }
                let h_open = h_pres.clone();
                let _ = h_pres.run_on_main_thread(move || {
                    if h_open.get_webview_window(crate::WIZARD).is_none() {
                        let wizard_step = h_open.state::<Ink>().lock().should_route_second_instance_to_wizard();
                        if let Some(step) = wizard_step {
                            open_wizard_window(&h_open, step, WizardOrigin::Deferred);
                        }
                    }
                });
                break;
            }
        });
    }

    // 계측 줄(05 §9): 창 제목·파일 이름 없이 시간만
    log::info!("launch time {} ms", started.elapsed().as_millis());
    Ok(())
}

struct PendingTick {
    pending: std::sync::Arc<AtomicBool>,
    wake: std::sync::mpsc::SyncSender<()>,
}

impl PendingTick {
    fn claim(pending: &std::sync::Arc<AtomicBool>, wake: &std::sync::mpsc::SyncSender<()>) -> Option<Self> {
        use std::sync::atomic::Ordering;
        pending.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).ok()?;
        Some(Self { pending: pending.clone(), wake: wake.clone() })
    }
}

impl Drop for PendingTick {
    fn drop(&mut self) {
        self.pending.store(false, std::sync::atomic::Ordering::Release);
        let _ = self.wake.try_send(());
    }
}

/// 유휴에는 상태 변경을 기다리고, 메인에 보낸 작업이 드롭되거나 끝나면 다음 기한을 다시 구한다.
fn start_ticker<R: Runtime>(app: &AppHandle<R>) {
    use std::sync::{atomic::Ordering, mpsc, Arc};
    let (wake, rx) = mpsc::sync_channel(1);
    app.state::<Ink>().lock().set_tick_waker(wake.clone());
    // 잠긴 설정 파일을 저장 워커가 다시 읽으면 틱을 깨워 회복을 반영한다(기다리는 동안은 주기 틱 없음).
    if let Some(store) = app.try_state::<ink_store::StoreHandle>() {
        let store_wake = wake.clone();
        store.set_recovered_waker(move || {
            let _ = store_wake.try_send(());
        });
    }
    let handle = app.clone();
    let _ = std::thread::Builder::new().name("shookshok-tick".into()).spawn(move || {
        let pending = Arc::new(AtomicBool::new(false));
        let mut deadline: Option<Instant> = None;
        loop {
            if pending.load(Ordering::Acquire) {
                if rx.recv().is_err() { break; }
                continue;
            }
            let Some(ink) = handle.try_state::<Ink>() else { break };
            let delay = ink.lock().next_tick_delay();
            let Some(delay) = delay else {
                deadline = None;
                if rx.recv().is_err() { break; }
                continue;
            };
            let next = Instant::now() + delay;
            let due = deadline.unwrap_or(next).min(next);
            deadline = Some(due);
            if due > Instant::now() && rx.recv_timeout(due.saturating_duration_since(Instant::now())).is_ok() {
                continue;
            }
            let Some(guard) = PendingTick::claim(&pending, &wake) else { continue };
            deadline = None;
            let h = handle.clone();
            if handle.run_on_main_thread(move || {
                let _guard = guard;
                let (effects, snapshot, resync) = h.try_state::<Ink>().map_or((None, None, false), |ink| {
                    let mut service = ink.lock();
                    let effects = if service.next_tick_delay().is_some() {
                        service.tick_deferred()
                    } else {
                        None
                    };
                    let snapshot = effects.as_ref().filter(|e| e.emit_state).map(|_| service.state());
                    let resync = service.take_runtime_resync();
                    (effects, snapshot, resync)
                });
                if let Some(effects) = effects {
                    crate::actions::emit_record_effects(&h, effects, snapshot);
                }
                // 저장소가 회복되면 OS 효과를 디스크 값에 맞춘다(서비스 잠금을 푼 뒤).
                if resync {
                    crate::runtime_sync::reconcile(&h, false);
                }
            }).is_err() { break; }
        }
    });
}

#[cfg(any(windows, target_os = "macos"))]
pub(crate) static LAST_THEME_DARK: std::sync::atomic::AtomicI8 = std::sync::atomic::AtomicI8::new(-1);

#[cfg(any(windows, target_os = "macos"))]
fn record_last_theme_dark<R: Runtime>(app: &AppHandle<R>) {
    let pref = app.state::<Ink>().lock().settings().str("general.theme").to_string();
    LAST_THEME_DARK.store(i8::from(chrome::resolve_dark(&pref)), std::sync::atomic::Ordering::SeqCst);
}

#[cfg(any(windows, target_os = "macos"))]
fn handle_system_event<R: Runtime>(h: &AppHandle<R>, ev: SystemEvent) {
    if matches!(
        ev,
        SystemEvent::TrayAppearanceChange
            | SystemEvent::ThemeChange
            | SystemEvent::Resume
            | SystemEvent::Unlock
            | SystemEvent::DisplayChange
    ) {
        crate::notifier::invalidate_taskbar_light_cache();
    }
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
        reconcile_wizard_window_on_display_change(h);
        #[cfg(target_os = "macos")]
        crate::rec_frame::ensure_windows(h);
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

#[cfg(test)]
mod ticker_tests {
    use super::*;
    use std::sync::Arc;

    /// `src`에서 `signature`로 시작하는 함수 본문(첫 `{`부터 짝이 맞는 `}`까지).
    fn fn_body<'a>(src: &'a str, signature: &str) -> &'a str {
        let start = src.find(signature).unwrap_or_else(|| panic!("{signature} 없음"));
        let open = start + src[start..].find('{').expect("본문 시작");
        let mut depth = 0usize;
        for (i, ch) in src[open..].char_indices() {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return &src[open..=open + i];
                    }
                }
                _ => {}
            }
        }
        panic!("{signature} 본문 끝 없음")
    }

    #[test]
    fn 캡처_제외는_창을_만드는_자리에서_적용한다() {
        // 시작 목록에는 시작할 때 이미 있는 창만 둔다(처음 쓸 때 만드는 창은 그 시점에 없어 헛돈다)
        assert_eq!(STARTUP_CAPTURE_EXCLUDED_WINDOWS, &[ISLAND, CAPTURE_TOAST]);
        for lazy in [pin_toolbar::PIN_TOOLBAR, crate::clipboard_vault::CLIPBOARD, crate::rec_frame::REC_FRAME, crate::zoom_hud::LABEL] {
            assert!(!STARTUP_CAPTURE_EXCLUDED_WINDOWS.contains(&lazy), "{lazy}는 생성 함수에서 제외한다");
        }
        // 설정창·팝오버는 캡처에 찍힌다(팝오버는 녹화 중에만 따로 뺀다)
        assert!(!STARTUP_CAPTURE_EXCLUDED_WINDOWS.contains(&crate::SETTINGS));
        assert!(!STARTUP_CAPTURE_EXCLUDED_WINDOWS.contains(&crate::POPOVER));

        // 나머지는 생성 함수가 창을 만든 직후 스스로 제외한다(처음 쓸 때 만드는 창도 빠짐없이)
        for (src, signature, call) in [
            (include_str!("clipboard_vault.rs"), "fn build_window<", "exclude_from_capture(app, CLIPBOARD)"),
            (include_str!("pin_toolbar.rs"), "pub fn build<", "exclude_from_capture(app, PIN_TOOLBAR)"),
            (include_str!("rec_frame.rs"), "fn build_rec_window<", "exclude_from_capture(app, label)"),
            (include_str!("zoom_hud.rs"), "pub fn build<", "exclude_from_capture(app, LABEL)"),
        ] {
            let body = fn_body(src, signature);
            let built = body.find(".build()").unwrap_or_else(|| panic!("{signature}에 창 생성 없음"));
            let excluded = body.find(call).unwrap_or_else(|| panic!("{signature}가 {call}을 부르지 않는다"));
            assert!(excluded > built, "{signature}: 창을 만든 뒤에 제외해야 한다");
        }
    }

    #[test]
    fn 메인_정지_10초에_틱은_하나만_대기하고_드롭하면_다시_요청한다() {
        let pending = Arc::new(AtomicBool::new(false));
        let (wake, _rx) = std::sync::mpsc::sync_channel(1);
        let queued: Vec<_> = (0..40).filter_map(|_| PendingTick::claim(&pending, &wake)).collect();
        assert_eq!(queued.len(), 1);
        drop(queued);
        assert!(PendingTick::claim(&pending, &wake).is_some());
    }

    #[cfg(windows)]
    #[test]
    fn 잠김_시작은_os_부수효과를_보류한다() {
        let world = ink_platform_fake::FakeWorld::new();
        for (outcome, held) in [(ink_app::LoadOutcome::NotFound, false), (ink_app::LoadOutcome::IoError, true)] {
            world.store.0.lock().unwrap().load_outcome = Some(outcome);
            let svc = InkService::new(world.ports(), Platform::Win, "test");
            assert_eq!(svc.runtime_effects_held(), held);
            if held {
                assert_eq!(svc.startup_wizard_trigger(), StartupWizardTrigger::Silent);
            }
        }
    }

    #[test]
    fn 직접_켠_조용한_시작만_켜져_있다고_알린다() {
        use StartupWizardTrigger::{FreshInstall, ResumeOnce, Silent};
        assert!(announce_running_on_manual_launch(Silent, false, false));
        assert!(!announce_running_on_manual_launch(Silent, true, false), "로그인 자동 시작은 조용히");
        assert!(!announce_running_on_manual_launch(Silent, false, true), "업데이트 뒤 재시작은 업데이트 안내가 맡는다");
        assert!(!announce_running_on_manual_launch(FreshInstall, false, false), "마법사가 뜨면 따로 알리지 않는다");
        assert!(!announce_running_on_manual_launch(ResumeOnce(2), false, false));
    }

    #[test]
    fn 잠김_시작_계획은_자동_실행을_건드리지_않는다() {
        let settings = ink_domain::settings::Settings::defaults(Platform::Win);
        let held = startup_runtime_plan(true, &settings);
        assert_eq!(held.autostart, None);
        assert_eq!(held.telemetry_mode, telemetry::TelemetryMode::Held);
        assert_eq!(startup_runtime_plan(false, &settings).autostart, Some(settings.bool("general.autostart")));
    }

    #[cfg(windows)]
    #[test]
    fn 자동_실행으로_미룬_마법사를_안내창으로_열면_정식_실행이다() {
        use ink_app::service::WizardOpenRequest;
        let world = ink_platform_fake::FakeWorld::new();
        let mut svc = InkService::new_with_context(world.ports(), Platform::Win, "test",
            StartupContext { autostart_launch: true, ..Default::default() });
        assert_eq!(svc.startup_wizard_trigger(), StartupWizardTrigger::Silent);
        assert_eq!(svc.wizard_open_request(5), WizardOpenRequest::Official(0));
        assert_eq!(svc.record_wizard_attempt(), ink_app::WizardAttemptResult::Proceed(1));
        assert!(svc.update_setting("draw.width", &serde_json::json!(6)).ok);
        assert_eq!(svc.settings().str("onboarding.state"), "pending");
        svc.end_wizard_session();
        assert!(svc.update_setting("draw.width", &serde_json::json!(7)).ok);
        assert_eq!(svc.settings().str("onboarding.state"), "pending");
        assert_eq!(svc.record_wizard_attempt(), ink_app::WizardAttemptResult::Proceed(2));
        svc.wizard_rendered();
        assert!(svc.update_setting("draw.width", &serde_json::json!(8)).ok);
        assert_eq!(svc.settings().str("onboarding.state"), "shown");
        svc.complete_wizard();
        let next = InkService::new(world.ports(), Platform::Win, "test");
        assert_eq!(next.startup_wizard_trigger(), StartupWizardTrigger::Silent);
        assert_eq!(next.settings().str("onboarding.state"), "completed");
        assert_eq!(next.wizard_open_request(5), WizardOpenRequest::Replay(5));
    }

    #[test]
    fn 종료_중에도_진행_중인_세대_뒤의_마지막_요청을_적용한다() {
        use std::sync::mpsc;
        let (applied, results) = mpsc::channel();
        let (release, wait) = mpsc::channel();
        let wait = Mutex::new(wait);
        let worker = AutostartWorker::new(move |on, generation| {
            applied.send((on, generation)).unwrap();
            if on {
                wait.lock().unwrap().recv().unwrap();
            }
        });
        worker.request(true).unwrap();
        assert_eq!(results.recv().unwrap(), (true, 1));
        worker.request(false).unwrap();
        assert!(!worker.drain(Duration::ZERO));
        drop(worker);
        release.send(()).unwrap();
        assert_eq!(results.recv_timeout(Duration::from_secs(2)).unwrap(), (false, 2));
    }

    #[test]
    fn 자동_실행_일시_오류는_최신_요청만_재시도하고_최종_실패를_반환한다() {
        use ink_domain::package::{evaluate_startup_task, StartupTaskState};
        let ok = evaluate_startup_task(true, StartupTaskState::Enabled);
        let mut calls = 0;
        let result = retry_startup_task(|| {
            calls += 1;
            if calls == 1 { Err("WinRT 시간 초과".into()) } else { Ok(ok.clone()) }
        }, || true);
        assert_eq!(result, Some(Ok(ok)));
        assert_eq!(calls, 2);
        let mut calls = 0;
        let mismatch = retry_startup_task(|| { calls += 1; Err("상태 불일치".into()) }, || true);
        assert_eq!(mismatch, Some(Err("상태 불일치".into())));
        assert_eq!(calls, 2);
        let stale = retry_startup_task(|| panic!("이전 세대를 OS에 적용함"), || false);
        assert_eq!(stale, None);
    }

    #[test]
    fn 자동_실행_연타는_마지막_요청만_같은_스레드에서_적용한다() {
        use std::sync::mpsc;
        let (applied, results) = mpsc::channel();
        let (release, wait) = mpsc::channel();
        let wait = Mutex::new(wait);
        let worker = AutostartWorker::new(move |on: bool, gen| {
            applied.send((on, gen, std::thread::current().id())).unwrap();
            wait.lock().unwrap().recv().unwrap();
        });
        let mut first_thread = None;
        for round in 0..100 {
            let base = round * 4;
            worker.request(true).unwrap();
            let (on, gen, thread) = results.recv_timeout(Duration::from_secs(2)).unwrap();
            assert!(on);
            assert_eq!(gen, base + 1);
            assert_eq!(*first_thread.get_or_insert(thread), thread);
            worker.request(false).unwrap();
            worker.request(true).unwrap();
            worker.request(false).unwrap();
            release.send(()).unwrap();
            assert_eq!(results.recv_timeout(Duration::from_secs(2)).unwrap(), (false, base + 4, thread));
            release.send(()).unwrap();
        }
    }

    #[test]
    fn 자동실행_등록값_마이그레이션은_autostart_인자_유무와_앱_경로를_구분한다() {
        assert!(autostart_value_needs_arg_migration(r#""C:\Users\alice\AppData\Local\Shookshok\screen-ink.exe""#));
        assert!(!autostart_value_needs_arg_migration(r#""C:\Users\alice\AppData\Local\Shookshok\screen-ink.exe" --autostart"#));
        assert!(autostart_value_needs_arg_migration("<plist><array><string>/Applications/Shookshok.app/Contents/MacOS/screen-ink</string></array></plist>"));
        assert!(!autostart_value_needs_arg_migration("<plist><array><string>/Applications/Shookshok.app/Contents/MacOS/screen-ink</string><string>--autostart</string></array></plist>"));
        assert!(!autostart_value_needs_arg_migration(r#""C:\Program Files\OtherApp\other.exe""#));
        assert!(!autostart_value_needs_arg_migration(""));
    }

    #[test]
    fn 자동실행_drain은_진행중인_마지막_요청이_끝날_때까지_기다린다() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let applied = Arc::new(AtomicBool::new(false));
        let applied_bg = Arc::clone(&applied);
        let worker = AutostartWorker::new(move |on: bool, _gen| {
            std::thread::sleep(Duration::from_millis(80));
            applied_bg.store(on, Ordering::SeqCst);
        });
        worker.request(true).unwrap();
        assert!(worker.drain(Duration::from_millis(1500)));
        assert!(applied.load(Ordering::SeqCst));
    }

    #[test]
    fn 창_추적_콜백은_서비스_잠금을_쥔_채_녹화_프레임_포트를_부르지_않는다() {
        use ink_app::{CaptureView, DrawSession, IslandEvent, LiveZoomState, Notifier};
        use ink_domain::geometry::PhysRect;
        use ink_domain::recording::RecTarget;
        use std::sync::atomic::AtomicUsize;
        use std::sync::atomic::Ordering as AtomicOrdering;

        struct LockCheckingNotifier {
            inner: ink_platform_fake::RecordingNotifier,
            ink_ref: Arc<Mutex<Option<Arc<Ink>>>>,
            locked_calls: Arc<AtomicUsize>,
            unlocked_calls: Arc<AtomicUsize>,
        }

        impl Notifier for LockCheckingNotifier {
            fn state(&self, state: &InkState) {
                self.inner.state(state);
            }
            fn island(&self, event: &IslandEvent) {
                self.inner.island(event);
            }
            fn capture(&self, view: &CaptureView) {
                self.inner.capture(view);
            }
            fn draw(&self, session: &DrawSession) {
                self.inner.draw(session);
            }
            fn zoom(&self, state: Option<&LiveZoomState>) {
                self.inner.zoom(state);
            }
            fn record_frame(&self, rect: Option<PhysRect>) {
                if let Some(ink) = self.ink_ref.lock().unwrap().as_ref() {
                    if ink.0.try_lock().is_err() {
                        self.locked_calls.fetch_add(1, AtomicOrdering::SeqCst);
                    } else {
                        self.unlocked_calls.fetch_add(1, AtomicOrdering::SeqCst);
                    }
                }
                self.inner.record_frame(rect);
            }
        }

        let world = ink_platform_fake::FakeWorld::new();
        let ink_ref = Arc::new(Mutex::new(None));
        let locked_calls = Arc::new(AtomicUsize::new(0));
        let unlocked_calls = Arc::new(AtomicUsize::new(0));
        let notifier = Arc::new(LockCheckingNotifier {
            inner: world.notifier.clone(),
            ink_ref: Arc::clone(&ink_ref),
            locked_calls: Arc::clone(&locked_calls),
            unlocked_calls: Arc::clone(&unlocked_calls),
        });
        struct ArcNotifier(Arc<LockCheckingNotifier>);
        impl Notifier for ArcNotifier {
            fn state(&self, state: &InkState) { self.0.state(state); }
            fn island(&self, event: &IslandEvent) { self.0.island(event); }
            fn capture(&self, view: &CaptureView) { self.0.capture(view); }
            fn draw(&self, session: &DrawSession) { self.0.draw(session); }
            fn zoom(&self, state: Option<&LiveZoomState>) { self.0.zoom(state); }
            fn record_frame(&self, rect: Option<PhysRect>) { self.0.record_frame(rect); }
        }

        let mut ports = world.ports();
        ports.notifier = Box::new(ArcNotifier(Arc::clone(&notifier)));
        let mut svc = InkService::new(ports, Platform::Mac, "test");
        svc.start();
        world.install_recorder(&mut svc);
        let layout = world.screen.0.lock().unwrap().layout.clone();
        let r1 = PhysRect::new(100, 120, 640, 480);
        svc.start_recording(RecTarget::Window { handle: 1, rect: r1 }, &layout);
        let ink = Arc::new(Ink(Mutex::new(svc)));
        *ink_ref.lock().unwrap() = Some(Arc::clone(&ink));

        let queue = TrackedWindowRectQueue::default();
        assert!(queue.push(Some(r1)));
        let emit_notifier = Arc::clone(&notifier);
        dispatch_tracked_window_rect(&ink, &queue, |effects| {
            if let Some(rect) = effects.record_frame {
                emit_notifier.record_frame(rect);
            }
        });

        assert_eq!(locked_calls.load(AtomicOrdering::SeqCst), 0, "서비스 잠금을 쥔 채 record_frame을 부르면 안 된다");
        assert_eq!(unlocked_calls.load(AtomicOrdering::SeqCst), 1, "잠금을 놓은 뒤 record_frame이 1회 발행되어야 한다");
        assert_eq!(world.notifier.0.lock().unwrap().record_frames, vec![Some(r1)]);
    }

    #[test]
    fn 합성_데스크톱_패턴은_불투명_bgra_격자와_샘플_카드를_생성한다() {
        assert_eq!((SYNTHETIC_DESKTOP_W, SYNTHETIC_DESKTOP_H), (1920, 1080));
        let w = 320u32;
        let h = 180u32;
        let bytes = build_synthetic_bgra_pattern(w, h);
        assert_eq!(bytes.len(), (w * h * 4) as usize);
        assert!(bytes.chunks_exact(4).all(|px| px[3] == 255));
        let corner = &bytes[0..4];
        let center_idx = (((h / 2) * w + (w / 2)) * 4) as usize;
        let center = &bytes[center_idx..center_idx + 4];
        assert!(center[0] > corner[0] && center[1] > corner[1] && center[2] > corner[2]);
    }
}
