//! P0-3: 메인 스레드 100 ms 왕복 감시견 및 10초 요약 보고.

use super::LatencyHist;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
#[cfg(feature = "perf-trace")]
use std::time::Instant;

pub(crate) const PING_INTERVAL: Duration = Duration::from_millis(100);
pub(crate) const STALL_WARN_MS: u64 = 50;
pub(crate) const SUMMARY_INTERVAL: Duration = Duration::from_secs(10);

#[derive(Default)]
struct WatchdogInner {
    cumulative: LatencyHist,
    window: LatencyHist,
    stalls: u64,
    window_stalls: u64,
}

static STATE: OnceLock<Mutex<WatchdogInner>> = OnceLock::new();

fn state() -> &'static Mutex<WatchdogInner> {
    STATE.get_or_init(|| Mutex::new(WatchdogInner::default()))
}

pub(crate) fn record_sample(elapsed: Duration, holder_at_stall: Option<&str>) -> bool {
    let us = elapsed.as_micros().min(u128::from(u64::MAX)) as u64;
    let is_stall = elapsed.as_micros() > u128::from(STALL_WARN_MS) * 1_000;
    {
        let mut g = state().lock().unwrap_or_else(|e| e.into_inner());
        g.cumulative.record_us(us);
        g.window.record_us(us);
        if is_stall {
            g.stalls = g.stalls.saturating_add(1);
            g.window_stalls = g.window_stalls.saturating_add(1);
        }
    }
    if is_stall {
        log::warn!(
            "perf: watchdog stall ms={:.2} holder={}",
            elapsed.as_secs_f64() * 1000.0,
            holder_at_stall.unwrap_or("none")
        );
    }
    is_stall
}

pub(crate) fn flush_summary_log() {
    let (n, stalls, p50, p95, max) = {
        let mut g = state().lock().unwrap_or_else(|e| e.into_inner());
        let n = g.window.count();
        if n == 0 {
            return;
        }
        let res = (n, g.window_stalls, g.window.p50_ms(), g.window.p95_ms(), g.window.max_ms());
        g.window.reset();
        g.window_stalls = 0;
        res
    };
    log::info!(
        "perf: watchdog n={n} stalls={stalls} p50_ms={p50:.2} p95_ms={p95:.2} max_ms={max:.2}"
    );
}

#[cfg(any(feature = "qa-harness", test))]
pub(crate) fn summary_json() -> serde_json::Value {
    let g = state().lock().unwrap_or_else(|e| e.into_inner());
    serde_json::json!({
        "samples": g.cumulative.count(),
        "stalls": g.stalls,
        "p50Ms": g.cumulative.p50_ms(),
        "p95Ms": g.cumulative.p95_ms(),
        "maxMs": g.cumulative.max_ms(),
    })
}

/// 100 ms마다 메인 스레드 왕복 지연을 재고 10초마다 `perf:` 요약을 남긴다.
#[cfg(feature = "perf-trace")]
pub(crate) fn start<R: tauri::Runtime>(app: tauri::AppHandle<R>) {
    let spawned = std::thread::Builder::new().name("shookshok-perf-watchdog".into()).spawn(move || {
        let mut last_summary = Instant::now();
        loop {
            std::thread::sleep(PING_INTERVAL);
            let (tx, rx) = std::sync::mpsc::sync_channel::<()>(1);
            let sent = Instant::now();
            if app
                .run_on_main_thread(move || {
                    let _ = tx.send(());
                })
                .is_err()
            {
                break;
            }
            match rx.recv_timeout(Duration::from_millis(STALL_WARN_MS)) {
                Ok(()) => {
                    let dt = sent.elapsed();
                    let holder = (dt.as_micros() > u128::from(STALL_WARN_MS) * 1_000)
                        .then(super::lock::current_holder_label);
                    record_sample(dt, holder.as_deref());
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    let holder = super::lock::current_holder_label();
                    match rx.recv_timeout(SUMMARY_INTERVAL) {
                        Ok(()) | Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                            record_sample(sent.elapsed(), Some(&holder));
                        }
                        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            }
            if last_summary.elapsed() >= SUMMARY_INTERVAL {
                super::flush_all_summaries();
                last_summary = Instant::now();
            }
        }
    });
    if let Err(e) = spawned {
        log::warn!("perf: watchdog thread spawn failed: {e}");
    }
}
