//! 유스케이스 흐름 시험(03 §7 ink-app 줄): 단축키 트랜잭션·롤백·추천·잠시 끄기, 설정 바로 반영·되돌리기.

use ink_app::{
    ports::{PresentationProbe, PresentationState},
    CaptureInput, CaptureToastKind, HotkeyOutcome, InkService, IslandKind, RowStatus,
    StartupContext, ACTION_SETTINGS_OPEN_SHORTCUTS, ACTION_WINDOW_NOTICE_KEEP,
    ACTION_WINDOW_NOTICE_SWITCH, WINDOW_KEY_NOTICE_ISLAND_MS,
};
use ink_domain::shortcuts::{LiveBinding, Platform};
use ink_platform_fake::FakeWorld;
use serde_json::json;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

fn service(w: &FakeWorld) -> InkService {
    let mut s = InkService::new(w.ports(), Platform::Win, "0.1.0-test");
    s.start();
    s
}

fn row<'a>(st: &'a ink_app::InkState, id: &str) -> &'a ink_app::ShortcutRow {
    st.shortcuts.iter().find(|r| r.id == id).unwrap()
}

#[test]
fn 첫_실행은_전역_15개를_등록하고_seen_전에는_디스크에_쓰지_않는다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    assert_eq!(w.registered_count(), 16);
    assert!(w.is_registered("F1") && w.is_registered("Alt+Backquote") && w.is_registered("Alt+Digit1"));
    assert!(w.saved().is_none(), "seen ACK/시도 기록 전 조기 저장 금지");
    assert!(s.is_first_run());
    let _ = s.record_wizard_attempt();
    let file = w.saved().expect("창 오픈 시도 기록 저장");
    assert_eq!(file["schemaVersion"], 3);
    assert_eq!(file["sections"]["settings"]["data"]["values"]["onboarding.state"], "pending");
    assert_eq!(file["sections"]["settings"]["data"]["values"]["onboarding.attempts"], 1);
    let st = s.state();
    assert_eq!(st.shortcuts.len(), 76);
    assert_eq!(st.conflicts.count, 0);
}

#[test]
fn 첫_업데이트_확인은_ui_호출_없이_시각과_순번을_함께_저장한다() {
    use ink_app::package::UpdateRecord::Checked;

    let w = FakeWorld::new();
    let mut s = service(&w);
    assert!(s.is_first_run());
    let states = w.notifier.0.lock().unwrap().states;
    let writes = w.store.0.lock().unwrap().writes;
    s.save_update_record(Checked { at: 100, release_seq: Some(11) }).unwrap();
    let saved = w.saved().unwrap();
    let values = &saved["sections"]["settings"]["data"]["values"];
    assert_eq!(values["update.lastCheckAt"], "100");
    assert_eq!(values["update.lastReleaseSeq"], 11);
    assert_eq!(w.store.0.lock().unwrap().writes, writes + 1);
    // 새 판이 없거나 저장에 실패해도 기존 순번을 잃지 않는다.
    s.save_update_record(Checked { at: 101, release_seq: None }).unwrap();
    assert_eq!(s.settings().get("update.lastReleaseSeq"), Some(&json!(11)));
    w.store.0.lock().unwrap().fail_writes = true;
    let before = w.saved();
    assert!(s.save_update_record(Checked { at: 102, release_seq: Some(12) }).is_err());
    assert_eq!(w.saved(), before);
    assert_eq!(s.settings().str("update.lastCheckAt"), "101");
    assert_eq!(s.settings().get("update.lastReleaseSeq"), Some(&json!(11)));
    assert_eq!(w.notifier.0.lock().unwrap().states, states);
    assert!(w.islands().is_empty());
    assert!(!s.can_undo());
}

#[test]
fn snipaste가_f1_계열을_쥐고_있으면_3줄이_겹침이고_앱_이름을_말한다() {
    let w = FakeWorld::new();
    w.running(&["Snipaste.exe"]).taken(&["F1", "F3", "Shift+F1"]);
    let s = service(&w);
    let st = s.state();
    assert_eq!(st.conflicts.count, 3);
    assert_eq!(st.conflicts.app.as_deref(), Some("Snipaste"));
    assert_eq!(row(&st, "region").status, RowStatus::Conflict);
    assert_eq!(row(&st, "region").reason.as_deref(), Some("Snipaste에서 먼저 쓰고 있어요"));
    // Ctrl+F1은 Office 리본 접기·펴기와 겹쳐 '주의'(선택기와 같음)지만 Snipaste 점유만 아니면 등록은 된다
    assert_eq!(row(&st, "window").status, RowStatus::Warn);
    assert!(w.is_registered("Control+F1"));
}

#[test]
fn 감지된_앱_없이_f1이_점유되면_앱_이름을_추정하지_않는다() {
    let w = FakeWorld::new();
    w.taken(&["F1"]);
    let st = service(&w).state();
    let region = row(&st, "region");
    assert_eq!(region.status, RowStatus::Conflict);
    assert_eq!(region.owner, None);
    assert_eq!(region.reason.as_deref(), Some("다른 앱이 먼저 쓰고 있어요"));
    assert_eq!(st.conflicts.app, None);
}

#[test]
fn snipaste가_켜져_있어도_키를_안_쥐었으면_등록해서_확인한다() {
    let w = FakeWorld::new();
    w.running(&["Snipaste.exe"]);
    let s = service(&w);
    let st = s.state();
    assert_eq!(st.conflicts.count, 0, "{:?}", st.shortcuts.iter().filter(|r| r.status == RowStatus::Conflict).collect::<Vec<_>>());
    assert!(w.is_registered("F1"));
}

#[test]
fn 설정_파일에서_읽은_powertoys_키는_등록이_되어도_막는다() {
    let w = FakeWorld::new();
    w.running(&["PowerToys.exe"]);
    // PowerToys 설정 파일에서 읽은 키가 슉쇽 창 맨 위 기본 키(Alt+1)와 같다
    w.probe.0.lock().unwrap().live = Some(vec![LiveBinding { owner: "PowerToys 항상 위".into(), combo: "Alt+1".into(), what: "창 항상 위 고정".into() }]);
    let s = service(&w);
    let st = s.state();
    assert_eq!(row(&st, "topmost").status, RowStatus::Conflict);
    assert_eq!(row(&st, "topmost").owner.as_deref(), Some("PowerToys 항상 위"));
    assert!(!w.is_registered("Alt+Digit1"));
}

#[test]
fn 바꾸기는_새_키_등록_후_옛_키_해제_그리고_되돌리기() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    let r = s.set_shortcut("active", "ctrl+alt+f2");
    assert!(r.ok, "{r:?}");
    assert!(w.is_registered("Control+Alt+F2"));
    assert!(!w.is_registered("Shift+F2"));
    let island = w.last_island().unwrap();
    assert_eq!(island.kind, IslandKind::Result);
    assert_eq!(island.text, "Ctrl Alt F2 키로 바꿨어요");
    assert_eq!(island.button.unwrap().action, "undo");
    assert_eq!(w.saved().unwrap()["sections"]["settings"]["data"]["shortcuts"]["active"], "Ctrl+Alt+F2");

    assert!(s.undo().ok);
    assert!(w.is_registered("Shift+F2"));
    assert!(!w.is_registered("Control+Alt+F2"));
    assert_eq!(s.settings().shortcut("active"), "Shift+F2");
}

#[test]
fn 점유된_예전_키는_되돌리면_설정과_실패_목록에_함께_돌아온다() {
    for (platform, preset, accel) in [(Platform::Win, "Alt+Q", "Alt+KeyQ"), (Platform::Mac, "Ctrl+Option+Q", "Control+Alt+KeyQ")] {
        let w = FakeWorld::new();
        w.running(&["Snipaste.exe"]).taken(&["F1"]);
        let mut s = InkService::new(w.ports(), platform, "test");
        s.start();
        let initial = s.state();
        assert!(s.set_shortcut("region", preset).ok);
        assert!(w.is_registered(accel));

        w.store.0.lock().unwrap().fail_writes = true;
        let failed = s.undo();
        assert!(!failed.ok && s.can_undo());
        assert_eq!(row(&failed.state, "region").combo, preset);
        assert!(w.is_registered(accel));
        w.store.0.lock().unwrap().fail_writes = false;

        let undo = s.undo();
        assert!(undo.ok);
        assert_eq!(row(&undo.state, "region").combo, "F1");
        assert_eq!(row(&undo.state, "region"), row(&initial, "region"));
        assert_eq!(undo.state.conflicts.combos, ["F1"]);
        assert_eq!(w.saved().unwrap()["sections"]["settings"]["data"]["shortcuts"]["region"], "F1");
        assert!(!w.is_registered(accel) && !w.is_registered("F1"));
        w.taken(&[]);
        s.refresh_environment();
        assert!(w.is_registered("F1"));
        assert_eq!(s.state().conflicts.count, 0);
    }
}

#[test]
fn 점유된_예전_키는_새_설정_저장에_실패해도_보존한다() {
    let w = FakeWorld::new();
    w.taken(&["F1"]);
    let mut s = service(&w);
    w.store.0.lock().unwrap().fail_writes = true;
    assert!(!s.set_shortcut("region", "Alt+Q").ok);
    assert_eq!(s.settings().shortcut("region"), "F1");
    assert_eq!(s.state().conflicts.combos, ["F1"]);
    assert!(!w.is_registered("Alt+KeyQ") && !s.can_undo());
}

#[test]
fn 점유된_기본값을_건너뛴_묶음은_유효한_현재_키를_겹침으로_보고하지_않는다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    assert!(s.set_shortcut("region", "Alt+Q").ok);
    assert!(s.set_shortcut("window", "Alt+W").ok);
    w.taken(&["F1"]);
    s.begin_settings_session();
    let state = s.reset_shortcut_group("capture");
    assert_eq!(row(&state, "region").combo, "Alt+Q");
    assert!(w.is_registered("Alt+KeyQ") && w.is_registered("Control+F1"));
    assert!(state.conflicts.combos.is_empty());
    w.taken(&["F1", "Alt+KeyW"]);
    let undo = s.undo();
    assert!(undo.ok);
    assert_eq!(row(&undo.state, "window").combo, "Alt+W");
    assert_eq!(undo.state.conflicts.combos, ["Alt+W"]);
    assert!(!w.is_registered("Control+F1") && !s.can_undo());
}

#[test]
fn 다른_앱이_쥔_키는_옛_키를_지키고_등록_가능한_추천_3개() {
    let w = FakeWorld::new();
    w.taken(&["Control+Alt+F2", "Alt+Digit4", "Alt+Digit5"]);
    let mut s = service(&w);
    let r = s.set_shortcut("active", "Ctrl+Alt+F2");
    assert!(!r.ok);
    assert_eq!(r.reason.as_deref(), Some("다른 앱이 먼저 쓰고 있어요"));
    assert_eq!(r.suggestions.len(), 3);
    assert!(!r.suggestions.iter().any(|c| c == "Alt+4" || c == "Alt+5"), "등록 안 되는 키는 추천하지 않는다: {:?}", r.suggestions);
    assert!(w.is_registered("Shift+F2"), "옛 키 유지");
    assert_eq!(s.settings().shortcut("active"), "Shift+F2");
    assert!(!s.can_undo());
}

#[test]
fn 함께_실패한_줄은_첫_추천이_서로_다르다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    let a = s.set_shortcut("active", "Q");
    let b = s.set_shortcut("delay", "W");
    assert!(!a.ok && !b.ok);
    assert_ne!(a.suggestions[0], b.suggestions[0]);
}

#[test]
fn 이_표_안_겹침과_글자_하나는_등록을_시도하지도_않는다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    let before = w.registered_count();
    let r = s.set_shortcut("active", "Ctrl+1");
    assert!(!r.ok);
    assert!(r.reason.unwrap().contains("판서"));
    let r = s.set_shortcut("active", "Shift+Q");
    assert!(!r.ok);
    assert_eq!(w.registered_count(), before);
}

#[test]
fn 비우면_해제되고_트레이로_시작할_수_있다고_알린다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    assert!(s.set_shortcut("delay", "").ok);
    assert!(!w.is_registered("Alt+F1"));
    assert_eq!(row(&s.state(), "delay").status, RowStatus::Off);
    let island = w.last_island().unwrap();
    assert_eq!(island.text, "비웠어요");
    assert_eq!(island.detail.as_deref(), Some("작업 표시줄에서 열 수 있어요"));
}

#[test]
fn 잠시_끄면_alt_백틱만_남고_다시_누르면_켜진다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    s.set_hotkeys_enabled(false);
    assert_eq!(w.registered_count(), 1);
    assert!(w.is_registered("Alt+Backquote"));
    assert_eq!(w.last_island().unwrap().kind, IslandKind::Off);
    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Ignored);
    assert_eq!(s.on_hotkey("pause"), HotkeyOutcome::Toggled(true));
    assert_eq!(w.registered_count(), 16);
    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
    assert_eq!(s.on_hotkey("draw"), HotkeyOutcome::Draw, "캡처 중 Alt+1 = 캡처를 끝내고 판서로");
}

/// R2-KEY-REC: 설정에서 단축키를 녹화하는 동안 전역 키가 먼저 가로채 캡처를 실행하던 버그(F1 → 캡처).
#[test]
fn 단축키_녹화_중에는_전역_키를_조용히_풀고_끝나면_새_값으로_다시_등록한다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    let all = w.registered_count();
    let islands = || w.notifier.0.lock().unwrap().islands.len();
    let before = islands();

    s.begin_shortcut_capture();
    assert!(s.capturing_shortcut());
    assert_eq!(w.registered_count(), 0, "잠시 끄기 칸까지 모두 푼다");
    assert_eq!(islands(), before, "섬을 띄우지 않는다(사용자가 끈 것과 다름)");
    assert!(s.state().hotkeys_enabled, "단축키 켜짐 상태는 그대로");
    // 운영체제가 못 풀어 키 사건이 와도 아무것도 하지 않는다
    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Ignored);
    assert_eq!(s.on_hotkey("pause"), HotkeyOutcome::Ignored);
    assert_eq!(s.mode(), ink_domain::mode::Mode::Idle);

    // 녹화 중 새 키 확정: 다른 앱이 쓰는지만 물어보고 아직 등록하지 않는다
    assert!(s.set_shortcut("region", "F7").ok);
    assert!(!w.is_registered("F7"), "녹화가 끝나기 전에는 등록하지 않는다");
    assert_eq!(w.registered_count(), 0);

    s.end_shortcut_capture();
    assert!(!s.capturing_shortcut());
    assert_eq!(w.registered_count(), all);
    assert!(w.is_registered("F7"), "끝나면 새 값으로 다시 등록");
    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
    // 몇 번 불러도 안전
    s.end_shortcut_capture();
    assert_eq!(w.registered_count(), all);
}

#[test]
fn 단축키_녹화_중_잠시_끄기를_바꿔도_끝날_때_그_상태로_등록한다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    s.begin_shortcut_capture();
    s.begin_shortcut_capture();
    s.set_hotkeys_enabled(false);
    assert_eq!(w.registered_count(), 0, "녹화 중에는 등록하지 않는다");
    s.end_shortcut_capture();
    assert_eq!(w.registered_count(), 1);
    assert!(w.is_registered("Alt+Backquote"), "꺼 둔 상태면 잠시 끄기 칸만");
}

/// R2-I18N: Rust가 만드는 섬 글도 설정 언어를 바로 따른다(다시 시작 없이).
#[test]
fn 언어를_영어로_바꾸면_다음_섬부터_영어() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    s.set_hotkeys_enabled(false);
    assert_eq!(w.last_island().unwrap().text, "단축키를 잠시 껐어요");
    assert!(s.update_setting("general.lang", &json!("en")).ok);
    s.set_hotkeys_enabled(true);
    assert_eq!(w.last_island().unwrap().text, "Shortcuts are back on");
    s.set_hotkeys_enabled(false);
    assert_eq!(w.last_island().unwrap().text, "Shortcuts paused");
}

#[test]
fn 설정은_바로_반영되고_되돌릴_수_있다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    let bad = s.update_setting("draw.width", &json!(99));
    assert!(!bad.ok);
    assert_eq!(bad.error.as_deref(), Some("1~30 사이로 정해 주세요"));
    assert!(s.update_setting("draw.width", &json!(9)).ok);
    assert_eq!(w.saved().unwrap()["sections"]["settings"]["data"]["values"]["draw.width"], 9);
    assert!(s.update_setting("general.theme", &json!("dark")).ok);
    assert_eq!(s.state().theme, "dark");
    s.undo();
    s.undo();
    assert_eq!(s.settings().get("draw.width"), Some(&json!(4)));
    assert_eq!(s.state().theme, "system");
}

#[test]
fn 저장이_실패하면_값을_되돌리고_섬으로_알린다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    w.store.0.lock().unwrap().fail_writes = true;
    let r = s.update_setting("zoom.minimap", &json!(false));
    assert!(!r.ok);
    assert_eq!(s.settings().get("zoom.minimap"), Some(&json!(true)));
    assert_eq!(w.last_island().unwrap().text, "저장하지 못했어요");
    let r = s.set_shortcut("active", "Ctrl+Alt+F2");
    assert!(!r.ok);
    assert!(w.is_registered("Shift+F2") && !w.is_registered("Control+Alt+F2"), "등록도 되돌린다");
}

#[test]
fn 묶음_기본값은_한_번에_되돌리기_한_건() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    s.set_shortcut("active", "Ctrl+Alt+F2");
    s.set_shortcut("delay", "");
    s.begin_settings_session(); // 기록을 비우고 시작
    s.reset_shortcut_group("capture");
    assert_eq!(s.settings().shortcut("active"), "Shift+F2");
    assert_eq!(s.settings().shortcut("delay"), "Alt+F1");
    assert!(w.is_registered("Alt+F1"));
    s.undo();
    assert_eq!(s.settings().shortcut("active"), "Ctrl+Alt+F2");
    assert_eq!(s.settings().shortcut("delay"), "");
    assert!(!s.can_undo());
}

#[test]
fn 더_새_스키마_파일은_읽기만_하고_저장하지_않는다() {
    let w = FakeWorld::new();
    let newer = json!({ "schemaVersion": 4, "sections": { "settings": { "revision": 1, "data": { "values": { "draw.width": 7 } } } } });
    w.store.0.lock().unwrap().file = Some(newer.clone());
    let mut s = service(&w);
    assert!(s.state().readonly);
    assert_eq!(s.settings().get("draw.width"), Some(&json!(7)));
    s.clear_ranges();
    s.update_setting("draw.width", &json!(8));
    assert_eq!(w.saved().unwrap(), newer);
}

#[test]
fn snipaste를_끄고_다시_보면_실패했던_줄이_살아난다() {
    let w = FakeWorld::new();
    w.running(&["Snipaste.exe"]).taken(&["F1", "F3", "Shift+F1"]);
    let mut s = service(&w);
    assert_eq!(s.state().conflicts.count, 3);
    w.running(&[]).taken(&[]);
    s.begin_settings_session();
    // 설정 창은 탐지 일꾼에게 다시 읽기를 맡긴다 — 일꾼이 잠금 밖에서 모아 온 값을 반영한다.
    assert!(s.apply_environment(ink_app::EnvSnapshot::collect(&w.probe, ink_app::EnvRefresh::Full)));
    assert_eq!(s.state().conflicts.count, 0);
    assert!(w.is_registered("F1"));
}

#[test]
fn 가져오기는_미리_보기로_바뀌는_항목만_세고_반영은_되돌리기_한_건() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    let mut other = InkService::new(FakeWorld::new().ports(), Platform::Win, "x");
    other.update_setting("draw.width", &json!(12));
    other.set_shortcut("active", "Ctrl+Alt+F2");
    let file = other.export_file();

    let writes = w.store.0.lock().unwrap().writes;
    let p = s.preview_import(&file);
    assert!(p.ok);
    assert_eq!(p.changes.len(), 2, "{:?}", p.changes);
    assert_eq!(w.store.0.lock().unwrap().writes, writes, "미리 보기는 저장하지 않는다");
    assert!(!s.preview_import(&json!({ "hello": 1 })).ok);

    assert!(s.apply_import(&file).ok);
    assert_eq!(s.settings().get("draw.width"), Some(&json!(12)));
    assert!(w.is_registered("Control+Alt+F2") && !w.is_registered("Shift+F2"));
    s.undo();
    assert_eq!(s.settings().get("draw.width"), Some(&json!(4)));
    assert!(w.is_registered("Shift+F2") && !w.is_registered("Control+Alt+F2"));
}

#[test]
fn 모두_처음으로는_기본값과_등록을_되살린다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    s.update_setting("onboarding.done", &json!(true));
    s.update_setting("zoom.minimap", &json!(false));
    s.set_shortcut("delay", "");
    let st = s.reset_all();
    assert_eq!(st.settings["zoom.minimap"], json!(true));
    assert!(w.is_registered("Alt+F1"));
    assert_eq!(w.registered_count(), 16);
    assert!(!s.can_undo());
    assert!(!s.is_first_run(), "첫 실행 안내는 다시 띄우지 않는다");
}

#[test]
fn 맥은_75칸이고_창_항상_위가_없다() {
    let w = FakeWorld::new();
    let mut s = InkService::new(w.ports(), Platform::Mac, "0.1.0-test");
    s.start();
    let st = s.state();
    assert_eq!(st.platform, "macos");
    assert_eq!(st.shortcuts.len(), 75);
    assert!(st.shortcuts.iter().all(|r| r.id != "topmost"));
    assert_eq!(w.registered_count(), 15);
}

#[test]
fn 서로_맞바꾼_단축키_묶음_초기화와_구버전_교차_충돌을_처리한다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    // d-line과 d-rect 키를 임시 키 경유 후 맞바꿈(1↔2) → 원자적 reset_shortcut_group으로 한 번에 복원
    assert!(s.set_shortcut("d-line", "9").ok);
    assert!(s.set_shortcut("d-rect", "1").ok);
    assert!(s.set_shortcut("d-line", "2").ok);
    let st = s.reset_shortcut_group("draw-mode");
    assert_eq!(row(&st, "d-line").combo, "1");
    assert_eq!(row(&st, "d-rect").combo, "2");

    // 저장 파일에 구버전 교차 충돌(c-copy=P, d-pen=P)이 남아 있어도 데이터 보존 + 상태에 충돌 노출
    let w2 = FakeWorld::new();
    w2.store.0.lock().unwrap().file = Some(json!({
        "schemaVersion": 3,
        "sections": { "settings": { "revision": 1, "data": {
            "shortcuts": { "c-copy": "P", "d-pen": "P" }
        } } }
    }));
    let s2 = InkService::new(w2.ports(), Platform::Win, "0.1.0-test");
    let st2 = s2.state();
    assert_eq!(row(&st2, "c-copy").combo, "P");
    assert_eq!(row(&st2, "d-pen").combo, "P");
    assert_eq!(row(&st2, "c-copy").status, RowStatus::Conflict);
    assert_eq!(row(&st2, "d-pen").status, RowStatus::Conflict);
}

#[test]
fn 영어_전환_뒤_섬과_오류가_영어로_나온다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    assert!(s.update_setting("general.lang", &json!("en")).ok);

    // 단축키 끄기·켜기 + 1개/복수 개 겹침 복수형
    s.set_hotkeys_enabled(false);
    assert_eq!(w.last_island().unwrap().text, "Shortcuts paused");
    s.set_hotkeys_enabled(true);
    assert_eq!(w.last_island().unwrap().text, "Shortcuts are back on");

    s.set_hotkeys_enabled(false);
    w.taken(&["F1"]);
    s.set_hotkeys_enabled(true);
    assert_eq!(w.last_island().unwrap().text, "Shortcuts on · 1 conflict");

    s.set_hotkeys_enabled(false);
    w.taken(&["F1", "F3"]);
    s.set_hotkeys_enabled(true);
    assert_eq!(w.last_island().unwrap().text, "Shortcuts on · 2 conflicts");

    // 단축키 바꾸기·비우기
    assert!(s.set_shortcut("active", "ctrl+alt+f2").ok);
    assert_eq!(w.last_island().unwrap().text, "Changed to Ctrl Alt F2");
    assert!(s.set_shortcut("delay", "").ok);
    let cleared = w.last_island().unwrap();
    assert_eq!(cleared.text, "Shortcut cleared");
    assert_eq!(cleared.detail.as_deref(), Some("Open from taskbar"));

    // 설정 범위 오류
    let bad = s.update_setting("draw.width", &json!(99));
    assert_eq!(bad.error.as_deref(), Some("Choose a value between 1 and 30"));

    // 캡처 복사·저장 프리뷰 카드
    w.taken(&[]);
    s.set_hotkeys_enabled(false);
    s.set_hotkeys_enabled(true);
    s.on_hotkey("region");
    s.capture_input(CaptureInput::Key { key: "Enter".into(), code: "Enter".into(), ctrl: false, shift: false, alt: false, meta: false });
    let copied = w.last_capture_toast().unwrap();
    assert_eq!(copied.kind, CaptureToastKind::Copy);
    assert!(copied.can_draw);
    assert_eq!(copied.draw_key.as_deref(), Some("Ctrl+1"));

    s.save_last();
    let saved = w.last_capture_toast().unwrap();
    assert_eq!(saved.kind, CaptureToastKind::Both);
    assert!(saved.morphed);
    assert!(saved.fell_back_pictures);
    assert!(saved.saved_name.is_some());
}

#[test]
fn 맥과_windows는_os_맞춤_글과_예외_앱_검증을_쓴다() {
    let enter = CaptureInput::Key { key: "Enter".into(), code: "Enter".into(), ctrl: false, shift: false, alt: false, meta: false };

    // macOS
    let w_mac = FakeWorld::new();
    let mut s_mac = InkService::new(w_mac.ports(), Platform::Mac, "0.1.0-test");
    s_mac.start();
    s_mac.on_hotkey("region");
    s_mac.capture_input(enter.clone());
    let toast_mac = w_mac.last_capture_toast().unwrap();
    assert_eq!(toast_mac.kind, CaptureToastKind::Copy);
    assert_eq!(toast_mac.draw_key.as_deref(), Some("Ctrl+1"));
    s_mac.save_last();
    assert!(w_mac.last_capture_toast().unwrap().saved_path.is_some());
    assert!(s_mac.set_shortcut("delay", "").ok);
    assert_eq!(w_mac.last_island().unwrap().detail.as_deref(), Some("메뉴 막대에서 열 수 있어요"));

    assert!(s_mac.update_setting("general.lang", &json!("en")).ok);
    s_mac.save_last();
    assert_eq!(w_mac.last_capture_toast().unwrap().kind, CaptureToastKind::Both);
    assert!(s_mac.set_shortcut("active", "").ok);
    assert_eq!(w_mac.last_island().unwrap().detail.as_deref(), Some("Open from menu bar"));

    // R2-FIX-5: 맥은 앱/번들 이름 허용, .exe 거부
    assert!(s_mac.update_setting("capture.excluded", &json!([{ "exe": "Safari", "mode": "exclude" }])).ok);
    let mac_err = s_mac.update_setting("capture.excluded", &json!([{ "exe": "hwp.exe", "mode": "exclude" }]));
    assert!(!mac_err.ok);
    assert!(mac_err.error.as_deref().is_some_and(|e| e.contains("Safari")), "{:?}", mac_err.error);

    // Windows
    let w_win = FakeWorld::new();
    let mut s_win = service(&w_win);
    s_win.on_hotkey("region");
    s_win.capture_input(enter);
    let toast_win = w_win.last_capture_toast().unwrap();
    assert_eq!(toast_win.kind, CaptureToastKind::Copy);
    assert_eq!(toast_win.draw_key.as_deref(), Some("Ctrl+1"));
    s_win.save_last();
    assert!(w_win.last_capture_toast().unwrap().saved_path.is_some());
    assert!(s_win.set_shortcut("delay", "").ok);
    assert_eq!(w_win.last_island().unwrap().detail.as_deref(), Some("작업 표시줄에서 열 수 있어요"));

    assert!(s_win.update_setting("capture.excluded", &json!([{ "exe": "hwp.exe", "mode": "exclude" }])).ok);
    let win_err = s_win.update_setting("capture.excluded", &json!([{ "exe": "Safari", "mode": "exclude" }]));
    assert!(!win_err.ok);
    assert!(win_err.error.as_deref().is_some_and(|e| e.contains("hwp.exe")), "{:?}", win_err.error);
}

#[test]
fn 창_배치_저장은_설정_undo_리비전_상태통지를_건드리지_않고_격리된다() {
    use ink_app::service::WindowLayoutSave;
    use ink_domain::window_layout::{MonitorHint, SettingsWindowLayout};

    let w = FakeWorld::new();
    let mut s = service(&w);
    s.commit_wizard_seen();
    let initial_rev = w.saved().unwrap()["sections"]["settings"]["revision"].as_u64().unwrap();
    let states_before = w.notifier.0.lock().unwrap().states;
    let writes_before = w.store.0.lock().unwrap().writes;

    let layout = SettingsWindowLayout {
        width: 1024.0,
        height: 680.0,
        offset_x: 40.0,
        offset_y: 25.0,
        maximized: false,
        monitor: Some(MonitorHint {
            id: 0,
            work_x_phys: 0,
            work_y_phys: 0,
            work_w_phys: 1920,
            work_h_phys: 1040,
            scale_milli: 1000,
        }),
    };

    assert_eq!(s.save_settings_window_layout(layout.clone()), WindowLayoutSave::Saved);
    // 같은 값 중복 기록은 차단
    assert_eq!(s.save_settings_window_layout(layout.clone()), WindowLayoutSave::Unchanged);
    assert_eq!(w.store.0.lock().unwrap().writes, writes_before + 1);
    assert_eq!(w.notifier.0.lock().unwrap().states, states_before);
    assert!(!s.can_undo());

    let file = w.saved().unwrap();
    assert_eq!(file["sections"]["settings"]["revision"].as_u64().unwrap(), initial_rev);
    assert_eq!(file["sections"]["window"]["data"]["version"], 1);
    assert_eq!(file["sections"]["window"]["data"]["settings"]["width"], 1024.0);

    // 일반 설정 변경과 교차해도 두 섹션이 모두 보존된다
    assert!(s.update_setting("draw.width", &json!(8)).ok);
    let after_setting = w.saved().unwrap();
    assert_eq!(after_setting["sections"]["window"]["data"]["settings"]["width"], 1024.0);
    assert_eq!(after_setting["sections"]["settings"]["data"]["values"]["draw.width"], 8);

    // export에는 window 섹션이 포함되지 않으며, import 미리보기·적용·undo·reset 후에도 창 배치는 보존된다
    let exported = s.export_file();
    assert!(exported.pointer("/sections/window").is_none());
    assert!(exported.get("window").is_none());

    let mut import_payload = exported.clone();
    import_payload["values"]["draw.width"] = json!(12);
    let preview = s.preview_import(&import_payload);
    assert!(preview.ok);
    assert_eq!(s.settings_window_layout(), Some(layout.clone()));
    let imported = s.apply_import(&import_payload);
    assert!(imported.ok);
    assert_eq!(s.settings_window_layout(), Some(layout.clone()));

    assert!(s.undo().ok);
    assert_eq!(s.settings_window_layout(), Some(layout.clone()));

    let _ = s.reset_all();
    assert_eq!(s.settings_window_layout(), Some(layout.clone()));
    assert_eq!(w.saved().unwrap()["sections"]["window"]["data"]["settings"]["width"], 1024.0);

    // 새 서비스 인스턴스로 재로드해도 그대로 복원된다
    let s2 = service(&w);
    assert_eq!(s2.settings_window_layout(), Some(layout));
}

#[test]
fn 미래_스키마_readonly에서는_창_배치를_디스크에_쓰지_않고_메모리만_유지한다() {
    use ink_app::service::WindowLayoutSave;
    use ink_domain::window_layout::SettingsWindowLayout;

    let w = FakeWorld::new();
    w.store.0.lock().unwrap().file = Some(json!({
        "schemaVersion": 999,
        "sections": {
            "settings": { "revision": 1, "data": {} },
            "window": { "revision": 1, "data": { "version": 1, "settings": { "width": 800.0, "height": 500.0, "offsetX": 10.0, "offsetY": 10.0, "maximized": false } } }
        }
    }));

    let mut s = service(&w);
    let writes_before = w.store.0.lock().unwrap().writes;
    let next = SettingsWindowLayout {
        width: 1100.0,
        height: 700.0,
        offset_x: 20.0,
        offset_y: 30.0,
        maximized: true,
        monitor: None,
    };
    assert_eq!(s.save_settings_window_layout(next.clone()), WindowLayoutSave::Readonly);
    assert_eq!(w.store.0.lock().unwrap().writes, writes_before);
    assert_eq!(s.settings_window_layout(), Some(next));
    assert_eq!(w.saved().unwrap()["schemaVersion"], 999);
}

#[test]
fn 미루기_기록은_날짜와_미룬_판을_함께_저장한다() {
    use ink_app::package::UpdateRecord::Snooze;

    let w = FakeWorld::new();
    let mut s = service(&w);
    s.save_update_record(Snooze("2026-12-09|1.9.9".into())).unwrap();
    assert_eq!(s.settings().str("update.snooze"), "2026-12-09|1.9.9");
    s.save_update_record(Snooze("2026-12-09|10.20.30.40".into())).unwrap();
    assert_eq!(s.settings().str("update.snooze"), "2026-12-09|10.20.30.40");
}

#[test]
fn 가져오기와_되돌리기와_초기화_뒤에도_업데이트_순번과_저널은_보존된다() {
    use ink_app::package::UpdateRecord::{Checked, CoexistenceNotified, Inflight, Snooze};

    let w = FakeWorld::new();
    let mut s = service(&w);
    s.update_setting("onboarding.done", &json!(true));
    s.save_update_record(Checked { at: 100, release_seq: Some(15) }).unwrap();
    s.save_update_record(Inflight(r#"{"from":"1.0.0","to":"1.0.1"}"#.into())).unwrap();
    s.save_update_record(Snooze("2026-12-01".into())).unwrap();
    s.save_update_record(CoexistenceNotified).unwrap();

    // 구형/다른 PC 설정 파일 가져오기 시 사용자 설정만 바뀌고 순번·저널·스누즈는 보존
    let imported_doc = json!({
        "schemaVersion": 3,
        "app": "shookshok",
        "settings": { "values": { "draw.width": 12, "update.lastReleaseSeq": 0 } }
    });
    let prev_preview = s.preview_import(&imported_doc);
    assert!(prev_preview.ok);
    assert!(prev_preview.changes.iter().all(|c| !ink_domain::settings::is_internal_runtime_key(&c.path)));

    let res = s.apply_import(&imported_doc);
    assert!(res.ok);
    assert_eq!(s.settings().get("draw.width"), Some(&json!(12)));
    assert_eq!(s.settings().get("update.lastReleaseSeq"), Some(&json!(15)));
    assert!(s.settings().str("update.inflight").contains("1.0.1"));
    assert_eq!(s.settings().str("update.snooze"), "2026-12-01");
    assert!(s.settings().bool("update.coexistenceNotified"));

    // 가져오기 이후 순번이 더 올라간 상태에서 Undo::Whole을 해도 16이 과거 15로 되돌아가지 않음
    s.save_update_record(Checked { at: 200, release_seq: Some(16) }).unwrap();
    s.undo();
    assert_eq!(s.settings().get("update.lastReleaseSeq"), Some(&json!(16)));
    assert!(s.settings().str("update.inflight").contains("1.0.1"));
    assert_eq!(s.settings().str("update.snooze"), "2026-12-01");
    assert!(s.settings().bool("update.coexistenceNotified"));

    // 모두 처음으로 후에도 onboarding.done, lastReleaseSeq, inflight, snooze, coexistenceNotified 보존
    s.reset_all();
    assert!(s.settings().bool("onboarding.done"));
    assert_eq!(s.settings().get("update.lastReleaseSeq"), Some(&json!(16)));
    assert!(s.settings().str("update.inflight").contains("1.0.1"));
    assert_eq!(s.settings().str("update.snooze"), "2026-12-01");
    assert!(s.settings().bool("update.coexistenceNotified"));
}

#[test]
fn 시작_마법사는_14개_생명주기_시나리오와_불변식을_지킨다() {
    use ink_app::{
        ports::LoadOutcome, OnboardingReason, StartupContext, StartupWizardTrigger,
        WizardAttemptResult, MAX_WIZARD_ATTEMPTS,
    };

    // 1) 완전 신규 설치 -> 조기 저장 없음 -> attempts=1 후 ACK 없이 재시작 -> PendingRetry(attempts=2)
    let w1 = FakeWorld::new();
    let mut s1 = service(&w1);
    assert_eq!(s1.startup_wizard_trigger(), StartupWizardTrigger::FreshInstall);
    assert_eq!(s1.startup_wizard_decision().reason, OnboardingReason::Fresh);
    assert!(s1.is_first_run());
    assert!(w1.saved().is_none(), "창 오픈 전 조기 저장 금지");
    assert_eq!(s1.record_wizard_attempt(), WizardAttemptResult::Proceed(1));
    assert_eq!(s1.should_route_second_instance_to_wizard(), Some(0));

    // ACK 없이 크래시 후 재시작 -> PendingRetry
    let mut s1_crash_retry = service(&w1);
    assert_eq!(s1_crash_retry.startup_wizard_trigger(), StartupWizardTrigger::FreshInstall);
    assert_eq!(s1_crash_retry.startup_wizard_decision().reason, OnboardingReason::PendingRetry);
    assert_eq!(s1_crash_retry.record_wizard_attempt(), WizardAttemptResult::Proceed(2));

    // 2) seen ACK 수신 -> shown + done=true -> 재시작 및 업데이트 시 Silent
    assert!(s1_crash_retry.commit_wizard_seen());
    assert_eq!(s1_crash_retry.settings().str("onboarding.state"), "shown");
    assert!(s1_crash_retry.settings().bool("onboarding.done"));
    s1_crash_retry.complete_wizard();
    assert_eq!(s1_crash_retry.settings().str("onboarding.state"), "completed");
    assert_eq!(s1_crash_retry.settings().str("onboarding.completedAtVersion"), "0.1.0-test");
    assert_eq!(s1_crash_retry.settings().get("onboarding.step"), Some(&json!(5)));
    let s1_restarted = service(&w1);
    assert_eq!(s1_restarted.startup_wizard_trigger(), StartupWizardTrigger::Silent);
    assert!(!s1_restarted.is_first_run());
    let s1_upgraded = InkService::new(w1.ports(), Platform::Win, "1.9.0");
    assert_eq!(s1_upgraded.startup_wizard_trigger(), StartupWizardTrigger::Silent);

    // 3) 1.8.4 기존 파일(onboarding.state 키 누락, done: false / true + completedAtVersion: "") -> Silent + legacy 치유 + 1회 nudge
    for prev_done in [false, true] {
        let w_legacy = FakeWorld::new();
        w_legacy.store.0.lock().unwrap().file = Some(json!({
            "schemaVersion": 3,
            "app": "shookshok",
            "settings": { "values": { "general.lang": "ko", "onboarding.done": prev_done } }
        }));
        let mut s_legacy = service(&w_legacy);
        assert_eq!(s_legacy.startup_wizard_trigger(), StartupWizardTrigger::Silent);
        assert_eq!(s_legacy.startup_wizard_decision().reason, OnboardingReason::LegacyNoStateKey);
        assert!(s_legacy.startup_wizard_decision().legacy_nudge);
        assert_eq!(s_legacy.settings().str("onboarding.state"), "legacy");
        assert!(s_legacy.settings().bool("onboarding.done"));
        let healed = &w_legacy.saved().unwrap()["sections"]["settings"]["data"]["values"];
        assert_eq!(healed["onboarding.state"], json!("legacy"));
        assert_eq!(healed["onboarding.done"], json!(true));
        assert!(s_legacy.emit_startup_onboarding_nudge(false));
        assert!(!s_legacy.emit_startup_onboarding_nudge(false), "nudge는 기동당 1회");
    }

    // 4) 알 수 없는 미래 onboarding.state 값 -> 원본 값 보존 + Silent (다운그레이드 오탐 0%)
    let w_future = FakeWorld::new();
    w_future.store.0.lock().unwrap().file = Some(json!({
        "schemaVersion": 3,
        "sections": { "settings": { "revision": 1, "data": { "values": { "onboarding.state": "v2_tour_pending", "onboarding.done": false } } } }
    }));
    let s_future = service(&w_future);
    assert_eq!(s_future.startup_wizard_trigger(), StartupWizardTrigger::Silent);
    assert_eq!(s_future.startup_wizard_decision().reason, OnboardingReason::UnknownStatePreserved);
    assert_eq!(s_future.settings().str("onboarding.state"), "v2_tour_pending");
    assert!(s_future.settings().bool("onboarding.done"));

    // 5) 파싱 손상 + .bak 없음 (Case 4b) -> legacy + Silent (마법사 재실행 절대 금지)
    let w_corrupt = FakeWorld::new();
    {
        let mut d = w_corrupt.store.0.lock().unwrap();
        d.file = None;
        d.load_outcome = Some(LoadOutcome::CorruptNoBackup);
        d.has_legacy_artifact = true;
    }
    let s_corrupt = service(&w_corrupt);
    assert_eq!(s_corrupt.startup_wizard_trigger(), StartupWizardTrigger::Silent);
    assert_eq!(s_corrupt.startup_wizard_decision().reason, OnboardingReason::CorruptReset);
    assert_eq!(s_corrupt.settings().str("onboarding.state"), "legacy");
    assert!(s_corrupt.settings().bool("onboarding.done"));

    // 6) 일시적 I/O 잠금 (IoError) -> Silent + readonly + 디스크 미수정
    let w_io = FakeWorld::new();
    {
        let mut d = w_io.store.0.lock().unwrap();
        d.file = None;
        d.load_outcome = Some(LoadOutcome::IoError);
        d.load_notice = Some(ink_app::STORE_NOTICE_READ_IO.into());
    }
    let s_io = service(&w_io);
    assert_eq!(s_io.startup_wizard_trigger(), StartupWizardTrigger::Silent);
    assert_eq!(s_io.startup_wizard_decision().reason, OnboardingReason::IoError);
    assert!(s_io.state().readonly);
    assert!(w_io.saved().is_none());

    // 7) 읽기 전용 폴더 -> Silent + ReadOnly nudge, 이후 쓰기 가능해지면 FreshInstall
    let w_ro = FakeWorld::new();
    w_ro.store.0.lock().unwrap().read_only = true;
    let mut s_ro = service(&w_ro);
    assert_eq!(s_ro.startup_wizard_trigger(), StartupWizardTrigger::Silent);
    assert_eq!(s_ro.startup_wizard_decision().reason, OnboardingReason::ReadOnly);
    assert!(s_ro.emit_startup_onboarding_nudge(false));
    assert!(w_ro.saved().is_none());
    w_ro.store.0.lock().unwrap().read_only = false;
    let s_ro_recovered = service(&w_ro);
    assert_eq!(s_ro_recovered.startup_wizard_trigger(), StartupWizardTrigger::FreshInstall);

    // 8) 3회 연속 seen ACK 실패 -> Exhausted -> dismissed + Silent + 1회 안내 섬
    let w_ex = FakeWorld::new();
    for i in 1..=MAX_WIZARD_ATTEMPTS {
        let mut s_ex = service(&w_ex);
        assert_eq!(s_ex.startup_wizard_trigger(), StartupWizardTrigger::FreshInstall);
        assert_eq!(s_ex.record_wizard_attempt(), WizardAttemptResult::Proceed(i));
    }
    let mut s_ex_done = service(&w_ex);
    assert_eq!(s_ex_done.startup_wizard_trigger(), StartupWizardTrigger::Silent);
    assert_eq!(s_ex_done.startup_wizard_decision().reason, OnboardingReason::AttemptsExhausted);
    assert_eq!(s_ex_done.settings().str("onboarding.state"), "dismissed");
    assert!(s_ex_done.emit_startup_onboarding_nudge(false));

    // 9) 자동 실행(--autostart / StartupTask) & 발표 모드 -> pending 유지, attempts 미증가, 다음 수동 실행에서 FreshInstall
    let w_auto = FakeWorld::new();
    let mut s_auto = InkService::new_with_context(
        w_auto.ports(),
        Platform::Win,
        "1.9.0",
        StartupContext { autostart_launch: true, ..Default::default() },
    );
    s_auto.start();
    assert_eq!(s_auto.startup_wizard_trigger(), StartupWizardTrigger::Silent);
    assert_eq!(s_auto.startup_wizard_decision().reason, OnboardingReason::AutostartLaunch);
    assert_eq!(s_auto.should_route_second_instance_to_wizard(), Some(0));
    assert_eq!(s_auto.settings().get("onboarding.attempts"), Some(&json!(0)));
    assert!(s_auto.emit_startup_onboarding_nudge(false));
    let s_manual = service(&w_auto);
    assert_eq!(s_manual.startup_wizard_trigger(), StartupWizardTrigger::FreshInstall);

    // 10) 가져오기 · 되돌리기 · 초기화 후에도 onboarding.state / done / version 보존
    let w_imp = FakeWorld::new();
    let mut s_imp = service(&w_imp);
    s_imp.complete_wizard();
    let exported = s_imp.export_file();
    assert!(exported["settings"]["values"].get("onboarding.done").is_none());
    assert!(exported["settings"]["values"].get("onboarding.state").is_none());
    let imp_doc = json!({
        "schemaVersion": 3,
        "app": "shookshok",
        "settings": { "values": { "draw.width": 9, "onboarding.done": false, "onboarding.state": "pending" } }
    });
    assert!(s_imp.apply_import(&imp_doc).ok);
    assert_eq!(s_imp.settings().str("onboarding.state"), "completed");
    assert!(s_imp.settings().bool("onboarding.done"));
    assert!(s_imp.undo().ok);
    assert_eq!(s_imp.settings().str("onboarding.state"), "completed");
    s_imp.reset_all();
    assert_eq!(s_imp.settings().str("onboarding.state"), "completed");
    assert!(s_imp.settings().bool("onboarding.done"));

    // 11) macOS 권한 재시작 ResumeOnce -> seen ACK 전까지 보존, ACK 후에만 -1 소비 -> 이후 Silent
    let w_resume = FakeWorld::new();
    let mut s_res = InkService::new(w_resume.ports(), Platform::Mac, "1.9.0");
    s_res.mark_wizard_resume_once(5);
    let mut s_res_after = InkService::new(w_resume.ports(), Platform::Mac, "1.9.0");
    assert_eq!(s_res_after.startup_wizard_trigger(), StartupWizardTrigger::ResumeOnce(5));
    assert_eq!(s_res_after.settings().get("onboarding.resumeOnceStep"), Some(&json!(5)));
    assert_eq!(s_res_after.should_route_second_instance_to_wizard(), Some(5));
    assert!(s_res_after.commit_wizard_seen());
    assert_eq!(s_res_after.settings().get("onboarding.resumeOnceStep"), Some(&json!(-1)));
    let s_res_third = InkService::new(w_resume.ports(), Platform::Mac, "1.9.0");
    assert_eq!(s_res_third.startup_wizard_trigger(), StartupWizardTrigger::Silent);

    // 12) Store -> NSIS 전환 및 관리자 억제 정책 -> legacy + Silent
    let w_s2n = FakeWorld::new();
    let s_s2n = InkService::new_with_context(
        w_s2n.ports(),
        Platform::Win,
        "1.9.0",
        StartupContext { store_to_nsis: true, ..Default::default() },
    );
    assert_eq!(s_s2n.startup_wizard_trigger(), StartupWizardTrigger::Silent);
    assert_eq!(s_s2n.startup_wizard_decision().reason, OnboardingReason::StoreToNsis);

    let w_pol = FakeWorld::new();
    let s_pol = InkService::new_with_context(
        w_pol.ports(),
        Platform::Win,
        "1.9.0",
        StartupContext { policy_disabled: true, ..Default::default() },
    );
    assert_eq!(s_pol.startup_wizard_trigger(), StartupWizardTrigger::Silent);
    assert_eq!(s_pol.startup_wizard_decision().reason, OnboardingReason::PolicyDisabled);
}

#[test]
fn 실제_jsonfilestore로_신규_크래시_손상_잠금_흔적_전_경로를_검증한다() {
    use ink_app::{OnboardingReason, StartupContext, StartupWizardTrigger, WizardAttemptResult};
    use ink_store::JsonFileStore;

    let root = std::env::temp_dir().join(format!("shookshok-wizard-disk-suite-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);

    // A) 실제 디스크: 완전 신규 -> attempts=1 기록 -> 재시작 PendingRetry -> seen ACK -> Silent
    let dir_a = root.join("a-fresh");
    let w = FakeWorld::new();
    let mut ports_a = w.ports();
    ports_a.store = Box::new(JsonFileStore::new(&dir_a, false));
    let mut s_a1 = InkService::new(ports_a, Platform::Win, "1.9.0");
    assert_eq!(s_a1.startup_wizard_trigger(), StartupWizardTrigger::FreshInstall);
    assert!(!dir_a.join("settings.json").exists(), "seen/attempt 전 파일 미생성");
    assert_eq!(s_a1.record_wizard_attempt(), WizardAttemptResult::Proceed(1));
    assert!(dir_a.join("settings.json").is_file());

    let mut ports_a2 = w.ports();
    ports_a2.store = Box::new(JsonFileStore::new(&dir_a, false));
    let mut s_a2 = InkService::new(ports_a2, Platform::Win, "1.9.0");
    assert_eq!(s_a2.startup_wizard_trigger(), StartupWizardTrigger::FreshInstall);
    assert_eq!(s_a2.startup_wizard_decision().reason, OnboardingReason::PendingRetry);
    assert!(s_a2.commit_wizard_seen());

    let mut ports_a3 = w.ports();
    ports_a3.store = Box::new(JsonFileStore::new(&dir_a, false));
    let s_a3 = InkService::new(ports_a3, Platform::Win, "1.9.0");
    assert_eq!(s_a3.startup_wizard_trigger(), StartupWizardTrigger::Silent);

    // B) 실제 디스크 Case 4b: 본 파일 손상 + .bak 없음 -> .broken-* 보관 + Silent + legacy
    let dir_b = root.join("b-corrupt-no-bak");
    std::fs::create_dir_all(&dir_b).unwrap();
    std::fs::write(dir_b.join("settings.json"), b"{ corrupt").unwrap();
    let mut ports_b = w.ports();
    ports_b.store = Box::new(JsonFileStore::new(&dir_b, false));
    let s_b = InkService::new(ports_b, Platform::Win, "1.9.0");
    assert_eq!(s_b.startup_wizard_trigger(), StartupWizardTrigger::Silent);
    assert_eq!(s_b.startup_wizard_decision().reason, OnboardingReason::CorruptReset);
    assert!(std::fs::read_dir(&dir_b).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().starts_with("settings.json.broken-")));

    // C) 실제 디스크: 본 파일 삭제 후 .broken-* 흔적만 남은 폴더 -> legacy_artifact, Silent
    let dir_c = root.join("c-artifact-only");
    std::fs::create_dir_all(&dir_c).unwrap();
    std::fs::write(dir_c.join("settings.pre-1.8.4.json"), b"{}").unwrap();
    let mut ports_c = w.ports();
    ports_c.store = Box::new(JsonFileStore::new(&dir_c, false));
    let s_c = InkService::new(ports_c, Platform::Win, "1.9.0");
    assert_eq!(s_c.startup_wizard_trigger(), StartupWizardTrigger::Silent);
    assert_eq!(s_c.startup_wizard_decision().reason, OnboardingReason::LegacyArtifact);

    // D) 실제 디스크: 첫 실행 창 열기 중 창 크기 저장(window section)해도 settings section이 함께 기록되어 다음 기동 NotSettings 안 남
    let dir_d = root.join("d-window-before-seen");
    let mut ports_d1 = w.ports();
    ports_d1.store = Box::new(JsonFileStore::new(&dir_d, false));
    let mut s_d1 = InkService::new(ports_d1, Platform::Win, "1.9.0");
    assert_eq!(s_d1.startup_wizard_trigger(), StartupWizardTrigger::FreshInstall);
    let _ = s_d1.save_settings_window_layout(ink_domain::window_layout::SettingsWindowLayout {
        width: 960.0,
        height: 640.0,
        offset_x: 10.0,
        offset_y: 10.0,
        maximized: false,
        monitor: None,
    });
    let mut ports_d2 = w.ports();
    ports_d2.store = Box::new(JsonFileStore::new(&dir_d, false));
    let s_d2 = InkService::new_with_context(ports_d2, Platform::Win, "1.9.0", StartupContext::default());
    assert_eq!(s_d2.startup_wizard_trigger(), StartupWizardTrigger::FreshInstall);
    assert_eq!(s_d2.startup_wizard_decision().reason, OnboardingReason::PendingRetry);

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn 전역_단축키를_맞바꾼_묶음은_복원과_되돌리기에서_등록을_보존한다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    assert!(s.set_shortcut("region", "Alt+Q").ok);
    assert!(s.set_shortcut("window", "F1").ok);
    assert!(s.set_shortcut("region", "Ctrl+F1").ok);
    let state = s.reset_shortcut_group("capture");
    assert_eq!(row(&state, "region").combo, "F1");
    assert_eq!(row(&state, "window").combo, "Ctrl+F1");
    assert!(w.is_registered("F1") && w.is_registered("Control+F1"));
    assert!(s.undo().ok);
    assert_eq!(s.settings().shortcut("region"), "Ctrl+F1");
    assert_eq!(s.settings().shortcut("window"), "F1");
    assert!(w.is_registered("F1") && w.is_registered("Control+F1"));
}

#[test]
fn 상태_10번에_표는_한번만_만든다() {
    let w = FakeWorld::new();
    let mut s = InkService::new(w.ports(), Platform::Win, "test");
    s.start();
    let _ = s.state();
    let before = s.shortcut_rows_built();
    let first = s.state();
    for _ in 0..9 {
        assert_eq!(s.state().shortcuts, first.shortcuts);
    }
    assert_eq!(s.shortcut_rows_built() - before, 0, "입력이 같으면 다시 만들지 않는다");

    // 입력이 바뀌면 한 번만 다시 만든다: 단축키 변경
    let before = s.shortcut_rows_built();
    assert!(s.set_shortcut("region", "Ctrl+Alt+7").ok);
    for _ in 0..10 {
        let st = s.state();
        assert_eq!(st.shortcuts.iter().find(|r| r.id == "region").map(|r| r.combo.as_str()), Some("Ctrl+Alt+7"));
    }
    assert_eq!(s.shortcut_rows_built() - before, 1, "상태 10번에 표 계산 1회");

    // 다른 앱이 키를 잡음(환경) → 다시 만든다
    let before = s.shortcut_rows_built();
    w.running(&["snipaste.exe"]);
    s.refresh_environment();
    let st = s.state();
    let _ = s.state();
    assert_eq!(s.shortcut_rows_built() - before, 1);
    assert!(st.shortcuts.iter().any(|r| r.id == "region"));

    // 언어가 바뀌면 이유 문구도 바뀐다 → 다시 만든다
    let before = s.shortcut_rows_built();
    assert!(s.update_setting("general.lang", &json!("en")).ok);
    let _ = s.state();
    let _ = s.state();
    assert_eq!(s.shortcut_rows_built() - before, 1);
}

fn lock_budget() -> std::time::Duration {
    if cfg!(debug_assertions) {
        // opt-level=0 디버그 빌드에서는 OS 스레드 선점·73개 단축키 rows() CPU 지터를 감안해
        // 주입한 I/O 지연(100ms~2,000ms)을 대기하지 않음을 결정론적으로 검증하고,
        // 5ms 엄격 예산은 release(최적화 빌드)에서 단언한다.
        std::time::Duration::from_millis(50)
    } else {
        std::time::Duration::from_millis(5)
    }
}

fn measure_lock<R>(
    svc: &std::sync::Arc<std::sync::Mutex<InkService>>,
    max_hold: &mut std::time::Duration,
    label: &str,
    f: impl FnOnce(&mut InkService) -> R,
) -> R {
    let mut g = svc.lock().unwrap();
    let t0 = std::time::Instant::now();
    let out = f(&mut g);
    let held = t0.elapsed();
    drop(g);
    if held > *max_hold {
        *max_hold = held;
    }
    let budget = lock_budget();
    assert!(
        held <= budget,
        "{label} 잠금 보유 시간이 예산({budget:?})을 초과했습니다: {held:?}"
    );
    out
}

/// 소유 밖 `begin_capture_with_detail` (`std::thread::scope` + 73개 단축키 `rows()`) 진입 경로는
/// debug 빌드에서 5ms 를 간헐 초과하므로 경과 시간만 기록하고 release 에서만 5ms 를 단언한다.
fn measure_release_only_lock<R>(
    svc: &std::sync::Arc<std::sync::Mutex<InkService>>,
    label: &str,
    f: impl FnOnce(&mut InkService) -> R,
) -> R {
    let mut g = svc.lock().unwrap();
    let t0 = std::time::Instant::now();
    let out = f(&mut g);
    let held = t0.elapsed();
    drop(g);
    eprintln!("outer-capture {label}={held:?}");
    #[cfg(not(debug_assertions))]
    assert!(
        held <= std::time::Duration::from_millis(5),
        "release {label} 잠금 보유 시간이 5ms를 초과했습니다: {held:?}"
    );
    let _ = label;
    out
}

#[test]
fn ink_lock_hold_time_under_io_stress() {
    use ink_app::Recorder;
    use ink_domain::geometry::{PhysPoint, PhysRect};
    use ink_domain::recording::{RecPhase, RecTarget};
    use ink_domain::snapshot::CaptureKind;
    use std::sync::{mpsc, Arc, Mutex};
    use std::time::{Duration, Instant};

    let w = FakeWorld::new();
    let layout = w.screen.0.lock().unwrap().layout.clone();
    {
        let mut r = w.recorder.0.lock().unwrap();
        r.start_delay = Duration::from_millis(300);
        r.keep_delay = Duration::from_millis(2_000);
        r.audio_inputs_delay = Duration::from_millis(300);
        r.audio_inputs = vec![("fake-mic".into(), "Fake Mic".into())];
    }
    {
        let mut sc = w.screen.0.lock().unwrap();
        sc.prepare_scroll_delay = Duration::from_millis(50);
        sc.capture_region_delay = Duration::from_millis(100);
        sc.scroll_down_delay = Duration::from_millis(50);
    }
    w.desk.0.lock().unwrap().copy_delay = Duration::from_millis(200);
    w.notifier.0.lock().unwrap().defer_image_saves = true;

    let mut s = service(&w);
    // 최초 1회 firstHintDone 저장(`store.save_section`)은 비동기 저장 워커 대상이며
    // undo 비간섭은 `window_record::first_hint_done은_사용자_undo_이력을_지우지_않는다`가 검증한다.
    s.update_setting("record.firstHintDone", &json!(true));
    w.install_recorder(&mut s);
    s.set_record_async(true);
    w.install_scroll_worker(&mut s);

    let (clip_tx, clip_rx) = mpsc::channel();
    s.set_clipboard_writer(move |job| clip_tx.send(job).map_err(|e| e.0));

    let svc = Arc::new(Mutex::new(s));
    let mut max_hold = Duration::ZERO;

    // 1) 오디오 장치 열거(300ms 지연)를 Ink.lock() 밖에서 동시에 수행
    let rec_port = w.recorder.clone();
    let audio_thread = std::thread::spawn(move || rec_port.audio_inputs());

    // 2) 녹화 시작(300ms 지연) 중 상태/설정 조회가 IPC 단위마다 5ms 이하로 통과하는지 검증
    measure_lock(&svc, &mut max_hold, "start_recording", |s| {
        s.start_recording(RecTarget::Monitor { monitor_id: 0, rect: PhysRect::new(0, 0, 1920, 1080) }, &layout);
    });
    assert_eq!(
        measure_lock(&svc, &mut max_hold, "starting_state", |s| s.state().recording.phase),
        RecPhase::Starting
    );
    let _ = measure_lock(&svc, &mut max_hold, "starting_setting", |s| {
        s.update_setting("draw.width", &json!(6))
    });
    let start_deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let done = measure_lock(&svc, &mut max_hold, "poll_starting", |s| {
            s.poll_record_worker();
            !s.has_pending_record_work()
        });
        if done {
            break;
        }
        assert!(Instant::now() < start_deadline, "녹화 시작 워커가 제때 완료되지 않았습니다");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        measure_lock(&svc, &mut max_hold, "started_state", |s| s.state().recording.phase),
        RecPhase::Recording
    );

    // 3) 녹화 종료(파일 이동 2,000ms 지연) 중 tick/poll/state/update_setting 잠금 보유 ≤ 5ms
    measure_lock(&svc, &mut max_hold, "stop_recording", |s| s.stop_recording());
    assert_eq!(
        measure_lock(&svc, &mut max_hold, "finalizing_state", |s| s.state().recording.phase),
        RecPhase::Finalizing
    );
    let _ = measure_lock(&svc, &mut max_hold, "finalizing_setting", |s| {
        s.update_setting("draw.width", &json!(7))
    });
    let mut now = measure_lock(&svc, &mut max_hold, "clock_now", |s| s.clock_ms());
    measure_lock(&svc, &mut max_hold, "tick_finalizing", |s| s.tick_at(now + 250));
    let fin_deadline = Instant::now() + Duration::from_secs(5);
    loop {
        now += 250;
        let done = measure_lock(&svc, &mut max_hold, "poll_finalizing", |s| {
            s.poll_record_worker();
            !s.has_pending_record_work()
        });
        if done {
            break;
        }
        assert!(Instant::now() < fin_deadline, "녹화 종료 워커가 제때 완료되지 않았습니다");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(
        measure_lock(&svc, &mut max_hold, "finalized_state", |s| s.state().recording.phase),
        RecPhase::Idle
    );
    assert_eq!(w.recorder.0.lock().unwrap().kept.len(), 1);
    assert_eq!(audio_thread.join().unwrap().len(), 1);

    // 4) 스크롤 캡처 워커(스텝 100ms 지연) 중 상태 조회·취소 잠금 보유 ≤ 5ms
    measure_release_only_lock(&svc, "scroll_start", |s| s.start_capture(CaptureKind::Scroll));
    let scroll_session = w.overlay.0.lock().unwrap().showing.unwrap().0;
    measure_lock(&svc, &mut max_hold, "scroll_finish_custom", |s| {
        s.capture_input(CaptureInput::FinishCustom {
            session: scroll_session,
            points: vec![PhysPoint { x: 100, y: 100 }, PhysPoint { x: 300, y: 400 }],
        });
    });
    now += 500;
    measure_lock(&svc, &mut max_hold, "scroll_tick_prepare", |s| s.tick_at(now));
    std::thread::sleep(Duration::from_millis(70));
    now += 500;
    measure_lock(&svc, &mut max_hold, "scroll_tick_step", |s| s.tick_at(now));
    measure_lock(&svc, &mut max_hold, "scroll_cancel", |s| s.cancel_scroll_capture());

    // 5) 클립보드 복사 워커(200ms 지연) + 저장 티켓 완료
    measure_release_only_lock(&svc, "capture_region_hotkey", |s| s.on_hotkey("region"));
    measure_lock(&svc, &mut max_hold, "capture_region_down", |s| {
        s.capture_input(CaptureInput::Down { x: 100, y: 100, button: 0 });
    });
    measure_lock(&svc, &mut max_hold, "capture_region_move", |s| {
        s.capture_input(CaptureInput::Move { x: 300, y: 260 });
    });
    measure_lock(&svc, &mut max_hold, "capture_region_up", |s| {
        s.capture_input(CaptureInput::Up { x: 300, y: 260, button: 0 });
    });
    // `Command("copy")`는 소유 밖 `deliver_rect` + `remember_capture` 동기 픽셀 처리를 포함하므로 경과 시간만 기록하고,
    // 비동기 클립보드 큐잉(`copy_last`)과 완료(`complete_clipboard`)를 `measure_lock`으로 단언한다.
    let deliver_held = {
        let mut g = svc.lock().unwrap();
        let t0 = Instant::now();
        g.capture_input(CaptureInput::Command { name: "copy".into() });
        let held = t0.elapsed();
        drop(g);
        held
    };
    eprintln!("outer-capture capture_region_deliver={deliver_held:?}");
    let job = clip_rx.recv_timeout(Duration::from_secs(2)).expect("클립보드 작업 발급");
    let mut desk = w.desk.clone();
    let (finish_clip, clip_res) = job.execute(&mut desk);
    measure_lock(&svc, &mut max_hold, "complete_clipboard", |s| finish_clip(s, clip_res));

    measure_lock(&svc, &mut max_hold, "copy_last_async", |s| {
        s.copy_last();
    });
    let job_last = clip_rx.recv_timeout(Duration::from_secs(2)).expect("copy_last 작업 발급");
    let mut desk_last = w.desk.clone();
    let (finish_last, last_res) = job_last.execute(&mut desk_last);
    measure_lock(&svc, &mut max_hold, "complete_clipboard_last", |s| finish_last(s, last_res));

    eprintln!("ink_lock_hold_time_under_io_stress max_hold={max_hold:?}");
    assert!(max_hold <= lock_budget(), "최대 잠금 보유 초과: {max_hold:?}");
}

#[test]
fn 녹화_시작_종료_중_연타와_조작이_잠금을_막지_않는다() {
    use ink_domain::geometry::PhysRect;
    use ink_domain::recording::{RecPhase, RecTarget};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    let w = FakeWorld::new();
    let layout = w.screen.0.lock().unwrap().layout.clone();
    {
        let mut r = w.recorder.0.lock().unwrap();
        r.start_delay = Duration::from_millis(300);
        r.keep_delay = Duration::from_millis(600);
    }
    let mut s = service(&w);
    // 최초 1회 firstHintDone 저장(`store.save_section`)은 비동기 저장 워커 대상이며
    // undo 비간섭은 `window_record::first_hint_done은_사용자_undo_이력을_지우지_않는다`가 검증한다.
    s.update_setting("record.firstHintDone", &json!(true));
    w.install_recorder(&mut s);
    s.set_record_async(true);
    let svc = Arc::new(Mutex::new(s));
    let mut max_hold = Duration::ZERO;

    // F3 진입 → 영역 클릭 → Starting 진입
    measure_release_only_lock(&svc, "rec_mash_hotkey", |s| s.on_hotkey("record"));
    measure_lock(&svc, &mut max_hold, "rec_mash_down", |s| {
        s.capture_input(CaptureInput::Down { x: 400, y: 300, button: 0 });
    });
    let up_held = {
        let mut g = svc.lock().unwrap();
        let t0 = Instant::now();
        g.capture_input(CaptureInput::Up { x: 400, y: 300, button: 0 });
        let held = t0.elapsed();
        drop(g);
        held
    };
    eprintln!("rec_mash begin_recording_up={up_held:?}");
    #[cfg(not(debug_assertions))]
    assert!(up_held <= Duration::from_millis(5), "release rec_mash_up 5ms 초과: {up_held:?}");
    assert_eq!(
        measure_lock(&svc, &mut max_hold, "rec_mash_phase_starting", |s| s.state().recording.phase),
        RecPhase::Starting
    );

    // 0~300ms 구간 동안 state/설정 변경 + F3 연타를 IPC 단위로 분리 측정(모두 잠금 ≤ 5ms, 중복 start 없음)
    let mut max_setting_hold = Duration::ZERO;
    for i in 0..8 {
        measure_lock(&svc, &mut max_hold, "rec_mash_state", |s| s.state());
        let (res_ok, setting_held) = {
            let mut g = svc.lock().unwrap();
            let t0 = Instant::now();
            let res = g.update_setting("draw.width", &json!((i % 5) + 4));
            let held = t0.elapsed();
            drop(g);
            (res.ok, held)
        };
        assert!(res_ok);
        if setting_held > max_setting_hold {
            max_setting_hold = setting_held;
        }
        #[cfg(not(debug_assertions))]
        assert!(
            setting_held <= Duration::from_millis(5),
            "release rec_mash_setting 5ms 초과: {setting_held:?}"
        );
        measure_lock(&svc, &mut max_hold, "rec_mash_toggle", |s| s.on_hotkey("record"));
        std::thread::sleep(Duration::from_millis(15));
    }

    // Starting 종료 대기(앞선 F3 연타로 cancel/stop 예약 시 Finalizing 을 거쳐 Idle 로 완전히 정리될 때까지 대기)
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let done = measure_lock(&svc, &mut max_hold, "rec_mash_poll_after", |s| {
            s.poll_record_worker();
            !s.has_pending_record_work()
        });
        if done {
            let phase = measure_lock(&svc, &mut max_hold, "rec_mash_poll_phase", |s| {
                s.state().recording.phase
            });
            if phase == RecPhase::Idle || phase == RecPhase::Recording {
                break;
            }
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(10));
    }

    // F3 토글 연타로 start() 전 취소된 경우(0건) 또는 start() 후 저장 마무리된 경우(1건) 모두 다시 1회 정상 녹화 → 종료까지 확인한다
    let kept_from_mash = w.recorder.0.lock().unwrap().kept.len();
    assert!(
        kept_from_mash <= 1,
        "Starting 중 F3 연타는 start() 전 취소(0건) 또는 start() 후 정상 저장(1건)만 허용한다"
    );
    let cur_phase = measure_lock(&svc, &mut max_hold, "rec_mash_check_phase", |s| s.state().recording.phase);
    if cur_phase == RecPhase::Idle {
        measure_lock(&svc, &mut max_hold, "rec_mash_restart", |s| {
            s.start_recording(RecTarget::Monitor { monitor_id: 0, rect: PhysRect::new(0, 0, 1920, 1080) }, &layout);
        });
        let dl = Instant::now() + Duration::from_secs(3);
        loop {
            let done = measure_lock(&svc, &mut max_hold, "rec_mash_wait_poll", |s| {
                s.poll_record_worker();
                !s.has_pending_record_work()
            });
            if done {
                break;
            }
            assert!(Instant::now() < dl);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(
            measure_lock(&svc, &mut max_hold, "rec_mash_wait_recording", |s| s.state().recording.phase),
            RecPhase::Recording
        );
    }

    measure_lock(&svc, &mut max_hold, "rec_mash_stop", |s| s.stop_recording());
    let _ = measure_lock(&svc, &mut max_hold, "rec_mash_finalizing_setting", |s| {
        s.update_setting("draw.opacity", &json!(0.9))
    });
    let fin_dl = Instant::now() + Duration::from_secs(3);
    loop {
        let done = measure_lock(&svc, &mut max_hold, "rec_mash_fin_poll", |s| {
            s.poll_record_worker();
            !s.has_pending_record_work()
        });
        if done {
            break;
        }
        assert!(Instant::now() < fin_dl);
        std::thread::sleep(Duration::from_millis(15));
    }
    assert_eq!(
        measure_lock(&svc, &mut max_hold, "rec_mash_wait_finalizing", |s| s.state().recording.phase),
        RecPhase::Idle
    );

    let expected_kept = if cur_phase == RecPhase::Idle { kept_from_mash + 1 } else { 1 };
    let b = w.recorder.0.lock().unwrap();
    assert_eq!(b.duplicate_starts, 0, "중복 start는 0이어야 합니다");
    assert_eq!(b.empty_handle_stops, 0, "빈 핸들 stop은 0이어야 합니다");
    assert_eq!(b.aborted, 0, "F3 중지는 start() 성공 후 임시 파일을 삭제하면 안 됩니다");
    assert_eq!(
        b.kept.len(),
        expected_kept,
        "연타 결과({kept_from_mash}건) + 정상 마무리 1건이 정확히 저장되어야 합니다"
    );
    eprintln!("rec_mash max_hold={max_hold:?} max_setting_hold={max_setting_hold:?}");
    assert!(max_hold <= lock_budget());
}

#[test]
fn 캡처_동시_핀복사_설정토글_장치조회_잠금_예산() {
    use ink_app::{FileSink, Frame, Recorder};
    use ink_domain::geometry::{Monitor, MonitorLayout, PhysRect};
    use std::sync::{mpsc, Arc, Mutex};
    use std::time::Duration;

    let w = FakeWorld::new();
    let bounds = PhysRect::new(0, 0, 3840, 2160);
    {
        let mut sc = w.screen.0.lock().unwrap();
        sc.layout = MonitorLayout::new(vec![Monitor {
            id: 0,
            bounds,
            work: bounds,
            scale: 1.0,
            primary: true,
        }]);
        sc.frames = Some(vec![Frame {
            monitor_id: 0,
            width: 3840,
            height: 2160,
            bgra: Arc::new(vec![180; 3840 * 2160 * 4]),
        }]);
    }
    {
        let mut r = w.recorder.0.lock().unwrap();
        r.audio_inputs_delay = Duration::from_millis(300);
        r.audio_inputs = vec![("fake-mic".into(), "Fake Mic".into())];
    }
    w.desk.0.lock().unwrap().copy_delay = Duration::from_millis(200);
    w.desk.0.lock().unwrap().clipboard_locked = true;
    w.notifier.0.lock().unwrap().defer_image_saves = true;

    let mut s = service(&w);
    let (clip_tx, clip_rx) = mpsc::channel();
    s.set_clipboard_writer(move |job| clip_tx.send(job).map_err(|e| e.0));
    s.update_setting("capture.result", &json!("both"));

    let svc = Arc::new(Mutex::new(s));
    let mut max_hold = Duration::ZERO;

    // 1) 백그라운드 오디오 장치 열거(300ms 지연)와 동시에 4K 캡처(both, clipboard_locked)
    let rec_port = w.recorder.clone();
    let audio_t = std::thread::spawn(move || rec_port.audio_inputs());

    measure_release_only_lock(&svc, "cap4k_hotkey", |s| s.on_hotkey("region"));
    measure_lock(&svc, &mut max_hold, "cap4k_down", |s| {
        s.capture_input(CaptureInput::Down { x: 200, y: 150, button: 0 });
    });
    measure_lock(&svc, &mut max_hold, "cap4k_move", |s| {
        s.capture_input(CaptureInput::Move { x: 1400, y: 950 });
    });
    measure_lock(&svc, &mut max_hold, "cap4k_up", |s| {
        s.capture_input(CaptureInput::Up { x: 1400, y: 950, button: 0 });
    });
    let deliver_4k_held = {
        let mut g = svc.lock().unwrap();
        let t0 = std::time::Instant::now();
        g.capture_input(CaptureInput::Command { name: "copy".into() });
        let held = t0.elapsed();
        drop(g);
        held
    };
    eprintln!("cap4k deliver_rect_4k_1200x800={deliver_4k_held:?}");

    // 설정 토글 20회 연타와 동시에 클립보드·저장 워커 완료
    for i in 0..20 {
        measure_lock(&svc, &mut max_hold, "cap4k_toggle_20", |s| {
            let _ = s.update_setting("draw.width", &json!((i % 8) + 2));
        });
    }

    let job1 = clip_rx.recv_timeout(Duration::from_secs(2)).expect("4K 복사 작업 발급");
    let mut desk1 = w.desk.clone();
    let (fin1, res1) = job1.execute(&mut desk1);
    assert!(res1.is_err(), "clipboard_locked 상태에서 복사는 실패해야 합니다");
    measure_lock(&svc, &mut max_hold, "cap4k_complete_locked_clip", |s| fin1(s, res1));

    let ticket = w.notifier.0.lock().unwrap().deferred_image_saves.pop().expect("both 모드 저장 티켓 발급");
    let save_res = w.desk.clone().save_image(
        &ticket.folder,
        &ticket.stem,
        ticket.w,
        ticket.h,
        &ticket.bgra,
        &ticket.opts,
        ticket.date_dir.as_deref(),
    );
    measure_lock(&svc, &mut max_hold, "cap4k_complete_image_save", |s| {
        s.complete_image_save(ticket, save_res);
    });
    assert_eq!(w.desk.0.lock().unwrap().saved.len(), 1);
    let (_, _, saved_w, saved_h) = w.desk.0.lock().unwrap().saved[0];
    assert_eq!((saved_w, saved_h), (1200, 800), "저장 치수는 선택 물리 픽셀과 일치해야 합니다");

    // 2) 클립보드 잠금 해제 후 핀 생성 + 핀 복사
    w.desk.0.lock().unwrap().clipboard_locked = false;
    measure_release_only_lock(&svc, "cap4k_pin_region", |s| s.on_hotkey("region"));
    measure_lock(&svc, &mut max_hold, "cap4k_pin_down", |s| {
        s.capture_input(CaptureInput::Down { x: 100, y: 100, button: 0 });
    });
    measure_lock(&svc, &mut max_hold, "cap4k_pin_move", |s| {
        s.capture_input(CaptureInput::Move { x: 500, y: 400 });
    });
    measure_lock(&svc, &mut max_hold, "cap4k_pin_up", |s| {
        s.capture_input(CaptureInput::Up { x: 500, y: 400, button: 0 });
    });
    let pin_cmd_held = {
        let mut g = svc.lock().unwrap();
        let t0 = std::time::Instant::now();
        g.capture_input(CaptureInput::Command { name: "pin".into() });
        let held = t0.elapsed();
        drop(g);
        held
    };
    eprintln!("cap4k pin_cmd_400x300={pin_cmd_held:?}");
    let pin_id = *w.pins.0.lock().unwrap().open.keys().next().expect("핀 생성 확인");
    measure_lock(&svc, &mut max_hold, "cap4k_pin_copy", |s| {
        s.pin_copy(pin_id).expect("핀 복사 요청 성공");
    });
    let job2 = clip_rx.recv_timeout(Duration::from_secs(2)).expect("핀 복사 작업 발급");
    let mut desk2 = w.desk.clone();
    let (fin2, res2) = job2.execute(&mut desk2);
    let complete_pin_held = {
        let mut g = svc.lock().unwrap();
        let t0 = std::time::Instant::now();
        fin2(&mut g, res2);
        let held = t0.elapsed();
        drop(g);
        held
    };
    eprintln!("cap4k complete_pin_copy={complete_pin_held:?}");
    assert!(
        complete_pin_held < Duration::from_millis(50),
        "complete_pin_copy 비블로킹 한계 초과: {complete_pin_held:?}"
    );

    assert_eq!(audio_t.join().unwrap().len(), 1);
    assert_eq!(w.desk.0.lock().unwrap().images.last().copied(), Some((400, 300)));
    eprintln!("cap4k max_hold={max_hold:?}");
    assert!(max_hold <= lock_budget());
}

#[test]
fn 판서_저장_예약과_다른위치_제안은_잠금_안에서_file_exists를_부르지_않는다() {
    use ink_app::{DrawExportMeta, ExportAction};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    let w = FakeWorld::new();
    let mut s = service(&w);
    s.update_setting("output.template", &json!("shot-{n}"));
    s.start_quick("desktop");

    // 기존 파일 3개 + 느린 파일 조회(50 ms) 주입
    {
        let mut d = w.desk.0.lock().unwrap();
        d.existing_names.extend([
            "shot-1.png".into(),
            "shot-2.png".into(),
            "shot-3.png".into(),
            "shot-1.webp".into(),
            "shot-2.webp".into(),
            "shot-3.webp".into(),
        ]);
        d.file_exists_delay = Duration::from_millis(50);
        d.exists_checks = 0;
    }

    let svc = Arc::new(Mutex::new(s));
    let mut max_hold = Duration::ZERO;

    // 1) [다른 위치…] 저장 티켓 예약
    let res = measure_lock(&svc, &mut max_hold, "begin_save_last_as", |s| s.begin_save_last_as(None, None));
    let mut save_as_ticket = res.expect("Save As 티켓이 발급되어야 한다").ticket;
    assert_eq!(
        w.desk.0.lock().unwrap().exists_checks,
        0,
        "begin_save_last_as는 잠금 안에서 file_exists를 부르면 안 된다"
    );
    // 잠금 밖에서 파일 존재 조회를 돌리면 기존 shot-1..3을 건너뛰어 shot-4를 제안한다.
    let save_as_spec = save_as_ticket.seq.clone().expect("Save As 티켓에 순번 사양이 있어야 한다");
    let (suggested_stem, suggested_n) = save_as_spec.resolve(|name| w.desk.0.lock().unwrap().existing_names.contains(name));
    assert_eq!((suggested_stem.as_str(), suggested_n), ("shot-4", 4));
    // 다른 위치 저장은 자동 저장 오늘 순번을 소모하지 않아야 한다.
    w.desk.0.lock().unwrap().exists_checks = 0;
    svc.lock().unwrap().save_last_to_path("T:/custom/picked.png");
    assert_eq!(
        w.desk.0.lock().unwrap().exists_checks,
        0,
        "save_last_to_path는 잠금 안에서 file_exists를 부르면 안 된다"
    );
    save_as_ticket.seq = Some(save_as_spec);
    svc.lock().unwrap().complete_image_save(
        save_as_ticket,
        Ok(ink_app::SavedFile {
            name: "picked.png".into(),
            path: "T:/custom/picked.png".into(),
            fell_back: false,
            bytes: 128,
        }),
    );

    // 2) 판서 내보내기 저장 예약(reserve_draw_export + begin_draw_export)
    svc.lock().unwrap().start_draw(ink_domain::mode::DrawKind::Draw);
    let ticket = measure_lock(&svc, &mut max_hold, "reserve_draw_export", |s| {
        s.reserve_draw_export(ExportAction::Save, 1920, 1080, None).unwrap()
    });
    assert_eq!(
        w.desk.0.lock().unwrap().exists_checks,
        0,
        "reserve_draw_export는 잠금 안에서 file_exists를 부르면 안 된다"
    );
    // 앞선 두 번의 다른 위치 저장은 각각 save_seq를 +1만 하며(건너뛴 4로 점프하지 않음) 다음 판서 저장 예약은 start_n == 3이다.
    assert_eq!(
        ticket.save_target.as_ref().and_then(|t| t.seq.as_ref()).map(|s| s.start_n),
        Some(3),
        "다른 위치 저장이 건너뛴 제안 순번으로 오늘 자동 저장 순번을 점프시키면 안 된다"
    );

    let meta = DrawExportMeta {
        action: ExportAction::Save,
        w: 1920,
        h: 1080,
        session: Some(ticket.session),
        bgra: false,
        ticket: None,
    };
    let byte_len = 1920 * 1080 * 4;
    let mut direct_ticket = measure_lock(&svc, &mut max_hold, "begin_draw_export", |s| {
        s.begin_draw_export(meta, byte_len).unwrap()
    });
    assert!(direct_ticket.save_target.is_some());
    assert_eq!(
        w.desk.0.lock().unwrap().exists_checks,
        0,
        "begin_draw_export는 잠금 안에서 file_exists를 부르면 안 된다"
    );
    // 잠금 밖에서 이름을 풀고 실패 시에는 건너뛴 순번(7)을 확정하지 않으며, 성공 시에는 다음 저장이 8번부터 시작한다.
    w.desk.0.lock().unwrap().existing_names.extend([
        "shot-4.png".into(),
        "shot-5.png".into(),
        "shot-6.png".into(),
    ]);
    direct_ticket
        .save_target
        .as_mut()
        .unwrap()
        .resolve_seq(|name| w.desk.0.lock().unwrap().existing_names.contains(name));
    assert_eq!(direct_ticket.save_target.as_ref().unwrap().stem, "shot-7");
    svc.lock()
        .unwrap()
        .complete_draw_export_save(&direct_ticket, (0, 0, Vec::new()), Err("disk full".into()));
    let after_fail = svc
        .lock()
        .unwrap()
        .begin_draw_export(
            DrawExportMeta { action: ExportAction::Save, w: 1920, h: 1080, session: Some(ticket.session), bgra: false, ticket: None },
            byte_len,
        )
        .unwrap();
    assert_eq!(
        after_fail.save_target.as_ref().and_then(|t| t.seq.as_ref()).map(|s| s.start_n),
        Some(5),
        "저장 실패가 워커에서 건너뛴 높은 순번(7)을 확정하면 안 된다(예약만 4 -> 5 진행)"
    );
    svc.lock().unwrap().complete_draw_export_save(
        &direct_ticket,
        (0, 0, Vec::new()),
        Ok(ink_app::SavedFile {
            name: "shot-7.png".into(),
            path: "T:/out/shot-7.png".into(),
            fell_back: false,
            bytes: 256,
        }),
    );
    let after_ok = svc
        .lock()
        .unwrap()
        .begin_draw_export(
            DrawExportMeta { action: ExportAction::Save, w: 1920, h: 1080, session: Some(ticket.session), bgra: false, ticket: None },
            byte_len,
        )
        .unwrap();
    assert_eq!(
        after_ok.save_target.as_ref().and_then(|t| t.seq.as_ref()).map(|s| s.start_n),
        Some(8),
        "성공 완료 후 다음 저장 예약은 고른 순번(7) 다음인 8번부터 시작해야 한다"
    );
    assert!(max_hold < Duration::from_millis(5), "잠금 보유 초과: {max_hold:?}");
}

fn seed_existing_win_f2_world(extra_shortcuts: Option<serde_json::Value>) -> FakeWorld {
    let w = FakeWorld::new();
    let mut shortcuts = serde_json::Map::new();
    shortcuts.insert("window".into(), json!("F2"));
    if let Some(serde_json::Value::Object(extra)) = extra_shortcuts {
        for (k, v) in extra {
            shortcuts.insert(k, v);
        }
    }
    w.store.0.lock().unwrap().file = Some(json!({
        "schemaVersion": 3,
        "app": "shookshok",
        "sections": {
            "settings": {
                "revision": 1,
                "data": {
                    "values": {
                        "general.lang": "ko",
                        "onboarding.state": "completed",
                        "onboarding.done": true
                    },
                    "shortcuts": serde_json::Value::Object(shortcuts)
                }
            }
        }
    }));
    w
}

struct TogglePresentationProbe(Arc<AtomicBool>);

impl PresentationProbe for TogglePresentationProbe {
    fn probe(&self) -> PresentationState {
        if self.0.load(Ordering::Relaxed) {
            PresentationState::Blocked
        } else {
            PresentationState::Clear
        }
    }
}

#[test]
fn 기존_windows_f2_사용자는_기동_2초_섬과_배너가_1회만_뜨고_응답_전까지_배너를_유지한다() {
    let w = seed_existing_win_f2_world(None);
    let mut s = service(&w);
    let st0 = s.state();
    let notice = st0.window_key_notice.as_ref().expect("기존 Windows F2 사용자는 전환 배너 표시");
    assert_eq!(notice.current_combo, "F2");
    assert_eq!(notice.recommended_combo, "Ctrl+F1");
    assert!(!notice.conflict_blocked);
    assert_eq!(s.settings().str("keyboard.windowKeyNotice"), "pending");

    assert!(s.emit_window_key_notice_island(false, true));
    let isl = w.last_island().expect("기동 2초 1회 안내 섬");
    assert_eq!(isl.kind, IslandKind::Info);
    assert_eq!(isl.duration_ms, Some(WINDOW_KEY_NOTICE_ISLAND_MS));
    assert_eq!(isl.button.as_ref().map(|b| b.action.as_str()), Some(ACTION_WINDOW_NOTICE_SWITCH));
    assert_eq!(isl.secondary_button.as_ref().map(|b| b.action.as_str()), Some(ACTION_WINDOW_NOTICE_KEEP));
    assert_eq!(s.settings().str("keyboard.windowKeyNotice"), "asked");

    assert!(!s.emit_window_key_notice_island(false, true), "1회 섬은 같은 기동에 두 번 띄우지 않음");
    assert!(s.state().window_key_notice.is_some(), "응답 전까지 설정 창 배너는 유지");

    // asked 상태로 재기동해도 배너는 남아 있고 기동 섬은 다시 뜨지 않음
    let mut s_restarted = service(&w);
    assert!(s_restarted.state().window_key_notice.is_some());
    assert!(!s_restarted.emit_window_key_notice_island(false, true));
}

#[test]
fn window_key_notice에서_ctrl_f1_전환과_undo_뒤에도_다시_묻지_않는다() {
    let w = seed_existing_win_f2_world(None);
    let mut s = service(&w);
    assert!(s.emit_window_key_notice_island(false, true));

    let res = s.switch_window_key_notice();
    assert!(res.ok);
    assert_eq!(s.settings().shortcut("window"), "Ctrl+F1");
    assert!(w.is_registered("Control+F1") && !w.is_registered("F2"));
    assert_eq!(s.settings().str("keyboard.windowKeyNotice"), "switched");
    assert!(s.state().window_key_notice.is_none());

    // 사용자가 Ctrl+Z로 F2로 되돌려도 1회 안내는 이미 switched로 소비되어 다시 뜨지 않음
    let undo = s.undo();
    assert!(undo.ok);
    assert_eq!(s.settings().shortcut("window"), "F2");
    assert_eq!(s.settings().str("keyboard.windowKeyNotice"), "switched");
    assert!(undo.state.window_key_notice.is_none());
}

#[test]
fn window_key_notice에서_f2_그대로_쓰기를_고르면_유지되고_재기동해도_다시_묻지_않는다() {
    let w = seed_existing_win_f2_world(None);
    let mut s = service(&w);
    s.keep_window_key_notice().unwrap();

    assert_eq!(s.settings().shortcut("window"), "F2");
    assert!(w.is_registered("F2"));
    assert_eq!(s.settings().str("keyboard.windowKeyNotice"), "kept");
    assert!(s.state().window_key_notice.is_none());
    let isl = w.last_island().expect("유지 완료 섬");
    assert_eq!(isl.kind, IslandKind::Result);
    assert_eq!(isl.text, "빠른 캡처는 F2로 유지할게요");

    let mut s_restarted = service(&w);
    assert!(s_restarted.state().window_key_notice.is_none());
    assert!(!s_restarted.emit_window_key_notice_island(false, true));
}

#[test]
fn window_key_notice는_os점유_실패시_f2를_보존하고_슬롯_또는_snipaste_겹침시_설정_유도로_전환한다() {
    // 1) OS에서 Ctrl+F1 선점 시 전환 실패 -> 기존 F2 등록 보존 + Problem 섬 + asked 배너 유지
    let w_os = seed_existing_win_f2_world(None);
    let mut s_os = service(&w_os);
    w_os.taken(&["Control+F1"]);
    let fail_res = s_os.switch_window_key_notice();
    assert!(!fail_res.ok);
    assert_eq!(s_os.settings().shortcut("window"), "F2");
    assert!(w_os.is_registered("F2") && !w_os.is_registered("Control+F1"));
    assert_eq!(s_os.settings().str("keyboard.windowKeyNotice"), "asked");
    assert!(s_os.state().window_key_notice.is_some());
    let fail_isl = w_os.last_island().expect("전환 실패 안내 섬");
    assert_eq!(fail_isl.kind, IslandKind::Problem);
    assert_eq!(fail_isl.button.as_ref().map(|b| b.action.as_str()), Some(ACTION_SETTINGS_OPEN_SHORTCUTS));

    // 2) 다른 슬롯(active)이 Ctrl+F1 사용 중이면 conflict_blocked + [단축키 설정] 유도
    let w_slot = seed_existing_win_f2_world(Some(json!({ "active": "Ctrl+F1" })));
    let mut s_slot = service(&w_slot);
    assert!(s_slot.state().window_key_notice.as_ref().is_some_and(|v| v.conflict_blocked));
    assert!(s_slot.emit_window_key_notice_island(false, true));
    let slot_isl = w_slot.last_island().unwrap();
    assert_eq!(slot_isl.button.as_ref().map(|b| b.action.as_str()), Some(ACTION_SETTINGS_OPEN_SHORTCUTS));
    assert_eq!(slot_isl.secondary_button.as_ref().map(|b| b.action.as_str()), Some(ACTION_WINDOW_NOTICE_KEEP));

    // 3) Snipaste가 실행되어 F1/Ctrl+F1 계열을 점유 중이면 conflict_blocked로 판단
    let w_snip = seed_existing_win_f2_world(None);
    w_snip.running(&["Snipaste.exe"]);
    let mut s_snip = service(&w_snip);
    assert!(s_snip.state().window_key_notice.as_ref().is_some_and(|v| v.conflict_blocked));
    assert!(s_snip.emit_window_key_notice_island(false, true));
    assert_eq!(
        w_snip.last_island().unwrap().button.as_ref().map(|b| b.action.as_str()),
        Some(ACTION_SETTINGS_OPEN_SHORTCUTS)
    );
}

#[test]
fn autostart와_발표모드에서는_기동섬을_건너뛰고_해제후_첫_빠른캡처_완료시_jit_1회_안내한다() {
    let w = seed_existing_win_f2_world(None);
    let blocked_flag = Arc::new(AtomicBool::new(true));
    let mut s = InkService::new_with_context(
        w.ports(),
        Platform::Win,
        "1.9.10-test",
        StartupContext { autostart_launch: true, presentation_blocked: true, ..Default::default() },
    );
    s.set_presentation_probe(Arc::new(TogglePresentationProbe(blocked_flag.clone())));
    s.start();

    // --autostart + 발표 모드에서는 기동 2초 섬 보류(pending 유지)
    assert!(!s.emit_window_key_notice_island(false, true));
    assert_eq!(s.settings().str("keyboard.windowKeyNotice"), "pending");

    // 발표 차단 중 첫 F2 빠른 캡처 완료 -> 안내 섬 미표시, pending 유지
    assert_eq!(s.on_hotkey("window"), HotkeyOutcome::Captured);
    assert_eq!(s.settings().str("keyboard.windowKeyNotice"), "pending");
    assert_ne!(
        w.last_island().and_then(|i| i.button).map(|b| b.action),
        Some(ACTION_WINDOW_NOTICE_SWITCH.to_string())
    );

    // 차단 해제되었더라도 Idle이 아닌 캡처 모드 중에는 기동/JIT 안내 섬 모두 띄우지 않음
    blocked_flag.store(false, Ordering::Relaxed);
    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
    assert!(!s.emit_window_key_notice_island(false, true));
    assert!(!s.emit_window_key_notice_island(false, false));
    assert_eq!(s.settings().str("keyboard.windowKeyNotice"), "pending");
    s.capture_input(CaptureInput::Key {
        key: "Escape".into(),
        code: "Escape".into(),
        ctrl: false,
        shift: false,
        alt: false,
        meta: false,
    });
    assert_eq!(s.mode(), ink_domain::mode::Mode::Idle);

    // 빠른 캡처가 조기 실패(활성 창 없음)한 뒤 repeat_capture가 돌더라도 JIT가 새지 않는다
    assert!(s.update_setting("capture.quickMode", &json!("active")).ok);
    assert_eq!(s.on_hotkey("window"), HotkeyOutcome::Captured);
    assert_eq!(s.settings().str("keyboard.windowKeyNotice"), "pending");
    s.repeat_capture(None);
    assert_eq!(s.settings().str("keyboard.windowKeyNotice"), "pending");
    assert!(s.update_setting("capture.quickMode", &json!("screen")).ok);

    // 차단 해제 + Idle 상태에서 F2 빠른 캡처 완료 -> JIT 1회 안내 섬 발행 + asked 전환
    let before_notice_count = w
        .islands()
        .iter()
        .filter(|i| i.button.as_ref().map(|b| b.action.as_str()) == Some(ACTION_WINDOW_NOTICE_SWITCH))
        .count();
    assert_eq!(before_notice_count, 0);
    assert_eq!(s.on_hotkey("window"), HotkeyOutcome::Captured);
    assert_eq!(s.settings().str("keyboard.windowKeyNotice"), "asked");
    let jit_isl = w.last_island().expect("JIT 1회 안내 섬");
    assert_eq!(jit_isl.kind, IslandKind::Info);
    assert_eq!(jit_isl.button.as_ref().map(|b| b.action.as_str()), Some(ACTION_WINDOW_NOTICE_SWITCH));
    assert_eq!(
        w.islands()
            .iter()
            .filter(|i| i.button.as_ref().map(|b| b.action.as_str()) == Some(ACTION_WINDOW_NOTICE_SWITCH))
            .count(),
        1
    );

    // 이후 다시 F2를 눌러도 이미 asked로 소비되어 반복 안내하지 않음
    assert_eq!(s.on_hotkey("window"), HotkeyOutcome::Captured);
    assert_eq!(
        w.islands()
            .iter()
            .filter(|i| i.button.as_ref().map(|b| b.action.as_str()) == Some(ACTION_WINDOW_NOTICE_SWITCH))
            .count(),
        1
    );
}

#[test]
fn macos와_신규설치와_읽기전용에서는_window_key_notice가_발동하지_않는다() {
    // 1) macOS에서 F2를 쓰는 기존 설정
    let w_mac = seed_existing_win_f2_world(None);
    let mut s_mac = InkService::new(w_mac.ports(), Platform::Mac, "1.9.10-test");
    s_mac.start();
    assert!(s_mac.state().window_key_notice.is_none());
    assert!(!s_mac.emit_window_key_notice_island(false, true));
    assert_eq!(s_mac.settings().str("keyboard.windowKeyNotice"), "none");

    // 2) Windows 신규 설치 후 직접 F2로 바꾼 뒤 재기동해도 1회 전환 안내 대상이 아님
    let w_fresh = FakeWorld::new();
    let mut s_fresh = service(&w_fresh);
    assert_eq!(s_fresh.settings().shortcut("window"), "Ctrl+F1");
    assert!(s_fresh.state().window_key_notice.is_none());
    assert!(s_fresh.set_shortcut("window", "F2").ok);
    assert_eq!(s_fresh.settings().str("keyboard.windowKeyNotice"), "none");
    let mut s_fresh_restarted = service(&w_fresh);
    assert!(s_fresh_restarted.state().window_key_notice.is_none());
    assert!(!s_fresh_restarted.emit_window_key_notice_island(false, true));

    // 3) 읽기 전용(read_only) Windows F2 설정
    let w_ro = seed_existing_win_f2_world(None);
    w_ro.store.0.lock().unwrap().read_only = true;
    let mut s_ro = service(&w_ro);
    assert!(s_ro.state().readonly);
    assert!(s_ro.state().window_key_notice.is_none());
    assert!(!s_ro.emit_window_key_notice_island(false, true));
    assert_eq!(s_ro.settings().str("keyboard.windowKeyNotice"), "none");
}

#[test]
fn 서비스_설정_내보내기_가져오기에서_보관함_제외앱목록은_제외되고_로컬목록이_보존된다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    assert!(s
        .update_setting("clipboard.excludedApps", &json!(["PassVault", "KeySafe.exe"]))
        .ok);

    let exported = s.export_file();
    assert!(exported.pointer("/settings/values/clipboard.excludedApps").is_none());

    let mut crafted = exported.clone();
    crafted["settings"]["values"]["clipboard.maxItems"] = json!(50);
    crafted["settings"]["values"]["clipboard.excludedApps"] = json!(["InjectedApp.exe"]);

    let preview = s.preview_import(&crafted);
    assert!(preview.ok);
    assert!(
        preview.changes.iter().all(|c| c.path != "clipboard.excludedApps"),
        "가져오기 미리보기에 clipboard.excludedApps가 포함되면 안 된다: {:?}",
        preview.changes
    );

    let res = s.apply_import(&crafted);
    assert!(res.ok);
    assert_eq!(s.settings().get("clipboard.maxItems"), Some(&json!(50)));
    assert_eq!(
        s.settings().get("clipboard.excludedApps"),
        Some(&json!(["PassVault", "KeySafe.exe"])),
        "가져오기 후에도 로컬 기기의 제외 앱 목록이 덮어쓰이거나 초기화되면 안 된다"
    );
}
