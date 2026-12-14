//! 활성 모드(캡처·판서·실시간 확대)에서 휴식 상태(`Mode::Idle` 또는 녹화 중 `Mode::Recording`)로
//! 복귀하는 단일 전이 창구.

use crate::service::InkService;
use crate::state::{IslandEvent, IslandKind};
use ink_domain::mode::Mode;

/// 휴식 모드 복귀 시 동반할 후속 알림·정리 선택지.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ModeTransitionOpts {
    /// 모드 섬 종료(`IslandKind::End`) 알림 발행 여부.
    pub emit_island_end: bool,
    /// 보류 중인 핀 창 표시 플러시(`flush_deferred_pins`) 수행 여부.
    pub flush_pins: bool,
    /// 상태 스냅샷(`emit_state`) 방송 여부.
    pub emit_state: bool,
    /// 기본 단축키 변경 안내 지연 노출(`maybe_emit_defaults_notice_jit`) 확인 여부.
    pub emit_defaults_notice_jit: bool,
}

impl ModeTransitionOpts {
    /// 상태 필드(`self.mode`)만 휴식 모드로 전환하고 후속 정리는 호출부 순서에 맡긴다.
    pub(crate) const fn mode_only() -> Self {
        Self {
            emit_island_end: false,
            flush_pins: false,
            emit_state: false,
            emit_defaults_notice_jit: false,
        }
    }

    /// 상태 필드를 휴식 모드로 전환하고 섬 종료(`IslandKind::End`) 알림까지 즉시 발행한다.
    pub(crate) const fn end_island() -> Self {
        Self {
            emit_island_end: true,
            flush_pins: false,
            emit_state: false,
            emit_defaults_notice_jit: false,
        }
    }

    /// 상태 필드를 휴식 모드로 전환하고 섬 종료 알림 및 상태 방송을 즉시 수행한다.
    pub(crate) const fn end_island_and_emit_state() -> Self {
        Self {
            emit_island_end: true,
            flush_pins: false,
            emit_state: true,
            emit_defaults_notice_jit: false,
        }
    }
}

impl InkService {
    /// 활성 모드를 휴식 상태로 전환하고 선택된 후속 알림·정리를 순서대로 실행한다.
    pub(crate) fn transition_to_rest(&mut self, opts: ModeTransitionOpts) -> Mode {
        let next = self.rest_mode();
        self.mode = next;
        if opts.emit_island_end {
            self.island(IslandEvent::new(IslandKind::End, ""));
        }
        if opts.flush_pins {
            self.flush_deferred_pins();
        }
        if opts.emit_state {
            self.emit_state();
        }
        if opts.emit_defaults_notice_jit {
            self.maybe_emit_defaults_notice_jit();
        }
        next
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_transition_opts_presets_match_expected_flags() {
        assert_eq!(
            ModeTransitionOpts::mode_only(),
            ModeTransitionOpts {
                emit_island_end: false,
                flush_pins: false,
                emit_state: false,
                emit_defaults_notice_jit: false,
            }
        );
        assert_eq!(
            ModeTransitionOpts::end_island(),
            ModeTransitionOpts {
                emit_island_end: true,
                flush_pins: false,
                emit_state: false,
                emit_defaults_notice_jit: false,
            }
        );
        assert_eq!(
            ModeTransitionOpts::end_island_and_emit_state(),
            ModeTransitionOpts {
                emit_island_end: true,
                flush_pins: false,
                emit_state: true,
                emit_defaults_notice_jit: false,
            }
        );
    }
}
