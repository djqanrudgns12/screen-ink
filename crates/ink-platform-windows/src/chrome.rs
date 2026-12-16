//! 창 외곽·테마·모서리·동적 보이는 틀(W/V/C) 계산과 DWM 속성 제어.
//!
//! 순수 판정·배치 계산은 모든 OS에서 컴파일·단위 시험하고, Win32 DWM·레지스트리 호출만
//! `#[cfg(windows)]` 안에 둔다.

use ink_domain::geometry::PhysRect;

pub const DWMWA_TRANSITIONS_FORCEDISABLED: u32 = 3;
pub const DWMWA_EXTENDED_FRAME_BOUNDS_ATTR: u32 = 9;
pub const DWMWA_CLOAK: u32 = 13;
pub const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
pub const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
pub const DWMWA_BORDER_COLOR: u32 = 34;

pub const DWMWA_COLOR_NONE: u32 = 0xFFFF_FFFE;
pub const DWMWA_COLOR_DEFAULT: u32 = 0xFFFF_FFFF;
/// 업데이트 창(`ink-update`) 라이트 DWM 테두리 색(#D2D6DF, Win32 COLORREF 0x00BBGGRR).
pub const UPDATE_BORDER_LIGHT: u32 = 0x00DF_D6D2;
/// 업데이트 창(`ink-update`) 다크 DWM 테두리 색(#343946, Win32 COLORREF 0x00BBGGRR).
pub const UPDATE_BORDER_DARK: u32 = 0x0046_3934;

/// 테마에 맞는 업데이트 창 DWM 테두리 색상(COLORREF)을 반환한다.
pub const fn update_border_color(dark: bool) -> u32 {
    if dark {
        UPDATE_BORDER_DARK
    } else {
        UPDATE_BORDER_LIGHT
    }
}

/// C02-A 라이트 세라믹 DWM 테두리 색(#D8D6CF, Win32 COLORREF 0x00BBGGRR).
pub const POPOVER_BORDER_LIGHT: u32 = 0x00CF_D6D8;
/// C02-E 다크 세라믹 DWM 테두리 색(#2F3138, Win32 COLORREF 0x00BBGGRR).
pub const POPOVER_BORDER_DARK: u32 = 0x0038_312F;

/// 테마에 맞는 Windows 11 트레이 팝오버 DWM 테두리 색상(COLORREF)을 반환한다.
pub const fn popover_border_color(dark: bool) -> u32 {
    if dark {
        POPOVER_BORDER_DARK
    } else {
        POPOVER_BORDER_LIGHT
    }
}

pub const DWMWCP_DEFAULT: i32 = 0;
pub const DWMWCP_DONOTROUND: i32 = 1;
pub const DWMWCP_ROUND: i32 = 2;
pub const DWMWCP_ROUNDSMALL: i32 = 3;

/// 창 틀 실측값(물리 px): W(HWND 전체 사각형), V(DWM 보이는 테두리), C(클라이언트 영역).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameMetrics {
    pub window: PhysRect,
    pub visible: PhysRect,
    pub client: PhysRect,
}

/// Windows 11 빌드 번호(`>= 22000`) 판정.
pub fn is_win11_build(build: &str) -> bool {
    build.trim().parse::<u32>().is_ok_and(|n| n >= 22000)
}

/// 사용자 테마 설정과 OS 앱 라이트 여부를 결합해 실제 다크 여부를 반환한다.
pub fn resolve_dark_with_os(theme_pref: &str, apps_light: bool) -> bool {
    match theme_pref {
        "dark" => true,
        "light" => false,
        _ => !apps_light,
    }
}

/// 트레이 아이콘 사각형과 작업 영역 안에서 팝오버의 **보이는 틀(`V`)**이 정확히 놓이도록
/// HWND 외곽 원점(`W.x`, `W.y`)을 계산한다. 작업 영역이 창보다 좁아도 패닉하지 않는다.
pub fn compute_popover_origin(tray: PhysRect, work: PhysRect, metrics: FrameMetrics, gap: i32) -> (i32, i32) {
    let vis = if metrics.visible.w > 0 && metrics.visible.h > 0 {
        metrics.visible
    } else if metrics.client.w > 0 && metrics.client.h > 0 {
        metrics.client
    } else {
        metrics.window
    };
    let vw = vis.w.max(1);
    let vh = vis.h.max(1);
    let dx = vis.x - metrics.window.x;
    let dy = vis.y - metrics.window.y;

    let ideal_x = tray.x + tray.w / 2 - vw / 2;
    let gap = gap.max(0);
    let vis_x = {
        let min_x = work.x + gap;
        let max_x = work.right() - vw - gap;
        if min_x <= max_x {
            ideal_x.clamp(min_x, max_x)
        } else {
            let tight_max = work.right() - vw;
            if work.x <= tight_max {
                ideal_x.clamp(work.x, tight_max)
            } else {
                work.x
            }
        }
    };

    let mut ideal_y = tray.y - vh - gap;
    if ideal_y < work.y {
        let below = tray.bottom() + gap;
        if below + vh <= work.bottom() || (work.bottom() - below) >= (tray.y - work.y) {
            ideal_y = below;
        }
    }
    let vis_y = {
        let min_y = work.y;
        let max_y = work.bottom() - vh;
        if min_y <= max_y {
            ideal_y.clamp(min_y, max_y)
        } else {
            work.y
        }
    };

    (vis_x - dx, vis_y - dy)
}

/// 대상 창(`topmost_border`)의 외곽 테두리 반경(논리 96DPI 기준 px)을 판정한다.
pub fn target_corner_radius_px(zoomed: bool, win11: bool, dwm_ok: bool, pref: i32, has_frame: bool) -> u32 {
    if zoomed || !win11 || !dwm_ok {
        return 0;
    }
    match pref {
        DWMWCP_DONOTROUND => 0,
        DWMWCP_ROUNDSMALL => 4,
        DWMWCP_ROUND => 8,
        DWMWCP_DEFAULT if has_frame => 8,
        _ => 0,
    }
}

/// `DwmFlush` 결과와 소요 시간으로 창 숨김 직후 폴백 대기 필요 여부를 판정한다.
/// 실패했거나 `DWM_MIN_WAIT`(500 µs) 미만으로 즉시 반환된 경우(RDP·가상 디스플레이·절전) 폴백 대기가 필요하다.
pub fn should_fallback_sleep_after_dwm(dwm_ok: bool, elapsed: std::time::Duration) -> bool {
    !dwm_ok || elapsed < crate::magnifier::DWM_MIN_WAIT
}

pub(crate) fn resolve_cached_win11(
    cache: &std::sync::atomic::AtomicU8,
    probe: impl FnOnce() -> Result<bool, ()>,
) -> bool {
    use std::sync::atomic::Ordering;
    match cache.load(Ordering::Acquire) {
        1 => return false,
        2 => return true,
        _ => {}
    }
    match probe() {
        Ok(v) => {
            cache.store(if v { 2 } else { 1 }, Ordering::Release);
            v
        }
        Err(()) => false,
    }
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::ffi::c_void;
    use std::sync::atomic::AtomicU8;
    use windows_sys::Win32::Foundation::{BOOL, FALSE, HWND, POINT, RECT, TRUE};
    use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DwmSetWindowAttribute};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RRF_RT_REG_SZ};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClientRect, GetWindowRect, IsWindowVisible};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn rect_to_phys(r: RECT) -> PhysRect {
        PhysRect::from_edges(r.left, r.top, r.right, r.bottom)
    }

    fn set_dwm_u32(hwnd: HWND, attr: u32, val: u32) {
        // SAFETY: DWORD 크기(4바이트) 속성을 OS에 전달하며 미지원 OS/창 오류는 무시한다.
        unsafe {
            let _ = DwmSetWindowAttribute(hwnd, attr, (&val as *const u32).cast::<c_void>(), std::mem::size_of::<u32>() as u32);
        }
    }

    fn set_dwm_i32(hwnd: HWND, attr: u32, val: i32) {
        // SAFETY: 정수형 DWM 속성 4바이트 전달.
        unsafe {
            let _ = DwmSetWindowAttribute(hwnd, attr, (&val as *const i32).cast::<c_void>(), std::mem::size_of::<i32>() as u32);
        }
    }

    fn set_dwm_bool(hwnd: HWND, attr: u32, val: bool) {
        let b: BOOL = if val { TRUE } else { FALSE };
        // SAFETY: BOOL(i32) 4바이트 전달.
        unsafe {
            let _ = DwmSetWindowAttribute(hwnd, attr, (&b as *const BOOL).cast::<c_void>(), std::mem::size_of::<BOOL>() as u32);
        }
    }

    pub fn is_win11() -> bool {
        static CACHE: AtomicU8 = AtomicU8::new(0);
        resolve_cached_win11(&CACHE, || {
            let key = wide("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
            let name = wide("CurrentBuildNumber");
            let mut buf = [0u16; 32];
            let mut size = (buf.len() * std::mem::size_of::<u16>()) as u32;
            // SAFETY: 출력 버퍼와 크기를 함께 넘겨 읽기 전용으로 조회한다.
            let rc = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut size) };
            if rc != 0 {
                return Err(());
            }
            let len = (size as usize / 2).min(buf.len());
            let end = buf[..len].iter().position(|&c| c == 0).unwrap_or(len);
            Ok(is_win11_build(&String::from_utf16_lossy(&buf[..end])))
        })
    }

    pub fn apps_use_light_theme() -> bool {
        let key = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
        let name = wide("AppsUseLightTheme");
        let mut value: u32 = 1;
        let mut size = std::mem::size_of::<u32>() as u32;
        // SAFETY: DWORD 1개 읽기 전용 조회.
        let rc = unsafe { RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_DWORD, std::ptr::null_mut(), (&mut value as *mut u32).cast(), &mut size) };
        rc != 0 || value != 0
    }

    pub fn resolve_dark(theme_pref: &str) -> bool {
        resolve_dark_with_os(theme_pref, apps_use_light_theme())
    }

    pub fn frame_metrics(hwnd: isize) -> Option<FrameMetrics> {
        let h = hwnd as HWND;
        if h.is_null() {
            return None;
        }
        // SAFETY: Win32 창 사각형 읽기 전용 질의.
        unsafe {
            let mut wr = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            if GetWindowRect(h, &mut wr) == 0 {
                return None;
            }
            let window = rect_to_phys(wr);

            let mut cr = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            let mut pt = POINT { x: 0, y: 0 };
            let client = if GetClientRect(h, &mut cr) != 0 && ClientToScreen(h, &mut pt) != 0 && cr.right > cr.left && cr.bottom > cr.top {
                PhysRect::new(pt.x, pt.y, cr.right - cr.left, cr.bottom - cr.top)
            } else {
                window
            };

            let mut visible = client;
            if IsWindowVisible(h) != 0 {
                let mut dr = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                let hr = DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS_ATTR, (&mut dr as *mut RECT).cast::<c_void>(), std::mem::size_of::<RECT>() as u32);
                if hr == 0 && dr.right > dr.left && dr.bottom > dr.top {
                    let reasonable = (dr.left - wr.left).abs() <= 64
                        && (dr.top - wr.top).abs() <= 64
                        && (wr.right - dr.right).abs() <= 64
                        && (wr.bottom - dr.bottom).abs() <= 64;
                    if reasonable {
                        visible = rect_to_phys(dr);
                    }
                }
            }
            Some(FrameMetrics { window, visible, client })
        }
    }

    /// Class A 창(`ink-settings`, `ink-popover`)에 OS 네이티브 라운드·기본 외곽선·다크/라이트 DWM 프레임을 적용한다.
    pub fn apply_native_chrome(hwnd: isize, dark: bool, disable_transitions: bool) {
        let h = hwnd as HWND;
        if h.is_null() {
            return;
        }
        set_dwm_bool(h, DWMWA_USE_IMMERSIVE_DARK_MODE, dark);
        set_dwm_i32(h, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND);
        set_dwm_u32(h, DWMWA_BORDER_COLOR, DWMWA_COLOR_DEFAULT);
        if disable_transitions {
            set_dwm_bool(h, DWMWA_TRANSITIONS_FORCEDISABLED, true);
        }
    }

    /// Class A 창의 테마 변경 시 DWM 다크 모드와 기본 테두리 색을 다시 맞춘다.
    pub fn sync_native_chrome_theme(hwnd: isize, dark: bool) {
        let h = hwnd as HWND;
        if h.is_null() {
            return;
        }
        set_dwm_bool(h, DWMWA_USE_IMMERSIVE_DARK_MODE, dark);
        set_dwm_u32(h, DWMWA_BORDER_COLOR, DWMWA_COLOR_DEFAULT);
    }

    /// 업데이트 창(`ink-update`)에 Win11 8px 라운드·세라믹/슬레이트 DWM 외곽선·전환 비활성화를 적용한다.
    pub fn apply_update_chrome(hwnd: isize, dark: bool) {
        let h = hwnd as HWND;
        if h.is_null() {
            return;
        }
        set_dwm_bool(h, DWMWA_USE_IMMERSIVE_DARK_MODE, dark);
        set_dwm_i32(h, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND);
        set_dwm_u32(h, DWMWA_BORDER_COLOR, update_border_color(dark));
        set_dwm_bool(h, DWMWA_TRANSITIONS_FORCEDISABLED, true);
    }

    /// 트레이 팝오버(`ink-popover`)에 Win11 8px 라운드·세라믹 DWM 외곽선·전환 비활성화를 적용한다.
    pub fn apply_popover_chrome(hwnd: isize, dark: bool) {
        let h = hwnd as HWND;
        if h.is_null() {
            return;
        }
        set_dwm_bool(h, DWMWA_USE_IMMERSIVE_DARK_MODE, dark);
        set_dwm_i32(h, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND);
        set_dwm_u32(h, DWMWA_BORDER_COLOR, popover_border_color(dark));
        set_dwm_bool(h, DWMWA_TRANSITIONS_FORCEDISABLED, true);
    }

    /// 트레이 팝오버 테마 변경 시 DWM 다크 모드와 세라믹 테두리 색을 다시 맞춘다.
    pub fn sync_popover_chrome_theme(hwnd: isize, dark: bool) {
        let h = hwnd as HWND;
        if h.is_null() {
            return;
        }
        set_dwm_bool(h, DWMWA_USE_IMMERSIVE_DARK_MODE, dark);
        set_dwm_u32(h, DWMWA_BORDER_COLOR, popover_border_color(dark));
    }

    /// Class B 투명 캔버스 창(`ink-island`, `ink-pin-*`, `ink-overlay-*`, `ink-zoom-hud`, `ink-rec-frame`)에
    /// 네이티브 둥글기/외곽선을 제거한다. `DWMNCRP_DISABLED`는 `DwmEnableBlurBehindWindow`를 무효화하므로 절대 쓰지 않는다.
    pub fn apply_transparent_canvas(hwnd: isize, disable_transitions: bool) {
        let h = hwnd as HWND;
        if h.is_null() {
            return;
        }
        set_dwm_i32(h, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND);
        set_dwm_u32(h, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE);
        if disable_transitions {
            set_dwm_bool(h, DWMWA_TRANSITIONS_FORCEDISABLED, true);
        }
    }

    /// DWM 클로킹 전환: 숨겨진 네이티브 덮개 창을 보이기 직전 클로킹한 채 동기 페인트 후 해제해
    /// 이전 세션 잔상·미초기화 프레임이 1프레임도 노출되지 않게 한다.
    pub fn set_window_cloaked(hwnd: isize, cloaked: bool) {
        let h = hwnd as HWND;
        if h.is_null() {
            return;
        }
        set_dwm_bool(h, DWMWA_CLOAK, cloaked);
    }
}

#[cfg(windows)]
pub use win::{apply_native_chrome, apply_popover_chrome, apply_transparent_canvas, apply_update_chrome, apps_use_light_theme, frame_metrics, is_win11, resolve_dark, set_window_cloaked, sync_native_chrome_theme, sync_popover_chrome_theme};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn win11_빌드_번호_판정() {
        assert!(!is_win11_build(""));
        assert!(!is_win11_build("not-a-num"));
        assert!(!is_win11_build("19045"));
        assert!(!is_win11_build("21999"));
        assert!(is_win11_build("22000"));
        assert!(is_win11_build(" 26200 "));
    }

    #[test]
    fn 테마_결정은_사용자_선호와_os_설정을_따른다() {
        assert!(resolve_dark_with_os("dark", true));
        assert!(resolve_dark_with_os("dark", false));
        assert!(!resolve_dark_with_os("light", true));
        assert!(!resolve_dark_with_os("light", false));
        assert!(!resolve_dark_with_os("system", true));
        assert!(resolve_dark_with_os("system", false));
    }

    #[test]
    fn 팝오버_동적_wv_인셋_보정과_모니터_경계_안정성() {
        let gap = 6;
        // 1. V가 W보다 좌측 7px, 하단 7px 인셋을 가질 때 오른쪽 끝 트레이 위 정렬
        let work = PhysRect::new(0, 0, 1920, 1032);
        let tray = PhysRect::new(1860, 1032, 32, 48);
        let metrics = FrameMetrics {
            window: PhysRect::new(100, 100, 266, 448),
            visible: PhysRect::new(107, 100, 252, 441),
            client: PhysRect::new(100, 100, 252, 441),
        };
        let (wx, wy) = compute_popover_origin(tray, work, metrics, gap);
        let vis_x = wx + 7;
        let vis_y = wy;
        assert_eq!(vis_x + 252, work.right() - gap);
        assert_eq!(vis_y + 441, tray.y - gap);

        // 2. 상단 작업 표시줄(음수 좌표 보조 모니터, 200% DPI gap=12)
        let top_work = PhysRect::new(-1920, 60, 1920, 1020);
        let top_tray = PhysRect::new(-120, 0, 40, 60);
        let simple = FrameMetrics {
            window: PhysRect::new(0, 0, 504, 880),
            visible: PhysRect::new(0, 0, 504, 880),
            client: PhysRect::new(0, 0, 504, 880),
        };
        let (tx, ty) = compute_popover_origin(top_tray, top_work, simple, 12);
        assert_eq!(tx, (-120 + 20 - 252).clamp(-1920 + 12, 0 - 504 - 12));
        assert_eq!(ty, top_tray.bottom() + 12);

        // 3. 왼쪽 작업 표시줄
        let left_work = PhysRect::new(72, 0, 1848, 1080);
        let left_tray = PhysRect::new(0, 960, 72, 40);
        let (lx, ly) = compute_popover_origin(left_tray, left_work, simple, 6);
        assert_eq!(lx, 72 + 6);
        assert_eq!(ly, 960 - 880 - 6);

        // 4. 극소 작업 영역에서 clamp 패닉이 절대 발생하지 않음
        let tiny_work = PhysRect::new(100, 50, 200, 300);
        let tiny_tray = PhysRect::new(260, 350, 30, 40);
        let (nx, ny) = compute_popover_origin(tiny_tray, tiny_work, metrics, 12);
        assert_eq!(nx + 7, 100);
        assert_eq!(ny, 50);

        // 5. tight work (gap 뺀 폭보다 약간 크고 창 폭보다 큰 경우)
        let tight_work = PhysRect::new(0, 0, 260, 500);
        let tight_tray = PhysRect::new(220, 500, 32, 40);
        let (kx, ky) = compute_popover_origin(tight_tray, tight_work, simple, 6);
        // wide metrics 504 > 260 -> clamped safely to 0
        assert_eq!((kx, ky), (0, 0));
        let tight_252 = FrameMetrics {
            window: PhysRect::new(0, 0, 252, 400),
            visible: PhysRect::new(0, 0, 252, 400),
            client: PhysRect::new(0, 0, 252, 400),
        };
        let (kx2, ky2) = compute_popover_origin(tight_tray, tight_work, tight_252, 6);
        assert_eq!(kx2, 8);
        assert_eq!(ky2, 500 - 400 - 6);

        // 6. Win11 숨겨진 아이콘 오버플로우(^) 플라이아웃 안쪽 클릭 및 세라믹 DWM 색 검증
        assert_eq!(popover_border_color(false), POPOVER_BORDER_LIGHT);
        assert_eq!(popover_border_color(true), POPOVER_BORDER_DARK);
        let overflow_icon = PhysRect::new(1660, 920, 36, 36);
        let slim = FrameMetrics {
            window: PhysRect::new(0, 0, 236, 294),
            visible: PhysRect::new(0, 0, 236, 294),
            client: PhysRect::new(0, 0, 236, 294),
        };
        let (ox, oy) = compute_popover_origin(overflow_icon, work, slim, gap);
        assert_eq!(ox, 1660 + 18 - 118);
        assert_eq!(oy, 920 - 294 - gap);
    }

    #[test]
    fn 외곽_테두리_반경은_win11_및_dwm_상태를_따른다() {
        assert_eq!(target_corner_radius_px(false, false, true, DWMWCP_ROUND, true), 0);
        assert_eq!(target_corner_radius_px(true, true, true, DWMWCP_ROUND, true), 0);
        assert_eq!(target_corner_radius_px(false, true, false, DWMWCP_DEFAULT, true), 0);
        assert_eq!(target_corner_radius_px(false, true, true, DWMWCP_DONOTROUND, true), 0);
        assert_eq!(target_corner_radius_px(false, true, true, DWMWCP_ROUNDSMALL, false), 4);
        assert_eq!(target_corner_radius_px(false, true, true, DWMWCP_ROUND, false), 8);
        assert_eq!(target_corner_radius_px(false, true, true, DWMWCP_DEFAULT, true), 8);
        assert_eq!(target_corner_radius_px(false, true, true, DWMWCP_DEFAULT, false), 0);
    }

    #[test]
    fn 창_숨김_후_dwm_폴백_대기_판정() {
        assert!(!should_fallback_sleep_after_dwm(true, std::time::Duration::from_millis(8)));
        assert!(should_fallback_sleep_after_dwm(true, std::time::Duration::from_micros(50)));
        assert!(should_fallback_sleep_after_dwm(false, std::time::Duration::from_millis(8)));
    }

    #[test]
    fn 업데이트_창_테두리_색상이_테마별로_구분된다() {
        assert_eq!(update_border_color(false), 0x00DF_D6D2);
        assert_eq!(update_border_color(true), 0x0046_3934);
    }

    #[test]
    fn 일시_레지스트리_조회_실패는_캐시되지_않고_다음_시도에서_빌드_판정을_고정한다() {
        let cache = std::sync::atomic::AtomicU8::new(0);
        let mut calls = 0usize;
        assert!(!resolve_cached_win11(&cache, || {
            calls += 1;
            Err(())
        }));
        assert_eq!(calls, 1);
        assert!(resolve_cached_win11(&cache, || {
            calls += 1;
            Ok(true)
        }));
        assert_eq!(calls, 2);
        assert!(resolve_cached_win11(&cache, || {
            calls += 1;
            Ok(false)
        }));
        assert_eq!(calls, 2);
    }
}
