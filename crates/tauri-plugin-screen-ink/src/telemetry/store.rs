use super::history::{History, Origin};
use super::schema::TELEMETRY_SCHEMA_VERSION;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::VecDeque;
use std::fs;
use std::path::Path;

pub const STATE_FILE_NAME: &str = "telemetry-state.json";
pub const MAX_QUEUE_LEN: usize = 500;
const KST_OFFSET_SECS: u64 = 9 * 3600;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct QueuedEvent {
    /// 이벤트마다 큐에 넣을 때 한 번 뽑는 무작위 UUID(v4). 수집 서버가 업스트림 응답 전에 끊겨
    /// 이미 저장된 묶음을 다시 보내도 PostHog가 같은 uuid를 한 건으로 합치게 하는 중복 제거 키라
    /// 재전송 사이에 바뀌면 안 된다. 날짜·이벤트 사이를 잇지 않는 값이다.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub uuid: String,
    pub event: String,
    pub distinct_id: String,
    pub timestamp: String,
    pub properties: Map<String, Value>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TelemetryDiskState {
    pub schema_version: u8,
    pub ephemeral_date_kst: String,
    pub ephemeral_id: String,
    pub last_seen_version: String,
    pub last_active_date_kst: String,
    #[serde(flatten)]
    pub history: History,
    pub last_alive_date_kst: String,
    pub failure_start_kst: Option<i64>,
    #[serde(default)]
    pub dropped_bulk: u64,
    #[serde(default)]
    pub dropped_essential: u64,
    pub queue: VecDeque<QueuedEvent>,
}

impl TelemetryDiskState {
    /// Include the arriving event among the candidates so a full queue of
    /// daily signals can reject a new tool event without losing a signal.
    pub fn discard_lowest_priority(&mut self) {
        let bulk = self.queue.iter().position(|e| {
            !matches!(
                e.event.as_str(),
                "app_active"
                    | "app_alive"
                    | "app_started"
                    | "session_started"
                    | "app_version_seen"
                    | "app_error"
                    | "update_action"
                    | "onboarding_decision"
                    | "queue_dropped"
                    | "telemetry_gap"
            )
        });
        if let Some(index) = bulk {
            self.queue.remove(index);
            self.dropped_bulk = self.dropped_bulk.saturating_add(1);
        } else if self.queue.pop_front().is_some() {
            self.dropped_essential = self.dropped_essential.saturating_add(1);
        }
    }

    pub fn new(origin: Origin, day: i64) -> Self {
        Self {
            schema_version: TELEMETRY_SCHEMA_VERSION,
            ephemeral_date_kst: String::new(),
            ephemeral_id: String::new(),
            last_seen_version: String::new(),
            last_active_date_kst: String::new(),
            last_alive_date_kst: String::new(),
            history: History::new(origin, day),
            failure_start_kst: None,
            dropped_bulk: 0,
            dropped_essential: 0,
            queue: VecDeque::new(),
        }
    }
}

pub fn kst_day(unix_secs: u64) -> i64 {
    (unix_secs.saturating_add(KST_OFFSET_SECS) / 86_400) as i64
}

pub fn midnight_delay(unix_secs: u64, jitter: u64) -> u64 {
    86_400 - unix_secs.saturating_add(KST_OFFSET_SECS) % 86_400 + jitter
}

/// Julian-day-number 기반 순수 정수 달력 변환(Howard Hinnant civil-from-days).
fn ymd_from_days(days_since_epoch: i64) -> (i32, u8, u8) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year as i32, m as u8, d as u8)
}

pub fn kst_date_from_unix(unix_secs: u64) -> String {
    let days = kst_day(unix_secs);
    let (y, m, d) = ymd_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn utc_iso_from_unix(unix_secs: u64) -> String {
    let days = (unix_secs / 86_400) as i64;
    let rem = unix_secs % 86_400;
    let (y, m, d) = ymd_from_days(days);
    let hh = rem / 3600;
    let mm = (rem % 3600) / 60;
    let ss = rem % 60;
    format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z")
}

pub fn utc_minute_bucket(unix_secs: u64) -> u64 {
    unix_secs / 60
}

pub fn random_bytes_16() -> [u8; 16] {
    let mut buf = [0u8; 16];
    #[cfg(feature = "telemetry")]
    if getrandom::fill(&mut buf).is_ok() {
        return buf;
    }
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let s1 = RandomState::new().build_hasher().finish().to_le_bytes();
    let s2 = RandomState::new().build_hasher().finish().to_le_bytes();
    buf[..8].copy_from_slice(&s1);
    buf[8..].copy_from_slice(&s2);
    buf
}

fn hex_16(bytes: &[u8; 16]) -> String {
    let mut s = String::with_capacity(32);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut s, "{b:02x}");
    }
    s
}

pub fn generate_ephemeral_id(kst_date: &str) -> String {
    let bytes = random_bytes_16();
    format!("eph-{kst_date}-{}", hex_16(&bytes))
}

pub fn generate_session_id() -> String {
    generate_uuid_v4()
}

/// 이벤트 중복 제거 키(`QueuedEvent::uuid`)용 무작위 UUID.
pub fn generate_event_uuid() -> String {
    generate_uuid_v4()
}

fn generate_uuid_v4() -> String {
    let mut b = random_bytes_16();
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]
    )
}

pub fn load_state(path: &Path, wizard_eligible: bool, day: i64) -> TelemetryDiskState {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && wizard_eligible => {
            return TelemetryDiskState::new(Origin::Fresh, day);
        }
        Err(_) => return TelemetryDiskState::new(Origin::Reset, day),
    };
    let parse = || -> Option<TelemetryDiskState> {
        let mut raw: Map<String, Value> = serde_json::from_slice(&bytes).ok()?;
        match raw.get("schemaVersion")?.as_u64()? {
            1 => {
                let history = serde_json::to_value(History::new(Origin::Upgrade, day)).ok()?;
                raw.extend(history.as_object()?.clone());
                raw.insert("schemaVersion".into(), TELEMETRY_SCHEMA_VERSION.into());
                raw.insert("lastAliveDateKst".into(), "".into());
            }
            v if v == u64::from(TELEMETRY_SCHEMA_VERSION) => {}
            _ => return None,
        }
        serde_json::from_value::<TelemetryDiskState>(Value::Object(raw))
            .ok()
            .filter(|state| state.history.is_consistent())
    };
    let mut state = parse().unwrap_or_else(|| TelemetryDiskState::new(Origin::Reset, day));
    while state.queue.len() > MAX_QUEUE_LEN {
        state.discard_lowest_priority();
    }
    // uuid 도입 전 판이 남긴 큐 항목에도 키를 채운다. 다음 저장부터는 이 값으로 다시 보낸다.
    for item in state.queue.iter_mut() {
        if item.uuid.is_empty() {
            item.uuid = generate_event_uuid();
        }
    }
    state
}

pub fn save_state_atomic(path: &Path, state: &TelemetryDiskState, writable: bool) {
    if !writable {
        return;
    }
    let Ok(bytes) = serde_json::to_vec(state) else {
        return;
    };
    if let Err(e) = ink_store::write_bytes_atomic(path, &bytes) {
        log::warn!("telemetry state save failed: {e}");
    }
}

pub fn delete_state_file(path: &Path) {
    let _ = fs::remove_file(path);
    let _ = fs::remove_file(path.with_extension("json.tmp"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_missing_state_on_a_first_install_starts_a_fresh_history() {
        use super::super::history::Stream;
        let dir = std::env::temp_dir().join(generate_session_id());
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join(STATE_FILE_NAME);
        for (eligible, expected) in [(true, "fresh"), (false, "reset")] {
            let mut state = load_state(&path, eligible, 500);
            assert_eq!(
                state.history.record(Stream::Active, 500).unwrap()["history_origin"],
                expected
            );
        }
        std::fs::write(&path, b"{").unwrap();
        let mut state = load_state(&path, true, 500);
        let props = state.history.record(Stream::Active, 500).unwrap();
        assert_eq!(props["history_origin"], "reset");
        assert_eq!(props["install_age_bucket"], "unknown");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn uuid_없는_옛_큐_항목은_읽을_때_채우고_다시_읽어도_같은_값을_쓴다() {
        let dir =
            std::env::temp_dir().join(format!("shookshok-tel-store-{}", generate_session_id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(STATE_FILE_NAME);
        let legacy = r#"{"schemaVersion":1,"ephemeralDateKst":"2026-12-09","ephemeralId":"eph-2026-12-09-00","lastSeenVersion":"2.0.5","lastActiveDateKst":"2026-12-09","queue":[{"event":"app_started","distinct_id":"eph-2026-12-09-00","timestamp":"2026-12-09T00:00:00Z","properties":{}},{"event":"app_active","distinct_id":"eph-2026-12-09-00","timestamp":"2026-12-09T00:00:01Z","properties":{}}]}"#;
        fs::write(&path, legacy).unwrap();

        let first = load_state(&path, true, 1000);
        assert_eq!(first.schema_version, 2);
        let mut migrated = first.history.clone();
        let summary = migrated
            .record(super::super::history::Stream::Active, 1001)
            .unwrap();
        assert_eq!(summary["history_origin"], "upgrade");
        assert_eq!(summary["history_days"], 2);
        assert_eq!(summary["install_age_bucket"], "unknown");
        assert_eq!(first.queue.len(), 2);
        assert!(first.queue.iter().all(|e| e.uuid.len() == 36));
        assert_ne!(first.queue[0].uuid, first.queue[1].uuid);

        save_state_atomic(&path, &first, true);
        let second = load_state(&path, false, 1001);
        let _ = fs::remove_dir_all(&dir);
        let a: Vec<&str> = first.queue.iter().map(|e| e.uuid.as_str()).collect();
        let b: Vec<&str> = second.queue.iter().map(|e| e.uuid.as_str()).collect();
        assert_eq!(a, b, "저장 뒤 다시 읽어도 같은 uuid로 보내야 한다");
    }
}
