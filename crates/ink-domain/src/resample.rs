//! 고화질 BGRA 이미지 다운샘플러 — 프리멀티플라이드 알파 분리형 Lanczos3 + 극단 축소(<0.25×) 2× 박스 프리필터.

/// 목표 배율이 `0.25×` 미만이면 2×2 박스 필터로 먼저 계단 축소한 뒤 분리형 Lanczos3(a=3.0)를 적용한다.
/// 반투명(`has_alpha = true`) 이미지에서는 프리멀티플라이드 알파 공간에서 보간해 투명 경계 검은 띠(halo)를 막는다.
pub fn downsample_bgra_lanczos3(
    src_w: u32,
    src_h: u32,
    bgra: &[u8],
    dst_w: u32,
    dst_h: u32,
    has_alpha: bool,
) -> Option<Vec<u8>> {
    if src_w == 0 || src_h == 0 || dst_w == 0 || dst_h == 0 {
        return None;
    }
    let expected = (src_w as usize).checked_mul(src_h as usize)?.checked_mul(4)?;
    if bgra.len() != expected {
        return None;
    }
    if src_w == dst_w && src_h == dst_h {
        return Some(bgra.to_vec());
    }

    // 1단계: 목표 크기의 2배 이상일 때는 2×2 박스 프리데시메이션으로 모아레 방지 및 연산량 절감
    let mut cur_w = src_w;
    let mut cur_h = src_h;
    let mut cur_owned: Option<Vec<u8>> = None;

    while cur_w >= dst_w.saturating_mul(4) && cur_h >= dst_h.saturating_mul(4) && cur_w >= 4 && cur_h >= 4 {
        let next_w = (cur_w / 2).max(dst_w);
        let next_h = (cur_h / 2).max(dst_h);
        let src_slice = cur_owned.as_deref().unwrap_or(bgra);
        cur_owned = Some(box_half(src_slice, cur_w, cur_h, next_w, next_h, has_alpha));
        cur_w = next_w;
        cur_h = next_h;
    }

    let work_src = cur_owned.as_deref().unwrap_or(bgra);
    if cur_w == dst_w && cur_h == dst_h {
        return Some(work_src.to_vec());
    }

    // 2단계: on-the-fly 프리멀티플라이 분리형 Lanczos3(가로 → 세로, `!has_alpha` 시 3채널)
    let out_pixels = (dst_w as usize).checked_mul(dst_h as usize)?;
    let horizontal_pixels = (dst_w as usize).checked_mul(cur_h as usize)?;
    let channels = if has_alpha { 4 } else { 3 };
    // 두 f32 버퍼와 출력 BGRA를 할당하기 전에 가장 큰 바이트 크기를 검증한다.
    std::alloc::Layout::array::<f32>(out_pixels.max(horizontal_pixels).checked_mul(channels)?)
        .ok()?;
    let mut out = vec![0u8; out_pixels * 4];
    if has_alpha {
        let horiz = resample_axis_x_rgba(work_src, cur_w, cur_h, dst_w);
        let final_f = resample_axis_y(&horiz, dst_w, cur_h, dst_h, 4);
        for i in 0..out_pixels {
            let s = i * 4;
            let a_f = final_f[s + 3].clamp(0.0, 255.0);
            let a_u8 = a_f.round() as u8;
            if a_u8 == 0 {
                continue;
            }
            let alpha = a_f / 255.0;
            out[s] = (final_f[s] / alpha).clamp(0.0, 255.0).round() as u8;
            out[s + 1] = (final_f[s + 1] / alpha).clamp(0.0, 255.0).round() as u8;
            out[s + 2] = (final_f[s + 2] / alpha).clamp(0.0, 255.0).round() as u8;
            out[s + 3] = a_u8;
        }
    } else {
        let horiz = resample_axis_x_rgb(work_src, cur_w, cur_h, dst_w);
        let final_f = resample_axis_y(&horiz, dst_w, cur_h, dst_h, 3);
        for i in 0..out_pixels {
            let s = i * 3;
            let d = i * 4;
            out[d] = final_f[s].clamp(0.0, 255.0).round() as u8;
            out[d + 1] = final_f[s + 1].clamp(0.0, 255.0).round() as u8;
            out[d + 2] = final_f[s + 2].clamp(0.0, 255.0).round() as u8;
            out[d + 3] = 255;
        }
    }

    Some(out)
}

fn box_half(src: &[u8], sw: u32, sh: u32, dw: u32, dh: u32, has_alpha: bool) -> Vec<u8> {
    let mut out = vec![0u8; (dw as usize) * (dh as usize) * 4];
    for y in 0..dh {
        let sy = (y * 2).min(sh - 2) as usize;
        for x in 0..dw {
            let sx = (x * 2).min(sw - 2) as usize;
            let idx = |px: usize, py: usize| (py * (sw as usize) + px) * 4;
            let i00 = idx(sx, sy);
            let i10 = idx(sx + 1, sy);
            let i01 = idx(sx, sy + 1);
            let i11 = idx(sx + 1, sy + 1);
            let d = (y as usize * dw as usize + x as usize) * 4;
            if has_alpha {
                let a0 = u32::from(src[i00 + 3]);
                let a1 = u32::from(src[i10 + 3]);
                let a2 = u32::from(src[i01 + 3]);
                let a3 = u32::from(src[i11 + 3]);
                let sum_a = a0 + a1 + a2 + a3;
                if sum_a == 0 {
                    continue;
                }
                for c in 0..3 {
                    let premul_sum = u32::from(src[i00 + c]) * a0
                        + u32::from(src[i10 + c]) * a1
                        + u32::from(src[i01 + c]) * a2
                        + u32::from(src[i11 + c]) * a3;
                    out[d + c] = ((premul_sum + sum_a / 2) / sum_a).min(255) as u8;
                }
                out[d + 3] = ((sum_a + 2) / 4).min(255) as u8;
            } else {
                for c in 0..3 {
                    let sum = u32::from(src[i00 + c]) + u32::from(src[i10 + c]) + u32::from(src[i01 + c]) + u32::from(src[i11 + c]);
                    out[d + c] = ((sum + 2) / 4) as u8;
                }
                out[d + 3] = 255;
            }
        }
    }
    out
}

#[inline]
fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-8 {
        return 1.0;
    }
    let px = std::f64::consts::PI * x;
    px.sin() / px
}

#[inline]
fn lanczos3(x: f64) -> f64 {
    let ax = x.abs();
    if ax >= 3.0 {
        return 0.0;
    }
    sinc(ax) * sinc(ax / 3.0)
}

struct AxisTaps {
    offsets: Vec<(usize, usize)>,
    weights: Vec<f32>,
}

fn build_axis_taps(src_len: u32, dst_len: u32) -> AxisTaps {
    let scale = src_len as f64 / dst_len as f64;
    let support_scale = scale.max(1.0);
    let radius = 3.0 * support_scale;
    let mut offsets = Vec::with_capacity(dst_len as usize);
    let mut weights = Vec::new();
    let max_idx = (src_len - 1) as isize;

    for i in 0..dst_len {
        let center = (i as f64 + 0.5) * scale - 0.5;
        let left = (center - radius).floor() as isize;
        let right = (center + radius).ceil() as isize;
        let clamped_left = left.max(0);
        let clamped_right = right.min(max_idx);
        let start = weights.len();
        let mut sum = 0.0f64;
        for s in clamped_left..=clamped_right {
            let w = lanczos3((s as f64 - center) / support_scale);
            weights.push(w as f32);
            sum += w;
        }
        let len = weights.len() - start;
        if sum.abs() > 1e-12 {
            let inv = (1.0 / sum) as f32;
            for w in &mut weights[start..start + len] {
                *w *= inv;
            }
        }
        offsets.push((clamped_left as usize, len));
    }

    AxisTaps { offsets, weights }
}

fn resample_axis_x_rgba(src: &[u8], src_w: u32, h: u32, dst_w: u32) -> Vec<f32> {
    let taps = build_axis_taps(src_w, dst_w);
    let mut dst = vec![0.0f32; (dst_w as usize) * (h as usize) * 4];
    for y in 0..h as usize {
        let src_row = y * (src_w as usize) * 4;
        let dst_row = y * (dst_w as usize) * 4;
        let mut w_cursor = 0usize;
        for dx in 0..dst_w as usize {
            let (first_sx, len) = taps.offsets[dx];
            let (mut b, mut g, mut r, mut a) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for k in 0..len {
                let w = taps.weights[w_cursor + k];
                let p = src_row + (first_sx + k) * 4;
                let alpha = f32::from(src[p + 3]);
                let aw = (alpha / 255.0) * w;
                b += f32::from(src[p]) * aw;
                g += f32::from(src[p + 1]) * aw;
                r += f32::from(src[p + 2]) * aw;
                a += alpha * w;
            }
            w_cursor += len;
            let d = dst_row + dx * 4;
            dst[d] = b;
            dst[d + 1] = g;
            dst[d + 2] = r;
            dst[d + 3] = a;
        }
    }
    dst
}

fn resample_axis_x_rgb(src: &[u8], src_w: u32, h: u32, dst_w: u32) -> Vec<f32> {
    let taps = build_axis_taps(src_w, dst_w);
    let mut dst = vec![0.0f32; (dst_w as usize) * (h as usize) * 3];
    for y in 0..h as usize {
        let src_row = y * (src_w as usize) * 4;
        let dst_row = y * (dst_w as usize) * 3;
        let mut w_cursor = 0usize;
        for dx in 0..dst_w as usize {
            let (first_sx, len) = taps.offsets[dx];
            let (mut b, mut g, mut r) = (0.0f32, 0.0f32, 0.0f32);
            for k in 0..len {
                let w = taps.weights[w_cursor + k];
                let p = src_row + (first_sx + k) * 4;
                b += f32::from(src[p]) * w;
                g += f32::from(src[p + 1]) * w;
                r += f32::from(src[p + 2]) * w;
            }
            w_cursor += len;
            let d = dst_row + dx * 3;
            dst[d] = b;
            dst[d + 1] = g;
            dst[d + 2] = r;
        }
    }
    dst
}

fn resample_axis_y(src: &[f32], w: u32, src_h: u32, dst_h: u32, channels: usize) -> Vec<f32> {
    let taps = build_axis_taps(src_h, dst_h);
    let mut dst = vec![0.0f32; (w as usize) * (dst_h as usize) * channels];
    let stride = (w as usize) * channels;
    let mut w_cursor = 0usize;
    for dy in 0..dst_h as usize {
        let (first_sy, len) = taps.offsets[dy];
        let dst_row = dy * stride;
        let dst_slice = &mut dst[dst_row..dst_row + stride];
        for k in 0..len {
            let weight = taps.weights[w_cursor + k];
            let src_row = (first_sy + k) * stride;
            let src_slice = &src[src_row..src_row + stride];
            for (d, s) in dst_slice.iter_mut().zip(src_slice.iter()) {
                *d += *s * weight;
            }
        }
        w_cursor += len;
    }
    dst
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 단색_및_2단계_축소_정확도() {
        let mut src = Vec::with_capacity(64 * 64 * 4);
        for _ in 0..64 * 64 {
            src.extend_from_slice(&[20, 120, 220, 255]);
        }
        let out = downsample_bgra_lanczos3(64, 64, &src, 8, 8, false).unwrap();
        assert_eq!(out.len(), 8 * 8 * 4);
        for px in out.chunks_exact(4) {
            assert_eq!(px, [20, 120, 220, 255]);
        }
    }

    #[test]
    fn 반투명_경계_프리멀티플라이드_알파로_검은띠_없음() {
        // 좌측 절반 = 완전 투명(검정 RGB 0,0,0,0), 우측 절반 = 불투명 순백(255,255,255,255)
        let w = 20u32;
        let h = 20u32;
        let mut src = Vec::with_capacity((w * h * 4) as usize);
        for _y in 0..h {
            for x in 0..w {
                if x < 10 {
                    src.extend_from_slice(&[0, 0, 0, 0]);
                } else {
                    src.extend_from_slice(&[255, 255, 255, 255]);
                }
            }
        }
        let out = downsample_bgra_lanczos3(w, h, &src, 10, 10, true).unwrap();
        for px in out.chunks_exact(4) {
            // 투명 경계 보간 픽셀은 알파가 부분값이어도 RGB가 0에 가까워지는 검은 띠가 생기지 않고 흰색(~255)을 유지한다
            if px[3] > 20 {
                assert!(px[0] >= 230 && px[1] >= 230 && px[2] >= 230, "unexpected dark halo: {px:?}");
            }
        }
    }

    #[test]
    fn 축소_출력_크기가_넘치면_none을_반환한다() {
        let src = [20, 120, 220, 255];
        assert!(downsample_bgra_lanczos3(1, 1, &src, 1 << 31, 1 << 31, true).is_none());
        assert!(downsample_bgra_lanczos3(1, 1, &src, 1 << 30, 1 << 30, false).is_none());
    }

    #[test]
    fn 잘못된_버퍼_입력은_none을_반환한다() {
        assert!(downsample_bgra_lanczos3(0, 10, &[], 5, 5, false).is_none());
        assert!(downsample_bgra_lanczos3(4, 4, &[0u8; 12], 2, 2, false).is_none());
    }
}
