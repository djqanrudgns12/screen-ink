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

    app.start_capture(CaptureKind::Freehand);
    let session = world.overlay.0.lock().unwrap().showing.unwrap().0;
    app.capture_input(CaptureInput::FinishCustom {
        session,
        points: vec![PhysPoint { x: 100, y: 100 }, PhysPoint { x: 130, y: 100 }, PhysPoint { x: 100, y: 120 }],
    });
    let original = last();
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
