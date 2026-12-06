//! 모니터 배치(M1): CG 디스플레이 목록 + NSScreen 작업 영역 → [`coords::Space`].
//! 커서 위치·옮기기·⌥ 상태도 여기(모두 CG 전역 포인트 → `Space`로 변환).

use crate::coords::{cocoa_to_cg, RectF, ScreenInfo, Space};
use ink_domain::geometry::PhysPoint;
use objc2::rc::Retained;
use objc2::MainThreadMarker;
use objc2_app_kit::NSScreen;
use objc2_core_graphics::{
    CGAssociateMouseAndMouseCursorPosition, CGDisplayBounds, CGDisplayCopyDisplayMode, CGDisplayMirrorsDisplay, CGDisplayMode, CGEvent, CGEventFlags, CGEventSource,
    CGEventSourceStateID, CGGetActiveDisplayList, CGMainDisplayID, CGWarpMouseCursorPosition,
};
use objc2_core_foundation::{CGPoint, CGRect};
use objc2_foundation::{NSNumber, NSString};
use std::collections::HashMap;

fn rect(r: CGRect) -> RectF {
    RectF::new(r.origin.x, r.origin.y, r.size.width, r.size.height)
}

/// display id → 작업 영역(CG 전역 포인트). NSScreen은 메인 스레드에서만 읽을 수 있어, 아니면 빈 표.
fn visible_frames() -> HashMap<u32, RectF> {
    let Some(mtm) = MainThreadMarker::new() else { return HashMap::new() };
    let screens = NSScreen::screens(mtm);
    let Some(first) = screens.firstObject() else { return HashMap::new() };
    // Cocoa 원점 = screens[0](메뉴 막대가 있는 주 화면)의 왼쪽 아래
    let primary_h = first.frame().size.height;
    let key = NSString::from_str("NSScreenNumber");
    let mut out = HashMap::new();
    for s in screens.iter() {
        let desc = s.deviceDescription();
        let Some(num) = desc.objectForKey(&key) else { continue };
        let Ok(num) = Retained::downcast::<NSNumber>(num) else { continue };
        let v = s.visibleFrame();
        out.insert(num.unsignedIntValue(), cocoa_to_cg(RectF::new(v.origin.x, v.origin.y, v.size.width, v.size.height), primary_h));
    }
    out
}

/// 켜져 있는 화면(미러 사본 제외)의 사실값.
pub fn screens() -> Vec<ScreenInfo> {
    let mut ids = [0u32; 16];
    let mut n = 0u32;
    // SAFETY: 버퍼 길이를 함께 넘긴다.
    let err = unsafe { CGGetActiveDisplayList(ids.len() as u32, ids.as_mut_ptr(), &mut n) };
    if err.0 != 0 {
        log::warn!("CGGetActiveDisplayList failed: {}", err.0);
        return Vec::new();
    }
    let main = CGMainDisplayID();
    let visible = visible_frames();
    ids[..n as usize]
        .iter()
        .filter(|&&id| CGDisplayMirrorsDisplay(id) == 0)
        .map(|&id| {
            let frame = rect(CGDisplayBounds(id));
            let mode = CGDisplayCopyDisplayMode(id);
            let (pw, w) = (CGDisplayMode::pixel_width(mode.as_deref()), CGDisplayMode::width(mode.as_deref()));
            let scale = if pw > 0 && w > 0 { pw as f64 / w as f64 } else { 1.0 };
            ScreenInfo { display: id, frame, visible: visible.get(&id).copied().unwrap_or(frame), scale, primary: id == main }
        })
        .collect()
}

pub fn space() -> Space {
    Space::new(&screens())
}

/// Cocoa 글로벌 포인트(주 화면 왼쪽 아래 원점) → CG 전역 포인트(주 화면 왼쪽 위 원점).
pub fn cocoa_point_to_cg(x: f64, y: f64, primary_height: f64) -> (f64, f64) {
    (x, primary_height - y)
}

/// 커서(CG 전역 포인트). `primary_height > 0`이고 메인 스레드이면 `NSEvent::mouseLocation()`으로 0-할당 조회한다(B-11).
pub fn cursor_pt_with_primary_height(primary_height: f64) -> (f64, f64) {
    if primary_height > 0.0 && MainThreadMarker::new().is_some() {
        let pt = objc2_app_kit::NSEvent::mouseLocation();
        return cocoa_point_to_cg(pt.x, pt.y, primary_height);
    }
    cursor_pt()
}

/// 커서(CG 전역 포인트).
pub fn cursor_pt() -> (f64, f64) {
    let e = CGEvent::new(None);
    let p = CGEvent::location(e.as_deref());
    (p.x, p.y)
}

/// 한 번의 커서 조회에서 물리 px 좌표와 CG 전역 포인트를 함께 도출한다.
pub fn cursor_sample(space: &Space) -> (PhysPoint, (f64, f64)) {
    let pt = cursor_pt_with_primary_height(space.primary_height);
    (space.to_phys(pt.0, pt.1), pt)
}

pub fn cursor(space: &Space) -> PhysPoint {
    cursor_sample(space).0
}

/// 주 마우스 단추(왼쪽)를 지금 누르고 있는지. 메인 스레드면 AppKit(`NSEvent.pressedMouseButtons`, 세 손가락 끌기 등
/// 시스템이 합성한 누름 포함), 아니면 CG 세션 상태로 읽는다(핀 끌기 끝 판정).
pub fn left_button_down() -> bool {
    if MainThreadMarker::new().is_some() {
        return objc2_app_kit::NSEvent::pressedMouseButtons() & 1 != 0;
    }
    CGEventSource::button_state(CGEventSourceStateID::CombinedSessionState, objc2_core_graphics::CGMouseButton::Left)
}

/// WASD 1 px 이동·스크롤 커서 위치 지정. 포인트로 돌려 옮기고 0.25s 입력 억제를 바로 푼다.
pub fn set_cursor(space: &Space, p: PhysPoint) {
    let (x, y) = space.to_points(p);
    let r = CGWarpMouseCursorPosition(CGPoint { x, y });
    if r.0 != 0 {
        log::debug!("CGWarpMouseCursorPosition failed: {}", r.0);
    } else {
        // CGWarpMouseCursorPosition 뒤 기본 0.25초 사용자 마우스 억제 때문에 틱 일시 정지 판정이 늦지 않도록 즉시 재연결한다.
        let _ = CGAssociateMouseAndMouseCursorPosition(true);
    }
}

/// ⌥(Option)를 누르고 있는지.
pub fn alt_down() -> bool {
    CGEventSource::flags_state(CGEventSourceStateID::CombinedSessionState).contains(CGEventFlags::MaskAlternate)
}

/// ⇧(Shift)를 누르고 있는지.
pub fn shift_down() -> bool {
    CGEventSource::flags_state(CGEventSourceStateID::CombinedSessionState).contains(CGEventFlags::MaskShift)
}

/// ⌘·⌃·⌥·⇧ 중 하나라도 누르고 있는지(스크롤 캡처가 휠을 보내면 확대·가로 스크롤이 되는 조합).
pub fn any_modifier_down() -> bool {
    let flags = CGEventSource::flags_state(CGEventSourceStateID::CombinedSessionState);
    [CGEventFlags::MaskCommand, CGEventFlags::MaskControl, CGEventFlags::MaskAlternate, CGEventFlags::MaskShift]
        .into_iter()
        .any(|m| flags.contains(m))
}

/// 대상 디스플레이의 현재 주사율(Hz). 조회 불가 또는 0 이하(가상/VRR 미보고)면 60.0을 반환한다.
pub fn refresh_hz(display: u32) -> f64 {
    mode_refresh_hz(display).map_or(60.0, |hz| hz.clamp(30.0, 240.0))
}

/// `CGDisplayMode` 주사율(Hz). 내장 화면·가상 화면처럼 0을 주면 None. 아무 스레드에서나.
pub fn mode_refresh_hz(display: u32) -> Option<f64> {
    let mode = CGDisplayCopyDisplayMode(display);
    let hz = CGDisplayMode::refresh_rate(mode.as_deref());
    (hz.is_finite() && hz > 1.0).then_some(hz)
}

/// 그 화면의 최대 주사율(`NSScreen.maximumFramesPerSecond`, ProMotion이면 120). 메인 스레드가 아니거나 못 찾으면 None.
pub fn screen_max_fps(display: u32) -> Option<f64> {
    let mtm = MainThreadMarker::new()?;
    let key = NSString::from_str("NSScreenNumber");
    for s in NSScreen::screens(mtm).iter() {
        let desc = s.deviceDescription();
        let Some(num) = desc.objectForKey(&key) else { continue };
        let Ok(num) = Retained::downcast::<NSNumber>(num) else { continue };
        if num.unsignedIntValue() == display {
            let fps = s.maximumFramesPerSecond();
            return (fps > 0).then_some(fps as f64);
        }
    }
    None
}

/// 확대 틱 주사율: `NSScreen` 최대 fps → `CGDisplayMode` → 60 Hz(`vsync::pick_refresh_hz`).
pub fn tick_refresh_hz(display: u32) -> f64 {
    crate::vsync::pick_refresh_hz(screen_max_fps(display), mode_refresh_hz(display))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cocoa_포인트에서_cg_전역_좌표_변환이_정확하다() {
        assert_eq!(cocoa_point_to_cg(100.0, 1080.0, 1080.0), (100.0, 0.0));
        assert_eq!(cocoa_point_to_cg(100.0, 0.0, 1080.0), (100.0, 1080.0));
        assert_eq!(cocoa_point_to_cg(640.0, 360.0, 1080.0), (640.0, 720.0));
        assert_eq!(cocoa_point_to_cg(-200.0, 150.0, 900.0), (-200.0, 750.0));
    }

    #[test]
    fn 확대_틱_주사율은_메인_스레드_밖에서도_화면_모드나_60hz로_정해진다() {
        let main = CGMainDisplayID();
        // 시험 스레드는 메인이 아니다 — NSScreen은 읽지 않고(None) CGDisplayMode → 60 Hz로 간다
        assert_eq!(screen_max_fps(main), None);
        let hz = tick_refresh_hz(main);
        assert!(hz.is_finite() && hz > 1.0, "{hz}");
        assert_eq!(hz, mode_refresh_hz(main).unwrap_or(60.0));
        assert_eq!(tick_refresh_hz(u32::MAX), 60.0, "없는 화면");
    }
}
