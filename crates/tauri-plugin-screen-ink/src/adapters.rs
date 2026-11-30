//! 결과 쪽 어댑터: 클립보드(DIB+PNG) · 저장 폴더(PNG, 이름 규칙·중복·260자·사진 폴더 대체) · 시계 · 섬 썸네일.

use ink_app::{Clipboard, ClipboardPinRead, Clock, FileSink, PinReadTicket, SavedFile};
use ink_domain::naming::{self, NameContext};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use tauri::{AppHandle, Manager, Runtime};

/// BGRA → PNG(RGB 또는 RGBA). `preserve_any_alpha == true`이면 전체 반투명 알파까지 RGBA로 보존한다.
pub fn encode_png_preserving_alpha(w: u32, h: u32, bgra: &[u8], preserve_any_alpha: bool) -> Result<Vec<u8>, String> {
    let alpha = if preserve_any_alpha {
        ink_domain::image::has_any_transparency(bgra)
    } else {
        ink_domain::image::has_mixed_alpha(bgra)
    };
    let mut rgb = Vec::with_capacity(w as usize * h as usize * if alpha { 4 } else { 3 });
    for px in bgra.chunks_exact(4) {
        rgb.extend_from_slice(&[px[2], px[1], px[0]]);
        if alpha {
            rgb.push(px[3]);
        }
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(if alpha { png::ColorType::Rgba } else { png::ColorType::Rgb });
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        let mut writer = enc.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(&rgb).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// BGRA → PNG(RGB, 알파 없음 — R-OUT-3, 빠른 압축). 예외: 불투명·투명 화소가 섞인 그림(F2 둥근 창의 귀)은
/// RGBA로 — 사용자 결정 "귀만 투명"(저장 파일과 클립보드 PNG 형식 모두).
pub fn encode_png(w: u32, h: u32, bgra: &[u8]) -> Result<Vec<u8>, String> {
    encode_png_preserving_alpha(w, h, bgra, false)
}

/// PNG 바이트를 핀용 straight BGRA + `has_alpha`로 디코딩한다(크기 상한 선검사 포함).
#[cfg_attr(not(any(windows, test)), allow(dead_code))]
pub fn decode_png_for_pin(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>, bool), String> {
    use ink_domain::pin::{MAX_PIN_DIM, MAX_PIN_PIXELS};
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16 | png::Transformations::ALPHA);
    let mut reader = dec.read_info().map_err(|e| e.to_string())?;
    let info = reader.info();
    let (w, h) = (info.width, info.height);
    if w == 0 || h == 0 || w > MAX_PIN_DIM || h > MAX_PIN_DIM || u64::from(w) * u64::from(h) > MAX_PIN_PIXELS {
        return Err("too_large".into());
    }
    let out_len = reader.output_buffer_size().ok_or_else(|| "too_large".to_string())?;
    let mut buf = vec![0u8; out_len];
    let frame = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let used = &mut buf[..frame.buffer_size()];
    if frame.color_type != png::ColorType::Rgba || frame.bit_depth != png::BitDepth::Eight {
        return Err(format!("unexpected png format: {:?} {:?}", frame.color_type, frame.bit_depth));
    }
    for px in used.chunks_exact_mut(4) {
        px.swap(0, 2); // RGBA → BGRA
    }
    let has_alpha = ink_domain::image::has_any_transparency(used);
    Ok((w, h, used.to_vec(), has_alpha))
}

/// 클립보드 소유 창 = 섬 창(늘 있고, 숨어 있어도 된다).
#[cfg(windows)]
pub(crate) fn clipboard_owner<R: Runtime>(app: &AppHandle<R>) -> isize {
    app.get_webview_window(crate::ISLAND).and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize).unwrap_or(0)
}

/// 작업 스레드에서 미리 만든 클립보드 데이터(Windows: DIB/PNG 전역 핸들, macOS: PNG/TIFF 바이트).
pub(crate) enum ClipboardPutError {
    #[cfg_attr(not(windows), allow(dead_code))]
    Busy,
    Failed(String),
}

pub(crate) struct PreparedClipboardImage {
    #[cfg(windows)]
    inner: ink_platform_windows::clipboard::PreparedImage,
    #[cfg(target_os = "macos")]
    png: Option<Vec<u8>>,
    #[cfg(target_os = "macos")]
    tiff: Option<Vec<u8>>,
}

/// 작업 스레드용: DIB/PNG/TIFF 바이트와 전역 핸들을 미리 만든다.
pub(crate) fn prepare_clipboard_image(w: u32, h: u32, bgra: &[u8], png: Option<Vec<u8>>) -> Result<PreparedClipboardImage, String> {
    #[cfg(windows)]
    {
        let inner = ink_platform_windows::clipboard::prepare_image(w, h, bgra, png.as_deref())?;
        Ok(PreparedClipboardImage { inner })
    }
    #[cfg(target_os = "macos")]
    {
        let png = png.filter(|b| !b.is_empty());
        let tiff = ink_platform_macos::clipboard::tiff_from_bgra(w, h, bgra).filter(|b| !b.is_empty());
        if png.is_none() && tiff.is_none() {
            return Err("empty clipboard image".into());
        }
        Ok(PreparedClipboardImage { png, tiff })
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = (w, h, bgra, png);
        Err("clipboard image not implemented on this platform yet".into())
    }
}

/// 메인 스레드용: 준비된 데이터를 OS 클립보드에 올린다(Windows는 sleep 없이 한 번 시도).
pub(crate) fn try_put_prepared_clipboard<R: Runtime>(app: &AppHandle<R>, prepared: &mut PreparedClipboardImage) -> Result<(), ClipboardPutError> {
    #[cfg(windows)]
    {
        ink_platform_windows::clipboard::try_put_prepared(clipboard_owner(app), &mut prepared.inner).map_err(|e| match e {
            ink_platform_windows::clipboard::PutError::Busy => ClipboardPutError::Busy,
            ink_platform_windows::clipboard::PutError::Failed(s) => ClipboardPutError::Failed(s),
        })
    }
    #[cfg(target_os = "macos")]
    {
        let _ = app;
        ink_platform_macos::clipboard::set_prepared_image(prepared.png.as_deref(), prepared.tiff.as_deref()).map_err(ClipboardPutError::Failed)
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        let _ = (app, prepared);
        Err(ClipboardPutError::Failed("clipboard image not implemented on this platform yet".into()))
    }
}

/// 클립보드 소유 창 = 섬 창(늘 있고, 숨어 있어도 된다).
pub struct TauriClipboard<R: Runtime> {
    /// Windows 클립보드 소유 창을 찾을 때만 쓴다
    #[cfg_attr(not(windows), allow(dead_code))]
    pub app: AppHandle<R>,
}

impl<R: Runtime> TauriClipboard<R> {
    #[cfg(windows)]
    fn owner(&self) -> isize {
        clipboard_owner(&self.app)
    }
}

impl<R: Runtime> Clipboard for TauriClipboard<R> {
    fn set_image(&mut self, w: u32, h: u32, bgra: &[u8]) -> Result<(), String> {
        self.set_image_preserving_alpha(w, h, bgra, false)
    }

    fn set_image_preserving_alpha(&mut self, w: u32, h: u32, bgra: &[u8], has_alpha: bool) -> Result<(), String> {
        #[cfg(windows)]
        {
            let png = encode_png_preserving_alpha(w, h, bgra, has_alpha).ok();
            ink_platform_windows::clipboard::set_image(self.owner(), w, h, bgra, png.as_deref())
        }
        #[cfg(target_os = "macos")]
        {
            let png = encode_png_preserving_alpha(w, h, bgra, has_alpha).ok();
            ink_platform_macos::clipboard::set_image(w, h, bgra, png.as_deref())
        }
        #[cfg(all(not(windows), not(target_os = "macos")))]
        {
            let _ = (w, h, bgra, has_alpha);
            Err("clipboard image not implemented on this platform yet".into())
        }
    }

    fn set_text(&mut self, text: &str) -> Result<(), String> {
        #[cfg(windows)]
        {
            ink_platform_windows::clipboard::set_text(self.owner(), text)
        }
        #[cfg(target_os = "macos")]
        {
            ink_platform_macos::clipboard::set_text(text)
        }
        #[cfg(all(not(windows), not(target_os = "macos")))]
        {
            let _ = text;
            Err("clipboard text not implemented on this platform yet".into())
        }
    }
}

/// 기본 사진 저장 폴더(설정 폴더가 비거나 쓰기 실패일 때 사용).
pub(crate) fn pictures_dir<R: Runtime>(app: &AppHandle<R>) -> PathBuf {
    app.path().picture_dir().unwrap_or_else(|_| std::env::temp_dir()).join(crate::APP_DIR)
}

/// 인코딩이 끝난 PNG 바이트를 저장 폴더(또는 사진 폴더 대체)에 기록한다.
pub(crate) fn save_png_bytes(pictures: &Path, folder: &str, stem: &str, bytes: &[u8]) -> Result<SavedFile, String> {
    let wanted = if folder.trim().is_empty() { None } else { Some(PathBuf::from(folder)) };
    let (path, fell_back) = match wanted.as_ref().map(|d| write_unique_checked(d, stem, bytes)) {
        Some(Ok(p)) => (p, false),
        Some(Err(SaveError::FolderUnusable(e))) => {
            log::warn!("save folder unusable ({e}), using pictures");
            (write_unique(pictures, stem, bytes).map_err(|e| e.to_string())?, true)
        }
        Some(Err(SaveError::WriteFailed(e))) => return Err(e.to_string()),
        None => (write_unique(pictures, stem, bytes).map_err(|e| e.to_string())?, true),
    };
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(SavedFile { name, path: path.to_string_lossy().into_owned(), fell_back })
}

enum SaveError {
    FolderUnusable(std::io::Error),
    WriteFailed(std::io::Error),
}

impl SaveError {
    fn into_io(self) -> std::io::Error {
        match self {
            Self::FolderUnusable(e) | Self::WriteFailed(e) => e,
        }
    }
}

fn is_folder_unusable_error(err: &std::io::Error) -> bool {
    matches!(err.kind(), std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::NotFound)
}

/// 저장 폴더. 빈 값 = 사진 폴더\Shookshok. 폴더를 만들 수 없으면 사진 폴더로(R-OUT-2).
pub struct TauriFiles<R: Runtime> {
    pub app: AppHandle<R>,
}

impl<R: Runtime> TauriFiles<R> {
    fn pictures(&self) -> PathBuf {
        pictures_dir(&self.app)
    }
}

fn write_unique_checked(dir: &Path, stem: &str, bytes: &[u8]) -> Result<PathBuf, SaveError> {
    std::fs::create_dir_all(dir).map_err(SaveError::FolderUnusable)?;
    let dir_s = dir.to_string_lossy();
    let stem = naming::fit_path(&dir_s, stem, "png");
    let start_name = naming::unique_file_name(&stem, "png", |n| dir.join(n).exists());
    // `exists()` 확인과 `create_new(true)` 사이의 TOCTOU 경합에서 `AlreadyExists`가 나면 다음 번호로 재시도한다.
    let start_n = if start_name == format!("{stem}.png") {
        1u32
    } else {
        start_name
            .strip_prefix(&format!("{stem} ("))
            .and_then(|s| s.strip_suffix(").png"))
            .and_then(|n| n.parse::<u32>().ok())
            .unwrap_or(2)
    };
    for n in start_n..10_000 {
        let name = if n == 1 { format!("{stem}.png") } else { format!("{stem} ({n}).png") };
        let path = dir.join(name);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => {
                std::io::Write::write_all(&mut f, bytes).map_err(SaveError::WriteFailed)?;
                return Ok(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) if is_folder_unusable_error(&e) => return Err(SaveError::FolderUnusable(e)),
            Err(e) => return Err(SaveError::WriteFailed(e)),
        }
    }
    Err(SaveError::WriteFailed(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "too many duplicate files",
    )))
}

fn write_unique(dir: &Path, stem: &str, bytes: &[u8]) -> std::io::Result<PathBuf> {
    write_unique_checked(dir, stem, bytes).map_err(SaveError::into_io)
}

impl<R: Runtime> FileSink for TauriFiles<R> {
    fn save_png(&mut self, folder: &str, stem: &str, w: u32, h: u32, bgra: &[u8]) -> Result<SavedFile, String> {
        self.save_png_preserving_alpha(folder, stem, w, h, bgra, false)
    }

    fn save_png_preserving_alpha(&mut self, folder: &str, stem: &str, w: u32, h: u32, bgra: &[u8], has_alpha: bool) -> Result<SavedFile, String> {
        let bytes = encode_png_preserving_alpha(w, h, bgra, has_alpha)?;
        save_png_bytes(&self.pictures(), folder, stem, &bytes)
    }

    fn save_png_to_path(&mut self, path: &str, w: u32, h: u32, bgra: &[u8]) -> Result<SavedFile, String> {
        let bytes = encode_png(w, h, bgra)?;
        let mut target = PathBuf::from(path);
        if target.extension().is_none() {
            target.set_extension("png");
        }
        if let Some(parent) = target.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::write(&target, &bytes).map_err(|e| e.to_string())?;
        let name = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        Ok(SavedFile { name, path: target.to_string_lossy().into_owned(), fell_back: false })
    }

    fn write_case(&mut self, dir: &str, case: &ink_app::case::Case, frames: &[ink_app::Frame]) -> Result<String, String> {
        write_case(Path::new(dir), case, frames)
    }
}

/// 인식 시험 사례: `<id>.json` + 모니터별 무손실 PNG(개발용, `SCREEN_INK_CASE_DIR`).
pub fn write_case(dir: &Path, case: &ink_app::case::Case, frames: &[ink_app::Frame]) -> Result<String, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    for m in &case.monitors {
        let Some(f) = frames.iter().find(|f| f.monitor_id == m.monitor.id) else { continue };
        let png = encode_png(f.width, f.height, &f.bgra)?;
        std::fs::write(dir.join(&m.frame), png).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(case).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{}.json", case.id));
    std::fs::write(&path, json).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().into_owned())
}

pub struct SystemClock;

impl Clock for SystemClock {
    fn local(&self) -> NameContext {
        #[cfg(windows)]
        {
            ink_platform_windows::screen::local_time()
        }
        #[cfg(target_os = "macos")]
        {
            ink_platform_macos::local_time()
        }
        #[cfg(all(not(windows), not(target_os = "macos")))]
        {
            // 어댑터 없는 곳: UTC
            let secs = self.unix();
            let (h, m, s) = ((secs / 3600) % 24, (secs / 60) % 60, secs % 60);
            NameContext { year: 1970, month: 1, day: 1, hour: h as u8, minute: m as u8, second: s as u8, app: None, n: 0 }
        }
    }

    fn unix(&self) -> u64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
    }
}

/// (마지막 번호, 번호 → (폭, 높이, BGRA))
type Thumbs = (u64, HashMap<u64, (u32, u32, Vec<u8>)>);

/// 결과 섬 썸네일(`ink://thumb/<id>`) — 마지막 몇 개만.
#[derive(Default, Clone)]
pub struct ThumbStore(Arc<Mutex<Thumbs>>);

impl ThumbStore {
    pub fn put(&self, w: u32, h: u32, bgra: Vec<u8>) -> u64 {
        let mut g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        g.0 += 1;
        let id = g.0;
        g.1.retain(|k, _| *k + 4 > id);
        g.1.insert(id, (w, h, bgra));
        id
    }

    pub fn bmp(&self, id: u64) -> Option<Vec<u8>> {
        let g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        g.1.get(&id).map(|(w, h, px)| ink_domain::bmp::encode(*w, *h, px))
    }
}

/// 단일 직렬 스레드에서 OS 클립보드 읽기·디코딩·투명 PNG 사전 인코딩을 수행하고 3초 워치독을 감시한다.
pub struct ClipboardWorker {
    tx: mpsc::Sender<(PinReadTicket, Arc<AtomicBool>)>,
    deliver: Arc<dyn Fn(PinReadTicket, ClipboardPinRead) + Send + Sync>,
}

impl ClipboardWorker {
    pub fn new<R: Runtime>(app: AppHandle<R>) -> Self {
        let (tx, rx) = mpsc::channel::<(PinReadTicket, Arc<AtomicBool>)>();
        let deliver_app = app.clone();
        let deliver: Arc<dyn Fn(PinReadTicket, ClipboardPinRead) + Send + Sync> = Arc::new(move |ticket, result| {
            let h = deliver_app.clone();
            let _ = deliver_app.run_on_main_thread(move || {
                h.state::<crate::Ink>().lock().commit_clipboard_pin(ticket, result);
            });
        });

        let worker_deliver = deliver.clone();
        #[cfg(not(target_os = "macos"))]
        let worker_app = app.clone();

        let _ = std::thread::Builder::new().name("screen-ink-clipboard-worker".into()).spawn(move || {
            #[cfg(target_os = "macos")]
            let cache = Mutex::new(ink_platform_macos::clipboard::ClipboardCache::default());
            #[cfg(windows)]
            let cache = Mutex::new(ink_platform_windows::clipboard::ClipboardCache::default());
            #[cfg(all(not(target_os = "macos"), not(windows)))]
            let _ = &worker_app;

            while let Ok((ticket, done)) = rx.recv() {
                if done.load(Ordering::Acquire) {
                    continue;
                }
                let result = {
                    #[cfg(target_os = "macos")]
                    {
                        let (cc, mut res) = ink_platform_macos::clipboard::read_for_pin(&cache);
                        if let ClipboardPinRead::Image { w, h, ref bgra, has_alpha: true, ref mut encoded_png } = res {
                            if encoded_png.is_none() {
                                if let Ok(png) = encode_png_preserving_alpha(w, h, bgra, true) {
                                    let arc = Arc::new(png);
                                    cache.lock().unwrap_or_else(|e| e.into_inner()).set_encoded_png(cc, &arc);
                                    *encoded_png = Some(arc);
                                }
                            }
                        }
                        res
                    }
                    #[cfg(windows)]
                    {
                        let owner = clipboard_owner(&worker_app);
                        let (seq, mut res) = ink_platform_windows::clipboard::read_for_pin(owner, &cache, |bytes| {
                            decode_png_for_pin(bytes).map_err(|e| {
                                if e == "too_large" {
                                    ink_platform_windows::clipboard::DibError::TooLarge
                                } else {
                                    ink_platform_windows::clipboard::DibError::Invalid(e)
                                }
                            })
                        });
                        if let ClipboardPinRead::Image { w, h, ref bgra, has_alpha: true, ref mut encoded_png } = res {
                            if encoded_png.is_none() {
                                if let Ok(png) = encode_png_preserving_alpha(w, h, bgra, true) {
                                    let arc = Arc::new(png);
                                    cache.lock().unwrap_or_else(|e| e.into_inner()).set_encoded_png(seq, &arc);
                                    *encoded_png = Some(arc);
                                }
                            }
                        }
                        res
                    }
                    #[cfg(all(not(target_os = "macos"), not(windows)))]
                    {
                        ClipboardPinRead::Error("clipboard pin not implemented on this platform".into())
                    }
                };
                if !done.swap(true, Ordering::AcqRel) {
                    (worker_deliver)(ticket, result);
                }
            }
        });

        Self { tx, deliver }
    }

    pub fn enqueue(&self, ticket: PinReadTicket) {
        let done = Arc::new(AtomicBool::new(false));
        let watch_done = done.clone();
        let watch_deliver = self.deliver.clone();
        if std::thread::Builder::new()
            .name("screen-ink-clipboard-watchdog".into())
            .spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(3));
                if !watch_done.swap(true, Ordering::AcqRel) {
                    (watch_deliver)(ticket, ClipboardPinRead::TimedOut);
                }
            })
            .is_err()
        {
            log::warn!("failed to spawn clipboard watchdog thread");
        }
        if let Err(e) = self.tx.send((ticket, done.clone())) {
            log::warn!("clipboard worker channel closed: {e}");
            if !done.swap(true, Ordering::AcqRel) {
                (self.deliver)(ticket, ClipboardPinRead::Error("clipboard worker stopped".into()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn png는_rgb로_줄고_다시_읽힌다() {
        let bgra: Vec<u8> = (0..64 * 64).flat_map(|i| [(i % 256) as u8, 0, 255, 0]).collect();
        let p = encode_png(64, 64, &bgra).unwrap();
        assert_eq!(&p[1..4], b"PNG");
        let dec = png::Decoder::new(std::io::Cursor::new(&p));
        let mut r = dec.read_info().unwrap();
        let mut buf = vec![0; r.output_buffer_size().unwrap()];
        let info = r.next_frame(&mut buf).unwrap();
        assert_eq!((info.width, info.height, info.color_type), (64, 64, png::ColorType::Rgb));
        assert_eq!(&buf[0..3], &[255, 0, 0], "BGRA → RGB");
    }

    #[test]
    fn 귀만_투명한_창_그림은_rgba_png() {
        let mut bgra: Vec<u8> = (0..32 * 32).flat_map(|_| [10u8, 20, 30, 255]).collect();
        ink_domain::image::mask_round_corners(&mut bgra, 32, 32, 8);
        let p = encode_png(32, 32, &bgra).unwrap();
        let mut r = png::Decoder::new(std::io::Cursor::new(&p)).read_info().unwrap();
        let mut buf = vec![0; r.output_buffer_size().unwrap()];
        let info = r.next_frame(&mut buf).unwrap();
        assert_eq!(info.color_type, png::ColorType::Rgba);
        assert_eq!(&buf[0..4], &[30, 20, 10, 0], "귀는 투명");
        let mid = (16 * 32 + 16) * 4;
        assert_eq!(&buf[mid..mid + 4], &[30, 20, 10, 255], "가운데는 불투명");
    }

    #[test]
    fn 사례는_json과_모니터별_png로_쓴다() {
        use ink_app::case::{Case, CaseMonitor, CASE_SCHEMA};
        use ink_domain::geometry::{Monitor, PhysPoint, PhysRect};
        let d = std::env::temp_dir().join(format!("screen-ink-case-w-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let mon = Monitor { id: 3, bounds: PhysRect::new(0, 0, 4, 2), work: PhysRect::new(0, 0, 4, 2), scale: 1.0, primary: true };
        let case = Case {
            schema: CASE_SCHEMA,
            id: "c1".into(),
            note: String::new(),
            monitors: vec![CaseMonitor { monitor: mon, frame: Case::frame_name("c1", 3) }],
            cursor: PhysPoint { x: 1, y: 1 },
            windows: vec![],
            elements: Default::default(),
            children: Default::default(),
            points: vec![],
        };
        let frames = [ink_app::Frame { monitor_id: 3, width: 4, height: 2, bgra: std::sync::Arc::new(vec![9; 32]) }];
        let path = write_case(&d, &case, &frames).unwrap();
        assert!(path.ends_with("c1.json"));
        let back: Case = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(back, case);
        assert!(d.join("c1.m3.png").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn 저장은_새_파일로_같은_이름이면_2() {
        let d = std::env::temp_dir().join(format!("screen-ink-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let a = write_unique(&d, "수업_1", b"a").unwrap();
        let b = write_unique(&d, "수업_1", b"b").unwrap();
        assert_eq!(a.file_name().unwrap(), "수업_1.png");
        assert_eq!(b.file_name().unwrap(), "수업_1 (2).png");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn 썸네일은_최근_것만() {
        let t = ThumbStore::default();
        let ids: Vec<u64> = (0..6).map(|_| t.put(1, 1, vec![0, 0, 0, 255])).collect();
        assert!(t.bmp(ids[0]).is_none());
        assert!(t.bmp(ids[5]).is_some());
    }

    #[test]
    fn 동시_저장_경합에서도_두_파일이_같은_폴더에_생긴다() {
        use std::collections::HashSet;
        use std::sync::{Arc, Barrier};

        let base = std::env::temp_dir().join(format!("screen-ink-c2-race-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let target = base.join("target");
        let pictures = base.join("pictures");
        std::fs::create_dir_all(&target).unwrap();
        std::fs::create_dir_all(&pictures).unwrap();
        let target_str = target.to_string_lossy().into_owned();

        for round in 0..10 {
            let stem = format!("Shookshok_20261129_1200{round:02}");
            let barrier = Arc::new(Barrier::new(4));
            let mut handles = Vec::new();
            for worker in 0..4 {
                let b = barrier.clone();
                let pic = pictures.clone();
                let dir = target_str.clone();
                let st = stem.clone();
                handles.push(std::thread::spawn(move || {
                    b.wait();
                    save_png_bytes(&pic, &dir, &st, format!("png-{worker}").as_bytes())
                }));
            }
            let mut names = HashSet::new();
            for h in handles {
                let saved = h.join().unwrap().expect("동시 저장은 모두 성공해야 한다");
                assert!(!saved.fell_back, "사진 폴더로 잘못 대체되면 안 된다: {:?}", saved);
                assert_eq!(Path::new(&saved.path).parent(), Some(target.as_path()));
                assert!(names.insert(saved.name));
            }
            assert_eq!(names.len(), 4);
        }
        assert_eq!(std::fs::read_dir(&pictures).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn 이미_있는_파일_오류는_사진_폴더로_대체하지_않고_폴더_불가일_때만_대체한다() {
        let base = std::env::temp_dir().join(format!("screen-ink-c2-fallback-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let pictures = base.join("pictures");
        let not_a_dir = base.join("file_not_dir");
        std::fs::create_dir_all(&pictures).unwrap();
        std::fs::write(&not_a_dir, b"occupied").unwrap();

        // 대상 폴더 경로가 파일이라 폴더 생성/접근이 불가능할 때는 사진 폴더로 대체한다.
        let saved = save_png_bytes(&pictures, &not_a_dir.to_string_lossy(), "cap", b"png").unwrap();
        assert!(saved.fell_back);
        assert_eq!(Path::new(&saved.path).parent(), Some(pictures.as_path()));

        // AlreadyExists 오류는 폴더 불가 오류가 아니므로 사진 폴더로 대체하지 않는다.
        assert!(!is_folder_unusable_error(&std::io::Error::new(std::io::ErrorKind::AlreadyExists, "exists")));
        assert!(is_folder_unusable_error(&std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied")));
        assert!(is_folder_unusable_error(&std::io::Error::new(std::io::ErrorKind::NotFound, "missing")));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn 맥_빈_클립보드_이미지는_준비_단계에서_거절한다() {
        assert!(prepare_clipboard_image(0, 0, &[], None).is_err());
        assert!(prepare_clipboard_image(0, 0, &[], Some(Vec::new())).is_err());
    }

    #[test]
    fn 균일_반투명_이미지는_preserving_alpha에서_rgba_png로_보존된다() {
        let bgra: Vec<u8> = (0..4 * 4).flat_map(|_| [20u8, 40, 80, 128]).collect();
        let plain = encode_png_preserving_alpha(4, 4, &bgra, false).unwrap();
        let kept = encode_png_preserving_alpha(4, 4, &bgra, true).unwrap();

        let dec_plain = png::Decoder::new(std::io::Cursor::new(&plain)).read_info().unwrap();
        assert_eq!(dec_plain.info().color_type, png::ColorType::Rgb);

        let (w, h, out_bgra, has_alpha) = decode_png_for_pin(&kept).unwrap();
        assert_eq!((w, h, has_alpha), (4, 4, true));
        assert_eq!(&out_bgra[..4], &[20, 40, 80, 128]);
    }

    #[test]
    fn png_디코딩은_크기_상한을_초과하면_거절한다() {
        let mut fake = Vec::new();
        {
            let mut enc = png::Encoder::new(&mut fake, 2, 2);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut w = enc.write_header().unwrap();
            w.write_image_data(&[255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 0, 1, 2, 3, 255]).unwrap();
        }
        let (w, h, bgra, has_alpha) = decode_png_for_pin(&fake).unwrap();
        assert_eq!((w, h, has_alpha), (2, 2, true));
        assert_eq!(&bgra[0..8], &[0, 0, 255, 255, 0, 255, 0, 128]);
    }
}
