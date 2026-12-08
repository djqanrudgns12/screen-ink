//! 설정이 OS에 미치는 효과(로그인 자동 실행·익명 사용 통계·자동 업데이트 확인·테마·타이머 화면 캡처 제외)를
//! 지금 설정 하나에 맞춘다.
//!
//! 명령마다 시작·끝 값을 따로 찍어 비교하면 겹친 다른 명령의 미확정 값이 OS에 남고, 저장 실패로 되돌린 값은
//! OS에 다시 반영되지 않는다. 여기서는 마지막으로 OS에 적용한 값(`AppliedEffects`)을 기억해 두고, 명령이 성공하든
//! 실패하든 끝날 때와 저장소가 다시 읽혔을 때 지금 설정(목표)과 비교해 다른 것만 적용한다.
//! 잠긴 채 시작해 보류한 키(사용자가 이번 실행에서 직접 바꾸지 않은 것)는 건드리지 않는다.

use crate::setup::request_autostart;
#[cfg(any(windows, target_os = "macos"))]
use crate::{chrome, setup::LAST_THEME_DARK};
use crate::{telemetry, timer, update, Ink};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager, Runtime};

/// OS 효과를 정하는 설정 값(목표).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RuntimeSettingsSnapshot {
    pub(crate) update_auto: bool,
    pub(crate) telemetry_enabled: bool,
    pub(crate) autostart: bool,
    pub(crate) timer_exclude: bool,
    pub(crate) theme: String,
}

impl RuntimeSettingsSnapshot {
    pub(crate) fn capture(svc: &ink_app::InkService) -> Self {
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
pub(crate) struct HeldKeys {
    pub(crate) autostart: bool,
    pub(crate) telemetry: bool,
    pub(crate) update_auto: bool,
}

impl HeldKeys {
    pub(crate) fn of(svc: &ink_app::InkService) -> Self {
        Self {
            autostart: svc.runtime_key_held("general.autostart"),
            telemetry: svc.runtime_key_held("telemetry.enabled"),
            update_auto: svc.runtime_key_held("update.auto"),
        }
    }
}

/// 마지막으로 OS에 적용한 값(`None` = 아직 적용하지 않았거나 보류 중).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct AppliedEffects {
    pub(crate) autostart: Option<bool>,
    pub(crate) timer_exclude: Option<bool>,
    pub(crate) theme: Option<String>,
    pub(crate) update_auto: Option<bool>,
    pub(crate) telemetry_enabled: Option<bool>,
}

/// 이번에 OS에 적용할 것(`None` = 그대로 둔다).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SideEffectPlan {
    pub(crate) autostart: Option<bool>,
    pub(crate) timer_exclude_from_capture: Option<bool>,
    pub(crate) theme: Option<String>,
    pub(crate) update_auto: Option<bool>,
    pub(crate) telemetry_enabled: Option<bool>,
}

impl AppliedEffects {
    /// 시작 때 이미 적용한 값(보류한 키는 모름으로 둔다).
    pub(crate) fn at_startup(target: &RuntimeSettingsSnapshot, held: HeldKeys) -> Self {
        Self {
            autostart: (!held.autostart).then_some(target.autostart),
            timer_exclude: Some(target.timer_exclude),
            theme: Some(target.theme.clone()),
            update_auto: (!held.update_auto).then_some(target.update_auto),
            telemetry_enabled: (!held.telemetry).then_some(target.telemetry_enabled),
        }
    }

    pub(crate) fn record(&mut self, plan: &SideEffectPlan) {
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
pub(crate) fn plan(applied: &AppliedEffects, target: &RuntimeSettingsSnapshot, held: HeldKeys, force_autostart: bool) -> SideEffectPlan {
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

/// 앱 상태로 관리한다. `applied` 잠금을 쥔 채 목표를 읽고 적용까지 마쳐, 겹친 맞추기가 옛 목표를 나중에 적용하지 않게 한다.
pub(crate) struct RuntimeSync {
    applied: Mutex<AppliedEffects>,
    /// 업데이트 조정자가 읽기 전용으로 시작했는지 — 저장소가 회복되면 한 번 풀어 준다.
    updater_readonly: Mutex<bool>,
}

impl RuntimeSync {
    pub(crate) fn new(applied: AppliedEffects, updater_readonly: bool) -> Arc<Self> {
        Arc::new(Self { applied: Mutex::new(applied), updater_readonly: Mutex::new(updater_readonly) })
    }
}

/// 지금 설정에 OS 효과를 맞춘다. 서비스 잠금을 쥔 채 부르지 않는다(잠금 순서: 맞추기 → 서비스, 짧게).
/// 자동 실행을 OS에 다시 요청했으면 `true`(안내 문구가 바뀌었을 수 있다).
pub(crate) fn reconcile<R: Runtime>(app: &AppHandle<R>, force_autostart: bool) -> bool {
    let Some(sync) = app.try_state::<Arc<RuntimeSync>>() else { return false };
    let mut applied = sync.applied.lock().unwrap_or_else(|e| e.into_inner());
    let (target, held, writable, vault_policy) = {
        let ink = app.state::<Ink>();
        let svc = ink.lock();
        (
            RuntimeSettingsSnapshot::capture(&svc),
            HeldKeys::of(&svc),
            !svc.is_readonly(),
            ink_domain::vault::VaultPolicy::from_settings(svc.settings()),
        )
    };
    let p = plan(&applied, &target, held, force_autostart);
    apply(app, &p);
    applied.record(&p);
    drop(applied);
    crate::clipboard_vault::sync_policy(app, vault_policy);
    if take_writable_notice(&mut sync.updater_readonly.lock().unwrap_or_else(|e| e.into_inner()), writable) {
        update::set_store_writable(app);
    }
    p.autostart.is_some()
}

/// 업데이트 조정자가 읽기 전용으로 시작했는데 저장소가 쓰기 가능해졌으면 한 번만 알린다.
fn take_writable_notice(updater_readonly: &mut bool, writable: bool) -> bool {
    if *updater_readonly && writable {
        *updater_readonly = false;
        return true;
    }
    false
}

fn apply<R: Runtime>(app: &AppHandle<R>, p: &SideEffectPlan) {
    if let Some(on) = p.telemetry_enabled {
        if let Some(t) = app.try_state::<Arc<telemetry::NativeTelemetry>>() {
            t.set_enabled(on);
        }
    }
    if let Some(on) = p.timer_exclude_from_capture {
        timer::apply_capture_exclude_all(app, on);
    }
    if let Some(theme) = &p.theme {
        #[cfg(any(windows, target_os = "macos"))]
        LAST_THEME_DARK.store(i8::from(chrome::resolve_dark(theme)), std::sync::atomic::Ordering::SeqCst);
        #[cfg(not(any(windows, target_os = "macos")))]
        let _ = theme;
    }
    if let Some(on) = p.update_auto {
        update::set_auto_enabled(app, on);
    }
    if let Some(on) = p.autostart {
        // 계획한 값 그대로 요청한다(기록한 적용 값 = 요청 값). 자동 실행 워커는 마지막 요청만 OS에 반영한다.
        request_autostart(app, on);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ink_app::{InkService, SettingUpdateStep, StoreAck, StoreError, UpdateResult};
    use ink_domain::shortcuts::Platform;
    use ink_platform_fake::FakeWorld;
    use serde_json::{json, Value};
    use std::sync::mpsc;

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

    /// 지정한 순번의 쓰기만 실패시키는 가짜 디스크.
    #[derive(Clone)]
    struct FlakyDisk {
        disk: ink_platform_fake::MemoryStore,
        fail: std::sync::Arc<std::sync::Mutex<(usize, Vec<usize>)>>,
    }

    impl ink_app::SettingsStore for FlakyDisk {
        fn load(&mut self) -> ink_app::Loaded {
            self.disk.load()
        }

        fn save_section(&mut self, name: &str, data: &Value) -> Result<(), StoreError> {
            let fail = {
                let mut g = self.fail.lock().unwrap();
                g.0 += 1;
                let n = g.0;
                g.1.contains(&n)
            };
            if fail {
                return Err(StoreError::Io("injected disk failure".into()));
            }
            self.disk.save_section(name, data)
        }

        fn location(&self) -> ink_app::StoreLocation {
            self.disk.location()
        }
    }

    fn ack() -> (StoreAck, mpsc::Receiver<Result<(), StoreError>>) {
        let (tx, rx) = mpsc::sync_channel(1);
        (
            Box::new(move |r| {
                let _ = tx.send(r);
            }),
            rx,
        )
    }

    /// 서비스와 OS 적용 기록. 명령 하나가 끝날 때마다(성공·실패 모두) 맞추기를 돈다.
    struct Rig {
        svc: InkService,
        os: AppliedEffects,
        fail: std::sync::Arc<std::sync::Mutex<(usize, Vec<usize>)>>,
    }

    impl Rig {
        fn new() -> Self {
            let w = FakeWorld::new();
            // 기존 사용자(마법사 완료)로 시작해 시작 때 저장이 끼지 않게 한다.
            w.store.0.lock().unwrap().file = Some(json!({
                "schemaVersion": 3,
                "sections": { "settings": { "revision": 1, "data": { "values": { "onboarding.state": "completed", "onboarding.done": true }, "shortcuts": {} } } }
            }));
            let fail = std::sync::Arc::new(std::sync::Mutex::new((0, Vec::new())));
            let store = FlakyDisk { disk: w.store.clone(), fail: std::sync::Arc::clone(&fail) };
            let mut svc = InkService::new(w.ports_with_store(Box::new(store)), Platform::Win, "test");
            svc.start();
            let os = AppliedEffects::at_startup(&RuntimeSettingsSnapshot::capture(&svc), HeldKeys::of(&svc));
            fail.lock().unwrap().0 = 0;
            Rig { svc, os, fail }
        }

        /// 명령이 끝난 뒤 맞추기(실제 앱의 `reconcile`과 같은 계획·기록, OS 대신 기록에 적용).
        fn settle(&mut self) {
            let target = RuntimeSettingsSnapshot::capture(&self.svc);
            let p = plan(&self.os, &target, HeldKeys::of(&self.svc), false);
            self.os.record(&p);
        }

        fn os_matches_settings(&self) -> bool {
            self.os == AppliedEffects::at_startup(&RuntimeSettingsSnapshot::capture(&self.svc), HeldKeys::default())
        }
    }

    enum Pending {
        Update(ink_app::PendingSettingUpdate, mpsc::Receiver<Result<(), StoreError>>),
        Done,
    }

    fn begin_update(rig: &mut Rig, path: &str, value: Value) -> Pending {
        let (a, rx) = ack();
        match rig.svc.begin_update_setting_with_ack(path, &value, a) {
            SettingUpdateStep::Done(_) => Pending::Done,
            SettingUpdateStep::Pending(p) => Pending::Update(p, rx),
        }
    }

    fn finish(rig: &mut Rig, p: Pending) -> Option<UpdateResult> {
        let out = match p {
            Pending::Update(p, rx) => Some(rig.svc.finish_update_setting(p, rx.recv().unwrap())),
            Pending::Done => None,
        };
        rig.settle();
        out
    }

    #[test]
    fn 겹친_두_명령_중_뒤_명령이_실패하면_os_값도_되돌린다() {
        let mut rig = Rig::new();
        let tel = rig.svc.settings().bool("telemetry.enabled");
        let auto = rig.svc.settings().bool("general.autostart");
        // A(자동 실행) 성공, 그 사이 시작한 B(통계)의 쓰기는 실패한다.
        rig.fail.lock().unwrap().1 = vec![2];
        let a = begin_update(&mut rig, "general.autostart", json!(!auto));
        let b = begin_update(&mut rig, "telemetry.enabled", json!(!tel));
        assert!(finish(&mut rig, a).is_some_and(|r| r.ok));
        let rb = finish(&mut rig, b).expect("B 대기");
        assert!(!rb.ok, "B는 실패해 되돌린다");
        assert_eq!(rig.svc.settings().bool("telemetry.enabled"), tel);
        assert_eq!(rig.os.telemetry_enabled, Some(tel), "되돌린 통계 값이 OS에도 남는다");
        assert_eq!(rig.os.autostart, Some(!auto));
        assert!(rig.os_matches_settings());
    }

    /// 시드 고정 의사 난수.
    struct Lcg(u64);

    impl Lcg {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            self.0 >> 33
        }

        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }
    }

    #[test]
    fn 명령_2_5개와_실패_0_2개를_섞은_1000회에서_os_적용값은_최종_설정과_같다() {
        let keys = ["general.autostart", "telemetry.enabled", "update.auto", "timer.excludeFromCapture", "general.theme"];
        let themes = ["system", "light", "dark"];
        let mut rng = Lcg(0x0005_EED5_1DE0);
        let mut mismatched = 0;
        for round in 0..1_000 {
            let mut rig = Rig::new();
            let n = 2 + rng.below(4) as usize;
            let fails = rng.below(3) as usize;
            let mut fail_at = Vec::new();
            while fail_at.len() < fails {
                let k = 1 + rng.below(n as u64) as usize;
                if !fail_at.contains(&k) {
                    fail_at.push(k);
                }
            }
            rig.fail.lock().unwrap().1 = fail_at;
            let mut pending = Vec::new();
            for _ in 0..n {
                let key = keys[rng.below(keys.len() as u64) as usize];
                let value = if key == "general.theme" {
                    json!(themes[rng.below(3) as usize])
                } else {
                    json!(!rig.svc.settings().bool(key))
                };
                pending.push(begin_update(&mut rig, key, value));
            }
            // 끝나는 순서는 무작위(늦게 돌아온 응답이 먼저 반영될 수 있다).
            while !pending.is_empty() {
                let i = rng.below(pending.len() as u64) as usize;
                let p = pending.swap_remove(i);
                let _ = finish(&mut rig, p);
            }
            if !rig.os_matches_settings() {
                mismatched += 1;
                eprintln!("round {round}: os {:?} settings {:?}", rig.os, RuntimeSettingsSnapshot::capture(&rig.svc));
            }
        }
        assert_eq!(mismatched, 0, "1,000회 중 OS 적용값이 최종 설정과 다른 횟수");
    }
}
