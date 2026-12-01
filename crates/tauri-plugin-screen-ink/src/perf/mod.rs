//! `perf-trace` 성능 계측 모듈(P0-2·P0-3·P0-4·IPC).
//!
//! `perf-trace` 기능이 꺼진 일반 빌드에서는 `lib.rs`에서 모듈 자체가 제외되어 0바이트·0비용이다.

#![cfg_attr(not(feature = "perf-trace"), allow(dead_code))]

pub(crate) mod ipc;
pub(crate) mod lock;
pub(crate) mod watchdog;
pub(crate) mod zoom;

/// 히스토그램 버킷 상한(µs).
const BUCKET_BOUNDS_US: [u64; 32] = [
    100,
    200,
    300,
    500,
    750,
    1_000,
    1_500,
    2_000,
    3_000,
    4_000,
    5_000,
    6_000,
    8_000,
    10_000,
    12_000,
    16_000,
    20_000,
    25_000,
    32_000,
    40_000,
    50_000,
    64_000,
    80_000,
    100_000,
    150_000,
    200_000,
    300_000,
    500_000,
    1_000_000,
    2_000_000,
    5_000_000,
    u64::MAX,
];

/// 고정 버킷 지연 시간 히스토그램(µs 단위 기록).
#[derive(Clone, Debug, Default)]
pub(crate) struct LatencyHist {
    bins: [u64; 32],
    count: u64,
    sum_us: u64,
    max_us: u64,
}

impl LatencyHist {
    pub(crate) fn record_us(&mut self, us: u64) {
        self.count = self.count.saturating_add(1);
        self.sum_us = self.sum_us.saturating_add(us);
        self.max_us = self.max_us.max(us);
        for (idx, &bound) in BUCKET_BOUNDS_US.iter().enumerate() {
            if us <= bound {
                self.bins[idx] = self.bins[idx].saturating_add(1);
                break;
            }
        }
    }

    pub(crate) fn count(&self) -> u64 {
        self.count
    }

    pub(crate) fn sum_us(&self) -> u64 {
        self.sum_us
    }

    pub(crate) fn max_us(&self) -> u64 {
        self.max_us
    }

    pub(crate) fn percentile_us(&self, pct: f64) -> u64 {
        if self.count == 0 {
            return 0;
        }
        let target = ((self.count as f64) * pct).ceil().clamp(1.0, self.count as f64) as u64;
        let mut acc = 0u64;
        for (idx, &n) in self.bins.iter().enumerate() {
            acc = acc.saturating_add(n);
            if acc >= target {
                return BUCKET_BOUNDS_US[idx].min(self.max_us);
            }
        }
        self.max_us
    }

    pub(crate) fn p50_ms(&self) -> f64 {
        self.percentile_us(0.50) as f64 / 1000.0
    }

    pub(crate) fn p95_ms(&self) -> f64 {
        self.percentile_us(0.95) as f64 / 1000.0
    }

    pub(crate) fn max_ms(&self) -> f64 {
        self.max_us as f64 / 1000.0
    }

    pub(crate) fn sum_ms(&self) -> f64 {
        self.sum_us as f64 / 1000.0
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }
}

/// 호출 위치에서 로컬 사용자 경로를 제거해 `crates/...:line` 또는 `파일:line`으로 만든다.
pub(crate) fn format_location(loc: &std::panic::Location<'_>) -> String {
    let normalized = loc.file().replace('\\', "/");
    let rel = if let Some(idx) = normalized.find("crates/") {
        &normalized[idx..]
    } else if let Some(idx) = normalized.find("src/") {
        &normalized[idx..]
    } else if let Some(idx) = normalized.rfind('/') {
        &normalized[idx + 1..]
    } else {
        normalized.as_str()
    };
    format!("{rel}:{}", loc.line())
}

/// 감시견 및 10초 주기 요약 스레드를 시작한다.
#[cfg(feature = "perf-trace")]
pub(crate) fn start<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    watchdog::start(app.clone());
}

/// 모든 계측 항목의 10초 요약 로그를 `perf:` 접두어 한 줄씩 출력한다.
pub(crate) fn flush_all_summaries() {
    lock::flush_summary_log();
    watchdog::flush_summary_log();
    ipc::flush_summary_log();
    zoom::flush_summary_log();
}

/// QA 하네스 `stats` 응답용 누적 요약 JSON을 만든다.
#[cfg(any(feature = "qa-harness", test))]
pub(crate) fn stats_json() -> serde_json::Value {
    serde_json::json!({
        "lock": lock::summary_json(),
        "watchdog": watchdog::summary_json(),
        "ipc": ipc::summary_json(),
        "zoom": zoom::summary_json(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 히스토그램은_경계값과_p95를_정확히_계산한다() {
        let mut h = LatencyHist::default();
        assert_eq!(h.count(), 0);
        assert_eq!(h.percentile_us(0.95), 0);

        // 단일 샘플
        let mut single = LatencyHist::default();
        single.record_us(1_250);
        assert_eq!(single.count(), 1);
        assert_eq!(single.sum_us(), 1_250);
        assert_eq!(single.max_us(), 1_250);
        assert_eq!(single.percentile_us(0.50), 1_250);
        assert_eq!(single.percentile_us(0.95), 1_250);

        // 95/5 경계: 95개는 500 us 이하, 5개는 20_000 us
        for _ in 0..95 {
            h.record_us(450);
        }
        for _ in 0..5 {
            h.record_us(19_500);
        }
        assert_eq!(h.count(), 100);
        assert_eq!(h.percentile_us(0.95), 500);

        // 94/6 경계: 94개는 500 us 이하, 6개는 20_000 us → 95번째 표본이 20_000 버킷
        let mut h2 = LatencyHist::default();
        for _ in 0..94 {
            h2.record_us(450);
        }
        for _ in 0..6 {
            h2.record_us(19_500);
        }
        assert_eq!(h2.percentile_us(0.95), 19_500);

        // 5초 초과(u64::MAX 버킷) 시 u64::MAX 대신 실제 max_us를 돌려준다
        let mut over = LatencyHist::default();
        over.record_us(7_500_000);
        assert_eq!(over.percentile_us(0.95), 7_500_000);
        assert!((over.max_ms() - 7500.0).abs() < 1e-6);

        over.reset();
        assert_eq!(over.count(), 0);
    }

    #[test]
    fn 위치_포맷은_홈_경로_없이_상대_경로만_남긴다() {
        let loc = std::panic::Location::caller();
        let formatted = format_location(loc);
        assert!(formatted.starts_with("crates/tauri-plugin-screen-ink/src/perf/mod.rs:"), "{formatted}");
        assert!(!formatted.contains("/Users/"));
        assert!(!formatted.contains("bodyking"));
    }
}
