//! macOS 화면 공유 호환 순수 정책(크로스플랫폼 컴파일·단위 테스트 가능).

/// 정지 덮개 패널(`freeze.rs`)의 화면 공유 노출 정책 — 컴파일 타임에 호출부별 의도를 강제한다.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FreezeShare {
    /// `F1` 캡처 스크림·단일 표면 캡처 — 원격 화면 공유·녹화에서 반드시 제외(`NSWindowSharingNone`).
    Excluded,
    /// `Alt+1` 판서 진입 0-Flash 덮개 — 원격 화면 공유 허용(`NSWindowSharingReadOnly`).
    Shared,
}

impl FreezeShare {
    pub const fn is_capturable(self) -> bool {
        matches!(self, Self::Shared)
    }
}

/// `MacMagnifier` 패널이 원격 화면 공유(`NSWindowSharingReadOnly`)에 노출돼야 하는지 판정한다.
pub const fn panel_capturable(share_compat: bool, env_force_share: bool) -> bool {
    share_compat || env_force_share
}

/// `ink-zoom-hud`(macOS)를 캡처·공유에서 제외(`NSWindowSharingNone`)해야 하는지 판정한다.
pub const fn hud_excluded(share_compat: bool, qa_capturable: bool) -> bool {
    !qa_capturable && !share_compat
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freeze_share_열거형은_캡처제외와_공유허용을_명확히_구분한다() {
        assert!(!FreezeShare::Excluded.is_capturable());
        assert!(FreezeShare::Shared.is_capturable());
    }

    #[test]
    fn mac_패널_공유_허용_4조합_진리표() {
        assert!(!panel_capturable(false, false));
        assert!(panel_capturable(false, true));
        assert!(panel_capturable(true, false));
        assert!(panel_capturable(true, true));
    }

    #[test]
    fn mac_hud_제외_4조합_진리표() {
        assert!(hud_excluded(false, false));
        assert!(!hud_excluded(false, true));
        assert!(!hud_excluded(true, false));
        assert!(!hud_excluded(true, true));
    }
}
