//! 클립보드(05 §3 + 전역 `pin`):
//! - 쓰기: `CF_DIB`(24bpp, 아래→위) + `"PNG"`, 글 = `CF_UNICODETEXT`.
//! - 읽기: RAII `ClipboardGuard`로 바이트 복사 즉시 `CloseClipboard()` 후 작업 스레드에서 디코딩.
//!   비밀 표시(`ExcludeClipboardContentFromMonitorProcessing` / `CanIncludeInClipboardHistory=0`) 차단,
//!   `CF_HDROP` 단일 로컬 이미지 2갈래, `"PNG"` → `CF_DIBV5` → `CF_DIB`, `CF_UNICODETEXT` 64KiB.

use ink_domain::image::has_any_transparency;
use ink_domain::pin::{MAX_PIN_DIM, MAX_PIN_PIXELS};
use std::sync::{Arc, Weak};

/// 동일 `GetClipboardSequenceNumber()` 연속 고정 시 디코딩·메모리를 0으로 줄이는 Weak 캐시.
#[derive(Default)]
pub struct ClipboardCache {
    pub seq: u32,
    pub w: u32,
    pub h: u32,
    pub has_alpha: bool,
    pub bgra: Weak<Vec<u8>>,
    pub encoded_png: Weak<Vec<u8>>,
}

impl ClipboardCache {
    pub fn set_encoded_png(&mut self, seq: u32, png: &Arc<Vec<u8>>) {
        if self.seq == seq {
            self.encoded_png = Arc::downgrade(png);
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum DibError {
    TooLarge,
    Invalid(String),
}

/// Windows 클립보드 일시 점유(원격 데스크톱·클립보드 감시 앱·문서 편집기 등) 대비 점진 재시도 대기(ms).
/// 총 8회 시도(최초 즉시 + 7회 재시도, 누적 대기 650ms).
pub const CLIPBOARD_OPEN_RETRY_DELAYS_MS: &[u64] = &[20, 40, 60, 80, 100, 150, 200];

/// 클립보드 열기를 점진 대기로 재시도한다.
pub fn retry_open_clipboard(mut try_open: impl FnMut() -> bool, mut wait_ms: impl FnMut(u64)) -> bool {
    if try_open() {
        return true;
    }
    for &ms in CLIPBOARD_OPEN_RETRY_DELAYS_MS {
        wait_ms(ms);
        if try_open() {
            return true;
        }
    }
    false
}

const BI_RGB: u32 = 0;
const BI_BITFIELDS: u32 = 3;
const BI_ALPHABITFIELDS: u32 = 6;

fn u16_le(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn u32_le(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn i32_le(b: &[u8], at: usize) -> i32 {
    i32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn extract_masked(px: u32, mask: u32) -> u8 {
    if mask == 0 {
        return 0;
    }
    let shift = mask.trailing_zeros();
    let shifted = mask >> shift;
    let bits = shifted.count_ones();
    if bits == 0 {
        return 0;
    }
    let v = if shifted == u32::MAX || (shifted + 1).is_power_of_two() {
        (px & mask) >> shift
    } else {
        // 비연속 비트마스크는 설정된 비트만 순서대로 모아 오버플로를 막는다.
        let mut m = shifted;
        let mut src = px >> shift;
        let mut out = 0u32;
        let mut out_bit = 0u32;
        while m != 0 {
            if (m & 1) != 0 {
                out |= (src & 1) << out_bit;
                out_bit += 1;
            }
            m >>= 1;
            src >>= 1;
        }
        out
    };
    if bits >= 8 {
        (v >> (bits - 8)) as u8
    } else {
        let max_v = u64::from((1u32 << bits) - 1);
        ((u64::from(v) * 255 + max_v / 2) / max_v) as u8
    }
}

/// `CF_DIB` / `CF_DIBV5` 원시 바이트를 straight BGRA(`has_alpha`)로 파싱한다.
/// - 40바이트 `BITMAPINFOHEADER` 32bpp `BI_RGB`는 알파 바이트를 무시하고 불투명(255)으로 처리한다.
/// - `biSize >= 108` && `AlphaMask != 0`일 때만 알파를 인정하며, 전 화소가 `max(r,g,b) <= a`이면 premultiplied로 보고 복원한다.
pub fn decode_dib(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>, bool), DibError> {
    if bytes.len() < 40 {
        return Err(DibError::Invalid("dib header too short".into()));
    }
    let bi_size = u32_le(bytes, 0) as usize;
    if bi_size < 40 || bi_size > bytes.len() {
        return Err(DibError::Invalid("invalid biSize".into()));
    }
    let bi_width = i32_le(bytes, 4);
    let bi_height = i32_le(bytes, 8);
    if bi_width <= 0 || bi_height == 0 || bi_height == i32::MIN {
        return Err(DibError::Invalid("invalid dib dimensions".into()));
    }
    let w = bi_width as u32;
    let h = bi_height.unsigned_abs();
    let top_down = bi_height < 0;
    if w > MAX_PIN_DIM || h > MAX_PIN_DIM || u64::from(w) * u64::from(h) > MAX_PIN_PIXELS {
        return Err(DibError::TooLarge);
    }

    let planes = u16_le(bytes, 12);
    let bpp = u16_le(bytes, 14);
    let comp = u32_le(bytes, 16);
    let clr_used = u32_le(bytes, 32) as usize;
    if planes != 1 || !matches!(bpp, 24 | 32) || !matches!(comp, BI_RGB | BI_BITFIELDS | BI_ALPHABITFIELDS) {
        return Err(DibError::Invalid(format!("unsupported dib format planes={planes} bpp={bpp} comp={comp}")));
    }

    let extra_masks = if bi_size == 40 {
        match comp {
            BI_BITFIELDS => 12usize,
            BI_ALPHABITFIELDS => 16usize,
            _ => 0usize,
        }
    } else {
        0usize
    };
    let palette_bytes = clr_used.checked_mul(4).ok_or_else(|| DibError::Invalid("palette overflow".into()))?;
    let mut pixel_offset = bi_size
        .checked_add(extra_masks)
        .and_then(|v| v.checked_add(palette_bytes))
        .ok_or_else(|| DibError::Invalid("offset overflow".into()))?;

    let row_bytes = (w as usize)
        .checked_mul(bpp as usize / 8)
        .ok_or_else(|| DibError::Invalid("stride overflow".into()))?;
    let stride = row_bytes
        .checked_add(3)
        .map(|n| n & !3)
        .ok_or_else(|| DibError::Invalid("stride overflow".into()))?;
    let expected_image_bytes = stride
        .checked_mul(h as usize)
        .ok_or_else(|| DibError::Invalid("image size overflow".into()))?;

    // 일부 앱이 V5(124) 뒤에 12바이트 마스크를 중복 첨부하는 경우 보정
    if bi_size >= 108 && comp == BI_BITFIELDS && bytes.len() == pixel_offset.saturating_add(12).saturating_add(expected_image_bytes) {
        pixel_offset += 12;
    }

    if bytes.len() < pixel_offset.saturating_add(expected_image_bytes) {
        return Err(DibError::Invalid("truncated dib pixel buffer".into()));
    }

    // 채널 마스크 결정
    let (r_mask, g_mask, b_mask, a_mask) = if comp == BI_BITFIELDS || comp == BI_ALPHABITFIELDS {
        let mask_base = 40usize;
        if bytes.len() < mask_base + 12 {
            return Err(DibError::Invalid("missing bitfield masks".into()));
        }
        let r = u32_le(bytes, mask_base);
        let g = u32_le(bytes, mask_base + 4);
        let b = u32_le(bytes, mask_base + 8);
        let a = if bi_size >= 108 {
            u32_le(bytes, 52)
        } else if comp == BI_ALPHABITFIELDS && bytes.len() >= mask_base + 16 {
            u32_le(bytes, mask_base + 12)
        } else {
            0
        };
        (r, g, b, a)
    } else if bpp == 32 && bi_size >= 108 {
        let a = u32_le(bytes, 52);
        (0x00FF_0000, 0x0000_FF00, 0x0000_00FF, a)
    } else {
        (0x00FF_0000, 0x0000_FF00, 0x0000_00FF, 0)
    };

    let use_alpha = bpp == 32 && a_mask != 0 && (bi_size >= 108 || comp == BI_ALPHABITFIELDS);
    let src = &bytes[pixel_offset..pixel_offset + expected_image_bytes];
    let mut out = vec![0u8; (w as usize) * (h as usize) * 4];
    let mut maybe_premul = use_alpha;

    for y in 0..h as usize {
        let sy = if top_down { y } else { h as usize - 1 - y };
        let row = &src[sy * stride..sy * stride + row_bytes];
        let dst = &mut out[y * w as usize * 4..(y + 1) * w as usize * 4];
        if bpp == 24 {
            for (x, px) in row.chunks_exact(3).enumerate() {
                let d = x * 4;
                dst[d] = px[0];
                dst[d + 1] = px[1];
                dst[d + 2] = px[2];
                dst[d + 3] = 255;
            }
        } else {
            for (x, px) in row.chunks_exact(4).enumerate() {
                let val = u32::from_le_bytes([px[0], px[1], px[2], px[3]]);
                let d = x * 4;
                let (b, g, r) = if comp == BI_RGB {
                    (px[0], px[1], px[2])
                } else {
                    (extract_masked(val, b_mask), extract_masked(val, g_mask), extract_masked(val, r_mask))
                };
                let a = if use_alpha {
                    if comp == BI_RGB && a_mask == 0xFF00_0000 {
                        px[3]
                    } else {
                        extract_masked(val, a_mask)
                    }
                } else {
                    255
                };
                if maybe_premul && (b > a || g > a || r > a) {
                    maybe_premul = false;
                }
                dst[d] = b;
                dst[d + 1] = g;
                dst[d + 2] = r;
                dst[d + 3] = a;
            }
        }
    }

    let mut has_alpha = use_alpha && has_any_transparency(&out);
    if use_alpha && has_alpha && maybe_premul && bi_size >= 108 {
        // DIBV5는 premultiplied 규약인 경우가 많아 전 화소가 max(rgb) <= a 조건을 만족하면 straight로 복원한다.
        for p in out.chunks_exact_mut(4) {
            let a = p[3] as u32;
            if a == 0 {
                p[0] = 0;
                p[1] = 0;
                p[2] = 0;
            } else if a < 255 {
                for c in &mut p[..3] {
                    *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
        has_alpha = has_any_transparency(&out);
    } else if !use_alpha {
        has_alpha = false;
    }

    Ok((w, h, out, has_alpha))
}

#[cfg(windows)]
mod win32 {
    use super::*;
    use ink_app::ClipboardPinRead;
    use ink_domain::pin::{classify_text, MAX_CLIPBOARD_TEXT_BYTES, MAX_COMPRESSED_CLIPBOARD_BYTES, MAX_UNCOMPRESSED_CLIPBOARD_BYTES};
    use std::ptr::copy_nonoverlapping;
    use std::sync::Mutex;
    use windows_sys::Win32::Foundation::{GetLastError, GlobalFree, HANDLE, HWND};
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber, IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW,
        SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
    use windows_sys::Win32::UI::Shell::{DragQueryFileW, HDROP};

    const CF_DIB: u32 = 8;
    const CF_UNICODETEXT: u32 = 13;
    const CF_HDROP: u32 = 15;
    const CF_DIBV5: u32 = 17;

    struct ClipboardGuard;
    impl Drop for ClipboardGuard {
        fn drop(&mut self) {
            // SAFETY: open 성공 후에만 생성되는 가드.
            unsafe {
                CloseClipboard();
            }
        }
    }

    /// 클립보드에서 복사한 원시 페이로드(즉시 `CloseClipboard`한 뒤 작업 스레드에서 디코딩).
    pub enum WinClipboardRaw {
        Cached(ClipboardPinRead),
        Png(Vec<u8>),
        Dib(Vec<u8>),
        File(std::path::PathBuf),
        Text(String),
        Empty,
        UnsupportedFile,
        RemoteFile,
        Concealed,
        TooLarge,
        Error(String),
    }

    fn reg_format(name: &str) -> u32 {
        let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: NUL 종결 UTF-16 문자열.
        unsafe { RegisterClipboardFormatW(wide.as_ptr()) }
    }

    fn copy_global_bytes(h: HANDLE, max_bytes: usize) -> Result<Vec<u8>, WinClipboardRaw> {
        if h.is_null() {
            return Err(WinClipboardRaw::Empty);
        }
        // SAFETY: 열린 클립보드 안에서 GlobalSize 범위만 읽는다.
        unsafe {
            let size = GlobalSize(h);
            if size == 0 {
                return Err(WinClipboardRaw::Empty);
            }
            if size > max_bytes {
                return Err(WinClipboardRaw::TooLarge);
            }
            let ptr = GlobalLock(h);
            if ptr.is_null() {
                return Err(WinClipboardRaw::Error("GlobalLock failed".into()));
            }
            let slice = std::slice::from_raw_parts(ptr as *const u8, size);
            let out = slice.to_vec();
            GlobalUnlock(h);
            Ok(out)
        }
    }

    fn is_supported_image_ext(path: &std::path::Path) -> bool {
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            return false;
        };
        matches!(ext.to_ascii_lowercase().as_str(), "png" | "bmp" | "dib")
    }

    fn read_clipboard_raw(owner: isize, cache: &Mutex<ClipboardCache>) -> (u32, WinClipboardRaw) {
        let seq = unsafe { GetClipboardSequenceNumber() };
        if !open(owner) {
            return (seq, WinClipboardRaw::Error("clipboard busy".into()));
        }
        let guard = ClipboardGuard;

        // 1. 비밀 / 클립보드 기록 제외 형식 차단
        let fmt_exclude = reg_format("ExcludeClipboardContentFromMonitorProcessing");
        if fmt_exclude != 0 && unsafe { IsClipboardFormatAvailable(fmt_exclude) } != 0 {
            return (seq, WinClipboardRaw::Concealed);
        }
        let fmt_history = reg_format("CanIncludeInClipboardHistory");
        if fmt_history != 0 && unsafe { IsClipboardFormatAvailable(fmt_history) } != 0 {
            if let Ok(bytes) = copy_global_bytes(unsafe { GetClipboardData(fmt_history) }, 64) {
                if bytes.len() >= 4 && u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) == 0 {
                    return (seq, WinClipboardRaw::Concealed);
                }
            }
        }

        // 2. CF_HDROP 파일 URL 2갈래 (문자열 복사 직후 클립보드 락 해제 뒤 파일 I/O 수행)
        if unsafe { IsClipboardFormatAvailable(CF_HDROP) } != 0 {
            let h = unsafe { GetClipboardData(CF_HDROP) };
            if !h.is_null() {
                let hdrop = h as HDROP;
                let count = unsafe { DragQueryFileW(hdrop, u32::MAX, std::ptr::null_mut(), 0) };
                if count != 1 {
                    return (seq, WinClipboardRaw::UnsupportedFile);
                }
                let len = unsafe { DragQueryFileW(hdrop, 0, std::ptr::null_mut(), 0) };
                if len == 0 {
                    return (seq, WinClipboardRaw::UnsupportedFile);
                }
                let mut buf = vec![0u16; len as usize + 1];
                unsafe { DragQueryFileW(hdrop, 0, buf.as_mut_ptr(), len + 1) };
                drop(guard);
                let s = String::from_utf16_lossy(&buf[..len as usize]);
                let path = std::path::PathBuf::from(&s);
                if s.starts_with("\\\\") {
                    return (seq, WinClipboardRaw::RemoteFile);
                }
                if !path.is_file() || !is_supported_image_ext(&path) {
                    return (seq, WinClipboardRaw::UnsupportedFile);
                }
                if let Ok(meta) = std::fs::metadata(&path) {
                    if meta.len() > MAX_COMPRESSED_CLIPBOARD_BYTES as u64 {
                        return (seq, WinClipboardRaw::TooLarge);
                    }
                }
                return (seq, WinClipboardRaw::File(path));
            }
        }

        // 3. Weak 캐시 히트 확인 (seq 일치)
        {
            let g = cache.lock().unwrap_or_else(|e| e.into_inner());
            if g.seq == seq && seq != 0 {
                if let Some(bgra) = g.bgra.upgrade() {
                    let encoded_png = if g.has_alpha { g.encoded_png.upgrade() } else { None };
                    return (
                        seq,
                        WinClipboardRaw::Cached(ClipboardPinRead::Image {
                            w: g.w,
                            h: g.h,
                            bgra,
                            has_alpha: g.has_alpha,
                            encoded_png,
                        }),
                    );
                }
            }
        }

        // 4. 이미지 ("PNG" -> CF_DIBV5 -> CF_DIB)
        let fmt_png = reg_format("PNG");
        if fmt_png != 0 && unsafe { IsClipboardFormatAvailable(fmt_png) } != 0 {
            match copy_global_bytes(unsafe { GetClipboardData(fmt_png) }, MAX_COMPRESSED_CLIPBOARD_BYTES) {
                Ok(b) => return (seq, WinClipboardRaw::Png(b)),
                Err(e) => return (seq, e),
            }
        }
        if unsafe { IsClipboardFormatAvailable(CF_DIBV5) } != 0 {
            match copy_global_bytes(unsafe { GetClipboardData(CF_DIBV5) }, MAX_UNCOMPRESSED_CLIPBOARD_BYTES) {
                Ok(b) => return (seq, WinClipboardRaw::Dib(b)),
                Err(e) => return (seq, e),
            }
        }
        if unsafe { IsClipboardFormatAvailable(CF_DIB) } != 0 {
            match copy_global_bytes(unsafe { GetClipboardData(CF_DIB) }, MAX_UNCOMPRESSED_CLIPBOARD_BYTES) {
                Ok(b) => return (seq, WinClipboardRaw::Dib(b)),
                Err(e) => return (seq, e),
            }
        }

        // 5. 유니코드 텍스트 (NUL 종결 미신뢰: GlobalSize/2 범위 첫 NUL까지)
        if unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT) } != 0 {
            match copy_global_bytes(unsafe { GetClipboardData(CF_UNICODETEXT) }, MAX_CLIPBOARD_TEXT_BYTES * 4) {
                Ok(bytes) => {
                    let u16_len = bytes.len() / 2;
                    let mut units = Vec::with_capacity(u16_len);
                    for chunk in bytes.chunks_exact(2) {
                        let u = u16::from_le_bytes([chunk[0], chunk[1]]);
                        if u == 0 {
                            break;
                        }
                        units.push(u);
                    }
                    let text = String::from_utf16_lossy(&units);
                    return (seq, WinClipboardRaw::Text(text));
                }
                Err(WinClipboardRaw::TooLarge) => {
                    // 너무 긴 텍스트는 앞부분만 잘라 읽는다.
                    let h = unsafe { GetClipboardData(CF_UNICODETEXT) };
                    if !h.is_null() {
                        unsafe {
                            let size = GlobalSize(h).min(MAX_CLIPBOARD_TEXT_BYTES * 3);
                            let ptr = GlobalLock(h);
                            if !ptr.is_null() {
                                let bytes = std::slice::from_raw_parts(ptr as *const u8, size);
                                let mut units = Vec::with_capacity(bytes.len() / 2);
                                for chunk in bytes.chunks_exact(2) {
                                    let u = u16::from_le_bytes([chunk[0], chunk[1]]);
                                    if u == 0 {
                                        break;
                                    }
                                    units.push(u);
                                }
                                GlobalUnlock(h);
                                return (seq, WinClipboardRaw::Text(String::from_utf16_lossy(&units)));
                            }
                        }
                    }
                }
                Err(e) => return (seq, e),
            }
        }

        (seq, WinClipboardRaw::Empty)
    }

    /// 작업 스레드에서 호출: 클립보드 점유를 바이트 복사 1ms 이내로 끝낸 뒤 디코딩·분류한다.
    pub fn read_for_pin(
        owner: isize,
        cache: &Mutex<ClipboardCache>,
        decode_png: impl Fn(&[u8]) -> Result<(u32, u32, Vec<u8>, bool), DibError>,
    ) -> (u32, ClipboardPinRead) {
        let (seq, raw) = read_clipboard_raw(owner, cache);
        let cache_store = |w: u32, h: u32, bgra: Vec<u8>, has_alpha: bool| -> ClipboardPinRead {
            let arc = Arc::new(bgra);
            let mut g = cache.lock().unwrap_or_else(|e| e.into_inner());
            *g = ClipboardCache {
                seq,
                w,
                h,
                has_alpha,
                bgra: Arc::downgrade(&arc),
                encoded_png: Weak::new(),
            };
            ClipboardPinRead::Image { w, h, bgra: arc, has_alpha, encoded_png: None }
        };

        let res = match raw {
            WinClipboardRaw::Cached(r) => r,
            WinClipboardRaw::Empty => ClipboardPinRead::Empty,
            WinClipboardRaw::UnsupportedFile => ClipboardPinRead::UnsupportedFile,
            WinClipboardRaw::RemoteFile => ClipboardPinRead::RemoteFile,
            WinClipboardRaw::Concealed => ClipboardPinRead::Concealed,
            WinClipboardRaw::TooLarge => ClipboardPinRead::TooLarge,
            WinClipboardRaw::Error(e) => ClipboardPinRead::Error(e),
            WinClipboardRaw::Png(bytes) => match decode_png(&bytes) {
                Ok((w, h, bgra, has_alpha)) => cache_store(w, h, bgra, has_alpha),
                Err(DibError::TooLarge) => ClipboardPinRead::TooLarge,
                Err(DibError::Invalid(e)) => ClipboardPinRead::Error(e),
            },
            WinClipboardRaw::Dib(bytes) => match decode_dib(&bytes) {
                Ok((w, h, bgra, has_alpha)) => cache_store(w, h, bgra, has_alpha),
                Err(DibError::TooLarge) => ClipboardPinRead::TooLarge,
                Err(DibError::Invalid(e)) => ClipboardPinRead::Error(e),
            },
            WinClipboardRaw::File(path) => match std::fs::read(&path) {
                Ok(bytes) => {
                    if bytes.len() > MAX_COMPRESSED_CLIPBOARD_BYTES {
                        ClipboardPinRead::TooLarge
                    } else if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
                        match decode_png(&bytes) {
                            Ok((w, h, bgra, has_alpha)) => cache_store(w, h, bgra, has_alpha),
                            Err(DibError::TooLarge) => ClipboardPinRead::TooLarge,
                            Err(DibError::Invalid(_)) => ClipboardPinRead::UnsupportedFile,
                        }
                    } else if bytes.starts_with(b"BM") && bytes.len() > 14 {
                        match decode_dib(&bytes[14..]) {
                            Ok((w, h, bgra, has_alpha)) => cache_store(w, h, bgra, has_alpha),
                            Err(DibError::TooLarge) => ClipboardPinRead::TooLarge,
                            Err(DibError::Invalid(_)) => ClipboardPinRead::UnsupportedFile,
                        }
                    } else {
                        // WIC 디코딩이나 기타 파일은 tauri-plugin 측 WIC/PNG 폴백 또는 미지원 처리
                        ClipboardPinRead::UnsupportedFile
                    }
                }
                Err(e) => ClipboardPinRead::Error(e.to_string()),
            },
            WinClipboardRaw::Text(s) => {
                let bounded = ink_domain::pin::truncate_utf8_bytes(&s, MAX_CLIPBOARD_TEXT_BYTES);
                match classify_text(bounded) {
                    ink_domain::pin::ClassifiedText::Empty => ClipboardPinRead::Empty,
                    ink_domain::pin::ClassifiedText::Color(c) => ClipboardPinRead::Color(c),
                    ink_domain::pin::ClassifiedText::Text { full, display, truncated_lines, truncated_chars } => {
                        ClipboardPinRead::Text { full, display, truncated_lines, truncated_chars }
                    }
                }
            }
        };
        (seq, res)
    }

    fn validate_bgra(w: u32, h: u32, bgra: &[u8]) -> Result<(), String> {
        if w == 0 || h == 0 {
            return Err("empty image".into());
        }
        let need = (w as usize)
            .checked_mul(h as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or_else(|| "image size overflow".to_string())?;
        if bgra.len() < need {
            return Err("short image buffer".into());
        }
        Ok(())
    }

    /// BGRA(위→아래) → CF_DIB 덩어리(BITMAPINFOHEADER + 24bpp 아래→위, 줄은 4바이트 맞춤).
    pub fn dib24(w: u32, h: u32, bgra: &[u8]) -> Result<Vec<u8>, String> {
        validate_bgra(w, h, bgra)?;
        let row_bytes = (w as usize)
            .checked_mul(3)
            .and_then(|n| n.checked_add(3))
            .ok_or_else(|| "image stride overflow".to_string())?;
        let stride = row_bytes & !3;
        let dib_bytes = stride.checked_mul(h as usize).ok_or_else(|| "image size overflow".to_string())?;
        let total_bytes = 40usize.checked_add(dib_bytes).ok_or_else(|| "image size overflow".to_string())?;
        let dib_u32 = u32::try_from(dib_bytes).map_err(|_| "image size overflow".to_string())?;

        let mut out = vec![0u8; total_bytes];
        out[0..4].copy_from_slice(&40u32.to_le_bytes());
        out[4..8].copy_from_slice(&(w as i32).to_le_bytes());
        out[8..12].copy_from_slice(&(h as i32).to_le_bytes()); // 양수 = 아래→위
        out[12..14].copy_from_slice(&1u16.to_le_bytes());
        out[14..16].copy_from_slice(&24u16.to_le_bytes());
        out[20..24].copy_from_slice(&dib_u32.to_le_bytes());
        for y in 0..h as usize {
            let src = &bgra[y * w as usize * 4..(y + 1) * w as usize * 4];
            let row = 40 + (h as usize - 1 - y) * stride;
            for (x, px) in src.chunks_exact(4).enumerate() {
                out[row + x * 3..row + x * 3 + 3].copy_from_slice(&px[..3]);
            }
        }
        Ok(out)
    }

    fn global(bytes: &[u8]) -> Option<HANDLE> {
        // SAFETY: 크기만큼 잡고 복사한 뒤 잠금을 푼다. 실패하면 돌려준다.
        unsafe {
            let h = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
            if h.is_null() {
                return None;
            }
            let p = GlobalLock(h);
            if p.is_null() {
                GlobalFree(h);
                return None;
            }
            copy_nonoverlapping(bytes.as_ptr(), p as *mut u8, bytes.len());
            GlobalUnlock(h);
            Some(h)
        }
    }

    fn open(owner: isize) -> bool {
        let opened = super::retry_open_clipboard(
            || {
                // SAFETY: 우리 창을 소유자로 연다.
                unsafe { OpenClipboard(owner as HWND) != 0 }
            },
            |ms| std::thread::sleep(std::time::Duration::from_millis(ms)),
        );
        if !opened {
            // SAFETY: 직전 Win32 API 실패 코드 조회.
            let err = unsafe { GetLastError() };
            log::warn!(
                "OpenClipboard failed after {} attempts (last_error={err})",
                super::CLIPBOARD_OPEN_RETRY_DELAYS_MS.len() + 1
            );
        }
        opened
    }

    /// 형식 여러 개를 한 번에 올린다(성공한 개수).
    fn put(owner: isize, items: &[(u32, Vec<u8>)]) -> Result<usize, String> {
        if !open(owner) {
            return Err("clipboard busy".into());
        }
        let mut ok = 0;
        let mut last_err = 0u32;
        // SAFETY: 연 클립보드를 비우고, 넘긴 핸들은 시스템이 갖는다(실패한 것만 우리가 푼다).
        unsafe {
            EmptyClipboard();
            for (fmt, bytes) in items {
                if let Some(h) = global(bytes) {
                    if SetClipboardData(*fmt, h).is_null() {
                        last_err = GetLastError();
                        GlobalFree(h);
                    } else {
                        ok += 1;
                    }
                } else {
                    last_err = GetLastError();
                }
            }
            CloseClipboard();
        }
        if ok == 0 {
            log::warn!("SetClipboardData failed for all {} formats (last_error={last_err})", items.len());
            Err("SetClipboardData failed".into())
        } else {
            Ok(ok)
        }
    }

    /// 비동기 클립보드 등록 오류 — `Busy`는 메인 스레드에서 대기하지 않고 작업 스레드가 잠시 쉰 뒤 다시 시도한다.
    #[derive(Debug)]
    pub enum PutError {
        Busy,
        Failed(String),
    }

    struct GlobalHandle(HANDLE);

    // SAFETY: `GlobalAlloc(GMEM_MOVEABLE)` 핸들은 프로세스 전역 힙 객체라 다른 스레드에서 만든 뒤 메인 스레드로 넘겨도 안전하다.
    unsafe impl Send for GlobalHandle {}

    impl Drop for GlobalHandle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: SetClipboardData로 시스템에 넘기지 못한 핸들만 직접 해제한다.
                unsafe {
                    GlobalFree(self.0);
                }
            }
        }
    }

    /// 작업 스레드에서 미리 만든 DIB·PNG 전역 메모리 핸들 묶음.
    pub struct PreparedImage {
        items: Vec<(u32, GlobalHandle)>,
    }

    /// 작업 스레드용: `dib24` 변환·PNG 등록·`GlobalAlloc`+메모리 복사를 미리 끝낸다.
    pub fn prepare_image(w: u32, h: u32, bgra: &[u8], png: Option<&[u8]>) -> Result<PreparedImage, String> {
        validate_bgra(w, h, bgra)?;
        let dib = dib24(w, h, bgra)?;
        let dib_h = global(&dib).ok_or_else(|| "GlobalAlloc failed".to_string())?;
        let mut items = vec![(CF_DIB, GlobalHandle(dib_h))];
        if let Some(p) = png {
            let name: Vec<u16> = "PNG\0".encode_utf16().collect();
            // SAFETY: 이름 버퍼는 NUL로 끝난다.
            let fmt = unsafe { RegisterClipboardFormatW(name.as_ptr()) };
            if fmt != 0 {
                if let Some(h) = global(p) {
                    items.push((fmt, GlobalHandle(h)));
                }
            }
        }
        Ok(PreparedImage { items })
    }

    /// 메인 스레드용: 준비된 핸들을 대기(`sleep`) 없이 한 번 등록한다. 잠겨 있으면 `PutError::Busy`를 돌려주며 핸들은 보존된다.
    pub fn try_put_prepared(owner: isize, prepared: &mut PreparedImage) -> Result<(), PutError> {
        // SAFETY: 우리 창을 소유자로 연다.
        if unsafe { OpenClipboard(owner as HWND) } == 0 {
            return Err(PutError::Busy);
        }
        let mut ok = 0;
        let mut last_err = 0u32;
        // SAFETY: 연 클립보드를 비우고, 넘긴 핸들은 시스템이 갖는다(실패한 것만 우리가 푼다).
        unsafe {
            EmptyClipboard();
            for (fmt, mut handle) in prepared.items.drain(..) {
                let raw = std::mem::replace(&mut handle.0, std::ptr::null_mut());
                // `Drop`이 중복 해제하지 않도록 먼저 비운 뒤 넘긴다.
                std::mem::forget(handle);
                if SetClipboardData(fmt, raw).is_null() {
                    last_err = GetLastError();
                    GlobalFree(raw);
                } else {
                    ok += 1;
                }
            }
            CloseClipboard();
        }
        if ok == 0 {
            log::warn!("try_put_prepared SetClipboardData failed (last_error={last_err})");
            Err(PutError::Failed("SetClipboardData failed".into()))
        } else {
            Ok(())
        }
    }

    /// 이미지: CF_DIB(필수) + PNG(있으면).
    pub fn set_image(owner: isize, w: u32, h: u32, bgra: &[u8], png: Option<&[u8]>) -> Result<(), String> {
        let mut items = vec![(CF_DIB, dib24(w, h, bgra)?)];
        if let Some(p) = png {
            let name: Vec<u16> = "PNG\0".encode_utf16().collect();
            // SAFETY: 이름 버퍼는 NUL로 끝난다.
            let fmt = unsafe { RegisterClipboardFormatW(name.as_ptr()) };
            if fmt != 0 {
                items.push((fmt, p.to_vec()));
            }
        }
        put(owner, &items).map(|_| ())
    }

    pub fn set_text(owner: isize, text: &str) -> Result<(), String> {
        let bytes: Vec<u8> = text.encode_utf16().chain(std::iter::once(0)).flat_map(|u| u.to_le_bytes()).collect();
        put(owner, &[(CF_UNICODETEXT, bytes)]).map(|_| ())
    }
}

#[cfg(windows)]
pub use win32::*;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_dib_24bpp와_32bpp_및_v5_알파와_오류_거절() {
        // 1) 40B 24bpp bottom-up 2x2
        let mut dib = vec![0u8; 40 + 8 * 2];
        dib[0..4].copy_from_slice(&40u32.to_le_bytes());
        dib[4..8].copy_from_slice(&2i32.to_le_bytes());
        dib[8..12].copy_from_slice(&2i32.to_le_bytes());
        dib[12..14].copy_from_slice(&1u16.to_le_bytes());
        dib[14..16].copy_from_slice(&24u16.to_le_bytes());
        dib[40..43].copy_from_slice(&[255, 0, 0]); // 아래 줄 첫 픽셀 = 파랑
        dib[48..51].copy_from_slice(&[0, 0, 255]); // 위 줄 첫 픽셀 = 빨강
        let (w, h, px, has_alpha) = decode_dib(&dib).unwrap();
        assert_eq!((w, h, has_alpha), (2, 2, false));
        assert_eq!(&px[0..4], &[0, 0, 255, 255]);
        assert_eq!(&px[8..12], &[255, 0, 0, 255]);

        // 2) 40B 32bpp BI_RGB는 알파 바이트가 0이든 쓰레기든 무조건 불투명(255)
        let mut d32 = vec![0u8; 40 + 4];
        d32[0..4].copy_from_slice(&40u32.to_le_bytes());
        d32[4..8].copy_from_slice(&1i32.to_le_bytes());
        d32[8..12].copy_from_slice(&(-1i32).to_le_bytes());
        d32[12..14].copy_from_slice(&1u16.to_le_bytes());
        d32[14..16].copy_from_slice(&32u16.to_le_bytes());
        d32[40..44].copy_from_slice(&[10, 20, 30, 0]);
        let (_, _, px32, a32) = decode_dib(&d32).unwrap();
        assert!(!a32);
        assert_eq!(&px32[0..4], &[10, 20, 30, 255]);

        // 3) 124B BITMAPV5HEADER + AlphaMask != 0 + premul 복원
        let mut v5 = vec![0u8; 124 + 8];
        v5[0..4].copy_from_slice(&124u32.to_le_bytes());
        v5[4..8].copy_from_slice(&2i32.to_le_bytes());
        v5[8..12].copy_from_slice(&(-1i32).to_le_bytes());
        v5[12..14].copy_from_slice(&1u16.to_le_bytes());
        v5[14..16].copy_from_slice(&32u16.to_le_bytes());
        v5[16..20].copy_from_slice(&BI_BITFIELDS.to_le_bytes());
        v5[40..44].copy_from_slice(&0x00FF_0000u32.to_le_bytes());
        v5[44..48].copy_from_slice(&0x0000_FF00u32.to_le_bytes());
        v5[48..52].copy_from_slice(&0x0000_00FFu32.to_le_bytes());
        v5[52..56].copy_from_slice(&0xFF00_0000u32.to_le_bytes());
        // 첫 화소 premul (B=100, G=0, R=0, A=128 -> B≈199), 둘째 불투명
        v5[124..128].copy_from_slice(&[100, 0, 0, 128]);
        v5[128..132].copy_from_slice(&[10, 20, 30, 255]);
        let (_, _, pv5, av5) = decode_dib(&v5).unwrap();
        assert!(av5);
        assert!(pv5[0] > 190 && pv5[3] == 128);

        // 4) biHeight == i32::MIN 거절
        let mut bad = vec![0u8; 40];
        bad[0..4].copy_from_slice(&40u32.to_le_bytes());
        bad[4..8].copy_from_slice(&1i32.to_le_bytes());
        bad[8..12].copy_from_slice(&i32::MIN.to_le_bytes());
        assert!(matches!(decode_dib(&bad), Err(DibError::Invalid(_))));
    }

    #[cfg(windows)]
    #[test]
    fn dib는_아래에서_위로_줄_맞춤() {
        let bgra = [0, 0, 255, 0, 0, 255, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0];
        let d = dib24(2, 2, &bgra).unwrap();
        assert_eq!(u32::from_le_bytes(d[0..4].try_into().unwrap()), 40);
        assert_eq!(d.len(), 40 + 8 * 2, "줄 6바이트 → 8바이트 맞춤");
        assert_eq!(&d[40..43], &[255, 0, 0], "첫 줄 = 아래 줄(파랑)");
        assert_eq!(&d[48..51], &[0, 0, 255], "둘째 줄 = 위 줄(빨강)");
    }

    #[cfg(windows)]
    #[test]
    fn 빈_크기나_짧은_버퍼는_dib와_prepare_image에서_거절한다() {
        assert!(dib24(0, 2, &[]).is_err());
        assert!(dib24(2, 0, &[]).is_err());
        assert!(dib24(2, 2, &[0; 15]).is_err());
        assert!(prepare_image(0, 2, &[], None).is_err());
        assert!(prepare_image(2, 0, &[], None).is_err());
        assert!(prepare_image(2, 2, &[0; 15], None).is_err());
    }

    #[test]
    fn 비연속_비트마스크에서도_오버플로_없이_채널을_추출한다() {
        assert_eq!(extract_masked(0, 0x8000_0001), 0);
        assert_eq!(extract_masked(0x8000_0001, 0x8000_0001), 255);
        assert_eq!(extract_masked(0x8000_0000, 0x8000_0001), 170);
    }

    #[test]
    fn 클립보드_열기_재시도는_5회_연속_잠김_뒤_성공하고_점진_대기를_쓴다() {
        let mut attempts = 0usize;
        let mut waits = Vec::new();
        let ok = retry_open_clipboard(
            || {
                attempts += 1;
                attempts > 5
            },
            |ms| waits.push(ms),
        );
        assert!(ok);
        assert_eq!(attempts, 6);
        assert_eq!(waits, vec![20, 40, 60, 80, 100]);
    }

    #[test]
    fn 클립보드_열기가_모두_실패하면_예정된_백오프를_소진하고_false를_돌려준다() {
        let mut attempts = 0usize;
        let mut waits = Vec::new();
        let ok = retry_open_clipboard(
            || {
                attempts += 1;
                false
            },
            |ms| waits.push(ms),
        );
        assert!(!ok);
        assert_eq!(attempts, CLIPBOARD_OPEN_RETRY_DELAYS_MS.len() + 1);
        assert_eq!(waits, CLIPBOARD_OPEN_RETRY_DELAYS_MS);
        assert!(waits.iter().sum::<u64>() >= 500);
    }
}
