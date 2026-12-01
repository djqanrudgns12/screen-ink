//! 설정 창(`ink-settings`) 배치 영속화 및 멀티모니터·혼합 DPI 안전 복구 규칙.
//!
//! - 저장 섹션: `settings.json` 내 독립 섹션 `sections["window"].data` (`version: 1`).
//! - 일반(비최대화) 상태의 논리 클라이언트 크기와 모니터 작업 영역 기준 외곽 논리 오프셋을 기록한다.
//! - `(0, 0)`과 주 모니터 왼쪽·위의 음수 좌표는 모두 유효한 위치다.

use crate::geometry::{Monitor, MonitorLayout, PhysPoint, PhysRect};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const WINDOW_LAYOUT_VERSION: u32 = 1;
pub const DEFAULT_WIDTH: f64 = 980.0;
pub const DEFAULT_HEIGHT: f64 = 680.0;
pub const MIN_WIDTH: f64 = 560.0;
pub const MIN_HEIGHT: f64 = 440.0;
pub const ABS_MIN_DIM: f64 = 1.0;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorHint {
    pub id: u32,
    pub work_x_phys: i32,
    pub work_y_phys: i32,
    pub work_w_phys: i32,
    pub work_h_phys: i32,
    pub scale_milli: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsWindowLayout {
    pub width: f64,
    pub height: f64,
    pub offset_x: f64,
    pub offset_y: f64,
    #[serde(default)]
    pub maximized: bool,
    #[serde(default)]
    pub monitor: Option<MonitorHint>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowSection {
    pub version: u32,
    #[serde(default)]
    pub settings: Option<SettingsWindowLayout>,
}

impl Default for WindowSection {
    fn default() -> Self {
        Self { version: WINDOW_LAYOUT_VERSION, settings: None }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedPlacement {
    pub inner_w_logical: f64,
    pub inner_h_logical: f64,
    pub min_w_logical: f64,
    pub min_h_logical: f64,
    pub outer_pos_phys: PhysPoint,
    pub outer_rect_phys: PhysRect,
    pub maximized: bool,
    pub centered_fallback: bool,
    pub monitor_scale: f64,
}

fn sanitize_scale(scale: f64) -> f64 {
    if scale.is_finite() && scale > 0.25 && scale <= 8.0 {
        scale
    } else {
        1.0
    }
}

/// 대상 모니터 작업 영역이 통상 최소 크기(`560×440`)보다 작을 때는 그 화면의 가용 크기까지 하한을 낮춘다.
pub fn effective_min_size(work: PhysRect, scale: f64) -> (f64, f64) {
    let s = sanitize_scale(scale);
    let avail_w = (work.w.max(0) as f64 / s).floor();
    let avail_h = (work.h.max(0) as f64 / s).floor();
    let min_w = if avail_w > 0.0 { MIN_WIDTH.min(avail_w).max(ABS_MIN_DIM) } else { ABS_MIN_DIM };
    let min_h = if avail_h > 0.0 { MIN_HEIGHT.min(avail_h).max(ABS_MIN_DIM) } else { ABS_MIN_DIM };
    (min_w, min_h)
}

pub fn monitor_hint(m: &Monitor) -> MonitorHint {
    MonitorHint {
        id: m.id,
        work_x_phys: m.work.x,
        work_y_phys: m.work.y,
        work_w_phys: m.work.w,
        work_h_phys: m.work.h,
        scale_milli: (sanitize_scale(m.scale) * 1000.0).round() as u32,
    }
}

/// 복합 단서(물리 `work`, `scale_milli`, 동률 시 `id`)로 저장된 모니터를 찾는다.
/// 열거 번호(`id`) 단독 일치는 모니터 분리/재번호 시 오인하므로 허용하지 않는다.
pub fn match_monitor<'a>(hint: &MonitorHint, monitors: &'a MonitorLayout) -> Option<&'a Monitor> {
    let same_work_and_scale: Vec<&Monitor> = monitors
        .monitors
        .iter()
        .filter(|m| {
            let sm = (sanitize_scale(m.scale) * 1000.0).round() as u32;
            m.work.x == hint.work_x_phys
                && m.work.y == hint.work_y_phys
                && m.work.w == hint.work_w_phys
                && m.work.h == hint.work_h_phys
                && sm.abs_diff(hint.scale_milli) <= 50
        })
        .collect();
    if same_work_and_scale.len() == 1 {
        return Some(same_work_and_scale[0]);
    }
    if same_work_and_scale.len() > 1 {
        let tie: Vec<&Monitor> = same_work_and_scale.iter().copied().filter(|m| m.id == hint.id).collect();
        if tie.len() == 1 {
            return Some(tie[0]);
        }
        return None;
    }

    let same_work: Vec<&Monitor> = monitors
        .monitors
        .iter()
        .filter(|m| {
            m.work.x == hint.work_x_phys
                && m.work.y == hint.work_y_phys
                && m.work.w == hint.work_w_phys
                && m.work.h == hint.work_h_phys
        })
        .collect();
    if same_work.len() == 1 {
        return Some(same_work[0]);
    }
    if same_work.len() > 1 {
        let tie: Vec<&Monitor> = same_work.iter().copied().filter(|m| m.id == hint.id).collect();
        if tie.len() == 1 {
            return Some(tie[0]);
        }
        return None;
    }

    // 작업 표시줄 크기 조정 등으로 work 크기만 경미하게 달라진 경우(원점·id·배율 일치, 1개만 매칭)
    let near_work: Vec<&Monitor> = monitors
        .monitors
        .iter()
        .filter(|m| {
            let sm = (sanitize_scale(m.scale) * 1000.0).round() as u32;
            m.id == hint.id
                && m.work.x == hint.work_x_phys
                && m.work.y == hint.work_y_phys
                && sm.abs_diff(hint.scale_milli) <= 50
                && m.work.w.abs_diff(hint.work_w_phys) <= 160
                && m.work.h.abs_diff(hint.work_h_phys) <= 160
        })
        .collect();
    if near_work.len() == 1 {
        return Some(near_work[0]);
    }

    None
}

/// 현재 창 사각형에서 저장용 배치를 만든다. 최대화 상태에서는 직전 일반 프레임을 보존한다.
/// - `window_scale`: 창 자체 DPI 배율(`w.scale_factor()`) — 클라이언트 크기(`inner_size_phys`) 환산에 사용.
/// - `mon.scale`: 창 중심 모니터 배율 — 작업 영역 기준 외곽 오프셋(`offset_x`/`offset_y`) 환산에 사용.
pub fn capture_layout(
    outer_pos: PhysPoint,
    inner_size_phys: (u32, u32),
    outer_size_phys: (u32, u32),
    window_scale: f64,
    maximized: bool,
    monitors: &MonitorLayout,
    prev_normal: Option<&SettingsWindowLayout>,
) -> Option<SettingsWindowLayout> {
    if maximized {
        if let Some(prev) = prev_normal {
            return Some(SettingsWindowLayout { maximized: true, ..prev.clone() });
        }
        let center = PhysPoint {
            x: outer_pos.x.saturating_add((outer_size_phys.0 / 2) as i32),
            y: outer_pos.y.saturating_add((outer_size_phys.1 / 2) as i32),
        };
        let mon = monitors.nearest(center).or_else(|| monitors.primary())?;
        let s = sanitize_scale(mon.scale);
        let (min_w, min_h) = effective_min_size(mon.work, s);
        let avail_w = (mon.work.w.max(1) as f64 / s).floor().max(min_w);
        let avail_h = (mon.work.h.max(1) as f64 / s).floor().max(min_h);
        let w = DEFAULT_WIDTH.clamp(min_w, avail_w);
        let h = DEFAULT_HEIGHT.clamp(min_h, avail_h);
        let ox = (((mon.work.w as f64 / s) - w).max(0.0) / 2.0).round();
        let oy = (((mon.work.h as f64 / s) - h).max(0.0) / 2.0).round();
        return Some(SettingsWindowLayout {
            width: w,
            height: h,
            offset_x: ox,
            offset_y: oy,
            maximized: true,
            monitor: Some(monitor_hint(mon)),
        });
    }
    if inner_size_phys.0 == 0 || inner_size_phys.1 == 0 || outer_size_phys.0 == 0 || outer_size_phys.1 == 0 {
        return None;
    }

    let center = PhysPoint {
        x: outer_pos.x.saturating_add((outer_size_phys.0 / 2) as i32),
        y: outer_pos.y.saturating_add((outer_size_phys.1 / 2) as i32),
    };
    let mon = monitors.nearest(center).or_else(|| monitors.primary())?;
    let win_s = sanitize_scale(window_scale);
    let mon_s = sanitize_scale(mon.scale);
    let width = (inner_size_phys.0 as f64 / win_s).round();
    let height = (inner_size_phys.1 as f64 / win_s).round();
    if !width.is_finite() || !height.is_finite() || width < ABS_MIN_DIM || height < ABS_MIN_DIM {
        return None;
    }
    let offset_x = ((outer_pos.x - mon.work.x) as f64 / mon_s).round();
    let offset_y = ((outer_pos.y - mon.work.y) as f64 / mon_s).round();
    if !offset_x.is_finite() || !offset_y.is_finite() {
        return None;
    }

    Some(SettingsWindowLayout {
        width,
        height,
        offset_x,
        offset_y,
        maximized: false,
        monitor: Some(monitor_hint(mon)),
    })
}

fn default_work_and_scale(monitors: &MonitorLayout) -> (PhysRect, f64) {
    if let Some(m) = monitors.primary() {
        return (m.work, sanitize_scale(m.scale));
    }
    (PhysRect::new(0, 0, 1920, 1080), 1.0)
}

/// 저장된 배치와 현재 모니터 구성을 바탕으로 실제 생성/복원 좌표·크기를 계산한다.
pub fn resolve_placement(
    saved: Option<&SettingsWindowLayout>,
    monitors: &MonitorLayout,
    frame_insets_phys: (i32, i32),
) -> ResolvedPlacement {
    let valid_saved = saved.filter(|l| {
        l.width.is_finite() && l.height.is_finite() && l.width >= ABS_MIN_DIM && l.height >= ABS_MIN_DIM
    });

    let matched_monitor = valid_saved.and_then(|l| l.monitor.as_ref()).and_then(|h| match_monitor(h, monitors));

    let (work, s, centered_fallback) = match matched_monitor {
        Some(m) => (m.work, sanitize_scale(m.scale), false),
        None => {
            let (w, sc) = default_work_and_scale(monitors);
            (w, sc, true)
        }
    };

    let (min_w, min_h) = effective_min_size(work, s);
    let inset_w = frame_insets_phys.0.max(0);
    let inset_h = frame_insets_phys.1.max(0);
    let avail_inner_w = ((work.w - inset_w).max(1) as f64 / s).floor().clamp(ABS_MIN_DIM, work.w.max(1) as f64);
    let avail_inner_h = ((work.h - inset_h).max(1) as f64 / s).floor().clamp(ABS_MIN_DIM, work.h.max(1) as f64);
    let min_w = min_w.min(avail_inner_w);
    let min_h = min_h.min(avail_inner_h);

    let raw_w = valid_saved.map_or(DEFAULT_WIDTH, |l| l.width);
    let raw_h = valid_saved.map_or(DEFAULT_HEIGHT, |l| l.height);
    let inner_w_logical = raw_w.clamp(min_w, avail_inner_w);
    let inner_h_logical = raw_h.clamp(min_h, avail_inner_h);

    let outer_w_phys = ((inner_w_logical * s).round() as i32 + inset_w).clamp(1, work.w.max(1));
    let outer_h_phys = ((inner_h_logical * s).round() as i32 + inset_h).clamp(1, work.h.max(1));

    let (outer_x, outer_y) = match (centered_fallback, valid_saved) {
        (false, Some(l)) if l.offset_x.is_finite() && l.offset_y.is_finite() => {
            let raw_x = work.x.saturating_add((l.offset_x * s).round() as i32);
            let raw_y = work.y.saturating_add((l.offset_y * s).round() as i32);
            let max_x = work.right().saturating_sub(outer_w_phys).max(work.x);
            let max_y = work.bottom().saturating_sub(outer_h_phys).max(work.y);
            (raw_x.clamp(work.x, max_x), raw_y.clamp(work.y, max_y))
        }
        _ => (
            work.x + ((work.w - outer_w_phys).max(0) / 2),
            work.y + ((work.h - outer_h_phys).max(0) / 2),
        ),
    };

    let outer_pos_phys = PhysPoint { x: outer_x, y: outer_y };
    let outer_rect_phys = PhysRect::new(outer_x, outer_y, outer_w_phys, outer_h_phys);
    let maximized = valid_saved.is_some_and(|l| l.maximized);

    ResolvedPlacement {
        inner_w_logical,
        inner_h_logical,
        min_w_logical: min_w,
        min_h_logical: min_h,
        outer_pos_phys,
        outer_rect_phys,
        maximized,
        centered_fallback,
        monitor_scale: s,
    }
}

fn is_window_safely_visible(outer: PhysRect, m: &Monitor) -> bool {
    let s = sanitize_scale(m.scale);
    if outer.w > m.work.w || outer.h > m.work.h {
        return false;
    }
    let title_h = (48.0 * s).round() as i32;
    let title_band = PhysRect::new(outer.x, outer.y, outer.w, outer.h.min(title_h.max(24)));
    let min_visible_w = outer.w.min((160.0 * s).round() as i32);
    let min_visible_h = title_band.h.min((24.0 * s).round() as i32);
    let title_ok = m
        .work
        .intersect(&title_band)
        .is_some_and(|hit| hit.w >= min_visible_w && hit.h >= min_visible_h);
    if !title_ok {
        return false;
    }
    let ctrl_w = outer.w.min((96.0 * s).round() as i32);
    let ctrl_h = title_band.h.min((40.0 * s).round() as i32);
    let controls_box = PhysRect::new(outer.right() - ctrl_w, outer.y, ctrl_w, ctrl_h);
    m.work
        .intersect(&controls_box)
        .is_some_and(|hit| hit.w >= ctrl_w && hit.h >= ctrl_h)
}

/// 디스플레이 변경 시 창 크기와 상단 닫기·최대화 버튼 가시성을 점검하고, 화면 밖이거나 작업영역을 넘치면 클램프/복구 사각형을 반환한다.
pub fn ensure_visible_on_display_change(
    current_outer: PhysRect,
    monitors: &MonitorLayout,
    frame_insets_phys: (i32, i32),
) -> Option<PhysRect> {
    if current_outer.is_empty() {
        return None;
    }
    if monitors.monitors.iter().any(|m| is_window_safely_visible(current_outer, m)) {
        return None;
    }

    let overlapping = monitors
        .monitors
        .iter()
        .filter_map(|m| {
            m.work
                .intersect(&current_outer)
                .map(|hit| (m, (hit.w as i64) * (hit.h as i64)))
        })
        .max_by_key(|(_, area)| *area)
        .map(|(m, _)| m);

    let (target_mon, was_disjoint) = match overlapping {
        Some(m) => (Some(m), false),
        None => (monitors.primary().or_else(|| monitors.monitors.first()), true),
    };
    let (work, s) = match target_mon {
        Some(m) => (m.work, sanitize_scale(m.scale)),
        None => default_work_and_scale(monitors),
    };

    let (min_w, min_h) = effective_min_size(work, s);
    let inset_w = frame_insets_phys.0.max(0);
    let inset_h = frame_insets_phys.1.max(0);
    let min_outer_w = ((min_w * s).round() as i32 + inset_w).clamp(1, work.w.max(1));
    let min_outer_h = ((min_h * s).round() as i32 + inset_h).clamp(1, work.h.max(1));
    let next_w = current_outer.w.clamp(min_outer_w, work.w.max(min_outer_w));
    let next_h = current_outer.h.clamp(min_outer_h, work.h.max(min_outer_h));

    let (next_x, next_y) = if was_disjoint {
        (
            work.x + ((work.w - next_w).max(0) / 2),
            work.y + ((work.h - next_h).max(0) / 2),
        )
    } else {
        let max_x = work.right().saturating_sub(next_w).max(work.x);
        let max_y = work.bottom().saturating_sub(next_h).max(work.y);
        (current_outer.x.clamp(work.x, max_x), current_outer.y.clamp(work.y, max_y))
    };

    Some(PhysRect::new(next_x, next_y, next_w, next_h))
}

/// `settings.json`의 `/sections/window/data`를 관용적으로 읽는다. 손상·미래 버전은 기본값으로 복구.
pub fn parse_window_section(file: Option<&Value>) -> WindowSection {
    let Some(data) = file.and_then(|f| f.pointer("/sections/window/data")) else {
        return WindowSection::default();
    };
    let Ok(mut sec) = serde_json::from_value::<WindowSection>(data.clone()) else {
        return WindowSection::default();
    };
    if sec.version != WINDOW_LAYOUT_VERSION {
        return WindowSection::default();
    }
    if let Some(ref s) = sec.settings {
        if !s.width.is_finite()
            || !s.height.is_finite()
            || !s.offset_x.is_finite()
            || !s.offset_y.is_finite()
            || s.width < ABS_MIN_DIM
            || s.height < ABS_MIN_DIM
        {
            sec.settings = None;
        }
    }
    sec
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn dual_mixed_layout() -> MonitorLayout {
        MonitorLayout::new(vec![
            Monitor {
                id: 1,
                bounds: PhysRect::new(-1920, -120, 1920, 1080),
                work: PhysRect::new(-1920, -120, 1920, 1040),
                scale: 1.0,
                primary: false,
            },
            Monitor {
                id: 2,
                bounds: PhysRect::new(0, 0, 3840, 2160),
                work: PhysRect::new(0, 0, 3840, 2088),
                scale: 1.5,
                primary: true,
            },
        ])
    }

    #[test]
    fn 저장값이_없으면_980x680_주모니터_중앙과_통상_최소_560x440() {
        let layout = dual_mixed_layout();
        let resolved = resolve_placement(None, &layout, (0, 0));
        assert!(resolved.centered_fallback);
        assert_eq!(resolved.inner_w_logical, 980.0);
        assert_eq!(resolved.inner_h_logical, 680.0);
        assert_eq!(resolved.min_w_logical, 560.0);
        assert_eq!(resolved.min_h_logical, 440.0);
        assert!(!resolved.maximized);
        assert_eq!(resolved.outer_pos_phys, PhysPoint { x: (3840 - 1470) / 2, y: (2088 - 1020) / 2 });
    }

    #[test]
    fn 음수_좌표_보조모니터와_영점_오프셋을_혼합_dpi에서_왕복_복원한다() {
        let layout = dual_mixed_layout();
        // 왼쪽 보조 모니터(100%, -1920, -120)의 작업영역 좌상단 (0, 0) 오프셋
        let saved_zero = capture_layout(
            PhysPoint { x: -1920, y: -120 },
            (720, 500),
            (720, 500),
            1.0,
            false,
            &layout,
            None,
        )
        .unwrap();
        assert_eq!(saved_zero.offset_x, 0.0);
        assert_eq!(saved_zero.offset_y, 0.0);

        let r1 = resolve_placement(Some(&saved_zero), &layout, (0, 0));
        assert!(!r1.centered_fallback);
        assert_eq!(r1.outer_pos_phys, PhysPoint { x: -1920, y: -120 });
        assert_eq!(r1.inner_w_logical, 720.0);
        assert_eq!(r1.inner_h_logical, 500.0);

        // 150% 주 모니터에서 임의 위치 왕복
        let saved_hi = capture_layout(
            PhysPoint { x: 300, y: 150 },
            (1200, 810),
            (1200, 810),
            1.5,
            false,
            &layout,
            None,
        )
        .unwrap();
        let r2 = resolve_placement(Some(&saved_hi), &layout, (0, 0));
        assert!(!r2.centered_fallback);
        assert_eq!(r2.inner_w_logical, 800.0);
        assert_eq!(r2.inner_h_logical, 540.0);
        assert_eq!(r2.outer_pos_phys, PhysPoint { x: 300, y: 150 });
    }

    #[test]
    fn 최대화와_최소화는_직전_일반_프레임을_덮어쓰지_않는다() {
        let layout = dual_mixed_layout();
        let normal = capture_layout(
            PhysPoint { x: 150, y: 90 },
            (1080, 750),
            (1080, 750),
            1.5,
            false,
            &layout,
            None,
        )
        .unwrap();

        let max = capture_layout(
            PhysPoint { x: 0, y: 0 },
            (3840, 2088),
            (3840, 2088),
            1.5,
            true,
            &layout,
            Some(&normal),
        )
        .unwrap();
        assert!(max.maximized);
        assert_eq!(max.width, normal.width);
        assert_eq!(max.height, normal.height);
        assert_eq!(max.offset_x, normal.offset_x);
        assert_eq!(max.offset_y, normal.offset_y);

        // 최소화(0x0)는 무시
        assert!(capture_layout(PhysPoint { x: 0, y: 0 }, (0, 0), (0, 0), 1.5, false, &layout, Some(&normal)).is_none());

        // 최초 실행 직후 직전 프레임 없이 바로 최대화해도 기본 980x680 일반 프레임과 함께 최대화가 기록된다
        let first_max = capture_layout(
            PhysPoint { x: 0, y: 0 },
            (3840, 2088),
            (3840, 2088),
            1.5,
            true,
            &layout,
            None,
        )
        .unwrap();
        assert!(first_max.maximized);
        assert_eq!(first_max.width, 980.0);
        assert_eq!(first_max.height, 680.0);
    }

    #[test]
    fn 분리된_모니터는_주모니터_중앙으로_복구하고_저해상도_작업영역은_최소크기를_낮춘다() {
        let only_small_primary = MonitorLayout::new(vec![Monitor {
            id: 2,
            bounds: PhysRect::new(0, 0, 1280, 720),
            work: PhysRect::new(0, 0, 1280, 680),
            scale: 2.5, // 논리 512 × 272
            primary: true,
        }]);
        let missing_mon_saved = SettingsWindowLayout {
            width: 900.0,
            height: 600.0,
            offset_x: 100.0,
            offset_y: 100.0,
            maximized: false,
            monitor: Some(MonitorHint {
                id: 99,
                work_x_phys: 5000,
                work_y_phys: 0,
                work_w_phys: 1920,
                work_h_phys: 1040,
                scale_milli: 1000,
            }),
        };
        let resolved = resolve_placement(Some(&missing_mon_saved), &only_small_primary, (0, 0));
        assert!(resolved.centered_fallback);
        assert_eq!(resolved.min_w_logical, 512.0);
        assert_eq!(resolved.min_h_logical, 272.0);
        assert_eq!(resolved.inner_w_logical, 512.0);
        assert_eq!(resolved.inner_h_logical, 272.0);
    }

    #[test]
    fn 보조_모니터_분리_뒤_열거_id가_0으로_재사용돼도_주모니터를_오인하지_않는다() {
        let only_primary = MonitorLayout::new(vec![Monitor {
            id: 0, // 분리 전 보조 모니터가 0이었으나 분리 후 주 모니터가 0이 된 상황
            bounds: PhysRect::new(0, 0, 3840, 2160),
            work: PhysRect::new(0, 0, 3840, 2088),
            scale: 1.5,
            primary: true,
        }]);
        let saved_on_detached_aux = SettingsWindowLayout {
            width: 800.0,
            height: 540.0,
            offset_x: 20.0,
            offset_y: 20.0,
            maximized: false,
            monitor: Some(MonitorHint {
                id: 0,
                work_x_phys: -1920,
                work_y_phys: -120,
                work_w_phys: 1920,
                work_h_phys: 1040,
                scale_milli: 1000,
            }),
        };
        let resolved = resolve_placement(Some(&saved_on_detached_aux), &only_primary, (0, 0));
        assert!(resolved.centered_fallback);
        assert_eq!(resolved.outer_pos_phys, PhysPoint { x: (3840 - 1200) / 2, y: (2088 - 810) / 2 });
    }

    #[test]
    fn 혼합_dpi_경계에서도_클라이언트_크기는_창_배율로_오프셋은_모니터_배율로_계산한다() {
        let layout = dual_mixed_layout();
        // 창 중심(-325)은 보조 모니터(scale 1.0, x=-1920) 쪽이지만 창 자체 DPI는 1.5인 경계 순간
        let captured = capture_layout(
            PhysPoint { x: -1000, y: 100 },
            (1350, 900),
            (1350, 900),
            1.5,
            false,
            &layout,
            None,
        )
        .unwrap();
        assert_eq!(captured.width, 900.0);
        assert_eq!(captured.height, 600.0);
        assert_eq!(captured.offset_x, 920.0);
    }

    #[test]
    fn 디스플레이_변경으로_화면밖_또는_작업영역_초과면_크기와_위치를_함께_복구한다() {
        let single = MonitorLayout::new(vec![Monitor {
            id: 1,
            bounds: PhysRect::new(0, 0, 1920, 1080),
            work: PhysRect::new(0, 0, 1920, 1040),
            scale: 1.0,
            primary: true,
        }]);
        assert!(ensure_visible_on_display_change(PhysRect::new(100, 100, 900, 600), &single, (0, 0)).is_none());
        let moved = ensure_visible_on_display_change(PhysRect::new(2400, 100, 900, 600), &single, (0, 0));
        assert_eq!(moved, Some(PhysRect::new((1920 - 900) / 2, (1040 - 600) / 2, 900, 600)));

        // 우상단 닫기·최대화 버튼만 화면 우측 밖으로 벗어난 경우 클램프 복구
        let clipped_right = ensure_visible_on_display_change(PhysRect::new(1500, 100, 900, 600), &single, (0, 0)).unwrap();
        assert_eq!(clipped_right.right(), 1920);
        assert_eq!(clipped_right.w, 900);

        // 작은 작업영역(1024x768)보다 큰 창(1600x900)이면 크기도 함께 축소한다
        let small = MonitorLayout::new(vec![Monitor {
            id: 1,
            bounds: PhysRect::new(0, 0, 1024, 768),
            work: PhysRect::new(0, 0, 1024, 728),
            scale: 1.0,
            primary: true,
        }]);
        let shrunk = ensure_visible_on_display_change(PhysRect::new(50, 50, 1600, 900), &small, (0, 0)).unwrap();
        assert!(shrunk.w <= 1024 && shrunk.h <= 728);
        assert!(shrunk.right() <= 1024 && shrunk.bottom() <= 728);
    }

    #[test]
    fn 초소형_180x160_작업영역에서도_최소크기는_가용_영역을_넘지_않는다() {
        let tiny = MonitorLayout::new(vec![Monitor {
            id: 1,
            bounds: PhysRect::new(0, 0, 180, 160),
            work: PhysRect::new(0, 0, 180, 160),
            scale: 1.0,
            primary: true,
        }]);
        let (min_w, min_h) = effective_min_size(tiny.monitors[0].work, 1.0);
        assert_eq!((min_w, min_h), (180.0, 160.0));
        let r = resolve_placement(None, &tiny, (0, 0));
        assert!(r.inner_w_logical <= 180.0 && r.inner_h_logical <= 160.0);
    }

    #[test]
    fn 손상되거나_미래버전인_window_섹션은_기본값으로_폴백한다() {
        let bad = json!({ "sections": { "window": { "data": { "version": 99, "settings": { "width": 800 } } } } });
        assert_eq!(parse_window_section(Some(&bad)), WindowSection::default());

        let zero_dim = json!({ "sections": { "window": { "data": { "version": 1, "settings": { "width": 0.0, "height": 600.0, "offsetX": 0.0, "offsetY": 0.0 } } } } });
        assert_eq!(parse_window_section(Some(&zero_dim)).settings, None);
    }
}
