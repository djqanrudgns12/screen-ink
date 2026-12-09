//! 요소(스티커·이모지·일러스트·아이콘) Tauri 커맨드.

use crate::elements::{
    asset_base_url, ElementBlobStore, ElementMetaDto, ElementSearchQuery, ElementSearchResult,
    ElementService, ElementsStatus,
};
use serde::Serialize;
use serde_json::Value;
use std::sync::Arc;
use tauri::{Runtime, State};

pub(crate) fn is_allowed_elements_overlay_window(label: &str) -> bool {
    crate::overlay::monitor_of(label).is_some()
}

pub(crate) fn is_allowed_elements_notices_window(label: &str) -> bool {
    label == crate::SETTINGS
}

fn ensure_elements_overlay_window<R: Runtime>(window: &tauri::WebviewWindow<R>) -> Result<(), String> {
    if is_allowed_elements_overlay_window(window.label()) {
        Ok(())
    } else {
        Err("unauthorized window".into())
    }
}

fn ensure_elements_notices_window<R: Runtime>(window: &tauri::WebviewWindow<R>) -> Result<(), String> {
    if is_allowed_elements_notices_window(window.label()) {
        Ok(())
    } else {
        Err("unauthorized window".into())
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlobPutResult {
    pub asset_ref: String,
    pub url: String,
}

#[tauri::command]
pub async fn elements_status<R: Runtime>(
    window: tauri::WebviewWindow<R>,
    svc: State<'_, Arc<ElementService>>,
) -> Result<ElementsStatus, String> {
    ensure_elements_overlay_window(&window)?;
    let svc = Arc::clone(&svc);
    tauri::async_runtime::spawn_blocking(move || svc.status())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn elements_search<R: Runtime>(
    window: tauri::WebviewWindow<R>,
    svc: State<'_, Arc<ElementService>>,
    query: ElementSearchQuery,
) -> Result<ElementSearchResult, String> {
    ensure_elements_overlay_window(&window)?;
    let svc = Arc::clone(&svc);
    tauri::async_runtime::spawn_blocking(move || svc.search(&query))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn elements_meta<R: Runtime>(
    window: tauri::WebviewWindow<R>,
    svc: State<'_, Arc<ElementService>>,
    id: String,
) -> Result<Option<ElementMetaDto>, String> {
    ensure_elements_overlay_window(&window)?;
    let svc = Arc::clone(&svc);
    tauri::async_runtime::spawn_blocking(move || svc.meta(&id))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn elements_blob_put<R: Runtime>(
    window: tauri::WebviewWindow<R>,
    store: State<'_, Arc<ElementBlobStore>>,
    request: tauri::ipc::Request<'_>,
) -> Result<BlobPutResult, String> {
    ensure_elements_overlay_window(&window)?;
    let asset_ref = match request.body() {
        tauri::ipc::InvokeBody::Raw(raw) => {
            let ct = request
                .headers()
                .get("x-ink-mime")
                .or_else(|| request.headers().get("x-ink-content-type"))
                .and_then(|v| v.to_str().ok())
                .unwrap_or("image/png");
            store.put(raw, ct)?
        }
        tauri::ipc::InvokeBody::Json(Value::Object(obj)) => {
            let bytes = obj
                .get("bytes")
                .and_then(Value::as_array)
                .ok_or_else(|| "missing bytes array".to_string())?
                .iter()
                .map(|v| v.as_u64().and_then(|n| u8::try_from(n).ok()))
                .collect::<Option<Vec<u8>>>()
                .ok_or_else(|| "invalid byte array".to_string())?;
            let ct = obj
                .get("contentType")
                .or_else(|| obj.get("mime"))
                .and_then(Value::as_str)
                .unwrap_or("image/png");
            store.put(&bytes, ct)?
        }
        _ => return Err("elements_blob_put expects raw bytes or JSON { bytes, mime }".into()),
    };
    let hash = asset_ref.strip_prefix("sha256:").unwrap_or(&asset_ref);
    let url = format!("{}/blob/{hash}", asset_base_url());
    Ok(BlobPutResult { asset_ref, url })
}

#[tauri::command]
pub async fn elements_notices<R: Runtime>(
    window: tauri::WebviewWindow<R>,
    svc: State<'_, Arc<ElementService>>,
) -> Result<String, String> {
    ensure_elements_notices_window(&window)?;
    let svc = Arc::clone(&svc);
    tauri::async_runtime::spawn_blocking(move || svc.notices_text())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn elements_touch_idle<R: Runtime>(
    window: tauri::WebviewWindow<R>,
    svc: State<'_, Arc<ElementService>>,
    open: Option<bool>,
) -> Result<(), String> {
    ensure_elements_overlay_window(&window)?;
    svc.touch_idle(open.unwrap_or(false));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tauri::Manager;

    #[test]
    fn 요소_명령은_오버레이와_설정_창을_구분해_비허용_창을_거부한다() {
        assert!(is_allowed_elements_overlay_window("ink-overlay-0"));
        assert!(is_allowed_elements_overlay_window("ink-overlay-2"));
        for denied in [crate::SETTINGS, crate::POPOVER, crate::ISLAND, "ink-clipboard", "ink-pin-1", "ink-overlay-bad"] {
            assert!(!is_allowed_elements_overlay_window(denied), "unexpected overlay allow for {denied}");
        }

        assert!(is_allowed_elements_notices_window(crate::SETTINGS));
        for denied in ["ink-overlay-0", crate::POPOVER, crate::ISLAND, "ink-clipboard"] {
            assert!(!is_allowed_elements_notices_window(denied), "unexpected notices allow for {denied}");
        }

        let dir = std::env::temp_dir().join(format!("shookshok-elements-cmd-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let app = tauri::test::mock_app();
        app.manage(Arc::new(ElementService::new(dir.clone())));
        let svc = app.state::<Arc<ElementService>>();

        let overlay_win = tauri::WebviewWindowBuilder::new(&app, "ink-overlay-0", Default::default())
            .build()
            .unwrap();
        let settings_win = tauri::WebviewWindowBuilder::new(&app, crate::SETTINGS, Default::default())
            .build()
            .unwrap();
        let clipboard_win = tauri::WebviewWindowBuilder::new(&app, crate::clipboard_vault::CLIPBOARD, Default::default())
            .build()
            .unwrap();
        let bad_overlay_win = tauri::WebviewWindowBuilder::new(&app, "ink-overlay-bad", Default::default())
            .build()
            .unwrap();

        tauri::async_runtime::block_on(async {
            for bad in [&settings_win, &clipboard_win, &bad_overlay_win] {
                assert_eq!(elements_status(bad.clone(), svc.clone()).await.unwrap_err(), "unauthorized window");
                assert_eq!(
                    elements_search(bad.clone(), svc.clone(), ElementSearchQuery::default()).await.unwrap_err(),
                    "unauthorized window"
                );
                assert_eq!(elements_meta(bad.clone(), svc.clone(), "star".into()).await.unwrap_err(), "unauthorized window");
                assert_eq!(elements_touch_idle(bad.clone(), svc.clone(), Some(true)).unwrap_err(), "unauthorized window");
            }

            assert!(elements_status(overlay_win.clone(), svc.clone()).await.is_ok());
            assert!(elements_search(overlay_win.clone(), svc.clone(), ElementSearchQuery::default()).await.is_ok());
            assert!(elements_meta(overlay_win.clone(), svc.clone(), "star".into()).await.is_ok());
            assert!(elements_touch_idle(overlay_win.clone(), svc.clone(), Some(false)).is_ok());

            for bad in [&overlay_win, &clipboard_win] {
                assert_eq!(elements_notices(bad.clone(), svc.clone()).await.unwrap_err(), "unauthorized window");
            }
            assert!(elements_notices(settings_win.clone(), svc.clone()).await.is_ok());
        });
        let _ = std::fs::remove_dir_all(&dir);
    }
}
