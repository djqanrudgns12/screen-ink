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
        saved: Result<ink_app::SavedFile, String>,
    },
}

/// 작업 스레드에서 순수 픽셀 변환·PNG 인코딩·DIB 생성(또는 디스크 저장)을 수행한다.
pub(crate) fn run_export_blocking(
    ticket: &ink_app::DrawExportTicket,
    px: Vec<u8>,
    pictures: Option<std::path::PathBuf>,
) -> Result<PreparedExportOutput, &'static str> {
    let prep = ink_app::prepare_draw_export(ticket.meta, px)?;
    let thumb = (prep.thumb_w, prep.thumb_h, prep.thumb_bgra);
    match ticket.meta.action {
        ink_app::ExportAction::Copy => {
            let png = adapters::encode_png(prep.meta.w, prep.meta.h, &prep.bgra).ok();
            let clipboard = adapters::prepare_clipboard_image(prep.meta.w, prep.meta.h, &prep.bgra, png);
            Ok(PreparedExportOutput::Copy { thumb, clipboard })
        }
        ink_app::ExportAction::Save => {
            let saved = match (ticket.save_target.as_ref(), pictures.as_deref()) {
                (Some(target), Some(pic_dir)) => adapters::encode_image(prep.meta.w, prep.meta.h, &prep.bgra, &target.opts, true)
                    .and_then(|enc| adapters::save_image_bytes(pic_dir, &target.folder, &target.stem, enc.format.ext(), target.date_dir.as_deref(), &enc.bytes)),
                _ => Err("missing save target".into()),
            };
            Ok(PreparedExportOutput::Save { thumb, saved })
        }
    }
}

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
        Err(adapters::ClipboardPutError::Busy) if attempt < 3 => CopyAttempt::Retry { prepared, thumb },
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
    S: FnMut() -> SFut,
    SFut: std::future::Future<Output = ()>,
{
    for attempt in 0..4 {
        match on_main(attempt, prepared, thumb).await? {
            CopyAttempt::Done(exported) => return Ok(exported),
            CopyAttempt::Retry { prepared: p, thumb: t } => {
                prepared = p;
                thumb = t;
                sleep().await;
            }
        }
    }
    unreachable!()
}

/// 준비된 클립보드 이미지를 메인 스레드에서 등록한다.
/// 성공 또는 비-`Busy` 실패 시 같은 메인 스레드 호출·서비스 잠금 안에서 상태와 섬 알림까지 완료하고, `Busy`일 때만 밖에서 50 ms 대기 후 최대 3회 재시도한다.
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
        || async {
            let _ = tauri::async_runtime::spawn_blocking(|| std::thread::sleep(Duration::from_millis(50))).await;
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

pub(crate) async fn save_last_as<R: Runtime>(
    app: &AppHandle<R>,
    toast_id: Option<u64>,
    opts: Option<ink_domain::output::SaveImageOverride>,
) -> Result<(), String> {
    #[cfg(windows)]
    use ink_domain::output::ImageFormat;
    use tauri_plugin_dialog::DialogExt;
    if let Some(st) = app.try_state::<CaptureToastState>() {
        if st.save_as_open.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
            return Ok(());
        }
    }
    struct SaveAsGuard<'a, R: Runtime>(&'a AppHandle<R>);
    impl<R: Runtime> Drop for SaveAsGuard<'_, R> {
        fn drop(&mut self) {
            if let Some(st) = self.0.try_state::<CaptureToastState>() {
                st.save_as_open.store(false, Ordering::SeqCst);
            }
        }
    }
    let _guard = SaveAsGuard(app);
    set_capture_toast_dialog_pause(app, true);
    let ticket_opt = on_main_thread(app, move |h| h.state::<Ink>().lock().begin_save_last_as(toast_id, opts)).await;
    let res = match ticket_opt {
        Ok(Some((ticket, folder, file_name))) => {
            let mut dialog = app.dialog().file().set_file_name(&file_name);
            #[cfg(windows)]
            {
                let ordered = match ticket.opts.format {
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
                dialog = dialog.add_filter("Image", &["png", "jpg", "jpeg", "webp"]);
            }
            let dir_path = if !folder.trim().is_empty() && std::path::Path::new(&folder).is_dir() {
                Some(std::path::PathBuf::from(&folder))
            } else {
                output_folder(app).filter(|p| p.is_dir())
            };
            if let Some(dir) = dir_path {
                dialog = dialog.set_directory(dir);
            }
            if let Some(picked) = tauri::async_runtime::spawn_blocking(move || dialog.blocking_save_file())
                .await
                .map_err(|e| e.to_string())?
            {
                match picked.into_path() {
                    Ok(p) => {
                        let path = p.to_string_lossy().into_owned();
                        let t_ticket = ticket.clone();
                        let save_res = match tauri::async_runtime::spawn_blocking(move || {
                            adapters::run_image_save_to_path_blocking(&path, &t_ticket)
                        })
                        .await
                        {
                            Ok(r) => r,
                            Err(e) => Err(format!("save-as worker panicked: {e}")),
                        };
                        on_main_thread(app, move |h| h.state::<Ink>().lock().complete_image_save(ticket, save_res))
                            .await
                            .map(|_| ())
                    }
                    Err(e) => Err(e.to_string()),
                }
            } else {
                Ok(())
            }
        }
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
