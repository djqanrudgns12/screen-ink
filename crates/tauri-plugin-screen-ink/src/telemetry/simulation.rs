//! Compare anonymous daily signals against the known device histories.
use super::history::{History, Origin, Stream};
use super::store::{kst_day, utc_iso_from_unix};
use serde_json::{json, Value};
use std::fmt::Write as _;
use std::path::Path;

const DAYS: usize = 120;
const START: u64 = 1_767_225_600; // 2026-01-01 00:00 UTC, Thursday in Korea.
const FIXTURE: &str = "../../packages/ink-ui/src/lib/models/__fixtures__/telemetry-v2-sim.json";

fn next(seed: &mut u32) -> u32 {
    *seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
    *seed >> 8
}

struct Sample {
    // Device identities exist only in the truth table. The events have no cross-day key.
    visits: Vec<Vec<[bool; 2]>>,
    events: Vec<Vec<Value>>,
}

fn simulate(devices: usize) -> Sample {
    let mut visits = Vec::new();
    let mut events = vec![Vec::new(); DAYS];
    for device in 0..devices {
        let mut seed = (device as u32 + 13).wrapping_mul(0x9e3779b9);
        let install = (next(&mut seed) % 21) as usize;
        let origin = match device % 5 {
            0 => Origin::Upgrade,
            1 => Origin::Reset,
            _ => Origin::Fresh,
        };
        let mut history = History::new(origin, kst_day(START) + install as i64);
        let mut device_days = vec![[false; 2]; DAYS];
        for day in install..DAYS {
            let roll = next(&mut seed) % 100;
            let active = day == install || roll < 2 + (device % 12) as u32;
            let alive = active || roll >= 89;
            device_days[day] = [active, alive];
            for (signal, stream, name) in [
                (active, Stream::Active, "app_active"),
                (alive, Stream::Alive, "app_alive"),
            ] {
                if signal {
                    let now = START + day as u64 * 86_400;
                    let mut props = history.record(stream, kst_day(now)).unwrap();
                    props.insert(
                        "schema_version".into(),
                        super::schema::TELEMETRY_SCHEMA_VERSION.into(),
                    );
                    props.insert("environment".into(), "test".into());
                    events[day].push(json!({"event": name, "timestamp": utc_iso_from_unix(now), "properties": props}));
                }
            }
        }
        visits.push(device_days);
    }
    Sample { visits, events }
}

fn check_windows(sample: &Sample) -> Vec<Value> {
    let mut expected = Vec::new();
    for end in 0..DAYS {
        let date = utc_iso_from_unix(START + end as u64 * 86_400);
        let mut row = json!({"date": &date[..10]});
        for (i, name, gap_key) in [
            (0, "app_active", "prev_active_gap"),
            (1, "app_alive", "prev_alive_gap"),
        ] {
            let month_start = match end {
                0..=30 => 0,
                31..=58 => 31,
                59..=89 => 59,
                _ => 90,
            };
            for (key, start) in [
                ("7", (end + 1).saturating_sub(7)),
                ("28", (end + 1).saturating_sub(28)),
                ("30", (end + 1).saturating_sub(30)),
                ("90", (end + 1).saturating_sub(90)),
                ("week", end.saturating_sub((end + 3) % 7)),
                ("month", month_start),
            ] {
                let truth = sample
                    .visits
                    .iter()
                    .filter(|v| v[start..=end].iter().any(|day| day[i]))
                    .count();
                let counted: usize = sample.events[start..=end]
                    .iter()
                    .enumerate()
                    .map(|(offset, events)| {
                        events
                            .iter()
                            .filter(|ev| {
                                if ev["event"] != name {
                                    return false;
                                }
                                let gap = ev["properties"][gap_key].as_i64().unwrap();
                                gap == 0 || gap > offset as i64
                            })
                            .count()
                    })
                    .sum();
                assert_eq!(counted, truth, "{name} {key} ending on {date}");
                row[name][key] = truth.into();
            }
        }
        expected.push(row);
    }
    expected
}

#[test]
fn anonymous_windows_match_device_histories() {
    check_windows(&simulate(200));
}

#[test]
fn shared_fixture_matches_device_histories() {
    let sample = simulate(40);
    let expected = check_windows(&sample);
    let events: Vec<_> = sample.events.into_iter().flatten().collect();
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE);
    let fixture = json!({"start": "2026-01-01", "days": DAYS, "devices": 40, "events": events, "expected": expected});
    if std::env::var("WRITE_TELEMETRY_FIXTURE").as_deref() == Ok("1") {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut text =
            format!("{{\n  \"start\": \"2026-01-01\", \"days\": {DAYS}, \"devices\": 40");
        for key in ["events", "expected"] {
            write!(text, ",\n  \"{key}\": [\n").unwrap();
            let rows = fixture[key].as_array().unwrap();
            for (i, row) in rows.iter().enumerate() {
                writeln!(
                    text,
                    "    {row}{}",
                    if i + 1 == rows.len() { "" } else { "," }
                )
                .unwrap();
            }
            text.push_str("  ]");
        }
        text.push_str("\n}\n");
        std::fs::write(&path, text).unwrap();
    }
    let saved: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(saved, fixture);
}
