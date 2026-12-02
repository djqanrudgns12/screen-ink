//! P0-2: `Ink::lock()` 보유 시간 및 호출 위치 계측.

use super::{format_location, LatencyHist};
use std::collections::HashMap;
use std::ops::{Deref, DerefMut};
use std::panic::Location;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

/// 런타임 잠금 보유 경고 임계값(16 ms = 16,000 µs).
pub(crate) const LOCK_WARN_US: u64 = 16_000;

/// 현재 `Ink::lock()`을 보유 중인 호출 위치 포인터(감시견이 잠금 없이 읽는다).
static CURRENT_HOLDER: AtomicPtr<Location<'static>> = AtomicPtr::new(std::ptr::null_mut());

/// 지금 잠금을 쥔 호출 위치 문자열을 돌려준다(없으면 `"none"`).
pub(crate) fn current_holder_label() -> String {
    let ptr = CURRENT_HOLDER.load(Ordering::Acquire);
    if ptr.is_null() {
        return "none".to_string();
    }
    // SAFETY: `CURRENT_HOLDER`에는 `Location::caller()`가 돌려주는 `&'static Location<'static>` 포인터만 저장한다.
    let loc = unsafe { &*ptr };
    format_location(loc)
}

/// 16 ms 초과 여부를 판정한다(경계: 정확히 16 ms는 false, 16 ms + 1 µs부터 true).
pub(crate) fn exceeds_warn_threshold(elapsed: Duration) -> bool {
    elapsed.as_micros() > u128::from(LOCK_WARN_US)
}

#[derive(Clone, Debug)]
pub(crate) struct LockTopEntry {
    pub(crate) loc: String,
    pub(crate) count: u64,
    pub(crate) sum_ms: f64,
    pub(crate) p95_ms: f64,
    pub(crate) max_ms: f64,
}

#[derive(Default)]
struct LockRegistryInner {
    cumulative: HashMap<(&'static str, u32), LatencyHist>,
    window: HashMap<(&'static str, u32), LatencyHist>,
    total_locks: u64,
    slow_count: u64,
}

/// 호출 위치별 `Ink::lock()` 보유 통계 저장소.
#[derive(Default)]
pub(crate) struct LockRegistry {
    inner: Mutex<LockRegistryInner>,
}

impl LockRegistry {
    pub(crate) fn record(&self, loc: &'static Location<'static>, elapsed: Duration) -> bool {
        let us = elapsed.as_micros().min(u128::from(u64::MAX)) as u64;
        let slow = exceeds_warn_threshold(elapsed);
        {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let key = (loc.file(), loc.line());
            guard.cumulative.entry(key).or_default().record_us(us);
            guard.window.entry(key).or_default().record_us(us);
            guard.total_locks = guard.total_locks.saturating_add(1);
            if slow {
                guard.slow_count = guard.slow_count.saturating_add(1);
            }
        }
        if slow {
            log::warn!(
                "perf: lock slow loc={} ms={:.2}",
                format_location(loc),
                elapsed.as_secs_f64() * 1000.0
            );
        }
        slow
    }

    pub(crate) fn take_window_top(&self, limit: usize) -> Vec<LockTopEntry> {
        let drained = {
            let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            std::mem::take(&mut guard.window)
        };
        collect_top(drained, limit)
    }

    #[cfg(any(feature = "qa-harness", test))]
    pub(crate) fn summary_json(&self) -> serde_json::Value {
        let (total_locks, slow_count, snapshot) = {
            let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            (guard.total_locks, guard.slow_count, guard.cumulative.clone())
        };
        let top: Vec<serde_json::Value> = collect_top(snapshot, 10)
            .into_iter()
            .map(|e| {
                serde_json::json!({
                    "loc": e.loc,
                    "count": e.count,
                    "sumMs": e.sum_ms,
                    "p95Ms": e.p95_ms,
                    "maxMs": e.max_ms,
                })
            })
            .collect();
        serde_json::json!({
            "totalLocks": total_locks,
            "slowCount": slow_count,
            "currentHolder": current_holder_label(),
            "top": top,
        })
    }
}

fn format_key(file: &'static str, line: u32) -> String {
    let normalized = file.replace('\\', "/");
    let rel = if let Some(idx) = normalized.find("crates/") {
        &normalized[idx..]
    } else if let Some(idx) = normalized.find("src/") {
        &normalized[idx..]
    } else if let Some(idx) = normalized.rfind('/') {
        &normalized[idx + 1..]
    } else {
        normalized.as_str()
    };
    format!("{rel}:{line}")
}

fn collect_top(map: HashMap<(&'static str, u32), LatencyHist>, limit: usize) -> Vec<LockTopEntry> {
    let mut entries: Vec<(u64, u64, LockTopEntry)> = map
        .into_iter()
        .map(|((file, line), hist)| {
            let sum_us = hist.sum_us();
            let max_us = hist.max_us();
            (
                sum_us,
                max_us,
                LockTopEntry {
                    loc: format_key(file, line),
                    count: hist.count(),
                    sum_ms: hist.sum_ms(),
                    p95_ms: hist.p95_ms(),
                    max_ms: hist.max_ms(),
                },
            )
        })
        .collect();
    entries.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    entries.into_iter().take(limit).map(|(_, _, e)| e).collect()
}

static REGISTRY: OnceLock<LockRegistry> = OnceLock::new();

pub(crate) fn global() -> &'static LockRegistry {
    REGISTRY.get_or_init(LockRegistry::default)
}

pub(crate) fn flush_summary_log() {
    let top = global().take_window_top(10);
    for (idx, e) in top.iter().enumerate() {
        log::info!(
            "perf: lock top[{}] loc={} n={} sum_ms={:.2} p95_ms={:.2} max_ms={:.2}",
            idx + 1,
            e.loc,
            e.count,
            e.sum_ms,
            e.p95_ms,
            e.max_ms
        );
    }
}

#[cfg(any(feature = "qa-harness", test))]
pub(crate) fn summary_json() -> serde_json::Value {
    global().summary_json()
}

/// `Drop` 시 잠금 보유 시간을 재고 호출 위치별 통계를 기록하는 가드 래퍼.
pub(crate) struct TrackedGuard<'a, T> {
    guard: Option<MutexGuard<'a, T>>,
    _scope: ink_app::lock_guard::InkLockScope,
    loc: &'static Location<'static>,
    acquired: Instant,
    prev_holder: *mut Location<'static>,
    registry: &'a LockRegistry,
}

impl<'a, T> TrackedGuard<'a, T> {
    pub(crate) fn new(guard: MutexGuard<'a, T>, loc: &'static Location<'static>) -> Self {
        Self::new_with(guard, loc, global())
    }

    pub(crate) fn new_with(
        guard: MutexGuard<'a, T>,
        loc: &'static Location<'static>,
        registry: &'a LockRegistry,
    ) -> Self {
        let scope = ink_app::lock_guard::InkLockScope::enter();
        let prev_holder =
            CURRENT_HOLDER.swap(loc as *const Location<'static> as *mut Location<'static>, Ordering::AcqRel);
        Self {
            guard: Some(guard),
            _scope: scope,
            loc,
            acquired: Instant::now(),
            prev_holder,
            registry,
        }
    }
}

impl<T> Deref for TrackedGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        self.guard.as_ref().expect("TrackedGuard accessed after drop")
    }
}

impl<T> DerefMut for TrackedGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.guard.as_mut().expect("TrackedGuard accessed after drop")
    }
}

impl<T> Drop for TrackedGuard<'_, T> {
    fn drop(&mut self) {
        let elapsed = self.acquired.elapsed();
        // 기록용 뮤텍스를 잡기 전에 원본 잠금을 먼저 풀어 중첩 잠금·대기를 피한다.
        drop(self.guard.take());
        CURRENT_HOLDER.store(self.prev_holder, Ordering::Release);
        self.registry.record(self.loc, elapsed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 가드는_보유_시간과_현재_보유_위치를_기록한다() {
        let m = Mutex::new(10u32);
        let reg = LockRegistry::default();
        assert_eq!(current_holder_label(), "none");
        {
            let loc = Location::caller();
            let mut g = TrackedGuard::new_with(m.lock().unwrap(), loc, &reg);
            *g += 5;
            assert_eq!(*g, 15);
            let holder = current_holder_label();
            assert!(holder.contains("perf/lock.rs:"), "{holder}");
        }
        assert_eq!(current_holder_label(), "none");
        assert_eq!(*m.lock().unwrap(), 15);

        let top = reg.take_window_top(10);
        assert_eq!(top.len(), 1);
        assert_eq!(top[0].count, 1);
        assert!(top[0].loc.contains("perf/lock.rs:"));
        assert!(reg.take_window_top(10).is_empty());

        let summary = reg.summary_json();
        assert_eq!(summary["totalLocks"], 1);
        assert_eq!(summary["slowCount"], 0);
    }

    #[test]
    fn 잠금_보유_16ms_초과_경고를_정확히_판정한다() {
        assert!(!exceeds_warn_threshold(Duration::from_millis(16)));
        assert!(exceeds_warn_threshold(Duration::from_micros(16_001)));

        let reg = LockRegistry::default();
        let loc = Location::caller();
        assert!(!reg.record(loc, Duration::from_millis(16)));
        assert!(reg.record(loc, Duration::from_micros(16_001)));
        let summary = reg.summary_json();
        assert_eq!(summary["totalLocks"], 2);
        assert_eq!(summary["slowCount"], 1);
    }
}
