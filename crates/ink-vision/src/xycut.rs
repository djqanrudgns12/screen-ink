//! v3 재귀 `XY-Cut` 분할 엔진: 창 및 고신뢰 닫힌 컨테이너(±4 px 저대비·헤어라인 포함)를
//! 하향식으로 절단해 좌·우 패널, 헤더, 영상/조작 막대 분할 후보를 찾는다.

use crate::ladder::{h_line_touches_occluders, v_line_touches_occluders, OCCLUDER_EDGE_TOL};
use crate::prep::{self, PrepData, Seg};
use crate::VCandidate;
use crate::VKind;
use ink_domain::geometry::PhysRect;

const MAX_SPLIT_DEPTH: u8 = 4;
const MIN_SPLIT_SIDE: i32 = 36;
const MIN_CHILD_SIDE: i32 = 16;
const MIN_LINE_LEN_RATIO: f64 = 0.72;
const MIN_JUNCTION_SCORE: f64 = 1.0;
const MIN_CUT_QUALITY: f64 = 0.75;

#[derive(Clone, Copy)]
struct CutCandidate {
    horizontal: bool,
    coord: i32,
    quality: f64,
}

fn merge_interval_coverage(segs_a: &[Seg], segs_b: &[Seg], lo: i32, hi: i32) -> (i32, bool, bool) {
    if hi <= lo {
        return (0, false, false);
    }
    let mut ia = segs_a.partition_point(|s| (s.end as i32) <= lo);
    let mut ib = segs_b.partition_point(|s| (s.end as i32) <= lo);
    let mut has_any = false;
    let mut first_start = 0i32;
    let mut cur_a = 0i32;
    let mut cur_b = 0i32;
    let mut covered = 0i32;

    loop {
        let next_a = segs_a.get(ia).and_then(|s| {
            let a = (s.start as i32).max(lo);
            (a < hi).then(|| (a, (s.end as i32).min(hi)))
        });
        let next_b = segs_b.get(ib).and_then(|s| {
            let a = (s.start as i32).max(lo);
            (a < hi).then(|| (a, (s.end as i32).min(hi)))
        });
        let (a, b) = match (next_a, next_b) {
            (Some(va), Some(vb)) => {
                if va.0 <= vb.0 {
                    ia += 1;
                    va
                } else {
                    ib += 1;
                    vb
                }
            }
            (Some(va), None) => {
                ia += 1;
                va
            }
            (None, Some(vb)) => {
                ib += 1;
                vb
            }
            (None, None) => break,
        };
        if b <= a {
            continue;
        }
        if !has_any {
            has_any = true;
            first_start = a;
            cur_a = a;
            cur_b = b;
        } else if a <= cur_b + 2 {
            cur_b = cur_b.max(b);
        } else {
            covered += cur_b - cur_a;
            cur_a = a;
            cur_b = b;
        }
    }
    if !has_any {
        return (0, false, false);
    }
    covered += cur_b - cur_a;
    let last_end = cur_b;
    (covered, first_start - lo <= 4, hi - last_end <= 4)
}

#[inline]
fn sample_luma(bgra: &[u8], rw: usize, x: i32, y: i32) -> i32 {
    let off = (y as usize * rw + x as usize) * 4;
    (bgra[off + 2] as i32 * 77 + bgra[off + 1] as i32 * 150 + bgra[off] as i32 * 29) >> 8
}

#[inline]
fn chroma_diff_xy(bgra: &[u8], rw: usize, x0: i32, y0: i32, x1: i32, y1: i32) -> i32 {
    let o0 = (y0 as usize * rw + x0 as usize) * 4;
    let o1 = (y1 as usize * rw + x1 as usize) * 4;
    let db = (bgra[o0] as i32 - bgra[o1] as i32).abs();
    let dg = (bgra[o0 + 1] as i32 - bgra[o1 + 1] as i32).abs();
    let dr = (bgra[o0 + 2] as i32 - bgra[o1 + 2] as i32).abs();
    db.max(dg).max(dr)
}

fn flank_scores(data: &PrepData, horizontal: bool, coord: i32, span0: i32, span1: i32) -> (f64, f64) {
    let rw = data.rw as usize;
    let rh = data.rh as i32;
    let rw_i = data.rw as i32;
    let (cross_limit, axis_limit) = if horizontal { (rh, rw_i) } else { (rw_i, rh) };
    if data.is_empty()
        || cross_limit < 4
        || axis_limit <= 0
        || coord < 2
        || coord > cross_limit - 2
        || span0 < 0
        || span1 > axis_limit
        || span1 <= span0
    {
        return (0.0, 0.0);
    }
    let samples = 5i32;
    let len = span1 - span0;
    let mut flat_hits = 0i32;
    let mut step_hits = 0i32;
    for i in 0..samples {
        let along = span0 + (((2 * i + 1) as i64 * len as i64) / (2 * samples as i64)) as i32;
        let (ym2, ym1, y0, yp1, ch) = if horizontal {
            (
                sample_luma(&data.bgra, rw, along, coord - 2),
                sample_luma(&data.bgra, rw, along, coord - 1),
                sample_luma(&data.bgra, rw, along, coord),
                sample_luma(&data.bgra, rw, along, coord + 1),
                chroma_diff_xy(&data.bgra, rw, along, coord - 1, along, coord),
            )
        } else {
            (
                sample_luma(&data.bgra, rw, coord - 2, along),
                sample_luma(&data.bgra, rw, coord - 1, along),
                sample_luma(&data.bgra, rw, coord, along),
                sample_luma(&data.bgra, rw, coord + 1, along),
                chroma_diff_xy(&data.bgra, rw, coord - 1, along, coord, along),
            )
        };
        if (ym2 - ym1).abs() <= 3 && (y0 - yp1).abs() <= 3 {
            flat_hits += 1;
        }
        // 단차 대비 또는 w=1..3 헤어라인 대비
        let hair = (ym1 - yp1).abs() <= 3 && (ym1 - y0).abs() >= 4;
        if (ym1 - y0).abs() >= 4 || ch >= 10 || hair {
            step_hits += 1;
        }
    }
    (flat_hits as f64 / samples as f64, step_hits as f64 / samples as f64)
}

fn best_cut_in(data: &PrepData, bounds: PhysRect, occluders: &[PhysRect]) -> Option<CutCandidate> {
    let mut best: Option<CutCandidate> = None;

    // 가로 절단 후보(강·약 CSR 통합)
    if bounds.h >= MIN_SPLIT_SIDE {
        let y_min = bounds.y + MIN_CHILD_SIDE;
        let y_max = bounds.bottom() - MIN_CHILD_SIDE;
        if y_max > y_min {
            let mut ys: Vec<i32> = Vec::new();
            let p0 = data.h_nonempty_ys.partition_point(|&y| y < y_min);
            for &y in &data.h_nonempty_ys[p0..] {
                if y > y_max {
                    break;
                }
                ys.push(y);
            }
            let wp0 = data.weak_h_nonempty_ys.partition_point(|&y| y < y_min);
            for &y in &data.weak_h_nonempty_ys[wp0..] {
                if y > y_max {
                    break;
                }
                ys.push(y);
            }
            ys.sort_unstable();
            ys.dedup();
            for y in ys {
                if !occluders.is_empty() && h_line_touches_occluders(y, bounds.x, bounds.right(), occluders, OCCLUDER_EDGE_TOL) {
                    continue;
                }
                let (covered, j_l, j_r) = merge_interval_coverage(data.h_row_segs(y), data.weak_h_row_segs(y), bounds.x, bounds.right());
                let l_score = (covered as f64 / bounds.w as f64).min(1.0);
                if l_score < MIN_LINE_LEN_RATIO {
                    continue;
                }
                let j_score = (if j_l { 0.5 } else { 0.0 }) + (if j_r { 0.5 } else { 0.0 });
                if j_score < MIN_JUNCTION_SCORE {
                    continue;
                }
                let (f_score, b_score) = flank_scores(data, true, y, bounds.x, bounds.right());
                let q = 0.40 * l_score + 0.25 * j_score + 0.20 * f_score + 0.15 * b_score;
                if q >= MIN_CUT_QUALITY && best.map_or(true, |b| q > b.quality) {
                    best = Some(CutCandidate { horizontal: true, coord: y, quality: q });
                }
            }
        }
    }

    // 세로 절단 후보(강·약 CSR 통합)
    if bounds.w >= MIN_SPLIT_SIDE {
        let x_min = bounds.x + MIN_CHILD_SIDE;
        let x_max = bounds.right() - MIN_CHILD_SIDE;
        if x_max > x_min {
            let mut xs: Vec<i32> = Vec::new();
            let p0 = data.v_nonempty_xs.partition_point(|&x| x < x_min);
            for &x in &data.v_nonempty_xs[p0..] {
                if x > x_max {
                    break;
                }
                xs.push(x);
            }
            let wp0 = data.weak_v_nonempty_xs.partition_point(|&x| x < x_min);
            for &x in &data.weak_v_nonempty_xs[wp0..] {
                if x > x_max {
                    break;
                }
                xs.push(x);
            }
            xs.sort_unstable();
            xs.dedup();
            for x in xs {
                if !occluders.is_empty() && v_line_touches_occluders(x, bounds.y, bounds.bottom(), occluders, OCCLUDER_EDGE_TOL) {
                    continue;
                }
                let (covered, j_t, j_b) = merge_interval_coverage(data.v_col_segs(x), data.weak_v_col_segs(x), bounds.y, bounds.bottom());
                let l_score = (covered as f64 / bounds.h as f64).min(1.0);
                if l_score < MIN_LINE_LEN_RATIO {
                    continue;
                }
                let j_score = (if j_t { 0.5 } else { 0.0 }) + (if j_b { 0.5 } else { 0.0 });
                if j_score < MIN_JUNCTION_SCORE {
                    continue;
                }
                let (f_score, b_score) = flank_scores(data, false, x, bounds.y, bounds.bottom());
                let q = 0.40 * l_score + 0.25 * j_score + 0.20 * f_score + 0.15 * b_score;
                if q >= MIN_CUT_QUALITY && best.map_or(true, |b| q > b.quality) {
                    best = Some(CutCandidate { horizontal: false, coord: x, quality: q });
                }
            }
        }
    }

    best
}

/// 대상 컨테이너(`bounds`, ROI 좌표)를 재귀 `XY-Cut`으로 쪼개 `(lx, ly)`가 속한 분할 패널 후보를 모은다.
pub(crate) fn split_recursive(
    data: &PrepData,
    bounds: PhysRect,
    lx: i32,
    ly: i32,
    occluders: &[PhysRect],
    out: &mut Vec<VCandidate>,
    global_offset: (i32, i32),
) {
    if !prep::vision_v3_enabled() || data.is_empty() || bounds.w < MIN_SPLIT_SIDE || bounds.h < MIN_SPLIT_SIDE {
        return;
    }
    let mut cur = bounds;
    let cursor_local = ink_domain::geometry::PhysPoint { x: lx, y: ly };
    if !cur.contains(cursor_local) {
        return;
    }
    for _depth in 0..MAX_SPLIT_DEPTH {
        let Some(cut) = best_cut_in(data, cur, occluders) else {
            break;
        };
        let parent_area = cur.area();
        // 커서가 분할선 바로 위(±1px)에 걸터앉았으면 분할선을 깨고 안쪽을 고르지 않는다(Hit-Zone #3과 공조)
        let next = if cut.horizontal {
            if (ly - cut.coord).abs() <= 1 {
                break;
            }
            let top = PhysRect::from_edges(cur.x, cur.y, cur.right(), cut.coord);
            let bot = PhysRect::from_edges(cur.x, cut.coord, cur.right(), cur.bottom());
            if top.contains(cursor_local) {
                top
            } else if bot.contains(cursor_local) {
                bot
            } else {
                break;
            }
        } else {
            if (lx - cut.coord).abs() <= 1 {
                break;
            }
            let left = PhysRect::from_edges(cur.x, cur.y, cut.coord, cur.bottom());
            let right = PhysRect::from_edges(cut.coord, cur.y, cur.right(), cur.bottom());
            if left.contains(cursor_local) {
                left
            } else if right.contains(cursor_local) {
                right
            } else {
                break;
            }
        };
        if next.w < MIN_CHILD_SIDE || next.h < MIN_CHILD_SIDE || next.area() * 100 >= parent_area * 88 {
            break;
        }
        cur = next;
        let g = PhysRect::new(cur.x + global_offset.0, cur.y + global_offset.1, cur.w, cur.h);
        out.push(VCandidate { rect: g, kind: VKind::Box, support: cut.quality as f32 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prepare;

    #[test]
    fn flank_scores_경계_밖_span_및_음수_좌표에서_패닉하지_않는다() {
        let bgra = vec![240u8; 64 * 64 * 4];
        let prep = prepare(&bgra, 64, 64);
        assert_eq!(flank_scores(&prep.data, true, 10, -5, 20), (0.0, 0.0));
        assert_eq!(flank_scores(&prep.data, true, 10, 0, 80), (0.0, 0.0));
        assert_eq!(flank_scores(&prep.data, false, 10, -10, 10), (0.0, 0.0));
        assert_eq!(flank_scores(&prep.data, false, 10, 10, 70), (0.0, 0.0));
        assert_eq!(flank_scores(&prep.data, true, 10, 20, 20), (0.0, 0.0));
        assert_eq!(flank_scores(&prep.data, true, 1, 0, 64), (0.0, 0.0));
        assert_eq!(flank_scores(&prep.data, true, 63, 0, 64), (0.0, 0.0));
        assert_eq!(flank_scores(&prep.data, false, 63, 0, 64), (0.0, 0.0));
    }
}
