//! 핀 끌어 옮기기(맥·Windows): OS 창 끌기(`start_dragging`) 대신 전역 커서를 읽어 창 왼쪽 위를 직접 옮긴다.
//!
//! 근본 원인(맥 실기 로그 `Cannot drag the window: currentEvent type is NSEventType(6), expected LeftMouseDown`):
//! 핀 화면은 클릭·더블클릭을 살리려고 3px 움직인 뒤에야 비동기 IPC(`pin_action("drag")`)로 끌기를 요청한다. 요청이
//! 메인 스레드에 닿을 때는 마우스 누름 사건 처리가 이미 끝나 `NSApp.currentEvent`가 LeftMouseDragged(6)라, 패치된 tao
//! `drag_window`(누름 사건만 허용)가 거부해 핀이 전혀 움직이지 않았다. Windows의 tao 끌기도 `PostMessage(WM_NCLBUTTONDOWN)`로
//! OS 이동 루프에 들어가는데, 단추를 이미 뗀 뒤(빠른 끌기) 도착하면 이동 루프가 시작되지 않아 tao `dragging` 깃발이
//! 풀리지 않거나(그 창의 다음 끌기가 모두 무시됨) 창이 커서에 붙을 수 있다.
//!
//! 여기서는 끌기 시작 때 (창 원점·크기·커서)를 기준점으로 잡고, 작업 스레드가 약 120 Hz로 메인 스레드에 틱을 하나씩만
//! (앞 틱이 끝나야 다음 틱) 넘겨 커서 자리로 창을 옮긴다. 주 단추를 떼거나 화면의 pointerup(`dragEnd`)이 오면 끝낸다.
//! 틱마다 IPC·WebView 왕복이 없어 창이 커서를 바로 따라가고, 단추를 이미 뗐으면 아예 시작하지 않는다.

use ink_domain::pin::PinDragAnchor;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, Runtime};

/// 틱 간격(약 120 Hz — ProMotion 화면에서도 커서를 바로 따라간다).
#[cfg(any(target_os = "macos", windows))]
const TICK: Duration = Duration::from_millis(8);
/// 단추 상태를 끝내 못 읽거나 움직임이 없을 때도 끌기가 끝나도록 하는 안전 상한.
const MAX_DRAG: Duration = Duration::from_secs(30);
pub(crate) const DRAG_END_DOM_EVENT: &str = "ink-pin-drag-end";

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DragSession {
    pub gen: u64,
    pub anchor: PinDragAnchor,
    pub last: Option<(f64, f64)>,
    pub started: Instant,
}

/// 핀별 끌기 진행 상태(`PinStore`가 들고 있어 핀이 닫히면 같이 끝난다).
#[derive(Clone, Default)]
pub struct PinDragSessions {
    inner: Arc<Mutex<HashMap<u64, DragSession>>>,
    next_gen: Arc<AtomicU64>,
}

impl PinDragSessions {
    fn lock(&self) -> MutexGuard<'_, HashMap<u64, DragSession>> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 새 끌기를 연다(같은 핀의 이전 끌기는 대체). 돌려주는 세대로 늦게 도착한 틱을 걸러낸다.
    pub(crate) fn begin(&self, id: u64, anchor: PinDragAnchor, now: Instant) -> u64 {
        let gen = self.next_gen.fetch_add(1, Ordering::SeqCst) + 1;
        self.lock().insert(
            id,
            DragSession {
                gen,
                anchor,
                last: None,
                started: now,
            },
        );
        gen
    }

    pub(crate) fn get(&self, id: u64, gen: u64) -> Option<DragSession> {
        self.lock().get(&id).copied().filter(|s| s.gen == gen)
    }

    /// 새 원점이 지난 틱과 다를 때만 기록하고 true(같은 자리면 창을 다시 옮기지 않는다).
    pub(crate) fn advance(&self, id: u64, gen: u64, origin: (f64, f64)) -> bool {
        let mut g = self.lock();
        let Some(s) = g.get_mut(&id).filter(|s| s.gen == gen) else { return false };
        let same = s.last.is_some_and(|l| (l.0 - origin.0).abs() < 0.01 && (l.1 - origin.1).abs() < 0.01);
        if same {
            return false;
        }
        s.last = Some(origin);
        true
    }

    /// 끌기를 끝낸다. `gen`이 있으면 그 세대일 때만. 실제로 끝냈으면 true.
    pub(crate) fn finish(&self, id: u64, gen: Option<u64>) -> bool {
        let mut g = self.lock();
        let matches = match (g.get(&id), gen) {
            (Some(_), None) => true,
            (Some(s), Some(want)) => s.gen == want,
            (None, _) => false,
        };
        if matches {
            g.remove(&id);
            true
        } else {
            false
        }
    }

    pub(crate) fn is_dragging(&self, id: u64) -> bool {
        self.lock().contains_key(&id)
    }
}

/// 틱 하나에서 할 일.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum DragTick {
    Follow,
    End,
}

/// 주 단추(실제 OS 버튼 상태)가 떼어졌거나 안전 상한(30초)을 넘으면 끝, 아니면 커서를 따라간다.
/// 버튼을 누른 채 잠시 멈춰도 끌기를 끊지 않는다.
pub(crate) fn decide(session: &DragSession, button_down: bool, now: Instant) -> DragTick {
    if !button_down || now.saturating_duration_since(session.started) >= MAX_DRAG {
        DragTick::End
    } else {
        DragTick::Follow
    }
}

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
    use std::sync::atomic::AtomicBool;
    let busy = Arc::new(AtomicBool::new(false));
    let thread_store = store;
    let thread_app = app.clone();
    let spawned = std::thread::Builder::new().name("ink-pin-drag".into()).spawn(move || loop {
        std::thread::sleep(TICK);
        let Some(session) = thread_store.drags.get(id, gen) else { break };
        // 메인 스레드가 끝내 틱을 못 돌리는 경우(앱 종료 중)에도 스레드가 남지 않게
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

/// 메인 스레드: 끌기를 끝내고 최종 자리를 저장한 뒤 서식 툴바를 바로 다시 붙인다(진행 중인 끌기가 없으면 아무 일도 없음).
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

    fn anchor() -> PinDragAnchor {
        PinDragAnchor { origin: (10.0, 20.0), size: (100.0, 50.0), cursor: (30.0, 40.0) }
    }

    #[test]
    fn 끌기_세대가_늦은_틱과_이전_끌기를_걸러낸다() {
        let s = PinDragSessions::default();
        let t0 = Instant::now();
        let g1 = s.begin(7, anchor(), t0);
        assert!(s.is_dragging(7));
        assert!(s.get(7, g1).is_some());
        // 같은 핀을 다시 잡으면 이전 세대의 틱·끝내기는 무시된다
        let g2 = s.begin(7, anchor(), t0);
        assert_ne!(g1, g2);
        assert!(s.get(7, g1).is_none());
        assert!(!s.advance(7, g1, (1.0, 1.0)));
        assert!(!s.finish(7, Some(g1)));
        assert!(s.is_dragging(7));
        // 같은 자리는 다시 옮기지 않는다
        assert!(s.advance(7, g2, (5.0, 6.0)));
        assert!(!s.advance(7, g2, (5.0, 6.0)));
        assert!(s.advance(7, g2, (5.5, 6.0)));
        // 화면 pointerup(dragEnd)은 세대 없이 끝낸다
        assert!(s.finish(7, None));
        assert!(!s.is_dragging(7));
        assert!(!s.finish(7, None));
    }

    #[test]
    fn 단추를_떼거나_상한을_넘으면_끝난다() {
        let t0 = Instant::now();
        let session = DragSession { gen: 1, anchor: anchor(), last: None, started: t0 };
        assert_eq!(decide(&session, true, t0 + Duration::from_millis(16)), DragTick::Follow);
        assert_eq!(decide(&session, false, t0 + Duration::from_millis(16)), DragTick::End);
        assert_eq!(decide(&session, true, t0 + MAX_DRAG), DragTick::End);
        // 시계가 뒤로 가도(시작보다 이른 now) 끝으로 오판하지 않는다
        let later = DragSession { started: t0 + Duration::from_secs(5), ..session };
        assert_eq!(decide(&later, true, t0), DragTick::Follow);
    }

    #[test]
    fn 버튼을_누른채_2초이상_정지해도_끌기를_끊지않고_떼어짐과_30초상한만_끝낸다() {
        assert_eq!(MAX_DRAG, Duration::from_secs(30));
        let t0 = Instant::now();
        let session = DragSession { gen: 1, anchor: anchor(), last: None, started: t0 };
        assert_eq!(decide(&session, true, t0 + Duration::from_secs(2)), DragTick::Follow);
        assert_eq!(decide(&session, true, t0 + Duration::from_secs(5)), DragTick::Follow);
        assert_eq!(decide(&session, true, t0 + Duration::from_secs(29)), DragTick::Follow);
        assert_eq!(decide(&session, false, t0 + Duration::from_millis(16)), DragTick::End);
        assert_eq!(decide(&session, true, t0 + MAX_DRAG), DragTick::End);
    }

    #[test]
    fn rust_주도_종료는_화면_알림을_한번만_보내고_화면_종료는_중복알림을_보내지_않는다() {
        let s = PinDragSessions::default();
        let t0 = Instant::now();
        let g1 = s.begin(7, anchor(), t0);
        let mut notified = Vec::new();
        assert!(finish_session_and_notify(&s, 7, Some(g1), |id| notified.push(id)));
        assert_eq!(notified, vec![7]);
        // 동일 세대 중복 종료는 무시된다
        assert!(!finish_session_and_notify(&s, 7, Some(g1), |id| notified.push(id)));
        assert_eq!(notified, vec![7]);

        // 화면 dragEnd(gen=None)로 종료될 때는 Rust 종료 DOM 알림을 보내지 않는다
        let _g2 = s.begin(8, anchor(), t0);
        let mut notified2 = Vec::new();
        assert!(finish_session_and_notify(&s, 8, None, |id| notified2.push(id)));
        assert!(notified2.is_empty());

        let script = drag_end_script(7);
        assert!(script.contains(DRAG_END_DOM_EVENT));
        assert!(script.contains("detail:{id:7}"));
    }
}
