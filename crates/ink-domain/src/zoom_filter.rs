//! 공통 GPU 업스케일링·축소·1× 패스스루 수학 SSOT (`R-ZOOM-QUAL` · GLSL · HLSL · MSL 공통 규격).
//!
//! 1×에서는 양 끝 픽셀 격자 오차를 검증해 비트-정확 패스스루를 보장하고,
//! 확대(`d <= 1.0`)에는 1패스 Sharp-Bilinear(양수 4-tap, 링잉 0, 추가 색차 0),
//! 축소(`d > 1.0`)에는 축별 면적(Area) 필터 + 좁은 sRGB↔Linear 연속 혼합을 적용한다.

use crate::zoom::ViewportF;

/// 축별 1× 패스스루 허용 픽셀 격자 오차(양 끝 인덱스 기준).
pub const PASSTHROUGH_EPS: f64 = 1e-3;
/// 축소 필터가 sRGB 코드값 평균에서 선형광 평균으로 완전히 전환되는 step 상한.
pub const AREA_GAMMA_BLEND_HI: f64 = 1.25;
/// 축별 면적 필터 최대 샘플 탭(한쪽 축 최대 16 texel).
pub const AREA_MAX_TAPS: i32 = 16;

pub const FLAG_PASSTHROUGH: u32 = 1 << 0;
pub const FLAG_SWIZZLE_BGRA: u32 = 1 << 1;
pub const FLAG_HDR_TONEMAP: u32 = 1 << 2;
pub const FLAG_FILTER_EASU_EXP: u32 = 1 << 3;

/// 기본 배경 플레이스홀더(`#2A2B2E`, sRGB 0..1).
pub const PLACEHOLDER_RGB: [f32; 3] = [0x2a as f32 / 255.0, 0x2b as f32 / 255.0, 0x2e as f32 / 255.0];

/// 셰이더 필터 모드(`v2-core` Sharp-Bilinear 기본 vs `v2-exp` 비교용).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FilterMode {
    #[default]
    SharpBilinear,
    EasuExp,
}

/// GLSL · HLSL · MSL이 1:1로 공유하는 80바이트(16바이트 × 5) Uniform/Constant 버퍼 레이아웃.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoomShaderUniforms {
    pub origin: [f32; 2],
    pub step: [f32; 2],
    pub tex_size: [f32; 2],
    pub out_size: [f32; 2],
    pub valid_max: [f32; 2],
    pub passthrough_k: [i32; 2],
    pub flags: u32,
    pub cas_strength: f32,
    pub _pad0: f32,
    pub _pad1: f32,
    pub placeholder_rgb: [f32; 3],
    pub _pad2: f32,
}

const _: [(); 80] = [(); std::mem::size_of::<ZoomShaderUniforms>()];

/// 한 축에서 출력 픽셀 격자가 정수 오프셋 `k`의 원본 픽셀 격자와 0-LSB로 일치하는지 검사한다.
///
/// 양 끝 출력 인덱스 `j ∈ {0, out_len - 1}`에서 `|(origin - k) + (j + 0.5) * (step - 1.0)| <= eps`
/// 이고 `k..k+out_len`이 `[0, tex_len]` 안에 완전히 들어올 때만 `Some(k)`를 반환한다.
/// 예: `3840 -> 3839`에서 `origin=0, step=3840/3839`이면 우측 오차가 `0.99987 px`이므로 `None`이 된다.
pub fn is_axis_grid_aligned(origin: f64, step: f64, out_len: u32, tex_len: u32, eps: f64) -> Option<i32> {
    if out_len == 0 || tex_len == 0 || !origin.is_finite() || !step.is_finite() || step <= 0.0 || !eps.is_finite() || eps < 0.0 {
        return None;
    }
    let k_f = origin.round();
    if k_f < 0.0 || k_f > i32::MAX as f64 {
        return None;
    }
    let k = k_f as i32;
    if i64::from(k) + i64::from(out_len) > i64::from(tex_len) {
        return None;
    }
    let e0 = ((origin - k_f) + 0.5 * (step - 1.0)).abs();
    let last_j = (out_len - 1) as f64 + 0.5;
    let e1 = ((origin - k_f) + last_j * (step - 1.0)).abs();
    (e0 <= eps && e1 <= eps).then_some(k)
}

/// `ViewportF`, 텍스처/유효영역/출력/모니터 크기에서 3개 GPU 공통 상수 버퍼를 생성한다.
#[allow(clippy::too_many_arguments)]
pub fn compute_zoom_shader_uniforms(
    vp: ViewportF,
    tex_size: (u32, u32),
    valid_size: (u32, u32),
    out_size: (u32, u32),
    monitor_size: (u32, u32),
    filter: FilterMode,
    cas_strength: f32,
    swizzle_bgra: bool,
    hdr_tonemap: bool,
) -> ZoomShaderUniforms {
    let tw = tex_size.0.max(1);
    let th = tex_size.1.max(1);
    let vw = valid_size.0.clamp(1, tw);
    let vh = valid_size.1.clamp(1, th);
    let ow = out_size.0.max(1);
    let oh = out_size.1.max(1);
    let mw = monitor_size.0.max(1) as f64;
    let mh = monitor_size.1.max(1) as f64;
    let scale = if vp.scale.is_finite() && vp.scale >= 1.0 { vp.scale } else { 1.0 };

    // 유효 캡처 크기가 모니터 논리/물리 크기와 다를 때(Scaled HiDPI 등) 비율 반영
    let cap_per_mon_x = f64::from(vw) / mw;
    let cap_per_mon_y = f64::from(vh) / mh;
    let ox_base = if vp.ox.is_finite() { vp.ox * cap_per_mon_x } else { 0.0 };
    let oy_base = if vp.oy.is_finite() { vp.oy * cap_per_mon_y } else { 0.0 };
    let step_x = f64::from(vw) / (f64::from(ow) * scale);
    let step_y = f64::from(vh) / (f64::from(oh) * scale);

    let pass_x = is_axis_grid_aligned(ox_base, step_x, ow, vw, PASSTHROUGH_EPS);
    let pass_y = is_axis_grid_aligned(oy_base, step_y, oh, vh, PASSTHROUGH_EPS);
    let passthrough = match (pass_x, pass_y) {
        (Some(kx), Some(ky)) if !hdr_tonemap => Some((kx, ky)),
        _ => None,
    };

    let mut flags = 0u32;
    if passthrough.is_some() {
        flags |= FLAG_PASSTHROUGH;
    }
    if swizzle_bgra {
        flags |= FLAG_SWIZZLE_BGRA;
    }
    if hdr_tonemap {
        flags |= FLAG_HDR_TONEMAP;
    }
    if filter == FilterMode::EasuExp {
        flags |= FLAG_FILTER_EASU_EXP;
    }

    let (kx, ky) = passthrough.unwrap_or((0, 0));
    let safe_cas = if cas_strength.is_finite() && cas_strength > 0.0 { cas_strength } else { 0.0 };

    ZoomShaderUniforms {
        origin: [ox_base as f32, oy_base as f32],
        step: [step_x as f32, step_y as f32],
        tex_size: [tw as f32, th as f32],
        out_size: [ow as f32, oh as f32],
        valid_max: [(vw - 1) as f32, (vh - 1) as f32],
        passthrough_k: [kx, ky],
        flags,
        cas_strength: safe_cas,
        _pad0: 0.0,
        _pad1: 0.0,
        placeholder_rgb: PLACEHOLDER_RGB,
        _pad2: 0.0,
    }
}

/// 비교 트랙(`v2-exp`)용 배율 연동 Luma-Only RCAS 강도 곡선: `0.20 * smoothstep(1.0, 2.0, s)`.
pub fn compute_luma_rcas_gain(scale: f64) -> f64 {
    if !scale.is_finite() || scale <= 1.0 {
        return 0.0;
    }
    let t = (scale - 1.0).clamp(0.0, 1.0);
    0.20 * (t * t * (3.0 - 2.0 * t))
}

/// Rec.709 휘도(`Y'`)에만 보정량 `δ`를 적용하고 `[0, 1]` 경계 안으로 대칭 클램핑한다.
/// 양자화 전 RGB 세 채널에 동일한 스칼라 `δ`를 더하므로 채널 간 차(`R-G`, `G-B`) 증가량이 정확히 0이다.
pub fn apply_luma_only_delta(rgb: [f64; 3], y_sharp: f64, gain: f64) -> [f64; 3] {
    if gain <= 0.0 || !gain.is_finite() || !y_sharp.is_finite() {
        return rgb;
    }
    let [r, g, b] = [rgb[0].clamp(0.0, 1.0), rgb[1].clamp(0.0, 1.0), rgb[2].clamp(0.0, 1.0)];
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let raw_delta = gain * (y_sharp - y);
    let min_c = r.min(g).min(b);
    let max_c = r.max(g).max(b);
    let delta = raw_delta.clamp(-min_c, 1.0 - max_c);
    [(r + delta).clamp(0.0, 1.0), (g + delta).clamp(0.0, 1.0), (b + delta).clamp(0.0, 1.0)]
}

#[inline]
fn srgb_to_linear(c: f64) -> f64 {
    let x = c.clamp(0.0, 1.0);
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
fn linear_to_srgb(c: f64) -> f64 {
    let x = c.clamp(0.0, 1.0);
    if x <= 0.003_130_8 {
        x * 12.92
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    }
}

#[inline]
fn load_rgba01(src: &[u8], tex_w: i32, max_x: i32, max_y: i32, px: i32, py: i32, swizzle_bgra: bool) -> [f64; 3] {
    let cx = px.clamp(0, max_x) as usize;
    let cy = py.clamp(0, max_y) as usize;
    let idx = (cy * tex_w as usize + cx) * 4;
    if idx + 2 >= src.len() {
        return [0.0; 3];
    }
    if swizzle_bgra {
        [src[idx + 2] as f64 / 255.0, src[idx + 1] as f64 / 255.0, src[idx] as f64 / 255.0]
    } else {
        [src[idx] as f64 / 255.0, src[idx + 1] as f64 / 255.0, src[idx + 2] as f64 / 255.0]
    }
}

/// CPU 참조 렌더러(`ZoomShaderUniforms`와 1:1 동일 수식) — 합성 차트 및 GPU readback 비교 기준.
pub fn cpu_reference_render_rgba8(src: &[u8], tex_w: u32, _tex_h: u32, u: &ZoomShaderUniforms) -> Vec<u8> {
    let out_w = (u.out_size[0].round() as usize).max(1);
    let out_h = (u.out_size[1].round() as usize).max(1);
    let max_x = u.valid_max[0].round() as i32;
    let max_y = u.valid_max[1].round() as i32;
    let swizzle = (u.flags & FLAG_SWIZZLE_BGRA) != 0;
    let passthrough = (u.flags & FLAG_PASSTHROUGH) != 0;
    let mut out = vec![255u8; out_w * out_h * 4];

    for jy in 0..out_h {
        for jx in 0..out_w {
            let dst = (jy * out_w + jx) * 4;
            if passthrough {
                let rgb = load_rgba01(
                    src,
                    tex_w as i32,
                    max_x,
                    max_y,
                    jx as i32 + u.passthrough_k[0],
                    jy as i32 + u.passthrough_k[1],
                    swizzle,
                );
                out[dst] = (rgb[0] * 255.0).round().clamp(0.0, 255.0) as u8;
                out[dst + 1] = (rgb[1] * 255.0).round().clamp(0.0, 255.0) as u8;
                out[dst + 2] = (rgb[2] * 255.0).round().clamp(0.0, 255.0) as u8;
                out[dst + 3] = 255;
                continue;
            }

            let sx0 = u.origin[0] as f64 + jx as f64 * u.step[0] as f64;
            let sy0 = u.origin[1] as f64 + jy as f64 * u.step[1] as f64;
            let sx1 = sx0 + u.step[0] as f64;
            let sy1 = sy0 + u.step[1] as f64;
            if sx1 < 0.0 || sy1 < 0.0 || sx0 > (max_x + 1) as f64 || sy0 > (max_y + 1) as f64 {
                out[dst] = (u.placeholder_rgb[0] * 255.0).round().clamp(0.0, 255.0) as u8;
                out[dst + 1] = (u.placeholder_rgb[1] * 255.0).round().clamp(0.0, 255.0) as u8;
                out[dst + 2] = (u.placeholder_rgb[2] * 255.0).round().clamp(0.0, 255.0) as u8;
                out[dst + 3] = 255;
                continue;
            }

            let dx = u.step[0] as f64;
            let dy = u.step[1] as f64;
            let rgb = if dx <= 1.0 && dy <= 1.0 {
                // Sharp-Bilinear 양축
                let tx = u.origin[0] as f64 + (jx as f64 + 0.5) * dx - 0.5;
                let ty = u.origin[1] as f64 + (jy as f64 + 0.5) * dy - 0.5;
                let ix = tx.floor() as i32;
                let iy = ty.floor() as i32;
                let fx = tx - ix as f64;
                let fy = ty - iy as f64;
                let ux = ((fx - 0.5) / dx.max(1e-6) + 0.5).clamp(0.0, 1.0);
                let uy = ((fy - 0.5) / dy.max(1e-6) + 0.5).clamp(0.0, 1.0);

                let c00 = load_rgba01(src, tex_w as i32, max_x, max_y, ix, iy, swizzle);
                let c10 = load_rgba01(src, tex_w as i32, max_x, max_y, ix + 1, iy, swizzle);
                let c01 = load_rgba01(src, tex_w as i32, max_x, max_y, ix, iy + 1, swizzle);
                let c11 = load_rgba01(src, tex_w as i32, max_x, max_y, ix + 1, iy + 1, swizzle);
                let mut res = [0.0; 3];
                for ch in 0..3 {
                    let top = c00[ch] * (1.0 - ux) + c10[ch] * ux;
                    let bot = c01[ch] * (1.0 - ux) + c11[ch] * ux;
                    res[ch] = top * (1.0 - uy) + bot * uy;
                }
                res
            } else {
                // 혼합 또는 양축 축소: 각 축 가중치 목록 구성 (x: Area 또는 Sharp-Bilinear 2-tap, y: 동일)
                let axis_taps = |origin: f64, d: f64, j: usize| -> [(i32, f64); AREA_MAX_TAPS as usize] {
                    let mut taps = [(0, 0.0); AREA_MAX_TAPS as usize];
                    if d <= 1.0 {
                        let t = origin + (j as f64 + 0.5) * d - 0.5;
                        let i = t.floor() as i32;
                        let f = t - i as f64;
                        let u_w = ((f - 0.5) / d.max(1e-6) + 0.5).clamp(0.0, 1.0);
                        taps[0] = (i, 1.0 - u_w);
                        taps[1] = (i + 1, u_w);
                    } else {
                        let a = origin + j as f64 * d;
                        let b = origin + (j + 1) as f64 * d;
                        let i0 = a.floor() as i32;
                        let i1 = (b.ceil() as i32 - 1).max(i0);
                        let count = (i1 - i0 + 1).min(AREA_MAX_TAPS);
                        let mut sum = 0.0;
                        for idx in 0..count {
                            let ii = i0 + idx;
                            let w = (b.min((ii + 1) as f64) - a.max(ii as f64)).max(0.0);
                            taps[idx as usize] = (ii, w);
                            sum += w;
                        }
                        if sum > 0.0 {
                            for tap in taps.iter_mut().take(count as usize) {
                                tap.1 /= sum;
                            }
                        } else {
                            taps[0] = (i0, 1.0);
                        }
                    }
                    taps
                };
                let xt = axis_taps(u.origin[0] as f64, dx, jx);
                let yt = axis_taps(u.origin[1] as f64, dy, jy);
                let d_max = dx.max(dy);
                let lin_blend = ((d_max - 1.0) / (AREA_GAMMA_BLEND_HI - 1.0)).clamp(0.0, 1.0);

                let mut srgb_acc = [0.0; 3];
                let mut lin_acc = [0.0; 3];
                for &(iy, wy) in &yt {
                    if wy <= 0.0 {
                        continue;
                    }
                    for &(ix, wx) in &xt {
                        if wx <= 0.0 {
                            continue;
                        }
                        let w = wx * wy;
                        let c = load_rgba01(src, tex_w as i32, max_x, max_y, ix, iy, swizzle);
                        for ch in 0..3 {
                            srgb_acc[ch] += c[ch] * w;
                            lin_acc[ch] += srgb_to_linear(c[ch]) * w;
                        }
                    }
                }
                [
                    srgb_acc[0] * (1.0 - lin_blend) + linear_to_srgb(lin_acc[0]) * lin_blend,
                    srgb_acc[1] * (1.0 - lin_blend) + linear_to_srgb(lin_acc[1]) * lin_blend,
                    srgb_acc[2] * (1.0 - lin_blend) + linear_to_srgb(lin_acc[2]) * lin_blend,
                ]
            };

            out[dst] = (rgb[0] * 255.0).round().clamp(0.0, 255.0) as u8;
            out[dst + 1] = (rgb[1] * 255.0).round().clamp(0.0, 255.0) as u8;
            out[dst + 2] = (rgb[2] * 255.0).round().clamp(0.0, 255.0) as u8;
            out[dst + 3] = 255;
        }
    }
    out
}

/// Scaled HiDPI 인계 정규화(`P0-SCALED-HIDPI`): 캡처 `(src_w, src_h)`를 모니터 크기 `(dst_w, dst_h)`로 1회 리샘플링한다.
pub fn normalize_bgra_frame(src: &[u8], src_w: u32, src_h: u32, dst_w: u32, dst_h: u32) -> Option<Vec<u8>> {
    if src_w == 0 || src_h == 0 || dst_w == 0 || dst_h == 0 {
        return None;
    }
    let expected = (src_w as usize).checked_mul(src_h as usize)?.checked_mul(4)?;
    if src.len() != expected {
        return None;
    }
    if (src_w, src_h) == (dst_w, dst_h) {
        return Some(src.to_vec());
    }
    let u = compute_zoom_shader_uniforms(
        ViewportF { ox: 0.0, oy: 0.0, scale: 1.0 },
        (src_w, src_h),
        (src_w, src_h),
        (dst_w, dst_h),
        (dst_w, dst_h),
        FilterMode::SharpBilinear,
        0.0,
        false,
        false,
    );
    let mut bgra = cpu_reference_render_rgba8(src, src_w, src_h, &u);
    for px in bgra.chunks_exact_mut(4) {
        px[3] = 255;
    }
    Some(bgra)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_chart(w: u32, h: u32) -> Vec<u8> {
        let mut buf = vec![255u8; (w as usize) * (h as usize) * 4];
        for y in 0..h {
            for x in 0..w {
                let i = (y as usize * w as usize + x as usize) * 4;
                // 기본 회색 배경
                let mut rgb = [210u8, 210, 210];
                // 1px 격자 (짝/홀)
                if (x + y) % 2 == 0 && x < 16 && y < 16 {
                    rgb = [20, 20, 20];
                }
                // 1px 수직/수평 획
                if x == 20 && (4..28).contains(&y) {
                    rgb = [10, 10, 10];
                }
                if y == 20 && (18..36).contains(&x) {
                    rgb = [15, 15, 15];
                }
                // 45도 대각선
                if x == y && (32..64).contains(&x) {
                    rgb = [0, 0, 0];
                }
                // RGB / BGR ClearType 스트립
                if y == 40 && (8..16).contains(&x) {
                    rgb = match (x - 8) % 3 {
                        0 => [240, 20, 20],
                        1 => [20, 230, 20],
                        _ => [20, 20, 240],
                    };
                }
                // 비대칭 네 모서리 표식
                if x == 0 && y == 0 {
                    rgb = [255, 0, 0];
                } else if x == w - 1 && y == 0 {
                    rgb = [0, 255, 0];
                } else if x == 0 && y == h - 1 {
                    rgb = [0, 0, 255];
                } else if x == w - 1 && y == h - 1 {
                    rgb = [255, 255, 0];
                }
                buf[i] = rgb[0];
                buf[i + 1] = rgb[1];
                buf[i + 2] = rgb[2];
                buf[i + 3] = 255;
            }
        }
        buf
    }

    #[test]
    fn 일배율_패스스루는_홀수크기_모서리_1px격자를_0_lsb로_보존하고_3840대3839를_거부한다() {
        let (w, h) = (137, 79);
        let src = synthetic_chart(w, h);
        let u = compute_zoom_shader_uniforms(
            ViewportF { ox: 0.0, oy: 0.0, scale: 1.0 },
            (w, h),
            (w, h),
            (w, h),
            (w, h),
            FilterMode::SharpBilinear,
            0.0,
            false,
            false,
        );
        assert_ne!(u.flags & FLAG_PASSTHROUGH, 0);
        let out = cpu_reference_render_rgba8(&src, w, h, &u);
        assert_eq!(out, src, "1× 동일 해상도·원점0은 비트 완전 일치");

        // 3840 -> 3839: 우측 끝 오차가 약 0.99987 px이므로 패스스루 거부
        assert_eq!(is_axis_grid_aligned(0.0, 3840.0 / 3839.0, 3839, 3840, PASSTHROUGH_EPS), None);
        // 반픽셀 이동은 패스스루 거부
        assert_eq!(is_axis_grid_aligned(0.5, 1.0, 100, 100, PASSTHROUGH_EPS), None);
        // 정수 크롭 오프셋(k=10)은 허용
        assert_eq!(is_axis_grid_aligned(10.0002, 1.0, 100, 200, PASSTHROUGH_EPS), Some(10));
    }

    #[test]
    fn 샤프_바이리니어는_고배율에서도_오버슈트0_무채색색차0_1px획을_보존한다() {
        let (w, h) = (64, 64);
        let src = synthetic_chart(w, h);
        // origin=(16, 4) 근처로 맞춰 x=20(y=4..28) 1px 세로획과 주변 배경(210)이 모든 배율에서 뷰포트 안에 들어오게 둔다.
        for scale in [1.2, 2.0, 4.0, 8.0] {
            let u = compute_zoom_shader_uniforms(
                ViewportF { ox: 16.0, oy: 6.0, scale },
                (w, h),
                (w, h),
                (w, h),
                (w, h),
                FilterMode::SharpBilinear,
                0.0,
                false,
                false,
            );
            assert_eq!(u.flags & FLAG_PASSTHROUGH, 0);
            let out = cpu_reference_render_rgba8(&src, w, h, &u);
            // x=20 획과 배경(210) 구간만 지나는 y=10 행에서 색차 0 및 [10, 210] 범위 밖 오버슈트 없음 확인
            // (유효 콘텐츠 경계 밖은 placeholder #2A2B2E)
            let jy = (((10.5 - 6.0) * scale).floor() as usize).min((h - 1) as usize);
            let mut min_val = 255u8;
            let mut max_val = 0u8;
            for jx in 0..w as usize {
                let idx = (jy * w as usize + jx) * 4;
                let sx0 = u.origin[0] as f64 + jx as f64 * u.step[0] as f64;
                let sx1 = sx0 + u.step[0] as f64;
                if sx1 < 0.0 || sx0 > w as f64 {
                    assert_eq!(&out[idx..idx + 3], &[0x2a, 0x2b, 0x2e]);
                    continue;
                }
                assert_eq!(out[idx], out[idx + 1]);
                assert_eq!(out[idx + 1], out[idx + 2]);
                assert!((10..=210).contains(&out[idx]), "오버슈트/언더슈트 발생: scale={scale}, v={}", out[idx]);
                min_val = min_val.min(out[idx]);
                max_val = max_val.max(out[idx]);
            }
            assert_eq!(min_val, 10, "scale={scale}에서 1px 획 중심 원색(10) 완전 보존");
            assert_eq!(max_val, 210, "scale={scale}에서 배경(210) 완전 보존");
        }
    }

    #[test]
    fn 축별_면적_축소는_사대삼_체크무늬와_감마전이_연속성을_유지한다() {
        // 4x4 흑백 1px 체크무늬 -> 3x3 다운스케일
        let src = synthetic_chart(16, 16);
        let u = compute_zoom_shader_uniforms(
            ViewportF { ox: 0.0, oy: 0.0, scale: 1.0 },
            (16, 16),
            (16, 16),
            (12, 12),
            (12, 12),
            FilterMode::SharpBilinear,
            0.0,
            false,
            false,
        );
        assert_eq!(u.flags & FLAG_PASSTHROUGH, 0);
        let out = cpu_reference_render_rgba8(&src, 16, 16, &u);
        // 모서리 제외 안쪽 체크무늬 평균이 검은색(20)과 밝은색(210) 사이의 중간 회색으로 안정 수렴
        let center = (6 * 12 + 6) * 4;
        assert!(out[center] > 40 && out[center] < 190, "4/3 체크무늬 면적 평균={}", out[center]);
    }

    #[test]
    fn 루마_온리_rcas는_색차를_증가시키지_않고_normalized_hidpi를_지원한다() {
        assert_eq!(compute_luma_rcas_gain(1.0), 0.0);
        assert!((compute_luma_rcas_gain(2.0) - 0.20).abs() < 1e-12);
        let c = [0.2, 0.5, 0.8];
        let sharpened = apply_luma_only_delta(c, 0.9, 0.20);
        let diff_before = ((c[0] - c[1]).abs(), (c[1] - c[2]).abs());
        let diff_after = ((sharpened[0] - sharpened[1]).abs(), (sharpened[1] - sharpened[2]).abs());
        assert!((diff_before.0 - diff_after.0).abs() < 1e-12);
        assert!((diff_before.1 - diff_after.1).abs() < 1e-12);

        // Scaled HiDPI 4x4 -> 2x2 정규화
        let src = synthetic_chart(8, 8);
        let normed = normalize_bgra_frame(&src, 8, 8, 4, 4).unwrap();
        assert_eq!(normed.len(), 4 * 4 * 4);
        assert!(normed.chunks_exact(4).all(|p| p[3] == 255));
    }
}
