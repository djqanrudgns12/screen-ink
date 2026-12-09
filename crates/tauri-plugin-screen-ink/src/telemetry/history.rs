//! Daily summaries computed on the device. Only the properties returned by
//! `record` go on the wire. Day numbers count calendar days in Korea.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    Fresh,
    Upgrade,
    Reset,
}

impl Origin {
    fn label(self) -> &'static str {
        match self {
            Self::Fresh => "fresh",
            Self::Upgrade => "upgrade",
            Self::Reset => "reset",
        }
    }
}

#[derive(Clone, Copy)]
pub enum Stream {
    Active,
    Alive,
}

// Fixed-width hex keeps all 128 bits on disk, including in JSON readers that
// represent numbers as doubles.
mod hex_bits {
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(bits: &u128, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format!("{bits:032x}"))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<u128, D::Error> {
        let text = String::deserialize(d)?;
        u128::from_str_radix(&text, 16).map_err(serde::de::Error::custom)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct History {
    active_history_start_kst: i64,
    active_last_kst: Option<i64>,
    #[serde(with = "hex_bits")]
    active_bits: u128,
    alive_history_start_kst: i64,
    alive_last_kst: Option<i64>,
    #[serde(with = "hex_bits")]
    alive_bits: u128,
    history_origin: Origin,
    install_kst: Option<i64>,
}

impl History {
    pub fn new(origin: Origin, day: i64) -> Self {
        Self {
            active_history_start_kst: day,
            active_last_kst: None,
            active_bits: 0,
            alive_history_start_kst: day,
            alive_last_kst: None,
            alive_bits: 0,
            history_origin: origin,
            install_kst: (origin == Origin::Fresh).then_some(day),
        }
    }

    pub fn is_consistent(&self) -> bool {
        let valid_bits = |last: Option<i64>, bits: u128| match last {
            None => bits == 0,
            Some(day) => day >= 0 && bits & 1 == 1,
        };
        self.active_history_start_kst >= 0
            && self.active_history_start_kst == self.alive_history_start_kst
            && self.install_kst
                == (self.history_origin == Origin::Fresh).then_some(self.active_history_start_kst)
            && valid_bits(self.active_last_kst, self.active_bits)
            && valid_bits(self.alive_last_kst, self.alive_bits)
    }

    pub fn record(&mut self, stream: Stream, day: i64) -> Option<Map<String, Value>> {
        let (start, last, bits) = match stream {
            Stream::Active => (
                self.active_history_start_kst,
                &mut self.active_last_kst,
                &mut self.active_bits,
            ),
            Stream::Alive => (
                self.alive_history_start_kst,
                &mut self.alive_last_kst,
                &mut self.alive_bits,
            ),
        };
        let delta = last.map(|previous| day.saturating_sub(previous));
        let (gap, window) = match delta {
            Some(0) => return None,
            Some(n) if n < 0 => {
                let earlier = bits
                    .checked_shr(n.unsigned_abs().min(128) as u32)
                    .unwrap_or(0);
                (-1, earlier | 1)
            }
            _ => {
                let n = delta.unwrap_or(0);
                *bits = bits.checked_shl(n.min(128) as u32).unwrap_or(0) | 1;
                *last = Some(day);
                (n.min(91), *bits)
            }
        };
        let mut props = Map::new();
        let (gap_key, origin_key, days_key) = match stream {
            Stream::Active => ("prev_active_gap", "history_origin", "active_days_28"),
            Stream::Alive => ("prev_alive_gap", "alive_origin", "alive_days_28"),
        };
        props.insert(gap_key.into(), gap.into());
        if gap == 0 {
            props.insert(origin_key.into(), self.history_origin.label().into());
        }
        props.insert(
            "history_days".into(),
            day.saturating_sub(start)
                .saturating_add(1)
                .clamp(1, 28)
                .into(),
        );
        props.insert(
            days_key.into(),
            (window & ((1 << 28) - 1)).count_ones().into(),
        );
        if let Stream::Active = stream {
            let age = self.install_kst.map(|install| day.saturating_sub(install));
            let bucket = match age {
                Some(0) => "d0",
                Some(1) => "d1",
                Some(2..=6) => "d2_6",
                Some(7..=13) => "d7_13",
                Some(14..=29) => "d14_29",
                Some(30..=89) => "d30_89",
                Some(90..) => "d90p",
                _ => "unknown",
            };
            let milestone = age
                .filter(|n| matches!(n, 1 | 2 | 3 | 7 | 14 | 30 | 60 | 90))
                .unwrap_or(0);
            props.insert("active_days_7".into(), (window & 127).count_ones().into());
            props.insert("install_age_bucket".into(), bucket.into());
            props.insert("age_milestone".into(), milestone.into());
        }
        Some(props)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installation_milestones_use_exact_days_and_history_round_trips_all_bits() {
        let mut history = History::new(Origin::Fresh, 0);
        for day in 0..=127 {
            let props = history.record(Stream::Active, day).unwrap();
            let expected = [1, 2, 3, 7, 14, 30, 60, 90].contains(&day);
            assert_eq!(props["age_milestone"], if expected { day } else { 0 });
            assert_eq!(props["active_days_28"], (day + 1).min(28));
        }
        assert_eq!(history.active_bits, u128::MAX);
        let saved = serde_json::to_vec(&history).unwrap();
        let mut loaded: History = serde_json::from_slice(&saved).unwrap();
        assert_eq!(loaded.active_bits, u128::MAX);
        let props = loaded.record(Stream::Active, 255).unwrap();
        assert_eq!(props["active_days_28"], 1);
        assert_eq!(loaded.active_bits, 1);
    }

    #[test]
    fn daily_transitions_preserve_the_high_water_mark() {
        let mut history = History::new(Origin::Fresh, 1000);
        for (offset, gap, days7, days28, age, milestone) in [
            (0, 0, 1, 1, "d0", 0),
            (1, 1, 2, 2, "d1", 1),
            (91, 90, 1, 1, "d90p", 0),
            (182, 91, 1, 1, "d90p", 0),
            (382, 91, 1, 1, "d90p", 0),
            (381, -1, 1, 1, "d90p", 0),
            (383, 1, 2, 2, "d90p", 0),
        ] {
            let before = history.active_bits;
            let props = history.record(Stream::Active, 1000 + offset).unwrap();
            assert_eq!(props["prev_active_gap"], gap);
            assert_eq!(props["active_days_7"], days7);
            assert_eq!(props["active_days_28"], days28);
            assert_eq!(props["history_days"], (offset + 1).min(28));
            assert_eq!(props["install_age_bucket"], age);
            assert_eq!(props["age_milestone"], milestone);
            assert_eq!(
                props.get("history_origin").and_then(Value::as_str),
                (gap == 0).then_some("fresh")
            );
            if gap < 0 {
                assert_eq!(history.active_bits, before);
                assert_eq!(history.active_last_kst, Some(1382));
            } else {
                assert!(history.record(Stream::Active, 1000 + offset).is_none());
            }
        }
        assert_eq!(
            history.record(Stream::Alive, 1383).unwrap()["prev_alive_gap"],
            0
        );
    }
}
