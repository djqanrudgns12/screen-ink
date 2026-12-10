//! 캡처 진입 흐름(단계 2): 정지 스냅숏 → 오버레이 → 계측 → 끝. 모드 전환·시스템 사건.

use ink_app::{HotkeyOutcome, InkService, IslandKind, SystemEvent};
use ink_domain::geometry::PhysRect;
use ink_domain::mode::Mode;
use ink_domain::shortcuts::Platform;
use ink_domain::snapshot::{CaptureKind, RawWindow};
use ink_platform_fake::FakeWorld;
use serde_json::json;
use std::time::{Duration, Instant};

fn service(w: &FakeWorld) -> InkService {
    let mut s = InkService::new(w.ports(), Platform::Win, "test");
    s.start();
    s
}

#[test]
fn f1은_캡처_먼저_표시_나중이고_모드_섬을_띄운다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
    assert_eq!(w.screen.0.lock().unwrap().captures, 1);
    let o = w.overlay.0.lock().unwrap();
    let (session, frames) = o.showing.expect("오버레이가 보임");
    assert_eq!(frames, 2, "모니터마다 이미지 한 장");
    assert_eq!(o.shown[0].monitors.len(), 2);
    drop(o);
    assert!(matches!(s.mode(), Mode::Capture { kind: CaptureKind::Region, .. }));
    let island = w.last_island().unwrap();
    assert_eq!((island.kind, island.variant.as_deref(), island.mode.as_deref()), (IslandKind::Mode, Some("region"), Some("region")));
    assert_eq!(island.hints.len(), 4);
    // 스냅숏은 창 목록을 같은 순간에 담는다
    assert_eq!(s.snapshot().unwrap().windows.len(), 1);
    // 기본 강조 = 커서 모니터 전체(작업 표시줄 포함)
    let shown = w.overlay.0.lock().unwrap().shown[0].clone();
    assert_eq!(shown.highlight, Some(PhysRect::new(0, 0, 1920, 1080)));
    assert!(matches!(s.state().mode, Mode::Capture { session: x, .. } if x == session));
}

#[test]
fn 트레이_메뉴로는_단축키가_꺼져_있어도_시작한다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    s.set_hotkeys_enabled(false);
    s.start_capture(CaptureKind::Region);
    assert!(matches!(s.mode(), Mode::Capture { .. }));
    s.start_capture(CaptureKind::Region);
    assert!(matches!(s.mode(), Mode::Capture { .. }), "메뉴는 끝내기가 아니라 새로 시작");
}

#[test]
fn 같은_키는_끝_다른_캡처_키는_전환() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    s.on_hotkey("region");
    let first = w.overlay.0.lock().unwrap().showing.unwrap().0;
    s.on_hotkey("region");
    assert_eq!(s.mode(), Mode::Idle);
    assert!(w.overlay.0.lock().unwrap().showing.is_none(), "정지 이미지를 버린다");
    assert_eq!(w.last_island().unwrap().kind, IslandKind::End);

    s.on_hotkey("region");
    s.on_hotkey("record");
    let now = w.overlay.0.lock().unwrap().showing.unwrap().0;
    assert!(now > first);
    assert!(matches!(s.mode(), Mode::Capture { kind: CaptureKind::Record, .. }));
}

#[test]
fn f2_두_번은_활성_창_요청으로_넘긴다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    assert!(s.update_setting("capture.quickMode", &serde_json::json!("pick")).ok);
    s.on_hotkey("window");
    // 단계 6.1부터 서비스가 활성 창을 바로 찍는다(자세한 흐름은 tests/window_record.rs)
    assert_eq!(s.on_hotkey("window"), HotkeyOutcome::Captured);
    assert_eq!(s.mode(), Mode::Idle);
}

#[test]
fn 그림이_그려지면_계측_한_줄과_통계() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    s.on_hotkey_at("region", Instant::now() - Duration::from_millis(30));
    let session = w.overlay.0.lock().unwrap().showing.unwrap().0;
    assert!(s.overlay_ready(session + 99).is_none(), "다른 세션은 무시");
    let t = s.overlay_ready(session).expect("계측");
    assert!(t.ready_ms.unwrap() >= 30.0);
    assert_eq!((t.monitors, t.windows), (2, 1));
    assert!(t.log_line().starts_with("overlay ready ["));
    assert!(s.overlay_ready(session).is_none(), "첫 모니터만 센다");
    assert_eq!(s.entry_stats().unwrap().n, 1);
}

#[test]
fn 네이티브_정지_화면이면_그_순간이_진입_시간이고_ui가_늦어도_남는다() {
    let w = FakeWorld::new();
    w.overlay.0.lock().unwrap().native = true;
    let mut s = service(&w);
    s.on_hotkey_at("region", Instant::now() - Duration::from_millis(40));
    s.on_hotkey("region"); // UI가 알리기 전에 끝냄
    let st = s.entry_stats().expect("표본 하나");
    assert_eq!(st.n, 1);
    assert!(st.p50 >= 40.0 && st.p50 < 1_000.0);
}

#[test]
fn 감지_제외_앱과_자기_창은_스냅숏에_없다() {
    let w = FakeWorld::new();
    w.screen.0.lock().unwrap().windows.push(RawWindow {
        handle: 2,
        pid: 8,
        exe: "LICECAP.EXE".into(),
        rect: PhysRect::new(0, 0, 300, 300),
        visible: true,
        ..Default::default()
    });
    w.screen.0.lock().unwrap().windows.push(RawWindow { handle: 3, pid: std::process::id(), rect: PhysRect::new(0, 0, 300, 300), visible: true, ..Default::default() });
    let mut s = service(&w);
    s.update_setting("capture.excluded", &json!([{ "exe": "licecap.exe", "mode": "exclude" }]));
    s.on_hotkey("region");
    let handles: Vec<u64> = s.snapshot().unwrap().windows.iter().map(|x| x.handle).collect();
    assert_eq!(handles, vec![1]);
}

#[test]
fn 캡처나_표시가_실패하면_모드에_들어가지_않고_알린다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    w.screen.0.lock().unwrap().capture_fails = true;
    s.on_hotkey("region");
    assert_eq!(s.mode(), Mode::Idle);
    assert_eq!(w.last_island().unwrap().text, "화면을 가져오지 못했어요");
    w.screen.0.lock().unwrap().capture_fails = false;
    w.overlay.0.lock().unwrap().fail_show = true;
    s.on_hotkey("region");
    assert_eq!(s.mode(), Mode::Idle);
    assert_eq!(w.last_island().unwrap().kind, IslandKind::Problem);
}

#[test]
fn 화면_기록_권한이_없으면_단추_하나로_켜는_칸을_연다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    {
        let mut sc = w.screen.0.lock().unwrap();
        sc.capture_fails = true;
        sc.fail_reason = Some(ink_app::NO_SCREEN_PERMISSION.into());
    }
    s.on_hotkey("region");
    assert_eq!(s.mode(), Mode::Idle);
    let island = w.last_island().unwrap();
    assert_eq!((island.kind, island.text.as_str()), (IslandKind::Problem, "화면 기록 권한이 필요해요"));
    // M10: 길을 글로 알리는 대신 단추 하나(요청 + 설정 칸 열기), 설정을 다녀올 동안 남는다
    assert_eq!(island.button.as_ref().map(|b| b.action.as_str()), Some(ink_app::ACTION_PERM_SCREEN));
    assert!(island.duration_ms.is_some_and(|ms| ms >= 10_000));
}

#[test]
fn 보안_화면에서는_조용히_한_번만_알린다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    w.probe.0.lock().unwrap().secure_desktop = true;
    s.on_hotkey("region");
    s.on_hotkey("region");
    assert_eq!(s.mode(), Mode::Idle);
    let islands = w.notifier.0.lock().unwrap().islands.iter().filter(|i| i.variant.as_deref() == Some("security")).count();
    assert_eq!(islands, 1);
    assert_eq!(w.screen.0.lock().unwrap().captures, 0);
}

#[test]
fn 잠금은_모드를_끝내고_배치_변경은_오버레이를_다시_맞춘다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    let prepared = w.overlay.0.lock().unwrap().prepared;
    assert_eq!(prepared, 1, "시작할 때 한 번 맞춘다");
    s.on_hotkey("region");
    assert_eq!(w.overlay.0.lock().unwrap().prepared, 1, "배치가 같으면 다시 맞추지 않는다");
    s.on_system_event(SystemEvent::Lock);
    assert_eq!(s.mode(), Mode::Idle);

    w.screen.0.lock().unwrap().layout.monitors.pop();
    s.on_system_event(SystemEvent::DisplayChange);
    assert_eq!(w.overlay.0.lock().unwrap().prepared, 2);
    s.on_system_event(SystemEvent::Resume);
    assert_eq!(w.overlay.0.lock().unwrap().prepared, 3, "깨어나면 지문이 같아도 다시");
    s.on_hotkey("region");
    assert_eq!(w.overlay.0.lock().unwrap().showing.unwrap().1, 1);
}

#[test]
fn 단축키를_꺼도_캡처는_트레이에서_시작할_수_있게_모드만_막는다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    s.set_hotkeys_enabled(false);
    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Ignored);
    assert_eq!(s.mode(), Mode::Idle);
}

#[test]
fn capture_element와_magnet_설정이_선택기에_반영된다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    assert!(s.update_setting("capture.element", &json!(false)).ok);
    assert!(s.update_setting("capture.magnet", &json!(false)).ok);
    s.on_hotkey("region");
    assert!(w.elements.0.lock().unwrap().requested.is_empty(), "capture.element=false면 UIA/AX 색인을 요청하지 않는다");
    let shown = w.overlay.0.lock().unwrap().shown.last().unwrap().clone();
    assert!(!shown.magnet_enabled);
}

#[test]
fn f1은_surfaces를_스레드_범위_밖_메인에서_캡처보다_먼저_부른다() {
    use ink_app::{ScreenSource, WindowCatalog};
    use ink_domain::geometry::MonitorLayout;
    use ink_domain::snapshot::SurfaceSnapshot;
    use std::sync::{Arc, Mutex};

    struct OrderCatalog {
        main_id: std::thread::ThreadId,
        inner: ink_platform_fake::FakeScreen,
        events: Arc<Mutex<Vec<&'static str>>>,
    }
    impl WindowCatalog for OrderCatalog {
        fn windows(&self) -> Vec<RawWindow> {
            self.events.lock().unwrap().push("windows.list");
            self.inner.windows()
        }
        fn surfaces(&self) -> SurfaceSnapshot {
            assert_eq!(std::thread::current().id(), self.main_id, "surfaces()는 메인 스레드에서만 호출되어야 한다(CORE-01/NEW-01)");
            self.events.lock().unwrap().push("windows.surfaces");
            self.inner.surfaces()
        }
    }

    struct OrderScreen {
        inner: ink_platform_fake::FakeScreen,
        events: Arc<Mutex<Vec<&'static str>>>,
    }
    impl ScreenSource for OrderScreen {
        fn capture(&mut self, layout: &MonitorLayout) -> Result<Vec<ink_app::Frame>, String> {
            self.events.lock().unwrap().push("screen.capture");
            self.inner.capture(layout)
        }
    }

    let w = FakeWorld::new();
    let events = Arc::new(Mutex::new(Vec::new()));
    let mut ports = w.ports();
    ports.windows = Box::new(OrderCatalog {
        main_id: std::thread::current().id(),
        inner: w.screen.clone(),
        events: events.clone(),
    });
    ports.screen = Box::new(OrderScreen {
        inner: w.screen.clone(),
        events: events.clone(),
    });

    let mut s = InkService::new(ports, Platform::Win, "test");
    s.start();
    let t0 = Instant::now();
    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
    assert!(t0.elapsed() < Duration::from_secs(1));

    let log = events.lock().unwrap().clone();
    let surf_pos = log.iter().position(|&x| x == "windows.surfaces").expect("surfaces called in F1");
    let cap_pos = log.iter().position(|&x| x == "screen.capture").expect("capture called in F1");
    assert!(surf_pos < cap_pos, "F1에서도 surfaces < capture 순서여야 한다: {log:?}");

    // F2(quick screen) 경로에서도 surfaces < capture 순서를 보장해야 한다(NEW-02)
    s.end_capture();
    events.lock().unwrap().clear();
    s.start_quick("quick");
    let quick_log = events.lock().unwrap().clone();
    let q_surf = quick_log.iter().position(|&x| x == "windows.surfaces").expect("surfaces called in quick");
    let q_cap = quick_log.iter().position(|&x| x == "screen.capture").expect("capture called in quick");
    assert!(q_surf < q_cap, "quick에서도 surfaces < capture 순서여야 한다: {quick_log:?}");
}

#[test]
fn 지연_캡처_esc는_단축키_정지_미등록_녹화중_시스템잠금에서도_누수_없이_풀린다() {
    let w = FakeWorld::new();
    let mut s = service(&w);

    // 1) 단축키 일시 정지 상태 + 트레이로 지연 시작 -> DELAY_CANCEL_SLOT Esc로 취소 및 해제
    s.set_hotkeys_enabled(false);
    s.start_quick("delay");
    assert!(s.delay_pending().is_some());
    assert!(w.is_registered("Escape") || w.is_registered("Esc"));
    assert_eq!(s.on_hotkey(ink_app::DELAY_CANCEL_SLOT), HotkeyOutcome::Captured);
    assert!(s.delay_pending().is_none());
    assert!(!w.is_registered("Escape") && !w.is_registered("Esc"));

    // 2) delay 슬롯이 빈 상태 + capturing_keys 중에서도 DELAY_CANCEL_SLOT은 잠기지 않고 풀린다
    s.set_hotkeys_enabled(true);
    s.set_shortcut("delay", "");
    s.start_quick("delay");
    assert!(s.delay_pending().is_some());
    assert!(w.is_registered("Escape") || w.is_registered("Esc"));
    s.begin_shortcut_capture();
    assert!(s.delay_pending().is_none(), "단축키 녹화 시작 시 지연 캡처 취소");
    assert!(!w.is_registered("Escape") && !w.is_registered("Esc"));
    s.end_shortcut_capture();

    // 3) SystemEvent::Lock에서도 지연 Esc 해제
    s.start_quick("delay");
    assert!(s.delay_pending().is_some());
    assert!(w.is_registered("Escape") || w.is_registered("Esc"));
    s.on_system_event(SystemEvent::Lock);
    assert!(s.delay_pending().is_none());
    assert!(!w.is_registered("Escape") && !w.is_registered("Esc"));
}

#[test]
fn custom_modes_clip_to_monitor_and_repeat_the_last_shape() {
    use ink_app::{CaptureInput, CaptureToastSource};
    use ink_domain::geometry::PhysPoint;

    let world = FakeWorld::new();
    let mut app = service(&world);
    assert!(app.update_setting("capture.fixedWidth", &json!(31)).ok);
    assert!(app.update_setting("capture.fixedHeight", &json!(17)).ok);
    app.start_capture(CaptureKind::Fixed);
    let overlay = world.overlay.0.lock().unwrap().shown.last().unwrap().clone();
    assert_eq!(overlay.fixed_size, Some((31, 17)));
    app.capture_input(CaptureInput::FinishCustom { session: overlay.session + 1, points: vec![PhysPoint { x: 1, y: 1 }] });
    assert!(matches!(app.mode(), Mode::Capture { .. }));
    app.capture_input(CaptureInput::FinishCustom { session: overlay.session, points: vec![PhysPoint { x: 1, y: 1 }] });
    assert_eq!(app.mode(), Mode::Idle);
    let last = || world.notifier.0.lock().unwrap().capture_toasts.iter().flatten().last().unwrap().clone();
    assert_eq!((last().source, last().width, last().height), (CaptureToastSource::Fixed, 31, 17));

    assert_eq!(world.desk.0.lock().unwrap().alpha_preserved_copies, 0);

    app.start_capture(CaptureKind::Freehand);
    let session = world.overlay.0.lock().unwrap().showing.unwrap().0;
    app.capture_input(CaptureInput::FinishCustom {
        session,
        points: vec![PhysPoint { x: 100, y: 100 }, PhysPoint { x: 130, y: 100 }, PhysPoint { x: 100, y: 120 }],
    });
    let original = last();
    assert_eq!(world.desk.0.lock().unwrap().alpha_preserved_copies, 1);
    assert_eq!((original.source, original.width, original.height), (CaptureToastSource::Freehand, 31, 21));
    assert!(app.set_shortcut("repeat", "Ctrl+Shift+F6").ok);
    assert_eq!(app.on_hotkey("repeat"), HotkeyOutcome::Captured);
    let repeated = last();
    assert_ne!(repeated.id, original.id);
    assert_eq!((repeated.source, repeated.width, repeated.height), (original.source, original.width, original.height));

    let bounds = world.screen.0.lock().unwrap().layout.virtual_bounds();
    app.start_quick("desktop");
    assert_eq!((last().source, last().width, last().height), (CaptureToastSource::Desktop, bounds.w as u32, bounds.h as u32));
}

/// 스크롤 시험용 세계: 96×400 모니터 한 장, 행마다 다른 무늬(겹침이 한 곳에서만 맞는다).
fn scroll_world() -> (FakeWorld, InkService, ink_domain::geometry::PhysPoint) {
    use ink_domain::geometry::{Monitor, MonitorLayout, PhysPoint};
    let world = FakeWorld::new();
    let bounds = PhysRect::new(0, 0, 96, 400);
    let original = PhysPoint { x: 4, y: 4 };
    {
        let mut screen = world.screen.0.lock().unwrap();
        screen.cursor = original;
        screen.layout = MonitorLayout::new(vec![Monitor { id: 0, bounds, work: bounds, scale: 1.0, primary: true }]);
        screen.frames = Some(vec![scroll_frame(0)]);
        screen.scrolled_frames.extend([vec![scroll_frame(32)], vec![scroll_frame(64)]]);
    }
    let app = service(&world);
    (world, app, original)
}

fn scroll_frame(start: u32) -> ink_app::Frame {
    ink_app::Frame {
        monitor_id: 0,
        width: 96,
        height: 400,
        bgra: std::sync::Arc::new(
            (start..start + 400u32)
                .flat_map(|y| {
                    (0..96u32).flat_map(move |x| {
                        let channels = (y.wrapping_mul(2_654_435_761).rotate_left(x % 16) ^ x.wrapping_mul(131)).to_le_bytes();
                        [channels[0], channels[1], channels[2], 255]
                    })
                })
                .collect(),
        ),
    }
}

/// 스크롤 영역을 고르고(4,4)–(91,395) 틱을 `n`번(500 ms 간격) 돌린다.
fn run_scroll(world: &FakeWorld, app: &mut InkService, ticks: u64) {
    use ink_app::CaptureInput;
    use ink_domain::geometry::PhysPoint;
    app.start_capture(CaptureKind::Scroll);
    let session = world.overlay.0.lock().unwrap().showing.unwrap().0;
    app.capture_input(CaptureInput::FinishCustom { session, points: vec![PhysPoint { x: 4, y: 4 }, PhysPoint { x: 91, y: 395 }] });
    let start = app.clock_ms();
    for step in 1..=ticks {
        app.tick_at(start + step * 500);
    }
}

fn last_island_text(world: &FakeWorld) -> String {
    world.notifier.0.lock().unwrap().islands.iter().rev().find(|e| e.kind != IslandKind::End).map(|e| e.text.clone()).unwrap_or_default()
}

#[test]
fn scrolling_stitches_frames_until_stable_and_restores_the_pointer() {
    use ink_app::CaptureToastSource;
    let (world, mut app, original) = scroll_world();
    run_scroll(&world, &mut app, 10);
    let notifier = world.notifier.0.lock().unwrap();
    let result = notifier.capture_toasts.iter().flatten().last().expect("스크롤 결과 카드");
    // 영역 88×392 + 두 번 32 px씩 내려간 만큼
    assert_eq!((result.source, result.width, result.height, result.can_draw), (CaptureToastSource::Scroll, 88, 456, false));
    drop(notifier);
    assert_eq!(world.screen.0.lock().unwrap().cursor, original, "커서를 원래 자리로");
    assert!(!world.is_registered("Escape") && !world.is_registered("Esc"), "임시 Esc를 돌려준다");
}

#[test]
fn 스크롤_중_esc는_임시로_빌린_칸으로_취소하고_흔적을_남기지_않는다() {
    let (world, mut app, original) = scroll_world();
    run_scroll(&world, &mut app, 1);
    assert!(world.is_registered("Escape") || world.is_registered("Esc"), "스크롤하는 동안만 Esc를 빌린다");
    assert_eq!(app.on_hotkey(ink_app::DELAY_CANCEL_SLOT), HotkeyOutcome::Captured);
    for step in 2..=8 {
        app.tick_at(app.clock_ms() + step * 500);
    }
    assert!(world.notifier.0.lock().unwrap().capture_toasts.iter().flatten().next().is_none(), "취소는 결과를 내지 않는다");
    assert!(!world.is_registered("Escape") && !world.is_registered("Esc"));
    assert_eq!(world.screen.0.lock().unwrap().cursor, original);
}

#[test]
fn 스크롤_대상_창을_준비하지_못하면_찍지_않고_알린다() {
    let (world, mut app, original) = scroll_world();
    world.screen.0.lock().unwrap().scroll_target_error = Some("scroll target is the shell".into());
    run_scroll(&world, &mut app, 6);
    assert!(world.notifier.0.lock().unwrap().capture_toasts.iter().flatten().next().is_none());
    assert_eq!(world.screen.0.lock().unwrap().scrolls, 0, "엉뚱한 창에 휠을 보내지 않는다");
    assert_eq!(last_island_text(&world), "스크롤할 창을 찾지 못했어요. 창 안의 내용을 골라 주세요.");
    assert_eq!(world.screen.0.lock().unwrap().cursor, original);
    assert!(!world.is_registered("Escape") && !world.is_registered("Esc"));
}

#[test]
fn 보조_키로_건너뛴_단계는_바닥_도달로_세지_않는다() {
    use ink_app::CaptureToastSource;
    let (world, mut app, _) = scroll_world();
    world.screen.0.lock().unwrap().scroll_skips = 3;
    run_scroll(&world, &mut app, 14);
    let notifier = world.notifier.0.lock().unwrap();
    let result = notifier.capture_toasts.iter().flatten().last().expect("스크롤 결과 카드");
    assert_eq!((result.source, result.height), (CaptureToastSource::Scroll, 456), "건너뛴 뒤에도 끝까지 이어 붙인다");
}

#[test]
fn 너무_작은_스크롤_영역과_자유형은_고르기를_이어_가며_알린다() {
    use ink_app::CaptureInput;
    use ink_domain::geometry::PhysPoint;
    let (world, mut app, _) = scroll_world();
    app.start_capture(CaptureKind::Scroll);
    let session = world.overlay.0.lock().unwrap().showing.unwrap().0;
    app.capture_input(CaptureInput::FinishCustom { session, points: vec![PhysPoint { x: 4, y: 4 }, PhysPoint { x: 91, y: 120 }] });
    assert_eq!(last_island_text(&world), "스크롤할 영역을 조금 더 크게 골라 주세요");
    assert!(matches!(app.mode(), Mode::Capture { .. }), "다시 고를 수 있다");

    app.start_capture(CaptureKind::Freehand);
    let session = world.overlay.0.lock().unwrap().showing.unwrap().0;
    // 한 줄로만 그은 경로(넓이 0)
    app.capture_input(CaptureInput::FinishCustom {
        session,
        points: vec![PhysPoint { x: 10, y: 10 }, PhysPoint { x: 40, y: 40 }, PhysPoint { x: 70, y: 70 }],
    });
    assert_eq!(last_island_text(&world), "모양을 조금 더 크게 그려 주세요");
    assert!(matches!(app.mode(), Mode::Capture { kind: CaptureKind::Freehand, .. }));
    assert!(world.notifier.0.lock().unwrap().capture_toasts.iter().flatten().next().is_none());
}

#[test]
fn 반복할_캡처가_없으면_저장된_직전_범위로_찍는다() {
    use ink_app::CaptureToastSource;
    let world = FakeWorld::new();
    let mut app = service(&world);
    app.start_capture(CaptureKind::Freehand);
    let session = world.overlay.0.lock().unwrap().showing.unwrap().0;
    app.capture_input(ink_app::CaptureInput::FinishCustom {
        session,
        points: vec![
            ink_domain::geometry::PhysPoint { x: 100, y: 100 },
            ink_domain::geometry::PhysPoint { x: 160, y: 100 },
            ink_domain::geometry::PhysPoint { x: 100, y: 150 },
        ],
    });
    // 자유형의 바깥 사각형은 직전 범위로 남지 않는다
    app.start_quick("last");
    assert_eq!(last_island_text(&world), "이전 범위가 없어요");

    // 새로 띄운 서비스(이번 실행 기록 없음) — 저장된 직전 범위가 있으면 그것으로
    let world = FakeWorld::new();
    let mut app = service(&world);
    app.start_quick("desktop");
    drop(app);
    let bounds = world.screen.0.lock().unwrap().layout.virtual_bounds();
    let mut fresh = service(&world);
    fresh.start_quick("repeat");
    let last = world.notifier.0.lock().unwrap().capture_toasts.iter().flatten().last().unwrap().clone();
    assert_eq!((last.source, last.width, last.height), (CaptureToastSource::LastRange, bounds.w as u32, bounds.h as u32));
}

fn start_scroll_only(world: &FakeWorld, app: &mut InkService) {
    use ink_app::CaptureInput;
    use ink_domain::geometry::PhysPoint;
    app.start_capture(CaptureKind::Scroll);
    let session = world.overlay.0.lock().unwrap().showing.unwrap().0;
    app.capture_input(CaptureInput::FinishCustom { session, points: vec![PhysPoint { x: 4, y: 4 }, PhysPoint { x: 91, y: 395 }] });
}

fn end_islands_count(world: &FakeWorld) -> usize {
    world.notifier.0.lock().unwrap().islands.iter().filter(|e| e.kind == IslandKind::End).count()
}

fn esc_registered(world: &FakeWorld) -> bool {
    world.is_registered("Escape") || world.is_registered("Esc")
}

#[test]
fn 스크롤_모든_출구에서_esc_해제_커서_복원_및_세션_종료가_정확히_한_번_일어난다() {
    use ink_app::CaptureToastSource;
    use ink_domain::geometry::PhysPoint;

    // 1) armed 전 커서 이동 후 2초 경과: 사용자 커서 보존, 결과 없음, End 1회, Esc 해제
    {
        let (world, mut app, _) = scroll_world();
        start_scroll_only(&world, &mut app);
        let base = app.clock_ms();
        let moved = PhysPoint { x: 20, y: 20 };
        world.screen.0.lock().unwrap().cursor = moved;
        let ends_before = end_islands_count(&world);
        app.tick_at(base + 500);
        app.tick_at(base + 2600);
        assert_eq!(end_islands_count(&world) - ends_before, 1);
        assert!(!esc_registered(&world));
        assert_eq!(world.screen.0.lock().unwrap().cursor, moved, "사용자가 옮긴 커서는 덮어쓰지 않는다");
        assert!(world.notifier.0.lock().unwrap().capture_toasts.iter().flatten().next().is_none());
        assert_eq!(last_island_text(&world), "스크롤되지 않았어요. 세로로 스크롤되는 내용을 골라 주세요.");
    }

    // 2) 준비 권한 실패(NO_ACCESSIBILITY_PERMISSION): 권한 안내 섬 + 커서 복원 + Esc 해제
    {
        let (world, mut app, original) = scroll_world();
        world.screen.0.lock().unwrap().scroll_target_error = Some(format!("{}: ax needed", ink_app::NO_ACCESSIBILITY_PERMISSION));
        start_scroll_only(&world, &mut app);
        let base = app.clock_ms();
        let ends_before = end_islands_count(&world);
        app.tick_at(base + 500);
        assert_eq!(end_islands_count(&world) - ends_before, 1);
        assert!(!esc_registered(&world));
        assert_eq!(world.screen.0.lock().unwrap().cursor, original);
        assert_eq!(last_island_text(&world), "스크롤 캡처에는 손쉬운 사용 권한이 필요해요");
    }

    // 3) 첫 프레임 캡처 실패: 부분 없음 → scrollNoMovement + 커서 복원 + Esc 해제
    {
        let (world, mut app, original) = scroll_world();
        start_scroll_only(&world, &mut app);
        let base = app.clock_ms();
        let ends_before = end_islands_count(&world);
        app.tick_at(base + 500); // prepare
        world.screen.0.lock().unwrap().capture_fails = true;
        app.tick_at(base + 1000);
        assert_eq!(end_islands_count(&world) - ends_before, 1);
        assert!(!esc_registered(&world));
        assert_eq!(world.screen.0.lock().unwrap().cursor, original);
        assert_eq!(last_island_text(&world), "스크롤되지 않았어요. 세로로 스크롤되는 내용을 골라 주세요.");
    }

    // 4) 보조 키 건너뜀 상한(MAX_SCROLL_SKIPS) 도달 → 이동 없으면 scrollNoMovement, 있으면 결과
    {
        let (world, mut app, original) = scroll_world();
        world.screen.0.lock().unwrap().scroll_skips = 20;
        start_scroll_only(&world, &mut app);
        let base = app.clock_ms();
        let ends_before = end_islands_count(&world);
        for step in 1..=14 {
            app.tick_at(base + step * 500);
        }
        assert_eq!(end_islands_count(&world) - ends_before, 1);
        assert!(!esc_registered(&world));
        assert_eq!(world.screen.0.lock().unwrap().cursor, original);
        assert_eq!(last_island_text(&world), "스크롤되지 않았어요. 세로로 스크롤되는 내용을 골라 주세요.");
    }

    // 5) 겹침 없음(NoMatch): 한 칸 이어 붙인 뒤 전혀 다른 프레임 → 부분 결과 + scrollPartial
    {
        let (world, mut app, original) = scroll_world();
        let unrelated = ink_app::Frame {
            monitor_id: 0,
            width: 96,
            height: 400,
            bgra: std::sync::Arc::new(vec![123; 96 * 400 * 4]),
        };
        world.screen.0.lock().unwrap().scrolled_frames.push_back(vec![unrelated]);
        start_scroll_only(&world, &mut app);
        let base = app.clock_ms();
        let ends_before = end_islands_count(&world);
        for step in 1..=8 {
            app.tick_at(base + step * 500);
        }
        assert_eq!(end_islands_count(&world) - ends_before, 1);
        assert!(!esc_registered(&world));
        assert_eq!(world.screen.0.lock().unwrap().cursor, original);
        assert_eq!(last_island_text(&world), "이어 붙인 부분까지 캡처했어요");
        let toast = world.notifier.0.lock().unwrap().capture_toasts.iter().flatten().last().unwrap().clone();
        assert_eq!((toast.source, toast.height), (CaptureToastSource::Scroll, 456));
    }

    // 6) 전경 창이 중간에 바뀌어도 멈추지 않는다(맥 실기 2026-12-02: 오버레이가 닫힌 뒤 앞쪽 창 값이 늦게 바뀌어
    //    한 단계 뒤 멈추던 회귀). 끝까지 이어 붙여 바닥 도달로 정상 결과, 부분 안내 없음.
    {
        let (world, mut app, original) = scroll_world();
        world.probe.0.lock().unwrap().foreground = Some(1);
        start_scroll_only(&world, &mut app);
        let base = app.clock_ms();
        app.tick_at(base + 500);  // prepare (foreground = 1)
        app.tick_at(base + 1000); // 1st capture(0) + scroll_down(1)
        world.probe.0.lock().unwrap().foreground = Some(2);
        for step in 3..=12 {
            app.tick_at(base + step * 500);
        }
        let toast = world.notifier.0.lock().unwrap().capture_toasts.iter().flatten().last().cloned().expect("스크롤 결과 카드");
        assert_eq!((toast.source, toast.height), (CaptureToastSource::Scroll, 456), "전경이 바뀌어도 끝까지 이어 붙인다");
        assert_ne!(last_island_text(&world), "이어 붙인 부분까지 캡처했어요");
        assert!(!esc_registered(&world));
        assert_eq!(world.screen.0.lock().unwrap().cursor, original);
    }

    // 7) 완료 단축키 / 섬 [완료] → 정상 결과(scrollPartial 없음), 1회 End, Esc 해제, 커서 복원
    {
        let (world, mut app, original) = scroll_world();
        assert!(app.set_shortcut("scroll", "Ctrl+Shift+F7").ok);
        start_scroll_only(&world, &mut app);
        let base = app.clock_ms();
        let ends_before = end_islands_count(&world);
        app.tick_at(base + 500);  // prepare
        app.tick_at(base + 1000); // frame 0 + scroll 1
        app.tick_at(base + 1500); // frame 32 + scroll 2
        assert_eq!(app.on_hotkey("scroll"), HotkeyOutcome::Captured);
        assert_eq!(end_islands_count(&world) - ends_before, 1);
        assert!(!esc_registered(&world));
        assert_eq!(world.screen.0.lock().unwrap().cursor, original);
        assert!(world.notifier.0.lock().unwrap().capture_toasts.iter().flatten().last().is_some());
        assert_ne!(last_island_text(&world), "이어 붙인 부분까지 캡처했어요");
    }

    // 8) 섬 [취소] / 다른 모드 진입 / 잠금 / DisplayChange / 보안 화면 / scroll_down 권한 오류 / Drop
    {
        // 다른 모드 진입
        let (world, mut app, original) = scroll_world();
        start_scroll_only(&world, &mut app);
        let ends_before = end_islands_count(&world);
        app.on_hotkey("region");
        assert_eq!(end_islands_count(&world) - ends_before, 1);
        assert!(!esc_registered(&world));
        assert_eq!(world.screen.0.lock().unwrap().cursor, original);
        app.end_capture();

        // 잠금
        let (world, mut app, original) = scroll_world();
        start_scroll_only(&world, &mut app);
        let ends_before = end_islands_count(&world);
        app.on_system_event(SystemEvent::Lock);
        assert_eq!(end_islands_count(&world) - ends_before, 1);
        assert!(!esc_registered(&world));
        assert_eq!(world.screen.0.lock().unwrap().cursor, original);

        // DisplayChange (이동 후)
        let (world, mut app, original) = scroll_world();
        start_scroll_only(&world, &mut app);
        let base = app.clock_ms();
        let ends_before = end_islands_count(&world);
        app.tick_at(base + 500);
        app.tick_at(base + 1000);
        app.tick_at(base + 1500);
        app.on_system_event(SystemEvent::DisplayChange);
        assert_eq!(end_islands_count(&world) - ends_before, 1);
        assert!(!esc_registered(&world));
        assert_eq!(world.screen.0.lock().unwrap().cursor, original);
        assert_eq!(last_island_text(&world), "이어 붙인 부분까지 캡처했어요");

        // 틱 중 보안 화면 진입
        let (world, mut app, original) = scroll_world();
        start_scroll_only(&world, &mut app);
        let base = app.clock_ms();
        let ends_before = end_islands_count(&world);
        app.tick_at(base + 500);
        app.tick_at(base + 1000);
        app.tick_at(base + 1500);
        world.probe.0.lock().unwrap().secure_desktop = true;
        app.tick_at(base + 2000);
        assert_eq!(end_islands_count(&world) - ends_before, 1);
        assert!(!esc_registered(&world));
        assert_eq!(world.screen.0.lock().unwrap().cursor, original);
        assert_eq!(last_island_text(&world), "이어 붙인 부분까지 캡처했어요");

        // scroll_down 권한 오류(이동 전)
        let (world, mut app, original) = scroll_world();
        world.screen.0.lock().unwrap().scroll_down_error = Some(format!("{}: ax lost", ink_app::NO_ACCESSIBILITY_PERMISSION));
        start_scroll_only(&world, &mut app);
        let base = app.clock_ms();
        let ends_before = end_islands_count(&world);
        app.tick_at(base + 500);
        app.tick_at(base + 1000);
        assert_eq!(end_islands_count(&world) - ends_before, 1);
        assert!(!esc_registered(&world));
        assert_eq!(world.screen.0.lock().unwrap().cursor, original);
        assert_eq!(last_island_text(&world), "스크롤 캡처에는 손쉬운 사용 권한이 필요해요");

        // 서비스 Drop
        let (world, mut app, original) = scroll_world();
        start_scroll_only(&world, &mut app);
        let ends_before = end_islands_count(&world);
        assert!(esc_registered(&world));
        drop(app);
        assert_eq!(end_islands_count(&world) - ends_before, 1);
        assert!(!esc_registered(&world));
        assert_eq!(world.screen.0.lock().unwrap().cursor, original);
    }
}

#[test]
fn 스크롤_중_언어_변경과_단축키_변경이_섬_문구와_임시_esc를_갱신한다() {
    let (world, mut app, _) = scroll_world();
    assert!(app.set_shortcut("scroll", "Ctrl+Shift+F7").ok);
    start_scroll_only(&world, &mut app);

    let first_scroll_island = world.last_island().unwrap();
    assert_eq!(first_scroll_island.text, "스크롤 캡처 중");
    assert_eq!(first_scroll_island.button.as_ref().unwrap().label, "완료");
    assert_eq!(first_scroll_island.button_key.as_deref(), Some("Ctrl+Shift+F7"));
    assert_eq!(first_scroll_island.secondary_button_key.as_deref(), Some("Esc"));

    // 언어 영문 변경 → 모드 섬이 즉시 영어로 재전송
    assert!(app.update_setting("general.lang", &json!("en")).ok);
    let en_island = world.last_island().unwrap();
    assert_eq!(en_island.text, "Capturing scrolling content");
    assert_eq!(en_island.button.as_ref().unwrap().label, "Finish");
    assert_eq!(en_island.secondary_button.as_ref().unwrap().label, "Cancel");

    // 단축키 변경(scroll 비우기) → 완료 버튼 키캡 제거, c-cancel이 이미 점유/겹치는 키면 임시 Esc 미등록 및 취소 키캡/힌트 제거
    assert!(app.set_shortcut("scroll", "").ok);
    let mode_after_clear = world
        .notifier
        .0
        .lock()
        .unwrap()
        .islands
        .iter()
        .rev()
        .find(|e| e.kind == IslandKind::Mode)
        .unwrap()
        .clone();
    assert_eq!(mode_after_clear.button_key, None);

    world.hotkeys.0.lock().unwrap().taken.insert("Control+Shift+F8".into());
    assert!(app.set_shortcut("c-cancel", "Ctrl+Shift+F8").ok);
    assert!(!esc_registered(&world), "기존 Esc가 해제되어야 한다");
    assert!(!world.is_registered("Control+Shift+F8"));
    let mode_conflict = world
        .notifier
        .0
        .lock()
        .unwrap()
        .islands
        .iter()
        .rev()
        .find(|e| e.kind == IslandKind::Mode)
        .unwrap()
        .clone();
    assert_eq!(mode_conflict.secondary_button_key, None);
    assert!(mode_conflict.hints.is_empty());

    // c-cancel을 다시 Esc로 복원하면 임시 Esc가 다시 잡히고 취소 키캡·힌트가 살아난다
    assert!(app.set_shortcut("c-cancel", "Esc").ok);
    assert!(esc_registered(&world));

    // 녹화 위에서 스크롤 중일 때 언어 변경해도 녹화 섬이 아니라 스크롤 섬이 유지된다
    app.cancel_scroll_capture();
    assert!(app.update_setting("general.lang", &json!("ko")).ok);
    world.install_recorder(&mut app);
    let lay = world.screen.0.lock().unwrap().layout.clone();
    app.start_recording(
        ink_domain::recording::RecTarget::Monitor {
            monitor_id: 0,
            rect: PhysRect::new(0, 0, 96, 400),
        },
        &lay,
    );
    start_scroll_only(&world, &mut app);
    assert!(app.update_setting("general.lang", &json!("en")).ok);
    let during_rec = world.last_island().unwrap();
    assert_eq!(during_rec.variant.as_deref(), Some("scroll"));
    assert_eq!(during_rec.text, "Capturing scrolling content");
}

#[test]
fn 모든_캡처_경로에서_repeat가_정확히_기록된다() {
    use ink_app::{CaptureInput, CaptureToastSource};
    use ink_domain::geometry::PhysPoint;
    use ink_domain::output::{ImageFormat, SaveImageOverride};

    let world = FakeWorld::new();
    let mut app = service(&world);
    let last_toast = || world.notifier.0.lock().unwrap().capture_toasts.iter().flatten().last().unwrap().clone();

    // 1) F1 드래그 + Enter(Copy)
    app.on_hotkey("region");
    app.capture_input(CaptureInput::Down { x: 10, y: 10, button: 0 });
    app.capture_input(CaptureInput::Move { x: 110, y: 90 });
    app.capture_input(CaptureInput::Up { x: 110, y: 90, button: 0 });
    app.capture_input(CaptureInput::Key { key: "Enter".into(), code: "Enter".into(), ctrl: false, shift: false, alt: false, meta: false });
    let t1 = last_toast();
    assert_eq!((t1.source, t1.width, t1.height), (CaptureToastSource::Region, 100, 80));
    app.repeat_capture(None);
    assert_eq!((last_toast().width, last_toast().height), (100, 80));

    // 2) F1 드래그 + SaveWith
    app.on_hotkey("region");
    app.capture_input(CaptureInput::Down { x: 20, y: 20, button: 0 });
    app.capture_input(CaptureInput::Move { x: 140, y: 110 });
    app.capture_input(CaptureInput::Up { x: 140, y: 110, button: 0 });
    app.capture_input(CaptureInput::SaveWith {
        opts: SaveImageOverride { format: Some(ImageFormat::Jpg), quality: None, scale_mode: None },
    });
    assert_eq!((last_toast().width, last_toast().height), (120, 90));
    app.repeat_capture(None);
    assert_eq!((last_toast().width, last_toast().height), (120, 90));

    // 3) F1 핀으로 확정(pin_rect)
    app.on_hotkey("region");
    app.capture_input(CaptureInput::Down { x: 30, y: 30, button: 0 });
    app.capture_input(CaptureInput::Move { x: 180, y: 130 });
    app.capture_input(CaptureInput::Up { x: 180, y: 130, button: 0 });
    app.capture_input(CaptureInput::Command { name: "pin".into() });
    let count_before = world.notifier.0.lock().unwrap().capture_toasts.len();
    app.repeat_capture(None);
    assert!(world.notifier.0.lock().unwrap().capture_toasts.len() > count_before);
    assert_eq!((last_toast().source, last_toast().width, last_toast().height), (CaptureToastSource::Region, 150, 100));

    // 4) 지연 캡처(Alt+F1) → F1 확정
    app.start_quick("delay");
    let due = app.clock_ms() + 4_000;
    app.tick_at(due);
    assert!(matches!(app.mode(), Mode::Capture { kind: CaptureKind::Region, .. }));
    app.capture_input(CaptureInput::Down { x: 40, y: 40, button: 0 });
    app.capture_input(CaptureInput::Move { x: 240, y: 180 });
    app.capture_input(CaptureInput::Up { x: 240, y: 180, button: 0 });
    app.capture_input(CaptureInput::Dblclick { x: 100, y: 100 });
    assert_eq!((last_toast().width, last_toast().height), (200, 140));
    app.repeat_capture(None);
    assert_eq!((last_toast().width, last_toast().height), (200, 140));

    // 5) F2 창 고르기(WGC 미지원 → 스냅숏 대체 자르기)
    {
        let mut scr = world.screen.0.lock().unwrap();
        scr.frames = Some(vec![ink_app::Frame {
            monitor_id: 0,
            width: 1920,
            height: 1080,
            bgra: std::sync::Arc::new(vec![77; 1920 * 1080 * 4]),
        }]);
        scr.window_shots.clear();
    }
    app.start_capture(CaptureKind::Window);
    app.capture_input(CaptureInput::Down { x: 200, y: 200, button: 0 });
    app.capture_input(CaptureInput::Up { x: 200, y: 200, button: 0 });
    assert_eq!((last_toast().source, last_toast().width, last_toast().height), (CaptureToastSource::WindowPick, 1200, 800));
    app.repeat_capture(None);
    assert_eq!((last_toast().source, last_toast().width, last_toast().height), (CaptureToastSource::WindowPick, 1200, 800));

    // 6) Shift+F2 활성 창 + 스크롤 + 고정 영역
    world.probe.0.lock().unwrap().foreground = Some(1);
    app.capture_active_window_with(None, true);
    assert_eq!(last_toast().source, CaptureToastSource::ActiveWindow);
    app.repeat_capture(None);
    assert_eq!(last_toast().source, CaptureToastSource::ActiveWindow);

    app.start_capture(CaptureKind::Fixed);
    let session = world.overlay.0.lock().unwrap().showing.unwrap().0;
    app.capture_input(CaptureInput::FinishCustom { session, points: vec![PhysPoint { x: 150, y: 150 }] });
    assert_eq!(last_toast().source, CaptureToastSource::Fixed);
    app.repeat_capture(None);
    assert_eq!(last_toast().source, CaptureToastSource::Fixed);
}

#[test]
fn 스크롤_예상_이동량_힌트가_주기_문서의_오접합을_막고_이어_붙인다() {
    use ink_app::{CaptureInput, CaptureToastSource};
    use ink_domain::geometry::{Monitor, MonitorLayout, PhysPoint, PhysRect};

    // 400×520 뷰포트, 28px 주기 줄 반복 + 왼쪽 줄 번호만 다른 문서(실제 이동 144px)
    let (w, view_h, total_h, pitch) = (400u32, 520u32, 900u32, 28u32);
    let mut doc = vec![248u8; (w * total_h * 4) as usize];
    for i in (3..doc.len()).step_by(4) {
        doc[i] = 255;
    }
    for line in 0..total_h / pitch {
        let y0 = line * pitch + 5;
        if y0 + 16 >= total_h {
            break;
        }
        for x in 12..w - 40 {
            let is_num = x < 40;
            if !is_num && x < 48 {
                continue;
            }
            let hv = (line.wrapping_add(100).wrapping_mul(2_654_435_761) ^ (x / 2).wrapping_mul(2_246_822_519)) & 0xFF;
            let on = if is_num { hv < 105 } else { (x / 6) % 2 == 0 };
            if on {
                let shade = (28 + (hv % 40)) as u8;
                for dy in 0..16 {
                    let idx = (((y0 + dy) * w + x) * 4) as usize;
                    doc[idx] = shade;
                    doc[idx + 1] = shade;
                    doc[idx + 2] = shade;
                }
            }
        }
    }
    let slice_frame = |y0: u32| -> ink_app::Frame {
        let stride = w as usize * 4;
        ink_app::Frame {
            monitor_id: 0,
            width: w,
            height: view_h,
            bgra: std::sync::Arc::new(doc[y0 as usize * stride..(y0 + view_h) as usize * stride].to_vec()),
        }
    };

    let make_periodic_world = |hint: Option<u32>| {
        let world = FakeWorld::new();
        {
            let mut scr = world.screen.0.lock().unwrap();
            scr.layout = MonitorLayout::new(vec![Monitor {
                id: 0,
                bounds: PhysRect::new(0, 0, w as i32, view_h as i32),
                work: PhysRect::new(0, 0, w as i32, view_h as i32),
                scale: 2.0,
                primary: true,
            }]);
            scr.cursor = PhysPoint { x: 200, y: 260 };
            scr.scroll_step_px = hint;
            scr.frames = Some(vec![slice_frame(0)]);
            scr.scrolled_frames = vec![vec![slice_frame(144)], vec![slice_frame(288)], vec![slice_frame(288)]].into();
        }
        let app = service(&world);
        (world, app)
    };

    // 1) 힌트가 없으면 주기 문서가 모호해 첫 이동에서 NoMatch로 멈춤
    {
        let (world, mut app) = make_periodic_world(None);
        app.start_capture(CaptureKind::Scroll);
        let session = world.overlay.0.lock().unwrap().showing.unwrap().0;
        app.capture_input(CaptureInput::FinishCustom {
            session,
            points: vec![PhysPoint { x: 0, y: 0 }, PhysPoint { x: (w - 1) as i32, y: (view_h - 1) as i32 }],
        });
        let base = app.clock_ms();
        for step in 1..=6 {
            app.tick_at(base + step * 500);
        }
        assert!(world.notifier.0.lock().unwrap().capture_toasts.iter().flatten().next().is_none());
    }

    // 2) scroll_step_px = Some(144) 힌트가 전달되면 두 번(288px) 정확히 이어 붙여 520 + 288 = 808px 완료
    {
        let (world, mut app) = make_periodic_world(Some(144));
        app.start_capture(CaptureKind::Scroll);
        let session = world.overlay.0.lock().unwrap().showing.unwrap().0;
        app.capture_input(CaptureInput::FinishCustom {
            session,
            points: vec![PhysPoint { x: 0, y: 0 }, PhysPoint { x: (w - 1) as i32, y: (view_h - 1) as i32 }],
        });
        let base = app.clock_ms();
        for step in 1..=10 {
            app.tick_at(base + step * 500);
        }
        let toast = world.notifier.0.lock().unwrap().capture_toasts.iter().flatten().last().expect("스크롤 결과 카드").clone();
        assert_eq!((toast.source, toast.width, toast.height), (CaptureToastSource::Scroll, w, view_h + 288));
        assert_ne!(last_island_text(&world), "이어 붙인 부분까지 캡처했어요");
    }
}

#[test]
fn 다중_모니터_자유형은_가상_화면을_쓰고_고정_영역은_틈을_보정한다() {
    use ink_domain::geometry::PhysPoint;
    let w = FakeWorld::new();
    let mut s = service(&w);
    s.start_capture(CaptureKind::Freehand);
    let session = s.snapshot().unwrap().id;
    s.capture_input(ink_app::CaptureInput::FinishCustom {
        session, points: vec![PhysPoint { x: 1900, y: 30 }, PhysPoint { x: 1940, y: 30 }, PhysPoint { x: 1900, y: 60 }],
    });
    assert_eq!(w.last_capture_toast().unwrap().width, 41);
    s.start_capture(CaptureKind::Fixed);
    w.screen.0.lock().unwrap().cursor = PhysPoint { x: -1, y: 50 };
    s.capture_input(ink_app::CaptureInput::FinishCustom { session: s.snapshot().unwrap().id, points: vec![] });
    assert_eq!(w.last_capture_toast().unwrap().source, ink_app::CaptureToastSource::Fixed);
}

#[test]
fn 지연_캡처는_유휴_티커를_깨우고_취소하면_다시_재운다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    assert_eq!(s.next_tick_delay(), None);
    s.start_quick("delay");
    assert!(s.next_tick_delay().is_some_and(|d| d <= Duration::from_millis(250)));
    s.on_hotkey(ink_app::DELAY_CANCEL_SLOT);
    assert_eq!(s.next_tick_delay(), None);
}

#[test]
fn 스크롤_부분_결과의_복사_실패_안내를_유지한다() {
    let (w, mut s, _) = scroll_world();
    w.desk.0.lock().unwrap().clipboard_locked = true;
    w.screen.0.lock().unwrap().scrolled_frames.push_back(vec![ink_app::Frame {
        monitor_id: 0, width: 96, height: 400, bgra: std::sync::Arc::new(vec![123; 96 * 400 * 4]),
    }]);
    run_scroll(&w, &mut s, 8);
    assert_eq!(last_island_text(&w), "복사하지 못했어요");
}

#[test]
fn 캡처와_취소_30회_뒤에_오버레이와_틱이_남지_않는다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    for _ in 0..30 {
        s.on_hotkey("region");
        s.capture_input(ink_app::CaptureInput::Key {
            key: "Escape".into(), code: "Escape".into(), ctrl: false, shift: false, alt: false, meta: false,
        });
        assert_eq!(s.mode(), Mode::Idle);
    }
    assert!(s.snapshot().is_none());
    assert!(w.overlay.0.lock().unwrap().showing.is_none());
    assert_eq!(s.next_tick_delay(), None);
}

/// 각 창이 마지막으로 아는 번호를 제안하고 해당 누름의 번호로 이동·해제한다.
fn window_gesture(app: &mut InkService, local: &mut u64, from: (i32, i32), to: (i32, i32)) {
    use ink_app::{capture::MoveSample, CaptureInput};
    *local += 1;
    let down = CaptureInput::GestureDown {
        x: from.0, y: from.1, button: 0, alt: Some(true), shift: None, seq: None, gesture_id: Some(*local),
    };
    *local = app.capture_input_ack(down).expect("처리한 왼쪽 누름의 번호");
    if from != to {
        app.capture_input(CaptureInput::MoveBatch {
            session: None, gesture_id: Some(*local),
            samples: vec![MoveSample { x: to.0, y: to.1, alt: Some(true), shift: None, seq: None }],
        });
    }
    app.capture_input(CaptureInput::GestureUp {
        x: to.0, y: to.1, button: 0, alt: Some(true), shift: None, seq: None, gesture_id: Some(*local), tail_moves: vec![],
    });
}

#[test]
fn 두_모니터_확정뒤_안클릭_다른모니터_끌기와_바깥_클릭이_반영된다() {
    use ink_app::CaptureInput;
    use ink_domain::selection::Phase;
    let world = FakeWorld::new();
    let mut app = service(&world);
    for drag in [true, false] {
        app.start_capture(CaptureKind::Region);
        let mut first = 0;
        window_gesture(&mut app, &mut first, (400, 300), (800, 600));
        let view = || world.notifier.0.lock().unwrap().captures.last().unwrap().clone();
        let original = PhysRect::new(400, 300, 400, 300);
        assert_eq!(view().selection.rect, Some(original));
        let mut second = view().gesture_seq.unwrap();
        window_gesture(&mut app, &mut first, (600, 450), (600, 450));
        let end = if drag { (2300, 550) } else { (2000, 450) };
        window_gesture(&mut app, &mut second, (2000, 450), end);
        app.capture_input(CaptureInput::Move { x: 2520, y: 650 });
        let expected = if drag { PhysRect::new(2000, 450, 300, 100) } else { PhysRect::new(400, 300, 1601, 300) };
        assert_eq!((view().selection.phase, view().selection.rect), (Phase::Confirmed, Some(expected)));
        if !drag {
            app.capture_input(CaptureInput::Key { key: "z".into(), code: "KeyZ".into(), ctrl: true, shift: false, alt: false, meta: false });
            assert_eq!(view().selection.rect, Some(original));
        }
        app.capture_input(CaptureInput::Command { name: "cancel".into() });
    }
}

#[test]
fn 영역_바깥_더블클릭은_원래_크기의_이미지를_복사한다() {
    use ink_app::CaptureInput;
    let world = FakeWorld::new();
    let mut app = service(&world);
    app.start_capture(CaptureKind::Region);
    let mut seq = 0;
    window_gesture(&mut app, &mut seq, (400, 300), (800, 600));
    for _ in 0..2 {
        window_gesture(&mut app, &mut seq, (950, 450), (950, 450));
    }
    app.capture_input(CaptureInput::Dblclick { x: 950, y: 450 });
    assert_eq!(world.desk.0.lock().unwrap().images, vec![(400, 300)]);
}

#[test]
fn 창을_건너_앞지른_누름과_역순_놓기를_모두_처리한_범위로_복사한다() {
    use ink_app::{capture::CaptureInputOrder, CaptureInput};
    use ink_domain::selection::Phase;
    let world = FakeWorld::new();
    let mut app = service(&world);
    app.start_capture(CaptureKind::Region);
    let session = app.snapshot().unwrap().id;
    window_gesture(&mut app, &mut 0, (400, 300), (800, 600));

    let (first, second) = (1_u64 << 32, 2_u64 << 32);
    let (tx, rx) = std::sync::mpsc::channel();
    let mut send = |monitor_id, serial, press_id, kind, x| {
        let tx = tx.clone();
        let input = serde_json::from_value(json!({
            "type": kind, "button": 0, "x": x, "y": 450, "seq": serial, "gestureId": 1,
        })).unwrap();
        app.capture_ordered_input(CaptureInputOrder { session, monitor_id, serial, press_id: Some(press_id) }, 0, input, |_, input| input, move |ack| {
            tx.send((monitor_id, serial, ack)).unwrap();
        });
    };
    send(0, 1, first, "gestureDown", 150);
    send(1, 2, second, "gestureUp", 2200);
    send(1, 1, second, "gestureDown", 2200);
    assert_eq!(rx.try_iter().collect::<Vec<_>>(), vec![(0, 1, Some(2))]);
    send(0, 2, first, "gestureUp", 150);
    assert_eq!(rx.try_iter().collect::<Vec<_>>(), vec![(0, 2, None), (1, 1, Some(3)), (1, 2, None)]);
    let views = world.notifier.0.lock().unwrap().captures.clone();
    let confirmed = |id| views.iter().find(|v| v.gesture_id == Some(id) && v.selection.phase == Phase::Confirmed).unwrap().selection.rect;
    assert_eq!(confirmed(first), Some(PhysRect::new(150, 300, 650, 300)));
    assert_eq!(confirmed(second), Some(PhysRect::new(150, 300, 2051, 300)));
    app.capture_input(CaptureInput::Move { x: 2450, y: 650 });
    assert_eq!(world.notifier.0.lock().unwrap().captures.last().unwrap().selection.phase, Phase::Confirmed);
    app.capture_input(CaptureInput::Command { name: "copy".into() });
    assert_eq!(world.desk.0.lock().unwrap().images, vec![(2051, 300)]);
}

#[test]
fn 캡처_보류_중에도_escape와_취소는_즉시_처리하고_대기자를_깨운다() {
    for cancel in [json!({"type": "key", "code": "Escape", "key": "Escape"}), json!({"type": "command", "name": "cancel"})] {
        let world = FakeWorld::new();
        let mut app = service(&world);
        app.start_capture(CaptureKind::Region);
        let session = app.snapshot().unwrap().id;
        let (tx, rx) = std::sync::mpsc::channel();
        for (monitor_id, serial, press_id, value) in [
            (0, 1, Some(10), json!({"type": "gestureDown", "button": 0, "x": 10, "y": 10})),
            (1, 1, None, json!({"type": "move", "x": 2100, "y": 10})),
            (1, 3, None, cancel),
        ] {
            let tx = tx.clone();
            let order = ink_app::capture::CaptureInputOrder { session, monitor_id, serial, press_id };
            let input = serde_json::from_value(value).unwrap();
            app.capture_ordered_input(order, 0, input, |_, input| input, move |_| tx.send(serial).unwrap());
        }
        assert!(app.snapshot().is_none(), "다른 창의 취소는 유예 없이 처리");
        assert_eq!(rx.try_iter().count(), 3, "보류한 입력도 응답");
    }
}

#[test]
fn 놓기_유실과_누락_순번은_타이머나_창_해제로_복구한다() {
    use ink_app::capture::CaptureInputOrder;
    use ink_domain::selection::Phase;
    for window_lost in [false, true] {
        let world = FakeWorld::new();
        let mut app = service(&world);
        app.start_capture(CaptureKind::Region);
        let session = app.snapshot().unwrap().id;
        let (tx, rx) = std::sync::mpsc::channel();
        let order = |monitor_id, serial, press_id| CaptureInputOrder { session, monitor_id, serial, press_id: Some(press_id) };
        let send = |app: &mut InkService, order: CaptureInputOrder, input| {
            let tx = tx.clone();
            app.capture_ordered_input(order, 10, serde_json::from_value(input).unwrap(), |_, input| input, move |ack| {
                tx.send((order.monitor_id, order.serial, ack)).unwrap();
            });
        };
        let down = |x| json!({"type":"gestureDown","button":0,"x":x,"y":100,"alt":true});
        send(&mut app, order(0, 1, 10), down(20));
        send(&mut app, order(1, 1, 11), down(2100));
        send(&mut app, order(1, 3, 11), json!({"type":"gestureUp","button":0,"x":2200,"y":200,"alt":true,
            "tailMoves":[{"x":2200,"y":200,"alt":true}]}));
        assert_eq!(rx.try_iter().collect::<Vec<_>>(), [(0, 1, Some(1))]);
        assert_eq!(app.take_capture_input_timer(10), Some(Duration::from_millis(200)));
        assert_eq!(app.take_capture_input_timer(11), None, "타이머는 한 개");
        if window_lost {
            app.release_capture_window(order(0, 1, 10), 20);
            assert_eq!(rx.try_recv().unwrap(), (1, 1, Some(2)), "창 해제 즉시 다음 누름 처리");
        }
        assert_eq!(app.poll_capture_input_timer(session, 209), Some(Duration::from_millis(1)));
        assert!(rx.try_recv().is_err());
        assert_eq!(app.poll_capture_input_timer(session, 210), None);
        if !window_lost { assert_eq!(rx.try_recv().unwrap(), (1, 1, Some(2))); }
        assert_eq!(rx.try_recv().unwrap(), (1, 3, None));
        let late = json!({"type":"gestureUp","button":0,"x":20,"y":100});
        send(&mut app, order(0, 2, 10), late);
        send(&mut app, order(1, 2, 11), down(50));
        let log = world.notifier.0.lock().unwrap();
        assert!(log.captures.iter().any(|v| v.gesture_id == Some(10) && v.seq.is_none() && v.target_monitors.is_none()),
            "원래 누름을 끝냈음을 입력 번호 없는 권위 화면으로 알린다");
        let view = log.captures.last().unwrap();
        assert_eq!(view.selection.phase, Phase::Confirmed);
        assert_eq!(view.selection.rect, Some(PhysRect::new(2100, 100, 100, 100)));
    }
}

#[test]
fn 보류_입력_폭주에도_응답_대기가_상한을_넘지_않는다() {
    use ink_app::{capture::CaptureInputOrder, CaptureInput};
    let world = FakeWorld::new();
    let mut app = service(&world);
    app.start_capture(CaptureKind::Region);
    let session = app.snapshot().unwrap().id;
    let (tx, rx) = std::sync::mpsc::channel();
    let mut waiting = 0;
    for i in 0..512 {
        let tx = tx.clone();
        // 연속으로 IPC가 빠져도 시계를 진행하지 않고 보류 상한을 검증한다.
        let order = CaptureInputOrder { session, monitor_id: 1, serial: i * 2 + 2, press_id: None };
        app.capture_ordered_input(order, 0, CaptureInput::Move { x: 2000, y: 100 }, |_, input| input, move |_| tx.send(()).unwrap());
        waiting += 1;
        waiting -= rx.try_iter().count();
        assert!(waiting <= 128);
    }
    app.on_system_event(SystemEvent::DisplayChange);
    assert_eq!(rx.try_iter().count(), waiting, "모니터 분리로 세션을 닫으면 대기자도 모두 해제");
}

#[test]
fn 다른_창의_호버와_늦은_놓기는_살아_있는_누름을_끝내지_않는다() {
    use ink_app::capture::CaptureInputOrder;
    let world = FakeWorld::new();
    let mut app = service(&world);
    app.start_capture(CaptureKind::Region);
    let session = app.snapshot().unwrap().id;
    let (tx, rx) = std::sync::mpsc::channel();
    let send = |app: &mut InkService, now, monitor_id, serial, press_id, value| {
        let order = CaptureInputOrder { session, monitor_id, serial, press_id };
        let tx = tx.clone();
        app.capture_ordered_input(order, now, serde_json::from_value(value).unwrap(), |_, input| input,
            move |ack| tx.send((monitor_id, serial, ack)).unwrap());
    };
    let down = |x| json!({"type":"gestureDown","button":0,"x":x,"y":100,"alt":true});
    send(&mut app, 0, 0, 1, Some(10), down(100));
    send(&mut app, 5, 1, 1, None, json!({"type":"moveBatch","samples":[{"x":2100,"y":100}]}));
    send(&mut app, 10, 1, 2, Some(20), down(2100));
    send(&mut app, 150, 0, 2, Some(10), json!({"type":"shift","down":true}));
    assert_eq!(rx.try_iter().collect::<Vec<_>>(), [(0, 1, Some(1)), (0, 2, None)]);
    assert_eq!(app.poll_capture_input_timer(session, 205), Some(Duration::from_millis(145)));
    assert_eq!(rx.try_iter().collect::<Vec<_>>(), [(1, 1, None)], "만료된 호버만 버린다");
    assert_eq!(app.poll_capture_input_timer(session, 349), Some(Duration::from_millis(1)));
    assert_eq!(app.poll_capture_input_timer(session, 350), None);
    assert_eq!(rx.try_iter().collect::<Vec<_>>(), [(1, 2, Some(2))]);
    send(&mut app, 351, 0, 3, Some(10), json!({"type":"gestureUp","button":0,"x":100,"y":100}));
    assert_eq!(rx.try_iter().collect::<Vec<_>>(), [(0, 3, None)], "끝난 누름은 도착 즉시 응답");
    assert_eq!(app.take_capture_input_timer(351), None);
    send(&mut app, 600, 1, 3, Some(20), json!({"type":"gestureUp","button":0,"x":2200,"y":200,"alt":true,
        "tailMoves":[{"x":2200,"y":200,"alt":true}]}));
    assert_eq!(world.notifier.0.lock().unwrap().captures.last().unwrap().selection.rect, Some(PhysRect::new(2100, 100, 100, 100)));
    send(&mut app, 601, 0, 4, Some(11), down(100));
    assert_eq!(rx.try_iter().collect::<Vec<_>>(), [(1, 3, None), (0, 4, Some(3))], "버린 놓기의 다음 순번도 즉시 처리");
}

fn screen_4k() -> (FakeWorld, std::sync::Arc<Vec<u8>>) {
    use std::sync::Arc;

    let world = FakeWorld::new();
    let (w, h) = (3840, 2160);
    let bounds = PhysRect::new(0, 0, w as i32, h as i32);
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            pixels.extend_from_slice(&[x as u8, y as u8, (x ^ y) as u8, 0]);
        }
    }
    let pixels = Arc::new(pixels);
    {
        let mut screen = world.screen.0.lock().unwrap();
        screen.layout.monitors.truncate(1);
        screen.layout.monitors[0].bounds = bounds;
        screen.layout.monitors[0].work = bounds;
        screen.frames = Some(vec![ink_app::Frame {
            monitor_id: 0,
            width: w,
            height: h,
            bgra: pixels.clone(),
        }]);
    }
    (world, pixels)
}

fn confirm_region(app: &mut InkService) {
    app.capture_input(ink_app::CaptureInput::Key {
        key: "Enter".into(),
        code: "Enter".into(),
        ctrl: false,
        shift: false,
        alt: false,
        meta: false,
    });
}

#[test]
fn 사각형_확정은_4k_원본을_두_번_이내로_훑고_픽셀을_보존한다() {
    use ink_domain::image::{capture_metrics, thumbnail};
    let (world, pixels) = screen_4k();
    let (w, h) = (3840, 2160);
    let (render_tx, render_rx) = std::sync::mpsc::channel();
    world.notifier.0.lock().unwrap().rect_renderer = Some(render_tx);
    let mut app = service(&world);
    let thumb_store = app.recent_thumb_store();
    app.on_hotkey("region");
    // 계수가 스레드 로컬이므로 가짜 워커는 이 스레드에서 서비스 참조 없이 실행한다.
    capture_metrics::take_passes();
    capture_metrics::take_crop_pixels();
    confirm_region(&mut app);
    let commit = render_rx.try_recv().expect("영역 렌더 예약").render();
    commit(&mut app);
    let passes = capture_metrics::take_passes();
    let (copied, alpha_filled) = capture_metrics::take_crop_pixels();
    let desk = world.desk.0.lock().unwrap();
    assert_eq!(desk.images, [(w, h)]);
    let mut expected = (*pixels).clone();
    for alpha in expected[3..].iter_mut().step_by(4) {
        *alpha = 255;
    }
    assert!(desk.image_bgra[0] == expected);
    let (pw, ph, preview) = thumbnail(w, h, &expected, 560, 360);
    let (tw, th, tray) = thumbnail(pw, ph, &preview, 96, 96);
    assert!(world.overlay.0.lock().unwrap().last_thumbnail.take() == Some((pw, ph, preview)));
    let recent = app.state().recent_captures;
    assert_eq!(recent.len(), 1);
    assert_eq!(
        recent[0].thumb_url,
        format!("ink://localhost/recent/{}", recent[0].id)
    );
    assert!(thumb_store.bmp(recent[0].id).unwrap() == ink_domain::bmp::encode(tw, th, &tray));
    assert_eq!(passes, 2, "원본 자르기와 미리보기 축소");
    let area = (w * h) as usize;
    assert_eq!(copied, area, "원본 화소마다 한 번 복사");
    assert_eq!(alpha_filled, area, "출력 화소마다 한 번 알파 채우기");
}

fn pending_region() -> (
    FakeWorld,
    InkService,
    std::sync::mpsc::Receiver<ink_app::capture::RectRenderJob>,
) {
    let world = FakeWorld::new();
    let (tx, rx) = std::sync::mpsc::channel();
    world.notifier.0.lock().unwrap().rect_renderer = Some(tx);
    let mut app = service(&world);
    app.on_hotkey("region");
    confirm_region(&mut app);
    (world, app, rx)
}

#[test]
fn 사각형_렌더_중_이동해도_처음_고른_영역을_복사한다() {
    let (world, mut app, rx) = pending_region();
    app.capture_input(ink_app::CaptureInput::Move { x: 2300, y: 350 });
    rx.try_recv().unwrap().render()(&mut app);
    assert_eq!(world.desk.0.lock().unwrap().images, [(1920, 1080)]);
    assert_eq!(app.state().recent_captures.len(), 1);
}

#[test]
fn 사각형_렌더_중_취소와_추가_확정_입력은_첫_복사를_바꾸지_않는다() {
    for input in [
        json!({"type":"key","code":"Escape","key":"Escape"}),
        json!({"type":"command","name":"cancel"}),
        json!({"type":"command","name":"save"}),
        json!({"type":"command","name":"pin"}),
        json!({"type":"key","code":"Enter","key":"Enter"}),
    ] {
        let (world, mut app, rx) = pending_region();
        let render = rx.try_recv().expect("첫 렌더 예약");
        app.capture_input(serde_json::from_value(input.clone()).unwrap());
        render.render()(&mut app);
        assert_eq!(
            world.desk.0.lock().unwrap().images,
            [(1920, 1080)],
            "{input}"
        );
        assert_eq!(app.state().recent_captures.len(), 1);
        assert_eq!(app.mode(), Mode::Idle);
        assert!(world.desk.0.lock().unwrap().saved.is_empty());
        assert!(world.pins.0.lock().unwrap().open.is_empty());
        assert!(rx.try_recv().is_err(), "{input}");
    }
}

#[test]
fn 사각형_렌더_중_새_캡처나_판서나_확대나_배치_변경은_이전_결과를_버린다() {
    for change in ["region", "draw", "zoom", "display"] {
        let (world, mut app, rx) = pending_region();
        let first_mode = app.mode();
        app.set_magnifier(world.magnifier_port());
        match change {
            "region" => app.start_capture(CaptureKind::Region),
            "display" => {
                world.screen.0.lock().unwrap().layout.monitors.pop();
                app.on_system_event(SystemEvent::DisplayChange);
            }
            slot => {
                app.on_hotkey(slot);
            }
        }
        let mode = app.mode();
        assert!(matches!(
            (change, mode),
            ("region", Mode::Capture { .. })
                | ("draw", Mode::Draw { .. })
                | ("zoom", Mode::LiveZoom { .. })
                | ("display", Mode::Idle)
        ));
        assert_ne!(mode, first_mode);
        rx.try_recv().unwrap().render()(&mut app);
        assert_eq!(app.mode(), mode);
        assert!(world.desk.0.lock().unwrap().images.is_empty());
        assert!(app.state().recent_captures.is_empty());
        assert!(world
            .notifier
            .0
            .lock()
            .unwrap()
            .capture_toasts
            .iter()
            .all(Option::is_none));
    }
}

#[test]
fn 사각형_렌더_중_주석이_생기면_원본을_보내지_않고_다음_입력을_받는다() {
    let (world, mut app, rx) = pending_region();
    let session = world.overlay.0.lock().unwrap().showing.unwrap().0;
    app.capture_annotations(session, 0, 1);
    rx.try_recv().unwrap().render()(&mut app);
    assert!(app.capture_annotated());
    assert!(world.desk.0.lock().unwrap().images.is_empty());
    assert!(app.state().recent_captures.is_empty());
    app.capture_annotations(session, 0, 0);
    confirm_region(&mut app);
    rx.try_recv().expect("다시 확정한 영역").render()(&mut app);
    assert_eq!(world.desk.0.lock().unwrap().images, [(1920, 1080)]);
}

#[test]
fn 사각형_렌더_실패는_해당_캡처만_끝내고_문제를_알린다() {
    let (world, mut app, rx) = pending_region();
    let stale = rx.try_recv().unwrap();
    app.start_capture(CaptureKind::Region);
    confirm_region(&mut app);
    let current = rx.try_recv().expect("새 캡처의 렌더");
    app.fail_rect_render(stale.request_id);
    assert!(matches!(app.mode(), Mode::Capture { .. }));
    assert_eq!(world.last_island().unwrap().kind, IslandKind::Mode);
    app.fail_rect_render(current.request_id);
    assert_eq!(app.mode(), Mode::Idle);
    let island = world.last_island().unwrap();
    assert_eq!(island.kind, IslandKind::Problem);
    assert_eq!(island.text, "화면을 가져오지 못했어요");
    assert!(world.desk.0.lock().unwrap().images.is_empty());
    assert!(app.state().recent_captures.is_empty());
}

/// 실제 확정과 같은 잠금 구간을 재고 클립보드 작업은 잠금을 놓은 뒤 실행한다.
#[test]
#[ignore = "릴리스 빌드에서 4K 확정 잠금 시간을 측정한다"]
fn 사각형_확정의_4k_서비스_잠금은_6ms_이내다() {
    use std::sync::{mpsc, Mutex};

    let (world, _) = screen_4k();
    let (render_tx, render_rx) = mpsc::channel();
    world.notifier.0.lock().unwrap().rect_renderer = Some(render_tx);
    let mut app = service(&world);
    let (tx, rx) = mpsc::channel();
    app.set_clipboard_writer(move |job| tx.send(job).map_err(|err| err.0));
    let service = Mutex::new(app);
    service.lock().unwrap().on_hotkey("region");

    let mut guard = service.lock().unwrap();
    let start = Instant::now();
    confirm_region(&mut guard);
    drop(guard);
    let reserve = start.elapsed();

    let commit = render_rx.try_recv().expect("렌더 예약").render();
    let mut guard = service.lock().unwrap();
    let start = Instant::now();
    commit(&mut guard);
    drop(guard);
    let apply = start.elapsed();

    let (complete, result) = rx.try_recv().unwrap().execute(&mut world.desk.clone());
    let mut guard = service.lock().unwrap();
    let start = Instant::now();
    complete(&mut guard, result);
    drop(guard);
    let output = start.elapsed();
    let held = reserve + apply + output;
    eprintln!("예약 {reserve:?}, 반영 {apply:?}, 클립보드 완료 {output:?}");
    assert_eq!(world.desk.0.lock().unwrap().images, [(3840, 2160)]);
    eprintln!("4K 사각형 확정 서비스 잠금 {held:?}");
    assert!(held <= Duration::from_millis(6), "{held:?}");
}

#[test]
fn 창을_다시_찍으면_대기_중인_지연_촬영을_취소한다() {
    let world = FakeWorld::new();
    world.screen.0.lock().unwrap().window_shots.insert(
        1,
        Ok(ink_app::WindowShot {
            width: 16,
            height: 16,
            bgra: vec![120; 16 * 16 * 4],
            method: "wgc",
            corner_radius: 0,
            effective_scale: None,
        }),
    );
    let mut app = service(&world);
    app.start_capture(CaptureKind::Window);
    app.capture_input(ink_app::CaptureInput::Down {
        x: 200,
        y: 200,
        button: 0,
    });
    app.capture_input(ink_app::CaptureInput::Up {
        x: 200,
        y: 200,
        button: 0,
    });
    assert_eq!(
        world.last_capture_toast().unwrap().source,
        ink_app::CaptureToastSource::WindowPick
    );
    app.start_quick("delay");
    assert!(app.delay_pending().is_some());
    app.repeat_capture(None);
    assert!(app.delay_pending().is_none());
    assert_eq!(world.screen.0.lock().unwrap().window_captures, [1, 1]);
    assert!(!world.is_registered("Escape") && !world.is_registered("Esc"));

    world.screen.0.lock().unwrap().windows.clear();
    app.start_quick("delay");
    let pending = app.delay_pending().unwrap();
    app.repeat_capture(None);
    assert_eq!(
        app.delay_pending(),
        Some(pending),
        "창이 사라지면 지연 촬영을 유지"
    );
    assert_eq!(world.screen.0.lock().unwrap().window_captures, [1, 1]);
}

#[test]
fn 스크롤을_다시_찍으면_지연_촬영을_취소하고_취소키를_다시_잡는다() {
    let (world, mut app, _) = scroll_world();
    run_scroll(&world, &mut app, 10);
    app.start_quick("delay");
    assert!(app.delay_pending().is_some());
    let pending = app.delay_pending().unwrap();
    world.screen.0.lock().unwrap().layout.monitors[0].bounds.x += 1;
    app.repeat_capture(None);
    assert_eq!(
        app.delay_pending(),
        Some(pending),
        "화면 배치가 달라지면 지연 촬영을 유지"
    );
    world.screen.0.lock().unwrap().layout.monitors[0].bounds.x -= 1;
    app.repeat_capture(None);
    assert!(app.delay_pending().is_none());
    assert!(world.is_registered("Escape") || world.is_registered("Esc"));
    app.cancel_scroll_capture();
    assert!(!world.is_registered("Escape") && !world.is_registered("Esc"));
}

#[test]
fn 핀_읽기_응답이_없으면_5초_뒤_새_요청만_받는다() {
    let world = FakeWorld::new();
    let mut app = service(&world);
    let start = Instant::now();
    let HotkeyOutcome::PinFromClipboard(old) = app.request_clipboard_pin(start) else {
        panic!("첫 요청")
    };
    assert_eq!(
        app.request_clipboard_pin(start + Duration::from_millis(4999)),
        HotkeyOutcome::Pin
    );
    let HotkeyOutcome::PinFromClipboard(new) =
        app.request_clipboard_pin(start + Duration::from_secs(5))
    else {
        panic!("만료 뒤 새 요청");
    };
    let color = ink_domain::pin::parse_color("#123456").unwrap();
    assert!(!app.commit_clipboard_pin(old, ink_app::ClipboardPinRead::Color(color.clone())));
    assert!(app.commit_clipboard_pin(new, ink_app::ClipboardPinRead::Color(color)));
}

#[test]
fn 재요청이_없으면_만료_뒤_도착한_핀_응답을_받는다() {
    let world = FakeWorld::new();
    let mut app = service(&world);
    let HotkeyOutcome::PinFromClipboard(ticket) = app.request_clipboard_pin(Instant::now()) else {
        panic!("첫 요청");
    };
    std::thread::sleep(Duration::from_secs(5));
    let color = ink_domain::pin::parse_color("#123456").unwrap();
    assert!(app.commit_clipboard_pin(ticket, ink_app::ClipboardPinRead::Color(color)));
}

#[test]
fn 스크롤_워커_결과_픽셀은_동기_경로와_동일하다() {
    let (sync_w, mut sync_s, _) = scroll_world();
    run_scroll(&sync_w, &mut sync_s, 10);
    let sync_img = sync_w.desk.0.lock().unwrap().image_bgra.last().cloned().expect("동기 클립보드 픽셀");
    let sync_size = sync_w.desk.0.lock().unwrap().images.last().copied().unwrap();

    let (worker_w, mut worker_s, original) = scroll_world();
    worker_w.install_scroll_worker(&mut worker_s);
    start_scroll_only(&worker_w, &mut worker_s);

    let mut now = worker_s.clock_ms();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while std::time::Instant::now() < deadline {
        worker_s.tick_at(now);
        if worker_w.notifier.0.lock().unwrap().capture_toasts.iter().flatten().next().is_some() {
            break;
        }
        now += 400;
        std::thread::sleep(std::time::Duration::from_millis(5));
    }

    let worker_img = worker_w.desk.0.lock().unwrap().image_bgra.last().cloned().expect("워커 클립보드 픽셀");
    let worker_size = worker_w.desk.0.lock().unwrap().images.last().copied().unwrap();
    assert_eq!(worker_size, sync_size);
    assert_eq!(worker_img, sync_img);
    assert_eq!(worker_w.screen.0.lock().unwrap().cursor, original);
    assert!(!esc_registered(&worker_w));
}

#[test]
fn 스크롤_캡처_중_취소가_다음_틱_안에_반영된다() {
    use std::sync::{Arc, Condvar, Mutex};

    struct GateGuard(Arc<(Mutex<bool>, Condvar)>);
    impl Drop for GateGuard {
        fn drop(&mut self) {
            let (lock, cv) = &*self.0;
            *lock.lock().unwrap() = true;
            cv.notify_all();
        }
    }

    let (w, mut s, original) = scroll_world();
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    w.screen.0.lock().unwrap().capture_region_gate = Some(gate.clone());
    w.install_scroll_worker(&mut s);
    let _gate_guard = GateGuard(gate.clone());
    start_scroll_only(&w, &mut s);
    let base_captures = w.screen.0.lock().unwrap().captures;

    // 1) armed 전이(prepare_scroll_target 완료)까지 진행
    let mut now = s.clock_ms() + 500;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while std::time::Instant::now() < deadline {
        now = now.max(s.clock_ms() + 500);
        s.tick_at(now);
        if !s.has_pending_scroll_work() && w.screen.0.lock().unwrap().captures == base_captures {
            // prepare가 끝나고 armed가 되었는지 다음 스텝 진입으로 확인한다
            now += 500;
            s.tick_at(now);
            if s.has_pending_scroll_work() {
                break;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(
        s.has_pending_scroll_work(),
        "워커 스텝이 게이트에 멈춰 있어야 한다 (captures={}, scrolls={}, islands={:?})",
        w.screen.0.lock().unwrap().captures,
        w.screen.0.lock().unwrap().scrolls,
        w.islands().iter().map(|i| (&i.kind, &i.text)).collect::<Vec<_>>()
    );

    // 2) 스텝이 게이트에 걸린 동안 즉시 취소 → 잠금 ≤ 5 ms, 즉시 Esc 해제·커서 복원·End 섬
    let t0 = std::time::Instant::now();
    s.cancel_scroll_capture();
    let elapsed = t0.elapsed();
    assert!(elapsed <= std::time::Duration::from_millis(5), "취소 잠금 보유: {elapsed:?}");
    assert!(!esc_registered(&w), "취소 즉시 Esc가 해제되어야 한다");
    assert_eq!(w.screen.0.lock().unwrap().cursor, original);
    assert!(end_islands_count(&w) >= 1);

    // 3) 게이트 해제 후 다음 틱을 돌려도 결과 토스트·추가 휠이 발생하면 안 된다
    drop(_gate_guard);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while s.has_pending_scroll_work() && std::time::Instant::now() < deadline {
        s.tick_at(now + 500);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    s.tick_at(now + 500);
    assert!(w.notifier.0.lock().unwrap().capture_toasts.iter().flatten().next().is_none());
    assert_eq!(w.screen.0.lock().unwrap().scrolls, 0);
}

#[test]
fn 스크롤_캡처_중_완료가_진행_중_스텝을_마치고_결과를_전달한다() {
    use ink_app::CaptureToastSource;
    use std::sync::{Arc, Condvar, Mutex};

    let (w, mut s, _) = scroll_world();
    w.install_scroll_worker(&mut s);
    start_scroll_only(&w, &mut s);

    // 첫 프레임(392 px) + 두 번째 프레임(+32 = 424 px)까지 이어 붙인다
    let mut now = s.clock_ms();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while std::time::Instant::now() < deadline {
        s.tick_at(now);
        if w.screen.0.lock().unwrap().scrolls >= 2 && !s.has_pending_scroll_work() {
            break;
        }
        now += 400;
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(w.screen.0.lock().unwrap().scrolls, 2);

    // 3번째 스텝을 게이트로 멈춘 상태에서 [완료] 클릭 → 추가 scroll_down 없이 마무리 전달
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    w.screen.0.lock().unwrap().capture_region_gate = Some(gate.clone());
    now += 400;
    s.tick_at(now);
    assert!(s.has_pending_scroll_work());
    s.finish_scroll_capture();

    {
        let (lock, cv) = &*gate;
        *lock.lock().unwrap() = true;
        cv.notify_all();
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while std::time::Instant::now() < deadline {
        s.tick_at(now + 400);
        if w.notifier.0.lock().unwrap().capture_toasts.iter().flatten().next().is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let toast = w.notifier.0.lock().unwrap().capture_toasts.iter().flatten().last().expect("완료 결과 카드").clone();
    assert_eq!((toast.source, toast.width, toast.height), (CaptureToastSource::Scroll, 88, 456));
    assert_eq!(w.screen.0.lock().unwrap().scrolls, 2, "완료 요청 뒤 추가 scroll_down은 0회여야 한다");
}

#[test]
fn 스크롤_워커_단계_완료는_티커를_깨워_기한_없이_반영된다() {
    use std::sync::{mpsc, Arc, Condvar, Mutex};

    let (w, mut s, _) = scroll_world();
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    w.screen.0.lock().unwrap().capture_region_gate = Some(gate.clone());
    let (wake, rx) = mpsc::sync_channel(1);
    s.set_tick_waker(wake);
    w.install_scroll_worker(&mut s);
    start_scroll_only(&w, &mut s);

    // 대상 준비가 끝나고 첫 단계(영역 캡처)가 게이트에 멈출 때까지 진행
    let mut now = s.clock_ms() + 500;
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        now = now.max(s.clock_ms() + 500);
        s.tick_at(now);
        if !s.has_pending_scroll_work() && !s.has_ready_async_work() {
            now += 500;
            s.tick_at(now);
            if s.has_pending_scroll_work() {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(s.has_pending_scroll_work(), "단계 작업이 게이트에 멈춰 있어야 한다");
    assert!(s.next_tick_delay().is_some(), "스크롤 워커가 일하는 동안 티커가 살아 있어야 한다");
    while rx.try_recv().is_ok() {}

    {
        let (lock, cv) = &*gate;
        *lock.lock().unwrap() = true;
        cv.notify_all();
    }
    assert!(rx.recv_timeout(Duration::from_secs(3)).is_ok(), "스크롤 워커는 단계가 끝나면 티커를 깨워야 한다");
    let ready_deadline = Instant::now() + Duration::from_secs(1);
    while !s.has_ready_async_work() && Instant::now() < ready_deadline {
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(s.next_tick_delay(), Some(Duration::ZERO), "완료된 단계는 250 ms 틱을 기다리지 않고 바로 거둔다");
    s.tick_at(now);
    assert!(!s.has_ready_async_work(), "틱 한 번에 완료 결과를 모두 거둔다");
    assert!(w.screen.0.lock().unwrap().scrolls >= 1, "거둔 단계가 휠 한 칸까지 마쳤어야 한다");
    s.cancel_scroll_capture();
}

#[test]
fn 스크롤_워커_준비중_패닉시_세션이_고착되지_않고_문제_섬을_띄운다() {
    let (w, mut s, original) = scroll_world();
    w.screen.0.lock().unwrap().panic_on_scroll_prepare = true;
    w.install_scroll_worker(&mut s);
    start_scroll_only(&w, &mut s);

    let mut now = s.clock_ms() + 500;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while std::time::Instant::now() < deadline {
        s.tick_at(now);
        if w.islands().iter().any(|e| e.kind == IslandKind::Problem) {
            break;
        }
        now += 400;
        std::thread::sleep(std::time::Duration::from_millis(5));
    }

    let last = w.last_island().expect("문제 섬이 발행되어야 한다");
    assert_eq!(last.kind, IslandKind::Problem);
    assert_eq!(s.mode(), Mode::Idle);
    assert!(!s.has_pending_scroll_work(), "패닉 후 워커 대기 상태가 남아서는 안 된다");
    assert!(!esc_registered(&w), "전역 Esc 훅이 해제되어야 한다");
    assert_eq!(w.screen.0.lock().unwrap().cursor, original);
    assert!(s.next_tick_delay().is_none(), "고착 없이 유휴로 돌아와야 한다");
}

#[test]
fn 스크롤_워커_단계중_패닉시_세션이_고착되지_않고_정리된다() {
    use ink_app::CaptureToastSource;

    // 1) 첫 단계에서 패닉 → 이어 붙인 프레임이 없으므로 문제 섬 + 세션 정리
    {
        let (w, mut s, original) = scroll_world();
        w.screen.0.lock().unwrap().panic_on_scroll_step = true;
        w.install_scroll_worker(&mut s);
        start_scroll_only(&w, &mut s);

        let mut now = s.clock_ms() + 500;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while std::time::Instant::now() < deadline {
            s.tick_at(now);
            if w.islands().iter().any(|e| e.kind == IslandKind::Problem) {
                break;
            }
            now += 400;
            std::thread::sleep(std::time::Duration::from_millis(5));
        }

        assert_eq!(w.last_island().map(|e| e.kind), Some(IslandKind::Problem));
        assert_eq!(s.mode(), Mode::Idle);
        assert!(!s.has_pending_scroll_work());
        assert!(!esc_registered(&w));
        assert_eq!(w.screen.0.lock().unwrap().cursor, original);
    }

    // 2) 2단계(높이 증가분 존재) 이후 3번째 단계에서 패닉 → 부분 수집 결과를 전달하고 세션 정리
    {
        let (w, mut s, original) = scroll_world();
        w.install_scroll_worker(&mut s);
        start_scroll_only(&w, &mut s);

        let mut now = s.clock_ms() + 500;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while std::time::Instant::now() < deadline {
            s.tick_at(now);
            if w.screen.0.lock().unwrap().scrolls >= 2 && !s.has_pending_scroll_work() {
                break;
            }
            now += 400;
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(w.screen.0.lock().unwrap().scrolls, 2);

        w.screen.0.lock().unwrap().panic_on_scroll_step = true;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while std::time::Instant::now() < deadline {
            now += 400;
            s.tick_at(now);
            if w.notifier.0.lock().unwrap().capture_toasts.iter().flatten().next().is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }

        let toast = w
            .notifier
            .0
            .lock()
            .unwrap()
            .capture_toasts
            .iter()
            .flatten()
            .last()
            .expect("패닉 전까지 이어 붙인 부분 결과가 전달되어야 한다")
            .clone();
        assert_eq!(toast.source, CaptureToastSource::Scroll);
        assert!(toast.height > 392);
        assert_eq!(s.mode(), Mode::Idle);
        assert!(!s.has_pending_scroll_work());
        assert!(!esc_registered(&w));
        assert_eq!(w.screen.0.lock().unwrap().cursor, original);
    }
}

#[test]
fn 지연_촬영_중은_활성_세션이다() {
    let w = FakeWorld::new();
    let mut s = service(&w);

    assert!(!s.has_active_session_or_recording(), "유휴 상태는 활성 세션이 아니다");

    // 1) 지연 촬영 시작 → 활성 세션으로 판정되고 임시 Esc가 잡힌다
    s.on_hotkey("delay");
    assert!(s.delay_pending().is_some());
    assert!(esc_registered(&w));
    assert!(
        s.has_active_session_or_recording(),
        "지연 촬영 카운트다운 중에는 활성 세션으로 포함되어야 한다"
    );

    // 2) 같은 키 재입력 → 중복 시작 없이 취소되고 활성 세션과 임시 Esc가 해제된다
    s.on_hotkey("delay");
    assert!(s.delay_pending().is_none());
    assert!(!esc_registered(&w));
    assert!(!s.has_active_session_or_recording());

    // 3) 지연 촬영 중 다른 모드(판서·영역 캡처) 진입 시 지연을 조용히 취소해 겹치지 않는다
    s.on_hotkey("delay");
    assert!(s.delay_pending().is_some());
    assert_eq!(s.on_hotkey("draw"), HotkeyOutcome::Draw);
    assert!(s.delay_pending().is_none(), "판서 진입 시 대기 중 지연 촬영은 취소되어야 한다");
    assert!(!esc_registered(&w));
    assert!(s.has_active_session_or_recording());
    s.on_hotkey("draw");
    assert_eq!(s.mode(), Mode::Idle);
    assert!(!s.has_active_session_or_recording());

    s.on_hotkey("delay");
    assert!(s.delay_pending().is_some());
    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
    assert!(s.delay_pending().is_none(), "영역 캡처 진입 시 대기 중 지연 촬영은 취소되어야 한다");
    assert!(!esc_registered(&w));
    assert!(s.has_active_session_or_recording());
    s.end_capture();
    assert!(!s.has_active_session_or_recording());
}

#[test]
fn 스크롤_워커_캡처중_포인터가_이동하면_휠을_보내지_않고_건너뛴다() {
    use std::sync::{Arc, Condvar, Mutex};

    let (w, mut s, _) = scroll_world();
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    w.screen.0.lock().unwrap().capture_region_gate = Some(gate.clone());
    w.install_scroll_worker(&mut s);
    start_scroll_only(&w, &mut s);
    let base_captures = w.screen.0.lock().unwrap().captures;

    // 1) armed 전이(prepare_scroll_target 완료) 후 첫 Step이 capture_region 게이트에 멈출 때까지 진행
    let mut now = s.clock_ms() + 500;
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        now = now.max(s.clock_ms() + 500);
        s.tick_at(now);
        if !s.has_pending_scroll_work() && w.screen.0.lock().unwrap().captures == base_captures {
            now += 500;
            s.tick_at(now);
            if s.has_pending_scroll_work() {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(s.has_pending_scroll_work(), "워커 Step이 게이트에서 대기 중이어야 한다");

    // 2) 워커 Step 도중(scroll_down 직전) 사용자가 포인터를 다른 창 자리로 이동
    w.screen.0.lock().unwrap().cursor = ink_domain::geometry::PhysPoint { x: 900, y: 900 };
    {
        let (lock, cv) = &*gate;
        *lock.lock().unwrap() = true;
        cv.notify_all();
    }

    let wait_deadline = Instant::now() + Duration::from_secs(3);
    while s.has_pending_scroll_work() && Instant::now() < wait_deadline {
        s.tick_at(now + 100);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!s.has_pending_scroll_work());
    assert_eq!(w.screen.0.lock().unwrap().scrolls, 0, "포인터가 이동했으면 휠을 보내지 않고 건너뛰어야 한다");
    s.cancel_scroll_capture();
}

#[test]
fn 트레이_팝오버는_f1에서_포함되고_f3과_활성창에서는_제외된다() {
    use ink_domain::snapshot::{SurfaceRecord, SurfaceRole, SurfaceSnapshot};

    let own_pid = std::process::id();
    let popover_handle = 8801;
    let popover_rect = PhysRect::new(1350, 700, 252, 300);
    let w = FakeWorld::new();
    {
        let mut sc = w.screen.0.lock().unwrap();
        sc.windows.insert(
            0,
            RawWindow {
                handle: popover_handle,
                pid: own_pid,
                topmost: true,
                rect: popover_rect,
                visible: true,
                ..Default::default()
            },
        );
        sc.self_surfaces = SurfaceSnapshot {
            records: vec![SurfaceRecord {
                handle: popover_handle,
                label: "ink-popover".into(),
                role: SurfaceRole::TransientMenu,
                content_bounds: None,
                effective_exclude: false,
                geometry_rev: 1,
            }],
        };
    }

    let mut s = service(&w);

    // 1) F1 단축키 진입: 열려 있는 트레이 팝오버가 스냅숏 창 목록에 포함된다
    assert_eq!(s.on_hotkey_at("region", Instant::now()), HotkeyOutcome::Captured);
    let snap_handles: Vec<u64> = s.snapshot().unwrap().windows.iter().map(|win| win.handle).collect();
    assert!(
        snap_handles.contains(&popover_handle),
        "F1 단축키 진입 시 트레이 팝오버가 스냅숏에 포함되어야 한다: {snap_handles:?}"
    );
    s.end_capture();

    // 2) F3 녹화 고르기: 팝오버는 임시 제외 대상으로 스냅숏에서 빠진다
    assert_eq!(s.on_hotkey_at("record", Instant::now()), HotkeyOutcome::Captured);
    let rec_handles: Vec<u64> = s.snapshot().unwrap().windows.iter().map(|win| win.handle).collect();
    assert!(
        !rec_handles.contains(&popover_handle),
        "F3 고르기에는 트레이 팝오버가 포함되지 않아야 한다: {rec_handles:?}"
    );
    s.end_capture();

    // 3) Shift+F2 활성 창 캡처: 뒤쪽 실제 창만 대상으로 삼고 팝오버는 제외한다
    {
        let mut sc = w.screen.0.lock().unwrap();
        let px: Vec<u8> = (0..1920 * 1080).flat_map(|_| [40u8, 80, 120, 255]).collect();
        sc.frames = Some(vec![ink_app::Frame {
            monitor_id: 0,
            width: 1920,
            height: 1080,
            bgra: std::sync::Arc::new(px),
        }]);
    }
    w.probe.0.lock().unwrap().foreground = Some(popover_handle);
    s.capture_active_window();
    assert!(
        w.screen.0.lock().unwrap().window_captures.is_empty(),
        "활성 창 캡처는 트레이 팝오버를 찍지 않아야 한다"
    );
    assert!(w.desk.0.lock().unwrap().images.is_empty());
}

#[test]
fn f2_창고르기는_트레이_팝오버를_정지프레임에서_즉시_크롭한다() {
    use ink_app::CaptureInput;
    use ink_domain::geometry::PhysPoint;
    use ink_domain::snapshot::{SurfaceRecord, SurfaceRole, SurfaceSnapshot};

    let own_pid = std::process::id();
    let popover_handle = 8802;
    let popover_rect = PhysRect::new(1350, 700, 252, 300);
    let w = FakeWorld::new();
    {
        let mut sc = w.screen.0.lock().unwrap();
        let px: Vec<u8> = (0..1920 * 1080).flat_map(|_| [40u8, 80, 120, 255]).collect();
        sc.frames = Some(vec![ink_app::Frame {
            monitor_id: 0,
            width: 1920,
            height: 1080,
            bgra: std::sync::Arc::new(px),
        }]);
        sc.cursor = PhysPoint { x: 1450, y: 800 };
        sc.windows.insert(
            0,
            RawWindow {
                handle: popover_handle,
                pid: own_pid,
                topmost: true,
                rect: popover_rect,
                visible: true,
                ..Default::default()
            },
        );
        sc.self_surfaces = SurfaceSnapshot {
            records: vec![SurfaceRecord {
                handle: popover_handle,
                label: "ink-popover".into(),
                role: SurfaceRole::TransientMenu,
                content_bounds: None,
                effective_exclude: false,
                geometry_rev: 1,
            }],
        };
    }

    let mut s = service(&w);
    assert!(s.update_setting("capture.quickMode", &json!("pick")).ok);
    assert_eq!(s.on_hotkey_at("window", Instant::now()), HotkeyOutcome::Captured);
    assert!(
        w.screen.0.lock().unwrap().prepared_windows.iter().all(Option::is_none),
        "숨겨질 TransientMenu 창은 단독 창 캡처 사전 준비 대상에서 제외해야 한다"
    );

    s.capture_input(CaptureInput::Down { x: 1450, y: 800, button: 0 });
    s.capture_input(CaptureInput::Up { x: 1450, y: 800, button: 0 });

    assert!(
        w.screen.0.lock().unwrap().window_captures.is_empty(),
        "TransientMenu 확정 시 OS 창 단독 캡처 대기를 건너뛰어야 한다"
    );
    assert_eq!(w.desk.0.lock().unwrap().images, vec![(252, 300)]);
    assert_eq!(s.mode(), Mode::Idle);
}

#[test]
fn 판서_시작시_화면캡처보다_먼저_surfaces를_동기화한다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    s.start_draw(ink_app::DrawKind::Draw);

    let sc = w.screen.0.lock().unwrap();
    assert!(sc.surfaces_calls >= 1, "start_draw 시 surfaces()를 선행 호출해야 한다");
    assert_eq!(
        sc.surfaces_at_capture.first().copied(),
        Some(1),
        "첫 screen.capture 전에 surfaces() 호출이 완료되어 있어야 한다"
    );
}

// ── 첫 장면 감시: 고르기 화면은 떴는데 오버레이가 그리지 못한 채 멈추는 경우(맥 전체 화면 앱 Space) ──

/// 지금 세션 번호와 (커서 모니터, 다른 모니터) id.
fn stalled_entry(w: &FakeWorld, s: &mut InkService) -> (u64, u32, u32, u64) {
    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
    let shown = w.overlay.0.lock().unwrap().shown.last().cloned().expect("오버레이 세션");
    let cursor_mon = shown.monitors.iter().find(|m| m.bounds.contains(shown.cursor)).expect("커서 모니터").id;
    let other = shown.monitors.iter().find(|m| m.id != cursor_mon).expect("두 번째 모니터").id;
    (shown.session, cursor_mon, other, shown.epoch)
}

#[test]
fn 첫_장면이_오지_않으면_한_번_다시_띄우고_그래도_멈추면_닫고_알린다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    let (session, _, _, _) = stalled_entry(&w, &mut s);
    let t0 = s.clock_ms();
    s.tick_at(t0 + 500);
    assert!(w.overlay.0.lock().unwrap().stall_recoveries.is_empty(), "정상 진입 시간 안에는 건드리지 않는다");
    s.tick_at(t0 + 900);
    assert_eq!(w.overlay.0.lock().unwrap().stall_recoveries, vec![session], "800 ms가 지나면 창을 한 번 다시 띄운다");
    s.tick_at(t0 + 2000);
    assert_eq!(w.overlay.0.lock().unwrap().stall_recoveries.len(), 1, "다시 띄우기는 한 번만");
    assert!(matches!(s.mode(), Mode::Capture { .. }), "다시 띄운 뒤 기다리는 동안은 캡처 중");
    s.tick_at(t0 + 3100);
    assert_eq!(s.mode(), Mode::Idle, "그리지 못하는 고르기 화면에 갇히지 않는다");
    assert!(w.overlay.0.lock().unwrap().showing.is_none(), "정지 화면을 걷는다");
    let island = w.last_island().expect("알림 섬");
    assert_eq!(island.kind, IslandKind::Problem, "조용히 닫지 않고 알린다");
    assert_eq!(island.text, "캡처 화면이 응답하지 않아 닫았어요 · 다시 눌러 주세요");
}

#[test]
fn 커서_모니터가_그리면_감시는_아무것도_하지_않는다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    let (session, cursor_mon, _, epoch) = stalled_entry(&w, &mut s);
    let t0 = s.clock_ms();
    s.overlay_ready_monitor(session, Some(cursor_mon), Some(epoch), None, None);
    s.tick_at(t0 + 900);
    s.tick_at(t0 + 5000);
    assert!(w.overlay.0.lock().unwrap().stall_recoveries.is_empty());
    assert!(matches!(s.mode(), Mode::Capture { session: x, .. } if x == session), "정상 세션은 오래 고민해도 그대로");
}

#[test]
fn 다른_모니터만_그려도_커서_모니터가_멈췄으면_복구한다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    let (session, _, other, epoch) = stalled_entry(&w, &mut s);
    let t0 = s.clock_ms();
    s.overlay_ready_monitor(session, Some(other), Some(epoch), None, None);
    s.tick_at(t0 + 900);
    assert_eq!(w.overlay.0.lock().unwrap().stall_recoveries, vec![session], "키와 선택을 받는 커서 모니터가 기준");
    s.tick_at(t0 + 3100);
    assert_eq!(s.mode(), Mode::Idle);
}

#[test]
fn 첫_장면이_늦어도_사용자_조작이_오면_닫지_않는다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    let (session, _, _, _) = stalled_entry(&w, &mut s);
    let t0 = s.clock_ms();
    s.capture_input(ink_app::CaptureInput::Move { x: 420, y: 310 });
    s.tick_at(t0 + 900);
    s.tick_at(t0 + 5000);
    assert!(matches!(s.mode(), Mode::Capture { session: x, .. } if x == session), "창이 입력을 넘기고 있으니 살아 있다");
    assert!(w.overlay.0.lock().unwrap().stall_recoveries.len() <= 1);
}
