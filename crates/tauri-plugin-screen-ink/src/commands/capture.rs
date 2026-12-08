use crate::export::{on_main_thread, save_last_as};
use crate::{overlay, surfaces, Ink, CAPTURE_TOAST};
use ink_app::capture::CaptureInputOrder;
use serde_json::Value;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Manager, Runtime, State};

/// 오버레이가 정지 이미지를 그렸다 → 진입 계측(M1) 한 줄.
#[tauri::command]
pub fn overlay_ready(ink: State<'_, Ink>, session: u64, monitor_id: Option<u32>, epoch: Option<u64>, load_ms: Option<f64>, paint_ms: Option<f64>) {
    ink.lock().overlay_ready_monitor(session, monitor_id, epoch, load_ms, paint_ms);
}

/// 오버레이 창이 고빈도 캡처 동기화 채널(`CaptureStreamEvent`)을 구독한다.
#[tauri::command]
pub fn capture_channel(channels: State<'_, overlay::CaptureChannels>, monitor_id: u32, on_event: tauri::ipc::Channel<overlay::CaptureStreamEvent>) {
    channels.register(monitor_id, on_event);
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureInputAck {
    gesture_id: u64,
}

/// 다시 구독하거나 같은 모니터에 창을 다시 만들어도 각 창은 자기 누름만 해제한다.
struct WindowPress(Mutex<CaptureInputOrder>);
impl tauri::Resource for WindowPress {}

fn releases_capture_window(event: &tauri::WindowEvent) -> bool {
    matches!(event, tauri::WindowEvent::Destroyed)
}

fn watch_capture_press<R: Runtime>(window: &tauri::WebviewWindow<R>, order: CaptureInputOrder) {
    let mut resources = window.resources_table();
    let existing = resources.names().find(|(_, name)| name == std::any::type_name::<WindowPress>()).map(|(id, _)| id);
    if let Some(press) = existing.and_then(|id| resources.get::<WindowPress>(id).ok()) {
        let mut last = press.0.lock().unwrap_or_else(|e| e.into_inner());
        if (last.session, last.serial) < (order.session, order.serial) { *last = order; }
        return;
    }
    let press = std::sync::Arc::new(WindowPress(Mutex::new(order)));
    resources.add_arc(press.clone());
    drop(resources);
    let app = window.app_handle().clone();
    window.on_window_event(move |event| {
        if releases_capture_window(event) {
            let through = *press.0.lock().unwrap_or_else(|e| e.into_inner());
            overlay::defer(&app, move |h| {
                let ink = h.state::<Ink>();
                let mut service = ink.lock();
                let now = service.clock_ms();
                service.release_capture_window(through, now);
            });
        }
    });
}

fn wake_capture_inputs<R: Runtime>(app: AppHandle<R>, session: u64, mut delay: Duration) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(delay).await;
            let next = on_main_thread(&app, move |h| {
                let ink = h.state::<Ink>();
                let mut service = ink.lock();
                let now = service.clock_ms();
                service.poll_capture_input_timer(session, now)
            }).await;
            let Ok(Some(next)) = next else { break };
            delay = next;
        }
    });
}

/// 오버레이 입력 한 건(포인터·휠·키). 판단은 서비스의 고르기 상태 기계가 한다.
/// WebView2 `WebMessageReceived` 콜백 스택 안에서 `SetWindowPos`·모달 루프 재진입이 일어나지 않도록
/// 다음 메인 루프 턴(`on_main_thread`)으로 분리한다.
#[tauri::command]
pub async fn capture_input<R: Runtime>(
    app: AppHandle<R>,
    window: tauri::WebviewWindow<R>,
    input: ink_app::CaptureInput,
    order: Option<CaptureInputOrder>,
) -> Result<Option<CaptureInputAck>, String> {
    // 창 밖 포인터 점이 들어오면 실제 OS 커서로 교정한다(macOS·Windows 크로스 모니터 배율·지연 놓기 스냅백 방지).
    let mon_id = overlay::monitor_of(window.label());
    if order.is_some_and(|stamp| Some(stamp.monitor_id) != mon_id) {
        return Ok(None);
    }
    if let Some(stamp) = order {
        if stamp.press_id.is_some() && matches!(input, ink_app::CaptureInput::GestureDown { button: 0, .. }) {
            watch_capture_press(&window, stamp);
        }
    }
    let (tx, mut rx) = tauri::async_runtime::channel(1);
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let ink = handle.state::<Ink>();
        let outside = handle.state::<overlay::LastOutsideCursor>().0.clone();
        let mut service = ink.lock();
        // 창 밖 마지막 위치 역시 같은 창의 이동 → 놓기 순으로 갱신한다.
        let resolve = move |service: &ink_app::InkService, input| match mon_id.and_then(|id| service.capture_monitor_bounds(id).map(|b| (id, b))) {
            Some((id, bounds)) => {
                let mut map = outside.lock().unwrap_or_else(|e| e.into_inner());
                let mut last = map.get(&id).copied();
                let resolved = overlay::resolve_cross_monitor_input(input, bounds, &mut last, || {
                    #[cfg(target_os = "macos")]
                    {
                        let space = ink_platform_macos::space();
                        ink_platform_macos::display::cursor(&space)
                    }
                    #[cfg(not(target_os = "macos"))]
                    {
                        service.current_cursor()
                    }
                });
                match last {
                    Some(p) => {
                        map.insert(id, p);
                    }
                    None => {
                        map.remove(&id);
                    }
                }
                resolved
            }
            None => input,
        };
        let reply = move |ack: Option<u64>| {
            let _ = tx.try_send(ack.map(|gesture_id| CaptureInputAck { gesture_id }));
        };
        if let Some(order) = order {
            let now = service.clock_ms();
            service.capture_ordered_input(order, now, input, resolve, reply);
            if let Some(delay) = service.take_capture_input_timer(now) {
                wake_capture_inputs(handle.clone(), order.session, delay);
            }
        } else {
            let input = resolve(&service, input);
            reply(service.capture_input_ack(input));
        }
    })
    .map_err(|err| err.to_string())?;
    Ok(rx.recv().await.flatten())
}

/// 캡처 주석(4.9): 오버레이 창(모니터)이 자기 주석 개수와 되살리기용 주석 데이터를 알린다.
#[tauri::command]
pub fn capture_annotations(ink: State<'_, Ink>, session: u64, monitor_id: u32, items: u32, data: Option<Value>) {
    ink.lock().capture_annotations_with_data(session, monitor_id, items, data);
}

/// 캡처 주석(4.9): `screen-ink://capture-commit` 부탁에 대한 답 — 원본 바이트 본문
/// `[머리 길이 u32 LE][머리 JSON][주석 층 RGBA]`(base64 없음, B §2.1). 합성·복사·저장·핀은 서비스가.
#[tauri::command]
pub async fn capture_commit_annotated<R: Runtime>(app: AppHandle<R>, request: tauri::ipc::Request<'_>) -> Result<(), String> {
    let attr = request
        .headers()
        .get("x-ink-attribution")
        .and_then(|v| v.to_str().ok())
        .map(crate::commands::draw::percent_decode_utf8)
        .filter(|s| !s.trim().is_empty());
    let tauri::ipc::InvokeBody::Raw(body) = request.body() else {
        return Err("annotation layer must be sent as raw bytes".into());
    };
    let raw = body.clone();
    let mut commit = tauri::async_runtime::spawn_blocking(move || ink_app::capture::AnnotatedCommit::decode(&raw))
        .await
        .map_err(|e| format!("annotation decode failed: {e}"))??;
    if commit.meta.attribution.is_none() {
        commit.meta.attribution = attr;
    }
    on_main_thread(&app, move |h| h.state::<Ink>().lock().capture_commit_annotated(commit)).await
}

/// 글 상자가 초점을 받았다(R2-TXT-0 맥 한글 조합): 그 창의 웹뷰 입력 문맥을 지금 입력 문맥으로 바로잡는다
/// (`ink_platform_macos::window::ensure_text_input`). 바로잡았을 때만 기록 한 줄, 개발 실행이면 뒤 상태도 한 줄.
/// 창 제목·입력한 글자는 담지 않는다. Windows는 할 일 없음(TSF가 창 초점을 따른다).
#[tauri::command]
pub fn text_focus<R: Runtime>(app: AppHandle<R>, window: tauri::WebviewWindow<R>, place: String) {
    #[cfg(target_os = "macos")]
    {
        let from = window.label().to_string();
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || {
            let Some(window) = handle.get_webview_window(&from) else { return };
            if !window.is_visible().unwrap_or(false) {
                return;
            }
            let Ok(ptr) = window.ns_window() else { return };
            if let Some(before) = ink_platform_macos::window::ensure_text_input(ptr) {
                log::info!("text input context fixed [{place}] on {from}: {before}");
            }
            if cfg!(debug_assertions) {
                let (_, info) = ink_platform_macos::window::input_state();
                log::info!("input state [{place}] on {from}: {info}");
            }
        });
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, window, place);
}

#[tauri::command]
pub async fn save_last_with<R: Runtime>(
    app: AppHandle<R>,
    toast_id: Option<u64>,
    opts: Option<ink_domain::output::SaveImageOverride>,
    save_as: Option<bool>,
) -> Result<(), String> {
    if save_as.unwrap_or(false) {
        return save_last_as(&app, toast_id, opts).await;
    }
    let h = app.clone();
    app.run_on_main_thread(move || {
        h.state::<Ink>().lock().save_last_for(toast_id, opts);
    })
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_capture_toast_focusable<R: Runtime>(app: AppHandle<R>, focusable: bool) -> Result<(), String> {
    let h = app.clone();
    app.run_on_main_thread(move || {
        if let Some(w) = h.get_webview_window(CAPTURE_TOAST) {
            let _ = w.set_focusable(focusable);
            if focusable {
                #[cfg(target_os = "macos")]
                if let Ok(ns) = w.ns_window() {
                    ink_platform_macos::window::order_front(ns);
                    ink_platform_macos::window::make_key(ns);
                    return;
                }
                let _ = w.set_focus();
            }
        }
    })
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn report_self_layout<R: Runtime>(
    win: tauri::WebviewWindow<R>,
    app: AppHandle<R>,
    boxes: Vec<surfaces::ReportedDomBox>,
    rev: Option<u64>,
    scale: Option<f64>,
    label: Option<String>,
) {
    let win_label = win.label().to_string();
    let lbl = if win_label.is_empty() { label.unwrap_or_default() } else { win_label };
    if lbl.is_empty() {
        return;
    }
    let Some((inner_origin, outer_size, eff_scale)) = surfaces::window_phys_geometry(&win, scale) else {
        return;
    };
    let geometry_rev = rev.unwrap_or(1);
    if let Some(sls) = app.try_state::<surfaces::SelfLayoutStore>() {
        sls.record(&lbl, geometry_rev, inner_origin, outer_size, eff_scale, &boxes);
    }
}

#[cfg(test)]
mod tests {
    use super::releases_capture_window;
    use tauri::WindowEvent;

    #[test]
    fn 포커스_이탈은_놓기를_기다리고_창_파괴만_즉시_해제한다() {
        assert!(!releases_capture_window(&WindowEvent::Focused(false)));
        assert!(releases_capture_window(&WindowEvent::Destroyed));
    }
}
