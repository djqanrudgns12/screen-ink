//! macOS 어댑터. 판정은 하지 않고 사실만 읽는다(창 제목은 읽지 않는다, 05 개인정보).
//! 좌표는 모두 [`coords`]를 거쳐 계약 좌표(가상 화면 물리 px, 왼쪽 위 원점)로 바꾼다.

#[macro_use]
pub(crate) mod ffi_guard;

pub mod coords;
pub mod share_policy;

#[cfg(target_os = "macos")]
pub mod ax;
#[cfg(target_os = "macos")]
pub mod capture;
#[cfg(target_os = "macos")]
pub mod clipboard;
#[cfg(target_os = "macos")]
pub mod cover;
#[cfg(target_os = "macos")]
pub mod cursor;
#[cfg(target_os = "macos")]
pub mod display;
#[cfg(target_os = "macos")]
pub mod events;
#[cfg(target_os = "macos")]
pub mod fonts;
#[cfg(target_os = "macos")]
pub mod freeze;
#[cfg(target_os = "macos")]
pub mod guard;
#[cfg(target_os = "macos")]
pub mod keyboard;
#[cfg(target_os = "macos")]
pub mod magnifier;
#[cfg(target_os = "macos")]
pub mod metal_magnifier;
#[cfg(target_os = "macos")]
pub mod permissions;
#[cfg(target_os = "macos")]
mod pixels;
#[cfg(target_os = "macos")]
pub mod recorder;
#[cfg(target_os = "macos")]
pub mod sound;
#[cfg(target_os = "macos")]
pub mod space_join;
#[cfg(target_os = "macos")]
pub mod window;
#[cfg(target_os = "macos")]
pub mod updater;
#[cfg(target_os = "macos")]
pub mod vsync;
#[cfg(target_os = "macos")]
pub mod wheel;
#[cfg(target_os = "macos")]
pub mod window_shot;
#[cfg(target_os = "macos")]
pub mod windows;

#[cfg(target_os = "macos")]
pub use mac::*;

#[cfg(target_os = "macos")]
mod mac {
    use crate::coords::Space;
    use crate::{capture, cursor, display, windows};
    use ink_app::ports::{PresentationProbe, PresentationState};
    use ink_app::{Frame, MonitorProbe, ScreenSource, SystemProbe, WindowCatalog};
    use ink_domain::geometry::{MonitorLayout, PhysPoint};
    use ink_domain::shortcuts::LiveBinding;
    use ink_domain::snapshot::RawWindow;
    use std::sync::Mutex;

    /// 마지막으로 읽은 배치. 세 포트(캡처·창 목록·모니터)와 오버레이 창 놓기가 모두 같은 변환을 쓴다.
    static SPACE: Mutex<Option<Space>> = Mutex::new(None);

    /// 메인 스레드가 아닌 일꾼 스레드에서 AppKit·AVFoundation을 되풀이해 부를 때 감싼다.
    /// 스레드가 끝나지 않으면 자동 해제 객체가 풀리지 않고 쌓이므로 한 번 돌 때마다 비운다.
    pub fn autoreleased<T>(f: impl FnOnce() -> T) -> T {
        objc2::rc::autoreleasepool(|_| f())
    }

    /// 지금 배치(아직 안 읽었으면 새로 읽음).
    pub fn space() -> Space {
        with_space(|s| s.clone())
    }

    /// 현재 배치를 `Space` 복제 없이 잠금 안에서 참조로 읽는다(B-11: 60~240 Hz 틱 0-할당).
    /// 비메인 스레드에서 캐시가 비어 있으면 작업 영역(`NSScreen.visibleFrame`)을 읽을 수 없으므로
    /// 전역 캐시를 채우지 않고 일시 조회만 수행한다.
    pub fn with_space<R>(f: impl FnOnce(&Space) -> R) -> R {
        with_space_in(&SPACE, objc2::MainThreadMarker::new().is_some(), display::space, f)
    }

    fn with_space_in<R>(
        slot: &Mutex<Option<Space>>,
        is_main: bool,
        build: impl FnOnce() -> Space,
        f: impl FnOnce(&Space) -> R,
    ) -> R {
        {
            let mut g = slot.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(s) = g.as_ref() {
                return f(s);
            }
            if is_main {
                let s = g.insert(build());
                return f(s);
            }
        }
        let tmp = build();
        f(&tmp)
    }

    /// 배치를 다시 읽는다(진입마다·디스플레이 변경). 바뀌었으면 캡처 내용 목록도 버린다.
    pub fn refresh_space() -> Space {
        let s = display::space();
        let mut g = SPACE.lock().unwrap_or_else(|e| e.into_inner());
        if g.as_ref() != Some(&s) {
            capture::invalidate();
            *g = Some(s.clone());
        }
        s
    }

    /// `ScreenSource` + `WindowCatalog` + `MonitorProbe` 한 몸.
    #[derive(Default)]
    pub struct MacScreen;

    impl ScreenSource for MacScreen {
        fn capture(&mut self, layout: &MonitorLayout) -> Result<Vec<Frame>, String> {
            capture::capture(layout, &space())
        }

        fn capture_region(&mut self, monitor: &ink_domain::geometry::Monitor, rect: ink_domain::geometry::PhysRect) -> Result<Vec<u8>, String> {
            autoreleased(|| capture::capture_region(monitor, rect, &space()))
        }

        fn cursor_sprite(&mut self) -> Option<ink_domain::image::CursorSprite> {
            cursor::sprite(&space())
        }

        fn clear_cached_frames(&mut self) {
            capture::clear_images();
        }

        fn prepare_window(&mut self, window: Option<u64>) {
            crate::window_shot::prepare(window);
        }

        fn capture_window(&mut self, window: u64, bounds: ink_domain::geometry::PhysRect) -> Result<ink_app::WindowShot, String> {
            crate::window_shot::shoot(window, bounds)
        }
    }

    impl WindowCatalog for MacScreen {
        fn windows(&self) -> Vec<RawWindow> {
            windows::top_windows(&space())
        }
    }

    impl MonitorProbe for MacScreen {
        fn layout(&self) -> MonitorLayout {
            let layout = refresh_space().layout();
            // 첫 진입이 내용 목록 받기(수십 ms)를 기다리지 않게
            capture::warm();
            layout
        }

        fn cursor(&self) -> PhysPoint {
            with_space(display::cursor)
        }

        fn set_cursor(&self, p: PhysPoint) {
            display::set_cursor(&space(), p)
        }

        fn prepare_scroll_target(&self) -> Result<(), String> {
            autoreleased(crate::wheel::prepare_scroll_target)
        }

        fn prepare_scroll_target_at(&self, expected_cursor: PhysPoint, slop: u32) -> Result<(), String> {
            autoreleased(|| crate::wheel::prepare_scroll_target_at(expected_cursor, slop))
        }

        fn scroll_down(&self) -> Result<bool, String> {
            autoreleased(crate::wheel::scroll_down)
        }

        fn scroll_down_at(&self, expected_cursor: PhysPoint, slop: u32) -> Result<bool, String> {
            autoreleased(|| crate::wheel::scroll_down_at(expected_cursor, slop))
        }

        fn scroll_step_px(&self, monitor: &ink_domain::geometry::Monitor) -> Option<u32> {
            crate::wheel::scroll_step_px(monitor)
        }

        fn alt_down(&self) -> bool {
            display::alt_down()
        }
    }

    /// `SystemProbe`: 실행 중인 앱(실행 파일 이름, 소문자). PowerToys 같은 다른 앱 설정 읽기는 맥에 없다.
    #[derive(Default)]
    pub struct MacProbe;

    /// macOS 발표/전체 화면 탐지기(`PopupGate` G2).
    #[derive(Clone, Copy, Debug, Default)]
    pub struct MacPresentationProbe;

    impl PresentationProbe for MacPresentationProbe {
        fn probe(&self) -> PresentationState {
            crate::windows::presentation_state()
        }
    }

    /// OS 부팅 이후 경과 시간(초, `sysctl kern.boottime`). 수면 시간을 포함한 wall-clock 경과 시간이며 실패 시 `None`.
    pub fn os_uptime_secs() -> Option<u64> {
        // SAFETY: `sysctl([CTL_KERN, KERN_BOOTTIME])`로 `libc::timeval` 하나를 읽는다.
        unsafe {
            let mut mib = [libc::CTL_KERN, libc::KERN_BOOTTIME];
            let mut boottime: libc::timeval = std::mem::zeroed();
            let mut size = std::mem::size_of::<libc::timeval>();
            if libc::sysctl(mib.as_mut_ptr(), 2, (&mut boottime as *mut libc::timeval).cast(), &mut size, std::ptr::null_mut(), 0) != 0 {
                return None;
            }
            let now = libc::time(std::ptr::null_mut());
            if now <= 0 || boottime.tv_sec <= 0 || now < boottime.tv_sec {
                return None;
            }
            Some((now - boottime.tv_sec) as u64)
        }
    }

    impl SystemProbe for MacProbe {
        fn running_apps(&self) -> Vec<String> {
            use objc2_app_kit::NSWorkspace;
            let ws = NSWorkspace::sharedWorkspace();
            let mut out: Vec<String> = ws
                .runningApplications()
                .iter()
                .filter_map(|a| a.executableURL().and_then(|u| u.lastPathComponent()).map(|s| s.to_string().to_lowercase()))
                .collect();
            out.sort();
            out.dedup();
            out
        }

        fn live_bindings(&self) -> Option<Vec<LiveBinding>> {
            Some(Vec::new())
        }

        fn secure_desktop(&self) -> bool {
            crate::events::screen_locked()
        }

        fn foreground_window(&self) -> Option<u64> {
            crate::windows::foreground_window(&space())
        }

        fn permissions(&self) -> Option<(bool, bool)> {
            Some((crate::permissions::screen(), crate::permissions::accessibility()))
        }

        fn keyboard_env(&self) -> ink_domain::shortcuts::KeyboardEnv {
            self.keyboard_env_with(&self.running_apps())
        }

        fn keyboard_env_with(&self, running_apps: &[String]) -> ink_domain::shortcuts::KeyboardEnv {
            crate::keyboard::probe(running_apps)
        }
    }

    /// 지역 시각(이름 규칙 {yyyy}…{ss}).
    pub fn local_time() -> ink_domain::naming::NameContext {
        // SAFETY: localtime_r은 출력 구조체에만 쓴다.
        let t = unsafe {
            let now = libc::time(std::ptr::null_mut());
            let mut tm: libc::tm = std::mem::zeroed();
            libc::localtime_r(&now, &mut tm);
            tm
        };
        ink_domain::naming::NameContext {
            year: (t.tm_year + 1900) as u16,
            month: (t.tm_mon + 1) as u8,
            day: t.tm_mday as u8,
            hour: t.tm_hour as u8,
            minute: t.tm_min as u8,
            second: t.tm_sec as u8,
            app: None,
            n: 0,
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn 이_맥의_모니터와_창() {
            let s = MacScreen;
            let l = s.layout();
            assert!(!l.monitors.is_empty());
            assert_eq!(l.monitors.iter().filter(|m| m.primary).count(), 1);
            for (i, a) in l.monitors.iter().enumerate() {
                for b in &l.monitors[i + 1..] {
                    assert!(a.bounds.intersect(&b.bounds).is_none(), "겹침 {a:?} {b:?}");
                }
                assert!(a.work.w > 0 && a.work.h > 0);
            }
            eprintln!("layout packed={} {:?}", space().packed, l.monitors.iter().map(|m| (m.id, m.bounds, m.scale)).collect::<Vec<_>>());
            let ws = s.windows();
            assert!(ws.iter().all(|w| !w.exe.contains('/')), "경로 없이 이름만");
            let c = s.cursor();
            assert!(l.nearest(c).is_some());
            let t = local_time();
            assert!(t.year >= 2025);
        }

        #[test]
        fn 비메인_스레드_space_조회는_빈_캐시를_오염시키지_않는다() {
            let prev = SPACE.lock().unwrap().take();
            std::thread::spawn(|| {
                let _ = space();
            })
            .join()
            .unwrap();
            let cached_after_worker = SPACE.lock().unwrap().clone();
            *SPACE.lock().unwrap() = prev;
            assert!(
                cached_after_worker.is_none(),
                "비메인 스레드의 space() 조회가 작업 영역 없는 결과를 전역 SPACE 캐시에 저장하면 안 된다"
            );
        }

        #[test]
        fn 비메인_스레드_space_조회는_메인이_채운_캐시를_그대로_읽는다() {
            use crate::coords::{RectF, ScreenInfo};
            let main_space = Space::new(&[ScreenInfo {
                display: 1,
                frame: RectF::new(0.0, 0.0, 1440.0, 900.0),
                visible: RectF::new(0.0, 25.0, 1440.0, 825.0),
                scale: 2.0,
                primary: true,
            }]);
            let slot: Mutex<Option<Space>> = Mutex::new(None);
            let mut build_calls = 0usize;
            let got_main = with_space_in(
                &slot,
                true,
                || {
                    build_calls += 1;
                    main_space.clone()
                },
                |s| s.clone(),
            );
            assert_eq!(build_calls, 1);
            assert_eq!(got_main, main_space);

            let got_worker = with_space_in(
                &slot,
                false,
                || panic!("메인이 채운 캐시가 있으면 비메인 스레드는 다시 생성하지 않아야 한다"),
                |s| s.clone(),
            );
            assert_eq!(got_worker, main_space);
        }
    }
}
