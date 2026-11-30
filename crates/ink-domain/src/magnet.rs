//! 모서리 자석(02 §1.4, S09): 끌어당김 8 논리 px × 배율, 붙은 뒤 12 px 넘게 움직여야 떨어진다(히스테리시스).
//! 후보 경계 = 정지 순간 모든 창·요소 사각형의 네 변 + 모니터 변 (+ V 곧은 경계). Alt를 누르는 동안 끔.

use crate::geometry::{PhysPoint, PhysRect};
use serde::{Deserialize, Serialize};

pub const GRAB_LOGICAL: f64 = 8.0;
pub const RELEASE_LOGICAL: f64 = 12.0;
/// 2D 공간 자석에서 직교 축 겹침 허용 여백(논리 px × 배율).
pub const SPAN_PAD_LOGICAL: f64 = 120.0;
/// 빠른 이동 중 신규 흡착을 억제하는 연속 표본 거리 문턱(논리 px × 배율).
pub const FAST_STEP_LOGICAL: f64 = 36.0;

/// 세로 경계 x들과 가로 경계 y들(정렬·중복 없음) + 2D 공간 필터용 사각형 목록.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edges {
    pub xs: Vec<i32>,
    pub ys: Vec<i32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rects: Vec<PhysRect>,
}

impl Edges {
    pub fn from_rects<'a>(rects: impl IntoIterator<Item = &'a PhysRect>) -> Edges {
        let mut e = Edges::default();
        for r in rects {
            e.xs.extend([r.x, r.right()]);
            e.ys.extend([r.y, r.bottom()]);
        }
        e.normalize();
        e
    }

    /// 2D 공간 자석용 후보 사각형을 저장한다(8×8 이상만 남기고 정렬·중복 제거).
    pub fn set_rects(&mut self, rects: impl IntoIterator<Item = PhysRect>) {
        self.rects.clear();
        for r in rects {
            if r.w >= 8 && r.h >= 8 {
                self.rects.push(r);
            }
        }
        self.rects.sort_unstable_by_key(|r| (r.x, r.y, r.w, r.h));
        self.rects.dedup();
    }

    pub fn extend(&mut self, xs: impl IntoIterator<Item = i32>, ys: impl IntoIterator<Item = i32>) {
        self.xs.extend(xs);
        self.ys.extend(ys);
        self.normalize();
    }

    fn normalize(&mut self) {
        self.xs.sort_unstable();
        self.xs.dedup();
        self.ys.sort_unstable();
        self.ys.dedup();
    }
}

fn nearest(sorted: &[i32], v: i32, within: i32) -> Option<i32> {
    let i = sorted.partition_point(|&x| x < v);
    [i.checked_sub(1), Some(i)]
        .into_iter()
        .flatten()
        .filter_map(|j| sorted.get(j).copied())
        .filter(|x| (x - v).abs() <= within)
        .min_by_key(|x| (x - v).abs())
}

/// 지금 붙어 있는 경계(축마다).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapState {
    pub x: Option<i32>,
    pub y: Option<i32>,
}

fn effective_scale(scale: f64) -> f64 {
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    }
}

/// 점 하나를 경계에 붙인다. `scale` = 그 모니터 배율.
pub fn snap_point(p: PhysPoint, edges: &Edges, scale: f64, state: &mut SnapState) -> PhysPoint {
    let s = effective_scale(scale);
    let grab = (GRAB_LOGICAL * s).round() as i32;
    let release = (RELEASE_LOGICAL * s).round() as i32;
    let axis = |v: i32, list: &[i32], held: &mut Option<i32>| -> i32 {
        if let Some(h) = *held {
            if (v - h).abs() <= release {
                return h;
            }
            *held = None;
        }
        match nearest(list, v, grab) {
            Some(n) => {
                *held = Some(n);
                n
            }
            None => v,
        }
    };
    PhysPoint { x: axis(p.x, &edges.xs, &mut state.x), y: axis(p.y, &edges.ys, &mut state.y) }
}

#[allow(clippy::too_many_arguments)]
fn snap_axis_spatial(
    v: i32,
    ortho_lo: i32,
    ortho_hi: i32,
    global: &[i32],
    rects: &[PhysRect],
    x_axis: bool,
    grab: i32,
    release: i32,
    allow_new_grab: bool,
    held: &mut Option<i32>,
) -> i32 {
    let active_rect = |r: &PhysRect| {
        if x_axis {
            r.bottom() >= ortho_lo && r.y <= ortho_hi
        } else {
            r.right() >= ortho_lo && r.x <= ortho_hi
        }
    };
    let rect_edges = |r: &PhysRect| if x_axis { [r.x, r.right()] } else { [r.y, r.bottom()] };

    if let Some(h) = *held {
        let in_global = global.binary_search(&h).is_ok();
        let in_rects = !in_global && rects.iter().any(|r| active_rect(r) && rect_edges(r).contains(&h));
        if (v - h).abs() <= release && (in_global || in_rects) {
            return h;
        }
        *held = None;
    }
    if !allow_new_grab {
        return v;
    }

    let mut best = nearest(global, v, grab);
    let mut best_dist = best.map_or(i32::MAX, |c| (c - v).abs());
    for r in rects {
        if !active_rect(r) {
            continue;
        }
        for cand in rect_edges(r) {
            let d = (cand - v).abs();
            if d <= grab && (d < best_dist || (d == best_dist && best.map_or(true, |b| cand < b))) {
                best = Some(cand);
                best_dist = d;
            }
        }
    }
    if let Some(n) = best {
        *held = Some(n);
        n
    } else {
        v
    }
}

/// 2D 공간 스팬 겹침 + 빠른 이동 억제 기반 자석 스냅(R-CAP-31).
pub fn snap_point_spatial(
    p: PhysPoint,
    span_x: (i32, i32),
    span_y: (i32, i32),
    edges: &Edges,
    scale: f64,
    allow_new_grab: bool,
    state: &mut SnapState,
) -> PhysPoint {
    let s = effective_scale(scale);
    let grab = (GRAB_LOGICAL * s).round() as i32;
    let release = (RELEASE_LOGICAL * s).round() as i32;
    let pad = (SPAN_PAD_LOGICAL * s).round() as i32;

    let y_lo = span_y.0.min(span_y.1).saturating_sub(pad);
    let y_hi = span_y.0.max(span_y.1).saturating_add(pad);
    let x_lo = span_x.0.min(span_x.1).saturating_sub(pad);
    let x_hi = span_x.0.max(span_x.1).saturating_add(pad);

    PhysPoint {
        x: snap_axis_spatial(p.x, y_lo, y_hi, &edges.xs, &edges.rects, true, grab, release, allow_new_grab, &mut state.x),
        y: snap_axis_spatial(p.y, x_lo, x_hi, &edges.ys, &edges.rects, false, grab, release, allow_new_grab, &mut state.y),
    }
}

/// 두 점(경계 좌표) → 사각형(끝 포함 아님, 최소 1×1).
pub fn rect_between(a: PhysPoint, b: PhysPoint) -> PhysRect {
    let r = PhysRect::from_edges(a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y));
    PhysRect::new(r.x, r.y, r.w.max(1), r.h.max(1))
}

/// 두 점(경계 좌표) → 가상 화면 `bounds` 안 사각형(끝 포함 아님, 최소 1×1).
/// `Adjust`의 `Grip::Edges`와 같은 경계 클램프·최소 크기 규칙을 따른다.
pub fn rect_between_clamped(a: PhysPoint, b: PhysPoint, bounds: PhysRect) -> PhysRect {
    if bounds.is_empty() {
        return rect_between(a, b);
    }
    let ax = a.x.clamp(bounds.x, bounds.right());
    let ay = a.y.clamp(bounds.y, bounds.bottom());
    let bx = b.x.clamp(bounds.x, bounds.right());
    let by = b.y.clamp(bounds.y, bounds.bottom());
    let x = ax.min(bx).clamp(bounds.x, bounds.right() - 1);
    let y = ay.min(by).clamp(bounds.y, bounds.bottom() - 1);
    let r = ax.max(bx).clamp(x + 1, bounds.right());
    let bot = ay.max(by).clamp(y + 1, bounds.bottom());
    PhysRect::from_edges(x, y, r, bot)
}

/// 붙은 변을 따라 그릴 1 px 안내선(물리 px) — (x1, y1, x2, y2).
pub fn guides(rect: &PhysRect, state: &SnapState) -> Vec<(i32, i32, i32, i32)> {
    let mut out = Vec::new();
    if let Some(x) = state.x {
        out.push((x, rect.y, x, rect.bottom()));
    }
    if let Some(y) = state.y {
        out.push((rect.x, y, rect.right(), y));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 가까우면_붙고_멀리_가야_떨어진다() {
        let e = Edges::from_rects(&[PhysRect::new(100, 100, 400, 300)]);
        let mut s = SnapState::default();
        assert_eq!(snap_point(PhysPoint { x: 106, y: 250 }, &e, 1.0, &mut s), PhysPoint { x: 100, y: 250 });
        assert_eq!(s.x, Some(100));
        // 11 px — 아직 붙어 있음(히스테리시스)
        assert_eq!(snap_point(PhysPoint { x: 111, y: 250 }, &e, 1.0, &mut s).x, 100);
        // 13 px — 떨어짐
        assert_eq!(snap_point(PhysPoint { x: 113, y: 250 }, &e, 1.0, &mut s).x, 113);
        assert_eq!(s.x, None);
    }

    #[test]
    fn 배율만큼_끌어당김이_커진다() {
        let e = Edges::from_rects(&[PhysRect::new(100, 100, 400, 300)]);
        let mut s = SnapState::default();
        assert_eq!(snap_point(PhysPoint { x: 111, y: 0 }, &e, 1.5, &mut s).x, 100, "8 × 1.5 = 12");
        let mut s = SnapState::default();
        assert_eq!(snap_point(PhysPoint { x: 111, y: 0 }, &e, 1.0, &mut s).x, 111);
    }

    #[test]
    fn 두_점_사각형과_안내선() {
        let r = rect_between(PhysPoint { x: 500, y: 400 }, PhysPoint { x: 100, y: 100 });
        assert_eq!(r, PhysRect::new(100, 100, 400, 300));
        assert_eq!(rect_between(PhysPoint { x: 5, y: 5 }, PhysPoint { x: 5, y: 5 }).w, 1);
        let g = guides(&r, &SnapState { x: Some(100), y: None });
        assert_eq!(g, vec![(100, 100, 100, 400)]);
    }

    #[test]
    fn 공간_자석은_직교스팬밖_사각형을_거르고_스팬이탈시_해제하며_빠른이동은_억제한다() {
        let near_rect = PhysRect::new(500, 300, 180, 120);
        let far_rect = PhysRect::new(800, 900, 180, 120);
        let mut e = Edges::default();
        e.extend([0, 1920], [0, 1080]);
        e.set_rects([near_rect, far_rect, PhysRect::new(100, 100, 6, 40)]);
        // 8x8 미만 사각형은 걸러진다
        assert_eq!(e.rects, vec![near_rect, far_rect]);

        // 직교 스팬 y=(200, 350)에서는 far_rect(y=900..1020) x=800에 붙지 않는다
        let mut s = SnapState::default();
        let p_far = snap_point_spatial(PhysPoint { x: 804, y: 320 }, (100, 804), (200, 320), &e, 1.0, true, &mut s);
        assert_eq!(p_far.x, 804);
        assert_eq!(s.x, None);

        // 스팬 y=(200, 320)과 겹치는 near_rect x=500에는 붙는다
        let p_near = snap_point_spatial(PhysPoint { x: 505, y: 320 }, (100, 505), (200, 320), &e, 1.0, true, &mut s);
        assert_eq!(p_near.x, 500);
        assert_eq!(s.x, Some(500));

        // 직교 축 스팬(y: 600..650, pad=120 → near_rect.bottom()=420 < 480)을 벗어나면 release 반경 안이라도 해제된다
        let p_out = snap_point_spatial(PhysPoint { x: 502, y: 620 }, (100, 502), (600, 620), &e, 1.0, true, &mut s);
        assert_eq!(p_out.x, 502);
        assert_eq!(s.x, None);

        // allow_new_grab=false이면 새 흡착은 억제되지만 이미 붙은 상태는 release 반경 내 유지된다
        let p_hold = snap_point_spatial(PhysPoint { x: 505, y: 320 }, (100, 505), (200, 320), &e, 1.0, true, &mut s);
        assert_eq!(p_hold.x, 500);
        let p_still_hold = snap_point_spatial(PhysPoint { x: 509, y: 320 }, (100, 509), (200, 320), &e, 1.0, false, &mut s);
        assert_eq!(p_still_hold.x, 500);
        let mut fresh = SnapState::default();
        let p_suppressed = snap_point_spatial(PhysPoint { x: 504, y: 320 }, (100, 504), (200, 320), &e, 1.0, false, &mut fresh);
        assert_eq!(p_suppressed.x, 504);

        // 전역 xs(모니터 1920)는 직교 스팬과 무관하게 항상 활성
        let mut g_state = SnapState::default();
        let p_global = snap_point_spatial(PhysPoint { x: 1915, y: 950 }, (100, 1915), (900, 950), &e, 1.0, true, &mut g_state);
        assert_eq!(p_global.x, 1920);
        assert_eq!(g_state.x, Some(1920));
    }
}
