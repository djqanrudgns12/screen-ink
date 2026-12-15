//! 창 끌어 옮기기·크기 바꾸기의 OS 비의존 규칙: 진행 상태(세대)·틱 판정·자석 스냅과 클램프 기하.
//!
//! 어댑터는 커서·단추·창 사각형을 읽어 넘기고, 여기서 정한 자리로 창을 옮기기만 한다.
//! 좌표계는 한 끌기 안에서 하나만 쓴다(맥: CG 전역 포인트, Windows: 물리 px).

use std::time::Duration;

/// 틱 간격(약 120 Hz — ProMotion 화면에서도 커서를 바로 따라간다).
pub const TICK: Duration = Duration::from_millis(8);
/// 단추 상태를 끝내 못 읽거나 움직임이 없을 때도 끌기가 끝나도록 하는 안전 상한.
pub const MAX_DRAG: Duration = Duration::from_secs(30);
/// 혼합 DPI 모니터 경계에서 배율 전환을 미루는 폭(물리 px).
pub const DPI_HYSTERESIS_PX: i32 = 10;
/// 끌기를 끝낼 때 화면 가장자리·다른 창에 붙는 거리(논리 px).
pub const SNAP_THRESHOLD_LOGICAL: f64 = 12.0;

/// 핀 끌어 옮기기: 전역 커서를 읽어 창 왼쪽 위를 직접 옮기는 끌기의 진행 상태와 틱 판정.
pub mod pin {
    use super::MAX_DRAG;
    use crate::pin::PinDragAnchor;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, Mutex, MutexGuard};
    use std::time::Instant;

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct DragSession {
        pub gen: u64,
        pub anchor: PinDragAnchor,
        pub last: Option<(f64, f64)>,
        pub started: Instant,
    }

    /// 핀별 끌기 진행 상태(핀 저장소가 들고 있어 핀이 닫히면 같이 끝난다).
    #[derive(Clone, Default)]
    pub struct PinDragSessions {
        inner: Arc<Mutex<HashMap<u64, DragSession>>>,
        next_gen: Arc<AtomicU64>,
    }

    impl PinDragSessions {
        fn lock(&self) -> MutexGuard<'_, HashMap<u64, DragSession>> {
            self.inner.lock().unwrap_or_else(|e| e.into_inner())
        }

        /// 새 끌기를 연다(같은 핀의 이전 끌기는 대체). 돌려주는 세대로 늦게 도착한 틱을 걸러낸다.
        pub fn begin(&self, id: u64, anchor: PinDragAnchor, now: Instant) -> u64 {
            let gen = self.next_gen.fetch_add(1, Ordering::SeqCst) + 1;
            self.lock().insert(
                id,
                DragSession {
                    gen,
                    anchor,
                    last: None,
                    started: now,
                },
            );
            gen
        }

        pub fn get(&self, id: u64, gen: u64) -> Option<DragSession> {
            self.lock().get(&id).copied().filter(|s| s.gen == gen)
        }

        /// 새 원점이 지난 틱과 다를 때만 기록하고 true(같은 자리면 창을 다시 옮기지 않는다).
        pub fn advance(&self, id: u64, gen: u64, origin: (f64, f64)) -> bool {
            let mut g = self.lock();
            let Some(s) = g.get_mut(&id).filter(|s| s.gen == gen) else { return false };
            let same = s.last.is_some_and(|l| (l.0 - origin.0).abs() < 0.01 && (l.1 - origin.1).abs() < 0.01);
            if same {
                return false;
            }
            s.last = Some(origin);
            true
        }

        /// 끌기를 끝낸다. `gen`이 있으면 그 세대일 때만. 실제로 끝냈으면 true.
        pub fn finish(&self, id: u64, gen: Option<u64>) -> bool {
            let mut g = self.lock();
            let matches = match (g.get(&id), gen) {
                (Some(_), None) => true,
                (Some(s), Some(want)) => s.gen == want,
                (None, _) => false,
            };
            if matches {
                g.remove(&id);
                true
            } else {
                false
            }
        }

        pub fn is_dragging(&self, id: u64) -> bool {
            self.lock().contains_key(&id)
        }
    }

    /// 틱 하나에서 할 일.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub enum DragTick {
        Follow,
        End,
    }

    /// 주 단추(실제 OS 버튼 상태)가 떼어졌거나 안전 상한(30초)을 넘으면 끝, 아니면 커서를 따라간다.
    /// 버튼을 누른 채 잠시 멈춰도 끌기를 끊지 않는다.
    pub fn decide(session: &DragSession, button_down: bool, now: Instant) -> DragTick {
        if !button_down || now.saturating_duration_since(session.started) >= MAX_DRAG {
            DragTick::End
        } else {
            DragTick::Follow
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::time::Duration;

        fn anchor() -> PinDragAnchor {
            PinDragAnchor { origin: (10.0, 20.0), size: (100.0, 50.0), cursor: (30.0, 40.0) }
        }

        #[test]
        fn 끌기_세대가_늦은_틱과_이전_끌기를_걸러낸다() {
            let s = PinDragSessions::default();
            let t0 = Instant::now();
            let g1 = s.begin(7, anchor(), t0);
            assert!(s.is_dragging(7));
            assert!(s.get(7, g1).is_some());
            // 같은 핀을 다시 잡으면 이전 세대의 틱·끝내기는 무시된다
            let g2 = s.begin(7, anchor(), t0);
            assert_ne!(g1, g2);
            assert!(s.get(7, g1).is_none());
            assert!(!s.advance(7, g1, (1.0, 1.0)));
            assert!(!s.finish(7, Some(g1)));
            assert!(s.is_dragging(7));
            // 같은 자리는 다시 옮기지 않는다
            assert!(s.advance(7, g2, (5.0, 6.0)));
            assert!(!s.advance(7, g2, (5.0, 6.0)));
            assert!(s.advance(7, g2, (5.5, 6.0)));
            // 화면 pointerup(dragEnd)은 세대 없이 끝낸다
            assert!(s.finish(7, None));
            assert!(!s.is_dragging(7));
            assert!(!s.finish(7, None));
        }

        #[test]
        fn 단추를_떼거나_상한을_넘으면_끝난다() {
            let t0 = Instant::now();
            let session = DragSession { gen: 1, anchor: anchor(), last: None, started: t0 };
            assert_eq!(decide(&session, true, t0 + Duration::from_millis(16)), DragTick::Follow);
            assert_eq!(decide(&session, false, t0 + Duration::from_millis(16)), DragTick::End);
            assert_eq!(decide(&session, true, t0 + MAX_DRAG), DragTick::End);
            // 시계가 뒤로 가도(시작보다 이른 now) 끝으로 오판하지 않는다
            let later = DragSession { started: t0 + Duration::from_secs(5), ..session };
            assert_eq!(decide(&later, true, t0), DragTick::Follow);
        }

        #[test]
        fn 버튼을_누른채_2초이상_정지해도_끌기를_끊지않고_떼어짐과_30초상한만_끝낸다() {
            assert_eq!(MAX_DRAG, Duration::from_secs(30));
            let t0 = Instant::now();
            let session = DragSession { gen: 1, anchor: anchor(), last: None, started: t0 };
            assert_eq!(decide(&session, true, t0 + Duration::from_secs(2)), DragTick::Follow);
            assert_eq!(decide(&session, true, t0 + Duration::from_secs(5)), DragTick::Follow);
            assert_eq!(decide(&session, true, t0 + Duration::from_secs(29)), DragTick::Follow);
            assert_eq!(decide(&session, false, t0 + Duration::from_millis(16)), DragTick::End);
            assert_eq!(decide(&session, true, t0 + MAX_DRAG), DragTick::End);
        }
    }
}

/// 타이머 위젯 끌어 옮기기: 잡은 비율 유지, 최대화 창 복원 자리, 혼합 DPI 히스테리시스, 끝낼 때의 자석 스냅·클램프.
pub mod timer {
    use super::MAX_DRAG;
    use crate::geometry::{LogicalRect, MonitorLayout, PhysPoint, PhysRect};
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, Mutex, MutexGuard};
    use std::time::Instant;

    /// 타이머 창 최소 논리 크기.
    pub const MIN_W: f64 = 220.0;
    pub const MIN_H: f64 = 124.0;

    pub fn compute_grab_ratio(cursor: (f64, f64), origin: (f64, f64), size: (f64, f64)) -> (f64, f64) {
        (
            ((cursor.0 - origin.0) / size.0.max(1.0)).clamp(0.0, 1.0),
            ((cursor.1 - origin.1) / size.1.max(1.0)).clamp(0.0, 1.0),
        )
    }

    pub fn snap_and_clamp_phys(
        cur: PhysRect,
        logical_size: (f64, f64),
        layout: &MonitorLayout,
        others: &[PhysRect],
        threshold_logical: f64,
    ) -> Option<PhysRect> {
        if cur.is_empty() || layout.monitors.is_empty() {
            return None;
        }
        let center = PhysPoint {
            x: cur.x + cur.w / 2,
            y: cur.y + cur.h / 2,
        };
        let mon = layout
            .monitor_at(center)
            .or_else(|| layout.nearest(center))
            .or_else(|| layout.primary())?;
        let scale = mon.scale.max(0.5);
        let w = (logical_size.0.max(MIN_W) * scale).round().max(1.0) as i32;
        let h = (logical_size.1.max(MIN_H) * scale).round().max(1.0) as i32;
        let work = mon.work;
        let threshold = (threshold_logical * scale).round().max(8.0) as i32;
        let near_pad = (32.0 * scale).round().max(16.0) as i32;

        let mut x = cur.x;
        let mut y = cur.y;

        if (x - work.x).abs() <= threshold {
            x = work.x;
        } else if (x + w - work.right()).abs() <= threshold {
            x = work.right() - w;
        }

        if (y - work.y).abs() <= threshold {
            y = work.y;
        } else if (y + h - work.bottom()).abs() <= threshold {
            y = work.bottom() - h;
        }

        for o in others {
            if o.is_empty() {
                continue;
            }
            let y_near = y + h >= o.y - near_pad && y <= o.bottom() + near_pad;
            let x_near = x + w >= o.x - near_pad && x <= o.right() + near_pad;
            if y_near {
                if (x - o.right()).abs() <= threshold {
                    x = o.right();
                } else if (x + w - o.x).abs() <= threshold {
                    x = o.x - w;
                }
            }
            if x_near {
                if (y - o.bottom()).abs() <= threshold {
                    y = o.bottom();
                } else if (y + h - o.y).abs() <= threshold {
                    y = o.y - h;
                }
            }
        }

        let cw = w.min(work.w.max(1));
        let ch = h.min(work.h.max(1));
        let max_x = (work.right() - cw).max(work.x);
        let max_y = (work.bottom() - ch).max(work.y);
        Some(PhysRect::new(x.clamp(work.x, max_x), y.clamp(work.y, max_y), cw, ch))
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct LogicalScreen {
        pub frame: LogicalRect,
        pub visible: LogicalRect,
        pub primary: bool,
    }

    fn select_logical_screen(screens: &[LogicalScreen], cx: f64, cy: f64) -> Option<LogicalScreen> {
        screens
            .iter()
            .find(|s| {
                cx >= s.frame.x
                    && cx < s.frame.x + s.frame.w
                    && cy >= s.frame.y
                    && cy < s.frame.y + s.frame.h
            })
            .or_else(|| {
                screens.iter().min_by(|a, b| {
                    let da = {
                        let dx = (a.frame.x - cx).max(0.0).max(cx - (a.frame.x + a.frame.w));
                        let dy = (a.frame.y - cy).max(0.0).max(cy - (a.frame.y + a.frame.h));
                        dx * dx + dy * dy
                    };
                    let db = {
                        let dx = (b.frame.x - cx).max(0.0).max(cx - (b.frame.x + b.frame.w));
                        let dy = (b.frame.y - cy).max(0.0).max(cy - (b.frame.y + b.frame.h));
                        dx * dx + dy * dy
                    };
                    da.total_cmp(&db)
                })
            })
            .or_else(|| screens.iter().find(|s| s.primary))
            .or_else(|| screens.first())
            .copied()
    }

    pub fn snap_and_clamp_logical(
        cur: LogicalRect,
        screens: &[LogicalScreen],
        others: &[LogicalRect],
        threshold: f64,
    ) -> Option<LogicalRect> {
        if cur.w <= 0.0 || cur.h <= 0.0 || screens.is_empty() {
            return None;
        }
        let scr = select_logical_screen(screens, cur.x + cur.w / 2.0, cur.y + cur.h / 2.0)?;
        let work = scr.visible;
        let w = cur.w.max(MIN_W).min(work.w.max(MIN_W));
        let h = cur.h.max(MIN_H).min(work.h.max(MIN_H));
        let mut x = cur.x;
        let mut y = cur.y;

        if (x - work.x).abs() <= threshold {
            x = work.x;
        } else if (x + w - (work.x + work.w)).abs() <= threshold {
            x = work.x + work.w - w;
        }

        if (y - work.y).abs() <= threshold {
            y = work.y;
        } else if (y + h - (work.y + work.h)).abs() <= threshold {
            y = work.y + work.h - h;
        }

        for o in others {
            if o.w <= 0.0 || o.h <= 0.0 {
                continue;
            }
            let y_near = y + h >= o.y - 32.0 && y <= o.y + o.h + 32.0;
            let x_near = x + w >= o.x - 32.0 && x <= o.x + o.w + 32.0;
            if y_near {
                if (x - (o.x + o.w)).abs() <= threshold {
                    x = o.x + o.w;
                } else if (x + w - o.x).abs() <= threshold {
                    x = o.x - w;
                }
            }
            if x_near {
                if (y - (o.y + o.h)).abs() <= threshold {
                    y = o.y + o.h;
                } else if (y + h - o.y).abs() <= threshold {
                    y = o.y - h;
                }
            }
        }

        let max_x = (work.x + work.w - w).max(work.x);
        let max_y = (work.y + work.h - h).max(work.y);
        Some(LogicalRect {
            x: x.clamp(work.x, max_x),
            y: y.clamp(work.y, max_y),
            w,
            h,
        })
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct DragAnchor {
        /// macOS: CG 전역 포인트 (x, y), Windows: 물리 px 원점 (x, y)
        pub origin: (f64, f64),
        /// macOS: 논리 크기 (w, h), Windows: 논리 크기 (w, h)
        pub logical_size: (f64, f64),
        /// macOS: 시작 커서 CG 포인트, Windows: 시작 커서 물리 px
        pub cursor: (f64, f64),
        /// Windows 혼합 DPI에서 커서가 창 안에서 잡은 상대 비율 (0..1 안팎)
        pub grab_ratio: (f64, f64),
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct DragSession {
        pub gen: u64,
        pub anchor: DragAnchor,
        pub prev_monitor_id: Option<u32>,
        pub always_on_top: bool,
        pub last_sent_origin: Option<(f64, f64)>,
        pub started: Instant,
    }

    #[derive(Clone, Default)]
    pub struct TimerDragSessions {
        inner: Arc<Mutex<HashMap<String, DragSession>>>,
        next_gen: Arc<AtomicU64>,
    }

    impl TimerDragSessions {
        fn lock(&self) -> MutexGuard<'_, HashMap<String, DragSession>> {
            self.inner.lock().unwrap_or_else(|e| e.into_inner())
        }

        pub fn begin(
            &self,
            label: &str,
            anchor: DragAnchor,
            prev_monitor_id: Option<u32>,
            always_on_top: bool,
            now: Instant,
        ) -> u64 {
            let gen = self.next_gen.fetch_add(1, Ordering::SeqCst) + 1;
            self.lock().insert(
                label.to_string(),
                DragSession {
                    gen,
                    anchor,
                    prev_monitor_id,
                    always_on_top,
                    last_sent_origin: None,
                    started: now,
                },
            );
            gen
        }

        pub fn get(&self, label: &str, gen: u64) -> Option<DragSession> {
            self.lock().get(label).copied().filter(|s| s.gen == gen)
        }

        pub fn advance(&self, label: &str, gen: u64, origin: (f64, f64), monitor_id: Option<u32>) -> bool {
            let mut g = self.lock();
            let Some(s) = g.get_mut(label).filter(|s| s.gen == gen) else {
                return false;
            };
            let same = s
                .last_sent_origin
                .is_some_and(|l| (l.0 - origin.0).abs() < 0.1 && (l.1 - origin.1).abs() < 0.1)
                && s.prev_monitor_id == monitor_id;
            if same {
                return false;
            }
            s.last_sent_origin = Some(origin);
            s.prev_monitor_id = monitor_id;
            true
        }

        pub fn finish(&self, label: &str, gen: Option<u64>) -> Option<DragSession> {
            let mut g = self.lock();
            let matches = match (g.get(label), gen) {
                (Some(_), None) => true,
                (Some(s), Some(want)) => s.gen == want,
                (None, _) => false,
            };
            if matches {
                g.remove(label)
            } else {
                None
            }
        }

        pub fn cancel(&self, label: &str) -> bool {
            self.lock().remove(label).is_some()
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum DragTick {
        Follow,
        End,
    }

    pub fn decide(session: &DragSession, button_down: bool, now: Instant) -> DragTick {
        if !button_down || now.saturating_duration_since(session.started) >= MAX_DRAG {
            DragTick::End
        } else {
            DragTick::Follow
        }
    }

    /// 최대화/전체화면 창을 끌기 시작할 때 커서 위치 아래로 복원할 좌상단 원점을 계산한다.
    pub fn compute_unmaximized_origin(
        cursor: (f64, f64),
        restored_size: (f64, f64),
        work: (f64, f64, f64, f64),
        ratio: (f64, f64),
    ) -> (f64, f64) {
        let rw = restored_size.0.max(MIN_W);
        let rh = restored_size.1.max(MIN_H);
        let rx = ratio.0.clamp(0.1, 0.9);
        let ry = ratio.1.clamp(0.04, 0.5);
        let raw_x = cursor.0 - rw * rx;
        let raw_y = cursor.1 - rh * ry;
        let max_x = (work.0 + work.2 - rw).max(work.0);
        let max_y = (work.1 + work.3 - rh).max(work.1);
        (raw_x.clamp(work.0, max_x), raw_y.clamp(work.1, max_y))
    }

    /// 혼합 DPI 모니터 경계에서 히스테리시스를 적용해 새 창 물리 위치·크기와 활성 모니터를 구한다.
    /// 반환: `(새 물리 Rect, 새 monitor.id, 배율 변경 여부)`.
    pub fn resolve_drag_position_with_dpi_hysteresis(
        cursor_phys: PhysPoint,
        grab_ratio: (f64, f64),
        win_logical_size: (f64, f64),
        layout: &MonitorLayout,
        prev_monitor_id: Option<u32>,
        hysteresis_px: i32,
    ) -> Option<(PhysRect, u32, bool)> {
        let prev_mon = prev_monitor_id.and_then(|id| layout.monitors.iter().find(|m| m.id == id));
        let keep_prev = prev_mon.is_some_and(|m| {
            let pad = hysteresis_px.max(0);
            let expanded = PhysRect::from_edges(
                m.bounds.x - pad,
                m.bounds.y - pad,
                m.bounds.right() + pad,
                m.bounds.bottom() + pad,
            );
            expanded.contains(cursor_phys)
        });

        let active_mon = if keep_prev {
            prev_mon?
        } else {
            layout
                .monitor_at(cursor_phys)
                .or_else(|| layout.nearest(cursor_phys))
                .or(prev_mon)
                .or_else(|| layout.primary())?
        };

        let rx = grab_ratio.0.clamp(0.0, 1.0);
        let ry = grab_ratio.1.clamp(0.0, 1.0);
        let tw = (win_logical_size.0.max(MIN_W) * active_mon.scale)
            .round()
            .max(1.0) as i32;
        let th = (win_logical_size.1.max(MIN_H) * active_mon.scale)
            .round()
            .max(1.0) as i32;
        let tx = (cursor_phys.x as f64 - rx * tw as f64).round() as i32;
        let ty = (cursor_phys.y as f64 - ry * th as f64).round() as i32;
        let scale_changed = prev_mon.is_some_and(|pm| (pm.scale - active_mon.scale).abs() > 0.01);

        Some((PhysRect::new(tx, ty, tw, th), active_mon.id, scale_changed))
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::geometry::Monitor;
        use crate::window_drag::{DPI_HYSTERESIS_PX, SNAP_THRESHOLD_LOGICAL};
        use std::time::Duration;

        fn sample_layout() -> MonitorLayout {
            MonitorLayout::new(vec![
                Monitor {
                    id: 0,
                    bounds: PhysRect::new(-1920, 0, 1920, 1080),
                    work: PhysRect::new(-1920, 0, 1920, 1040),
                    scale: 1.0,
                    primary: false,
                },
                Monitor {
                    id: 1,
                    bounds: PhysRect::new(0, 0, 3840, 2160),
                    work: PhysRect::new(0, 0, 3840, 2088),
                    scale: 2.0,
                    primary: true,
                },
            ])
        }

        #[test]
        fn 혼합_dpi_히스테리시스는_10px_경계_왕복에서_배율을_유지하고_완전_진입시에만_전환한다() {
            let layout = sample_layout();
            let win_log = (560.0, 380.0);
            let grab = (0.5, 0.1);

            // 1) 모니터 1(2.0x)에서 출발해 경계 5px 넘어 모니터 0 쪽(-5px)에 살짝 걸침 -> 2.0x 유지
            let (r_hold, mon_hold, changed_hold) = resolve_drag_position_with_dpi_hysteresis(
                PhysPoint { x: -5, y: 200 },
                grab,
                win_log,
                &layout,
                Some(1),
                DPI_HYSTERESIS_PX,
            )
            .unwrap();
            assert_eq!(mon_hold, 1);
            assert!(!changed_hold);
            assert_eq!(r_hold.w, 1120);
            assert_eq!(r_hold.h, 760);

            // 2) 히스테리시스(10px)를 완전히 넘어 -20px 진입 -> 모니터 0(1.0x)으로 전환
            let (r_switch, mon_switch, changed_switch) = resolve_drag_position_with_dpi_hysteresis(
                PhysPoint { x: -20, y: 200 },
                grab,
                win_log,
                &layout,
                Some(1),
                DPI_HYSTERESIS_PX,
            )
            .unwrap();
            assert_eq!(mon_switch, 0);
            assert!(changed_switch);
            assert_eq!(r_switch.w, 560);
            assert_eq!(r_switch.h, 380);
            assert_eq!(r_switch.x, -20 - 280);
        }

        #[test]
        fn 최대화에서_드래그_복원시_커서_비율_좌표를_작업영역_안에_맞춘다() {
            let work = (0.0, 25.0, 1440.0, 875.0);
            let (x, y) = compute_unmaximized_origin((720.0, 40.0), (560.0, 380.0), work, (0.5, 0.04));
            assert!((x - 440.0).abs() < 0.01);
            assert_eq!(y, 25.0);

            // 우측 가장자리에서 끌기 시 작업 영역 오른쪽 밖으로 나가지 않는다
            let (rx, ry) = compute_unmaximized_origin((1430.0, 890.0), (560.0, 380.0), work, (0.2, 0.2));
            assert!(rx + 560.0 <= work.0 + work.2);
            assert!(ry + 380.0 <= work.1 + work.3);
        }

        #[test]
        fn 드래그_세대_충돌과_버튼해제_30초상한을_정확히_판정한다() {
            let s = TimerDragSessions::default();
            let t0 = Instant::now();
            let anchor = DragAnchor {
                origin: (100.0, 100.0),
                logical_size: (560.0, 380.0),
                cursor: (150.0, 110.0),
                grab_ratio: (0.1, 0.05),
            };
            let g1 = s.begin("ink-timer-1", anchor, Some(0), false, t0);
            let g2 = s.begin("ink-timer-1", anchor, Some(0), false, t0);
            assert_ne!(g1, g2);
            assert!(s.get("ink-timer-1", g1).is_none());
            assert!(!s.advance("ink-timer-1", g1, (105.0, 105.0), Some(0)));
            assert!(s.advance("ink-timer-1", g2, (105.0, 105.0), Some(0)));
            assert!(!s.advance("ink-timer-1", g2, (105.0, 105.0), Some(0)));

            let cur = s.get("ink-timer-1", g2).unwrap();
            assert_eq!(decide(&cur, true, t0 + Duration::from_secs(5)), DragTick::Follow);
            assert_eq!(decide(&cur, false, t0 + Duration::from_millis(20)), DragTick::End);
            assert_eq!(decide(&cur, true, t0 + MAX_DRAG), DragTick::End);
        }

        #[test]
        fn 드래그_종료_클램프는_음수_모니터_상단_초과_헤더를_주모니터로_송환하지_않고_작업영역에_맞춘다() {
            let layout = MonitorLayout::new(vec![
                Monitor {
                    id: 0,
                    bounds: PhysRect::new(-1920, 0, 1920, 1080),
                    work: PhysRect::new(-1920, 0, 1920, 1040),
                    scale: 1.0,
                    primary: false,
                },
                Monitor {
                    id: 1,
                    bounds: PhysRect::new(0, 0, 2880, 1800),
                    work: PhysRect::new(0, 0, 2880, 1740),
                    scale: 1.5,
                    primary: true,
                },
            ]);

            // 왼쪽 음수 좌표 모니터에서 헤더가 화면 위(-45px, -250px)로 넘어간 상태
            for raw_y in [-45, -250] {
                let clamped = snap_and_clamp_phys(
                    PhysRect::new(-1200, raw_y, 560, 380),
                    (560.0, 380.0),
                    &layout,
                    &[],
                    SNAP_THRESHOLD_LOGICAL,
                )
                .unwrap();
                assert_eq!(clamped.x, -1200);
                assert_eq!(clamped.y, 0);
                assert_eq!((clamped.w, clamped.h), (560, 380));
            }

            // 모니터 정보가 비어 있으면 0,0,1440,900으로 송환하지 않고 None을 반환한다
            let empty = MonitorLayout::new(vec![]);
            assert!(snap_and_clamp_phys(
                PhysRect::new(-1200, 100, 560, 380),
                (560.0, 380.0),
                &empty,
                &[],
                SNAP_THRESHOLD_LOGICAL,
            )
            .is_none());

            // 혼합 DPI 경계 근처 다른 창과의 자석 스냅 + 대상 모니터 배율(1.5x) 크기 유지
            let other = PhysRect::new(800, 120, 840, 570);
            let snapped = snap_and_clamp_phys(
                PhysRect::new(1650, 125, 840, 570),
                (560.0, 380.0),
                &layout,
                &[other],
                SNAP_THRESHOLD_LOGICAL,
            )
            .unwrap();
            assert_eq!(snapped.x, 1640);
            assert_eq!((snapped.w, snapped.h), (840, 570));
        }

        #[test]
        fn 논리_드래그_종료_클램프도_음수_보조화면에서_상단_메뉴막대_아래로_클램프한다() {
            let screens = vec![
                LogicalScreen {
                    frame: LogicalRect { x: -1920.0, y: 0.0, w: 1920.0, h: 1080.0 },
                    visible: LogicalRect { x: -1920.0, y: 25.0, w: 1920.0, h: 1015.0 },
                    primary: false,
                },
                LogicalScreen {
                    frame: LogicalRect { x: 0.0, y: 0.0, w: 1440.0, h: 900.0 },
                    visible: LogicalRect { x: 0.0, y: 25.0, w: 1440.0, h: 835.0 },
                    primary: true,
                },
            ];
            let clamped = snap_and_clamp_logical(
                LogicalRect { x: -1200.0, y: -30.0, w: 560.0, h: 380.0 },
                &screens,
                &[],
                SNAP_THRESHOLD_LOGICAL,
            )
            .unwrap();
            assert_eq!(clamped.x, -1200.0);
            assert_eq!(clamped.y, 25.0);
            assert!(snap_and_clamp_logical(
                LogicalRect { x: -1200.0, y: 100.0, w: 560.0, h: 380.0 },
                &[],
                &[],
                SNAP_THRESHOLD_LOGICAL,
            )
            .is_none());
        }

        #[test]
        fn grab_ratio는_창_바깥_커서에서도_0에서_1로_클램프된다() {
            assert_eq!(compute_grab_ratio((50.0, 40.0), (100.0, 80.0), (560.0, 380.0)), (0.0, 0.0));
            assert_eq!(compute_grab_ratio((900.0, 700.0), (100.0, 80.0), (560.0, 380.0)), (1.0, 1.0));
            let mid = compute_grab_ratio((380.0, 270.0), (100.0, 80.0), (560.0, 380.0));
            assert!((mid.0 - 0.5).abs() < 0.001 && (mid.1 - 0.5).abs() < 0.001);
        }
    }
}

/// 타이머 위젯 8방향 크기 바꾸기: 반대편 모서리 고정·최소 크기·작업 영역 클램프와 진행 상태.
pub mod timer_resize {
    use crate::geometry::{LogicalRect, Monitor, PhysRect};
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, Mutex, MutexGuard};
    use std::time::{Duration, Instant};

    /// 단추 상태를 끝내 못 읽어도 크기 바꾸기가 끝나도록 하는 안전 상한.
    pub const MAX_RESIZE: Duration = Duration::from_secs(30);

    #[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
    pub enum TimerResizeDir {
        #[serde(rename = "n", alias = "North")]
        N,
        #[serde(rename = "s", alias = "South")]
        S,
        #[serde(rename = "e", alias = "East")]
        E,
        #[serde(rename = "w", alias = "West")]
        W,
        #[serde(rename = "nw", alias = "NorthWest")]
        Nw,
        #[serde(rename = "ne", alias = "NorthEast")]
        Ne,
        #[serde(rename = "sw", alias = "SouthWest")]
        Sw,
        #[serde(rename = "se", alias = "SouthEast")]
        Se,
    }

    impl TimerResizeDir {
        pub const fn has_north(self) -> bool {
            matches!(self, Self::N | Self::Nw | Self::Ne)
        }

        pub const fn has_south(self) -> bool {
            matches!(self, Self::S | Self::Sw | Self::Se)
        }

        pub const fn has_west(self) -> bool {
            matches!(self, Self::W | Self::Nw | Self::Sw)
        }

        pub const fn has_east(self) -> bool {
            matches!(self, Self::E | Self::Ne | Self::Se)
        }
    }

    #[derive(Clone, Debug)]
    pub struct ResizeSession {
        pub gen: u64,
        pub dir: TimerResizeDir,
        pub monitor: Monitor,
        pub start_rect_l: LogicalRect,
        pub work_rect_l: LogicalRect,
        pub start_cursor_l: (f64, f64),
        pub last_rect_l: LogicalRect,
        pub last_phys: PhysRect,
        pub always_on_top: bool,
        pub started: Instant,
    }

    #[derive(Clone, Default)]
    pub struct TimerResizeSessions {
        inner: Arc<Mutex<HashMap<String, ResizeSession>>>,
        next_gen: Arc<AtomicU64>,
    }

    impl TimerResizeSessions {
        fn lock(&self) -> MutexGuard<'_, HashMap<String, ResizeSession>> {
            self.inner.lock().unwrap_or_else(|e| e.into_inner())
        }

        #[allow(clippy::too_many_arguments)]
        pub fn begin(
            &self,
            label: &str,
            dir: TimerResizeDir,
            monitor: Monitor,
            start_rect_l: LogicalRect,
            work_rect_l: LogicalRect,
            start_cursor_l: (f64, f64),
            start_phys: PhysRect,
            always_on_top: bool,
            now: Instant,
        ) -> u64 {
            let gen = self.next_gen.fetch_add(1, Ordering::SeqCst) + 1;
            self.lock().insert(
                label.to_string(),
                ResizeSession {
                    gen,
                    dir,
                    monitor,
                    start_rect_l,
                    work_rect_l,
                    start_cursor_l,
                    last_rect_l: start_rect_l,
                    last_phys: start_phys,
                    always_on_top,
                    started: now,
                },
            );
            gen
        }

        pub fn get(&self, label: &str, gen: u64) -> Option<ResizeSession> {
            self.lock().get(label).cloned().filter(|s| s.gen == gen)
        }

        pub fn apply_step(
            &self,
            label: &str,
            gen: u64,
            rect_l: LogicalRect,
            phys: PhysRect,
        ) -> bool {
            let mut g = self.lock();
            let Some(s) = g.get_mut(label).filter(|s| s.gen == gen) else {
                return false;
            };
            if s.last_phys == phys {
                return false;
            }
            s.last_rect_l = rect_l;
            s.last_phys = phys;
            true
        }

        pub fn finish(&self, label: &str, gen: Option<u64>) -> Option<ResizeSession> {
            let mut g = self.lock();
            let matches = match (g.get(label), gen) {
                (Some(_), None) => true,
                (Some(s), Some(want)) => s.gen == want,
                (None, _) => false,
            };
            if matches {
                g.remove(label)
            } else {
                None
            }
        }

        pub fn cancel(&self, label: &str) -> bool {
            self.lock().remove(label).is_some()
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum ResizeTick {
        Continue,
        End,
    }

    pub fn decide(session: &ResizeSession, button_down: bool, now: Instant) -> ResizeTick {
        if !button_down || now.saturating_duration_since(session.started) >= MAX_RESIZE {
            ResizeTick::End
        } else {
            ResizeTick::Continue
        }
    }

    /// 8방향 리사이즈 논리 사각형을 순수 계산한다(반대편 모서리 고정 + 최소 크기 + 작업 영역 클램프).
    pub fn compute_timer_resize_rect(
        dir: TimerResizeDir,
        start: LogicalRect,
        dx: f64,
        dy: f64,
        min_w: f64,
        min_h: f64,
        work: LogicalRect,
    ) -> LogicalRect {
        let min_w = min_w.max(1.0);
        let min_h = min_h.max(1.0);
        let start_left = start.x;
        let start_top = start.y;
        let start_right = start.x + start.w.max(min_w);
        let start_bottom = start.y + start.h.max(min_h);

        let (x, w) = if dir.has_west() {
            let anchor_right = start_right;
            let min_left = work.x.min(start_left);
            let max_left = (anchor_right - min_w).max(min_left);
            let nx = (start_left + dx).clamp(min_left, max_left);
            (nx, (anchor_right - nx).max(min_w))
        } else if dir.has_east() {
            let anchor_left = start_left;
            let max_right = (work.x + work.w).max(start_right);
            let min_right = anchor_left + min_w;
            let nr = (start_right + dx).clamp(min_right, max_right.max(min_right));
            (anchor_left, (nr - anchor_left).max(min_w))
        } else {
            (start_left, start.w.max(min_w))
        };

        let (y, h) = if dir.has_north() {
            let anchor_bottom = start_bottom;
            let min_top = work.y.min(start_top);
            let max_top = (anchor_bottom - min_h).max(min_top);
            let ny = (start_top + dy).clamp(min_top, max_top);
            (ny, (anchor_bottom - ny).max(min_h))
        } else if dir.has_south() {
            let anchor_top = start_top;
            let max_bottom = (work.y + work.h).max(start_bottom);
            let min_bottom = anchor_top + min_h;
            let nb = (start_bottom + dy).clamp(min_bottom, max_bottom.max(min_bottom));
            (anchor_top, (nb - anchor_top).max(min_h))
        } else {
            (start_top, start.h.max(min_h))
        };

        LogicalRect { x, y, w, h }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::window_drag::timer::{MIN_H, MIN_W};

        const START: LogicalRect = LogicalRect {
            x: 300.0,
            y: 200.0,
            w: 560.0,
            h: 380.0,
        };
        const WORK: LogicalRect = LogicalRect {
            x: 0.0,
            y: 25.0,
            w: 1440.0,
            h: 875.0,
        };

        #[test]
        fn 리사이즈_8방향_모두_반대편_모서리를_고정한채_크기를_변경한다() {
            let start_right = START.x + START.w;
            let start_bottom = START.y + START.h;

            // West: right 고정
            let w = compute_timer_resize_rect(TimerResizeDir::W, START, -80.0, 40.0, MIN_W, MIN_H, WORK);
            assert_eq!(w.x, 220.0);
            assert_eq!(w.x + w.w, start_right);
            assert_eq!(w.y, START.y);
            assert_eq!(w.h, START.h);

            // NorthWest: right + bottom 동시 고정
            let nw = compute_timer_resize_rect(TimerResizeDir::Nw, START, 50.0, 60.0, MIN_W, MIN_H, WORK);
            assert_eq!(nw.x, 350.0);
            assert_eq!(nw.y, 260.0);
            assert_eq!(nw.x + nw.w, start_right);
            assert_eq!(nw.y + nw.h, start_bottom);

            // NorthEast: left + bottom 고정
            let ne = compute_timer_resize_rect(TimerResizeDir::Ne, START, 100.0, -50.0, MIN_W, MIN_H, WORK);
            assert_eq!(ne.x, START.x);
            assert_eq!(ne.y, 150.0);
            assert_eq!(ne.w, 660.0);
            assert_eq!(ne.y + ne.h, start_bottom);

            // SouthWest: right + top 고정
            let sw = compute_timer_resize_rect(TimerResizeDir::Sw, START, -40.0, 90.0, MIN_W, MIN_H, WORK);
            assert_eq!(sw.x, 260.0);
            assert_eq!(sw.x + sw.w, start_right);
            assert_eq!(sw.y, START.y);
            assert_eq!(sw.h, 470.0);

            // SouthEast: left + top 고정
            let se = compute_timer_resize_rect(TimerResizeDir::Se, START, 70.0, 80.0, MIN_W, MIN_H, WORK);
            assert_eq!(se.x, START.x);
            assert_eq!(se.y, START.y);
            assert_eq!(se.w, 630.0);
            assert_eq!(se.h, 460.0);
        }

        #[test]
        fn 최소크기_클램프에서도_반대편_고정_모서리가_밀려나지_않는다() {
            let start_right = START.x + START.w;
            let start_bottom = START.y + START.h;

            let clamped_nw =
                compute_timer_resize_rect(TimerResizeDir::Nw, START, 900.0, 900.0, MIN_W, MIN_H, WORK);
            assert_eq!(clamped_nw.w, MIN_W);
            assert_eq!(clamped_nw.h, MIN_H);
            assert_eq!(clamped_nw.x + clamped_nw.w, start_right);
            assert_eq!(clamped_nw.y + clamped_nw.h, start_bottom);
        }

        #[test]
        fn 음수_좌표_보조_모니터에서도_작업영역_바깥으로_넘치지_않는다() {
            let neg_work = LogicalRect {
                x: -1920.0,
                y: 0.0,
                w: 1920.0,
                h: 1040.0,
            };
            let neg_start = LogicalRect {
                x: -1700.0,
                y: 120.0,
                w: 560.0,
                h: 380.0,
            };
            let r = compute_timer_resize_rect(
                TimerResizeDir::Nw,
                neg_start,
                -900.0,
                -500.0,
                MIN_W,
                MIN_H,
                neg_work,
            );
            assert_eq!(r.x, -1920.0);
            assert_eq!(r.y, 0.0);
            assert_eq!(r.x + r.w, neg_start.x + neg_start.w);
            assert_eq!(r.y + r.h, neg_start.y + neg_start.h);
        }
    }
}
