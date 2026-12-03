//! CGImage ↔ BGRA(위→아래, 헤더 없음). 계약 프레임은 알파 255, 커서 스프라이트는 곧은 알파.

use objc2_core_foundation::{CFData, CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{CGDataProvider, CGImage, CGImageAlphaInfo};
use std::ffi::c_void;

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGBitmapContextCreate(data: *mut c_void, w: usize, h: usize, bpc: usize, bpr: usize, space: *const c_void, info: u32) -> *mut c_void;
    fn CGContextDrawImage(c: *mut c_void, rect: CGRect, image: *const c_void);
    fn CGContextRelease(c: *mut c_void);
    fn CGColorSpaceCreateWithName(name: *const c_void) -> *mut c_void;
    fn CGColorSpaceRelease(space: *mut c_void);
    fn CGImageCreate(
        w: usize,
        h: usize,
        bpc: usize,
        bpp: usize,
        bpr: usize,
        space: *const c_void,
        info: u32,
        provider: *const c_void,
        decode: *const f64,
        interpolate: bool,
        intent: i32,
    ) -> *mut c_void;
    fn CGDataProviderCreateWithCFData(data: *const c_void) -> *mut c_void;
    fn CGDataProviderRelease(p: *mut c_void);
    static kCGColorSpaceSRGB: *const c_void;
}

/// `kCGBitmapByteOrderMask` · `kCGBitmapFloatComponents`
const BYTE_ORDER_MASK: u32 = 0x7000;
const FLOAT_COMPONENTS: u32 = 1 << 8;

/// 메모리 순서 B,G,R,A(32비트 리틀 엔디언 + 알파 앞).
const BGRA_PREMUL: u32 = 2 << 12 | 2; // ByteOrder32Little | PremultipliedFirst
const BGRA_SKIP: u32 = 2 << 12 | 6; // ByteOrder32Little | NoneSkipFirst

/// sRGB로 칠한 BGRA 바탕에 그림을 그려 바이트로(색 공간·형식이 무엇이든).
fn draw(img: &CGImage, w: usize, h: usize, info: u32) -> Option<Vec<u8>> {
    let mut out = vec![0u8; w * h * 4];
    // SAFETY: 버퍼는 이 함수 끝까지 살아 있고, 만든 CG 객체는 모두 놓는다.
    unsafe {
        let cs = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        if cs.is_null() {
            return None;
        }
        let ctx = CGBitmapContextCreate(out.as_mut_ptr().cast(), w, h, 8, w * 4, cs, info);
        CGColorSpaceRelease(cs);
        if ctx.is_null() {
            return None;
        }
        CGContextDrawImage(ctx, CGRect { origin: CGPoint { x: 0.0, y: 0.0 }, size: CGSize { width: w as f64, height: h as f64 } }, (img as *const CGImage).cast());
        CGContextRelease(ctx);
    }
    Some(out)
}

/// 화면 그림 → 불투명 BGRA. 이미 BGRA 32비트면 줄만 옮겨 담는다(SCK 기본 형식), 아니면 sRGB로 다시 그린다.
pub fn opaque_bgra(img: &CGImage) -> Option<(u32, u32, Vec<u8>)> {
    let (w, h) = (CGImage::width(Some(img)), CGImage::height(Some(img)));
    if w == 0 || h == 0 {
        return None;
    }
    let info = CGImage::bitmap_info(Some(img)).0;
    let alpha = CGImage::alpha_info(Some(img));
    let bgra_like = CGImage::bits_per_pixel(Some(img)) == 32
        && CGImage::bits_per_component(Some(img)) == 8
        && info & BYTE_ORDER_MASK == 2 << 12
        && (alpha == CGImageAlphaInfo::PremultipliedFirst || alpha == CGImageAlphaInfo::NoneSkipFirst || alpha == CGImageAlphaInfo::First)
        && info & FLOAT_COMPONENTS == 0;
    if bgra_like {
        // 한 번만 옮긴다(줄 끝 여백 건너뛰기 + 알파 255를 같은 고리에서). 4K 한 장 = 33 MB.
        let data: CFRetained<CFData> = CGDataProvider::data(CGImage::data_provider(Some(img)).as_deref())?;
        let bpr = CGImage::bytes_per_row(Some(img));
        // SAFETY: `data`가 이 블록 끝까지 살아 있고 그동안 바뀌지 않는다(복사본).
        let src = unsafe { data.as_bytes_unchecked() };
        if bpr < w * 4 || src.len() < bpr * (h - 1) + w * 4 {
            return None;
        }
        let mut out = vec![0u8; w * h * 4];
        for (row, dst) in out.chunks_exact_mut(w * 4).enumerate() {
            opaque_copy(dst, &src[row * bpr..row * bpr + w * 4]);
        }
        return Some((w as u32, h as u32, out));
    }
    let mut px = draw(img, w, h, BGRA_SKIP)?;
    for a in px.iter_mut().skip(3).step_by(4) {
        *a = 255;
    }
    Some((w as u32, h as u32, px))
}

/// 화소 4바이트를 u32 하나로 옮기며 알파를 255로(최적화 빌드에서 벡터화된다).
fn opaque_copy(dst: &mut [u8], src: &[u8]) {
    for (o, i) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
        let p = u32::from_le_bytes([i[0], i[1], i[2], i[3]]) | 0xFF00_0000;
        o.copy_from_slice(&p.to_le_bytes());
    }
}

/// 그림(커서 등) → 곧은 알파 BGRA, 크기 `w × h`로 그린다.
pub fn straight_bgra(img: &CGImage, w: usize, h: usize) -> Option<Vec<u8>> {
    let mut px = draw(img, w, h, BGRA_PREMUL)?;
    for p in px.chunks_exact_mut(4) {
        let a = p[3] as u32;
        for c in &mut p[..3] {
            if let Some(v) = (*c as u32 * 255 + a / 2).checked_div(a) {
                *c = v.min(255) as u8;
            }
        }
    }
    Some(px)
}

/// 클립보드·이미지 디코딩용: 색 공간을 검사 없이 건너뛰지 않고 **항상 `kCGColorSpaceSRGB`**로 그려
/// Display P3 등 ICC 프로파일을 sRGB straight BGRA로 정규화한다. 반환 = `(w, h, bgra, has_alpha)`.
pub fn srgb_bgra_from_cgimage(img: &CGImage) -> Option<(u32, u32, Vec<u8>, bool)> {
    let (w, h) = (CGImage::width(Some(img)), CGImage::height(Some(img)));
    if w == 0 || h == 0 {
        return None;
    }
    let alpha = CGImage::alpha_info(Some(img));
    let opaque_src = matches!(
        alpha,
        CGImageAlphaInfo::None | CGImageAlphaInfo::NoneSkipFirst | CGImageAlphaInfo::NoneSkipLast
    );
    if opaque_src {
        let mut px = draw(img, w, h, BGRA_SKIP)?;
        for a in px.iter_mut().skip(3).step_by(4) {
            *a = 255;
        }
        return Some((w as u32, h as u32, px, false));
    }
    let mut px = draw(img, w, h, BGRA_PREMUL)?;
    for p in px.chunks_exact_mut(4) {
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
    let has_alpha = ink_domain::image::has_any_transparency(&px);
    Some((w as u32, h as u32, px, has_alpha))
}

/// 불투명 BGRA → CGImage(sRGB). 클립보드 TIFF용.
pub fn image_from_bgra(w: u32, h: u32, bgra: &[u8]) -> Option<CFRetained<CGImage>> {
    if w == 0 || h == 0 {
        return None;
    }
    let row_bytes = (w as usize).checked_mul(4)?;
    let need = row_bytes.checked_mul(h as usize)?;
    if bgra.len() < need {
        return None;
    }
    let data = CFData::from_bytes(bgra);
    // SAFETY: 데이터 제공자는 CFData를 붙잡고, 그림은 제공자를 붙잡는다. 만든 객체는 여기서 놓는다.
    unsafe {
        let provider = CGDataProviderCreateWithCFData((&*data as *const CFData).cast());
        if provider.is_null() {
            return None;
        }
        let cs = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        if cs.is_null() {
            CGDataProviderRelease(provider);
            return None;
        }
        let img = CGImageCreate(w as usize, h as usize, 8, 32, row_bytes, cs, BGRA_SKIP, provider, std::ptr::null(), false, 0);
        CGColorSpaceRelease(cs);
        CGDataProviderRelease(provider);
        let img = std::ptr::NonNull::new(img.cast::<CGImage>())?;
        Some(CFRetained::from_raw(img))
    }
}

/// 비트맵(sRGB BGRA, 메모리 위→아래)에 그려 받는다. 층 나무를 창 없이 그려 볼 때(시험).
#[cfg(test)]
pub(crate) fn render_bgra(w: usize, h: usize, f: impl FnOnce(&objc2_core_graphics::CGContext)) -> Option<Vec<u8>> {
    let mut out = vec![0u8; w * h * 4];
    // SAFETY: 버퍼는 이 함수 끝까지 살아 있고, 만든 CG 객체는 모두 놓는다. 문맥 포인터는 CGContext다.
    unsafe {
        let cs = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        let ctx = CGBitmapContextCreate(out.as_mut_ptr().cast(), w, h, 8, w * 4, cs, BGRA_PREMUL);
        CGColorSpaceRelease(cs);
        if ctx.is_null() {
            return None;
        }
        f(&*(ctx as *const objc2_core_graphics::CGContext));
        CGContextRelease(ctx);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 화면_그림은_한_번에_불투명_bgra로() {
        let (w, h) = (3840u32, 2160u32);
        let mut bgra = vec![0u8; (w * h * 4) as usize];
        for (i, p) in bgra.chunks_exact_mut(4).enumerate() {
            p.copy_from_slice(&[(i % 251) as u8, (i % 13) as u8, 0x7F, 0]);
        }
        let img = image_from_bgra(w, h, &bgra).expect("CGImage");
        let t = std::time::Instant::now();
        let (ow, oh, px) = opaque_bgra(&img).expect("BGRA");
        eprintln!("opaque_bgra 4K in {:?}", t.elapsed());
        assert_eq!((ow, oh), (w, h));
        // 색은 그대로, 알파만 255
        for i in [0usize, 1, 1234, (w * h - 1) as usize] {
            let o = &px[i * 4..i * 4 + 4];
            assert_eq!(o, &[(i % 251) as u8, (i % 13) as u8, 0x7F, 255], "화소 {i}");
        }
    }

    #[test]
    fn 짧은_버퍼와_영_크기에서는_이미지를_만들지_않는다() {
        assert!(image_from_bgra(10, 10, &[0u8; 16]).is_none());
        assert!(image_from_bgra(0, 10, &[]).is_none());
        assert!(image_from_bgra(10, 0, &[]).is_none());
        assert!(image_from_bgra(u32::MAX, 1, &[]).is_none());
    }
}
