//! F1 고르기 상태 기계(04 S07~S09, 02 §1.3~1.5) — 순수. 사슬·경계·기록은 `Context`가 준다.
//!
//! - 진입 = 커서 모니터 전체(작업 표시줄 포함). 커서를 3 px 넘게 움직이면 인식 사슬이 이어받는다.
//! - 휠 ↑ 부모 / ↓ 자식 · Tab 창 ↔ 요소 · 클릭 = 확정(S08) · 드래그 = 직접(자석) · 더블클릭·Enter·Ctrl+C = 복사
//! - 확정 뒤 방향키 1 px 이동 · Ctrl+방향 늘리기 · Shift+방향 줄이기 · Ctrl+S 저장
//! - 우클릭 = 범위 다시 정하기 → 한 번 더 = 취소 · Esc = 취소 · Ctrl+A 모니터 → 한 번 더 전체 · R 직전 · , . 지난 범위

use crate::geometry::{PhysPoint, PhysRect};
use crate::magnet::{guides, rect_between_clamped, snap_point_spatial, Edges, SnapState, FAST_STEP_LOGICAL};
use crate::modekeys::{matches, CaptureKeys};
use crate::recog::{first_level, src, window_index, LevelIntent, Node, NodeKind};
use serde::{Deserialize, Serialize};

/// 진입 뒤 이만큼 움직여야 인식이 시작된다(손떨림·키 누를 때의 미세 이동).
const FRESH_SLOP: i32 = 3;
/// 누른 채 이만큼 움직이면 드래그(100% 배율 기준 논리 px).
pub const DRAG_SLOP: i32 = 4;
/// 확정한 범위의 변·귀를 잡는 거리(논리 px). 화면 쪽 커서 모양(`selectionGrip.js`)도 같은 값을 쓴다.
pub const GRIP_LOGICAL: f64 = 6.0;

/// 모니터 배율을 반영한 클릭/드래그 판정 슬롭(물리 px, JS `captureSync::dragSlopPx`와 동일).
pub fn drag_slop_px(scale: f64) -> i32 {
    let s = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    ((DRAG_SLOP as f64) * s).round().max(DRAG_SLOP as f64) as i32
}

/// 확정한 사각형 `base`를 비활성 영역 클릭 점 `p`까지 단조 확장한다(가상 화면 `bounds` 안, 절대 축소 없음).
pub fn expand_rect_to_point(base: PhysRect, p: PhysPoint, bounds: PhysRect) -> PhysRect {
    if bounds.is_empty() || base.is_empty() {
        return base;
    }
    let px = p.x.clamp(bounds.x, bounds.right() - 1);
    let py = p.y.clamp(bounds.y, bounds.bottom() - 1);
    let left = base.x.min(px).max(bounds.x);
    let top = base.y.min(py).max(bounds.y);
    let right = base.right().max(px + 1).min(bounds.right());
    let bottom = base.bottom().max(py + 1).min(bounds.bottom());
    PhysRect::from_edges(left, top, right, bottom)
}

/// 확정한 범위를 손볼 때 잡은 곳(2026-11-28 사용자 요청: 안을 끌면 옮기기, 변·귀를 끌면 그쪽만 늘리기·줄이기).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Grip {
    /// 범위 안 = 통째로 옮기기
    Move,
    /// 잡은 변(귀 = 두 변)만 커서를 따라간다
    Edges { left: bool, top: bool, right: bool, bottom: bool },
}

/// 커서 점이 확정한 범위의 어디를 잡는지. 변·귀는 `tol` px 안(안팎 모두), 그 밖의 범위 안은 옮기기, 범위 밖은 `None`.
/// 아주 작은 범위에서 양쪽 변이 모두 가까우면 더 가까운 쪽을 잡는다.
pub fn grip_at(rect: PhysRect, p: PhysPoint, tol: i32) -> Option<Grip> {
    let tol = tol.max(1);
    let inside_x = p.x >= rect.x - tol && p.x <= rect.right() + tol;
    let inside_y = p.y >= rect.y - tol && p.y <= rect.bottom() + tol;
    if !inside_x || !inside_y {
        return None;
    }
    let pick = |a: i32, b: i32| -> (bool, bool) {
        let (na, nb) = (a.abs() <= tol, b.abs() <= tol);
        match (na, nb) {
            (true, true) => (a.abs() <= b.abs(), a.abs() > b.abs()),
            other => other,
        }
    };
    let (left, right) = pick(p.x - rect.x, p.x - rect.right());
    let (top, bottom) = pick(p.y - rect.y, p.y - rect.bottom());
    if left || right || top || bottom {
        return Some(Grip::Edges { left, top, right, bottom });
    }
    rect.contains(p).then_some(Grip::Move)
}

pub fn is_corner_grip(grip: Grip) -> bool {
    matches!(grip, Grip::Edges { left, top, right, bottom } if (left || right) && (top || bottom))
}

/// 잡은 곳을 `from` → `to`로 끈 결과(가상 화면 안, 최소 1×1). 변을 반대편 너머로 끌면 뒤집힌다.
pub fn adjust_rect(base: PhysRect, grip: Grip, from: PhysPoint, to: PhysPoint, bounds: PhysRect) -> PhysRect {
    adjust_rect_ext(base, grip, from, to, bounds, false)
}

/// 잡은 곳을 `from` → `to`로 끈 결과(`shift_lock == true`면 2축 모서리 비율 고정 포함).
pub fn adjust_rect_ext(base: PhysRect, grip: Grip, from: PhysPoint, to: PhysPoint, bounds: PhysRect, shift_lock: bool) -> PhysRect {
    match grip {
        Grip::Move => {
            let x = (base.x + to.x - from.x).clamp(bounds.x, (bounds.right() - base.w).max(bounds.x));
            let y = (base.y + to.y - from.y).clamp(bounds.y, (bounds.bottom() - base.h).max(bounds.y));
            PhysRect::new(x, y, base.w, base.h)
        }
        Grip::Edges { left, top, right, bottom } => {
            if bounds.is_empty() {
                return bounds;
            }
            let cx = to.x.clamp(bounds.x, bounds.right());
            let cy = to.y.clamp(bounds.y, bounds.bottom());
            if shift_lock && (left || right) && (top || bottom) && base.w > 0 && base.h > 0 {
                let ax = if right { base.x } else { base.right() };
                let ay = if bottom { base.y } else { base.bottom() };
                let dx = cx - ax;
                let dy = cy - ay;
                let sx = if dx < 0 { -1 } else if dx > 0 || right { 1 } else { -1 };
                let sy = if dy < 0 { -1 } else if dy > 0 || bottom { 1 } else { -1 };
                let aw = dx.abs();
                let ah = dy.abs();
                let round_pos = |v: f64| -> i32 { (v + 0.5).floor() as i32 };
                let bw = base.w as f64;
                let bh = base.h as f64;
                let (mut w, mut h) = if (aw as i64) * (base.h as i64) >= (ah as i64) * (base.w as i64) {
                    let w = aw.max(1);
                    let h = round_pos((w as f64) * bh / bw).max(1);
                    (w, h)
                } else {
                    let h = ah.max(1);
                    let w = round_pos((h as f64) * bw / bh).max(1);
                    (w, h)
                };
                let max_w = if sx > 0 { bounds.right() - ax } else { ax - bounds.x }.max(1);
                let max_h = if sy > 0 { bounds.bottom() - ay } else { ay - bounds.y }.max(1);
                if w > max_w {
                    w = max_w;
                    h = round_pos((w as f64) * bh / bw).clamp(1, max_h);
                }
                if h > max_h {
                    h = max_h;
                    w = round_pos((h as f64) * bw / bh).clamp(1, max_w);
                }
                return rect_between_clamped(PhysPoint { x: ax, y: ay }, PhysPoint { x: ax + sx * w, y: ay + sy * h }, bounds);
            }
            let (l, r) = (if left { cx } else { base.x }, if right { cx } else { base.right() });
            let (t, b) = (if top { cy } else { base.y }, if bottom { cy } else { base.bottom() });
            let x = l.min(r).clamp(bounds.x, bounds.right() - 1);
            let y = t.min(b).clamp(bounds.y, bounds.bottom() - 1);
            PhysRect::from_edges(x, y, l.max(r).clamp(x + 1, bounds.right()), t.max(b).clamp(y + 1, bounds.bottom()))
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Button {
    Left,
    Right,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Key {
    /// KeyboardEvent.key
    pub key: String,
    /// KeyboardEvent.code — 한글 입력 중에도 자리로 판단
    pub code: String,
    #[serde(default)]
    pub ctrl: bool,
    #[serde(default)]
    pub shift: bool,
    #[serde(default)]
    pub alt: bool,
    /// 맥 Cmd · Windows 키
    #[serde(default)]
    pub meta: bool,
}

/// 선택 툴바 단추(R-CAP-27) — 키와 같은 결과를 낸다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Copy,
    Save,
    QuickSave,
    Cancel,
    /// 캡처 핀(R-CAP-29)
    Pin,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Move(PhysPoint),
    /// 이벤트 시점의 Alt 수식키를 함께 전달하는 이동.
    MoveWithAlt { point: PhysPoint, alt: Option<bool> },
    /// 이벤트 시점의 Alt·Shift 수식키를 함께 전달하는 이동.
    MoveWithMods { point: PhysPoint, alt: Option<bool>, shift: Option<bool> },
    /// -1 = 위(넓히기·부모), 1 = 아래(좁히기·자식)
    Wheel(i32),
    Down(PhysPoint, Button),
    /// 이벤트 시점의 Alt 수식키를 함께 전달하는 누름.
    DownWithAlt { point: PhysPoint, button: Button, alt: Option<bool> },
    /// 이벤트 시점의 Alt·Shift 수식키를 함께 전달하는 누름.
    DownWithMods { point: PhysPoint, button: Button, alt: Option<bool>, shift: Option<bool> },
    Up(PhysPoint, Button),
    /// 이벤트 시점의 Alt 수식키를 함께 전달하는 놓기.
    UpWithAlt { point: PhysPoint, button: Button, alt: Option<bool> },
    /// 이벤트 시점의 Alt·Shift 수식키를 함께 전달하는 놓기.
    UpWithMods { point: PhysPoint, button: Button, alt: Option<bool>, shift: Option<bool> },
    /// 드래그·조정 중 Alt 키 상태 전환(커서 이동 없이 자석 즉시 갱신).
    Alt(bool),
    /// 드래그·조정 중 Shift 키 상태 전환(코너 비율 고정 즉시 갱신).
    Shift(bool),
    DoubleClick(PhysPoint),
    Key(Key),
    /// 선택 툴바 단추
    Command(Command),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// 바뀐 것 없음
    None,
    /// 범위·표시가 바뀜
    Redraw,
    Copy(PhysRect),
    Save { rect: PhysRect, quick: bool },
    /// 다른 이름으로 저장(저장 대화상자) — Ctrl+Shift+S · ⇧⌘S
    SaveAs(PhysRect),
    /// 그 범위를 화면에 고정(캡처 핀)
    Pin(PhysRect),
    Cancel,
    /// WASD — OS 커서를 1 px 옮긴다(어댑터)
    SetCursor(PhysPoint),
    /// 한 줄 안내(섬)
    Notice(&'static str),
}

/// 고르기에 필요한 바깥 사정.
pub trait Context {
    /// 커서 점의 사슬(작은 것 → 큰 것)과 그 점의 창 식별자. `elements=false`면 창·모니터만(Tab).
    fn chain_at(&mut self, p: PhysPoint, elements: bool) -> (Vec<Node>, Option<u64>);
    /// 드래그 자석 후보 경계.
    fn edges(&mut self, around: PhysPoint) -> Edges;
    fn monitor_at(&self, p: PhysPoint) -> PhysRect;
    fn virtual_bounds(&self) -> PhysRect;
    fn scale_at(&self, p: PhysPoint) -> f64;
    /// 지금 모니터 구성에서 쓸 수 있는 지난 범위(최신이 앞).
    fn history(&self) -> Vec<PhysRect>;
    /// Alt를 누르고 있는지(자석 끔).
    fn alt_down(&self) -> bool {
        false
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Hover,
    Drag,
    Confirmed,
}

/// 자석 안내선 한 줄(물리 px).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Guide {
    pub x1: i32,
    pub y1: i32,
    pub x2: i32,
    pub y2: i32,
}

/// 숨은 "인식 근거 보기"(08 §4.5): 사슬 마디 하나.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EvidenceNode {
    pub rect: PhysRect,
    /// 종류 이름(창·표·상자…)
    pub label: String,
    pub score: f32,
    /// 근거 글자 "W·A·V"(W 창 · H 자식 창 · A 접근성 · M 앱 가족 · V 이미지)
    pub sources: String,
    /// 지금 강조
    pub current: bool,
    /// 보이지 않는 그릇(첫 강조에서 뺌)
    pub hidden: bool,
}

/// 근거 비트 → "W·A·V·D".
pub fn source_letters(bits: u8) -> String {
    [(src::W, "W"), (src::H, "H"), (src::A, "A"), (src::M, "M"), (src::V, "V"), (src::D, "D")]
        .iter()
        .filter(|(b, _)| bits & b != 0)
        .map(|(_, l)| *l)
        .collect::<Vec<_>>()
        .join("·")
}

/// UI로 나가는 모양(CaptureView의 고르기 부분).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectionView {
    pub phase: Phase,
    pub rect: Option<PhysRect>,
    /// 큰 것 → 작은 것(창부터, 창보다 위를 고르면 그 단계부터)
    pub path: Vec<String>,
    /// path 안 지금 단계(없으면 -1)
    pub level: i32,
    pub guides: Vec<Guide>,
    pub magnet: bool,
    pub cursor_included: bool,
    pub help: bool,
    /// 숨은 설정 `capture.evidence`가 켜졌을 때만(작은 것 → 큰 것)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence: Vec<EvidenceNode>,
    /// 휠이 인식 사슬 끝에 닿은 횟수. 바뀔 때마다 UI가 테두리를 한 번 튕긴다(PRD §6 D4).
    #[serde(default, skip_serializing_if = "is_zero_u32")]
    pub edge_bump: u32,
    /// 마지막 튕김 방향: -1 = 가장 큰 범위에서 더 넓히려 함, 1 = 가장 작은 범위에서 더 좁히려 함.
    #[serde(default, skip_serializing_if = "is_zero_i8")]
    pub edge_dir: i8,
}

fn is_zero_u32(n: &u32) -> bool {
    *n == 0
}

fn is_zero_i8(n: &i8) -> bool {
    *n == 0
}

/// 제스처 문맥 단계(드래그·범위 조정 시작 시 Rust가 UI에 발급).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GestureMode {
    Armed,
    Drag,
    Adjust,
}

/// UI 낙관적 드래그·조정과 Rust 권위 상태를 동기화하기 위한 제스처 스냅숏.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GestureSnapshot {
    pub mode: GestureMode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grip: Option<Grip>,
    pub down: PhysPoint,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor: Option<PhysPoint>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base: Option<PhysRect>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<PhysPoint>,
    pub edges: Edges,
    pub snap_state: SnapState,
    pub virtual_bounds: PhysRect,
}

#[derive(Clone, Debug)]
enum State {
    Hover { chain: Vec<Node>, level: usize, window: Option<u64>, fresh: bool },
    Drag { anchor: PhysPoint, cur: PhysPoint, snap: SnapState, edges: Edges, bounds: PhysRect, last_raw: Option<PhysPoint>, fast_streak: u8 },
    Confirmed { rect: PhysRect, picked_level: Option<usize> },
    /// 확정한 범위를 옮기거나 변·귀를 끄는 중
    Adjust { grip: Grip, base: PhysRect, from: PhysPoint, cur: PhysRect, snap: SnapState, edges: Edges, last_raw: Option<PhysPoint>, fast_streak: u8 },
}

fn adjust_span(base: PhysRect, grip: Grip, p: PhysPoint) -> ((i32, i32), (i32, i32)) {
    match grip {
        Grip::Move => ((base.x, base.right()), (base.y, base.bottom())),
        Grip::Edges { left, top, right, bottom } => {
            let lx = if left { p.x } else { base.x };
            let rx = if right { p.x } else { base.right() };
            let ty = if top { p.y } else { base.y };
            let by = if bottom { p.y } else { base.bottom() };
            ((lx.min(rx), lx.max(rx)), (ty.min(by), ty.max(by)))
        }
    }
}

fn step_allow_grab(last_raw: &mut Option<PhysPoint>, fast_streak: &mut u8, p: PhysPoint, scale: f64) -> bool {
    let s = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    let max_step = (FAST_STEP_LOGICAL * s).round() as i32;
    let allow = match *last_raw {
        None => {
            *fast_streak = 0;
            true
        }
        Some(prev) => {
            let step = (p.x - prev.x).abs().max((p.y - prev.y).abs());
            if step > max_step {
                *fast_streak = fast_streak.saturating_add(1);
                *fast_streak < 2
            } else {
                *fast_streak = 0;
                true
            }
        }
    };
    *last_raw = Some(p);
    allow
}

fn collect_edges(ctx: &mut dyn Context, around: PhysPoint) -> Edges {
    let mut edges = ctx.edges(around);
    let mon = ctx.monitor_at(around);
    edges.extend([mon.x, mon.right()], [mon.y, mon.bottom()]);
    edges
}

struct ClickExpand {
    at: PhysPoint,
    before: PhysRect,
    after: PhysRect,
    second_down: bool,
}

impl ClickExpand {
    fn near(&self, p: PhysPoint, ctx: &dyn Context) -> bool {
        let slop = drag_slop_px(ctx.scale_at(self.at)) as u32;
        self.at.x.abs_diff(p.x) <= slop && self.at.y.abs_diff(p.y) <= slop
    }
}

pub struct Selector {
    state: State,
    cursor: PhysPoint,
    entry: PhysPoint,
    pressed: Option<PhysPoint>,
    elements: bool,
    intent: Option<LevelIntent>,
    cursor_included: bool,
    help: bool,
    magnet_enabled: bool,
    magnet: bool,
    shift: bool,
    armed_edges: Option<Edges>,
    history_at: Option<usize>,
    /// 화면 안 키(R-KEY-6) — 설정된 `c-*` 값
    keys: CaptureKeys,
    /// 숨은 "인식 근거 보기"
    show_evidence: bool,
    /// 확정한 범위 위에서 눌렀을 때 잡은 곳과 그때 범위(움직이면 손보기로)
    grip_down: Option<(Grip, PhysRect)>,
    /// 공간 히스테리시스 전환 경계 앵커(경계 ±2.5 논리 px 지터 플립 억제).
    transition_anchor: Option<PhysPoint>,
    /// 직전 호버 정착 커서 좌표(히스테리시스 기준 앵커 산정용).
    last_hover_cursor: PhysPoint,
    /// Shift+클릭 다중 영역 합치기 되돌리기 스택(Ctrl+Z / Cmd+Z).
    rect_undo_stack: Vec<PhysRect>,
    click_expand: Option<ClickExpand>,
    /// 휠 사슬 끝 튕김(횟수, 방향)
    edge_bump: (u32, i8),
}

fn fresh_chain(monitor: PhysRect, virt: PhysRect) -> Vec<Node> {
    let n = |rect, kind| Node { rect, kind, score: 0.0, sources: 0, hidden_container: false };
    if monitor == virt {
        vec![n(monitor, NodeKind::Monitor)]
    } else {
        vec![n(monitor, NodeKind::Monitor), n(virt, NodeKind::Virtual)]
    }
}

impl Selector {
    /// 진입: 커서 모니터 전체가 강조(사용자 확정 2026-11-25).
    pub fn new(cursor: PhysPoint, ctx: &dyn Context) -> Selector {
        Selector {
            state: State::Hover { chain: fresh_chain(ctx.monitor_at(cursor), ctx.virtual_bounds()), level: 0, window: None, fresh: true },
            cursor,
            entry: cursor,
            pressed: None,
            elements: true,
            intent: None,
            cursor_included: false,
            help: false,
            magnet_enabled: true,
            magnet: true,
            shift: false,
            armed_edges: None,
            history_at: None,
            keys: CaptureKeys::default(),
            show_evidence: false,
            grip_down: None,
            transition_anchor: None,
            last_hover_cursor: cursor,
            rect_undo_stack: Vec::new(),
            click_expand: None,
            edge_bump: (0, 0),
        }
    }

    /// 숨은 설정 `capture.evidence` — 보기에 사슬 마디마다 근거·점수를 담는다.
    pub fn with_evidence(mut self, on: bool) -> Selector {
        self.show_evidence = on;
        self
    }

    /// 설정된 화면 안 키로 판정한다(R-KEY-6).
    pub fn with_keys(mut self, keys: CaptureKeys) -> Selector {
        self.keys = keys;
        self
    }

    /// 세부 영역까지 찾기(`capture.element`) 초기 설정.
    pub fn with_elements(mut self, on: bool) -> Selector {
        self.elements = on;
        self
    }

    /// 자동 맞춤(`capture.magnet`) 초기 설정.
    pub fn with_magnet(mut self, on: bool) -> Selector {
        self.magnet_enabled = on;
        self.magnet = on;
        self
    }

    /// 확정한 범위로 바로 시작(캡처 주석 되살리기 R2-UNDO-1).
    pub fn with_confirmed(mut self, rect: PhysRect) -> Selector {
        self.state = State::Confirmed { rect, picked_level: None };
        self
    }

    /// 마지막 고르기 입력의 물리 좌표.
    pub fn cursor(&self) -> PhysPoint {
        self.cursor
    }

    /// 지금 범위.
    pub fn rect(&self) -> Option<PhysRect> {
        match &self.state {
            State::Hover { chain, level, .. } => chain.get(*level).map(|n| n.rect),
            State::Drag { anchor, cur, bounds, .. } => Some(rect_between_clamped(*anchor, *cur, *bounds)),
            State::Confirmed { rect, .. } => Some(*rect),
            State::Adjust { cur, .. } => Some(*cur),
        }
    }

    /// 현재 드래그·조정 중 붙어 있는 자석 경계 상태.
    pub fn snap_state(&self) -> SnapState {
        match &self.state {
            State::Drag { snap, .. } | State::Adjust { snap, .. } => *snap,
            _ => SnapState::default(),
        }
    }

    /// 표시 상태 동등성 가드용 시그니처(`(rect, snap, magnet, phase)` — 힙 할당 0).
    fn display_sig(&self) -> (Option<PhysRect>, SnapState, bool, Phase) {
        let (phase, snap) = match &self.state {
            State::Hover { .. } => (Phase::Hover, SnapState::default()),
            State::Drag { snap, .. } | State::Adjust { snap, .. } => (Phase::Drag, *snap),
            State::Confirmed { .. } => (Phase::Confirmed, SnapState::default()),
        };
        (self.rect(), snap, self.magnet, phase)
    }

    /// 호버가 초기 정착(`fresh == false`) 상태이고 눌림 중이 아니면 true.
    pub fn is_settled_hover(&self) -> bool {
        matches!(self.state, State::Hover { fresh: false, .. }) && self.pressed.is_none()
    }

    /// 확정 상태에서 버튼 눌림 없이 유휴 중이면 true.
    pub fn is_idle_confirmed(&self) -> bool {
        matches!(self.state, State::Confirmed { .. }) && self.pressed.is_none()
    }

    /// 포인터 제스처(누름·드래그·조정)가 진행 중이면 true.
    pub fn is_gesture_active(&self) -> bool {
        self.pressed.is_some() || matches!(self.state, State::Drag { .. } | State::Adjust { .. })
    }

    /// `Down(Left)` 직후 아직 슬롭을 넘기 전 상태에서 JS 낙관적 진입용 경계 문맥을 만든다.
    pub fn armed_gesture(&mut self, ctx: &mut dyn Context) -> Option<GestureSnapshot> {
        let down = self.pressed?;
        let virtual_bounds = ctx.virtual_bounds();
        match &self.state {
            State::Drag { anchor, edges, snap, bounds, .. } => Some(GestureSnapshot {
                mode: GestureMode::Drag,
                grip: None,
                down,
                anchor: Some(*anchor),
                base: None,
                from: None,
                edges: edges.clone(),
                snap_state: *snap,
                virtual_bounds: *bounds,
            }),
            State::Adjust { grip, base, from, edges, snap, .. } => Some(GestureSnapshot {
                mode: GestureMode::Adjust,
                grip: Some(*grip),
                down,
                anchor: None,
                base: Some(*base),
                from: Some(*from),
                edges: edges.clone(),
                snap_state: *snap,
                virtual_bounds,
            }),
            State::Confirmed { .. } => {
                let (grip, base) = self.grip_down?;
                let edges = if grip == Grip::Move {
                    self.armed_edges = None;
                    Edges::default()
                } else {
                    let e = collect_edges(ctx, down);
                    self.armed_edges = Some(e.clone());
                    e
                };
                Some(GestureSnapshot {
                    mode: GestureMode::Armed,
                    grip: Some(grip),
                    down,
                    anchor: None,
                    base: Some(base),
                    from: Some(down),
                    edges,
                    snap_state: SnapState::default(),
                    virtual_bounds,
                })
            }
            State::Hover { .. } => {
                let edges = collect_edges(ctx, down);
                self.armed_edges = Some(edges.clone());
                let mut snap = SnapState::default();
                let anchor = if self.magnet {
                    snap_point_spatial(down, (down.x, down.x), (down.y, down.y), &edges, ctx.scale_at(down), true, &mut snap)
                } else {
                    down
                };
                Some(GestureSnapshot {
                    mode: GestureMode::Armed,
                    grip: None,
                    down,
                    anchor: Some(anchor),
                    base: None,
                    from: None,
                    edges,
                    snap_state: SnapState::default(),
                    virtual_bounds,
                })
            }
        }
    }

    /// 진행 중인 드래그·조정 상태의 제스처 스냅숏을 돌려준다.
    pub fn gesture_snapshot(&self, virtual_bounds: PhysRect) -> Option<GestureSnapshot> {
        match &self.state {
            State::Drag { anchor, snap, edges, bounds, .. } => Some(GestureSnapshot {
                mode: GestureMode::Drag,
                grip: None,
                down: self.pressed.unwrap_or(*anchor),
                anchor: Some(*anchor),
                base: None,
                from: None,
                edges: edges.clone(),
                snap_state: *snap,
                virtual_bounds: *bounds,
            }),
            State::Adjust { grip, base, from, snap, edges, .. } => Some(GestureSnapshot {
                mode: GestureMode::Adjust,
                grip: Some(*grip),
                down: *from,
                anchor: None,
                base: Some(*base),
                from: Some(*from),
                edges: edges.clone(),
                snap_state: *snap,
                virtual_bounds,
            }),
            _ => None,
        }
    }

    /// 포인터 취소·캡처 상실 시 진행 중인 제스처를 안전하게 복귀한다.
    pub fn cancel_gesture(&mut self, ctx: &mut dyn Context) -> Effect {
        self.click_expand = None;
        self.pressed = None;
        self.grip_down = None;
        self.armed_edges = None;
        self.shift = false;
        match self.state {
            State::Adjust { base, .. } => {
                self.state = State::Confirmed { rect: base, picked_level: None };
                Effect::Redraw
            }
            State::Drag { .. } => {
                self.rehover(ctx);
                Effect::Redraw
            }
            _ => Effect::None,
        }
    }

    /// 인식 사슬에서 실제 고른 단계(작은 것부터 0). 직접 정한 범위에는 없다.
    pub fn picked_level(&self) -> Option<usize> {
        match self.state {
            State::Hover { level, fresh: false, .. } => Some(level),
            State::Confirmed { picked_level, .. } => picked_level,
            _ => None,
        }
    }

    /// 창 단계의 강조를 만든 창과 그때의 경계. 클릭으로 확정하면 강조 상태가 사라진다.
    pub fn highlighted_window(&self) -> Option<(u64, PhysRect)> {
        let State::Hover { chain, level, window: Some(handle), .. } = &self.state else { return None };
        let node = chain.get(*level)?;
        (node.kind == NodeKind::Window).then_some((*handle, node.rect))
    }

    /// 기록에 남길 고른 방식.
    pub fn mode_name(&self) -> &'static str {
        match &self.state {
            State::Hover { chain, level, .. } => match chain.get(*level).map(|n| n.kind) {
                Some(NodeKind::Window) => "window",
                Some(NodeKind::Monitor | NodeKind::Virtual) => "full",
                _ => "element",
            },
            State::Drag { .. } | State::Confirmed { .. } | State::Adjust { .. } => "drag",
        }
    }

    /// 강조를 커서로 고르고 있으면 그 자리(드래그·확정 뒤면 None).
    pub fn hover_point(&self) -> Option<PhysPoint> {
        matches!(self.state, State::Hover { .. }).then_some(self.cursor)
    }

    /// 직접 끄는 중에도 확대경으로 색을 고를 수 있다. 확정 범위의 손보기는 제외한다.
    pub fn picking_color(&self) -> bool {
        matches!(self.state, State::Hover { .. } | State::Drag { .. })
    }

    pub fn cursor_included(&self) -> bool {
        self.cursor_included
    }

    pub fn view(&self) -> SelectionView {
        let (phase, path, level, guides_v) = match &self.state {
            State::Hover { chain, level, .. } => {
                // 창부터 아래만(창보다 위를 고르면 그 단계부터) — 큰 것 → 작은 것
                let top = window_index(chain).unwrap_or(0).max(*level);
                let path: Vec<String> = chain[..=top.min(chain.len().saturating_sub(1))].iter().rev().map(|n| n.kind.label().to_string()).collect();
                let idx = top as i32 - *level as i32;
                (Phase::Hover, path, idx, Vec::new())
            }
            State::Drag { anchor, cur, snap, bounds, .. } => {
                let g = guides(&rect_between_clamped(*anchor, *cur, *bounds), snap).into_iter().map(|(x1, y1, x2, y2)| Guide { x1, y1, x2, y2 }).collect();
                (Phase::Drag, Vec::new(), -1, g)
            }
            State::Confirmed { .. } => (Phase::Confirmed, Vec::new(), -1, Vec::new()),
            // 손보는 동안은 드래그처럼(툴바 숨김·크기 배지·자석 안내선)
            State::Adjust { cur, snap, .. } => {
                let g = guides(cur, snap).into_iter().map(|(x1, y1, x2, y2)| Guide { x1, y1, x2, y2 }).collect();
                (Phase::Drag, Vec::new(), -1, g)
            }
        };
        let evidence = match (&self.state, self.show_evidence) {
            (State::Hover { chain, level, .. }, true) => chain
                .iter()
                .enumerate()
                .filter(|(_, n)| n.kind != NodeKind::Virtual)
                .map(|(i, n)| EvidenceNode { rect: n.rect, label: n.kind.label().to_string(), score: n.score, sources: source_letters(n.sources), current: i == *level, hidden: n.hidden_container })
                .collect(),
            _ => Vec::new(),
        };
        SelectionView { phase, rect: self.rect(), path, level, guides: guides_v, magnet: self.magnet, cursor_included: self.cursor_included, help: self.help, evidence, edge_bump: self.edge_bump.0, edge_dir: self.edge_bump.1 }
    }

    /// 근거가 늦게 도착했을 때(UIA 색인·V 전처리) — 강조 중이고 이미 움직였으면 사슬을 다시 만든다.
    /// 단, 왼쪽/오른쪽 버튼을 누른 상태에서(`Down→Up` 사이) 비동기 도착이 강조를 바꿔 클릭 대상이 흔들리는 경쟁 조건을 막는다.
    pub fn refresh(&mut self, ctx: &mut dyn Context) -> Effect {
        if self.pressed.is_some() {
            return Effect::None;
        }
        match self.state {
            State::Hover { fresh: false, .. } => {
                let before = self.rect();
                self.rehover(ctx);
                if self.rect() != before {
                    Effect::Redraw
                } else {
                    Effect::None
                }
            }
            _ => Effect::None,
        }
    }

    fn rehover(&mut self, ctx: &mut dyn Context) {
        self.rehover_with_hysteresis(ctx, false);
    }

    fn rehover_with_hysteresis(&mut self, ctx: &mut dyn Context, allow_hysteresis: bool) {
        self.click_expand = None;
        let (chain, window) = ctx.chain_at(self.cursor, self.elements);
        let prev = match &self.state {
            State::Hover { chain: old_chain, level: old_level, window: old_win, fresh: false } => {
                old_chain.get(*old_level).map(|n| (n.rect, n.score, *old_win))
            }
            _ => None,
        };
        if let Some((_, _, old_win)) = prev {
            if old_win != window {
                self.intent = None; // 창이 바뀌면 깊이 기억 초기화(02 §1.3)
            }
        }
        let level = first_level(&chain, self.intent.as_ref());
        if allow_hysteresis && crate::recog::hitzone_v3_enabled() && self.intent.is_none() {
            if let (Some((prev_rect, prev_score, prev_win)), Some(next_node)) = (prev, chain.get(level)) {
                if prev_win == window && next_node.rect != prev_rect && prev_rect.contains(self.cursor) {
                    let scale = ctx.scale_at(self.cursor);
                    let eff_scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
                    let inset = (2.0 * eff_scale).round() as i32;
                    let deep_in_leaf = next_node.rect.w > inset * 2
                        && next_node.rect.h > inset * 2
                        && self.cursor.x >= next_node.rect.x + inset
                        && self.cursor.x < next_node.rect.right() - inset
                        && self.cursor.y >= next_node.rect.y + inset
                        && self.cursor.y < next_node.rect.bottom() - inset
                        && matches!(
                            next_node.kind,
                            NodeKind::Element(
                                crate::recog::Control::Button
                                    | crate::recog::Control::CheckBox
                                    | crate::recog::Control::ComboBox
                                    | crate::recog::Control::Edit
                                    | crate::recog::Control::TabItem
                                    | crate::recog::Control::MenuItem
                                    | crate::recog::Control::Hyperlink
                            ) | NodeKind::SelfDom(
                                crate::snapshot::SelfSemanticRole::InteractiveControl | crate::snapshot::SelfSemanticRole::NavItem
                            )
                        );
                    let score_gap = (next_node.score - prev_score).abs();
                    if !deep_in_leaf && score_gap < 0.12 {
                        let anchor = *self.transition_anchor.get_or_insert(self.last_hover_cursor);
                        let dx = (self.cursor.x - anchor.x) as f64;
                        let dy = (self.cursor.y - anchor.y) as f64;
                        let thresh = 2.5 * eff_scale;
                        if dx * dx + dy * dy < thresh * thresh {
                            return;
                        }
                    }
                }
            }
        }
        self.transition_anchor = None;
        self.last_hover_cursor = self.cursor;
        self.rect_undo_stack.clear();
        self.state = State::Hover { chain, level, window, fresh: false };
    }

    fn push_rect_undo(&mut self, prev: PhysRect) {
        if self.rect_undo_stack.last() == Some(&prev) {
            return;
        }
        if self.rect_undo_stack.len() >= 16 {
            self.rect_undo_stack.remove(0);
        }
        self.rect_undo_stack.push(prev);
    }

    /// 확정 상태에서 직전 사각형으로 되돌린다(`Ctrl+Z`/`Cmd+Z`).
    pub fn undo_rect(&mut self) -> bool {
        self.click_expand = None;
        let State::Confirmed { rect, picked_level } = &mut self.state else {
            return false;
        };
        let Some(prev) = self.rect_undo_stack.pop() else {
            return false;
        };
        *rect = prev;
        *picked_level = None;
        true
    }

    fn confirm(&mut self, rect: PhysRect, picked_level: Option<usize>) -> Effect {
        self.armed_edges = None;
        self.state = State::Confirmed { rect, picked_level };
        Effect::Redraw
    }

    fn update_active_geometry(&mut self, p: PhysPoint, use_step_filter: bool, scale: f64, virt: PhysRect) -> bool {
        let magnet = self.magnet;
        let shift = self.shift;
        match &mut self.state {
            State::Adjust { grip, base, from, cur, snap, edges, last_raw, fast_streak } => {
                let allow_new_grab = if use_step_filter {
                    step_allow_grab(last_raw, fast_streak, p, scale)
                } else {
                    *fast_streak = 0;
                    true
                };
                let shift_corner = shift && is_corner_grip(*grip);
                let to = if magnet && *grip != Grip::Move && !shift_corner {
                    let (span_x, span_y) = adjust_span(*base, *grip, p);
                    snap_point_spatial(p, span_x, span_y, edges, scale, allow_new_grab, snap)
                } else {
                    *snap = SnapState::default();
                    p
                };
                *cur = adjust_rect_ext(*base, *grip, *from, to, virt, shift_corner);
                true
            }
            State::Drag { anchor, cur, snap, edges, last_raw, fast_streak, .. } => {
                let allow_new_grab = if use_step_filter {
                    step_allow_grab(last_raw, fast_streak, p, scale)
                } else {
                    *fast_streak = 0;
                    true
                };
                *cur = if magnet {
                    let span_x = (anchor.x.min(p.x), anchor.x.max(p.x));
                    let span_y = (anchor.y.min(p.y), anchor.y.max(p.y));
                    snap_point_spatial(p, span_x, span_y, edges, scale, allow_new_grab, snap)
                } else {
                    *snap = SnapState::default();
                    p
                };
                true
            }
            _ => false,
        }
    }

    pub fn handle(&mut self, input: Input, ctx: &mut dyn Context) -> Effect {
        if matches!(input, Input::Key(_) | Input::Command(_) | Input::Wheel(_) | Input::Alt(_) | Input::Shift(_)) {
            self.click_expand = None;
        }
        match input {
            Input::Move(p) => self.on_move_with_mods(p, None, None, ctx),
            Input::MoveWithAlt { point, alt } => self.on_move_with_mods(point, alt, None, ctx),
            Input::MoveWithMods { point, alt, shift } => self.on_move_with_mods(point, alt, shift, ctx),
            Input::Alt(down) => self.on_alt(down, ctx),
            Input::Shift(down) => self.on_shift(down, ctx),
            Input::Wheel(dy) => self.on_wheel(dy, ctx),
            Input::Down(p, btn) => self.on_down_with_mods(p, btn, None, None, ctx),
            Input::DownWithAlt { point, button, alt } => self.on_down_with_mods(point, button, alt, None, ctx),
            Input::DownWithMods { point, button, alt, shift } => self.on_down_with_mods(point, button, alt, shift, ctx),
            Input::Up(p, btn) => self.on_up_with_mods(p, btn, None, None, ctx),
            Input::UpWithAlt { point, button, alt } => self.on_up_with_mods(point, button, alt, None, ctx),
            Input::UpWithMods { point, button, alt, shift } => self.on_up_with_mods(point, button, alt, shift, ctx),
            Input::DoubleClick(p) => {
                self.cursor = p;
                if let Some(expand) = self.click_expand.take() {
                    if matches!(self.state, State::Confirmed { rect, .. } if rect == expand.after) && expand.near(p, ctx) {
                        self.state = State::Confirmed { rect: expand.before, picked_level: None };
                        if self.rect_undo_stack.last() == Some(&expand.before) {
                            self.rect_undo_stack.pop();
                        }
                    }
                }
                self.rect().map_or(Effect::None, Effect::Copy)
            }
            Input::Key(k) => self.on_key(k, ctx),
            Input::Command(c) => match c {
                Command::Cancel => Effect::Cancel,
                Command::Copy => self.rect().map_or(Effect::None, Effect::Copy),
                Command::Save => self.rect().map_or(Effect::None, |rect| Effect::Save { rect, quick: false }),
                Command::QuickSave => self.rect().map_or(Effect::None, |rect| Effect::Save { rect, quick: true }),
                Command::Pin => self.rect().map_or(Effect::None, Effect::Pin),
            },
        }
    }

    fn on_down_with_mods(&mut self, p: PhysPoint, button: Button, alt: Option<bool>, shift: Option<bool>, ctx: &mut dyn Context) -> Effect {
        if let Some(expand) = &mut self.click_expand {
            // 브라우저는 두 번째 놓기 뒤 dblclick을 보낸다. 나중에 시작한 별도 두 클릭과 구분한다.
            if button == Button::Left && !expand.second_down && expand.near(p, ctx) {
                expand.second_down = true;
            } else {
                self.click_expand = None;
            }
        }
        match button {
            Button::Left => {
                self.cursor = p;
                self.magnet = self.magnet_enabled && !alt.unwrap_or_else(|| ctx.alt_down());
                if let Some(s) = shift {
                    self.shift = s;
                }
                self.armed_edges = None;
                self.pressed = Some(p);
                self.grip_down = match self.state {
                    State::Confirmed { rect, .. } => grip_at(rect, p, (GRIP_LOGICAL * ctx.scale_at(p)).round() as i32).map(|g| (g, rect)),
                    _ => None,
                };
                Effect::None
            }
            Button::Right => match self.state {
                State::Hover { .. } => Effect::Cancel,
                _ => {
                    // 범위 다시 정하기 → 한 번 더 = 취소 (우클릭 지점 기준으로 즉시 재탐색)
                    self.cursor = p;
                    self.pressed = None;
                    self.grip_down = None;
                    self.armed_edges = None;
                    self.shift = false;
                    self.rehover(ctx);
                    Effect::Redraw
                }
            },
        }
    }

    fn on_up_with_mods(&mut self, p: PhysPoint, button: Button, alt: Option<bool>, shift: Option<bool>, ctx: &mut dyn Context) -> Effect {
        if button == Button::Right {
            return Effect::None;
        }
        let was = self.pressed.take();
        let had_grip = self.grip_down.take().is_some();
        self.armed_edges = None;
        let alt_down = alt.unwrap_or_else(|| ctx.alt_down());
        self.magnet = self.magnet_enabled && !alt_down;
        let is_shift = shift.unwrap_or(self.shift);
        if matches!(self.state, State::Adjust { .. } | State::Drag { .. }) {
            let adjust_base = match self.state {
                State::Adjust { base, .. } => Some(base),
                _ => None,
            };
            self.cursor = p;
            self.update_active_geometry(p, false, ctx.scale_at(p), ctx.virtual_bounds());
            let r = self.rect();
            self.shift = false;
            if let (Some(base), Some(next)) = (adjust_base, r) {
                if next != base {
                    self.push_rect_undo(base);
                }
            }
            return r.map_or(Effect::None, |r| self.confirm(r, None));
        }
        self.shift = false;
        if let (Some(down), State::Confirmed { rect: cur_rect, .. }) = (was, &self.state) {
            let cur_rect = *cur_rect;
            let slop = drag_slop_px(ctx.scale_at(down));
            let click_slop = (p.x - down.x).abs() <= slop && (p.y - down.y).abs() <= slop;
            if is_shift && click_slop {
                let (chain, _) = ctx.chain_at(p, self.elements);
                if !chain.is_empty() {
                    let top_idx = first_level(&chain, None);
                    let picked = chain
                        .get(top_idx)
                        .filter(|n| !matches!(n.kind, NodeKind::Monitor | NodeKind::Virtual))
                        .or_else(|| chain.iter().find(|n| !matches!(n.kind, NodeKind::Monitor | NodeKind::Virtual)))
                        .or_else(|| chain.get(top_idx));
                    if let Some(cand) = picked {
                        let virt = ctx.virtual_bounds();
                        let u = PhysRect::from_edges(
                            cur_rect.x.min(cand.rect.x),
                            cur_rect.y.min(cand.rect.y),
                            cur_rect.right().max(cand.rect.right()),
                            cur_rect.bottom().max(cand.rect.bottom()),
                        );
                        if let Some(merged) = u.intersect(&virt) {
                            if merged != cur_rect {
                                self.push_rect_undo(cur_rect);
                                self.cursor = p;
                                self.state = State::Confirmed { rect: merged, picked_level: None };
                                return Effect::Redraw;
                            }
                        }
                    }
                }
            } else if !is_shift && !had_grip && click_slop {
                let expanded = expand_rect_to_point(cur_rect, p, ctx.virtual_bounds());
                if expanded != cur_rect {
                    let before = self.click_expand.as_ref().map_or(cur_rect, |expand| expand.before);
                    self.push_rect_undo(before);
                    self.click_expand = Some(ClickExpand { at: p, before, after: expanded, second_down: self.click_expand.is_some() });
                    self.cursor = p;
                    self.state = State::Confirmed { rect: expanded, picked_level: None };
                    return Effect::Redraw;
                }
            }
            return Effect::None;
        }
        match (was, self.rect()) {
            // 클릭 = 지금 강조를 확정(S08: 손잡이·방향키)
            (Some(_), Some(r)) if matches!(self.state, State::Hover { .. }) => self.confirm(r, self.picked_level()),
            _ => Effect::None,
        }
    }

    fn on_alt(&mut self, alt_down: bool, ctx: &mut dyn Context) -> Effect {
        let before = self.display_sig();
        self.magnet = self.magnet_enabled && !alt_down;
        if !self.update_active_geometry(self.cursor, false, ctx.scale_at(self.cursor), ctx.virtual_bounds()) {
            return Effect::None;
        }
        if self.display_sig() != before { Effect::Redraw } else { Effect::None }
    }

    fn on_shift(&mut self, shift_down: bool, ctx: &mut dyn Context) -> Effect {
        let before = self.display_sig();
        self.shift = shift_down;
        if !self.update_active_geometry(self.cursor, false, ctx.scale_at(self.cursor), ctx.virtual_bounds()) {
            return Effect::None;
        }
        if self.display_sig() != before { Effect::Redraw } else { Effect::None }
    }

    fn on_move_with_mods(&mut self, p: PhysPoint, alt: Option<bool>, shift: Option<bool>, ctx: &mut dyn Context) -> Effect {
        if self.is_idle_confirmed() {
            self.cursor = p;
            if let Some(s) = shift {
                self.shift = s;
            }
            return Effect::None;
        }
        let moved = p != self.cursor;
        let before = self.display_sig();
        self.cursor = p;
        self.magnet = self.magnet_enabled && !alt.unwrap_or_else(|| ctx.alt_down());
        if let Some(s) = shift {
            self.shift = s;
        }
        if let Some(down) = self.pressed {
            let slop = drag_slop_px(ctx.scale_at(down));
            let far = (p.x - down.x).abs() > slop || (p.y - down.y).abs() > slop;
            if far && matches!(self.state, State::Confirmed { .. }) {
                self.click_expand = None;
                if let Some((grip, base)) = self.grip_down.take() {
                    let edges = if grip == Grip::Move {
                        self.armed_edges = None;
                        Edges::default()
                    } else {
                        self.armed_edges.take().unwrap_or_else(|| collect_edges(ctx, down))
                    };
                    self.state = State::Adjust { grip, base, from: down, cur: base, snap: SnapState::default(), edges, last_raw: None, fast_streak: 0 };
                }
            }
            if far && !matches!(self.state, State::Drag { .. } | State::Adjust { .. }) {
                let edges = self.armed_edges.take().unwrap_or_else(|| collect_edges(ctx, down));
                let mut snap = SnapState::default();
                let anchor = if self.magnet {
                    snap_point_spatial(down, (down.x, down.x), (down.y, down.y), &edges, ctx.scale_at(down), true, &mut snap)
                } else {
                    down
                };
                self.rect_undo_stack.clear();
                self.state = State::Drag { anchor, cur: p, snap: SnapState::default(), edges, bounds: ctx.virtual_bounds(), last_raw: None, fast_streak: 0 };
            }
        }
        let scale = ctx.scale_at(p);
        let virt = ctx.virtual_bounds();
        if self.update_active_geometry(p, true, scale, virt) {
            return if self.display_sig() != before { Effect::Redraw } else { Effect::None };
        }
        match &mut self.state {
            State::Hover { fresh: true, .. } => {
                if (p.x - self.entry.x).abs() > FRESH_SLOP || (p.y - self.entry.y).abs() > FRESH_SLOP {
                    self.rehover(ctx);
                    Effect::Redraw
                } else {
                    Effect::None
                }
            }
            State::Hover { .. } if moved => {
                let before_rect = self.rect();
                self.rehover_with_hysteresis(ctx, true);
                if self.rect() != before_rect {
                    Effect::Redraw
                } else {
                    Effect::None
                }
            }
            _ => Effect::None,
        }
    }

    fn on_wheel(&mut self, dy: i32, ctx: &mut dyn Context) -> Effect {
        if let State::Hover { fresh: true, chain, .. } = &self.state {
            // 진입 직후 휠: 인식 사슬을 만들고 모니터 자리에서 시작
            let mon = chain.first().map(|n| n.rect);
            self.rehover(ctx);
            if let State::Hover { chain, level, .. } = &mut self.state {
                if let Some(i) = chain.iter().position(|n| Some(n.rect) == mon) {
                    *level = i;
                }
            }
        }
        let State::Hover { chain, level, .. } = &mut self.state else { return Effect::None };
        if chain.is_empty() {
            return Effect::None;
        }
        let max_idx = (chain.len() - 1).min(i32::MAX as usize) as i32;
        let cur = (*level).min(max_idx as usize) as i32;
        let next = cur.saturating_sub(dy).clamp(0, max_idx) as usize;
        if next == *level {
            if dy == 0 {
                return Effect::None;
            }
            // 끝에서 더 굴리면 무반응 대신 튕김을 알린다: 반대로 굴리라는 신호.
            self.edge_bump = (self.edge_bump.0.wrapping_add(1).max(1), if dy < 0 { -1 } else { 1 });
            return Effect::Redraw;
        }
        *level = next;
        self.intent = LevelIntent::of(chain, next);
        Effect::Redraw
    }

    fn on_key(&mut self, k: Key, ctx: &mut dyn Context) -> Effect {
        let code = k.code.as_str();
        let on = |combo: &str| matches(combo, &k);
        // Esc는 설정과 상관없이 늘 취소(빠져나갈 길)
        if on(&self.keys.cancel) || code == "Escape" || k.key == "Escape" {
            return Effect::Cancel;
        }
        // Ctrl+C·Cmd+C는 늘 복사(다른 앱과 같은 습관)
        let plain_c = code == "KeyC" && (k.ctrl || k.meta) && !k.shift && !k.alt;
        if on(&self.keys.copy) || plain_c {
            return self.rect().map_or(Effect::None, Effect::Copy);
        }
        if on(&self.keys.save_as) {
            return self.rect().map_or(Effect::None, Effect::SaveAs);
        }
        if on(&self.keys.quick) {
            return self.rect().map_or(Effect::None, |rect| Effect::Save { rect, quick: true });
        }
        if on(&self.keys.save) {
            return self.rect().map_or(Effect::None, |rect| Effect::Save { rect, quick: false });
        }
        // Ctrl+Z · Cmd+Z: 확정 상태에서 Shift+클릭 등 직전 선택 사각형으로 되돌린다.
        if matches!(self.state, State::Confirmed { .. })
            && (code == "KeyZ" || k.key.eq_ignore_ascii_case("z"))
            && (k.ctrl || k.meta)
            && !k.shift
            && !k.alt
            && self.undo_rect()
        {
            return Effect::Redraw;
        }
        // F1 핀 고정(Ctrl+V / Cmd+V): 반드시 영역 확정(Confirmed) 상태에서만 동작한다.
        if matches!(self.state, State::Confirmed { .. }) && on(&self.keys.pin) {
            return self.rect().map_or(Effect::None, Effect::Pin);
        }
        if on(&self.keys.full) {
            let mon = ctx.monitor_at(self.cursor);
            let target = if self.rect() == Some(mon) { ctx.virtual_bounds() } else { mon };
            return self.confirm(target, None);
        }
        // Tab(창↔요소 전환): 탐색(Hover) 단계에서만 동작(확정 후 Tab+드래그 타원/범위 보호).
        if matches!(self.state, State::Hover { .. }) && on(&self.keys.detect) {
            self.elements = !self.elements;
            self.intent = None;
            self.rehover(ctx);
            return Effect::Redraw;
        }
        if on(&self.keys.cursor) {
            self.cursor_included = !self.cursor_included;
            return Effect::Redraw;
        }
        if k.key == "?" || (code == "Slash" && k.shift) {
            self.help = !self.help;
            return Effect::Redraw;
        }
        if on(&self.keys.last) {
            return match ctx.history().first() {
                Some(r) => {
                    self.history_at = Some(0);
                    self.confirm(*r, None)
                }
                None => Effect::Notice("island.capture.noRecent"),
            };
        }
        let (older, newer) = (on(&self.keys.prev), on(&self.keys.next));
        if older || newer {
            let list = ctx.history();
            if list.is_empty() {
                return Effect::Notice("island.capture.noRecent");
            }
            let i = match self.history_at {
                None => 0,
                Some(i) if older => (i + 1).min(list.len() - 1),
                Some(i) => i.saturating_sub(1),
            };
            self.history_at = Some(i);
            return self.confirm(list[i], None);
        }
        // 방향키: 범위가 정해진 뒤(강조 중이면 그 범위를 확정하고) 1 px
        let dir = match code {
            "ArrowLeft" => Some((-1, 0)),
            "ArrowRight" => Some((1, 0)),
            "ArrowUp" => Some((0, -1)),
            "ArrowDown" => Some((0, 1)),
            _ => None,
        };
        if let Some((dx, dy)) = dir {
            let Some(r) = self.rect() else { return Effect::None };
            let v = ctx.virtual_bounds();
            let next = if k.ctrl {
                // 그쪽 변을 늘림
                let (mut l, mut t, mut rr, mut b) = (r.x, r.y, r.right(), r.bottom());
                match (dx, dy) {
                    (-1, _) => l = l.saturating_sub(1),
                    (1, _) => rr = rr.saturating_add(1),
                    (_, -1) => t = t.saturating_sub(1),
                    _ => b = b.saturating_add(1),
                }
                PhysRect::from_edges(l.max(v.x), t.max(v.y), rr.min(v.right()), b.min(v.bottom()))
            } else if k.shift {
                // 그쪽 변을 줄임(최소 1×1)
                let (mut l, mut t, mut rr, mut b) = (r.x, r.y, r.right(), r.bottom());
                match (dx, dy) {
                    (-1, _) => rr = rr.saturating_sub(1).max(l.saturating_add(1)),
                    (1, _) => l = l.saturating_add(1).min(rr.saturating_sub(1)),
                    (_, -1) => b = b.saturating_sub(1).max(t.saturating_add(1)),
                    _ => t = t.saturating_add(1).min(b.saturating_sub(1)),
                }
                PhysRect::from_edges(l, t, rr, b)
            } else {
                let max_x = v.right().saturating_sub(r.w).max(v.x);
                let max_y = v.bottom().saturating_sub(r.h).max(v.y);
                let x = r.x.saturating_add(dx).clamp(v.x, max_x);
                let y = r.y.saturating_add(dy).clamp(v.y, max_y);
                PhysRect::new(x, y, r.w, r.h)
            };
            return self.confirm(next, None);
        }
        // WASD: 범위 정하기 전 커서 1 px
        if matches!(self.state, State::Hover { .. }) && !k.ctrl && !k.alt {
            let d = match code {
                "KeyW" => Some((0, -1)),
                "KeyA" => Some((-1, 0)),
                "KeyS" => Some((0, 1)),
                "KeyD" => Some((1, 0)),
                _ => None,
            };
            if let Some((dx, dy)) = d {
                let p = PhysPoint {
                    x: self.cursor.x.saturating_add(dx),
                    y: self.cursor.y.saturating_add(dy),
                };
                self.on_move_with_mods(p, None, None, ctx);
                return Effect::SetCursor(p);
            }
        }
        Effect::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recog::Control;

    struct Ctx {
        hist: Vec<PhysRect>,
        alt: bool,
        edges_calls: usize,
        extra_shift: i32,
    }

    const MON: PhysRect = PhysRect::new(0, 0, 1920, 1080);
    const WIN: PhysRect = PhysRect::new(100, 100, 1200, 800);

    fn node(rect: PhysRect, kind: NodeKind) -> Node {
        Node { rect, kind, score: 0.8, sources: 1, hidden_container: false }
    }

    impl Context for Ctx {
        fn chain_at(&mut self, p: PhysPoint, elements: bool) -> (Vec<Node>, Option<u64>) {
            let mut c = Vec::new();
            if elements && WIN.contains(p) {
                c.push(node(PhysRect::new(300 + self.extra_shift, p.y / 40 * 40, 300, 40), NodeKind::Element(Control::DataItem)));
                c.push(node(PhysRect::new(300, 200, 600, 600), NodeKind::Element(Control::Table)));
            }
            if WIN.contains(p) {
                c.push(node(WIN, NodeKind::Window));
            }
            c.push(node(MON, NodeKind::Monitor));
            (c, WIN.contains(p).then_some(7))
        }
        fn edges(&mut self, _around: PhysPoint) -> Edges {
            self.edges_calls += 1;
            let mut e = Edges::from_rects(&[WIN]);
            e.set_rects([WIN]);
            e
        }
        fn monitor_at(&self, _p: PhysPoint) -> PhysRect {
            MON
        }
        fn virtual_bounds(&self) -> PhysRect {
            PhysRect::new(0, 0, 3840, 1080)
        }
        fn scale_at(&self, _p: PhysPoint) -> f64 {
            1.0
        }
        fn history(&self) -> Vec<PhysRect> {
            self.hist.clone()
        }
        fn alt_down(&self) -> bool {
            self.alt
        }
    }

    fn ctx() -> Ctx {
        Ctx { hist: vec![PhysRect::new(10, 10, 50, 50), PhysRect::new(20, 20, 60, 60)], alt: false, edges_calls: 0, extra_shift: 0 }
    }

    fn key(code: &str) -> Input {
        Input::Key(Key { key: code.into(), code: code.into(), ..Default::default() })
    }

    #[test]
    fn 진입은_모니터_전체이고_움직이면_인식이_이어받는다() {
        let mut c = ctx();
        let mut s = Selector::new(PhysPoint { x: 400, y: 330 }, &c);
        assert_eq!(s.rect(), Some(MON));
        assert_eq!(s.handle(Input::Move(PhysPoint { x: 401, y: 331 }), &mut c), Effect::None, "3 px 안은 그대로");
        assert_eq!(s.rect(), Some(MON));
        assert_eq!(s.handle(Input::Move(PhysPoint { x: 410, y: 330 }), &mut c), Effect::Redraw);
        assert_eq!(s.rect(), Some(PhysRect::new(300, 320, 300, 40)), "행");
        let v = s.view();
        assert_eq!(v.path, vec!["창", "표", "행"]);
        assert_eq!(v.level, 2);
    }

    #[test]
    fn 직접_정하거나_되살린_범위에는_인식_단계가_없다() {
        let mut c = ctx();
        let p = PhysPoint { x: 410, y: 330 };
        let mut s = Selector::new(PhysPoint { x: 400, y: 330 }, &c);
        s.handle(Input::Move(p), &mut c);
        assert_eq!(s.picked_level(), Some(0));
        s.handle(key("KeyR"), &mut c);
        assert_eq!(s.rect(), c.hist.first().copied());
        assert_eq!(s.picked_level(), None);

        s.handle(Input::Down(p, Button::Right), &mut c);
        s.handle(Input::Down(p, Button::Left), &mut c);
        let end = PhysPoint { x: 700, y: 500 };
        s.handle(Input::Move(end), &mut c);
        s.handle(Input::Up(end, Button::Left), &mut c);
        assert_eq!(s.picked_level(), None);
        s.handle(Input::Down(p, Button::Right), &mut c);
        assert!(s.picked_level().is_some());
        assert_eq!(s.with_confirmed(WIN).picked_level(), None);
    }

    #[test]
    fn 휠이_사슬_끝에_닿으면_범위는_그대로_두고_튕김을_알린다() {
        let mut c = ctx();
        let mut s = Selector::new(PhysPoint { x: 400, y: 330 }, &c);
        s.handle(Input::Move(PhysPoint { x: 410, y: 330 }), &mut c);
        assert_eq!(s.view().edge_bump, 0);
        // 가장 큰 범위까지 넓힌다(사슬 길이보다 넉넉히).
        for _ in 0..16 {
            if s.handle(Input::Wheel(-1), &mut c) == Effect::Redraw && s.view().edge_bump > 0 {
                break;
            }
        }
        let top = s.rect();
        let v = s.view();
        assert_eq!((v.edge_bump, v.edge_dir), (1, -1), "넓히기 끝");
        assert_eq!(s.handle(Input::Wheel(-1), &mut c), Effect::Redraw);
        assert_eq!(s.rect(), top, "끝에서는 범위가 그대로");
        assert_eq!(s.view().edge_bump, 2);
        // 가장 작은 범위까지 좁히면 반대 방향 튕김.
        for _ in 0..16 {
            if s.view().edge_dir == 1 {
                break;
            }
            s.handle(Input::Wheel(1), &mut c);
        }
        let v = s.view();
        assert_eq!(v.edge_dir, 1, "좁히기 끝");
        assert_eq!(v.edge_bump, 3);
        let json = serde_json::to_value(&v).unwrap();
        assert_eq!(json["edgeBump"], 3);
        assert_eq!(json["edgeDir"], 1);
    }

    #[test]
    fn 휠은_부모_자식이고_깊이를_기억한다() {
        let mut c = ctx();
        let mut s = Selector::new(PhysPoint { x: 400, y: 330 }, &c);
        s.handle(Input::Move(PhysPoint { x: 410, y: 330 }), &mut c);
        s.handle(Input::Wheel(-1), &mut c);
        assert_eq!(s.rect(), Some(PhysRect::new(300, 200, 600, 600)), "표");
        s.handle(Input::Move(PhysPoint { x: 420, y: 500 }), &mut c);
        assert_eq!(s.rect(), Some(PhysRect::new(300, 200, 600, 600)), "옮겨도 표");
        s.handle(Input::Wheel(1), &mut c);
        assert_eq!(s.rect().unwrap().h, 40);
    }

    #[test]
    fn 같은_종류가_겹쳐도_휠로_올린_단계는_1px_이동과_늦은_근거에도_유지된다() {
        // 맥 AXGroup·AXScrollArea처럼 같은 종류(Group)가 겹친 사슬: [작은 묶음, 중간 묶음, 큰 묶음, 창, 모니터]
        const SMALL: PhysRect = PhysRect::new(400, 300, 120, 40);
        const MID: PhysRect = PhysRect::new(350, 250, 400, 300);
        const BIG: PhysRect = PhysRect::new(200, 150, 900, 700);
        struct GroupsCtx;
        impl Context for GroupsCtx {
            fn chain_at(&mut self, p: PhysPoint, _elements: bool) -> (Vec<Node>, Option<u64>) {
                let mut c = Vec::new();
                if WIN.contains(p) {
                    for r in [SMALL, MID, BIG] {
                        if r.contains(p) {
                            c.push(node(r, NodeKind::Element(Control::Group)));
                        }
                    }
                    c.push(node(WIN, NodeKind::Window));
                }
                c.push(node(MON, NodeKind::Monitor));
                (c, WIN.contains(p).then_some(7))
            }
            fn edges(&mut self, _around: PhysPoint) -> Edges { Edges::default() }
            fn monitor_at(&self, _p: PhysPoint) -> PhysRect { MON }
            fn virtual_bounds(&self) -> PhysRect { MON }
            fn scale_at(&self, _p: PhysPoint) -> f64 { 1.0 }
            fn history(&self) -> Vec<PhysRect> { Vec::new() }
        }
        let mut c = GroupsCtx;
        let mut s = Selector::new(pt(450, 320), &c);
        s.handle(Input::Move(pt(460, 320)), &mut c);
        // 휠로 중간 묶음(사슬 1)까지 맞춘다
        for _ in 0..8 {
            match s.picked_level() {
                Some(1) => break,
                Some(l) if l > 1 => s.handle(Input::Wheel(1), &mut c),
                _ => s.handle(Input::Wheel(-1), &mut c),
            };
        }
        assert_eq!(s.rect(), Some(MID), "휠로 고른 중간 묶음");
        s.handle(Input::Move(pt(461, 320)), &mut c);
        assert_eq!(s.rect(), Some(MID), "1 px 움직여도 중간 묶음(안쪽 묶음으로 되돌아가지 않음)");
        s.refresh(&mut c);
        assert_eq!(s.rect(), Some(MID), "늦게 온 근거로 사슬을 다시 만들어도 중간 묶음");
        // 바깥 묶음을 골랐으면 옮겨도 바깥 묶음
        s.handle(Input::Wheel(-1), &mut c);
        assert_eq!(s.rect(), Some(BIG));
        s.handle(Input::Move(pt(470, 330)), &mut c);
        assert_eq!(s.rect(), Some(BIG));
    }

    #[test]
    fn 진입_직후_휠은_모니터에서_시작() {
        let mut c = ctx();
        let mut s = Selector::new(PhysPoint { x: 400, y: 330 }, &c);
        s.handle(Input::Wheel(1), &mut c);
        assert_eq!(s.rect(), Some(WIN), "모니터 → 한 단계 작게 = 창");
    }

    #[test]
    fn tab은_창만_보기() {
        let mut c = ctx();
        let mut s = Selector::new(PhysPoint { x: 400, y: 330 }, &c);
        s.handle(Input::Move(PhysPoint { x: 410, y: 330 }), &mut c);
        s.handle(key("Tab"), &mut c);
        assert_eq!(s.rect(), Some(WIN));
    }

    #[test]
    fn 클릭은_확정_방향키로_다듬고_enter는_복사() {
        let mut c = ctx();
        let mut s = Selector::new(PhysPoint { x: 400, y: 330 }, &c);
        s.handle(Input::Move(PhysPoint { x: 410, y: 330 }), &mut c);
        s.handle(Input::Down(PhysPoint { x: 410, y: 330 }, Button::Left), &mut c);
        s.handle(Input::Up(PhysPoint { x: 410, y: 330 }, Button::Left), &mut c);
        assert_eq!(s.view().phase, Phase::Confirmed);
        s.handle(key("ArrowRight"), &mut c);
        assert_eq!(s.rect(), Some(PhysRect::new(301, 320, 300, 40)));
        s.handle(Input::Key(Key { code: "ArrowDown".into(), key: "ArrowDown".into(), ctrl: true, ..Default::default() }), &mut c);
        assert_eq!(s.rect().unwrap().h, 41);
        s.handle(Input::Key(Key { code: "ArrowLeft".into(), key: "ArrowLeft".into(), shift: true, ..Default::default() }), &mut c);
        assert_eq!(s.rect().unwrap().w, 299);
        assert_eq!(s.handle(key("Enter"), &mut c), Effect::Copy(PhysRect::new(301, 320, 299, 41)));
    }

    #[test]
    fn 드래그는_자석에_붙고_alt면_끈다() {
        let mut c = ctx();
        let mut s = Selector::new(PhysPoint { x: 50, y: 50 }, &c);
        s.handle(Input::Down(PhysPoint { x: 104, y: 97 }, Button::Left), &mut c);
        s.handle(Input::Move(PhysPoint { x: 600, y: 500 }), &mut c);
        assert_eq!(s.view().phase, Phase::Drag);
        assert_eq!(s.rect().unwrap().x, 100, "시작점이 창 왼쪽 변에 붙음");
        s.handle(Input::Move(PhysPoint { x: 1296, y: 500 }), &mut c);
        assert_eq!(s.rect().unwrap().right(), 1300, "끝점이 창 오른쪽 변에 붙음");
        assert_eq!(s.view().guides.len(), 1);
        c.alt = true;
        s.handle(Input::Move(PhysPoint { x: 1296, y: 500 }), &mut c);
        assert_eq!(s.rect().unwrap().right(), 1296);
        assert!(!s.view().magnet);
        let e = s.handle(Input::Up(PhysPoint { x: 1296, y: 500 }, Button::Left), &mut c);
        assert_eq!(e, Effect::Redraw);
        assert_eq!(s.view().phase, Phase::Confirmed);
    }

    #[test]
    fn 우클릭은_다시_정하기_한_번_더면_취소() {
        let mut c = ctx();
        let mut s = Selector::new(PhysPoint { x: 400, y: 330 }, &c);
        s.handle(key("KeyR"), &mut c);
        assert_eq!(s.rect(), Some(PhysRect::new(10, 10, 50, 50)), "R = 직전 범위");
        assert_eq!(s.handle(Input::Down(PhysPoint { x: 400, y: 330 }, Button::Right), &mut c), Effect::Redraw);
        assert_eq!(s.view().phase, Phase::Hover);
        assert_eq!(s.handle(Input::Down(PhysPoint { x: 400, y: 330 }, Button::Right), &mut c), Effect::Cancel);
    }

    #[test]
    fn 지난_범위와_전체_화면과_보조_키() {
        let mut c = ctx();
        let mut s = Selector::new(PhysPoint { x: 400, y: 330 }, &c);
        s.handle(key("Comma"), &mut c);
        s.handle(key("Comma"), &mut c);
        assert_eq!(s.rect().unwrap().x, 20);
        s.handle(key("Period"), &mut c);
        assert_eq!(s.rect().unwrap().x, 10);
        let ctrl_a = Input::Key(Key { code: "KeyA".into(), key: "a".into(), ctrl: true, ..Default::default() });
        s.handle(ctrl_a.clone(), &mut c);
        assert_eq!(s.rect(), Some(MON));
        s.handle(ctrl_a, &mut c);
        assert_eq!(s.rect(), Some(PhysRect::new(0, 0, 3840, 1080)), "한 번 더 = 전체");
        s.handle(key("Backquote"), &mut c);
        assert!(s.view().cursor_included);
        assert_eq!(s.handle(Input::Key(Key { code: "KeyS".into(), key: "s".into(), ctrl: true, shift: true, ..Default::default() }), &mut c), Effect::SaveAs(PhysRect::new(0, 0, 3840, 1080)), "Ctrl+Shift+S = 다른 이름으로 저장");
        assert_eq!(s.handle(Input::Key(Key { code: "KeyS".into(), key: "s".into(), ctrl: true, alt: true, ..Default::default() }), &mut c), Effect::Save { rect: PhysRect::new(0, 0, 3840, 1080), quick: true }, "Ctrl+Alt+S = 빠른 저장 폴더에 저장");
        assert_eq!(s.handle(Input::Key(Key { code: "KeyS".into(), key: "s".into(), ctrl: true, ..Default::default() }), &mut c), Effect::Save { rect: PhysRect::new(0, 0, 3840, 1080), quick: false }, "Ctrl+S = 지정 폴더에 저장");
        assert_eq!(s.handle(key("Escape"), &mut c), Effect::Cancel);
    }

    #[test]
    fn wasd는_커서를_1px() {
        let mut c = ctx();
        let mut s = Selector::new(PhysPoint { x: 400, y: 330 }, &c);
        // 한글 입력 중이어도 code로
        let e = s.handle(Input::Key(Key { code: "KeyD".into(), key: "ㅇ".into(), ..Default::default() }), &mut c);
        assert_eq!(e, Effect::SetCursor(PhysPoint { x: 401, y: 330 }));
    }

    #[test]
    fn 화면_안_키는_설정값을_따른다() {
        // R-KEY-6: 복사를 Space로 바꾸면 Space = 복사, Enter = 아무것도 안 함. Esc는 늘 취소.
        let mut c = ctx();
        let keys = CaptureKeys { copy: "Space".into(), cancel: "Q".into(), save: "Cmd+S".into(), ..CaptureKeys::default() };
        let mut s = Selector::new(PhysPoint { x: 400, y: 330 }, &c).with_keys(keys);
        s.handle(Input::Move(PhysPoint { x: 420, y: 330 }), &mut c);
        let r = s.rect().unwrap();
        assert_eq!(s.handle(key("Enter"), &mut c), Effect::None, "Enter는 이제 복사가 아님");
        assert_eq!(s.handle(key("Space"), &mut c), Effect::Copy(r));
        let ctrl_s = Input::Key(Key { code: "KeyS".into(), key: "s".into(), ctrl: true, ..Default::default() });
        assert_ne!(s.handle(ctrl_s, &mut c), Effect::Save { rect: r, quick: false }, "맥 값 Cmd+S로 바뀌었으니 Ctrl+S는 저장 아님");
        let cmd_s = Input::Key(Key { code: "KeyS".into(), key: "s".into(), meta: true, ..Default::default() });
        assert_eq!(s.handle(cmd_s, &mut c), Effect::Save { rect: r, quick: false });
        let cmd_c = Input::Key(Key { code: "KeyC".into(), key: "c".into(), meta: true, ..Default::default() });
        assert_eq!(s.handle(cmd_c, &mut c), Effect::Copy(r), "Cmd+C·Ctrl+C는 늘 복사");
        assert_eq!(s.handle(key("KeyQ"), &mut c), Effect::Cancel);
        assert_eq!(s.handle(key("Escape"), &mut c), Effect::Cancel, "Esc는 늘 빠져나감");
    }

    #[test]
    fn 툴바_단추는_키와_같은_결과() {
        let mut c = ctx();
        let mut s = Selector::new(PhysPoint { x: 400, y: 330 }, &c);
        s.handle(Input::Move(PhysPoint { x: 420, y: 330 }), &mut c);
        s.handle(Input::Down(PhysPoint { x: 420, y: 330 }, Button::Left), &mut c);
        s.handle(Input::Up(PhysPoint { x: 420, y: 330 }, Button::Left), &mut c);
        assert_eq!(s.view().phase, Phase::Confirmed);
        let r = s.rect().unwrap();
        assert_eq!(s.handle(Input::Command(Command::Copy), &mut c), Effect::Copy(r));
        assert_eq!(s.handle(Input::Command(Command::Save), &mut c), Effect::Save { rect: r, quick: false });
        assert_eq!(s.handle(Input::Command(Command::QuickSave), &mut c), Effect::Save { rect: r, quick: true });
        assert_eq!(s.handle(Input::Command(Command::Pin), &mut c), Effect::Pin(r));
        assert_eq!(s.handle(Input::Command(Command::Cancel), &mut c), Effect::Cancel);
    }

    #[test]
    fn 근거_보기는_켰을_때만_마디마다() {
        let mut c = ctx();
        let mut off = Selector::new(PhysPoint { x: 400, y: 330 }, &c);
        off.handle(Input::Move(PhysPoint { x: 420, y: 330 }), &mut c);
        assert!(off.view().evidence.is_empty(), "기본은 꺼짐");
        let mut on = Selector::new(PhysPoint { x: 400, y: 330 }, &c).with_evidence(true);
        on.handle(Input::Move(PhysPoint { x: 420, y: 330 }), &mut c);
        let v = on.view();
        assert!(!v.evidence.is_empty());
        assert_eq!(v.evidence.iter().filter(|e| e.current).count(), 1, "지금 강조는 하나");
        assert_eq!(v.evidence.iter().find(|e| e.current).map(|e| e.rect), v.rect);
        assert_eq!(source_letters(src::W | src::A | src::V), "W·A·V");
        assert_eq!(source_letters(0), "");
    }

    #[test]
    fn 확정_범위로_바로_시작할_수_있다() {
        let c = ctx();
        let rect = PhysRect::new(120, 140, 320, 180);
        let s = Selector::new(PhysPoint { x: 200, y: 200 }, &c).with_confirmed(rect);
        let v = s.view();
        assert_eq!(v.phase, Phase::Confirmed);
        assert_eq!(s.rect(), Some(rect));
        assert_eq!(v.rect, Some(rect));
    }

    fn pt(x: i32, y: i32) -> PhysPoint {
        PhysPoint { x, y }
    }

    /// 확정한 범위 R = (400,300)~(800,600). 자석 후보(WIN 변)에서 멀리 둔다.
    const R: PhysRect = PhysRect::new(400, 300, 400, 300);

    fn confirmed(c: &mut Ctx) -> Selector {
        Selector::new(pt(10, 10), c).with_confirmed(R)
    }

    fn drag(s: &mut Selector, c: &mut Ctx, from: PhysPoint, to: PhysPoint) -> Effect {
        s.handle(Input::Down(from, Button::Left), c);
        s.handle(Input::Move(PhysPoint { x: (from.x + to.x) / 2, y: (from.y + to.y) / 2 }), c);
        s.handle(Input::Move(to), c);
        s.handle(Input::Up(to, Button::Left), c)
    }

    fn click(s: &mut Selector, c: &mut Ctx, at: PhysPoint) {
        s.handle(Input::Down(at, Button::Left), c);
        s.handle(Input::Up(at, Button::Left), c);
    }

    #[test]
    fn 바깥_더블클릭은_넓히기_전_범위를_복사한다() {
        let mut c = ctx();
        let mut s = confirmed(&mut c);
        click(&mut s, &mut c, pt(950, 450));
        click(&mut s, &mut c, pt(952, 451));
        assert_eq!(s.handle(Input::DoubleClick(pt(952, 451)), &mut c), Effect::Copy(R));
        assert_eq!(s.rect(), Some(R));
        assert!(!s.undo_rect());
    }

    #[test]
    fn 바깥_한번_클릭뒤_enter는_넓힌_범위를_복사한다() {
        let mut c = ctx();
        let mut s = confirmed(&mut c);
        click(&mut s, &mut c, pt(950, 450));
        assert_eq!(s.handle(key("Enter"), &mut c), Effect::Copy(PhysRect::new(400, 300, 551, 300)));
    }

    #[test]
    fn 바깥_다른자리_더블클릭은_두번째_확장만_되돌린다() {
        let mut c = ctx();
        let mut s = confirmed(&mut c);
        click(&mut s, &mut c, pt(950, 450));
        let first = s.rect().unwrap();
        let next = pt(550, 150);
        click(&mut s, &mut c, next);
        click(&mut s, &mut c, next);
        assert_eq!(s.handle(Input::DoubleClick(next), &mut c), Effect::Copy(first));
        assert!(s.undo_rect());
        assert_eq!(s.rect(), Some(R));
    }

    #[test]
    fn 바깥_한번_클릭뒤_같은자리에서_새로_더블클릭하면_넓힌_범위를_유지한다() {
        let mut c = ctx();
        let mut s = confirmed(&mut c);
        let at = pt(950, 450);
        click(&mut s, &mut c, at);
        let expanded = s.rect().unwrap();
        click(&mut s, &mut c, at);
        click(&mut s, &mut c, at);
        assert_eq!(s.handle(Input::DoubleClick(at), &mut c), Effect::Copy(expanded));
    }

    #[test]
    fn 잡는_자리는_귀_변_안_밖() {
        let e = |left, top, right, bottom| Some(Grip::Edges { left, top, right, bottom });
        assert_eq!(grip_at(R, pt(400, 300), 6), e(true, true, false, false), "왼쪽 위 귀");
        assert_eq!(grip_at(R, pt(805, 596), 6), e(false, false, true, true), "오른쪽 아래 귀(바깥 5 px)");
        assert_eq!(grip_at(R, pt(600, 302), 6), e(false, true, false, false), "위 변");
        assert_eq!(grip_at(R, pt(395, 450), 6), e(true, false, false, false), "왼쪽 변(바깥)");
        assert_eq!(grip_at(R, pt(600, 450), 6), Some(Grip::Move), "안 = 옮기기");
        assert_eq!(grip_at(R, pt(300, 450), 6), None, "밖");
        // 아주 좁은 범위: 양쪽 변이 다 가까우면 더 가까운 쪽
        let thin = PhysRect::new(100, 100, 4, 50);
        assert_eq!(grip_at(thin, pt(104, 120), 6), e(false, false, true, false));
    }

    #[test]
    fn 끌기_결과는_화면_안이고_변을_넘기면_뒤집힌다() {
        let b = PhysRect::new(0, 0, 3840, 1080);
        assert_eq!(adjust_rect(R, Grip::Move, pt(500, 400), pt(560, 380), b), PhysRect::new(460, 280, 400, 300));
        assert_eq!(adjust_rect(R, Grip::Move, pt(500, 400), pt(-900, 400), b).x, 0, "왼쪽 끝에서 멈춤");
        let right = Grip::Edges { left: false, top: false, right: true, bottom: false };
        assert_eq!(adjust_rect(R, right, pt(800, 450), pt(900, 450), b), PhysRect::new(400, 300, 500, 300));
        assert_eq!(adjust_rect(R, right, pt(800, 450), pt(300, 450), b), PhysRect::new(300, 300, 100, 300), "왼쪽 변 너머 = 뒤집힘");
        assert_eq!(adjust_rect(R, right, pt(800, 450), pt(400, 450), b).w, 1, "최소 1 px");
    }

    #[test]
    fn 확정한_범위_안을_끌면_옮기고_크기는_그대로() {
        let mut c = ctx();
        let mut s = confirmed(&mut c);
        assert_eq!(drag(&mut s, &mut c, pt(600, 450), pt(650, 420)), Effect::Redraw);
        assert_eq!(s.rect(), Some(PhysRect::new(450, 270, 400, 300)));
        assert_eq!(s.view().phase, Phase::Confirmed, "놓으면 다시 확정");
    }

    #[test]
    fn 변과_귀를_끌면_그쪽만_바뀐다() {
        let mut c = ctx();
        let mut s = confirmed(&mut c);
        drag(&mut s, &mut c, pt(799, 450), pt(950, 470));
        assert_eq!(s.rect(), Some(PhysRect::new(400, 300, 550, 300)), "오른쪽 변만(세로 움직임은 무시)");
        drag(&mut s, &mut c, pt(400, 300), pt(380, 250));
        assert_eq!(s.rect(), Some(PhysRect::new(380, 250, 570, 350)), "왼쪽 위 귀 = 두 변");
    }

    #[test]
    fn 손보는_동안은_드래그_단계이고_밖을_끌면_새로_그린다() {
        let mut c = ctx();
        let mut s = confirmed(&mut c);
        s.handle(Input::Down(pt(600, 450), Button::Left), &mut c);
        s.handle(Input::Move(pt(640, 450)), &mut c);
        assert_eq!(s.view().phase, Phase::Drag, "툴바를 숨기고 크기 배지");
        s.handle(Input::Up(pt(640, 450), Button::Left), &mut c);
        // 범위 밖에서 끌면 예전처럼 새 범위
        drag(&mut s, &mut c, pt(1500, 900), pt(1700, 1000));
        assert_eq!(s.rect(), Some(PhysRect::new(1500, 900, 200, 100)));
    }

    #[test]
    fn 손볼_때_변은_자석에_붙고_alt면_끈다() {
        let mut c = ctx();
        let mut s = Selector::new(pt(10, 10), &c).with_confirmed(PhysRect::new(400, 300, 400, 300));
        // 오른쪽 변을 WIN 오른쪽(1300) 근처 1296까지 → 1300에 붙음
        drag(&mut s, &mut c, pt(800, 450), pt(1296, 450));
        assert_eq!(s.rect().unwrap().right(), 1300);
        c.alt = true;
        let mut s = Selector::new(pt(10, 10), &c).with_confirmed(PhysRect::new(400, 300, 400, 300));
        drag(&mut s, &mut c, pt(800, 450), pt(1296, 450));
        assert_eq!(s.rect().unwrap().right(), 1296);
    }

    #[test]
    fn 화면_끝까지_줄여도_한_화소는_안에_남는다() {
        let b = PhysRect::new(-100, -60, 200, 120);
        for (from, to, expected) in [
            (pt(-100, 0), pt(120, 0), PhysRect::new(99, -60, 1, 120)),
            (pt(0, -60), pt(0, 80), PhysRect::new(-100, 59, 200, 1)),
            (pt(100, 0), pt(-120, 0), PhysRect::new(-100, -60, 1, 120)),
            (pt(0, 60), pt(0, -80), PhysRect::new(-100, -60, 200, 1)),
        ] {
            assert_eq!(adjust_rect(b, grip_at(b, from, 6).unwrap(), from, to, b), expected);
        }
    }

    #[test]
    fn 놓는_좌표에서_마지막으로_변을_자석에_붙인다() {
        let mut c = ctx();
        let mut s = confirmed(&mut c);
        s.handle(Input::Down(pt(800, 450), Button::Left), &mut c);
        s.handle(Input::Move(pt(1040, 450)), &mut c);
        s.handle(Input::Up(pt(1296, 450), Button::Left), &mut c);
        assert_eq!(s.rect(), Some(PhysRect::new(400, 300, 900, 300)));
        assert_eq!(s.view().phase, Phase::Confirmed);
    }

    #[test]
    fn drag_up_alt_클램프_및_표시값_동등성_가드() {
        let mut c = ctx();
        let mut s = Selector::new(pt(50, 50), &c);
        s.handle(Input::DownWithAlt { point: pt(200, 200), button: Button::Left, alt: Some(false) }, &mut c);
        // 첫 진입은 Redraw
        assert_eq!(s.handle(Input::MoveWithAlt { point: pt(1296, 500), alt: Some(false) }, &mut c), Effect::Redraw);
        assert_eq!(s.rect().unwrap().right(), 1300);
        // 자석에 고정된 채 미세 이동 -> (rect, guides, magnet, phase) 모두 같으므로 Effect::None
        assert_eq!(s.handle(Input::MoveWithAlt { point: pt(1297, 500), alt: Some(false) }, &mut c), Effect::None);
        // 커서 이동 없이 Alt 토글 -> magnet & guides 변경으로 Redraw
        assert_eq!(s.handle(Input::Alt(true), &mut c), Effect::Redraw);
        assert!(!s.view().magnet);
        assert!(s.view().guides.is_empty());
        assert_eq!(s.rect().unwrap().right(), 1297);
        // Up 직전 Alt 해제 -> 스냅 적용 + 가상 화면 밖 클램프
        s.handle(Input::MoveWithAlt { point: pt(1296, 500), alt: Some(true) }, &mut c);
        let up = s.handle(Input::UpWithAlt { point: pt(1296, 500), button: Button::Left, alt: Some(false) }, &mut c);
        assert_eq!(up, Effect::Redraw);
        assert_eq!(s.rect().unwrap().right(), 1300);

        // 가상 화면 밖 드래그는 virtual_bounds 안으로 클램프된다
        let mut s2 = Selector::new(pt(50, 50), &c);
        s2.handle(Input::DownWithAlt { point: pt(200, 200), button: Button::Left, alt: Some(true) }, &mut c);
        s2.handle(Input::MoveWithAlt { point: pt(4500, 1500), alt: Some(true) }, &mut c);
        assert_eq!(s2.rect(), Some(PhysRect::new(200, 200, 3640, 880)));
    }

    #[test]
    fn f1_ctrl_v_고정은_확정_후에만_동작하고_tab_탐색은_hover에서만_동작한다() {
        let mut c = ctx();
        let ctrl_v = Key { key: "v".into(), code: "KeyV".into(), ctrl: true, shift: false, alt: false, meta: false };
        let tab = Key { key: "Tab".into(), code: "Tab".into(), ctrl: false, shift: false, alt: false, meta: false };

        // Hover에서는 Ctrl+V 무효, Tab은 탐색 전환
        let mut hover = Selector::new(pt(300, 300), &c);
        hover.handle(Input::Move(pt(320, 320)), &mut c);
        assert_eq!(hover.handle(Input::Key(ctrl_v.clone()), &mut c), Effect::None);
        assert_eq!(hover.handle(Input::Key(tab.clone()), &mut c), Effect::Redraw);

        // Drag 중에도 Ctrl+V 무효
        let mut dragging = Selector::new(pt(50, 50), &c);
        dragging.handle(Input::Down(pt(200, 200), Button::Left), &mut c);
        dragging.handle(Input::Move(pt(400, 400)), &mut c);
        assert_eq!(dragging.handle(Input::Key(ctrl_v.clone()), &mut c), Effect::None);

        // Confirmed에서만 Ctrl+V → Effect::Pin, Tab → Effect::None(범위 유지)
        let mut conf = confirmed(&mut c);
        let r = conf.rect().unwrap();
        assert_eq!(conf.handle(Input::Key(tab), &mut c), Effect::None);
        assert_eq!(conf.rect(), Some(r));
        assert_eq!(conf.handle(Input::Key(ctrl_v), &mut c), Effect::Pin(r));
    }

    #[test]
    fn move_는_edges를_생략하고_edges그립은_armed_캐시를_재사용한다() {
        let mut c = ctx();
        let mut s = confirmed(&mut c); // rect = (400, 300, 400, 300)
        s.handle(Input::Down(pt(600, 450), Button::Left), &mut c);
        let armed = s.armed_gesture(&mut c).unwrap();
        assert_eq!(armed.grip, Some(Grip::Move));
        assert_eq!(c.edges_calls, 0, "Move 제스처는 armed 시 edges 조회 0회");
        s.handle(Input::Move(pt(650, 470)), &mut c);
        assert_eq!(c.edges_calls, 0, "Move 제스처는 slop 돌파 시에도 edges 조회 0회");

        let mut c2 = ctx();
        let mut s2 = confirmed(&mut c2);
        s2.handle(Input::Down(pt(800, 600), Button::Left), &mut c2);
        let armed2 = s2.armed_gesture(&mut c2).unwrap();
        assert!(is_corner_grip(armed2.grip.unwrap()));
        assert_eq!(c2.edges_calls, 1);
        s2.handle(Input::Move(pt(850, 650)), &mut c2);
        assert_eq!(c2.edges_calls, 1, "armed_edges 캐시를 재사용해 추가 edges 조회 없음");
    }

    #[test]
    fn settled_hover와_빠른이동_흡착억제와_shift_4모서리_비율고정() {
        let mut c = ctx();
        let mut s = Selector::new(pt(300, 300), &c);
        assert!(!s.is_settled_hover());
        s.handle(Input::Move(pt(320, 320)), &mut c);
        assert!(s.is_settled_hover());
        s.handle(Input::Down(pt(320, 320), Button::Left), &mut c);
        assert!(!s.is_settled_hover());
        assert!(s.is_gesture_active());
        s.handle(Input::Up(pt(320, 320), Button::Left), &mut c);
        assert!(!s.is_gesture_active());

        // 연속 빠른 이동(fast_streak >= 2) 시 중간 경계(x=1300)를 건너뛰고 감속하면 스냅된다
        let mut s_fast = Selector::new(pt(50, 50), &c);
        s_fast.handle(Input::Down(pt(200, 200), Button::Left), &mut c);
        s_fast.handle(Input::Move(pt(300, 300)), &mut c); // 첫 스텝(drag 진입)
        s_fast.handle(Input::Move(pt(1200, 500)), &mut c); // fast_streak = 1
        s_fast.handle(Input::Move(pt(1296, 500)), &mut c); // fast_streak = 2 → 신규 스냅 억제
        assert_eq!(s_fast.rect().unwrap().right(), 1296);
        s_fast.handle(Input::Move(pt(1297, 500)), &mut c); // 느린 이동 → 스냅 허용
        assert_eq!(s_fast.rect().unwrap().right(), 1300);

        // Shift 4모서리 비율 고정 + 가상 경계 클램프 + 음수 모니터 + 1축 변/Move 무시
        let neg_bounds = PhysRect::new(-1920, 0, 3840, 1080);
        let base = PhysRect::new(-1000, 200, 400, 200); // 2:1
        let se = Grip::Edges { left: false, top: false, right: true, bottom: true };
        let r_se = adjust_rect_ext(base, se, pt(-600, 400), pt(-400, 550), neg_bounds, true);
        assert_eq!(r_se, PhysRect::new(-1000, 200, 700, 350));
        // flip across anchor (-1000, 200) toward negative x
        let r_flip = adjust_rect_ext(base, se, pt(-600, 400), pt(-1200, 100), neg_bounds, true);
        assert_eq!((r_flip.x, r_flip.y, r_flip.w, r_flip.h), (-1200, 100, 200, 100));
        // boundary clamp keeps ratio without overflowing right=1920
        let edge_base = PhysRect::new(1600, 200, 200, 200); // 1:1
        let r_clamp = adjust_rect_ext(edge_base, se, pt(1800, 400), pt(2200, 800), neg_bounds, true);
        assert!(r_clamp.right() <= neg_bounds.right() && r_clamp.w == r_clamp.h);
        // 1-axis & Move ignore shift_lock
        let right_only = Grip::Edges { left: false, top: false, right: true, bottom: false };
        assert_eq!(
            adjust_rect_ext(base, right_only, pt(-600, 300), pt(-500, 380), neg_bounds, true),
            adjust_rect_ext(base, right_only, pt(-600, 300), pt(-500, 380), neg_bounds, false),
        );
        assert_eq!(
            adjust_rect_ext(base, Grip::Move, pt(-800, 300), pt(-700, 350), neg_bounds, true),
            adjust_rect_ext(base, Grip::Move, pt(-800, 300), pt(-700, 350), neg_bounds, false),
        );
    }

    #[test]
    fn elements와_magnet_설정을_끄면_요소와_자석이_꺼진다() {
        let mut c = ctx();
        // capture.element = false → 커서 아래 창/요소가 있어도 창 수준에서 멈춘다
        let mut s_no_el = Selector::new(pt(300, 300), &c).with_elements(false);
        s_no_el.handle(Input::Move(pt(320, 320)), &mut c);
        assert_eq!(s_no_el.view().path, vec!["창"]);
        assert_eq!(s_no_el.rect(), Some(PhysRect::new(100, 100, 1200, 800)));

        // capture.magnet = false → 스냅 경계 근처에서도 흡착되지 않고 magnet=false 유지
        let mut s_no_mag = Selector::new(pt(50, 50), &c).with_magnet(false);
        assert!(!s_no_mag.view().magnet);
        s_no_mag.handle(Input::Down(pt(200, 200), Button::Left), &mut c);
        s_no_mag.handle(Input::Move(pt(1296, 500)), &mut c); // x=1300 경계에서 4px 이내지만 비흡착
        assert!(!s_no_mag.view().magnet);
        assert_eq!(s_no_mag.rect().unwrap().right(), 1296);
        // Alt 떼기 이벤트가 와도 설정이 꺼져 있으므로 magnet=false 유지
        s_no_mag.handle(Input::Alt(false), &mut c);
        assert!(!s_no_mag.view().magnet);
    }

    #[test]
    fn down에서_up_사이에_늦은_refresh는_강조를_바꾸지_않는다() {
        let mut c = ctx();
        let mut s = Selector::new(pt(300, 300), &c);
        s.handle(Input::Move(pt(210, 210)), &mut c);
        let before = s.rect();
        // Down 직후 UIA/V 지연 도착으로 다른 사슬이 만들어질 상황에서도 pressed 잠금 중이면 refresh 무효
        s.handle(Input::DownWithMods { point: pt(210, 210), button: Button::Left, alt: Some(false), shift: Some(true) }, &mut c);
        c.extra_shift = 50;
        assert_eq!(s.refresh(&mut c), Effect::None);
        assert_eq!(s.rect(), before);
        // Up으로 확정 시 원래 누른 대상이 그대로 확정됨
        let eff = s.handle(Input::UpWithMods { point: pt(210, 210), button: Button::Left, alt: Some(false), shift: Some(true) }, &mut c);
        assert_eq!(eff, Effect::Redraw);
        assert_eq!(s.rect(), before);
    }

    #[test]
    fn shift_클릭_다중_영역_합치기와_ctrl_z_되돌리기() {
        use crate::snapshot::SelfSemanticRole;
        struct SplitCtx;
        impl Context for SplitCtx {
            fn chain_at(&mut self, p: PhysPoint, _elements: bool) -> (Vec<Node>, Option<u64>) {
                let win = PhysRect::new(100, 100, 900, 600);
                let side = PhysRect::new(100, 100, 220, 600);
                let main = PhysRect::new(320, 100, 680, 600);
                let mut v = Vec::new();
                if side.contains(p) {
                    v.push(Node { rect: side, kind: NodeKind::SelfDom(SelfSemanticRole::SidebarPanel), score: 0.9, sources: src::W | src::D, hidden_container: false });
                } else if main.contains(p) {
                    v.push(Node { rect: main, kind: NodeKind::SelfDom(SelfSemanticRole::MainPanel), score: 0.9, sources: src::W | src::D, hidden_container: false });
                }
                v.push(Node { rect: win, kind: NodeKind::Window, score: 0.7, sources: src::W, hidden_container: false });
                v.push(Node { rect: PhysRect::new(0, 0, 1920, 1080), kind: NodeKind::Monitor, score: 0.0, sources: 0, hidden_container: false });
                (v, Some(1))
            }
            fn edges(&mut self, _around: PhysPoint) -> Edges { Edges::default() }
            fn monitor_at(&self, _p: PhysPoint) -> PhysRect { PhysRect::new(0, 0, 1920, 1080) }
            fn virtual_bounds(&self) -> PhysRect { PhysRect::new(0, 0, 1920, 1080) }
            fn scale_at(&self, _p: PhysPoint) -> f64 { 1.0 }
            fn history(&self) -> Vec<PhysRect> { Vec::new() }
            fn alt_down(&self) -> bool { false }
        }
        let mut c = SplitCtx;
        let mut s = Selector::new(pt(150, 200), &c);
        s.handle(Input::Move(pt(160, 220)), &mut c);
        assert_eq!(s.rect(), Some(PhysRect::new(100, 100, 220, 600)));

        // 왼쪽 패널 확정
        s.handle(Input::Down(pt(160, 220), Button::Left), &mut c);
        assert_eq!(s.handle(Input::Up(pt(160, 220), Button::Left), &mut c), Effect::Redraw);
        assert_eq!(s.rect(), Some(PhysRect::new(100, 100, 220, 600)));

        // Shift+Click 오른쪽 본문 패널 → 외접 합집합(100,100,900,600)
        s.handle(Input::DownWithMods { point: pt(600, 300), button: Button::Left, alt: Some(false), shift: Some(true) }, &mut c);
        let eff = s.handle(Input::UpWithMods { point: pt(600, 300), button: Button::Left, alt: Some(false), shift: Some(true) }, &mut c);
        assert_eq!(eff, Effect::Redraw);
        assert_eq!(s.rect(), Some(PhysRect::new(100, 100, 900, 600)));

        // Ctrl+Z → 직전 왼쪽 패널로 복원
        let ctrl_z = Key { key: "z".into(), code: "KeyZ".into(), ctrl: true, ..Default::default() };
        assert_eq!(s.handle(Input::Key(ctrl_z), &mut c), Effect::Redraw);
        assert_eq!(s.rect(), Some(PhysRect::new(100, 100, 220, 600)));

        // Shift+Drag(> DRAG_SLOP)는 합집합이 아니라 자유 드래그 유지
        s.handle(Input::DownWithMods { point: pt(400, 300), button: Button::Left, alt: Some(false), shift: Some(true) }, &mut c);
        s.handle(Input::MoveWithMods { point: pt(520, 420), alt: Some(false), shift: Some(true) }, &mut c);
        s.handle(Input::UpWithMods { point: pt(520, 420), button: Button::Left, alt: Some(false), shift: Some(true) }, &mut c);
        assert_eq!(s.rect(), Some(PhysRect::new(400, 300, 120, 120)));

        // 우클릭으로 Hover 복귀 시 undo 스택 비움
        s.handle(Input::Down(pt(450, 350), Button::Right), &mut c);
        assert!(!s.undo_rect());
    }

    #[test]
    fn 비활성_영역_클릭은_9분할_단조_확장하고_내부_핸들_클릭은_불변() {
        // 1. 순수 함수 expand_rect_to_point 9분할·경계·음수 좌표·빈 사각형 검증
        let bounds = PhysRect::new(-1920, 0, 3840, 1080);
        let base = PhysRect::new(400, 300, 400, 300); // [400..800) x [300..600)
        // 내부 클릭 -> 불변
        assert_eq!(expand_rect_to_point(base, pt(600, 450), bounds), base);
        // 좌측 바깥(안쪽 Y=450) -> 왼쪽만 250으로 확장, 세로 [300..600) 절대 축소 안 함
        assert_eq!(expand_rect_to_point(base, pt(250, 450), bounds), PhysRect::new(250, 300, 550, 300));
        // 우측 바깥(안쪽 Y=450) -> 오른쪽 950 포함(951), 세로 불변
        assert_eq!(expand_rect_to_point(base, pt(950, 450), bounds), PhysRect::new(400, 300, 551, 300));
        // 상측 바깥(안쪽 X=550) -> 위만 150으로 확장, 가로 [400..800) 불변
        assert_eq!(expand_rect_to_point(base, pt(550, 150), bounds), PhysRect::new(400, 150, 400, 450));
        // 하측 바깥(안쪽 X=550) -> 아래 750 포함(751), 가로 불변
        assert_eq!(expand_rect_to_point(base, pt(550, 750), bounds), PhysRect::new(400, 300, 400, 451));
        // 4개 대각선 바깥 동시 확장
        assert_eq!(expand_rect_to_point(base, pt(200, 100), bounds), PhysRect::new(200, 100, 600, 500));
        assert_eq!(expand_rect_to_point(base, pt(950, 100), bounds), PhysRect::new(400, 100, 551, 500));
        assert_eq!(expand_rect_to_point(base, pt(200, 750), bounds), PhysRect::new(200, 300, 600, 451));
        assert_eq!(expand_rect_to_point(base, pt(950, 750), bounds), PhysRect::new(400, 300, 551, 451));
        // 음수 좌표 보조 모니터 및 화면 끝 픽셀(1919, 1079) 1px 틈 없이 클램프
        assert_eq!(expand_rect_to_point(base, pt(-500, 450), bounds), PhysRect::new(-500, 300, 1300, 300));
        assert_eq!(expand_rect_to_point(base, pt(2500, 1500), bounds), PhysRect::new(400, 300, 1520, 780));
        assert_eq!(expand_rect_to_point(PhysRect::default(), pt(10, 10), bounds), PhysRect::default());

        // 2. Selector 통합: 내부 클릭(무변화) + 핸들 탭(무변화) + 바깥 연속 클릭 단조 확장 + 내부 이동 + Ctrl+Z 복원
        let mut c = ctx();
        let mut s = confirmed(&mut c); // (400, 300, 400, 300)
        assert!(s.is_idle_confirmed());
        // 확정 유휴 이동은 Effect::None + 커서 갱신
        assert_eq!(s.handle(Input::Move(pt(610, 460)), &mut c), Effect::None);
        assert_eq!(s.cursor(), pt(610, 460));

        // 영역 안 클릭 -> 아무 일도 안 일어남
        s.handle(Input::Down(pt(600, 450), Button::Left), &mut c);
        assert_eq!(s.handle(Input::Up(pt(600, 450), Button::Left), &mut c), Effect::None);
        assert_eq!(s.rect(), Some(R));

        // 변·귀 핸들 탭 -> 아무 일도 안 일어남
        s.handle(Input::Down(pt(803, 450), Button::Left), &mut c);
        assert_eq!(s.handle(Input::Up(pt(803, 450), Button::Left), &mut c), Effect::None);
        assert_eq!(s.rect(), Some(R));

        // 우측 바깥 클릭 -> 가로만 확장
        s.handle(Input::Down(pt(950, 450), Button::Left), &mut c);
        assert_eq!(s.handle(Input::Up(pt(950, 450), Button::Left), &mut c), Effect::Redraw);
        let r1 = PhysRect::new(400, 300, 551, 300);
        assert_eq!(s.rect(), Some(r1));

        // 이어서 상측 바깥 클릭 -> 세로만 위로 확장
        s.handle(Input::Down(pt(550, 150), Button::Left), &mut c);
        assert_eq!(s.handle(Input::Up(pt(550, 150), Button::Left), &mut c), Effect::Redraw);
        let r2 = PhysRect::new(400, 150, 551, 450);
        assert_eq!(s.rect(), Some(r2));

        // 이어서 좌하 대각 클릭 -> 왼쪽·아래 동시 확장
        s.handle(Input::Down(pt(200, 750), Button::Left), &mut c);
        assert_eq!(s.handle(Input::Up(pt(200, 750), Button::Left), &mut c), Effect::Redraw);
        let r3 = PhysRect::new(200, 150, 751, 601);
        assert_eq!(s.rect(), Some(r3));

        // 내부 드래그 이동도 undo 스택에 쌓이고 Ctrl+Z로 이동->좌하->상측->우측 순으로 정확히 되돌림
        assert_eq!(drag(&mut s, &mut c, pt(500, 450), pt(540, 470)), Effect::Redraw);
        assert_eq!(s.rect(), Some(PhysRect::new(240, 170, 751, 601)));
        let ctrl_z = Key { key: "z".into(), code: "KeyZ".into(), ctrl: true, ..Default::default() };
        assert_eq!(s.handle(Input::Key(ctrl_z.clone()), &mut c), Effect::Redraw);
        assert_eq!(s.rect(), Some(r3));
        assert_eq!(s.handle(Input::Key(ctrl_z.clone()), &mut c), Effect::Redraw);
        assert_eq!(s.rect(), Some(r2));
        assert_eq!(s.handle(Input::Key(ctrl_z.clone()), &mut c), Effect::Redraw);
        assert_eq!(s.rect(), Some(r1));
        assert_eq!(s.handle(Input::Key(ctrl_z), &mut c), Effect::Redraw);
        assert_eq!(s.rect(), Some(R));

        // 우클릭 시 우클릭 지점 기준으로 재탐색
        assert_eq!(s.handle(Input::Down(pt(1500, 50), Button::Right), &mut c), Effect::Redraw);
        assert_eq!(s.cursor(), pt(1500, 50));
        assert_eq!(s.view().phase, Phase::Hover);
    }

    #[test]
    fn 고dpi_슬롭은_논리4px을_반영해_미세_흔들림을_확장_클릭으로_처리한다() {
        struct HiDpiCtx;
        impl Context for HiDpiCtx {
            fn chain_at(&mut self, _p: PhysPoint, _elements: bool) -> (Vec<Node>, Option<u64>) {
                (vec![node(PhysRect::new(0, 0, 3840, 2160), NodeKind::Monitor)], None)
            }
            fn edges(&mut self, _around: PhysPoint) -> Edges { Edges::default() }
            fn monitor_at(&self, _p: PhysPoint) -> PhysRect { PhysRect::new(0, 0, 3840, 2160) }
            fn virtual_bounds(&self) -> PhysRect { PhysRect::new(0, 0, 3840, 2160) }
            fn scale_at(&self, _p: PhysPoint) -> f64 { 2.0 }
            fn history(&self) -> Vec<PhysRect> { Vec::new() }
        }
        assert_eq!(drag_slop_px(1.0), 4);
        assert_eq!(drag_slop_px(1.25), 5);
        assert_eq!(drag_slop_px(1.5), 6);
        assert_eq!(drag_slop_px(2.0), 8);

        let mut c = HiDpiCtx;
        let mut s = Selector::new(pt(100, 100), &c).with_confirmed(PhysRect::new(400, 300, 400, 300));
        // scale=2.0에서 6px 흔들림(3 CSS px)은 드래그가 아니라 스마트 클릭 확장으로 처리
        s.handle(Input::Down(pt(1000, 450), Button::Left), &mut c);
        s.handle(Input::Move(pt(1006, 450)), &mut c);
        assert_eq!(s.view().phase, Phase::Confirmed);
        assert_eq!(s.handle(Input::Up(pt(1006, 450), Button::Left), &mut c), Effect::Redraw);
        assert_eq!(s.rect(), Some(PhysRect::new(400, 300, 607, 300)));

        // scale=2.0에서 10px 이동(> 8px)은 새 드래그로 전환
        s.handle(Input::Down(pt(1200, 400), Button::Left), &mut c);
        s.handle(Input::Move(pt(1210, 410)), &mut c);
        assert_eq!(s.view().phase, Phase::Drag);
        s.handle(Input::Up(pt(1400, 600), Button::Left), &mut c);
        assert_eq!(s.rect(), Some(PhysRect::new(1200, 400, 200, 200)));
    }

    #[test]
    fn 가상_화면보다_큰_선택_영역을_방향키로_옮겨도_패닉하지_않는다() {
        let mut c = ctx();
        let big = PhysRect::new(0, 0, 4000, 2000);
        let mut s = Selector::new(pt(100, 100), &c).with_confirmed(big);
        for code in ["ArrowRight", "ArrowDown", "ArrowLeft", "ArrowUp"] {
            let eff = s.handle(
                Input::Key(Key {
                    key: code.into(),
                    code: code.into(),
                    ..Default::default()
                }),
                &mut c,
            );
            assert!(matches!(eff, Effect::Redraw));
            assert_eq!(s.rect(), Some(PhysRect::new(0, 0, 4000, 2000)));
        }
    }

    #[test]
    fn 빈_인식_사슬과_극단_휠_값에서도_패닉하지_않는다() {
        struct EmptyChainCtx;
        impl Context for EmptyChainCtx {
            fn chain_at(&mut self, _p: PhysPoint, _elements: bool) -> (Vec<Node>, Option<u64>) {
                (Vec::new(), None)
            }
            fn edges(&mut self, _around: PhysPoint) -> Edges { Edges::default() }
            fn monitor_at(&self, _p: PhysPoint) -> PhysRect { PhysRect::new(0, 0, 1920, 1080) }
            fn virtual_bounds(&self) -> PhysRect { PhysRect::new(0, 0, 1920, 1080) }
            fn scale_at(&self, _p: PhysPoint) -> f64 { 1.0 }
            fn history(&self) -> Vec<PhysRect> { Vec::new() }
        }
        let mut c = EmptyChainCtx;
        let mut s = Selector::new(pt(100, 100), &c);
        assert_eq!(s.handle(Input::Wheel(i32::MIN), &mut c), Effect::None);
        assert_eq!(s.handle(Input::Wheel(i32::MAX), &mut c), Effect::None);

        let mut fc = ctx();
        let mut s2 = Selector::new(pt(300, 300), &fc);
        let _ = s2.handle(Input::Wheel(i32::MIN), &mut fc);
        let _ = s2.handle(Input::Wheel(i32::MAX), &mut fc);
    }
}
