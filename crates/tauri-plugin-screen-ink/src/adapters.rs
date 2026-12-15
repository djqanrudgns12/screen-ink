//! 결과 쪽 어댑터: 클립보드(DIB+PNG) · 저장 폴더(PNG, 이름 규칙·중복·260자·사진 폴더 대체) · 시계 · 섬 썸네일.

use ink_app::{Clipboard, ClipboardPinRead, Clock, FileSink, ImageSaveTicket, PinReadTicket, SavedFile};
use ink_domain::naming::{self, NameContext};
use ink_domain::output::{ImageFormat, ImageQuality, SaveImageOpts};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Instant;
use tauri::{AppHandle, Manager, Runtime};

/// BGRA → PNG(RGB, 알파 없음 — R-OUT-3, 빠른 압축).
pub fn encode_png(w: u32, h: u32, bgra: &[u8]) -> Result<Vec<u8>, String> {
    encode_png_with(w, h, bgra, png::Compression::Fast, false)
}

/// BGRA → PNG(RGB 또는 RGBA). `preserve_any_alpha == true`이면 전체 반투명 알파까지 RGBA로 보존한다.
pub fn encode_png_preserving_alpha(w: u32, h: u32, bgra: &[u8], preserve_any_alpha: bool) -> Result<Vec<u8>, String> {
    encode_png_with(w, h, bgra, png::Compression::Fast, preserve_any_alpha)
}

fn required_bgra_len(w: u32, h: u32) -> Result<usize, String> {
    if w == 0 || h == 0 {
        return Err("empty image".into());
    }
    (w as usize)
        .checked_mul(h as usize)
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(|| "image buffer overflow".into())
}

/// BGRA → PNG 인코딩(압축 레벨 · 전 픽셀 반투명 보존 여부 지정).
pub fn encode_png_with(w: u32, h: u32, bgra: &[u8], compression: png::Compression, preserve_all_alpha: bool) -> Result<Vec<u8>, String> {
    let need = required_bgra_len(w, h)?;
    if bgra.len() < need {
        return Err("empty image".into());
    }
    let slice = &bgra[..need];
    let alpha = if preserve_all_alpha {
        ink_domain::image::has_any_transparency(slice)
    } else {
        ink_domain::image::has_mixed_alpha(slice)
    };
    let pixels = if alpha {
        ink_domain::image::bgra_to_rgba(slice)
    } else {
        ink_domain::image::bgra_to_rgb(slice)
    };
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(if alpha { png::ColorType::Rgba } else { png::ColorType::Rgb });
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(compression);
        let mut writer = enc.write_header().map_err(|e| e.to_string())?;
        writer.write_image_data(&pixels).map_err(|e| e.to_string())?;
    }
    Ok(out)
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
    let used_len = frame.buffer_size();
    if frame.color_type != png::ColorType::Rgba || frame.bit_depth != png::BitDepth::Eight {
        return Err(format!("unexpected png format: {:?} {:?}", frame.color_type, frame.bit_depth));
    }
    buf.truncate(used_len);
    for px in buf.chunks_exact_mut(4) {
        px.swap(0, 2); // RGBA → BGRA
    }
    let has_alpha = ink_domain::image::has_any_transparency(&buf);
    Ok((w, h, buf, has_alpha))
}

/// BGRA → JPEG 인코딩(`4:4:4` 텍스트 보호 + `has_alpha` 시 흰색(`#FFFFFF`) 바탕 합성).
pub fn encode_jpeg(w: u32, h: u32, bgra: &[u8], quality: ImageQuality, has_alpha: bool) -> Result<Vec<u8>, String> {
    let need = required_bgra_len(w, h)?;
    if bgra.len() < need {
        return Err("empty image".into());
    }
    if w > 65_535 || h > 65_535 {
        return Err("jpeg dimension limit exceeded".into());
    }
    let slice = &bgra[..need];
    let rgb = if has_alpha && ink_domain::image::has_any_transparency(slice) {
        ink_domain::image::flatten_alpha_white_rgb(slice)
    } else {
        ink_domain::image::bgra_to_rgb(slice)
    };
    let (q, use_444) = quality.jpeg_params();
    let mut out = Vec::new();
    let mut enc = jpeg_encoder::Encoder::new(&mut out, q);
    enc.set_sampling_factor(if use_444 {
        jpeg_encoder::SamplingFactor::R_4_4_4
    } else {
        jpeg_encoder::SamplingFactor::R_4_2_0
    });
    enc.encode(&rgb, w as u16, h as u16, jpeg_encoder::ColorType::Rgb)
        .map_err(|e| e.to_string())?;
    Ok(out)
}

/// BGRA → WebP 손실 인코딩(`16,383px` 상한, `has_alpha` 시 알파 보존).
pub fn encode_webp(w: u32, h: u32, bgra: &[u8], quality: ImageQuality, has_alpha: bool) -> Result<Vec<u8>, String> {
    let need = required_bgra_len(w, h)?;
    if bgra.len() < need {
        return Err("empty image".into());
    }
    if w > 16_383 || h > 16_383 {
        return Err("webp dimension limit exceeded".into());
    }
    let slice = &bgra[..need];
    let q = quality.webp_quality();
    let use_alpha = has_alpha && ink_domain::image::has_any_transparency(slice);
    let encoded = if use_alpha {
        let rgba = ink_domain::image::bgra_to_rgba(slice);
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            webp::Encoder::from_rgba(&rgba, w, h).encode(q).to_vec()
        }))
    } else {
        let rgb = ink_domain::image::bgra_to_rgb(slice);
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            webp::Encoder::from_rgb(&rgb, w, h).encode(q).to_vec()
        }))
    };
    encoded.map_err(|_| "webp encoding failed".into())
}

pub struct EncodedImage {
    pub bytes: Vec<u8>,
    pub format: ImageFormat,
    pub width: u32,
    pub height: u32,
}

/// `downscale_premul` → 해상도 상한 체크(`B-10`) → 포맷별 인코딩.
pub fn encode_image(w: u32, h: u32, bgra: &[u8], opts: &SaveImageOpts, allow_dim_fallback: bool) -> Result<EncodedImage, String> {
    let need = required_bgra_len(w, h)?;
    if bgra.len() < need {
        return Err("empty image".into());
    }
    let (dst_w, dst_h) = opts.target_size(w, h);
    let scaled_storage;
    let src_px = if dst_w != w || dst_h != h {
        scaled_storage = ink_domain::image::downscale_premul(w, h, bgra, dst_w, dst_h);
        &scaled_storage
    } else {
        &bgra[..need]
    };

    let mut fmt = opts.format;
    if let Some(limit) = fmt.max_dimension() {
        if dst_w > limit || dst_h > limit {
            if allow_dim_fallback {
                log::warn!("{} dimension {}x{} exceeds limit {limit}; falling back to png", fmt.as_str(), dst_w, dst_h);
                fmt = ImageFormat::Png;
            } else {
                return Err(format!("{} dimension limit ({limit}px) exceeded", fmt.as_str()));
            }
        }
    }

    let bytes = match fmt {
        ImageFormat::Png => encode_png_with(dst_w, dst_h, src_px, png::Compression::Balanced, opts.has_alpha)?,
        ImageFormat::Jpg => encode_jpeg(dst_w, dst_h, src_px, opts.quality, opts.has_alpha)?,
        ImageFormat::Webp => encode_webp(dst_w, dst_h, src_px, opts.quality, opts.has_alpha)?,
    };
    Ok(EncodedImage { bytes, format: fmt, width: dst_w, height: dst_h })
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

pub(crate) fn encode_clipboard_png(
    w: u32,
    h: u32,
    bgra: &[u8],
    preserve_alpha: bool,
    xmp_attribution: Option<&str>,
) -> Option<Vec<u8>> {
    let mut png = if preserve_alpha {
        encode_png_with(w, h, bgra, png::Compression::Fast, true).ok()?
    } else {
        encode_png(w, h, bgra).ok()?
    };
    if let Some(attr) = xmp_attribution {
        png = crate::elements::xmp::inject_png_xmp(&png, attr);
    }
    Some(png)
}

impl<R: Runtime> Clipboard for TauriClipboard<R> {
    fn set_image(&mut self, w: u32, h: u32, bgra: &[u8]) -> Result<(), String> {
        self.set_image_with_xmp(w, h, bgra, None)
    }

    fn set_image_preserving_alpha(&mut self, w: u32, h: u32, bgra: &[u8]) -> Result<(), String> {
        self.set_image_preserving_alpha_with_xmp(w, h, bgra, None)
    }

    fn set_image_with_xmp(&mut self, w: u32, h: u32, bgra: &[u8], attribution: Option<&str>) -> Result<(), String> {
        ink_app::lock_guard::assert_no_ink_lock("TauriClipboard::set_image_with_xmp");
        let png = encode_clipboard_png(w, h, bgra, false, attribution);
        #[cfg(windows)]
        {
            ink_platform_windows::clipboard::set_image(self.owner(), w, h, bgra, png.as_deref())
        }
        #[cfg(target_os = "macos")]
        {
            ink_platform_macos::clipboard::set_image(w, h, bgra, png.as_deref())
        }
        #[cfg(all(not(windows), not(target_os = "macos")))]
        {
            let _ = (w, h, bgra, png);
            Err("clipboard image not implemented on this platform yet".into())
        }
    }

    fn set_image_preserving_alpha_with_xmp(
        &mut self,
        w: u32,
        h: u32,
        bgra: &[u8],
        attribution: Option<&str>,
    ) -> Result<(), String> {
        ink_app::lock_guard::assert_no_ink_lock("TauriClipboard::set_image_preserving_alpha_with_xmp");
        let png = encode_clipboard_png(w, h, bgra, true, attribution);
        #[cfg(windows)]
        {
            ink_platform_windows::clipboard::set_image(self.owner(), w, h, bgra, png.as_deref())
        }
        #[cfg(target_os = "macos")]
        {
            ink_platform_macos::clipboard::set_image(w, h, bgra, png.as_deref())
        }
        #[cfg(all(not(windows), not(target_os = "macos")))]
        {
            let _ = (w, h, bgra, png);
            Err("clipboard image not implemented on this platform yet".into())
        }
    }

    fn set_text(&mut self, text: &str) -> Result<(), String> {
        ink_app::lock_guard::assert_no_ink_lock("TauriClipboard::set_text");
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

fn resolve_save_dir(base: &Path, date_dir: Option<&str>) -> PathBuf {
    match date_dir.map(str::trim).filter(|s| !s.is_empty()) {
        Some(sub) => base.join(sub),
        None => base.to_path_buf(),
    }
}

/// 인코딩이 끝난 이미지 바이트를 저장 폴더(또는 사진 폴더 대체, `date_dir` 포함)에 기록한다.
pub(crate) fn save_image_bytes(
    pictures: &Path,
    folder: &str,
    stem: &str,
    ext: &str,
    date_dir: Option<&str>,
    bytes: &[u8],
) -> Result<SavedFile, String> {
    let wanted = if folder.trim().is_empty() {
        None
    } else {
        Some(resolve_save_dir(&PathBuf::from(folder), date_dir))
    };
    let pic_dir = resolve_save_dir(pictures, date_dir);
    let (path, fell_back) = match wanted.as_ref().map(|d| write_unique_checked(d, stem, ext, bytes)) {
        Some(Ok(p)) => (p, false),
        Some(Err(SaveError::FolderUnusable(e))) => {
            log::warn!("save folder unusable ({e}), using pictures");
            (write_unique(&pic_dir, stem, ext, bytes).map_err(|e| e.to_string())?, true)
        }
        Some(Err(SaveError::WriteFailed(e))) => return Err(e.to_string()),
        None => (write_unique(&pic_dir, stem, ext, bytes).map_err(|e| e.to_string())?, true),
    };
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(SavedFile { name, path: path.to_string_lossy().into_owned(), fell_back, bytes: bytes.len() as u64 })
}

#[allow(dead_code)]
pub(crate) fn save_png_bytes(pictures: &Path, folder: &str, stem: &str, bytes: &[u8]) -> Result<SavedFile, String> {
    save_image_bytes(pictures, folder, stem, "png", None, bytes)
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
    cached_default_folder: std::sync::OnceLock<String>,
}

impl<R: Runtime> TauriFiles<R> {
    pub fn new(app: AppHandle<R>) -> Self {
        Self {
            app,
            cached_default_folder: std::sync::OnceLock::new(),
        }
    }

    fn pictures(&self) -> PathBuf {
        pictures_dir(&self.app)
    }
}

fn write_unique_checked(dir: &Path, stem: &str, ext: &str, bytes: &[u8]) -> Result<PathBuf, SaveError> {
    std::fs::create_dir_all(dir).map_err(SaveError::FolderUnusable)?;
    let dir_s = dir.to_string_lossy();
    let Some(stem) = naming::fit_path_checked(&dir_s, stem, ext) else {
        return Err(SaveError::FolderUnusable(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "path budget exhausted",
        )));
    };
    let start_name = naming::unique_file_name(&stem, ext, |n| dir.join(n).exists());
    // `exists()` 확인과 `create_new(true)` 사이의 TOCTOU 경합에서 `AlreadyExists`가 나면 다음 번호로 재시도한다.
    let suffix = format!(").{ext}");
    let start_n = if start_name == format!("{stem}.{ext}") {
        1u32
    } else {
        start_name
            .strip_prefix(&format!("{stem} ("))
            .and_then(|s| s.strip_suffix(&suffix))
            .and_then(|n| n.parse::<u32>().ok())
            .unwrap_or(2)
    };
    for n in start_n..10_000 {
        let name = if n == 1 { format!("{stem}.{ext}") } else { format!("{stem} ({n}).{ext}") };
        let path = dir.join(name);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => {
                if let Err(e) = std::io::Write::write_all(&mut f, bytes) {
                    drop(f);
                    let _ = std::fs::remove_file(&path);
                    return Err(SaveError::WriteFailed(e));
                }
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

fn write_unique(dir: &Path, stem: &str, ext: &str, bytes: &[u8]) -> std::io::Result<PathBuf> {
    write_unique_checked(dir, stem, ext, bytes).map_err(SaveError::into_io)
}

/// 일회성 Save As 경로 결정 + 인코딩 + 원자적 저장(`B-09`, `B-10`).
pub fn save_image_to_path_direct(path: &str, w: u32, h: u32, bgra: &[u8], opts: &SaveImageOpts) -> Result<SavedFile, String> {
    save_image_to_path_direct_with_xmp(path, w, h, bgra, opts, None)
}

pub fn save_image_to_path_direct_with_xmp(
    path: &str,
    w: u32,
    h: u32,
    bgra: &[u8],
    opts: &SaveImageOpts,
    xmp_attribution: Option<&str>,
) -> Result<SavedFile, String> {
    let detected = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .and_then(ImageFormat::from_extension);
    let (target, effective_format) = match detected {
        Some(fmt) => (PathBuf::from(path), fmt),
        None => {
            let mut os = std::ffi::OsString::from(path);
            os.push(format!(".{}", opts.format.ext()));
            (PathBuf::from(os), opts.format)
        }
    };
    let mut effective_opts = opts.clone();
    effective_opts.format = effective_format;
    // Save As에서는 확장자와 실제 인코딩 포맷이 불일치하지 않도록 묵시적 PNG 폴백을 금지한다(`B-10`).
    let mut encoded = encode_image(w, h, bgra, &effective_opts, false)?;
    if encoded.format == ImageFormat::Png {
        if let Some(attr) = xmp_attribution {
            encoded.bytes = crate::elements::xmp::inject_png_xmp(&encoded.bytes, attr);
        }
    }
    write_save_as_target(&target, &encoded.bytes)?;
    let name = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(SavedFile {
        name,
        path: target.to_string_lossy().into_owned(),
        fell_back: false,
        bytes: encoded.bytes.len() as u64,
    })
}

/// 자동 저장 이름 정하기~파일 쓰기를 한 줄로 세운다 — 동시에 끝난 두 저장이 같은 순번을 고르지 않게.
static SAVE_NAME_LOCK: Mutex<()> = Mutex::new(());

/// 다른 이름으로 저장 쓰기. 기본은 같은 폴더 임시 파일 → 교체(원자적). 저장 대화상자로 고른 **그 파일에만**
/// 쓰기를 허락하는 환경(macOS 보호 폴더의 사용자 의도 허가 등)은 임시 파일을 막으므로, 아직 아무것도 건드리지
/// 않은 실패(새 파일이거나 임시 파일을 못 만듦)일 때만 고른 경로에 직접 한 번 더 쓴다.
/// 끝내 OS가 거부하면 `SAVE_ERR_PERMISSION` 접두를 붙여 서비스가 전용 안내를 띄우게 한다.
fn write_save_as_target(target: &Path, bytes: &[u8]) -> Result<(), String> {
    let existed = target.exists();
    let atomic_err = match ink_store::write_bytes_atomic(target, bytes) {
        Ok(()) => return Ok(()),
        Err(e) => e,
    };
    let untouched = !existed || atomic_err.starts_with("임시 파일 생성 실패");
    if !untouched {
        return Err(atomic_err);
    }
    match write_direct(target, bytes) {
        Ok(()) => {
            log::info!("save-as: atomic write refused, wrote the chosen file directly");
            Ok(())
        }
        Err(e) => {
            if !existed {
                let _ = std::fs::remove_file(target);
            }
            if e.kind() == std::io::ErrorKind::PermissionDenied {
                Err(format!("{} {atomic_err}; direct: {e}", ink_app::ports::SAVE_ERR_PERMISSION))
            } else {
                Err(format!("{atomic_err}; direct: {e}"))
            }
        }
    }
}

fn write_direct(target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).open(target)?;
    std::io::Write::write_all(&mut f, bytes)?;
    f.sync_all()
}

/// 백그라운드 워커: 일반/토스트/툴바/핀 이미지 인코딩·저장 (`R-LOG-1` 비식별 로그).
/// 자동 저장 티켓(`seq`)이면 서비스 잠금 밖인 여기서 같은 이름 파일을 건너뛰어 `ticket.stem`을 정한다.
pub(crate) fn run_image_save_blocking(pictures: &Path, ticket: &mut ImageSaveTicket) -> Result<SavedFile, String> {
    let t = Instant::now();
    let mut encoded = encode_image(ticket.w, ticket.h, &ticket.bgra, &ticket.opts, true)?;
    if encoded.format == ImageFormat::Png {
        if let Some(attr) = ticket.attribution.as_deref() {
            encoded.bytes = crate::elements::xmp::inject_png_xmp(&encoded.bytes, attr);
        }
    }
    let _name_guard = SAVE_NAME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(spec) = ticket.seq.as_mut() {
        spec.ext = encoded.format.ext().to_string();
        let base = if ticket.folder.trim().is_empty() { pictures.to_path_buf() } else { PathBuf::from(&ticket.folder) };
        let dir = resolve_save_dir(&base, ticket.date_dir.as_deref());
        ticket.resolve_seq(|name| dir.join(name).exists());
    }
    let saved = save_image_bytes(
        pictures,
        &ticket.folder,
        &ticket.stem,
        encoded.format.ext(),
        ticket.date_dir.as_deref(),
        &encoded.bytes,
    )?;
    log::info!(
        "saved {}/{} {}x{} -> {} bytes in {:.0} ms",
        encoded.format.as_str(),
        ticket.opts.quality.as_str(),
        encoded.width,
        encoded.height,
        saved.bytes,
        t.elapsed().as_secs_f64() * 1000.0
    );
    Ok(saved)
}

/// 백그라운드 작업자: 판서 내보내기 이미지를 인코딩하고 서비스 잠금 밖에서 같은 이름 파일을 건너뛴 뒤 저장한다.
#[cfg(test)]
pub(crate) fn save_draw_export_blocking(
    pictures: &Path,
    target: &mut ink_app::DrawSaveTarget,
    w: u32,
    h: u32,
    bgra: &[u8],
) -> Result<SavedFile, String> {
    save_draw_export_blocking_with_xmp(pictures, target, w, h, bgra, None)
}

pub(crate) fn save_draw_export_blocking_with_xmp(
    pictures: &Path,
    target: &mut ink_app::DrawSaveTarget,
    w: u32,
    h: u32,
    bgra: &[u8],
    xmp_attribution: Option<&str>,
) -> Result<SavedFile, String> {
    let mut encoded = encode_image(w, h, bgra, &target.opts, true)?;
    if encoded.format == ImageFormat::Png {
        if let Some(attr) = xmp_attribution {
            encoded.bytes = crate::elements::xmp::inject_png_xmp(&encoded.bytes, attr);
        }
    }
    let _name_guard = SAVE_NAME_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(spec) = target.seq.as_mut() {
        spec.ext = encoded.format.ext().to_string();
        let base = if target.folder.trim().is_empty() { pictures.to_path_buf() } else { PathBuf::from(&target.folder) };
        let dir = resolve_save_dir(&base, target.date_dir.as_deref());
        target.resolve_seq(|name| dir.join(name).exists());
    }
    save_image_bytes(
        pictures,
        &target.folder,
        &target.stem,
        encoded.format.ext(),
        target.date_dir.as_deref(),
        &encoded.bytes,
    )
}

/// 백그라운드 워커: Save As 티켓 경로 직접 저장.
pub(crate) fn run_image_save_to_path_blocking(path: &str, ticket: &ImageSaveTicket) -> Result<SavedFile, String> {
    let t = Instant::now();
    let saved = save_image_to_path_direct_with_xmp(path, ticket.w, ticket.h, &ticket.bgra, &ticket.opts, ticket.attribution.as_deref())?;
    log::info!(
        "saved-as {} {} bytes in {:.0} ms",
        ticket.opts.quality.as_str(),
        saved.bytes,
        t.elapsed().as_secs_f64() * 1000.0
    );
    Ok(saved)
}

impl<R: Runtime> FileSink for TauriFiles<R> {
    fn save_png(&mut self, folder: &str, stem: &str, w: u32, h: u32, bgra: &[u8]) -> Result<SavedFile, String> {
        let bytes = encode_png_with(w, h, bgra, png::Compression::Balanced, false)?;
        save_image_bytes(&self.pictures(), folder, stem, "png", None, &bytes)
    }

    fn save_png_preserving_alpha(&mut self, folder: &str, stem: &str, w: u32, h: u32, bgra: &[u8], has_alpha: bool) -> Result<SavedFile, String> {
        let bytes = encode_png_preserving_alpha(w, h, bgra, has_alpha)?;
        save_image_bytes(&self.pictures(), folder, stem, "png", None, &bytes)
    }

    #[allow(clippy::too_many_arguments)]
    fn save_image(
        &mut self,
        folder: &str,
        stem: &str,
        w: u32,
        h: u32,
        bgra: &[u8],
        opts: &SaveImageOpts,
        date_dir: Option<&str>,
    ) -> Result<SavedFile, String> {
        self.save_image_with_xmp(folder, stem, w, h, bgra, opts, date_dir, None)
    }

    #[allow(clippy::too_many_arguments)]
    fn save_image_with_xmp(
        &mut self,
        folder: &str,
        stem: &str,
        w: u32,
        h: u32,
        bgra: &[u8],
        opts: &SaveImageOpts,
        date_dir: Option<&str>,
        attribution: Option<&str>,
    ) -> Result<SavedFile, String> {
        let mut encoded = encode_image(w, h, bgra, opts, true)?;
        if encoded.format == ImageFormat::Png {
            if let Some(attr) = attribution {
                encoded.bytes = crate::elements::xmp::inject_png_xmp(&encoded.bytes, attr);
            }
        }
        save_image_bytes(&self.pictures(), folder, stem, encoded.format.ext(), date_dir, &encoded.bytes)
    }

    fn save_png_to_path(&mut self, path: &str, w: u32, h: u32, bgra: &[u8]) -> Result<SavedFile, String> {
        save_image_to_path_direct(path, w, h, bgra, &SaveImageOpts::default())
    }

    fn save_image_to_path(
        &mut self,
        path: &str,
        w: u32,
        h: u32,
        bgra: &[u8],
        opts: &SaveImageOpts,
    ) -> Result<SavedFile, String> {
        save_image_to_path_direct(path, w, h, bgra, opts)
    }

    fn save_image_to_path_with_xmp(
        &mut self,
        path: &str,
        w: u32,
        h: u32,
        bgra: &[u8],
        opts: &SaveImageOpts,
        attribution: Option<&str>,
    ) -> Result<SavedFile, String> {
        save_image_to_path_direct_with_xmp(path, w, h, bgra, opts, attribution)
    }

    fn write_case(&mut self, dir: &str, case: &ink_app::case::Case, frames: &[ink_app::Frame]) -> Result<String, String> {
        write_case(Path::new(dir), case, frames)
    }

    fn default_folder(&self) -> String {
        self.cached_default_folder
            .get_or_init(|| self.pictures().to_string_lossy().into_owned())
            .clone()
    }

    fn file_exists(&self, folder: &str, date_dir: Option<&str>, file_name: &str) -> bool {
        let base = if folder.trim().is_empty() {
            self.pictures()
        } else {
            PathBuf::from(folder)
        };
        resolve_save_dir(&base, date_dir).join(file_name).exists()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageStats {
    pub folder: String,
    pub image_count: u64,
    pub exists: bool,
}

fn is_date_folder_name(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b[0..4].iter().all(u8::is_ascii_digit)
        && b[5..7].iter().all(u8::is_ascii_digit)
        && b[8..10].iter().all(u8::is_ascii_digit)
}

fn is_capture_image_file(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp"))
}

/// 저장 폴더(직하 및 `YYYY-MM-DD` 날짜 하위 폴더)에 보관된 캡처 이미지 파일 수를 센다.
pub(crate) fn scan_storage_stats(dir: &Path) -> StorageStats {
    const MAX_ENTRIES: usize = 50_000;
    const MAX_DATE_DIRS: usize = 1_000;

    let folder = dir.to_string_lossy().into_owned();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return StorageStats { folder, image_count: 0, exists: false };
    };

    let mut image_count = 0u64;
    let mut visited = 0usize;
    let mut date_dirs = Vec::new();

    for entry in entries.flatten() {
        if visited >= MAX_ENTRIES {
            break;
        }
        visited += 1;
        let Ok(ft) = entry.file_type() else { continue };
        let path = entry.path();
        if ft.is_file() {
            if is_capture_image_file(&path) {
                image_count += 1;
            }
        } else if ft.is_dir() && date_dirs.len() < MAX_DATE_DIRS && entry.file_name().to_str().is_some_and(is_date_folder_name) {
            date_dirs.push(path);
        }
    }

    for sub in date_dirs {
        let Ok(sub_entries) = std::fs::read_dir(&sub) else { continue };
        for entry in sub_entries.flatten() {
            if visited >= MAX_ENTRIES {
                break;
            }
            visited += 1;
            let Ok(ft) = entry.file_type() else { continue };
            if ft.is_file() && is_capture_image_file(&entry.path()) {
                image_count += 1;
            }
        }
    }

    StorageStats { folder, image_count, exists: true }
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
type Thumbs = (u64, HashMap<u64, (u32, u32, Arc<Vec<u8>>)>);

#[derive(Default)]
struct ThumbStoreInner {
    thumbs: Thumbs,
}

/// 결과 섬 썸네일(`ink://thumb/<id>`) 독립 저장소(최근 캡처 썸네일은 `ink_app::RecentThumbStore`가 맡는다).
/// `Ink::lock()` 밖에서 썸네일 축소·BMP 인코딩을 지연 수행해 전역 잠금 보유를 없앤다.
#[derive(Default, Clone)]
pub struct ThumbStore(Arc<Mutex<ThumbStoreInner>>);

impl ThumbStore {
    pub fn put(&self, w: u32, h: u32, bgra: Vec<u8>) -> u64 {
        let mut g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        g.thumbs.0 += 1;
        let id = g.thumbs.0;
        g.thumbs.1.retain(|k, _| *k + 4 > id);
        g.thumbs.1.insert(id, (w, h, Arc::new(bgra)));
        id
    }

    pub fn bmp(&self, id: u64) -> Option<Vec<u8>> {
        let (w, h, px) = {
            let g = self.0.lock().unwrap_or_else(|e| e.into_inner());
            let (w, h, px) = g.thumbs.1.get(&id)?;
            (*w, *h, Arc::clone(px))
        };
        Some(ink_domain::bmp::encode(w, h, &px))
    }
}

/// 영역 확정 뒤 렌더가 이 시간 안에 끝나지 않으면 그 캡처를 실패로 끝낸다.
/// 렌더 중에는 첫 복사를 지키려고 Esc·추가 확정을 받지 않으므로, 렌더가 멈추면 이것이 유일한 탈출구다.
const RECT_RENDER_LIMIT: std::time::Duration = std::time::Duration::from_secs(5);

/// 막는 작업을 작업 스레드에서 돌리고 상한 안에 끝난 결과만 돌려준다(늦게 끝난 결과는 버린다).
async fn render_within<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
    limit: std::time::Duration,
) -> Result<T, String> {
    match tokio::time::timeout(limit, tauri::async_runtime::spawn_blocking(work)).await {
        Ok(Ok(done)) => Ok(done),
        Ok(Err(e)) => Err(format!("영역 렌더 실패: {e}")),
        Err(_) => Err(format!("영역 렌더가 {} ms 안에 끝나지 않음", limit.as_millis())),
    }
}

#[derive(Default)]
struct RectRenders {
    active: bool,
    next: Option<ink_app::capture::RectRenderJob>,
}

/// 새 캡처는 대기 요청 하나를 교체한다. 앞 결과까지 반영한 뒤 다음 큰 버퍼를 만든다.
pub(crate) fn render_rect<R: Runtime>(app: &AppHandle<R>, job: ink_app::capture::RectRenderJob) {
    if app.try_state::<Mutex<RectRenders>>().is_none() {
        app.manage(Mutex::new(RectRenders::default()));
    }
    let queue = app.state::<Mutex<RectRenders>>();
    {
        let mut queue = queue.lock().unwrap_or_else(|e| e.into_inner());
        queue.next = Some(job);
        if queue.active {
            return;
        }
        queue.active = true;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            let job = {
                let queue = app.state::<Mutex<RectRenders>>();
                let mut queue = queue.lock().unwrap_or_else(|e| e.into_inner());
                let Some(job) = queue.next.take() else {
                    queue.active = false;
                    return;
                };
                job
            };
            let request_id = job.request_id;
            match render_within(move || job.render(), RECT_RENDER_LIMIT).await {
                Ok(commit) => match apply_rect_render(&app, commit).await {
                    Ok(()) => continue,
                    Err(e) => log::error!("영역 렌더 결과 전달 실패: {e}"),
                },
                Err(e) => log::error!("{e}"),
            }
            let fail = Box::new(move |service: &mut ink_app::InkService| {
                service.fail_rect_render(request_id)
            });
            if let Err(e) = apply_rect_render(&app, fail).await {
                log::error!("영역 렌더 실패 알림 전달 실패: {e}");
            }
        }
    });
}

async fn apply_rect_render<R: Runtime>(
    app: &AppHandle<R>,
    commit: ink_app::capture::RectRenderCommit,
) -> Result<(), String> {
    crate::export::on_main_thread(app, move |h| {
        if let Some(ink) = h.try_state::<crate::Ink>() {
            commit_capture(|| commit(&mut ink.lock()));
        }
    })
    .await
}

type DisplayAction = Box<dyn FnOnce()>;

thread_local! {
    static CAPTURE_DISPLAY: std::cell::RefCell<Option<Vec<DisplayAction>>> = const { std::cell::RefCell::new(None) };
}

/// 메인 루프에서 상태 반영이 끝나고 서비스 가드가 풀린 뒤 표시 이벤트를 순서대로 보낸다.
pub(crate) fn commit_capture(commit: impl FnOnce()) {
    struct Restore(Option<Vec<DisplayAction>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            CAPTURE_DISPLAY.with(|slot| slot.replace(self.0.take()));
        }
    }
    let restore = Restore(CAPTURE_DISPLAY.with(|slot| slot.replace(Some(Vec::new()))));
    commit();
    let actions = CAPTURE_DISPLAY.with(|slot| slot.take().unwrap_or_default());
    drop(restore);
    for action in actions {
        action();
    }
}

pub(crate) fn display_capture<C: Clone + 'static, T: Clone + 'static>(
    context: &C,
    payload: &T,
    show: impl FnOnce(&C, &T) + 'static,
) {
    if CAPTURE_DISPLAY.with_borrow(Option::is_none) {
        show(context, payload);
    } else {
        let context = context.clone();
        let payload = payload.clone();
        CAPTURE_DISPLAY.with_borrow_mut(|slot| {
            slot.as_mut()
                .unwrap()
                .push(Box::new(move || show(&context, &payload)));
        });
    }
}

#[test]
fn 영역_결과_표시는_잠금을_놓은_뒤_예약한_순서로_실행한다() {
    let state = Arc::new(Mutex::new(Vec::new()));
    commit_capture(|| {
        let guard = state.lock().unwrap();
        for n in [1, 2] {
            display_capture(&state, &n, |state, n| {
                state.try_lock().expect("표시 중 서비스 접근").push(*n);
            });
        }
        assert!(guard.is_empty());
    });
    assert_eq!(*state.lock().unwrap(), [1, 2]);
}

enum ClipboardTask {
    Read(PinReadTicket, Arc<AtomicBool>),
    Write(ink_app::capture::ClipboardJob),
    Draw(Box<dyn FnOnce() + Send>),
}

/// 단일 직렬 스레드에서 OS 클립보드 읽기·디코딩·투명 PNG 사전 인코딩을 수행하고 3초 워치독을 감시한다.
pub struct ClipboardWorker {
    tx: mpsc::SyncSender<ClipboardTask>,
    deliver: Arc<dyn Fn(PinReadTicket, ClipboardPinRead) + Send + Sync>,
}

impl ClipboardWorker {
    pub fn new<R: Runtime>(app: AppHandle<R>) -> Self {
        // 쓰기 작업 하나가 4K 이미지(약 33 MB)를 들고 있어 대기열 크기로 메모리를 묶는다
        let (tx, rx) = mpsc::sync_channel::<ClipboardTask>(8);
        let deliver_app = app.clone();
        let deliver: Arc<dyn Fn(PinReadTicket, ClipboardPinRead) + Send + Sync> = Arc::new(move |ticket, result| {
            let h = deliver_app.clone();
            let _ = deliver_app.run_on_main_thread(move || {
                h.state::<crate::Ink>().lock().commit_clipboard_pin(ticket, result);
            });
        });

        let worker_deliver = deliver.clone();
        let worker_app = app.clone();

        let _ = std::thread::Builder::new().name("screen-ink-clipboard-worker".into()).spawn(move || {
            #[cfg(target_os = "macos")]
            let cache = Mutex::new(ink_platform_macos::clipboard::ClipboardCache::default());
            #[cfg(windows)]
            let cache = Mutex::new(ink_platform_windows::clipboard::ClipboardCache::default());
            #[cfg(all(not(target_os = "macos"), not(windows)))]
            let _ = &worker_app;

            let mut clipboard = TauriClipboard { app: worker_app.clone() };
            while let Ok(task) = rx.recv() {
                let (ticket, done) = match task {
                    ClipboardTask::Read(ticket, done) => (ticket, done),
                    ClipboardTask::Draw(export) => { export(); continue; }
                    ClipboardTask::Write(job) => {
                        let (complete, result) = job.execute(&mut clipboard);
                        let h = worker_app.clone();
                        let _ = worker_app.run_on_main_thread(move || {
                            if let Some(ink) = h.try_state::<crate::Ink>() {
                                commit_capture(|| complete(&mut ink.lock(), result));
                            }
                        });
                        continue;
                    }
                };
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

    pub async fn draw_copy<T: Send + 'static>(&self, export: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
        let (tx, mut rx) = tauri::async_runtime::channel(1);
        let task = ClipboardTask::Draw(Box::new(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(export));
            let _ = tx.try_send(result.map_err(|_| "clipboard export panicked".to_owned()));
        }));
        match self.tx.try_send(task) {
            Ok(()) => {}
            // 대기열이 차 있으면 블로킹 스레드에서 한 칸이 빌 때까지 기다린다
            Err(mpsc::TrySendError::Full(task)) => {
                let worker = self.tx.clone();
                tauri::async_runtime::spawn_blocking(move || worker.send(task).map_err(|_| ()))
                    .await
                    .map_err(|e| e.to_string())?
                    .map_err(|()| "clipboard worker unavailable".to_owned())?;
            }
            Err(mpsc::TrySendError::Disconnected(_)) => return Err("clipboard worker unavailable".to_owned()),
        }
        rx.recv().await.ok_or_else(|| "clipboard worker stopped".to_owned())?
    }

    pub fn writer(&self) -> impl Fn(ink_app::capture::ClipboardJob) -> Result<(), ink_app::capture::ClipboardJob> + Send + 'static {
        let tx = self.tx.clone();
        // 메인 스레드(Ink 잠금 보유)에서 불린다 — 절대 막혀 기다리지 않는다. 작업자가 창 핸들 조회로
        // 메인을 기다릴 수 있어(Windows hwnd), 여기서 기다리면 서로를 기다리는 교착이 된다. 가득 차면 그 복사만 실패로 안내한다.
        move |job| tx.try_send(ClipboardTask::Write(job)).map_err(|e| match e {
            mpsc::TrySendError::Full(ClipboardTask::Write(job)) | mpsc::TrySendError::Disconnected(ClipboardTask::Write(job)) => job,
            _ => unreachable!(),
        })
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
        // 메인 스레드에서 불릴 수 있으므로 막혀 기다리지 않는다(위 writer와 같은 이유)
        if let Err(e) = self.tx.try_send(ClipboardTask::Read(ticket, done.clone())) {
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
    fn 영역_렌더가_상한_안에_끝나면_결과를_상한을_넘기면_실패를_준다() {
        let quick = tauri::async_runtime::block_on(render_within(|| 7, std::time::Duration::from_secs(2)));
        assert_eq!(quick, Ok(7));
        let started = Instant::now();
        let stuck = tauri::async_runtime::block_on(render_within(
            || std::thread::sleep(std::time::Duration::from_millis(600)),
            std::time::Duration::from_millis(40),
        ));
        assert!(stuck.unwrap_err().contains("40 ms"));
        assert!(started.elapsed() < std::time::Duration::from_millis(500), "상한에서 바로 돌아와야 한다");
        let panicked = tauri::async_runtime::block_on(render_within(
            || -> u8 { panic!("렌더 실패 흉내") },
            std::time::Duration::from_secs(2),
        ));
        assert!(panicked.unwrap_err().starts_with("영역 렌더 실패"));
    }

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
            self_surfaces: Default::default(),
            self_dom: Default::default(),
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
        let a = write_unique(&d, "수업_1", "png", b"a").unwrap();
        let b = write_unique(&d, "수업_1", "png", b"b").unwrap();
        assert_eq!(a.file_name().unwrap(), "수업_1.png");
        assert_eq!(b.file_name().unwrap(), "수업_1 (2).png");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn png_balanced_jpg_webp_인코딩과_둥근모서리_알파_점포함파일명() {
        use ink_domain::output::ScaleMode;
        // 64x64 체크보드 + 둥근 모서리 알파
        let mut bgra = vec![0u8; 64 * 64 * 4];
        for y in 0..64u32 {
            for x in 0..64u32 {
                let i = (y * 64 + x) as usize * 4;
                let v = if ((x / 8) + (y / 8)) % 2 == 0 { 240 } else { 20 };
                bgra[i] = v;
                bgra[i + 1] = 120;
                bgra[i + 2] = 255 - v;
                bgra[i + 3] = 255;
            }
        }
        ink_domain::image::mask_round_corners(&mut bgra, 64, 64, 12);

        // Balanced PNG는 Fast 대비 같거나 더 작고 무손실
        let fast = encode_png_with(64, 64, &bgra, png::Compression::Fast, true).unwrap();
        let bal = encode_image(
            64,
            64,
            &bgra,
            &SaveImageOpts { format: ImageFormat::Png, has_alpha: true, ..Default::default() },
            true,
        )
        .unwrap();
        assert!(bal.bytes.len() <= fast.len(), "fast={} balanced={}", fast.len(), bal.bytes.len());

        // JPG: FF D8 FF 매직바이트, 4:4:4/4:2:0, 모서리는 흰색 바탕 합성
        let jpg = encode_image(
            64,
            64,
            &bgra,
            &SaveImageOpts {
                format: ImageFormat::Jpg,
                quality: ImageQuality::Sharp,
                scale_mode: ScaleMode::Logical1x,
                source_scale: 2.0,
                scale_known: true,
                has_alpha: true,
                ..Default::default()
            },
            true,
        )
        .unwrap();
        assert_eq!((jpg.width, jpg.height), (32, 32));
        assert_eq!(&jpg.bytes[0..3], &[0xFF, 0xD8, 0xFF]);

        // WebP: RIFF....WEBP + 알파 보존
        let webp_out = encode_image(
            64,
            64,
            &bgra,
            &SaveImageOpts {
                format: ImageFormat::Webp,
                quality: ImageQuality::Balanced,
                has_alpha: true,
                ..Default::default()
            },
            true,
        )
        .unwrap();
        assert_eq!(&webp_out.bytes[0..4], b"RIFF");
        assert_eq!(&webp_out.bytes[8..12], b"WEBP");

        // Save As 점 포함 파일명 + 확장자 자동 감지 + 날짜 폴더 + 상한 초과 처리
        let base = std::env::temp_dir().join(format!("screen-ink-save-fmt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();

        let p_jpg = base.join("수업.1차.jpg");
        let r1 = save_image_to_path_direct(&p_jpg.to_string_lossy(), 64, 64, &bgra, &SaveImageOpts::default()).unwrap();
        assert_eq!(r1.name, "수업.1차.jpg");
        assert_eq!(&std::fs::read(&p_jpg).unwrap()[0..3], &[0xFF, 0xD8, 0xFF]);

        let p_dot = base.join("my.report.v2");
        let r2 = save_image_to_path_direct(
            &p_dot.to_string_lossy(),
            64,
            64,
            &bgra,
            &SaveImageOpts { format: ImageFormat::Webp, ..Default::default() },
        )
        .unwrap();
        assert_eq!(r2.name, "my.report.v2.webp");
        assert_eq!(&std::fs::read(base.join("my.report.v2.webp")).unwrap()[8..12], b"WEBP");

        // Save As: WebP 상한(16384px) 초과 시 묵시적 PNG 덮어쓰기 거부 + 기존 파일 손상 없음
        std::fs::write(&p_jpg, b"KEEP_ME").unwrap();
        let big_err = encode_image(
            16_384,
            1,
            &[],
            &SaveImageOpts { format: ImageFormat::Webp, ..Default::default() },
            false,
        );
        assert!(big_err.is_err());
        assert_eq!(std::fs::read(&p_jpg).unwrap(), b"KEEP_ME");

        // 날짜 하위 폴더 저장
        let pics = base.join("pics");
        let r3 = save_image_bytes(&pics, &base.to_string_lossy(), "cap", "jpg", Some("2026-12-01"), &jpg.bytes).unwrap();
        assert!(!r3.fell_back);
        assert!(base.join("2026-12-01").join("cap.jpg").exists());
        assert_eq!(r3.bytes, jpg.bytes.len() as u64);

        let _ = std::fs::remove_dir_all(&base);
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

    #[test]
    fn 저장_폴더_이미지_개수는_직하와_날짜_하위폴더만_센다() {
        let base = std::env::temp_dir().join(format!("screen-ink-storage-stats-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        assert!(!scan_storage_stats(&base).exists);

        let date_dir = base.join("2026-12-01");
        let other_dir = base.join("backup");
        std::fs::create_dir_all(&date_dir).unwrap();
        std::fs::create_dir_all(&other_dir).unwrap();
        std::fs::write(base.join("a.png"), b"1").unwrap();
        std::fs::write(base.join("b.JPG"), b"2").unwrap();
        std::fs::write(base.join("c.webp"), b"3").unwrap();
        std::fs::write(base.join("notes.txt"), b"4").unwrap();
        std::fs::write(base.join("clip.mp4"), b"5").unwrap();
        std::fs::write(date_dir.join("d.jpeg"), b"6").unwrap();
        std::fs::write(other_dir.join("ignored.png"), b"7").unwrap();

        let stats = scan_storage_stats(&base);
        assert!(stats.exists);
        assert_eq!(stats.image_count, 4);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn save_draw_export_blocking은_잠금밖에서_기존파일을_건너뛰고_순번을_갱신한다() {
        let base = std::env::temp_dir().join(format!("screen-ink-draw-export-seq-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let pictures = base.join("pictures");
        std::fs::create_dir_all(&pictures).unwrap();
        for n in 1..=3 {
            std::fs::write(pictures.join(format!("shot-{n}.png")), b"existing").unwrap();
        }
        let spec = ink_app::SaveSeqSpec {
            template: "shot-{n}".into(),
            base: ink_domain::naming::NameContext {
                year: 2026,
                month: 12,
                day: 5,
                hour: 14,
                minute: 0,
                second: 0,
                app: None,
                n: 1,
            },
            start_n: 1,
            ext: "png".into(),
        };
        let mut target = ink_app::DrawSaveTarget {
            folder: pictures.to_string_lossy().into_owned(),
            stem: "shot-1".into(),
            opts: ink_domain::output::SaveImageOpts::default(),
            date_dir: None,
            seq: Some(spec),
        };
        let bgra = vec![255u8; 4 * 4 * 4];
        let saved = save_draw_export_blocking(&pictures, &mut target, 4, 4, &bgra).unwrap();
        assert_eq!(saved.name, "shot-4.png");
        assert_eq!(target.stem, "shot-4");
        assert_eq!(target.seq.as_ref().map(|s| s.start_n), Some(4));
        assert!(pictures.join("shot-4.png").is_file());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn run_image_save_blocking은_티켓별_ccby_출처가_있을때만_png_xmp를_삽입한다() {
        let base = std::env::temp_dir().join(format!("screen-ink-cap-xmp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let bgra = vec![255u8; 4 * 4 * 4];
        let mut ticket_with_attr = ImageSaveTicket {
            req_seq: 1,
            capture_id: 1,
            pin_id: None,
            kind: ink_app::SaveTicketKind::InitialCapture,
            folder: base.to_string_lossy().into_owned(),
            stem: "with-xmp".into(),
            date_dir: None,
            w: 4,
            h: 4,
            bgra: std::sync::Arc::new(bgra.clone()),
            app: None,
            hex: None,
            thumb_url: None,
            occluded_included: false,
            monitor_id: None,
            opts: SaveImageOpts::default(),
            source: ink_app::CaptureToastSource::Region,
            target_folder: base.to_string_lossy().into_owned(),
            can_draw: false,
            copied: false,
            is_toast_trigger: false,
            expected_toast_id: None,
            seq: None,
            attribution: Some("Creator (CC-BY 4.0)".into()),
        };
        let saved_xmp = run_image_save_blocking(&base, &mut ticket_with_attr).unwrap();
        let bytes_xmp = std::fs::read(&saved_xmp.path).unwrap();
        assert!(bytes_xmp.windows(b"XML:com.adobe.xmp".len()).any(|w| w == b"XML:com.adobe.xmp"));
        assert!(bytes_xmp.windows(b"Creator (CC-BY 4.0)".len()).any(|w| w == b"Creator (CC-BY 4.0)"));

        let mut ticket_plain = ticket_with_attr.clone();
        ticket_plain.stem = "plain-no-xmp".into();
        ticket_plain.attribution = None;
        let saved_plain = run_image_save_blocking(&base, &mut ticket_plain).unwrap();
        let bytes_plain = std::fs::read(&saved_plain.path).unwrap();
        assert!(!bytes_plain.windows(b"XML:com.adobe.xmp".len()).any(|w| w == b"XML:com.adobe.xmp"));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn 클립보드_png_인코딩_시_cc_by_요소_출처가_있으면_xmp_청크를_삽입한다() {
        let bgra = vec![120u8; 4 * 4 * 4];
        let png_opaque = encode_clipboard_png(4, 4, &bgra, false, Some("Clip Creator (CC-BY 4.0)"))
            .expect("png encoded");
        assert!(png_opaque.windows(b"XML:com.adobe.xmp".len()).any(|w| w == b"XML:com.adobe.xmp"));
        assert!(png_opaque.windows(b"Clip Creator (CC-BY 4.0)".len()).any(|w| w == b"Clip Creator (CC-BY 4.0)"));

        let png_alpha = encode_clipboard_png(4, 4, &bgra, true, Some("Alpha Author (CC-BY 4.0)"))
            .expect("alpha png encoded");
        assert!(png_alpha.windows(b"XML:com.adobe.xmp".len()).any(|w| w == b"XML:com.adobe.xmp"));
        assert!(png_alpha.windows(b"Alpha Author (CC-BY 4.0)".len()).any(|w| w == b"Alpha Author (CC-BY 4.0)"));

        let png_plain = encode_clipboard_png(4, 4, &bgra, false, None).expect("plain png encoded");
        assert!(!png_plain.windows(b"XML:com.adobe.xmp".len()).any(|w| w == b"XML:com.adobe.xmp"));
    }

}
