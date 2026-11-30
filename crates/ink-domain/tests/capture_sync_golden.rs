use ink_domain::geometry::{PhysPoint, PhysRect};
use ink_domain::magnet::{rect_between_clamped, snap_point, Edges, SnapState};
use ink_domain::selection::{adjust_rect, grip_at, Grip, DRAG_SLOP, GRIP_LOGICAL};
use serde::Deserialize;

#[derive(Deserialize)]
struct Golden {
    constants: Constants,
    #[serde(rename = "snapSequences")]
    snap_sequences: Vec<SnapSeq>,
    #[serde(rename = "rectBetweenClamped")]
    rect_between_clamped: Vec<RectClampedCase>,
    #[serde(rename = "gripAt")]
    grip_at: Vec<GripAtCase>,
    #[serde(rename = "adjustRect")]
    adjust_rect: Vec<AdjustRectCase>,
}

#[derive(Deserialize)]
struct Constants {
    #[serde(rename = "DRAG_SLOP")]
    drag_slop: i32,
    #[serde(rename = "GRAB_LOGICAL")]
    grab_logical: f64,
    #[serde(rename = "RELEASE_LOGICAL")]
    release_logical: f64,
    #[serde(rename = "GRIP_LOGICAL")]
    grip_logical: f64,
}

#[derive(Deserialize)]
struct SnapSeq {
    name: String,
    edges: Edges,
    steps: Vec<SnapStep>,
}

#[derive(Deserialize)]
struct SnapStep {
    p: PhysPoint,
    scale: f64,
    out: PhysPoint,
    snap: SnapState,
}

#[derive(Deserialize)]
struct RectClampedCase {
    a: PhysPoint,
    b: PhysPoint,
    bounds: PhysRect,
    expected: PhysRect,
}

#[derive(Deserialize)]
struct GripAtCase {
    rect: PhysRect,
    p: PhysPoint,
    tol: i32,
    expected: Option<Grip>,
}

#[derive(Deserialize)]
struct AdjustRectCase {
    base: PhysRect,
    grip: Grip,
    from: PhysPoint,
    to: PhysPoint,
    bounds: PhysRect,
    expected: PhysRect,
}

#[test]
fn js_rust_공유_golden_fixture가_완벽히_일치한다() {
    let raw = include_str!("fixtures/capture_sync_golden.json");
    let g: Golden = serde_json::from_str(raw).unwrap();

    assert_eq!(g.constants.drag_slop, DRAG_SLOP);
    assert_eq!(g.constants.grab_logical, ink_domain::magnet::GRAB_LOGICAL);
    assert_eq!(g.constants.release_logical, ink_domain::magnet::RELEASE_LOGICAL);
    assert_eq!(g.constants.grip_logical, GRIP_LOGICAL);

    for seq in &g.snap_sequences {
        let mut state = SnapState::default();
        for (i, step) in seq.steps.iter().enumerate() {
            let out = snap_point(step.p, &seq.edges, step.scale, &mut state);
            assert_eq!(out, step.out, "{}: step {i} out", seq.name);
            assert_eq!(state, step.snap, "{}: step {i} snap", seq.name);
        }
    }

    for (i, c) in g.rect_between_clamped.iter().enumerate() {
        assert_eq!(rect_between_clamped(c.a, c.b, c.bounds), c.expected, "rectBetweenClamped #{i}");
    }

    for (i, c) in g.grip_at.iter().enumerate() {
        assert_eq!(grip_at(c.rect, c.p, c.tol), c.expected, "gripAt #{i}");
    }

    for (i, c) in g.adjust_rect.iter().enumerate() {
        assert_eq!(adjust_rect(c.base, c.grip, c.from, c.to, c.bounds), c.expected, "adjustRect #{i}");
    }
}
