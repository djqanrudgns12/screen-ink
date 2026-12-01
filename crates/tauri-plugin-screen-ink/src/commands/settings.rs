use crate::export::output_folder;
use crate::setup::sync_autostart;
#[cfg(any(windows, target_os = "macos"))]
use crate::setup::LAST_THEME_DARK;
use crate::{adapters, lang_of, telemetry, timer, tr_for, update, Ink};
#[cfg(any(windows, target_os = "macos"))]
use crate::chrome;
use ink_app::{ImportPreview, InkState, PreviewResult, SetShortcutResult, UpdateResult};
use ink_domain::i18n::Lang;
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Manager, Runtime, State};

#[tauri::command]
pub fn get_state(ink: State<'_, Ink>) -> InkState {
    ink.lock().state()
}

pub(crate) fn sync_runtime_toggles<R: Runtime>(app: &AppHandle<R>, old_auto: bool, new_auto: bool, old_tel: bool, new_tel: bool) {
    if old_auto != new_auto {
        update::set_auto_enabled(app, new_auto);
    }
    if old_tel != new_tel {
        if let Some(t) = app.try_state::<Arc<telemetry::NativeTelemetry>>() {
            t.set_enabled(new_tel);
        }
    }
}

#[tauri::command]
pub async fn get_storage_stats<R: Runtime>(app: AppHandle<R>) -> adapters::StorageStats {
    let dir = output_folder(&app).unwrap_or_else(|| adapters::pictures_dir(&app));
    tauri::async_runtime::spawn_blocking(move || adapters::scan_storage_stats(&dir))
        .await
        .unwrap_or_default()
}

#[tauri::command]
pub fn update_setting<R: Runtime>(app: AppHandle<R>, ink: State<'_, Ink>, path: String, value: Value) -> UpdateResult {
    if ink_domain::settings::is_internal_runtime_key(&path) {
        return UpdateResult {
            ok: false,
            error: Some("내부 업데이트 운영 설정은 직접 수정할 수 없어요".into()),
            state: ink.lock().state(),
        };
    }
    let (old_auto, old_tel, mut r, new_auto, new_tel) = {
        let mut s = ink.lock();
        let old_auto = s.settings().bool("update.auto");
        let old_tel = s.settings().bool("telemetry.enabled");
        let r = s.update_setting(&path, &value);
        let new_auto = s.settings().bool("update.auto");
        let new_tel = s.settings().bool("telemetry.enabled");
        (old_auto, old_tel, r, new_auto, new_tel)
    };
    if r.ok && path == "general.autostart" {
        sync_autostart(&app, value.as_bool().unwrap_or(false));
        r.state = ink.lock().state();
    } else if r.ok && path == "timer.excludeFromCapture" {
        timer::apply_capture_exclude_all(&app, value.as_bool().unwrap_or(false));
    } else if r.ok && path == "general.theme" {
        #[cfg(any(windows, target_os = "macos"))]
        LAST_THEME_DARK.store(i8::from(chrome::resolve_dark(&r.state.theme)), std::sync::atomic::Ordering::SeqCst);
    }
    if r.ok {
        sync_runtime_toggles(&app, old_auto, new_auto, old_tel, new_tel);
    }
    r
}

#[tauri::command]
pub fn preview_shortcut(ink: State<'_, Ink>, id: String, combo: String) -> PreviewResult {
    ink.lock().preview_shortcut(&id, &combo)
}

#[tauri::command]
pub fn set_shortcut(ink: State<'_, Ink>, id: String, combo: String) -> SetShortcutResult {
    ink.lock().set_shortcut(&id, &combo)
}

#[tauri::command]
pub fn reset_shortcut_group(ink: State<'_, Ink>, group: String) -> InkState {
    ink.lock().reset_shortcut_group(&group)
}

#[tauri::command]
pub fn undo<R: Runtime>(app: AppHandle<R>, ink: State<'_, Ink>) -> UpdateResult {
    let (old_auto, old_tel, r, new_auto, new_tel) = {
        let mut s = ink.lock();
        let old_auto = s.settings().bool("update.auto");
        let old_tel = s.settings().bool("telemetry.enabled");
        let r = s.undo();
        let new_auto = s.settings().bool("update.auto");
        let new_tel = s.settings().bool("telemetry.enabled");
        (old_auto, old_tel, r, new_auto, new_tel)
    };
    if r.ok {
        sync_runtime_toggles(&app, old_auto, new_auto, old_tel, new_tel);
    }
    r
}

#[tauri::command]
pub fn set_hotkeys_enabled(ink: State<'_, Ink>, enabled: bool) -> InkState {
    ink.lock().set_hotkeys_enabled(enabled)
}

/// 단축키 녹화가 이 시간보다 길면 전역 키를 되살린다(R2-KEY-REC-2 — 웹뷰가 끝을 못 알려도 갇히지 않게).
const SHORTCUT_CAPTURE_LIMIT: Duration = Duration::from_secs(20);
/// 녹화 세대 — 새 녹화가 시작되면 지난 시간 제한은 무시된다.
static SHORTCUT_CAPTURE_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// 설정 › 단축키 녹화 칸이 키를 받는 동안 전역 키를 조용히 푼다(true) / 다시 등록한다(false).
#[tauri::command]
pub fn shortcut_capture<R: Runtime>(app: AppHandle<R>, ink: State<'_, Ink>, active: bool) {
    use std::sync::atomic::Ordering;
    let gen = SHORTCUT_CAPTURE_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    if !active {
        ink.lock().end_shortcut_capture();
        update::set_shortcut_capture(&app, false);
        return;
    }
    ink.lock().begin_shortcut_capture();
    update::set_shortcut_capture(&app, true);
    std::thread::spawn(move || {
        std::thread::sleep(SHORTCUT_CAPTURE_LIMIT);
        if SHORTCUT_CAPTURE_GEN.load(Ordering::SeqCst) != gen {
            return;
        }
        let h = app.clone();
        let _ = app.run_on_main_thread(move || {
            if SHORTCUT_CAPTURE_GEN.load(Ordering::SeqCst) != gen {
                return;
            }
            let mut restored = false;
            if let Some(ink) = h.try_state::<Ink>() {
                let mut ink = ink.lock();
                if ink.capturing_shortcut() {
                    log::info!("shortcut capture timed out — hotkeys restored");
                    ink.end_shortcut_capture();
                    restored = true;
                }
            }
            if restored {
                update::set_shortcut_capture(&h, false);
            }
        });
    });
}

#[tauri::command]
pub fn reset_all<R: Runtime>(app: AppHandle<R>, ink: State<'_, Ink>) -> InkState {
    let (old_auto, old_tel, state, new_auto, new_tel) = {
        let mut s = ink.lock();
        let old_auto = s.settings().bool("update.auto");
        let old_tel = s.settings().bool("telemetry.enabled");
        let state = s.reset_all();
        let new_auto = s.settings().bool("update.auto");
        let new_tel = s.settings().bool("telemetry.enabled");
        (old_auto, old_tel, state, new_auto, new_tel)
    };
    sync_runtime_toggles(&app, old_auto, new_auto, old_tel, new_tel);
    state
}

/// 이 컴퓨터 글꼴 집 이름(글자 도구 글꼴 고르기 R2-TXT-4) — 이름만, 화면에만(로그·파일에 쓰지 않는다).
/// 맥 = `NSFontManager.availableFontFamilies`, Windows = 레지스트리 글꼴 목록에서 집 이름만. 숨은 글꼴(`.`으로 시작)은 뺀다.
#[tauri::command]
pub async fn system_fonts<R: Runtime>(app: AppHandle<R>) -> Vec<String> {
    #[cfg(target_os = "macos")]
    {
        let (tx, mut rx) = tauri::async_runtime::channel::<Vec<String>>(1);
        let _ = app.run_on_main_thread(move || {
            let _ = tx.try_send(ink_platform_macos::fonts::families());
        });
        let mut v = tokio::time::timeout(Duration::from_secs(3), rx.recv())
            .await
            .ok()
            .flatten()
            .unwrap_or_default();
        tidy_font_names(&mut v);
        v
    }
    #[cfg(windows)]
    {
        let _ = app;
        tauri::async_runtime::spawn_blocking(|| {
            let mut v = windows_font_families();
            tidy_font_names(&mut v);
            v
        })
        .await
        .unwrap_or_default()
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = app;
        Vec::new()
    }
}

/// 정렬·중복 제거·숨은 글꼴 빼기.
pub(crate) fn tidy_font_names(v: &mut Vec<String>) {
    v.retain(|n| !n.is_empty() && !n.starts_with('.') && !n.starts_with('#'));
    v.sort_by_key(|n| n.to_lowercase());
    v.dedup();
}

#[derive(serde::Serialize)]
pub struct AudioInput {
    id: String,
    label: String,
}

fn platform_audio_inputs() -> Vec<(String, String)> {
    #[cfg(windows)]
    {
        ink_platform_windows::microphone::inputs().unwrap_or_default()
    }
    #[cfg(target_os = "macos")]
    {
        ink_platform_macos::recorder::audio_inputs()
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        Vec::new()
    }
}

/// 이 컴퓨터 마이크 장치 목록(설정 › 녹화). `Ink.lock()` 없이 OS 장치 열거를 수행한다(B-05 · C2-14).
#[tauri::command]
pub async fn audio_inputs<R: Runtime>(_app: AppHandle<R>) -> Vec<AudioInput> {
    tauri::async_runtime::spawn_blocking(platform_audio_inputs)
        .await
        .unwrap_or_default()
        .into_iter()
        .map(|(id, label)| AudioInput { id, label })
        .collect()
}

/// `HKLM\…\Fonts` 값 이름("Malgun Gothic Bold (TrueType)", "Segoe UI & Segoe UI Semilight (TrueType)")에서 집 이름만.
#[cfg(any(windows, test))]
pub(crate) fn windows_family_names(value_name: &str) -> Vec<String> {
    const STYLES: [&str; 12] = [" Bold Italic", " Bold", " Italic", " Semibold", " SemiBold", " Semilight", " Light", " Black", " ExtraLight", " Regular", " Medium", " Oblique"];
    let mut out = Vec::new();
    let name = value_name.split(" (").next().unwrap_or(value_name);
    for part in name.split(" & ") {
        let mut family = part.trim();
        for style in STYLES {
            if let Some(base) = family.strip_suffix(style) {
                family = base;
            }
        }
        if !family.is_empty() {
            out.push(family.to_owned());
        }
    }
    out
}

#[cfg(windows)]
fn windows_font_families() -> Vec<String> {
    use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, REG_SZ};
    use winreg::RegKey;
    let mut all = Vec::new();
    for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        let Ok(key) = RegKey::predef(root).open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts") else { continue };
        for (name, value) in key.enum_values().flatten() {
            if value.vtype == REG_SZ {
                all.extend(windows_family_names(&name));
            }
        }
    }
    all
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPick {
    /// 사용자가 파일 고르기를 취소함
    cancelled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    #[serde(flatten)]
    preview: Option<ImportPreview>,
}

fn read_json_file(path: &std::path::Path, lang: Lang) -> Result<Value, String> {
    let bytes = std::fs::read(path).map_err(|_| tr_for(lang, "plugin.settings.readError"))?;
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&bytes);
    serde_json::from_slice(bytes).map_err(|_| tr_for(lang, "error.settings.notSettings"))
}

/// 가져오기 1단계: 파일 고르기 → 무엇이 바뀌는지(시트). 저장은 하지 않는다.
#[tauri::command]
pub async fn preview_import<R: Runtime>(app: AppHandle<R>) -> Result<ImportPick, String> {
    use tauri_plugin_dialog::DialogExt;
    let lang = lang_of(&app);
    let dialog = app.dialog().file().add_filter(tr_for(lang, "plugin.settings.fileFilter"), &["json"]);
    let Some(picked) = tauri::async_runtime::spawn_blocking(move || dialog.blocking_pick_file())
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(ImportPick { cancelled: true, path: None, preview: None });
    };
    let path = picked.into_path().map_err(|e| e.to_string())?;
    let path_for_read = path.clone();
    let read_res = tauri::async_runtime::spawn_blocking(move || read_json_file(&path_for_read, lang))
        .await
        .map_err(|e| e.to_string())?;
    let preview = match read_res {
        Ok(file) => app.state::<Ink>().lock().preview_import(&file),
        Err(e) => ImportPreview { ok: false, error: Some(e), changes: vec![], warnings: vec![] },
    };
    Ok(ImportPick { cancelled: false, path: Some(path.to_string_lossy().into_owned()), preview: Some(preview) })
}

/// 가져오기 2단계: 시트에서 [가져오기]를 눌렀을 때.
#[tauri::command]
pub fn apply_import<R: Runtime>(app: AppHandle<R>, ink: State<'_, Ink>, path: String) -> UpdateResult {
    let lang = ink.lock().lang();
    match read_json_file(std::path::Path::new(&path), lang) {
        Ok(file) => {
            let (old_auto, old_tel, r, new_auto, new_tel) = {
                let mut s = ink.lock();
                let old_auto = s.settings().bool("update.auto");
                let old_tel = s.settings().bool("telemetry.enabled");
                let r = s.apply_import(&file);
                let new_auto = s.settings().bool("update.auto");
                let new_tel = s.settings().bool("telemetry.enabled");
                (old_auto, old_tel, r, new_auto, new_tel)
            };
            if r.ok {
                sync_runtime_toggles(&app, old_auto, new_auto, old_tel, new_tel);
            }
            r
        }
        Err(e) => UpdateResult { ok: false, error: Some(e), state: ink.lock().state() },
    }
}
