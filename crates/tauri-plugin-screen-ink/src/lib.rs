//! tauri-plugin-screen-ink — 앱 핵심(InkService)을 Tauri에 붙인다(03 §2·§6).
//!
//! - 명령 `plugin:screen-ink|…` = `InkClient` 메서드(packages/ink-client/src/tauri.js와 1:1)
//! - 이벤트 `screen-ink://state` · `screen-ink://island` · `screen-ink://draw`(판서 세션)
//! - 창: `ink-popover`(트레이 팝오버 S01) · `ink-settings`(S02~S05) · `ink-island`(섬 S17)
//! - 전역 단축키 = tauri-plugin-global-shortcut 어댑터, 트레이 아이콘 = 코드로 그림(tray_art)
//!
//! 스레드 규칙: 서비스는 메인 스레드에서만 만진다(동기 명령·트레이·단축키 처리). 창을 새로 만드는
//! 명령(`run`)만 비동기로 두고(Windows WebView2 교착 회피) 서비스 일은 메인 스레드로 넘긴다.

// Windows·맥 밖(리눅스 개발용 대체 경로)에서는 운영체제 전용 기능이 붙지 않아 쓰이지 않는 항목이 생긴다.
// 출시 대상인 Windows·맥은 CI에서 그대로 -D warnings로 검사한다.
#![cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code, clippy::needless_return))]

#[cfg(all(feature = "store-build", feature = "exe-updater"))]
compile_error!("store-build and exe-updater features cannot be enabled together");
#[cfg(all(feature = "store-build", feature = "qa-harness"))]
compile_error!("store-build and qa-harness features cannot be enabled together");

#[cfg(feature = "perf-trace")]
macro_rules! perf_emit {
    ($event:expr, $target:expr, json: $payload:expr) => {
        crate::perf::ipc::record($event, $target, crate::perf::ipc::json_bytes($payload));
    };
    ($event:expr, $target:expr, $bytes:expr) => {
        crate::perf::ipc::record($event, $target, $bytes);
    };
}

#[cfg(not(feature = "perf-trace"))]
macro_rules! perf_emit {
    ($event:expr, $target:expr, json: $payload:expr) => {};
    ($event:expr, $target:expr, $bytes:expr) => {};
}

#[cfg(any(feature = "perf-trace", test))]
mod perf;
#[cfg(any(feature = "qa-harness", test))]
mod qa;
mod adapters;
mod chrome;
mod clipboard_vault;
mod island_hit;
mod overlay;
mod pin_drag;
mod pin_resize;
mod pin_toolbar;
mod pins;
mod rec_frame;
mod surfaces;
mod timer;
mod timer_drag;
mod timer_resize;
mod tray_art;
mod zoom_hud;
mod update;
mod telemetry;
mod admin_stats;
mod actions;
mod commands;
mod desktop_shortcut;
mod elements;
mod env_probe;
mod export;
mod file_dialog;
mod island;
mod notifier;
mod runtime_sync;
mod settings_window;
mod setup;
mod tray;
mod windows;

pub use settings_window::{handle_second_instance, open_settings, open_settings_tab};
#[allow(unused_imports)]
pub(crate) use commands::pin::dispatch_pin_menu_action;
#[allow(unused_imports)]
pub(crate) use export::{on_main_thread, reveal_path, today};
#[allow(unused_imports)]
pub(crate) use island::{set_island_dock, IslandDock};
#[allow(unused_imports)]
pub(crate) use settings_window::{capture_and_flush_settings, current_monitors};
#[allow(unused_imports)]
pub(crate) use setup::{exclude_from_capture, qa_capturable};

use crate::actions::on_hotkey;
use crate::setup::{setup, HotkeySlots};
#[cfg(test)]
use crate::{
    commands::diagnostics::diag,
    commands::settings::{tidy_font_names, windows_family_names},
    export::{
        drive_prepared_copy, export_meta, resolve_worker_export_outcome, run_copy_attempt_on_main,
    },
    island::{
        capture_toast_fallback_ms, capture_toast_placement, island_body_top_y,
        island_fallback_duration, island_placement, island_window_rect, resolve_island_hidden_cas,
        should_schedule_island_fallback, CAPTURE_TOAST_CARD_SIZE, CAPTURE_TOAST_SIZE,
        ISLAND_BODY_MAX_SIZE, ISLAND_SHADOW_PAD_BOTTOM, ISLAND_SHADOW_PAD_TOP, ISLAND_SIZE,
    },
    settings_window::settings_webview_url,
    setup::TrackedWindowRectQueue,
    tray::{
        tooltip_for, TrayClickAction, TrayClickState, TRAY_DOUBLE_CLICK_WINDOW,
        TRAY_DOUBLE_CLICK_UP_SUPPRESS,
    },
};
use ink_app::InkService;
use ink_app::InkState;
#[cfg(test)]
use ink_app::IslandKind;
use ink_domain::i18n::Lang;
#[cfg(test)]
use ink_domain::geometry::PhysRect;
use ink_domain::shortcuts::Platform;
#[cfg(test)]
use serde_json::Value;
#[cfg(test)]
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
#[cfg(not(feature = "perf-trace"))]
use std::sync::MutexGuard;
#[cfg(test)]
use std::time::Duration;
use std::time::Instant;
use tauri::plugin::{Builder as PluginBuilder, TauriPlugin};
use tauri::{AppHandle, Emitter, Manager, RunEvent, Runtime, WebviewUrl, WebviewWindowBuilder};
#[cfg(test)]
use tauri::{PhysicalPosition, Rect};
use tauri_plugin_global_shortcut::ShortcutState;

// 모든 슉쇽 창이 같은 WebView2 환경을 쓰도록 브라우저 인자를 한 곳에서 정한다.
pub(crate) fn app_window<R: Runtime>(app: &AppHandle<R>, label: impl Into<String>, url: WebviewUrl) -> WebviewWindowBuilder<'_, R, AppHandle<R>> {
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

/// 지정한 창 라벨 조건에 맞는 대상에게만 1회 직렬화로 이벤트를 전달한다(`P-11`).
pub(crate) fn emit_to_labels<R, S, F>(
    app: &AppHandle<R>,
    event: &str,
    payload: S,
    match_label: F,
) -> tauri::Result<()>
where
    R: Runtime,
    S: serde::Serialize + Clone,
    F: Fn(&str) -> bool,
{
    app.emit_filter(event, payload, |target| match target {
        tauri::EventTarget::Window { label }
        | tauri::EventTarget::Webview { label }
        | tauri::EventTarget::WebviewWindow { label }
        | tauri::EventTarget::AnyLabel { label } => match_label(label.as_str()),
        _ => false,
    })
}

pub const POPOVER: &str = "ink-popover";
pub const SETTINGS: &str = "ink-settings";
pub const WIZARD: &str = "ink-wizard";
pub const ISLAND: &str = "ink-island";
pub const CAPTURE_TOAST: &str = "ink-capture-toast";
pub const UPDATE: &str = "ink-update";

pub(crate) const TRAY_ID: &str = "screen-ink";
/// 화면에 보이는 앱 이름(docs/brand/README.md). 내부 식별자(플러그인·이벤트·트레이 ID)는 `screen-ink` 그대로.
pub const APP_NAME: &str = "슉쇽";
/// 영문 이름. 폴더·파일 이름(사진\Shookshok, %APPDATA%\Shookshok)과 화면에 보이는 영문 표기가 모두 `Shookshok`이다.
pub const APP_DIR: &str = "Shookshok";
/// 이름을 바꾸기 전 설정 폴더 — 새 폴더가 없으면 한 번 옮긴다.
pub(crate) const LEGACY_DIR: &str = "screen-ink";
pub(crate) const EVT_STATE: &str = "screen-ink://state";
pub(crate) const EVT_ISLAND: &str = "screen-ink://island";
pub(crate) const EVT_ISLAND_DOCK: &str = "screen-ink://island-dock";
pub(crate) const EVT_ISLAND_GEN: &str = "screen-ink://island-gen";
pub(crate) const EVT_CAPTURE_TOAST: &str = "screen-ink://capture-toast";
pub(crate) const EVT_CAPTURE_TOAST_DIALOG: &str = "screen-ink://capture-toast-dialog";
/// 맥 카드 창의 실제 커서 안/밖(`{ inside }`). 맥에서만 보낸다.
#[cfg(target_os = "macos")]
pub(crate) const EVT_CAPTURE_TOAST_HOVER: &str = "screen-ink://capture-toast-hover";
pub(crate) const EVT_CAPTURE: &str = "screen-ink://capture";
pub(crate) const EVT_CAPTURE_GESTURE: &str = "screen-ink://capture-gesture";
pub(crate) const EVT_CAPTURE_COMMAND: &str = "screen-ink://capture-command";
pub(crate) const EVT_DRAW: &str = "screen-ink://draw";
#[cfg(any(target_os = "macos", all(windows, any(feature = "exe-updater", feature = "store-build"))))]
pub(crate) const EVT_UPDATE: &str = "screen-ink://update";

pub(crate) const EVT_DRAW_COMMAND: &str = "screen-ink://draw-command";
pub(crate) const EVT_DRAW_CAPTURE_REQUEST: &str = "screen-ink://draw-capture-request";
/// 이미 열린 시작 마법사 창(`ink-wizard`)으로 단계·다시 보기 상태를 전달한다
pub(crate) const EVT_WIZARD_REPLAY: &str = "screen-ink://wizard-replay";
/// 이미 열린 설정 창(`ink-settings`)으로 지정 탭 전환을 전달한다
pub(crate) const EVT_SETTINGS_TAB: &str = "screen-ink://settings-tab";

/// 관리 상태: 서비스 하나.
pub struct Ink(pub(crate) Mutex<InkService>);

#[cfg(feature = "perf-trace")]
pub(crate) type InkGuard<'a> = perf::lock::TrackedGuard<'a, InkService>;
#[cfg(not(feature = "perf-trace"))]
pub(crate) struct LockGuard<'a, T> {
    // 필드 선언 순서로 MutexGuard가 먼저 해제된 뒤 InkLockScope가 해제된다.
    guard: MutexGuard<'a, T>,
    _scope: ink_app::lock_guard::InkLockScope,
}
#[cfg(not(feature = "perf-trace"))]
impl<T> std::ops::Deref for LockGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.guard
    }
}
#[cfg(not(feature = "perf-trace"))]
impl<T> std::ops::DerefMut for LockGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.guard
    }
}
#[cfg(not(feature = "perf-trace"))]
pub(crate) type InkGuard<'a> = LockGuard<'a, InkService>;

impl Ink {
    #[cfg(feature = "perf-trace")]
    #[track_caller]
    pub(crate) fn lock(&self) -> InkGuard<'_> {
        let loc = std::panic::Location::caller();
        let guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        perf::lock::TrackedGuard::new(guard, loc)
    }

    #[cfg(not(feature = "perf-trace"))]
    pub(crate) fn lock(&self) -> InkGuard<'_> {
        let guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let scope = ink_app::lock_guard::InkLockScope::enter();
        LockGuard { guard, _scope: scope }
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

#[inline]
pub(crate) fn is_current_main_thread(owner_thread: std::thread::ThreadId) -> bool {
    #[cfg(all(target_os = "macos", not(test)))]
    {
        let _ = owner_thread;
        extern "C" {
            fn pthread_main_np() -> std::os::raw::c_int;
        }
        // SAFETY: macOS libSystem 기본 심볼이며 무인자·스레드 안전 순수 질의다(메인 스레드일 때만 1).
        unsafe { pthread_main_np() == 1 }
    }
    #[cfg(not(all(target_os = "macos", not(test))))]
    {
        std::thread::current().id() == owner_thread
    }
}

/// NEON-01: 비-메인 스레드가 `Ink::lock()`을 쥔 상태에서 `surfaces()` / `self_dom()`을 호출할 때
/// macOS `tao::Window`의 `get_on_main`(`dispatch_sync`)과 메인 스레드의 `Ink::lock()` 대기가 교차하는
/// AB-BA 데드락을 원천 방지하는 스냅샷 캐시 래퍼.
pub(crate) struct SafeWindowCatalog<W> {
    inner: W,
    owner_thread: std::thread::ThreadId,
    cached_surfaces: Mutex<ink_domain::snapshot::SurfaceSnapshot>,
    cached_dom: Mutex<std::collections::HashMap<u64, (ink_domain::geometry::PhysRect, Vec<ink_domain::snapshot::SelfDomNode>)>>,
}

impl<W> SafeWindowCatalog<W> {
    pub(crate) fn new(inner: W) -> Self {
        Self {
            inner,
            owner_thread: std::thread::current().id(),
            cached_surfaces: Mutex::new(ink_domain::snapshot::SurfaceSnapshot::default()),
            cached_dom: Mutex::new(std::collections::HashMap::new()),
        }
    }
}

impl<W: ink_app::WindowCatalog> ink_app::WindowCatalog for SafeWindowCatalog<W> {
    fn windows(&self) -> Vec<ink_domain::snapshot::RawWindow> {
        self.inner.windows()
    }

    fn children(&self, window: u64) -> Vec<ink_domain::geometry::PhysRect> {
        self.inner.children(window)
    }

    fn surfaces(&self) -> ink_domain::snapshot::SurfaceSnapshot {
        if is_current_main_thread(self.owner_thread) {
            let snap = self.inner.surfaces();
            *self.cached_surfaces.lock().unwrap_or_else(|e| e.into_inner()) = snap.clone();
            let mut dom_guard = self.cached_dom.lock().unwrap_or_else(|e| e.into_inner());
            dom_guard.retain(|handle, _| snap.records.iter().any(|r| r.handle == *handle));
            snap
        } else {
            log::debug!("SafeWindowCatalog::surfaces() called off main thread; returning cached snapshot");
            self.cached_surfaces.lock().unwrap_or_else(|e| e.into_inner()).clone()
        }
    }

    fn self_dom(
        &self,
        window: u64,
        expected_frame: ink_domain::geometry::PhysRect,
    ) -> Vec<ink_domain::snapshot::SelfDomNode> {
        if is_current_main_thread(self.owner_thread) {
            let nodes = self.inner.self_dom(window, expected_frame);
            self.cached_dom
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(window, (expected_frame, nodes.clone()));
            nodes
        } else {
            let guard = self.cached_dom.lock().unwrap_or_else(|e| e.into_inner());
            guard
                .get(&window)
                .filter(|(frame, _)| {
                    (frame.w - expected_frame.w).abs() <= 6 && (frame.h - expected_frame.h).abs() <= 6
                })
                .map(|(_, nodes)| nodes.clone())
                .unwrap_or_default()
        }
    }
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
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--autostart"])))
        .plugin(tauri_plugin_dialog::init())
        .plugin(init())
}

/// screen-ink 플러그인 자체. 보통은 [`install`]을 쓴다.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    PluginBuilder::new("screen-ink")
        .invoke_handler(tauri::generate_handler![
            commands::settings::get_state,
            commands::window_content_ready,
            commands::settings::take_pending_settings_tab,
            commands::settings::get_storage_stats,
            commands::update::get_update_state,
            commands::update::get_update_check_result,
            commands::settings::update_setting,
            commands::settings::preview_shortcut,
            commands::settings::set_shortcut,
            commands::settings::reset_shortcut_group,
            commands::settings::undo,
            commands::settings::set_hotkeys_enabled,
            commands::settings::shortcut_capture,
            commands::draw::save_pdf,
            commands::settings::system_fonts,
            commands::settings::audio_inputs,
            commands::capture::text_focus,
            actions::run,
            commands::settings::preview_import,
            commands::settings::apply_import,
            commands::settings::reset_all,
            commands::capture::overlay_ready,
            commands::capture::capture_channel,
            commands::capture::capture_input,
            commands::pin::pin_info,
            commands::pin::pin_action,
            commands::pin::pin_zoom,
            commands::pin::pin_fit,
            commands::pin::pin_reflow,
            commands::pin::pin_resize_start,
            commands::pin::pin_resize_step,
            commands::pin::pin_resize_end,
            commands::pin::pin_reset_size,
            commands::pin::pin_copy_text,
            commands::pin::pin_full_text,
            commands::pin::pin_update_text,
            commands::pin::pin_toolbar_open,
            commands::pin::pin_toolbar_sync,
            commands::pin::pin_toolbar_close,
            commands::pin::pin_toolbar_command,
            commands::pin::pin_toolbar_layout,
            commands::pin::pin_toolbar_set_focusable,
            commands::pin::pin_toolbar_drag_start,
            commands::pin::pin_toolbar_drag_step,
            commands::pin::pin_toolbar_drag_end,
            commands::draw::draw_ready,
            commands::draw::draw_frame,
            commands::draw::draw_finish,
            commands::draw::draw_restore,
            commands::draw::draw_export,
            commands::draw::draw_export_reserve,
            commands::draw::draw_capture_ready,
            commands::draw::draw_island,
            commands::draw::draw_pen_metrics,
            commands::zoom::zoom_input,
            commands::capture::capture_annotations,
            commands::capture::capture_commit_annotated,
            commands::diagnostics::export_diagnostics,
            commands::diagnostics::ui_log,
            timer::timer_ready,
            timer::timer_set_capture_exclude,
            timer::timer_other_rects,
            timer::timer_claim_audio,
            timer::timer_set_active,
            timer::timer_force_close_all,
            timer::timer_set_window_mode,
            timer::timer_set_always_on_top,
            timer_drag::timer_drag_start,
            timer_drag::timer_drag_end,
            timer_resize::timer_resize_start,
            timer_resize::timer_resize_end,
            commands::capture::save_last_with,
            commands::capture::set_capture_toast_focusable,
            commands::capture::report_self_layout,
            telemetry::analytics_track,
            telemetry::get_telemetry_preview,
            admin_stats::admin_stats_status,
            admin_stats::admin_stats_query,
            admin_stats::admin_stats_save_report,
            admin_stats::admin_stats_open_link,
            commands::vault::vault_list,
            commands::vault::vault_copy,
            commands::vault::vault_toggle_pin,
            commands::vault::vault_delete,
            commands::vault::vault_clear,
            commands::vault::vault_pause,
            commands::vault::vault_action,
            commands::vault::vault_open_settings,
            commands::vault::vault_close,
            commands::vault::vault_set_blur_guard,
            commands::elements::elements_status,
            commands::elements::elements_search,
            commands::elements::elements_meta,
            commands::elements::elements_blob_put,
            commands::elements::elements_notices,
            commands::elements::elements_touch_idle
        ])
        .register_asynchronous_uri_scheme_protocol(overlay::SCHEME, |ctx, req, responder| {
            let app = ctx.app_handle().clone();
            tauri::async_runtime::spawn_blocking(move || {
                responder.respond(overlay::serve_async(&app, &req));
            });
        })
        .setup(|app, _api| {
            setup(app)?;
            let thumbs = app.state::<Ink>().lock().recent_thumb_store();
            app.manage(thumbs);
            Ok(())
        })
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
                #[cfg(windows)]
                ink_platform_windows::events::shutdown();
            }
            if matches!(event, RunEvent::ExitRequested { code: Some(_), .. } | RunEvent::Exit) {
                // 운영체제 종료·업데이트 재시작처럼 [끝내기] 밖에서 온 종료도 녹화를 마무리한다(C2-12, 한 번만 실행)
                actions::finish_shutdown(_app, false);
                pins::shutdown_standby(_app);
                #[cfg(windows)]
                if let Some(ink) = _app.try_state::<Ink>() { ink.lock().unpin_all(false); }
            }
            if matches!(event, RunEvent::Exit) {
                // 로그아웃·Cmd+Q처럼 [끝내기] 밖에서 온 종료도 세션 보관 항목을 디스크에서 지운다.
                // 업데이트·다시 시작은 프로세스에 저장한 종료 사유로 항목을 남긴다(두 번 불러도 안전).
                clipboard_vault::on_exit(_app);
                // OS·업데이터가 직접 시작한 종료에서도 자동 실행 마지막 요청이 끝난 뒤 저장 워커를 합류한다.
                setup::drain_autostart(_app);
                // 마지막: 업데이트 종료 처리까지 끝난 뒤 남은 쓰기를 마치고 저장 워커를 멈춘다.
                if let Some(store) = _app.try_state::<ink_store::StoreHandle>() {
                    // 느린 저장 장치에서 종료가 멈추지 않게 상한을 둔다(넘으면 경고 뒤 진행).
                    if !store.flush_and_join_timeout(std::time::Duration::from_secs(3)) {
                        log::warn!("settings store did not finish within shutdown limit");
                    }
                }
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
        assert_eq!(tooltip_for(Lang::En, true, 0, 0), "Shookshok");
        assert_eq!(tooltip_for(Lang::Ko, false, 2, 1), "슉쇽 · 단축키 꺼짐 · 맨 위 창 1개");
        assert_eq!(tooltip_for(Lang::En, false, 2, 1), "Shookshok · Shortcuts paused · 1 window on top");
        assert_eq!(tooltip_for(Lang::Ko, true, 1, 3), "슉쇽 · 키 1개 겹침 · 맨 위 창 3개");
        assert_eq!(tooltip_for(Lang::En, true, 2, 2), "Shookshok · 2 key conflicts · 2 windows on top");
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
            "plugin.pinMenu.editText",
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
            "plugin.wizard.webviewErrorTitle",
            "plugin.wizard.webviewErrorBody",
            "plugin.window.zoomHud",
            "island.onboarding.openBtn",
            "island.onboarding.exhausted",
            "island.onboarding.exhaustedDetail",
            "island.onboarding.readonlyDetail",
            "island.onboarding.legacyNudge",
            "island.onboarding.legacyNudgeDetail",
            "island.onboarding.autostartDeferred",
            "island.onboarding.autostartDeferredDetail",
            "store.notice.readIoError",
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
            |_wait| {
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
            |_wait| {
                sleeps_ref.fetch_add(1, Ordering::SeqCst);
                async {}
            },
        ))
        .unwrap();
        assert!(res.ok);
        assert_eq!(main_calls.load(Ordering::SeqCst), 3);
        assert_eq!(sleeps.load(Ordering::SeqCst), 2);
        assert_eq!(*completed.lock().unwrap(), vec![Ok(())]);

        // 3. Busy 전체 소진: on_main 8회, 점진 백오프 sleep 7회 후 오류 완료.
        let main_calls = AtomicUsize::new(0);
        let wait_ms = Mutex::new(Vec::<u64>::new());
        let completed = Mutex::new(Vec::<Result<(), String>>::new());
        let main_ref = &main_calls;
        let wait_ref = &wait_ms;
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
            |wait| {
                wait_ref.lock().unwrap().push(wait.as_millis() as u64);
                async {}
            },
        ))
        .unwrap();
        assert!(!res.ok);
        assert_eq!(main_calls.load(Ordering::SeqCst), crate::export::PREPARED_COPY_RETRY_DELAYS_MS.len() + 1);
        assert_eq!(*wait_ms.lock().unwrap(), crate::export::PREPARED_COPY_RETRY_DELAYS_MS);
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
            |_wait| {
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
            |_wait| async {},
        ))
        .unwrap();
        assert!(!res.ok);
        assert_eq!(res.error.as_deref(), Some("superseded"));
        assert_eq!(main_calls.load(Ordering::SeqCst), 1);
        assert_eq!(put_calls.load(Ordering::SeqCst), 0);
        assert_eq!(complete_calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn 판서_클립보드_복사는_5회_연속_점유_뒤_성공하면_복사를_완료한다() {
        use crate::export::{drive_prepared_copy, run_copy_attempt_on_main};
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::Mutex;

        let main_calls = AtomicUsize::new(0);
        let waits = Mutex::new(Vec::<u64>::new());
        let completed = Mutex::new(Vec::<Result<(), String>>::new());
        let main_ref = &main_calls;
        let waits_ref = &waits;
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
                        |_| if n < 5 { Err(adapters::ClipboardPutError::Busy) } else { Ok(()) },
                        |_thumb, outcome| {
                            completed_ref.lock().unwrap().push(outcome);
                            ink_app::DrawExported { ok: true, name: None, error: None }
                        },
                    ))
                }
            },
            |wait| {
                waits_ref.lock().unwrap().push(wait.as_millis() as u64);
                async {}
            },
        ))
        .unwrap();
        assert!(res.ok);
        assert_eq!(main_calls.load(Ordering::SeqCst), 6);
        assert_eq!(*waits.lock().unwrap(), vec![20, 40, 60, 80, 100]);
        assert_eq!(*completed.lock().unwrap(), vec![Ok(())]);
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
    fn 긴_지속시간_섬은_ui_타이머에_여유를_더해_안전_숨김을_잡는다() {
        assert_eq!(island_fallback_duration(None), Duration::from_secs(8));
        assert_eq!(island_fallback_duration(Some(1200)), Duration::from_secs(8));
        assert_eq!(island_fallback_duration(Some(15_000)), Duration::from_secs(19));
    }

    #[test]
    fn 설정창_초기_url에_첫실행과_초기_탭을_함께_싣는다() {
        assert_eq!(settings_webview_url(false, None), "index.html?view=settings");
        assert_eq!(settings_webview_url(true, None), "index.html?view=settings&first=1");
        assert_eq!(settings_webview_url(false, Some("shortcuts")), "index.html?view=settings&tab=shortcuts");
        assert_eq!(
            settings_webview_url(true, Some("shortcuts")),
            "index.html?view=settings&first=1&tab=shortcuts"
        );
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

        // clipboard.excludedApps는 설정 내보내기에서 제외되며, 수동 포함된 JSON도 진단 ZIP에서 가려져야 한다.
        let mut s_excl = Settings::defaults(Platform::Win);
        s_excl
            .set(
                "clipboard.excludedApps",
                &serde_json::json!(["PassVault", "keysafe.exe"]),
            )
            .unwrap();
        let exported_excl = settings::export_file(&s_excl);
        let ser_exported = serde_json::to_string(&exported_excl).unwrap();
        assert!(exported_excl.pointer("/settings/values/clipboard.excludedApps").is_none());
        assert!(!ser_exported.contains("PassVault"));
        assert!(!ser_exported.contains("keysafe.exe"));

        let mut manual_with_excl = exported_excl.clone();
        manual_with_excl["settings"]["values"]["clipboard.excludedApps"] =
            serde_json::json!(["PassVault", "keysafe.exe"]);
        let san_excl = diag::sanitize_settings_for_diag(&manual_with_excl, true);
        let ser_excl = serde_json::to_string(&san_excl).unwrap();
        assert!(!ser_excl.contains("PassVault"));
        assert!(!ser_excl.contains("keysafe.exe"));
        assert_eq!(
            san_excl["settings"]["values"]["clipboard.excludedAppsCount"],
            serde_json::json!(2)
        );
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

    #[test]
    fn 비메인_스레드_surfaces_호출은_블로킹_없이_직전_메인_스냅샷을_반환한다() {
        use ink_app::WindowCatalog;
        use ink_domain::snapshot::{
            RawWindow, SelfDomNode, SelfSemanticRole, SurfaceRecord, SurfaceRole, SurfaceSnapshot,
        };

        struct MainOnlyCatalog {
            owner: std::thread::ThreadId,
        }

        impl WindowCatalog for MainOnlyCatalog {
            fn windows(&self) -> Vec<RawWindow> {
                Vec::new()
            }

            fn surfaces(&self) -> SurfaceSnapshot {
                assert_eq!(
                    std::thread::current().id(),
                    self.owner,
                    "inner surfaces() must never be invoked off main thread"
                );
                SurfaceSnapshot {
                    records: vec![SurfaceRecord {
                        handle: 42,
                        label: "ink-settings".into(),
                        role: SurfaceRole::UserSettings,
                        content_bounds: Some(PhysRect::new(10, 20, 800, 600)),
                        effective_exclude: false,
                        geometry_rev: 1,
                    }],
                }
            }

            fn self_dom(&self, _window: u64, expected_frame: PhysRect) -> Vec<SelfDomNode> {
                assert_eq!(
                    std::thread::current().id(),
                    self.owner,
                    "inner self_dom() must never be invoked off main thread"
                );
                vec![SelfDomNode {
                    rect: expected_frame,
                    role: SelfSemanticRole::WindowRoot,
                    interactive: false,
                    split_axis: None,
                    depth: 1,
                    stable_id: 42,
                }]
            }
        }

        let catalog = std::sync::Arc::new(super::SafeWindowCatalog::new(MainOnlyCatalog {
            owner: std::thread::current().id(),
        }));
        let frame = PhysRect::new(10, 20, 800, 600);

        // 메인 스레드 수집 시 캐시 갱신
        let s_main = catalog.surfaces();
        assert_eq!(s_main.records.len(), 1);
        assert_eq!(s_main.records[0].handle, 42);
        let d_main = catalog.self_dom(42, frame);
        assert_eq!(d_main.len(), 1);

        // 비-메인 스레드에서 호출 시 inner로 진입하지 않고 캐시 스냅샷 즉시 반환
        let cat_bg = catalog.clone();
        let (s_bg, d_bg, d_mismatch) = std::thread::spawn(move || {
            (
                cat_bg.surfaces(),
                cat_bg.self_dom(42, PhysRect::new(10, 20, 802, 600)),
                cat_bg.self_dom(42, PhysRect::new(10, 20, 400, 300)),
            )
        })
        .join()
        .unwrap();
        assert_eq!(s_bg, s_main);
        assert_eq!(d_bg.len(), 1);
        assert!(d_mismatch.is_empty());
    }
}
