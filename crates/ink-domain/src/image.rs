//! 정지 이미지 다루기: 모니터를 넘는 범위 자르기 · 섬 썸네일 · 단색 판정(02 §1.6 추천 칩).
//! 입력·출력 모두 BGRA(위→아래). 결과의 알파는 255(R-OUT-3: 투명 픽셀이 없으면 알파를 빼서 저장).

use crate::geometry::{PhysPoint, PhysRect};

/// 큰 원본을 순회하는 연산 수. 캡처 통합 시험에서만 활성화한다.
#[cfg(feature = "capture-metrics")]
pub mod capture_metrics {
    use std::cell::Cell;

    thread_local! {
        static PASSES: Cell<usize> = const { Cell::new(0) };
        static COPIED_PIXELS: Cell<usize> = const { Cell::new(0) };
        static OPAQUE_PIXELS: Cell<usize> = const { Cell::new(0) };
    }

    pub(super) fn visit(bytes: usize) {
        if bytes >= 4_000_000 {
            PASSES.with(|passes| passes.set(passes.get() + 1));
        }
    }

    pub fn take_passes() -> usize {
        PASSES.with(|passes| passes.replace(0))
    }

    pub(super) fn copied(pixels: usize) {
        COPIED_PIXELS.with(|n| n.set(n.get() + pixels));
    }

    pub(super) fn filled_alpha(pixels: usize) {
        OPAQUE_PIXELS.with(|n| n.set(n.get() + pixels));
    }

    pub fn take_crop_pixels() -> (usize, usize) {
        (
            COPIED_PIXELS.with(|n| n.replace(0)),
            OPAQUE_PIXELS.with(|n| n.replace(0)),
        )
    }
}

/// 모니터 한 장(가상 화면 물리 px 경계 + 픽셀).
#[derive(Clone, Copy)]
pub struct FrameRef<'a> {
    pub bounds: PhysRect,
    pub w: u32,
    pub h: u32,
    pub bgra: &'a [u8],
}

/// 범위 `r`을 잘라 한 장으로. 모니터 사이 틈은 검정(불투명).
pub fn crop(frames: &[FrameRef], r: PhysRect) -> (u32, u32, Vec<u8>) {
    let (w, h) = (r.w.max(0) as usize, r.h.max(0) as usize);
    let Some(total_bytes) = w.checked_mul(h).and_then(|px| px.checked_mul(4)) else {
        return (0, 0, Vec::new());
    };
    #[cfg(feature = "capture-metrics")]
    capture_metrics::visit(total_bytes);
    let mut out = vec![0; total_bytes];
    if total_bytes == 0 {
        return (w as u32, h as u32, out);
    }

    // 모니터 경계에서만 행을 나눈다. 겹친 곳은 뒤쪽 프레임이 우선이다.
    let mut edges = vec![r.x, r.right()];
    let mut parts = Vec::with_capacity(frames.len());
    for frame in frames {
        if let Some(part) = frame.bounds.intersect(&r) {
            edges.extend([part.x, part.right()]);
            parts.push((frame, part));
        }
    }
    edges.sort_unstable();
    edges.dedup();
    let mut rows = Vec::with_capacity(parts.len());
    for (y, output) in (r.y..r.bottom()).zip(out.chunks_exact_mut(w * 4)) {
        rows.clear();
        for &(frame, part) in &parts {
            if y < part.y || y >= part.bottom() {
                continue;
            }
            let sy = (y - frame.bounds.y) as usize;
            let sx = (part.x - frame.bounds.x) as usize;
            let Some(start) = sy
                .checked_mul(frame.w as usize)
                .and_then(|i| i.checked_add(sx))
                .and_then(|i| i.checked_mul(4))
            else {
                continue;
            };
            if let Some(row) = frame
                .bgra
                .get(start..)
                .and_then(|row| row.get(..part.w as usize * 4))
            {
                rows.push((part, row));
            }
        }
        for span in edges.windows(2) {
            let x = span[0];
            let len = (span[1] - x) as usize * 4;
            let offset = (x - r.x) as usize * 4;
            let dst = &mut output[offset..offset + len];
            if let Some(&(part, row)) = rows
                .iter()
                .rev()
                .find(|(part, _)| x >= part.x && x < part.right())
            {
                let start = (x - part.x) as usize * 4;
                dst.copy_from_slice(&row[start..start + len]);
                #[cfg(feature = "capture-metrics")]
                capture_metrics::copied(dst.len() / 4);
            }
            for pixel in dst.chunks_exact_mut(4) {
                pixel[3] = 255;
            }
            #[cfg(feature = "capture-metrics")]
            capture_metrics::filled_alpha(dst.len() / 4);
        }
    }
    (w as u32, h as u32, out)
}

/// 자유형 경로를 홀짝 채우기 규칙으로 닫아 바깥 픽셀을 투명하게 만든다.
pub fn mask_polygon(pixels: &mut [u8], rect: PhysRect, points: &[PhysPoint]) {
    if rect.w <= 0 || rect.h <= 0 {
        return;
    }
    if points.len() < 3 {
        pixels.fill(0);
        return;
    }
    let Some(row_bytes) = (rect.w as usize).checked_mul(4) else {
        return;
    };
    let mut crossings = Vec::with_capacity(points.len());
    for (row, output) in pixels.chunks_exact_mut(row_bytes).take(rect.h as usize).enumerate() {
        let y = rect.y as f64 + row as f64 + 0.5;
        crossings.clear();
        for (a, b) in points.iter().zip(points.iter().cycle().skip(1)) {
            if (a.y as f64 > y) != (b.y as f64 > y) {
                let x = a.x as f64 + (y - a.y as f64) * (b.x - a.x) as f64 / (b.y - a.y) as f64;
                crossings.push(x - rect.x as f64);
            }
        }
        crossings.sort_unstable_by(f64::total_cmp);
        let mut kept = 0;
        for pair in crossings.chunks_exact(2) {
            let left = ((pair[0] - 0.5).ceil().clamp(0., rect.w as f64) as usize * 4).clamp(kept, output.len());
            let right = ((pair[1] - 0.5).ceil().clamp(0., rect.w as f64) as usize * 4).clamp(left, output.len());
            output[kept..left].fill(0);
            kept = right;
        }
        output[kept..].fill(0);
    }
}

/// 연속 프레임 세로 맞춤 결과: 이동량(물리 px)과 위·아래 고정 띠 높이.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollMatch {
    pub offset: u32,
    pub top_trim: u32,
    pub bottom_trim: u32,
}

/// 연속 BGRA 프레임의 세로 이동량. 겹침이 충분하고 다른 후보보다 뚜렷할 때만 연결한다.
pub fn vertical_scroll_offset(w: u32, h: u32, previous: &[u8], next: &[u8]) -> Option<u32> {
    vertical_scroll_match(w, h, previous, next).map(|m| m.offset)
}

/// 연속 BGRA 프레임에서 고정 상·하단 띠(최대 높이 30%)를 뺀 세로 이동량과 트리밍 정보를 찾는다.
pub fn vertical_scroll_match(w: u32, h: u32, previous: &[u8], next: &[u8]) -> Option<ScrollMatch> {
    vertical_scroll_match_with_hint(w, h, previous, next, None)
}

const SCROLL_COLS: usize = 32;
/// 1×3·3×3 블록 비교 허용 편차(안티앨리어싱·서브픽셀 재샘플링 잡음 흡수).
const SCROLL_BLOCK_TOL: u8 = 18;
/// 2단계 원래 해상도 세부 점수: 반픽셀 휘도 불일치 허용 편차.
const SCROLL_DETAIL_TOL: u8 = 28;
/// 가장자리(글자·UI 경계) 판정용 가로+세로 휘도 기울기 하한.
const SCROLL_EDGE_GRAD: u16 = 24;
const SCROLL_DETAIL_ROWS: usize = 96;
const SCROLL_DETAIL_COLS: usize = 160;
const SCROLL_MIN_EDGE_SAMPLES: usize = 48;
const COARSE_SEEDS: usize = 32;
const DETAIL_CANDIDATES: usize = 16;

struct ScrollView<'a> {
    w: usize,
    top_trim: usize,
    bottom_trim: usize,
    mid_h: usize,
    previous: &'a [u8],
    next: &'a [u8],
    prev_blk: &'a [u8],
    next_blk: &'a [u8],
}

#[derive(Clone, Copy)]
struct DetailEval {
    score: usize,
    exact_diff_sum: u64,
}

fn scroll_sample_xs(w: usize) -> [usize; SCROLL_COLS] {
    let span_w = (w - w / 8).max(1);
    let mut xs = [0usize; SCROLL_COLS];
    for (col, slot) in xs.iter_mut().enumerate() {
        *slot = ((2 * col + 1) * span_w / (SCROLL_COLS * 2)).min(w - 1);
    }
    xs
}

#[inline]
fn pixel_luma(pixels: &[u8], w: usize, x: usize, y: usize) -> u8 {
    let i = (y * w + x) * 4;
    ((29 * u32::from(pixels[i]) + 150 * u32::from(pixels[i + 1]) + 77 * u32::from(pixels[i + 2])) >> 8) as u8
}

#[inline]
fn bt_luma_diff(a: [u8; 5], b: [u8; 5]) -> u8 {
    // [center, left, right, up, down] — 0.5 px 재샘플링·안티앨리어싱 위상 이동을 흡수하면서 1 px 이상 어긋난 세부는 구분한다.
    let half_band = |c: u8, l: u8, r: u8, u: u8, d: u8| -> (u8, u8) {
        let hl = ((u16::from(c) + u16::from(l)) >> 1) as u8;
        let hr = ((u16::from(c) + u16::from(r)) >> 1) as u8;
        let hu = ((u16::from(c) + u16::from(u)) >> 1) as u8;
        let hd = ((u16::from(c) + u16::from(d)) >> 1) as u8;
        let lo = c.min(hl).min(hr).min(hu).min(hd);
        let hi = c.max(hl).max(hr).max(hu).max(hd);
        (lo, hi)
    };
    let (blo, bhi) = half_band(b[0], b[1], b[2], b[3], b[4]);
    let da = a[0].saturating_sub(bhi).max(blo.saturating_sub(a[0]));
    let (alo, ahi) = half_band(a[0], a[1], a[2], a[3], a[4]);
    let db = b[0].saturating_sub(ahi).max(alo.saturating_sub(b[0]));
    da.min(db)
}

/// 원래 해상도 표본에서 가장자리(기울기 `>= SCROLL_EDGE_GRAD`) 우선 반픽셀 휘도 일치율(0..=1000)을 잰다.
fn eval_detail_offset(view: &ScrollView<'_>, offset: usize) -> DetailEval {
    let span_w = (view.w - view.w / 8).max(1);
    let overlap = view.mid_h - offset;
    if overlap >= 3 && span_w >= 3 {
        let y_span = overlap - 2;
        let x_span = span_w - 2;
        let rows = y_span.min(SCROLL_DETAIL_ROWS);
        let cols = x_span.min(SCROLL_DETAIL_COLS);
        let mut all_total = 0usize;
        let mut all_ok = 0usize;
        let mut edge_total = 0usize;
        let mut edge_ok = 0usize;
        let mut exact_diff_sum = 0u64;

        for si in 0..rows {
            let y = 1 + (2 * si + 1) * y_span / (2 * rows);
            let yp = view.top_trim + y + offset;
            let yn = view.top_trim + y;
            for ci in 0..cols {
                let x = 1 + (2 * ci + 1) * x_span / (2 * cols);
                let ac = pixel_luma(view.previous, view.w, x, yp);
                let al = pixel_luma(view.previous, view.w, x - 1, yp);
                let ar = pixel_luma(view.previous, view.w, x + 1, yp);
                let au = pixel_luma(view.previous, view.w, x, yp - 1);
                let ad = pixel_luma(view.previous, view.w, x, yp + 1);

                let bc = pixel_luma(view.next, view.w, x, yn);
                let bl = pixel_luma(view.next, view.w, x - 1, yn);
                let br = pixel_luma(view.next, view.w, x + 1, yn);
                let bu = pixel_luma(view.next, view.w, x, yn - 1);
                let bd = pixel_luma(view.next, view.w, x, yn + 1);

                let d_bt = bt_luma_diff([ac, al, ar, au, ad], [bc, bl, br, bu, bd]);
                let d_exact = ac.abs_diff(bc);
                exact_diff_sum += u64::from(d_exact);
                all_total += 1;
                if d_bt <= SCROLL_DETAIL_TOL {
                    all_ok += 1;
                }
                let ga = u16::from(ac.abs_diff(ar)) + u16::from(ac.abs_diff(ad));
                let gb = u16::from(bc.abs_diff(br)) + u16::from(bc.abs_diff(bd));
                if ga >= SCROLL_EDGE_GRAD || gb >= SCROLL_EDGE_GRAD {
                    edge_total += 1;
                    if d_bt <= SCROLL_DETAIL_TOL {
                        edge_ok += 1;
                    }
                }
            }
        }
        let score = if edge_total >= SCROLL_MIN_EDGE_SAMPLES {
            edge_ok * 1000 / edge_total
        } else {
            all_ok * 1000 / all_total.max(1)
        };
        DetailEval { score, exact_diff_sum }
    } else {
        let mut total = 0usize;
        let mut ok = 0usize;
        let mut exact_diff_sum = 0u64;
        for y in 0..overlap {
            let yp = view.top_trim + y + offset;
            let yn = view.top_trim + y;
            for x in 0..span_w {
                let a = pixel_luma(view.previous, view.w, x, yp);
                let b = pixel_luma(view.next, view.w, x, yn);
                let d = a.abs_diff(b);
                total += 1;
                exact_diff_sum += u64::from(d);
                if d <= SCROLL_DETAIL_TOL {
                    ok += 1;
                }
            }
        }
        DetailEval { score: ok * 1000 / total.max(1), exact_diff_sum }
    }
}

fn row_h3_luma(pixels: &[u8], w: usize, x: usize, y: usize) -> u8 {
    let xm = x.saturating_sub(1);
    let xp = (x + 1).min(w - 1);
    let base = y * w * 4;
    let mut sum = 0u32;
    for xx in [xm, x, xp] {
        let i = base + xx * 4;
        let luma = (29 * u32::from(pixels[i]) + 150 * u32::from(pixels[i + 1]) + 77 * u32::from(pixels[i + 2])) >> 8;
        sum += luma;
    }
    (sum / 3) as u8
}

/// 본문 `[top_trim .. h - bottom_trim]` 구간의 3×3 블록 평균 휘도 스트립(`mid_h × SCROLL_COLS`)을 만든다.
fn build_block_luma_strip(pixels: &[u8], w: usize, xs: &[usize; SCROLL_COLS], top_trim: usize, bottom_trim: usize, h: usize) -> Vec<u8> {
    let mid_h = h - top_trim - bottom_trim;
    let mut hrows = Vec::with_capacity(mid_h * SCROLL_COLS);
    for y in top_trim..h - bottom_trim {
        for &x in xs {
            hrows.push(row_h3_luma(pixels, w, x, y));
        }
    }
    let mut brows = vec![0u8; mid_h * SCROLL_COLS];
    for y in 0..mid_h {
        let ym = y.saturating_sub(1) * SCROLL_COLS;
        let yc = y * SCROLL_COLS;
        let yp = (y + 1).min(mid_h - 1) * SCROLL_COLS;
        for c in 0..SCROLL_COLS {
            let avg = (u16::from(hrows[ym + c]) + u16::from(hrows[yc + c]) + u16::from(hrows[yp + c])) / 3;
            brows[yc + c] = avg as u8;
        }
    }
    brows
}

fn ccc_from_sums(n: i128, sa: i128, sb: i128, saa: i128, sbb: i128, sab: i128, min_var_per_cell: i128) -> (usize, bool) {
    let va = n * saa - sa * sa;
    let vb = n * sbb - sb * sb;
    let min_v = n * n * min_var_per_cell;
    if va <= min_v || vb <= min_v {
        return (0, false);
    }
    let cov = n * sab - sa * sb;
    if cov <= 0 {
        return (0, true);
    }
    let dmu = (sa - sb) * (sa - sb);
    let den = va + vb + dmu;
    let ccc = ((2 * cov * 1000 + den / 2) / den).clamp(0, 1000) as usize;
    (ccc, true)
}

/// 3×3 블록 휘도 스트립에서 `offset`의 `(CCC 0..=1000, 블록 허용치 일치율 0..=1000, 유텍스처 여부)`를 잰다.
fn eval_scroll_offset(prev_blk: &[u8], next_blk: &[u8], mid_h: usize, offset: usize, target_rows: usize) -> (usize, usize, bool) {
    let overlap = mid_h - offset;
    let (y_start, span) = if overlap >= 4 { (1, overlap - 2) } else { (0, overlap) };
    let samples = span.min(target_rows);
    let mut sa = 0i64;
    let mut sb = 0i64;
    let mut saa = 0i64;
    let mut sbb = 0i64;
    let mut sab = 0i64;
    let mut blk_ok = 0usize;
    for s in 0..samples {
        let y = y_start + (2 * s + 1) * span / (2 * samples);
        let p_row = &prev_blk[(y + offset) * SCROLL_COLS..(y + offset + 1) * SCROLL_COLS];
        let n_row = &next_blk[y * SCROLL_COLS..(y + 1) * SCROLL_COLS];
        for c in 0..SCROLL_COLS {
            let a = p_row[c];
            let b = n_row[c];
            if a.abs_diff(b) <= SCROLL_BLOCK_TOL {
                blk_ok += 1;
            }
            let ai = i64::from(a);
            let bi = i64::from(b);
            sa += ai;
            sb += bi;
            saa += ai * ai;
            sbb += bi * bi;
            sab += ai * bi;
        }
    }
    let count = samples * SCROLL_COLS;
    let blk_rate = blk_ok * 1000 / count;
    let (ccc, textured) = ccc_from_sums(count as i128, i128::from(sa), i128::from(sb), i128::from(saa), i128::from(sbb), i128::from(sab), 4);
    (ccc, blk_rate, textured)
}

/// 상·하단 고정 띠 판정: 두 프레임에서 같은 y 행이 거의 정확히 같고(`<= 10`), 무늬(질감)가 있으며, 가장자리부터 연속일 때만 인정한다.
fn trim_stationary_bands(w: usize, h: usize, previous: &[u8], next: &[u8]) -> (usize, usize, usize) {
    let span_w = (w - w / 8).max(1);
    let cols = span_w.min(96);
    let row_stationary_textured = |y: usize| -> bool {
        let base = y * w * 4;
        let mut same = 0usize;
        let mut min_luma = u8::MAX;
        let mut max_luma = u8::MIN;
        let mut prev_luma: Option<u8> = None;
        let mut jumps = 0usize;
        for c in 0..cols {
            let x = ((2 * c + 1) * span_w / (2 * cols)).min(w - 1);
            let i = base + x * 4;
            let (pb, pg, pr) = (previous[i], previous[i + 1], previous[i + 2]);
            let (nb, ng, nr) = (next[i], next[i + 1], next[i + 2]);
            if pb.abs_diff(nb) <= 10 && pg.abs_diff(ng) <= 10 && pr.abs_diff(nr) <= 10 {
                same += 1;
            }
            let luma = ((29 * u32::from(pb) + 150 * u32::from(pg) + 77 * u32::from(pr)) >> 8) as u8;
            min_luma = min_luma.min(luma);
            max_luma = max_luma.max(luma);
            if let Some(pl) = prev_luma {
                if luma.abs_diff(pl) >= 16 {
                    jumps += 1;
                }
            }
            prev_luma = Some(luma);
        }
        same * 100 >= cols * 98 && max_luma.saturating_sub(min_luma) >= 20 && jumps >= 2
    };
    let max_trim = h * 30 / 100;
    let mut top_trim = (0..max_trim).take_while(|&y| row_stationary_textured(y)).count();
    let mut bottom_trim = (0..max_trim).take_while(|&k| row_stationary_textured(h - 1 - k)).count();
    let mut mid_h = h.saturating_sub(top_trim + bottom_trim);
    if mid_h < 32 {
        top_trim = 0;
        bottom_trim = 0;
        mid_h = h;
    }
    (top_trim, bottom_trim, mid_h)
}

struct ScrollCandidate {
    offset: usize,
    detail: usize,
    blk: usize,
}

impl ScrollCandidate {
    fn combined(&self) -> usize {
        (self.detail + self.blk) / 2
    }
}

fn select_scroll_match_from_blk(
    view: &ScrollView<'_>,
    blk_scores: &mut [Option<usize>],
    s0_combined: usize,
    radius: usize,
    step_hint: Option<u32>,
    max_offset: usize,
) -> Option<ScrollMatch> {
    let mut ranked: Vec<(usize, usize)> = blk_scores
        .iter()
        .enumerate()
        .skip(1)
        .filter_map(|(o, s)| s.filter(|&v| v >= 500).map(|v| (o, v)))
        .collect();
    let cap = if ranked.is_empty() {
        ranked = blk_scores
            .iter()
            .enumerate()
            .skip(1)
            .filter_map(|(o, s)| s.filter(|&v| v > 0).map(|v| (o, v)))
            .collect();
        8
    } else {
        DETAIL_CANDIDATES
    };
    ranked.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let mut peaks: Vec<usize> = Vec::with_capacity(cap + 1);
    for (o, _) in ranked {
        if peaks.iter().all(|&p| p.abs_diff(o) > radius) {
            peaks.push(o);
            if peaks.len() == cap {
                break;
            }
        }
    }

    if let Some(hint) = step_hint.filter(|&h| h > 0) {
        let hint = hint as usize;
        let margin = (hint * 15 / 100).max(6);
        let h_lo = hint.saturating_sub(margin).max(1);
        let h_hi = (hint + margin).min(max_offset);
        if h_lo <= h_hi {
            if let Some((hb, _)) = (h_lo..=h_hi).filter_map(|o| blk_scores[o].map(|s| (o, s))).max_by_key(|&(o, s)| (s, std::cmp::Reverse(o))) {
                if peaks.iter().all(|&p| p.abs_diff(hb) > radius) {
                    peaks.push(hb);
                }
            }
        }
    }

    let mut candidates: Vec<ScrollCandidate> = Vec::with_capacity(peaks.len());
    for peak in peaks {
        let lo = peak.saturating_sub(1).max(1);
        let hi = (peak + 1).min(max_offset);
        let mut best_for_peak: Option<(usize, DetailEval, usize)> = None;
        for (o, slot) in blk_scores.iter_mut().enumerate().take(hi + 1).skip(lo) {
            let blk = if let Some(v) = *slot {
                v
            } else {
                let v = eval_scroll_offset(view.prev_blk, view.next_blk, view.mid_h, o, 128).0;
                *slot = Some(v);
                v
            };
            let detail = eval_detail_offset(view, o);
            let better = match best_for_peak {
                None => true,
                Some((_, bd, bblk)) => (detail.score, std::cmp::Reverse(detail.exact_diff_sum), blk) > (bd.score, std::cmp::Reverse(bd.exact_diff_sum), bblk),
            };
            if better {
                best_for_peak = Some((o, detail, blk));
            }
        }
        if let Some((o, detail, blk)) = best_for_peak {
            if blk >= 750 {
                candidates.push(ScrollCandidate { offset: o, detail: detail.score, blk });
            }
        }
    }

    let best = candidates.iter().max_by_key(|c| (c.combined(), c.detail, c.blk, std::cmp::Reverse(c.offset)))?;
    let best_offset = best.offset;
    let best_combined = best.combined();
    let runner_up = candidates
        .iter()
        .filter(|c| c.offset.abs_diff(best_offset) > radius)
        .map(ScrollCandidate::combined)
        .max()
        .unwrap_or(0)
        .max(s0_combined);

    let chosen = if let Some(hint) = step_hint.filter(|&h| h > 0) {
        let hint = hint as usize;
        let margin = (hint * 15 / 100).max(6);
        let h_lo = hint.saturating_sub(margin).max(1);
        let h_hi = (hint + margin).min(max_offset);
        if h_lo <= h_hi {
            let hb = candidates
                .iter()
                .filter(|c| (h_lo..=h_hi).contains(&c.offset))
                .max_by_key(|c| (c.combined(), c.detail, c.blk, std::cmp::Reverse(c.offset)));
            if let Some(hb) = hb {
                let hint_local_ru = candidates
                    .iter()
                    .filter(|c| (h_lo..=h_hi).contains(&c.offset) && c.offset.abs_diff(hb.offset) > radius)
                    .map(ScrollCandidate::combined)
                    .max()
                    .unwrap_or(0);
                if hb.detail >= 880 && hb.combined() >= 880 && hb.combined() + 20 >= best_combined && hb.combined() >= hint_local_ru + 25 && hb.combined() >= s0_combined + 25 {
                    Some(hb.offset)
                } else if best.detail >= 920 && best_combined >= 920 && best_combined >= runner_up + 75 {
                    Some(best_offset)
                } else {
                    None
                }
            } else if best.detail >= 920 && best_combined >= 920 && best_combined >= runner_up + 75 {
                Some(best_offset)
            } else {
                None
            }
        } else if best.detail >= 920 && best_combined >= 920 && best_combined >= runner_up + 75 {
            Some(best_offset)
        } else {
            None
        }
    } else if best.detail >= 880 && best_combined >= 880 && best_combined >= runner_up + 50 {
        Some(best_offset)
    } else {
        None
    };

    chosen.map(|offset| ScrollMatch {
        offset: offset as u32,
        top_trim: view.top_trim as u32,
        bottom_trim: view.bottom_trim as u32,
    })
}

/// 연속 BGRA 프레임에서 고정 상·하단 띠(최대 높이 30%)를 뺀 세로 이동량과 트리밍 정보를 찾는다.
/// 1단계 블록 평균 CCC로 잡음 내성 후보를 추린 뒤, 2단계로 상위 후보를 원래 해상도 세부 점수로 재평가한다.
/// `step_hint`가 주어지면 `±15%` 구간 후보를 우선 평가하되 기준 미달·구간 밖 압도적 1등(더 엄격한 기준)을 구분해 오접합을 막는다.
pub fn vertical_scroll_match_with_hint(w: u32, h: u32, previous: &[u8], next: &[u8], step_hint: Option<u32>) -> Option<ScrollMatch> {
    let (w, h) = (w as usize, h as usize);
    let expected = w.checked_mul(h).and_then(|px| px.checked_mul(4))?;
    if w < 8 || h < 32 || previous.len() != expected || previous.len() != next.len() {
        return None;
    }
    if previous == next {
        return Some(ScrollMatch { offset: 0, top_trim: 0, bottom_trim: 0 });
    }

    let xs = scroll_sample_xs(w);
    let (top_trim, bottom_trim, mid_h) = trim_stationary_bands(w, h, previous, next);
    let prev_blk = build_block_luma_strip(previous, w, &xs, top_trim, bottom_trim, h);
    let next_blk = build_block_luma_strip(next, w, &xs, top_trim, bottom_trim, h);
    let view = ScrollView { w, top_trim, bottom_trim, mid_h, previous, next, prev_blk: &prev_blk, next_blk: &next_blk };

    // 바닥 도달 선검사: 커서 깜빡임·재샘플링 잡음이 있어도 본문이 제자리면 정지(offset 0)로 본다.
    // 유텍스처 화면은 세부 점수까지 함께 확인해 주기 배수 이동(offset = n × 줄 높이)의 거짓 0 오인을 막는다.
    let (c0, b0, tex0) = eval_scroll_offset(&prev_blk, &next_blk, mid_h, 0, 128);
    let d0 = eval_detail_offset(&view, 0);
    let stationary = if tex0 {
        c0 >= 970 && b0 >= 970 && d0.score >= 960
    } else {
        b0 >= 970
    };
    if stationary {
        return Some(ScrollMatch { offset: 0, top_trim: 0, bottom_trim: 0 });
    }

    let min_overlap = (mid_h / 4).max(28);
    if mid_h <= min_overlap {
        return None;
    }
    let max_offset = mid_h - min_overlap;

    // 1단계: 32개 대표 열 × 4행 박스 합 CCC로 4 px 간격 거친 탐색 → 상위 시드 ±5 블록 정밀 평가(+ 힌트 구간)
    const COARSE_CH: usize = SCROLL_COLS;
    const BOX_H: usize = 4;
    let box_rows = mid_h - BOX_H + 1;
    let build_boxes = |blk: &[u8]| -> Vec<u16> {
        let mut boxes = vec![0u16; box_rows * COARSE_CH];
        let mut acc = [0u16; COARSE_CH];
        for y in 0..BOX_H {
            for ci in 0..COARSE_CH {
                acc[ci] += u16::from(blk[y * SCROLL_COLS + ci]);
            }
        }
        boxes[..COARSE_CH].copy_from_slice(&acc);
        for y in 1..box_rows {
            let add = &blk[(y + BOX_H - 1) * SCROLL_COLS..];
            let sub = &blk[(y - 1) * SCROLL_COLS..];
            for ci in 0..COARSE_CH {
                acc[ci] = acc[ci] + u16::from(add[ci]) - u16::from(sub[ci]);
            }
            boxes[y * COARSE_CH..(y + 1) * COARSE_CH].copy_from_slice(&acc);
        }
        boxes
    };
    let prev_box = build_boxes(&prev_blk);
    let next_box = build_boxes(&next_blk);

    let coarse_ccc = |offset: usize| -> usize {
        let box_overlap = (mid_h - offset).saturating_sub(BOX_H - 1);
        if box_overlap == 0 {
            return 0;
        }
        let samples = box_overlap.min(48);
        let mut sa = 0i64;
        let mut sb = 0i64;
        let mut saa = 0i64;
        let mut sbb = 0i64;
        let mut sab = 0i64;
        for s in 0..samples {
            let y = (2 * s + 1) * box_overlap / (2 * samples);
            let p_row = &prev_box[(y + offset) * COARSE_CH..(y + offset + 1) * COARSE_CH];
            let n_row = &next_box[y * COARSE_CH..(y + 1) * COARSE_CH];
            for ci in 0..COARSE_CH {
                let a = i64::from(p_row[ci]);
                let b = i64::from(n_row[ci]);
                sa += a;
                sb += b;
                saa += a * a;
                sbb += b * b;
                sab += a * b;
            }
        }
        let count = (samples * COARSE_CH) as i128;
        ccc_from_sums(count, i128::from(sa), i128::from(sb), i128::from(saa), i128::from(sbb), i128::from(sab), 4 * (BOX_H * BOX_H) as i128).0
    };

    let mut coarse: Vec<(usize, usize)> = (0..=max_offset).step_by(4).map(|o| (o, coarse_ccc(o))).collect();
    if max_offset % 4 != 0 {
        coarse.push((max_offset, coarse_ccc(max_offset)));
    }
    coarse.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let radius = (mid_h / 64).clamp(4, 12);
    let seed_sep = radius.saturating_sub(4).max(6);
    let mut seeds: Vec<usize> = Vec::with_capacity(COARSE_SEEDS);
    for (o, sc) in coarse {
        if sc == 0 || (seeds.len() >= 8 && sc < 300) {
            break;
        }
        if seeds.iter().all(|&s| s.abs_diff(o) >= seed_sep) {
            seeds.push(o);
            if seeds.len() == COARSE_SEEDS {
                break;
            }
        }
    }

    let mut blk_scores = vec![None; max_offset + 1];
    blk_scores[0] = Some(c0);
    let mut ensure_score = |o: usize| {
        if blk_scores[o].is_none() {
            blk_scores[o] = Some(eval_scroll_offset(&prev_blk, &next_blk, mid_h, o, 128).0);
        }
    };
    for c in seeds {
        let lo = c.saturating_sub(5).max(1);
        let hi = (c + 5).min(max_offset);
        for o in lo..=hi {
            ensure_score(o);
        }
    }
    if let Some(hint) = step_hint.filter(|&h| h > 0) {
        let hint = hint as usize;
        let margin = (hint * 15 / 100).max(6);
        let h_lo = hint.saturating_sub(margin).max(1);
        let h_hi = (hint + margin).min(max_offset);
        for o in h_lo..=h_hi {
            ensure_score(o);
        }
    }

    select_scroll_match_from_blk(&view, &mut blk_scores, (d0.score + c0) / 2, radius, step_hint, max_offset)
}

/// `vertical_scroll_match`가 찾은 이동량·고정 띠 정보로 `stitched` 아래에 `next`의 새 영역을 이어 붙인다.
/// 반환값은 이어 붙인 뒤 총 높이(px).
pub fn stitch_vertical_scroll(stitched: &mut Vec<u8>, w: u32, h: u32, next: &[u8], m: ScrollMatch) -> u32 {
    let stride = w as usize * 4;
    if stride == 0 {
        return 0;
    }
    if m.offset == 0 {
        return (stitched.len() / stride) as u32;
    }
    let top = m.top_trim as usize;
    let bottom = m.bottom_trim as usize;
    let mid_h = (h as usize).saturating_sub(top + bottom);
    let offset = m.offset as usize;
    if offset >= mid_h || next.len() < (h as usize) * stride {
        return (stitched.len() / stride) as u32;
    }
    // 겹친 부분 가운데에서 이어 붙이면 이전 프레임 아래·다음 프레임 위의 고정 요소가 덜 남고,
    // 상단·하단 고정 띠는 각각 첫 프레임·마지막 프레임에만 한 번씩 남는다.
    let overlap = mid_h - offset;
    let seam = overlap / 2;
    let drop_rows = bottom + (overlap - seam);
    let drop_bytes = (drop_rows * stride).min(stitched.len());
    stitched.truncate(stitched.len() - drop_bytes);
    stitched.extend_from_slice(&next[(top + seam) * stride..(h as usize) * stride]);
    (stitched.len() / stride) as u32
}

#[cfg(test)]
mod custom_capture_tests {
    use super::*;

    /// 2단계 탐색 검증용 전수 탐색 기준 구현.
    fn brute_force_scroll_match(w: u32, h: u32, previous: &[u8], next: &[u8]) -> Option<ScrollMatch> {
        let (w, h) = (w as usize, h as usize);
        if w < 8 || h < 32 || previous.len() != w * h * 4 || previous.len() != next.len() {
            return None;
        }
        if previous == next {
            return Some(ScrollMatch { offset: 0, top_trim: 0, bottom_trim: 0 });
        }
        let xs = scroll_sample_xs(w);
        let (top_trim, bottom_trim, mid_h) = trim_stationary_bands(w, h, previous, next);
        let prev_blk = build_block_luma_strip(previous, w, &xs, top_trim, bottom_trim, h);
        let next_blk = build_block_luma_strip(next, w, &xs, top_trim, bottom_trim, h);
        let view = ScrollView { w, top_trim, bottom_trim, mid_h, previous, next, prev_blk: &prev_blk, next_blk: &next_blk };

        let (c0, b0, tex0) = eval_scroll_offset(&prev_blk, &next_blk, mid_h, 0, 128);
        let d0 = eval_detail_offset(&view, 0);
        let stationary = if tex0 {
            c0 >= 970 && b0 >= 970 && d0.score >= 960
        } else {
            b0 >= 970
        };
        if stationary {
            return Some(ScrollMatch { offset: 0, top_trim: 0, bottom_trim: 0 });
        }

        let min_overlap = (mid_h / 4).max(28);
        if mid_h <= min_overlap {
            return None;
        }
        let max_offset = mid_h - min_overlap;
        let mut blk_scores: Vec<Option<usize>> = (0..=max_offset)
            .map(|o| Some(if o == 0 { c0 } else { eval_scroll_offset(&prev_blk, &next_blk, mid_h, o, 128).0 }))
            .collect();
        let radius = (mid_h / 64).clamp(4, 12);
        select_scroll_match_from_blk(&view, &mut blk_scores, (d0.score + c0) / 2, radius, None, max_offset)
    }

    fn random_rows(w: u32, total_h: u32, seed: u64) -> Vec<u8> {
        (0..total_h)
            .flat_map(|y| {
                (0..w).flat_map(move |x| {
                    let h = ((u64::from(y) + seed).wrapping_mul(6364136223846793005) ^ u64::from(x).wrapping_mul(1442695040888963407)).rotate_left(x % 29);
                    let b = h.to_le_bytes();
                    [b[0], b[1], b[2], 255]
                })
            })
            .collect()
    }

    fn slice_rows(img: &[u8], w: u32, y0: u32, h: u32) -> Vec<u8> {
        let stride = w as usize * 4;
        img[y0 as usize * stride..(y0 + h) as usize * stride].to_vec()
    }

    #[test]
    fn polygon_clears_bgra_outside_the_path() {
        let rect = PhysRect::new(-12, 40, 5, 5);
        let mut pixels = vec![255; 5 * 5 * 4];
        mask_polygon(
            &mut pixels,
            rect,
            &[PhysPoint { x: -12, y: 40 }, PhysPoint { x: -8, y: 40 }, PhysPoint { x: -12, y: 44 }],
        );
        assert_eq!(&pixels[..4], &[255; 4]);
        assert_eq!(&pixels[(2 * 5 + 3) * 4..(2 * 5 + 4) * 4], &[0; 4]);
    }

    #[test]
    fn vertical_scroll_finds_unique_overlap_and_rejects_unrelated_frames() {
        let (w, h) = (72, 120);
        let frame = |start: u32, salt: u32| -> Vec<u8> {
            (start..start + h)
                .flat_map(|y| (0..w).flat_map(move |x| {
                    let row = y.wrapping_add(salt).wrapping_mul(2_654_435_761);
                    let value = (row.rotate_left(x % 16) ^ x.wrapping_mul(131)).to_le_bytes();
                    [value[0], value[1], value[2], 255]
                }))
                .collect()
        };
        let first = frame(0, 0);
        assert_eq!(vertical_scroll_offset(w, h, &first, &first), Some(0));
        assert_eq!(vertical_scroll_offset(w, h, &first, &frame(51, 0)), Some(51));
        assert_eq!(vertical_scroll_offset(w, h, &first, &frame(110, 0)), None);
        assert_eq!(vertical_scroll_offset(w, h, &first, &frame(0, 1000)), None);
    }

    #[test]
    fn vertical_scroll_ignores_neighbouring_offsets_as_runner_up() {
        // 행 두 줄씩 같은 무늬(큰 글씨·2× 화면처럼 이웃 오프셋이 거의 같은 점수) — 이웃을 2등으로 세면 거부된다
        let (w, h) = (72, 240);
        let frame = |start: u32| -> Vec<u8> {
            (start..start + h)
                .flat_map(|y| (0..w).flat_map(move |x| {
                    let row = (y / 2).wrapping_mul(2_654_435_761);
                    let value = (row.rotate_left(x % 16) ^ x.wrapping_mul(131)).to_le_bytes();
                    [value[0], value[1], value[2], 255]
                }))
                .collect()
        };
        assert_eq!(vertical_scroll_offset(w, h, &frame(0), &frame(64)), Some(64));
    }

    #[test]
    fn n단계_이어_붙인_결과가_원본_긴_이미지와_바이트_단위로_같다() {
        let (w, view_h) = (96, 220);
        let offsets = [0u32, 43, 96, 151, 200, 273];
        let total_h = offsets.last().unwrap() + view_h;
        let master = random_rows(w, total_h, 777);

        let mut stitched = slice_rows(&master, w, offsets[0], view_h);
        let mut prev = stitched.clone();
        for &y in &offsets[1..] {
            let next = slice_rows(&master, w, y, view_h);
            let m = vertical_scroll_match(w, view_h, &prev, &next).expect("단계 일치");
            let expected_offset = y - (y - m.offset);
            let _ = expected_offset;
            stitch_vertical_scroll(&mut stitched, w, view_h, &next, m);
            prev = next;
        }
        assert_eq!(stitched.len(), master.len());
        assert_eq!(stitched, master);
    }

    #[test]
    fn 고정_헤더와_푸터가_있어도_겹침을_찾고_반복_없이_이어_붙인다() {
        let (w, view_h) = (120, 260);
        let header_h = 36u32;
        let footer_h = 28u32;
        let mid_h = view_h - header_h - footer_h;
        let header = random_rows(w, header_h, 11);
        let footer = random_rows(w, footer_h, 99);
        let content_offsets = [0u32, 57, 118, 179];
        let content_total = content_offsets.last().unwrap() + mid_h;
        let content = random_rows(w, content_total, 42);

        let make_frame = |y: u32| -> Vec<u8> {
            let mut f = Vec::with_capacity((w * view_h * 4) as usize);
            f.extend_from_slice(&header);
            f.extend_from_slice(&slice_rows(&content, w, y, mid_h));
            f.extend_from_slice(&footer);
            f
        };

        let mut stitched = make_frame(content_offsets[0]);
        let mut prev = stitched.clone();
        for (&prev_y, &next_y) in content_offsets.iter().zip(&content_offsets[1..]) {
            let next = make_frame(next_y);
            let m = vertical_scroll_match(w, view_h, &prev, &next).expect("고정 띠 제외 매칭");
            assert_eq!(m, ScrollMatch { offset: next_y - prev_y, top_trim: header_h, bottom_trim: footer_h });
            stitch_vertical_scroll(&mut stitched, w, view_h, &next, m);
            prev = next;
        }

        let mut expected = Vec::new();
        expected.extend_from_slice(&header);
        expected.extend_from_slice(&content);
        expected.extend_from_slice(&footer);
        assert_eq!(stitched, expected, "상단 헤더 1회 + 본문 + 하단 푸터 1회만 남아야 한다");
    }

    #[test]
    fn 커서_깜빡임이나_시계_같은_작은_변화가_있어도_바닥_도달로_끝낸다() {
        let (w, h) = (160, 320);
        let prev = random_rows(w, h, 313);
        let mut next = prev.clone();
        // 가로 약 1.2% 영역(2×8 px 커서 깜빡임)만 반전
        for y in 40..48 {
            for x in 20..22 {
                let i = ((y * w + x) * 4) as usize;
                next[i] ^= 0xFF;
                next[i + 1] ^= 0xFF;
                next[i + 2] ^= 0xFF;
            }
        }
        assert_eq!(vertical_scroll_offset(w, h, &prev, &next), Some(0));
    }

    #[test]
    fn 이단계_거친_정밀_탐색_결과가_전수_탐색과_같고_고해상도에서도_빠르다() {
        // 1) 일반 무작위(홀수/짝수 오프셋)
        let master = random_rows(120, 400, 5);
        for off in [29u32, 64, 97, 133] {
            let a = slice_rows(&master, 120, 0, 200);
            let b = slice_rows(&master, 120, off, 200);
            assert_eq!(vertical_scroll_match(120, 200, &a, &b), brute_force_scroll_match(120, 200, &a, &b));
        }

        // 2) 2배 HiDPI 스타일(2행씩 같음)
        let hidpi: Vec<u8> = (0..400u32)
            .flat_map(|y| (0..80u32).flat_map(move |x| {
                let row = (y / 2).wrapping_mul(2_654_435_761);
                let v = (row.rotate_left(x % 16) ^ x.wrapping_mul(131)).to_le_bytes();
                [v[0], v[1], v[2], 255]
            }))
            .collect();
        let a = slice_rows(&hidpi, 80, 0, 240);
        let b = slice_rows(&hidpi, 80, 67, 240);
        assert_eq!(vertical_scroll_match(80, 240, &a, &b), brute_force_scroll_match(80, 240, &a, &b));

        // 3) 주기적 반복(모호해서 거부되어야 함: 0..40만 다르고 40..240은 주기 40 반복 → offset 40·80 모두 1000점)
        let period = 40u32;
        let rep_pat = random_rows(80, period, 88);
        let mut rep_full = random_rows(80, period, 123);
        for _ in 0..9 {
            rep_full.extend_from_slice(&rep_pat);
        }
        let a = slice_rows(&rep_full, 80, 0, 200);
        let b = slice_rows(&rep_full, 80, 40, 200);
        assert_eq!(vertical_scroll_match(80, 200, &a, &b), None);
        assert_eq!(brute_force_scroll_match(80, 200, &a, &b), None);

        // 4) h=2000 물리 px 대용량 프레임에서 전수 탐색과 동일 결과
        let big = random_rows(400, 2600, 999);
        let a = slice_rows(&big, 400, 0, 2000);
        let b = slice_rows(&big, 400, 543, 2000);
        let m = vertical_scroll_match(400, 2000, &a, &b);
        assert_eq!(m, brute_force_scroll_match(400, 2000, &a, &b));
        assert_eq!(m.map(|x| x.offset), Some(543));
    }

    fn text_like_document(w: u32, total_h: u32, pitch: u32, identical_body: bool) -> Vec<u8> {
        let mut buf = vec![248u8; (w * total_h * 4) as usize];
        for i in (3..buf.len()).step_by(4) {
            buf[i] = 255;
        }
        let lines = total_h / pitch;
        for line in 0..lines {
            let y0 = line * pitch + 5;
            if y0 + 16 >= total_h {
                break;
            }
            for x in 12..w.saturating_sub(40) {
                let is_num = x < 40;
                if !is_num && x < 48 {
                    continue;
                }
                let seed = if is_num || !identical_body { line.wrapping_add(100) } else { 777 };
                let hv = (seed.wrapping_mul(2_654_435_761) ^ (x / 2).wrapping_mul(2_246_822_519)) & 0xFF;
                let glyph_on = if identical_body && !is_num { (x / 6) % 2 == 0 } else { hv < 105 };
                if glyph_on {
                    let shade = (28 + (hv % 40)) as u8;
                    for dy in 0..16 {
                        let idx = (((y0 + dy) * w + x) * 4) as usize;
                        buf[idx] = shade;
                        buf[idx + 1] = shade;
                        buf[idx + 2] = shade;
                    }
                }
            }
        }
        buf
    }

    fn resample_half_px_blur_noise(buf: &[u8], w: u32, h: u32, seed: u64) -> Vec<u8> {
        let (wu, hu) = (w as usize, h as usize);
        let mut out = vec![255u8; buf.len()];
        for y in 0..hu {
            let ym = y.saturating_sub(1);
            let yp = (y + 1).min(hu - 1);
            for x in 0..wu {
                let xr = (x + 1).min(wu - 1);
                let i0 = (y * wu + x) * 4;
                let ir = (y * wu + xr) * 4;
                let iu = (ym * wu + x) * 4;
                let id = (yp * wu + x) * 4;
                let mut hval = ((y as u64) + seed).wrapping_mul(6_364_136_223_846_793_005)
                    ^ (x as u64).wrapping_mul(1_442_695_040_888_963_407);
                hval ^= hval >> 33;
                let jitter = (hval % 81) as i32 - 40; // ±40 가장자리 안티앨리어싱 잡음
                for c in 0..3 {
                    // 수평 0.5 px 위상 이동 + 대칭 수직 가벼운 블러 [1, 2, 1]
                    let h0 = (i32::from(buf[i0 + c]) + i32::from(buf[ir + c])) / 2;
                    let hu0 = (i32::from(buf[iu + c]) + i32::from(buf[(ym * wu + xr) * 4 + c])) / 2;
                    let hd0 = (i32::from(buf[id + c]) + i32::from(buf[(yp * wu + xr) * 4 + c])) / 2;
                    let mut v = (hu0 + 2 * h0 + hd0) / 4;
                    let grad = (i32::from(buf[i0 + c]) - i32::from(buf[ir + c])).abs()
                        + (i32::from(buf[i0 + c]) - i32::from(buf[id + c])).abs();
                    if grad > 25 {
                        v = (v + jitter).clamp(0, 255);
                    }
                    out[i0 + c] = v as u8;
                }
            }
        }
        out
    }

    #[test]
    fn 반픽셀_재샘플링_블러와_가장자리_잡음에서도_정확한_오프셋을_찾는다() {
        let (w, h) = (360, 500);
        let doc = text_like_document(w, 900, 28, false);
        let prev = slice_rows(&doc, w, 0, h);
        let next = resample_half_px_blur_noise(&slice_rows(&doc, w, 144, h), w, h, 17);

        let no_hint = vertical_scroll_match_with_hint(w, h, &prev, &next, None).expect("재샘플링 잡음에서 힌트 없이 매칭");
        assert_eq!(no_hint.offset, 144);
        let with_hint = vertical_scroll_match_with_hint(w, h, &prev, &next, Some(144)).expect("힌트 포함 매칭");
        assert_eq!(with_hint.offset, 144);
    }

    #[test]
    fn 줄_주기_문서에서_이동량_힌트로_오접합을_막고_바닥_직전_짧은_이동도_허용한다() {
        let (w, h) = (400, 520);
        let doc = text_like_document(w, 900, 28, true);
        let prev = slice_rows(&doc, w, 0, h);
        let next_144 = resample_half_px_blur_noise(&slice_rows(&doc, w, 144, h), w, h, 31);

        // 1) 본문이 줄마다 같고 줄 번호 영역만 달라서 힌트 없이는 주기 오프셋끼리 모호 → 거부(오접합 방지)
        assert_eq!(vertical_scroll_match_with_hint(w, h, &prev, &next_144, None), None);
        // 2) 예상 이동량 힌트(144)가 있으면 144 ± 15% 구간에서 정확히 144 채택
        let m = vertical_scroll_match_with_hint(w, h, &prev, &next_144, Some(144)).expect("힌트로 주기 문서 오프셋 확정");
        assert_eq!(m.offset, 144);

        // 3) 바닥 직전 짧은 이동(50 px)은 힌트(144) 구간 밖이지만 압도적 1등(엄격 기준)이므로 정상 채택
        let doc_unique = text_like_document(w, 900, 28, false);
        let prev_u = slice_rows(&doc_unique, w, 0, h);
        let next_50 = slice_rows(&doc_unique, w, 50, h);
        let short = vertical_scroll_match_with_hint(w, h, &prev_u, &next_50, Some(144)).expect("바닥 직전 짧은 이동 허용");
        assert_eq!(short.offset, 50);

        // 4) 전역 밝기만 크게 어두워진(-60) 가짜 프레임은 CCC 불일치로 거부
        let mut darkened = slice_rows(&doc_unique, w, 144, h);
        for px in darkened.chunks_exact_mut(4) {
            px[0] = px[0].saturating_sub(60);
            px[1] = px[1].saturating_sub(60);
            px[2] = px[2].saturating_sub(60);
        }
        assert_eq!(vertical_scroll_match_with_hint(w, h, &prev_u, &darkened, Some(144)), None);
    }

    #[test]
    fn 흰_여백_줄간격_에일리어싱에서도_가짜_오프셋에_속지_않는다() {
        // 실기 TextEdit(26 px 줄 간격, h=1711, offset=144)과 같은 주기 조건에서 흰 여백 에일리어싱 역전 방지 확인
        let (w, h) = (400, 1711);
        let doc = text_like_document(w, 2200, 26, false);
        let prev = slice_rows(&doc, w, 0, h);
        let next = resample_half_px_blur_noise(&slice_rows(&doc, w, 144, h), w, h, 99);
        let matched = vertical_scroll_match_with_hint(w, h, &prev, &next, None).expect("26px 주기 문서 144 매칭");
        assert_eq!(matched.offset, 144);
    }

    fn notepad_periodic_document(w: u32, total_h: u32, pitch: u32) -> Vec<u8> {
        let mut buf = vec![248u8; (w * total_h * 4) as usize];
        for i in (3..buf.len()).step_by(4) {
            buf[i] = 255;
        }
        let unique_ranges = [(56, 136), (240, 300), (470, 530)];
        for line in 0..total_h / pitch {
            let y0 = line * pitch + 9;
            if y0 + 20 >= total_h {
                break;
            }
            for x in 24..w.saturating_sub(24).min(540) {
                let is_unique = unique_ranges.iter().any(|&(a, b)| (a..b).contains(&x));
                let seed = if is_unique { line.wrapping_add(1000) } else { 777 };
                for dy in 0..20u32 {
                    let mut hv = seed.wrapping_mul(2_654_435_761) ^ (x / 2).wrapping_mul(2_246_822_519) ^ (dy / 2).wrapping_mul(3_266_489_917);
                    hv = (hv ^ (hv >> 16)).wrapping_mul(0x045d_9f3b);
                    if ((hv >> 16) & 0xFF) < 95 {
                        let idx = (((y0 + dy) * w + x) * 4) as usize;
                        buf[idx] = 32;
                        buf[idx + 1] = 32;
                        buf[idx + 2] = 32;
                    }
                }
            }
        }
        buf
    }

    fn light_resample_noise(buf: &[u8], w: u32, h: u32, seed: u64) -> Vec<u8> {
        let (wu, hu) = (w as usize, h as usize);
        let mut out = vec![255u8; buf.len()];
        for y in 0..hu {
            for x in 0..wu {
                let xr = (x + 1).min(wu - 1);
                let i0 = (y * wu + x) * 4;
                let ir = (y * wu + xr) * 4;
                let mut hv = ((y as u64) + seed).wrapping_mul(6_364_136_223_846_793_005)
                    ^ (x as u64).wrapping_mul(1_442_695_040_888_963_407);
                hv ^= hv >> 33;
                let jitter = (hv % 25) as i32 - 12;
                for c in 0..3 {
                    let mut v = (3 * i32::from(buf[i0 + c]) + i32::from(buf[ir + c])) / 4;
                    if (i32::from(buf[i0 + c]) - i32::from(buf[ir + c])).abs() > 20 {
                        v = (v + jitter).clamp(0, 255);
                    }
                    out[i0 + c] = v as u8;
                }
            }
        }
        out
    }

    #[test]
    fn 주기_문서에서_힌트_없이_정확한_이동량을_찾고_배경_행을_고정_띠로_오인하지_않는다() {
        let (w, h, pitch) = (800, 1200, 38);
        let doc = notepad_periodic_document(w, 2200, pitch);
        let prev = slice_rows(&doc, w, 0, h);

        for d in [114u32, 200, 780] {
            let exact = slice_rows(&doc, w, d, h);
            let m_exact = vertical_scroll_match(w, h, &prev, &exact).expect("주기 문서 원본 매칭");
            assert_eq!(m_exact, ScrollMatch { offset: d, top_trim: 0, bottom_trim: 0 });

            let noisy = light_resample_noise(&exact, w, h, u64::from(d) + 7);
            let m_noisy = vertical_scroll_match(w, h, &prev, &noisy).expect("주기 문서 재샘플링 잡음 매칭");
            assert_eq!(m_noisy, ScrollMatch { offset: d, top_trim: 0, bottom_trim: 0 });
        }
    }

    #[test]
    fn 주기_문서_n단계_이어_붙이기가_오접합_없이_원본_긴_이미지와_같다() {
        let (w, view_h, pitch) = (800, 1200, 38);
        let positions = [0u32, 114, 228, 428, 542, 742];
        let total_h = positions.last().unwrap() + view_h;
        let master = notepad_periodic_document(w, total_h, pitch);

        let mut stitched = slice_rows(&master, w, positions[0], view_h);
        let mut prev = stitched.clone();
        for (&prev_y, &next_y) in positions.iter().zip(&positions[1..]) {
            let next = slice_rows(&master, w, next_y, view_h);
            let m = vertical_scroll_match(w, view_h, &prev, &next).expect("주기 문서 연속 단계 매칭");
            assert_eq!(m, ScrollMatch { offset: next_y - prev_y, top_trim: 0, bottom_trim: 0 });
            stitch_vertical_scroll(&mut stitched, w, view_h, &next, m);
            prev = next;
        }
        assert_eq!(stitched.len(), master.len());
        assert_eq!(stitched, master);
    }

    #[test]
    fn 균일한_배경_여백은_고정_띠로_잡지_않는다() {
        let (w, h) = (320, 440);
        let mut doc = vec![248u8; (w * 700 * 4) as usize];
        for i in (3..doc.len()).step_by(4) {
            doc[i] = 255;
        }
        // 상·하단 24 px 이상 빈 여백 + 왼쪽 1 px 창 테두리 선을 남겨도 고정 띠로 오인하지 않아야 한다.
        for y in 0..700 {
            let border = (y * w as usize) * 4;
            doc[border] = 180;
            doc[border + 1] = 180;
            doc[border + 2] = 180;
        }
        let body = random_rows(w - 32, 420, 55);
        for y in 0..420u32 {
            let src = &body[y as usize * (w as usize - 32) * 4..(y as usize + 1) * (w as usize - 32) * 4];
            let dst_off = ((y + 60) as usize * w as usize + 16) * 4;
            doc[dst_off..dst_off + src.len()].copy_from_slice(src);
        }
        let prev = slice_rows(&doc, w, 0, h);
        let next = slice_rows(&doc, w, 95, h);
        let m = vertical_scroll_match(w, h, &prev, &next).expect("균일 여백 프레임 매칭");
        assert_eq!(m, ScrollMatch { offset: 95, top_trim: 0, bottom_trim: 0 });
    }
}

/// 캡처 순간의 커서 모양(곧은 알파 BGRA)과 화면 위치(왼쪽 위, 물리 px).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CursorSprite {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub bgra: Vec<u8>,
}

/// 잘라 낸 이미지(`origin` = 그 범위의 왼쪽 위)에 커서를 알파 합성한다. 범위 밖 부분은 버린다.
pub fn composite_cursor(dst: &mut [u8], dw: u32, dh: u32, origin: (i32, i32), c: &CursorSprite) {
    if dw == 0 || dh == 0 || c.w == 0 || c.h == 0 {
        return;
    }
    let Some(dst_need) = (dw as usize).checked_mul(dh as usize).and_then(|px| px.checked_mul(4)) else {
        return;
    };
    let Some(src_need) = (c.w as usize).checked_mul(c.h as usize).and_then(|px| px.checked_mul(4)) else {
        return;
    };
    if dst.len() < dst_need || c.bgra.len() < src_need {
        return;
    }
    for cy in 0..c.h as i64 {
        let y = i64::from(c.y) + cy - i64::from(origin.1);
        if y < 0 || y >= i64::from(dh) {
            continue;
        }
        for cx in 0..c.w as i64 {
            let x = i64::from(c.x) + cx - i64::from(origin.0);
            if x < 0 || x >= i64::from(dw) {
                continue;
            }
            let s = (cy as usize * c.w as usize + cx as usize) * 4;
            let a = c.bgra[s + 3] as u32;
            if a == 0 {
                continue;
            }
            let d = (y as usize * dw as usize + x as usize) * 4;
            for k in 0..3 {
                dst[d + k] = ((c.bgra[s + k] as u32 * a + dst[d + k] as u32 * (255 - a)) / 255) as u8;
            }
            dst[d + 3] = 255;
        }
    }
}

/// 검은 바탕·흰 바탕에 같은 커서를 그린 두 장 → 곧은 알파 BGRA(투명도·그림자 살림).
pub fn alpha_from_two(black: &[u8], white: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; black.len()];
    for ((o, b), w) in out.chunks_exact_mut(4).zip(black.chunks_exact(4)).zip(white.chunks_exact(4)) {
        // 바탕 차이만큼 투명: alpha = 255 - (흰 - 검) (채널 평균)
        let diff = (0..3).map(|k| w[k] as i32 - b[k] as i32).sum::<i32>() / 3;
        let a = (255 - diff).clamp(0, 255) as u32;
        for k in 0..3 {
            // a = 0이면 None → 색 0 그대로(완전 투명)
            if let Some(v) = (b[k] as u32 * 255 + a / 2).checked_div(a) {
                o[k] = v.min(255) as u8;
            }
        }
        o[3] = a as u8;
    }
    out
}

/// 상자 필터로 `max_w×max_h` 안에 들어가게 줄인다(키우지는 않음).
pub fn thumbnail(w: u32, h: u32, bgra: &[u8], max_w: u32, max_h: u32) -> (u32, u32, Vec<u8>) {
    #[cfg(feature = "capture-metrics")]
    capture_metrics::visit(bgra.len());
    if w == 0 || h == 0 || max_w == 0 || max_h == 0 {
        return (0, 0, Vec::new());
    }
    let Some(src_bytes) = (w as usize).checked_mul(h as usize).and_then(|px| px.checked_mul(4)) else {
        return (0, 0, Vec::new());
    };
    if bgra.len() < src_bytes {
        return (0, 0, Vec::new());
    }
    let s = (max_w as f64 / w as f64).min(max_h as f64 / h as f64).min(1.0);
    let (tw, th) = (((w as f64 * s).round() as u32).max(1), ((h as f64 * s).round() as u32).max(1));
    let Some(dst_bytes) = (tw as usize).checked_mul(th as usize).and_then(|px| px.checked_mul(4)) else {
        return (0, 0, Vec::new());
    };
    let mut out = vec![0u8; dst_bytes];
    // 여러 행을 줄일 때에는 연속된 메모리에서 열 합을 먼저 구한다.
    // 한 열이 u16에 들어가는 범위이며, 채널 평균은 마지막에 한 번만 나눈다.
    let max_rows = h.div_ceil(th);
    let max_area = u64::from(max_rows) * u64::from(w.div_ceil(tw));
    if h / th >= 2 && max_rows <= u32::from(u16::MAX) / 255 && max_area <= u64::from(u32::MAX / 255)
    {
        let stride = w as usize * 4;
        let columns: Vec<_> = (0..tw as usize)
            .map(|x| {
                (
                    x * w as usize / tw as usize,
                    (x + 1) * w as usize / tw as usize,
                )
            })
            .collect();
        let mut sums = vec![0u16; stride];
        for (ty, dest) in out.chunks_exact_mut(tw as usize * 4).enumerate() {
            let top = ty * h as usize / th as usize;
            let bottom = (ty + 1) * h as usize / th as usize;
            sums.fill(0);
            for row in bgra[top * stride..bottom * stride].chunks_exact(stride) {
                for (sum, &channel) in sums.iter_mut().zip(row) {
                    *sum += u16::from(channel);
                }
            }
            for (&(left, right), pixel) in columns.iter().zip(dest.chunks_exact_mut(4)) {
                let mut total = [0u32; 4];
                for column in sums[left * 4..right * 4].chunks_exact(4) {
                    for (channel, &value) in total.iter_mut().zip(column) {
                        *channel += u32::from(value);
                    }
                }
                let count = ((bottom - top) * (right - left)) as u32;
                for (channel, sum) in pixel.iter_mut().zip(total) {
                    *channel = (sum / count) as u8;
                }
            }
        }
        return (tw, th, out);
    }
    for ty in 0..th {
        let y0 = (u64::from(ty) * u64::from(h) / u64::from(th)) as usize;
        let y1 = ((u64::from(ty) + 1) * u64::from(h) / u64::from(th)).max(y0 as u64 + 1) as usize;
        let y_end = y1.min(h as usize);
        for tx in 0..tw {
            let x0 = (u64::from(tx) * u64::from(w) / u64::from(tw)) as usize;
            let x1 = ((u64::from(tx) + 1) * u64::from(w) / u64::from(tw)).max(x0 as u64 + 1) as usize;
            let x_end = x1.min(w as usize);
            let mut acc = [0u32; 4];
            let mut n = 0u32;
            if x0 < x_end {
                for y in y0..y_end {
                    let row = &bgra[(y * w as usize + x0) * 4..(y * w as usize + x_end) * 4];
                    for px in row.chunks_exact(4) {
                        acc[0] += px[0] as u32;
                        acc[1] += px[1] as u32;
                        acc[2] += px[2] as u32;
                        acc[3] += px[3] as u32;
                    }
                    n += (x_end - x0) as u32;
                }
            }
            let d = n.max(1);
            let o = (ty as usize * tw as usize + tx as usize) * 4;
            out[o] = (acc[0] / d) as u8;
            out[o + 1] = (acc[1] / d) as u8;
            out[o + 2] = (acc[2] / d) as u8;
            out[o + 3] = (acc[3] / d) as u8;
        }
    }
    (tw, th, out)
}

#[inline]
fn close_bgra(px: &[u8], base_b: i32, base_g: i32, base_r: i32) -> bool {
    (px[0] as i32 - base_b).abs() <= 6
        && (px[1] as i32 - base_g).abs() <= 6
        && (px[2] as i32 - base_r).abs() <= 6
}

/// 단일 패스 BGRA 스캔 결과: 단색 대표 RGB(`uniform_color` 기준)와 투명 픽셀 포함 여부(`a < 255`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImageScan {
    pub uniform_rgb: Option<[u8; 3]>,
    pub has_alpha: bool,
}

/// 단일 패스로 단색 여부와 투명 픽셀 존재 여부를 함께 판정한다.
/// 비단색(`!is_uniform`)과 투명도 존재(`has_alpha`)가 모두 확정되는 즉시 조기 종료(`break`)한다.
pub fn scan_bgra(w: u32, h: u32, bgra: &[u8]) -> ImageScan {
    #[cfg(feature = "capture-metrics")]
    capture_metrics::visit(bgra.len());
    let Some(total) = (w as usize).checked_mul(h as usize) else {
        return ImageScan {
            uniform_rgb: None,
            has_alpha: contains_transparency(bgra),
        };
    };
    let Some(need) = total.checked_mul(4) else {
        return ImageScan {
            uniform_rgb: None,
            has_alpha: contains_transparency(bgra),
        };
    };
    if total == 0 || bgra.len() < need {
        return ImageScan {
            uniform_rgb: None,
            has_alpha: contains_transparency(bgra),
        };
    }
    let pixels = &bgra[..need];
    let step = (total / 200_000).max(1);
    let total_samples = (total - 1) / step + 1;
    let min_same = total_samples as f64 * 0.92;
    let mid = (total / 2) * 4;
    let (base_b, base_g, base_r) = (pixels[mid] as i32, pixels[mid + 1] as i32, pixels[mid + 2] as i32);

    let mut is_uniform = true;
    let mut has_alpha = false;
    let mut mismatches = 0usize;

    if step == 1 {
        for (idx, px) in pixels.chunks_exact(4).enumerate() {
            if px[3] < 255 {
                has_alpha = true;
            }
            if is_uniform && !close_bgra(px, base_b, base_g, base_r) {
                mismatches += 1;
                if ((total_samples - mismatches) as f64) < min_same {
                    is_uniform = false;
                }
            }
            if !is_uniform && has_alpha {
                break;
            }
            if !is_uniform {
                has_alpha = contains_transparency(&pixels[(idx + 1) * 4..]);
                break;
            }
        }
    } else {
        let stride_bytes = step * 4;
        let mut off = 0usize;
        while off < need {
            let end = (off + stride_bytes).min(need);
            if is_uniform && !close_bgra(&pixels[off..off + 4], base_b, base_g, base_r) {
                mismatches += 1;
                if ((total_samples - mismatches) as f64) < min_same {
                    is_uniform = false;
                }
            }
            if !has_alpha && contains_transparency(&pixels[off..end]) {
                has_alpha = true;
            }
            if !is_uniform && has_alpha {
                break;
            }
            if !is_uniform {
                if end < need {
                    has_alpha = contains_transparency(&pixels[end..]);
                }
                break;
            }
            off = end;
        }
    }

    if !has_alpha && bgra.len() > need {
        has_alpha = contains_transparency(&bgra[need..]);
    }

    ImageScan {
        uniform_rgb: is_uniform.then_some([base_r as u8, base_g as u8, base_b as u8]),
        has_alpha,
    }
}

/// 92% 이상이 한 색(채널마다 ±6)이면 그 색(RGB). 큰 범위는 간격을 두고 본다(50 ms 예산 안).
pub fn uniform_color(w: u32, h: u32, bgra: &[u8]) -> Option<[u8; 3]> {
    let total = (w as usize).checked_mul(h as usize)?;
    let need = total.checked_mul(4)?;
    if total == 0 || bgra.len() < need {
        return None;
    }
    let pixels = &bgra[..need];
    let step = (total / 200_000).max(1);
    let total_samples = (total - 1) / step + 1;
    let min_same = total_samples as f64 * 0.92;
    let mid = (total / 2) * 4;
    let (base_b, base_g, base_r) = (pixels[mid] as i32, pixels[mid + 1] as i32, pixels[mid + 2] as i32);
    let mut mismatches = 0usize;
    let mut i = 0;
    while i < total {
        let off = i * 4;
        if !close_bgra(&pixels[off..off + 4], base_b, base_g, base_r) {
            mismatches += 1;
            if ((total_samples - mismatches) as f64) < min_same {
                return None;
            }
        }
        i += step;
    }
    Some([base_r as u8, base_g as u8, base_b as u8])
}

// ─────────────── 캡처 주석 합성(4.9, R-CAP-28 · B §2.1 "합성 결과 전달 계약") ───────────────

/// 모자이크 칸 크기 한도(물리 px). UI는 논리 6~24 px × 배율을 보낸다(사용자 결정 #1).
pub const MOSAIC_BLOCK_MIN: u32 = 1;
pub const MOSAIC_BLOCK_MAX: u32 = 256;

/// 모자이크 사각형 하나(결과 그림 기준 물리 px — 왼쪽 위 = 고른 범위의 왼쪽 위). 그림 밖 부분은 버린다.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MosaicRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// 칸 크기(물리 px). 칸 수 = ceil(w / block) — UI 미리보기(canvasRender.drawMosaic)와 같은 나눔
    pub block: u32,
}

/// 원본 BGRA에 모자이크(칸마다 평균색)를 적용한다(순수 함수). 칸 나눔은 사각형 왼쪽 위 기준이고,
/// 화소 x가 속한 칸 = floor((x − rect.x) × 칸 수 / rect.w)로 UI의 축소→계단 확대와 맞춘다.
/// 평균은 **원본**에서 잰다(겹친 모자이크끼리 서로를 다시 흐리지 않음 — 화면 미리보기와 같음).
/// 사각형 밖 화소는 바꾸지 않는다. 크기가 맞지 않는 버퍼는 그대로 둔다.
pub fn apply_mosaic(bgra: &mut [u8], w: u32, h: u32, rects: &[MosaicRect]) {
    let (width, height) = (w as usize, h as usize);
    let Some(image_pixels) = width.checked_mul(height) else {
        return;
    };
    if rects.is_empty() || image_pixels.checked_mul(4) != Some(bgra.len()) {
        return;
    }
    // 둘 이상이면 원본을 한 번 떠 둔다(하나면 읽고 나서 쓰므로 필요 없음)
    let source: Option<Vec<u8>> = (rects.len() > 1).then(|| bgra.to_vec());
    for r in rects {
        if r.w <= 0 || r.h <= 0 {
            continue;
        }
        let (rx, ry, rw, rh) = (r.x as i64, r.y as i64, r.w as i64, r.h as i64);
        let x0 = rx.max(0);
        let y0 = ry.max(0);
        let x1 = (rx + rw).min(i64::from(w));
        let y1 = (ry + rh).min(i64::from(h));
        if x1 <= x0 || y1 <= y0 {
            continue;
        }
        let block = i64::from(r.block.clamp(MOSAIC_BLOCK_MIN, MOSAIC_BLOCK_MAX));
        let cols = (rw + block - 1) / block;
        let rows = (rh + block - 1) / block;
        // 잘린 좌표의 오프셋과 칸 수는 모두 원본 변 길이(i32) 이하라서 곱은 i64에 들어간다.
        let col_of = |x: i64| ((x - rx) * cols / rw) as usize;
        let row_of = |y: i64| ((y - ry) * rows / rh) as usize;
        let (first_col, first_row) = (col_of(x0), row_of(y0));
        let clipped_cols = col_of(x1 - 1) - first_col + 1;
        let clipped_rows = row_of(y1 - 1) - first_row + 1;
        let Some(cells) = clipped_cols
            .checked_mul(clipped_rows)
            .filter(|&n| n <= image_pixels)
        else {
            continue;
        };
        let mut acc = Vec::new();
        if acc.try_reserve_exact(cells).is_err() {
            continue;
        }
        acc.resize(cells, [0u64; 5]);
        {
            let src: &[u8] = source.as_deref().unwrap_or(bgra);
            for y in y0..y1 {
                let row = (row_of(y) - first_row) * clipped_cols;
                let base = y as usize * width * 4;
                for x in x0..x1 {
                    let i = base + x as usize * 4;
                    let a = &mut acc[row + (col_of(x) - first_col)];
                    for (sum, &v) in a.iter_mut().zip(&src[i..i + 4]) {
                        *sum += u64::from(v);
                    }
                    a[4] += 1;
                }
            }
        }
        for y in y0..y1 {
            let row = (row_of(y) - first_row) * clipped_cols;
            let base = y as usize * width * 4;
            for x in x0..x1 {
                let a = &acc[row + (col_of(x) - first_col)];
                let n = a[4].max(1);
                let i = base + x as usize * 4;
                for (px, &sum) in bgra[i..i + 3].iter_mut().zip(&a[..3]) {
                    *px = ((sum + n / 2) / n) as u8;
                }
                bgra[i + 3] = 255;
            }
        }
    }
}

/// 투명 주석 층(곧은 알파 RGBA — 캔버스 `getImageData` 그대로)을 원본 BGRA 위에 source-over 합성한다(순수 함수).
/// 결과 알파는 255(R-OUT-3). 크기가 맞지 않으면 아무것도 하지 않는다.
pub fn composite_rgba_over_bgra(dst_bgra: &mut [u8], src_rgba: &[u8], w: u32, h: u32) {
    let n = w as u64 * h as u64 * 4;
    if dst_bgra.len() as u64 != n || src_rgba.len() as u64 != n {
        return;
    }
    for (d, s) in dst_bgra.chunks_exact_mut(4).zip(src_rgba.chunks_exact(4)) {
        let a = u32::from(s[3]);
        if a == 0 {
            continue;
        }
        // RGBA → BGRA
        let sc = [s[2], s[1], s[0]];
        if a == 255 {
            d[..3].copy_from_slice(&sc);
        } else {
            for (dc, &s) in d[..3].iter_mut().zip(&sc) {
                *dc = ((u32::from(s) * a + u32::from(*dc) * (255 - a) + 127) / 255) as u8;
            }
        }
        d[3] = 255;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: u32, h: u32, b: u8, g: u8, r: u8) -> Vec<u8> {
        (0..w * h).flat_map(|_| [b, g, r, 0]).collect()
    }

    #[test]
    fn 두_모니터에_걸친_범위를_한_장으로() {
        let left = solid(4, 4, 10, 20, 30);
        let right = solid(4, 4, 40, 50, 60);
        let frames = [
            FrameRef { bounds: PhysRect::new(0, 0, 4, 4), w: 4, h: 4, bgra: &left },
            FrameRef { bounds: PhysRect::new(4, 0, 4, 4), w: 4, h: 4, bgra: &right },
        ];
        let (w, h, out) = crop(&frames, PhysRect::new(2, 1, 4, 2));
        assert_eq!((w, h), (4, 2));
        assert_eq!(&out[0..4], &[10, 20, 30, 255], "왼쪽 모니터, 알파는 불투명으로");
        assert_eq!(&out[12..16], &[40, 50, 60, 255], "오른쪽 모니터");
        // 모니터 밖은 검정 불투명
        let (_, _, gap) = crop(&frames, PhysRect::new(6, 3, 4, 2));
        let i = (4 + 3) * 4; // 둘째 줄 넷째 칸 = (9,4), 두 모니터 밖
        assert_eq!(&gap[i..i + 4], &[0, 0, 0, 255]);
    }

    #[test]
    fn 겹친_모니터는_마지막_유효한_행을_쓰고_틈은_불투명하다() {
        let back = solid(3, 2, 10, 20, 30);
        // 앞쪽 프레임의 둘째 행은 전달되지 않았다.
        let front = solid(2, 1, 40, 50, 60);
        let frames = [
            FrameRef {
                bounds: PhysRect::new(-2, 0, 3, 2),
                w: 3,
                h: 2,
                bgra: &back,
            },
            FrameRef {
                bounds: PhysRect::new(-1, 0, 2, 2),
                w: 2,
                h: 2,
                bgra: &front,
            },
        ];
        let (_, _, pixels) = crop(&frames, PhysRect::new(-2, 0, 4, 2));
        let (a, b, gap) = ([10, 20, 30, 255], [40, 50, 60, 255], [0, 0, 0, 255]);
        assert_eq!(pixels, [a, b, b, gap, a, a, a, gap].concat());
    }

    #[test]
    fn 행을_묶어_줄인_썸네일은_모든_채널의_상자_평균과_같다() {
        for (w, h, max_w, max_h) in [(37, 23, 6, 4), (3, 514, 1, 2), (4, 516, 1, 2)] {
            let src: Vec<u8> = (0..w * h * 4).map(|i| (255 - i % 13) as u8).collect();
            let (tw, th, result) = thumbnail(w, h, &src, max_w, max_h);
            for y in 0..th {
                for x in 0..tw {
                    let mut sum = [0u64; 4];
                    let mut count = 0;
                    for sy in y * h / th..(y + 1) * h / th {
                        for sx in x * w / tw..(x + 1) * w / tw {
                            let i = ((sy * w + sx) * 4) as usize;
                            for c in 0..4 {
                                sum[c] += u64::from(src[i + c]);
                            }
                            count += 1;
                        }
                    }
                    let i = ((y * tw + x) * 4) as usize;
                    assert_eq!(result[i..i + 4], sum.map(|v| (v / count) as u8));
                }
            }
        }
    }

    #[test]
    fn 썸네일은_비율을_지키고_평균색() {
        let img = solid(400, 100, 0, 0, 200);
        let (w, h, t) = thumbnail(400, 100, &img, 120, 48);
        assert_eq!((w, h), (120, 30));
        assert_eq!(&t[0..3], &[0, 0, 200]);
        assert_eq!(thumbnail(10, 10, &solid(10, 10, 1, 1, 1), 120, 48).0, 10, "키우지 않는다");
    }

    #[test]
    fn 커서는_알파로_합성되고_범위_밖은_버린다() {
        // 검은 바탕 그림 [불투명 흰, 반투명 회색(= 128·128/255), 투명]
        let black = [255, 255, 255, 0, 64, 64, 64, 0, 0, 0, 0, 0];
        let white = [255, 255, 255, 0, 191, 191, 191, 0, 255, 255, 255, 0];
        let a = alpha_from_two(&black, &white);
        assert_eq!(a[3], 255);
        assert!((a[7] as i32 - 128).abs() <= 1);
        assert_eq!(a[11], 0);
        let sprite = CursorSprite { x: 9, y: 10, w: 3, h: 1, bgra: a };
        let mut dst = solid(4, 2, 0, 0, 0);
        composite_cursor(&mut dst, 4, 2, (8, 10), &sprite);
        assert_eq!(&dst[4..8], &[255, 255, 255, 255], "(9,10) → 범위 안 x=1");
        assert!(dst[8] > 50 && dst[8] < 80, "반투명은 섞임");
        assert_eq!(&dst[12..15], &[0, 0, 0], "투명은 그대로");
    }

    #[test]
    fn 단색_판정() {
        let mut img = solid(100, 100, 255, 255, 255);
        assert_eq!(uniform_color(100, 100, &img), Some([255, 255, 255]));
        for i in 0..1000 {
            img[i * 4] = 0; // 10%가 다른 색
        }
        assert_eq!(uniform_color(100, 100, &img), None);
    }

    /// (x, y) 화소 BGRA.
    fn at(img: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * w + x) * 4) as usize;
        [img[i], img[i + 1], img[i + 2], img[i + 3]]
    }

    /// 가로 줄무늬: x가 짝수면 검정, 홀수면 흰색(B=G=R).
    fn stripes(w: u32, h: u32) -> Vec<u8> {
        (0..w * h).flat_map(|i| if (i % w) % 2 == 0 { [0, 0, 0, 255] } else { [200, 200, 200, 255] }).collect()
    }

    #[test]
    fn 모자이크_블록_평균_및_경계_클리핑() {
        let (w, h) = (12u32, 6u32);
        let mut img = stripes(w, h);
        let before = img.clone();
        // 칸 4 px: 가로 2칸·세로 1칸(8×4 → 칸마다 검·흰 반반 = 100)
        apply_mosaic(&mut img, w, h, &[MosaicRect { x: 2, y: 1, w: 8, h: 4, block: 4 }]);
        for y in 0..h {
            for x in 0..w {
                let inside = (2..10).contains(&x) && (1..5).contains(&y);
                if inside {
                    assert_eq!(at(&img, w, x, y), [100, 100, 100, 255], "안쪽 ({x},{y})는 칸 평균");
                } else {
                    assert_eq!(at(&img, w, x, y), at(&before, w, x, y), "바깥 ({x},{y})은 그대로");
                }
            }
        }
        // 그림 밖으로 나간 사각형: 안쪽 부분만, 평균도 안쪽 화소로만
        let mut img = stripes(w, h);
        apply_mosaic(&mut img, w, h, &[MosaicRect { x: 10, y: -3, w: 6, h: 6, block: 6 }]);
        assert_eq!(at(&img, w, 10, 0), [100, 100, 100, 255], "x 10·11만 들어옴 → 검·흰 평균");
        assert_eq!(at(&img, w, 11, 2), [100, 100, 100, 255]);
        assert_eq!(at(&img, w, 9, 0), at(&stripes(w, h), w, 9, 0), "왼쪽 이웃은 그대로");
        assert_eq!(at(&img, w, 10, 3), at(&stripes(w, h), w, 10, 3), "아래로는 y 0..3까지만");
        // 완전히 밖·빈 사각형·크기 틀린 버퍼는 아무 일도 없다
        let mut img = stripes(w, h);
        apply_mosaic(&mut img, w, h, &[MosaicRect { x: 40, y: 40, w: 5, h: 5, block: 2 }, MosaicRect { x: 0, y: 0, w: 0, h: 3, block: 2 }]);
        assert_eq!(img, stripes(w, h));
        let mut short = vec![0u8; 8];
        apply_mosaic(&mut short, w, h, &[MosaicRect { x: 0, y: 0, w: 2, h: 2, block: 1 }]);
        assert_eq!(short, vec![0u8; 8]);
    }

    #[test]
    fn 거대_모자이크도_이미지에_걸치는_칸만_평균을_낸다() {
        let (w, h) = (6, 4);
        let mut img: Vec<u8> = (0..h)
            .flat_map(|y| (0..w).flat_map(move |x| [x as u8 * 10, 0, y as u8 * 20, 0]))
            .collect();
        // 큰 사각형의 원래 격자가 두 축 모두 홀수만큼 잘려 첫 칸에는 한 줄만 들어온다.
        let rect = MosaicRect {
            x: -1_000_001,
            y: -1_000_001,
            w: i32::MAX,
            h: i32::MAX,
            block: 2,
        };
        apply_mosaic(&mut img, w, h, &[rect]);
        let blues = [0, 15, 15, 35, 35, 50];
        let reds = [0, 30, 30, 60];
        for y in 0..h {
            for x in 0..w {
                assert_eq!(
                    at(&img, w, x, y),
                    [blues[x as usize], 0, reds[y as usize], 255]
                );
            }
        }
    }

    #[test]
    fn 모자이크_이미지_크기가_넘치면_버퍼를_유지한다() {
        let mut img = [10, 20, 30, 0];
        let rect = MosaicRect {
            x: 0,
            y: 0,
            w: 1,
            h: 1,
            block: 1,
        };
        apply_mosaic(&mut img, u32::MAX, u32::MAX, &[rect]);
        assert_eq!(img, [10, 20, 30, 0]);
    }

    #[test]
    fn 모자이크_칸_수는_올림_나눔이고_겹쳐도_원본_평균() {
        // 10 px 폭을 칸 4 px → 3칸(UI drawMosaic의 ceil(w/block)과 같음), 화소 x의 칸 = floor(x·3/10)
        let (w, h) = (10u32, 1u32);
        let mut img: Vec<u8> = (0..w).flat_map(|x| [x as u8 * 10, 0, 0, 255]).collect();
        apply_mosaic(&mut img, w, h, &[MosaicRect { x: 0, y: 0, w: 10, h: 1, block: 4 }]);
        // 칸 0 = x 0..3 (0,10,20,30) → 15, 칸 1 = x 4..6 (40,50,60) → 50, 칸 2 = x 7..9 (70,80,90) → 80
        let blues: Vec<u8> = img.chunks_exact(4).map(|p| p[0]).collect();
        assert_eq!(blues, vec![15, 15, 15, 15, 50, 50, 50, 80, 80, 80]);
        // 겹친 두 모자이크: 둘째는 첫째 결과가 아니라 원본에서 평균
        let mut img: Vec<u8> = (0..w).flat_map(|x| [x as u8 * 10, 0, 0, 255]).collect();
        apply_mosaic(&mut img, w, h, &[MosaicRect { x: 0, y: 0, w: 10, h: 1, block: 10 }, MosaicRect { x: 0, y: 0, w: 2, h: 1, block: 2 }]);
        assert_eq!(img[0], 5, "둘째(x 0..1) = 원본 0·10의 평균, 첫째 평균(45)이 아님");
        assert_eq!(img[4 * 5], 45, "둘째 밖은 첫째 평균");
    }

    #[test]
    fn 투명_주석_rgba_원본_bgra_알파합성() {
        let (w, h) = (3u32, 1u32);
        // 원본: 파랑 바탕(B=200)
        let mut dst: Vec<u8> = (0..w * h).flat_map(|_| [200, 0, 0, 0]).collect();
        // [불투명 빨강, 형광펜 노랑 알파 0.38(97), 투명]
        let src = [255, 0, 0, 255, 255, 214, 10, 97, 9, 9, 9, 0];
        composite_rgba_over_bgra(&mut dst, &src, w, h);
        assert_eq!(at(&dst, w, 0, 0), [0, 0, 255, 255], "불투명 빨강 펜은 그대로(RGBA → BGRA)");
        // 반투명: c = s·a + d·(1−a), 기대값은 실수로 계산해 1/255 안
        let a = 97.0 / 255.0;
        let expect = [10.0 * a + 200.0 * (1.0 - a), 214.0 * a, 255.0 * a];
        let got = at(&dst, w, 1, 0);
        for k in 0..3 {
            assert!((f64::from(got[k]) - expect[k]).abs() <= 1.0, "채널 {k}: {} vs {:.2}", got[k], expect[k]);
        }
        assert_eq!(got[3], 255, "결과는 불투명");
        assert_eq!(at(&dst, w, 2, 0), [200, 0, 0, 0], "투명 화소는 원본 그대로");
        // 크기가 틀리면 아무것도 안 함
        let mut d2 = vec![1u8; 12];
        composite_rgba_over_bgra(&mut d2, &[0, 0, 0, 255], w, h);
        assert_eq!(d2, vec![1u8; 12]);
    }

    #[test]
    fn 모자이크_사각형은_카멜_json() {
        let r: MosaicRect = serde_json::from_str(r#"{"x":1,"y":-2,"w":30,"h":40,"block":15}"#).unwrap();
        assert_eq!(r, MosaicRect { x: 1, y: -2, w: 30, h: 40, block: 15 });
    }
}

// ───────────── F2 창 캡처: 검은 화면 판정 · 둥근 모서리 (R-WIN-1·3, spikes §1) ─────────────

/// 창 한 장의 화소가 "내용"인지. 문턱값을 두지 않는다 — 어두운 앱(Windows Terminal ≈ 12,12,12)을 잘못 거르지 않게.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blankness {
    /// RGB가 0이 아닌 화소가 하나라도 있다
    Content,
    /// RGB가 모두 정확히 0이고 불투명한 화소가 있다 — 보호 화면(WDA_MONITOR·DRM)이 주는 (0,0,0,255)
    Black,
    /// RGB도 알파도 모두 0 — 그려진 적 없는 표면(화면 밖 창). 비어 있는 그림도 여기
    Unpainted,
}

/// 전수 검사(1080p ≈ 1~2 ms). 내용이 있으면 첫 색 화소에서 바로 끝난다.
pub fn blankness(bgra: &[u8]) -> Blankness {
    let mut any_alpha = false;
    for px in bgra.chunks_exact(4) {
        if px[0] | px[1] | px[2] != 0 {
            return Blankness::Content;
        }
        any_alpha |= px[3] != 0;
    }
    if any_alpha {
        Blankness::Black
    } else {
        Blankness::Unpainted
    }
}

const BGRA_ALPHA_MASK_U64: u64 = 0xFF00_0000_FF00_0000;

/// 알파를 모두 255로(창 그림의 반투명 배경을 지우고 귀만 깎기 전에 — 사용자 결정: 귀만 투명).
pub fn make_opaque(bgra: &mut [u8]) {
    #[cfg(feature = "capture-metrics")]
    capture_metrics::filled_alpha(bgra.len() / 4);
    for px in bgra.chunks_exact_mut(4) {
        let v = u32::from_le_bytes([px[0], px[1], px[2], px[3]]) | 0xFF00_0000;
        px.copy_from_slice(&v.to_le_bytes());
    }
}

/// 불투명 화소와 덜 불투명한 화소가 섞였는지(둥근 모서리를 깎은 창 그림) — 이때만 RGBA PNG로 저장·복사한다.
/// 알파가 모두 0인 그림(GDI가 남긴 원본)과 모두 255인 그림은 `false` → 지금처럼 RGB(R-OUT-3).
pub fn has_mixed_alpha(bgra: &[u8]) -> bool {
    let (mut opaque, mut clear) = (false, false);
    let chunks = bgra.chunks_exact(32);
    let rem = chunks.remainder();
    for block in chunks {
        let w0 = u64::from_le_bytes(block[0..8].try_into().unwrap());
        let w1 = u64::from_le_bytes(block[8..16].try_into().unwrap());
        let w2 = u64::from_le_bytes(block[16..24].try_into().unwrap());
        let w3 = u64::from_le_bytes(block[24..32].try_into().unwrap());
        if (w0 & w1 & w2 & w3 & BGRA_ALPHA_MASK_U64) == BGRA_ALPHA_MASK_U64 {
            opaque = true;
            if clear {
                return true;
            }
            continue;
        }
        if ((w0 | w1 | w2 | w3) & BGRA_ALPHA_MASK_U64) == 0 {
            clear = true;
            if opaque {
                return true;
            }
            continue;
        }
        for px in block.chunks_exact(4) {
            if px[3] == 255 {
                opaque = true;
            } else {
                clear = true;
            }
            if opaque && clear {
                return true;
            }
        }
    }
    for px in rem.chunks_exact(4) {
        if px[3] == 255 {
            opaque = true;
        } else {
            clear = true;
        }
        if opaque && clear {
            return true;
        }
    }
    false
}

/// 1픽셀이라도 알파가 255보다 작은지(전부 반투명 이미지까지 포함해 투명도 보존 여부 판정).
pub fn has_any_transparency(bgra: &[u8]) -> bool {
    #[cfg(feature = "capture-metrics")]
    capture_metrics::visit(bgra.len());
    contains_transparency(bgra)
}

fn contains_transparency(bgra: &[u8]) -> bool {
    let chunks = bgra.chunks_exact(32);
    let rem = chunks.remainder();
    for block in chunks {
        let w0 = u64::from_le_bytes(block[0..8].try_into().unwrap());
        let w1 = u64::from_le_bytes(block[8..16].try_into().unwrap());
        let w2 = u64::from_le_bytes(block[16..24].try_into().unwrap());
        let w3 = u64::from_le_bytes(block[24..32].try_into().unwrap());
        if (w0 & w1 & w2 & w3 & BGRA_ALPHA_MASK_U64) != BGRA_ALPHA_MASK_U64 {
            return true;
        }
    }
    rem.chunks_exact(4).any(|px| px[3] < 255)
}

/// 보호 콘텐츠처럼 RGB가 모두 0인지(R-WIN-3) — 빈 이미지를 클립보드에 넣지 않는 판정.
pub fn is_all_black(bgra: &[u8]) -> bool {
    blankness(bgra) != Blankness::Content
}

/// Win11 둥근 모서리(반지름 `radius` 물리 px) 바깥 알파를 0으로, 경계는 덮인 넓이만큼 줄인다(곧은 알파 — RGB는 그대로).
/// 반지름이 0이거나 그림보다 크면 손대지 않는다.
pub fn mask_round_corners(bgra: &mut [u8], w: u32, h: u32, radius: u32) {
    if radius == 0 || radius * 2 > w || radius * 2 > h || bgra.len() < (w as usize * h as usize * 4) {
        return;
    }
    let r = radius as f64;
    for cy in 0..radius {
        for cx in 0..radius {
            // 모서리 사각형 안 화소 가운데에서 원 중심까지 — 4×4 표본으로 덮인 비율
            let mut inside = 0u32;
            for sy in 0..4 {
                for sx in 0..4 {
                    let dx = r - (cx as f64 + (sx as f64 + 0.5) / 4.0);
                    let dy = r - (cy as f64 + (sy as f64 + 0.5) / 4.0);
                    if dx * dx + dy * dy <= r * r {
                        inside += 1;
                    }
                }
            }
            if inside == 16 {
                continue;
            }
            for (x, y) in [(cx, cy), (w - 1 - cx, cy), (cx, h - 1 - cy), (w - 1 - cx, h - 1 - cy)] {
                let a = &mut bgra[(y as usize * w as usize + x as usize) * 4 + 3];
                *a = (*a as u32 * inside / 16) as u8;
            }
        }
    }
}

#[cfg(test)]
mod window_shot_tests {
    use super::*;

    #[test]
    fn 검은화면_보호콘텐츠_판정_및_둥근모서리_알파마스크() {
        // 보호 화면 = (0,0,0,255) 전부
        let black: Vec<u8> = (0..64).flat_map(|_| [0, 0, 0, 255]).collect();
        assert_eq!(blankness(&black), Blankness::Black);
        assert!(is_all_black(&black));
        // 그려진 적 없는 표면 = 알파까지 0
        assert_eq!(blankness(&vec![0; 256]), Blankness::Unpainted);
        assert_eq!(blankness(&[]), Blankness::Unpainted);
        // 1픽셀이라도 색이 있으면 내용(문턱값 없음: 아주 어두운 1도 내용)
        let mut one = black.clone();
        one[40 * 4 + 1] = 1;
        assert_eq!(blankness(&one), Blankness::Content);
        assert!(!is_all_black(&one));
        // 어두운 터미널 배경(12,12,12)은 내용
        let dark: Vec<u8> = (0..64).flat_map(|_| [12, 12, 12, 255]).collect();
        assert_eq!(blankness(&dark), Blankness::Content);

        // 둥근 모서리: 20×10, 반지름 4 → 네 귀 맨 끝은 투명, 가운데·변 가운데는 그대로
        let (w, h) = (20u32, 10u32);
        let mut img: Vec<u8> = (0..w * h).flat_map(|_| [10, 20, 30, 255]).collect();
        mask_round_corners(&mut img, w, h, 4);
        let a = |x: u32, y: u32| img[((y * w + x) * 4 + 3) as usize];
        for (x, y) in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)] {
            assert_eq!(a(x, y), 0, "귀 ({x},{y})");
        }
        assert_eq!(a(10, 5), 255, "가운데");
        assert_eq!(a(10, 0), 255, "윗변 가운데");
        assert_eq!(a(0, 5), 255, "왼변 가운데");
        assert_eq!(a(3, 3), 255, "모서리 사각형 안쪽 끝은 원 안");
        let edge = a(1, 1);
        assert!(edge > 0 && edge < 255, "경계는 부드럽게: {edge}");
        assert_eq!(&img[0..3], &[10, 20, 30], "RGB는 그대로");
        // 반지름 0·너무 큰 반지름은 그대로
        let mut same: Vec<u8> = (0..16).flat_map(|_| [1, 1, 1, 255]).collect();
        mask_round_corners(&mut same, 4, 4, 3);
        assert!(same.chunks_exact(4).all(|p| p[3] == 255));
    }

    #[test]
    fn 단일패스_스캔과_바이트스왑은_개별_판정과_정확히_일치한다() {
        // 1) step == 1 및 step > 1(>= 400_000 px) 구간 모두 검증
        let opaque_solid: Vec<u8> = (0..17).flat_map(|_| [12u8, 34, 56, 255]).collect();
        assert_eq!(scan_bgra(17, 1, &opaque_solid), ImageScan { uniform_rgb: Some([56, 34, 12]), has_alpha: false });
        assert!(!has_any_transparency(&opaque_solid));
        assert!(!has_mixed_alpha(&opaque_solid));

        // 2) 비단색 + 불투명 (꼬리 픽셀에만 알파가 있는 경우 포함)
        let mut mixed_tail: Vec<u8> = (0..23).flat_map(|i| [(i * 11) as u8, (i * 7) as u8, (i * 3) as u8, 255]).collect();
        assert_eq!(
            scan_bgra(23, 1, &mixed_tail),
            ImageScan { uniform_rgb: uniform_color(23, 1, &mixed_tail), has_alpha: false }
        );
        mixed_tail[22 * 4 + 3] = 200;
        assert_eq!(
            scan_bgra(23, 1, &mixed_tail),
            ImageScan { uniform_rgb: uniform_color(23, 1, &mixed_tail), has_alpha: true }
        );
        assert!(has_any_transparency(&mixed_tail));
        assert!(has_mixed_alpha(&mixed_tail));

        // 3) 대용량(step > 1) 조기 종료 및 꼬리 투명 픽셀 탐지
        let (bw, bh) = (800u32, 600u32); // 480,000 px -> step = 2
        let mut big: Vec<u8> = (0..bw * bh).flat_map(|i| [(i & 0xFF) as u8, ((i >> 3) & 0xFF) as u8, ((i >> 6) & 0xFF) as u8, 255]).collect();
        assert_eq!(scan_bgra(bw, bh, &big), ImageScan { uniform_rgb: None, has_alpha: false });
        big[(bw as usize * bh as usize - 1) * 4 + 3] = 128;
        assert_eq!(scan_bgra(bw, bh, &big), ImageScan { uniform_rgb: None, has_alpha: true });

        // 4) BGRA -> RGBA / RGB 워드 스왑 검증
        let sample = [10u8, 20, 30, 40, 50, 60, 70, 255, 99];
        assert_eq!(bgra_to_rgba(&sample), vec![30, 20, 10, 40, 70, 60, 50, 255]);
        assert_eq!(bgra_to_rgb(&sample), vec![30, 20, 10, 70, 60, 50]);
    }
}

/// BGRA → RGB 3바이트 패킹(알파 채널 제거).
pub fn bgra_to_rgb(bgra: &[u8]) -> Vec<u8> {
    let n = bgra.len() / 4;
    let mut rgb = vec![0u8; n * 3];
    for (d, px) in rgb.chunks_exact_mut(3).zip(bgra.chunks_exact(4)) {
        d[0] = px[2];
        d[1] = px[1];
        d[2] = px[0];
    }
    rgb
}

/// BGRA → RGBA 4바이트 패킹.
pub fn bgra_to_rgba(bgra: &[u8]) -> Vec<u8> {
    let n = (bgra.len() / 4) * 4;
    let mut rgba = vec![0u8; n];
    for (d, px) in rgba.chunks_exact_mut(4).zip(bgra.chunks_exact(4)) {
        let v = u32::from_le_bytes([px[0], px[1], px[2], px[3]]);
        let swapped = (v & 0xFF00_FF00) | ((v & 0x00FF_0000) >> 16) | ((v & 0x0000_00FF) << 16);
        d.copy_from_slice(&swapped.to_le_bytes());
    }
    rgba
}

/// straight-alpha BGRA를 흰색(`#FFFFFF`) 바탕에 합성해 RGB 3바이트로 평탄화한다(`B-04` 검은 귀 방지).
pub fn flatten_alpha_white_rgb(bgra: &[u8]) -> Vec<u8> {
    let mut rgb = Vec::with_capacity(bgra.len() / 4 * 3);
    for px in bgra.chunks_exact(4) {
        let a = px[3] as u32;
        if a == 255 {
            rgb.extend_from_slice(&[px[2], px[1], px[0]]);
        } else if a == 0 {
            rgb.extend_from_slice(&[255, 255, 255]);
        } else {
            let inv = 255 - a;
            let r = ((px[2] as u32 * a + 255 * inv + 127) / 255) as u8;
            let g = ((px[1] as u32 * a + 255 * inv + 127) / 255) as u8;
            let b = ((px[0] as u32 * a + 255 * inv + 127) / 255) as u8;
            rgb.extend_from_slice(&[r, g, b]);
        }
    }
    rgb
}

/// Premultiplied alpha 영역 평균 다운스케일러(`B-05` 둥근 모서리 회색/검은 halo 차단).
/// 정수 2×뿐 아니라 Windows 125/150/175% 비정수 HiDPI 배율에서도 정확히 동작한다.
pub fn downscale_premul(w: u32, h: u32, bgra: &[u8], dst_w: u32, dst_h: u32) -> Vec<u8> {
    let Some(src_bytes) = (w as usize).checked_mul(h as usize).and_then(|px| px.checked_mul(4)) else {
        return Vec::new();
    };
    let Some(dst_bytes) = (dst_w as usize).checked_mul(dst_h as usize).and_then(|px| px.checked_mul(4)) else {
        return Vec::new();
    };
    if w == 0 || h == 0 || dst_w == 0 || dst_h == 0 || bgra.len() < src_bytes {
        return Vec::new();
    }
    if w == dst_w && h == dst_h {
        return bgra[..src_bytes].to_vec();
    }
    let scale_x = w as f64 / dst_w as f64;
    let scale_y = h as f64 / dst_h as f64;
    // 분리형 2패스(가로 -> 세로) box 평균: O(Sx*Sy) -> O(Sx+Sy)
    let Some(horiz_len) = (dst_w as usize).checked_mul(h as usize).and_then(|px| px.checked_mul(4)) else {
        return Vec::new();
    };
    let mut horiz = vec![0.0f64; horiz_len];
    for sy in 0..h as usize {
        let srow = sy * w as usize * 4;
        let hrow = sy * dst_w as usize * 4;
        for ox in 0..dst_w as usize {
            let sx0 = ox as f64 * scale_x;
            let sx1 = (ox + 1) as f64 * scale_x;
            let ix0 = (sx0.floor() as u32).min(w - 1);
            let ix1 = ((sx1.ceil() as u32).max(ix0 + 1)).min(w);
            let mut sum_wx = 0.0f64;
            let (mut sum_b, mut sum_g, mut sum_r, mut sum_a) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
            for sx in ix0..ix1 {
                let wx = (sx1.min((sx + 1) as f64) - sx0.max(sx as f64)).max(0.0);
                if wx <= 0.0 {
                    continue;
                }
                let i = srow + sx as usize * 4;
                let a = bgra[i + 3] as f64 / 255.0;
                let aw = a * wx;
                sum_wx += wx;
                sum_a += aw;
                sum_b += bgra[i] as f64 * aw;
                sum_g += bgra[i + 1] as f64 * aw;
                sum_r += bgra[i + 2] as f64 * aw;
            }
            if sum_wx > 0.0 {
                let d = hrow + ox * 4;
                let inv = 1.0 / sum_wx;
                horiz[d] = sum_b * inv;
                horiz[d + 1] = sum_g * inv;
                horiz[d + 2] = sum_r * inv;
                horiz[d + 3] = sum_a * inv;
            }
        }
    }
    let mut out = vec![0u8; dst_bytes];
    for oy in 0..dst_h {
        let sy0 = oy as f64 * scale_y;
        let sy1 = (oy + 1) as f64 * scale_y;
        let iy0 = (sy0.floor() as u32).min(h - 1);
        let iy1 = ((sy1.ceil() as u32).max(iy0 + 1)).min(h);
        for ox in 0..dst_w {
            let mut sum_wy = 0.0f64;
            let (mut sum_b, mut sum_g, mut sum_r, mut sum_aw) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
            for sy in iy0..iy1 {
                let wy = (sy1.min((sy + 1) as f64) - sy0.max(sy as f64)).max(0.0);
                if wy <= 0.0 {
                    continue;
                }
                let i = (sy as usize * dst_w as usize + ox as usize) * 4;
                sum_wy += wy;
                sum_b += horiz[i] * wy;
                sum_g += horiz[i + 1] * wy;
                sum_r += horiz[i + 2] * wy;
                sum_aw += horiz[i + 3] * wy;
            }
            let di = (oy as usize * dst_w as usize + ox as usize) * 4;
            if sum_wy > 0.0 && sum_aw > 1e-9 {
                out[di] = (sum_b / sum_aw).round().clamp(0.0, 255.0) as u8;
                out[di + 1] = (sum_g / sum_aw).round().clamp(0.0, 255.0) as u8;
                out[di + 2] = (sum_r / sum_aw).round().clamp(0.0, 255.0) as u8;
                out[di + 3] = ((sum_aw / sum_wy) * 255.0).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

/// 불투명 BGRA 프레임의 부분 사각형(`src_rect`)을 `(dst_w, dst_h)`로 축소한다(Windows 녹화기 GPU 폴백용 `B-01`).
pub fn downscale_opaque_bgra(
    src_w: u32,
    src_h: u32,
    src_stride_bytes: u32,
    bgra: &[u8],
    src_rect: (u32, u32, u32, u32),
    dst_w: u32,
    dst_h: u32,
) -> Vec<u8> {
    let (rx, ry, rw, rh) = src_rect;
    let (Some(rx_end), Some(ry_end)) = (rx.checked_add(rw), ry.checked_add(rh)) else {
        return Vec::new();
    };
    if rw == 0 || rh == 0 || dst_w == 0 || dst_h == 0 || rx_end > src_w || ry_end > src_h {
        return Vec::new();
    }
    let stride = src_stride_bytes as usize;
    let Some(min_stride) = (src_w as usize).checked_mul(4) else { return Vec::new() };
    let Some(need) = (ry_end - 1)
        .checked_mul(src_stride_bytes)
        .map(|v| v as usize)
        .and_then(|row| (rx_end as usize).checked_mul(4).and_then(|cols| row.checked_add(cols)))
    else {
        return Vec::new();
    };
    let Some(dst_bytes) = (dst_w as usize).checked_mul(dst_h as usize).and_then(|px| px.checked_mul(4)) else {
        return Vec::new();
    };
    if stride < min_stride || bgra.len() < need {
        return Vec::new();
    }
    let sx_ratio = rw as f64 / dst_w as f64;
    let sy_ratio = rh as f64 / dst_h as f64;
    let mut out = vec![255u8; dst_bytes];
    if rw == dst_w && rh == dst_h {
        let row_bytes = dst_w as usize * 4;
        for y in 0..dst_h as usize {
            let s = (ry as usize + y) * stride + rx as usize * 4;
            let d = y * row_bytes;
            out[d..d + row_bytes].copy_from_slice(&bgra[s..s + row_bytes]);
            for px in out[d..d + row_bytes].chunks_exact_mut(4) {
                px[3] = 255;
            }
        }
        return out;
    }
    let Some(horiz_len) = (dst_w as usize).checked_mul(rh as usize).and_then(|px| px.checked_mul(3)) else {
        return Vec::new();
    };
    let mut horiz = vec![0.0f64; horiz_len];
    for sy in 0..rh {
        let srow = (ry + sy) as usize * stride + rx as usize * 4;
        let hrow = sy as usize * dst_w as usize * 3;
        for ox in 0..dst_w {
            let sx0 = ox as f64 * sx_ratio;
            let sx1 = (ox + 1) as f64 * sx_ratio;
            let ix0 = (sx0.floor() as u32).min(rw - 1);
            let ix1 = ((sx1.ceil() as u32).max(ix0 + 1)).min(rw);
            let mut sum_wx = 0.0f64;
            let (mut sb, mut sg, mut sr) = (0.0f64, 0.0f64, 0.0f64);
            for sx in ix0..ix1 {
                let wx = (sx1.min((sx + 1) as f64) - sx0.max(sx as f64)).max(0.0);
                if wx <= 0.0 {
                    continue;
                }
                let i = srow + sx as usize * 4;
                sum_wx += wx;
                sb += bgra[i] as f64 * wx;
                sg += bgra[i + 1] as f64 * wx;
                sr += bgra[i + 2] as f64 * wx;
            }
            if sum_wx > 0.0 {
                let d = hrow + ox as usize * 3;
                let inv = 1.0 / sum_wx;
                horiz[d] = sb * inv;
                horiz[d + 1] = sg * inv;
                horiz[d + 2] = sr * inv;
            }
        }
    }
    for oy in 0..dst_h {
        let sy0 = oy as f64 * sy_ratio;
        let sy1 = (oy + 1) as f64 * sy_ratio;
        let iy0 = (sy0.floor() as u32).min(rh - 1);
        let iy1 = ((sy1.ceil() as u32).max(iy0 + 1)).min(rh);
        for ox in 0..dst_w {
            let mut sum_wy = 0.0f64;
            let (mut sb, mut sg, mut sr) = (0.0f64, 0.0f64, 0.0f64);
            for sy in iy0..iy1 {
                let wy = (sy1.min((sy + 1) as f64) - sy0.max(sy as f64)).max(0.0);
                if wy <= 0.0 {
                    continue;
                }
                let i = (sy as usize * dst_w as usize + ox as usize) * 3;
                sum_wy += wy;
                sb += horiz[i] * wy;
                sg += horiz[i + 1] * wy;
                sr += horiz[i + 2] * wy;
            }
            if sum_wy > 0.0 {
                let di = (oy as usize * dst_w as usize + ox as usize) * 4;
                out[di] = (sb / sum_wy).round().clamp(0.0, 255.0) as u8;
                out[di + 1] = (sg / sum_wy).round().clamp(0.0, 255.0) as u8;
                out[di + 2] = (sr / sum_wy).round().clamp(0.0, 255.0) as u8;
                out[di + 3] = 255;
            }
        }
    }
    out
}

/// 실시간 확대 뷰포트 `(ox, oy, scale)` 기준으로 원본 모니터 BGRA 프레임(`src_size`)에서 `dst_size` 확대 프레임을 샘플링한다.
/// `zoom::screen_of`의 역변환(`src = ox + (dst + 0.5) / scale - 0.5`)으로 양선형 보간하며, 출력 알파는 항상 `255`로 정규화한다.
pub fn sample_viewport_bgra(
    src_bgra: &[u8],
    src_size: (u32, u32),
    viewport: (f64, f64, f64),
    dst_size: (u32, u32),
) -> Vec<u8> {
    let (src_w, src_h) = src_size;
    let (ox, oy, scale) = viewport;
    let (dst_w, dst_h) = dst_size;
    if src_w == 0
        || src_h == 0
        || dst_w == 0
        || dst_h == 0
        || !ox.is_finite()
        || !oy.is_finite()
        || !scale.is_finite()
        || scale <= 0.0
    {
        return Vec::new();
    }
    let Some(src_bytes) = (src_w as usize).checked_mul(src_h as usize).and_then(|px| px.checked_mul(4)) else {
        return Vec::new();
    };
    if src_bgra.len() < src_bytes {
        return Vec::new();
    }
    let Some(dst_bytes) = (dst_w as usize).checked_mul(dst_h as usize).and_then(|px| px.checked_mul(4)) else {
        return Vec::new();
    };
    if (scale - 1.0).abs() < 1e-6 && ox.abs() < 1e-6 && oy.abs() < 1e-6 && dst_w == src_w && dst_h == src_h {
        let mut out = src_bgra[..dst_bytes].to_vec();
        for px in out.chunks_exact_mut(4) {
            px[3] = 255;
        }
        return out;
    }

    let max_x = (src_w - 1) as f64;
    let max_y = (src_h - 1) as f64;
    let src_max_x = src_w as usize - 1;
    let src_max_y = src_h as usize - 1;
    let inv_scale = 1.0 / scale;

    let mut x_lut = Vec::with_capacity(dst_w as usize);
    for dx in 0..dst_w {
        let fx = (ox + (dx as f64 + 0.5) * inv_scale - 0.5).clamp(0.0, max_x);
        let ix0 = (fx.floor() as usize).min(src_max_x);
        let ix1 = (ix0 + 1).min(src_max_x);
        let wx = ((fx - ix0 as f64) * 256.0).round().clamp(0.0, 256.0) as u32;
        x_lut.push((ix0 * 4, ix1 * 4, wx));
    }

    let src_stride = src_w as usize * 4;
    let dst_stride = dst_w as usize * 4;
    let mut out = vec![0u8; dst_bytes];

    for dy in 0..dst_h {
        let fy = (oy + (dy as f64 + 0.5) * inv_scale - 0.5).clamp(0.0, max_y);
        let iy0 = (fy.floor() as usize).min(src_max_y);
        let iy1 = (iy0 + 1).min(src_max_y);
        let wy = ((fy - iy0 as f64) * 256.0).round().clamp(0.0, 256.0) as u32;
        let inv_wy = 256 - wy;

        let row0 = &src_bgra[iy0 * src_stride..(iy0 + 1) * src_stride];
        let row1 = &src_bgra[iy1 * src_stride..(iy1 + 1) * src_stride];
        let dst_row = &mut out[dy as usize * dst_stride..(dy as usize + 1) * dst_stride];

        for (dx, &(ox0, ox1, wx)) in x_lut.iter().enumerate() {
            let inv_wx = 256 - wx;
            let w00 = inv_wx * inv_wy;
            let w01 = wx * inv_wy;
            let w10 = inv_wx * wy;
            let w11 = wx * wy;
            let di = dx * 4;
            dst_row[di] = ((row0[ox0] as u32 * w00 + row0[ox1] as u32 * w01 + row1[ox0] as u32 * w10 + row1[ox1] as u32 * w11 + 32_768) >> 16) as u8;
            dst_row[di + 1] = ((row0[ox0 + 1] as u32 * w00 + row0[ox1 + 1] as u32 * w01 + row1[ox0 + 1] as u32 * w10 + row1[ox1 + 1] as u32 * w11 + 32_768) >> 16) as u8;
            dst_row[di + 2] = ((row0[ox0 + 2] as u32 * w00 + row0[ox1 + 2] as u32 * w01 + row1[ox0 + 2] as u32 * w10 + row1[ox1 + 2] as u32 * w11 + 32_768) >> 16) as u8;
            dst_row[di + 3] = 255;
        }
    }

    out
}

#[cfg(test)]
mod alpha_tests {
    use super::*;

    #[test]
    fn 귀만_투명한_그림만_알파가_섞였다고_본다() {
        let mut img: Vec<u8> = (0..100).flat_map(|_| [9, 9, 9, 128]).collect();
        assert!(!has_mixed_alpha(&img), "모두 반투명 = 섞이지 않음");
        assert!(has_any_transparency(&img), "모두 반투명도 알파 보존 대상");
        make_opaque(&mut img);
        assert!(!has_mixed_alpha(&img), "모두 불투명 = RGB");
        assert!(!has_any_transparency(&img));
        mask_round_corners(&mut img, 10, 10, 3);
        assert!(has_mixed_alpha(&img), "귀만 깎음 = RGBA");
        assert!(has_any_transparency(&img));
        assert!(!has_mixed_alpha(&[0; 400]), "GDI 원본(알파 0) = RGB");
        assert!(has_any_transparency(&[0, 0, 0, 128, 0, 0, 0, 128]), "전부 반투명도 투명 보존 대상");
        assert!(has_any_transparency(&[0, 0, 0, 255, 1, 2, 3, 254]));
        assert!(!has_any_transparency(&[0, 0, 0, 255, 1, 2, 3, 255]));
        assert!(!has_any_transparency(&[]));
    }

    #[test]
    fn 알파_평탄화와_premul_다운스케일_halo_방지() {
        // B-04: 투명 검은 픽셀([0,0,0,0]) + 반투명 파란 픽셀([255,0,0,128]) → 흰색 바탕 합성
        let bgra = vec![0, 0, 0, 0, 255, 0, 0, 128, 10, 20, 30, 255];
        let rgb = flatten_alpha_white_rgb(&bgra);
        assert_eq!(&rgb[0..3], &[255, 255, 255], "투명 모서리는 순백");
        assert_eq!(rgb[3], 127, "반투명 R=0 + 흰색");
        assert_eq!(rgb[5], 255, "반투명 B=255 + 흰색");
        assert_eq!(&rgb[6..9], &[30, 20, 10], "불투명 픽셀 그대로");

        // B-05: [0,0,0,0] 3개 + [255,255,255,255] 1개를 2x2→1x1 축소 시 RGB 255 유지(회색 127 halo 없음)
        let block = vec![
            0, 0, 0, 0, 0, 0, 0, 0,
            0, 0, 0, 0, 255, 255, 255, 255,
        ];
        let scaled = downscale_premul(2, 2, &block, 1, 1);
        assert_eq!(scaled, vec![255, 255, 255, 64]);

        // Windows 1.5x 비정수 배율: 300x150 → 200x100
        let src: Vec<u8> = (0..300 * 150).flat_map(|_| [40, 80, 120, 255]).collect();
        let non_int = downscale_premul(300, 150, &src, 200, 100);
        assert_eq!(non_int.len(), 200 * 100 * 4);
        assert_eq!(&non_int[0..4], &[40, 80, 120, 255]);
    }

    #[test]
    fn 자유형_마스크_커서_합성_썸네일은_비정상_크기와_짧은_버퍼에서_패닉하지_않는다() {
        mask_polygon(&mut [], PhysRect::new(0, 0, 0, 10), &[]);
        mask_polygon(&mut [], PhysRect::new(0, 0, 10, 0), &[]);

        let mut short_dst = [0u8; 4];
        let sprite = CursorSprite {
            x: 0,
            y: 0,
            w: 2,
            h: 2,
            bgra: vec![255; 4],
        };
        composite_cursor(&mut short_dst, 10, 10, (0, 0), &sprite);

        let wide = vec![0u8; 70_000 * 4];
        let (tw, th, out) = thumbnail(70_000, 1, &wide, 70_000, 1);
        assert_eq!((tw, th), (70_000, 1));
        assert_eq!(out.len(), 70_000 * 4);
    }

    #[test]
    fn 자유형_마스크는_점이_세개_미만이면_모든_픽셀을_투명하게_비운다() {
        let mut empty_pts = vec![255u8; 4 * 4 * 4];
        mask_polygon(&mut empty_pts, PhysRect::new(0, 0, 4, 4), &[]);
        assert!(empty_pts.iter().all(|&b| b == 0));

        let mut two_pts = vec![255u8; 4 * 4 * 4];
        mask_polygon(&mut two_pts, PhysRect::new(0, 0, 4, 4), &[PhysPoint { x: 0, y: 0 }, PhysPoint { x: 3, y: 3 }]);
        assert!(two_pts.iter().all(|&b| b == 0));
    }

    #[test]
    fn sample_viewport_bgra_항등_확대_경계_비정상_입력을_정확히_처리한다() {
        // 1) 항등 빠른 경로: A=255 강제
        let src_id = vec![10, 20, 30, 0, 40, 50, 60, 128, 70, 80, 90, 255, 1, 2, 3, 4];
        let out_id = sample_viewport_bgra(&src_id, (2, 2), (0.0, 0.0, 1.0), (2, 2));
        assert_eq!(out_id, vec![10, 20, 30, 255, 40, 50, 60, 255, 70, 80, 90, 255, 1, 2, 3, 255]);

        // 2) 4x4 입력에서 (ox=1, oy=1, scale=2.0) 4x4 샘플링 → 픽셀 (1,1)~(2,2) 영역 확대 + 양선형 보간
        let mut grad = vec![0u8; 4 * 4 * 4];
        for y in 0..4u32 {
            for x in 0..4u32 {
                let i = (y as usize * 4 + x as usize) * 4;
                grad[i] = (x * 40) as u8;
                grad[i + 1] = (y * 60) as u8;
                grad[i + 2] = ((x + y) * 30) as u8;
                grad[i + 3] = 0;
            }
        }
        let zoomed = sample_viewport_bgra(&grad, (4, 4), (1.0, 1.0, 2.0), (4, 4));
        assert_eq!(zoomed.len(), 4 * 4 * 4);
        assert!(zoomed.chunks_exact(4).all(|px| px[3] == 255));
        // dx=0 center -> fx = 1 + 0.5/2 - 0.5 = 0.75 (px 0..1 사이), dx=3 -> fx = 1 + 3.5/2 - 0.5 = 2.25
        // 모노토닉 증가 확인
        let row0_b: Vec<u8> = (0..4).map(|x| zoomed[x * 4]).collect();
        assert!(row0_b.windows(2).all(|w| w[0] < w[1]), "가로 보간 단조 증가: {row0_b:?}");
        // dx=1, dy=1 -> fx=1.25 -> 0.75*40 + 0.25*80 = 50; fy=1.25 -> 0.75*60 + 0.25*120 = 75
        let i11 = (4 + 1) * 4;
        assert!((zoomed[i11] as i32 - 50).abs() <= 1, "B={}", zoomed[i11]);
        assert!((zoomed[i11 + 1] as i32 - 75).abs() <= 1, "G={}", zoomed[i11 + 1]);

        // 3) 비정수 ox, oy + 경계 클램프 패닉 없음
        let clamped = sample_viewport_bgra(&grad, (4, 4), (3.8, 3.8, 4.0), (6, 6));
        assert_eq!(clamped.len(), 6 * 6 * 4);
        assert_eq!(&clamped[0..4], &[120, 180, 180, 255]);

        // 4) 0 크기 · 짧은 버퍼 · NaN · 비양수 scale 방어
        assert!(sample_viewport_bgra(&grad, (0, 4), (0.0, 0.0, 1.0), (4, 4)).is_empty());
        assert!(sample_viewport_bgra(&grad, (4, 4), (0.0, 0.0, 1.0), (0, 4)).is_empty());
        assert!(sample_viewport_bgra(&grad[..12], (4, 4), (0.0, 0.0, 1.0), (4, 4)).is_empty());
        assert!(sample_viewport_bgra(&grad, (4, 4), (f64::NAN, 0.0, 2.0), (4, 4)).is_empty());
        assert!(sample_viewport_bgra(&grad, (4, 4), (0.0, 0.0, 0.0), (4, 4)).is_empty());
        assert!(sample_viewport_bgra(&grad, (4, 4), (0.0, 0.0, -1.5), (4, 4)).is_empty());
    }
}
