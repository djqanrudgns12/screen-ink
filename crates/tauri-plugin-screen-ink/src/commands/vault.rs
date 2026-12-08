use crate::clipboard_vault::{
    self, VaultCopyResult, VaultSnapshot,
};
use tauri::{AppHandle, Manager, Runtime};

#[tauri::command]
pub async fn vault_list<R: Runtime>(app: AppHandle<R>) -> VaultSnapshot {
    tauri::async_runtime::spawn_blocking(move || clipboard_vault::list_snapshot(&app))
        .await
        .unwrap_or_else(|_| VaultSnapshot {
            enabled: true,
            paused: false,
            paused_until: None,
            pause_indefinite: false,
            access_denied: false,
            total_bytes: 0,
            max_bytes: ink_domain::vault::DEFAULT_MAX_BYTES,
            max_items: ink_domain::vault::DEFAULT_MAX_ITEMS,
            pinned_count: 0,
            auto_paste: false,
            retention: ink_domain::vault::VaultRetention::Session,
            entries: Vec::new(),
        })
}

#[tauri::command]
pub async fn vault_copy<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    from_widget: bool,
) -> Result<VaultCopyResult, String> {
    tauri::async_runtime::spawn_blocking(move || clipboard_vault::copy_entry(&app, &id, from_widget))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn vault_toggle_pin<R: Runtime>(app: AppHandle<R>, id: String) -> VaultSnapshot {
    tauri::async_runtime::spawn_blocking(move || clipboard_vault::toggle_pin(&app, &id))
        .await
        .unwrap_or_else(|_| unreachable!("vault_toggle_pin spawn_blocking failed"))
}

#[tauri::command]
pub async fn vault_delete<R: Runtime>(app: AppHandle<R>, id: String) -> VaultSnapshot {
    tauri::async_runtime::spawn_blocking(move || clipboard_vault::delete_entry(&app, &id))
        .await
        .unwrap_or_else(|_| unreachable!("vault_delete spawn_blocking failed"))
}

#[tauri::command]
pub async fn vault_clear<R: Runtime>(app: AppHandle<R>, include_pinned: bool) -> VaultSnapshot {
    tauri::async_runtime::spawn_blocking(move || clipboard_vault::clear_entries(&app, include_pinned))
        .await
        .unwrap_or_else(|_| unreachable!("vault_clear spawn_blocking failed"))
}

#[tauri::command]
pub async fn vault_pause<R: Runtime>(app: AppHandle<R>, mode: String) -> VaultSnapshot {
    tauri::async_runtime::spawn_blocking(move || clipboard_vault::set_pause(&app, &mode))
        .await
        .unwrap_or_else(|_| unreachable!("vault_pause spawn_blocking failed"))
}

#[tauri::command]
pub async fn vault_action<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    action: String,
) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || clipboard_vault::run_action(&app, &id, &action))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn vault_open_settings<R: Runtime>(app: AppHandle<R>) {
    clipboard_vault::open_settings(&app);
}

#[tauri::command]
pub fn vault_close<R: Runtime>(app: AppHandle<R>) {
    clipboard_vault::hide_window(&app);
}

#[tauri::command]
pub fn vault_set_blur_guard<R: Runtime>(app: AppHandle<R>, active: bool) {
    if let Some(mgr) = app.try_state::<std::sync::Arc<clipboard_vault::VaultManager>>() {
        mgr.set_blur_guard(active);
    }
}
