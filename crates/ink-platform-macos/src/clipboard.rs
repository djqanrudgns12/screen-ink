//! 클립보드(M6): `NSPasteboard` 일반 판에 PNG + TIFF(이미지), 글.
//! PNG는 플러그인이 만든 것을 받는다(Windows와 같은 인코더). TIFF는 앱마다 붙여 넣기 형식이 달라 함께 둔다.

use crate::pixels;
use objc2::AnyThread;
use objc2_app_kit::{NSBitmapImageRep, NSPasteboard, NSPasteboardTypePNG, NSPasteboardTypeString, NSPasteboardTypeTIFF};
use objc2_foundation::{NSData, NSString};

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
    write_image(&NSPasteboard::generalPasteboard(), w, h, bgra, png)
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
    if w == 0 || h == 0 || bgra.len() < (w * h * 4) as usize {
        return Err("empty image".into());
    }
    let tiff = tiff_from_bgra(w, h, bgra);
    write_prepared_image(pb, png, tiff.as_deref())
}

pub fn set_text(text: &str) -> Result<(), String> {
    write_text(&NSPasteboard::generalPasteboard(), text)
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
}
