//! 핀 크기 조절(맥·Windows): 창 크기 조절 중 웹뷰→앱 단계 IPC 왕복 없이 전역 커서·Shift 상태를 읽어
//! 창 위치·크기를 직접 갱신하고, 진행 상태(HUD·글자 크기)만 약 30 Hz DOM 이벤트로 전달한다.

use ink_domain::geometry::{LogicalRect, Monitor, PhysPoint, PhysRect};
use ink_domain::pin::{
    compute_pin_resize, PinChromeInsets, PinContentKind, PinResizeResult, ResizeDir,
    ResizeSessionInput, COLOR_USER_MAX_LOGICAL, COLOR_USER_MIN_LOGICAL, IMAGE_USER_MIN_LOGICAL,
    TEXT_USER_MIN_LOGICAL,
};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager, Runtime, WebviewWindow};

/// 틱 간격(약 120 Hz).
#[cfg(any(target_os = "macos", windows))]
const TICK: Duration = Duration::from_millis(8);
/// 단추 상태를 끝내 못 읽거나 이벤트가 유실돼도 크기 조절이 끝나도록 하는 안전 상한.
const MAX_RESIZE: Duration = Duration::from_secs(30);
/// HUD·글자 크기 진행 이벤트 최소 전송 간격(약 30 Hz).
const PROGRESS_INTERVAL: Duration = Duration::from_millis(33);

pub(crate) const RESIZE_PROGRESS_DOM_EVENT: &str = "ink-pin-resize-progress";
pub(crate) const RESIZE_END_DOM_EVENT: &str = "ink-pin-resize-end";

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PinResizeStepPayload {
    pub w: f64,
    pub h: f64,
    pub scale_pct: u32,
    pub snapped_100: bool,
    pub aspect_free: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PinResizeStartResult {
    pub ok: bool,
    pub direct: bool,
}

impl PinResizeStartResult {
    pub const REJECTED: Self = Self {
        ok: false,
        direct: false,
    };
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PinResizeEndPayload {
    pub w: f64,
    pub h: f64,
    pub zoom: u32,
}

#[derive(Clone)]
pub(crate) struct ResizeSessionInit {
    pub kind: PinContentKind,
    pub dir: ResizeDir,
    pub insets: PinChromeInsets,
    pub monitor: Monitor,
    pub start_rect_l: LogicalRect,
    pub natural_logical: (f64, f64),
    pub work_rect_l: LogicalRect,
    pub min_size: (f64, f64),
    pub max_size: (f64, f64),
    pub start_cursor_l: (f64, f64),
    pub start_phys: PhysRect,
}

#[derive(Clone)]
pub(crate) struct ResizeSession {
    pub gen: u64,
    pub kind: PinContentKind,
    pub dir: ResizeDir,
    pub insets: PinChromeInsets,
    pub monitor: Monitor,
    pub start_rect_l: LogicalRect,
    pub natural_logical: (f64, f64),
    pub work_rect_l: LogicalRect,
    pub min_size: (f64, f64),
    pub max_size: (f64, f64),
    pub start_cursor_l: (f64, f64),
    pub last_rect_l: LogicalRect,
    pub last_phys: PhysRect,
    pub latest_payload: Option<PinResizeStepPayload>,
    pub last_sent_payload: Option<PinResizeStepPayload>,
    pub last_progress_sent: Option<Instant>,
    pub started: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct StepUpdate {
    pub applied: bool,
    pub phys_changed: bool,
}

#[derive(Default)]
struct ResizeSessionMap {
    sessions: HashMap<u64, ResizeSession>,
    completed_by_app: HashSet<u64>,
}

/// 핀별 크기 조절 진행 상태(`PinStore`가 들고 있어 핀이 닫히면 같이 끝난다).
#[derive(Clone, Default)]
pub struct PinResizeSessions {
    inner: Arc<Mutex<ResizeSessionMap>>,
    next_gen: Arc<AtomicU64>,
}

impl PinResizeSessions {
    fn lock(&self) -> MutexGuard<'_, ResizeSessionMap> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 새 크기 조절 세션을 연다(같은 핀의 이전 세션과 이전 완료 기록은 대체).
    pub(crate) fn begin(&self, id: u64, init: ResizeSessionInit, now: Instant) -> u64 {
        let gen = self.next_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let mut g = self.lock();
        g.completed_by_app.remove(&id);
        g.sessions.insert(
            id,
            ResizeSession {
                gen,
                kind: init.kind,
                dir: init.dir,
                insets: init.insets,
                monitor: init.monitor,
                start_rect_l: init.start_rect_l,
                natural_logical: init.natural_logical,
                work_rect_l: init.work_rect_l,
                min_size: init.min_size,
                max_size: init.max_size,
                start_cursor_l: init.start_cursor_l,
                last_rect_l: init.start_rect_l,
                last_phys: init.start_phys,
                latest_payload: None,
                last_sent_payload: None,
                last_progress_sent: None,
                started: now,
            },
        );
        gen
    }

    #[cfg(any(target_os = "macos", windows, test))]
    pub(crate) fn get(&self, id: u64, gen: u64) -> Option<ResizeSession> {
        self.lock()
            .sessions
            .get(&id)
            .cloned()
            .filter(|s| s.gen == gen)
    }

    pub(crate) fn get_any(&self, id: u64) -> Option<ResizeSession> {
        self.lock().sessions.get(&id).cloned()
    }

    /// 계산된 크기·물리 좌표를 세션에 반영한다. `gen`이 있으면 해당 세대일 때만.
    pub(crate) fn apply_step(
        &self,
        id: u64,
        gen: Option<u64>,
        rect_l: LogicalRect,
        phys: PhysRect,
        payload: PinResizeStepPayload,
    ) -> StepUpdate {
        let mut g = self.lock();
        let Some(s) = g.sessions.get_mut(&id) else {
            return StepUpdate {
                applied: false,
                phys_changed: false,
            };
        };
        if let Some(want) = gen {
            if s.gen != want {
                return StepUpdate {
                    applied: false,
                    phys_changed: false,
                };
            }
        }
        let phys_changed = s.last_phys != phys;
        s.last_rect_l = rect_l;
        s.last_phys = phys;
        s.latest_payload = Some(payload);
        StepUpdate {
            applied: true,
            phys_changed,
        }
    }

    /// 진행 이벤트를 보낼 시점(첫 이벤트, 상태 전환, 또는 33 ms 경과)이면 페이로드를 돌려준다.
    #[cfg(any(target_os = "macos", windows, test))]
    pub(crate) fn take_due_progress(
        &self,
        id: u64,
        gen: u64,
        now: Instant,
    ) -> Option<PinResizeStepPayload> {
        let mut g = self.lock();
        let s = g.sessions.get_mut(&id).filter(|s| s.gen == gen)?;
        let latest = s.latest_payload.as_ref()?;
        if s.last_sent_payload.as_ref() == Some(latest) {
            return None;
        }
        let state_toggled = s.last_sent_payload.as_ref().is_some_and(|prev| {
            prev.aspect_free != latest.aspect_free || prev.snapped_100 != latest.snapped_100
        });
        let due = match s.last_progress_sent {
            None => true,
            Some(_) if state_toggled => true,
            Some(prev_at) => now.saturating_duration_since(prev_at) >= PROGRESS_INTERVAL,
        };
        if !due {
            return None;
        }
        let out = latest.clone();
        s.last_sent_payload = Some(out.clone());
        s.last_progress_sent = Some(now);
        Some(out)
    }

    fn finish_with_mark(
        &self,
        id: u64,
        gen: Option<u64>,
        mark_app_completed: bool,
    ) -> Option<ResizeSession> {
        let mut g = self.lock();
        let matches = match (g.sessions.get(&id), gen) {
            (Some(_), None) => true,
            (Some(s), Some(want)) => s.gen == want,
            (None, _) => false,
        };
        if !matches {
            return None;
        }
        let removed = g.sessions.remove(&id);
        if removed.is_some() && mark_app_completed {
            g.completed_by_app.insert(id);
        }
        removed
    }

    /// 크기 조절을 끝내고 세션을 꺼낸다. `gen`이 있으면 해당 세대일 때만.
    #[cfg(test)]
    pub(crate) fn finish(&self, id: u64, gen: Option<u64>) -> Option<ResizeSession> {
        self.finish_with_mark(id, gen, false)
    }

    pub(crate) fn take_app_completed(&self, id: u64) -> bool {
        self.lock().completed_by_app.remove(&id)
    }

    pub(crate) fn cancel(&self, id: u64) -> bool {
        let mut g = self.lock();
        g.completed_by_app.remove(&id);
        g.sessions.remove(&id).is_some()
    }

    pub(crate) fn is_resizing(&self, id: u64) -> bool {
        self.is_resizing_at(id, Instant::now())
    }

    /// 종료 신호를 받지 못한 세션(크기 조절 중 웹뷰 새로고침 등, 틱 스레드가 없는 폴백 세션)이
    /// 핀 이동 처리를 계속 막지 않도록 상한이 지난 세션은 진행 중으로 보지 않는다.
    pub(crate) fn is_resizing_at(&self, id: u64, now: Instant) -> bool {
        self.lock()
            .sessions
            .get(&id)
            .is_some_and(|s| now.saturating_duration_since(s.started) < MAX_RESIZE)
    }
}

/// 틱 하나에서 할 일.
#[cfg(any(target_os = "macos", windows, test))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ResizeTick {
    Continue,
    End,
}

/// 주 단추(실제 OS 버튼 상태)가 떼어졌거나 안전 상한(30초)을 넘으면 끝, 아니면 계속 크기 조절을 반영한다.
#[cfg(any(target_os = "macos", windows, test))]
pub(crate) fn decide(session: &ResizeSession, button_down: bool, now: Instant) -> ResizeTick {
    if !button_down || now.saturating_duration_since(session.started) >= MAX_RESIZE {
        ResizeTick::End
    } else {
        ResizeTick::Continue
    }
}

pub(crate) fn compute_session_step(
    session: &ResizeSession,
    cur_l: (f64, f64),
    shift_free: bool,
) -> PinResizeResult {
    let dx = cur_l.0 - session.start_cursor_l.0;
    let dy = cur_l.1 - session.start_cursor_l.1;
    compute_pin_resize(
        &ResizeSessionInput {
            kind: session.kind,
            dir: session.dir,
            start_rect: session.start_rect_l,
            natural_size: session.natural_logical,
            work_rect: session.work_rect_l,
            insets: session.insets,
            min_size: session.min_size,
            max_size: session.max_size,
        },
        dx,
        dy,
        shift_free,
    )
}

pub(crate) fn thumbnail_target_size(
    base_w: f64,
    base_h: f64,
    phys: PhysRect,
    insets_and_scale: Option<(PinChromeInsets, f64)>,
) -> (u32, u32) {
    match insets_and_scale {
        Some((insets, scale)) => {
            let s = scale.max(0.5);
            let tw = ((base_w - insets.horiz()).max(1.0) * s).round().max(1.0) as u32;
            let th = ((base_h - insets.vert()).max(1.0) * s).round().max(1.0) as u32;
            (tw, th)
        }
        None => (phys.w.max(1) as u32, phys.h.max(1) as u32),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ResizeCommitPlan {
    pub base_logical: (f64, f64),
    pub phys: PhysRect,
    pub thumb_target: (u32, u32),
    pub payload: PinResizeEndPayload,
    pub notify_dom: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum FinishOutcome {
    Commit(ResizeCommitPlan),
    AlreadyCommitted,
    NoSession,
}

fn commit_plan_from_session(session: ResizeSession, notify_dom: bool) -> ResizeCommitPlan {
    let base_logical = (session.last_rect_l.w, session.last_rect_l.h);
    let phys = session.last_phys;
    let thumb_target = thumbnail_target_size(
        base_logical.0,
        base_logical.1,
        phys,
        Some((session.insets, session.monitor.scale)),
    );
    ResizeCommitPlan {
        base_logical,
        phys,
        thumb_target,
        payload: PinResizeEndPayload {
            w: base_logical.0,
            h: base_logical.1,
            zoom: 100,
        },
        notify_dom,
    }
}

pub(crate) fn finish_session_plan(
    sessions: &PinResizeSessions,
    id: u64,
    gen: Option<u64>,
) -> FinishOutcome {
    if let Some(session) = sessions.finish_with_mark(id, gen, gen.is_some()) {
        return FinishOutcome::Commit(commit_plan_from_session(session, gen.is_some()));
    }
    if gen.is_none() && sessions.take_app_completed(id) {
        FinishOutcome::AlreadyCommitted
    } else {
        FinishOutcome::NoSession
    }
}

/// 틱 스레드 강제 종료용: 세션을 꺼내 커밋 계획을 만들되, 메인 스레드 서식 막대 복구는
/// 아직 돌지 않았으므로 후속 `end(None)`에서 재부착할 수 있게 완료 표시를 남기지 않는다.
#[cfg(any(target_os = "macos", windows, test))]
pub(crate) fn force_commit_plan(
    sessions: &PinResizeSessions,
    id: u64,
    gen: u64,
) -> Option<ResizeCommitPlan> {
    let session = sessions.finish_with_mark(id, Some(gen), false)?;
    Some(commit_plan_from_session(session, false))
}

pub(crate) fn should_try_direct(
    requested_direct: bool,
    platform_supports_direct: bool,
    button_down: impl FnOnce() -> bool,
) -> bool {
    requested_direct && platform_supports_direct && button_down()
}

pub(crate) fn start_session_with(
    sessions: &PinResizeSessions,
    id: u64,
    init: ResizeSessionInit,
    now: Instant,
    on_started: impl FnOnce(),
    try_direct: impl FnOnce(u64) -> bool,
) -> PinResizeStartResult {
    let gen = sessions.begin(id, init, now);
    on_started();
    let direct = try_direct(gen);
    PinResizeStartResult { ok: true, direct }
}

#[cfg(any(target_os = "macos", windows, test))]
pub(crate) fn finish_ticker_timeout(
    dispatch_main_end: impl FnOnce() -> bool,
    fallback_off_main: impl FnOnce(),
) {
    if !dispatch_main_end() {
        fallback_off_main();
    }
}

#[cfg(any(target_os = "macos", windows, test))]
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ResizeProgressDomDetail<'a> {
    id: u64,
    w: f64,
    h: f64,
    scale_pct: u32,
    snapped_100: bool,
    aspect_free: bool,
    #[serde(skip)]
    _marker: std::marker::PhantomData<&'a ()>,
}

#[cfg(any(target_os = "macos", windows, test))]
fn progress_event_script(id: u64, payload: &PinResizeStepPayload) -> String {
    let detail = serde_json::to_string(&ResizeProgressDomDetail {
        id,
        w: payload.w,
        h: payload.h,
        scale_pct: payload.scale_pct,
        snapped_100: payload.snapped_100,
        aspect_free: payload.aspect_free,
        _marker: std::marker::PhantomData,
    })
    .unwrap_or_else(|_| format!("{{\"id\":{id}}}"));
    format!(
        "window.dispatchEvent(new CustomEvent('{RESIZE_PROGRESS_DOM_EVENT}',{{detail:{detail}}}));"
    )
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct ResizeEndDomDetail {
    id: u64,
    w: f64,
    h: f64,
    zoom: u32,
}

fn end_event_script(id: u64, payload: &PinResizeEndPayload) -> String {
    let detail = serde_json::to_string(&ResizeEndDomDetail {
        id,
        w: payload.w,
        h: payload.h,
        zoom: payload.zoom,
    })
    .unwrap_or_else(|_| format!("{{\"id\":{id}}}"));
    format!("window.dispatchEvent(new CustomEvent('{RESIZE_END_DOM_EVENT}',{{detail:{detail}}}));")
}

#[cfg(any(target_os = "macos", windows))]
fn notify_pin_resize_progress<R: Runtime>(
    win: &WebviewWindow<R>,
    id: u64,
    payload: &PinResizeStepPayload,
) {
    let script = progress_event_script(id, payload);
    if let Err(e) = win.eval(&script) {
        log::debug!("pin {id} resize-progress notify failed: {e}");
    }
}

fn notify_pin_resize_ended<R: Runtime>(
    win: &WebviewWindow<R>,
    id: u64,
    payload: &PinResizeEndPayload,
) {
    let script = end_event_script(id, payload);
    if let Err(e) = win.eval(&script) {
        log::debug!("pin {id} resize-end notify failed: {e}");
    }
}

mod host {
    use super::*;

    pub(super) fn cursor_logical(scale: f64) -> (f64, f64) {
        #[cfg(target_os = "macos")]
        {
            let _ = scale;
            ink_platform_macos::display::cursor_pt()
        }
        #[cfg(windows)]
        {
            let p = ink_platform_windows::screen::cursor_pos();
            let s = scale.max(0.5);
            (p.x as f64 / s, p.y as f64 / s)
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            let _ = scale;
            (0.0, 0.0)
        }
    }

    #[cfg(target_os = "macos")]
    pub(super) fn button_down() -> bool {
        ink_platform_macos::display::left_button_down()
    }

    #[cfg(windows)]
    pub(super) fn button_down() -> bool {
        ink_platform_windows::events::primary_button_down()
    }

    #[cfg(target_os = "macos")]
    pub(super) fn shift_down() -> bool {
        ink_platform_macos::display::shift_down()
    }

    #[cfg(windows)]
    pub(super) fn shift_down() -> bool {
        ink_platform_windows::screen::shift_down()
    }

    pub(super) fn logical_bounds_for_monitor(
        mon: &Monitor,
        rect: PhysRect,
    ) -> (LogicalRect, LogicalRect) {
        #[cfg(target_os = "macos")]
        {
            let space = ink_platform_macos::space();
            let r = space.rect_to_points(rect);
            let w = space.rect_to_points(mon.work);
            (
                LogicalRect {
                    x: r.x,
                    y: r.y,
                    w: r.w,
                    h: r.h,
                },
                LogicalRect {
                    x: w.x,
                    y: w.y,
                    w: w.w,
                    h: w.h,
                },
            )
        }
        #[cfg(not(target_os = "macos"))]
        {
            let scale = mon.scale.max(0.5);
            (
                LogicalRect {
                    x: (rect.x - mon.bounds.x) as f64 / scale,
                    y: (rect.y - mon.bounds.y) as f64 / scale,
                    w: rect.w as f64 / scale,
                    h: rect.h as f64 / scale,
                },
                LogicalRect {
                    x: (mon.work.x - mon.bounds.x) as f64 / scale,
                    y: (mon.work.y - mon.bounds.y) as f64 / scale,
                    w: mon.work.w as f64 / scale,
                    h: mon.work.h as f64 / scale,
                },
            )
        }
    }

    pub(super) fn logical_to_phys_for_monitor(mon: &Monitor, rect_l: LogicalRect) -> PhysRect {
        #[cfg(target_os = "macos")]
        {
            let _ = mon;
            let space = ink_platform_macos::space();
            space.rect_to_phys(ink_platform_macos::coords::RectF::new(
                rect_l.x, rect_l.y, rect_l.w, rect_l.h,
            ))
        }
        #[cfg(not(target_os = "macos"))]
        {
            let scale = mon.scale.max(0.5);
            PhysRect::new(
                (mon.bounds.x as f64 + rect_l.x * scale).round() as i32,
                (mon.bounds.y as f64 + rect_l.y * scale).round() as i32,
                (rect_l.w * scale).round().max(1.0) as i32,
                (rect_l.h * scale).round().max(1.0) as i32,
            )
        }
    }
}

/// 메인 스레드: 8방향 크기 조절 세션을 열고, 요청·플랫폼·입력 조건이 맞으면 앱 주도 틱 스레드를 띄운다.
/// 조건이 맞지 않거나 틱 스레드 생성이 실패하면 세션을 유지한 채 `direct: false`로 단계 IPC 폴백을 허용한다.
pub(crate) fn start<R: Runtime>(
    app: &AppHandle<R>,
    win: &WebviewWindow<R>,
    store: &crate::pins::PinStore,
    id: u64,
    dir: ResizeDir,
    insets: PinChromeInsets,
    requested_direct: bool,
) -> PinResizeStartResult {
    if win.label() != crate::pins::label(id) {
        return PinResizeStartResult::REJECTED;
    }
    let Some(entry) = store.get(id) else {
        return PinResizeStartResult::REJECTED;
    };
    let cur_phys = crate::pins::current_window_rect(win).unwrap_or(entry.rect);
    let layout = crate::current_monitors();
    let center = PhysPoint {
        x: cur_phys.x + cur_phys.w / 2,
        y: cur_phys.y + cur_phys.h / 2,
    };
    let Some(mon) = layout
        .monitor_at(center)
        .or_else(|| layout.nearest(center))
        .or_else(|| layout.primary())
        .cloned()
    else {
        return PinResizeStartResult::REJECTED;
    };

    let (start_rect_l, work_rect_l) = host::logical_bounds_for_monitor(&mon, cur_phys);
    let (kind, min_size, max_size) = match entry.kind {
        crate::pins::PinEntryKind::Image { .. } => (
            PinContentKind::Image,
            (
                IMAGE_USER_MIN_LOGICAL.0 + insets.horiz(),
                IMAGE_USER_MIN_LOGICAL.1 + insets.vert(),
            ),
            (work_rect_l.w * 0.92, work_rect_l.h * 0.92),
        ),
        crate::pins::PinEntryKind::Color { .. } => (
            PinContentKind::Color,
            COLOR_USER_MIN_LOGICAL,
            COLOR_USER_MAX_LOGICAL,
        ),
        crate::pins::PinEntryKind::Text { .. } => (
            PinContentKind::Text,
            TEXT_USER_MIN_LOGICAL,
            (work_rect_l.w * 0.90, work_rect_l.h * 0.90),
        ),
    };
    let start_cursor_l = host::cursor_logical(mon.scale);
    let init = ResizeSessionInit {
        kind,
        dir,
        insets,
        monitor: mon,
        start_rect_l,
        natural_logical: entry.natural_logical,
        work_rect_l,
        min_size,
        max_size,
        start_cursor_l,
        start_phys: cur_phys,
    };

    #[cfg(any(target_os = "macos", windows))]
    let platform_supports_direct = true;
    #[cfg(not(any(target_os = "macos", windows)))]
    let platform_supports_direct = false;

    #[cfg(any(target_os = "macos", windows))]
    let try_direct_path = should_try_direct(
        requested_direct,
        platform_supports_direct,
        host::button_down,
    );
    #[cfg(not(any(target_os = "macos", windows)))]
    let try_direct_path = should_try_direct(requested_direct, platform_supports_direct, || false);

    start_session_with(
        &store.resizes,
        id,
        init,
        Instant::now(),
        || crate::pin_toolbar::on_pin_move_or_resize_start(app, id),
        |gen| {
            if !try_direct_path {
                return false;
            }
            #[cfg(any(target_os = "macos", windows))]
            {
                spawn_ticker(app, store.clone(), id, gen)
            }
            #[cfg(not(any(target_os = "macos", windows)))]
            {
                let _ = gen;
                false
            }
        },
    )
}

#[cfg(any(target_os = "macos", windows))]
fn force_finish_off_main_thread<R: Runtime>(
    app: &AppHandle<R>,
    store: &crate::pins::PinStore,
    id: u64,
    gen: u64,
) {
    let Some(plan) = force_commit_plan(&store.resizes, id, gen) else {
        return;
    };
    let Some(entry) = store.get(id) else {
        return;
    };
    store.apply_resized(id, plan.base_logical, plan.phys, 100);
    app.state::<crate::Ink>()
        .lock()
        .pin_resize_commit(id, plan.base_logical);
    if matches!(entry.kind, crate::pins::PinEntryKind::Image { .. }) {
        crate::pins::schedule_display(
            app.clone(),
            store.clone(),
            id,
            plan.thumb_target,
            crate::pins::DISPLAY_DEBOUNCE,
        );
    }
}

#[cfg(any(target_os = "macos", windows))]
fn spawn_ticker<R: Runtime>(
    app: &AppHandle<R>,
    store: crate::pins::PinStore,
    id: u64,
    gen: u64,
) -> bool {
    use std::sync::atomic::AtomicBool;
    let busy = Arc::new(AtomicBool::new(false));
    let thread_store = store;
    let thread_app = app.clone();
    let spawned = std::thread::Builder::new()
        .name("ink-pin-resize".into())
        .spawn(move || loop {
            std::thread::sleep(TICK);
            let Some(session) = thread_store.resizes.get(id, gen) else {
                break;
            };
            if session.started.elapsed() >= MAX_RESIZE + Duration::from_secs(2) {
                let end_app = thread_app.clone();
                finish_ticker_timeout(
                    || {
                        thread_app
                            .run_on_main_thread(move || {
                                let s = end_app.state::<crate::pins::PinStore>();
                                let _ = end(&end_app, s.inner(), id, Some(gen));
                            })
                            .is_ok()
                    },
                    || force_finish_off_main_thread(&thread_app, &thread_store, id, gen),
                );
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
                force_finish_off_main_thread(&thread_app, &thread_store, id, gen);
                break;
            }
        });
    match spawned {
        Ok(_) => true,
        Err(e) => {
            log::warn!("pin {id} resize ticker: {e}");
            false
        }
    }
}

#[cfg(any(target_os = "macos", windows))]
fn tick<R: Runtime>(app: &AppHandle<R>, id: u64, gen: u64) {
    let store = app.state::<crate::pins::PinStore>();
    let Some(session) = store.resizes.get(id, gen) else {
        return;
    };
    let Some(win) = app.get_webview_window(&crate::pins::label(id)) else {
        let _ = end(app, store.inner(), id, Some(gen));
        return;
    };
    let now = Instant::now();
    match decide(&session, host::button_down(), now) {
        ResizeTick::End => {
            let _ = end(app, store.inner(), id, Some(gen));
        }
        ResizeTick::Continue => {
            let cur = host::cursor_logical(session.monitor.scale);
            let shift_free = host::shift_down();
            let res = compute_session_step(&session, cur, shift_free);
            let next_phys = host::logical_to_phys_for_monitor(&session.monitor, res.rect);
            let payload = PinResizeStepPayload {
                w: res.rect.w,
                h: res.rect.h,
                scale_pct: res.scale_pct,
                snapped_100: res.snapped_100,
                aspect_free: res.aspect_free,
            };
            let upd = store
                .resizes
                .apply_step(id, Some(gen), res.rect, next_phys, payload);
            if upd.applied && upd.phys_changed {
                crate::pins::place_window_phys(&win, next_phys);
                store.apply_resized(id, (res.rect.w, res.rect.h), next_phys, 100);
            }
            if let Some(progress) = store.resizes.take_due_progress(id, gen, now) {
                notify_pin_resize_progress(&win, id, &progress);
            }
        }
    }
}

/// 레거시/폴백 단계 계산(`pin_resize_step` 명령용).
pub(crate) fn step<R: Runtime>(
    win: &WebviewWindow<R>,
    store: &crate::pins::PinStore,
    id: u64,
    shift_free: bool,
) -> Option<PinResizeStepPayload> {
    if win.label() != crate::pins::label(id) {
        return None;
    }
    let session = store.resizes.get_any(id)?;
    let cur = host::cursor_logical(session.monitor.scale);
    let res = compute_session_step(&session, cur, shift_free);
    let next_phys = host::logical_to_phys_for_monitor(&session.monitor, res.rect);
    let payload = PinResizeStepPayload {
        w: res.rect.w,
        h: res.rect.h,
        scale_pct: res.scale_pct,
        snapped_100: res.snapped_100,
        aspect_free: res.aspect_free,
    };
    let upd = store
        .resizes
        .apply_step(id, Some(session.gen), res.rect, next_phys, payload.clone());
    if upd.applied && upd.phys_changed {
        crate::pins::place_window_phys(win, next_phys);
        store.apply_resized(id, (res.rect.w, res.rect.h), next_phys, 100);
    }
    Some(payload)
}

/// 메인 스레드: 크기 조절을 끝내고 100% 기준 크기를 커밋한 뒤 축소본 갱신 예약 및 툴바 재부착을 수행한다.
pub(crate) fn end<R: Runtime>(
    app: &AppHandle<R>,
    store: &crate::pins::PinStore,
    id: u64,
    gen: Option<u64>,
) -> Option<PinResizeEndPayload> {
    let (plan, allow_empty_commit) = match finish_session_plan(&store.resizes, id, gen) {
        FinishOutcome::Commit(plan) => (Some(plan), false),
        FinishOutcome::AlreadyCommitted => {
            return store.get(id).map(|e| PinResizeEndPayload {
                w: e.base_logical.0,
                h: e.base_logical.1,
                zoom: e.zoom,
            });
        }
        FinishOutcome::NoSession => {
            if gen.is_some() {
                return None;
            }
            (None, true)
        }
    };
    let entry = store.get(id)?;
    let (base_logical, phys, thumb_target, payload, notify_dom) = match plan {
        Some(plan) => (
            plan.base_logical,
            plan.phys,
            plan.thumb_target,
            plan.payload,
            plan.notify_dom,
        ),
        None if allow_empty_commit => {
            let base_logical = entry.base_logical;
            let phys = entry.rect;
            let thumb_target = thumbnail_target_size(base_logical.0, base_logical.1, phys, None);
            (
                base_logical,
                phys,
                thumb_target,
                PinResizeEndPayload {
                    w: base_logical.0,
                    h: base_logical.1,
                    zoom: 100,
                },
                false,
            )
        }
        None => return None,
    };

    store.apply_resized(id, base_logical, phys, 100);
    app.state::<crate::Ink>()
        .lock()
        .pin_resize_commit(id, base_logical);

    if matches!(entry.kind, crate::pins::PinEntryKind::Image { .. }) {
        crate::pins::schedule_display(
            app.clone(),
            store.clone(),
            id,
            thumb_target,
            crate::pins::DISPLAY_DEBOUNCE,
        );
    }

    crate::pin_toolbar::on_pin_resize_end(app, id);
    if notify_dom {
        if let Some(win) = app.get_webview_window(&crate::pins::label(id)) {
            notify_pin_resize_ended(&win, id, &payload);
        }
    }
    Some(payload)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_init() -> ResizeSessionInit {
        let mon = Monitor {
            id: 1,
            bounds: PhysRect::new(0, 0, 1920, 1080),
            work: PhysRect::new(0, 0, 1920, 1040),
            scale: 2.0,
            primary: true,
        };
        ResizeSessionInit {
            kind: PinContentKind::Image,
            dir: ResizeDir::SE,
            insets: PinChromeInsets {
                left: 6.0,
                right: 6.0,
                top: 31.0,
                bottom: 6.0,
            },
            monitor: mon,
            start_rect_l: LogicalRect {
                x: 100.0,
                y: 100.0,
                w: 312.0,
                h: 237.0,
            },
            natural_logical: (612.0, 437.0),
            work_rect_l: LogicalRect {
                x: 0.0,
                y: 0.0,
                w: 960.0,
                h: 520.0,
            },
            min_size: (48.0, 61.0),
            max_size: (883.2, 478.4),
            start_cursor_l: (412.0, 337.0),
            start_phys: PhysRect::new(200, 200, 624, 474),
        }
    }

    fn payload(
        w: f64,
        h: f64,
        scale_pct: u32,
        snapped_100: bool,
        aspect_free: bool,
    ) -> PinResizeStepPayload {
        PinResizeStepPayload {
            w,
            h,
            scale_pct,
            snapped_100,
            aspect_free,
        }
    }

    #[test]
    fn 종료를_못_받은_세션은_상한이_지나면_진행_중으로_보지_않는다() {
        let s = PinResizeSessions::default();
        let t0 = Instant::now();
        s.begin(9, sample_init(), t0);
        assert!(s.is_resizing_at(9, t0 + Duration::from_secs(1)));
        assert!(!s.is_resizing_at(9, t0 + MAX_RESIZE), "상한이 지난 폴백 세션이 핀 이동 처리를 계속 막지 않는다");
    }

    #[test]
    fn 크기_조절_세대가_늦은_틱과_이전_세션을_걸러낸다() {
        let s = PinResizeSessions::default();
        let t0 = Instant::now();
        let g1 = s.begin(7, sample_init(), t0);
        assert!(s.is_resizing(7));
        assert!(s.get(7, g1).is_some());

        // 같은 핀에서 새 세션이 열리면 이전 세대의 조회·갱신·종료는 모두 무시된다
        let g2 = s.begin(7, sample_init(), t0);
        assert_ne!(g1, g2);
        assert!(s.get(7, g1).is_none());
        assert_eq!(
            s.apply_step(
                7,
                Some(g1),
                LogicalRect {
                    x: 100.0,
                    y: 100.0,
                    w: 340.0,
                    h: 256.0
                },
                PhysRect::new(200, 200, 680, 512),
                payload(340.0, 256.0, 55, false, false),
            ),
            StepUpdate {
                applied: false,
                phys_changed: false
            }
        );
        assert!(s.finish(7, Some(g1)).is_none());
        assert!(s.is_resizing(7));

        // 같은 물리 좌표로 다시 들어오면 phys_changed는 false
        let rect = LogicalRect {
            x: 100.0,
            y: 100.0,
            w: 350.0,
            h: 263.0,
        };
        let phys = PhysRect::new(200, 200, 700, 526);
        assert_eq!(
            s.apply_step(
                7,
                Some(g2),
                rect,
                phys,
                payload(350.0, 263.0, 57, false, false)
            ),
            StepUpdate {
                applied: true,
                phys_changed: true
            }
        );
        assert_eq!(
            s.apply_step(
                7,
                Some(g2),
                rect,
                phys,
                payload(350.0, 263.0, 57, false, false)
            ),
            StepUpdate {
                applied: true,
                phys_changed: false
            }
        );

        assert!(s.cancel(7));
        assert!(!s.is_resizing(7));
        assert!(!s.cancel(7));
    }

    #[test]
    fn 단추를_떼거나_안전_상한을_넘으면_종료한다() {
        let s = PinResizeSessions::default();
        let t0 = Instant::now();
        let g = s.begin(1, sample_init(), t0);
        let session = s.get(1, g).unwrap();

        assert_eq!(
            decide(&session, true, t0 + Duration::from_millis(16)),
            ResizeTick::Continue
        );
        assert_eq!(
            decide(&session, false, t0 + Duration::from_millis(16)),
            ResizeTick::End
        );
        assert_eq!(decide(&session, true, t0 + MAX_RESIZE), ResizeTick::End);

        // 시계가 시작보다 이전이어도 끝으로 오판하지 않는다
        let mut later = session.clone();
        later.started = t0 + Duration::from_secs(5);
        assert_eq!(decide(&later, true, t0), ResizeTick::Continue);
    }

    #[test]
    fn 진행_이벤트는_약_30hz로_제한하고_상태_전환은_즉시_알린다() {
        let s = PinResizeSessions::default();
        let t0 = Instant::now();
        let g = s.begin(1, sample_init(), t0);

        let r1 = LogicalRect {
            x: 100.0,
            y: 100.0,
            w: 320.0,
            h: 242.0,
        };
        s.apply_step(
            1,
            Some(g),
            r1,
            PhysRect::new(200, 200, 640, 484),
            payload(320.0, 242.0, 52, false, false),
        );
        assert_eq!(
            s.take_due_progress(1, g, t0),
            Some(payload(320.0, 242.0, 52, false, false))
        );
        // 변경이 없으면 중복 전송하지 않는다
        assert_eq!(
            s.take_due_progress(1, g, t0 + Duration::from_millis(50)),
            None
        );

        // 16ms(33ms 미만) 뒤 일반 크기 변화는 보류된다
        let r2 = LogicalRect {
            x: 100.0,
            y: 100.0,
            w: 330.0,
            h: 249.0,
        };
        s.apply_step(
            1,
            Some(g),
            r2,
            PhysRect::new(200, 200, 660, 498),
            payload(330.0, 249.0, 54, false, false),
        );
        assert_eq!(
            s.take_due_progress(1, g, t0 + Duration::from_millis(16)),
            None
        );

        // 33ms 지나면 보류된 최신 크기가 전송된다
        assert_eq!(
            s.take_due_progress(1, g, t0 + Duration::from_millis(33)),
            Some(payload(330.0, 249.0, 54, false, false))
        );

        // Shift 자유 비율 전환이나 100% 스냅 전환은 33ms 전이라도 즉시 알린다
        let r3 = LogicalRect {
            x: 100.0,
            y: 100.0,
            w: 335.0,
            h: 270.0,
        };
        s.apply_step(
            1,
            Some(g),
            r3,
            PhysRect::new(200, 200, 670, 540),
            payload(335.0, 270.0, 58, false, true),
        );
        assert_eq!(
            s.take_due_progress(1, g, t0 + Duration::from_millis(40)),
            Some(payload(335.0, 270.0, 58, false, true))
        );
    }

    #[test]
    fn 종료_계획은_중복_커밋을_막고_축소본_예약_크기를_계산한다() {
        let s = PinResizeSessions::default();
        let t0 = Instant::now();
        let g1 = s.begin(5, sample_init(), t0);

        // 인셋(horiz=12, vert=37), 스케일 2.0, 논리 (312, 237) -> 콘텐츠 물리 (600, 400)
        // 원본 (1500, 1000)의 65% 미만이므로 축소본 예약 대상이 된다
        let r_small = LogicalRect {
            x: 100.0,
            y: 100.0,
            w: 312.0,
            h: 237.0,
        };
        let p_small = PhysRect::new(200, 200, 624, 474);
        s.apply_step(
            5,
            Some(g1),
            r_small,
            p_small,
            payload(312.0, 237.0, 50, false, false),
        );

        let FinishOutcome::Commit(plan) = finish_session_plan(&s, 5, Some(g1)) else {
            panic!("계획 생성 기대");
        };
        assert!(plan.notify_dom);
        assert_eq!(plan.base_logical, (312.0, 237.0));
        assert_eq!(plan.phys, p_small);
        assert_eq!(plan.thumb_target, (600, 400));
        assert_eq!(
            plan.payload,
            PinResizeEndPayload {
                w: 312.0,
                h: 237.0,
                zoom: 100
            }
        );
        assert!(
            ink_domain::pin::display_downsample_size((1500, 1000), plan.thumb_target).is_some()
        );

        // 이미 끝난 뒤 화면의 pointerup(gen=None)이 늦게 도착하면 AlreadyCommitted로 중복 커밋을 건너뛴다
        assert_eq!(
            finish_session_plan(&s, 5, None),
            FinishOutcome::AlreadyCommitted
        );
        // 한 번 소비된 뒤에는 일반 빈 세션(NoSession)으로 돌아간다
        assert_eq!(finish_session_plan(&s, 5, None), FinishOutcome::NoSession);

        // 반대로 화면이 먼저 끝낸 경우(gen=None)에는 DOM 종료 알림을 중복 발행하지 않는다
        let g2 = s.begin(6, sample_init(), t0);
        let r_big = LogicalRect {
            x: 100.0,
            y: 100.0,
            w: 612.0,
            h: 437.0,
        };
        let p_big = PhysRect::new(200, 200, 1224, 874);
        s.apply_step(
            6,
            Some(g2),
            r_big,
            p_big,
            payload(612.0, 437.0, 100, true, false),
        );
        let FinishOutcome::Commit(plan2) = finish_session_plan(&s, 6, None) else {
            panic!("화면 주도 종료 계획 기대");
        };
        assert!(!plan2.notify_dom);
        assert_eq!(plan2.thumb_target, (1200, 800));
        assert!(
            ink_domain::pin::display_downsample_size((1500, 1000), plan2.thumb_target).is_none()
        );
        assert_eq!(
            finish_session_plan(&s, 6, Some(g2)),
            FinishOutcome::NoSession
        );

        // 선행 앱 종료 없이 들어온 빈 세션 end(None)은 NoSession으로 커밋·툴바 복구를 타게 한다
        assert_eq!(finish_session_plan(&s, 99, None), FinishOutcome::NoSession);

        // 강제 종료 커밋 계획은 세션을 꺼내 커밋하되 completed_by_app을 남기지 않아 후속 end(None)이 툴바를 복구할 수 있다
        let g3 = s.begin(8, sample_init(), t0);
        s.apply_step(
            8,
            Some(g3),
            r_small,
            p_small,
            payload(312.0, 237.0, 50, false, false),
        );
        let forced = force_commit_plan(&s, 8, g3).expect("강제 종료 계획");
        assert!(!forced.notify_dom);
        assert_eq!(forced.base_logical, (312.0, 237.0));
        assert!(!s.is_resizing(8));
        assert_eq!(finish_session_plan(&s, 8, None), FinishOutcome::NoSession);
    }

    #[test]
    fn 시작_정책이_플래그_미지원_주단추_미눌림_스레드_실패를_단계_폴백으로_처리한다() {
        let s = PinResizeSessions::default();
        let t0 = Instant::now();

        // 1) 화면 플래그 direct=false면 버튼 확인·스레드 생성 없이 세션을 열고 direct=false 반환
        let mut button_checks = 0;
        let mut spawn_calls = 0;
        let try_flag_false = should_try_direct(false, true, || {
            button_checks += 1;
            true
        });
        let res_flag_false = start_session_with(
            &s,
            10,
            sample_init(),
            t0,
            || {},
            |_| {
                if try_flag_false {
                    spawn_calls += 1;
                    true
                } else {
                    false
                }
            },
        );
        assert_eq!(
            res_flag_false,
            PinResizeStartResult {
                ok: true,
                direct: false
            }
        );
        assert_eq!(button_checks, 0);
        assert_eq!(spawn_calls, 0);
        assert!(s.is_resizing(10));

        // 2) 미지원 플랫폼(platform_supports_direct=false)도 단계 IPC 폴백
        let try_unsupported = should_try_direct(true, false, || {
            button_checks += 1;
            true
        });
        let res_unsupported = start_session_with(
            &s,
            11,
            sample_init(),
            t0,
            || {},
            |_| {
                if try_unsupported {
                    spawn_calls += 1;
                    true
                } else {
                    false
                }
            },
        );
        assert_eq!(
            res_unsupported,
            PinResizeStartResult {
                ok: true,
                direct: false
            }
        );
        assert_eq!(button_checks, 0);
        assert_eq!(spawn_calls, 0);
        assert!(s.is_resizing(11));

        // 3) 주 단추 미눌림(터치·펜 등)이면 크기 조절을 취소하지 않고 단계 IPC 폴백
        let try_released = should_try_direct(true, true, || {
            button_checks += 1;
            false
        });
        let res_released = start_session_with(
            &s,
            12,
            sample_init(),
            t0,
            || {},
            |_| {
                if try_released {
                    spawn_calls += 1;
                    true
                } else {
                    false
                }
            },
        );
        assert_eq!(
            res_released,
            PinResizeStartResult {
                ok: true,
                direct: false
            }
        );
        assert_eq!(button_checks, 1);
        assert_eq!(spawn_calls, 0);
        assert!(s.is_resizing(12));

        // 4) 틱 스레드 생성 실패 시에도 세션을 취소하지 않고 단계 IPC 폴백
        let try_ok = should_try_direct(true, true, || true);
        let res_spawn_fail = start_session_with(
            &s,
            13,
            sample_init(),
            t0,
            || {},
            |_| {
                if try_ok {
                    spawn_calls += 1;
                    false
                } else {
                    false
                }
            },
        );
        assert_eq!(
            res_spawn_fail,
            PinResizeStartResult {
                ok: true,
                direct: false
            }
        );
        assert_eq!(spawn_calls, 1);
        assert!(s.is_resizing(13));

        // 5) 모든 조건이 맞고 스레드 생성에 성공하면 direct=true
        let res_direct = start_session_with(&s, 14, sample_init(), t0, || {}, |_| try_ok);
        assert_eq!(
            res_direct,
            PinResizeStartResult {
                ok: true,
                direct: true
            }
        );
    }

    #[test]
    fn 틱_타임아웃은_메인_전달_성공시_오프스레드_폴백을_건너뛰고_실패시에만_실행한다() {
        let mut fallback_runs = 0;
        finish_ticker_timeout(|| true, || fallback_runs += 1);
        assert_eq!(fallback_runs, 0);

        finish_ticker_timeout(|| false, || fallback_runs += 1);
        assert_eq!(fallback_runs, 1);
    }

    #[test]
    fn 진행과_종료_dom_이벤트_스크립트가_올바른_json을_만든다() {
        let p_script = progress_event_script(12, &payload(360.0, 240.0, 120, false, true));
        assert!(p_script.contains(RESIZE_PROGRESS_DOM_EVENT));
        assert!(p_script.contains("\"id\":12"));
        assert!(p_script.contains("\"scalePct\":120"));
        assert!(p_script.contains("\"aspectFree\":true"));

        let e_script = end_event_script(
            12,
            &PinResizeEndPayload {
                w: 380.0,
                h: 253.0,
                zoom: 100,
            },
        );
        assert!(e_script.contains(RESIZE_END_DOM_EVENT));
        assert!(e_script.contains("\"id\":12"));
        assert!(e_script.contains("\"zoom\":100"));
    }

    #[test]
    fn 세션_단계_계산이_shift_자유비율을_반영한다() {
        let s = PinResizeSessions::default();
        let g = s.begin(1, sample_init(), Instant::now());
        let session = s.get(1, g).unwrap();

        let locked = compute_session_step(&session, (512.0, 357.0), false);
        let free = compute_session_step(&session, (512.0, 357.0), true);
        assert!(!locked.aspect_free);
        assert!(free.aspect_free);
        assert_ne!(locked.rect.h, free.rect.h);
    }
}
