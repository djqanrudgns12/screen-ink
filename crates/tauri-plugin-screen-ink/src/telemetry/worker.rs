use super::history::{Origin, Stream};
use super::schema::{
    current_arch, current_os, sanitize_event_props, MAX_PREVIEW_ITEMS, TELEMETRY_MARKER_EVENT,
    TELEMETRY_SCHEMA_VERSION,
};
use super::store::{
    delete_state_file, generate_ephemeral_id, generate_event_uuid, generate_session_id,
    kst_date_from_unix, kst_day, load_state, midnight_delay, random_bytes_16, save_state_atomic,
    utc_iso_from_unix, utc_minute_bucket, QueuedEvent, TelemetryDiskState, MAX_QUEUE_LEN,
    STATE_FILE_NAME,
};
use super::transport::{SendOutcome, TelemetryTransport};
use ink_app::TelemetryEvent;
use serde_json::{Map, Value};
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub const BATCH_TRIGGER_COUNT: usize = 20;
pub const INITIAL_ACTIVE_FLUSH_SECS: u64 = 30;
pub const PERIODIC_FLUSH_SECS: u64 = 120;
pub const SESSION_IDLE_SECS: u64 = 1_800;
pub const DISK_DEBOUNCE_SECS: u64 = 5;
pub const MAX_BATCH_BYTES: usize = 28 * 1024;
pub const MAX_BACKOFF_SECS: u64 = 900;
pub const SHUTDOWN_WAIT_MS: u64 = 250;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TelemetryMode { Held, Disabled, Enabled }

impl From<bool> for TelemetryMode {
    fn from(enabled: bool) -> Self {
        if enabled { Self::Enabled } else { Self::Disabled }
    }
}

#[derive(Clone, Copy)]
pub struct TelemetryPreference {
    pub mode: TelemetryMode,
    // 껐다가 바로 켜도 앞선 대기열과 식별자를 지운 뒤 수집을 재개한다.
    pub opt_outs: u64,
}

impl TelemetryPreference {
    pub fn new(mode: TelemetryMode) -> Self { Self { mode, opt_outs: 0 } }

    pub fn select(&mut self, mode: TelemetryMode) {
        if self.mode != mode && mode == TelemetryMode::Disabled {
            self.opt_outs = self.opt_outs.wrapping_add(1);
        }
        self.mode = mode;
    }
}

pub enum TelemetryCmd {
    Event(TelemetryEvent, u64),
    PreferenceChanged,
    FlushAndStop(super::ShutdownSignal),
}

pub struct WorkerConfig {
    pub data_dir: PathBuf,
    pub writable: bool,
    pub initial_mode: TelemetryMode,
    pub wizard_eligible: bool,
    pub app_version: String,
    pub channel: String,
    pub environment: String,
    pub endpoint: String,
}

pub struct TelemetryWorkerCore {
    state_path: PathBuf,
    writable: bool,
    mode: TelemetryMode,
    wizard_eligible: bool,
    applied_opt_outs: u64,
    generation: u64,
    app_version: String,
    channel: String,
    environment: String,
    endpoint: String,
    state: TelemetryDiskState,
    session_id: Option<String>,
    last_activity_unix: Option<u64>,
    active_minutes_sent: HashSet<u64>,
    tool_minutes_sent: HashSet<(String, u64)>,
    first_activity_seen: bool,
    last_flush_unix: Option<u64>,
    started_at_unix: u64,
    backoff_until_unix: Option<u64>,
    backoff_streak: u32,
    recovered_gap_days: Option<i64>,
    dirty_since_unix: Option<u64>,
    preview_ring: Arc<Mutex<VecDeque<QueuedEvent>>>,
    preference: Arc<Mutex<TelemetryPreference>>,
}

impl TelemetryWorkerCore {
    pub fn new(
        cfg: WorkerConfig,
        preview_ring: Arc<Mutex<VecDeque<QueuedEvent>>>,
        preference: Arc<Mutex<TelemetryPreference>>,
        now_unix: u64,
    ) -> Self {
        let state_path = cfg.data_dir.join(STATE_FILE_NAME);
        let kst_today = kst_date_from_unix(now_unix);
        let day = kst_day(now_unix);
        let mut state = if cfg.initial_mode == TelemetryMode::Enabled && cfg.writable {
            load_state(&state_path, cfg.wizard_eligible, day)
        } else {
            TelemetryDiskState::new(Origin::Reset, day)
        };
        if cfg.initial_mode == TelemetryMode::Enabled {
            if state.ephemeral_date_kst != kst_today || state.ephemeral_id.is_empty() {
                state.ephemeral_id = generate_ephemeral_id(&kst_today);
                state.ephemeral_date_kst = kst_today;
            }
        } else if cfg.initial_mode == TelemetryMode::Disabled && cfg.writable {
            delete_state_file(&state_path);
        }

        Self {
            state_path,
            writable: cfg.writable,
            mode: cfg.initial_mode,
            wizard_eligible: cfg.wizard_eligible,
            applied_opt_outs: 0,
            generation: 1,
            app_version: cfg.app_version,
            channel: cfg.channel,
            environment: cfg.environment,
            endpoint: cfg.endpoint,
            state,
            session_id: None,
            last_activity_unix: None,
            active_minutes_sent: HashSet::new(),
            tool_minutes_sent: HashSet::new(),
            first_activity_seen: false,
            last_flush_unix: None,
            started_at_unix: now_unix,
            backoff_until_unix: None,
            backoff_streak: 0,
            recovered_gap_days: None,
            dirty_since_unix: None,
            preview_ring,
            preference,
        }
    }

    pub fn is_enabled(&self) -> bool {
        self.mode == TelemetryMode::Enabled
    }

    #[cfg(test)]
    pub fn generation(&self) -> u64 {
        self.generation
    }

    #[cfg(test)]
    pub fn queue_len(&self) -> usize {
        self.state.queue.len()
    }

    #[cfg(test)]
    pub fn ephemeral_id(&self) -> &str {
        &self.state.ephemeral_id
    }

    #[cfg(test)]
    pub fn session_id(&self) -> Option<&str> {
        self.session_id.as_deref()
    }

    fn ensure_kst_rotation(&mut self, now_unix: u64) {
        let today = kst_date_from_unix(now_unix);
        if self.state.ephemeral_date_kst != today || self.state.ephemeral_id.is_empty() {
            self.state.ephemeral_date_kst = today.clone();
            self.state.ephemeral_id = generate_ephemeral_id(&today);
            // KST 자정 교차 시 $session_id 동시 회전 + 분당 중복 방지 셋 초기화(전날 세션 분리)
            self.session_id = None;
            self.last_activity_unix = None;
            self.active_minutes_sent.clear();
            self.tool_minutes_sent.clear();
            self.dirty_since_unix.get_or_insert(now_unix);
        }
    }

    fn base_props(&self) -> Map<String, Value> {
        let mut props = Map::new();
        props.insert("schema_version".into(), Value::from(TELEMETRY_SCHEMA_VERSION));
        props.insert("app_version".into(), Value::from(self.app_version.clone()));
        props.insert("os".into(), Value::from(current_os()));
        props.insert("arch".into(), Value::from(current_arch()));
        props.insert("channel".into(), Value::from(self.channel.clone()));
        props.insert("environment".into(), Value::from(self.environment.clone()));
        props.insert("$process_person_profile".into(), Value::Bool(false));
        props.insert("$geoip_disable".into(), Value::Bool(true));
        props.insert("$ip".into(), Value::from("0.0.0.0"));
        if let Some(sid) = &self.session_id {
            props.insert("$session_id".into(), Value::from(sid.clone()));
        }
        props
    }

    fn make_event(
        &self,
        name: &str,
        event_props: Map<String, Value>,
        now_unix: u64,
    ) -> QueuedEvent {
        let mut props = self.base_props();
        for (k, v) in event_props {
            props.insert(k, v);
        }
        QueuedEvent {
            uuid: generate_event_uuid(),
            event: name.to_string(),
            distinct_id: self.state.ephemeral_id.clone(),
            timestamp: utc_iso_from_unix(now_unix),
            properties: props,
        }
    }

    fn push_event(&mut self, name: &str, event_props: Map<String, Value>, now_unix: u64) {
        let item = self.make_event(name, event_props, now_unix);
        self.state.queue.push_back(item);
        if self.state.queue.len() > MAX_QUEUE_LEN {
            self.state.discard_lowest_priority();
        }
        self.dirty_since_unix.get_or_insert(now_unix);
    }

    fn queue_drop_reports(&mut self, now_unix: u64) {
        if self.state.dropped_bulk == 0 && self.state.dropped_essential == 0 {
            return;
        }
        self.ensure_kst_rotation(now_unix);
        while self.state.queue.len()
            + usize::from(self.state.dropped_bulk > 0)
            + usize::from(self.state.dropped_essential > 0)
            > MAX_QUEUE_LEN
        {
            self.state.discard_lowest_priority();
        }
        for (kind, count) in [
            ("bulk", std::mem::take(&mut self.state.dropped_bulk)),
            (
                "essential",
                std::mem::take(&mut self.state.dropped_essential),
            ),
        ] {
            let bucket = match count {
                0 => continue,
                1..=9 => "1_9",
                10..=99 => "10_99",
                _ => "100p",
            };
            let props = Map::from_iter([
                ("kind".into(), kind.into()),
                ("dropped_bucket".into(), bucket.into()),
            ]);
            let report = self.make_event("queue_dropped", props, now_unix);
            self.state.queue.push_front(report);
        }
        self.dirty_since_unix.get_or_insert(now_unix);
    }

    pub fn maybe_emit_app_version_seen(&mut self, now_unix: u64) {
        if !self.is_enabled() || !self.consent_current() {
            return;
        }
        self.ensure_kst_rotation(now_unix);
        if self.state.last_seen_version == self.app_version {
            return;
        }
        let mut extra = Map::new();
        if !self.state.last_seen_version.is_empty() {
            extra.insert("prev_version".into(), Value::from(self.state.last_seen_version.clone()));
        }
        self.state.last_seen_version = self.app_version.clone();
        self.push_event("app_version_seen", extra, now_unix);
    }

    pub fn handle_event(&mut self, ev: TelemetryEvent, now_unix: u64) {
        if !self.is_enabled() || !self.consent_current() {
            return;
        }
        let Some(clean_props) = sanitize_event_props(ev.name, &ev.props) else {
            return;
        };
        self.ensure_kst_rotation(now_unix);

        if ev.counts_as_activity {
            let need_new_session = match self.last_activity_unix {
                None => true,
                Some(prev) => now_unix.saturating_sub(prev) >= SESSION_IDLE_SECS,
            };
            if need_new_session || self.session_id.is_none() {
                self.session_id = Some(generate_session_id());
                self.push_event("session_started", Map::new(), now_unix);
            }
            self.last_activity_unix = Some(now_unix);

            if !self.first_activity_seen {
                self.first_activity_seen = true;
                let target_base = now_unix.saturating_sub(PERIODIC_FLUSH_SECS - INITIAL_ACTIVE_FLUSH_SECS);
                if self.last_flush_unix.is_none() || self.last_flush_unix.is_some_and(|b| b > target_base) {
                    // 첫 활동 후 30초 경과 시 1차 플러시되도록 기준점을 맞춘다.
                    self.last_flush_unix = Some(target_base);
                }
            }

            self.emit_daily(Stream::Active, now_unix);

            let minute_bucket = utc_minute_bucket(now_unix);
            if self.active_minutes_sent.insert(minute_bucket) {
                let mut mprops = Map::new();
                if let Some(tid) = ev.tool_id {
                    mprops.insert("tool_id".into(), Value::from(tid));
                }
                self.push_event("active_minute", mprops, now_unix);
            }
            if let Some(tid) = ev.tool_id {
                if self.tool_minutes_sent.insert((tid.to_string(), minute_bucket)) {
                    let mut tprops = Map::new();
                    tprops.insert("tool_id".into(), Value::from(tid));
                    self.push_event(TELEMETRY_MARKER_EVENT, tprops, now_unix);
                }
            }
        }

        self.push_event(ev.name, clean_props, now_unix);
    }

    fn emit_daily(&mut self, stream: Stream, now_unix: u64) {
        let date = &self.state.ephemeral_date_kst;
        let (event, last_emitted) = match stream {
            Stream::Active => ("app_active", &mut self.state.last_active_date_kst),
            Stream::Alive => ("app_alive", &mut self.state.last_alive_date_kst),
        };
        if last_emitted == date {
            return;
        }
        // 기록을 저장할 수 없는 기기는 실행마다 새 이력으로 시작한다. 간격 값을 보내면
        // 실행할 때마다 신규 기기로 세어지므로 옛 판처럼 이력 없이 사용 사실만 보낸다.
        if !self.writable {
            last_emitted.clone_from(date);
            if let Stream::Active = stream {
                self.push_event(event, Map::new(), now_unix);
            }
            return;
        }
        if let Some(props) = self.state.history.record(stream, kst_day(now_unix)) {
            last_emitted.clone_from(date);
            self.push_event(event, props, now_unix);
        }
    }

    fn observe_running(&mut self, now_unix: u64) {
        if self.is_enabled() && self.consent_current() {
            self.ensure_kst_rotation(now_unix);
            self.emit_daily(Stream::Alive, now_unix);
        }
    }

    fn next_wakeup(&self, now_unix: u64, jitter: u64) -> Option<Duration> {
        if !self.is_enabled() {
            return None;
        }
        let seconds = if self.state.queue.is_empty() && self.dirty_since_unix.is_none() {
            midnight_delay(now_unix, jitter)
        } else {
            DISK_DEBOUNCE_SECS
        };
        Some(Duration::from_secs(seconds))
    }

    fn sync_preference(&mut self, now_unix: u64) {
        let requested = *self.preference.lock().unwrap_or_else(|e| e.into_inner());
        if self.applied_opt_outs != requested.opt_outs {
            self.set_mode(TelemetryMode::Disabled, now_unix);
            self.applied_opt_outs = requested.opt_outs;
        }
        self.set_mode(requested.mode, now_unix);
    }

    fn consent_current(&self) -> bool {
        let requested = self.preference.lock().unwrap_or_else(|e| e.into_inner());
        requested.mode == TelemetryMode::Enabled && self.applied_opt_outs == requested.opt_outs
    }

    fn set_mode(&mut self, mode: TelemetryMode, now_unix: u64) {
        if self.mode == mode { return; }
        let was_held = self.mode == TelemetryMode::Held;
        self.mode = mode;
        self.generation = self.generation.saturating_add(1);
        if mode == TelemetryMode::Disabled {
            self.state = TelemetryDiskState::new(Origin::Reset, kst_day(now_unix));
            self.wizard_eligible = false;
            self.session_id = None;
            self.last_activity_unix = None;
            self.active_minutes_sent.clear();
            self.tool_minutes_sent.clear();
            self.first_activity_seen = false;
            self.backoff_until_unix = None;
            self.backoff_streak = 0;
            self.recovered_gap_days = None;
            self.dirty_since_unix = None;
            if let Ok(mut ring) = self.preview_ring.lock() {
                ring.clear();
            }
            if self.writable {
                delete_state_file(&self.state_path);
            }
        } else if mode == TelemetryMode::Enabled {
            if was_held && self.writable {
                self.state = load_state(&self.state_path, self.wizard_eligible, kst_day(now_unix));
            } else {
                self.state = TelemetryDiskState::new(Origin::Reset, kst_day(now_unix));
            }
            self.ensure_kst_rotation(now_unix);
            save_state_atomic(&self.state_path, &self.state, self.writable);
            self.dirty_since_unix = None;
        }
    }

    pub fn should_flush(&self, now_unix: u64, force: bool) -> bool {
        if !self.is_enabled() || self.state.queue.is_empty() {
            return false;
        }
        if let Some(until) = self.backoff_until_unix {
            if now_unix < until {
                return false;
            }
        }
        if force || self.state.queue.len() >= BATCH_TRIGGER_COUNT {
            return true;
        }
        let base = self.last_flush_unix.unwrap_or(self.started_at_unix);
        now_unix.saturating_sub(base) >= PERIODIC_FLUSH_SECS
    }

    fn take_byte_bounded_chunk(&self, max_bytes: usize) -> Vec<QueuedEvent> {
        let mut out = Vec::new();
        let mut total_bytes = 24usize;
        for item in self.state.queue.iter().take(50) {
            let item_size = serde_json::to_vec(item).map(|v| v.len()).unwrap_or(512);
            if !out.is_empty() && total_bytes.saturating_add(item_size + 1) > max_bytes {
                break;
            }
            total_bytes = total_bytes.saturating_add(item_size + 1);
            out.push(item.clone());
        }
        out
    }

    fn send_if_enabled(
        &mut self,
        transport: &mut dyn TelemetryTransport,
        batch: &[QueuedEvent],
        now_unix: u64,
    ) -> Result<SendOutcome, ()> {
        if !self.consent_current() {
            return Err(());
        }
        let outcome = transport.send_batch(&self.endpoint, batch);
        if !self.consent_current() {
            return Err(());
        }
        if let SendOutcome::Accepted { transmitted: true } = outcome {
            if let Some(start) = self.state.failure_start_kst.take() {
                let days = kst_day(now_unix).saturating_sub(start);
                if days > 0 {
                    self.recovered_gap_days = Some(days);
                }
            }
            if let Ok(mut ring) = self.preview_ring.lock() {
                for item in batch {
                    if ring.len() >= MAX_PREVIEW_ITEMS {
                        ring.pop_front();
                    }
                    ring.push_back(item.clone());
                }
            }
        } else if matches!(outcome, SendOutcome::Retryable { .. } | SendOutcome::BadRequestOrTooLarge(_)) {
            self.state.failure_start_kst.get_or_insert(kst_day(now_unix));
        }
        Ok(outcome)
    }

    fn send_with_halving_split(
        &mut self,
        transport: &mut dyn TelemetryTransport,
        chunk: Vec<QueuedEvent>,
        now_unix: u64,
    ) -> Result<usize, ()> {
        let gen_at_start = self.generation;
        match self.send_if_enabled(transport, &chunk, now_unix)? {
            SendOutcome::Accepted { .. } => {
                if self.generation != gen_at_start {
                    return Ok(0);
                }
                self.backoff_until_unix = None;
                self.backoff_streak = 0;
                Ok(chunk.len())
            }
            SendOutcome::BadRequestOrTooLarge(_) => {
                if self.generation != gen_at_start {
                    return Ok(0);
                }
                if chunk.len() <= 1 {
                    // 단건 불량 항목 폐기 (Head-of-Line 블로킹 차단)
                    return Ok(chunk.len());
                }
                let mid = chunk.len() / 2;
                let left = chunk[..mid].to_vec();
                let right = chunk[mid..].to_vec();
                let mut popped = 0usize;
                match self.send_if_enabled(transport, &left, now_unix)? {
                    SendOutcome::Accepted { .. } => {
                        self.backoff_until_unix = None;
                        self.backoff_streak = 0;
                        popped += left.len();
                    }
                    SendOutcome::BadRequestOrTooLarge(_) => {
                        // 분할 후에도 400/413이면 불량 조각 폐기
                        popped += left.len();
                    }
                    SendOutcome::Retryable { retry_after_secs, .. } => {
                        transport.reset_client();
                        self.apply_backoff(now_unix, retry_after_secs);
                        return Err(());
                    }
                }
                match self.send_if_enabled(transport, &right, now_unix)? {
                    SendOutcome::Accepted { .. } => {
                        self.backoff_until_unix = None;
                        self.backoff_streak = 0;
                        popped += right.len();
                    }
                    SendOutcome::BadRequestOrTooLarge(_) => {
                        popped += right.len();
                    }
                    SendOutcome::Retryable { retry_after_secs, .. } => {
                        transport.reset_client();
                        self.apply_backoff(now_unix, retry_after_secs);
                        if popped > 0 {
                            for _ in 0..popped {
                                self.state.queue.pop_front();
                            }
                            self.dirty_since_unix.get_or_insert(now_unix);
                        }
                        return Err(());
                    }
                }
                Ok(popped)
            }
            SendOutcome::Retryable { retry_after_secs, .. } => {
                if self.generation != gen_at_start {
                    return Ok(0);
                }
                transport.reset_client();
                self.apply_backoff(now_unix, retry_after_secs);
                Err(())
            }
        }
    }

    fn apply_backoff(&mut self, now_unix: u64, retry_after_secs: Option<u64>) {
        self.state
            .failure_start_kst
            .get_or_insert(kst_day(now_unix));
        let wait = if let Some(explicit) = retry_after_secs {
            self.backoff_streak = 0;
            explicit.clamp(1, 86_400)
        } else {
            let base = 30u64.saturating_mul(1u64 << self.backoff_streak.min(5)).min(MAX_BACKOFF_SECS);
            self.backoff_streak = self.backoff_streak.saturating_add(1).min(5);
            base
        };
        self.backoff_until_unix = Some(now_unix.saturating_add(wait));
    }

    pub fn flush_once(&mut self, transport: &mut dyn TelemetryTransport, now_unix: u64, force: bool) {
        if !self.consent_current() || !self.should_flush(now_unix, force) {
            return;
        }
        self.queue_drop_reports(now_unix);
        if self.dirty_since_unix.is_some() {
            save_state_atomic(&self.state_path, &self.state, self.writable);
            self.dirty_since_unix = None;
        }

        while !self.state.queue.is_empty() {
            if !self.is_enabled() || !self.consent_current() {
                return;
            }
            if let Some(until) = self.backoff_until_unix {
                if now_unix < until {
                    break;
                }
            }
            let chunk = self.take_byte_bounded_chunk(MAX_BATCH_BYTES);
            if chunk.is_empty() {
                break;
            }
            let outcome = self.send_with_halving_split(transport, chunk, now_unix);
            match outcome {
                Ok(0) => break,
                Ok(popped) => {
                    if !self.is_enabled() || !self.consent_current() {
                        return;
                    }
                    for _ in 0..popped {
                        self.state.queue.pop_front();
                    }
                    self.last_flush_unix = Some(now_unix);
                    self.dirty_since_unix = Some(now_unix);
                }
                Err(()) => {
                    if !self.is_enabled() || !self.consent_current() {
                        return;
                    }
                    self.last_flush_unix = Some(now_unix);
                }
            }
            // Remove the acknowledged prefix before adding a recovery report.
            if let Some(days) = self.recovered_gap_days.take() {
                let bucket = match days {
                    1 => "1",
                    2..=3 => "2_3",
                    4..=7 => "4_7",
                    8..=30 => "8_30",
                    _ => "31p",
                };
                self.ensure_kst_rotation(now_unix);
                let props = Map::from_iter([("days_bucket".into(), bucket.into())]);
                self.push_event("telemetry_gap", props, now_unix);
                save_state_atomic(&self.state_path, &self.state, self.writable);
            }
            if outcome.is_err() {
                break;
            }
        }
        if self.is_enabled() && self.consent_current() {
            save_state_atomic(&self.state_path, &self.state, self.writable);
            self.dirty_since_unix = None;
        }
    }

    pub fn maybe_debounce_save(&mut self, now_unix: u64) {
        if !self.is_enabled() || !self.consent_current() {
            return;
        }
        if let Some(dirty_at) = self.dirty_since_unix {
            if now_unix.saturating_sub(dirty_at) >= DISK_DEBOUNCE_SECS {
                save_state_atomic(&self.state_path, &self.state, self.writable);
                self.dirty_since_unix = None;
            }
        }
    }

    pub fn flush_and_stop(&mut self, transport: &mut dyn TelemetryTransport, now_unix: u64) {
        self.sync_preference(now_unix);
        if self.is_enabled() {
            self.observe_running(now_unix);
            self.flush_once(transport, now_unix, true);
            if self.consent_current() {
                save_state_atomic(&self.state_path, &self.state, self.writable);
                self.dirty_since_unix = None;
            }
            self.sync_preference(now_unix);
        }
    }
}

pub fn unix_now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn finish_shutdown(done: super::ShutdownSignal, flush: impl FnOnce()) {
    flush();
    let _ = done.send(());
}

pub fn run_worker_loop_with_shutdown(
    cfg: WorkerConfig,
    rx: std::sync::mpsc::Receiver<TelemetryCmd>,
    preview_ring: Arc<Mutex<VecDeque<QueuedEvent>>>,
    preference: Arc<Mutex<TelemetryPreference>>,
    shutdown_latch: super::ShutdownLatch,
    mut transport: Box<dyn TelemetryTransport>,
) {
    let mut core = TelemetryWorkerCore::new(cfg, preview_ring, preference, unix_now_secs());
    core.maybe_emit_app_version_seen(unix_now_secs());
    let jitter = u64::from(random_bytes_16()[0]) % 121;

    loop {
        let now = unix_now_secs();
        core.sync_preference(now);
        core.observe_running(now);
        let pending_stop = shutdown_latch.lock().unwrap_or_else(|e| e.into_inner()).take();
        // 종료 명령을 넣을 공간이 없었다면 채널 안의 기존 이벤트부터 한 번 비운다.
        let wait_cmd = if pending_stop.is_some() {
            rx.try_recv().map_err(|_| std::sync::mpsc::RecvTimeoutError::Timeout)
        } else if let Some(timeout) = core.next_wakeup(now, jitter) {
            rx.recv_timeout(timeout)
        } else {
            rx.recv().map_err(|_| std::sync::mpsc::RecvTimeoutError::Disconnected)
        };
        let first = match wait_cmd {
            Ok(cmd) => Some(cmd),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => None,
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                core.flush_and_stop(&mut *transport, unix_now_secs());
                return;
            }
        };
        for cmd in first.into_iter().chain(rx.try_iter()).take(super::CHANNEL_CAPACITY) {
            core.sync_preference(unix_now_secs());
            match cmd {
                TelemetryCmd::Event(ev, opt_outs) if opt_outs == core.applied_opt_outs => {
                    core.handle_event(ev, unix_now_secs());
                }
                TelemetryCmd::Event(..) | TelemetryCmd::PreferenceChanged => {}
                TelemetryCmd::FlushAndStop(done) => {
                    finish_shutdown(done, || core.flush_and_stop(&mut *transport, unix_now_secs()));
                    return;
                }
            }
        }
        if let Some(done) = pending_stop {
            finish_shutdown(done, || core.flush_and_stop(&mut *transport, unix_now_secs()));
            return;
        }
        core.sync_preference(unix_now_secs());
        let now = unix_now_secs();
        core.flush_once(&mut *transport, now, false);
        core.maybe_debounce_save(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::telemetry::transport::encode_checked_batch;
    #[cfg(not(feature = "telemetry"))]
    use crate::telemetry::transport::NoopTransport;
    use std::path::Path;
    use std::sync::mpsc;

    struct FakeTransport {
        outcomes: VecDeque<SendOutcome>,
        sent_batches: Vec<Vec<QueuedEvent>>,
        reset_count: usize,
        default_outcome: SendOutcome,
        disable_after: Option<(usize, Arc<Mutex<TelemetryPreference>>)>,
    }

    impl FakeTransport {
        fn new(outcomes: impl IntoIterator<Item = SendOutcome>) -> Self {
            Self {
                outcomes: outcomes.into_iter().collect(),
                sent_batches: Vec::new(),
                reset_count: 0,
                default_outcome: SendOutcome::Accepted { transmitted: true },
                disable_after: None,
            }
        }
    }

    impl TelemetryTransport for FakeTransport {
        fn send_batch(&mut self, _endpoint: &str, batch: &[QueuedEvent]) -> SendOutcome {
            self.sent_batches.push(batch.to_vec());
            if let Some((count, flag)) = &self.disable_after {
                if self.sent_batches.len() == *count {
                    flag.lock().unwrap().select(TelemetryMode::Disabled);
                }
            }
            self.outcomes.pop_front().unwrap_or(self.default_outcome)
        }

        fn reset_client(&mut self) {
            self.reset_count += 1;
        }
    }

    fn tmp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("shookshok-tel-{tag}-{}", crate::telemetry::store::generate_session_id()));
        let _ = std::fs::create_dir_all(&dir);
        dir
    }

    fn mk_core(dir: &Path, initial_enabled: bool, writable: bool, now_unix: u64) -> TelemetryWorkerCore {
        core_with_mode(dir, initial_enabled.into(), writable, now_unix)
    }

    fn core_with_mode(dir: &Path, initial_mode: TelemetryMode, writable: bool, now_unix: u64) -> TelemetryWorkerCore {
        let ring = Arc::new(Mutex::new(VecDeque::new()));
        let flag = Arc::new(Mutex::new(TelemetryPreference::new(initial_mode)));
        TelemetryWorkerCore::new(
            WorkerConfig {
                data_dir: dir.to_path_buf(),
                writable,
                wizard_eligible: true,
                initial_mode,
                app_version: "1.7.0".into(),
                channel: "win-store".into(),
                environment: "test".into(),
                endpoint: "https://telemetry.ssamuniverse.com/v1/batch".into(),
            },
            ring,
            flag,
            now_unix,
        )
    }

    #[test]
    fn unwritable_storage_sends_activity_without_history_claims() {
        let dir = tmp_dir("unwritable-history");
        let now = 1_796_100_000;
        let mut core = mk_core(&dir, true, false, now);
        core.handle_event(TelemetryEvent::activity("draw_restored", Some("draw")), now);
        core.observe_running(now);
        core.handle_event(TelemetryEvent::activity("draw_restored", Some("draw")), now + 60);
        let daily: Vec<_> = core
            .state
            .queue
            .iter()
            .filter(|e| e.event == "app_active" || e.event == "app_alive")
            .collect();
        assert_eq!(daily.len(), 1);
        assert_eq!(daily[0].event, "app_active");
        assert!(daily[0].properties.get("prev_active_gap").is_none());
        assert!(daily[0].properties.get("history_origin").is_none());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn overflow_preserves_daily_activity_and_reports_bulk_loss() {
        let dir = tmp_dir("overflow");
        let now = 1_796_100_000;
        let mut core = mk_core(&dir, true, false, now);
        core.handle_event(TelemetryEvent::activity("draw_restored", Some("draw")), now);
        for _ in 0..600 {
            core.handle_event(TelemetryEvent::passive("pin_action", None), now);
        }
        assert!(core.state.queue.iter().any(|e| e.event == "app_active"));
        let mut tr = FakeTransport::new([]);
        core.flush_once(&mut tr, now, true);
        let reports: Vec<_> = tr
            .sent_batches
            .iter()
            .flatten()
            .filter(|e| e.event == "queue_dropped")
            .collect();
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].properties["kind"], "bulk");
        assert_eq!(reports[0].properties["dropped_bucket"], "100p");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn recovery_reports_a_persisted_gap_once_after_real_delivery() {
        let dir = tmp_dir("delivery-gap");
        let now = 1_796_100_000;
        let mut core = mk_core(&dir, true, true, now);
        core.handle_event(TelemetryEvent::passive("app_started", None), now);
        let mut tr = FakeTransport::new([SendOutcome::Retryable {
            status: None,
            retry_after_secs: None,
        }]);
        core.flush_once(&mut tr, now, true);
        let later = now + 3 * 86_400;
        let mut restored = mk_core(&dir, true, true, later);
        restored.flush_once(&mut tr, later, true);
        restored.handle_event(TelemetryEvent::passive("app_started", None), later + 1);
        restored.flush_once(&mut tr, later + 1, true);
        let recovered: Vec<_> = tr
            .sent_batches
            .iter()
            .flatten()
            .filter(|e| e.event == "telemetry_gap")
            .collect();
        assert_eq!(recovered.len(), 1);
        assert_eq!(recovered[0].properties["days_bucket"], "2_3");
        assert!(recovered[0]
            .distinct_id
            .starts_with(&format!("eph-{}-", kst_date_from_unix(later))));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn running_days_are_independent_from_activity_and_survive_restart() {
        let dir = tmp_dir("daily-signals");
        let now = 1_796_137_199;
        let mut core = mk_core(&dir, true, true, now);
        assert_eq!(core.next_wakeup(now, 120), Some(Duration::from_secs(121)));
        core.observe_running(now);
        core.observe_running(now + 1);
        core.observe_running(now + 1);
        core.handle_event(TelemetryEvent::activity("draw_restored", None), now + 1);
        core.maybe_debounce_save(now + 10);
        let mut restored = mk_core(&dir, true, true, now + 20);
        restored.observe_running(now + 20);
        let running: Vec<_> = restored
            .state
            .queue
            .iter()
            .filter(|e| e.event == "app_alive")
            .collect();
        assert_eq!(running.len(), 2);
        assert_eq!(running[0].properties["alive_origin"], "fresh");
        assert_eq!(running[1].properties["prev_alive_gap"], 1);
        assert_eq!(running[1].timestamp, utc_iso_from_unix(now + 1));
        let active = restored
            .state
            .queue
            .iter()
            .find(|e| e.event == "app_active")
            .unwrap();
        assert_eq!(active.properties["prev_active_gap"], 0);
        assert_eq!(active.properties["install_age_bucket"], "d1");
        restored
            .preference
            .lock()
            .unwrap()
            .select(TelemetryMode::Disabled);
        restored.sync_preference(now + 30);
        restored
            .preference
            .lock()
            .unwrap()
            .select(TelemetryMode::Enabled);
        restored.sync_preference(now + 31);
        restored.handle_event(TelemetryEvent::activity("draw_restored", None), now + 31);
        let active = restored
            .state
            .queue
            .iter()
            .find(|e| e.event == "app_active")
            .unwrap();
        assert_eq!(active.properties["history_origin"], "reset");
        assert_eq!(active.properties["install_age_bucket"], "unknown");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn t01_kst_자정_회전시_ephemeral_id와_session_id를_동시_회전한다() {
        let dir = tmp_dir("t01");
        // 2026-12-01 14:59:59 UTC == 2026-12-01 23:59:59 KST
        let before_mid = 1_796_137_199;
        let after_mid = before_mid + 10;
        let mut core = mk_core(&dir, true, true, before_mid);
        let id1 = core.ephemeral_id().to_string();
        core.handle_event(TelemetryEvent::activity("capture_completed", Some("capture_region")), before_mid);
        let sid1 = core.session_id().unwrap().to_string();

        core.handle_event(TelemetryEvent::activity("capture_completed", Some("capture_region")), after_mid);
        let id2 = core.ephemeral_id().to_string();
        let sid2 = core.session_id().unwrap().to_string();

        assert_ne!(id1, id2);
        assert!(id2.starts_with("eph-2026-12-02-"));
        assert_ne!(sid1, sid2);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn t02_오프라인_큐_항목은_자정_후에도_생성시점_distinct_id와_timestamp를_유지한다() {
        let dir = tmp_dir("t02");
        let before_mid = 1_796_137_190;
        let after_mid = before_mid + 60;
        let mut core = mk_core(&dir, true, true, before_mid);
        let old_id = core.ephemeral_id().to_string();
        core.handle_event(TelemetryEvent::passive("app_started", None).prop("autostart", false), before_mid);
        core.handle_event(TelemetryEvent::passive("app_started", None).prop("autostart", true), after_mid);
        let new_id = core.ephemeral_id().to_string();

        let mut tr = FakeTransport::new([]);
        core.flush_once(&mut tr, after_mid, true);
        assert_eq!(tr.sent_batches[0][0].distinct_id, old_id);
        assert_eq!(tr.sent_batches[0][1].distinct_id, new_id);
        assert_ne!(tr.sent_batches[0][0].timestamp, tr.sent_batches[0][1].timestamp);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn t03_30분_무활동후_세션_분할_및_session_started_재발행() {
        let dir = tmp_dir("t03");
        let t0 = 1_796_100_000;
        let mut core = mk_core(&dir, true, true, t0);
        core.handle_event(TelemetryEvent::activity("pin_action", Some("pin")).prop("action", "copy"), t0);
        let sid1 = core.session_id().unwrap().to_string();
        core.handle_event(TelemetryEvent::activity("pin_action", Some("pin")).prop("action", "save"), t0 + 1799);
        assert_eq!(core.session_id(), Some(sid1.as_str()));

        core.handle_event(TelemetryEvent::activity("pin_action", Some("pin")).prop("action", "close"), t0 + 1799 + 1800);
        let sid2 = core.session_id().unwrap().to_string();
        assert_ne!(sid1, sid2);

        let session_starts = core.state.queue.iter().filter(|e| e.event == "session_started").count();
        assert_eq!(session_starts, 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn t04_app_version_seen은_버전당_1회만_발행한다() {
        let dir = tmp_dir("t04");
        let now = 1_796_100_000;
        let mut c1 = mk_core(&dir, true, true, now);
        c1.maybe_emit_app_version_seen(now);
        assert_eq!(c1.state.queue.iter().filter(|e| e.event == "app_version_seen").count(), 1);
        save_state_atomic(&dir.join(STATE_FILE_NAME), &c1.state, true);

        let mut c2 = mk_core(&dir, true, true, now + 10);
        c2.maybe_emit_app_version_seen(now + 10);
        assert_eq!(c2.state.queue.iter().filter(|e| e.event == "app_version_seen").count(), 1);

        // 버전 업그레이드 시 prev_version 포함해 1회 추가
        c2.app_version = "1.8.0".into();
        c2.maybe_emit_app_version_seen(now + 20);
        let last = c2.state.queue.back().unwrap();
        assert_eq!(last.event, "app_version_seen");
        assert_eq!(last.properties.get("prev_version").and_then(Value::as_str), Some("1.7.0"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn t05_비활동_이벤트는_active_minute과_session을_생성하지_않는다() {
        let dir = tmp_dir("t05");
        let now = 1_796_100_000;
        let mut core = mk_core(&dir, true, true, now);
        core.handle_event(TelemetryEvent::passive("app_started", None).prop("autostart", true), now);
        core.handle_event(TelemetryEvent::passive("app_error", None).prop("area", "capture").prop("code", "timeout"), now + 1);
        core.handle_event(TelemetryEvent::passive("update_action", Some("system_ui")).prop("action", "popup_shown"), now + 2);
        core.handle_event(TelemetryEvent::passive("timer_run_action", Some("timer")).prop("action", "completed"), now + 3);

        assert_eq!(core.session_id(), None);
        assert!(core.state.queue.iter().all(|e| !matches!(e.event.as_str(), "session_started" | "app_active" | "active_minute" | "tool_active_minute")));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn t06_active_minute은_utc_분당_1회만_중복_없이_발행한다() {
        let dir = tmp_dir("t06");
        let now = 1_796_100_020; // exact minute + 20s
        let mut core = mk_core(&dir, true, true, now);
        core.handle_event(TelemetryEvent::activity("draw_exported", Some("draw")).prop("action", "copy"), now);
        core.handle_event(TelemetryEvent::activity("draw_exported", Some("draw")).prop("action", "save"), now + 10);
        core.handle_event(TelemetryEvent::activity("draw_exported", Some("draw")).prop("action", "copy"), now + 60);

        assert_eq!(core.state.queue.iter().filter(|e| e.event == "active_minute").count(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn t07_tool_active_minute은_tool_id와_utc_분_조합당_1회씩_발행한다() {
        let dir = tmp_dir("t07");
        let now = 1_796_100_020;
        let mut core = mk_core(&dir, true, true, now);
        core.handle_event(TelemetryEvent::activity("draw_exported", Some("draw")).prop("action", "copy"), now);
        core.handle_event(TelemetryEvent::activity("draw_exported", Some("draw")).prop("action", "save"), now + 5);
        core.handle_event(TelemetryEvent::activity("pin_action", Some("pin")).prop("action", "copy"), now + 6);

        let tool_mins: Vec<&str> = core
            .state
            .queue
            .iter()
            .filter(|e| e.event == "tool_active_minute")
            .filter_map(|e| e.properties.get("tool_id").and_then(Value::as_str))
            .collect();
        assert_eq!(tool_mins, vec!["draw", "pin"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn t08_비활성_옵트아웃_시_큐와_세션과_디스크를_즉시_삭제하고_세대를_올린다() {
        let dir = tmp_dir("t08");
        let now = 1_796_100_000;
        let mut core = mk_core(&dir, true, true, now);
        core.handle_event(TelemetryEvent::activity("capture_restored", Some("capture_region")), now);
        core.flush_once(&mut FakeTransport::new([]), now, true);
        assert!(!core.preview_ring.lock().unwrap().is_empty());
        core.handle_event(TelemetryEvent::passive("app_started", None), now + 1);
        assert_eq!(core.queue_len(), 1);
        save_state_atomic(&dir.join(STATE_FILE_NAME), &core.state, true);
        assert!(dir.join(STATE_FILE_NAME).is_file());
        let old_gen = core.generation();

        core.preference.lock().unwrap().select(TelemetryMode::Disabled);
        core.sync_preference(now + 2);
        assert!(!core.is_enabled());
        assert_eq!(core.generation(), old_gen + 1);
        assert_eq!(core.queue_len(), 0);
        assert_eq!(core.session_id(), None);
        assert_eq!(core.preview_ring.lock().unwrap().len(), 0);
        assert!(!dir.join(STATE_FILE_NAME).exists());

        core.handle_event(
            TelemetryEvent::activity("capture_restored", Some("capture_region")),
            now + 3,
        );
        assert_eq!(core.queue_len(), 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn t09_옵트아웃_후_재활성_시_새_ephemeral_id를_발급한다() {
        let dir = tmp_dir("t09");
        let now = 1_796_100_000;
        let mut core = mk_core(&dir, true, true, now);
        let id1 = core.ephemeral_id().to_string();
        core.preference.lock().unwrap().select(TelemetryMode::Disabled);
        core.sync_preference(now + 1);
        core.preference.lock().unwrap().select(TelemetryMode::Enabled);
        core.sync_preference(now + 2);
        let id2 = core.ephemeral_id().to_string();
        assert_ne!(id1, id2);
        assert!(!id2.is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn t10_화이트리스트_외_이벤트와_금지속성_과대문자열은_차단된다() {
        let dir = tmp_dir("t10");
        let now = 1_796_100_000;
        let mut core = mk_core(&dir, true, true, now);
        core.handle_event(TelemetryEvent::passive("unknown_evil_event", None), now);
        assert_eq!(core.queue_len(), 0);

        let long = "x".repeat(80);
        core.handle_event(
            TelemetryEvent::passive("app_error", None)
                .prop("area", "capture")
                .prop("code", "wgc_fail")
                .prop("window_title", "Secret.xlsx")
                .prop("file_path", long)
                .prop("user_email", "a@b.com"),
            now + 1,
        );
        let q = core.state.queue.back().unwrap();
        assert_eq!(q.properties.get("area").and_then(Value::as_str), Some("capture"));
        assert!(!q.properties.contains_key("window_title"));
        assert!(!q.properties.contains_key("file_path"));
        assert!(!q.properties.contains_key("user_email"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn t11_400_413_응답시_배치를_절반_분할_재시도후_불량_조각을_폐기한다() {
        let dir = tmp_dir("t11");
        let now = 1_796_100_000;
        let mut core = mk_core(&dir, true, true, now);
        for i in 0..4 {
            core.handle_event(TelemetryEvent::passive("app_started", None).prop("autostart", i % 2 == 0), now + i);
        }
        assert_eq!(core.queue_len(), 4);

        // 1차(4건) 400 -> 분할 left(2건) 400(폐기), right(2건) 202
        let mut tr = FakeTransport::new([
            SendOutcome::BadRequestOrTooLarge(400),
            SendOutcome::BadRequestOrTooLarge(400),
            SendOutcome::Accepted { transmitted: true },
        ]);
        core.flush_once(&mut tr, now + 10, true);
        assert_eq!(core.queue_len(), 0);
        assert_eq!(tr.sent_batches.len(), 3);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn 미리보기는_재시도와_분할_뒤_성공한_전송_본문만_보관한다() {
        let dir = tmp_dir("sent-preview");
        let now = 1_796_100_000;
        let mut core = mk_core(&dir, true, false, now);
        for i in 0..4 {
            core.handle_event(
                TelemetryEvent::passive("app_started", None).prop("autostart", i % 2 == 0),
                now + i,
            );
        }
        let preview_before_flush = core.preview_ring.lock().unwrap().len();
        let mut transport = FakeTransport::new([
            SendOutcome::Retryable {
                status: Some(503),
                retry_after_secs: Some(1),
            },
            SendOutcome::BadRequestOrTooLarge(413),
            SendOutcome::BadRequestOrTooLarge(400),
            SendOutcome::Accepted { transmitted: true },
        ]);
        core.flush_once(&mut transport, now + 4, true);
        let preview_after_error = core.preview_ring.lock().unwrap().len();
        core.flush_once(&mut transport, now + 5, true);
        std::fs::remove_dir_all(dir).unwrap();

        assert_eq!(preview_before_flush, 0);
        assert_eq!(preview_after_error, 0);
        assert_eq!(transport.sent_batches.len(), 4);
        let wire = encode_checked_batch(&transport.sent_batches[3]).unwrap();
        let body: Value = serde_json::from_slice(&wire).unwrap();
        let preview = serde_json::to_value(&*core.preview_ring.lock().unwrap()).unwrap();
        assert_eq!(preview, body["batch"]);
    }

    #[test]
    fn 통계_비활성화_직후_반분할_후반부_전송을_중단한다() {
        for count in [1, 2] {
            let dir = tmp_dir("opt-out-split");
            let now = 1_796_100_000;
            let mut core = mk_core(&dir, true, false, now);
            for _ in 0..4 {
                core.handle_event(TelemetryEvent::passive("app_started", None), now);
            }
            let mut tr = FakeTransport::new([SendOutcome::BadRequestOrTooLarge(413)]);
            tr.disable_after = Some((count, core.preference.clone()));
            core.flush_once(&mut tr, now + 10, true);
            std::fs::remove_dir_all(dir).unwrap();
            assert_eq!(tr.sent_batches.len(), count);
        }
    }

    #[test]
    fn t12_429_retry_after와_5xx_오류시_클라이언트_리셋_및_지수백오프를_적용한다() {
        let dir = tmp_dir("t12");
        let now = 1_796_100_000;
        let mut core = mk_core(&dir, true, true, now);
        core.handle_event(TelemetryEvent::passive("app_started", None).prop("autostart", false), now);

        let mut tr = FakeTransport::new([
            SendOutcome::Retryable {
                status: Some(429),
                retry_after_secs: Some(45),
            },
            SendOutcome::Retryable {
                status: Some(503),
                retry_after_secs: None,
            },
            SendOutcome::Accepted { transmitted: true },
        ]);
        core.flush_once(&mut tr, now + 10, true);
        assert_eq!(tr.reset_count, 1);
        assert_eq!(core.backoff_until_unix, Some(now + 10 + 45));
        assert!(!core.should_flush(now + 54, true));

        // 503 무헤더 -> 30초 지수 백오프
        core.flush_once(&mut tr, now + 55, true);
        assert_eq!(tr.reset_count, 2);
        assert_eq!(core.backoff_until_unix, Some(now + 55 + 30));

        core.flush_once(&mut tr, now + 85, true);
        assert_eq!(core.queue_len(), 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn t13_20건_첫30초_120초_배치_전송_트리거가_정확하다() {
        let dir = tmp_dir("t13");
        let now = 1_796_100_000;
        let mut core = mk_core(&dir, true, true, now);
        core.handle_event(TelemetryEvent::activity("capture_restored", Some("capture_region")), now);
        assert!(!core.should_flush(now + 29, false));
        assert!(core.should_flush(now + 30, false));

        let mut tr = FakeTransport::new([]);
        core.flush_once(&mut tr, now + 30, false);
        assert_eq!(core.queue_len(), 0);

        core.handle_event(TelemetryEvent::passive("app_error", None).prop("area", "update").prop("code", "net"), now + 35);
        assert!(!core.should_flush(now + 149, false));
        assert!(core.should_flush(now + 150, false));

        for i in 0..19 {
            core.handle_event(TelemetryEvent::passive("app_started", None).prop("autostart", false), now + 155 + i);
        }
        assert!(core.queue_len() >= BATCH_TRIGGER_COUNT);
        assert!(core.should_flush(now + 155, false));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn t14_5초_디바운스_저장_및_재기동_복원_왕복이_동작한다() {
        let dir = tmp_dir("t14");
        let now = 1_796_100_000;
        let mut core = mk_core(&dir, true, true, now);
        core.maybe_emit_app_version_seen(now);
        core.maybe_debounce_save(now + 4);
        assert!(!dir.join(STATE_FILE_NAME).exists());
        core.maybe_debounce_save(now + 5);
        assert!(dir.join(STATE_FILE_NAME).is_file());

        let restored = mk_core(&dir, true, true, now + 10);
        assert_eq!(restored.state.last_seen_version, "1.7.0");
        assert_eq!(restored.ephemeral_id(), core.ephemeral_id());
        assert_eq!(restored.queue_len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn t15_오프라인_큐_500건_fifo_상한을_지킨다() {
        let dir = tmp_dir("t15");
        let now = 1_796_100_000;
        let mut core = mk_core(&dir, true, true, now);
        for i in 0..520u64 {
            core.handle_event(TelemetryEvent::passive("app_started", None).prop("autostart", i == 519), now + i);
        }
        assert_eq!(core.queue_len(), MAX_QUEUE_LEN);
        assert_eq!(core.state.queue.back().unwrap().properties.get("autostart").and_then(Value::as_bool), Some(true));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn t16_단일_배치_28kib_초과시_자동_분할_전송한다() {
        let dir = tmp_dir("t16");
        let now = 1_796_100_000;
        let mut core = mk_core(&dir, true, true, now);
        let long_tools: Vec<String> = (0..12).map(|i| format!("long_tool_identifier_name_{i:04}")).collect();
        for i in 0..45u64 {
            core.handle_event(
                TelemetryEvent::passive("draw_session_finished", Some("draw"))
                    .prop("tools_used", long_tools.clone())
                    .prop("shapes_used", long_tools.clone())
                    .prop("duration_bucket", "5_15m"),
                now + i,
            );
        }
        let mut tr = FakeTransport::new([]);
        core.flush_once(&mut tr, now + 50, true);
        assert!(tr.sent_batches.len() >= 2);
        for batch in &tr.sent_batches {
            let sz = serde_json::to_vec(batch).unwrap().len();
            assert!(sz <= MAX_BATCH_BYTES + 1024);
        }
        assert_eq!(core.queue_len(), 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn t17_최근_보낸_항목_미리보기는_최대_20건_상한을_지킨다() {
        let dir = tmp_dir("t17");
        let now = 1_796_100_000;
        let mut core = mk_core(&dir, true, true, now);
        for i in 0..25u64 {
            core.handle_event(TelemetryEvent::passive("app_started", None).prop("autostart", false), now + i);
        }
        core.flush_once(&mut FakeTransport::new([]), now + 25, true);
        let ring = core.preview_ring.lock().unwrap();
        assert_eq!(ring.len(), MAX_PREVIEW_ITEMS);
        assert_eq!(ring.front().unwrap().timestamp, utc_iso_from_unix(now + 5));
        assert_eq!(ring.back().unwrap().timestamp, utc_iso_from_unix(now + 24));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(not(feature = "telemetry"))]
    #[test]
    fn 전송하지_않는_빌드는_대기열을_비운_뒤에도_미리보기가_비어_있다() {
        let dir = tmp_dir("no-transport-preview");
        let now = 1_796_100_000;
        let mut core = mk_core(&dir, true, false, now);
        core.handle_event(TelemetryEvent::passive("app_started", None), now);
        assert_eq!(core.queue_len(), 1);
        core.flush_once(&mut NoopTransport::new(), now, true);
        std::fs::remove_dir_all(dir).unwrap();

        assert_eq!(core.queue_len(), 0);
        assert!(core.preview_ring.lock().unwrap().is_empty());
    }

    #[test]
    fn t18_읽기전용_폴더에서는_디스크_저장없이_메모리_전용으로_동작한다() {
        let dir = tmp_dir("t18");
        let now = 1_796_100_000;
        let mut core = mk_core(&dir, true, false, now);
        core.handle_event(TelemetryEvent::activity("capture_restored", Some("capture_region")), now);
        core.maybe_debounce_save(now + 10);
        assert!(!dir.join(STATE_FILE_NAME).exists());

        let mut tr = FakeTransport::new([]);
        core.flush_once(&mut tr, now + 10, true);
        assert_eq!(core.queue_len(), 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn 잠김_보류는_종료까지_대기열을_보존하고_명시적으로_끄면_삭제한다() {
        let dir = tmp_dir("held");
        let now = 1_796_100_000;
        let path = dir.join(STATE_FILE_NAME);
        let mut enabled = mk_core(&dir, true, true, now);
        enabled.handle_event(TelemetryEvent::passive("app_started", None), now);
        save_state_atomic(&path, &enabled.state, true);
        let before = std::fs::read(&path).unwrap();
        let mut held = core_with_mode(&dir, TelemetryMode::Held, true, now);
        held.handle_event(TelemetryEvent::passive("app_started", None), now);
        let mut transport = FakeTransport::new([]);
        held.flush_and_stop(&mut transport, now);
        assert!(transport.sent_batches.is_empty());
        assert_eq!(std::fs::read(&path).unwrap(), before);
        held.preference.lock().unwrap().select(TelemetryMode::Enabled);
        held.sync_preference(now);
        assert_eq!(held.state.queue, enabled.state.queue);
        assert_eq!(held.ephemeral_id(), enabled.ephemeral_id());
        let mut held = core_with_mode(&dir, TelemetryMode::Held, true, now);
        held.preference.lock().unwrap().select(TelemetryMode::Disabled);
        held.sync_preference(now);
        assert!(!path.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn 종료_전송_도중_통계를_끄면_대기열을_다시_저장하지_않는다() {
        let dir = tmp_dir("opt-out-flush");
        let now = 1_796_100_000;
        let mut core = mk_core(&dir, true, true, now);
        core.handle_event(TelemetryEvent::passive("app_started", None), now);
        let mut transport = FakeTransport::new([]);
        transport.disable_after = Some((1, core.preference.clone()));
        core.flush_and_stop(&mut transport, now);
        assert!(!dir.join(STATE_FILE_NAME).exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn 채널이_가득_차도_종료는_마지막_동의_이후의_이벤트만_저장한다() {
        let dir = tmp_dir("consent-shutdown");
        let (tx, rx) = mpsc::sync_channel(2);
        let (done, completion) = mpsc::channel();
        let mut preference = TelemetryPreference::new(TelemetryMode::Enabled);
        tx.try_send(TelemetryCmd::Event(TelemetryEvent::passive("app_started", None).prop("autostart", false), preference.opt_outs)).unwrap();
        preference.select(TelemetryMode::Disabled);
        preference.select(TelemetryMode::Enabled);
        tx.try_send(TelemetryCmd::Event(TelemetryEvent::passive("app_started", None).prop("autostart", true), preference.opt_outs)).unwrap();
        let cfg = WorkerConfig {
            data_dir: dir.clone(),
            writable: true,
            wizard_eligible: false,
            initial_mode: TelemetryMode::Enabled,
            app_version: "test".into(),
            channel: "win-store".into(),
            environment: "test".into(),
            endpoint: String::new(),
        };
        let offline = FakeTransport::new([SendOutcome::Retryable { status: None, retry_after_secs: None }]);
        run_worker_loop_with_shutdown(cfg, rx, Arc::default(), Arc::new(Mutex::new(preference)),
            Arc::new(Mutex::new(Some(done))), Box::new(offline));
        assert_eq!(completion.try_recv(), Ok(()));
        let saved = load_state(&dir.join(STATE_FILE_NAME), false, kst_day(unix_now_secs()));
        assert_eq!(saved.queue.len(), 2);
        assert_eq!(saved.queue[0].event, "app_alive");
        assert_eq!(saved.queue[0].properties["alive_origin"], "reset");
        assert_eq!(saved.queue[1].properties["autostart"], true);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn 종료_저장_완료_신호와_250ms_대기_상한은_독립적이다() {
        use std::cell::Cell;
        // 빠른 저장, 마감 직전 저장, 마감을 넘긴 저장을 같은 가상 시계로 검증한다.
        for save_ms in [5, 249, 400] {
            let clock = Cell::new(0);
            let worker = Cell::new(None);
            let saved = Cell::new(false);
            super::super::request_shutdown_with_budget(|| Duration::from_millis(clock.get()), |done| {
                worker.set(Some(done));
                clock.set(3);
                true
            }, |completion, budget| {
                assert_eq!(clock.get() + budget.as_millis() as u64, 250);
                assert_eq!(completion.try_recv(), Err(mpsc::TryRecvError::Empty));
                if save_ms <= 250 {
                    finish_shutdown(worker.take().unwrap(), || {
                        clock.set(save_ms);
                        assert_eq!(completion.try_recv(), Err(mpsc::TryRecvError::Empty));
                        saved.set(true);
                    });
                    assert_eq!(completion.try_recv(), Ok(()));
                } else {
                    clock.set(clock.get() + budget.as_millis() as u64);
                    assert_eq!(completion.try_recv(), Err(mpsc::TryRecvError::Empty));
                }
            });
            assert_eq!(clock.get(), save_ms.min(250));
            assert_eq!(saved.get(), save_ms <= 250);
            if let Some(done) = worker.into_inner() {
                finish_shutdown(done, || saved.set(true));
                assert!(saved.get());
            }
        }
    }

    #[test]
    fn t20_webview_이벤트_수신_규칙과_비활동_제외가_정확하다() {
        let dir = tmp_dir("t20");
        let now = 1_796_100_000;
        let mut core = mk_core(&dir, true, true, now);
        // timer_run_action completed -> non-activity; started -> activity
        let mut completed_props = Map::new();
        completed_props.insert("action".into(), Value::from("completed"));
        completed_props.insert("mode".into(), Value::from("countdown"));
        let ev_comp = crate::telemetry::webview_event("timer_run_action", completed_props).unwrap();
        assert!(!ev_comp.counts_as_activity);
        core.handle_event(ev_comp, now);
        assert_eq!(core.session_id(), None);

        let mut start_props = Map::new();
        start_props.insert("action".into(), Value::from("started"));
        start_props.insert("mode".into(), Value::from("countdown"));
        let ev_start = crate::telemetry::webview_event("timer_run_action", start_props).unwrap();
        assert!(ev_start.counts_as_activity);
        core.handle_event(ev_start, now + 1);
        assert!(core.session_id().is_some());
        assert!(crate::telemetry::webview_event("evil_custom_event", Map::new()).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn t21_비활동_이벤트만_있어도_120초_후_전송된다() {
        let dir = tmp_dir("t21");
        let now = 1_796_100_000;
        let mut core = mk_core(&dir, true, true, now);
        core.handle_event(TelemetryEvent::passive("app_started", None).prop("autostart", false), now);
        assert!(!core.should_flush(now + 119, false));
        assert!(core.should_flush(now + 120, false));

        let mut tr = FakeTransport::new([]);
        core.flush_once(&mut tr, now + 120, false);
        assert_eq!(core.queue_len(), 0);
        assert_eq!(tr.sent_batches.len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn t22_update_action은_update_channel을_분리해_공통_channel을_보존한다() {
        let dir = tmp_dir("t22");
        let now = 1_796_100_000;
        let ring = Arc::new(Mutex::new(VecDeque::new()));
        let flag = Arc::new(Mutex::new(TelemetryPreference::new(TelemetryMode::Enabled)));
        let mut core = TelemetryWorkerCore::new(
            WorkerConfig {
                data_dir: dir.clone(),
                writable: true,
                wizard_eligible: false,
                initial_mode: TelemetryMode::Enabled,
                app_version: "1.8.4".into(),
                channel: "win-nsis".into(),
                environment: "production".into(),
                endpoint: "https://telemetry.ssamuniverse.com/v1/batch".into(),
            },
            ring,
            flag,
            now,
        );
        core.handle_event(
            TelemetryEvent::passive("update_action", Some("system_ui"))
                .prop("action", "popup_shown")
                .prop("update_channel", "win-portable"),
            now,
        );
        let mut tr = FakeTransport::new([]);
        core.flush_once(&mut tr, now, true);
        let ev = &tr.sent_batches[0][0];
        assert_eq!(ev.event, "update_action");
        assert_eq!(ev.properties.get("channel").and_then(Value::as_str), Some("win-nsis"));
        assert_eq!(ev.properties.get("update_channel").and_then(Value::as_str), Some("win-portable"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn t23_종료_flush_직전_기록한_install_succeeded는_누락되지_않고_전송된다() {
        struct SharedTransport(Arc<Mutex<Vec<Vec<QueuedEvent>>>>);
        impl TelemetryTransport for SharedTransport {
            fn send_batch(&mut self, _endpoint: &str, events: &[QueuedEvent]) -> SendOutcome {
                self.0.lock().unwrap().push(events.to_vec());
                SendOutcome::Accepted { transmitted: true }
            }
            fn reset_client(&mut self) {}
        }

        let dir = tmp_dir("t23");
        let sent = Arc::new(Mutex::new(Vec::<Vec<QueuedEvent>>::new()));
        let ring = Arc::new(Mutex::new(VecDeque::new()));
        let pref = Arc::new(Mutex::new(TelemetryPreference::new(TelemetryMode::Enabled)));
        let latch = Arc::new(Mutex::new(None));
        let (tx, rx) = mpsc::sync_channel::<TelemetryCmd>(16);

        let cfg = WorkerConfig {
            data_dir: dir.clone(),
            writable: true,
            wizard_eligible: false,
            initial_mode: TelemetryMode::Enabled,
            app_version: "1.9.1".into(),
            channel: "win-nsis".into(),
            environment: "production".into(),
            endpoint: "https://telemetry.ssamuniverse.com/v1/batch".into(),
        };
        let sent_worker = sent.clone();
        let worker = std::thread::spawn(move || {
            run_worker_loop_with_shutdown(cfg, rx, ring, pref, latch, Box::new(SharedTransport(sent_worker)));
        });

        let ev = TelemetryEvent::passive("update_action", Some("system_ui"))
            .prop("action", "install_succeeded")
            .prop("update_channel", "win-nsis");
        tx.send(TelemetryCmd::Event(ev, 0)).unwrap();

        let (done_tx, done_rx) = mpsc::channel();
        tx.send(TelemetryCmd::FlushAndStop(done_tx)).unwrap();
        done_rx.recv_timeout(Duration::from_secs(5)).expect("shutdown flush must complete");
        worker.join().unwrap();

        let all_events: Vec<QueuedEvent> = sent.lock().unwrap().iter().flatten().cloned().collect();
        assert!(
            all_events.iter().any(|e| {
                e.event == "update_action"
                    && e.properties.get("action").and_then(Value::as_str) == Some("install_succeeded")
                    && e.properties.get("update_channel").and_then(Value::as_str) == Some("win-nsis")
            }),
            "expected install_succeeded in flushed events: {all_events:?}"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    fn is_uuid_v4(s: &str) -> bool {
        let b = s.as_bytes();
        s.len() == 36
            && [8, 13, 18, 23].iter().all(|&i| b[i] == b'-')
            && b[14] == b'4'
            && matches!(b[19], b'8' | b'9' | b'a' | b'b')
            && s.chars().filter(|c| *c != '-').all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    }

    #[test]
    fn t24_응답을_못_받아_다시_보내도_이벤트마다_같은_uuid를_싣는다() {
        let dir = tmp_dir("t24");
        let now = 1_796_100_000;
        let mut core = mk_core(&dir, true, false, now);
        for i in 0..3 {
            core.handle_event(TelemetryEvent::passive("app_error", None).prop("area", "record").prop("code", "finalize_failed"), now + i);
        }
        // 수집 서버가 업스트림 시간 초과로 503을 돌려주는 상황(PostHog에는 이미 저장됐을 수 있음).
        let mut tr = FakeTransport::new([
            SendOutcome::Retryable { status: Some(503), retry_after_secs: Some(120) },
            SendOutcome::Accepted { transmitted: true },
        ]);
        core.flush_once(&mut tr, now + 10, true);
        core.flush_once(&mut tr, now + 10 + 121, true);
        std::fs::remove_dir_all(dir).unwrap();

        assert_eq!(tr.sent_batches.len(), 2, "첫 전송 실패 뒤 한 번 더 보내야 한다");
        let first: Vec<String> = tr.sent_batches[0].iter().map(|e| e.uuid.clone()).collect();
        let second: Vec<String> = tr.sent_batches[1].iter().map(|e| e.uuid.clone()).collect();
        assert!(first.len() >= 3);
        assert_eq!(first, second, "재전송 묶음은 같은 uuid를 실어야 PostHog가 한 건으로 합친다");
        assert!(first.iter().all(|u| is_uuid_v4(u)), "uuid 형식: {first:?}");
        let unique: HashSet<&String> = first.iter().collect();
        assert_eq!(unique.len(), first.len(), "이벤트마다 uuid가 달라야 한다");

        let wire = encode_checked_batch(&tr.sent_batches[1]).unwrap();
        let body: Value = serde_json::from_slice(&wire).unwrap();
        assert_eq!(body["batch"][0]["uuid"].as_str(), Some(first[0].as_str()), "전송 본문에 uuid가 실려야 한다");
    }
}
