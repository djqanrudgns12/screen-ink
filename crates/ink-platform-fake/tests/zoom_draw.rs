//! R-ZOOM-DRAW 통합 시뮬레이션 테스트(S01~S18 서비스 계층 커버).

use ink_app::{
    CaptureInput, DrawFinish, DrawFinishAction, DrawIslandPatch, DrawViewTransform, Frame, HotkeyOutcome, InkService,
    IslandKind, PauseOutcome, SystemEvent, ZoomInput,
};
use ink_domain::geometry::{Monitor, MonitorLayout, PhysPoint, PhysRect};
use ink_domain::mode::Mode;
use ink_domain::shortcuts::Platform;
use ink_domain::snapshot::CaptureKind;
use ink_platform_fake::FakeWorld;
use serde_json::json;
use std::sync::Arc;

const DT: f64 = 1.0 / 60.0;
const FHD: PhysRect = PhysRect::new(0, 0, 1920, 1080);

fn service(w: &FakeWorld) -> InkService {
    service_on(w, Platform::Win)
}

fn service_on(w: &FakeWorld, platform: Platform) -> InkService {
    let mut s = InkService::new(w.ports(), platform, "test");
    s.set_magnifier(w.magnifier_port());
    s.start();
    s
}

fn fhd_frame(id: u32, w: u32, h: u32) -> Frame {
    Frame { monitor_id: id, width: w, height: h, bgra: Arc::new(vec![42; 64]) }
}

fn return_to_zoom(s: &mut InkService, session: u64, view: Option<DrawViewTransform>) {
    s.draw_finish(DrawFinish {
        session,
        action: DrawFinishAction::ReturnToZoom,
        keep: true, // ReturnToZoom은 UI 값이 true여도 보관하지 않는다
        kept: Some(ink_app::KeptPayload { document: json!({ "items": [{ "kind": "pen" }] }) }),
        view,
    });
}

#[test]
fn s01_s02_원클릭_판서_왕복_5회_동안_섬_종료_없이_모핑되고_kept_ink가_보존된다() {
    let w = FakeWorld::new();
    w.magnifier.0.lock().unwrap().original_frame = Some(fhd_frame(0, 1920, 1080));
    w.overlay.0.lock().unwrap().overlay_handles.insert(0, 0xDEAD_BEEF);
    let mut s = service(&w);

    // 미리 Alt+1 보관 잉크 하나 저장해 둔다(ZoomDraw 우클릭이 덮어쓰지 않는지 검증)
    s.on_hotkey("draw");
    let Mode::Draw { session: pre_ds, zoom_linked: false, .. } = s.mode() else { panic!() };
    s.draw_finish(DrawFinish {
        session: pre_ds,
        action: DrawFinishAction::Exit,
        keep: true,
        kept: Some(ink_app::KeptPayload { document: json!({ "tag": "existing", "items": [1] }) }),
        view: None,
    });
    assert_eq!(s.kept_ink().unwrap().document["tag"], "existing");

    // Alt+2 진입 → 2.4배 확대
    w.notifier.0.lock().unwrap().islands.clear();
    assert_eq!(s.on_hotkey("zoom"), HotkeyOutcome::Zoom);
    for _ in 0..12 {
        s.zoom_input(ZoomInput::Wheel { dy: -1, session: None, cursor: None });
    }
    for _ in 0..60 {
        s.tick_zoom_with(DT);
    }
    assert!((s.zoom_view().unwrap().scale - 2.4).abs() < 1e-9);
    assert!(w.is_registered("Escape"));

    // 5회 연속 좌클릭(ZoomDraw) ↔ 우클릭(ReturnToZoom)
    for cycle in 0..5 {
        let Mode::LiveZoom { session: zs, .. } = s.mode() else { panic!("cycle {cycle}") };
        let before_islands = w.islands().len();
        s.zoom_input(ZoomInput::Lock { session: Some(zs), cursor: Some(PhysPoint { x: 960, y: 540 }) });
        let Mode::Draw { session: ds, zoom_linked: true, .. } = s.mode() else {
            panic!("ZoomDraw 진입 실패 cycle {cycle}: {:?}", s.mode());
        };
        assert!(!w.is_registered("Escape"), "ZoomDraw 중에는 전역 z-exit(Esc) 해제");
        // Zero-Flicker 2단계 숨김: show_draw 직후에는 아직 backdrop이 살아 있고 draw_ready 시점에 hide_paused
        assert!(w.magnifier.0.lock().unwrap().on_screen);
        assert!(s.draw_ready(ds, Some(4.0)).is_some());
        assert!(!w.magnifier.0.lock().unwrap().on_screen);
        assert_eq!(w.last_island().unwrap().mode.as_deref(), Some("zoom-draw"));

        // 전환 중 IslandKind::End 미발행 (모핑 유지)
        let new_islands = &w.islands()[before_islands..];
        assert!(new_islands.iter().all(|i| i.kind != IslandKind::End), "좌클릭 전환에 End 금지: {new_islands:?}");

        let before_ret = w.islands().len();
        return_to_zoom(&mut s, ds, None);
        assert!(matches!(s.mode(), Mode::LiveZoom { .. }));
        assert!((s.zoom_view().unwrap().scale - 2.4).abs() < 1e-9);
        assert!(w.is_registered("Escape"), "복귀 시 전역 Esc 재등록");
        let ret_islands = &w.islands()[before_ret..];
        assert!(ret_islands.iter().all(|i| i.kind != IslandKind::End), "우클릭 복귀에 End 금지: {ret_islands:?}");
    }

    assert_eq!(s.kept_ink().unwrap().document["tag"], "existing", "우클릭 복귀는 기존 Alt+1 keptInk를 침범하지 않는다");
    let m = w.magnifier.0.lock().unwrap();
    assert_eq!((m.starts, m.pauses, m.hide_paused_calls, m.resumes, m.finish_resumes), (1, 5, 5, 5, 5));
    assert!(m.resume_overlay_hints.iter().all(|h| *h == Some(0xDEAD_BEEF)));
    drop(m);
    assert_eq!(w.screen.0.lock().unwrap().captures, 1, "ZoomDraw 5회는 원본 재사용으로 추가 캡처 0회");
}

#[test]
fn s03_s04_판서중_휠확대_팬과_1배율_상태의_우클릭_복귀_및_전체종료_보관() {
    let w = FakeWorld::new();
    w.magnifier.0.lock().unwrap().original_frame = Some(fhd_frame(0, 1920, 1080));
    let mut s = service(&w);
    s.on_hotkey("zoom");
    // S04: 1.0×까지 축소한 상태에서 좌클릭 → 우클릭해도 Idle로 종료되지 않고 LiveZoom(1.0×) 복귀
    for _ in 0..5 {
        s.zoom_input(ZoomInput::Wheel { dy: 1, session: None, cursor: None });
    }
    for _ in 0..60 {
        s.tick_zoom_with(DT);
    }
    assert!((s.zoom_view().unwrap().scale - 1.0).abs() < 1e-9);
    s.zoom_input(ZoomInput::Lock { session: None, cursor: None });
    let Mode::Draw { session: ds1, zoom_linked: true, .. } = s.mode() else { panic!() };
    return_to_zoom(&mut s, ds1, Some(DrawViewTransform { s: 1.0, tx: 0.0, ty: 0.0 }));
    assert!(matches!(s.mode(), Mode::LiveZoom { .. }));
    assert!((s.zoom_view().unwrap().scale - 1.0).abs() < 1e-9);

    // S03: ZoomDraw 내부에서 4.0× 확대 + 팬한 값을 우클릭 복귀 시 그대로 승계
    s.zoom_input(ZoomInput::Lock { session: None, cursor: None });
    let Mode::Draw { session: ds2, zoom_linked: true, .. } = s.mode() else { panic!() };
    return_to_zoom(&mut s, ds2, Some(DrawViewTransform { s: 4.0, tx: -1440.0, ty: -810.0 }));
    let zv = s.zoom_view().unwrap();
    assert!((zv.scale - 4.0).abs() < 1e-9);
    assert!((zv.viewport.ox - 360.0).abs() < 1e-9 && (zv.viewport.oy - 202.5).abs() < 1e-9);

    // Esc 전체 종료 시 항목 >= 1이면 보관
    s.zoom_input(ZoomInput::Lock { session: None, cursor: None });
    let Mode::Draw { session: ds3, zoom_linked: true, .. } = s.mode() else { panic!() };
    s.draw_finish(DrawFinish {
        session: ds3,
        action: DrawFinishAction::Exit,
        keep: true,
        kept: Some(ink_app::KeptPayload { document: json!({ "from": "zoomDrawEsc", "items": [1, 2] }) }),
        view: None,
    });
    assert_eq!(s.mode(), Mode::Idle);
    assert_eq!(s.kept_ink().unwrap().document["from"], "zoomDrawEsc");
    assert_eq!(w.magnifier.0.lock().unwrap().stops, 1);
    assert_eq!(w.overlay.0.lock().unwrap().keep_warm_log.last().copied(), Some(false));
}

#[test]
fn s07_s10_draw_ready_전_즉시_우클릭과_칠판_전환_후_우클릭_복귀() {
    let w = FakeWorld::new();
    w.magnifier.0.lock().unwrap().original_frame = Some(fhd_frame(0, 1920, 1080));
    let mut s = service(&w);
    s.on_hotkey("zoom");

    // S07: draw_ready 오기 전 즉시 ReturnToZoom
    s.zoom_input(ZoomInput::Lock { session: None, cursor: None });
    let Mode::Draw { session: ds, .. } = s.mode() else { panic!() };
    assert!(w.magnifier.0.lock().unwrap().on_screen);
    return_to_zoom(&mut s, ds, None);
    assert!(matches!(s.mode(), Mode::LiveZoom { .. }));
    assert!(w.magnifier.0.lock().unwrap().on_screen);

    // S10: ZoomDraw 중 칠판(W/K)으로 바꾼 뒤 우클릭해도 다시 LiveZoom 실시간 화면으로 복귀
    s.zoom_input(ZoomInput::Lock { session: None, cursor: None });
    let Mode::Draw { session: ds2, .. } = s.mode() else { panic!() };
    s.draw_island(DrawIslandPatch { session: Some(ds2), background: Some("white".into()), ..Default::default() });
    let island = w.last_island().unwrap();
    assert_eq!((island.variant.as_deref(), island.mode.as_deref()), (Some("board"), Some("zoom-draw")));
    assert_eq!(island.detail.as_deref(), Some("우클릭 지우고 이동 · 휠 배율 · Esc 종료"));
    return_to_zoom(&mut s, ds2, Some(DrawViewTransform { s: 2.0, tx: -400.0, ty: -200.0 }));
    assert!(matches!(s.mode(), Mode::LiveZoom { .. }));
}

#[test]
fn s12_alt2_alt1_f1_트레이캡처_되살리기_전환시_고아_세션이_남지_않는다() {
    let w = FakeWorld::new();
    w.magnifier.0.lock().unwrap().original_frame = Some(fhd_frame(0, 1920, 1080));
    let mut s = service(&w);

    // ZoomDraw 중 Alt+2 → 재확대 없이 완전 Idle 종료
    s.on_hotkey("zoom");
    s.zoom_input(ZoomInput::Lock { session: None, cursor: None });
    assert_eq!(s.on_hotkey("zoom"), HotkeyOutcome::Draw);
    assert_eq!(s.mode(), Mode::Idle);
    assert_eq!(w.magnifier.0.lock().unwrap().stops, 1);

    // ZoomDraw 중 Alt+1 → 완전 Idle 종료
    s.on_hotkey("zoom");
    s.zoom_input(ZoomInput::Lock { session: None, cursor: None });
    assert_eq!(s.on_hotkey("draw"), HotkeyOutcome::Draw);
    assert_eq!(s.mode(), Mode::Idle);
    assert_eq!(w.magnifier.0.lock().unwrap().stops, 2);

    // ZoomDraw 중 트레이 start_capture(결함 B-1 회귀 차단) → 깔끔히 캡처로 전환
    s.on_hotkey("zoom");
    s.zoom_input(ZoomInput::Lock { session: None, cursor: None });
    s.start_capture(CaptureKind::Region);
    assert!(matches!(s.mode(), Mode::Capture { kind: CaptureKind::Region, .. }));
    assert!(s.draw_session().is_none());
    assert_eq!(w.magnifier.0.lock().unwrap().stops, 3);
    assert!(!w.magnifier.0.lock().unwrap().on_screen);

    // ZoomDraw 진입 시 F1 취소로 남아 있던 discarded_capture는 정리되어야 한다(B-1 / 겹침 방지)
    s.end_capture();
    s.start_capture(CaptureKind::Region);
    s.capture_input(CaptureInput::Down { x: 100, y: 100, button: 0 });
    s.capture_input(CaptureInput::Move { x: 400, y: 300 });
    s.capture_input(CaptureInput::Up { x: 400, y: 300, button: 0 });
    let Mode::Capture { session: cap_sess, .. } = s.mode() else { panic!() };
    let snap = json!({ "monitorId": 0, "anchor": { "x": 100, "y": 100 }, "document": { "pages": [{ "id": "p1", "items": [{ "id": "i1" }] }] } });
    s.capture_annotations_with_data(cap_sess, 0, 1, Some(snap));
    s.capture_input(CaptureInput::Command { name: "cancel".into() });
    assert!(s.discarded_capture_held());
    s.on_hotkey("zoom");
    assert!(!s.discarded_capture_held(), "확대 진입 시 직전 버린 캡처 되살리기는 정리된다");
    s.zoom_input(ZoomInput::Lock { session: None, cursor: None });
    // ZoomDraw 중 F1 단축키 진입 → Zoom+Draw 완전 정리 후 Capture 진입
    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
    assert!(matches!(s.mode(), Mode::Capture { kind: CaptureKind::Region, .. }));
    assert!(s.draw_session().is_none());
    assert_eq!(w.magnifier.0.lock().unwrap().stops, 4);
}

#[test]
fn s13_f3_녹화중_왕복과_전체종료시_녹화가_유지된다() {
    let w = FakeWorld::new();
    w.magnifier.0.lock().unwrap().original_frame = Some(fhd_frame(0, 1920, 1080));
    let mut s = service(&w);
    w.install_recorder(&mut s);
    s.on_hotkey("record");
    s.capture_input(CaptureInput::Down { x: 400, y: 300, button: 0 });
    s.capture_input(CaptureInput::Up { x: 400, y: 300, button: 0 });
    assert!(matches!(s.mode(), Mode::Recording { .. }));

    s.on_hotkey("zoom");
    s.zoom_input(ZoomInput::Lock { session: None, cursor: None });
    let Mode::Draw { session: ds, zoom_linked: true, .. } = s.mode() else { panic!() };
    return_to_zoom(&mut s, ds, None);
    assert!(matches!(s.mode(), Mode::LiveZoom { .. }));
    assert!(w.recorder.0.lock().unwrap().active);

    s.zoom_input(ZoomInput::Lock { session: None, cursor: None });
    assert_eq!(s.on_hotkey("zoom"), HotkeyOutcome::Draw);
    assert!(matches!(s.mode(), Mode::Recording { .. }));
    assert!(w.recorder.0.lock().unwrap().active, "전체 종료 뒤에도 F3 녹화는 계속");
}

#[test]
fn s14_혼합dpi_음수원점_모니터에서_섬_pin_및_좌표_왕복() {
    let w = FakeWorld::new();
    let left = PhysRect::new(-2880, -200, 2880, 1800);
    w.screen.0.lock().unwrap().layout = MonitorLayout::new(vec![
        Monitor { id: 7, bounds: left, work: left, scale: 1.5, primary: false },
        Monitor { id: 0, bounds: FHD, work: FHD, scale: 1.0, primary: true },
    ]);
    w.screen.0.lock().unwrap().cursor = PhysPoint { x: -1200, y: 400 };
    w.magnifier.0.lock().unwrap().original_frame = Some(fhd_frame(7, 2880, 1800));
    let mut s = service(&w);

    s.on_hotkey("zoom");
    assert_eq!(w.last_island().unwrap().monitor_id, Some(7));
    s.zoom_input(ZoomInput::Wheel { dy: -8, session: None, cursor: None });
    for _ in 0..60 {
        s.tick_zoom_with(DT);
    }
    // 커서가 보조(오른쪽) 모니터로 스쳐도 ZoomDraw 섬 monitor_id는 7에 고정
    w.screen.0.lock().unwrap().cursor = PhysPoint { x: 500, y: 500 };
    s.zoom_input(ZoomInput::Lock { session: None, cursor: None });
    let Mode::Draw { session: ds, monitor_id: 7, zoom_linked: true, .. } = s.mode() else { panic!() };
    assert_eq!(w.last_island().unwrap().monitor_id, Some(7));

    let init = s.draw_session().unwrap().initial_view;
    return_to_zoom(&mut s, ds, Some(init));
    assert_eq!(w.last_island().unwrap().monitor_id, Some(7));
    let zv = s.zoom_view().unwrap();
    assert!((zv.scale - 2.0).abs() < 1e-9);
}

#[test]
fn s15_s17_s18_resume실패_콜드복구_share_compat변경_무권한폴백_시스템사건정리() {
    // 1) S15: warm resume 1회 실패 → cold start_frame 자동 복구 + shareCompat 변경 시 cold start
    let w = FakeWorld::new();
    w.magnifier.0.lock().unwrap().original_frame = Some(fhd_frame(0, 1920, 1080));
    let mut s = service(&w);
    s.on_hotkey("zoom");
    s.zoom_input(ZoomInput::Lock { session: None, cursor: None });
    let Mode::Draw { session: ds1, .. } = s.mode() else { panic!() };
    w.magnifier.0.lock().unwrap().fail_resume_remaining = 1;
    return_to_zoom(&mut s, ds1, None);
    assert!(matches!(s.mode(), Mode::LiveZoom { .. }), "1회 warm 실패 시 cold 복구 성공");
    assert_eq!(w.magnifier.0.lock().unwrap().starts, 2);

    // zoom.shareCompat 변경 후 우클릭 → cold restart + compat 반영
    s.zoom_input(ZoomInput::Lock { session: None, cursor: None });
    let Mode::Draw { session: ds2, .. } = s.mode() else { panic!() };
    assert!(s.update_setting("zoom.shareCompat", &json!(false)).ok);
    return_to_zoom(&mut s, ds2, None);
    assert!(matches!(s.mode(), Mode::LiveZoom { .. }));
    assert!(!w.magnifier.0.lock().unwrap().share_compat);

    // 2) S18: DisplayChange / Lock / show_draw 실패 정리
    s.zoom_input(ZoomInput::Lock { session: None, cursor: None });
    s.on_system_event(SystemEvent::DisplayChange);
    assert_eq!(s.mode(), Mode::Idle);
    assert_eq!(w.last_island().unwrap().text, "화면이 바뀌어 그리기를 껐어요");

    // show_draw 실패 시 suspended_zoom 잔류 없이 깔끔히 Idle
    s.on_hotkey("zoom");
    w.overlay.0.lock().unwrap().fail_show = true;
    s.zoom_input(ZoomInput::Lock { session: None, cursor: None });
    assert_eq!(s.mode(), Mode::Idle);
    assert_eq!(w.magnifier.0.lock().unwrap().running, None);
    assert_eq!(w.magnifier.0.lock().unwrap().paused_view, None);
    w.overlay.0.lock().unwrap().fail_show = false;

    // 3) S17: macOS 손쉬운 사용 권한 미허용(supports_click_draw == false)
    let w_mac = FakeWorld::new();
    w_mac.magnifier.0.lock().unwrap().click_draw_supported = Some(false);
    w_mac.magnifier.0.lock().unwrap().pause_outcome = Some(PauseOutcome::FrozenBackdrop);
    let mut sm = service_on(&w_mac, Platform::Mac);
    sm.on_hotkey("zoom");
    let z_island = w_mac.last_island().unwrap();
    assert!(z_island.detail.as_deref().unwrap().contains("⌃1 판서"), "{:?}", z_island.detail);
    sm.on_hotkey("draw");
    assert!(sm.draw_session().unwrap().defer_right_click_up);
}

#[test]
fn dz03_new13_finish_resume_실패시_콜드_재시작으로_자동_복구한다() {
    let w = FakeWorld::new();
    w.magnifier.0.lock().unwrap().pause_outcome = Some(PauseOutcome::FrozenBackdrop);
    w.magnifier.0.lock().unwrap().fail_finish_resume_remaining = 1;
    let mut s = service(&w);

    s.on_hotkey("zoom");
    s.zoom_input(ZoomInput::Lock { session: None, cursor: None });
    let Mode::Draw { session: ds, zoom_linked: true, .. } = s.mode() else { panic!() };
    return_to_zoom(&mut s, ds, None);
    assert!(matches!(s.mode(), Mode::LiveZoom { .. }), "finish_resume 1회 실패 시 stop + cold start로 복구");
    assert_eq!(w.magnifier.0.lock().unwrap().starts, 2);
}

#[test]
fn dz10_일반판서에서_확대_전환시_조용히_보관하고_다중_종료세션을_정확히_매칭한다() {
    let w = FakeWorld::new();
    let mut s = service(&w);

    // 1) 일반 판서(Alt+1) -> Alt+2 전환: 보관 섬 미발행(ReturnToZoom -> quiet), 늦은 draw_finish 시 kept 정상 저장
    s.on_hotkey("draw");
    let Mode::Draw { session: d1, .. } = s.mode() else { panic!() };
    let before = w.islands().len();
    assert_eq!(s.on_hotkey("zoom"), HotkeyOutcome::Zoom);
    assert!(matches!(s.mode(), Mode::LiveZoom { .. }));
    let after = &w.islands()[before..];
    assert!(after.iter().all(|i| i.kind != IslandKind::Result), "Alt+1→Alt+2 전환 시 보관 섬 미발행: {after:?}");
    s.draw_finish(DrawFinish {
        session: d1,
        action: DrawFinishAction::Exit,
        keep: true,
        kept: Some(ink_app::KeptPayload { document: json!({ "id": "d1", "items": [1] }) }),
        view: None,
    });
    assert_eq!(s.kept_ink().unwrap().document["id"], "d1");

    // 2) 빠른 연속 전환(board -> draw)에서도 먼저 끝난 d2의 늦은 draw_finish를 놓치지 않는다
    s.on_hotkey("end");
    s.on_hotkey("draw");
    let Mode::Draw { session: d2, .. } = s.mode() else { panic!() };
    s.on_hotkey("board");
    let Mode::Draw { session: d3, board: true, .. } = s.mode() else { panic!() };
    s.on_hotkey("end");
    s.draw_finish(DrawFinish {
        session: d2,
        action: DrawFinishAction::Exit,
        keep: true,
        kept: Some(ink_app::KeptPayload { document: json!({ "id": "d2", "items": [2] }) }),
        view: None,
    });
    assert_eq!(s.kept_ink().unwrap().document["id"], "d2");
    s.draw_finish(DrawFinish {
        session: d3,
        action: DrawFinishAction::Exit,
        keep: false,
        kept: None,
        view: None,
    });

    // 3) 유휴 상태 DisplayChange / Resume 시 display profile 재적용 호출 확인(NEW-14)
    let before_ref = w.magnifier.0.lock().unwrap().display_profile_refreshes;
    s.on_system_event(SystemEvent::Resume);
    assert_eq!(w.magnifier.0.lock().unwrap().display_profile_refreshes, before_ref + 1);
}

#[test]
fn a02_transition_timed_out_통지시_메인_상태와_훅_상태를_정합한다() {
    let w = FakeWorld::new();
    let mut s = service(&w);

    // 1) ZoomDraw 진입 후 늦게 TransitionTimedOut 도착 시 mark_draw_visible 재호출로 Paused 정합
    s.on_hotkey("zoom");
    let Mode::LiveZoom { session: zs, .. } = s.mode() else { panic!() };
    s.zoom_input(ZoomInput::Lock { session: Some(zs), cursor: Some(PhysPoint { x: 960, y: 540 }) });
    assert!(matches!(s.mode(), Mode::Draw { zoom_linked: true, .. }));
    w.timeline.clear();
    s.zoom_input(ZoomInput::TransitionTimedOut { session: Some(zs) });
    assert_eq!(w.timeline.events(), ["magnifier.mark_draw_visible"]);

    // 2) LiveZoom 유지 중 TransitionTimedOut 도착 시 cancel_transition 호출
    let Mode::Draw { session: ds, .. } = s.mode() else { panic!() };
    return_to_zoom(&mut s, ds, None);
    let Mode::LiveZoom { session: zs2, .. } = s.mode() else { panic!() };
    w.timeline.clear();
    s.zoom_input(ZoomInput::TransitionTimedOut { session: Some(zs2) });
    assert_eq!(w.timeline.events(), ["magnifier.cancel_transition"]);
    assert!(matches!(s.mode(), Mode::LiveZoom { .. }));
}

#[test]
fn opt5_set_magnifier는_share_compat_반영후_prewarm하고_설정변경_되돌리기를_즉시_동기화한다() {
    let w = FakeWorld::new();
    let mut s = InkService::new(w.ports(), Platform::Win, "test");
    assert!(s.update_setting("zoom.shareCompat", &json!(false)).ok);
    s.set_magnifier(w.magnifier_port());
    {
        let m = w.magnifier.0.lock().unwrap();
        assert_eq!(m.prewarms, 1);
        assert_eq!(m.share_compat_at_prewarm, Some(false));
        assert!(!m.share_compat);
    }

    assert!(s.update_setting("zoom.shareCompat", &json!(true)).ok);
    assert!(w.magnifier.0.lock().unwrap().share_compat);

    assert!(s.undo().ok);
    assert!(!w.magnifier.0.lock().unwrap().share_compat);

    s.reset_all();
    assert!(w.magnifier.0.lock().unwrap().share_compat);
}

#[test]
fn share_compat_활성_확대중_핫스왑_1회기동이관_및_frozen_backdrop_재캡처0회를_검증한다() {
    // 1) 활성 LiveZoom 도중 shareCompat 토글 · undo · reset_all 시 즉시 reconfigure되고 LiveZoom이 유지된다.
    let w = FakeWorld::new();
    w.magnifier.0.lock().unwrap().original_frame = Some(fhd_frame(0, 1920, 1080));
    w.magnifier.0.lock().unwrap().pause_outcome = Some(PauseOutcome::FrozenBackdrop);
    let mut s = service(&w);
    s.on_hotkey("zoom");
    assert!(matches!(s.mode(), Mode::LiveZoom { .. }));
    assert!(s.update_setting("zoom.shareCompat", &json!(false)).ok);
    assert!(matches!(s.mode(), Mode::LiveZoom { .. }));
    assert!(s.undo().ok);
    assert!(matches!(s.mode(), Mode::LiveZoom { .. }));
    assert_eq!(w.magnifier.0.lock().unwrap().reconfigures, vec![false, true]);

    // 2) FrozenBackdrop + original_frame 경로에서 ZoomDraw 진입 시 추가 screen.capture 호출 0회.
    let before_caps = w.screen.0.lock().unwrap().captures;
    s.zoom_input(ZoomInput::Lock { session: None, cursor: None });
    assert!(matches!(s.mode(), Mode::Draw { zoom_linked: true, .. }));
    assert_eq!(w.screen.0.lock().unwrap().captures, before_caps, "FrozenBackdrop은 재캡처 0회");

    // 3) 기동 전용 V2 1회 이관: 구 설정(false, V2 없음) -> true 1회 승격 -> 이후 false 선택 영구 보존 -> readonly 무쓰기
    let w_mig = FakeWorld::new();
    w_mig.store.0.lock().unwrap().file = Some(json!({
        "schemaVersion": 3,
        "sections": { "settings": { "revision": 1, "data": { "values": { "zoom.shareCompat": false }, "shortcuts": {} } } }
    }));
    let mut sm = InkService::new(w_mig.ports(), Platform::Win, "test");
    assert_eq!(sm.state().settings.get("zoom.shareCompat"), Some(&json!(true)));
    assert_eq!(w_mig.store.0.lock().unwrap().writes, 1, "첫 기동 이관은 1회 디스크 저장");

    assert!(sm.update_setting("zoom.shareCompat", &json!(false)).ok);
    let sm_reloaded = InkService::new(w_mig.ports(), Platform::Win, "test");
    assert_eq!(sm_reloaded.state().settings.get("zoom.shareCompat"), Some(&json!(false)), "이후 opt-out은 재기동 후에도 보존");

    let w_ro = FakeWorld::new();
    {
        let mut d = w_ro.store.0.lock().unwrap();
        d.read_only = true;
        d.file = Some(json!({
            "schemaVersion": 3,
            "sections": { "settings": { "revision": 1, "data": { "values": { "zoom.shareCompat": false }, "shortcuts": {} } } }
        }));
    }
    let s_ro = InkService::new(w_ro.ports(), Platform::Win, "test");
    assert_eq!(s_ro.state().settings.get("zoom.shareCompat"), Some(&json!(true)));
    assert_eq!(w_ro.store.0.lock().unwrap().writes, 0, "readonly 저장소는 디스크 쓰기 0");
}

#[derive(Clone, Default)]
struct TelemetryLog(Arc<std::sync::Mutex<Vec<ink_app::ports::TelemetryEvent>>>);

impl ink_app::ports::TelemetrySink for TelemetryLog {
    fn record(&self, event: ink_app::ports::TelemetryEvent) {
        self.0.lock().unwrap().push(event);
    }
}

fn has_app_error(t: &TelemetryLog, area: &str, code: &str) -> bool {
    t.0.lock().unwrap().iter().any(|e| {
        e.name == "app_error"
            && e.props.get("area").and_then(|v| v.as_str()) == Some(area)
            && e.props.get("code").and_then(|v| v.as_str()) == Some(code)
    })
}

/// 2.0.6 회귀: 큰 화면에서 고정(`pause_snapshot`) 명령이 시간 예산을 넘기면 확대 중 클릭이 판서 대신
/// "화면을 가져오지 못했어요"로 끝났다. 고정이 실패해도 돋보기를 멈추고 사라진 것을 확인한 뒤
/// 깨끗한 화면을 새로 찍어 같은 확대 위치로 판서를 연다.
#[test]
fn 확대중_클릭_고정이_실패해도_돋보기를_내리고_새로_찍어_판서를_연다() {
    // Windows 실기: 고정이 실패하면 원본 프레임도 없다(None) → 새로 찍는다.
    // 돋보기가 마지막 원본을 들고 있으면(다른 백엔드) 그 원본을 그대로 쓴다.
    for with_original in [false, true] {
        let w = FakeWorld::new();
        if with_original {
            w.magnifier.0.lock().unwrap().original_frame = Some(fhd_frame(0, 1920, 1080));
        }
        let telemetry = TelemetryLog::default();
        let mut s = service(&w);
        s.set_telemetry(Arc::new(telemetry.clone()));
        s.on_hotkey("zoom");
        let Mode::LiveZoom { session: zs, .. } = s.mode() else { panic!() };
        w.magnifier.0.lock().unwrap().fail_pause = Some("magnifier freeze timed out".into());
        w.timeline.clear();

        s.zoom_input(ZoomInput::Lock { session: Some(zs), cursor: Some(PhysPoint { x: 960, y: 540 }) });

        let Mode::Draw { session: ds, zoom_linked: true, .. } = s.mode() else {
            panic!("판서가 열려야 한다(원본 {with_original}): {:?}", s.mode())
        };
        let events = w.timeline.events();
        let at = |name: &str| events.iter().position(|e| *e == name).unwrap_or_else(|| panic!("{name} 없음: {events:?}"));
        // 돋보기가 사라진 것을 확인한 뒤에야 판서 화면을 띄운다(확대 화면이 섞이지 않게)
        assert!(at("magnifier.pause") < at("magnifier.stop"), "{events:?}");
        assert!(at("magnifier.stop") < at("magnifier.wait_hidden"), "{events:?}");
        if with_original {
            assert!(!events.contains(&"screen.capture"), "남은 원본을 다시 찍지 않는다: {events:?}");
        } else {
            assert!(at("magnifier.wait_hidden") < at("screen.capture"), "{events:?}");
        }
        assert!(at("magnifier.wait_hidden") < at("overlay.show_draw"), "{events:?}");
        assert!(!w.magnifier.0.lock().unwrap().on_screen);
        assert_ne!(w.last_island().unwrap().kind, IslandKind::Problem);
        assert!(has_app_error(&telemetry, "zoom", "pause_failed"), "고정 실패는 오류 통계로 남는다");

        // 우클릭 복귀는 웜 재개 대신 새로 띄워 같은 확대 상태로 돌아간다
        w.magnifier.0.lock().unwrap().fail_pause = None;
        return_to_zoom(&mut s, ds, None);
        assert!(matches!(s.mode(), Mode::LiveZoom { .. }));
        assert_eq!(w.magnifier.0.lock().unwrap().starts, 2);
    }
}

#[test]
fn 확대중_클릭_고정_실패_뒤_숨김_응답이_늦어도_기다렸다가_판서를_연다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    s.on_hotkey("zoom");
    {
        let mut m = w.magnifier.0.lock().unwrap();
        m.fail_pause = Some("magnifier freeze timed out".into());
        m.hide_late_waits = 3;
    }
    w.timeline.clear();

    s.zoom_input(ZoomInput::Lock { session: None, cursor: None });

    assert!(matches!(s.mode(), Mode::Draw { zoom_linked: true, .. }), "{:?}", s.mode());
    let events = w.timeline.events();
    let waits = events.iter().filter(|e| **e == "magnifier.wait_hidden").count();
    // 늦은 응답 세 번 뒤 네 번째에 확인한다(판서 시작부가 찍기 전에 한 번 더 확인할 수 있다)
    assert!(waits >= 4, "{events:?}");
    let last_wait = events.iter().rposition(|e| *e == "magnifier.wait_hidden").unwrap();
    let capture = events.iter().position(|e| *e == "screen.capture").expect("새로 찍어야 한다");
    assert!(last_wait < capture, "{events:?}");
    assert_ne!(w.last_island().unwrap().kind, IslandKind::Problem);
}

#[test]
fn 확대중_클릭_고정_실패_뒤_숨김을_확인하지_못하면_화면을_찍지_않고_안내한다() {
    let w = FakeWorld::new();
    w.magnifier.0.lock().unwrap().original_frame = Some(fhd_frame(0, 1920, 1080));
    let telemetry = TelemetryLog::default();
    let mut s = service(&w);
    s.set_telemetry(Arc::new(telemetry.clone()));
    s.on_hotkey("zoom");
    {
        let mut m = w.magnifier.0.lock().unwrap();
        m.fail_pause = Some("magnifier freeze timed out".into());
        m.hide_unconfirmed = true;
    }
    w.timeline.clear();

    s.zoom_input(ZoomInput::Lock { session: None, cursor: None });

    assert_eq!(s.mode(), Mode::Idle);
    assert!(s.draw_session().is_none());
    assert!(!w.timeline.events().contains(&"screen.capture"), "{:?}", w.timeline.events());
    let island = w.last_island().unwrap();
    assert_eq!((island.kind, island.text.as_str()), (IslandKind::Problem, "화면을 가져오지 못했어요"));
    assert!(island.detail.unwrap().contains("다시 시도"));
    assert!(has_app_error(&telemetry, "zoom", "hide_unconfirmed"), "끝내 숨김을 확인하지 못한 것도 통계로 남는다");
}

#[test]
fn 확대중_f1_f2_고정이_실패해도_돋보기를_내리고_새로_찍어_캡처한다() {
    for (slot, kind) in [("region", CaptureKind::Region), ("window", CaptureKind::Window)] {
        let w = FakeWorld::new();
        // F2는 원본 프레임이 없을 때만 고정을 거친다 — 둘 다 그 경로를 타게 원본을 비워 둔다
        let telemetry = TelemetryLog::default();
        let mut s = service(&w);
        s.set_telemetry(Arc::new(telemetry.clone()));
        s.on_hotkey("zoom");
        w.magnifier.0.lock().unwrap().fail_pause = Some("magnifier freeze timed out".into());
        w.timeline.clear();

        assert_eq!(s.on_hotkey(slot), HotkeyOutcome::Captured, "{slot}");

        let events = w.timeline.events();
        let at = |name: &str| events.iter().position(|e| *e == name).unwrap_or_else(|| panic!("{slot}: {name} 없음: {events:?}"));
        assert!(at("magnifier.pause") < at("magnifier.stop"), "{slot}: {events:?}");
        assert!(at("magnifier.wait_hidden") < at("screen.capture"), "{slot}: {events:?}");
        assert!(has_app_error(&telemetry, "zoom", "pause_failed"), "{slot}");
        let island = w.last_island();
        assert!(island.as_ref().is_none_or(|i| i.text != "화면을 가져오지 못했어요"), "{slot}: {island:?}");
        if kind == CaptureKind::Region {
            assert!(matches!(s.mode(), Mode::Capture { kind: CaptureKind::Region, .. }), "{slot}: {:?}", s.mode());
        }
    }
}

/// 고정은 됐지만 사본 원본이 없어(Windows 기본 확대) 새로 찍어야 할 때, 숨김 응답이 프레임 예산보다 늦게 와도
/// 바로 "화면을 가져오지 못했어요"로 끝내지 않고 잠깐 기다렸다가 판서를 연다.
#[test]
fn 확대중_클릭_숨김_응답이_늦어도_기다렸다가_새로_찍어_판서를_연다() {
    let w = FakeWorld::new();
    let telemetry = TelemetryLog::default();
    let mut s = service(&w);
    s.set_telemetry(Arc::new(telemetry.clone()));
    s.on_hotkey("zoom");
    w.magnifier.0.lock().unwrap().hide_late_waits = 2;
    w.timeline.clear();

    s.zoom_input(ZoomInput::Lock { session: None, cursor: None });

    assert!(matches!(s.mode(), Mode::Draw { zoom_linked: true, .. }), "{:?}", s.mode());
    let events = w.timeline.events();
    let last_wait = events.iter().rposition(|e| *e == "magnifier.wait_hidden").expect("숨김 확인");
    let capture = events.iter().position(|e| *e == "screen.capture").expect("새로 찍어야 한다");
    assert!(last_wait < capture, "{events:?}");
    assert_ne!(w.last_island().unwrap().kind, IslandKind::Problem);
    assert!(!has_app_error(&telemetry, "zoom", "hide_unconfirmed"));
    assert!(!has_app_error(&telemetry, "zoom", "pause_failed"));
}
