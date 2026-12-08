//! 캡처 핀(R-CAP-29): 툴바 [고정] → 원래 자리·같은 크기 핀 창, 닫기·모두 닫기·복사·저장, 트레이 개수.

use ink_app::{CaptureInput, CaptureToastKind, CaptureToastSource, InkService, IslandKind};
use ink_domain::geometry::PhysRect;
use ink_domain::mode::Mode;
use ink_domain::recog::{Control, ElementCand};
use ink_domain::shortcuts::Platform;
use ink_platform_fake::FakeWorld;

fn world() -> FakeWorld {
    let w = FakeWorld::new();
    w.elements.0.lock().unwrap().by_window.insert(1, vec![ElementCand { rect: PhysRect::new(300, 300, 300, 40), control: Control::DataItem, from_msaa: false }]);
    w
}

fn service(w: &FakeWorld) -> InkService {
    let mut s = InkService::new(w.ports(), Platform::Win, "test");
    s.start();
    s
}

fn pin_row(s: &mut InkService) {
    s.on_hotkey("region");
    s.capture_input(CaptureInput::Move { x: 420, y: 320 });
    s.capture_input(CaptureInput::Command { name: "pin".into() });
}

#[test]
fn 고정은_원래_자리_같은_크기로_핀을_띄우고_모드를_끝낸다() {
    let w = world();
    let mut s = service(&w);
    pin_row(&mut s);
    assert_eq!(s.mode(), Mode::Idle, "고정하면 캡처 화면은 닫힌다");
    let board = w.pins.0.lock().unwrap();
    assert_eq!(board.open.get(&1), Some(&(PhysRect::new(300, 300, 300, 40), 300, 40)));
    drop(board);
    assert_eq!(s.pin_count(), 1);
    assert_eq!(s.state().pins, 1, "트레이 \"핀 n개\"");
    assert!(w.desk.0.lock().unwrap().images.is_empty(), "고정은 클립보드를 건드리지 않는다");
}

#[test]
fn 핀_닫기_모두_닫기() {
    let w = world();
    let mut s = service(&w);
    pin_row(&mut s);
    pin_row(&mut s);
    pin_row(&mut s);
    assert_eq!(s.pin_count(), 3);
    s.pin_close(2);
    assert_eq!(w.pins.0.lock().unwrap().closed, vec![2]);
    assert_eq!(s.pin_count(), 2);
    s.pin_close(2); // 두 번 닫아도 조용히
    assert_eq!(s.pin_close_all(), 2);
    assert!(w.pins.0.lock().unwrap().open.is_empty());
    assert_eq!(s.state().pins, 0);
}

#[test]
fn 핀_메뉴_복사와_저장은_핀_그림으로() {
    let w = world();
    let mut s = service(&w);
    pin_row(&mut s);
    s.pin_copy(1).unwrap();
    assert_eq!(w.desk.0.lock().unwrap().images, vec![(300, 40)]);
    let copy_toast = w.last_capture_toast().unwrap();
    assert_eq!((copy_toast.kind, copy_toast.source, copy_toast.can_draw), (CaptureToastKind::Copy, CaptureToastSource::Pin, false));
    s.pin_save(1);
    assert_eq!(w.desk.0.lock().unwrap().saved.len(), 1);
    assert_eq!(w.desk.0.lock().unwrap().saved[0].2, 300);
    let save_toast = w.last_capture_toast().unwrap();
    assert_eq!((save_toast.kind, save_toast.source, save_toast.can_draw), (CaptureToastKind::Save, CaptureToastSource::Pin, false));
    s.pin_copy(99).unwrap(); // 없는 핀은 아무 일도 없다
    assert_eq!(w.desk.0.lock().unwrap().images.len(), 1);
}

#[test]
fn 핀_창을_못_만들면_알린다() {
    let w = world();
    w.pins.0.lock().unwrap().fail_open = true;
    let mut s = service(&w);
    pin_row(&mut s);
    assert_eq!(s.pin_count(), 0);
    let island = w.last_island().unwrap();
    assert_eq!((island.kind, island.text.as_str()), (IslandKind::Problem, "화면에 붙이지 못했어요"));
}

#[test]
fn 전역_pin_티켓_중복_epoch_무효화_및_오류_섬_안내() {
    use ink_app::{ClipboardPinRead, HotkeyOutcome};
    let w = world();
    let mut s = service(&w);

    let HotkeyOutcome::PinFromClipboard(ticket1) = s.on_hotkey("pin") else {
        panic!("expected PinFromClipboard ticket");
    };
    // in-flight 중 중복 호출은 무시하고 새 티켓을 발급하지 않는다
    assert_eq!(s.on_hotkey("pin"), HotkeyOutcome::Pin);
    assert!(s.commit_clipboard_pin(
        ticket1,
        ClipboardPinRead::Text {
            full: "full secret".into(),
            display: "full secret".into(),
            truncated_lines: 0,
            truncated_chars: false,
        }
    ));
    assert_eq!(s.pin_count(), 1);

    // close_all은 pin_epoch를 올려 in-flight 늦은 커밋을 무효화한다
    let HotkeyOutcome::PinFromClipboard(stale_ticket) = s.on_hotkey("pin") else {
        panic!("expected ticket");
    };
    assert_eq!(s.pin_close_all(), 1);
    assert!(!s.commit_clipboard_pin(
        stale_ticket,
        ClipboardPinRead::Color(ink_domain::pin::parse_color("#FF0000").unwrap())
    ));
    assert_eq!(s.pin_count(), 0);

    let cases = [
        (ClipboardPinRead::Empty, IslandKind::Info, "클립보드에 붙일 내용이 없어요"),
        (ClipboardPinRead::UnsupportedFile, IslandKind::Info, "이 파일 형식은 화면에 붙일 수 없어요"),
        (ClipboardPinRead::RemoteFile, IslandKind::Info, "클라우드·네트워크 파일은 먼저 내려받아 주세요"),
        (ClipboardPinRead::Concealed, IslandKind::Info, "보안·임시 클립보드 항목은 붙이지 않아요"),
        (ClipboardPinRead::AccessDenied, IslandKind::Problem, "클립보드 접근 권한을 허용해 주세요"),
        (ClipboardPinRead::TooLarge, IslandKind::Problem, "이미지가 너무 커서 붙일 수 없어요"),
        (ClipboardPinRead::TimedOut, IslandKind::Problem, "클립보드를 읽는 데 시간이 너무 오래 걸려요"),
    ];
    for (read, want_kind, want_text) in cases {
        let HotkeyOutcome::PinFromClipboard(ticket) = s.on_hotkey("pin") else {
            panic!("expected ticket");
        };
        assert!(!s.commit_clipboard_pin(ticket, read));
        let island = w.last_island().unwrap();
        assert_eq!((island.kind, island.text.as_str()), (want_kind, want_text));
    }
}

#[test]
fn 색상과_텍스트_클립보드_핀_및_pin_fit_1회성() {
    use ink_app::{ClipboardPinRead, HotkeyOutcome};
    let w = world();
    let mut s = service(&w);

    // 1. 색상 카드 핀: HEX / RGB 복사 및 save 무동작
    let HotkeyOutcome::PinFromClipboard(t1) = s.on_hotkey("pin") else { panic!() };
    assert!(s.commit_clipboard_pin(t1, ClipboardPinRead::Color(ink_domain::pin::parse_color("#1A2B3C").unwrap())));
    assert_eq!(s.pin_count(), 1);
    assert_eq!(w.pins.0.lock().unwrap().visible.get(&1), Some(&true));
    assert_eq!(w.pins.0.lock().unwrap().specs.get(&1).unwrap().base_logical, (240.0, 124.0));

    s.pin_copy(1).unwrap();
    s.pin_copy_rgb(1).unwrap();
    s.pin_save(1);
    assert_eq!(w.desk.0.lock().unwrap().texts, vec!["#1A2B3C", "rgb(26, 43, 60)"]);
    assert!(w.desk.0.lock().unwrap().saved.is_empty());

    // 2. 텍스트 핀: 최초 숨김(awaitFit) -> pin_fit 1회만 반영 -> 2회차 무시 -> 복사 시 전체 원본
    let HotkeyOutcome::PinFromClipboard(t2) = s.on_hotkey("pin") else { panic!() };
    assert!(s.commit_clipboard_pin(
        t2,
        ClipboardPinRead::Text {
            full: "FULL_ORIGINAL_TEXT".into(),
            display: "PREVIEW_TEXT".into(),
            truncated_lines: 3,
            truncated_chars: false,
        }
    ));
    assert_eq!(s.pin_count(), 2);
    assert_eq!(w.pins.0.lock().unwrap().visible.get(&2), Some(&false), "pin_fit 전까지는 숨김");

    s.pin_fit(2, 300.0, 90.0);
    assert_eq!(w.pins.0.lock().unwrap().visible.get(&2), Some(&true));
    assert_eq!(w.pins.0.lock().unwrap().specs.get(&2).unwrap().base_logical, (300.0, 90.0));

    s.pin_fit(2, 400.0, 200.0);
    assert_eq!(w.pins.0.lock().unwrap().specs.get(&2).unwrap().base_logical, (300.0, 90.0), "2회차 pin_fit 무시");

    s.pin_copy(2).unwrap();
    assert_eq!(w.desk.0.lock().unwrap().texts.last().map(String::as_str), Some("FULL_ORIGINAL_TEXT"));
    assert!(s.state().recent_captures.is_empty(), "클립보드 핀은 최근 캡처에 등록하지 않음");
}

#[test]
fn pin_toggle_상태기계와_숨김중_새핀_격리() {
    use ink_app::{ClipboardPinRead, HotkeyOutcome};
    let w = world();
    let mut s = service(&w);

    // 0개일 때 안내
    assert_eq!(s.on_hotkey("pinToggle"), HotkeyOutcome::Pin);
    assert_eq!(w.last_island().unwrap().text, "화면에 붙인 항목이 없어요");

    // 핀 2개 생성
    pin_row(&mut s);
    pin_row(&mut s);
    assert_eq!((s.state().pins, s.state().hidden_pins), (2, 0));

    // 숨기기 -> 2개 모두 숨김
    assert_eq!(s.on_hotkey("pinToggle"), HotkeyOutcome::Pin);
    assert_eq!((s.state().pins, s.state().hidden_pins), (2, 2));
    assert_eq!(w.pins.0.lock().unwrap().visible.get(&1), Some(&false));
    assert_eq!(w.pins.0.lock().unwrap().visible.get(&2), Some(&false));

    // 숨김 중 새 핀 추가 -> 새 핀(3번)만 즉시 표시, 기존(1,2)은 계속 숨김
    let HotkeyOutcome::PinFromClipboard(t3) = s.on_hotkey("pin") else { panic!() };
    assert!(s.commit_clipboard_pin(t3, ClipboardPinRead::Color(ink_domain::pin::parse_color("#00FF00").unwrap())));
    assert_eq!((s.state().pins, s.state().hidden_pins), (3, 2));
    assert_eq!(w.pins.0.lock().unwrap().visible.get(&1), Some(&false));
    assert_eq!(w.pins.0.lock().unwrap().visible.get(&2), Some(&false));
    assert_eq!(w.pins.0.lock().unwrap().visible.get(&3), Some(&true));

    // 보이는 핀(3번)이 1개 이상이므로 다시 누르면 전부 숨김
    assert_eq!(s.on_hotkey("pinToggle"), HotkeyOutcome::Pin);
    assert_eq!((s.state().pins, s.state().hidden_pins), (3, 3));

    // 전부 숨겨진 상태에서 다시 누르면 전체 rescue + 전체 보임
    let before_rescue = w.pins.0.lock().unwrap().rescued;
    assert_eq!(s.on_hotkey("pinToggle"), HotkeyOutcome::Pin);
    assert_eq!((s.state().pins, s.state().hidden_pins), (3, 0));
    assert!(w.pins.0.lock().unwrap().rescued > before_rescue);
    assert_eq!(w.pins.0.lock().unwrap().visible.values().filter(|&&v| v).count(), 3);
}

#[test]
fn 모드_매트릭스_capture_draw_무시_및_live_zoom_보류_전환_안정성() {
    use ink_app::{ClipboardPinRead, DrawFinish, HotkeyOutcome};
    let w = world();
    let mut s = service(&w);
    s.set_magnifier(w.magnifier_port());

    // Capture 중 무시
    s.on_hotkey("region");
    assert_eq!(s.on_hotkey("pin"), HotkeyOutcome::Ignored);
    assert_eq!(s.on_hotkey("pinToggle"), HotkeyOutcome::Ignored);
    s.end_capture();

    // Draw 중 무시
    s.on_hotkey("draw");
    assert_eq!(s.on_hotkey("pin"), HotkeyOutcome::Ignored);
    assert_eq!(s.on_hotkey("pinToggle"), HotkeyOutcome::Ignored);
    s.draw_finish(DrawFinish { session: 2, keep: false, kept: None, ..Default::default() });

    // LiveZoom 중 pin 생성 및 pinToggle 복원은 보류됨 (LiveZoom -> Draw 전환 시에도 깜박 노출 0)
    s.on_hotkey("zoom");
    assert!(matches!(s.mode(), Mode::LiveZoom { .. }));
    let HotkeyOutcome::PinFromClipboard(t1) = s.on_hotkey("pin") else { panic!() };
    assert!(s.commit_clipboard_pin(t1, ClipboardPinRead::Color(ink_domain::pin::parse_color("#123456").unwrap())));
    assert_eq!(w.pins.0.lock().unwrap().visible.get(&1), Some(&false), "LiveZoom 중에는 보류");

    // LiveZoom -> Draw 직접 전환 시에도 아직 보류 상태 유지
    s.on_hotkey("draw");
    assert!(matches!(s.mode(), Mode::Draw { .. }));
    assert_eq!(w.pins.0.lock().unwrap().visible.get(&1), Some(&false), "Draw 전환 중에도 깜박 노출 없음");

    // Draw 종료 후 Idle 복귀 시 일괄 표시
    let draw_session = match s.mode() {
        Mode::Draw { session, .. } => session,
        _ => panic!(),
    };
    s.draw_finish(DrawFinish { session: draw_session, keep: false, kept: None, ..Default::default() });
    assert_eq!(s.mode(), Mode::Idle);
    assert_eq!(w.pins.0.lock().unwrap().visible.get(&1), Some(&true), "Idle 복귀 시 보류 핀 일괄 표시");
}

#[test]
fn 상한_픽셀예산_디스플레이구조_및_외부_창파괴_동기화() {
    use ink_app::{ClipboardPinRead, HotkeyOutcome, SystemEvent};
    use ink_domain::pin::{MAX_PINS, MAX_TOTAL_PIN_PIXELS};
    let w = world();
    let mut s = service(&w);

    // 1. 이미지 픽셀 예산을 48MP(4000x4000 * 3)로 꽉 채움
    let big_w = 4000u32;
    let big_h = 4000u32;
    assert_eq!(u64::from(big_w) * u64::from(big_h) * 3, MAX_TOTAL_PIN_PIXELS);
    let big_px = std::sync::Arc::new(vec![0u8; (big_w * big_h * 4) as usize]);
    for _ in 0..3 {
        let HotkeyOutcome::PinFromClipboard(t) = s.on_hotkey("pin") else { panic!() };
        assert!(s.commit_clipboard_pin(
            t,
            ClipboardPinRead::Image { w: big_w, h: big_h, bgra: big_px.clone(), has_alpha: false, encoded_png: None }
        ));
    }
    // 4번째 1x1 이미지 핀은 예산 초과로 거절되지만, 색상/텍스트(0 px)는 허용된다
    let HotkeyOutcome::PinFromClipboard(t_img) = s.on_hotkey("pin") else { panic!() };
    assert!(!s.commit_clipboard_pin(
        t_img,
        ClipboardPinRead::Image { w: 1, h: 1, bgra: std::sync::Arc::new(vec![0, 0, 0, 255]), has_alpha: false, encoded_png: None }
    ));
    let HotkeyOutcome::PinFromClipboard(t_col) = s.on_hotkey("pin") else { panic!() };
    assert!(s.commit_clipboard_pin(t_col, ClipboardPinRead::Color(ink_domain::pin::parse_color("#FFFFFF").unwrap())));
    assert_eq!(s.pin_count(), 4);

    // 2. MAX_PINS(20) 도달 시 21번째 거절 + 모두 닫기 버튼 섬
    while s.pin_count() < MAX_PINS {
        let HotkeyOutcome::PinFromClipboard(t) = s.on_hotkey("pin") else { panic!() };
        assert!(s.commit_clipboard_pin(t, ClipboardPinRead::Color(ink_domain::pin::parse_color("#000000").unwrap())));
    }
    let island_over = s.on_hotkey("pin");
    assert_eq!(island_over, HotkeyOutcome::Pin);
    assert_eq!(w.last_island().unwrap().button.unwrap().action, "pins.closeAll");

    // 3. DisplayChange -> rescue 호출 & 외부 창 파괴 동기화
    let before_rescue = w.pins.0.lock().unwrap().rescued;
    s.on_system_event(SystemEvent::DisplayChange);
    assert_eq!(w.pins.0.lock().unwrap().rescued, before_rescue + 1);

    s.on_pin_window_destroyed(1);
    assert_eq!(s.pin_count(), MAX_PINS - 1);
}

#[test]
fn 비동기_오픈실패_롤백_임시fit승격_멱등hide_all_리플로우_및_7종테마_배정() {
    use ink_app::{ClipboardPinRead, HotkeyOutcome};
    let w = world();
    let mut s = service(&w);

    // 1. 비동기 창 오픈 실패 롤백
    pin_row(&mut s);
    assert_eq!(s.pin_count(), 1);
    {
        // 실제 pins.rs는 builder.build() 실패 시 store.remove_if_present(1) 뒤 on_pin_open_failed(1)을 부른다.
        let mut board = w.pins.0.lock().unwrap();
        board.open.remove(&1);
        board.specs.remove(&1);
        board.visible.remove(&1);
    }
    s.on_pin_open_failed(1);
    assert_eq!(s.pin_count(), 0);
    assert_eq!(s.state().pins, 0);
    assert_eq!(w.last_island().unwrap().text, "붙인 창을 열지 못했어요");

    // 2. hideAll 멱등성(보일 때 숨기고, 이미 숨김 상태에서 다시 불러도 다시 뜨지 않음)
    pin_row(&mut s);
    pin_row(&mut s);
    assert_eq!(s.hide_all_pins(), 2);
    assert_eq!(s.state().hidden_pins, 2);
    assert_eq!(s.hide_all_pins(), 0, "이미 모두 숨김 상태면 멱등 무동작");
    assert_eq!(s.state().hidden_pins, 2);
    s.pin_close_all();

    // 3. 800ms 임시 fit 뒤 늦은 DOM 실측 승격 시 현재 드래그 위치 보존 + 설정 변경 시 pin_reflow
    assert!(s.update_setting("pin.themeMode", &serde_json::json!("by-kind")).ok);
    let HotkeyOutcome::PinFromClipboard(t) = s.on_hotkey("pin") else { panic!() };
    assert!(s.commit_clipboard_pin(
        t,
        ClipboardPinRead::Text {
            full: "Hello ShookShok".into(),
            display: "Hello ShookShok".into(),
            truncated_lines: 0,
            truncated_chars: false,
        }
    ));
    let id = *w.pins.0.lock().unwrap().open.keys().next_back().unwrap();
    assert_eq!(w.pins.0.lock().unwrap().specs.get(&id).unwrap().theme_id, "butter-note");
    s.pin_fit_provisional(id, 320.0, 140.0);
    // 사용자가 임시 창을 (600, 300)으로 드래그했다고 가정
    {
        let mut board = w.pins.0.lock().unwrap();
        board.open.insert(id, (PhysRect::new(600, 300, 320, 140), 320, 140));
    }
    // 늦게 도착한 실제 DOM 측정이 승격되며 드래그 위치 (600, 300)를 보존
    s.pin_fit(id, 410.0, 210.0);
    assert_eq!(w.pins.0.lock().unwrap().open.get(&id).unwrap().0, PhysRect::new(600, 300, 410, 210));
    // 설정을 단일 'studio-window'로 바꾸면 실시간 style_updates 전송 + layout_rev 2
    s.update_setting("pin.theme", &serde_json::json!("studio-window"));
    s.update_setting("pin.themeMode", &serde_json::json!("single"));
    let latest_rev = w.pins.0.lock().unwrap().specs.get(&id).unwrap().layout_rev;
    assert!(latest_rev >= 2);
    // 구세대 rev는 무시되고 최신 rev만 (600, 300) 자리에서 크기만 420x240으로 리플로우
    s.pin_reflow(id, latest_rev - 1, 150.0, 80.0);
    assert_eq!(w.pins.0.lock().unwrap().open.get(&id).unwrap().0, PhysRect::new(600, 300, 410, 210));
    s.pin_reflow(id, latest_rev, 420.0, 240.0);
    assert_eq!(w.pins.0.lock().unwrap().open.get(&id).unwrap().0, PhysRect::new(600, 300, 420, 240));
}

#[test]
fn 텍스트_핀_수정시_원본과_호스트_표시가_동기화되고_복사에_수정본이_반영된다() {
    use ink_app::{ClipboardPinRead, HotkeyOutcome};
    let w = world();
    let mut s = service(&w);

    // 1. 색상 핀·이미지 핀에는 텍스트 조회/수정이 거부된다
    pin_row(&mut s); // id = 1 (Image)
    assert_eq!(s.pin_full_text(1), None);
    assert!(s.pin_update_text(1, "should fail").is_err());

    let HotkeyOutcome::PinFromClipboard(t_col) = s.on_hotkey("pin") else { panic!() };
    assert!(s.commit_clipboard_pin(t_col, ClipboardPinRead::Color(ink_domain::pin::parse_color("#123456").unwrap()))); // id = 2
    assert_eq!(s.pin_full_text(2), None);
    assert!(s.pin_update_text(2, "should fail").is_err());

    // 2. 잘린 대용량 텍스트 핀 생성 -> pin_full_text로 전체 원문 조회 -> 수정 -> 복사 시 전체 수정본 반영
    let original_full = (1..=205).map(|i| format!("원문-{i}")).collect::<Vec<_>>().join("\n");
    let normalized_init = ink_domain::pin::normalize_pin_text_edit(&original_full);
    let HotkeyOutcome::PinFromClipboard(t_txt) = s.on_hotkey("pin") else { panic!() };
    assert!(s.commit_clipboard_pin(
        t_txt,
        ClipboardPinRead::Text {
            full: normalized_init.full.clone(),
            display: normalized_init.display.clone(),
            truncated_lines: normalized_init.truncated_lines,
            truncated_chars: normalized_init.truncated_chars,
        }
    )); // id = 3

    assert_eq!(s.pin_full_text(3).as_deref(), Some(original_full.as_str()));

    let edited_full = format!("다듬은 첫 줄\r\n{}\r\n다듬은 마지막 줄", original_full);
    let updated = s.pin_update_text(3, &edited_full).expect("텍스트 핀 수정 성공");
    assert_eq!(updated.truncated_lines, 7);
    assert!(!updated.truncated_chars);
    assert!(!updated.trimmed_bytes);
    assert!(updated.display.starts_with("다듬은 첫 줄\n원문-1"));

    // 호스트(PinStore 대역)에도 표시본이 갱신됐는지 확인
    let host_updates = w.pins.0.lock().unwrap().text_updates.clone();
    assert_eq!(host_updates.len(), 1);
    assert_eq!(host_updates[0].0, 3);
    assert_eq!(host_updates[0].2, 7);

    // 전체 복사 시 수정 전 원문이 아닌 수정된 전체 원문(줄바꿈 \n 정규화)이 클립보드에 들어가야 한다
    s.pin_copy(3).unwrap();
    let want_copied = edited_full.replace("\r\n", "\n");
    assert_eq!(w.desk.0.lock().unwrap().texts.last().map(String::as_str), Some(want_copied.as_str()));
    assert_eq!(s.pin_full_text(3).as_deref(), Some(want_copied.as_str()));

    // 3. 짧은 텍스트·색상 코드 모양·빈 문자열 수정도 텍스트 핀으로 유지된다
    let hex_edit = s.pin_update_text(3, "#FF5733").unwrap();
    assert_eq!(hex_edit.display, "#FF5733");
    assert_eq!(hex_edit.truncated_lines, 0);
    s.pin_copy(3).unwrap();
    assert_eq!(w.desk.0.lock().unwrap().texts.last().map(String::as_str), Some("#FF5733"));

    let empty_edit = s.pin_update_text(3, "").unwrap();
    assert_eq!(empty_edit.display, "");
    assert_eq!(s.pin_full_text(3).as_deref(), Some(""));
}
