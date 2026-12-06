//! 섬·프리뷰 카드·서식 막대의 투명 여백은 통과시키고, 덮개가 없을 때만 실제 본체/버튼이 입력을 받는다.
//! 모든 대상 창은 단일 적중 워커(`ink-hit-worker`)가 관리하며, 보이는 창이 있을 때만 30 Hz, 없으면 0 Hz 대기한다.
//! Windows/macOS 스타일 전환(`SetWindowLongW` + `SWP_FRAMECHANGED`)은 UI 스레드 단일 진입으로 직렬화한다.
use ink_domain::mode::Mode;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Listener, Manager, Runtime, WebviewWindow, WindowEvent};

#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
struct Body {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

#[derive(Clone, Debug, PartialEq)]
struct ParsedHitPayload {
    rects: Vec<Body>,
    draw_buttons: bool,
}

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(untagged)]
enum HitPayload {
    Typed {
        rects: Vec<Body>,
        #[serde(default)]
        draw_buttons: bool,
    },
    Multi(Vec<Body>),
    Single(Body),
}

impl HitPayload {
    fn into_parsed(self) -> ParsedHitPayload {
        let filter_positive = |v: Vec<Body>| -> Vec<Body> {
            v.into_iter()
                .filter(|b| b.width > 0.0 && b.height > 0.0)
                .collect()
        };
        match self {
            Self::Typed { rects, draw_buttons } => ParsedHitPayload {
                rects: filter_positive(rects),
                draw_buttons,
            },
            Self::Multi(v) => ParsedHitPayload {
                rects: filter_positive(v),
                draw_buttons: false,
            },
            Self::Single(b) => ParsedHitPayload {
                rects: if b.width > 0.0 && b.height > 0.0 {
                    vec![b]
                } else {
                    Vec::new()
                },
                draw_buttons: false,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PollTarget {
    has_placement: bool,
    has_bodies: bool,
    draw_buttons: bool,
}

fn accepts_input(mode: Mode, draw_buttons: bool) -> bool {
    match mode {
        Mode::Idle | Mode::Recording { .. } => true,
        Mode::Draw { .. } => draw_buttons,
        _ => false,
    }
}

fn receives_next(
    exact_bounds: bool,
    mode: Mode,
    draw_buttons: bool,
    bodies: &[Body],
    cursor: Option<(f64, f64)>,
    pointer_pressed: bool,
    currently_receiving: bool,
) -> bool {
    let Some((x, y)) = cursor else {
        return false;
    };
    if bodies.is_empty() || !accepts_input(mode, draw_buttons) {
        return false;
    }
    // 판서 획 끌기 중에는 섬 버튼 사각형을 지나가도 통과를 유지해 캔버스 포인터가 끊기지 않게 한다.
    if matches!(mode, Mode::Draw { .. }) && pointer_pressed && !currently_receiving {
        return false;
    }
    hover_hits(exact_bounds, bodies, x, y)
}

fn contact_label(label: &str) -> bool {
    matches!(label, crate::ISLAND | crate::CAPTURE_TOAST)
}

fn hover_hits(exact_bounds: bool, bodies: &[Body], x: f64, y: f64) -> bool {
    // 접촉 창 바깥에서 소유 웹뷰가 마우스를 받으면 그림자를 눌러도 아래 창에 닿지 않는다.
    if exact_bounds {
        return bodies
            .iter()
            .any(|b| (b.x..b.x + b.width).contains(&x) && (b.y..b.y + b.height).contains(&y));
    }
    const MARGIN: f64 = 2.0;
    bodies.iter().any(|b| {
        b.width > 0.0
            && b.height > 0.0
            && x >= b.x - MARGIN
            && x <= b.x + b.width + MARGIN
            && y >= b.y - MARGIN
            && y <= b.y + b.height + MARGIN
    })
}

#[cfg(test)]
fn receives(mode: Mode, bodies: &[Body], cursor: Option<(f64, f64)>) -> bool {
    receives_next(false, mode, false, bodies, cursor, false, false)
}

fn next_poll_interval(mode: Mode, targets: impl IntoIterator<Item = PollTarget>) -> Option<Duration> {
    if targets
        .into_iter()
        .any(|t| t.has_placement && t.has_bodies && accepts_input(mode, t.draw_buttons))
    {
        Some(Duration::from_millis(33))
    } else {
        None
    }
}

/// API가 성공한 변경만 기억해, 같은 위치에서 틱마다 창 속성을 다시 쓰지 않는다.
#[cfg(test)]
fn apply_change<E>(
    applied: &mut bool,
    next: bool,
    set: impl FnOnce(bool) -> Result<(), E>,
) -> Result<(), E> {
    if *applied != next {
        set(!next)?;
        *applied = next;
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct Origin {
    x: f64,
    y: f64,
    scale: f64,
}

impl Origin {
    fn local(self, x: f64, y: f64) -> (f64, f64) {
        ((x - self.x) / self.scale, (y - self.y) / self.scale)
    }
}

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

#[cfg(windows)]
fn place_contact_surface<R: Runtime>(entry: &WindowEntry<R>, mode: Mode) {
    let Some(surface) = entry.contact_surface else { return };
    let rects: Vec<_> = if entry.placement.is_some() && accepts_input(mode, entry.draw_buttons)
        && ink_platform_windows::contact_surface::has_digitizer()
    {
        entry.bodies.iter().map(|b| ink_domain::geometry::LogicalRect {
            x: b.x, y: b.y, w: b.width, h: b.height,
        }).collect()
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
            let _ = window.emit_to(window.label(), "screen-ink://contact", serde_json::json!({ "phase": phase, "x": x, "y": y }));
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

#[cfg(test)]
mod tests {
    use super::*;
    use ink_domain::snapshot::CaptureKind;

    #[test]
    fn 접촉_창_그림자에서_마우스를_받지_않는다() {
        let card = [Body {
            x: 10.0,
            y: 10.0,
            width: 80.0,
            height: 32.0,
        }];
        for label in [crate::ISLAND, crate::CAPTURE_TOAST] {
            assert!(hover_hits(contact_label(label), &card, 10.0, 10.0));
            for (x, y) in [(9.0, 20.0), (50.0, 9.0), (90.0, 20.0), (50.0, 42.0)] {
                assert!(
                    !hover_hits(contact_label(label), &card, x, y),
                    "{label} ({x}, {y})"
                );
            }
        }
    }

    #[test]
    fn body_margin_and_mode() {
        let body = [Body {
            x: 152.5,
            y: 14.0,
            width: 319.0,
            height: 66.0,
        }];
        for mode in [Mode::Idle, Mode::Recording { started_ms: 1 }] {
            for cursor in [(150.5, 12.0), (300.0, 40.0), (473.5, 82.0)] {
                assert!(receives(mode, &body, Some(cursor)));
            }
            for cursor in [(150.4, 40.0), (300.0, 11.9), (473.6, 40.0), (300.0, 82.1)] {
                assert!(!receives(mode, &body, Some(cursor)), "{cursor:?}");
            }
            assert!(!receives(mode, &[], Some((300.0, 40.0))));
            assert!(!receives(mode, &body, None));
        }
        for mode in [
            Mode::Capture {
                session: 1,
                kind: CaptureKind::Region,
                started_ms: 1,
            },
            Mode::Draw {
                session: 2,
                board: false,
                monitor_id: 0,
                started_ms: 2,
                zoom_linked: false,
            },
            Mode::Draw {
                session: 3,
                board: true,
                monitor_id: 0,
                started_ms: 3,
                zoom_linked: false,
            },
            Mode::LiveZoom {
                session: 4,
                monitor_id: 0,
                started_ms: 4,
            },
        ] {
            assert!(!receives(mode, &body, Some((300.0, 40.0))));
        }
    }

    #[test]
    fn multi_rect_hit_and_json_compat() {
        let single: Option<HitPayload> = serde_json::from_str(r#"{"x":10,"y":20,"width":100,"height":40}"#).unwrap();
        let parsed_single = single.unwrap().into_parsed();
        assert_eq!(parsed_single.rects.len(), 1);
        assert!(!parsed_single.draw_buttons);
        let null_payload: Option<HitPayload> = serde_json::from_str("null").unwrap();
        assert!(null_payload.is_none());
        let multi: Option<HitPayload> = serde_json::from_str(r#"[{"x":24,"y":24,"width":300,"height":38},{"x":40,"y":68,"width":220,"height":180}]"#).unwrap();
        let parsed_multi = multi.unwrap().into_parsed();
        assert_eq!(parsed_multi.rects.len(), 2);
        assert!(!parsed_multi.draw_buttons);
        assert!(receives(Mode::Idle, &parsed_multi.rects, Some((100.0, 40.0))));
        assert!(receives(Mode::Idle, &parsed_multi.rects, Some((120.0, 150.0))));
        assert!(!receives(Mode::Idle, &parsed_multi.rects, Some((350.0, 150.0))));
    }

    #[test]
    fn typed_hit_payload_json_compat() {
        let typed: Option<HitPayload> =
            serde_json::from_str(r#"{"rects":[{"x":310,"y":22,"width":76,"height":32}],"draw_buttons":true}"#).unwrap();
        let parsed = typed.unwrap().into_parsed();
        assert!(parsed.draw_buttons);
        assert_eq!(
            parsed.rects,
            vec![Body {
                x: 310.0,
                y: 22.0,
                width: 76.0,
                height: 32.0,
            }]
        );

        let typed_false: Option<HitPayload> =
            serde_json::from_str(r#"{"rects":[{"x":10,"y":10,"width":0,"height":20}]}"#).unwrap();
        let parsed_false = typed_false.unwrap().into_parsed();
        assert!(!parsed_false.draw_buttons);
        assert!(parsed_false.rects.is_empty());
    }

    #[test]
    fn only_changes_reach_window_and_failed_transition_is_retried() {
        let mut applied = false;
        let mut calls = Vec::new();
        for next in [false, true, true, false, false, true] {
            apply_change(&mut applied, next, |ignore| {
                calls.push(ignore);
                Ok::<_, ()>(())
            })
            .unwrap();
        }
        assert_eq!(calls, [false, true, false]);
        assert_eq!(
            apply_change(&mut applied, false, |_| Err("실패")),
            Err("실패")
        );
        assert!(applied);
        apply_change(&mut applied, false, |ignore| {
            assert!(ignore);
            Ok::<_, ()>(())
        })
        .unwrap();
        assert!(!applied);
    }

    #[test]
    fn mixed_scale_and_negative_monitor_origin() {
        let origin = Origin {
            x: -1200.0,
            y: -200.0,
            scale: 1.5,
        };
        assert_eq!(origin.local(-750.0, -140.0), (300.0, 40.0));
    }

    #[test]
    fn island_hit_draw_action_button_receives_click() {
        let btn = [Body {
            x: 320.0,
            y: 20.0,
            width: 72.0,
            height: 32.0,
        }];
        for mode in [
            Mode::Draw {
                session: 1,
                board: false,
                monitor_id: 0,
                started_ms: 1,
                zoom_linked: false,
            },
            Mode::Draw {
                session: 2,
                board: true,
                monitor_id: 0,
                started_ms: 2,
                zoom_linked: false,
            },
        ] {
            // draw_buttons=false면 버튼 사각형 위여도 통과(레이스 차단)
            assert!(!receives_next(
                true,
                mode,
                false,
                &btn,
                Some((350.0, 35.0)),
                false,
                false
            ));

            // draw_buttons=true면 버튼 안 10회 연속 클릭 수신
            for _ in 0..10 {
                assert!(receives_next(
                    true,
                    mode,
                    true,
                    &btn,
                    Some((350.0, 35.0)),
                    false,
                    false
                ));
                assert!(receives_next(
                    true,
                    mode,
                    true,
                    &btn,
                    Some((350.0, 35.0)),
                    true,
                    true
                ));
            }
            // 버튼 밖(섬 텍스트 영역 등)은 통과
            assert!(!receives_next(
                true,
                mode,
                true,
                &btn,
                Some((200.0, 35.0)),
                false,
                false
            ));
            // 끌기 중(pointer_pressed=true, currently_receiving=false) 버튼 위로 진입하면 통과 유지
            assert!(!receives_next(
                true,
                mode,
                true,
                &btn,
                Some((350.0, 35.0)),
                true,
                false
            ));
            // 끌기 종료 후 정지하면 입력 허용
            assert!(receives_next(
                true,
                mode,
                true,
                &btn,
                Some((350.0, 35.0)),
                false,
                false
            ));
            // 버튼 사라지면 통과
            assert!(!receives_next(
                true,
                mode,
                true,
                &[],
                Some((350.0, 35.0)),
                false,
                false
            ));
        }
    }

    #[test]
    fn single_hit_worker_poll_interval() {
        let draw_mode = Mode::Draw {
            session: 1,
            board: false,
            monitor_id: 0,
            started_ms: 1,
            zoom_linked: false,
        };
        // 등록 창 0개 → 0 Hz
        assert_eq!(next_poll_interval(Mode::Idle, []), None);
        // 창 3개 모두 숨김(has_placement=false) → 0 Hz
        assert_eq!(
            next_poll_interval(
                Mode::Idle,
                [
                    PollTarget { has_placement: false, has_bodies: true, draw_buttons: false },
                    PollTarget { has_placement: false, has_bodies: true, draw_buttons: false },
                    PollTarget { has_placement: false, has_bodies: true, draw_buttons: false },
                ]
            ),
            None
        );
        // 판서 중 버튼 없음 → 0 Hz
        assert_eq!(
            next_poll_interval(
                draw_mode,
                [PollTarget { has_placement: true, has_bodies: true, draw_buttons: false }]
            ),
            None
        );
        // 판서 중 버튼 표시 → 30 Hz (33ms)
        assert_eq!(
            next_poll_interval(
                draw_mode,
                [PollTarget { has_placement: true, has_bodies: true, draw_buttons: true }]
            ),
            Some(Duration::from_millis(33))
        );
        // Idle 중 1개라도 보이면 30 Hz, 숨기면 0 Hz
        assert_eq!(
            next_poll_interval(
                Mode::Idle,
                [
                    PollTarget { has_placement: false, has_bodies: false, draw_buttons: false },
                    PollTarget { has_placement: true, has_bodies: true, draw_buttons: false },
                    PollTarget { has_placement: false, has_bodies: true, draw_buttons: false },
                ]
            ),
            Some(Duration::from_millis(33))
        );
    }

    #[test]
    fn e2e_05_l0_draw_island_buttons_and_drag_passthrough() {
        let mode = Mode::Draw {
            session: 7,
            board: false,
            monitor_id: 0,
            started_ms: 100,
            zoom_linked: false,
        };
        let btn = [Body {
            x: 340.0,
            y: 24.0,
            width: 80.0,
            height: 30.0,
        }];
        // 끌기 중 버튼 영역을 가로질러도 10/10 통과 유지
        let mut receiving = false;
        for step in 0..10 {
            let x = 330.0 + f64::from(step) * 8.0;
            receiving = receives_next(true, mode, true, &btn, Some((x, 38.0)), true, receiving);
            assert!(!receiving, "끌기 중 step={step}에서 포인터 통과가 끊기면 안 된다");
        }
        // 버튼 안 10/10 클릭 수신
        let mut clicked = 0;
        for _ in 0..10 {
            let hovered = receives_next(true, mode, true, &btn, Some((380.0, 38.0)), false, false);
            let down = receives_next(true, mode, true, &btn, Some((380.0, 38.0)), true, hovered);
            if hovered && down {
                clicked += 1;
            }
        }
        assert_eq!(clicked, 10);
        // 버튼 밖 10/10 통과
        for step in 0..10 {
            let x = 100.0 + f64::from(step) * 20.0;
            assert!(!receives_next(
                true,
                mode,
                true,
                &btn,
                Some((x, 38.0)),
                false,
                false
            ));
        }
    }
}
