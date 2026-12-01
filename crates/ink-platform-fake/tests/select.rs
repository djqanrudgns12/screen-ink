//! 고르기 흐름(단계 3): 입력 → 강조·보기 → 복사·저장·기록, 느린 앱 강등.

use ink_app::{CaptureInput, CaptureToastKind, CaptureToastSource, InkService, IslandKind};
use ink_domain::geometry::PhysRect;
use ink_domain::mode::Mode;
use ink_domain::recog::{Control, ElementCand};
use ink_domain::shortcuts::Platform;
use ink_platform_fake::FakeWorld;
use serde_json::json;

fn world() -> FakeWorld {
    let w = FakeWorld::new();
    // 창 1(100,100,1200,800) 안의 표와 행
    w.elements.0.lock().unwrap().by_window.insert(
        1,
        vec![
            ElementCand { rect: PhysRect::new(300, 300, 300, 40), control: Control::DataItem, from_msaa: false },
            ElementCand { rect: PhysRect::new(300, 260, 600, 400), control: Control::Table, from_msaa: false },
        ],
    );
    w
}

fn service(w: &FakeWorld) -> InkService {
    let mut s = InkService::new(w.ports(), Platform::Win, "test");
    s.start();
    s
}

fn mv(x: i32, y: i32) -> CaptureInput {
    CaptureInput::Move { x, y }
}

fn key(code: &str) -> CaptureInput {
    CaptureInput::Key { key: code.into(), code: code.into(), ctrl: false, shift: false, alt: false, meta: false }
}

#[test]
fn 진입은_모니터_전체_움직이면_uia_요소로_강조() {
    let w = world();
    let mut s = service(&w);
    s.on_hotkey("region");
    assert!(w.elements.0.lock().unwrap().requested.contains(&1), "커서 아래 창을 미리 깨운다");
    s.capture_input(mv(420, 320));
    let hl = w.overlay.0.lock().unwrap().highlights.last().copied().flatten();
    assert_eq!(hl, Some(PhysRect::new(300, 300, 300, 40)), "행");
    s.capture_input(CaptureInput::Wheel { dy: -1 });
    assert_eq!(w.overlay.0.lock().unwrap().highlights.last().copied().flatten(), Some(PhysRect::new(300, 260, 600, 400)), "표");
}

#[test]
fn enter는_복사하고_기록을_남기고_결과_섬() {
    let w = world();
    let mut s = service(&w);
    s.on_hotkey("region");
    s.capture_input(mv(420, 320));
    s.capture_input(key("Enter"));
    assert_eq!(s.mode(), Mode::Idle);
    assert_eq!(w.desk.0.lock().unwrap().images, vec![(300, 40)]);
    let toast = w.last_capture_toast().unwrap();
    assert_eq!((toast.kind, toast.source, toast.width, toast.height), (CaptureToastKind::Copy, CaptureToastSource::Region, 300, 40));
    assert!(toast.thumb_url.as_deref().is_some_and(|u| u.starts_with("fake://thumb/")));
    let file = w.saved().unwrap();
    assert_eq!(file["sections"]["history"]["data"]["entries"][0]["rect"]["w"], 300);
    // 다음 진입에서 R = 직전 범위
    s.on_hotkey("region");
    s.capture_input(key("KeyR"));
    assert_eq!(w.overlay.0.lock().unwrap().highlights.last().copied().flatten(), Some(PhysRect::new(300, 300, 300, 40)));
}

#[test]
fn 단색이면_hex_칩() {
    let w = world();
    let mut s = service(&w);
    s.on_hotkey("region");
    s.capture_input(key("Enter")); // 모니터 전체 — 가짜 이미지는 전부 0(검정)
    let toast = w.last_capture_toast().unwrap();
    assert_eq!(toast.hex.as_deref(), Some("#000000"));
    s.copy_last_hex();
    assert_eq!(w.desk.0.lock().unwrap().texts, vec!["#000000".to_string()]);
}

#[test]
fn ctrl_s는_이름_규칙으로_저장하고_순번이_오른다() {
    let w = world();
    let mut s = service(&w);
    s.update_setting("output.template", &json!("수업_{yyyy}{MM}{dd}_{n}"));
    for _ in 0..2 {
        s.on_hotkey("region");
        s.capture_input(CaptureInput::Key { key: "s".into(), code: "KeyS".into(), ctrl: true, shift: false, alt: false, meta: false });
    }
    let saved = w.desk.0.lock().unwrap().saved.clone();
    assert_eq!(saved.iter().map(|x| x.1.as_str()).collect::<Vec<_>>(), vec!["수업_20260304_1", "수업_20260304_2"]);
    let toast = w.last_capture_toast().unwrap();
    assert_eq!(toast.kind, CaptureToastKind::Save);
    assert!(toast.fell_back_pictures, "폴더를 안 정했으면 사진 폴더");
}

#[test]
fn 결과_설정이_둘_다면_복사하고_저장() {
    let w = world();
    let mut s = service(&w);
    s.update_setting("capture.result", &json!("both"));
    s.on_hotkey("region");
    s.capture_input(key("Enter"));
    assert_eq!(w.desk.0.lock().unwrap().images.len(), 1);
    assert_eq!(w.desk.0.lock().unwrap().saved.len(), 1);
    assert_eq!(w.last_capture_toast().unwrap().kind, CaptureToastKind::Both);
}

#[test]
fn 클립보드가_잠기면_알린다() {
    let w = world();
    w.desk.0.lock().unwrap().clipboard_locked = true;
    let mut s = service(&w);
    s.on_hotkey("region");
    s.capture_input(key("Enter"));
    assert_eq!(w.last_island().unwrap().text, "복사하지 못했어요");
}

#[test]
fn esc와_우클릭은_취소_색인은_버린다() {
    let w = world();
    let mut s = service(&w);
    s.on_hotkey("region");
    s.capture_input(CaptureInput::Down { x: 10, y: 10, button: 2 });
    assert_eq!(s.mode(), Mode::Idle);
    assert!(w.elements.0.lock().unwrap().cleared >= 1);
}

#[test]
fn 색인이_늦게_오면_강조를_다시_만든다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    s.on_hotkey("region");
    s.capture_input(mv(420, 320));
    assert_eq!(w.overlay.0.lock().unwrap().highlights.last().copied().flatten(), Some(PhysRect::new(100, 100, 1200, 800)), "아직 요소 없음 → 창");
    w.elements.0.lock().unwrap().by_window.insert(1, vec![ElementCand { rect: PhysRect::new(300, 300, 300, 40), control: Control::Button, from_msaa: false }]);
    s.on_elements_ready(1, "chrome.exe", 40.0);
    assert_eq!(w.overlay.0.lock().unwrap().highlights.last().copied().flatten(), Some(PhysRect::new(300, 300, 300, 40)));
}

#[test]
fn 색인이_두_번_느린_앱은_창_단위로_강등() {
    let w = world();
    let mut s = service(&w);
    s.on_elements_ready(1, "hwp.exe", 620.0);
    s.on_elements_ready(1, "hwp.exe", 710.0);
    let list = s.settings().get("capture.excluded").cloned().unwrap();
    assert_eq!(list[0]["exe"], "hwp.exe");
    assert_eq!(list[0]["mode"], "windowOnly");
    assert_eq!(list[0]["auto"], true);
    assert!(w.last_island().unwrap().text.contains("hwp.exe"));
}

#[test]
fn 보통_속도_색인은_강등하지_않는다() {
    // Windows 실기 실측 Chrome·Electron 앱 80~210 ms — 몇 번이어도 창 단위로 떨어지지 않는다
    let w = world();
    let mut s = service(&w);
    for took in [210.0, 190.0, 160.0] {
        s.on_elements_ready(1, "chrome.exe", took);
    }
    let list = s.settings().get("capture.excluded").cloned().unwrap_or_default();
    assert!(list.as_array().cloned().unwrap_or_default().is_empty(), "{list}");
}

#[test]
fn 설정에서_바꾼_복사_키가_바로_먹는다() {
    // R-KEY-6: 설정 c-copy = Space → 다음 진입부터 Space = 복사, Enter = 아무것도 안 함
    let w = world();
    let mut s = service(&w);
    assert!(s.set_shortcut("c-copy", "Space").ok, "설정 저장");
    s.on_hotkey("region");
    s.capture_input(mv(420, 320));
    s.capture_input(key("Enter"));
    assert!(w.desk.0.lock().unwrap().images.is_empty(), "Enter는 복사 아님");
    s.capture_input(key("Space"));
    assert_eq!(w.desk.0.lock().unwrap().images, vec![(300, 40)]);
}

#[test]
fn 툴바_복사_단추는_enter와_같다() {
    let w = world();
    let mut s = service(&w);
    s.on_hotkey("region");
    s.capture_input(mv(420, 320));
    s.capture_input(CaptureInput::Command { name: "copy".into() });
    assert_eq!(w.desk.0.lock().unwrap().images, vec![(300, 40)]);
    // 모르는 단추는 아무 일도 없다
    s.on_hotkey("region");
    s.capture_input(mv(420, 320));
    s.capture_input(CaptureInput::Command { name: "launch-missiles".into() });
    assert!(matches!(s.mode(), Mode::Capture { .. }), "모드 그대로");
}

#[test]
fn 확대경은_원본_화소를_표시_형식과_설정_키로_복사한다() {
    for platform in [Platform::Win, Platform::Mac] {
        let w = world();
        // 둘째 화면의 이웃한 두 화소가 다른 색이다.
        {
            let mut screen = w.screen.0.lock().unwrap();
            screen.cursor = ink_domain::geometry::PhysPoint { x: 1921, y: 0 };
            screen.frames = Some(vec![ink_app::Frame {
                monitor_id: 1, width: 2, height: 1, bgra: std::sync::Arc::new(vec![9, 8, 7, 255, 6, 119, 217, 255]),
            }]);
        }
        let mut s = InkService::new(w.ports(), platform, "test");
        s.start();
        for (code, remapped) in [("KeyC", false), ("KeyK", true)] {
            if remapped {
                assert!(s.set_shortcut("c-color", "K").ok);
            }
            s.on_hotkey("region");
            let session = w.overlay.0.lock().unwrap().shown.last().unwrap().session;
            assert_eq!(w.overlay.0.lock().unwrap().shown.last().unwrap().highlight, Some(PhysRect::new(1920, 0, 2880, 1800)));
            let before = w.desk.0.lock().unwrap().texts.len();
            s.capture_input(key(code));
            assert_eq!(w.desk.0.lock().unwrap().texts.len(), before, "확대경 준비 전");
            let ready = |value: bool| serde_json::from_value(json!({"type":"magnifierReady", "session":session, "monitorId":1, "ready":value})).unwrap();
            s.capture_input(ready(true));
            assert_eq!(w.notifier.0.lock().unwrap().captures.last().unwrap().selection.rect, Some(PhysRect::new(1920, 0, 2880, 1800)), "확대경 준비 뒤에도 모니터 전체");
            if remapped {
                s.capture_input(key("KeyC"));
                assert_eq!(w.desk.0.lock().unwrap().texts.len(), before, "예전 키");
            }
            s.capture_input(key(code));
            assert_eq!(w.last_island().unwrap().text, "#D97706 복사했어요");
            assert_eq!(w.last_island().unwrap().kind, IslandKind::Result);
            s.capture_input(CaptureInput::Key { key: "Shift".into(), code: "ShiftLeft".into(), ctrl: false, shift: true, alt: false, meta: false });
            assert!(w.notifier.0.lock().unwrap().capture_commands.contains(&(session, 1, "magnifier-rgb".into())));
            s.capture_input(ready(false));
            s.capture_input(key(code));
            assert_eq!(w.desk.0.lock().unwrap().texts.len(), before + 1, "커서가 확대경을 벗어남");
            s.capture_input(ready(true));
            s.capture_input(mv(1920, 0));
            s.capture_input(key(code));
            s.capture_input(CaptureInput::Down { x: 1920, y: 0, button: 0 });
            s.capture_input(CaptureInput::Up { x: 1920, y: 0, button: 0 });
            s.capture_input(key(code));
            assert_eq!(&w.desk.0.lock().unwrap().texts[before..], &["#D97706", "7, 8, 9"]);
            assert!(matches!(s.mode(), Mode::Capture { .. }));
            s.capture_input(key("Escape"));
        }
    }
}

#[test]
fn 복사_실패에도_둘_다_모드는_저장과_실패_안내를_유지한다() {
    let w = world();
    w.desk.0.lock().unwrap().clipboard_locked = true;
    let mut s = service(&w);
    s.update_setting("capture.result", &json!("both"));
    s.on_hotkey("region");
    s.capture_input(key("Enter"));
    assert_eq!(w.desk.0.lock().unwrap().saved.len(), 1);
    assert_eq!(w.last_capture_toast().unwrap().kind, CaptureToastKind::Save);
    assert_eq!(w.last_island().unwrap().text, "복사하지 못했어요");
}

#[test]
fn 느린_클립보드_동안에도_미리보기_복사_잠금은_5ms_이내에_풀린다() {
    use std::{sync::{mpsc, Arc, Mutex}, time::{Duration, Instant}};
    let w = world();
    let bounds = PhysRect::new(0, 0, 3840, 2160);
    {
        let mut screen = w.screen.0.lock().unwrap();
        screen.layout.monitors.truncate(1);
        screen.layout.monitors[0].bounds = bounds;
        screen.layout.monitors[0].work = bounds;
        screen.frames = Some(vec![ink_app::Frame {
            monitor_id: 0, width: 3840, height: 2160, bgra: Arc::new(vec![255; 3840 * 2160 * 4]),
        }]);
    }
    let mut s = service(&w);
    s.on_hotkey("region");
    s.capture_input(key("Enter"));
    let (send, receive) = mpsc::channel();
    s.set_clipboard_writer(move |job| send.send(job).map_err(|e| e.0));
    let service = Arc::new(Mutex::new(s));
    let mut clipboard = w.desk.clone();
    clipboard.0.lock().unwrap().copy_delay = Duration::from_millis(200);
    let worker = std::thread::spawn(move || {
        let job: ink_app::capture::ClipboardJob = receive.recv_timeout(Duration::from_secs(2)).unwrap();
        job.execute(&mut clipboard)
    });
    let mut guard = service.lock().unwrap();
    let start = Instant::now();
    guard.copy_last();
    drop(guard);
    let held = start.elapsed();
    assert!(held <= Duration::from_millis(5), "{held:?}");
    let (complete, result) = worker.join().unwrap();
    complete(&mut service.lock().unwrap(), result);
    eprintln!("미리보기 복사 잠금 {held:?}");
    assert_eq!(w.desk.0.lock().unwrap().images, [(3840, 2160); 2]);
}

#[test]
fn 늦은_복사가_새_캡처를_덮지_않고_이전_저장도_완료한다() {
    let w = world();
    let mut s = service(&w);
    let (tx, rx) = std::sync::mpsc::channel();
    s.set_clipboard_writer(move |job| tx.send(job).map_err(|e| e.0));
    s.update_setting("capture.result", &json!("both"));
    s.on_hotkey("region");
    s.capture_input(mv(420, 320));
    s.capture_input(key("Enter"));
    let first = rx.try_recv().unwrap();
    s.update_setting("capture.result", &json!("copy"));
    s.on_hotkey("region");
    s.capture_input(key("Enter"));
    let second = rx.try_recv().unwrap();
    let mut clipboard = w.desk.clone();
    let (finish_first, result_first) = first.execute(&mut clipboard);
    let (finish_second, result_second) = second.execute(&mut clipboard);
    finish_second(&mut s, result_second);
    let latest = w.last_capture_toast().unwrap();
    finish_first(&mut s, result_first);
    assert_eq!(w.last_capture_toast().unwrap(), latest);
    assert_eq!(w.desk.0.lock().unwrap().saved.len(), 1);
}
