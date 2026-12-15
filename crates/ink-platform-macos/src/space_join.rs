//! 모든 Space에 붙는 패널(캡처 화면·정지 화면·섬 등)이 **지금 Space에 실제로 올라왔는지** 읽고, 빠졌으면 다시 끼운다.
//!
//! `CanJoinAllSpaces` 창도 창 서버의 Space 소속 목록에서 어떤 Space가 빠지는 때가 있다(오래 켜 둔 뒤 다른 앱의 전체 화면
//! Space·바탕화면을 오갈 때, 계기는 미확정). 그 Space에서는 `orderFrontRegardless`를 해도 창이 "보임"인데 화면에 없고,
//! 웹뷰는 보이지 않는 페이지로 여겨 그리기(rAF)를 멈춘다 → 캡처 화면이 준비 신호를 못 보내 3초 뒤 닫힌다(2026-12-12
//! 맥 실기 두 대 `on space false … rejoined false`).
//!
//! 되살리기(2026-12-12 시험 창 실험): Space 정책을 **빈 값으로 바꿔 창 서버에 한 번 보낸 뒤**(`CATransaction::flush`)
//! 원래 정책으로 되돌리면 창 서버가 이 창을 모든 Space에 다시 넣는다. 떠 있는 채로 해도 되고(깜빡임 없음) 멀쩡한 창에 해도
//! 해가 없다. 빈 값과 원래 값을 같은 순간에 연달아 넣거나, `MoveToActive`·`Managed`·`Transient`를 거치거나,
//! `CanJoinAllApplications`를 더하는 것은 되살리지 못했다. 반영은 비동기(수십 ms)라 직후 `isOnActiveSpace`는 아직 거짓일 수 있다.
//! 메인 스레드 전용.

use objc2::msg_send;
use objc2::runtime::{AnyObject, Bool};
use objc2::MainThreadMarker;
use objc2_quartz_core::CATransaction;
use std::ffi::c_void;
use std::fmt;

/// `NSWindowOcclusionStateVisible`.
const OCCLUSION_VISIBLE: usize = 1 << 1;
/// `NSWindowCollectionBehaviorCanJoinAllSpaces`.
const CAN_JOIN_ALL_SPACES: usize = 1 << 0;

/// 이 Space 정책이 모든 Space에 붙는 창인지(다시 끼우기 대상).
pub(crate) const fn is_sticky(behavior: usize) -> bool {
    behavior & CAN_JOIN_ALL_SPACES != 0
}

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

/// 모든 Space 창을 창 서버의 모든 Space에 다시 끼운다(떠 있는 채, 내리지 않는다): 정책을 빈 값으로 바꿔 한 번 보내고
/// (`CATransaction::flush`) 원래 정책으로 되돌린다. 모든 Space 창이 아니면 아무것도 하지 않고 `false`.
/// 반영은 비동기라 돌려준 값은 "시도했다"일 뿐 지금 Space 합류 여부가 아니다.
pub fn restick(ns_window: *mut c_void) -> bool {
    if MainThreadMarker::new().is_none() {
        log::warn!("space_join::restick called off main thread");
        return false;
    }
    let Some(w) = window(ns_window) else { return false };
    // QA(디버그 빌드 전용): 같은 빌드로 고치기 전 동작(다시 끼우지 않음)을 보려면 `SCREEN_INK_QA_NO_RESTICK=1`
    #[cfg(debug_assertions)]
    if std::env::var_os("SCREEN_INK_QA_NO_RESTICK").is_some_and(|v| v == "1") {
        log::warn!("QA: restick skipped (SCREEN_INK_QA_NO_RESTICK=1)");
        return false;
    }
    crate::guard::objc_guard("space_join::restick", || restick_window(w)).unwrap_or(false)
}

fn restick_window(w: &AnyObject) -> bool {
    // SAFETY: NSWindow 공개 메서드(메인 스레드 — 부른 쪽이 확인).
    unsafe {
        let behavior: usize = msg_send![w, collectionBehavior];
        if !is_sticky(behavior) {
            return false;
        }
        let _: () = msg_send![w, setCollectionBehavior: 0usize];
        // 빈 정책을 창 서버에 먼저 보낸다 — 같은 순간에 원래 값으로 되돌리면 둘이 합쳐져 아무 일도 일어나지 않는다.
        CATransaction::flush();
        let _: () = msg_send![w, setCollectionBehavior: behavior];
    }
    true
}

/// 패널을 지금 Space로 다시 데려온다: 모든 Space에 다시 끼우고([`restick`]) 맨 앞으로 올린다. 앱을 활성화하지 않는다 →
/// Space가 넘어가지 않는다. 다시 끼우기를 시도했으면 true(반영은 비동기).
pub fn rejoin(ns_window: *mut c_void) -> bool {
    if !restick(ns_window) {
        return false;
    }
    if let Some(w) = window(ns_window) {
        crate::guard::objc_guard("space_join::rejoin", || {
            // SAFETY: NSWindow 공개 메서드(메인 스레드 — restick이 확인).
            unsafe {
                let _: () = msg_send![w, orderFrontRegardless];
            }
        });
    }
    true
}

/// 막 올린 창이 지금 Space에 없으면 그 자리에서 다시 끼운다(`window::order_front`·정지 화면·확대 창이 올린 직후 부른다).
/// 모든 Space 창이면 [`LATE_CHECK_NS`] 뒤에 한 번 더 본다(소속이 늦게 빠졌거나 다시 끼우기가 먹지 않은 창).
/// 정상이면 상태 읽기 몇 번뿐이다. 바로 다시 끼웠으면 그 직전 상태를 돌려준다(진단 기록용).
pub fn repair_after_front(ns_window: *mut c_void) -> Option<PanelState> {
    if !is_sticky_window(ns_window) {
        return None;
    }
    schedule_late_check(ns_window);
    repair_now(ns_window, "")
}

/// 올린 뒤 다시 보는 때(150 ms). 다시 끼우기 반영(수십 ms)이 끝난 뒤이고, 사람 눈에는 바로 뜬 것으로 보인다.
const LATE_CHECK_NS: i64 = 150_000_000;

fn repair_now(ns_window: *mut c_void, when: &str) -> Option<PanelState> {
    let state = panel_state(ns_window)?;
    // 우리가 내린 덮개(정지 화면·확대·오버레이)가 떠 있으면 다시 끼우지 않고 내린다 — 다시 끼우면 어느 Space로 가도 덮는다.
    match crate::cover::decide(ns_window, state.visible, state.on_active_space) {
        crate::cover::Verdict::Keep => return None,
        crate::cover::Verdict::OrderOut => {
            crate::cover::hide_if_stale(ns_window, &format!("space check{when}"));
            return None;
        }
        crate::cover::Verdict::Restick => {}
    }
    if !restick(ns_window) {
        return None;
    }
    log::info!("space_join: window #{} was off the active space{when} ({state}); restuck", window_number(ns_window));
    Some(state)
}

/// Space가 바뀐 직후(`events::listen`이 부른다): 지금 떠 있는 우리 모든 Space 창 가운데 지금 Space에 없는 창을 다시 끼운다.
/// 핀·판서·확대·녹화 테두리처럼 켜 둔 채 Space를 넘기는 창은 다시 올리지 않으므로 여기서만 되살아난다.
/// 숨은 창·모든 Space 창이 아닌 창·시스템 창(메뉴 막대·메뉴)은 건드리지 않는다. 정상이면 창마다 상태 읽기뿐이다.
/// 우리가 내린 덮개가 떠 있으면 다시 끼우지 않고 내린다(`cover`).
/// 알림 직후와 [`LATE_CHECK_NS`] 뒤에 한 번씩 본다(전환 애니메이션 중에는 소속 판정이 늦게 바뀔 수 있다).
pub fn sweep_after_space_change() {
    sweep(" after space change");
    let when = dispatch2::DispatchTime::NOW.time(LATE_CHECK_NS);
    let _ = dispatch2::DispatchQueue::main().after(when, || sweep(" after space change +150 ms"));
}

fn sweep(when: &str) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    let windows = objc2_app_kit::NSApplication::sharedApplication(mtm).windows();
    for w in windows.iter() {
        if !is_our_panel(&w) {
            continue;
        }
        let ptr = objc2::rc::Retained::as_ptr(&w).cast_mut().cast::<c_void>();
        if is_sticky_window(ptr) {
            let _ = repair_now(ptr, when);
        }
    }
}

/// 우리가 만든 창만: Tauri 창(`Tao…`)과 정지 화면·확대 패널(`NSPanel`). 메뉴 막대·메뉴·도움말 풍선·저장 대화상자 같은 시스템 창은 뺀다.
fn is_our_panel(w: &objc2_app_kit::NSWindow) -> bool {
    let name = w.class().name().to_string_lossy();
    if name.contains("StatusBar") || name.contains("Menu") || name.contains("ToolTip") || name.contains("Tooltip") {
        return false;
    }
    if name.starts_with("Tao") {
        return true;
    }
    // 저장·열기 대화상자(`NSSavePanel`도 `NSPanel`)는 시스템 창이라 손대지 않는다.
    // SAFETY: NSObject 공개 메서드(메인 스레드 — 부른 쪽이 확인).
    let (is_panel, is_file_panel): (Bool, Bool) =
        unsafe { (msg_send![w, isKindOfClass: objc2::class!(NSPanel)], msg_send![w, isKindOfClass: objc2::class!(NSSavePanel)]) };
    is_panel.as_bool() && !is_file_panel.as_bool()
}

/// 메인 큐 밖으로 보내지 않는 창 참조(지연 점검 동안 창을 붙잡아 둔다).
struct MainQueueWindow(objc2::rc::Retained<AnyObject>);
// SAFETY: 메인 큐에서 만들고 메인 큐의 지연 블록 안에서만 꺼내 쓴다.
unsafe impl Send for MainQueueWindow {}

fn schedule_late_check(ns_window: *mut c_void) {
    // SAFETY: 살아 있는 NSWindow 포인터 — retain해서 지연 점검 동안 풀리지 않게 한다.
    let Some(win) = (unsafe { objc2::rc::Retained::retain(ns_window.cast::<AnyObject>()) }) else { return };
    let win = MainQueueWindow(win);
    let when = dispatch2::DispatchTime::NOW.time(LATE_CHECK_NS);
    let _ = dispatch2::DispatchQueue::main().after(when, move || {
        let win = win;
        let _ = repair_now(objc2::rc::Retained::as_ptr(&win.0).cast_mut().cast(), " after 150 ms");
    });
}

fn is_sticky_window(ns_window: *mut c_void) -> bool {
    if MainThreadMarker::new().is_none() {
        return false;
    }
    let Some(w) = window(ns_window) else { return false };
    crate::guard::objc_guard("space_join::is_sticky_window", || {
        // SAFETY: NSWindow 공개 읽기 메서드(메인 스레드).
        let behavior: usize = unsafe { msg_send![w, collectionBehavior] };
        is_sticky(behavior)
    })
    .unwrap_or(false)
}

fn window_number(ns_window: *mut c_void) -> isize {
    window(ns_window)
        .and_then(|w| {
            crate::guard::objc_guard("space_join::window_number", || {
                // SAFETY: NSWindow 공개 읽기 메서드(메인 스레드).
                let n: isize = unsafe { msg_send![w, windowNumber] };
                n
            })
        })
        .unwrap_or(-1)
}

/// QA(디버그 빌드 전용): `SCREEN_INK_QA_DROP_SPACE=1`로 띄운 앱은 창을 올리기 직전에 그 창을 지금 Space 소속에서 뺀다.
/// 현장 고장(`visible true, on space false`)을 새로 켠 앱에서도 그대로 만들어 [`repair_after_front`]를 실기로 확인한다.
/// 비공개 `CGSRemoveWindowsFromSpaces`는 이 경우에만 `dlsym`으로 찾는다(출시 빌드에는 들어가지 않는다).
#[cfg(debug_assertions)]
pub fn qa_drop_from_active_space(ns_window: *mut c_void) {
    use objc2_foundation::{NSArray, NSNumber};
    // "1" = 지금 Space에서 뺀다(올리는 순간 고장) · "other" = 지금 Space만 남기고 나머지에서 뺀다(Space를 넘긴 뒤 고장)
    static MODE: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    let Some(mode) = MODE
        .get_or_init(|| std::env::var("SCREEN_INK_QA_DROP_SPACE").ok().filter(|v| v == "1" || v == "other"))
        .as_deref()
    else {
        return;
    };
    type MainConnection = unsafe extern "C" fn() -> i32;
    type ActiveSpace = unsafe extern "C" fn(i32) -> u64;
    type RemoveFromSpaces = unsafe extern "C" fn(i32, *const c_void, *const c_void);
    type SpacesForWindows = unsafe extern "C" fn(i32, i32, *const c_void) -> *mut c_void;
    let Some(w) = window(ns_window) else { return };
    // SAFETY: 이름으로 찾은 CoreGraphics(SkyLight) 함수를 알려진 서명으로 부른다. 못 찾으면 아무것도 하지 않는다.
    unsafe {
        let conn = libc::dlsym(libc::RTLD_DEFAULT, c"CGSMainConnectionID".as_ptr());
        let active = libc::dlsym(libc::RTLD_DEFAULT, c"CGSGetActiveSpace".as_ptr());
        let remove = libc::dlsym(libc::RTLD_DEFAULT, c"CGSRemoveWindowsFromSpaces".as_ptr());
        let spaces_of = libc::dlsym(libc::RTLD_DEFAULT, c"CGSCopySpacesForWindows".as_ptr());
        if conn.is_null() || active.is_null() || remove.is_null() || spaces_of.is_null() {
            return;
        }
        let conn = std::mem::transmute::<*mut c_void, MainConnection>(conn);
        let active = std::mem::transmute::<*mut c_void, ActiveSpace>(active);
        let remove = std::mem::transmute::<*mut c_void, RemoveFromSpaces>(remove);
        let spaces_of = std::mem::transmute::<*mut c_void, SpacesForWindows>(spaces_of);
        let cid = conn();
        let space = active(cid);
        let num: isize = msg_send![w, windowNumber];
        let wins = NSArray::from_retained_slice(&[NSNumber::new_isize(num)]);
        let targets: Vec<u64> = if mode == "other" {
            // 7 = 이 창이 든 모든 Space(현재·다른·숨은)
            let raw = spaces_of(cid, 7, objc2::rc::Retained::as_ptr(&wins).cast());
            let Some(list) = objc2::rc::Retained::<NSArray<NSNumber>>::from_raw(raw.cast()) else { return };
            list.iter().map(|n| n.unsignedLongLongValue()).filter(|&id| id != space).collect()
        } else {
            vec![space]
        };
        if targets.is_empty() {
            return;
        }
        let spaces = NSArray::from_retained_slice(&targets.iter().map(|&id| NSNumber::new_u64(id)).collect::<Vec<_>>());
        remove(cid, objc2::rc::Retained::as_ptr(&wins).cast(), objc2::rc::Retained::as_ptr(&spaces).cast());
        log::warn!("QA: window #{num} dropped from spaces {targets:?} (active {space}, SCREEN_INK_QA_DROP_SPACE={mode})");
    }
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
    fn 모든_space_창만_다시_끼운다() {
        use crate::window::SpacePolicy;
        assert!(super::is_sticky(SpacePolicy::AllSpaces.behavior_bits()));
        assert!(!super::is_sticky(SpacePolicy::MoveToActive.behavior_bits()));
        assert!(!super::is_sticky(SpacePolicy::Managed.behavior_bits()));
    }

    #[test]
    fn 진단_줄은_숫자와_참거짓만_남긴다() {
        let s = PanelState { visible: true, on_active_space: false, unoccluded: false, key: true };
        assert_eq!(s.to_string(), "visible true, on space false, unoccluded false, key true");
    }
}
