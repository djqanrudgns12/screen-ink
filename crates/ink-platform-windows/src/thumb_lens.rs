//! 화면 공유 호환 확대(시스템 확대기 경로)의 **창별 DWM 썸네일 합성** — 분수 배율을 부드럽게, 녹화·공유에도 그대로.
//!
//! 왜 이렇게 하나(2026-12-10 Windows 11 26H2 실기, 4K 200%):
//! - `WC_MAGNIFIER`는 최근접 이웃으로만 확대한다. 1.2·1.25·1.5배에서 1px 획 진하기가 위치마다 약 34% 흔들린다
//!   ("살짝 키우면 글자가 깨진다"). `MagSetLensUseBitmapSmoothing`은 호출이 성공해도 캡처 화면에 효과가 없다.
//! - 확대기 창을 DWM 썸네일 원본으로 등록하면 1~2프레임 뒤부터 확대기가 검게 그려진다(등록을 풀면 돌아옴).
//!   OS가 확대기 화면의 재가공을 막는 것으로 보이며 순서·클로킹·제외 목록을 바꿔도 같았다.
//! - 대신 **화면에 보이는 창마다** 썸네일을 등록해 호스트 창 안에 배율대로 겹쳐 그린다. DWM이 GPU로 합성하므로
//!   프레임마다 화소를 옮기지 않고, 호스트는 캡처 제외가 아니라서 녹화·화상회의에도 찍힌다. 자기 창(호스트·제외 목록·
//!   캡처 제외 창)은 등록하지 않으니 되먹임(무한 거울)이 없다. 권한(관리자·UIAccess·서명)도 필요 없다.
//! - **부드러운 확대는 '클라이언트 영역만' 썸네일(`fSourceClientAreaOnly = TRUE`)에서만 나온다**: 같은 창을 창 전체로
//!   등록하면 최근접(변동 33.7%), 클라이언트만이면 쌍선형(1.1~3.5%). 그래서 창마다 창 전체(제목 표시줄·테두리, 아래)와
//!   클라이언트만(내용, 위) 두 겹을 쓴다. 테두리 없는 창(메뉴·팝업·사용자 지정 틀)은 클라이언트 한 겹이다.
//! - 1배 합성은 원래 화면과 화소 단위로 같다(차이 0.4%: 창 그림자·시계·바탕화면 아이콘 강조). 메뉴·작업 표시줄·
//!   바탕화면도 함께 확대된다. 창 열거 0.1 ms(최상위 창 353개), 썸네일 속성 갱신 약 0.05 ms/겹.
//! - **DPI 비인식·시스템 인식 창**(DWM이 비트맵을 늘려 그리는 창)은 클라이언트 썸네일의 원본 좌표가 그 창의 논리 px라서
//!   `창 DPI ÷ 모니터 DPI`를 곱해야 제자리에 온다(곱하지 않으면 2배로 어긋남). 창 전체 겹은 물리 px 그대로다.
//! - 원본 사각형으로 보이는 부분만 잘라 대상 사각형이 늘 호스트 안에 오게 한다(밖으로 걸친 대상은 엉뚱하게 잘렸다).
//! - 아래 깔린 `WC_MAGNIFIER`는 남겨 둔다: 고정(Freeze) 때 그 순간을 한 번 그려 멈춘 화면을 만들고, 합성을 못 쓰는
//!   환경(등록 전부 실패, `SCREEN_INK_MAG_COMPOSITOR=0`)에서는 예전처럼 매 프레임 확대기로 그린다.

use ink_domain::geometry::PhysRect;
use ink_domain::zoom::ViewportF;

/// 썸네일 한 겹의 원본·대상 사각형(`[왼, 위, 오른, 아래]`). 원본은 그 겹 기준(창 전체 겹은 창 사각형, 클라이언트 겹은
/// 클라이언트 영역 왼쪽 위가 0), 대상은 호스트 창(= 모니터 왼쪽 위) 기준 물리 px.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub src: [i32; 4],
    pub dst: [i32; 4],
}

fn finite_or(v: f64, d: f64) -> f64 {
    if v.is_finite() {
        v
    } else {
        d
    }
}

/// 화면 물리 px 사각형 `layer`(`[x0, y0, x1, y1]`) 중 지금 뷰포트에 보이는 부분 → 썸네일 사각형. 안 보이면 `None`.
///
/// `f`는 원본 좌표 배율(DPI 가상화된 창의 클라이언트 겹이면 `창 DPI ÷ 모니터 DPI`, 아니면 1).
/// 보이는 부분은 정수 원본 화소 경계로 넓혀 잡고 대상은 반올림한다 — 위치 오차는 출력 반 화소 이하.
pub fn place(layer: [i32; 4], f: f64, view: ViewportF, monitor: PhysRect) -> Option<Place> {
    let s = finite_or(view.scale, 1.0);
    let s = if s > 0.0 { s } else { 1.0 };
    let f = finite_or(f, 1.0);
    let f = if f > 0.0 { f } else { 1.0 };
    let vx0 = monitor.x as f64 + finite_or(view.ox, 0.0);
    let vy0 = monitor.y as f64 + finite_or(view.oy, 0.0);
    let vx1 = vx0 + monitor.w.max(0) as f64 / s;
    let vy1 = vy0 + monitor.h.max(0) as f64 / s;
    let [x0, y0, x1, y1] = layer.map(f64::from);
    let ix0 = x0.max(vx0.floor());
    let iy0 = y0.max(vy0.floor());
    let ix1 = x1.min(vx1.ceil());
    let iy1 = y1.min(vy1.ceil());
    if ix1 <= ix0 || iy1 <= iy0 {
        return None;
    }
    let src = [(ix0 - x0) * f, (iy0 - y0) * f, (ix1 - x0) * f, (iy1 - y0) * f].map(|v| v.round() as i32);
    let dst = [(ix0 - vx0) * s, (iy0 - vy0) * s, (ix1 - vx0) * s, (iy1 - vy0) * s].map(|v| v.round() as i32);
    if src[2] <= src[0] || src[3] <= src[1] || dst[2] <= dst[0] || dst[3] <= dst[1] {
        return None;
    }
    Some(Place { src, dst })
}

/// 두 창 목록(아래→위)이 앞에서부터 몇 개 같은가. 그 뒤의 겹만 다시 등록한다(등록 순서 = 그리는 순서).
pub fn common_prefix(a: &[isize], b: &[isize]) -> usize {
    a.iter().zip(b).take_while(|(x, y)| x == y).count()
}

/// 클라이언트 영역이 창 전체와 같으면(테두리·제목 표시줄 없음) 창 전체 겹이 필요 없다.
pub fn needs_frame_layer(window: [i32; 4], client: [i32; 4]) -> bool {
    window != client
}

/// 합성 확대를 쓰는가. `SCREEN_INK_MAG_COMPOSITOR=0`이면 예전 시스템 확대기만 쓴다(실기 비교·긴급 우회용).
pub fn compositor_enabled() -> bool {
    use std::sync::OnceLock;
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var("SCREEN_INK_MAG_COMPOSITOR").map_or(true, |v| v.trim() != "0"))
}

#[cfg(windows)]
pub(crate) use win::ThumbCompositor;

#[cfg(windows)]
mod win {
    use super::{common_prefix, needs_frame_layer, place, Place};
    use ink_domain::geometry::PhysRect;
    use ink_domain::zoom::ViewportF;
    use std::ffi::c_void;
    use std::time::Instant;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
    use windows_sys::Win32::Graphics::Dwm::{
        DwmGetWindowAttribute, DwmRegisterThumbnail, DwmUnregisterThumbnail, DwmUpdateThumbnailProperties, DWMWA_CLOAKED,
        DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION, DWM_TNP_RECTSOURCE, DWM_TNP_SOURCECLIENTAREAONLY, DWM_TNP_VISIBLE,
    };
    use windows_sys::Win32::Graphics::Gdi::{ClientToScreen, MonitorFromRect, MONITOR_DEFAULTTONEAREST};
    use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, GetDpiForWindow, MDT_EFFECTIVE_DPI};
    use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetClientRect, GetWindowDisplayAffinity, GetWindowRect, IsIconic, IsWindowVisible};

    /// 겹 하나: 썸네일 번호와 마지막으로 넣은 값(같으면 DWM 호출을 건너뛴다).
    struct Layer {
        thumb: isize,
        client: bool,
        last: Option<Option<Place>>,
    }

    struct Win {
        hwnd: isize,
        layers: Vec<Layer>,
    }

    /// 호스트 창(대상) 하나에 화면의 창들을 썸네일로 겹쳐 그린다. 돋보기 스레드에서만 쓴다(창을 만든 스레드).
    pub(crate) struct ThumbCompositor {
        dst: HWND,
        monitor: PhysRect,
        monitor_dpi: u32,
        exclude: Vec<isize>,
        wins: Vec<Win>,
        view: Option<ViewportF>,
        failed: usize,
    }

    struct Enum<'a> {
        dst: isize,
        exclude: &'a [isize],
        monitor: RECT,
        out: Vec<isize>,
    }

    fn intersects(a: &RECT, b: &RECT) -> bool {
        a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
    }

    unsafe extern "system" fn visit(h: HWND, data: LPARAM) -> i32 {
        // SAFETY: `visible_windows`가 열거하는 동안 스택의 `Enum`을 살려 둔다.
        let e = unsafe { &mut *(data as *mut Enum) };
        let hi = h as isize;
        if hi == e.dst || e.exclude.contains(&hi) {
            return 1;
        }
        // SAFETY: 다른 프로세스 창에도 쓸 수 있는 읽기 전용 질의(메시지를 보내지 않아 멈춘 창에 막히지 않는다).
        unsafe {
            if IsWindowVisible(h) == 0 || IsIconic(h) != 0 {
                return 1;
            }
            let mut cloaked: u32 = 0;
            if DwmGetWindowAttribute(h, DWMWA_CLOAKED as u32, (&mut cloaked as *mut u32).cast::<c_void>(), 4) == 0 && cloaked != 0 {
                return 1;
            }
            // 캡처 제외·모니터 전용 창은 녹화에 안 찍히는 창이다 — 확대 화면에도 넣지 않는다(자사 HUD·섬 포함).
            let mut aff: u32 = 0;
            if GetWindowDisplayAffinity(h, &mut aff) != 0 && aff != 0 {
                return 1;
            }
            let mut r: RECT = std::mem::zeroed();
            if GetWindowRect(h, &mut r) == 0 || r.right <= r.left || r.bottom <= r.top || !intersects(&r, &e.monitor) {
                return 1;
            }
        }
        e.out.push(hi);
        1
    }

    impl ThumbCompositor {
        /// 그 모니터에 보이는 창을 모두 등록하고 지금 뷰포트로 놓는다. 하나도 등록하지 못하면 `None`(확대기로 그린다).
        pub(crate) fn begin(dst: HWND, monitor: PhysRect, exclude: &[isize], view: ViewportF) -> Option<Self> {
            let t0 = Instant::now();
            let mut c = ThumbCompositor { dst, monitor, monitor_dpi: monitor_dpi(monitor), exclude: exclude.to_vec(), wins: Vec::new(), view: None, failed: 0 };
            c.sync();
            if c.layer_count() == 0 {
                log::warn!("magnifier compositor: no window thumbnail registered ({} failed) — using magnifier", c.failed);
                return None;
            }
            c.place_all(view);
            log::info!(
                "magnifier compositor: {} windows / {} layers in {:.1} ms (failed {}, monitor dpi {})",
                c.wins.len(),
                c.layer_count(),
                t0.elapsed().as_secs_f64() * 1000.0,
                c.failed,
                c.monitor_dpi
            );
            Some(c)
        }

        pub(crate) fn layer_count(&self) -> usize {
            self.wins.iter().map(|w| w.layers.len()).sum()
        }

        pub(crate) fn last_view(&self) -> Option<ViewportF> {
            self.view
        }

        /// 한 프레임: 창 목록 변화를 반영하고(바뀐 자리부터 다시 등록) 바뀐 겹만 옮긴다. `false` = 그릴 겹이 하나도 없음.
        pub(crate) fn frame(&mut self, view: ViewportF) -> bool {
            self.sync();
            if self.layer_count() == 0 {
                return false;
            }
            self.place_all(view);
            true
        }

        /// 고정 화면으로 넘길 때: 썸네일을 모두 숨긴다(아래 확대기가 멈춘 그림을 보인다).
        pub(crate) fn hide_all(&mut self) {
            for w in &mut self.wins {
                for l in &mut w.layers {
                    set_props(l.thumb, None, l.client);
                    l.last = Some(None);
                }
            }
        }

        fn visible_windows(&self) -> Vec<isize> {
            let mut e = Enum {
                dst: self.dst as isize,
                exclude: &self.exclude,
                monitor: RECT { left: self.monitor.x, top: self.monitor.y, right: self.monitor.right(), bottom: self.monitor.bottom() },
                out: Vec::with_capacity(64),
            };
            // SAFETY: 열거는 동기 호출 — 콜백이 끝날 때까지 `e`가 살아 있다.
            unsafe { EnumWindows(Some(visit), (&mut e as *mut Enum) as LPARAM) };
            // EnumWindows는 위→아래 순서. 등록(그리기)은 아래부터.
            e.out.reverse();
            e.out
        }

        fn sync(&mut self) {
            let now = self.visible_windows();
            let old: Vec<isize> = self.wins.iter().map(|w| w.hwnd).collect();
            let k = common_prefix(&old, &now);
            if k == old.len() && k == now.len() {
                return;
            }
            for w in self.wins.drain(k..) {
                unregister(w);
            }
            for &h in &now[k..] {
                let mut layers = Vec::with_capacity(2);
                let (wr, cr) = (window_rect(h as HWND), client_rect(h as HWND));
                let frame = match (wr, cr) {
                    (Some(w), Some(c)) => needs_frame_layer(w, c),
                    _ => true,
                };
                for client in [false, true] {
                    if !client && !frame {
                        continue;
                    }
                    let mut thumb: isize = 0;
                    // SAFETY: 대상은 이 스레드의 호스트 창, 원본은 방금 열거한 최상위 창. 실패하면 그 겹만 건너뛴다.
                    if unsafe { DwmRegisterThumbnail(self.dst, h as HWND, &mut thumb) } != 0 || thumb == 0 {
                        self.failed += 1;
                        continue;
                    }
                    layers.push(Layer { thumb, client, last: None });
                }
                if !layers.is_empty() {
                    self.wins.push(Win { hwnd: h, layers });
                }
            }
            // 새 겹은 아직 놓이지 않았다 — 다음 `place_all`이 모두 놓는다
            self.view = None;
        }

        fn place_all(&mut self, view: ViewportF) {
            for w in &mut self.wins {
                let hwnd = w.hwnd as HWND;
                let wr = window_rect(hwnd);
                let cr = client_rect(hwnd);
                // SAFETY: 읽기 전용 질의. 창이 사라졌으면 0.
                let wdpi = unsafe { GetDpiForWindow(hwnd) };
                let f = if wdpi > 0 && self.monitor_dpi > 0 && wdpi != self.monitor_dpi { wdpi as f64 / self.monitor_dpi as f64 } else { 1.0 };
                for l in &mut w.layers {
                    let p = if l.client { cr.and_then(|r| place(r, f, view, self.monitor)) } else { wr.and_then(|r| place(r, 1.0, view, self.monitor)) };
                    if l.last == Some(p) {
                        continue;
                    }
                    set_props(l.thumb, p, l.client);
                    l.last = Some(p);
                }
            }
            self.view = Some(view);
        }
    }

    impl Drop for ThumbCompositor {
        fn drop(&mut self) {
            for w in self.wins.drain(..) {
                unregister(w);
            }
        }
    }

    fn unregister(w: Win) {
        for l in w.layers {
            // SAFETY: 이 합성기가 등록한 번호. 원본 창이 이미 사라졌어도 해제는 안전하다.
            unsafe { DwmUnregisterThumbnail(l.thumb) };
        }
    }

    fn set_props(thumb: isize, p: Option<Place>, client: bool) {
        let mut props: DWM_THUMBNAIL_PROPERTIES = unsafe { std::mem::zeroed() };
        match p {
            None => {
                props.dwFlags = DWM_TNP_VISIBLE;
                props.fVisible = 0;
            }
            Some(p) => {
                props.dwFlags = DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY | DWM_TNP_VISIBLE | DWM_TNP_SOURCECLIENTAREAONLY;
                props.rcDestination = RECT { left: p.dst[0], top: p.dst[1], right: p.dst[2], bottom: p.dst[3] };
                props.rcSource = RECT { left: p.src[0], top: p.src[1], right: p.src[2], bottom: p.src[3] };
                props.opacity = 255;
                props.fVisible = 1;
                props.fSourceClientAreaOnly = i32::from(client);
            }
        }
        // SAFETY: 지역 구조체(1바이트 정렬은 windows-sys가 맞춘다). 원본 창이 사라졌으면 오류만 돌아온다.
        unsafe { DwmUpdateThumbnailProperties(thumb, &props) };
    }

    fn window_rect(h: HWND) -> Option<[i32; 4]> {
        // SAFETY: 지역 RECT, 읽기 전용 질의.
        unsafe {
            let mut r: RECT = std::mem::zeroed();
            (GetWindowRect(h, &mut r) != 0 && r.right > r.left && r.bottom > r.top).then_some([r.left, r.top, r.right, r.bottom])
        }
    }

    fn client_rect(h: HWND) -> Option<[i32; 4]> {
        // SAFETY: 지역 RECT·POINT, 읽기 전용 질의(이 스레드는 모니터별 DPI 인식이라 물리 px로 돌아온다).
        unsafe {
            let mut r: RECT = std::mem::zeroed();
            if GetClientRect(h, &mut r) == 0 || r.right <= 0 || r.bottom <= 0 {
                return None;
            }
            let mut o = POINT { x: 0, y: 0 };
            if ClientToScreen(h, &mut o) == 0 {
                return None;
            }
            Some([o.x, o.y, o.x + r.right, o.y + r.bottom])
        }
    }

    fn monitor_dpi(m: PhysRect) -> u32 {
        // SAFETY: 지역 RECT로 모니터를 찾고 DPI만 읽는다.
        unsafe {
            let r = RECT { left: m.x, top: m.y, right: m.right(), bottom: m.bottom() };
            let mon = MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST);
            let (mut dx, mut dy) = (0u32, 0u32);
            if !mon.is_null() && GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) == 0 {
                dx
            } else {
                0
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mon(x: i32, y: i32, w: i32, h: i32) -> PhysRect {
        PhysRect { x, y, w, h }
    }

    fn vp(ox: f64, oy: f64, scale: f64) -> ViewportF {
        ViewportF { ox, oy, scale }
    }

    #[test]
    fn 일배_뷰포트면_원본과_대상이_화면_그대로다() {
        let p = place([100, 100, 500, 400], 1.0, vp(0.0, 0.0, 1.0), mon(0, 0, 1920, 1080)).unwrap();
        assert_eq!(p.src, [0, 0, 400, 300]);
        assert_eq!(p.dst, [100, 100, 500, 400]);
    }

    #[test]
    fn 뷰포트_밖의_창은_그리지_않는다() {
        assert_eq!(place([2000, 0, 2400, 300], 1.0, vp(0.0, 0.0, 1.0), mon(0, 0, 1920, 1080)), None);
        // 1.2배 원점 (100,100)이면 오른쪽 끝은 100 + 1920/1.2 = 1700
        assert_eq!(place([1700, 200, 1900, 400], 1.0, vp(100.0, 100.0, 1.2), mon(0, 0, 1920, 1080)), None);
    }

    #[test]
    fn 화면_밖으로_걸친_창은_원본을_잘라_대상이_호스트_안에_온다() {
        let p = place([-50, 10, 100, 60], 1.0, vp(0.0, 0.0, 1.0), mon(0, 0, 1920, 1080)).unwrap();
        assert_eq!(p.src, [50, 0, 150, 50]);
        assert_eq!(p.dst, [0, 10, 100, 60]);
    }

    #[test]
    fn 바탕화면_전체를_분수_배율로_놓으면_보이는_부분만_모니터를_채운다() {
        let p = place([0, 0, 3840, 2160], 1.0, vp(100.0, 100.0, 1.2), mon(0, 0, 3840, 2160)).unwrap();
        assert_eq!(p.src, [100, 100, 3300, 1900]);
        assert_eq!(p.dst, [0, 0, 3840, 2160]);
    }

    #[test]
    fn 왼쪽_보조_모니터도_모니터_기준_원점으로_놓는다() {
        let p = place([-1920, 0, 0, 1080], 1.0, vp(10.0, 0.0, 2.0), mon(-1920, 0, 1920, 1080)).unwrap();
        assert_eq!(p.src, [10, 0, 970, 540]);
        assert_eq!(p.dst, [0, 0, 1920, 1080]);
    }

    #[test]
    fn dpi_가상화된_창은_원본_좌표를_논리_px로_바꾼다() {
        // 200% 모니터의 DPI 비인식 창(창 DPI 96 / 모니터 192): 원본은 절반 좌표
        let p = place([1000, 1000, 2200, 1600], 0.5, vp(0.0, 0.0, 1.0), mon(0, 0, 3840, 2160)).unwrap();
        assert_eq!(p.src, [0, 0, 600, 300]);
        assert_eq!(p.dst, [1000, 1000, 2200, 1600]);
    }

    #[test]
    fn 실수_원점에서_위치_오차는_출력_반_화소_이하다() {
        let m = mon(0, 0, 3840, 2160);
        for i in 0..200 {
            let ox = 37.0 + i as f64 * 0.137;
            let oy = 11.0 + i as f64 * 0.071;
            let s = 1.05 + (i % 23) as f64 * 0.11;
            let layer = [500, 400, 1700, 1300];
            let p = place(layer, 1.0, vp(ox, oy, s), m).unwrap();
            // 원본 화소 src.L의 이상적 대상 위치와 실제 대상의 차
            let ideal_l = (layer[0] as f64 + p.src[0] as f64 - ox) * s;
            let ideal_t = (layer[1] as f64 + p.src[1] as f64 - oy) * s;
            assert!((ideal_l - p.dst[0] as f64).abs() <= 0.5 + 1e-9, "x 오차 {ideal_l} vs {}", p.dst[0]);
            assert!((ideal_t - p.dst[1] as f64).abs() <= 0.5 + 1e-9, "y 오차 {ideal_t} vs {}", p.dst[1]);
            // 원본과 대상 크기 비가 배율과 맞는다(반올림 1화소 안)
            let sw = (p.src[2] - p.src[0]) as f64 * s;
            assert!((sw - (p.dst[2] - p.dst[0]) as f64).abs() <= 1.0 + 1e-9);
        }
    }

    #[test]
    fn 잘못된_값에도_멈추지_않는다() {
        assert!(place([0, 0, 100, 100], f64::NAN, vp(f64::NAN, f64::INFINITY, f64::NAN), mon(0, 0, 1920, 1080)).is_some());
        assert_eq!(place([0, 0, 100, 100], 1.0, vp(0.0, 0.0, 1.0), mon(0, 0, 0, 0)), None);
        assert_eq!(place([10, 10, 10, 50], 1.0, vp(0.0, 0.0, 1.0), mon(0, 0, 1920, 1080)), None);
    }

    #[test]
    fn 창_순서는_앞에서부터_같은_만큼만_남긴다() {
        assert_eq!(common_prefix(&[1, 2, 3], &[1, 2, 3]), 3);
        assert_eq!(common_prefix(&[1, 2, 3], &[1, 3, 2]), 1);
        assert_eq!(common_prefix(&[], &[1]), 0);
        assert_eq!(common_prefix(&[1, 2], &[1, 2, 5]), 2);
    }

    #[test]
    fn 테두리_없는_창은_클라이언트_한_겹이다() {
        assert!(!needs_frame_layer([0, 0, 100, 100], [0, 0, 100, 100]));
        assert!(needs_frame_layer([0, 0, 100, 100], [8, 31, 92, 92]));
    }
}
