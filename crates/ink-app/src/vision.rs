//! V 근거 엔진: 순수 계산 `ink-vision`을 `VisionSource`로 잇는다(08 §4.3·§4.7).
//!
//! 앱에서는 모니터마다 배경 스레드에서 정지 이미지를 전처리한다(`new`). 재생 시험은 같은 것을
//! 그 자리에서 끝까지 한다(`blocking`). 커서가 있는 모니터는 커서 주변 1024²를 먼저
//! (첫 강조용), 그다음 전체. 단계가 끝날 때마다 `on_ready`(→ 메인 스레드 `on_vision_ready`)를 부른다.
//! 질의는 메모리에서만 하고 기다리지 않는다 — 아직 준비 전이면 빈 답. 좌표는 가상 화면 물리 px.

use crate::ports::{Frame, VisionSource};
use ink_domain::geometry::{MonitorLayout, PhysPoint, PhysRect};
use ink_domain::recog::{VisionCand, VisionKind};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

/// 커서 주변 먼저 전처리할 반폭(08 §4.7 "커서 주변 1024² 먼저").
const ROI_HALF: u32 = 512;
/// 경계 맞춤 허용(±3 px, 08 §4.4-3).
const SNAP_TOL: i32 = 3;
/// 드래그 자석 후보를 모을 반경(물리 px). 자석이 잡는 거리(8 논리 px × 배율)보다 넉넉히.
const EDGE_RADIUS: i32 = 48;
/// 동시 전처리 워커 상한(다중 모니터·연타 시 스레드 폭증 방지).
const MAX_VISION_WORKERS: usize = 2;

type Ready = Arc<dyn Fn() + Send + Sync>;

struct Slot {
    /// 모니터 경계(가상 화면 물리 px)
    bounds: PhysRect,
    /// 커서 주변만 먼저 한 것(가상 화면 기준 범위와 함께). 전체가 끝나면 버린다.
    roi: Option<(PhysRect, Arc<ink_vision::Prepared>)>,
    full: Option<Arc<ink_vision::Prepared>>,
}

impl Slot {
    /// 사각형 `r` 전체를 덮는 전처리(`Arc` 복제 — 락 해제 후 잠금 없이 질의용).
    fn covering_arc(&self, r: PhysRect) -> Option<Arc<ink_vision::Prepared>> {
        if !inside(r, self.bounds) {
            return None;
        }
        if let Some(p) = self.full.as_ref() {
            return Some(Arc::clone(p));
        }
        self.roi.as_ref().filter(|(area, _)| inside(r, *area)).map(|(_, p)| Arc::clone(p))
    }

    fn at_arc(&self, p: PhysPoint) -> Option<Arc<ink_vision::Prepared>> {
        self.covering_arc(PhysRect::new(p.x, p.y, 1, 1))
    }

    fn origin(&self) -> (i32, i32) {
        (self.bounds.x, self.bounds.y)
    }
}

struct PendingJob {
    generation: u64,
    cancel: Arc<AtomicBool>,
    index: usize,
    bounds: PhysRect,
    frame: Frame,
    roi_at: Option<(u32, u32)>,
}

#[derive(Default)]
struct Inner {
    /// 모드마다 올라간다 — 늦게 끝난 지난 전처리는 버린다.
    generation: u64,
    cancel: Arc<AtomicBool>,
    slots: Vec<Slot>,
    pending: VecDeque<PendingJob>,
    active_workers: usize,
    worker_count: Arc<AtomicUsize>,
}

pub struct VisionEngine {
    inner: Arc<Mutex<Inner>>,
    on_ready: Ready,
    threaded: bool,
}

impl VisionEngine {
    /// 배경 스레드에서 전처리하고, 단계가 끝날 때마다 `on_ready`(어댑터가 메인 스레드로 넘김).
    pub fn new(on_ready: impl Fn() + Send + Sync + 'static) -> Self {
        Self { inner: Arc::default(), on_ready: Arc::new(on_ready), threaded: true }
    }

    /// `prepare`가 돌아올 때 모든 모니터 전처리가 끝나 있다(재생 시험·벤치).
    pub fn blocking() -> Self {
        Self { inner: Arc::default(), on_ready: Arc::new(|| {}), threaded: false }
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        lock(&self.inner)
    }

    fn slot_at(inner: &Inner, p: PhysPoint) -> Option<&Slot> {
        inner.slots.iter().find(|s| s.bounds.contains(p))
    }

    #[cfg(test)]
    fn worker_counter(&self) -> Arc<AtomicUsize> {
        self.lock().worker_count.clone()
    }
}

impl Drop for VisionEngine {
    fn drop(&mut self) {
        self.clear();
    }
}

fn lock(m: &Mutex<Inner>) -> MutexGuard<'_, Inner> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn inside(r: PhysRect, area: PhysRect) -> bool {
    r.x >= area.x && r.y >= area.y && r.right() <= area.right() && r.bottom() <= area.bottom()
}

fn shift(r: PhysRect, dx: i32, dy: i32) -> PhysRect {
    PhysRect::new(r.x + dx, r.y + dy, r.w, r.h)
}

/// 아직 같은 모드면 결과를 넣는다. 지난 모드의 것이면 `false`.
fn store(inner: &Mutex<Inner>, generation: u64, index: usize, put: impl FnOnce(&mut Slot)) -> bool {
    let mut g = lock(inner);
    if g.generation != generation {
        return false;
    }
    match g.slots.get_mut(index) {
        Some(s) => {
            put(s);
            true
        }
        None => false,
    }
}

/// 모니터 한 장의 전처리.
struct Job {
    inner: Arc<Mutex<Inner>>,
    ready: Ready,
    generation: u64,
    cancel: Arc<AtomicBool>,
    index: usize,
    bounds: PhysRect,
    frame: Frame,
}

impl Job {
    /// `roi_at` = 커서(이미지 좌표). 모니터가 1024²보다 크면 그 주변을 먼저 한다.
    fn run(self, roi_at: Option<(u32, u32)>) {
        let Job { inner, ready, generation, cancel, index, bounds, frame: f } = self;
        let (w, h) = (f.width, f.height);
        if let Some((cx, cy)) = roi_at.filter(|_| w > 2 * ROI_HALF || h > 2 * ROI_HALF) {
            let t = std::time::Instant::now();
            let p = ink_vision::prepare_roi_cancelable(&f.bgra, w, h, cx, cy, ROI_HALF, &cancel);
            if cancel.load(Ordering::Relaxed) {
                return;
            }
            let (x0, y0) = (cx.saturating_sub(ROI_HALF), cy.saturating_sub(ROI_HALF));
            let (x1, y1) = ((cx + ROI_HALF).min(w), (cy + ROI_HALF).min(h));
            let area = PhysRect::from_edges(bounds.x + x0 as i32, bounds.y + y0 as i32, bounds.x + x1 as i32, bounds.y + y1 as i32);
            log::debug!("vision roi monitor {} {:.1} ms", f.monitor_id, t.elapsed().as_secs_f64() * 1000.0);
            if !store(&inner, generation, index, |s| s.roi = Some((area, Arc::new(p)))) {
                return;
            }
            ready();
        }
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        let t = std::time::Instant::now();
        let p = ink_vision::prepare_shared_cancelable(f.bgra, w, h, &cancel);
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        log::debug!("vision full monitor {} {}x{} {:.1} ms", f.monitor_id, w, h, t.elapsed().as_secs_f64() * 1000.0);
        if store(&inner, generation, index, |s| {
            s.full = Some(Arc::new(p));
            s.roi = None;
        }) {
            ready();
        }
    }
}

/// 패닉 시에도 `active_workers`를 정확히 감소시키는 가드.
struct WorkerGuard {
    inner: Arc<Mutex<Inner>>,
    armed: bool,
}

impl WorkerGuard {
    fn new(inner: Arc<Mutex<Inner>>) -> Self {
        Self { inner, armed: true }
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for WorkerGuard {
    fn drop(&mut self) {
        if self.armed {
            let mut g = lock(&self.inner);
            g.active_workers = g.active_workers.saturating_sub(1);
            g.worker_count.store(g.active_workers, Ordering::Release);
        }
    }
}

fn run_pending_job(inner: &Arc<Mutex<Inner>>, ready: &Ready, pj: PendingJob) {
    if pj.cancel.load(Ordering::Relaxed) {
        return;
    }
    let job = Job {
        inner: inner.clone(),
        ready: ready.clone(),
        generation: pj.generation,
        cancel: pj.cancel,
        index: pj.index,
        bounds: pj.bounds,
        frame: pj.frame,
    };
    job.run(pj.roi_at);
}

fn run_worker(inner: Arc<Mutex<Inner>>, ready: Ready) {
    let mut guard = WorkerGuard::new(inner.clone());
    loop {
        let next = {
            let mut g = lock(&inner);
            match g.pending.pop_front() {
                Some(pj) => Some(pj),
                None => {
                    g.active_workers = g.active_workers.saturating_sub(1);
                    g.worker_count.store(g.active_workers, Ordering::Release);
                    guard.disarm();
                    None
                }
            }
        };
        let Some(pj) = next else {
            break;
        };
        run_pending_job(&inner, &ready, pj);
    }
}

impl VisionSource for VisionEngine {
    fn prepare(&mut self, frames: &[Frame], layout: &MonitorLayout, cursor: PhysPoint) {
        let (inline_jobs, spawn_count) = {
            let mut g = self.lock();
            g.cancel.store(true, Ordering::Release);
            let next_cancel = Arc::new(AtomicBool::new(false));
            g.cancel = next_cancel.clone();
            g.generation += 1;
            g.slots.clear();
            g.pending.clear();

            for f in frames {
                let Some(m) = layout.monitors.iter().find(|m| m.id == f.monitor_id) else { continue };
                let Some(need) = (f.width as usize).checked_mul(f.height as usize).and_then(|n| n.checked_mul(4)) else {
                    continue;
                };
                if f.bgra.len() < need {
                    continue;
                }
                // 이미지 크기 기준(배치와 이미지가 어긋나도 이미지 밖은 묻지 않게)
                let bounds = PhysRect::new(m.bounds.x, m.bounds.y, f.width as i32, f.height as i32);
                let index = g.slots.len();
                g.slots.push(Slot { bounds, roi: None, full: None });
                let roi_at = if self.threaded {
                    bounds.contains(cursor).then(|| ((cursor.x - bounds.x) as u32, (cursor.y - bounds.y) as u32))
                } else {
                    None
                };
                let pj = PendingJob {
                    generation: g.generation,
                    cancel: next_cancel.clone(),
                    index,
                    bounds,
                    frame: f.clone(),
                    roi_at,
                };
                if roi_at.is_some() {
                    g.pending.push_front(pj);
                } else {
                    g.pending.push_back(pj);
                }
            }

            if !self.threaded {
                (std::mem::take(&mut g.pending), 0)
            } else {
                let want = g.pending.len().min(MAX_VISION_WORKERS);
                let need = want.saturating_sub(g.active_workers);
                if need > 0 {
                    g.active_workers += need;
                    g.worker_count.store(g.active_workers, Ordering::Release);
                }
                (VecDeque::new(), need)
            }
        };

        for pj in inline_jobs {
            run_pending_job(&self.inner, &self.on_ready, pj);
        }

        if spawn_count > 0 {
            for _ in 0..spawn_count {
                let inner = self.inner.clone();
                let ready = self.on_ready.clone();
                if let Err(e) = std::thread::Builder::new()
                    .name("ink-vision".into())
                    .spawn(move || run_worker(inner, ready))
                {
                    log::warn!("vision thread: {e}");
                    let mut g = self.lock();
                    g.active_workers = g.active_workers.saturating_sub(1);
                    g.worker_count.store(g.active_workers, Ordering::Release);
                }
            }
            // 스레드 생성이 전부 실패하면 현재 스레드에서 안전히 인라인 처리
            let fallback = {
                let mut g = self.lock();
                if g.active_workers == 0 && !g.pending.is_empty() {
                    std::mem::take(&mut g.pending)
                } else {
                    VecDeque::new()
                }
            };
            for pj in fallback {
                run_pending_job(&self.inner, &self.on_ready, pj);
            }
        }
    }

    fn query(&self, p: PhysPoint) -> Vec<VisionCand> {
        let (prep, (ox, oy)) = {
            let g = self.lock();
            let Some(slot) = Self::slot_at(&g, p) else { return Vec::new() };
            let Some(prep) = slot.at_arc(p) else { return Vec::new() };
            (prep, slot.origin())
        };
        prep.query(p.x - ox, p.y - oy)
            .into_iter()
            .map(|c| VisionCand {
                rect: shift(c.rect, ox, oy),
                kind: match c.kind {
                    ink_vision::VKind::Box => VisionKind::Box,
                    ink_vision::VKind::Flat => VisionKind::Flat,
                },
                support: c.support,
            })
            .collect()
    }

    fn support(&self, r: PhysRect) -> Option<f32> {
        let found = {
            let g = self.lock();
            g.slots.iter().find_map(|s| s.covering_arc(r).map(|p| (p, s.bounds.x, s.bounds.y)))
        };
        found.map(|(p, bx, by)| p.support(shift(r, -bx, -by)))
    }

    fn snap(&self, r: PhysRect) -> PhysRect {
        let found = {
            let g = self.lock();
            g.slots.iter().find_map(|s| s.covering_arc(r).map(|p| (p, s.bounds.x, s.bounds.y)))
        };
        found
            .map(|(p, bx, by)| shift(p.snap(shift(r, -bx, -by), SNAP_TOL), bx, by))
            .unwrap_or(r)
    }

    fn query_occluded(&self, p: PhysPoint, occluders: &[PhysRect]) -> Vec<VisionCand> {
        self.query_in_window_occluded(p, None, occluders)
    }

    fn query_in_window_occluded(&self, p: PhysPoint, window: Option<PhysRect>, occluders: &[PhysRect]) -> Vec<VisionCand> {
        let (prep, (ox, oy)) = {
            let g = self.lock();
            let Some(slot) = Self::slot_at(&g, p) else { return Vec::new() };
            let Some(prep) = slot.at_arc(p) else { return Vec::new() };
            (prep, slot.origin())
        };
        let occ: Vec<PhysRect> = occluders.iter().map(|o| shift(*o, -ox, -oy)).collect();
        let win = window.map(|w| shift(w, -ox, -oy));
        prep.query_in_window_with_occluders(p.x - ox, p.y - oy, win, &occ)
            .into_iter()
            .map(|c| VisionCand {
                rect: shift(c.rect, ox, oy),
                kind: match c.kind {
                    ink_vision::VKind::Box => VisionKind::Box,
                    ink_vision::VKind::Flat => VisionKind::Flat,
                },
                support: c.support,
            })
            .collect()
    }

    fn support_occluded(&self, r: PhysRect, occluders: &[PhysRect]) -> Option<f32> {
        let found = {
            let g = self.lock();
            g.slots.iter().find_map(|s| s.covering_arc(r).map(|p| (p, s.bounds.x, s.bounds.y)))
        };
        found.map(|(p, bx, by)| {
            let occ: Vec<PhysRect> = occluders.iter().map(|o| shift(*o, -bx, -by)).collect();
            p.support_with_occluders(shift(r, -bx, -by), &occ)
        })
    }

    fn snap_occluded(&self, r: PhysRect, occluders: &[PhysRect]) -> PhysRect {
        let found = {
            let g = self.lock();
            g.slots.iter().find_map(|s| s.covering_arc(r).map(|p| (p, s.bounds.x, s.bounds.y)))
        };
        found
            .map(|(p, bx, by)| {
                let occ: Vec<PhysRect> = occluders.iter().map(|o| shift(*o, -bx, -by)).collect();
                shift(p.snap_with_occluders(shift(r, -bx, -by), SNAP_TOL, &occ), bx, by)
            })
            .unwrap_or(r)
    }

    fn refine_image(&self, r: PhysRect) -> PhysRect {
        let found = {
            let g = self.lock();
            g.slots.iter().find_map(|s| s.covering_arc(r).map(|p| (p, s.bounds.x, s.bounds.y)))
        };
        found
            .map(|(p, bx, by)| shift(p.refine_image(shift(r, -bx, -by)), bx, by))
            .unwrap_or(r)
    }

    fn edges_near(&self, p: PhysPoint) -> (Vec<i32>, Vec<i32>) {
        let (prep, (ox, oy)) = {
            let g = self.lock();
            let Some(slot) = Self::slot_at(&g, p) else { return (Vec::new(), Vec::new()) };
            let Some(prep) = slot.at_arc(p) else { return (Vec::new(), Vec::new()) };
            (prep, slot.origin())
        };
        let (xs, ys) = prep.edges_near(p.x - ox, p.y - oy, EDGE_RADIUS);
        (xs.into_iter().map(|x| x + ox).collect(), ys.into_iter().map(|y| y + oy).collect())
    }

    fn clear(&mut self) {
        let mut g = self.lock();
        g.cancel.store(true, Ordering::Release);
        g.generation += 1;
        g.slots.clear();
        g.pending.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ink_domain::geometry::Monitor;
    use std::sync::mpsc;
    use std::time::Duration;

    /// 흰 바탕에 회색으로 채운 상자 하나(변마다 경계가 한 줄).
    fn frame(id: u32, w: u32, h: u32, boxed: PhysRect) -> Frame {
        let mut px = vec![255u8; (w * h * 4) as usize];
        for y in boxed.y..boxed.bottom() {
            for x in boxed.x..boxed.right() {
                let o = ((y as u32 * w + x as u32) * 4) as usize;
                px[o..o + 3].copy_from_slice(&[180, 180, 180]);
            }
        }
        Frame { monitor_id: id, width: w, height: h, bgra: Arc::new(px) }
    }

    fn layout() -> MonitorLayout {
        let m = |id, x| Monitor { id, bounds: PhysRect::new(x, 0, 400, 300), work: PhysRect::new(x, 0, 400, 280), scale: 1.0, primary: id == 1 };
        MonitorLayout { monitors: vec![m(1, 0), m(2, 400)] }
    }

    fn engine() -> (VisionEngine, mpsc::Receiver<()>) {
        let (tx, rx) = mpsc::channel();
        let tx = Mutex::new(tx);
        (
            VisionEngine::new(move || {
                let _ = tx.lock().unwrap().send(());
            }),
            rx,
        )
    }

    #[test]
    fn 둘째_모니터_상자도_가상_화면_좌표로_찾는다() {
        let (mut v, rx) = engine();
        let frames = vec![frame(1, 400, 300, PhysRect::new(10, 10, 50, 40)), frame(2, 400, 300, PhysRect::new(100, 80, 160, 120))];
        let p = PhysPoint { x: 400 + 180, y: 140 };
        assert!(v.query(p).is_empty(), "준비 전엔 기다리지 않고 빈 답");
        v.prepare(&frames, &layout(), p);
        for _ in 0..2 {
            rx.recv_timeout(Duration::from_secs(10)).expect("전처리 끝 알림");
        }
        let cands = v.query(p);
        let want = PhysRect::new(500, 80, 160, 120);
        assert!(cands.iter().any(|c| c.rect == want), "{cands:?}");
        let sup = v.support(want).expect("준비된 모니터 안");
        assert!(sup > 0.9, "{sup}");
        assert_eq!(v.snap(PhysRect::new(502, 81, 157, 118)), want, "±3 px 안의 경계로 붙음");
        assert!(v.support(PhysRect::new(390, 10, 20, 20)).is_none(), "두 모니터에 걸친 사각형은 모름");
        let (xs, ys) = v.edges_near(PhysPoint { x: 505, y: 85 });
        assert!(xs.contains(&500) && ys.contains(&80), "{xs:?} {ys:?}");
    }

    #[test]
    fn 모드가_끝나면_늦게_온_전처리는_버린다() {
        let (mut v, rx) = engine();
        let frames = vec![frame(1, 400, 300, PhysRect::new(10, 10, 50, 40))];
        let p = PhysPoint { x: 20, y: 20 };
        v.prepare(&frames, &layout(), p);
        v.clear();
        assert!(v.query(p).is_empty());
        // 늦게 끝난 스레드가 있어도 알림이 없거나, 있어도 결과는 비어 있다
        let _ = rx.recv_timeout(Duration::from_millis(500));
        assert!(v.query(p).is_empty());
        assert!(v.support(PhysRect::new(0, 0, 100, 100)).is_none());
    }

    #[test]
    fn clear_와_drop은_진행_중_전처리_취소_플래그를_세운다() {
        let (mut v, _rx) = engine();
        let workers = v.worker_counter();
        let frames = vec![frame(1, 1920, 1080, PhysRect::new(100, 100, 300, 200))];
        let p = PhysPoint { x: 200, y: 200 };
        v.prepare(&frames, &layout(), p);
        let cancel1 = v.lock().cancel.clone();
        v.clear();
        assert!(cancel1.load(Ordering::Acquire), "clear()는 진행 중 전처리 cancel 플래그를 세워야 한다");

        v.prepare(&frames, &layout(), p);
        let cancel2 = v.lock().cancel.clone();
        drop(v);
        assert!(cancel2.load(Ordering::Acquire), "Drop은 진행 중 전처리 cancel 플래그를 세워야 한다");

        let deadline = std::time::Instant::now() + Duration::from_secs(1);
        while std::time::Instant::now() < deadline && workers.load(Ordering::Acquire) > 0 {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(workers.load(Ordering::Acquire), 0, "Drop 후 1초 안에 전처리 워커가 종료되어야 한다");
    }

    #[test]
    fn f1_esc_30회_연타_뒤_1초_안에_전처리_스레드_0과_메모리_회수() {
        let (mut v, _rx) = engine();
        let workers = v.worker_counter();
        let m = |id, x| Monitor {
            id,
            bounds: PhysRect::new(x, 0, 1920, 1080),
            work: PhysRect::new(x, 0, 1920, 1040),
            scale: 1.0,
            primary: id == 1,
        };
        let big_layout = MonitorLayout { monitors: vec![m(1, 0), m(2, 1920)] };
        let f1 = frame(1, 1920, 1080, PhysRect::new(100, 100, 300, 200));
        let f2 = frame(2, 1920, 1080, PhysRect::new(200, 120, 400, 240));
        let buf1 = Arc::clone(&f1.bgra);
        let buf2 = Arc::clone(&f2.bgra);
        let frames = vec![f1, f2];
        let p = PhysPoint { x: 200, y: 200 };

        for _ in 0..30 {
            v.prepare(&frames, &big_layout, p);
            assert!(workers.load(Ordering::Acquire) <= MAX_VISION_WORKERS);
            v.clear();
        }
        drop(frames);

        let deadline = std::time::Instant::now() + Duration::from_secs(1);
        while std::time::Instant::now() < deadline {
            if workers.load(Ordering::Acquire) == 0 && Arc::strong_count(&buf1) == 1 && Arc::strong_count(&buf2) == 1 {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(workers.load(Ordering::Acquire), 0, "1초 안에 전처리 워커 스레드가 0이 되어야 한다");
        assert_eq!(Arc::strong_count(&buf1), 1, "1초 안에 모니터1 프레임 참조가 회수되어야 한다");
        assert_eq!(Arc::strong_count(&buf2), 1, "1초 안에 모니터2 프레임 참조가 회수되어야 한다");
    }
}
