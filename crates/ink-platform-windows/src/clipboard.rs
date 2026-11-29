//! 클립보드(05 §3): 이미지 = CF_DIB(24bpp, 아래→위 — 한글·PPT·그림판이 다 읽음) + "PNG"(새 앱), 글 = CF_UNICODETEXT.
//! 잠겨 있으면 50 ms 간격으로 3번 다시 해 본다. `owner`는 우리 창(소유 창이 없으면 SetClipboardData가 실패).

use std::ptr::copy_nonoverlapping;
use windows_sys::Win32::Foundation::{GlobalFree, HANDLE, HWND};
use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData};
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};

const CF_DIB: u32 = 8;
const CF_UNICODETEXT: u32 = 13;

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
    let dib_bytes = stride
        .checked_mul(h as usize)
        .ok_or_else(|| "image size overflow".to_string())?;
    let total_bytes = 40usize
        .checked_add(dib_bytes)
        .ok_or_else(|| "image size overflow".to_string())?;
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
    for i in 0..4 {
        // SAFETY: 우리 창을 소유자로 연다.
        if unsafe { OpenClipboard(owner as HWND) } != 0 {
            return true;
        }
        if i < 3 {
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
    false
}

/// 형식 여러 개를 한 번에 올린다(성공한 개수).
fn put(owner: isize, items: &[(u32, Vec<u8>)]) -> Result<usize, String> {
    if !open(owner) {
        return Err("clipboard busy".into());
    }
    let mut ok = 0;
    // SAFETY: 연 클립보드를 비우고, 넘긴 핸들은 시스템이 갖는다(실패한 것만 우리가 푼다).
    unsafe {
        EmptyClipboard();
        for (fmt, bytes) in items {
            if let Some(h) = global(bytes) {
                if SetClipboardData(*fmt, h).is_null() {
                    GlobalFree(h);
                } else {
                    ok += 1;
                }
            }
        }
        CloseClipboard();
    }
    if ok == 0 {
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
    // SAFETY: 연 클립보드를 비우고, 넘긴 핸들은 시스템이 갖는다(실패한 것만 우리가 푼다).
    unsafe {
        EmptyClipboard();
        for (fmt, mut handle) in prepared.items.drain(..) {
            let raw = std::mem::replace(&mut handle.0, std::ptr::null_mut());
            // `Drop`이 중복 해제하지 않도록 먼저 비운 뒤 넘긴다.
            std::mem::forget(handle);
            if SetClipboardData(fmt, raw).is_null() {
                GlobalFree(raw);
            } else {
                ok += 1;
            }
        }
        CloseClipboard();
    }
    if ok == 0 {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dib는_아래에서_위로_줄_맞춤() {
        // 2×2: 위 줄 빨강·초록, 아래 줄 파랑·흰
        let bgra = [0, 0, 255, 0, 0, 255, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0];
        let d = dib24(2, 2, &bgra).unwrap();
        assert_eq!(u32::from_le_bytes(d[0..4].try_into().unwrap()), 40);
        assert_eq!(d.len(), 40 + 8 * 2, "줄 6바이트 → 8바이트 맞춤");
        assert_eq!(&d[40..43], &[255, 0, 0], "첫 줄 = 아래 줄(파랑)");
        assert_eq!(&d[48..51], &[0, 0, 255], "둘째 줄 = 위 줄(빨강)");
    }

    #[test]
    fn 빈_크기나_짧은_버퍼는_dib와_prepare_image에서_거절한다() {
        assert!(dib24(0, 2, &[]).is_err());
        assert!(dib24(2, 0, &[]).is_err());
        assert!(dib24(2, 2, &[0; 15]).is_err());
        assert!(prepare_image(0, 2, &[], None).is_err());
        assert!(prepare_image(2, 0, &[], None).is_err());
        assert!(prepare_image(2, 2, &[0; 15], None).is_err());
    }
}
