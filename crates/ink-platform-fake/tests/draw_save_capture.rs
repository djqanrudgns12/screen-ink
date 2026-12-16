//! 판서·확대판서·칠판 SaveAs + F1/F2 유지 캡처 · LiveZoom 중 F1/F2 유지 캡처 통합 테스트.

use ink_app::ports::SAVE_ERR_PERMISSION;
use ink_app::{
    prepare_draw_export, CaptureInput, CaptureToastKind, ClipboardPinRead, DrawCaptureKind, DrawCaptureReply,
    DrawExportMeta, DrawFinish, DrawFinishAction, DrawViewTransform, ExportAction, Frame, HotkeyOutcome, InkService,
    IslandKind, PauseOutcome, SavedFile, SystemEvent, TelemetryEvent, TelemetrySink, ZoomInput,
};
use ink_domain::geometry::{Monitor, MonitorLayout, PhysPoint, PhysRect};
use ink_domain::mode::Mode;
use ink_domain::shortcuts::Platform;
use ink_domain::snapshot::CaptureKind;
use ink_platform_fake::FakeWorld;
use serde_json::json;
use std::sync::{Arc, Mutex};

const DT: f64 = 1.0 / 60.0;

#[derive(Default)]
struct TestTelemetry(Mutex<Vec<TelemetryEvent>>);

impl TelemetrySink for TestTelemetry {
    fn record(&self, event: TelemetryEvent) {
        self.0.lock().unwrap().push(event);
    }
}

fn single_monitor_world(w: i32, h: i32, scale: f64) -> FakeWorld {
    let world = FakeWorld::new();
    {
        let mut scr = world.screen.0.lock().unwrap();
        scr.layout = MonitorLayout::new(vec![Monitor {
            id: 0,
            bounds: PhysRect::new(0, 0, w, h),
            work: PhysRect::new(0, 0, w, (h - 40).max(1)),
            scale,
            primary: true,
        }]);
        scr.cursor = PhysPoint { x: w / 2, y: h / 2 };
    }
    world
}

fn service_with_zoom(w: &FakeWorld, platform: Platform) -> InkService {
    let mut s = InkService::new(w.ports(), platform, "test");
    s.set_magnifier(w.magnifier_port());
    s.start();
    s
}

fn solid_bgra(w: u32, h: u32, px: [u8; 4]) -> Vec<u8> {
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for _ in 0..(w * h) {
        out.extend_from_slice(&px);
    }
    out
}

fn frame_solid(monitor_id: u32, w: u32, h: u32, px: [u8; 4]) -> Frame {
    Frame {
        monitor_id,
        width: w,
        height: h,
        bgra: Arc::new(solid_bgra(w, h, px)),
    }
}

fn encode_reply_bytes(header: &serde_json::Value, pixels: &[u8]) -> Vec<u8> {
    let head = serde_json::to_vec(header).unwrap();
    let mut out = Vec::with_capacity(4 + head.len() + pixels.len());
    out.extend_from_slice(&(head.len() as u32).to_le_bytes());
    out.extend_from_slice(&head);
    out.extend_from_slice(pixels);
    out
}

#[test]
fn draw_capture_reply_디코더는_rgba를_bgra로_변환하고_손상입력을_거절한다() {
    let head_rgba = json!({
        "seq": 3,
        "session": 9,
        "ok": true,
        "w": 2,
        "h": 1,
        "zoomed": true,
        "board": false,
        "format": "rgba",
        "resume": { "tool": "pen" }
    });
    let raw = encode_reply_bytes(&head_rgba, &[10, 20, 30, 255, 40, 50, 60, 255]);
    let decoded = DrawCaptureReply::decode(&raw).unwrap();
    assert_eq!(decoded.header.seq, 3);
    assert_eq!(decoded.header.session, 9);
    assert!(decoded.header.zoomed);
    assert_eq!(decoded.bgra, vec![30, 20, 10, 255, 60, 50, 40, 255]);

    let head_bgra = json!({ "seq": 4, "session": 9, "ok": true, "w": 1, "h": 1, "format": "bgra" });
    let raw_bgra = encode_reply_bytes(&head_bgra, &[1, 2, 3, 4]);
    let decoded_bgra = DrawCaptureReply::decode(&raw_bgra).unwrap();
    assert_eq!(decoded_bgra.bgra, vec![1, 2, 3, 4]);

    let head_fail = json!({ "seq": 5, "session": 9, "ok": false });
    assert!(DrawCaptureReply::decode(&encode_reply_bytes(&head_fail, &[])).is_ok());

    assert!(DrawCaptureReply::decode(&[1, 0]).is_err());
    assert!(DrawCaptureReply::decode(&encode_reply_bytes(&head_rgba, &[1, 2, 3])).is_err());
}

#[test]
fn 판서_확대판서_칠판_다른이름으로저장_성공시_폴더기억_순번증가_및_권한오류_안내() {
    for (label, mode_kind) in [("draw", "draw"), ("board", "board"), ("zoom_draw", "zoom_draw")] {
        let w = single_monitor_world(8, 6, 1.5);
        w.magnifier.0.lock().unwrap().original_frame = Some(frame_solid(0, 8, 6, [10, 20, 30, 255]));
        let tele = Arc::new(TestTelemetry::default());
        let mut s = service_with_zoom(&w, Platform::Mac);
        s.set_telemetry(tele.clone());

        match mode_kind {
            "draw" => assert_eq!(s.on_hotkey("draw"), HotkeyOutcome::Draw),
            "board" => assert_eq!(s.on_hotkey("board"), HotkeyOutcome::Draw),
            "zoom_draw" => {
                assert_eq!(s.on_hotkey("zoom"), HotkeyOutcome::Zoom);
                s.zoom_input(ZoomInput::Lock { session: None, cursor: None });
                assert!(matches!(s.mode(), Mode::Draw { zoom_linked: true, .. }), "{label}");
            }
            _ => unreachable!(),
        }

        let ds = s.draw_session().unwrap().clone();
        s.set_draw_dialog_open(Some(ds.session));
        assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Ignored, "{label}");
        assert_eq!(s.on_hotkey("window"), HotkeyOutcome::Ignored, "{label}");
        s.set_draw_dialog_open(None);

        let reserved = s.reserve_draw_export(ExportAction::SaveAs, 8, 6, Some(ds.session)).unwrap();
        assert_eq!(reserved.monitor_id, 0);
        assert!((reserved.scale - 1.5).abs() < 1e-6);

        let mut meta = DrawExportMeta {
            action: ExportAction::SaveAs,
            w: 8,
            h: 6,
            session: Some(ds.session),
            bgra: false,
            ticket: Some(reserved.seq),
        };
        let px = vec![100u8; 8 * 6 * 4];
        let ticket = s.begin_draw_export(meta, px.len()).unwrap();
        let req = s.make_draw_save_as_request(&ticket);
        assert!(req.file_name.ends_with(".png"), "{req:?}");

        let prep = prepare_draw_export(ticket.meta, px).unwrap();
        let res = s.complete_draw_export_save_as(
            &ticket,
            (prep.thumb_w, prep.thumb_h, prep.thumb_bgra),
            Ok(SavedFile {
                name: "picked-1.png".into(),
                path: "/tmp/custom-draw-dir/picked-1.png".into(),
                fell_back: false,
                bytes: 512,
            }),
        );
        assert!(res.ok, "{label}");
        assert_eq!(res.name.as_deref(), Some("picked-1.png"));
        assert_eq!(w.last_island().unwrap().kind, IslandKind::Result);
        assert_eq!(s.settings().str("capture.saveAsFolder"), "/tmp/custom-draw-dir");
        assert!(matches!(s.mode(), Mode::Draw { .. }), "저장 후 판서 유지");

        // 두 번째 요청은 기억된 폴더가 맨 앞 후보이고 순번이 증가함
        let ticket2 = s.reserve_draw_export(ExportAction::SaveAs, 8, 6, Some(ds.session)).unwrap();
        meta.ticket = Some(ticket2.seq);
        let resolved2 = s.begin_draw_export(meta, 8 * 6 * 4).unwrap();
        let req2 = s.make_draw_save_as_request(&resolved2);
        assert_eq!(req2.candidates.first().map(String::as_str), Some("/tmp/custom-draw-dir"));
        assert_ne!(req2.file_name, req.file_name, "순번이 1 증가해야 함");

        // Mac TCC 권한 거부 시 기억 폴더를 비우고 macOS 전용 안내
        let fail_res = s.complete_draw_export_save_as(
            &resolved2,
            (0, 0, Vec::new()),
            Err(format!("{SAVE_ERR_PERMISSION} denied")),
        );
        assert!(!fail_res.ok);
        assert_eq!(s.settings().str("capture.saveAsFolder"), "");
        assert_eq!(w.last_island().unwrap().kind, IslandKind::Problem);
        assert_eq!(w.last_island().unwrap().text, ink_domain::i18n::tr(s.lang(), "island.capture.saveDeniedMac"));

        assert!(
            tele.0
                .lock()
                .unwrap()
                .iter()
                .any(|e| e.name == "draw_exported" && e.props.get("action").and_then(|v| v.as_str()) == Some("save_as")),
            "{label}"
        );
    }

    // Windows 권한 오류 문구 확인
    let w = single_monitor_world(4, 2, 1.0);
    let mut s = service_with_zoom(&w, Platform::Win);
    s.on_hotkey("board");
    let ds = s.draw_session().unwrap();
    let t = s.reserve_draw_export(ExportAction::SaveAs, 4, 2, Some(ds.session)).unwrap();
    let r = s.complete_draw_export_save_as(&t, (0, 0, Vec::new()), Err(format!("{SAVE_ERR_PERMISSION} blocked")));
    assert!(!r.ok);
    assert_eq!(w.last_island().unwrap().text, ink_domain::i18n::tr(s.lang(), "island.capture.saveDeniedWin"));
}

#[test]
fn 판서_확대판서_칠판_중_f2는_설정과_무관하게_모드를_유지하며_현재_합성화면을_즉시_캡처한다() {
    for mode_kind in ["draw", "board", "zoom_draw"] {
        let w = single_monitor_world(8, 6, 1.0);
        w.magnifier.0.lock().unwrap().original_frame = Some(frame_solid(0, 8, 6, [10, 10, 10, 255]));
        w.notifier.0.lock().unwrap().accept_draw_capture = true;
        let mut s = service_with_zoom(&w, Platform::Win);
        // 창 고르기 / 활성 창 / 전체 화면 설정 모두 무시하고 즉시 현재 보이는 화면을 캡처해야 함
        assert!(s.update_setting("capture.quickMode", &json!("pick")).ok);
        assert!(s.update_setting("capture.quickResult", &json!("save")).ok);

        match mode_kind {
            "draw" => assert_eq!(s.on_hotkey("draw"), HotkeyOutcome::Draw),
            "board" => assert_eq!(s.on_hotkey("board"), HotkeyOutcome::Draw),
            "zoom_draw" => {
                assert_eq!(s.on_hotkey("zoom"), HotkeyOutcome::Zoom);
                s.zoom_input(ZoomInput::Lock { session: None, cursor: None });
            }
            _ => unreachable!(),
        }
        let session = s.draw_session().unwrap().session;
        let captures_before = w.screen.0.lock().unwrap().captures;
        let flashes_before = w.overlay.0.lock().unwrap().afterimages.len();

        assert_eq!(s.on_hotkey("window"), HotkeyOutcome::Captured, "{mode_kind}");
        let req = w.notifier.0.lock().unwrap().draw_capture_requests.pop().unwrap();
        assert_eq!((req.session, req.monitor_id, req.kind), (session, 0, DrawCaptureKind::QuickScreen));
        // 중복 F2 무시
        assert_eq!(s.on_hotkey("window"), HotkeyOutcome::Ignored);

        let reply_raw = encode_reply_bytes(
            &json!({
                "seq": req.seq,
                "session": session,
                "ok": true,
                "w": 8,
                "h": 6,
                "zoomed": true,
                "board": mode_kind == "board",
                "format": "rgba"
            }),
            &solid_bgra(8, 6, [255, 0, 128, 255]),
        );
        s.complete_draw_capture(DrawCaptureReply::decode(&reply_raw).unwrap());

        assert!(matches!(s.mode(), Mode::Draw { session: cur, .. } if cur == session), "F2 후에도 판서 세션 그대로 유지");
        assert_eq!(w.screen.0.lock().unwrap().captures, captures_before, "OS 재촬영 0회");
        assert_eq!(w.overlay.0.lock().unwrap().afterimages.len(), flashes_before, "판서 위 셔터/잔상 플래시 억제");
        let saved_px = w.desk.0.lock().unwrap().saved_bgra.last().unwrap().clone();
        assert_eq!(&saved_px[0..4], &[128, 0, 255, 255], "합성 RGBA→BGRA 픽셀이 저장됨");
        let toast = w.notifier.0.lock().unwrap().capture_toasts.last().cloned().flatten().unwrap();
        assert_eq!(toast.kind, CaptureToastKind::Save);
    }

    // 멀티모니터: 판서(모니터 0) 중 커서를 모니터 1로 옮겨 F2 → 판서 유지 + 모니터 1만 OS 캡처
    let w = FakeWorld::new();
    w.notifier.0.lock().unwrap().accept_draw_capture = true;
    {
        let mut scr = w.screen.0.lock().unwrap();
        scr.cursor = PhysPoint { x: 200, y: 200 };
    }
    let mut s = service_with_zoom(&w, Platform::Win);
    assert!(s.update_setting("capture.quickResult", &json!("copy")).ok);
    assert_eq!(s.on_hotkey("draw"), HotkeyOutcome::Draw);
    let draw_session = s.draw_session().unwrap().session;
    w.screen.0.lock().unwrap().cursor = PhysPoint { x: 2400, y: 400 };
    assert_eq!(s.on_hotkey("window"), HotkeyOutcome::Captured);
    assert!(w.notifier.0.lock().unwrap().draw_capture_requests.is_empty(), "타 모니터 F2는 판서 오버레이 합성을 묻지 않음");
    assert!(matches!(s.mode(), Mode::Draw { session, .. } if session == draw_session));
    assert_eq!(w.desk.0.lock().unwrap().images.last().copied(), Some((2880, 1800)));
}

#[test]
fn 판서_칠판_중_f1은_합성프레임_진입후_복사_취소_핀_뒤_상태그대로_복귀한다() {
    let w = single_monitor_world(8, 6, 1.0);
    w.notifier.0.lock().unwrap().accept_draw_capture = true;
    // 커서 아래 창·UIA·{app}가 합성 모니터에서 억제되는지 확인
    {
        let mut scr = w.screen.0.lock().unwrap();
        scr.windows[0].rect = PhysRect::new(0, 0, 8, 6);
        scr.windows[0].exe = "secretapp.exe".into();
        scr.frames = Some(vec![frame_solid(0, 8, 6, [1, 2, 3, 255])]);
    }
    w.elements.0.lock().unwrap().by_window.insert(
        1,
        vec![ink_domain::recog::ElementCand {
            rect: PhysRect::new(1, 1, 4, 4),
            control: ink_domain::recog::Control::DataItem,
            from_msaa: false,
        }],
    );

    let mut s = service_with_zoom(&w, Platform::Win);
    assert!(s.update_setting("capture.result", &json!("copy")).ok);
    assert_eq!(s.on_hotkey("board"), HotkeyOutcome::Draw);
    let first_session = s.draw_session().unwrap().session;
    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
    let req = w.notifier.0.lock().unwrap().draw_capture_requests.pop().unwrap();
    let resume_payload = json!({
        "document": { "schemaVersion": 1, "pages": [{ "id": "p1", "background": "green-chalk", "items": [{ "id": "i1", "kind": "stroke" }] }] },
        "view": { "s": 2.5, "tx": -3.0, "ty": -1.5 },
        "tool": "marker"
    });
    let reply_raw = encode_reply_bytes(
        &json!({
            "seq": req.seq,
            "session": first_session,
            "ok": true,
            "w": 8,
            "h": 6,
            "zoomed": true,
            "board": true,
            "format": "bgra",
            "resume": resume_payload
        }),
        &solid_bgra(8, 6, [22, 180, 33, 255]),
    );
    let captures_before_f1 = w.screen.0.lock().unwrap().captures;
    s.complete_draw_capture(DrawCaptureReply::decode(&reply_raw).unwrap());

    assert!(matches!(s.mode(), Mode::Capture { kind: CaptureKind::Region, .. }));
    assert_eq!(w.screen.0.lock().unwrap().captures, captures_before_f1, "단일 모니터 F1은 OS 재촬영 0회");
    assert!(w.elements.0.lock().unwrap().requested.is_empty(), "확대·칠판 합성 모니터는 UIA 질의 억제");

    // DrawOverlay 언마운트 시 도착하는 늦은 drawFinish는 kept·모드를 오염시키지 않고 무시
    s.draw_finish(DrawFinish {
        session: first_session,
        keep: true,
        kept: Some(ink_app::KeptPayload { document: json!({ "pages": [{ "items": [{ "id": "stale" }] }] }) }),
        ..Default::default()
    });
    assert!(s.kept_ink().is_none());
    assert!(matches!(s.mode(), Mode::Capture { kind: CaptureKind::Region, .. }));

    // 1) 영역 드래그 후 복사 → 새 캡처 토스트 보존 + Board/view/resume 복귀
    s.capture_input(CaptureInput::Down { x: 1, y: 1, button: 0 });
    s.capture_input(CaptureInput::Move { x: 5, y: 4 });
    s.capture_input(CaptureInput::Up { x: 5, y: 4, button: 0 });
    s.capture_input(CaptureInput::Command { name: "copy".into() });
    let copy_toast = w.notifier.0.lock().unwrap().capture_toasts.last().cloned().flatten().unwrap();
    assert_eq!(copy_toast.kind, CaptureToastKind::Copy);
    let resumed_ds = s.draw_session().unwrap();
    assert!(resumed_ds.board && resumed_ds.resume_on_open);
    assert_eq!(resumed_ds.initial_view, DrawViewTransform { s: 2.5, tx: -3.0, ty: -1.5 });
    let restored = s.draw_restore(resumed_ds.session);
    assert_eq!(restored.resume.as_ref().and_then(|r| r.get("tool")).and_then(|v| v.as_str()), Some("marker"));

    // 2) 판서(Alt+1) 중 F1 → 취소(Cancel) → 원래 프레임 재사용하며 복귀
    assert_eq!(s.on_hotkey("draw"), HotkeyOutcome::Draw);
    let draw_s1 = s.draw_session().unwrap().session;
    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
    let req2 = w.notifier.0.lock().unwrap().draw_capture_requests.pop().unwrap();
    let r2 = encode_reply_bytes(
        &json!({ "seq": req2.seq, "session": draw_s1, "ok": true, "w": 8, "h": 6, "zoomed": false, "board": false, "format": "bgra", "resume": { "document": { "pages": [{ "items": [{ "id": "d1" }] }] }, "view": { "s": 1.0, "tx": 0.0, "ty": 0.0 } } }),
        &solid_bgra(8, 6, [9, 9, 9, 255]),
    );
    let captures_before_cancel = w.screen.0.lock().unwrap().captures;
    s.complete_draw_capture(DrawCaptureReply::decode(&r2).unwrap());
    s.capture_input(CaptureInput::Command { name: "cancel".into() });
    let draw_s2 = s.draw_session().unwrap().clone();
    assert!(!draw_s2.board && draw_s2.resume_on_open);
    assert_eq!(w.screen.0.lock().unwrap().captures, captures_before_cancel, "원래 배경 프레임 캐시 재사용");

    // 3) 핀(Pin) 확정 → 핀 창 열리고 판서로 복귀
    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
    let req3 = w.notifier.0.lock().unwrap().draw_capture_requests.pop().unwrap();
    let r3 = encode_reply_bytes(
        &json!({ "seq": req3.seq, "session": draw_s2.session, "ok": true, "w": 8, "h": 6, "zoomed": false, "board": false, "format": "bgra", "resume": { "document": { "pages": [] }, "view": { "s": 1.0, "tx": 0.0, "ty": 0.0 } } }),
        &solid_bgra(8, 6, [50, 60, 70, 255]),
    );
    s.complete_draw_capture(DrawCaptureReply::decode(&r3).unwrap());
    s.capture_input(CaptureInput::Down { x: 1, y: 1, button: 0 });
    s.capture_input(CaptureInput::Move { x: 6, y: 5 });
    s.capture_input(CaptureInput::Up { x: 6, y: 5, button: 0 });
    s.capture_input(CaptureInput::Command { name: "pin".into() });
    assert_eq!(w.pins.0.lock().unwrap().open.len(), 1);
    assert!(matches!(s.mode(), Mode::Draw { board: false, .. }));
}

#[test]
fn 확대판서_zoom_draw_중_f1_복귀후_우클릭으로_live_zoom까지_이어진다() {
    let w = single_monitor_world(8, 6, 1.0);
    w.magnifier.0.lock().unwrap().original_frame = Some(frame_solid(0, 8, 6, [11, 22, 33, 255]));
    w.notifier.0.lock().unwrap().accept_draw_capture = true;
    let mut s = service_with_zoom(&w, Platform::Win);

    assert_eq!(s.on_hotkey("zoom"), HotkeyOutcome::Zoom);
    s.zoom_input(ZoomInput::Lock { session: None, cursor: None });
    let zd_session = match s.mode() {
        Mode::Draw { session, zoom_linked: true, .. } => session,
        other => panic!("ZoomDraw 아님: {other:?}"),
    };

    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
    let req = w.notifier.0.lock().unwrap().draw_capture_requests.pop().unwrap();
    let r = encode_reply_bytes(
        &json!({ "seq": req.seq, "session": zd_session, "ok": true, "w": 8, "h": 6, "zoomed": true, "board": false, "format": "bgra", "resume": { "document": { "pages": [] }, "view": { "s": 1.8, "tx": -2.0, "ty": -1.0 } } }),
        &solid_bgra(8, 6, [44, 55, 66, 255]),
    );
    s.complete_draw_capture(DrawCaptureReply::decode(&r).unwrap());
    assert!(matches!(s.mode(), Mode::Capture { .. }));

    s.capture_input(CaptureInput::Command { name: "cancel".into() });
    let resumed_zd = match s.mode() {
        Mode::Draw { session, zoom_linked: true, .. } => session,
        other => panic!("ZoomDraw 복귀 실패: {other:?}"),
    };
    assert!(s.draw_session().unwrap().resume_on_open);

    s.draw_finish(DrawFinish {
        session: resumed_zd,
        action: DrawFinishAction::ReturnToZoom,
        keep: false,
        kept: None,
        view: Some(DrawViewTransform { s: 1.8, tx: -2.0, ty: -1.0 }),
    });
    assert!(matches!(s.mode(), Mode::LiveZoom { .. }));
}

#[test]
fn 판서_중_f1_다른이름으로저장은_대화상자_종료까지_복귀를_지연한다() {
    for cancel_dialog in [false, true] {
        let w = single_monitor_world(8, 6, 1.0);
        w.notifier.0.lock().unwrap().accept_draw_capture = true;
        w.notifier.0.lock().unwrap().save_as_dialog = true;
        let mut s = service_with_zoom(&w, Platform::Win);

        assert_eq!(s.on_hotkey("draw"), HotkeyOutcome::Draw);
        let draw_session = s.draw_session().unwrap().session;
        assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
        let req = w.notifier.0.lock().unwrap().draw_capture_requests.pop().unwrap();
        let r = encode_reply_bytes(
            &json!({ "seq": req.seq, "session": draw_session, "ok": true, "w": 8, "h": 6, "zoomed": false, "board": false, "format": "bgra", "resume": { "document": { "pages": [] }, "view": { "s": 1.0, "tx": 0.0, "ty": 0.0 } } }),
            &solid_bgra(8, 6, [77, 88, 99, 255]),
        );
        s.complete_draw_capture(DrawCaptureReply::decode(&r).unwrap());

        s.capture_input(CaptureInput::Down { x: 1, y: 1, button: 0 });
        s.capture_input(CaptureInput::Move { x: 5, y: 4 });
        s.capture_input(CaptureInput::Up { x: 5, y: 4, button: 0 });
        s.capture_input(CaptureInput::SaveAs);

        // 대화상자가 열린 동안은 아직 판서로 돌아가지 않고 대기(오버레이 가림 방지)
        assert_eq!(s.mode(), Mode::Idle, "cancel={cancel_dialog}");
        let save_req = w.notifier.0.lock().unwrap().save_as_requests.pop().unwrap();
        if cancel_dialog {
            s.save_as_dismissed(save_req.ticket.capture_id, false);
            let toast = w.notifier.0.lock().unwrap().capture_toasts.last().cloned().flatten().unwrap();
            assert_eq!(toast.kind, CaptureToastKind::Unsaved);
        } else {
            s.complete_image_save(
                save_req.ticket,
                Ok(SavedFile {
                    name: "cap.png".into(),
                    path: "/tmp/cap.png".into(),
                    fell_back: false,
                    bytes: 128,
                }),
            );
            let toast = w.notifier.0.lock().unwrap().capture_toasts.last().cloned().flatten().unwrap();
            assert_eq!(toast.kind, CaptureToastKind::Save);
        }
        assert!(matches!(s.mode(), Mode::Draw { .. }), "대화상자 종료 뒤 판서 복귀");
        assert!(s.draw_session().unwrap().resume_on_open);
    }
}

#[test]
fn 판서_중_타임아웃_실패응답_시스템이벤트_안전처리() {
    // 1) timeout_draw_capture & ok:false 폴백 + stale seq 무시
    let w = single_monitor_world(8, 6, 1.0);
    w.notifier.0.lock().unwrap().accept_draw_capture = true;
    let mut s = service_with_zoom(&w, Platform::Win);

    assert_eq!(s.on_hotkey("draw"), HotkeyOutcome::Draw);
    let s1 = s.draw_session().unwrap().session;
    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
    let req1 = w.notifier.0.lock().unwrap().draw_capture_requests.pop().unwrap();
    // 다른 seq 타임아웃은 무시
    s.timeout_draw_capture(req1.seq + 99);
    assert!(matches!(s.mode(), Mode::Draw { session, .. } if session == s1));
    // 일치 seq 타임아웃 → 기존 영역 캡처 폴백
    s.timeout_draw_capture(req1.seq);
    assert!(matches!(s.mode(), Mode::Capture { kind: CaptureKind::Region, .. }));
    s.end_capture();

    assert_eq!(s.on_hotkey("draw"), HotkeyOutcome::Draw);
    let s2 = s.draw_session().unwrap().session;
    assert_eq!(s.on_hotkey("window"), HotkeyOutcome::Captured);
    let req2 = w.notifier.0.lock().unwrap().draw_capture_requests.pop().unwrap();
    let fail_raw = encode_reply_bytes(&json!({ "seq": req2.seq, "session": s2, "ok": false }), &[]);
    s.complete_draw_capture(DrawCaptureReply::decode(&fail_raw).unwrap());
    assert_eq!(s.mode(), Mode::Idle);
    assert_eq!(w.desk.0.lock().unwrap().images.last().copied(), Some((8, 6)));

    // 2) F1 도중 Lock / DisplayChange → return_target 정리 + document kept 보관
    assert_eq!(s.on_hotkey("draw"), HotkeyOutcome::Draw);
    let s3 = s.draw_session().unwrap().session;
    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
    let req3 = w.notifier.0.lock().unwrap().draw_capture_requests.pop().unwrap();
    let ok_raw = encode_reply_bytes(
        &json!({ "seq": req3.seq, "session": s3, "ok": true, "w": 8, "h": 6, "zoomed": false, "board": false, "format": "bgra", "resume": { "document": { "pages": [{ "items": [{ "id": "keep-me" }] }] }, "view": { "s": 1.0, "tx": 0.0, "ty": 0.0 } } }),
        &solid_bgra(8, 6, [1, 2, 3, 255]),
    );
    s.complete_draw_capture(DrawCaptureReply::decode(&ok_raw).unwrap());
    s.on_system_event(SystemEvent::DisplayChange);
    assert_eq!(s.mode(), Mode::Idle);
    assert_eq!(s.kept_ink().unwrap().document["pages"][0]["items"][0]["id"], "keep-me");
}

#[test]
fn live_zoom_중_f2는_설정과_무관하게_확대를_유지한채_뷰포트를_샘플링해_즉시_캡처한다() {
    // 1) cached original_frame 무깜빡임 + sample_viewport_bgra 검증 + Locked 유지 + quickMode=pick 무시
    let w = single_monitor_world(4, 4, 1.0);
    let mut grad = vec![0u8; 4 * 4 * 4];
    for y in 0..4u32 {
        for x in 0..4u32 {
            let i = (y * 4 + x) as usize * 4;
            grad[i] = (x * 50) as u8;
            grad[i + 1] = (y * 60) as u8;
            grad[i + 2] = 200;
            grad[i + 3] = 255;
        }
    }
    w.magnifier.0.lock().unwrap().original_frame = Some(Frame { monitor_id: 0, width: 4, height: 4, bgra: Arc::new(grad.clone()) });
    w.screen.0.lock().unwrap().frames = Some(vec![Frame { monitor_id: 0, width: 4, height: 4, bgra: Arc::new(grad) }]);

    let mut s = service_with_zoom(&w, Platform::Win);
    assert!(s.update_setting("capture.quickMode", &json!("pick")).ok);
    assert!(s.update_setting("capture.quickResult", &json!("save")).ok);
    assert!(s.update_setting("zoom.startScale", &json!(2.0)).ok);

    assert_eq!(s.on_hotkey("zoom"), HotkeyOutcome::Zoom);
    for _ in 0..30 {
        s.tick_zoom_with(DT);
    }
    let pauses_before = w.magnifier.0.lock().unwrap().pauses;
    assert_eq!(s.on_hotkey("window"), HotkeyOutcome::Captured);
    assert!(matches!(s.mode(), Mode::LiveZoom { .. }), "F2 후에도 LiveZoom 유지");
    assert_eq!(w.magnifier.0.lock().unwrap().pauses, pauses_before, "원본 프레임 캐시 시 일시 정지/깜빡임 없음");
    let saved_cached = w.desk.0.lock().unwrap().saved_bgra.last().unwrap().clone();
    assert_eq!(saved_cached.len(), 4 * 4 * 4);
    assert_ne!(saved_cached[0..4], [0, 0, 200, 255], "커서 중심(2,2) 근처 확대 영역이 샘플링됨");

    // 2) original_frame 없음(폴백) + PanState::Locked 보존 + hide_unconfirmed 안전 처리
    w.magnifier.0.lock().unwrap().original_frame = None;
    w.screen.0.lock().unwrap().cursor = PhysPoint { x: 1, y: 1 };
    let Mode::LiveZoom { .. } = s.mode() else { panic!() };
    // 마우스 좌클릭 없이 Locked 상태 부여: zoom_input Lock 대신 pause/unlock 없이 F2/F1로 테스트 가능하게
    // 먼저 pause_zoom_for_draw가 아니라 zoom view를 확인하고 F1/F2 폴백 테스트
    assert_eq!(s.on_hotkey("window"), HotkeyOutcome::Captured);
    assert!(matches!(s.mode(), Mode::LiveZoom { .. }));
    assert!(w.magnifier.0.lock().unwrap().resumes >= 1, "폴백 후 즉시 LiveZoom 재개");

    w.magnifier.0.lock().unwrap().hide_unconfirmed = true;
    assert_eq!(s.on_hotkey("window"), HotkeyOutcome::Ignored);
    assert_eq!(s.mode(), Mode::Idle);
    assert!(w.last_island().unwrap().detail.unwrap().contains("확대 창"));
}

#[test]
fn live_zoom_중_f1은_pan_state와_뷰포트를_보존해_복귀하고_alt2_전환시_정리한다() {
    let w = single_monitor_world(8, 6, 1.0);
    w.magnifier.0.lock().unwrap().original_frame = Some(frame_solid(0, 8, 6, [15, 25, 35, 255]));
    w.magnifier.0.lock().unwrap().pause_outcome = Some(PauseOutcome::HiddenWarm);
    let mut s = service_with_zoom(&w, Platform::Win);
    assert!(s.update_setting("capture.result", &json!("copy")).ok);

    // Following 상태에서 F1 진입 → 복사 완료 → Following 유지 + 새 캡처 토스트 보존
    assert_eq!(s.on_hotkey("zoom"), HotkeyOutcome::Zoom);
    for _ in 0..30 {
        s.tick_zoom_with(DT);
    }
    let prev_view = w.notifier.0.lock().unwrap().zooms.iter().rev().find_map(|z| z.clone()).unwrap();
    assert!(!prev_view.locked);

    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
    assert!(matches!(s.mode(), Mode::Capture { kind: CaptureKind::Region, .. }));
    assert!(w.elements.0.lock().unwrap().requested.is_empty(), "확대 화면 F1 중 UIA 억제");

    s.capture_input(CaptureInput::Down { x: 1, y: 1, button: 0 });
    s.capture_input(CaptureInput::Move { x: 5, y: 4 });
    s.capture_input(CaptureInput::Up { x: 5, y: 4, button: 0 });
    s.capture_input(CaptureInput::Command { name: "copy".into() });
    assert!(matches!(s.mode(), Mode::LiveZoom { .. }));
    let after_f1 = w.notifier.0.lock().unwrap().zooms.last().cloned().flatten().unwrap();
    assert!(!after_f1.locked);
    assert!((after_f1.scale - prev_view.scale).abs() < 1e-9);
    assert_eq!(w.notifier.0.lock().unwrap().capture_toasts.last().cloned().flatten().unwrap().kind, CaptureToastKind::Copy);

    // F1 중 Alt+2로 전환 시 suspended/return_target 누수 없이 새 LiveZoom 진입
    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
    assert_eq!(s.on_hotkey("zoom"), HotkeyOutcome::Zoom);
    assert!(matches!(s.mode(), Mode::LiveZoom { .. }));
}

#[test]
fn 멀티모니터_live_zoom_중_타모니터_f2는_확대를_건드리지_않는다() {
    let w = FakeWorld::new();
    w.magnifier.0.lock().unwrap().original_frame = Some(frame_solid(0, 1920, 1080, [10, 20, 30, 255]));
    let mut s = service_with_zoom(&w, Platform::Win);
    assert!(s.update_setting("capture.quickResult", &json!("copy")).ok);
    assert_eq!(s.on_hotkey("zoom"), HotkeyOutcome::Zoom);
    let starts_before = w.magnifier.0.lock().unwrap().starts;
    let stops_before = w.magnifier.0.lock().unwrap().stops;

    w.screen.0.lock().unwrap().cursor = PhysPoint { x: 2500, y: 500 };
    assert_eq!(s.on_hotkey("window"), HotkeyOutcome::Captured);
    assert!(matches!(s.mode(), Mode::LiveZoom { .. }));
    assert_eq!(w.magnifier.0.lock().unwrap().starts, starts_before);
    assert_eq!(w.magnifier.0.lock().unwrap().stops, stops_before);
    assert_eq!(w.desk.0.lock().unwrap().images.last().copied(), Some((2880, 1800)));
}

fn count_events(tele: &TestTelemetry, name: &str) -> usize {
    tele.0.lock().unwrap().iter().filter(|e| e.name == name).count()
}

/// 선택 범위를 고르고 주석 한 획을 남긴 뒤 [닫기]로 버린다.
fn annotate_and_cancel(s: &mut InkService, monitor: u32) {
    let Mode::Capture { session, .. } = s.mode() else { panic!("캡처 모드가 아님: {:?}", s.mode()) };
    s.capture_input(CaptureInput::Down { x: 1, y: 1, button: 0 });
    s.capture_input(CaptureInput::Move { x: 5, y: 4 });
    s.capture_input(CaptureInput::Up { x: 5, y: 4, button: 0 });
    let snap = json!({ "monitorId": monitor, "anchor": { "x": 1, "y": 1 }, "document": { "pages": [{ "id": "p1", "items": [{ "id": "i1" }] }] } });
    s.capture_annotations_with_data(session, monitor, 1, Some(snap));
    s.capture_input(CaptureInput::Command { name: "cancel".into() });
}

#[test]
fn live_zoom_중_f1에서_주석을_버려도_확대로_돌아가고_확대를_끝낼_때_종료_통계가_한_번_나간다() {
    let w = single_monitor_world(8, 6, 1.0);
    w.magnifier.0.lock().unwrap().original_frame = Some(frame_solid(0, 8, 6, [15, 25, 35, 255]));
    let tele = Arc::new(TestTelemetry::default());
    let mut s = service_with_zoom(&w, Platform::Win);
    s.set_telemetry(tele.clone());

    assert_eq!(s.on_hotkey("zoom"), HotkeyOutcome::Zoom);
    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
    annotate_and_cancel(&mut s, 0);

    assert!(matches!(s.mode(), Mode::LiveZoom { .. }), "확대로 돌아가야 한다: {:?}", s.mode());
    assert!(!s.discarded_capture_held(), "확대 중 캡처는 되살리기용으로 붙들지 않는다");
    assert_eq!(count_events(&tele, "live_zoom_finished"), 0, "확대 세션은 아직 끝나지 않았다");

    s.zoom_input(ZoomInput::Exit { session: None });
    for _ in 0..30 {
        s.tick_zoom_with(DT);
    }
    assert_eq!(s.mode(), Mode::Idle);
    assert_eq!(count_events(&tele, "live_zoom_finished"), 1);

    // 다음 확대 세션도 고아 없이 새로 시작해 끝낼 때 한 번만 더 나간다
    assert_eq!(s.on_hotkey("zoom"), HotkeyOutcome::Zoom);
    s.zoom_input(ZoomInput::Exit { session: None });
    for _ in 0..30 {
        s.tick_zoom_with(DT);
    }
    assert_eq!(count_events(&tele, "live_zoom_finished"), 2);
}

#[test]
fn 확대판서_중_f1에서_주석을_버려도_확대판서로_돌아간다() {
    let w = single_monitor_world(8, 6, 1.0);
    w.magnifier.0.lock().unwrap().original_frame = Some(frame_solid(0, 8, 6, [11, 22, 33, 255]));
    w.notifier.0.lock().unwrap().accept_draw_capture = true;
    let mut s = service_with_zoom(&w, Platform::Win);

    assert_eq!(s.on_hotkey("zoom"), HotkeyOutcome::Zoom);
    s.zoom_input(ZoomInput::Lock { session: None, cursor: None });
    let zd_session = match s.mode() {
        Mode::Draw { session, zoom_linked: true, .. } => session,
        other => panic!("확대판서 아님: {other:?}"),
    };
    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
    let req = w.notifier.0.lock().unwrap().draw_capture_requests.pop().unwrap();
    let r = encode_reply_bytes(
        &json!({ "seq": req.seq, "session": zd_session, "ok": true, "w": 8, "h": 6, "zoomed": true, "board": false, "format": "bgra", "resume": { "document": { "pages": [] }, "view": { "s": 1.5, "tx": -1.0, "ty": -1.0 } } }),
        &solid_bgra(8, 6, [44, 55, 66, 255]),
    );
    s.complete_draw_capture(DrawCaptureReply::decode(&r).unwrap());
    annotate_and_cancel(&mut s, 0);

    let resumed = match s.mode() {
        Mode::Draw { session, zoom_linked: true, .. } => session,
        other => panic!("확대판서로 돌아가야 한다: {other:?}"),
    };
    assert!(!s.discarded_capture_held());
    assert!(s.draw_session().unwrap().resume_on_open);

    // 일시 정지해 둔 확대가 살아 있어 우클릭으로 실시간 확대까지 이어진다
    s.draw_finish(DrawFinish {
        session: resumed,
        action: DrawFinishAction::ReturnToZoom,
        keep: false,
        kept: None,
        view: None,
    });
    assert!(matches!(s.mode(), Mode::LiveZoom { .. }), "확대로 이어져야 한다: {:?}", s.mode());
}

#[test]
fn 유휴_캡처에서_주석을_버려도_기다리던_핀을_드러낸다() {
    let w = FakeWorld::new();
    let mut s = service_with_zoom(&w, Platform::Win);

    let HotkeyOutcome::PinFromClipboard(ticket) = s.on_hotkey("pin") else { panic!("클립보드 핀 요청이 아님") };
    assert!(s.commit_clipboard_pin(
        ticket,
        ClipboardPinRead::Text { full: "본문".into(), display: "본문".into(), truncated_lines: 0, truncated_chars: false },
    ));
    assert_eq!(w.pins.0.lock().unwrap().visible.get(&1), Some(&false), "실측 전에는 숨김");

    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
    // 캡처 중에 도착한 실측은 표시를 캡처가 끝날 때까지 미룬다
    s.pin_fit(1, 300.0, 90.0);
    assert_eq!(w.pins.0.lock().unwrap().visible.get(&1), Some(&false));

    let Mode::Capture { session, .. } = s.mode() else { panic!() };
    s.capture_input(CaptureInput::Down { x: 100, y: 100, button: 0 });
    s.capture_input(CaptureInput::Move { x: 400, y: 300 });
    s.capture_input(CaptureInput::Up { x: 400, y: 300, button: 0 });
    let snap = json!({ "monitorId": 0, "anchor": { "x": 100, "y": 100 }, "document": { "pages": [{ "id": "p1", "items": [{ "id": "i1" }] }] } });
    s.capture_annotations_with_data(session, 0, 1, Some(snap));
    s.capture_input(CaptureInput::Command { name: "cancel".into() });

    assert_eq!(s.mode(), Mode::Idle);
    assert!(s.discarded_capture_held(), "유휴에서 연 캡처는 되살리기를 붙든다");
    assert_eq!(w.pins.0.lock().unwrap().visible.get(&1), Some(&true), "캡처가 끝났으니 미룬 핀을 보인다");
}

#[test]
fn live_zoom_중_f1_고정_핀은_확대가_끝날_때_드러난다() {
    let w = single_monitor_world(8, 6, 1.0);
    w.magnifier.0.lock().unwrap().original_frame = Some(frame_solid(0, 8, 6, [15, 25, 35, 255]));
    let mut s = service_with_zoom(&w, Platform::Win);

    assert_eq!(s.on_hotkey("zoom"), HotkeyOutcome::Zoom);
    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
    s.capture_input(CaptureInput::Down { x: 1, y: 1, button: 0 });
    s.capture_input(CaptureInput::Move { x: 5, y: 4 });
    s.capture_input(CaptureInput::Up { x: 5, y: 4, button: 0 });
    s.capture_input(CaptureInput::Command { name: "pin".into() });

    assert!(matches!(s.mode(), Mode::LiveZoom { .. }), "확대로 돌아가야 한다: {:?}", s.mode());
    assert_eq!(s.pin_count(), 1);
    let id = *w.pins.0.lock().unwrap().open.keys().next().unwrap();
    assert_eq!(w.pins.0.lock().unwrap().visible.get(&id), Some(&false), "확대 화면 위로 핀을 바로 띄우지 않는다");

    s.zoom_input(ZoomInput::Exit { session: None });
    for _ in 0..30 {
        s.tick_zoom_with(DT);
    }
    assert_eq!(s.mode(), Mode::Idle);
    assert_eq!(w.pins.0.lock().unwrap().visible.get(&id), Some(&true), "확대가 끝나면 미룬 핀을 보인다");
}
