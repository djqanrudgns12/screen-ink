//! 단계 6 통합 시험(가짜 세계): F2 창 캡처·대체 사슬 · 바로 캡처 키 4종 · F3 녹화 범위·자동 중지·복구·겹침.

use ink_app::{CaptureInput, CaptureToastKind, CaptureToastSource, Frame, HotkeyOutcome, InkService, IslandKind, MicAccess, SystemEvent, WindowShot, ACTION_PERM_MIC, NO_SCREEN_PERMISSION, REC_WINDOW_CLOSED, WINDOW_PROTECTED};
use ink_domain::geometry::{Monitor, MonitorLayout, PhysRect};
use ink_domain::mode::Mode;
use ink_domain::recording::{Leftover, RecTarget};
use ink_domain::shortcuts::Platform;
use ink_domain::snapshot::CaptureKind;
use ink_platform_fake::FakeWorld;
use std::sync::Arc;

const WIN: PhysRect = PhysRect::new(100, 100, 1200, 800);

fn service(w: &FakeWorld) -> InkService {
    let mut s = InkService::new(w.ports(), Platform::Win, "test");
    s.start();
    w.install_recorder(&mut s);
    s
}

fn shot(w: u32, h: u32, v: u8) -> Result<WindowShot, String> {
    Ok(WindowShot { width: w, height: h, bgra: (0..w * h).flat_map(|_| [v, v, v, 255]).collect(), method: "wgc", corner_radius: 0, effective_scale: None })
}

fn click(s: &mut InkService, x: i32, y: i32) {
    s.capture_input(CaptureInput::Down { x, y, button: 0 });
    s.capture_input(CaptureInput::Up { x, y, button: 0 });
}

/// 첫 모니터에 색이 있는 정지 이미지(대체 경로가 "내용"으로 판정하게).
fn colored_frames(w: &FakeWorld) {
    let m = PhysRect::new(0, 0, 1920, 1080);
    let px: Vec<u8> = (0..m.w * m.h).flat_map(|_| [40u8, 80, 120, 255]).collect();
    w.screen.0.lock().unwrap().frames = Some(vec![Frame { monitor_id: 0, width: 1920, height: 1080, bgra: Arc::new(px) }]);
}

// ───────────── 6.1 F2 ─────────────

#[test]
fn f2_창_클릭은_그_창만_wgc로_찍고_고르는_동안_미리_준비한다() {
    let w = FakeWorld::new();
    w.screen.0.lock().unwrap().window_shots.insert(1, shot(120, 80, 200));
    let mut s = service(&w);
    assert!(s.update_setting("capture.quickMode", &serde_json::json!("pick")).ok);
    assert_eq!(s.on_hotkey("window"), HotkeyOutcome::Captured);
    // 진입 순간 커서 아래 창을 강조하고 캡처를 미리 준비
    assert_eq!(w.screen.0.lock().unwrap().prepared_windows, vec![Some(1)]);
    assert_eq!(w.overlay.0.lock().unwrap().highlights.last().copied().flatten(), Some(WIN));
    // 창 밖(바탕 화면)으로 → 준비 버림, 다시 창으로 → 다시 준비
    s.capture_input(CaptureInput::Move { x: 1500, y: 950 });
    s.capture_input(CaptureInput::Move { x: 400, y: 300 });
    s.capture_input(CaptureInput::Move { x: 401, y: 301 });
    assert_eq!(w.screen.0.lock().unwrap().prepared_windows, vec![Some(1), None, Some(1)], "같은 창 안 이동은 다시 준비하지 않음");
    click(&mut s, 400, 300);
    assert_eq!(s.mode(), Mode::Idle);
    assert_eq!(w.screen.0.lock().unwrap().window_captures, vec![1]);
    assert_eq!(w.desk.0.lock().unwrap().images, vec![(120, 80)], "창 내용 크기 그대로(가려진 부분 포함)");
    let toast = w.last_capture_toast().unwrap();
    assert_eq!((toast.kind, toast.source, toast.width, toast.height), (CaptureToastKind::Copy, CaptureToastSource::WindowPick, 120, 80));
    assert!(toast.occluded_included);
    assert_eq!(w.screen.0.lock().unwrap().prepared_windows.last(), Some(&None), "모드가 끝나면 준비를 버린다");
}

#[test]
fn f2_wgc가_안되면_스냅숏을_자르고_보호화면은_복사하지_않는다() {
    // 1) WGC 시간 초과 → 정지 스냅숏에서 창 사각형
    let w = FakeWorld::new();
    w.screen.0.lock().unwrap().window_shots.insert(1, Err("first frame timeout".into()));
    colored_frames(&w);
    let mut s = service(&w);
    assert!(s.update_setting("capture.quickMode", &serde_json::json!("pick")).ok);
    s.on_hotkey("window");
    s.capture_input(CaptureInput::Key { key: "Enter".into(), code: "Enter".into(), ctrl: false, shift: false, alt: false, meta: false });
    assert_eq!(w.desk.0.lock().unwrap().images, vec![(1200, 800)]);
    assert!(!w.last_capture_toast().unwrap().occluded_included, "자른 그림은 가린 창도 찍혀서 '가려진 부분까지'라 하지 않음");

    // 2) 표시 선호도가 걸린 창(어댑터가 WINDOW_PROTECTED) → 대체 없이 안내, 클립보드 그대로
    w.screen.0.lock().unwrap().window_shots.insert(1, Err(format!("{WINDOW_PROTECTED}: display affinity")));
    s.on_hotkey("window");
    click(&mut s, 400, 300);
    let island = w.last_island().unwrap();
    assert_eq!((island.kind, island.text.as_str()), (IslandKind::Problem, "이 창은 가져올 수 없어요"));
    assert_eq!(w.desk.0.lock().unwrap().images.len(), 1, "빈 이미지를 넣지 않는다");
    assert_eq!(s.mode(), Mode::Idle);

    // 3) WGC가 (0,0,0,255) + 스냅숏도 검정 → 보호 화면
    let w = FakeWorld::new();
    w.screen.0.lock().unwrap().window_shots.insert(1, shot(64, 48, 0));
    let mut s = service(&w);
    assert!(s.update_setting("capture.quickMode", &serde_json::json!("pick")).ok);
    s.on_hotkey("window");
    click(&mut s, 400, 300);
    assert_eq!(w.last_island().unwrap().text, "이 창은 가져올 수 없어요");
    assert!(w.desk.0.lock().unwrap().images.is_empty());
}

#[test]
fn f2_창_없는_자리_클릭과_esc_우클릭() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    assert!(s.update_setting("capture.quickMode", &serde_json::json!("pick")).ok);
    s.on_hotkey("window");
    s.capture_input(CaptureInput::Move { x: 1500, y: 950 });
    click(&mut s, 1500, 950);
    assert_eq!(w.last_island().unwrap().text, "찍을 창이 없어요");
    assert!(matches!(s.mode(), Mode::Capture { kind: CaptureKind::Window, .. }), "모드는 그대로");
    s.capture_input(CaptureInput::Key { key: "Escape".into(), code: "Escape".into(), ctrl: false, shift: false, alt: false, meta: false });
    assert_eq!(s.mode(), Mode::Idle);
    s.on_hotkey("window");
    s.capture_input(CaptureInput::Down { x: 400, y: 300, button: 2 });
    assert_eq!(s.mode(), Mode::Idle);
    assert!(w.screen.0.lock().unwrap().window_captures.is_empty());
}

// ───────────── 6.2 바로 캡처 키 ─────────────

#[test]
fn f2_400ms_두번_활성창_및_바로캡처_4종() {
    let w = FakeWorld::new();
    w.screen.0.lock().unwrap().window_shots.insert(1, shot(120, 80, 9));
    let mut s = service(&w);

    // Shift+F1: 기록이 없으면 안내
    assert_eq!(s.on_hotkey("last"), HotkeyOutcome::Captured);
    assert_eq!(w.last_island().unwrap().text, "이전 범위가 없어요");

    // F2 기본(quickMode = "screen"): 고르기 화면 없이 작업표시줄 포함 커서 모니터 전체 바로 캡처·복사
    assert_eq!(s.on_hotkey("window"), HotkeyOutcome::Captured);
    assert_eq!(w.desk.0.lock().unwrap().images.last(), Some(&(1920, 1080)));
    assert_eq!(s.mode(), Mode::Idle, "고르기 화면 없이");
    assert!(w.overlay.0.lock().unwrap().showing.is_none());
    let quick_toast = w.last_capture_toast().unwrap();
    assert_eq!((quick_toast.kind, quick_toast.source, quick_toast.width, quick_toast.height), (CaptureToastKind::Copy, CaptureToastSource::QuickScreen, 1920, 1080));

    // Shift+F1: 방금 범위(모니터 전체)를 다시
    s.on_hotkey("last");
    assert_eq!(w.desk.0.lock().unwrap().images.last(), Some(&(1920, 1080)));

    // Shift+F2: 지금 창이 없으면 안내 → 있으면 그 창
    s.on_hotkey("active");
    assert_eq!(w.last_island().unwrap().text, "지금 창이 없어요");
    w.probe.0.lock().unwrap().foreground = Some(1);
    s.on_hotkey("active");
    assert_eq!(w.desk.0.lock().unwrap().images.last(), Some(&(120, 80)));

    // quickMode = "pick"일 때 F2 두 번(400 ms 안) = 활성 창(강조 없이 바로)
    assert!(s.update_setting("capture.quickMode", &serde_json::json!("pick")).ok);
    let before = w.desk.0.lock().unwrap().images.len();
    s.on_hotkey("window");
    assert_eq!(s.on_hotkey("window"), HotkeyOutcome::Captured);
    assert_eq!(s.mode(), Mode::Idle);
    assert_eq!(w.desk.0.lock().unwrap().images.len(), before + 1);
    assert_eq!(w.screen.0.lock().unwrap().window_captures, vec![1, 1]);

    // F2(pick)로 창을 찍으면 Shift+F1의 "직전 범위"는 그 창 자리
    s.on_hotkey("window");
    click(&mut s, 400, 300);
    s.on_hotkey("last");
    assert_eq!(w.desk.0.lock().unwrap().images.last(), Some(&(1200, 800)));

    // Alt+F1: 3초 카운트다운 → 0이면 F1
    let t0 = s.clock_ms();
    s.on_hotkey("delay");
    let island = w.last_island().unwrap();
    assert_eq!((island.variant.as_deref(), island.countdown, island.text.as_str()), (Some("delay"), Some(3), "초 뒤 범위 캡처"));
    assert_eq!(island.hints[0].key, "Esc", "카운트다운 동안만 Esc로 취소");
    let esc = ink_domain::shortcuts::to_accelerator("Esc", Platform::Win).unwrap();
    assert!(w.is_registered(&esc), "Esc 임시 전역 등록");
    s.tick_at(t0 + 1_100);
    assert_eq!(w.last_island().unwrap().countdown, Some(2));
    let n = w.islands().len();
    s.tick_at(t0 + 1_200);
    assert_eq!(w.islands().len(), n, "초가 바뀔 때만 다시 그림");
    s.tick_at(t0 + 3_500);
    assert!(matches!(s.mode(), Mode::Capture { kind: CaptureKind::Region, .. }));
    assert!(s.delay_pending().is_none());
    assert!(!w.is_registered(&esc), "끝나면 Esc를 놓는다");
    s.end_capture();

    // 카운트다운 중 Esc(전용 임시 칸 DELAY_CANCEL_SLOT)·같은 키 = 취소
    s.on_hotkey("delay");
    assert_eq!(w.hotkeys.0.lock().unwrap().registered.get(&esc).map(String::as_str), Some(ink_app::DELAY_CANCEL_SLOT));
    s.on_hotkey(ink_app::DELAY_CANCEL_SLOT);
    assert_eq!(w.last_island().unwrap().text, "지연 캡처를 취소했어요");
    assert!(!w.is_registered(&esc));
    s.on_hotkey("delay");
    s.on_hotkey("delay");
    assert_eq!(w.last_island().unwrap().text, "지연 캡처를 취소했어요");
    assert!(!w.is_registered(&esc));
    s.tick_at(s.clock_ms() + 10_000);
    assert_eq!(s.mode(), Mode::Idle);
}

#[test]
fn 지연_초는_설정을_따르고_보안_화면에서는_시작하지_않는다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    assert!(s.update_setting("capture.delay", &serde_json::json!(5)).ok);
    assert!(!s.update_setting("capture.delay", &serde_json::json!(4)).ok, "3·5·10만");
    s.on_hotkey("delay");
    assert_eq!(w.last_island().unwrap().countdown, Some(5));
    s.on_hotkey("delay");
    w.probe.0.lock().unwrap().secure_desktop = true;
    s.on_hotkey("window");
    assert_eq!(w.last_island().unwrap().variant.as_deref(), Some("security"));
    assert!(w.desk.0.lock().unwrap().images.is_empty());
}

// ───────────── 6.3 F3 녹화 ─────────────

fn last_target(w: &FakeWorld) -> RecTarget {
    w.recorder.0.lock().unwrap().started.last().expect("녹화 시작").target.clone()
}

#[test]
fn f3_200퍼센트에서_중앙이_가려진_창을_tab으로_고르면_그_창을_추적한다() {
    let bounds = PhysRect::new(0, 0, 3840, 2160);
    let rect = PhysRect::new(430, 270, 745, 460);
    let key = |code: &str| CaptureInput::Key { key: code.into(), code: code.into(), ctrl: false, shift: false, alt: false, meta: false };
    for platform in [Platform::Win, Platform::Mac] {
        for enter in [false, true] {
            let w = FakeWorld::new();
            {
                let mut screen = w.screen.0.lock().unwrap();
                screen.layout = MonitorLayout::new(vec![Monitor { id: 0, bounds, work: bounds, scale: 2.0, primary: true }]);
                screen.windows[0].rect = rect;
                // 포인터는 뒤 창 위, 뒤 창의 중앙은 앞 창 위에 있다.
                let mut front = screen.windows[0].clone();
                front.handle = 2;
                front.rect = PhysRect::new(790, 470, 90, 80);
                screen.windows.insert(0, front);
            }
            let mut s = InkService::new(w.ports(), platform, "test");
            s.start();
            w.install_recorder(&mut s);
            s.on_hotkey("record");
            s.capture_input(CaptureInput::Move { x: 771, y: 523 });
            s.capture_input(key("Tab"));
            {
                let events = w.notifier.0.lock().unwrap();
                let selected = &events.captures.last().unwrap().selection;
                assert_eq!(selected.path[selected.level as usize], "창");
                assert_eq!(selected.rect, Some(rect));
            }
            if enter { s.capture_input(key("Enter")); } else { click(&mut s, 771, 523); }
            assert_eq!(last_target(&w), RecTarget::Window { handle: 1, rect }, "{platform:?}, Enter={enter}");
        }
    }
}

#[test]
fn f3_모니터_클릭은_모니터_창_클릭은_창_추적_드래그는_짝수_범위() {
    let w = FakeWorld::new();
    let mut s = service(&w);

    // 모니터 한 번 클릭(진입 그대로) → 모니터 전체
    s.on_hotkey("record");
    assert_eq!(w.recorder.0.lock().unwrap().prepared, 1, "고르기 진입 때 녹화기를 미리 준비");
    click(&mut s, 400, 300);
    assert_eq!(last_target(&w), RecTarget::Monitor { monitor_id: 0, rect: PhysRect::new(0, 0, 1920, 1080) });
    assert!(matches!(s.mode(), Mode::Recording { .. }));
    assert!(w.overlay.0.lock().unwrap().showing.is_none(), "고르기 화면을 먼저 숨긴다");
    let st = s.state();
    assert!(st.recording.active);
    assert_eq!((st.recording.width, st.recording.height, st.recording.fps, st.recording.target), (1920, 1080, 30, Some("monitor")));
    let opts = w.recorder.0.lock().unwrap().started[0].clone();
    assert!(opts.temp_path.to_string_lossy().starts_with(ink_platform_fake::FAKE_TEMP_DIR));
    assert!(opts.temp_path.to_string_lossy().ends_with(".mp4"));
    assert_eq!((opts.fps, opts.mic_device, opts.capture_cursor), (30, None, true));
    s.on_hotkey("record");
    assert_eq!(s.mode(), Mode::Idle);
    assert!(!s.state().recording.active);

    // 창 위에서 클릭 → 창 추적(사용자 결정 #6)
    s.on_hotkey("record");
    s.capture_input(CaptureInput::Move { x: 420, y: 320 });
    click(&mut s, 420, 320);
    assert_eq!(last_target(&w), RecTarget::Window { handle: 1, rect: WIN });
    s.stop_recording();

    // 드래그 → 한 모니터 안 짝수 범위
    s.on_hotkey("record");
    s.capture_input(CaptureInput::Down { x: 30, y: 30, button: 0 });
    s.capture_input(CaptureInput::Move { x: 200, y: 150 });
    s.capture_input(CaptureInput::Move { x: 331, y: 232 });
    s.capture_input(CaptureInput::Up { x: 331, y: 232, button: 0 });
    match last_target(&w) {
        RecTarget::Region { monitor_id: 0, rect } => assert!(rect.w % 2 == 0 && rect.h % 2 == 0 && rect.w >= 290 && rect.h >= 190, "{rect:?}"),
        t => panic!("범위여야 함: {t:?}"),
    }
    s.stop_recording();
    assert_eq!(w.recorder.0.lock().unwrap().stopped, 3);
}

#[test]
fn 녹화_섬은_1초마다_경과를_보이고_중지하면_이름_규칙으로_저장() {
    let w = FakeWorld::new();
    w.recorder.0.lock().unwrap().bytes = 18 * 1_048_576;
    w.recorder.0.lock().unwrap().elapsed_ms = 42_300;
    let mut s = service(&w);
    // 첫 녹화: 안내 한 줄 → 기록(설정 되돌리기에는 안 남김)
    s.on_hotkey("record");
    click(&mut s, 400, 300);
    let first = w.last_island().unwrap();
    assert_eq!((first.variant.as_deref(), first.text.as_str()), (Some("record"), "그리기도 녹화 · 안내는 제외"));
    assert_eq!(first.button.as_ref().map(|b| b.action.as_str()), Some("record.stop"));
    assert_eq!(first.button_key.as_deref(), Some("F3"));
    assert!(first.mic_off);
    assert!(s.settings().bool("record.firstHintDone"));
    assert!(!s.can_undo());
    let t0 = s.clock_ms();
    let n = w.islands().len();
    s.tick_at(t0 + 1_500);
    assert_eq!(w.islands().len(), n, "첫 안내 2초 동안은 덮지 않음");
    s.tick_at(t0 + 2_600);
    let ev = w.last_island().unwrap();
    assert_eq!(ev.text, "녹화 중");
    assert!(ev.value.as_deref().unwrap().starts_with("00:02 · 1920×1080 · 30fps"), "{:?}", ev.value);
    s.stop_recording();
    let ev = w.last_island().unwrap();
    assert_eq!((ev.kind, ev.value.as_deref()), (IslandKind::Result, Some("00:42 · 18 MB")));
    // 저장 폴더를 비워 두면(기본) 사진 폴더 — 그 자리를 알린다
    assert_eq!(ev.text, "사진 폴더에 저장했어요");
    assert_eq!(ev.button.as_ref().map(|b| b.action.as_str()), Some("folder.openSaved"));
    let b = w.recorder.0.lock().unwrap();
    assert_eq!(b.kept.len(), 1);
    assert_eq!(b.kept[0].2, "Shookshok_2026-03-04_1", "캡처와 같은 이름 규칙");
    assert!(b.temp_files.is_empty(), "임시 파일은 옮겨짐");
}

#[test]
fn 작은_녹화_저장_결과는_한국어와_영어에서_kb를_표시한다() {
    for (lang, title) in [("ko", "사진 폴더에 저장했어요"), ("en", "Saved to Pictures")] {
        let w = FakeWorld::new();
        w.recorder.0.lock().unwrap().bytes = 3816;
        let mut s = service(&w);
        assert!(s.update_setting("general.lang", &serde_json::json!(lang)).ok);
        s.on_hotkey("record");
        click(&mut s, 400, 300);
        s.stop_recording();
        let ev = w.last_island().unwrap();
        assert_eq!(ev.text, title);
        assert!(ev.value.unwrap().ends_with(" · 3.7 KB"));
    }
}

#[test]
fn 녹화중_잠금_절전_모니터해제_자동중지_저장() {
    for (ev, reason) in [(SystemEvent::Lock, "화면 잠김"), (SystemEvent::Suspend, "절전 전환")] {
        let w = FakeWorld::new();
        let mut s = service(&w);
        s.on_hotkey("record");
        click(&mut s, 400, 300);
        s.on_system_event(ev);
        assert!(!s.recording_active(), "{ev:?}");
        assert_eq!(w.recorder.0.lock().unwrap().kept.len(), 1, "{ev:?}: 임시 파일을 저장 폴더로");
        let island = w.last_island().unwrap();
        assert_eq!(island.kind, IslandKind::Result);
        assert_eq!(island.text, "사진 폴더에 저장했어요");
        assert!(island.detail.as_deref().is_some_and(|d| d.starts_with(reason)), "{:?}", island.detail);
    }

    // 배치 변경: 녹화하던 모니터가 그대로면(설정 바뀜 알림 등) 계속, 사라지면 저장
    let w = FakeWorld::new();
    let mut s = service(&w);
    s.on_hotkey("record");
    click(&mut s, 400, 300);
    let n = w.islands().len();
    s.on_system_event(SystemEvent::DisplayChange);
    assert!(s.recording_active(), "같은 배치 → 계속");
    assert_eq!(w.islands().len(), n, "'캡처를 닫았어요'를 띄우지 않음");
    w.screen.0.lock().unwrap().layout = MonitorLayout::new(vec![Monitor { id: 0, bounds: PhysRect::new(1920, 0, 2880, 1800), work: PhysRect::new(1920, 0, 2880, 1728), scale: 1.5, primary: true }]);
    s.on_system_event(SystemEvent::DisplayChange);
    assert!(!s.recording_active());
    let island = w.last_island().unwrap();
    assert_eq!(island.text, "사진 폴더에 저장했어요");
    assert!(island.detail.as_deref().is_some_and(|d| d.starts_with("화면이 바뀜")), "{:?}", island.detail);
}

#[test]
fn 녹화중_f1_캡처_겹침_허용_및_임시파일_복구제안() {
    let w = FakeWorld::new();
    w.recorder.0.lock().unwrap().leftovers = vec![
        Leftover { path: format!("{}/rec-1.mp4", ink_platform_fake::FAKE_TEMP_DIR), bytes: 10, playable: true },
        Leftover { path: format!("{}/rec-2.mp4", ink_platform_fake::FAKE_TEMP_DIR), bytes: 10, playable: false },
    ];
    let mut s = service(&w);
    assert_eq!(s.leftover_recordings().len(), 2);
    // 첫 틱에 복구 제안(창이 다 만들어진 뒤)
    s.tick_at(s.clock_ms());
    let ev = w.last_island().unwrap();
    assert_eq!(ev.text, "저장 못 한 녹화가 2개예요");
    assert_eq!(ev.button.as_ref().map(|b| b.action.as_str()), Some("record.recoverSave"));
    assert_eq!(ev.chip.as_ref().map(|b| b.action.as_str()), Some("record.recoverDelete"));
    assert_eq!(ev.detail.as_deref(), Some("재생되지 않을 수도 있어요"));
    let n = w.islands().len();
    s.tick_at(s.clock_ms());
    assert_eq!(w.islands().len(), n, "한 번만");
    s.recover_leftovers(true);
    assert_eq!(w.recorder.0.lock().unwrap().kept.len(), 2);
    assert_eq!(w.last_island().unwrap().text, "녹화 2개를 저장했어요");
    assert!(s.leftover_recordings().is_empty());

    // 녹화 중 F1 → 캡처 정상(녹화 계속), 끝나면 녹화 상태로
    s.on_hotkey("record");
    click(&mut s, 400, 300);
    assert_eq!(s.on_hotkey("region"), HotkeyOutcome::Captured);
    assert!(matches!(s.mode(), Mode::Capture { kind: CaptureKind::Region, .. }));
    assert!(s.recording_active());
    s.capture_input(CaptureInput::Command { name: "copy".into() });
    assert!(matches!(s.mode(), Mode::Recording { .. }), "캡처가 끝나면 녹화로 돌아옴");
    assert!(s.recording_active());
    assert_eq!(w.recorder.0.lock().unwrap().stopped, 0);
    // 다른 모드가 섬을 쓰는 중에는 녹화 섬으로 덮지 않음 → 돌아오면 다시
    let t = s.clock_ms() + 5_000;
    s.tick_at(t);
    assert_eq!(w.last_island().unwrap().text, "녹화 중");
    // 녹화 중 F3 고르기를 띄우지 않고 중지
    assert_eq!(s.on_hotkey("record"), HotkeyOutcome::Captured);
    assert!(!s.recording_active());
    assert_eq!(s.mode(), Mode::Idle);
}

#[test]
fn 시작_실패_스스로_멈춤_버리기_마이크_공간_안내() {
    let w = FakeWorld::new();
    w.recorder.0.lock().unwrap().fail_start = Some("MF_E_TOPO_CODEC_NOT_FOUND".into());
    let mut s = service(&w);
    s.on_hotkey("record");
    click(&mut s, 400, 300);
    assert_eq!(w.last_island().unwrap().text, "녹화를 시작하지 못했어요");
    assert!(!s.state().recording.active);
    assert_eq!(s.mode(), Mode::Idle);

    w.recorder.0.lock().unwrap().fail_start = Some(ink_app::REC_MEDIA_FEATURE_PACK_MISSING.into());
    s.on_hotkey("record");
    click(&mut s, 400, 300);
    assert_eq!(s.mode(), Mode::Idle);
    assert!(!s.recording_active());
    assert!(w.last_island().unwrap().text.contains("선택적 기능에서 미디어 기능 팩을 설치"));

    // 창이 닫혀 녹화기가 스스로 멈춤 → 저장
    s.on_hotkey("record");
    click(&mut s, 400, 300);
    w.recorder.0.lock().unwrap().failure = Some(REC_WINDOW_CLOSED.into());
    s.tick();
    assert!(!s.recording_active());
    let island = w.last_island().unwrap();
    assert_eq!(island.text, "사진 폴더에 저장했어요");
    assert!(island.detail.as_deref().is_some_and(|d| d.starts_with("창 닫힘")), "{:?}", island.detail);

    // 버리기 → 임시 파일 지움
    s.on_hotkey("record");
    click(&mut s, 400, 300);
    s.discard_recording();
    assert_eq!(w.last_island().unwrap().text, "녹화를 버렸어요");
    assert_eq!(w.recorder.0.lock().unwrap().aborted, 1);

    // 마무리 실패 → 임시 파일 보존 안내
    s.on_hotkey("record");
    click(&mut s, 400, 300);
    w.recorder.0.lock().unwrap().fail_stop = Some("finalize".into());
    s.stop_recording();
    assert_eq!(w.last_island().unwrap().text, "녹화를 마무리하지 못했어요");
    assert!(!w.recorder.0.lock().unwrap().temp_files.is_empty(), "다음 시작 때 복구");

    // 마이크를 켰지만 녹화기가 못 하면 끄고 한 번 알림 · 남은 공간이 10분을 못 채우면 알리고 그대로 시작
    assert!(s.update_setting("record.mic", &serde_json::json!(true)).ok);
    w.recorder.0.lock().unwrap().free = Some(100_000_000);
    s.on_hotkey("record");
    click(&mut s, 400, 300);
    let texts: Vec<String> = w.islands().iter().rev().take(3).map(|e| e.text.clone()).collect();
    assert!(texts.contains(&"마이크 녹음은 준비 중이에요".to_string()), "{texts:?}");
    assert!(texts.contains(&"남은 공간이 2분 정도예요".to_string()), "{texts:?}");
    assert!(s.recording_active());
    assert_eq!(w.recorder.0.lock().unwrap().started.last().unwrap().mic_device, None);
    s.stop_recording();
}

#[test]
fn 녹화기가_없는_곳은_안내만() {
    let w = FakeWorld::new();
    let mut s = InkService::new(w.ports(), Platform::Win, "test");
    s.start();
    s.on_hotkey("record");
    click(&mut s, 400, 300);
    assert_eq!(w.last_island().unwrap().text, "화면 녹화를 지원하지 않아요");
    assert!(!s.recording_active());
}

#[test]
fn 녹화중_alt1_판서_겹침_허용_끝나면_녹화로() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    s.on_hotkey("record");
    click(&mut s, 400, 300);
    assert!(matches!(s.mode(), Mode::Recording { .. }));
    // Alt+1 = 녹화를 끊지 않고 그 위에서 판서
    s.on_hotkey("draw");
    assert!(matches!(s.mode(), Mode::Draw { .. }), "{:?}", s.mode());
    assert!(s.recording_active());
    // 판서를 끝내면 녹화 상태로 돌아온다
    s.on_hotkey("draw");
    assert!(matches!(s.mode(), Mode::Recording { .. }), "{:?}", s.mode());
    assert!(s.recording_active());
    assert_eq!(w.recorder.0.lock().unwrap().stopped, 0);
    s.on_hotkey("record");
    assert_eq!(s.mode(), Mode::Idle);
    assert_eq!(w.recorder.0.lock().unwrap().stopped, 1);
}

#[test]
fn 마이크_켬_권한없음_장치없음_흐름() {
    // 1) 마이크 지원 + 권한 허용 + 장치 지정 → mic_on=true, mic_supported=true, 녹화 섬 mic_off=false
    let w = FakeWorld::new();
    {
        let mut r = w.recorder.0.lock().unwrap();
        r.mic = true;
        r.mic_access = MicAccess::Granted;
        r.audio_inputs = vec![("usb-1".into(), "USB 마이크".into())];
    }
    let mut s = InkService::new(w.ports(), Platform::Mac, "test");
    s.start();
    w.install_recorder(&mut s);
    s.poll_permissions();
    assert_eq!(s.audio_inputs(), vec![("usb-1".into(), "USB 마이크".into())]);
    assert!(s.state().recording.mic_supported);
    assert!(s.update_setting("record.mic", &serde_json::json!(true)).ok);
    assert!(s.update_setting("record.micDevice", &serde_json::json!("usb-1")).ok);

    s.on_hotkey("record");
    click(&mut s, 400, 300);
    assert_eq!(w.recorder.0.lock().unwrap().started.last().unwrap().mic_device.as_deref(), Some("usb-1"));
    assert!(s.state().recording.mic_on);
    let mode_island = w.islands().into_iter().rev().find(|e| e.variant.as_deref() == Some("record")).unwrap();
    assert!(!mode_island.mic_off);
    s.stop_recording();

    // 2) 미결정(NotDetermined) → 권한 요청 한 번 + 영상만 녹화 계속 + 안내 섬
    // 녹화 시작은 탐지 일꾼이 읽어 둔 값을 쓴다 — 시험에서는 그 읽기를 poll_permissions로 대신한다.
    w.recorder.0.lock().unwrap().mic_access = MicAccess::NotDetermined;
    s.poll_permissions();
    s.on_hotkey("record");
    click(&mut s, 400, 300);
    assert_eq!(w.recorder.0.lock().unwrap().mic_requests, 1);
    assert_eq!(w.recorder.0.lock().unwrap().started.last().unwrap().mic_device, None);
    assert!(!s.state().recording.mic_on);
    assert!(s.recording_active());
    let notice = w.last_island().unwrap();
    assert_eq!(notice.text, "마이크 권한이 필요해요");
    assert_eq!(notice.detail.as_deref(), Some("영상만 녹화해요"));
    assert_eq!(notice.button.as_ref().map(|b| b.action.as_str()), Some(ACTION_PERM_MIC));
    s.stop_recording();

    // 3) 거부(Denied) → 요청 없이 바로 안내 섬 + 영상만 녹화 계속
    w.recorder.0.lock().unwrap().mic_access = MicAccess::Denied;
    s.poll_permissions();
    s.on_hotkey("record");
    click(&mut s, 400, 300);
    assert_eq!(w.recorder.0.lock().unwrap().mic_requests, 1, "거부 상태에서는 다시 요청하지 않음");
    assert!(!s.state().recording.mic_on);
    assert!(s.recording_active());
    assert_eq!(w.last_island().unwrap().text, "마이크 권한이 필요해요");
    s.stop_recording();

    // 4) 허용되었지만 장치 연결 해제·시작 실패로 어댑터가 mic_active=Some(false) 반환 → 안내 섬 + 영상만 녹화 계속
    {
        let mut r = w.recorder.0.lock().unwrap();
        r.mic_access = MicAccess::Granted;
        r.mic_active_override = Some(false);
    }
    s.poll_permissions();
    s.on_hotkey("record");
    click(&mut s, 400, 300);
    assert!(!s.state().recording.mic_on);
    assert!(s.recording_active());
    let unavailable = w.last_island().unwrap();
    assert_eq!(unavailable.text, "마이크를 찾지 못했어요");
    assert_eq!(unavailable.detail.as_deref(), Some("영상만 녹화해요"));
    s.stop_recording();
}

#[test]
fn 창_추적_녹화_꺾쇠_이동_숨김_및_미지원_어댑터() {
    let w = FakeWorld::new();
    let mut s = service(&w);

    // 어댑터에서 위치가 아직 오지 않은 동안에는 꺾쇠를 표시하지 않는다.
    s.on_hotkey("record");
    s.capture_input(CaptureInput::Move { x: 420, y: 320 });
    click(&mut s, 420, 320);
    s.tick();
    assert!(w.notifier.0.lock().unwrap().record_frames.is_empty());

    // 창 위치가 오면 꺾쇠 표시 → 중복은 무시 → 이동/크기 변경 → 최소화(None) → 복원
    let r1 = PhysRect::new(100, 100, 1200, 800);
    let r2 = PhysRect::new(240, 180, 900, 600);
    w.recorder.0.lock().unwrap().window_rect = Some(Some(r1));
    s.tick();
    w.recorder.0.lock().unwrap().window_rect = Some(Some(r1));
    s.tick();
    w.recorder.0.lock().unwrap().window_rect = Some(Some(r2));
    s.tick();
    w.recorder.0.lock().unwrap().window_rect = Some(None);
    s.tick();
    w.recorder.0.lock().unwrap().window_rect = Some(None);
    s.tick();
    w.recorder.0.lock().unwrap().window_rect = Some(Some(r1));
    s.tick();
    assert_eq!(w.notifier.0.lock().unwrap().record_frames, vec![Some(r1), Some(r2), None, Some(r1)]);

    // 중지 뒤에는 무시
    s.stop_recording();
    s.on_tracked_window_rect(Some(r2));
    assert_eq!(w.notifier.0.lock().unwrap().record_frames.len(), 4);
}

#[test]
fn 잠금_절전_자동중지_사유_섬은_풀림_재개때_다시_표시한다() {
    for (ev, resume_ev, reason) in [
        (SystemEvent::Lock, SystemEvent::Unlock, "화면 잠김"),
        (SystemEvent::Suspend, SystemEvent::Resume, "절전 전환"),
    ] {
        let w = FakeWorld::new();
        let mut s = service(&w);
        s.on_hotkey("record");
        click(&mut s, 400, 300);
        s.on_system_event(ev);
        assert!(!s.recording_active(), "{ev:?}");
        let immediate = w.last_island().unwrap();
        assert_eq!(immediate.kind, IslandKind::Result);
        assert!(immediate.detail.as_deref().is_some_and(|d| d.starts_with(reason)), "{:?}", immediate.detail);

        // 잠금 해제·절전 복귀 시 같은 사유 섬을 4초 동안 다시 띄운다.
        s.on_system_event(resume_ev);
        let resumed = w.last_island().unwrap();
        assert_eq!(resumed.kind, IslandKind::Result);
        assert_eq!(resumed.duration_ms, Some(4000));
        assert!(resumed.detail.as_deref().is_some_and(|d| d.starts_with(reason)), "{:?}", resumed.detail);

        // 두 번째 복귀 이벤트에서는 중복으로 띄우지 않는다.
        let count_before = w.islands().len();
        s.on_system_event(resume_ev);
        assert_eq!(w.islands().len(), count_before);
    }
}

#[test]
fn f2_모드별_결과_전용폴더_제자리변형_다른이름저장_꺼짐설정을_검증한다() {
    use serde_json::json;

    // 1) F2 quickMode = "screen" + quickResult = "save" + quickFolder 상속 vs 전용 경로
    let w = FakeWorld::new();
    let mut s = service(&w);
    assert!(s.update_setting("output.folder", &json!("D:\\Cap\\Default")).ok);
    assert!(s.update_setting("capture.quickResult", &json!("save")).ok);
    // quickFolder 비움 → output.folder 상속
    s.on_hotkey("window");
    assert!(w.desk.0.lock().unwrap().images.is_empty());
    assert_eq!(w.desk.0.lock().unwrap().saved.len(), 1);
    assert_eq!(w.desk.0.lock().unwrap().saved[0].0, "D:\\Cap\\Default");
    let toast = w.last_capture_toast().unwrap();
    assert_eq!(toast.kind, CaptureToastKind::Save);
    assert_eq!(toast.source, CaptureToastSource::QuickScreen);
    assert_eq!(toast.target_folder, "D:\\Cap\\Default");
    assert!(!toast.morphed);

    // 카드 내 [클립보드에 복사] → 제자리 변형(Both, morphed: true)
    s.copy_last();
    assert_eq!(w.desk.0.lock().unwrap().images.len(), 1);
    let morphed_copy = w.last_capture_toast().unwrap();
    assert_eq!(morphed_copy.kind, CaptureToastKind::Both);
    assert!(morphed_copy.morphed);

    // quickFolder 별도 지정 + quickMode = "active" + fallback handle 지원
    assert!(s.update_setting("capture.quickFolder", &json!("D:\\Cap\\Quick")).ok);
    assert!(s.update_setting("capture.quickMode", &json!("active")).ok);
    assert!(s.update_setting("capture.quickResult", &json!("copy")).ok);
    w.screen.0.lock().unwrap().window_shots.insert(1, shot(320, 200, 180));
    s.trigger_quick_capture(Some(1));
    let active_toast = w.last_capture_toast().unwrap();
    assert_eq!((active_toast.kind, active_toast.source, active_toast.width, active_toast.height), (CaptureToastKind::Copy, CaptureToastSource::ActiveWindow, 320, 200));
    assert_eq!(active_toast.target_folder, "D:\\Cap\\Quick");

    // 카드 내 [파일로 저장] → quickFolder로 저장 후 제자리 변형
    s.save_last();
    assert_eq!(w.desk.0.lock().unwrap().saved.last().map(|v| v.0.as_str()), Some("D:\\Cap\\Quick"));
    let morphed_save = w.last_capture_toast().unwrap();
    assert_eq!(morphed_save.kind, CaptureToastKind::Both);
    assert!(morphed_save.morphed);

    // 2) 일회성 [다른 위치…] 저장은 설정 폴더를 건드리지 않는다
    assert!(s.update_setting("capture.quickMode", &json!("screen")).ok);
    s.on_hotkey("window");
    let suggestion = s.last_save_suggestion().unwrap();
    assert_eq!(suggestion.0, "D:\\Cap\\Quick");
    assert!(suggestion.1.ends_with(".png"));
    s.save_last_to_path("E:\\OneOff\\custom_shot.png");
    assert_eq!(s.settings().str("output.folder"), "D:\\Cap\\Default");
    assert_eq!(s.settings().str("capture.quickFolder"), "D:\\Cap\\Quick");
    assert_eq!(s.last_saved_path().as_deref(), Some("E:\\OneOff\\custom_shot.png"));
    let oneoff_toast = w.last_capture_toast().unwrap();
    assert_eq!(oneoff_toast.kind, CaptureToastKind::Both);
    assert!(oneoff_toast.morphed);
    assert_eq!(oneoff_toast.target_folder, "E:\\OneOff");
    assert_eq!(oneoff_toast.saved_name.as_deref(), Some("custom_shot.png"));

    // 3) 시스템 사건·새 모드 진입 시 프리뷰 카드 닫힘
    s.on_system_event(SystemEvent::Lock);
    assert_eq!(w.capture_toast_events().last().unwrap(), &None);

    // 4) toastDuration = "off"면 성공 프리뷰는 억제하지만, 오류는 상단 섬으로 반드시 알린다
    assert!(s.update_setting("capture.toastDuration", &json!("off")).ok);
    let toasts_before = w.capture_toast_events().len();
    s.on_hotkey("window");
    assert_eq!(w.capture_toast_events().len(), toasts_before, "off일 때는 성공 토스트 없음");
    w.desk.0.lock().unwrap().clipboard_locked = true;
    s.on_hotkey("window");
    assert_eq!((w.last_island().unwrap().kind, w.last_island().unwrap().text.as_str()), (IslandKind::Problem, "복사하지 못했어요"));
}

#[test]
fn f2_연속_캡처는_토스트를_제자리에서_갱신하고_셔터플래시와_찰칵소리를_실행한다() {
    use serde_json::json;

    let w = FakeWorld::new();
    colored_frames(&w);
    w.probe.0.lock().unwrap().foreground = Some(1);
    w.screen.0.lock().unwrap().window_shots.insert(1, shot(300, 200, 150));
    let mut s = service(&w);

    // 1) F1 영역 캡처 완료: 잔상(flash=false) + 토스트, sound=false → 0회
    s.on_hotkey("region");
    click(&mut s, 400, 300);
    s.capture_input(CaptureInput::Command { name: "copy".into() });
    assert_eq!(w.notifier.0.lock().unwrap().shutter_sounds, 0);
    assert_eq!(w.overlay.0.lock().unwrap().afterimages.len(), 1);
    assert!(!w.overlay.0.lock().unwrap().afterimages[0].2, "F1은 일반 잔상");
    let first_toast = w.last_capture_toast().unwrap();

    // 2) F1 뒤 F2(screen) 즉시 실행: 중간에 None(닫힘) 없이 새 토스트 + 셔터 플래시 + 캐시 해제 + sound 켜면 재생
    assert!(s.update_setting("capture.sound", &json!(true)).ok);
    let cancels_before = w.overlay.0.lock().unwrap().afterimage_cancels;
    s.on_hotkey("window");
    let toasts = w.capture_toast_events();
    assert!(!toasts.iter().any(|t| t.is_none()), "F2 직전 불필요한 None 토스트가 없어야 함: {toasts:?}");
    let second_toast = w.last_capture_toast().unwrap();
    assert!(second_toast.id > first_toast.id);
    assert_eq!(second_toast.source, CaptureToastSource::QuickScreen);
    assert_eq!(w.overlay.0.lock().unwrap().afterimage_cancels, cancels_before + 1);
    assert_eq!(w.overlay.0.lock().unwrap().afterimages.len(), 2);
    assert!(w.overlay.0.lock().unwrap().afterimages[1].2, "F2 screen은 셔터 플래시");
    assert_eq!(w.screen.0.lock().unwrap().cached_clears, 1);
    assert_eq!(w.notifier.0.lock().unwrap().shutter_sounds, 1);

    // 3) 구 id로 clear_capture_toast를 불러도 최신 토스트를 지우지 않는다
    s.clear_capture_toast(Some(first_toast.id));
    assert!(s.last_save_suggestion().is_some());
    s.save_last();
    let morphed_toast = w.last_capture_toast().unwrap();
    assert!(morphed_toast.morphed, "모핑에서는 찰칵 소리 추가 안 함");
    assert_eq!(w.notifier.0.lock().unwrap().shutter_sounds, 1);

    // 4) F2(active) 및 Shift+F1도 셔터 플래시 + 찰칵 소리
    s.capture_active_window();
    assert!(w.overlay.0.lock().unwrap().afterimages.last().unwrap().2);
    assert_eq!(w.notifier.0.lock().unwrap().shutter_sounds, 2);

    s.capture_last_range();
    assert!(w.overlay.0.lock().unwrap().afterimages.last().unwrap().2);
    assert_eq!(w.screen.0.lock().unwrap().cached_clears, 2);
    assert_eq!(w.notifier.0.lock().unwrap().shutter_sounds, 3);

    // 5) 핀 고정 성공 시에도 찰칵 소리 1회
    s.on_hotkey("region");
    click(&mut s, 400, 300);
    s.capture_input(CaptureInput::Command { name: "pin".into() });
    assert_eq!(w.notifier.0.lock().unwrap().shutter_sounds, 4);

    // 6) 판서(Draw) 중 Shift+F1 / F2 active 호출 시 판서 모드를 끝내고 즉시 캡처한다
    s.on_hotkey("draw");
    assert!(matches!(s.mode(), Mode::Draw { .. }));
    s.capture_last_range();
    assert_eq!(s.mode(), Mode::Idle);
    s.on_hotkey("draw");
    assert!(matches!(s.mode(), Mode::Draw { .. }));
    s.capture_active_window();
    assert_eq!(s.mode(), Mode::Idle);

    // 7) 최신 id로 clear_capture_toast 호출 뒤에는 dismiss_capture_toast가 None을 추가 발행하지 않는다
    let current_id = w.last_capture_toast().unwrap().id;
    let count_before = w.capture_toast_events().len();
    s.clear_capture_toast(Some(current_id));
    s.dismiss_capture_toast();
    assert_eq!(w.capture_toast_events().len(), count_before);
}

#[test]
fn 활성_창_캡처에서_화면_기록_권한_없음은_권한_안내를_띄운다() {
    let w = FakeWorld::new();
    w.probe.0.lock().unwrap().foreground = Some(1);
    w.screen.0.lock().unwrap().window_shots.insert(1, Err(format!("{NO_SCREEN_PERMISSION}: denied")));
    let mut s = service(&w);
    s.capture_active_window();
    let island = w.last_island().unwrap();
    assert_eq!((island.kind, island.text.as_str()), (IslandKind::Problem, "화면 기록 권한이 필요해요"));
}

#[test]
fn f2_창_고르기는_단일_표면_배치_move_batch와_gesture_입력을_누락하지_않는다() {
    use ink_app::capture::MoveSample;
    let w = FakeWorld::new();
    w.screen.0.lock().unwrap().window_shots.insert(1, shot(120, 80, 200));
    let mut s = service(&w);
    assert!(s.update_setting("capture.quickMode", &serde_json::json!("pick")).ok);
    assert_eq!(s.on_hotkey("window"), HotkeyOutcome::Captured);
    // 창 밖으로 MoveBatch → 강조 해제
    s.capture_input(CaptureInput::MoveBatch {
        session: None,
        gesture_id: None,
        samples: vec![MoveSample { x: 1500, y: 950, alt: Some(false), shift: Some(false), seq: Some(1) }],
    });
    assert_eq!(w.overlay.0.lock().unwrap().highlights.last().copied().flatten(), None);
    // 창 안으로 MoveBatch → 다시 강조
    s.capture_input(CaptureInput::MoveBatch {
        session: None,
        gesture_id: None,
        samples: vec![MoveSample { x: 400, y: 300, alt: Some(false), shift: Some(false), seq: Some(2) }],
    });
    assert_eq!(w.overlay.0.lock().unwrap().highlights.last().copied().flatten(), Some(WIN));
    // GestureDown / GestureUp(좌클릭)으로 창 캡처 완료
    s.capture_input(CaptureInput::GestureDown { x: 400, y: 300, button: 0, alt: Some(false), shift: Some(false), seq: Some(3), gesture_id: Some(1) });
    s.capture_input(CaptureInput::GestureUp { x: 400, y: 300, button: 0, alt: Some(false), shift: Some(false), seq: Some(4), gesture_id: Some(1), tail_moves: vec![] });
    assert_eq!(s.mode(), Mode::Idle);
    assert_eq!(w.screen.0.lock().unwrap().window_captures, vec![1]);
}

#[test]
fn 녹화_저장_시_날짜_하위폴더_설정이_keep_file_in에_반영된다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    assert!(s.update_setting("output.folder", &serde_json::json!("/rec")).ok);
    assert!(s.update_setting("output.dateSubfolder", &serde_json::json!(true)).ok);
    s.on_hotkey("record");
    click(&mut s, 400, 300);
    s.stop_recording();
    let b = w.recorder.0.lock().unwrap();
    assert_eq!(b.kept.len(), 1);
    assert_eq!(b.kept[0].1, "/rec/2026-03-04", "날짜 하위 폴더 포함");
}

#[test]
fn 종료는_녹화를_한_번_저장하고_단축키를_거둔다() {
    use ink_app::{HotkeyError, HotkeyRegistry};
    use ink_platform_fake::{FakeHotkeys, FakeRecorder};
    use std::sync::atomic::{AtomicBool, Ordering};

    struct ObservedKeys {
        keys: FakeHotkeys,
        recorder: FakeRecorder,
        exiting: Arc<AtomicBool>,
    }
    impl HotkeyRegistry for ObservedKeys {
        fn register(&mut self, id: &str, accel: &str) -> Result<(), HotkeyError> {
            self.keys.register(id, accel)
        }
        fn unregister(&mut self, accel: &str) {
            if self.exiting.load(Ordering::Relaxed) {
                assert_eq!(self.recorder.0.lock().unwrap().kept.len(), 1, "키를 해제하기 전에 녹화 파일을 저장한다");
            }
            self.keys.unregister(accel);
        }
    }
    let w = FakeWorld::new();
    let exiting = Arc::new(AtomicBool::new(false));
    let mut ports = w.ports();
    ports.hotkeys = Box::new(ObservedKeys { keys: w.hotkeys.clone(), recorder: w.recorder.clone(), exiting: exiting.clone() });
    let mut s = InkService::new(ports, Platform::Win, "test");
    s.start();
    w.install_recorder(&mut s);
    s.on_hotkey("record");
    click(&mut s, 400, 300);
    assert!(s.recording_active());
    s.on_hotkey("draw");
    assert!(matches!(s.mode(), Mode::Draw { .. }));
    exiting.store(true, Ordering::Relaxed);
    s.shutdown();
    s.shutdown();
    assert_eq!(w.recorder.0.lock().unwrap().stopped, 1);
    assert_eq!(w.recorder.0.lock().unwrap().kept.len(), 1);
    assert_eq!(w.registered_count(), 0);
    assert_eq!(s.mode(), Mode::Idle);
}

#[test]
fn starting_중_f3_연타_버리기_종료_잠금_동시_주입() {
    use ink_platform_fake::{wait_rec_gate_entered, RecGateGuard};
    use std::sync::{Condvar, Mutex};

    let wait_done = |s: &mut InkService| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while s.has_pending_record_work() && std::time::Instant::now() < deadline {
            s.poll_record_worker();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        s.poll_record_worker();
        assert!(!s.has_pending_record_work(), "워커 작업이 3초 내에 끝나야 한다");
    };

    // 1) Starting 중 F3 연타 + 버리기 → 중복 시작 0, 빈 핸들 stop 0, 늦은 시작 0
    {
        let w = FakeWorld::new();
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let entered = Arc::new((Mutex::new(false), Condvar::new()));
        {
            let mut b = w.recorder.0.lock().unwrap();
            b.start_gate = Some(gate.clone());
            b.start_gate_entered = Some(entered.clone());
        }
        let mut s = service(&w);
        let gate_guard = RecGateGuard(gate);
        s.set_record_async(true);
        s.on_hotkey("record");
        click(&mut s, 400, 300);
        assert_eq!(s.state().recording.phase, ink_domain::recording::RecPhase::Starting);
        assert!(
            wait_rec_gate_entered(&entered, std::time::Duration::from_secs(5)),
            "start()가 게이트에 진입해야 한다"
        );

        // F3 연타(toggle/stop), 버리기 주입
        for _ in 0..5 {
            s.on_hotkey("record");
        }
        s.discard_recording();
        gate_guard.release();
        wait_done(&mut s);

        let b = w.recorder.0.lock().unwrap();
        assert_eq!(b.duplicate_starts, 0, "중복 start가 발생하면 안 된다");
        assert_eq!(b.empty_handle_stops, 0, "Starting 중 빈 핸들 stop 호출이 없어야 한다");
        assert_eq!(b.aborted, 0, "F3 중지 예약 후 discard_recording은 무시되고 파일을 삭제하면 안 된다");
        assert_eq!(b.stopped, 1);
        assert_eq!(b.kept.len(), 1);
        assert!(!b.active, "취소된 세션이 늦게 활성화되면 안 된다");
        drop(b);
        assert!(!s.recording_active());
        assert_eq!(s.state().recording.phase, ink_domain::recording::RecPhase::Idle);
    }

    // 2) Starting 중 SystemEvent::Lock → 늦은 시작 0, 빈 핸들 0, 저장 1
    {
        let w = FakeWorld::new();
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let entered = Arc::new((Mutex::new(false), Condvar::new()));
        {
            let mut b = w.recorder.0.lock().unwrap();
            b.start_gate = Some(gate.clone());
            b.start_gate_entered = Some(entered.clone());
        }
        let mut s = service(&w);
        let gate_guard = RecGateGuard(gate);
        s.set_record_async(true);
        s.on_hotkey("record");
        click(&mut s, 400, 300);
        assert!(
            wait_rec_gate_entered(&entered, std::time::Duration::from_secs(5)),
            "start()가 게이트에 진입해야 한다"
        );
        s.on_system_event(SystemEvent::Lock);
        gate_guard.release();
        wait_done(&mut s);

        let b = w.recorder.0.lock().unwrap();
        assert_eq!(b.duplicate_starts, 0);
        assert_eq!(b.empty_handle_stops, 0);
        assert_eq!(b.aborted, 0);
        assert_eq!(b.stopped, 1);
        assert_eq!(b.kept.len(), 1);
        assert!(!b.active);
        drop(b);
        assert!(!s.recording_active());
        assert_eq!(s.state().recording.phase, ink_domain::recording::RecPhase::Idle);
    }

    // 3) Starting 중 shutdown() → 빈 핸들 0, 늦은 시작 0, 저장 1
    {
        let w = FakeWorld::new();
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let entered = Arc::new((Mutex::new(false), Condvar::new()));
        {
            let mut b = w.recorder.0.lock().unwrap();
            b.start_gate = Some(gate.clone());
            b.start_gate_entered = Some(entered.clone());
        }
        let mut s = service(&w);
        let _gate_guard = RecGateGuard(gate.clone());
        s.set_record_async(true);
        s.on_hotkey("record");
        click(&mut s, 400, 300);
        assert!(
            wait_rec_gate_entered(&entered, std::time::Duration::from_secs(5)),
            "start()가 게이트에 진입해야 한다"
        );
        // 별도 스레드에서 게이트를 열어 shutdown()의 제한 대기 안에 완료되게 한다
        let gate_rel = gate;
        let t = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(30));
            let (lock, cv) = &*gate_rel;
            *lock.lock().unwrap() = true;
            cv.notify_all();
        });
        s.shutdown();
        t.join().unwrap();
        let b = w.recorder.0.lock().unwrap();
        assert_eq!(b.duplicate_starts, 0);
        assert_eq!(b.empty_handle_stops, 0);
        assert_eq!(b.aborted, 0);
        assert_eq!(b.stopped, 1);
        assert_eq!(b.kept.len(), 1);
        assert!(!b.active);
    }
}

#[test]
fn 녹화중_및_finalizing중_종료는_mp4_마무리를_정확히_한번_수행한다() {
    use std::sync::{Condvar, Mutex};

    let wait_done = |s: &mut InkService| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while s.has_pending_record_work() && std::time::Instant::now() < deadline {
            s.poll_record_worker();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        s.poll_record_worker();
        assert!(!s.has_pending_record_work());
    };

    // 1) Recording 중 shutdown() → MP4 마무리 1회
    {
        let w = FakeWorld::new();
        let mut s = service(&w);
        s.set_record_async(true);
        s.on_hotkey("record");
        click(&mut s, 400, 300);
        wait_done(&mut s);
        assert_eq!(s.state().recording.phase, ink_domain::recording::RecPhase::Recording);

        s.shutdown();
        let b = w.recorder.0.lock().unwrap();
        assert_eq!(b.stopped, 1);
        assert_eq!(b.kept.len(), 1);
        assert_eq!(b.empty_handle_stops, 0);
    }

    // 2) Finalizing 중(stop_gate 대기 중) shutdown() → 중복 stop 없이 기존 마무리 완료 대기
    {
        let w = FakeWorld::new();
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        w.recorder.0.lock().unwrap().stop_gate = Some(gate.clone());
        let mut s = service(&w);
        s.set_record_async(true);
        s.on_hotkey("record");
        click(&mut s, 400, 300);
        wait_done(&mut s);

        s.stop_recording();
        assert_eq!(s.state().recording.phase, ink_domain::recording::RecPhase::Finalizing);
        let gate_rel = gate.clone();
        let t = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(30));
            let (lock, cv) = &*gate_rel;
            *lock.lock().unwrap() = true;
            cv.notify_all();
        });
        s.shutdown();
        t.join().unwrap();

        let b = w.recorder.0.lock().unwrap();
        assert_eq!(b.stopped, 1);
        assert_eq!(b.kept.len(), 1);
        assert_eq!(b.empty_handle_stops, 0);
        drop(b);
        assert_eq!(s.state().recording.phase, ink_domain::recording::RecPhase::Idle);
    }
}

#[test]
fn finalizing_중_잠금화면_완료시_pending_resume_island_보관() {
    use std::sync::{Condvar, Mutex};

    let w = FakeWorld::new();
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    w.recorder.0.lock().unwrap().stop_gate = Some(gate.clone());
    let mut s = service(&w);
    s.set_record_async(true);
    s.on_hotkey("record");
    click(&mut s, 400, 300);

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while s.has_pending_record_work() && std::time::Instant::now() < deadline {
        s.poll_record_worker();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(s.state().recording.phase, ink_domain::recording::RecPhase::Recording);

    s.stop_recording();
    assert_eq!(s.state().recording.phase, ink_domain::recording::RecPhase::Finalizing);
    // Finalizing 중에 화면이 잠김
    s.on_system_event(SystemEvent::Lock);

    let (lock, cv) = &*gate;
    *lock.lock().unwrap() = true;
    cv.notify_all();

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while s.has_pending_record_work() && std::time::Instant::now() < deadline {
        s.poll_record_worker();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    s.poll_record_worker();
    assert_eq!(s.state().recording.phase, ink_domain::recording::RecPhase::Idle);

    // 잠금 해제 시 pending_resume_island가 4초 동안 다시 떠야 한다
    s.on_system_event(SystemEvent::Unlock);
    let resumed = w.last_island().unwrap();
    assert_eq!(resumed.kind, IslandKind::Result);
    assert_eq!(resumed.duration_ms, Some(4000));
}

#[test]
fn first_hint_done은_사용자_undo_이력을_지우지_않는다() {
    use std::sync::{Condvar, Mutex};

    let w = FakeWorld::new();
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    w.recorder.0.lock().unwrap().start_gate = Some(gate.clone());
    let mut s = service(&w);
    s.set_record_async(true);
    assert!(!s.settings().bool("record.firstHintDone"));

    // 1) 녹화 Starting 개시
    s.on_hotkey("record");
    click(&mut s, 400, 300);
    assert_eq!(s.state().recording.phase, ink_domain::recording::RecPhase::Starting);

    // 2) 비동기 Starting 동안 사용자가 설정을 변경해 undo 이력을 쌓는다
    assert!(s.update_setting("record.fps", &serde_json::json!(60)).ok);
    assert!(s.can_undo());

    // 3) 녹화 시작 완료(firstHintDone 내부 갱신)가 사용자 undo 이력을 지우면 안 된다
    let (lock, cv) = &*gate;
    *lock.lock().unwrap() = true;
    cv.notify_all();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while s.has_pending_record_work() && std::time::Instant::now() < deadline {
        s.poll_record_worker();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    s.poll_record_worker();
    assert!(s.settings().bool("record.firstHintDone"));
    assert!(s.can_undo(), "firstHintDone 내부 갱신 뒤에도 사용자 undo 이력이 남아 있어야 한다");
    assert!(s.undo().ok);
    assert_eq!(s.settings().get("record.fps").and_then(|v| v.as_u64()), Some(30));
}

#[test]
fn 쓰는_중_임시파일은_남은_녹화_복구_제안에_잡히지_않는다() {
    use ink_domain::recording::Leftover;
    use std::sync::{Condvar, Mutex};

    let w = FakeWorld::new();
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    w.recorder.0.lock().unwrap().start_gate = Some(gate.clone());
    let mut s = service(&w);
    s.set_record_async(true);
    s.on_hotkey("record");
    click(&mut s, 400, 300);
    let in_flight = s.active_recording_temp_path().expect("Starting 중 임시 파일 경로가 예약되어야 한다");

    // 같은 경로가 leftover 목록으로 보고되더라도 복구 목록에서 제외되어야 한다
    let stray = "T:/tmp/shookshok/rec-999.mp4".to_string();
    w.recorder.0.lock().unwrap().leftovers = vec![
        Leftover { path: in_flight.to_string_lossy().into_owned(), bytes: 1024, playable: false },
        Leftover { path: stray.clone(), bytes: 2048, playable: true },
    ];
    let filtered = s.filter_leftovers(w.recorder.0.lock().unwrap().leftovers.clone());
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].path, stray);

    let (lock, cv) = &*gate;
    *lock.lock().unwrap() = true;
    cv.notify_all();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while s.has_pending_record_work() && std::time::Instant::now() < deadline {
        s.poll_record_worker();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// setup.rs `start_ticker`와 같은 규칙으로 도는 티커 흉내: 기한이 없으면(`None`) 깨움 채널만 기다리며 잠들고,
/// 기한이 되면 `tick()`을 부른다. `limit` 안에 `done`이 참이 되면 true.
fn run_ticker(s: &mut InkService, rx: &std::sync::mpsc::Receiver<()>, limit: std::time::Duration, done: impl Fn(&InkService) -> bool) -> bool {
    use std::time::Instant;
    let end = Instant::now() + limit;
    let mut deadline: Option<Instant> = None;
    loop {
        if done(s) {
            return true;
        }
        let now = Instant::now();
        if now >= end {
            return false;
        }
        let Some(delay) = s.next_tick_delay() else {
            deadline = None;
            // 휴면: 워커·상태 알림이 깨울 때까지(시험은 제한 시간까지만)
            let _ = rx.recv_timeout(end - now);
            continue;
        };
        let due = deadline.unwrap_or(now + delay).min(now + delay);
        deadline = Some(due);
        if due > now && rx.recv_timeout(due - now).is_ok() {
            continue;
        }
        deadline = None;
        if s.next_tick_delay().is_some() {
            s.tick();
        }
    }
}

#[test]
fn 티커가_휴면이어도_워커_완료가_깨워_녹화_시작과_잠금_중지를_바로_반영한다() {
    use ink_domain::recording::RecPhase;
    use std::sync::{mpsc, Condvar, Mutex};
    use std::time::Duration;

    let open = |g: &Arc<(Mutex<bool>, Condvar)>| {
        let (lock, cv) = &**g;
        *lock.lock().unwrap() = true;
        cv.notify_all();
    };
    let drain = |rx: &mpsc::Receiver<()>| while rx.try_recv().is_ok() {};

    let w = FakeWorld::new();
    let start_gate = Arc::new((Mutex::new(false), Condvar::new()));
    let stop_gate = Arc::new((Mutex::new(false), Condvar::new()));
    {
        let mut b = w.recorder.0.lock().unwrap();
        b.start_gate = Some(start_gate.clone());
        b.stop_gate = Some(stop_gate.clone());
    }
    let mut s = service(&w);
    // 실제 앱처럼 티커 깨움을 끼우면 녹화 워커 모드가 켜진다
    let (wake, rx) = mpsc::sync_channel(1);
    s.set_tick_waker(wake);

    // 1) 시작: 워커가 인코더 기동(start)에 멈춘 동안은 Starting, 끝나면 깨워서 기한 없이 Recording으로
    s.on_hotkey("record");
    click(&mut s, 400, 300);
    assert_eq!(s.state().recording.phase, RecPhase::Starting);
    assert!(s.next_tick_delay().is_some(), "시작 중에는 티커가 살아 있어야 한다");
    drain(&rx);
    let waiter = s.record_waiter().expect("시작 작업 대기 핸들");
    open(&start_gate);
    assert!(waiter.wait_timeout(Duration::from_secs(3)), "시작 작업이 끝나야 한다");
    assert!(rx.recv_timeout(Duration::from_secs(1)).is_ok(), "워커는 완료 때 티커를 깨워야 한다");
    assert_eq!(s.next_tick_delay(), Some(Duration::ZERO), "완료 결과는 기다리지 않고 바로 반영한다");
    assert!(run_ticker(&mut s, &rx, Duration::from_secs(3), |s| s.state().recording.phase == RecPhase::Recording));
    assert!(s.recording_active());

    // 2) 화면 잠금(외부 경로 — 단축키처럼 따로 기다려 주는 폴링이 없다): 마무리 동안 루프를 살려 두고,
    //    마무리가 끝나면 워커가 깨워 다음 틱을 기다리지 않고 Idle·저장으로
    s.on_system_event(SystemEvent::Lock);
    assert_eq!(s.state().recording.phase, RecPhase::Finalizing);
    assert!(!s.recording_active());
    assert!(s.has_pending_record_work());
    assert!(s.next_tick_delay().is_some(), "마무리 워커가 일하는 동안 티커가 잠들면 결과를 못 거둔다");
    drain(&rx);
    let waiter = s.record_waiter().expect("마무리 작업 대기 핸들");
    open(&stop_gate);
    assert!(waiter.wait_timeout(Duration::from_secs(3)), "마무리 작업이 끝나야 한다");
    assert!(rx.recv_timeout(Duration::from_secs(1)).is_ok(), "워커는 완료 때 티커를 깨워야 한다");
    assert_eq!(s.next_tick_delay(), Some(Duration::ZERO));
    assert!(run_ticker(&mut s, &rx, Duration::from_secs(3), |s| s.state().recording.phase == RecPhase::Idle));
    assert!(!s.has_pending_record_work());
    assert!(!s.has_ready_async_work());
    let b = w.recorder.0.lock().unwrap();
    assert_eq!(b.stopped, 1, "마무리는 정확히 한 번");
    assert_eq!(b.kept.len(), 1, "잠금으로 멈춘 녹화도 저장된다");
    assert_eq!(b.empty_handle_stops, 0);
}

#[test]
fn 녹화_워커_완료가_여럿_쌓여도_한_번에_하나씩_반영하고_티커를_깨운다() {
    use ink_domain::geometry::PhysRect;
    use ink_domain::recording::{Leftover, RecPhase, RecTarget};
    use std::sync::{mpsc, Condvar, Mutex};
    use std::time::Duration;

    let w = FakeWorld::new();
    let layout = w.screen.0.lock().unwrap().layout.clone();
    let start_gate = Arc::new((Mutex::new(false), Condvar::new()));
    {
        let mut b = w.recorder.0.lock().unwrap();
        b.start_gate = Some(start_gate.clone());
        b.leftovers = vec![Leftover {
            path: "T:/tmp/shookshok/rec-101.mp4".into(),
            bytes: 2048,
            playable: true,
        }];
    }
    let mut s = service(&w);
    let (wake, rx) = mpsc::sync_channel(1);
    s.set_tick_waker(wake);
    w.install_recorder(&mut s);

    // 1) 녹화 시작(게이트에서 대기) + 남은 녹화 정리를 연속 투입해 두 작업을 워커에 쌓는다.
    s.start_recording(RecTarget::Monitor { monitor_id: 0, rect: PhysRect::new(0, 0, 1920, 1080) }, &layout);
    s.recover_leftovers(false);
    let waiter = s.record_waiter().expect("두 번째 작업 대기 핸들");

    {
        let (lock, cv) = &*start_gate;
        *lock.lock().unwrap() = true;
        cv.notify_all();
    }
    assert!(waiter.wait_timeout(Duration::from_secs(3)), "두 작업이 워커에서 모두 끝나야 한다");
    // 워커가 두 결과를 모두 채널에 올릴 시간
    let deadline = std::time::Instant::now() + Duration::from_secs(1);
    while !s.has_ready_async_work() && std::time::Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(1));
    }
    while rx.try_recv().is_ok() {}

    // 2) 첫 번째 poll_record_worker 호출은 1건만 반영하고, 남은 건이 있으므로 티커를 다시 깨워야 한다.
    assert!(s.poll_record_worker());
    assert_eq!(s.state().recording.phase, RecPhase::Recording);
    assert!(s.has_pending_record_work(), "두 번째 완료 건은 다음 턴을 위해 남아 있어야 한다");
    assert!(s.has_ready_async_work(), "남은 완료 건이 아직 소비되지 않았어야 한다");
    assert!(rx.try_recv().is_ok(), "남은 완료 건을 이어 처리하도록 티커를 깨워야 한다");

    // 3) 두 번째 호출로 나머지 1건까지 모두 정리된다.
    assert!(s.poll_record_worker());
    assert!(!s.has_pending_record_work());
    assert!(!s.has_ready_async_work());
}

#[test]
fn 종료시_녹화_마무리가_지연되어도_설정_flush_예산이_보장된다() {
    use ink_app::{Loaded, SettingsStore, StoreError, StoreLocation};
    use ink_domain::geometry::PhysRect;
    use ink_domain::recording::RecTarget;
    use ink_domain::shortcuts::Platform;
    use ink_store::{JsonFileStore, StoreWorker};
    use serde_json::{json, Value};
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    struct SlowStore {
        inner: JsonFileStore,
        write_delay: Duration,
    }
    impl SettingsStore for SlowStore {
        fn load(&mut self) -> Loaded {
            self.inner.load()
        }
        fn save_section(&mut self, name: &str, data: &Value) -> Result<(), StoreError> {
            std::thread::sleep(self.write_delay);
            self.inner.save_section(name, data)
        }
        fn location(&self) -> StoreLocation {
            self.inner.location()
        }
    }

    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("shookshok-shutdown-budget-{}-{nanos}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let w = FakeWorld::new();
    let layout = w.screen.0.lock().unwrap().layout.clone();
    w.recorder.0.lock().unwrap().keep_delay = Duration::from_millis(4_600);

    let (store_worker, store_handle) = StoreWorker::new(Box::new(SlowStore {
        inner: JsonFileStore::new(&dir, false),
        write_delay: Duration::from_millis(700),
    }));
    let mut ports = w.ports();
    ports.store = Box::new(store_worker);
    let mut s = InkService::new(ports, Platform::Win, "test");
    s.start();
    s.update_setting("record.firstHintDone", &json!(true));
    w.install_recorder(&mut s);
    s.set_record_async(true);

    s.start_recording(RecTarget::Monitor { monitor_id: 0, rect: PhysRect::new(0, 0, 1920, 1080) }, &layout);
    let dl = Instant::now() + Duration::from_secs(3);
    while s.has_pending_record_work() && Instant::now() < dl {
        s.poll_record_worker();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(s.recording_active());

    // 종료 직전 설정 변경(비동기 저장 큐에 700 ms 쓰기 지연으로 대기)
    assert!(s.update_setting("draw.width", &json!(12)).ok);

    let t0 = Instant::now();
    s.shutdown();
    let flushed = store_handle.flush_timeout(Duration::from_millis(1_500)) && !store_handle.has_unsaved();
    let total_elapsed = t0.elapsed();
    store_handle.flush_and_join();

    assert!(flushed, "설정 flush가 제한 시간 내에 완료되어야 한다");
    assert!(
        total_elapsed <= Duration::from_millis(4_500),
        "녹화 마무리 지연 중에도 종료+설정 flush가 5초 워치독 예산(4.5s 이내)을 지켜야 한다: {total_elapsed:?}"
    );

    let reloaded = JsonFileStore::new(&dir, false).load();
    let file = reloaded.file.expect("설정 파일이 디스크에 저장되어 있어야 한다");
    assert_eq!(file.pointer("/sections/settings/data/values/draw.width"), Some(&json!(12)));

    drop(s);
    let _ = std::fs::remove_dir_all(&dir);
}

#[derive(Clone, Default)]
struct TelemetryLog(Arc<std::sync::Mutex<Vec<ink_app::ports::TelemetryEvent>>>);

impl ink_app::ports::TelemetrySink for TelemetryLog {
    fn record(&self, event: ink_app::ports::TelemetryEvent) {
        self.0.lock().unwrap().push(event);
    }
}

fn wait_record_async_idle(s: &mut InkService) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while s.has_pending_record_work() && std::time::Instant::now() < deadline {
        s.poll_record_worker();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    s.poll_record_worker();
    assert!(!s.has_pending_record_work(), "비동기 녹화 워커가 3초 내에 끝나야 한다");
}

#[test]
fn 비동기_녹화_인코더_실패시_문제_섬을_띄우고_discarded로_기록하지_않는다() {
    use ink_domain::recording::RecPhase;

    let w = FakeWorld::new();
    let telemetry = TelemetryLog::default();
    let mut s = service(&w);
    s.set_telemetry(Arc::new(telemetry.clone()));
    s.set_record_async(true);
    s.update_setting("record.firstHintDone", &serde_json::json!(true));

    // 1) 인코더 실패(REC_ENCODER_FAILED)로 자동 중단
    s.on_hotkey("record");
    click(&mut s, 400, 300);
    wait_record_async_idle(&mut s);
    assert_eq!(s.state().recording.phase, RecPhase::Recording);

    w.recorder.0.lock().unwrap().failure = Some(format!("{}: init", ink_app::REC_ENCODER_FAILED));
    let t0 = s.clock_ms();
    s.tick_at(t0 + 250);
    wait_record_async_idle(&mut s);
    assert_eq!(s.state().recording.phase, RecPhase::Idle);
    assert_eq!(s.mode(), Mode::Idle);

    let last = w.last_island().expect("인코더 실패 안내 섬이 떠야 한다");
    assert_eq!(last.kind, IslandKind::Problem);
    assert_eq!(last.text, "녹화를 시작하지 못했어요");

    let events = telemetry.0.lock().unwrap().clone();
    assert!(
        events.iter().any(|e| {
            e.name == "app_error"
                && e.props.get("area").and_then(|v| v.as_str()) == Some("record")
                && e.props.get("code").and_then(|v| v.as_str()) == Some("encoder_failed")
        }),
        "encoder_failed 오류 통계가 기록되어야 한다: {events:?}"
    );
    assert!(
        !events.iter().any(|e| e.name == "record_discarded"),
        "인코더 실패를 record_discarded로 기록하면 안 된다: {events:?}"
    );

    // 2) 대조: 사용자가 직접 버리기(discard_recording)는 info 섬 + record_discarded 기록
    telemetry.0.lock().unwrap().clear();
    s.on_hotkey("record");
    click(&mut s, 400, 300);
    wait_record_async_idle(&mut s);
    s.discard_recording();
    wait_record_async_idle(&mut s);
    let last = w.last_island().expect("버리기 안내 섬이 떠야 한다");
    assert_eq!(last.kind, IslandKind::Info);
    assert_eq!(last.text, "녹화를 버렸어요");
    assert!(
        telemetry.0.lock().unwrap().iter().any(|e| e.name == "record_discarded"),
        "사용자 버리기에는 record_discarded가 기록되어야 한다"
    );
}

#[test]
fn 비동기_녹화_결과_반영_전수_단축키_잠금_절전_디스플레이_자동중지() {
    use ink_domain::recording::RecPhase;

    // 1) 단축키(F3) 종료
    {
        let w = FakeWorld::new();
        let telemetry = TelemetryLog::default();
        let mut s = service(&w);
        s.set_telemetry(Arc::new(telemetry.clone()));
        s.set_record_async(true);
        s.update_setting("record.firstHintDone", &serde_json::json!(true));

        s.on_hotkey("record");
        click(&mut s, 400, 300);
        wait_record_async_idle(&mut s);
        assert_eq!(s.state().recording.phase, RecPhase::Recording);

        s.on_hotkey("record");
        wait_record_async_idle(&mut s);
        assert_eq!(s.state().recording.phase, RecPhase::Idle);
        assert_eq!(w.recorder.0.lock().unwrap().kept.len(), 1);
        let last = w.last_island().unwrap();
        assert_eq!(last.kind, IslandKind::Result);
        assert_eq!(last.text, "사진 폴더에 저장했어요");
        assert!(telemetry.0.lock().unwrap().iter().any(|e| {
            e.name == "record_finished" && e.props.get("stop_reason").and_then(|v| v.as_str()) == Some("user")
        }));
    }

    // 2) 화면 잠금(Lock/Unlock) 및 절전(Suspend/Resume) 자동 중지 + 복귀 사유 섬
    for (stop_ev, resume_ev, expected_reason) in [
        (SystemEvent::Lock, SystemEvent::Unlock, "화면 잠김"),
        (SystemEvent::Suspend, SystemEvent::Resume, "절전 전환"),
    ] {
        let w = FakeWorld::new();
        let mut s = service(&w);
        s.set_record_async(true);
        s.update_setting("record.firstHintDone", &serde_json::json!(true));

        s.on_hotkey("record");
        click(&mut s, 400, 300);
        wait_record_async_idle(&mut s);

        s.on_system_event(stop_ev);
        wait_record_async_idle(&mut s);
        assert_eq!(s.state().recording.phase, RecPhase::Idle);
        assert_eq!(w.recorder.0.lock().unwrap().kept.len(), 1);
        let stopped_island = w.last_island().unwrap();
        assert_eq!(stopped_island.kind, IslandKind::Result);
        assert!(stopped_island.detail.as_deref().unwrap_or("").contains(expected_reason));

        s.on_system_event(resume_ev);
        let resumed = w.last_island().unwrap();
        assert_eq!(resumed.kind, IslandKind::Result);
        assert_eq!(resumed.duration_ms, Some(4000));
        assert!(resumed.detail.as_deref().unwrap_or("").contains(expected_reason));
    }

    // 3) 디스플레이 변경: 녹화 모니터 유지 시 계속, 사라지면 자동 중지 + 사유 섬
    {
        let w = FakeWorld::new();
        let mut s = service(&w);
        s.set_record_async(true);
        s.update_setting("record.firstHintDone", &serde_json::json!(true));

        s.on_hotkey("record");
        click(&mut s, 400, 300);
        wait_record_async_idle(&mut s);

        // 같은 모니터 경계 유지 → 녹화 지속
        s.on_system_event(SystemEvent::DisplayChange);
        assert_eq!(s.state().recording.phase, RecPhase::Recording);
        assert_eq!(w.recorder.0.lock().unwrap().stopped, 0);

        // 녹화하던 모니터 제거 → 자동 중지 + 사유 문구
        w.screen.0.lock().unwrap().layout = MonitorLayout::new(vec![Monitor {
            id: 2,
            bounds: PhysRect::new(2000, 0, 1920, 1080),
            work: PhysRect::new(2000, 0, 1920, 1040),
            scale: 1.0,
            primary: true,
        }]);
        s.on_system_event(SystemEvent::DisplayChange);
        wait_record_async_idle(&mut s);
        assert_eq!(s.state().recording.phase, RecPhase::Idle);
        assert_eq!(w.recorder.0.lock().unwrap().kept.len(), 1);
        let last = w.last_island().unwrap();
        assert_eq!(last.kind, IslandKind::Result);
        assert!(last.detail.as_deref().unwrap_or("").contains("화면이 바뀜"));
    }

    // 4) 창 닫힘(REC_WINDOW_CLOSED) 및 정체(Stalled) 자동 중지
    for (failure_msg, expected_reason) in [
        (format!("{REC_WINDOW_CLOSED}: closed"), "창 닫힘"),
        ("stalled".to_string(), "녹화 중단"),
    ] {
        let w = FakeWorld::new();
        let mut s = service(&w);
        s.set_record_async(true);
        s.update_setting("record.firstHintDone", &serde_json::json!(true));

        s.on_hotkey("record");
        click(&mut s, 400, 300);
        wait_record_async_idle(&mut s);

        w.recorder.0.lock().unwrap().failure = Some(failure_msg);
        let t0 = s.clock_ms();
        s.tick_at(t0 + 250);
        wait_record_async_idle(&mut s);
        assert_eq!(s.state().recording.phase, RecPhase::Idle);
        let last = w.last_island().unwrap();
        assert_eq!(last.kind, IslandKind::Result);
        assert!(last.detail.as_deref().unwrap_or("").contains(expected_reason));
    }
}

#[test]
fn 비동기_남은_녹화_복구와_첫_녹화_안내를_정확히_반영한다() {
    // 1) 남은 녹화 복구: 부분 실패 + 중복 호출 차단 + keep=false 삭제
    {
        let w = FakeWorld::new();
        {
            let mut b = w.recorder.0.lock().unwrap();
            b.keep_delay = std::time::Duration::from_millis(30);
            b.fallback_dir = Some("/Pictures/Recovered".into());
            b.leftovers = vec![
                Leftover { path: "T:/tmp/shookshok/rec-1.mp4".into(), bytes: 1024, playable: true },
                Leftover { path: "T:/tmp/shookshok/rec-2.mp4".into(), bytes: 2048, playable: true },
            ];
            b.fail_keep_paths.insert("T:/tmp/shookshok/rec-2.mp4".into());
        }
        let mut s = service(&w);
        s.set_record_async(true);
        // keep_delay가 있는 상태에서 첫 요청 중 중복 recover_leftovers 호출은 무시되어야 한다.
        s.recover_leftovers(true);
        s.recover_leftovers(true);
        wait_record_async_idle(&mut s);

        let b = w.recorder.0.lock().unwrap();
        assert_eq!(b.kept.len(), 1, "성공 1건만 kept에 반영되어야 한다");
        drop(b);
        let last = w.last_island().unwrap();
        assert_eq!(last.kind, IslandKind::Result);
        assert_eq!(last.text, "녹화를 저장했어요");
        assert_eq!(last.detail.as_deref(), Some("1개는 옮기지 못했어요"));

        assert_eq!(
            s.last_saved_island_path().as_deref(),
            Some("/Pictures/Recovered/Shookshok_2026-03-04_1.mp4")
        );

        // 삭제 복구(keep = false)
        w.recorder.0.lock().unwrap().leftovers = vec![
            Leftover { path: "T:/tmp/shookshok/rec-3.mp4".into(), bytes: 512, playable: false },
        ];
        let mut s2 = service(&w);
        s2.set_record_async(true);
        s2.recover_leftovers(false);
        wait_record_async_idle(&mut s2);
        assert_eq!(w.recorder.0.lock().unwrap().deleted, vec!["T:/tmp/shookshok/rec-3.mp4".to_string()]);
        assert_eq!(w.last_island().unwrap().text, "저장 못 한 녹화를 지웠어요");
    }

    // 2) 첫 녹화 안내(firstHint) → 완료 뒤 두 번째 비동기 녹화에서는 일반 녹화 섬 표시
    {
        let w = FakeWorld::new();
        let mut s = service(&w);
        s.set_record_async(true);
        assert!(!s.settings().bool("record.firstHintDone"));

        s.on_hotkey("record");
        click(&mut s, 400, 300);
        wait_record_async_idle(&mut s);
        assert!(s.settings().bool("record.firstHintDone"));
        assert!(w.islands().iter().any(|ev| ev.text == "그리기도 녹화 · 안내는 제외"));

        s.stop_recording();
        wait_record_async_idle(&mut s);

        let before = w.islands().len();
        s.on_hotkey("record");
        click(&mut s, 400, 300);
        wait_record_async_idle(&mut s);
        let new_islands = &w.islands()[before..];
        assert!(new_islands.iter().any(|ev| ev.text == "녹화 중"));
        assert!(!new_islands.iter().any(|ev| ev.text == "그리기도 녹화 · 안내는 제외"));
    }
}

#[test]
fn 시작_완료_직후_poll전_중지_버리기_잠금시_녹화가_멈추고_저장_또는_폐기된다() {
    use ink_domain::recording::RecPhase;
    use std::time::Duration;

    // (a) F3 중지 → Finalizing 상태에서 뒤늦게 Started가 도착해도 정확히 한 번 StopAndKeep 예약
    {
        let w = FakeWorld::new();
        let mut s = service(&w);
        s.set_record_async(true);
        s.update_setting("record.firstHintDone", &serde_json::json!(true));

        s.on_hotkey("record");
        click(&mut s, 400, 300);
        let waiter = s.record_waiter().expect("시작 작업 대기 핸들");
        assert!(waiter.wait_timeout(Duration::from_secs(3)), "워커의 Start가 끝나야 한다");
        // poll_record_worker() 직전에 F3 중지
        s.on_hotkey("record");
        assert_eq!(s.state().recording.phase, RecPhase::Finalizing);
        assert!(s.poll_record_worker(), "Started 결과를 꺼내 마무리 예약을 걸어야 한다");
        wait_record_async_idle(&mut s);

        assert_eq!(s.state().recording.phase, RecPhase::Idle);
        {
            let b = w.recorder.0.lock().unwrap();
            assert!(!b.active, "실제 녹화가 멈춰 있어야 한다");
            assert_eq!(b.stopped, 1, "마무리가 정확히 한 번 실행되어야 한다");
            assert_eq!(b.kept.len(), 1, "녹화 파일이 저장되어야 한다");
            assert_eq!(b.empty_handle_stops, 0);
        }

        // 이후 새 녹화가 정상 시작되어야 한다
        s.on_hotkey("record");
        click(&mut s, 400, 300);
        wait_record_async_idle(&mut s);
        assert_eq!(s.state().recording.phase, RecPhase::Recording);
        s.stop_recording();
        wait_record_async_idle(&mut s);
    }

    // (b) 버리기 → Finalizing 상태에서 Started 도착 시 정확히 한 번 Abort 예약
    {
        let w = FakeWorld::new();
        let mut s = service(&w);
        s.set_record_async(true);
        s.update_setting("record.firstHintDone", &serde_json::json!(true));

        s.on_hotkey("record");
        click(&mut s, 400, 300);
        let waiter = s.record_waiter().expect("시작 작업 대기 핸들");
        assert!(waiter.wait_timeout(Duration::from_secs(3)));
        s.discard_recording();
        assert_eq!(s.state().recording.phase, RecPhase::Finalizing);
        assert!(s.poll_record_worker());
        wait_record_async_idle(&mut s);

        assert_eq!(s.state().recording.phase, RecPhase::Idle);
        let b = w.recorder.0.lock().unwrap();
        assert!(!b.active, "버리기 후 실제 녹화가 멈춰 있어야 한다");
        assert_eq!(b.aborted, 1, "폐기가 정확히 한 번 실행되어야 한다");
        assert!(b.kept.is_empty());
        drop(b);
        let last = w.last_island().unwrap();
        assert_eq!(last.kind, IslandKind::Info);
        assert_eq!(last.text, "녹화를 버렸어요");
    }

    // (c) 화면 잠금 → Finalizing 상태에서 Started 도착 시 잠금 사유로 저장 예약
    {
        let w = FakeWorld::new();
        let mut s = service(&w);
        s.set_record_async(true);
        s.update_setting("record.firstHintDone", &serde_json::json!(true));

        s.on_hotkey("record");
        click(&mut s, 400, 300);
        let waiter = s.record_waiter().expect("시작 작업 대기 핸들");
        assert!(waiter.wait_timeout(Duration::from_secs(3)));
        s.on_system_event(SystemEvent::Lock);
        assert_eq!(s.state().recording.phase, RecPhase::Finalizing);
        assert!(s.poll_record_worker());
        wait_record_async_idle(&mut s);

        assert_eq!(s.state().recording.phase, RecPhase::Idle);
        let b = w.recorder.0.lock().unwrap();
        assert!(!b.active);
        assert_eq!(b.stopped, 1);
        assert_eq!(b.kept.len(), 1);
        drop(b);
        let last = w.last_island().unwrap();
        assert_eq!(last.kind, IslandKind::Result);
        assert!(last.detail.as_deref().unwrap_or("").contains("화면 잠김"));
    }
}

#[test]
fn 시작_대기중_버리기_또는_잠금후_시작실패시_시작실패_대신_취소사유를_반영한다() {
    use ink_domain::recording::RecPhase;
    use std::sync::{Condvar, Mutex};
    use std::time::Duration;

    let open = |g: &Arc<(Mutex<bool>, Condvar)>| {
        *g.0.lock().unwrap() = true;
        g.1.notify_all();
    };

    // (a) Starting 대기 중 버리기 → 이후 start() 실패 반환 시 '녹화를 버렸어요' + record_discarded
    {
        let w = FakeWorld::new();
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        {
            let mut b = w.recorder.0.lock().unwrap();
            b.start_gate = Some(gate.clone());
            b.fail_start = Some("init failed".into());
        }
        let telemetry = TelemetryLog::default();
        let mut s = service(&w);
        s.set_telemetry(Arc::new(telemetry.clone()));
        s.set_record_async(true);

        s.on_hotkey("record");
        click(&mut s, 400, 300);
        assert_eq!(s.state().recording.phase, RecPhase::Starting);

        s.discard_recording();
        assert_eq!(s.state().recording.phase, RecPhase::Finalizing);
        open(&gate);
        wait_record_async_idle(&mut s);

        assert_eq!(s.state().recording.phase, RecPhase::Idle);
        let last = w.last_island().expect("취소 안내 섬이 떠야 한다");
        assert_eq!(last.kind, IslandKind::Info);
        assert_eq!(last.text, "녹화를 버렸어요");
        let events = telemetry.0.lock().unwrap().clone();
        assert!(events.iter().any(|e| e.name == "record_discarded"));
        assert!(!events.iter().any(|e| e.name == "app_error"));
    }

    // (b) Starting 대기 중 화면 잠금 → 이후 start() 실패 반환 시 '화면 잠김' 안내
    {
        let w = FakeWorld::new();
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        {
            let mut b = w.recorder.0.lock().unwrap();
            b.start_gate = Some(gate.clone());
            b.fail_start = Some("init failed".into());
        }
        let mut s = service(&w);
        s.set_record_async(true);

        s.on_hotkey("record");
        click(&mut s, 400, 300);
        assert_eq!(s.state().recording.phase, RecPhase::Starting);

        s.on_system_event(SystemEvent::Lock);
        assert_eq!(s.state().recording.phase, RecPhase::Finalizing);
        open(&gate);
        assert!(s.record_waiter().unwrap().wait_timeout(Duration::from_secs(3)));
        wait_record_async_idle(&mut s);

        assert_eq!(s.state().recording.phase, RecPhase::Idle);
        let last = w.last_island().expect("잠금 안내 섬이 떠야 한다");
        assert_eq!(last.kind, IslandKind::Info);
        assert_eq!(last.text, "화면 잠김");
    }
}

#[test]
fn 녹화_워커_패닉시_세션을_정리하고_임시파일을_보존하며_다음_녹화가_재개된다() {
    use ink_domain::recording::RecPhase;
    use std::time::Duration;

    // 1) Start 작업 중 워커 패닉 → 대기자 해제, Idle 복구, Problem 섬 발행, 이후 워커 재생성으로 정상 녹화
    {
        let w = FakeWorld::new();
        w.recorder.0.lock().unwrap().panic_on_start = true;
        let mut s = service(&w);
        s.set_record_async(true);
        s.update_setting("record.firstHintDone", &serde_json::json!(true));

        s.on_hotkey("record");
        click(&mut s, 400, 300);
        assert_eq!(s.state().recording.phase, RecPhase::Starting);
        let waiter = s.record_waiter().expect("시작 작업 대기 핸들");
        assert!(waiter.wait_timeout(Duration::from_secs(3)), "패닉으로 워커가 종료되어도 대기자가 깨어나야 한다");
        wait_record_async_idle(&mut s);
        assert_eq!(s.state().recording.phase, RecPhase::Idle);
        assert!(!s.has_pending_record_work());
        assert!(!s.has_ready_async_work());
        let last = w.last_island().expect("시작 실패 안내 섬이 떠야 한다");
        assert_eq!(last.kind, IslandKind::Problem);

        w.recorder.0.lock().unwrap().panic_on_start = false;
        s.on_hotkey("record");
        click(&mut s, 400, 300);
        wait_record_async_idle(&mut s);
        assert_eq!(s.state().recording.phase, RecPhase::Recording, "워커를 다시 띄워 새 녹화가 되어야 한다");
        s.stop_recording();
        wait_record_async_idle(&mut s);
        assert_eq!(s.state().recording.phase, RecPhase::Idle);
    }

    // 2) StopAndKeep 작업 중 워커 패닉 → 임시 파일 보존(삭제 금지), Idle 복구, 마무리 실패 안내 후 다음 녹화 가능
    {
        let w = FakeWorld::new();
        let mut s = service(&w);
        s.set_record_async(true);
        s.update_setting("record.firstHintDone", &serde_json::json!(true));

        s.on_hotkey("record");
        click(&mut s, 400, 300);
        wait_record_async_idle(&mut s);
        assert_eq!(s.state().recording.phase, RecPhase::Recording);
        let temp_path = s.active_recording_temp_path().expect("임시 파일 경로");
        let temp_key = temp_path.to_string_lossy().into_owned();

        w.recorder.0.lock().unwrap().panic_on_stop = true;
        s.stop_recording();
        assert_eq!(s.state().recording.phase, RecPhase::Finalizing);
        let waiter = s.record_waiter().expect("마무리 작업 대기 핸들");
        assert!(waiter.wait_timeout(Duration::from_secs(3)), "패닉으로 워커가 종료되어도 대기자가 깨어나야 한다");
        assert!(s.poll_record_worker(), "단절 시 세션을 정리해야 한다");
        assert_eq!(s.state().recording.phase, RecPhase::Idle);
        wait_record_async_idle(&mut s);
        assert!(!s.has_pending_record_work());
        assert!(!s.has_ready_async_work());
        {
            let b = w.recorder.0.lock().unwrap();
            assert!(!b.deleted.contains(&temp_key), "워커 패닉 시 임시 파일을 지우면 안 된다");
            assert!(b.temp_files.contains_key(&temp_key), "임시 파일이 복구 가능하게 남아 있어야 한다");
        }
        let last = w.last_island().expect("마무리 실패 안내 섬이 떠야 한다");
        assert_eq!(last.kind, IslandKind::Problem);
        assert_eq!(last.text, "녹화를 마무리하지 못했어요");

        {
            let mut b = w.recorder.0.lock().unwrap();
            b.panic_on_stop = false;
        }
        let layout = w.screen.0.lock().unwrap().layout.clone();
        s.start_recording(RecTarget::Window { handle: 1, rect: WIN }, &layout);
        wait_record_async_idle(&mut s);
        assert_eq!(s.state().recording.phase, RecPhase::Recording, "수동 초기화 없이도 실제 어댑터가 정상화되어 다음 녹화가 시작되어야 한다");

        // 새 녹화 중 정기 틱이 통계·창 이동·실패를 정상적으로 읽을 수 있어야 한다(Mutex poison 전파 방지).
        {
            let mut b = w.recorder.0.lock().unwrap();
            b.bytes = 42_000;
            b.window_rect = Some(Some(ink_domain::geometry::PhysRect::new(10, 20, 400, 300)));
        }
        let effects = s.tick_deferred().expect("정기 틱이 창 이동 효과를 반환해야 한다");
        assert_eq!(effects.record_frame, Some(Some(ink_domain::geometry::PhysRect::new(10, 20, 400, 300))));
        assert_eq!(s.state().recording.bytes, 42_000);
        s.apply_record_effects(effects);

        w.recorder.0.lock().unwrap().failure = Some(ink_app::REC_WINDOW_CLOSED.into());
        let effects = s.tick_deferred();
        if let Some(eff) = effects {
            s.apply_record_effects(eff);
        }
        assert_eq!(s.state().recording.phase, RecPhase::Finalizing, "재시작된 녹화에서도 정기 틱이 실패를 감지해야 한다");
        wait_record_async_idle(&mut s);
        assert_eq!(s.state().recording.phase, RecPhase::Idle);
        assert_eq!(w.recorder.0.lock().unwrap().kept.len(), 1);
    }
}

#[test]
fn 녹화_워커_생성_실패시_starting에_고착되지_않고_복구된다() {
    use ink_domain::geometry::PhysRect;
    use ink_domain::recording::{RecPhase, RecTarget};

    let w = FakeWorld::new();
    let layout = w.screen.0.lock().unwrap().layout.clone();
    let mut s = service(&w);
    s.set_record_async(true);
    s.update_setting("record.firstHintDone", &serde_json::json!(true));

    s.simulate_record_worker_spawn_failure(true);
    s.start_recording(RecTarget::Monitor { monitor_id: 0, rect: PhysRect::new(0, 0, 1920, 1080) }, &layout);

    assert_eq!(s.state().recording.phase, RecPhase::Idle, "워커 생성 실패 시 Starting에 고착되면 안 된다");
    assert!(!s.has_pending_record_work());
    let last = w.last_island().expect("실패 안내 섬이 떠야 한다");
    assert_eq!(last.kind, IslandKind::Problem);

    // 생성 가능 상태로 돌아오면 정상 녹화 시작
    s.simulate_record_worker_spawn_failure(false);
    s.start_recording(RecTarget::Monitor { monitor_id: 0, rect: PhysRect::new(0, 0, 1920, 1080) }, &layout);
    wait_record_async_idle(&mut s);
    assert_eq!(s.state().recording.phase, RecPhase::Recording);
    s.stop_recording();
    wait_record_async_idle(&mut s);
    assert_eq!(s.state().recording.phase, RecPhase::Idle);
}

#[test]
fn 정기_틱_녹화_완료_알림은_서비스_잠금_밖에서_발행된다() {
    use ink_app::{InkState, IslandEvent, Notifier};
    use ink_domain::recording::RecPhase;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Mutex, TryLockError};
    use std::time::Duration;

    #[derive(Clone)]
    struct LockCheckingNotifier {
        inner: ink_platform_fake::RecordingNotifier,
        svc_ref: Arc<Mutex<Option<Arc<Mutex<InkService>>>>>,
        locked_during_notify: Arc<AtomicUsize>,
    }

    impl LockCheckingNotifier {
        fn check_unlocked(&self) {
            if let Some(svc) = self.svc_ref.lock().unwrap().as_ref() {
                if matches!(svc.try_lock(), Err(TryLockError::WouldBlock)) {
                    self.locked_during_notify.fetch_add(1, Ordering::SeqCst);
                }
            }
        }
    }

    impl Notifier for LockCheckingNotifier {
        fn state(&self, state: &InkState) {
            self.check_unlocked();
            self.inner.state(state);
        }
        fn island(&self, event: &IslandEvent) {
            self.check_unlocked();
            self.inner.island(event);
        }
        fn capture(&self, view: &ink_app::CaptureView) {
            self.inner.capture(view);
        }
        fn draw(&self, session: &ink_app::DrawSession) {
            self.inner.draw(session);
        }
        fn zoom(&self, state: Option<&ink_app::LiveZoomState>) {
            self.inner.zoom(state);
        }
        fn record_frame(&self, rect: Option<PhysRect>) {
            self.check_unlocked();
            self.inner.record_frame(rect);
        }
    }

    let w = FakeWorld::new();
    let svc_ref: Arc<Mutex<Option<Arc<Mutex<InkService>>>>> = Arc::new(Mutex::new(None));
    let locked_during_notify = Arc::new(AtomicUsize::new(0));
    let notifier = LockCheckingNotifier {
        inner: w.notifier.clone(),
        svc_ref: svc_ref.clone(),
        locked_during_notify: locked_during_notify.clone(),
    };

    let mut ports = w.ports();
    ports.notifier = Box::new(notifier.clone());
    let mut s = InkService::new(ports, Platform::Win, "test");
    s.start();
    w.install_recorder(&mut s);
    s.set_record_async(true);
    s.update_setting("record.firstHintDone", &serde_json::json!(true));
    let svc = Arc::new(Mutex::new(s));
    *svc_ref.lock().unwrap() = Some(svc.clone());

    {
        let mut g = svc.lock().unwrap();
        g.on_hotkey("record");
        click(&mut g, 400, 300);
    }
    loop {
        let waiter = svc.lock().unwrap().record_waiter();
        if let Some(waiter) = waiter {
            assert!(waiter.wait_timeout(Duration::from_secs(3)));
        }
        let mut g = svc.lock().unwrap();
        if !g.poll_record_worker() && !g.has_pending_record_work() {
            break;
        }
    }
    assert_eq!(svc.lock().unwrap().state().recording.phase, RecPhase::Recording);

    // 화면 잠금으로 자동 중지 → 정기 틱(tick_deferred)이 완료를 거두기 직전 상태
    {
        let mut g = svc.lock().unwrap();
        g.on_system_event(SystemEvent::Lock);
        assert_eq!(g.state().recording.phase, RecPhase::Finalizing);
    }
    let waiter = svc.lock().unwrap().record_waiter().expect("마무리 작업 대기 핸들");
    assert!(waiter.wait_timeout(Duration::from_secs(3)));

    locked_during_notify.store(0, Ordering::SeqCst);
    let (effects, snapshot) = {
        let mut g = svc.lock().unwrap();
        let effects = g.tick_deferred();
        let snapshot = effects.as_ref().filter(|e| e.emit_state).map(|_| g.state());
        (effects, snapshot)
    };
    assert_eq!(
        locked_during_notify.load(Ordering::SeqCst),
        0,
        "tick_deferred는 Ink 잠금을 쥔 채 상태·섬 알림을 발행하면 안 된다"
    );
    let effects = effects.expect("정기 틱이 녹화 마무리 완료 효과를 반환해야 한다");
    assert!(effects.emit_state);
    assert!(effects.islands.iter().any(|ev| ev.kind == IslandKind::Result && ev.detail.as_deref().unwrap_or("").contains("화면 잠김")));

    // 잠금 해제 뒤 알림 발행
    if let Some(ref st) = snapshot {
        notifier.state(st);
    }
    if let Some(rect) = effects.record_frame {
        notifier.record_frame(rect);
    }
    for ev in &effects.islands {
        notifier.island(ev);
    }
    assert_eq!(locked_during_notify.load(Ordering::SeqCst), 0);
    assert_eq!(svc.lock().unwrap().state().recording.phase, RecPhase::Idle);
    assert!(w.last_island().is_some_and(|ev| ev.kind == IslandKind::Result));
}

#[test]
fn starting중_종료시_시작완료후_마무리까지_연속_대기한다() {
    use ink_domain::geometry::PhysRect;
    use ink_domain::recording::{RecPhase, RecTarget};
    use std::time::Duration;

    let w = FakeWorld::new();
    let layout = w.screen.0.lock().unwrap().layout.clone();
    w.recorder.0.lock().unwrap().stop_delay = Duration::from_millis(80);
    let mut s = service(&w);
    s.set_record_async(true);
    s.update_setting("record.firstHintDone", &serde_json::json!(true));

    s.start_recording(RecTarget::Monitor { monitor_id: 0, rect: PhysRect::new(0, 0, 1920, 1080) }, &layout);
    assert_eq!(s.state().recording.phase, RecPhase::Starting);
    let start_waiter = s.record_waiter().expect("시작 작업 대기 핸들");
    assert!(start_waiter.wait_timeout(Duration::from_secs(3)));

    // 워커가 Started를 보냈지만 poll_record_worker()가 아직 거두기 전(Starting 상태)에 종료 요청
    s.shutdown_with_budget(Duration::from_secs(3));
    assert_eq!(s.state().recording.phase, RecPhase::Idle);
    assert!(!s.has_pending_record_work());
    let b = w.recorder.0.lock().unwrap();
    assert!(!b.active, "종료 후 실제 녹화가 멈춰 있어야 한다");
    assert_eq!(b.kept.len(), 1, "Starting 중 종료여도 시작 완료 뒤 마무리 저장까지 기다려야 한다");
}

#[test]
fn 워커_패닉_후_단절_미수거_상태에서_새_작업을_보내도_대기_카운터가_남지_않는다() {
    use ink_domain::recording::RecPhase;
    use std::time::Duration;

    let w = FakeWorld::new();
    let mut s = service(&w);
    s.set_record_async(true);
    s.update_setting("record.firstHintDone", &serde_json::json!(true));

    // F3 고르기 진입(RecJob::Prepare) 중 워커 스레드가 패닉해 채널이 닫힌 뒤,
    // poll_record_worker()가 단절을 수거하기 전에 바로 Start를 보낸다.
    w.recorder.0.lock().unwrap().panic_on_prepare = true;
    s.on_hotkey("record");
    let prep_waiter = s.record_waiter().expect("Prepare 작업 대기 핸들");
    assert!(prep_waiter.wait_timeout(Duration::from_secs(3)));

    w.recorder.0.lock().unwrap().panic_on_prepare = false;
    // poll_record_worker() 없이 바로 범위를 확정해 SendError(워커 교체) 분기를 타게 한다.
    click(&mut s, 400, 300);
    wait_record_async_idle(&mut s);
    assert_eq!(s.state().recording.phase, RecPhase::Recording);
    assert!(!s.has_pending_record_work(), "이전 Prepare 작업의 pending_jobs가 남으면 안 된다");

    s.stop_recording();
    wait_record_async_idle(&mut s);
    assert_eq!(s.state().recording.phase, RecPhase::Idle);
    assert!(!s.has_pending_record_work());
    assert!(!s.has_ready_async_work());
    assert_eq!(s.next_tick_delay(), None, "모든 비동기 작업이 끝나면 티커가 잠들어야 한다");
}

#[test]
fn 같은_틱에서_시작_완료와_즉시_실패가_겹치면_오래된_시작_안내와_프레임을_발행하지_않는다() {
    use ink_domain::geometry::PhysRect;
    use ink_domain::recording::{RecPhase, RecTarget};
    use std::time::Duration;

    let w = FakeWorld::new();
    let mut s = service(&w);
    s.set_record_async(true);
    s.update_setting("record.firstHintDone", &serde_json::json!(true));

    // 창 추적 녹화 시작 → 워커가 Started 완료를 보냈지만 아직 틱이 수거하지 않은 상태
    s.start_recording(
        RecTarget::Window { handle: 1, rect: PhysRect::new(100, 100, 640, 480) },
        &w.screen.0.lock().unwrap().layout.clone(),
    );
    assert!(s.record_waiter().unwrap().wait_timeout(Duration::from_secs(3)));

    // 같은 틱 안에서 곧바로 창 이동 + 인코더 실패가 관측된 상황
    {
        let mut b = w.recorder.0.lock().unwrap();
        b.window_rect = Some(Some(PhysRect::new(120, 140, 640, 480)));
        b.failure = Some(ink_app::REC_ENCODER_FAILED.into());
    }
    let effects = s.tick_deferred().expect("실패 종료 효과가 있어야 한다");
    s.apply_record_effects(effects);
    assert_eq!(s.state().recording.phase, RecPhase::Finalizing);
    assert!(
        w.notifier.0.lock().unwrap().islands.iter().all(|ev| ev.kind != IslandKind::Mode),
        "같은 틱에서 Finalizing으로 끝났으면 앞선 녹화 중(Mode) 안내를 발행하면 안 된다"
    );
    assert!(
        w.notifier.0.lock().unwrap().record_frames.iter().all(|r| r.is_none()),
        "같은 틱에서 Finalizing으로 끝났으면 앞선 창 추적 프레임을 발행하면 안 된다"
    );
    wait_record_async_idle(&mut s);
    assert_eq!(s.state().recording.phase, RecPhase::Idle);

    // 2) REC_WINDOW_CLOSED (StopAndKeep -> Finalizing) 케이스도 동일하게 오래된 시작 안내·프레임 제거
    let w2 = FakeWorld::new();
    let mut s2 = service(&w2);
    s2.set_record_async(true);
    s2.update_setting("record.firstHintDone", &serde_json::json!(true));
    s2.start_recording(
        RecTarget::Window { handle: 1, rect: PhysRect::new(100, 100, 640, 480) },
        &w2.screen.0.lock().unwrap().layout.clone(),
    );
    assert!(s2.record_waiter().unwrap().wait_timeout(Duration::from_secs(3)));
    {
        let mut b = w2.recorder.0.lock().unwrap();
        b.window_rect = Some(Some(PhysRect::new(120, 140, 640, 480)));
        b.failure = Some(ink_app::REC_WINDOW_CLOSED.into());
    }
    let effects2 = s2.tick_deferred().expect("창 닫힘 마무리 효과가 있어야 한다");
    s2.apply_record_effects(effects2);
    assert_eq!(s2.state().recording.phase, RecPhase::Finalizing);
    assert!(
        w2.notifier.0.lock().unwrap().islands.iter().all(|ev| ev.kind != IslandKind::Mode),
        "같은 틱에서 창 닫힘 Finalizing 시 앞선 녹화 중(Mode) 안내를 발행하면 안 된다"
    );
    assert!(
        w2.notifier.0.lock().unwrap().record_frames.iter().all(|r| r.is_none()),
        "같은 틱에서 창 닫힘 Finalizing 시 앞선 창 추적 프레임을 발행하면 안 된다"
    );
    wait_record_async_idle(&mut s2);
    assert_eq!(s2.state().recording.phase, RecPhase::Idle);
}

#[test]
fn 종료_시작_후_완료_판정_전후_새_녹화와_복구_요청은_차단되고_보류_시만_재허용된다() {
    use ink_domain::recording::RecPhase;
    use ink_platform_fake::FAKE_TEMP_DIR;

    let w = FakeWorld::new();
    let layout = w.screen.0.lock().unwrap().layout.clone();
    w.recorder.0.lock().unwrap().leftovers.push(Leftover {
        path: format!("{FAKE_TEMP_DIR}/rec-leftover-shutdown.mp4"),
        bytes: 4096,
        playable: true,
    });
    let mut s = service(&w);
    s.set_record_async(true);
    s.update_setting("record.firstHintDone", &serde_json::json!(true));

    // 유휴 상태에서 종료 시작 (Completed 판정 직후 ~ complete_shutdown() 직전 구간 포함)
    assert!(s.begin_shutdown().is_none());

    s.start_recording(RecTarget::Monitor { monitor_id: 0, rect: PhysRect::new(0, 0, 1920, 1080) }, &layout);
    assert_eq!(s.state().recording.phase, RecPhase::Idle, "종료 중 start_recording은 차단되어야 한다");
    assert!(!s.has_pending_record_work());
    assert_eq!(w.recorder.0.lock().unwrap().started.len(), 0);

    s.toggle_record();
    assert_eq!(s.mode(), Mode::Idle, "종료 중 toggle_record는 차단되어야 한다");

    assert_eq!(s.on_hotkey("record"), HotkeyOutcome::Ignored, "종료 중 녹화 단축키는 무시되어야 한다");
    assert_eq!(s.mode(), Mode::Idle);

    s.start_capture(CaptureKind::Record);
    assert_eq!(s.mode(), Mode::Idle, "종료 중 start_capture(Record)는 차단되어야 한다");

    s.recover_leftovers(true);
    assert!(!s.has_pending_record_work(), "종료 중 남은 녹화 복구 요청은 차단되어야 한다");
    assert_eq!(w.recorder.0.lock().unwrap().kept.len(), 0);

    // 종료가 보류되어 cancel_shutdown()이 호출된 뒤에는 다시 녹화·복구가 허용된다
    s.cancel_shutdown();
    s.start_recording(RecTarget::Monitor { monitor_id: 0, rect: PhysRect::new(0, 0, 1920, 1080) }, &layout);
    wait_record_async_idle(&mut s);
    assert_eq!(s.state().recording.phase, RecPhase::Recording);
    s.stop_recording();
    wait_record_async_idle(&mut s);
    assert_eq!(s.state().recording.phase, RecPhase::Idle);
    assert_eq!(w.recorder.0.lock().unwrap().kept.len(), 1);
}

#[test]
fn stop_패닉_직후_단절_미수거_상태에서_recover_leftovers를_호출해도_finalizing에_고착되지_않는다() {
    use ink_domain::recording::RecPhase;
    use ink_platform_fake::FAKE_TEMP_DIR;
    use std::time::Duration;

    let w = FakeWorld::new();
    let layout = w.screen.0.lock().unwrap().layout.clone();
    let leftover_path = format!("{FAKE_TEMP_DIR}/rec-prev-unfinished.mp4");
    {
        let mut b = w.recorder.0.lock().unwrap();
        b.temp_files.insert(leftover_path.clone(), 2048);
        b.leftovers.push(Leftover { path: leftover_path.clone(), bytes: 2048, playable: true });
    }
    let mut s = service(&w);
    s.set_record_async(true);
    s.update_setting("record.firstHintDone", &serde_json::json!(true));

    // 1) 녹화 시작 -> Recording 진입
    s.start_recording(RecTarget::Monitor { monitor_id: 0, rect: PhysRect::new(0, 0, 1920, 1080) }, &layout);
    wait_record_async_idle(&mut s);
    assert_eq!(s.state().recording.phase, RecPhase::Recording);
    let session_temp = s.active_recording_temp_path().expect("진행 중 임시 경로가 있어야 한다");
    let session_temp_str = session_temp.to_string_lossy().into_owned();

    // 2) stop 중 패닉을 일으킨 뒤 record_waiter()로 워커 종료만 기다리고 poll_record_worker()는 호출하지 않는다.
    w.recorder.0.lock().unwrap().panic_on_stop = true;
    s.stop_recording();
    assert_eq!(s.state().recording.phase, RecPhase::Finalizing);
    assert!(s.record_waiter().expect("StopAndKeep 대기 핸들").wait_timeout(Duration::from_secs(3)));
    w.recorder.0.lock().unwrap().panic_on_stop = false;

    // 3) 단절 미수거 상태에서 곧바로 남은 녹화 복구를 요청해 SendError 분기를 탄다.
    s.recover_leftovers(true);
    wait_record_async_idle(&mut s);

    assert_eq!(s.state().recording.phase, RecPhase::Idle, "이전 StopAndKeep 세션의 Finalizing이 해제되어야 한다");
    assert!(!s.recording_busy());
    assert!(!s.has_pending_record_work());
    assert!(!s.has_ready_async_work());
    assert!(
        w.recorder.0.lock().unwrap().temp_files.contains_key(&session_temp_str),
        "패닉으로 중단된 이전 녹화 임시 파일은 다음 실행 복구를 위해 보존되어야 한다"
    );

    // 4) 이후 새 녹화 시작 및 사용자 종료가 막히지 않고 정상 완료된다.
    s.start_recording(RecTarget::Monitor { monitor_id: 0, rect: PhysRect::new(0, 0, 1920, 1080) }, &layout);
    wait_record_async_idle(&mut s);
    assert_eq!(s.state().recording.phase, RecPhase::Recording);
    assert!(s.begin_shutdown().is_some());
    while s.has_pending_record_work() || s.has_ready_record_work() {
        s.poll_record_worker();
        std::thread::sleep(Duration::from_millis(5));
    }
    s.complete_shutdown();
    assert_eq!(s.state().recording.phase, RecPhase::Idle);
}

#[test]
fn 수신_단절_복구_시_어댑터_초기화_완료까지_record_waiter가_추적한다() {
    use ink_domain::recording::RecPhase;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Condvar, Mutex};
    use std::time::Duration;

    let w = FakeWorld::new();
    let layout = w.screen.0.lock().unwrap().layout.clone();
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    w.recorder.0.lock().unwrap().reset_gate = Some(gate.clone());

    let factory_calls = Arc::new(AtomicUsize::new(0));
    let factory_calls_c = factory_calls.clone();
    let rec_book = w.recorder.clone();

    let mut s = service(&w);
    s.set_recorder_factory(move || {
        factory_calls_c.fetch_add(1, Ordering::SeqCst);
        Box::new(rec_book.clone())
    });
    s.set_record_async(true);
    s.update_setting("record.firstHintDone", &serde_json::json!(true));

    // 녹화 중 StopAndKeep 패닉
    s.start_recording(RecTarget::Monitor { monitor_id: 0, rect: PhysRect::new(0, 0, 1920, 1080) }, &layout);
    wait_record_async_idle(&mut s);
    w.recorder.0.lock().unwrap().panic_on_stop = true;
    s.stop_recording();
    assert!(s.record_waiter().expect("StopAndKeep 대기 핸들").wait_timeout(Duration::from_secs(3)));
    w.recorder.0.lock().unwrap().panic_on_stop = false;

    // 수신 단절 수거 -> 새 워커에서 어댑터 초기화(reset_preserving_temp + factory)가 시작되지만 gate로 대기 중
    assert!(s.poll_record_worker(), "수신 단절 복구 효과가 반환되어야 한다");
    assert_eq!(s.state().recording.phase, RecPhase::Idle);
    assert!(s.has_pending_record_work(), "어댑터 초기화 완료 전에는 pending_jobs가 남아야 한다");
    let reset_waiter = s.record_waiter().expect("어댑터 초기화 완료까지 RecordWaiter가 추적되어야 한다");

    // 초기화가 끝나기 전에는 종료 대기 핸들이 완료되지 않아야 한다
    let shutdown_waiter = s.begin_shutdown().expect("어댑터 초기화 중에는 종료 대기가 필요하다");
    assert!(!shutdown_waiter.wait_timeout(Duration::from_millis(60)), "어댑터 초기화 완료 전에 종료 완료가 되면 안 된다");

    // gate 해제 후 초기화와 팩토리 교체가 완료된다
    {
        let (lock, cv) = &*gate;
        *lock.lock().unwrap() = true;
        cv.notify_all();
    }
    assert!(reset_waiter.wait_timeout(Duration::from_secs(3)));
    assert!(shutdown_waiter.wait_timeout(Duration::from_secs(3)));
    wait_record_async_idle(&mut s);
    s.complete_shutdown();

    assert_eq!(w.recorder.0.lock().unwrap().resets, 1);
    assert_eq!(factory_calls.load(Ordering::SeqCst), 1);
    assert!(s.record_waiter().is_none());
    assert!(!s.has_pending_record_work());
}

#[test]
fn 녹화_도중_프레임이_기록된_뒤_오류가_나도_임시_파일을_삭제하지_않고_복구_대상으로_보존한다() {
    use ink_domain::recording::RecPhase;
    use std::time::Duration;

    let w = FakeWorld::new();
    let layout = w.screen.0.lock().unwrap().layout.clone();
    let mut s = service(&w);
    s.set_record_async(true);
    s.update_setting("record.firstHintDone", &serde_json::json!(true));

    s.on_hotkey("record");
    click(&mut s, 400, 300);
    wait_record_async_idle(&mut s);
    assert_eq!(s.state().recording.phase, RecPhase::Recording);
    let temp_key = s.active_recording_temp_path().unwrap().to_string_lossy().into_owned();

    // 이미 프레임을 쓰고 디스크에 조각이 기록된 상태
    {
        let mut b = w.recorder.0.lock().unwrap();
        b.elapsed_ms = 2_000;
        b.bytes = 65_536;
        b.temp_files.insert(temp_key.clone(), 65_536);
        b.failure = Some(format!("{}: WriteSample failed", ink_app::REC_ENCODER_FAILED));
        b.fail_stop = Some("writer failed mid-recording".into());
    }
    let t0 = s.clock_ms();
    s.tick_at(t0 + 250);
    wait_record_async_idle(&mut s);

    assert_eq!(s.state().recording.phase, RecPhase::Idle);
    assert_eq!(s.mode(), Mode::Idle);
    {
        let b = w.recorder.0.lock().unwrap();
        assert_eq!(b.aborted, 0, "이미 기록된 녹화 조각에 abort를 호출하면 안 된다");
        assert!(!b.deleted.contains(&temp_key), "기록된 임시 파일을 삭제하면 안 된다");
        assert!(b.temp_files.contains_key(&temp_key), "임시 파일이 보존되어야 한다");
    }
    let last = w.last_island().expect("마무리 실패 안내 섬이 떠야 한다");
    assert_eq!(last.kind, IslandKind::Problem);
    assert_eq!(last.text, "녹화를 마무리하지 못했어요");
    assert!(last.detail.as_deref().unwrap_or("").contains("다음에 켤 때 다시 저장해요"));

    // 대조: 0프레임/0바이트에서의 REC_ENCODER_FAILED는 기존대로 abort 처리
    let w2 = FakeWorld::new();
    let mut s2 = service(&w2);
    s2.set_record_async(true);
    s2.update_setting("record.firstHintDone", &serde_json::json!(true));
    s2.start_recording(RecTarget::Monitor { monitor_id: 0, rect: PhysRect::new(0, 0, 1920, 1080) }, &layout);
    wait_record_async_idle(&mut s2);
    w2.recorder.0.lock().unwrap().failure = Some(format!("{}: init", ink_app::REC_ENCODER_FAILED));
    let t1 = s2.clock_ms();
    s2.tick_at(t1 + 250);
    assert!(s2.record_waiter().unwrap().wait_timeout(Duration::from_secs(3)));
    wait_record_async_idle(&mut s2);
    assert_eq!(w2.recorder.0.lock().unwrap().aborted, 1);
}

#[test]
fn starting_중_start_성공후_중지_종료는_저장하고_명시적_버리기만_폐기한다() {
    use ink_domain::recording::RecPhase;
    use ink_platform_fake::{wait_rec_gate_entered, RecGateGuard};
    use std::sync::{Condvar, Mutex};
    use std::time::Duration;

    // (a) rec.start()가 게이트에 들어가 대기하는 동안 F3 중지 → start() 성공 직후 abort 금지, StopAndKeep 저장
    {
        let w = FakeWorld::new();
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let entered = Arc::new((Mutex::new(false), Condvar::new()));
        {
            let mut b = w.recorder.0.lock().unwrap();
            b.start_gate = Some(gate.clone());
            b.start_gate_entered = Some(entered.clone());
        }
        let mut s = service(&w);
        let gate_guard = RecGateGuard(gate);
        s.set_record_async(true);
        s.update_setting("record.firstHintDone", &serde_json::json!(true));

        s.on_hotkey("record");
        click(&mut s, 400, 300);
        assert_eq!(s.state().recording.phase, RecPhase::Starting);
        assert!(wait_rec_gate_entered(&entered, Duration::from_secs(5)), "start()가 게이트에 진입해야 한다");

        s.on_hotkey("record");
        assert_eq!(s.state().recording.phase, RecPhase::Finalizing);
        gate_guard.release();
        wait_record_async_idle(&mut s);

        let b = w.recorder.0.lock().unwrap();
        assert_eq!(b.aborted, 0, "F3 중지는 start() 성공 후 임시 파일을 삭제하면 안 된다");
        assert_eq!(b.stopped, 1);
        assert_eq!(b.kept.len(), 1);
        assert!(!b.active);
        drop(b);
        assert_eq!(s.state().recording.phase, RecPhase::Idle);
    }

    // (b) rec.start() 내부 대기 중 shutdown_with_budget() → start() 성공 직후 abort 금지, StopAndKeep 저장
    {
        let w = FakeWorld::new();
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let entered = Arc::new((Mutex::new(false), Condvar::new()));
        {
            let mut b = w.recorder.0.lock().unwrap();
            b.start_gate = Some(gate.clone());
            b.start_gate_entered = Some(entered.clone());
        }
        let mut s = service(&w);
        let _gate_guard = RecGateGuard(gate.clone());
        s.set_record_async(true);
        s.update_setting("record.firstHintDone", &serde_json::json!(true));

        s.on_hotkey("record");
        click(&mut s, 400, 300);
        assert_eq!(s.state().recording.phase, RecPhase::Starting);
        assert!(wait_rec_gate_entered(&entered, Duration::from_secs(5)), "start()가 게이트에 진입해야 한다");

        let gate_rel = gate;
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            let (lock, cv) = &*gate_rel;
            *lock.lock().unwrap() = true;
            cv.notify_all();
        });
        s.shutdown_with_budget(Duration::from_secs(3));
        t.join().unwrap();

        let b = w.recorder.0.lock().unwrap();
        assert_eq!(b.aborted, 0, "종료 중에도 start() 성공 후 임시 파일을 삭제하면 안 된다");
        assert_eq!(b.stopped, 1);
        assert_eq!(b.kept.len(), 1);
        assert!(!b.active);
        drop(b);
        assert_eq!(s.state().recording.phase, RecPhase::Idle);
    }

    // (c) rec.start() 내부 대기 중 명시적 버리기(discard_recording) → abort로 폐기
    {
        let w = FakeWorld::new();
        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let entered = Arc::new((Mutex::new(false), Condvar::new()));
        {
            let mut b = w.recorder.0.lock().unwrap();
            b.start_gate = Some(gate.clone());
            b.start_gate_entered = Some(entered.clone());
        }
        let mut s = service(&w);
        let gate_guard = RecGateGuard(gate);
        s.set_record_async(true);
        s.update_setting("record.firstHintDone", &serde_json::json!(true));

        s.on_hotkey("record");
        click(&mut s, 400, 300);
        assert_eq!(s.state().recording.phase, RecPhase::Starting);
        assert!(wait_rec_gate_entered(&entered, Duration::from_secs(5)), "start()가 게이트에 진입해야 한다");

        s.discard_recording();
        assert_eq!(s.state().recording.phase, RecPhase::Finalizing);
        gate_guard.release();
        wait_record_async_idle(&mut s);

        let b = w.recorder.0.lock().unwrap();
        assert_eq!(b.aborted, 1, "명시적 버리기만 abort로 폐기해야 한다");
        assert_eq!(b.stopped, 0);
        assert!(b.kept.is_empty());
        assert!(!b.active);
        drop(b);
        assert_eq!(s.state().recording.phase, RecPhase::Idle);
        let last = w.last_island().unwrap();
        assert_eq!(last.kind, IslandKind::Info);
        assert_eq!(last.text, "녹화를 버렸어요");
    }
}

#[test]
fn 패닉_전에_이미_수락한_후속_작업도_종료_대기자를_붙잡지_않는다() {
    use ink_platform_fake::RecGateGuard;
    use std::sync::{Condvar, Mutex};
    use std::time::Duration;

    let w = FakeWorld::new();
    let layout = w.screen.0.lock().unwrap().layout.clone();
    let gate = Arc::new((Mutex::new(false), Condvar::new()));
    {
        let mut book = w.recorder.0.lock().unwrap();
        book.stop_gate = Some(gate.clone());
        book.panic_on_stop = true;
        book.leftovers.push(Leftover { path: "T:/tmp/shookshok/rec-prev.mp4".into(), bytes: 2048, playable: true });
    }
    let mut s = service(&w);
    let gate = RecGateGuard(gate);
    s.set_record_async(true);
    s.start_recording(RecTarget::Monitor { monitor_id: 0, rect: PhysRect::new(0, 0, 1920, 1080) }, &layout);
    wait_record_async_idle(&mut s);
    s.stop_recording();
    s.recover_leftovers(true);
    let waiter = s.begin_shutdown().expect("종료와 복구 작업이 대기 중");
    gate.release();
    assert!(waiter.wait_timeout(Duration::from_secs(3)), "패닉으로 사라진 복구 작업까지 기다리면 안 된다");
    wait_record_async_idle(&mut s);
    assert!(s.record_waiter().is_none());
    assert!(w.recorder.0.lock().unwrap().kept.is_empty());
}

#[test]
fn 교체_워커_초기화_패닉후_재송신_실패시_대기_카운터가_정산되고_종료가_보류되지_않는다() {
    use ink_domain::recording::{RecPhase, RecTarget};
    use ink_platform_fake::FAKE_TEMP_DIR;
    use std::time::Duration;

    // (a) StopAndKeep 패닉 후 recover_leftovers(true) 재송신 시 교체 워커 ResetAdapter 패닉 → 재송신 실패 정산
    {
        let w = FakeWorld::new();
        let layout = w.screen.0.lock().unwrap().layout.clone();
        let leftover_path = format!("{FAKE_TEMP_DIR}/rec-prev-reset-panic.mp4");
        {
            let mut b = w.recorder.0.lock().unwrap();
            b.temp_files.insert(leftover_path.clone(), 2048);
            b.leftovers.push(Leftover { path: leftover_path, bytes: 2048, playable: true });
        }
        let mut s = service(&w);
        s.set_record_async(true);
        s.update_setting("record.firstHintDone", &serde_json::json!(true));

        s.start_recording(RecTarget::Monitor { monitor_id: 0, rect: PhysRect::new(0, 0, 1920, 1080) }, &layout);
        wait_record_async_idle(&mut s);
        assert_eq!(s.state().recording.phase, RecPhase::Recording);

        w.recorder.0.lock().unwrap().panic_on_stop = true;
        s.stop_recording();
        assert!(s.record_waiter().expect("StopAndKeep 대기 핸들").wait_timeout(Duration::from_secs(3)));

        {
            let mut b = w.recorder.0.lock().unwrap();
            b.panic_on_stop = false;
            b.panic_on_reset = true;
        }
        s.wait_record_reset_before_retry(true);
        s.recover_leftovers(true);

        assert!(!s.has_pending_record_work(), "두 번째 송신 실패 후 pending_jobs가 0으로 정산되어야 한다");
        assert!(!s.has_ready_record_work());
        assert!(s.record_waiter().is_none());
        assert_eq!(s.state().recording.phase, RecPhase::Idle);
        assert!(s.begin_shutdown().is_none(), "대기 작업이 남아 종료를 보류하면 안 된다");

        // 보류 해제 및 초기화 정상화 뒤 새 녹화도 정상 동작해야 한다
        s.cancel_shutdown();
        w.recorder.0.lock().unwrap().panic_on_reset = false;
        s.wait_record_reset_before_retry(false);
        s.start_recording(RecTarget::Monitor { monitor_id: 0, rect: PhysRect::new(0, 0, 1920, 1080) }, &layout);
        wait_record_async_idle(&mut s);
        assert_eq!(s.state().recording.phase, RecPhase::Recording);
        s.stop_recording();
        wait_record_async_idle(&mut s);
        assert_eq!(s.state().recording.phase, RecPhase::Idle);
        assert_eq!(w.recorder.0.lock().unwrap().kept.len(), 1);
    }

    // (b) Prepare 패닉 후 start_recording 재송신 시 교체 워커 ResetAdapter 패닉 → 대기 카운터 0 정산
    {
        let w = FakeWorld::new();
        let layout = w.screen.0.lock().unwrap().layout.clone();
        let mut s = service(&w);
        s.set_record_async(true);
        s.update_setting("record.firstHintDone", &serde_json::json!(true));

        w.recorder.0.lock().unwrap().panic_on_prepare = true;
        s.on_hotkey("record");
        assert!(s.record_waiter().expect("Prepare 대기 핸들").wait_timeout(Duration::from_secs(3)));

        {
            let mut b = w.recorder.0.lock().unwrap();
            b.panic_on_prepare = false;
            b.panic_on_reset = true;
        }
        s.wait_record_reset_before_retry(true);
        s.start_recording(RecTarget::Monitor { monitor_id: 0, rect: PhysRect::new(0, 0, 1920, 1080) }, &layout);

        assert!(!s.has_pending_record_work(), "Prepare 후 ResetAdapter 패닉에서도 pending_jobs가 남으면 안 된다");
        assert!(!s.has_ready_record_work());
        assert!(s.record_waiter().is_none());
        assert_eq!(s.state().recording.phase, RecPhase::Idle);
        assert!(s.begin_shutdown().is_none());
    }
}

#[test]
fn 별도_폴링_경로도_시작_완료와_즉시_실패가_겹치면_오래된_시작_안내와_프레임을_발행하지_않는다() {
    use ink_domain::geometry::PhysRect;
    use ink_domain::recording::{RecPhase, RecTarget};
    use std::time::Duration;

    // (a) REC_ENCODER_FAILED: spawn_record_poll 경로(poll_record_worker_effects)가 Started + 즉시 실패를 함께 확인
    {
        let w = FakeWorld::new();
        let mut s = service(&w);
        s.set_record_async(true);
        s.update_setting("record.firstHintDone", &serde_json::json!(true));

        s.start_recording(
            RecTarget::Window { handle: 1, rect: PhysRect::new(100, 100, 640, 480) },
            &w.screen.0.lock().unwrap().layout.clone(),
        );
        assert!(s.record_waiter().unwrap().wait_timeout(Duration::from_secs(3)));

        {
            let mut b = w.recorder.0.lock().unwrap();
            b.window_rect = Some(Some(PhysRect::new(120, 140, 640, 480)));
            b.failure = Some(ink_app::REC_ENCODER_FAILED.into());
        }
        let effects = s.poll_record_worker_effects().expect("폴링 경로 효과가 있어야 한다");
        s.apply_record_effects(effects);

        assert_eq!(s.state().recording.phase, RecPhase::Finalizing);
        assert!(
            w.notifier.0.lock().unwrap().islands.iter().all(|ev| ev.kind != IslandKind::Mode),
            "별도 폴링 경로에서도 즉시 실패 시 녹화 중(Mode) 안내를 발행하면 안 된다"
        );
        assert!(
            w.notifier.0.lock().unwrap().record_frames.iter().all(|r| r.is_none()),
            "별도 폴링 경로에서도 즉시 실패 시 창 추적 프레임을 발행하면 안 된다"
        );
        wait_record_async_idle(&mut s);
        assert_eq!(s.state().recording.phase, RecPhase::Idle);
        assert_eq!(w.recorder.0.lock().unwrap().aborted, 1);
    }

    // (b) REC_WINDOW_CLOSED: 별도 폴링 경로에서도 StopAndKeep 예약 후 오래된 시작 안내·프레임 제거
    {
        let w = FakeWorld::new();
        let mut s = service(&w);
        s.set_record_async(true);
        s.update_setting("record.firstHintDone", &serde_json::json!(true));

        s.start_recording(
            RecTarget::Window { handle: 1, rect: PhysRect::new(100, 100, 640, 480) },
            &w.screen.0.lock().unwrap().layout.clone(),
        );
        assert!(s.record_waiter().unwrap().wait_timeout(Duration::from_secs(3)));

        {
            let mut b = w.recorder.0.lock().unwrap();
            b.window_rect = Some(Some(PhysRect::new(120, 140, 640, 480)));
            b.failure = Some(ink_app::REC_WINDOW_CLOSED.into());
        }
        let effects = s.poll_record_worker_effects().expect("창 닫힘 폴링 효과가 있어야 한다");
        s.apply_record_effects(effects);

        assert_eq!(s.state().recording.phase, RecPhase::Finalizing);
        assert!(
            w.notifier.0.lock().unwrap().islands.iter().all(|ev| ev.kind != IslandKind::Mode),
            "별도 폴링 경로에서도 창 닫힘 즉시 실패 시 녹화 중(Mode) 안내를 발행하면 안 된다"
        );
        assert!(
            w.notifier.0.lock().unwrap().record_frames.iter().all(|r| r.is_none()),
            "별도 폴링 경로에서도 창 닫힘 즉시 실패 시 창 추적 프레임을 발행하면 안 된다"
        );
        wait_record_async_idle(&mut s);
        assert_eq!(s.state().recording.phase, RecPhase::Idle);
        assert_eq!(w.recorder.0.lock().unwrap().kept.len(), 1);
    }
}

#[test]
fn 창_추적_좌표_갱신_효과_분리시_잠금중_창_포트_호출_0회() {
    use ink_app::{CaptureView, DrawSession, InkState, IslandEvent, LiveZoomState, Notifier};
    use ink_domain::geometry::PhysRect;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    struct LockCheckingNotifier {
        inner: ink_platform_fake::RecordingNotifier,
        svc_ref: Arc<Mutex<Option<Arc<Mutex<InkService>>>>>,
        locked_calls: Arc<AtomicUsize>,
    }

    impl Notifier for LockCheckingNotifier {
        fn state(&self, state: &InkState) { self.inner.state(state); }
        fn island(&self, event: &IslandEvent) { self.inner.island(event); }
        fn capture(&self, view: &CaptureView) { self.inner.capture(view); }
        fn draw(&self, session: &DrawSession) { self.inner.draw(session); }
        fn zoom(&self, state: Option<&LiveZoomState>) { self.inner.zoom(state); }
        fn record_frame(&self, rect: Option<PhysRect>) {
            if let Some(svc) = self.svc_ref.lock().unwrap().as_ref() {
                if svc.try_lock().is_err() {
                    self.locked_calls.fetch_add(1, Ordering::SeqCst);
                }
            }
            self.inner.record_frame(rect);
        }
    }

    let w = FakeWorld::new();
    let svc_ref: Arc<Mutex<Option<Arc<Mutex<InkService>>>>> = Arc::new(Mutex::new(None));
    let locked_calls = Arc::new(AtomicUsize::new(0));
    let mut ports = w.ports();
    ports.notifier = Box::new(LockCheckingNotifier {
        inner: w.notifier.clone(),
        svc_ref: svc_ref.clone(),
        locked_calls: locked_calls.clone(),
    });
    let mut s = InkService::new(ports, Platform::Mac, "test");
    s.start();
    w.install_recorder(&mut s);
    let svc = Arc::new(Mutex::new(s));
    *svc_ref.lock().unwrap() = Some(svc.clone());

    {
        let mut g = svc.lock().unwrap();
        g.on_hotkey("record");
        g.capture_input(CaptureInput::Move { x: 420, y: 320 });
        click(&mut g, 420, 320);
    }

    let r1 = PhysRect::new(100, 120, 800, 600);
    let effects = svc
        .lock()
        .unwrap()
        .on_tracked_window_rect_deferred(Some(r1))
        .expect("창 추적 좌표 효과 반환");
    assert_eq!(locked_calls.load(Ordering::SeqCst), 0);
    assert_eq!(effects.record_frame, Some(Some(r1)));
    let notifier = w.notifier.clone();
    if let Some(rect) = effects.record_frame {
        notifier.record_frame(rect);
    }
    assert_eq!(locked_calls.load(Ordering::SeqCst), 0);
    assert_eq!(w.notifier.0.lock().unwrap().record_frames, vec![Some(r1)]);
}

#[test]
fn 시작_직후_후속_복구가_녹화기_잠금을_쥐고_있으면_실패_확인전까지_시작_효과를_보류한다() {
    use ink_domain::geometry::PhysRect;
    use ink_domain::recording::{Leftover, RecPhase, RecTarget};
    use ink_platform_fake::{wait_rec_gate_entered, RecGateGuard};
    use std::sync::{Arc, Condvar, Mutex};
    use std::time::Duration;

    // (a) 실패 케이스: Started 직후 후속 복구가 recorder 잠금을 쥔 사이 인코더가 실패한 경우
    {
        let w = FakeWorld::new();
        {
            let mut b = w.recorder.0.lock().unwrap();
            b.leftovers = vec![Leftover {
                path: "T:/tmp/shookshok/rec-leftover-1.mp4".into(),
                bytes: 2048,
                playable: true,
            }];
        }
        let mut s = service(&w);
        s.set_record_async(true);
        s.update_setting("record.firstHintDone", &serde_json::json!(true));

        let layout = w.screen.0.lock().unwrap().layout.clone();
        w.recorder.0.lock().unwrap().window_rect = Some(Some(PhysRect::new(120, 140, 640, 480)));
        s.start_recording(
            RecTarget::Window { handle: 1, rect: PhysRect::new(100, 100, 640, 480) },
            &layout,
        );
        assert!(s.record_waiter().unwrap().wait_timeout(Duration::from_secs(3)));

        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let entered = Arc::new((Mutex::new(false), Condvar::new()));
        let _guard = RecGateGuard(gate.clone());
        {
            let mut b = w.recorder.0.lock().unwrap();
            b.keep_gate = Some(gate.clone());
            b.keep_gate_entered = Some(entered.clone());
            b.failure = Some(ink_app::REC_ENCODER_FAILED.into());
        }
        s.recover_leftovers(true);
        assert!(wait_rec_gate_entered(&entered, Duration::from_secs(3)));

        if let Some(effects) = s.poll_record_worker_effects() {
            s.apply_record_effects(effects);
        }
        assert!(
            w.notifier.0.lock().unwrap().islands.iter().all(|ev| ev.kind != IslandKind::Mode),
            "녹화기 잠금 경합 중에는 실패 확인 전까지 녹화 중(Mode) 안내를 발행하면 안 된다"
        );
        assert!(
            w.notifier.0.lock().unwrap().record_frames.iter().all(|r| r.is_none()),
            "녹화기 잠금 경합 중에는 실패 확인 전까지 창 추적 프레임을 발행하면 안 된다"
        );

        _guard.release();
        wait_record_async_idle(&mut s);
        assert_eq!(s.state().recording.phase, RecPhase::Idle);
        assert!(
            w.notifier.0.lock().unwrap().islands.iter().all(|ev| ev.kind != IslandKind::Mode),
            "실패 확정 후에도 오래된 녹화 중(Mode) 안내는 끝까지 발행되면 안 된다"
        );
        assert!(
            w.notifier.0.lock().unwrap().record_frames.iter().all(|r| r.is_none()),
            "실패 확정 후에도 오래된 창 추적 프레임은 끝까지 발행되면 안 된다"
        );
        assert_eq!(w.recorder.0.lock().unwrap().aborted, 1);
    }

    // (b) 정상 케이스: 실패가 없으면 잠금 해제 뒤 보류된 시작 안내와 창 추적 프레임이 정상 발행된다
    {
        let w = FakeWorld::new();
        {
            let mut b = w.recorder.0.lock().unwrap();
            b.leftovers = vec![Leftover {
                path: "T:/tmp/shookshok/rec-leftover-2.mp4".into(),
                bytes: 2048,
                playable: true,
            }];
        }
        let mut s = service(&w);
        s.set_record_async(true);
        s.update_setting("record.firstHintDone", &serde_json::json!(true));

        let layout = w.screen.0.lock().unwrap().layout.clone();
        let initial_rect = PhysRect::new(100, 100, 640, 480);
        w.recorder.0.lock().unwrap().window_rect = Some(Some(initial_rect));
        s.start_recording(RecTarget::Window { handle: 1, rect: initial_rect }, &layout);
        assert!(s.record_waiter().unwrap().wait_timeout(Duration::from_secs(3)));

        let gate = Arc::new((Mutex::new(false), Condvar::new()));
        let entered = Arc::new((Mutex::new(false), Condvar::new()));
        let _guard = RecGateGuard(gate.clone());
        {
            let mut b = w.recorder.0.lock().unwrap();
            b.keep_gate = Some(gate.clone());
            b.keep_gate_entered = Some(entered.clone());
        }
        s.recover_leftovers(true);
        assert!(wait_rec_gate_entered(&entered, Duration::from_secs(3)));

        if let Some(effects) = s.poll_record_worker_effects() {
            s.apply_record_effects(effects);
        }
        assert!(w.notifier.0.lock().unwrap().islands.iter().all(|ev| ev.kind != IslandKind::Mode));
        assert!(w.notifier.0.lock().unwrap().record_frames.is_empty());

        _guard.release();
        wait_record_async_idle(&mut s);
        assert_eq!(s.state().recording.phase, RecPhase::Recording);
        assert!(
            w.notifier.0.lock().unwrap().islands.iter().any(|ev| ev.kind == IslandKind::Mode),
            "잠금 해제 후 보류된 녹화 중(Mode) 안내가 발행되어야 한다"
        );
        assert_eq!(
            w.notifier.0.lock().unwrap().record_frames,
            vec![Some(initial_rect)],
            "잠금 해제 후 보류된 창 추적 프레임이 발행되어야 한다"
        );
    }
}

#[test]
fn 대체_저장_뒤_결과_섬은_원래_설정이_아닌_실제_저장_경로를_연다() {
    let w = FakeWorld::new();
    w.recorder.0.lock().unwrap().fallback_dir = Some("/Pictures/Shookshok".into());
    let mut s = service(&w);
    assert!(s.update_setting("output.folder", &serde_json::json!("Z:/MissingUSB")).ok);
    s.on_hotkey("record");
    click(&mut s, 400, 300);
    s.stop_recording();

    let ev = w.last_island().unwrap();
    assert_eq!(ev.text, "사진 폴더에 저장했어요");
    assert_eq!(ev.button.as_ref().map(|b| b.action.as_str()), Some("folder.openSaved"));
    assert_eq!(
        s.last_saved_island_path().as_deref(),
        Some("/Pictures/Shookshok/Shookshok_2026-03-04_1.mp4")
    );
}

#[test]
fn 복구한_녹화의_결과_섬이_대체_저장_위치를_연다() {
    let w = FakeWorld::new();
    w.recorder.0.lock().unwrap().fallback_dir = Some("/Pictures/Recovered".into());
    w.recorder.0.lock().unwrap().leftovers = vec![Leftover {
        path: format!("{}/leftover.mp4", ink_platform_fake::FAKE_TEMP_DIR),
        bytes: 4096,
        playable: true,
    }];
    let mut s = service(&w);
    assert!(
        s.update_setting("output.folder", &serde_json::json!("Z:/MissingUSB"))
            .ok
    );
    s.recover_leftovers(true);
    let ev = w.last_island().unwrap();
    assert_eq!(
        ev.button.as_ref().map(|b| b.action.as_str()),
        Some("folder.openSaved")
    );
    assert_eq!(
        s.last_saved_island_path().as_deref(),
        Some("/Pictures/Recovered/Shookshok_2026-03-04_1.mp4")
    );
}
