use crate::clipboard_vault::{
    self, VaultCopyResult, VaultSnapshot,
};
use tauri::{AppHandle, Manager, Runtime};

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
pub async fn vault_list<R: Runtime>(app: AppHandle<R>) -> VaultSnapshot {
    run_snapshot_blocking("vault_list", move || clipboard_vault::list_snapshot(&app)).await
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
    run_snapshot_blocking("vault_toggle_pin", move || clipboard_vault::toggle_pin(&app, &id)).await
}

#[tauri::command]
pub async fn vault_delete<R: Runtime>(app: AppHandle<R>, id: String) -> VaultSnapshot {
    run_snapshot_blocking("vault_delete", move || clipboard_vault::delete_entry(&app, &id)).await
}

#[tauri::command]
pub async fn vault_clear<R: Runtime>(app: AppHandle<R>, include_pinned: bool) -> VaultSnapshot {
    run_snapshot_blocking("vault_clear", move || {
        clipboard_vault::clear_entries(&app, include_pinned)
    })
    .await
}

#[tauri::command]
pub async fn vault_pause<R: Runtime>(app: AppHandle<R>, mode: String) -> VaultSnapshot {
    run_snapshot_blocking("vault_pause", move || clipboard_vault::set_pause(&app, &mode)).await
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
        assert_eq!(snap.max_bytes, ink_domain::vault::DEFAULT_MAX_BYTES);
    }
}
