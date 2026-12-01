//! 실시간 확대(Alt+2, 02 §4 · R-ZOOM-1·2) 순수 계산 — 0.1배율 단위 연속 배율(1×~8×) · 목표 배율로 부드럽게 ·
//! 모니터 내부 실수 원점(`ViewportF`) · 고정/이동 상태(`PanState`) · 커서 고정점 ·
//! 따라가기(기본 = 마우스 위치 비례 지도, 그 밖 0.35 + 10% 죽은 영역 / 바로) · 판서 초기 변환(5.3 `Alt+1` 이어받기).
//!
//! 좌표는 모두 가상 화면 물리 px. 돋보기는 모니터 기준 실수 원점 `viewport.(ox, oy)`에서 `monitor / scale`을 비춘다.

use crate::geometry::{LogicalPoint, PhysPoint, PhysRect};
use crate::i18n::{trf, Lang};
use crate::mode::Mode;
use serde::{Deserialize, Serialize};

/// 배율 범위(R-ZOOM-2). 1×(확대 없음)까지 내려가도 끝내지 않는다 — 끝은 Esc·Alt+2(2026-11-27 사용자 요청).
pub const LIVE_ZOOM_MIN: f64 = 1.0;
pub const LIVE_ZOOM_MAX: f64 = 8.0;
/// 휠 한 칸 = 정확히 `0.1×` (1.0× ~ 8.0× 사이 0.1배율 격자). 트랙패드는 칸의 소수배(`0.1 × notches`).
pub const ZOOM_STEP: f64 = 0.1;
const MIN_TENTHS: i32 = 10;
const MAX_TENTHS: i32 = 80;
/// 들어갈 때 기본 배율(`zoom.startScale` 기본값 = `×1.2`).
pub const LIVE_ZOOM_START: f64 = 1.2;
/// 배율 바꾸기는 목표 배율로 부드럽게: 60 Hz 한 프레임에 남은 로그 거리의 이만큼(≈ 110 ms에 95%).
pub const SCALE_ALPHA: f64 = 0.36;
/// 남은 로그 거리가 이보다 작으면 목표에 붙인다(0.2%).
const SCALE_SNAP: f64 = 0.002;
/// 진입 확대 최소·추가 길이(초): 1.1×~3.0×에서 약 220~280 ms 동안 ease-out-cubic 곡선으로 부드럽게 확대한다.
pub const ENTER_MIN_DURATION_SEC: f64 = 0.22;
pub const ENTER_EXTRA_DURATION_SEC: f64 = 0.06;
/// 진입 첫 틱(HUD·섬 초기 페인트로 지연될 수 있음)과 이후 틱의 1프레임 최대 시간 진행량(초).
const ENTER_FIRST_TICK_MAX_DT: f64 = 0.018;
const ENTER_TICK_MAX_DT: f64 = 0.034;
/// 종료 시 1×로 돌아오는 감쇠 계수: 60 Hz 한 프레임에 남은 로그 거리의 이만큼(≈ 160~230 ms).
pub const EXIT_SCALE_ALPHA: f64 = 0.32;
/// 종료 시 1×에 충분히 가까워지면(0.6%) 1×로 스냅하고 종료 완료로 판정한다.
pub const EXIT_SCALE_SNAP: f64 = 0.006;
/// 종료 축소도 틱 지연 시 1프레임 순간 점프를 막기 위해 최대 시간 진행량을 제한한다.
const EXIT_TICK_MAX_DT: f64 = 0.034;
/// 60 Hz 한 프레임에 남은 거리의 몇 배를 따라가나(02 §4).
pub const FOLLOW_ALPHA: f64 = 0.35;
/// 죽은 영역 = 원본 폭·높이의 10%(중심 ±5%) — 작은 손떨림에 화면이 흔들리지 않게.
pub const DEAD_ZONE: f64 = 0.10;
/// 커서가 원본 가장자리에서 이만큼(원본 크기 비율) 안쪽에 남게 — 빨리 움직여도 확대 화면에서 커서를 잃지 않게.
pub const CURSOR_KEEP: f64 = 0.02;
/// 고정 해제(우클릭) 시 목표 자리로 부드럽게 붙는 시간과 시정수(초).
pub const REENGAGE_BLEND_SEC: f64 = 0.12;
pub const REENGAGE_TAU_SEC: f64 = 0.035;
/// 틱이 늦어도 한 번에 이 이상은 따라가지 않는다(멈췄다 깨어난 뒤 튀지 않게).
const MAX_DT: f64 = 0.25;
const EPS: f64 = 1e-9;

/// 전역 칸(Alt+2).
pub const ZOOM_SLOT: &str = "zoom";
/// 확대 화면 안 키(R-KEY-6) — 확대 중에만 잠시 전역으로 잡는다. **끝내기(Esc) 하나뿐**:
/// 배율은 휠로만 바꾸고, 방향키는 아래 앱(PPT 넘기기 등)으로 가야 한다(2026-11-26 사용자 결정 — z-in·z-out 칸 삭제).
pub const ZOOM_EXIT_SLOT: &str = "z-exit";
pub const ZOOM_KEYS: [&str; 1] = [ZOOM_EXIT_SLOT];

/// 판서 칸(Alt+1). 확대 중이면 끝내지 않고 그 순간 확대 화면·배율 그대로 정지 판서로 이어받는다(5.3, R-ZOOM-3).
pub const DRAW_SLOT: &str = "draw";

/// 확대 중 누르면 확대를 끝내고 그 키를 원래대로 처리하는 칸(다른 모드를 여는 키, 03 §3).
/// 핀·타이머·창 항상 위처럼 화면을 바꾸지 않는 키는 확대를 그대로 둔다. 판서(Alt+1)는 이어받기(`ToDraw`).
const ENDS_ZOOM: [&str; 14] = [
    "region", "window", "record", "board", "last", "active", "delay", "restore",
    // 캡처 더 보기(모든 모니터·창 선택·고정 영역·자유형·스크롤·직전 캡처 반복) — 확대 화면이 찍히거나 휠 탭이 남지 않게
    "desktop", "pickWindow", "fixed", "freehand", "scroll", "repeat",
];

/// [판서로](3e-handoff) 초기 확대 여백: 고른 범위가 화면의 88% 안에 꽉 차게(B §2.3).
pub const FIT_MARGIN: f64 = 0.88;
/// 판서 확대 범위(A §2.1 `view.s` 1~8, 판서 엔진 `clampView`와 같음).
pub const DRAW_MIN_ZOOM: f64 = 1.0;
pub const DRAW_MAX_ZOOM: f64 = 8.0;

/// `zoom.follow` 설정(05 §1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FollowMode {
    /// 기본(2026-11-27): 마우스 위치 비례 지도 — 커서가 모니터의 어디에 있든 **확대 화면에서도 같은 자리**에 보이고,
    /// 그 둘레가 확대된다(왼쪽 위를 가리키면 왼쪽 위, 가운데면 가운데). 가장자리까지 커서만 옮기면 닿고,
    /// 배율을 바꿔도 커서 아래 점이 제자리다. 커서와 확대 그림이 어긋나지 않아 클릭 자리가 곧 보이는 자리다.
    Pointer,
    /// 0.35 감쇠 + 10% 죽은 영역(커서를 가운데 근처로 끌어온다)
    Smooth,
    /// 중심 = 커서(죽은 영역 없음)
    Instant,
}

impl FollowMode {
    pub fn from_setting(v: &str) -> Self {
        match v {
            "smooth" => FollowMode::Smooth,
            "instant" => FollowMode::Instant,
            _ => FollowMode::Pointer,
        }
    }
}

/// `zoom.cursorStyle` 기본값과 허용 목록(2026-11-30).
pub const DEFAULT_ZOOM_CURSOR_STYLE: &str = "brackets";
pub const ZOOM_CURSOR_STYLES: [&str; 5] = ["brackets", "ring", "drop", "pill", "pulse"];

pub fn normalize_cursor_style(v: &str) -> &'static str {
    match v {
        "ring" => "ring",
        "drop" => "drop",
        "pill" => "pill",
        "pulse" => "pulse",
        _ => DEFAULT_ZOOM_CURSOR_STYLE,
    }
}

/// 위치 지도용 0..1 사각형(모니터 기준).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NormRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// 모니터 왼쪽 위 기준 실수 원본 원점과 배율(떨림 0 — 정수 반올림 전 연속 좌표).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ViewportF {
    /// 모니터 왼쪽 변에서의 거리(물리 px, `0.0 ..= mw - mw/scale`)
    pub ox: f64,
    /// 모니터 윗변에서의 거리(물리 px, `0.0 ..= mh - mh/scale`)
    pub oy: f64,
    pub scale: f64,
}

impl Default for ViewportF {
    fn default() -> Self {
        Self { ox: 0.0, oy: 0.0, scale: LIVE_ZOOM_START }
    }
}

/// 화면 따라가기/고정 상태.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PanState {
    #[default]
    Following,
    Locked,
}

/// 지금 확대 상태. 연속 좌표는 `viewport`, 정수 `source`는 호환 어댑터·렌더용 파생 사각형.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveZoomView {
    pub monitor_id: u32,
    pub monitor_bounds: PhysRect,
    /// 지금 비추는 배율(1.0 ~ 8.0) — 목표로 부드럽게 다가간다([`step_view`])
    pub scale: f64,
    /// 휠이 정한 목표 배율(섬 글자는 이것)
    #[serde(default = "start_scale")]
    pub target: f64,
    /// 돋보기가 비추는 원본 사각형(가상 화면 물리 px, 모니터 안에 가둠 — 정수 파생값)
    pub source: PhysRect,
    pub center_x: f64,
    pub center_y: f64,
    #[serde(default)]
    pub viewport: ViewportF,
    #[serde(default)]
    pub pan_state: PanState,
    #[serde(default)]
    pub reengage_remaining_sec: f64,
    /// 진입 확대 애니메이션 시작 배율(0.0이면 비활성, 일반 지수 감쇠 사용)
    #[serde(default)]
    pub enter_start_scale: f64,
    /// 진입 확대 애니메이션 누적 경과 시간(초)
    #[serde(default)]
    pub enter_elapsed_sec: f64,
    /// 진입 확대 애니메이션 총 길이(초, 0.0이면 비활성)
    #[serde(default)]
    pub enter_duration_sec: f64,
}

fn start_scale() -> f64 {
    LIVE_ZOOM_START
}

/// 시작 배율에서 목표 배율까지 진입 확대 모션 길이(초). 1.1×~3.0×에서 약 220~280 ms.
pub fn enter_duration_for(start: f64, target: f64) -> f64 {
    let s0 = clamp_scale(start);
    let s1 = clamp_scale(target);
    if (s1 - s0).abs() < EPS {
        return 0.0;
    }
    let log_dist = (s1 / s0).ln().abs();
    let norm = (log_dist / 3.0_f64.ln()).clamp(0.0, 1.0);
    ENTER_MIN_DURATION_SEC + ENTER_EXTRA_DURATION_SEC * norm
}

fn clamp_scale(s: f64) -> f64 {
    if s.is_finite() {
        s.clamp(LIVE_ZOOM_MIN, LIVE_ZOOM_MAX)
    } else {
        LIVE_ZOOM_START
    }
}

/// 실수 구간 가두기(구간이 뒤집히면 가운데).
fn clamp_f(v: f64, lo: f64, hi: f64) -> f64 {
    if lo > hi {
        (lo + hi) / 2.0
    } else {
        v.clamp(lo, hi)
    }
}

fn source_size_for(m: PhysRect, scale: f64) -> (f64, f64) {
    (m.w.max(1) as f64 / scale, m.h.max(1) as f64 / scale)
}

fn source_px_for(m: PhysRect, scale: f64) -> (i32, i32) {
    let (wf, hf) = source_size_for(m, scale);
    (((wf - 1e-6).ceil() as i32).clamp(1, m.w.max(1)), ((hf - 1e-6).ceil() as i32).clamp(1, m.h.max(1)))
}

fn clamp_origin(ox: f64, oy: f64, m: PhysRect, scale: f64) -> (f64, f64) {
    let (mw, mh) = (m.w.max(1) as f64, m.h.max(1) as f64);
    let (wf, hf) = source_size_for(m, scale);
    (ox.clamp(0.0, (mw - wf).max(0.0)), oy.clamp(0.0, (mh - hf).max(0.0)))
}

/// 화면 고정점 `q`(모니터 왼쪽 위 기준 물리 px) 아래 원본 점이 배율 `s0 → s1`에서도 제자리에 남도록 새 원점을 계산한다.
fn pivot_origin(vp: ViewportF, m: PhysRect, cursor: PhysPoint, next_scale: f64) -> (f64, f64) {
    let (mw, mh) = (m.w.max(1) as f64, m.h.max(1) as f64);
    let (qx, qy) = if m.contains(cursor) {
        (cursor.x as f64 + 0.5 - m.x as f64, cursor.y as f64 + 0.5 - m.y as f64)
    } else {
        (mw / 2.0, mh / 2.0)
    };
    let s0 = vp.scale.max(LIVE_ZOOM_MIN);
    let (ax, ay) = (vp.ox + qx / s0, vp.oy + qy / s0);
    clamp_origin(ax - qx / next_scale, ay - qy / next_scale, m, next_scale)
}

/// 따라가기 모드에 따른 목표 원점(모니터 내부 실수 px).
fn follow_target_origin(ox: f64, oy: f64, scale: f64, m: PhysRect, cursor: PhysPoint, mode: FollowMode, dt_sec: f64) -> (f64, f64) {
    if !m.contains(cursor) {
        return (ox, oy);
    }
    let (w, h) = source_size_for(m, scale);
    let (lx, ly) = (cursor.x as f64 - m.x as f64, cursor.y as f64 - m.y as f64);
    match mode {
        FollowMode::Pointer => {
            // 커서 화소 중심(+0.5)에 비례해 원본 원점을 놓는다 -> 확대 화면의 커서 = 실제 커서 자리.
            let k = 1.0 - 1.0 / scale;
            clamp_origin((lx + 0.5) * k, (ly + 0.5) * k, m, scale)
        }
        FollowMode::Instant => clamp_origin(lx - w / 2.0, ly - h / 2.0, m, scale),
        FollowMode::Smooth => {
            let mut cx = ox + w / 2.0;
            let mut cy = oy + h / 2.0;
            let ex = beyond(lx - cx, w * DEAD_ZONE / 2.0);
            let ey = beyond(ly - cy, h * DEAD_ZONE / 2.0);
            if ex != 0.0 || ey != 0.0 {
                let dt = if dt_sec.is_finite() { dt_sec.clamp(0.0, MAX_DT) } else { 0.0 };
                let a = 1.0 - (1.0 - FOLLOW_ALPHA).powf(dt * 60.0);
                cx += ex * a;
                cy += ey * a;
            }
            let (kx, ky) = (w / 2.0 - w * CURSOR_KEEP, h / 2.0 - h * CURSOR_KEEP);
            cx = clamp_f(cx, lx - kx, lx + kx);
            cy = clamp_f(cy, ly - ky, ly + ky);
            clamp_origin(cx - w / 2.0, cy - h / 2.0, m, scale)
        }
    }
}

impl LiveZoomView {
    /// 커서 자리를 중심으로 시작(모니터 밖으로 나가지 않게 가둔다).
    pub fn new(monitor_id: u32, monitor_bounds: PhysRect, scale: f64, cursor: PhysPoint) -> Self {
        let scale = clamp_scale(scale);
        let (wf, hf) = source_size_for(monitor_bounds, scale);
        let (ox, oy) = clamp_origin(
            cursor.x as f64 - monitor_bounds.x as f64 - wf / 2.0,
            cursor.y as f64 - monitor_bounds.y as f64 - hf / 2.0,
            monitor_bounds,
            scale,
        );
        let mut v = LiveZoomView {
            monitor_id,
            monitor_bounds,
            scale,
            target: scale,
            source: PhysRect::default(),
            center_x: 0.0,
            center_y: 0.0,
            viewport: ViewportF { ox, oy, scale },
            pan_state: PanState::Following,
            reengage_remaining_sec: 0.0,
            enter_start_scale: 0.0,
            enter_elapsed_sec: 0.0,
            enter_duration_sec: 0.0,
        };
        v.sync_from_viewport();
        v
    }

    /// 따라가기 방식에 맞춘 첫 화면: `Pointer`면 커서 자리 비례 지도, 그 밖은 커서 중심.
    pub fn start(monitor_id: u32, monitor_bounds: PhysRect, scale: f64, cursor: PhysPoint, mode: FollowMode) -> Self {
        let mut v = Self::new(monitor_id, monitor_bounds, scale, cursor);
        if mode == FollowMode::Pointer {
            let (ox, oy) = follow_target_origin(v.viewport.ox, v.viewport.oy, v.scale, monitor_bounds, cursor, mode, 0.0);
            v.viewport.ox = ox;
            v.viewport.oy = oy;
            v.sync_from_viewport();
        }
        v
    }

    /// 부드러운 진입용 첫 화면: `1.0×` 전체 화면에서 시작해 목표 배율(`target_scale`)로 ease-out-cubic 곡선으로 확대한다.
    pub fn enter(monitor_id: u32, monitor_bounds: PhysRect, target_scale: f64, cursor: PhysPoint, mode: FollowMode) -> Self {
        let mut v = Self::start(monitor_id, monitor_bounds, LIVE_ZOOM_MIN, cursor, mode);
        v.begin_enter(target_scale);
        v
    }

    /// 현재 배율에서 `target_scale`까지 시간 기반 ease-out-cubic 진입 확대 모션을 시작한다.
    pub fn begin_enter(&mut self, target_scale: f64) {
        let target = clamp_scale(target_scale);
        self.target = target;
        let duration = enter_duration_for(self.scale, target);
        if duration > 0.0 {
            self.enter_start_scale = self.scale;
            self.enter_elapsed_sec = 0.0;
            self.enter_duration_sec = duration;
        } else {
            self.cancel_enter();
        }
    }

    /// 진행 중인 진입 확대 곡선을 해제하고 일반 지수 감쇠 추적으로 전환한다.
    pub fn cancel_enter(&mut self) {
        self.enter_start_scale = 0.0;
        self.enter_elapsed_sec = 0.0;
        self.enter_duration_sec = 0.0;
    }

    /// 목표 배율에 닿았는지(부드러운 전환이 끝남).
    pub fn settled(&self) -> bool {
        (self.scale - self.target).abs() < EPS && self.enter_duration_sec <= 0.0
    }

    /// 원본 크기(실수) = 모니터 / 배율.
    pub fn source_size(&self) -> (f64, f64) {
        source_size_for(self.monitor_bounds, self.scale)
    }

    /// `viewport`로부터 `scale`·`center`·정수 `source`를 한 번에 동기화한다.
    fn sync_from_viewport(&mut self) {
        let m = self.monitor_bounds;
        let s = clamp_scale(self.viewport.scale);
        let (ox, oy) = clamp_origin(self.viewport.ox, self.viewport.oy, m, s);
        self.viewport = ViewportF { ox, oy, scale: s };
        self.scale = s;
        let (wf, hf) = source_size_for(m, s);
        self.center_x = m.x as f64 + ox + wf / 2.0;
        self.center_y = m.y as f64 + oy + hf / 2.0;
        let (w, h) = source_px_for(m, s);
        let x = ((m.x as f64 + ox).round() as i32).clamp(m.x, (m.right() - w).max(m.x));
        let y = ((m.y as f64 + oy).round() as i32).clamp(m.y, (m.bottom() - h).max(m.y));
        self.source = PhysRect::new(x, y, w, h);
    }
}

/// 휠 `notches`칸(`< 0` = 더 확대(위), `> 0` = 덜 확대(아래)) 뒤의 목표 배율.
/// 한 칸 = 정확히 `0.1×` (1.0× ~ 8.0×). `snap`(마우스 휠)이면 0.1 격자 위에 선다.
pub fn wheel_target(current: f64, notches: f64, snap: bool) -> f64 {
    let cur = clamp_scale(current);
    if !notches.is_finite() || notches == 0.0 {
        return cur;
    }
    if snap {
        let tenths = cur * 10.0;
        let n = notches.abs().round().max(1.0);
        let next = if notches < 0.0 { (tenths + 1e-6).floor() + n } else { (tenths - 1e-6).ceil() - n };
        let clamped = (next.round() as i32).clamp(MIN_TENTHS, MAX_TENTHS);
        clamped as f64 / 10.0
    } else {
        clamp_scale(cur - notches * ZOOM_STEP)
    }
}

/// 화면을 현재 자리에서 고정한다(진행 중인 배율 애니메이션도 즉시 멈춘다).
pub fn lock_view(view: &mut LiveZoomView) {
    view.pan_state = PanState::Locked;
    view.reengage_remaining_sec = 0.0;
    view.cancel_enter();
    view.target = view.scale;
}

/// 고정을 해제하고 커서 따라가기로 부드럽게 복귀한다(순간 점프 방지).
pub fn unlock_view(view: &mut LiveZoomView) {
    if view.pan_state == PanState::Locked {
        view.pan_state = PanState::Following;
        view.reengage_remaining_sec = REENGAGE_BLEND_SEC;
    }
}

/// 다음 프레임 배율 계산(로그 공간 지수 감쇠, 프레임 독립).
fn advance_scale(scale: f64, target: f64, dt_sec: f64) -> f64 {
    if (scale - target).abs() < EPS {
        return target;
    }
    let (now, goal) = (scale.ln(), target.ln());
    if (goal - now).abs() < SCALE_SNAP {
        return target;
    }
    let dt = if dt_sec.is_finite() { dt_sec.clamp(0.0, MAX_DT) } else { 0.0 };
    let a = 1.0 - (1.0 - SCALE_ALPHA).powf(dt * 60.0);
    let l = now + (goal - now) * a;
    if (goal - l).abs() < SCALE_SNAP { target } else { l.exp() }
}

/// 진입 확대 곡선(ease-out-cubic)이 켜져 있으면 시간 진행으로, 그 밖은 지수 감쇠로 다음 배율을 계산한다.
fn advance_view_scale(view: &mut LiveZoomView, dt_sec: f64) -> f64 {
    if view.enter_duration_sec > 0.0 {
        if (view.scale - view.target).abs() < EPS {
            view.cancel_enter();
            return view.target;
        }
        let max_dt = if view.enter_elapsed_sec <= 0.0 { ENTER_FIRST_TICK_MAX_DT } else { ENTER_TICK_MAX_DT };
        let step_dt = if dt_sec.is_finite() { dt_sec.clamp(0.0, max_dt) } else { 0.0 };
        let start = clamp_scale(if view.enter_start_scale > 0.0 { view.enter_start_scale } else { view.scale });
        view.enter_elapsed_sec += step_dt;
        let u = (view.enter_elapsed_sec / view.enter_duration_sec).clamp(0.0, 1.0);
        if u >= 1.0 {
            view.cancel_enter();
            return view.target;
        }
        let ease = 1.0 - (1.0 - u).powi(3);
        let l = start.ln() + (view.target.ln() - start.ln()) * ease;
        return l.exp().clamp(LIVE_ZOOM_MIN, LIVE_ZOOM_MAX);
    }
    advance_scale(view.scale, view.target, dt_sec)
}

/// 단일 패스 프레임 갱신: 배율 전환(커서 고정점 역변환) + (고정이 아니면) 따라가기 + 재연결 블렌드.
/// `viewport`나 `scale`이 조금이라도 바뀌었으면 `true`.
pub fn step_view(view: &mut LiveZoomView, cursor: PhysPoint, mode: FollowMode, dt_sec: f64) -> bool {
    view.target = clamp_scale(view.target);
    let prev = view.viewport;
    let dt = if dt_sec.is_finite() { dt_sec.clamp(0.0, MAX_DT) } else { 0.0 };

    let next_scale = advance_view_scale(view, dt_sec);
    let scale_changed = (next_scale - view.scale).abs() >= EPS;
    let (pox, poy) = if scale_changed {
        pivot_origin(view.viewport, view.monitor_bounds, cursor, next_scale)
    } else {
        (view.viewport.ox, view.viewport.oy)
    };

    let (nx, ny) = match view.pan_state {
        PanState::Locked => (pox, poy),
        PanState::Following => {
            let (tox, toy) = follow_target_origin(pox, poy, next_scale, view.monitor_bounds, cursor, mode, dt);
            if view.reengage_remaining_sec > 0.0 {
                let rem = (view.reengage_remaining_sec - dt).max(0.0);
                view.reengage_remaining_sec = rem;
                if rem <= 0.0 || ((tox - pox).abs() < 0.05 && (toy - poy).abs() < 0.05) {
                    view.reengage_remaining_sec = 0.0;
                    (tox, toy)
                } else {
                    let blend = 1.0 - (-dt / REENGAGE_TAU_SEC).exp();
                    (pox + (tox - pox) * blend, poy + (toy - poy) * blend)
                }
            } else {
                (tox, toy)
            }
        }
    };

    view.viewport = ViewportF { ox: nx, oy: ny, scale: next_scale };
    view.sync_from_viewport();
    scale_changed || (nx - prev.ox).abs() > EPS || (ny - prev.oy).abs() > EPS
}

/// 부드러운 종료 축소 1프레임: 현재 배율·원점에서 `1.0×` 전체 화면 `(0, 0)`으로 단조·방사형으로 수렴한다.
/// 종료가 완료(`1.0×` 스냅)되면 `true`, 아직 축소 중이면 `false`를 돌려준다.
pub fn step_exit_view(view: &mut LiveZoomView, dt_sec: f64) -> bool {
    view.cancel_enter();
    view.target = LIVE_ZOOM_MIN;
    view.reengage_remaining_sec = 0.0;
    let s0 = view.scale.max(LIVE_ZOOM_MIN);
    let now_ln = s0.ln();
    if s0 <= LIVE_ZOOM_MIN + EPS || now_ln < EXIT_SCALE_SNAP {
        view.viewport = ViewportF { ox: 0.0, oy: 0.0, scale: LIVE_ZOOM_MIN };
        view.sync_from_viewport();
        return true;
    }
    let dt = if dt_sec.is_finite() { dt_sec.clamp(0.0, EXIT_TICK_MAX_DT) } else { 0.0 };
    let a = 1.0 - (1.0 - EXIT_SCALE_ALPHA).powf(dt * 60.0);
    let next_ln = now_ln * (1.0 - a);
    if next_ln < EXIT_SCALE_SNAP {
        view.viewport = ViewportF { ox: 0.0, oy: 0.0, scale: LIVE_ZOOM_MIN };
        view.sync_from_viewport();
        return true;
    }
    let s1 = next_ln.exp().clamp(LIVE_ZOOM_MIN, LIVE_ZOOM_MAX);
    let u0 = 1.0 - 1.0 / s0;
    let u1 = 1.0 - 1.0 / s1;
    let ratio = if u0 > EPS { (u1 / u0).clamp(0.0, 1.0) } else { 0.0 };
    let (ox, oy) = clamp_origin(view.viewport.ox * ratio, view.viewport.oy * ratio, view.monitor_bounds, s1);
    view.viewport = ViewportF { ox, oy, scale: s1 };
    view.sync_from_viewport();
    false
}

/// 프레임 하나 배율 전환(하위 호환 헬퍼).
pub fn step_scale(view: &mut LiveZoomView, cursor: PhysPoint, dt_sec: f64) -> bool {
    view.target = clamp_scale(view.target);
    if view.settled() {
        return false;
    }
    let next = advance_scale(view.scale, view.target, dt_sec);
    zoom_to(view, cursor, next);
    true
}

/// 죽은 영역을 넘은 양(안이면 0): `d − clamp(d, −half, half)`.
fn beyond(d: f64, half: f64) -> f64 {
    d - d.clamp(-half, half)
}

/// 프레임 하나 따라가기(하위 호환 헬퍼 — 고정 상태이거나 커서가 모니터 밖이면 그대로).
pub fn step_follow(view: &mut LiveZoomView, cursor: PhysPoint, mode: FollowMode, dt_sec: f64) {
    if view.pan_state == PanState::Locked {
        return;
    }
    let (ox, oy) = follow_target_origin(view.viewport.ox, view.viewport.oy, view.scale, view.monitor_bounds, cursor, mode, dt_sec);
    view.viewport.ox = ox;
    view.viewport.oy = oy;
    view.sync_from_viewport();
}

/// 배율을 바꾸되 커서 아래 점이 화면에서 제자리에 있게(화면 공간 역변환 고정점).
/// 커서가 모니터 밖이면 모니터 중심을 고정한다.
pub fn zoom_to(view: &mut LiveZoomView, cursor: PhysPoint, scale: f64) {
    let next = clamp_scale(scale);
    if (next - view.scale).abs() < EPS {
        return;
    }
    let (ox, oy) = pivot_origin(view.viewport, view.monitor_bounds, cursor, next);
    view.viewport = ViewportF { ox, oy, scale: next };
    view.sync_from_viewport();
}

/// 원본 점이 확대 화면에서 놓이는 자리(가상 화면 물리 px, 실수 — 연속 `viewport` 기준).
pub fn screen_of(view: &LiveZoomView, p: PhysPoint) -> (f64, f64) {
    let m = view.monitor_bounds;
    let vp = view.viewport;
    (
        m.x as f64 + (p.x as f64 - (m.x as f64 + vp.ox)) * vp.scale,
        m.y as f64 + (p.y as f64 - (m.y as f64 + vp.oy)) * vp.scale,
    )
}

/// 확대 화면 위 커서(그 모니터 HUD 창 안 CSS px) — 44 px 주황 후광 자리. 커서가 원본 밖이면 `None`.
pub fn cursor_css(view: &LiveZoomView, cursor: PhysPoint, monitor_scale: f64) -> Option<LogicalPoint> {
    let m = view.monitor_bounds;
    let vp = view.viewport;
    let (wf, hf) = source_size_for(m, vp.scale);
    let lx = cursor.x as f64 - (m.x as f64 + vp.ox);
    let ly = cursor.y as f64 - (m.y as f64 + vp.oy);
    if lx < -EPS || ly < -EPS || lx >= wf + EPS || ly >= hf + EPS {
        return None;
    }
    let ms = if monitor_scale > 0.0 { monitor_scale } else { 1.0 };
    Some(LogicalPoint {
        x: (lx + 0.5) * vp.scale / ms,
        y: (ly + 0.5) * vp.scale / ms,
    })
}

/// 위치 지도(MiniMap) 사각형 = 연속 원본 / 모니터.
pub fn viewport(view: &LiveZoomView) -> NormRect {
    let m = view.monitor_bounds;
    let vp = view.viewport;
    let (mw, mh) = (m.w.max(1) as f64, m.h.max(1) as f64);
    let (wf, hf) = source_size_for(m, vp.scale);
    NormRect { x: vp.ox / mw, y: vp.oy / mh, w: (wf / mw).min(1.0), h: (hf / mh).min(1.0) }
}

/// 5.3 `Alt+1` 이어받기: 판서 초기 변환 `(s, tx, ty)`(A 시안 `DrawViewTransform`).
/// 연속 `viewport`를 사용해 서브픽셀 위치 오차 없이 판서로 넘긴다.
pub fn to_draw_transform(view: &LiveZoomView, monitor_scale: f64) -> (f64, f64, f64) {
    let ms = if monitor_scale > 0.0 { monitor_scale } else { 1.0 };
    let vp = view.viewport;
    let s = vp.scale;
    (s, -(vp.ox / ms) * s, -(vp.oy / ms) * s)
}

/// 판서 변환 `(s, tx, ty)`(문서 논리 px 기준)를 실시간 확대 연속 뷰포트 `ViewportF`(모니터 내부 물리 px)로 역변환한다.
pub fn from_draw_transform(monitor_bounds: PhysRect, monitor_scale: f64, s: f64, tx: f64, ty: f64) -> ViewportF {
    let ms = if monitor_scale.is_finite() && monitor_scale > 0.0 { monitor_scale } else { 1.0 };
    let scale = clamp_scale(s);
    let raw_ox = if tx.is_finite() { (-tx / scale) * ms } else { 0.0 };
    let raw_oy = if ty.is_finite() { (-ty / scale) * ms } else { 0.0 };
    let (ox, oy) = clamp_origin(raw_ox, raw_oy, monitor_bounds, scale);
    ViewportF {
        ox: if ox == 0.0 { 0.0 } else { ox },
        oy: if oy == 0.0 { 0.0 } else { oy },
        scale,
    }
}

/// `ZoomDraw` 종료 시 전달된 최종 판서 뷰를 `LiveZoomView`에 반영하고
/// `Following` + 120 ms 재연결 블렌드로 복귀 준비한다(고정 중·판서 중 변경된 배율·팬 위치 그대로 승계).
pub fn apply_draw_transform_and_resume(view: &mut LiveZoomView, monitor_scale: f64, s: f64, tx: f64, ty: f64) {
    let vp = from_draw_transform(view.monitor_bounds, monitor_scale, s, tx, ty);
    view.cancel_enter();
    view.viewport = vp;
    view.target = vp.scale;
    view.sync_from_viewport();
    view.pan_state = PanState::Following;
    view.reengage_remaining_sec = REENGAGE_BLEND_SEC;
}

/// 판서 엔진 `clampAxis`와 같은 가두기: 내용이 화면보다 크면 `[화면 − 내용, 0]`, 작으면 `[0, 남는 폭]`.
fn clamp_axis(t: f64, view_len: f64, content_len: f64) -> f64 {
    let free = view_len - content_len;
    if free <= 0.0 {
        t.clamp(free, 0.0)
    } else {
        t.clamp(0.0, free)
    }
}

/// 3e-handoff `[판서로]`: 방금 고른 범위(가상 화면 물리 px)가 그 모니터 판서 화면에 꽉 차게 하는 초기 변환 `(s, tx, ty)`.
/// 판서 문서·화면 = 그 모니터 논리 px(`화면 CSS = 문서 × s + t`). 범위는 모니터 안으로 자른다(여러 모니터에 걸치면
/// 이 모니터 몫만). 배율 = 화면 88%에 맞춤을 0.01 단위로 내림(범위가 여백 밖으로 나가지 않게) → 1~8로 가둠.
/// 범위 가운데를 화면 가운데에 놓은 뒤 문서 밖이 보이지 않게 가둔다. 범위가 모니터와 안 겹치면 1×.
pub fn fit_rect_view(monitor_bounds: PhysRect, monitor_scale: f64, rect: PhysRect) -> (f64, f64, f64) {
    let ms = if monitor_scale.is_finite() && monitor_scale > 0.0 { monitor_scale } else { 1.0 };
    let m = monitor_bounds;
    let Some(r) = rect.intersect(&m).filter(|r| r.w > 0 && r.h > 0) else { return (DRAW_MIN_ZOOM, 0.0, 0.0) };
    let (doc_w, doc_h) = (m.w.max(1) as f64 / ms, m.h.max(1) as f64 / ms);
    let (sel_w, sel_h) = (r.w as f64 / ms, r.h as f64 / ms);
    let fit = (FIT_MARGIN * doc_w / sel_w).min(FIT_MARGIN * doc_h / sel_h);
    let s = ((fit * 100.0 + EPS).floor() / 100.0).clamp(DRAW_MIN_ZOOM, DRAW_MAX_ZOOM);
    let (cx, cy) = ((r.x - m.x) as f64 / ms + sel_w / 2.0, (r.y - m.y) as f64 / ms + sel_h / 2.0);
    let tx = clamp_axis(doc_w / 2.0 - cx * s, doc_w, doc_w * s);
    let ty = clamp_axis(doc_h / 2.0 - cy * s, doc_h, doc_h * s);
    (s, tx, ty)
}

/// 실시간 확대 섬·HUD 글자: 소수 한 자리(`×2.0`, `×2.2`) — 9% 격자는 한 자리로도 칸마다 다르게 읽힌다.
pub fn format_live_scale(s: f64) -> String {
    format!("×{:.1}", (s * 10.0).round() / 10.0)
}

/// 섬·배지 글자: `×2.0`, `×1.25`.
pub fn format_scale(s: f64) -> String {
    let hundredths = (s * 100.0).round() as i64;
    if hundredths % 10 == 0 {
        format!("×{:.1}", hundredths as f64 / 100.0)
    } else {
        format!("×{:.2}", hundredths as f64 / 100.0)
    }
}

/// 위치 지도 이름("모니터 1" / "Display 1") — 배치 순서. 창 제목·장치 이름은 쓰지 않는다.
pub fn monitor_label_for(index: usize, lang: Lang) -> String {
    trf(lang, "zoom.monitor", &[("n", &(index + 1))])
}

pub fn monitor_label(index: usize) -> String {
    monitor_label_for(index, Lang::Ko)
}

/// 단축키 칸 + 지금 모드 → 확대가 맡을 일. `None` = 확대와 무관(원래 처리로).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoomCommand {
    /// 쉬다가 Alt+2
    Start,
    /// 캡처 고르기 중 Alt+2 = 캡처를 끝내고 확대
    SwitchFromCapture,
    /// 확대 중 Alt+2 · `z-exit`
    End,
    /// 확대 중 다른 모드 키 — 확대를 끝내고 그 키를 원래대로 처리
    EndThenPass,
    /// 확대 중 Alt+1 — 그 순간 확대 화면·배율 그대로 정지 판서로 이어받기(5.3, R-ZOOM-3)
    ToDraw,
}

/// 모드를 빠짐없이 나열하지 않는다(다른 흐름이 모드를 더해도 이 판정은 그대로 — 모르는 모드에서는 `None`).
pub fn on_hotkey(mode: &Mode, slot: &str) -> Option<ZoomCommand> {
    let zooming = matches!(mode, Mode::LiveZoom { .. });
    if slot == ZOOM_SLOT {
        return if zooming {
            Some(ZoomCommand::End)
        } else if matches!(mode, Mode::Idle | Mode::Recording { .. }) {
            // 녹화 위에서도 확대(녹화는 계속)
            Some(ZoomCommand::Start)
        } else if matches!(mode, Mode::Capture { .. }) {
            Some(ZoomCommand::SwitchFromCapture)
        } else {
            None
        };
    }
    if !zooming {
        return None;
    }
    match slot {
        ZOOM_EXIT_SLOT => Some(ZoomCommand::End),
        DRAW_SLOT => Some(ZoomCommand::ToDraw),
        s if ENDS_ZOOM.contains(&s) => Some(ZoomCommand::EndThenPass),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::CaptureKind;

    const FHD: PhysRect = PhysRect::new(0, 0, 1920, 1080);

    fn p(x: i32, y: i32) -> PhysPoint {
        PhysPoint { x, y }
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn 휠_한_칸은_0점1배율_격자_위에_서며_1배와_8배에서_멈춘다() {
        let up = |s: f64| wheel_target(s, -1.0, true);
        let down = |s: f64| wheel_target(s, 1.0, true);
        assert_eq!(up(1.2), 1.3);
        assert_eq!(down(1.2), 1.1);
        // 1.0 ↔ 8.0 70칸 왕복: 부동소수 오차 누적 없이 정확히 0.1× 격자
        let mut s = 1.0;
        for step in 1..=70 {
            s = up(s);
            assert!((s - (10 + step) as f64 / 10.0).abs() < 1e-12, "up step {step}: {s}");
        }
        assert_eq!(s, 8.0);
        for step in (0..70).rev() {
            s = down(s);
            assert!((s - (10 + step) as f64 / 10.0).abs() < 1e-12, "down step {step}: {s}");
        }
        assert_eq!(s, 1.0, "1×까지 내려간다");
        assert_eq!(down(1.0), 1.0, "1×에서 멈춘다");
        assert_eq!(up(8.0), 8.0, "8×에서 멈춘다");
        assert_eq!(wheel_target(1.2, -100.0, true), 8.0);
        // 격자 밖(트랙패드 뒤)이면 가는 방향의 첫 0.1 격자로
        assert_eq!(up(1.24), 1.3);
        assert_eq!(down(1.24), 1.2);
        // 트랙패드: 소수 칸, 격자 없이 연속
        assert!(close(wheel_target(1.2, -0.5, false), 1.25));
        assert_eq!(wheel_target(1.2, 0.0, true), 1.2);
        assert_eq!(wheel_target(1.2, f64::NAN, false), LIVE_ZOOM_START);
        // 섬 글자는 0.1 칸마다 다르게 읽힌다
        let labels: Vec<String> = (10..=80).map(|t| format_live_scale(t as f64 / 10.0)).collect();
        assert_eq!(&labels[..5], ["×1.0", "×1.1", "×1.2", "×1.3", "×1.4"]);
        assert!(labels.windows(2).all(|w| w[0] != w[1]));
        assert_eq!(labels[70], "×8.0");
    }

    #[test]
    fn 배율_전환은_목표로_부드럽게_가며_커서_아래_점이_제자리() {
        let mut v = LiveZoomView::new(0, FHD, 2.0, p(960, 540));
        let c = p(1100, 600);
        let q = (c.x as f64 + 0.5, c.y as f64 + 0.5);
        let world_at = |view: &LiveZoomView| (view.viewport.ox + q.0 / view.viewport.scale, view.viewport.oy + q.1 / view.viewport.scale);
        let before = world_at(&v);
        v.target = 4.0;
        // 한 프레임에 남은 로그 거리의 0.3
        assert!(step_scale(&mut v, c, 1.0 / 60.0));
        let want = (2f64.ln() + (4f64.ln() - 2f64.ln()) * SCALE_ALPHA).exp();
        assert!(close(v.scale, want), "{} vs {want}", v.scale);
        let mut frames = 1;
        while step_scale(&mut v, c, 1.0 / 60.0) {
            frames += 1;
            let after = world_at(&v);
            assert!((after.0 - before.0).abs() <= 1e-5 && (after.1 - before.1).abs() <= 1e-5, "{before:?} → {after:?}");
            assert!(frames < 60, "1초 안에 닿는다");
        }
        assert_eq!(v.scale, 4.0, "끝에서 목표에 붙는다");
        assert!((8..=20).contains(&frames), "{frames} 프레임(≈ 140~330 ms)");
        assert!(v.settled() && !step_scale(&mut v, c, 1.0 / 60.0));
        // 프레임 독립: 30 Hz 한 번 ≈ 60 Hz 두 번
        let (mut a, mut b) = (LiveZoomView::new(0, FHD, 2.0, c), LiveZoomView::new(0, FHD, 2.0, c));
        a.target = 1.0;
        b.target = 1.0;
        step_scale(&mut a, c, 1.0 / 30.0);
        step_scale(&mut b, c, 1.0 / 60.0);
        step_scale(&mut b, c, 1.0 / 60.0);
        assert!((a.scale - b.scale).abs() < 1e-9, "{} vs {}", a.scale, b.scale);
        // 1×: 원본 = 모니터 전체
        for _ in 0..60 {
            step_scale(&mut a, c, 1.0 / 60.0);
        }
        assert_eq!((a.scale, a.source), (1.0, FHD));
    }

    #[test]
    fn 마우스_위치대로는_연속_좌표로_커서와_모서리가_정확히_맞는다() {
        let pos = |v: &LiveZoomView, c: PhysPoint| {
            let (x, y) = screen_of(v, c);
            ((x + v.scale / 2.0 - (c.x as f64 + 0.5)).abs(), (y + v.scale / 2.0 - (c.y as f64 + 0.5)).abs())
        };
        for scale in [1.0, 1.2, 1.5, 2.0, 3.0, 4.0, 8.0] {
            let mut v = LiveZoomView::start(0, FHD, scale, p(300, 200), FollowMode::Pointer);
            for c in [p(0, 0), p(1919, 1079), p(960, 540), p(1500, 100), p(7, 1000)] {
                step_view(&mut v, c, FollowMode::Pointer, 1.0 / 60.0);
                let (dx, dy) = pos(&v, c);
                assert!(dx <= 1e-6 && dy <= 1e-6, "{scale} {c:?}: ({dx}, {dy}) {:?}", v.viewport);
                assert!(FHD.intersect(&v.source) == Some(v.source), "{:?}", v.source);
            }
        }
        // 모서리를 가리키면 그 모서리가 확대된다
        let mut v = LiveZoomView::start(0, FHD, 4.0, p(0, 0), FollowMode::Pointer);
        assert_eq!(v.source, PhysRect::new(0, 0, 480, 270));
        step_view(&mut v, p(1919, 1079), FollowMode::Pointer, 1.0 / 60.0);
        assert_eq!(v.source, PhysRect::new(1440, 810, 480, 270));
        // 배율 전환 중 톱니 반전(monotonic origin) 없음: 1.2 → 3.5 연속 확대 시 ox가 역전되지 않는다
        let c = p(1300, 300);
        let mut v = LiveZoomView::start(0, FHD, 1.2, c, FollowMode::Pointer);
        v.target = 3.5;
        let mut prev_ox = v.viewport.ox;
        while step_view(&mut v, c, FollowMode::Pointer, 1.0 / 60.0) {
            assert!(v.viewport.ox + 1e-9 >= prev_ox, "역전 없음: {prev_ox} -> {}", v.viewport.ox);
            prev_ox = v.viewport.ox;
            let (dx, dy) = pos(&v, c);
            assert!(dx <= 1e-6 && dy <= 1e-6, "{}: ({dx}, {dy})", v.scale);
        }
        // 오른쪽 음수 좌표·다른 배율 모니터도 같은 식
        let left = PhysRect::new(-2880, -200, 2880, 1800);
        let mut v = LiveZoomView::start(3, left, 3.0, p(-1, 1599), FollowMode::Pointer);
        assert!(left.intersect(&v.source) == Some(v.source) && v.source.right() == left.right() && v.source.bottom() == left.bottom(), "{:?}", v.source);
        // 커서가 다른 모니터로 가면 그대로 둔다
        let before = v;
        step_view(&mut v, p(100, 100), FollowMode::Pointer, 1.0 / 60.0);
        assert_eq!(v, before);
    }

    #[test]
    fn 고정_모드에서는_커서_이동에_화면이_흔들리지_않고_휠_고정점과_부드러운_해제가_동작한다() {
        let c = p(800, 450);
        let mut v = LiveZoomView::start(0, FHD, 2.5, c, FollowMode::Pointer);
        v.target = 3.0;
        lock_view(&mut v);
        assert_eq!(v.pan_state, PanState::Locked);
        // 고정 순간 진행 중이던 배율 전환도 바로 멈춘다
        assert!(v.settled());
        let frozen = v.viewport;

        // 커서를 크게 움직여도 viewport 변화 0.0
        for pt in [p(100, 100), p(1800, 950), p(960, 540)] {
            assert!(!step_view(&mut v, pt, FollowMode::Pointer, 1.0 / 60.0));
            assert_eq!(v.viewport, frozen);
        }

        // 고정 상태에서 휠 확대/축소 시 커서 아래 화면 점의 원본 좌표가 유지된다
        let pivot = p(1200, 600);
        let q = (pivot.x as f64 + 0.5, pivot.y as f64 + 0.5);
        let world_before = (v.viewport.ox + q.0 / v.viewport.scale, v.viewport.oy + q.1 / v.viewport.scale);
        v.target = 4.0;
        while step_view(&mut v, pivot, FollowMode::Pointer, 1.0 / 60.0) {}
        assert_eq!(v.scale, 4.0);
        let world_after = (v.viewport.ox + q.0 / v.viewport.scale, v.viewport.oy + q.1 / v.viewport.scale);
        assert!((world_before.0 - world_after.0).abs() < 1e-6 && (world_before.1 - world_after.1).abs() < 1e-6);

        // 우클릭으로 고정 해제 → 1프레임에 목표까지 순간이동하지 않고 ~120ms에 걸쳐 따라간다
        let far = p(100, 100);
        let target_far = LiveZoomView::start(0, FHD, 4.0, far, FollowMode::Pointer).viewport;
        unlock_view(&mut v);
        assert_eq!(v.pan_state, PanState::Following);
        step_view(&mut v, far, FollowMode::Pointer, 1.0 / 60.0);
        let dist_before = (v.viewport.ox - target_far.ox).abs();
        let dist_start = (frozen.ox - target_far.ox).abs();
        assert!(dist_before < dist_start && dist_before > 10.0, "첫 프레임부터 순간이동하면 안 됨");
        for _ in 0..10 {
            step_view(&mut v, far, FollowMode::Pointer, 1.0 / 60.0);
        }
        assert!((v.viewport.ox - target_far.ox).abs() < 1e-6 && (v.viewport.oy - target_far.oy).abs() < 1e-6);
    }

    #[test]
    fn 시작은_커서_중심이고_원본은_모니터_안() {
        let v = LiveZoomView::new(0, FHD, 2.0, p(960, 540));
        assert_eq!(v.source, PhysRect::new(480, 270, 960, 540));
        // 왼쪽 위 구석 커서 → 원본은 모니터 왼쪽 위에 붙는다
        let v = LiveZoomView::new(0, FHD, 2.0, p(5, 5));
        assert_eq!(v.source, PhysRect::new(0, 0, 960, 540));
        assert_eq!((v.center_x, v.center_y), (480.0, 270.0));
        // 이상한 배율은 1~8 범위로
        assert_eq!(LiveZoomView::new(0, FHD, 50.0, p(0, 0)).scale, 8.0);
        assert_eq!(LiveZoomView::new(0, FHD, 0.5, p(0, 0)).scale, 1.0);
        assert_eq!(LiveZoomView::new(0, FHD, f64::NAN, p(0, 0)).scale, LIVE_ZOOM_START);
        // 나누어떨어지지 않는 모니터(1366×768): 1.0~8.0 모든 0.1 단계에서 원본 × 배율 ≥ 모니터
        let odd = PhysRect::new(0, 0, 1366, 768);
        for t in 10..=80 {
            let s = t as f64 / 10.0;
            let v = LiveZoomView::new(0, odd, s, p(683, 384));
            assert!(v.source.w as f64 * s >= 1366.0 - 1e-6 && v.source.h as f64 * s >= 768.0 - 1e-6, "{s}: {:?}", v.source);
            assert!(v.source.right() <= 1366 && v.source.bottom() <= 768);
        }
    }

    #[test]
    fn 커서_죽은영역_10퍼센트_미이동_및_부드러운_추적() {
        let mut v = LiveZoomView::new(0, FHD, 2.0, p(960, 540));
        let before = v;
        // 원본 960×540 → 죽은 영역 ±48 × ±27
        step_follow(&mut v, p(960 + 47, 540 - 26), FollowMode::Smooth, 1.0 / 60.0);
        assert_eq!(v, before, "죽은 영역 안 손떨림에는 움직이지 않는다");
        // 바깥 → 한 프레임에 죽은 영역을 넘은 만큼(200 − 48)의 0.35, 넘지 않은 축은 그대로
        step_follow(&mut v, p(960 + 200, 540 + 10), FollowMode::Smooth, 1.0 / 60.0);
        assert!((v.center_x - (960.0 + 152.0 * 0.35)).abs() < 1e-9, "{}", v.center_x);
        assert_eq!(v.center_y, 540.0);
        // 프레임 독립: 30 Hz 한 번 = 60 Hz 두 번
        let mut a = before;
        let mut b = before;
        step_follow(&mut a, p(1400, 540), FollowMode::Smooth, 1.0 / 30.0);
        step_follow(&mut b, p(1400, 540), FollowMode::Smooth, 1.0 / 60.0);
        step_follow(&mut b, p(1400, 540), FollowMode::Smooth, 1.0 / 60.0);
        assert!((a.center_x - b.center_x).abs() < 1e-6, "{} vs {}", a.center_x, b.center_x);
        // 오래 따라가면 커서가 죽은 영역 가장자리(중심 + 48)에 오도록 수렴한다
        let mut c = before;
        for _ in 0..120 {
            step_follow(&mut c, p(1300, 540), FollowMode::Smooth, 1.0 / 60.0);
        }
        assert!((c.center_x - (1300.0 - 48.0)).abs() < 1e-6, "{}", c.center_x);
    }

    #[test]
    fn 죽은영역_경계에서_멈췄다_튀지_않는다() {
        // 경계에 붙은 뒤 커서가 2 px 더 나가면 중심도 그만큼의 0.35만 — 한꺼번에 뛰지 않는다
        let mut v = LiveZoomView::new(0, FHD, 2.0, p(960, 540));
        for _ in 0..200 {
            step_follow(&mut v, p(1300, 540), FollowMode::Smooth, 1.0 / 60.0);
        }
        let mut prev = v.center_x;
        for x in [1302, 1304, 1306, 1305, 1307] {
            step_follow(&mut v, p(x, 540), FollowMode::Smooth, 1.0 / 60.0);
            let moved = v.center_x - prev;
            let want = 0.35 * (x as f64 - prev - 48.0).max(0.0);
            assert!((moved - want).abs() < 1e-9 && moved < 2.0, "{x}: {moved} vs {want}");
            prev = v.center_x;
        }
        // 안쪽으로 돌아오면(죽은 영역 안) 멈춘다
        let still = v;
        step_follow(&mut v, p(1290, 540), FollowMode::Smooth, 1.0 / 60.0);
        assert_eq!(v, still);
    }

    #[test]
    fn 바로_따라가기는_죽은영역_없이_중심이_커서() {
        let mut v = LiveZoomView::new(0, FHD, 2.0, p(960, 540));
        step_follow(&mut v, p(970, 545), FollowMode::Instant, 1.0 / 60.0);
        assert_eq!((v.center_x, v.center_y), (970.0, 545.0));
        assert_eq!(FollowMode::from_setting("instant"), FollowMode::Instant);
        assert_eq!(FollowMode::from_setting("smooth"), FollowMode::Smooth);
        assert_eq!(FollowMode::from_setting("pointer"), FollowMode::Pointer);
        assert_eq!(FollowMode::from_setting("??"), FollowMode::Pointer, "모르는 값은 기본(마우스 위치대로)");
    }

    #[test]
    fn 빠른_커서도_원본_안에_남는다() {
        let mut v = LiveZoomView::new(0, FHD, 4.0, p(960, 540));
        // 원본 480×270. 한 프레임에 커서가 600 px 뛰어도 원본 안
        step_follow(&mut v, p(1560, 540), FollowMode::Smooth, 1.0 / 60.0);
        assert!(v.source.contains(p(1560, 540)), "{:?}", v.source);
        let keep = (480.0 * CURSOR_KEEP) as i32;
        assert!(v.source.right() - 1560 >= keep, "가장자리에서 {keep} px 안쪽");
    }

    #[test]
    fn 원본사각형_모니터_경계_가두기_및_음수좌표() {
        // 왼쪽 음수 모니터(150%가 아니어도 좌표만 음수)
        let left = PhysRect::new(-1920, -200, 1920, 1080);
        let mut v = LiveZoomView::new(7, left, 3.0, p(-1915, -195));
        assert_eq!(v.source.x, -1920);
        assert_eq!(v.source.y, -200);
        for target in [p(-1, 879), p(-1920, -200), p(-960, 340), p(-1, -200)] {
            for _ in 0..90 {
                step_follow(&mut v, target, FollowMode::Smooth, 1.0 / 60.0);
                assert!(v.source.x >= left.x && v.source.right() <= left.right(), "{:?}", v.source);
                assert!(v.source.y >= left.y && v.source.bottom() <= left.bottom(), "{:?}", v.source);
            }
        }
        // 커서가 다른 모니터로 가면 그대로 둔다
        let before = v;
        step_follow(&mut v, p(100, 100), FollowMode::Smooth, 1.0 / 60.0);
        assert_eq!(v, before);
    }

    #[test]
    fn 휠_확대는_커서_아래_점이_제자리() {
        let mut v = LiveZoomView::new(0, FHD, 2.0, p(960, 540));
        let c = p(1100, 600);
        let q = (c.x as f64 + 0.5, c.y as f64 + 0.5);
        let world_at = |view: &LiveZoomView| (view.viewport.ox + q.0 / view.viewport.scale, view.viewport.oy + q.1 / view.viewport.scale);
        let before = world_at(&v);
        for s in [2.5, 3.0, 4.0, 6.0, 8.0, 6.0, 3.0, 1.5, 1.2] {
            zoom_to(&mut v, c, s);
            let after = world_at(&v);
            assert!((after.0 - before.0).abs() <= 1e-6 && (after.1 - before.1).abs() <= 1e-6, "{s}: {before:?} → {after:?}");
            assert_eq!(v.scale, s);
        }
        // 가장자리에서는 가두기가 이긴다(원본은 모니터 밖으로 안 나감)
        let mut e = LiveZoomView::new(0, FHD, 4.0, p(10, 10));
        zoom_to(&mut e, p(10, 10), 1.25);
        assert_eq!((e.source.x, e.source.y), (0, 0));
        assert_eq!((e.source.w, e.source.h), (1536, 864));
    }

    #[test]
    fn 실시간확대_판서_초기변환_좌표일치() {
        // 150% 모니터(물리 2880×1800, 논리 1920×1200), 가상 화면 오른쪽
        let m = PhysRect::new(1920, 0, 2880, 1800);
        let v = LiveZoomView::new(1, m, 2.5, p(3000, 900));
        let (s, tx, ty) = to_draw_transform(&v, 1.5);
        assert_eq!(s, 2.5);
        // viewToDoc(0, 0) = 원본 왼쪽 위(문서 = 모니터 논리 px)
        let doc = ((0.0 - tx) / s, (0.0 - ty) / s);
        let want = ((v.source.x - m.x) as f64 / 1.5, (v.source.y - m.y) as f64 / 1.5);
        assert!((doc.0 - want.0).abs() <= 0.5 && (doc.1 - want.1).abs() <= 0.5, "{doc:?} vs {want:?}");
        // 화면 오른쪽 아래(논리 1920×1200)도 원본 오른쪽 아래와 맞는다
        let br = ((1920.0 - tx) / s, (1200.0 - ty) / s);
        let want_br = ((v.source.right() - m.x) as f64 / 1.5, (v.source.bottom() - m.y) as f64 / 1.5);
        assert!((br.0 - want_br.0).abs() <= 0.5 && (br.1 - want_br.1).abs() <= 0.5, "{br:?} vs {want_br:?}");
        // 판서 가두기 범위(tx ∈ [vw − docW·s, 0]) 안
        assert!(tx <= 0.0 && tx >= 1920.0 - 1920.0 * s - 1e-9);
        assert!(ty <= 0.0 && ty >= 1200.0 - 1200.0 * s - 1e-9);
    }

    #[test]
    fn 후광_자리와_위치_지도() {
        let m = PhysRect::new(1920, 0, 2880, 1800);
        let v = LiveZoomView::new(1, m, 2.0, p(1920 + 1440, 900));
        assert_eq!(v.source, PhysRect::new(1920 + 720, 450, 1440, 900));
        let c = cursor_css(&v, p(1920 + 1440, 900), 1.5).unwrap();
        // 화면 물리 = (720 + 0.5) × 2 = 1441 → CSS 960.67
        assert!((c.x - 1441.0 / 1.5).abs() < 1e-9 && (c.y - 901.0 / 1.5).abs() < 1e-9, "{c:?}");
        assert_eq!(cursor_css(&v, p(1920, 0), 1.5), None, "원본 밖이면 후광 없음");
        let n = viewport(&v);
        assert_eq!(n, NormRect { x: 0.25, y: 0.25, w: 0.5, h: 0.5 });
    }

    #[test]
    fn 배율_글자와_모니터_이름() {
        assert_eq!(format_scale(2.0), "×2.0");
        assert_eq!(format_scale(1.25), "×1.25");
        assert_eq!(format_scale(1.5), "×1.5");
        assert_eq!(format_scale(8.0), "×8.0");
        assert_eq!(monitor_label(0), "모니터 1");
        assert_eq!(monitor_label_for(0, Lang::En), "Display 1");
    }

    #[test]
    fn 단축키_판정_시작_끝_전환_확대안키() {
        let idle = Mode::Idle;
        let cap = Mode::Capture { session: 1, kind: CaptureKind::Region, started_ms: 0 };
        let zoom = Mode::LiveZoom { session: 2, monitor_id: 0, started_ms: 0 };
        assert_eq!(on_hotkey(&idle, "zoom"), Some(ZoomCommand::Start));
        assert_eq!(on_hotkey(&cap, "zoom"), Some(ZoomCommand::SwitchFromCapture));
        assert_eq!(on_hotkey(&zoom, "zoom"), Some(ZoomCommand::End));
        assert_eq!(on_hotkey(&zoom, "z-exit"), Some(ZoomCommand::End));
        assert_eq!(ZOOM_KEYS, ["z-exit"], "확대 중 잡는 키는 Esc(끝) 하나 — 방향키는 아래 앱으로");
        // 확대 밖에서는 확대 안 키가 아무 일도 안 한다, 없어진 칸(z-in·z-out)은 언제나 무관
        assert_eq!(on_hotkey(&idle, "z-exit"), None);
        assert_eq!(on_hotkey(&zoom, "z-in"), None);
        assert_eq!(on_hotkey(&zoom, "z-out"), None);
        // 다른 모드 키는 확대를 끝내고 넘긴다, 핀·타이머는 확대를 그대로 둔다
        for s in [
            "region", "window", "record", "board", "last", "active", "delay", "restore", "desktop", "pickWindow", "fixed", "freehand", "scroll", "repeat",
        ] {
            assert_eq!(on_hotkey(&zoom, s), Some(ZoomCommand::EndThenPass), "{s}");
            assert_eq!(on_hotkey(&idle, s), None, "{s}");
        }
        for s in ["pin", "pinToggle", "timer", "topmost", "pause"] {
            assert_eq!(on_hotkey(&zoom, s), None, "{s}");
        }
        // 5.3: 확대 중 Alt+1은 끝내지 않고 이어받기, 확대 밖에서는 판서 흐름이 맡는다
        assert_eq!(on_hotkey(&zoom, DRAW_SLOT), Some(ZoomCommand::ToDraw));
        assert_eq!(on_hotkey(&idle, DRAW_SLOT), None);
        assert_eq!(on_hotkey(&cap, DRAW_SLOT), None);
    }

    /// 판서 화면 좌표(CSS) → 문서(모니터 논리 px).
    fn view_to_doc(x: f64, y: f64, (s, tx, ty): (f64, f64, f64)) -> (f64, f64) {
        ((x - tx) / s, (y - ty) / s)
    }

    #[test]
    fn 범위_이어받기_초기확대_계산() {
        // 400×200 범위를 1920×1080 가운데에: 화면 88%에 맞춤 = min(4.224, 4.752) → 4.22(0.01 내림)
        let (s, tx, ty) = fit_rect_view(FHD, 1.0, PhysRect::new(760, 440, 400, 200));
        assert_eq!(s, 4.22);
        // 범위 가운데가 화면 가운데
        let c = view_to_doc(960.0, 540.0, (s, tx, ty));
        assert!((c.0 - 960.0).abs() < 1e-9 && (c.1 - 540.0).abs() < 1e-9, "{c:?}");
        // 범위 전체가 화면 88% 안(가로가 꽉 참)
        let left = 760.0 * s + tx;
        let right = 1160.0 * s + tx;
        assert!(left >= 1920.0 * 0.06 - 1e-6 && right <= 1920.0 * 0.94 + 1e-6, "{left}..{right}");
        assert!(right - left >= 1920.0 * 0.87, "꽉 차게: {}", right - left);

        // 아주 작은 범위는 8배에서 멈추고, 모니터 대부분이면 1×(이동 없음)
        assert_eq!(fit_rect_view(FHD, 1.0, PhysRect::new(100, 100, 20, 10)).0, DRAW_MAX_ZOOM);
        assert_eq!(fit_rect_view(FHD, 1.0, PhysRect::new(0, 0, 1900, 1000)), (1.0, 0.0, 0.0));
        // 안 겹치거나 빈 범위 = 1×
        assert_eq!(fit_rect_view(FHD, 1.0, PhysRect::new(5000, 0, 100, 100)), (1.0, 0.0, 0.0));
        assert_eq!(fit_rect_view(FHD, 1.0, PhysRect::new(10, 10, 0, 50)), (1.0, 0.0, 0.0));
    }

    #[test]
    fn 범위_이어받기는_모니터_가장자리와_배율_모니터에서도_문서_안() {
        // 왼쪽 위 구석 범위 — 가운데로 못 옮기면 가둔다(문서 밖이 보이지 않음)
        let v = fit_rect_view(FHD, 1.0, PhysRect::new(0, 0, 300, 200));
        assert!(v.0 > 1.0);
        assert_eq!((v.1, v.2), (0.0, 0.0), "왼쪽 위에 붙는다");
        let tl = view_to_doc(0.0, 0.0, v);
        assert!(tl.0.abs() < 1e-9 && tl.1.abs() < 1e-9);

        // 150% 모니터(가상 화면 오른쪽, 물리 2880×1800 = 논리 1920×1200)의 오른쪽 아래 범위
        let m = PhysRect::new(1920, 0, 2880, 1800);
        let r = PhysRect::new(1920 + 2400, 1500, 480, 300);
        let v = fit_rect_view(m, 1.5, r);
        // 문서 크기 1920×1200, 범위 논리 320×200 → min(5.28, 5.28) = 5.28
        assert_eq!(v.0, 5.28);
        assert!(v.1 <= 0.0 && v.1 >= 1920.0 - 1920.0 * v.0 - 1e-9, "{v:?}");
        assert!(v.2 <= 0.0 && v.2 >= 1200.0 - 1200.0 * v.0 - 1e-9, "{v:?}");
        // 범위가 화면 안에 다 보인다(오른쪽 아래로 가둠)
        let (l, t) = ((2400.0 / 1.5) * v.0 + v.1, (1500.0 / 1.5) * v.0 + v.2);
        let (rr, b) = ((2880.0 / 1.5) * v.0 + v.1, (1800.0 / 1.5) * v.0 + v.2);
        assert!(l >= -1e-6 && t >= -1e-6 && rr <= 1920.0 + 1e-6 && b <= 1200.0 + 1e-6, "{l},{t} → {rr},{b}");

        // 두 모니터에 걸친 범위는 이 모니터 몫만으로 맞춘다
        let across = fit_rect_view(FHD, 1.0, PhysRect::new(1720, 440, 400, 200));
        let only = fit_rect_view(FHD, 1.0, PhysRect::new(1720, 440, 200, 200));
        assert_eq!(across, only);
    }

    #[test]
    fn 판서변환_왕복_역변환은_다양한_배율_분수dpi_음수좌표에서_오차0에_수렴한다() {
        for bounds in [
            FHD,
            PhysRect::new(1920, 0, 2880, 1800),
            PhysRect::new(-1920, -320, 1920, 1080),
            PhysRect::new(-3840, 0, 3840, 2160),
        ] {
            for ms in [1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0] {
                for s in [1.0, 1.2, 1.7, 2.5, 4.0, 8.0] {
                    let v = LiveZoomView::start(0, bounds, s, p(bounds.x + bounds.w / 3, bounds.y + bounds.h / 4), FollowMode::Pointer);
                    let (ds, tx, ty) = to_draw_transform(&v, ms);
                    let back = from_draw_transform(bounds, ms, ds, tx, ty);
                    assert!((back.scale - v.viewport.scale).abs() < 1e-12, "{bounds:?} {ms} {s}: scale");
                    assert!((back.ox - v.viewport.ox).abs() < 1e-9, "{bounds:?} {ms} {s}: ox {} vs {}", back.ox, v.viewport.ox);
                    assert!((back.oy - v.viewport.oy).abs() < 1e-9, "{bounds:?} {ms} {s}: oy {} vs {}", back.oy, v.viewport.oy);
                }
            }
        }
        // 1.0× 정규화(-0.0 방지) 및 범위 밖/NaN 클램프 + Following/120ms 블렌드 복귀
        let mut v = LiveZoomView::start(0, FHD, 2.5, p(500, 400), FollowMode::Pointer);
        lock_view(&mut v);
        let id = from_draw_transform(FHD, 1.5, 1.0, 120.0, 80.0);
        assert_eq!(id, ViewportF { ox: 0.0, oy: 0.0, scale: 1.0 });
        assert!(id.ox.is_sign_positive() && id.oy.is_sign_positive());
        let nan_safe = from_draw_transform(FHD, f64::NAN, f64::INFINITY, f64::NAN, -1e9);
        assert_eq!(nan_safe.scale, LIVE_ZOOM_START);
        apply_draw_transform_and_resume(&mut v, 1.0, 4.0, -1440.0, -810.0);
        assert_eq!((v.scale, v.target, v.pan_state), (4.0, 4.0, PanState::Following));
        assert!((v.reengage_remaining_sec - REENGAGE_BLEND_SEC).abs() < 1e-12);
        assert!((v.viewport.ox - 360.0).abs() < 1e-9 && (v.viewport.oy - 202.5).abs() < 1e-9);
    }

    #[test]
    fn 커서_스타일_정규화는_5종만_유지하고_그외는_brackets() {
        assert_eq!(DEFAULT_ZOOM_CURSOR_STYLE, "brackets");
        assert_eq!(ZOOM_CURSOR_STYLES, ["brackets", "ring", "drop", "pill", "pulse"]);
        for s in ZOOM_CURSOR_STYLES {
            assert_eq!(normalize_cursor_style(s), s);
        }
        assert_eq!(normalize_cursor_style(""), "brackets");
        assert_eq!(normalize_cursor_style("halo"), "brackets");
    }

    #[test]
    fn 부드러운_진입은_1배에서_시작해_커서_기준으로_목표_배율에_단조_수렴한다() {
        let c = p(1300, 300);
        for mode in [FollowMode::Pointer, FollowMode::Smooth, FollowMode::Instant] {
            let mut v = LiveZoomView::enter(0, FHD, 2.0, c, mode);
            assert_eq!(v.scale, 1.0);
            assert_eq!(v.target, 2.0);
            assert_eq!(v.source, FHD);
            assert!(!v.settled());
            let mut prev_scale = v.scale;
            let mut frames = 0;
            while !v.settled() {
                assert!(step_view(&mut v, c, mode, 1.0 / 60.0));
                assert!(v.scale > prev_scale, "{mode:?}: monotonic scale");
                prev_scale = v.scale;
                frames += 1;
                assert!(frames < 40, "{mode:?}: too slow ({frames})");
                if mode == FollowMode::Pointer {
                    let (sx, sy) = screen_of(&v, c);
                    assert!((sx + v.scale / 2.0 - (c.x as f64 + 0.5)).abs() <= 1e-6);
                    assert!((sy + v.scale / 2.0 - (c.y as f64 + 0.5)).abs() <= 1e-6);
                }
            }
            assert_eq!(v.scale, 2.0);
            assert!((6..=20).contains(&frames), "{mode:?}: {frames} frames");
        }
        // 목표가 1.0×이면 즉시 정착
        let v1 = LiveZoomView::enter(0, FHD, 1.0, c, FollowMode::Pointer);
        assert!(v1.settled());
    }

    #[test]
    fn 부드러운_종료는_모든_모드에서_원점이_0으로_단조_방사형_수렴하며_프레임_독립적이다() {
        let c = p(1400, 750);
        for mode in [FollowMode::Pointer, FollowMode::Smooth, FollowMode::Instant] {
            let mut v = LiveZoomView::start(0, FHD, 3.0, c, mode);
            let mut prev_s = v.scale;
            let mut prev_ox = v.viewport.ox;
            let mut prev_oy = v.viewport.oy;
            let mut frames = 0;
            loop {
                frames += 1;
                let done = step_exit_view(&mut v, 1.0 / 60.0);
                assert!(v.scale <= prev_s + 1e-12);
                assert!(v.viewport.ox <= prev_ox + 1e-9);
                assert!(v.viewport.oy <= prev_oy + 1e-9);
                if mode == FollowMode::Pointer && !done {
                    let (sx, sy) = screen_of(&v, c);
                    assert!((sx + v.scale / 2.0 - (c.x as f64 + 0.5)).abs() <= 1e-6);
                    assert!((sy + v.scale / 2.0 - (c.y as f64 + 0.5)).abs() <= 1e-6);
                }
                prev_s = v.scale;
                prev_ox = v.viewport.ox;
                prev_oy = v.viewport.oy;
                if done {
                    break;
                }
                assert!(frames < 30, "{mode:?}: exit too slow ({frames})");
            }
            assert_eq!((v.scale, v.viewport.ox, v.viewport.oy, v.source), (1.0, 0.0, 0.0, FHD));
            assert!((5..=15).contains(&frames), "{mode:?}: {frames} frames");
        }
        // 프레임 독립: 30 Hz 1틱 == 60 Hz 2틱 (배율과 원점 모두)
        let mut a = LiveZoomView::start(0, FHD, 4.0, c, FollowMode::Smooth);
        let mut b = a;
        assert!(!step_exit_view(&mut a, 1.0 / 30.0));
        assert!(!step_exit_view(&mut b, 1.0 / 60.0));
        assert!(!step_exit_view(&mut b, 1.0 / 60.0));
        assert!((a.scale - b.scale).abs() < 1e-9);
        assert!((a.viewport.ox - b.viewport.ox).abs() < 1e-9);
        assert!((a.viewport.oy - b.viewport.oy).abs() < 1e-9);
        // 이미 1.0×이면 즉시 true
        let mut already = LiveZoomView::start(0, FHD, 1.0, c, FollowMode::Pointer);
        assert!(step_exit_view(&mut already, 1.0 / 60.0));
    }

    #[test]
    fn 진입_첫틱_지연이_커도_한프레임에_목표배율로_점프하지_않는다() {
        let c = p(960, 540);
        // 1.2×(기본값)에서도 첫 틱이 120ms 지연되더라도 1프레임에 30%를 넘기지 않고 여러 프레임에 걸쳐 부드럽게 확대된다.
        let mut v = LiveZoomView::enter(0, FHD, 1.2, c, FollowMode::Pointer);
        assert!(step_view(&mut v, c, FollowMode::Pointer, 0.12));
        let first_progress = v.scale.ln() / 1.2_f64.ln();
        assert!(first_progress > 0.10 && first_progress < 0.30, "first_progress={first_progress}");
        assert!(!v.settled());

        // 이후 60 Hz 틱은 ease-out-cubic 감속(초반 변화량 > 후반 변화량)으로 정확히 1.2×에 안착한다.
        let mut deltas = Vec::new();
        let mut prev = v.scale;
        while !v.settled() {
            assert!(step_view(&mut v, c, FollowMode::Pointer, 1.0 / 60.0));
            deltas.push(v.scale - prev);
            prev = v.scale;
        }
        assert_eq!(v.scale, 1.2);
        assert!(deltas.len() >= 10, "연속 모션 프레임 수 부족: {}", deltas.len());
        assert!(deltas.first().unwrap() > deltas.last().unwrap(), "ease-out 감속 곡선: {deltas:?}");
    }
}
