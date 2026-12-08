//! 요소(스티커·이모지·일러스트·아이콘) Tauri 커맨드.

use crate::elements::{
    asset_base_url, ElementBlobStore, ElementMetaDto, ElementSearchQuery, ElementSearchResult,
    ElementService, ElementsStatus,
};
use serde::Serialize;
use serde_json::Value;
use std::sync::Arc;
use tauri::{AppHandle, Runtime, State};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlobPutResult {
    pub asset_ref: String,
    pub url: String,
}

#[tauri::command]
pub async fn elements_status(
    svc: State<'_, Arc<ElementService>>,
) -> Result<ElementsStatus, String> {
    let svc = Arc::clone(&svc);
    tauri::async_runtime::spawn_blocking(move || svc.status())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn elements_search(
    svc: State<'_, Arc<ElementService>>,
    query: ElementSearchQuery,
) -> Result<ElementSearchResult, String> {
    let svc = Arc::clone(&svc);
    tauri::async_runtime::spawn_blocking(move || svc.search(&query))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn elements_meta(
    svc: State<'_, Arc<ElementService>>,
    id: String,
) -> Result<Option<ElementMetaDto>, String> {
    let svc = Arc::clone(&svc);
    tauri::async_runtime::spawn_blocking(move || svc.meta(&id))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn elements_blob_put<R: Runtime>(
    _app: AppHandle<R>,
    store: State<'_, Arc<ElementBlobStore>>,
    request: tauri::ipc::Request<'_>,
) -> Result<BlobPutResult, String> {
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
pub async fn elements_notices(svc: State<'_, Arc<ElementService>>) -> Result<String, String> {
    let svc = Arc::clone(&svc);
    tauri::async_runtime::spawn_blocking(move || svc.notices_text())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn elements_touch_idle(svc: State<'_, Arc<ElementService>>, open: Option<bool>) {
    svc.touch_idle(open.unwrap_or(false));
}
