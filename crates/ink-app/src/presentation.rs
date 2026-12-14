//! 창별 상태 방송 필터, 섬 배치·단계 전이 판정, 투명 오버레이 입력 적중 규칙.
//!
//! 어댑터는 실제 창 목록·커서 위치·원자 플래그만 읽어 넘기고,
//! 어떤 창에 이벤트를 보낼지·섬 재배치를 건너뛸지·마우스 통과를 풀지는 여기서 순수하게 판정한다.

use crate::state::{IslandEvent, IslandKind, IslandStage};
use ink_domain::geometry::PhysRect;
use ink_domain::mode::Mode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

pub const POPOVER_LABEL: &str = "ink-popover";
pub const CAPTURE_TOAST_LABEL: &str = "ink-capture-toast";
pub const PIN_TOOLBAR_LABEL: &str = "ink-pinbar";
pub const ZOOM_HUD_LABEL: &str = "ink-zoom-hud";
pub const REC_FRAME_LABEL: &str = "ink-rec-frame";
pub const REC_FRAME_PREFIX: &str = "ink-rec-frame-";
pub const UPDATE_LABEL: &str = "ink-update";
pub const ISLAND_LABEL: &str = "ink-island";
pub const WIZARD_LABEL: &str = "ink-wizard";
pub const PIN_PREFIX: &str = "ink-pin-";
pub const OVERLAY_PREFIX: &str = "ink-overlay-";

pub fn is_rec_frame_label(label: &str) -> bool {
    label == REC_FRAME_LABEL || label.starts_with(REC_FRAME_PREFIX)
}

/// 휴면 보조 창 깨움 생략을 위한 상태 방송 필터 문맥.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StateFilterCtx {
    pub settings_changed: bool,
    pub mode_changed: bool,
    pub zoom_mode_edge: bool,
    pub overlay_mode_active: bool,
    pub recording_active: bool,
    pub popover_open: bool,
    pub island_active: bool,
    pub toast_active: bool,
    pub pin_toolbar_open: bool,
    pub update_open: bool,
    pub standby_pin_id: Option<u64>,
}

/// 주어진 창 라벨에 `screen-ink://state`를 송신해야 하는지 판정한다.
pub fn should_emit_state_to_label(label: &str, ctx: StateFilterCtx) -> bool {
    if label == POPOVER_LABEL {
        // 팝오버는 표시 직전 최신 상태를 직접 받으므로 숨김 상태에서는 깨우지 않는다.
        return ctx.popover_open;
    }
    if label == CAPTURE_TOAST_LABEL {
        return ctx.settings_changed || ctx.toast_active;
    }
    if label == PIN_TOOLBAR_LABEL {
        return ctx.settings_changed || ctx.pin_toolbar_open;
    }
    if label == ZOOM_HUD_LABEL {
        return ctx.settings_changed || ctx.zoom_mode_edge;
    }
    if is_rec_frame_label(label) {
        return ctx.settings_changed || ctx.recording_active;
    }
    if label == UPDATE_LABEL {
        return ctx.settings_changed || ctx.update_open;
    }
    if label == ISLAND_LABEL {
        return ctx.settings_changed || ctx.mode_changed || ctx.island_active;
    }
    if let Some(rest) = label.strip_prefix(PIN_PREFIX) {
        // 대기(standby) 핀 창은 잠재우고, 활성 핀 창만 테마·언어 등 설정 변경 시 수신한다.
        if let Ok(id) = rest.parse::<u64>() {
            if ctx.standby_pin_id == Some(id) {
                return false;
            }
        }
        return ctx.settings_changed;
    }
    if label.starts_with(OVERLAY_PREFIX) {
        return ctx.settings_changed || ctx.mode_changed || ctx.overlay_mode_active;
    }
    true
}

/// 직전 모드 섬의 배치 키(variant·모니터·회피 사각형).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModeIslandKey {
    pub variant: String,
    pub monitor_id: Option<u32>,
    pub avoid_rect: Option<PhysRect>,
}

/// 같은 모드 섬의 반복 상태 패치에서 불필요한 모니터 탐색·창 재배치를 건너뛸 수 있는지 판정한다.
pub fn can_skip_island_reposition(
    was_mode_active: bool,
    prev: Option<&ModeIslandKey>,
    event: &IslandEvent,
) -> bool {
    if !was_mode_active || event.kind != IslandKind::Mode {
        return false;
    }
    let Some(variant) = event.variant.as_deref() else {
        return false;
    };
    if !matches!(variant, "zoom" | "draw" | "board") {
        return false;
    }
    prev.is_some_and(|p| {
        p.variant == variant && p.monitor_id == event.monitor_id && p.avoid_rect == event.avoid_rect
    })
}

/// 모드 섬이나 활성 모드 위 일시 알림은 UI가 닫을 때까지 창을 유지하므로 안전 숨김 타이머를 걸지 않는다.
pub fn should_schedule_island_fallback(kind: IslandKind, mode_active: bool) -> bool {
    kind != IslandKind::Mode && kind != IslandKind::End && !mode_active
}

/// 섬 이벤트를 전달할 대상 창 라벨 목록을 결정한다.
pub fn island_event_targets(
    kind: IslandKind,
    wizard_open: bool,
    capture_toast_present: bool,
) -> Vec<&'static str> {
    let mut targets = vec![ISLAND_LABEL];
    if kind == IslandKind::Problem && capture_toast_present {
        targets.push(CAPTURE_TOAST_LABEL);
    }
    if kind == IslandKind::Result && wizard_open {
        targets.push(WIZARD_LABEL);
    }
    targets
}

/// 섬 준비·취소·확정 단계에 따른 표시 계획.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IslandStagePlan {
    Commit { force_show: bool },
    PrepareHidden,
    CancelHidden,
    Ignore,
}

pub fn plan_island_stage(stage: IslandStage, island_shown: bool, was_staged: bool) -> IslandStagePlan {
    match stage {
        IslandStage::Prepare => {
            if island_shown {
                IslandStagePlan::Ignore
            } else {
                IslandStagePlan::PrepareHidden
            }
        }
        IslandStage::CancelPrepare => {
            if was_staged && !island_shown {
                IslandStagePlan::CancelHidden
            } else {
                IslandStagePlan::Ignore
            }
        }
        IslandStage::Commit => IslandStagePlan::Commit {
            force_show: was_staged || !island_shown,
        },
    }
}

pub fn dispatch_island_placement<T>(
    mode_island_active: &AtomicBool,
    last_mode_variant: &Mutex<Option<ModeIslandKey>>,
    event: &IslandEvent,
    place_fn: impl FnOnce() -> T,
    show_fn: impl FnOnce(T, bool),
) {
    dispatch_island_placement_with_force(
        mode_island_active,
        last_mode_variant,
        event,
        false,
        place_fn,
        show_fn,
    );
}

pub fn dispatch_island_placement_with_force<T>(
    mode_island_active: &AtomicBool,
    last_mode_variant: &Mutex<Option<ModeIslandKey>>,
    event: &IslandEvent,
    force_show: bool,
    place_fn: impl FnOnce() -> T,
    show_fn: impl FnOnce(T, bool),
) -> bool {
    if event.kind == IslandKind::End {
        mode_island_active.store(false, Ordering::SeqCst);
        *last_mode_variant.lock().unwrap_or_else(|e| e.into_inner()) = None;
        return false;
    }
    let was_mode_active = if event.kind == IslandKind::Mode {
        mode_island_active.swap(true, Ordering::SeqCst)
    } else {
        mode_island_active.load(Ordering::SeqCst)
    };
    let prev_key = if event.kind == IslandKind::Mode {
        let next_key = event.variant.as_ref().map(|variant| ModeIslandKey {
            variant: variant.clone(),
            monitor_id: event.monitor_id,
            avoid_rect: event.avoid_rect,
        });
        let mut guard = last_mode_variant.lock().unwrap_or_else(|e| e.into_inner());
        let prev = guard.clone();
        *guard = next_key;
        prev
    } else {
        *last_mode_variant.lock().unwrap_or_else(|e| e.into_inner()) = None;
        None
    };
    if force_show || !can_skip_island_reposition(was_mode_active, prev_key.as_ref(), event) {
        let mode_active = mode_island_active.load(Ordering::SeqCst);
        let keep_open = !should_schedule_island_fallback(event.kind, mode_active);
        let placed = place_fn();
        show_fn(placed, keep_open);
        true
    } else {
        false
    }
}

/// 투명 창 내부에서 실제 마우스 입력을 받을 논리 사각형.
#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
pub struct HitBody {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParsedHitPayload {
    pub rects: Vec<HitBody>,
    pub draw_buttons: bool,
}

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(untagged)]
pub enum HitPayload {
    Typed {
        rects: Vec<HitBody>,
        #[serde(default)]
        draw_buttons: bool,
    },
    Multi(Vec<HitBody>),
    Single(HitBody),
}

impl HitPayload {
    pub fn into_parsed(self) -> ParsedHitPayload {
        let filter_positive = |v: Vec<HitBody>| -> Vec<HitBody> {
            v.into_iter()
                .filter(|b| b.width > 0.0 && b.height > 0.0)
                .collect()
        };
        match self {
            Self::Typed { rects, draw_buttons } => ParsedHitPayload {
                rects: filter_positive(rects),
                draw_buttons,
            },
            Self::Multi(v) => ParsedHitPayload {
                rects: filter_positive(v),
                draw_buttons: false,
            },
            Self::Single(b) => ParsedHitPayload {
                rects: if b.width > 0.0 && b.height > 0.0 {
                    vec![b]
                } else {
                    Vec::new()
                },
                draw_buttons: false,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PollTarget {
    pub has_placement: bool,
    pub has_bodies: bool,
    pub draw_buttons: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitOrigin {
    pub x: f64,
    pub y: f64,
    pub scale: f64,
}

impl HitOrigin {
    pub fn local(self, x: f64, y: f64) -> (f64, f64) {
        ((x - self.x) / self.scale, (y - self.y) / self.scale)
    }
}

pub fn contact_label(label: &str) -> bool {
    matches!(label, ISLAND_LABEL | CAPTURE_TOAST_LABEL)
}

pub fn accepts_input(mode: Mode, draw_buttons: bool) -> bool {
    match mode {
        Mode::Idle | Mode::Recording { .. } => true,
        Mode::Draw { .. } => draw_buttons,
        _ => false,
    }
}

pub fn hover_hits(exact_bounds: bool, bodies: &[HitBody], x: f64, y: f64) -> bool {
    // 접촉 창 바깥에서 소유 웹뷰가 마우스를 받으면 그림자를 눌러도 아래 창에 닿지 않는다.
    if exact_bounds {
        return bodies
            .iter()
            .any(|b| (b.x..b.x + b.width).contains(&x) && (b.y..b.y + b.height).contains(&y));
    }
    const MARGIN: f64 = 2.0;
    bodies.iter().any(|b| {
        b.width > 0.0
            && b.height > 0.0
            && x >= b.x - MARGIN
            && x <= b.x + b.width + MARGIN
            && y >= b.y - MARGIN
            && y <= b.y + b.height + MARGIN
    })
}

pub fn receives_next(
    exact_bounds: bool,
    mode: Mode,
    draw_buttons: bool,
    bodies: &[HitBody],
    cursor: Option<(f64, f64)>,
    pointer_pressed: bool,
    currently_receiving: bool,
) -> bool {
    let Some((x, y)) = cursor else {
        return false;
    };
    if bodies.is_empty() || !accepts_input(mode, draw_buttons) {
        return false;
    }
    // 판서 획 끌기 중에는 섬 버튼 사각형을 지나가도 통과를 유지해 캔버스 포인터가 끊기지 않게 한다.
    if matches!(mode, Mode::Draw { .. }) && pointer_pressed && !currently_receiving {
        return false;
    }
    hover_hits(exact_bounds, bodies, x, y)
}

pub fn next_poll_interval(mode: Mode, targets: impl IntoIterator<Item = PollTarget>) -> Option<Duration> {
    if targets
        .into_iter()
        .any(|t| t.has_placement && t.has_bodies && accepts_input(mode, t.draw_buttons))
    {
        Some(Duration::from_millis(33))
    } else {
        None
    }
}

/// API가 성공한 변경만 기억해, 같은 위치에서 틱마다 창 속성을 다시 쓰지 않는다.
pub fn apply_hit_change<E>(
    applied: &mut bool,
    next: bool,
    set: impl FnOnce(bool) -> Result<(), E>,
) -> Result<(), E> {
    if *applied != next {
        set(!next)?;
        *applied = next;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ink_domain::snapshot::CaptureKind;
    use std::sync::atomic::AtomicUsize;

    fn mode_event(variant: &str, monitor_id: Option<u32>, avoid_rect: Option<PhysRect>) -> IslandEvent {
        let mut ev = IslandEvent::new(IslandKind::Mode, "test").variant(variant);
        ev.monitor_id = monitor_id;
        ev.avoid_rect = avoid_rect;
        ev
    }

    fn receives(mode: Mode, bodies: &[HitBody], cursor: Option<(f64, f64)>) -> bool {
        receives_next(false, mode, false, bodies, cursor, false, false)
    }

    #[test]
    fn draw_and_board_reposition_every_patch_zoom_skips_same_placement() {
        let active = AtomicBool::new(false);
        let last = Mutex::new(None);
        let place_count = AtomicUsize::new(0);
        let show_count = AtomicUsize::new(0);
        let send = |ev: &IslandEvent| {
            dispatch_island_placement(
                &active,
                &last,
                ev,
                || {
                    place_count.fetch_add(1, Ordering::SeqCst);
                    ev.monitor_id
                },
                |_placed, _keep_open| {
                    show_count.fetch_add(1, Ordering::SeqCst);
                },
            );
        };
        let counts = || {
            (
                place_count.load(Ordering::SeqCst),
                show_count.load(Ordering::SeqCst),
            )
        };

        // 1. 첫 draw 진입 시 1회 배치
        send(&mode_event("draw", Some(1), None));
        assert_eq!(counts(), (1, 1));

        // 2. 동일 배치의 draw 패치는 불필요한 모니터 열거·위치 이동을 건너뛴다
        for _ in 0..20 {
            let mut patch = mode_event("draw", Some(1), None);
            patch.avoid = Some(true);
            patch.idle_dim = Some(false);
            send(&patch);
        }
        assert_eq!(counts(), (1, 1));

        // 3. variant 변경(draw -> board) 시 1회 배치 후 동일 board 패치 생략
        send(&mode_event("board", Some(1), None));
        assert_eq!(counts(), (2, 2));
        for _ in 0..10 {
            send(&mode_event("board", Some(1), None));
        }
        assert_eq!(counts(), (2, 2));

        // 4. 모니터 변경 또는 avoid_rect 변경 시 재배치
        send(&mode_event("board", Some(2), None));
        assert_eq!(counts(), (3, 3));
        send(&mode_event("board", Some(2), Some(PhysRect::new(0, 0, 100, 50))));
        assert_eq!(counts(), (4, 4));

        // 5. zoom도 동일 배치만 생략, 모니터 변경 시 재배치
        send(&mode_event("zoom", Some(2), None));
        assert_eq!(counts(), (5, 5));
        send(&mode_event("zoom", Some(2), None));
        assert_eq!(counts(), (5, 5));
        send(&mode_event("zoom", Some(1), None));
        assert_eq!(counts(), (6, 6));

        // 6. 판서 중 Info 알림 수신 시 mode_island_active 유지 + last_mode_variant 초기화
        let info = IslandEvent::new(IslandKind::Info, "판서를 모두 지웠어요").button("되돌리기", "draw.undo", None);
        send(&info);
        assert_eq!(counts(), (7, 7));
        assert!(active.load(Ordering::SeqCst));
        assert!(last.lock().unwrap().is_none());

        // 다음 Mode 이벤트는 다시 1회 배치
        send(&mode_event("draw", Some(1), None));
        assert_eq!(counts(), (8, 8));

        // 7. End 수신 시 상태 초기화 및 추가 배치 없음
        send(&IslandEvent::new(IslandKind::End, ""));
        assert!(!active.load(Ordering::SeqCst));
        assert!(last.lock().unwrap().is_none());
        assert_eq!(counts(), (8, 8));
    }

    #[test]
    fn targeted_state_filter_skips_dormant_auxiliary_windows() {
        assert!(!should_emit_state_to_label(
            POPOVER_LABEL,
            StateFilterCtx { settings_changed: true, mode_changed: true, popover_open: false, ..Default::default() }
        ));
        assert!(should_emit_state_to_label(
            POPOVER_LABEL,
            StateFilterCtx { popover_open: true, ..Default::default() }
        ));
        // 활성 핀 vs 대기(standby) 핀 검증
        assert!(!should_emit_state_to_label(
            "ink-pin-1",
            StateFilterCtx { mode_changed: true, ..Default::default() }
        ));
        assert!(should_emit_state_to_label(
            "ink-pin-1",
            StateFilterCtx { settings_changed: true, standby_pin_id: Some(2), ..Default::default() }
        ));
        assert!(!should_emit_state_to_label(
            "ink-pin-2",
            StateFilterCtx { settings_changed: true, standby_pin_id: Some(2), ..Default::default() }
        ));
        // 오버레이·토스트·핀 툴바·업데이트·줌 HUD(zoom_mode_edge 종료 전이 포함) 검증
        assert!(!should_emit_state_to_label("ink-overlay-0", StateFilterCtx::default()));
        assert!(should_emit_state_to_label(
            "ink-overlay-0",
            StateFilterCtx { mode_changed: true, ..Default::default() }
        ));
        assert!(should_emit_state_to_label(
            "ink-overlay-0",
            StateFilterCtx { overlay_mode_active: true, ..Default::default() }
        ));
        assert!(!should_emit_state_to_label(
            CAPTURE_TOAST_LABEL,
            StateFilterCtx { mode_changed: true, ..Default::default() }
        ));
        assert!(should_emit_state_to_label(
            CAPTURE_TOAST_LABEL,
            StateFilterCtx { toast_active: true, ..Default::default() }
        ));
        assert!(!should_emit_state_to_label(PIN_TOOLBAR_LABEL, StateFilterCtx::default()));
        assert!(should_emit_state_to_label(
            PIN_TOOLBAR_LABEL,
            StateFilterCtx { pin_toolbar_open: true, ..Default::default() }
        ));
        assert!(!should_emit_state_to_label(UPDATE_LABEL, StateFilterCtx::default()));
        assert!(should_emit_state_to_label(
            UPDATE_LABEL,
            StateFilterCtx { update_open: true, ..Default::default() }
        ));
        assert!(!should_emit_state_to_label(
            ZOOM_HUD_LABEL,
            StateFilterCtx { mode_changed: true, zoom_mode_edge: false, ..Default::default() }
        ));
        assert!(should_emit_state_to_label(
            ZOOM_HUD_LABEL,
            StateFilterCtx { zoom_mode_edge: true, ..Default::default() }
        ));
        assert!(!should_emit_state_to_label(
            "ink-rec-frame-1",
            StateFilterCtx::default()
        ));
        assert!(should_emit_state_to_label(
            "ink-rec-frame-1",
            StateFilterCtx {
                recording_active: true,
                ..Default::default()
            }
        ));
        assert!(should_emit_state_to_label(
            "ink-rec-frame-1",
            StateFilterCtx {
                settings_changed: true,
                ..Default::default()
            }
        ));
    }

    #[test]
    fn island_event_targets_limits_broadcast_to_subscribers() {
        assert_eq!(island_event_targets(IslandKind::Mode, true, true), vec![ISLAND_LABEL]);
        assert_eq!(island_event_targets(IslandKind::Info, true, true), vec![ISLAND_LABEL]);
        assert_eq!(island_event_targets(IslandKind::End, true, true), vec![ISLAND_LABEL]);
        assert_eq!(island_event_targets(IslandKind::Off, true, true), vec![ISLAND_LABEL]);
        assert_eq!(
            island_event_targets(IslandKind::Problem, false, false),
            vec![ISLAND_LABEL]
        );
        assert_eq!(
            island_event_targets(IslandKind::Problem, true, true),
            vec![ISLAND_LABEL, CAPTURE_TOAST_LABEL]
        );
        assert_eq!(
            island_event_targets(IslandKind::Result, false, true),
            vec![ISLAND_LABEL]
        );
        assert_eq!(
            island_event_targets(IslandKind::Result, true, true),
            vec![ISLAND_LABEL, WIZARD_LABEL]
        );
    }

    #[test]
    fn plan_island_stage_truth_table() {
        assert_eq!(
            plan_island_stage(IslandStage::Prepare, false, false),
            IslandStagePlan::PrepareHidden
        );
        assert_eq!(
            plan_island_stage(IslandStage::Prepare, true, false),
            IslandStagePlan::Ignore
        );
        assert_eq!(
            plan_island_stage(IslandStage::CancelPrepare, false, true),
            IslandStagePlan::CancelHidden
        );
        assert_eq!(
            plan_island_stage(IslandStage::CancelPrepare, false, false),
            IslandStagePlan::Ignore
        );
        assert_eq!(
            plan_island_stage(IslandStage::CancelPrepare, true, true),
            IslandStagePlan::Ignore
        );
        assert_eq!(
            plan_island_stage(IslandStage::Commit, false, true),
            IslandStagePlan::Commit { force_show: true }
        );
        assert_eq!(
            plan_island_stage(IslandStage::Commit, false, false),
            IslandStagePlan::Commit { force_show: true }
        );
        assert_eq!(
            plan_island_stage(IslandStage::Commit, true, false),
            IslandStagePlan::Commit { force_show: false }
        );
    }

    #[test]
    fn 숨은_섬은_같은_키_확대_이벤트에서_다시_보인다() {
        assert_eq!(
            plan_island_stage(IslandStage::Commit, false, false),
            IslandStagePlan::Commit { force_show: true }
        );
        assert_eq!(
            plan_island_stage(IslandStage::Commit, true, false),
            IslandStagePlan::Commit { force_show: false }
        );
    }

    #[test]
    fn force_show_after_prepare_never_skips_show_even_when_key_matches() {
        let active = AtomicBool::new(true);
        let last = Mutex::new(Some(ModeIslandKey {
            variant: "zoom".into(),
            monitor_id: Some(1),
            avoid_rect: None,
        }));
        let show_count = AtomicUsize::new(0);
        let zoom_ev = mode_event("zoom", Some(1), None);

        dispatch_island_placement_with_force(
            &active,
            &last,
            &zoom_ev,
            false,
            || Some(1u32),
            |_placed, _keep_open| {
                show_count.fetch_add(1, Ordering::SeqCst);
            },
        );
        assert_eq!(show_count.load(Ordering::SeqCst), 0);

        dispatch_island_placement_with_force(
            &active,
            &last,
            &zoom_ev,
            true,
            || Some(1u32),
            |_placed, _keep_open| {
                show_count.fetch_add(1, Ordering::SeqCst);
            },
        );
        assert_eq!(show_count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn 접촉_창_그림자에서_마우스를_받지_않는다() {
        let card = [HitBody {
            x: 10.0,
            y: 10.0,
            width: 80.0,
            height: 32.0,
        }];
        for label in [ISLAND_LABEL, CAPTURE_TOAST_LABEL] {
            assert!(hover_hits(contact_label(label), &card, 10.0, 10.0));
            for (x, y) in [(9.0, 20.0), (50.0, 9.0), (90.0, 20.0), (50.0, 42.0)] {
                assert!(
                    !hover_hits(contact_label(label), &card, x, y),
                    "{label} ({x}, {y})"
                );
            }
        }
    }

    #[test]
    fn body_margin_and_mode() {
        let body = [HitBody {
            x: 152.5,
            y: 14.0,
            width: 319.0,
            height: 66.0,
        }];
        for mode in [Mode::Idle, Mode::Recording { started_ms: 1 }] {
            for cursor in [(150.5, 12.0), (300.0, 40.0), (473.5, 82.0)] {
                assert!(receives(mode, &body, Some(cursor)));
            }
            for cursor in [(150.4, 40.0), (300.0, 11.9), (473.6, 40.0), (300.0, 82.1)] {
                assert!(!receives(mode, &body, Some(cursor)), "{cursor:?}");
            }
            assert!(!receives(mode, &[], Some((300.0, 40.0))));
            assert!(!receives(mode, &body, None));
        }
        for mode in [
            Mode::Capture {
                session: 1,
                kind: CaptureKind::Region,
                started_ms: 1,
            },
            Mode::Draw {
                session: 2,
                board: false,
                monitor_id: 0,
                started_ms: 2,
                zoom_linked: false,
            },
            Mode::Draw {
                session: 3,
                board: true,
                monitor_id: 0,
                started_ms: 3,
                zoom_linked: false,
            },
            Mode::LiveZoom {
                session: 4,
                monitor_id: 0,
                started_ms: 4,
            },
        ] {
            assert!(!receives(mode, &body, Some((300.0, 40.0))));
        }
    }

    #[test]
    fn multi_rect_hit_and_json_compat() {
        let single: Option<HitPayload> = serde_json::from_str(r#"{"x":10,"y":20,"width":100,"height":40}"#).unwrap();
        let parsed_single = single.unwrap().into_parsed();
        assert_eq!(parsed_single.rects.len(), 1);
        assert!(!parsed_single.draw_buttons);
        let null_payload: Option<HitPayload> = serde_json::from_str("null").unwrap();
        assert!(null_payload.is_none());
        let multi: Option<HitPayload> = serde_json::from_str(r#"[{"x":24,"y":24,"width":300,"height":38},{"x":40,"y":68,"width":220,"height":180}]"#).unwrap();
        let parsed_multi = multi.unwrap().into_parsed();
        assert_eq!(parsed_multi.rects.len(), 2);
        assert!(!parsed_multi.draw_buttons);
        assert!(receives(Mode::Idle, &parsed_multi.rects, Some((100.0, 40.0))));
        assert!(receives(Mode::Idle, &parsed_multi.rects, Some((120.0, 150.0))));
        assert!(!receives(Mode::Idle, &parsed_multi.rects, Some((350.0, 150.0))));
    }

    #[test]
    fn typed_hit_payload_json_compat() {
        let typed: Option<HitPayload> =
            serde_json::from_str(r#"{"rects":[{"x":310,"y":22,"width":76,"height":32}],"draw_buttons":true}"#).unwrap();
        let parsed = typed.unwrap().into_parsed();
        assert!(parsed.draw_buttons);
        assert_eq!(
            parsed.rects,
            vec![HitBody {
                x: 310.0,
                y: 22.0,
                width: 76.0,
                height: 32.0,
            }]
        );

        let typed_false: Option<HitPayload> =
            serde_json::from_str(r#"{"rects":[{"x":10,"y":10,"width":0,"height":20}]}"#).unwrap();
        let parsed_false = typed_false.unwrap().into_parsed();
        assert!(!parsed_false.draw_buttons);
        assert!(parsed_false.rects.is_empty());
    }

    #[test]
    fn only_changes_reach_window_and_failed_transition_is_retried() {
        let mut applied = false;
        let mut calls = Vec::new();
        for next in [false, true, true, false, false, true] {
            apply_hit_change(&mut applied, next, |ignore| {
                calls.push(ignore);
                Ok::<_, ()>(())
            })
            .unwrap();
        }
        assert_eq!(calls, [false, true, false]);
        assert_eq!(
            apply_hit_change(&mut applied, false, |_| Err("실패")),
            Err("실패")
        );
        assert!(applied);
        apply_hit_change(&mut applied, false, |ignore| {
            assert!(ignore);
            Ok::<_, ()>(())
        })
        .unwrap();
        assert!(!applied);
    }

    #[test]
    fn mixed_scale_and_negative_monitor_origin() {
        let origin = HitOrigin {
            x: -1200.0,
            y: -200.0,
            scale: 1.5,
        };
        assert_eq!(origin.local(-750.0, -140.0), (300.0, 40.0));
    }

    #[test]
    fn island_hit_draw_action_button_receives_click() {
        let btn = [HitBody {
            x: 320.0,
            y: 20.0,
            width: 72.0,
            height: 32.0,
        }];
        for mode in [
            Mode::Draw {
                session: 1,
                board: false,
                monitor_id: 0,
                started_ms: 1,
                zoom_linked: false,
            },
            Mode::Draw {
                session: 2,
                board: true,
                monitor_id: 0,
                started_ms: 2,
                zoom_linked: false,
            },
        ] {
            assert!(!receives_next(
                true,
                mode,
                false,
                &btn,
                Some((350.0, 35.0)),
                false,
                false
            ));

            for _ in 0..10 {
                assert!(receives_next(
                    true,
                    mode,
                    true,
                    &btn,
                    Some((350.0, 35.0)),
                    false,
                    false
                ));
                assert!(receives_next(
                    true,
                    mode,
                    true,
                    &btn,
                    Some((350.0, 35.0)),
                    true,
                    true
                ));
            }
            assert!(!receives_next(
                true,
                mode,
                true,
                &btn,
                Some((200.0, 35.0)),
                false,
                false
            ));
            assert!(!receives_next(
                true,
                mode,
                true,
                &btn,
                Some((350.0, 35.0)),
                true,
                false
            ));
            assert!(receives_next(
                true,
                mode,
                true,
                &btn,
                Some((350.0, 35.0)),
                false,
                false
            ));
            assert!(!receives_next(
                true,
                mode,
                true,
                &[],
                Some((350.0, 35.0)),
                false,
                false
            ));
        }
    }

    #[test]
    fn single_hit_worker_poll_interval() {
        let draw_mode = Mode::Draw {
            session: 1,
            board: false,
            monitor_id: 0,
            started_ms: 1,
            zoom_linked: false,
        };
        assert_eq!(next_poll_interval(Mode::Idle, []), None);
        assert_eq!(
            next_poll_interval(
                Mode::Idle,
                [
                    PollTarget { has_placement: false, has_bodies: true, draw_buttons: false },
                    PollTarget { has_placement: false, has_bodies: true, draw_buttons: false },
                    PollTarget { has_placement: false, has_bodies: true, draw_buttons: false },
                ]
            ),
            None
        );
        assert_eq!(
            next_poll_interval(
                draw_mode,
                [PollTarget { has_placement: true, has_bodies: true, draw_buttons: false }]
            ),
            None
        );
        assert_eq!(
            next_poll_interval(
                draw_mode,
                [PollTarget { has_placement: true, has_bodies: true, draw_buttons: true }]
            ),
            Some(Duration::from_millis(33))
        );
        assert_eq!(
            next_poll_interval(
                Mode::Idle,
                [
                    PollTarget { has_placement: false, has_bodies: false, draw_buttons: false },
                    PollTarget { has_placement: true, has_bodies: true, draw_buttons: false },
                    PollTarget { has_placement: false, has_bodies: true, draw_buttons: false },
                ]
            ),
            Some(Duration::from_millis(33))
        );
    }

    #[test]
    fn draw_island_buttons_and_drag_passthrough() {
        let mode = Mode::Draw {
            session: 7,
            board: false,
            monitor_id: 0,
            started_ms: 100,
            zoom_linked: false,
        };
        let btn = [HitBody {
            x: 340.0,
            y: 24.0,
            width: 80.0,
            height: 30.0,
        }];
        let mut receiving = false;
        for step in 0..10 {
            let x = 330.0 + f64::from(step) * 8.0;
            receiving = receives_next(true, mode, true, &btn, Some((x, 38.0)), true, receiving);
            assert!(!receiving, "끌기 중 step={step}에서 포인터 통과가 끊기면 안 된다");
        }
        let mut clicked = 0;
        for _ in 0..10 {
            let hovered = receives_next(true, mode, true, &btn, Some((380.0, 38.0)), false, false);
            let down = receives_next(true, mode, true, &btn, Some((380.0, 38.0)), true, hovered);
            if hovered && down {
                clicked += 1;
            }
        }
        assert_eq!(clicked, 10);
        for step in 0..10 {
            let x = 100.0 + f64::from(step) * 20.0;
            assert!(!receives_next(
                true,
                mode,
                true,
                &btn,
                Some((x, 38.0)),
                false,
                false
            ));
        }
    }
}
