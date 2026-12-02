//! 실시간 확대(단계 5, Alt+2): 진입 → 틱(따라가기) → 휠·확대 안 키 → 끝. 캡처와 전환·시스템 사건·실패.

use ink_app::{HotkeyOutcome, InkService, IslandKind, IslandStage, Magnifier, MagnifierFrame, SystemEvent, ZoomInput};
use ink_domain::geometry::{PhysPoint, PhysRect};
use ink_domain::mode::Mode;
use ink_domain::shortcuts::Platform;
use ink_domain::snapshot::CaptureKind;
use ink_platform_fake::FakeWorld;
use serde_json::json;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::{Arc, Mutex};

thread_local! {
    static ALLOC_COUNTING: Cell<bool> = const { Cell::new(false) };
    static ALLOC_COUNT: Cell<usize> = const { Cell::new(0) };
}

struct CountingAlloc;

// SAFETY: System 할당자에 그대로 위임하며 스레드 로컬 플래그로 계수만 기록한다.
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if ALLOC_COUNTING.try_with(|c| c.get()).unwrap_or(false) {
            let _ = ALLOC_COUNT.try_with(|n| n.set(n.get().saturating_add(1)));
        }
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) };
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if ALLOC_COUNTING.try_with(|c| c.get()).unwrap_or(false) {
            let _ = ALLOC_COUNT.try_with(|n| n.set(n.get().saturating_add(1)));
        }
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL_ALLOC: CountingAlloc = CountingAlloc;

fn measure_allocs<R>(f: impl FnOnce() -> R) -> (R, usize) {
    // TLS 슬롯을 계수 시작 전에 초기화한다.
    let _ = ALLOC_COUNT.try_with(|n| n.set(0));
    let _ = ALLOC_COUNTING.try_with(|c| c.set(true));
    let out = f();
    let _ = ALLOC_COUNTING.try_with(|c| c.set(false));
    let count = ALLOC_COUNT.try_with(|n| n.get()).unwrap_or(0);
    (out, count)
}

const DT: f64 = 1.0 / 60.0;
const FHD: PhysRect = PhysRect::new(0, 0, 1920, 1080);
/// 확대 중 잡는 전역 키는 Esc(끝) 하나 — 방향키는 아래 앱(PPT 넘기기)으로 가야 한다(사용자 결정)
const ZOOM_KEYS: [&str; 1] = ["Escape"];
const ARROWS: [&str; 2] = ["ArrowUp", "ArrowDown"];

fn service(w: &FakeWorld) -> InkService {
    service_on(w, Platform::Win)
}

fn service_on(w: &FakeWorld, platform: Platform) -> InkService {
    let mut s = InkService::new(w.ports(), platform, "test");
    s.set_magnifier(w.magnifier_port());
    s.start();
    s
}

fn cursor(w: &FakeWorld, x: i32, y: i32) {
    w.screen.0.lock().unwrap().cursor = PhysPoint { x, y };
}

fn running(w: &FakeWorld) -> Option<(PhysRect, PhysRect, f64)> {
    w.magnifier.0.lock().unwrap().running
}

fn zooming(s: &InkService) -> bool {
    matches!(s.mode(), Mode::LiveZoom { .. })
}

#[test]
fn 쉬다가_alt2는_커서_모니터에_돋보기와_확대_섬을_띄우고_esc만_잠시_잡는다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    let globals = w.registered_count();
    assert!(ZOOM_KEYS.iter().all(|k| !w.is_registered(k)), "쉬는 동안 방향키·Esc는 다른 앱 것");

    assert_eq!(s.on_hotkey("zoom"), HotkeyOutcome::Zoom);
    assert!(matches!(s.mode(), Mode::LiveZoom { monitor_id: 0, .. }));
    assert!(matches!(s.state().mode, Mode::LiveZoom { .. }));
    // 부드러운 진입: 첫 프레임은 1.0× 원본에서 시작하고 틱을 거치며 목표 1.2×로 부드럽게 수렴한다.
    assert_eq!(running(&w), Some((FHD, FHD, 1.0)));

    let island = w.last_island().unwrap();
    assert_eq!((island.kind, island.variant.as_deref(), island.mode.as_deref()), (IslandKind::Mode, Some("zoom"), Some("zoom")));
    assert_eq!(island.text, "화면 확대");
    assert_eq!(island.detail.as_deref(), Some("휠 배율 · 좌클릭 판서 · Esc 종료"));
    assert_eq!(island.value.as_deref(), Some("×1.2"));
    let keys: Vec<&str> = island.hints.iter().map(|h| h.key.as_str()).collect();
    assert_eq!(keys, ["휠", "클릭", "Alt 1", "Esc"]);

    assert!(ZOOM_KEYS.iter().all(|k| w.is_registered(k)));
    assert!(ARROWS.iter().all(|k| !w.is_registered(k)), "방향키는 잡지 않는다");
    assert_eq!(w.registered_count(), globals + 1);

    settle(&mut s);
    // 커서 (400, 300), 기본 1.2× → 원본 1600×900. 마우스 위치대로: 원본 왼쪽 ≈ 커서 × (1 − 1/1.2)
    assert_eq!(running(&w), Some((FHD, PhysRect::new(67, 50, 1600, 900), 1.2)));

    let hud = w.last_zoom().flatten().expect("HUD 상태");
    assert_eq!(
        (hud.monitor_label.as_str(), hud.scale_label.as_str(), hud.cursor_style.as_str(), hud.render_pointer, hud.show_minimap, hud.locked),
        ("모니터 1", "×1.2", "brackets", false, true, false)
    );
    assert!((hud.viewport.w - 1.0 / 1.2).abs() < 1e-6 && (hud.viewport.h - 1.0 / 1.2).abs() < 1e-6);
    // 확대 화면의 커서 = 실제 커서 핫스폿 — 클릭 자리가 곧 보이는 자리
    let c = hud.cursor_css.expect("커서가 확대 화면 안");
    assert_eq!((c.x, c.y), (400.0, 300.0));
    // 커서를 옮기면 다음 틱에 그 자리 둘레가 확대된다(모서리 → 모서리)
    cursor(&w, 1919, 1079);
    assert!(s.tick_zoom_with(DT));
    assert_eq!(running(&w).unwrap().1, PhysRect::new(320, 180, 1600, 900));
    let c = w.last_zoom().flatten().unwrap().cursor_css.unwrap();
    assert_eq!((c.x, c.y), (1919.0, 1079.0));
}

#[test]
fn 같은_키나_esc로_끝내면_돋보기와_확대_키를_푼다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    let globals = w.registered_count();
    s.on_hotkey("zoom");
    assert_eq!(s.on_hotkey("zoom"), HotkeyOutcome::Zoom);
    assert_eq!(s.mode(), Mode::Idle);
    assert_eq!(running(&w), None);
    assert_eq!(w.magnifier.0.lock().unwrap().stops, 1);
    assert_eq!(w.registered_count(), globals);
    assert!(ZOOM_KEYS.iter().all(|k| !w.is_registered(k)));
    assert_eq!(w.last_island().unwrap().kind, IslandKind::End);
    assert_eq!(w.last_zoom(), Some(None), "HUD를 거둔다");

    s.on_hotkey("zoom");
    assert_eq!(s.on_hotkey("z-exit"), HotkeyOutcome::Zoom);
    assert_eq!(s.mode(), Mode::Idle);
    assert_eq!(w.magnifier.0.lock().unwrap().stops, 2);
    // 확대가 끝난 뒤의 Esc는 우리 것이 아니다
    assert_eq!(s.on_hotkey("z-exit"), HotkeyOutcome::Ignored);
    assert_eq!(s.zoom_handoff(), None);
}

/// 배율 전환이 끝날 때까지 틱(1초 넘게 걸리면 실패).
fn settle(s: &mut InkService) {
    for _ in 0..60 {
        if s.zoom_view().is_some_and(|v| v.settled()) {
            return;
        }
        assert!(s.tick_zoom_with(DT));
    }
    panic!("배율 전환이 1초 안에 끝나지 않았다: {:?}", s.zoom_view());
}

/// 부드러운 종료 애니메이션이 완료될 때까지 틱(0.5초 넘게 걸리면 실패).
fn settle_exit(s: &mut InkService) -> usize {
    for i in 1..=30 {
        if !s.tick_zoom_with(DT) {
            return i;
        }
    }
    panic!("부드러운 종료가 0.5초 안에 끝나지 않았다: {:?}", s.zoom_view());
}

#[test]
fn 마우스_위치대로_후광은_확대와_이동_뒤에도_물리_핫스폿을_따른다() {
    for platform in [Platform::Mac, Platform::Win] {
        check_pointer_halo(platform);
    }
}

fn check_pointer_halo(platform: Platform) {
    use ink_domain::geometry::{Monitor, MonitorLayout};

    for (left, width, height, dpi, x, y) in [(0, 3840, 2160, 2.0, 1550, 850), (3840, 1920, 1080, 1.0, 4550, 490)] {
        let w = FakeWorld::new();
        let bounds = PhysRect::new(left, 0, width, height);
        w.screen.0.lock().unwrap().layout = MonitorLayout::new(vec![Monitor { id: 0, bounds, work: bounds, scale: dpi, primary: true }]);
        cursor(&w, x, y);
        let mut s = service_on(&w, platform);
        s.on_hotkey("zoom");
        let check = |x, y| {
            let hud = w.last_zoom().flatten().unwrap();
            let c = hud.cursor_css.unwrap();
            let dx = left as f64 + c.x * dpi - x as f64;
            let dy = c.y * dpi - y as f64;
            assert!(dx.abs() <= 1.0 && dy.abs() <= 1.0, "{platform:?} {dpi}, {}배 ({x}, {y}) 오차 ({dx}, {dy})", hud.scale);
        };
        check(x, y);
        for _ in 0..70 { s.zoom_input(ZoomInput::Wheel { dy: -1, session: None, cursor: None }); }
        settle(&mut s);
        assert_eq!(s.zoom_view().unwrap().scale, 8.0);
        check(x, y);
        cursor(&w, x + 146, y + 88);
        s.tick_zoom_with(DT);
        check(x + 146, y + 88);
    }
}

#[test]
fn 맥_가운데로_따라가는_두_방식은_확대된_커서에_후광을_놓는다() {
    for follow in ["instant", "smooth"] {
        let w = FakeWorld::new();
        let mut s = service_on(&w, Platform::Mac);
        assert!(s.update_setting("zoom.follow", &json!(follow)).ok);
        cursor(&w, 700, 400);
        s.on_hotkey("zoom");
        let check = |x: i32, y: i32| {
            let vp = w.magnifier.0.lock().unwrap().last_frame.unwrap().viewport;
            let hotspot_x = (f64::from(x) - vp.ox + 0.5) * vp.scale - 0.5;
            let hotspot_y = (f64::from(y) - vp.oy + 0.5) * vp.scale - 0.5;
            let c = w.last_zoom().flatten().unwrap().cursor_css.unwrap();
            assert!((c.x - hotspot_x).abs() <= 1.0 && (c.y - hotspot_y).abs() <= 1.0, "{follow} {}배 {c:?}", vp.scale);
        };
        check(700, 400);
        s.zoom_input(ZoomInput::Wheel { dy: -68, session: None, cursor: None });
        settle(&mut s);
        assert_eq!(running(&w).unwrap().2, 8.0);
        check(700, 400);
        cursor(&w, 768, 430);
        s.tick_zoom_with(DT);
        check(768, 430);
    }
}

#[test]
fn 휠은_목표_배율을_0점1씩_옮기고_화면은_틱마다_부드럽게_따라가며_1배까지() {
    let w = FakeWorld::new();
    cursor(&w, 1100, 600);
    let mut s = service(&w);
    s.on_hotkey("zoom");
    settle(&mut s);
    let at = |w: &FakeWorld| w.last_zoom().flatten().unwrap().cursor_css.unwrap();
    let before = at(&w);

    // 휠 한 칸: 목표 = 1.2 + 0.1 = 1.3, 섬 글자는 바로·화면은 아직 그대로
    s.zoom_input(ZoomInput::Wheel { dy: -1, session: None, cursor: None });
    assert_eq!(s.zoom_view().unwrap().target, 1.3);
    assert_eq!(w.last_island().unwrap().value.as_deref(), Some("×1.3"));
    assert_eq!(running(&w).unwrap().2, 1.2, "화면은 틱이 옮긴다");
    s.tick_zoom_with(DT);
    let mid = running(&w).unwrap().2;
    assert!(mid > 1.2 && mid < 1.3, "{mid}");
    settle(&mut s);
    assert!((running(&w).unwrap().2 - 1.3).abs() < 1e-9);
    assert_eq!(w.last_zoom().flatten().unwrap().scale_label, "×1.3");
    let after = at(&w);
    assert!((after.x - before.x).abs() <= 1.3 && (after.y - before.y).abs() <= 1.3, "{before:?} → {after:?}");

    // 여러 칸을 빨리 돌려도 목표만 쌓이고 화면은 한 번에 부드럽게 (1.3 + 0.2 - 0.1 = 1.4)
    s.zoom_input(ZoomInput::Wheel { dy: -1, session: None, cursor: None });
    s.zoom_input(ZoomInput::Wheel { dy: -1, session: None, cursor: None });
    s.zoom_input(ZoomInput::Wheel { dy: 1, session: None, cursor: None });
    settle(&mut s);
    assert!((running(&w).unwrap().2 - 1.4).abs() < 1e-9);
    // 없어진 칸(z-in·z-out)과 확대 화면 안 다른 키 이름은 아무 일도 안 한다
    assert_eq!(s.on_hotkey("z-in"), HotkeyOutcome::Ignored);
    s.zoom_input(ZoomInput::Key { slot: "z-in".into() });
    assert!((s.zoom_view().unwrap().target - 1.4).abs() < 1e-9);

    // 1×까지 내려가도 끝내지 않는다 — 원본 = 모니터 전체
    for _ in 0..10 {
        s.zoom_input(ZoomInput::Wheel { dy: 1, session: None, cursor: None });
    }
    settle(&mut s);
    assert_eq!(running(&w).unwrap(), (FHD, FHD, 1.0));
    assert_eq!(w.last_island().unwrap().value.as_deref(), Some("×1.0"));
    assert!(zooming(&s));
    for _ in 0..75 {
        s.zoom_input(ZoomInput::Wheel { dy: -1, session: None, cursor: None });
    }
    settle(&mut s);
    assert_eq!(running(&w).unwrap().2, 8.0);
    let src = running(&w).unwrap().1;
    assert!(FHD.intersect(&src) == Some(src), "원본은 모니터 안: {src:?}");
    // 트랙패드(연속): 칸의 소수배(0.5칸 = 0.05배율)
    s.zoom_input(ZoomInput::Scroll { notches: 0.5, session: None, cursor: None });
    settle(&mut s);
    assert!((running(&w).unwrap().2 - 7.95).abs() < 1e-9);

    s.zoom_input(ZoomInput::Key { slot: "z-exit".into() });
    assert!(s.zoom_exiting());
    settle_exit(&mut s);
    assert_eq!(s.mode(), Mode::Idle);
    // 확대가 아닐 때의 입력은 무시
    s.zoom_input(ZoomInput::Wheel { dy: -1, session: None, cursor: None });
    assert_eq!(w.magnifier.0.lock().unwrap().starts, 1);
}

#[test]
fn 좌클릭_진입은_zoom_draw로_전환하고_우클릭_복귀와_옛_세션을_가린다() {
    let w = FakeWorld::new();
    cursor(&w, 960, 540);
    let mut s = service(&w);
    assert!(s.update_setting("zoom.startScale", &json!(1.5)).ok);
    s.on_hotkey("zoom");
    settle(&mut s);
    let Mode::LiveZoom { session, .. } = s.mode() else { panic!() };
    assert_eq!(running(&w).unwrap().2, 1.5);

    // 옛 세션 번호 Lock은 무시
    s.zoom_input(ZoomInput::Lock { session: Some(session - 1), cursor: Some(PhysPoint { x: 960, y: 540 }) });
    assert!(zooming(&s));

    // 좌클릭 → 곧바로 ZoomDraw 진입
    s.zoom_input(ZoomInput::Lock { session: Some(session), cursor: Some(PhysPoint { x: 960, y: 540 }) });
    let Mode::Draw { session: draw_session, zoom_linked: true, .. } = s.mode() else {
        panic!("ZoomDraw여야: {:?}", s.mode());
    };
    assert_eq!(running(&w), None);
    assert_eq!(w.magnifier.0.lock().unwrap().pauses, 1);

    // 우클릭 복귀(ReturnToZoom) → 1.5× 유지한 채 LiveZoom Following 복귀
    s.draw_finish(ink_app::DrawFinish {
        session: draw_session,
        action: ink_app::DrawFinishAction::ReturnToZoom,
        keep: false,
        kept: None,
        view: None,
    });
    assert!(zooming(&s));
    assert!((s.zoom_view().unwrap().scale - 1.5).abs() < 1e-9);
    assert_eq!(w.last_island().unwrap().detail.as_deref(), Some("휠 배율 · 좌클릭 판서 · Esc 종료"));
    for _ in 0..10 {
        s.tick_zoom_with(DT);
    }
    assert!(s.zoom_view().is_some());
}

#[test]
fn 가운데로_따라가기는_부드럽고_죽은_영역에서는_멈추고_설정은_바로_반영() {
    let w = FakeWorld::new();
    cursor(&w, 960, 540);
    let mut s = service(&w);
    s.update_setting("zoom.follow", &json!("smooth"));
    s.on_hotkey("zoom");
    settle(&mut s);
    assert_eq!(running(&w).unwrap().1, PhysRect::new(160, 90, 1600, 900));
    let sent = || w.notifier.0.lock().unwrap().zooms.len();
    let updates_before = w.magnifier.0.lock().unwrap().updates.len();

    // 죽은 영역(±80) 안 — 원본은 그대로, 틱마다 돋보기에 같은 값을 알린다(멈춤 감시 신호)
    cursor(&w, 1000, 540);
    assert!(s.tick_zoom_with(DT));
    assert_eq!(running(&w).unwrap().1, PhysRect::new(160, 90, 1600, 900));
    assert_eq!(w.magnifier.0.lock().unwrap().updates.len(), updates_before + 1);
    let n = sent();
    // 멈춘 1틱은 디바운스(max(2틱, 25ms))로 유예, 2틱(33ms)째에 멈춤 표본 1회 발행 후에는 보내지 않는다.
    assert!(s.tick_zoom_with(DT));
    assert_eq!(sent(), n, "1틱 미동에서는 멈춤 표본을 유예");
    assert!(s.tick_zoom_with(DT));
    assert_eq!(sent(), n + 1, "2틱·25ms 이상 정지 시 멈춤 표본 1회");
    assert!(s.tick_zoom_with(DT));
    assert_eq!(sent(), n + 1, "바뀐 것이 없으면 HUD에 다시 보내지 않는다");

    // 바깥 — 죽은 영역을 넘은 만큼의 0.35
    let prev_cx = s.zoom_view().unwrap().center_x;
    assert!((prev_cx - 960.0).abs() < 0.1, "{prev_cx}");
    cursor(&w, 1400, 540);
    s.tick_zoom_with(DT);
    let v = s.zoom_view().unwrap();
    let expected = prev_cx + ((1400.0 - prev_cx) - 80.0) * 0.35;
    assert!((v.center_x - expected).abs() < 1e-9, "{} vs {expected}", v.center_x);
    assert_eq!(running(&w).unwrap().1.x, 286);

    // 바로 따라가기로 바꾸면 다음 틱부터(가장자리 1920−800=1120에 가둔다)
    s.update_setting("zoom.follow", &json!("instant"));
    s.tick_zoom_with(DT);
    assert_eq!(s.zoom_view().unwrap().center_x, 1120.0);
    assert_eq!(running(&w).unwrap().1.x, 320);

    // 위치 지도 끄기도 다음 틱에 HUD로
    s.update_setting("zoom.minimap", &json!(false));
    s.tick_zoom_with(DT);
    assert!(!w.last_zoom().flatten().unwrap().show_minimap);

    s.on_hotkey("zoom");
    settle_exit(&mut s);
    assert!(!s.tick_zoom_with(DT), "끝났으면 틱을 멈추라고 알린다");
}

#[test]
fn 확대_중_커서_스타일_변경과_hud_포인터_전달() {
    let w = FakeWorld::new();
    w.magnifier.0.lock().unwrap().hud_pointer_on_follow = true;
    cursor(&w, 960, 540);
    let mut s = service(&w);
    s.on_hotkey("zoom");

    // 기본값: brackets, Pointer 모드에서는 render_pointer = false
    let hud = w.last_zoom().flatten().unwrap();
    assert_eq!(hud.cursor_style, "brackets");
    assert!(!hud.render_pointer);

    // 확대 중 커서 스타일 변경 시 즉시 HUD에 반영
    assert!(s.update_setting("zoom.cursorStyle", &json!("pill")).ok);
    assert_eq!(w.last_zoom().flatten().unwrap().cursor_style, "pill");

    // Smooth 추적에서는 HUD 포인터 요청 true, ZoomDraw 중 HUD 포인터 false, 우클릭 복귀 시 true
    assert!(s.update_setting("zoom.follow", &json!("smooth")).ok);
    assert!(s.tick_zoom_with(DT));
    assert!(w.last_zoom().flatten().unwrap().render_pointer);

    s.zoom_input(ZoomInput::Lock { session: None, cursor: None });
    let Mode::Draw { session: ds, .. } = s.mode() else { panic!() };
    assert_eq!(w.last_zoom(), Some(None));

    s.draw_finish(ink_app::DrawFinish {
        session: ds,
        action: ink_app::DrawFinishAction::ReturnToZoom,
        keep: false,
        kept: None,
        view: None,
    });
    assert!(w.last_zoom().flatten().unwrap().render_pointer);
}

#[test]
fn 이중_진입_트레이로_다시_시작해도_돋보기와_확대_키는_하나() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    let globals = w.registered_count();
    s.start_zoom();
    let Mode::LiveZoom { session: first, .. } = s.mode() else { panic!("확대 중이어야") };
    // 가짜 돋보기는 멈추지 않고 다시 띄우면 실패한다 → 서비스가 언제나 먼저 멈추는지 본다
    s.start_zoom();
    let Mode::LiveZoom { session: second, .. } = s.mode() else { panic!("다시 시작") };
    assert!(second > first);
    let m = w.magnifier.0.lock().unwrap();
    assert_eq!((m.starts, m.stops, m.running.is_some()), (2, 1, true));
    drop(m);
    assert_eq!(w.registered_count(), globals + 1, "확대 키(Esc)는 한 벌만");

    // 단축키로 끄고 켜기 반복
    for _ in 0..3 {
        s.on_hotkey("zoom");
        s.on_hotkey("zoom");
    }
    assert!(zooming(&s));
    assert_eq!(w.registered_count(), globals + 1);
}

#[test]
fn 확대_중_캡처_키는_확대를_끝내고_캡처로_캡처_중_alt2는_캡처를_끝내고_확대로() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    s.on_hotkey("zoom");
    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
    assert!(matches!(s.mode(), Mode::Capture { kind: CaptureKind::Region, .. }));
    assert_eq!(running(&w), None, "캡처 전에 돋보기를 내린다(확대 화면이 찍히지 않게)");
    assert!(ZOOM_KEYS.iter().all(|k| !w.is_registered(k)));
    assert!(w.overlay.0.lock().unwrap().showing.is_some());

    assert_eq!(s.on_hotkey("zoom"), HotkeyOutcome::Zoom);
    assert!(zooming(&s));
    assert!(w.overlay.0.lock().unwrap().showing.is_none(), "캡처 정지 이미지를 버린다");
    assert!(running(&w).is_some());

    // 트레이 캡처도 확대를 끝낸다
    s.start_capture(CaptureKind::Window);
    assert!(matches!(s.mode(), Mode::Capture { kind: CaptureKind::Window, .. }));
    assert_eq!(running(&w), None);
}

#[test]
fn 잠금_절전_화면_구성_변경이면_확대를_끝낸다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    for ev in [SystemEvent::Lock, SystemEvent::Suspend] {
        s.on_hotkey("zoom");
        s.on_system_event(ev);
        assert_eq!(s.mode(), Mode::Idle, "{ev:?}");
        assert_eq!(running(&w), None);
    }
    s.on_hotkey("zoom");
    s.on_system_event(SystemEvent::Unlock);
    s.on_system_event(SystemEvent::ThemeChange);
    assert!(zooming(&s), "풀림·테마는 확대를 그대로 둔다");
    s.on_system_event(SystemEvent::DisplayChange);
    assert_eq!(s.mode(), Mode::Idle);
    let island = w.last_island().unwrap();
    assert_eq!((island.kind, island.text.as_str()), (IslandKind::Info, "화면이 바뀌어 확대를 끝냈어요"));
    assert_eq!(w.magnifier.0.lock().unwrap().stops, 3);
}

#[test]
fn 돋보기를_못_띄우면_문제_섬이고_모드와_키는_그대로() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    let globals = w.registered_count();
    w.magnifier.0.lock().unwrap().fail_start = Some("MagInitialize failed".into());
    s.on_hotkey("zoom");
    assert_eq!(s.mode(), Mode::Idle);
    let island = w.last_island().unwrap();
    assert_eq!((island.kind, island.text.as_str()), (IslandKind::Problem, "확대를 시작하지 못했어요"));
    assert_eq!(w.registered_count(), globals);

    // 돋보기 어댑터가 없는 곳(맥 1차) = 기본 NoMagnifier
    let w2 = FakeWorld::new();
    let mut plain = InkService::new(w2.ports(), Platform::Win, "test");
    plain.start();
    plain.on_hotkey("zoom");
    assert_eq!(plain.mode(), Mode::Idle);
    assert_eq!(w2.last_island().unwrap().text, "화면 확대를 지원하지 않아요");

    // 보안 화면
    let w3 = FakeWorld::new();
    let mut sec = service(&w3);
    w3.probe.0.lock().unwrap().secure_desktop = true;
    sec.on_hotkey("zoom");
    assert_eq!(sec.mode(), Mode::Idle);
    assert_eq!(w3.magnifier.0.lock().unwrap().starts, 0);
}

#[test]
fn c3_확대_준비_섬_실패_롤백과_성공_페이로드_일치() {
    // 1. start_frame 실패 시 [Prepare(zoom) -> CancelPrepare(End) -> Commit(Problem)] 순으로 발행
    let w = FakeWorld::new();
    let mut s = service(&w);
    w.magnifier.0.lock().unwrap().fail_start = Some("MagInitialize failed".into());
    s.on_hotkey("zoom");
    assert_eq!(s.mode(), Mode::Idle);
    let seq: Vec<_> = w
        .notifier
        .0
        .lock()
        .unwrap()
        .islands
        .iter()
        .map(|ev| (ev.kind, ev.stage, ev.variant.clone(), ev.monitor_id))
        .collect();
    assert_eq!(
        seq,
        vec![
            (IslandKind::Mode, IslandStage::Prepare, Some("zoom".into()), Some(0)),
            (IslandKind::End, IslandStage::CancelPrepare, None, None),
            (IslandKind::Problem, IslandStage::Commit, None, None),
        ]
    );

    // 2. start_frame 성공 시 Prepare와 Commit의 직렬화 JSON(stage는 serde(skip))과 필드 일치
    let w_ok = FakeWorld::new();
    let mut s_ok = service(&w_ok);
    s_ok.on_hotkey("zoom");
    let islands = w_ok.notifier.0.lock().unwrap().islands.clone();
    assert_eq!(islands.len(), 2);
    assert_eq!(islands[0].stage, IslandStage::Prepare);
    assert_eq!(islands[1].stage, IslandStage::Commit);
    assert_eq!(islands[0].monitor_id, Some(0));
    assert_eq!(islands[0].monitor_id, islands[1].monitor_id);
    assert_eq!(
        serde_json::to_value(&islands[0]).unwrap(),
        serde_json::to_value(&islands[1]).unwrap(),
        "Prepare와 Commit의 프런트엔드 JSON 페이로드는 완전히 같아야 한다"
    );
}

#[test]
fn 돋보기가_스스로_멈추면_틱에서_확대를_끝낸다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    let globals = w.registered_count();
    s.on_hotkey("zoom");
    w.magnifier.0.lock().unwrap().fail_update = true;
    assert!(!s.tick_zoom_with(DT));
    assert_eq!(s.mode(), Mode::Idle);
    assert_eq!(w.registered_count(), globals);
    let islands = w.notifier.0.lock().unwrap().islands.clone();
    let tail: Vec<IslandKind> = islands.iter().rev().take(2).map(|i| i.kind).collect();
    assert_eq!(tail, [IslandKind::Problem, IslandKind::End]);
    assert_eq!(islands.last().unwrap().text, "확대를 끝냈어요");
}

#[test]
fn 단축키를_잠시_끄면_alt2는_무시하지만_트레이로_연_확대는_esc로_끝난다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    s.set_hotkeys_enabled(false);
    assert_eq!(s.on_hotkey("zoom"), HotkeyOutcome::Ignored);
    assert_eq!(s.mode(), Mode::Idle);
    s.start_zoom();
    assert!(zooming(&s));
    assert_eq!(s.on_hotkey("z-exit"), HotkeyOutcome::Zoom);
    assert_eq!(s.mode(), Mode::Idle);
}

#[test]
fn 확대_중_alt1은_확대를_끝내고_넘기고_핀_키는_확대를_둔다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    s.on_hotkey("zoom");
    s.on_hotkey("pin");
    assert!(zooming(&s), "핀·타이머 같은 키는 확대를 그대로 둔다");
    // 5.3: Alt+1은 확대를 끝내고 그 순간 확대 화면 그대로 판서로 이어받는다(값은 tests/handoff.rs)
    assert_eq!(s.on_hotkey("draw"), HotkeyOutcome::Draw);
    assert!(!zooming(&s));
    assert!(matches!(s.mode(), Mode::Draw { board: false, .. }));
    assert_eq!(running(&w), None);
}

#[test]
fn 이어받기_값은_그_모니터_판서_초기_변환과_같다() {
    let w = FakeWorld::new();
    // 오른쪽 150% 모니터(1920, 0, 2880×1800) 가운데
    cursor(&w, 1920 + 1440, 900);
    let mut s = service(&w);
    s.on_hotkey("zoom");
    settle(&mut s);
    let h = s.zoom_handoff().expect("확대 중");
    assert_eq!((h.monitor_id, h.scale), (1, 1.2));
    assert_eq!(h.source, PhysRect::new(1920 + 240, 150, 2400, 1500));
    assert!((h.s - 1.2).abs() < 1e-9 && (h.tx + 240.08333333333334 / 1.5 * 1.2).abs() < 1e-6 && (h.ty + 150.08333333333334 / 1.5 * 1.2).abs() < 1e-6, "{h:?}");
    let hud = w.last_zoom().flatten().unwrap();
    assert_eq!(hud.monitor_label, "모니터 2");
    // 후광 = CSS px(물리 / 1.5)
    let c = hud.cursor_css.unwrap();
    assert!((c.x - 1440.0 / 1.5).abs() < 1e-9, "{c:?}");
}

#[test]
fn 다른_앱이_esc를_잡고_있어도_확대는_되고_alt2로_끝낸다() {
    let w = FakeWorld::new();
    w.taken(&["Escape"]);
    let mut s = service(&w);
    let globals = w.registered_count();
    s.on_hotkey("zoom");
    assert!(zooming(&s));
    assert!(!w.is_registered("Escape") && ARROWS.iter().all(|k| !w.is_registered(k)));
    assert_eq!(w.registered_count(), globals);
    assert_eq!(s.on_hotkey("z-exit"), HotkeyOutcome::Ignored, "잡지 못한 키는 우리 것이 아니다");
    assert!(zooming(&s));
    s.on_hotkey("zoom");
    assert_eq!(w.registered_count(), globals);
}

#[test]
fn 확대_중_커서_스타일_되돌리기와_초기화가_hud에_즉시_반영된다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    s.on_hotkey("zoom");
    assert_eq!(w.last_zoom().flatten().unwrap().cursor_style, "brackets");

    assert!(s.update_setting("zoom.cursorStyle", &json!("pill")).ok);
    assert_eq!(w.last_zoom().flatten().unwrap().cursor_style, "pill");

    assert!(s.undo().ok);
    assert_eq!(w.last_zoom().flatten().unwrap().cursor_style, "brackets");

    assert!(s.update_setting("zoom.cursorStyle", &json!("pulse")).ok);
    assert_eq!(w.last_zoom().flatten().unwrap().cursor_style, "pulse");

    s.reset_all();
    assert_eq!(w.last_zoom().flatten().unwrap().cursor_style, "brackets");
}

#[test]
fn 부드러운_진입은_1배에서_시작해_단조_확대되며_섬과_hud는_목표배율을_유지한다() {
    let w = FakeWorld::new();
    cursor(&w, 600, 400);
    let mut s = service(&w);
    assert!(s.update_setting("zoom.startScale", &json!(1.5)).ok);

    assert_eq!(s.on_hotkey("zoom"), HotkeyOutcome::Zoom);
    assert_eq!(running(&w).unwrap().2, 1.0, "첫 프레임은 1.0×에서 단절 없이 시작");
    assert_eq!(w.last_island().unwrap().value.as_deref(), Some("×1.5"));
    assert_eq!(w.last_zoom().flatten().unwrap().scale_label, "×1.5");

    let mut prev = 1.0;
    let mut ticks = 0;
    while !s.zoom_view().unwrap().settled() {
        assert!(s.tick_zoom_with(DT));
        ticks += 1;
        let cur = running(&w).unwrap().2;
        assert!(cur > prev && cur <= 1.5 + 1e-9, "단조 확대 위반: {prev} -> {cur}");
        assert_eq!(w.last_zoom().flatten().unwrap().scale_label, "×1.5", "진입 중 scale_label 고정");
        prev = cur;
        assert!(ticks < 25, "진입 수렴이 너무 느림: {ticks}");
    }
    assert!((running(&w).unwrap().2 - 1.5).abs() < 1e-9);
}

#[test]
fn 부드러운_종료는_hud와_섬을_즉시_정리하고_1배까지_축소된_뒤_중복_없이_완전_종료된다() {
    let w = FakeWorld::new();
    cursor(&w, 960, 540);
    let mut s = service(&w);
    let globals = w.registered_count();
    assert!(s.update_setting("zoom.startScale", &json!(2.0)).ok);

    s.on_hotkey("zoom");
    settle(&mut s);
    assert!((running(&w).unwrap().2 - 2.0).abs() < 1e-9);

    let islands_before_exit = w.islands().len();
    assert_eq!(s.on_hotkey("zoom"), HotkeyOutcome::Zoom);
    assert!(s.zoom_exiting(), "2.0×에서 종료 시 부드러운 축소 상태 진입");
    assert!(zooming(&s));
    assert_eq!(s.zoom_handoff(), None, "종료 중에는 판서 이어받기 불가");
    assert_eq!(w.last_zoom(), Some(None), "종료 시작 즉시 HUD 숨김");
    assert_eq!(w.last_island().unwrap().kind, IslandKind::End, "종료 시작 즉시 종료 섬 1회 발행");
    assert_eq!(w.magnifier.0.lock().unwrap().stops, 0, "축소 애니메이션 완료 전까지 돋보기 유지");

    // 종료 중 휠·스크롤·좌클릭은 상태를 망가뜨리지 않고 무시된다
    s.zoom_input(ZoomInput::Wheel { dy: -5, session: None, cursor: None });
    s.zoom_input(ZoomInput::Scroll { notches: -2.0, session: None, cursor: None });
    s.zoom_input(ZoomInput::Lock { session: None, cursor: None });
    assert!(s.zoom_exiting());
    assert!(zooming(&s), "종료 중 좌클릭은 ZoomDraw로 진입하지 않는다");

    let mut prev = running(&w).unwrap().2;
    let mut ticks = 0;
    loop {
        ticks += 1;
        let alive = s.tick_zoom_with(DT);
        if !alive {
            break;
        }
        let cur = running(&w).unwrap().2;
        assert!(cur < prev && cur >= 1.0 - 1e-9, "단조 축소 위반: {prev} -> {cur}");
        prev = cur;
        assert!(ticks < 20, "종료 수렴이 너무 느림: {ticks}");
    }
    assert_eq!(s.mode(), Mode::Idle);
    assert!(!s.zoom_exiting());
    assert_eq!(running(&w), None);
    assert_eq!(w.magnifier.0.lock().unwrap().stops, 1);
    assert_eq!(w.registered_count(), globals);
    let end_count = w.islands()[islands_before_exit..].iter().filter(|i| i.kind == IslandKind::End).count();
    assert_eq!(end_count, 1, "IslandKind::End 중복 발행 금지");
}

#[test]
fn 종료_중_재진입_이중종료_모드전환_시스템사건이_안전하게_동작한다() {
    let w = FakeWorld::new();
    cursor(&w, 960, 540);
    let mut s = service(&w);
    assert!(s.update_setting("zoom.startScale", &json!(2.0)).ok);

    // 1) 종료 도중 Alt+2 재입력 → 축소를 취소하고 중단 없이 다시 확대
    s.on_hotkey("zoom");
    settle(&mut s);
    s.on_hotkey("zoom");
    assert!(s.zoom_exiting());
    assert!(s.tick_zoom_with(DT));
    let mid_scale = running(&w).unwrap().2;
    assert!(mid_scale > 1.0 && mid_scale < 2.0, "{mid_scale}");
    assert_eq!(s.on_hotkey("zoom"), HotkeyOutcome::Zoom);
    assert!(!s.zoom_exiting());
    assert!(zooming(&s));
    assert_eq!(w.magnifier.0.lock().unwrap().stops, 0, "돋보기 재시작 없이 연속 복귀");
    assert_eq!(w.last_island().unwrap().kind, IslandKind::Mode);
    assert!(w.last_zoom().flatten().is_some());
    settle(&mut s);
    assert!((running(&w).unwrap().2 - 2.0).abs() < 1e-9);

    // 2) 종료 도중 Esc 두 번 → 즉시 하드 종료
    s.on_hotkey("z-exit");
    assert!(s.zoom_exiting());
    assert!(s.tick_zoom_with(DT));
    assert_eq!(s.on_hotkey("z-exit"), HotkeyOutcome::Zoom);
    assert_eq!(s.mode(), Mode::Idle);
    assert!(!s.zoom_exiting());
    assert_eq!(running(&w), None);

    // 3) 종료 도중 Alt+1 → 확대 하드 종료 후 일반 1.0× 판서 진입
    s.on_hotkey("zoom");
    settle(&mut s);
    s.on_hotkey("zoom");
    assert!(s.tick_zoom_with(DT));
    assert_eq!(s.on_hotkey("draw"), HotkeyOutcome::Draw);
    assert!(matches!(s.mode(), Mode::Draw { zoom_linked: false, .. }));
    assert!((s.draw_session().unwrap().initial_view.s - 1.0).abs() < 1e-9);
    let Mode::Draw { session: ds, .. } = s.mode() else { panic!() };
    s.draw_finish(ink_app::DrawFinish { session: ds, ..Default::default() });

    // 4) 종료 도중 트레이 판서 → 확대 하드 종료 후 일반 1.0× 판서 진입
    s.on_hotkey("zoom");
    settle(&mut s);
    s.on_hotkey("zoom");
    assert!(s.tick_zoom_with(DT));
    s.start_draw(ink_domain::mode::DrawKind::Draw);
    assert!(matches!(s.mode(), Mode::Draw { zoom_linked: false, .. }));
    assert!((s.draw_session().unwrap().initial_view.s - 1.0).abs() < 1e-9);
    let Mode::Draw { session: ds2, .. } = s.mode() else { panic!() };
    s.draw_finish(ink_app::DrawFinish { session: ds2, ..Default::default() });

    // 5) 종료 도중 F1 캡처 → 즉시 돋보기 숨김 후 캡처 진입
    s.on_hotkey("zoom");
    settle(&mut s);
    s.on_hotkey("zoom");
    assert!(s.tick_zoom_with(DT));
    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
    assert!(matches!(s.mode(), Mode::Capture { kind: CaptureKind::Region, .. }));
    assert_eq!(running(&w), None);
    s.end_capture();

    // 6) 종료 도중 DisplayChange → 즉시 안전 종료
    s.on_hotkey("zoom");
    settle(&mut s);
    s.on_hotkey("zoom");
    assert!(s.tick_zoom_with(DT));
    s.on_system_event(SystemEvent::DisplayChange);
    assert_eq!(s.mode(), Mode::Idle);
    assert!(!s.zoom_exiting());
    assert_eq!(running(&w), None);
}

#[test]
fn 시작배율은_0점1_단위_1점1부터_3점0까지_허용하며_진입_첫틱_지연에도_부드럽게_확대된다() {
    let w = FakeWorld::new();
    cursor(&w, 960, 540);
    let mut s = service(&w);

    assert!(!s.update_setting("zoom.startScale", &json!(1.0)).ok);
    assert!(!s.update_setting("zoom.startScale", &json!(3.1)).ok);
    assert!(s.update_setting("zoom.startScale", &json!(1.1)).ok);
    assert!(s.update_setting("zoom.startScale", &json!(3.0)).ok);
    assert!(s.update_setting("zoom.startScale", &json!(1.7)).ok);

    assert_eq!(s.on_hotkey("zoom"), HotkeyOutcome::Zoom);
    assert_eq!(running(&w).unwrap().2, 1.0);
    assert_eq!(w.last_island().unwrap().value.as_deref(), Some("×1.7"));

    // 첫 틱이 100ms 지연되더라도 한 번에 1.7×로 튀지 않고 부드럽게 이어진다
    assert!(s.tick_zoom_with(0.10));
    let after_first = running(&w).unwrap().2;
    assert!(after_first > 1.05 && after_first < 1.30, "after_first={after_first}");
    assert!(!s.zoom_view().unwrap().settled());

    settle(&mut s);
    assert!((running(&w).unwrap().2 - 1.7).abs() < 1e-9);
}

#[derive(Default)]
struct ZeroAllocMagState {
    last_frame: Option<MagnifierFrame>,
    last_tick_cursor: Option<PhysPoint>,
    updates: usize,
}

struct ZeroAllocMagnifier(Arc<Mutex<ZeroAllocMagState>>);

impl Magnifier for ZeroAllocMagnifier {
    fn start(&mut self, _monitor: PhysRect, _source: PhysRect, _scale: f64) -> Result<(), String> {
        Ok(())
    }

    fn start_frame(&mut self, _monitor: PhysRect, frame: MagnifierFrame) -> Result<(), String> {
        let mut g = self.0.lock().unwrap();
        g.last_frame = Some(frame);
        Ok(())
    }

    fn update(&mut self, _source: PhysRect, _scale: f64) -> Result<(), String> {
        self.0.lock().unwrap().updates += 1;
        Ok(())
    }

    fn update_frame(&mut self, frame: MagnifierFrame) -> Result<(), String> {
        let mut g = self.0.lock().unwrap();
        g.last_frame = Some(frame);
        g.last_tick_cursor = ink_app::live_zoom::current_tick_cursor();
        g.updates += 1;
        Ok(())
    }

    fn stop(&mut self) {}
}

#[test]
fn zoom_tick_zero_alloc_steady_state() {
    let w = FakeWorld::new();
    cursor(&w, 960, 540);
    let mag_state = Arc::new(Mutex::new(ZeroAllocMagState::default()));
    let mut s = InkService::new(w.ports(), Platform::Win, "test");
    s.set_magnifier(Box::new(ZeroAllocMagnifier(mag_state.clone())));
    s.start();

    assert_eq!(s.on_hotkey("zoom"), HotkeyOutcome::Zoom);
    settle(&mut s);
    let updates_before = mag_state.lock().unwrap().updates;

    // 1) 정상 상태(수렴 완료)에서 1,000틱 실행 시 힙 할당 0회여야 한다(B-11).
    let ((), allocs) = measure_allocs(|| {
        for _ in 0..1000 {
            assert!(s.tick_zoom_with(DT));
        }
    });
    assert_eq!(allocs, 0, "확대 틱 1,000회 정상 상태에서 힙 할당이 0이어야 함 (측정={allocs})");
    assert_eq!(mag_state.lock().unwrap().updates, updates_before + 1000);
    assert_eq!(mag_state.lock().unwrap().last_tick_cursor, Some(PhysPoint { x: 960, y: 540 }));
    assert_eq!(ink_app::live_zoom::current_tick_cursor(), None, "틱 스코프 밖에서는 None으로 복원");

    // 2) 설정 변경이 캐시 리비전으로 즉시 반영되고, 이후 다시 1,000틱 0-할당이 유지된다.
    assert!(s.update_setting("zoom.follow", &json!("smooth")).ok);
    assert!(s.update_setting("zoom.crispText", &json!(false)).ok);
    assert!(s.update_setting("zoom.cursorStyle", &json!("pill")).ok);
    assert!(s.update_setting("zoom.minimap", &json!(false)).ok);
    assert!(s.update_setting("general.lang", &json!("en")).ok);

    cursor(&w, 1300, 700);
    assert!(s.tick_zoom_with(DT));
    let frame = mag_state.lock().unwrap().last_frame.expect("frame");
    assert_eq!(frame.follow, ink_domain::zoom::FollowMode::Smooth);
    assert!(!frame.crisp_text);
    assert_eq!(mag_state.lock().unwrap().last_tick_cursor, Some(PhysPoint { x: 1300, y: 700 }));
    let hud = w.last_zoom().flatten().expect("HUD");
    assert_eq!(hud.cursor_style, "pill");
    assert!(!hud.show_minimap);
    assert_eq!(hud.monitor_label, "Display 1");

    // 수렴 뒤 재차 1,000틱 0-할당 확인
    for _ in 0..60 {
        assert!(s.tick_zoom_with(DT));
    }
    let ((), allocs_after) = measure_allocs(|| {
        for _ in 0..1000 {
            assert!(s.tick_zoom_with(DT));
        }
    });
    assert_eq!(allocs_after, 0, "설정 변경 후 재수렴 1,000틱 힙 할당이 0이어야 함 (측정={allocs_after})");
}

#[test]
fn 확대_hud_표본은_커서를_읽은_시각과_따라가기_모드를_싣고_멈추면_멈춤_표본을_한_번_보낸다() {
    let w = FakeWorld::new();
    cursor(&w, 400, 300);
    let mut s = service(&w);
    s.on_hotkey("zoom");
    settle(&mut s);
    let sent = || w.notifier.0.lock().unwrap().zooms.len();
    let epoch_now = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64() * 1000.0;

    // 움직이는 동안: 틱마다 보내고 표본 시각은 커서를 읽은 벽시계(epoch ms)이며 줄지 않는다.
    let mut last_t = 0.0;
    for i in 1..=5 {
        let before = epoch_now();
        cursor(&w, 400 + i * 7, 300 + i * 3);
        assert!(s.tick_zoom_with(DT));
        let after = epoch_now();
        let hud = w.last_zoom().flatten().expect("HUD");
        assert!(hud.sample_t >= before - 1.0 && hud.sample_t <= after + 1.0, "{} not in [{before}, {after}]", hud.sample_t);
        assert!(hud.sample_t >= last_t, "표본 시각은 단조");
        last_t = hud.sample_t;
        assert_eq!(hud.follow, ink_domain::zoom::FollowMode::Pointer);
        let c = hud.cursor_css.unwrap();
        assert_eq!((c.x, c.y), ((400 + i * 7) as f64, (300 + i * 3) as f64));
    }
    // 멈춤: 1틱 정지에서는 즉시 멈춤 표본을 쏘지 않고(저속 톱니 방지), max(2틱, 25ms) 충족 시 1회 발행 후 0회
    let n = sent();
    assert!(s.tick_zoom_with(DT));
    assert_eq!(sent(), n, "1틱 미동으로는 멈춤 표본을 보내지 않는다");
    assert!(s.tick_zoom_with(DT));
    assert_eq!(sent(), n + 1, "2틱 및 33ms>=25ms 충족 시 멈춤 표본 1회 발행");
    let stop = w.last_zoom().flatten().unwrap();
    assert_eq!(stop.cursor_css.map(|c| (c.x, c.y)), Some((435.0, 315.0)), "멈춤 표본은 마지막 자리 그대로");
    assert!(stop.sample_t >= last_t);
    for _ in 0..10 {
        assert!(s.tick_zoom_with(DT));
    }
    assert_eq!(sent(), n + 1, "멈춘 뒤에는 보내지 않는다");

    // 설정의 따라가기 모드가 표본에 실린다(HUD가 보상 기준을 고른다)
    s.update_setting("zoom.follow", &json!("smooth"));
    cursor(&w, 900, 500);
    assert!(s.tick_zoom_with(DT));
    assert_eq!(w.last_zoom().flatten().unwrap().follow, ink_domain::zoom::FollowMode::Smooth);
}

#[test]
fn 확대_hud_빠른_이동_뒤_첫_정지_틱에_멈춤_표본_60hz() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    s.on_hotkey("zoom");
    settle(&mut s);
    for i in 1..=8 {
        cursor(&w, 400 + i * 33, 300);
        s.tick_zoom_with(DT);
    }
    let sent = || w.notifier.0.lock().unwrap().zooms.len();
    let n = sent();
    s.tick_zoom_with(DT);
    assert_eq!(sent(), n + 1, "첫 정지 틱에 멈춤을 알린다");
    assert_eq!(w.last_zoom().flatten().unwrap().cursor_css.unwrap().x, 664.0);
    s.tick_zoom_with(DT);
    assert_eq!(sent(), n + 1, "같은 멈춤을 다시 보내지 않는다");
}

#[test]
fn 확대_hud_240hz_125hz_마우스_패턴은_거짓_멈춤_표본이_없다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    s.on_hotkey("zoom");
    settle(&mut s);
    let dt = 1.0 / 240.0;
    let sent = || w.notifier.0.lock().unwrap().zooms.len();
    for i in 1..=20 {
        let n = sent();
        cursor(&w, 400 + i * 6, 300);
        s.tick_zoom_with(dt);
        assert_eq!(sent(), n + 1);
        s.tick_zoom_with(dt);
        assert_eq!(sent(), n + 1, "입력 사이의 빈 틱은 정지가 아니다");
    }
    let n = sent();
    s.tick_zoom_with(dt);
    assert_eq!(sent(), n);
    s.tick_zoom_with(dt);
    assert_eq!(sent(), n + 1, "12.5 ms가 지나면 한 번 알린다");
    s.tick_zoom_with(dt);
    assert_eq!(sent(), n + 1);
}

#[test]
fn 확대_hud_틱_아닌_발행은_미동_틱으로_세지_않는다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    s.on_hotkey("zoom");
    settle(&mut s);
    cursor(&w, 401, 300);
    s.tick_zoom_with(DT);
    s.update_setting("zoom.minimap", &json!(false));
    let sent = || w.notifier.0.lock().unwrap().zooms.len();
    let n = sent();
    s.tick_zoom_with(0.030);
    assert_eq!(sent(), n, "설정 발행 뒤 첫 정지 틱에는 저속 디바운스를 유지한다");
    s.tick_zoom_with(DT);
    assert_eq!(sent(), n + 1);
}

#[test]
fn c2_240hz_멈춤_디바운스와_미니맵_격자_양자화_정착() {
    let w = FakeWorld::new();
    cursor(&w, 500, 300);
    let mut s = service(&w);
    s.on_hotkey("zoom");
    settle(&mut s);

    // 240 Hz 환경(dt ≈ 4.17 ms)에서 커서가 1회 이동한 뒤 2틱(8.3 ms < 25 ms) 동안 멈춰도 멈춤 표본을 쏘지 않는다.
    let dt_240 = 1.0 / 240.0;
    cursor(&w, 510, 300);
    assert!(s.tick_zoom_with(dt_240));
    let after_move = w.notifier.0.lock().unwrap().zooms.len();

    for _ in 0..5 {
        assert!(s.tick_zoom_with(dt_240)); // 5 * 4.17ms = 20.8 ms < 25 ms
    }
    assert_eq!(w.notifier.0.lock().unwrap().zooms.len(), after_move, "240Hz 25ms 미만 정지에서는 멈춤 표본 미발행");

    // 누적 정지가 25 ms를 넘는 틱에서 정확히 1회 멈춤 표본 발행
    assert!(s.tick_zoom_with(dt_240)); // 6 * 4.17ms ≈ 25.0 ms
    assert_eq!(w.notifier.0.lock().unwrap().zooms.len(), after_move + 1);
    for _ in 0..10 {
        assert!(s.tick_zoom_with(dt_240));
    }
    assert_eq!(w.notifier.0.lock().unwrap().zooms.len(), after_move + 1, "멈춤 확정 후 추가 틱 IPC 0회");

    // MiniMap 격자 내 미세 뷰포트 변화 억제 + 정착 시 정확한 최종 viewport 1회 보장
    s.update_setting("zoom.follow", &json!("smooth"));
    s.update_setting("zoom.minimap", &json!(true));
    cursor(&w, 700, 400);
    assert!(s.tick_zoom_with(DT));
    // Smooth 수렴까지 틱 실행 후 마지막 발행된 HUD의 viewport가 service view.viewport와 정확히 일치해야 함
    settle(&mut s);
    for _ in 0..3 {
        assert!(s.tick_zoom_with(DT));
    }
    let last_hud = w.last_zoom().flatten().expect("HUD");
    let final_vp = ink_domain::zoom::viewport(&s.zoom_view().unwrap());
    assert!((last_hud.viewport.x - final_vp.x).abs() < 1e-12);
    assert!((last_hud.viewport.y - final_vp.y).abs() < 1e-12);
}

/// 틱에서 HUD 발신이 돋보기 갱신보다 먼저인지 잰다: 갱신을 받는 순간까지 HUD가 몇 번 나갔는지 적는다.
struct OrderProbeMagnifier {
    notifier: FakeWorldZooms,
    seen_at_update: Arc<Mutex<Vec<usize>>>,
}

type FakeWorldZooms = Arc<dyn Fn() -> usize + Send + Sync>;

impl Magnifier for OrderProbeMagnifier {
    fn start(&mut self, _monitor: PhysRect, _source: PhysRect, _scale: f64) -> Result<(), String> {
        Ok(())
    }

    fn update(&mut self, _source: PhysRect, _scale: f64) -> Result<(), String> {
        Ok(())
    }

    fn update_frame(&mut self, _frame: MagnifierFrame) -> Result<(), String> {
        let n = (self.notifier)();
        self.seen_at_update.lock().unwrap().push(n);
        Ok(())
    }

    fn stop(&mut self) {}
}

#[test]
fn 확대_틱은_hud를_돋보기_갱신보다_먼저_보낸다() {
    let w = FakeWorld::new();
    cursor(&w, 400, 300);
    let mut s = InkService::new(w.ports(), Platform::Win, "test");
    let seen = Arc::new(Mutex::new(Vec::new()));
    let notifier = w.notifier.0.clone();
    s.set_magnifier(Box::new(OrderProbeMagnifier {
        notifier: Arc::new(move || notifier.lock().unwrap().zooms.len()),
        seen_at_update: seen.clone(),
    }));
    s.start();
    s.on_hotkey("zoom");
    settle(&mut s);
    let before = w.notifier.0.lock().unwrap().zooms.len();
    seen.lock().unwrap().clear();
    cursor(&w, 640, 360);
    assert!(s.tick_zoom_with(DT));
    let after = w.notifier.0.lock().unwrap().zooms.len();
    assert_eq!(after, before + 1, "커서가 움직였으니 HUD 1회");
    assert_eq!(*seen.lock().unwrap(), vec![before + 1], "돋보기 갱신 시점에 HUD는 이미 나가 있다");
}
