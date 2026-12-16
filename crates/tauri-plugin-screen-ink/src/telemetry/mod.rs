#[cfg_attr(not(feature = "telemetry"), allow(dead_code))]
mod history;
#[cfg_attr(not(feature = "telemetry"), allow(dead_code))]
pub mod schema;
#[cfg(test)]
mod simulation;
#[cfg_attr(not(feature = "telemetry"), allow(dead_code))]
pub mod store;
#[cfg_attr(not(feature = "telemetry"), allow(dead_code))]
pub mod transport;
#[cfg_attr(not(feature = "telemetry"), allow(dead_code))]
pub mod worker;

use ink_app::{TelemetryEvent, TelemetrySink};
use schema::{
    resolve_endpoint, resolve_environment, sanitize_event_props, TelemetryPreviewSnapshot,
};
use serde_json::{Map, Value};
use std::collections::VecDeque;
use std::path::PathBuf;
#[cfg(any(feature = "telemetry", test))]
use std::sync::mpsc;
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex};
#[cfg(any(feature = "telemetry", test))]
use std::time::Duration;
#[cfg(feature = "telemetry")]
use std::time::Instant;
use store::QueuedEvent;
use tauri::{AppHandle, Manager, Runtime, State};
pub use worker::TelemetryMode;
use worker::{TelemetryCmd, TelemetryPreference};
#[cfg(any(feature = "telemetry", test))]
use worker::SHUTDOWN_WAIT_MS;
#[cfg(feature = "telemetry")]
use worker::{run_worker_loop_with_shutdown, WorkerConfig};

const CHANNEL_CAPACITY: usize = 512;

type ShutdownSignal = std::sync::mpsc::Sender<()>;
type ShutdownLatch = Arc<Mutex<Option<ShutdownSignal>>>;

#[cfg(any(feature = "telemetry", test))]
fn request_shutdown_with_budget(
    elapsed: impl FnOnce() -> Duration,
    request: impl FnOnce(ShutdownSignal) -> bool,
    wait: impl FnOnce(mpsc::Receiver<()>, Duration),
) {
    let (done, completion) = mpsc::channel();
    if request(done) {
        let remaining = Duration::from_millis(SHUTDOWN_WAIT_MS).saturating_sub(elapsed());
        wait(completion, remaining);
    }
}

pub struct NativeTelemetry {
    tx: Option<SyncSender<TelemetryCmd>>,
    preference: Arc<Mutex<TelemetryPreference>>,
    shutdown_latch: ShutdownLatch,
    shutdown_started: std::sync::atomic::AtomicBool,
    preview_ring: Arc<Mutex<VecDeque<QueuedEvent>>>,
    channel: String,
    environment: String,
    endpoint: String,
}

impl NativeTelemetry {
    pub fn start(
        data_dir: PathBuf,
        channel: String,
        app_version: String,
        initial_mode: TelemetryMode,
        wizard_eligible: bool,
    ) -> Arc<Self> {
        let preference = Arc::new(Mutex::new(TelemetryPreference::new(initial_mode)));
        let shutdown_latch = Arc::new(Mutex::new(None));
        let preview_ring = Arc::new(Mutex::new(VecDeque::new()));
        let environment = resolve_environment().to_string();
        let endpoint = resolve_endpoint();

        #[cfg(feature = "telemetry")]
        let tx = {
            let writable = ink_store::is_writable_dir(&data_dir);
            let (tx, rx) = mpsc::sync_channel::<TelemetryCmd>(CHANNEL_CAPACITY);
            let transport: Box<dyn transport::TelemetryTransport> =
                Box::new(transport::HttpTransport::new());
            let cfg = WorkerConfig {
                data_dir,
                writable,
                initial_mode,
                wizard_eligible,
                app_version,
                channel: channel.clone(),
                environment: environment.clone(),
                endpoint: endpoint.clone(),
            };
            let preview_clone = preview_ring.clone();
            let requested = preference.clone();
            let shutdown_clone = shutdown_latch.clone();
            if std::thread::Builder::new()
                .name("ink-telemetry".into())
                .spawn(move || {
                    run_worker_loop_with_shutdown(
                        cfg,
                        rx,
                        preview_clone,
                        requested,
                        shutdown_clone,
                        transport,
                    )
                })
                .is_err()
            {
                log::warn!("telemetry worker spawn failed");
            }
            Some(tx)
        };

        #[cfg(not(feature = "telemetry"))]
        let tx = {
            let _ = (data_dir, app_version, wizard_eligible);
            None
        };

        Arc::new(Self {
            tx,
            preference,
            shutdown_latch,
            shutdown_started: false.into(),
            preview_ring,
            channel,
            environment,
            endpoint,
        })
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.preference.lock().unwrap_or_else(|e| e.into_inner()).select(enabled.into());
        if let Some(tx) = &self.tx {
            let _ = tx.try_send(TelemetryCmd::PreferenceChanged);
        }
    }

    pub fn flush_shutdown(&self) {
        if self.shutdown_started.swap(true, std::sync::atomic::Ordering::AcqRel) {
            return;
        }
        #[cfg(feature = "telemetry")]
        if let Some(tx) = &self.tx {
            let started = Instant::now();
            request_shutdown_with_budget(
                || started.elapsed(),
                |done| {
                    let mut slot = self.shutdown_latch.lock().unwrap_or_else(|e| e.into_inner());
                    match tx.try_send(TelemetryCmd::FlushAndStop(done.clone())) {
                        Ok(()) => true,
                        Err(mpsc::TrySendError::Full(_)) => {
                            *slot = Some(done);
                            true
                        }
                        Err(mpsc::TrySendError::Disconnected(_)) => false,
                    }
                },
                |completion, remaining| {
                    let _ = completion.recv_timeout(remaining);
                },
            );
        }
        #[cfg(not(feature = "telemetry"))]
        let _ = &self.shutdown_latch;
    }

    pub fn preview_snapshot(&self) -> TelemetryPreviewSnapshot {
        let items = self
            .preview_ring
            .lock()
            .map(|ring| ring.iter().rev().cloned().collect())
            .unwrap_or_default();
        TelemetryPreviewSnapshot {
            enabled: self.preference.lock().unwrap_or_else(|e| e.into_inner()).mode == TelemetryMode::Enabled,
            channel: self.channel.clone(),
            environment: self.environment.clone(),
            endpoint: self.endpoint.clone(),
            items,
        }
    }
}

impl TelemetrySink for NativeTelemetry {
    fn record(&self, event: TelemetryEvent) {
        let Some(tx) = &self.tx else {
            return;
        };
        let preference = *self.preference.lock().unwrap_or_else(|e| e.into_inner());
        if preference.mode != TelemetryMode::Enabled {
            return;
        }
        let _ = tx.try_send(TelemetryCmd::Event(event, preference.opt_outs));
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
