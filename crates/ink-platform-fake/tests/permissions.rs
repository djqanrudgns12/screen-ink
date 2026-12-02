//! 맥 권한 스마트 흐름(M10, I-mac §2.2): 업데이트 뒤 풀림 감지 · 손쉬운 사용 칩은 이번 실행 첫 캡처에 한 번.

use ink_app::{InkService, IslandKind, ACTION_PERM_AX, ACTION_PERM_SCREEN};
use ink_domain::shortcuts::Platform;
use ink_platform_fake::FakeWorld;

fn service(w: &FakeWorld) -> InkService {
    let mut s = InkService::new(w.ports(), Platform::Mac, "test");
    s.start();
    s
}

fn set_perm(w: &FakeWorld, screen: bool, ax: bool) {
    w.probe.0.lock().unwrap().permissions = Some((screen, ax));
}

#[test]
fn 권한_개념이_없으면_상태에_싣지_않는다() {
    let w = FakeWorld::new();
    let s = service(&w);
    assert_eq!(s.state().permissions, None);
}

#[test]
fn 업데이트_뒤_화면_기록이_풀리면_시작할_때_단추로_알린다() {
    let w = FakeWorld::new();
    set_perm(&w, true, true);
    let mut s = service(&w);
    s.startup_permission_check();
    s.commit_wizard_seen();
    let p = s.state().permissions.expect("맥 권한");
    assert!(p.screen && !p.screen_revoked);
    assert!(w.islands().iter().all(|i| i.kind != IslandKind::Problem), "권한이 있으면 알리지 않는다");
    // 같은 설정 파일로 다시 시작했는데 권한이 풀림(재서명·업데이트)
    drop(s);
    set_perm(&w, false, true);
    let mut s = service(&w);
    s.startup_permission_check();
    let p = s.state().permissions.unwrap();
    assert!(!p.screen && p.screen_revoked && !p.accessibility_revoked);
    let island = w.last_island().unwrap();
    assert_eq!((island.kind, island.text.as_str()), (IslandKind::Problem, "화면 기록 권한을 다시 켜요"));
    assert_eq!(island.detail.as_deref(), Some("업데이트 뒤 권한이 풀렸어요"));
    assert_eq!(island.button.as_ref().map(|b| b.action.as_str()), Some(ACTION_PERM_SCREEN));
}

#[test]
fn 최초_설치_seen_전에는_권한_점검이_설정_파일을_조기_생성하지_않는다() {
    let w = FakeWorld::new();
    set_perm(&w, true, true);
    let mut s = service(&w);
    assert_eq!(s.startup_wizard_trigger(), ink_app::StartupWizardTrigger::FreshInstall);
    s.startup_permission_check();
    assert!(w.saved().is_none(), "seen ACK 전에는 macOS 권한 플래그가 조기 저장되지 않는다");
    assert!(s.settings().bool("mac.hadScreenPerm"));
    assert!(s.commit_wizard_seen());
    let saved = w.saved().expect("seen ACK 시 상태와 함께 저장");
    let vals = &saved["sections"]["settings"]["data"]["values"];
    assert_eq!(vals["onboarding.state"], serde_json::json!("shown"));
    assert_eq!(vals["mac.hadScreenPerm"], serde_json::json!(true));
}

#[test]
fn 처음부터_권한이_없으면_풀림이_아니다() {
    let w = FakeWorld::new();
    set_perm(&w, false, false);
    let mut s = service(&w);
    s.startup_permission_check();
    let p = s.state().permissions.unwrap();
    assert!(!p.screen_revoked && !p.accessibility_revoked);
    assert!(w.islands().iter().all(|i| i.kind != IslandKind::Problem));
}

#[test]
fn 손쉬운_사용이_없으면_첫_캡처_모드_섬에만_칩() {
    let w = FakeWorld::new();
    set_perm(&w, true, false);
    let mut s = service(&w);
    s.on_hotkey("region");
    let first = w.islands().into_iter().rev().find(|i| i.kind == IslandKind::Mode).unwrap();
    assert_eq!(first.chip.as_ref().map(|c| c.action.as_str()), Some(ACTION_PERM_AX));
    s.end_capture();
    s.on_hotkey("region");
    let second = w.islands().into_iter().rev().find(|i| i.kind == IslandKind::Mode).unwrap();
    assert!(second.chip.is_none(), "이번 실행에 한 번만");
}

#[test]
fn 손쉬운_사용을_켜면_다음_확인부터_칩이_없다() {
    let w = FakeWorld::new();
    set_perm(&w, true, true);
    let mut s = service(&w);
    s.on_hotkey("region");
    let island = w.islands().into_iter().rev().find(|i| i.kind == IslandKind::Mode).unwrap();
    assert!(island.chip.is_none());
    assert!(s.refresh_permissions().is_some_and(|p| p.accessibility));
}

/// R2-ONB-2: 첫 실행 카드가 1초마다 다시 읽는다 — 켜지는 순간에만 상태를 보낸다(그 사이 같은 값이면 조용히).
#[test]
fn 권한_감시는_바뀔_때만_상태를_보낸다() {
    let w = FakeWorld::new();
    set_perm(&w, false, false);
    let mut s = service(&w);
    s.refresh_permissions();
    let sent = || w.notifier.0.lock().unwrap().states;
    let n = sent();
    assert!(!s.poll_permissions(), "그대로면 보내지 않는다");
    assert_eq!(sent(), n);
    set_perm(&w, false, true);
    assert!(s.poll_permissions(), "손쉬운 사용을 켠 순간");
    assert_eq!(sent(), n + 1);
    let p = s.state().permissions.unwrap();
    assert!(p.accessibility && !p.screen);
    assert!(!s.poll_permissions());
    // 권한 개념이 없는 OS는 아무 일도 없다
    let w2 = FakeWorld::new();
    let mut s2 = service(&w2);
    assert!(!s2.poll_permissions());
}

#[test]
fn 첫_실행_카드_위치는_숨은_설정으로_남는다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    assert!(s.update_setting("onboarding.step", &serde_json::json!(5)).ok);
    assert_eq!(s.state().settings["onboarding.step"], 5);
    assert!(!s.update_setting("onboarding.step", &serde_json::json!(9)).ok, "0~5만");
}

/// 권한 점검의 마이크 줄: 두 OS 모두 상태에 싣고, 아직 안 물었으면 [허용 요청]이 OS 허용 창을 띄운다.
#[test]
fn 마이크_권한은_상태에_싣고_안_물었을_때만_허용_창을_띄운다() {
    use ink_app::{MicAccess, MicStatus};
    let w = FakeWorld::new();
    {
        let mut r = w.recorder.0.lock().unwrap();
        r.mic = true;
        r.mic_access = MicAccess::NotDetermined;
    }
    let mut s = service(&w);
    w.install_recorder(&mut s);
    assert_eq!(s.refresh_microphone(), MicStatus::NotDetermined);
    assert_eq!(s.state().microphone, Some(MicStatus::NotDetermined));
    assert!(s.request_microphone_if_undetermined(), "아직 안 물었으면 허용 창");
    assert_eq!(w.recorder.0.lock().unwrap().mic_requests, 1);
    let sent = || w.notifier.0.lock().unwrap().states;
    let n = sent();
    w.recorder.0.lock().unwrap().mic_access = MicAccess::Granted;
    assert!(s.poll_permissions(), "허용한 순간 상태를 보낸다");
    assert_eq!(sent(), n + 1);
    assert_eq!(s.state().microphone, Some(MicStatus::Granted));
    assert!(!s.poll_permissions(), "그대로면 보내지 않는다");
    w.recorder.0.lock().unwrap().mic_access = MicAccess::Denied;
    assert!(!s.request_microphone_if_undetermined(), "꺼짐이면 묻지 않고 설정 칸(어댑터)으로");
    assert_eq!(w.recorder.0.lock().unwrap().mic_requests, 1);
    // 마이크를 못 쓰는 녹화기(가짜 기본값)
    let w2 = FakeWorld::new();
    let mut s2 = service(&w2);
    w2.install_recorder(&mut s2);
    assert_eq!(s2.refresh_microphone(), MicStatus::Unsupported);
    assert!(!s2.request_microphone_if_undetermined());
}
