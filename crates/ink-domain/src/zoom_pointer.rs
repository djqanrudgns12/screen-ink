//! 실시간 확대 포인터·휠 입력 관문(`ZoomInputGate`)과 플랫폼 공용 순수 훅 상태 기계.
//!
//! Windows 저수준 마우스 훅(`MouseHookMachine`)과 macOS 이벤트 탭(`TapMachine`)이
//! 동일한 전이·짝 버튼 흡수·우클릭 디바운스·시간초과 안전망 규칙을 공유한다.

use crate::geometry::{PhysPoint, PhysRect};

/// 전환 상태(`Transitioning`) 최후 안전 상한(밀리초).
pub const TRANSITION_TIMEOUT_MS: u64 = 5_000;
/// 판서에서 실시간 확대로 복귀 직후 지연 도착하는 우클릭 흡수 시간(밀리초).
pub const RIGHT_DEBOUNCE_MS: u64 = 220;
/// 표준 마우스 휠 1칸 델타 단위.
pub const WHEEL_NOTCH: i32 = 120;

/// 확대 입력 훅의 3단계 관문 상태.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ZoomInputGate {
    /// 확대 모니터 안의 휠·좌클릭(`Lock` 발행 후 즉시 `Transitioning`)·우클릭(컨텍스트 메뉴 차단)을 가로챈다.
    Active = 0,
    /// 오버레이 표시 완료 전까지 확대 모니터 안의 휠·클릭을 흡수한다(5초 초과 시 `Active`로 자가 복구).
    Transitioning = 1,
    /// 판서·영역 캡처 등 상위 오버레이 활성 중: 삼킨 Down의 짝 Up만 1회 흡수하고 나머지 입력은 모두 통과시킨다.
    #[default]
    PassThrough = 2,
}

impl ZoomInputGate {
    pub const fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Active,
            1 => Self::Transitioning,
            _ => Self::PassThrough,
        }
    }

    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

/// 휠 누적: 고해상도 휠·터치패드의 부분 델타를 누적하고 방향 반전 시 누적을 비운다.
/// 반환값은 `(새 누적, 칸 수)`이며 음수는 확대(위), 양수는 축소(아래)다.
pub fn wheel_steps(acc: i32, delta: i32) -> (i32, i32) {
    let acc = if acc != 0 && delta != 0 && acc.signum() != delta.signum() {
        0
    } else {
        acc
    };
    let sum = acc.saturating_add(delta);
    let notches = sum / WHEEL_NOTCH;
    (sum - notches * WHEEL_NOTCH, -notches)
}

/// 확대 모니터 안이고 Shift를 누르지 않았을 때만 휠을 배율 조작으로 가로챈다.
pub const fn eats_wheel(inside_monitor: bool, shift_down: bool) -> bool {
    inside_monitor && !shift_down
}

/// 공용 포인터·휠 입력 사건.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerGateInput {
    Wheel {
        cursor: PhysPoint,
        delta: i32,
        shift: bool,
    },
    LeftDown {
        cursor: PhysPoint,
    },
    LeftUp,
    RightDown {
        cursor: PhysPoint,
    },
    RightUp,
}

/// 공용 관문 상태 기계가 상위 서비스로 내보내는 단일 사건.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerGateEvent {
    Wheel {
        dy: i32,
        session: u64,
        cursor: PhysPoint,
    },
    Lock {
        session: u64,
        cursor: PhysPoint,
    },
    TransitionTimedOut {
        session: u64,
    },
}

/// 양 플랫폼 공용 포인터·휠 관문 순수 결정 상태 기계.
#[derive(Clone, Debug)]
pub struct ZoomPointerGate {
    monitor: PhysRect,
    gate: ZoomInputGate,
    epoch: u64,
    transition_epoch: u64,
    swallow_left_up: bool,
    swallow_right_up: bool,
    reinstalled_buttons: u8,
    swallowed_right_down_count: u64,
    swallowed_right_up_count: u64,
    transition_since_ms: Option<u64>,
    right_debounce_until_ms: u64,
    acc: i32,
}

impl ZoomPointerGate {
    pub const fn new(monitor: PhysRect) -> Self {
        Self {
            monitor,
            gate: ZoomInputGate::Active,
            epoch: 0,
            transition_epoch: 0,
            swallow_left_up: false,
            swallow_right_up: false,
            reinstalled_buttons: 0,
            swallowed_right_down_count: 0,
            swallowed_right_up_count: 0,
            transition_since_ms: None,
            right_debounce_until_ms: 0,
            acc: 0,
        }
    }

    /// 훅 스레드 재생성 시 직전에 삼킨 미해소 버튼 비트마스크(`bit0=Left`, `bit1=Right`)를 승계한다.
    pub const fn with_pending_buttons(monitor: PhysRect, pending_buttons: u8) -> Self {
        Self {
            reinstalled_buttons: pending_buttons & 0b11,
            swallow_left_up: pending_buttons & 1 != 0,
            swallow_right_up: pending_buttons & 2 != 0,
            ..Self::new(monitor)
        }
    }

    pub const fn gate(&self) -> ZoomInputGate {
        self.gate
    }

    pub const fn transition_since_ms(&self) -> Option<u64> {
        self.transition_since_ms
    }

    pub fn set_transitioning(&mut self, now_ms: u64) {
        self.epoch = self.epoch.wrapping_add(1);
        self.gate = ZoomInputGate::Transitioning;
        self.transition_since_ms = Some(now_ms);
        self.transition_epoch = self.epoch;
    }

    pub fn set_active(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.gate = ZoomInputGate::Active;
        self.transition_since_ms = None;
    }

    /// 진입 취소·실패 시 `Transitioning -> Active`로 즉시 되돌린다.
    pub fn cancel_transition(&mut self) {
        if self.gate == ZoomInputGate::Transitioning {
            self.gate = ZoomInputGate::Active;
            self.transition_since_ms = None;
            self.epoch = self.epoch.wrapping_add(1);
        }
    }

    pub fn mark_pass_through(&mut self) {
        self.mark_pass_through_with_buttons(true, true);
    }

    /// 상위 오버레이(판서·영역 캡처) 표시 완료 시 관문을 통과 상태로 열고,
    /// 이미 물리적으로 떼어진 것으로 확인된 버튼의 잔류 Up 흡수를 정리한다.
    pub fn mark_pass_through_with_buttons(&mut self, left_down: bool, right_down: bool) {
        if !left_down {
            self.swallow_left_up = false;
        }
        if !right_down {
            self.swallow_right_up = false;
        }
        self.epoch = self.epoch.wrapping_add(1);
        self.gate = ZoomInputGate::PassThrough;
        self.transition_since_ms = None;
    }

    /// OS가 훅/이벤트 탭을 일시 해제했다가 재설치·재활성화했을 때 호출한다.
    /// 진행 중인 전환(`Transitioning`)은 유지하되(5초 안전망이 보호), 끊긴 동안 놓였을 수 있는 버튼은
    /// 다음 동일 버튼 사건(새 Down 또는 짝 Up)에서 판정하도록 표시한다.
    pub fn reset_transient(&mut self) {
        self.reinstalled_buttons = self.pending_ups_mask();
        self.right_debounce_until_ms = 0;
        self.acc = 0;
    }

    pub fn arm_return_from_draw(&mut self, now_ms: u64) {
        self.arm_return_from_draw_until(now_ms.saturating_add(RIGHT_DEBOUNCE_MS));
    }

    pub fn arm_return_from_draw_until(&mut self, until_ms: u64) {
        self.epoch = self.epoch.wrapping_add(1);
        self.gate = ZoomInputGate::Active;
        self.transition_since_ms = None;
        self.right_debounce_until_ms = until_ms;
    }

    fn effective_gate(&mut self, now_ms: u64) -> (ZoomInputGate, bool) {
        let mut timed_out = false;
        if self.gate == ZoomInputGate::Transitioning {
            if let Some(since) = self.transition_since_ms {
                if self.epoch == self.transition_epoch
                    && now_ms.saturating_sub(since) >= TRANSITION_TIMEOUT_MS
                {
                    self.gate = ZoomInputGate::Active;
                    self.transition_since_ms = None;
                    self.swallow_left_up = false;
                    self.swallow_right_up = false;
                    self.epoch = self.epoch.wrapping_add(1);
                    timed_out = true;
                }
            }
        }
        (self.gate, timed_out)
    }

    pub fn poll_transition_timeout(
        &mut self,
        now_ms: u64,
        session: u64,
    ) -> Option<PointerGateEvent> {
        self.effective_gate(now_ms)
            .1
            .then_some(PointerGateEvent::TransitionTimedOut { session })
    }

    pub fn should_intercept_key(&mut self, draining: bool, now_ms: u64) -> bool {
        let (gate, timed_out) = self.effective_gate(now_ms);
        !draining && !timed_out && gate == ZoomInputGate::Active
    }

    /// 연속 스크롤(macOS 트랙패드·휠)에 대해 `(이벤트를 삼킬지, 배율 이벤트를 발행할지)`를 돌려준다.
    pub fn should_intercept_scroll(
        &mut self,
        cursor: PhysPoint,
        shift: bool,
        draining: bool,
        now_ms: u64,
    ) -> (bool, bool) {
        if draining || shift || !self.monitor.contains(cursor) {
            return (false, false);
        }
        let (gate, timed_out) = self.effective_gate(now_ms);
        if timed_out {
            return (false, false);
        }
        match gate {
            ZoomInputGate::Active => (true, true),
            ZoomInputGate::Transitioning => (true, false),
            ZoomInputGate::PassThrough => (false, false),
        }
    }

    fn eat_right_down(&mut self) -> (bool, Option<PointerGateEvent>) {
        self.swallow_right_up = true;
        self.swallowed_right_down_count = self.swallowed_right_down_count.wrapping_add(1);
        (true, None)
    }

    fn take_right_up(&mut self) -> bool {
        let ate = std::mem::take(&mut self.swallow_right_up);
        if ate {
            self.swallowed_right_up_count = self.swallowed_right_up_count.wrapping_add(1);
        }
        ate
    }

    pub fn step(
        &mut self,
        input: PointerGateInput,
        session: u64,
        draining: bool,
    ) -> (bool, Option<PointerGateEvent>) {
        self.step_at(input, session, draining, 0)
    }

    /// `(이 입력을 삼킬지, 상위 서비스로 보낼 사건)`을 돌려준다.
    pub fn step_at(
        &mut self,
        input: PointerGateInput,
        session: u64,
        draining: bool,
        now_ms: u64,
    ) -> (bool, Option<PointerGateEvent>) {
        match input {
            PointerGateInput::LeftDown { .. } if self.reinstalled_buttons & 1 != 0 => {
                self.reinstalled_buttons &= !1;
                self.swallow_left_up = false;
            }
            PointerGateInput::RightDown { .. } if self.reinstalled_buttons & 2 != 0 => {
                self.reinstalled_buttons &= !2;
                self.swallow_right_up = false;
            }
            PointerGateInput::LeftUp => self.reinstalled_buttons &= !1,
            PointerGateInput::RightUp => self.reinstalled_buttons &= !2,
            _ => {}
        }

        if draining {
            return match input {
                PointerGateInput::LeftUp if std::mem::take(&mut self.swallow_left_up) => {
                    (true, None)
                }
                PointerGateInput::RightUp => (self.take_right_up(), None),
                PointerGateInput::Wheel { .. } => {
                    self.acc = 0;
                    (false, None)
                }
                _ => (false, None),
            };
        }

        let (gate, timed_out) = self.effective_gate(now_ms);
        if timed_out {
            return (false, Some(PointerGateEvent::TransitionTimedOut { session }));
        }

        match gate {
            ZoomInputGate::Transitioning => match input {
                PointerGateInput::Wheel { cursor, shift, .. } => {
                    self.acc = 0;
                    (eats_wheel(self.monitor.contains(cursor), shift), None)
                }
                PointerGateInput::LeftDown { cursor } => {
                    if self.monitor.contains(cursor) {
                        self.swallow_left_up = true;
                        (true, None)
                    } else {
                        (false, None)
                    }
                }
                PointerGateInput::LeftUp => (std::mem::take(&mut self.swallow_left_up), None),
                PointerGateInput::RightDown { cursor } => {
                    if self.monitor.contains(cursor) {
                        self.eat_right_down()
                    } else {
                        (false, None)
                    }
                }
                PointerGateInput::RightUp => (self.take_right_up(), None),
            },
            ZoomInputGate::PassThrough => match input {
                PointerGateInput::LeftDown { .. } => {
                    self.swallow_left_up = false;
                    (false, None)
                }
                PointerGateInput::RightDown { .. } => {
                    self.swallow_right_up = false;
                    (false, None)
                }
                PointerGateInput::LeftUp => (std::mem::take(&mut self.swallow_left_up), None),
                PointerGateInput::RightUp => (self.take_right_up(), None),
                PointerGateInput::Wheel { .. } => {
                    self.acc = 0;
                    (false, None)
                }
            },
            ZoomInputGate::Active => match input {
                PointerGateInput::Wheel {
                    cursor,
                    delta,
                    shift,
                } => {
                    if !eats_wheel(self.monitor.contains(cursor), shift) {
                        self.acc = 0;
                        return (false, None);
                    }
                    let (acc, dy) = wheel_steps(self.acc, delta);
                    self.acc = acc;
                    if dy != 0 {
                        (true, Some(PointerGateEvent::Wheel { dy, session, cursor }))
                    } else {
                        (true, None)
                    }
                }
                PointerGateInput::LeftDown { cursor } => {
                    if !self.monitor.contains(cursor) {
                        return (false, None);
                    }
                    self.swallow_left_up = true;
                    self.epoch = self.epoch.wrapping_add(1);
                    self.gate = ZoomInputGate::Transitioning;
                    self.transition_since_ms = Some(now_ms);
                    self.transition_epoch = self.epoch;
                    (true, Some(PointerGateEvent::Lock { session, cursor }))
                }
                PointerGateInput::LeftUp => (std::mem::take(&mut self.swallow_left_up), None),
                PointerGateInput::RightDown { cursor } => {
                    if !self.monitor.contains(cursor) && now_ms >= self.right_debounce_until_ms {
                        return (false, None);
                    }
                    self.eat_right_down()
                }
                PointerGateInput::RightUp => (self.take_right_up(), None),
            },
        }
    }

    pub const fn pending_ups_mask(&self) -> u8 {
        (self.swallow_left_up as u8) | ((self.swallow_right_up as u8) << 1)
    }

    pub const fn swallowed_right_counts(&self) -> (u64, u64) {
        (
            self.swallowed_right_down_count,
            self.swallowed_right_up_count,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 공용_관문_상태_기계는_재설치_뒤에도_전환과_버튼_짝_규칙을_유지한다() {
        let mon = PhysRect::new(0, 0, 1920, 1080);
        let inside = PhysPoint { x: 400, y: 300 };
        let outside = PhysPoint { x: -50, y: 300 };
        let mut g = ZoomPointerGate::new(mon);
        assert_eq!(g.gate(), ZoomInputGate::Active);

        // 좌클릭 시 Lock 발행 + 즉시 Transitioning 진입
        let (eat, ev) = g.step_at(PointerGateInput::LeftDown { cursor: inside }, 7, false, 100);
        assert!(eat);
        assert_eq!(ev, Some(PointerGateEvent::Lock { session: 7, cursor: inside }));
        assert_eq!(g.gate(), ZoomInputGate::Transitioning);

        // OS 훅 재설치/탭 재활성화(reset_transient) 시 Transitioning은 취소되지 않는다
        g.reset_transient();
        assert_eq!(g.gate(), ZoomInputGate::Transitioning);
        assert_eq!(
            g.step_at(
                PointerGateInput::Wheel { cursor: inside, delta: 120, shift: false },
                7,
                false,
                200
            ),
            (true, None)
        );

        // 계속 누르고 있던 좌클릭을 떼면 짝 LeftUp 1회만 흡수한다
        assert_eq!(g.step_at(PointerGateInput::LeftUp, 7, false, 210), (true, None));
        assert_eq!(g.step_at(PointerGateInput::LeftUp, 7, false, 220), (false, None));

        // 통과(PassThrough) 전환 뒤에는 모니터 안 드래그·우클릭·휠이 모두 통과한다
        g.mark_pass_through();
        assert_eq!(g.gate(), ZoomInputGate::PassThrough);
        assert_eq!(g.step_at(PointerGateInput::LeftDown { cursor: inside }, 7, false, 300), (false, None));
        assert_eq!(g.step_at(PointerGateInput::LeftUp, 7, false, 350), (false, None));
        assert_eq!(
            g.step_at(
                PointerGateInput::Wheel { cursor: inside, delta: 120, shift: false },
                7,
                false,
                360
            ),
            (false, None)
        );
        assert_eq!(g.should_intercept_scroll(inside, false, false, 360), (false, false));

        // 복귀 디바운스 후 우클릭을 누른 채 재설치가 일어나고 밖에서 새 우클릭이 오면 이전 짝 흡수를 해제한다
        g.arm_return_from_draw(400);
        assert_eq!(g.gate(), ZoomInputGate::Active);
        assert!(g.step_at(PointerGateInput::RightDown { cursor: inside }, 8, false, 410).0);
        g.reset_transient();
        assert!(!g.step_at(PointerGateInput::RightDown { cursor: outside }, 8, false, 700).0);
        assert!(!g.step_at(PointerGateInput::RightUp, 8, false, 710).0);
    }
}
