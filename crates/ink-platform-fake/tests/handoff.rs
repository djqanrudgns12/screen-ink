//! 이어받기(5.3 확대 → 판서 · 3e-handoff 결과 섬 [판서로]): 값 유지, 돋보기 숨김 → 화면 갱신 → 캡처 순서,
//! 프레임 재사용(캡처 0회), 다른 모니터·배율, 30초·모드 진입·화면 구성 변경 때 프레임 놓기.

use ink_app::{CaptureInput, CaptureToastKind, DrawViewTransform, HotkeyOutcome, InkService, IslandKind, SystemEvent, ZoomInput};
use ink_domain::geometry::{Monitor, MonitorLayout, PhysPoint, PhysRect};
use ink_domain::mode::{DrawKind, Mode};
use ink_domain::recog::{Control, ElementCand};
use ink_domain::shortcuts::Platform;
use ink_domain::snapshot::RawWindow;
use ink_domain::zoom::fit_rect_view;
use ink_platform_fake::FakeWorld;
use serde_json::json;
use std::time::{Duration, Instant};

const DT: f64 = 1.0 / 60.0;
const FHD: PhysRect = PhysRect::new(0, 0, 1920, 1080);
/// 가짜 장면의 오른쪽 150% 모니터(물리 2880×1800 = 논리 1920×1200)
const RIGHT: PhysRect = PhysRect::new(1920, 0, 2880, 1800);
/// 모니터 0 창 1 안의 표 행(300×40) · 모니터 1 창 2 안의 표 칸(600×300 = 논리 400×200)
const ROW: PhysRect = PhysRect::new(300, 300, 300, 40);
const CELL: PhysRect = PhysRect::new(2400, 400, 600, 300);

fn world() -> FakeWorld {
    let w = FakeWorld::new();
    w.screen.0.lock().unwrap().windows.push(RawWindow {
        handle: 2,
        pid: 8,
        exe: "hwp.exe".into(),
        class: "HwpFrame".into(),
        rect: PhysRect::new(2200, 200, 2000, 1400),
        visible: true,
        ..Default::default()
    });
    let mut e = w.elements.0.lock().unwrap();
    e.by_window.insert(1, vec![ElementCand { rect: ROW, control: Control::DataItem, from_msaa: false }]);
    e.by_window.insert(2, vec![ElementCand { rect: CELL, control: Control::DataItem, from_msaa: false }]);
    drop(e);
    w
}

fn service(w: &FakeWorld) -> InkService {
    let mut s = InkService::new(w.ports(), Platform::Win, "test");
    s.set_magnifier(w.magnifier_port());
    s.start();
    s
}

fn cursor(w: &FakeWorld, x: i32, y: i32) {
    w.screen.0.lock().unwrap().cursor = PhysPoint { x, y };
}

fn captures(w: &FakeWorld) -> usize {
    w.screen.0.lock().unwrap().captures
}

fn last_draw(w: &FakeWorld) -> (ink_app::DrawSession, Option<(u32, u32)>) {
    w.overlay.0.lock().unwrap().draws.last().cloned().expect("판서 창을 띄움")
}

fn view_of(s: f64, tx: f64, ty: f64) -> DrawViewTransform {
    DrawViewTransform { s, tx, ty }
}

/// 커서 자리에 강조를 두고 Enter(복사) — 결과 섬까지. 진입 자리에서는 모니터 전체라 손떨림 문턱보다 크게 옮긴다.
fn capture_at(s: &mut InkService, w: &FakeWorld, x: i32, y: i32) {
    cursor(w, x - 20, y - 20);
    s.on_hotkey("region");
    s.capture_input(CaptureInput::Move { x, y });
    s.capture_input(CaptureInput::Key { key: "Enter".into(), code: "Enter".into(), ctrl: false, shift: false, alt: false, meta: false });
    assert_eq!(s.mode(), Mode::Idle);
}

// ───────────────────────── 5.3 실시간 확대 → 판서 ─────────────────────────

#[test]
fn 확대중_alt1은_그_순간_배율과_위치를_그대로_판서로_이어받는다() {
    let w = world();
    cursor(&w, 960, 540);
    let mut s = service(&w);
    s.on_hotkey("zoom");
    // 휠 여섯 칸(1.2 + 0.6 = 1.8×), 커서를 옮겨 따라가게 한 뒤의 값(배율 전환도 끝남)
    s.zoom_input(ZoomInput::Wheel { dy: -6, session: None, cursor: None });
    cursor(&w, 1500, 700);
    for _ in 0..30 {
        s.tick_zoom_with(DT);
    }
    let h = s.zoom_handoff().expect("확대 중");
    assert!((h.scale - 1.8).abs() < 1e-9, "{}", h.scale);
    assert!(h.tx < 0.0 && h.ty < 0.0, "가운데가 아닌 곳: {h:?}");
    let before = captures(&w);

    assert_eq!(s.on_hotkey("draw"), HotkeyOutcome::Draw);
    assert!(matches!(s.mode(), Mode::Draw { board: false, monitor_id: 0, .. }));
    let (ds, frame) = last_draw(&w);
    assert_eq!(ds.initial_view, view_of(h.s, h.tx, h.ty), "배율·이동 유지(R-ZOOM-3)");
    assert_eq!(frame, Some((1920, 1080)), "그 모니터 한 장");
    assert_eq!(captures(&w), before + 1);
    // 세션 알림도 같은 값(오버레이 엔진이 이것으로 시작)
    let sent = w.notifier.0.lock().unwrap().draws.last().cloned().unwrap();
    assert_eq!(sent.initial_view, ds.initial_view);
    // 확대는 깨끗이 끝: 돋보기·HUD·확대 키(Esc)
    assert_eq!(w.magnifier.0.lock().unwrap().running, None);
    assert_eq!(w.last_zoom(), Some(None));
    assert!(!w.is_registered("Escape"));
    // 판서 섬은 처음부터 이어받은 배율
    let island = w.last_island().unwrap();
    assert_eq!((island.variant.as_deref(), island.value.as_deref()), (Some("draw"), Some("×1.8")));
}

#[test]
fn 돋보기를_숨기고_화면_갱신을_기다린_뒤에_그_모니터를_찍는다() {
    let w = world();
    let mut s = service(&w);
    s.on_hotkey("zoom");
    w.timeline.clear();
    s.on_hotkey("draw");
    assert_eq!(w.timeline.events(), ["magnifier.pause", "magnifier.wait_hidden", "screen.capture", "overlay.show_draw", "magnifier.mark_draw_visible"]);
    let m = w.magnifier.0.lock().unwrap();
    assert_eq!((m.pauses, m.waits, m.on_screen), (1, 1, false), "찍을 때 돋보기는 화면에 없다");
}

#[test]
fn 진입_계측에_출처_zoom과_배율이_남는다() {
    let w = world();
    let mut s = service(&w);
    s.on_hotkey("zoom");
    for _ in 0..30 {
        s.tick_zoom_with(DT);
    }
    s.on_hotkey("draw");
    let line = s.draw_entry_line(Some(4.0)).expect("그리기 전");
    assert!(line.starts_with("mode enter draw ["), "{line}");
    assert!(line.contains("(from zoom, scale 1.2, hide "), "{line}");
    assert!(line.contains(", capture ") && line.ends_with(", ui paint 4)"), "{line}");
    let Mode::Draw { session, .. } = s.mode() else { panic!("판서 중") };
    assert!(s.draw_ready(session, Some(4.0)).is_some());
    assert_eq!(s.draw_entry_line(None), None, "한 번만");

    // 키로 연 판서는 예전 줄 그대로(출처 없음)
    s.on_hotkey("draw");
    s.on_hotkey("draw");
    let line = s.draw_entry_line(None).unwrap();
    assert!(line.contains("] (capture ") && !line.contains("from"), "{line}");
}

#[test]
fn 오른쪽_150퍼센트_모니터_확대는_커서가_옮겨가도_그_모니터로_이어받는다() {
    let w = world();
    cursor(&w, 1920 + 1440, 900);
    let mut s = service(&w);
    s.on_hotkey("zoom");
    for _ in 0..30 {
        s.tick_zoom_with(DT);
    }
    let h = s.zoom_handoff().unwrap();
    assert_eq!(h.monitor_id, 1);
    // 확대 중 커서가 왼쪽 모니터로 — 확대는 그 모니터에 머문다
    cursor(&w, 400, 300);
    s.tick_zoom_with(DT);
    s.on_hotkey("draw");
    let (ds, frame) = last_draw(&w);
    assert_eq!((ds.monitor.id, ds.monitor.scale, frame), (1, 1.5, Some((2880, 1800))));
    assert_eq!(ds.initial_view, view_of(h.s, h.tx, h.ty));
    assert_eq!(ds.cursor, PhysPoint { x: 400, y: 300 }, "펜 고리는 지금 커서");
}

#[test]
fn 확대중_트레이_판서도_이어받고_칠판_직전판서는_1배로_연다() {
    let w = world();
    let mut s = service(&w);
    s.on_hotkey("zoom");
    s.zoom_input(ZoomInput::Wheel { dy: -2, session: None, cursor: None });
    let h = s.zoom_handoff().unwrap();
    s.start_draw(DrawKind::Draw);
    assert_eq!(last_draw(&w).0.initial_view, view_of(h.s, h.tx, h.ty));

    // 칠판(Alt+3)은 확대를 끝내고 1× 빈 바탕
    let Mode::Draw { session, .. } = s.mode() else { panic!() };
    s.draw_finish(ink_app::DrawFinish { session, keep: false, kept: None, ..Default::default() });
    s.on_hotkey("zoom");
    w.timeline.clear();
    s.on_hotkey("board");
    assert!(matches!(s.mode(), Mode::Draw { board: true, .. }));
    let (ds, frame) = last_draw(&w);
    assert_eq!((ds.initial_view, frame), (DrawViewTransform::default(), None));
    assert!(!w.timeline.events().contains(&"screen.capture"));
}

#[test]
fn 확대중_캡처_키와_트레이_캡처도_돋보기가_사라진_뒤에_찍는다() {
    let w = world();
    let mut s = service(&w);
    s.on_hotkey("zoom");
    w.timeline.clear();
    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
    assert_eq!(
        w.timeline.events(),
        ["magnifier.pause", "magnifier.wait_hidden", "screen.capture", "magnifier.mark_draw_visible", "overlay.show"]
    );

    // F1 취소 시 LiveZoom으로 복귀한 상태에서 트레이 창 캡처는 돋보기를 끄고 사라진 뒤 찍는다
    s.on_hotkey("region");
    assert!(matches!(s.mode(), Mode::LiveZoom { .. }));
    w.timeline.clear();
    s.start_capture(ink_domain::snapshot::CaptureKind::Window);
    assert_eq!(w.timeline.events(), ["magnifier.stop", "magnifier.wait_hidden", "screen.capture", "overlay.show"]);
    // 그냥 끝낼 때(Esc·Alt+2)는 기다리지 않는다
    s.end_capture();
    s.on_hotkey("zoom");
    w.timeline.clear();
    s.on_hotkey("z-exit");
    assert_eq!(w.timeline.events(), ["magnifier.stop"]);
}

#[test]
fn 확대중_alt1_캡처가_실패하면_확대는_끝나고_문제_섬() {
    let w = world();
    let mut s = service(&w);
    s.on_hotkey("zoom");
    w.screen.0.lock().unwrap().capture_fails = true;
    s.on_hotkey("draw");
    assert_eq!(s.mode(), Mode::Idle);
    assert_eq!(w.magnifier.0.lock().unwrap().running, None);
    let island = w.last_island().unwrap();
    assert_eq!((island.kind, island.text.as_str()), (IslandKind::Problem, "화면을 가져오지 못했어요"));
    assert!(!w.is_registered("Escape"));
}

// ───────────────────────── 3e-handoff 결과 섬 [판서로] ─────────────────────────

#[test]
fn 결과_섬이_아니라_프리뷰_카드에_판서로_정보와_키캡이_실린다() {
    let w = world();
    let mut s = service(&w);
    capture_at(&mut s, &w, 420, 320);
    let toast = w.last_capture_toast().unwrap();
    assert_eq!(toast.kind, CaptureToastKind::Copy);
    assert!(toast.can_draw);
    assert_eq!(toast.draw_key.as_deref(), Some("Ctrl+1"));
    assert!(s.capture_frame_held());

    // 판서 키를 비우면 키캡 없이 can_draw만 true
    s.set_shortcut("draw", "");
    capture_at(&mut s, &w, 420, 320);
    let toast = w.last_capture_toast().unwrap();
    assert!(toast.can_draw && toast.draw_key.is_none());

    // 저장 결과 카드도 can_draw true
    s.update_setting("capture.result", &json!("save"));
    capture_at(&mut s, &w, 420, 320);
    let toast = w.last_capture_toast().unwrap();
    assert_eq!(toast.kind, CaptureToastKind::Save);
    assert!(toast.can_draw);
}

#[test]
fn 결과_섬이_떠_있을_때_alt1은_판서로와_같고_지나면_보통_판서() {
    let w = world();
    let mut s = service(&w);
    capture_at(&mut s, &w, 420, 320);
    let before = captures(&w);
    let now = std::time::Instant::now();
    assert_eq!(s.on_hotkey_at("draw", now), HotkeyOutcome::Draw);
    assert_eq!(captures(&w), before, "재캡처 0회 — [판서로]와 같다");
    let (ds, _) = last_draw(&w);
    let (vs, tx, ty) = fit_rect_view(FHD, 1.0, ROW);
    assert_eq!(ds.initial_view, view_of(vs, tx, ty), "고른 범위가 꽉 차게");
    // 판서를 끝내고 다시: 결과 섬 시간이 지나면 보통 판서(1×, 새로 찍음)
    s.on_hotkey_at("draw", now);
    capture_at(&mut s, &w, 420, 320);
    let later = std::time::Instant::now() + ink_app::RESULT_ISLAND_TO_DRAW + std::time::Duration::from_millis(10);
    assert_eq!(s.on_hotkey_at("draw", later), HotkeyOutcome::Draw);
    let (ds, _) = last_draw(&w);
    assert_eq!(ds.initial_view.s, 1.0, "보통 판서는 1×");
}

#[test]
fn 판서로는_다시_찍지_않고_고른_범위가_꽉_차게_그_모니터_판서로() {
    let w = world();
    let mut s = service(&w);
    capture_at(&mut s, &w, 420, 320);
    let before = captures(&w);
    w.timeline.clear();

    s.capture_to_draw();
    assert_eq!(captures(&w), before, "재캡처 0회");
    assert!(!w.timeline.events().contains(&"screen.capture"));
    assert_eq!(w.timeline.events(), ["overlay.show_draw"]);
    assert!(matches!(s.mode(), Mode::Draw { board: false, monitor_id: 0, .. }));
    let (ds, frame) = last_draw(&w);
    assert_eq!(frame, Some((1920, 1080)), "그 모니터 전체 정지 프레임");
    let (vs, tx, ty) = fit_rect_view(FHD, 1.0, ROW);
    assert_eq!(ds.initial_view, view_of(vs, tx, ty));
    assert!(vs > 1.0, "{vs}");
    // 범위 가운데가 화면 가운데(가둘 필요 없는 자리)
    let cx = (450.0 * vs + tx, 320.0 * vs + ty);
    assert!((cx.0 - 960.0).abs() < 1e-6 && (cx.1 - 540.0).abs() < 1e-6, "{cx:?}");
    let island = w.last_island().unwrap();
    assert_eq!(island.variant.as_deref(), Some("draw"));
    assert_eq!(island.value.as_deref(), Some(format!("×{vs:.2}").as_str()));
    let line = s.draw_entry_line(None).unwrap();
    assert!(line.contains(&format!("(from capture, scale {vs}, frame reused, capture 0, ")), "{line}");
    // 한 번 쓰면 놓는다(섬은 판서 섬으로 바뀌었다)
    assert!(!s.capture_frame_held());
}

#[test]
fn 다른_모니터_150퍼센트_범위는_그_모니터_프레임과_배율로() {
    let w = world();
    let mut s = service(&w);
    capture_at(&mut s, &w, 2500, 500);
    assert_eq!(w.desk.0.lock().unwrap().images.last(), Some(&(600, 300)), "표 칸이 골라졌다");
    let before = captures(&w);
    s.capture_to_draw();
    assert_eq!(captures(&w), before);
    let (ds, frame) = last_draw(&w);
    assert_eq!((ds.monitor.id, ds.monitor.scale, frame), (1, 1.5, Some((2880, 1800))));
    let (vs, tx, ty) = fit_rect_view(RIGHT, 1.5, CELL);
    assert_eq!(vs, 4.22, "논리 400×200 → 1920×1200의 88%");
    assert_eq!(ds.initial_view, view_of(vs, tx, ty));
}

#[test]
fn 삼십초가_지나면_프레임을_놓고_판서로는_새로_찍어_같은_배율로() {
    let w = world();
    let mut s = service(&w);
    capture_at(&mut s, &w, 420, 320);
    assert!(!s.expire_capture_frame(), "아직 30초 전");
    let later = Instant::now() + ink_app::capture::CAPTURE_FRAME_TTL + Duration::from_secs(1);
    assert!(s.expire_capture_frame_at(later));
    assert!(!s.capture_frame_held());
    assert!(!s.expire_capture_frame_at(later), "한 번만");

    let before = captures(&w);
    s.capture_to_draw();
    assert_eq!(captures(&w), before + 1, "프레임이 없으면 지금 화면을 찍는다");
    let (vs, tx, ty) = fit_rect_view(FHD, 1.0, ROW);
    assert_eq!(last_draw(&w).0.initial_view, view_of(vs, tx, ty));
    let line = s.draw_entry_line(None).unwrap();
    assert!(line.contains("from capture,") && !line.contains("frame reused"), "{line}");

    // 놓기 타이머가 늦어도 30초 뒤의 클릭은 새로 찍는다
    let Mode::Draw { session, .. } = s.mode() else { panic!() };
    s.draw_finish(ink_app::DrawFinish { session, keep: false, kept: None, ..Default::default() });
    capture_at(&mut s, &w, 420, 320);
    let before = captures(&w);
    s.capture_to_draw_at(later);
    assert_eq!(captures(&w), before + 1);
}

#[test]
fn 다른_모드로_가거나_잠그면_판서로_프레임을_놓는다() {
    let w = world();
    let mut s = service(&w);
    let gone = |s: &mut InkService, w: &FakeWorld| {
        assert!(!s.capture_frame_held());
        let n = w.overlay.0.lock().unwrap().draws.len();
        s.capture_to_draw();
        assert_eq!(w.overlay.0.lock().unwrap().draws.len(), n, "판서를 열지 않는다");
        assert_eq!(w.last_island().unwrap().text, "그리기로 넘길 캡처가 없어요");
    };

    // 확대가 결과 섬을 덮는다 — 그 뒤 [판서로]는 아무것도 열지 않고 확대도 그대로
    capture_at(&mut s, &w, 420, 320);
    s.on_hotkey("zoom");
    gone(&mut s, &w);
    assert!(matches!(s.mode(), Mode::LiveZoom { .. }));
    s.on_hotkey("zoom");

    capture_at(&mut s, &w, 420, 320);
    s.on_hotkey("draw");
    let Mode::Draw { session, .. } = s.mode() else { panic!() };
    s.draw_finish(ink_app::DrawFinish { session, keep: false, kept: None, ..Default::default() });
    gone(&mut s, &w);

    capture_at(&mut s, &w, 420, 320);
    s.on_hotkey("region");
    assert!(!s.capture_frame_held(), "새 캡처가 덮는다");
    s.end_capture();

    for ev in [SystemEvent::Lock, SystemEvent::Suspend, SystemEvent::DisplayChange] {
        capture_at(&mut s, &w, 420, 320);
        s.on_system_event(ev);
        gone(&mut s, &w);
        s.on_system_event(SystemEvent::Unlock);
    }
}

#[test]
fn 모니터_구성이_바뀌었으면_지금_구성에서_새로_찍는다() {
    let w = world();
    let mut s = service(&w);
    capture_at(&mut s, &w, 420, 320);
    // 왼쪽 모니터 배율만 125%로(시스템 사건 전에 단추를 누른 경우)
    w.screen.0.lock().unwrap().layout = MonitorLayout::new(vec![
        Monitor { id: 0, bounds: FHD, work: PhysRect::new(0, 0, 1920, 1040), scale: 1.25, primary: true },
        Monitor { id: 1, bounds: RIGHT, work: PhysRect::new(1920, 0, 2880, 1728), scale: 1.5, primary: false },
    ]);
    let before = captures(&w);
    s.capture_to_draw();
    assert_eq!(captures(&w), before + 1, "옛 구성의 프레임은 쓰지 않는다");
    let (ds, _) = last_draw(&w);
    assert_eq!((ds.monitor.id, ds.monitor.scale), (0, 1.25));
    let (vs, tx, ty) = fit_rect_view(FHD, 1.25, ROW);
    assert_eq!(ds.initial_view, view_of(vs, tx, ty));
}


#[test]
fn 트레이에서_이전_캡처를_고르면_재촬영_없이_판서로_열고_만료되면_지운다() {
    let w = world();
    let mut svc = service(&w);
    for i in 0..6 {
        let at = if i == 1 { (2500, 450) } else { (400, 320) };
        capture_at(&mut svc, &w, at.0, at.1);
    }
    let entries = svc.state().recent_captures;
    assert_eq!(entries.iter().map(|e| e.id).collect::<Vec<_>>(), vec![6, 5, 4, 3, 2]);
    assert!(svc.recent_thumbnail(1).is_none());
    let thumb = svc.recent_thumbnail(2).unwrap();
    assert_eq!(i32::from_le_bytes(thumb[18..22].try_into().unwrap()), 96);
    assert_ne!(Some(thumb), svc.recent_thumbnail(6));

    let n = captures(&w);
    svc.reopen_capture(2);
    assert!(!svc.draw_session().unwrap().restore_on_open);
    let rect = PhysRect::new((FHD.w - CELL.w) / 2, (FHD.h - CELL.h) / 2, CELL.w, CELL.h);
    let (s, tx, ty) = fit_rect_view(FHD, 1.0, rect);
    assert_eq!(svc.draw_session().unwrap().initial_view, view_of(s, tx, ty));
    assert_eq!(captures(&w), n);

    let session = svc.draw_session().unwrap().session;
    svc.tick_at(svc.clock_ms() + 30 * 60 * 1000);
    assert!(svc.state().recent_captures.is_empty());
    assert!(svc.recent_thumbnail(2).is_none());
    svc.reopen_capture(2);
    assert_eq!(svc.draw_session().unwrap().session, session);
    for event in [SystemEvent::Lock, SystemEvent::Suspend, SystemEvent::DisplayChange] {
        capture_at(&mut svc, &w, 400, 320);
        let id = svc.state().recent_captures[0].id;
        svc.on_system_event(event);
        assert!(svc.state().recent_captures.is_empty());
        assert!(svc.recent_thumbnail(id).is_none());
    }
}

#[test]
fn 종료_직후_빠른_캡처는_숨김을_먼저_확인한다() {
    let w = world();
    let mut s = service(&w);
    s.on_hotkey("zoom");
    s.on_hotkey("z-exit");
    assert_eq!(s.mode(), Mode::Idle);
    w.timeline.clear();
    s.capture_quick_screen();
    let events = w.timeline.events();
    assert_eq!(events.get(..2), Some(&["magnifier.wait_hidden", "screen.capture"][..]));
}

#[test]
fn 동결과_일시정지가_실패하면_숨김을_확인한_뒤에만_판서를_찍는다() {
    // 고정 실패를 판서 포기로 끝내지 않는다(2.0.6 회귀). 다만 돋보기가 사라진 것을 확인하기 전에는 찍지 않는다.
    let w = world();
    let mut s = service(&w);
    s.on_hotkey("zoom");
    w.magnifier.0.lock().unwrap().running = None;
    w.timeline.clear();
    s.on_hotkey("draw");
    let events = w.timeline.events();
    let at = |name: &str| events.iter().position(|e| *e == name).unwrap_or_else(|| panic!("{name} 없음: {events:?}"));
    assert!(at("magnifier.pause") < at("magnifier.wait_hidden"), "{events:?}");
    assert!(at("magnifier.wait_hidden") < at("screen.capture"), "{events:?}");
    assert!(matches!(s.mode(), Mode::Draw { zoom_linked: true, .. }), "{:?}", s.mode());

    // 숨김을 확인하지 못하면 여전히 찍지 않는다
    let w = world();
    let mut s = service(&w);
    s.on_hotkey("zoom");
    {
        let mut m = w.magnifier.0.lock().unwrap();
        m.running = None;
        m.hide_unconfirmed = true;
    }
    w.timeline.clear();
    s.on_hotkey("draw");
    assert!(!w.timeline.events().contains(&"screen.capture"));
    assert_eq!(s.mode(), Mode::Idle);
}

#[test]
fn 훅이_사라지면_다음_틱에_판서_안내를_한번_갱신한다() {
    let w = world();
    let mut s = service(&w);
    s.on_hotkey("zoom");
    let count = w.islands().len();
    let before = w.last_island().unwrap().detail;
    w.magnifier.0.lock().unwrap().click_draw_supported = Some(false);
    s.tick_zoom_with(DT);
    s.tick_zoom_with(DT);
    assert_eq!(w.islands().len(), count + 1);
    let detail = w.last_island().unwrap().detail.unwrap();
    assert_ne!(Some(&detail), before.as_ref());
    assert!(detail.contains("판서") && !detail.contains("휠") && !detail.contains("좌클릭"));
}

#[test]
fn 숨김_응답이_없으면_트레이_캡처를_취소하고_다음_요청에서_재시도한다() {
    let w = world();
    let mut s = service(&w);
    s.on_hotkey("zoom");
    s.on_hotkey("z-exit");
    w.magnifier.0.lock().unwrap().hide_unconfirmed = true;
    w.timeline.clear();
    s.start_capture(ink_domain::snapshot::CaptureKind::Region);
    let island = w.last_island().unwrap();
    assert_eq!(island.text, "화면을 가져오지 못했어요");
    assert!(island.detail.unwrap().contains("다시 시도"));
    assert_eq!(s.mode(), Mode::Idle);
    w.magnifier.0.lock().unwrap().hide_unconfirmed = false;
    w.timeline.clear();
    s.start_capture(ink_domain::snapshot::CaptureKind::Region);
    assert_eq!(w.timeline.events(), ["magnifier.wait_hidden", "screen.capture", "overlay.show"]);
}

#[test]
fn 숨김_실패_뒤_캡처_단축키는_오류를_알린다() {
    for slot in ["region", "window"] {
        for already_stopped in [false, true] {
            let w = world();
            let mut s = service(&w);
            s.on_hotkey("zoom");
            if already_stopped {
                s.end_zoom();
            }
            w.magnifier.0.lock().unwrap().hide_unconfirmed = true;
            s.on_hotkey(slot);
            assert_eq!(s.mode(), Mode::Idle);
            let island = w.last_island().unwrap();
            assert_eq!(
                (island.kind, island.text.as_str()),
                (IslandKind::Problem, "화면을 가져오지 못했어요")
            );
            assert_eq!(island.detail.as_deref(), Some("확대 창을 닫는 중이에요. 잠시 뒤 다시 시도해 주세요. 계속 보이면 앱을 다시 시작해 주세요."));
        }
    }
}

#[test]
fn 숨김_실패_뒤_녹화_중지_단축키가_작동한다() {
    for already_stopped in [true, false] {
        let w = world();
        let mut s = service(&w);
        w.install_recorder(&mut s);
        s.on_hotkey("record");
        s.capture_input(CaptureInput::Down {
            x: 400,
            y: 300,
            button: 0,
        });
        s.capture_input(CaptureInput::Up {
            x: 400,
            y: 300,
            button: 0,
        });
        assert!(s.recording_active());
        s.on_hotkey("zoom");
        if already_stopped {
            s.end_zoom();
        }
        w.magnifier.0.lock().unwrap().hide_unconfirmed = true;
        assert_eq!(s.on_hotkey("record"), HotkeyOutcome::Captured);
        assert!(!s.recording_active());
        assert_eq!(w.recorder.0.lock().unwrap().stopped, 1);
    }
}

#[test]
fn 숨김_실패_뒤_확대를_다시_열고_다음_캡처를_복구한다() {
    let w = world();
    let mut s = service(&w);
    s.start_zoom();
    s.end_zoom();
    w.magnifier.0.lock().unwrap().hide_unconfirmed = true;
    s.on_hotkey("region");
    w.timeline.clear();
    s.on_hotkey("zoom");
    assert!(matches!(s.mode(), Mode::LiveZoom { .. }));
    assert!(!w.timeline.events().contains(&"magnifier.wait_hidden"));
    w.magnifier.0.lock().unwrap().hide_unconfirmed = false;
    s.on_hotkey("region");
    assert!(matches!(s.mode(), Mode::Capture { .. }));
}

#[test]
fn 숨김_실패_뒤_활성_창_캡처는_화면_오류를_알린다() {
    let w = world();
    let mut s = service(&w);
    s.start_zoom();
    w.magnifier.0.lock().unwrap().hide_unconfirmed = true;
    s.capture_active_window_with(Some(1), true);
    assert_eq!(w.last_island().unwrap().text, "화면을 가져오지 못했어요");
}

#[test]
fn 이미_숨김을_요청한_판서_배경도_캡처_전에_확인한다() {
    let w = world();
    w.magnifier.0.lock().unwrap().original_frame = Some(ink_app::Frame {
        monitor_id: 0,
        width: 1920,
        height: 1080,
        bgra: std::sync::Arc::new(vec![0; 1920 * 1080 * 4]),
    });
    let mut s = service(&w);
    s.on_hotkey("zoom");
    s.on_hotkey("draw");
    let Mode::Draw { session, .. } = s.mode() else {
        panic!("판서 진입 실패")
    };
    s.draw_ready(session, None);
    w.timeline.clear();
    s.capture_quick_screen();
    let events = w.timeline.events();
    assert!(events
        .iter()
        .position(|&e| e == "magnifier.wait_hidden")
        .is_some_and(|wait| events.iter().position(|&e| e == "screen.capture").is_some_and(|cap| wait < cap)));
}

#[test]
fn 확대회귀_종료_뒤_판서와_칠판과_복원은_숨김_안내_뒤_재시도한다() {
    for slot in ["draw", "board", "restore"] {
        let w = world();
        let mut s = service(&w);
        s.start_zoom();
        s.end_zoom();
        w.magnifier.0.lock().unwrap().hide_unconfirmed = true;
        assert_eq!(s.on_hotkey(slot), HotkeyOutcome::Ignored, "{slot}");
        assert_eq!(s.mode(), Mode::Idle);
        assert!(w.last_island().unwrap().detail.unwrap().contains("확대 창"));
        w.magnifier.0.lock().unwrap().hide_unconfirmed = false;
        s.on_hotkey(slot);
        assert!(matches!(s.mode(), Mode::Draw { .. }));
    }
}

#[test]
fn 확대회귀_판서에서_캡처_전환시_숨김이_실패하면_안내한다() {
    let w = world();
    let mut s = service(&w);
    s.start_zoom();
    s.on_hotkey("draw");
    assert!(matches!(s.mode(), Mode::Draw { zoom_linked: true, .. }));
    w.magnifier.0.lock().unwrap().hide_unconfirmed = true;
    w.timeline.clear();
    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Ignored);
    assert_eq!(s.mode(), Mode::Idle);
    assert!(w.last_island().unwrap().detail.unwrap().contains("확대 창"));
    assert_eq!(w.timeline.events().iter().filter(|e| **e == "magnifier.wait_hidden").count(), 1);
}

#[test]
fn 확대회귀_캡처_프레임_재사용도_숨김_실패_뒤_다시_시도한다() {
    let w = world();
    let mut s = service(&w);
    capture_at(&mut s, &w, 350, 320);
    {
        let mut m = w.magnifier.0.lock().unwrap();
        m.fail_start = Some("start failed".into());
        m.hide_unconfirmed = true;
    }
    s.start_zoom();
    s.capture_to_draw();
    assert_eq!(s.mode(), Mode::Idle);
    assert!(w.last_island().unwrap().detail.unwrap().contains("확대 창"));
    w.magnifier.0.lock().unwrap().hide_unconfirmed = false;
    s.capture_to_draw();
    assert!(matches!(s.mode(), Mode::Draw { .. }));
}

#[test]
fn 확대회귀_확대에서_판서_재촬영이_막히면_숨김_안내를_보낸다() {
    let w = world();
    let mut s = service(&w);
    s.start_zoom();
    w.magnifier.0.lock().unwrap().hide_unconfirmed = true;
    s.on_hotkey("draw");
    assert_eq!(s.mode(), Mode::Idle);
    assert!(w.last_island().unwrap().detail.unwrap().contains("확대 창"));
}

#[test]
fn 확대회귀_버린_주석_복원은_숨김_실패시_원본을_유지한다() {
    let w = world();
    let mut s = service(&w);
    s.on_hotkey("region");
    s.capture_input(CaptureInput::Down { x: 100, y: 100, button: 0 });
    s.capture_input(CaptureInput::Move { x: 400, y: 300 });
    s.capture_input(CaptureInput::Up { x: 400, y: 300, button: 0 });
    let Mode::Capture { session, .. } = s.mode() else { panic!() };
    s.capture_annotations_with_data(session, 0, 1, Some(json!({"monitorId": 0, "document": {"pages": [{"items": [{"id": "a"}]}]}})));
    s.capture_input(CaptureInput::Command { name: "cancel".into() });
    assert!(s.discarded_capture_held());
    {
        let mut m = w.magnifier.0.lock().unwrap();
        m.fail_start = Some("start failed".into());
        m.hide_unconfirmed = true;
    }
    s.start_zoom();
    assert!(!s.restore_discarded_capture());
    assert!(s.discarded_capture_held());
    assert!(w.last_island().unwrap().detail.unwrap().contains("확대 창"));
    w.magnifier.0.lock().unwrap().hide_unconfirmed = false;
    assert!(s.restore_discarded_capture());
}

#[test]
fn 숨김_실패_뒤_비동기_녹화_starting_중_f3_중지가_작동한다() {
    use ink_domain::recording::RecPhase;
    use ink_platform_fake::{wait_rec_gate_entered, RecGateGuard};
    use std::sync::{Arc, Condvar, Mutex};

    let w = world();
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    let entered = Arc::new((Mutex::new(false), Condvar::new()));
    {
        let mut b = w.recorder.0.lock().unwrap();
        b.start_gate = Some(gate.clone());
        b.start_gate_entered = Some(entered.clone());
    }
    let mut s = service(&w);
    let gate_guard = RecGateGuard(gate);
    w.install_recorder(&mut s);
    s.set_record_async(true);
    s.update_setting("record.firstHintDone", &serde_json::json!(true));

    s.on_hotkey("record");
    s.capture_input(CaptureInput::Down { x: 400, y: 300, button: 0 });
    s.capture_input(CaptureInput::Up { x: 400, y: 300, button: 0 });
    assert_eq!(s.mode(), Mode::Idle);
    assert_eq!(s.state().recording.phase, RecPhase::Starting);
    assert!(s.recording_active());
    assert!(wait_rec_gate_entered(&entered, Duration::from_secs(5)), "start()가 게이트에 진입해야 한다");

    {
        let mut m = w.magnifier.0.lock().unwrap();
        m.fail_start = Some("zoom fail".into());
        m.hide_unconfirmed = true;
    }
    s.on_hotkey("zoom");
    assert_eq!(s.mode(), Mode::Idle);
    assert_eq!(s.state().recording.phase, RecPhase::Starting);

    assert_eq!(s.on_hotkey("record"), HotkeyOutcome::Captured);
    assert_eq!(s.state().recording.phase, RecPhase::Finalizing);

    gate_guard.release();
    let deadline = Instant::now() + Duration::from_secs(3);
    while (s.has_pending_record_work() || s.has_ready_record_work()) && Instant::now() < deadline {
        s.poll_record_worker();
        std::thread::sleep(Duration::from_millis(5));
    }
    s.poll_record_worker();

    assert_eq!(s.state().recording.phase, RecPhase::Idle);
    assert!(!s.recording_active());
    let b = w.recorder.0.lock().unwrap();
    assert!(!b.active);
    assert_eq!(b.kept.len(), 1);
}
