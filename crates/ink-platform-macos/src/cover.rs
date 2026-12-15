//! 화면을 덮는 우리 창(캡처·판서 오버레이, 정지 화면 패널, 확대 패널)이 **지금 떠 있어야 하는지** 적어 두는 장부와 정리.
//!
//! 이 창들은 높은 층·모든 Space 창이고 대부분 클릭을 받지 않는다. 그래서 우리 코드가 아닌 쪽이 화면에 올리면
//! 사람이 끌 방법이 없다. 부모 창 없이 연 저장 대화상자는 앱의 숨은 패널에 시트로 붙어 그 창을 화면에 올리고,
//! 대화상자가 닫힐 때는 열기 전의 키 창을 다시 앞으로 올린다. 그렇게 올라온 확대 패널이 지난 확대 그림으로
//! 모니터를 덮은 채 남았고, Space를 넘기자 `space_join`이 "소속이 빠진 창"으로 보고 모든 Space에 다시 끼워
//! 어디로 가도 덮였다(Esc는 모드가 없어 듣지 않았다).
//!
//! 그래서 올리고 내릴 때마다 의도를 적고([`set_intent`]), 의도 없이 떠 있는 덮개는 다시 끼우지 않고 내린다([`verdict`]).
//! 창이 화면에 오를 때·시트가 끝날 때·앱 활성이 바뀔 때([`watch`]), Space를 넘길 때, 대화상자를 닫은 뒤·단축키·트레이를
//! 누를 때([`enforce`]) 본다.
//! 등록한 창만 다룬다 — 설정·타이머·핀·팝오버 같은 일반 창은 장부에 없고 예전 동작 그대로다.
//! 의도 기록은 아무 스레드에서나 된다(Tauri 창 숨기기는 작업 스레드에서도 부른다). 창을 읽고 내리는 것은 메인 스레드 전용.

use block2::RcBlock;
use objc2::msg_send;
use objc2::runtime::{AnyObject, Bool};
use objc2::MainThreadMarker;
use objc2_foundation::{NSNotification, NSNotificationCenter, NSOperationQueue, NSString};
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::Mutex;

/// 덮개 창 하나의 기록. 키는 NSWindow 포인터(창이 살아 있는 동안 같은 값).
#[derive(Clone, Copy, Debug)]
struct Entry {
    /// 지금 떠 있어야 하는지(우리 코드가 마지막으로 올렸는지·내렸는지).
    intended: bool,
    /// 기록용 이름(`overlay`·`freeze`·`magnifier`).
    role: &'static str,
}

struct Ledger {
    windows: BTreeMap<usize, Entry>,
    /// Tauri 창 이름 → 포인터(작업 스레드에서 숨길 때 메인 스레드에 창을 묻지 않고 의도를 적으려고).
    names: BTreeMap<String, usize>,
}

static LEDGER: Mutex<Ledger> = Mutex::new(Ledger { windows: BTreeMap::new(), names: BTreeMap::new() });

fn ledger() -> std::sync::MutexGuard<'static, Ledger> {
    LEDGER.lock().unwrap_or_else(|e| e.into_inner())
}

/// 덮개 창으로 등록한다(만들 때 — 처음엔 숨김 의도). 이미 있으면 이름만 바꾸고 의도는 둔다.
pub fn register(ns_window: *mut c_void, role: &'static str) {
    if ns_window.is_null() {
        return;
    }
    ledger().windows.entry(ns_window as usize).and_modify(|e| e.role = role).or_insert(Entry { intended: false, role });
}

/// Tauri 창 이름과 함께 등록한다([`set_intent_named`]로 찾을 수 있게).
pub fn register_named(name: &str, ns_window: *mut c_void, role: &'static str) {
    if ns_window.is_null() {
        return;
    }
    register(ns_window, role);
    ledger().names.insert(name.to_string(), ns_window as usize);
}

/// 창을 없앨 때 장부에서 뺀다(같은 주소가 다른 창에 다시 쓰여도 옛 의도가 남지 않게).
pub fn forget(ns_window: *mut c_void) {
    let key = ns_window as usize;
    let mut l = ledger();
    l.windows.remove(&key);
    l.names.retain(|_, v| *v != key);
}

/// 올렸다(`true`)·내렸다(`false`)를 적는다. 등록하지 않은 창은 아무것도 하지 않는다.
pub fn set_intent(ns_window: *mut c_void, intended: bool) {
    if let Some(e) = ledger().windows.get_mut(&(ns_window as usize)) {
        e.intended = intended;
    }
}

/// 이름으로 [`set_intent`]. 등록하지 않은 이름은 아무것도 하지 않는다.
pub fn set_intent_named(name: &str, intended: bool) {
    let mut l = ledger();
    let Some(key) = l.names.get(name).copied() else { return };
    if let Some(e) = l.windows.get_mut(&key) {
        e.intended = intended;
    }
}

/// 등록한 덮개 창이면 지금 의도(`Some`), 아니면 `None`.
pub fn intent(ns_window: *mut c_void) -> Option<bool> {
    ledger().windows.get(&(ns_window as usize)).map(|e| e.intended)
}

fn role_of(ns_window: *mut c_void) -> &'static str {
    ledger().windows.get(&(ns_window as usize)).map_or("window", |e| e.role)
}

/// 창 하나를 어떻게 할지.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// 손대지 않는다.
    Keep,
    /// 지금 Space에 없으니 다시 끼운다(`space_join::restick`).
    Restick,
    /// 의도 없이 떠 있는 덮개 — 내린다.
    OrderOut,
}

/// 창 상태로 할 일을 정한다(순수 함수 — 시험 대상).
/// - 안 보이면 손대지 않는다.
/// - 내린 뒤인데 떠 있는 덮개는 지금 Space 소속과 상관없이 내린다. 단 시트(대화상자)가 붙어 있으면 그 대화상자까지
///   사라지므로 이번에는 둔다(대화상자가 끝난 뒤 [`enforce`]가 다시 본다).
/// - 그 밖에 지금 Space에 없으면 다시 끼운다(예전 동작).
pub fn verdict(intent: Option<bool>, visible: bool, on_active_space: bool, has_sheet: bool) -> Verdict {
    if !visible {
        return Verdict::Keep;
    }
    if intent == Some(false) {
        return if has_sheet { Verdict::Keep } else { Verdict::OrderOut };
    }
    if on_active_space {
        Verdict::Keep
    } else {
        Verdict::Restick
    }
}

fn window<'a>(ns_window: *mut c_void) -> Option<&'a AnyObject> {
    // SAFETY: 부른 쪽이 살아 있는 NSWindow 포인터를 넘긴다(장부의 포인터는 창을 없앨 때 `forget`으로 뺀다).
    unsafe { (ns_window as *const AnyObject).as_ref() }
}

/// 시트가 붙어 있는지(메인 스레드).
fn has_sheet(w: &AnyObject) -> bool {
    crate::guard::objc_guard("cover::has_sheet", || {
        // SAFETY: NSWindow 공개 읽기 메서드(메인 스레드 — 부른 쪽이 확인).
        let sheet: *mut AnyObject = unsafe { msg_send![w, attachedSheet] };
        !sheet.is_null()
    })
    .unwrap_or(false)
}

/// `space_join`이 부른다: 보이는지·지금 Space에 있는지는 이미 읽었으니 의도와 시트만 더 본다(메인 스레드).
pub(crate) fn decide(ns_window: *mut c_void, visible: bool, on_active_space: bool) -> Verdict {
    let intent = intent(ns_window);
    let sheet = visible && intent == Some(false) && window(ns_window).is_some_and(has_sheet);
    verdict(intent, visible, on_active_space, sheet)
}

/// 의도 없이 떠 있는 덮개 하나를 내린다(메인 스레드). 내렸으면 true. 정상이면 상태 읽기 한두 번뿐이다.
pub(crate) fn hide_if_stale(ns_window: *mut c_void, reason: &str) -> bool {
    if MainThreadMarker::new().is_none() || intent(ns_window) != Some(false) {
        return false;
    }
    let Some(w) = window(ns_window) else { return false };
    let hidden = crate::guard::objc_guard("cover::hide_if_stale", || {
        // SAFETY: NSWindow 공개 메서드(메인 스레드).
        unsafe {
            let visible: Bool = msg_send![w, isVisible];
            if verdict(Some(false), visible.as_bool(), true, has_sheet(w)) != Verdict::OrderOut {
                return None;
            }
            let number: isize = msg_send![w, windowNumber];
            let _: () = msg_send![w, orderOut: std::ptr::null::<AnyObject>()];
            Some(number)
        }
    });
    let Some(Some(number)) = hidden else { return false };
    log::warn!("cover: {} window #{number} was on screen without being shown by us ({reason}); hid it", role_of(ns_window));
    true
}

/// 의도 없이 떠 있는 덮개를 모두 내린다(메인 스레드). 내린 창 수를 돌려준다(정상이면 0 — 창마다 상태 읽기 몇 번).
/// 대화상자를 닫은 뒤, 단축키·트레이를 누를 때 부른다 — 어떤 경로로 덮개가 남아도 사람이 빠져나올 수 있게.
pub fn enforce(reason: &str) -> usize {
    if MainThreadMarker::new().is_none() {
        return 0;
    }
    let stale: Vec<usize> = ledger().windows.iter().filter(|(_, e)| !e.intended).map(|(&k, _)| k).collect();
    stale.into_iter().filter(|&ptr| hide_if_stale(ptr as *mut c_void, reason)).count()
}

/// 창별 알림(알림의 대상 = 그 창): 그 창이 의도 없이 뜬 덮개면 바로 내린다.
/// - `NSWindowDidEndSheetNotification`: 시트가 끝났는데 시트가 올려 둔 부모(숨겨 둔 덮개)가 남은 경우.
/// - `NSWindowDidChangeOcclusionStateNotification`: 문서화된 알림이지만 다시 올릴 때는 오지 않을 때가 있다(보조).
/// - `NSWindowDidOrderOnScreenAndFinishAnimatingNotification`: 화면에 오를 때마다 오지만 문서화되지 않은 이름이다(보조 —
///   이름이 바뀌어 오지 않으면 이 감시만 빠지고 나머지 길은 그대로다).
const WINDOW_NOTIFICATIONS: [&str; 3] = [
    "NSWindowDidEndSheetNotification",
    "NSWindowDidChangeOcclusionStateNotification",
    "NSWindowDidOrderOnScreenAndFinishAnimatingNotification",
];

/// 앱 활성·비활성이 바뀔 때: 장부의 모든 덮개를 본다(대화상자·팝오버·다른 앱 전환 언저리).
const APP_NOTIFICATIONS: [&str; 2] = ["NSApplicationDidBecomeActiveNotification", "NSApplicationDidResignActiveNotification"];

/// 메인 큐 밖으로 보내지 않는 창 참조(다음 차례까지 창을 붙잡아 둔다).
struct MainQueueObject(objc2::rc::Retained<AnyObject>);
// SAFETY: 메인 큐의 알림 블록에서 만들고 메인 큐의 다음 블록 안에서만 꺼내 쓴다.
unsafe impl Send for MainQueueObject {}

fn observe(name: &str, block: &RcBlock<dyn Fn(NonNull<NSNotification>)>) {
    let name = NSString::from_str(name);
    // SAFETY: 블록은 'static이고 센터가 복사해 둔다. 관찰자는 앱이 끝날 때까지 둔다.
    let token = unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(&name),
            None,
            Some(&NSOperationQueue::mainQueue()),
            block,
        )
    };
    std::mem::forget(token);
}

/// 덮개 감시를 켠다(메인 스레드에서 한 번). 우리가 올릴 때는 의도를 먼저 적으므로 걸리지 않는다.
/// 정상이면 알림마다 장부 조회 한 번(앱 알림은 덮개 수만큼 상태 읽기)이다.
pub fn watch() {
    if MainThreadMarker::new().is_none() {
        log::warn!("cover::watch called off main thread");
        return;
    }
    let on_window: RcBlock<dyn Fn(NonNull<NSNotification>)> = RcBlock::new(|n: NonNull<NSNotification>| {
        ffi_guard!("macos_cover_window_notification", (), {
            // SAFETY: 알림 센터가 넘긴 살아 있는 알림(메인 큐).
            let n = unsafe { n.as_ref() };
            let Some(obj) = n.object() else { return };
            if intent(objc2::rc::Retained::as_ptr(&obj).cast_mut().cast()) != Some(false) {
                return;
            }
            // AppKit이 창을 올리는 도중(시트 붙이기 등)에 끼어들지 않게 메인 큐 다음 차례에 본다 — 그때는 붙은 시트도 보인다.
            let win = MainQueueObject(obj);
            let reason = n.name().to_string();
            dispatch2::DispatchQueue::main().exec_async(move || {
                let win = win;
                let _ = hide_if_stale(objc2::rc::Retained::as_ptr(&win.0).cast_mut().cast(), &reason);
            });
        });
    });
    for name in WINDOW_NOTIFICATIONS {
        observe(name, &on_window);
    }
    let on_app: RcBlock<dyn Fn(NonNull<NSNotification>)> = RcBlock::new(|n: NonNull<NSNotification>| {
        ffi_guard!("macos_cover_app_notification", (), {
            // SAFETY: 알림 센터가 넘긴 살아 있는 알림(메인 큐).
            let _ = enforce(&unsafe { n.as_ref() }.name().to_string());
        });
    });
    for name in APP_NOTIFICATIONS {
        observe(name, &on_app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 내린_뒤_떠_있는_덮개는_space와_무관하게_내린다() {
        assert_eq!(verdict(Some(false), true, false, false), Verdict::OrderOut, "다른 Space에 남은 것도 다시 끼우지 않는다");
        assert_eq!(verdict(Some(false), true, true, false), Verdict::OrderOut, "지금 화면을 덮고 있는 것도 내린다");
    }

    #[test]
    fn 시트가_붙은_동안은_대화상자를_지키려고_두었다가_끝난_뒤_내린다() {
        assert_eq!(verdict(Some(false), true, true, true), Verdict::Keep);
        assert_eq!(verdict(Some(false), true, true, false), Verdict::OrderOut);
    }

    #[test]
    fn 올린_덮개와_장부에_없는_창은_예전처럼_빠진_space에만_다시_끼운다() {
        for intent in [Some(true), None] {
            assert_eq!(verdict(intent, true, false, false), Verdict::Restick, "{intent:?}");
            assert_eq!(verdict(intent, true, true, false), Verdict::Keep, "{intent:?}");
            assert_eq!(verdict(intent, false, false, false), Verdict::Keep, "{intent:?}: 숨은 창은 건드리지 않는다");
        }
        assert_eq!(verdict(Some(false), false, false, false), Verdict::Keep, "숨은 덮개도 건드리지 않는다");
    }

    #[test]
    fn 장부는_등록한_창의_의도만_적고_이름으로도_찾고_뺀_창은_잊는다() {
        // 실제 창 대신 서로 다른 가짜 주소(장부는 주소만 쓴다 — 창 메서드는 부르지 않는다)
        let a = 0x10_usize as *mut c_void;
        let b = 0x20_usize as *mut c_void;
        set_intent(b, true);
        assert_eq!(intent(b), None, "등록하지 않은 창은 기록하지 않는다");
        register_named("ov-test", a, "overlay");
        assert_eq!(intent(a), Some(false), "처음엔 숨김 의도");
        set_intent(a, true);
        assert_eq!(intent(a), Some(true));
        set_intent_named("ov-test", false);
        assert_eq!(intent(a), Some(false), "작업 스레드는 이름으로 내림을 적는다");
        register(a, "overlay");
        assert_eq!(intent(a), Some(false), "다시 등록해도 의도는 그대로");
        forget(a);
        assert_eq!(intent(a), None);
        set_intent_named("ov-test", true);
        assert_eq!(intent(a), None, "뺀 창의 이름도 잊는다");
    }
}
