#![cfg(target_os = "macos")]

use ink_domain::zoom::ViewportF;
use ink_domain::zoom_filter::{compute_zoom_shader_uniforms, cpu_reference_render_rgba8, FilterMode};
use ink_platform_macos::metal_magnifier::MetalRenderer;

fn chart_bgra(w: u32, h: u32) -> Vec<u8> {
    let mut buf = vec![255u8; (w as usize) * (h as usize) * 4];
    for y in 0..h {
        for x in 0..w {
            let i = (y as usize * w as usize + x as usize) * 4;
            let mut rgb = [210u8, 210, 210];
            if (x + y) % 2 == 0 && x < 16 && y < 16 {
                rgb = [20, 20, 20];
            }
            if x == 20 && (4..28).contains(&y) {
                rgb = [10, 10, 10];
            }
            if x == 0 && y == 0 {
                rgb = [255, 0, 0];
            } else if x == w - 1 && y == h - 1 {
                rgb = [0, 255, 255];
            }
            // BGRA
            buf[i] = rgb[2];
            buf[i + 1] = rgb[1];
            buf[i + 2] = rgb[0];
            buf[i + 3] = 255;
        }
    }
    buf
}

#[test]
fn 실제_apple_metal_gpu_셰이더_v2는_1배율_0lsb와_고배율_다운스케일_1lsb이내를_만족한다() {
    let mut r = match MetalRenderer::new() {
        Ok(r) => r,
        Err(e) if std::env::var("CI").is_ok() && e.contains("MTLCreateSystemDefaultDevice") => {
            eprintln!("skipping Metal GPU test in headless CI: {e}");
            return;
        }
        Err(e) => panic!("Apple Metal device unavailable: {e}"),
    };
    r.configure(64.0, 64.0, 2.0, 128, 128);
    assert_eq!(r.drawable_size(), (128, 128));

    let (w, h) = (64, 64);
    let src = chart_bgra(w, h);

    // 1.0× 무손실 0-LSB
    let vp1 = ViewportF { ox: 0.0, oy: 0.0, scale: 1.0 };
    let gpu1 = r.render_offscreen_for_test(&src, w, h, w, h, vp1).unwrap();
    let u1 = compute_zoom_shader_uniforms(vp1, (w, h), (w, h), (w, h), (w, h), FilterMode::SharpBilinear, 0.0, true, false);
    let cpu1 = cpu_reference_render_rgba8(&src, w, h, &u1);
    assert_eq!(gpu1, cpu1, "Metal 1.0× 출력은 CPU 참조와 0 LSB 일치해야 함");

    // 4.0× Sharp-Bilinear + 1.2× + 4/3 다운스케일: GPU vs CPU 참조 최대 오차 <= 1 LSB
    for (vp, out_sz) in [
        (ViewportF { ox: 12.25, oy: 5.5, scale: 1.2 }, (w, h)),
        (ViewportF { ox: 16.0, oy: 6.0, scale: 4.0 }, (w, h)),
        (ViewportF { ox: 0.0, oy: 0.0, scale: 1.0 }, (48, 48)),
    ] {
        let gpu = r.render_offscreen_for_test(&src, w, h, out_sz.0, out_sz.1, vp).unwrap();
        let u = compute_zoom_shader_uniforms(vp, (w, h), (w, h), out_sz, (w, h), FilterMode::SharpBilinear, 0.0, true, false);
        let cpu = cpu_reference_render_rgba8(&src, w, h, &u);
        let max_diff = gpu.iter().zip(cpu.iter()).map(|(&a, &b)| a.abs_diff(b)).max().unwrap_or(0);
        assert!(max_diff <= 1, "Metal GPU vs CPU max_diff={max_diff} (vp={vp:?}, out={out_sz:?})");
    }

    // Shader v3 CrispV3 / StandardCubic GPU vs CPU 참조 최대 오차 <= 1 LSB
    // (기본 RCAS 강도 0 + 비교 실험용 RCAS 0.26 경로까지 GPU·CPU 일치 확인)
    for (vp, crisp, gain) in [
        (ViewportF { ox: 12.25, oy: 5.5, scale: 1.2 }, true, 0.0f32),
        (ViewportF { ox: 16.3, oy: 6.7, scale: 4.0 }, true, 0.0),
        (ViewportF { ox: 12.25, oy: 5.5, scale: 1.8 }, false, 0.0),
        (ViewportF { ox: 16.3, oy: 6.7, scale: 4.0 }, true, 0.26),
    ] {
        let mode = FilterMode::from_crisp_setting(crisp);
        let gpu = r.render_offscreen_for_test_with_mode(&src, w, h, w, h, vp, mode, gain).unwrap();
        let u = compute_zoom_shader_uniforms(vp, (w, h), (w, h), (w, h), (w, h), mode, gain, true, false);
        let cpu = cpu_reference_render_rgba8(&src, w, h, &u);
        let max_diff = gpu.iter().zip(cpu.iter()).map(|(&a, &b)| a.abs_diff(b)).max().unwrap_or(0);
        assert!(max_diff <= 1, "Metal Shader v3 GPU vs CPU max_diff={max_diff} (vp={vp:?}, crisp={crisp})");
    }
}
