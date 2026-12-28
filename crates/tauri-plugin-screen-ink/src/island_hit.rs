//! 섬·프리뷰 카드·서식 막대의 투명 여백은 통과시키고, 덮개가 없을 때만 실제 본체/버튼이 입력을 받는다.
//! 모든 대상 창은 단일 적중 워커(`ink-hit-worker`)가 관리하며, 보이는 창이 있을 때만 30 Hz, 없으면 0 Hz 대기한다.
//! Windows/macOS 스타일 전환(`SetWindowLongW` + `SWP_FRAMECHANGED`)은 UI 스레드 단일 진입으로 직렬화한다.
//!
//! 순수 입력 수용·사각형 적중·폴링 간격 규칙은 `ink_app::presentation`에서 판정한다.

use ink_app::presentation::{
    accepts_input, contact_label, next_poll_interval, receives_next, HitBody as Body,
    HitOrigin as Origin, HitPayload, ParsedHitPayload, PollTarget,
};
use ink_domain::mode::Mode;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Listener, Manager, Runtime, WebviewWindow, WindowEvent};

// 맥에서는 CG 전역 포인트, Windows에서는 전역 물리 px를 창 안 논리 px로 바꾼다.
// 배치와 배율은 창을 표시하거나 옮길 때만 읽는다.
fn origin<R: Runtime>(w: &WebviewWindow<R>) -> Option<Origin> {
    #[cfg(target_os = "macos")]
    {
        let space = ink_platform_macos::space();
        let frame = ink_platform_macos::window::frame_phys(w.ns_window().ok()?, &space)?;
        let pt = space.rect_to_points(frame);
        Some(Origin {
            x: pt.x,
            y: pt.y,
            scale: 1.0,
        })
    }
    #[cfg(not(target_os = "macos"))]
    {
        let p = w.inner_position().ok()?;
        Some(Origin {
            x: p.x.into(),
            y: p.y.into(),
            scale: w.scale_factor().ok()?,
        })
    }
}

fn global_cursor_pos() -> Option<(f64, f64)> {
    #[cfg(target_os = "macos")]
    {
        Some(ink_platform_macos::display::cursor_pt())
    }
    #[cfg(windows)]
    {
        let p = ink_platform_windows::screen::cursor_pos();
        Some((p.x.into(), p.y.into()))
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        None
    }
}

fn cursor_for_window<R: Runtime>(
    _w: &WebviewWindow<R>,
    origin: Origin,
    global_cursor: Option<(f64, f64)>,
) -> Option<(f64, f64)> {
    if let Some((x, y)) = global_cursor {
        return Some(origin.local(x, y));
    }
    #[cfg(not(any(target_os = "macos", windows)))]
    {
        let p = _w.cursor_position().ok()?;
        return Some(origin.local(p.x, p.y));
    }
    #[cfg(any(target_os = "macos", windows))]
    {
        None
    }
}

fn pointer_button_down() -> bool {
    #[cfg(windows)]
    {
        ink_platform_windows::events::any_mouse_button_down()
    }
    #[cfg(target_os = "macos")]
    {
        #[link(name = "CoreGraphics", kind = "framework")]
        extern "C" {
            fn CGEventSourceButtonState(state_id: i32, button: u32) -> bool;
        }
        // SAFETY: 읽기 전용 CGEventSource 전역 마우스 버튼 상태 조회(CombinedSessionState = 0).
        unsafe {
            CGEventSourceButtonState(0, 0)
                || CGEventSourceButtonState(0, 1)
                || CGEventSourceButtonState(0, 2)
        }
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        false
    }
}

enum HubMsg<R: Runtime> {
    Register {
        #[cfg(windows)]
        contact_surface: Option<isize>,
        label: String,
        window: WebviewWindow<R>,
        stopped: Arc<AtomicBool>,
    },
    Body {
        label: String,
        payload: ParsedHitPayload,
    },
    Placement {
        label: String,
        origin: Option<Origin>,
    },
    Mode(Mode),
    Unregister {
        label: String,
    },
}

struct HitHub<R: Runtime> {
    tx: Sender<HubMsg<R>>,
}

static HUB_INIT_LOCK: Mutex<()> = Mutex::new(());

fn ensure_hit_hub<R: Runtime>(app: &AppHandle<R>) -> std::io::Result<Sender<HubMsg<R>>> {
    if let Some(hub) = app.try_state::<HitHub<R>>() {
        return Ok(hub.tx.clone());
    }
    let _guard = HUB_INIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(hub) = app.try_state::<HitHub<R>>() {
        return Ok(hub.tx.clone());
    }
    let (tx, rx) = mpsc::channel::<HubMsg<R>>();
    let initial_mode = app.state::<crate::Ink>().lock().mode();
    let app_handle = app.clone();
    std::thread::Builder::new()
        .name("ink-hit-worker".into())
        .spawn(move || run_hit_worker(app_handle, initial_mode, rx))?;
    app.manage(HitHub { tx: tx.clone() });
    Ok(tx)
}

struct WindowEntry<R: Runtime> {
    window: WebviewWindow<R>,
    #[cfg(windows)]
    contact_surface: Option<isize>,
    bodies: Vec<Body>,
    draw_buttons: bool,
    placement: Option<Origin>,
    receiving: bool,
    desired_ignore: Arc<AtomicBool>,
    apply_scheduled: Arc<AtomicBool>,
    apply_failed: Arc<AtomicBool>,
    stopped: Arc<AtomicBool>,
}

impl<R: Runtime> WindowEntry<R> {
    fn new(window: WebviewWindow<R>, stopped: Arc<AtomicBool>) -> Self {
        Self {
            window,
            #[cfg(windows)]
            contact_surface: None,
            bodies: Vec::new(),
            draw_buttons: false,
            placement: None,
            receiving: false,
            desired_ignore: Arc::new(AtomicBool::new(true)),
            apply_scheduled: Arc::new(AtomicBool::new(false)),
            apply_failed: Arc::new(AtomicBool::new(false)),
            stopped,
        }
    }

    fn poll_target(&self) -> PollTarget {
        PollTarget {
            has_placement: self.placement.is_some(),
            has_bodies: !self.bodies.is_empty(),
            draw_buttons: self.draw_buttons,
        }
    }
}

fn apply_ignore_on_main<R: Runtime>(w: &WebviewWindow<R>, ignore: bool) -> tauri::Result<()> {
    #[cfg(windows)]
    {
        let hwnd = w.hwnd()?.0 as isize;
        ink_platform_windows::events::set_window_click_through(hwnd, ignore)
            .map_err(|e| tauri::Error::Io(std::io::Error::other(e)))
    }
    #[cfg(not(windows))]
    {
        w.set_ignore_cursor_events(ignore)
    }
}

fn schedule_set_ignore<R: Runtime>(entry: &mut WindowEntry<R>, next_receiving: bool) {
    let changed = entry.receiving != next_receiving;
    let needs_retry = entry.apply_failed.load(Ordering::SeqCst);
    if !changed && !needs_retry {
        return;
    }
    entry.receiving = next_receiving;
    entry.desired_ignore.store(!next_receiving, Ordering::SeqCst);
    if entry.apply_scheduled.swap(true, Ordering::AcqRel) {
        return;
    }
    let window = entry.window.clone();
    #[cfg(windows)]
    let surface = entry.contact_surface;
    let desired = Arc::clone(&entry.desired_ignore);
    let scheduled = Arc::clone(&entry.apply_scheduled);
    let failed = Arc::clone(&entry.apply_failed);
    let stopped = Arc::clone(&entry.stopped);
    let scheduled_for_err = Arc::clone(&entry.apply_scheduled);
    let failed_for_err = Arc::clone(&entry.apply_failed);
    if let Err(e) = entry.window.app_handle().run_on_main_thread(move || {
        loop {
            scheduled.store(false, Ordering::SeqCst);
            if stopped.load(Ordering::SeqCst) {
                return;
            }
            let target = desired.load(Ordering::SeqCst);
            match apply_ignore_on_main(&window, target) {
                Ok(()) => {
                    failed.store(false, Ordering::SeqCst);
                    #[cfg(windows)]
                    if let Some(surface) = surface {
                        ink_platform_windows::contact_surface::owner_input_changed(surface);
                    }
                }
                Err(err) => {
                    failed.store(true, Ordering::SeqCst);
                    log::warn!("섬 창 마우스 입력 전환 실패: {err}");
                }
            }
            if desired.load(Ordering::SeqCst) == target || scheduled.swap(true, Ordering::AcqRel) {
                break;
            }
        }
    }) {
        scheduled_for_err.store(false, Ordering::SeqCst);
        failed_for_err.store(true, Ordering::SeqCst);
        log::warn!("섬 창 UI 스레드 전환 예약 실패: {e}");
    }
}

/// 맥의 비활성 패널은 웹뷰에 마우스 이동·이탈을 보내지 않고, 웹뷰는 옛 클릭 자리로 `mouseenter`를 만들어 낸다.
/// 카드가 그걸 믿으면 카운트다운이 멈춘 채 닫히지 않으므로, 여기서 읽은 실제 커서 안/밖을 카드에 알린다.
#[cfg(target_os = "macos")]
fn report_toast_hover<R: Runtime>(entry: &WindowEntry<R>, inside: bool) {
    use tauri::Emitter;
    if entry.receiving == inside || entry.window.label() != crate::CAPTURE_TOAST {
        return;
    }
    if let Err(e) = entry.window.emit_to(
        crate::CAPTURE_TOAST,
        crate::EVT_CAPTURE_TOAST_HOVER,
        serde_json::json!({ "inside": inside }),
    ) {
        log::warn!("카드 커서 안/밖 알림 실패: {e}");
    }
}

#[cfg(windows)]
fn place_contact_surface<R: Runtime>(entry: &WindowEntry<R>, mode: Mode) {
    let Some(surface) = entry.contact_surface else { return };
    let rects: Vec<_> = if entry.placement.is_some()
        && accepts_input(mode, entry.draw_buttons)
        && ink_platform_windows::contact_surface::has_digitizer()
    {
        entry
            .bodies
            .iter()
            .map(|b| ink_domain::geometry::LogicalRect {
                x: b.x,
                y: b.y,
                w: b.width,
                h: b.height,
            })
            .collect()
    } else {
        Vec::new()
    };
    let stopped = entry.stopped.clone();
    if let Err(e) = entry.window.run_on_main_thread(move || {
        if !stopped.load(Ordering::Acquire) {
            if let Err(e) = ink_platform_windows::contact_surface::place(surface, &rects) {
                log::warn!("접촉 영역 배치 실패: {e}");
            }
        }
    }) {
        log::warn!("접촉 영역 배치 예약 실패: {e}");
    }
}

fn apply_hub_msg<R: Runtime>(
    entries: &mut HashMap<String, WindowEntry<R>>,
    mode: &mut Mode,
    msg: HubMsg<R>,
) {
    match msg {
        HubMsg::Register {
            #[cfg(windows)]
            contact_surface,
            label,
            window,
            stopped,
        } => {
            let entry = WindowEntry::new(window, stopped);
            #[cfg(windows)]
            let entry = WindowEntry { contact_surface, ..entry };
            entries.insert(label, entry);
        }
        HubMsg::Body { label, payload } => {
            if let Some(entry) = entries.get_mut(&label) {
                entry.bodies = payload.rects;
                entry.draw_buttons = payload.draw_buttons;
                #[cfg(windows)]
                place_contact_surface(entry, *mode);
            }
        }
        HubMsg::Placement { label, origin } => {
            if let Some(entry) = entries.get_mut(&label) {
                entry.placement = origin;
                #[cfg(windows)]
                place_contact_surface(entry, *mode);
            }
        }
        HubMsg::Mode(next) => {
            #[cfg(windows)]
            for entry in entries.values() {
                if accepts_input(*mode, entry.draw_buttons) != accepts_input(next, entry.draw_buttons) {
                    place_contact_surface(entry, next);
                }
            }
            *mode = next;
        }
        HubMsg::Unregister { label } => {
            if let Some(entry) = entries.remove(&label) {
                entry.stopped.store(true, Ordering::SeqCst);
            }
        }
    }
}

fn run_hit_worker<R: Runtime>(_app: AppHandle<R>, mut mode: Mode, rx: mpsc::Receiver<HubMsg<R>>) {
    let mut entries: HashMap<String, WindowEntry<R>> = HashMap::new();
    loop {
        let interval = next_poll_interval(mode, entries.values().map(WindowEntry::poll_target));
        let first = match interval {
            Some(dur) => match rx.recv_timeout(dur) {
                Ok(msg) => Some(msg),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            },
            None => match rx.recv() {
                Ok(msg) => Some(msg),
                Err(_) => break,
            },
        };
        if let Some(msg) = first {
            apply_hub_msg(&mut entries, &mut mode, msg);
        }
        while let Ok(msg) = rx.try_recv() {
            apply_hub_msg(&mut entries, &mut mode, msg);
        }

        let any_polling = next_poll_interval(mode, entries.values().map(WindowEntry::poll_target)).is_some();
        let global_cursor = if any_polling { global_cursor_pos() } else { None };
        let pressed = if any_polling && matches!(mode, Mode::Draw { .. }) {
            pointer_button_down()
        } else {
            false
        };

        for entry in entries.values_mut() {
            if entry.stopped.load(Ordering::SeqCst) {
                continue;
            }
            let point = entry
                .placement
                .filter(|_| !entry.bodies.is_empty() && accepts_input(mode, entry.draw_buttons))
                .and_then(|p| cursor_for_window(&entry.window, p, global_cursor));
            let next_receiving = receives_next(
                cfg!(windows) && contact_label(entry.window.label()),
                mode,
                entry.draw_buttons,
                &entry.bodies,
                point,
                pressed,
                entry.receiving,
            );
            // 입력을 받기 시작하기 전에 알려, 카드가 첫 클릭보다 이 신호를 먼저 받게 한다.
            #[cfg(target_os = "macos")]
            report_toast_hover(entry, next_receiving);
            schedule_set_ignore(entry, next_receiving);
        }
    }
}

fn send_hub<R: Runtime>(app: &AppHandle<R>, msg: HubMsg<R>) {
    if let Some(hub) = app.try_state::<HitHub<R>>() {
        let _ = hub.tx.send(msg);
    }
}

pub fn shown<R: Runtime>(w: &WebviewWindow<R>) {
    send_hub(
        w.app_handle(),
        HubMsg::Placement {
            label: w.label().to_string(),
            origin: origin(w),
        },
    );
}

pub fn hidden<R: Runtime>(w: &WebviewWindow<R>) {
    send_hub(
        w.app_handle(),
        HubMsg::Placement {
            label: w.label().to_string(),
            origin: None,
        },
    );
}

pub fn mode<R: Runtime>(app: &AppHandle<R>, mode: Mode) {
    send_hub(app, HubMsg::Mode(mode));
}

pub fn install<R: Runtime>(w: &WebviewWindow<R>) -> tauri::Result<()> {
    install_for(w, "screen-ink://island-bounds")
}

pub fn install_for<R: Runtime>(w: &WebviewWindow<R>, bounds_event: &'static str) -> tauri::Result<()> {
    w.set_ignore_cursor_events(true)?;
    let tx = ensure_hit_hub(w.app_handle()).map_err(tauri::Error::Io)?;
    let label = w.label().to_string();
    let stopped = Arc::new(AtomicBool::new(false));

    #[cfg(windows)]
    let contact_surface = if contact_label(w.label()) {
        use tauri::Emitter;
        let window = w.clone();
        match ink_platform_windows::contact_surface::create(w.hwnd()?.0 as isize, move |phase, x, y| {
            let _ = window.emit_to(
                window.label(),
                "screen-ink://contact",
                serde_json::json!({ "phase": phase, "x": x, "y": y }),
            );
        }) {
            Ok(surface) => Some(surface),
            Err(err) => {
                log::warn!("첫 접촉 입력 창 준비 실패: {err}");
                None
            }
        }
    } else {
        None
    };
    let _ = tx.send(HubMsg::Register {
        #[cfg(windows)]
        contact_surface,
        label: label.clone(),
        window: w.clone(),
        stopped: Arc::clone(&stopped),
    });

    let body_tx = tx.clone();
    let body_label = label.clone();
    w.listen(bounds_event, move |event| {
        if let Ok(payload) = serde_json::from_str::<Option<HitPayload>>(event.payload()) {
            let parsed = payload.map(HitPayload::into_parsed).unwrap_or(ParsedHitPayload {
                rects: Vec::new(),
                draw_buttons: false,
            });
            let _ = body_tx.send(HubMsg::Body {
                label: body_label.clone(),
                payload: parsed,
            });
        }
    });

    let stopped_on_event = Arc::clone(&stopped);
    let window = w.clone();
    let destroy_tx = tx;
    let label_for_destroy = label;
    w.on_window_event(move |event| match event {
        WindowEvent::Moved(_) | WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }
            if window.is_visible().unwrap_or(false) =>
        {
            shown(&window)
        }
        WindowEvent::Destroyed => {
            stopped_on_event.store(true, Ordering::SeqCst);
            let _ = destroy_tx.send(HubMsg::Unregister {
                label: label_for_destroy.clone(),
            });
        }
        _ => {}
    });

    Ok(())
}
