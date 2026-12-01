//! 평탄 영역(08 §4.3): 커서 점 색과 채널별 ±6 이내로 이어진 영역을 30만 화소 예산 안에서 채워 바운딩 박스를 만든다.
//! 4K에서도 1 ms 안에 끝나도록 스캔라인 채우기 + 64×64 타일 비트셋(방문한 타일만 할당)을 쓴다.

use crate::prep::{self, PrepData};
use crate::{ladder, FLAT_PIXEL_BUDGET, FLAT_TOLERANCE, GRAD_THRESHOLD, OCCLUDER_EDGE_TOL};
use ink_domain::geometry::PhysRect;
use std::collections::VecDeque;

const TILE_SHIFT: usize = 6; // 64×64 타일
const TILE_WORDS: usize = (64 * 64) / 64; // 64개의 u64 = 512 바이트

struct TileBitset {
    tiles_x: usize,
    tiles: Vec<Option<Box<[u64; TILE_WORDS]>>>,
}

impl TileBitset {
    fn new(w: usize, h: usize) -> Self {
        let tiles_x = (w + 63) >> TILE_SHIFT;
        let tiles_y = (h + 63) >> TILE_SHIFT;
        Self { tiles_x, tiles: vec![None; tiles_x * tiles_y] }
    }

    #[inline]
    fn tile_and_bit(&self, x: usize, y: usize) -> (usize, usize, u64) {
        let tid = (y >> TILE_SHIFT) * self.tiles_x + (x >> TILE_SHIFT);
        let local = ((y & 63) << 6) | (x & 63);
        (tid, local >> 6, 1u64 << (local & 63))
    }

    #[inline]
    fn is_set(&self, x: usize, y: usize) -> bool {
        let (tid, word, mask) = self.tile_and_bit(x, y);
        match self.tiles[tid].as_deref() {
            Some(bits) => (bits[word] & mask) != 0,
            None => false,
        }
    }

    #[inline]
    fn set_span(&mut self, left: usize, right: usize, y: usize) {
        let tile_row = (y >> TILE_SHIFT) * self.tiles_x;
        for tile_x in (left >> TILE_SHIFT)..=(right >> TILE_SHIFT) {
            let start = tile_x << TILE_SHIFT;
            let lo = left.saturating_sub(start);
            let hi = (right - start).min(63);
            let tile = self.tiles[tile_row + tile_x].get_or_insert_with(|| Box::new([0; TILE_WORDS]));
            tile[y & 63] |= (u64::MAX << lo) & (u64::MAX >> (63 - hi));
        }
    }
}

#[inline]
fn color_matches(row: &[u8], x: usize, b0: u8, g0: u8, r0: u8) -> bool {
    let off = x * 4;
    row[off].abs_diff(b0) <= FLAT_TOLERANCE
        && row[off + 1].abs_diff(g0) <= FLAT_TOLERANCE
        && row[off + 2].abs_diff(r0) <= FLAT_TOLERANCE
}

/// 커서와 같은 색이 이어지는 가로·세로 구간. 글자나 안쪽 단추가 한 줄을
/// 가로막을 수 있어 양 끝 가까운 줄에서도 같은 영역의 범위를 잰다.
fn color_span(data: &PrepData, seed: [u8; 3], x: i32, y: i32, vertical: bool) -> (i32, i32) {
    let (pos, limit) = if vertical { (y, data.rh) } else { (x, data.rw) };
    let matches = |i: i32| {
        let (cx, cy) = if vertical { (x, i) } else { (i, y) };
        bgr_matches(px_bgr(&data.bgra, data.rw as usize, cx as usize, cy as usize), seed)
    };
    let mut lo = pos;
    let mut hi = pos;
    if matches(pos) {
        hi += 1;
        while lo > 0 && matches(lo - 1) {
            lo -= 1;
        }
        while hi < limit as i32 && matches(hi) {
            hi += 1;
        }
    }
    (lo, hi)
}

/// 네 변을 따라 안쪽은 시드 색, 바로 바깥은 다른 색인지 확인한다. 모니터 끝은
/// 물리 경계로 인정하되 잘린 전처리 영역 끝이나 단색 화면 전체는 후보가 될 수 없다.
pub(crate) fn solid_box(data: &PrepData, x: i32, y: i32, local_occ: &[PhysRect]) -> Option<(PhysRect, f32)> {
    let (width, height) = (data.rw as i32, data.rh as i32);
    if data.is_empty() || x < 0 || y < 0 || x >= width || y >= height {
        return None;
    }
    let seed = px_bgr(&data.bgra, width as usize, x as usize, y as usize);
    let (mut left, mut right) = color_span(data, seed, x, y, false);
    let (mut top, mut bottom) = color_span(data, seed, x, y, true);
    for sx in [left + 1, right - 2] {
        if left < sx && sx < right {
            let (start, end) = color_span(data, seed, sx, y, true);
            top = top.min(start);
            bottom = bottom.max(end);
        }
    }
    for sy in [top + 1, bottom - 2] {
        if top < sy && sy < bottom {
            let (start, end) = color_span(data, seed, x, sy, false);
            left = left.min(start);
            right = right.max(end);
        }
    }
    let rect = PhysRect::from_edges(left, top, right, bottom);
    if rect.w < 4 || rect.h < 4 || (left == 0 && right == width && top == 0 && bottom == height) {
        return None;
    }
    let color = |cx, cy| px_bgr(&data.bgra, width as usize, cx as usize, cy as usize);
    let mut weakest = 1.0_f32;
    for (vertical, edge, outside, start, len) in [
        (true, left, left - 1, top, rect.h), (true, right - 1, right, top, rect.h),
        (false, top, top - 1, left, rect.w), (false, bottom - 1, bottom, left, rect.w),
    ] {
        let (limit, origin, full) = if vertical { (width, data.ox, data.full_w) } else { (height, data.oy, data.full_h) };
        let at_end = outside < 0 || outside >= limit;
        if at_end && (0..full as i32).contains(&(outside + origin)) {
            return None;
        }
        let samples = len.min(16);
        let hits = (0..samples).filter(|i| {
            let along = start + ((2 * i + 1) * len) / (2 * samples);
            let pixel = |across| if vertical { color(across, along) } else { color(along, across) };
            let inside = pixel(edge);
            bgr_matches(inside, seed) && (at_end || !bgr_matches(pixel(outside), inside))
        }).count();
        weakest = weakest.min(hits as f32 / samples as f32);
        if weakest < 0.75 {
            return None;
        }
    }
    let snapped = if prep::vision_v3_enabled() {
        border_ring_snap(data, rect, local_occ)
    } else {
        rect
    };
    Some((snapped, weakest))
}

/// 200% DPI 등 `1..=6px` 균일 보더 링의 내벽(padding-box)에 스냅된 후보를 바깥 외벽(border-box)으로 확장한다(`BUG-U07`).
pub(crate) fn border_ring_snap(data: &PrepData, r: PhysRect, local_occ: &[PhysRect]) -> PhysRect {
    if !prep::vision_v3_enabled() || data.is_empty() || r.w < 12 || r.h < 12 {
        return r;
    }
    let Some(right) = r.x.checked_add(r.w) else {
        return r;
    };
    let Some(bottom) = r.y.checked_add(r.h) else {
        return r;
    };
    let rw = data.rw as i32;
    let rh = data.rh as i32;
    let w_img = data.rw as usize;
    if rw <= 0 || rh <= 0 || data.bgra.len() < w_img.saturating_mul(data.rh as usize).saturating_mul(4) {
        return r;
    }
    let luma_at_xy = |x: i32, y: i32| -> i32 {
        let px = px_bgr(&data.bgra, w_img, x as usize, y as usize);
        (px[2] as i32 * 77 + px[1] as i32 * 150 + px[0] as i32 * 29) >> 8
    };
    let occ_l = !local_occ.is_empty() && ladder::v_line_touches_occluders(r.x, r.y, bottom, local_occ, OCCLUDER_EDGE_TOL);
    let occ_r = !local_occ.is_empty() && ladder::v_line_touches_occluders(right, r.y, bottom, local_occ, OCCLUDER_EDGE_TOL);
    let occ_t = !local_occ.is_empty() && ladder::h_line_touches_occluders(r.y, r.x, right, local_occ, OCCLUDER_EDGE_TOL);
    let occ_b = !local_occ.is_empty() && ladder::h_line_touches_occluders(bottom, r.x, right, local_occ, OCCLUDER_EDGE_TOL);

    for width in (1i32..=6).rev() {
        // 4변 각각에 대해 깊이 1..=width 밴드가 균일 색이고 안쪽(inner) 및 바깥쪽(depth = width+1)과 뚜렷이 다른지 판정
        let check_side = |side: u8, blocked: bool| -> Option<i32> {
            if blocked {
                return None;
            }
            let axis_len = match side {
                0 | 1 => rh,
                _ => rw,
            };
            let (raw0, raw1) = match side {
                0 | 1 => (r.y.saturating_add(r.h / 4), bottom.saturating_sub(r.h / 4)),
                _ => (r.x.saturating_add(r.w / 4), right.saturating_sub(r.w / 4)),
            };
            if axis_len <= 0 || raw1 <= 0 || raw0 >= axis_len {
                return None;
            }
            let span0 = raw0.clamp(0, axis_len);
            let span1 = raw1.clamp(0, axis_len);
            if span1 <= span0 + 2 {
                return None;
            }
            let samples = 5i32;
            let mut sum_ring = 0i32;
            let mut valid = 0i32;
            for s in 0..samples {
                let along = span0 + (((2 * s + 1) as i64 * (span1 - span0) as i64) / (2 * samples as i64)) as i32;
                if along < 0 || along >= axis_len {
                    return None;
                }
                let mut band_min = i32::MAX;
                let mut band_max = i32::MIN;
                let mut band_sum = 0i32;
                let (inner, edge_val, outer, outer2) = match side {
                    0 => {
                        if r.x < width + 2 || r.x >= rw.saturating_sub(1) { return None; }
                        let mut edge_v = 0;
                        for d in 1..=width {
                            let yv = luma_at_xy(r.x - d, along);
                            band_min = band_min.min(yv);
                            band_max = band_max.max(yv);
                            band_sum += yv;
                            if d == width {
                                edge_v = yv;
                            }
                        }
                        (
                            luma_at_xy(r.x + 1, along),
                            edge_v,
                            luma_at_xy(r.x - width - 1, along),
                            luma_at_xy(r.x - width - 2, along),
                        )
                    }
                    1 => {
                        if right < 2 || right >= rw.saturating_sub(width + 1) { return None; }
                        let mut edge_v = 0;
                        for d in 0..width {
                            let yv = luma_at_xy(right + d, along);
                            band_min = band_min.min(yv);
                            band_max = band_max.max(yv);
                            band_sum += yv;
                            if d == width - 1 {
                                edge_v = yv;
                            }
                        }
                        (
                            luma_at_xy(right - 2, along),
                            edge_v,
                            luma_at_xy(right + width, along),
                            luma_at_xy(right + width + 1, along),
                        )
                    }
                    2 => {
                        if r.y < width + 2 || r.y >= rh.saturating_sub(1) { return None; }
                        let mut edge_v = 0;
                        for d in 1..=width {
                            let yv = luma_at_xy(along, r.y - d);
                            band_min = band_min.min(yv);
                            band_max = band_max.max(yv);
                            band_sum += yv;
                            if d == width {
                                edge_v = yv;
                            }
                        }
                        (
                            luma_at_xy(along, r.y + 1),
                            edge_v,
                            luma_at_xy(along, r.y - width - 1),
                            luma_at_xy(along, r.y - width - 2),
                        )
                    }
                    _ => {
                        if bottom < 2 || bottom >= rh.saturating_sub(width + 1) { return None; }
                        let mut edge_v = 0;
                        for d in 0..width {
                            let yv = luma_at_xy(along, bottom + d);
                            band_min = band_min.min(yv);
                            band_max = band_max.max(yv);
                            band_sum += yv;
                            if d == width - 1 {
                                edge_v = yv;
                            }
                        }
                        (
                            luma_at_xy(along, bottom - 2),
                            edge_v,
                            luma_at_xy(along, bottom + width),
                            luma_at_xy(along, bottom + width + 1),
                        )
                    }
                };
                let avg = band_sum / width;
                let step_out = (edge_val - outer).abs();
                let slope_out = (outer - outer2).abs();
                // 균일 단색 보더 띠(밴드 내 편차 ≤ 6) + 안쪽·바깥쪽 모두와 날카로운 계단 대비(그림자 경사 배제)
                if (band_max - band_min) <= 6
                    && (avg - inner).abs() >= 14
                    && step_out >= 14
                    && step_out >= 2 * slope_out.max(1)
                {
                    sum_ring += avg;
                    valid += 1;
                }
            }
            (valid >= 4).then(|| sum_ring / valid)
        };

        let sides = [
            check_side(0, occ_l),
            check_side(1, occ_r),
            check_side(2, occ_t),
            check_side(3, occ_b),
        ];
        let mut matched_buf = [0i32; 4];
        let mut matched_len = 0usize;
        for val in sides.into_iter().flatten() {
            matched_buf[matched_len] = val;
            matched_len += 1;
        }
        if matched_len >= 3 {
            let slice = &matched_buf[..matched_len];
            let min_l = slice.iter().copied().min().unwrap();
            let max_l = slice.iter().copied().max().unwrap();
            if max_l - min_l <= 18 {
                let nl = if sides[0].is_some() { r.x - width } else { r.x };
                let nr = if sides[1].is_some() { right + width } else { right };
                let nt = if sides[2].is_some() { r.y - width } else { r.y };
                let nb = if sides[3].is_some() { bottom + width } else { bottom };
                let cand = PhysRect::from_edges(nl, nt, nr, nb);
                if local_occ.is_empty() || !ladder::rect_touches_occluders(cand, local_occ, OCCLUDER_EDGE_TOL) {
                    return cand;
                }
            }
        }
    }
    r
}

/// ROI 내부 좌표 `(lx, ly)`에서 평탄 영역 바운딩 박스(ROI 좌표)를 찾는다.
/// 예산을 초과하면 영역이 잘린 것이므로 `None`을 돌려준다.
pub(crate) fn find_flat_region(data: &PrepData, lx: i32, ly: i32) -> Option<PhysRect> {
    if data.is_empty() || lx < 0 || ly < 0 || lx >= data.rw as i32 || ly >= data.rh as i32 {
        return None;
    }
    let w = data.rw as usize;
    let h = data.rh as usize;
    let row_bytes = w * 4;
    let sx = lx as usize;
    let sy = ly as usize;

    let seed_off = sy * row_bytes + sx * 4;
    let b0 = data.bgra[seed_off];
    let g0 = data.bgra[seed_off + 1];
    let r0 = data.bgra[seed_off + 2];

    let mut visited = TileBitset::new(w, h);
    let mut stack: Vec<(usize, usize)> = Vec::with_capacity(256);
    stack.push((sx, sy));

    let mut min_x = sx;
    let mut max_x = sx;
    let mut min_y = sy;
    let mut max_y = sy;
    let mut filled: usize = 0;
    let v3 = prep::vision_v3_enabled();
    let max_budget = if v3 { 500_000 } else { FLAT_PIXEL_BUDGET };

    while let Some((px, py)) = stack.pop() {
        if visited.is_set(px, py) {
            continue;
        }
        let row = &data.bgra[py * row_bytes..(py + 1) * row_bytes];
        if !color_matches(row, px, b0, g0, r0) {
            continue;
        }

        // 약경계 배리어 클램프: 이진 탐색 + 양방향 첫 적중 중단 O(log N)
        let (x_lo_limit, x_hi_limit) = if v3 && !data.weak_v_nonempty_xs.is_empty() {
            let py_u = py as u16;
            let seg_covers_y = |segs: &[prep::Seg]| -> bool {
                let idx = segs.partition_point(|s| s.end <= py_u);
                segs.get(idx).is_some_and(|s| s.start <= py_u)
            };
            let pos = data.weak_v_nonempty_xs.partition_point(|&vx| (vx as usize) <= px);
            let mut lo = 0usize;
            for &vx in data.weak_v_nonempty_xs[..pos].iter().rev() {
                if seg_covers_y(data.weak_v_col_segs(vx)) {
                    lo = vx as usize;
                    break;
                }
            }
            let mut hi = w;
            for &vx in &data.weak_v_nonempty_xs[pos..] {
                if seg_covers_y(data.weak_v_col_segs(vx)) {
                    hi = vx as usize;
                    break;
                }
            }
            (lo, hi)
        } else {
            (0, w)
        };

        // 한 줄에서 같은 색이 이어진 구간은 한 번에 전부 표시한다.
        // 시작점이 미방문이면 양 끝을 찾는 동안 같은 구간에 방문한 점은 없다.
        let mut x_left = px;
        while x_left > x_lo_limit && color_matches(row, x_left - 1, b0, g0, r0) {
            x_left -= 1;
        }
        // 오른쪽 끝까지 확장
        let mut x_right = px;
        while x_right + 1 < x_hi_limit && color_matches(row, x_right + 1, b0, g0, r0) {
            x_right += 1;
        }

        let span_len = x_right - x_left + 1;
        filled += span_len;
        if filled > max_budget {
            return None;
        }

        visited.set_span(x_left, x_right, py);

        if x_left < min_x {
            min_x = x_left;
        }
        if x_right > max_x {
            max_x = x_right;
        }
        if py < min_y {
            min_y = py;
        }
        if py > max_y {
            max_y = py;
        }

        // 위·아래 행의 연속 구간 시작점만 스택에 넣기(약경계 가로 배리어 O(1) 투포인터 스캔)
        if py > 0 {
            let up_row = &data.bgra[(py - 1) * row_bytes..py * row_bytes];
            let h_bars = if v3 { data.weak_h_row_segs(py as i32) } else { &[] };
            scan_adj_row(up_row, py - 1, x_left, x_right, b0, g0, r0, h_bars, &visited, &mut stack);
        }
        if py + 1 < h {
            let dn_row = &data.bgra[(py + 1) * row_bytes..(py + 2) * row_bytes];
            let h_bars = if v3 { data.weak_h_row_segs(py as i32 + 1) } else { &[] };
            scan_adj_row(dn_row, py + 1, x_left, x_right, b0, g0, r0, h_bars, &visited, &mut stack);
        }
    }

    let rect = PhysRect::from_edges(min_x as i32, min_y as i32, (max_x + 1) as i32, (max_y + 1) as i32);
    if rect.w < 4 || rect.h < 4 || rect.area() < 16 {
        return None;
    }
    Some(rect)
}

#[allow(clippy::too_many_arguments)]
fn scan_adj_row(
    row: &[u8],
    py_adj: usize,
    x_left: usize,
    x_right: usize,
    b0: u8,
    g0: u8,
    r0: u8,
    h_bars: &[prep::Seg],
    visited: &TileBitset,
    stack: &mut Vec<(usize, usize)>,
) {
    let mut bar_idx = if h_bars.is_empty() {
        0
    } else {
        let xl = x_left as u16;
        h_bars.partition_point(|s| s.end <= xl)
    };
    let mut in_run = false;
    for x in x_left..=x_right {
        let blocked = if bar_idx < h_bars.len() {
            let xu = x as u16;
            while bar_idx < h_bars.len() && h_bars[bar_idx].end <= xu {
                bar_idx += 1;
            }
            bar_idx < h_bars.len() && h_bars[bar_idx].start <= xu
        } else {
            false
        };
        let ok = !blocked && !visited.is_set(x, py_adj) && color_matches(row, x, b0, g0, r0);
        if ok && !in_run {
            stack.push((x, py_adj));
            in_run = true;
        } else if !ok {
            in_run = false;
        }
    }
}

// ─────────────── R2-CAP-3: 이미지 요소 실제 그림 가장자리 재측정 ───────────────

const MIN_REFINE_SIDE: i32 = 16;
const MIN_REFINED_SIDE: i32 = 8;
const SIDE_FLAT_RATIO: f32 = 0.85;
const OUTSIDE_CONFIRM_RATIO: f32 = 0.50;
const MAX_SHADOW_SPREAD: u8 = 24;
const SHADOW_MAX_ENTRY_DROP: i32 = 9;
const SHADOW_MAX_LUMA_DROP: i32 = 18;
const SHADOW_MAX_CH_DROP: u8 = 20;
const SHADOW_MIN_SCALE: f32 = 0.45;
const SHADOW_CHROMA_TOL: f32 = 8.0;
const MIN_REMAINING_AREA_RATIO: f64 = 0.15;

#[inline]
fn px_bgr(bgra: &[u8], w: usize, x: usize, y: usize) -> [u8; 3] {
    let off = (y * w + x) * 4;
    [bgra[off], bgra[off + 1], bgra[off + 2]]
}

#[inline]
fn bgr_matches(a: [u8; 3], b: [u8; 3]) -> bool {
    a[0].abs_diff(b[0]) <= FLAT_TOLERANCE
        && a[1].abs_diff(b[1]) <= FLAT_TOLERANCE
        && a[2].abs_diff(b[2]) <= FLAT_TOLERANCE
}

#[inline]
fn bgr_luma(c: [u8; 3]) -> u8 {
    ((29u32 * c[0] as u32 + 150u32 * c[1] as u32 + 77u32 * c[2] as u32) >> 8) as u8
}

/// 부드러운 드롭 그림자 픽셀 판정: 바탕색을 어둡게 곱한 무채색 감쇠 범위만 허용한다.
#[inline]
fn is_shadow_pixel(q: [u8; 3], bg: [u8; 3]) -> bool {
    if q[0] > bg[0].saturating_add(FLAT_TOLERANCE)
        || q[1] > bg[1].saturating_add(FLAT_TOLERANCE)
        || q[2] > bg[2].saturating_add(FLAT_TOLERANCE)
    {
        return false;
    }
    let luma_bg = bgr_luma(bg);
    if luma_bg < 12 {
        return false;
    }
    let luma_q = bgr_luma(q);
    let scale = luma_q as f32 / luma_bg as f32;
    if !(SHADOW_MIN_SCALE..=1.02).contains(&scale) {
        return false;
    }
    (q[0] as f32 - bg[0] as f32 * scale).abs() <= SHADOW_CHROMA_TOL
        && (q[1] as f32 - bg[1] as f32 * scale).abs() <= SHADOW_CHROMA_TOL
        && (q[2] as f32 - bg[2] as f32 * scale).abs() <= SHADOW_CHROMA_TOL
}

/// 그림자 전이 단조성(밝기 역전 금지 + 급경사에서 정지). `max_drop`으로 진입/내부 스텝 낙차를 제어한다.
#[inline]
fn shadow_step_ok(p: [u8; 3], q: [u8; 3], max_drop: i32) -> bool {
    let lp = bgr_luma(p) as i32;
    let lq = bgr_luma(q) as i32;
    // 밝아지면(그림자 넘어 그림 밝은 가장자리로 진입) 차단
    if lq > lp + 2 {
        return false;
    }
    let drop = lp - lq;
    if drop > max_drop || drop >= GRAD_THRESHOLD as i32 {
        return false;
    }
    p[0].abs_diff(q[0]) <= SHADOW_MAX_CH_DROP
        && p[1].abs_diff(q[1]) <= SHADOW_MAX_CH_DROP
        && p[2].abs_diff(q[2]) <= SHADOW_MAX_CH_DROP
}

/// 변 위의 색들을 샘플링해 대표 색과 일치 비율(>= 0.85) 및 양 끝 모서리 일치 여부를 확인한다.
/// 가려 잘린 인접 변 쪽 끝(`check_start`/`check_end == false`)은 모서리 검사를 건너뛴다.
fn dominant_side_bg(samples: &[[u8; 3]], check_start: bool, check_end: bool) -> Option<[u8; 3]> {
    if samples.len() < 4 {
        return None;
    }
    let step = (samples.len() / 32).max(1);
    let mut best_c = samples[0];
    let mut best_votes = 0usize;
    for i in (0..samples.len()).step_by(step) {
        let cand = samples[i];
        let votes = samples.iter().step_by(step).filter(|&&s| bgr_matches(s, cand)).count();
        if votes > best_votes {
            best_votes = votes;
            best_c = cand;
        }
    }
    let matched = samples.iter().filter(|&&s| bgr_matches(s, best_c)).count();
    if (matched as f32 / samples.len() as f32) < SIDE_FLAT_RATIO {
        return None;
    }
    // 여백 없는 둥근 모서리 그림 오탐 방지: 양 끝 모서리 구간(3 px)에도 대표 색이 닿아야 여백 변으로 인정
    let end_span = samples.len().min(3);
    let start_slice = &samples[..end_span];
    let end_slice = &samples[samples.len() - end_span..];
    let start_ok = !check_start || start_slice.iter().any(|&s| bgr_matches(s, best_c));
    let end_ok = !check_end || end_slice.iter().any(|&s| bgr_matches(s, best_c));
    if start_ok && end_ok {
        return Some(best_c);
    }
    // 한쪽 끝은 바탕과 일치하고 다른 한쪽 끝만 앞 창 그림자 감쇠 범위에 놓인 경우 허용
    if check_start && check_end {
        let start_bg = start_slice.iter().any(|&s| bgr_matches(s, best_c));
        let end_bg = end_slice.iter().any(|&s| bgr_matches(s, best_c));
        let start_shadow = start_slice.iter().any(|&s| is_shadow_pixel(s, best_c));
        let end_shadow = end_slice.iter().any(|&s| is_shadow_pixel(s, best_c));
        if (start_bg && end_shadow) || (end_bg && start_shadow) {
            return Some(best_c);
        }
    }
    None
}

/// 앞 창(`occluders`, ROI 좌표)에 가려 잘린 변은 여백 찾기를 건너뛰고 나머지 변의 여백·그림자를 걷어낸다(R2-CAP-2·3).
pub(crate) fn refine_image_bounds_with_occluders(
    data: &PrepData,
    local_rect: PhysRect,
    occluders: &[PhysRect],
) -> PhysRect {
    if data.is_empty() {
        return local_rect;
    }
    let Some(clipped) = local_rect.intersect(&PhysRect::new(0, 0, data.rw as i32, data.rh as i32)) else {
        return local_rect;
    };
    if clipped.w < MIN_REFINE_SIDE || clipped.h < MIN_REFINE_SIDE {
        return local_rect;
    }

    // 접근성 그림 여백에 옆 도형이 걸쳐도 네 변이 확인된 단색 그림은
    // 자체 경계로 잰다. 하늘처럼 그림의 한쪽에만 닿는 영역은 제외한다.
    if occluders.is_empty() {
        if let Some((r, _)) = solid_box(data, clipped.x + clipped.w / 2, clipped.y + clipped.h / 2, occluders) {
            if r.x > clipped.x && r.y > clipped.y && r.right() < clipped.right() && r.bottom() < clipped.bottom()
                && r.area() as f64 >= clipped.area() as f64 * 0.6 {
                return r;
            }
        }
    }

    let w = data.rw as usize;
    let h = data.rh as usize;
    let lx0 = clipped.x;
    let ly0 = clipped.y;
    let lx1 = clipped.right();
    let ly1 = clipped.bottom();
    let rx0 = lx0 as usize;
    let ry0 = ly0 as usize;
    let rx1 = lx1 as usize;
    let ry1 = ly1 as usize;
    let bw = rx1 - rx0;
    let bh = ry1 - ry0;

    // 4변(0=위, 1=아래, 2=왼쪽, 3=오른쪽)의 앞 창 가림 여부 및 경계 ±2 px 그림자·테두리 오염 마진 계산
    let occluded = if occluders.is_empty() {
        [false; 4]
    } else {
        [
            ladder::h_line_touches_occluders(ly0, lx0, lx1, occluders, OCCLUDER_EDGE_TOL),
            ladder::h_line_touches_occluders(ly1, lx0, lx1, occluders, OCCLUDER_EDGE_TOL),
            ladder::v_line_touches_occluders(lx0, ly0, ly1, occluders, OCCLUDER_EDGE_TOL),
            ladder::v_line_touches_occluders(lx1, ly0, ly1, occluders, OCCLUDER_EDGE_TOL),
        ]
    };
    let mut margin = [0usize; 4];
    for o in occluders {
        if o.right() > lx0 && o.x < lx1 {
            if occluded[0] && o.y < ly0 && (ly0 - o.bottom()).abs() <= OCCLUDER_EDGE_TOL {
                let m = (o.bottom() + OCCLUDER_EDGE_TOL - ly0).clamp(0, OCCLUDER_EDGE_TOL) as usize;
                margin[0] = margin[0].max(m);
            }
            if occluded[1] && o.bottom() > ly1 && (o.y - ly1).abs() <= OCCLUDER_EDGE_TOL {
                let m = (ly1 - (o.y - OCCLUDER_EDGE_TOL)).clamp(0, OCCLUDER_EDGE_TOL) as usize;
                margin[1] = margin[1].max(m);
            }
        }
        if o.bottom() > ly0 && o.y < ly1 {
            if occluded[2] && o.x < lx0 && (lx0 - o.right()).abs() <= OCCLUDER_EDGE_TOL {
                let m = (o.right() + OCCLUDER_EDGE_TOL - lx0).clamp(0, OCCLUDER_EDGE_TOL) as usize;
                margin[2] = margin[2].max(m);
            }
            if occluded[3] && o.right() > lx1 && (o.x - lx1).abs() <= OCCLUDER_EDGE_TOL {
                let m = (lx1 - (o.x - OCCLUDER_EDGE_TOL)).clamp(0, OCCLUDER_EDGE_TOL) as usize;
                margin[3] = margin[3].max(m);
            }
        }
    }

    let x_start = margin[2];
    let x_end = bw.saturating_sub(margin[3]);
    let y_start = margin[0];
    let y_end = bh.saturating_sub(margin[1]);
    if x_end <= x_start + 4 || y_end <= y_start + 4 {
        return local_rect;
    }

    // 가려지지 않은 변만 샘플링(가려 잘린 변은 여백 후보·시드에서 제외)
    let top_s: Option<Vec<[u8; 3]>> = (!occluded[0])
        .then(|| (rx0 + x_start..rx0 + x_end).map(|x| px_bgr(&data.bgra, w, x, ry0 + y_start)).collect());
    let bot_s: Option<Vec<[u8; 3]>> = (!occluded[1])
        .then(|| (rx0 + x_start..rx0 + x_end).map(|x| px_bgr(&data.bgra, w, x, ry0 + y_end - 1)).collect());
    let left_s: Option<Vec<[u8; 3]>> = (!occluded[2])
        .then(|| (ry0 + y_start..ry0 + y_end).map(|y| px_bgr(&data.bgra, w, rx0 + x_start, y)).collect());
    let right_s: Option<Vec<[u8; 3]>> = (!occluded[3])
        .then(|| (ry0 + y_start..ry0 + y_end).map(|y| px_bgr(&data.bgra, w, rx0 + x_end - 1, y)).collect());

    let side_bgs = [
        top_s.as_deref().and_then(|s| dominant_side_bg(s, !occluded[2], !occluded[3])),
        bot_s.as_deref().and_then(|s| dominant_side_bg(s, !occluded[2], !occluded[3])),
        left_s.as_deref().and_then(|s| dominant_side_bg(s, !occluded[0], !occluded[1])),
        right_s.as_deref().and_then(|s| dominant_side_bg(s, !occluded[0], !occluded[1])),
    ];

    // 외부 배경 일치 또는 다변 일치 확인(한쪽 끝만 단색인 하늘 사진 오탐 방지)
    let span_w = (x_end - x_start) as f32;
    let span_h = (y_end - y_start) as f32;
    let mut confirmed = [false; 4];
    for (i, side_opt) in side_bgs.iter().enumerate() {
        let Some(bg) = *side_opt else { continue };
        let matches_other = side_bgs
            .iter()
            .enumerate()
            .any(|(j, ob)| j != i && ob.is_some_and(|c| bgr_matches(bg, c)));
        if matches_other {
            confirmed[i] = true;
            continue;
        }
        let outside_match = match i {
            0 if !occluded[0] && ry0 > 0 => {
                let cnt = (rx0 + x_start..rx0 + x_end)
                    .filter(|&x| bgr_matches(px_bgr(&data.bgra, w, x, ry0 - 1), bg))
                    .count();
                cnt as f32 / span_w >= OUTSIDE_CONFIRM_RATIO
            }
            1 if !occluded[1] && ry1 < h => {
                let cnt = (rx0 + x_start..rx0 + x_end)
                    .filter(|&x| bgr_matches(px_bgr(&data.bgra, w, x, ry1), bg))
                    .count();
                cnt as f32 / span_w >= OUTSIDE_CONFIRM_RATIO
            }
            2 if !occluded[2] && rx0 > 0 => {
                let cnt = (ry0 + y_start..ry0 + y_end)
                    .filter(|&y| bgr_matches(px_bgr(&data.bgra, w, rx0 - 1, y), bg))
                    .count();
                cnt as f32 / span_h >= OUTSIDE_CONFIRM_RATIO
            }
            3 if !occluded[3] && rx1 < w => {
                let cnt = (ry0 + y_start..ry0 + y_end)
                    .filter(|&y| bgr_matches(px_bgr(&data.bgra, w, rx1, y), bg))
                    .count();
                cnt as f32 / span_h >= OUTSIDE_CONFIRM_RATIO
            }
            _ => false,
        };
        confirmed[i] = outside_match;
    }

    if !confirmed.iter().any(|&c| c) {
        return local_rect;
    }

    // 확정 배경색 목록 수집(중복 제거)
    let mut bgs: Vec<[u8; 3]> = Vec::with_capacity(4);
    for (i, &ok) in confirmed.iter().enumerate() {
        if ok {
            if let Some(bg) = side_bgs[i] {
                if !bgs.iter().any(|&b| bgr_matches(b, bg)) {
                    bgs.push(bg);
                }
            }
        }
    }
    if bgs.is_empty() {
        return local_rect;
    }

    let total_cells = bw * bh;
    let mut visited = vec![0u64; total_cells.div_ceil(64)];
    let is_vis = |v: &[u64], lx: usize, ly: usize| -> bool {
        let idx = ly * bw + lx;
        (v[idx >> 6] & (1u64 << (idx & 63))) != 0
    };
    let set_vis = |v: &mut [u64], lx: usize, ly: usize| {
        let idx = ly * bw + lx;
        v[idx >> 6] |= 1u64 << (idx & 63);
    };

    let mut bg_q: VecDeque<(usize, usize, u8)> = VecDeque::with_capacity(bw + bh);
    let mut shadow_q: VecDeque<(usize, usize, u8, u8)> = VecDeque::new();
    let mut filled = 0usize;

    let mut seed_px = |lx: usize, ly: usize, bg_idx: usize| {
        if is_vis(&visited, lx, ly) {
            return;
        }
        let px = px_bgr(&data.bgra, w, rx0 + lx, ry0 + ly);
        if bgr_matches(px, bgs[bg_idx]) {
            set_vis(&mut visited, lx, ly);
            bg_q.push_back((lx, ly, bg_idx as u8));
            filled += 1;
        }
    };

    for (side_idx, &ok) in confirmed.iter().enumerate() {
        if !ok {
            continue;
        }
        let side_bg = side_bgs[side_idx].unwrap();
        let bg_idx = bgs.iter().position(|&b| bgr_matches(b, side_bg)).unwrap_or(0);
        match side_idx {
            0 => (x_start..x_end).for_each(|lx| seed_px(lx, y_start, bg_idx)),
            1 => (x_start..x_end).for_each(|lx| seed_px(lx, y_end - 1, bg_idx)),
            2 => (y_start..y_end).for_each(|ly| seed_px(x_start, ly, bg_idx)),
            _ => (y_start..y_end).for_each(|ly| seed_px(x_end - 1, ly, bg_idx)),
        }
    }

    // 1단계: 평탄 여백 확장 + 접한 부드러운 그림자 시작점 수집
    while let Some((lx, ly, bg_i)) = bg_q.pop_front() {
        let bg = bgs[bg_i as usize];
        let p_px = px_bgr(&data.bgra, w, rx0 + lx, ry0 + ly);
        let neighbors = [
            (lx > x_start).then(|| (lx - 1, ly)),
            (lx + 1 < x_end).then(|| (lx + 1, ly)),
            (ly > y_start).then(|| (lx, ly - 1)),
            (ly + 1 < y_end).then(|| (lx, ly + 1)),
        ];
        for n in neighbors.into_iter().flatten() {
            if is_vis(&visited, n.0, n.1) {
                continue;
            }
            let q_px = px_bgr(&data.bgra, w, rx0 + n.0, ry0 + n.1);
            if bgr_matches(q_px, bg) {
                set_vis(&mut visited, n.0, n.1);
                bg_q.push_back((n.0, n.1, bg_i));
                filled += 1;
                if filled > FLAT_PIXEL_BUDGET {
                    return local_rect;
                }
            } else if is_shadow_pixel(q_px, bg) && shadow_step_ok(p_px, q_px, SHADOW_MAX_ENTRY_DROP) {
                set_vis(&mut visited, n.0, n.1);
                shadow_q.push_back((n.0, n.1, 1, bg_i));
                filled += 1;
                if filled > FLAT_PIXEL_BUDGET {
                    return local_rect;
                }
            }
        }
    }

    // 2단계: 부드러운 그림자 감쇠 영역 확장(여백 색 재진입 금지)
    while let Some((lx, ly, d, bg_i)) = shadow_q.pop_front() {
        if d >= MAX_SHADOW_SPREAD {
            continue;
        }
        let bg = bgs[bg_i as usize];
        let p_px = px_bgr(&data.bgra, w, rx0 + lx, ry0 + ly);
        let neighbors = [
            (lx > x_start).then(|| (lx - 1, ly)),
            (lx + 1 < x_end).then(|| (lx + 1, ly)),
            (ly > y_start).then(|| (lx, ly - 1)),
            (ly + 1 < y_end).then(|| (lx, ly + 1)),
        ];
        for n in neighbors.into_iter().flatten() {
            if is_vis(&visited, n.0, n.1) {
                continue;
            }
            let q_px = px_bgr(&data.bgra, w, rx0 + n.0, ry0 + n.1);
            if bgr_matches(q_px, bg) {
                continue;
            }
            if is_shadow_pixel(q_px, bg) && shadow_step_ok(p_px, q_px, SHADOW_MAX_LUMA_DROP) {
                set_vis(&mut visited, n.0, n.1);
                shadow_q.push_back((n.0, n.1, d + 1, bg_i));
                filled += 1;
                if filled > FLAT_PIXEL_BUDGET {
                    return local_rect;
                }
            }
        }
    }

    // 미방문(전경 그림) 픽셀의 최소 바운딩 박스 계산(마진 제외한 내부 영역 기준)
    let mut min_x = x_end;
    let mut max_x = x_start;
    let mut min_y = y_end;
    let mut max_y = y_start;
    let mut any_fg = false;
    for ly in y_start..y_end {
        for lx in x_start..x_end {
            if !is_vis(&visited, lx, ly) {
                any_fg = true;
                min_x = min_x.min(lx);
                max_x = max_x.max(lx);
                min_y = min_y.min(ly);
                max_y = max_y.max(ly);
            }
        }
    }
    if !any_fg {
        return local_rect;
    }

    // 앞 창 경계 ±2 px 마진 때문에 안쪽으로 밀린 전경 변은 원래 잘린 경계로 복원
    if occluded[0] && min_y == y_start {
        min_y = 0;
    }
    if occluded[1] && max_y + 1 == y_end {
        max_y = bh - 1;
    }
    if occluded[2] && min_x == x_start {
        min_x = 0;
    }
    if occluded[3] && max_x + 1 == x_end {
        max_x = bw - 1;
    }

    let refined = PhysRect::from_edges(
        (rx0 + min_x) as i32,
        (ry0 + min_y) as i32,
        (rx0 + max_x + 1) as i32,
        (ry0 + max_y + 1) as i32,
    );
    if refined.w < MIN_REFINED_SIDE
        || refined.h < MIN_REFINED_SIDE
        || (refined.area() as f64) < (clipped.area() as f64) * MIN_REMAINING_AREA_RATIO
    {
        return local_rect;
    }
    refined
}
