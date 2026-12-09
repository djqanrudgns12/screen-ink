//! 데이터 요금이 붙는(계량) 연결인지 읽는다. 업데이트 미리 받기는 계량 연결에서 하지 않는다.
//!
//! WinRT `NetworkInformation::GetInternetConnectionProfile()` → `GetConnectionCost()`의 사실만 읽고,
//! 판정은 [`cost_is_metered`] 순수 함수가 한다. 프로필이 없거나 조회가 실패하면 계량 아님(`false`)으로 본다
//! — 미리 받기를 하지 않아도 사용자가 [업데이트]를 누를 때 받는 지금 흐름은 그대로라 안전하다.

use windows::Networking::Connectivity::{NetworkCostType, NetworkInformation};

/// 연결 비용 종류(`NetworkCostType`)를 플랫폼 값과 떼어 둔 판정 입력.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CostKind {
    /// 비용 정보 없음
    Unknown,
    /// 무제한(일반 유선·와이파이)
    Unrestricted,
    /// 정해진 데이터 한도가 있는 요금제
    Fixed,
    /// 쓴 만큼 내는 요금제
    Variable,
}

impl CostKind {
    fn from_platform(raw: NetworkCostType) -> Self {
        match raw {
            NetworkCostType::Unrestricted => Self::Unrestricted,
            NetworkCostType::Fixed => Self::Fixed,
            NetworkCostType::Variable => Self::Variable,
            _ => Self::Unknown,
        }
    }
}

/// 계량 연결이면 `true`. 한도·종량 요금제, 로밍, 데이터 한도 초과·근접이면 계량으로 본다.
/// 비용 정보가 없거나(`Unknown`) 무제한이면 계량이 아니다.
pub fn cost_is_metered(kind: CostKind, roaming: bool, over_data_limit: bool, approaching_data_limit: bool) -> bool {
    roaming || over_data_limit || approaching_data_limit || matches!(kind, CostKind::Fixed | CostKind::Variable)
}

/// 지금 인터넷 연결이 계량 연결인지. 연결 프로필이 없거나 조회에 실패하면 `false`.
pub fn is_metered_connection() -> bool {
    let read = || -> windows::core::Result<bool> {
        let profile = NetworkInformation::GetInternetConnectionProfile()?;
        let cost = profile.GetConnectionCost()?;
        let kind = CostKind::from_platform(cost.NetworkCostType()?);
        Ok(cost_is_metered(
            kind,
            cost.Roaming().unwrap_or(false),
            cost.OverDataLimit().unwrap_or(false),
            cost.ApproachingDataLimit().unwrap_or(false),
        ))
    };
    read().unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 무제한이나_비용_정보_없음은_계량이_아니다() {
        assert!(!cost_is_metered(CostKind::Unrestricted, false, false, false));
        assert!(!cost_is_metered(CostKind::Unknown, false, false, false));
    }

    #[test]
    fn 한도_요금제와_종량_요금제는_계량이다() {
        assert!(cost_is_metered(CostKind::Fixed, false, false, false));
        assert!(cost_is_metered(CostKind::Variable, false, false, false));
    }

    #[test]
    fn 로밍이나_데이터_한도_초과_근접은_무제한이어도_계량이다() {
        assert!(cost_is_metered(CostKind::Unrestricted, true, false, false));
        assert!(cost_is_metered(CostKind::Unrestricted, false, true, false));
        assert!(cost_is_metered(CostKind::Unknown, false, false, true));
    }

    #[test]
    fn 플랫폼_비용_종류를_판정_입력으로_옮긴다() {
        assert_eq!(CostKind::from_platform(NetworkCostType::Unrestricted), CostKind::Unrestricted);
        assert_eq!(CostKind::from_platform(NetworkCostType::Fixed), CostKind::Fixed);
        assert_eq!(CostKind::from_platform(NetworkCostType::Variable), CostKind::Variable);
        assert_eq!(CostKind::from_platform(NetworkCostType::Unknown), CostKind::Unknown);
        assert_eq!(CostKind::from_platform(NetworkCostType(42)), CostKind::Unknown);
    }
}
