use super::{UpdateError, UpdateNotes, UpdateProgress, UpdateSnapshot, UpdateSteps};
use ink_domain::i18n::Lang;

/// 스냅숏·관측에 쓰는 채널 이름.
pub(crate) const UPDATE_CHANNEL: &str = "win-store";
/// Store 앱의 슉쇽 상품 페이지.
pub(crate) const STORE_PRODUCT_URL: &str = "ms-windows-store://pdp/?ProductId=9P6TXTXNCL95";
/// `update_action`의 `action` 값(관측).
pub(crate) const ACT_AVAILABLE: &str = "store_update_available";
pub(crate) const ACT_INSTALL_STARTED: &str = "store_install_started";
pub(crate) const ACT_INSTALL_SUCCEEDED: &str = "store_install_succeeded";
pub(crate) const ACT_INSTALL_FAILED: &str = "store_install_failed";
#[cfg(all(windows, feature = "store-build"))]
pub(crate) const ACT_OPENED: &str = "store_opened";
/// 실행 직후 첫 확인 뒤 Store에 새 판을 다시 묻는 간격(초). 처음 6시간이었으나 게시 뒤 알림이 반나절씩
/// 늦어 1시간으로 줄였다(2026-12-17). 우리 서버가 아니라 Windows Store 서비스에 묻는 호출이다.
#[cfg_attr(not(all(windows, feature = "store-build")), allow(dead_code))]
pub(crate) const CHECK_INTERVAL_SECS: u64 = 60 * 60;
/// Store가 설치하며 앱을 끈 뒤 Windows가 다시 켤 때 넘기는 인자(일반판과 같다: 시작 '실행 중' 안내 생략).
#[cfg_attr(not(all(windows, feature = "store-build")), allow(dead_code))]
pub(crate) const RESTART_ARGS: &str = "--restarted-after-update";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StoreOffer {
    pub version: String,
}

impl StoreOffer {
    pub(crate) fn offer_id(&self) -> String {
        format!("store:{}", self.version)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum StorePhase {
    #[default]
    Idle,
    Checking,
    Unavailable,
    Available(StoreOffer),
    Installing(StoreOffer),
    Done(StoreOffer),
    /// 지금 업데이트가 실패(취소 제외)했거나 API를 쓸 수 없다 → "Store에서 받기" 안내.
    Failed {
        offer: StoreOffer,
        error_code: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum InstallResult {
    Completed,
    Canceled,
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum StoreEvent {
    CheckStarted,
    ShowUnavailable,
    /// `Ok(None)`은 새 판 없음, `Err`는 확인 실패(오류 코드).
    CheckFinished(Result<Option<StoreOffer>, String>),
    /// `busy`: 핀·녹화·판서가 켜져 있다(설치 중 앱이 다시 시작되므로 막는다).
    InstallRequested {
        offer_id: Option<String>,
        busy: bool,
    },
    Progress(u8),
    InstallFinished(InstallResult),
    /// 업데이트 창을 실제로 띄웠다(발표·작업 중이라 못 띄우면 잠시 뒤 다시 시도).
    PopupShown(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum StoreEffect {
    /// 지금 상태를 `screen-ink://update` 스냅숏으로 알린다(트레이 새 버전 줄·업데이트 창).
    Publish,
    /// 이 판의 업데이트 창을 아직 못 띄웠다 → 방해 조건이 없으면 띄운다.
    AutoPopup,
    BeginInstall(StoreOffer),
    Record {
        action: &'static str,
        error_code: Option<String>,
    },
}

#[derive(Debug, Default)]
pub(crate) struct StoreCore {
    pub phase: StorePhase,
    pub revision: u64,
    percent: u8,
    popup_shown_for: Option<String>,
}

impl StoreCore {
    /// 새 판을 알렸는데 그 판의 업데이트 창을 아직 못 띄웠다(판서·발표 중이라 미룬 경우 → 곧 다시 시도).
    #[cfg_attr(not(all(windows, feature = "store-build")), allow(dead_code))]
    pub(crate) fn popup_pending(&self) -> bool {
        matches!(&self.phase, StorePhase::Available(o) if self.popup_shown_for.as_ref() != Some(&o.version))
    }

    fn offer(&self) -> Option<&StoreOffer> {
        match &self.phase {
            StorePhase::Idle | StorePhase::Checking | StorePhase::Unavailable => None,
            StorePhase::Available(o)
            | StorePhase::Installing(o)
            | StorePhase::Done(o)
            | StorePhase::Failed { offer: o, .. } => Some(o),
        }
    }

    fn visible_id(&self) -> Option<String> {
        if self.phase == StorePhase::Unavailable {
            Some("store:unavailable".into())
        } else {
            self.offer().map(StoreOffer::offer_id)
        }
    }

    fn handle(&mut self, ev: StoreEvent) -> Vec<StoreEffect> {
        use StoreEffect::{AutoPopup, BeginInstall, Publish, Record};
        use StorePhase::*;
        let effects = match ev {
            StoreEvent::ShowUnavailable if matches!(self.phase, Available(_)) => {
                if let Available(offer) = &self.phase {
                    self.phase = Failed {
                        offer: offer.clone(),
                        error_code: "unavailable".into(),
                    };
                }
                vec![Publish]
            }
            StoreEvent::ShowUnavailable if self.phase == Idle => {
                self.phase = Unavailable;
                vec![Publish]
            }
            StoreEvent::CheckStarted if self.phase == Idle => {
                self.phase = Checking;
                vec![]
            }
            StoreEvent::CheckFinished(result) if !matches!(self.phase, Installing(_)) => match result {
                Err(_) => {
                    if self.phase == Checking {
                        self.phase = Idle;
                    }
                    vec![]
                }
                Ok(None) => {
                    let withdraw = self.visible_id().is_some();
                    self.phase = Idle;
                    self.popup_shown_for = None;
                    if withdraw {
                        vec![Publish]
                    } else {
                        vec![]
                    }
                }
                Ok(Some(offer)) if self.offer() == Some(&offer) => {
                    if matches!(self.phase, Available(_)) && self.popup_shown_for.as_ref() != Some(&offer.version) {
                        vec![AutoPopup]
                    } else {
                        vec![]
                    }
                }
                Ok(Some(offer)) => {
                    self.phase = Available(offer);
                    self.percent = 0;
                    self.popup_shown_for = None;
                    vec![
                        Publish,
                        Record {
                            action: ACT_AVAILABLE,
                            error_code: None,
                        },
                        AutoPopup,
                    ]
                }
            },
            StoreEvent::PopupShown(version) => {
                self.popup_shown_for = Some(version);
                vec![]
            }
            StoreEvent::InstallRequested { busy: false, offer_id } => {
                let (Available(offer) | Failed { offer, .. }) = &self.phase else {
                    return vec![];
                };
                if offer_id.is_some_and(|id| id != offer.offer_id()) {
                    return vec![];
                }
                let offer = offer.clone();
                self.phase = Installing(offer.clone());
                self.percent = 0;
                vec![
                    Publish,
                    Record {
                        action: ACT_INSTALL_STARTED,
                        error_code: None,
                    },
                    BeginInstall(offer),
                ]
            }
            StoreEvent::Progress(percent) if matches!(self.phase, Installing(_)) && percent > self.percent => {
                self.percent = percent.min(100);
                vec![Publish]
            }
            StoreEvent::InstallFinished(result) => {
                let Installing(offer) = &self.phase else {
                    return vec![];
                };
                let (phase, action, error_code) = match result {
                    InstallResult::Completed => (Done(offer.clone()), ACT_INSTALL_SUCCEEDED, None),
                    InstallResult::Canceled => (Available(offer.clone()), ACT_INSTALL_FAILED, Some("canceled".into())),
                    InstallResult::Failed(code) => (
                        Failed {
                            offer: offer.clone(),
                            error_code: code.clone(),
                        },
                        ACT_INSTALL_FAILED,
                        Some(code),
                    ),
                };
                self.percent = if matches!(phase, Done(_)) { 100 } else { 0 };
                self.phase = phase;
                vec![Publish, Record { action, error_code }]
            }
            _ => vec![],
        };
        if effects.contains(&Publish) {
            self.revision += 1;
        }
        effects
    }
}

fn snapshot(core: &StoreCore, current_version: &str, lang: Lang) -> Option<UpdateSnapshot> {
    let offer_id = core.visible_id()?;
    let version = core.offer().map(|o| o.version.as_str()).unwrap_or_default();
    let status = match core.phase {
        StorePhase::Available(_) => "available",
        StorePhase::Installing(_) => "applying",
        StorePhase::Done(_) => "ready",
        StorePhase::Unavailable | StorePhase::Failed { .. } => "error",
        _ => return None,
    };
    Some(UpdateSnapshot {
        revision: core.revision,
        offer_id,
        action_kind: "install".into(),
        status: status.into(),
        channel: UPDATE_CHANNEL.into(),
        current_version: current_version.trim_start_matches(['v', 'V']).into(),
        next_version: if version.is_empty() {
            "—".into()
        } else {
            version.into()
        },
        release_date: None,
        size_bytes: None,
        signature_state: "trusted".into(),
        release_url: None,
        notes: UpdateNotes::default(),
        progress: UpdateProgress {
            percent: core.percent,
            ..Default::default()
        },
        steps: UpdateSteps::for_status(status, core.percent),
        error: (status == "error").then(|| UpdateError {
            step: "store".into(),
            message: crate::tr_for(lang, "updateUi.store.failedBody"),
        }),
    })
}

#[cfg(all(windows, feature = "store-build"))]
pub(super) use runtime::{
    manual_check, open_store, open_window, request_install, start, stop, ONBOARDING_OPEN, SHORTCUT_CAPTURE,
};
#[cfg(all(windows, feature = "store-build"))]
mod runtime {
    use super::*;
    use crate::{Ink, UPDATE};
    use ink_app::ports::{PresentationProbe, PresentationState};
    use ink_domain::mode::Mode;
    use ink_platform_windows::store_update::{self as native, PendingUpdate, StoreInstallOutcome};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{mpsc, Arc, OnceLock};
    use std::time::{Duration, Instant};
    use tauri::{AppHandle, Manager, Runtime};

    pub(crate) static ONBOARDING_OPEN: AtomicBool = AtomicBool::new(false);
    pub(crate) static SHORTCUT_CAPTURE: AtomicBool = AtomicBool::new(false);
    static STOPPING: AtomicBool = AtomicBool::new(false);
    static SENDER: OnceLock<mpsc::Sender<Message>> = OnceLock::new();
    const INTERVAL: Duration = Duration::from_secs(CHECK_INTERVAL_SECS);
    /// 판서·발표 중이라 업데이트 창을 못 띄웠을 때 다시 시도하는 간격(일반판과 같다).
    const POPUP_RETRY: Duration = Duration::from_millis(ink_app::update::SHOW_RETRY_DELAY_MS);

    enum Message {
        Open,
        Manual(Option<String>),
        Checked(u64, Result<Option<PendingUpdate>, native::StoreFailure>),
        Install(Option<String>),
        Progress(u64, u8),
        Finished(u64, InstallResult),
        Shown(String),
        /// 방해 조건으로 업데이트 창을 못 띄웠다 → 잠시 뒤 다시 시도.
        PopupBlocked,
        Stop,
    }

    fn send(message: Message) {
        if let Some(tx) = SENDER.get() {
            let _ = tx.send(message);
        }
    }

    pub(crate) fn start<R: Runtime>(app: &AppHandle<R>, probe: Arc<dyn PresentationProbe>) {
        if !native::is_supported() {
            return;
        }
        let app = app.clone();
        let (tx, rx) = mpsc::channel();
        if SENDER.set(tx).is_err() {
            return;
        }
        let result = std::thread::Builder::new()
            .name("ink-store-update".into())
            .spawn(move || {
                Driver {
                    app,
                    probe,
                    core: StoreCore::default(),
                    packages: None,
                    attempt: 0,
                    checking: false,
                    manual: vec![],
                    check_failed: false,
                    popup_retry_at: None,
                }
                .run(rx);
            });
        if let Err(e) = result {
            log::warn!("event=store_update_thread outcome=failed err={}", e.kind() as u32);
        }
    }

    pub(crate) fn stop() {
        STOPPING.store(true, Ordering::Release);
        send(Message::Stop);
    }

    pub(crate) fn manual_check(id: Option<String>) -> bool {
        SENDER.get().is_some_and(|tx| tx.send(Message::Manual(id)).is_ok())
    }

    pub(crate) fn open_window<R: Runtime>(_: &AppHandle<R>) {
        send(Message::Open);
    }
    pub(crate) fn request_install<R: Runtime>(_: &AppHandle<R>, id: Option<String>) {
        send(Message::Install(id));
    }

    pub(crate) fn open_store<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
        if !native::is_supported() {
            return Ok(());
        }
        if !native::open_product_page(STORE_PRODUCT_URL) {
            return Err(super::super::tr(app, "updateUi.store.openFailed"));
        }
        record(app, ACT_OPENED, None);
        Ok(())
    }

    fn record<R: Runtime>(app: &AppHandle<R>, action: &'static str, code: Option<&str>) {
        use ink_app::TelemetryEvent;
        let mut event = if matches!(action, ACT_INSTALL_STARTED | ACT_OPENED) {
            TelemetryEvent::activity("update_action", Some("system_ui"))
        } else {
            TelemetryEvent::passive("update_action", Some("system_ui"))
        }
        .prop("action", action)
        .prop("update_channel", UPDATE_CHANNEL);
        if let Some(code) = code {
            event = event.prop("error_code", code);
        }
        crate::telemetry::record_app(app, event);
    }

    fn busy<R: Runtime>(app: &AppHandle<R>) -> bool {
        let ink = app.state::<Ink>();
        let service = ink.lock();
        service.pin_count() > 0 || service.recording_busy() || matches!(service.mode(), Mode::Draw { .. })
    }

    struct Driver<R: Runtime> {
        app: AppHandle<R>,
        probe: Arc<dyn PresentationProbe>,
        core: StoreCore,
        packages: Option<PendingUpdate>,
        attempt: u64,
        checking: bool,
        manual: Vec<Option<String>>,
        check_failed: bool,
        popup_retry_at: Option<Instant>,
    }

    impl<R: Runtime> Driver<R> {
        fn run(&mut self, rx: mpsc::Receiver<Message>) {
            let mut next = Instant::now();
            while !STOPPING.load(Ordering::Acquire) {
                if Instant::now() >= next {
                    if !matches!(self.core.phase, StorePhase::Installing(_)) {
                        self.check();
                    }
                    next = Instant::now() + INTERVAL;
                }
                if self.popup_retry_at.is_some_and(|at| Instant::now() >= at) {
                    self.popup_retry_at = None;
                    if self.core.popup_pending() && self.manual.is_empty() {
                        self.show(false);
                    }
                }
                let wake = self.popup_retry_at.map_or(next, |at| at.min(next));
                match rx.recv_timeout(wake.saturating_duration_since(Instant::now())) {
                    Ok(Message::Open) => {
                        if self.check_failed {
                            self.event(StoreEvent::ShowUnavailable);
                        }
                        self.show(true);
                    }
                    Ok(Message::Manual(id)) => {
                        self.manual.push(id);
                        if matches!(self.core.phase, StorePhase::Installing(_)) {
                            self.finish_manual("active");
                        } else {
                            self.check();
                        }
                    }
                    Ok(Message::Checked(attempt, result)) => {
                        self.checking = false;
                        if attempt == self.attempt {
                            self.checked(result);
                        } else {
                            self.finish_manual("active");
                        }
                    }
                    Ok(Message::Install(offer_id)) => self.event(StoreEvent::InstallRequested {
                        offer_id,
                        busy: busy(&self.app),
                    }),
                    Ok(Message::Finished(attempt, result)) if attempt == self.attempt => {
                        if result != InstallResult::Completed {
                            // 설치하지 않았으니 '업데이트 뒤 다시 켜기' 등록을 푼다.
                            let _ = ink_platform_windows::package::unregister_application_restart();
                        }
                        self.event(StoreEvent::InstallFinished(result))
                    }
                    Ok(Message::Progress(attempt, percent)) if attempt == self.attempt => {
                        self.event(StoreEvent::Progress(percent))
                    }
                    Ok(Message::Shown(v)) => {
                        self.popup_retry_at = None;
                        self.event(StoreEvent::PopupShown(v))
                    }
                    Ok(Message::PopupBlocked) => {
                        if self.popup_retry_at.is_none() {
                            self.popup_retry_at = Some(Instant::now() + POPUP_RETRY);
                        }
                    }
                    Ok(Message::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    _ => {}
                }
            }
        }

        fn check(&mut self) {
            if self.checking {
                return;
            }
            self.checking = true;
            self.event(StoreEvent::CheckStarted);
            let attempt = self.attempt;
            let h = self.app.clone();
            let unavailable = move || send(Message::Checked(attempt, Err(native::StoreFailure::Unavailable)));
            if self
                .app
                .run_on_main_thread(move || {
                    if STOPPING.load(Ordering::Acquire) {
                        return;
                    }
                    // 첫 확인은 업데이트 창이 생기기 전이다. 트레이 창을 조회의 소유자로 쓴다.
                    let hwnd = h
                        .get_webview_window(UPDATE)
                        .or_else(|| h.get_webview_window(crate::POPOVER))
                        .and_then(|w| w.hwnd().ok());
                    let Some(hwnd) = hwnd else {
                        unavailable();
                        return;
                    };
                    if let Err(e) =
                        native::check(hwnd.0 as isize, move |result| send(Message::Checked(attempt, result)))
                    {
                        send(Message::Checked(attempt, Err(e)));
                    }
                })
                .is_err()
            {
                unavailable();
            }
        }

        fn checked(&mut self, result: Result<Option<PendingUpdate>, native::StoreFailure>) {
            self.check_failed = result.is_err();
            let outcome = match &result {
                Ok(Some(_)) => "available",
                Ok(None) => "latest",
                Err(_) => "failed",
            };
            let result = result
                .map(|found| {
                    let offer = found.as_ref().map(|p| StoreOffer {
                        version: p.version.clone(),
                    });
                    self.packages = found;
                    offer
                })
                .map_err(|e| e.code());
            self.event(StoreEvent::CheckFinished(result));
            if !self.manual.is_empty() {
                if self.check_failed {
                    self.event(StoreEvent::ShowUnavailable);
                }
                self.show(true);
                self.finish_manual(outcome);
            }
        }

        fn finish_manual(&mut self, outcome: &str) {
            for id in self.manual.drain(..).flatten() {
                super::super::record_and_emit_check_finished(
                    &self.app,
                    super::super::UpdateCheckFinishedPayload {
                        request_id: id,
                        outcome: outcome.into(),
                        retry_after_secs: None,
                    },
                );
            }
        }

        fn event(&mut self, ev: StoreEvent) {
            if STOPPING.load(Ordering::Acquire) {
                return;
            }
            for effect in self.core.handle(ev) {
                match effect {
                    StoreEffect::Publish => {
                        let snap = snapshot(
                            &self.core,
                            &self.app.package_info().version.to_string(),
                            crate::lang_of(&self.app),
                        );
                        let withdrawn = snap.is_none();
                        super::super::publish(&self.app, self.core.revision, snap);
                        if withdrawn {
                            super::super::hide_window(&self.app);
                        }
                    }
                    StoreEffect::AutoPopup if self.manual.is_empty() => self.show(false),
                    StoreEffect::AutoPopup => {}
                    StoreEffect::Record { action, error_code } => record(&self.app, action, error_code.as_deref()),
                    StoreEffect::BeginInstall(_) => {
                        self.attempt = self.core.revision;
                        self.install();
                    }
                }
            }
        }

        fn show(&self, focus: bool) {
            let Some(id) = self.core.visible_id() else {
                return;
            };
            let version = self.core.offer().map(|o| o.version.clone());
            let h = self.app.clone();
            let probe = self.probe.clone();
            let _ = self.app.run_on_main_thread(move || {
                let valid = || {
                    !STOPPING.load(Ordering::Acquire)
                        && super::super::current_state_envelope()
                            .snapshot
                            .is_some_and(|s| s.offer_id == id)
                };
                if !valid() {
                    return;
                }
                if !focus {
                    let idle = {
                        let ink = h.state::<Ink>();
                        let service = ink.lock();
                        !service.runtime_effects_held() && service.mode() == Mode::Idle
                    };
                    if !idle
                        || ONBOARDING_OPEN.load(Ordering::Acquire)
                        || SHORTCUT_CAPTURE.load(Ordering::Acquire)
                        || ink_platform_windows::events::secure_desktop_active()
                        || probe.probe() != PresentationState::Clear
                    {
                        // 예전엔 다음 정기 확인(6시간 뒤)까지 기다렸다. 방해가 풀리면 곧 띄우도록 다시 시도한다.
                        send(Message::PopupBlocked);
                        return;
                    }
                }
                if super::super::show_offer_window(&h, focus, valid) {
                    if let Some(version) = version {
                        send(Message::Shown(version));
                    }
                }
            });
        }

        fn install(&self) {
            let attempt = self.attempt;
            let unavailable = move || send(Message::Finished(attempt, InstallResult::Failed("unavailable".into())));
            let Some(packages) = self.packages.clone() else {
                unavailable();
                return;
            };
            let h = self.app.clone();
            if self
                .app
                .run_on_main_thread(move || {
                    if STOPPING.load(Ordering::Acquire) {
                        return;
                    }
                    if busy(&h) {
                        send(Message::Finished(attempt, InstallResult::Canceled));
                        return;
                    }
                    let Some(w) = h.get_webview_window(UPDATE) else {
                        unavailable();
                        return;
                    };
                    let Ok(hwnd) = w.hwnd() else {
                        unavailable();
                        return;
                    };
                    // Store는 설치하면서 실행 중인 앱을 끈다. 등록해 두지 않으면 업데이트 뒤 앱이 다시 켜지지 않는다
                    // (2.1.5 → 2.1.8 실기 재현). 끄기가 시작되기 전에 등록해야 하므로 설치 요청 직전에 한다.
                    let _ = ink_platform_windows::package::register_application_restart(RESTART_ARGS);
                    let result = packages.install(
                        hwnd.0 as isize,
                        move |p| send(Message::Progress(attempt, p)),
                        move |outcome| {
                            let result = match outcome {
                                StoreInstallOutcome::Completed => InstallResult::Completed,
                                StoreInstallOutcome::Canceled => InstallResult::Canceled,
                                StoreInstallOutcome::Failed(e) => InstallResult::Failed(e.code()),
                            };
                            send(Message::Finished(attempt, result));
                        },
                    );
                    if let Err(e) = result {
                        send(Message::Finished(attempt, InstallResult::Failed(e.code())));
                    }
                })
                .is_err()
            {
                unavailable();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(v: &str) -> StoreOffer {
        StoreOffer { version: v.into() }
    }

    fn found(core: &mut StoreCore, v: &str) -> Vec<StoreEffect> {
        core.handle(StoreEvent::CheckStarted);
        core.handle(StoreEvent::CheckFinished(Ok(Some(offer(v)))))
    }

    fn rec(action: &'static str, code: Option<&str>) -> StoreEffect {
        StoreEffect::Record {
            action,
            error_code: code.map(str::to_string),
        }
    }

    #[test]
    fn 확인을_시작하면_checking이고_새_판이_없으면_idle로_돌아가며_알리지_않는다() {
        let mut core = StoreCore::default();
        assert!(core.handle(StoreEvent::CheckStarted).is_empty());
        assert_eq!(core.phase, StorePhase::Checking);
        let fx = core.handle(StoreEvent::CheckFinished(Ok(None)));
        assert_eq!(core.phase, StorePhase::Idle);
        assert!(fx.is_empty(), "알린 제안이 없었으면 철회도 보내지 않는다: {fx:?}");
        assert!(snapshot(&core, "2.0.5", Lang::Ko).is_none());
    }

    #[test]
    fn 새_판을_찾으면_available로_알리고_한_번만_기록하고_창을_띄운다() {
        let mut core = StoreCore::default();
        let fx = found(&mut core, "2.0.6");
        assert_eq!(core.phase, StorePhase::Available(offer("2.0.6")));
        assert_eq!(
            fx,
            vec![StoreEffect::Publish, rec(ACT_AVAILABLE, None), StoreEffect::AutoPopup]
        );
        assert_eq!(core.revision, 1);

        // 창을 띄운 뒤 같은 판을 다시 확인하면 아무 일도 없다(1시간마다 같은 알림 반복 금지).
        core.handle(StoreEvent::PopupShown("2.0.6".into()));
        assert!(found(&mut core, "2.0.6").is_empty());
        assert_eq!(core.revision, 1);
    }

    #[test]
    fn store_확인_주기는_1시간이고_재시작_인자는_일반판과_같다() {
        assert_eq!(CHECK_INTERVAL_SECS, 60 * 60);
        assert_eq!(RESTART_ARGS, "--restarted-after-update");
        let setup = include_str!("../setup.rs");
        assert!(setup.contains(&format!("a == \"{RESTART_ARGS}\"")), "시작 코드가 같은 인자를 읽어야 한다");
    }

    #[test]
    fn 창을_띄우기_전까지만_미룬_알림을_다시_시도할_대상으로_본다() {
        let mut core = StoreCore::default();
        assert!(!core.popup_pending());
        found(&mut core, "2.0.6");
        assert!(core.popup_pending(), "새 판을 알렸지만 창은 아직");
        core.handle(StoreEvent::PopupShown("2.0.6".into()));
        assert!(!core.popup_pending(), "창을 띄운 뒤엔 다시 띄우지 않는다");
        found(&mut core, "2.0.7");
        assert!(core.popup_pending(), "더 높은 판은 다시 알린다");
        core.handle(StoreEvent::InstallRequested {
            offer_id: None,
            busy: false,
        });
        assert!(!core.popup_pending(), "설치 중엔 알림 창을 다시 띄우지 않는다");
    }

    #[test]
    fn 방해_조건으로_창을_못_띄웠으면_다음_확인에서_창만_다시_시도한다() {
        let mut core = StoreCore::default();
        found(&mut core, "2.0.6");
        assert_eq!(found(&mut core, "2.0.6"), vec![StoreEffect::AutoPopup]);
    }

    #[test]
    fn 더_높은_판이_나오면_새로_알리고_기록한다() {
        let mut core = StoreCore::default();
        found(&mut core, "2.0.6");
        core.handle(StoreEvent::PopupShown("2.0.6".into()));
        let fx = found(&mut core, "2.0.7");
        assert_eq!(core.phase, StorePhase::Available(offer("2.0.7")));
        assert_eq!(
            fx,
            vec![StoreEffect::Publish, rec(ACT_AVAILABLE, None), StoreEffect::AutoPopup]
        );
        assert_eq!(core.revision, 2);
    }

    #[test]
    fn 확인_실패는_보이던_제안을_지우지_않는다() {
        let mut core = StoreCore::default();
        core.handle(StoreEvent::CheckStarted);
        assert!(core
            .handle(StoreEvent::CheckFinished(Err("hr_80070005".into())))
            .is_empty());
        assert_eq!(core.phase, StorePhase::Idle);

        found(&mut core, "2.0.6");
        core.handle(StoreEvent::CheckStarted);
        assert!(core
            .handle(StoreEvent::CheckFinished(Err("hr_80070005".into())))
            .is_empty());
        assert_eq!(core.phase, StorePhase::Available(offer("2.0.6")));
    }

    #[test]
    fn 조회_불가_안내는_설치를_시작하지_않고_조회가_회복되면_철회된다() {
        let mut core = StoreCore::default();
        core.handle(StoreEvent::CheckStarted);
        core.handle(StoreEvent::CheckFinished(Err("unavailable".into())));
        assert_eq!(core.handle(StoreEvent::ShowUnavailable), vec![StoreEffect::Publish]);
        let guide = snapshot(&core, "2.0.5", Lang::Ko).unwrap();
        assert_eq!(guide.status, "error");
        assert_eq!(guide.offer_id, "store:unavailable");
        assert!(core
            .handle(StoreEvent::InstallRequested {
                offer_id: Some(guide.offer_id),
                busy: false
            })
            .is_empty());
        assert_eq!(
            core.handle(StoreEvent::CheckFinished(Ok(None))),
            vec![StoreEffect::Publish]
        );
        assert!(snapshot(&core, "2.0.5", Lang::Ko).is_none());
    }

    #[test]
    fn 지금_업데이트는_installing으로_가며_설치를_시작하고_기록한다() {
        let mut core = StoreCore::default();
        found(&mut core, "2.0.6");
        let fx = core.handle(StoreEvent::InstallRequested {
            offer_id: Some("store:2.0.6".into()),
            busy: false,
        });
        assert_eq!(core.phase, StorePhase::Installing(offer("2.0.6")));
        assert_eq!(
            fx,
            vec![
                StoreEffect::Publish,
                rec(ACT_INSTALL_STARTED, None),
                StoreEffect::BeginInstall(offer("2.0.6"))
            ]
        );
        // 설치 중에는 다시 누르거나 정기 확인이 와도 아무것도 하지 않는다.
        assert!(core
            .handle(StoreEvent::InstallRequested {
                offer_id: None,
                busy: false
            })
            .is_empty());
        assert!(core.handle(StoreEvent::CheckStarted).is_empty());
        assert_eq!(core.phase, StorePhase::Installing(offer("2.0.6")));
    }

    #[test]
    fn 핀_녹화_판서_중이거나_다른_제안이면_설치를_시작하지_않는다() {
        let mut core = StoreCore::default();
        found(&mut core, "2.0.6");
        assert!(core
            .handle(StoreEvent::InstallRequested {
                offer_id: None,
                busy: true
            })
            .is_empty());
        assert!(core
            .handle(StoreEvent::InstallRequested {
                offer_id: Some("store:2.0.5".into()),
                busy: false,
            })
            .is_empty());
        assert_eq!(core.phase, StorePhase::Available(offer("2.0.6")));
        // 제안이 없을 때도 시작하지 않는다.
        let mut idle = StoreCore::default();
        assert!(idle
            .handle(StoreEvent::InstallRequested {
                offer_id: None,
                busy: false
            })
            .is_empty());
        assert_eq!(idle.phase, StorePhase::Idle);
    }

    #[test]
    fn 설치_완료는_done으로_가고_성공을_기록한다() {
        let mut core = StoreCore::default();
        found(&mut core, "2.0.6");
        core.handle(StoreEvent::InstallRequested {
            offer_id: None,
            busy: false,
        });
        core.handle(StoreEvent::Progress(62));
        assert_eq!(snapshot(&core, "2.0.5", Lang::Ko).unwrap().progress.percent, 62);
        let fx = core.handle(StoreEvent::InstallFinished(InstallResult::Completed));
        assert_eq!(core.phase, StorePhase::Done(offer("2.0.6")));
        assert_eq!(fx, vec![StoreEffect::Publish, rec(ACT_INSTALL_SUCCEEDED, None)]);
        // 끝난 뒤의 정기 확인은 상태를 되돌리지 않는다.
        assert!(found(&mut core, "2.0.6").is_empty());
        assert_eq!(core.phase, StorePhase::Done(offer("2.0.6")));
    }

    #[test]
    fn 취소는_안내로_바꾸지_않고_다시_누를_수_있게_available로_돌아간다() {
        let mut core = StoreCore::default();
        found(&mut core, "2.0.6");
        core.handle(StoreEvent::InstallRequested {
            offer_id: None,
            busy: false,
        });
        let fx = core.handle(StoreEvent::InstallFinished(InstallResult::Canceled));
        assert_eq!(core.phase, StorePhase::Available(offer("2.0.6")));
        assert_eq!(
            fx,
            vec![StoreEffect::Publish, rec(ACT_INSTALL_FAILED, Some("canceled"))]
        );
    }

    #[test]
    fn 실패는_오류_코드를_기록하고_store에서_받기_안내로_간다() {
        let mut core = StoreCore::default();
        found(&mut core, "2.0.6");
        core.handle(StoreEvent::InstallRequested {
            offer_id: None,
            busy: false,
        });
        let fx = core.handle(StoreEvent::InstallFinished(InstallResult::Failed("unavailable".into())));
        assert_eq!(
            core.phase,
            StorePhase::Failed {
                offer: offer("2.0.6"),
                error_code: "unavailable".into()
            }
        );
        assert_eq!(
            fx,
            vec![StoreEffect::Publish, rec(ACT_INSTALL_FAILED, Some("unavailable"))]
        );
        // 안내 화면에서도 지금 업데이트를 다시 시도할 수 있다.
        let retry = core.handle(StoreEvent::InstallRequested {
            offer_id: None,
            busy: false,
        });
        assert!(retry.contains(&StoreEffect::BeginInstall(offer("2.0.6"))));
    }

    #[test]
    fn store가_더는_새_판을_알리지_않으면_제안을_철회한다() {
        let mut core = StoreCore::default();
        found(&mut core, "2.0.6");
        core.handle(StoreEvent::CheckStarted);
        let fx = core.handle(StoreEvent::CheckFinished(Ok(None)));
        assert_eq!(core.phase, StorePhase::Idle);
        assert_eq!(fx, vec![StoreEffect::Publish]);
        assert_eq!(core.revision, 2);
        assert!(snapshot(&core, "2.0.5", Lang::Ko).is_none());
    }

    #[test]
    fn 스냅숏은_기존_계약_status_nextversion_channel을_따른다() {
        let mut core = StoreCore::default();
        found(&mut core, "2.0.6");
        let snap = snapshot(&core, "v2.0.5", Lang::Ko).expect("available 스냅숏");
        let v = serde_json::to_value(&snap).unwrap();
        assert_eq!(v["status"], "available");
        assert_eq!(v["channel"], "win-store");
        assert_eq!(v["nextVersion"], "2.0.6");
        assert_eq!(v["currentVersion"], "2.0.5");
        assert_eq!(v["offerId"], "store:2.0.6");
        assert_eq!(v["actionKind"], "install");
        assert_eq!(v["revision"], 1);
        assert!(v["error"].is_null());
        assert!(
            v.get("releaseUrl").is_none(),
            "Store 판은 우리 서버·릴리스 주소를 싣지 않는다"
        );

        core.handle(StoreEvent::InstallRequested {
            offer_id: None,
            busy: false,
        });
        assert_eq!(snapshot(&core, "2.0.5", Lang::Ko).unwrap().status, "applying");
        core.handle(StoreEvent::InstallFinished(InstallResult::Failed("hr_80070005".into())));
        let failed = snapshot(&core, "2.0.5", Lang::En).unwrap();
        assert_eq!(failed.status, "error");
        let err = failed.error.expect("실패 안내");
        assert_eq!(err.step, "store");
        assert!(
            !err.message.is_empty() && !err.message.starts_with("updateUi."),
            "번역된 안내 문구: {}",
            err.message
        );
        assert!(
            !err.message.chars().any(|c| ('가'..='힣').contains(&c)),
            "영어 설정에 한글 없음: {}",
            err.message
        );
    }

    #[test]
    fn store_문자열은_store_판_격리_금지_목록과_겹치지_않는다() {
        // release-verify --check-store-pe 금지 목록(외부 업데이터 피드·설치 프로그램 이름)과 겹치면 Store 판 검사가 깨진다.
        let forbidden = [
            "latest-win-exe.json",
            "Shookshok-Updater",
            "releases/latest/download/latest-win-exe",
        ];
        let mut core = StoreCore::default();
        found(&mut core, "2.0.6");
        let snap = serde_json::to_string(&snapshot(&core, "2.0.5", Lang::Ko)).unwrap();
        for s in [STORE_PRODUCT_URL, UPDATE_CHANNEL, snap.as_str()] {
            for f in forbidden {
                assert!(!s.contains(f), "{s} ⊃ {f}");
            }
            assert!(!s.contains("https://"), "Store 판은 웹 주소를 싣지 않는다: {s}");
        }
        assert!(STORE_PRODUCT_URL.starts_with("ms-windows-store://pdp/?ProductId="));
    }
}
