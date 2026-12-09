use crate::clipboard_vault::{
    self, VaultCopyResult, VaultSnapshot,
};
use tauri::{AppHandle, Manager, Runtime};

pub(crate) fn is_allowed_vault_window(label: &str) -> bool {
    label == clipboard_vault::CLIPBOARD || label == crate::SETTINGS
}

pub(crate) fn is_allowed_vault_widget_window(label: &str) -> bool {
    label == clipboard_vault::CLIPBOARD
}

fn ensure_vault_window<R: Runtime>(window: &tauri::WebviewWindow<R>) -> Result<(), String> {
    if is_allowed_vault_window(window.label()) {
        Ok(())
    } else {
        Err("unauthorized window".into())
    }
}

fn ensure_vault_widget_window<R: Runtime>(window: &tauri::WebviewWindow<R>) -> Result<(), String> {
    if is_allowed_vault_widget_window(window.label()) {
        Ok(())
    } else {
        Err("unauthorized window".into())
    }
}

async fn run_snapshot_blocking(
    op: &'static str,
    task: impl FnOnce() -> VaultSnapshot + Send + 'static,
) -> VaultSnapshot {
    tauri::async_runtime::spawn_blocking(task)
        .await
        .unwrap_or_else(|e| {
            log::warn!("{op} spawn_blocking failed: {e}");
            clipboard_vault::empty_snapshot()
        })
}

#[tauri::command]
pub async fn vault_list<R: Runtime>(
    window: tauri::WebviewWindow<R>,
    app: AppHandle<R>,
) -> Result<VaultSnapshot, String> {
    ensure_vault_window(&window)?;
    Ok(run_snapshot_blocking("vault_list", move || clipboard_vault::list_snapshot(&app)).await)
}

#[tauri::command]
pub async fn vault_copy<R: Runtime>(
    window: tauri::WebviewWindow<R>,
    app: AppHandle<R>,
    id: String,
    from_widget: bool,
) -> Result<VaultCopyResult, String> {
    ensure_vault_window(&window)?;
    tauri::async_runtime::spawn_blocking(move || clipboard_vault::copy_entry(&app, &id, from_widget))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn vault_toggle_pin<R: Runtime>(
    window: tauri::WebviewWindow<R>,
    app: AppHandle<R>,
    id: String,
) -> Result<VaultSnapshot, String> {
    ensure_vault_window(&window)?;
    Ok(run_snapshot_blocking("vault_toggle_pin", move || clipboard_vault::toggle_pin(&app, &id)).await)
}

#[tauri::command]
pub async fn vault_delete<R: Runtime>(
    window: tauri::WebviewWindow<R>,
    app: AppHandle<R>,
    id: String,
) -> Result<VaultSnapshot, String> {
    ensure_vault_window(&window)?;
    Ok(run_snapshot_blocking("vault_delete", move || clipboard_vault::delete_entry(&app, &id)).await)
}

#[tauri::command]
pub async fn vault_clear<R: Runtime>(
    window: tauri::WebviewWindow<R>,
    app: AppHandle<R>,
    include_pinned: bool,
) -> Result<VaultSnapshot, String> {
    ensure_vault_window(&window)?;
    Ok(run_snapshot_blocking("vault_clear", move || {
        clipboard_vault::clear_entries(&app, include_pinned)
    })
    .await)
}

#[tauri::command]
pub async fn vault_pause<R: Runtime>(
    window: tauri::WebviewWindow<R>,
    app: AppHandle<R>,
    mode: String,
) -> Result<VaultSnapshot, String> {
    ensure_vault_window(&window)?;
    Ok(run_snapshot_blocking("vault_pause", move || clipboard_vault::set_pause(&app, &mode)).await)
}

#[tauri::command]
pub async fn vault_action<R: Runtime>(
    window: tauri::WebviewWindow<R>,
    app: AppHandle<R>,
    id: String,
    action: String,
) -> Result<(), String> {
    ensure_vault_window(&window)?;
    tauri::async_runtime::spawn_blocking(move || clipboard_vault::run_action(&app, &id, &action))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn vault_open_settings<R: Runtime>(
    window: tauri::WebviewWindow<R>,
    app: AppHandle<R>,
) -> Result<(), String> {
    ensure_vault_widget_window(&window)?;
    clipboard_vault::open_settings(&app);
    Ok(())
}

#[tauri::command]
pub fn vault_close<R: Runtime>(
    window: tauri::WebviewWindow<R>,
    app: AppHandle<R>,
) -> Result<(), String> {
    ensure_vault_widget_window(&window)?;
    clipboard_vault::hide_window(&app);
    Ok(())
}

#[tauri::command]
pub fn vault_set_blur_guard<R: Runtime>(
    window: tauri::WebviewWindow<R>,
    app: AppHandle<R>,
    active: bool,
) -> Result<(), String> {
    ensure_vault_widget_window(&window)?;
    if let Some(mgr) = app.try_state::<std::sync::Arc<clipboard_vault::VaultManager>>() {
        mgr.set_blur_guard(active);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 워커_패닉이나_조인_실패_시_패닉하지_않고_빈_스냅샷을_반환한다() {
        let snap = tauri::async_runtime::block_on(run_snapshot_blocking("vault_toggle_pin", || {
            panic!("simulated blocking worker panic");
        }));
        assert!(snap.entries.is_empty());
        assert_eq!(snap.total_bytes, 0);
        assert_eq!(snap.pinned_count, 0);
        assert_eq!(snap.max_items, ink_domain::vault::DEFAULT_MAX_ITEMS);
    }

    #[test]
    fn 보관함_명령은_허용된_창_라벨만_통과시키고_그_외_창은_거부한다() {
        assert!(is_allowed_vault_window(clipboard_vault::CLIPBOARD));
        assert!(is_allowed_vault_window(crate::SETTINGS));
        for denied in [crate::POPOVER, crate::ISLAND, crate::WIZARD, "ink-overlay-0", "ink-pin-1", "ink-timer-1", "other"] {
            assert!(!is_allowed_vault_window(denied), "unexpected allow for {denied}");
        }

        assert!(is_allowed_vault_widget_window(clipboard_vault::CLIPBOARD));
        for denied in [crate::SETTINGS, crate::POPOVER, crate::ISLAND, "ink-overlay-0", "ink-pin-1"] {
            assert!(!is_allowed_vault_widget_window(denied), "unexpected widget allow for {denied}");
        }

        let app = tauri::test::mock_app();
        let h = app.handle().clone();
        let clipboard_win = tauri::WebviewWindowBuilder::new(&app, clipboard_vault::CLIPBOARD, Default::default())
            .build()
            .unwrap();
        let settings_win = tauri::WebviewWindowBuilder::new(&app, crate::SETTINGS, Default::default())
            .build()
            .unwrap();
        let island_win = tauri::WebviewWindowBuilder::new(&app, crate::ISLAND, Default::default())
            .build()
            .unwrap();
        let overlay_win = tauri::WebviewWindowBuilder::new(&app, "ink-overlay-0", Default::default())
            .build()
            .unwrap();

        tauri::async_runtime::block_on(async move {
            // 비허용 창에서는 모든 보관함 명령이 즉시 거부된다
            for bad in [&island_win, &overlay_win] {
                assert_eq!(vault_list(bad.clone(), h.clone()).await.unwrap_err(), "unauthorized window");
                assert_eq!(vault_copy(bad.clone(), h.clone(), "id".into(), false).await.unwrap_err(), "unauthorized window");
                assert_eq!(vault_toggle_pin(bad.clone(), h.clone(), "id".into()).await.unwrap_err(), "unauthorized window");
                assert_eq!(vault_delete(bad.clone(), h.clone(), "id".into()).await.unwrap_err(), "unauthorized window");
                assert_eq!(vault_clear(bad.clone(), h.clone(), false).await.unwrap_err(), "unauthorized window");
                assert_eq!(vault_pause(bad.clone(), h.clone(), "resume".into()).await.unwrap_err(), "unauthorized window");
                assert_eq!(vault_action(bad.clone(), h.clone(), "id".into(), "saveFile".into()).await.unwrap_err(), "unauthorized window");
                assert_eq!(vault_action(bad.clone(), h.clone(), "".into(), "openDir".into()).await.unwrap_err(), "unauthorized window");
                assert_eq!(vault_open_settings(bad.clone(), h.clone()).unwrap_err(), "unauthorized window");
                assert_eq!(vault_close(bad.clone(), h.clone()).unwrap_err(), "unauthorized window");
                assert_eq!(vault_set_blur_guard(bad.clone(), h.clone(), true).unwrap_err(), "unauthorized window");
            }

            // 설정 창은 위젯 전용 명령은 거부되고 일반 보관함 명령은 가드를 통과한다
            assert_eq!(vault_open_settings(settings_win.clone(), h.clone()).unwrap_err(), "unauthorized window");
            assert_eq!(vault_close(settings_win.clone(), h.clone()).unwrap_err(), "unauthorized window");
            assert_eq!(vault_set_blur_guard(settings_win.clone(), h.clone(), true).unwrap_err(), "unauthorized window");
            assert!(vault_list(settings_win.clone(), h.clone()).await.is_ok());
            assert!(vault_toggle_pin(settings_win.clone(), h.clone(), "id".into()).await.is_ok());
            assert!(vault_delete(settings_win.clone(), h.clone(), "id".into()).await.is_ok());
            assert!(vault_clear(settings_win.clone(), h.clone(), false).await.is_ok());
            assert!(vault_pause(settings_win.clone(), h.clone(), "resume".into()).await.is_ok());
            assert_ne!(
                vault_copy(settings_win.clone(), h.clone(), "id".into(), false).await.unwrap_err(),
                "unauthorized window"
            );
            assert_ne!(
                vault_action(settings_win.clone(), h.clone(), "".into(), "openDir".into()).await.unwrap_err(),
                "unauthorized window"
            );
            assert_ne!(
                vault_action(settings_win, h.clone(), "id".into(), "saveFile".into()).await.unwrap_err(),
                "unauthorized window"
            );

            // 클립보드 위젯 창은 모든 보관함 명령의 창 가드를 통과한다
            assert!(vault_list(clipboard_win.clone(), h.clone()).await.is_ok());
            assert!(vault_set_blur_guard(clipboard_win.clone(), h.clone(), false).is_ok());
            assert!(vault_close(clipboard_win, h).is_ok());
        });
    }
}
