//! MSIX판 바탕화면 바로가기.
//!
//! MSIX는 설치할 때 앱 코드를 돌릴 수 없어, 스토어에서 설치한 뒤 **첫 실행**에 한 번 만든다(NSIS 설치판과 같은 기본값).
//! 시작 마법사 첫 장·설정 › 일반 스위치로 끄고 켠다. 사용자가 지운 뒤에는 다시 만들지 않는다(첫 실행 때만 자동).
//! 셸 이름 공간을 거치는 일이라 UI 스레드·`Ink` 잠금 밖의 작업 스레드에서 하고, 결과만 메인 스레드에서 짧게 반영한다.
//!
//! "첫 실행에 한 번"은 패키지 전용 LocalAppData의 표시 파일로 기억한다. 설정 파일은 새 설치의 마법사가 끝나기 전까지
//! 저장을 미루므로, 마법사를 끝내지 않고 닫았다가 다시 열면 또 첫 실행으로 보인다 — 그때 사용자가 끈 스위치나
//! 지운 바로가기를 되살리지 않게 한다. 표시 파일은 MSIX 제거 때 패키지 데이터와 함께 지워져 다시 설치하면 다시 만든다.

use tauri::{AppHandle, Runtime};

/// 첫 실행 자동 생성을 이미 했거나 사용자가 스위치로 고른 뒤라는 표시 파일 이름.
#[cfg_attr(not(windows), allow(dead_code))]
const OFFERED_MARKER: &str = "desktop-shortcut.offered";

/// 시작할 때 할 일.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
enum StartupAction {
    /// 아무것도 하지 않는다(첫 실행이 아니거나 이미 한 번 다뤘다).
    Nothing,
    /// 바로가기를 만들고 표시를 남긴다.
    Create,
    /// 바로가기가 이미 있다(예: 제거 뒤 남은 파일, 같은 AUMID라 그대로 열린다) — 표시만 남긴다.
    MarkOnly,
}

/// 첫 실행 자동 생성 판단(순수 함수). 사용자가 이미 고른 적이 있으면(`offered`) 첫 실행이라도 손대지 않는다.
#[cfg_attr(not(windows), allow(dead_code))]
fn startup_action(first_run: bool, offered: bool, exists: bool) -> StartupAction {
    match (first_run, offered, exists) {
        (false, _, _) | (true, true, _) => StartupAction::Nothing,
        (true, false, true) => StartupAction::MarkOnly,
        (true, false, false) => StartupAction::Create,
    }
}

/// 바탕화면 바로가기에 할 일.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))] // 맥·리눅스 `run`은 할 일이 없어 값을 읽지 않는다.
enum Op {
    /// 있는지 다시 확인만 한다.
    Refresh,
    /// 첫 실행(시작 시점 값)이면 없을 때 만든다.
    Startup { first_run: bool },
    /// 스위치 값대로 만들거나 지운다.
    Set(bool),
}

/// 앱 시작 때: 패키지판이면 상태를 채우고, 첫 실행이면 바로가기를 만든다.
/// 첫 실행 여부는 마법사가 열리며 온보딩 상태가 바뀌기 전에 여기서 읽어 고정한다(시작 경로라 잠금을 잡아도 된다).
pub(crate) fn sync_on_startup<R: Runtime>(app: &AppHandle<R>) {
    use tauri::Manager;
    let first_run = app.try_state::<crate::Ink>().is_some_and(|ink| ink.lock().is_first_run());
    run(app, Op::Startup { first_run });
}

/// 마법사·설정 창을 열거나 설정 창이 앞으로 올 때: 사용자가 바탕화면에서 지웠을 수 있으니 다시 확인한다.
/// 창 이벤트 콜백에서도 부를 수 있게 호출한 스레드에서는 잠금을 잡지 않는다.
pub(crate) fn refresh<R: Runtime>(app: &AppHandle<R>) {
    run(app, Op::Refresh);
}

/// 마법사·설정 스위치(`desktopShortcut.set`).
pub(crate) fn set<R: Runtime>(app: &AppHandle<R>, enabled: bool) {
    run(app, Op::Set(enabled));
}

#[cfg(windows)]
fn run<R: Runtime>(app: &AppHandle<R>, op: Op) {
    use crate::Ink;
    use std::sync::Mutex;
    use tauri::Manager;

    /// 만들기·지우기와 결과 보고를 한 줄로 세워, 마지막으로 보낸 상태가 마지막 파일 상태와 같게 한다.
    static SERIAL: Mutex<()> = Mutex::new(());

    // 패키지 신원이 없는 설치판·포터블은 스레드를 띄우지 않는다(설정 창 포커스마다 불린다).
    if !ink_platform_windows::package::is_packaged() {
        return;
    }
    // 경로 계산은 파일 시스템을 건드리지 않아 호출한 스레드에서 해도 된다(잠금 없음).
    let marker = app.path().app_local_data_dir().ok().map(|dir| dir.join(OFFERED_MARKER));
    let handle = app.clone();
    let spawned = std::thread::Builder::new().name("screen-ink-desktop-shortcut".into()).spawn(move || {
        use ink_platform_windows::desktop_shortcut as shortcut;
        let _serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        // 창 이벤트 콜백·메인 스레드가 이미 `Ink`를 쥐고 있을 수 있어, 상태 읽기도 이 작업 스레드에서 한다.
        let packaged = match handle.try_state::<Ink>() {
            Some(ink) => ink.lock().is_packaged(),
            None => return,
        };
        if !packaged {
            return;
        }
        let result = match op {
            Op::Refresh => Ok(()),
            Op::Startup { first_run } => {
                let offered = marker.as_deref().is_some_and(std::path::Path::is_file);
                match startup_action(first_run, offered, shortcut::exists()) {
                    StartupAction::Nothing => Ok(()),
                    StartupAction::MarkOnly => {
                        mark_offered(marker.as_deref());
                        Ok(())
                    }
                    // 실패하면 표시를 남기지 않는다 — 다음 첫 실행(마법사를 아직 안 끝낸 경우)에서 다시 시도한다.
                    StartupAction::Create => create().inspect(|_| mark_offered(marker.as_deref())),
                }
            }
            Op::Set(enabled) => {
                // 사용자가 고른 값이 이긴다: 표시를 먼저 남겨, 늦게 도는 첫 실행 작업이 되살리지 않게 한다.
                mark_offered(marker.as_deref());
                if enabled { create() } else { shortcut::remove() }
            }
        };
        if let Err(e) = result {
            log::warn!("desktop shortcut {op:?} failed: {e}");
        }
        let present = shortcut::exists();
        let h = handle.clone();
        let _ = handle.run_on_main_thread(move || {
            if let Some(ink) = h.try_state::<Ink>() {
                ink.lock().set_desktop_shortcut(Some(present));
            }
        });
    });
    if let Err(e) = spawned {
        log::warn!("desktop shortcut thread spawn failed: {e}");
    }
}

#[cfg(windows)]
fn create() -> Result<(), String> {
    use ink_platform_windows::desktop_shortcut as shortcut;
    let aumid = shortcut::current_aumid().ok_or("no package identity")?;
    shortcut::create(&aumid)
}

/// 표시 파일을 남긴다(실패해도 기능은 그대로 — 다음 첫 실행에서 한 번 더 다룰 뿐이다).
#[cfg(windows)]
fn mark_offered(marker: Option<&std::path::Path>) {
    let Some(path) = marker else { return };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = std::fs::write(path, b"1") {
        log::warn!("desktop shortcut marker write failed: {e}");
    }
}

#[cfg(not(windows))]
fn run<R: Runtime>(_app: &AppHandle<R>, _op: Op) {}

#[cfg(test)]
mod tests {
    use super::{startup_action, StartupAction};

    #[test]
    fn 첫_실행에만_한_번_만들고_사용자가_고른_뒤에는_손대지_않는다() {
        assert_eq!(startup_action(true, false, false), StartupAction::Create);
        assert_eq!(startup_action(true, false, true), StartupAction::MarkOnly, "남아 있던 바로가기는 그대로 쓴다");
        assert_eq!(startup_action(true, true, false), StartupAction::Nothing, "끄거나 지운 뒤 마법사를 다시 열어도 되살리지 않는다");
        assert_eq!(startup_action(false, false, false), StartupAction::Nothing, "기존 사용자 업데이트는 만들지 않는다");
        assert_eq!(startup_action(false, true, true), StartupAction::Nothing);
    }
}
