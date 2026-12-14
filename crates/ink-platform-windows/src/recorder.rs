//! F3 녹화 어댑터(단계 6.3·6.5, spikes-windows §2): windows-capture 없이 `windows` 0.62로
//! WGC(모니터·창 추적) → 우리 텍스처 링(자르기·창 크기 변화는 VideoProcessor로 줄여 가운데) → Media Foundation
//! `IMFSinkWriter`(D3D 관리자 + 하드웨어 변환, H.264 MP4).
//!
//! - WGC 프레임 풀 텍스처를 그대로 넘기지 않는다: `WriteSample`이 비동기라 풀이 그 텍스처를 다시 쓴다(함정 4) → 링에 복사.
//! - 비트레이트는 `MF_MT_AVG_BITRATE`만으로 안 지켜졌다(8 → 13~14 Mbps, 함정 3) → 인코더 속성(`CODECAPI_*`)을 함께 준다.
//! - 시작 1초 안 중지도 손상 0(R-REC-1): 프레임이 없으면 400 ms까지 첫 프레임을 기다리고, 그래도 없으면 검은 장면 한 장.
//! - 화면이 그대로면 WGC는 프레임을 주지 않는다 → 1초마다·멈출 때 마지막 장면을 다시 넣어 영상 길이 = 실제 길이.
//! - 임시 파일(`%TEMP%\shookshok\rec-<id>.mp4`) → 마무리 뒤 저장 폴더로 옮김(다른 드라이브면 복사 → 크기 확인 → 지움).
//! - 로그에 창 제목·파일 이름을 쓰지 않는다(R-LOG-1).

use crate::gpu::{self, Gpu};
use crate::microphone::{self, Microphone};
use crate::screen::{cloaked, frame_bounds};
use ink_app::{MicAccess, RecStartOpts, RecStats, Recorder, SavedFile, REC_ENCODER_FAILED, REC_MEDIA_FEATURE_PACK_MISSING, REC_WINDOW_CLOSED};
use ink_domain::geometry::PhysRect;
use ink_domain::naming;
use ink_domain::recording::{self, Leftover, RecTarget};
use std::ffi::c_void;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{channel, sync_channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};
use windows::core::{IInspectable, Interface, GUID, HSTRING};
use windows::Foundation::TypedEventHandler;
use windows::Graphics::Capture::{Direct3D11CaptureFrame, Direct3D11CaptureFramePool, GraphicsCaptureItem, GraphicsCaptureSession};
use windows::Graphics::DirectX::DirectXPixelFormat;
use windows::Graphics::SizeInt32;
use windows::Win32::Foundation::{E_ACCESSDENIED, HWND, POINT, RECT};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_RATIONAL, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};
use windows::Win32::System::WinRT::Direct3D11::IDirect3DDxgiInterfaceAccess;
use windows::Win32::System::WinRT::Graphics::Capture::IGraphicsCaptureItemInterop;
use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};
use windows_sys::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindow, IsWindowVisible};

/// 우리 텍스처 링 크기(spikes §2 함정 4).
const RING: usize = 8;
/// 캡처 풀에 쌓인 장면을 한 번에 처리하되 중지·마이크 확인을 굶기지 않는다.
const POOL_FRAMES: i32 = 3;
/// 고르기 화면(캡처 제외가 아닌 정지 화면·오버레이)을 숨긴 뒤 첫 프레임까지 최소 간격.
const SETTLE: Duration = Duration::from_millis(80);
/// 시작 1초 안 중지: 첫 프레임을 기다리는 최대 시간(시안 E §3).
const FIRST_FRAME_WAIT: Duration = Duration::from_millis(400);
/// 화면이 그대로일 때 마지막 장면을 다시 넣는 간격.
const REPEAT_EVERY: Duration = Duration::from_secs(1);
/// `start`가 캡처 준비(item·pool·session)를 기다리는 시간.
const START_TIMEOUT: Duration = Duration::from_secs(3);

fn hr(what: &str) -> impl Fn(windows::core::Error) -> String + '_ {
    move |e| format!("{what}: {:#010x}", e.code().0)
}

/// 두 시스템 DLL을 프로세스 수명 동안 잡아 둔다. 일부 기능만 설치된 PC에서도
/// 지연 가져오기 도우미가 없는 DLL을 열다 예외를 일으키기 전에 돌려보낸다.
pub(crate) fn require_media_foundation() -> Result<(), String> {
    use windows::core::w;
    use windows::Win32::Foundation::ERROR_MOD_NOT_FOUND;
    use windows::Win32::System::LibraryLoader::{LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

    // 성공과 모듈 부재만 캐시한다. 두 번째 DLL만 일시 실패해도 첫 참조를 다시 얻지 않는다.
    static AVAILABLE: Mutex<[Option<bool>; 2]> = Mutex::new([None; 2]);
    let mut available = AVAILABLE.lock().unwrap_or_else(|e| e.into_inner());
    for (cached, name) in available.iter_mut().zip([w!("mfplat.dll"), w!("mfreadwrite.dll")]) {
        if cached.is_none() {
            // SAFETY: 고정한 NUL 종료 이름, 검색 범위는 System32. 참조는 앱 종료 때 해제된다.
            *cached = Some(match unsafe { LoadLibraryExW(name, None, LOAD_LIBRARY_SEARCH_SYSTEM32) } {
                Ok(_) => true,
                Err(e) if e.code() == ERROR_MOD_NOT_FOUND.to_hresult() => false,
                Err(e) => return Err(hr("LoadLibraryExW")(e)),
            });
        }
        if *cached == Some(false) {
            return Err(REC_MEDIA_FEATURE_PACK_MISSING.into());
        }
    }
    Ok(())
}

fn ensure_once_ok(
    started: &Mutex<bool>,
    init: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    let mut guard = started.lock().unwrap_or_else(|e| e.into_inner());
    if *guard {
        return Ok(());
    }
    init()?;
    *guard = true;
    Ok(())
}

/// MF는 프로세스에 한 번 시작하고 끄지 않는다(시작 비용을 녹화마다 내지 않게).
fn ensure_mf() -> Result<(), String> {
    static MF_STARTED: Mutex<bool> = Mutex::new(false);
    require_media_foundation()?;
    ensure_once_ok(&MF_STARTED, || {
        // SAFETY: 프로세스 수명 동안 성공 시 한 번만 유지한다.
        unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL) }.map_err(hr("MFStartup"))
    })
}

/// 녹화 파일 크기 백그라운드 갱신 주기(메인 스레드 `Ink::lock()` 내부 `fs::metadata` I/O 제거).
const SIZE_POLL_EVERY: Duration = Duration::from_millis(500);

/// `prepare()`가 띄운 D3D11·하드웨어 MFT 예열 스레드 핸들(`start()` 진입 시 동시 초기화 경합 방지).
static WARM_HANDLE: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

fn wait_warm_up() {
    let handle = WARM_HANDLE.lock().unwrap_or_else(|e| e.into_inner()).take();
    if let Some(h) = handle {
        let _ = h.join();
    }
}

#[derive(Default)]
struct Shared {
    mic_active: AtomicBool,
    mic_denied: AtomicBool,
    paused: AtomicBool,
    elapsed_ticks: AtomicU64,
    bytes: AtomicU64,
    frames: AtomicU64,
    width: AtomicU32,
    height: AtomicU32,
    failure: Mutex<Option<String>>,
}

struct Live {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<Result<RecStats, String>>>,
    temp: PathBuf,
    window: Option<TrackedWindow>,
}

struct TrackedWindow {
    handle: u64,
    last: Option<Option<PhysRect>>,
}

impl TrackedWindow {
    fn take_rect(&mut self) -> Option<Option<PhysRect>> {
        let hwnd = self.handle as usize as *mut c_void;
        // WGC가 새 프레임을 보내지 않아도 현재 보임 상태와 물리 경계를 읽는다.
        let rect = if unsafe { IsWindowVisible(hwnd) != 0 && IsIconic(hwnd) == 0 } && !cloaked(hwnd) {
            frame_bounds(hwnd)
                .map(|r| PhysRect::from_edges(r.left, r.top, r.right, r.bottom))
                .filter(|r| !r.is_empty())
        } else {
            None
        };
        if self.last == Some(rect) {
            return None;
        }
        self.last = Some(rect);
        Some(rect)
    }
}

struct DrainingEntry {
    handle: std::thread::JoinHandle<Result<RecStats, String>>,
    temp: PathBuf,
    shared: Arc<Shared>,
}

/// `Recorder` 구현(Windows). `temp_dir` = `%TEMP%\shookshok`, `default_folder` = 저장 폴더가 비었을 때(사진\shookshok).
pub struct WinRecorder {
    temp_dir: PathBuf,
    default_folder: PathBuf,
    live: Option<Live>,
    shared: Arc<Shared>,
    /// 시작 타임아웃(`start` 실패)으로 분리된 백그라운드 녹화 스레드·임시 파일·공유 상태 회수 풀(`CAP-15`).
    draining: Vec<DrainingEntry>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DrainedTempAction {
    KeepForRecovery,
    Delete,
}

fn decide_drained_temp_action(
    joined_frames: Option<u64>,
    shared_frames: u64,
    file_bytes: u64,
    playable: bool,
) -> DrainedTempAction {
    if file_bytes == 0 {
        return DrainedTempAction::Delete;
    }
    let recorded_frames = joined_frames.unwrap_or(0).max(shared_frames);
    if recorded_frames > 0 || playable {
        DrainedTempAction::KeepForRecovery
    } else {
        DrainedTempAction::Delete
    }
}

fn reap_drained_temp(
    join_result: std::thread::Result<Result<RecStats, String>>,
    shared_frames: u64,
    temp: &Path,
) -> DrainedTempAction {
    let joined_frames = join_result.ok().and_then(|r| r.ok()).map(|s| s.frames);
    let file_bytes = std::fs::metadata(temp).map(|m| m.len()).unwrap_or(0);
    let playable = file_bytes > 0 && recording::mp4_playable(&mp4_kinds(temp));
    let action = decide_drained_temp_action(joined_frames, shared_frames, file_bytes, playable);
    if action == DrainedTempAction::Delete {
        let _ = std::fs::remove_file(temp);
    }
    action
}

impl WinRecorder {
    pub fn new(temp_dir: PathBuf, default_folder: PathBuf) -> Self {
        WinRecorder { temp_dir, default_folder, live: None, shared: Arc::new(Shared::default()), draining: Vec::new() }
    }

    fn drain_timed_out(&mut self, wait_briefly: bool) {
        if self.draining.is_empty() {
            return;
        }
        if wait_briefly {
            let deadline = Instant::now() + Duration::from_millis(250);
            while self.draining.iter().any(|entry| !entry.handle.is_finished()) && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        let pool = std::mem::take(&mut self.draining);
        for entry in pool {
            if entry.handle.is_finished() || !wait_briefly {
                let _ = reap_drained_temp(
                    entry.handle.join(),
                    entry.shared.frames.load(Ordering::Acquire),
                    &entry.temp,
                );
            } else {
                self.draining.push(entry);
            }
        }
    }

    /// 녹화 스레드가 다음 장면에서 영상·마이크를 함께 정지하거나 재개한다.
    pub fn set_paused(&self, paused: bool) {
        self.shared.paused.store(paused, Ordering::Release);
    }

    fn halt(&mut self) -> Option<(PathBuf, Result<RecStats, String>)> {
        let mut live = self.live.take()?;
        live.stop.store(true, Ordering::SeqCst);
        let r = match live.thread.take() {
            Some(t) => t.join().unwrap_or_else(|_| Err("recorder thread panicked".into())),
            None => Err("recorder thread missing".into()),
        };
        Some((live.temp, r))
    }
}

struct RoGuard(bool);

impl RoGuard {
    fn enter() -> Self {
        // S_OK/S_FALSE(Ok(()))일 때만 해제하고 RPC_E_CHANGED_MODE 등은 건드리지 않는다.
        // SAFETY: 이 스레드의 WinRT 아파트를 연다.
        Self(unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.is_ok())
    }
}

impl Drop for RoGuard {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: `enter`에서 직접 연 WinRT 아파트만 닫는다.
            unsafe { RoUninitialize() };
        }
    }
}

impl Recorder for WinRecorder {
    fn mic_supported(&self) -> bool {
        true
    }

    fn mic_access(&self) -> MicAccess {
        microphone::access()
    }

    fn mic_start_denied(&self) -> bool {
        self.live.is_some() && self.shared.mic_denied.load(Ordering::Acquire)
    }

    fn mic_active(&self) -> Option<bool> {
        self.live.as_ref().map(|_| self.shared.mic_active.load(Ordering::Acquire))
    }

    fn audio_inputs(&self) -> Vec<(String, String)> {
        microphone::list_input_devices()
    }

    /// F3 고르기 중: MF·장치·하드웨어 인코더를 미리 깨운다(준비 0.35~0.7 s를 숨김, 함정 6).
    fn prepare(&mut self) {
        static WARMED: AtomicBool = AtomicBool::new(false);
        if WARMED.swap(true, Ordering::SeqCst) {
            return;
        }
        let dir = self.temp_dir.clone();
        if let Ok(handle) = std::thread::Builder::new().name("shookshok-rec-warm".into()).spawn(move || {
            let t = Instant::now();
            let _ro = RoGuard::enter();
            let warm = || -> Result<(), String> {
                ensure_mf()?;
                let gpu = gpu::shared()?;
                std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                cleanup_stale_warm_files(&dir, std::process::id());
                let path = dir.join(format!("warm-{}.mp4", std::process::id()));
                // 싱크 라이터 + 입력 형식까지(인코더 MFT를 실제로 띄움) 만들고 바로 버린다
                let r = Encoder::open(&gpu, &path, 1920, 1080, 30, recording::bitrate(1920, 1080, 30), Tracks::Warm).map(drop);
                let _ = std::fs::remove_file(&path);
                r
            };
            match warm() {
                Ok(()) => log::info!("recorder warmed in {:.0} ms", t.elapsed().as_secs_f64() * 1000.0),
                Err(e) => log::info!("recorder warm-up failed: {e}"),
            }
        }) {
            *WARM_HANDLE.lock().unwrap_or_else(|e| e.into_inner()) = Some(handle);
        }
    }

    fn start(&mut self, opts: RecStartOpts) -> Result<(), String> {
        if self.live.is_some() {
            return Err("already recording".into());
        }
        require_media_foundation()?;
        wait_warm_up();
        self.drain_timed_out(true);
        if let Some(dir) = opts.temp_path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("temp dir: {e}"))?;
        }
        let shared = Arc::new(Shared::default());
        self.shared = shared.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let (ready_tx, ready_rx) = channel();
        let temp = opts.temp_path.clone();
        let window = match &opts.target {
            RecTarget::Window { handle, .. } => Some(TrackedWindow { handle: *handle, last: None }),
            _ => None,
        };
        let (stop2, shared2) = (stop.clone(), shared.clone());
        let timeout = if opts.mic_device.is_some() { Duration::from_secs(10) } else { START_TIMEOUT };
        let thread = std::thread::Builder::new().name("shookshok-rec".into()).spawn(move || run(opts, stop2, shared2, ready_tx)).map_err(|e| e.to_string())?;
        match ready_rx.recv_timeout(timeout) {
            Ok(Ok(())) => {
                self.live = Some(Live { stop, thread: Some(thread), temp, window });
                Ok(())
            }
            Ok(Err(e)) => {
                let _ = thread.join();
                Err(e)
            }
            Err(_) => {
                stop.store(true, Ordering::SeqCst);
                self.draining.push(DrainingEntry { handle: thread, temp, shared });
                self.drain_timed_out(true);
                Err("capture did not start in time".into())
            }
        }
    }

    fn stats(&self) -> RecStats {
        let s = &self.shared;
        let elapsed_ms = s.elapsed_ticks.load(Ordering::Relaxed) / 10_000;
        let bytes = if self.live.is_some() { s.bytes.load(Ordering::Relaxed) } else { 0 };
        RecStats { elapsed_ms, bytes, frames: s.frames.load(Ordering::Relaxed), width: s.width.load(Ordering::Relaxed), height: s.height.load(Ordering::Relaxed) }
    }

    fn stop(&mut self) -> Result<RecStats, String> {
        let (temp, r) = self.halt().ok_or("not recording")?;
        let mut stats = r?;
        stats.bytes = std::fs::metadata(&temp).map(|m| m.len()).unwrap_or(0);
        Ok(stats)
    }

    fn abort(&mut self) {
        if let Some((temp, _)) = self.halt() {
            let _ = std::fs::remove_file(&temp);
        }
    }

    fn reset_preserving_temp(&mut self) {
        let _ = self.halt();
        self.shared = Arc::new(Shared::default());
    }

    fn take_failure(&mut self) -> Option<String> {
        self.shared.failure.lock().unwrap_or_else(|e| e.into_inner()).take()
    }

    fn take_window_rect(&mut self) -> Option<Option<PhysRect>> {
        self.live.as_mut()?.window.as_mut()?.take_rect()
    }

    fn temp_dir(&self) -> Option<PathBuf> {
        Some(self.temp_dir.clone())
    }

    fn leftovers(&self) -> Vec<Leftover> {
        let mut excluded: Vec<PathBuf> = self.draining.iter().map(|entry| entry.temp.clone()).collect();
        if let Some(l) = &self.live {
            excluded.push(l.temp.clone());
        }
        scan_leftovers_excluding(&self.temp_dir, &excluded)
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

impl Drop for WinRecorder {
    fn drop(&mut self) {
        // 앱이 끝날 때 녹화 중이면 정상 마무리(임시 파일은 다음 시작 때 복구 제안)
        let _ = self.halt();
        wait_warm_up();
        self.drain_timed_out(false);
    }
}

// ───────────── 녹화 스레드 ─────────────

fn classify_runtime_failure(frames_written: u64, err: &str) -> String {
    if frames_written == 0 {
        format!("{REC_ENCODER_FAILED}: {err}")
    } else {
        format!("recording failed after {frames_written} frames: {err}")
    }
}

fn run(opts: RecStartOpts, stop: Arc<AtomicBool>, shared: Arc<Shared>, ready: Sender<Result<(), String>>) -> Result<RecStats, String> {
    let _ro = RoGuard::enter();
    let began = Instant::now();
    let src = match Source::open(&opts) {
        Ok(s) => s,
        Err(e) => {
            let _ = ready.send(Err(e.clone()));
            return Err(e);
        }
    };
    // 마이크를 요청한 경우에만 장치와 AAC 스트림의 실제 시작 결과를 기다린다.
    let ready = if opts.mic_device.is_some() {
        Some(ready)
    } else {
        let _ = ready.send(Ok(()));
        None
    };
    let result = record(&opts, &src, &stop, &shared, began, ready.as_ref());
    src.close();
    if let Err(e) = &result {
        if let Some(ready) = ready {
            let _ = ready.send(Err(e.clone()));
        }
        let mut f = shared.failure.lock().unwrap_or_else(|e| e.into_inner());
        if f.is_none() && !stop.load(Ordering::SeqCst) {
            let frames_written = shared.frames.load(Ordering::Acquire);
            *f = Some(classify_runtime_failure(frames_written, e));
        }
    }
    result
}

/// WGC 쪽: 항목·풀·세션 + 창 닫힘·프레임 도착 신호.
struct Source {
    gpu: Arc<Gpu>,
    item: GraphicsCaptureItem,
    closed_token: i64,
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    closed: Arc<AtomicBool>,
    arrived: Receiver<()>,
    size: SizeInt32,
    /// 모니터·범위 녹화: 모니터 텍스처에서 자를 상자(x, y, w, h). 창 추적이면 `None`
    crop: Option<(u32, u32, u32, u32)>,
    /// 영상 크기(짝수)
    video: (u32, u32),
    closed_once: AtomicBool,
}

impl Source {
    fn open(opts: &RecStartOpts) -> Result<Source, String> {
        let gpu = gpu::shared()?;
        if !gpu.video {
            return Err("d3d11 device has no video support".into());
        }
        ensure_mf()?;
        let interop = windows::core::factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>().map_err(hr("interop"))?;
        let (item, crop): (GraphicsCaptureItem, Option<PhysBox>) = match &opts.target {
            RecTarget::Window { handle, .. } => {
                // SAFETY: 창 핸들 하나로 캡처 항목(창이 사라졌으면 오류).
                let item = unsafe { interop.CreateForWindow(HWND(*handle as usize as *mut c_void)) }.map_err(hr("CreateForWindow"))?;
                (item, None)
            }
            RecTarget::Monitor { rect, .. } | RecTarget::Region { rect, .. } => {
                let center = POINT { x: rect.x + rect.w / 2, y: rect.y + rect.h / 2 };
                // SAFETY: 읽기 전용 질의, 구조체 크기를 채운다.
                let (hmon, origin) = unsafe {
                    let hmon = MonitorFromPoint(center, MONITOR_DEFAULTTONEAREST);
                    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
                    let _ = GetMonitorInfoW(hmon, &mut mi);
                    (hmon, (mi.rcMonitor.left, mi.rcMonitor.top))
                };
                // SAFETY: 모니터 핸들 하나로 캡처 항목.
                let item = unsafe { interop.CreateForMonitor(hmon) }.map_err(hr("CreateForMonitor"))?;
                (item, Some(PhysBox { x: rect.x - origin.0, y: rect.y - origin.1, w: rect.w, h: rect.h }))
            }
        };
        let size = item.Size().map_err(hr("Size"))?;
        let (crop, base_video) = match crop {
            Some(b) => {
                let Some((x, y, w, h)) = recording::monitor_crop_rect(
                    PhysRect::new(b.x, b.y, b.w, b.h),
                    size.Width.max(0) as u32,
                    size.Height.max(0) as u32,
                ) else {
                    return Err("capture area too small".into());
                };
                (Some((x, y, w, h)), (w, h))
            }
            None => (None, recording::even_size(size.Width.max(0) as u32, size.Height.max(0) as u32)),
        };
        if base_video.0 < 16 || base_video.1 < 16 {
            return Err("capture area too small".into());
        }
        let video = if opts.video_size.0 >= 16 && opts.video_size.1 >= 16 {
            (
                (opts.video_size.0 & !1).min(base_video.0).max(16),
                (opts.video_size.1 & !1).min(base_video.1).max(16),
            )
        } else {
            base_video
        };
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&gpu.winrt, DirectXPixelFormat::B8G8R8A8UIntNormalized, POOL_FRAMES, size).map_err(hr("FramePool"))?;
        let session = pool.CreateCaptureSession(&item).map_err(hr("Session"))?;
        let _ = session.SetIsBorderRequired(false);
        let _ = session.SetIsCursorCaptureEnabled(opts.capture_cursor);
        // 합성 시각이 조금 앞당겨진 원본 장면까지 WGC가 거르지 않게 반 주기의 여유를 둔다.
        let _ = session.SetMinUpdateInterval(windows::Foundation::TimeSpan { Duration: 5_000_000 / opts.fps.max(1) as i64 });
        let closed = Arc::new(AtomicBool::new(false));
        let flag = closed.clone();
        let closed_token = item.Closed(&TypedEventHandler::<GraphicsCaptureItem, IInspectable>::new(move |_, _| {
            flag.store(true, Ordering::SeqCst);
            Ok(())
        })).map_err(hr("GraphicsCaptureItem::Closed"))?;
        let (tx, arrived) = sync_channel::<()>(1);
        pool.FrameArrived(&TypedEventHandler::<Direct3D11CaptureFramePool, IInspectable>::new(move |_, _| {
            let _ = tx.try_send(());
            Ok(())
        })).map_err(hr("FrameArrived"))?;
        Ok(Source { gpu, item, closed_token, pool, session, closed, arrived, size, crop, video, closed_once: AtomicBool::new(false) })
    }

    fn close(&self) {
        if self.closed_once.swap(true, Ordering::AcqRel) {
            return;
        }
        let _ = self.item.RemoveClosed(self.closed_token);
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        self.close();
    }
}

#[derive(Clone, Copy)]
struct PhysBox {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

fn frame_texture(f: &Direct3D11CaptureFrame) -> Result<ID3D11Texture2D, String> {
    let surface = f.Surface().map_err(hr("Surface"))?;
    let access: IDirect3DDxgiInterfaceAccess = surface.cast().map_err(hr("cast"))?;
    // SAFETY: 프레임이 살아 있는 동안 그 텍스처를 빌린다.
    unsafe { access.GetInterface() }.map_err(hr("GetInterface"))
}

struct Qpc(i64);

/// 합성 시각의 흔들림은 반 주기까지 흡수한다. 출력 시각도 같은 격자에 놓아
/// 인코더가 약간 늦게 도착한 장면 자리에 직전 장면을 다시 넣지 않게 한다.
fn frame_time(ts: i64, period: i64, next: &mut Option<i64>) -> Option<i64> {
    let due = next.unwrap_or(ts);
    if ts + period / 2 < due {
        return None;
    }
    let skipped = (ts - due).max(0) / period;
    let output = due + skipped * period;
    *next = Some(output + period);
    Some(output)
}

/// QPC 원점과 현재 녹화 구간. 정지 중 밀린 장면·소리는 재개 뒤에도 버린다.
#[derive(Clone, Copy)]
pub(crate) struct Timeline {
    origin: i64,
    since: i64,
    paused_at: Option<i64>,
}

impl Timeline {
    pub(crate) fn new(origin: i64) -> Self {
        Self { origin, since: origin, paused_at: None }
    }

    fn update(&mut self, now: i64, paused: bool) {
        match (paused, self.paused_at) {
            (true, None) => self.paused_at = Some(now),
            (false, Some(at)) => {
                self.origin += now - at;
                self.since = now;
                self.paused_at = None;
            }
            _ => {}
        }
    }

    fn elapsed(&self, now: i64) -> i64 {
        self.paused_at.unwrap_or(now) - self.origin
    }

    pub(crate) fn sample(&self, qpc: i64) -> Option<i64> {
        (self.paused_at.is_none() && qpc >= self.since).then(|| qpc - self.origin)
    }
}

impl Qpc {
    fn new() -> Result<Self, String> {
        let mut hz = 0;
        unsafe { QueryPerformanceFrequency(&mut hz) }.map_err(hr("QueryPerformanceFrequency"))?;
        Ok(Self(hz))
    }

    fn now(&self) -> Result<i64, String> {
        let mut count = 0;
        unsafe { QueryPerformanceCounter(&mut count) }.map_err(hr("QueryPerformanceCounter"))?;
        Ok((i128::from(count) * 10_000_000 / i128::from(self.0)) as i64)
    }
}

fn record(opts: &RecStartOpts, src: &Source, stop: &AtomicBool, shared: &Shared, began: Instant, ready: Option<&Sender<Result<(), String>>>) -> Result<RecStats, String> {
    let (vw, vh) = src.video;
    let t = Instant::now();
    let open = |tracks| Encoder::open(&src.gpu, &opts.temp_path, vw, vh, opts.fps, opts.bitrate, tracks);
    // 장치를 실제로 열거나 시작할 때 비로소 드러나는 권한 거부도 안내 섬으로 전달한다.
    let mut mic = opts.mic_device.as_deref().and_then(|id| {
        let input = Microphone::open(id).and_then(|input| {
            input.start()?;
            Ok(input)
        });
        if input.as_ref().is_err_and(|e| e.code() == E_ACCESSDENIED) {
            shared.mic_denied.store(true, Ordering::Release);
        }
        input.ok()
    });
    let (enc, keep_mic) = open_encoder_tracks(mic.is_some(), open)?;
    if !keep_mic {
        mic = None;
    }
    log::info!("encoder ready in {:.0} ms ({vw}x{vh} {}fps, {} kbps)", t.elapsed().as_secs_f64() * 1000.0, opts.fps, opts.bitrate / 1000);
    shared.width.store(vw, Ordering::Relaxed);
    shared.height.store(vh, Ordering::Relaxed);
    let ring = Ring::new(&src.gpu, vw, vh)?;
    let mut fit = Fitter::default();
    let clock = Qpc::new()?;
    shared.mic_active.store(mic.is_some(), Ordering::Release);
    if let Some(ready) = ready {
        ready.send(Ok(())).map_err(|_| "녹화 시작 대기가 끝났어요".to_owned())?;
    }
    if let Some(left) = SETTLE.checked_sub(began.elapsed()) {
        std::thread::sleep(left);
    }
    let mut timeline = Timeline::new(clock.now()?);
    src.session.StartCapture().map_err(hr("StartCapture"))?;
    let dur = 10_000_000i64 / opts.fps.max(1) as i64;
    let mut size = src.size;
    let mut slot = 0usize;
    let mut last: Option<(usize, i64, Instant)> = None;
    let mut last_bytes_poll = Instant::now();
    let mut frames = 0u64;
    let mut next = None;
    let mut last_size_poll: Option<Instant> = None;
    let (mut received, mut skipped, mut queued, mut slow_writes) = (0u64, 0u64, 0u64, 0u64);
    let write = |slot: usize, ts: i64, last: &mut Option<(usize, i64, Instant)>, frames: &mut u64| -> Result<(), String> {
        // 표본 시각은 늘 앞으로만
        let ts = last.map_or(ts, |(_, l, _)| ts.max(l + 1));
        enc.write(&ring.tex[slot], ts, dur)?;
        *last = Some((slot, ts, Instant::now()));
        *frames += 1;
        shared.frames.store(*frames, Ordering::Release);
        Ok(())
    };

    let mut grab = |f: Direct3D11CaptureFrame, slot: usize, size: &mut SizeInt32| -> Result<(), String> {
        let cs = f.ContentSize().map_err(hr("ContentSize"))?;
        let tex = frame_texture(&f)?;
        fit.copy(&src.gpu, &ring, slot, &tex, src.crop, (cs.Width.max(0) as u32, cs.Height.max(0) as u32), opts.fps);
        let _ = f.Close();
        // 창 크기가 바뀌면 풀도 따라간다(영상 크기는 그대로, 줄여서 가운데)
        if src.crop.is_none() && (cs.Width, cs.Height) != (size.Width, size.Height) && cs.Width > 0 && cs.Height > 0 {
            *size = cs;
            let _ = src.pool.Recreate(&src.gpu.winrt, DirectXPixelFormat::B8G8R8A8UIntNormalized, POOL_FRAMES, cs);
        }
        Ok(())
    };

    while !stop.load(Ordering::SeqCst) {
        // 창을 닫은 뒤 WGC 알림이 늦어져도 마이크가 계속 녹음되지 않게 한다.
        let gone = matches!(opts.target, RecTarget::Window { handle, .. } if unsafe { IsWindow(handle as usize as *mut c_void) == 0 });
        if gone || src.closed.load(Ordering::SeqCst) {
            *shared.failure.lock().unwrap_or_else(|e| e.into_inner()) = Some(REC_WINDOW_CLOSED.into());
            break;
        }
        let _ = src.arrived.recv_timeout(Duration::from_millis(if mic.is_some() { 15 } else { 100 }));
        let now = clock.now()?;
        let paused = shared.paused.load(Ordering::Acquire);
        let changed = timeline.paused_at.is_some() != paused;
        timeline.update(now, paused);
        shared.elapsed_ticks.store(timeline.elapsed(now) as u64, Ordering::Relaxed);
        if last_size_poll.map_or(true, |t| t.elapsed() >= SIZE_POLL_EVERY) {
            let cur_bytes = std::fs::metadata(&opts.temp_path).map(|m| m.len()).unwrap_or(0);
            shared.bytes.store(cur_bytes, Ordering::Relaxed);
            last_size_poll = Some(Instant::now());
        }
        if let (Some(input), Some(stream)) = (&mut mic, enc.audio_stream) {
            let result = if changed && paused {
                input.pause()
            } else if changed {
                input.start()
            } else if paused {
                Ok(())
            } else {
                input.drain(&enc.writer, stream, timeline, now)
            };
            if result.is_err() {
                input.stop();
                mic = None;
                shared.mic_active.store(false, Ordering::Release);
                unsafe {
                    let _ = enc.writer.NotifyEndOfSegment(stream);
                }
            }
        }
        // 도착 신호는 합쳐져도 풀에서는 오래된 장면부터 가져온다.
        for index in 0..POOL_FRAMES {
            let Ok(frame) = src.pool.TryGetNextFrame() else { break };
            received += 1;
            queued += u64::from(index > 0);
            let Some(ts) = timeline.sample(frame.SystemRelativeTime().map(|t| t.Duration).unwrap_or(now)) else {
                let _ = frame.Close();
                continue;
            };
            let Some(output) = frame_time(ts, dur, &mut next) else {
                skipped += 1;
                let _ = frame.Close();
                continue;
            };
            grab(frame, slot, &mut size)?;
            let began_write = Instant::now();
            write(slot, output, &mut last, &mut frames)?;
            slow_writes += u64::from(began_write.elapsed().as_nanos() >= dur as u128 * 100);
            slot = (slot + 1) % RING;
        }
        if !paused {
            if let Some((s, _, at)) = last {
                if at.elapsed() >= REPEAT_EVERY {
                    write(s, timeline.elapsed(now), &mut last, &mut frames)?;
                }
            }
        }
        if last_bytes_poll.elapsed() >= REPEAT_EVERY {
            last_bytes_poll = Instant::now();
            if let Ok(m) = std::fs::metadata(&opts.temp_path) {
                shared.bytes.store(m.len(), Ordering::Relaxed);
            }
        }
    }

    let end = clock.now()?;
    let elapsed = timeline.elapsed(end);
    if let (Some(input), Some(stream)) = (&mut mic, enc.audio_stream) {
        input.stop();
        if timeline.paused_at.is_none() {
            let _ = input.drain(&enc.writer, stream, timeline, end);
        }
    }
    // 시작 1초 안 중지: 첫 프레임을 조금 기다리고, 없으면 검은 장면(링은 검정으로 시작)
    if frames == 0 {
        let deadline = Instant::now() + FIRST_FRAME_WAIT;
        while timeline.paused_at.is_none() && Instant::now() < deadline {
            if let Ok(f) = src.pool.TryGetNextFrame() {
                grab(f, 0, &mut size)?;
                break;
            }
            let _ = src.arrived.recv_timeout(Duration::from_millis(20));
        }
        write(0, 0, &mut last, &mut frames)?;
    }
    // 끝 장면을 멈춘 순간에 한 번 더 — 정지 화면이 길었어도 영상 길이 = 실제 길이
    if let Some((s, _, _)) = last {
        write(s, elapsed, &mut last, &mut frames)?;
    }
    enc.finalize()?;
    let final_bytes = std::fs::metadata(&opts.temp_path).map(|m| m.len()).unwrap_or(0);
    shared.bytes.store(final_bytes, Ordering::Relaxed);
    log::debug!("녹화 장면 수신 {received}장, 같은 주기로 제외 {skipped}장, 대기열 추가 수신 {queued}장, 한 주기 이상 인코더 대기 {slow_writes}회");
    Ok(RecStats { elapsed_ms: elapsed as u64 / 10_000, bytes: final_bytes, frames, width: vw, height: vh })
}

// ───────────── 텍스처 링 · 맞춤 ─────────────

pub(crate) struct Ring {
    pub(crate) tex: Vec<ID3D11Texture2D>,
    rtv: Vec<ID3D11RenderTargetView>,
    w: u32,
    h: u32,
}

impl Ring {
    /// 검정으로 채운 BGRA 텍스처 `RING`장(렌더 대상 — 지우기·VideoProcessor 출력).
    pub(crate) fn new(gpu: &Gpu, w: u32, h: u32) -> Result<Ring, String> {
        Self::with_pixels(gpu, w, h, &[])
    }

    /// 시험용: 장마다 처음 화소(없으면 검정).
    pub(crate) fn with_pixels(gpu: &Gpu, w: u32, h: u32, pixels: &[Vec<u8>]) -> Result<Ring, String> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let black: Vec<u8> = (0..w as usize * h as usize).flat_map(|_| [0u8, 0, 0, 255]).collect();
        let (mut tex, mut rtv) = (Vec::new(), Vec::new());
        let n = RING.max(pixels.len());
        for i in 0..n {
            let px = pixels.get(i).map(|p| p.as_slice()).unwrap_or(&black);
            let init = D3D11_SUBRESOURCE_DATA { pSysMem: px.as_ptr() as *const c_void, SysMemPitch: w * 4, SysMemSlicePitch: 0 };
            let mut t = None;
            let mut v = None;
            // SAFETY: 설명·처음 화소(w×h×4)를 넘겨 텍스처와 그 렌더 대상 보기를 만든다.
            unsafe {
                gpu.device.CreateTexture2D(&desc, Some(&init), Some(&mut t)).map_err(hr("ring texture"))?;
                let t = t.ok_or("ring texture missing")?;
                gpu.device.CreateRenderTargetView(&t, None, Some(&mut v)).map_err(hr("ring view"))?;
                tex.push(t);
                rtv.push(v.ok_or("ring view missing")?);
            }
        }
        Ok(Ring { tex, rtv, w, h })
    }
}

/// 프레임 → 링 한 장: 1:1 크기면 복사, 다르면 VideoProcessor(또는 CPU 영역 평균 폴백)로 줄여 가운데(검은 바탕).
#[derive(Default)]
struct Fitter {
    scaler: Option<Scaler>,
    staging: Option<(ID3D11Texture2D, u32, u32, windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT)>,
    /// VideoProcessor가 안 되면(드라이버) CPU 영역 축소로 — 한 번만 알린다
    no_scaler: bool,
}

impl Fitter {
    #[allow(clippy::too_many_arguments)]
    fn copy(&mut self, gpu: &Gpu, ring: &Ring, slot: usize, src: &ID3D11Texture2D, crop: Option<(u32, u32, u32, u32)>, content: (u32, u32), fps: u32) {
        let (vw, vh) = (ring.w, ring.h);
        let mut sd = D3D11_TEXTURE2D_DESC::default();
        // SAFETY: 출력 구조체 하나.
        unsafe { src.GetDesc(&mut sd) };
        let (cw, ch) = (content.0.min(sd.Width), content.1.min(sd.Height));
        let (sx, sy, sw, sh) = match crop {
            Some((x, y, w, h)) => (
                x.min(sd.Width),
                y.min(sd.Height),
                w.min(sd.Width.saturating_sub(x)),
                h.min(sd.Height.saturating_sub(y)),
            ),
            None => (0, 0, cw, ch),
        };
        if sw == 0 || sh == 0 {
            return;
        }
        let dst = &ring.tex[slot];
        let boxed = |x: u32, y: u32, w: u32, h: u32| D3D11_BOX { left: x, top: y, front: 0, right: x + w, bottom: y + h, back: 1 };
        // SAFETY: 두 텍스처 모두 같은 장치·같은 형식, 상자는 원본 안으로 가뒀다.
        unsafe {
            // 짝수로 내린 1 px 차이 이하일 때만 직행 복사(`B-01`: maxResolution 축소는 반드시 스케일러 경유).
            if sw >= vw && sh >= vh && sw - vw <= 1 && sh - vh <= 1 {
                gpu.context.CopySubresourceRegion(dst, 0, 0, 0, 0, src, 0, Some(&boxed(sx, sy, vw, vh)));
                return;
            }
            let fit = recording::fit_inside(sw, sh, vw, vh);
            if fit.w <= 0 || fit.h <= 0 {
                return;
            }
            if !self.no_scaler {
                let scaler_ready = self.scaler_for(gpu, (sd.Width, sd.Height), (vw, vh), fps);
                if scaler_ready.is_ok() {
                    gpu.context.ClearRenderTargetView(&ring.rtv[slot], &[0.0, 0.0, 0.0, 1.0]);
                }
                let ok = scaler_ready.and_then(|s| s.blt(src, (sx, sy, sw, sh), dst, fit));
                match ok {
                    Ok(()) => return,
                    Err(e) => {
                        log::info!("video processor unavailable ({e}), using CPU downscale fallback");
                        self.no_scaler = true;
                    }
                }
            }
            self.cpu_downscale_copy(gpu, src, &sd, (sx, sy, sw, sh), dst, &ring.rtv[slot], fit);
        }
    }

    /// GPU VideoProcessor 폴백: 좌상단만 자르지 않고 전체 선택 범위를 CPU 영역 평균으로 축소한다(`B-01`).
    #[allow(clippy::too_many_arguments)]
    fn cpu_downscale_copy(
        &mut self,
        gpu: &Gpu,
        src: &ID3D11Texture2D,
        sd: &D3D11_TEXTURE2D_DESC,
        src_rect: (u32, u32, u32, u32),
        dst: &ID3D11Texture2D,
        rtv: &ID3D11RenderTargetView,
        fit: ink_domain::geometry::PhysRect,
    ) {
        let (sx, sy, sw, sh) = src_rect;
        let need_new = self.staging.as_ref().map_or(true, |(_, w, h, fmt)| *w != sw || *h != sh || *fmt != sd.Format);
        if need_new {
            let desc = D3D11_TEXTURE2D_DESC {
                Width: sw,
                Height: sh,
                MipLevels: 1,
                ArraySize: 1,
                Format: sd.Format,
                SampleDesc: sd.SampleDesc,
                Usage: D3D11_USAGE_STAGING,
                BindFlags: 0,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                MiscFlags: 0,
            };
            let mut tex = None;
            if let Err(e) = unsafe { gpu.device.CreateTexture2D(&desc, None, Some(&mut tex)) } {
                log::warn!("recorder staging CreateTexture2D failed: {e}");
                return;
            }
            let Some(tex) = tex else { return };
            self.staging = Some((tex, sw, sh, sd.Format));
        }
        let Some((staging, _, _, _)) = self.staging.as_ref() else { return };
        let src_box = D3D11_BOX { left: sx, top: sy, front: 0, right: sx + sw, bottom: sy + sh, back: 1 };
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        // SAFETY: staging 크기는 (sw, sh)로 src_box와 정확히 같고, Map/Unmap은 같은 함수 안에서 짝을 이룬다.
        // 마지막 행은 row_pitch 패딩 없이 sw*4만 유효할 수 있으므로 (sh-1)*row_pitch + sw*4까지만 참조한다.
        unsafe {
            gpu.context.CopySubresourceRegion(staging, 0, 0, 0, 0, src, 0, Some(&src_box));
            if let Err(e) = gpu.context.Map(staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped)) {
                log::warn!("recorder staging Map failed: {e}");
                return;
            }
            let row_pitch = mapped.RowPitch as usize;
            let total = row_pitch
                .saturating_mul((sh as usize).saturating_sub(1))
                .saturating_add((sw as usize).saturating_mul(4));
            let slice = if mapped.pData.is_null() || total == 0 {
                Vec::new()
            } else {
                let raw = std::slice::from_raw_parts(mapped.pData as *const u8, total);
                ink_domain::image::downscale_opaque_bgra(sw, sh, mapped.RowPitch, raw, (0, 0, sw, sh), fit.w as u32, fit.h as u32)
            };
            gpu.context.Unmap(staging, 0);
            if slice.is_empty() {
                return;
            }
            gpu.context.ClearRenderTargetView(rtv, &[0.0, 0.0, 0.0, 1.0]);
            let dst_box = D3D11_BOX {
                left: fit.x as u32,
                top: fit.y as u32,
                front: 0,
                right: (fit.x + fit.w) as u32,
                bottom: (fit.y + fit.h) as u32,
                back: 1,
            };
            gpu.context.UpdateSubresource(dst, 0, Some(&dst_box), slice.as_ptr() as *const c_void, fit.w as u32 * 4, 0);
        }
    }

    fn scaler_for(&mut self, gpu: &Gpu, input: (u32, u32), output: (u32, u32), fps: u32) -> Result<&Scaler, String> {
        if self.scaler.as_ref().map(|s| (s.input, s.output)) != Some((input, output)) {
            self.scaler = Some(Scaler::new(gpu, input, output, fps)?);
        }
        self.scaler.as_ref().ok_or_else(|| "scaler missing".to_string())
    }
}

/// D3D11 VideoProcessor(BGRA → BGRA 크기 바꾸기, GPU).
struct Scaler {
    vdev: ID3D11VideoDevice,
    vctx: ID3D11VideoContext,
    en: ID3D11VideoProcessorEnumerator,
    vp: ID3D11VideoProcessor,
    input: (u32, u32),
    output: (u32, u32),
}

impl Scaler {
    fn new(gpu: &Gpu, input: (u32, u32), output: (u32, u32), fps: u32) -> Result<Scaler, String> {
        let vdev: ID3D11VideoDevice = gpu.device.cast().map_err(hr("video device"))?;
        let vctx: ID3D11VideoContext = gpu.context.cast().map_err(hr("video context"))?;
        let rate = DXGI_RATIONAL { Numerator: fps.max(1), Denominator: 1 };
        let desc = D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
            InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
            InputFrameRate: rate,
            InputWidth: input.0,
            InputHeight: input.1,
            OutputFrameRate: rate,
            OutputWidth: output.0,
            OutputHeight: output.1,
            Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL,
        };
        // SAFETY: 설명대로 열거자·처리기를 만든다.
        unsafe {
            let en = vdev.CreateVideoProcessorEnumerator(&desc).map_err(hr("VP enumerator"))?;
            let vp = vdev.CreateVideoProcessor(&en, 0).map_err(hr("VP"))?;
            Ok(Scaler { vdev, vctx, en, vp, input, output })
        }
    }

    fn blt(&self, src: &ID3D11Texture2D, src_box: (u32, u32, u32, u32), dst: &ID3D11Texture2D, fit: ink_domain::geometry::PhysRect) -> Result<(), String> {
        let in_desc = D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC {
            FourCC: 0,
            ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D,
            Anonymous: D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_VPIV { MipSlice: 0, ArraySlice: 0 } },
        };
        let out_desc = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC {
            ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D,
            Anonymous: D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_VPOV { MipSlice: 0 } },
        };
        let src_rect = RECT {
            left: src_box.0 as i32,
            top: src_box.1 as i32,
            right: (src_box.0 + src_box.2) as i32,
            bottom: (src_box.1 + src_box.3) as i32,
        };
        let dst_rect = RECT { left: fit.x, top: fit.y, right: fit.x + fit.w, bottom: fit.y + fit.h };
        let out_rect = RECT { left: 0, top: 0, right: self.output.0 as i32, bottom: self.output.1 as i32 };
        // SAFETY: 보기는 이 호출 안에서만 쓰고, 처리기·장치·텍스처는 모두 같은 장치 것이다.
        unsafe {
            let mut iv = None;
            self.vdev.CreateVideoProcessorInputView(src, &self.en, &in_desc, Some(&mut iv)).map_err(hr("VP input view"))?;
            let mut ov = None;
            self.vdev.CreateVideoProcessorOutputView(dst, &self.en, &out_desc, Some(&mut ov)).map_err(hr("VP output view"))?;
            let ov = ov.ok_or("VP output view missing")?;
            self.vctx.VideoProcessorSetStreamSourceRect(&self.vp, 0, true, Some(&src_rect));
            self.vctx.VideoProcessorSetStreamDestRect(&self.vp, 0, true, Some(&dst_rect));
            self.vctx.VideoProcessorSetOutputTargetRect(&self.vp, true, Some(&out_rect));
            let stream = D3D11_VIDEO_PROCESSOR_STREAM {
                Enable: true.into(),
                OutputIndex: 0,
                InputFrameOrField: 0,
                PastFrames: 0,
                FutureFrames: 0,
                ppPastSurfaces: std::ptr::null_mut(),
                pInputSurface: std::mem::ManuallyDrop::new(iv),
                ppFutureSurfaces: std::ptr::null_mut(),
                ppPastSurfacesRight: std::ptr::null_mut(),
                pInputSurfaceRight: std::mem::ManuallyDrop::new(None),
                ppFutureSurfacesRight: std::ptr::null_mut(),
            };
            let streams = [stream];
            let r = self.vctx.VideoProcessorBlt(&self.vp, &ov, 0, &streams).map_err(hr("VideoProcessorBlt"));
            let [stream] = streams;
            drop(std::mem::ManuallyDrop::into_inner(stream.pInputSurface));
            r
        }
    }
}

// ───────────── Media Foundation 싱크 라이터 ─────────────

pub(crate) struct Encoder {
    writer: IMFSinkWriter,
    stream: u32,
    audio_stream: Option<u32>,
    _manager: IMFDXGIDeviceManager,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tracks {
    Warm,
    Video,
    VideoMic,
}

// CODECAPI 값(codecapi.h): 속도 조절 방식 = 최대 제한 VBR(평균 = 목표, 최대 = 2배).
const RATE_CONTROL_PEAK_CONSTRAINED_VBR: u32 = 1;
/// H.264 Main 프로필(eAVEncH264VProfile_Main = 77) — 일반 PC 기본 재생기 호환.
const H264_PROFILE_MAIN: u32 = 77;

fn video_type(subtype: &GUID, w: u32, h: u32, fps: u32) -> windows::core::Result<IMFMediaType> {
    // SAFETY: 새 미디어 형식 객체에 값만 넣는다.
    unsafe {
        let t = MFCreateMediaType()?;
        t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        t.SetGUID(&MF_MT_SUBTYPE, subtype)?;
        t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
        t.SetUINT64(&MF_MT_FRAME_SIZE, ((w as u64) << 32) | h as u64)?;
        t.SetUINT64(&MF_MT_FRAME_RATE, ((fps as u64) << 32) | 1)?;
        t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, (1u64 << 32) | 1)?;
        Ok(t)
    }
}

#[cfg(test)]
fn open_sink_writer_with<T>(
    mut try_open: impl FnMut(&GUID, bool) -> Result<T, String>,
) -> Result<(T, bool), String> {
    open_sink_writer_with_cleanup(|| {}, &mut try_open)
}

fn open_sink_writer_with_cleanup<T>(
    mut cleanup: impl FnMut(),
    mut try_open: impl FnMut(&GUID, bool) -> Result<T, String>,
) -> Result<(T, bool), String> {
    match try_open(&MFTranscodeContainerType_FMPEG4, true) {
        Ok(w) => Ok((w, true)),
        Err(err) => {
            log::warn!("fragmented MP4 sink writer setup failed ({err}), falling back to standard MPEG4");
            cleanup();
            let w = try_open(&MFTranscodeContainerType_MPEG4, false)?;
            Ok((w, false))
        }
    }
}

fn open_encoder_tracks<T>(
    has_mic: bool,
    mut try_open: impl FnMut(Tracks) -> Result<T, String>,
) -> Result<(T, bool), String> {
    if has_mic {
        match try_open(Tracks::VideoMic) {
            Ok(enc) => Ok((enc, true)),
            Err(err) => {
                log::warn!("video+mic encoder setup failed across containers ({err}), falling back to video only");
                let enc = try_open(Tracks::Video)?;
                Ok((enc, false))
            }
        }
    } else {
        let enc = try_open(Tracks::Video)?;
        Ok((enc, false))
    }
}

impl Encoder {
    /// 한 파일의 모든 스트림을 등록하고 `BeginWriting`까지 끝낸 뒤 돌려준다.
    /// `FMPEG4`가 `Create`/`AddStream`/`SetInputMediaType`/`AAC`/`BeginWriting` 중 어디에서 실패하든
    /// 같은 트랙 구성 그대로 임시 파일을 비운 뒤 일반 `MPEG4` 컨테이너로 다시 시도한다.
    fn open(gpu: &Gpu, path: &Path, w: u32, h: u32, fps: u32, bitrate: u32, tracks: Tracks) -> Result<Encoder, String> {
        ensure_mf()?;
        // SAFETY: MF 객체를 만들고 값만 넣는다. 장치 관리자는 인코더 수명 동안 쥔다.
        unsafe {
            let mut token = 0u32;
            let mut mgr = None;
            MFCreateDXGIDeviceManager(&mut token, &mut mgr).map_err(hr("DXGI device manager"))?;
            let mgr = mgr.ok_or("device manager missing")?;
            mgr.ResetDevice(&gpu.device, token).map_err(hr("ResetDevice"))?;
            let url = HSTRING::from(path.as_os_str());
            let ((writer, stream, audio_stream), _fragmented) = open_sink_writer_with_cleanup(
                || {
                    let _ = std::fs::remove_file(path);
                },
                |container, fragmented| {
                    let mut attrs = None;
                    MFCreateAttributes(&mut attrs, if fragmented { 5 } else { 4 }).map_err(hr("attributes"))?;
                    let attrs = attrs.ok_or("attributes missing")?;
                    attrs.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, 1).map_err(hr("hw transforms"))?;
                    attrs.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, container).map_err(hr("container"))?;
                    attrs.SetUnknown(&MF_SINK_WRITER_D3D_MANAGER, &mgr).map_err(hr("d3d manager"))?;
                    if fragmented {
                        // 조각의 최소 길이(2초)를 지정해 비정상 종료 뒤에도 마지막으로 기록된 조각까지 다음 실행에 복구·재생할 수 있게 한다(실제 기록 시점은 키 프레임 간격·버퍼에 따라 달라질 수 있다).
                        let _ = attrs.SetUINT64(&MF_MPEG4SINK_MIN_FRAGMENT_DURATION, 20_000_000);
                    }
                    let writer = MFCreateSinkWriterFromURL(&url, None, &attrs).map_err(hr("MFCreateSinkWriterFromURL"))?;
                    let out_t = video_type(&MFVideoFormat_H264, w, h, fps).map_err(hr("output type"))?;
                    out_t.SetUINT32(&MF_MT_AVG_BITRATE, bitrate).map_err(hr("bitrate"))?;
                    let _ = out_t.SetUINT32(&MF_MT_MPEG2_PROFILE, H264_PROFILE_MAIN);
                    let stream = writer.AddStream(&out_t).map_err(hr("AddStream"))?;
                    let in_t = video_type(&MFVideoFormat_RGB32, w, h, fps).map_err(hr("input type"))?;
                    // 양수 보폭 = 위에서 아래
                    in_t.SetUINT32(&MF_MT_DEFAULT_STRIDE, w * 4).map_err(hr("stride"))?;
                    // 인코더 설정(속도 조절·평균·최대·키 장면 간격 2초) — 인코더가 모르면 무시된다
                    let mut params = None;
                    MFCreateAttributes(&mut params, 4).map_err(hr("params"))?;
                    let params = params.ok_or("params missing")?;
                    let _ = params.SetUINT32(&CODECAPI_AVEncCommonRateControlMode, RATE_CONTROL_PEAK_CONSTRAINED_VBR);
                    let _ = params.SetUINT32(&CODECAPI_AVEncCommonMeanBitRate, bitrate);
                    let _ = params.SetUINT32(&CODECAPI_AVEncCommonMaxBitRate, bitrate.saturating_mul(2));
                    let _ = params.SetUINT32(&CODECAPI_AVEncMPVGOPSize, fps * 2);
                    writer.SetInputMediaType(stream, &in_t, &params).map_err(hr("SetInputMediaType"))?;
                    let audio_stream = if tracks == Tracks::VideoMic {
                        Some(microphone::add_stream(&writer).map_err(hr("AAC"))?)
                    } else {
                        None
                    };
                    if tracks != Tracks::Warm {
                        writer.BeginWriting().map_err(hr("BeginWriting"))?;
                    }
                    Ok((writer, stream, audio_stream))
                },
            )?;
            Ok(Encoder { writer, stream, audio_stream, _manager: mgr })
        }
    }

    /// 텍스처 한 장(`ts`·`dur` = 100 ns). 비동기 — 텍스처는 링이 쥐고 있어야 한다.
    pub(crate) fn write(&self, tex: &ID3D11Texture2D, ts: i64, dur: i64) -> Result<(), String> {
        // SAFETY: 살아 있는 텍스처를 감싼 버퍼·표본을 만들어 넘긴다.
        unsafe {
            let buf = MFCreateDXGISurfaceBuffer(&ID3D11Texture2D::IID, tex, 0, false).map_err(hr("surface buffer"))?;
            let len = buf.cast::<IMF2DBuffer>().and_then(|b| b.GetContiguousLength()).map_err(hr("buffer length"))?;
            buf.SetCurrentLength(len).map_err(hr("SetCurrentLength"))?;
            let s = MFCreateSample().map_err(hr("sample"))?;
            s.AddBuffer(&buf).map_err(hr("AddBuffer"))?;
            s.SetSampleTime(ts).map_err(hr("SetSampleTime"))?;
            s.SetSampleDuration(dur).map_err(hr("SetSampleDuration"))?;
            self.writer.WriteSample(self.stream, &s).map_err(hr("WriteSample"))
        }
    }

    /// 인코더 비우기 + moov 기록.
    pub(crate) fn finalize(&self) -> Result<(), String> {
        // SAFETY: 쓰기를 마무리한다(한 번).
        unsafe { self.writer.Finalize() }.map_err(hr("Finalize"))
    }
}

// ───────────── 파일: 남은 녹화 · 옮기기 · 남은 공간 ─────────────

/// 맨 위 MP4 상자 종류(최대 64개) — 재생 가능 판정(`recording::mp4_playable`)용.
pub fn mp4_kinds(path: &Path) -> Vec<[u8; 4]> {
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

fn commit_no_overwrite(from: &Path, to: &Path) -> std::io::Result<()> {
    use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, ERROR_FILE_EXISTS};
    use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVE_FILE_FLAGS};
    // SAFETY: 두 경로는 살아 있는 HSTRING, 덮어쓰기 플래그(MOVEFILE_REPLACE_EXISTING) 없이 이동한다.
    match unsafe { MoveFileExW(&HSTRING::from(from.as_os_str()), &HSTRING::from(to.as_os_str()), MOVE_FILE_FLAGS(0)) } {
        Ok(()) => Ok(()),
        Err(e) => {
            let code = e.code();
            if code == ERROR_ALREADY_EXISTS.into() || code == ERROR_FILE_EXISTS.into() {
                Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, e.message()))
            } else {
                Err(std::io::Error::from_raw_os_error((code.0 as u32 & 0xFFFF) as i32))
            }
        }
    }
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
    const ERROR_NOT_SAME_DEVICE: i32 = 17;
    match commit_unique_in(dir, &stem, |dest| commit_no_overwrite(temp, dest)) {
        Ok(dest) => Ok(dest),
        // 다른 드라이브(ERROR_NOT_SAME_DEVICE): 작업별 고유 임시 파일 핸들에 직접 복사·동기화·크기 확인 → 비덮어쓰기 확정 → 원본 정리
        Err(e) if e.raw_os_error() == Some(ERROR_NOT_SAME_DEVICE) => copy_into_atomic_in(temp, dir, &stem),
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

/// 그 폴더(없으면 있는 조상)의 남은 바이트.
pub fn free_bytes(dir: &Path) -> Option<u64> {
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let mut d = dir;
    while !d.exists() {
        d = d.parent()?;
    }
    let mut free = 0u64;
    // SAFETY: 출력 하나, 경로는 살아 있는 HSTRING.
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(d.as_os_str()), Some(&mut free), None, None) }.ok()?;
    Some(free)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 일시_mf_시작_실패는_캐시되지_않고_다음_호출에서_재시도해_성공을_유지한다() {
        let started = Mutex::new(false);
        let mut calls = 0usize;
        assert!(ensure_once_ok(&started, || {
            calls += 1;
            Err("transient mf error".into())
        })
        .is_err());
        assert_eq!(calls, 1);
        assert!(ensure_once_ok(&started, || {
            calls += 1;
            Ok(())
        })
        .is_ok());
        assert_eq!(calls, 2);
        assert!(ensure_once_ok(&started, || {
            calls += 1;
            Err("should not run".into())
        })
        .is_ok());
        assert_eq!(calls, 2);
    }

    #[test]
    fn 도착_시각이_흔들려도_출력_주기를_유지한다() {
        let mut next = None;
        for (ts, output) in [(0, 0), (105, 100), (240, 200), (300, 300), (400, 400), (1_020, 1_000), (1_100, 1_100)] {
            assert_eq!(frame_time(ts, 100, &mut next), Some(output));
        }
        let mut next = None;
        let count = (0..600).map(|n| n * 50).filter_map(|ts| frame_time(ts, 100, &mut next)).count();
        assert!((300..=301).contains(&count));
    }

    #[test]
    fn 두_트랙이_정지한_동안은_시간이_멈추고_밀린_표본은_재개_뒤에도_버린다() {
        let mut clock = Timeline::new(100);
        assert_eq!(clock.sample(110), Some(10));
        clock.update(120, true);
        clock.update(150, true);
        assert_eq!(clock.sample(140), None);
        assert_eq!(clock.elapsed(160), 20);
        clock.update(200, false);
        assert_eq!(clock.sample(190), None);
        assert_eq!(clock.sample(205), Some(25));
        clock.update(210, true);
        clock.update(230, false);
        assert_eq!(clock.sample(235), Some(35));
    }

    #[test]
    #[ignore = "실제 Windows 화면·GPU 세션 필요"]
    fn 합성_무음과_영상을_같은_mp4에_쓰고_두_트랙을_다시_연다() {
        let gpu = gpu::shared().unwrap();
        let ring = Ring::new(&gpu, 640, 360).unwrap();
        let path = std::env::temp_dir().join(format!("screen-ink-aac-{}.mp4", std::process::id()));
        let enc = Encoder::open(&gpu, &path, 640, 360, 30, 1_000_000, Tracks::VideoMic).unwrap();
        for n in 0..30 {
            let ts = n * 10_000_000 / 30;
            enc.write(&ring.tex[0], ts, 333_333).unwrap();
            microphone::write_pcm(&enc.writer, enc.audio_stream.unwrap(), &[0; 1600 * 4], ts, 333_333).unwrap();
        }
        enc.finalize().unwrap();
        drop(enc);
        assert!(recording::mp4_playable(&mp4_kinds(&path)));
        unsafe {
            let reader = MFCreateSourceReaderFromURL(&HSTRING::from(path.as_os_str()), None).unwrap();
            let audio = reader.GetNativeMediaType(MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32, 0).unwrap();
            assert_eq!(audio.GetGUID(&MF_MT_SUBTYPE).unwrap(), MFAudioFormat_AAC);
            assert_eq!(audio.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS).unwrap(), 2);
            assert_eq!(audio.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND).unwrap(), 48_000);
            let video = reader.GetNativeMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, 0).unwrap();
            assert_eq!(video.GetGUID(&MF_MT_SUBTYPE).unwrap(), MFVideoFormat_H264);
        }
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    #[ignore = "실제 마이크 5초 녹음 동의가 있을 때만 실행"]
    fn 실제_마이크와_시험창_5초_녹화_뒤_자동_중지와_복구() {
        assert_eq!(microphone::access(), MicAccess::Granted, "Windows 마이크 권한이 꺼져 있어요");
        assert!(!microphone::inputs().unwrap().is_empty(), "연결된 마이크가 없어요");
        window_trial("", true);
    }

    #[test]
    #[ignore = "화면 세션에서 시험 창을 띄워 실행"]
    fn 없는_마이크를_골라도_시험창을_녹화하고_닫으면_복구할_수_있다() {
        window_trial("screen-ink-test-missing-endpoint", false);
    }

    fn window_trial(device_id: &str, expect_mic: bool) {
        use windows::core::w;
        use windows_sys::Win32::UI::WindowsAndMessaging::*;
        // 시험 창만 녹화한다. 실패 시에도 창과 음성이 담긴 임시 파일을 회수한다.
        struct Trial(PathBuf, windows_sys::Win32::Foundation::HWND);
        impl Drop for Trial {
            fn drop(&mut self) {
                if !self.1.is_null() {
                    unsafe { let _ = DestroyWindow(self.1); }
                }
                let _ = std::fs::remove_file(&self.0);
                let _ = std::fs::remove_dir(self.0.parent().unwrap());
            }
        }
        let root = std::env::temp_dir().join(format!("screen-ink-mic-test-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let mut trial = Trial(root.join("rec-1.mp4"), std::ptr::null_mut());
        trial.1 = unsafe {
            CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("STATIC").as_ptr(), w!("마이크 녹화 시험").as_ptr(), WS_POPUP | WS_VISIBLE,
                0, 0, 320, 180, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null())
        };
        assert!(!trial.1.is_null());
        let rect = ink_domain::geometry::PhysRect { x: 0, y: 0, w: 320, h: 180 };
        let mut recorder = WinRecorder::new(root.clone(), root);
        recorder
            .start(RecStartOpts {
                target: RecTarget::Window { handle: trial.1 as usize as u64, rect },
                temp_path: trial.0.clone(),
                video_size: (320, 180),
                fps: 30,
                bitrate: 1_000_000,
                mic_device: Some(device_id.into()),
                capture_cursor: false,
            })
            .unwrap();
        assert_eq!(recorder.mic_active(), Some(expect_mic), "시작한 마이크 상태");
        if expect_mic {
            std::thread::sleep(Duration::from_secs(5));
        } else {
            std::thread::sleep(Duration::from_secs(2));
            recorder.set_paused(true);
            std::thread::sleep(Duration::from_secs(1));
            recorder.set_paused(false);
            std::thread::sleep(Duration::from_secs(3));
        }
        assert_ne!(unsafe { DestroyWindow(trial.1) }, 0);
        trial.1 = std::ptr::null_mut();
        let limit = Instant::now() + Duration::from_secs(3);
        loop {
            if let Some(reason) = recorder.take_failure() {
                assert_eq!(reason, REC_WINDOW_CLOSED);
                break;
            }
            assert!(Instant::now() < limit, "시험 창 닫힘을 받지 못했어요");
            std::thread::sleep(Duration::from_millis(20));
        }
        recorder.stop().unwrap();
        assert!(recorder.leftovers().iter().any(|f| f.playable));
        let folder = trial.0.parent().unwrap().to_string_lossy();
        let saved = recorder.keep_file(&trial.0, &folder, "복구 시험").unwrap();
        trial.0 = PathBuf::from(saved.path);
        assert!(recorder.leftovers().is_empty());
        let meta = std::process::Command::new("ffprobe")
            .args(["-v", "error", "-show_entries", "stream=duration:format=nb_streams", "-of", "json"])
            .arg(&trial.0)
            .output()
            .unwrap();
        assert!(meta.status.success());
        let info: serde_json::Value = serde_json::from_slice(&meta.stdout).unwrap();
        let count = if expect_mic { 2 } else { 1 };
        assert_eq!(info["format"]["nb_streams"], count);
        let lengths: Vec<f64> = info["streams"].as_array().unwrap().iter().map(|s| s["duration"].as_str().unwrap().parse().unwrap()).collect();
        eprintln!("트랙 {count}개 · 길이(초) {lengths:.2?}");
        assert!(lengths.iter().all(|s| (4.5..5.5).contains(s)));
        if expect_mic {
            assert!((lengths[0] - lengths[1]).abs() < 0.2);
        }
    }

    /// 화면이 아닌 합성 프레임 — `D:\`가 있으면 `D:\dev-cache\screen-ink\out\`, 없으면 임시 폴더에 쓴다.
    fn out_dir() -> PathBuf {
        let preferred = PathBuf::from(r"D:\dev-cache\screen-ink\out\window-record");
        if std::path::Path::new(r"D:\").is_dir() && std::fs::create_dir_all(&preferred).is_ok() {
            return preferred;
        }
        let d = std::env::temp_dir().join("screen-ink-out").join("window-record");
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn synth(w: u32, h: u32, n: u32) -> Vec<u8> {
        let mut px = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                let bar = (x + n * 24) % w < 96;
                px[i] = if bar { 255 } else { (40 + ((x / 16 + y / 16 + n) % 2) * 120) as u8 };
                px[i + 1] = (y * 255 / h) as u8;
                px[i + 2] = (x * 255 / w) as u8;
                px[i + 3] = 255;
            }
        }
        px
    }

    #[test]
    #[ignore = "실제 Windows 화면·GPU 세션 필요"]
    fn 녹화기_합성_프레임_3초_mp4는_재생되고_비트레이트_근처() {
        let gpu = gpu::shared().expect("d3d11");
        assert!(gpu.video, "VIDEO_SUPPORT 장치");
        let (w, h, fps) = (1280u32, 720u32, 30u32);
        let bitrate = recording::bitrate(w, h, fps);
        let pixels: Vec<Vec<u8>> = (0..RING as u32).map(|n| synth(w, h, n)).collect();
        let ring = Ring::with_pixels(&gpu, w, h, &pixels).expect("ring");
        let path = out_dir().join("synth-3s.mp4");
        let _ = std::fs::remove_file(&path);
        let t = Instant::now();
        let enc = Encoder::open(&gpu, &path, w, h, fps, bitrate, Tracks::Video).expect("encoder");
        let setup = t.elapsed();
        let dur = 10_000_000 / fps as i64;
        for n in 0..(3 * fps) as usize {
            enc.write(&ring.tex[n % RING], n as i64 * dur, dur).expect("write");
        }
        enc.finalize().expect("finalize");
        let bytes = std::fs::metadata(&path).unwrap().len();
        let mbps = bytes as f64 * 8.0 / 3.0 / 1e6;
        eprintln!("setup {setup:?} · {bytes} bytes · {mbps:.2} Mbps (target {:.2})", bitrate as f64 / 1e6);
        assert!(recording::mp4_playable(&mp4_kinds(&path)), "ftyp … moov");
        assert!(bytes > 50_000, "{bytes}");
        // [확인 필요] 하드웨어 인코더가 목표를 얼마나 지키는지 — 3배를 넘으면 실패로 본다
        assert!(mbps < bitrate as f64 / 1e6 * 3.0, "{mbps:.2} Mbps");
    }

    #[test]
    #[ignore = "실제 Windows 화면·GPU 세션 필요"]
    fn 녹화기_한_장만_쓰고_멈춰도_손상_없음() {
        let gpu = gpu::shared().expect("d3d11");
        let ring = Ring::new(&gpu, 640, 360).expect("ring");
        let path = out_dir().join("synth-one-frame.mp4");
        let _ = std::fs::remove_file(&path);
        let enc = Encoder::open(&gpu, &path, 640, 360, 30, 1_000_000, Tracks::Video).expect("encoder");
        enc.write(&ring.tex[0], 0, 333_333).expect("write");
        enc.write(&ring.tex[0], 3_000_000, 333_333).expect("write last");
        enc.finalize().expect("finalize");
        assert!(recording::mp4_playable(&mp4_kinds(&path)));
    }

    #[test]
    fn 녹화_실패_분류는_0프레임만_시작_오류로_표시하고_기록된_임시_파일을_보존한다() {
        assert!(classify_runtime_failure(0, "WriteSample").starts_with(REC_ENCODER_FAILED));
        assert!(!classify_runtime_failure(15, "WriteSample").starts_with(REC_ENCODER_FAILED));

        let fixture = tempfile::tempdir().unwrap();
        let temp = fixture.path().join("rec-900.mp4");
        std::fs::write(&temp, b"partial-fmp4-data").unwrap();
        let leftovers = scan_leftovers(fixture.path(), None);
        assert_eq!(leftovers.len(), 1);
        assert_eq!(PathBuf::from(&leftovers[0].path), temp);
    }

    #[test]
    fn 싱크_라이터는_fmp4_컨테이너를_우선_시도하고_실패시_일반_mp4로_폴백한다() {
        let mut tried = Vec::new();
        let (res, frag) = open_sink_writer_with(|guid, fragmented| {
            tried.push((*guid, fragmented));
            Ok::<_, String>("fmp4-writer")
        })
        .unwrap();
        assert_eq!(res, "fmp4-writer");
        assert!(frag);
        assert_eq!(tried, vec![(MFTranscodeContainerType_FMPEG4, true)]);

        let mut tried_fb = Vec::new();
        let (res2, frag2) = open_sink_writer_with(|guid, fragmented| {
            tried_fb.push((*guid, fragmented));
            if fragmented {
                Err("unsupported".into())
            } else {
                Ok("mp4-writer")
            }
        })
        .unwrap();
        assert_eq!(res2, "mp4-writer");
        assert!(!frag2);
        assert_eq!(
            tried_fb,
            vec![
                (MFTranscodeContainerType_FMPEG4, true),
                (MFTranscodeContainerType_MPEG4, false),
            ]
        );
    }

    #[test]
    fn fmp4_초기화_중간_실패시_같은_트랙으로_일반_mp4를_재시도한_뒤에만_마이크를_내린다() {
        for fail_step in ["AddStream", "AAC", "BeginWriting"] {
            let mut log = Vec::new();
            let mut cleanups = 0usize;
            let ((chosen, frag, tracks), keep_mic) = open_encoder_tracks(true, |tracks| {
                open_sink_writer_with_cleanup(
                    || cleanups += 1,
                    |guid, fragmented| {
                        log.push((*guid, fragmented, tracks == Tracks::VideoMic));
                        if fragmented {
                            Err(format!("{fail_step} failed"))
                        } else {
                            Ok((fail_step, fragmented, tracks))
                        }
                    },
                )
                .map(|((tag, frag, tr), _)| (tag, frag, tr))
            })
            .unwrap();
            assert_eq!(chosen, fail_step);
            assert!(!frag);
            assert!(tracks == Tracks::VideoMic);
            assert!(keep_mic, "{fail_step} 실패 후에도 일반 MP4에서는 마이크를 유지해야 한다");
            assert_eq!(cleanups, 1, "{fail_step} 실패 뒤 일반 MP4 재시도 전에 잔여 파일을 정리해야 한다");
            assert_eq!(
                log,
                vec![
                    (MFTranscodeContainerType_FMPEG4, true, true),
                    (MFTranscodeContainerType_MPEG4, false, true),
                ]
            );
        }

        // 두 컨테이너 모두 AAC에서 실패하면 그제야 영상 전용으로 폴백
        let mut log2 = Vec::new();
        let ((_tag, frag2, tracks2), keep_mic2) = open_encoder_tracks(true, |tracks| {
            open_sink_writer_with(|guid, fragmented| {
                log2.push((*guid, fragmented, tracks == Tracks::VideoMic));
                if tracks == Tracks::VideoMic {
                    Err("AAC unsupported".into())
                } else {
                    Ok(("video-only", fragmented, tracks))
                }
            })
            .map(|((t, f, tr), _)| (t, f, tr))
        })
        .unwrap();
        assert!(frag2);
        assert!(tracks2 == Tracks::Video);
        assert!(!keep_mic2);
        assert_eq!(
            log2,
            vec![
                (MFTranscodeContainerType_FMPEG4, true, true),
                (MFTranscodeContainerType_MPEG4, false, true),
                (MFTranscodeContainerType_FMPEG4, true, false),
            ]
        );
    }

    #[test]
    fn 강제_종료로_finalize_없이_중단된_fmp4도_실제_디코딩으로_재생할_수_있다() {
        use std::io::{BufRead, BufReader, Write};

        let (w, h, fps) = (320u32, 180u32, 30u32);
        let bitrate = recording::bitrate(w, h, fps);

        if let Ok(child_path_str) = std::env::var("SHOOKSHOK_WIN_FRAG_CHILD") {
            let _ro = RoGuard::enter();
            let gpu = gpu::test_shared().expect("d3d11 or warp");
            let pixels: Vec<Vec<u8>> = (0..RING as u32).map(|n| synth(w, h, n)).collect();
            let ring = Ring::with_pixels(&gpu, w, h, &pixels).expect("ring");
            let child_path = PathBuf::from(child_path_str);

            let enc = Encoder::open(&gpu, &child_path, w, h, fps, bitrate, Tracks::Video).expect("encoder");
            let dur = 10_000_000 / fps as i64;
            let mut fragment_flushed = false;
            // 최소 조각 길이(2초) + 키 프레임 간격(2초)을 넘어 moov+moof가 디스크에 기록될 때까지 최대 6초 기록
            for n in 0..(6 * fps) as usize {
                enc.write(&ring.tex[n % RING], n as i64 * dur, dur).expect("write");
                if n >= (2 * fps) as usize && n % 15 == 0 {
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
                    std::thread::sleep(Duration::from_millis(25));
                }
            }
            assert!(fragment_flushed, "fMP4 조각 기록으로 Finalize 전에도 moov+moof가 디스크에 기록되어야 한다");
            // Finalize / Drop 없이 인코더를 쥔 채 부모의 TerminateProcess를 기다린다.
            std::mem::forget(enc);
            println!("READY");
            let _ = std::io::stdout().flush();
            loop {
                std::thread::sleep(Duration::from_secs(60));
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("rec-2001.mp4");
        let exe = std::env::current_exe().expect("current_exe");
        let mut child = std::process::Command::new(exe)
            .args([
                "--exact",
                "recorder::tests::강제_종료로_finalize_없이_중단된_fmp4도_실제_디코딩으로_재생할_수_있다",
                "--nocapture",
            ])
            .env("SHOOKSHOK_WIN_FRAG_CHILD", &path)
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("spawn child");

        let stdout = child.stdout.take().expect("child stdout");
        let (tx, rx) = channel();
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
        let ready = rx.recv_timeout(Duration::from_secs(20));
        if ready.is_err() {
            let _ = child.kill();
            let _ = child.wait();
            panic!("자식 프로세스가 20초 안에 조각 기록 준비(READY)를 알리지 못했습니다");
        }
        // 실제 프로세스 강제 종료(TerminateProcess)
        child.kill().expect("TerminateProcess child");
        let _ = child.wait();

        let leftovers = scan_leftovers(dir.path(), None);
        assert_eq!(leftovers.len(), 1, "강제 종료된 녹화 파일이 복구 대상으로 잡혀야 한다");
        assert!(leftovers[0].playable, "강제 종료된 fMP4 파일이 재생 가능으로 판정되어야 한다");

        let kinds = mp4_kinds(&path);
        assert!(kinds.iter().any(|k| k == b"moof"), "fMP4 조각(moof)이 있어야 한다: {kinds:?}");
        assert!(recording::mp4_playable(&kinds), "finalize 없는 파일도 moov가 있어 재생 가능해야 한다: {kinds:?}");

        let _ro = RoGuard::enter();
        ensure_mf().expect("Media Foundation");
        unsafe {
            let mut reader_attrs = None;
            MFCreateAttributes(&mut reader_attrs, 1).expect("reader attrs");
            let reader_attrs = reader_attrs.expect("reader attrs missing");
            let _ = reader_attrs.SetUINT32(&MF_SOURCE_READER_ENABLE_VIDEO_PROCESSING, 1);
            let reader = MFCreateSourceReaderFromURL(&HSTRING::from(path.as_os_str()), Some(&reader_attrs)).expect("source reader");
            let partial_video_type = |subtype: &GUID| -> windows::core::Result<IMFMediaType> {
                let t = MFCreateMediaType()?;
                t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                t.SetGUID(&MF_MT_SUBTYPE, subtype)?;
                Ok(t)
            };
            let rgb = partial_video_type(&MFVideoFormat_RGB32).expect("rgb32 partial type");
            if reader.SetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, None, &rgb).is_err() {
                let nv12 = partial_video_type(&MFVideoFormat_NV12).expect("nv12 partial type");
                reader
                    .SetCurrentMediaType(MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32, None, &nv12)
                    .expect("set media type");
            }
            let mut flags = 0u32;
            let mut sample = None;
            let mut decoded_frames = 0usize;
            for _ in 0..10 {
                reader
                    .ReadSample(
                        MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32,
                        0,
                        None,
                        Some(&mut flags),
                        None,
                        Some(&mut sample),
                    )
                    .expect("ReadSample");
                if let Some(s) = sample.take() {
                    let bytes = s.GetTotalLength().unwrap_or(0);
                    assert!(bytes > 0, "디코딩된 비디오 샘플에 프레임 데이터가 있어야 한다");
                    decoded_frames += 1;
                    break;
                }
            }
            assert!(decoded_frames >= 1, "finalize 없이 중단된 fMP4에서 프레임을 디코딩할 수 있어야 한다");
        }
    }

    #[test]
    fn 녹화기_남은_녹화_찾기_옮기기_이름_겹침() {
        let fixture = tempfile::tempdir().unwrap();
        let root = fixture.path();
        let temp = root.join("temp");
        std::fs::create_dir_all(&temp).unwrap();
        // 마무리된 것(ftyp + moov) · 강제 종료된 것(moov 없음) · 다른 파일
        let mut good = Vec::new();
        good.extend_from_slice(&[0, 0, 0, 16, b'f', b't', b'y', b'p', 0, 0, 0, 0, 0, 0, 0, 0]);
        good.extend_from_slice(&[0, 0, 0, 12, b'm', b'd', b'a', b't', 1, 2, 3, 4]);
        good.extend_from_slice(&[0, 0, 0, 8, b'm', b'o', b'o', b'v']);
        std::fs::write(temp.join("rec-1.mp4"), &good).unwrap();
        std::fs::write(temp.join("rec-2.mp4"), &good[..28]).unwrap();
        std::fs::write(temp.join("warm-9.mp4"), b"x").unwrap();
        std::fs::write(temp.join("rec-3.mp4"), &good).unwrap();
        let found = scan_leftovers(&temp, Some(&temp.join("rec-3.mp4")));
        assert_eq!(found.len(), 2, "rec-* 만, 녹화 중인 것 빼고");
        assert!(found[0].playable && !found[1].playable);
        assert_eq!(found[0].bytes, good.len() as u64);

        let out = root.join("videos");
        let a = keep_file(&temp.join("rec-1.mp4"), &out.to_string_lossy(), "shookshok_x", &root.join("default")).unwrap();
        assert_eq!((a.name.as_str(), a.fell_back), ("shookshok_x.mp4", false));
        let b = keep_file(&temp.join("rec-2.mp4"), &out.to_string_lossy(), "shookshok_x", &root.join("default")).unwrap();
        assert_eq!(b.name, "shookshok_x (2).mp4", "같은 이름이면 (2)");
        assert!(!temp.join("rec-1.mp4").exists() && !temp.join("rec-2.mp4").exists());
        let c = keep_file(&temp.join("rec-3.mp4"), "", "shookshok_y", &root.join("default")).unwrap();
        assert!(c.fell_back, "빈 폴더 = 기본 폴더");
        assert!(root.join("default").join("shookshok_y.mp4").exists());
        assert!(free_bytes(&root.join("없는").join("폴더")).is_some_and(|b| b > 0), "있는 조상 폴더로");
    }

    #[test]
    fn 영역_녹화_크롭은_홀수_원점을_유지한다() {
        assert_eq!(
            recording::monitor_crop_rect(PhysRect::new(11, 21, 301, 201), 1920, 1080),
            Some((11, 21, 300, 200))
        );
        assert_eq!(
            recording::monitor_crop_rect(PhysRect::new(1, 1, 1919, 1079), 1920, 1080),
            Some((1, 1, 1918, 1078))
        );
        assert_eq!(
            recording::monitor_crop_rect(PhysRect::new(1905, 1065, 16, 16), 1920, 1080),
            None
        );
    }

    #[test]
    #[ignore = "실제 화면 필요 — 메인이 실행"]
    fn 주_모니터_3초_녹화() {
        let mut r = WinRecorder::new(out_dir().join("temp"), out_dir());
        let m = crate::screen::monitor_layout();
        let rect = m.primary().unwrap().bounds;
        let opts = RecStartOpts {
            target: RecTarget::Monitor { monitor_id: 0, rect },
            temp_path: out_dir().join("temp").join("rec-1.mp4"),
            video_size: ((rect.w as u32) & !1, (rect.h as u32) & !1),
            fps: 30,
            bitrate: recording::bitrate(rect.w as u32, rect.h as u32, 30),
            mic_device: None,
            capture_cursor: true,
        };
        let t = Instant::now();
        r.start(opts).expect("start");
        eprintln!("start {:?}", t.elapsed());
        std::thread::sleep(Duration::from_secs(3));
        let s = r.stop().expect("stop");
        eprintln!("{s:?}");
        assert!(s.frames > 0);
    }

    #[test]
    fn 타임아웃_회수시_기록된_프레임이나_재생가능한_파일은_복구대상으로_보존하고_빈_0프레임만_지운다() {
        let fixture = tempfile::tempdir().unwrap();
        let dir = fixture.path();

        let rec_joined = dir.join("rec-1.mp4");
        std::fs::write(&rec_joined, b"encoded-frame-bytes").unwrap();
        let action_joined = reap_drained_temp(
            Ok(Ok(RecStats { elapsed_ms: 100, bytes: 19, frames: 1, width: 640, height: 480 })),
            0,
            &rec_joined,
        );
        assert_eq!(action_joined, DrainedTempAction::KeepForRecovery);
        assert!(rec_joined.exists(), "join 결과가 1프레임 이상이면 임시 파일을 보존해야 한다");

        let rec_shared = dir.join("rec-2.mp4");
        std::fs::write(&rec_shared, b"partial-frame-bytes").unwrap();
        let action_shared = reap_drained_temp(Ok(Err("stopped".into())), 2, &rec_shared);
        assert_eq!(action_shared, DrainedTempAction::KeepForRecovery);
        assert!(rec_shared.exists(), "shared.frames > 0이면 join이 Err여도 임시 파일을 보존해야 한다");

        let rec_playable = dir.join("rec-3.mp4");
        let mut good_mp4 = Vec::new();
        good_mp4.extend_from_slice(&[0, 0, 0, 16, b'f', b't', b'y', b'p', 0, 0, 0, 0, 0, 0, 0, 0]);
        good_mp4.extend_from_slice(&[0, 0, 0, 8, b'm', b'o', b'o', b'v']);
        std::fs::write(&rec_playable, &good_mp4).unwrap();
        let action_playable = reap_drained_temp(Ok(Err("late".into())), 0, &rec_playable);
        assert_eq!(action_playable, DrainedTempAction::KeepForRecovery);
        assert!(rec_playable.exists(), "재생 가능한 MP4 상자가 있으면 임시 파일을 보존해야 한다");

        let leftovers = scan_leftovers_excluding(dir, &[]);
        assert_eq!(leftovers.len(), 3, "보존된 3개 임시 파일이 모두 복구 대상에 올라야 한다");

        let rec_zero = dir.join("rec-4.mp4");
        std::fs::write(&rec_zero, b"not-mp4-header").unwrap();
        let action_zero = reap_drained_temp(
            Ok(Ok(RecStats { elapsed_ms: 0, bytes: 14, frames: 0, width: 640, height: 480 })),
            0,
            &rec_zero,
        );
        assert_eq!(action_zero, DrainedTempAction::Delete);
        assert!(!rec_zero.exists(), "0프레임 비재생 임시 파일은 정리되어야 한다");

        let rec_empty = dir.join("rec-5.mp4");
        std::fs::write(&rec_empty, b"").unwrap();
        let action_empty = reap_drained_temp(
            Ok(Ok(RecStats { elapsed_ms: 0, bytes: 0, frames: 1, width: 640, height: 480 })),
            1,
            &rec_empty,
        );
        assert_eq!(action_empty, DrainedTempAction::Delete);
        assert!(!rec_empty.exists(), "0바이트 빈 임시 파일은 정리되어야 한다");
    }

    #[test]
    fn 남은_녹화_스캔이_다른_프로세스의_warm_임시파일을_정리한다() {
        let fixture = tempfile::tempdir().unwrap();
        let dir = fixture.path();
        let cur_pid = std::process::id();
        let other_pid = cur_pid.saturating_add(1);
        let recent_other_pid = cur_pid.saturating_add(2);
        let warm_other = dir.join(format!("warm-{other_pid}.mp4"));
        let warm_recent_other = dir.join(format!("warm-{recent_other_pid}.mp4"));
        let warm_self = dir.join(format!("warm-{cur_pid}.mp4"));
        let rec_leftover = dir.join("rec-101.mp4");
        std::fs::write(&warm_other, b"stale").unwrap();
        let old_time = SystemTime::now() - Duration::from_secs(11 * 60);
        std::fs::OpenOptions::new()
            .write(true)
            .open(&warm_other)
            .unwrap()
            .set_times(std::fs::FileTimes::new().set_modified(old_time))
            .unwrap();
        std::fs::write(&warm_recent_other, b"recent-other").unwrap();
        std::fs::write(&warm_self, b"mine").unwrap();
        std::fs::write(&rec_leftover, b"rec-bytes").unwrap();

        let found = scan_leftovers_excluding(dir, &[]);
        assert_eq!(found.len(), 1);
        assert_eq!(PathBuf::from(&found[0].path), rec_leftover);
        assert!(!warm_other.exists(), "오래된 다른 프로세스의 warm-*.mp4는 정리되어야 한다");
        assert!(warm_recent_other.exists(), "방금 생성된 warm-*.mp4는 PID가 달라도 바로 삭제하지 않는다");
        assert!(warm_self.exists(), "현재 프로세스의 warm-*.mp4는 유지되어야 한다");
    }

    #[test]
    fn 다른_볼륨_복사_실패시_부분_mp4를_남기지_않고_원본을_보존한다() {
        let fixture = tempfile::tempdir().unwrap();
        let dir = fixture.path();
        let src = dir.join("rec-1.mp4");
        std::fs::write(&src, b"original-video-bytes").unwrap();
        let has_part = || {
            std::fs::read_dir(dir)
                .unwrap()
                .filter_map(|e| e.ok())
                .any(|e| e.file_name().to_string_lossy().ends_with(".mp4.part"))
        };

        let err = copy_into_atomic_in_with(
            &src,
            dir,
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
        assert!(!dir.join("out.mp4").exists());
        assert!(!has_part());
        assert_eq!(std::fs::read(&src).unwrap(), b"original-video-bytes");

        let err = copy_into_atomic_in_with(
            &src,
            dir,
            "out",
            |_s, f| {
                use std::io::Write;
                f.write_all(b"short")
            },
            |s| std::fs::remove_file(s),
        )
        .unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::Other);
        assert!(!dir.join("out.mp4").exists());
        assert!(!has_part());
        assert_eq!(std::fs::read(&src).unwrap(), b"original-video-bytes");
    }

    #[test]
    fn 다른_볼륨_복사_성공후_임시파일_삭제가_실패해도_저장은_성공한다() {
        let fixture = tempfile::tempdir().unwrap();
        let dir = fixture.path();
        let src = dir.join("rec-2.mp4");
        std::fs::write(&src, b"complete-video-bytes").unwrap();

        let dest = copy_into_atomic_in_with(
            &src,
            dir,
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
            !std::fs::read_dir(dir)
                .unwrap()
                .filter_map(|e| e.ok())
                .any(|e| e.file_name().to_string_lossy().ends_with(".mp4.part"))
        );
        assert!(src.exists());
    }

    #[test]
    fn 기존_part_파일이_있어도_삭제하지_않고_고유_임시파일로_복사한다() {
        let fixture = tempfile::tempdir().unwrap();
        let dir = fixture.path();
        let src = dir.join("rec-3.mp4");
        let existing_part = dir.join("수업.mp4.part");
        std::fs::write(&src, b"new-video-bytes").unwrap();
        std::fs::write(&existing_part, b"existing-part-keep").unwrap();

        let dest = copy_into_atomic_in(&src, dir, "수업").expect("고유 임시 파일로 복사가 성공해야 한다");

        assert_eq!(dest, dir.join("수업.mp4"));
        assert_eq!(std::fs::read(&existing_part).unwrap(), b"existing-part-keep");
        assert_eq!(std::fs::read(&dest).unwrap(), b"new-video-bytes");
        assert!(!src.exists());
    }

    #[test]
    fn 복사_도중_최종_이름이_생기면_덮어쓰지_않고_다음_순번으로_저장한다() {
        let fixture = tempfile::tempdir().unwrap();
        let dir = fixture.path();
        let src = dir.join("rec-4.mp4");
        let raced_dest = dir.join("수업.mp4");
        std::fs::write(&src, b"copied-video-bytes").unwrap();

        let dest = copy_into_atomic_in_with(
            &src,
            dir,
            "수업",
            |s, f| {
                let mut reader = std::fs::File::open(s)?;
                std::io::copy(&mut reader, f)?;
                std::fs::write(&raced_dest, b"concurrent-other-file")?;
                Ok(())
            },
            |s| std::fs::remove_file(s),
        )
        .expect("충돌 시 다음 순번으로 저장되어야 한다");

        assert_eq!(dest, dir.join("수업 (2).mp4"));
        assert_eq!(std::fs::read(&raced_dest).unwrap(), b"concurrent-other-file");
        assert_eq!(std::fs::read(&dest).unwrap(), b"copied-video-bytes");
    }

    #[test]
    fn 같은_볼륨_확정도_기존_파일을_덮어쓰지_않는다() {
        let fixture = tempfile::tempdir().unwrap();
        let dir = fixture.path();
        let src = dir.join("rec-5.mp4");
        let dest = dir.join("기존.mp4");
        std::fs::write(&src, b"incoming-bytes").unwrap();
        std::fs::write(&dest, b"do-not-overwrite").unwrap();

        let err = commit_no_overwrite(&src, &dest).expect_err("기존 파일 덮어쓰기는 거부되어야 한다");
        assert_eq!(err.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read(&dest).unwrap(), b"do-not-overwrite");
        assert_eq!(std::fs::read(&src).unwrap(), b"incoming-bytes");
    }
}
