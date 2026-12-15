//! 시스템 사건(M11): 디스플레이 변경·잠금·해제·절전·깨어남·테마 → `SystemEvent`.
//! 모두 메인 스레드 실행 고리에서 온다(디스플레이 콜백·알림 센터 기본 큐). 처리기는 메인 스레드로 넘길 일만 한다.
//! 화면 잠김 여부(`secure_desktop`)도 여기.

use block2::RcBlock;
use ink_app::SystemEvent;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{define_class, msg_send, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSStatusItem, NSView, NSWorkspace,
    NSWorkspaceDidWakeNotification, NSWorkspaceSessionDidBecomeActiveNotification, NSWorkspaceSessionDidResignActiveNotification,
    NSWorkspaceWillSleepNotification,
};
use objc2_foundation::{
    ns_string, NSArray, NSDictionary, NSDistributedNotificationCenter, NSNotification, NSNotificationCenter, NSNumber, NSOperationQueue, NSRect,
    NSString, NSUserDefaults,
};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicI8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

type Callback = Arc<dyn Fn(SystemEvent) + Send + Sync>;

static CALLBACK: OnceLock<Callback> = OnceLock::new();

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGDisplayRegisterReconfigurationCallback(cb: extern "C" fn(u32, u32, *mut c_void), user: *mut c_void) -> i32;
    fn CGSessionCopyCurrentDictionary() -> *const c_void;
}

/// `kCGDisplayBeginConfigurationFlag` — 바뀌기 직전 알림(무시하고 끝난 뒤만 받는다).
const BEGIN_CONFIGURATION: u32 = 1;

extern "C" fn on_display(_display: u32, flags: u32, _user: *mut c_void) {
    ffi_guard!("macos_on_display", (), {
        if flags & BEGIN_CONFIGURATION != 0 {
            return;
        }
        crate::capture::invalidate();
        let _ = crate::refresh_space();
        if let Some(cb) = CALLBACK.get() {
            cb(SystemEvent::DisplayChange);
        }
    });
}

fn observe(center: &NSNotificationCenter, name: &NSString, ev: SystemEvent) {
    let main_q = NSOperationQueue::mainQueue();
    let block = RcBlock::new(move |_n: NonNull<NSNotification>| {
        ffi_guard!("macos_notification", (), {
            if let Some(cb) = CALLBACK.get() {
                cb(ev);
            }
        });
    });
    // SAFETY: 블록은 'static이고 센터가 복사해 둔다. 관찰자 표는 앱이 끝날 때까지 둔다(되돌리지 않음).
    let token = unsafe { center.addObserverForName_object_queue_usingBlock(Some(name), None, Some(&main_q), &block) };
    std::mem::forget(token);
}

/// 사건을 듣기 시작한다(한 번만). 메인 스레드에서 부른다. 이미 듣고 있으면 false.
pub fn listen(cb: impl Fn(SystemEvent) + Send + Sync + 'static) -> bool {
    if CALLBACK.set(Arc::new(cb)).is_err() {
        return false;
    }
    // SAFETY: 콜백은 프로그램이 끝날 때까지 산다(정적 함수, 사용자 포인터 없음).
    let err = unsafe { CGDisplayRegisterReconfigurationCallback(on_display, std::ptr::null_mut()) };
    if err != 0 {
        log::warn!("display reconfiguration callback failed: {err}");
    }
    let ws = NSWorkspace::sharedWorkspace().notificationCenter();
    // SAFETY: AppKit 알림 이름 상수.
    unsafe {
        observe(&ws, NSWorkspaceWillSleepNotification, SystemEvent::Suspend);
        observe(&ws, NSWorkspaceDidWakeNotification, SystemEvent::Resume);
        observe(&ws, NSWorkspaceSessionDidResignActiveNotification, SystemEvent::Lock);
        observe(&ws, NSWorkspaceSessionDidBecomeActiveNotification, SystemEvent::Unlock);
    }
    // Space를 넘기면 켜 둔 모든 Space 창(핀·판서·확대 등)이 새 Space에 실제로 있는지 보고 빠졌으면 다시 끼운다.
    let space_block = RcBlock::new(move |_n: NonNull<NSNotification>| {
        ffi_guard!("macos_space_change", (), {
            crate::space_join::sweep_after_space_change();
        });
    });
    // SAFETY: AppKit 알림 이름 상수. 블록은 'static이고 센터가 복사해 둔다(앱이 끝날 때까지 둔다).
    let space_token = unsafe {
        ws.addObserverForName_object_queue_usingBlock(
            Some(objc2_app_kit::NSWorkspaceActiveSpaceDidChangeNotification),
            None,
            Some(&NSOperationQueue::mainQueue()),
            &space_block,
        )
    };
    std::mem::forget(space_token);
    // 우리가 내린 덮개(정지 화면·확대·오버레이)가 다른 경로로 화면에 오르면 바로 내린다.
    crate::cover::watch();
    // 잠금·해제·테마는 분산 알림(문서화된 이름은 없지만 오래 쓰여 온 시스템 알림)
    let dist = NSDistributedNotificationCenter::defaultCenter();
    observe(&dist, &NSString::from_str("com.apple.screenIsLocked"), SystemEvent::Lock);
    observe(&dist, &NSString::from_str("com.apple.screenIsUnlocked"), SystemEvent::Unlock);
    LAST_EMITTED_DARK.store(i8::from(system_is_dark()), Ordering::SeqCst);
    let theme_name = NSString::from_str("AppleInterfaceThemeChangedNotification");
    let main_q = NSOperationQueue::mainQueue();
    let theme_block = RcBlock::new(move |_n: NonNull<NSNotification>| {
        ffi_guard!("macos_theme_notification", (), {
            if !swap_changed(&LAST_EMITTED_DARK, system_is_dark()) {
                return;
            }
            // OS 테마 전환 직후 메뉴바 외관 상태도 함께 동기화해 직후 중복 알림을 억제한다.
            LAST_EMITTED_LIGHT.store(current_light_flag(), Ordering::SeqCst);
            if let Some(cb) = CALLBACK.get() {
                cb(SystemEvent::ThemeChange);
            }
        });
    });
    // SAFETY: 블록은 'static이고 분산 알림 센터가 복사해 보관한다.
    let theme_token = unsafe { dist.addObserverForName_object_queue_usingBlock(Some(&theme_name), None, Some(&main_q), &theme_block) };
    std::mem::forget(theme_token);
    true
}

#[derive(Default)]
struct MenuBarAppearance(Mutex<Option<bool>>);

impl MenuBarAppearance {
    fn update(&self, appearance: &NSAppearance) -> bool {
        // AppKit의 가장 가까운 모양을 고르면 고대비·반투명 모양도 같은 기준으로 처리된다.
        let (light, dark) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
        let names = NSArray::from_slice(&[light, dark]);
        let matched = appearance.bestMatchFromAppearancesWithNames(&names).map(|name| name.isEqualToString(light));
        let mut last = self.0.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::replace(&mut *last, matched) != matched
    }

    fn is_light(&self) -> bool {
        let matched = *self.0.lock().unwrap_or_else(|e| e.into_inner());
        matched.unwrap_or_else(|| {
            let style = NSUserDefaults::standardUserDefaults().stringForKey(ns_string!("AppleInterfaceStyle"));
            !style.is_some_and(|s| s.isEqualToString(ns_string!("Dark")))
        })
    }
}

static MENU_BAR: MenuBarAppearance = MenuBarAppearance(Mutex::new(None));
static THEME_SEQ: AtomicU64 = AtomicU64::new(0);
// -1: 미정, 0: false, 1: true
static LAST_EMITTED_LIGHT: AtomicI8 = AtomicI8::new(-1);
static LAST_EMITTED_DARK: AtomicI8 = AtomicI8::new(-1);

fn swap_changed(slot: &AtomicI8, next: bool) -> bool {
    let val = i8::from(next);
    slot.swap(val, Ordering::SeqCst) != val
}

fn current_light_flag() -> i8 {
    i8::from(MENU_BAR.is_light())
}

fn update_menu_bar(view: &NSView) {
    if MENU_BAR.update(&view.effectiveAppearance()) {
        let seq = THEME_SEQ.fetch_add(1, Ordering::SeqCst) + 1;
        // 기동 직후·아이콘 갱신 중 AppKit이 밝기 모양을 여러 번 오가도 마지막 안정 상태만 한 번 통지한다.
        let when = dispatch2::DispatchTime::NOW.time(250_000_000);
        let _ = dispatch2::DispatchQueue::main().after(when, move || {
            if THEME_SEQ.load(Ordering::SeqCst) != seq {
                return;
            }
            if !swap_changed(&LAST_EMITTED_LIGHT, MENU_BAR.is_light()) {
                return;
            }
            if let Some(cb) = CALLBACK.get() {
                cb(SystemEvent::TrayAppearanceChange);
            }
        });
    }
}

define_class!(
    #[unsafe(super(NSView))]
    #[name = "ShookshokMenuBarAppearanceView"]
    struct MenuBarAppearanceView;

    impl MenuBarAppearanceView {
        #[unsafe(method(viewDidChangeEffectiveAppearance))]
        fn appearance_changed(&self) {
            // 상위 뷰의 기본 처리를 마친 뒤, 단추에서 물려받은 새 모양을 읽는다.
            unsafe {
                let _: () = msg_send![super(self), viewDidChangeEffectiveAppearance];
            }
            update_menu_bar(self);
        }
    }
);

/// 반투명 메뉴 막대는 배경화면에 따라 시스템과 다른 모양을 쓴다. 단추에 크기 없는 뷰를 붙이면
/// 클릭 영역을 건드리지 않고 AppKit의 모양 변경 통지를 단추와 함께 받는다.
pub fn observe_menu_bar(item: &NSStatusItem) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    let Some(button) = item.button(mtm) else { return };
    // AppKit의 initWithFrame:으로 이 하위 클래스를 초기화한다. 단추가 뷰를 소유한다.
    let view: Retained<MenuBarAppearanceView> = unsafe { msg_send![MenuBarAppearanceView::alloc(mtm), initWithFrame: NSRect::ZERO] };
    button.addSubview(&view);
    MENU_BAR.update(&button.effectiveAppearance());
    LAST_EMITTED_LIGHT.store(current_light_flag(), Ordering::SeqCst);
}

/// 단추를 얻기 전이나 모양을 해석할 수 없을 때는 시스템 설정을 쓴다.
pub fn menu_bar_is_light() -> bool {
    MENU_BAR.is_light()
}

/// 시스템 다크 모드 여부(`AppleInterfaceStyle == Dark`). 메뉴 막대 배경화면에 영향받지 않는다.
pub fn system_is_dark() -> bool {
    let style = NSUserDefaults::standardUserDefaults().stringForKey(ns_string!("AppleInterfaceStyle"));
    style.is_some_and(|s| s.isEqualToString(ns_string!("Dark")))
}

/// 화면이 잠겨 있는지(`CGSSessionScreenIsLocked`). 단축키를 조용히 무시할 때(R-SYS-3).
pub fn screen_locked() -> bool {
    // SAFETY: 받은 사전은 CF 소유권 규칙(Copy)대로 여기서 놓는다. CFDictionary ↔ NSDictionary는 무료 다리.
    unsafe {
        let d = CGSessionCopyCurrentDictionary();
        let Some(d) = Retained::from_raw(d as *mut NSDictionary<NSString, AnyObject>) else { return false };
        d.objectForKey(&NSString::from_str("CGSSessionScreenIsLocked")).and_then(|o| o.downcast::<NSNumber>().ok()).is_some_and(|n| n.boolValue())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn 회귀_상태_단추의_모양이_바뀌면_다시_그린다() {
        use objc2_app_kit::{NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua};
        let bar = super::MenuBarAppearance::default();
        let dark = NSAppearance::appearanceNamed(unsafe { NSAppearanceNameDarkAqua }).unwrap();
        let light = NSAppearance::appearanceNamed(unsafe { NSAppearanceNameAqua }).unwrap();
        assert!(bar.update(&dark));
        assert!(!bar.is_light());
        assert!(!bar.update(&dark));
        assert!(bar.update(&light));
        assert!(bar.is_light());
        assert!(!bar.update(&light));
    }

    #[test]
    fn 지금은_잠겨_있지_않다() {
        // 시험을 돌리는 동안 화면은 켜져 있다
        assert!(!super::screen_locked());
    }

    #[test]
    fn 회귀_테마와_트레이_외관_변경_디바운스는_서로_독립이다() {
        use std::sync::atomic::AtomicI8;
        let dark = AtomicI8::new(-1);
        let light = AtomicI8::new(-1);
        assert!(super::swap_changed(&dark, false));
        assert!(!super::swap_changed(&dark, false));
        assert!(super::swap_changed(&light, true));
        assert!(!super::swap_changed(&light, true));
        assert!(super::swap_changed(&light, false));
        assert!(!super::swap_changed(&dark, false));
    }

    #[test]
    fn 사용자_전환_알림_상수가_비어있지_않다() {
        use objc2_app_kit::{NSWorkspaceSessionDidBecomeActiveNotification, NSWorkspaceSessionDidResignActiveNotification};
        let resign = unsafe { NSWorkspaceSessionDidResignActiveNotification };
        let active = unsafe { NSWorkspaceSessionDidBecomeActiveNotification };
        assert!(!resign.to_string().is_empty());
        assert!(!active.to_string().is_empty());
        assert_ne!(resign.to_string(), active.to_string());
    }
}
