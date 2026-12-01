//! 비동기 전이·커밋·오버레이 왕복에 쓰는 공용 에폭·시퀀스·만료 가드(`CAP-02`/`NEW-05`).

/// 비동기 대기 작업(`PendingOp`)의 판정 결과.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resolve<T> {
    Done(T),
    Expired,
    Cancelled,
    Stale,
}

/// `(epoch, seq, deadline_ms)` 기반 단조 가드 — 취소·만료 뒤 지연 도착한 구세대 응답이
/// 새 세션을 오염시키거나 Pin/모드 상태를 영구 잠그지 않게 한다.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingOp<T> {
    pub epoch: u64,
    pub seq: u64,
    pub deadline_ms: u64,
    pub payload: T,
}

impl<T> PendingOp<T> {
    pub fn new(epoch: u64, seq: u64, deadline_ms: u64, payload: T) -> Self {
        Self {
            epoch,
            seq,
            deadline_ms,
            payload,
        }
    }

    pub fn is_expired(&self, now_ms: u64) -> bool {
        now_ms >= self.deadline_ms
    }

    pub fn matches_response(&self, resp_epoch: u64, resp_seq: u64) -> bool {
        self.epoch == resp_epoch && self.seq == resp_seq
    }

    pub fn resolve_response(self, resp_epoch: u64, resp_seq: u64, now_ms: u64, cancelled: bool) -> Resolve<T> {
        if !self.matches_response(resp_epoch, resp_seq) {
            Resolve::Stale
        } else if cancelled {
            Resolve::Cancelled
        } else if self.is_expired(now_ms) {
            Resolve::Expired
        } else {
            Resolve::Done(self.payload)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_op_모든_상태_전이를_정확히_판정한다() {
        for same_ep in [true, false] {
            for same_seq in [true, false] {
                for cancelled in [true, false] {
                    for expired in [true, false] {
                        let op = PendingOp::new(10, 20, 1000, 99u32);
                        let resp_ep = if same_ep { 10 } else { 9 };
                        let resp_seq = if same_seq { 20 } else { 19 };
                        let now = if expired { 1000 } else { 999 };
                        let res = op.resolve_response(resp_ep, resp_seq, now, cancelled);
                        let want = if !(same_ep && same_seq) {
                            Resolve::Stale
                        } else if cancelled {
                            Resolve::Cancelled
                        } else if expired {
                            Resolve::Expired
                        } else {
                            Resolve::Done(99)
                        };
                        assert_eq!(res, want);
                    }
                }
            }
        }
    }
}
