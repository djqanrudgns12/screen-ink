//! Microsoft Store 판(`!exe-updater`) 전용 무통신 스텁.
//! 외부 네트워크 요청·스케줄러·HTTP 클라이언트·다운로드 코드가 전혀 포함되지 않는다.

use super::{island, record_and_emit_check_finished, tr, UpdateCheckFinishedPayload};
use crate::Ink;
use ink_app::{IslandEvent, IslandKind};
use ink_domain::package::InstallChannel;
use ink_platform_windows::package;
use tauri::{AppHandle, Manager, Runtime};

/// 수동 업데이트 확인 시 Store 관리 안내 섬만 띄우고 `storeManaged` 종결 이벤트를 발행한다(통신 0).
pub fn check<R: Runtime>(app: &AppHandle<R>, manual: bool, request_id: Option<String>) {
    if !manual {
        return;
    }
    island(app, IslandEvent::new(IslandKind::Info, tr(app, "update.storeManaged")));
    if let Some(rid) = request_id {
        record_and_emit_check_finished(
            app,
            UpdateCheckFinishedPayload {
                request_id: rid,
                outcome: "storeManaged".into(),
                retry_after_secs: None,
            },
        );
    }
}

/// 앱 시작 시 옛 직판/포터블 충돌 흔적만 1회 점검해 안내한다(통신 0).
pub(super) fn startup_housekeeping<R: Runtime>(app: &AppHandle<R>) {
    if package::detect_opposite_channel_installed(InstallChannel::MsixStore) {
        let h = app.clone();
        let _ = app.run_on_main_thread(move || {
            let ink = h.state::<Ink>();
            let (already_notified, lang) = {
                let service = ink.lock();
                (service.settings().bool("update.coexistenceNotified"), service.lang())
            };
            if already_notified {
                return;
            }
            let msg = crate::tr_for(lang, "update.coexistenceNotice");
            let mut service = ink.lock();
            if !service.settings().bool("update.coexistenceNotified") {
                service.island(IslandEvent::new(IslandKind::Info, msg));
                service.enqueue_update_record_detached(ink_app::package::UpdateRecord::CoexistenceNotified);
            }
        });
    }
}
