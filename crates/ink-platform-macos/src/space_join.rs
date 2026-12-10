//! 모든 Space에 붙는 패널(캡처 화면 등)이 **지금 Space에 실제로 올라왔는지** 읽고, 빠졌으면 다시 붙인다.
//!
//! `CanJoinAllSpaces` 패널도 전체 화면 앱 Space로 막 넘어간 직후·오래 쉰 뒤에는 `orderFrontRegardless`를 해도
//! 지금 Space에 끼지 못하는 때가 있다(트레이 팝오버 기록 `on space now false`). 그러면 창은 "보임"인데 화면에는
//! 없고, 웹뷰는 보이지 않는 페이지로 여겨 그리기(rAF)를 멈춘다 → 캡처 화면이 준비 신호를 못 보낸다.
//! 판정은 하지 않고 사실(보임·지금 Space·가림·키 창)만 읽고, 다시 붙이기만 한다. 메인 스레드 전용.

use crate::window::SpacePolicy;
use objc2::msg_send;
use objc2::runtime::{AnyObject, Bool};
use objc2::MainThreadMarker;
use std::ffi::c_void;
use std::fmt;

/// `NSWindowOcclusionStateVisible`.
const OCCLUSION_VISIBLE: usize = 1 << 1;

/// 패널 하나의 지금 상태(진단 기록·재합류 판단용).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelState {
    /// `isVisible`.
    pub visible: bool,
    /// `isOnActiveSpace`.
    pub on_active_space: bool,
    /// `occlusionState`에 보임 비트가 있는지. 창 서버가 비동기로 갱신하므로 막 올린 직후에는 믿지 않는다.
    pub unoccluded: bool,
    /// `isKeyWindow`.
    pub key: bool,
}

impl PanelState {
    /// 올렸는데 보이지 않거나 지금 Space에 없으면 다시 붙여야 한다. 가림(`unoccluded`)은 막 올린 직후 늦게
    /// 갱신되므로 여기서 보지 않는다 — 보면 F1마다 불필요한 재합류가 일어나 진입이 느려진다.
    pub fn needs_rejoin(&self) -> bool {
        !self.visible || !self.on_active_space
    }
}

impl fmt::Display for PanelState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "visible {}, on space {}, unoccluded {}, key {}",
            self.visible, self.on_active_space, self.unoccluded, self.key
        )
    }
}

fn window<'a>(ns_window: *mut c_void) -> Option<&'a AnyObject> {
    // SAFETY: Tauri가 돌려준 NSWindow 포인터(창이 살아 있는 동안 유효).
    unsafe { (ns_window as *const AnyObject).as_ref() }
}

/// 패널 상태를 읽는다. 메인 스레드가 아니거나 창이 없으면 `None`.
pub fn panel_state(ns_window: *mut c_void) -> Option<PanelState> {
    MainThreadMarker::new()?;
    let w = window(ns_window)?;
    crate::guard::objc_guard("space_join::panel_state", || {
        // SAFETY: NSWindow 공개 읽기 메서드(메인 스레드).
        unsafe {
            let visible: Bool = msg_send![w, isVisible];
            let on_space: Bool = msg_send![w, isOnActiveSpace];
            let occlusion: usize = msg_send![w, occlusionState];
            let key: Bool = msg_send![w, isKeyWindow];
            PanelState {
                visible: visible.as_bool(),
                on_active_space: on_space.as_bool(),
                unoccluded: occlusion & OCCLUSION_VISIBLE != 0,
                key: key.as_bool(),
            }
        }
    })
}

/// 패널을 지금 Space로 다시 데려온다: 잠깐 `MoveToActive`로 바꿔 내렸다 올린 뒤 `AllSpaces`로 되돌린다
/// (두 정책 비트는 상호배타라 매번 전체 마스크를 덮어쓴다, `LC-04`). 앱을 활성화하지 않는다 → Space가 넘어가지 않는다.
/// 키 창은 내리면서 풀리므로 부른 쪽이 다시 정한다. 되돌린 뒤 지금 Space에 있으면 true.
pub fn rejoin(ns_window: *mut c_void) -> bool {
    if MainThreadMarker::new().is_none() {
        log::warn!("space_join::rejoin called off main thread");
        return false;
    }
    let Some(w) = window(ns_window) else { return false };
    crate::guard::objc_guard("space_join::rejoin", || {
        // SAFETY: NSWindow 공개 메서드(메인 스레드).
        unsafe {
            let _: () = msg_send![w, setCollectionBehavior: SpacePolicy::MoveToActive.behavior_bits()];
            let _: () = msg_send![w, orderOut: std::ptr::null::<AnyObject>()];
            let _: () = msg_send![w, orderFrontRegardless];
            let _: () = msg_send![w, setCollectionBehavior: SpacePolicy::AllSpaces.behavior_bits()];
            let on_space: Bool = msg_send![w, isOnActiveSpace];
            on_space.as_bool()
        }
    })
    .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::PanelState;

    fn state(visible: bool, on_active_space: bool, unoccluded: bool) -> PanelState {
        PanelState { visible, on_active_space, unoccluded, key: false }
    }

    #[test]
    fn 지금_space에_없거나_안_보이면_다시_붙인다() {
        assert!(state(true, false, false).needs_rejoin());
        assert!(state(false, true, true).needs_rejoin());
        assert!(state(false, false, false).needs_rejoin());
    }

    #[test]
    fn 막_올린_직후_가림_값만_늦은_것은_다시_붙이지_않는다() {
        // 창 서버가 가림 상태를 늦게 갱신해도 F1마다 재합류(내렸다 올리기)를 하지 않는다 — 진입 시간 보호.
        assert!(!state(true, true, false).needs_rejoin());
        assert!(!state(true, true, true).needs_rejoin());
    }

    #[test]
    fn 진단_줄은_숫자와_참거짓만_남긴다() {
        let s = PanelState { visible: true, on_active_space: false, unoccluded: false, key: true };
        assert_eq!(s.to_string(), "visible true, on space false, unoccluded false, key true");
    }
}
