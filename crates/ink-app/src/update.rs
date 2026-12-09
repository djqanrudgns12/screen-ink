//! Phase 1.5 3축 직교 통합 스케줄러 (`PollState` × `OfferLifecycle` × `PopupState`).
//!
//! - 외부 OS API·HTTP·파일 I/O 호출이 전혀 없는 결정적 순수 상태 머신이다.
//! - 모든 상태 전이는 `reduce(&mut SchedulerCore, Event, ClockSample) -> Vec<Effect>` 한 곳에서만 일어나며,
//!   부수효과 실행기는 락을 모두 내려놓은 상태에서 `Effect`를 수행하고 결과 `Event`를 다시 돌려준다.

pub const MIN_RELAUNCH_COOLDOWN_SECS: u64 = 60;
pub const COLD_BOOT_UPTIME_THRESHOLD_SECS: u64 = 180;
pub const RESUME_MIN_GUARD_SECS: u64 = 300;
pub const SERVER_BACKOFF_FALLBACK_CAP_SECS: u64 = 120;
pub const MAX_PERSISTED_BACKOFF_SECS: u64 = 86_400 + 60;
pub const CLOCK_BACKWARD_TOLERANCE_SECS: u64 = 60;
pub const DELAY_OVERRIDE_MAX_SECS: u64 = 3600;
pub const CHECKING_WATCHDOG_MS: u64 = 95_000;
pub const SHOW_RETRY_DELAY_MS: u64 = 15_000;
pub const MAX_SHOW_RETRY_ATTEMPTS: u8 = 3;
pub const BOOT_RETRY_DELAYS_SECS: [u64; 3] = [15, 60, 240];
/// 사용자가 돌아온 신호(트레이 클릭·설정 열기·도구 시작) 때 즉시 확인하려면 마지막 확인 시작에서 이만큼 지나야 한다.
pub const RETURN_CHECK_MIN_SECS: u64 = 300;
pub const ERR_FEED_EXPIRED_KEY: &str = "update.error.feedExpired";

pub fn localize_error_message(lang: ink_domain::i18n::Lang, message: &str) -> String {
    if message == ERR_FEED_EXPIRED_KEY {
        ink_domain::i18n::tr(lang, ERR_FEED_EXPIRED_KEY)
    } else {
        message.to_string()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CheckId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct JobId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ShowTicket(pub u64);

pub type OfferId = String;
pub type RequestId = String;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlatformKind {
    Windows,
    MacOs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckTrigger {
    Startup,
    RelaunchCooldown,
    Periodic,
    PeriodicRetry,
    Resume,
    Unlock,
    AutoEnabled,
    BootRetry(u8),
    Manual,
    UserReturn,
}

impl CheckTrigger {
    pub fn as_log_str(self) -> &'static str {
        match self {
            Self::Startup => "startup",
            Self::RelaunchCooldown => "relaunch_cooldown",
            Self::Periodic => "periodic",
            Self::PeriodicRetry => "periodic_retry",
            Self::Resume => "resume",
            Self::Unlock => "unlock",
            Self::AutoEnabled => "auto_enabled",
            Self::BootRetry(_) => "boot_retry",
            Self::Manual => "manual",
            Self::UserReturn => "user_return",
        }
    }

    pub fn is_retry_chain(self) -> bool {
        matches!(
            self,
            Self::Startup | Self::RelaunchCooldown | Self::Resume | Self::Unlock | Self::AutoEnabled | Self::BootRetry(_)
        )
    }

    pub fn boot_attempt(self) -> u8 {
        match self {
            Self::BootRetry(n) => n,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FetchMode {
    Conditional,
    Full,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetryCause {
    ServerRateLimit,
    BootOffline(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deadline {
    pub at_mono_ms: u64,
    pub trigger: CheckTrigger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClockSample {
    pub mono_ms: u64,
    pub unix_secs: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClockAndDate {
    pub clock: ClockSample,
    pub local_date: String,
    pub secs_until_local_midnight: u64,
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OfferActionKind {
    Install,
    DownloadPortable,
    OpenRelease,
}

impl OfferActionKind {
    #[allow(dead_code)]
    pub fn as_wire_str(self) -> &'static str {
        match self {
            Self::Install => "install",
            Self::DownloadPortable => "downloadPortable",
            Self::OpenRelease => "openRelease",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub id: OfferId,
    pub version: String,
    pub release_seq: u64,
    pub expires_at: Option<u64>,
    pub action_kind: OfferActionKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Download,
    Verify,
    Apply,
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetryAction {
    Redownload,
    Reapply,
    OpenRelease,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PollState {
    Disabled,
    Waiting(Deadline),
    Checking {
        id: CheckId,
        mode: FetchMode,
        trigger: CheckTrigger,
        started_mono_ms: u64,
        promote_on_304: bool,
    },
    Backoff {
        until: Deadline,
        cause: RetryCause,
    },
    Stopping,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OfferLifecycle {
    Empty,
    Available(Offer),
    Downloading {
        job_id: JobId,
        offer: Offer,
    },
    Verifying {
        job_id: JobId,
        offer: Offer,
    },
    Ready {
        job_id: JobId,
        offer: Offer,
    },
    Applying {
        job_id: JobId,
        offer: Offer,
    },
    Error {
        offer: Offer,
        step: Step,
        retry: RetryAction,
        message: String,
    },
    Completed(OfferId),
}

impl OfferLifecycle {
    pub fn active_transfer_job(&self) -> Option<JobId> {
        match self {
            Self::Downloading { job_id, .. } | Self::Verifying { job_id, .. } | Self::Applying { job_id, .. } => Some(*job_id),
            _ => None,
        }
    }

    pub fn is_transfer_active(&self) -> bool {
        matches!(self, Self::Downloading { .. } | Self::Verifying { .. } | Self::Applying { .. })
    }

    pub fn is_busy_with_transfer(&self) -> bool {
        matches!(self, Self::Downloading { .. } | Self::Verifying { .. } | Self::Ready { .. } | Self::Applying { .. })
    }

    pub fn offer(&self) -> Option<&Offer> {
        match self {
            Self::Available(o) | Self::Downloading { offer: o, .. } | Self::Verifying { offer: o, .. } | Self::Ready { offer: o, .. } | Self::Applying { offer: o, .. } | Self::Error { offer: o, .. } => {
                Some(o)
            }
            Self::Empty | Self::Completed(_) => None,
        }
    }
}

/// 미리 받기(백그라운드로 받아 검증까지 끝내 두기). 화면 상태(`OfferLifecycle`)와 따로 둬서
/// 사용자가 [업데이트]를 누르기 전까지는 창·스냅샷이 "available" 그대로다.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Prefetch {
    #[default]
    Idle,
    Running {
        job_id: JobId,
        offer_id: OfferId,
    },
    Ready {
        job_id: JobId,
        offer_id: OfferId,
    },
    /// 이 후보는 미리 받기를 접었다(실패·계량 연결·취소) — 누를 때 받는 지금 흐름으로 돌아간다.
    Skipped {
        offer_id: OfferId,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GateReasons {
    pub busy_mode: bool,
    pub presentation_blocked: bool,
    pub presentation_unknown: bool,
    pub locked_or_secure: bool,
    pub onboarding_open: bool,
    pub shortcut_capture: bool,
}

impl GateReasons {
    pub fn any(&self) -> bool {
        // Option A Fail-Open: `presentation_unknown`은 자동 팝업을 막지 않는다.
        self.busy_mode
            || self.presentation_blocked
            || self.locked_or_secure
            || self.onboarding_open
            || self.shortcut_capture
    }

    /// 외부 전체화면/발표 해제 감시 타이머(10~15초)가 필요한 유일 조건:
    /// 명백한 외부 화면 점유가 포함돼 있고, 잠금/모드/온보딩/키테스트가 동시에 막고 있지 않을 때만 켠다.
    pub fn needs_external_probe_timer(&self) -> bool {
        self.presentation_blocked
            && !self.busy_mode
            && !self.locked_or_secure
            && !self.onboarding_open
            && !self.shortcut_capture
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Suppression {
    SessionHide,
    SnoozedToday,
    InflightBlocked,
    AutoDisabled,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PopupState {
    Hidden,
    Deferred { offer: OfferId, reasons: GateReasons },
    Suppressed { offer: OfferId, reason: Suppression },
    Opening { offer: OfferId, ticket: ShowTicket, focus: bool },
    Open { offer: OfferId },
    HiddenDuringTransfer(JobId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GatePresentation {
    Clear,
    Blocked,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GateSnapshot {
    pub mode_idle: bool,
    pub presentation: GatePresentation,
    pub locked_or_secure: bool,
    pub onboarding_open: bool,
    pub shortcut_capture: bool,
}

impl Default for GateSnapshot {
    fn default() -> Self {
        Self {
            mode_idle: true,
            presentation: GatePresentation::Clear,
            locked_or_secure: false,
            onboarding_open: false,
            shortcut_capture: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HideRecord {
    pub local_date: String,
    pub max_version: [u64; 4],
}

impl HideRecord {
    /// 미루기·X 닫기 공통 판정: 같은 날, 가린 판(`max_version`) 이하 후보만 가린다. 더 높은 판은 다시 보인다.
    pub fn hides(&self, offer_version: &str, local_date: &str) -> bool {
        self.local_date == local_date && normalize_version(offer_version).is_some_and(|v| v <= self.max_version)
    }

    /// 같은 날 기록이면 기존 상한과 새 판 중 큰 값을, 날이 바뀌었으면 새 판만 남긴다.
    fn raised(prev: Option<&HideRecord>, local_date: &str, version: [u64; 4]) -> HideRecord {
        let prev_max = prev.filter(|h| h.local_date == local_date).map(|h| h.max_version).unwrap_or([0; 4]);
        HideRecord {
            local_date: local_date.to_string(),
            max_version: prev_max.max(version),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SuppressionPolicy {
    /// "오늘은 그만" — 그날 미룬 판까지만 가린다.
    pub snooze: Option<HideRecord>,
    pub session_hide: Option<HideRecord>,
    pub inflight_blocked_version: Option<String>,
}

/// 후보 `offer`를 오늘(`local_date`) 자동으로 띄우지 않아야 하는 이유. 팝업 판정과 외부 화면 확인 판정이 같이 쓴다.
pub fn suppression_reason(policy: &SuppressionPolicy, offer: &Offer, local_date: &str) -> Option<Suppression> {
    if policy.inflight_blocked_version.as_deref() == Some(offer.version.as_str()) {
        return Some(Suppression::InflightBlocked);
    }
    if policy.snooze.as_ref().is_some_and(|h| h.hides(&offer.version, local_date)) {
        return Some(Suppression::SnoozedToday);
    }
    if policy.session_hide.as_ref().is_some_and(|h| h.hides(&offer.version, local_date)) {
        return Some(Suppression::SessionHide);
    }
    None
}

fn format_version(v: [u64; 4]) -> String {
    if v[3] == 0 {
        format!("{}.{}.{}", v[0], v[1], v[2])
    } else {
        format!("{}.{}.{}.{}", v[0], v[1], v[2], v[3])
    }
}

/// 설정 `update.snooze` 값(`"YYYY-MM-DD|1.9.9"`)을 만든다.
pub fn encode_snooze_setting(rec: &HideRecord) -> String {
    format!("{}|{}", rec.local_date, format_version(rec.max_version))
}

/// 설정 `update.snooze` 값을 읽는다. 빈 값·깨진 값은 `None`.
/// 옛 형식(날짜만)은 판 정보가 없다. 옛 형식은 이 판보다 앞선 빌드만 썼으므로 그날 미룬 후보는 지금 실행 중인
/// 판(`current_version`) 이하였다 → 지금 판을 상한으로 읽는다(미룬 판은 계속 가리고, 그보다 높은 새 판은 띄운다).
pub fn parse_snooze_setting(raw: &str, current_version: &str) -> Option<HideRecord> {
    let raw = raw.trim();
    let (date, version) = match raw.split_once('|') {
        Some((d, v)) => (d.trim(), normalize_version(v)?),
        None => (raw, normalize_version(current_version)?),
    };
    let looks_like_date = date.len() == 10 && date.char_indices().all(|(i, c)| if i == 4 || i == 7 { c == '-' } else { c.is_ascii_digit() });
    looks_like_date.then(|| HideRecord {
        local_date: date.to_string(),
        max_version: version,
    })
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Deadlines {
    pub external_probe_at_mono_ms: Option<u64>,
    pub midnight_at_mono_ms: Option<u64>,
    pub show_retry_at_mono_ms: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SchedulerConfig {
    pub platform: PlatformKind,
    pub current_version: String,
    pub auto_enabled: bool,
    pub last_success_unix: u64,
    pub retry_not_before_unix: u64,
    pub last_release_seq: u64,
    pub delay_override_secs: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct SchedulerCore {
    #[allow(dead_code)]
    pub platform: PlatformKind,
    #[allow(dead_code)]
    pub current_version: String,
    pub auto_enabled: bool,
    pub poll: PollState,
    pub offer: OfferLifecycle,
    pub popup: PopupState,
    pub revision: u64,
    pub manual_waiters: Vec<RequestId>,
    pub deadlines: Deadlines,
    pub suppression: SuppressionPolicy,
    pub last_success_unix: u64,
    pub retry_not_before_unix: u64,
    pub server_backoff_until_mono_ms: Option<u64>,
    pub last_release_seq: u64,
    pub delay_override_secs: Option<u64>,
    pub gate: GateSnapshot,
    pub show_retry_count: u8,
    pub rate_limit_streak: u8,
    /// 이번 실행에서 마지막으로 확인을 시작한 단조 시각(사용자 복귀 확인의 5분 하한)
    pub last_check_started_mono_ms: Option<u64>,
    /// 지금 보류가 시작된 벽시계 시각(보류 통계는 보류 한 번에 시작·해제 1회씩)
    pub deferred_since_unix: Option<u64>,
    /// 미리 받기 상태
    pub prefetch: Prefetch,
    next_check_id: u64,
    next_job_id: u64,
    next_ticket_id: u64,
    rng_state: u64,
}

impl SchedulerCore {
    pub fn new(cfg: SchedulerConfig, suppression: SuppressionPolicy, gate: GateSnapshot, rng_seed: u64) -> Self {
        Self {
            platform: cfg.platform,
            current_version: cfg.current_version,
            auto_enabled: cfg.auto_enabled,
            poll: PollState::Disabled,
            offer: OfferLifecycle::Empty,
            popup: PopupState::Hidden,
            revision: 0,
            manual_waiters: Vec::new(),
            deadlines: Deadlines::default(),
            suppression,
            last_success_unix: cfg.last_success_unix,
            retry_not_before_unix: cfg.retry_not_before_unix,
            server_backoff_until_mono_ms: None,
            last_release_seq: cfg.last_release_seq,
            delay_override_secs: cfg.delay_override_secs.map(|d| d.min(DELAY_OVERRIDE_MAX_SECS)),
            gate,
            show_retry_count: 0,
            rate_limit_streak: 0,
            last_check_started_mono_ms: None,
            deferred_since_unix: None,
            prefetch: Prefetch::Idle,
            next_check_id: 1,
            next_job_id: 1,
            next_ticket_id: 1,
            rng_state: if rng_seed == 0 { 0x9E37_79B9_7F4A_7C15 } else { rng_seed },
        }
    }

    fn alloc_check_id(&mut self) -> CheckId {
        let id = CheckId(self.next_check_id);
        self.next_check_id += 1;
        id
    }

    fn alloc_job_id(&mut self) -> JobId {
        let id = JobId(self.next_job_id);
        self.next_job_id += 1;
        id
    }

    fn alloc_ticket(&mut self) -> ShowTicket {
        let id = ShowTicket(self.next_ticket_id);
        self.next_ticket_id += 1;
        id
    }

    /// 결정적 SplitMix64 난수 `[lo, hi]` 포함 범위 반환.
    pub fn rand_range_inclusive(&mut self, lo: u64, hi: u64) -> u64 {
        if lo >= hi {
            return lo;
        }
        self.rng_state = self.rng_state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng_state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        lo + (z % (hi - lo + 1))
    }

    fn jitter_plus_minus_20(&mut self, base_ms: u64) -> u64 {
        let lo = base_ms.saturating_mul(80) / 100;
        let hi = base_ms.saturating_mul(120) / 100;
        self.rand_range_inclusive(lo, hi)
    }

    fn periodic_interval_ms(&mut self) -> u64 {
        // 13.5분(810초) ~ 16.5분(990초) (15분 ±10% 지터)
        self.rand_range_inclusive(810, 990) * 1000
    }

    fn startup_delay_and_trigger(&mut self, os_uptime_secs: Option<u64>, unix_secs: u64) -> (u64, CheckTrigger) {
        if let Some(secs) = self.delay_override_secs {
            return (secs.min(DELAY_OVERRIDE_MAX_SECS) * 1000, CheckTrigger::Startup);
        }
        let base_ms = match os_uptime_secs {
            None => self.rand_range_inclusive(15_000, 60_000),
            Some(up) if up < COLD_BOOT_UPTIME_THRESHOLD_SECS => self.rand_range_inclusive(15_000, 60_000),
            Some(_) => self.rand_range_inclusive(2_000, 5_000),
        };
        if self.last_success_unix > 0 {
            if self.last_success_unix > unix_secs.saturating_add(CLOCK_BACKWARD_TOLERANCE_SECS) {
                self.last_success_unix = 0;
                return (base_ms, CheckTrigger::Startup);
            }
            if unix_secs >= self.last_success_unix {
                let elapsed = unix_secs - self.last_success_unix;
                if elapsed < MIN_RELAUNCH_COOLDOWN_SECS {
                    let rem_ms = (MIN_RELAUNCH_COOLDOWN_SECS - elapsed) * 1000;
                    // 공통 쿨다운 만료에 여러 PC가 다시 모이지 않도록 독립 지터를 더한다.
                    let spread_ms = self.rand_range_inclusive(2_000, 10_000);
                    return (rem_ms.saturating_add(spread_ms), CheckTrigger::RelaunchCooldown);
                }
            }
        }
        (base_ms, CheckTrigger::Startup)
    }

    fn server_backoff_remaining_secs(&mut self, clock: ClockSample) -> Option<u64> {
        // macOS 등 절전 중 mono_ms가 멈춰도 실제 서버 UTC 마감이 지나면 즉시 백오프를 해제한다.
        if self.retry_not_before_unix > clock.unix_secs.saturating_add(MAX_PERSISTED_BACKOFF_SECS) {
            self.retry_not_before_unix = 0;
            self.server_backoff_until_mono_ms = None;
            return None;
        }
        if self.retry_not_before_unix > 0 && clock.unix_secs >= self.retry_not_before_unix {
            self.retry_not_before_unix = 0;
            self.server_backoff_until_mono_ms = None;
            return None;
        }
        if let Some(until_ms) = self.server_backoff_until_mono_ms {
            if clock.mono_ms < until_ms {
                return Some((until_ms - clock.mono_ms).div_ceil(1000).max(1));
            }
            self.server_backoff_until_mono_ms = None;
            self.retry_not_before_unix = 0;
            return None;
        }
        if self.retry_not_before_unix > clock.unix_secs {
            let rem = self.retry_not_before_unix - clock.unix_secs;
            self.server_backoff_until_mono_ms = Some(clock.mono_ms.saturating_add(rem.saturating_mul(1000)));
            Some(rem)
        } else {
            None
        }
    }
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ManualFinishReason {
    Latest,
    Available,
    Active,
    Deferred,
    RateLimited { retry_after_secs: u64 },
    Failed,
    StoreManaged,
    Cancelled,
}

impl ManualFinishReason {
    pub fn as_wire_str(self) -> &'static str {
        match self {
            Self::Latest => "latest",
            Self::Available => "available",
            Self::Active => "active",
            Self::Deferred => "deferred",
            Self::RateLimited { .. } => "rateLimited",
            Self::Failed => "failed",
            Self::StoreManaged => "storeManaged",
            Self::Cancelled => "cancelled",
        }
    }
}

#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CheckOutcome {
    NotModified {
        release_seq: u64,
        offer: Option<Offer>,
        http_status: u16,
    },
    Fresh {
        release_seq: u64,
        offer: Option<Offer>,
        http_status: u16,
    },
    RateLimited {
        status: u16,
        retry_after_secs: Option<u64>,
    },
    Error {
        http_status: Option<u16>,
        retryable: bool,
    },
    Cancelled,
}

#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TransferOutcome {
    Ready,
    PortableCompleted,
    Cancelled,
    Error { step: Step, retry: RetryAction, message: String },
}

#[allow(dead_code)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApplyOutcome {
    LaunchedExit,
    PortableCompleted,
    BusyKeepReady,
    Withdrawn {
        release_seq: u64,
    },
    Superseded {
        release_seq: u64,
        offer: Offer,
    },
    Failed {
        message: String,
        retry: RetryAction,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Startup {
        os_uptime_secs: Option<u64>,
    },
    Tick,
    ExternalProbeTick,
    GateChanged {
        gate: GateSnapshot,
    },
    ResumeOrUnlock {
        is_unlock: bool,
    },
    SetAutoEnabled {
        enabled: bool,
    },
    ManualCheck {
        request_id: RequestId,
    },
    CheckFinished {
        check_id: CheckId,
        outcome: CheckOutcome,
    },
    ShowWindowResult {
        ticket: ShowTicket,
        shown: bool,
        blocked_gate: Option<GateSnapshot>,
    },
    RequestTransfer {
        expected_offer_id: OfferId,
    },
    CancelTransfer,
    TransferFinished {
        job_id: JobId,
        outcome: TransferOutcome,
    },
    RequestRelaunch {
        expected_offer_id: OfferId,
    },
    /// 미리 받기가 끝났다(`ready`: 받고 검증까지 끝남)
    PrefetchFinished {
        job_id: JobId,
        ready: bool,
    },
    ApplyFinished {
        job_id: JobId,
        outcome: ApplyOutcome,
    },
    HidePopup,
    SnoozeToday,
    OpenManualWindow,
    /// 사용자가 돌아온 신호(트레이 클릭·설정 열기·도구 시작)
    UserReturn,
    MidnightOrTimeJump,
    Shutdown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    RunCheck {
        check_id: CheckId,
        mode: FetchMode,
        trigger: CheckTrigger,
    },
    CancelCheck {
        check_id: CheckId,
    },
    ShowWindow {
        offer_id: OfferId,
        ticket: ShowTicket,
        focus: bool,
    },
    HideWindow,
    StartDownload {
        job_id: JobId,
        offer: Offer,
    },
    /// 화면에 알리지 않고 받아 검증까지 끝내 둔다. 끝나면 `Event::PrefetchFinished`.
    /// 계량 연결이면 실행기가 받지 않고 실패로 돌려준다.
    StartPrefetch {
        job_id: JobId,
        offer: Offer,
    },
    CancelTransfer {
        job_id: JobId,
    },
    ApplyReady {
        job_id: JobId,
        offer: Offer,
    },
    PublishSnapshot,
    FinishManualChecks {
        request_ids: Vec<RequestId>,
        reason: ManualFinishReason,
    },
    SaveStateFile {
        last_success_unix: u64,
        retry_not_before_unix: u64,
    },
    SaveReleaseSeq(u64),
    /// 설정 `update.snooze`에 쓸 값(`"YYYY-MM-DD|판"`)
    SaveSnooze(String),
    ProbePresentation,
    /// 업데이트 행동 통계(`update_action`) 한 건
    RecordAction(UpdateActionRecord),
    LogEvent {
        event: &'static str,
        outcome: &'static str,
        check_id: Option<u64>,
        job_id: Option<u64>,
        http: Option<u16>,
    },
}

/// 스케줄러가 남기는 업데이트 행동 통계. 값은 열거형 문자열만 쓴다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateActionRecord {
    /// 자동 팝업이 보류되기 시작함(보류 한 번에 1회)
    PopupDeferred { reason: &'static str },
    /// 보류가 풀려 자동 팝업이 실제로 떴음(보류 한 번에 1회)
    PopupResumed { waited_bucket: &'static str },
    /// 미리 받기가 검증까지 끝났음
    PrefetchReady,
}

/// 보류 사유 하나를 고른다: 잠금 > 시작 안내 > 단축키 입력 > 도구 사용 중 > 전체 화면·발표.
pub fn defer_reason_label(reasons: &GateReasons) -> &'static str {
    if reasons.locked_or_secure {
        "locked"
    } else if reasons.onboarding_open {
        "onboarding"
    } else if reasons.shortcut_capture {
        "shortcut"
    } else if reasons.busy_mode {
        "busy"
    } else {
        "fullscreen"
    }
}

/// 보류에서 표시까지 기다린 시간 구간.
pub fn waited_bucket(waited_secs: u64) -> &'static str {
    match waited_secs {
        0..=59 => "lt1m",
        60..=599 => "1_10m",
        600..=3_599 => "10_60m",
        3_600..=21_599 => "1_6h",
        _ => "6hp",
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PopupDecision {
    Show { offer: OfferId, focus: bool },
    Defer { offer: OfferId, reasons: GateReasons },
    Suppress { offer: OfferId, reason: Suppression },
    None,
}

pub fn normalize_version(text: &str) -> Option<[u64; 4]> {
    let trimmed = text.trim().trim_start_matches(['v', 'V']);
    if trimmed.is_empty() {
        return None;
    }
    let mut out = [0u64; 4];
    let parts: Vec<u64> = trimmed
        .split(['.', '-', '+'])
        .map_while(|p| p.parse::<u64>().ok())
        .collect();
    if parts.is_empty() || parts.len() > 4 {
        return None;
    }
    for (idx, val) in parts.into_iter().enumerate() {
        out[idx] = val;
    }
    Some(out)
}

/// 정수 초 또는 RFC 9110 IMF-fixdate `Retry-After`를 해석해 대기 초(`1..=86400`)로 돌려준다.
/// `Date` 헤더가 유효하면 서버-로컬 시계 편차를 보정한다.
pub fn parse_retry_after(header: Option<&str>, date_header: Option<&str>, local_now_unix: u64) -> Option<u64> {
    let raw = header?.trim();
    if raw.is_empty() {
        return None;
    }
    if let Ok(secs) = raw.parse::<u64>() {
        return Some(secs.clamp(1, 86_400));
    }
    let target_unix = parse_http_date(raw)?;
    let reference_now = date_header.and_then(parse_http_date).unwrap_or(local_now_unix);
    if target_unix <= reference_now {
        return Some(1);
    }
    Some((target_unix - reference_now).clamp(1, 86_400))
}

/// RFC 9110 IMF-fixdate (`"Mon, 01 Dec 2026 00:10:00 GMT"`)를 Unix 초로 변환한다.
pub fn parse_http_date(raw: &str) -> Option<u64> {
    let s = raw.trim();
    let (_, rest) = s.split_once(',')?;
    let mut parts = rest.split_whitespace();
    let day: i64 = parts.next()?.parse().ok()?;
    let mon_str = parts.next()?;
    let month: i64 = match mon_str {
        "Jan" => 1,
        "Feb" => 2,
        "Mar" => 3,
        "Apr" => 4,
        "May" => 5,
        "Jun" => 6,
        "Jul" => 7,
        "Aug" => 8,
        "Sep" => 9,
        "Oct" => 10,
        "Nov" => 11,
        "Dec" => 12,
        _ => return None,
    };
    let year: i64 = parts.next()?.parse().ok()?;
    let hms = parts.next()?;
    let tz = parts.next()?;
    if parts.next().is_some() || !tz.eq_ignore_ascii_case("GMT") {
        return None;
    }
    let mut t_it = hms.split(':');
    let hour: i64 = t_it.next()?.parse().ok()?;
    let min: i64 = t_it.next()?.parse().ok()?;
    let sec: i64 = t_it.next()?.parse().ok()?;
    if t_it.next().is_some()
        || !(1..=31).contains(&day)
        || !(0..=23).contains(&hour)
        || !(0..=59).contains(&min)
        || !(0..=59).contains(&sec)
    {
        return None;
    }
    let y = year - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    let total = days * 86_400 + hour * 3_600 + min * 60 + sec;
    (total >= 0).then_some(total as u64)
}

pub fn current_gate_reasons(gate: GateSnapshot) -> GateReasons {
    GateReasons {
        busy_mode: !gate.mode_idle,
        presentation_blocked: gate.presentation == GatePresentation::Blocked,
        presentation_unknown: gate.presentation == GatePresentation::Unknown,
        locked_or_secure: gate.locked_or_secure,
        onboarding_open: gate.onboarding_open,
        shortcut_capture: gate.shortcut_capture,
    }
}

pub fn evaluate_popup(core: &SchedulerCore, gate: GateSnapshot, now: &ClockAndDate) -> PopupDecision {
    let Some(offer) = core.offer.offer() else {
        return PopupDecision::None;
    };
    if let Some(reason) = suppression_reason(&core.suppression, offer, &now.local_date) {
        return PopupDecision::Suppress {
            offer: offer.id.clone(),
            reason,
        };
    }
    if !core.auto_enabled {
        return PopupDecision::Suppress {
            offer: offer.id.clone(),
            reason: Suppression::AutoDisabled,
        };
    }
    let reasons = current_gate_reasons(gate);
    if reasons.any() {
        return PopupDecision::Defer {
            offer: offer.id.clone(),
            reasons,
        };
    }
    PopupDecision::Show {
        offer: offer.id.clone(),
        focus: false,
    }
}

fn schedule_external_probe_if_needed(core: &mut SchedulerCore, now_mono_ms: u64) {
    if let PopupState::Deferred { reasons, .. } = &core.popup {
        if reasons.needs_external_probe_timer() {
            if core.deadlines.external_probe_at_mono_ms.is_none() {
                let delay = core.rand_range_inclusive(10_000, 15_000);
                core.deadlines.external_probe_at_mono_ms = Some(now_mono_ms + delay);
            }
            return;
        }
    }
    core.deadlines.external_probe_at_mono_ms = None;
}

fn apply_popup_evaluation(core: &mut SchedulerCore, now: &ClockAndDate, focus_if_show: bool, allow_resurface_hidden: bool, effects: &mut Vec<Effect>) {
    if matches!(core.poll, PollState::Stopping) {
        return;
    }
    match (&core.popup, &core.offer) {
        (PopupState::HiddenDuringTransfer(_), _) if !allow_resurface_hidden => return,
        (PopupState::Open { .. }, OfferLifecycle::Available(cur) | OfferLifecycle::Ready { offer: cur, .. } | OfferLifecycle::Error { offer: cur, .. }) =>
        {
            let offer_id = cur.id.clone();
            if focus_if_show {
                let ticket = core.alloc_ticket();
                core.popup = PopupState::Opening {
                    offer: offer_id.clone(),
                    ticket,
                    focus: true,
                };
                effects.push(Effect::ShowWindow {
                    offer_id,
                    ticket,
                    focus: true,
                });
            } else {
                // `Open` 상태에서는 상위 버전이 도착해도 창을 닫거나 `Deferred`로 역행하지 않고 ID만 갱신한다.
                core.popup = PopupState::Open { offer: offer_id };
            }
            schedule_external_probe_if_needed(core, now.clock.mono_ms);
            return;
        }
        (PopupState::Opening { offer: open_id, .. }, _) if core.offer.offer().is_some_and(|o| &o.id == open_id) && !focus_if_show => {
            return;
        }
        _ => {}
    }

    if focus_if_show {
        if let Some(offer) = core.offer.offer().cloned() {
            let ticket = core.alloc_ticket();
            core.popup = PopupState::Opening {
                offer: offer.id.clone(),
                ticket,
                focus: true,
            };
            core.deadlines.external_probe_at_mono_ms = None;
            effects.push(Effect::ShowWindow {
                offer_id: offer.id,
                ticket,
                focus: true,
            });
            maybe_start_prefetch(core, effects);
            return;
        }
    }

    match evaluate_popup(core, core.gate, now) {
        PopupDecision::Show { offer, focus } => {
            let ticket = core.alloc_ticket();
            core.popup = PopupState::Opening {
                offer: offer.clone(),
                ticket,
                focus,
            };
            core.deadlines.external_probe_at_mono_ms = None;
            effects.push(Effect::ShowWindow {
                offer_id: offer,
                ticket,
                focus,
            });
            maybe_start_prefetch(core, effects);
        }
        PopupDecision::Defer { offer, reasons } => {
            let changed = !matches!(&core.popup, PopupState::Deferred { offer: o, reasons: r } if o == &offer && r == &reasons);
            enter_deferred(core, offer, reasons, now, effects);
            schedule_external_probe_if_needed(core, now.clock.mono_ms);
            if changed {
                effects.push(Effect::LogEvent {
                    event: "popup_deferred",
                    outcome: if reasons.locked_or_secure {
                        "locked"
                    } else if reasons.presentation_blocked || reasons.presentation_unknown {
                        "fullscreen"
                    } else if reasons.onboarding_open || reasons.shortcut_capture {
                        "onboarding"
                    } else {
                        "busy"
                    },
                    check_id: None,
                    job_id: None,
                    http: None,
                });
            }
        }
        PopupDecision::Suppress { offer, reason } => {
            if matches!(core.popup, PopupState::Open { .. } | PopupState::Opening { .. }) {
                effects.push(Effect::HideWindow);
            }
            core.deferred_since_unix = None;
            core.popup = PopupState::Suppressed { offer, reason };
            core.deadlines.external_probe_at_mono_ms = None;
        }
        PopupDecision::None => {
            if matches!(core.popup, PopupState::Open { .. } | PopupState::Opening { .. }) {
                effects.push(Effect::HideWindow);
            }
            core.deferred_since_unix = None;
            core.popup = PopupState::Hidden;
            core.deadlines.external_probe_at_mono_ms = None;
        }
    }
    sync_midnight_deadline(core, now);
}

fn sync_midnight_deadline(core: &mut SchedulerCore, now: &ClockAndDate) {
    if !matches!(core.poll, PollState::Stopping)
        && core.auto_enabled
        && core.offer.offer().is_some()
        && matches!(
            core.popup,
            PopupState::Suppressed {
                reason: Suppression::SnoozedToday | Suppression::SessionHide,
                ..
            }
        )
    {
        let wait_secs = now.secs_until_local_midnight.max(1);
        core.deadlines.midnight_at_mono_ms = Some(now.clock.mono_ms.saturating_add(wait_secs.saturating_mul(1000)));
    } else {
        core.deadlines.midnight_at_mono_ms = None;
    }
}

fn schedule_next_auto_poll(core: &mut SchedulerCore, now: ClockSample) {
    if matches!(core.poll, PollState::Stopping) {
        return;
    }
    if !core.auto_enabled {
        core.poll = PollState::Disabled;
        return;
    }
    if let Some(rem) = core.server_backoff_remaining_secs(now) {
        let until_ms = now.mono_ms + rem * 1000;
        core.poll = PollState::Backoff {
            until: Deadline {
                at_mono_ms: until_ms,
                trigger: CheckTrigger::Periodic,
            },
            cause: RetryCause::ServerRateLimit,
        };
        return;
    }
    let delay = core.periodic_interval_ms();
    core.poll = PollState::Waiting(Deadline {
        at_mono_ms: now.mono_ms + delay,
        trigger: CheckTrigger::Periodic,
    });
}

fn drain_manual_waiters(core: &mut SchedulerCore, reason: ManualFinishReason, effects: &mut Vec<Effect>) {
    if core.manual_waiters.is_empty() {
        return;
    }
    let request_ids = std::mem::take(&mut core.manual_waiters);
    effects.push(Effect::FinishManualChecks { request_ids, reason });
}

fn manual_reason_for_current_state(core: &SchedulerCore) -> ManualFinishReason {
    match &core.offer {
        OfferLifecycle::Empty | OfferLifecycle::Completed(_) => ManualFinishReason::Latest,
        OfferLifecycle::Downloading { .. } | OfferLifecycle::Verifying { .. } | OfferLifecycle::Ready { .. } | OfferLifecycle::Applying { .. } => {
            ManualFinishReason::Active
        }
        OfferLifecycle::Available(_) | OfferLifecycle::Error { .. } => {
            if matches!(core.popup, PopupState::Deferred { .. }) {
                ManualFinishReason::Deferred
            } else {
                ManualFinishReason::Available
            }
        }
    }
}

pub fn next_deadline(core: &SchedulerCore, now: ClockSample) -> Option<u64> {
    if matches!(core.poll, PollState::Stopping) {
        return None;
    }
    let poll_at = match &core.poll {
        PollState::Waiting(d) | PollState::Backoff { until: d, .. } => Some(d.at_mono_ms),
        PollState::Checking { started_mono_ms, .. } => Some(started_mono_ms.saturating_add(CHECKING_WATCHDOG_MS)),
        PollState::Disabled | PollState::Stopping => None,
    };
    let mut earliest = poll_at;
    for candidate in [
        core.deadlines.external_probe_at_mono_ms,
        core.deadlines.midnight_at_mono_ms,
        core.deadlines.show_retry_at_mono_ms,
    ]
    .into_iter()
    .flatten()
    {
        earliest = Some(earliest.map_or(candidate, |cur| cur.min(candidate)));
    }
    earliest.map(|t| t.max(now.mono_ms))
}

fn schedule_error_retry_or_next_poll(core: &mut SchedulerCore, trigger: CheckTrigger, now: ClockSample) {
    let next_attempt = trigger.boot_attempt();
    if core.auto_enabled && trigger.is_retry_chain() && (next_attempt as usize) < BOOT_RETRY_DELAYS_SECS.len() {
        let base_ms = BOOT_RETRY_DELAYS_SECS[next_attempt as usize] * 1000;
        let delay_ms = core.jitter_plus_minus_20(base_ms);
        core.poll = PollState::Backoff {
            until: Deadline {
                at_mono_ms: now.mono_ms + delay_ms,
                trigger: CheckTrigger::BootRetry(next_attempt + 1),
            },
            cause: RetryCause::BootOffline(next_attempt + 1),
        };
    } else if core.auto_enabled && trigger == CheckTrigger::Periodic {
        let delay_ms = core.jitter_plus_minus_20(60_000);
        core.poll = PollState::Backoff {
            until: Deadline {
                at_mono_ms: now.mono_ms + delay_ms,
                trigger: CheckTrigger::PeriodicRetry,
            },
            cause: RetryCause::BootOffline(1),
        };
    } else {
        schedule_next_auto_poll(core, now);
    }
}

fn apply_verified_offer(
    core: &mut SchedulerCore,
    maybe_offer: Option<Offer>,
    manual_requested: bool,
    http_status: u16,
    now: &ClockAndDate,
    effects: &mut Vec<Effect>,
) {
    if core.offer.is_transfer_active() {
        effects.push(Effect::LogEvent {
            event: "check_finished",
            outcome: "kept_active_transfer",
            check_id: None,
            job_id: core.offer.active_transfer_job().map(|j| j.0),
            http: Some(http_status),
        });
        if manual_requested {
            apply_popup_evaluation(core, now, true, true, effects);
            drain_manual_waiters(core, ManualFinishReason::Active, effects);
        }
        return;
    }

    match maybe_offer {
        Some(new_offer) => {
            if let OfferLifecycle::Ready { offer: cur, .. } = &core.offer {
                if cur.id == new_offer.id {
                    effects.push(Effect::LogEvent {
                        event: "check_finished",
                        outcome: "kept_active_transfer",
                        check_id: None,
                        job_id: None,
                        http: Some(http_status),
                    });
                    if manual_requested {
                        apply_popup_evaluation(core, now, true, true, effects);
                        drain_manual_waiters(core, ManualFinishReason::Active, effects);
                    } else {
                        apply_popup_evaluation(core, now, false, false, effects);
                    }
                    return;
                }
            }

            let same_offer = match &core.offer {
                OfferLifecycle::Available(cur) | OfferLifecycle::Error { offer: cur, .. } => cur.id == new_offer.id,
                OfferLifecycle::Completed(done_id) => done_id == &new_offer.id,
                _ => false,
            };

            if same_offer && !manual_requested {
                if matches!(core.offer, OfferLifecycle::Available(_)) {
                    apply_popup_evaluation(core, now, false, false, effects);
                }
                effects.push(Effect::LogEvent {
                    event: "check_finished",
                    outcome: "same_offer",
                    check_id: None,
                    job_id: None,
                    http: Some(http_status),
                });
            } else {
                if !same_offer || (manual_requested && matches!(core.offer, OfferLifecycle::Completed(_))) {
                    if core.suppression.inflight_blocked_version.as_deref() != Some(new_offer.version.as_str()) {
                        core.suppression.inflight_blocked_version = None;
                    }
                    reset_prefetch(core, effects);
                    core.offer = OfferLifecycle::Available(new_offer);
                    core.show_retry_count = 0;
                    core.deadlines.show_retry_at_mono_ms = None;
                    core.revision += 1;
                    effects.push(Effect::PublishSnapshot);
                }
                apply_popup_evaluation(core, now, manual_requested, false, effects);
                effects.push(Effect::LogEvent {
                    event: "check_finished",
                    outcome: "available",
                    check_id: None,
                    job_id: None,
                    http: Some(http_status),
                });
            }
            let reason = if matches!(core.popup, PopupState::Deferred { .. }) && !manual_requested {
                ManualFinishReason::Deferred
            } else {
                ManualFinishReason::Available
            };
            drain_manual_waiters(core, reason, effects);
        }
        None => {
            // 서명·검증된 최신/철회 응답 -> 기존 유휴 및 Ready 후보·버튼 즉시 무효화(B-15)
            let changed = !matches!(core.offer, OfferLifecycle::Empty);
            reset_prefetch(core, effects);
            core.offer = OfferLifecycle::Empty;
            core.show_retry_count = 0;
            core.deadlines.show_retry_at_mono_ms = None;
            core.deadlines.external_probe_at_mono_ms = None;
            core.deferred_since_unix = None;
            if matches!(core.popup, PopupState::Open { .. } | PopupState::Opening { .. }) {
                effects.push(Effect::HideWindow);
            }
            core.popup = PopupState::Hidden;
            sync_midnight_deadline(core, now);
            if changed {
                core.revision += 1;
                effects.push(Effect::PublishSnapshot);
            }
            effects.push(Effect::LogEvent {
                event: "check_finished",
                outcome: "latest",
                check_id: None,
                job_id: None,
                http: Some(http_status),
            });
            drain_manual_waiters(core, ManualFinishReason::Latest, effects);
        }
    }
}

/// 자동·수동으로 창을 띄우는 순간 미리 받기를 시작한다: 설치형 후보가 `Available`이고, 자동 확인이 켜져 있고,
/// 게이트가 열려 있으며, 이 후보로 미리 받은 적이 없을 때. 계량 연결 판정은 실행기가 한다.
fn maybe_start_prefetch(core: &mut SchedulerCore, effects: &mut Vec<Effect>) {
    let OfferLifecycle::Available(offer) = &core.offer else {
        return;
    };
    if !core.auto_enabled || offer.action_kind != OfferActionKind::Install || current_gate_reasons(core.gate).any() {
        return;
    }
    let same_offer = match &core.prefetch {
        Prefetch::Idle => false,
        Prefetch::Running { offer_id, .. } | Prefetch::Ready { offer_id, .. } | Prefetch::Skipped { offer_id } => offer_id == &offer.id,
    };
    if same_offer {
        return;
    }
    let offer = offer.clone();
    reset_prefetch(core, effects);
    let job_id = core.alloc_job_id();
    core.prefetch = Prefetch::Running {
        job_id,
        offer_id: offer.id.clone(),
    };
    effects.push(Effect::LogEvent {
        event: "prefetch",
        outcome: "started",
        check_id: None,
        job_id: Some(job_id.0),
        http: None,
    });
    effects.push(Effect::StartPrefetch { job_id, offer });
}

/// 미리 받기를 접는다. 받는 중이면 취소한다(받아 둔 파일은 실행기가 후보가 바뀔 때 지운다).
fn reset_prefetch(core: &mut SchedulerCore, effects: &mut Vec<Effect>) {
    if let Prefetch::Running { job_id, .. } = core.prefetch {
        effects.push(Effect::CancelTransfer { job_id });
    }
    core.prefetch = Prefetch::Idle;
}

/// 보류 상태로 들어간다. 보류가 새로 시작될 때만 통계를 남긴다(사유가 바뀌어도 같은 보류다).
fn enter_deferred(core: &mut SchedulerCore, offer: OfferId, reasons: GateReasons, now: &ClockAndDate, effects: &mut Vec<Effect>) {
    if core.deferred_since_unix.is_none() {
        core.deferred_since_unix = Some(now.clock.unix_secs);
        effects.push(Effect::RecordAction(UpdateActionRecord::PopupDeferred {
            reason: defer_reason_label(&reasons),
        }));
    }
    core.popup = PopupState::Deferred { offer, reasons };
}

/// 사용자 복귀 확인을 할 만큼 마지막 확인에서 시간이 지났는지.
fn user_return_check_due(core: &SchedulerCore, now: ClockSample) -> bool {
    match core.last_check_started_mono_ms {
        Some(started) => now.mono_ms.saturating_sub(started) >= RETURN_CHECK_MIN_SECS * 1000,
        None => {
            core.last_success_unix == 0
                || core.last_success_unix > now.unix_secs.saturating_add(CLOCK_BACKWARD_TOLERANCE_SECS)
                || now.unix_secs.saturating_sub(core.last_success_unix) >= RETURN_CHECK_MIN_SECS
        }
    }
}

fn start_check(core: &mut SchedulerCore, mode: FetchMode, trigger: CheckTrigger, now_mono_ms: u64, effects: &mut Vec<Effect>) {
    let id = core.alloc_check_id();
    core.last_check_started_mono_ms = Some(now_mono_ms);
    core.poll = PollState::Checking {
        id,
        mode,
        trigger,
        started_mono_ms: now_mono_ms,
        promote_on_304: false,
    };
    effects.push(Effect::LogEvent {
        event: "check_started",
        outcome: trigger.as_log_str(),
        check_id: Some(id.0),
        job_id: None,
        http: None,
    });
    effects.push(Effect::RunCheck { check_id: id, mode, trigger });
}

pub fn reduce(core: &mut SchedulerCore, event: Event, now: ClockAndDate) -> Vec<Effect> {
    let mut effects = Vec::new();
    if matches!(core.poll, PollState::Stopping) {
        match event {
            Event::CheckFinished { check_id, .. } => {
                effects.push(Effect::LogEvent {
                    event: "stale_result_dropped",
                    outcome: "stopping",
                    check_id: Some(check_id.0),
                    job_id: None,
                    http: None,
                });
            }
            Event::Shutdown => {}
            _ => {}
        }
        return effects;
    }

    match event {
        Event::Startup { os_uptime_secs } => {
            if !core.auto_enabled {
                core.poll = PollState::Disabled;
                sync_midnight_deadline(core, &now);
                return effects;
            }
            if let Some(rem) = core.server_backoff_remaining_secs(now.clock) {
                core.poll = PollState::Backoff {
                    until: Deadline {
                        at_mono_ms: now.clock.mono_ms + rem * 1000,
                        trigger: CheckTrigger::Startup,
                    },
                    cause: RetryCause::ServerRateLimit,
                };
                sync_midnight_deadline(core, &now);
                return effects;
            }
            let (delay_ms, trigger) = core.startup_delay_and_trigger(os_uptime_secs, now.clock.unix_secs);
            core.poll = PollState::Waiting(Deadline {
                at_mono_ms: now.clock.mono_ms + delay_ms,
                trigger,
            });
            sync_midnight_deadline(core, &now);
        }

        Event::Tick => {
            if let PollState::Checking {
                id,
                trigger,
                started_mono_ms,
                ..
            } = core.poll
            {
                if now.clock.mono_ms >= started_mono_ms.saturating_add(CHECKING_WATCHDOG_MS) {
                    effects.push(Effect::CancelCheck { check_id: id });
                    effects.push(Effect::LogEvent {
                        event: "check_finished",
                        outcome: "watchdog_timeout",
                        check_id: Some(id.0),
                        job_id: None,
                        http: None,
                    });
                    schedule_error_retry_or_next_poll(core, trigger, now.clock);
                    drain_manual_waiters(core, ManualFinishReason::Failed, &mut effects);
                }
            } else {
                let due_trigger = match &core.poll {
                    PollState::Waiting(d) | PollState::Backoff { until: d, .. } if now.clock.mono_ms >= d.at_mono_ms => Some(d.trigger),
                    _ => None,
                };
                if let Some(trigger) = due_trigger {
                    if !core.auto_enabled {
                        core.poll = PollState::Disabled;
                    } else if core.offer.is_transfer_active() {
                        schedule_next_auto_poll(core, now.clock);
                    } else if let Some(rem) = core.server_backoff_remaining_secs(now.clock) {
                        core.poll = PollState::Backoff {
                            until: Deadline {
                                at_mono_ms: now.clock.mono_ms + rem * 1000,
                                trigger,
                            },
                            cause: RetryCause::ServerRateLimit,
                        };
                    } else {
                        start_check(core, FetchMode::Conditional, trigger, now.clock.mono_ms, &mut effects);
                    }
                }
            }

            if core.deadlines.show_retry_at_mono_ms.is_some_and(|t| now.clock.mono_ms >= t) {
                core.deadlines.show_retry_at_mono_ms = None;
                if core.auto_enabled
                    && core.offer.offer().is_some()
                    && !matches!(core.popup, PopupState::Open { .. } | PopupState::Opening { .. } | PopupState::HiddenDuringTransfer(_))
                {
                    apply_popup_evaluation(core, &now, false, false, &mut effects);
                }
            }
        }

        Event::ExternalProbeTick => {
            if core.deadlines.external_probe_at_mono_ms.is_some_and(|t| now.clock.mono_ms >= t) {
                core.deadlines.external_probe_at_mono_ms = None;
                if let PopupState::Deferred { reasons, .. } = &core.popup {
                    if reasons.needs_external_probe_timer() {
                        effects.push(Effect::ProbePresentation);
                    }
                }
            }
        }

        Event::GateChanged { gate } => {
            core.gate = gate;
            if let PopupState::HiddenDuringTransfer(_) = &core.popup {
                // 전송이 완료(Ready)될 때까지 유지
            } else if core.offer.offer().is_some() {
                let is_open_or_opening = matches!(core.popup, PopupState::Open { .. } | PopupState::Opening { .. });
                let reasons = current_gate_reasons(gate);
                if is_open_or_opening
                    && (reasons.locked_or_secure || reasons.busy_mode || reasons.onboarding_open || reasons.shortcut_capture)
                {
                    effects.push(Effect::HideWindow);
                    if let Some(offer_id) = core.offer.offer().map(|o| o.id.clone()) {
                        enter_deferred(core, offer_id, reasons, &now, &mut effects);
                        schedule_external_probe_if_needed(core, now.clock.mono_ms);
                    }
                } else if matches!(core.popup, PopupState::Deferred { .. } | PopupState::Hidden | PopupState::Suppressed { .. }) {
                    apply_popup_evaluation(core, &now, false, false, &mut effects);
                }
            }
        }

        Event::MidnightOrTimeJump => {
            if core.suppression.snooze.as_ref().is_some_and(|h| h.local_date != now.local_date) {
                core.suppression.snooze = None;
            }
            if let Some(hide) = &core.suppression.session_hide {
                if hide.local_date != now.local_date {
                    core.suppression.session_hide = None;
                }
            }
            if core.offer.offer().is_some() && !matches!(core.popup, PopupState::Open { .. } | PopupState::Opening { .. } | PopupState::HiddenDuringTransfer(_)) {
                apply_popup_evaluation(core, &now, false, false, &mut effects);
            } else {
                sync_midnight_deadline(core, &now);
            }
        }

        Event::ResumeOrUnlock { is_unlock } => {
            // 자정 경과 등 재평가
            if core.offer.offer().is_some() && !matches!(core.popup, PopupState::Open { .. } | PopupState::Opening { .. } | PopupState::HiddenDuringTransfer(_)) {
                apply_popup_evaluation(core, &now, false, false, &mut effects);
            } else {
                sync_midnight_deadline(core, &now);
            }
            if !core.auto_enabled || core.offer.is_transfer_active() {
                return effects;
            }
            let elapsed_ok = core.last_success_unix == 0
                || core.last_success_unix > now.clock.unix_secs.saturating_add(CLOCK_BACKWARD_TOLERANCE_SECS)
                || now.clock.unix_secs.saturating_sub(core.last_success_unix) >= RESUME_MIN_GUARD_SECS;
            if !elapsed_ok {
                return effects;
            }
            if core.server_backoff_remaining_secs(now.clock).is_some() {
                return effects;
            }
            let delay_ms = core.rand_range_inclusive(10_000, 25_000);
            let target_ms = now.clock.mono_ms + delay_ms;
            let trigger = if is_unlock { CheckTrigger::Unlock } else { CheckTrigger::Resume };
            match &mut core.poll {
                PollState::Waiting(existing) => {
                    // 이미 지났거나 10~25초보다 먼 대기 마감은 복귀 지연 시점으로 재조정하고, 정상 범위 내 선행 예약은 유지한다.
                    if existing.at_mono_ms > target_ms || existing.at_mono_ms <= now.clock.mono_ms {
                        existing.at_mono_ms = target_ms;
                        existing.trigger = trigger;
                    }
                }
                PollState::Backoff { cause: RetryCause::BootOffline(_), .. } | PollState::Disabled => {
                    core.poll = PollState::Waiting(Deadline {
                        at_mono_ms: target_ms,
                        trigger,
                    });
                }
                PollState::Backoff { until, cause: RetryCause::ServerRateLimit } if until.at_mono_ms <= now.clock.mono_ms => {
                    core.poll = PollState::Waiting(Deadline {
                        at_mono_ms: target_ms,
                        trigger,
                    });
                }
                _ => {}
            }
        }

        Event::SetAutoEnabled { enabled } => {
            let was_enabled = core.auto_enabled;
            core.auto_enabled = enabled;
            if !enabled {
                let keep_running_manual = matches!(core.poll, PollState::Checking { .. }) && !core.manual_waiters.is_empty();
                if !keep_running_manual {
                    core.poll = PollState::Disabled;
                    drain_manual_waiters(core, ManualFinishReason::Cancelled, &mut effects);
                }
                core.deadlines.show_retry_at_mono_ms = None;
                core.show_retry_count = 0;
                // 자동 확인을 끄면 미리 받기도 하지 않는다.
                if matches!(core.prefetch, Prefetch::Running { .. }) {
                    reset_prefetch(core, &mut effects);
                }
                if !core.offer.is_busy_with_transfer() {
                    core.deadlines.external_probe_at_mono_ms = None;
                }
                if let Some(offer_id) = core.offer.offer().map(|o| o.id.clone()) {
                    if matches!(core.popup, PopupState::Deferred { .. }) {
                        core.popup = PopupState::Suppressed {
                            offer: offer_id,
                            reason: Suppression::AutoDisabled,
                        };
                    }
                }
                sync_midnight_deadline(core, &now);
            } else if !was_enabled {
                if !matches!(core.poll, PollState::Checking { .. }) {
                    if let Some(rem) = core.server_backoff_remaining_secs(now.clock) {
                        core.poll = PollState::Backoff {
                            until: Deadline {
                                at_mono_ms: now.clock.mono_ms + rem * 1000,
                                trigger: CheckTrigger::AutoEnabled,
                            },
                            cause: RetryCause::ServerRateLimit,
                        };
                    } else {
                        core.poll = PollState::Waiting(Deadline {
                            at_mono_ms: now.clock.mono_ms + 3_000,
                            trigger: CheckTrigger::AutoEnabled,
                        });
                    }
                }
                if matches!(core.popup, PopupState::Suppressed { reason: Suppression::AutoDisabled, .. }) {
                    apply_popup_evaluation(core, &now, false, false, &mut effects);
                } else {
                    sync_midnight_deadline(core, &now);
                }
            }
        }

        Event::ManualCheck { request_id } => {
            if core.offer.is_transfer_active() {
                effects.push(Effect::FinishManualChecks {
                    request_ids: vec![request_id],
                    reason: ManualFinishReason::Active,
                });
                if core.offer.offer().is_some() {
                    apply_popup_evaluation(core, &now, true, true, &mut effects);
                }
                return effects;
            }
            if let Some(rem) = core.server_backoff_remaining_secs(now.clock) {
                effects.push(Effect::FinishManualChecks {
                    request_ids: vec![request_id],
                    reason: ManualFinishReason::RateLimited { retry_after_secs: rem },
                });
                return effects;
            }
            match &mut core.poll {
                PollState::Checking {
                    mode: FetchMode::Full, ..
                } => {
                    core.manual_waiters.push(request_id);
                }
                PollState::Checking {
                    mode: FetchMode::Conditional,
                    promote_on_304,
                    ..
                } => {
                    *promote_on_304 = true;
                    core.manual_waiters.push(request_id);
                }
                _ => {
                    core.manual_waiters.push(request_id);
                    start_check(core, FetchMode::Full, CheckTrigger::Manual, now.clock.mono_ms, &mut effects);
                }
            }
        }

        Event::CheckFinished { check_id, outcome } => {
            let (expected_id, trigger, promote_on_304) = match &core.poll {
                PollState::Checking {
                    id,
                    trigger,
                    promote_on_304,
                    ..
                } => (*id, *trigger, *promote_on_304),
                _ => {
                    effects.push(Effect::LogEvent {
                        event: "stale_result_dropped",
                        outcome: "not_checking",
                        check_id: Some(check_id.0),
                        job_id: None,
                        http: None,
                    });
                    return effects;
                }
            };
            if expected_id != check_id {
                effects.push(Effect::LogEvent {
                    event: "stale_result_dropped",
                    outcome: "check_id_mismatch",
                    check_id: Some(check_id.0),
                    job_id: None,
                    http: None,
                });
                return effects;
            }

            let had_manual_waiters = !core.manual_waiters.is_empty();
            match outcome {
                CheckOutcome::NotModified { release_seq, offer, http_status } => {
                    core.last_success_unix = now.clock.unix_secs;
                    core.server_backoff_until_mono_ms = None;
                    core.retry_not_before_unix = 0;
                    core.rate_limit_streak = 0;
                    if release_seq > core.last_release_seq {
                        core.last_release_seq = release_seq;
                        effects.push(Effect::SaveReleaseSeq(release_seq));
                    }
                    effects.push(Effect::SaveStateFile {
                        last_success_unix: core.last_success_unix,
                        retry_not_before_unix: core.retry_not_before_unix,
                    });
                    effects.push(Effect::LogEvent {
                        event: "check_finished",
                        outcome: "not_modified",
                        check_id: Some(check_id.0),
                        job_id: None,
                        http: Some(http_status),
                    });

                    // B-12: 조건부 확인이 304로 끝났는데 대기 중인 Manual 요청이 합류해 있다면,
                    // 대기자 전원을 Manual 무조건부 전체 확인 1회로 승격해 서명 검증까지 마친다.
                    if promote_on_304 && !core.manual_waiters.is_empty() {
                        if let Some(cached_offer) = offer {
                            if !core.offer.is_transfer_active() && matches!(core.offer, OfferLifecycle::Empty) {
                                core.offer = OfferLifecycle::Available(cached_offer);
                                core.revision += 1;
                                effects.push(Effect::PublishSnapshot);
                            }
                        }
                        if core.offer.offer().is_some() {
                            apply_popup_evaluation(core, &now, false, false, &mut effects);
                        }
                        start_check(core, FetchMode::Full, CheckTrigger::Manual, now.clock.mono_ms, &mut effects);
                        return effects;
                    }

                    schedule_next_auto_poll(core, now.clock);
                    if let Some(cached_offer) = offer {
                        apply_verified_offer(core, Some(cached_offer), had_manual_waiters, http_status, &now, &mut effects);
                    } else {
                        if core.offer.offer().is_some() {
                            apply_popup_evaluation(core, &now, had_manual_waiters, false, &mut effects);
                        }
                        let reason = manual_reason_for_current_state(core);
                        drain_manual_waiters(core, reason, &mut effects);
                    }
                }

                CheckOutcome::Fresh {
                    release_seq,
                    offer: maybe_offer,
                    http_status,
                } => {
                    core.last_success_unix = now.clock.unix_secs;
                    core.server_backoff_until_mono_ms = None;
                    core.retry_not_before_unix = 0;
                    core.rate_limit_streak = 0;
                    if release_seq > core.last_release_seq {
                        core.last_release_seq = release_seq;
                        effects.push(Effect::SaveReleaseSeq(release_seq));
                    }
                    effects.push(Effect::SaveStateFile {
                        last_success_unix: core.last_success_unix,
                        retry_not_before_unix: core.retry_not_before_unix,
                    });
                    schedule_next_auto_poll(core, now.clock);
                    apply_verified_offer(core, maybe_offer, had_manual_waiters, http_status, &now, &mut effects);
                }

                CheckOutcome::RateLimited { status, retry_after_secs } => {
                    let base = if let Some(explicit) = retry_after_secs {
                        core.rate_limit_streak = 0;
                        explicit.clamp(1, 86_400)
                    } else {
                        let exp = SERVER_BACKOFF_FALLBACK_CAP_SECS
                            .saturating_mul(1u64 << core.rate_limit_streak.min(3))
                            .min(900);
                        core.rate_limit_streak = core.rate_limit_streak.saturating_add(1).min(4);
                        exp
                    };
                    let jitter = core.rand_range_inclusive(10, 60);
                    let wait_secs = base.saturating_add(jitter);
                    core.server_backoff_until_mono_ms = Some(now.clock.mono_ms.saturating_add(wait_secs.saturating_mul(1000)));
                    core.retry_not_before_unix = now.clock.unix_secs.saturating_add(wait_secs);
                    effects.push(Effect::SaveStateFile {
                        last_success_unix: core.last_success_unix,
                        retry_not_before_unix: core.retry_not_before_unix,
                    });
                    if core.auto_enabled {
                        // 수동 요청이 429로 종결된 뒤 자동 재시도는 Manual 포커스 없이 Periodic으로 내린다.
                        let next_trigger = if trigger == CheckTrigger::Manual { CheckTrigger::Periodic } else { trigger };
                        core.poll = PollState::Backoff {
                            until: Deadline {
                                at_mono_ms: now.clock.mono_ms + wait_secs * 1000,
                                trigger: next_trigger,
                            },
                            cause: RetryCause::ServerRateLimit,
                        };
                    } else {
                        core.poll = PollState::Disabled;
                    }
                    effects.push(Effect::LogEvent {
                        event: "check_finished",
                        outcome: "rate_limited",
                        check_id: Some(check_id.0),
                        job_id: None,
                        http: Some(status),
                    });
                    drain_manual_waiters(core, ManualFinishReason::RateLimited { retry_after_secs: wait_secs }, &mut effects);
                }

                CheckOutcome::Error { http_status, retryable } => {
                    if retryable {
                        schedule_error_retry_or_next_poll(core, trigger, now.clock);
                    } else {
                        schedule_next_auto_poll(core, now.clock);
                    }
                    effects.push(Effect::LogEvent {
                        event: "check_finished",
                        outcome: "failed",
                        check_id: Some(check_id.0),
                        job_id: None,
                        http: http_status,
                    });
                    drain_manual_waiters(core, ManualFinishReason::Failed, &mut effects);
                }

                CheckOutcome::Cancelled => {
                    schedule_next_auto_poll(core, now.clock);
                    effects.push(Effect::LogEvent {
                        event: "check_finished",
                        outcome: "cancelled",
                        check_id: Some(check_id.0),
                        job_id: None,
                        http: None,
                    });
                    drain_manual_waiters(core, ManualFinishReason::Cancelled, &mut effects);
                }
            }
        }

        Event::ShowWindowResult { ticket, shown, blocked_gate } => {
            if let PopupState::Opening { offer, ticket: cur_ticket, focus } = core.popup.clone() {
                if cur_ticket == ticket {
                    if shown {
                        core.show_retry_count = 0;
                        core.deadlines.show_retry_at_mono_ms = None;
                        if let Some(since) = core.deferred_since_unix.take() {
                            // 손으로 연 창은 보류가 풀린 것이 아니므로 기다린 시간을 남기지 않는다.
                            if !focus {
                                effects.push(Effect::RecordAction(UpdateActionRecord::PopupResumed {
                                    waited_bucket: waited_bucket(now.clock.unix_secs.saturating_sub(since)),
                                }));
                            }
                        }
                        core.popup = PopupState::Open { offer };
                        effects.push(Effect::LogEvent {
                            event: "popup_shown",
                            outcome: "ok",
                            check_id: None,
                            job_id: None,
                            http: None,
                        });
                    } else if let Some(gate) = blocked_gate {
                        core.gate = gate;
                        let reasons = current_gate_reasons(gate);
                        enter_deferred(core, offer, reasons, &now, &mut effects);
                        schedule_external_probe_if_needed(core, now.clock.mono_ms);
                    } else {
                        core.popup = PopupState::Hidden;
                        if !focus && core.auto_enabled && core.show_retry_count < MAX_SHOW_RETRY_ATTEMPTS {
                            core.show_retry_count += 1;
                            core.deadlines.show_retry_at_mono_ms = Some(now.clock.mono_ms + SHOW_RETRY_DELAY_MS);
                        }
                    }
                }
            }
        }

        Event::RequestTransfer { expected_offer_id } => {
            if let OfferLifecycle::Error {
                offer,
                retry: RetryAction::Reapply,
                ..
            } = &core.offer
            {
                if offer.id == expected_offer_id {
                    let offer_clone = offer.clone();
                    if offer_clone.expires_at.is_some_and(|exp| now.clock.unix_secs > exp) {
                        core.offer = OfferLifecycle::Error {
                            offer: offer_clone,
                            step: Step::Apply,
                            retry: RetryAction::Redownload,
                            message: ERR_FEED_EXPIRED_KEY.into(),
                        };
                        core.revision += 1;
                        effects.push(Effect::PublishSnapshot);
                        return effects;
                    }
                    let job_id = core.alloc_job_id();
                    core.offer = OfferLifecycle::Applying {
                        job_id,
                        offer: offer_clone.clone(),
                    };
                    core.revision += 1;
                    effects.push(Effect::PublishSnapshot);
                    effects.push(Effect::ApplyReady {
                        job_id,
                        offer: offer_clone,
                    });
                    return effects;
                }
            }
            if let OfferLifecycle::Available(o) = &core.offer {
                if o.id == expected_offer_id {
                    let offer = o.clone();
                    match std::mem::take(&mut core.prefetch) {
                        // 미리 받아 검증까지 끝났으면 누르는 즉시 적용한다(적용 직전 재검사는 실행기가 그대로 한다).
                        Prefetch::Ready { job_id, offer_id } if offer_id == offer.id && !offer.expires_at.is_some_and(|exp| now.clock.unix_secs > exp) => {
                            core.offer = OfferLifecycle::Applying { job_id, offer: offer.clone() };
                            core.deadlines.external_probe_at_mono_ms = None;
                            core.revision += 1;
                            effects.push(Effect::PublishSnapshot);
                            effects.push(Effect::ApplyReady { job_id, offer });
                            return effects;
                        }
                        // 아직 받는 중이면 그 작업을 그대로 화면 전송으로 넘긴다(처음부터 다시 받지 않는다).
                        Prefetch::Running { job_id, offer_id } if offer_id == offer.id => {
                            core.offer = OfferLifecycle::Downloading { job_id, offer };
                            core.deadlines.external_probe_at_mono_ms = None;
                            core.revision += 1;
                            effects.push(Effect::PublishSnapshot);
                            return effects;
                        }
                        other => {
                            core.prefetch = other;
                            reset_prefetch(core, &mut effects);
                        }
                    }
                }
            }
            let current_offer = match &core.offer {
                OfferLifecycle::Available(o) | OfferLifecycle::Error { offer: o, .. } if o.id == expected_offer_id => o.clone(),
                _ => {
                    effects.push(Effect::LogEvent {
                        event: "stale_result_dropped",
                        outcome: "offer_id_mismatch_transfer",
                        check_id: None,
                        job_id: None,
                        http: None,
                    });
                    effects.push(Effect::PublishSnapshot);
                    return effects;
                }
            };
            let job_id = core.alloc_job_id();
            core.offer = OfferLifecycle::Downloading {
                job_id,
                offer: current_offer.clone(),
            };
            core.deadlines.external_probe_at_mono_ms = None;
            core.revision += 1;
            effects.push(Effect::PublishSnapshot);
            effects.push(Effect::StartDownload {
                job_id,
                offer: current_offer,
            });
        }

        Event::CancelTransfer => {
            if let OfferLifecycle::Downloading { job_id, .. } | OfferLifecycle::Verifying { job_id, .. } = &core.offer {
                effects.push(Effect::CancelTransfer { job_id: *job_id });
            }
        }

        Event::TransferFinished { job_id, outcome } => {
            let offer = match &core.offer {
                OfferLifecycle::Downloading { job_id: cur_id, offer } | OfferLifecycle::Verifying { job_id: cur_id, offer } if *cur_id == job_id => {
                    offer.clone()
                }
                _ => {
                    effects.push(Effect::LogEvent {
                        event: "stale_result_dropped",
                        outcome: "job_id_mismatch_transfer",
                        check_id: None,
                        job_id: Some(job_id.0),
                        http: None,
                    });
                    return effects;
                }
            };
            let was_hidden_during_transfer = matches!(core.popup, PopupState::HiddenDuringTransfer(j) if j == job_id);
            match outcome {
                TransferOutcome::Ready => {
                    core.offer = OfferLifecycle::Ready { job_id, offer: offer.clone() };
                    core.revision += 1;
                    effects.push(Effect::PublishSnapshot);
                    effects.push(Effect::LogEvent {
                        event: "transfer_finished",
                        outcome: "ready",
                        check_id: None,
                        job_id: Some(job_id.0),
                        http: None,
                    });
                    if was_hidden_during_transfer {
                        apply_popup_evaluation(core, &now, false, true, &mut effects);
                    }
                }
                TransferOutcome::PortableCompleted => {
                    core.offer = OfferLifecycle::Completed(offer.id.clone());
                    core.popup = PopupState::Hidden;
                    core.deadlines.external_probe_at_mono_ms = None;
                    sync_midnight_deadline(core, &now);
                    core.revision += 1;
                    effects.push(Effect::HideWindow);
                    effects.push(Effect::PublishSnapshot);
                    effects.push(Effect::LogEvent {
                        event: "transfer_finished",
                        outcome: "portable_completed",
                        check_id: None,
                        job_id: Some(job_id.0),
                        http: None,
                    });
                }
                TransferOutcome::Cancelled => {
                    let version_norm = normalize_version(&offer.version);
                    if let Some(norm) = version_norm {
                        core.suppression.session_hide = Some(HideRecord {
                            local_date: now.local_date.clone(),
                            max_version: norm,
                        });
                    }
                    core.popup = PopupState::Suppressed {
                        offer: offer.id.clone(),
                        reason: Suppression::SessionHide,
                    };
                    core.offer = OfferLifecycle::Available(offer);
                    sync_midnight_deadline(core, &now);
                    core.revision += 1;
                    effects.push(Effect::PublishSnapshot);
                }
                TransferOutcome::Error { step, retry, message } => {
                    core.offer = OfferLifecycle::Error {
                        offer,
                        step,
                        retry,
                        message,
                    };
                    core.revision += 1;
                    effects.push(Effect::PublishSnapshot);
                    if was_hidden_during_transfer {
                        apply_popup_evaluation(core, &now, false, true, &mut effects);
                    }
                }
            }
        }

        Event::PrefetchFinished { job_id, ready } => {
            let Prefetch::Running { job_id: cur, offer_id } = &core.prefetch else {
                return effects;
            };
            if *cur != job_id {
                return effects;
            }
            let offer_id = offer_id.clone();
            let still_offered = matches!(&core.offer, OfferLifecycle::Available(o) if o.id == offer_id);
            if ready && still_offered {
                core.prefetch = Prefetch::Ready { job_id, offer_id };
                effects.push(Effect::RecordAction(UpdateActionRecord::PrefetchReady));
            } else {
                // 실패·계량 연결·취소는 조용히 지금 흐름(누를 때 받기)으로 돌아간다.
                core.prefetch = Prefetch::Skipped { offer_id };
            }
            effects.push(Effect::LogEvent {
                event: "prefetch",
                outcome: if matches!(core.prefetch, Prefetch::Ready { .. }) { "ready" } else { "skipped" },
                check_id: None,
                job_id: Some(job_id.0),
                http: None,
            });
        }

        Event::RequestRelaunch { expected_offer_id } => {
            let (job_id, offer) = match &core.offer {
                OfferLifecycle::Ready { job_id, offer } if offer.id == expected_offer_id => (*job_id, offer.clone()),
                OfferLifecycle::Error {
                    offer,
                    retry: RetryAction::Reapply,
                    ..
                } if offer.id == expected_offer_id => {
                    let cloned = offer.clone();
                    (core.alloc_job_id(), cloned)
                }
                _ => {
                    effects.push(Effect::LogEvent {
                        event: "stale_result_dropped",
                        outcome: "offer_id_mismatch_relaunch",
                        check_id: None,
                        job_id: None,
                        http: None,
                    });
                    effects.push(Effect::PublishSnapshot);
                    return effects;
                }
            };
            if offer.expires_at.is_some_and(|exp| now.clock.unix_secs > exp) {
                core.offer = OfferLifecycle::Error {
                    offer,
                    step: Step::Apply,
                    retry: RetryAction::Redownload,
                    message: ERR_FEED_EXPIRED_KEY.into(),
                };
                core.revision += 1;
                effects.push(Effect::PublishSnapshot);
                return effects;
            }
            core.offer = OfferLifecycle::Applying {
                job_id,
                offer: offer.clone(),
            };
            core.revision += 1;
            effects.push(Effect::PublishSnapshot);
            effects.push(Effect::ApplyReady { job_id, offer });
        }

        Event::ApplyFinished { job_id, outcome } => {
            let offer = match &core.offer {
                OfferLifecycle::Applying { job_id: cur_id, offer } if *cur_id == job_id => offer.clone(),
                _ => return effects,
            };
            match outcome {
                ApplyOutcome::LaunchedExit => {
                    effects.push(Effect::LogEvent {
                        event: "apply_prepared",
                        outcome: "ok",
                        check_id: None,
                        job_id: Some(job_id.0),
                        http: None,
                    });
                }
                ApplyOutcome::PortableCompleted => {
                    core.offer = OfferLifecycle::Completed(offer.id.clone());
                    core.popup = PopupState::Hidden;
                    core.deadlines.external_probe_at_mono_ms = None;
                    sync_midnight_deadline(core, &now);
                    core.revision += 1;
                    effects.push(Effect::HideWindow);
                    effects.push(Effect::PublishSnapshot);
                    effects.push(Effect::LogEvent {
                        event: "transfer_finished",
                        outcome: "portable_completed",
                        check_id: None,
                        job_id: Some(job_id.0),
                        http: None,
                    });
                }
                ApplyOutcome::BusyKeepReady => {
                    core.offer = OfferLifecycle::Ready { job_id, offer };
                    core.revision += 1;
                    effects.push(Effect::PublishSnapshot);
                    effects.push(Effect::LogEvent {
                        event: "apply_rollback",
                        outcome: "busy_kept_ready",
                        check_id: None,
                        job_id: Some(job_id.0),
                        http: None,
                    });
                }
                ApplyOutcome::Withdrawn { release_seq } => {
                    if release_seq > core.last_release_seq {
                        core.last_release_seq = release_seq;
                        effects.push(Effect::SaveReleaseSeq(release_seq));
                    }
                    core.offer = OfferLifecycle::Empty;
                    core.deadlines.external_probe_at_mono_ms = None;
                    if matches!(core.popup, PopupState::Open { .. } | PopupState::Opening { .. }) {
                        effects.push(Effect::HideWindow);
                    }
                    core.popup = PopupState::Hidden;
                    sync_midnight_deadline(core, &now);
                    core.revision += 1;
                    effects.push(Effect::PublishSnapshot);
                    effects.push(Effect::LogEvent {
                        event: "apply_rollback",
                        outcome: "withdrawn",
                        check_id: None,
                        job_id: Some(job_id.0),
                        http: None,
                    });
                }
                ApplyOutcome::Superseded { release_seq, offer: new_offer } => {
                    if release_seq > core.last_release_seq {
                        core.last_release_seq = release_seq;
                        effects.push(Effect::SaveReleaseSeq(release_seq));
                    }
                    if core.suppression.inflight_blocked_version.as_deref() != Some(new_offer.version.as_str()) {
                        core.suppression.inflight_blocked_version = None;
                    }
                    core.prefetch = Prefetch::Idle;
                    core.offer = OfferLifecycle::Available(new_offer);
                    core.revision += 1;
                    effects.push(Effect::PublishSnapshot);
                    apply_popup_evaluation(core, &now, true, true, &mut effects);
                    effects.push(Effect::LogEvent {
                        event: "apply_rollback",
                        outcome: "superseded",
                        check_id: None,
                        job_id: Some(job_id.0),
                        http: None,
                    });
                }
                ApplyOutcome::Failed { message, retry } => {
                    core.offer = OfferLifecycle::Error {
                        offer,
                        step: Step::Apply,
                        retry,
                        message,
                    };
                    core.revision += 1;
                    effects.push(Effect::PublishSnapshot);
                    effects.push(Effect::LogEvent {
                        event: "apply_rollback",
                        outcome: "restored",
                        check_id: None,
                        job_id: Some(job_id.0),
                        http: None,
                    });
                }
            }
        }

        Event::HidePopup => {
            effects.push(Effect::HideWindow);
            core.deadlines.external_probe_at_mono_ms = None;
            core.deferred_since_unix = None;
            if let Some(job_id) = core.offer.active_transfer_job() {
                core.popup = PopupState::HiddenDuringTransfer(job_id);
                sync_midnight_deadline(core, &now);
                return effects;
            }
            if let Some(offer) = core.offer.offer().cloned() {
                if let Some(new_norm) = normalize_version(&offer.version) {
                    core.suppression.session_hide = Some(HideRecord::raised(core.suppression.session_hide.as_ref(), &now.local_date, new_norm));
                }
                core.popup = PopupState::Suppressed {
                    offer: offer.id,
                    reason: Suppression::SessionHide,
                };
            } else {
                core.popup = PopupState::Hidden;
            }
            sync_midnight_deadline(core, &now);
        }

        Event::SnoozeToday => {
            effects.push(Effect::HideWindow);
            core.deadlines.external_probe_at_mono_ms = None;
            core.deferred_since_unix = None;
            // 미룬 판까지만 가린다 — 같은 날 더 높은 판이 나오면 다시 띄운다.
            let offer_norm = core.offer.offer().and_then(|o| normalize_version(&o.version)).unwrap_or([0; 4]);
            let record = HideRecord::raised(core.suppression.snooze.as_ref(), &now.local_date, offer_norm);
            effects.push(Effect::SaveSnooze(encode_snooze_setting(&record)));
            core.suppression.snooze = Some(record);
            if let Some(job_id) = core.offer.active_transfer_job() {
                effects.push(Effect::CancelTransfer { job_id });
            }
            if matches!(core.prefetch, Prefetch::Running { .. }) {
                reset_prefetch(core, &mut effects);
            }
            if let Some(offer_id) = core.offer.offer().map(|o| o.id.clone()) {
                core.popup = PopupState::Suppressed {
                    offer: offer_id,
                    reason: Suppression::SnoozedToday,
                };
            } else {
                core.popup = PopupState::Hidden;
            }
            sync_midnight_deadline(core, &now);
        }

        Event::UserReturn => {
            // 평소 대기 중일 때만 앞당긴다: 확인 중·서버 백오프·오프라인 재시도·꺼짐·전송 중에는 그대로 둔다.
            if !core.auto_enabled || core.offer.is_transfer_active() || !matches!(core.poll, PollState::Waiting(_)) {
                return effects;
            }
            if !user_return_check_due(core, now.clock) || core.server_backoff_remaining_secs(now.clock).is_some() {
                return effects;
            }
            start_check(core, FetchMode::Conditional, CheckTrigger::UserReturn, now.clock.mono_ms, &mut effects);
        }

        Event::OpenManualWindow => {
            if core.offer.offer().is_none() {
                return effects;
            }
            apply_popup_evaluation(core, &now, true, true, &mut effects);
        }

        Event::Shutdown => {
            core.poll = PollState::Stopping;
            core.deadlines.external_probe_at_mono_ms = None;
            core.deadlines.midnight_at_mono_ms = None;
            if let Some(job_id) = core.offer.active_transfer_job() {
                effects.push(Effect::CancelTransfer { job_id });
            }
            if let Prefetch::Running { job_id, .. } = core.prefetch {
                effects.push(Effect::CancelTransfer { job_id });
            }
            drain_manual_waiters(core, ManualFinishReason::Cancelled, &mut effects);
            effects.push(Effect::SaveStateFile {
                last_success_unix: core.last_success_unix,
                retry_not_before_unix: core.retry_not_before_unix,
            });
        }
    }

    effects
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_clock(mono_ms: u64, unix_secs: u64, date: &str) -> ClockAndDate {
        ClockAndDate {
            clock: ClockSample { mono_ms, unix_secs },
            local_date: date.into(),
            secs_until_local_midnight: 43_200,
        }
    }

    fn mk_core(auto: bool, last_success: u64, retry_not_before: u64) -> SchedulerCore {
        SchedulerCore::new(
            SchedulerConfig {
                platform: PlatformKind::Windows,
                current_version: "1.0.0".into(),
                auto_enabled: auto,
                last_success_unix: last_success,
                retry_not_before_unix: retry_not_before,
                last_release_seq: 1,
                delay_override_secs: None,
            },
            SuppressionPolicy::default(),
            GateSnapshot::default(),
            42,
        )
    }

    fn mk_offer(ver: &str, seq: u64) -> Offer {
        Offer {
            id: format!("win:{seq}:{ver}:nsis:abc"),
            version: ver.into(),
            release_seq: seq,
            expires_at: Some(2_000_000_000),
            action_kind: OfferActionKind::Install,
        }
    }

    #[test]
    fn t01_콜드_부팅_시작은_15에서_60초_사이로_예약한다() {
        let mut core = mk_core(true, 0, 0);
        reduce(&mut core, Event::Startup { os_uptime_secs: Some(30) }, mk_clock(1000, 1_760_000_000, "2026-12-01"));
        assert!(matches!(core.poll, PollState::Waiting(d) if (16_000..=61_000).contains(&d.at_mono_ms) && d.trigger == CheckTrigger::Startup));
    }

    #[test]
    fn t02_일반_재실행은_2에서_5초_사이로_예약한다() {
        let mut core = mk_core(true, 0, 0);
        reduce(&mut core, Event::Startup { os_uptime_secs: Some(600) }, mk_clock(1000, 1_760_000_000, "2026-12-01"));
        assert!(matches!(core.poll, PollState::Waiting(d) if (3_000..=6_000).contains(&d.at_mono_ms) && d.trigger == CheckTrigger::Startup));
    }

    #[test]
    fn t03_uptime_조회_실패는_보수적으로_콜드_부팅_15에서_60초를_쓴다() {
        let mut core = mk_core(true, 0, 0);
        reduce(&mut core, Event::Startup { os_uptime_secs: None }, mk_clock(0, 1_760_000_000, "2026-12-01"));
        assert!(matches!(core.poll, PollState::Waiting(d) if (15_000..=60_000).contains(&d.at_mono_ms)));
    }

    #[test]
    fn t04_60초_쿨다운_미경과_재실행은_남은_쿨다운과_독립_지터_시점에_1회_예약한다() {
        let now_u = 1_760_000_100;
        let mut core = mk_core(true, now_u - 50, 0);
        reduce(&mut core, Event::Startup { os_uptime_secs: Some(500) }, mk_clock(0, now_u, "2026-12-01"));
        // 남은 10초 + 독립 지터 2~10초 -> 12_000..=20_000
        assert!(matches!(
            core.poll,
            PollState::Waiting(d) if (12_000..=20_000).contains(&d.at_mono_ms) && d.trigger == CheckTrigger::RelaunchCooldown
        ));
    }

    #[test]
    fn t05_시계_역행_감지_시_쿨다운을_즉시_해제한다() {
        let now_u = 1_760_000_000;
        let mut core = mk_core(true, now_u + 5000, 0);
        reduce(&mut core, Event::Startup { os_uptime_secs: Some(500) }, mk_clock(0, now_u, "2026-12-01"));
        assert_eq!(core.last_success_unix, 0);
        assert!(matches!(core.poll, PollState::Waiting(d) if d.at_mono_ms <= 5_000 && d.trigger == CheckTrigger::Startup));
    }

    #[test]
    fn t06_delay_override_0은_즉시_시작을_예약하고_3600으로_클램프한다() {
        let mut core = mk_core(true, 1_760_000_090, 0);
        core.delay_override_secs = Some(0);
        reduce(&mut core, Event::Startup { os_uptime_secs: Some(10) }, mk_clock(100, 1_760_000_100, "2026-12-01"));
        assert!(matches!(core.poll, PollState::Waiting(d) if d.at_mono_ms == 100));

        let mut clamped = SchedulerCore::new(
            SchedulerConfig {
                platform: PlatformKind::MacOs,
                current_version: "1.0.0".into(),
                auto_enabled: true,
                last_success_unix: 0,
                retry_not_before_unix: 0,
                last_release_seq: 0,
                delay_override_secs: Some(99_999),
            },
            SuppressionPolicy::default(),
            GateSnapshot::default(),
            1,
        );
        assert_eq!(clamped.delay_override_secs, Some(3600));
        reduce(&mut clamped, Event::Startup { os_uptime_secs: Some(10) }, mk_clock(0, 1_760_000_100, "2026-12-01"));
        assert!(matches!(clamped.poll, PollState::Waiting(d) if d.at_mono_ms == 3_600_000));
    }

    #[test]
    fn t07_부팅_오프라인_백오프_3회_후_정규_15분_주기로_합류한다() {
        let mut core = mk_core(true, 0, 0);
        core.delay_override_secs = Some(0);
        reduce(&mut core, Event::Startup { os_uptime_secs: Some(500) }, mk_clock(0, 1000, "2026-12-01"));
        let mut delays = Vec::new();
        for step in 0..4 {
            let PollState::Waiting(d) = core.poll else {
                if let PollState::Backoff { until, .. } = core.poll {
                    let eff = reduce(&mut core, Event::Tick, mk_clock(until.at_mono_ms, 1000 + until.at_mono_ms / 1000, "2026-12-01"));
                    let CheckId(cid) = match eff.into_iter().find_map(|e| match e { Effect::RunCheck { check_id, .. } => Some(check_id), _ => None }) {
                        Some(id) => id,
                        None => panic!("expected check"),
                    };
                    let now_m = until.at_mono_ms + 100;
                    reduce(&mut core, Event::CheckFinished { check_id: CheckId(cid), outcome: CheckOutcome::Error { http_status: None, retryable: true } }, mk_clock(now_m, 1000 + now_m / 1000, "2026-12-01"));
                    if let PollState::Backoff { until: next_u, .. } = core.poll {
                        delays.push(next_u.at_mono_ms - now_m);
                    }
                    continue;
                }
                panic!("step {step}: unexpected state {:?}", core.poll);
            };
            let eff = reduce(&mut core, Event::Tick, mk_clock(d.at_mono_ms, 1000, "2026-12-01"));
            let cid = eff.into_iter().find_map(|e| match e { Effect::RunCheck { check_id, .. } => Some(check_id), _ => None }).unwrap();
            reduce(&mut core, Event::CheckFinished { check_id: cid, outcome: CheckOutcome::Error { http_status: None, retryable: true } }, mk_clock(10, 1000, "2026-12-01"));
            if let PollState::Backoff { until: next_u, .. } = core.poll {
                delays.push(next_u.at_mono_ms - 10);
            }
        }
        assert_eq!(delays.len(), 3);
        assert!((12_000..=18_000).contains(&delays[0]));
        assert!((48_000..=72_000).contains(&delays[1]));
        assert!((192_000..=288_000).contains(&delays[2]));
        assert!(matches!(core.poll, PollState::Waiting(d) if d.trigger == CheckTrigger::Periodic));
    }

    #[test]
    fn t08_서명_형식_오류는_부팅_재시도를_하지_않는다() {
        let mut core = mk_core(true, 0, 0);
        core.delay_override_secs = Some(0);
        reduce(&mut core, Event::Startup { os_uptime_secs: Some(500) }, mk_clock(0, 1000, "2026-12-01"));
        let eff = reduce(&mut core, Event::Tick, mk_clock(0, 1000, "2026-12-01"));
        let cid = eff.into_iter().find_map(|e| match e { Effect::RunCheck { check_id, .. } => Some(check_id), _ => None }).unwrap();
        reduce(&mut core, Event::CheckFinished { check_id: cid, outcome: CheckOutcome::Error { http_status: None, retryable: false } }, mk_clock(10, 1000, "2026-12-01"));
        assert!(matches!(core.poll, PollState::Waiting(d) if d.trigger == CheckTrigger::Periodic));
    }

    #[test]
    fn t09_server_retry_after_600초는_300초_상한으로_잘리지_않고_manual도_지킨다() {
        let mut core = mk_core(true, 0, 0);
        reduce(&mut core, Event::ManualCheck { request_id: "r1".into() }, mk_clock(0, 1000, "2026-12-01"));
        let PollState::Checking { id, .. } = core.poll else { panic!() };
        reduce(&mut core, Event::CheckFinished { check_id: id, outcome: CheckOutcome::RateLimited { status: 429, retry_after_secs: Some(600) } }, mk_clock(10, 1000, "2026-12-01"));
        assert!(core.retry_not_before_unix >= 1600);
        let eff2 = reduce(&mut core, Event::ManualCheck { request_id: "r2".into() }, mk_clock(20_000, 1020, "2026-12-01"));
        assert!(eff2.iter().any(|e| matches!(e, Effect::FinishManualChecks { reason: ManualFinishReason::RateLimited { retry_after_secs }, .. } if *retry_after_secs >= 580)));
    }

    #[test]
    fn t10_retry_after_문자열과_rfc9110_날짜_파싱이_정확하다() {
        assert_eq!(parse_retry_after(Some("120"), None, 1000), Some(120));
        let base = parse_http_date("Mon, 01 Dec 2026 00:00:00 GMT").unwrap();
        assert_eq!(
            parse_retry_after(Some("Mon, 01 Dec 2026 00:10:00 GMT"), Some("Mon, 01 Dec 2026 00:00:00 GMT"), base + 999),
            Some(600)
        );
    }

    #[test]
    fn t11_resume_5분_가드와_연속_이벤트_병합을_지킨다() {
        let now_u = 1_760_002_000;
        let mut core = mk_core(true, now_u - 100, 0);
        core.poll = PollState::Waiting(Deadline { at_mono_ms: 900_000, trigger: CheckTrigger::Periodic });
        reduce(&mut core, Event::ResumeOrUnlock { is_unlock: false }, mk_clock(0, now_u, "2026-12-01"));
        // 100초 < 300초이므로 앞당기지 않는다
        assert!(matches!(core.poll, PollState::Waiting(d) if d.at_mono_ms == 900_000));

        // 400초 >= 300초이면 10~25초 뒤로 앞당기고, 두 번째 연속 이벤트는 앞 예약을 덮어쓰지 않는다.
        reduce(&mut core, Event::ResumeOrUnlock { is_unlock: false }, mk_clock(0, now_u + 400, "2026-12-01"));
        let first_at = match core.poll { PollState::Waiting(d) => d.at_mono_ms, _ => panic!() };
        assert!((10_000..=25_000).contains(&first_at));
        reduce(&mut core, Event::ResumeOrUnlock { is_unlock: true }, mk_clock(500, now_u + 401, "2026-12-01"));
        let second_at = match core.poll { PollState::Waiting(d) => d.at_mono_ms, _ => panic!() };
        assert!(second_at <= 25_500);
    }

    #[test]
    fn t12_auto_off에서_on_전환_시_3초_후_1회_예약한다() {
        let mut core = mk_core(false, 0, 0);
        reduce(&mut core, Event::SetAutoEnabled { enabled: true }, mk_clock(500, 1000, "2026-12-01"));
        assert!(matches!(core.poll, PollState::Waiting(d) if d.at_mono_ms == 3_500 && d.trigger == CheckTrigger::AutoEnabled));
    }

    #[test]
    fn t13_조건부_304에_manual이_합류하면_무조건부_전체_확인으로_승격한다() {
        let mut core = mk_core(true, 0, 0);
        core.poll = PollState::Waiting(Deadline { at_mono_ms: 0, trigger: CheckTrigger::Periodic });
        let eff = reduce(&mut core, Event::Tick, mk_clock(10, 1000, "2026-12-01"));
        let cid = eff.into_iter().find_map(|e| match e { Effect::RunCheck { check_id, mode, .. } => { assert_eq!(mode, FetchMode::Conditional); Some(check_id) }, _ => None }).unwrap();

        let eff_m = reduce(&mut core, Event::ManualCheck { request_id: "req-1".into() }, mk_clock(20, 1000, "2026-12-01"));
        assert!(eff_m.is_empty());

        let eff_304 = reduce(&mut core, Event::CheckFinished { check_id: cid, outcome: CheckOutcome::NotModified { release_seq: 1, offer: None, http_status: 304 } }, mk_clock(30, 1001, "2026-12-01"));
        assert!(eff_304.iter().any(|e| matches!(e, Effect::RunCheck { mode: FetchMode::Full, trigger: CheckTrigger::Manual, .. })));
        assert!(!eff_304.iter().any(|e| matches!(e, Effect::FinishManualChecks { .. })));
    }

    #[test]
    fn t14_다운로드_중_늦게_도착한_check_finished는_전송_후보를_덮어쓰지_않는다() {
        let mut core = mk_core(true, 0, 0);
        let offer1 = mk_offer("1.0.1", 10);
        let id1 = offer1.id.clone();
        core.offer = OfferLifecycle::Available(offer1);
        let eff_tx = reduce(&mut core, Event::RequestTransfer { expected_offer_id: id1.clone() }, mk_clock(0, 1000, "2026-12-01"));
        assert!(eff_tx.iter().any(|e| matches!(e, Effect::StartDownload { .. })));

        // 잘못된 OfferId로 재요청 시 거부
        let eff_bad = reduce(&mut core, Event::RequestTransfer { expected_offer_id: "win:99:1.0.2:other".into() }, mk_clock(1, 1000, "2026-12-01"));
        assert!(eff_bad.iter().any(|e| matches!(e, Effect::LogEvent { event: "stale_result_dropped", .. })));

        // 확인 출발 중이던 체크가 새 1.0.2와 함께 늦게 도착해도 Downloading(1.0.1)을 유지한다.
        core.poll = PollState::Checking { id: CheckId(7), mode: FetchMode::Full, trigger: CheckTrigger::Periodic, started_mono_ms: 0, promote_on_304: false };
        reduce(&mut core, Event::CheckFinished { check_id: CheckId(7), outcome: CheckOutcome::Fresh { release_seq: 11, offer: Some(mk_offer("1.0.2", 11)), http_status: 200 } }, mk_clock(20, 1001, "2026-12-01"));
        assert!(matches!(&core.offer, OfferLifecycle::Downloading { offer, .. } if offer.id == id1));
    }

    #[test]
    fn t15_x_닫기_억제와_스누즈_계약이_자정과_상위_버전에_따라_다르게_동작한다() {
        let mut core = mk_core(true, 0, 0);
        core.offer = OfferLifecycle::Available(mk_offer("1.0.1", 10));
        reduce(&mut core, Event::HidePopup, mk_clock(10, 1000, "2026-12-01"));
        assert!(matches!(core.popup, PopupState::Suppressed { reason: Suppression::SessionHide, .. }));

        // 같은 날 1.0.2 상위 버전 도착 -> 즉시 표시 허용
        core.poll = PollState::Checking { id: CheckId(2), mode: FetchMode::Conditional, trigger: CheckTrigger::Periodic, started_mono_ms: 20, promote_on_304: false };
        let eff_up = reduce(&mut core, Event::CheckFinished { check_id: CheckId(2), outcome: CheckOutcome::Fresh { release_seq: 11, offer: Some(mk_offer("1.0.2", 11)), http_status: 200 } }, mk_clock(30, 1002, "2026-12-01"));
        assert!(eff_up.iter().any(|e| matches!(e, Effect::ShowWindow { focus: false, .. })));

        // "오늘은 그만" 스누즈는 미룬 판(1.0.2)까지만 억제: 같은 판이 다시 와도 띄우지 않는다
        reduce(&mut core, Event::SnoozeToday, mk_clock(40, 1003, "2026-12-01"));
        core.poll = PollState::Checking { id: CheckId(3), mode: FetchMode::Conditional, trigger: CheckTrigger::Periodic, started_mono_ms: 50, promote_on_304: false };
        let eff_sn = reduce(&mut core, Event::CheckFinished { check_id: CheckId(3), outcome: CheckOutcome::Fresh { release_seq: 12, offer: Some(mk_offer("1.0.2", 12)), http_status: 200 } }, mk_clock(60, 1004, "2026-12-01"));
        assert!(!eff_sn.iter().any(|e| matches!(e, Effect::ShowWindow { .. })));

        // 같은 날 더 높은 1.0.3은 미룬 판보다 높으므로 다시 표시
        core.poll = PollState::Checking { id: CheckId(4), mode: FetchMode::Conditional, trigger: CheckTrigger::Periodic, started_mono_ms: 62, promote_on_304: false };
        let eff_up2 = reduce(&mut core, Event::CheckFinished { check_id: CheckId(4), outcome: CheckOutcome::Fresh { release_seq: 13, offer: Some(mk_offer("1.0.3", 13)), http_status: 200 } }, mk_clock(64, 1005, "2026-12-01"));
        assert!(eff_up2.iter().any(|e| matches!(e, Effect::ShowWindow { focus: false, .. })));
        reduce(&mut core, Event::SnoozeToday, mk_clock(66, 1006, "2026-12-01"));

        // 다음 날 자정 경과 -> 스누즈 해제되어 즉시 표시
        let eff_mid = reduce(&mut core, Event::MidnightOrTimeJump, mk_clock(70, 90_000, "2026-12-02"));
        assert!(eff_mid.iter().any(|e| matches!(e, Effect::ShowWindow { focus: false, .. })));
    }

    #[test]
    fn t16_발표_차단은_보류하고_unknown은_fail_open으로_즉시_표시한다() {
        let mut core = mk_core(true, 0, 0);
        core.gate.presentation = GatePresentation::Blocked;
        core.offer = OfferLifecycle::Available(mk_offer("1.0.1", 10));
        let gate = core.gate;
        let eff_def = reduce(&mut core, Event::GateChanged { gate }, mk_clock(10, 1000, "2026-12-01"));
        assert!(!eff_def.iter().any(|e| matches!(e, Effect::ShowWindow { .. })));
        assert!(matches!(core.popup, PopupState::Deferred { .. }));
        assert!(core.deadlines.external_probe_at_mono_ms.is_some());

        // Unknown(Fail-Open) 또는 Clear로 전환 -> 자동 표시 focus=false
        let unknown_gate = GateSnapshot { presentation: GatePresentation::Unknown, ..core.gate };
        let eff_show = reduce(&mut core, Event::GateChanged { gate: unknown_gate }, mk_clock(20, 1001, "2026-12-01"));
        assert!(eff_show.iter().any(|e| matches!(e, Effect::ShowWindow { focus: false, .. })));
        assert_eq!(core.deadlines.external_probe_at_mono_ms, None);
    }

    #[test]
    fn t17_잠금_또는_스누즈_억제_중에는_외부_전체화면_폴링_타이머를_두지_않는다() {
        let mut core = mk_core(true, 0, 0);
        core.offer = OfferLifecycle::Available(mk_offer("1.0.1", 10));
        core.gate = GateSnapshot {
            mode_idle: true,
            presentation: GatePresentation::Blocked,
            locked_or_secure: true,
            onboarding_open: false,
            shortcut_capture: false,
        };
        let gate = core.gate;
        reduce(&mut core, Event::GateChanged { gate }, mk_clock(10, 1000, "2026-12-01"));
        assert_eq!(core.deadlines.external_probe_at_mono_ms, None);
    }

    #[test]
    fn t18_서명된_철회_noupdate_수신_시_유휴_후보와_팝업을_무효화한다() {
        let mut core = mk_core(true, 0, 0);
        core.offer = OfferLifecycle::Available(mk_offer("1.0.1", 10));
        core.popup = PopupState::Open { offer: "win:10:1.0.1:nsis:abc".into() };
        core.poll = PollState::Checking { id: CheckId(4), mode: FetchMode::Full, trigger: CheckTrigger::Periodic, started_mono_ms: 0, promote_on_304: false };
        let eff = reduce(&mut core, Event::CheckFinished { check_id: CheckId(4), outcome: CheckOutcome::Fresh { release_seq: 11, offer: None, http_status: 200 } }, mk_clock(50, 1005, "2026-12-01"));
        assert_eq!(core.offer, OfferLifecycle::Empty);
        assert!(eff.iter().any(|e| matches!(e, Effect::HideWindow)));
        assert!(eff.iter().any(|e| matches!(e, Effect::PublishSnapshot)));
    }

    #[test]
    fn t19_숨긴_다운로드가_ready에_도달하면_게이트를_재평가하고_스누즈면_재표시하지_않는다() {
        let mut core = mk_core(true, 0, 0);
        let offer = mk_offer("1.0.1", 10);
        core.offer = OfferLifecycle::Downloading { job_id: JobId(9), offer };
        reduce(&mut core, Event::HidePopup, mk_clock(10, 1000, "2026-12-01"));
        assert_eq!(core.popup, PopupState::HiddenDuringTransfer(JobId(9)));

        // 게이트 Clear 시 Ready 도달 -> 자동 표시
        let eff = reduce(&mut core, Event::TransferFinished { job_id: JobId(9), outcome: TransferOutcome::Ready }, mk_clock(20, 1001, "2026-12-01"));
        assert!(matches!(core.offer, OfferLifecycle::Ready { .. }));
        assert!(eff.iter().any(|e| matches!(e, Effect::ShowWindow { focus: false, .. })));
    }

    #[test]
    fn t20_포터블_완료_전이_후_stopping에서는_모든_지연_완료_결과를_폐기한다() {
        let mut core = mk_core(true, 0, 0);
        let offer = Offer { action_kind: OfferActionKind::DownloadPortable, ..mk_offer("1.0.1", 10) };
        core.offer = OfferLifecycle::Downloading { job_id: JobId(3), offer: offer.clone() };
        let eff_p = reduce(&mut core, Event::TransferFinished { job_id: JobId(3), outcome: TransferOutcome::PortableCompleted }, mk_clock(10, 1000, "2026-12-01"));
        assert_eq!(core.offer, OfferLifecycle::Completed(offer.id));
        assert!(eff_p.iter().any(|e| matches!(e, Effect::HideWindow)));

        let eff_shut = reduce(&mut core, Event::Shutdown, mk_clock(20, 1001, "2026-12-01"));
        assert_eq!(core.poll, PollState::Stopping);
        assert!(eff_shut.iter().any(|e| matches!(e, Effect::SaveStateFile { .. })));

        let eff_late = reduce(&mut core, Event::CheckFinished { check_id: CheckId(1), outcome: CheckOutcome::NotModified { release_seq: 99, offer: None, http_status: 304 } }, mk_clock(30, 1002, "2026-12-01"));
        assert!(eff_late.iter().any(|e| matches!(e, Effect::LogEvent { event: "stale_result_dropped", .. })));
    }

    #[test]
    fn t21_빈_후보에서_수동_창_열기_차단_및_전송취소_복귀_와_inflight_억제_테스트() {
        let mut core = mk_core(true, 0, 0);
        assert!(reduce(&mut core, Event::OpenManualWindow, mk_clock(0, 1000, "2026-12-01")).is_empty());

        // 2회 실패 버전(1.0.1)은 자동 억제, 상위(1.0.2)는 해제
        core.suppression.inflight_blocked_version = Some("1.0.1".into());
        core.offer = OfferLifecycle::Available(mk_offer("1.0.1", 10));
        let eff_blk = reduce(&mut core, Event::GateChanged { gate: GateSnapshot::default() }, mk_clock(5, 1000, "2026-12-01"));
        assert!(!eff_blk.iter().any(|e| matches!(e, Effect::ShowWindow { .. })));
        assert!(matches!(core.popup, PopupState::Suppressed { reason: Suppression::InflightBlocked, .. }));

        // 전송 취소 시 SessionHide 상태로 Available 복귀
        let o2 = mk_offer("1.0.2", 11);
        core.offer = OfferLifecycle::Downloading { job_id: JobId(4), offer: o2.clone() };
        reduce(&mut core, Event::TransferFinished { job_id: JobId(4), outcome: TransferOutcome::Cancelled }, mk_clock(10, 1001, "2026-12-01"));
        assert!(matches!(&core.offer, OfferLifecycle::Available(o) if o.id == o2.id));
        assert!(matches!(core.popup, PopupState::Suppressed { reason: Suppression::SessionHide, .. }));
    }

    #[test]
    fn t22_apply_만료_검사와_온보딩_키테스트_차단_및_모드_유휴_복귀를_검증한다() {
        let mut core = mk_core(true, 0, 0);
        let expired_offer = Offer { expires_at: Some(500), ..mk_offer("1.0.1", 10) };
        core.offer = OfferLifecycle::Ready { job_id: JobId(5), offer: expired_offer };
        reduce(&mut core, Event::RequestRelaunch { expected_offer_id: "win:10:1.0.1:nsis:abc".into() }, mk_clock(10, 1000, "2026-12-01"));
        assert!(matches!(core.offer, OfferLifecycle::Error { retry: RetryAction::Redownload, .. }));

        // 온보딩/키테스트/Draw 모드 중 차단 -> 유휴/해제 시 즉시 표시
        core.offer = OfferLifecycle::Available(mk_offer("1.0.2", 11));
        let busy_gate = GateSnapshot { mode_idle: false, onboarding_open: true, shortcut_capture: true, ..GateSnapshot::default() };
        reduce(&mut core, Event::GateChanged { gate: busy_gate }, mk_clock(20, 1001, "2026-12-01"));
        assert!(matches!(core.popup, PopupState::Deferred { .. }));
        assert_eq!(core.deadlines.external_probe_at_mono_ms, None);

        let eff_go = reduce(&mut core, Event::GateChanged { gate: GateSnapshot::default() }, mk_clock(30, 1002, "2026-12-01"));
        assert!(eff_go.iter().any(|e| matches!(e, Effect::ShowWindow { focus: false, .. })));
    }

    #[test]
    fn t23_ready_상태에서_재시작_적용_실패_시_오류_전이와_로그를_발행한다() {
        let mut core = mk_core(true, 0, 0);
        let offer = mk_offer("1.0.2", 11);
        core.offer = OfferLifecycle::Ready { job_id: JobId(12), offer: offer.clone() };
        let eff_app = reduce(&mut core, Event::RequestRelaunch { expected_offer_id: offer.id }, mk_clock(10, 1000, "2026-12-01"));
        assert!(eff_app.iter().any(|e| matches!(e, Effect::ApplyReady { job_id: JobId(12), .. })));
        let eff_fail = reduce(&mut core, Event::ApplyFinished { job_id: JobId(12), outcome: ApplyOutcome::Failed { message: "launch failed".into(), retry: RetryAction::Reapply } }, mk_clock(20, 1001, "2026-12-01"));
        assert!(matches!(core.offer, OfferLifecycle::Error { step: Step::Apply, retry: RetryAction::Reapply, .. }));
        assert!(eff_fail.iter().any(|e| matches!(e, Effect::LogEvent { event: "apply_rollback", .. })));
    }

    #[test]
    fn t24_매_정기_확인_시각은_available과_open에서도_실행되고_304_후_자정이면_재평가된다() {
        let mut core = mk_core(true, 0, 0);
        let offer = mk_offer("1.0.1", 10);
        core.offer = OfferLifecycle::Available(offer.clone());
        reduce(&mut core, Event::HidePopup, mk_clock(10, 1000, "2026-12-01"));
        core.poll = PollState::Waiting(Deadline { at_mono_ms: 3_600_000, trigger: CheckTrigger::Periodic });
        let eff_tick = reduce(&mut core, Event::Tick, mk_clock(3_600_000, 90_000, "2026-12-02"));
        let cid = eff_tick.into_iter().find_map(|e| match e { Effect::RunCheck { check_id, .. } => Some(check_id), _ => None }).unwrap();
        let eff_304 = reduce(&mut core, Event::CheckFinished { check_id: cid, outcome: CheckOutcome::NotModified { release_seq: 10, offer: None, http_status: 304 } }, mk_clock(3_600_100, 90_001, "2026-12-02"));
        assert!(eff_304.iter().any(|e| matches!(e, Effect::ShowWindow { focus: false, .. })));
    }

    #[test]
    fn t25_open_상태에서_상위_버전이_도착하면_포커스_탈취_없이_스냅숏을_갱신한다() {
        let mut core = mk_core(true, 0, 0);
        let o1 = mk_offer("1.0.1", 10);
        core.offer = OfferLifecycle::Available(o1.clone());
        core.popup = PopupState::Open { offer: o1.id };
        core.poll = PollState::Checking { id: CheckId(8), mode: FetchMode::Conditional, trigger: CheckTrigger::Periodic, started_mono_ms: 0, promote_on_304: false };
        let eff = reduce(&mut core, Event::CheckFinished { check_id: CheckId(8), outcome: CheckOutcome::Fresh { release_seq: 11, offer: Some(mk_offer("1.0.2", 11)), http_status: 200 } }, mk_clock(10, 1000, "2026-12-01"));
        assert!(eff.iter().any(|e| matches!(e, Effect::PublishSnapshot)));
        assert!(!eff.iter().any(|e| matches!(e, Effect::ShowWindow { focus: true, .. })));
    }

    #[test]
    fn t26_retry_after_86400초와_지터에서도_단조_백오프가_지워지지_않고_manual_후속은_periodic이다() {
        let mut core = mk_core(true, 0, 0);
        reduce(&mut core, Event::ManualCheck { request_id: "r1".into() }, mk_clock(100, 1_000_000, "2026-12-01"));
        let cid = match core.poll {
            PollState::Checking { id, .. } => id,
            _ => panic!("expected checking"),
        };
        let eff_rl = reduce(
            &mut core,
            Event::CheckFinished {
                check_id: cid,
                outcome: CheckOutcome::RateLimited {
                    status: 429,
                    retry_after_secs: Some(86_400),
                },
            },
            mk_clock(200, 1_000_001, "2026-12-01"),
        );
        assert!(eff_rl.iter().any(|e| matches!(e, Effect::FinishManualChecks { reason: ManualFinishReason::RateLimited { .. }, .. })));
        // 86400 + jitter > 86400 이지만 단조 백오프 덕분에 즉시 ManualCheck가 RateLimited로 차단된다.
        let eff_m2 = reduce(&mut core, Event::ManualCheck { request_id: "r2".into() }, mk_clock(300, 1_000_002, "2026-12-01"));
        assert!(eff_m2.iter().any(|e| matches!(e, Effect::FinishManualChecks { reason: ManualFinishReason::RateLimited { .. }, .. })));
        assert!(!eff_m2.iter().any(|e| matches!(e, Effect::RunCheck { .. })));

        // 백오프 만료 시 trigger는 Manual이 아닌 Periodic이어야 하며, 스누즈 중이면 팝업 포커스를 빼앗지 않는다.
        let until_ms = match core.poll {
            PollState::Backoff { until, .. } => {
                assert_eq!(until.trigger, CheckTrigger::Periodic);
                until.at_mono_ms
            }
            _ => panic!("expected backoff"),
        };
        core.suppression.snooze = Some(HideRecord {
            local_date: "2026-12-01".into(),
            max_version: normalize_version("1.0.2").unwrap(),
        });
        let eff_tick = reduce(&mut core, Event::Tick, mk_clock(until_ms, 1_086_410, "2026-12-01"));
        let cid2 = eff_tick.into_iter().find_map(|e| match e { Effect::RunCheck { check_id, trigger, .. } => { assert_eq!(trigger, CheckTrigger::Periodic); Some(check_id) } _ => None }).unwrap();
        let eff_offer = reduce(
            &mut core,
            Event::CheckFinished {
                check_id: cid2,
                outcome: CheckOutcome::Fresh {
                    release_seq: 20,
                    offer: Some(mk_offer("1.0.2", 20)),
                    http_status: 200,
                },
            },
            mk_clock(until_ms + 50, 1_086_411, "2026-12-01"),
        );
        assert!(!eff_offer.iter().any(|e| matches!(e, Effect::ShowWindow { .. })), "스누즈 억제 중 자동 백오프 재확인은 창을 띄우지 않아야 한다");
    }

    #[test]
    fn t27_auto_off에서도_수동_대기자는_반드시_종결된다() {
        let mut core = mk_core(true, 0, 0);
        reduce(&mut core, Event::ManualCheck { request_id: "req-m".into() }, mk_clock(10, 1000, "2026-12-01"));
        let cid = match core.poll {
            PollState::Checking { id, .. } => id,
            _ => panic!("expected checking"),
        };
        // 수동 확인 도중 자동 업데이트 OFF -> 진행 중 수동 확인은 유지해 종결 보장
        let eff_off = reduce(&mut core, Event::SetAutoEnabled { enabled: false }, mk_clock(20, 1001, "2026-12-01"));
        assert!(!eff_off.iter().any(|e| matches!(e, Effect::FinishManualChecks { .. })));
        let eff_fin = reduce(&mut core, Event::CheckFinished { check_id: cid, outcome: CheckOutcome::Cancelled }, mk_clock(30, 1002, "2026-12-01"));
        assert_eq!(core.poll, PollState::Disabled);
        assert!(core.manual_waiters.is_empty());
        assert!(eff_fin.iter().any(|e| matches!(e, Effect::FinishManualChecks { reason: ManualFinishReason::Cancelled, .. })));
    }

    #[test]
    fn t28_자정_1초전_스누즈는_지역_자정_마감을_예약하고_자정_시각에_재평가된다() {
        let mut core = mk_core(true, 1000, 0);
        core.poll = PollState::Waiting(Deadline { at_mono_ms: 3_600_000, trigger: CheckTrigger::Periodic });
        core.offer = OfferLifecycle::Available(mk_offer("1.0.1", 10));
        let pre_mid = ClockAndDate {
            clock: ClockSample { mono_ms: 100, unix_secs: 1000 },
            local_date: "2026-12-01".into(),
            secs_until_local_midnight: 2,
        };
        reduce(&mut core, Event::SnoozeToday, pre_mid);
        let dl = next_deadline(&core, ClockSample { mono_ms: 100, unix_secs: 1000 }).unwrap();
        assert_eq!(dl, 2_100, "1시간 뒤가 아닌 지역 자정 2초 뒤가 다음 마감이어야 한다");

        let post_mid = ClockAndDate {
            clock: ClockSample { mono_ms: 2_100, unix_secs: 1002 },
            local_date: "2026-12-02".into(),
            secs_until_local_midnight: 86_400,
        };
        let eff_mid = reduce(&mut core, Event::MidnightOrTimeJump, post_mid);
        assert!(eff_mid.iter().any(|e| matches!(e, Effect::ShowWindow { focus: false, .. })));
    }

    #[test]
    fn t29_ready_중_철회_수신_busy_보류_및_무결성_오류_재다운로드와_전송취소를_검증한다() {
        let mut core = mk_core(true, 0, 0);
        let offer = mk_offer("1.0.1", 10);
        core.offer = OfferLifecycle::Downloading { job_id: JobId(7), offer: offer.clone() };
        let eff_cancel = reduce(&mut core, Event::CancelTransfer, mk_clock(10, 1000, "2026-12-01"));
        assert!(eff_cancel.iter().any(|e| matches!(e, Effect::CancelTransfer { job_id: JobId(7) })));

        core.offer = OfferLifecycle::Ready { job_id: JobId(7), offer: offer.clone() };
        core.poll = PollState::Waiting(Deadline { at_mono_ms: 100, trigger: CheckTrigger::Periodic });
        let eff_tick = reduce(&mut core, Event::Tick, mk_clock(100, 1001, "2026-12-01"));
        let cid = eff_tick.into_iter().find_map(|e| match e { Effect::RunCheck { check_id, .. } => Some(check_id), _ => None }).unwrap();
        let eff_withdraw = reduce(
            &mut core,
            Event::CheckFinished { check_id: cid, outcome: CheckOutcome::Fresh { release_seq: 11, offer: None, http_status: 200 } },
            mk_clock(110, 1002, "2026-12-01"),
        );
        assert_eq!(core.offer, OfferLifecycle::Empty);
        assert!(eff_withdraw.iter().any(|e| matches!(e, Effect::PublishSnapshot)));

        core.offer = OfferLifecycle::Applying { job_id: JobId(8), offer: offer.clone() };
        reduce(&mut core, Event::ApplyFinished { job_id: JobId(8), outcome: ApplyOutcome::BusyKeepReady }, mk_clock(120, 1003, "2026-12-01"));
        assert!(matches!(core.offer, OfferLifecycle::Ready { job_id: JobId(8), .. }));

        core.offer = OfferLifecycle::Applying { job_id: JobId(9), offer };
        reduce(
            &mut core,
            Event::ApplyFinished {
                job_id: JobId(9),
                outcome: ApplyOutcome::Failed { message: "bad hash".into(), retry: RetryAction::Redownload },
            },
            mk_clock(130, 1004, "2026-12-01"),
        );
        assert!(matches!(core.offer, OfferLifecycle::Error { retry: RetryAction::Redownload, .. }));
    }

    #[test]
    fn t30_opening_presentation_block_defers_with_probe() {
        let mut core = mk_core(true, 0, 0);
        let offer = mk_offer("1.0.1", 10);
        core.offer = OfferLifecycle::Available(offer.clone());
        let eff_show = reduce(&mut core, Event::GateChanged { gate: GateSnapshot::default() }, mk_clock(10, 1000, "2026-12-01"));
        let ticket = eff_show.into_iter().find_map(|e| match e { Effect::ShowWindow { ticket, .. } => Some(ticket), _ => None }).unwrap();

        let blocked = GateSnapshot { presentation: GatePresentation::Blocked, ..GateSnapshot::default() };
        reduce(
            &mut core,
            Event::ShowWindowResult { ticket, shown: false, blocked_gate: Some(blocked) },
            mk_clock(20, 1000, "2026-12-01"),
        );
        assert!(matches!(core.popup, PopupState::Deferred { .. }));
        assert!(core.deadlines.external_probe_at_mono_ms.is_some());

        // 단순 창 표시 실패(blocked_gate=None)는 15초 유한 재시도(최대 3회)
        core.gate = GateSnapshot::default();
        core.popup = PopupState::Hidden;
        let eff2 = reduce(&mut core, Event::GateChanged { gate: GateSnapshot::default() }, mk_clock(30, 1001, "2026-12-01"));
        let ticket2 = eff2.into_iter().find_map(|e| match e { Effect::ShowWindow { ticket, .. } => Some(ticket), _ => None }).unwrap();
        reduce(&mut core, Event::ShowWindowResult { ticket: ticket2, shown: false, blocked_gate: None }, mk_clock(40, 1001, "2026-12-01"));
        assert_eq!(core.show_retry_count, 1);
        assert_eq!(core.deadlines.show_retry_at_mono_ms, Some(40 + SHOW_RETRY_DELAY_MS));
    }

    #[test]
    fn t31_resume_arriving_after_sleep_beats_expired_tick() {
        let mut core = mk_core(true, 100, 0);
        core.poll = PollState::Waiting(Deadline { at_mono_ms: 500_000, trigger: CheckTrigger::Periodic });
        // 절전 복귀(T=1_000_000ms) 시 이미 지난 마감이라도 ResumeOrUnlock을 먼저 처리하면 10~25초 뒤로 재예약되어 즉시 발사되지 않는다.
        reduce(&mut core, Event::ResumeOrUnlock { is_unlock: false }, mk_clock(1_000_000, 1_000, "2026-12-01"));
        let target = match core.poll { PollState::Waiting(d) => d.at_mono_ms, _ => panic!() };
        assert!((1_010_000..=1_025_000).contains(&target));

        let eff_tick = reduce(&mut core, Event::Tick, mk_clock(1_000_000, 1_000, "2026-12-01"));
        assert!(!eff_tick.iter().any(|e| matches!(e, Effect::RunCheck { .. })));
    }

    #[test]
    fn t32_not_modified_304_recovers_offer_after_seq_save_failure() {
        let mut core = mk_core(true, 0, 0);
        core.poll = PollState::Checking {
            id: CheckId(1),
            mode: FetchMode::Conditional,
            trigger: CheckTrigger::Periodic,
            started_mono_ms: 0,
            promote_on_304: false,
        };
        let cached_offer = mk_offer("1.0.2", 12);
        let eff = reduce(
            &mut core,
            Event::CheckFinished {
                check_id: CheckId(1),
                outcome: CheckOutcome::NotModified {
                    release_seq: 12,
                    offer: Some(cached_offer.clone()),
                    http_status: 304,
                },
            },
            mk_clock(50, 1000, "2026-12-01"),
        );
        assert!(matches!(&core.offer, OfferLifecycle::Available(o) if o.id == cached_offer.id));
        assert!(eff.iter().any(|e| matches!(e, Effect::ShowWindow { focus: false, .. })));
    }

    #[test]
    fn t33_checking_watchdog_recovers_stuck_worker() {
        let mut core = mk_core(true, 0, 0);
        reduce(&mut core, Event::ManualCheck { request_id: "m1".into() }, mk_clock(100, 1000, "2026-12-01"));
        let cid = match core.poll { PollState::Checking { id, .. } => id, _ => panic!() };
        assert_eq!(next_deadline(&core, ClockSample { mono_ms: 100, unix_secs: 1000 }), Some(100 + CHECKING_WATCHDOG_MS));

        let eff = reduce(&mut core, Event::Tick, mk_clock(100 + CHECKING_WATCHDOG_MS, 1095, "2026-12-01"));
        assert!(eff.iter().any(|e| matches!(e, Effect::CancelCheck { check_id } if *check_id == cid)));
        assert!(eff.iter().any(|e| matches!(e, Effect::FinishManualChecks { reason: ManualFinishReason::Failed, .. })));
        assert!(!matches!(core.poll, PollState::Checking { .. }));
    }

    #[test]
    fn t34_set_auto_enabled_preserves_inflight_manual_check() {
        let mut core = mk_core(false, 0, 0);
        reduce(&mut core, Event::ManualCheck { request_id: "m1".into() }, mk_clock(10, 1000, "2026-12-01"));
        let cid = match core.poll { PollState::Checking { id, .. } => id, _ => panic!() };
        reduce(&mut core, Event::SetAutoEnabled { enabled: true }, mk_clock(20, 1000, "2026-12-01"));
        assert!(matches!(core.poll, PollState::Checking { id, .. } if id == cid));
    }

    #[test]
    fn t35_open_popup_updates_to_newer_version_without_deferring() {
        let mut core = mk_core(true, 0, 0);
        let o1 = mk_offer("1.0.1", 10);
        let o2 = mk_offer("1.0.2", 11);
        core.offer = OfferLifecycle::Available(o1.clone());
        core.popup = PopupState::Open { offer: o1.id };
        core.poll = PollState::Checking {
            id: CheckId(2),
            mode: FetchMode::Conditional,
            trigger: CheckTrigger::Periodic,
            started_mono_ms: 0,
            promote_on_304: false,
        };
        let eff = reduce(
            &mut core,
            Event::CheckFinished {
                check_id: CheckId(2),
                outcome: CheckOutcome::Fresh { release_seq: 11, offer: Some(o2.clone()), http_status: 200 },
            },
            mk_clock(30, 1005, "2026-12-01"),
        );
        assert!(matches!(&core.popup, PopupState::Open { offer } if offer == &o2.id));
        assert!(eff.iter().any(|e| matches!(e, Effect::PublishSnapshot)));
        assert!(!eff.iter().any(|e| matches!(e, Effect::ShowWindow { .. })));
    }

    #[test]
    fn t36_captive_portal_html_triggers_boot_retry() {
        let mut core = mk_core(true, 0, 0);
        reduce(&mut core, Event::ResumeOrUnlock { is_unlock: false }, mk_clock(0, 1000, "2026-12-01"));
        let at = match core.poll { PollState::Waiting(d) => d.at_mono_ms, _ => panic!() };
        let eff = reduce(&mut core, Event::Tick, mk_clock(at, 1020, "2026-12-01"));
        let cid = eff.into_iter().find_map(|e| match e { Effect::RunCheck { check_id, .. } => Some(check_id), _ => None }).unwrap();

        reduce(
            &mut core,
            Event::CheckFinished { check_id: cid, outcome: CheckOutcome::Error { http_status: Some(200), retryable: true } },
            mk_clock(at + 100, 1021, "2026-12-01"),
        );
        assert!(matches!(core.poll, PollState::Backoff { cause: RetryCause::BootOffline(1), until } if (12_000..=18_000).contains(&(until.at_mono_ms - (at + 100)))));
    }

    #[test]
    fn t37_502_without_retry_after_does_not_block_manual_check() {
        let mut core = mk_core(true, 0, 0);
        core.poll = PollState::Checking {
            id: CheckId(1),
            mode: FetchMode::Conditional,
            trigger: CheckTrigger::Periodic,
            started_mono_ms: 0,
            promote_on_304: false,
        };
        reduce(
            &mut core,
            Event::CheckFinished { check_id: CheckId(1), outcome: CheckOutcome::Error { http_status: Some(502), retryable: true } },
            mk_clock(50, 1000, "2026-12-01"),
        );
        assert_eq!(core.server_backoff_until_mono_ms, None);
        let eff_m = reduce(&mut core, Event::ManualCheck { request_id: "m-502".into() }, mk_clock(60, 1001, "2026-12-01"));
        assert!(eff_m.iter().any(|e| matches!(e, Effect::RunCheck { trigger: CheckTrigger::Manual, .. })));
    }

    #[test]
    fn t38_relaunch_cooldown_adds_independent_jitter() {
        let now_u = 1_760_000_100;
        let mut c1 = mk_core(true, now_u - 40, 0);
        let mut c2 = mk_core(true, now_u - 40, 0);
        c2.rng_state = 987_654_321;
        reduce(&mut c1, Event::Startup { os_uptime_secs: Some(500) }, mk_clock(0, now_u, "2026-12-01"));
        reduce(&mut c2, Event::Startup { os_uptime_secs: Some(500) }, mk_clock(0, now_u, "2026-12-01"));
        let d1 = match c1.poll { PollState::Waiting(d) => d.at_mono_ms, _ => panic!() };
        let d2 = match c2.poll { PollState::Waiting(d) => d.at_mono_ms, _ => panic!() };
        assert!((22_000..=30_000).contains(&d1));
        assert!((22_000..=30_000).contains(&d2));
    }

    #[test]
    fn t39_mac_sleep_expires_server_backoff_by_unix_clock() {
        let mut core = SchedulerCore::new(
            SchedulerConfig {
                platform: PlatformKind::MacOs,
                current_version: "1.0.0".into(),
                auto_enabled: true,
                last_success_unix: 0,
                retry_not_before_unix: 2_000,
                last_release_seq: 1,
                delay_override_secs: None,
            },
            SuppressionPolicy::default(),
            GateSnapshot::default(),
            42,
        );
        core.server_backoff_until_mono_ms = Some(500_000);
        // unix_secs < retry_not_before_unix -> 여전히 남은 시간 존재
        assert!(core.server_backoff_remaining_secs(ClockSample { mono_ms: 10_000, unix_secs: 1_900 }).is_some());
        // Mac 절전 후 mono_ms는 적게 올랐지만 unix_secs >= retry_not_before_unix -> 백오프 즉시 만료
        assert_eq!(core.server_backoff_remaining_secs(ClockSample { mono_ms: 12_000, unix_secs: 2_050 }), None);
    }

    #[test]
    fn t40_resume_reschedules_boot_offline_backoff() {
        let mut core = mk_core(true, 100, 0);
        core.poll = PollState::Backoff {
            until: Deadline { at_mono_ms: 900_000, trigger: CheckTrigger::BootRetry(2) },
            cause: RetryCause::BootOffline(2),
        };
        reduce(&mut core, Event::ResumeOrUnlock { is_unlock: false }, mk_clock(100, 1_000, "2026-12-01"));
        assert!(matches!(core.poll, PollState::Waiting(d) if (10_100..=25_100).contains(&d.at_mono_ms) && d.trigger == CheckTrigger::Resume));
    }

    #[test]
    fn t41_unlock_open_input_desktop_race_recovers() {
        let mut core = mk_core(true, 100, 0);
        core.offer = OfferLifecycle::Available(mk_offer("1.0.1", 10));
        let locked = GateSnapshot { locked_or_secure: true, ..GateSnapshot::default() };
        reduce(&mut core, Event::GateChanged { gate: locked }, mk_clock(10, 1_000, "2026-12-01"));
        assert!(matches!(core.popup, PopupState::Deferred { .. }));

        let eff = reduce(&mut core, Event::GateChanged { gate: GateSnapshot::default() }, mk_clock(500, 1_001, "2026-12-01"));
        assert!(eff.iter().any(|e| matches!(e, Effect::ShowWindow { focus: false, .. })));
    }

    #[test]
    fn t42_periodic_15m_bounds_and_resume_300s_guard() {
        let mut core = mk_core(true, 1_000, 0);
        schedule_next_auto_poll(&mut core, ClockSample { mono_ms: 0, unix_secs: 1_000 });
        let delay = match core.poll { PollState::Waiting(d) => d.at_mono_ms, _ => panic!() };
        assert!((810_000..=990_000).contains(&delay));

        // 299초 경과 시 무시, 300초 경과 시 앞당김
        reduce(&mut core, Event::ResumeOrUnlock { is_unlock: true }, mk_clock(10, 1_299, "2026-12-01"));
        assert!(matches!(core.poll, PollState::Waiting(d) if d.at_mono_ms == delay));
        reduce(&mut core, Event::ResumeOrUnlock { is_unlock: true }, mk_clock(20, 1_300, "2026-12-01"));
        assert!(matches!(core.poll, PollState::Waiting(d) if (10_020..=25_020).contains(&d.at_mono_ms)));
    }

    #[test]
    fn 만료된_후보_적용_오류는_영어_설정에서_한글을_포함하지_않는다() {
        use ink_domain::i18n::{tr, Lang};

        // 1. Ready 상태에서 RequestRelaunch 만료
        let mut core_relaunch = mk_core(true, 0, 0);
        let expired_offer = Offer { expires_at: Some(500), ..mk_offer("1.0.1", 10) };
        core_relaunch.offer = OfferLifecycle::Ready { job_id: JobId(5), offer: expired_offer.clone() };
        reduce(
            &mut core_relaunch,
            Event::RequestRelaunch { expected_offer_id: expired_offer.id.clone() },
            mk_clock(10, 1000, "2026-12-01"),
        );

        // 2. Error(Reapply) 상태에서 RequestTransfer 만료
        let mut core_retry = mk_core(true, 0, 0);
        core_retry.offer = OfferLifecycle::Error {
            offer: expired_offer.clone(),
            step: Step::Apply,
            retry: RetryAction::Reapply,
            message: "prev".into(),
        };
        reduce(
            &mut core_retry,
            Event::RequestTransfer { expected_offer_id: expired_offer.id },
            mk_clock(20, 1000, "2026-12-01"),
        );

        for core in [core_relaunch, core_retry] {
            let OfferLifecycle::Error { step, retry, message, .. } = core.offer else {
                panic!("expected Error");
            };
            assert_eq!(step, Step::Apply);
            assert_eq!(retry, RetryAction::Redownload);
            assert!(!message.chars().any(|c| ('가'..='힣').contains(&c)), "raw error message contains hangul: {message}");

            let en = tr(Lang::En, &message);
            assert!(!en.is_empty());
            assert_ne!(en, message, "missing en translation for key: {message}");
            assert!(!en.chars().any(|c| ('가'..='힣').contains(&c)), "en contains hangul: {en}");

            let ko = tr(Lang::Ko, &message);
            assert!(!ko.is_empty());
            assert_ne!(ko, message, "missing ko translation for key: {message}");

            let loc_en = super::localize_error_message(Lang::En, &message);
            assert_eq!(loc_en, en);
            let loc_ko = super::localize_error_message(Lang::Ko, &message);
            assert_eq!(loc_ko, ko);
        }
    }

    /// 대기 중인 자동 확인을 바로 돌려 `offer` 후보를 받게 한다(시험 도우미).
    fn deliver_offer(core: &mut SchedulerCore, offer: Offer, now: ClockAndDate) -> Vec<Effect> {
        core.poll = PollState::Waiting(Deadline {
            at_mono_ms: 0,
            trigger: CheckTrigger::Periodic,
        });
        let eff = reduce(core, Event::Tick, now.clone());
        let cid = eff
            .iter()
            .find_map(|e| match e {
                Effect::RunCheck { check_id, .. } => Some(*check_id),
                _ => None,
            })
            .expect("자동 확인이 시작돼야 한다");
        let seq = offer.release_seq;
        reduce(
            core,
            Event::CheckFinished {
                check_id: cid,
                outcome: CheckOutcome::Fresh {
                    release_seq: seq,
                    offer: Some(offer),
                    http_status: 200,
                },
            },
            now,
        )
    }

    #[test]
    fn 미루기는_미룬_판까지만_막고_같은_날_더_높은_판은_다시_띄운다() {
        let mut core = mk_core(true, 0, 0);
        let first = deliver_offer(&mut core, mk_offer("1.9.9", 10), mk_clock(1_000, 1_000_000, "2026-12-09"));
        assert!(first.iter().any(|e| matches!(e, Effect::ShowWindow { .. })));
        let ticket = match &core.popup {
            PopupState::Opening { ticket, .. } => *ticket,
            other => panic!("expected Opening, got {other:?}"),
        };
        reduce(&mut core, Event::ShowWindowResult { ticket, shown: true, blocked_gate: None }, mk_clock(1_100, 1_000_001, "2026-12-09"));
        reduce(&mut core, Event::SnoozeToday, mk_clock(2_000, 1_000_010, "2026-12-09"));

        // 같은 판을 다시 받으면 그날은 띄우지 않는다.
        let same = deliver_offer(&mut core, mk_offer("1.9.9", 10), mk_clock(900_000, 1_001_000, "2026-12-09"));
        assert!(!same.iter().any(|e| matches!(e, Effect::ShowWindow { .. })));

        // 같은 날 더 높은 판이 나오면 다음 확인에서 다시 띄운다.
        let newer = deliver_offer(&mut core, mk_offer("2.0.5", 11), mk_clock(1_800_000, 1_010_000, "2026-12-09"));
        assert!(
            newer.iter().any(|e| matches!(e, Effect::ShowWindow { focus: false, .. })),
            "미룬 판보다 높은 판은 같은 날에도 팝업을 띄워야 한다: popup={:?}",
            core.popup
        );
    }

    #[test]
    fn 미루기_설정은_날짜와_판을_함께_쓰고_옛_날짜_형식은_지금_판을_상한으로_읽는다() {
        let rec = HideRecord {
            local_date: "2026-12-09".into(),
            max_version: normalize_version("1.9.9").unwrap(),
        };
        let raw = encode_snooze_setting(&rec);
        assert_eq!(raw, "2026-12-09|1.9.9");
        assert_eq!(parse_snooze_setting(&raw, "2.0.6"), Some(rec));

        // 옛 형식: 판이 없으면 지금 실행 중인 판까지 가린 것으로 읽는다.
        let legacy = parse_snooze_setting("2026-12-09", "2.0.6").expect("옛 형식도 읽어야 한다");
        assert_eq!(legacy.max_version, normalize_version("2.0.6").unwrap());
        assert!(legacy.hides("2.0.6", "2026-12-09"));
        assert!(!legacy.hides("2.0.7", "2026-12-09"), "옛 형식이어도 더 높은 새 판은 가리지 않는다");
        assert!(!legacy.hides("2.0.6", "2026-12-10"), "다른 날에는 가리지 않는다");

        for bad in ["", "  ", "어제", "2026-12-09|", "2026-12-09|abc", "12-09-2026"] {
            assert_eq!(parse_snooze_setting(bad, "2.0.6"), None, "깨진 값 {bad:?}");
        }
    }

    #[test]
    fn 미루기를_다시_누르면_같은_날_상한은_더_높은_판으로만_오른다() {
        let mut core = mk_core(true, 0, 0);
        deliver_offer(&mut core, mk_offer("2.0.5", 11), mk_clock(1_000, 1_000_000, "2026-12-09"));
        let eff = reduce(&mut core, Event::SnoozeToday, mk_clock(2_000, 1_000_010, "2026-12-09"));
        assert!(eff.contains(&Effect::SaveSnooze("2026-12-09|2.0.5".into())));
        // 다음 날이 되면 미루기는 풀린다.
        reduce(&mut core, Event::MidnightOrTimeJump, mk_clock(90_000_000, 1_090_000, "2026-12-10"));
        assert_eq!(core.suppression.snooze, None);
    }

    fn mk_waiting_core(last_success: u64) -> SchedulerCore {
        let mut core = mk_core(true, last_success, 0);
        core.poll = PollState::Waiting(Deadline {
            at_mono_ms: 10_000_000,
            trigger: CheckTrigger::Periodic,
        });
        core
    }

    #[test]
    fn 사용자_복귀는_마지막_확인_시작에서_5분이_지났을_때만_즉시_조건부_확인을_한다() {
        let mut core = mk_waiting_core(0);
        // 이번 실행에서 확인을 한 번 시작했다(단조 1초).
        core.last_check_started_mono_ms = Some(1_000);

        let early = reduce(&mut core, Event::UserReturn, mk_clock(1_000 + (RETURN_CHECK_MIN_SECS - 1) * 1000, 1_000_000, "2026-12-09"));
        assert!(!early.iter().any(|e| matches!(e, Effect::RunCheck { .. })), "5분 안에는 다시 확인하지 않는다");
        assert!(matches!(core.poll, PollState::Waiting(_)));

        let due = reduce(&mut core, Event::UserReturn, mk_clock(1_000 + RETURN_CHECK_MIN_SECS * 1000, 1_000_300, "2026-12-09"));
        assert!(due.iter().any(|e| matches!(
            e,
            Effect::RunCheck {
                mode: FetchMode::Conditional,
                trigger: CheckTrigger::UserReturn,
                ..
            }
        )));
        assert!(matches!(core.poll, PollState::Checking { trigger: CheckTrigger::UserReturn, .. }));

        // 확인 중에 또 와도 겹쳐 시작하지 않는다.
        let again = reduce(&mut core, Event::UserReturn, mk_clock(2_000_000, 1_002_000, "2026-12-09"));
        assert!(!again.iter().any(|e| matches!(e, Effect::RunCheck { .. })));
    }

    #[test]
    fn 사용자_복귀는_이번_실행_첫_확인_전이면_마지막_성공_시각으로_5분을_잰다() {
        let now_u = 1_000_000;
        let mut recent = mk_waiting_core(now_u - 60);
        let eff = reduce(&mut recent, Event::UserReturn, mk_clock(5_000, now_u, "2026-12-09"));
        assert!(!eff.iter().any(|e| matches!(e, Effect::RunCheck { .. })));

        let mut stale = mk_waiting_core(now_u - RETURN_CHECK_MIN_SECS);
        let eff = reduce(&mut stale, Event::UserReturn, mk_clock(5_000, now_u, "2026-12-09"));
        assert!(eff.iter().any(|e| matches!(e, Effect::RunCheck { trigger: CheckTrigger::UserReturn, .. })));
    }

    #[test]
    fn 사용자_복귀는_서버_백오프_중이거나_자동_확인이_꺼져_있으면_확인하지_않는다() {
        let now_u = 1_000_000;
        // 서버가 아직 기다리라고 한 시각
        let mut backoff = mk_core(true, 0, now_u + 600);
        backoff.poll = PollState::Waiting(Deadline {
            at_mono_ms: 10_000_000,
            trigger: CheckTrigger::Periodic,
        });
        let eff = reduce(&mut backoff, Event::UserReturn, mk_clock(5_000, now_u, "2026-12-09"));
        assert!(!eff.iter().any(|e| matches!(e, Effect::RunCheck { .. })));

        let mut rate_limited = mk_waiting_core(0);
        rate_limited.poll = PollState::Backoff {
            until: Deadline {
                at_mono_ms: 10_000_000,
                trigger: CheckTrigger::Periodic,
            },
            cause: RetryCause::ServerRateLimit,
        };
        let eff = reduce(&mut rate_limited, Event::UserReturn, mk_clock(5_000, now_u, "2026-12-09"));
        assert!(!eff.iter().any(|e| matches!(e, Effect::RunCheck { .. })));

        let mut off = mk_core(false, 0, 0);
        let eff = reduce(&mut off, Event::UserReturn, mk_clock(5_000, now_u, "2026-12-09"));
        assert!(!eff.iter().any(|e| matches!(e, Effect::RunCheck { .. })));
    }

    #[test]
    fn 보류는_시작_때_사유와_함께_한_번_풀려서_뜰_때_기다린_구간과_함께_한_번_남긴다() {
        let mut core = mk_core(true, 0, 0);
        core.gate = GateSnapshot {
            presentation: GatePresentation::Blocked,
            ..GateSnapshot::default()
        };
        let eff = deliver_offer(&mut core, mk_offer("2.0.5", 11), mk_clock(1_000, 1_000_000, "2026-12-09"));
        let deferred: Vec<_> = eff.iter().filter(|e| matches!(e, Effect::RecordAction(UpdateActionRecord::PopupDeferred { .. }))).collect();
        assert_eq!(deferred, vec![&Effect::RecordAction(UpdateActionRecord::PopupDeferred { reason: "fullscreen" })]);

        // 보류 중 사유가 바뀌어도 보류 시작 통계는 다시 남기지 않는다.
        let busy = GateSnapshot {
            mode_idle: false,
            presentation: GatePresentation::Blocked,
            ..GateSnapshot::default()
        };
        let eff = reduce(&mut core, Event::GateChanged { gate: busy }, mk_clock(2_000, 1_000_100, "2026-12-09"));
        assert!(!eff.iter().any(|e| matches!(e, Effect::RecordAction(_))));

        // 20분 뒤 게이트가 열려 자동으로 뜨면 기다린 구간을 한 번 남긴다.
        let eff = reduce(&mut core, Event::GateChanged { gate: GateSnapshot::default() }, mk_clock(3_000, 1_001_200, "2026-12-09"));
        let ticket = eff
            .iter()
            .find_map(|e| match e {
                Effect::ShowWindow { ticket, focus: false, .. } => Some(*ticket),
                _ => None,
            })
            .expect("게이트가 열리면 자동 표시");
        let eff = reduce(&mut core, Event::ShowWindowResult { ticket, shown: true, blocked_gate: None }, mk_clock(3_100, 1_001_200, "2026-12-09"));
        assert_eq!(
            eff.iter().filter(|e| matches!(e, Effect::RecordAction(_))).collect::<Vec<_>>(),
            vec![&Effect::RecordAction(UpdateActionRecord::PopupResumed { waited_bucket: "10_60m" })]
        );
        assert_eq!(core.deferred_since_unix, None);
    }

    #[test]
    fn 보류_사유와_기다린_구간_이름은_통계_계약_값만_쓴다() {
        let all = |f: fn(&mut GateReasons)| {
            let mut r = GateReasons::default();
            f(&mut r);
            defer_reason_label(&r)
        };
        assert_eq!(all(|r| r.locked_or_secure = true), "locked");
        assert_eq!(all(|r| r.onboarding_open = true), "onboarding");
        assert_eq!(all(|r| r.shortcut_capture = true), "shortcut");
        assert_eq!(all(|r| r.busy_mode = true), "busy");
        assert_eq!(all(|r| r.presentation_blocked = true), "fullscreen");
        assert_eq!(
            [0, 59, 60, 599, 600, 3_599, 3_600, 21_599, 21_600].map(waited_bucket),
            ["lt1m", "lt1m", "1_10m", "1_10m", "10_60m", "10_60m", "1_6h", "1_6h", "6hp"]
        );
    }

    fn prefetch_job(effects: &[Effect]) -> Option<JobId> {
        effects.iter().find_map(|e| match e {
            Effect::StartPrefetch { job_id, .. } => Some(*job_id),
            _ => None,
        })
    }

    #[test]
    fn 팝업이_뜰_때_설치형_후보를_화면에_알리지_않고_미리_받는다() {
        let mut core = mk_core(true, 0, 0);
        let eff = deliver_offer(&mut core, mk_offer("2.0.6", 12), mk_clock(1_000, 1_000_000, "2026-12-09"));
        assert!(eff.iter().any(|e| matches!(e, Effect::ShowWindow { focus: false, .. })));
        let job = prefetch_job(&eff).expect("팝업과 함께 미리 받기를 시작해야 한다");
        assert!(!eff.iter().any(|e| matches!(e, Effect::StartDownload { .. })));
        // 화면 상태는 그대로 "available"이다.
        assert!(matches!(core.offer, OfferLifecycle::Available(_)));
        assert_eq!(
            core.prefetch,
            Prefetch::Running {
                job_id: job,
                offer_id: mk_offer("2.0.6", 12).id
            }
        );
    }

    #[test]
    fn 자동_확인을_끄면_손으로_열어도_미리_받지_않고_포터블도_받지_않는다() {
        let mut off = mk_core(false, 0, 0);
        off.offer = OfferLifecycle::Available(mk_offer("2.0.6", 12));
        let eff = reduce(&mut off, Event::OpenManualWindow, mk_clock(1_000, 1_000_000, "2026-12-09"));
        assert!(eff.iter().any(|e| matches!(e, Effect::ShowWindow { focus: true, .. })));
        assert_eq!(prefetch_job(&eff), None);

        let mut portable = mk_core(true, 0, 0);
        let mut offer = mk_offer("2.0.6", 12);
        offer.action_kind = OfferActionKind::DownloadPortable;
        let eff = deliver_offer(&mut portable, offer, mk_clock(1_000, 1_000_000, "2026-12-09"));
        assert!(eff.iter().any(|e| matches!(e, Effect::ShowWindow { .. })));
        assert_eq!(prefetch_job(&eff), None);

        // 게이트가 닫혀 보류 중이면 미리 받지 않는다.
        let mut busy = mk_core(true, 0, 0);
        busy.gate.mode_idle = false;
        let eff = deliver_offer(&mut busy, mk_offer("2.0.6", 12), mk_clock(1_000, 1_000_000, "2026-12-09"));
        assert_eq!(prefetch_job(&eff), None);
    }

    #[test]
    fn 미리_받아_검증까지_끝났으면_업데이트를_누르는_즉시_적용한다() {
        let mut core = mk_core(true, 0, 0);
        let offer = mk_offer("2.0.6", 12);
        let eff = deliver_offer(&mut core, offer.clone(), mk_clock(1_000, 1_000_000, "2026-12-09"));
        let job = prefetch_job(&eff).unwrap();
        let eff = reduce(&mut core, Event::PrefetchFinished { job_id: job, ready: true }, mk_clock(2_000, 1_000_010, "2026-12-09"));
        assert!(eff.contains(&Effect::RecordAction(UpdateActionRecord::PrefetchReady)));
        assert!(!eff.contains(&Effect::PublishSnapshot), "미리 받기 완료는 화면에 알리지 않는다");

        let eff = reduce(&mut core, Event::RequestTransfer { expected_offer_id: offer.id.clone() }, mk_clock(3_000, 1_000_020, "2026-12-09"));
        assert!(eff.iter().any(|e| matches!(e, Effect::ApplyReady { job_id, .. } if *job_id == job)));
        assert!(!eff.iter().any(|e| matches!(e, Effect::StartDownload { .. })));
        assert!(matches!(core.offer, OfferLifecycle::Applying { job_id, .. } if job_id == job));
    }

    #[test]
    fn 미리_받는_중에_누르면_그_작업을_이어받고_실패했으면_조용히_누를_때_받는다() {
        let offer = mk_offer("2.0.6", 12);
        let mut running = mk_core(true, 0, 0);
        let job = prefetch_job(&deliver_offer(&mut running, offer.clone(), mk_clock(1_000, 1_000_000, "2026-12-09"))).unwrap();
        let eff = reduce(&mut running, Event::RequestTransfer { expected_offer_id: offer.id.clone() }, mk_clock(2_000, 1_000_010, "2026-12-09"));
        assert!(!eff.iter().any(|e| matches!(e, Effect::StartDownload { .. })), "다시 받지 않는다");
        assert!(matches!(running.offer, OfferLifecycle::Downloading { job_id, .. } if job_id == job));

        let mut failed = mk_core(true, 0, 0);
        let job = prefetch_job(&deliver_offer(&mut failed, offer.clone(), mk_clock(1_000, 1_000_000, "2026-12-09"))).unwrap();
        let eff = reduce(&mut failed, Event::PrefetchFinished { job_id: job, ready: false }, mk_clock(2_000, 1_000_010, "2026-12-09"));
        assert!(!eff.iter().any(|e| matches!(e, Effect::PublishSnapshot | Effect::RecordAction(_))), "실패는 화면·통계에 드러내지 않는다");
        assert_eq!(failed.prefetch, Prefetch::Skipped { offer_id: offer.id.clone() });
        let eff = reduce(&mut failed, Event::RequestTransfer { expected_offer_id: offer.id.clone() }, mk_clock(3_000, 1_000_020, "2026-12-09"));
        assert!(eff.iter().any(|e| matches!(e, Effect::StartDownload { .. })));
    }

    #[test]
    fn 다른_판이_나오면_미리_받던_작업을_취소하고_새_판으로_다시_받는다() {
        let mut core = mk_core(true, 0, 0);
        let old_job = prefetch_job(&deliver_offer(&mut core, mk_offer("2.0.6", 12), mk_clock(1_000, 1_000_000, "2026-12-09"))).unwrap();
        let ticket = match &core.popup {
            PopupState::Opening { ticket, .. } => *ticket,
            other => panic!("expected Opening, got {other:?}"),
        };
        reduce(&mut core, Event::ShowWindowResult { ticket, shown: true, blocked_gate: None }, mk_clock(1_100, 1_000_001, "2026-12-09"));
        reduce(&mut core, Event::HidePopup, mk_clock(1_200, 1_000_002, "2026-12-09"));
        let eff = deliver_offer(&mut core, mk_offer("2.0.7", 13), mk_clock(900_000, 1_001_000, "2026-12-09"));
        assert!(eff.contains(&Effect::CancelTransfer { job_id: old_job }));
        let new_job = prefetch_job(&eff).expect("더 높은 판이 뜨면 새 판을 미리 받는다");
        assert_ne!(new_job, old_job);
        // 늦게 도착한 옛 작업 결과는 버린다.
        reduce(&mut core, Event::PrefetchFinished { job_id: old_job, ready: true }, mk_clock(900_100, 1_001_001, "2026-12-09"));
        assert!(matches!(core.prefetch, Prefetch::Running { job_id, .. } if job_id == new_job));
    }
}
