//! 스레드 지역 `Ink::lock()` 보유 추적기(개발·시험 빌드 전용).
//!
//! I/O 어댑터(`JsonFileStore`, `write_bytes_atomic`, `TauriClipboard`) 진입점에서
//! `assert_no_ink_lock`를 호출해 전역 잠금을 쥔 채 블로킹 I/O를 실행하는 회귀를 막는다.

#[cfg(debug_assertions)]
use std::cell::Cell;

#[cfg(debug_assertions)]
thread_local! {
    static INK_LOCK_DEPTH: Cell<u32> = const { Cell::new(0) };
}

/// 현재 스레드가 `Ink::lock()`을 보유하는 동안 살아 있는 RAII 범위 표식.
pub struct InkLockScope {
    #[cfg(debug_assertions)]
    active: bool,
}

impl InkLockScope {
    /// 현재 스레드의 잠금 보유 깊이를 1 증가시킨다(릴리스 빌드에서는 no-op).
    pub fn enter() -> Self {
        #[cfg(debug_assertions)]
        {
            INK_LOCK_DEPTH.with(|depth| {
                depth.set(depth.get().saturating_add(1));
            });
            Self { active: true }
        }
        #[cfg(not(debug_assertions))]
        {
            Self {}
        }
    }
}

impl Drop for InkLockScope {
    fn drop(&mut self) {
        #[cfg(debug_assertions)]
        if self.active {
            INK_LOCK_DEPTH.with(|depth| {
                depth.set(depth.get().saturating_sub(1));
            });
            self.active = false;
        }
    }
}

/// 현재 스레드가 `Ink::lock()`을 보유 중인지 돌려준다(릴리스에서는 항상 `false`).
pub fn is_ink_lock_held() -> bool {
    #[cfg(debug_assertions)]
    {
        INK_LOCK_DEPTH.with(|depth| depth.get() > 0)
    }
    #[cfg(not(debug_assertions))]
    {
        false
    }
}

/// 개발·시험 빌드에서 `Ink::lock()` 보유 중 I/O 어댑터 호출을 즉시 패닉으로 차단한다.
pub fn assert_no_ink_lock(adapter: &str) {
    debug_assert!(
        !is_ink_lock_held(),
        "Ink::lock() 보유 중 I/O 어댑터 호출 금지: {adapter}"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 중첩_잠금_범위와_해제를_정확히_추적한다() {
        assert!(!is_ink_lock_held());
        {
            let _g1 = InkLockScope::enter();
            assert!(is_ink_lock_held());
            {
                let _g2 = InkLockScope::enter();
                assert!(is_ink_lock_held());
            }
            assert!(is_ink_lock_held());
        }
        assert!(!is_ink_lock_held());
    }
}
