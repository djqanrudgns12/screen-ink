use crate::export::{on_main_thread, output_folder};
use crate::setup::sync_autostart;
#[cfg(any(windows, target_os = "macos"))]
use crate::setup::LAST_THEME_DARK;
use crate::{adapters, lang_of, telemetry, timer, tr_for, update, Ink};
#[cfg(any(windows, target_os = "macos"))]
use crate::chrome;
use ink_app::{
    ApplyImportStep, ImportPreview, InkState, PreviewResult, ResetAllStep, ResetShortcutGroupStep,
    SetShortcutResult, SetShortcutStep, SettingUpdateStep, StoreError, UndoStep, UpdateResult,
};
use ink_domain::i18n::Lang;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Manager, Runtime, State};

#[tauri::command]
pub fn get_state(ink: State<'_, Ink>) -> InkState {
    ink.lock().state()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RuntimeSettingsSnapshot {
    pub(crate) update_auto: bool,
    pub(crate) telemetry_enabled: bool,
    pub(crate) autostart: bool,
    pub(crate) timer_exclude: bool,
    pub(crate) theme: String,
}

impl RuntimeSettingsSnapshot {
    pub(crate) fn capture(svc: &ink_app::InkService) -> Self {
        let s = svc.settings();
        Self {
            update_auto: s.bool("update.auto"),
            telemetry_enabled: s.bool("telemetry.enabled"),
            autostart: s.bool("general.autostart"),
            timer_exclude: s.bool("timer.excludeFromCapture"),
            theme: s.str("general.theme").to_string(),
        }
    }

    /// 서비스 잠금 안에서 수집 동의를 반영해 이전 명령이 새 선택을 덮지 않게 한다.
    pub(crate) fn after_edit<R: Runtime>(&self, app: &AppHandle<R>, svc: &ink_app::InkService, ok: bool, explicit_telemetry: bool) -> Self {
        let after = Self::capture(svc);
        if ok && (explicit_telemetry || self.telemetry_enabled != after.telemetry_enabled) {
            if let Some(t) = app.try_state::<Arc<telemetry::NativeTelemetry>>() {
                t.set_enabled(after.telemetry_enabled);
            }
        }
        after
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SideEffectPlan {
    pub(crate) autostart: Option<bool>,
    pub(crate) timer_exclude_from_capture: Option<bool>,
    pub(crate) theme: Option<String>,
    pub(crate) update_auto: Option<bool>,
    pub(crate) telemetry_enabled: Option<bool>,
}

/// 전후 스냅샷에서 OS에 다시 반영할 항목만 고른다(같으면 건드리지 않는다).
pub(crate) fn plan_runtime_side_effects(before: &RuntimeSettingsSnapshot, after: &RuntimeSettingsSnapshot) -> SideEffectPlan {
    SideEffectPlan {
        autostart: (before.autostart != after.autostart).then_some(after.autostart),
        timer_exclude_from_capture: (before.timer_exclude != after.timer_exclude).then_some(after.timer_exclude),
        theme: (before.theme != after.theme).then(|| after.theme.clone()),
        update_auto: (before.update_auto != after.update_auto).then_some(after.update_auto),
        telemetry_enabled: (before.telemetry_enabled != after.telemetry_enabled).then_some(after.telemetry_enabled),
    }
}

/// 설정 변경(`update_setting`, `undo`, `reset_all`, `apply_import`) 전후 스냅샷을 비교해
/// OS 자동 실행·타이머 캡처 제외·테마 캐시·자동 업데이트를 반영한다(통계 동의는 `after_edit`이 잠금 안에서 반영).
/// 반환값이 `true`이면 `sync_autostart`가 실행되어 `autostart_notice`가 갱신됐을 수 있다. 서비스 잠금 밖에서 부른다.
pub(crate) fn sync_runtime_toggles<R: Runtime>(
    app: &AppHandle<R>,
    before: &RuntimeSettingsSnapshot,
    after: &RuntimeSettingsSnapshot,
    force_autostart: bool,
) -> bool {
    let plan = plan_runtime_side_effects(before, after);
    let mut autostart_synced = false;
    if force_autostart || plan.autostart.is_some() {
        sync_autostart(app, false);
        autostart_synced = true;
    }
    if let Some(on) = plan.timer_exclude_from_capture {
        timer::apply_capture_exclude_all(app, on);
    }
    if let Some(ref theme) = plan.theme {
        #[cfg(any(windows, target_os = "macos"))]
        LAST_THEME_DARK.store(i8::from(chrome::resolve_dark(theme)), std::sync::atomic::Ordering::SeqCst);
        #[cfg(not(any(windows, target_os = "macos")))]
        let _ = theme;
    }
    if let Some(on) = plan.update_auto {
        update::set_auto_enabled(app, on);
    }
    autostart_synced
}

static LAST_PREVIEWED_IMPORT_PATH: Mutex<Option<PathBuf>> = Mutex::new(None);

fn normalize_import_path(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

fn record_approved_import_path_in(slot: &Mutex<Option<PathBuf>>, path: &Path) {
    *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(normalize_import_path(path));
}

pub(crate) fn verify_approved_import_path_in(slot: &Mutex<Option<PathBuf>>, raw_path: &str, lang: Lang) -> Result<PathBuf, String> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() {
        return Err(tr_for(lang, "plugin.settings.readError"));
    }
    let req = normalize_import_path(Path::new(trimmed));
    let approved = slot.lock().unwrap_or_else(|e| e.into_inner()).clone();
    match approved {
        Some(expected) if expected == req => Ok(req),
        _ => Err(tr_for(lang, "plugin.settings.readError")),
    }
}

fn clear_approved_import_path_in(slot: &Mutex<Option<PathBuf>>) {
    *slot.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

#[tauri::command]
pub async fn get_storage_stats<R: Runtime>(app: AppHandle<R>) -> adapters::StorageStats {
    let dir = output_folder(&app).unwrap_or_else(|| adapters::pictures_dir(&app));
    tauri::async_runtime::spawn_blocking(move || adapters::scan_storage_stats(&dir))
        .await
        .unwrap_or_default()
}

pub(crate) async fn wait_store_ack(mut rx: tauri::async_runtime::Receiver<Result<(), StoreError>>) -> Result<(), StoreError> {
    rx.recv()
        .await
        .unwrap_or_else(|| Err(StoreError::Io("store worker closed".into())))
}

pub(crate) async fn update_setting_async<R: Runtime>(app: &AppHandle<R>, path: String, value: Value) -> Result<UpdateResult, String> {
    if ink_domain::settings::is_internal_runtime_key(&path) {
        let state = on_main_thread(app, |h| h.state::<Ink>().lock().state()).await?;
        return Ok(UpdateResult {
            ok: false,
            error: Some("내부 업데이트 운영 설정은 직접 수정할 수 없어요".into()),
            state,
        });
    }
    let (tx, rx) = tauri::async_runtime::channel(1);
    let path_begin = path.clone();
    let explicit_telemetry = path == "telemetry.enabled";
    let (before, step) = on_main_thread(app, move |h| {
        let ink = h.state::<Ink>();
        let mut s = ink.lock();
        let before = RuntimeSettingsSnapshot::capture(&s);
        let step = s.begin_update_setting_with_ack(&path_begin, &value, Box::new(move |res| {
            let _ = tx.try_send(res);
        }));
        (before, step)
    })
    .await?;

    let b = before.clone();
    let (mut r, after) = match step {
        SettingUpdateStep::Done(r) => {
            let ok = r.ok;
            let after = on_main_thread(app, move |h| b.after_edit(h, &h.state::<Ink>().lock(), ok, explicit_telemetry)).await?;
            (*r, after)
        }
        SettingUpdateStep::Pending(pending) => {
            let write_res = wait_store_ack(rx).await;
            on_main_thread(app, move |h| {
                let ink = h.state::<Ink>();
                let mut s = ink.lock();
                let r = s.finish_update_setting(pending, write_res);
                let after = b.after_edit(h, &s, r.ok, explicit_telemetry);
                (r, after)
            })
            .await?
        }
    };

    if r.ok && sync_runtime_toggles(app, &before, &after, path == "general.autostart") {
        r.state = on_main_thread(app, |h| h.state::<Ink>().lock().state()).await?;
    }
    Ok(r)
}

#[tauri::command]
pub async fn update_setting<R: Runtime>(app: AppHandle<R>, path: String, value: Value) -> Result<UpdateResult, String> {
    update_setting_async(&app, path, value).await
}

#[tauri::command]
pub fn preview_shortcut(ink: State<'_, Ink>, id: String, combo: String) -> PreviewResult {
    ink.lock().preview_shortcut(&id, &combo)
}

#[tauri::command]
pub async fn set_shortcut<R: Runtime>(app: AppHandle<R>, id: String, combo: String) -> Result<SetShortcutResult, String> {
    let (tx, rx) = tauri::async_runtime::channel(1);
    let step = on_main_thread(&app, move |h| {
        h.state::<Ink>().lock().begin_set_shortcut_with_ack(&id, &combo, Box::new(move |res| {
            let _ = tx.try_send(res);
        }))
    })
    .await?;
    match step {
        SetShortcutStep::Done(r) => Ok(r),
        SetShortcutStep::Pending(pending) => {
            let write_res = wait_store_ack(rx).await;
            on_main_thread(&app, move |h| h.state::<Ink>().lock().finish_set_shortcut(pending, write_res)).await
        }
    }
}

#[tauri::command]
pub async fn reset_shortcut_group<R: Runtime>(app: AppHandle<R>, group: String) -> Result<InkState, String> {
    let (tx, rx) = tauri::async_runtime::channel(1);
    let step = on_main_thread(&app, move |h| {
        h.state::<Ink>().lock().begin_reset_shortcut_group_with_ack(&group, Box::new(move |res| {
            let _ = tx.try_send(res);
        }))
    })
    .await?;
    match step {
        ResetShortcutGroupStep::Done(s) => Ok(*s),
        ResetShortcutGroupStep::Pending(pending) => {
            let write_res = wait_store_ack(rx).await;
            on_main_thread(&app, move |h| h.state::<Ink>().lock().finish_reset_shortcut_group(pending, write_res)).await
        }
    }
}

pub(crate) async fn undo_async<R: Runtime>(app: &AppHandle<R>) -> Result<UpdateResult, String> {
    let (tx, rx) = tauri::async_runtime::channel(1);
    let (before, step) = on_main_thread(app, move |h| {
        let ink = h.state::<Ink>();
        let mut s = ink.lock();
        let before = RuntimeSettingsSnapshot::capture(&s);
        let step = s.begin_undo_with_ack(Box::new(move |res| {
            let _ = tx.try_send(res);
        }));
        (before, step)
    })
    .await?;
    let b = before.clone();
    let (mut r, after) = match step {
        UndoStep::Done(r) => {
            let ok = r.ok;
            let after = on_main_thread(app, move |h| b.after_edit(h, &h.state::<Ink>().lock(), ok, false)).await?;
            (*r, after)
        }
        UndoStep::Pending(pending) => {
            let write_res = wait_store_ack(rx).await;
            on_main_thread(app, move |h| {
                let ink = h.state::<Ink>();
                let mut s = ink.lock();
                let r = s.finish_undo(pending, write_res);
                let after = b.after_edit(h, &s, r.ok, false);
                (r, after)
            })
            .await?
        }
    };
    if r.ok && sync_runtime_toggles(app, &before, &after, false) {
        r.state = on_main_thread(app, |h| h.state::<Ink>().lock().state()).await?;
    }
    Ok(r)
}

#[tauri::command]
pub async fn undo<R: Runtime>(app: AppHandle<R>) -> Result<UpdateResult, String> {
    undo_async(&app).await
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
pub async fn reset_all<R: Runtime>(app: AppHandle<R>) -> Result<InkState, String> {
    let (tx, rx) = tauri::async_runtime::channel(1);
    let (before, step) = on_main_thread(&app, move |h| {
        let ink = h.state::<Ink>();
        let mut s = ink.lock();
        let before = RuntimeSettingsSnapshot::capture(&s);
        let step = s.begin_reset_all_with_ack(Box::new(move |res| {
            let _ = tx.try_send(res);
        }));
        (before, step)
    })
    .await?;
    let b = before.clone();
    let (mut state, after) = match step {
        ResetAllStep::Done(state) => {
            let after = on_main_thread(&app, move |h| b.after_edit(h, &h.state::<Ink>().lock(), true, false)).await?;
            (*state, after)
        }
        ResetAllStep::Pending(pending) => {
            let write_res = wait_store_ack(rx).await;
            on_main_thread(&app, move |h| {
                let ink = h.state::<Ink>();
                let mut s = ink.lock();
                let state = s.finish_reset_all(pending, write_res);
                let after = b.after_edit(h, &s, true, false);
                (state, after)
            })
            .await?
        }
    };
    if sync_runtime_toggles(&app, &before, &after, false) {
        state = on_main_thread(&app, |h| h.state::<Ink>().lock().state()).await?;
    }
    Ok(state)
}

/// 이 컴퓨터 글꼴 집 이름(글자 도구 글꼴 고르기 R2-TXT-4) — 이름만, 화면에만(로그·파일에 쓰지 않는다).
/// 맥 = `NSFontManager.availableFontFamilies`, Windows = 레지스트리 글꼴 목록에서 집 이름만. 숨은 글꼴(`.`으로 시작)은 뺀다.
#[tauri::command]
pub async fn system_fonts<R: Runtime>(app: AppHandle<R>) -> Vec<String> {
    #[cfg(target_os = "macos")]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        let _ = app.run_on_main_thread(move || {
            let _ = tx.send(ink_platform_macos::fonts::families());
        });
        let mut v = rx.recv_timeout(Duration::from_secs(3)).unwrap_or_default();
        tidy_font_names(&mut v);
        v
    }
    #[cfg(windows)]
    {
        let _ = app;
        let mut v = tauri::async_runtime::spawn_blocking(windows_font_families)
            .await
            .unwrap_or_default();
        tidy_font_names(&mut v);
        v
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

/// 이 컴퓨터 마이크 장치 목록(설정 › 녹화). 이름만 화면에 쓰고 로그·기록에 남기지 않는다.
/// 블루투스·USB 오디오 드라이버 열거 중 메인 스레드나 `Ink::lock()`을 막지 않도록 잠금 밖 워커에서 직접 조회한다.
#[tauri::command]
pub async fn audio_inputs() -> Result<Vec<AudioInput>, String> {
    let raw: Vec<(String, String)> = tauri::async_runtime::spawn_blocking(|| {
        #[cfg(windows)]
        {
            ink_platform_windows::microphone::list_input_devices()
        }
        #[cfg(target_os = "macos")]
        {
            ink_platform_macos::recorder::list_input_devices()
        }
        #[cfg(all(not(windows), not(target_os = "macos")))]
        {
            Vec::new()
        }
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(raw.into_iter().map(|(id, label)| AudioInput { id, label }).collect())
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
        Ok(file) => {
            let p = app.state::<Ink>().lock().preview_import(&file);
            if p.ok {
                record_approved_import_path_in(&LAST_PREVIEWED_IMPORT_PATH, &path);
            } else {
                clear_approved_import_path_in(&LAST_PREVIEWED_IMPORT_PATH);
            }
            p
        }
        Err(e) => {
            clear_approved_import_path_in(&LAST_PREVIEWED_IMPORT_PATH);
            ImportPreview { ok: false, error: Some(e), changes: vec![], warnings: vec![] }
        }
    };
    Ok(ImportPick { cancelled: false, path: Some(path.to_string_lossy().into_owned()), preview: Some(preview) })
}

/// 가져오기 2단계: 시트에서 [가져오기]를 눌렀을 때.
#[tauri::command]
pub async fn apply_import<R: Runtime>(app: AppHandle<R>, path: String) -> Result<UpdateResult, String> {
    let lang = on_main_thread(&app, |h| h.state::<Ink>().lock().lang()).await?;
    let path_buf = match verify_approved_import_path_in(&LAST_PREVIEWED_IMPORT_PATH, &path, lang) {
        Ok(p) => p,
        Err(e) => {
            let state = on_main_thread(&app, |h| h.state::<Ink>().lock().state()).await?;
            return Ok(UpdateResult { ok: false, error: Some(e), state });
        }
    };
    let read_res = tauri::async_runtime::spawn_blocking(move || read_json_file(&path_buf, lang))
        .await
        .map_err(|e| e.to_string())?;
    let file = match read_res {
        Ok(file) => file,
        Err(e) => {
            let state = on_main_thread(&app, |h| h.state::<Ink>().lock().state()).await?;
            return Ok(UpdateResult { ok: false, error: Some(e), state });
        }
    };
    let (tx, rx) = tauri::async_runtime::channel(1);
    let (before, step) = on_main_thread(&app, move |h| {
        let ink = h.state::<Ink>();
        let mut s = ink.lock();
        let before = RuntimeSettingsSnapshot::capture(&s);
        let step = s.begin_apply_import_with_ack(&file, Box::new(move |res| {
            let _ = tx.try_send(res);
        }));
        (before, step)
    })
    .await?;
    let b = before.clone();
    let (mut r, after) = match step {
        ApplyImportStep::Done(r) => {
            let ok = r.ok;
            let after = on_main_thread(&app, move |h| b.after_edit(h, &h.state::<Ink>().lock(), ok, false)).await?;
            (*r, after)
        }
        ApplyImportStep::Pending(pending) => {
            let write_res = wait_store_ack(rx).await;
            on_main_thread(&app, move |h| {
                let ink = h.state::<Ink>();
                let mut s = ink.lock();
                let r = s.finish_apply_import(pending, write_res);
                let after = b.after_edit(h, &s, r.ok, false);
                (r, after)
            })
            .await?
        }
    };
    if r.ok {
        clear_approved_import_path_in(&LAST_PREVIEWED_IMPORT_PATH);
        if sync_runtime_toggles(&app, &before, &after, false) {
            r.state = on_main_thread(&app, |h| h.state::<Ink>().lock().state()).await?;
        }
    }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime_side_effects_계획은_변경된_5종만_포함한다() {
        let before = RuntimeSettingsSnapshot {
            autostart: false,
            timer_exclude: false,
            theme: "system".into(),
            update_auto: true,
            telemetry_enabled: false,
        };
        let after = RuntimeSettingsSnapshot {
            autostart: true,
            timer_exclude: true,
            theme: "dark".into(),
            update_auto: false,
            telemetry_enabled: true,
        };
        let plan = plan_runtime_side_effects(&before, &after);
        assert_eq!(
            plan,
            SideEffectPlan {
                autostart: Some(true),
                timer_exclude_from_capture: Some(true),
                theme: Some("dark".into()),
                update_auto: Some(false),
                telemetry_enabled: Some(true),
            }
        );
        assert_eq!(plan_runtime_side_effects(&before, &before), SideEffectPlan::default());
    }

    #[test]
    fn 미승인_import_경로는_거부하고_승인된_경로만_허용한다() {
        let slot: Mutex<Option<PathBuf>> = Mutex::new(None);
        let dir = std::env::temp_dir();
        let allowed = dir.join("shookshok-import-allowed.json");
        let denied = dir.join("shookshok-import-denied.json");
        let _ = std::fs::write(&allowed, b"{}");
        let _ = std::fs::write(&denied, b"{}");

        assert!(verify_approved_import_path_in(&slot, &allowed.to_string_lossy(), Lang::Ko).is_err());

        record_approved_import_path_in(&slot, &allowed);
        assert!(verify_approved_import_path_in(&slot, &denied.to_string_lossy(), Lang::Ko).is_err());
        assert!(verify_approved_import_path_in(&slot, &allowed.to_string_lossy(), Lang::Ko).is_ok());

        clear_approved_import_path_in(&slot);
        assert!(verify_approved_import_path_in(&slot, &allowed.to_string_lossy(), Lang::Ko).is_err());

        let _ = std::fs::remove_file(&allowed);
        let _ = std::fs::remove_file(&denied);
    }
}
