//! Windows 실시간 확대(`Alt+2`) 3단 백엔드 선택, 커서 표시, HDR 톤매핑, Zero-Ghost-Ink 타임스탬프 순수 정책.
//!
//! `#[cfg(windows)]` 밖에서도 컴파일·테스트할 수 있도록 Win32/DXGI 타입 없이 순수 로직만 둔다.

use ink_domain::zoom::{FollowMode, ViewportF};
use ink_domain::zoom_filter::{compute_v3_luma_gain, compute_zoom_shader_uniforms, FilterMode, ZoomShaderUniforms};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WinZoomBackend {
    None,
    Wgc,
    Dxgi,
    Win,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrimaryGpuChoice {
    Wgc,
    Dxgi,
    Win,
}

/// 3단 백엔드 라우팅: 공유 호환 → `WinMagnifier`, 일반 → `WGC(borderless)` → `DXGI Duplication` → `WinMagnifier`.
pub fn select_win_backend(
    share_compat: bool,
    borderless_allowed: bool,
    wgc_supported: bool,
    dxgi_available: bool,
) -> PrimaryGpuChoice {
    if share_compat {
        return PrimaryGpuChoice::Win;
    }
    if borderless_allowed && wgc_supported {
        return PrimaryGpuChoice::Wgc;
    }
    if dxgi_available {
        return PrimaryGpuChoice::Dxgi;
    }
    PrimaryGpuChoice::Win
}

/// `Wgc`·`Dxgi`·`Win` 모두 `Smooth`/`Instant` 비고정 추적 중에는 시스템 커서를 숨기고 HUD가 1× 벡터 커서를 그린다.
pub fn needs_hud_pointer_for(active: WinZoomBackend, locked: bool, follow: FollowMode) -> bool {
    active != WinZoomBackend::None && !locked && follow != FollowMode::Pointer
}

/// `ink-zoom-hud`를 `WDA_NONE`(공유 허용)으로 열어도 무한 거울·이중 HUD가 없는지 판정한다.
/// 오직 `(share_compat=true, active=Win, filter_applied=true)` 단일 케이스에서만 `true`.
pub const fn hud_capturable_for(share_compat: bool, active: WinZoomBackend, filter_applied: bool) -> bool {
    share_compat && matches!(active, WinZoomBackend::Win) && filter_applied
}

/// DXGI `AcquireNextFrame`의 `LastPresentTime`(QPC 단위)이 재개 기준 시각(`min_qpc`) 이후 새 프레임인지 판정한다.
pub fn dxgi_frame_is_fresh(last_present_time: i64, min_qpc: i64) -> bool {
    last_present_time > 0 && last_present_time >= min_qpc
}

/// QPC 카운터 값을 WGC `SystemRelativeTime`과 같은 100ns 단위로 변환한다.
pub fn qpc_to_100ns(qpc: i64, qpf: i64) -> i64 {
    ((qpc as i128).saturating_mul(10_000_000) / (qpf.max(1) as i128)) as i64
}

/// WGC `FinishResume` 시점의 하한 타임스탬프(100ns)를 직전 프레임 기준 오프셋으로 계산한다.
pub fn compute_wgc_resume_floor(last_frame: Option<(i64, i64)>, now_qpc_100ns: i64) -> i64 {
    match last_frame {
        Some((last_ts, last_qpc)) => last_ts.saturating_add((now_qpc_100ns - last_qpc).max(0)),
        None => 0,
    }
}

/// WGC `SystemRelativeTime`(100ns)이 재개 하한 이후인지 판정한다.
pub fn wgc_frame_is_fresh(frame_ts_100ns: i64, min_ts_100ns: i64) -> bool {
    frame_ts_100ns >= min_ts_100ns
}

/// SwapChain 대기 실패·일시 Present 실패 시 미처리 렌더 상태를 잃지 않도록 `pending_present`를 갱신한다.
pub fn update_pending_present(pending: bool, new_tex: bool, vp_changed: bool, present_succeeded: bool) -> bool {
    if present_succeeded {
        false
    } else {
        pending || new_tex || vp_changed
    }
}

/// `DXGI_OUTPUT_DESC1.ColorSpace` 원시 값이 HDR/scRGB(G10_P709=1, G2084_P2020=12/14)인지 판정한다.
pub fn is_hdr_color_space(color_space_raw: i32) -> bool {
    matches!(color_space_raw, 1 | 12 | 14)
}

/// Windows HLSL Shader v2 호환 80바이트 상수 버퍼(`ZoomShaderUniforms`)를 생성한다.
pub fn build_win_shader_uniforms(
    vp: ViewportF,
    cap_size: (u32, u32),
    tex_size: (u32, u32),
    out_size: (u32, u32),
    monitor_size: (u32, u32),
    hdr_tonemap: bool,
) -> ZoomShaderUniforms {
    compute_zoom_shader_uniforms(
        vp,
        cap_size,
        tex_size,
        out_size,
        monitor_size,
        FilterMode::SharpBilinear,
        0.0,
        false,
        hdr_tonemap,
    )
}

/// Windows HLSL Shader v3(`zoom.crispText` 반영)용 80바이트 상수 버퍼를 생성한다.
pub fn build_win_shader_uniforms_v3(
    vp: ViewportF,
    tex_size: (u32, u32),
    valid_size: (u32, u32),
    out_size: (u32, u32),
    monitor_size: (u32, u32),
    hdr_tonemap: bool,
    crisp_text: bool,
) -> ZoomShaderUniforms {
    compute_zoom_shader_uniforms(
        vp,
        tex_size,
        valid_size,
        out_size,
        monitor_size,
        FilterMode::from_crisp_setting(crisp_text),
        compute_v3_luma_gain(vp.scale, crisp_text),
        false,
        hdr_tonemap,
    )
}

/// IEEE 754 binary16(`RGBA16F` 판서 리드백용) -> `f32`.
pub fn f16_to_f32(bits: u16) -> f32 {
    let sign = u32::from(bits & 0x8000) << 16;
    let exp = u32::from((bits >> 10) & 0x1F);
    let frac = u32::from(bits & 0x03FF);
    let f32_bits = if exp == 0 {
        if frac == 0 {
            sign
        } else {
            let mut m = frac;
            let mut e = 127 - 14;
            while (m & 0x0400) == 0 {
                m <<= 1;
                e -= 1;
            }
            m &= 0x03FF;
            sign | ((e as u32) << 23) | (m << 13)
        }
    } else if exp == 31 {
        sign | 0x7F80_0000 | (frac << 13)
    } else {
        sign | ((exp + (127 - 15)) << 23) | (frac << 13)
    };
    f32::from_bits(f32_bits)
}

fn linear_to_srgb_unit(x: f32) -> f32 {
    let c = x.clamp(0.0, 1.0);
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// C1-연속 0.85 shoulder 톤매핑(HLSL `hdr_scrgb_to_srgb`와 동일 수식)으로 scRGB(Linear) -> sRGB u8 `[r, g, b]` 변환.
pub fn hdr_scrgb_to_srgb_u8(r: f32, g: f32, b: f32) -> [u8; 3] {
    let mut rgb = [
        if r.is_finite() { r.max(0.0) } else { 0.0 },
        if g.is_finite() { g.max(0.0) } else { 0.0 },
        if b.is_finite() { b.max(0.0) } else { 0.0 },
    ];
    let peak = rgb[0].max(rgb[1]).max(rgb[2]);
    if peak > 0.85 {
        let t = (peak - 0.85) / 0.15;
        let mapped = 0.85 + 0.15 * t / (1.0 + t);
        let scale = mapped / peak;
        for ch in &mut rgb {
            *ch *= scale;
        }
    }
    [
        (linear_to_srgb_unit(rgb[0]) * 255.0).round().clamp(0.0, 255.0) as u8,
        (linear_to_srgb_unit(rgb[1]) * 255.0).round().clamp(0.0, 255.0) as u8,
        (linear_to_srgb_unit(rgb[2]) * 255.0).round().clamp(0.0, 255.0) as u8,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use ink_domain::zoom_filter::{FLAG_HDR_TONEMAP, FLAG_PASSTHROUGH};

    #[test]
    fn windows_3단_백엔드_라우팅_정책을_지킨다() {
        assert_eq!(select_win_backend(true, true, true, true), PrimaryGpuChoice::Win);
        assert_eq!(select_win_backend(false, true, true, true), PrimaryGpuChoice::Wgc);
        assert_eq!(select_win_backend(false, false, true, true), PrimaryGpuChoice::Dxgi);
        assert_eq!(select_win_backend(false, true, false, true), PrimaryGpuChoice::Dxgi);
        assert_eq!(select_win_backend(false, false, false, false), PrimaryGpuChoice::Win);
    }

    #[test]
    fn smooth_instant에서도_gpu_백엔드_포인터_표시_정책이_일관된다() {
        for backend in [WinZoomBackend::Wgc, WinZoomBackend::Dxgi, WinZoomBackend::Win] {
            assert!(!needs_hud_pointer_for(backend, false, FollowMode::Pointer));
            assert!(needs_hud_pointer_for(backend, false, FollowMode::Smooth));
            assert!(needs_hud_pointer_for(backend, false, FollowMode::Instant));
            assert!(!needs_hud_pointer_for(backend, true, FollowMode::Smooth));
        }
        assert!(!needs_hud_pointer_for(WinZoomBackend::None, false, FollowMode::Smooth));
    }

    #[test]
    fn zero_ghost_ink_타임스탬프와_pending_present_상태가_유지된다() {
        assert!(!dxgi_frame_is_fresh(0, 100));
        assert!(!dxgi_frame_is_fresh(99, 100));
        assert!(dxgi_frame_is_fresh(100, 100));

        assert_eq!(qpc_to_100ns(10_000_000, 10_000_000), 10_000_000);
        let floor = compute_wgc_resume_floor(Some((5_000_000, 1_000_000)), 1_500_000);
        assert_eq!(floor, 5_500_000);
        assert!(!wgc_frame_is_fresh(5_400_000, floor));
        assert!(wgc_frame_is_fresh(5_500_000, floor));

        // Wait timeout(present_succeeded=false) 시 pending_present가 보존되고 성공 시 해제된다
        let p = update_pending_present(false, true, false, false);
        assert!(p);
        let p = update_pending_present(p, false, false, false);
        assert!(p);
        assert!(!update_pending_present(p, false, false, true));
    }

    #[test]
    fn windows_80바이트_uniforms는_패스스루_및_hdr_플래그를_정확히_설정한다() {
        assert_eq!(std::mem::size_of::<ZoomShaderUniforms>(), 80);
        let u1 = build_win_shader_uniforms(ViewportF { ox: 0.0, oy: 0.0, scale: 1.0 }, (3840, 2160), (3840, 2160), (3840, 2160), (3840, 2160), false);
        assert_ne!(u1.flags & FLAG_PASSTHROUGH, 0);
        assert_eq!(u1.flags & FLAG_HDR_TONEMAP, 0);
        assert_eq!(u1.cas_strength, 0.0);

        let u_crop = build_win_shader_uniforms(ViewportF { ox: 0.0, oy: 0.0, scale: 1.0 }, (3840, 2160), (3840, 2160), (3839, 2160), (3840, 2160), true);
        assert_eq!(u_crop.flags & FLAG_PASSTHROUGH, 0);
        assert_ne!(u_crop.flags & FLAG_HDR_TONEMAP, 0);
    }

    #[test]
    fn hdr_c1_shoulder_톤매핑이_단조증가하고_clipping을_피한다() {
        assert!(is_hdr_color_space(1));
        assert!(is_hdr_color_space(12));
        assert!(!is_hdr_color_space(0));
        assert!((f16_to_f32(0x3C00) - 1.0).abs() < 1e-6);
        assert!((f16_to_f32(0x4000) - 2.0).abs() < 1e-6);

        let low = hdr_scrgb_to_srgb_u8(0.5, 0.5, 0.5);
        let mid = hdr_scrgb_to_srgb_u8(1.0, 1.0, 1.0);
        let hi = hdr_scrgb_to_srgb_u8(4.0, 4.0, 4.0);
        assert!(low[0] < mid[0] && mid[0] < hi[0] && hi[0] < 255);
    }

    #[test]
    fn hud_공유_허용_정책은_win백엔드_호환모드_필터성공일때만_true다() {
        for compat in [false, true] {
            for active in [WinZoomBackend::None, WinZoomBackend::Wgc, WinZoomBackend::Dxgi, WinZoomBackend::Win] {
                for filter_applied in [false, true] {
                    let expected = compat && active == WinZoomBackend::Win && filter_applied;
                    assert_eq!(
                        hud_capturable_for(compat, active, filter_applied),
                        expected,
                        "compat={compat}, active={active:?}, filter={filter_applied}"
                    );
                }
            }
        }
    }
}
