//! Store(MSIX) 빌드용 무통신 업데이터 스텁.
//! 외부 피드 URL, HTTP 클라이언트, 바이너리 다운로드·실행 코드를 전혀 포함하지 않는다.

use super::*;
use ink_platform_windows::package;
use serde_json::Value;

pub fn check<R: Runtime>(app: &AppHandle<R>, manual: bool) {
    if manual {
        island(app, IslandEvent::new(IslandKind::Info, tr(app, "update.storeManaged")));
    }
}

pub(super) fn install<R: Runtime>(_app: &AppHandle<R>) {}

pub(super) fn relaunch<R: Runtime>(_app: &AppHandle<R>) {}

pub(super) fn startup_housekeeping<R: Runtime>(app: &AppHandle<R>) {
    let (already_notified, channel) = {
        let ink = app.state::<Ink>();
        let s = ink.lock();
        (s.settings().bool("update.coexistenceNotified"), s.install_channel())
    };
    if !already_notified && package::detect_opposite_channel_installed(channel) {
        let _ = app.state::<Ink>().lock().update_setting("update.coexistenceNotified", &Value::Bool(true));
        island(app, IslandEvent::new(IslandKind::Info, tr(app, "update.coexistenceNotice")));
    }
}
