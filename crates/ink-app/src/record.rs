//! F3 화면 녹화(단계 6.3·6.5, 05 §8 `RecordingSession`, 02 §5).
//!
//! F3 → F1과 같은 범위 고르기(모니터 클릭·창 클릭 = 창 추적·드래그 = 범위) → 확정 즉시 녹화. 녹화는 모드와 겹칠 수 있다:
//! 녹화 중에도 F1·판서·확대에 들어가고, 그 모드가 끝나면 `Mode::Recording`으로 돌아온다(`rest_mode`).
//! 잠금·절전·녹화하던 모니터가 사라지면 자동 중지·저장, 마무리하지 못한 임시 파일은 다음 시작 때 복구를 제안한다.
//!
//! `Ink.lock()` 지연을 막기 위해 인코더 기동(`start`), 정지(`stop`),
//! 일련번호 탐색, 임시 파일 이동(`keep_file_in`), 복구(`recover_leftovers`)는
//! 전용 워커 스레드(`shookshok-rec-worker`)로 오프로드하고, 잠금 안에서는 상태 전이와 세대·취소 가드만 수행한다.

use crate::ports::{MicAccess, NoRecorder, RecStartOpts, RecStats, Recorder, SystemEvent, REC_ENCODER_FAILED, REC_MEDIA_FEATURE_PACK_MISSING, REC_UNSUPPORTED, REC_WINDOW_CLOSED};
use crate::service::{HotkeyOutcome, InkService};
use crate::state::{IslandButton, IslandEvent, IslandKind, MicStatus, Recording};
use ink_domain::geometry::{MonitorLayout, PhysPoint, PhysRect};
use ink_domain::mode::Mode;
use ink_domain::naming;
use ink_domain::output::{RecordMaxResolution, RecordQuality};
use ink_domain::recording::{self, Leftover, RecPhase, RecTarget};
use ink_domain::selection::{Effect, Phase};
use ink_domain::shortcuts::Platform;
use ink_domain::snapshot::CaptureKind;
use std::collections::{HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::time::Duration;

/// 녹화 섬 경과를 다시 그리는 간격.
pub const STATUS_EVERY_MS: u64 = 1000;
/// 첫 녹화 안내("판서는 영상에 함께 · 이 알약은 안 찍혀요")를 보이는 시간(04 S11).
const FIRST_HINT_MS: u64 = 2000;
/// 공간 부족·마이크 안내를 보이는 동안 녹화 섬으로 덮지 않는다.
const NOTICE_MS: u64 = 3000;
/// 잠금·절전 중 자동 중지된 녹화의 사유 섬을 풀림·재개 시 다시 띄울 때의 표시 시간(ms).
const RESUME_REASON_ISLAND_MS: u32 = 4000;

/// 자동 중지 이유.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StopReason {
    Lock,
    Suspend,
    DisplayChanged,
    WindowClosed,
    Stalled,
}

impl StopReason {
    fn key(self) -> &'static str {
        match self {
            Self::Lock => "island.record.reason.lock",
            Self::Suspend => "island.record.reason.suspend",
            Self::DisplayChanged => "island.record.reason.display",
            Self::WindowClosed => "island.record.reason.windowClosed",
            Self::Stalled => "island.record.reason.stalled",
        }
    }

    fn telemetry_reason(self) -> &'static str {
        match self {
            Self::Lock => "lock",
            Self::Suspend => "suspend",
            Self::DisplayChanged => "display",
            Self::WindowClosed => "window_closed",
            Self::Stalled => "stalled",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StartCancelKind {
    Discard,
    Stop(Option<StopReason>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AbortReason {
    UserDiscard,
    EncoderFailed,
}

#[derive(Clone, Debug)]
struct RecStemSpec {
    template: String,
    base: naming::NameContext,
    folder: String,
    default_folder: String,
    date_dir: Option<String>,
    start_n: u32,
}

type SharedRecorder = Arc<Mutex<Box<dyn Recorder>>>;
type RecorderFactory = Arc<dyn Fn() -> Box<dyn Recorder> + Send + Sync>;

enum RecJob {
    Prepare,
    ResetAdapter,
    Start {
        gen: u64,
        cancel: Arc<AtomicBool>,
        opts: RecStartOpts,
        target: RecTarget,
        layout_bounds: Option<PhysRect>,
        folder: String,
        mic_wanted: bool,
        mic_supported: bool,
        /// 탐지 결과가 기한 안에 도착하지 않으면 영상만 녹화한다.
        mic_access: Option<MicStatus>,
        rec_quality: RecordQuality,
        rec_max_res: RecordMaxResolution,
        w: u32,
        h: u32,
        fps: u32,
    },
    StopAndKeep {
        gen: u64,
        temp: Option<PathBuf>,
        stem_spec: RecStemSpec,
        folder: String,
        date_dir: Option<String>,
        why: Option<StopReason>,
    },
    Abort {
        gen: u64,
        temp: Option<PathBuf>,
        reason: AbortReason,
    },
    RecoverLeftovers {
        items: Vec<(Leftover, RecStemSpec)>,
        keep: bool,
        folder: String,
        date_dir: Option<String>,
    },
}

enum RecDone {
    Prepared,
    AdapterReset,
    Started {
        gen: u64,
        target: RecTarget,
        temp: PathBuf,
        layout_bounds: Option<PhysRect>,
        w: u32,
        h: u32,
        fps: u32,
        rec_quality: RecordQuality,
        rec_max_res: RecordMaxResolution,
        capture_cursor: bool,
        mic_wanted: bool,
        mic_supported: bool,
        mic_access: Option<MicStatus>,
        actual_mic: bool,
        warn: Option<u64>,
        window_rect: Option<Option<PhysRect>>,
    },
    StartCancelled {
        gen: u64,
        temp: PathBuf,
    },
    StartFailed {
        gen: u64,
        temp: PathBuf,
        error: String,
    },
    Finalized {
        gen: u64,
        temp: Option<PathBuf>,
        stop_result: Result<RecStats, String>,
        keep_result: Option<Result<crate::ports::SavedFile, String>>,
        used_n: u32,
        day: (u16, u8, u8),
        why: Option<StopReason>,
    },
    Aborted {
        gen: u64,
        temp: Option<PathBuf>,
        reason: AbortReason,
    },
    Recovered {
        last_saved_path: Option<String>,
        keep: bool,
        done: usize,
        failed: usize,
        max_n: u32,
        day: (u16, u8, u8),
    },
}

/// 녹화 워커 완료 반영 중 서비스 잠금 밖에서 발행할 UI·트레이 알림 묶음.
#[derive(Clone, Debug, Default)]
pub struct DeferredRecordEffects {
    pub emit_state: bool,
    pub islands: Vec<IslandEvent>,
    pub record_frame: Option<Option<PhysRect>>,
}

impl DeferredRecordEffects {
    pub fn is_empty(&self) -> bool {
        !self.emit_state && self.islands.is_empty() && self.record_frame.is_none()
    }
}

fn merge_record_effects(dst: &mut DeferredRecordEffects, src: DeferredRecordEffects) {
    dst.emit_state |= src.emit_state;
    if src.record_frame.is_some() {
        dst.record_frame = src.record_frame;
    }
    dst.islands.extend(src.islands);
}

#[derive(Default)]
struct RecordProgress {
    seq: u64,
    disconnected: bool,
}

type RecordSignal = Arc<(Mutex<RecordProgress>, Condvar)>;

/// 진행 중인 녹화 워커 결과를 수거할 수 있을 때까지 잠금 밖에서 기다리는 핸들.
#[derive(Clone)]
pub struct RecordWaiter {
    target_seq: u64,
    cond: RecordSignal,
}

impl RecordWaiter {
    /// 목표 작업까지 끝났거나 워커가 끊겨 미처리 작업을 정산해야 하면 `true`.
    pub fn wait_timeout(&self, timeout: Duration) -> bool {
        let (lock, cv) = &*self.cond;
        let progress = lock.lock().unwrap_or_else(|e| e.into_inner());
        let (progress, _) = cv
            .wait_timeout_while(progress, timeout, |p| p.seq < self.target_seq && !p.disconnected)
            .unwrap_or_else(|e| e.into_inner());
        progress.seq >= self.target_seq || progress.disconnected
    }
}

#[derive(Clone, Debug)]
enum InFlightJob {
    Prepare,
    ResetAdapter,
    Start {
        gen: u64,
        temp: PathBuf,
    },
    StopAndKeep {
        gen: u64,
        temp: Option<PathBuf>,
        why: Option<StopReason>,
    },
    Abort {
        gen: u64,
        temp: Option<PathBuf>,
        reason: AbortReason,
    },
    RecoverLeftovers {
        keep: bool,
    },
}

impl InFlightJob {
    fn from_job(job: &RecJob) -> Self {
        match job {
            RecJob::Prepare => Self::Prepare,
            RecJob::ResetAdapter => Self::ResetAdapter,
            RecJob::Start { gen, opts, .. } => Self::Start {
                gen: *gen,
                temp: opts.temp_path.clone(),
            },
            RecJob::StopAndKeep { gen, temp, why, .. } => Self::StopAndKeep {
                gen: *gen,
                temp: temp.clone(),
                why: *why,
            },
            RecJob::Abort { gen, temp, reason } => Self::Abort {
                gen: *gen,
                temp: temp.clone(),
                reason: *reason,
            },
            RecJob::RecoverLeftovers { keep, .. } => Self::RecoverLeftovers { keep: *keep },
        }
    }
}

struct RecordWorker {
    job_tx: Option<mpsc::Sender<RecJob>>,
    done_rx: mpsc::Receiver<RecDone>,
    thread: Option<std::thread::JoinHandle<()>>,
}

struct WorkerExitGuard {
    done_tx: Option<mpsc::Sender<RecDone>>,
    done_cond: RecordSignal,
    tick_wake: Arc<Mutex<Option<mpsc::SyncSender<()>>>>,
}

impl WorkerExitGuard {
    fn notify_done(&self, disconnected: bool) {
        {
            let (lock, cv) = &*self.done_cond;
            let mut progress = lock.lock().unwrap_or_else(|e| e.into_inner());
            progress.seq = progress.seq.saturating_add(1);
            progress.disconnected = disconnected;
            cv.notify_all();
        }
        if let Some(wake) = self.tick_wake.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            let _ = wake.try_send(());
        }
    }
}

impl Drop for WorkerExitGuard {
    fn drop(&mut self) {
        // 대기자가 깨어나자마자 채널 단절을 관측하도록 송신자를 먼저 닫는다.
        drop(self.done_tx.take());
        self.notify_done(true);
    }
}

impl RecordWorker {
    fn start(
        recorder: SharedRecorder,
        done_cond: RecordSignal,
        tick_wake: Arc<Mutex<Option<mpsc::SyncSender<()>>>>,
        factory: Option<RecorderFactory>,
    ) -> Option<Self> {
        done_cond.0.lock().unwrap_or_else(|e| e.into_inner()).disconnected = false;
        let (job_tx, job_rx) = mpsc::channel::<RecJob>();
        let (done_tx, done_rx) = mpsc::channel::<RecDone>();
        let thread = std::thread::Builder::new()
            .name("shookshok-rec-worker".into())
            .spawn(move || {
                let guard = WorkerExitGuard {
                    done_tx: Some(done_tx),
                    done_cond,
                    tick_wake,
                };
                // 반복자가 수신자를 소유하므로 패닉으로 루프를 빠져나오면 종료 알림보다 먼저 작업 큐가 닫힌다.
                for job in job_rx {
                    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| execute_rec_job(&recorder, factory.as_ref(), job))) {
                        Ok(done) => {
                            if let Some(tx) = &guard.done_tx {
                                let _ = tx.send(done);
                            }
                            guard.notify_done(false);
                        }
                        Err(_) => {
                            log::error!("record worker panicked while executing job");
                            break;
                        }
                    }
                }
            })
            .map_err(|e| log::error!("record worker spawn failed: {e}"))
            .ok()?;
        Some(Self {
            job_tx: Some(job_tx),
            done_rx,
            thread: Some(thread),
        })
    }
}

impl Drop for RecordWorker {
    fn drop(&mut self) {
        self.job_tx.take();
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn execute_rec_job(recorder: &SharedRecorder, factory: Option<&RecorderFactory>, job: RecJob) -> RecDone {
    match job {
        RecJob::Prepare => {
            recorder.lock().unwrap_or_else(|e| e.into_inner()).prepare();
            RecDone::Prepared
        }
        RecJob::ResetAdapter => {
            let mut rec = recorder.lock().unwrap_or_else(|e| e.into_inner());
            rec.reset_preserving_temp();
            if let Some(make) = factory {
                *rec = make();
            }
            RecDone::AdapterReset
        }
        RecJob::Start {
            gen,
            cancel,
            mut opts,
            target,
            layout_bounds,
            folder,
            mic_wanted,
            mic_supported,
            mic_access,
            rec_quality,
            rec_max_res,
            w,
            h,
            fps,
        } => {
            let temp = opts.temp_path.clone();
            if cancel.load(Ordering::Acquire) {
                return RecDone::StartCancelled { gen, temp };
            }
            let mut rec = recorder.lock().unwrap_or_else(|e| e.into_inner());
            let warn = recording::space_warning_for(rec.free_bytes(&folder), w, h, fps, rec_quality);
            if mic_wanted && mic_supported && mic_access == Some(MicStatus::NotDetermined) {
                rec.request_mic_access();
            }
            let mic_on = mic_wanted && mic_supported && mic_access == Some(MicStatus::Granted);
            if !mic_on {
                opts.mic_device = None;
            }
            if cancel.load(Ordering::Acquire) {
                return RecDone::StartCancelled { gen, temp };
            }
            let capture_cursor = opts.capture_cursor;
            if let Err(e) = rec.start(opts) {
                return RecDone::StartFailed { gen, temp, error: e };
            }
            let actual_mic = if mic_on { rec.mic_active().unwrap_or(true) } else { false };
            let mic_access = if mic_on && !actual_mic && rec.mic_start_denied() {
                Some(MicStatus::Denied)
            } else {
                mic_access
            };
            let window_rect = rec.take_window_rect();
            RecDone::Started {
                gen,
                target,
                temp,
                layout_bounds,
                w,
                h,
                fps,
                rec_quality,
                rec_max_res,
                capture_cursor,
                mic_wanted,
                mic_supported,
                mic_access,
                actual_mic,
                warn,
                window_rect,
            }
        }
        RecJob::StopAndKeep {
            gen,
            temp,
            stem_spec,
            folder,
            date_dir,
            why,
        } => {
            let day = (stem_spec.base.year, stem_spec.base.month, stem_spec.base.day);
            let stop_result = recorder.lock().unwrap_or_else(|e| e.into_inner()).stop();
            let (keep_result, used_n) = match (&stop_result, &temp) {
                (Ok(_), Some(t)) => {
                    let (stem, n) = resolve_stem_off_lock(&stem_spec);
                    let kr = recorder
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .keep_file_in(t, &folder, date_dir.as_deref(), &stem);
                    (Some(kr), n)
                }
                _ => (None, stem_spec.start_n),
            };
            RecDone::Finalized {
                gen,
                temp,
                stop_result,
                keep_result,
                used_n,
                day,
                why,
            }
        }
        RecJob::Abort { gen, temp, reason } => {
            recorder.lock().unwrap_or_else(|e| e.into_inner()).abort();
            RecDone::Aborted { gen, temp, reason }
        }
        RecJob::RecoverLeftovers {
            items,
            keep,
            folder,
            date_dir,
        } => {
            let mut done = 0usize;
            let mut failed = 0usize;
            let mut last_saved_path = None;
            let mut max_n = 0u32;
            let day = items
                .first()
                .map(|(_, s)| (s.base.year, s.base.month, s.base.day))
                .unwrap_or((0, 0, 0));
            for (l, spec) in items {
                let path = PathBuf::from(&l.path);
                let r = if keep {
                    let mut adjusted = spec;
                    if max_n >= adjusted.start_n {
                        adjusted.start_n = max_n + 1;
                    }
                    let (stem, n) = resolve_stem_off_lock(&adjusted);
                    max_n = max_n.max(n);
                    recorder
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .keep_file_in(&path, &folder, date_dir.as_deref(), &stem)
                        .map(Some)
                } else {
                    recorder
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .delete_file(&path)
                        .map(|()| None)
                };
                match r {
                    Ok(saved) => {
                        done += 1;
                        if let Some(file) = saved {
                            last_saved_path = Some(file.path);
                        }
                    }
                    Err(e) => {
                        failed += 1;
                        log::warn!("leftover recording {}: {e}", if keep { "keep" } else { "delete" });
                    }
                }
            }
            RecDone::Recovered {
                last_saved_path,
                keep,
                done,
                failed,
                max_n,
                day,
            }
        }
    }
}

fn dir_for_seq_check(folder: &str, default_folder: &str, date_dir: Option<&str>) -> Option<PathBuf> {
    let base = if !folder.trim().is_empty() {
        PathBuf::from(folder.trim())
    } else if !default_folder.trim().is_empty() {
        PathBuf::from(default_folder.trim())
    } else {
        return None;
    };
    Some(match date_dir.filter(|s| !s.is_empty()) {
        Some(d) => base.join(d),
        None => base,
    })
}

/// 잠금 밖에서 최대 1,000회 파일 존재 검사를 수행해 오늘의 다음 녹화 파일명(`stem`, 순번)을 정한다.
fn resolve_stem_off_lock(spec: &RecStemSpec) -> (String, u32) {
    let first = spec.start_n.max(1);
    let mut ctx = spec.base.clone();
    let chosen_n = if !spec.template.contains("{n}") {
        first
    } else if let Some(dir) = dir_for_seq_check(&spec.folder, &spec.default_folder, spec.date_dir.as_deref()) {
        let mut found = first;
        for offset in 0..1_000u32 {
            let candidate = first.saturating_add(offset);
            ctx.n = candidate;
            let Ok(stem) = naming::render(&spec.template, &ctx) else {
                found = candidate;
                break;
            };
            let file_name = format!("{stem}.mp4");
            if !dir.join(file_name).exists() {
                found = candidate;
                break;
            }
        }
        found
    } else {
        first
    };
    ctx.n = chosen_n;
    let stem = naming::render(&spec.template, &ctx).unwrap_or_else(|_| "shookshok".into());
    (stem, chosen_n)
}

/// 확인을 누른 뒤에도 권한 결과가 도착하지 않았을 때만 서비스 틱에서 이어 간다.
struct PendingMicStart {
    target: RecTarget,
    layout: MonitorLayout,
    deadline_ms: u64,
}

/// 녹화·바로 캡처·F2 고르기의 서비스 쪽 상태(단계 6). 녹화기는 어댑터가 `set_recorder`로 끼운다.
pub struct RecordState {
    recorder: SharedRecorder,
    recorder_factory: Option<RecorderFactory>,
    adapter_needs_reset: bool,
    worker: Option<RecordWorker>,
    in_flight_jobs: VecDeque<InFlightJob>,
    async_mode: bool,
    tick_wake: Arc<Mutex<Option<mpsc::SyncSender<()>>>>,
    done_cond: RecordSignal,
    submitted_jobs: u64,
    consumed_jobs: u64,
    pending_jobs: usize,
    generation: u64,
    active_gen: u64,
    start_cancel: Option<Arc<AtomicBool>>,
    pending_start_cancel: Option<StartCancelKind>,
    screen_locked: bool,
    in_flight_temps: HashSet<PathBuf>,
    temp_dir: Option<PathBuf>,
    cached_mic_supported: bool,
    cached_mic_access: Option<MicAccess>,
    last_stats: RecStats,
    recovering_leftovers: bool,
    force_spawn_fail: bool,
    #[cfg(any(test, feature = "test-util"))]
    wait_reset_before_retry: bool,
    pending_start_effects: Option<DeferredRecordEffects>,
    pub(crate) scroll_worker: Option<crate::capture_extra::ScrollWorker>,
    pub(crate) phase: RecPhase,
    pub(crate) target: Option<RecTarget>,
    pending_mic: Option<PendingMicStart>,
    pub(crate) temp: Option<PathBuf>,
    /// 서비스 시계(ms)로 녹화를 시작한 때
    pub(crate) started_ms: u64,
    pub(crate) last_status_ms: u64,
    /// 이때까지는 상태 틱이 녹화 섬을 다시 띄우지 않는다(안내가 보이는 중)
    pub(crate) quiet_until: u64,
    pub(crate) size: (u32, u32),
    pub(crate) fps: u32,
    pub(crate) mic_on: bool,
    /// 창 추적 녹화 중 마지막으로 알린 꺾쇠 범위(`None` = 아직 안 알림, `Some(None)` = 숨김)
    pub(crate) tracked_rect: Option<Option<PhysRect>>,
    /// 모니터·범위 녹화의 모니터 경계 — 배치가 바뀌어 이 경계가 사라지면 자동 중지
    pub(crate) monitor_bounds: Option<PhysRect>,
    /// 파일 이름 {app}(창 추적일 때만)
    pub(crate) app: Option<String>,
    pub(crate) leftovers: Vec<Leftover>,
    pub(crate) leftovers_pending: bool,
    pub(crate) mic_notice_done: bool,
    /// 지연 캡처 카운트다운(R-CAP-13 `Alt+F1`)
    pub(crate) delay: Option<crate::quick::Delay>,
    /// 카운트다운 동안만 잡은 Esc(가속기) — 끝나면 놓는다
    pub(crate) delay_esc: Option<String>,
    /// 잠금·절전 중 자동 중지된 사유 섬을 풀림·재개 시 다시 보이기 위해 보관한다(W47-B).
    pub(crate) pending_resume_island: Option<IslandEvent>,
    /// F2 고르기 중 커서 아래 창(준비해 둔 창 캡처)
    pub(crate) hovered: Option<u64>,
    pub(crate) hovered_monitor: Option<u32>,
}

impl Default for RecordState {
    fn default() -> Self {
        RecordState {
            recorder: Arc::new(Mutex::new(Box::new(NoRecorder))),
            recorder_factory: None,
            adapter_needs_reset: false,
            worker: None,
            in_flight_jobs: VecDeque::new(),
            async_mode: false,
            tick_wake: Arc::new(Mutex::new(None)),
            done_cond: Arc::new((Mutex::new(RecordProgress::default()), Condvar::new())),
            submitted_jobs: 0,
            consumed_jobs: 0,
            pending_jobs: 0,
            generation: 0,
            active_gen: 0,
            start_cancel: None,
            pending_start_cancel: None,
            screen_locked: false,
            in_flight_temps: HashSet::new(),
            temp_dir: None,
            cached_mic_supported: false,
            cached_mic_access: None,
            last_stats: RecStats::default(),
            recovering_leftovers: false,
            force_spawn_fail: false,
            #[cfg(any(test, feature = "test-util"))]
            wait_reset_before_retry: false,
            pending_start_effects: None,
            scroll_worker: None,
            phase: RecPhase::Idle,
            target: None,
            pending_mic: None,
            temp: None,
            started_ms: 0,
            last_status_ms: 0,
            quiet_until: 0,
            size: (0, 0),
            fps: 30,
            mic_on: false,
            tracked_rect: None,
            monitor_bounds: None,
            app: None,
            leftovers: Vec::new(),
            leftovers_pending: false,
            mic_notice_done: false,
            delay: None,
            delay_esc: None,
            pending_resume_island: None,
            hovered: None,
            hovered_monitor: None,
        }
    }
}

impl RecordState {
    pub(crate) fn set_tick_waker(&mut self, wake: mpsc::SyncSender<()>) {
        *self.tick_wake.lock().unwrap_or_else(|e| e.into_inner()) = Some(wake);
        self.async_mode = true;
        let _ = self.try_ensure_worker();
    }

    pub(crate) fn share_tick_wake(&self) -> Arc<Mutex<Option<mpsc::SyncSender<()>>>> {
        self.tick_wake.clone()
    }

    fn try_lock_recorder(&self) -> Option<std::sync::MutexGuard<'_, Box<dyn Recorder>>> {
        match self.recorder.try_lock() {
            Ok(guard) => Some(guard),
            Err(std::sync::TryLockError::Poisoned(e)) => Some(e.into_inner()),
            Err(std::sync::TryLockError::WouldBlock) => None,
        }
    }

    fn replace_recorder_mutex(&mut self, mark_reset: bool) {
        let mut guard = self.recorder.lock().unwrap_or_else(|e| e.into_inner());
        let existing = std::mem::replace(&mut *guard, Box::new(NoRecorder));
        drop(guard);
        self.recorder = Arc::new(Mutex::new(existing));
        if mark_reset {
            self.adapter_needs_reset = true;
        }
    }

    pub(crate) fn recorder_mic_supported(&self) -> bool {
        if self.phase == RecPhase::Starting || self.phase == RecPhase::Finalizing || self.pending_jobs > 0 {
            return self.cached_mic_supported;
        }
        self.try_lock_recorder()
            .map(|r| r.mic_supported())
            .unwrap_or(self.cached_mic_supported)
    }

    pub(crate) fn set_cached_mic_access(&mut self, access: Option<MicAccess>) {
        if access.is_some() {
            self.cached_mic_access = access;
        }
    }

    pub(crate) fn recorder_mic_access(&mut self) -> MicAccess {
        if self.phase == RecPhase::Starting || self.phase == RecPhase::Finalizing || self.pending_jobs > 0 {
            return self.cached_mic_access.unwrap_or(MicAccess::NotDetermined);
        }
        if let Some(a) = self.try_lock_recorder().map(|r| r.mic_access()) {
            self.cached_mic_access = Some(a);
            a
        } else {
            self.cached_mic_access.unwrap_or(MicAccess::NotDetermined)
        }
    }

    pub(crate) fn request_recorder_mic_access(&mut self) {
        if let Some(mut r) = self.try_lock_recorder() {
            r.request_mic_access();
        }
    }

    fn try_ensure_worker(&mut self) -> Option<&RecordWorker> {
        if self.force_spawn_fail {
            return None;
        }
        if self.worker.is_none() {
            self.worker = RecordWorker::start(
                self.recorder.clone(),
                self.done_cond.clone(),
                self.tick_wake.clone(),
                self.recorder_factory.clone(),
            );
        }
        self.worker.as_ref()
    }

    fn send_job_to_worker(&mut self, job: RecJob) -> Result<(), Box<RecJob>> {
        let Some(tx) = self.worker.as_ref().and_then(|w| w.job_tx.as_ref()) else {
            return Err(Box::new(job));
        };
        let in_flight = InFlightJob::from_job(&job);
        if let Err(mpsc::SendError(returned)) = tx.send(job) {
            return Err(Box::new(returned));
        }
        self.submitted_jobs += 1;
        self.pending_jobs += 1;
        self.in_flight_jobs.push_back(in_flight);
        Ok(())
    }

    fn enqueue_adapter_reset_if_needed(&mut self) -> bool {
        if !self.adapter_needs_reset {
            return true;
        }
        if self.try_ensure_worker().is_none() {
            return false;
        }
        if self.send_job_to_worker(RecJob::ResetAdapter).is_ok() {
            self.adapter_needs_reset = false;
            true
        } else {
            false
        }
    }

    fn sync_disconnected_worker(&mut self) {
        let (lock, cv) = &*self.done_cond;
        let mut progress = lock.lock().unwrap_or_else(|e| e.into_inner());
        let synced = progress.seq.max(self.submitted_jobs);
        progress.seq = synced;
        cv.notify_all();
        self.submitted_jobs = synced;
        self.consumed_jobs = synced;
        self.pending_jobs = 0;
    }

    fn retry_on_fresh_worker(&mut self, job: RecJob) -> Result<(), Box<RecJob>> {
        struct RetryWorkerGuard<'a> {
            rec: &'a mut RecordState,
            armed: bool,
        }
        impl RetryWorkerGuard<'_> {
            fn disarm(mut self) {
                self.armed = false;
            }
        }
        impl Drop for RetryWorkerGuard<'_> {
            fn drop(&mut self) {
                if !self.armed {
                    return;
                }
                let dead_worker = self.rec.worker.take();
                if let Some(ref w) = dead_worker {
                    while let Ok(_done) = w.done_rx.try_recv() {
                        self.rec.pending_jobs = self.rec.pending_jobs.saturating_sub(1);
                        self.rec.consumed_jobs = self.rec.consumed_jobs.saturating_add(1);
                        let _ = self.rec.in_flight_jobs.pop_front();
                    }
                }
                drop(dead_worker);
                let reset_pending = self
                    .rec
                    .in_flight_jobs
                    .drain(..)
                    .any(|j| matches!(j, InFlightJob::ResetAdapter));
                self.rec.sync_disconnected_worker();
                if reset_pending {
                    self.rec.replace_recorder_mutex(true);
                }
            }
        }

        let guard = RetryWorkerGuard { rec: self, armed: true };
        if guard.rec.try_ensure_worker().is_none() || !guard.rec.enqueue_adapter_reset_if_needed() {
            return Err(Box::new(job));
        }
        #[cfg(any(test, feature = "test-util"))]
        if guard.rec.wait_reset_before_retry && guard.rec.pending_jobs > 0 {
            let waiter = RecordWaiter {
                target_seq: guard.rec.submitted_jobs,
                cond: guard.rec.done_cond.clone(),
            };
            let _ = waiter.wait_timeout(Duration::from_secs(3));
        }
        guard.rec.send_job_to_worker(job)?;
        guard.disarm();
        Ok(())
    }

    fn stats_nonblocking(&self) -> RecStats {
        if self.phase != RecPhase::Recording {
            return self.last_stats;
        }
        self.try_lock_recorder()
            .map(|r| r.stats())
            .unwrap_or(self.last_stats)
    }
}

impl InkService {
    /// 녹화 비동기 워커 모드를 켜고 끈다(실제 앱은 `set_tick_waker`에서 자동 활성, 시험은 직접 전환).
    pub fn set_record_async(&mut self, on: bool) {
        self.rec.async_mode = on;
        if on {
            let _ = self.rec.try_ensure_worker();
        }
    }

    /// 시험용: 다음 녹화 워커 스레드 생성을 강제로 실패시킨다.
    #[doc(hidden)]
    pub fn simulate_record_worker_spawn_failure(&mut self, fail: bool) {
        self.rec.force_spawn_fail = fail;
        if fail {
            self.rec.worker = None;
        }
    }

    /// 시험용: 워커 교체 재송신 직전 어댑터 초기화 완료까지 대기한다.
    #[cfg(any(test, feature = "test-util"))]
    #[doc(hidden)]
    pub fn wait_record_reset_before_retry(&mut self, wait: bool) {
        self.rec.wait_reset_before_retry = wait;
    }

    /// 진행 중인 녹화 워커 작업이 있는지(시험 폴링용).
    pub fn has_pending_record_work(&self) -> bool {
        self.rec.pending_jobs > 0
    }

    /// 완료되어 메인 스레드 커밋을 기다리는 녹화 워커 결과가 있는지(`next_tick_delay` 연동용).
    pub fn has_ready_record_work(&self) -> bool {
        let done_seq = self.rec.done_cond.0.lock().unwrap_or_else(|e| e.into_inner()).seq;
        done_seq > self.rec.consumed_jobs
    }

    /// 현재 진행 중인 비동기 녹화 작업 완료를 잠금 밖에서 기다릴 핸들을 반환한다.
    pub fn record_waiter(&self) -> Option<RecordWaiter> {
        (self.rec.pending_jobs > 0).then(|| RecordWaiter {
            target_seq: self.rec.submitted_jobs,
            cond: self.rec.done_cond.clone(),
        })
    }

    /// 현재 예약·녹화 중인 임시 파일 경로(시험 검증용).
    pub fn active_recording_temp_path(&self) -> Option<PathBuf> {
        self.rec.temp.clone()
    }

    /// 현재 녹화·마무리 중인 임시 파일을 제외한 남은 녹화 목록만 돌려준다.
    pub fn filter_leftovers(&self, list: Vec<Leftover>) -> Vec<Leftover> {
        list.into_iter()
            .filter(|l| {
                let p = PathBuf::from(&l.path);
                !self.rec.in_flight_temps.contains(&p) && self.rec.temp.as_ref() != Some(&p)
            })
            .collect()
    }

    /// 녹화 어댑터를 끼운다(Windows = MF + WGC). 끼우는 순간 끝나지 않은 녹화를 찾아 둔다 — 첫 틱에 섬으로 알린다.
    /// 마이크 권한은 OS 권한 서비스(`camsvc`) 지연 방지를 위해 여기서 동기 조회하지 않고 탐지 일꾼 결과로 채운다.
    pub fn set_recorder(&mut self, recorder: Box<dyn Recorder>) {
        let (leftovers, temp_dir, mic_supported) = {
            let leftovers = recorder.leftovers();
            let temp_dir = recorder.temp_dir();
            let mic_supported = recorder.mic_supported();
            (leftovers, temp_dir, mic_supported)
        };
        self.rec.recorder = Arc::new(Mutex::new(recorder));
        self.rec.adapter_needs_reset = false;
        self.rec.in_flight_jobs.clear();
        self.rec.temp_dir = temp_dir;
        self.rec.cached_mic_supported = mic_supported;
        self.rec.cached_mic_access = None;
        if mic_supported {
            if self.microphone == Some(crate::state::MicStatus::Unsupported) {
                self.microphone = None;
            }
        } else {
            self.microphone = Some(crate::state::MicStatus::Unsupported);
        }
        self.rec.leftovers = self.filter_leftovers(leftovers);
        self.rec.leftovers_pending = !self.rec.leftovers.is_empty();
        if self.rec.leftovers_pending {
            log::info!("{} unfinished recording(s) found", self.rec.leftovers.len());
        }
    }

    /// 비동기 워커 패닉 복구 시 새 녹화 어댑터 인스턴스를 만들 팩토리를 등록한다.
    pub fn set_recorder_factory(&mut self, factory: impl Fn() -> Box<dyn Recorder> + Send + Sync + 'static) {
        self.rec.recorder_factory = Some(Arc::new(factory));
    }

    /// 서비스 단조 시계(ms) — 틱·카운트다운 시험이 같은 시계로 시간을 앞당긴다.
    pub fn clock_ms(&self) -> u64 {
        self.epoch.elapsed().as_millis() as u64
    }

    pub fn recording_active(&self) -> bool {
        matches!(self.rec.phase, RecPhase::Starting | RecPhase::Recording)
    }

    pub fn recording_busy(&self) -> bool {
        matches!(self.rec.phase, RecPhase::Starting | RecPhase::Recording | RecPhase::Finalizing)
    }

    /// 끝나지 않은 녹화 목록(시험·설정 화면).
    pub fn leftover_recordings(&self) -> &[Leftover] {
        &self.rec.leftovers
    }

    /// 마이크 장치 목록(설정 창, R-REC-3).
    pub fn audio_inputs(&self) -> Vec<(String, String)> {
        self.rec.recorder.lock().unwrap_or_else(|e| e.into_inner()).audio_inputs()
    }

    /// 모드가 끝났을 때 돌아갈 곳 — 녹화 중이면 녹화.
    pub(crate) fn rest_mode(&self) -> Mode {
        if self.rec.phase == RecPhase::Recording {
            Mode::Recording { started_ms: self.rec.started_ms }
        } else {
            Mode::Idle
        }
    }

    /// 단계 6 키: 녹화 중 F3 = 중지, 바로 캡처 4종. 처리했으면 `Some`.
    pub(crate) fn stage6_hotkey(&mut self, slot: &str) -> Option<HotkeyOutcome> {
        match slot {
            "record" if self.rec.phase == RecPhase::Finalizing => Some(HotkeyOutcome::Ignored),
            "record" if self.recording_active() => {
                self.stop_recording();
                Some(HotkeyOutcome::Captured)
            }
            "scroll" if self.cap.scroll.is_some() => {
                self.finish_scroll_capture();
                Some(HotkeyOutcome::Captured)
            }
            "last" | "active" | "delay" | "desktop" | "repeat" | "pickWindow" => {
                self.quick_hotkey(slot);
                Some(HotkeyOutcome::Captured)
            }
            _ => None,
        }
    }

    /// 캡처 모드에 막 들어왔다(`begin_capture` 끝).
    pub(crate) fn after_entry(&mut self, kind: CaptureKind, cursor: PhysPoint) {
        match kind {
            CaptureKind::Window => {
                self.rec.hovered = None;
                self.hover_window(cursor, true);
            }
            CaptureKind::Record => {
                if self.rec.async_mode {
                    self.enqueue_record_job(RecJob::Prepare);
                } else {
                    self.rec.recorder.lock().unwrap_or_else(|e| e.into_inner()).prepare();
                }
                // 고르는 동안 탐지 일꾼이 마이크 권한을 새로 읽어 둔다(시작 때 UI 스레드에서 묻지 않게).
                if self.settings.bool("record.mic") {
                    self.request_env_refresh(crate::ports::EnvRefresh::Permissions);
                }
            }
            CaptureKind::Region | CaptureKind::Fixed | CaptureKind::Freehand | CaptureKind::Scroll => {}
        }
    }

    /// 캡처 모드가 끝났다(`end_capture`) — 준비해 둔 창 캡처를 버린다.
    pub(crate) fn after_capture_end(&mut self) {
        if self.rec.hovered.take().is_some() {
            self.ports.screen.prepare_window(None);
        }
    }

    pub(crate) fn record_picking(&self) -> bool {
        matches!(self.mode, Mode::Capture { kind: CaptureKind::Record, .. })
    }

    /// F3 고르기에서 범위가 정해지는 결과(클릭 확정·Enter·툴바)면 바로 녹화를 시작한다. 시작했으면 true.
    /// `before` = 입력 직전 (고르기 방식, 범위) — 창 단계에서 고른 그대로면 창 추적.
    pub(crate) fn record_effect(&mut self, effect: &Effect, before: (&'static str, Option<PhysRect>), window: Option<(u64, PhysRect)>) -> bool {
        let rect = match effect {
            Effect::Copy(r) => *r,
            Effect::Save { rect, .. } | Effect::SaveAs(rect) => *rect,
            Effect::Redraw => match self.cap.selector.as_ref() {
                Some(s) if s.view().phase == Phase::Confirmed => match s.rect() {
                    Some(r) => r,
                    None => return false,
                },
                _ => return false,
            },
            _ => return false,
        };
        let hover = if before.1 == Some(rect) { before.0 } else { "drag" };
        self.begin_recording(rect, hover, window);
        true
    }

    fn begin_recording(&mut self, rect: PhysRect, hover: &str, window: Option<(u64, PhysRect)>) {
        if self.shutting_down {
            self.end_capture();
            return;
        }
        let Some(snap) = self.snapshot.as_ref() else { return };
        // 창 중앙은 다른 창에 가려질 수 있다. 강조를 만든 핸들을 그대로 녹화기에 넘긴다.
        let layout = snap.layout.clone();
        let target = recording::target_for(hover, rect, window, &layout);
        let app = match &target {
            Some(RecTarget::Window { handle, .. }) => snap.windows.iter().find(|w| w.handle == *handle)
                .map(|w| w.exe.trim_end_matches(".exe").to_string()).filter(|s| !s.is_empty()),
            _ => None,
        };
        // 고르기 화면(정지 화면·오버레이)은 캡처 제외가 아니다 → 먼저 숨긴다(첫 프레임은 어댑터가 잠깐 기다려 받는다)
        self.end_capture();
        match target {
            Some(t) => {
                self.rec.app = app;
                self.start_recording(t, &layout);
            }
            None => self.island(IslandEvent::new(IslandKind::Problem, self.t("island.record.noTarget"))),
        }
    }

    /// 대상이 정해진 녹화 시작(05 §8 C): 공간 확인 → 임시 파일 → 인코더 → 트레이 빨간 점·녹화 섬.
    pub fn start_recording(&mut self, target: RecTarget, layout: &MonitorLayout) {
        if self.shutting_down || self.rec.phase != RecPhase::Idle {
            return;
        }
        self.cancel_delay_quiet();
        self.clear_discarded_capture();
        self.rec.pending_resume_island = None;
        if self.settings.bool("record.mic") && self.rec.recorder_mic_supported()
            && matches!(self.microphone, None | Some(MicStatus::Unsupported))
        {
            self.rec.phase = RecPhase::Starting;
            self.rec.pending_mic = Some(PendingMicStart { target, layout: layout.clone(), deadline_ms: self.clock_ms() + 3_000 });
            self.request_env_refresh(crate::ports::EnvRefresh::Permissions);
            self.island(IslandEvent::new(IslandKind::Info, self.t("island.record.micChecking")));
            self.emit_state();
            return;
        }
        let mut effects = DeferredRecordEffects::default();
        self.start_encoder(target, layout, &mut effects);
        self.apply_record_effects(effects);
    }

    fn start_encoder(&mut self, target: RecTarget, layout: &MonitorLayout, effects: &mut DeferredRecordEffects) {
        let fps = self.settings.get("record.fps").and_then(|v| v.as_u64()).unwrap_or(30) as u32;
        let rec_quality = RecordQuality::from_str_lossy(self.settings.str("record.quality")).unwrap_or_default();
        let rec_max_res = RecordMaxResolution::from_str_lossy(self.settings.str("record.maxResolution")).unwrap_or_default();
        let r = target.rect();
        let (src_w, src_h) = recording::even_size(r.w.max(0) as u32, r.h.max(0) as u32);
        let (w, h) = match recording::fit_max_resolution(src_w, src_h, rec_max_res) {
            Ok(sz) => sz,
            Err(_) => {
                self.rec.app = None;
                self.track_error("record", "bad_size");
                effects.islands.push(IslandEvent::new(IslandKind::Problem, self.t("island.record.startError")));
                return;
            }
        };
        let folder = self.settings.str("output.folder").to_string();
        let temp_dir = if self.rec.async_mode {
            self.rec.temp_dir.clone().or_else(|| self.rec.try_lock_recorder().and_then(|r| r.temp_dir()))
        } else {
            self.rec.recorder.lock().unwrap_or_else(|e| e.into_inner()).temp_dir()
        };
        let Some(dir) = temp_dir else {
            self.rec.app = None;
            self.track_error("record", "unsupported");
            effects.islands.push(IslandEvent::new(IslandKind::Problem, self.t("island.record.unsupported")));
            return;
        };
        self.rec.generation += 1;
        let gen = self.rec.generation;
        let id = self.ports.clock.unix() * 1000 + self.clock_ms() % 1000 + gen;
        let temp = dir.join(recording::temp_name(id));
        let mic_wanted = self.settings.bool("record.mic");
        let mic_device = mic_wanted.then(|| self.settings.str("record.micDevice").to_string());
        let capture_cursor = self.settings.bool("record.cursor");
        let layout_bounds = target.monitor_id().and_then(|id| layout.monitors.iter().find(|m| m.id == id)).map(|m| m.bounds);

        let mic_supported = self.rec.recorder_mic_supported();
        let cancel = Arc::new(AtomicBool::new(false));
        let opts = RecStartOpts {
            target: target.clone(),
            temp_path: temp.clone(),
            video_size: (w, h),
            fps,
            bitrate: recording::bitrate_for(w, h, fps, rec_quality),
            mic_device,
            capture_cursor,
        };
        self.rec.phase = RecPhase::Starting;
        self.rec.active_gen = gen;
        self.rec.start_cancel = Some(cancel.clone());
        self.rec.pending_start_cancel = None;
        self.rec.monitor_bounds = layout_bounds;
        self.rec.target = Some(target.clone());
        self.rec.temp = Some(temp.clone());
        self.rec.in_flight_temps.insert(temp);
        self.rec.size = (w, h);
        self.rec.fps = fps;
        self.rec.mic_on = false;
        self.rec.tracked_rect = None;
        self.rec.last_stats = RecStats::default();
        let job = RecJob::Start {
            gen,
            cancel,
            opts,
            target,
            layout_bounds,
            folder,
            mic_wanted,
            mic_supported,
            mic_access: self.microphone,
            rec_quality,
            rec_max_res,
            w,
            h,
            fps,
        };
        if self.rec.async_mode {
            effects.emit_state = true;
            self.enqueue_record_job_with(effects, job);
        } else {
            let done = execute_rec_job(&self.rec.recorder, None, job);
            self.apply_rec_done_with(effects, done);
        }
    }

    fn handle_start_error_with(&mut self, effects: &mut DeferredRecordEffects, e: &str) {
        log::warn!("recording start failed: {e}");
        self.reset_recording_with(effects, false);
        self.rec.app = None;
        self.rec.temp = None;
        self.rec.start_cancel = None;
        self.rec.pending_start_cancel = None;
        self.rec.pending_mic = None;
        let (err_code, key) = if e == REC_MEDIA_FEATURE_PACK_MISSING {
            ("unsupported", "island.record.mediaFeaturePack")
        } else if e.starts_with(REC_UNSUPPORTED) {
            ("unsupported", "island.record.unsupported")
        } else {
            ("start_failed", "island.record.startError")
        };
        self.track_error("record", err_code);
        effects.islands.push(IslandEvent::new(IslandKind::Problem, self.t(key)));
    }

    #[allow(clippy::too_many_arguments)]
    fn commit_recording_started_with(
        &mut self,
        effects: &mut DeferredRecordEffects,
        gen: u64,
        target: RecTarget,
        temp: PathBuf,
        layout_bounds: Option<PhysRect>,
        w: u32,
        h: u32,
        fps: u32,
        rec_quality: RecordQuality,
        rec_max_res: RecordMaxResolution,
        capture_cursor: bool,
        mic_wanted: bool,
        mic_supported: bool,
        mic_access: Option<MicStatus>,
        actual_mic: bool,
        warn: Option<u64>,
        window_rect: Option<Option<PhysRect>>,
    ) {
        if self.rec.active_gen == gen && self.rec.phase == RecPhase::Finalizing {
            // `Started`가 UI에 도착하기 직전에 F3 중지·버리기·잠금 요청이 들어왔으면 보류된 요청에 맞춰 마무리·폐기를 한 번 예약한다.
            let pending = self.rec.pending_start_cancel.take();
            self.rec.start_cancel = None;
            let active_temp = self.rec.temp.take().unwrap_or(temp);
            let app = self.rec.app.take();
            self.reset_recording_with(effects, true);
            match pending {
                Some(StartCancelKind::Discard) => {
                    self.enqueue_record_job_with(
                        effects,
                        RecJob::Abort {
                            gen,
                            temp: Some(active_temp),
                            reason: AbortReason::UserDiscard,
                        },
                    );
                }
                Some(StartCancelKind::Stop(why)) => {
                    let folder = self.settings.str("output.folder").to_string();
                    let date_dir = self.current_date_dir();
                    let stem_spec = self.prepare_recording_stem_spec(app, &folder, date_dir.as_deref());
                    self.enqueue_record_job_with(
                        effects,
                        RecJob::StopAndKeep {
                            gen,
                            temp: Some(active_temp),
                            stem_spec,
                            folder,
                            date_dir,
                            why,
                        },
                    );
                }
                None => {
                    let folder = self.settings.str("output.folder").to_string();
                    let date_dir = self.current_date_dir();
                    let stem_spec = self.prepare_recording_stem_spec(app, &folder, date_dir.as_deref());
                    self.enqueue_record_job_with(
                        effects,
                        RecJob::StopAndKeep {
                            gen,
                            temp: Some(active_temp),
                            stem_spec,
                            folder,
                            date_dir,
                            why: None,
                        },
                    );
                }
            }
            return;
        }
        if self.rec.active_gen != gen || self.rec.phase != RecPhase::Starting {
            self.rec.in_flight_temps.remove(&temp);
            return;
        }
        let now = self.clock_ms();
        self.rec.phase = RecPhase::Recording;
        self.rec.start_cancel = None;
        self.rec.pending_start_cancel = None;
        self.rec.monitor_bounds = layout_bounds;
        self.rec.target = Some(target.clone());
        self.rec.temp = Some(temp);
        self.rec.started_ms = now;
        self.rec.last_status_ms = now;
        self.rec.quiet_until = 0;
        self.rec.size = (w, h);
        self.rec.fps = fps;
        self.rec.mic_on = actual_mic;
        self.rec.tracked_rect = None;
        self.rec.last_stats = RecStats { elapsed_ms: 0, bytes: 0, frames: 0, width: w, height: h };
        if self.mode == Mode::Idle {
            self.mode = Mode::Recording { started_ms: now };
        }
        let quality_str = match rec_quality {
            RecordQuality::High => "high",
            RecordQuality::Standard => "standard",
            RecordQuality::Compact => "compact",
        };
        let max_res_str = match rec_max_res {
            RecordMaxResolution::Original => "original",
            RecordMaxResolution::P1080 => "1080p",
            RecordMaxResolution::P720 => "720p",
        };
        self.track(
            crate::ports::TelemetryEvent::activity("record_started", Some("record"))
                .prop("target", target.kind_name())
                .prop("fps", fps)
                .prop("quality", quality_str)
                .prop("max_res", max_res_str)
                .prop("mic", actual_mic)
                .prop("cursor", capture_cursor),
        );
        // 계측 줄: 종류·크기만(창 제목·파일 이름 없음, R-LOG-1)
        log::info!("recording started: {} {w}x{h} {fps}fps", target.kind_name());
        let first_hint = !self.settings.bool("record.firstHintDone");
        if first_hint {
            // 사용자 실행 취소 기록(history)을 건드리지 않고 내부 플래그만 저장한 뒤 state 1회로 묶어 알린다.
            self.set_internal_bool_setting("record.firstHintDone", true);
        }
        effects.emit_state = true;
        if let Some(update) = window_rect {
            self.apply_tracked_window_rect(update, Some(effects));
        }

        if first_hint {
            let mut ev = self.record_island(0);
            ev.text = self.t("island.record.firstHint");
            effects.islands.push(ev);
            self.rec.quiet_until = now + FIRST_HINT_MS;
        } else {
            effects.islands.push(self.record_island(0));
        }
        if mic_wanted && !mic_supported && !self.rec.mic_notice_done {
            self.rec.mic_notice_done = true;
            effects.islands.push(IslandEvent::new(IslandKind::Info, self.t("island.record.micPending")).detail(self.t("island.record.videoOnly")));
            self.rec.quiet_until = self.rec.quiet_until.max(now + NOTICE_MS);
        } else if mic_wanted && mic_supported && matches!(mic_access, None | Some(MicStatus::Unsupported)) {
            effects.islands.push(IslandEvent::new(IslandKind::Info, self.t("island.record.micChecking")).detail(self.t("island.record.videoOnly")));
            self.rec.quiet_until = self.rec.quiet_until.max(now + NOTICE_MS);
        } else if mic_wanted && mic_supported && mic_access != Some(MicStatus::Granted) {
            let mut ev = IslandEvent::new(IslandKind::Info, self.t("island.record.micDenied")).detail(self.t("island.record.videoOnly"));
            if self.platform == Platform::Mac {
                ev = ev.button(&self.t("island.perm.openScreenBtn"), crate::ACTION_PERM_MIC, None);
            }
            #[cfg(windows)]
            if self.platform == Platform::Win {
                ev = ev.button(&self.t("island.perm.openScreenBtn"), crate::ACTION_PERM_MIC, None);
            }
            effects.islands.push(ev);
            self.rec.quiet_until = self.rec.quiet_until.max(now + NOTICE_MS);
        } else if mic_wanted && mic_supported && mic_access == Some(MicStatus::Granted) && !actual_mic {
            effects.islands.push(IslandEvent::new(IslandKind::Info, self.t("island.record.micUnavailable")).detail(self.t("island.record.videoOnly")));
            self.rec.quiet_until = self.rec.quiet_until.max(now + NOTICE_MS);
        }
        if let Some(m) = warn {
            effects.islands.push(IslandEvent::new(IslandKind::Info, self.tp("island.record.lowDisk", m)));
            self.rec.quiet_until = self.rec.quiet_until.max(now + NOTICE_MS);
        }
    }

    /// 녹화 섬(04 S11): 빨간 점 · 경과 · 크기 · fps · 마이크 꺼짐 · [■ 중지 F3].
    pub(crate) fn record_island(&self, elapsed_ms: u64) -> IslandEvent {
        let stats = self.rec.stats_nonblocking();
        let (w, h) = if stats.width > 0 { (stats.width, stats.height) } else { self.rec.size };
        let key = self.key_text("record");
        let mut ev = IslandEvent::new(IslandKind::Mode, self.t("island.record.recording"))
            .variant("record")
            .button(&self.t("island.record.stopBtn"), "record.stop", key.as_deref());
        ev.value = Some(format!("{} · {w}×{h} · {}fps", recording::clock_label(elapsed_ms), self.rec.fps));
        ev.mode = Some("record".into());
        ev.mic_off = !self.rec.mic_on;
        ev
    }

    /// 상태(트레이 빨간 점·녹화 섬·꺾쇠 창이 읽는다).
    pub(crate) fn recording_view(&self) -> Recording {
        let active = self.recording_active();
        let mic_supported = self.rec.recorder_mic_supported();
        if !active || self.rec.pending_mic.is_some() {
            return Recording { phase: self.rec.phase, mic_supported, ..Default::default() };
        }
        if self.rec.phase == RecPhase::Starting {
            return Recording {
                active,
                elapsed_ms: 0,
                phase: self.rec.phase,
                bytes: 0,
                width: self.rec.size.0,
                height: self.rec.size.1,
                fps: self.rec.fps,
                mic_on: self.rec.mic_on,
                mic_supported,
                rect: self.rec.target.as_ref().map(|t| t.rect()),
                target: self.rec.target.as_ref().map(|t| t.kind_name()),
            };
        }
        let stats = self.rec.stats_nonblocking();
        let (w, h) = if stats.width > 0 { (stats.width, stats.height) } else { self.rec.size };
        Recording {
            active,
            elapsed_ms: self.clock_ms().saturating_sub(self.rec.started_ms),
            phase: self.rec.phase,
            bytes: stats.bytes,
            width: w,
            height: h,
            fps: self.rec.fps,
            mic_on: self.rec.mic_on,
            mic_supported,
            rect: self.rec.target.as_ref().map(|t| t.rect()),
            target: self.rec.target.as_ref().map(|t| t.kind_name()),
        }
    }

    /// 녹화 섬 [중지]·F3·트레이.
    pub fn stop_recording(&mut self) {
        self.finish_recording(None);
    }

    /// 트레이 "녹화 시작·중지"(`record.toggle`).
    pub fn toggle_record(&mut self) {
        if self.shutting_down || self.rec.phase == RecPhase::Finalizing {
            return;
        }
        if self.recording_active() {
            self.stop_recording();
        } else {
            self.start_capture(CaptureKind::Record);
        }
    }

    /// 마무리 → 이름 규칙으로 저장 폴더에 옮김 → "녹화를 저장했어요 · 길이 · 크기"(05 §8 U→C).
    fn finish_recording(&mut self, why: Option<StopReason>) {
        let mut effects = DeferredRecordEffects::default();
        self.finish_recording_with(&mut effects, why);
        self.apply_record_effects(effects);
    }

    fn finish_recording_with(&mut self, effects: &mut DeferredRecordEffects, why: Option<StopReason>) {
        if self.cancel_pending_mic(effects) {
            return;
        }
        match self.rec.phase {
            RecPhase::Starting => {
                // 인코더 기동 중 중지 요청: 취소 플래그만 세우고 빈 핸들에 stop()을 부르지 않는다.
                if let Some(c) = &self.rec.start_cancel {
                    c.store(true, Ordering::Release);
                }
                self.rec.pending_start_cancel = Some(StartCancelKind::Stop(why));
                self.rec.phase = RecPhase::Finalizing;
                effects.emit_state = true;
                return;
            }
            RecPhase::Recording => {}
            RecPhase::Idle | RecPhase::Picking | RecPhase::Finalizing => return,
        }
        self.rec.phase = RecPhase::Finalizing;
        let gen = self.rec.active_gen;
        let temp = self.rec.temp.take();
        let app = self.rec.app.take();
        let folder = self.settings.str("output.folder").to_string();
        let date_dir = self.current_date_dir();

        if self.rec.async_mode {
            let stem_spec = self.prepare_recording_stem_spec(app, &folder, date_dir.as_deref());
            self.reset_recording_with(effects, true);
            self.enqueue_record_job_with(
                effects,
                RecJob::StopAndKeep {
                    gen,
                    temp,
                    stem_spec,
                    folder,
                    date_dir,
                    why,
                },
            );
            return;
        }

        // 동기 경로
        let result = self.rec.recorder.lock().unwrap_or_else(|e| e.into_inner()).stop();
        self.reset_recording_with(effects, false);
        let keep_result = match (&result, &temp) {
            (Ok(_), Some(t)) => {
                let stem = self.recording_stem(app);
                Some(self.rec.recorder.lock().unwrap_or_else(|e| e.into_inner()).keep_file_in(t, &folder, date_dir.as_deref(), &stem))
            }
            _ => None,
        };
        if let Some(t) = &temp {
            self.rec.in_flight_temps.remove(t);
        }
        self.commit_recording_finalized_with(effects, gen, temp, result, keep_result, 0, (0, 0, 0), why, false);
    }

    #[allow(clippy::too_many_arguments)]
    fn commit_recording_finalized_with(
        &mut self,
        effects: &mut DeferredRecordEffects,
        gen: u64,
        temp: Option<PathBuf>,
        result: Result<RecStats, String>,
        keep_result: Option<Result<crate::ports::SavedFile, String>>,
        used_n: u32,
        day: (u16, u8, u8),
        why: Option<StopReason>,
        from_worker: bool,
    ) {
        if let Some(t) = &temp {
            self.rec.in_flight_temps.remove(t);
        }
        if from_worker && self.rec.active_gen == gen && self.rec.phase == RecPhase::Finalizing {
            self.rec.phase = RecPhase::Idle;
            effects.emit_state = true;
        }
        if used_n > 0 && self.cap.save_day == day {
            self.cap.save_seq = self.cap.save_seq.max(used_n);
        }
        // 잠금·절전 중 자동 중지이거나 마무리 완료 시점에 화면이 잠겨 있으면 풀림·재개 시 다시 띄운다.
        let defer_on_resume = matches!(why, Some(StopReason::Lock | StopReason::Suspend)) || self.rec.screen_locked;
        let why_text = why.map(|r| self.t(r.key()));
        let with_why = move |tail: String| match &why_text {
            Some(w) => format!("{w} · {tail}"),
            None => tail,
        };
        let push_stop = |svc: &mut Self, effects: &mut DeferredRecordEffects, ev: IslandEvent| {
            if defer_on_resume {
                svc.rec.pending_resume_island = Some(ev.clone().duration_ms(RESUME_REASON_ISLAND_MS));
            }
            effects.islands.push(ev);
        };
        let (stats, kr) = match (result, keep_result) {
            (Ok(stats), Some(kr)) => (stats, kr),
            (r, _) => {
                if let Err(e) = r {
                    log::warn!("recording finalize failed: {e}");
                }
                self.track_error("record", "finalize_failed");
                push_stop(
                    self,
                    effects,
                    IslandEvent::new(IslandKind::Problem, self.t("island.record.finalizeError")).detail(with_why(self.t("island.record.retryNextLaunch"))),
                );
                return;
            }
        };
        match kr {
            Ok(f) => {
                log::info!("recording saved: {} ms, {} bytes, {} frames", stats.elapsed_ms, stats.bytes, stats.frames);
                self.record_saved_island_path(&f.path);
                self.track(
                    crate::ports::TelemetryEvent::activity("record_finished", Some("record"))
                        .prop("duration_bucket", crate::duration_bucket_secs(stats.elapsed_ms / 1000))
                        .prop("stop_reason", why.map_or("user", StopReason::telemetry_reason)),
                );
                let title = self.t(if f.fell_back { "island.record.savedPictures" } else { "island.record.saved" });
                let mut ev = IslandEvent::new(IslandKind::Result, title).variant("result").button(&self.t("island.action.openFolder"), "folder.openSaved", None);
                ev.value = Some(format!("{} · {}", recording::clock_label(stats.elapsed_ms), recording::size_label(stats.bytes)));
                ev.detail = Some(with_why(f.name));
                push_stop(self, effects, ev);
            }
            Err(e) => {
                log::warn!("recording move failed: {e}");
                self.track_error("record", "move_failed");
                push_stop(
                    self,
                    effects,
                    IslandEvent::new(IslandKind::Problem, self.t("island.record.moveError")).detail(with_why(self.t("island.record.retryNextLaunch"))),
                );
            }
        }
    }

    /// 녹화 섬 [버리기](05 §8 D).
    pub fn discard_recording(&mut self) {
        let mut effects = DeferredRecordEffects::default();
        if self.cancel_pending_mic(&mut effects) {
            self.apply_record_effects(effects);
            return;
        }
        match self.rec.phase {
            RecPhase::Starting => {
                if let Some(c) = &self.rec.start_cancel {
                    c.store(true, Ordering::Release);
                }
                self.rec.pending_start_cancel = Some(StartCancelKind::Discard);
                self.rec.phase = RecPhase::Finalizing;
                self.emit_state();
                return;
            }
            RecPhase::Recording => {}
            RecPhase::Idle | RecPhase::Picking | RecPhase::Finalizing => return,
        }
        let gen = self.rec.active_gen;
        let temp = self.rec.temp.take();
        self.rec.app = None;
        if self.rec.async_mode {
            self.rec.phase = RecPhase::Finalizing;
            self.reset_recording_keeping_finalizing();
            self.enqueue_record_job(RecJob::Abort { gen, temp, reason: AbortReason::UserDiscard });
            return;
        }
        self.rec.recorder.lock().unwrap_or_else(|e| e.into_inner()).abort();
        if let Some(t) = &temp {
            self.rec.in_flight_temps.remove(t);
        }
        self.reset_recording();
        self.track(crate::ports::TelemetryEvent::activity("record_discarded", Some("record")));
        self.island(IslandEvent::new(IslandKind::Info, self.t("island.record.discarded")));
    }

    fn enqueue_record_job(&mut self, job: RecJob) {
        let mut effects = DeferredRecordEffects::default();
        self.enqueue_record_job_with(&mut effects, job);
        self.apply_record_effects(effects);
    }

    fn retry_enqueue_after_disconnect_with(
        &mut self,
        effects: &mut DeferredRecordEffects,
        job: RecJob,
    ) -> Result<(), Box<RecJob>> {
        if !matches!(&job, RecJob::RecoverLeftovers { .. }) {
            self.rec.recovering_leftovers = false;
        }
        self.recover_disconnected_worker_with(effects, Some(&job));
        self.rec.retry_on_fresh_worker(job)
    }

    fn enqueue_record_job_with(&mut self, effects: &mut DeferredRecordEffects, job: RecJob) {
        let mut failed_job = None;
        if self.rec.try_ensure_worker().is_none() {
            failed_job = Some(job);
        } else if !self.rec.enqueue_adapter_reset_if_needed() {
            log::warn!("record worker channel closed before adapter reset; recovering and respawning worker");
            if let Err(returned) = self.retry_enqueue_after_disconnect_with(effects, job) {
                failed_job = Some(*returned);
            }
        } else if let Err(returned) = self.rec.send_job_to_worker(job) {
            log::warn!("record worker channel closed on send; recovering and respawning worker");
            if let Err(returned2) = self.retry_enqueue_after_disconnect_with(effects, *returned) {
                failed_job = Some(*returned2);
            }
        }
        let Some(job) = failed_job else {
            return;
        };
        log::warn!("failed to enqueue record job; recovering session");
        match job {
            RecJob::Prepare | RecJob::ResetAdapter => {}
            RecJob::Start { gen, opts, .. } => {
                self.rec.in_flight_temps.remove(&opts.temp_path);
                if self.rec.active_gen == gen {
                    self.handle_start_error_with(effects, "record worker unavailable");
                }
            }
            RecJob::StopAndKeep { gen, temp, why, .. } => {
                if let Some(t) = &temp {
                    self.rec.in_flight_temps.remove(t);
                }
                if self.rec.active_gen == gen && self.rec.phase == RecPhase::Finalizing {
                    self.rec.phase = RecPhase::Idle;
                    effects.emit_state = true;
                }
                self.track_error("record", "finalize_failed");
                let tail = match why {
                    Some(r) => format!("{} · {}", self.t(r.key()), self.t("island.record.retryNextLaunch")),
                    None => self.t("island.record.retryNextLaunch"),
                };
                effects.islands.push(IslandEvent::new(IslandKind::Problem, self.t("island.record.finalizeError")).detail(tail));
            }
            RecJob::Abort { gen, temp, reason } => {
                if let Some(t) = &temp {
                    self.rec.in_flight_temps.remove(t);
                }
                if self.rec.active_gen == gen && self.rec.phase == RecPhase::Finalizing {
                    self.rec.phase = RecPhase::Idle;
                    effects.emit_state = true;
                }
                match reason {
                    AbortReason::UserDiscard => {
                        self.track(crate::ports::TelemetryEvent::activity("record_discarded", Some("record")));
                        effects.islands.push(IslandEvent::new(IslandKind::Info, self.t("island.record.discarded")));
                    }
                    AbortReason::EncoderFailed => {
                        self.track_error("record", "encoder_failed");
                        effects.islands.push(IslandEvent::new(IslandKind::Problem, self.t("island.record.startError")));
                    }
                }
            }
            RecJob::RecoverLeftovers { items, keep, .. } => {
                self.rec.recovering_leftovers = false;
                self.rec.leftovers = items.into_iter().map(|(l, _)| l).collect();
                let key = if keep { "island.record.moveError" } else { "island.record.deleteError" };
                effects.islands.push(IslandEvent::new(IslandKind::Problem, self.t(key)));
            }
        }
    }

    fn finish_start_cancelled_with(&mut self, effects: &mut DeferredRecordEffects, kind: Option<StartCancelKind>) {
        self.rec.temp = None;
        self.rec.app = None;
        self.rec.start_cancel = None;
        self.reset_recording_with(effects, false);
        match kind {
            Some(StartCancelKind::Discard) => {
                self.track(crate::ports::TelemetryEvent::activity("record_discarded", Some("record")));
                effects.islands.push(IslandEvent::new(IslandKind::Info, self.t("island.record.discarded")));
            }
            Some(StartCancelKind::Stop(Some(why))) => {
                let msg = self.t(why.key());
                let ev = IslandEvent::new(IslandKind::Info, msg);
                if matches!(why, StopReason::Lock | StopReason::Suspend) || self.rec.screen_locked {
                    self.rec.pending_resume_island = Some(ev.clone().duration_ms(RESUME_REASON_ISLAND_MS));
                }
                effects.islands.push(ev);
            }
            _ => {}
        }
    }

    fn cancel_pending_mic(&mut self, effects: &mut DeferredRecordEffects) -> bool {
        if self.rec.pending_mic.take().is_none() {
            return false;
        }
        self.rec.app = None;
        self.reset_recording_with(effects, false);
        effects.islands.push(IslandEvent::new(IslandKind::End, ""));
        true
    }

    fn reset_recording(&mut self) {
        let mut effects = DeferredRecordEffects::default();
        self.reset_recording_with(&mut effects, false);
        self.apply_record_effects(effects);
    }

    fn reset_recording_keeping_finalizing(&mut self) {
        let mut effects = DeferredRecordEffects::default();
        self.reset_recording_with(&mut effects, true);
        self.apply_record_effects(effects);
    }

    fn reset_recording_with(&mut self, effects: &mut DeferredRecordEffects, keep_finalizing: bool) {
        if !keep_finalizing {
            self.rec.phase = RecPhase::Idle;
        }
        self.rec.target = None;
        self.rec.tracked_rect = None;
        self.rec.monitor_bounds = None;
        self.rec.pending_start_effects = None;
        self.rec.last_stats = RecStats::default();
        if matches!(self.mode, Mode::Recording { .. }) {
            self.mode = Mode::Idle;
            effects.islands.push(IslandEvent::new(IslandKind::End, ""));
        }
        effects.emit_state = true;
    }

    /// 창 추적 녹화 중 대상 창의 화면 자리 변화(`Some(rect)` = 표시/이동, `None` = 최소화·다른 데스크톱/Space로 숨김).
    pub fn on_tracked_window_rect(&mut self, rect: Option<PhysRect>) {
        if let Some(effects) = self.on_tracked_window_rect_deferred(rect) {
            self.apply_record_effects(effects);
        }
    }

    /// 창 추적 녹화 중 대상 창의 화면 자리 변화를 잠금 밖 발행을 위한 효과 묶음으로 반환한다.
    pub fn on_tracked_window_rect_deferred(&mut self, rect: Option<PhysRect>) -> Option<DeferredRecordEffects> {
        let mut effects = DeferredRecordEffects::default();
        self.apply_tracked_window_rect(rect, Some(&mut effects));
        (!effects.is_empty()).then_some(effects)
    }

    fn apply_tracked_window_rect(&mut self, rect: Option<PhysRect>, effects: Option<&mut DeferredRecordEffects>) {
        if self.rec.phase != RecPhase::Recording || !matches!(self.rec.target, Some(RecTarget::Window { .. })) {
            return;
        }
        if self.rec.tracked_rect == Some(rect) {
            return;
        }
        self.rec.tracked_rect = Some(rect);
        if let Some(pending) = self.rec.pending_start_effects.as_mut() {
            pending.record_frame = Some(rect);
            return;
        }
        if let Some(eff) = effects {
            eff.record_frame = Some(rect);
        } else {
            self.ports.notifier.record_frame(rect);
        }
    }

    /// 녹화 파일 이름 스냅숏(잠금 안에서 순번 힌트만 예약, 디스크 조회는 워커에서 수행).
    fn prepare_recording_stem_spec(&mut self, app: Option<String>, folder: &str, date_dir: Option<&str>) -> RecStemSpec {
        let mut base = self.ports.clock.local();
        base.app = app;
        let template = self.settings.str("output.template").to_string();
        let day = (base.year, base.month, base.day);
        if self.cap.save_day != day {
            self.cap.save_day = day;
            self.cap.save_seq = 0;
        }
        self.cap.save_seq = self.cap.save_seq.saturating_add(1);
        let start_n = self.cap.save_seq;
        RecStemSpec {
            template,
            base,
            folder: folder.to_string(),
            default_folder: self.ports.files.default_folder(),
            date_dir: date_dir.map(str::to_string),
            start_n,
        }
    }

    /// 녹화 파일 이름(동기 경로용).
    fn recording_stem(&mut self, app: Option<String>) -> String {
        let mut t = self.ports.clock.local();
        t.app = app;
        let template = self.settings.str("output.template").to_string();
        let folder = self.settings.str("output.folder").to_string();
        let date_dir = self.current_date_dir();
        t.n = self.allocate_save_seq(&template, &t, &folder, date_dir.as_deref(), "mp4");
        naming::render(&template, &t).unwrap_or_else(|_| "shookshok".into())
    }

    /// 잠금·절전·녹화하던 모니터가 사라짐 → 자동 중지·저장(05 §8, 02 §7).
    pub(crate) fn record_on_system_event(&mut self, ev: SystemEvent) {
        if matches!(ev, SystemEvent::Unlock | SystemEvent::Resume) {
            self.rec.screen_locked = false;
            if self.mode == Mode::Idle && self.rec.phase == RecPhase::Idle {
                if let Some(island) = self.rec.pending_resume_island.take() {
                    self.island(island);
                }
            }
            return;
        }
        if matches!(ev, SystemEvent::Lock | SystemEvent::Suspend) {
            self.rec.screen_locked = true;
        }
        if !self.recording_active() {
            return;
        }
        match ev {
            SystemEvent::Lock => self.finish_recording(Some(StopReason::Lock)),
            SystemEvent::Suspend => self.finish_recording(Some(StopReason::Suspend)),
            SystemEvent::DisplayChange => {
                // WM_SETTINGCHANGE도 여기로 온다 — 배치가 그대로면 대기·녹화를 계속한다.
                let layout = self.ports.monitors.layout();
                if self.rec.pending_mic.as_ref().is_some_and(|p| p.layout != layout)
                    || self.rec.monitor_bounds.is_some_and(|b| !layout.monitors.iter().any(|m| m.bounds == b))
                {
                    self.finish_recording(Some(StopReason::DisplayChanged));
                }
            }
            _ => {}
        }
    }

    /// 송신 실패와 수신 단절 양쪽에서 동일한 복구 절차로 이전 워커의 미처리 작업·카운터·잠금·어댑터를 정산한다.
    fn recover_disconnected_worker_with(
        &mut self,
        effects: &mut DeferredRecordEffects,
        incoming_job: Option<&RecJob>,
    ) {
        let dead_worker = self.rec.worker.take();
        if let Some(ref w) = dead_worker {
            while let Ok(done) = w.done_rx.try_recv() {
                self.rec.pending_jobs = self.rec.pending_jobs.saturating_sub(1);
                self.rec.consumed_jobs = self.rec.consumed_jobs.saturating_add(1);
                let _ = self.rec.in_flight_jobs.pop_front();
                self.apply_rec_done_with(effects, done);
            }
        }
        drop(dead_worker);
        self.rec.sync_disconnected_worker();
        let lost_jobs = std::mem::take(&mut self.rec.in_flight_jobs);
        let reset_job_panicked = lost_jobs.iter().any(|j| matches!(j, InFlightJob::ResetAdapter));
        let has_recorder_touching_lost = lost_jobs.iter().any(|j| {
            matches!(
                j,
                InFlightJob::Prepare
                    | InFlightJob::ResetAdapter
                    | InFlightJob::Start { .. }
                    | InFlightJob::StopAndKeep { .. }
                    | InFlightJob::Abort { .. }
            )
        });
        let need_adapter_reset = has_recorder_touching_lost
            || (incoming_job.is_none() && self.rec.phase == RecPhase::Recording)
            || incoming_job.is_some_and(|j| !matches!(j, RecJob::StopAndKeep { .. }));
        self.rec.replace_recorder_mutex(need_adapter_reset);

        let incoming_is_recover = matches!(incoming_job, Some(RecJob::RecoverLeftovers { .. }));
        let mut settled_session = false;
        for lost in lost_jobs {
            match lost {
                InFlightJob::Prepare => {}
                InFlightJob::ResetAdapter => {
                    self.rec.adapter_needs_reset = true;
                    effects.emit_state = true;
                }
                InFlightJob::Start { gen, temp } => {
                    self.rec.in_flight_temps.remove(&temp);
                    if self.rec.active_gen == gen {
                        settled_session = true;
                        if let Some(kind) = self.rec.pending_start_cancel.take() {
                            self.finish_start_cancelled_with(effects, Some(kind));
                        } else {
                            self.handle_start_error_with(effects, "record worker disconnected");
                        }
                    }
                }
                InFlightJob::StopAndKeep { gen, temp, why } => {
                    // 임시 파일은 다음 실행 남은 녹화 복구를 위해 디스크에 보존한다.
                    if let Some(t) = &temp {
                        self.rec.in_flight_temps.remove(t);
                    }
                    if self.rec.active_gen == gen && self.rec.phase == RecPhase::Finalizing {
                        settled_session = true;
                        self.rec.phase = RecPhase::Idle;
                        effects.emit_state = true;
                    }
                    self.track_error("record", "finalize_failed");
                    let tail = match why {
                        Some(r) => format!("{} · {}", self.t(r.key()), self.t("island.record.retryNextLaunch")),
                        None => self.t("island.record.retryNextLaunch"),
                    };
                    effects.islands.push(IslandEvent::new(IslandKind::Problem, self.t("island.record.finalizeError")).detail(tail));
                }
                InFlightJob::Abort { gen, temp, reason } => {
                    if let Some(t) = &temp {
                        self.rec.in_flight_temps.remove(t);
                    }
                    if self.rec.active_gen == gen && self.rec.phase == RecPhase::Finalizing {
                        settled_session = true;
                        self.rec.phase = RecPhase::Idle;
                        effects.emit_state = true;
                    }
                    match reason {
                        AbortReason::UserDiscard => {
                            self.track(crate::ports::TelemetryEvent::activity("record_discarded", Some("record")));
                            effects.islands.push(IslandEvent::new(IslandKind::Info, self.t("island.record.discarded")));
                        }
                        AbortReason::EncoderFailed => {
                            self.track_error("record", "encoder_failed");
                            effects.islands.push(IslandEvent::new(IslandKind::Problem, self.t("island.record.startError")));
                        }
                    }
                }
                InFlightJob::RecoverLeftovers { keep } => {
                    if !incoming_is_recover {
                        self.rec.recovering_leftovers = false;
                    }
                    let key = if keep { "island.record.moveError" } else { "island.record.deleteError" };
                    effects.islands.push(IslandEvent::new(IslandKind::Problem, self.t(key)));
                }
            }
        }

        if incoming_job.is_none() && !settled_session {
            // 임시 파일은 다음 실행 남은 녹화 복구를 위해 디스크에 보존한다.
            self.rec.in_flight_temps.clear();
            self.rec.temp = None;
            self.rec.app = None;
            self.rec.start_cancel = None;
            self.rec.pending_start_cancel = None;
            if self.rec.recovering_leftovers {
                self.rec.recovering_leftovers = false;
                effects.islands.push(IslandEvent::new(IslandKind::Problem, self.t("island.record.moveError")));
            }
            match self.rec.phase {
                RecPhase::Starting => {
                    self.handle_start_error_with(effects, "record worker disconnected");
                }
                RecPhase::Recording | RecPhase::Finalizing => {
                    self.reset_recording_with(effects, false);
                    self.track_error("record", "finalize_failed");
                    effects.islands.push(
                        IslandEvent::new(IslandKind::Problem, self.t("island.record.finalizeError"))
                            .detail(self.t("island.record.retryNextLaunch")),
                    );
                }
                RecPhase::Idle | RecPhase::Picking => {
                    effects.emit_state = true;
                }
            }
        }
        // 패닉 뒤 어댑터 초기화 작업을 새 워커 큐에 즉시 올려 완료까지 RecordWaiter로 추적한다.
        if self.rec.adapter_needs_reset && !reset_job_panicked && self.rec.try_ensure_worker().is_some() {
            let _ = self.rec.enqueue_adapter_reset_if_needed();
        }
    }

    /// 비동기 녹화 워커에서 완료된 결과 1건을 꺼내 상태만 반영하고, 알림 묶음을 돌려준다.
    /// 채널에 남은 완료 건이 있으면 다음 틱이 이어서 거두도록 티커를 깨운다.
    pub fn poll_record_worker_effects(&mut self) -> Option<DeferredRecordEffects> {
        let mut effects = DeferredRecordEffects::default();
        let mut progressed = self.resolve_pending_start_effects_with(&mut effects);
        if let Some(worker) = self.rec.worker.as_ref() {
            match worker.done_rx.try_recv() {
                Ok(done) => {
                    progressed = true;
                    self.rec.pending_jobs = self.rec.pending_jobs.saturating_sub(1);
                    self.rec.consumed_jobs = self.rec.consumed_jobs.saturating_add(1);
                    let _ = self.rec.in_flight_jobs.pop_front();
                    if self.has_ready_async_work() {
                        self.wake_ticker();
                    }
                    let mut done_effects = DeferredRecordEffects::default();
                    let phase_before = self.rec.phase;
                    self.apply_rec_done_with(&mut done_effects, done);
                    if phase_before == RecPhase::Starting && self.rec.phase == RecPhase::Recording {
                        self.check_immediate_recording_failure_with(&mut done_effects);
                    }
                    if self.resolve_pending_start_effects_with(&mut effects) {
                        progressed = true;
                    }
                    merge_record_effects(&mut effects, done_effects);
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    log::warn!("record worker channel disconnected; resetting recording session");
                    self.rec.pending_start_effects = None;
                    self.recover_disconnected_worker_with(&mut effects, None);
                    return Some(effects);
                }
            }
        }
        progressed.then_some(effects)
    }

    fn check_immediate_recording_failure_with(&mut self, effects: &mut DeferredRecordEffects) {
        let Some(mut rec) = self.rec.try_lock_recorder() else {
            // 녹화기 잠금을 얻지 못하면 즉시 실패 여부를 확정할 수 없으므로 시작 효과 발행을 보류한다.
            self.rec.pending_start_effects = Some(std::mem::take(effects));
            return;
        };
        let failure = rec.take_failure();
        let stats_now = rec.stats();
        drop(rec);
        self.rec.last_stats = stats_now;
        if let Some(f) = failure {
            log::warn!("recording stopped immediately after start: {f}");
            effects.islands.clear();
            effects.record_frame = None;
            self.handle_recording_failure_with(effects, &f);
        }
    }

    fn resolve_pending_start_effects_with(&mut self, effects: &mut DeferredRecordEffects) -> bool {
        if self.rec.pending_start_effects.is_none() {
            return false;
        }
        if self.rec.phase != RecPhase::Recording {
            self.rec.pending_start_effects = None;
            return false;
        }
        let Some(mut rec) = self.rec.try_lock_recorder() else {
            return false;
        };
        let failure = rec.take_failure();
        let stats_now = rec.stats();
        drop(rec);
        self.rec.last_stats = stats_now;
        let pending = self.rec.pending_start_effects.take().unwrap_or_default();
        if let Some(f) = failure {
            log::warn!("recording stopped while start effects were held: {f}");
            self.handle_recording_failure_with(effects, &f);
        } else {
            merge_record_effects(effects, pending);
        }
        true
    }

    fn handle_recording_failure_with(&mut self, effects: &mut DeferredRecordEffects, failure: &str) {
        let has_recorded_data = self.rec.last_stats.frames > 0 || self.rec.last_stats.bytes > 0;
        if failure.starts_with(REC_ENCODER_FAILED) && !has_recorded_data {
            // 인코더가 첫 프레임 전에 서지 못함 — 저장할 것이 없다(임시 파일은 어댑터가 지움)
            let temp = self.rec.temp.take();
            self.rec.app = None;
            if self.rec.async_mode {
                let gen = self.rec.active_gen;
                self.rec.phase = RecPhase::Finalizing;
                self.reset_recording_with(effects, true);
                self.enqueue_record_job_with(effects, RecJob::Abort { gen, temp, reason: AbortReason::EncoderFailed });
                return;
            }
            self.rec.recorder.lock().unwrap_or_else(|e| e.into_inner()).abort();
            if let Some(t) = temp {
                self.rec.in_flight_temps.remove(&t);
            }
            self.reset_recording_with(effects, false);
            self.track_error("record", "encoder_failed");
            effects.islands.push(IslandEvent::new(IslandKind::Problem, self.t("island.record.startError")));
            return;
        }
        let why = if failure.starts_with(REC_WINDOW_CLOSED) { StopReason::WindowClosed } else { StopReason::Stalled };
        self.finish_recording_with(effects, Some(why));
    }

    fn apply_rec_done_with(&mut self, effects: &mut DeferredRecordEffects, done: RecDone) {
        match done {
            RecDone::Prepared | RecDone::AdapterReset => {}
            RecDone::Started {
                gen,
                target,
                temp,
                layout_bounds,
                w,
                h,
                fps,
                rec_quality,
                rec_max_res,
                capture_cursor,
                mic_wanted,
                mic_supported,
                mic_access,
                actual_mic,
                warn,
                window_rect,
            } => {
                self.rec.cached_mic_supported = mic_supported;
                self.commit_recording_started_with(
                    effects,
                    gen,
                    target,
                    temp,
                    layout_bounds,
                    w,
                    h,
                    fps,
                    rec_quality,
                    rec_max_res,
                    capture_cursor,
                    mic_wanted,
                    mic_supported,
                    mic_access,
                    actual_mic,
                    warn,
                    window_rect,
                );
            }
            RecDone::StartCancelled { gen, temp } => {
                self.rec.in_flight_temps.remove(&temp);
                if self.rec.active_gen == gen {
                    let kind = self.rec.pending_start_cancel.take();
                    self.finish_start_cancelled_with(effects, kind);
                }
            }
            RecDone::StartFailed { gen, temp, error } => {
                self.rec.in_flight_temps.remove(&temp);
                if self.rec.active_gen == gen {
                    if let Some(kind) = self.rec.pending_start_cancel.take() {
                        self.finish_start_cancelled_with(effects, Some(kind));
                    } else {
                        self.handle_start_error_with(effects, &error);
                    }
                }
            }
            RecDone::Finalized {
                gen,
                temp,
                stop_result,
                keep_result,
                used_n,
                day,
                why,
            } => {
                self.commit_recording_finalized_with(effects, gen, temp, stop_result, keep_result, used_n, day, why, true);
            }
            RecDone::Aborted { gen, temp, reason } => {
                if let Some(t) = temp {
                    self.rec.in_flight_temps.remove(&t);
                }
                if self.rec.active_gen == gen {
                    if self.rec.phase == RecPhase::Finalizing {
                        self.rec.phase = RecPhase::Idle;
                        effects.emit_state = true;
                    }
                    match reason {
                        AbortReason::UserDiscard => {
                            self.track(crate::ports::TelemetryEvent::activity("record_discarded", Some("record")));
                            effects.islands.push(IslandEvent::new(IslandKind::Info, self.t("island.record.discarded")));
                        }
                        AbortReason::EncoderFailed => {
                            self.track_error("record", "encoder_failed");
                            effects.islands.push(IslandEvent::new(IslandKind::Problem, self.t("island.record.startError")));
                        }
                    }
                }
            }
            RecDone::Recovered {
                last_saved_path,
                keep,
                done,
                failed,
                max_n,
                day,
            } => {
                self.rec.recovering_leftovers = false;
                if max_n > 0 && self.cap.save_day == day {
                    self.cap.save_seq = self.cap.save_seq.max(max_n);
                }
                self.commit_recover_leftovers_with(
                    effects,
                    keep,
                    done,
                    failed,
                    last_saved_path.as_deref(),
                );
            }
        }
    }

    /// `poll_record_worker_effects`가 모은 알림을 발행한다.
    pub fn apply_record_effects(&self, effects: DeferredRecordEffects) {
        if effects.emit_state {
            self.emit_state();
        }
        if let Some(rect) = effects.record_frame {
            self.ports.notifier.record_frame(rect);
        }
        for ev in effects.islands {
            self.island(ev);
        }
    }

    /// 비동기 녹화 워커에서 완료된 결과 1건을 꺼내 서비스 상태와 알림에 반영한다.
    pub fn poll_record_worker(&mut self) -> bool {
        let Some(effects) = self.poll_record_worker_effects() else {
            return false;
        };
        self.apply_record_effects(effects);
        true
    }

    /// 어댑터가 주기적으로(250 ms) 부른다: 지연 캡처 카운트다운 · 복구 제안 · 녹화 섬 경과 · 녹화기 스스로 멈춤.
    pub fn tick(&mut self) {
        let now = self.clock_ms();
        self.tick_at(now);
    }

    /// 정기 틱을 수행하되 녹화 워커 완료 알림은 서비스 잠금 밖에서 발행할 수 있도록 돌려준다.
    pub fn tick_deferred(&mut self) -> Option<DeferredRecordEffects> {
        let now = self.clock_ms();
        self.tick_at_deferred(now)
    }

    pub fn tick_at(&mut self, now: u64) {
        if let Some(effects) = self.tick_at_deferred(now) {
            self.apply_record_effects(effects);
        }
    }

    pub fn tick_at_deferred(&mut self, now: u64) -> Option<DeferredRecordEffects> {
        let phase_before_poll = self.rec.phase;
        let mut effects = self.poll_record_worker_effects().unwrap_or_default();
        let started_in_this_tick = phase_before_poll == RecPhase::Starting && self.rec.phase == RecPhase::Recording;
        self.poll_store_recovery();
        self.tick_topmost();
        self.expire_recent(now);
        self.expire_discarded_capture();
        self.tick_annot_commit(now);
        self.tick_entry_watchdog(now);
        self.tick_delay(now);
        self.tick_scroll_capture(now);
        let permission_known = matches!(self.microphone, Some(MicStatus::Granted | MicStatus::Denied | MicStatus::NotDetermined));
        if let Some(pending) = self.rec.pending_mic.take_if(|p| permission_known || now >= p.deadline_ms) {
            self.rec.phase = RecPhase::Idle;
            self.start_encoder(pending.target, &pending.layout, &mut effects);
            if self.rec.phase == RecPhase::Idle {
                effects.emit_state = true;
            }
            return (!effects.is_empty()).then_some(effects);
        }
        if self.rec.leftovers_pending && self.rec.phase == RecPhase::Idle && self.mode == Mode::Idle {
            self.rec.leftovers_pending = false;
            let taken = std::mem::take(&mut self.rec.leftovers);
            self.rec.leftovers = self.filter_leftovers(taken);
            self.announce_leftovers();
        }
        if self.rec.phase != RecPhase::Recording {
            return (!effects.is_empty()).then_some(effects);
        }
        let (failure, window_rect, stats_now) = match self.rec.try_lock_recorder() {
            Some(mut rec) => {
                let failure = rec.take_failure();
                let window_rect = rec.take_window_rect();
                let stats_now = rec.stats();
                (failure, window_rect, Some(stats_now))
            }
            None => (None, None, None),
        };
        if let Some(st) = stats_now {
            self.rec.last_stats = st;
        }
        if let Some(f) = failure {
            log::warn!("recording stopped by itself: {f}");
            // 같은 틱에서 Started 직후 즉시 실패가 관측되면 앞선 시작('녹화 중') 안내와 창 추적 프레임을 폐기한다.
            if started_in_this_tick {
                effects.islands.clear();
                effects.record_frame = None;
            }
            self.handle_recording_failure_with(&mut effects, &f);
            return (!effects.is_empty()).then_some(effects);
        }
        if let Some(update) = window_rect {
            self.apply_tracked_window_rect(update, Some(&mut effects));
        }
        if now.saturating_sub(self.rec.last_status_ms) >= STATUS_EVERY_MS {
            self.rec.last_status_ms = now;
            // 다른 모드(F1·판서)가 섬을 쓰는 중이거나 안내가 보이는 중이면 덮지 않는다
            // 녹화 위에서 스크롤 캡처 중이면 그 섬([완료]·[취소])을 덮지 않는다
            if now >= self.rec.quiet_until
                && matches!(self.mode, Mode::Recording { .. })
                && self.cap.scroll.is_none()
                && self.rec.pending_start_effects.is_none()
            {
                effects.islands.push(self.record_island(now.saturating_sub(self.rec.started_ms)));
            }
        }
        (!effects.is_empty()).then_some(effects)
    }

    /// "저장 못 한 녹화가 있어요 [저장 시도] [지우기]"(05 §8 R).
    fn announce_leftovers(&mut self) {
        let n = self.rec.leftovers.len();
        if n == 0 {
            return;
        }
        let text = self.tp("island.record.unfinished", n as u64);
        let mut ev = IslandEvent::new(IslandKind::Info, text).button(&self.t("island.record.recoverSaveBtn"), "record.recoverSave", None);
        ev.chip = Some(IslandButton { label: self.t("island.record.recoverDeleteBtn"), action: "record.recoverDelete".into() });
        if self.rec.leftovers.iter().any(|l| !l.playable) {
            ev.detail = Some(self.t("island.record.maybeUnplayable"));
        }
        self.island(ev);
    }

    /// 복구 섬 [저장 시도](`keep` = true) · [지우기](false).
    pub fn recover_leftovers(&mut self, keep: bool) {
        if self.shutting_down || self.rec.recovering_leftovers {
            return;
        }
        let taken = std::mem::take(&mut self.rec.leftovers);
        self.rec.leftovers_pending = false;
        let list = self.filter_leftovers(taken);
        if list.is_empty() {
            return;
        }
        let folder = self.settings.str("output.folder").to_string();
        let date_dir = self.current_date_dir();

        if self.rec.async_mode {
            let mut items = Vec::with_capacity(list.len());
            for l in list {
                let spec = self.prepare_recording_stem_spec(None, &folder, date_dir.as_deref());
                items.push((l, spec));
            }
            self.rec.recovering_leftovers = true;
            self.enqueue_record_job(RecJob::RecoverLeftovers {
                items,
                keep,
                folder,
                date_dir,
            });
            return;
        }

        let (mut done, mut failed) = (0usize, 0usize);
        let mut last_saved_path: Option<String> = None;
        for l in &list {
            let path = PathBuf::from(&l.path);
            let r = if keep {
                let stem = self.recording_stem(None);
                self.rec
                    .recorder
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .keep_file_in(&path, &folder, date_dir.as_deref(), &stem)
                    .map(Some)
            } else {
                self.rec
                    .recorder
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .delete_file(&path)
                    .map(|()| None)
            };
            match r {
                Ok(saved) => {
                    done += 1;
                    if let Some(f) = saved {
                        last_saved_path = Some(f.path);
                    }
                }
                Err(e) => {
                    failed += 1;
                    log::warn!("leftover recording {}: {e}", if keep { "keep" } else { "delete" });
                }
            }
        }
        let mut effects = DeferredRecordEffects::default();
        self.commit_recover_leftovers_with(
            &mut effects,
            keep,
            done,
            failed,
            last_saved_path.as_deref(),
        );
        self.apply_record_effects(effects);
    }

    fn commit_recover_leftovers_with(
        &mut self,
        effects: &mut DeferredRecordEffects,
        keep: bool,
        done: usize,
        failed: usize,
        last_saved_path: Option<&str>,
    ) {
        if let Some(path) = last_saved_path {
            self.record_saved_island_path(path);
        }
        if done > 0 {
            self.track(
                crate::ports::TelemetryEvent::activity("record_recovered", Some("record"))
                    .prop("action", if keep { "save" } else { "delete" }),
            );
        }
        let ev = match (keep, failed) {
            (_, f) if f > 0 && done == 0 => IslandEvent::new(IslandKind::Problem, self.t(if keep { "island.record.moveError" } else { "island.record.deleteError" })),
            (true, f) => {
                let text = self.tp("island.record.recovered", done as u64);
                let mut ev = IslandEvent::new(IslandKind::Result, text).variant("result").button(&self.t("island.action.openFolder"), "folder.openSaved", None);
                if f > 0 {
                    ev.detail = Some(self.tp("island.record.movePartialFailed", f as u64));
                }
                ev
            }
            (false, _) => IslandEvent::new(IslandKind::Info, self.t("island.record.unfinishedDeleted")),
        };
        effects.islands.push(ev);
    }
}
