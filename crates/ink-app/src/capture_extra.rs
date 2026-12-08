//! 전체 데스크톱, 고정·자유형 영역, 스크롤 및 직전 캡처 반복.
//!
//! 스크롤 캡처 상태 전이(서비스 틱 250 ms가 몬다):
//! `start_scroll_capture`(오버레이를 닫고 커서를 영역 가운데로) → 준비(`prepare_scroll_target`: 대상 창을 앞으로·권한 확인)
//! → 단계마다 [화면 찍기 → 이전 프레임과 겹침 찾기 → 이어 붙이기 → 휠 한 칸] → 끝(바닥 도달·완료 키·섬 [완료]·상한)
//! 또는 취소(Esc·섬 [취소]·다른 모드 시작·잠금). 환경이 바뀌어 끊기면(보안 화면·모니터 배치·대상 창 바뀜) 이어 붙인 부분까지 결과로 낸다.
//!
//! `ScrollStepPort`가 연결된 경우(`set_scroll_port`), 대상 준비·영역 캡처·매칭·휠 스크롤을
//! 전용 워커 스레드(`shookshok-scroll-worker`)에서 실행해 `Ink.lock()` 보유를 줄이고 섬 `[취소]` 즉시 반응을 보장한다.

use crate::ports::NO_ACCESSIBILITY_PERMISSION;
use crate::service::{InkService, ScrollStepPort, ACTION_PERM_AX};
use crate::state::{CaptureToastSource, IslandEvent, IslandHint, IslandKind};
use ink_domain::geometry::{Monitor, MonitorLayout, PhysPoint, PhysRect};
use ink_domain::image::{self, ScrollMatch};
use ink_domain::settings::ExcludedApp;
use ink_domain::shortcuts::{spoken_for, Platform};
use ink_domain::snapshot::{filter_windows_with_surfaces, CaptureKind, WindowInfo};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};

/// 한 장 캡처(모든 모니터·자유형)의 픽셀 상한 — BGRA 256 MB.
const MAX_CAPTURE_PIXELS: i64 = 64_000_000;
/// 스크롤 결과의 픽셀 상한 — BGRA 128 MB(이어 붙이는 동안 이전·현재 프레임 사본이 더 든다).
pub const MAX_SCROLL_PIXELS: i64 = 32_000_000;
/// 스크롤 결과 높이 상한(WebP 한계 16383 px과 같다 — 저장 형식과 상관없이 같은 결과).
pub const MAX_SCROLL_HEIGHT: u32 = 16_383;
pub const MAX_SCROLL_STEPS: u32 = 80;
/// 휠 한 칸 뒤 부드러운 스크롤이 멈추기를 기다리는 시간(틱이 250 ms라 실제로는 약 500 ms 간격).
pub const SCROLL_SETTLE_MS: u64 = 350;
/// 사용자가 마우스를 움직이면 잠시 멈추고, 이만큼 지나도 돌아오지 않으면 이어 붙인 부분으로 끝낸다.
const SCROLL_PAUSE_FINISH_MS: u64 = 2_000;
/// 보조 키를 누르고 있어 휠을 건너뛴 단계가 이만큼 이어지면 완료로 본다(완료 단축키를 길게 누르는 경우 등).
pub const MAX_SCROLL_SKIPS: u8 = 8;
/// 스크롤 영역 최소 크기(논리 pt). 휠 한 칸(최대 약 120 pt)보다 겹침이 넉넉해야 이어 붙일 수 있다.
pub const MIN_SCROLL_W_PT: f64 = 48.0;
pub const MIN_SCROLL_H_PT: f64 = 160.0;
/// 커서가 이만큼(물리 px) 넘게 움직이면 사용자가 손을 댄 것으로 본다.
pub const SCROLL_CURSOR_SLOP: u32 = 3;

/// 스크롤 한 프레임을 받아 이어 붙인 결과(서비스·실기 진단 도구가 같은 상태 규칙을 공유한다).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollFrameOutcome {
    Initial { height: u32 },
    Stitched { matched: ScrollMatch, height: u32 },
    Unchanged { skipped: bool, unchanged: u8 },
    ReachedBottom,
    HitLimit,
    NoMatch,
}

/// 프레임 시퀀스를 받아 겹침을 찾고 세로로 이어 붙이는 상태기.
pub struct ScrollStitcher {
    w: u32,
    h: u32,
    step_hint: Option<u32>,
    unchanged: u8,
    previous: Vec<u8>,
    image: Vec<u8>,
}

impl ScrollStitcher {
    pub fn new(w: u32, h: u32) -> Self {
        Self::with_step_hint(w, h, None)
    }

    pub fn with_step_hint(w: u32, h: u32, step_hint: Option<u32>) -> Self {
        Self { w, h, step_hint, unchanged: 0, previous: Vec::new(), image: Vec::new() }
    }

    pub fn height(&self) -> u32 {
        let stride = self.w as usize * 4;
        self.image.len().checked_div(stride).unwrap_or(0) as u32
    }

    pub fn into_image(self) -> Vec<u8> {
        self.image
    }

    pub fn push_frame(&mut self, pixels: Vec<u8>, after_skip: bool) -> ScrollFrameOutcome {
        if self.previous.is_empty() {
            self.image = pixels.clone();
            self.previous = pixels;
            return ScrollFrameOutcome::Initial { height: self.height() };
        }
        let Some(matched) = image::vertical_scroll_match_with_hint(self.w, self.h, &self.previous, &pixels, self.step_hint) else {
            return ScrollFrameOutcome::NoMatch;
        };
        if matched.offset == 0 {
            if !after_skip {
                self.unchanged = self.unchanged.saturating_add(1);
                if self.unchanged >= 2 {
                    return ScrollFrameOutcome::ReachedBottom;
                }
            }
            self.previous = pixels;
            return ScrollFrameOutcome::Unchanged { skipped: after_skip, unchanged: self.unchanged };
        }
        let next_height = self.height() as usize + matched.offset as usize;
        if next_height > MAX_SCROLL_HEIGHT as usize || next_height as i64 * i64::from(self.w) > MAX_SCROLL_PIXELS {
            return ScrollFrameOutcome::HitLimit;
        }
        self.unchanged = 0;
        let height = image::stitch_vertical_scroll(&mut self.image, self.w, self.h, &pixels, matched);
        self.previous = pixels;
        ScrollFrameOutcome::Stitched { matched, height }
    }
}

enum ScrollJob {
    Prepare {
        gen: u64,
        expected_cursor: PhysPoint,
        cancel: Arc<AtomicBool>,
    },
    Step {
        gen: u64,
        monitor: Monitor,
        rect: PhysRect,
        expected_cursor: PhysPoint,
        stitcher: ScrollStitcher,
        skipped: bool,
        steps: u32,
        cancel: Arc<AtomicBool>,
        finish: Arc<AtomicBool>,
    },
}

enum ScrollStepResult {
    Cancelled,
    CaptureError(String),
    Done {
        frame_outcome: ScrollFrameOutcome,
        scroll_res: Option<Result<bool, String>>,
    },
}

enum ScrollDone {
    Prepared {
        gen: u64,
        result: Result<(), String>,
    },
    Step {
        gen: u64,
        stitcher: ScrollStitcher,
        outcome: ScrollStepResult,
    },
    WorkerPanicked {
        gen: u64,
        stitcher: Option<ScrollStitcher>,
    },
}

pub(crate) struct ScrollWorker {
    job_tx: Option<mpsc::Sender<ScrollJob>>,
    done_rx: mpsc::Receiver<ScrollDone>,
    pending: usize,
    next_gen: u64,
    done_count: Arc<Mutex<u64>>,
    consumed_count: u64,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl ScrollWorker {
    /// 워커 스레드를 띄운다. 스레드를 만들지 못하면 `None` — 호출 쪽은 기존 동기 경로를 쓴다.
    fn start(
        mut port: Box<dyn ScrollStepPort>,
        tick_wake: Arc<Mutex<Option<mpsc::SyncSender<()>>>>,
    ) -> Option<Self> {
        let (job_tx, job_rx) = mpsc::channel::<ScrollJob>();
        let (done_tx, done_rx) = mpsc::channel::<ScrollDone>();
        let done_count = Arc::new(Mutex::new(0u64));
        let done_count_bg = done_count.clone();
        let thread = std::thread::Builder::new()
            .name("shookshok-scroll-worker".into())
            .spawn(move || {
                while let Ok(job) = job_rx.recv() {
                    let mut panicked = false;
                    let done = match job {
                        ScrollJob::Prepare { gen, expected_cursor, cancel } => {
                            if cancel.load(Ordering::Acquire) {
                                ScrollDone::Prepared { gen, result: Ok(()) }
                            } else {
                                match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                    port.prepare_scroll_target_at(expected_cursor, SCROLL_CURSOR_SLOP)
                                })) {
                                    Ok(result) => ScrollDone::Prepared { gen, result },
                                    Err(_) => {
                                        panicked = true;
                                        log::error!("scroll worker panicked during prepare");
                                        ScrollDone::WorkerPanicked { gen, stitcher: None }
                                    }
                                }
                            }
                        }
                        ScrollJob::Step {
                            gen,
                            monitor,
                            rect,
                            expected_cursor,
                            mut stitcher,
                            skipped,
                            steps,
                            cancel,
                            finish,
                        } => {
                            if cancel.load(Ordering::Acquire) {
                                ScrollDone::Step { gen, stitcher, outcome: ScrollStepResult::Cancelled }
                            } else {
                                match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| port.capture_region(&monitor, rect))) {
                                    Err(_) => {
                                        panicked = true;
                                        log::error!("scroll worker panicked during capture_region");
                                        ScrollDone::WorkerPanicked { gen, stitcher: Some(stitcher) }
                                    }
                                    Ok(Err(e)) => ScrollDone::Step {
                                        gen,
                                        stitcher,
                                        outcome: ScrollStepResult::CaptureError(e),
                                    },
                                    Ok(Ok(pixels)) => {
                                        if cancel.load(Ordering::Acquire) {
                                            ScrollDone::Step { gen, stitcher, outcome: ScrollStepResult::Cancelled }
                                        } else {
                                            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                                let outcome = stitcher.push_frame(pixels, skipped);
                                                (stitcher, outcome)
                                            })) {
                                                Err(_) => {
                                                    panicked = true;
                                                    log::error!("scroll worker panicked during push_frame");
                                                    ScrollDone::WorkerPanicked { gen, stitcher: None }
                                                }
                                                Ok((stitcher, frame_outcome)) => {
                                                    let can_continue = matches!(
                                                        frame_outcome,
                                                        ScrollFrameOutcome::Initial { .. }
                                                            | ScrollFrameOutcome::Stitched { .. }
                                                            | ScrollFrameOutcome::Unchanged { .. }
                                                    );
                                                    let need_scroll = can_continue
                                                        && steps < MAX_SCROLL_STEPS
                                                        && !cancel.load(Ordering::Acquire)
                                                        && !finish.load(Ordering::Acquire);
                                                    if need_scroll {
                                                        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                                                            port.scroll_down_at(expected_cursor, SCROLL_CURSOR_SLOP)
                                                        })) {
                                                            Ok(res) => ScrollDone::Step {
                                                                gen,
                                                                stitcher,
                                                                outcome: ScrollStepResult::Done {
                                                                    frame_outcome,
                                                                    scroll_res: Some(res),
                                                                },
                                                            },
                                                            Err(_) => {
                                                                panicked = true;
                                                                log::error!("scroll worker panicked during scroll_down");
                                                                ScrollDone::WorkerPanicked { gen, stitcher: Some(stitcher) }
                                                            }
                                                        }
                                                    } else {
                                                        ScrollDone::Step {
                                                            gen,
                                                            stitcher,
                                                            outcome: ScrollStepResult::Done {
                                                                frame_outcome,
                                                                scroll_res: None,
                                                            },
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    };
                    let _ = done_tx.send(done);
                    {
                        let mut c = done_count_bg.lock().unwrap_or_else(|e| e.into_inner());
                        *c = c.saturating_add(1);
                    }
                    if let Some(wake) = tick_wake.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                        let _ = wake.try_send(());
                    }
                    if panicked {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self {
            job_tx: Some(job_tx),
            done_rx,
            pending: 0,
            next_gen: 0,
            done_count,
            consumed_count: 0,
            thread: Some(thread),
        })
    }

    fn alloc_gen(&mut self) -> u64 {
        self.next_gen = self.next_gen.saturating_add(1);
        self.next_gen
    }

    /// 작업을 넘긴다. 워커가 사라져 받지 못하면 작업을 그대로 돌려준다(호출 쪽이 동기 경로로 되돌린다).
    fn enqueue(&mut self, job: ScrollJob) -> Result<(), Box<ScrollJob>> {
        let Some(tx) = &self.job_tx else { return Err(Box::new(job)) };
        match tx.send(job) {
            Ok(()) => {
                self.pending += 1;
                Ok(())
            }
            Err(mpsc::SendError(job)) => Err(Box::new(job)),
        }
    }
}

impl Drop for ScrollWorker {
    fn drop(&mut self) {
        self.job_tx.take();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[derive(Clone)]
pub(crate) enum RepeatTarget {
    Desktop,
    QuickScreen,
    ActiveWindow {
        quick_policy: bool,
    },
    Window {
        handle: u64,
        pid: u32,
        quick_policy: bool,
    },
    Region {
        rect: PhysRect,
        layout: String,
        source: CaptureToastSource,
        quick_policy: bool,
        polygon: Option<Vec<PhysPoint>>,
    },
    Scroll {
        rect: PhysRect,
        layout: String,
    },
}

pub(crate) struct ScrollSession {
    gen: u64,
    rect: PhysRect,
    monitor: Monitor,
    layout: String,
    cursor: PhysPoint,
    original_cursor: PhysPoint,
    app: Option<String>,
    due_ms: u64,
    /// 대상 창 준비(`prepare_scroll_target`)를 마쳤는지 — 오버레이가 완전히 사라진 다음 틱에 한다.
    armed: bool,
    in_flight: bool,
    cancel: Arc<AtomicBool>,
    finish: Arc<AtomicBool>,
    pending_finish: Option<bool>,
    steps: u32,
    /// 직전 단계에서 휠을 건너뛰었는지(그 다음 프레임이 같아도 "바닥 도달"로 세지 않는다).
    skipped: bool,
    skips: u8,
    paused_since: Option<u64>,
    stitcher: Option<ScrollStitcher>,
}

impl InkService {
    /// 스크롤 캡처 스텝·매칭을 잠금 밖 워커 스레드로 오프로드할 포트를 연결한다.
    /// 워커 스레드를 띄우지 못하면 `false`이고 기존 동기 경로(`ports.screen`·`ports.monitors`)를 그대로 쓴다.
    pub fn set_scroll_port(&mut self, port: Box<dyn ScrollStepPort>) -> bool {
        let wake = self.rec.share_tick_wake();
        self.rec.scroll_worker = ScrollWorker::start(port, wake);
        self.rec.scroll_worker.is_some()
    }

    /// 스크롤 워커가 작업을 받지 못하면(스레드가 사라짐) 워커를 떼고 이 세션을 동기 경로로 잇는다.
    /// 단계 작업이 쥐고 가던 이어 붙이기 상태는 돌려받아 그대로 이어 쓴다.
    fn submit_scroll_job(&mut self, mut session: ScrollSession, job: ScrollJob) {
        let sent = match self.rec.scroll_worker.as_mut() {
            Some(w) => w.enqueue(job),
            None => Err(Box::new(job)),
        };
        match sent {
            Ok(()) => session.in_flight = true,
            Err(job) => {
                log::warn!("scroll worker unavailable; falling back to the synchronous path");
                self.rec.scroll_worker = None;
                session.in_flight = false;
                if let ScrollJob::Step { stitcher, .. } = *job {
                    session.stitcher = Some(stitcher);
                }
            }
        }
        self.cap.scroll = Some(session);
    }

    /// 진행 중인 스크롤 워커 작업이 있는지(시험 폴링용).
    pub fn has_pending_scroll_work(&self) -> bool {
        self.rec.scroll_worker.as_ref().is_some_and(|w| w.pending > 0)
    }

    /// 완료되어 메인 스레드 커밋을 기다리는 스크롤 워커 결과가 있는지(`next_tick_delay` 연동용).
    pub fn has_ready_scroll_work(&self) -> bool {
        self.rec.scroll_worker.as_ref().is_some_and(|w| {
            let done = *w.done_count.lock().unwrap_or_else(|e| e.into_inner());
            done > w.consumed_count
        })
    }

    /// 녹화 또는 스크롤 워커에서 메인 스레드 반영을 기다리는 완료 결과가 있는지.
    pub fn has_ready_async_work(&self) -> bool {
        self.has_ready_record_work() || self.has_ready_scroll_work()
    }

    pub(crate) fn fixed_capture_size(&self) -> (i32, i32) {
        let size = |path, default| self.settings.get(path).and_then(|v| v.as_i64()).unwrap_or(default).clamp(1, 8192) as i32;
        (size("capture.fixedWidth", 640), size("capture.fixedHeight", 480))
    }

    pub(crate) fn capture_desktop(&mut self) {
        self.window_notice_jit_armed = false;
        if self.secure_blocked() {
            return;
        }
        if !self.prepare_zoom_for_capture() {
            return;
        }
        self.end_capture();
        self.end_draw_for_switch();
        let layout = self.ports.monitors.layout();
        let rect = layout.virtual_bounds();
        if rect.is_empty() || rect.area() > MAX_CAPTURE_PIXELS {
            self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.screenError")));
            return;
        }
        self.capture_rect_now(rect, layout, false, CaptureToastSource::Desktop);
    }

    /// 마지막 캡처를 같은 방식으로 다시 찍는다. 이번 실행에서 찍은 것이 없으면 저장된 직전 범위(Shift+F1과 같음)로.
    pub fn repeat_capture(&mut self, fallback_handle: Option<u64>) {
        self.window_notice_jit_armed = false;
        let Some(target) = self.cap.repeat.clone() else {
            self.capture_last_range();
            return;
        };
        if self.secure_blocked() {
            return;
        }
        match target {
            RepeatTarget::Desktop => self.capture_desktop(),
            RepeatTarget::QuickScreen => self.capture_quick_screen(),
            RepeatTarget::ActiveWindow { quick_policy } => self.capture_active_window_with(fallback_handle, quick_policy),
            RepeatTarget::Window { handle, pid, quick_policy } => {
                if !self.prepare_zoom_for_capture() {
                    return;
                }
                self.end_capture();
                self.end_draw_for_switch();
                let layout = self.ports.monitors.layout();
                if let Some(window) = self.current_windows(&layout).into_iter().find(|w| w.handle == handle && w.pid == pid) {
                    self.cancel_delay_quiet();
                    self.shoot_window_with(window, false, quick_policy, CaptureToastSource::WindowPick);
                } else {
                    self.island(IslandEvent::new(IslandKind::Info, self.t("island.window.none")));
                }
            }
            RepeatTarget::Region { rect, layout, source, quick_policy, polygon } => {
                let current = self.ports.monitors.layout();
                if layout != current.fingerprint() {
                    self.island(IslandEvent::new(IslandKind::Info, self.t("island.capture.displayChanged")));
                    return;
                }
                if !self.prepare_zoom_for_capture() {
                    return;
                }
                self.end_capture();
                self.end_draw_for_switch();
                self.capture_shape_now(rect, current, quick_policy, source, polygon);
            }
            RepeatTarget::Scroll { rect, layout } => {
                let current = self.ports.monitors.layout();
                if layout != current.fingerprint() {
                    self.island(IslandEvent::new(IslandKind::Info, self.t("island.capture.displayChanged")));
                    return;
                }
                if !self.prepare_zoom_for_capture() {
                    return;
                }
                self.end_capture();
                self.end_draw_for_switch();
                if !self.scroll_needs_permission() {
                    self.start_scroll_capture(rect, current);
                }
            }
        }
    }

    /// main의 v3 창 목록 규약(CORE-05/NEW-02): `surfaces()`를 먼저 불러 우리 앱 창 역할을 갱신한 뒤 거른다.
    fn current_windows(&self, layout: &MonitorLayout) -> Vec<WindowInfo> {
        let surfaces = self.ports.windows.surfaces();
        let raw = self.ports.windows.windows();
        let excluded: Vec<ExcludedApp> = self.excluded_apps();
        filter_windows_with_surfaces(&raw, layout, std::process::id(), &excluded, &surfaces, false)
    }

    /// 맥: 스크롤 캡처는 휠 사건을 보내야 해서 손쉬운 사용이 필요하다. 없으면 권한 안내를 띄우고 true.
    pub(crate) fn scroll_needs_permission(&mut self) -> bool {
        let Some(p) = self.refresh_permissions() else { return false };
        if p.accessibility {
            return false;
        }
        self.island(self.scroll_permission_island());
        true
    }

    fn scroll_permission_island(&self) -> IslandEvent {
        IslandEvent::new(IslandKind::Problem, self.t("island.capture.scrollNeedsAx"))
            .detail(self.t("island.perm.screenDetail"))
            .button(&self.t("island.perm.openAxBtn"), ACTION_PERM_AX, None)
    }

    pub(crate) fn finish_custom_selection(&mut self, id: u64, mut points: Vec<PhysPoint>) {
        let Some(snap) = self.snapshot.as_ref().filter(|s| s.id == id && s.kind.uses_custom_selection()) else {
            return;
        };
        if self.session() != Some(id) {
            return;
        }
        // 고정 영역 Enter: 키를 받은 창(포커스)과 커서가 있는 모니터가 다를 수 있다 — 점 없이 오면 지금 OS 커서 기준
        if points.is_empty() && snap.kind == CaptureKind::Fixed {
            points.push(self.ports.monitors.cursor());
        }
        let Some(start) = points.first().copied() else {
            return;
        };
        let monitor = if snap.kind == CaptureKind::Fixed { snap.layout.nearest(start) } else { snap.layout.monitor_at(start) };
        let Some(mon) = monitor.filter(|m| !m.bounds.is_empty()) else {
            self.island(IslandEvent::new(IslandKind::Info, self.t("island.capture.displayChanged")));
            return;
        };
        let (bounds, scale, kind) = (mon.bounds, mon.scale, snap.kind);
        match kind {
            CaptureKind::Fixed if points.len() == 1 => {
                let (w, h) = self.fixed_capture_size();
                let (w, h) = (w.min(bounds.w), h.min(bounds.h));
                let x = (start.x - w / 2).clamp(bounds.x, bounds.right() - w);
                let y = (start.y - h / 2).clamp(bounds.y, bounds.bottom() - h);
                self.finish_shape(PhysRect::new(x, y, w, h), false, false, CaptureToastSource::Fixed, None);
            }
            CaptureKind::Freehand => {
                let bounds = snap.layout.virtual_bounds();
                let Some(points) = points
                    .into_iter()
                    .take(4096)
                    .map(|p| clamp_point(bounds, p))
                    .collect::<Option<Vec<_>>>()
                else {
                    return;
                };
                let rect = points.iter().fold(PhysRect::default(), |r, &p| r.union(&PhysRect::new(p.x, p.y, 1, 1)));
                if points.len() >= 3 && rect.w > 2 && rect.h > 2 && rect.area() <= MAX_CAPTURE_PIXELS {
                    // 마스크 결과가 전부 투명하면(선만 그은 경우) `finish_rect`가 같은 안내를 띄우고 고르기를 이어 간다
                    self.finish_shape(rect, false, false, CaptureToastSource::Freehand, Some(points));
                } else {
                    self.island(IslandEvent::new(IslandKind::Info, self.t("island.capture.freehandTooSmall")));
                }
            }
            CaptureKind::Scroll if points.len() == 2 => {
                let (Some(a), Some(b)) =
                    (clamp_point(bounds, start), clamp_point(bounds, points[1]))
                else {
                    return;
                };
                let rect = PhysRect::spanning(a, b);
                let min_w = (MIN_SCROLL_W_PT * scale).round() as i32;
                let min_h = (MIN_SCROLL_H_PT * scale).round() as i32;
                if rect.w >= min_w && rect.h >= min_h && rect.area() <= MAX_SCROLL_PIXELS {
                    let layout = snap.layout.clone();
                    self.start_scroll_capture(rect, layout);
                } else {
                    self.island(IslandEvent::new(IslandKind::Info, self.t("island.capture.scrollBounds")));
                }
            }
            _ => {}
        }
    }

    fn start_scroll_capture(&mut self, rect: PhysRect, layout: MonitorLayout) {
        let center = PhysPoint { x: rect.x + rect.w / 2, y: rect.y + rect.h / 2 };
        let Some(monitor) = layout.monitor_at(center).filter(|m| m.bounds.intersect(&rect) == Some(rect)).cloned() else {
            self.end_capture();
            self.island(IslandEvent::new(IslandKind::Info, self.t("island.capture.scrollBounds")));
            return;
        };
        let app = self.current_windows(&layout).into_iter().find(|w| w.rect.contains(center)).map(|w| w.exe.trim_end_matches(".exe").to_owned());
        self.end_capture_quiet();
        self.dismiss_capture_toast();
        self.ports.overlay.cancel_afterimage();
        let original_cursor = self.ports.monitors.cursor();
        self.ports.monitors.set_cursor(center);
        let cursor = self.ports.monitors.cursor();
        if !rect.contains(cursor) {
            self.ports.monitors.set_cursor(original_cursor);
            self.island(IslandEvent::new(IslandKind::Info, self.t("island.capture.scrollNoMovement")));
            return;
        }
        self.cancel_delay_quiet();
        let step_hint = self.ports.monitors.scroll_step_px(&monitor);
        let gen = self.rec.scroll_worker.as_mut().map_or(0, ScrollWorker::alloc_gen);
        self.cap.scroll = Some(ScrollSession {
            gen,
            rect,
            monitor,
            layout: layout.fingerprint(),
            app,
            original_cursor,
            cursor,
            due_ms: self.clock_ms() + SCROLL_SETTLE_MS,
            armed: false,
            in_flight: false,
            cancel: Arc::new(AtomicBool::new(false)),
            finish: Arc::new(AtomicBool::new(false)),
            pending_finish: None,
            steps: 0,
            skipped: false,
            skips: 0,
            paused_since: None,
            stitcher: Some(ScrollStitcher::with_step_hint(rect.w as u32, rect.h as u32, step_hint)),
        });
        // 스크롤하는 동안에는 고르기 화면이 없어 Esc가 오지 않는다 — 지연 캡처처럼 전역으로 잠시 빌린다
        self.hold_cancel_esc();
        self.island(self.scroll_island());
    }

    pub(crate) fn scroll_island(&self) -> IslandEvent {
        let finish_key = self.registered.contains_key("scroll").then(|| self.key_text("scroll")).flatten();
        let cancel_key = self.rec.delay_esc.as_ref().map(|_| {
            let combo = self.settings.shortcut("c-cancel");
            let raw = if combo.is_empty() { "Esc" } else { combo };
            if self.platform == Platform::Mac {
                spoken_for(raw, Platform::Mac, self.lang())
            } else {
                raw.to_string()
            }
        });
        let mut ev = IslandEvent::new(IslandKind::Mode, self.t("island.capture.scrolling"))
            .variant("scroll")
            .button(&self.t("island.capture.scrollFinish"), "capture.scrollFinish", finish_key.as_deref())
            .secondary(&self.t("island.capture.scrollCancel"), "capture.scrollCancel", cancel_key.as_deref());
        ev.mode = Some("scroll".into());
        if let Some(s) = self.cap.scroll.as_ref() {
            ev.avoid_rect = Some(s.rect);
            ev.monitor_id = Some(s.monitor.id);
        }
        if let Some(key) = cancel_key {
            ev.hints = vec![IslandHint { key, label: self.t("island.hint.cancel") }];
        }
        ev
    }

    fn recover_scroll_after_panic(&mut self, session: ScrollSession) {
        let h = session.stitcher.as_ref().map_or(0, ScrollStitcher::height);
        if h > session.rect.h as u32 {
            self.deliver_scroll(session, true);
        } else {
            self.close_scroll(&session);
            self.island(IslandEvent::new(IslandKind::Problem, self.t("island.capture.screenError")));
        }
    }

    fn poll_scroll_worker(&mut self, now: u64) {
        let mut drained = Vec::new();
        let mut disconnected = false;
        if let Some(w) = self.rec.scroll_worker.as_mut() {
            loop {
                match w.done_rx.try_recv() {
                    Ok(done) => drained.push(done),
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
            let n = drained.len();
            if n > 0 {
                w.pending = w.pending.saturating_sub(n);
                w.consumed_count = w.consumed_count.saturating_add(n as u64);
            }
        }
        if disconnected {
            self.rec.scroll_worker = None;
        }
        for done in drained {
            match done {
                ScrollDone::Prepared { gen, result } => {
                    let Some(mut session) = self.cap.scroll.take() else { continue };
                    if session.gen != gen || session.cancel.load(Ordering::Acquire) {
                        self.cap.scroll = Some(session);
                        continue;
                    }
                    session.in_flight = false;
                    if let Some(incomplete) = session.pending_finish.take() {
                        self.deliver_scroll(session, incomplete);
                        continue;
                    }
                    match result {
                        Ok(()) => {
                            session.armed = true;
                            session.due_ms = now.max(self.clock_ms()) + SCROLL_SETTLE_MS;
                            self.cap.scroll = Some(session);
                        }
                        Err(e) => {
                            log::info!("scroll capture target: {e}");
                            self.close_scroll(&session);
                            let ev = if e.starts_with(NO_ACCESSIBILITY_PERMISSION) {
                                self.scroll_permission_island()
                            } else {
                                IslandEvent::new(IslandKind::Info, self.t("island.capture.scrollNoTarget"))
                            };
                            self.island(ev);
                        }
                    }
                }
                ScrollDone::Step { gen, stitcher, outcome } => {
                    let Some(mut session) = self.cap.scroll.take() else { continue };
                    if session.gen != gen || session.cancel.load(Ordering::Acquire) {
                        self.cap.scroll = Some(session);
                        continue;
                    }
                    session.stitcher = Some(stitcher);
                    session.in_flight = false;
                    match outcome {
                        ScrollStepResult::Cancelled => {
                            self.cap.scroll = Some(session);
                        }
                        ScrollStepResult::CaptureError(e) => {
                            let h = session.stitcher.as_ref().map_or(0, ScrollStitcher::height);
                            if e.starts_with(crate::ports::NO_SCREEN_PERMISSION) && h <= session.rect.h as u32 {
                                log::warn!("scroll capture screen permission missing: {e}");
                                self.close_scroll(&session);
                                self.island(self.no_screen_permission_island());
                            } else {
                                log::info!("scroll capture stopped: region capture failed after {} steps: {e}", session.steps);
                                self.deliver_scroll(session, true);
                            }
                        }
                        ScrollStepResult::Done { frame_outcome, scroll_res } => {
                            log::debug!("scroll capture step {}: {:?}", session.steps, frame_outcome);
                            match frame_outcome {
                                ScrollFrameOutcome::Initial { .. } | ScrollFrameOutcome::Stitched { .. } | ScrollFrameOutcome::Unchanged { .. } => {}
                                ScrollFrameOutcome::ReachedBottom => {
                                    self.deliver_scroll(session, false);
                                    continue;
                                }
                                ScrollFrameOutcome::HitLimit | ScrollFrameOutcome::NoMatch => {
                                    log::info!("scroll capture stopped: {frame_outcome:?} after {} steps", session.steps);
                                    self.deliver_scroll(session, true);
                                    continue;
                                }
                            }
                            if let Some(incomplete) = session.pending_finish.take() {
                                self.deliver_scroll(session, incomplete);
                                continue;
                            }
                            if session.steps >= MAX_SCROLL_STEPS {
                                self.deliver_scroll(session, true);
                                continue;
                            }
                            match scroll_res {
                                Some(Ok(true)) => {
                                    session.steps += 1;
                                    session.skipped = false;
                                    session.skips = 0;
                                    session.due_ms = now.max(self.clock_ms()) + SCROLL_SETTLE_MS;
                                    self.cap.scroll = Some(session);
                                }
                                Some(Ok(false)) => {
                                    session.skipped = true;
                                    session.skips += 1;
                                    if session.skips >= MAX_SCROLL_SKIPS {
                                        self.deliver_scroll(session, false);
                                    } else {
                                        session.due_ms = now.max(self.clock_ms()) + SCROLL_SETTLE_MS;
                                        self.cap.scroll = Some(session);
                                    }
                                }
                                Some(Err(e)) => {
                                    log::info!("scroll capture stopped: {e}");
                                    let h = session.stitcher.as_ref().map_or(0, ScrollStitcher::height);
                                    if e.starts_with(NO_ACCESSIBILITY_PERMISSION) && h <= session.rect.h as u32 {
                                        self.close_scroll(&session);
                                        self.island(self.scroll_permission_island());
                                    } else {
                                        self.deliver_scroll(session, true);
                                    }
                                }
                                None => {
                                    let incomplete = !session.finish.load(Ordering::Acquire);
                                    self.deliver_scroll(session, incomplete);
                                }
                            }
                        }
                    }
                }
                ScrollDone::WorkerPanicked { gen, stitcher } => {
                    self.rec.scroll_worker = None;
                    let Some(mut session) = self.cap.scroll.take() else { continue };
                    if session.gen != gen || session.cancel.load(Ordering::Acquire) {
                        self.cap.scroll = Some(session);
                        continue;
                    }
                    if let Some(st) = stitcher {
                        session.stitcher = Some(st);
                    }
                    session.in_flight = false;
                    self.recover_scroll_after_panic(session);
                }
            }
        }
        if disconnected && self.cap.scroll.as_ref().is_some_and(|s| s.in_flight) {
            if let Some(mut session) = self.cap.scroll.take() {
                session.in_flight = false;
                self.recover_scroll_after_panic(session);
            }
        }
    }

    pub(crate) fn tick_scroll_capture(&mut self, now: u64) {
        self.poll_scroll_worker(now);
        if self.cap.scroll.as_ref().is_some_and(|s| s.in_flight) {
            return;
        }
        if !self.cap.scroll.as_ref().is_some_and(|s| now >= s.due_ms) {
            return;
        }
        let Some(mut session) = self.cap.scroll.take() else {
            return;
        };
        // 환경이 바뀌면 더 찍을 수 없다 — 이어 붙인 부분까지는 맞으니 결과로 낸다
        if self.ports.probe.secure_desktop() || self.ports.monitors.layout().fingerprint() != session.layout {
            self.deliver_scroll(session, true);
            return;
        }
        // 사용자가 마우스를 잡으면 잠시 멈추고, 돌아오지 않으면 이어 붙인 부분으로 끝낸다.
        // 전경 창 비교는 하지 않는다 — 맥은 오버레이가 닫히고 섬이 바뀌는 사이 앞쪽 창 값이 늦게 흔들려(실기 2026-12-02:
        // 한 단계 뒤 멈춤) 오판한다. 대상이 바뀌는 경우는 Windows `scroll_down`(커서 아래 대상 창 일치 확인 → Err)과 겹침 실패(NoMatch)가 이미 막는다.
        let cursor = self.ports.monitors.cursor();
        let moved = cursor.x.abs_diff(session.cursor.x) > SCROLL_CURSOR_SLOP || cursor.y.abs_diff(session.cursor.y) > SCROLL_CURSOR_SLOP;
        if moved {
            let since = *session.paused_since.get_or_insert(now);
            if now.saturating_sub(since) >= SCROLL_PAUSE_FINISH_MS {
                log::info!("scroll capture finished: pointer moved away for {SCROLL_PAUSE_FINISH_MS} ms after {} steps", session.steps);
                self.deliver_scroll(session, false);
            } else {
                self.cap.scroll = Some(session);
            }
            return;
        }
        session.paused_since = None;

        // 비동기 스크롤 워커 경로
        if self.rec.scroll_worker.is_some() {
            if !session.armed {
                let job = ScrollJob::Prepare {
                    gen: session.gen,
                    expected_cursor: session.cursor,
                    cancel: session.cancel.clone(),
                };
                self.submit_scroll_job(session, job);
                return;
            }
            let Some(stitcher) = session.stitcher.take() else {
                self.deliver_scroll(session, true);
                return;
            };
            let job = ScrollJob::Step {
                gen: session.gen,
                monitor: session.monitor.clone(),
                rect: session.rect,
                expected_cursor: session.cursor,
                stitcher,
                skipped: session.skipped,
                steps: session.steps,
                cancel: session.cancel.clone(),
                finish: session.finish.clone(),
            };
            self.submit_scroll_job(session, job);
            return;
        }

        // 동기 경로(워커 포트 미연결 시험 호환)
        if !session.armed {
            match self.ports.monitors.prepare_scroll_target_at(session.cursor, SCROLL_CURSOR_SLOP) {
                Ok(()) => {
                    session.armed = true;
                    session.due_ms = now.max(self.clock_ms()) + SCROLL_SETTLE_MS;
                    self.cap.scroll = Some(session);
                }
                Err(e) => {
                    log::info!("scroll capture target: {e}");
                    self.close_scroll(&session);
                    let ev = if e.starts_with(NO_ACCESSIBILITY_PERMISSION) {
                        self.scroll_permission_island()
                    } else {
                        IslandEvent::new(IslandKind::Info, self.t("island.capture.scrollNoTarget"))
                    };
                    self.island(ev);
                }
            }
            return;
        }
        let pixels = match self.ports.screen.capture_region(&session.monitor, session.rect) {
            Ok(px) => px,
            Err(e) if e.starts_with(crate::ports::NO_SCREEN_PERMISSION) && session.stitcher.as_ref().map_or(0, ScrollStitcher::height) <= session.rect.h as u32 => {
                log::warn!("scroll capture screen permission missing: {e}");
                self.close_scroll(&session);
                self.island(self.no_screen_permission_island());
                return;
            }
            Err(e) => {
                log::info!("scroll capture stopped: region capture failed after {} steps: {e}", session.steps);
                self.deliver_scroll(session, true);
                return;
            }
        };
        let Some(stitcher) = session.stitcher.as_mut() else {
            self.deliver_scroll(session, true);
            return;
        };
        let outcome = stitcher.push_frame(pixels, session.skipped);
        // 실기 진단(SCREEN_INK_LOG=debug): 단계마다 고른 오프셋·고정 띠·누적 높이
        log::debug!("scroll capture step {}: {:?}", session.steps, outcome);
        match outcome {
            ScrollFrameOutcome::Initial { .. } | ScrollFrameOutcome::Stitched { .. } | ScrollFrameOutcome::Unchanged { .. } => {}
            ScrollFrameOutcome::ReachedBottom => {
                self.deliver_scroll(session, false);
                return;
            }
            ScrollFrameOutcome::HitLimit | ScrollFrameOutcome::NoMatch => {
                log::info!("scroll capture stopped: {outcome:?} after {} steps", session.steps);
                self.deliver_scroll(session, true);
                return;
            }
        }
        if session.steps >= MAX_SCROLL_STEPS {
            self.deliver_scroll(session, true);
            return;
        }
        match self.ports.monitors.scroll_down_at(session.cursor, SCROLL_CURSOR_SLOP) {
            Ok(true) => {
                session.steps += 1;
                session.skipped = false;
                session.skips = 0;
            }
            Ok(false) => {
                session.skipped = true;
                session.skips += 1;
                if session.skips >= MAX_SCROLL_SKIPS {
                    self.deliver_scroll(session, false);
                    return;
                }
            }
            Err(e) => {
                log::info!("scroll capture stopped: {e}");
                let h = session.stitcher.as_ref().map_or(0, ScrollStitcher::height);
                if e.starts_with(NO_ACCESSIBILITY_PERMISSION) && h <= session.rect.h as u32 {
                    self.close_scroll(&session);
                    self.island(self.scroll_permission_island());
                } else {
                    self.deliver_scroll(session, true);
                }
                return;
            }
        }
        session.due_ms = now.max(self.clock_ms()) + SCROLL_SETTLE_MS;
        self.cap.scroll = Some(session);
    }

    /// 스크롤 캡처를 버린다(Esc·섬 [취소]·다른 모드 시작·잠금). 없으면 아무 일도 없다.
    pub fn cancel_scroll_capture(&mut self) {
        if let Some(session) = self.cap.scroll.take() {
            session.cancel.store(true, Ordering::Release);
            self.close_scroll(&session);
        }
    }

    /// 지금까지 이어 붙인 부분으로 끝낸다(완료 단축키·섬 [완료]).
    pub fn finish_scroll_capture(&mut self) {
        self.finish_scroll_with(false);
    }

    /// 모니터 배치가 바뀌는 등 중간에 끊겼다 — 이어 붙인 부분까지 결과로 낸다.
    pub(crate) fn interrupt_scroll_capture(&mut self) {
        self.finish_scroll_with(true);
    }

    fn finish_scroll_with(&mut self, incomplete: bool) {
        let Some(mut session) = self.cap.scroll.take() else { return };
        if session.in_flight || session.stitcher.is_none() {
            session.finish.store(true, Ordering::Release);
            session.pending_finish = Some(incomplete);
            self.cap.scroll = Some(session);
        } else {
            self.deliver_scroll(session, incomplete);
        }
    }

    /// 스크롤 세션의 흔적을 모두 거둔다: 임시 Esc · 커서 · 섬.
    fn close_scroll(&mut self, session: &ScrollSession) {
        self.release_delay_esc();
        let p = self.ports.monitors.cursor();
        if p.x.abs_diff(session.cursor.x) <= SCROLL_CURSOR_SLOP && p.y.abs_diff(session.cursor.y) <= SCROLL_CURSOR_SLOP {
            self.ports.monitors.set_cursor(session.original_cursor);
        }
        self.island(IslandEvent::new(IslandKind::End, ""));
    }

    fn deliver_scroll(&mut self, mut session: ScrollSession, incomplete: bool) {
        self.close_scroll(&session);
        let w = session.rect.w as u32;
        let Some(stitcher) = session.stitcher.take() else {
            self.island(IslandEvent::new(IslandKind::Info, self.t("island.capture.scrollNoMovement")));
            return;
        };
        let h = stitcher.height();
        if h <= session.rect.h as u32 {
            self.island(IslandEvent::new(IslandKind::Info, self.t("island.capture.scrollNoMovement")));
            return;
        }
        let image = stitcher.into_image();
        self.cap.repeat = Some(RepeatTarget::Scroll { rect: session.rect, layout: session.layout });
        // 결과 높이는 영역보다 크다. rect는 배율·모니터 판정용(영역 위치)으로만 쓴다 — 판서로 넘기기는 없다.
        self.deliver_rect(
            session.rect,
            crate::capture::PreparedRect::new((w, h, image, session.app), false),
            false,
            false,
            CaptureToastSource::Scroll,
            None,
            incomplete,
        );
    }
}

fn clamp_point(bounds: PhysRect, point: PhysPoint) -> Option<PhysPoint> {
    if bounds.is_empty() {
        return None;
    }
    let right = bounds.x.checked_add(bounds.w)? - 1;
    let bottom = bounds.y.checked_add(bounds.h)? - 1;
    Some(PhysPoint {
        x: point.x.clamp(bounds.x, right),
        y: point.y.clamp(bounds.y, bottom),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 빈_캡처_경계에서_좌표를_제한해도_패닉하지_않는다() {
        let point = PhysPoint { x: 12, y: 34 };
        for bounds in [
            PhysRect::new(10, 20, 0, 10),
            PhysRect::new(10, 20, 10, -1),
            PhysRect::new(i32::MIN, i32::MIN, 0, 0),
        ] {
            assert_eq!(clamp_point(bounds, point), None, "{bounds:?}");
        }
    }
}
