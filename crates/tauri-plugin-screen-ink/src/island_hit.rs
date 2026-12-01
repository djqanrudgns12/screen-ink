//! 섬·프리뷰 카드의 투명 여백은 통과시키고, 덮개가 없을 때만 실제 본체가 입력을 받는다.
use ink_domain::mode::Mode;
use std::collections::HashMap;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Listener, Manager, Runtime, WebviewWindow, WindowEvent};

#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
struct Body {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(untagged)]
enum HitPayload {
    Multi(Vec<Body>),
    Single(Body),
}

impl HitPayload {
    fn into_vec(self) -> Vec<Body> {
        match self {
            Self::Multi(v) => v.into_iter().filter(|b| b.width > 0.0 && b.height > 0.0).collect(),
            Self::Single(b) => {
                if b.width > 0.0 && b.height > 0.0 {
                    vec![b]
                } else {
                    Vec::new()
                }
            }
        }
    }
}

fn accepts_input(mode: Mode) -> bool {
    matches!(mode, Mode::Idle | Mode::Recording { .. })
}

fn receives(mode: Mode, bodies: &[Body], cursor: Option<(f64, f64)>) -> bool {
    let Some((x, y)) = cursor else {
        return false;
    };
    if bodies.is_empty() || !accepts_input(mode) {
        return false;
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

/// API가 성공한 변경만 기억해, 같은 위치에서 틱마다 창 속성을 다시 쓰지 않는다.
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

fn cursor<R: Runtime>(_w: &WebviewWindow<R>, origin: Origin) -> Option<(f64, f64)> {
    #[cfg(target_os = "macos")]
    let (x, y) = ink_platform_macos::display::cursor_pt();
    #[cfg(windows)]
    let (x, y) = {
        let p = ink_platform_windows::screen::cursor_pos();
        (p.x.into(), p.y.into())
    };
    #[cfg(not(any(target_os = "macos", windows)))]
    let (x, y) = {
        let p = _w.cursor_position().ok()?;
        (p.x, p.y)
    };
    Some(origin.local(x, y))
}

enum Change {
    Body(Vec<Body>),
    Placement(Option<Origin>),
    Mode(Mode),
    Stop,
}

#[derive(Default)]
struct HitRegistry(Mutex<HashMap<String, Sender<Change>>>);

fn notify_window<R: Runtime>(app: &AppHandle<R>, label: &str, change: Change) {
    if let Some(reg) = app.try_state::<HitRegistry>() {
        if let Some(tx) = reg.0.lock().unwrap_or_else(|e| e.into_inner()).get(label).cloned() {
            let _ = tx.send(change);
        }
    }
}

pub fn shown<R: Runtime>(w: &WebviewWindow<R>) {
    notify_window(w.app_handle(), w.label(), Change::Placement(origin(w)));
}

pub fn hidden<R: Runtime>(w: &WebviewWindow<R>) {
    notify_window(w.app_handle(), w.label(), Change::Placement(None));
}

pub fn mode<R: Runtime>(app: &AppHandle<R>, mode: Mode) {
    if let Some(reg) = app.try_state::<HitRegistry>() {
        let txs: Vec<Sender<Change>> = reg.0.lock().unwrap_or_else(|e| e.into_inner()).values().cloned().collect();
        for tx in txs {
            let _ = tx.send(Change::Mode(mode));
        }
    }
}

#[cfg(not(windows))]
fn set_ignore<R: Runtime>(w: &WebviewWindow<R>, ignore: bool) -> tauri::Result<()> {
    w.set_ignore_cursor_events(ignore)
}

#[cfg(windows)]
fn set_ignore<R: Runtime>(w: &WebviewWindow<R>, ignore: bool) -> tauri::Result<()> {
    use windows::Win32::Foundation::{GetLastError, SetLastError, HWND, WIN32_ERROR};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowLongW, SetWindowLongW, GWL_EXSTYLE, WS_EX_TRANSPARENT,
    };

    // 섬은 SetWindowPos(SWP_NOACTIVATE)로 보인다. 생성 뒤 Tao의 표시 비트는 여전히 숨김이어서
    // set_ignore_cursor_events를 다시 부르면 Tao가 SW_HIDE까지 적용한다. 처음 설정한
    // WS_EX_LAYERED와 나머지 속성은 보존하고, 이 창의 클릭 통과 비트만 바꾼다.
    let hwnd = HWND(w.hwnd()?.0);
    unsafe {
        SetLastError(WIN32_ERROR(0));
        let style = GetWindowLongW(hwnd, GWL_EXSTYLE);
        if style == 0 && GetLastError().0 != 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        let bit = WS_EX_TRANSPARENT.0 as i32;
        SetLastError(WIN32_ERROR(0));
        if SetWindowLongW(hwnd, GWL_EXSTYLE, if ignore { style | bit } else { style & !bit }) == 0
            && GetLastError().0 != 0
        {
            return Err(std::io::Error::last_os_error().into());
        }
    }
    Ok(())
}

pub fn install<R: Runtime>(w: &WebviewWindow<R>) -> tauri::Result<()> {
    install_for(w, "screen-ink://island-bounds")
}

pub fn install_for<R: Runtime>(w: &WebviewWindow<R>, bounds_event: &'static str) -> tauri::Result<()> {
    w.set_ignore_cursor_events(true)?;
    let (tx, rx) = mpsc::channel();
    if w.app_handle().try_state::<HitRegistry>().is_none() {
        w.app_handle().manage(HitRegistry::default());
    }
    w.app_handle()
        .state::<HitRegistry>()
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(w.label().to_string(), tx.clone());
    let body_tx = tx.clone();
    w.listen(bounds_event, move |event| {
        if let Ok(payload) = serde_json::from_str::<Option<HitPayload>>(event.payload()) {
            let bodies = payload.map(HitPayload::into_vec).unwrap_or_default();
            let _ = body_tx.send(Change::Body(bodies));
        }
    });
    let stopped = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let stopped_on_event = stopped.clone();
    let window = w.clone();
    let app_for_destroy = w.app_handle().clone();
    let label_for_destroy = w.label().to_string();
    w.on_window_event(move |event| match event {
        WindowEvent::Moved(_) | WindowEvent::ScaleFactorChanged { .. }
            if window.is_visible().unwrap_or(false) =>
        {
            shown(&window)
        }
        WindowEvent::Destroyed => {
            stopped_on_event.store(true, std::sync::atomic::Ordering::SeqCst);
            if let Some(reg) = app_for_destroy.try_state::<HitRegistry>() {
                reg.0.lock().unwrap_or_else(|e| e.into_inner()).remove(&label_for_destroy);
            }
            let _ = tx.send(Change::Stop);
        }
        _ => {}
    });

    let thread_name = format!("{}-hit", w.label());
    let w = w.clone();
    let mut mode = w.state::<crate::Ink>().lock().mode();
    std::thread::Builder::new()
        .name(thread_name)
        .spawn(move || {
            let mut bodies: Vec<Body> = Vec::new();
            let mut placement = None;
            let mut receiving = false;
            loop {
                if stopped.load(std::sync::atomic::Ordering::SeqCst) {
                    break;
                }
                let polling = accepts_input(mode) && !bodies.is_empty() && placement.is_some();
                let change = if polling {
                    match rx.recv_timeout(Duration::from_millis(33)) {
                        Ok(change) => Some(change),
                        Err(RecvTimeoutError::Timeout) => None,
                        Err(RecvTimeoutError::Disconnected) => break,
                    }
                } else {
                    let Ok(change) = rx.recv() else { break };
                    Some(change)
                };
                match change {
                    Some(Change::Body(next)) => bodies = next,
                    Some(Change::Placement(next)) => placement = next,
                    Some(Change::Mode(next)) => mode = next,
                    Some(Change::Stop) => break,
                    None => {}
                }
                if stopped.load(std::sync::atomic::Ordering::SeqCst) {
                    break;
                }
                let point = placement
                    .filter(|_| !bodies.is_empty() && accepts_input(mode))
                    .and_then(|p| cursor(&w, p));
                if let Err(e) =
                    apply_change(&mut receiving, receives(mode, &bodies, point), |ignore| {
                        if stopped.load(std::sync::atomic::Ordering::SeqCst) {
                            return Ok(());
                        }
                        set_ignore(&w, ignore)
                    })
                {
                    log::warn!("섬 창 마우스 입력 전환 실패: {e}");
                }
            }
        })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ink_domain::snapshot::CaptureKind;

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
        assert_eq!(single.unwrap().into_vec().len(), 1);
        let null_payload: Option<HitPayload> = serde_json::from_str("null").unwrap();
        assert!(null_payload.is_none());
        let multi: Option<HitPayload> = serde_json::from_str(r#"[{"x":24,"y":24,"width":300,"height":38},{"x":40,"y":68,"width":220,"height":180}]"#).unwrap();
        let rects = multi.unwrap().into_vec();
        assert_eq!(rects.len(), 2);
        assert!(receives(Mode::Idle, &rects, Some((100.0, 40.0))));
        assert!(receives(Mode::Idle, &rects, Some((120.0, 150.0))));
        assert!(!receives(Mode::Idle, &rects, Some((350.0, 150.0))));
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
}
