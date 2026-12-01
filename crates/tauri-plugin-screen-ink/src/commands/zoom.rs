use crate::Ink;
use tauri::State;

/// 실시간 확대 입력(휠·확대 안 키·끝) — HUD·미리보기용. 실제 앱의 휠은 돋보기 훅이 넘긴다.
#[tauri::command]
pub fn zoom_input(ink: State<'_, Ink>, input: ink_app::ZoomInput) {
    ink.lock().zoom_input(input);
}
