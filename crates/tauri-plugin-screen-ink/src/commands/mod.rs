pub mod capture;
pub mod diagnostics;
pub mod draw;
pub mod elements;
pub mod pin;
pub mod settings;
pub mod update;
pub mod vault;
pub mod zoom;

/// 구독이 끝난 창에만 현재 내용을 보낸다. 열기·이동·닫기와 같은 메인 스레드에서 순서를 보장한다.
#[tauri::command]
pub async fn window_content_ready<R: tauri::Runtime>(
    window: tauri::WebviewWindow<R>,
    app: tauri::AppHandle<R>,
) -> Result<(), String> {
    let label = window.label().to_owned();
    crate::on_main_thread(&app, move |app| match label.as_str() {
        crate::pin_toolbar::PIN_TOOLBAR => crate::pin_toolbar::replay_current(app),
        label if crate::rec_frame::is_rec_frame_label(label) => {
            crate::rec_frame::replay_current(app, label)
        }
        _ => Err("unauthorized window".into()),
    })
    .await?
}
