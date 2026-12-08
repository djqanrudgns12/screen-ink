//! MSIX판 바탕화면 바로가기 — **기본은 바탕화면에 있다**(사용자 결정, 2026-12-04).
//!
//! MSIX는 설치할 때 앱 코드를 돌릴 수 없어 앱이 직접 만든다.
//! - 새 설치: 시작 마법사 첫 장에서 기본 켜짐으로 보여 주고, 첫 장을 떠날 때('다음'·'나중에 설정'·닫기) 만든다.
//!   첫 장에서 창을 그냥 닫아도(Alt+F4) 창이 사라질 때 기본값을 적용한다.
//! - 기존 사용자(마법사를 이미 마친 업데이트): 다음 실행에 한 번 만들고, 무엇을 했는지·끄는 곳·[지우기] 단추를 안내한다.
//!
//! 설정 › 일반 스위치로도 끄고 켠다. 끄거나 지운 뒤에는 되살리지 않는다.
//! 셸 이름 공간을 거치는 일이라 UI 스레드·`Ink` 잠금 밖의 작업 스레드에서 하고, 결과만 메인 스레드에서 짧게 반영한다.
//!
//! "한 번 다뤘다"는 패키지 전용 LocalAppData의 표시 파일로 기억한다(설정 파일은 새 설치 마법사가 끝나기 전까지 저장을
//! 미뤄 믿을 수 없다). 표시 파일은 MSIX 제거 때 패키지 데이터와 함께 지워져 다시 설치하면 다시 만든다.
//! 표시 파일을 쓸 수 없는 PC에서는 자동으로 만들지 않는다 — 사용자가 지운 바로가기를 되살리지 않는 쪽을 고른다.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use tauri::{AppHandle, Runtime};

/// 한 번 다뤘다는 표시 파일 이름.
#[cfg_attr(not(windows), allow(dead_code))]
const OFFERED_MARKER: &str = "desktop-shortcut.offered";
/// 표시 파일 내용: 처리 끝.
#[cfg_attr(not(windows), allow(dead_code))]
const MARK_DONE: &str = "1";
/// 표시 파일 내용: 자동으로 만들었고 안내를 아직 못 보였다(다음 실행에 다시 보인다).
#[cfg_attr(not(windows), allow(dead_code))]
const MARK_ANNOUNCE: &str = "announce";

/// 스위치 요청 순번. 빠르게 껐다 켜면 작업 스레드가 거꾸로 돌 수 있어, 가장 최근 요청만 파일에 적용한다.
static SET_SEQ: AtomicU64 = AtomicU64::new(0);
/// 다시 확인 작업이 이미 줄 서 있는지(설정 창 포커스가 잇따라도 스레드를 쌓지 않는다).
#[cfg_attr(not(windows), allow(dead_code))]
static REFRESH_PENDING: AtomicBool = AtomicBool::new(false);
/// 시작 판단을 마쳤는지(작업 줄 안에서만 바꾼다).
#[cfg_attr(not(windows), allow(dead_code))]
static STARTUP_DONE: AtomicBool = AtomicBool::new(false);
/// 마법사 첫 장 제안이 아직 적용되지 않았는지(작업 줄 안에서만 바꾼다 — 화면 상태가 늦게 반영돼도 흔들리지 않게).
#[cfg_attr(not(windows), allow(dead_code))]
static OFFER_PENDING: AtomicBool = AtomicBool::new(false);
/// 시작 판단보다 마법사 창이 먼저 사라졌는지(그러면 시작 판단이 곧바로 기본값을 적용한다).
#[cfg_attr(not(windows), allow(dead_code))]
static WIZARD_CLOSED_EARLY: AtomicBool = AtomicBool::new(false);
/// 자동 생성된 바탕화면 바로가기 안내 섬이 예약·대기 중인지(다른 1회성 시작 섬과 겹침 방지).
#[cfg_attr(not(windows), allow(dead_code))]
static STARTUP_ANNOUNCE_ACTIVE: AtomicBool = AtomicBool::new(false);

/// 시작할 때 바로가기 판단.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
enum StartupDecision {
    /// 손대지 않는다(이미 한 번 다뤘다).
    Skip,
    /// 마법사 첫 장에서 기본 켜짐으로 제안한다(첫 장을 떠날 때 만든다).
    Offer,
    /// 바로가기가 이미 있다(예: 제거 뒤 남은 파일, 같은 AUMID라 그대로 열린다) — 표시만 남긴다.
    MarkOnly,
    /// 마법사를 이미 마친 사용자(업데이트) — 한 번 만들고 안내한다.
    AutoCreate,
}

/// 시작할 때 판단(순수 함수). 사용자가 이미 고른 적이 있으면(`offered`) 어떤 경우에도 손대지 않는다.
#[cfg_attr(not(windows), allow(dead_code))]
fn startup_decision(onboarding_pending: bool, offered: bool, exists: bool) -> StartupDecision {
    match (onboarding_pending, offered, exists) {
        (_, true, _) => StartupDecision::Skip,
        (_, false, true) => StartupDecision::MarkOnly,
        (true, false, false) => StartupDecision::Offer,
        (false, false, false) => StartupDecision::AutoCreate,
    }
}

/// 바탕화면 바로가기에 할 일.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))] // 맥·리눅스 `run`은 할 일이 없어 값을 읽지 않는다.
enum Op {
    /// 있는지 다시 확인만 한다.
    Refresh,
    /// 시작 때 상태를 채우고, 새 설치면 첫 장 제안을 켜고, 기존 사용자면 한 번 만든다.
    Startup { onboarding_pending: bool },
    /// 스위치 값대로 만들거나 지운다(`seq`가 가장 최근일 때만 파일에 적용).
    Set { enabled: bool, seq: u64 },
    /// 마법사 창이 사라질 때: 첫 장 제안이 아직 적용되지 않았으면 기본값(켜짐)을 적용한다.
    ApplyPendingOffer,
}

/// 앱 시작 때. 마법사를 마쳤는지는 시작 경로에서 읽는다(시작 경로라 잠금을 잡아도 된다).
pub(crate) fn sync_on_startup<R: Runtime>(app: &AppHandle<R>) {
    use tauri::Manager;
    let onboarding_pending = app.try_state::<crate::Ink>().is_some_and(|ink| ink.lock().is_onboarding_pending());
    run(app, Op::Startup { onboarding_pending });
}

/// 마법사·설정 창을 열거나 설정 창이 앞으로 올 때: 사용자가 바탕화면에서 지웠을 수 있으니 다시 확인한다.
/// 창 이벤트 콜백에서도 부를 수 있게 호출한 스레드에서는 잠금도, 셸 호출도 하지 않는다.
pub(crate) fn refresh<R: Runtime>(app: &AppHandle<R>) {
    run(app, Op::Refresh);
}

/// 마법사(첫 장을 떠날 때)·설정 스위치(`desktopShortcut.set`)·안내의 [지우기](`desktopShortcut.remove`).
pub(crate) fn set<R: Runtime>(app: &AppHandle<R>, enabled: bool) {
    let seq = SET_SEQ.fetch_add(1, Ordering::AcqRel) + 1;
    run(app, Op::Set { enabled, seq });
}

/// 마법사 창이 사라질 때(`WindowEvent::Destroyed`). 창 이벤트 콜백에서 부르므로 여기서는 잠금도 셸 호출도 하지 않는다.
pub(crate) fn apply_pending_offer<R: Runtime>(app: &AppHandle<R>) {
    run(app, Op::ApplyPendingOffer);
}

/// 자동 생성된 바탕화면 바로가기 안내 섬이 시작 직후 뜰 예정인지 반환한다.
pub(crate) fn is_startup_announce_active() -> bool {
    STARTUP_ANNOUNCE_ACTIVE.load(Ordering::Acquire)
}

#[cfg(windows)]
fn run<R: Runtime>(app: &AppHandle<R>, op: Op) {
    use crate::Ink;
    use std::sync::Mutex;
    use tauri::Manager;

    /// 판단·만들기·지우기와 결과 보고를 한 줄로 세워, 마지막으로 보낸 상태가 마지막 파일 상태와 같게 한다.
    static SERIAL: Mutex<()> = Mutex::new(());

    // 패키지 신원이 없는 설치판·포터블은 스레드를 띄우지 않는다(설정 창 포커스마다 불린다).
    if !ink_platform_windows::package::is_packaged() {
        return;
    }
    if op == Op::Refresh && REFRESH_PENDING.swap(true, Ordering::AcqRel) {
        return; // 이미 줄 선 확인이 최신 파일 상태를 읽는다.
    }
    let handle = app.clone();
    let spawned = std::thread::Builder::new().name("screen-ink-desktop-shortcut".into()).spawn(move || {
        use ink_platform_windows::desktop_shortcut as shortcut;
        let serial = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        if op == Op::Refresh {
            REFRESH_PENDING.store(false, Ordering::Release);
        }
        // 창 이벤트 콜백·메인 스레드가 이미 `Ink`를 쥐고 있을 수 있어, 상태 읽기도 이 작업 스레드에서 한다.
        let packaged = match handle.try_state::<Ink>() {
            Some(ink) => ink.lock().is_packaged(),
            None => return,
        };
        if !packaged {
            return;
        }
        // 알려진 폴더 조회는 리디렉션된 폴더에서 느릴 수 있어 작업 스레드에서만 한다.
        let marker = handle.path().app_local_data_dir().ok().map(|dir| dir.join(OFFERED_MARKER));
        let marker = marker.as_deref();
        let mut force_emit = false;
        let mut announce = false;
        match op {
            Op::Refresh => {}
            Op::Startup { onboarding_pending } => {
                let mark = read_marker(marker);
                let exists = shortcut::exists();
                match startup_decision(onboarding_pending, mark.is_some(), exists) {
                    // 자동으로 만들고 안내를 못 보였으면(곧바로 종료·발표 중) 이번에 보인다.
                    StartupDecision::Skip => announce = exists && mark.as_deref() == Some(MARK_ANNOUNCE),
                    StartupDecision::MarkOnly => {
                        write_marker(marker, MARK_DONE);
                    }
                    StartupDecision::Offer => {
                        if WIZARD_CLOSED_EARLY.load(Ordering::Acquire) && SET_SEQ.load(Ordering::Acquire) == 0 {
                            // 시작 판단보다 마법사 창이 먼저 닫혔다 — 기본값(켜짐)을 곧바로 적용한다.
                            create_marked(marker, MARK_DONE);
                        } else {
                            OFFER_PENDING.store(true, Ordering::Release);
                        }
                    }
                    StartupDecision::AutoCreate => announce = create_marked(marker, MARK_ANNOUNCE),
                }
                STARTUP_DONE.store(true, Ordering::Release);
            }
            Op::ApplyPendingOffer => {
                if !STARTUP_DONE.load(Ordering::Acquire) {
                    WIZARD_CLOSED_EARLY.store(true, Ordering::Release);
                } else if OFFER_PENDING.swap(false, Ordering::AcqRel) {
                    // 이번 실행에서 스위치를 한 번이라도 골랐으면(끄기 포함) 그 요청이 맡는다.
                    if SET_SEQ.load(Ordering::Acquire) == 0 && read_marker(marker).is_none() {
                        create_marked(marker, MARK_DONE);
                    }
                    force_emit = true;
                }
            }
            Op::Set { enabled, seq } => {
                OFFER_PENDING.store(false, Ordering::Release);
                // 사용자가 고른 값이 이긴다: 표시를 먼저 남겨 다음 시작에서 다시 만들지 않는다.
                if !write_marker(marker, MARK_DONE) && !enabled {
                    log::warn!("desktop shortcut: off choice could not be remembered (app data not writable)");
                }
                // 만들기가 막혀도(폴더 접근 제어 등) 화면이 먼저 바꾼 스위치를 실제 값으로 되돌리게 늘 다시 알린다.
                force_emit = true;
                if seq == SET_SEQ.load(Ordering::Acquire) {
                    let result = if enabled { create() } else { shortcut::remove() };
                    if let Err(e) = result {
                        log::warn!("desktop shortcut set({enabled}) failed: {e}");
                    }
                }
            }
        }
        let present = shortcut::exists();
        let offer = OFFER_PENDING.load(Ordering::Acquire);
        let h = handle.clone();
        let _ = handle.run_on_main_thread(move || {
            if let Some(ink) = h.try_state::<Ink>() {
                ink.lock().report_desktop_shortcut(Some(present), Some(offer), force_emit);
            }
        });
        if announce && present {
            STARTUP_ANNOUNCE_ACTIVE.store(true, Ordering::Release);
            drop(serial);
            announce_created(&handle, marker);
            STARTUP_ANNOUNCE_ACTIVE.store(false, Ordering::Release);
        }
    });
    if let Err(e) = spawned {
        if op == Op::Refresh {
            REFRESH_PENDING.store(false, Ordering::Release);
        }
        log::warn!("desktop shortcut thread spawn failed: {e}");
    }
}

/// 자동으로 만든 바로가기를 안내한다. 시작 직후에는 안내 창이 준비 전일 수 있어 잠시 기다리고(작업 스레드),
/// 발표 중이면 다음 실행으로 미룬다(표시 파일을 "안내 대기"로 둔다).
#[cfg(windows)]
fn announce_created<R: Runtime>(handle: &AppHandle<R>, marker: Option<&std::path::Path>) {
    use crate::Ink;
    use ink_app::ports::PresentationState;
    use tauri::Manager;
    std::thread::sleep(std::time::Duration::from_secs(4));
    if crate::setup::presentation_probe().probe() == PresentationState::Blocked {
        return;
    }
    let h = handle.clone();
    let _ = handle.run_on_main_thread(move || {
        if let Some(ink) = h.try_state::<Ink>() {
            ink.lock().notify_desktop_shortcut_created();
        }
    });
    // 사용자가 그새 [지우기]·스위치를 골랐어도 같은 값("처리 끝")이다.
    write_marker(marker, MARK_DONE);
}

#[cfg(windows)]
fn create() -> Result<(), String> {
    use ink_platform_windows::desktop_shortcut as shortcut;
    let aumid = shortcut::current_aumid().ok_or("no package identity")?;
    shortcut::create(&aumid)
}

/// 표시 파일을 먼저 남기고(실패하면 만들지 않는다) 바로가기를 만든다. 만들기에 실패하면 표시를 지워 다음 실행에 다시 시도한다.
#[cfg(windows)]
fn create_marked(marker: Option<&std::path::Path>, mark: &str) -> bool {
    if !write_marker(marker, mark) {
        log::warn!("desktop shortcut: skipped (app data not writable)");
        return false;
    }
    match create() {
        Ok(()) => true,
        Err(e) => {
            log::warn!("desktop shortcut create failed: {e}");
            if let Some(path) = marker {
                let _ = std::fs::remove_file(path);
            }
            false
        }
    }
}

/// 표시 파일 내용(없으면 `None`).
#[cfg(windows)]
fn read_marker(marker: Option<&std::path::Path>) -> Option<String> {
    let path = marker?;
    path.is_file().then(|| std::fs::read_to_string(path).map(|s| s.trim().to_string()).unwrap_or_default())
}

/// 표시 파일을 쓴다. 성공하면 `true`.
#[cfg(windows)]
fn write_marker(marker: Option<&std::path::Path>, mark: &str) -> bool {
    let Some(path) = marker else { return false };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    match std::fs::write(path, mark) {
        Ok(()) => true,
        Err(e) => {
            log::warn!("desktop shortcut marker write failed: {e}");
            false
        }
    }
}

#[cfg(not(windows))]
fn run<R: Runtime>(_app: &AppHandle<R>, _op: Op) {}

#[cfg(test)]
mod tests {
    use super::{startup_decision, StartupDecision};

    #[test]
    fn 기본은_바탕화면에_있고_사용자가_고른_뒤에는_손대지_않는다() {
        assert_eq!(startup_decision(true, false, false), StartupDecision::Offer, "새 설치는 마법사 첫 장에서 켜짐으로 보여 준다");
        assert_eq!(startup_decision(false, false, false), StartupDecision::AutoCreate, "마법사를 이미 마친 업데이트도 한 번 만든다");
        assert_eq!(startup_decision(true, false, true), StartupDecision::MarkOnly, "남아 있던 바로가기는 그대로 쓴다");
        assert_eq!(startup_decision(false, false, true), StartupDecision::MarkOnly);
        assert_eq!(startup_decision(true, true, false), StartupDecision::Skip, "끄거나 지운 뒤에는 마법사를 다시 열어도 되살리지 않는다");
        assert_eq!(startup_decision(false, true, false), StartupDecision::Skip, "끄거나 지운 뒤에는 업데이트해도 되살리지 않는다");
    }
}
