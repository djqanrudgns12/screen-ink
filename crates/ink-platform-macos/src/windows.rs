//! 창 목록(M4): `CGWindowListCopyWindowInfo(화면에 보이는 것만)` → `RawWindow`(앞 → 뒤).
//! 창 제목(`kCGWindowName`)은 **읽지 않는다**(05 개인정보). 소유 프로세스·경계·층·투명도만.
//!
//! 맥 사실값 → 계약 필드(결정 기록: 인수인계 §4)
//! - `handle` = `kCGWindowNumber`(CGWindowID), `pid` = `kCGWindowOwnerPID`
//! - `exe` = 실행 파일 이름(소문자, 예: `safari`), 없으면 소유자 이름(소문자)
//! - `class` = 번들 ID(예: `com.apple.Safari`), 없으면 빈 문자열(앱 가족 판정용)
//! - `topmost` = 층 > 0(떠 있는 패널·메뉴·알림), `tool` = 같음(Dock·앱 전환기에 없는 보조 창)
//! - `layered_alpha` = 창 알파 < 1일 때만 `Some(알파 × 255)`(불투명 창은 Windows의 일반 창처럼 None)
//! - 화면에 보이는 것만 받으므로 `minimized`·`cloaked`(다른 Space)는 false
//! - WindowServer(메뉴 막대·커서)·Dock 소유 창은 앱 창이 아니라 화면 장식이라 목록에서 뺀다

use crate::coords::{RectF, Space};
use ink_app::ports::PresentationState;
use ink_domain::geometry::PhysRect;
use ink_domain::snapshot::RawWindow;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::NSRunningApplication;
use objc2_core_foundation::CFArray;
use objc2_core_graphics::{
    kCGNullWindowID, CGDisplayBounds, CGDisplayMirrorsDisplay, CGGetActiveDisplayList, CGWindowListCopyWindowInfo, CGWindowListOption,
};
use objc2_foundation::{ns_string, NSArray, NSDictionary, NSNumber, NSString};
use std::collections::HashMap;

/// 앱 창이 아닌 화면 장식의 소유자.
const CHROME_OWNERS: [&str; 1] = ["Window Server"];
const CHROME_BUNDLES: [&str; 1] = ["com.apple.dock"];
/// 발표·전체 화면 판정에서 빼는 시스템 장식 앱(번들 ID — 소유자 이름은 OS 언어마다 달라 쓰지 않는다).
/// 알림 센터는 화면 크기의 투명 창(층 23)을 늘 띄워 두어, 빼지 않으면 늘 '발표 중'으로 보여 업데이트 알림이 뜨지 않는다.
const PRESENTATION_IGNORED_BUNDLES: [&str; 4] =
    ["com.apple.dock", "com.apple.notificationcenterui", "com.apple.controlcenter", "com.apple.WindowManager"];

fn num(d: &NSDictionary<NSString, AnyObject>, key: &NSString) -> Option<Retained<NSNumber>> {
    d.objectForKey(key).and_then(|o| o.downcast::<NSNumber>().ok())
}

fn bounds(d: &NSDictionary<NSString, AnyObject>) -> Option<RectF> {
    let b = d.objectForKey(ns_string!("kCGWindowBounds"))?.downcast::<NSDictionary>().ok()?;
    // SAFETY: CG가 만든 경계 사전은 NSString → NSNumber.
    let b: &NSDictionary<NSString, AnyObject> = unsafe { &*(&*b as *const NSDictionary as *const NSDictionary<NSString, AnyObject>) };
    let f = |k: &NSString| num(b, k).map(|n| n.doubleValue());
    Some(RectF::new(
        f(ns_string!("X"))?,
        f(ns_string!("Y"))?,
        f(ns_string!("Width"))?,
        f(ns_string!("Height"))?,
    ))
}

#[derive(Clone, Default)]
struct App {
    exe: String,
    bundle: String,
}

fn app_of(pid: i32, owner: &str) -> App {
    let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid);
    let exe = app
        .as_ref()
        .and_then(|a| a.executableURL())
        .and_then(|u| u.lastPathComponent())
        .map(|s| s.to_string().to_lowercase())
        .unwrap_or_else(|| owner.to_lowercase());
    let bundle = app.as_ref().and_then(|a| a.bundleIdentifier()).map(|s| s.to_string()).unwrap_or_default();
    App { exe, bundle }
}

/// 창 하나(CGWindowID)의 소유 pid와 경계(CG 전역 포인트) — AX 색인이 그 앱의 AX 창을 찾을 때(M9).
pub(crate) fn owner_and_bounds(window: u32) -> Option<(i32, RectF)> {
    let list = CGWindowListCopyWindowInfo(CGWindowListOption::OptionIncludingWindow, window)?;
    // SAFETY: 위 `top_windows`와 같은 무료 다리.
    let list: &NSArray<NSDictionary<NSString, AnyObject>> = unsafe { &*(&*list as *const CFArray as *const NSArray<NSDictionary<NSString, AnyObject>>) };
    let d = list.iter().next()?;
    Some((num(&d, ns_string!("kCGWindowOwnerPID"))?.intValue(), bounds(&d)?))
}

/// 창 추적 녹화용: 대상 창이 지금 화면에 보이면 물리 사각형, 최소화·다른 Space·숨김이면 `None`.
pub(crate) fn visible_rect(window: u32, space: &Space) -> Option<PhysRect> {
    let list = CGWindowListCopyWindowInfo(CGWindowListOption::OptionIncludingWindow, window)?;
    // SAFETY: 위 `owner_and_bounds`와 같은 무료 다리.
    let list: &NSArray<NSDictionary<NSString, AnyObject>> = unsafe { &*(&*list as *const CFArray as *const NSArray<NSDictionary<NSString, AnyObject>>) };
    let d = list.iter().next()?;
    if !num(&d, ns_string!("kCGWindowIsOnscreen")).is_some_and(|n| n.boolValue()) {
        return None;
    }
    let alpha = num(&d, ns_string!("kCGWindowAlpha")).map(|n| n.doubleValue()).unwrap_or(1.0);
    if alpha <= 0.0 {
        return None;
    }
    let b = bounds(&d)?;
    if b.w <= 0.0 || b.h <= 0.0 {
        return None;
    }
    Some(space.rect_to_phys(b))
}

/// Z 순서(앞 → 뒤) 화면에 보이는 창 전부. 거르기는 도메인(`snapshot::filter_windows`)이 한다.
pub fn top_windows(space: &Space) -> Vec<RawWindow> {
    let opts = CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
    let Some(list) = CGWindowListCopyWindowInfo(opts, kCGNullWindowID) else { return Vec::new() };
    // SAFETY: CFArray와 NSArray는 무료 다리(toll-free bridged)이고, 원소는 CG가 만든 사전이다.
    let list: &NSArray<NSDictionary<NSString, AnyObject>> = unsafe { &*(&*list as *const CFArray as *const NSArray<NSDictionary<NSString, AnyObject>>) };
    let mut apps: HashMap<i32, App> = HashMap::new();
    let mut out = Vec::with_capacity(list.count());
    for d in list.iter() {
        let (Some(id), Some(pid)) = (num(&d, ns_string!("kCGWindowNumber")), num(&d, ns_string!("kCGWindowOwnerPID"))) else { continue };
        let pid = pid.intValue();
        let owner = d.objectForKey(ns_string!("kCGWindowOwnerName")).and_then(|o| o.downcast::<NSString>().ok()).map(|s| s.to_string()).unwrap_or_default();
        if CHROME_OWNERS.contains(&owner.as_str()) {
            continue;
        }
        let app = apps.entry(pid).or_insert_with(|| app_of(pid, &owner)).clone();
        if CHROME_BUNDLES.contains(&app.bundle.as_str()) {
            continue;
        }
        let layer = num(&d, ns_string!("kCGWindowLayer")).map(|n| n.intValue()).unwrap_or(0);
        let alpha = num(&d, ns_string!("kCGWindowAlpha")).map(|n| n.doubleValue()).unwrap_or(1.0);
        let rect = bounds(&d).map(|r| space.rect_to_phys(r)).unwrap_or_default();
        out.push(RawWindow {
            handle: id.unsignedIntValue() as u64,
            pid: pid.max(0) as u32,
            exe: app.exe,
            class: app.bundle,
            rect,
            visible: true,
            minimized: false,
            maximized: false,
            cloaked: false,
            hung: false,
            click_through: false,
            layered_alpha: (alpha < 1.0).then(|| (alpha.clamp(0.0, 1.0) * 255.0).round() as u8),
            topmost: layer > 0,
            tool: layer > 0,
        });
    }
    out
}

/// 지금 활성 창 — Shift+F2·F2 두 번(R-WIN-2). 맨 앞 앱의 가장 앞 일반 창(층 0). 맨 앞이 우리 앱(섬·팝오버가 잠깐 앞에
/// 올라온 경우)이면 그 바로 뒤의 일반 창. 창 제목은 읽지 않는다.
pub fn foreground_window(space: &Space) -> Option<u64> {
    let front = objc2_app_kit::NSWorkspace::sharedWorkspace().frontmostApplication().map(|a| a.processIdentifier().max(0) as u32);
    pick_foreground(&top_windows(space), front, std::process::id())
}

/// [`foreground_window`]의 고르기(순수 함수). `list`는 앞 → 뒤 순서.
pub(crate) fn pick_foreground(list: &[RawWindow], front_pid: Option<u32>, own_pid: u32) -> Option<u64> {
    let valid = |w: &&RawWindow| w.rect.w > 0 && w.rect.h > 0 && w.pid != own_pid;
    let normal = |w: &&RawWindow| valid(w) && !w.topmost;
    match front_pid {
        // 최전면 앱이 일반 창이 아닌 floating 창만 띠운 경우까지 포함하되 일반 창을 우선(CAP-21)
        Some(pid) if pid != own_pid => list
            .iter()
            .filter(normal)
            .find(|w| w.pid == pid)
            .or_else(|| list.iter().filter(valid).find(|w| w.pid == pid))
            .map(|w| w.handle),
        _ => list.iter().find(normal).map(|w| w.handle),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProbeWindow {
    pub pid: i32,
    pub layer: i32,
    pub alpha: f64,
    pub owner: String,
    /// 소유 앱의 번들 ID(없으면 빈 문자열).
    pub bundle: String,
    pub bounds: RectF,
}

/// 모든 활성 디스플레이와 화면상 창으로 발표/전체 화면 점유 여부를 판정한다(Option A Fail-Open).
/// 메뉴바·노치 아래 일반 최대화 창(`layer == 0`)은 `Clear`로 두고, 메뉴바까지 덮는 전체 화면 또는 전용 발표 레이어(`layer > 0`)만 `Blocked`로 판정한다.
pub fn classify_presentation(displays: &[RectF], windows: &[ProbeWindow], own_pid: i32) -> PresentationState {
    if displays.is_empty() {
        return PresentationState::Unknown;
    }
    for w in windows {
        if w.pid == own_pid || w.layer < 0 || w.alpha < 0.9 {
            continue;
        }
        if CHROME_OWNERS.contains(&w.owner.as_str()) || w.owner == "Dock" || PRESENTATION_IGNORED_BUNDLES.contains(&w.bundle.as_str()) {
            continue;
        }
        for d in displays {
            let w_right = w.bounds.x + w.bounds.w;
            let w_bottom = w.bounds.y + w.bounds.h;
            let d_right = d.x + d.w;
            let d_bottom = d.y + d.h;
            if w.bounds.x > d.x + 2.0 || w_right < d_right - 2.0 {
                continue;
            }
            let full_height = w.bounds.y <= d.y + 2.0 && w_bottom >= d_bottom - 2.0;
            let notched_or_menubar = w.bounds.y <= d.y + 44.0 && w_bottom >= d_bottom - 2.0;
            if full_height || (w.layer > 0 && notched_or_menubar) {
                return PresentationState::Blocked;
            }
        }
    }
    PresentationState::Clear
}

/// 백그라운드 스레드에서도 안전하게 발표/전체 화면 여부를 조회한다(`NSScreen`/`capture::warm()` 미호출).
pub fn presentation_state() -> PresentationState {
    let mut ids = [0u32; 16];
    let mut n = 0u32;
    // SAFETY: 스택 버퍼 길이를 넘겨 활성 디스플레이 ID만 읽는다.
    let err = unsafe { CGGetActiveDisplayList(ids.len() as u32, ids.as_mut_ptr(), &mut n) };
    if err != objc2_core_graphics::CGError(0) {
        return PresentationState::Unknown;
    }
    let displays: Vec<RectF> = ids[..n as usize]
        .iter()
        .copied()
        .filter(|&id| CGDisplayMirrorsDisplay(id) == 0)
        .map(|id| {
            let r = CGDisplayBounds(id);
            RectF::new(r.origin.x, r.origin.y, r.size.width, r.size.height)
        })
        .collect();
    if displays.is_empty() {
        return PresentationState::Unknown;
    }

    let opts = CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
    let Some(list) = CGWindowListCopyWindowInfo(opts, kCGNullWindowID) else {
        return PresentationState::Unknown;
    };
    // SAFETY: CFArray와 NSArray는 무료 다리(toll-free bridged)이고 원소는 CoreGraphics 사전이다.
    let list: &NSArray<NSDictionary<NSString, AnyObject>> = unsafe { &*(&*list as *const CFArray as *const NSArray<NSDictionary<NSString, AnyObject>>) };
    let mut probed = Vec::with_capacity(list.count());
    let mut apps: HashMap<i32, App> = HashMap::new();
    for d in list.iter() {
        let Some(pid) = num(&d, ns_string!("kCGWindowOwnerPID")).map(|v| v.intValue()) else {
            continue;
        };
        let layer = num(&d, ns_string!("kCGWindowLayer")).map(|v| v.intValue()).unwrap_or(0);
        let alpha = num(&d, ns_string!("kCGWindowAlpha")).map(|v| v.doubleValue()).unwrap_or(1.0);
        let owner = d
            .objectForKey(ns_string!("kCGWindowOwnerName"))
            .and_then(|o| o.downcast::<NSString>().ok())
            .map(|s| s.to_string())
            .unwrap_or_default();
        let Some(rect) = bounds(&d) else { continue };
        let bundle = apps.entry(pid).or_insert_with(|| app_of(pid, &owner)).bundle.clone();
        probed.push(ProbeWindow {
            pid,
            layer,
            alpha,
            owner,
            bundle,
            bounds: rect,
        });
    }
    classify_presentation(&displays, &probed, std::process::id() as i32)
}

#[cfg(test)]
mod foreground_tests {
    use super::{classify_presentation, pick_foreground, ProbeWindow};
    use crate::coords::RectF;
    use ink_app::ports::PresentationState;
    use ink_domain::geometry::PhysRect;
    use ink_domain::snapshot::RawWindow;

    fn w(handle: u64, pid: u32, topmost: bool) -> RawWindow {
        RawWindow { handle, pid, rect: PhysRect { x: 0, y: 0, w: 100, h: 100 }, topmost, tool: topmost, visible: true, ..Default::default() }
    }

    #[test]
    fn 맨_앞_앱의_가장_앞_일반_창() {
        let list = [w(1, 9, true), w(2, 5, false), w(3, 7, false), w(4, 7, false)];
        assert_eq!(pick_foreground(&list, Some(7), 1), Some(3), "떠 있는 층·다른 앱 창은 건너뜀");
    }

    #[test]
    fn 우리_앱이_앞이면_바로_뒤_창() {
        let list = [w(1, 1, false), w(2, 5, false)];
        assert_eq!(pick_foreground(&list, Some(1), 1), Some(2));
        assert_eq!(pick_foreground(&list, None, 1), Some(2));
    }

    #[test]
    fn 맨_앞_앱에_창이_없으면_없음() {
        let list = [w(2, 5, false)];
        assert_eq!(pick_foreground(&list, Some(7), 1), None);
    }

    fn pw(pid: i32, layer: i32, alpha: f64, owner: &str, bounds: RectF) -> ProbeWindow {
        pwb(pid, layer, alpha, owner, "", bounds)
    }

    fn pwb(pid: i32, layer: i32, alpha: f64, owner: &str, bundle: &str, bounds: RectF) -> ProbeWindow {
        ProbeWindow {
            pid,
            layer,
            alpha,
            owner: owner.into(),
            bundle: bundle.into(),
            bounds,
        }
    }

    #[test]
    fn 알림_센터_투명_덮개는_os_언어와_상관없이_발표로_보지_않는다() {
        let displays = [RectF::new(0.0, 0.0, 1920.0, 1080.0), RectF::new(1920.0, 0.0, 1920.0, 1080.0)];
        // 한국어 macOS: 소유자 이름이 '알림 센터'인 층 23 화면 크기 창이 늘 떠 있다(실측).
        for owner in ["알림 센터", "Notification Center", "通知センター"] {
            let overlay = [pwb(500, 23, 1.0, owner, "com.apple.notificationcenterui", RectF::new(0.0, 0.0, 1920.0, 1080.0))];
            assert_eq!(classify_presentation(&displays, &overlay, 999), PresentationState::Clear, "{owner}");
        }
        // 제어 센터·스테이지 매니저도 화면 장식이다.
        let chrome = [
            pwb(501, 25, 1.0, "제어 센터", "com.apple.controlcenter", RectF::new(1920.0, 0.0, 1920.0, 1080.0)),
            pwb(502, 0, 1.0, "WindowManager", "com.apple.WindowManager", RectF::new(0.0, 0.0, 1920.0, 1080.0)),
        ];
        assert_eq!(classify_presentation(&displays, &chrome, 999), PresentationState::Clear);
        // 같은 크기의 일반 앱 전체 화면은 여전히 발표로 본다.
        let keynote = [pwb(600, 0, 1.0, "Keynote", "com.apple.iWork.Keynote", RectF::new(1920.0, 0.0, 1920.0, 1080.0))];
        assert_eq!(classify_presentation(&displays, &keynote, 999), PresentationState::Blocked);
    }

    #[test]
    fn 보조_디스플레이_슬라이드와_특수_발표_창을_차단으로_분류한다() {
        let displays = [RectF::new(0.0, 0.0, 1512.0, 982.0), RectF::new(1512.0, 0.0, 1920.0, 1080.0)];
        // 주 화면엔 발표자 노트 창, 보조 화면엔 전체 슬라이드
        let windows = [
            pw(200, 0, 1.0, "Microsoft PowerPoint", RectF::new(40.0, 60.0, 1000.0, 700.0)),
            pw(200, 0, 1.0, "Microsoft PowerPoint", RectF::new(1512.0, 0.0, 1920.0, 1080.0)),
        ];
        assert_eq!(classify_presentation(&displays, &windows, 999), PresentationState::Blocked);

        // 비Zero layer + 노치 38pt 여백 특수 발표 창
        let special = [pw(300, 1000, 1.0, "Keynote", RectF::new(0.0, 38.0, 1512.0, 944.0))];
        assert_eq!(classify_presentation(&displays, &special, 999), PresentationState::Blocked);
    }

    #[test]
    fn 일반_최대화와_자체창_배경_반투명은_clear로_허용한다() {
        let displays = [RectF::new(0.0, 0.0, 1512.0, 982.0)];
        // layer=0이고 메뉴바/노치 아래 일반 최대화 창은 Clear (Option A Fail-Open)
        let maximized = [pw(400, 0, 1.0, "Safari", RectF::new(0.0, 25.0, 1512.0, 957.0))];
        assert_eq!(classify_presentation(&displays, &maximized, 999), PresentationState::Clear);

        // 자체 앱 전체 창·배경(layer < 0)·반투명(alpha < 0.9)·Window Server는 무시 -> Clear
        let ignorable = [
            pw(999, 0, 1.0, "Shookshok", RectF::new(0.0, 0.0, 1512.0, 982.0)),
            pw(10, -2147483624, 1.0, "Finder", RectF::new(0.0, 0.0, 1512.0, 982.0)),
            pw(20, 0, 0.5, "Overlay", RectF::new(0.0, 0.0, 1512.0, 982.0)),
            pw(30, 24, 1.0, "Window Server", RectF::new(0.0, 0.0, 1512.0, 982.0)),
        ];
        assert_eq!(classify_presentation(&displays, &ignorable, 999), PresentationState::Clear);

        // Finder 일반/훑어보기 창(layer >= 0)이 전체를 덮으면 Blocked
        let finder_full = [pw(10, 0, 1.0, "Finder", RectF::new(0.0, 0.0, 1512.0, 982.0))];
        assert_eq!(classify_presentation(&displays, &finder_full, 999), PresentationState::Blocked);

        // 디스플레이 정보 없으면 Unknown
        assert_eq!(classify_presentation(&[], &ignorable, 999), PresentationState::Unknown);

        // 다중 모니터에서 왼쪽 모니터에 걸친 창이나 높이가 모자란 창은 오른쪽 모니터를 덮었다고 오판하지 않는다.
        let dual = [RectF::new(0.0, 0.0, 1920.0, 1080.0), RectF::new(1920.0, 0.0, 1920.0, 1080.0)];
        let cross_or_partial = [
            pw(200, 0, 1.0, "Preview", RectF::new(-500.0, 0.0, 1920.0, 1080.0)),
            pw(200, 0, 1.0, "Preview", RectF::new(1000.0, 0.0, 1920.0, 1080.0)),
            pw(200, 0, 1.0, "Preview", RectF::new(1920.0, 0.0, 1920.0, 900.0)),
        ];
        assert_eq!(classify_presentation(&dual, &cross_or_partial, 999), PresentationState::Clear);
    }
}
