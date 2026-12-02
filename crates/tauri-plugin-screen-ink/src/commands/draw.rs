use crate::export::{
    export_meta, finish_prepared_copy, on_main_thread, output_folder,
    report_draw_export_failure, resolve_worker_export_outcome, run_export_blocking,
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

/// 화면이 만든 PDF(내 단축키 한 장, R2-PDF)를 저장 대화상자로 받아 쓴다. 이름은 화면이 정하고(경로 글자는 지움),
/// 기본 위치는 저장 폴더. 저장하면 섬 + [열기]. 취소하면 아무 일도 없다.
#[tauri::command]
pub async fn save_pdf<R: Runtime>(app: AppHandle<R>, bytes: Vec<u8>, name: String) -> Result<bool, String> {
    use tauri_plugin_dialog::DialogExt;
    if !bytes.starts_with(b"%PDF-") {
        return Err("not a pdf".into());
    }
    let safe: String = name.chars().filter(|c| !matches!(c, '/' | '\\' | ':' | '\0')).take(120).collect();
    let safe = if safe.to_ascii_lowercase().ends_with(".pdf") { safe } else { format!("{safe}.pdf") };
    let mut dialog = app.dialog().file().add_filter(tr(&app, "file.pdf.filter"), &["pdf"]).set_file_name(&safe);
    if let Some(dir) = output_folder(&app) {
        let _ = std::fs::create_dir_all(&dir);
        dialog = dialog.set_directory(dir);
    }
    let Some(picked) = tauri::async_runtime::spawn_blocking(move || dialog.blocking_save_file())
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(false);
    };
    let path = picked.into_path().map_err(|e| e.to_string())?;
    let path_for_write = path.clone();
    let ok = tauri::async_runtime::spawn_blocking(move || std::fs::write(&path_for_write, &bytes).is_ok())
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
#[tauri::command]
pub fn draw_finish(ink: State<'_, Ink>, payload: ink_app::DrawFinish, summary: Option<Value>) {
    ink.lock().draw_finish_with_summary(payload, summary);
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
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err("draw_export expects raw bytes".into());
    };
    let byte_len = bytes.len();
    let px = bytes.clone();

    let ticket = match on_main_thread(&app, move |h| h.state::<Ink>().lock().begin_draw_export(meta, byte_len)).await {
        Ok(Ok(t)) => t,
        Ok(Err(failed)) => return Ok(failed),
        Err(e) => return report_draw_export_failure(&app, None, meta.action, format!("main thread: {e}")).await,
    };

    if meta.action == ink_app::ExportAction::Copy {
        let handle = app.clone();
        let work_ticket = ticket.clone();
        let result = app.state::<adapters::ClipboardWorker>().draw_copy(move || {
            let output = run_export_blocking(&work_ticket, px, None);
            tauri::async_runtime::block_on(finish_export(handle, work_ticket, Ok(output)))
        }).await;
        return match result {
            Ok(completed) => completed,
            Err(e) => report_draw_export_failure(&app, Some(ticket), meta.action, e).await,
        };
    }
    let pictures = Some(adapters::pictures_dir(&app));
    let ticket_for_worker = ticket.clone();
    let worker_res = tauri::async_runtime::spawn_blocking(move || run_export_blocking(&ticket_for_worker, px, pictures))
        .await
        .map_err(|e| format!("worker panicked: {e}"));
    finish_export(app, ticket, worker_res).await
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
                PreparedExportOutput::Save { thumb, saved } => {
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
