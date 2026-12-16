//! 실시간 확대 HUD(5.5, R-ZOOM-4·6)와 돋보기 묶음.
//!
//! - 창 `ink-zoom-hud`: 클릭이 통과하는 투명 창(커서 주황 후광 44 px + 오른쪽 아래 위치 지도, 04 S13).
//!   미리 만들어 숨겨 두고 확대할 때 그 모니터에 맞춰 보인다. 캡처·녹화에서 빠지고(WDA_EXCLUDEFROMCAPTURE)
//!   돋보기 원본에서도 빠진다(필터 목록 — 확대 화면 안에 HUD·섬이 2중으로 찍히지 않게).
//! - 서비스에는 `Magnifier` 하나로 보인다: 시작 = 제외 목록 → 돋보기 → HUD를 그 위로 → 60 Hz 틱, 끝 = 반대 순서.
//! - 틱은 메인 스레드에서 서비스를 부른다(서비스는 메인 스레드에서만 만진다). 지난 틱이 아직이면 건너뛴다.
//!   멈출 때 틱 스레드를 기다리지 않는다 — 서비스 잠금을 쥔 채 기다리면 교착한다(세대 번호로 스스로 끝남).
//! - 맥(M13)은 `MacMagnifier`(SCStream → CALayer)에 같은 HUD·틱을 붙인다. 그 밖은 확대가 없다(`NoMagnifier`, HUD 창도 만들지 않음).

use ink_app::LiveZoomState;
use std::borrow::Cow;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Runtime};

pub const LABEL: &str = "ink-zoom-hud";
pub const EVT_ZOOM: &str = "screen-ink://zoom";

struct SentHudKey {
    session: u64,
    monitor_id: u32,
    scale_label: String,
    monitor_label: String,
    cursor_style: String,
    show_minimap: bool,
    locked: bool,
    cursor_q: Option<(i32, i32)>,
    vp_q: Option<(i32, i32, i32, i32)>,
    emitted_exact: Option<(u64, u64)>,
    stop_delivered: bool,
}

#[derive(Default)]
struct ZoomHudDeduper {
    last_sent: Option<SentHudKey>,
    last_seen_exact: Option<Option<(u64, u64)>>,
    last_seen_sample_t: f64,
}

#[inline]
fn quantize_cursor_quarter_px(st: &LiveZoomState) -> Option<(i32, i32)> {
    st.cursor_css
        .map(|p| ((p.x * 4.0).round() as i32, (p.y * 4.0).round() as i32))
}

#[inline]
fn quantize_minimap_half_px(st: &LiveZoomState) -> Option<(i32, i32, i32, i32)> {
    st.show_minimap.then(|| {
        (
            (st.viewport.x * 224.0).round() as i32,
            (st.viewport.y * 140.0).round() as i32,
            (st.viewport.w * 224.0).round() as i32,
            (st.viewport.h * 140.0).round() as i32,
        )
    })
}

impl ZoomHudDeduper {
    fn reset(&mut self) {
        self.last_sent = None;
        self.last_seen_exact = None;
        self.last_seen_sample_t = 0.0;
    }

    fn accept<'a>(&mut self, st: &'a LiveZoomState) -> Option<Cow<'a, LiveZoomState>> {
        let cur_exact = st.cursor_css.map(|p| (p.x.to_bits(), p.y.to_bits()));
        let is_stop_sample = cur_exact.is_some()
            && self.last_seen_exact == Some(cur_exact)
            && st.sample_t > self.last_seen_sample_t;
        self.last_seen_exact = Some(cur_exact);
        self.last_seen_sample_t = st.sample_t;

        let cursor_q = quantize_cursor_quarter_px(st);
        let vp_q = quantize_minimap_half_px(st);

        if let Some(prev) = self.last_sent.as_mut() {
            let same_structure = prev.session == st.session
                && prev.monitor_id == st.monitor_id
                && prev.scale_label == st.scale_label
                && prev.monitor_label == st.monitor_label
                && prev.cursor_style == st.cursor_style
                && prev.show_minimap == st.show_minimap
                && prev.locked == st.locked;

            if same_structure && cursor_q == prev.cursor_q && vp_q == prev.vp_q {
                if is_stop_sample && !prev.stop_delivered {
                    prev.stop_delivered = true;
                    if prev.emitted_exact == cur_exact {
                        return Some(Cow::Borrowed(st));
                    }
                    prev.emitted_exact = cur_exact;
                    let mut settled = st.clone();
                    settled.sample_t = 0.0;
                    return Some(Cow::Owned(settled));
                }
                return None;
            }

            prev.session = st.session;
            prev.monitor_id = st.monitor_id;
            prev.scale_label.clone_from(&st.scale_label);
            prev.monitor_label.clone_from(&st.monitor_label);
            prev.cursor_style.clone_from(&st.cursor_style);
            prev.show_minimap = st.show_minimap;
            prev.locked = st.locked;
            prev.cursor_q = cursor_q;
            prev.vp_q = vp_q;
            prev.emitted_exact = cur_exact;
            prev.stop_delivered = false;
            return Some(Cow::Borrowed(st));
        }

        self.last_sent = Some(SentHudKey {
            session: st.session,
            monitor_id: st.monitor_id,
            scale_label: st.scale_label.clone(),
            monitor_label: st.monitor_label.clone(),
            cursor_style: st.cursor_style.clone(),
            show_minimap: st.show_minimap,
            locked: st.locked,
            cursor_q,
            vp_q,
            emitted_exact: cur_exact,
            stop_delivered: false,
        });
        Some(Cow::Borrowed(st))
    }
}

static HUD_DEDUPER: Mutex<ZoomHudDeduper> = Mutex::new(ZoomHudDeduper {
    last_sent: None,
    last_seen_exact: None,
    last_seen_sample_t: 0.0,
});

/// HUD 상태를 HUD 창에만(120~240 Hz 환경에서 서브픽셀 미동은 걸러 직렬화·IPC 비용을 절감한다). `None` = 확대 끝.
pub fn emit<R: Runtime>(app: &AppHandle<R>, state: Option<&LiveZoomState>) {
    match state {
        Some(st) => {
            let accepted = {
                let mut guard = HUD_DEDUPER.lock().unwrap_or_else(|e| e.into_inner());
                guard.accept(st)
            };
            let Some(out) = accepted else { return };
            #[cfg(feature = "perf-trace")]
            {
                let payload = crate::perf::zoom::wrap_and_record(out.as_ref());
                perf_emit!(EVT_ZOOM, LABEL, json: &payload);
                let _ = app.emit_to(LABEL, EVT_ZOOM, &payload);
            }
            #[cfg(not(feature = "perf-trace"))]
            {
                let _ = app.emit_to(LABEL, EVT_ZOOM, Some(out.as_ref()));
            }
        }
        None => {
            HUD_DEDUPER.lock().unwrap_or_else(|e| e.into_inner()).reset();
            #[cfg(feature = "perf-trace")]
            {
                crate::perf::zoom::record_end();
                perf_emit!(EVT_ZOOM, LABEL, 4usize);
            }
            let _ = app.emit_to(LABEL, EVT_ZOOM, Option::<&LiveZoomState>::None);
        }
    }
}

/// HUD 창을 미리 만든다(이벤트 루프 대기열에서 — 플러그인 초기화·명령 안에서 창을 만들면 교착).
pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    #[cfg(windows)]
    {
        let w = crate::app_window(app, LABEL, tauri::WebviewUrl::App("index.html?view=zoom-hud".into()))
            .title(crate::tr(app, "plugin.window.zoomHud"))
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .resizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .focusable(false)
            .focused(false)
            .visible(false)
            .build()?;
        // 클릭·휠은 아래 앱으로(실시간 확대 중에도 원본 앱을 그대로 쓴다)
        let _ = w.set_ignore_cursor_events(true);
        crate::chrome::apply_class_b(&w, true);
        // 웹뷰 표시 상태를 한 번 켜 두고 창만 숨긴다(오버레이와 같은 방식 — 보일 때 렌더러가 이미 돌고 있게).
        // 내용이 투명하고 클릭이 통과하므로 이 순간에도 화면에는 아무것도 보이지 않는다.
        let _ = w.show();
        if let Ok(h) = w.hwnd() {
            ink_platform_windows::events::set_window_shown(h.0 as isize, false);
        }
        crate::exclude_from_capture(app, LABEL);
    }
    // 맥: 같은 HUD 창 + 오버레이 층(돋보기 패널 바로 위)·모든 Space. 한 번 보였다 숨겨 웹뷰가 미리 돌게
    #[cfg(target_os = "macos")]
    {
        let w = tauri::WebviewWindowBuilder::new(app, LABEL, tauri::WebviewUrl::App("index.html?view=zoom-hud".into()))
            .background_throttling(tauri::utils::config::BackgroundThrottlingPolicy::Disabled)
            .title(crate::tr(app, "plugin.window.zoomHud"))
            .decorations(false)
            .transparent(true)
            .shadow(false)
            .resizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .focusable(false)
            .focused(false)
            .visible(false)
            .tabbing_identifier(ink_platform_macos::window::PANEL_NOKEY_TAG)
            .build()?;
        let _ = w.set_ignore_cursor_events(true);
        crate::chrome::apply_class_b(&w, true);
        if let Ok(ns) = w.ns_window() {
            ink_platform_macos::window::configure(ns, ink_platform_macos::window::Role::ZoomHud);
        }
        crate::exclude_from_capture(app, LABEL);
        let _ = w.show();
        let _ = w.hide();
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let _ = app;
    Ok(())
}

/// 서비스에 꽂을 돋보기(`InkService::set_magnifier`).
pub fn magnifier<R: Runtime>(app: &AppHandle<R>) -> Box<dyn ink_app::Magnifier> {
    #[cfg(windows)]
    {
        Box::new(win::HudMagnifier::new(app))
    }
    #[cfg(target_os = "macos")]
    {
        Box::new(mac::HudMagnifier::new(app))
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = app;
        Box::new(ink_app::NoMagnifier)
    }
}

#[cfg(windows)]
mod win {
    use super::LABEL;
    use crate::{Ink, ISLAND, POPOVER};
    use ink_app::{Frame, Magnifier, MagnifierFrame, PauseOutcome, ZoomInput};
    use ink_domain::geometry::PhysRect;
    use ink_platform_windows::events::set_window_shown;
    use ink_platform_windows::magnifier::ZoomHookEvent;
    use ink_platform_windows::wgc_magnifier::WinZoomMagnifier;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::Arc;
    use std::time::{Duration, Instant};
    use tauri::{AppHandle, Manager, Runtime};

    /// 서비스 틱 간격(≈60 Hz). 돋보기 다시 그리기는 돋보기 스레드가 따로 한다.
    const TICK: Duration = Duration::from_millis(16);

    pub struct HudMagnifier<R: Runtime> {
        app: AppHandle<R>,
        inner: WinZoomMagnifier,
        /// 틱 세대 — 바뀌면 이전 틱 스레드는 스스로 끝난다
        gen: Arc<AtomicU64>,
        last_monitor: Option<PhysRect>,
        hud_monitor: Option<PhysRect>,
        last_probe: Option<Instant>,
        last_session: Option<u64>,
    }

    impl<R: Runtime> HudMagnifier<R> {
        pub fn new(app: &AppHandle<R>) -> Self {
            let h = app.clone();
            // 훅 스레드: 잠금 없이 메인 스레드 대기열로만 넘긴다(돋보기를 멈출 때 그 스레드를 기다리므로)
            let inner = WinZoomMagnifier::new(move |ev| {
                let input = match ev {
                    ZoomHookEvent::Wheel { dy, session, cursor } => ZoomInput::Wheel {
                        dy,
                        session: Some(session),
                        cursor: Some(cursor),
                    },
                    ZoomHookEvent::Lock { session, cursor } => ZoomInput::Lock {
                        session: Some(session),
                        cursor: Some(cursor),
                    },
                    ZoomHookEvent::Unlock { session, cursor } => ZoomInput::Unlock {
                        session: Some(session),
                        cursor: Some(cursor),
                    },
                    ZoomHookEvent::TransitionTimedOut { session } => ZoomInput::TransitionTimedOut {
                        session: Some(session),
                    },
                };
                let h2 = h.clone();
                let _ = h.run_on_main_thread(move || {
                    if let Some(ink) = h2.try_state::<Ink>() {
                        ink.lock().zoom_input(input);
                    }
                });
            });
            HudMagnifier {
                app: app.clone(),
                inner,
                gen: Arc::new(AtomicU64::new(0)),
                last_monitor: None,
                hud_monitor: None,
                last_probe: None,
                last_session: None,
            }
        }

        fn hwnd(&self, label: &str) -> Option<isize> {
            self.app.get_webview_window(label).and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize)
        }

        /// `WC_MAGNIFIER`가 `WDA_EXCLUDEFROMCAPTURE`를 우회 확대하지 않도록 자사 캡처 제외 창과 HUD를 모두 제외 목록에 넣는다.
        fn magnifier_excludes(&self) -> Vec<isize> {
            let mut out = Vec::new();
            for label in [LABEL, ISLAND, crate::CAPTURE_TOAST, POPOVER] {
                if let Some(h) = self.hwnd(label) {
                    if h != 0 && !out.contains(&h) {
                        out.push(h);
                    }
                }
            }
            for h in ink_platform_windows::events::own_capture_excluded_hwnds() {
                if h != 0 && !out.contains(&h) {
                    out.push(h);
                }
            }
            out
        }

        fn sync_hud_affinity(&self, allow_capture: bool) {
            if crate::qa_capturable() {
                return;
            }
            if let Some(h) = self.hwnd(LABEL) {
                ink_platform_windows::events::exclude_from_capture(h, !allow_capture);
            }
        }

        fn spawn_ticks(&self) {
            let gen = self.gen.fetch_add(1, Ordering::SeqCst) + 1;
            let (g, app, monitor) = (self.gen.clone(), self.app.clone(), self.last_monitor);
            let pending = Arc::new(AtomicBool::new(false));
            let spawned = std::thread::Builder::new().name("ink-zoom-tick".into()).spawn(move || {
                // 주사 주기 조회는 잠금 밖 틱 스레드에서 캐시로 읽어 진입 경로 정지를 막는다.
                let timing = monitor.map(ink_platform_windows::wgc_magnifier::cached_refresh_period);
                let (tick, refresh_source) = match timing {
                    Some(t) => (t.period, Some(t.source)),
                    None => (TICK, None),
                };
                let first_lead = (tick / 3).max(Duration::from_millis(2));
                let mut next = Instant::now() + first_lead;
                let mut gaps_us = [0u32; 512];
                let mut gap_len = 0usize;
                let mut gap_idx = 0usize;
                let mut total_ticks = 0u64;
                let mut over_1_5x = 0u64;
                let mut skipped_pending = 0u64;
                let mut max_us = 0u32;
                let mut prev_wake: Option<Instant> = None;
                let tick_us = tick.as_micros();
                loop {
                    let now = Instant::now();
                    if next > now {
                        std::thread::sleep(next - now);
                    } else {
                        next = now;
                    }
                    let woken = Instant::now();
                    if let Some(prev) = prev_wake {
                        let us = woken.saturating_duration_since(prev).as_micros().min(u128::from(u32::MAX)) as u32;
                        gaps_us[gap_idx] = us;
                        gap_idx = (gap_idx + 1) % gaps_us.len();
                        gap_len = (gap_len + 1).min(gaps_us.len());
                        total_ticks += 1;
                        if us > max_us {
                            max_us = us;
                        }
                        if u128::from(us) * 2 > tick_us * 3 {
                            over_1_5x += 1;
                        }
                    }
                    prev_wake = Some(woken);
                    next += tick;
                    if g.load(Ordering::SeqCst) != gen {
                        break;
                    }
                    // 메인 스레드가 지난 틱을 아직 못 돌렸으면 쌓지 않는다
                    if pending.swap(true, Ordering::SeqCst) {
                        skipped_pending += 1;
                        continue;
                    }
                    let (h, p, g2) = (app.clone(), pending.clone(), g.clone());
                    let posted = app.run_on_main_thread(move || {
                        p.store(false, Ordering::SeqCst);
                        if g2.load(Ordering::SeqCst) != gen {
                            return;
                        }
                        let alive = h.try_state::<Ink>().is_some_and(|ink| ink.lock().tick_zoom());
                        if !alive {
                            let _ = g2.compare_exchange(gen, gen + 1, Ordering::SeqCst, Ordering::SeqCst);
                        }
                    });
                    if posted.is_err() {
                        break;
                    }
                }
                if gap_len > 0 && log::log_enabled!(log::Level::Debug) {
                    let s = &mut gaps_us[..gap_len];
                    s.sort_unstable();
                    let q = |num: usize, den: usize| s[((gap_len.saturating_mul(num)) / den).min(gap_len - 1)];
                    log::debug!(
                        "zoom tick stats: target_us={} source={refresh_source:?} n={total_ticks} p50={}us p95={}us p99={}us max={max_us}us over_1_5x={over_1_5x} skipped={skipped_pending}",
                        tick_us,
                        q(50, 100),
                        q(95, 100),
                        q(99, 100)
                    );
                }
            });
            if let Err(e) = spawned {
                log::warn!("zoom tick thread: {e}");
            }
        }

        fn show_hud(&mut self, monitor: PhysRect) {
            let Some(w) = self.app.get_webview_window(LABEL) else { return };
            if let Ok(h) = w.hwnd() {
                if self.hud_monitor != Some(monitor) {
                    crate::chrome::apply_class_b(&w, true);
                    let hwnd = h.0 as isize;
                    // 도착 모니터의 WM_DPICHANGED가 창을 옮길 수 있어 크기와 원점을 함께 확정한다.
                    ink_platform_windows::events::move_window_to(hwnd, monitor.x, monitor.y);
                    if ink_platform_windows::events::set_window_rect_atomic(hwnd, monitor.x, monitor.y, monitor.w, monitor.h, true) {
                        self.hud_monitor = Some(monitor);
                    } else {
                        self.hud_monitor = None;
                    }
                }
                // 맨 위 무리의 맨 앞 = 돋보기 호스트 위
                set_window_shown(h.0 as isize, true);
            }
            // DZ-15-B: HUD·GPU 폴백 호스트 위로 기존 표시 중인 섬 Z-order를 함께 복구한다.
            if let Some(island) = self.app.get_webview_window(ISLAND) {
                if island.is_visible().unwrap_or(false) {
                    if let Ok(ih) = island.hwnd() {
                        ink_platform_windows::screen::show_island(ih.0 as isize, None);
                    }
                }
            }
        }

        fn hide_hud(&self) {
            super::emit(&self.app, None);
            if let Some(h) = self.hwnd(LABEL) {
                set_window_shown(h, false);
            }
        }
    }

    impl<R: Runtime> Magnifier for HudMagnifier<R> {
        fn set_share_compat(&mut self, compat: bool) {
            self.inner.set_share_compat(compat);
        }

        fn prewarm(&mut self) {
            self.inner.prewarm();
        }

        fn reconfigure_share_compat(&mut self, monitor: PhysRect, frame: MagnifierFrame, compat: bool) -> Result<(), String> {
            self.sync_hud_affinity(false);
            self.inner.set_exclude(self.magnifier_excludes());
            if let Err(e) = self.inner.reconfigure_share_compat(monitor, frame, compat) {
                self.gen.fetch_add(1, Ordering::SeqCst);
                self.last_monitor = None;
                self.last_session = None;
                self.hide_hud();
                return Err(e);
            }
            self.last_monitor = Some(monitor);
            self.last_session = Some(frame.session);
            self.sync_hud_affinity(self.inner.hud_share_safe());
            if self.inner.take_zorder_dirty() {
                self.show_hud(monitor);
            }
            Ok(())
        }

        fn start(&mut self, monitor: PhysRect, source: PhysRect, scale: f64) -> Result<(), String> {
            self.inner.set_exclude(self.magnifier_excludes());
            self.inner.start(monitor, source, scale)?;
            self.last_monitor = Some(monitor);
            self.last_session = None;
            self.sync_hud_affinity(self.inner.hud_share_safe());
            self.show_hud(monitor);
            self.last_probe = Some(Instant::now());
            if log::log_enabled!(log::Level::Debug) {
                log::debug!("zoom start cursor_probe={:?}", ink_platform_windows::events::cursor_probe());
            }
            self.spawn_ticks();
            Ok(())
        }

        fn start_frame(&mut self, monitor: PhysRect, frame: MagnifierFrame) -> Result<(), String> {
            self.inner.set_exclude(self.magnifier_excludes());
            self.inner.start_frame(monitor, frame)?;
            self.last_monitor = Some(monitor);
            self.last_session = Some(frame.session);
            self.sync_hud_affinity(self.inner.hud_share_safe());
            self.show_hud(monitor);
            self.last_probe = Some(Instant::now());
            if log::log_enabled!(log::Level::Debug) {
                log::debug!("zoom start cursor_probe={:?}", ink_platform_windows::events::cursor_probe());
            }
            self.spawn_ticks();
            Ok(())
        }

        fn update(&mut self, source: PhysRect, scale: f64) -> Result<(), String> {
            self.inner.update(source, scale)
        }

        fn update_frame(&mut self, frame: MagnifierFrame) -> Result<(), String> {
            self.inner.update_frame(frame)?;
            self.last_session = Some(frame.session);
            if let (true, Some(m)) = (self.inner.take_zorder_dirty(), self.last_monitor) {
                self.sync_hud_affinity(self.inner.hud_share_safe());
                self.show_hud(m);
            }
            if log::log_enabled!(log::Level::Debug)
                && match self.last_probe {
                    None => true,
                    Some(t) => t.elapsed() >= Duration::from_secs(1),
                }
            {
                self.last_probe = Some(Instant::now());
                log::debug!("zoom tick cursor_probe={:?}", ink_platform_windows::events::cursor_probe());
            }
            Ok(())
        }

        fn stop(&mut self) {
            self.gen.fetch_add(1, Ordering::SeqCst);
            self.hide_hud();
            self.sync_hud_affinity(false);
            self.inner.stop();
            self.last_monitor = None;
            self.last_session = None;
        }

        fn wait_hidden(&mut self) -> Result<(), String> {
            self.inner.wait_hidden()
        }

        fn original_frame(&self) -> Option<Frame> {
            self.inner.original_frame()
        }

        fn pause(&mut self) -> Result<PauseOutcome, String> {
            let pause_gen = self.gen.fetch_add(1, Ordering::SeqCst) + 1;
            let paused_session = self.last_session;
            self.hide_hud();
            self.sync_hud_affinity(false);
            let out = self.inner.pause()?;
            if out == PauseOutcome::FrozenBackdrop {
                let app = self.app.clone();
                let gen_ref = self.gen.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(3000)).await;
                    if gen_ref.load(Ordering::SeqCst) != pause_gen {
                        return;
                    }
                    let h = app.clone();
                    let _ = app.run_on_main_thread(move || {
                        if gen_ref.load(Ordering::SeqCst) != pause_gen {
                            return;
                        }
                        if let Some(ink) = h.try_state::<Ink>() {
                            let mut s = ink.lock();
                            if let Some(zs) = paused_session {
                                let _ = s.hide_paused_zoom_for_session(zs);
                            } else {
                                s.hide_paused_zoom_if_stale();
                            }
                        }
                    });
                });
            }
            Ok(out)
        }

        fn pause_snapshot(&mut self) -> (Option<Frame>, Result<PauseOutcome, String>) {
            let pause_gen = self.gen.fetch_add(1, Ordering::SeqCst) + 1;
            let paused_session = self.last_session;
            self.hide_hud();
            self.sync_hud_affinity(false);
            let (snap, res) = self.inner.pause_snapshot();
            if matches!(res, Ok(PauseOutcome::FrozenBackdrop)) {
                let app = self.app.clone();
                let gen_ref = self.gen.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(3000)).await;
                    if gen_ref.load(Ordering::SeqCst) != pause_gen {
                        return;
                    }
                    let h = app.clone();
                    let _ = app.run_on_main_thread(move || {
                        if gen_ref.load(Ordering::SeqCst) != pause_gen {
                            return;
                        }
                        if let Some(ink) = h.try_state::<Ink>() {
                            let mut s = ink.lock();
                            if let Some(zs) = paused_session {
                                let _ = s.hide_paused_zoom_for_session(zs);
                            } else {
                                s.hide_paused_zoom_if_stale();
                            }
                        }
                    });
                });
            }
            (snap, res)
        }

        fn hide_paused(&mut self) {
            self.inner.hide_paused();
        }

        fn resume_frame(&mut self, frame: MagnifierFrame, overlay_hint: Option<isize>) -> Result<(), String> {
            self.last_session = Some(frame.session);
            self.inner.resume_frame(frame, overlay_hint)
        }

        fn finish_resume(&mut self, frame: MagnifierFrame) -> Result<(), String> {
            self.last_session = Some(frame.session);
            self.inner.set_exclude(self.magnifier_excludes());
            self.inner.finish_resume(frame)?;
            self.sync_hud_affinity(self.inner.hud_share_safe());
            if let Some(m) = self.last_monitor {
                self.show_hud(m);
            }
            self.spawn_ticks();
            Ok(())
        }

        fn mark_draw_visible(&mut self) {
            self.inner.mark_draw_visible();
        }

        fn cancel_transition(&mut self) {
            self.inner.cancel_transition();
        }

        fn refresh_display_profile(&mut self) {
            self.hud_monitor = None;
            self.inner.refresh_display_profile();
        }

        fn supports_click_draw(&self) -> bool {
            self.inner.supports_click_draw()
        }
    }
}

/// 맥(M13): Windows `win::HudMagnifier`와 같은 틀 — 돋보기 → HUD를 그 위로 → 화면 박자 틱, 끝 = 반대 순서.
/// 틱은 그 모니터 화면의 VSync(CVDisplayLink)에 맞춘다. 링크를 못 만들면 그 화면 주사율의 정확한 주기 타이머로 폴백.
#[cfg(target_os = "macos")]
mod mac {
    use super::LABEL;
    use crate::Ink;
    use ink_app::{Frame, Magnifier, MagnifierFrame, PauseOutcome};
    use ink_domain::geometry::PhysRect;
    use ink_platform_macos::magnifier::MacMagnifier;
    use ink_platform_macos::vsync;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::Arc;
    use std::time::{Duration, Instant};
    use tauri::{AppHandle, Manager, Runtime};

    /// 확대 모니터의 CG 디스플레이 id.
    fn display_of(monitor: Option<PhysRect>) -> Option<u32> {
        let m = monitor?;
        let s = ink_platform_macos::space();
        s.screen_of(m).map(|p| p.display)
    }

    /// 폴백 틱 간격 = 그 화면 주사율의 정확한 주기(`NSScreen` 최대 fps → `CGDisplayMode` → 60 Hz, 60~240 Hz).
    /// 전의 16 ms·8 ms 고정값은 화면 주기 16.67·8.33 ms와 어긋나 0.4 s·0.2 s 주기 톱니를 만들었다.
    fn tick_interval(monitor: Option<PhysRect>) -> Duration {
        vsync::period_for_hz(display_of(monitor).map_or(vsync::MIN_TICK_HZ, ink_platform_macos::display::tick_refresh_hz))
    }

    /// 틱 하나(VSync 콜백·폴백 스레드 공용): 세대가 바뀌었거나 앱이 내려가면 `false`(그만).
    /// 메인 스레드가 지난 틱을 아직 못 돌렸으면 쌓지 않는다.
    fn tick_fn<R: Runtime>(app: AppHandle<R>, g: Arc<AtomicU64>, gen: u64) -> vsync::VsyncTick {
        let pending = Arc::new(AtomicBool::new(false));
        Arc::new(move || {
            if g.load(Ordering::SeqCst) != gen {
                return false;
            }
            if pending.swap(true, Ordering::SeqCst) {
                return true;
            }
            let (h, p, g2) = (app.clone(), pending.clone(), g.clone());
            app.run_on_main_thread(move || {
                p.store(false, Ordering::SeqCst);
                if g2.load(Ordering::SeqCst) != gen {
                    return;
                }
                let alive = h.try_state::<Ink>().is_some_and(|ink| ink.lock().tick_zoom());
                if !alive {
                    let _ = g2.compare_exchange(gen, gen + 1, Ordering::SeqCst, Ordering::SeqCst);
                }
            })
            .is_ok()
        })
    }

    pub struct HudMagnifier<R: Runtime> {
        app: AppHandle<R>,
        inner: MacMagnifier,
        share_compat: bool,
        hud_shown: bool,
        /// 틱 세대 — 바뀌면 이전 틱 스레드는 스스로 끝난다
        gen: Arc<AtomicU64>,
        last_monitor: Option<PhysRect>,
        last_session: Option<u64>,
    }

    impl<R: Runtime> HudMagnifier<R> {
        pub fn new(app: &AppHandle<R>) -> Self {
            let h = app.clone();
            // 가로채기 스레드(휠·트랙패드·Esc): 잠금 없이 메인 스레드 대기열로만 넘긴다(돋보기를 멈출 때 그 스레드를 기다리므로)
            let inner = MacMagnifier::new(move |input| {
                let h2 = h.clone();
                let _ = h.run_on_main_thread(move || {
                    if let Some(ink) = h2.try_state::<Ink>() {
                        ink.lock().zoom_input(input);
                    }
                });
            });
            // CORE-03: 백그라운드 스레드에서 MTLDevice+MSL+Pipeline만 사전 컴파일한 뒤,
            // 메인 유휴 슬롯에서 1x1 drawable PANEL을 사전 생성한다.
            let app_pre = app.clone();
            let _ = std::thread::Builder::new().name("ink-metal-prewarm".into()).spawn(move || {
                match ink_platform_macos::metal_magnifier::prewarm_pipeline() {
                    Ok(()) => {
                        let _ = app_pre.run_on_main_thread(ink_platform_macos::magnifier::prewarm_panel);
                    }
                    Err(e) => log::warn!("mac metal pipeline prewarm skipped: {e}"),
                }
            });
            HudMagnifier {
                app: app.clone(),
                inner,
                share_compat: true,
                hud_shown: false,
                gen: Arc::new(AtomicU64::new(0)),
                last_monitor: None,
                last_session: None,
            }
        }

        fn sync_hud_sharing(&self, allow_capture: bool) {
            let exclude = ink_platform_macos::share_policy::hud_excluded(allow_capture, crate::qa_capturable());
            if let Some(w) = self.app.get_webview_window(LABEL) {
                if let Ok(ns) = w.ns_window() {
                    ink_platform_macos::window::set_capture_excluded(ns, exclude);
                }
            }
        }

        /// 틱 시작: 그 모니터 화면의 VSync(CVDisplayLink)마다 한 번. 못 만들면 정확한 주기 타이머 스레드.
        fn spawn_ticks(&self) {
            let gen = self.gen.fetch_add(1, Ordering::SeqCst) + 1;
            let tick = tick_fn(self.app.clone(), self.gen.clone(), gen);
            if let Some(display) = display_of(self.last_monitor) {
                match vsync::start(display, tick.clone()) {
                    Ok(period) => {
                        log::info!(
                            "zoom tick: vsync display={display} period={:.2}ms",
                            period.map_or(f64::NAN, |p| p.as_secs_f64() * 1000.0)
                        );
                        return;
                    }
                    Err(e) => log::warn!("zoom tick: vsync unavailable ({e}) — timer fallback"),
                }
            }
            let period = tick_interval(self.last_monitor);
            let first_lead = (period / 3).max(Duration::from_millis(2));
            let spawned = std::thread::Builder::new().name("ink-zoom-tick".into()).spawn(move || {
                let mut next = Instant::now() + first_lead;
                loop {
                    let now = Instant::now();
                    if next > now {
                        std::thread::sleep(next - now);
                    } else {
                        next = now;
                    }
                    next += period;
                    if !tick() {
                        break;
                    }
                }
            });
            if let Err(e) = spawned {
                log::warn!("zoom tick thread: {e}");
            }
        }

        /// 틱 세대를 넘기고 VSync 링크를 멈춘다(정지·일시 정지).
        fn stop_ticks(&self) -> u64 {
            let next_gen = self.gen.fetch_add(1, Ordering::SeqCst) + 1;
            vsync::stop();
            next_gen
        }

        fn show_hud(&self, monitor: PhysRect) {
            let Some(w) = self.app.get_webview_window(LABEL) else { return };
            if let Ok(ns) = w.ns_window() {
                // 혼합 배율에서 Tauri 물리 좌표는 어긋난다 — 그 화면 포인트로 직접 놓고 지금 Space 맨 앞으로
                ink_platform_macos::window::place(ns, &ink_platform_macos::space(), monitor);
                ink_platform_macos::window::order_front(ns);
                return;
            }
            let _ = w.show();
        }

        fn hide_hud(&self) {
            super::emit(&self.app, None);
            if let Some(w) = self.app.get_webview_window(LABEL) {
                let _ = w.hide();
            }
        }
    }

    impl<R: Runtime> Magnifier for HudMagnifier<R> {
        fn set_share_compat(&mut self, compat: bool) {
            self.share_compat = compat;
            self.inner.set_share_compat(compat);
            if self.hud_shown {
                self.sync_hud_sharing(compat);
            }
        }

        fn start(&mut self, monitor: PhysRect, source: PhysRect, scale: f64) -> Result<(), String> {
            self.inner.start(monitor, source, scale)?;
            self.last_monitor = Some(monitor);
            self.last_session = None;
            self.hud_shown = true;
            self.sync_hud_sharing(self.share_compat);
            self.show_hud(monitor);
            self.spawn_ticks();
            Ok(())
        }

        fn start_frame(&mut self, monitor: PhysRect, frame: MagnifierFrame) -> Result<(), String> {
            self.inner.start_frame(monitor, frame)?;
            self.last_monitor = Some(monitor);
            self.last_session = Some(frame.session);
            self.hud_shown = true;
            self.sync_hud_sharing(self.share_compat);
            self.show_hud(monitor);
            self.spawn_ticks();
            Ok(())
        }

        fn update(&mut self, source: PhysRect, scale: f64) -> Result<(), String> {
            self.inner.update(source, scale)
        }

        fn update_frame(&mut self, frame: MagnifierFrame) -> Result<(), String> {
            self.last_session = Some(frame.session);
            self.inner.update_frame(frame)
        }

        fn stop(&mut self) {
            self.stop_ticks();
            self.hud_shown = false;
            self.hide_hud();
            self.sync_hud_sharing(false);
            self.inner.stop();
            self.last_monitor = None;
            self.last_session = None;
        }

        fn wait_hidden(&mut self) -> Result<(), String> {
            self.inner.wait_hidden()
        }

        fn original_frame(&self) -> Option<Frame> {
            self.inner.original_frame()
        }

        fn pause(&mut self) -> Result<PauseOutcome, String> {
            let pause_gen = self.stop_ticks();
            let paused_session = self.last_session;
            self.hud_shown = false;
            self.hide_hud();
            self.sync_hud_sharing(false);
            let out = self.inner.pause()?;
            if out == PauseOutcome::FrozenBackdrop {
                let app = self.app.clone();
                let gen_ref = self.gen.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(3000)).await;
                    if gen_ref.load(Ordering::SeqCst) != pause_gen {
                        return;
                    }
                    let h = app.clone();
                    let _ = app.run_on_main_thread(move || {
                        if gen_ref.load(Ordering::SeqCst) != pause_gen {
                            return;
                        }
                        if let Some(ink) = h.try_state::<Ink>() {
                            let mut s = ink.lock();
                            if let Some(zs) = paused_session {
                                let _ = s.hide_paused_zoom_for_session(zs);
                            } else {
                                s.hide_paused_zoom_if_stale();
                            }
                        }
                    });
                });
            }
            Ok(out)
        }

        fn pause_snapshot(&mut self) -> (Option<Frame>, Result<PauseOutcome, String>) {
            let pause_gen = self.stop_ticks();
            let paused_session = self.last_session;
            self.hud_shown = false;
            self.hide_hud();
            self.sync_hud_sharing(false);
            let (snap, res) = self.inner.pause_snapshot();
            if matches!(res, Ok(PauseOutcome::FrozenBackdrop)) {
                let app = self.app.clone();
                let gen_ref = self.gen.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(3000)).await;
                    if gen_ref.load(Ordering::SeqCst) != pause_gen {
                        return;
                    }
                    let h = app.clone();
                    let _ = app.run_on_main_thread(move || {
                        if gen_ref.load(Ordering::SeqCst) != pause_gen {
                            return;
                        }
                        if let Some(ink) = h.try_state::<Ink>() {
                            let mut s = ink.lock();
                            if let Some(zs) = paused_session {
                                let _ = s.hide_paused_zoom_for_session(zs);
                            } else {
                                s.hide_paused_zoom_if_stale();
                            }
                        }
                    });
                });
            }
            (snap, res)
        }

        fn hide_paused(&mut self) {
            self.inner.hide_paused();
        }

        fn resume_frame(&mut self, frame: MagnifierFrame, overlay_hint: Option<isize>) -> Result<(), String> {
            self.last_session = Some(frame.session);
            self.inner.resume_frame(frame, overlay_hint)
        }

        fn finish_resume(&mut self, frame: MagnifierFrame) -> Result<(), String> {
            self.last_session = Some(frame.session);
            self.inner.finish_resume(frame)?;
            self.hud_shown = true;
            self.sync_hud_sharing(self.share_compat);
            if let Some(m) = self.last_monitor {
                self.show_hud(m);
            }
            self.spawn_ticks();
            Ok(())
        }

        fn mark_draw_visible(&mut self) {
            self.inner.mark_draw_visible();
        }

        fn cancel_transition(&mut self) {
            self.inner.cancel_transition();
        }

        fn refresh_display_profile(&mut self) {
            self.inner.refresh_display_profile();
            // 화면 구성·주사율이 바뀌면 쉬는 링크를 버려 다음 확대에 새 화면 박자로 만든다(도는 중이면 링크가 스스로 따른다)
            vsync::invalidate();
        }

        fn supports_click_draw(&self) -> bool {
            self.inner.supports_click_draw()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ink_domain::geometry::LogicalPoint;
    use ink_domain::zoom::NormRect;

    fn sample_state(x: f64, y: f64, sample_t: f64, show_minimap: bool) -> LiveZoomState {
        LiveZoomState {
            session: 1,
            monitor_id: 0,
            monitor_label: "모니터 1".into(),
            scale: 2.0,
            scale_label: "×2.0".into(),
            viewport: NormRect {
                x: 0.25,
                y: 0.25,
                w: 0.5,
                h: 0.5,
            },
            monitor_scale: 1.0,
            cursor_css: Some(LogicalPoint { x, y }),
            cursor_style: "brackets".into(),
            show_minimap,
            locked: false,
            sample_t,
        }
    }

    #[test]
    fn zoom_hud_deduper_skips_sub_quarter_px_tail_and_preserves_stop_and_structure() {
        let mut d = ZoomHudDeduper::default();

        // 1) 첫 표본은 즉시 통과
        let s0 = sample_state(400.00, 300.00, 1000.0, false);
        assert!(d.accept(&s0).is_some());

        // 2) 120~240 Hz 스프링 꼬리(0.03px 변화, 0.25px 격자 불변)는 생략
        let s1 = sample_state(400.03, 300.02, 1004.0, false);
        assert!(d.accept(&s1).is_none());
        let s2 = sample_state(400.05, 300.03, 1008.0, false);
        assert!(d.accept(&s2).is_none());

        // 3) 동일 정확 좌표에서 sample_t가 전진한 확정 멈춤 표본은 1회 통과(중간 생략 보정 시 sample_t=0.0)
        let s_stop = sample_state(400.05, 300.03, 1035.0, false);
        let out_stop = d.accept(&s_stop).expect("stop sample must be delivered");
        assert_eq!(out_stop.sample_t, 0.0);
        // 이후 추가 정지 중복은 생략
        assert!(d.accept(&sample_state(400.05, 300.03, 1050.0, false)).is_none());

        // 4) 실제 커서 이동(>= 0.25px)은 sample_t 원형 그대로 통과
        let s_move = sample_state(401.0, 300.5, 1060.0, false);
        let out_move = d.accept(&s_move).expect("real motion must pass");
        assert_eq!(out_move.sample_t, 1060.0);

        // 5) 구조 변경(배율 라벨 등)은 즉시 통과
        let mut s_scale = sample_state(401.02, 300.51, 1064.0, false);
        s_scale.scale_label = "×2.5".into();
        assert!(d.accept(&s_scale).is_some());

        // 6) reset 후 동일 상태도 새 세션 첫 표본으로 통과
        d.reset();
        assert!(d.accept(&s_scale).is_some());
    }
}
