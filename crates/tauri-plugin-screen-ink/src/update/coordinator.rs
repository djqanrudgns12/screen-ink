//! Phase 1.5 단일 `Condvar` 조정 스레드 · 무락 Effect 실행기(macOS + Windows `exe-updater` 공용).
//!
//! 잠금 계층 불변식(`§9.5`):
//! - 외부 진입점(`Ink` 락 보유 중 호출 포함)은 오직 `INBOX` 리프 뮤텍스에 넣고 `cvar.notify_one()`만 수행한다.
//! - `SchedulerCore`는 이 단일 조정 스레드만 독점 소유한다(교차 락 불가능).
//! - HTTP 조회 · 스트리밍 다운로드 · `PresentationProbe` · 파일 캐시 저장 · `run_on_main_thread`는 항상 무락으로 실행한다.

#[cfg(target_os = "macos")]
use super::scheduler::OfferActionKind;
use super::scheduler::{
    parse_retry_after, reduce, ApplyOutcome, CheckId, CheckOutcome, CheckTrigger, ClockAndDate, ClockSample, Effect, Event,
    FetchMode, GatePresentation, GateSnapshot, JobId, ManualFinishReason, Offer, OfferLifecycle, PlatformKind, PollState,
    Prefetch, SchedulerConfig, SchedulerCore, ShowTicket, Step, SuppressionPolicy, TransferOutcome, UpdateActionRecord,
};
use super::state_file::{self, UpdateCheckState, STATE_FILE_NAME};
use super::*;
use ink_app::ports::{PresentationProbe, PresentationState};
use ink_app::{IslandEvent, IslandKind, SystemEvent};
use ink_domain::i18n::Lang;
use ink_domain::mode::Mode;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, Once};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager, Runtime};

#[derive(Clone)]
pub(super) enum PlatformOffer {
    #[cfg(all(windows, feature = "exe-updater"))]
    Windows(Arc<ink_platform_windows::updater::OfferedUpdate>),
    #[cfg(target_os = "macos")]
    Mac(Arc<ink_platform_macos::updater::Feed>),
}

impl PlatformOffer {
    fn to_scheduler_offer(&self) -> Offer {
        match self {
            #[cfg(all(windows, feature = "exe-updater"))]
            Self::Windows(o) => Offer {
                id: o.offer_id(),
                version: o.version.trim_start_matches(['v', 'V']).to_string(),
                release_seq: o.release_seq,
                expires_at: Some(o.expires_at),
                action_kind: super::windows::action_kind(o),
            },
            #[cfg(target_os = "macos")]
            Self::Mac(f) => Offer {
                id: f.offer_id(),
                version: f.version.trim_start_matches(['v', 'V']).to_string(),
                release_seq: 0,
                expires_at: None,
                action_kind: OfferActionKind::Install,
            },
        }
    }

    fn release_url(&self) -> &str {
        match self {
            #[cfg(all(windows, feature = "exe-updater"))]
            Self::Windows(o) => &o.release_url,
            #[cfg(target_os = "macos")]
            Self::Mac(f) => f
                .release_url
                .as_deref()
                .filter(|u| validate_release_url(u))
                .unwrap_or("https://github.com/djqanrudgns12/screen-ink/releases/latest"),
        }
    }

    fn make_snapshot(&self, revision: u64, current_ver: &str, _lang: Lang, status: &str, progress: UpdateProgress, error: Option<UpdateError>) -> UpdateSnapshot {
        match self {
            #[cfg(all(windows, feature = "exe-updater"))]
            Self::Windows(o) => super::windows::make_snapshot(revision, current_ver, _lang, o, status, progress, error),
            #[cfg(target_os = "macos")]
            Self::Mac(f) => make_mac_snapshot(revision, current_ver, _lang, f, status, progress, error),
        }
    }
}

#[derive(Clone)]
pub(super) enum PlatformArtifact {
    #[cfg(all(windows, feature = "exe-updater"))]
    Windows(PathBuf),
    #[cfg(target_os = "macos")]
    Mac(ink_platform_macos::updater::Staged),
}

pub(super) enum CoordMsg {
    GateUpdate {
        mode_idle: Option<bool>,
        locked_or_secure: Option<bool>,
        onboarding_open: Option<bool>,
        shortcut_capture: Option<bool>,
    },
    ResumeOrUnlock {
        is_unlock: bool,
    },
    AutoEnabled(bool),
    /// 읽기 전용으로 시작한 설정 저장소가 다시 쓸 수 있게 됨(확인 기록·출시 순번 저장을 다시 한다)
    StoreWritable,
    ManualCheck(Option<String>),
    CheckFinished {
        check_id: CheckId,
        outcome: CheckOutcome,
        offer_payload: Option<PlatformOffer>,
    },
    ShowWindowResult {
        ticket: ShowTicket,
        shown: bool,
        blocked_gate: Option<GateSnapshot>,
    },
    #[cfg(all(windows, feature = "exe-updater"))]
    ServerRateLimitHint {
        status: u16,
        retry_after_secs: Option<u64>,
    },
    RequestTransfer {
        expected_offer_id: Option<String>,
    },
    CancelTransfer,
    TransferProgress {
        job_id: JobId,
        progress: UpdateProgress,
        verifying: bool,
    },
    TransferFinished {
        job_id: JobId,
        outcome: TransferOutcome,
        artifact: Option<PlatformArtifact>,
    },
    RequestRelaunch {
        expected_offer_id: Option<String>,
    },
    ApplyFinished {
        job_id: JobId,
        outcome: ApplyOutcome,
        superseded_payload: Option<PlatformOffer>,
        persisted_release_seq: Option<u64>,
    },
    HidePopup,
    SnoozeToday,
    OpenManualWindow,
    OpenReleaseNotes,
    /// 사용자가 돌아온 신호(트레이 클릭·설정 열기·도구 시작) — 5분이 지났으면 바로 조건부 확인
    UserReturn,
    ShutdownBegin,
}

struct InboxState {
    queue: VecDeque<CoordMsg>,
}

static START_ONCE: Once = Once::new();
static INBOX: std::sync::OnceLock<Arc<(Mutex<InboxState>, Condvar)>> = std::sync::OnceLock::new();
static INITIAL_ONBOARDING_OPEN: AtomicBool = AtomicBool::new(false);
static INITIAL_SHORTCUT_CAPTURE: AtomicBool = AtomicBool::new(false);
static INITIAL_MODE_IDLE: AtomicBool = AtomicBool::new(true);
static STOPPING: AtomicBool = AtomicBool::new(false);
static FLUSH_DONE: std::sync::OnceLock<(Mutex<bool>, Condvar)> = std::sync::OnceLock::new();

fn inbox() -> &'static Arc<(Mutex<InboxState>, Condvar)> {
    INBOX.get_or_init(|| {
        Arc::new((
            Mutex::new(InboxState { queue: VecDeque::new() }),
            Condvar::new(),
        ))
    })
}

fn flush_latch() -> &'static (Mutex<bool>, Condvar) {
    FLUSH_DONE.get_or_init(|| (Mutex::new(false), Condvar::new()))
}

pub(super) fn push_msg(msg: CoordMsg) {
    let ib = inbox();
    {
        let mut g = ib.0.lock().unwrap_or_else(|e| e.into_inner());
        g.queue.push_back(msg);
    }
    ib.1.notify_all();
}

pub(super) fn set_onboarding_open_flag(open: bool) {
    INITIAL_ONBOARDING_OPEN.store(open, Ordering::Release);
    if START_ONCE.is_completed() {
        push_msg(CoordMsg::GateUpdate {
            mode_idle: None,
            locked_or_secure: None,
            onboarding_open: Some(open),
            shortcut_capture: None,
        });
    }
}

pub(super) fn set_shortcut_capture_flag(active: bool) {
    INITIAL_SHORTCUT_CAPTURE.store(active, Ordering::Release);
    if START_ONCE.is_completed() {
        push_msg(CoordMsg::GateUpdate {
            mode_idle: None,
            locked_or_secure: None,
            onboarding_open: None,
            shortcut_capture: Some(active),
        });
    }
}

pub(super) fn set_mode_idle_flag(idle: bool) {
    let prev = INITIAL_MODE_IDLE.swap(idle, Ordering::AcqRel);
    if START_ONCE.is_completed() && prev != idle {
        push_msg(CoordMsg::GateUpdate {
            mode_idle: Some(idle),
            locked_or_secure: None,
            onboarding_open: None,
            shortcut_capture: None,
        });
        // 쉬다가 도구를 시작한 순간도 사용자가 돌아온 신호로 본다.
        if prev && !idle {
            push_msg(CoordMsg::UserReturn);
        }
    }
}

/// 트레이 클릭·설정 열기 같은 사용자 복귀 신호를 조정 스레드에 넣는다(시작 전이면 버린다).
pub(super) fn note_user_return() {
    if START_ONCE.is_completed() && !STOPPING.load(Ordering::Acquire) {
        push_msg(CoordMsg::UserReturn);
    }
}

pub(super) fn handle_system_event(ev: SystemEvent) {
    if !START_ONCE.is_completed() {
        return;
    }
    match ev {
        SystemEvent::Lock => push_msg(CoordMsg::GateUpdate {
            mode_idle: None,
            locked_or_secure: Some(true),
            onboarding_open: None,
            shortcut_capture: None,
        }),
        SystemEvent::Unlock => {
            push_msg(CoordMsg::GateUpdate {
                mode_idle: None,
                locked_or_secure: Some(false),
                onboarding_open: None,
                shortcut_capture: None,
            });
            push_msg(CoordMsg::ResumeOrUnlock { is_unlock: true });
        }
        SystemEvent::Resume => push_msg(CoordMsg::ResumeOrUnlock { is_unlock: false }),
        SystemEvent::DisplayChange => push_msg(CoordMsg::GateUpdate {
            mode_idle: None,
            locked_or_secure: None,
            onboarding_open: None,
            shortcut_capture: None,
        }),
        SystemEvent::Suspend | SystemEvent::TrayAppearanceChange | SystemEvent::ThemeChange => {}
    }
}

pub(super) fn begin_shutdown() {
    STOPPING.store(true, Ordering::Release);
    push_msg(CoordMsg::ShutdownBegin);
}

pub(super) fn flush_shutdown() {
    STOPPING.store(true, Ordering::Release);
    if !START_ONCE.is_completed() {
        return;
    }
    push_msg(CoordMsg::ShutdownBegin);
    let (lock, cv) = flush_latch();
    let g = lock.lock().unwrap_or_else(|e| e.into_inner());
    if !*g {
        // 메인 스레드가 종료 중 멈추지 않도록 짧은 대기(300ms)만 허용하고 네트워크 스레드는 join하지 않는다.
        let _ = cv.wait_timeout_while(g, Duration::from_millis(300), |done| !*done);
    }
}

pub(super) fn is_stopping() -> bool {
    STOPPING.load(Ordering::Acquire)
}

pub(super) fn is_onboarding_open_now() -> bool {
    INITIAL_ONBOARDING_OPEN.load(Ordering::Acquire)
}

pub(super) fn is_shortcut_capture_now() -> bool {
    INITIAL_SHORTCUT_CAPTURE.load(Ordering::Acquire)
}

pub(super) fn os_locked_or_secure_now() -> bool {
    os_locked_or_secure()
}

pub(super) fn start<R: Runtime>(app: AppHandle<R>, probe: Arc<dyn PresentationProbe>) {
    START_ONCE.call_once(move || {
        let ib = inbox().clone();
        if let Err(e) = std::thread::Builder::new().name("ink-update-coord".into()).spawn(move || {
            run_loop(app, probe, ib);
        }) {
            log::warn!("event=coordinator_spawn outcome=failed err={}", e.kind() as u32);
        }
    });
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn local_date_and_secs_until_midnight() -> (String, u64) {
    #[cfg(windows)]
    {
        ink_platform_windows::time::local_date_and_secs_until_midnight()
    }
    #[cfg(target_os = "macos")]
    {
        let t = ink_platform_macos::local_time();
        let date = format!("{:04}-{:02}-{:02}", t.year, t.month, t.day);
        let secs_today = (t.hour as u64) * 3600 + (t.minute as u64) * 60 + (t.second as u64);
        let secs_until = 86_400u64.saturating_sub(secs_today).max(1).saturating_add(1);
        (date, secs_until)
    }
}

fn os_uptime_secs() -> Option<u64> {
    #[cfg(windows)]
    {
        ink_platform_windows::time::os_uptime_secs()
    }
    #[cfg(target_os = "macos")]
    {
        ink_platform_macos::os_uptime_secs()
    }
}

fn os_locked_or_secure() -> bool {
    #[cfg(windows)]
    {
        ink_platform_windows::events::secure_desktop_active()
    }
    #[cfg(target_os = "macos")]
    {
        ink_platform_macos::events::screen_locked()
    }
}

pub(super) fn to_gate_presentation(state: PresentationState) -> GatePresentation {
    match state {
        PresentationState::Clear => GatePresentation::Clear,
        PresentationState::Blocked => GatePresentation::Blocked,
        PresentationState::Unknown => GatePresentation::Unknown,
    }
}

struct RuntimeContext {
    platform: PlatformKind,
    current_version: String,
    persisted_release_seq: u64,
    state_file_path: PathBuf,
    readonly: bool,
    current_offer: Option<PlatformOffer>,
    staged_artifact: Option<PlatformArtifact>,
    transfer_cancel: Option<(JobId, Arc<AtomicBool>)>,
    /// 미리 받기로 시작한 작업들(끝나기 전까지). 화면 전송으로 넘어간 작업은 보통 전송으로 처리한다.
    prefetch_jobs: Vec<JobId>,
    check_cancel: Arc<AtomicBool>,
    last_check_state: UpdateCheckState,
}

impl RuntimeContext {
    fn channel_label(&self) -> &'static str {
        match self.platform {
            PlatformKind::MacOs => "mac",
            PlatformKind::Windows => match &self.current_offer {
                #[cfg(all(windows, feature = "exe-updater"))]
                Some(PlatformOffer::Windows(o)) => super::windows::ui_channel(o),
                _ => "win",
            },
        }
    }

    fn platform_label(&self) -> &'static str {
        match self.platform {
            PlatformKind::MacOs => "mac",
            PlatformKind::Windows => "win",
        }
    }
}

fn run_loop<R: Runtime>(app: AppHandle<R>, probe: Arc<dyn PresentationProbe>, ib: Arc<(Mutex<InboxState>, Condvar)>) {
    let mono_origin = Instant::now();
    let clock_now = || {
        let (local_date, secs_until_local_midnight) = local_date_and_secs_until_midnight();
        ClockAndDate {
            clock: ClockSample {
                mono_ms: mono_origin.elapsed().as_millis() as u64,
                unix_secs: unix_now(),
            },
            local_date,
            secs_until_local_midnight,
        }
    };

    // 시작 시 Ink 상태를 1회만 짧게 복사한 뒤 즉시 락을 해제한다.
    let (auto_enabled, snooze_raw, legacy_last_check, last_release_seq, readonly, initial_idle) = {
        let ink = app.state::<Ink>();
        let service = ink.lock();
        let s = service.settings();
        let last_check = s
            .get("update.lastCheckAt")
            .and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|t| t.trim().parse().ok())))
            .unwrap_or(0);
        let release_seq = s.get("update.lastReleaseSeq").and_then(|v| v.as_u64()).unwrap_or(0);
        (
            !service.runtime_effects_held() && s.bool("update.auto"),
            s.str("update.snooze").trim().to_string(),
            last_check,
            release_seq,
            service.is_readonly(),
            service.mode() == Mode::Idle,
        )
    };
    INITIAL_MODE_IDLE.store(initial_idle, Ordering::Release);

    #[cfg(target_os = "macos")]
    {
        super::prune_installed_updates(&app);
        if let Some(bundle) = ink_platform_macos::updater::current_bundle() {
            let cur_ver = app.package_info().version.to_string();
            let _ = ink_platform_macos::updater::prune_old_bundles(&bundle, &cur_ver);
        }
    }
    #[cfg(all(windows, feature = "exe-updater"))]
    let blocked_version = super::windows::startup_housekeeping(&app);
    #[cfg(not(all(windows, feature = "exe-updater")))]
    let blocked_version: Option<String> = None;

    let init_now = clock_now();
    let cache_dir = app.path().app_cache_dir().unwrap_or_else(|_| std::env::temp_dir().join("shookshok-cache"));
    let state_file_path = cache_dir.join(STATE_FILE_NAME);
    let (check_state, _) = state_file::load_or_migrate(&state_file_path, legacy_last_check, init_now.clock.unix_secs, readonly);

    let delay_override = std::env::var("SCREEN_INK_UPDATE_DELAY_SECS")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .map(|v| v.min(super::scheduler::DELAY_OVERRIDE_MAX_SECS));

    let platform = if cfg!(target_os = "macos") {
        PlatformKind::MacOs
    } else {
        PlatformKind::Windows
    };

    let rng_seed = {
        use std::hash::{BuildHasher, Hasher};
        std::collections::hash_map::RandomState::new().build_hasher().finish()
    };
    let mut core = SchedulerCore::new(
        SchedulerConfig {
            platform,
            current_version: app.package_info().version.to_string(),
            auto_enabled,
            last_success_unix: check_state.last_success_utc,
            retry_not_before_unix: check_state.retry_not_before_utc,
            last_release_seq,
            delay_override_secs: delay_override,
        },
        SuppressionPolicy {
            snooze: super::scheduler::parse_snooze_setting(&snooze_raw, &app.package_info().version.to_string()),
            session_hide: None,
            inflight_blocked_version: blocked_version,
        },
        GateSnapshot {
            mode_idle: INITIAL_MODE_IDLE.load(Ordering::Acquire),
            presentation: GatePresentation::Clear,
            locked_or_secure: os_locked_or_secure(),
            onboarding_open: INITIAL_ONBOARDING_OPEN.load(Ordering::Acquire),
            shortcut_capture: INITIAL_SHORTCUT_CAPTURE.load(Ordering::Acquire),
        },
        rng_seed,
    );

    let mut ctx = RuntimeContext {
        platform,
        current_version: app.package_info().version.to_string(),
        persisted_release_seq: last_release_seq,
        state_file_path,
        readonly,
        current_offer: None,
        staged_artifact: None,
        transfer_cancel: None,
        prefetch_jobs: Vec::new(),
        check_cancel: Arc::new(AtomicBool::new(false)),
        last_check_state: check_state,
    };

    let startup_effects = reduce(&mut core, Event::Startup { os_uptime_secs: os_uptime_secs() }, init_now.clone());
    execute_effects(&app, &probe, &mut core, &mut ctx, startup_effects, &init_now);

    let mut prev_unix = init_now.clock.unix_secs;
    let mut prev_mono_ms = init_now.clock.mono_ms;
    let mut prev_date = init_now.local_date;
    let mut prev_secs_until_midnight = init_now.secs_until_local_midnight;

    loop {
        let msgs: Vec<CoordMsg> = {
            let mut g = ib.0.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if !g.queue.is_empty() {
                    break g.queue.drain(..).collect();
                }
                if STOPPING.load(Ordering::Acquire) || matches!(core.poll, PollState::Stopping) {
                    break vec![CoordMsg::ShutdownBegin];
                }
                let sample = ClockSample {
                    mono_ms: mono_origin.elapsed().as_millis() as u64,
                    unix_secs: unix_now(),
                };
                match super::scheduler::next_deadline(&core, sample) {
                    Some(target_ms) => {
                        if target_ms <= sample.mono_ms {
                            break Vec::new();
                        }
                        let wait_ms = (target_ms - sample.mono_ms).min(60_000);
                        let (ng, _) = ib.1.wait_timeout(g, Duration::from_millis(wait_ms)).unwrap_or_else(|e| e.into_inner());
                        g = ng;
                        if !g.queue.is_empty() {
                            break g.queue.drain(..).collect();
                        }
                        break Vec::new();
                    }
                    None => {
                        g = ib.1.wait(g).unwrap_or_else(|e| e.into_inner());
                    }
                }
            }
        };

        let now = clock_now();
        let mono_delta = now.clock.mono_ms.saturating_sub(prev_mono_ms);
        let wall_delta_ms = now.clock.unix_secs.saturating_sub(prev_unix).saturating_mul(1000);

        // 수신 메시지(특히 ResumeOrUnlock)를 만료 Tick보다 먼저 반영해 절전 복귀 T+0ms 선행 발사를 막는다(UPD-P0-2).
        let has_explicit_resume = msgs.iter().any(|m| matches!(m, CoordMsg::ResumeOrUnlock { .. }));
        for msg in msgs {
            handle_msg(&app, &probe, &mut core, &mut ctx, msg, &now);
        }

        // macOS mach_absolute_time 절전 정지 등을 감지해 벽시계 점프 > 30초 시 합성 복귀를 발행한다(UPD-P1-3).
        if !has_explicit_resume && wall_delta_ms > mono_delta.saturating_add(30_000) {
            handle_msg(&app, &probe, &mut core, &mut ctx, CoordMsg::ResumeOrUnlock { is_unlock: false }, &now);
        }

        let tz_jumped = now.secs_until_local_midnight > prev_secs_until_midnight.saturating_add(120)
            && prev_secs_until_midnight > 120;
        if now.local_date != prev_date
            || prev_unix > now.clock.unix_secs.saturating_add(60)
            || tz_jumped
            || core.deadlines.midnight_at_mono_ms.is_some_and(|t| now.clock.mono_ms >= t)
        {
            prev_date = now.local_date.clone();
            if core.offer.offer().is_some() {
                core.gate.locked_or_secure = os_locked_or_secure();
                if should_probe_external_presentation(&core, core.gate, &now) {
                    core.gate.presentation = to_gate_presentation(probe.probe());
                }
            }
            let eff = reduce(&mut core, Event::MidnightOrTimeJump, now.clone());
            execute_effects(&app, &probe, &mut core, &mut ctx, eff, &now);
        }
        prev_unix = now.clock.unix_secs;
        prev_mono_ms = now.clock.mono_ms;
        prev_secs_until_midnight = now.secs_until_local_midnight;

        // 마감 시각 도달 시 ExternalProbeTick / Tick 발행
        if let Some(target) = super::scheduler::next_deadline(&core, now.clock) {
            if now.clock.mono_ms >= target {
                if core.deadlines.external_probe_at_mono_ms.is_some_and(|t| now.clock.mono_ms >= t) {
                    let eff = reduce(&mut core, Event::ExternalProbeTick, now.clone());
                    execute_effects(&app, &probe, &mut core, &mut ctx, eff, &now);
                }
                let eff = reduce(&mut core, Event::Tick, now.clone());
                execute_effects(&app, &probe, &mut core, &mut ctx, eff, &now);
            }
        }

        if matches!(core.poll, PollState::Stopping) {
            let (lock, cv) = flush_latch();
            *lock.lock().unwrap_or_else(|e| e.into_inner()) = true;
            cv.notify_all();
            break;
        }
    }
}

fn can_probe_for_offer(core: &SchedulerCore, gate: GateSnapshot, now: &ClockAndDate, offer: &Offer) -> bool {
    if !core.auto_enabled || !gate.mode_idle || gate.locked_or_secure || gate.onboarding_open || gate.shortcut_capture {
        return false;
    }
    if matches!(
        core.popup,
        super::scheduler::PopupState::Open { .. }
            | super::scheduler::PopupState::Opening { .. }
            | super::scheduler::PopupState::HiddenDuringTransfer(_)
    ) {
        return false;
    }
    super::scheduler::suppression_reason(&core.suppression, offer, &now.local_date).is_none()
}

fn should_probe_external_presentation(core: &SchedulerCore, gate: GateSnapshot, now: &ClockAndDate) -> bool {
    let Some(offer) = core.offer.offer() else {
        return false;
    };
    can_probe_for_offer(core, gate, now, offer)
}

fn handle_msg<R: Runtime>(
    app: &AppHandle<R>,
    probe: &Arc<dyn PresentationProbe>,
    core: &mut SchedulerCore,
    ctx: &mut RuntimeContext,
    msg: CoordMsg,
    now: &ClockAndDate,
) {
    match msg {
        CoordMsg::GateUpdate {
            mode_idle,
            locked_or_secure,
            onboarding_open,
            shortcut_capture,
        } => {
            let mut next_gate = core.gate;
            if let Some(v) = mode_idle {
                next_gate.mode_idle = v;
            }
            if let Some(v) = locked_or_secure {
                next_gate.locked_or_secure = v;
            } else {
                next_gate.locked_or_secure = os_locked_or_secure();
            }
            if let Some(v) = onboarding_open {
                next_gate.onboarding_open = v;
            }
            if let Some(v) = shortcut_capture {
                next_gate.shortcut_capture = v;
            }
            if should_probe_external_presentation(core, next_gate, now) {
                next_gate.presentation = to_gate_presentation(probe.probe());
            }
            let eff = reduce(core, Event::GateChanged { gate: next_gate }, now.clone());
            execute_effects(app, probe, core, ctx, eff, now);
        }
        CoordMsg::ResumeOrUnlock { is_unlock } => {
            core.gate.locked_or_secure = if is_unlock { false } else { os_locked_or_secure() };
            if should_probe_external_presentation(core, core.gate, now) {
                core.gate.presentation = to_gate_presentation(probe.probe());
            }
            let eff = reduce(core, Event::ResumeOrUnlock { is_unlock }, now.clone());
            execute_effects(app, probe, core, ctx, eff, now);
        }
        CoordMsg::StoreWritable => {
            ctx.readonly = false;
        }
        CoordMsg::AutoEnabled(enabled) => {
            if !enabled && core.manual_waiters.is_empty() {
                ctx.check_cancel.store(true, Ordering::Release);
            }
            if enabled
                && matches!(
                    core.popup,
                    super::scheduler::PopupState::Suppressed {
                        reason: super::scheduler::Suppression::AutoDisabled,
                        ..
                    }
                )
            {
                core.gate.locked_or_secure = os_locked_or_secure();
                if core.gate.mode_idle && !core.gate.locked_or_secure && !core.gate.onboarding_open && !core.gate.shortcut_capture {
                    core.gate.presentation = to_gate_presentation(probe.probe());
                }
            }
            let eff = reduce(core, Event::SetAutoEnabled { enabled }, now.clone());
            execute_effects(app, probe, core, ctx, eff, now);
        }
        CoordMsg::ManualCheck(req_id) => {
            let rid = req_id.unwrap_or_else(|| format!("manual-{}", now.clock.mono_ms));
            let eff = reduce(core, Event::ManualCheck { request_id: rid }, now.clone());
            execute_effects(app, probe, core, ctx, eff, now);
        }
        CoordMsg::CheckFinished {
            check_id,
            mut outcome,
            mut offer_payload,
        } => {
            // 새 유효 후보가 도착하고 자동 표시 가능성이 있으면 먼저 Gate 및 release_seq 디스크 저장을 확인한다.
            let is_expected = matches!(&core.poll, PollState::Checking { id, .. } if *id == check_id);
            if is_expected && !ctx.readonly {
                let incoming_seq = match &outcome {
                    CheckOutcome::Fresh { release_seq, .. } | CheckOutcome::NotModified { release_seq, .. } => *release_seq,
                    _ => 0,
                };
                if incoming_seq > ctx.persisted_release_seq {
                    let save_res = super::save_update_record_off_lock(app, ink_app::package::UpdateRecord::LastReleaseSeq(incoming_seq));
                    if save_res.is_ok() {
                        ctx.persisted_release_seq = incoming_seq;
                    } else {
                        log::warn!("event=release_seq_save outcome=failed");
                        outcome = CheckOutcome::Error {
                            http_status: None,
                            retryable: true,
                        };
                        offer_payload = None;
                    }
                }
            }
            if is_expected {
                if let Some(payload) = offer_payload {
                    let incoming = payload.to_scheduler_offer();
                    let keep_existing = match &core.offer {
                        OfferLifecycle::Downloading { .. } | OfferLifecycle::Verifying { .. } | OfferLifecycle::Applying { .. } => true,
                        OfferLifecycle::Ready { offer: cur, .. } if cur.id == incoming.id => true,
                        OfferLifecycle::Available(cur) | OfferLifecycle::Error { offer: cur, .. } if cur.id == incoming.id => true,
                        OfferLifecycle::Completed(done_id) if done_id == &incoming.id && core.manual_waiters.is_empty() => true,
                        _ => false,
                    };
                    if !keep_existing {
                        ctx.current_offer = Some(payload);
                        #[cfg(all(windows, feature = "exe-updater"))]
                        if let Some(PlatformArtifact::Windows(old_path)) = ctx.staged_artifact.take() {
                            let _ = std::fs::remove_file(old_path);
                        }
                        ctx.staged_artifact = None;
                    }
                } else if matches!(outcome, CheckOutcome::Fresh { offer: None, .. }) && !core.offer.is_transfer_active() {
                    ctx.current_offer = None;
                    #[cfg(all(windows, feature = "exe-updater"))]
                    if let Some(PlatformArtifact::Windows(old_path)) = ctx.staged_artifact.take() {
                        let _ = std::fs::remove_file(old_path);
                    }
                    ctx.staged_artifact = None;
                }
            }
            if is_expected && core.manual_waiters.is_empty() {
                core.gate.locked_or_secure = os_locked_or_secure();
                let should_probe = match &outcome {
                    CheckOutcome::Fresh { offer: Some(_), .. } => ctx
                        .current_offer
                        .as_ref()
                        .map(|p| can_probe_for_offer(core, core.gate, now, &p.to_scheduler_offer()))
                        .unwrap_or(false),
                    CheckOutcome::NotModified { .. } => should_probe_external_presentation(core, core.gate, now),
                    _ => false,
                };
                if should_probe {
                    core.gate.presentation = to_gate_presentation(probe.probe());
                }
            }
            let eff = reduce(core, Event::CheckFinished { check_id, outcome }, now.clone());
            execute_effects(app, probe, core, ctx, eff, now);
        }
        CoordMsg::ShowWindowResult { ticket, shown, blocked_gate } => {
            if shown {
                record_update_action(app, "popup_shown", false, update_telemetry_channel(core, ctx), None);
            }
            let eff = reduce(core, Event::ShowWindowResult { ticket, shown, blocked_gate }, now.clone());
            execute_effects(app, probe, core, ctx, eff, now);
        }
        #[cfg(all(windows, feature = "exe-updater"))]
        CoordMsg::ServerRateLimitHint { status, retry_after_secs } => {
            let base = retry_after_secs.unwrap_or(120).clamp(1, 86_400);
            let jitter = core.rand_range_inclusive(10, 60);
            let wait_secs = base.saturating_add(jitter);
            core.server_backoff_until_mono_ms = Some(now.clock.mono_ms.saturating_add(wait_secs.saturating_mul(1000)));
            core.retry_not_before_unix = now.clock.unix_secs.saturating_add(wait_secs);
            log::warn!("event=preapply_rate_limited status={status} wait_secs={wait_secs}");
            ctx.last_check_state.last_success_utc = core.last_success_unix;
            ctx.last_check_state.retry_not_before_utc = core.retry_not_before_unix;
            let _ = state_file::save_atomic(&ctx.state_file_path, &ctx.last_check_state, ctx.readonly);
        }
        CoordMsg::RequestTransfer { expected_offer_id } => {
            record_update_action(app, "install_started", true, update_telemetry_channel(core, ctx), None);
            let target_id = expected_offer_id.unwrap_or_default();
            let eff = reduce(core, Event::RequestTransfer { expected_offer_id: target_id }, now.clone());
            execute_effects(app, probe, core, ctx, eff, now);
        }
        CoordMsg::CancelTransfer => {
            let eff = reduce(core, Event::CancelTransfer, now.clone());
            execute_effects(app, probe, core, ctx, eff, now);
        }
        CoordMsg::TransferProgress {
            job_id,
            progress,
            verifying,
        } => {
            if let OfferLifecycle::Downloading { job_id: cur_id, offer } | OfferLifecycle::Verifying { job_id: cur_id, offer } = &mut core.offer {
                if *cur_id == job_id {
                    let offer_clone = offer.clone();
                    if verifying && matches!(core.offer, OfferLifecycle::Downloading { .. }) {
                        core.offer = OfferLifecycle::Verifying { job_id, offer: offer_clone };
                        core.revision += 1;
                    }
                    if let Some(payload) = &ctx.current_offer {
                        let status = if verifying || matches!(core.offer, OfferLifecycle::Verifying { .. }) {
                            "verifying"
                        } else {
                            "downloading"
                        };
                        let lang = app.state::<Ink>().lock().lang();
                        let snap = payload.make_snapshot(core.revision, &ctx.current_version, lang, status, progress, None);
                        publish(app, core.revision, Some(snap));
                    }
                }
            }
        }
        CoordMsg::TransferFinished {
            job_id,
            outcome,
            artifact,
        } if ctx.prefetch_jobs.contains(&job_id) && core.offer.active_transfer_job() != Some(job_id) => {
            // 미리 받기 결과: 화면·실패 통계에 드러내지 않는다. 지금 후보의 작업이 검증까지 끝났을 때만 쓴다.
            ctx.prefetch_jobs.retain(|j| *j != job_id);
            if ctx.transfer_cancel.as_ref().is_some_and(|(id, _)| *id == job_id) {
                ctx.transfer_cancel = None;
            }
            let current = matches!(core.prefetch, Prefetch::Running { job_id: j, .. } if j == job_id);
            let ready = current && matches!(outcome, TransferOutcome::Ready) && artifact.is_some();
            if ready {
                ctx.staged_artifact = artifact;
            } else {
                discard_prefetched(artifact);
            }
            let eff = reduce(core, Event::PrefetchFinished { job_id, ready }, now.clone());
            execute_effects(app, probe, core, ctx, eff, now);
        }
        CoordMsg::TransferFinished {
            job_id,
            outcome,
            artifact,
        } => {
            ctx.prefetch_jobs.retain(|j| *j != job_id);
            if core.offer.active_transfer_job() == Some(job_id) {
                match &outcome {
                    TransferOutcome::Ready => {
                        ctx.staged_artifact = artifact;
                    }
                    TransferOutcome::Error {
                        retry: super::scheduler::RetryAction::Reapply,
                        ..
                    } => {
                        ctx.staged_artifact = artifact;
                    }
                    _ => {
                        ctx.staged_artifact = None;
                    }
                }
                if ctx.transfer_cancel.as_ref().is_some_and(|(id, _)| *id == job_id) {
                    ctx.transfer_cancel = None;
                }
            }
            if matches!(outcome, TransferOutcome::Ready) && should_probe_external_presentation(core, core.gate, now) {
                core.gate.locked_or_secure = os_locked_or_secure();
                core.gate.presentation = to_gate_presentation(probe.probe());
            }
            match &outcome {
                TransferOutcome::PortableCompleted => {
                    record_update_action(app, "install_launched", false, update_telemetry_channel(core, ctx), None);
                }
                TransferOutcome::Error { step, .. } => {
                    let code = match step {
                        Step::Download => "download",
                        Step::Verify => "verify",
                        Step::Apply => "apply",
                    };
                    record_update_action(app, "install_failed", false, update_telemetry_channel(core, ctx), Some(code));
                }
                _ => {}
            }
            let eff = reduce(core, Event::TransferFinished { job_id, outcome }, now.clone());
            execute_effects(app, probe, core, ctx, eff, now);
        }
        CoordMsg::RequestRelaunch { expected_offer_id } => {
            let target_id = expected_offer_id.unwrap_or_default();
            let eff = reduce(core, Event::RequestRelaunch { expected_offer_id: target_id }, now.clone());
            execute_effects(app, probe, core, ctx, eff, now);
        }
        CoordMsg::ApplyFinished {
            job_id,
            outcome,
            superseded_payload,
            persisted_release_seq,
        } => {
            let ch = update_telemetry_channel(core, ctx);
            if let Some((action, error_code)) = apply_finished_telemetry(&outcome) {
                record_update_action(app, action, false, ch, error_code);
            }
            if let Some(seq) = persisted_release_seq {
                ctx.persisted_release_seq = ctx.persisted_release_seq.max(seq);
            }
            if matches!(
                &outcome,
                ApplyOutcome::Withdrawn { .. }
                    | ApplyOutcome::Failed {
                        retry: super::scheduler::RetryAction::Redownload,
                        ..
                    }
            ) {
                ctx.staged_artifact = None;
            }
            if matches!(&outcome, ApplyOutcome::Withdrawn { .. }) {
                ctx.current_offer = None;
            }
            if matches!(&outcome, ApplyOutcome::Superseded { .. }) {
                ctx.staged_artifact = None;
                if let Some(new_payload) = superseded_payload {
                    ctx.current_offer = Some(new_payload);
                }
            }
            let eff = reduce(core, Event::ApplyFinished { job_id, outcome }, now.clone());
            execute_effects(app, probe, core, ctx, eff, now);
        }
        CoordMsg::HidePopup => {
            let eff = reduce(core, Event::HidePopup, now.clone());
            execute_effects(app, probe, core, ctx, eff, now);
        }
        CoordMsg::SnoozeToday => {
            record_update_action(app, "snoozed", true, update_telemetry_channel(core, ctx), None);
            let eff = reduce(core, Event::SnoozeToday, now.clone());
            execute_effects(app, probe, core, ctx, eff, now);
        }
        CoordMsg::OpenManualWindow => {
            let eff = reduce(core, Event::OpenManualWindow, now.clone());
            execute_effects(app, probe, core, ctx, eff, now);
        }
        CoordMsg::UserReturn => {
            let eff = reduce(core, Event::UserReturn, now.clone());
            execute_effects(app, probe, core, ctx, eff, now);
        }
        CoordMsg::OpenReleaseNotes => {
            if let Some(payload) = &ctx.current_offer {
                record_update_action(app, "release_notes", true, update_telemetry_channel(core, ctx), None);
                if let Err(e) = open_external_url(payload.release_url()) {
                    log::warn!("event=open_release_notes outcome=failed err={}", e.chars().count());
                }
            }
        }
        CoordMsg::ShutdownBegin => {
            ctx.check_cancel.store(true, Ordering::Release);
            if let Some((_, tok)) = &ctx.transfer_cancel {
                tok.store(true, Ordering::Release);
            }
            let eff = reduce(core, Event::Shutdown, now.clone());
            execute_effects(app, probe, core, ctx, eff, now);
        }
    }
}

fn update_telemetry_channel(core: &SchedulerCore, ctx: &RuntimeContext) -> &'static str {
    match core.platform {
        PlatformKind::MacOs => "mac-app",
        PlatformKind::Windows => {
            if ctx
                .current_offer
                .as_ref()
                .is_some_and(|p| p.to_scheduler_offer().action_kind == super::scheduler::OfferActionKind::DownloadPortable)
            {
                "win-portable"
            } else {
                "win-nsis"
            }
        }
    }
}

fn apply_finished_telemetry(outcome: &ApplyOutcome) -> Option<(&'static str, Option<&'static str>)> {
    match outcome {
        // LaunchedExit는 app.exit(0) 직전에 먼저 기록해 종료 flush와 경합하지 않는다.
        // 설치 프로그램을 실행·넘겨준 순간이라 "성공"이 아니라 "실행"이다. 실제 설치 확인은 재시작 판정(install_verified)이 남긴다.
        ApplyOutcome::PortableCompleted => Some(("install_launched", None)),
        ApplyOutcome::Failed { .. } => Some(("install_failed", Some("apply"))),
        _ => None,
    }
}

pub(super) fn record_update_action<R: Runtime>(
    app: &AppHandle<R>,
    action: &'static str,
    counts_as_activity: bool,
    update_channel: &'static str,
    error_code: Option<&'static str>,
) {
    record_update_action_with(app, action, counts_as_activity, update_channel, error_code, &[]);
}

/// 스케줄러가 남긴 통계를 `update_action` 행동 이름과 속성(`reason`·`waited_bucket`)으로 옮긴다.
fn update_action_record_parts(rec: UpdateActionRecord) -> (&'static str, Option<(&'static str, &'static str)>) {
    match rec {
        UpdateActionRecord::PopupDeferred { reason } => ("popup_deferred", Some(("reason", reason))),
        UpdateActionRecord::PopupResumed { waited_bucket } => ("popup_resumed", Some(("waited_bucket", waited_bucket))),
        UpdateActionRecord::PrefetchReady => ("prefetch_ready", None),
    }
}

/// 데이터 요금이 붙는 연결(계량·저데이터)인지. 판정할 수 없으면 계량이 아닌 것으로 본다.
#[cfg(all(windows, feature = "exe-updater"))]
fn on_metered_connection() -> bool {
    ink_platform_windows::updater::is_metered_connection()
}

#[cfg(target_os = "macos")]
fn on_metered_connection() -> bool {
    ink_platform_macos::updater::is_metered_connection()
}

/// 쓰지 않을 미리 받기 결과를 버린다(Windows 설치 파일은 지운다).
fn discard_prefetched(artifact: Option<PlatformArtifact>) {
    #[cfg(all(windows, feature = "exe-updater"))]
    if let Some(PlatformArtifact::Windows(path)) = artifact {
        let _ = std::fs::remove_file(path);
    }
    #[cfg(not(all(windows, feature = "exe-updater")))]
    drop(artifact);
}

/// `update_action` 한 건에 열거형 문자열 속성을 더해 기록한다.
pub(super) fn record_update_action_with<R: Runtime>(
    app: &AppHandle<R>,
    action: &'static str,
    counts_as_activity: bool,
    update_channel: &'static str,
    error_code: Option<&'static str>,
    extra: &[(&'static str, &'static str)],
) {
    let mut ev = if counts_as_activity {
        ink_app::TelemetryEvent::activity("update_action", Some("system_ui"))
    } else {
        ink_app::TelemetryEvent::passive("update_action", Some("system_ui"))
    }
    .prop("action", action)
    .prop("update_channel", update_channel);
    if let Some(code) = error_code {
        ev = ev.prop("error_code", code);
    }
    for (key, value) in extra {
        ev = ev.prop(key, *value);
    }
    crate::telemetry::record_app(app, ev);
}

fn build_current_snapshot<R: Runtime>(app: &AppHandle<R>, core: &SchedulerCore, ctx: &RuntimeContext) -> Option<UpdateSnapshot> {
    let payload = ctx.current_offer.as_ref()?;
    let lang = app.state::<Ink>().lock().lang();
    match &core.offer {
        OfferLifecycle::Empty | OfferLifecycle::Completed(_) => None,
        OfferLifecycle::Available(_) => Some(payload.make_snapshot(core.revision, &ctx.current_version, lang, "available", UpdateProgress::default(), None)),
        OfferLifecycle::Downloading { .. } => Some(payload.make_snapshot(core.revision, &ctx.current_version, lang, "downloading", UpdateProgress::default(), None)),
        OfferLifecycle::Verifying { .. } => Some(payload.make_snapshot(
            core.revision,
            &ctx.current_version,
            lang,
            "verifying",
            UpdateProgress {
                percent: 100,
                ..Default::default()
            },
            None,
        )),
        OfferLifecycle::Ready { .. } => Some(payload.make_snapshot(
            core.revision,
            &ctx.current_version,
            lang,
            "ready",
            UpdateProgress {
                percent: 100,
                ..Default::default()
            },
            None,
        )),
        OfferLifecycle::Applying { .. } => Some(payload.make_snapshot(
            core.revision,
            &ctx.current_version,
            lang,
            "applying",
            UpdateProgress {
                percent: 100,
                ..Default::default()
            },
            None,
        )),
        OfferLifecycle::Error { step, message, .. } => {
            let step_str = match step {
                Step::Download => "download",
                Step::Verify => "verify",
                Step::Apply => "apply",
            };
            let pct = if matches!(step, Step::Verify | Step::Apply) { 100 } else { 0 };
            Some(payload.make_snapshot(
                core.revision,
                &ctx.current_version,
                lang,
                "error",
                UpdateProgress {
                    percent: pct,
                    ..Default::default()
                },
                Some(UpdateError {
                    step: step_str.into(),
                    message: super::scheduler::localize_error_message(lang, message),
                }),
            ))
        }
    }
}

fn execute_effects<R: Runtime>(
    app: &AppHandle<R>,
    probe: &Arc<dyn PresentationProbe>,
    core: &mut SchedulerCore,
    ctx: &mut RuntimeContext,
    effects: Vec<Effect>,
    now: &ClockAndDate,
) {
    for eff in effects {
        match eff {
            Effect::RunCheck { check_id, mode, trigger } => {
                ctx.check_cancel = Arc::new(AtomicBool::new(false));
                let cancel = ctx.check_cancel.clone();
                let app_h = app.clone();
                let current_ver = ctx.current_version.clone();
                let last_seq = core.last_release_seq;
                let auto_flag = trigger == CheckTrigger::Manual || core.auto_enabled;
                if let Err(err) = std::thread::Builder::new()
                    .name(format!("ink-upd-chk-{}", check_id.0))
                    .spawn(move || {
                        struct CheckPanicGuard {
                            check_id: CheckId,
                        }
                        impl Drop for CheckPanicGuard {
                            fn drop(&mut self) {
                                if std::thread::panicking() {
                                    push_msg(CoordMsg::CheckFinished {
                                        check_id: self.check_id,
                                        outcome: CheckOutcome::Error {
                                            http_status: None,
                                            retryable: true,
                                        },
                                        offer_payload: None,
                                    });
                                }
                            }
                        }
                        let _guard = CheckPanicGuard { check_id };
                        run_check_worker(&app_h, check_id, mode, auto_flag, &current_ver, last_seq, cancel);
                    })
                {
                    log::warn!("event=check_spawn outcome=failed err={}", err.to_string().chars().count());
                    push_msg(CoordMsg::CheckFinished {
                        check_id,
                        outcome: CheckOutcome::Error {
                            http_status: None,
                            retryable: true,
                        },
                        offer_payload: None,
                    });
                }
            }
            Effect::CancelCheck { .. } => {
                ctx.check_cancel.store(true, Ordering::Release);
            }
            Effect::ShowWindow { offer_id, ticket, focus } => {
                if let Some(snap) = build_current_snapshot(app, core, ctx) {
                    publish(app, core.revision, Some(snap));
                }
                super::open_window_with_focus(app, offer_id, ticket, focus, probe.clone());
            }
            Effect::HideWindow => {
                super::hide_window_only(app);
            }
            Effect::StartDownload { job_id, .. } => {
                let Some(payload) = ctx.current_offer.clone() else { continue };
                let cancel = Arc::new(AtomicBool::new(false));
                ctx.transfer_cancel = Some((job_id, cancel.clone()));
                let app_h = app.clone();
                let abort_message = tr(app, "update.error.downloadAborted");
                if let Err(err) = std::thread::Builder::new()
                    .name(format!("ink-upd-dl-{}", job_id.0))
                    .spawn(move || {
                        struct TransferPanicGuard {
                            job_id: JobId,
                            abort_message: String,
                        }
                        impl Drop for TransferPanicGuard {
                            fn drop(&mut self) {
                                if std::thread::panicking() {
                                    push_msg(CoordMsg::TransferFinished {
                                        job_id: self.job_id,
                                        outcome: TransferOutcome::Error {
                                            step: Step::Download,
                                            retry: super::scheduler::RetryAction::Redownload,
                                            message: std::mem::take(&mut self.abort_message),
                                        },
                                        artifact: None,
                                    });
                                }
                            }
                        }
                        let _guard = TransferPanicGuard { job_id, abort_message };
                        run_transfer_worker(&app_h, job_id, payload, cancel);
                    })
                {
                    log::warn!("event=transfer_spawn outcome=failed err={}", err.to_string().chars().count());
                    push_msg(CoordMsg::TransferFinished {
                        job_id,
                        outcome: TransferOutcome::Error {
                            step: Step::Download,
                            retry: super::scheduler::RetryAction::Redownload,
                            message: tr(app, "update.error.downloadSpawn"),
                        },
                        artifact: None,
                    });
                }
            }
            Effect::StartPrefetch { job_id, .. } => {
                let finish_skipped = move || {
                    push_msg(CoordMsg::TransferFinished {
                        job_id,
                        outcome: TransferOutcome::Cancelled,
                        artifact: None,
                    })
                };
                ctx.prefetch_jobs.push(job_id);
                let Some(payload) = ctx.current_offer.clone() else {
                    finish_skipped();
                    continue;
                };
                let cancel = Arc::new(AtomicBool::new(false));
                ctx.transfer_cancel = Some((job_id, cancel.clone()));
                let app_h = app.clone();
                let abort_message = tr(app, "update.error.downloadAborted");
                let spawned = std::thread::Builder::new().name(format!("ink-upd-pre-{}", job_id.0)).spawn(move || {
                    // 사용자가 받기를 이어받은 뒤 작업이 죽어도 화면이 "받는 중"에 멈추지 않게 실패로 끝낸다.
                    struct PrefetchPanicGuard {
                        job_id: JobId,
                        abort_message: String,
                    }
                    impl Drop for PrefetchPanicGuard {
                        fn drop(&mut self) {
                            if std::thread::panicking() {
                                push_msg(CoordMsg::TransferFinished {
                                    job_id: self.job_id,
                                    outcome: TransferOutcome::Error {
                                        step: Step::Download,
                                        retry: super::scheduler::RetryAction::Redownload,
                                        message: std::mem::take(&mut self.abort_message),
                                    },
                                    artifact: None,
                                });
                            }
                        }
                    }
                    let _guard = PrefetchPanicGuard { job_id, abort_message };
                    // 데이터 요금이 붙는 연결이면 미리 받지 않는다 — 누를 때 받는 지금 흐름으로 돌아간다.
                    if on_metered_connection() {
                        finish_skipped();
                        return;
                    }
                    run_transfer_worker(&app_h, job_id, payload, cancel);
                });
                if let Err(err) = spawned {
                    log::warn!("event=prefetch_spawn outcome=failed err={}", err.to_string().chars().count());
                    finish_skipped();
                }
            }
            Effect::CancelTransfer { job_id } => {
                if let Some((cur, tok)) = &ctx.transfer_cancel {
                    if *cur == job_id {
                        tok.store(true, Ordering::Release);
                    }
                }
            }
            Effect::ApplyReady { job_id, .. } => {
                run_apply_worker(
                    app,
                    job_id,
                    ctx.current_version.clone(),
                    core.last_release_seq,
                    ctx.readonly,
                    ctx.current_offer.clone(),
                    ctx.staged_artifact.clone(),
                );
            }
            Effect::PublishSnapshot => {
                let snap = build_current_snapshot(app, core, ctx);
                publish(app, core.revision, snap);
            }
            Effect::FinishManualChecks { request_ids, reason } => {
                let reason_str = reason.as_wire_str().to_string();
                let retry_secs = match reason {
                    ManualFinishReason::RateLimited { retry_after_secs } => Some(retry_after_secs),
                    _ => None,
                };
                for rid in request_ids {
                    super::record_and_emit_check_finished(
                        app,
                        UpdateCheckFinishedPayload {
                            request_id: rid,
                            outcome: reason_str.clone(),
                            retry_after_secs: retry_secs,
                        },
                    );
                }
                match reason {
                    ManualFinishReason::Latest => island(app, IslandEvent::new(IslandKind::Info, tr(app, "update.latest"))),
                    ManualFinishReason::Failed => island(app, IslandEvent::new(IslandKind::Problem, tr(app, "update.failed"))),
                    ManualFinishReason::RateLimited { .. } => island(app, IslandEvent::new(IslandKind::Info, tr(app, "update.failed"))),
                    _ => {}
                }
            }
            Effect::SaveStateFile {
                last_success_unix,
                retry_not_before_unix,
            } => {
                ctx.last_check_state.last_success_utc = last_success_unix;
                ctx.last_check_state.retry_not_before_utc = retry_not_before_unix;
                let _ = state_file::save_atomic(&ctx.state_file_path, &ctx.last_check_state, ctx.readonly);
            }
            Effect::SaveReleaseSeq(seq) => {
                if !ctx.readonly
                    && seq > ctx.persisted_release_seq
                    && super::save_update_record_off_lock(app, ink_app::package::UpdateRecord::LastReleaseSeq(seq)).is_ok()
                {
                    ctx.persisted_release_seq = seq;
                }
            }
            Effect::SaveSnooze(value) => {
                let _ = super::save_update_record_off_lock(app, ink_app::package::UpdateRecord::Snooze(value));
            }
            Effect::RecordAction(rec) => {
                let (action, extra) = update_action_record_parts(rec);
                record_update_action_with(app, action, false, update_telemetry_channel(core, ctx), None, extra.as_slice());
            }
            Effect::ProbePresentation => {
                let next_gate = GateSnapshot {
                    presentation: to_gate_presentation(probe.probe()),
                    locked_or_secure: os_locked_or_secure(),
                    ..core.gate
                };
                let eff2 = reduce(core, Event::GateChanged { gate: next_gate }, now.clone());
                execute_effects(app, probe, core, ctx, eff2, now);
            }
            Effect::LogEvent {
                event,
                outcome,
                check_id,
                job_id,
                http,
            } => {
                // R-LOG-1 PII-0 구조화 로그: 열거값과 수치만 출력
                let mut line = format!(
                    "event={event} platform={} channel={} outcome={outcome}",
                    ctx.platform_label(),
                    ctx.channel_label()
                );
                if let Some(cid) = check_id {
                    line.push_str(&format!(" check_id={cid}"));
                }
                if let Some(jid) = job_id {
                    line.push_str(&format!(" job_id={jid}"));
                }
                if let Some(code) = http {
                    line.push_str(&format!(" http={code}"));
                }
                log::info!("{line}");
            }
        }
    }
}

fn run_check_worker<R: Runtime>(
    _app: &AppHandle<R>,
    check_id: CheckId,
    mode: FetchMode,
    allow_run: bool,
    current_ver: &str,
    last_seq: u64,
    cancel: Arc<AtomicBool>,
) {
    let enabled_fn = || allow_run && !cancel.load(Ordering::Acquire) && !STOPPING.load(Ordering::Acquire);

    #[cfg(all(windows, feature = "exe-updater"))]
    {
        use ink_platform_windows::{time, updater::{self, WinCheckError, WinFeedReply}};
        let now_u = time::unix_now();
        let (outcome, payload) = match updater::check_metadata_v2(current_ver, last_seq, mode == FetchMode::Conditional, enabled_fn) {
            Ok(WinFeedReply::NotModified { validated, http_status }) => {
                let payload = validated.offer.map(|o| PlatformOffer::Windows(Arc::new(o)));
                let offer = payload.as_ref().map(PlatformOffer::to_scheduler_offer);
                (
                    CheckOutcome::NotModified {
                        release_seq: validated.release_seq,
                        offer,
                        http_status,
                    },
                    payload,
                )
            }
            Ok(WinFeedReply::Fresh { validated, http_status }) => {
                let payload = validated.offer.map(|o| PlatformOffer::Windows(Arc::new(o)));
                let offer = payload.as_ref().map(PlatformOffer::to_scheduler_offer);
                (
                    CheckOutcome::Fresh {
                        release_seq: validated.release_seq,
                        offer,
                        http_status,
                    },
                    payload,
                )
            }
            Err(WinCheckError::RateLimited { status, retry_after, date }) => {
                let secs = parse_retry_after(retry_after.as_deref(), date.as_deref(), now_u);
                (CheckOutcome::RateLimited { status, retry_after_secs: secs }, None)
            }
            Err(WinCheckError::InvalidFeed(_)) => (
                CheckOutcome::Error {
                    http_status: None,
                    retryable: false,
                },
                None,
            ),
            Err(WinCheckError::Transport { status, .. }) => (
                CheckOutcome::Error {
                    http_status: status,
                    retryable: true,
                },
                None,
            ),
            Err(WinCheckError::Cancelled) => (CheckOutcome::Cancelled, None),
        };
        push_msg(CoordMsg::CheckFinished {
            check_id,
            outcome,
            offer_payload: payload,
        });
    }

    #[cfg(target_os = "macos")]
    {
        use ink_platform_macos::updater::{self, MacCheckError, MacFeedReply};
        let _ = last_seq;
        let now_u = unix_now();
        let (feed_url, allow_local) = match updater::resolve_feed_url() {
            Ok(v) => v,
            Err(_) => {
                push_msg(CoordMsg::CheckFinished {
                    check_id,
                    outcome: CheckOutcome::Error {
                        http_status: None,
                        retryable: false,
                    },
                    offer_payload: None,
                });
                return;
            }
        };
        let (outcome, payload) = match updater::check_metadata_v2_conditional(
            &feed_url,
            current_ver,
            allow_local,
            mode == FetchMode::Conditional,
            &enabled_fn,
        ) {
            Ok(MacFeedReply::NotModified { offer: maybe_feed, http_status }) => {
                let payload = maybe_feed.map(|f| PlatformOffer::Mac(Arc::new(f)));
                let offer = payload.as_ref().map(PlatformOffer::to_scheduler_offer);
                (
                    CheckOutcome::NotModified {
                        release_seq: 0,
                        offer,
                        http_status,
                    },
                    payload,
                )
            }
            Ok(MacFeedReply::Fresh { offer: Some(feed), http_status }) => {
                let payload = PlatformOffer::Mac(Arc::new(feed));
                let offer = payload.to_scheduler_offer();
                (
                    CheckOutcome::Fresh {
                        release_seq: 0,
                        offer: Some(offer),
                        http_status,
                    },
                    Some(payload),
                )
            }
            Ok(MacFeedReply::Fresh { offer: None, http_status }) => (
                CheckOutcome::Fresh {
                    release_seq: 0,
                    offer: None,
                    http_status,
                },
                None,
            ),
            Err(MacCheckError::RateLimited { status, retry_after, date }) => {
                let secs = parse_retry_after(retry_after.as_deref(), date.as_deref(), now_u);
                (CheckOutcome::RateLimited { status, retry_after_secs: secs }, None)
            }
            Err(MacCheckError::InvalidFeed(_)) => (
                CheckOutcome::Error {
                    http_status: None,
                    retryable: false,
                },
                None,
            ),
            Err(MacCheckError::Transport { status, .. }) => (
                CheckOutcome::Error {
                    http_status: status,
                    retryable: true,
                },
                None,
            ),
            Err(MacCheckError::Cancelled) => (CheckOutcome::Cancelled, None),
        };
        push_msg(CoordMsg::CheckFinished {
            check_id,
            outcome,
            offer_payload: payload,
        });
    }
}

fn run_transfer_worker<R: Runtime>(app: &AppHandle<R>, job_id: JobId, payload: PlatformOffer, cancel: Arc<AtomicBool>) {
    let last_sent = Mutex::new(Instant::now());
    let emit_progress = |progress: UpdateProgress, verifying: bool| {
        let should_send = if verifying {
            true
        } else if let Ok(mut g) = last_sent.lock() {
            if g.elapsed() >= Duration::from_millis(200) {
                *g = Instant::now();
                true
            } else {
                false
            }
        } else {
            false
        };
        if should_send {
            push_msg(CoordMsg::TransferProgress {
                job_id,
                progress,
                verifying,
            });
        }
    };

    match payload {
        #[cfg(all(windows, feature = "exe-updater"))]
        PlatformOffer::Windows(offered) => {
            let cb = |p: UpdateProgress, v: bool| emit_progress(p, v);
            match super::windows::download_and_verify_sync(app, offered, cancel, &cb) {
                Ok((outcome, path)) => push_msg(CoordMsg::TransferFinished {
                    job_id,
                    outcome,
                    artifact: path.map(PlatformArtifact::Windows),
                }),
                Err(msg) => push_msg(CoordMsg::TransferFinished {
                    job_id,
                    outcome: TransferOutcome::Error {
                        step: Step::Download,
                        retry: super::scheduler::RetryAction::Redownload,
                        message: msg,
                    },
                    artifact: None,
                }),
            }
        }
        #[cfg(target_os = "macos")]
        PlatformOffer::Mac(feed) => {
            use ink_platform_macos::updater;
            let (Some(bundle), Ok(cache)) = (updater::current_bundle(), app.path().app_cache_dir()) else {
                push_msg(CoordMsg::TransferFinished {
                    job_id,
                    outcome: TransferOutcome::Error {
                        step: Step::Download,
                        retry: super::scheduler::RetryAction::Redownload,
                        message: tr(app, "update.devBundle"),
                    },
                    artifact: None,
                });
                return;
            };
            let verify_phase = Arc::new(AtomicBool::new(false));
            let vp2 = verify_phase.clone();
            let res = updater::stage_with_progress_cancellable(
                &feed,
                &bundle,
                &cache,
                &|| !cancel.load(Ordering::Acquire) && !STOPPING.load(Ordering::Acquire),
                |p| {
                    emit_progress(
                        UpdateProgress {
                            percent: p.percent,
                            downloaded_bytes: p.downloaded_bytes,
                            total_bytes: p.total_bytes,
                            speed_bytes_per_sec: p.speed_bytes_per_sec,
                            eta_seconds: p.eta_seconds,
                        },
                        false,
                    );
                },
                || {
                    vp2.store(true, Ordering::Release);
                    emit_progress(
                        UpdateProgress {
                            percent: 100,
                            downloaded_bytes: feed.size_bytes.unwrap_or(0),
                            total_bytes: feed.size_bytes.unwrap_or(0),
                            speed_bytes_per_sec: 0,
                            eta_seconds: None,
                        },
                        true,
                    );
                },
            );
            if cancel.load(Ordering::Acquire) {
                push_msg(CoordMsg::TransferFinished {
                    job_id,
                    outcome: TransferOutcome::Cancelled,
                    artifact: None,
                });
                return;
            }
            match res {
                Ok(staged) => push_msg(CoordMsg::TransferFinished {
                    job_id,
                    outcome: TransferOutcome::Ready,
                    artifact: Some(PlatformArtifact::Mac(staged)),
                }),
                Err(msg) => {
                    let step = if verify_phase.load(Ordering::Acquire) { Step::Verify } else { Step::Download };
                    push_msg(CoordMsg::TransferFinished {
                        job_id,
                        outcome: TransferOutcome::Error {
                            step,
                            retry: super::scheduler::RetryAction::Redownload,
                            message: msg,
                        },
                        artifact: None,
                    });
                }
            }
        }
    }
}

fn run_apply_worker<R: Runtime>(
    app: &AppHandle<R>,
    job_id: JobId,
    current_version: String,
    last_release_seq: u64,
    readonly: bool,
    offer: Option<PlatformOffer>,
    artifact: Option<PlatformArtifact>,
) {
    #[cfg(not(all(windows, feature = "exe-updater")))]
    let _ = (&current_version, last_release_seq, readonly);

    let dispatch_main = move |app: &AppHandle<R>, offer: Option<PlatformOffer>, artifact: Option<PlatformArtifact>, persisted_seq: Option<u64>| {
        let h = app.clone();
        if app
            .run_on_main_thread(move || {
                let outcome = match (offer, artifact) {
                    #[cfg(all(windows, feature = "exe-updater"))]
                    (Some(PlatformOffer::Windows(offered)), Some(PlatformArtifact::Windows(path))) => {
                        super::windows::apply_ready_on_main(&h, offered, Some(path))
                    }
                    #[cfg(all(windows, feature = "exe-updater"))]
                    (Some(PlatformOffer::Windows(offered)), None) => super::windows::apply_ready_on_main(&h, offered, None),
                    #[cfg(target_os = "macos")]
                    (Some(PlatformOffer::Mac(_)), Some(PlatformArtifact::Mac(staged))) => {
                        use ink_platform_macos::updater;
                        // P0 #3: 메인 스레드 교체 직전 판서·녹화 활성 상태를 반드시 검사한다.
                        if h.state::<Ink>().lock().has_active_session_or_recording() {
                            island(&h, IslandEvent::new(IslandKind::Info, tr(&h, "update.busyKeepReady")));
                            ApplyOutcome::BusyKeepReady
                        } else if let Some(bundle) = updater::current_bundle() {
                            match updater::install(&staged, &bundle) {
                                Ok(()) => {
                                    // app.exit(0)이 텔레메트리 flush_shutdown을 바로 트리거하므로 종료 직전에 먼저 기록한다.
                                    record_update_action(&h, "install_launched", false, "mac-app", None);
                                    crate::clipboard_vault::mark_update_handoff(&h);
                                    h.exit(0);
                                    ApplyOutcome::LaunchedExit
                                }
                                Err(e) => {
                                    island(&h, IslandEvent::new(IslandKind::Problem, tr(&h, "update.installFailed")));
                                    let needs_redownload = !staged.app.exists()
                                        || e.contains("signature")
                                        || e.contains("identifier")
                                        || e.contains("version");
                                    ApplyOutcome::Failed {
                                        message: e,
                                        retry: if needs_redownload {
                                            super::scheduler::RetryAction::Redownload
                                        } else {
                                            super::scheduler::RetryAction::Reapply
                                        },
                                    }
                                }
                            }
                        } else {
                            ApplyOutcome::Failed {
                                message: tr(&h, "update.devBundle"),
                                retry: super::scheduler::RetryAction::OpenRelease,
                            }
                        }
                    }
                    _ => ApplyOutcome::Failed {
                        message: tr(&h, "update.error.noOffer"),
                        retry: super::scheduler::RetryAction::Redownload,
                    },
                };
                push_msg(CoordMsg::ApplyFinished {
                    job_id,
                    outcome,
                    superseded_payload: None,
                    persisted_release_seq: persisted_seq,
                });
            })
            .is_err()
        {
            push_msg(CoordMsg::ApplyFinished {
                job_id,
                outcome: ApplyOutcome::Failed {
                    message: tr(app, "update.error.applyStart"),
                    retry: super::scheduler::RetryAction::Reapply,
                },
                superseded_payload: None,
                persisted_release_seq: persisted_seq,
            });
        }
    };

    #[cfg(all(windows, feature = "exe-updater"))]
    {
        if let Some(PlatformOffer::Windows(offered)) = offer.clone() {
            let app_bg = app.clone();
            let preapply_lang = crate::lang_of(app);
            if std::thread::Builder::new()
                .name(format!("ink-upd-preapply-{}", job_id.0))
                .spawn(move || {
                    let check = super::windows::verify_ready_before_apply(
                        &current_version,
                        last_release_seq,
                        &offered,
                        preapply_lang,
                        &|| !STOPPING.load(Ordering::Acquire),
                    );
                    match check {
                        super::windows::PreApplyCheck::Valid { release_seq } => {
                            let mut saved_seq = None;
                            if !readonly && release_seq > last_release_seq {
                                if super::save_update_record_off_lock(&app_bg, ink_app::package::UpdateRecord::LastReleaseSeq(release_seq))
                                    .is_err()
                                {
                                    push_msg(CoordMsg::ApplyFinished {
                                        job_id,
                                        outcome: ApplyOutcome::Failed {
                                            message: crate::tr_for(preapply_lang, "update.error.saveSeqInstall"),
                                            retry: super::scheduler::RetryAction::Reapply,
                                        },
                                        superseded_payload: None,
                                        persisted_release_seq: None,
                                    });
                                    return;
                                }
                                saved_seq = Some(release_seq);
                            }
                            dispatch_main(&app_bg, Some(PlatformOffer::Windows(offered)), artifact, saved_seq);
                        }
                        super::windows::PreApplyCheck::Withdrawn { release_seq } => {
                            let mut saved_seq = None;
                            if !readonly
                                && release_seq > last_release_seq
                                && super::save_update_record_off_lock(&app_bg, ink_app::package::UpdateRecord::LastReleaseSeq(release_seq))
                                    .is_ok()
                            {
                                saved_seq = Some(release_seq);
                            }
                            if let Some(PlatformArtifact::Windows(ref path)) = artifact {
                                let _ = std::fs::remove_file(path);
                            }
                            push_msg(CoordMsg::ApplyFinished {
                                job_id,
                                outcome: ApplyOutcome::Withdrawn { release_seq },
                                superseded_payload: None,
                                persisted_release_seq: saved_seq,
                            });
                        }
                        super::windows::PreApplyCheck::Superseded { release_seq, offer: new_off } => {
                            let mut saved_seq = None;
                            if !readonly && release_seq > last_release_seq {
                                if super::save_update_record_off_lock(&app_bg, ink_app::package::UpdateRecord::LastReleaseSeq(release_seq))
                                    .is_err()
                                {
                                    push_msg(CoordMsg::ApplyFinished {
                                        job_id,
                                        outcome: ApplyOutcome::Failed {
                                            message: crate::tr_for(preapply_lang, "update.error.saveSeqReplace"),
                                            retry: super::scheduler::RetryAction::Reapply,
                                        },
                                        superseded_payload: None,
                                        persisted_release_seq: None,
                                    });
                                    return;
                                }
                                saved_seq = Some(release_seq);
                            }
                            if let Some(PlatformArtifact::Windows(ref path)) = artifact {
                                let _ = std::fs::remove_file(path);
                            }
                            let payload = PlatformOffer::Windows(new_off);
                            let sched_offer = payload.to_scheduler_offer();
                            push_msg(CoordMsg::ApplyFinished {
                                job_id,
                                outcome: ApplyOutcome::Superseded {
                                    release_seq,
                                    offer: sched_offer,
                                },
                                superseded_payload: Some(payload),
                                persisted_release_seq: saved_seq,
                            });
                        }
                        super::windows::PreApplyCheck::RateLimited {
                            status,
                            retry_after,
                            date,
                            message,
                        } => {
                            let secs = parse_retry_after(retry_after.as_deref(), date.as_deref(), unix_now());
                            push_msg(CoordMsg::ServerRateLimitHint {
                                status,
                                retry_after_secs: secs,
                            });
                            push_msg(CoordMsg::ApplyFinished {
                                job_id,
                                outcome: ApplyOutcome::Failed {
                                    message,
                                    retry: super::scheduler::RetryAction::Reapply,
                                },
                                superseded_payload: None,
                                persisted_release_seq: None,
                            });
                        }
                        super::windows::PreApplyCheck::Hold(message) => {
                            push_msg(CoordMsg::ApplyFinished {
                                job_id,
                                outcome: ApplyOutcome::Failed {
                                    message,
                                    retry: super::scheduler::RetryAction::Reapply,
                                },
                                superseded_payload: None,
                                persisted_release_seq: None,
                            });
                        }
                    }
                })
                .is_err()
            {
                push_msg(CoordMsg::ApplyFinished {
                    job_id,
                    outcome: ApplyOutcome::Failed {
                        message: tr(app, "update.error.preapplySpawn"),
                        retry: super::scheduler::RetryAction::Reapply,
                    },
                    superseded_payload: None,
                    persisted_release_seq: None,
                });
            }
            return;
        }
    }

    dispatch_main(app, offer, artifact, None);
}

#[cfg(target_os = "macos")]
fn make_mac_snapshot(
    revision: u64,
    current_version: &str,
    lang: Lang,
    feed: &ink_platform_macos::updater::Feed,
    status: &str,
    progress: UpdateProgress,
    error: Option<UpdateError>,
) -> UpdateSnapshot {
    let (highlights, changes) = feed.notes.split();
    let raw_items = if lang == Lang::En && !feed.note_items_en.is_empty() {
        &feed.note_items_en
    } else {
        &feed.note_items
    };
    let items: Vec<UpdateNoteItem> = raw_items
        .iter()
        .filter(|it| !it.title.trim().is_empty() || !it.summary.trim().is_empty())
        .take(5)
        .map(|it| {
            let cat = it.category.trim().to_ascii_lowercase();
            let norm_cat = match cat.as_str() {
                "feature" | "polish" | "speed" | "fix" => cat,
                _ => "polish".to_string(),
            };
            UpdateNoteItem {
                category: norm_cat,
                title: it.title.trim().to_string(),
                summary: it.summary.trim().to_string(),
            }
        })
        .collect();
    let total_count = feed.total_changes;
    let signature_state = match status {
        "error" => "failed",
        "ready" | "applying" => "verified",
        _ => "trusted",
    };
    let clean_ver = feed.version.trim().trim_start_matches(['v', 'V']);
    let release_url = feed
        .release_url
        .clone()
        .filter(|u| validate_release_url(u))
        .unwrap_or_else(|| format!("https://github.com/djqanrudgns12/screen-ink/releases/tag/v{clean_ver}"));
    let pct = progress.percent;
    UpdateSnapshot {
        revision,
        offer_id: feed.offer_id(),
        action_kind: "install".into(),
        status: status.into(),
        channel: "mac-app".into(),
        current_version: current_version.trim_start_matches(['v', 'V']).into(),
        next_version: clean_ver.into(),
        release_date: feed.release_date.clone(),
        size_bytes: feed.size_bytes,
        signature_state: signature_state.into(),
        release_url: Some(release_url),
        notes: UpdateNotes {
            highlights,
            changes,
            items,
            total_count,
        },
        progress,
        steps: UpdateSteps::for_status(status, pct),
        error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 보류_통계는_행동_이름과_속성_키를_계약대로_옮긴다() {
        assert_eq!(
            update_action_record_parts(UpdateActionRecord::PopupDeferred { reason: "fullscreen" }),
            ("popup_deferred", Some(("reason", "fullscreen")))
        );
        assert_eq!(
            update_action_record_parts(UpdateActionRecord::PopupResumed { waited_bucket: "lt1m" }),
            ("popup_resumed", Some(("waited_bucket", "lt1m")))
        );
        assert_eq!(update_action_record_parts(UpdateActionRecord::PrefetchReady), ("prefetch_ready", None));
    }

    #[test]
    fn apply_finished_텔레메트리는_종료전_기록된_launched_exit를_중복_기록하지_않는다() {
        assert_eq!(apply_finished_telemetry(&ApplyOutcome::LaunchedExit), None);
        assert_eq!(apply_finished_telemetry(&ApplyOutcome::BusyKeepReady), None);
        assert_eq!(apply_finished_telemetry(&ApplyOutcome::PortableCompleted), Some(("install_launched", None)));
        assert_eq!(
            apply_finished_telemetry(&ApplyOutcome::Failed {
                message: "locked".into(),
                retry: super::scheduler::RetryAction::Reapply,
            }),
            Some(("install_failed", Some("apply")))
        );
    }
}
