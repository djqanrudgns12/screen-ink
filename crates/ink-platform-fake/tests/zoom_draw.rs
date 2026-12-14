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

fn count_telemetry(t: &TelemetryLog, name: &str) -> usize {
    t.0.lock().unwrap().iter().filter(|e| e.name == name).count()
}

fn quadrant_frame(id: u32, w: u32, h: u32) -> Frame {
    let mut bgra = vec![0u8; (w as usize) * (h as usize) * 4];
    for y in 0..h {
        for x in 0..w {
            let idx = ((y * w + x) as usize) * 4;
            let pixel = match (x >= w / 2, y >= h / 2) {
                (false, false) => [10, 20, 30, 255],
                (true, false) => [40, 180, 60, 255],
                (false, true) => [200, 70, 50, 255],
                (true, true) => [220, 210, 90, 255],
            };
            bgra[idx..idx + 4].copy_from_slice(&pixel);
        }
    }
    Frame { monitor_id: id, width: w, height: h, bgra: Arc::new(bgra) }
}

#[test]
fn 확대_중_f1_영역캡처_동안_입력_관문은_통과다() {
    for pause_outcome in [PauseOutcome::FrozenBackdrop, PauseOutcome::HiddenWarm] {
        let w = FakeWorld::new();
        {
            let mut m = w.magnifier.0.lock().unwrap();
            m.original_frame = Some(fhd_frame(0, 1920, 1080));
            m.pause_outcome = Some(pause_outcome);
        }
        let mut s = service(&w);
        assert_eq!(s.on_hotkey("zoom"), HotkeyOutcome::Zoom);
        {
            let m = w.magnifier.0.lock().unwrap();
            assert!(m.hook_active);
            assert_eq!(m.input_gate, ink_app::ZoomInputGate::Active);
        }

        assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
        assert!(matches!(s.mode(), Mode::Capture { kind: CaptureKind::Region, .. }));
        {
            let m = w.magnifier.0.lock().unwrap();
            assert!(m.hook_active, "웜 일시정지 중에는 훅이 유지된다 ({pause_outcome:?})");
            assert_eq!(
                m.input_gate,
                ink_app::ZoomInputGate::PassThrough,
                "영역 캡처 중 확대 모니터 드래그·클릭·휠이 막히지 않도록 관문이 통과여야 한다 ({pause_outcome:?})"
            );
        }
    }
}

#[test]
fn 확대판서_f1_뒤_즉시_우클릭_복귀하면_늦은_시간초과가_캡처를_열지_않는다() {
    let w = FakeWorld::new();
    w.magnifier.0.lock().unwrap().original_frame = Some(fhd_frame(0, 1920, 1080));
    w.notifier.0.lock().unwrap().accept_draw_capture = true;
    let mut s = service(&w);

    s.on_hotkey("zoom");
    let Mode::LiveZoom { session: zs, .. } = s.mode() else { panic!() };
    s.zoom_input(ZoomInput::Lock { session: Some(zs), cursor: Some(PhysPoint { x: 960, y: 540 }) });
    let Mode::Draw { session: ds, zoom_linked: true, .. } = s.mode() else { panic!() };

    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
    let seq = w.notifier.0.lock().unwrap().draw_capture_requests.last().expect("draw capture req").seq;

    // 오버레이 응답 전에 사용자가 즉시 우클릭으로 확대에 복귀
    return_to_zoom(&mut s, ds, None);
    let resumed_mode = s.mode();
    assert!(matches!(resumed_mode, Mode::LiveZoom { .. }), "확대로 복귀해야 한다: {resumed_mode:?}");

    // 뒤늦게 도착한 1500ms 타임아웃이 현재 확대 모드를 깨뜨리거나 영역 캡처를 열면 안 된다
    let shown_before = w.overlay.0.lock().unwrap().shown.len();
    s.timeout_draw_capture(seq);
    assert_eq!(s.mode(), resumed_mode);
    assert!(w.magnifier.0.lock().unwrap().running.is_some());
    assert_eq!(w.overlay.0.lock().unwrap().shown.len(), shown_before);
}

#[test]
fn 확대_밖에서_온_훅_사건은_장치를_멈추거나_관문을_연다() {
    // 1) 일시 정지된 확대가 있는 동안(예: 판서/캡처 중) Transitioning으로 남은 훅에서 사건이 오면 관문을 통과로 연다.
    let w = FakeWorld::new();
    w.magnifier.0.lock().unwrap().original_frame = Some(fhd_frame(0, 1920, 1080));
    let telemetry = TelemetryLog::default();
    let mut s = service(&w);
    s.set_telemetry(Arc::new(telemetry.clone()));

    s.on_hotkey("zoom");
    s.zoom_input(ZoomInput::Lock { session: None, cursor: Some(PhysPoint { x: 400, y: 300 }) });
    assert!(matches!(s.mode(), Mode::Draw { zoom_linked: true, .. }));
    w.magnifier.0.lock().unwrap().input_gate = ink_app::ZoomInputGate::Transitioning;
    s.zoom_input(ZoomInput::TransitionTimedOut { session: None });
    assert_eq!(w.magnifier.0.lock().unwrap().input_gate, ink_app::ZoomInputGate::PassThrough);
    assert!(!has_app_error(&telemetry, "zoom", "orphan_hook"));

    // 2) 일시 정지된 확대조차 없는 유휴 상태에서 고아 훅 사건이 도착하면 즉시 장치를 멈추고 오류 통계를 남긴다.
    let Mode::Draw { session: ds, .. } = s.mode() else { panic!() };
    s.draw_finish(DrawFinish {
        session: ds,
        action: DrawFinishAction::Exit,
        keep: false,
        kept: None,
        view: None,
    });
    assert_eq!(s.mode(), Mode::Idle);
    {
        let mut m = w.magnifier.0.lock().unwrap();
        m.hook_active = true;
        m.input_gate = ink_app::ZoomInputGate::Active;
    }
    let stops_before = w.magnifier.0.lock().unwrap().stops;
    s.zoom_input(ZoomInput::Lock { session: None, cursor: Some(PhysPoint { x: 400, y: 300 }) });
    {
        let m = w.magnifier.0.lock().unwrap();
        assert!(m.stops > stops_before, "고아 훅 감지 시 돋보기 장치를 즉시 정지해야 한다");
        assert!(!m.hook_active);
        assert_eq!(m.input_gate, ink_app::ZoomInputGate::PassThrough);
    }
    assert!(has_app_error(&telemetry, "zoom", "orphan_hook"));
}

#[test]
fn 확대판서에서_끝내도_live_zoom_finished가_한_번_나간다() {
    // 경로 A: 확대 -> 좌클릭 판서 -> Esc(일반 종료) 시에도 live_zoom_finished가 정확히 1회 발행된다.
    let w = FakeWorld::new();
    w.magnifier.0.lock().unwrap().original_frame = Some(fhd_frame(0, 1920, 1080));
    let telemetry = TelemetryLog::default();
    let mut s = service(&w);
    s.set_telemetry(Arc::new(telemetry.clone()));

    s.on_hotkey("zoom");
    s.zoom_input(ZoomInput::Lock { session: None, cursor: Some(PhysPoint { x: 600, y: 400 }) });
    let Mode::Draw { session: ds, zoom_linked: true, .. } = s.mode() else { panic!() };
    s.draw_finish(DrawFinish {
        session: ds,
        action: DrawFinishAction::Exit,
        keep: false,
        kept: None,
        view: None,
    });
    assert_eq!(s.mode(), Mode::Idle);
    assert_eq!(count_telemetry(&telemetry, "live_zoom_finished"), 1);

    // 경로 B: 확대 -> 좌클릭 판서 -> 우클릭 복귀 -> 확대 종료 시에도 중복 없이 총 1회만 추가 발행된다.
    s.on_hotkey("zoom");
    s.zoom_input(ZoomInput::Lock { session: None, cursor: Some(PhysPoint { x: 600, y: 400 }) });
    let Mode::Draw { session: ds2, zoom_linked: true, .. } = s.mode() else { panic!() };
    return_to_zoom(&mut s, ds2, None);
    assert_eq!(count_telemetry(&telemetry, "live_zoom_finished"), 1, "복귀 시점에는 아직 확대 세션이 끝나지 않았다");
    s.zoom_input(ZoomInput::Exit { session: None });
    for _ in 0..30 {
        s.tick_zoom_with(DT);
    }
    assert_eq!(s.mode(), Mode::Idle);
    assert_eq!(count_telemetry(&telemetry, "live_zoom_finished"), 2);
}

#[test]
fn 전이_전수_불변식_시험() {
    let w = FakeWorld::new();
    w.magnifier.0.lock().unwrap().original_frame = Some(fhd_frame(0, 1920, 1080));
    let telemetry = TelemetryLog::default();
    let mut s = service(&w);
    s.set_telemetry(Arc::new(telemetry.clone()));

    // 1) 우클릭 확대 복귀 시 판서 원본 프레임(33~58MB 상당)이 즉시 해제된다.
    s.on_hotkey("zoom");
    s.zoom_input(ZoomInput::Lock { session: None, cursor: Some(PhysPoint { x: 500, y: 500 }) });
    let Mode::Draw { session: ds1, zoom_linked: true, .. } = s.mode() else { panic!() };
    assert!(s.has_active_draw_frame());
    return_to_zoom(&mut s, ds1, None);
    assert!(matches!(s.mode(), Mode::LiveZoom { .. }));
    assert!(!s.has_active_draw_frame(), "확대 복귀 즉시 draw.active_frame이 None이어야 한다");

    // 2) 확대 중 보류된 핀이 확대 연동 판서 진입 실패 시 즉시 화면에 표시(flush)된다.
    assert!(s.pin_from_vault(ink_app::ClipboardPinRead::Image {
        w: 16,
        h: 16,
        bgra: Arc::new(vec![255u8; 16 * 16 * 4]),
        has_alpha: false,
        encoded_png: None,
    }));
    assert_eq!(w.pins.0.lock().unwrap().visible.get(&1), Some(&false));
    w.overlay.0.lock().unwrap().fail_show = true;
    s.zoom_input(ZoomInput::Lock { session: None, cursor: Some(PhysPoint { x: 500, y: 500 }) });
    w.overlay.0.lock().unwrap().fail_show = false;
    assert_eq!(s.mode(), Mode::Idle);
    assert_eq!(
        w.pins.0.lock().unwrap().visible.get(&1),
        Some(&true),
        "확대 연동 판서 진입 실패로 휴식 복귀할 때 보류된 핀이 플러시되어야 한다"
    );

    // 3) 확대 중 보류된 핀이 우클릭 복귀 실패 시에도 누락 없이 플러시된다.
    s.on_hotkey("zoom");
    assert!(s.pin_from_vault(ink_app::ClipboardPinRead::Image {
        w: 16,
        h: 16,
        bgra: Arc::new(vec![200u8; 16 * 16 * 4]),
        has_alpha: false,
        encoded_png: None,
    }));
    assert_eq!(w.pins.0.lock().unwrap().visible.get(&2), Some(&false));
    s.zoom_input(ZoomInput::Lock { session: None, cursor: Some(PhysPoint { x: 500, y: 500 }) });
    let Mode::Draw { session: ds2, zoom_linked: true, .. } = s.mode() else { panic!() };
    {
        let mut m = w.magnifier.0.lock().unwrap();
        m.fail_resume_remaining = 1;
        m.fail_start = Some("device lost".into());
    }
    return_to_zoom(&mut s, ds2, None);
    w.magnifier.0.lock().unwrap().fail_start = None;
    assert_eq!(s.mode(), Mode::Idle);
    assert_eq!(
        w.pins.0.lock().unwrap().visible.get(&2),
        Some(&true),
        "확대 복귀 실패로 휴식 상태가 될 때도 보류된 핀이 플러시되어야 한다"
    );

    // 4) 일반 판서(zoom_linked == false, suspended 없음)에서 ReturnToZoom이 도착해도 무시되지 않고 정상 종료된다.
    s.on_hotkey("draw");
    let Mode::Draw { session: ds3, zoom_linked: false, .. } = s.mode() else { panic!() };
    return_to_zoom(&mut s, ds3, None);
    assert_eq!(s.mode(), Mode::Idle, "연동 해제된 판서에서 ReturnToZoom이 와도 판서가 정상 마감되어야 한다");

    // 5) draw_ready가 영구 누락될 때 timeout_draw_ready가 해당 세션의 덮개와 동결 배경을 내리고 오류 통계를 남긴다.
    s.on_hotkey("zoom");
    s.zoom_input(ZoomInput::Lock { session: None, cursor: Some(PhysPoint { x: 500, y: 500 }) });
    let Mode::Draw { session: ds4, zoom_linked: true, .. } = s.mode() else { panic!() };
    assert!(w.magnifier.0.lock().unwrap().on_screen);
    assert!(!s.timeout_draw_ready(ds4 + 999), "다른 세션 번호는 무시해야 한다");
    let covers_hidden_before = w.overlay.0.lock().unwrap().hide_draw_cover_calls;
    assert!(s.timeout_draw_ready(ds4));
    assert_eq!(w.overlay.0.lock().unwrap().hide_draw_cover_calls, covers_hidden_before + 1);
    assert!(!w.magnifier.0.lock().unwrap().on_screen);
    assert!(has_app_error(&telemetry, "draw", "ready_timeout"));
    assert_eq!(w.last_island().unwrap().kind, IslandKind::Problem);
}

#[test]
fn 숨김_확인_실패_뒤_확대판서는_일반_판서로_강등된다() {
    let w = FakeWorld::new();
    w.magnifier.0.lock().unwrap().original_frame = Some(fhd_frame(0, 1920, 1080));
    let mut s = service(&w);

    s.on_hotkey("zoom");
    s.zoom_input(ZoomInput::Lock { session: None, cursor: Some(PhysPoint { x: 500, y: 500 }) });
    let Mode::Draw { session: ds, zoom_linked: true, .. } = s.mode() else { panic!() };

    // 숨김 확인이 실패하는 상황에서 외부 캡처 명령이 들어오면 suspended zoom은 소모되지만 캡처 진입은 거절된다.
    w.magnifier.0.lock().unwrap().hide_unconfirmed = true;
    s.start_capture(CaptureKind::Region);
    w.magnifier.0.lock().unwrap().hide_unconfirmed = false;

    assert!(
        matches!(s.mode(), Mode::Draw { session, zoom_linked: false, .. } if session == ds),
        "suspended 확대가 소모된 뒤에는 활성 판서가 일반 판서(zoom_linked: false)로 강등되어야 한다: {:?}",
        s.mode()
    );
    assert!(!s.draw_session().unwrap().zoom_linked);

    // 이후 프론트엔드에서 우클릭 ReturnToZoom이 도착하더라도 획을 보관한 채 안전하게 닫힌다.
    return_to_zoom(&mut s, ds, None);
    assert_eq!(s.mode(), Mode::Idle);
    assert!(s.kept_ink().is_some(), "강등된 일반 판서를 닫을 때는 그린 획이 보관되어야 한다");
}

#[test]
fn 동결_배경이_없는_확대판서_진입은_확대된_덮개를_받는다() {
    let w = FakeWorld::new();
    let orig = quadrant_frame(0, 160, 120);
    {
        let mut s_cfg = w.screen.0.lock().unwrap();
        s_cfg.layout = MonitorLayout::new(vec![Monitor {
            id: 0,
            bounds: PhysRect::new(0, 0, 160, 120),
            work: PhysRect::new(0, 0, 160, 120),
            scale: 1.0,
            primary: true,
        }]);
        s_cfg.cursor = PhysPoint { x: 140, y: 100 };
        s_cfg.frames = Some(vec![orig.clone()]);
    }
    {
        let mut m = w.magnifier.0.lock().unwrap();
        m.original_frame = Some(orig.clone());
        m.pause_outcome = Some(PauseOutcome::HiddenWarm);
    }
    let mut s = service(&w);
    s.on_hotkey("zoom");
    s.zoom_input(ZoomInput::Wheel { dy: -15, session: None, cursor: None });
    for _ in 0..60 {
        s.tick_zoom_with(DT);
    }
    s.zoom_input(ZoomInput::Lock { session: None, cursor: Some(PhysPoint { x: 140, y: 100 }) });
    let Mode::Draw { session: ds, zoom_linked: true, .. } = s.mode() else { panic!() };

    let o = w.overlay.0.lock().unwrap();
    let (_, cover) = o.draw_covers.iter().find(|(id, _)| *id == ds).expect("draw cover entry");
    let cover = cover.as_ref().expect("동결 배경이 없으면 확대된 정지 덮개 프레임이 전달되어야 한다");
    assert_eq!((cover.width, cover.height), (160, 120));
    assert_ne!(cover.bgra.as_slice(), orig.bgra.as_slice(), "덮개는 1배 원본이 아니라 현재 뷰포트로 샘플링된 확대 화면이어야 한다");
    // 우하단 사분면 근처로 확대했으므로 덮개의 좌상단 픽셀도 우하단 사분면 색([220, 210, 90, 255])으로 채워진다.
    assert_eq!(&cover.bgra[0..4], &[220, 210, 90, 255]);
}

#[test]
fn 앞_판서의_안전_타이머는_다음_판서_배경을_내리지_않는다() {
    let w = FakeWorld::new();
    w.magnifier.0.lock().unwrap().original_frame = Some(fhd_frame(0, 1920, 1080));
    let mut s = service(&w);

    s.on_hotkey("zoom");
    s.zoom_input(ZoomInput::Lock { session: None, cursor: Some(PhysPoint { x: 500, y: 500 }) });
    let Mode::Draw { session: ds1, zoom_linked: true, .. } = s.mode() else { panic!() };
    let gen1 = s.suspended_zoom_session().expect("first suspended zoom session");
    s.draw_finish(DrawFinish {
        session: ds1,
        action: DrawFinishAction::Exit,
        keep: false,
        kept: None,
        view: None,
    });

    s.on_hotkey("zoom");
    s.zoom_input(ZoomInput::Lock { session: None, cursor: Some(PhysPoint { x: 500, y: 500 }) });
    let Mode::Draw { zoom_linked: true, .. } = s.mode() else { panic!() };
    let gen2 = s.suspended_zoom_session().expect("second suspended zoom session");
    assert_ne!(gen1, gen2);
    assert!(w.magnifier.0.lock().unwrap().on_screen);

    // 이전 세션(gen1)의 400ms 안전 타이머가 뒤늦게 발화해도 새 세션(gen2)의 동결 배경을 내려서는 안 된다.
    assert!(!s.hide_paused_zoom_for_session(gen1));
    assert!(w.magnifier.0.lock().unwrap().on_screen);

    // 현재 세션(gen2)의 타이머는 정상적으로 동결 배경을 내린다.
    assert!(s.hide_paused_zoom_for_session(gen2));
    assert!(!w.magnifier.0.lock().unwrap().on_screen);
}

#[test]
fn 확대_중_f1_취소_복귀도_재연결_블렌드를_거친다() {
    let w = FakeWorld::new();
    w.magnifier.0.lock().unwrap().original_frame = Some(fhd_frame(0, 1920, 1080));
    let mut s = service(&w);

    s.on_hotkey("zoom");
    for _ in 0..60 {
        s.tick_zoom_with(DT);
    }
    assert_eq!(s.zoom_view().unwrap().reengage_remaining_sec, 0.0);

    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
    assert!(matches!(s.mode(), Mode::Capture { kind: CaptureKind::Region, .. }));
    w.screen.0.lock().unwrap().cursor = PhysPoint { x: 1800, y: 980 };

    s.capture_input(CaptureInput::Command { name: "cancel".into() });
    assert!(matches!(s.mode(), Mode::LiveZoom { .. }));
    let reengage = s.zoom_view().unwrap().reengage_remaining_sec;
    assert!(reengage > 0.0, "F1 복귀 직후 첫 틱 순간 이동을 막기 위해 120ms 재연결 블렌드가 켜져야 한다 (got {reengage})");
}
