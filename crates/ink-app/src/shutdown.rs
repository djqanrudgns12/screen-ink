//! 종료·재시작 때의 시간 예산과 녹화 마무리 대기 상태 기계.
//!
//! 어댑터는 메인 스레드에서 녹화 상태를 확인하는 방법(`poll_next`)만 넘기고, 얼마나 기다리고 언제 포기할지는 여기서 정한다.

use crate::record::RecordWaiter;
use std::time::{Duration, Instant};

/// 종료·재시작 시 단계별 시간 예산. 녹화 마무리가 길어져도 설정 flush 시간을 남긴다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShutdownBudget {
    pub total: Duration,
    pub record_wait: Duration,
    pub store_flush: Duration,
}

impl Default for ShutdownBudget {
    fn default() -> Self {
        Self {
            total: Duration::from_secs(5),
            record_wait: Duration::from_millis(3_000),
            store_flush: Duration::from_millis(1_500),
        }
    }
}

impl ShutdownBudget {
    /// 사용자 종료·재시작 시 macOS 작성기 마무리(최대 15초) + 스트림 정지(3초)까지 실제로 기다리는 예산.
    pub fn user_shutdown() -> Self {
        Self {
            total: Duration::from_secs(21),
            record_wait: Duration::from_secs(18),
            store_flush: Duration::from_millis(1_500),
        }
    }
}

/// 종료 중 메인 스레드 녹화 상태 확인 결과.
#[derive(Clone)]
pub enum RecordShutdownPoll {
    /// 활성 녹화·마무리·대기 작업이 모두 끝났다.
    Completed,
    /// 아직 진행 중인 워커 작업이 있어 대기 핸들로 이어서 기다려야 한다.
    Pending(RecordWaiter),
    /// 메인 스레드가 응답 제한 시간 안에 답하지 못했다(완료로 간주하지 않는다).
    MainThreadTimedOut,
    /// 메인 스레드 디스패치나 채널이 끊어져 확인에 실패했다.
    Failed,
}

/// 종료 중 녹화 마무리 대기 결과.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordShutdownOutcome {
    Completed,
    TimedOut,
    PollFailed,
}

pub fn should_proceed_user_exit(outcome: RecordShutdownOutcome) -> bool {
    outcome == RecordShutdownOutcome::Completed
}

pub fn drive_record_shutdown_wait(
    mut waiter: Option<RecordWaiter>,
    max_wait: Duration,
    mut poll_next: impl FnMut(Duration) -> RecordShutdownPoll,
) -> RecordShutdownOutcome {
    let deadline = Instant::now() + max_wait;
    let mut polled_once = false;
    loop {
        if let Some(w) = waiter.take() {
            let Some(rem) = deadline.checked_duration_since(Instant::now()) else {
                log::warn!("shutdown record finalize timed out; leftover recovery will handle it on next launch");
                return RecordShutdownOutcome::TimedOut;
            };
            if rem.is_zero() || !w.wait_timeout(rem) {
                log::warn!("shutdown record finalize timed out; leftover recovery will handle it on next launch");
                return RecordShutdownOutcome::TimedOut;
            }
        }
        let rem = match deadline.checked_duration_since(Instant::now()) {
            Some(r) if !r.is_zero() => r,
            _ if !polled_once => Duration::from_millis(1),
            _ => {
                log::warn!("shutdown record finalize timed out while waiting for main thread");
                return RecordShutdownOutcome::TimedOut;
            }
        };
        polled_once = true;
        match poll_next(rem) {
            RecordShutdownPoll::Completed => return RecordShutdownOutcome::Completed,
            RecordShutdownPoll::Pending(next) => {
                waiter = Some(next);
            }
            RecordShutdownPoll::MainThreadTimedOut => {
                let Some(left) = deadline.checked_duration_since(Instant::now()) else {
                    log::warn!("shutdown record finalize timed out while waiting for main thread");
                    return RecordShutdownOutcome::TimedOut;
                };
                if left.is_zero() {
                    log::warn!("shutdown record finalize timed out while waiting for main thread");
                    return RecordShutdownOutcome::TimedOut;
                }
                std::thread::sleep(left.min(Duration::from_millis(10)));
            }
            RecordShutdownPoll::Failed => {
                log::warn!("shutdown record finalize poll failed");
                return RecordShutdownOutcome::PollFailed;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 종료_예산은_녹화_대기_상한을_줄여_설정_flush_시간을_보장한다() {
        let b = ShutdownBudget::default();
        assert!(b.record_wait <= Duration::from_millis(3_000));
        assert!(b.store_flush >= Duration::from_millis(1_500));
        assert!(b.record_wait + b.store_flush <= b.total);
    }

    #[test]
    fn 사용자_종료_예산은_작성기_마무리_최대_대기보다_길다() {
        let u = ShutdownBudget::user_shutdown();
        assert!(u.record_wait >= Duration::from_secs(15), "macOS 작성기 최대 대기와 같거나 커야 한다");
        assert!(u.record_wait + u.store_flush <= u.total);
    }

    #[test]
    fn 메인스레드_무응답이나_단절은_완료로_보지_않고_사용자_종료를_막는다() {
        let stuck = drive_record_shutdown_wait(None, Duration::from_millis(30), |_| RecordShutdownPoll::MainThreadTimedOut);
        assert_eq!(stuck, RecordShutdownOutcome::TimedOut);
        assert!(!should_proceed_user_exit(stuck));

        let failed = drive_record_shutdown_wait(None, Duration::from_secs(1), |_| RecordShutdownPoll::Failed);
        assert_eq!(failed, RecordShutdownOutcome::PollFailed);
        assert!(!should_proceed_user_exit(failed));

        let mut polls = 0usize;
        let done = drive_record_shutdown_wait(None, Duration::from_secs(1), |_| {
            polls += 1;
            if polls == 1 {
                RecordShutdownPoll::MainThreadTimedOut
            } else {
                RecordShutdownPoll::Completed
            }
        });
        assert_eq!(done, RecordShutdownOutcome::Completed);
        assert!(should_proceed_user_exit(done));
        assert_eq!(polls, 2, "무응답 뒤 다시 확인해 완료를 받는다");
    }
}
