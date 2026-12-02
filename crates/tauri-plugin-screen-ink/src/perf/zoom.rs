//! P0-4: 확대 HUD 페이로드 발신 시각(`perfT`) 부여 및 발신 간격 계측.

use super::LatencyHist;
use ink_app::LiveZoomState;
use std::sync::{Mutex, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// 벽시계 epoch ms(소수 포함). WebView `performance.timeOrigin + performance.now()`와 비교한다.
pub(crate) fn now_epoch_ms() -> f64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => (d.as_secs() as f64) * 1000.0 + f64::from(d.subsec_nanos()) / 1_000_000.0,
        Err(_) => 0.0,
    }
}

/// 기존 `LiveZoomState` 필드를 평탄화 유지하면서 `perfT`만 덧붙이는 발신 래퍼.
#[derive(serde::Serialize)]
pub(crate) struct ZoomPerfPayload<'a> {
    #[serde(flatten)]
    pub(crate) state: &'a LiveZoomState,
    #[serde(rename = "perfT")]
    pub(crate) perf_t: f64,
}

#[derive(Default)]
struct ZoomPerfInner {
    emits: u64,
    ends: u64,
    window_emits: u64,
    window_ends: u64,
    last_session: Option<u64>,
    last_emit_at: Option<Instant>,
    cumulative_interval: LatencyHist,
    window_interval: LatencyHist,
}

static STATE: OnceLock<Mutex<ZoomPerfInner>> = OnceLock::new();

fn state() -> &'static Mutex<ZoomPerfInner> {
    STATE.get_or_init(|| Mutex::new(ZoomPerfInner::default()))
}

pub(crate) fn wrap_and_record(zoom: &LiveZoomState) -> ZoomPerfPayload<'_> {
    let now = Instant::now();
    {
        let mut g = state().lock().unwrap_or_else(|e| e.into_inner());
        g.emits = g.emits.saturating_add(1);
        g.window_emits = g.window_emits.saturating_add(1);
        if g.last_session == Some(zoom.session) {
            if let Some(prev) = g.last_emit_at {
                let us = now.saturating_duration_since(prev).as_micros().min(u128::from(u64::MAX)) as u64;
                g.cumulative_interval.record_us(us);
                g.window_interval.record_us(us);
            }
        }
        g.last_session = Some(zoom.session);
        g.last_emit_at = Some(now);
    }
    ZoomPerfPayload { state: zoom, perf_t: now_epoch_ms() }
}

pub(crate) fn record_end() {
    let mut g = state().lock().unwrap_or_else(|e| e.into_inner());
    g.ends = g.ends.saturating_add(1);
    g.window_ends = g.window_ends.saturating_add(1);
    g.last_session = None;
    g.last_emit_at = None;
}

pub(crate) fn flush_summary_log() {
    let (emits, ends, p50, p95, max) = {
        let mut g = state().lock().unwrap_or_else(|e| e.into_inner());
        if g.window_emits == 0 && g.window_ends == 0 {
            return;
        }
        let res = (
            g.window_emits,
            g.window_ends,
            g.window_interval.p50_ms(),
            g.window_interval.p95_ms(),
            g.window_interval.max_ms(),
        );
        g.window_emits = 0;
        g.window_ends = 0;
        g.window_interval.reset();
        res
    };
    log::info!(
        "perf: zoom n={emits} ends={ends} interval_p50_ms={p50:.2} interval_p95_ms={p95:.2} interval_max_ms={max:.2}"
    );
}

#[cfg(any(feature = "qa-harness", test))]
pub(crate) fn summary_json() -> serde_json::Value {
    let g = state().lock().unwrap_or_else(|e| e.into_inner());
    serde_json::json!({
        "emits": g.emits,
        "ends": g.ends,
        "intervalP50Ms": g.cumulative_interval.p50_ms(),
        "intervalP95Ms": g.cumulative_interval.p95_ms(),
        "intervalMaxMs": g.cumulative_interval.max_ms(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ink_domain::geometry::LogicalPoint;
    use ink_domain::zoom::NormRect;

    #[test]
    fn 확대_페이로드_래퍼는_기존_필드를_유지하고_perf_t를_추가한다() {
        let st = LiveZoomState {
            session: 7,
            monitor_id: 1,
            monitor_label: "모니터 1".into(),
            scale: 2.0,
            scale_label: "×2.0".into(),
            viewport: NormRect { x: 0.1, y: 0.2, w: 0.5, h: 0.5 },
            cursor_css: Some(LogicalPoint { x: 100.0, y: 200.0 }),
            cursor_style: "brackets".into(),
            render_pointer: false,
            show_minimap: true,
            locked: false,
            sample_t: 1_700_000_000_000.5,
            follow: ink_domain::zoom::FollowMode::Pointer,
        };
        let wrapped = wrap_and_record(&st);
        let v = serde_json::to_value(&wrapped).unwrap();
        assert_eq!(v["session"], 7);
        assert_eq!(v["monitorId"], 1);
        assert_eq!(v["scaleLabel"], "×2.0");
        assert!(v["perfT"].as_f64().is_some_and(|t| t > 0.0));
        assert_eq!(v["sampleT"], 1_700_000_000_000.5);
        assert_eq!(v["follow"], "pointer");
        record_end();
    }
}
