use crate::island::CaptureToastState;
use crate::{adapters, tr, tr_for, Ink, APP_DIR, CAPTURE_TOAST, EVT_CAPTURE_TOAST_DIALOG};
use ink_app::{IslandEvent, IslandKind};
use serde_json::Value;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, Runtime};

pub(crate) fn output_folder<R: Runtime>(app: &AppHandle<R>) -> Option<std::path::PathBuf> {
    let configured = app.state::<Ink>().lock().settings().str("output.folder").to_string();
    if !configured.is_empty() {
        return Some(configured.into());
    }
    app.path().picture_dir().ok().map(|p| p.join(APP_DIR))
}

/// 파일이면 그 파일을 고른 채로 폴더를 연다(맥 Finder `open -R`, Windows 셸 COM 선택). 폴더면 그 폴더.
pub(crate) fn reveal_path(path: &std::path::Path) -> bool {
    if !path.is_file() {
        open_folder(path);
        return path.exists();
    }
    #[cfg(windows)]
    {
        ink_platform_windows::shell::reveal_file(path);
        true
    }
    #[cfg(not(windows))]
    {
        #[cfg(target_os = "macos")]
        let r = std::process::Command::new("open").arg("-R").arg(path).spawn();
        #[cfg(not(target_os = "macos"))]
        let r = std::process::Command::new("xdg-open").arg(path.parent().unwrap_or(path)).spawn();
        match r {
            Ok(_) => true,
            Err(e) => {
                log::warn!("reveal failed: {e}");
                false
            }
        }
    }
}

/// 파일을 그 OS의 기본 앱으로 연다.
pub(crate) fn open_file(path: &std::path::Path) {
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(path).spawn();
    #[cfg(windows)]
    let r = std::process::Command::new("explorer")
        .arg(ink_platform_windows::shell::normalize_explorer_path(path))
        .spawn();
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(path).spawn();
    if let Err(e) = r {
        log::warn!("open file failed: {e}");
    }
}

pub(crate) fn open_folder(path: &std::path::Path) {
    let _ = std::fs::create_dir_all(path);
    #[cfg(windows)]
    let res = std::process::Command::new("explorer")
        .arg(ink_platform_windows::shell::normalize_explorer_path(path))
        .spawn();
    #[cfg(target_os = "macos")]
    let res = std::process::Command::new("open").arg(path).spawn();
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let res = std::process::Command::new("xdg-open").arg(path).spawn();
    if let Err(e) = res {
        log::warn!("open folder failed: {e}");
    }
}

/// `draw_export` 머리글 → 메타(머리글 이름은 소문자, 값은 글자).
pub(crate) fn export_meta(headers: &tauri::http::HeaderMap) -> Result<ink_app::DrawExportMeta, String> {
    ink_app::DrawExportMeta::parse(|name| headers.get(name).and_then(|v| v.to_str().ok()).map(str::to_string))
}

/// 비동기 명령에서 메인 스레드 전용 작업(서비스 잠금·클립보드 핸들 등록)을 짧은 일감으로 실행하고 결과를 기다린다.
pub(crate) async fn on_main_thread<R: Runtime, T: Send + 'static>(
    app: &AppHandle<R>,
    f: impl FnOnce(&AppHandle<R>) -> T + Send + 'static,
) -> Result<T, String> {
    let (tx, mut rx) = tauri::async_runtime::channel(1);
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let _ = tx.try_send(f(&handle));
    })
    .map_err(|e| e.to_string())?;
    rx.recv().await.ok_or_else(|| "main thread dropped task".to_string())
}

pub(crate) enum PreparedExportOutput {
    Copy {
        thumb: (u32, u32, Vec<u8>),
        clipboard: Result<adapters::PreparedClipboardImage, String>,
    },
    Save {
        thumb: (u32, u32, Vec<u8>),
        // 큰 저장 대상은 상자에 담아 Windows에서 열거형 변형 크기 차이를 줄인다.
        save_target: Option<Box<ink_app::DrawSaveTarget>>,
        saved: Result<ink_app::SavedFile, String>,
    },
}

/// 작업 스레드에서 순수 픽셀 변환·PNG 인코딩·DIB 생성(또는 디스크 저장)을 수행한다(필요 시 XMP 출처 기록).
pub(crate) fn run_export_blocking_with_xmp(
    ticket: &ink_app::DrawExportTicket,
    px: Vec<u8>,
    pictures: Option<std::path::PathBuf>,
    xmp_attribution: Option<&str>,
) -> Result<PreparedExportOutput, &'static str> {
    let prep = ink_app::prepare_draw_export(ticket.meta, px)?;
    let thumb = (prep.thumb_w, prep.thumb_h, prep.thumb_bgra);
    match ticket.meta.action {
        ink_app::ExportAction::Copy => {
            let mut png = adapters::encode_png(prep.meta.w, prep.meta.h, &prep.bgra).ok();
            if let (Some(bytes), Some(attr)) = (png.as_mut(), xmp_attribution) {
                *bytes = crate::elements::xmp::inject_png_xmp(bytes, attr);
            }
            let clipboard = adapters::prepare_clipboard_image(prep.meta.w, prep.meta.h, &prep.bgra, png);
            Ok(PreparedExportOutput::Copy { thumb, clipboard })
        }
        ink_app::ExportAction::Save => {
            let mut save_target = ticket.save_target.clone();
            let saved = match (save_target.as_mut(), pictures.as_deref()) {
                (Some(target), Some(pic_dir)) => adapters::save_draw_export_blocking_with_xmp(
                    pic_dir,
                    target,
                    prep.meta.w,
                    prep.meta.h,
                    &prep.bgra,
                    xmp_attribution,
                ),
                _ => Err("missing save target".into()),
            };
            Ok(PreparedExportOutput::Save { thumb, save_target: save_target.map(Box::new), saved })
        }
        ink_app::ExportAction::SaveAs => Err("save-as requires dialog"),
    }
}

pub(crate) const PREPARED_COPY_RETRY_DELAYS_MS: &[u64] = &[20, 40, 60, 80, 100, 150, 200];

pub(crate) enum CopyAttempt<P> {
    Done(ink_app::DrawExported),
    Retry { prepared: P, thumb: (u32, u32, Vec<u8>) },
}

pub(crate) fn run_copy_attempt_on_main<P>(
    attempt: usize,
    valid: Result<(), &'static str>,
    mut prepared: P,
    thumb: (u32, u32, Vec<u8>),
    try_put: impl FnOnce(&mut P) -> Result<(), adapters::ClipboardPutError>,
    complete: impl FnOnce((u32, u32, Vec<u8>), Result<(), String>) -> ink_app::DrawExported,
) -> CopyAttempt<P> {
    if let Err(reason) = valid {
        return CopyAttempt::Done(ink_app::DrawExported::fail(reason));
    }
    match try_put(&mut prepared) {
        Ok(()) => CopyAttempt::Done(complete(thumb, Ok(()))),
        Err(adapters::ClipboardPutError::Busy) if attempt < PREPARED_COPY_RETRY_DELAYS_MS.len() => CopyAttempt::Retry { prepared, thumb },
        Err(adapters::ClipboardPutError::Busy) => CopyAttempt::Done(complete(thumb, Err("clipboard busy".into()))),
        Err(adapters::ClipboardPutError::Failed(msg)) => CopyAttempt::Done(complete(thumb, Err(msg))),
    }
}

pub(crate) async fn drive_prepared_copy<P, M, MFut, S, SFut>(
    mut prepared: P,
    mut thumb: (u32, u32, Vec<u8>),
    mut on_main: M,
    mut sleep: S,
) -> Result<ink_app::DrawExported, String>
where
    M: FnMut(usize, P, (u32, u32, Vec<u8>)) -> MFut,
    MFut: std::future::Future<Output = Result<CopyAttempt<P>, String>>,
    S: FnMut(Duration) -> SFut,
    SFut: std::future::Future<Output = ()>,
{
    for (attempt, delay_ms) in PREPARED_COPY_RETRY_DELAYS_MS
        .iter()
        .copied()
        .map(Some)
        .chain(std::iter::once(None))
        .enumerate()
    {
        match on_main(attempt, prepared, thumb).await? {
            CopyAttempt::Done(exported) => return Ok(exported),
            CopyAttempt::Retry { prepared: p, thumb: t } => {
                prepared = p;
                thumb = t;
                let Some(ms) = delay_ms else { unreachable!() };
                sleep(Duration::from_millis(ms)).await;
            }
        }
    }
    unreachable!()
}

/// 준비된 클립보드 이미지를 메인 스레드에서 등록한다.
/// 성공 또는 비-`Busy` 실패 시 같은 메인 스레드 호출·서비스 잠금 안에서 상태와 섬 알림까지 완료하고, `Busy`일 때만 밖에서 점진 대기 후 최대 7회(총 650 ms) 재시도한다.
pub(crate) async fn finish_prepared_copy<R: Runtime>(
    app: &AppHandle<R>,
    ticket: ink_app::DrawExportTicket,
    thumb: (u32, u32, Vec<u8>),
    prepared: adapters::PreparedClipboardImage,
) -> Result<ink_app::DrawExported, String> {
    drive_prepared_copy(
        prepared,
        thumb,
        move |attempt, prepared, thumb| {
            let t = ticket.clone();
            on_main_thread(app, move |h| {
                let ink = h.state::<Ink>();
                let mut s = ink.lock();
                run_copy_attempt_on_main(
                    attempt,
                    s.draw_export_valid(&t),
                    prepared,
                    thumb,
                    |p| adapters::try_put_prepared_clipboard(h, p),
                    |thumb, res| s.complete_draw_export_copy(&t, thumb, res),
                )
            })
        },
        |wait| async move {
            let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(wait)).await;
        },
    )
    .await
}

pub(crate) async fn resolve_worker_export_outcome<O, C, CFut, F, FFut>(
    worker_result: Result<Result<O, &'static str>, String>,
    on_ready: C,
    on_failure: F,
) -> Result<ink_app::DrawExported, String>
where
    C: FnOnce(O) -> CFut,
    CFut: std::future::Future<Output = Result<ink_app::DrawExported, String>>,
    F: FnOnce(String) -> FFut,
    FFut: std::future::Future<Output = Result<ink_app::DrawExported, String>>,
{
    match worker_result {
        Ok(Ok(output)) => match on_ready(output).await {
            Ok(exported) => Ok(exported),
            Err(err) => on_failure(err).await,
        },
        Ok(Err(reason)) => on_failure(reason.to_string()).await,
        Err(join_err) => on_failure(join_err).await,
    }
}

pub(crate) async fn report_draw_export_failure<R: Runtime>(
    app: &AppHandle<R>,
    ticket: Option<ink_app::DrawExportTicket>,
    action: ink_app::ExportAction,
    reason: String,
) -> Result<ink_app::DrawExported, String> {
    let r = reason.clone();
    match on_main_thread(app, move |h| {
        let ink = h.state::<Ink>();
        let mut s = ink.lock();
        match ticket.as_ref() {
            Some(t) => match action {
                ink_app::ExportAction::Copy => s.complete_draw_export_copy(t, (0, 0, Vec::new()), Err(r)),
                ink_app::ExportAction::Save => s.complete_draw_export_save(t, (0, 0, Vec::new()), Err(r)),
                ink_app::ExportAction::SaveAs => s.complete_draw_export_save_as(t, (0, 0, Vec::new()), Err(r)),
            },
            None => s.notify_draw_export_error(action, &r),
        }
    })
    .await
    {
        Ok(exported) => Ok(exported),
        Err(dispatch_err) => {
            log::error!("draw export failure notification dropped ({reason}): {dispatch_err}");
            Err(dispatch_err)
        }
    }
}

/// UTC 날짜(내보내기 파일 이름용) — 1970-01-01부터의 날 수 → 연·월·일(Hinnant).
pub(crate) fn today() -> String {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() / 86_400).unwrap_or(0) as i64;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}-{m:02}-{d:02}")
}

pub(crate) async fn export_settings<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    use tauri_plugin_dialog::DialogExt;
    let name = format!("{APP_DIR}-settings-{}.json", today());
    let dialog = app
        .dialog()
        .file()
        .add_filter(tr(app, "plugin.settings.fileFilter"), &["json"])
        .set_file_name(&name);
    let Some(picked) = tauri::async_runtime::spawn_blocking(move || dialog.blocking_save_file())
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(());
    };
    let path = picked.into_path().map_err(|e| e.to_string())?;
    let body = serde_json::to_string_pretty(&app.state::<Ink>().lock().export_file()).map_err(|e| e.to_string())?;
    let ok = tauri::async_runtime::spawn_blocking(move || ink_store::write_bytes_atomic(&path, body.as_bytes()).is_ok())
        .await
        .unwrap_or(false);
    let h = app.clone();
    app.run_on_main_thread(move || {
        let ink = h.state::<Ink>();
        let s = ink.lock();
        let lang = s.lang();
        let ev = if ok {
            IslandEvent::new(IslandKind::Result, tr_for(lang, "plugin.settings.exported"))
        } else {
            IslandEvent::new(IslandKind::Problem, tr_for(lang, "plugin.settings.exportFailed"))
        };
        s.island(ev);
    })
    .map_err(|e| e.to_string())
}

pub(crate) async fn pick_output_folder<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    use tauri_plugin_dialog::DialogExt;
    let dialog = app.dialog().file();
    let Some(picked) = tauri::async_runtime::spawn_blocking(move || dialog.blocking_pick_folder())
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(());
    };
    let path = picked.into_path().map_err(|e| e.to_string())?.to_string_lossy().into_owned();
    let _ = crate::commands::settings::update_setting_async(app, "output.folder".into(), Value::String(path)).await;
    Ok(())
}

pub(crate) async fn pick_quick_folder<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    use tauri_plugin_dialog::DialogExt;
    let dialog = app.dialog().file();
    let Some(picked) = tauri::async_runtime::spawn_blocking(move || dialog.blocking_pick_folder())
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(());
    };
    let path = picked.into_path().map_err(|e| e.to_string())?.to_string_lossy().into_owned();
    let _ = crate::commands::settings::update_setting_async(app, "capture.quickFolder".into(), Value::String(path)).await;
    Ok(())
}

pub(crate) fn quick_output_folder<R: Runtime>(app: &AppHandle<R>) -> Option<std::path::PathBuf> {
    let configured = app.state::<Ink>().lock().settings().str("capture.quickFolder").trim().to_string();
    if !configured.is_empty() {
        return Some(configured.into());
    }
    output_folder(app)
}

pub(crate) fn set_capture_toast_dialog_pause<R: Runtime>(app: &AppHandle<R>, open: bool) {
    if let Some(st) = app.try_state::<CaptureToastState>() {
        st.paused.store(open, Ordering::SeqCst);
    }
    let _ = app.emit_to(CAPTURE_TOAST, EVT_CAPTURE_TOAST_DIALOG, serde_json::json!({ "open": open }));
}

/// 다른 이름으로 저장 대화상자는 한 번에 하나만(카드 `다른 위치…`와 툴바 메뉴가 겹치지 않게).
struct SaveAsGuard<'a, R: Runtime>(&'a AppHandle<R>);

impl<'a, R: Runtime> SaveAsGuard<'a, R> {
    fn acquire(app: &'a AppHandle<R>) -> Option<Self> {
        if let Some(st) = app.try_state::<CaptureToastState>() {
            if st.save_as_open.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
                return None;
            }
        }
        Some(Self(app))
    }
}

impl<R: Runtime> Drop for SaveAsGuard<'_, R> {
    fn drop(&mut self) {
        if let Some(st) = self.0.try_state::<CaptureToastState>() {
            st.save_as_open.store(false, Ordering::SeqCst);
        }
    }
}

fn restore_draw_after_dialog<R: Runtime>(app: &AppHandle<R>, session: u64, monitor_id: u32) {
    let ink = app.state::<Ink>();
    let mut s = ink.lock();
    s.set_draw_dialog_open(None);
    if matches!(s.mode(), ink_domain::mode::Mode::Draw { session: cur, .. } if cur == session) {
        drop(s);
        if let Some(win) = app.get_webview_window(&crate::overlay::label(monitor_id)) {
            let _ = crate::overlay::show_raw(&win, true);
            crate::overlay::focus_raw(&win);
        }
    }
}

/// 판서 `다른 이름으로 저장…` 중 일시 숨긴 오버레이를 비정상 종료/패닉/조기 반환 시에도 반드시 복구한다.
struct DrawDialogRestoreGuard<'a, R: Runtime> {
    app: &'a AppHandle<R>,
    session: u64,
    monitor_id: u32,
    restored: bool,
}

impl<'a, R: Runtime> DrawDialogRestoreGuard<'a, R> {
    fn new(app: &'a AppHandle<R>, session: u64, monitor_id: u32) -> Self {
        Self { app, session, monitor_id, restored: false }
    }

    async fn restore(&mut self) {
        if self.restored {
            return;
        }
        self.restored = true;
        let session = self.session;
        let monitor_id = self.monitor_id;
        let _ = on_main_thread(self.app, move |h| restore_draw_after_dialog(h, session, monitor_id)).await;
    }
}

impl<R: Runtime> Drop for DrawDialogRestoreGuard<'_, R> {
    fn drop(&mut self) {
        if self.restored {
            return;
        }
        self.restored = true;
        let h = self.app.clone();
        let session = self.session;
        let monitor_id = self.monitor_id;
        let _ = self.app.run_on_main_thread(move || restore_draw_after_dialog(&h, session, monitor_id));
    }
}

/// 판서/확대판서/칠판 도구 막대 `다른 이름으로 저장…`.
/// 픽셀 변환 뒤 오버레이를 잠시 내려 OS 저장 대화상자를 열고, 취소/저장 완료 뒤 직전 판서 화면으로 복귀한다.
pub(crate) async fn run_draw_save_as_with_xmp<R: Runtime>(
    app: AppHandle<R>,
    ticket: ink_app::DrawExportTicket,
    px: Vec<u8>,
    xmp_attribution: Option<String>,
) -> Result<ink_app::DrawExported, String> {
    let Some(_guard) = SaveAsGuard::acquire(&app) else {
        return Ok(ink_app::DrawExported::fail("dialog open"));
    };
    let meta = ticket.meta;
    let prep_res = tauri::async_runtime::spawn_blocking(move || ink_app::prepare_draw_export(meta, px))
        .await
        .map_err(|e| format!("worker panicked: {e}"));
    let prep = match prep_res {
        Ok(Ok(p)) => p,
        Ok(Err(reason)) => return report_draw_export_failure(&app, Some(ticket), ink_app::ExportAction::SaveAs, reason.to_string()).await,
        Err(join_err) => return report_draw_export_failure(&app, Some(ticket), ink_app::ExportAction::SaveAs, join_err).await,
    };

    let t_req = ticket.clone();
    let req = on_main_thread(&app, move |h| h.state::<Ink>().lock().make_draw_save_as_request(&t_req)).await?;
    let candidates = req.candidates.clone();
    let start_dir = tauri::async_runtime::spawn_blocking(move || resolve_save_as_dir(&candidates))
        .await
        .map_err(|e| e.to_string())?;

    let target_session = ticket.session;
    let target_monitor = ticket.monitor_id;
    let hid_overlay = on_main_thread(&app, move |h| {
        let ink = h.state::<Ink>();
        let mut s = ink.lock();
        let active = matches!(s.mode(), ink_domain::mode::Mode::Draw { session, .. } if session == target_session);
        if active {
            s.set_draw_dialog_open(Some(target_session));
            s.hide_draw_covers_for_dialog();
            if let Some(win) = h.get_webview_window(&crate::overlay::label(target_monitor)) {
                let _ = crate::overlay::show_raw(&win, false);
            }
        }
        #[cfg(target_os = "macos")]
        ink_platform_macos::window::activate_app();
        active
    })
    .await?;

    let mut restore_guard = hid_overlay.then(|| DrawDialogRestoreGuard::new(&app, target_session, target_monitor));

    let path = match pick_image_save_path(&app, &req.file_name, req.opts.format, start_dir).await {
        Ok(Some(p)) => p,
        Ok(None) => {
            if let Some(g) = restore_guard.as_mut() {
                g.restore().await;
            }
            return Ok(ink_app::DrawExported { ok: false, name: None, error: Some("cancelled".into()) });
        }
        Err(e) => {
            if let Some(g) = restore_guard.as_mut() {
                g.restore().await;
            }
            return Err(e);
        }
    };

    let thumb = (prep.thumb_w, prep.thumb_h, prep.thumb_bgra);
    let bgra = prep.bgra;
    let opts = req.opts;
    let w = prep.meta.w;
    let h = prep.meta.h;
    let save_res = match tauri::async_runtime::spawn_blocking(move || {
        adapters::save_image_to_path_direct_with_xmp(&path, w, h, &bgra, &opts, xmp_attribution.as_deref())
    })
    .await
    {
        Ok(r) => r,
        Err(e) => Err(format!("save-as worker panicked: {e}")),
    };

    if let Some(g) = restore_guard.as_mut() {
        g.restore().await;
    }
    on_main_thread(&app, move |h| h.state::<Ink>().lock().complete_draw_export_save_as(&ticket, thumb, save_res)).await
}

/// 캡처 카드 `[다른 위치…]`.
pub(crate) async fn save_last_as<R: Runtime>(
    app: &AppHandle<R>,
    toast_id: Option<u64>,
    opts: Option<ink_domain::output::SaveImageOverride>,
) -> Result<(), String> {
    let Some(_guard) = SaveAsGuard::acquire(app) else { return Ok(()) };
    set_capture_toast_dialog_pause(app, true);
    let res = match on_main_thread(app, move |h| h.state::<Ink>().lock().begin_save_last_as(toast_id, opts)).await {
        Ok(Some(req)) => save_as_with_dialog(app, req).await.map(|_| ()),
        Ok(None) => Ok(()),
        Err(e) => Err(e),
    };
    set_capture_toast_dialog_pause(app, false);
    res
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum SavedOpenTarget {
    RevealFile(std::path::PathBuf),
    OpenDir(std::path::PathBuf),
}

pub(crate) fn resolve_saved_open_target(
    saved_path: Option<&std::path::Path>,
    fallback_dir: Option<&std::path::Path>,
) -> Option<SavedOpenTarget> {
    if let Some(p) = saved_path.filter(|p| !p.as_os_str().is_empty()) {
        if p.is_file() {
            return Some(SavedOpenTarget::RevealFile(p.to_path_buf()));
        }
        if p.is_dir() {
            return Some(SavedOpenTarget::OpenDir(p.to_path_buf()));
        }
        if let Some(parent) = p.parent().filter(|parent| !parent.as_os_str().is_empty() && parent.is_dir()) {
            return Some(SavedOpenTarget::OpenDir(parent.to_path_buf()));
        }
    }
    fallback_dir.map(|d| SavedOpenTarget::OpenDir(d.to_path_buf()))
}

pub(crate) fn open_saved_target(
    saved_path: Option<&std::path::Path>,
    fallback_dir: Option<&std::path::Path>,
) {
    match resolve_saved_open_target(saved_path, fallback_dir) {
        Some(SavedOpenTarget::RevealFile(p)) => {
            reveal_path(&p);
        }
        Some(SavedOpenTarget::OpenDir(d)) => open_folder(&d),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 대체_저장된_파일이_있으면_설정_폴더가_아니라_실제_저장_파일을_연다() {
        let base = std::env::temp_dir().join(format!("shookshok-export-test-{}", std::process::id()));
        let pictures = base.join("Pictures").join("Shookshok");
        let missing_usb = base.join("MissingUSB");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&pictures).unwrap();
        let saved_file = pictures.join("shot.mp4");
        std::fs::write(&saved_file, b"mp4").unwrap();

        assert_eq!(
            resolve_saved_open_target(Some(&saved_file), Some(&missing_usb)),
            Some(SavedOpenTarget::RevealFile(saved_file.clone()))
        );

        // 파일이 나중에 지워졌어도 파일명으로 폴더를 만들지 않고 실제 부모 폴더를 연다.
        std::fs::remove_file(&saved_file).unwrap();
        assert_eq!(
            resolve_saved_open_target(Some(&saved_file), Some(&missing_usb)),
            Some(SavedOpenTarget::OpenDir(pictures.clone()))
        );
        assert!(!saved_file.exists());

        // 저장된 경로 자체가 디렉터리이면 그대로 연다.
        assert_eq!(
            resolve_saved_open_target(Some(&pictures), Some(&missing_usb)),
            Some(SavedOpenTarget::OpenDir(pictures.clone()))
        );

        // 부모 폴더마저 없으면 fallback_dir로 내려간다.
        std::fs::remove_dir(&pictures).unwrap();
        assert_eq!(
            resolve_saved_open_target(Some(&saved_file), Some(&missing_usb)),
            Some(SavedOpenTarget::OpenDir(missing_usb.clone()))
        );

        // 빈 경로·None은 fallback_dir로 내려가고 둘 다 없으면 None.
        assert_eq!(
            resolve_saved_open_target(Some(std::path::Path::new("")), Some(&missing_usb)),
            Some(SavedOpenTarget::OpenDir(missing_usb.clone()))
        );
        assert_eq!(resolve_saved_open_target(None, None), None);

        let _ = std::fs::remove_dir_all(&base);
    }
}

/// 선택 툴바 `다른 이름으로 저장…`(`Notifier::request_save_as`). 서비스가 결과를 확정하고 오버레이를 닫은 뒤 부른다.
/// 취소·대화상자 실패면 결과를 미저장 카드로 남기게 서비스에 알린다(쓰기 실패는 `complete_image_save`가 처리).
pub(crate) async fn run_toolbar_save_as<R: Runtime>(app: AppHandle<R>, req: ink_app::capture::SaveAsRequest) {
    let capture_id = req.ticket.capture_id;
    let from_toast = req.ticket.is_toast_trigger;
    let picked = match SaveAsGuard::acquire(&app) {
        Some(_guard) => save_as_with_dialog(&app, req).await,
        None => Ok(false),
    };
    if let Err(e) = &picked {
        log::warn!("save-as dialog failed: {e}");
    }
    if !matches!(picked, Ok(true)) {
        let _ = on_main_thread(&app, move |h| h.state::<Ink>().lock().save_as_dismissed(capture_id, from_toast)).await;
    }
}

/// 이미지 '다른 이름으로 저장' 대화상자 → 고른 경로(취소 = `None`). 작업 스레드에서 막고 기다린다.
/// 맥은 부모 창 없이 `runModal`로 띄운다: 대화상자 플러그인의 비동기 경로는 부모가 없으면 앱의 첫 창에 시트로 붙이는데,
/// 그 창이 숨은 오버레이면 패널이 화면에 나오지 않은 채 결과만 기다렸다.
pub(crate) async fn pick_image_save_path<R: Runtime>(
    app: &AppHandle<R>,
    file_name: &str,
    format: ink_domain::output::ImageFormat,
    start_dir: Option<std::path::PathBuf>,
) -> Result<Option<String>, String> {
    #[cfg(target_os = "macos")]
    {
        let _ = (app, format);
        let name = file_name.to_string();
        let picked = tauri::async_runtime::spawn_blocking(move || {
            let mut dialog = rfd::FileDialog::new().set_file_name(&name).add_filter("Image", &["png", "jpg", "jpeg", "webp"]);
            if let Some(dir) = start_dir {
                dialog = dialog.set_directory(dir);
            }
            dialog.save_file()
        })
        .await
        .map_err(|e| e.to_string())?;
        Ok(picked.map(|p| p.to_string_lossy().into_owned()))
    }
    #[cfg(not(target_os = "macos"))]
    {
        #[cfg(windows)]
        use ink_domain::output::ImageFormat;
        use tauri_plugin_dialog::DialogExt;
        let mut dialog = app.dialog().file().set_file_name(file_name);
        #[cfg(windows)]
        {
            let ordered = match format {
                ImageFormat::Png => [("PNG", &["png"][..]), ("JPEG", &["jpg", "jpeg"]), ("WebP", &["webp"])],
                ImageFormat::Jpg => [("JPEG", &["jpg", "jpeg"][..]), ("PNG", &["png"]), ("WebP", &["webp"])],
                ImageFormat::Webp => [("WebP", &["webp"][..]), ("PNG", &["png"]), ("JPEG", &["jpg", "jpeg"])],
            };
            for (label, exts) in ordered {
                dialog = dialog.add_filter(label, exts);
            }
        }
        #[cfg(not(windows))]
        {
            let _ = format;
            dialog = dialog.add_filter("Image", &["png", "jpg", "jpeg", "webp"]);
        }
        if let Some(dir) = start_dir {
            dialog = dialog.set_directory(dir);
        }
        let picked = tauri::async_runtime::spawn_blocking(move || dialog.blocking_save_file())
            .await
            .map_err(|e| e.to_string())?;
        match picked {
            None => Ok(None),
            Some(p) => p.into_path().map(|p| Some(p.to_string_lossy().into_owned())).map_err(|e| e.to_string()),
        }
    }
}

/// 시작 폴더를 정하고 OS 저장 대화상자를 연다. 고르면 그 경로에 쓰고 `complete_image_save`로 돌려준 뒤 `Ok(true)`,
/// 취소면 `Ok(false)`.
async fn save_as_with_dialog<R: Runtime>(app: &AppHandle<R>, req: ink_app::capture::SaveAsRequest) -> Result<bool, String> {
    let ink_app::capture::SaveAsRequest {
        mut ticket,
        file_name,
        candidates,
    } = req;
    let seq = ticket.seq.take();
    // 시작 폴더와 비어 있는 파일명을 함께 찾는다. 보호 폴더의 접근 허가는 저장 패널에 맡긴다.
    let (start_dir, file_name) = tauri::async_runtime::spawn_blocking(move || {
        let dir = resolve_save_as_dir(&candidates);
        let file_name = match (seq, dir.as_deref().filter(|p| !skip_probe(p))) {
            (Some(spec), Some(dir)) => {
                let (stem, _) = spec.resolve(|name| dir.join(name).exists());
                format!("{stem}.{}", spec.ext)
            }
            _ => file_name,
        };
        (dir, file_name)
    })
    .await
    .map_err(|e| e.to_string())?;
    // 맥: 전체 화면 오버레이를 막 닫은 직후라 패널이 다른 앱 뒤에 깔리지 않게 앱을 앞으로
    #[cfg(target_os = "macos")]
    let _ = on_main_thread(app, |_| {
        ink_platform_macos::window::activate_app();
    })
    .await;
    let Some(path) = pick_image_save_path(app, &file_name, ticket.opts.format, start_dir).await? else {
        return Ok(false);
    };
    let t_ticket = ticket.clone();
    let save_res = match tauri::async_runtime::spawn_blocking(move || adapters::run_image_save_to_path_blocking(&path, &t_ticket)).await {
        Ok(r) => r,
        Err(e) => Err(format!("save-as worker panicked: {e}")),
    };
    on_main_thread(app, move |h| h.state::<Ink>().lock().complete_image_save(ticket, save_res)).await?;
    Ok(true)
}

/// 다른 이름으로 저장 시작 폴더: 후보(기억 폴더 → 지정 폴더(날짜 하위) → 지정 폴더)에서 있는 첫 폴더,
/// 없으면 그 후보들의 가장 가까운 있는 상위 폴더(드라이브·볼륨 루트 제외), 끝내 없으면 `None`(OS 최근 위치).
fn resolve_save_as_dir(candidates: &[String]) -> Option<std::path::PathBuf> {
    use std::path::{Path, PathBuf};
    for c in candidates {
        let p = PathBuf::from(c);
        if !p.is_absolute() {
            continue;
        }
        if skip_probe(&p) || p.is_dir() {
            return Some(p);
        }
    }
    for c in candidates {
        let mut cur = Path::new(c).parent();
        while let Some(p) = cur {
            if p.parent().is_none() || !p.is_absolute() {
                break;
            }
            if !skip_probe(p) && p.is_dir() {
                return Some(p.to_path_buf());
            }
            cur = p.parent();
        }
    }
    None
}

/// macOS 개인정보 보호(TCC)가 지키는 위치(데스크탑·문서·다운로드·iCloud Drive·외장/네트워크 볼륨)는 존재 확인만으로도
/// "파일 접근 허용" 묻기 창이 저장 패널보다 먼저 뜰 수 있다 → 확인하지 않고 그대로 패널에 넘긴다
/// (없는 폴더면 패널이 최근 위치로 연다). 앱이 샌드박스가 아니라 경로 문자열 기억으로 충분하다 — 샌드박스를 켜면
/// 보안 범위 북마크로 바꿔야 한다.
#[cfg(target_os = "macos")]
fn skip_probe(p: &std::path::Path) -> bool {
    if p.starts_with("/Volumes") {
        return true;
    }
    let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) else { return false };
    ["Desktop", "Documents", "Downloads", "Library/Mobile Documents"]
        .iter()
        .any(|d| p.starts_with(home.join(d)))
}

#[cfg(not(target_os = "macos"))]
fn skip_probe(_p: &std::path::Path) -> bool {
    false
}

#[cfg(test)]
mod save_as_dir_tests {
    use super::resolve_save_as_dir;

    #[test]
    fn 있는_첫_후보_없으면_가까운_상위_폴더에서_연다() {
        let root = std::env::temp_dir().join(format!("shookshok-saveas-{}", std::process::id()));
        let existing = root.join("picked");
        std::fs::create_dir_all(&existing).unwrap();
        let s = |p: &std::path::Path| p.to_string_lossy().into_owned();
        let missing = root.join("gone").join("deeper");
        // 기억 폴더가 사라졌으면 다음 후보(지정 폴더)
        assert_eq!(resolve_save_as_dir(&[s(&missing), s(&existing)]), Some(existing.clone()));
        // 모든 후보가 없으면 첫 후보의 가장 가까운 있는 상위 폴더
        assert_eq!(resolve_save_as_dir(&[s(&missing)]), Some(root.clone()));
        // 상대 경로·빈 후보는 쓰지 않는다
        assert_eq!(resolve_save_as_dir(&["relative/dir".into()]), None);
        assert_eq!(resolve_save_as_dir(&[]), None);
        let _ = std::fs::remove_dir_all(&root);
    }
}
