//! MSIX판 바탕화면 바로가기.
//!
//! MSIX는 설치할 때 앱 코드를 돌릴 수 없어, 스토어에서 설치한 뒤 **첫 실행**에 한 번 만든다(NSIS 설치판과 같은 기본값).
//! 시작 마법사 첫 장·설정 › 일반 스위치로 끄고 켠다. 사용자가 지운 뒤에는 다시 만들지 않는다(첫 실행 때만 자동).
//! 셸 이름 공간을 거치는 일이라 UI 스레드·`Ink` 잠금 밖의 작업 스레드에서 하고, 결과만 메인 스레드에서 짧게 반영한다.

use tauri::{AppHandle, Runtime};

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
            Op::Startup { first_run: true } if !shortcut::exists() => create(),
            Op::Startup { .. } => Ok(()),
            Op::Set(true) => create(),
            Op::Set(false) => shortcut::remove(),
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

#[cfg(not(windows))]
fn run<R: Runtime>(_app: &AppHandle<R>, _op: Op) {}
