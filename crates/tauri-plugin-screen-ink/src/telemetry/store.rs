use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::VecDeque;
use std::fs;
use std::io::Write;
use std::path::Path;

pub const STATE_FILE_NAME: &str = "telemetry-state.json";
pub const MAX_QUEUE_LEN: usize = 500;
const KST_OFFSET_SECS: u64 = 9 * 3600;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct QueuedEvent {
    pub event: String,
    pub distinct_id: String,
    pub timestamp: String,
    pub properties: Map<String, Value>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TelemetryDiskState {
    pub schema_version: u8,
    pub ephemeral_date_kst: String,
    pub ephemeral_id: String,
    pub last_seen_version: String,
    pub last_active_date_kst: String,
    pub queue: VecDeque<QueuedEvent>,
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
    let kst_secs = unix_secs.saturating_add(KST_OFFSET_SECS);
    let days = (kst_secs / 86_400) as i64;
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
    let mut b = random_bytes_16();
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]
    )
}

pub fn load_state(path: &Path) -> TelemetryDiskState {
    let Ok(bytes) = fs::read(path) else {
        return TelemetryDiskState {
            schema_version: 1,
            ..Default::default()
        };
    };
    let Ok(mut state) = serde_json::from_slice::<TelemetryDiskState>(&bytes) else {
        return TelemetryDiskState {
            schema_version: 1,
            ..Default::default()
        };
    };
    while state.queue.len() > MAX_QUEUE_LEN {
        state.queue.pop_front();
    }
    state
}

pub fn save_state_atomic(path: &Path, state: &TelemetryDiskState, writable: bool) {
    if !writable {
        return;
    }
    if let Some(parent) = path.parent() {
        if fs::create_dir_all(parent).is_err() {
            return;
        }
    }
    let Ok(bytes) = serde_json::to_vec(state) else {
        return;
    };
    let tmp = path.with_extension("json.tmp");
    if let Ok(mut f) = fs::File::create(&tmp) {
        if f.write_all(&bytes).is_ok() && f.sync_all().is_ok() {
            drop(f);
            let _ = fs::rename(&tmp, path);
            return;
        }
    }
    let _ = fs::remove_file(&tmp);
}

pub fn delete_state_file(path: &Path) {
    let _ = fs::remove_file(path);
    let _ = fs::remove_file(path.with_extension("json.tmp"));
}
