//! 설정이 OS에 미치는 효과(로그인 자동 실행·익명 사용 통계·자동 업데이트 확인·테마·타이머 화면 캡처 제외)를
//! 지금 설정 하나에 맞추기 위한 계획.
//!
//! 명령마다 시작·끝 값을 따로 찍어 비교하면 겹친 다른 명령의 미확정 값이 OS에 남고, 저장 실패로 되돌린 값은
//! OS에 다시 반영되지 않는다. 여기서는 마지막으로 OS에 적용한 값(`AppliedEffects`)을 기억해 두고, 지금 설정(목표)과
//! 비교해 다른 것만 고른다. 잠긴 채 시작해 보류한 키(사용자가 이번 실행에서 직접 바꾸지 않은 것)는 건드리지 않는다.
//! 실제 OS 반영은 어댑터가 계획(`SideEffectPlan`)대로 한다.

use crate::service::InkService;

/// OS 효과를 정하는 설정 값(목표).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeSettingsSnapshot {
    pub update_auto: bool,
    pub telemetry_enabled: bool,
    pub autostart: bool,
    pub timer_exclude: bool,
    pub theme: String,
}

impl RuntimeSettingsSnapshot {
    pub fn capture(svc: &InkService) -> Self {
        let s = svc.settings();
        Self {
            update_auto: s.bool("update.auto"),
            telemetry_enabled: s.bool("telemetry.enabled"),
            autostart: s.bool("general.autostart"),
            timer_exclude: s.bool("timer.excludeFromCapture"),
            theme: s.str("general.theme").to_string(),
        }
    }
}

/// 잠긴 채 시작해 OS 반영을 보류 중인 키.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HeldKeys {
    pub autostart: bool,
    pub telemetry: bool,
    pub update_auto: bool,
}

impl HeldKeys {
    pub fn of(svc: &InkService) -> Self {
        Self {
            autostart: svc.runtime_key_held("general.autostart"),
            telemetry: svc.runtime_key_held("telemetry.enabled"),
            update_auto: svc.runtime_key_held("update.auto"),
        }
    }
}

/// 마지막으로 OS에 적용한 값(`None` = 아직 적용하지 않았거나 보류 중).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppliedEffects {
    pub autostart: Option<bool>,
    pub timer_exclude: Option<bool>,
    pub theme: Option<String>,
    pub update_auto: Option<bool>,
    pub telemetry_enabled: Option<bool>,
}

/// 이번에 OS에 적용할 것(`None` = 그대로 둔다).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SideEffectPlan {
    pub autostart: Option<bool>,
    pub timer_exclude_from_capture: Option<bool>,
    pub theme: Option<String>,
    pub update_auto: Option<bool>,
    pub telemetry_enabled: Option<bool>,
}

impl AppliedEffects {
    /// 시작 때 이미 적용한 값(보류한 키는 모름으로 둔다).
    pub fn at_startup(target: &RuntimeSettingsSnapshot, held: HeldKeys) -> Self {
        Self {
            autostart: (!held.autostart).then_some(target.autostart),
            timer_exclude: Some(target.timer_exclude),
            theme: Some(target.theme.clone()),
            update_auto: (!held.update_auto).then_some(target.update_auto),
            telemetry_enabled: (!held.telemetry).then_some(target.telemetry_enabled),
        }
    }

    pub fn record(&mut self, plan: &SideEffectPlan) {
        if let Some(on) = plan.autostart {
            self.autostart = Some(on);
        }
        if let Some(on) = plan.timer_exclude_from_capture {
            self.timer_exclude = Some(on);
        }
        if let Some(theme) = &plan.theme {
            self.theme = Some(theme.clone());
        }
        if let Some(on) = plan.update_auto {
            self.update_auto = Some(on);
        }
        if let Some(on) = plan.telemetry_enabled {
            self.telemetry_enabled = Some(on);
        }
    }
}

fn differs<T: PartialEq + Clone>(applied: &Option<T>, want: &T) -> Option<T> {
    (applied.as_ref() != Some(want)).then(|| want.clone())
}

/// 적용한 값과 목표를 비교해 다른 것만 고른다. `force_autostart`는 사용자가 자동 실행 스위치를 직접 눌렀을 때 —
/// 같은 값이어도 OS 상태를 다시 확인·적용한다.
pub fn plan(applied: &AppliedEffects, target: &RuntimeSettingsSnapshot, held: HeldKeys, force_autostart: bool) -> SideEffectPlan {
    SideEffectPlan {
        autostart: if held.autostart {
            None
        } else if force_autostart {
            Some(target.autostart)
        } else {
            differs(&applied.autostart, &target.autostart)
        },
        timer_exclude_from_capture: differs(&applied.timer_exclude, &target.timer_exclude),
        theme: differs(&applied.theme, &target.theme),
        update_auto: if held.update_auto { None } else { differs(&applied.update_auto, &target.update_auto) },
        telemetry_enabled: if held.telemetry { None } else { differs(&applied.telemetry_enabled, &target.telemetry_enabled) },
    }
}

/// 업데이트 조정자가 읽기 전용으로 시작했는데 저장소가 쓰기 가능해졌으면 한 번만 알린다.
pub fn take_writable_notice(updater_readonly: &mut bool, writable: bool) -> bool {
    if *updater_readonly && writable {
        *updater_readonly = false;
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot(autostart: bool, timer: bool, theme: &str, update_auto: bool, telemetry: bool) -> RuntimeSettingsSnapshot {
        RuntimeSettingsSnapshot {
            autostart,
            timer_exclude: timer,
            theme: theme.into(),
            update_auto,
            telemetry_enabled: telemetry,
        }
    }

    #[test]
    fn runtime_side_effects_계획은_변경된_5종만_포함한다() {
        let before = snapshot(false, false, "system", true, false);
        let after = snapshot(true, true, "dark", false, true);
        let applied = AppliedEffects::at_startup(&before, HeldKeys::default());
        assert_eq!(
            plan(&applied, &after, HeldKeys::default(), false),
            SideEffectPlan {
                autostart: Some(true),
                timer_exclude_from_capture: Some(true),
                theme: Some("dark".into()),
                update_auto: Some(false),
                telemetry_enabled: Some(true),
            }
        );
        assert_eq!(plan(&applied, &before, HeldKeys::default(), false), SideEffectPlan::default());
        // 자동 실행 스위치를 직접 누르면 같은 값이어도 다시 확인한다.
        assert_eq!(plan(&applied, &before, HeldKeys::default(), true).autostart, Some(false));
    }

    #[test]
    fn 보류한_키는_적용하지_않고_풀리면_목표로_맞춘다() {
        let target = snapshot(true, false, "system", true, true);
        let held = HeldKeys { autostart: true, telemetry: true, update_auto: true };
        let mut applied = AppliedEffects::at_startup(&target, held);
        let p = plan(&applied, &target, held, true);
        assert_eq!((p.autostart, p.telemetry_enabled, p.update_auto), (None, None, None), "보류 중에는 OS를 건드리지 않는다");
        applied.record(&p);
        // 회복해 디스크 값(모두 끔)으로 바뀌면 한 번에 맞춘다.
        let disk = snapshot(false, false, "system", false, false);
        let p = plan(&applied, &disk, HeldKeys::default(), false);
        assert_eq!((p.autostart, p.telemetry_enabled, p.update_auto), (Some(false), Some(false), Some(false)));
        applied.record(&p);
        assert_eq!(plan(&applied, &disk, HeldKeys::default(), false), SideEffectPlan::default());
    }

    #[test]
    fn 저장소가_쓰기_가능해지면_업데이트_조정자에_한_번만_알린다() {
        let mut ro = true;
        assert!(!take_writable_notice(&mut ro, false));
        assert!(take_writable_notice(&mut ro, true));
        assert!(!take_writable_notice(&mut ro, true), "한 번만");
        let mut never = false;
        assert!(!take_writable_notice(&mut never, true), "처음부터 쓰기 가능하면 알리지 않는다");
    }
}
