//! 기본 단축키 2판(그리기·확대·타이머·칠판 = Ctrl+1~4, 창 맨 위·보관함·붙이기·숨기기 = Alt+1~4) 이전 시험.
//!
//! 업데이트만으로는 기존 사용자의 키를 바꾸지 않는다. 옛 기본값을 그대로 쓰는 칸이 있으면 한 번 묻고,
//! [새 키로 바꾸기]는 그 칸만 바꾸며(직접 바꾼 칸은 그대로), 어느 쪽을 고르든 다시 묻지 않는다.

use ink_app::{
    HotkeyOutcome, InkService, IslandKind, ACTION_DEFAULTS_NOTICE_KEEP, ACTION_DEFAULTS_NOTICE_SWITCH, ACTION_SETTINGS_OPEN_SHORTCUTS,
    DEFAULTS_NOTICE_ISLAND_MS,
};
use ink_domain::settings::{DEFAULTS_V2_NOTICE_KEY, SHORTCUT_DEFAULTS_V1};
use ink_domain::shortcuts::Platform;
use ink_platform_fake::FakeWorld;
use serde_json::json;

const NEW_WIN: [(&str, &str); 8] = [
    ("draw", "Ctrl+1"),
    ("zoom", "Ctrl+2"),
    ("timer", "Ctrl+3"),
    ("board", "Ctrl+4"),
    ("topmost", "Alt+1"),
    ("clipboardVault", "Alt+2"),
    ("pin", "Alt+3"),
    ("pinToggle", "Alt+4"),
];

fn service_on(w: &FakeWorld, p: Platform) -> InkService {
    let mut s = InkService::new(w.ports(), p, "0.1.0-test");
    s.set_magnifier(w.magnifier_port());
    s.start();
    s
}

/// 1판 앱이 쓴 설정 파일 — 옛 기본값 그대로, 2판 질문 마커 없음. `extra`로 사용자가 바꾼 칸을 덮는다.
fn seed_v1_world(p: Platform, extra: serde_json::Value) -> FakeWorld {
    let w = FakeWorld::new();
    let mut shortcuts = serde_json::Map::new();
    if p == Platform::Win {
        shortcuts.insert("window".into(), json!("Ctrl+F1"));
    }
    for &(id, plat, old) in SHORTCUT_DEFAULTS_V1 {
        if plat == p {
            shortcuts.insert(id.into(), json!(old));
        }
    }
    if let serde_json::Value::Object(extra) = extra {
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

fn assert_v1_keys(s: &InkService, p: Platform) {
    for &(id, plat, old) in SHORTCUT_DEFAULTS_V1 {
        if plat == p {
            assert_eq!(s.settings().shortcut(id), old, "{p:?} {id}");
        }
    }
}

#[test]
fn 기존_사용자는_업데이트해도_키가_그대로이고_질문_섬은_한_번만_뜨며_답할_때까지_배너가_남는다() {
    let w = seed_v1_world(Platform::Win, json!({}));
    let mut s = service_on(&w, Platform::Win);
    assert_v1_keys(&s, Platform::Win);
    assert!(w.is_registered("Alt+Digit1") && w.is_registered("Alt+Shift+KeyD") && w.is_registered("Alt+KeyV"));
    assert!(!w.is_registered("Control+Digit1"));
    assert_eq!(s.settings().str(DEFAULTS_V2_NOTICE_KEY), "pending");

    let notice = s.state().defaults_notice.expect("옛 기본값 사용자는 질문 배너");
    let ids: Vec<&str> = notice.changes.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(ids, NEW_WIN.map(|(id, _)| id));
    for (c, (_, new)) in notice.changes.iter().zip(NEW_WIN) {
        assert_eq!(c.recommended_combo, new);
    }

    assert!(s.emit_defaults_notice_island(false, true));
    let isl = w.last_island().expect("시작 질문 섬");
    assert_eq!(isl.kind, IslandKind::Info);
    assert_eq!(isl.duration_ms, Some(DEFAULTS_NOTICE_ISLAND_MS));
    assert_eq!(isl.button.as_ref().map(|b| b.action.as_str()), Some(ACTION_DEFAULTS_NOTICE_SWITCH));
    assert_eq!(isl.secondary_button.as_ref().map(|b| b.action.as_str()), Some(ACTION_DEFAULTS_NOTICE_KEEP));
    assert!(isl.detail.as_deref().unwrap_or("").contains("Ctrl+1"), "{:?}", isl.detail);
    assert_eq!(s.settings().str(DEFAULTS_V2_NOTICE_KEY), "asked");
    assert_v1_keys(&s, Platform::Win);

    assert!(!s.emit_defaults_notice_island(false, true), "같은 기동에 두 번 묻지 않음");
    assert!(s.state().defaults_notice.is_some(), "답하기 전까지 설정 창 배너는 남는다");

    // 물은 뒤 다시 켜도 섬은 다시 뜨지 않고 배너만 남는다
    let mut s2 = service_on(&w, Platform::Win);
    assert_eq!(s2.settings().str(DEFAULTS_V2_NOTICE_KEY), "asked");
    assert!(s2.state().defaults_notice.is_some());
    assert!(!s2.emit_defaults_notice_island(false, true));
    assert_v1_keys(&s2, Platform::Win);
}

#[test]
fn 새_키로_바꾸기는_옛_기본값_칸만_바꾸고_되돌려도_다시_묻지_않는다() {
    // 그리기는 사용자가 직접 바꿔 둔 상태
    let w = seed_v1_world(Platform::Win, json!({ "draw": "Alt+Shift+Q" }));
    let mut s = service_on(&w, Platform::Win);
    let notice = s.state().defaults_notice.expect("질문 대상");
    assert!(notice.changes.iter().all(|c| c.id != "draw"), "직접 바꾼 칸은 묻지 않는다");
    assert!(s.emit_defaults_notice_island(false, true));

    let st = s.switch_defaults_notice();
    assert_eq!(s.settings().shortcut("draw"), "Alt+Shift+Q", "직접 바꾼 칸은 그대로");
    for (id, new) in NEW_WIN.iter().filter(|(id, _)| *id != "draw") {
        assert_eq!(s.settings().shortcut(id), *new, "{id}");
    }
    assert!(w.is_registered("Control+Digit2") && w.is_registered("Alt+Digit1") && w.is_registered("Alt+Digit2"));
    assert!(w.is_registered("Alt+Shift+KeyQ"));
    assert!(!w.is_registered("Alt+Shift+KeyD") && !w.is_registered("Alt+KeyV") && !w.is_registered("Alt+Digit5"));
    assert_eq!(s.settings().str(DEFAULTS_V2_NOTICE_KEY), "switched");
    assert!(st.defaults_notice.is_none());
    let done = w.last_island().unwrap();
    assert_eq!(done.kind, IslandKind::Result);
    assert_eq!(done.button.as_ref().map(|b| b.action.as_str()), Some("undo"));

    // 되돌리기 = 옛 키 전부 복원, 질문은 끝난 그대로
    let undo = s.undo();
    assert!(undo.ok);
    assert_eq!(s.settings().shortcut("zoom"), "Alt+2");
    assert_eq!(s.settings().shortcut("topmost"), "Alt+Shift+D");
    assert!(w.is_registered("Alt+Digit2") && w.is_registered("Alt+Shift+KeyD"));
    assert_eq!(s.settings().str(DEFAULTS_V2_NOTICE_KEY), "switched");
    assert!(undo.state.defaults_notice.is_none());

    // 다시 켜도 묻지 않고, 되돌린 키를 지킨다
    let mut s2 = service_on(&w, Platform::Win);
    assert_eq!(s2.settings().str(DEFAULTS_V2_NOTICE_KEY), "switched");
    assert!(s2.state().defaults_notice.is_none());
    assert!(!s2.emit_defaults_notice_island(false, true));
    assert_eq!(s2.settings().shortcut("zoom"), "Alt+2");
}

#[test]
fn 지금_키_유지를_고르면_그대로이고_다시_켜도_묻지_않는다() {
    let w = seed_v1_world(Platform::Win, json!({}));
    let mut s = service_on(&w, Platform::Win);
    assert!(s.emit_defaults_notice_island(false, true));
    s.keep_defaults_notice().unwrap();
    assert_v1_keys(&s, Platform::Win);
    assert_eq!(s.settings().str(DEFAULTS_V2_NOTICE_KEY), "kept");
    assert!(s.state().defaults_notice.is_none());
    assert_eq!(w.last_island().unwrap().kind, IslandKind::Result);

    let mut s2 = service_on(&w, Platform::Win);
    assert_eq!(s2.settings().str(DEFAULTS_V2_NOTICE_KEY), "kept");
    assert!(s2.state().defaults_notice.is_none());
    assert!(!s2.emit_defaults_notice_island(false, true));
    assert_v1_keys(&s2, Platform::Win);
}

#[test]
fn 겹치거나_다른_앱이_쥔_키는_그_칸과_기대던_칸만_그대로_두고_나머지를_바꾼다() {
    // 범위 캡처를 사용자가 Ctrl+1로 바꿔 둠 → 그리기는 Ctrl+1로 못 감 → Alt+1을 비우지 못해 창 맨 위도 그대로
    // 다른 앱이 Ctrl+2를 쥠 → 확대는 Alt+2에 남음 → Alt+2를 쓰려던 보관함도 그대로
    let w = seed_v1_world(Platform::Win, json!({ "region": "Ctrl+1" }));
    w.taken(&["Control+Digit2"]);
    let mut s = service_on(&w, Platform::Win);
    s.switch_defaults_notice();
    for (id, keep) in [("draw", "Alt+1"), ("topmost", "Alt+Shift+D"), ("zoom", "Alt+2"), ("clipboardVault", "Alt+V")] {
        assert_eq!(s.settings().shortcut(id), keep, "{id}");
    }
    for (id, new) in [("timer", "Ctrl+3"), ("board", "Ctrl+4"), ("pin", "Alt+3"), ("pinToggle", "Alt+4")] {
        assert_eq!(s.settings().shortcut(id), new, "{id}");
    }
    assert_eq!(s.settings().shortcut("region"), "Ctrl+1");
    assert!(w.is_registered("Alt+Digit1") && w.is_registered("Alt+Digit2") && w.is_registered("Control+Digit1"));
    assert_eq!(s.settings().str(DEFAULTS_V2_NOTICE_KEY), "switched", "고른 뒤에는 다시 묻지 않는다");
    let isl = w.last_island().unwrap();
    assert_eq!(isl.kind, IslandKind::Result);
    assert!(isl.text.contains('4'), "{}", isl.text);

    // 한 칸도 못 바꾸면 질문은 배너로 남고 단축키 설정으로 안내한다
    let w2 = seed_v1_world(Platform::Win, json!({}));
    w2.taken(&[
        "Control+Digit1",
        "Control+Digit2",
        "Control+Digit3",
        "Control+Digit4",
        "Alt+Digit3",
        "Alt+Digit4",
    ]);
    let mut s2 = service_on(&w2, Platform::Win);
    assert!(s2.emit_defaults_notice_island(false, true));
    s2.switch_defaults_notice();
    assert_v1_keys(&s2, Platform::Win);
    assert_eq!(s2.settings().str(DEFAULTS_V2_NOTICE_KEY), "asked");
    assert!(s2.state().defaults_notice.is_some());
    let fail = w2.last_island().unwrap();
    assert_eq!(fail.kind, IslandKind::Problem);
    assert_eq!(fail.button.as_ref().map(|b| b.action.as_str()), Some(ACTION_SETTINGS_OPEN_SHORTCUTS));
}

#[test]
fn 새_설치와_전부_직접_바꾼_사용자와_읽기_전용에는_묻지_않는다() {
    // 새 설치 = 새 기본값 바로, 질문 없음
    let w_new = FakeWorld::new();
    let mut s_new = service_on(&w_new, Platform::Win);
    for (id, new) in NEW_WIN {
        assert_eq!(s_new.settings().shortcut(id), new, "{id}");
    }
    assert!(w_new.is_registered("Control+Digit1") && w_new.is_registered("Alt+Digit1"));
    assert!(s_new.state().defaults_notice.is_none());
    assert!(!s_new.emit_defaults_notice_island(false, true));
    // 새 설치 사용자가 옛 키로 직접 바꿔도 질문 대상이 아니다(파일에 마커가 남는다)
    assert!(s_new.set_shortcut("draw", "Alt+Shift+Q").ok);
    let mut s_new2 = service_on(&w_new, Platform::Win);
    assert_eq!(s_new2.settings().str(DEFAULTS_V2_NOTICE_KEY), "none");
    assert!(s_new2.state().defaults_notice.is_none());
    assert!(!s_new2.emit_defaults_notice_island(false, true));

    // 해당 칸을 모두 직접 바꾼 기존 사용자
    let mut custom = serde_json::Map::new();
    for (i, &(id, _, _)) in SHORTCUT_DEFAULTS_V1.iter().filter(|e| e.1 == Platform::Win).enumerate() {
        custom.insert(id.into(), json!(format!("Ctrl+Alt+Shift+F{}", i + 1)));
    }
    let w_c = seed_v1_world(Platform::Win, serde_json::Value::Object(custom));
    let mut s_c = service_on(&w_c, Platform::Win);
    assert!(s_c.state().defaults_notice.is_none());
    assert!(!s_c.emit_defaults_notice_island(false, true));
    assert_eq!(s_c.settings().str(DEFAULTS_V2_NOTICE_KEY), "none");

    // 읽기 전용
    let w_ro = seed_v1_world(Platform::Win, json!({}));
    w_ro.store.0.lock().unwrap().read_only = true;
    let mut s_ro = service_on(&w_ro, Platform::Win);
    assert!(s_ro.state().readonly);
    assert!(s_ro.state().defaults_notice.is_none());
    assert!(!s_ro.emit_defaults_notice_island(false, true));
    assert_v1_keys(&s_ro, Platform::Win);
}

#[test]
fn 맥_기존_사용자도_옛_키를_지키고_바꾸면_컨트롤_숫자와_옵션_숫자로_간다() {
    let w = seed_v1_world(Platform::Mac, json!({}));
    let mut s = service_on(&w, Platform::Mac);
    assert_v1_keys(&s, Platform::Mac);
    assert_eq!(s.state().defaults_notice.expect("맥도 질문").changes.len(), 7);
    s.switch_defaults_notice();
    for (id, new) in [
        ("draw", "Ctrl+1"),
        ("zoom", "Ctrl+2"),
        ("timer", "Ctrl+3"),
        ("board", "Ctrl+4"),
        ("clipboardVault", "Option+2"),
        ("pin", "Option+3"),
        ("pinToggle", "Option+4"),
    ] {
        assert_eq!(s.settings().shortcut(id), new, "{id}");
    }
    assert_eq!(s.settings().str(DEFAULTS_V2_NOTICE_KEY), "switched");
}

#[test]
fn 시작_섬을_못_띄웠으면_옛_키로_확대를_쓰고_끝낸_뒤_한_번_묻는다() {
    let w = seed_v1_world(Platform::Win, json!({}));
    let mut s = service_on(&w, Platform::Win);
    // 발표 중이라 시작 섬을 건너뜀
    assert!(!s.emit_defaults_notice_island(true, true));
    assert_eq!(s.settings().str(DEFAULTS_V2_NOTICE_KEY), "pending");

    assert_eq!(s.on_hotkey("zoom"), HotkeyOutcome::Zoom);
    assert!(s.state().defaults_notice.is_some());
    assert_eq!(s.settings().str(DEFAULTS_V2_NOTICE_KEY), "pending", "기능을 쓰는 동안에는 묻지 않는다");
    s.end_zoom();
    let isl = w.last_island().expect("확대를 끝낸 뒤 질문 섬");
    assert_eq!(isl.button.as_ref().map(|b| b.action.as_str()), Some(ACTION_DEFAULTS_NOTICE_SWITCH));
    assert_eq!(s.settings().str(DEFAULTS_V2_NOTICE_KEY), "asked");

    // 한 번 물었으면 다시 써도 묻지 않는다
    let before = w.islands().len();
    s.on_hotkey("zoom");
    s.end_zoom();
    assert!(w.islands()[before..].iter().all(|i| i.button.as_ref().map(|b| b.action.as_str()) != Some(ACTION_DEFAULTS_NOTICE_SWITCH)));
}
