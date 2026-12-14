//! 핀 끌어 옮기기(맥·Windows): OS 창 끌기(`start_dragging`) 대신 전역 커서를 읽어 창 왼쪽 위를 직접 옮긴다.
//!
//! OS 비의존 세션 세대·틱 판정은 `ink_domain::window_drag::pin`에 두고,
//! 이 모듈은 전역 커서·단추 조회와 네이티브 창 이동·종료 알림만 수행한다.

pub use ink_domain::window_drag::pin::PinDragSessions;
use tauri::{AppHandle, Manager, Runtime};

#[cfg(any(target_os = "macos", windows))]
use ink_domain::pin::PinDragAnchor;
#[cfg(any(target_os = "macos", windows))]
use ink_domain::window_drag::{
    pin::{decide, DragTick},
    MAX_DRAG, TICK,
};
#[cfg(any(target_os = "macos", windows))]
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
#[cfg(any(target_os = "macos", windows))]
use std::time::{Duration, Instant};

pub(crate) const DRAG_END_DOM_EVENT: &str = "ink-pin-drag-end";

fn drag_end_script(id: u64) -> String {
    format!("window.dispatchEvent(new CustomEvent('{DRAG_END_DOM_EVENT}',{{detail:{{id:{id}}}}}));")
}

fn notify_pin_drag_ended<R: Runtime>(win: &tauri::WebviewWindow<R>, id: u64) {
    let script = drag_end_script(id);
    if let Err(e) = win.eval(&script) {
        log::debug!("pin {id} drag-end notify failed: {e}");
    }
}

fn finish_session_and_notify(
    drags: &PinDragSessions,
    id: u64,
    gen: Option<u64>,
    on_rust_end: impl FnOnce(u64),
) -> bool {
    if !drags.finish(id, gen) {
        return false;
    }
    if gen.is_some() {
        on_rust_end(id);
    }
    true
}

/// 플랫폼 창·커서 도우미(맥: CG 전역 포인트, Windows: 물리 px — 한 끌기 안에서는 같은 좌표계만 쓴다).
#[cfg(target_os = "macos")]
mod host {
    use tauri::{Runtime, WebviewWindow};

    pub(super) fn frame<R: Runtime>(win: &WebviewWindow<R>) -> Option<((f64, f64), (f64, f64))> {
        let ns = win.ns_window().ok()?;
        let f = ink_platform_macos::window::frame_logical(ns)?;
        Some(((f.x, f.y), (f.w, f.h)))
    }

    pub(super) fn cursor() -> (f64, f64) {
        ink_platform_macos::display::cursor_pt()
    }

    pub(super) fn button_down() -> bool {
        ink_platform_macos::display::left_button_down()
    }

    pub(super) fn snap(p: (f64, f64)) -> (f64, f64) {
        p
    }

    pub(super) fn move_to<R: Runtime>(win: &WebviewWindow<R>, origin: (f64, f64)) -> bool {
        win.ns_window()
            .is_ok_and(|ns| ink_platform_macos::window::move_top_left_logical(ns, origin.0, origin.1))
    }
}

#[cfg(windows)]
mod host {
    use tauri::{Runtime, WebviewWindow};

    pub(super) fn frame<R: Runtime>(win: &WebviewWindow<R>) -> Option<((f64, f64), (f64, f64))> {
        let pos = win.outer_position().ok()?;
        let size = win.outer_size().ok()?;
        Some(((pos.x as f64, pos.y as f64), (size.width as f64, size.height as f64)))
    }

    pub(super) fn cursor() -> (f64, f64) {
        let p = ink_platform_windows::screen::cursor_pos();
        (p.x as f64, p.y as f64)
    }

    pub(super) fn button_down() -> bool {
        ink_platform_windows::events::primary_button_down()
    }

    pub(super) fn snap(p: (f64, f64)) -> (f64, f64) {
        (p.0.round(), p.1.round())
    }

    pub(super) fn move_to<R: Runtime>(win: &WebviewWindow<R>, origin: (f64, f64)) -> bool {
        win.hwnd()
            .is_ok_and(|h| ink_platform_windows::events::move_window_to(h.0 as isize, origin.0 as i32, origin.1 as i32))
    }
}

/// 메인 스레드: 핀 끌기를 시작한다. 주 단추가 이미 떼어졌으면(빠른 클릭·늦게 도착한 요청) 시작하지 않는다.
#[cfg(any(target_os = "macos", windows))]
pub(crate) fn start<R: Runtime>(app: &AppHandle<R>, id: u64) -> Result<(), String> {
    let store = app.state::<crate::pins::PinStore>().inner().clone();
    if store.get(id).is_none() {
        return Ok(());
    }
    let Some(win) = app.get_webview_window(&crate::pins::label(id)) else {
        return Ok(());
    };
    if !host::button_down() {
        log::debug!("pin {id} drag skipped: primary button already released");
        notify_pin_drag_ended(&win, id);
        return Ok(());
    }
    let Some((origin, size)) = host::frame(&win) else {
        notify_pin_drag_ended(&win, id);
        return Err("pin frame unavailable".into());
    };
    let anchor = PinDragAnchor { origin, size, cursor: host::cursor() };
    let gen = store.drags.begin(id, anchor, Instant::now());
    crate::pin_toolbar::on_pin_move_or_resize_start(app, id);
    spawn_ticker(app, store, id, gen);
    Ok(())
}

/// 메인 스레드에 틱을 하나씩만 넘기는 작업 스레드(앞 틱이 메인 스레드에서 끝나야 다음 틱).
#[cfg(any(target_os = "macos", windows))]
fn spawn_ticker<R: Runtime>(app: &AppHandle<R>, store: crate::pins::PinStore, id: u64, gen: u64) {
    let busy = Arc::new(AtomicBool::new(false));
    let thread_store = store;
    let thread_app = app.clone();
    let spawned = std::thread::Builder::new().name("ink-pin-drag".into()).spawn(move || loop {
        std::thread::sleep(TICK);
        let Some(session) = thread_store.drags.get(id, gen) else { break };
        if session.started.elapsed() >= MAX_DRAG + Duration::from_secs(2) {
            thread_store.drags.finish(id, Some(gen));
            break;
        }
        if busy.swap(true, Ordering::AcqRel) {
            continue;
        }
        let busy_tick = busy.clone();
        let h = thread_app.clone();
        if thread_app
            .run_on_main_thread(move || {
                tick(&h, id, gen);
                busy_tick.store(false, Ordering::Release);
            })
            .is_err()
        {
            thread_store.drags.finish(id, Some(gen));
            break;
        }
    });
    if let Err(e) = spawned {
        log::warn!("pin {id} drag ticker: {e}");
        end(app, id, Some(gen));
    }
}

/// 메인 스레드 틱: 단추를 뗐으면 끝내고, 아니면 잡은 자리를 지키며 커서 자리로 창을 옮긴다.
#[cfg(any(target_os = "macos", windows))]
fn tick<R: Runtime>(app: &AppHandle<R>, id: u64, gen: u64) {
    let store = app.state::<crate::pins::PinStore>();
    let Some(session) = store.drags.get(id, gen) else { return };
    let Some(win) = app.get_webview_window(&crate::pins::label(id)) else {
        store.drags.finish(id, Some(gen));
        return;
    };
    let now = Instant::now();
    match decide(&session, host::button_down(), now) {
        DragTick::End => end(app, id, Some(gen)),
        DragTick::Follow => {
            let size = host::frame(&win).map_or(session.anchor.size, |(_, s)| s);
            let Some(origin) = session.anchor.origin_at(host::cursor(), size).map(host::snap) else { return };
            if store.drags.advance(id, gen, origin) && !host::move_to(&win, origin) {
                log::debug!("pin {id} drag move failed");
            }
        }
    }
}

/// 메인 스레드: 끌기를 끝내고 최종 자리를 저장한 뒤 서식 툴바를 바로 다시 붙인다.
pub(crate) fn end<R: Runtime>(app: &AppHandle<R>, id: u64, gen: Option<u64>) {
    let store = app.state::<crate::pins::PinStore>();
    let win = app.get_webview_window(&crate::pins::label(id));
    if !finish_session_and_notify(&store.drags, id, gen, |pin_id| {
        if let Some(w) = win.as_ref() {
            notify_pin_drag_ended(w, pin_id);
        }
    }) {
        return;
    }
    if let Some(w) = win.as_ref() {
        if let Some(r) = crate::pins::current_window_rect(w) {
            store.set_rect(id, r);
        }
    }
    crate::pin_toolbar::on_pin_resize_end(app, id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use ink_domain::pin::PinDragAnchor;
    use std::time::Instant;

    fn anchor() -> PinDragAnchor {
        PinDragAnchor { origin: (10.0, 20.0), size: (100.0, 50.0), cursor: (30.0, 40.0) }
    }

    #[test]
    fn rust_주도_종료는_화면_알림을_한번만_보내고_화면_종료는_중복알림을_보내지_않는다() {
        let s = PinDragSessions::default();
        let t0 = Instant::now();
        let g1 = s.begin(7, anchor(), t0);
        let mut notified = Vec::new();
        assert!(finish_session_and_notify(&s, 7, Some(g1), |id| notified.push(id)));
        assert_eq!(notified, vec![7]);
        assert!(!finish_session_and_notify(&s, 7, Some(g1), |id| notified.push(id)));
        assert_eq!(notified, vec![7]);

        let _g2 = s.begin(8, anchor(), t0);
        let mut notified2 = Vec::new();
        assert!(finish_session_and_notify(&s, 8, None, |id| notified2.push(id)));
        assert!(notified2.is_empty());

        let script = drag_end_script(7);
        assert!(script.contains(DRAG_END_DOM_EVENT));
        assert!(script.contains("detail:{id:7}"));
    }
}
