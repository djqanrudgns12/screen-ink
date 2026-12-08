//! 클립보드 보관함(Phase 2): 전역 단축키(Alt+V / Option+V), 우클릭 핀 고정, 이미지 판서 진입.

use ink_app::{ClipboardPinRead, HotkeyOutcome, InkService};
use ink_domain::mode::Mode;
use ink_domain::pin::MAX_PINS;
use ink_domain::shortcuts::Platform;
use ink_platform_fake::FakeWorld;

fn service(w: &FakeWorld) -> InkService {
    let mut s = InkService::new(w.ports(), Platform::Win, "test");
    s.start();
    s
}

#[test]
fn 보관함_단축키는_전역_상태로_라우팅되고_단축키_정지시_무시된다() {
    let w = FakeWorld::new();
    let mut s = service(&w);

    assert_eq!(s.on_hotkey("clipboardVault"), HotkeyOutcome::ClipboardVault);

    s.set_hotkeys_enabled(false);
    assert_eq!(s.on_hotkey("clipboardVault"), HotkeyOutcome::Ignored);
}

#[test]
fn 보관함_핀고정은_공유_파이프라인과_최대개수_상한을_따른다() {
    let w = FakeWorld::new();
    let mut s = service(&w);

    assert!(s.pin_from_vault(ClipboardPinRead::Text {
        full: "보관함 메모".into(),
        display: "보관함 메모".into(),
        truncated_lines: 0,
        truncated_chars: false,
    }));
    assert_eq!(s.pin_count(), 1);
    assert!(w.pins.0.lock().unwrap().open.contains_key(&1));

    // 최대 개수 채우기
    let bgra = std::sync::Arc::new(vec![255u8; 4 * 4 * 4]);
    for _ in 1..MAX_PINS {
        assert!(s.pin_from_vault(ClipboardPinRead::Image {
            w: 4,
            h: 4,
            bgra: bgra.clone(),
            has_alpha: false,
            encoded_png: None,
        }));
    }
    assert_eq!(s.pin_count(), MAX_PINS);
    assert!(!s.pin_from_vault(ClipboardPinRead::Empty));
}

#[test]
fn 보관함_이미지로_바로_판서를_시작할_수_있다() {
    let w = FakeWorld::new();
    let mut s = service(&w);

    let bgra = vec![200u8; 320 * 240 * 4];
    assert!(s.start_draw_with_image(320, 240, bgra));
    assert!(matches!(s.mode(), Mode::Draw { board: false, .. }));
}
