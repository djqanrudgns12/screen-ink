//! 캡처 찰칵 소리 PCM WAV 합성(순수 도메인 — 외부 에셋 없음).

use std::sync::OnceLock;

const SAMPLE_RATE: u32 = 22_050;
const DURATION_MS: usize = 110;

/// 짧은 기계식 카메라 셔터("찰-칵") 16비트 모노 PCM WAV 바이트. 프로그램 수명 동안 한 번만 만든다.
pub fn shutter_wav() -> &'static [u8] {
    static WAV: OnceLock<Vec<u8>> = OnceLock::new();
    WAV.get_or_init(synthesize_shutter_wav).as_slice()
}

fn synthesize_shutter_wav() -> Vec<u8> {
    let n_samples = (SAMPLE_RATE as usize * DURATION_MS) / 1000;
    let mut raw = Vec::with_capacity(n_samples);
    let mut rng: u32 = 0x5EED_C41C;
    let sr = SAMPLE_RATE as f64;
    let mut max_abs = 0.0_f64;

    for i in 0..n_samples {
        let t_ms = (i as f64) * 1000.0 / sr;
        let t = (i as f64) / sr;
        rng ^= rng << 13;
        rng ^= rng >> 17;
        rng ^= rng << 5;
        let noise = ((rng >> 9) as f64 / ((1u32 << 23) as f64)) * 2.0 - 1.0;

        // 1단("찰"): 0~32ms — 경쾌한 고역 메커니컬 클릭
        let env1 = if t_ms < 32.0 {
            let att = (t_ms / 1.2).min(1.0);
            att * (-t_ms / 6.5).exp()
        } else {
            0.0
        };
        let click1 = 0.55 * noise + 0.30 * (2.0 * std::f64::consts::PI * 1850.0 * t).sin() + 0.15 * (2.0 * std::f64::consts::PI * 3400.0 * t).sin();

        // 2단("칵"): 45~100ms — 약간 묵직한 셔터 커튼 닫힘
        let env2 = if t_ms >= 45.0 {
            let dt = t_ms - 45.0;
            let att = (dt / 1.4).min(1.0);
            att * (-dt / 9.0).exp() * 0.90
        } else {
            0.0
        };
        let t2 = (t_ms - 45.0).max(0.0) / 1000.0;
        let click2 = 0.50 * noise + 0.32 * (2.0 * std::f64::consts::PI * 1150.0 * t2).sin() + 0.18 * (2.0 * std::f64::consts::PI * 2200.0 * t2).sin();

        let sample = env1 * click1 + env2 * click2;
        max_abs = max_abs.max(sample.abs());
        raw.push(sample);
    }

    let gain = if max_abs > 1e-6 { (i16::MAX as f64 * 0.58) / max_abs } else { 0.0 };
    let data_bytes = (n_samples * 2) as u32;
    let riff_size = 36 + data_bytes;

    let mut out = Vec::with_capacity(44 + data_bytes as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_size.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_bytes.to_le_bytes());
    for s in raw {
        let q = (s * gain).round().clamp(i16::MIN as f64, i16::MAX as f64) as i16;
        out.extend_from_slice(&q.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 셔터_wav_형식과_진폭이_올바르고_캐시된다() {
        let a = shutter_wav();
        let b = shutter_wav();
        assert!(std::ptr::eq(a.as_ptr(), b.as_ptr()));
        assert_eq!(&a[0..4], b"RIFF");
        assert_eq!(&a[8..12], b"WAVE");
        assert_eq!(&a[12..16], b"fmt ");
        assert_eq!(&a[36..40], b"data");
        let riff = u32::from_le_bytes(a[4..8].try_into().unwrap()) as usize;
        let data = u32::from_le_bytes(a[40..44].try_into().unwrap()) as usize;
        assert_eq!(riff + 8, a.len());
        assert_eq!(data + 44, a.len());
        assert!(data > 4000);

        let samples: Vec<i16> = a[44..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
        let peak = samples.iter().map(|s| s.unsigned_abs()).max().unwrap_or(0);
        let sum_sq: f64 = samples.iter().map(|&s| (s as f64) * (s as f64)).sum();
        let rms = (sum_sq / samples.len() as f64).sqrt();
        assert!(peak > 5_000 && peak < 25_000, "unexpected peak: {peak}");
        assert!(rms > 500.0, "unexpected rms: {rms}");
    }
}
