//! 선택 툴바 `다른 이름으로 저장…`: 주석 합성 뒤 대화상자 요청, 직전 폴더 기억(지정 폴더가 바뀌면 무효),
//! 지정 폴더 즉시 저장(`Ctrl+S`)은 그대로, 취소·실패·대화상자 불가 시 결과를 미저장 카드로 남김.

use ink_app::capture::SaveAsRequest;
use ink_app::ports::SAVE_ERR_PERMISSION;
use ink_app::{CaptureInput, CaptureToastKind, FileSink, InkService};
use ink_domain::mode::Mode;
use ink_domain::shortcuts::Platform;
use ink_platform_fake::FakeWorld;
use serde_json::json;

fn service(w: &FakeWorld) -> InkService {
    let mut s = InkService::new(w.ports(), Platform::Win, "test");
    s.start();
    s
}

fn select_region(s: &mut InkService) {
    s.on_hotkey("region");
    s.capture_input(CaptureInput::Down { x: 10, y: 10, button: 0 });
    s.capture_input(CaptureInput::Move { x: 110, y: 90 });
    s.capture_input(CaptureInput::Up { x: 110, y: 90, button: 0 });
}

fn take_request(w: &FakeWorld) -> SaveAsRequest {
    w.notifier.0.lock().unwrap().save_as_requests.pop().expect("다른 이름으로 저장 대화상자를 부탁해야 한다")
}

fn last_toast(w: &FakeWorld) -> ink_app::CaptureToastEvent {
    w.notifier.0.lock().unwrap().capture_toasts.iter().flatten().last().cloned().expect("캡처 카드")
}

/// 어댑터 흉내: 대화상자에서 `path`를 골랐다.
fn pick(w: &FakeWorld, s: &mut InkService, req: SaveAsRequest, path: &str) {
    let t = req.ticket;
    let res = w.desk.clone().save_image_to_path(path, t.w, t.h, &t.bgra, &t.opts);
    s.complete_image_save(t, res);
}

#[test]
fn 다른이름저장은_대화상자를_부탁하고_고른_폴더를_다음_시작위치로_기억한다() {
    let w = FakeWorld::new();
    w.notifier.0.lock().unwrap().save_as_dialog = true;
    let mut s = service(&w);
    assert!(s.update_setting("output.folder", &json!("/data/Cap")).ok);

    select_region(&mut s);
    s.capture_input(CaptureInput::SaveAs);
    assert!(matches!(s.mode(), Mode::Idle), "대화상자를 열기 전에 오버레이를 닫아야 한다(대화상자가 오버레이 뒤에 숨지 않게)");
    assert!(w.desk.0.lock().unwrap().saved.is_empty(), "지정 폴더에 몰래 저장하지 않는다");
    assert!(w.desk.0.lock().unwrap().images.is_empty(), "클립보드를 건드리지 않는다");
    let req = take_request(&w);
    assert_eq!(req.candidates, vec!["/data/Cap".to_string()], "처음에는 지정 폴더에서 시작");
    assert!(req.file_name.ends_with(".png"), "기본 이름 = 이름 규칙 + 지금 형식: {}", req.file_name);
    assert_eq!((req.ticket.w, req.ticket.h), (100, 80));
    assert!(!req.ticket.is_toast_trigger);

    pick(&w, &mut s, req, "/home/u/Desktop/모음/shot.png");
    assert_eq!(s.settings().str("capture.saveAsFolder"), "/home/u/Desktop/모음");
    let toast = last_toast(&w);
    assert_eq!(toast.kind, CaptureToastKind::Save);
    assert_eq!(toast.saved_path.as_deref(), Some("/home/u/Desktop/모음/shot.png"));

    // 다음 캡처의 다른 이름으로 저장은 방금 폴더에서 시작하고, 지정 폴더는 그 다음 후보
    select_region(&mut s);
    s.capture_input(CaptureInput::SaveAs);
    let req2 = take_request(&w);
    assert_eq!(req2.candidates, vec!["/home/u/Desktop/모음".to_string(), "/data/Cap".to_string()]);
    drop(req2);

    // 지정 폴더 즉시 저장(Ctrl+S / 저장 메뉴 첫 항목)은 기억과 무관하게 지정 폴더로
    select_region(&mut s);
    s.capture_input(CaptureInput::Command { name: "save".into() });
    let saved = w.desk.0.lock().unwrap().saved.last().cloned().expect("지정 폴더 저장");
    assert_eq!(saved.0, "/data/Cap");
    assert!(w.notifier.0.lock().unwrap().save_as_requests.is_empty(), "즉시 저장은 대화상자를 열지 않는다");
}

#[test]
fn 지정폴더를_바꾸면_기억한_폴더는_무효가_된다() {
    let w = FakeWorld::new();
    w.notifier.0.lock().unwrap().save_as_dialog = true;
    let mut s = service(&w);
    assert!(s.update_setting("output.folder", &json!("/data/Cap")).ok);
    select_region(&mut s);
    s.capture_input(CaptureInput::SaveAs);
    let req = take_request(&w);
    pick(&w, &mut s, req, "/elsewhere/picked/a.png");

    assert!(s.update_setting("output.folder", &json!("/data/New")).ok);
    select_region(&mut s);
    s.capture_input(CaptureInput::SaveAs);
    assert_eq!(take_request(&w).candidates, vec!["/data/New".to_string()]);
}

#[test]
fn 기억값은_사용자_설정_쓰기로_바꿀_수_없고_내보내기에_빠진다() {
    let w = FakeWorld::new();
    w.notifier.0.lock().unwrap().save_as_dialog = true;
    let mut s = service(&w);
    select_region(&mut s);
    s.capture_input(CaptureInput::SaveAs);
    let req = take_request(&w);
    pick(&w, &mut s, req, "/picked/a.png");
    let exported = ink_domain::settings::export_file(s.settings());
    let values = exported["settings"]["values"].as_object().unwrap();
    assert!(!values.contains_key("capture.saveAsFolder"), "이 기기 경로는 설정 내보내기에 넣지 않는다");
    assert!(!values.contains_key("capture.saveAsBase"));
}

#[test]
fn 취소하면_결과를_버리지_않고_미저장_카드를_띄운다() {
    let w = FakeWorld::new();
    w.notifier.0.lock().unwrap().save_as_dialog = true;
    let mut s = service(&w);
    select_region(&mut s);
    s.capture_input(CaptureInput::SaveAs);
    let req = take_request(&w);
    s.save_as_dismissed(req.ticket.capture_id, req.ticket.is_toast_trigger);
    let toast = last_toast(&w);
    assert_eq!(toast.kind, CaptureToastKind::Unsaved);
    assert_eq!((toast.width, toast.height), (100, 80));
    assert_eq!(s.settings().str("capture.saveAsFolder"), "", "취소는 기억을 바꾸지 않는다");

    // 미저장 카드의 [저장]은 지정 폴더 즉시 저장 그대로
    s.save_last_for(Some(toast.id), None);
    assert_eq!(w.desk.0.lock().unwrap().saved.len(), 1);
}

#[test]
fn 대화상자를_열수없는_환경이면_곧바로_미저장_카드로_남긴다() {
    let w = FakeWorld::new();
    let mut s = service(&w);
    select_region(&mut s);
    s.capture_input(CaptureInput::SaveAs);
    assert!(matches!(s.mode(), Mode::Idle));
    assert_eq!(last_toast(&w).kind, CaptureToastKind::Unsaved);
    assert!(w.desk.0.lock().unwrap().saved.is_empty());
}

#[test]
fn 쓰기_권한이_거부되면_전용_안내를_띄우고_기억을_지운다() {
    let w = FakeWorld::new();
    w.notifier.0.lock().unwrap().save_as_dialog = true;
    let mut s = service(&w);
    select_region(&mut s);
    s.capture_input(CaptureInput::SaveAs);
    let req = take_request(&w);
    pick(&w, &mut s, req, "/picked/a.png");
    assert_eq!(s.settings().str("capture.saveAsFolder"), "/picked");

    select_region(&mut s);
    s.capture_input(CaptureInput::SaveAs);
    let req = take_request(&w);
    let id = req.ticket.capture_id;
    s.complete_image_save(req.ticket, Err(format!("{SAVE_ERR_PERMISSION} access denied")));
    let island = w.last_island().expect("안내 섬");
    assert_ne!(island.text, ink_domain::i18n::tr(ink_domain::i18n::Lang::Ko, "island.capture.saveError"), "권한 거부는 일반 저장 실패와 다른 안내");
    assert_eq!(island.text, ink_domain::i18n::tr(ink_domain::i18n::Lang::Ko, "island.capture.saveDeniedWin"));
    assert_eq!(s.settings().str("capture.saveAsFolder"), "", "쓸 수 없는 폴더를 다음 시작 위치로 남기지 않는다");
    let toast = last_toast(&w);
    assert_eq!(toast.kind, CaptureToastKind::Unsaved, "실패해도 결과를 다시 저장할 수 있게 남긴다");
    assert!(s.begin_save_last_as(Some(toast.id), None).is_some(), "미저장 카드에서 다시 다른 이름으로 저장 가능");
    let _ = id;
}
