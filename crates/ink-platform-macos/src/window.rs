//! 우리 창의 층·Space 동작·캡처 제외(M7·M8). Tauri 창의 `ns_window()` 포인터를 받는다.
//! 메인 스레드에서만 부른다(AppKit 규칙).
//!
//! 전체 화면 앱 위에 뜨기: 일반 `NSWindow`는 `NSWindowStyleMaskNonactivatingPanel`을 무시하고 다른 앱의 전체 화면
//! Space로 점프한다. 따라서 패널 창은 생성 시점(`patches/tao` `TaoPanel`)부터 실제 `NSPanel` + `NonactivatingPanel`로
//! 할당한다(실행 중 `object_setClass` 금지 — WebKit/AppKit KVO 체인 파괴 방지).
//! 여기서는 이미 `TaoPanel`로 생성된 창에 층·Space·그림자 등 공개 AppKit 속성만 맞춘다.

use crate::coords::{Placed, RectF, Space};
use ink_domain::geometry::PhysRect;
use objc2::msg_send;
use objc2::runtime::{AnyObject, Bool};
use objc2::{sel, ClassType};
use objc2_app_kit::NSPanel;
use objc2::MainThreadMarker;
use objc2_app_kit::NSScreen;
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use std::ffi::c_void;

/// `patches/tao` `create_window`가 키 획득 가능 `TaoPanel`을 생성하도록 알리는 센티넬 태그.
pub const PANEL_KEY_TAG: &str = "__ink_panel_key__";
/// `patches/tao` `create_window`가 비-키 `TaoPanel`을 생성하도록 알리는 센티넬 태그.
pub const PANEL_NOKEY_TAG: &str = "__ink_panel_nokey__";

/// `NSWindowCollectionBehavior` 상호배타 비트 충돌(`CanJoinAllSpaces` vs `MoveToActiveSpace`)을 금지하는 정책(`LC-04`).
/// 기존 비트에 `|`로 누적하지 않고 매번 전체 비트마스크를 계산해 덮어쓴다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpacePolicy {
    /// 모든 Space · 고정 · 창 순환 제외 · 전체 화면 보조(오버레이·섬·핀 등).
    AllSpaces,
    /// 현재 활성 Space로 이동 · 창 순환 제외 · 전체 화면 보조(업데이트 창 등 비활성화 일반 창).
    MoveToActive,
    /// 시스템 기본 Space 관리.
    Managed,
}

impl SpacePolicy {
    pub const fn behavior_bits(self) -> usize {
        const CAN_JOIN_ALL_SPACES: usize = 1 << 0;
        const MOVE_TO_ACTIVE_SPACE: usize = 1 << 1;
        const STATIONARY: usize = 1 << 4;
        const IGNORES_CYCLE: usize = 1 << 6;
        const FULL_SCREEN_AUX: usize = 1 << 8;
        match self {
            Self::AllSpaces => CAN_JOIN_ALL_SPACES | STATIONARY | IGNORES_CYCLE | FULL_SCREEN_AUX,
            Self::MoveToActive => MOVE_TO_ACTIVE_SPACE | IGNORES_CYCLE | FULL_SCREEN_AUX,
            Self::Managed => 0,
        }
    }
}

extern "C" {
    fn CGShieldingWindowLevel() -> i32;
}

/// 캡처·판서·확대 층 = `CGShieldingWindowLevel()`(화면 잡기용 최상층, 커서 바로 아래). 예전 값 1000(화면 보호기 층)은
/// 같은 층에 화면 크기 창을 두는 다른 앱(Electron 앱 등)이 정지 화면(999)을 덮어, 전체 화면 앱 위에서 F1이 캡처로
/// 안 바뀐 것처럼 보였다(2026-11-28 맥 실기·시험 가림 창으로 확인).
pub fn overlay_level() -> isize {
    // SAFETY: 인자 없는 CoreGraphics 조회 함수.
    unsafe { CGShieldingWindowLevel() as isize }
}

/// 섬은 오버레이 위에(커서 층보다는 아래).
pub fn island_level() -> isize {
    overlay_level() + 1
}
/// 팝오버 = `NSPopUpMenuWindowLevel`(메뉴 막대 위, 오버레이 아래).
pub const POPOVER_LEVEL: isize = 101;
/// 화면 고정 핀 = `NSFloatingWindowLevel`(일반 앱 위, 메뉴 막대·팝오버·오버레이·섬 아래).
pub const PIN_LEVEL: isize = 3;
/// 일반 AppKit 창 레벨(`NSNormalWindowLevel`).
pub const NORMAL_LEVEL: isize = 0;
/// 보더리스 타이머 전체화면 레벨(`NSMainMenuWindowLevel(24) + 1`, 메뉴 막대·Dock 위, 팝오버·F1 오버레이 아래).
pub const FULLSCREEN_TIMER_LEVEL: isize = 25;
/// 외부 서식 도구막대(`ink-pinbar`) = 핀 창 바로 위 층(메뉴 막대·팝오버·오버레이·섬 아래).
pub const PIN_TOOLBAR_LEVEL: isize = PIN_LEVEL + 1;

/// 창 역할.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// 모니터별 정지 화면 오버레이
    Overlay,
    /// 실시간 확대 HUD(비-키 패널)
    ZoomHud,
    /// 섬(결과·안내)
    Island,
    /// 트레이 팝오버(메뉴 막대 바로 위 층)
    Popover,
    /// 녹화 범위 꺾쇠(메뉴 막대 위 층이지만 그림자·키 입력 없음)
    RecordFrame,
    /// 클립보드 붙이기 핀(활성화하지 않는 키 패널, 모든 Space·전체 화면 위)
    Pin,
    /// 외부 서식 도구막대(`ink-pinbar`, 비-키 패널)
    PinToolbar,
}

fn window<'a>(ns_window: *mut c_void) -> Option<&'a AnyObject> {
    // SAFETY: Tauri가 돌려준 NSWindow 포인터(창이 살아 있는 동안 유효).
    unsafe { (ns_window as *const AnyObject).as_ref() }
}

fn finite_ns_rect(x: f64, y: f64, w: f64, h: f64) -> Option<NSRect> {
    let r = crate::coords::finite_rect(x, y, w, h)?;
    Some(NSRect::new(NSPoint::new(r.x, r.y), NSSize::new(r.w, r.h)))
}

/// 패널·층·Space 동작·그림자를 역할에 맞춘다(생성 시점에 이미 `TaoPanel`이어야 하며 `object_setClass`는 쓰지 않는다).
pub fn configure(ns_window: *mut c_void, role: Role) {
    if MainThreadMarker::new().is_none() {
        log::warn!("configure({role:?}) called off main thread");
        return;
    }
    let Some(w) = window(ns_window) else { return };
    crate::guard::objc_guard("window::configure", || {
        // SAFETY: Objective-C 공개 메서드(isKindOfClass: / setLevel: / setCollectionBehavior: / setHasShadow: / setHidesOnDeactivate:), 메인 스레드.
        let is_panel: Bool = unsafe { msg_send![w, isKindOfClass: NSPanel::class()] };
        if !is_panel.as_bool() {
            log::error!(
                "configure({role:?}) expected NSPanel (TaoPanel), got {:?} — check tabbing_identifier sentinel",
                w.class().name()
            );
        }
        let level = match role {
            Role::Overlay | Role::ZoomHud => overlay_level(),
            Role::Island => island_level(),
            Role::Popover | Role::RecordFrame => POPOVER_LEVEL,
            Role::Pin => PIN_LEVEL,
            Role::PinToolbar => PIN_TOOLBAR_LEVEL,
        };
        let has_shadow = role == Role::Popover;
        // SAFETY: NSWindow 공개 메서드, 인자 형식은 NSInteger·NSUInteger·BOOL.
        unsafe {
            let _: () = msg_send![w, setLevel: level];
            let _: () = msg_send![w, setCollectionBehavior: SpacePolicy::AllSpaces.behavior_bits()];
            let _: () = msg_send![w, setHasShadow: has_shadow];
            let _: () = msg_send![w, setHidesOnDeactivate: false];
        }
    });
}

/// Class A 창(`ink-settings`, `ink-popover`)에 네이티브 투명 배경·레이어 라운드 클립·네이티브 그림자를 적용한다.
/// AppKit이 소유한 `contentView` 레이어는 교체하지 않고 속성만 조정한다.
pub fn configure_native_chrome(ns_window: *mut c_void, corner_radius: f64) {
    configure_native_chrome_with_border(ns_window, corner_radius, None);
}

/// Class A 창에 연속(`continuous`) 모서리 클립·네이티브 그림자·선택적 1px 광학 테두리(`border_rgba`)를 적용한다.
pub fn configure_native_chrome_with_border(ns_window: *mut c_void, corner_radius: f64, border_rgba: Option<[f64; 4]>) {
    if MainThreadMarker::new().is_none() || !corner_radius.is_finite() || corner_radius < 0.0 {
        return;
    }
    let Some(w) = window(ns_window) else { return };
    crate::guard::objc_guard("window::configure_native_chrome_with_border", || {
        // SAFETY: AppKit NSWindow·NSColor·NSView·CALayer 공개 메서드(메인 스레드).
        unsafe {
            let clear: *mut AnyObject = msg_send![objc2::class!(NSColor), clearColor];
            let _: () = msg_send![w, setOpaque: false];
            if !clear.is_null() {
                let _: () = msg_send![w, setBackgroundColor: clear];
            }
            let _: () = msg_send![w, setHasShadow: true];
            let cv: *mut AnyObject = msg_send![w, contentView];
            if !cv.is_null() {
                let _: () = msg_send![cv, setWantsLayer: true];
                let layer: *mut AnyObject = msg_send![cv, layer];
                if !layer.is_null() {
                    let _: () = msg_send![layer, setCornerRadius: corner_radius];
                    let has_curve: Bool = msg_send![layer, respondsToSelector: sel!(setCornerCurve:)];
                    if has_curve.as_bool() {
                        let curve = NSString::from_str("continuous");
                        let _: () = msg_send![layer, setCornerCurve: &*curve];
                    }
                    let _: () = msg_send![layer, setMasksToBounds: true];
                    let ca_layer = &*(layer as *const objc2_quartz_core::CALayer);
                    if let Some([r, g, b, a]) = border_rgba {
                        let border = objc2_core_graphics::CGColor::new_srgb(r, g, b, a);
                        ca_layer.setBorderWidth(1.0);
                        ca_layer.setBorderColor(Some(&border));
                    } else {
                        ca_layer.setBorderWidth(0.0);
                        ca_layer.setBorderColor(None);
                    }
                }
            }
            let _: () = msg_send![w, invalidateShadow];
        }
    });
}

/// 크기·배율·테두리 반경이 바뀐 뒤 네이티브 창 그림자 윤곽을 다시 계산한다.
pub fn invalidate_shadow(ns_window: *mut c_void) {
    if MainThreadMarker::new().is_none() {
        return;
    }
    let Some(w) = window(ns_window) else { return };
    // SAFETY: NSWindow 공개 메서드(메인 스레드).
    unsafe {
        let _: () = msg_send![w, invalidateShadow];
    }
}

/// 타이머 위젯 창(`ink-timer-*`)의 투명 배경·모서리 클립·그림자 유무를 원자적으로 맞춘다.
/// 최대화·전체화면에서는 `corner_radius = 0.0`, `has_shadow = false`로 호출해 외곽 유령 테두리/그림자를 없앤다.
pub fn configure_timer_chrome(ns_window: *mut c_void, corner_radius: f64, has_shadow: bool) {
    if MainThreadMarker::new().is_none() || !corner_radius.is_finite() || corner_radius < 0.0 {
        return;
    }
    let Some(w) = window(ns_window) else { return };
    crate::guard::objc_guard("window::configure_timer_chrome", || {
        // SAFETY: AppKit NSWindow·NSColor·NSView·CALayer 공개 메서드(메인 스레드).
        unsafe {
            let clear: *mut AnyObject = msg_send![objc2::class!(NSColor), clearColor];
            let _: () = msg_send![w, setOpaque: false];
            if !clear.is_null() {
                let _: () = msg_send![w, setBackgroundColor: clear];
            }
            let _: () = msg_send![w, setHasShadow: has_shadow];
            let cv: *mut AnyObject = msg_send![w, contentView];
            if !cv.is_null() {
                let _: () = msg_send![cv, setWantsLayer: true];
                let layer: *mut AnyObject = msg_send![cv, layer];
                if !layer.is_null() {
                    let _: () = msg_send![layer, setCornerRadius: corner_radius];
                    let has_curve: Bool = msg_send![layer, respondsToSelector: sel!(setCornerCurve:)];
                    if has_curve.as_bool() {
                        let curve = NSString::from_str("continuous");
                        let _: () = msg_send![layer, setCornerCurve: &*curve];
                    }
                    let _: () = msg_send![layer, setMasksToBounds: true];
                }
            }
            let _: () = msg_send![w, invalidateShadow];
        }
    });
}

/// 창의 AppKit Z 레벨을 설정한다(메인 스레드 전용).
pub fn set_window_level(ns_window: *mut c_void, level: isize) {
    if MainThreadMarker::new().is_none() {
        log::warn!("set_window_level called off main thread");
        return;
    }
    let Some(w) = window(ns_window) else { return };
    crate::guard::objc_guard("window::set_window_level", || {
        // SAFETY: NSWindow::setLevel: 공개 메서드(메인 스레드).
        unsafe {
            let _: () = msg_send![w, setLevel: level];
        }
    });
}

/// 스크린숏·화면 기록에 찍히지 않게 또는 다시 찍히게 설정한다(`NSWindowSharingNone` ↔ `NSWindowSharingReadOnly`).
pub fn set_capture_excluded(ns_window: *mut c_void, exclude: bool) -> bool {
    if MainThreadMarker::new().is_none() {
        log::warn!("set_capture_excluded called off main thread");
        return false;
    }
    let Some(w) = window(ns_window) else { return false };
    let sharing: usize = if exclude { 0 } else { 1 };
    crate::guard::objc_guard("window::set_capture_excluded", || {
        // SAFETY: NSWindow 공개 메서드(NSUInteger 0 = None, 1 = ReadOnly), 메인 스레드.
        unsafe {
            let _: () = msg_send![w, setSharingType: sharing];
        }
    })
    .is_some()
}

/// 스크린숏·화면 기록에 찍히지 않게(`NSWindowSharingNone`, Windows `WDA_EXCLUDEFROMCAPTURE`와 같은 뜻).
pub fn exclude_from_capture(ns_window: *mut c_void) -> bool {
    set_capture_excluded(ns_window, true)
}

/// 계약 모니터 경계(물리 px)에 창을 맞춘다 — 포인트로 돌려 Cocoa 좌표(왼쪽 아래 원점)로 놓는다.
/// 메뉴 막대·Dock 위까지 덮는다(테두리 없는 창은 화면 안으로 밀리지 않는다).
pub fn place(ns_window: *mut c_void, space: &Space, bounds: PhysRect) -> bool {
    let (Some(w), Some(mtm)) = (window(ns_window), MainThreadMarker::new()) else { return false };
    let Some(frame) = space.screen_of(bounds).and_then(|s| screen_frame(mtm, s)) else { return false };
    crate::guard::objc_guard("window::place", || {
        // SAFETY: NSWindow 공개 메서드.
        unsafe {
            let _: () = msg_send![w, setFrame: frame, display: false];
        }
    })
    .is_some()
}

fn primary_h_for_space(mtm: MainThreadMarker, space: &Space) -> Option<f64> {
    if space.primary_height.is_finite() && space.primary_height > 0.0 {
        Some(space.primary_height)
    } else {
        NSScreen::screens(mtm).firstObject().map(|p| p.frame().size.height)
    }
}

/// 계약 물리 px 사각형 그대로 창을 놓는다(핀 창 — 원래 자리 1:1). 혼합 배율에서 Tauri 물리 좌표는 옆 화면으로
/// 어긋나서(4K에서 50pt, FHD에서 190pt, 2026-11-26 실측) 포인트로 바꿔 직접 놓는다. 메인 스레드가 아니면 false.
pub fn place_rect(ns_window: *mut c_void, space: &Space, r: PhysRect) -> bool {
    let (Some(w), Some(mtm)) = (window(ns_window), MainThreadMarker::new()) else { return false };
    let Some(primary_h) = primary_h_for_space(mtm, space) else { return false };
    let RectF { x, y, w: pw, h: ph } = space.rect_to_points(r);
    let Some(frame) = finite_ns_rect(x, primary_h - (y + ph), pw, ph) else {
        log::warn!("window::place_rect skipped non-finite rect: ({x}, {y}, {pw}, {ph})");
        return false;
    };
    crate::guard::objc_guard("window::place_rect", || {
        // SAFETY: NSWindow 공개 메서드.
        unsafe {
            let _: () = msg_send![w, setFrame: frame, display: true];
        }
    })
    .is_some()
}

/// 지금 창 틀 → (계약 물리 px, 중심 화면 배율). 메인 스레드가 아니면 `None`(`CORE-04`/`NEW-16`).
pub fn frame_phys_and_scale(ns_window: *mut c_void, space: &Space) -> Option<(PhysRect, f64)> {
    let (w, mtm) = (window(ns_window)?, MainThreadMarker::new()?);
    let primary_h = primary_h_for_space(mtm, space)?;
    crate::guard::objc_guard("window::frame_phys", || {
        // SAFETY: NSWindow 공개 메서드.
        let f: NSRect = unsafe { msg_send![w, frame] };
        let cg = crate::coords::cocoa_to_cg(RectF::new(f.origin.x, f.origin.y, f.size.width, f.size.height), primary_h);
        (space.rect_to_phys(cg), space.scale_for_rect(cg))
    })
}

/// 지금 창 틀 → 계약 물리 px(핀 휠 확대가 지금 자리를 읽을 때). 메인 스레드가 아니면 None.
pub fn frame_phys(ns_window: *mut c_void, space: &Space) -> Option<PhysRect> {
    frame_phys_and_scale(ns_window, space).map(|(r, _)| r)
}

/// 지금 창 틀 → CG 전역 포인트(핀 논리 줌 계산용). 메인 스레드가 아니면 None.
pub fn frame_logical(ns_window: *mut c_void) -> Option<RectF> {
    let (w, mtm) = (window(ns_window)?, MainThreadMarker::new()?);
    let primary_h = NSScreen::screens(mtm).firstObject().map(|p| p.frame().size.height)?;
    // SAFETY: NSWindow 공개 메서드.
    let f: NSRect = unsafe { msg_send![w, frame] };
    Some(crate::coords::cocoa_to_cg(RectF::new(f.origin.x, f.origin.y, f.size.width, f.size.height), primary_h))
}

/// CG 전역 포인트 사각형 그대로 창을 놓는다(핀 논리 줌 배치용). 메인 스레드가 아니면 false.
pub fn place_rect_logical(ns_window: *mut c_void, r: RectF) -> bool {
    let (Some(w), Some(mtm)) = (window(ns_window), MainThreadMarker::new()) else { return false };
    let Some(primary_h) = NSScreen::screens(mtm).firstObject().map(|p| p.frame().size.height) else { return false };
    let Some(frame) = finite_ns_rect(r.x, primary_h - (r.y + r.h), r.w, r.h) else {
        log::warn!("window::place_rect_logical skipped non-finite rect: {r:?}");
        return false;
    };
    crate::guard::objc_guard("window::place_rect_logical", || {
        // SAFETY: NSWindow 공개 메서드.
        unsafe {
            let _: () = msg_send![w, setFrame: frame, display: true];
        }
    })
    .is_some()
}

/// 크기는 그대로 두고 창 왼쪽 위를 CG 전역 포인트 `(x, y)`로 옮긴다(핀 끌기 틱). 다시 그리기를 강제하지 않는
/// `setFrameTopLeftPoint:`라 WebView 재배치가 없다. 메인 스레드가 아니거나 값이 비정상이면 false.
pub fn move_top_left_logical(ns_window: *mut c_void, x: f64, y: f64) -> bool {
    let (Some(w), Some(mtm)) = (window(ns_window), MainThreadMarker::new()) else { return false };
    if !x.is_finite() || !y.is_finite() {
        return false;
    }
    let Some(primary_h) = NSScreen::screens(mtm).firstObject().map(|p| p.frame().size.height) else { return false };
    // Cocoa 좌표(주 화면 왼쪽 아래 원점, y 위로)의 왼쪽 위 점
    let top_left = NSPoint::new(x, primary_h - y);
    crate::guard::objc_guard("window::move_top_left_logical", || {
        // SAFETY: NSWindow 공개 메서드(메인 스레드).
        unsafe {
            let _: () = msg_send![w, setFrameTopLeftPoint: top_left];
        }
    })
    .is_some()
}

/// 창을 숨긴다(활성화·다른 창 포커스 전환 없이 `orderOut:`).
pub fn order_out(ns_window: *mut c_void) {
    if MainThreadMarker::new().is_none() {
        log::warn!("order_out called off main thread");
        return;
    }
    let Some(w) = window(ns_window) else { return };
    crate::cover::set_intent(ns_window, false);
    crate::guard::objc_guard("window::order_out", || {
        // SAFETY: NSWindow 공개 메서드(메인 스레드).
        unsafe {
            let _: () = msg_send![w, orderOut: std::ptr::null::<AnyObject>()];
        }
    });
}

/// `NSWindow.windowNumber` (`CGWindowID`, ScreenCaptureKit `exceptingWindows` 매칭용). 메인 스레드가 아니면 `None`.
pub fn window_number(ns_window: *mut c_void) -> Option<u32> {
    let _mtm = MainThreadMarker::new()?;
    let w = window(ns_window)?;
    let n = crate::guard::objc_guard("window::window_number", || -> isize {
        // SAFETY: NSWindow 공개 메서드(NSInteger, 메인 스레드).
        unsafe { msg_send![w, windowNumber] }
    })?;
    (n > 0).then_some(n as u32)
}

/// 화면 하나를 덮는 창 틀(Cocoa 좌표: 원점 = 주 화면 왼쪽 아래).
pub(crate) fn screen_frame(mtm: MainThreadMarker, s: &Placed) -> Option<NSRect> {
    let primary_h = NSScreen::screens(mtm).firstObject().map(|p| p.frame().size.height)?;
    let RectF { x, y, w, h } = s.pt;
    finite_ns_rect(x, primary_h - (y + h), w, h)
}

/// 팝오버 윗변 왼쪽 위 CG 전역 포인트 `(x, top)`를 작업 영역(`work_pt`) 안에서 계산한다(순수 함수 · 시험용).
pub fn compute_place_below_origin(
    screen_pt: RectF,
    work_pt: RectF,
    icon: RectF,
    fw: f64,
    fh: f64,
    pad: f64,
    gap: f64,
) -> (f64, f64) {
    const EDGE: f64 = 8.0; // 카드와 작업 영역 가장자리 사이 여유
    let cx = icon.x + icon.w / 2.0;
    let vis_left = work_pt.x.max(screen_pt.x);
    let vis_right = work_pt.right().min(screen_pt.right());
    let lo = vis_left + EDGE - pad;
    let hi = (vis_right - EDGE + pad - fw).max(lo);
    let x = (cx - fw / 2.0).clamp(lo, hi);

    let vis_top = work_pt.y.max(screen_pt.y);
    let vis_bottom = work_pt.bottom().min(screen_pt.bottom());
    let min_top = screen_pt.y - pad;
    let max_top = (vis_bottom - EDGE + pad - fh).max(vis_top - pad).max(min_top);
    let top = (icon.bottom() + gap - pad).clamp(min_top, max_top);
    (x, top)
}

/// 팝오버를 메뉴 막대 아이콘 바로 아래에 붙인다(CG 전역 포인트 `icon`). `pad` = 카드 둘레 투명 여백,
/// `gap` = 메뉴 막대 아래와 카드 윗변 사이. 창 크기는 지금 것을 쓰고, 가로·세로 모두 `visibleFrame` 안으로 가둔다.
/// 맥은 창 크기를 바꿀 때 왼쪽 아래를 고정하므로, 크기가 바뀔 때마다 다시 불러 윗변을 붙든다.
pub fn place_below(ns_window: *mut c_void, space: &Space, icon: RectF, pad: f64, gap: f64) -> bool {
    let (Some(w), Some(mtm)) = (window(ns_window), MainThreadMarker::new()) else { return false };
    let Some(primary_h) = primary_h_for_space(mtm, space) else { return false };
    let (cx, cy) = (icon.x + icon.w / 2.0, icon.y + icon.h / 2.0);
    let Some(s) = space.screen_at_pt(cx, cy) else {
        return false;
    };
    // SAFETY: NSWindow 공개 메서드.
    let frame: NSRect = unsafe { msg_send![w, frame] };
    let (fw, fh) = (frame.size.width, frame.size.height);
    let (x, top) = compute_place_below_origin(s.pt, s.work_pt(), icon, fw, fh, pad, gap);
    let y_cocoa = primary_h - top;
    if !x.is_finite() || !y_cocoa.is_finite() {
        log::warn!("window::place_below skipped non-finite point: ({x}, {y_cocoa})");
        return false;
    }
    crate::guard::objc_guard("window::place_below", || {
        // SAFETY: NSWindow 공개 메서드(Cocoa 좌표: 원점 왼쪽 아래 → 윗변 = 주 화면 높이 − CG y).
        unsafe {
            let _: () = msg_send![w, setFrameTopLeftPoint: NSPoint::new(x, y_cocoa)];
        }
    })
    .is_some()
}

/// 활성화하지 않고 **지금 Space** 맨 앞으로 바로(비동기 아님). 전체 화면 앱 위에서도 그 자리에 뜬다.
/// 모든 Space 창이 지금 Space의 소속에서 빠져 있으면 그 자리에서 다시 끼운다(`space_join::repair_after_front`).
pub fn order_front(ns_window: *mut c_void) {
    if MainThreadMarker::new().is_none() {
        log::warn!("order_front called off main thread");
        return;
    }
    let Some(w) = window(ns_window) else { return };
    // 덮개 창이면 올리기 전에 의도부터 적는다(화면에 오르는 순간의 덮개 감시가 내리지 않게).
    crate::cover::set_intent(ns_window, true);
    #[cfg(debug_assertions)]
    crate::space_join::qa_drop_from_active_space(ns_window);
    let shown = crate::guard::objc_guard("window::order_front", || {
        // SAFETY: NSWindow 공개 메서드(메인 스레드).
        unsafe {
            let _: () = msg_send![w, orderFrontRegardless];
        }
    });
    if shown.is_some() {
        let _ = crate::space_join::repair_after_front(ns_window);
    }
}

/// 시작 마법사 같은 활성화 일반 창을 macOS 14+ `NSApplication.activate` fallback 포함해 전면 활성화한다(메인 스레드).
pub fn activate_and_order_front(ns_window: *mut c_void) -> bool {
    if MainThreadMarker::new().is_none() {
        log::warn!("activate_and_order_front called off main thread");
        return false;
    }
    let Some(w) = window(ns_window) else { return false };
    let Some(ns_app) = app() else { return false };
    crate::guard::objc_guard("window::activate_and_order_front", || {
        // SAFETY: NSApplication·NSWindow 공개 메서드(메인 스레드).
        unsafe {
            let can_activate: Bool = msg_send![&*ns_app, respondsToSelector: sel!(activate)];
            if can_activate.as_bool() {
                let _: () = msg_send![&*ns_app, activate];
            } else {
                let _: () = msg_send![&*ns_app, activateIgnoringOtherApps: true];
            }
            let _: () = msg_send![w, orderFrontRegardless];
            let _: () = msg_send![w, makeKeyAndOrderFront: std::ptr::null_mut::<AnyObject>()];
        }
    })
    .is_some()
}

/// 창 없이 앱만 전면 활성화한다(메인 스레드). 전체 화면 오버레이를 닫은 직후 여는 저장 패널이
/// 다른 앱 창 뒤에 깔리지 않게 한다. macOS 14+는 `activate`, 그 전은 `activateIgnoringOtherApps:`.
pub fn activate_app() -> bool {
    if MainThreadMarker::new().is_none() {
        log::warn!("activate_app called off main thread");
        return false;
    }
    let Some(ns_app) = app() else { return false };
    crate::guard::objc_guard("window::activate_app", || {
        // SAFETY: NSApplication 공개 메서드(메인 스레드).
        unsafe {
            let can_activate: Bool = msg_send![&*ns_app, respondsToSelector: sel!(activate)];
            if can_activate.as_bool() {
                let _: () = msg_send![&*ns_app, activate];
            } else {
                let _: () = msg_send![&*ns_app, activateIgnoringOtherApps: true];
            }
        }
    })
    .is_some()
}

/// 앱 활성화나 키 포커스를 빼앗지 않고 일반 창을 현재 Space에 표시한다(메인 스레드 전용).
pub fn show_non_activating(ns_window: *mut c_void) -> bool {
    if MainThreadMarker::new().is_none() {
        return false;
    }
    let Some(w) = window(ns_window) else {
        return false;
    };
    crate::guard::objc_guard("window::show_non_activating", || {
        // SAFETY: NSWindow 공개 메서드(메인 스레드). OR 누적 없이 SpacePolicy::MoveToActive로 전체 마스크를 덮어쓴다(LC-04).
        unsafe {
            let _: () = msg_send![w, setCollectionBehavior: SpacePolicy::MoveToActive.behavior_bits()];
            let _: () = msg_send![w, orderFrontRegardless];
        }
    })
    .is_some()
}

/// 표시한 패널이 다른 Space에 남았을 때 한 번만 지금 Space에 다시 끼운다(`space_join::restick` — 정책을 빈 값으로 한 번
/// 보낸 뒤 되돌리기). 예전 `MoveToActive`를 거쳐 내렸다 올리는 방식은 소속이 빠진 창을 되살리지 못했다(2026-12-12 실험).
pub fn rejoin_active_space(ns_window: *mut c_void) -> bool {
    let (Some(w), Some(_mtm)) = (window(ns_window), MainThreadMarker::new()) else {
        return false;
    };
    if on_active_space(ns_window) {
        return true;
    }
    let restuck = crate::space_join::restick(ns_window);
    crate::guard::objc_guard("window::rejoin_active_space", || {
        // SAFETY: 메인 스레드의 살아 있는 NSWindow에 공개 메서드를 호출한다.
        unsafe {
            let _: () = msg_send![w, orderFrontRegardless];
            let _: () = msg_send![w, makeKeyWindow];
        }
    });
    // 다시 끼우기는 비동기로 반영된다 — 결과는 진단 기록에만 남기고 성공으로 친다.
    log::info!("tray popover: restuck to active space {restuck}");
    restuck
}

/// 마법사가 화면에 떠 있는 동안에는 Dock 정책을 유지한다.
pub fn prepare_popover_activation(wizard_visible: bool) -> Option<isize> {
    use objc2_app_kit::NSApplicationActivationPolicy;
    let app = app()?;
    let policy = app.activationPolicy();
    if policy != NSApplicationActivationPolicy::Accessory {
        if wizard_visible {
            log::info!("tray popover: keeping activation policy {} for visible wizard; fullscreen join may be unavailable", policy.0);
        } else {
            let changed = app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
            log::info!(
                "tray popover: changing activation policy {} to accessory, accepted {changed}",
                policy.0
            );
        }
    }
    Some(app.activationPolicy().0)
}

/// 팝오버가 실제 표시된 화면 번호와 비활성화 패널 여부.
pub fn popover_screen_and_style(ns_window: *mut c_void) -> (Option<u32>, bool) {
    use objc2::rc::Retained;
    use objc2_app_kit::NSWindowStyleMask;
    use objc2_foundation::NSNumber;
    let (Some(w), Some(_mtm)) = (window(ns_window), MainThreadMarker::new()) else {
        return (None, false);
    };
    // SAFETY: 메인 스레드의 NSWindow에서 화면과 스타일을 읽는다.
    let (screen, mask): (Option<Retained<NSScreen>>, NSWindowStyleMask) =
        unsafe { (msg_send![w, screen], msg_send![w, styleMask]) };
    let display = screen
        .and_then(|s| {
            s.deviceDescription()
                .objectForKey(&NSString::from_str("NSScreenNumber"))
        })
        .and_then(|n| n.downcast::<NSNumber>().ok())
        .map(|n| n.unsignedIntValue());
    (
        display,
        mask.contains(NSWindowStyleMask::NonactivatingPanel),
    )
}

pub fn frontmost_pid() -> Option<i32> {
    objc2_app_kit::NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .map(|app| app.processIdentifier())
}

fn app() -> Option<objc2::rc::Retained<objc2_app_kit::NSApplication>> {
    MainThreadMarker::new().map(objc2_app_kit::NSApplication::sharedApplication)
}

/// 키 창으로(Esc·Enter·방향키를 받게). 활성화하지 않는 패널이라 앱을 활성화하지 않는다 → Space가 넘어가지 않는다.
pub fn make_key(ns_window: *mut c_void) {
    if MainThreadMarker::new().is_none() {
        log::warn!("make_key called off main thread");
        return;
    }
    let Some(w) = window(ns_window) else { return };
    crate::guard::objc_guard("window::make_key", || {
        // SAFETY: NSWindow 공개 메서드(메인 스레드).
        unsafe {
            let _: () = msg_send![w, makeKeyWindow];
        }
    });
}

/// 화살표 커서로 되돌린다. 웹뷰의 `cursor: none`은 맥 WebKit에서 "투명 커서로 바꾸기"라, 창을 숨겨도
/// 다른 앱이 커서를 다시 정할 때까지 커서가 안 보인다(판서 뒤 커서 사라짐, 2026-11-26 사용자 발견).
/// 우리 창이 아직 커서 아래에 있을 때(숨기기 전) 부른다 — 커서는 그 아래 창의 앱이 정한다.
pub fn reset_cursor() {
    if MainThreadMarker::new().is_none() {
        return;
    }
    // SAFETY: NSCursor 공개 클래스 메서드·인스턴스 메서드, 메인 스레드.
    unsafe {
        let c: *mut AnyObject = msg_send![objc2::class!(NSCursor), arrowCursor];
        if !c.is_null() {
            let _: () = msg_send![c, set];
        }
    }
}

/// 창 닫기 직전 열려 있는 AppKit `NSMenu`의 트래킹을 안전하게 중단한다.
pub fn cancel_active_menus() {
    let Some(app) = app() else { return };
    // SAFETY: NSApplication 공개 메서드(메인 스레드). 메뉴 트래킹 중 창이 파괴되면 댕글링 콜백 위험이 있다.
    unsafe {
        let menu: *mut AnyObject = msg_send![&*app, menu];
        if !menu.is_null() {
            let _: () = msg_send![menu, cancelTracking];
        }
        let bar: *mut AnyObject = msg_send![&*app, mainMenu];
        if !bar.is_null() {
            let _: () = msg_send![bar, cancelTracking];
        }
    }
}

/// 그 창이 지금 Space에 있는지(`isOnActiveSpace`). 창이 없으면 false.
pub fn on_active_space(ns_window: *mut c_void) -> bool {
    let Some(w) = window(ns_window) else { return false };
    // SAFETY: NSWindow 공개 메서드.
    let b: Bool = unsafe { msg_send![w, isOnActiveSpace] };
    b.as_bool()
}

/// 그 창이 키 창인지.
pub fn is_key(ns_window: *mut c_void) -> bool {
    let Some(w) = window(ns_window) else { return false };
    // SAFETY: NSWindow 공개 메서드.
    let b: Bool = unsafe { msg_send![w, isKeyWindow] };
    b.as_bool()
}

/// 그 창의 층(`level`).
pub fn level(ns_window: *mut c_void) -> isize {
    let Some(w) = window(ns_window) else { return 0 };
    // SAFETY: NSWindow 공개 메서드(NSInteger).
    unsafe { msg_send![w, level] }
}

/// 우리 앱이 지금 활성 앱인지(메인 스레드가 아니면 false).
pub fn app_active() -> bool {
    let Some(app) = app() else { return false };
    // SAFETY: NSApplication 공개 메서드.
    let b: Bool = unsafe { msg_send![&*app, isActive] };
    b.as_bool()
}

/// 글자 입력 진단(R2-TXT-0 맥 한글 조합 버그 조사): 키 창·첫 응답자·지금 입력 문맥의 주인·입력 소스.
/// 반환 = (키 창 포인터, 한 줄 설명). 창 제목·입력한 글자는 담지 않는다.
pub fn input_state() -> (usize, String) {
    let Some(app) = app() else { return (0, "not main thread".into()) };
    let class_of = |o: *mut AnyObject| -> String {
        if o.is_null() {
            return "nil".into();
        }
        // SAFETY: 살아 있는 객체의 클래스 이름 읽기.
        unsafe { (*o).class().name().to_string_lossy().into_owned() }
    };
    // SAFETY: NSApplication·NSWindow·NSTextInputContext 공개 메서드, 메인 스레드.
    unsafe {
        let active: Bool = msg_send![&*app, isActive];
        let key: *mut AnyObject = msg_send![&*app, keyWindow];
        let fr: *mut AnyObject = if key.is_null() { std::ptr::null_mut() } else { msg_send![key, firstResponder] };
        let ctx: *mut AnyObject = msg_send![objc2::class!(NSTextInputContext), currentInputContext];
        let client: *mut AnyObject = if ctx.is_null() { std::ptr::null_mut() } else { msg_send![ctx, client] };
        let src: *mut AnyObject = if ctx.is_null() { std::ptr::null_mut() } else { msg_send![ctx, selectedKeyboardInputSource] };
        let src_name = if src.is_null() {
            "nil".to_string()
        } else {
            let c: *const std::ffi::c_char = msg_send![src, UTF8String];
            if c.is_null() { "?".into() } else { std::ffi::CStr::from_ptr(c).to_string_lossy().into_owned() }
        };
        let fr_ctx = input_context_of(fr);
        (
            key as usize,
            format!(
                "active {}, key {} ({}), first responder {}, current ctx client {}, responder ctx is current {}, source {src_name}",
                active.as_bool(),
                class_of(key),
                !key.is_null(),
                class_of(fr),
                class_of(client),
                !fr_ctx.is_null() && fr_ctx == ctx
            ),
        )
    }
}

/// 응답자의 입력 문맥(`-[NSView inputContext]`). 응답하지 않는 객체(창 자신 등)·nil이면 nil.
fn input_context_of(o: *mut AnyObject) -> *mut AnyObject {
    if o.is_null() {
        return std::ptr::null_mut();
    }
    // SAFETY: 응답하는지 먼저 묻고, 인자 없는 객체 반환 메서드로만 부른다.
    unsafe {
        let ok: Bool = msg_send![o, respondsToSelector: sel!(inputContext)];
        if ok.as_bool() {
            msg_send![o, inputContext]
        } else {
            std::ptr::null_mut()
        }
    }
}

/// 글 상자가 초점을 받을 때(R2-TXT-0 맥 한글 조합): 그 창을 키 창으로 두고, 첫 응답자(웹뷰)의 입력 문맥이
/// 지금 입력 문맥(`currentInputContext`)이 아니면 지금 것을 내리고 웹뷰 것을 올린다.
/// 맥 입력기(2벌식 등)는 지금 입력 문맥으로만 조합 글을 보낸다 — 활성화하지 않는 패널에서는 앱 활성화가 없어
/// 지금 문맥이 갱신되지 않고 다른 창(이전 키 창)의 것으로 남을 수 있다 → 한글 키가 페이지에 오지 않고, 조합이 필요 없는
/// 숫자만 들어간다(M16 기록: 실행마다 다르고 한 실행 안에서는 같음 = 처음 키 창이 된 순서에 달림).
/// 반환 = 바로잡았으면 Some(바로잡기 전 상태), 이미 맞았거나 할 수 없으면 None.
pub fn ensure_text_input(ns_window: *mut c_void) -> Option<String> {
    MainThreadMarker::new()?;
    let w = window(ns_window)?;
    crate::guard::objc_guard("window::ensure_text_input", || {
        // SAFETY: NSWindow·NSTextInputContext 공개 메서드, 메인 스레드.
        unsafe {
            // 그사이 숨겨진 창(Esc·모드 끝)이면 아무것도 하지 않는다 — 지금 키 창(설정 창 등)의 입력을 빼앗지 않게
            let visible: Bool = msg_send![w, isVisible];
            if !visible.as_bool() {
                return None;
            }
            let was_key: Bool = msg_send![w, isKeyWindow];
            if !was_key.as_bool() {
                let _: () = msg_send![w, makeKeyWindow];
            }
            let fr: *mut AnyObject = msg_send![w, firstResponder];
            let fr_ctx = input_context_of(fr);
            if fr_ctx.is_null() {
                return None;
            }
            let cur: *mut AnyObject = msg_send![objc2::class!(NSTextInputContext), currentInputContext];
            if cur == fr_ctx && was_key.as_bool() {
                return None;
            }
            if !cur.is_null() && cur != fr_ctx {
                let _: () = msg_send![cur, deactivate];
            }
            let _: () = msg_send![fr_ctx, activate];
            Some(format!("was key {}, responder ctx was current {}, current ctx nil {}", was_key.as_bool(), cur == fr_ctx, cur.is_null()))
        }
    })
    .flatten()
}

/// 모드가 끝나면 포커스를 원래 앱(전체 화면 앱 등)으로 돌려준다.
pub fn deactivate() {
    let Some(app) = app() else { return };
    // SAFETY: NSApplication 공개 메서드.
    unsafe {
        let _: () = msg_send![&*app, deactivate];
    }
}

#[cfg(test)]
mod tests {
    use super::{compute_place_below_origin, SpacePolicy};
    use crate::coords::RectF;

    #[test]
    fn space_policy는_상호배타_비트를_동시에_세우지_않는다() {
        const CAN_JOIN_ALL_SPACES: usize = 1 << 0;
        const MOVE_TO_ACTIVE_SPACE: usize = 1 << 1;
        for policy in [SpacePolicy::AllSpaces, SpacePolicy::MoveToActive, SpacePolicy::Managed] {
            let bits = policy.behavior_bits();
            assert!(!(bits & CAN_JOIN_ALL_SPACES != 0 && bits & MOVE_TO_ACTIVE_SPACE != 0));
        }
        assert_ne!(SpacePolicy::MoveToActive.behavior_bits() & MOVE_TO_ACTIVE_SPACE, 0);
        assert_eq!(SpacePolicy::MoveToActive.behavior_bits() & CAN_JOIN_ALL_SPACES, 0);
        assert_ne!(SpacePolicy::AllSpaces.behavior_bits() & CAN_JOIN_ALL_SPACES, 0);
        assert_eq!(SpacePolicy::AllSpaces.behavior_bits() & MOVE_TO_ACTIVE_SPACE, 0);
    }

    #[test]
    fn 팝오버_배치는_좌우_dock과_하단_dock을_모두_피한다() {
        let screen = RectF::new(0.0, 0.0, 1440.0, 900.0);
        // 1. 일반 하단 Dock(70pt), 메뉴 막대 아래 우측 트레이
        let work = RectF::new(0.0, 24.0, 1440.0, 806.0);
        let icon = RectF::new(1380.0, 0.0, 26.0, 24.0);
        let (x, top) = compute_place_below_origin(screen, work, icon, 236.0, 294.0, 0.0, 6.0);
        assert_eq!(x, 1440.0 - 8.0 - 236.0);
        assert_eq!(top, 30.0);

        // 2. 오른쪽 Dock(80pt)이 있을 때 X가 Dock을 침범하지 않는다
        let work_right_dock = RectF::new(0.0, 24.0, 1360.0, 876.0);
        let (xr, _) = compute_place_below_origin(screen, work_right_dock, icon, 236.0, 294.0, 0.0, 6.0);
        assert_eq!(xr, 1360.0 - 8.0 - 236.0);

        // 3. 짧은 화면 + 큰 Dock으로 아래 공간이 부족할 때 하단 Dock 위로 클램프된다
        let cramped_work = RectF::new(0.0, 24.0, 1440.0, 280.0); // bottom = 304
        let (_, top_clamped) = compute_place_below_origin(screen, cramped_work, icon, 236.0, 270.0, 0.0, 6.0);
        assert_eq!(top_clamped, 26.0); // (304 - 8 - 270).max(24) = 26
    }
}
