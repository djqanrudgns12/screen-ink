//! 캡처 핀(R-CAP-29) 및 전역 화면 고정(pin · pinToggle) 순수 계산 —
//! 휠 확대 단계·논리 기준 창 자리·투명도·클립보드 색상/글자 분류·초기 배치·캐스케이드·화면 밖 구조.

use crate::geometry::{LogicalPoint, LogicalRect, MonitorLayout, PhysRect};
use serde::{Deserialize, Serialize};

/// 확대 단계(%) — 10~100은 10씩, 100~400은 25씩(Snipaste·이미지 보기 습관).
pub const ZOOM_LEVELS: [u32; 22] = [10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 125, 150, 175, 200, 225, 250, 275, 300, 325, 350, 375, 400];
/// 투명도(%) 단계: 20~100, 10씩.
pub const OPACITY_MIN: u32 = 20;
pub const OPACITY_MAX: u32 = 100;

/// 전역/캡처 핀 총 개수 상한.
pub const MAX_PINS: usize = 20;
/// 단일 이미지 핀 최대 가로/세로 픽셀.
pub const MAX_PIN_DIM: u32 = 16_384;
/// 단일 이미지 핀 최대 총 픽셀(36MP).
pub const MAX_PIN_PIXELS: u64 = 36_000_000;
/// 모든 열린 이미지 핀 합산 픽셀 예산(BGRA 기준 ≈ 192 MiB).
pub const MAX_TOTAL_PIN_PIXELS: u64 = 48_000_000;
/// 압축 클립보드 이미지/로컬 이미지 파일 원시 바이트 상한(64 MiB).
pub const MAX_COMPRESSED_CLIPBOARD_BYTES: usize = 64 * 1024 * 1024;
/// 비압축 클립보드 이미지(TIFF/DIB) 원시 바이트 상한(160 MiB).
pub const MAX_UNCOMPRESSED_CLIPBOARD_BYTES: usize = 160 * 1024 * 1024;
/// 클립보드 텍스트 읽기 상한(64 KiB).
pub const MAX_CLIPBOARD_TEXT_BYTES: usize = 64 * 1024;
/// 텍스트 핀 화면 표시 문자 수 상한.
pub const MAX_PIN_TEXT_DISPLAY_CHARS: usize = 4_000;
/// 텍스트 핀 화면 표시 줄 수 상한.
pub const MAX_PIN_TEXT_DISPLAY_LINES: usize = 30;
/// 초소형 이미지도 클릭·드래그 가능하도록 보장하는 최소 창 논리 크기(pt).
pub const MIN_PIN_FRAME_PT: f64 = 36.0;
/// 색상 카드 핀 고정 논리 크기(pt).
pub const COLOR_CARD_LOGICAL: (f64, f64) = (240.0, 124.0);
/// 텍스트 카드 핀 최소·최대 논리 크기(pt).
pub const TEXT_CARD_MIN_LOGICAL: (f64, f64) = (120.0, 44.0);
pub const TEXT_CARD_MAX_LOGICAL: (f64, f64) = (480.0, 520.0);
/// 겹침 판정 반경 및 캐스케이드 이동량(pt).
const CASCADE_TOLERANCE_PT: f64 = 8.0;
const CASCADE_STEP_PT: f64 = 24.0;
const CASCADE_MAX_STEPS: usize = 16;
/// 화면 내 잔존으로 판정하는 최소 교집합 폭/높이(pt).
const RESCUE_MIN_VISIBLE_PT: f64 = 32.0;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
    pub hex: String,
    pub rgb: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClassifiedText {
    Empty,
    Color(ParsedColor),
    Text {
        full: String,
        display: String,
        truncated_lines: u32,
        truncated_chars: bool,
    },
}

/// 휠 한 칸: `dy < 0`(위) = 크게, `dy > 0`(아래) = 작게. 단계 밖 값이면 가장 가까운 단계부터.
pub fn next_zoom(zoom: u32, dy: i32) -> u32 {
    if dy == 0 {
        return zoom;
    }
    let i = ZOOM_LEVELS.iter().position(|&z| z >= zoom).unwrap_or(ZOOM_LEVELS.len() - 1);
    let on_level = ZOOM_LEVELS[i] == zoom;
    let j = match (dy < 0, on_level) {
        (true, true) => (i + 1).min(ZOOM_LEVELS.len() - 1),
        (true, false) => i,
        // 아래: 단계 위든 사이든 한 단계 아래로
        (false, _) => i.saturating_sub(1),
    };
    ZOOM_LEVELS[j]
}

/// 새 배율의 창 자리: 원래 그림(`base_w`×`base_h`)에 배율을 곱하고, 창 안 비율 `anchor`(0~1, 커서 자리)를 화면에서 그대로 둔다.
pub fn zoom_rect(cur: PhysRect, base_w: u32, base_h: u32, zoom: u32, anchor: (f64, f64)) -> PhysRect {
    let w = ((base_w as f64 * zoom as f64 / 100.0).round() as i32).max(1);
    let h = ((base_h as f64 * zoom as f64 / 100.0).round() as i32).max(1);
    let (ax, ay) = (anchor.0.clamp(0.0, 1.0), anchor.1.clamp(0.0, 1.0));
    let px = cur.x as f64 + ax * cur.w as f64;
    let py = cur.y as f64 + ay * cur.h as f64;
    PhysRect::new((px - ax * w as f64).round() as i32, (py - ay * h as f64).round() as i32, w, h)
}

/// 배율에 따른 실제 콘텐츠 논리 크기(pt/DIP).
pub fn content_logical_size(base_logical: (f64, f64), zoom: u32) -> (f64, f64) {
    let z = (zoom as f64 / 100.0).max(0.01);
    ((base_logical.0 * z).max(1.0), (base_logical.1 * z).max(1.0))
}

/// 초소형 여백 틀(`MIN_PIN_FRAME_PT`)을 반영한 창 논리 크기(pt/DIP).
pub fn frame_logical_size(base_logical: (f64, f64), zoom: u32) -> (f64, f64) {
    let (cw, ch) = content_logical_size(base_logical, zoom);
    (cw.max(MIN_PIN_FRAME_PT), ch.max(MIN_PIN_FRAME_PT))
}

/// 논리 좌표 기준 확대·축소: 다른 배율 모니터로 옮겨도 논리 크기·커서 기준점이 흔들리지 않는다.
pub fn zoom_rect_logical(cur: LogicalRect, base_logical: (f64, f64), zoom: u32, anchor: (f64, f64)) -> LogicalRect {
    let (w, h) = frame_logical_size(base_logical, zoom);
    let (ax, ay) = (anchor.0.clamp(0.0, 1.0), anchor.1.clamp(0.0, 1.0));
    let px = cur.x + ax * cur.w;
    let py = cur.y + ay * cur.h;
    LogicalRect { x: px - ax * w, y: py - ay * h, w, h }
}

/// 클립보드 이미지의 100% 기준 논리 크기(`base_logical`)와 초기 배율(10..=100)을 계산한다.
/// 10%로 줄여도 모니터 작업 영역 80%를 넘는 초거대 이미지는 `base_logical`을 비율 유지 축소해 휠 단조성을 지킨다.
pub fn normalize_clipboard_image_base(w: u32, h: u32, monitor_scale: f64, work_logical: (f64, f64)) -> ((f64, f64), u32) {
    let scale = monitor_scale.max(0.5);
    let mut base_w = (w.max(1) as f64) / scale;
    let mut base_h = (h.max(1) as f64) / scale;
    let max_init_w = (work_logical.0 * 0.80).max(MIN_PIN_FRAME_PT);
    let max_init_h = (work_logical.1 * 0.80).max(MIN_PIN_FRAME_PT);

    // 10% 배율에서도 작업 영역 80%를 넘으면 base 자체를 비율 정규화
    let min_scale_factor = (max_init_w / (base_w * 0.10)).min(max_init_h / (base_h * 0.10));
    if min_scale_factor < 1.0 {
        base_w = (base_w * min_scale_factor).max(1.0);
        base_h = (base_h * min_scale_factor).max(1.0);
    }

    let initial_zoom = ZOOM_LEVELS
        .iter()
        .copied()
        .filter(|&z| z <= 100)
        .rev()
        .find(|&z| {
            let s = z as f64 / 100.0;
            base_w * s <= max_init_w && base_h * s <= max_init_h
        })
        .unwrap_or(10);

    ((base_w, base_h), initial_zoom)
}

/// 커서 중심 배치 + 기존 보이는 핀과 겹치면 대각선 캐스케이드 + 목표 모니터 작업 영역 클램핑.
pub fn place_pin_logical(cursor_logical: LogicalPoint, size_logical: (f64, f64), work_logical: LogicalRect, existing_origins: &[LogicalPoint]) -> LogicalRect {
    let w = size_logical.0.max(1.0);
    let h = size_logical.1.max(1.0);
    let clamp_rect = |rx: f64, ry: f64| -> (f64, f64) {
        let max_x = (work_logical.x + work_logical.w - w).max(work_logical.x);
        let max_y = (work_logical.y + work_logical.h - h).max(work_logical.y);
        (rx.clamp(work_logical.x, max_x), ry.clamp(work_logical.y, max_y))
    };

    let (mut x, mut y) = clamp_rect(cursor_logical.x - w / 2.0, cursor_logical.y - h / 2.0);
    for _ in 0..CASCADE_MAX_STEPS {
        let collides = existing_origins
            .iter()
            .any(|o| (o.x - x).abs() <= CASCADE_TOLERANCE_PT && (o.y - y).abs() <= CASCADE_TOLERANCE_PT);
        if !collides {
            break;
        }
        let (nx, ny) = clamp_rect(x + CASCADE_STEP_PT, y + CASCADE_STEP_PT);
        if (nx - x).abs() < 0.5 && (ny - y).abs() < 0.5 {
            break;
        }
        x = nx;
        y = ny;
    }
    LogicalRect { x, y, w, h }
}

/// 텍스트 핀 WebView 측정 크기를 안전한 논리 범위로 제한한다.
pub fn clamp_text_fit(css_w: f64, css_h: f64, work_logical: (f64, f64)) -> Option<(f64, f64)> {
    if !css_w.is_finite() || !css_h.is_finite() || css_w <= 0.0 || css_h <= 0.0 {
        return None;
    }
    let max_w = TEXT_CARD_MAX_LOGICAL.0.min((work_logical.0 * 0.60).max(TEXT_CARD_MIN_LOGICAL.0));
    let max_h = TEXT_CARD_MAX_LOGICAL.1.min((work_logical.1 * 0.75).max(TEXT_CARD_MIN_LOGICAL.1));
    Some((
        css_w.clamp(TEXT_CARD_MIN_LOGICAL.0, max_w).ceil(),
        css_h.clamp(TEXT_CARD_MIN_LOGICAL.1, max_h).ceil(),
    ))
}

/// 모니터 분리·숨김 해제 뒤 핀 창이 모든 작업 영역 밖으로 벗어났을 때 가장 가까운 모니터 work 안으로 구조한다.
pub fn rescue_rect_to_layout(cur_phys: PhysRect, layout: &MonitorLayout) -> Option<PhysRect> {
    if layout.monitors.is_empty() || cur_phys.is_empty() {
        return None;
    }
    let still_reachable = layout.monitors.iter().any(|m| {
        let min_px = (RESCUE_MIN_VISIBLE_PT * m.scale).round() as i32;
        m.work
            .intersect(&cur_phys)
            .is_some_and(|inter| inter.w >= min_px.min(cur_phys.w) && inter.h >= min_px.min(cur_phys.h))
    });
    if still_reachable {
        return None;
    }
    let center = crate::geometry::PhysPoint { x: cur_phys.x + cur_phys.w / 2, y: cur_phys.y + cur_phys.h / 2 };
    let target = layout.nearest(center).or_else(|| layout.primary())?;
    let w = cur_phys.w.max(1);
    let h = cur_phys.h.max(1);
    let max_x = (target.work.right() - w).max(target.work.x);
    let max_y = (target.work.bottom() - h).max(target.work.y);
    let x = cur_phys.x.clamp(target.work.x, max_x);
    let y = cur_phys.y.clamp(target.work.y, max_y);
    Some(PhysRect::new(x, y, w, h))
}

/// Ctrl+휠 한 칸: 위 = 진하게(+10), 아래 = 옅게(-10).
pub fn next_opacity(opacity: u32, dy: i32) -> u32 {
    let o = opacity.clamp(OPACITY_MIN, OPACITY_MAX) as i32;
    let step = if dy < 0 { 10 } else if dy > 0 { -10 } else { 0 };
    (o + step).clamp(OPACITY_MIN as i32, OPACITY_MAX as i32) as u32
}

/// UTF-8 문자 경계를 지키며 최대 `max_bytes` 이하로 자른다.
pub fn truncate_utf8_bytes(s: &str, max_bytes: usize) -> &str {
    if s.len() <= max_bytes {
        return s;
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

fn format_rgba_label(r: u8, g: u8, b: u8, a: u8) -> String {
    if a == 255 {
        return format!("rgb({r}, {g}, {b})");
    }
    let alpha = (a as f64 / 255.0 * 100.0).round() / 100.0;
    let mut s = format!("{alpha:.2}");
    while s.contains('.') && (s.ends_with('0') || s.ends_with('.')) {
        let last = s.pop();
        if last == Some('.') {
            break;
        }
    }
    format!("rgba({r}, {g}, {b}, {s})")
}

fn format_hex_label(r: u8, g: u8, b: u8, a: u8) -> String {
    if a == 255 {
        format!("#{r:02X}{g:02X}{b:02X}")
    } else {
        format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
    }
}

/// 엄격한 색상 문자열 파서(`#RGB`, `#RRGGBB`, `#RGBA`, `#RRGGBBAA`, `rgb(...)`, `rgba(...)`).
pub fn parse_color(input: &str) -> Option<ParsedColor> {
    let t = input.trim();
    if let Some(hex) = t.strip_prefix('#') {
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let (r, g, b, a) = match hex.len() {
            3 => {
                let bs = hex.as_bytes();
                let dup = |c: u8| -> Option<u8> {
                    let v = (c as char).to_digit(16)? as u8;
                    Some(v * 17)
                };
                (dup(bs[0])?, dup(bs[1])?, dup(bs[2])?, 255)
            }
            4 => {
                let bs = hex.as_bytes();
                let dup = |c: u8| -> Option<u8> {
                    let v = (c as char).to_digit(16)? as u8;
                    Some(v * 17)
                };
                (dup(bs[0])?, dup(bs[1])?, dup(bs[2])?, dup(bs[3])?)
            }
            6 => (
                u8::from_str_radix(&hex[0..2], 16).ok()?,
                u8::from_str_radix(&hex[2..4], 16).ok()?,
                u8::from_str_radix(&hex[4..6], 16).ok()?,
                255,
            ),
            8 => (
                u8::from_str_radix(&hex[0..2], 16).ok()?,
                u8::from_str_radix(&hex[2..4], 16).ok()?,
                u8::from_str_radix(&hex[4..6], 16).ok()?,
                u8::from_str_radix(&hex[6..8], 16).ok()?,
            ),
            _ => return None,
        };
        return Some(ParsedColor { r, g, b, a, hex: format_hex_label(r, g, b, a), rgb: format_rgba_label(r, g, b, a) });
    }

    let lower = t.to_ascii_lowercase();
    let (is_rgba, inner) = if let Some(s) = lower.strip_prefix("rgba(").and_then(|s| s.strip_suffix(')')) {
        (true, s)
    } else {
        let s = lower.strip_prefix("rgb(").and_then(|s| s.strip_suffix(')'))?;
        (false, s)
    };

    let parts: Vec<&str> = if inner.contains(',') {
        inner.split(',').map(str::trim).collect()
    } else {
        inner.split_whitespace().collect()
    };
    let expected = if is_rgba { 4 } else { 3 };
    if parts.len() != expected || parts.iter().any(|p| p.is_empty()) {
        return None;
    }
    let r = parts[0].parse::<u8>().ok()?;
    let g = parts[1].parse::<u8>().ok()?;
    let b = parts[2].parse::<u8>().ok()?;
    let a = if is_rgba {
        let raw_a = parts[3];
        if let Some(pct) = raw_a.strip_suffix('%') {
            let v = pct.trim().parse::<f64>().ok()?;
            if !v.is_finite() || !(0.0..=100.0).contains(&v) {
                return None;
            }
            (v / 100.0 * 255.0).round() as u8
        } else {
            let v = raw_a.parse::<f64>().ok()?;
            if !v.is_finite() || !(0.0..=1.0).contains(&v) {
                return None;
            }
            (v * 255.0).round() as u8
        }
    } else {
        255
    };
    Some(ParsedColor { r, g, b, a, hex: format_hex_label(r, g, b, a), rgb: format_rgba_label(r, g, b, a) })
}

/// 클립보드 문자열을 빈 문자열 · 색상 카드 · 평문 텍스트 카드로 분류한다.
pub fn classify_text(raw: &str) -> ClassifiedText {
    let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
    let bounded = truncate_utf8_bytes(&normalized, MAX_CLIPBOARD_TEXT_BYTES);
    let trimmed = bounded.trim();
    if trimmed.is_empty() {
        return ClassifiedText::Empty;
    }
    if let Some(color) = parse_color(trimmed) {
        return ClassifiedText::Color(color);
    }

    let full = bounded.to_string();
    let total_lines = full.split('\n').count();
    let mut lines_out = Vec::new();
    let mut char_count = 0usize;
    let mut truncated_chars = false;
    let mut kept_lines = 0usize;

    for (idx, line) in full.split('\n').enumerate() {
        if idx >= MAX_PIN_TEXT_DISPLAY_LINES {
            break;
        }
        let line_chars = line.chars().count();
        let newline_cost = usize::from(idx > 0);
        if char_count + newline_cost + line_chars > MAX_PIN_TEXT_DISPLAY_CHARS {
            let avail = MAX_PIN_TEXT_DISPLAY_CHARS.saturating_sub(char_count + newline_cost);
            let partial: String = line.chars().take(avail).collect();
            if !partial.is_empty() || idx == 0 {
                lines_out.push(partial);
                kept_lines += 1;
            }
            truncated_chars = true;
            break;
        }
        lines_out.push(line.to_string());
        char_count += newline_cost + line_chars;
        kept_lines += 1;
    }

    let truncated_lines = total_lines.saturating_sub(kept_lines) as u32;
    ClassifiedText::Text {
        full,
        display: lines_out.join("\n"),
        truncated_lines,
        truncated_chars,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Monitor;

    #[test]
    fn 확대_단계는_끝에서_멈춘다() {
        assert_eq!(next_zoom(100, -1), 125);
        assert_eq!(next_zoom(100, 1), 90);
        assert_eq!(next_zoom(400, -1), 400);
        assert_eq!(next_zoom(10, 1), 10);
        assert_eq!(next_zoom(110, -1), 125, "단계 밖 값 → 위 단계");
        assert_eq!(next_zoom(110, 1), 100, "단계 밖 값 → 아래 단계");
        assert_eq!(next_zoom(100, 0), 100);
    }

    #[test]
    fn 커서_자리를_그대로_두고_커진다() {
        let cur = PhysRect::new(100, 100, 400, 200);
        // 커서가 창 왼쪽 위 → 왼쪽 위 고정
        assert_eq!(zoom_rect(cur, 400, 200, 200, (0.0, 0.0)), PhysRect::new(100, 100, 800, 400));
        // 가운데 → 가운데 고정
        assert_eq!(zoom_rect(cur, 400, 200, 200, (0.5, 0.5)), PhysRect::new(-100, 0, 800, 400));
        // 50%로 줄이면 오른쪽 아래 기준
        assert_eq!(zoom_rect(cur, 400, 200, 50, (1.0, 1.0)), PhysRect::new(300, 200, 200, 100));
        // 아주 작은 그림도 1 px 아래로 안 감
        assert_eq!(zoom_rect(PhysRect::new(0, 0, 3, 3), 3, 3, 10, (0.0, 0.0)).w, 1);
    }

    #[test]
    fn 투명도는_20에서_100() {
        assert_eq!(next_opacity(100, 1), 90);
        assert_eq!(next_opacity(20, 1), 20);
        assert_eq!(next_opacity(90, -1), 100);
        assert_eq!(next_opacity(100, -1), 100);
        assert_eq!(next_opacity(5, 0), 20, "범위 밖 값은 안으로");
    }

    #[test]
    fn 색상_5종_파싱과_오입력_거절() {
        let a = parse_color("  #f90  ").unwrap();
        assert_eq!((a.r, a.g, a.b, a.a, a.hex.as_str(), a.rgb.as_str()), (255, 153, 0, 255, "#FF9900", "rgb(255, 153, 0)"));

        let b = parse_color("#ff9f0a80").unwrap();
        assert_eq!((b.r, b.g, b.b, b.a, b.hex.as_str()), (255, 159, 10, 128, "#FF9F0A80"));
        assert_eq!(b.rgb, "rgba(255, 159, 10, 0.5)");

        let c = parse_color("RGB(10, 20, 30)").unwrap();
        assert_eq!(c.hex, "#0A141E");

        let d = parse_color("rgba(10, 20, 30, 50%)").unwrap();
        assert_eq!((d.a, d.hex.as_str()), (128, "#0A141E80"));

        assert_eq!(parse_color("#12345"), None);
        assert_eq!(parse_color("rgb(256, 0, 0)"), None);
        assert_eq!(parse_color("rgba(0, 0, 0, 1.5)"), None);
        assert_eq!(parse_color("hello #fff"), None);
    }

    #[test]
    fn 텍스트_분류는_공백_색상_줄수상한을_구분한다() {
        assert_eq!(classify_text("   \n\t "), ClassifiedText::Empty);
        assert!(matches!(classify_text(" #2f6fed "), ClassifiedText::Color(_)));

        let long_lines: String = (1..=45).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\r\n");
        let ClassifiedText::Text { full, display, truncated_lines, truncated_chars } = classify_text(&long_lines) else {
            panic!("expected text");
        };
        assert_eq!(full.split('\n').count(), 45);
        assert_eq!(display.split('\n').count(), 30);
        assert_eq!(truncated_lines, 15);
        assert!(!truncated_chars);

        let long_single = "가".repeat(4500);
        let ClassifiedText::Text { display, truncated_chars, .. } = classify_text(&long_single) else {
            panic!("expected text");
        };
        assert_eq!(display.chars().count(), MAX_PIN_TEXT_DISPLAY_CHARS);
        assert!(truncated_chars);
    }

    #[test]
    fn 초거대_초소형_이미지_정규화와_단조_확대() {
        // 16384x16384 @ 1x on 1920x1040 work: 10%에서도 80%(1536x832)를 넘으므로 base_logical 정규화
        let (base, init_zoom) = normalize_clipboard_image_base(16_384, 16_384, 1.0, (1920.0, 1040.0));
        assert_eq!(init_zoom, 10);
        let init_frame = frame_logical_size(base, init_zoom);
        assert!(init_frame.0 <= 1920.0 * 0.80 + 0.1 && init_frame.1 <= 1040.0 * 0.80 + 0.1);
        assert!(frame_logical_size(base, next_zoom(init_zoom, -1)).0 > init_frame.0, "휠 위 = 커져야 함");

        // 1x1 초소형 @ 2x = base_logical 0.5x0.5 → 프레임은 36x36 pt 유지, zoom 100%
        let (tiny_base, tiny_zoom) = normalize_clipboard_image_base(1, 1, 2.0, (1440.0, 860.0));
        assert_eq!(tiny_zoom, 100);
        assert_eq!(frame_logical_size(tiny_base, tiny_zoom), (MIN_PIN_FRAME_PT, MIN_PIN_FRAME_PT));
        let grown = frame_logical_size(tiny_base, next_zoom(tiny_zoom, -1));
        assert_eq!(grown, (MIN_PIN_FRAME_PT, MIN_PIN_FRAME_PT), "여백 틀 안에서는 36pt 유지");
    }

    #[test]
    fn 음수_좌표_모니터_캐스케이드와_구조() {
        let work = LogicalRect { x: -1920.0, y: -200.0, w: 1920.0, h: 1040.0 };
        let cursor = LogicalPoint { x: -1900.0, y: -190.0 };
        let existing = vec![LogicalPoint { x: -1920.0, y: -200.0 }];
        let placed = place_pin_logical(cursor, (200.0, 100.0), work, &existing);
        assert_eq!(placed.x, -1920.0 + CASCADE_STEP_PT);
        assert_eq!(placed.y, -200.0 + CASCADE_STEP_PT);

        let layout = MonitorLayout::new(vec![
            Monitor { id: 0, bounds: PhysRect::new(0, 0, 1920, 1080), work: PhysRect::new(0, 0, 1920, 1040), scale: 1.0, primary: true },
        ]);
        // 연결 해제된 옛 보조 모니터 좌표(2200, 100)는 주 모니터 work 안으로 구조된다
        assert_eq!(
            rescue_rect_to_layout(PhysRect::new(2200, 100, 300, 200), &layout),
            Some(PhysRect::new(1620, 100, 300, 200))
        );
        // 충분히 안쪽에 있는 핀은 그대로 둔다
        assert_eq!(rescue_rect_to_layout(PhysRect::new(100, 100, 300, 200), &layout), None);
    }
}
