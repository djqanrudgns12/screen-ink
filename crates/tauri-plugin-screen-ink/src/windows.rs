use crate::island::{CAPTURE_TOAST_SIZE, ISLAND_SIZE};
#[cfg(windows)]
use crate::tray::TrayPinTarget;
use crate::{app_window, chrome, island_hit, pin_toolbar, rec_frame, tr, Ink, CAPTURE_TOAST, EVT_STATE, ISLAND, POPOVER};
#[cfg(windows)]
use ink_domain::geometry::PhysRect;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
#[cfg(not(target_os = "macos"))]
use tauri::PhysicalPosition;
use tauri::{AppHandle, Emitter, Manager, Rect, Runtime, WebviewUrl, WindowEvent};

static POPOVER_OPEN: AtomicBool = AtomicBool::new(false);
static POPOVER_RECORDING_EXCLUDED: AtomicBool = AtomicBool::new(false);
static POPOVER_APPLIED_EXCLUDE: AtomicBool = AtomicBool::new(false);

pub(crate) fn resolve_popover_recording_exclude(recording_active: bool, qa_capturable: bool) -> bool {
    recording_active && !qa_capturable
}

/// 맥: 녹화 필터(`excludingWindows`)에 둘 팝오버 창 번호. 녹화 여부와 상관없이 창이 있으면 늘 넣는다.
/// 녹화를 시작하거나 녹화 중 메뉴를 열 때 목록이 바뀌면 도는 `SCStream`의 필터를 갈아 끼우게 되고,
/// 그 순간 마이크 오디오 쓰기가 -11800으로 깨져 녹화 파일이 마무리되지 않는다(2026-12-09 맥 실기).
/// 이 목록은 녹화 필터에만 쓰이므로 평소 캡처에는 영향이 없다. QA 캡처 모드에서는 넣지 않는다.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn popover_recorder_exclude_id(qa_capturable: bool, window_number: Option<u32>) -> Option<u32> {
    if qa_capturable {
        None
    } else {
        window_number
    }
}

pub(crate) fn is_popover_recording_excluded() -> bool {
    POPOVER_RECORDING_EXCLUDED.load(Ordering::Acquire)
}

pub(crate) fn is_popover_open() -> bool {
    POPOVER_OPEN.load(Ordering::Acquire)
}

pub(crate) fn set_popover_open(open: bool) {
    POPOVER_OPEN.store(open, Ordering::Release);
}

#[cfg(target_os = "macos")]
fn sync_macos_popover_surfaces_now<R: Runtime>(app: &AppHandle<R>) {
    if ink_platform_macos::freeze::on_main_thread() {
        crate::surfaces::sync_macos_app_surfaces(app);
    } else {
        let h = app.clone();
        let _ = app.run_on_main_thread(move || crate::surfaces::sync_macos_app_surfaces(&h));
    }
}

/// Windows: 팝오버의 캡처 제외(표시 친화도)를 지금 바꿔도 되는지.
/// 숨긴 창의 표시 친화도를 바꾸면 DWM이 빈 표면을 캡처 합성에 남겨, 녹화를 끝낸 뒤 모든 캡처의
/// 팝오버 자리에 흰 사각형이 찍혔다(2026-12-09 실기). 보이는 창만 바꾸고, 숨긴 창은 띄우기 직전(`force`)에
/// 녹화 제외를 켜는 경우만 허용한다(첫 프레임이 녹화에 새지 않게). 해제는 띄운 뒤 다시 맞춘다.
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) fn should_apply_popover_affinity_now(force: bool, visible: bool, exclude: bool) -> bool {
    visible || (force && exclude)
}

fn sync_popover_recording_exclusion_inner<R: Runtime>(app: &AppHandle<R>, recording_active: bool, force: bool) {
    let target = resolve_popover_recording_exclude(recording_active, crate::qa_capturable());
    POPOVER_RECORDING_EXCLUDED.store(target, Ordering::Release);
    let prev = POPOVER_APPLIED_EXCLUDE.load(Ordering::Acquire);
    if !force && prev == target {
        return;
    }
    #[cfg(not(windows))]
    POPOVER_APPLIED_EXCLUDE.store(target, Ordering::Release);
    if let Some(w) = app.get_webview_window(POPOVER) {
        #[cfg(windows)]
        if let Ok(h) = w.hwnd() {
            if should_apply_popover_affinity_now(force, w.is_visible().unwrap_or(false), target) {
                ink_platform_windows::events::exclude_from_capture(h.0 as isize, target);
                POPOVER_APPLIED_EXCLUDE.store(target, Ordering::Release);
            }
        }
        #[cfg(target_os = "macos")]
        if let Ok(ns) = w.ns_window() {
            ink_platform_macos::window::set_capture_excluded(ns, target);
            ink_platform_macos::recorder::set_popover_recorder_exclude_window(popover_recorder_exclude_id(
                crate::qa_capturable(),
                ink_platform_macos::window::window_number(ns),
            ));
        }
        #[cfg(all(not(windows), not(target_os = "macos")))]
        let _ = w;
    } else {
        #[cfg(target_os = "macos")]
        ink_platform_macos::recorder::set_popover_recorder_exclude_window(None);
    }
    #[cfg(target_os = "macos")]
    sync_macos_popover_surfaces_now(app);
}

/// 녹화 진행 여부에 맞춰 트레이 팝오버의 일시 캡처 제외를 동기화한다(`Ink::lock()` 밖 메인 스레드 전용).
pub(crate) fn sync_popover_recording_exclusion<R: Runtime>(app: &AppHandle<R>, recording_active: bool) {
    sync_popover_recording_exclusion_inner(app, recording_active, false);
}

/// 트레이 팝오버를 닫고, 호출 시점에 현재 Space에 실제로 보이고 있었는지 반환한다.
pub(crate) fn hide_popover<R: Runtime>(app: &AppHandle<R>) -> bool {
    set_popover_open(false);
    let mut was_visible = false;
    if let Some(w) = app.get_webview_window(POPOVER) {
        was_visible = w.is_visible().unwrap_or(false);
        #[cfg(target_os = "macos")]
        {
            was_visible = was_visible
                && ink_platform_macos::freeze::on_main_thread()
                && w.ns_window()
                    .is_ok_and(ink_platform_macos::window::on_active_space);
        }
        let hidden = w.hide().is_ok();
        was_visible &= hidden;
    }
    #[cfg(target_os = "macos")]
    sync_macos_popover_surfaces_now(app);
    was_visible
}

/// 팝오버가 포커스를 잃어 막 닫혔는지(트레이 아이콘 클릭이 곧바로 다시 여는 것 막기).
#[derive(Default)]
pub(crate) struct PopoverClock(pub(crate) Mutex<Option<Instant>>);

impl PopoverClock {
    fn record_focus_hide(&self, hid_visible_on_space: bool, now: Instant) {
        let mut previous = self.0.lock().unwrap_or_else(|e| e.into_inner());
        *previous = reopen_guard_after_hide(*previous, hid_visible_on_space, now);
    }
}

fn reopen_guard_after_hide(
    previous: Option<Instant>,
    hid_visible_on_space: bool,
    now: Instant,
) -> Option<Instant> {
    if hid_visible_on_space {
        Some(now)
    } else {
        previous
    }
}

#[test]
fn tray_popover_duplicate_focus_loss_keeps_original_close_time() {
    let clock = PopoverClock::default();
    let first = Instant::now();
    clock.record_focus_hide(false, first);
    assert_eq!(*clock.0.lock().unwrap(), None);
    clock.record_focus_hide(true, first);
    clock.record_focus_hide(false, first + Duration::from_millis(200));
    assert_eq!(*clock.0.lock().unwrap(), Some(first));
}

/// Windows: 마지막으로 팝오버를 연 트레이 아이콘 사각형(창 크기·배율 바뀔 때 재정렬용).
#[cfg(windows)]
#[derive(Default)]
pub(crate) struct PopoverAnchorWin(pub(crate) Mutex<Option<Rect>>);

/// 맥: 팝오버를 붙인 메뉴 막대 아이콘(CG 전역 포인트). 카드 크기가 바뀌면 다시 붙인다.
#[cfg(target_os = "macos")]
#[derive(Default)]
pub(crate) struct PopoverAnchor(pub(crate) Mutex<Option<ink_platform_macos::coords::RectF>>);

/// 맥 팝오버: 카드 둘레 투명 여백(0pt — 네이티브 레이어 클립+그림자)과 메뉴 막대 아래 틈(pt).
#[cfg(target_os = "macos")]
const POPOVER_PAD: f64 = 0.0;
#[cfg(target_os = "macos")]
const POPOVER_GAP: f64 = 6.0;

#[cfg(target_os = "macos")]
pub(crate) fn anchor_popover<R: Runtime>(app: &AppHandle<R>) {
    let Some(icon) = *app.state::<PopoverAnchor>().0.lock().unwrap_or_else(|e| e.into_inner()) else { return };
    if let Some(ns) = app.get_webview_window(POPOVER).and_then(|w| w.ns_window().ok()) {
        ink_platform_macos::window::place_below(ns, &ink_platform_macos::space(), icon, POPOVER_PAD, POPOVER_GAP);
    }
}

pub(crate) fn build_static_windows<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let dark = chrome::is_dark_for_app(app);
    let mut pop_builder = app_window(app, POPOVER, WebviewUrl::App("index.html?view=popover".into()))
        .title(tr(app, "plugin.window.popover"))
        // 네이티브 라운드+그림자(Class A): 창 = 카드 영역(Windows 불투명 · macOS AppKit 연속 레이어 라운드)
        .inner_size(236.0, 294.0)
        .resizable(false)
        .decorations(false)
        .shadow(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false);
    #[cfg(target_os = "macos")]
    {
        pop_builder = pop_builder
            .transparent(true)
            .accept_first_mouse(true)
            .tabbing_identifier(ink_platform_macos::window::PANEL_KEY_TAG);
    }
    #[cfg(not(target_os = "macos"))]
    {
        pop_builder = pop_builder.transparent(false);
    }
    match pop_builder.build() {
        Ok(popover) => {
            chrome::apply_class_a(&popover, true, dark);
            let handle = app.clone();
            popover.on_window_event(move |e| {
                #[cfg(target_os = "macos")]
                if matches!(e, WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }) {
                    anchor_popover(&handle);
                    if let Some(w) = handle.get_webview_window(POPOVER) {
                        chrome::invalidate_macos_shadow(&w);
                    }
                }
                #[cfg(windows)]
                if matches!(e, WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }) {
                    if let Some(w) = handle.get_webview_window(POPOVER) {
                        if w.is_visible().unwrap_or(false) {
                            if let Some(tray_rect) = *handle.state::<PopoverAnchorWin>().0.lock().unwrap_or_else(|e| e.into_inner()) {
                                place_popover_near(&w, tray_rect);
                            }
                        }
                    }
                }
                if let WindowEvent::Focused(false) = e {
                    // Space 복구의 orderOut에서 늦게 도착한 이벤트는 다시 키 창이 된 팝오버를 닫지 않는다.
                    #[cfg(target_os = "macos")]
                    if handle
                        .get_webview_window(POPOVER)
                        .and_then(|w| w.ns_window().ok())
                        .is_some_and(ink_platform_macos::window::is_key)
                    {
                        return;
                    }
                    let hidden = hide_popover(&handle);
                    handle
                        .state::<PopoverClock>()
                        .record_focus_hide(hidden, Instant::now());
                } else if matches!(e, WindowEvent::Destroyed) {
                    set_popover_open(false);
                    if let Some(sls) = handle.try_state::<crate::surfaces::SelfLayoutStore>() {
                        sls.remove_label(POPOVER);
                    }
                }
            });
        }
        Err(e) => log::error!("popover window build failed (isolated): {e}"),
    }

    let island_builder = app_window(app, ISLAND, WebviewUrl::App("index.html?view=island".into()))
        .title(tr(app, "plugin.window.island"))
        .inner_size(ISLAND_SIZE.0, ISLAND_SIZE.1)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focusable(false)
        .focused(false)
        .visible(false);
    #[cfg(target_os = "macos")]
    let island_builder = island_builder.tabbing_identifier(ink_platform_macos::window::PANEL_NOKEY_TAG);
    match island_builder.build() {
        Ok(island) => {
            chrome::apply_class_b(&island, true);
            if let Err(e) = island_hit::install(&island) {
                log::warn!("island hit install failed: {e}");
            }
            #[cfg(windows)]
            // 웹뷰는 한 번 켜 놓고 최상위 창만 Win32로 보이거나 숨긴다. Tauri show는 뒤에 다시 열 때 포커스를 가져간다.
            if let Err(e) = island.with_webview(|view| unsafe {
                if let Err(e) = view.controller().SetIsVisible(true) {
                    log::warn!("섬 웹뷰 표시 준비 실패: {e}");
                }
            }) {
                log::warn!("island with_webview failed: {e}");
            }
        }
        Err(e) => log::error!("island window build failed (isolated): {e}"),
    }

    let toast_builder = app_window(app, CAPTURE_TOAST, WebviewUrl::App("index.html?view=capture-toast".into()))
        .title(tr(app, "plugin.window.captureToast"))
        .inner_size(CAPTURE_TOAST_SIZE.0, CAPTURE_TOAST_SIZE.1)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focusable(false)
        .focused(false)
        .visible(false);
    #[cfg(target_os = "macos")]
    let toast_builder = toast_builder.tabbing_identifier(ink_platform_macos::window::PANEL_NOKEY_TAG);
    match toast_builder.build() {
        Ok(capture_toast) => {
            chrome::apply_class_b(&capture_toast, true);
            if let Err(e) = island_hit::install_for(&capture_toast, "screen-ink://capture-toast-bounds") {
                log::warn!("capture toast hit install failed: {e}");
            }
            #[cfg(windows)]
            if let Err(e) = capture_toast.with_webview(|view| unsafe {
                if let Err(e) = view.controller().SetIsVisible(true) {
                    log::warn!("캡처 토스트 웹뷰 표시 준비 실패: {e}");
                }
            }) {
                log::warn!("capture toast with_webview failed: {e}");
            }
        }
        Err(e) => log::error!("capture toast window build failed (isolated): {e}"),
    }
    if let Err(e) = pin_toolbar::build(app) {
        log::error!("pin toolbar window build failed (isolated): {e}");
    }
    if let Err(e) = rec_frame::build(app) {
        log::error!("rec frame window build failed (isolated): {e}");
    }
    if let Err(e) = crate::clipboard_vault::build_window(app) {
        log::error!("clipboard vault window build failed (isolated): {e}");
    }
    Ok(())
}

/// 트레이 팝오버가 지금 보이는 중이거나 막 포커스를 잃어 닫힌 직후(250 ms)인지 확인한다.
pub(crate) fn popover_active_or_just_closed<R: Runtime>(app: &AppHandle<R>) -> bool {
    let visible_on_space = app.get_webview_window(POPOVER).is_some_and(|w| {
        let visible = w.is_visible().unwrap_or(false);
        #[cfg(target_os = "macos")]
        let on_space = w.ns_window().is_ok_and(ink_platform_macos::window::on_active_space);
        #[cfg(not(target_os = "macos"))]
        let on_space = true;
        visible && on_space
    });
    if visible_on_space {
        return true;
    }
    app.state::<PopoverClock>()
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .is_some_and(|t| t.elapsed() < Duration::from_millis(250))
}

/// 트레이 팝오버 열기·닫기. 위치: Windows = 아이콘 위(작업 표시줄이 위면 아래), 맥 = 메뉴 막대 아이콘 바로 아래.
pub(crate) fn toggle_popover<R: Runtime>(
    app: &AppHandle<R>,
    tray_rect: Rect,
    click_pt: Option<(f64, f64)>,
) {
    #[cfg(not(target_os = "macos"))]
    let _ = click_pt;
    #[cfg(windows)]
    let clicked = std::time::Instant::now();
    let Some(w) = app.get_webview_window(POPOVER) else { return };
    let visible = w.is_visible().unwrap_or(false);
    // 맥: 다른 Space(전체 화면 앱 등)에서 "보임"으로 남은 팝오버는 숨기지 않고 지금 Space로 데려온다(R2-BUG-TRAY-3)
    #[cfg(target_os = "macos")]
    let on_space = w.ns_window().is_ok_and(ink_platform_macos::window::on_active_space);
    #[cfg(not(target_os = "macos"))]
    let on_space = true;
    if visible && on_space {
        log::info!("tray click: hide (visible on this space)");
        let _ = hide_popover(app);
        return;
    }
    let just_closed = app.state::<PopoverClock>().0.lock().unwrap_or_else(|e| e.into_inner()).is_some_and(|t| t.elapsed() < Duration::from_millis(250));
    if just_closed {
        log::info!("tray click: ignored (closed {} ms ago)", app.state::<PopoverClock>().0.lock().unwrap_or_else(|e| e.into_inner()).map_or(0, |t| t.elapsed().as_millis()));
        return;
    }
    #[cfg(windows)]
    {
        *app.state::<PopoverAnchorWin>().0.lock().unwrap_or_else(|e| e.into_inner()) = Some(tray_rect);
    }
    // 맥: tray-icon 사각형은 OS/Tauri 위치 표현(Logical vs Physical)을 안전하게 포인트로 정규화한다
    #[cfg(target_os = "macos")]
    let (cursor, display, hint_matches) = {
        let cursor = ink_platform_macos::display::cursor_pt();
        let hint = click_pt.unwrap_or(cursor);
        let space = ink_platform_macos::space();
        let hint_screen = space.screen_at_pt(hint.0, hint.1);
        let icon = match (tray_rect.position, tray_rect.size) {
            (tauri::Position::Logical(p), tauri::Size::Logical(z)) => {
                ink_platform_macos::coords::RectF::new(p.x, p.y, z.width, z.height)
            }
            _ => {
                let scale = hint_screen.map_or(1.0, |s| s.scale);
                let p = tray_rect.position.to_physical::<f64>(scale);
                let z = tray_rect.size.to_physical::<f64>(scale);
                space.unscale_rect(p.x, p.y, z.width, z.height, Some(hint))
            }
        };
        *app.state::<PopoverAnchor>().0.lock().unwrap_or_else(|e| e.into_inner()) = Some(icon);
        if let Ok(ns) = w.ns_window() {
            ink_platform_macos::window::place_below(ns, &space, icon, POPOVER_PAD, POPOVER_GAP);
        }
        let display = space
            .screen_at_pt(icon.x + icon.w / 2.0, icon.y + icon.h / 2.0)
            .map(|s| s.display);
        let hint_display = hint_screen.map(|s| s.display);
        (
            cursor,
            display,
            display.is_some() && display == hint_display,
        )
    };
    #[cfg(not(target_os = "macos"))]
    place_popover_near(&w, tray_rect);
    #[cfg(windows)]
    {
        let target = app.state::<Ink>().lock().foreground_for_tray();
        let state = app.state::<Mutex<TrayPinTarget>>();
        let mut saved = state.lock().unwrap_or_else(|e| e.into_inner());
        let pending = saved.pending.take();
        let before = saved.before_click.take();
        saved.opened = target.or(before).or(pending);
    }
    let (dark, recording_active) = {
        let ink = app.state::<Ink>();
        let s = ink.lock();
        // 지금 가진 값으로 바로 그리고, 탐지 일꾼이 다시 읽어 바뀌었으면 상태를 한 번 더 보낸다.
        s.request_env_refresh(ink_app::EnvRefresh::Full);
        let st = s.state();
        let dark = chrome::resolve_dark(&st.theme);
        let recording_active = st.recording.active;
        let _ = app.emit_to(POPOVER, EVT_STATE, &st);
        (dark, recording_active)
    };
    chrome::apply_class_a(&w, true, dark);
    sync_popover_recording_exclusion_inner(app, recording_active, true);
    // 맥: 활성화하지 않는 패널을 지금 Space(전체 화면 앱 포함)에 올리고 키 창으로만 — 앱을 활성화하면 Space가 넘어간다.
    // Tauri `show()`는 부르지 않는다(층·순서를 다시 써 전체 화면 창 뒤로 갈 수 있다 — R2-BUG-TRAY-4). 창 보임은 NSWindow가 판단한다.
    // 클릭마다 판단 근거를 한 줄 남긴다(R2-BUG-TRAY-1 — 숫자·참거짓만): 재발하면 이 줄로 가설을 가린다.
    #[cfg(target_os = "macos")]
    if let Ok(ns) = w.ns_window() {
        use ink_platform_macos::window as mw;
        set_popover_open(true);
        let wizard_visible = app
            .get_webview_window(crate::WIZARD)
            .is_some_and(|w| w.is_visible().unwrap_or(true));
        let active_before = mw::app_active();
        let front_before = mw::frontmost_pid();
        let policy = mw::prepare_popover_activation(wizard_visible);
        mw::order_front(ns);
        mw::make_key(ns);
        mw::rejoin_active_space(ns);
        let (window_display, nonactivating) = mw::popover_screen_and_style(ns);
        ink_platform_macos::recorder::set_popover_recorder_exclude_window(popover_recorder_exclude_id(
            crate::qa_capturable(),
            mw::window_number(ns),
        ));
        crate::surfaces::sync_macos_app_surfaces(app);
        log::info!(
            "tray click: show (was visible {visible}, on space {on_space}, app active {active_before}->{}, key {}, on space now {}, level {}, click pt {click_pt:?}, toggle pt {cursor:?}, display {display:?}, hint matches {hint_matches}, window display {window_display:?}, activation policy {policy:?}, nonactivating {nonactivating}, front pid {front_before:?}->{:?})",
            mw::app_active(),
            mw::is_key(ns),
            mw::on_active_space(ns),
            mw::level(ns),
            mw::frontmost_pid()
        );
        return;
    }
    set_popover_open(true);
    let shown = w.show();
    if shown.is_err() {
        set_popover_open(false);
    }
    #[cfg(windows)]
    if shown.is_ok() {
        // 숨긴 창에서 미뤄 둔 녹화 제외 해제를 보이는 지금 맞춘다.
        sync_popover_recording_exclusion_inner(app, recording_active, true);
        // 표시 직후 유효해진 DWMWA_EXTENDED_FRAME_BOUNDS 기준으로 보이는 테두리(V)를 최종 수렴시킨다.
        place_popover_near(&w, tray_rect);
        log::info!("트레이 팝오버 표시 [{:.1} ms]", clicked.elapsed().as_secs_f64() * 1000.0);
    }
    let _ = shown;
    let _ = w.set_focus();
}

/// 트레이 아이콘 위(작업 표시줄이 위면 아래)에 보이는 테두리(V) 기준으로 정렬한다(Windows).
#[cfg(windows)]
pub(crate) fn place_popover_near<R: Runtime>(w: &tauri::WebviewWindow<R>, tray_rect: Rect) {
    use ink_platform_windows::chrome::{compute_popover_origin, frame_metrics, FrameMetrics};

    let scale_hint = w.scale_factor().unwrap_or(1.0);
    let pos = tray_rect.position.to_physical::<i32>(scale_hint);
    let size = tray_rect.size.to_physical::<i32>(scale_hint);
    let tray = PhysRect::new(pos.x, pos.y, size.width.max(1), size.height.max(1));
    let center = ink_domain::geometry::PhysPoint { x: tray.x + tray.w / 2, y: tray.y + tray.h / 2 };

    let layout = ink_platform_windows::screen::monitor_layout();
    let (work, scale) = if let Some(m) = layout.monitor_at(center).or_else(|| layout.nearest(center)) {
        (m.work, m.scale)
    } else if let Ok(Some(m)) = w.monitor_from_point(f64::from(center.x), f64::from(center.y)) {
        let wa = m.work_area();
        (PhysRect::new(wa.position.x, wa.position.y, wa.size.width as i32, wa.size.height as i32), m.scale_factor())
    } else {
        return;
    };
    let gap = (6.0 * scale).round() as i32;
    let Ok(hwnd) = w.hwnd() else { return };
    for _ in 0..2 {
        let metrics = frame_metrics(hwnd.0 as isize).or_else(|| {
            let op = w.outer_position().ok()?;
            let os = w.outer_size().ok()?;
            let r = PhysRect::new(op.x, op.y, os.width as i32, os.height as i32);
            Some(FrameMetrics { window: r, visible: r, client: r })
        });
        let Some(metrics) = metrics else { break };
        let (x, y) = compute_popover_origin(tray, work, metrics, gap);
        if x == metrics.window.x && y == metrics.window.y {
            break;
        }
        let _ = w.set_position(PhysicalPosition::new(x, y));
    }
}

#[cfg(all(not(windows), not(target_os = "macos")))]
pub(crate) fn place_popover_near<R: Runtime>(w: &tauri::WebviewWindow<R>, tray_rect: Rect) {
    let scale = w.scale_factor().unwrap_or(1.0);
    let pos = tray_rect.position.to_physical::<i32>(scale);
    let size = tray_rect.size.to_physical::<i32>(scale);
    if let Ok(win) = w.outer_size() {
        let (ww, wh) = (win.width as i32, win.height as i32);
        let gap = (6.0 * scale).round() as i32;
        let ideal_x = pos.x + size.width / 2 - ww / 2;
        let mut ideal_y = pos.y - wh - gap;
        if let Ok(Some(m)) = w.monitor_from_point(pos.x as f64, pos.y as f64) {
            let wa = m.work_area();
            let (left, top) = (wa.position.x, wa.position.y);
            let (right, bottom) = (left + wa.size.width as i32, top + wa.size.height as i32);
            if ideal_y < top {
                ideal_y = pos.y + size.height + gap;
            }
            let min_x = left + gap;
            let max_x = right - ww - gap;
            let x = if min_x <= max_x {
                ideal_x.clamp(min_x, max_x)
            } else if left <= right - ww {
                ideal_x.clamp(left, right - ww)
            } else {
                left
            };
            let y = if top <= bottom - wh { ideal_y.clamp(top, bottom - wh) } else { top };
            let _ = w.set_position(PhysicalPosition::new(x, y));
            return;
        }
        let _ = w.set_position(PhysicalPosition::new(ideal_x, ideal_y));
    }
}

#[cfg(test)]
mod tests {
    use super::{popover_recorder_exclude_id, resolve_popover_recording_exclude, should_apply_popover_affinity_now};

    #[test]
    fn 팝오버_녹화_제외_번호는_녹화_여부와_상관없이_고정된다() {
        // 녹화 시작·중 메뉴 열기로 목록이 바뀌면 도는 스트림 필터를 갈아 끼워 맥 오디오가 깨진다.
        assert_eq!(popover_recorder_exclude_id(false, Some(42)), Some(42));
        assert_eq!(popover_recorder_exclude_id(true, Some(42)), None);
        assert_eq!(popover_recorder_exclude_id(false, None), None);
    }

    #[test]
    fn 숨긴_팝오버는_녹화_제외를_해제하지_않고_띄울_때_맞춘다() {
        // 녹화 종료 시 숨긴 팝오버: 해제하지 않는다(흰 잔상 방지).
        assert!(!should_apply_popover_affinity_now(false, false, false));
        // 녹화 시작 시 숨긴 팝오버: 바꾸지 않는다(띄울 때 맞춘다).
        assert!(!should_apply_popover_affinity_now(false, false, true));
        // 녹화 중 띄우기 직전: 제외를 먼저 켠다.
        assert!(should_apply_popover_affinity_now(true, false, true));
        // 녹화 아닐 때 띄우기 직전: 해제는 띄운 뒤로 미룬다.
        assert!(!should_apply_popover_affinity_now(true, false, false));
        // 보이는 창은 언제든 맞춘다.
        assert!(should_apply_popover_affinity_now(false, true, false));
        assert!(should_apply_popover_affinity_now(true, true, false));
    }

    #[test]
    fn 팝오버_녹화_제외는_녹화중이면서_qa모드가_아닐때만_켜진다() {
        assert!(!resolve_popover_recording_exclude(false, false));
        assert!(!resolve_popover_recording_exclude(false, true));
        assert!(resolve_popover_recording_exclude(true, false));
        assert!(!resolve_popover_recording_exclude(true, true));
    }
}
