use crate::export::{
    export_meta, finish_prepared_copy, on_main_thread, output_folder,
    report_draw_export_failure, resolve_worker_export_outcome, run_export_blocking_with_xmp,
    PreparedExportOutput,
};
use crate::{adapters, telemetry, tr, Ink};
#[cfg(windows)]
use crate::overlay;
use ink_app::{IslandEvent, IslandKind};
use serde_json::Value;
use tauri::{AppHandle, Manager, Runtime, State};

/// 마지막으로 저장한 PDF(저장 섬 [열기]가 연다).
pub(crate) static LAST_PDF: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);
pub(crate) const ACTION_PDF_OPEN: &str = "pdf.open";

const DEFAULT_PDF_NAME: &str = "shortcuts.pdf";

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// `encodeURIComponent` 등으로 인코딩된 헤더 문자열을 UTF-8로 복원한다.
pub(crate) fn percent_decode_utf8(input: &str) -> String {
    let raw = input.as_bytes();
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0usize;
    while i < raw.len() {
        if raw[i] == b'%' && i + 2 < raw.len() {
            if let (Some(hi), Some(lo)) = (hex_nibble(raw[i + 1]), hex_nibble(raw[i + 2])) {
                out.push((hi << 4) | lo);
                i += 3;
                continue;
            }
        }
        out.push(raw[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn sanitize_pdf_name(name: &str) -> String {
    let filtered: String = name
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | ':' | '\0' | '<' | '>' | '"' | '|' | '?' | '*') && !c.is_control())
        .take(120)
        .collect();
    let trimmed = filtered.trim();
    let base = if trimmed.is_empty() { DEFAULT_PDF_NAME } else { trimmed };
    if base.to_ascii_lowercase().ends_with(".pdf") {
        base.to_string()
    } else {
        format!("{base}.pdf")
    }
}

fn extract_save_pdf_json(val: &Value) -> Result<(Vec<u8>, String), String> {
    let arr = val
        .get("bytes")
        .and_then(Value::as_array)
        .ok_or_else(|| "save_pdf missing bytes".to_string())?;
    let mut bytes = Vec::with_capacity(arr.len());
    for item in arr {
        let byte = item
            .as_u64()
            .and_then(|v| u8::try_from(v).ok())
            .ok_or_else(|| "save_pdf invalid byte".to_string())?;
        bytes.push(byte);
    }
    let name = val
        .get("name")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(DEFAULT_PDF_NAME)
        .to_string();
    Ok((bytes, name))
}

fn extract_save_pdf_request(request: &tauri::ipc::Request<'_>) -> Result<(Vec<u8>, String), String> {
    match request.body() {
        tauri::ipc::InvokeBody::Raw(raw) => {
            let name = request
                .headers()
                .get("x-ink-name")
                .and_then(|v| v.to_str().ok())
                .map(percent_decode_utf8)
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| DEFAULT_PDF_NAME.to_string());
            Ok((raw.clone(), name))
        }
        tauri::ipc::InvokeBody::Json(val) => extract_save_pdf_json(val),
    }
}

/// 화면이 만든 PDF(내 단축키 한 장, R2-PDF)를 저장 대화상자로 받아 쓴다. 이름은 화면이 정하고(경로 글자는 지움),
/// 기본 위치는 저장 폴더. 저장하면 섬 + [열기]. 취소하면 아무 일도 없다.
/// `InvokeBody::Raw`(+ `x-ink-name` 퍼센트 인코딩 헤더)와 기존 `InvokeBody::Json`(`{ bytes, name }`)을 모두 지원한다.
#[tauri::command]
pub async fn save_pdf<R: Runtime>(app: AppHandle<R>, request: tauri::ipc::Request<'_>) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;
    let (bytes, name) = extract_save_pdf_request(&request)?;
    if !bytes.starts_with(b"%PDF-") {
        return Err("not a pdf".into());
    }
    let safe = sanitize_pdf_name(&name);
    let mut dialog = app.dialog().file().add_filter(tr(&app, "file.pdf.filter"), &["pdf"]).set_file_name(&safe);
    if let Some(dir) = output_folder(&app) {
        let _ = std::fs::create_dir_all(&dir);
        dialog = dialog.set_directory(dir);
    }
    #[cfg(target_os = "macos")]
    {
        let (tx, rx) = tokio::sync::oneshot::channel();
        if app
            .run_on_main_thread(move || {
                ink_platform_macos::window::activate_app();
                let _ = tx.send(());
            })
            .is_ok()
        {
            let _ = rx.await;
        }
    }
    let Some(picked) = tauri::async_runtime::spawn_blocking(move || dialog.blocking_save_file())
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(false);
    };
    let path = picked.into_path().map_err(|e| e.to_string())?;
    let path_for_write = path.clone();
    let ok = tauri::async_runtime::spawn_blocking(move || ink_store::write_bytes_atomic(&path_for_write, &bytes).is_ok())
        .await
        .unwrap_or(false);
    if ok {
        *LAST_PDF.lock().unwrap_or_else(|e| e.into_inner()) = Some(path);
        telemetry::record_app(&app, ink_app::TelemetryEvent::activity("shortcut_pdf_exported", Some("system_ui")));
    }
    let (saved, failed, open) = (tr(&app, "file.pdf.saved"), tr(&app, "file.pdf.failed"), tr(&app, "file.open"));
    let h = app.clone();
    app.run_on_main_thread(move || {
        let ev = if ok { IslandEvent::new(IslandKind::Result, saved).button(&open, ACTION_PDF_OPEN, None) } else { IslandEvent::new(IslandKind::Problem, failed) };
        h.state::<Ink>().lock().island(ev);
    })
    .map_err(|e| e.to_string())?;
    Ok(ok)
}

/// 판서 원본을 요청한 모니터의 웹뷰에만 보낸다. 미지원 환경은 기존 이미지 주소를 쓴다.
#[tauri::command]
pub async fn draw_frame<R: Runtime>(window: tauri::WebviewWindow<R>, session: u64) -> Result<(), String> {
    #[cfg(windows)]
    {
        let monitor = overlay::monitor_of(window.label()).ok_or("판서 창을 찾지 못했습니다")?;
        let frame = window.state::<overlay::FrameStore>().get(session, monitor).ok_or("종료된 판서입니다")?;
        overlay::post_draw_frame(window, session, frame).await
    }
    #[cfg(not(windows))]
    {
        let _ = (window, session);
        Err("공유 메모리를 지원하지 않습니다".into())
    }
}

/// 판서 배경을 그렸다 → 진입 계측(M4) `mode enter draw [N ms]` 한 줄.
#[tauri::command]
pub fn draw_ready(ink: State<'_, Ink>, session: u64, paint_ms: Option<f64>, load_ms: Option<f64>, render_ms: Option<f64>) {
    if ink.lock().draw_ready(session, paint_ms).is_some() {
        #[cfg(windows)]
        if log::log_enabled!(log::Level::Debug) {
            log::debug!("draw_ready cursor_probe={:?}", ink_platform_windows::events::cursor_probe());
        }
        if let (Some(ui), Some(load), Some(render)) = (paint_ms, load_ms, render_ms) {
            log::debug!("판서 첫 그림 {session}: 원본 준비 {load:.1} ms, 그리기 대기 {:.1} ms, 캔버스 {render:.1} ms", (ui - load - render).max(0.0));
        }
    }
}

/// 판서 끝(Esc·우클릭 1×) 또는 Rust가 먼저 끝낸 세션의 늦은 끝 — 항목이 있으면 보관.
/// `WebMessageReceived` 콜백 내부에서 동기적으로 창을 숨기지 않도록 비동기로 받아 다음 메인 스레드 턴에 실행한다.
#[tauri::command]
pub async fn draw_finish<R: Runtime>(
    app: AppHandle<R>,
    payload: ink_app::DrawFinish,
    summary: Option<Value>,
) -> Result<(), String> {
    let keep = payload.keep;
    let res = on_main_thread(&app, move |h| h.state::<Ink>().lock().draw_finish_with_summary(payload, summary)).await;
    if !keep {
        if let Some(store) = app.try_state::<std::sync::Arc<crate::elements::ElementBlobStore>>() {
            store.clear();
        }
    }
    res
}

/// Ctrl+Shift+R · Alt+Shift+1 복원 판정(모니터·배율 규칙).
#[tauri::command]
pub fn draw_restore(ink: State<'_, Ink>, session: u64) -> ink_app::DrawRestoreResult {
    ink.lock().draw_restore(session)
}

/// 입력 시점 내보내기 예약(`Ctrl+C` / `Ctrl+S`): 비동기 에셋 디코딩 직후 `Esc`로 닫혀도 완료를 허용한다.
#[tauri::command]
pub fn draw_export_reserve(ink: State<'_, Ink>, action: String, w: u32, h: u32, session: Option<u64>) -> ink_app::DrawExportReservation {
    let act = match action.trim() {
        "copy" => ink_app::ExportAction::Copy,
        "save" => ink_app::ExportAction::Save,
        "saveAs" | "save-as" => ink_app::ExportAction::SaveAs,
        other => {
            return ink_app::DrawExportReservation {
                ok: false,
                ticket: None,
                error: Some(format!("unknown export action: {other}")),
            };
        }
    };
    match ink.lock().reserve_draw_export(act, w, h, session) {
        Ok(ticket) => ink_app::DrawExportReservation { ok: true, ticket: Some(ticket.seq), error: None },
        Err(failed) => ink_app::DrawExportReservation { ok: false, ticket: None, error: failed.error },
    }
}

/// 합성 결과 원본 바이트(base64 아님, 03 §4) — 본문 = RGBA, 머리글 `x-ink-action`·`x-ink-w`·`x-ink-h`.
/// 무거운 순수 변환·인코딩·DIB 생성·파일 쓰기는 작업 스레드로 내리고, 메인 스레드에는 검증·클립보드 핸들 등록·서비스 상태 갱신만 남긴다.
#[tauri::command]
pub async fn draw_export<R: Runtime>(app: AppHandle<R>, request: tauri::ipc::Request<'_>) -> Result<ink_app::DrawExported, String> {
    let meta = export_meta(request.headers())?;
    let xmp_attribution = request
        .headers()
        .get("x-ink-attribution")
        .and_then(|v| v.to_str().ok())
        .map(percent_decode_utf8)
        .filter(|s| !s.trim().is_empty());
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("draw_export expects raw bytes".into());
    };
    let byte_len = bytes.len();

    let ticket = match on_main_thread(&app, move |h| h.state::<Ink>().lock().begin_draw_export(meta, byte_len)).await {
        Ok(Ok(t)) => t,
        Ok(Err(failed)) => return Ok(failed),
        Err(e) => return report_draw_export_failure(&app, None, meta.action, format!("main thread: {e}")).await,
    };
    let px = bytes.to_vec();

    if meta.action == ink_app::ExportAction::SaveAs {
        return crate::export::run_draw_save_as_with_xmp(app, ticket, px, xmp_attribution).await;
    }
    if meta.action == ink_app::ExportAction::Copy {
        let handle = app.clone();
        let work_ticket = ticket.clone();
        let attr_copy = xmp_attribution.clone();
        let result = app.state::<adapters::ClipboardWorker>().draw_copy(move || {
            let output = run_export_blocking_with_xmp(&work_ticket, px, None, attr_copy.as_deref());
            tauri::async_runtime::block_on(finish_export(handle, work_ticket, Ok(output)))
        }).await;
        return match result {
            Ok(completed) => completed,
            Err(e) => report_draw_export_failure(&app, Some(ticket), meta.action, e).await,
        };
    }
    let pictures = Some(adapters::pictures_dir(&app));
    let ticket_for_worker = ticket.clone();
    let worker_res = tauri::async_runtime::spawn_blocking(move || {
        run_export_blocking_with_xmp(&ticket_for_worker, px, pictures, xmp_attribution.as_deref())
    })
    .await
    .map_err(|e| format!("worker panicked: {e}"));
    finish_export(app, ticket, worker_res).await
}

/// `body.clone()`(4K 기준 33MB 중복 복사) 없이 헤더를 제자리에서 검증하고 픽셀 슬라이스만 단일 소유 버퍼로 분리한다.
fn prepare_draw_capture_reply(body: &[u8]) -> Result<(ink_app::DrawCaptureReplyHeader, Vec<u8>, bool), String> {
    let len: [u8; 4] = body
        .get(..4)
        .and_then(|b| b.try_into().ok())
        .ok_or("draw capture body too short")?;
    let n = u32::from_le_bytes(len) as usize;
    if n > ink_app::draw::MAX_DRAW_CAPTURE_META {
        return Err("draw capture meta too large".into());
    }
    let head = body.get(4..4 + n).ok_or("draw capture meta cut short")?;
    let header: ink_app::DrawCaptureReplyHeader =
        serde_json::from_slice(head).map_err(|e| format!("draw capture meta: {e}"))?;
    let pixels = &body[4 + n..];
    let mut needs_swizzle = false;
    if header.ok {
        let expected = (header.w as usize)
            .checked_mul(header.h as usize)
            .and_then(|p| p.checked_mul(4))
            .ok_or_else(|| "draw capture dimensions overflow".to_string())?;
        if expected == 0 || pixels.len() != expected {
            return Err("draw capture size mismatch".into());
        }
        needs_swizzle = !header
            .format
            .as_deref()
            .is_some_and(|f| f.eq_ignore_ascii_case("bgra"));
    }
    Ok((header, pixels.to_vec(), needs_swizzle))
}

/// 판서·확대판서·칠판 중 `F1`/`F2` 합성 캡처 응답 — `[머리 길이 u32 LE][머리 JSON][RGBA|BGRA]` 원본 바이트.
#[tauri::command]
pub async fn draw_capture_ready<R: Runtime>(app: AppHandle<R>, request: tauri::ipc::Request<'_>) -> Result<(), String> {
    let tauri::ipc::InvokeBody::Raw(body) = request.body() else {
        return Err("draw capture reply must be sent as raw bytes".into());
    };
    let (header, mut px, needs_swizzle) = prepare_draw_capture_reply(body)?;
    let reply = if needs_swizzle {
        tauri::async_runtime::spawn_blocking(move || {
            ink_app::draw::rgba_to_bgra(&mut px);
            ink_app::DrawCaptureReply { header, bgra: px }
        })
        .await
        .map_err(|e| format!("draw capture decode failed: {e}"))?
    } else {
        ink_app::DrawCaptureReply { header, bgra: px }
    };
    on_main_thread(&app, move |h| h.state::<Ink>().lock().complete_draw_capture(reply)).await
}

async fn finish_export<R: Runtime>(app: AppHandle<R>, ticket: ink_app::DrawExportTicket,
    worker_res: Result<Result<PreparedExportOutput, &'static str>, String>) -> Result<ink_app::DrawExported, String> {
    let action = ticket.meta.action;
    let ticket_for_err = ticket.clone();
    let app_ready = app.clone();
    let app_fail = app.clone();
    resolve_worker_export_outcome(
        worker_res,
        move |output| async move {
            match output {
                PreparedExportOutput::Copy { thumb, clipboard: Ok(prepared) } => finish_prepared_copy(&app_ready, ticket, thumb, prepared).await,
                PreparedExportOutput::Copy { thumb, clipboard: Err(e) } => {
                    on_main_thread(&app_ready, move |h| h.state::<Ink>().lock().complete_draw_export_copy(&ticket, thumb, Err(e))).await
                }
                PreparedExportOutput::Save { thumb, save_target, saved } => {
                    let mut ticket = ticket;
                    if let Some(resolved) = save_target {
                        ticket.save_target = Some(*resolved);
                    }
                    on_main_thread(&app_ready, move |h| h.state::<Ink>().lock().complete_draw_export_save(&ticket, thumb, saved)).await
                }
            }
        },
        move |reason| async move { report_draw_export_failure(&app_fail, Some(ticket_for_err), action, reason).await },
    )
    .await
}

/// 판서 섬 한 줄 갱신(색·도구·굵기·배율·쪽·안내).
#[tauri::command]
pub fn draw_island(ink: State<'_, Ink>, patch: ink_app::DrawIslandPatch) {
    ink.lock().draw_island(patch);
}

/// 펜 지연(M5) 요약을 로그 한 줄로.
#[tauri::command]
pub fn draw_pen_metrics(ink: State<'_, Ink>, sample: ink_app::PenSample) {
    ink.lock().draw_pen_metrics(sample);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 단일_복사_캡처_응답_해석은_코어_decode와_동일한_결과를_돌려준다() {
        let meta = br#"{"seq":3,"session":9,"ok":true,"w":2,"h":1}"#;
        let rgba = [10u8, 20, 30, 255, 40, 50, 60, 128];
        let mut wire = Vec::new();
        wire.extend_from_slice(&(meta.len() as u32).to_le_bytes());
        wire.extend_from_slice(meta);
        wire.extend_from_slice(&rgba);

        let expected = ink_app::DrawCaptureReply::decode(&wire).expect("core decode");
        let (header, mut px, swizzle) = prepare_draw_capture_reply(&wire).expect("single copy decode");
        assert!(swizzle);
        ink_app::draw::rgba_to_bgra(&mut px);
        assert_eq!(ink_app::DrawCaptureReply { header, bgra: px }, expected);

        let bgra_meta = br#"{"seq":4,"session":9,"ok":true,"w":1,"h":1,"format":"bgra"}"#;
        let mut wire_bgra = Vec::new();
        wire_bgra.extend_from_slice(&(bgra_meta.len() as u32).to_le_bytes());
        wire_bgra.extend_from_slice(bgra_meta);
        wire_bgra.extend_from_slice(&[99, 88, 77, 255]);
        let (h2, px2, swizzle2) = prepare_draw_capture_reply(&wire_bgra).expect("bgra decode");
        assert!(!swizzle2);
        assert_eq!(
            ink_app::DrawCaptureReply { header: h2, bgra: px2 },
            ink_app::DrawCaptureReply::decode(&wire_bgra).unwrap()
        );
    }

    #[test]
    fn 퍼센트_인코딩된_한글_파일명을_복원하고_위험_문자를_제거한다() {
        let encoded = "%EC%8A%89%EC%87%BD-%EB%8B%A8%EC%B6%95%ED%82%A4.pdf";
        assert_eq!(percent_decode_utf8(encoded), "슉쇽-단축키.pdf");
        assert_eq!(sanitize_pdf_name(&percent_decode_utf8(encoded)), "슉쇽-단축키.pdf");
        assert_eq!(sanitize_pdf_name("a/b\\c:d*e?"), "abcde.pdf");
        assert_eq!(sanitize_pdf_name("///"), "shortcuts.pdf");
        assert_eq!(percent_decode_utf8("100%raw%ZZ"), "100%raw%ZZ");
    }

    #[test]
    fn 기존_json_형식_pdf_요청도_하위호환으로_추출한다() {
        let json = serde_json::json!({
            "bytes": [37, 80, 68, 70, 45, 49, 46, 55],
            "name": "내 단축키"
        });
        let (bytes, name) = extract_save_pdf_json(&json).expect("valid json payload");
        assert_eq!(&bytes, b"%PDF-1.7");
        assert_eq!(sanitize_pdf_name(&name), "내 단축키.pdf");
    }
}
