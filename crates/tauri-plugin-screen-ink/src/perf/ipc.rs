//! 창별 IPC 발신 횟수 및 직렬화 바이트 계측.

use std::collections::HashMap;
use std::io::Write;
use std::sync::{Mutex, OnceLock};

struct ByteCounter(usize);

impl Write for ByteCounter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0 = self.0.saturating_add(buf.len());
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// 힙 할당 없이 JSON 직렬화 바이트 수를 계산한다.
pub(crate) fn json_bytes<T: serde::Serialize + ?Sized>(payload: &T) -> usize {
    let mut counter = ByteCounter(0);
    if serde_json::to_writer(&mut counter, payload).is_ok() {
        counter.0
    } else {
        0
    }
}

#[derive(Clone, Copy, Default)]
struct IpcCounter {
    count: u64,
    bytes: u64,
}

#[derive(Default)]
struct IpcInner {
    cumulative: HashMap<(String, String), IpcCounter>,
    window: HashMap<(String, String), IpcCounter>,
}

static STATE: OnceLock<Mutex<IpcInner>> = OnceLock::new();

fn state() -> &'static Mutex<IpcInner> {
    STATE.get_or_init(|| Mutex::new(IpcInner::default()))
}

pub(crate) fn record(event: &str, target: &str, bytes: usize) {
    let mut g = state().lock().unwrap_or_else(|e| e.into_inner());
    let key = (event.to_string(), target.to_string());
    let b = bytes as u64;
    let c = g.cumulative.entry(key.clone()).or_default();
    c.count = c.count.saturating_add(1);
    c.bytes = c.bytes.saturating_add(b);
    let w = g.window.entry(key).or_default();
    w.count = w.count.saturating_add(1);
    w.bytes = w.bytes.saturating_add(b);
}

pub(crate) fn flush_summary_log() {
    let drained = {
        let mut g = state().lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut g.window)
    };
    if drained.is_empty() {
        return;
    }
    let mut rows: Vec<((String, String), IpcCounter)> = drained.into_iter().collect();
    rows.sort_by(|a, b| b.1.bytes.cmp(&a.1.bytes).then_with(|| b.1.count.cmp(&a.1.count)));
    for ((event, target), c) in rows {
        log::info!(
            "perf: ipc event={event} target={target} n={} bytes={}",
            c.count,
            c.bytes
        );
    }
}

#[cfg(any(feature = "qa-harness", test))]
pub(crate) fn summary_json() -> serde_json::Value {
    let rows: Vec<((String, String), IpcCounter)> = {
        let g = state().lock().unwrap_or_else(|e| e.into_inner());
        g.cumulative.iter().map(|(k, v)| (k.clone(), *v)).collect()
    };
    let mut sorted = rows;
    sorted.sort_by(|a, b| b.1.bytes.cmp(&a.1.bytes).then_with(|| b.1.count.cmp(&a.1.count)));
    let items: Vec<serde_json::Value> = sorted
        .into_iter()
        .map(|((event, target), c)| {
            serde_json::json!({
                "event": event,
                "target": target,
                "count": c.count,
                "bytes": c.bytes,
            })
        })
        .collect();
    serde_json::Value::Array(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_바이트_계수는_실제_직렬화_길이와_일치한다() {
        let v = serde_json::json!({ "ok": true, "count": 42 });
        let expected = serde_json::to_vec(&v).unwrap().len();
        assert_eq!(json_bytes(&v), expected);
    }
}
