//! 공통 GPU 업스케일링·축소·1× 패스스루 수학 SSOT (`R-ZOOM-QUAL` v3 · GLSL · HLSL · MSL 공통 규격).
//!
//! 1×에서는 양 끝 픽셀 격자 오차를 검증해 비트-정확 패스스루를 보장하고,
//! 확대(`d <= 1.0`)에는 설정(`zoom.crispText`)에 따라:
//! - `CrispV3`(`선명`): 고대비 축은 Sharp-Bilinear(전이 폭 = 출력 1px, 선형), 저대비는 Clamped Catmull-Rom,
//!   사선은 구조 텐서 대각선 이방성(링잉 0, 추가 색차 0). **획 잉크량 보존**이 원칙이다: 확대·이동 중 위상이 바뀌어도
//!   1px 획의 잉크 합이 배율에 비례해 일정해야 글자가 "깨지며" 떨리지 않는다. 옛 v3의 전이 폭 52% 축소·smoothstep
//!   전이·Luma RCAS 기본 강도는 정지 피크를 조금 진하게 하는 대가로 분수 배율에서 획 잉크량을 15~26% 흔들어 뺐다
//!   (2026-12-09 측정). `cas_strength`(Luma RCAS)는 비교 실험 경로로만 남고 기본값은 0이다.
//! - `StandardCubic`(`표준`): 4×4 Clamped Catmull-Rom 보간(링잉 0)
//! - `SharpBilinear`(레거시): 2×2 4-tap Sharp-Bilinear
//!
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
pub const FLAG_CRISP_TEXT: u32 = 1 << 4;
pub const FLAG_FILTER_STANDARD_CUBIC: u32 = 1 << 5;

/// 기본 배경 플레이스홀더(`#2A2B2E`, sRGB 0..1).
pub const PLACEHOLDER_RGB: [f32; 3] = [0x2a as f32 / 255.0, 0x2b as f32 / 255.0, 0x2e as f32 / 255.0];

/// 셰이더 필터 모드(`CrispV3` 선명 기본 / `StandardCubic` 표준 / `SharpBilinear` 레거시 / `EasuExp` 비교).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FilterMode {
    #[default]
    SharpBilinear,
    StandardCubic,
    CrispV3,
    EasuExp,
}

impl FilterMode {
    /// 사용자 설정 `zoom.crispText` 값에서 런타임 Shader v3 모드를 결정한다.
    pub fn from_crisp_setting(crisp_text: bool) -> Self {
        if crisp_text {
            Self::CrispV3
        } else {
            Self::StandardCubic
        }
    }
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
    match filter {
        FilterMode::SharpBilinear => {}
        FilterMode::StandardCubic => flags |= FLAG_FILTER_STANDARD_CUBIC,
        FilterMode::CrispV3 => flags |= FLAG_CRISP_TEXT,
        FilterMode::EasuExp => flags |= FLAG_FILTER_EASU_EXP,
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

#[inline]
fn smoothstep01(x: f64) -> f64 {
    let t = x.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn cr_weights(f: f64) -> [f64; 4] {
    let f2 = f * f;
    let f3 = f2 * f;
    [
        -0.5 * f + f2 - 0.5 * f3,
        1.0 - 2.5 * f2 + 1.5 * f3,
        0.5 * f + 2.0 * f2 - 1.5 * f3,
        -0.5 * f2 + 0.5 * f3,
    ]
}

#[inline]
fn mix3(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

#[inline]
fn clamp3(c: [f64; 3], lo: [f64; 3], hi: [f64; 3]) -> [f64; 3] {
    [c[0].clamp(lo[0], hi[0]), c[1].clamp(lo[1], hi[1]), c[2].clamp(lo[2], hi[2])]
}

#[inline]
fn luma709(c: [f64; 3]) -> f64 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

fn sample_patch(p: &[[f64; 3]; 16], qx: f64, qy: f64) -> [f64; 3] {
    let sx = qx.clamp(0.0, 2.9999);
    let sy = qy.clamp(0.0, 2.9999);
    let ix0 = sx.floor() as usize;
    let iy0 = sy.floor() as usize;
    let fxp = sx - ix0 as f64;
    let fyp = sy - iy0 as f64;
    let r0 = iy0 * 4 + ix0;
    let r1 = (iy0 + 1) * 4 + ix0;
    let top = mix3(p[r0], p[r0 + 1], fxp);
    let bot = mix3(p[r1], p[r1 + 1], fxp);
    mix3(top, bot, fyp)
}

#[allow(clippy::too_many_arguments)]
fn upscale_v3_4x4(
    src: &[u8],
    tex_w: i32,
    max_x: i32,
    max_y: i32,
    ix: i32,
    iy: i32,
    fx: f64,
    fy: f64,
    dx: f64,
    dy: f64,
    swizzle: bool,
    crisp: bool,
    cas_strength: f64,
) -> [f64; 3] {
    let mut p = [[0.0f64; 3]; 16];
    let mut y = [0.0f64; 16];
    for r in 0..4 {
        for c in 0..4 {
            let idx = r * 4 + c;
            let rgb = load_rgba01(src, tex_w, max_x, max_y, ix + c as i32 - 1, iy + r as i32 - 1, swizzle);
            p[idx] = rgb;
            y[idx] = luma709(rgb);
        }
    }
    let lo = [
        p[5][0].min(p[6][0]).min(p[9][0]).min(p[10][0]),
        p[5][1].min(p[6][1]).min(p[9][1]).min(p[10][1]),
        p[5][2].min(p[6][2]).min(p[9][2]).min(p[10][2]),
    ];
    let hi = [
        p[5][0].max(p[6][0]).max(p[9][0]).max(p[10][0]),
        p[5][1].max(p[6][1]).max(p[9][1]).max(p[10][1]),
        p[5][2].max(p[6][2]).max(p[9][2]).max(p[10][2]),
    ];
    let rx = cr_weights(fx);
    let ry = cr_weights(fy);
    let mut b_cubic = [0.0f64; 3];
    for ch in 0..3 {
        let mut acc_y = 0.0;
        for (r, &wy) in ry.iter().enumerate() {
            let base = r * 4;
            let row = p[base][ch] * rx[0] + p[base + 1][ch] * rx[1] + p[base + 2][ch] * rx[2] + p[base + 3][ch] * rx[3];
            acc_y += row * wy;
        }
        b_cubic[ch] = acc_y.clamp(lo[ch], hi[ch]);
    }
    if !crisp {
        return b_cubic;
    }

    let y_lo = y[5].min(y[6]).min(y[9]).min(y[10]);
    let y_hi = y[5].max(y[6]).max(y[9]).max(y[10]);
    let contrast = y_hi - y_lo;
    let edge_w = smoothstep01((contrast - 0.08) / 0.27);
    let photo_w = smoothstep01((contrast - 0.05) / 0.25);

    // 전이 폭을 출력 1px(선형)로 두어 획 잉크량을 보존한다 — 좁히거나 smoothstep을 걸면 분수 배율에서 획이 떨린다.
    let ux = ((fx - 0.5) / dx.max(1e-5) + 0.5).clamp(0.0, 1.0);
    let uy = ((fy - 0.5) / dy.max(1e-5) + 0.5).clamp(0.0, 1.0);
    let b_sharp = mix3(mix3(p[5], p[6], ux), mix3(p[9], p[10], ux), uy);
    let b_axis = mix3(b_cubic, b_sharp, photo_w);

    let gx11 = 0.5 * (y[6] - y[4]);
    let gy11 = 0.5 * (y[9] - y[1]);
    let gx12 = 0.5 * (y[7] - y[5]);
    let gy12 = 0.5 * (y[10] - y[2]);
    let gx21 = 0.5 * (y[10] - y[8]);
    let gy21 = 0.5 * (y[13] - y[5]);
    let gx22 = 0.5 * (y[11] - y[9]);
    let gy22 = 0.5 * (y[14] - y[6]);

    let jxx = gx11 * gx11 + gx12 * gx12 + gx21 * gx21 + gx22 * gx22;
    let jyy = gy11 * gy11 + gy12 * gy12 + gy21 * gy21 + gy22 * gy22;
    let jxy = gx11 * gy11 + gx12 * gy12 + gx21 * gy21 + gx22 * gy22;
    let gx = 0.25 * (gx11 + gx12 + gx21 + gx22);
    let gy = 0.25 * (gy11 + gy12 + gy21 + gy22);
    let g2 = gx * gx + gy * gy;
    let len_g = (g2 + 1e-8).sqrt();
    let coh = ((jxx - jyy) * (jxx - jyy) + 4.0 * jxy * jxy).sqrt() / (jxx + jyy + 1e-5);
    let denom_diag = g2 + 1e-5;
    let diag_sin2 = (4.0 * gx * gx * gy * gy) / (denom_diag * denom_diag);
    let saddle = (1.0 - 1.5 * (y[5] - y[10]).abs().min((y[6] - y[9]).abs()) / (contrast + 1e-4)).clamp(0.0, 1.0);
    let grad_gate = smoothstep01((len_g - 0.02) / 0.10);
    let w_diag = (coh * diag_sin2 * saddle * edge_w * grad_gate).clamp(0.0, 0.85);

    let tx = -gy / len_g;
    let ty = gx / len_g;
    let qx0 = 1.0 + fx;
    let qy0 = 1.0 + fy;
    let pc = sample_patch(&p, qx0, qy0);
    let pp = sample_patch(&p, qx0 + 0.45 * tx, qy0 + 0.45 * ty);
    let pm = sample_patch(&p, qx0 - 0.45 * tx, qy0 - 0.45 * ty);
    let b_tan = [
        0.5 * pc[0] + 0.25 * pp[0] + 0.25 * pm[0],
        0.5 * pc[1] + 0.25 * pp[1] + 0.25 * pm[1],
        0.5 * pc[2] + 0.25 * pp[2] + 0.25 * pm[2],
    ];
    let b_diag = clamp3(mix3(b_cubic, b_tan, 0.65), lo, hi);
    let base_rgb = clamp3(mix3(b_axis, b_diag, w_diag), lo, hi);

    if cas_strength <= 0.0 || !cas_strength.is_finite() {
        return base_rgb;
    }
    let y_b = luma709(base_rgb);
    let y_ring = 0.125 * (y[1] + y[2] + y[4] + y[7] + y[8] + y[11] + y[13] + y[14]);
    let y_mid = 0.5 * (y_lo + y_hi);
    let y_extr = if y_b < y_mid { y_lo } else { y_hi };
    let y_hp = (y_b + (y_b - y_ring)).clamp(y_lo, y_hi);
    let y_sharp = 0.5 * y_hp + 0.5 * y_extr;
    let raw_delta = cas_strength * (y_sharp - y_b);
    let d_min = (lo[0] - base_rgb[0]).max(lo[1] - base_rgb[1]).max(lo[2] - base_rgb[2]).min(0.0);
    let d_max = (hi[0] - base_rgb[0]).min(hi[1] - base_rgb[1]).min(hi[2] - base_rgb[2]).max(0.0);
    let delta = raw_delta.clamp(d_min, d_max);
    clamp3([base_rgb[0] + delta, base_rgb[1] + delta, base_rgb[2] + delta], lo, hi)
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
                let tx = u.origin[0] as f64 + (jx as f64 + 0.5) * dx - 0.5;
                let ty = u.origin[1] as f64 + (jy as f64 + 0.5) * dy - 0.5;
                let ix = tx.floor() as i32;
                let iy = ty.floor() as i32;
                let fx = tx - ix as f64;
                let fy = ty - iy as f64;
                if (u.flags & (FLAG_CRISP_TEXT | FLAG_FILTER_STANDARD_CUBIC)) == 0 {
                    // 레거시 Sharp-Bilinear 양축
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
                    upscale_v3_4x4(
                        src,
                        tex_w as i32,
                        max_x,
                        max_y,
                        ix,
                        iy,
                        fx,
                        fy,
                        dx,
                        dy,
                        swizzle,
                        (u.flags & FLAG_CRISP_TEXT) != 0,
                        u.cas_strength as f64,
                    )
                }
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

    #[test]
    fn shader_v3_백위상_1px획_잉크량_보존과_정수배율_피크_오버슈트0_색차0을_만족한다() {
        // 흰 바탕(255) 위 검은 1px 세로획(0) + 45도 사선
        let (w, h) = (96u32, 96u32);
        let mut src = vec![255u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let idx = ((y * w + x) * 4) as usize;
                let mut v = 255u8;
                if x == 32 && (8..48).contains(&y) {
                    v = 0;
                }
                if x == y && (52..88).contains(&x) {
                    v = 0;
                }
                src[idx] = v;
                src[idx + 1] = v;
                src[idx + 2] = v;
                src[idx + 3] = 255;
            }
        }

        // 1) 분수 배율 100-위상: 1px 흑획의 잉크 합(÷배율)이 위상과 무관하게 일정해야 한다(확대·이동 중 획 떨림 0).
        //    옛 v3(전이 폭 52% 축소 + smoothstep + RCAS)는 1.25×·1.5×·2.5×에서 변동계수 15~26%로 이 시험에 걸린다.
        let crisp_row = |ox: f64, scale: f64| {
            let u = compute_zoom_shader_uniforms(
                ViewportF { ox, oy: 12.0, scale },
                (w, h),
                (w, h),
                (w, h),
                (w, h),
                FilterMode::CrispV3,
                0.0,
                false,
                false,
            );
            let out = cpu_reference_render_rgba8(&src, w, h, &u);
            let jy = (((24.5 - 12.0) * scale).floor() as usize).min((h - 1) as usize);
            let mut row = Vec::new();
            for jx in 0..w as usize {
                let sx0 = u.origin[0] as f64 + jx as f64 * u.step[0] as f64;
                let sx1 = sx0 + u.step[0] as f64;
                if sx1 < 0.0 || sx0 > w as f64 {
                    continue;
                }
                let i = (jy * w as usize + jx) * 4;
                assert_eq!(out[i], out[i + 1]);
                assert_eq!(out[i + 1], out[i + 2]);
                row.push(out[i]);
            }
            row
        };
        for scale in [1.2, 1.25, 1.5, 1.75, 1.8, 2.5, 3.3] {
            let inks: Vec<f64> = (0..100)
                .map(|phase| {
                    let row = crisp_row(20.0 + (phase as f64) * 0.01, scale);
                    row.iter().map(|&v| (255 - v) as f64 / 255.0).sum::<f64>() / scale
                })
                .collect();
            let mean = inks.iter().sum::<f64>() / inks.len() as f64;
            let sd = (inks.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / inks.len() as f64).sqrt();
            assert!((mean - 1.0).abs() <= 0.02, "scale={scale} 1px 획 평균 잉크 {mean:.4} (기대 1.0)");
            assert!(sd / mean <= 0.01, "scale={scale} 위상별 획 잉크 변동계수 {:.2}% > 1%", 100.0 * sd / mean);
        }
        // 정수 배율에서는 모든 위상에서 획 가운데가 완전한 검정(선명함 유지)
        for scale in [2.0, 4.0] {
            for phase in 0..100 {
                let row = crisp_row(20.0 + (phase as f64) * 0.01, scale);
                let darkest = row.iter().copied().min().unwrap_or(255);
                assert_eq!(darkest, 0, "scale={scale} phase={phase} 정수 배율 획 피크 {darkest}");
            }
        }

        // 2) StandardCubic(표준) 모드도 오버슈트 0·무채색 유지 및 1× 패스스루 불변
        let u_pass = compute_zoom_shader_uniforms(
            ViewportF { ox: 0.0, oy: 0.0, scale: 1.0 },
            (w, h),
            (w, h),
            (w, h),
            (w, h),
            FilterMode::CrispV3,
            0.0,
            false,
            false,
        );
        assert_ne!(u_pass.flags & FLAG_PASSTHROUGH, 0);
        assert_eq!(cpu_reference_render_rgba8(&src, w, h, &u_pass), src);

        let u_std = compute_zoom_shader_uniforms(
            ViewportF { ox: 20.37, oy: 12.0, scale: 1.8 },
            (w, h),
            (w, h),
            (w, h),
            (w, h),
            FilterMode::StandardCubic,
            0.0,
            false,
            false,
        );
        let out_std = cpu_reference_render_rgba8(&src, w, h, &u_std);
        for jy in 0..h as usize {
            let sy0 = u_std.origin[1] as f64 + jy as f64 * u_std.step[1] as f64;
            let sy1 = sy0 + u_std.step[1] as f64;
            if sy1 < 0.0 || sy0 > h as f64 {
                continue;
            }
            for jx in 0..w as usize {
                let sx0 = u_std.origin[0] as f64 + jx as f64 * u_std.step[0] as f64;
                let sx1 = sx0 + u_std.step[0] as f64;
                if sx1 < 0.0 || sx0 > w as f64 {
                    continue;
                }
                let i = (jy * w as usize + jx) * 4;
                assert_eq!(out_std[i], out_std[i + 1]);
                assert_eq!(out_std[i + 1], out_std[i + 2]);
            }
        }

        // 3) 유채색 RGB/BGR ClearType 스트립에서 Luma-Only 보정 후 채널 차(|R-G|, |G-B|) 1 LSB 이내 유지
        let chart = synthetic_chart(64, 64);
        let u_ct_off = compute_zoom_shader_uniforms(
            ViewportF { ox: 6.25, oy: 36.25, scale: 2.0 },
            (64, 64),
            (64, 64),
            (64, 64),
            (64, 64),
            FilterMode::CrispV3,
            0.0,
            false,
            false,
        );
        let u_ct_on = compute_zoom_shader_uniforms(
            ViewportF { ox: 6.25, oy: 36.25, scale: 2.0 },
            (64, 64),
            (64, 64),
            (64, 64),
            (64, 64),
            FilterMode::CrispV3,
            // 기본값은 0이지만, 비교 실험용 Luma RCAS 경로도 색차를 늘리지 않는지 계속 지킨다(옛 기본 강도 0.26).
            0.26,
            false,
            false,
        );
        let off_px = cpu_reference_render_rgba8(&chart, 64, 64, &u_ct_off);
        let on_px = cpu_reference_render_rgba8(&chart, 64, 64, &u_ct_on);
        for (a, b) in off_px.chunks_exact(4).zip(on_px.chunks_exact(4)) {
            let rg_a = a[0] as i32 - a[1] as i32;
            let rg_b = b[0] as i32 - b[1] as i32;
            let gb_a = a[1] as i32 - a[2] as i32;
            let gb_b = b[1] as i32 - b[2] as i32;
            assert!((rg_a - rg_b).abs() <= 1, "ClearType RG 채널차 변동: {rg_a} -> {rg_b}");
            assert!((gb_a - gb_b).abs() <= 1, "ClearType GB 채널차 변동: {gb_a} -> {gb_b}");
        }
    }
}
