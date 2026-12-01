//! 범용 기능 키(F1~F12) 환경 감지·실기 검증 지문·판정·Undo 격리·재로드 통합 시험.

use ink_app::{InkService, RowStatus};
use ink_domain::shortcuts::{FKeyStatus, KeyboardDevice, KeyboardEnv, KeyboardVendor, Platform};
use ink_platform_fake::FakeWorld;

fn row<'a>(st: &'a ink_app::InkState, id: &str) -> &'a ink_app::ShortcutRow {
    st.shortcuts.iter().find(|r| r.id == id).unwrap()
}

fn mac_apple(fn_state: bool) -> KeyboardEnv {
    KeyboardEnv::from_scan(Platform::Mac, Some(fn_state), &[KeyboardDevice { vid: 0, pid: 0, built_in: true }], &[], false)
}

fn mac_logitech(fn_state: bool, pid: u16) -> KeyboardEnv {
    KeyboardEnv::from_scan(
        Platform::Mac,
        Some(fn_state),
        &[KeyboardDevice { vid: 0x046D, pid, built_in: false }],
        &["logioptionsplus_agent".into()],
        true,
    )
}

fn win_logitech() -> KeyboardEnv {
    KeyboardEnv::from_scan(
        Platform::Win,
        None,
        &[KeyboardDevice { vid: 0x046D, pid: 0xC548, built_in: false }],
        &["logioptionsplus_agent.exe".into()],
        true,
    )
}

#[test]
fn mac_apple_표준기능키_켜짐이면_거짓_경고_없이_ok() {
    let w = FakeWorld::new();
    w.keyboard(mac_apple(true));
    let mut svc = InkService::new(w.ports(), Platform::Mac, "1.0.0-test");
    svc.start();
    let st = svc.state();
    assert_eq!(st.keyboard.fkey_status, FKeyStatus::StandardConfirmed);
    assert_eq!(st.keyboard.mac_fn_state, Some(true));
    assert!(st.keyboard.has_apple);
    assert!(!st.keyboard.has_third_party);
    for id in ["region", "window", "record"] {
        let r = row(&st, id);
        assert_eq!(r.status, RowStatus::Ok, "{id}: {:?}", r.reason);
        assert_eq!(r.reason, None);
    }
}

#[test]
fn mac_apple_미디어모드이면_기존_fn_경고를_유지한다() {
    let w = FakeWorld::new();
    w.keyboard(mac_apple(false));
    let mut svc = InkService::new(w.ports(), Platform::Mac, "1.0.0-test");
    svc.start();
    let st = svc.state();
    assert_eq!(st.keyboard.fkey_status, FKeyStatus::MacMediaDefault);
    let r = row(&st, "region");
    assert_eq!(r.status, RowStatus::Warn);
    assert!(r.reason.as_deref().unwrap_or("").contains("fn"), "{:?}", r.reason);
}

#[test]
fn mac_로지텍_미검증_안내_후_실기통과시_영속화되고_undo에_지워지지_않으며_키보드_변경시_재검증() {
    let w = FakeWorld::new();
    w.keyboard(mac_logitech(true, 0xC548));
    let mut svc = InkService::new(w.ports(), Platform::Mac, "1.0.0-test");
    svc.start();
    let st = svc.state();
    assert_eq!(st.keyboard.fkey_status, FKeyStatus::MacThirdPartyUnverified);
    assert_eq!(st.keyboard.vendor_hint, Some(KeyboardVendor::Logitech));
    assert!(st.keyboard.logi_options_running);
    assert!(!st.keyboard.verified);
    let r = row(&st, "region");
    assert_eq!(r.status, RowStatus::Warn);
    assert!(r.reason.as_deref().unwrap_or("").contains("로지텍"), "{:?}", r.reason);

    // 1초 F1 실기 검증 통과
    let after = svc.mark_fkey_verified();
    assert_eq!(after.keyboard.fkey_status, FKeyStatus::StandardConfirmed);
    assert!(after.keyboard.verified);
    assert_eq!(row(&after, "region").status, RowStatus::Ok);
    assert_eq!(row(&after, "region").reason, None);

    // Undo 대상이 아니어야 한다(다른 설정을 바꾼 뒤 undo해도 검증 상태 유지)
    svc.update_setting("draw.width", &serde_json::json!(8));
    let undone = svc.undo().state;
    assert_eq!(undone.keyboard.fkey_status, FKeyStatus::StandardConfirmed);
    assert!(undone.keyboard.verified);

    // 저장된 설정 파일에서 재로드해도 같은 키보드 지문이면 StandardConfirmed 유지
    let mut reloaded = InkService::new(w.ports(), Platform::Mac, "1.0.0-test");
    reloaded.start();
    let rst = reloaded.state();
    assert_eq!(rst.keyboard.fkey_status, FKeyStatus::StandardConfirmed);
    assert!(rst.keyboard.verified);

    // 다른 PID의 외장 키보드로 바꾸면 poll_permissions()가 변화를 감지하고 미검증으로 복귀
    w.keyboard(mac_logitech(true, 0xB35B));
    assert!(reloaded.poll_permissions());
    let changed = reloaded.state();
    assert_eq!(changed.keyboard.fkey_status, FKeyStatus::MacThirdPartyUnverified);
    assert!(!changed.keyboard.verified);
}

#[test]
fn mac_로지텍_fnstate_false여도_실기_검증_통과시_확정된다() {
    let w = FakeWorld::new();
    w.keyboard(mac_logitech(false, 0xC548));
    let mut svc = InkService::new(w.ports(), Platform::Mac, "1.0.0-test");
    svc.start();
    assert_eq!(svc.state().keyboard.fkey_status, FKeyStatus::MacMediaDefault);

    let after = svc.mark_fkey_verified();
    assert_eq!(after.keyboard.fkey_status, FKeyStatus::StandardConfirmed);
    assert!(after.keyboard.verified);
    assert_eq!(row(&after, "region").status, RowStatus::Ok);
}

#[test]
fn windows_미검증_기본_ok와_검증_및_초기화() {
    let w = FakeWorld::new();
    w.keyboard(win_logitech());
    let mut svc = InkService::new(w.ports(), Platform::Win, "1.0.0-test");
    svc.start();
    let st = svc.state();
    assert_eq!(st.keyboard.fkey_status, FKeyStatus::Unknown);
    assert_eq!(st.keyboard.vendor_hint, Some(KeyboardVendor::Logitech));
    assert!(!st.keyboard.verified);
    let region_reason = row(&st, "region").reason.as_deref().unwrap_or("");
    assert!(!region_reason.to_ascii_lowercase().contains("fn"), "{region_reason}");
    assert!(!region_reason.contains("로지텍"), "{region_reason}");

    let verified = svc.mark_fkey_verified();
    assert_eq!(verified.keyboard.fkey_status, FKeyStatus::StandardConfirmed);
    assert!(verified.keyboard.verified);

    let cleared = svc.clear_fkey_verified();
    assert_eq!(cleared.keyboard.fkey_status, FKeyStatus::Unknown);
    assert!(!cleared.keyboard.verified);

    svc.mark_fkey_verified();
    let reset = svc.reset_all();
    assert_eq!(reset.keyboard.fkey_status, FKeyStatus::Unknown);
    assert!(!reset.keyboard.verified);
}
