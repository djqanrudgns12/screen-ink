pub mod schema;
pub mod store;
pub mod transport;
pub mod worker;

use ink_app::{TelemetryEvent, TelemetrySink};
use schema::{
    resolve_endpoint, resolve_environment, sanitize_event_props, TelemetryPreviewItem, TelemetryPreviewSnapshot,
};
use serde_json::{Map, Value};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Manager, Runtime, State};
use worker::{run_worker_loop_with_shutdown, TelemetryCmd, WorkerConfig, SHUTDOWN_WAIT_MS};

const CHANNEL_CAPACITY: usize = 512;

type ShutdownSignal = Arc<(Mutex<bool>, Condvar)>;
type ShutdownLatch = Arc<Mutex<Option<ShutdownSignal>>>;

pub struct NativeTelemetry {
    tx: SyncSender<TelemetryCmd>,
    enabled: Arc<AtomicBool>,
    shutdown_latch: ShutdownLatch,
    preview_ring: Arc<Mutex<VecDeque<TelemetryPreviewItem>>>,
    channel: String,
    environment: String,
    endpoint: String,
}

impl NativeTelemetry {
    pub fn start(data_dir: PathBuf, channel: String, app_version: String, initial_enabled: bool) -> Arc<Self> {
        let writable = ink_store::is_writable_dir(&data_dir);
        let enabled = Arc::new(AtomicBool::new(initial_enabled));
        let shutdown_latch = Arc::new(Mutex::new(None));
        let preview_ring = Arc::new(Mutex::new(VecDeque::new()));
        let (tx, rx) = mpsc::sync_channel::<TelemetryCmd>(CHANNEL_CAPACITY);
        let environment = resolve_environment().to_string();
        let endpoint = resolve_endpoint();

        #[cfg(feature = "telemetry")]
        let transport: Box<dyn transport::TelemetryTransport> = Box::new(transport::HttpTransport::new());
        #[cfg(not(feature = "telemetry"))]
        let transport: Box<dyn transport::TelemetryTransport> = Box::new(transport::NoopTransport::new());

        let cfg = WorkerConfig {
            data_dir,
            writable,
            initial_enabled,
            app_version,
            channel: channel.clone(),
            environment: environment.clone(),
            endpoint: endpoint.clone(),
        };

        let preview_clone = preview_ring.clone();
        let enabled_clone = enabled.clone();
        let shutdown_clone = shutdown_latch.clone();
        if std::thread::Builder::new()
            .name("ink-telemetry".into())
            .spawn(move || run_worker_loop_with_shutdown(cfg, rx, preview_clone, enabled_clone, Some(shutdown_clone), transport))
            .is_err()
        {
            log::warn!("telemetry worker spawn failed");
        }

        Arc::new(Self {
            tx,
            enabled,
            shutdown_latch,
            preview_ring,
            channel,
            environment,
            endpoint,
        })
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Release);
        let _ = self.tx.try_send(TelemetryCmd::SetEnabled(enabled));
    }

    pub fn flush_shutdown(&self) {
        if !self.enabled.load(Ordering::Acquire) {
            return;
        }
        let latch = Arc::new((Mutex::new(false), Condvar::new()));
        // 채널이 이벤트로 찼더라도 종료 플러시가 유실되지 않도록 래치를 공유 슬롯에도 남긴다.
        *self.shutdown_latch.lock().unwrap_or_else(|e| e.into_inner()) = Some(latch.clone());
        let _ = self.tx.try_send(TelemetryCmd::FlushAndStop(latch.clone()));
        let (lock, cv) = &*latch;
        let g = lock.lock().unwrap_or_else(|e| e.into_inner());
        let _ = cv.wait_timeout_while(g, Duration::from_millis(SHUTDOWN_WAIT_MS), |done| !*done);
    }

    pub fn preview_snapshot(&self) -> TelemetryPreviewSnapshot {
        let items = self
            .preview_ring
            .lock()
            .map(|ring| ring.iter().rev().cloned().collect())
            .unwrap_or_default();
        TelemetryPreviewSnapshot {
            enabled: self.enabled.load(Ordering::Acquire),
            channel: self.channel.clone(),
            environment: self.environment.clone(),
            endpoint: self.endpoint.clone(),
            items,
        }
    }
}

impl TelemetrySink for NativeTelemetry {
    fn record(&self, event: TelemetryEvent) {
        if !self.enabled.load(Ordering::Acquire) {
            return;
        }
        let _ = self.tx.try_send(TelemetryCmd::Event(event));
    }
}

pub fn record_app<R: Runtime>(app: &AppHandle<R>, event: TelemetryEvent) {
    if let Some(telemetry) = app.try_state::<Arc<NativeTelemetry>>() {
        telemetry.record(event);
    }
}

pub fn channel_wire_label(ch: ink_domain::package::InstallChannel, portable: bool) -> &'static str {
    use ink_domain::package::InstallChannel;
    if cfg!(target_os = "macos") {
        return "mac-app";
    }
    match ch {
        InstallChannel::MsixStore => "win-store",
        InstallChannel::MsixDirect => "win-nsis",
        InstallChannel::Unpackaged => {
            if portable {
                "win-portable"
            } else {
                "win-nsis"
            }
        }
    }
}

/// WebView 전용 도구/UI 이벤트의 화이트리스트·활동 여부 변환.
pub fn webview_event(event_name: &str, payload: Map<String, Value>) -> Option<TelemetryEvent> {
    let clean = sanitize_event_props(event_name, &payload)?;
    let (static_name, tool_id, counts_as_activity): (&'static str, Option<&'static str>, bool) = match event_name {
        "capture_color_picked" => ("capture_color_picked", Some("capture_region"), true),
        "capture_annot_used" => ("capture_annot_used", Some("capture_annotate"), true),
        "timer_run_action" => {
            let is_completed = clean.get("action").and_then(Value::as_str) == Some("completed");
            ("timer_run_action", Some("timer"), !is_completed)
        }
        "onboarding_step" => ("onboarding_step", Some("system_ui"), true),
        "ui_surface_opened" => ("ui_surface_opened", Some("system_ui"), true),
        "pin_action" => ("pin_action", Some("pin"), true),
        _ => return None,
    };
    let mut ev = if counts_as_activity {
        TelemetryEvent::activity(static_name, tool_id)
    } else {
        TelemetryEvent::passive(static_name, tool_id)
    };
    ev.props = clean;
    Some(ev)
}

#[tauri::command]
pub fn analytics_track<R: Runtime>(_app: AppHandle<R>, telemetry: State<'_, Arc<NativeTelemetry>>, event: String, payload: Option<Value>) {
    let map = payload
        .as_ref()
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if let Some(ev) = webview_event(&event, map) {
        telemetry.record(ev);
    }
}

#[tauri::command]
pub fn get_telemetry_preview(telemetry: State<'_, Arc<NativeTelemetry>>) -> TelemetryPreviewSnapshot {
    telemetry.preview_snapshot()
}
