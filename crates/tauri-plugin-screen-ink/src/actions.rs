use crate::commands::diagnostics::{ACTION_DIAG_OPEN_FOLDER, LAST_DIAG_ZIP};
use crate::commands::draw::{ACTION_PDF_OPEN, LAST_PDF};
use crate::export::{
    export_settings, on_main_thread, open_file, open_folder, open_saved_target, output_folder,
    pick_output_folder, pick_quick_folder, quick_output_folder, reveal_path, save_last_as,
};
use crate::island::{
    hide_capture_toast_at, hide_island_at, resolve_island_hidden_cas, CaptureToastState, IslandGen,
};
use crate::settings_window::{
    capture_and_flush_settings, is_wizard_visually_present, open_settings, open_settings_tab,
    open_settings_with, open_wizard_window, record_onboarding_stage, SettingsTracker,
    WizardOrigin, WizardRuntimeState,
};
#[cfg(windows)]
use crate::tray::TrayPinTarget;
use crate::windows::hide_popover;
use crate::{adapters, timer, tr_for, trf_for, update, Ink, POPOVER, SETTINGS, WIZARD};
#[cfg(target_os = "macos")]
use crate::EVT_STATE;
use ink_app::{HotkeyOutcome, IslandEvent, IslandKind};
use ink_domain::shortcuts::catalog;
use ink_domain::snapshot::CaptureKind;
use serde_json::Value;
use std::sync::atomic::Ordering;
#[cfg(windows)]
use std::sync::Mutex;
use std::time::{Duration, Instant};
#[cfg(target_os = "macos")]
use tauri::Emitter;
use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_global_shortcut::GlobalShortcutExt;

/// 서비스 잠금 밖에서 녹화 워커 완료 알림(상태·트레이·녹화 프레임·섬)을 발행한다.
pub(crate) fn emit_record_effects<R: Runtime>(
    app: &AppHandle<R>,
    effects: ink_app::record::DeferredRecordEffects,
    snapshot: Option<ink_app::InkState>,
) {
    if let Some(notifier) = app.try_state::<std::sync::Arc<crate::notifier::TauriNotifier<R>>>() {
        use ink_app::Notifier;
        if let Some(ref st) = snapshot {
            notifier.state(st);
        }
        if let Some(rect) = effects.record_frame {
            notifier.record_frame(rect);
        }
        for ev in &effects.islands {
            notifier.island(ev);
        }
    }
}

/// 비동기 녹화 워커가 끝나면 메인 스레드에서 상태를 반영하고 알림은 잠금 밖에서 발행한다.
fn spawn_record_poll<R: Runtime>(app: &AppHandle<R>, waiter: Option<ink_app::record::RecordWaiter>) {
    let Some(waiter) = waiter else { return };
    let h = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = tauri::async_runtime::spawn_blocking(move || waiter.wait_timeout(Duration::from_secs(30))).await;
        let app_main = h.clone();
        let _ = h.run_on_main_thread(move || {
            let (effects, snapshot) = {
                let Some(ink) = app_main.try_state::<Ink>() else { return };
                let mut s = ink.lock();
                let effects = s.poll_record_worker_effects();
                let snapshot = effects.as_ref().filter(|e| e.emit_state).map(|_| s.state());
                (effects, snapshot)
            };
            if let Some(effects) = effects {
                emit_record_effects(&app_main, effects, snapshot);
            }
        });
    });
}

/// 종료·재시작 시 단계별 시간 예산. 녹화 마무리가 길어져도 설정 flush 시간을 남긴다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ShutdownBudget {
    pub(crate) total: Duration,
    pub(crate) record_wait: Duration,
    pub(crate) store_flush: Duration,
}

impl Default for ShutdownBudget {
    fn default() -> Self {
        Self {
            total: Duration::from_secs(5),
            record_wait: Duration::from_millis(3_000),
            store_flush: Duration::from_millis(1_500),
        }
    }
}

impl ShutdownBudget {
    /// 사용자 종료·재시작 시 macOS 작성기 마무리(최대 15초) + 스트림 정지(3초)까지 실제로 기다리는 예산.
    pub(crate) fn user_shutdown() -> Self {
        Self {
            total: Duration::from_secs(21),
            record_wait: Duration::from_secs(18),
            store_flush: Duration::from_millis(1_500),
        }
    }
}

/// 종료 중 메인 스레드 녹화 상태 확인 결과.
#[derive(Clone)]
pub(crate) enum RecordShutdownPoll {
    /// 활성 녹화·마무리·대기 작업이 모두 끝났다.
    Completed,
    /// 아직 진행 중인 워커 작업이 있어 대기 핸들로 이어서 기다려야 한다.
    Pending(ink_app::record::RecordWaiter),
    /// 메인 스레드가 응답 제한 시간 안에 답하지 못했다(완료로 간주하지 않는다).
    MainThreadTimedOut,
    /// 메인 스레드 디스패치나 채널이 끊어져 확인에 실패했다.
    Failed,
}

/// 종료 중 녹화 마무리 대기 결과.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RecordShutdownOutcome {
    Completed,
    TimedOut,
    PollFailed,
}

pub(crate) fn should_proceed_user_exit(outcome: RecordShutdownOutcome) -> bool {
    outcome == RecordShutdownOutcome::Completed
}

static SHUTDOWN_DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static SHUTDOWN_IN_PROGRESS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn drive_record_shutdown_wait(
    mut waiter: Option<ink_app::record::RecordWaiter>,
    max_wait: Duration,
    mut poll_next: impl FnMut(Duration) -> RecordShutdownPoll,
) -> RecordShutdownOutcome {
    let deadline = Instant::now() + max_wait;
    let mut polled_once = false;
    loop {
        if let Some(w) = waiter.take() {
            let Some(rem) = deadline.checked_duration_since(Instant::now()) else {
                log::warn!("shutdown record finalize timed out; leftover recovery will handle it on next launch");
                return RecordShutdownOutcome::TimedOut;
            };
            if rem.is_zero() || !w.wait_timeout(rem) {
                log::warn!("shutdown record finalize timed out; leftover recovery will handle it on next launch");
                return RecordShutdownOutcome::TimedOut;
            }
        }
        let rem = match deadline.checked_duration_since(Instant::now()) {
            Some(r) if !r.is_zero() => r,
            _ if !polled_once => Duration::from_millis(1),
            _ => {
                log::warn!("shutdown record finalize timed out while waiting for main thread");
                return RecordShutdownOutcome::TimedOut;
            }
        };
        polled_once = true;
        match poll_next(rem) {
            RecordShutdownPoll::Completed => return RecordShutdownOutcome::Completed,
            RecordShutdownPoll::Pending(next) => {
                waiter = Some(next);
            }
            RecordShutdownPoll::MainThreadTimedOut => {
                let Some(left) = deadline.checked_duration_since(Instant::now()) else {
                    log::warn!("shutdown record finalize timed out while waiting for main thread");
                    return RecordShutdownOutcome::TimedOut;
                };
                if left.is_zero() {
                    log::warn!("shutdown record finalize timed out while waiting for main thread");
                    return RecordShutdownOutcome::TimedOut;
                }
                std::thread::sleep(left.min(Duration::from_millis(10)));
            }
            RecordShutdownPoll::Failed => {
                log::warn!("shutdown record finalize poll failed");
                return RecordShutdownOutcome::PollFailed;
            }
        }
    }
}

/// 종료·재시작 요청이 겹쳐도 녹화 마무리를 기다리는 시간은 한 번으로 제한한다.
pub(crate) fn finish_shutdown<R: Runtime>(app: &AppHandle<R>, restart: bool) {
    if SHUTDOWN_DONE.load(Ordering::Acquire) {
        return;
    }
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let budget = ShutdownBudget::default();
        let (done, wait) = std::sync::mpsc::channel::<()>();
        let h = app.clone();
        let _ = std::thread::Builder::new().name("shookshok-exit-timeout".into()).spawn(move || {
            if matches!(wait.recv_timeout(budget.total), Err(std::sync::mpsc::RecvTimeoutError::Timeout)) {
                log::warn!("종료 정리 제한 시간 초과");
                if restart { tauri::process::restart(&h.env()); }
                std::process::exit(0);
            }
        });
        let waiter = app.try_state::<Ink>().and_then(|ink| ink.lock().begin_shutdown());
        // 녹화 마무리를 기다리는 동안 설정 저장 워커도 병렬로 먼저 플러시한다.
        capture_and_flush_settings(app);
        let outcome = drive_record_shutdown_wait(waiter, budget.record_wait, |_| {
            let Some(ink) = app.try_state::<Ink>() else {
                return RecordShutdownPoll::Failed;
            };
            let mut s = ink.lock();
            while s.poll_record_worker() {}
            if let Some(next) = s.record_waiter() {
                RecordShutdownPoll::Pending(next)
            } else if s.recording_busy() || s.has_pending_record_work() || s.has_ready_record_work() {
                RecordShutdownPoll::MainThreadTimedOut
            } else {
                RecordShutdownPoll::Completed
            }
        });
        if outcome != RecordShutdownOutcome::Completed {
            log::warn!("forced shutdown proceeded before recording finalize completed ({outcome:?})");
        }
        if let Some(ink) = app.try_state::<Ink>() {
            ink.lock().complete_shutdown();
        }
        let _ = app.global_shortcut().unregister_all();
        capture_and_flush_settings(app);
        // 지금까지의 쓰기를 제한 시간 안에 디스크에 반영한다. 워커는 아직 멈추지 않는다 — 자동 실행 마무리·업데이트 종료 처리가
        // 뒤따라 기록을 남길 수 있다. 워커 합류는 마지막 종료 사건(`RunEvent::Exit`)에서 한다.
        if let Some(store) = app.try_state::<ink_store::StoreHandle>() {
            if !(store.flush_timeout(budget.store_flush) && !store.has_unsaved()) {
                log::warn!("settings flush before exit incomplete");
            }
        }
        SHUTDOWN_DONE.store(true, Ordering::Release);
        drop(done);
    });
}

/// 앱이 직접 요청한 종료·재시작은 이벤트 루프를 살려 녹화 마무리가 실제로 끝난 뒤 종료한다.
/// 마무리 확인 상한을 넘기면 강제 종료하지 않고 안내를 띄워 사용자가 저장 완료 뒤 다시 종료할 수 있게 한다.
fn request_shutdown<R: Runtime>(app: &AppHandle<R>, restart: bool) {
    if SHUTDOWN_DONE.load(Ordering::Acquire) {
        return;
    }
    if SHUTDOWN_IN_PROGRESS
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }
    let budget = ShutdownBudget::user_shutdown();
    let (waiter, finalizing_notice) = app.try_state::<Ink>().map_or((None, None), |ink| {
        let mut s = ink.lock();
        let was_busy = s.recording_busy();
        let waiter = s.begin_shutdown();
        let notice = (was_busy || waiter.is_some()).then(|| {
            let lang = s.lang();
            IslandEvent::new(IslandKind::Info, tr_for(lang, "island.record.finalizing"))
                .duration_ms(budget.record_wait.as_millis() as u32)
        });
        (waiter, notice)
    });
    if let Some(ev) = finalizing_notice {
        if let Some(notifier) = app.try_state::<std::sync::Arc<crate::notifier::TauriNotifier<R>>>() {
            use ink_app::Notifier;
            notifier.island(&ev);
        }
    }
    capture_and_flush_settings(app);

    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut inflight_rx: Option<std::sync::mpsc::Receiver<RecordShutdownPoll>> = None;
        let outcome = drive_record_shutdown_wait(waiter, budget.record_wait, |rem| {
            let rx = match inflight_rx.take() {
                Some(rx) => rx,
                None => {
                    let (tx, rx) = std::sync::mpsc::sync_channel(1);
                    let h_main = handle.clone();
                    if handle
                        .run_on_main_thread(move || {
                            let mut pending_emits = Vec::new();
                            let poll = match h_main.try_state::<Ink>() {
                                Some(ink) => {
                                    let mut s = ink.lock();
                                    while let Some(effects) = s.poll_record_worker_effects() {
                                        let snapshot = effects.emit_state.then(|| s.state());
                                        pending_emits.push((effects, snapshot));
                                    }
                                    if let Some(next) = s.record_waiter() {
                                        RecordShutdownPoll::Pending(next)
                                    } else if s.recording_busy()
                                        || s.has_pending_record_work()
                                        || s.has_ready_record_work()
                                    {
                                        RecordShutdownPoll::MainThreadTimedOut
                                    } else {
                                        RecordShutdownPoll::Completed
                                    }
                                }
                                None => RecordShutdownPoll::Failed,
                            };
                            for (effects, snapshot) in pending_emits {
                                emit_record_effects(&h_main, effects, snapshot);
                            }
                            let _ = tx.send(poll);
                        })
                        .is_err()
                    {
                        return RecordShutdownPoll::Failed;
                    }
                    rx
                }
            };
            let wait_for = rem.min(Duration::from_secs(2));
            match rx.recv_timeout(wait_for) {
                Ok(poll) => poll,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    inflight_rx = Some(rx);
                    RecordShutdownPoll::MainThreadTimedOut
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => RecordShutdownPoll::Failed,
            }
        });

        if !should_proceed_user_exit(outcome) {
            log::warn!("user shutdown postponed because recording finalize did not complete ({outcome:?})");
            let (tx, rx) = std::sync::mpsc::sync_channel(1);
            let h_cancel = handle.clone();
            if handle
                .run_on_main_thread(move || {
                    let notice = h_cancel.try_state::<Ink>().map(|ink| {
                        let mut s = ink.lock();
                        s.cancel_shutdown();
                        let lang = s.lang();
                        IslandEvent::new(IslandKind::Problem, tr_for(lang, "island.record.shutdownDelayed"))
                            .detail(tr_for(lang, "island.record.shutdownDelayedDetail"))
                    });
                    if let Some(ev) = notice {
                        if let Some(notifier) = h_cancel.try_state::<std::sync::Arc<crate::notifier::TauriNotifier<R>>>() {
                            use ink_app::Notifier;
                            notifier.island(&ev);
                        }
                    }
                    let _ = tx.send(());
                })
                .is_ok()
            {
                let _ = rx.recv_timeout(Duration::from_secs(2));
            }
            SHUTDOWN_IN_PROGRESS.store(false, Ordering::Release);
            return;
        }

        let (done_tx, done_rx) = std::sync::mpsc::sync_channel(1);
        let h_complete = handle.clone();
        if handle
            .run_on_main_thread(move || {
                if let Some(ink) = h_complete.try_state::<Ink>() {
                    ink.lock().complete_shutdown();
                }
                let _ = h_complete.global_shortcut().unregister_all();
                capture_and_flush_settings(&h_complete);
                let _ = done_tx.send(());
            })
            .is_ok()
        {
            let _ = done_rx.recv_timeout(Duration::from_secs(2));
        }
        if let Some(store) = handle.try_state::<ink_store::StoreHandle>() {
            if !(store.flush_timeout(budget.store_flush) && !store.has_unsaved()) {
                log::warn!("settings flush before user exit incomplete");
            }
        }
        crate::setup::drain_autostart(&handle);
        SHUTDOWN_DONE.store(true, Ordering::Release);
        SHUTDOWN_IN_PROGRESS.store(false, Ordering::Release);
        if restart {
            crate::clipboard_vault::mark_relaunch_handoff(&handle);
            handle.request_restart();
        } else {
            crate::clipboard_vault::on_exit(&handle);
            handle.exit(0);
        }
    });
}

/// 다시 시작(화면 기록 권한 반영, M10)
pub(crate) const ACTION_RELAUNCH: &str = "app.relaunch";
/// 권한을 켜러 간 사용자를 기다리는 시간(손쉬운 사용 1초 확인·안내 섬)
#[cfg(target_os = "macos")]
pub(crate) const PERMISSION_WAIT: Duration = Duration::from_secs(120);

/// 결과 섬 [판서로](3e-handoff) 동작 이름 — `InkClient.run('capture.toDraw')`.
pub(crate) const ACTION_TO_DRAW: &str = "capture.toDraw";

/// [판서로]가 쥔 정지 프레임(모니터 한 장, 4K ≈ 33 MB)을 30초 뒤에 놓는다(B §5, M3 대기 메모리).
/// 서비스 잠금을 쥔 채 불린다 — 여기서는 비동기 태스크만 예약하고, 놓기는 그 뒤 메인 스레드에서(새 결과면 서비스가 나이로 거른다).
pub(crate) fn release_capture_frame_later<R: Runtime>(app: &AppHandle<R>) {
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
pub(crate) fn release_discarded_capture_later<R: Runtime>(app: &AppHandle<R>) {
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
pub(crate) fn not_ready<R: Runtime>(app: &AppHandle<R>, slot_or_action: &str) {
    let ink = app.state::<Ink>();
    let s = ink.lock();
    let lang = s.lang();
    let label = catalog().slot_label(slot_or_action, lang).unwrap_or_else(|| slot_or_action.to_string());
    s.island(IslandEvent::new(IslandKind::Info, tr_for(lang, "plugin.notReady")).detail(label));
}

pub(crate) fn on_hotkey<R: Runtime>(app: &AppHandle<R>, slot: &str, pressed: Instant) {
    log::debug!("hotkey {slot}");
    let (outcome, waiter) = {
        let ink = app.state::<Ink>();
        let mut s = ink.lock();
        let outcome = s.on_hotkey_at(slot, pressed);
        let waiter = s.record_waiter();
        (outcome, waiter)
    };
    spawn_record_poll(app, waiter);
    match outcome {
        HotkeyOutcome::Start(slot) => not_ready(app, &slot),
        HotkeyOutcome::Timer => timer::open_or_focus(app),
        HotkeyOutcome::ClipboardVault => crate::clipboard_vault::toggle_window(app),
        HotkeyOutcome::PinFromClipboard(ticket) => app.state::<adapters::ClipboardWorker>().enqueue(ticket),
        HotkeyOutcome::Captured | HotkeyOutcome::Zoom | HotkeyOutcome::Topmost | HotkeyOutcome::Pin | HotkeyOutcome::Toggled(_) | HotkeyOutcome::Ignored | HotkeyOutcome::Draw => {}
    }
}

/// 트레이 팝오버가 실제로 보이고 있었으면 숨긴 뒤 Windows DWM 합성 정착을 기다려 닫히는 잔상을 막는다.
async fn hide_popover_and_settle_if_visible<R: Runtime>(app: &AppHandle<R>) {
    let was_visible = on_main_thread(app, crate::windows::hide_popover).await.unwrap_or(false);
    #[cfg(windows)]
    if was_visible {
        let _ = tokio::time::timeout(
            Duration::from_millis(60),
            tauri::async_runtime::spawn_blocking(ink_platform_windows::events::settle_window_hide_for_capture),
        )
        .await;
    }
    #[cfg(not(windows))]
    let _ = was_visible;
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
pub async fn run<R: Runtime>(
    app: AppHandle<R>,
    action: String,
    id: Option<u64>,
    offer_id: Option<String>,
    request_id: Option<String>,
) -> Result<(), String> {
    let hide = |label: &str| {
        if label == POPOVER {
            let h = app.clone();
            let _ = app.run_on_main_thread(move || {
                let _ = hide_popover(&h);
            });
        } else if let Some(w) = app.get_webview_window(label) {
            let _ = w.hide();
        }
    };
    match action.as_str() {
        "settings.open" | "snipaste.howto" => open_settings(&app),
        ink_app::ACTION_SETTINGS_OPEN_SHORTCUTS => open_settings_tab(&app, "shortcuts"),
        ink_app::ACTION_WINDOW_NOTICE_SWITCH => {
            let target = on_main_thread(&app, |h| {
                let ink = h.state::<Ink>();
                let mut s = ink.lock();
                if s.settings().shortcut("window") != "F2" {
                    s.mark_window_key_notice_switched_if_needed();
                    s.emit_state();
                    return None;
                }
                let rec = catalog().default_combo("window", ink_domain::shortcuts::Platform::Win);
                (s.platform() == ink_domain::shortcuts::Platform::Win && rec != "F2").then_some(rec)
            })
            .await?;
            if let Some(combo) = target {
                let res = crate::commands::settings::set_shortcut_async(&app, "window".to_string(), combo).await?;
                if !res.ok {
                    on_main_thread(&app, move |h| {
                        h.state::<Ink>().lock().notify_window_key_notice_switch_failed(&res);
                    })
                    .await?;
                }
            }
        }
        ink_app::ACTION_WINDOW_NOTICE_KEEP => {
            let (tx, rx) = tauri::async_runtime::channel(1);
            let step = on_main_thread(&app, move |h| {
                h.state::<Ink>().lock().begin_update_record_with_ack(
                    ink_app::UpdateRecord::WindowKeyNotice("kept"),
                    Box::new(move |res| {
                        let _ = tx.try_send(res);
                    }),
                )
            })
            .await??;
            match step {
                ink_app::UpdateRecordStep::Done => {
                    on_main_thread(&app, |h| {
                        h.state::<Ink>().lock().notify_window_key_notice_kept();
                    })
                    .await?;
                }
                ink_app::UpdateRecordStep::Pending(pending) => {
                    let write_res = crate::commands::settings::wait_store_ack(rx).await;
                    on_main_thread(&app, move |h| {
                        let ink = h.state::<Ink>();
                        let mut s = ink.lock();
                        if s.finish_update_record(pending, write_res).is_ok() {
                            s.notify_window_key_notice_kept();
                        } else {
                            s.save_error_island();
                            s.emit_state();
                        }
                    })
                    .await?;
                }
            }
        }
        ink_app::ACTION_DEFAULTS_NOTICE_SWITCH => {
            let (tx, rx) = tauri::async_runtime::channel(1);
            let step = on_main_thread(&app, move |h| {
                h.state::<Ink>().lock().begin_defaults_notice_switch_with_ack(Box::new(move |res| {
                    let _ = tx.try_send(res);
                }))
            })
            .await?;
            if let ink_app::ResetShortcutGroupStep::Pending(pending) = step {
                let write_res = crate::commands::settings::wait_store_ack(rx).await;
                on_main_thread(&app, move |h| {
                    let _ = h.state::<Ink>().lock().finish_reset_shortcut_group(pending, write_res);
                })
                .await?;
            }
        }
        ink_app::ACTION_DEFAULTS_NOTICE_KEEP => {
            let (tx, rx) = tauri::async_runtime::channel(1);
            let step = on_main_thread(&app, move |h| {
                h.state::<Ink>().lock().begin_update_record_with_ack(
                    ink_app::UpdateRecord::DefaultsNotice("kept"),
                    Box::new(move |res| {
                        let _ = tx.try_send(res);
                    }),
                )
            })
            .await??;
            match step {
                ink_app::UpdateRecordStep::Done => {
                    on_main_thread(&app, |h| {
                        h.state::<Ink>().lock().notify_defaults_notice_kept();
                    })
                    .await?;
                }
                ink_app::UpdateRecordStep::Pending(pending) => {
                    let write_res = crate::commands::settings::wait_store_ack(rx).await;
                    on_main_thread(&app, move |h| {
                        let ink = h.state::<Ink>();
                        let mut s = ink.lock();
                        if s.finish_update_record(pending, write_res).is_ok() {
                            s.notify_defaults_notice_kept();
                        } else {
                            s.save_error_island();
                            s.emit_state();
                        }
                    })
                    .await?;
                }
            }
        }
        "wizard.open" | "firstRun.open" => {
            let step = id.unwrap_or(0).min(5) as u8;
            open_wizard_window(&app, step, WizardOrigin::User);
        }
        "wizard.rendered" => {
            let h_release = app.clone();
            let _ = app.run_on_main_thread(move || {
                if let Some(gate) = h_release.try_state::<crate::overlay::OverlayPrewarmGate>() {
                    gate.release(&h_release);
                }
            });
            let rendered = {
                let ink = app.state::<Ink>();
                let mut svc = ink.lock();
                let rendered = app.state::<WizardRuntimeState>().mark_rendered();
                if rendered.is_some() {
                    svc.wizard_rendered();
                }
                rendered
            };
            if let Some((session_gen, elapsed_ms)) = rendered {
                log::info!("wizard_ack stage=rendered elapsed_ms={elapsed_ms}");
                record_onboarding_stage(&app, "rendered");
                let handle = app.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(Duration::from_secs(3)).await;
                    let h = handle.clone();
                    let _ = handle.run_on_main_thread(move || {
                        if !is_wizard_visually_present(&h) {
                            return;
                        }
                        if let Some(seen_elapsed) = h
                            .try_state::<WizardRuntimeState>()
                            .and_then(|rt| rt.mark_seen_if_gen(session_gen))
                        {
                            if let Some(ink) = h.try_state::<Ink>() {
                                let _ = ink.lock().commit_wizard_seen();
                            }
                            log::info!("wizard_ack stage=seen elapsed_ms={seen_elapsed}");
                            record_onboarding_stage(&h, "seen");
                        }
                    });
                });
            }
        }
        "wizard.step" => {
            if let Some(step) = id {
                let handle = app.clone();
                app.run_on_main_thread(move || {
                    let rt = handle.state::<WizardRuntimeState>();
                    if rt.is_replay() {
                        return;
                    }
                    handle.state::<Ink>().lock().set_wizard_step(step.min(5) as u8);
                    if let (true, seen_elapsed) = rt.mark_interacted() {
                        log::info!("wizard_ack stage=seen elapsed_ms={seen_elapsed}");
                        record_onboarding_stage(&handle, "seen");
                    }
                })
                .map_err(|e| e.to_string())?;
            }
        }
        "wizard.complete" => {
            let handle = app.clone();
            app.run_on_main_thread(move || {
                let is_replay = handle.state::<WizardRuntimeState>().is_replay();
                if let Some(ink) = handle.try_state::<Ink>() {
                    let mut svc = ink.lock();
                    svc.end_shortcut_capture();
                    if !is_replay {
                        svc.complete_wizard();
                    }
                }
                if !is_replay {
                    if let Some((true, elapsed)) = handle
                        .try_state::<WizardRuntimeState>()
                        .map(|rt| rt.mark_ended())
                    {
                        log::info!("wizard_ack stage=completed elapsed_ms={elapsed}");
                        record_onboarding_stage(&handle, "completed");
                    }
                }
                if let Some(gate) = handle.try_state::<crate::overlay::OverlayPrewarmGate>() {
                    gate.release(&handle);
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
                let is_replay = handle.state::<WizardRuntimeState>().is_replay();
                if let Some(ink) = handle.try_state::<Ink>() {
                    let mut svc = ink.lock();
                    svc.end_shortcut_capture();
                    if !is_replay {
                        svc.dismiss_wizard();
                    }
                }
                if !is_replay {
                    if let Some((true, elapsed)) = handle
                        .try_state::<WizardRuntimeState>()
                        .map(|rt| rt.mark_ended())
                    {
                        log::info!("wizard_ack stage=dismissed elapsed_ms={elapsed}");
                        record_onboarding_stage(&handle, "dismissed");
                    }
                }
                if let Some(gate) = handle.try_state::<crate::overlay::OverlayPrewarmGate>() {
                    gate.release(&handle);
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
                let is_replay = handle.state::<WizardRuntimeState>().is_replay();
                if let Some(ink) = handle.try_state::<Ink>() {
                    let mut svc = ink.lock();
                    svc.end_shortcut_capture();
                    if !is_replay {
                        svc.dismiss_wizard();
                    }
                }
                if !is_replay {
                    if let Some((true, elapsed)) = handle
                        .try_state::<WizardRuntimeState>()
                        .map(|rt| rt.mark_ended())
                    {
                        log::info!("wizard_ack stage=dismissed elapsed_ms={elapsed}");
                        record_onboarding_stage(&handle, "dismissed");
                    }
                }
                if let Some(gate) = handle.try_state::<crate::overlay::OverlayPrewarmGate>() {
                    gate.release(&handle);
                }
                update::set_shortcut_capture(&handle, false);
                update::set_onboarding_open(&handle, false);
                if let Some(w) = handle.get_webview_window(WIZARD) {
                    let _ = w.close();
                }
                open_settings(&handle);
            });
        }
        // MSIX판 바탕화면 바로가기 스위치(id 1 = 만들기, 0 = 지우기). 셸 호출은 작업 스레드에서 한다.
        "desktopShortcut.set" => crate::desktop_shortcut::set(&app, id.unwrap_or(0) != 0),
        // 기존 사용자 자동 생성 안내의 [지우기].
        "desktopShortcut.remove" => crate::desktop_shortcut::set(&app, false),
        "wizard.relaunchForPerm" => {
            let step = id.unwrap_or(5).min(5) as u8;
            let handle = app.clone();
            app.run_on_main_thread(move || {
                if let Some(rt) = handle.try_state::<WizardRuntimeState>() {
                    let _ = rt.mark_ended();
                }
                if let Some(ink) = handle.try_state::<Ink>() {
                    ink.lock().mark_wizard_resume_once(step);
                }
                request_shutdown(&handle, true);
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
        "vault.toggle" => {
            hide(POPOVER);
            let h = app.clone();
            app.run_on_main_thread(move || {
                crate::clipboard_vault::toggle_window(&h);
            })
            .map_err(|e| e.to_string())?;
        }
        #[cfg(windows)]
        "island.ready" => {
            let handle = app.clone();
            app.run_on_main_thread(move || handle.state::<Ink>().lock().announce_topmost_cleanup()).map_err(|e| e.to_string())?;
        }
        #[cfg(windows)]
        "pin.toggle" | "pin.releaseAll" => {
            let handle = app.clone();
            app.run_on_main_thread(move || {
                hide_popover(&handle);
                if action == "pin.releaseAll" {
                    handle.state::<Ink>().lock().unpin_all(true);
                } else {
                    // `windows.rs`·`setup.rs`와 동일하게 `Ink::lock()` 바깥에서 `TrayPinTarget`을 먼저 꺼내 중첩 잠금을 없앤다.
                    let target = handle
                        .state::<Mutex<TrayPinTarget>>()
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .opened
                        .take();
                    handle.state::<Ink>().lock().toggle_tray_target(target);
                }
            })
            .map_err(|e| e.to_string())?;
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
        "folder.openSaved" => {
            hide(POPOVER);
            let saved = on_main_thread(&app, |h| h.state::<Ink>().lock().last_saved_island_path()).await?;
            let fallback = output_folder(&app);
            open_saved_target(saved.as_deref().map(std::path::Path::new), fallback.as_deref());
        }
        "folder.openQuick" => {
            hide(POPOVER);
            if let Some(p) = quick_output_folder(&app) {
                open_folder(&p);
            }
        }
        "folder.pickQuick" => pick_quick_folder(&app).await?,
        "folder.resetQuick" => {
            let _ = crate::commands::settings::update_setting_async(&app, "capture.quickFolder".into(), Value::String(String::new())).await;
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
        update::ACTION_OPEN_STORE => update::open_store(&app)?,
        ACTION_PDF_OPEN => {
            let last_pdf = LAST_PDF.lock().unwrap_or_else(|e| e.into_inner()).clone();
            if let Some(p) = last_pdf {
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
            // 파일을 열기 전에 밀린 쓰기를 반영한다 — 서비스 잠금 밖에서 기다린다.
            if let Some(store) = app.try_state::<ink_store::StoreHandle>() {
                let store = store.inner().clone();
                let _ = tauri::async_runtime::spawn_blocking(move || store.flush_bounded()).await;
            }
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
            let fallback = output_folder(&app);
            open_saved_target(saved_path.as_deref().map(std::path::Path::new), fallback.as_deref());
        }
        "capture.copyHex" => {
            let h = app.clone();
            app.run_on_main_thread(move || h.state::<Ink>().lock().copy_last_hex()).map_err(|e| e.to_string())?;
        }
        // 결과 섬 [판서로]: 방금 고른 범위를 확대한 채 그 모니터 판서로(정지 프레임 재사용, ≤ 150 ms)
        ACTION_TO_DRAW => {
            hide_popover_and_settle_if_visible(&app).await;
            let pressed = Instant::now();
            let h = app.clone();
            app.run_on_main_thread(move || h.state::<Ink>().lock().capture_to_draw_at(pressed)).map_err(|e| e.to_string())?;
        }
        "app.quit" => {
            on_main_thread(&app, |h| {
                request_shutdown(h, false);
            }).await?;
        }
        "undo" => {
            let _ = crate::commands::settings::undo_async(&app).await;
        }
        "capture.region" | "capture.fixed" | "capture.freehand" | "capture.scroll" => {
            let kind = CaptureKind::from_slot(&action["capture.".len()..]).expect("capture selection action");
            hide_popover_and_settle_if_visible(&app).await;
            let h = app.clone();
            app.run_on_main_thread(move || h.state::<Ink>().lock().start_capture(kind)).map_err(|e| e.to_string())?;
        }
        "capture.repeat" => {
            hide_popover_and_settle_if_visible(&app).await;
            let h = app.clone();
            app.run_on_main_thread(move || {
                let fallback = take_tray_fallback_window(&h);
                h.state::<Ink>().lock().repeat_capture(fallback);
            }).map_err(|e| e.to_string())?;
        }
        "capture.desktop" | "capture.pickWindow" | "capture.last" => {
            let slot = action["capture.".len()..].to_owned();
            hide_popover_and_settle_if_visible(&app).await;
            let h = app.clone();
            app.run_on_main_thread(move || {
                h.state::<Ink>().lock().start_quick(&slot);
            }).map_err(|e| e.to_string())?;
        }
        "capture.delay" => {
            hide(POPOVER);
            let h = app.clone();
            app.run_on_main_thread(move || {
                h.state::<Ink>().lock().start_quick("delay");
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
            hide_popover_and_settle_if_visible(&app).await;
            let h = app.clone();
            app.run_on_main_thread(move || {
                let fallback = take_tray_fallback_window(&h);
                h.state::<Ink>().lock().trigger_quick_capture(fallback);
            })
            .map_err(|e| e.to_string())?;
        }
        "capture.active" => {
            hide_popover_and_settle_if_visible(&app).await;
            let h = app.clone();
            app.run_on_main_thread(move || {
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
            hide_popover_and_settle_if_visible(&app).await;
            let h = app.clone();
            app.run_on_main_thread(move || h.state::<Ink>().lock().start_draw(kind)).map_err(|e| e.to_string())?;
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
            if action == "record.toggle" {
                hide_popover_and_settle_if_visible(&app).await;
            } else {
                hide(POPOVER);
            }
            let h = app.clone();
            let action = action.clone();
            app.run_on_main_thread(move || {
                let waiter = {
                    let ink = h.state::<Ink>();
                    let mut s = ink.lock();
                    match action.as_str() {
                        "record.toggle" => s.toggle_record(),
                        "record.stop" => s.stop_recording(),
                        "record.discard" => s.discard_recording(),
                        "record.recoverSave" => s.recover_leftovers(true),
                        _ => s.recover_leftovers(false),
                    }
                    s.record_waiter()
                };
                spawn_record_poll(&h, waiter);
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
            hide_popover_and_settle_if_visible(&app).await;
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
        // 읽기는 탐지 일꾼이 잠금 밖에서 한다(OS 권한 서비스가 멈춰도 UI는 멈추지 않는다).
        ink_app::ACTION_PERM_REFRESH => {
            if let Some(env_probe) = app.try_state::<crate::env_probe::EnvProbeWorker>() {
                env_probe.request(ink_app::EnvRefresh::Permissions);
            }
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
            // 아직 묻지 않았으면 macOS 허용 창, 이미 정해졌으면(꺼짐) 시스템 설정 › 마이크 칸(잠금 밖 조회)
            let h = app.clone();
            tauri::async_runtime::spawn(async move {
                let status = tauri::async_runtime::spawn_blocking(|| {
                    if !ink_platform_macos::recorder::mic_supported() {
                        return ink_app::MicStatus::Unsupported;
                    }
                    let access = ink_platform_macos::permissions::microphone();
                    if access == ink_app::MicAccess::NotDetermined {
                        ink_platform_macos::permissions::request_microphone();
                        ink_app::MicStatus::NotDetermined
                    } else {
                        ink_platform_macos::permissions::open_microphone_settings();
                        match access {
                            ink_app::MicAccess::Granted => ink_app::MicStatus::Granted,
                            ink_app::MicAccess::NotDetermined => ink_app::MicStatus::NotDetermined,
                            ink_app::MicAccess::Denied => ink_app::MicStatus::Denied,
                        }
                    }
                })
                .await
                .unwrap_or(ink_app::MicStatus::Denied);
                let app_main = h.clone();
                let _ = h.run_on_main_thread(move || {
                    if let Some(ink) = app_main.try_state::<Ink>() {
                        ink.lock().apply_microphone_status(status);
                    }
                });
            });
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
        ACTION_RELAUNCH => on_main_thread(&app, |h| {
            request_shutdown(h, true);
        }).await?,
        other => {
            hide(POPOVER);
            let h = app.clone();
            let other = other.to_string();
            app.run_on_main_thread(move || not_ready(&h, &other)).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 종료_예산은_녹화_대기_상한을_줄여_설정_flush_시간을_보장한다() {
        let b = ShutdownBudget::default();
        assert!(b.record_wait <= Duration::from_millis(3_000));
        assert!(b.store_flush >= Duration::from_millis(1_500));
        assert!(b.record_wait + b.store_flush <= b.total);
    }

    #[test]
    fn 사용자_종료는_녹화_마무리_완료까지_기다리고_진행_안내를_보낸다() {
        use ink_domain::geometry::PhysRect;
        use ink_domain::recording::{RecPhase, RecTarget};
        use ink_domain::shortcuts::Platform;
        use ink_platform_fake::FakeWorld;

        let u = ShutdownBudget::user_shutdown();
        assert!(u.record_wait >= Duration::from_secs(15), "macOS 작성기 최대 대기와 같거나 커야 한다");
        assert!(u.record_wait + u.store_flush <= u.total);
        assert!(!tr_for(ink_domain::i18n::Lang::Ko, "island.record.finalizing").is_empty());
        assert!(!tr_for(ink_domain::i18n::Lang::En, "island.record.finalizing").is_empty());

        // Starting 중 Start 완료 직후 사용자 종료 시 Started → StopAndKeep 연쇄 마무리 완료까지 기다린다
        let w = FakeWorld::new();
        let layout = w.screen.0.lock().unwrap().layout.clone();
        w.recorder.0.lock().unwrap().stop_delay = Duration::from_millis(80);
        let mut s = ink_app::InkService::new(w.ports(), Platform::Mac, "test");
        s.start();
        w.install_recorder(&mut s);
        s.set_record_async(true);
        s.update_setting("record.firstHintDone", &serde_json::json!(true));
        s.start_recording(RecTarget::Monitor { monitor_id: 0, rect: PhysRect::new(0, 0, 1920, 1080) }, &layout);
        let start_waiter = s.record_waiter().expect("시작 작업 대기 핸들");
        assert!(start_waiter.wait_timeout(Duration::from_secs(3)));

        let poll_service = |svc: &mut ink_app::InkService| {
            while svc.poll_record_worker() {}
            if let Some(next) = svc.record_waiter() {
                RecordShutdownPoll::Pending(next)
            } else if svc.recording_busy() || svc.has_pending_record_work() || svc.has_ready_record_work() {
                RecordShutdownPoll::MainThreadTimedOut
            } else {
                RecordShutdownPoll::Completed
            }
        };

        let waiter = s.begin_shutdown();
        let outcome = drive_record_shutdown_wait(waiter, Duration::from_secs(3), |_| poll_service(&mut s));
        assert_eq!(outcome, RecordShutdownOutcome::Completed, "연쇄 마무리 완료 시 Completed를 반환해야 한다");
        assert!(should_proceed_user_exit(outcome));
        s.complete_shutdown();
        assert_eq!(s.state().recording.phase, RecPhase::Idle);
        assert_eq!(w.recorder.0.lock().unwrap().kept.len(), 1);

        // 상한 초과 시에는 TimedOut을 반환하며 무한 대기하지 않는다
        let w2 = FakeWorld::new();
        let layout2 = w2.screen.0.lock().unwrap().layout.clone();
        w2.recorder.0.lock().unwrap().stop_delay = Duration::from_millis(400);
        let mut s2 = ink_app::InkService::new(w2.ports(), Platform::Mac, "test");
        s2.start();
        w2.install_recorder(&mut s2);
        s2.set_record_async(true);
        s2.start_recording(RecTarget::Monitor { monitor_id: 0, rect: PhysRect::new(0, 0, 1920, 1080) }, &layout2);
        while s2.has_pending_record_work() {
            s2.poll_record_worker();
            std::thread::sleep(Duration::from_millis(5));
        }
        let waiter2 = s2.begin_shutdown();
        let timed_out = drive_record_shutdown_wait(waiter2, Duration::from_millis(40), |_| poll_service(&mut s2));
        assert_eq!(timed_out, RecordShutdownOutcome::TimedOut, "상한을 넘기면 TimedOut으로 빠져나와야 한다");
        assert!(!should_proceed_user_exit(timed_out), "TimedOut 시 사용자 종료를 진행하면 안 된다");
        s2.cancel_shutdown();
        // 보류 후 다시 종료 요청이 동작해야 한다
        let waiter2_retry = s2.begin_shutdown();
        let retried = drive_record_shutdown_wait(waiter2_retry, Duration::from_secs(3), |_| poll_service(&mut s2));
        assert_eq!(retried, RecordShutdownOutcome::Completed);
        s2.complete_shutdown();
    }

    #[test]
    fn 종료_중_메인스레드_응답이_지연돼도_완료로_오인하지_않고_stop_완료를_기다린다() {
        use ink_domain::geometry::PhysRect;
        use ink_domain::recording::{RecPhase, RecTarget};
        use ink_domain::shortcuts::Platform;
        use ink_platform_fake::FakeWorld;

        let w = FakeWorld::new();
        let layout = w.screen.0.lock().unwrap().layout.clone();
        w.recorder.0.lock().unwrap().stop_delay = Duration::from_millis(120);
        let mut s = ink_app::InkService::new(w.ports(), Platform::Mac, "test");
        s.start();
        w.install_recorder(&mut s);
        s.set_record_async(true);
        s.update_setting("record.firstHintDone", &serde_json::json!(true));
        s.start_recording(RecTarget::Monitor { monitor_id: 0, rect: PhysRect::new(0, 0, 1920, 1080) }, &layout);
        let start_waiter = s.record_waiter().expect("시작 작업 대기 핸들");
        assert!(start_waiter.wait_timeout(Duration::from_secs(3)));

        let waiter = s.begin_shutdown();
        let mut polls = 0usize;
        let outcome = drive_record_shutdown_wait(waiter, Duration::from_secs(3), |_| {
            polls += 1;
            if polls == 1 {
                return RecordShutdownPoll::MainThreadTimedOut;
            }
            while s.poll_record_worker() {}
            if let Some(next) = s.record_waiter() {
                RecordShutdownPoll::Pending(next)
            } else if s.recording_busy() || s.has_pending_record_work() || s.has_ready_record_work() {
                RecordShutdownPoll::MainThreadTimedOut
            } else {
                RecordShutdownPoll::Completed
            }
        });
        assert_eq!(outcome, RecordShutdownOutcome::Completed);
        assert!(polls >= 2, "MainThreadTimedOut 뒤 재확인까지 기다려야 한다");
        s.complete_shutdown();
        assert_eq!(s.state().recording.phase, RecPhase::Idle);
        assert_eq!(w.recorder.0.lock().unwrap().kept.len(), 1, "지연 뒤에도 StopAndKeep까지 완료되어야 한다");

        // 메인 스레드 무응답 지속 / 단절 시에는 완료로 간주하지 않고 종료를 막는다.
        let stuck = drive_record_shutdown_wait(None, Duration::from_millis(30), |_| RecordShutdownPoll::MainThreadTimedOut);
        assert_eq!(stuck, RecordShutdownOutcome::TimedOut);
        assert!(!should_proceed_user_exit(stuck));

        let failed = drive_record_shutdown_wait(None, Duration::from_secs(1), |_| RecordShutdownPoll::Failed);
        assert_eq!(failed, RecordShutdownOutcome::PollFailed);
        assert!(!should_proceed_user_exit(failed));
        assert!(!tr_for(ink_domain::i18n::Lang::Ko, "island.record.shutdownDelayed").is_empty());
        assert!(!tr_for(ink_domain::i18n::Lang::En, "island.record.shutdownDelayed").is_empty());
    }

    #[test]
    fn 교체_워커_초기화_패닉_재송신_실패후_사용자_종료가_보류되지_않는다() {
        use ink_domain::geometry::PhysRect;
        use ink_domain::recording::{Leftover, RecPhase, RecTarget};
        use ink_domain::shortcuts::Platform;
        use ink_platform_fake::{FakeWorld, FAKE_TEMP_DIR};

        let w = FakeWorld::new();
        let layout = w.screen.0.lock().unwrap().layout.clone();
        let leftover_path = format!("{FAKE_TEMP_DIR}/rec-prev-reset-panic-shutdown.mp4");
        {
            let mut b = w.recorder.0.lock().unwrap();
            b.temp_files.insert(leftover_path.clone(), 2048);
            b.leftovers.push(Leftover { path: leftover_path, bytes: 2048, playable: true });
        }
        let mut s = ink_app::InkService::new(w.ports(), Platform::Mac, "test");
        s.start();
        w.install_recorder(&mut s);
        s.set_record_async(true);
        s.update_setting("record.firstHintDone", &serde_json::json!(true));

        s.start_recording(RecTarget::Monitor { monitor_id: 0, rect: PhysRect::new(0, 0, 1920, 1080) }, &layout);
        while s.has_pending_record_work() || s.has_ready_record_work() {
            s.poll_record_worker();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(s.state().recording.phase, RecPhase::Recording);

        w.recorder.0.lock().unwrap().panic_on_stop = true;
        s.stop_recording();
        assert!(s.record_waiter().expect("StopAndKeep 대기 핸들").wait_timeout(Duration::from_secs(3)));

        {
            let mut b = w.recorder.0.lock().unwrap();
            b.panic_on_stop = false;
            b.panic_on_reset = true;
        }
        s.wait_record_reset_before_retry(true);
        s.recover_leftovers(true);

        let waiter = s.begin_shutdown();
        let outcome = drive_record_shutdown_wait(waiter, Duration::from_secs(3), |_| {
            while s.poll_record_worker() {}
            if let Some(next) = s.record_waiter() {
                RecordShutdownPoll::Pending(next)
            } else if s.recording_busy() || s.has_pending_record_work() || s.has_ready_record_work() {
                RecordShutdownPoll::MainThreadTimedOut
            } else {
                RecordShutdownPoll::Completed
            }
        });
        assert_eq!(outcome, RecordShutdownOutcome::Completed);
        assert!(should_proceed_user_exit(outcome));
        s.complete_shutdown();
    }
}
