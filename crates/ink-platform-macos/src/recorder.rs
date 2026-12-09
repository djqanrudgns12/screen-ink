//! 맥 F3 녹화(M15, 05 §8·R-REC-1·2): ScreenCaptureKit `SCStream` 프레임 → AVAssetWriter(H.264, mp4).
//! Windows `recorder.rs`(Media Foundation 직접)와 같은 포트·같은 규칙:
//! - 대상: 모니터 전체 · 범위(모니터 캡처의 `sourceRect`) · 창 추적(`desktopIndependentWindow` — 창이 움직여도 따라감, 사용자 결정 #6)
//! - 1080p30 5 Mbps 등 비트레이트는 서비스가 정한 값(`recording::bitrate`, 사용자 결정), 키프레임 2초마다
//! - 우리 섬·빨간 꺾쇠·정지 패널(`F1`)은 창 공유 끔(`NSWindowSharingNone`)이라 영상에 안 찍힌다. 판서(`Alt+1`)·호환 확대(`zoom.shareCompat`, `Alt+2` + HUD) 오버레이는 `ReadOnly`로 함께 찍힌다
//!   (녹화 중 Alt+1·Alt+2는 녹화를 끊지 않는다 — 수업 판서·확대·커서를 WYSIWYG로 함께 남기려는 것)
//! - SCK는 화면이 바뀔 때만 완전한 프레임을 준다 → 완전한 프레임(`SCFrameStatus::Complete`)만 넣는다
//! - 마무리 = 스트림 정지 → 마지막 프레임을 끝 시각까지 늘림([`hold_last_frame_to_end`]) → 입력 끝 → `finishWriting`(moov).
//!   실패하면 임시 파일은 남긴다(다음 시작 때 복구 제안)
//! - 마이크(단계 6.5): macOS 15+ SCK `captureMicrophone` + `SCStreamOutputType::Microphone` → AVAssetWriter AAC 트랙(영상·소리 같은 시계).
//!   권한 없음·장치 없음·시작 실패 때는 소리 없이 영상만 녹화를 이어 간다. 마이크 장치 이름·ID는 로그에 남기지 않는다.
//! - 창 추적(단계 6.4): 대상 창 위치·크기 변화와 숨김(최소화·다른 Space)을 감시해 빨간 꺾쇠 갱신 사건을 낸다.

use crate::coords::Space;
use block2::RcBlock;
use ink_app::{MicAccess, RecStartOpts, RecStats, Recorder, SavedFile, REC_ENCODER_FAILED, REC_WINDOW_CLOSED};
use ink_domain::geometry::PhysRect;
use ink_domain::naming;
use ink_domain::recording::{self, Leftover, RecTarget};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, NSObject, ProtocolObject};
use objc2::{define_class, msg_send, AnyThread, DefinedClass};
use objc2_av_foundation::{
    AVAssetWriter, AVAssetWriterInput, AVAssetWriterStatus, AVFileTypeMPEG4, AVMediaTypeAudio, AVMediaTypeVideo, AVVideoAverageBitRateKey, AVVideoCodecKey,
    AVVideoCodecTypeH264, AVVideoCompressionPropertiesKey, AVVideoExpectedSourceFrameRateKey, AVVideoHeightKey, AVVideoMaxKeyFrameIntervalKey,
    AVVideoProfileLevelH264HighAutoLevel, AVVideoProfileLevelKey, AVVideoWidthKey,
};
use objc2_core_foundation::{CFArray, CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_media::{kCMTimeInvalid, CMClock, CMSampleBuffer, CMSampleTimingInfo, CMTime};
use objc2_foundation::{NSArray, NSCopying, NSDictionary, NSError, NSNumber, NSObjectProtocol, NSProcessInfo, NSString, NSURL};
use objc2_screen_capture_kit::{
    SCContentFilter, SCFrameStatus, SCStream, SCStreamConfiguration, SCStreamDelegate, SCStreamFrameInfoStatus, SCStreamOutput, SCStreamOutputType,
};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

/// 시작(스트림이 첫 프레임을 내기 시작함)·정지·마무리를 기다리는 시간.
const START_WAIT: Duration = Duration::from_secs(3);
const STOP_WAIT: Duration = Duration::from_secs(3);
const FINISH_WAIT: Duration = Duration::from_secs(15);
/// 창 추적 녹화 중 대상 창 위치 확인 주기(6.4).
const TRACK_INTERVAL: Duration = Duration::from_millis(50);
/// `kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange`('420v') — H.264 인코더가 바로 먹는 형식.
const PIXEL_420V: u32 = u32::from_be_bytes(*b"420v");
/// AAC 오디오 설정(48 kHz · 스테레오 · 128 kbps).
const FORMAT_AAC: u32 = u32::from_be_bytes(*b"aac ");
const AUDIO_SAMPLE_RATE: f64 = 48_000.0;
const AUDIO_CHANNELS: i64 = 2;
const AUDIO_BITRATE: i64 = 128_000;

#[link(name = "AVFoundation", kind = "framework")]
extern "C" {
    static AVCaptureDeviceTypeMicrophone: &'static NSString;
    static AVCaptureDeviceTypeExternal: &'static NSString;
}

#[link(name = "AVFAudio", kind = "framework")]
extern "C" {
    static AVFormatIDKey: &'static NSString;
    static AVSampleRateKey: &'static NSString;
    static AVNumberOfChannelsKey: &'static NSString;
    static AVEncoderBitRateKey: &'static NSString;
}

/// SCK 마이크 캡처 지원 OS 판정(macOS 15.0+).
pub fn os_supports_sck_mic(major: isize) -> bool {
    major >= 15
}

fn os_major_version() -> isize {
    NSProcessInfo::processInfo().operatingSystemVersion().majorVersion
}

/// `CMTime`을 나노초로 환산한다(유효하지 않거나 timescale <= 0이면 `None`).
pub fn pts_to_ns(value: i64, timescale: i32, valid: bool) -> Option<i64> {
    if !valid || timescale <= 0 {
        return None;
    }
    let ns = (value as i128).checked_mul(1_000_000_000)? / (timescale as i128);
    i64::try_from(ns).ok()
}

/// 영상·소리 표본 시각 맞춤(단조 증가·세션 시작 뒤 오디오 허용·일시 정지 오프셋 보정).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SyncTimeline {
    start_ns: Option<i64>,
    last_video_ns: Option<i64>,
    last_audio_ns: Option<i64>,
    paused_offset_ns: i64,
    pause_started_ns: Option<i64>,
}

impl SyncTimeline {
    /// 영상 프레임을 받아 `(보정 나노초, 세션 시작 여부)`를 돌려준다.
    pub fn accept_video(&mut self, raw_ns: i64) -> Option<(i64, bool)> {
        if self.pause_started_ns.is_some() {
            return None;
        }
        let adj = raw_ns.checked_sub(self.paused_offset_ns)?;
        match self.last_video_ns {
            None => {
                self.start_ns = Some(adj);
                self.last_video_ns = Some(adj);
                Some((adj, true))
            }
            Some(last) if adj > last => {
                self.last_video_ns = Some(adj);
                Some((adj, false))
            }
            Some(_) => None,
        }
    }

    /// 오디오 표본을 받아 보정 나노초를 돌려준다(첫 영상 프레임 전·역행 표본은 드롭).
    pub fn accept_audio(&mut self, raw_ns: i64) -> Option<i64> {
        if self.pause_started_ns.is_some() {
            return None;
        }
        let start = self.start_ns?;
        let adj = raw_ns.checked_sub(self.paused_offset_ns)?;
        if adj < start {
            return None;
        }
        if self.last_audio_ns.is_some_and(|last| adj < last) {
            return None;
        }
        self.last_audio_ns = Some(adj);
        Some(adj)
    }

    /// 일시 정지 시작 시각 기록.
    pub fn pause(&mut self, at_ns: i64) {
        if self.pause_started_ns.is_none() {
            self.pause_started_ns = Some(at_ns);
        }
    }

    /// 재개 시각을 받아 일시 정지 길이를 누적한다.
    pub fn resume(&mut self, at_ns: i64) {
        if let Some(p0) = self.pause_started_ns.take() {
            self.paused_offset_ns = self.paused_offset_ns.saturating_add(at_ns.saturating_sub(p0));
        }
    }

    pub fn paused_offset_at(&self, at_ns: i64) -> i64 {
        let open = self.pause_started_ns.map_or(0, |p0| at_ns.saturating_sub(p0));
        self.paused_offset_ns.saturating_add(open)
    }

    pub fn adjusted_at(&self, at_ns: i64) -> Option<i64> {
        at_ns.checked_sub(self.paused_offset_at(at_ns))
    }

    pub fn active_elapsed_ms(&self, at_ns: i64) -> Option<u64> {
        let start = self.start_ns?;
        let end = self.adjusted_at(at_ns)?;
        Some((end.saturating_sub(start).max(0) / 1_000_000) as u64)
    }
}

/// 일시정지 오프셋만큼 표본 `presentationTimeStamp`를 뒤로 미뤄 영상/오디오의 빈 갭을 없앤다(`CAP-11`).
unsafe fn retime_sample(buf: &CMSampleBuffer, pts_ns: i64) -> Option<CFRetained<CMSampleBuffer>> {
    const NS: i32 = 1_000_000_000;
    // SAFETY: 살아 있는 표본의 길이 읽기.
    let duration = unsafe { buf.duration() };
    let timing = CMSampleTimingInfo {
        duration,
        presentationTimeStamp: CMTime::new(pts_ns, NS),
        decodeTimeStamp: kCMTimeInvalid,
    };
    let mut out: *mut CMSampleBuffer = std::ptr::null_mut();
    // SAFETY: 유효한 입력 표본으로 새 타이밍 사본 생성.
    let status = unsafe { CMSampleBuffer::create_copy_with_new_timing(None, buf, 1, &timing, NonNull::from(&mut out)) };
    match (status, NonNull::new(out)) {
        (0, Some(ptr)) => Some(unsafe { CFRetained::from_raw(ptr) }),
        _ => None,
    }
}

/// SCK·AV 객체를 스레드 사이로 넘기는 껍데기. 작성기는 SCK 표본 큐(직렬) 하나와, 스트림을 멈춘 뒤 마무리하는 스레드만 쓴다.
struct Hold<T>(T);
// SAFETY: 위 규칙 — 같은 객체를 두 스레드가 동시에 만지지 않는다(정지 완료를 기다린 뒤 마무리).
unsafe impl<T> Send for Hold<T> {}
unsafe impl<T> Sync for Hold<T> {}

#[derive(Clone, Default)]
struct RecorderExcludeState {
    timers: Vec<u32>,
    popover: Option<u32>,
    clipboard: Option<u32>,
}

/// 녹화(`excludingWindows`)에서 제외할 타이머·팝오버·보관함 창 `CGWindowID` 상태.
static RECORDER_EXCLUDES: Mutex<RecorderExcludeState> = Mutex::new(RecorderExcludeState {
    timers: Vec::new(),
    popover: None,
    clipboard: None,
});

impl RecorderExcludeState {
    fn ids(&self) -> Vec<u32> {
        let mut ids = self.timers.clone();
        ids.extend(self.popover);
        ids.extend(self.clipboard);
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    fn require_clipboard_window(&self, mut resolved: impl Iterator<Item = u32>) -> Result<(), String> {
        // 화면에 숨겨 둔 보관함도 녹화 도중 열릴 수 있다.
        if self.clipboard.is_some_and(|id| !resolved.any(|wid| wid == id)) {
            return Err("clipboard vault window unavailable for recording exclusion".into());
        }
        Ok(())
    }
}

fn current_recorder_excludes() -> (RecorderExcludeState, u64) {
    let state = RECORDER_EXCLUDES.lock().unwrap_or_else(|e| e.into_inner());
    (state.clone(), TIMER_FILTER_GEN.load(Ordering::Acquire))
}

fn apply_recorder_exclude_change(excludes: RecorderExcludeState, target_gen: u64) {
    let active = ACTIVE_REC
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .as_ref()
        .map(|(disp, s)| (*disp, Hold(s.0.clone())));
    let Some((display_id, stream)) = active else {
        return;
    };
    spawn_live_filter_sync(display_id, stream, excludes, target_gen);
}
/// 타이머 녹화 제외 필터 갱신 단조 증가 세대 번호(`NEON-02`: 스레드 완료 역전으로 구 필터가 최신 필터를 덮어쓰는 레이스 차단).
static TIMER_FILTER_GEN: AtomicU64 = AtomicU64::new(0);
/// `updateContentFilter` 최종 적용 직렬화 잠금(세대 검사와 스트림 필터 교체를 원자적으로 묶는다).
static TIMER_FILTER_APPLY: Mutex<()> = Mutex::new(());
/// 현재 모니터/범위 녹화 중인 `(CGDirectDisplayID, SCStream)` — 타이머 제외 변경 시 live 필터 갱신용.
static ACTIVE_REC: Mutex<Option<(u32, Hold<Retained<SCStream>>)>> = Mutex::new(None);

fn is_latest_filter_gen(target_gen: u64, latest_gen: u64) -> bool {
    target_gen == latest_gen
}

/// 모니터/범위 녹화용 `SCContentFilter`를 단일 정책으로 생성한다(초기 시작 `filter_for`와 실시간 갱신 공용).
/// - 우리 보조 창(`ink-island`·`ink-rec-frame`·`F1` 등)은 `NSWindowSharingNone`으로 제외되고,
///   `zoom.shareCompat == true`일 때 `PANEL`·`ink-zoom-hud`(`ReadOnly`)와 수업 판서(`Alt+1`)는 WYSIWYG로 함께 녹화된다.
/// - 보관함과 제외가 켜진 타이머·팝오버는 `excludingWindows`에 지정한다.
fn build_display_recording_filter(display_id: u32, excludes: &RecorderExcludeState) -> Result<Retained<SCContentFilter>, String> {
    let display = crate::capture::shareable_display(display_id)?;
    let excluded_wins = crate::capture::windows_for_ids(&excludes.ids()).unwrap_or_else(|e| {
        log::debug!("recording exclude windows lookup failed: {e}");
        Vec::new()
    });
    // SAFETY: SCK가 반환한 SCWindow의 읽기 전용 식별자.
    excludes.require_clipboard_window(excluded_wins.iter().map(|win| unsafe { win.windowID() }))?;
    // SAFETY: 필터는 만든 뒤 SCK에 넘기기만 한다.
    let filter = unsafe {
        let arr: Retained<NSArray<objc2_screen_capture_kit::SCWindow>> = if excluded_wins.is_empty() {
            NSArray::new()
        } else {
            NSArray::from_retained_slice(&excluded_wins)
        };
        SCContentFilter::initWithDisplay_excludingWindows(SCContentFilter::alloc(), &display, &arr)
    };
    Ok(filter)
}

fn spawn_live_filter_sync(display_id: u32, stream: Hold<Retained<SCStream>>, excludes: RecorderExcludeState, target_gen: u64) {
    let _ = std::thread::Builder::new().name("shookshok-rec-filter".into()).spawn(move || {
        let holder = stream;
        if !is_latest_filter_gen(target_gen, TIMER_FILTER_GEN.load(Ordering::Acquire)) {
            return;
        }
        let Ok(filter) = build_display_recording_filter(display_id, &excludes) else { return };
        let _apply = TIMER_FILTER_APPLY.lock().unwrap_or_else(|e| e.into_inner());
        if !is_latest_filter_gen(target_gen, TIMER_FILTER_GEN.load(Ordering::Acquire)) {
            return;
        }
        let still_same_stream = ACTIVE_REC
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .is_some_and(|(d, s)| *d == display_id && std::ptr::eq(&*s.0, &*holder.0));
        if !still_same_stream {
            return;
        }
        log::info!("recording filter updated live (excluded windows {})", excludes.ids().len());
        // SAFETY: 직렬화 잠금 및 세대·스트림 일치 확인 아래 최신 필터만 반영한다.
        unsafe {
            holder.0.updateContentFilter_completionHandler(&filter, None);
        }
    });
}

fn update_recorder_excludes(update: impl FnOnce(&mut RecorderExcludeState)) {
    let (excludes, generation) = {
        let mut state = RECORDER_EXCLUDES.lock().unwrap_or_else(|e| e.into_inner());
        let previous = state.ids();
        update(&mut state);
        let ids = state.ids();
        if ids == previous {
            return;
        }
        crate::capture::set_recorder_exclude_ids(ids);
        (state.clone(), TIMER_FILTER_GEN.fetch_add(1, Ordering::SeqCst) + 1)
    };
    apply_recorder_exclude_change(excludes, generation);
}

/// 타이머·팝오버 설정이 바뀌어도 보관함 위젯은 화면·범위 녹화 제외 목록에 유지한다.
pub fn set_clipboard_recorder_exclude_window(id: u32) {
    update_recorder_excludes(|state| state.clipboard = Some(id));
}

pub fn set_timer_recorder_exclude_windows(ids: Vec<u32>) {
    update_recorder_excludes(|state| state.timers = ids);
}

pub fn set_popover_recorder_exclude_window(id: Option<u32>) {
    update_recorder_excludes(|state| state.popover = id);
}

/// 작성기 오류를 "도메인 코드 <- 하위 도메인 하위 코드 (실패 이유)"로 적는다(-11800만으로는 원인을 가릴 수 없다).
fn error_detail(e: &NSError) -> String {
    let mut out = format!("{} {}", e.domain(), e.code());
    let info = e.userInfo();
    if let Some(u) = info.objectForKey(&NSString::from_str("NSUnderlyingError")) {
        if let Ok(u) = u.downcast::<NSError>() {
            out.push_str(&format!(" <- {} {}", u.domain(), u.code()));
        }
    }
    if let Some(r) = e.localizedFailureReason() {
        out.push_str(&format!(" ({r})"));
    }
    out
}

fn classify_writer_failure(frames_written: u64, err: &str) -> String {
    if frames_written == 0 {
        format!("{REC_ENCODER_FAILED}: {err}")
    } else {
        format!("writer failed after {frames_written} frames: {err}")
    }
}

/// 표본 처리기와 녹화기가 나눠 쓰는 상태.
struct Sink {
    writer: Hold<Retained<AVAssetWriter>>,
    input: Hold<Retained<AVAssetWriterInput>>,
    audio_input: Option<Hold<Retained<AVAssetWriterInput>>>,
    sync: Mutex<SyncTimeline>,
    started: AtomicBool,
    frames: AtomicU64,
    audio_samples: AtomicU64,
    bytes: AtomicU64,
    temp_path: PathBuf,
    last_bytes_poll: Mutex<Option<Instant>>,
    t0: Mutex<Option<Instant>>,
    /// 스트림이 스스로 멈춘 까닭(창 닫힘 등)
    failure: Mutex<Option<String>>,
    window_target: bool,
    /// 마지막으로 넣은 화면 프레임 — 화면이 멈추면 SCK가 프레임을 보내지 않으므로 마무리 때 끝 시각까지 늘린다
    last_frame: Mutex<Option<Hold<CFRetained<CMSampleBuffer>>>>,
    /// 한 프레임 길이(나노초)
    frame_ns: i64,
    /// `halt()` 진입 후 잔여 표본 콜백 차단 및 `writer`/`input` 직렬화.
    stopped: AtomicBool,
    writer_lock: Mutex<()>,
}

impl Sink {
    fn recorded_media_samples(&self) -> u64 {
        self.frames.load(Ordering::Acquire).saturating_add(self.audio_samples.load(Ordering::Acquire))
    }

    fn poll_bytes(&self, force: bool) {
        let should_poll = {
            let mut last = self.last_bytes_poll.lock().unwrap_or_else(|e| e.into_inner());
            let now = Instant::now();
            if force || last.map_or(true, |t| now.duration_since(t) >= Duration::from_secs(1)) {
                *last = Some(now);
                true
            } else {
                false
            }
        };
        if should_poll {
            if let Ok(m) = std::fs::metadata(&self.temp_path) {
                self.bytes.store(m.len(), Ordering::Relaxed);
            }
        }
    }

    /// 완전한 화면 프레임 하나를 작성기에 넣는다(표본 큐에서).
    fn on_frame(&self, buf: &CMSampleBuffer) {
        if self.stopped.load(Ordering::Acquire) {
            return;
        }
        let _wl = self.writer_lock.lock().unwrap_or_else(|e| e.into_inner());
        if self.stopped.load(Ordering::Acquire) {
            return;
        }
        // SAFETY: SCK가 넘긴 살아 있는 표본. 읽기 전용 함수들.
        unsafe {
            if !buf.is_valid() || !frame_complete(buf) {
                return;
            }
            let pts = buf.presentation_time_stamp();
            let Some(raw_ns) = pts_to_ns(pts.value, pts.timescale, (pts.flags.0 & 1) != 0) else {
                return;
            };
            let (adj_ns, start_session) = {
                let mut tl = self.sync.lock().unwrap_or_else(|e| e.into_inner());
                let Some(pair) = tl.accept_video(raw_ns) else {
                    return;
                };
                pair
            };
            let retimed = if adj_ns != raw_ns { retime_sample(buf, adj_ns) } else { None };
            let sample: &CMSampleBuffer = retimed.as_deref().unwrap_or(buf);
            let writer = &self.writer.0;
            if start_session {
                if !writer.startWriting() {
                    let err_code = writer.error().map(|e| e.code()).unwrap_or(0);
                    self.fail(classify_writer_failure(0, &format!("writer start failed: {err_code}")));
                    return;
                }
                let start_pt = if adj_ns != raw_ns { CMTime::new(adj_ns, 1_000_000_000) } else { pts };
                writer.startSessionAtSourceTime(start_pt);
                self.started.store(true, Ordering::SeqCst);
                *self.t0.lock().unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
            }
            let status = writer.status();
            if status != AVAssetWriterStatus::Writing {
                if status == AVAssetWriterStatus::Failed {
                    let err_code = writer.error().map(|e| e.code()).unwrap_or(0);
                    let written = self.recorded_media_samples();
                    self.fail(classify_writer_failure(written, &format!("writer status failed: {err_code}")));
                }
                return;
            }
            let input = &self.input.0;
            if input.isReadyForMoreMediaData() {
                if input.appendSampleBuffer(sample) {
                    self.frames.fetch_add(1, Ordering::Release);
                    // 화면 하나(IOSurface)만 붙잡는다 — 큐 깊이 6이라 SCK가 모자라지 않는다
                    *self.last_frame.lock().unwrap_or_else(|e| e.into_inner()) = Some(Hold(CFRetained::retain(NonNull::from(sample))));
                    self.poll_bytes(false);
                } else if writer.status() == AVAssetWriterStatus::Failed {
                    let err_code = writer.error().map(|e| e.code()).unwrap_or(0);
                    let written = self.recorded_media_samples();
                    self.fail(classify_writer_failure(written, &format!("append video failed: {err_code}")));
                }
            }
        }
    }

    /// 마이크 표본 하나를 작성기에 넣는다(표본 큐에서).
    fn on_audio(&self, buf: &CMSampleBuffer) {
        let Some(audio_input) = &self.audio_input else {
            return;
        };
        if self.stopped.load(Ordering::Acquire) {
            return;
        }
        let _wl = self.writer_lock.lock().unwrap_or_else(|e| e.into_inner());
        if self.stopped.load(Ordering::Acquire) {
            return;
        }
        // SAFETY: SCK가 넘긴 살아 있는 표본.
        unsafe {
            if !buf.is_valid() || !buf.data_is_ready() || !self.started.load(Ordering::SeqCst) {
                return;
            }
            let pts = buf.presentation_time_stamp();
            let Some(raw_ns) = pts_to_ns(pts.value, pts.timescale, (pts.flags.0 & 1) != 0) else {
                return;
            };
            let Some(adj_ns) = ({
                let mut tl = self.sync.lock().unwrap_or_else(|e| e.into_inner());
                tl.accept_audio(raw_ns)
            }) else {
                return;
            };
            let retimed = if adj_ns != raw_ns { retime_sample(buf, adj_ns) } else { None };
            let sample: &CMSampleBuffer = retimed.as_deref().unwrap_or(buf);
            let writer = &self.writer.0;
            if writer.status() != AVAssetWriterStatus::Writing {
                if writer.status() == AVAssetWriterStatus::Failed {
                    let err_code = writer.error().map(|e| e.code()).unwrap_or(0);
                    let written = self.recorded_media_samples();
                    self.fail(classify_writer_failure(written, &format!("writer audio status failed: {err_code}")));
                }
                return;
            }
            let input = &audio_input.0;
            if input.isReadyForMoreMediaData() {
                if input.appendSampleBuffer(sample) {
                    self.audio_samples.fetch_add(1, Ordering::Release);
                    self.poll_bytes(false);
                } else if writer.status() == AVAssetWriterStatus::Failed {
                    let err_code = writer.error().map(|e| e.code()).unwrap_or(0);
                    let written = self.recorded_media_samples();
                    self.fail(classify_writer_failure(written, &format!("append audio failed: {err_code}")));
                }
            }
        }
    }

    fn fail(&self, why: String) {
        log::warn!("recorder: {why}");
        let mut f = self.failure.lock().unwrap_or_else(|e| e.into_inner());
        if f.is_none() {
            // 첫 실패만 작성기 오류 전체(하위 오류 코드 포함)를 남긴다: -11800만으로는 원인을 가릴 수 없다.
            // SAFETY: 읽기 전용 상태 조회.
            if let Some(e) = unsafe { self.writer.0.error() } {
                log::warn!("recorder: writer error detail: {}", error_detail(&e));
            }
            *f = Some(why);
        }
    }
}

/// 화면이 바뀌지 않으면 SCK가 새 프레임을 보내지 않아 영상 트랙이 마지막 프레임 시각에서 끝난다
/// (2026-11-28 실기: 정지 화면 10분 녹화 → 프레임 15개, 영상 122초·소리 609초). 마무리 직전에 마지막 프레임을
/// 끝 시각 한 프레임 앞에 한 번 더 넣고 세션을 끝 시각에 닫아 영상 길이 = 녹화 길이로 맞춘다.
/// 끝 시각 = 지금 호스트 시계(SCK 표본 시각의 기준 시계) — 정지가 끝난 뒤라 모든 표본보다 늦다.
///
/// # Safety
/// 스트림 정지가 끝나 표본 처리기가 더 불리지 않을 때만 부른다(작성기를 이 스레드 혼자 만진다).
unsafe fn hold_last_frame_to_end(sink: &Sink) {
    const NS: i32 = 1_000_000_000;
    let last = sink.last_frame.lock().unwrap_or_else(|e| e.into_inner()).take();
    // SAFETY: 위 약속 — 작성기·입력은 이 스레드만 쓴다. 호스트 시계 읽기는 부작용이 없다.
    unsafe {
        let writer = &sink.writer.0;
        if writer.status() != AVAssetWriterStatus::Writing {
            return;
        }
        let raw_end = CMClock::host_time_clock().time();
        let Some(raw_end_ns) = pts_to_ns(raw_end.value, raw_end.timescale, (raw_end.flags.0 & 1) != 0) else {
            return;
        };
        let end_ns = sink.sync.lock().unwrap_or_else(|e| e.into_inner()).adjusted_at(raw_end_ns).unwrap_or(raw_end_ns);
        let end = CMTime::new(end_ns, NS);
        if let Some(Hold(last)) = last {
            let lp = last.presentation_time_stamp();
            let dup_ns = end_ns - sink.frame_ns;
            if pts_to_ns(lp.value, lp.timescale, (lp.flags.0 & 1) != 0).is_some_and(|last_ns| dup_ns > last_ns) {
                let timing = CMSampleTimingInfo { duration: CMTime::new(sink.frame_ns, NS), presentationTimeStamp: CMTime::new(dup_ns, NS), decodeTimeStamp: kCMTimeInvalid };
                let mut out: *mut CMSampleBuffer = std::ptr::null_mut();
                let status = CMSampleBuffer::create_copy_with_new_timing(None, &last, 1, &timing, NonNull::from(&mut out));
                if let (0, Some(copy)) = (status, NonNull::new(out)) {
                    let copy = CFRetained::from_raw(copy);
                    let input = &sink.input.0;
                    let t = Instant::now();
                    while !input.isReadyForMoreMediaData() && t.elapsed() < Duration::from_millis(500) {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    let held = input.isReadyForMoreMediaData() && input.appendSampleBuffer(&copy);
                    log::debug!("recorder: last frame held to end ({:.1} s after it): {held}", (dup_ns - pts_to_ns(lp.value, lp.timescale, true).unwrap_or(dup_ns)) as f64 / 1e9);
                }
            }
        }
        writer.endSessionAtSourceTime(end);
    }
}

/// 표본 첨부 사전의 `SCStreamFrameInfoStatus`가 완전한 프레임인지.
pub(crate) unsafe fn frame_complete(buf: &CMSampleBuffer) -> bool {
    // SAFETY: 살아 있는 표본. CFArray ↔ NSArray 무료 다리, 원소는 SCK가 만든 사전(NSString → NSNumber).
    unsafe {
        let Some(arr) = buf.sample_attachments_array(false) else { return false };
        let arr: &NSArray<NSDictionary<NSString, AnyObject>> = &*(&*arr as *const CFArray as *const NSArray<NSDictionary<NSString, AnyObject>>);
        let Some(d) = arr.iter().next() else { return false };
        d.objectForKey(SCStreamFrameInfoStatus).and_then(|v| v.downcast::<NSNumber>().ok()).is_some_and(|n| n.integerValue() == SCFrameStatus::Complete.0)
    }
}

define_class!(
    // SAFETY: NSObject는 하위 클래스 요구가 없고, 이 클래스는 Drop을 구현하지 않는다.
    #[unsafe(super(NSObject))]
    #[name = "ShookshokRecOutput"]
    #[ivars = Arc<Sink>]
    struct RecOutput;

    unsafe impl NSObjectProtocol for RecOutput {}

    unsafe impl SCStreamOutput for RecOutput {
        #[unsafe(method(stream:didOutputSampleBuffer:ofType:))]
        fn stream_did_output(&self, _stream: &SCStream, buf: &CMSampleBuffer, kind: SCStreamOutputType) {
            match kind {
                SCStreamOutputType::Screen => self.ivars().on_frame(buf),
                SCStreamOutputType::Microphone => self.ivars().on_audio(buf),
                _ => {}
            }
        }
    }

    unsafe impl SCStreamDelegate for RecOutput {
        #[unsafe(method(stream:didStopWithError:))]
        fn stream_did_stop(&self, _stream: &SCStream, error: &NSError) {
            let sink = self.ivars();
            // 창 추적 중 창이 닫히면 SCK가 스트림을 멈춘다 → 서비스는 "창이 닫혀 녹화를 멈췄어요"로 저장한다
            let why = if sink.window_target { REC_WINDOW_CLOSED.to_string() } else { format!("capture stopped: {}", error.code()) };
            sink.fail(why);
        }
    }
);

impl RecOutput {
    fn new(sink: Arc<Sink>) -> Retained<Self> {
        let this = Self::alloc().set_ivars(sink);
        // SAFETY: NSObject init.
        unsafe { msg_send![super(this), init] }
    }
}

struct Live {
    stream: Hold<Retained<SCStream>>,
    /// 표본·중지 알림을 받는 객체 — 스트림은 약하게 잡으므로 녹화가 끝날 때까지 쥐고 있는다
    _output: Hold<Retained<RecOutput>>,
    sink: Arc<Sink>,
    temp: PathBuf,
    width: u32,
    height: u32,
    mic_active: bool,
    pending_rect: Arc<Mutex<Option<Option<PhysRect>>>>,
    track_stop: Arc<AtomicBool>,
    track_thread: Option<JoinHandle<()>>,
}

/// `Recorder` 구현(맥). `temp_dir` = `$TMPDIR/Shookshok`, `default_folder` = 저장 폴더가 비었을 때(사진/Shookshok).
pub struct MacRecorder {
    temp_dir: PathBuf,
    default_folder: PathBuf,
    live: Option<Live>,
    on_window_rect: Option<Arc<dyn Fn(Option<PhysRect>) + Send + Sync>>,
}

impl MacRecorder {
    pub fn new(temp_dir: PathBuf, default_folder: PathBuf) -> Self {
        MacRecorder { temp_dir, default_folder, live: None, on_window_rect: None }
    }

    /// 창 추적 녹화 중 대상 창의 위치·크기·숨김 변화를 즉시 알릴 콜백을 붙인다.
    pub fn with_window_rect_callback(mut self, cb: impl Fn(Option<PhysRect>) + Send + Sync + 'static) -> Self {
        self.on_window_rect = Some(Arc::new(cb));
        self
    }
}

/// `Ink::lock()` 없이 백그라운드에서 직접 호출 가능한 마이크 입력 장치 열거(macOS 15+ SCK 지원 시).
pub fn list_input_devices() -> Vec<(String, String)> {
    if os_supports_sck_mic(os_major_version()) {
        list_audio_inputs()
    } else {
        Vec::new()
    }
}

/// 마이크 입력 장치 목록 `(uniqueID, localizedName)`(로그·기록에 남기지 않는다).
fn list_audio_inputs() -> Vec<(String, String)> {
    let Some(cls) = AnyClass::get(c"AVCaptureDeviceDiscoverySession") else {
        return Vec::new();
    };
    let Some(media) = (unsafe { AVMediaTypeAudio }) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    // SAFETY: AVFoundation 정적 장치 유형 + AVCaptureDeviceDiscoverySession 공개 클래스 메서드.
    unsafe {
        let types: Retained<NSArray<NSString>> = NSArray::from_slice(&[AVCaptureDeviceTypeMicrophone, AVCaptureDeviceTypeExternal]);
        let session: Option<Retained<AnyObject>> = msg_send![
            cls,
            discoverySessionWithDeviceTypes: &*types,
            mediaType: media,
            position: 0isize
        ];
        let Some(session) = session else {
            return Vec::new();
        };
        let devices: Option<Retained<NSArray<AnyObject>>> = msg_send![&*session, devices];
        let Some(devices) = devices else {
            return Vec::new();
        };
        for dev in devices.iter() {
            let uid: Option<Retained<NSString>> = msg_send![&*dev, uniqueID];
            let name: Option<Retained<NSString>> = msg_send![&*dev, localizedName];
            let (Some(uid), Some(name)) = (uid, name) else { continue };
            let id = uid.to_string();
            let label = name.to_string();
            if !id.is_empty() && !label.is_empty() && seen.insert(id.clone()) {
                out.push((id, label));
            }
        }
    }
    out
}

/// 현재 macOS 버전이 SCK 마이크 캡처를 지원하는지 반환한다.
pub fn mic_supported() -> bool {
    os_supports_sck_mic(os_major_version())
}

/// 전역 잠금 밖에서 마이크 입력 장치 목록을 직접 조회한다.
pub fn audio_inputs() -> Vec<(String, String)> {
    if mic_supported() {
        list_audio_inputs()
    } else {
        Vec::new()
    }
}

/// 요청한 마이크 설정을 실제 캡처 설정으로 확인한다.
/// 반환: `None` = 사용 안 함/장치 없음, `Some(None)` = 시스템 기본 마이크, `Some(Some(id))` = 지정 마이크.
fn resolve_mic_device(requested: Option<&str>) -> Option<Option<String>> {
    let req = requested?;
    // 기본 마이크: 장치를 미리 찾지 않고 SCK에 맡긴다(`microphoneCaptureDeviceID` = nil이면 시스템 기본 입력).
    // 기본 입력이 정말 없으면 스트림 시작이 실패하고, 부르는 쪽이 영상만으로 다시 시작한다.
    if req.is_empty() {
        return Some(None);
    }
    let found = AnyClass::get(c"AVCaptureDevice").zip(unsafe { AVMediaTypeAudio }).and_then(|(cls, _)| {
        let ns_id = NSString::from_str(req);
        // SAFETY: `deviceWithUniqueID:`는 연결된 장치가 없으면 nil.
        let dev: Option<Retained<AnyObject>> = unsafe { msg_send![cls, deviceWithUniqueID: &*ns_id] };
        dev
    });
    // 고른 마이크가 빠져 있으면 녹음을 포기하지 않고 기본 마이크로
    Some(found.map(|_| req.to_string()))
}

/// 완료 처리기 하나를 기다린다(오류 코드 또는 성공).
fn wait_done(f: impl FnOnce(&block2::DynBlock<dyn Fn(*mut NSError)>), wait: Duration) -> Result<(), String> {
    let (tx, rx) = mpsc::channel::<Result<(), String>>();
    let block = RcBlock::new(move |err: *mut NSError| {
        // SAFETY: SCK가 넘긴 오류 포인터는 이 호출 동안 유효하다.
        let r = match unsafe { err.as_ref() } {
            Some(e) => Err(format!("{}", e.code())),
            None => Ok(()),
        };
        let _ = tx.send(r);
    });
    f(&block);
    rx.recv_timeout(wait).map_err(|_| "timed out".to_string())?
}

/// 녹화 대상 → SCK 필터와 (sourceRect 포인트, 영상 크기).
fn filter_for(target: &RecTarget, space: &Space) -> Result<(Retained<SCContentFilter>, Option<CGRect>, u32, u32), String> {
    let even = |v: i32| (v.max(2) as u32) & !1;
    match *target {
        RecTarget::Monitor { monitor_id, rect } | RecTarget::Region { monitor_id, rect } => {
            let s = space.screens.iter().find(|s| s.id == monitor_id).ok_or("monitor gone")?;
            let (excludes, _) = current_recorder_excludes();
            let filter = build_display_recording_filter(s.display, &excludes)?;
            let source = matches!(target, RecTarget::Region { .. }).then(|| {
                let p = space.rect_to_points(rect);
                CGRect::new(CGPoint::new(p.x - s.pt.x, p.y - s.pt.y), CGSize::new(p.w, p.h))
            });
            Ok((filter, source, even(rect.w), even(rect.h)))
        }
        RecTarget::Window { handle, rect } => {
            let w = crate::window_shot::find(handle as u32)?;
            // SAFETY: 위와 같음 + SCWindow 실제 비클립 크기 읽기(CAP-13).
            let raw_f = unsafe { w.frame() };
            let rf = crate::coords::RectF::new(raw_f.origin.x, raw_f.origin.y, raw_f.size.width, raw_f.size.height);
            let (fw, fh) = if rf.w > 0.0 && rf.h > 0.0 {
                let scale = space.scale_for_rect(rf);
                (even((rf.w * scale).round() as i32), even((rf.h * scale).round() as i32))
            } else {
                (even(rect.w), even(rect.h))
            };
            let filter = unsafe { SCContentFilter::initWithDesktopIndependentWindow(SCContentFilter::alloc(), &w) };
            Ok((filter, None, fw, fh))
        }
    }
}

struct WriterPair {
    writer: Retained<AVAssetWriter>,
    video: Retained<AVAssetWriterInput>,
    audio: Option<Retained<AVAssetWriterInput>>,
}

/// H.264(+선택적 AAC 오디오) mp4 작성기와 입력들.
fn writer_for(path: &Path, w: u32, h: u32, fps: u32, bitrate: u32, with_audio: bool) -> Result<WriterPair, String> {
    let num = |v: i64| NSNumber::numberWithLongLong(v);
    let fnum = |v: f64| NSNumber::numberWithDouble(v);
    // SAFETY: AV 상수는 프레임워크가 쥔 정적 문자열. 사전·작성기는 여기서 만들어 돌려준다.
    unsafe {
        let key = |k: Option<&'static NSString>| k.ok_or("AVFoundation constant missing");
        let compression = NSDictionary::<NSString, AnyObject>::from_retained_objects(
            &[key(AVVideoAverageBitRateKey)?, key(AVVideoExpectedSourceFrameRateKey)?, key(AVVideoMaxKeyFrameIntervalKey)?, key(AVVideoProfileLevelKey)?],
            &[
                Retained::into_super(Retained::into_super(Retained::into_super(num(bitrate as i64)))),
                Retained::into_super(Retained::into_super(Retained::into_super(num(fps as i64)))),
                Retained::into_super(Retained::into_super(Retained::into_super(num(fps as i64 * 2)))),
                Retained::into_super(Retained::into_super(key(AVVideoProfileLevelH264HighAutoLevel)?.copy())),
            ],
        );
        let settings = NSDictionary::<NSString, AnyObject>::from_retained_objects(
            &[key(AVVideoCodecKey)?, key(AVVideoWidthKey)?, key(AVVideoHeightKey)?, key(AVVideoCompressionPropertiesKey)?],
            &[
                Retained::into_super(Retained::into_super(key(AVVideoCodecTypeH264)?.copy())),
                Retained::into_super(Retained::into_super(Retained::into_super(num(w as i64)))),
                Retained::into_super(Retained::into_super(Retained::into_super(num(h as i64)))),
                Retained::into_super(Retained::into_super(compression)),
            ],
        );
        let input = AVAssetWriterInput::initWithMediaType_outputSettings(AVAssetWriterInput::alloc(), key(AVMediaTypeVideo)?, Some(&settings));
        input.setExpectsMediaDataInRealTime(true);
        let url = NSURL::fileURLWithPath_isDirectory(&NSString::from_str(&path.to_string_lossy()), false);
        let writer = AVAssetWriter::initWithURL_fileType_error(AVAssetWriter::alloc(), &url, key(AVFileTypeMPEG4)?).map_err(|e| format!("writer: {}", e.code()))?;
        // 강제 종료로 finishWriting 전에 끊겨도 1초마다 조각(moof)이 디스크에 기록돼 다음 실행에 복구할 수 있다.
        writer.setMovieFragmentInterval(CMTime::new(1, 1));
        if !writer.canAddInput(&input) {
            return Err("writer refused the video input".into());
        }
        writer.addInput(&input);
        let audio_input = if with_audio {
            let audio_settings = NSDictionary::<NSString, AnyObject>::from_retained_objects(
                &[AVFormatIDKey, AVSampleRateKey, AVNumberOfChannelsKey, AVEncoderBitRateKey],
                &[
                    Retained::into_super(Retained::into_super(Retained::into_super(num(FORMAT_AAC as i64)))),
                    Retained::into_super(Retained::into_super(Retained::into_super(fnum(AUDIO_SAMPLE_RATE)))),
                    Retained::into_super(Retained::into_super(Retained::into_super(num(AUDIO_CHANNELS)))),
                    Retained::into_super(Retained::into_super(Retained::into_super(num(AUDIO_BITRATE)))),
                ],
            );
            let a = AVAssetWriterInput::initWithMediaType_outputSettings(AVAssetWriterInput::alloc(), key(AVMediaTypeAudio)?, Some(&audio_settings));
            a.setExpectsMediaDataInRealTime(true);
            if !writer.canAddInput(&a) {
                return Err("writer refused the audio input".into());
            }
            writer.addInput(&a);
            Some(a)
        } else {
            None
        };
        Ok(WriterPair { writer, video: input, audio: audio_input })
    }
}

struct StreamSpec<'a> {
    filter: &'a SCContentFilter,
    source: Option<CGRect>,
    w: u32,
    h: u32,
    fps: u32,
    capture_cursor: bool,
    mic: Option<Option<&'a str>>,
}

/// SCK 스트림 생성·출력 등록·캡처 시작.
fn open_stream(spec: &StreamSpec<'_>, output: &RecOutput) -> Result<Retained<SCStream>, String> {
    // SAFETY: 설정·스트림은 만든 뒤 SCK에 넘긴다. 표본 큐는 직렬(작성기를 한 곳에서만 만짐).
    let stream = unsafe {
        let config = SCStreamConfiguration::new();
        config.setWidth(spec.w as usize);
        config.setHeight(spec.h as usize);
        if let Some(r) = spec.source {
            config.setSourceRect(r);
        }
        config.setMinimumFrameInterval(CMTime::new(1, spec.fps as i32));
        config.setShowsCursor(spec.capture_cursor);
        config.setPixelFormat(PIXEL_420V);
        config.setQueueDepth(6);
        if let Some(dev_id) = spec.mic {
            config.setCaptureMicrophone(true);
            if let Some(id) = dev_id {
                config.setMicrophoneCaptureDeviceID(Some(&NSString::from_str(id)));
            }
        }
        let delegate = ProtocolObject::<dyn SCStreamDelegate>::from_ref(output);
        let stream = SCStream::initWithFilter_configuration_delegate(SCStream::alloc(), spec.filter, &config, Some(delegate));
        let queue = dispatch2::DispatchQueue::new("kr.shookshok.rec", None);
        stream
            .addStreamOutput_type_sampleHandlerQueue_error(ProtocolObject::from_ref(output), SCStreamOutputType::Screen, Some(&queue))
            .map_err(|e| format!("stream output: {}", e.code()))?;
        if spec.mic.is_some() {
            stream
                .addStreamOutput_type_sampleHandlerQueue_error(ProtocolObject::from_ref(output), SCStreamOutputType::Microphone, Some(&queue))
                .map_err(|e| format!("mic output: {}", e.code()))?;
        }
        stream
    };
    // SAFETY: 살아 있는 스트림.
    if let Err(e) = wait_done(|b| unsafe { stream.startCaptureWithCompletionHandler(Some(b)) }, START_WAIT) {
        // 시작 타임아웃/오류 시 생성된 스트림 중지 요청 후 반환(CAP-19)
        unsafe { stream.stopCaptureWithCompletionHandler(None) };
        return Err(format!("capture did not start: {e}"));
    }
    Ok(stream)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HaltRecordingDecision {
    CancelEmpty,
    FinishRecorded,
}

fn decide_halt_recording(started: bool, video_frames: u64, audio_samples: u64) -> HaltRecordingDecision {
    if started && (video_frames > 0 || audio_samples > 0) {
        HaltRecordingDecision::FinishRecorded
    } else {
        HaltRecordingDecision::CancelEmpty
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WriterFinishDecision {
    FinishWriting,
    AlreadyCompleted,
    FailAndCleanup,
}

fn decide_writer_finish(status: AVAssetWriterStatus) -> WriterFinishDecision {
    if status == AVAssetWriterStatus::Writing {
        WriterFinishDecision::FinishWriting
    } else if status == AVAssetWriterStatus::Completed {
        WriterFinishDecision::AlreadyCompleted
    } else {
        WriterFinishDecision::FailAndCleanup
    }
}

fn run_guarded_finish(
    status: AVAssetWriterStatus,
    error_code: Option<isize>,
    temp: &Path,
    preserve_temp: bool,
    finish_op: impl FnOnce() -> Result<(), String>,
) -> Result<WriterFinishDecision, String> {
    match decide_writer_finish(status) {
        WriterFinishDecision::AlreadyCompleted => Ok(WriterFinishDecision::AlreadyCompleted),
        WriterFinishDecision::FailAndCleanup => {
            if !preserve_temp {
                let _ = std::fs::remove_file(temp);
            }
            Err(format!("writer not writing (status={}, err={})", status.0, error_code.unwrap_or(0)))
        }
        WriterFinishDecision::FinishWriting => match crate::guard::objc_guard("recorder.finishWriting", finish_op) {
            Some(Ok(())) => Ok(WriterFinishDecision::FinishWriting),
            Some(Err(e)) => {
                if !preserve_temp {
                    let _ = std::fs::remove_file(temp);
                }
                Err(e)
            }
            None => {
                if !preserve_temp {
                    let _ = std::fs::remove_file(temp);
                }
                Err("writer finish threw objc exception".into())
            }
        },
    }
}

impl MacRecorder {
    /// 스트림을 멈추고 작성기를 마무리한다. 프레임이 하나도 없으면 오류(임시 파일은 남김).
    fn halt(&mut self, finish: bool) -> Option<(PathBuf, Result<RecStats, String>)> {
        let mut live = self.live.take()?;
        *ACTIVE_REC.lock().unwrap_or_else(|e| e.into_inner()) = None;
        live.track_stop.store(true, Ordering::SeqCst);
        if let Some(t) = live.track_thread.take() {
            let _ = t.join();
        }
        // SAFETY: 살아 있는 스트림. 정지 완료를 기다린 뒤에는 표본 처리기가 더 불리지 않는다.
        let stopped = wait_done(|b| unsafe { live.stream.0.stopCaptureWithCompletionHandler(Some(b)) }, STOP_WAIT);
        if let Err(e) = &stopped {
            log::warn!("recorder stop: {e}");
        }
        let sink = &live.sink;
        sink.stopped.store(true, Ordering::Release);
        let wl = sink.writer_lock.lock().unwrap_or_else(|e| e.into_inner());
        let frames = sink.frames.load(Ordering::SeqCst);
        let audio_samples = sink.audio_samples.load(Ordering::SeqCst);
        let host_now = unsafe { CMClock::host_time_clock().time() };
        let synced_ms = pts_to_ns(host_now.value, host_now.timescale, (host_now.flags.0 & 1) != 0)
            .and_then(|ns| sink.sync.lock().unwrap_or_else(|e| e.into_inner()).active_elapsed_ms(ns));
        let elapsed_ms = synced_ms.unwrap_or_else(|| sink.t0.lock().unwrap_or_else(|e| e.into_inner()).map(|t| t.elapsed().as_millis() as u64).unwrap_or(0));
        let writer = &sink.writer.0;
        if !finish {
            if unsafe { writer.status() } == AVAssetWriterStatus::Writing {
                // SAFETY: writer_lock 보유 중이며 stopped=true이므로 표본 처리기가 접근하지 않는다.
                let _ = crate::guard::objc_guard("recorder.cancelWriting.abort", || unsafe { writer.cancelWriting() });
            }
            drop(wl);
            return Some((live.temp, Err("aborted".into())));
        }
        if decide_halt_recording(sink.started.load(Ordering::SeqCst), frames, audio_samples) == HaltRecordingDecision::CancelEmpty {
            if unsafe { writer.status() } == AVAssetWriterStatus::Writing {
                // SAFETY: writer_lock 보유 중이며 stopped=true. 영상·오디오가 모두 비어 있을 때만 취소한다.
                let _ = crate::guard::objc_guard("recorder.cancelWriting.noFrames", || unsafe { writer.cancelWriting() });
            }
            drop(wl);
            return Some((live.temp, Err("no frames".into())));
        }
        let pre_status = unsafe { writer.status() };
        if pre_status != AVAssetWriterStatus::Writing {
            let err_code = unsafe { writer.error() }.map(|e| e.code());
            drop(wl);
            let r = match decide_writer_finish(pre_status) {
                WriterFinishDecision::AlreadyCompleted => {
                    let bytes = std::fs::metadata(&live.temp).map(|m| m.len()).unwrap_or(0);
                    Ok(RecStats { elapsed_ms, bytes, frames, width: live.width, height: live.height })
                }
                _ => {
                    // 이미 프레임을 기록한 상태이므로 임시 파일은 복구 대상으로 보존한다.
                    Err(format!("writer not writing (status={}, err={})", pre_status.0, err_code.unwrap_or(0)))
                }
            };
            return Some((live.temp, r));
        }
        if stopped.is_ok() {
            // SAFETY: stopCapture 완료 및 writer_lock 보유 중이므로 이 스레드만 작성기를 만진다(CAP-03).
            let _ = crate::guard::objc_guard("recorder.hold_last_frame", || unsafe { hold_last_frame_to_end(sink) });
        }
        let (tx, rx) = mpsc::channel::<()>();
        let done = RcBlock::new(move || {
            let _ = tx.send(());
        });
        let cur_status = unsafe { writer.status() };
        let cur_err = unsafe { writer.error() }.map(|e| e.code());
        // SAFETY: status == Writing 확인 및 objc_guard 래핑 후 입력을 닫고 마무리(moov) — 이미 기록된 임시 파일은 실패 시에도 보존한다.
        let guarded = run_guarded_finish(cur_status, cur_err, &live.temp, true, || unsafe {
            sink.input.0.markAsFinished();
            if let Some(ref a) = sink.audio_input {
                a.0.markAsFinished();
            }
            writer.finishWritingWithCompletionHandler(&done);
            Ok(())
        });
        drop(wl);
        let r = match guarded {
            Ok(WriterFinishDecision::AlreadyCompleted) => {
                let bytes = std::fs::metadata(&live.temp).map(|m| m.len()).unwrap_or(0);
                Ok(RecStats { elapsed_ms, bytes, frames, width: live.width, height: live.height })
            }
            Ok(WriterFinishDecision::FinishWriting) => match rx.recv_timeout(FINISH_WAIT) {
                // SAFETY: 마무리가 끝난 작성기의 상태 읽기.
                Ok(()) if unsafe { writer.status() } == AVAssetWriterStatus::Completed => {
                    let bytes = std::fs::metadata(&live.temp).map(|m| m.len()).unwrap_or(0);
                    Ok(RecStats { elapsed_ms, bytes, frames, width: live.width, height: live.height })
                }
                Ok(()) => {
                    // SAFETY: 마무리가 끝난 작성기의 읽기 전용 오류 조회.
                    let err = unsafe { writer.error() };
                    if let Some(e) = &err {
                        log::warn!("recorder: finish error detail: {}", error_detail(e));
                    }
                    Err(format!("finish failed: {}", err.map(|e| e.code()).unwrap_or(0)))
                }
                Err(_) => Err("finish timed out".into()),
            },
            Ok(WriterFinishDecision::FailAndCleanup) => Err("writer not writing".into()),
            Err(e) => Err(e),
        };
        Some((live.temp, r))
    }
}

impl Recorder for MacRecorder {
    /// F3 고르기 중: 공유 가능한 내용 목록을 미리 받아 둔다(시작이 수십 ms 늦지 않게).
    fn prepare(&mut self) {
        crate::capture::warm();
    }

    fn mic_supported(&self) -> bool {
        os_supports_sck_mic(os_major_version())
    }

    fn mic_access(&self) -> MicAccess {
        crate::permissions::microphone()
    }

    fn request_mic_access(&mut self) {
        crate::permissions::request_microphone();
    }

    fn mic_active(&self) -> Option<bool> {
        self.live.as_ref().map(|l| l.mic_active)
    }

    fn audio_inputs(&self) -> Vec<(String, String)> {
        list_input_devices()
    }

    fn take_window_rect(&mut self) -> Option<Option<PhysRect>> {
        self.live.as_ref().and_then(|l| l.pending_rect.lock().unwrap_or_else(|e| e.into_inner()).take())
    }

    fn start(&mut self, opts: RecStartOpts) -> Result<(), String> {
        if self.live.is_some() {
            return Err("already recording".into());
        }
        if !crate::permissions::screen() {
            return Err(ink_app::NO_SCREEN_PERMISSION.into());
        }
        if let Some(dir) = opts.temp_path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("temp dir: {e}"))?;
        }
        let space = crate::space();
        let initial_filter_gen = TIMER_FILTER_GEN.load(Ordering::Acquire);
        let (filter, source, base_w, base_h) = filter_for(&opts.target, &space)?;
        let (w, h) = if opts.video_size.0 >= 16 && opts.video_size.1 >= 16 {
            ((opts.video_size.0 & !1).min(base_w).max(16), (opts.video_size.1 & !1).min(base_h).max(16))
        } else {
            (base_w, base_h)
        };
        let fps = opts.fps.clamp(1, 60);
        let resolved_mic = if self.mic_supported() { resolve_mic_device(opts.mic_device.as_deref()) } else { None };
        let mut mic_active = resolved_mic.is_some();

        let make_sink = |with_audio: bool| -> Result<(Arc<Sink>, Retained<RecOutput>), String> {
            let pair = writer_for(&opts.temp_path, w, h, fps, opts.bitrate, with_audio)?;
            let sink = Arc::new(Sink {
                writer: Hold(pair.writer),
                input: Hold(pair.video),
                audio_input: pair.audio.map(Hold),
                sync: Mutex::new(SyncTimeline::default()),
                started: AtomicBool::new(false),
                frames: AtomicU64::new(0),
                audio_samples: AtomicU64::new(0),
                bytes: AtomicU64::new(0),
                temp_path: opts.temp_path.clone(),
                last_bytes_poll: Mutex::new(None),
                t0: Mutex::new(None),
                failure: Mutex::new(None),
                window_target: matches!(opts.target, RecTarget::Window { .. }),
                last_frame: Mutex::new(None),
                frame_ns: 1_000_000_000 / fps as i64,
                stopped: AtomicBool::new(false),
                writer_lock: Mutex::new(()),
            });
            let output = RecOutput::new(sink.clone());
            Ok((sink, output))
        };

        let (mut sink, mut output) = make_sink(mic_active)?;
        let spec = StreamSpec {
            filter: &filter,
            source,
            w,
            h,
            fps,
            capture_cursor: opts.capture_cursor,
            mic: resolved_mic.as_ref().map(|o| o.as_deref()),
        };
        let stream = match open_stream(&spec, &output) {
            Ok(s) => s,
            Err(e) if mic_active => {
                // 마이크 장치 시작 실패 시(권한·장치 분리 등) 기존 작성기 취소·드롭 후 임시 파일을 비우고 영상 전용으로 계속한다(CAP-19).
                log::warn!("recorder mic failed ({e}), continuing video only");
                sink.stopped.store(true, Ordering::Release);
                {
                    let _wl = sink.writer_lock.lock().unwrap_or_else(|e| e.into_inner());
                    let writer = &sink.writer.0;
                    if unsafe { writer.status() } == AVAssetWriterStatus::Writing {
                        unsafe { writer.cancelWriting() };
                    }
                }
                drop((sink, output));
                let _ = std::fs::remove_file(&opts.temp_path);
                mic_active = false;
                let pair = make_sink(false)?;
                sink = pair.0;
                output = pair.1;
                let fallback = StreamSpec { mic: None, ..spec };
                open_stream(&fallback, &output)?
            }
            Err(e) => return Err(e),
        };

        let pending_rect = Arc::new(Mutex::new(None));
        let track_stop = Arc::new(AtomicBool::new(false));
        let track_thread = if let RecTarget::Window { handle, .. } = opts.target {
            let win_id = handle as u32;
            let initial = crate::windows::visible_rect(win_id, &space);
            *pending_rect.lock().unwrap_or_else(|e| e.into_inner()) = Some(initial);
            if let Some(cb) = &self.on_window_rect {
                cb(initial);
            }
            let stop_flag = track_stop.clone();
            let pending = pending_rect.clone();
            let cb = self.on_window_rect.clone();
            std::thread::Builder::new()
                .name("shookshok-rec-track".into())
                .spawn(move || {
                    let mut last = initial;
                    while !stop_flag.load(Ordering::SeqCst) {
                        std::thread::sleep(TRACK_INTERVAL);
                        if stop_flag.load(Ordering::SeqCst) {
                            break;
                        }
                        let cur = crate::windows::visible_rect(win_id, &crate::space());
                        if cur != last {
                            last = cur;
                            *pending.lock().unwrap_or_else(|e| e.into_inner()) = Some(cur);
                            if let Some(cb) = &cb {
                                cb(cur);
                            }
                        }
                    }
                })
                .ok()
        } else {
            None
        };

        log::info!("recorder started {w}x{h}@{fps} {} kbps mic={mic_active}", opts.bitrate / 1000);
        if let RecTarget::Monitor { monitor_id, .. } | RecTarget::Region { monitor_id, .. } = opts.target {
            if let Some(s) = space.screens.iter().find(|s| s.id == monitor_id) {
                *ACTIVE_REC.lock().unwrap_or_else(|e| e.into_inner()) = Some((s.display, Hold(stream.clone())));
                // 스트림 시작 대기 중 타이머·팝오버 제외 목록이 바뀌었으면 최신 세대로 즉시 한 번 더 맞춘다.
                let (excludes, cur_gen) = current_recorder_excludes();
                if cur_gen != initial_filter_gen {
                    spawn_live_filter_sync(s.display, Hold(stream.clone()), excludes, cur_gen);
                }
            }
        }
        self.live = Some(Live {
            stream: Hold(stream),
            _output: Hold(output),
            sink,
            temp: opts.temp_path,
            width: w,
            height: h,
            mic_active,
            pending_rect,
            track_stop,
            track_thread,
        });
        Ok(())
    }

    fn stats(&self) -> RecStats {
        let Some(l) = &self.live else { return RecStats::default() };
        let elapsed_ms = l.sink.t0.lock().unwrap_or_else(|e| e.into_inner()).map(|t| t.elapsed().as_millis() as u64).unwrap_or(0);
        let bytes = l.sink.bytes.load(Ordering::Relaxed);
        RecStats { elapsed_ms, bytes, frames: l.sink.frames.load(Ordering::Relaxed), width: l.width, height: l.height }
    }

    fn stop(&mut self) -> Result<RecStats, String> {
        let (_, r) = self.halt(true).ok_or("not recording")?;
        r
    }

    fn abort(&mut self) {
        if let Some((temp, _)) = self.halt(false) {
            let _ = std::fs::remove_file(&temp);
        }
    }

    fn reset_preserving_temp(&mut self) {
        let Some(mut live) = self.live.take() else {
            *ACTIVE_REC.lock().unwrap_or_else(|e| e.into_inner()) = None;
            return;
        };
        *ACTIVE_REC.lock().unwrap_or_else(|e| e.into_inner()) = None;
        live.track_stop.store(true, Ordering::SeqCst);
        if let Some(t) = live.track_thread.take() {
            let _ = t.join();
        }
        // SAFETY: 살아 있는 SCStream을 멈춰 표본 콜백이 더 들어오지 않게 한 뒤 작성기 잠금을 비운다.
        let _ = wait_done(|b| unsafe { live.stream.0.stopCaptureWithCompletionHandler(Some(b)) }, STOP_WAIT);
        live.sink.stopped.store(true, Ordering::Release);
        {
            let _wl = live.sink.writer_lock.lock().unwrap_or_else(|e| e.into_inner());
        }
        // AVAssetWriter::cancelWriting()은 출력 임시 파일을 삭제하므로 호출하지 않고 live만 해제해 임시 파일을 보존한다.
        drop(live);
    }

    fn take_failure(&mut self) -> Option<String> {
        self.live.as_ref().and_then(|l| l.sink.failure.lock().unwrap_or_else(|e| e.into_inner()).take())
    }

    fn temp_dir(&self) -> Option<PathBuf> {
        Some(self.temp_dir.clone())
    }

    fn leftovers(&self) -> Vec<Leftover> {
        let active = self.live.as_ref().map(|l| l.temp.clone());
        scan_leftovers(&self.temp_dir, active.as_deref())
    }

    fn free_bytes(&self, folder: &str) -> Option<u64> {
        let dir = if folder.trim().is_empty() { self.default_folder.clone() } else { PathBuf::from(folder) };
        free_bytes(&dir)
    }

    fn keep_file(&mut self, temp: &Path, folder: &str, stem: &str) -> Result<SavedFile, String> {
        keep_file(temp, folder, stem, &self.default_folder)
    }

    fn keep_file_in(&mut self, temp: &Path, folder: &str, date_dir: Option<&str>, stem: &str) -> Result<SavedFile, String> {
        keep_file_with_date(temp, folder, date_dir, stem, &self.default_folder)
    }

    fn delete_file(&mut self, temp: &Path) -> Result<(), String> {
        std::fs::remove_file(temp).map_err(|e| e.to_string())
    }
}

impl Drop for MacRecorder {
    fn drop(&mut self) {
        // 앱이 끝날 때 녹화 중이면 정상 마무리(실패하면 임시 파일은 다음 시작 때 복구 제안)
        let _ = self.halt(true);
    }
}

// ───────────── 파일(Windows `recorder.rs`와 같은 규칙) ─────────────

/// MP4 맨 위 상자 종류들(마무리 `moov`가 있는지).
fn mp4_kinds(path: &Path) -> Vec<[u8; 4]> {
    use std::io::{Read, Seek, SeekFrom};
    let mut out = Vec::new();
    let Ok(mut f) = std::fs::File::open(path) else { return out };
    let len = f.metadata().map(|m| m.len()).unwrap_or(0);
    let mut off = 0u64;
    while out.len() < 64 && off + 8 <= len {
        let mut head = [0u8; 16];
        if f.seek(SeekFrom::Start(off)).is_err() {
            break;
        }
        let n = f.read(&mut head).unwrap_or(0);
        let Some((size, kind)) = recording::mp4_box(&head[..n]) else { break };
        out.push(kind);
        if size < 8 {
            break;
        }
        off += size;
    }
    out
}

/// 임시 폴더의 `rec-*.mp4`(지금 녹화 중인 것 빼고).
pub fn scan_leftovers(dir: &Path, active: Option<&Path>) -> Vec<Leftover> {
    let excluded: Vec<PathBuf> = active.map(|p| vec![p.to_path_buf()]).unwrap_or_default();
    scan_leftovers_excluding(dir, &excluded)
}

fn parse_warm_pid(name: &str) -> Option<u32> {
    let rest = name.strip_prefix("warm-")?.strip_suffix(".mp4")?;
    if rest.is_empty() || !rest.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    rest.parse::<u32>().ok()
}

const WARM_STALE_AGE: Duration = Duration::from_secs(10 * 60);

fn should_cleanup_warm_file(
    pid: u32,
    current_pid: u32,
    modified: SystemTime,
    now: SystemTime,
    min_age: Duration,
) -> bool {
    if pid == current_pid {
        return false;
    }
    now.duration_since(modified).is_ok_and(|age| age >= min_age)
}

fn cleanup_stale_warm_files_at(dir: &Path, current_pid: u32, now: SystemTime, min_age: Duration) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.filter_map(|e| e.ok()) {
        let Some(name) = entry.file_name().to_str().map(str::to_string) else { continue };
        let Some(pid) = parse_warm_pid(&name) else { continue };
        let Ok(modified) = entry.metadata().and_then(|m| m.modified()) else { continue };
        if should_cleanup_warm_file(pid, current_pid, modified, now, min_age) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn cleanup_stale_warm_files(dir: &Path, current_pid: u32) {
    cleanup_stale_warm_files_at(dir, current_pid, SystemTime::now(), WARM_STALE_AGE);
}

/// 임시 폴더의 `rec-*.mp4` 중 `excluded`에 포함된 경로를 빼고 반환한다.
/// 다른 프로세스가 남긴 `warm-*.mp4`도 함께 정리한다.
pub fn scan_leftovers_excluding(dir: &Path, excluded: &[PathBuf]) -> Vec<Leftover> {
    cleanup_stale_warm_files(dir, std::process::id());
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut out: Vec<Leftover> = entries
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_str().and_then(recording::parse_temp_name).is_some())
        .map(|e| e.path())
        .filter(|p| !excluded.iter().any(|ex| ex == p))
        .map(|p| {
            let bytes = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            let playable = recording::mp4_playable(&mp4_kinds(&p));
            Leftover { path: p.to_string_lossy().into_owned(), bytes, playable }
        })
        .collect();
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

fn create_unique_part_file(dir: &Path) -> std::io::Result<(PathBuf, std::fs::File)> {
    static PART_SEQ: AtomicU64 = AtomicU64::new(0);
    let pid = std::process::id();
    for _ in 0..1024 {
        let seq = PART_SEQ.fetch_add(1, Ordering::Relaxed);
        let part = dir.join(format!(".shookshok-{pid}-{seq}.mp4.part"));
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&part) {
            Ok(file) => return Ok((part, file)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "failed to allocate unique part file",
    ))
}

fn commit_no_overwrite_with(
    from: &Path,
    to: &Path,
    renamex: impl FnOnce(&Path, &Path) -> std::io::Result<()>,
    hard_link: impl FnOnce(&Path, &Path) -> std::io::Result<()>,
) -> std::io::Result<()> {
    match renamex(from, to) {
        Ok(()) => Ok(()),
        Err(err) if matches!(err.raw_os_error(), Some(libc::ENOTSUP) | Some(libc::EINVAL)) => {
            match hard_link(from, to) {
                Ok(()) => {
                    if let Err(rm_err) = std::fs::remove_file(from) {
                        log::warn!("failed to remove source after hard_link: {rm_err}");
                    }
                    Ok(())
                }
                Err(link_err) if link_err.kind() == std::io::ErrorKind::AlreadyExists => Err(link_err),
                Err(link_err)
                    if matches!(
                        link_err.raw_os_error(),
                        Some(libc::ENOTSUP) | Some(libc::EINVAL) | Some(libc::EPERM)
                    ) =>
                {
                    Err(std::io::Error::new(
                        std::io::ErrorKind::Unsupported,
                        "exclusive commit unsupported on volume",
                    ))
                }
                Err(link_err) => Err(link_err),
            }
        }
        Err(err) => Err(err),
    }
}

fn commit_no_overwrite(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    const RENAME_EXCL: libc::c_uint = 0x0000_0004;
    extern "C" {
        fn renamex_np(from: *const libc::c_char, to: *const libc::c_char, flags: libc::c_uint) -> libc::c_int;
    }
    commit_no_overwrite_with(
        from,
        to,
        |src, dst| {
            let c_from = std::ffi::CString::new(src.as_os_str().as_bytes())
                .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "invalid source path"))?;
            let c_to = std::ffi::CString::new(dst.as_os_str().as_bytes())
                .map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidInput, "invalid destination path"))?;
            // SAFETY: NUL 종료 C 문자열 두 개를 BSD renamex_np에 넘긴다.
            if unsafe { renamex_np(c_from.as_ptr(), c_to.as_ptr(), RENAME_EXCL) } == 0 {
                Ok(())
            } else {
                Err(std::io::Error::last_os_error())
            }
        },
        |src, dst| std::fs::hard_link(src, dst),
    )
}

fn commit_unique_in(
    dir: &Path,
    stem: &str,
    mut try_commit: impl FnMut(&Path) -> std::io::Result<()>,
) -> std::io::Result<PathBuf> {
    for i in 1..10_000u32 {
        let candidate = if i == 1 {
            format!("{stem}.mp4")
        } else {
            format!("{stem} ({i}).mp4")
        };
        let dest = dir.join(candidate);
        if dest.exists() {
            continue;
        }
        match try_commit(&dest) {
            Ok(()) => return Ok(dest),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "no unique destination file name available",
    ))
}

fn copy_into_atomic_in_with(
    temp: &Path,
    dir: &Path,
    stem: &str,
    copy_fn: impl FnOnce(&Path, &mut std::fs::File) -> std::io::Result<()>,
    remove_temp_fn: impl FnOnce(&Path) -> std::io::Result<()>,
) -> std::io::Result<PathBuf> {
    let expected = std::fs::metadata(temp)?.len();
    let (part, mut handle) = create_unique_part_file(dir)?;
    if let Err(e) = copy_fn(temp, &mut handle) {
        drop(handle);
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    let copied_len = match handle.metadata() {
        Ok(m) => m.len(),
        Err(e) => {
            drop(handle);
            let _ = std::fs::remove_file(&part);
            return Err(e);
        }
    };
    drop(handle);
    if copied_len != expected {
        let _ = std::fs::remove_file(&part);
        return Err(std::io::Error::other("copy size mismatch"));
    }
    let dest = match commit_unique_in(dir, stem, |dest| commit_no_overwrite(&part, dest)) {
        Ok(d) => d,
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            return Err(e);
        }
    };
    if let Err(e) = remove_temp_fn(temp) {
        log::warn!("failed to remove temporary recording file after copy: {e}");
    }
    Ok(dest)
}

fn copy_into_atomic_in(temp: &Path, dir: &Path, stem: &str) -> std::io::Result<PathBuf> {
    copy_into_atomic_in_with(
        temp,
        dir,
        stem,
        |src, writer| {
            let mut reader = std::fs::File::open(src)?;
            std::io::copy(&mut reader, writer)?;
            writer.sync_all()
        },
        |src| std::fs::remove_file(src),
    )
}

fn move_into(temp: &Path, dir: &Path, stem: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let dir_s = dir.to_string_lossy();
    let stem = naming::fit_path_checked(&dir_s, stem, "mp4")
        .ok_or_else(|| std::io::Error::other("path too long"))?;
    match commit_unique_in(dir, &stem, |dest| commit_no_overwrite(temp, dest)) {
        Ok(dest) => Ok(dest),
        // 다른 볼륨(EXDEV): 작업별 고유 임시 파일 핸들에 직접 복사·동기화·크기 확인 → 비덮어쓰기 확정 → 원본 정리
        Err(e) if e.raw_os_error() == Some(libc::EXDEV) => copy_into_atomic_in(temp, dir, &stem),
        Err(e) => Err(e),
    }
}

/// 저장 폴더로(빈 값·쓸 수 없는 폴더면 기본 폴더 + `fell_back`). 오류 문구에 경로를 넣지 않는다.
pub fn keep_file(temp: &Path, folder: &str, stem: &str, default_folder: &Path) -> Result<SavedFile, String> {
    keep_file_with_date(temp, folder, None, stem, default_folder)
}

pub fn keep_file_with_date(temp: &Path, folder: &str, date_dir: Option<&str>, stem: &str, default_folder: &Path) -> Result<SavedFile, String> {
    let sub = |base: PathBuf| match date_dir.filter(|s| !s.is_empty()) {
        Some(d) => base.join(d),
        None => base,
    };
    let wanted = (!folder.trim().is_empty()).then(|| sub(PathBuf::from(folder.trim())));
    let fallback_dir = sub(default_folder.to_path_buf());
    let (path, fell_back) = match wanted.map(|d| move_into(temp, &d, stem)) {
        Some(Ok(p)) => (p, false),
        Some(Err(e)) => {
            log::warn!("record folder unusable ({e}), using the default folder");
            (move_into(temp, &fallback_dir, stem).map_err(|e| e.to_string())?, true)
        }
        None => (move_into(temp, &fallback_dir, stem).map_err(|e| e.to_string())?, true),
    };
    let bytes = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(SavedFile { name, path: path.to_string_lossy().into_owned(), fell_back, bytes })
}

/// 그 폴더(없으면 있는 조상)의 남은 바이트(`statvfs`).
pub fn free_bytes(dir: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let mut d = dir;
    while !d.exists() {
        d = d.parent()?;
    }
    let c = std::ffi::CString::new(d.as_os_str().as_bytes()).ok()?;
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: 살아 있는 C 문자열과 출력 구조체 하나.
    (unsafe { libc::statvfs(c.as_ptr(), &mut st) } == 0).then(|| st.f_bavail as u64 * st.f_frsize as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 남은_공간은_있는_조상_폴더에서() {
        let free = free_bytes(Path::new("/tmp/shookshok-없는-폴더/아래")).expect("조상(/tmp)의 남은 공간");
        assert!(free > 0);
    }

    #[test]
    fn os_버전에_따른_마이크_지원_판정() {
        assert!(!os_supports_sck_mic(13));
        assert!(!os_supports_sck_mic(14));
        assert!(os_supports_sck_mic(15));
        assert!(os_supports_sck_mic(27));
    }

    #[test]
    fn 필터_세대_판정은_최신_세대만_허용한다() {
        assert!(is_latest_filter_gen(3, 3));
        assert!(!is_latest_filter_gen(2, 3));
        assert!(!is_latest_filter_gen(1, 3));
    }

    #[test]
    fn cmtime_나노초_환산과_무효_거부() {
        assert_eq!(pts_to_ns(300, 600, true), Some(500_000_000));
        assert_eq!(pts_to_ns(1, 1000, true), Some(1_000_000));
        assert_eq!(pts_to_ns(10, 0, true), None);
        assert_eq!(pts_to_ns(10, -1, true), None);
        assert_eq!(pts_to_ns(10, 1000, false), None);
    }

    #[test]
    fn 영상_소리_시각_맞춤_및_일시정지_재개() {
        let mut tl = SyncTimeline::default();
        // 첫 영상 프레임 전 오디오는 드롭
        assert_eq!(tl.accept_audio(900), None);
        // 첫 영상 프레임이 세션을 연다
        assert_eq!(tl.accept_video(1_000), Some((1_000, true)));
        // 세션 시작 이전 오디오와 역행 영상은 거부
        assert_eq!(tl.accept_audio(999), None);
        assert_eq!(tl.accept_video(1_000), None);
        assert_eq!(tl.accept_video(990), None);
        // 정상 진행
        assert_eq!(tl.accept_audio(1_000), Some(1_000));
        assert_eq!(tl.accept_audio(1_020), Some(1_020));
        assert_eq!(tl.accept_audio(1_010), None);
        assert_eq!(tl.accept_video(1_033), Some((1_033, false)));

        // 일시 정지 중 모두 드롭, 재개 후 같은 오프셋으로 이어짐
        tl.pause(1_100);
        assert_eq!(tl.accept_video(1_200), None);
        assert_eq!(tl.accept_audio(1_200), None);
        tl.resume(2_100);
        // paused_offset_ns = 1_000 → 2_133 - 1_000 = 1_133 (> 1_033)
        assert_eq!(tl.accept_video(2_133), Some((1_133, false)));
        assert_eq!(tl.accept_audio(2_135), Some(1_135));

        // 나노초 단위 active_elapsed_ms / paused_offset_at / adjusted_at 검증(CAP-11)
        let mut ns_tl = SyncTimeline::default();
        assert_eq!(ns_tl.accept_video(1_000_000_000), Some((1_000_000_000, true)));
        ns_tl.pause(2_500_000_000);
        assert_eq!(ns_tl.paused_offset_at(5_500_000_000), 3_000_000_000);
        ns_tl.resume(5_500_000_000);
        assert_eq!(ns_tl.adjusted_at(6_500_000_000), Some(3_500_000_000));
        assert_eq!(ns_tl.active_elapsed_ms(6_500_000_000), Some(2_500));
    }

    /// mp4 첫 트랙(영상 — 작성기에 영상 입력을 먼저 붙인다)의 `mdhd` 길이(초).
    fn first_track_secs(bytes: &[u8]) -> Option<f64> {
        let i = bytes.windows(4).position(|w| w == b"mdhd")?;
        let b = &bytes[i + 4..];
        let be32 = |o: usize| u32::from_be_bytes(b[o..o + 4].try_into().unwrap()) as u64;
        let (scale, dur) = if b[0] == 1 { (be32(20), u64::from_be_bytes(b[24..32].try_into().unwrap())) } else { (be32(12), be32(16)) };
        (scale > 0).then(|| dur as f64 / scale as f64)
    }

    /// 실제 범위 녹화 4초(손으로, 화면 기록 권한). 화면이 안 바뀌면 SCK가 프레임을 거의 안 보내도 영상 트랙이
    /// 녹화 길이만큼이어야 한다(정지 화면 10분 → 영상 2분이던 문제). 영상은 임시 폴더에만 쓰고 바로 지운다.
    /// `cargo test -p ink-platform-macos recorder::tests::실제_멈춘_화면도_영상이_끝까지 -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn 실제_멈춘_화면도_영상이_끝까지() {
        let space = crate::space();
        let m = space.layout().monitors.into_iter().find(|m| m.primary).expect("주 모니터");
        let dir = std::env::temp_dir().join("Shookshok-test");
        let temp = dir.join(recording::temp_name(2));
        let mut rec = MacRecorder::new(dir.clone(), dir.clone());
        let rect = ink_domain::geometry::PhysRect { x: m.bounds.x + m.bounds.w / 2, y: m.bounds.y + m.bounds.h / 2, w: 320, h: 240 };
        rec.start(RecStartOpts {
            target: RecTarget::Region { monitor_id: m.id, rect },
            temp_path: temp.clone(),
            video_size: (320, 240),
            fps: 30,
            bitrate: recording::bitrate(320, 240, 30),
            mic_device: None,
            capture_cursor: false,
        })
        .expect("녹화 시작");
        std::thread::sleep(Duration::from_millis(4000));
        let stats = rec.stop().expect("마무리");
        let bytes = std::fs::read(&temp).expect("파일");
        let _ = std::fs::remove_file(&temp);
        let video = first_track_secs(&bytes).expect("영상 트랙 길이");
        eprintln!("frames {}, elapsed {} ms, video {video:.2} s", stats.frames, stats.elapsed_ms);
        assert!(video * 1000.0 >= stats.elapsed_ms as f64 - 150.0, "영상이 녹화 길이보다 짧음: {video:.2} s / {} ms", stats.elapsed_ms);
    }

    /// 실제 화면 녹화 2초(화면 기록 권한이 있는 셸에서 손으로). 영상은 임시 폴더에만 쓰고 바로 지운다(개인정보) —
    /// 크기·프레임 수·mp4 마무리(moov)만 본다.
    /// `cargo test -p ink-platform-macos recorder::tests::실제_모니터_녹화_2초 -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn 실제_모니터_녹화_2초() {
        let space = crate::space();
        let m = space.layout().monitors.into_iter().find(|m| m.primary).expect("주 모니터");
        let dir = std::env::temp_dir().join("Shookshok-test");
        let temp = dir.join(recording::temp_name(1));
        let mut rec = MacRecorder::new(dir.clone(), dir.clone());
        let bitrate = recording::bitrate(m.bounds.w as u32, m.bounds.h as u32, 30);
        rec.start(RecStartOpts {
            target: RecTarget::Monitor { monitor_id: m.id, rect: m.bounds },
            temp_path: temp.clone(),
            video_size: ((m.bounds.w as u32) & !1, (m.bounds.h as u32) & !1),
            fps: 30,
            bitrate,
            mic_device: None,
            capture_cursor: true,
        })
        .expect("녹화 시작");
        std::thread::sleep(Duration::from_millis(2000));
        let mid = rec.stats();
        let stats = rec.stop().expect("마무리");
        let kinds = mp4_kinds(&temp);
        eprintln!("{}x{} frames {} (중간 {}), {} bytes, boxes {:?}", stats.width, stats.height, stats.frames, mid.frames, stats.bytes, kinds.iter().map(|k| String::from_utf8_lossy(k).into_owned()).collect::<Vec<_>>());
        let _ = std::fs::remove_file(&temp);
        assert!(stats.frames >= 1, "최소 한 프레임");
        assert!(recording::mp4_playable(&kinds), "moov까지 마무리");
        assert_eq!((stats.width, stats.height), ((m.bounds.w as u32) & !1, (m.bounds.h as u32) & !1));
    }

    #[test]
    fn writer_finish_상태_가드와_objc_guard가_실패_시_오류_반환과_임시_파일을_정리한다() {
        let dir = std::env::temp_dir().join(format!("shookshok-writer-guard-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();

        // 1) Failed / Cancelled / Unknown 상태(preserve_temp=false)에서는 finish_op 미호출 + 오류 반환 + 임시 파일 삭제
        for bad_status in [
            AVAssetWriterStatus::Failed,
            AVAssetWriterStatus::Cancelled,
            AVAssetWriterStatus::Unknown,
        ] {
            let temp = dir.join(format!("bad-{}.mp4", bad_status.0));
            std::fs::write(&temp, b"partial").unwrap();
            let mut called = false;
            let res = run_guarded_finish(bad_status, Some(-11800), &temp, false, || {
                called = true;
                Ok(())
            });
            assert!(res.is_err(), "status={} 는 실패해야 함", bad_status.0);
            assert!(!called, "비정상 상태에서 finish_op가 호출되면 안 됨");
            assert!(!temp.exists(), "0프레임 실패 시 임시 파일이 정리되어야 함");
        }

        // 2) Completed 상태에서는 finish_op 미호출 + AlreadyCompleted + 임시 파일 유지
        let done_temp = dir.join("completed.mp4");
        std::fs::write(&done_temp, b"done").unwrap();
        let mut done_called = false;
        let done_res = run_guarded_finish(AVAssetWriterStatus::Completed, None, &done_temp, false, || {
            done_called = true;
            Ok(())
        });
        assert_eq!(done_res, Ok(WriterFinishDecision::AlreadyCompleted));
        assert!(!done_called);
        assert!(done_temp.exists());
        let _ = std::fs::remove_file(&done_temp);

        // 3) Writing 상태 정상 finish_op -> Ok(FinishWriting) + 파일 유지
        let ok_temp = dir.join("writing-ok.mp4");
        std::fs::write(&ok_temp, b"ok").unwrap();
        let mut ok_called = false;
        let ok_res = run_guarded_finish(AVAssetWriterStatus::Writing, None, &ok_temp, false, || {
            ok_called = true;
            Ok(())
        });
        assert_eq!(ok_res, Ok(WriterFinishDecision::FinishWriting));
        assert!(ok_called);
        assert!(ok_temp.exists());
        let _ = std::fs::remove_file(&ok_temp);

        // 4) Writing 상태에서 ObjC 예외가 던져져도 SIGABRT 없이 오류 반환 + 0프레임일 때 임시 파일 정리
        let exc_temp = dir.join("writing-exc.mp4");
        std::fs::write(&exc_temp, b"exc").unwrap();
        let exc_res = run_guarded_finish(AVAssetWriterStatus::Writing, None, &exc_temp, false, || {
            let obj = objc2_foundation::NSObject::new();
            let exc: Retained<objc2::exception::Exception> = unsafe { Retained::cast_unchecked(obj) };
            objc2::exception::throw(exc)
        });
        assert!(exc_res.is_err());
        assert!(!exc_temp.exists(), "0프레임 ObjC 예외 시 임시 파일이 정리되어야 함");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn 이미_프레임을_기록한_뒤_writer_실패_시_임시_파일을_삭제하지_않고_복구_대상으로_보존한다() {
        let dir = std::env::temp_dir().join(format!("shookshok-mac-preserve-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        assert!(classify_writer_failure(0, "start").starts_with(REC_ENCODER_FAILED));
        assert!(!classify_writer_failure(12, "mid").starts_with(REC_ENCODER_FAILED));

        let temp = dir.join("rec-201.mp4");
        std::fs::write(&temp, b"recorded-fragment-bytes").unwrap();
        let res = run_guarded_finish(AVAssetWriterStatus::Failed, Some(-11800), &temp, true, || Ok(()));
        assert!(res.is_err());
        assert!(temp.exists(), "이미 기록된 임시 파일은 writer 실패 시 보존되어야 한다");

        let exc_temp = dir.join("rec-202.mp4");
        std::fs::write(&exc_temp, b"recorded-fragment-bytes-2").unwrap();
        let exc_res = run_guarded_finish(AVAssetWriterStatus::Writing, None, &exc_temp, true, || {
            let obj = objc2_foundation::NSObject::new();
            let exc: Retained<objc2::exception::Exception> = unsafe { Retained::cast_unchecked(obj) };
            objc2::exception::throw(exc)
        });
        assert!(exc_res.is_err());
        assert!(exc_temp.exists(), "이미 기록된 임시 파일은 ObjC 예외 시에도 보존되어야 한다");

        let leftovers = scan_leftovers_excluding(&dir, &[]);
        assert_eq!(leftovers.len(), 2);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scan_leftovers_excluding는_진행중_파일을_제외하고_원자_바이트를_갱신한다() {
        let dir = std::env::temp_dir().join(format!("shookshok-leftover-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let active = dir.join("rec-100.mp4");
        let leftover = dir.join("rec-101.mp4");
        std::fs::write(&active, b"active-data").unwrap();
        std::fs::write(&leftover, b"leftover-data-123").unwrap();

        let found = scan_leftovers_excluding(&dir, std::slice::from_ref(&active));
        assert_eq!(found.len(), 1);
        assert_eq!(PathBuf::from(&found[0].path), leftover);
        assert_eq!(found[0].bytes, 17);

        let pair = writer_for(&dir.join("rec-102.mp4"), 320, 240, 30, 1_000_000, false).unwrap();
        let sink = Sink {
            writer: Hold(pair.writer),
            input: Hold(pair.video),
            audio_input: None,
            sync: Mutex::new(SyncTimeline::default()),
            started: AtomicBool::new(false),
            frames: AtomicU64::new(0),
            audio_samples: AtomicU64::new(0),
            bytes: AtomicU64::new(0),
            temp_path: active.clone(),
            last_bytes_poll: Mutex::new(None),
            t0: Mutex::new(None),
            failure: Mutex::new(None),
            window_target: false,
            last_frame: Mutex::new(None),
            frame_ns: 33_333_333,
            stopped: AtomicBool::new(false),
            writer_lock: Mutex::new(()),
        };
        assert_eq!(sink.bytes.load(Ordering::Relaxed), 0);
        sink.poll_bytes(false);
        assert_eq!(sink.bytes.load(Ordering::Relaxed), 11);
        // 1초 안 재호출 시 파일 크기가 커져도 디스크 stat을 건너뛰어 캐시 값을 유지한다
        std::fs::write(&active, b"active-data-grown").unwrap();
        sink.poll_bytes(false);
        assert_eq!(sink.bytes.load(Ordering::Relaxed), 11);
        sink.poll_bytes(true);
        assert_eq!(sink.bytes.load(Ordering::Relaxed), 17);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn 남은_녹화_스캔이_다른_프로세스의_warm_임시파일을_정리한다() {
        let dir = std::env::temp_dir().join(format!("shookshok-warm-cleanup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let cur_pid = std::process::id();
        let other_pid = cur_pid.saturating_add(1);
        let recent_other_pid = cur_pid.saturating_add(2);
        let warm_other = dir.join(format!("warm-{other_pid}.mp4"));
        let warm_recent_other = dir.join(format!("warm-{recent_other_pid}.mp4"));
        let warm_self = dir.join(format!("warm-{cur_pid}.mp4"));
        let rec_leftover = dir.join("rec-101.mp4");
        std::fs::write(&warm_other, b"stale").unwrap();
        let old_time = std::time::SystemTime::now() - Duration::from_secs(11 * 60);
        std::fs::OpenOptions::new()
            .write(true)
            .open(&warm_other)
            .unwrap()
            .set_times(std::fs::FileTimes::new().set_modified(old_time))
            .unwrap();
        std::fs::write(&warm_recent_other, b"recent-other").unwrap();
        std::fs::write(&warm_self, b"mine").unwrap();
        std::fs::write(&rec_leftover, b"rec-bytes").unwrap();

        let found = scan_leftovers_excluding(&dir, &[]);
        assert_eq!(found.len(), 1);
        assert_eq!(PathBuf::from(&found[0].path), rec_leftover);
        assert!(!warm_other.exists(), "오래된 다른 프로세스의 warm-*.mp4는 정리되어야 한다");
        assert!(warm_recent_other.exists(), "방금 생성된 warm-*.mp4는 PID가 달라도 바로 삭제하지 않는다");
        assert!(warm_self.exists(), "현재 프로세스의 warm-*.mp4는 유지되어야 한다");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn 오디오_표본만_기록된_상태로_중지하면_취소하지_않고_정상_마무리로_판정한다() {
        assert_eq!(decide_halt_recording(true, 0, 1), HaltRecordingDecision::FinishRecorded);
        assert_eq!(decide_halt_recording(true, 1, 0), HaltRecordingDecision::FinishRecorded);
        assert_eq!(decide_halt_recording(true, 0, 0), HaltRecordingDecision::CancelEmpty);
        assert_eq!(decide_halt_recording(false, 0, 5), HaltRecordingDecision::CancelEmpty);
        assert!(!classify_writer_failure(1, "err").starts_with(REC_ENCODER_FAILED));
    }

    #[test]
    fn 다른_볼륨_복사_실패시_부분_mp4를_남기지_않고_원본을_보존한다() {
        let dir = std::env::temp_dir().join(format!("shookshok-atomic-copy-fail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("rec-1.mp4");
        std::fs::write(&src, b"original-video-bytes").unwrap();
        let has_part = || {
            std::fs::read_dir(&dir)
                .unwrap()
                .filter_map(|e| e.ok())
                .any(|e| e.file_name().to_string_lossy().ends_with(".mp4.part"))
        };

        // 1) 부분 쓰기 도중 오류 → .part/.mp4 미생성, 원본 유지
        let err = copy_into_atomic_in_with(
            &src,
            &dir,
            "out",
            |_s, f| {
                use std::io::Write;
                f.write_all(b"partial")?;
                Err(std::io::Error::other("disk full"))
            },
            |s| std::fs::remove_file(s),
        )
        .unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::Other);
        assert!(!dir.join("out.mp4").exists(), "복사 실패 시 최종 mp4가 생기면 안 된다");
        assert!(!has_part(), "복사 실패 시 .mp4.part가 남으면 안 된다");
        assert_eq!(std::fs::read(&src).unwrap(), b"original-video-bytes");

        // 2) 복사 크기 불일치 → .part/.mp4 미생성, 원본 유지
        let err = copy_into_atomic_in_with(
            &src,
            &dir,
            "out",
            |_s, f| {
                use std::io::Write;
                f.write_all(b"short")
            },
            |s| std::fs::remove_file(s),
        )
        .unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::Other);
        assert!(!dir.join("out.mp4").exists(), "크기 불일치 시 최종 mp4가 생기면 안 된다");
        assert!(!has_part(), "크기 불일치 시 .mp4.part가 남으면 안 된다");
        assert_eq!(std::fs::read(&src).unwrap(), b"original-video-bytes");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn 다른_볼륨_복사_성공후_임시파일_삭제가_실패해도_저장은_성공한다() {
        let dir = std::env::temp_dir().join(format!("shookshok-atomic-copy-rm-fail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("rec-2.mp4");
        std::fs::write(&src, b"complete-video-bytes").unwrap();

        let dest = copy_into_atomic_in_with(
            &src,
            &dir,
            "final",
            |s, f| {
                let mut reader = std::fs::File::open(s)?;
                std::io::copy(&mut reader, f)?;
                Ok(())
            },
            |_s| Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "locked")),
        )
        .expect("임시 파일 삭제가 실패해도 복사는 성공으로 처리해야 한다");

        assert_eq!(dest, dir.join("final.mp4"));
        assert_eq!(std::fs::read(&dest).unwrap(), b"complete-video-bytes");
        assert!(
            !std::fs::read_dir(&dir)
                .unwrap()
                .filter_map(|e| e.ok())
                .any(|e| e.file_name().to_string_lossy().ends_with(".mp4.part"))
        );
        assert!(src.exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn 기존_part_파일이_있어도_삭제하지_않고_고유_임시파일로_복사한다() {
        let dir = std::env::temp_dir().join(format!("shookshok-part-preserve-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("rec-3.mp4");
        let existing_part = dir.join("수업.mp4.part");
        std::fs::write(&src, b"new-video-bytes").unwrap();
        std::fs::write(&existing_part, b"existing-part-keep").unwrap();

        let dest = copy_into_atomic_in(&src, &dir, "수업").expect("고유 임시 파일로 복사가 성공해야 한다");

        assert_eq!(dest, dir.join("수업.mp4"));
        assert_eq!(std::fs::read(&existing_part).unwrap(), b"existing-part-keep");
        assert_eq!(std::fs::read(&dest).unwrap(), b"new-video-bytes");
        assert!(!src.exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn 복사_도중_최종_이름이_생기면_덮어쓰지_않고_다음_순번으로_저장한다() {
        let dir = std::env::temp_dir().join(format!("shookshok-race-next-seq-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("rec-4.mp4");
        let raced_dest = dir.join("수업.mp4");
        std::fs::write(&src, b"copied-video-bytes").unwrap();

        let dest = copy_into_atomic_in_with(
            &src,
            &dir,
            "수업",
            |s, f| {
                let mut reader = std::fs::File::open(s)?;
                std::io::copy(&mut reader, f)?;
                // 복사 도중 다른 작업이 최종 이름 파일을 먼저 만든 상황
                std::fs::write(&raced_dest, b"concurrent-other-file")?;
                Ok(())
            },
            |s| std::fs::remove_file(s),
        )
        .expect("충돌 시 다음 순번으로 저장되어야 한다");

        assert_eq!(dest, dir.join("수업 (2).mp4"));
        assert_eq!(std::fs::read(&raced_dest).unwrap(), b"concurrent-other-file", "기존 파일을 덮어쓰면 안 된다");
        assert_eq!(std::fs::read(&dest).unwrap(), b"copied-video-bytes");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn 같은_볼륨_확정도_기존_파일을_덮어쓰지_않는다() {
        let dir = std::env::temp_dir().join(format!("shookshok-no-overwrite-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("rec-5.mp4");
        let dest = dir.join("기존.mp4");
        std::fs::write(&src, b"incoming-bytes").unwrap();
        std::fs::write(&dest, b"do-not-overwrite").unwrap();

        let err = commit_no_overwrite(&src, &dest).expect_err("기존 파일 덮어쓰기는 거부되어야 한다");
        assert_eq!(err.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&dest).unwrap(), b"do-not-overwrite");
        assert_eq!(std::fs::read(&src).unwrap(), b"incoming-bytes");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn macos_작성기는_강제종료_복구용_조각_간격을_설정한다() {
        let dir = std::env::temp_dir().join(format!("shookshok-frag-interval-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rec-frag.mp4");

        let pair = writer_for(&path, 320, 240, 30, 1_000_000, false).unwrap();
        // SAFETY: 방금 만든 AVAssetWriter의 조각 간격 속성 읽기.
        let frag = unsafe { pair.writer.movieFragmentInterval() };
        assert_ne!(frag.flags.0 & 1, 0, "유효한 movieFragmentInterval이 설정되어야 한다: {frag:?}");
        assert!(frag.value > 0 && frag.timescale > 0, "조각 간격이 양수여야 한다: {frag:?}");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn 배타적_확정을_지원하지_않는_볼륨에서는_기존_파일을_덮어쓰거나_지우지_않고_거부한다() {
        let dir = std::env::temp_dir().join(format!("shookshok-no-nonexcl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("rec-nonexcl.mp4");
        let dest = dir.join("대상.mp4");
        std::fs::write(&src, b"new-recording").unwrap();

        // renamex와 hard_link 모두 ENOTSUP인 볼륨에서 비배타적 create_new + rename 폴백을 쓰면 안 된다.
        let err = commit_no_overwrite_with(
            &src,
            &dest,
            |_f, _t| Err(std::io::Error::from_raw_os_error(libc::ENOTSUP)),
            |_f, _t| Err(std::io::Error::from_raw_os_error(libc::ENOTSUP)),
        )
        .expect_err("배타적 확정이 불가능한 볼륨은 성공 처리하면 안 된다");

        assert_eq!(err.kind(), std::io::ErrorKind::Unsupported);
        assert!(!dest.exists(), "대상 경로에 빈 파일이나 덮어쓰기 결과가 남아서는 안 된다");
        assert_eq!(std::fs::read(&src).unwrap(), b"new-recording", "원본 임시 파일은 그대로 보존되어야 한다");

        // rename이 실패하는 경우에도 이미 생긴 다른 작업의 파일을 삭제하면 안 된다.
        let raced_src = dir.join("missing-src.mp4");
        std::fs::write(&dest, b"other-worker-file").unwrap();
        let err2 = commit_no_overwrite_with(
            &raced_src,
            &dest,
            |_f, _t| Err(std::io::Error::from_raw_os_error(libc::ENOTSUP)),
            |_f, _t| Err(std::io::Error::from_raw_os_error(libc::ENOTSUP)),
        )
        .expect_err("원본이 없거나 지원되지 않으면 실패해야 한다");
        assert_eq!(err2.kind(), std::io::ErrorKind::Unsupported);
        assert_eq!(std::fs::read(&dest).unwrap(), b"other-worker-file", "기존 대상 파일을 지우면 안 된다");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn 강제_종료로_중단된_녹화_파일도_조각_기록으로_실제_재생할_수_있다() {
        use objc2_av_foundation::{
            AVAsset, AVAssetReader, AVAssetReaderOutput, AVAssetReaderTrackOutput, AVAssetWriterInputPixelBufferAdaptor, AVURLAsset,
        };
        use objc2_core_foundation::{CFString, CFRetained};
        use objc2_core_video::{
            kCVPixelBufferPixelFormatTypeKey, kCVPixelFormatType_32BGRA, kCVReturnSuccess, CVPixelBuffer, CVPixelBufferCreate,
        };
        use std::io::{BufRead, BufReader, Write};

        let bgra_attrs = || -> Retained<NSDictionary<NSString, AnyObject>> {
            let key: &NSString = unsafe { &*(kCVPixelBufferPixelFormatTypeKey as *const CFString as *const NSString) };
            let pix_fmt = NSNumber::numberWithUnsignedInt(kCVPixelFormatType_32BGRA);
            NSDictionary::<NSString, AnyObject>::from_retained_objects(
                &[key],
                &[Retained::into_super(Retained::into_super(Retained::into_super(pix_fmt)))],
            )
        };

        if let Ok(child_path_str) = std::env::var("SHOOKSHOK_MAC_FRAG_CHILD") {
            let child_path = PathBuf::from(child_path_str);
            let pair = writer_for(&child_path, 160, 120, 30, 800_000, false).unwrap();
            let attrs = bgra_attrs();
            let adaptor = unsafe {
                AVAssetWriterInputPixelBufferAdaptor::assetWriterInputPixelBufferAdaptorWithAssetWriterInput_sourcePixelBufferAttributes(
                    &pair.video,
                    Some(&attrs),
                )
            };
            assert!(unsafe { pair.writer.startWriting() });
            unsafe { pair.writer.startSessionAtSourceTime(CMTime::new(0, 30)) };

            let mut fragment_flushed = false;
            for i in 0..120i64 {
                let deadline = Instant::now() + Duration::from_secs(2);
                while !unsafe { pair.video.isReadyForMoreMediaData() } && Instant::now() < deadline {
                    std::thread::sleep(Duration::from_millis(2));
                }
                let mut pb_ptr: *mut CVPixelBuffer = std::ptr::null_mut();
                let rc = unsafe {
                    CVPixelBufferCreate(
                        None,
                        160,
                        120,
                        kCVPixelFormatType_32BGRA,
                        None,
                        NonNull::from(&mut pb_ptr),
                    )
                };
                assert_eq!(rc, kCVReturnSuccess);
                let pb = unsafe { CFRetained::from_raw(NonNull::new(pb_ptr).expect("CVPixelBuffer")) };
                let appended = unsafe { adaptor.appendPixelBuffer_withPresentationTime(&pb, CMTime::new(i, 30)) };
                assert!(appended, "frame {i} append failed");

                if i >= 45 && i % 15 == 0 {
                    let kinds = mp4_kinds(&child_path);
                    if kinds.iter().any(|k| k == b"moov") && kinds.iter().any(|k| k == b"moof") {
                        fragment_flushed = true;
                        break;
                    }
                }
            }
            if !fragment_flushed {
                let deadline = Instant::now() + Duration::from_secs(2);
                while Instant::now() < deadline {
                    let kinds = mp4_kinds(&child_path);
                    if kinds.iter().any(|k| k == b"moov") && kinds.iter().any(|k| k == b"moof") {
                        fragment_flushed = true;
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(20));
                }
            }
            assert!(fragment_flushed, "조각 기록으로 finishWriting 전에도 moov+moof가 디스크에 기록되어야 한다");
            // finishWriting / cancelWriting 없이 그대로 유지한 채 부모의 SIGKILL을 기다린다.
            println!("READY");
            let _ = std::io::stdout().flush();
            loop {
                std::thread::sleep(Duration::from_secs(60));
            }
        }

        let dir = std::env::temp_dir().join(format!("shookshok-frag-play-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rec-1001.mp4");

        let exe = std::env::current_exe().expect("current_exe");
        let mut child = std::process::Command::new(exe)
            .args([
                "--exact",
                "recorder::tests::강제_종료로_중단된_녹화_파일도_조각_기록으로_실제_재생할_수_있다",
                "--nocapture",
            ])
            .env("SHOOKSHOK_MAC_FRAG_CHILD", &path)
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("spawn child");

        let stdout = child.stdout.take().expect("child stdout");
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            let mut line = String::new();
            while reader.read_line(&mut line).unwrap_or(0) > 0 {
                if line.trim() == "READY" {
                    let _ = tx.send(());
                    break;
                }
                line.clear();
            }
        });
        let ready = rx.recv_timeout(Duration::from_secs(10));
        if ready.is_err() {
            let _ = child.kill();
            let _ = child.wait();
            panic!("자식 프로세스가 10초 안에 조각 기록 준비(READY)를 알리지 못했습니다");
        }
        // 실제 프로세스 강제 종료(SIGKILL)
        child.kill().expect("SIGKILL child");
        let _ = child.wait();

        let leftovers = scan_leftovers(&dir, None);
        assert_eq!(leftovers.len(), 1, "강제 종료된 녹화 파일이 복구 대상으로 잡혀야 한다");
        assert!(leftovers[0].playable, "강제 종료된 조각 녹화 파일이 재생 가능으로 판정되어야 한다");

        let kinds = mp4_kinds(&path);
        assert!(
            kinds.iter().any(|k| k == b"moov") && kinds.iter().any(|k| k == b"moof"),
            "강제 종료 파일에 moov와 moof가 기록되어야 한다: {kinds:?}"
        );
        assert!(recording::mp4_playable(&kinds), "finishWriting 없이 강제 종료돼도 재생 가능해야 한다: {kinds:?}");

        // AVURLAsset + AVAssetReader로 실제 디코딩/재생 가능 여부를 확인한다.
        let url = NSURL::fileURLWithPath_isDirectory(&NSString::from_str(&path.to_string_lossy()), false);
        let url_asset = unsafe { AVURLAsset::URLAssetWithURL_options(&url, None) };
        let asset: Retained<AVAsset> = Retained::into_super(url_asset);
        assert!(unsafe { asset.isPlayable() }, "중단된 fMP4 파일이 AVURLAsset에서 isPlayable=true여야 한다");

        let media_video = unsafe { AVMediaTypeVideo }.expect("AVMediaTypeVideo");
        #[allow(deprecated)]
        let tracks = unsafe { asset.tracksWithMediaType(media_video) };
        assert!(!tracks.is_empty(), "비디오 트랙이 열려야 한다");
        let track = tracks.firstObject().unwrap();

        let reader = unsafe { AVAssetReader::assetReaderWithAsset_error(&asset) }.expect("AVAssetReader 생성 성공");
        let attrs = bgra_attrs();
        let track_output = unsafe { AVAssetReaderTrackOutput::assetReaderTrackOutputWithTrack_outputSettings(&track, Some(&attrs)) };
        let output: Retained<AVAssetReaderOutput> = Retained::into_super(track_output);
        unsafe { reader.addOutput(&output) };
        assert!(unsafe { reader.startReading() }, "AVAssetReader startReading 성공");
        let sample = unsafe { output.copyNextSampleBuffer() }.expect("중단된 녹화 파일에서 실제로 디코딩된 비디오 프레임을 1장 이상 읽을 수 있어야 한다");
        assert!(unsafe { sample.is_valid() }, "디코딩된 CMSampleBuffer가 유효해야 한다");
        unsafe { reader.cancelReading() };

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn 녹화_제외_병합은_타이머와_팝오버_식별자를_서로_덮어쓰지_않는다() {
        let mut excludes = RecorderExcludeState { timers: vec![30, 10], popover: Some(20), ..Default::default() };
        assert_eq!(excludes.ids(), vec![10, 20, 30]);
        excludes.timers = vec![10, 20];
        assert_eq!(excludes.ids(), vec![10, 20]);
        excludes.timers = vec![30, 10];
        excludes.popover = None;
        assert_eq!(excludes.ids(), vec![10, 30]);
    }

    #[test]
    fn 보관함_위젯은_다른_창의_녹화_제외가_해제되어도_남는다() {
        let mut excludes = RecorderExcludeState { timers: vec![30], popover: Some(20), clipboard: Some(10) };
        assert_eq!(excludes.ids(), vec![10, 20, 30]);
        assert!(excludes.require_clipboard_window([20, 30].into_iter()).is_err());
        assert!(excludes.require_clipboard_window([10].into_iter()).is_ok());
        excludes.timers.clear();
        excludes.popover = None;
        assert_eq!(excludes.ids(), vec![10]);
    }
}
