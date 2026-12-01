use crate::update;

#[tauri::command]
pub fn get_update_state() -> update::UpdateStateEnvelope {
    update::current_state_envelope()
}

#[tauri::command]
pub fn get_update_check_result(request_id: String) -> Option<update::UpdateCheckFinishedPayload> {
    update::get_update_check_result(&request_id)
}
