//! 클립보드(M6 + 전역 `pin`): `NSPasteboard` 일반 판에 PNG + TIFF(이미지), 글 쓰기 및
//! 작업 스레드 전용 안전 읽기(accessBehavior 선검사 · 비밀 표시 차단 · file-url 2갈래 · ImageIO EXIF 회전 · sRGB 정규화 · Weak 캐시).

use crate::pixels;
use ink_app::ClipboardPinRead;
use ink_domain::pin::{
    classify_text, MAX_CLIPBOARD_TEXT_BYTES, MAX_COMPRESSED_CLIPBOARD_BYTES, MAX_PIN_DIM, MAX_PIN_PIXELS, MAX_UNCOMPRESSED_CLIPBOARD_BYTES,
};
use ink_domain::vault::MAX_TEXT_BYTES;
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::{AnyObject, Bool};
use objc2::{msg_send, sel, AnyThread};
use objc2_app_kit::{
    NSBitmapImageRep, NSPasteboard, NSPasteboardItem, NSPasteboardTypeFileURL, NSPasteboardTypePNG,
    NSPasteboardTypeString, NSPasteboardTypeTIFF, NSWorkspace,
};
use objc2_core_foundation::CFRetained;
use objc2_core_graphics::{CGEvent, CGEventFlags, CGEventTapLocation, CGImage};
use objc2_foundation::{NSArray, NSData, NSError, NSString, NSURL};
use std::ffi::c_void;
use std::sync::{Arc, Mutex, Weak};

/// 동일 `changeCount` 연속 고정 시 디코딩·메모리를 0으로 줄이는 Weak 캐시.
#[derive(Default)]
pub struct ClipboardCache {
    change_count: isize,
    w: u32,
    h: u32,
    has_alpha: bool,
    bgra: Weak<Vec<u8>>,
    encoded_png: Weak<Vec<u8>>,
}

impl ClipboardCache {
    pub fn set_encoded_png(&mut self, change_count: isize, png: &Arc<Vec<u8>>) {
        if self.change_count == change_count {
            self.encoded_png = Arc::downgrade(png);
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ImageDecodeError {
    TooLarge,
    Invalid(String),
}

struct CfOwn(*const c_void);

impl CfOwn {
    unsafe fn from_raw(ptr: *const c_void) -> Option<Self> {
        (!ptr.is_null()).then_some(Self(ptr))
    }

    fn as_ptr(&self) -> *const c_void {
        self.0
    }
}

impl Drop for CfOwn {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: Create/Copy 규칙으로 소유한 CoreFoundation 객체.
            unsafe { CFRelease(self.0) };
        }
    }
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(cf: *const c_void);
    fn CFDictionaryCreate(
        allocator: *const c_void,
        keys: *const *const c_void,
        values: *const *const c_void,
        num_values: isize,
        key_callbacks: *const c_void,
        value_callbacks: *const c_void,
    ) -> *const c_void;
    fn CFDictionaryGetValue(the_dict: *const c_void, key: *const c_void) -> *const c_void;
    fn CFNumberCreate(allocator: *const c_void, the_type: isize, value_ptr: *const c_void) -> *const c_void;
    fn CFNumberGetValue(number: *const c_void, the_type: isize, value_ptr: *mut i64) -> u8;
    static kCFTypeDictionaryKeyCallBacks: u8;
    static kCFTypeDictionaryValueCallBacks: u8;
    static kCFBooleanTrue: *const c_void;
}

#[link(name = "ImageIO", kind = "framework")]
extern "C" {
    fn CGImageSourceCreateWithData(data: *const c_void, options: *const c_void) -> *const c_void;
    fn CGImageSourceGetCount(isrc: *const c_void) -> usize;
    fn CGImageSourceCopyPropertiesAtIndex(isrc: *const c_void, index: usize, options: *const c_void) -> *const c_void;
    fn CGImageSourceCreateThumbnailAtIndex(isrc: *const c_void, index: usize, options: *const c_void) -> *const c_void;
    static kCGImagePropertyPixelWidth: *const c_void;
    static kCGImagePropertyPixelHeight: *const c_void;
    static kCGImagePropertyOrientation: *const c_void;
    static kCGImageSourceCreateThumbnailFromImageAlways: *const c_void;
    static kCGImageSourceCreateThumbnailWithTransform: *const c_void;
    static kCGImageSourceThumbnailMaxPixelSize: *const c_void;
}

const K_CF_NUMBER_SINT64_TYPE: isize = 4;

fn cf_dict_i64(dict: *const c_void, key: *const c_void) -> Option<i64> {
    if dict.is_null() || key.is_null() {
        return None;
    }
    // SAFETY: ImageIO 속성 사전 조회.
    unsafe {
        let num = CFDictionaryGetValue(dict, key);
        if num.is_null() {
            return None;
        }
        let mut val: i64 = 0;
        (CFNumberGetValue(num, K_CF_NUMBER_SINT64_TYPE, &mut val) != 0).then_some(val)
    }
}

/// ImageIO로 이미지 치수·EXIF 회전을 선검사한 뒤 회전 반영 `CGImage`를 sRGB straight BGRA로 변환한다.
pub fn decode_image_bytes(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>, bool), ImageDecodeError> {
    if bytes.is_empty() {
        return Err(ImageDecodeError::Invalid("empty bytes".into()));
    }
    let cf_data = objc2_core_foundation::CFData::from_bytes(bytes);
    decode_cf_data((&*cf_data as *const objc2_core_foundation::CFData).cast())
}

fn decode_cf_data(cf_data_ref: *const c_void) -> Result<(u32, u32, Vec<u8>, bool), ImageDecodeError> {
    // SAFETY: ImageIO Create/Copy 규칙 객체를 CfOwn / CFRetained로 즉시 소유 관리한다.
    let img: CFRetained<CGImage> = unsafe {
        let src = CfOwn::from_raw(CGImageSourceCreateWithData(cf_data_ref, std::ptr::null()))
            .ok_or_else(|| ImageDecodeError::Invalid("CGImageSourceCreateWithData failed".into()))?;
        if CGImageSourceGetCount(src.as_ptr()) == 0 {
            return Err(ImageDecodeError::Invalid("no image frame".into()));
        }
        let props = CfOwn::from_raw(CGImageSourceCopyPropertiesAtIndex(src.as_ptr(), 0, std::ptr::null()))
            .ok_or_else(|| ImageDecodeError::Invalid("missing image properties".into()))?;
        let raw_w = cf_dict_i64(props.as_ptr(), kCGImagePropertyPixelWidth).unwrap_or(0);
        let raw_h = cf_dict_i64(props.as_ptr(), kCGImagePropertyPixelHeight).unwrap_or(0);
        let orient = cf_dict_i64(props.as_ptr(), kCGImagePropertyOrientation).unwrap_or(1);
        let (w, h) = if (5..=8).contains(&orient) { (raw_h, raw_w) } else { (raw_w, raw_h) };
        if w <= 0 || h <= 0 {
            return Err(ImageDecodeError::Invalid("zero image size".into()));
        }
        let (wu, hu) = (w as u64, h as u64);
        if wu > u64::from(MAX_PIN_DIM) || hu > u64::from(MAX_PIN_DIM) || wu.saturating_mul(hu) > MAX_PIN_PIXELS {
            return Err(ImageDecodeError::TooLarge);
        }
        let max_dim = w.max(h);
        let max_num = CfOwn::from_raw(CFNumberCreate(std::ptr::null(), K_CF_NUMBER_SINT64_TYPE, (&max_dim as *const i64).cast()))
            .ok_or_else(|| ImageDecodeError::Invalid("CFNumberCreate failed".into()))?;
        let keys = [
            kCGImageSourceCreateThumbnailFromImageAlways,
            kCGImageSourceCreateThumbnailWithTransform,
            kCGImageSourceThumbnailMaxPixelSize,
        ];
        let vals = [kCFBooleanTrue, kCFBooleanTrue, max_num.as_ptr()];
        let opts = CfOwn::from_raw(CFDictionaryCreate(
            std::ptr::null(),
            keys.as_ptr(),
            vals.as_ptr(),
            keys.len() as isize,
            (&kCFTypeDictionaryKeyCallBacks as *const u8).cast(),
            (&kCFTypeDictionaryValueCallBacks as *const u8).cast(),
        ))
        .ok_or_else(|| ImageDecodeError::Invalid("CFDictionaryCreate failed".into()))?;
        let raw_img = CGImageSourceCreateThumbnailAtIndex(src.as_ptr(), 0, opts.as_ptr());
        let nn = std::ptr::NonNull::new(raw_img as *mut CGImage).ok_or_else(|| ImageDecodeError::Invalid("decode failed".into()))?;
        CFRetained::from_raw(nn)
    };
    let (w, h, bgra, has_alpha) = pixels::srgb_bgra_from_cgimage(&img).ok_or_else(|| ImageDecodeError::Invalid("srgb conversion failed".into()))?;
    if w > MAX_PIN_DIM || h > MAX_PIN_DIM || u64::from(w) * u64::from(h) > MAX_PIN_PIXELS {
        return Err(ImageDecodeError::TooLarge);
    }
    Ok((w, h, bgra, has_alpha))
}

fn pasteboard_access_denied(pb: &NSPasteboard) -> bool {
    // macOS 15.4+/26+ `accessBehavior` 확인: Deny/Never 계열(2 또는 3)인지 동적 조회.
    // 0 = Default, 1 = Ask, 2 = Always, 3 = Never (Apple NSPasteboardAccessBehavior).
    // SAFETY: respondsToSelector 선검사 후 NSInteger 반환 셀렉터 호출.
    unsafe {
        let obj: &AnyObject = &*(pb as *const NSPasteboard).cast::<AnyObject>();
        let sel = sel!(accessBehavior);
        let ok: Bool = msg_send![obj, respondsToSelector: sel];
        if !ok.as_bool() {
            return false;
        }
        let behavior: isize = msg_send![obj, accessBehavior];
        behavior == 3
    }
}

fn is_known_image_extension(path: &std::path::Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "dib" | "tif" | "tiff" | "heic" | "heif" | "avif" | "ico"
    )
}

fn sniff_image_magic(head: &[u8]) -> bool {
    if head.starts_with(b"\x89PNG\r\n\x1a\n")
        || head.starts_with(&[0xFF, 0xD8, 0xFF])
        || head.starts_with(b"GIF87a")
        || head.starts_with(b"GIF89a")
        || head.starts_with(b"BM")
        || head.starts_with(b"II*\x00")
        || head.starts_with(b"MM\x00*")
        || head.starts_with(&[0x00, 0x00, 0x01, 0x00])
    {
        return true;
    }
    if head.len() >= 12 && &head[0..4] == b"RIFF" && &head[8..12] == b"WEBP" {
        return true;
    }
    if head.len() >= 12 && &head[4..8] == b"ftyp" {
        return matches!(&head[8..12], b"heic" | b"heix" | b"hevc" | b"mif1" | b"msf1" | b"avif" | b"avis");
    }
    false
}

fn is_local_image_file(path: &std::path::Path) -> bool {
    if is_known_image_extension(path) {
        return true;
    }
    if let Ok(mut f) = std::fs::File::open(path) {
        use std::io::Read;
        let mut head = [0u8; 16];
        if let Ok(n) = f.read(&mut head) {
            return sniff_image_magic(&head[..n]);
        }
    }
    false
}

fn url_is_local_image(url: &NSURL) -> Result<(std::path::PathBuf, u64), ClipboardPinRead> {
    if !url.isFileURL() {
        return Err(ClipboardPinRead::UnsupportedFile);
    }
    let resolved = url.filePathURL();
    let target = resolved.as_deref().unwrap_or(url);
    let Some(path_ns) = target.path() else {
        return Err(ClipboardPinRead::UnsupportedFile);
    };
    let path = std::path::PathBuf::from(path_ns.to_string());

    // 디렉토리·비정규 파일·네트워크 볼륨·iCloud 미다운로드 확인 (심볼릭 링크 대상 포함)
    let Ok(meta) = std::fs::metadata(&path) else {
        return Err(ClipboardPinRead::UnsupportedFile);
    };
    if meta.is_dir() || !meta.file_type().is_file() {
        return Err(ClipboardPinRead::UnsupportedFile);
    }

    // 오프메인스레드 NSWorkspace UTI 조회 대신 확장자·매직 바이트 선검사(스레드 안전)
    if !is_local_image_file(&path) {
        return Err(ClipboardPinRead::UnsupportedFile);
    }

    // 원격 볼륨 / iCloud 미다운로드 여부 확인
    // SAFETY: NSURL resourceValuesForKeys 공개 메서드.
    let remote_or_cloud = unsafe {
        let local_key = NSString::from_str("NSURLVolumeIsLocalKey");
        let icloud_key = NSString::from_str("NSURLUbiquitousItemDownloadingStatusKey");
        let mut local_val: *mut AnyObject = std::ptr::null_mut();
        let mut dummy_err: *mut NSError = std::ptr::null_mut();
        let ok_local: Bool = msg_send![url, getResourceValue: &mut local_val, forKey: &*local_key, error: &mut dummy_err];
        let non_local = ok_local.as_bool() && !local_val.is_null() && {
            let b: Bool = msg_send![local_val, boolValue];
            !b.as_bool()
        };
        let mut dl_val: *mut AnyObject = std::ptr::null_mut();
        let ok_dl: Bool = msg_send![url, getResourceValue: &mut dl_val, forKey: &*icloud_key, error: &mut dummy_err];
        let not_downloaded = ok_dl.as_bool() && !dl_val.is_null() && {
            let s: &NSString = &*(dl_val as *const NSString);
            s.to_string() == "NSURLUbiquitousItemDownloadingStatusNotDownloaded"
        };
        non_local || not_downloaded
    };
    if remote_or_cloud {
        return Err(ClipboardPinRead::RemoteFile);
    }

    let len = meta.len();
    if len > MAX_COMPRESSED_CLIPBOARD_BYTES as u64 {
        return Err(ClipboardPinRead::TooLarge);
    }
    Ok((path, len))
}

fn read_pasteboard_once(pb: &NSPasteboard, cache: &Mutex<ClipboardCache>) -> (isize, ClipboardPinRead) {
    let cc = pb.changeCount();
    let Some(types) = pb.types() else {
        return (cc, ClipboardPinRead::Empty);
    };
    let type_names: Vec<String> = types.iter().map(|t| t.to_string()).collect();
    if type_names.is_empty() {
        return (cc, ClipboardPinRead::Empty);
    }

    // 1. 비밀/일시 콘텐츠 차단
    if type_names.iter().any(|t| t == "org.nspasteboard.ConcealedType" || t == "org.nspasteboard.TransientType") {
        return (cc, ClipboardPinRead::Concealed);
    }

    // 2. `public.file-url` 2갈래 규칙
    let file_url_type = unsafe { NSPasteboardTypeFileURL.to_string() };
    if type_names.iter().any(|t| t == &file_url_type || t == "public.file-url") {
        let has_icns = type_names.iter().any(|t| t == "com.apple.icns");
        let items: Vec<Retained<NSPasteboardItem>> = pb.pasteboardItems().map(|a| a.iter().collect()).unwrap_or_default();
        let mut urls: Vec<Retained<NSURL>> = Vec::new();
        for item in &items {
            if let Some(s) = item.stringForType(unsafe { NSPasteboardTypeFileURL }) {
                if let Some(u) = NSURL::URLWithString(&s) {
                    urls.push(u);
                }
            }
        }
        let file_urls: Vec<Retained<NSURL>> = urls.iter().filter(|u| u.isFileURL()).cloned().collect();
        if file_urls.len() > 1 {
            return (cc, ClipboardPinRead::UnsupportedFile);
        }
        if let [single] = file_urls.as_slice() {
            // Weak 캐시 히트(동일 changeCount + 살아있는 Arc)
            {
                let g = cache.lock().unwrap_or_else(|e| e.into_inner());
                if g.change_count == cc {
                    if let Some(bgra) = g.bgra.upgrade() {
                        let encoded_png = if g.has_alpha { g.encoded_png.upgrade() } else { None };
                        return (
                            cc,
                            ClipboardPinRead::Image { w: g.w, h: g.h, bgra, has_alpha: g.has_alpha, encoded_png },
                        );
                    }
                }
            }
            match url_is_local_image(single) {
                Ok((path, _)) => match std::fs::read(&path) {
                    Ok(bytes) => {
                        if bytes.len() > MAX_COMPRESSED_CLIPBOARD_BYTES {
                            return (cc, ClipboardPinRead::TooLarge);
                        }
                        return match decode_image_bytes(&bytes) {
                            Ok((w, h, bgra, has_alpha)) => {
                                let arc = Arc::new(bgra);
                                let mut g = cache.lock().unwrap_or_else(|e| e.into_inner());
                                *g = ClipboardCache {
                                    change_count: cc,
                                    w,
                                    h,
                                    has_alpha,
                                    bgra: Arc::downgrade(&arc),
                                    encoded_png: Weak::new(),
                                };
                                (cc, ClipboardPinRead::Image { w, h, bgra: arc, has_alpha, encoded_png: None })
                            }
                            Err(ImageDecodeError::TooLarge) => (cc, ClipboardPinRead::TooLarge),
                            Err(ImageDecodeError::Invalid(_)) => (cc, ClipboardPinRead::UnsupportedFile),
                        };
                    }
                    Err(e) => return (cc, ClipboardPinRead::Error(e.to_string())),
                },
                Err(res) => return (cc, res),
            }
        }
        if has_icns || urls.is_empty() {
            return (cc, ClipboardPinRead::UnsupportedFile);
        }
    }

    // 3. 메모리 이미지 포맷 우선순위 선택
    let candidate_utis = [
        NSString::from_str("public.png"),
        NSString::from_str("public.tiff"),
        NSString::from_str("public.jpeg"),
        NSString::from_str("public.heic"),
        NSString::from_str("com.compuserve.gif"),
    ];
    let candidate_arr = NSArray::from_retained_slice(&candidate_utis);
    if let Some(chosen) = pb.availableTypeFromArray(&candidate_arr) {
        let chosen_str = chosen.to_string();
        // Weak 캐시 히트
        {
            let g = cache.lock().unwrap_or_else(|e| e.into_inner());
            if g.change_count == cc {
                if let Some(bgra) = g.bgra.upgrade() {
                    let encoded_png = if g.has_alpha { g.encoded_png.upgrade() } else { None };
                    return (
                        cc,
                        ClipboardPinRead::Image { w: g.w, h: g.h, bgra, has_alpha: g.has_alpha, encoded_png },
                    );
                }
            }
        }
        if let Some(data) = pb.dataForType(&chosen) {
            let max_raw = if chosen_str == "public.tiff" {
                MAX_UNCOMPRESSED_CLIPBOARD_BYTES
            } else {
                MAX_COMPRESSED_CLIPBOARD_BYTES
            };
            if data.len() > max_raw {
                return (cc, ClipboardPinRead::TooLarge);
            }
            if data.is_empty() {
                return (cc, ClipboardPinRead::Error("empty bytes".into()));
            }
            // NSData와 CFDataRef는 무료 다리(toll-free bridged)이므로 복사 없이 바로 디코딩한다.
            let cf_ref = (&*data as *const NSData).cast::<c_void>();
            return match decode_cf_data(cf_ref) {
                Ok((w, h, bgra, has_alpha)) => {
                    let arc = Arc::new(bgra);
                    let mut g = cache.lock().unwrap_or_else(|e| e.into_inner());
                    *g = ClipboardCache {
                        change_count: cc,
                        w,
                        h,
                        has_alpha,
                        bgra: Arc::downgrade(&arc),
                        encoded_png: Weak::new(),
                    };
                    (cc, ClipboardPinRead::Image { w, h, bgra: arc, has_alpha, encoded_png: None })
                }
                Err(ImageDecodeError::TooLarge) => (cc, ClipboardPinRead::TooLarge),
                Err(ImageDecodeError::Invalid(e)) => (cc, ClipboardPinRead::Error(e)),
            };
        }
    }

    // 4. 평문 텍스트 (색상 vs 메모 분류, 64 KiB 절단)
    if let Some(text_ns) = unsafe { pb.stringForType(NSPasteboardTypeString) } {
        let s = text_ns.to_string();
        let bounded = ink_domain::pin::truncate_utf8_bytes(&s, MAX_CLIPBOARD_TEXT_BYTES);
        return match classify_text(bounded) {
            ink_domain::pin::ClassifiedText::Empty => (cc, ClipboardPinRead::Empty),
            ink_domain::pin::ClassifiedText::Color(c) => (cc, ClipboardPinRead::Color(c)),
            ink_domain::pin::ClassifiedText::Text { full, display, truncated_lines, truncated_chars } => {
                (cc, ClipboardPinRead::Text { full, display, truncated_lines, truncated_chars })
            }
        };
    }

    (cc, ClipboardPinRead::Empty)
}

/// 작업 스레드에서 호출: `NSPasteboard::generalPasteboard()`에서 핀용 콘텐츠를 안전하게 읽는다.
pub fn read_for_pin(cache: &Mutex<ClipboardCache>) -> (isize, ClipboardPinRead) {
    autoreleasepool(|_| {
        let pb = NSPasteboard::generalPasteboard();
        if pasteboard_access_denied(&pb) {
            return (pb.changeCount(), ClipboardPinRead::AccessDenied);
        }
        let (cc1, res1) = read_pasteboard_once(&pb, cache);
        if pb.changeCount() != cc1 {
            return read_pasteboard_once(&pb, cache);
        }
        (cc1, res1)
    })
}

/// 클립보드 보관함 백그라운드 수집 결과(타 앱 창 제목은 포함하지 않는다).
#[derive(Clone, Debug)]
pub enum VaultClipboardRead {
    Empty,
    IgnoredFile,
    Concealed,
    AccessDenied,
    TooLarge,
    Text {
        raw: String,
        owner_app: Option<String>,
    },
    Image {
        w: u32,
        h: u32,
        bgra: Vec<u8>,
        has_alpha: bool,
        owner_app: Option<String>,
    },
    Error(String),
}

fn frontmost_app_name() -> Option<String> {
    let ws = NSWorkspace::sharedWorkspace();
    let app = ws.frontmostApplication()?;
    app.bundleURL()
        .and_then(|u| u.lastPathComponent())
        .or_else(|| app.executableURL().and_then(|u| u.lastPathComponent()))
        .or_else(|| app.localizedName())
        .map(|s| s.to_string())
        .filter(|s| !s.trim().is_empty())
}

fn read_vault_from_pasteboard(
    pb: &NSPasteboard,
    ignore_concealed: bool,
    owner_app: Option<String>,
) -> (isize, VaultClipboardRead) {
    let cc = pb.changeCount();
    let Some(types) = pb.types() else {
        return (cc, VaultClipboardRead::Empty);
    };
    let type_names: Vec<String> = types.iter().map(|t| t.to_string()).collect();
    if type_names.is_empty() {
        return (cc, VaultClipboardRead::Empty);
    }

    if ignore_concealed
        && type_names.iter().any(|t| {
            t == "org.nspasteboard.ConcealedType"
                || t == "org.nspasteboard.TransientType"
                || t == "org.nspasteboard.AutoGeneratedType"
        })
    {
        return (cc, VaultClipboardRead::Concealed);
    }

    // 파일·폴더 URL 목록은 본문 수집에서 제외한다.
    let file_url_type = unsafe { NSPasteboardTypeFileURL.to_string() };
    if type_names
        .iter()
        .any(|t| t == &file_url_type || t == "public.file-url")
    {
        return (cc, VaultClipboardRead::IgnoredFile);
    }

    let candidate_utis = [
        NSString::from_str("public.png"),
        NSString::from_str("public.tiff"),
        NSString::from_str("public.jpeg"),
        NSString::from_str("public.heic"),
    ];
    let candidate_arr = NSArray::from_retained_slice(&candidate_utis);
    if let Some(chosen) = pb.availableTypeFromArray(&candidate_arr) {
        let chosen_str = chosen.to_string();
        if let Some(data) = pb.dataForType(&chosen) {
            let max_raw = if chosen_str == "public.tiff" {
                MAX_UNCOMPRESSED_CLIPBOARD_BYTES
            } else {
                MAX_COMPRESSED_CLIPBOARD_BYTES
            };
            if data.len() > max_raw {
                return (cc, VaultClipboardRead::TooLarge);
            }
            if data.is_empty() {
                return (cc, VaultClipboardRead::Error("empty bytes".into()));
            }
            let cf_ref = (&*data as *const NSData).cast::<c_void>();
            return match decode_cf_data(cf_ref) {
                Ok((w, h, bgra, has_alpha)) => (
                    cc,
                    VaultClipboardRead::Image {
                        w,
                        h,
                        bgra,
                        has_alpha,
                        owner_app,
                    },
                ),
                Err(ImageDecodeError::TooLarge) => (cc, VaultClipboardRead::TooLarge),
                Err(ImageDecodeError::Invalid(e)) => (cc, VaultClipboardRead::Error(e)),
            };
        }
    }

    if let Some(text_ns) = unsafe { pb.stringForType(NSPasteboardTypeString) } {
        let raw = text_ns.to_string();
        // 과도한 메모리 복사를 막기 위해 원문 상한은 8배(1MiB)로 둔다.
        let bounded = ink_domain::pin::truncate_utf8_bytes(&raw, MAX_TEXT_BYTES * 8).to_string();
        return (
            cc,
            VaultClipboardRead::Text {
                raw: bounded,
                owner_app,
            },
        );
    }

    (cc, VaultClipboardRead::Empty)
}

/// 작업 스레드에서 호출: 보관함용 클립보드 읽기(`accessBehavior` 선검사 · 비밀 토글 존중).
pub fn read_for_vault(ignore_concealed: bool) -> (isize, VaultClipboardRead) {
    autoreleasepool(|_| {
        let pb = NSPasteboard::generalPasteboard();
        if pasteboard_access_denied(&pb) {
            return (pb.changeCount(), VaultClipboardRead::AccessDenied);
        }
        let owner_app = frontmost_app_name();
        let (cc1, res1) = read_vault_from_pasteboard(&pb, ignore_concealed, owner_app.clone());
        if pb.changeCount() != cc1 {
            return read_vault_from_pasteboard(&pb, ignore_concealed, owner_app);
        }
        (cc1, res1)
    })
}

/// 현재 시스템 클립보드 changeCount를 읽는다(콘텐츠 본문 미접근).
pub fn change_count() -> isize {
    autoreleasepool(|_| NSPasteboard::generalPasteboard().changeCount())
}

/// 시스템 클립보드를 비우고 새 changeCount를 반환한다.
pub fn clear_clipboard() -> isize {
    autoreleasepool(|_| {
        let pb = NSPasteboard::generalPasteboard();
        pb.clearContents();
        pb.changeCount()
    })
}

/// 자동 붙여넣기(토글 ON) 시 손쉬운 사용 권한이 있으면 `⌘V` 1회를 전송한다. 미허용 시 `Ok(false)` 폴백.
pub fn send_paste_cmd_v() -> Result<bool, String> {
    if !crate::permissions::accessibility() {
        return Ok(false);
    }
    const KVK_ANSI_V: u16 = 9;
    let Some(down) = CGEvent::new_keyboard_event(None, KVK_ANSI_V, true) else {
        return Err("CGEvent key down failed".into());
    };
    CGEvent::set_flags(Some(&down), CGEventFlags::MaskCommand);
    let Some(up) = CGEvent::new_keyboard_event(None, KVK_ANSI_V, false) else {
        return Err("CGEvent key up failed".into());
    };
    CGEvent::set_flags(Some(&up), CGEventFlags::MaskCommand);
    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&down));
    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&up));
    Ok(true)
}

/// macOS `NSPasteboard.changeCount()` 450ms 주기 감시자(일시 중지·비활성 중 본문 미접근).
pub struct MacClipboardWatcher {
    running: std::sync::Arc<std::sync::atomic::AtomicBool>,
    active: std::sync::Arc<std::sync::atomic::AtomicBool>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl MacClipboardWatcher {
    pub fn start(
        active: bool,
        on_change: impl Fn(isize) + Send + 'static,
    ) -> Result<Self, String> {
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Arc;

        let running = Arc::new(AtomicBool::new(true));
        let active_flag = Arc::new(AtomicBool::new(active));
        let r = running.clone();
        let a = active_flag.clone();
        let initial_cc = change_count();

        let join = std::thread::Builder::new()
            .name("ink-mac-clip-watcher".into())
            .spawn(move || {
                let mut last_cc = initial_cc;
                while r.load(Ordering::Acquire) {
                    std::thread::sleep(std::time::Duration::from_millis(450));
                    if !r.load(Ordering::Acquire) {
                        break;
                    }
                    if !a.load(Ordering::Acquire) {
                        continue;
                    }
                    let cc = change_count();
                    if cc != last_cc {
                        last_cc = cc;
                        on_change(cc);
                    }
                }
            })
            .map_err(|e| format!("spawn mac clipboard watcher: {e}"))?;

        Ok(Self {
            running,
            active: active_flag,
            join: Some(join),
        })
    }

    pub fn set_active(&self, active: bool) {
        self.active.store(active, std::sync::atomic::Ordering::Release);
    }
}

impl Drop for MacClipboardWatcher {
    fn drop(&mut self) {
        self.running.store(false, std::sync::atomic::Ordering::Release);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

/// 작업 스레드에서 BGRA → TIFF 바이트만 미리 만든다(메인 스레드 부하 절감).
pub fn tiff_from_bgra(w: u32, h: u32, bgra: &[u8]) -> Option<Vec<u8>> {
    let need = (w as usize).checked_mul(h as usize)?.checked_mul(4)?;
    if w == 0 || h == 0 || bgra.len() < need {
        return None;
    }
    objc2::rc::autoreleasepool(|_| {
        pixels::image_from_bgra(w, h, bgra)
            .and_then(|cg| NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &cg).TIFFRepresentation())
            .map(|d| d.to_vec())
    })
}

pub fn set_image(w: u32, h: u32, bgra: &[u8], png: Option<&[u8]>) -> Result<(), String> {
    autoreleasepool(|_| write_image(&NSPasteboard::generalPasteboard(), w, h, bgra, png))
}

/// 메인 스레드에서 미리 만든 PNG·TIFF 바이트를 일반 클립보드에 올린다.
pub fn set_prepared_image(png: Option<&[u8]>, tiff: Option<&[u8]>) -> Result<(), String> {
    write_prepared_image(&NSPasteboard::generalPasteboard(), png, tiff)
}

fn write_prepared_image(pb: &NSPasteboard, png: Option<&[u8]>, tiff: Option<&[u8]>) -> Result<(), String> {
    let png = png.filter(|b| !b.is_empty());
    let tiff = tiff.filter(|b| !b.is_empty());
    if png.is_none() && tiff.is_none() {
        return Err("empty clipboard image".into());
    }
    pb.clearContents();
    let mut wrote = false;
    // SAFETY: 형식 이름은 AppKit 상수.
    unsafe {
        if let Some(png) = png {
            wrote |= pb.setData_forType(Some(&NSData::with_bytes(png)), NSPasteboardTypePNG);
        }
        if let Some(t) = tiff {
            wrote |= pb.setData_forType(Some(&NSData::with_bytes(t)), NSPasteboardTypeTIFF);
        }
    }
    if wrote {
        Ok(())
    } else {
        Err("pasteboard refused image".into())
    }
}

fn write_image(pb: &NSPasteboard, w: u32, h: u32, bgra: &[u8], png: Option<&[u8]>) -> Result<(), String> {
    let Some(need) = (w as usize).checked_mul(h as usize).and_then(|px| px.checked_mul(4)) else {
        return Err("image too large".into());
    };
    if w == 0 || h == 0 || bgra.len() < need {
        return Err("empty image".into());
    }
    let tiff = tiff_from_bgra(w, h, bgra);
    write_prepared_image(pb, png, tiff.as_deref())
}

pub fn set_text(text: &str) -> Result<(), String> {
    autoreleasepool(|_| write_text(&NSPasteboard::generalPasteboard(), text))
}

fn write_text(pb: &NSPasteboard, text: &str) -> Result<(), String> {
    pb.clearContents();
    // SAFETY: 형식 이름은 AppKit 상수.
    if unsafe { pb.setString_forType(&NSString::from_str(text), NSPasteboardTypeString) } {
        Ok(())
    } else {
        Err("pasteboard refused text".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 사용자 클립보드는 건드리지 않는다 — 이름 없는 임시 판에 쓰고 읽어 본 뒤 지운다.
    #[test]
    fn 이미지는_tiff와_png로_크기_그대로_글은_그대로() {
        let pb = NSPasteboard::pasteboardWithUniqueName();
        let (w, h) = (7u32, 3u32);
        let mut bgra = vec![0u8; (w * h * 4) as usize];
        for (i, px) in bgra.chunks_exact_mut(4).enumerate() {
            px.copy_from_slice(&[(i * 10) as u8, 0x40, 0xC0, 255]);
        }
        write_image(&pb, w, h, &bgra, Some(&[0x89, b'P', b'N', b'G'])).unwrap();
        // SAFETY: 형식 이름은 AppKit 상수.
        let (tiff, png) = unsafe { (pb.dataForType(NSPasteboardTypeTIFF), pb.dataForType(NSPasteboardTypePNG)) };
        let rep = NSBitmapImageRep::imageRepWithData(&tiff.expect("TIFF")).expect("TIFF 읽기");
        assert_eq!((rep.pixelsWide(), rep.pixelsHigh()), (w as isize, h as isize));
        // 첫 화소 색이 그대로(sRGB, 알파 없음): B=0 G=0x40 R=0xC0
        let p = rep.bitmapData();
        let first = unsafe { std::slice::from_raw_parts(p, 4) };
        assert_eq!(&first[..3], &[0xC0, 0x40, 0x00], "RGB 순서로 저장");
        assert_eq!(png.expect("PNG").len(), 4);
        write_text(&pb, "#C04000").unwrap();
        // SAFETY: 형식 이름은 AppKit 상수.
        let text = unsafe { pb.stringForType(NSPasteboardTypeString) }.map(|s| s.to_string());
        assert_eq!(text.as_deref(), Some("#C04000"));
        // SAFETY: NSPasteboard 공개 메서드(임시 판을 지운다).
        unsafe {
            let _: () = objc2::msg_send![&*pb, releaseGlobally];
        }
        assert!(write_image(&pb, 0, 0, &[], None).is_err());
    }

    #[test]
    fn 준비된_클립보드_이미지는_기존_write_image와_결과가_같다() {
        let (w, h) = (5u32, 4u32);
        let mut bgra = vec![0u8; (w * h * 4) as usize];
        for (i, px) in bgra.chunks_exact_mut(4).enumerate() {
            px.copy_from_slice(&[(i * 7) as u8, 0x80, 0x20, 255]);
        }
        let png = [0x89u8, b'P', b'N', b'G'];
        let pb_sync = NSPasteboard::pasteboardWithUniqueName();
        let pb_prep = NSPasteboard::pasteboardWithUniqueName();

        write_image(&pb_sync, w, h, &bgra, Some(&png)).unwrap();
        let tiff = tiff_from_bgra(w, h, &bgra);
        write_prepared_image(&pb_prep, Some(&png), tiff.as_deref()).unwrap();

        // SAFETY: 형식 이름은 AppKit 상수.
        unsafe {
            assert_eq!(pb_sync.dataForType(NSPasteboardTypePNG).unwrap().to_vec(), pb_prep.dataForType(NSPasteboardTypePNG).unwrap().to_vec());
            assert_eq!(pb_sync.dataForType(NSPasteboardTypeTIFF).unwrap().to_vec(), pb_prep.dataForType(NSPasteboardTypeTIFF).unwrap().to_vec());
            let _: () = objc2::msg_send![&*pb_sync, releaseGlobally];
            let _: () = objc2::msg_send![&*pb_prep, releaseGlobally];
        }
    }

    #[test]
    fn 빈_준비_이미지는_기존_클립보드를_지우지_않고_오류를_돌려준다() {
        let pb = NSPasteboard::pasteboardWithUniqueName();
        write_text(&pb, "keep-me").unwrap();

        assert!(write_prepared_image(&pb, None, None).is_err());
        assert!(write_prepared_image(&pb, Some(&[]), Some(&[])).is_err());

        // SAFETY: 형식 이름은 AppKit 상수.
        let text = unsafe { pb.stringForType(NSPasteboardTypeString) }.map(|s| s.to_string());
        assert_eq!(text.as_deref(), Some("keep-me"));
        // SAFETY: 임시 판을 지운다.
        unsafe {
            let _: () = objc2::msg_send![&*pb, releaseGlobally];
        }
    }

    #[repr(C)]
    #[derive(Default)]
    struct TaskVmInfo {
        virtual_size: u64,
        region_count: i32,
        page_size: i32,
        resident_size: u64,
        resident_size_peak: u64,
        device: u64,
        device_peak: u64,
        internal: u64,
        internal_peak: u64,
        external: u64,
        external_peak: u64,
        reusable: u64,
        reusable_peak: u64,
        purgeable_volatile_pmap: u64,
        purgeable_volatile_resident: u64,
        purgeable_volatile_virtual: u64,
        compressed: u64,
        compressed_peak: u64,
        compressed_lifetime: u64,
        phys_footprint: u64,
        min_address: u64,
        max_address: u64,
        ledger_phys_footprint_peak: i64,
        ledger_purgeable_nonvolatile: i64,
        ledger_purgeable_volatile: i64,
        ledger_purgeable_nonvolatile_compressed: i64,
        ledger_alternate_accounting: i64,
        ledger_alternate_accounting_compressed: i64,
        ledger_iokit_mapped: i64,
        ledger_page_table: i64,
        ledger_neural_footprint: i64,
        ledger_neural_footprint_peak: i64,
        limit_bytes_remaining: u64,
        decompressions: i32,
        _pad: i32,
    }

    extern "C" {
        static mach_task_self_: u32;
        fn task_info(target_task: u32, flavor: u32, task_info_out: *mut u32, task_info_count: *mut u32) -> i32;
    }

    fn current_phys_footprint() -> u64 {
        const TASK_VM_INFO: u32 = 22;
        let mut info = TaskVmInfo::default();
        let mut count = (std::mem::size_of::<TaskVmInfo>() / std::mem::size_of::<u32>()) as u32;
        // SAFETY: 커널이 `TaskVmInfo` 크기만큼만 채운다.
        let kr = unsafe { task_info(mach_task_self_, TASK_VM_INFO, (&mut info as *mut TaskVmInfo).cast(), &mut count) };
        assert_eq!(kr, 0, "task_info 실패: {kr}");
        info.phys_footprint
    }

    #[test]
    fn 작업_스레드_반복_tiff_생성은_autoreleasepool로_메모리를_누적하지_않는다() {
        let (w, h) = (1024u32, 1024u32);
        let mut bgra = vec![0u8; (w * h * 4) as usize];
        for (i, px) in bgra.chunks_exact_mut(4).enumerate() {
            px.copy_from_slice(&[(i % 251) as u8, ((i / 3) % 251) as u8, ((i / 7) % 251) as u8, 255]);
        }

        let growth = std::thread::spawn(move || {
            // 워밍업 2회 뒤 기준 측정
            for _ in 0..2 {
                let tiff = tiff_from_bgra(w, h, &bgra).expect("tiff");
                assert!(!tiff.is_empty());
            }
            let before = current_phys_footprint();
            for _ in 0..24 {
                let tiff = tiff_from_bgra(w, h, &bgra).expect("tiff");
                assert!(tiff.len() > 8);
            }
            let after = current_phys_footprint();
            after.saturating_sub(before)
        })
        .join()
        .unwrap();

        // autoreleasepool이 없으면 ~1024*1024*4 * 24 = ~96 MiB 이상(NSData/NSBitmapImageRep 포함) 누적된다.
        assert!(growth < 24 * 1024 * 1024, "작업 스레드 phys_footprint 증가가 너무 큼: {} MiB", growth as f64 / (1024.0 * 1024.0));
    }

    #[test]
    fn 임시_보드에서_concealed_색상_글_빈보드를_정확히_분류한다() {
        let pb = NSPasteboard::pasteboardWithUniqueName();
        let cache = Mutex::new(ClipboardCache::default());

        // 1) 빈 보드
        pb.clearContents();
        assert!(matches!(read_pasteboard_once(&pb, &cache).1, ClipboardPinRead::Empty));

        // 2) 색상 텍스트
        write_text(&pb, "  #ff9f0a  ").unwrap();
        match read_pasteboard_once(&pb, &cache).1 {
            ClipboardPinRead::Color(c) => assert_eq!(c.hex, "#FF9F0A"),
            other => panic!("expected Color, got {other:?}"),
        }

        // 3) 일반 텍스트(64 KiB 상한 검증)
        let big = "a".repeat(MAX_CLIPBOARD_TEXT_BYTES + 100);
        write_text(&pb, &big).unwrap();
        match read_pasteboard_once(&pb, &cache).1 {
            ClipboardPinRead::Text { full, .. } => assert_eq!(full.len(), MAX_CLIPBOARD_TEXT_BYTES),
            other => panic!("expected Text, got {other:?}"),
        }

        // 4) 비밀 표시(ConcealedType) 차단 — 텍스트가 같이 있어도 차단
        pb.clearContents();
        let concealed = NSString::from_str("org.nspasteboard.ConcealedType");
        unsafe {
            pb.setString_forType(&NSString::from_str("secret-pw"), NSPasteboardTypeString);
            pb.setData_forType(Some(&NSData::with_bytes(b"1")), &concealed);
        }
        assert!(matches!(read_pasteboard_once(&pb, &cache).1, ClipboardPinRead::Concealed));

        // 5) Weak 캐시 + TIFF 이미지 읽기
        let (w, h) = (4u32, 3u32);
        let mut bgra = vec![0u8; (w * h * 4) as usize];
        for px in bgra.chunks_exact_mut(4) {
            px.copy_from_slice(&[0x10, 0x80, 0xF0, 255]);
        }
        write_image(&pb, w, h, &bgra, None).unwrap();
        let (cc1, res1) = read_pasteboard_once(&pb, &cache);
        let held_arc = match res1 {
            ClipboardPinRead::Image { w: rw, h: rh, bgra: arc, has_alpha, .. } => {
                assert_eq!((rw, rh, has_alpha), (4, 3, false));
                assert_eq!(&arc[0..4], &[0x10, 0x80, 0xF0, 255]);
                arc
            }
            other => panic!("expected Image, got {other:?}"),
        };
        let (cc2, res2) = read_pasteboard_once(&pb, &cache);
        assert_eq!(cc1, cc2);
        match res2 {
            ClipboardPinRead::Image { bgra: arc, .. } => {
                assert_eq!(Arc::as_ptr(&arc) as usize, Arc::as_ptr(&held_arc) as usize, "같은 changeCount에서는 Arc 재사용");
            }
            other => panic!("expected cached Image, got {other:?}"),
        }
        drop(held_arc);
        // 핀이 전부 닫히고 약한 참조만 남으면 upgrade 불가 → RAM 반환
        assert!(cache.lock().unwrap().bgra.upgrade().is_none());

        // 6) 로컬 비이미지 파일 URL(.txt)은 텍스트 폴백 없이 UnsupportedFile
        let tmp = std::env::temp_dir().join(format!("shookshok-clip-test-{}.txt", std::process::id()));
        std::fs::write(&tmp, "not an image").unwrap();
        let url = NSURL::fileURLWithPath(&NSString::from_str(&tmp.to_string_lossy()));
        pb.clearContents();
        unsafe {
            if let Some(abs) = url.absoluteString() {
                pb.setString_forType(&abs, NSPasteboardTypeFileURL);
            }
            pb.setString_forType(&NSString::from_str(tmp.file_name().unwrap().to_str().unwrap()), NSPasteboardTypeString);
        }
        assert!(matches!(read_pasteboard_once(&pb, &cache).1, ClipboardPinRead::UnsupportedFile));
        let _ = std::fs::remove_file(&tmp);

        unsafe {
            let _: () = objc2::msg_send![&*pb, releaseGlobally];
        }
    }

    #[test]
    fn cgimage_알파_png_변환은_투명도를_보존한다() {
        let (w, h) = (8u32, 8u32);
        let bgra: Vec<u8> = (0..w * h).flat_map(|_| [200u8, 100, 50, 128]).collect();
        let img = pixels::image_from_bgra(w, h, &bgra).unwrap();
        let (ow, oh, out, has_alpha) = pixels::srgb_bgra_from_cgimage(&img).unwrap();
        assert_eq!((ow, oh, has_alpha), (8, 8, false));
        assert_eq!(out.len(), (w * h * 4) as usize);
    }

    #[test]
    fn 로컬_이미지_판별은_심볼릭_링크와_매직_바이트를_지원하고_텍스트는_거부한다() {
        let dir = std::env::temp_dir().join(format!("shookshok-clip-magic-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let png_target = dir.join("target.png");
        std::fs::write(&png_target, b"\x89PNG\r\n\x1a\npayload").unwrap();
        let png_link = dir.join("alias.bin");
        #[cfg(unix)]
        std::os::unix::fs::symlink(&png_target, &png_link).unwrap();
        #[cfg(unix)]
        {
            let url = NSURL::fileURLWithPath(&NSString::from_str(&png_link.to_string_lossy()));
            assert!(url_is_local_image(&url).is_ok());
        }

        let txt = dir.join("note.txt");
        std::fs::write(&txt, b"plain text").unwrap();
        let txt_url = NSURL::fileURLWithPath(&NSString::from_str(&txt.to_string_lossy()));
        assert!(matches!(url_is_local_image(&txt_url), Err(ClipboardPinRead::UnsupportedFile)));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn 보관함_읽기는_비밀토글에_따라_비밀콘텐츠를_허용하거나_차단하고_파일url은_건너뛴다() {
        let pb = NSPasteboard::pasteboardWithUniqueName();
        pb.clearContents();
        let concealed = NSString::from_str("org.nspasteboard.ConcealedType");
        unsafe {
            pb.setString_forType(&NSString::from_str("pw-1234"), NSPasteboardTypeString);
            pb.setData_forType(Some(&NSData::with_bytes(b"1")), &concealed);
        }

        // 사용자가 비밀 저장 안 함을 끈 경우(ignore_concealed=false)에만 비밀번호 문자열도 수집
        match read_vault_from_pasteboard(&pb, false, Some("1Password.app".into())).1 {
            VaultClipboardRead::Text { raw, owner_app } => {
                assert_eq!(raw, "pw-1234");
                assert_eq!(owner_app.as_deref(), Some("1Password.app"));
            }
            other => panic!("expected Text when ignore_concealed=false, got {other:?}"),
        }

        // 기본값 ignore_concealed=true 이면 비밀 클립보드 차단
        assert!(matches!(
            read_vault_from_pasteboard(&pb, true, None).1,
            VaultClipboardRead::Concealed
        ));

        // file-url은 확장자 무관하게 IgnoredFile 반환
        let url = NSURL::fileURLWithPath(&NSString::from_str("/tmp/heavy-folder"));
        pb.clearContents();
        unsafe {
            if let Some(abs) = url.absoluteString() {
                pb.setString_forType(&abs, NSPasteboardTypeFileURL);
            }
        }
        assert!(matches!(
            read_vault_from_pasteboard(&pb, false, None).1,
            VaultClipboardRead::IgnoredFile
        ));

        unsafe {
            let _: () = objc2::msg_send![&*pb, releaseGlobally];
        }
    }

    #[test]
    fn 보관함_읽기는_autogeneratedtype_마커도_비밀_토글에_따라_차단한다() {
        let pb = NSPasteboard::pasteboardWithUniqueName();
        pb.clearContents();
        let auto_gen = NSString::from_str("org.nspasteboard.AutoGeneratedType");
        unsafe {
            pb.setString_forType(&NSString::from_str("auto-token-99"), NSPasteboardTypeString);
            pb.setData_forType(Some(&NSData::with_bytes(b"1")), &auto_gen);
        }

        assert!(
            matches!(
                read_vault_from_pasteboard(&pb, true, None).1,
                VaultClipboardRead::Concealed
            ),
            "ignore_concealed=true일 때 org.nspasteboard.AutoGeneratedType도 차단해야 한다"
        );
        assert!(
            matches!(
                read_vault_from_pasteboard(&pb, false, None).1,
                VaultClipboardRead::Text { ref raw, .. } if raw == "auto-token-99"
            ),
            "ignore_concealed=false일 때는 텍스트로 수집해야 한다"
        );

        unsafe {
            let _: () = objc2::msg_send![&*pb, releaseGlobally];
        }
    }
}
