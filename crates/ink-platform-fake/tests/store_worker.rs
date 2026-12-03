use ink_app::lock_guard::InkLockScope;
use ink_app::package::{UpdateRecord, UpdateRecordStep};
use ink_app::service::SettingUpdateStep;
use ink_app::{
    CaptureInput, Frame, InkService, Loaded, RowStatus, SettingsStore, StoreError, StoreLocation,
    SystemEvent, WindowLayoutSave,
};
use ink_domain::geometry::{Monitor, MonitorLayout, PhysPoint, PhysRect};
use ink_domain::shortcuts::Platform;
use ink_domain::window_layout::SettingsWindowLayout;
use ink_platform_fake::FakeWorld;
use ink_store::{JsonFileStore, StoreWorker};
use serde_json::{json, Value};
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn temp_dir(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let d = std::env::temp_dir().join(format!("screen-ink-g2-{name}-{}-{nanos}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

struct FailingJsonStore {
    inner: JsonFileStore,
    saves: Arc<AtomicUsize>,
    fail_on_save: usize,
}

impl SettingsStore for FailingJsonStore {
    fn load(&mut self) -> Loaded {
        self.inner.load()
    }

    fn save_section(&mut self, name: &str, data: &Value) -> Result<(), StoreError> {
        let count = self.saves.fetch_add(1, Ordering::SeqCst) + 1;
        if count == self.fail_on_save {
            return Err(StoreError::Io("injected disk failure".into()));
        }
        self.inner.save_section(name, data)
    }

    fn location(&self) -> StoreLocation {
        self.inner.location()
    }
}

#[test]
fn twenty_setting_updates_with_injected_failure_and_immediate_shutdown_reload() {
    let dir = temp_dir("twenty-updates");
    let saves2 = Arc::new(AtomicUsize::new(0));
    let inner2 = FailingJsonStore {
        inner: JsonFileStore::new(&dir, false),
        saves: Arc::clone(&saves2),
        // 처음 설치는 시작 마법사를 화면에서 확인하기 전에는 디스크에 쓰지 않으므로 시작 때 저장이 없다.
        // 1..=9: 1~9회차, 10: 10회차(실패 대상)
        fail_on_save: 10,
    };
    let (worker2, handle2) = StoreWorker::new(Box::new(inner2));
    let w2 = FakeWorld::new();
    let mut svc2 = InkService::new(w2.ports_with_store(Box::new(worker2)), Platform::Win, "0.1.0-test");
    handle2.flush();

    let mut failed_update_seen = false;
    for i in 1..=20 {
        let (path, val) = if i == 10 {
            ("draw.color", json!("B"))
        } else {
            ("draw.width", json!(i))
        };
        let (tx, rx) = mpsc::sync_channel(1);
        let step = svc2.begin_update_setting_with_ack(
            path,
            &val,
            Box::new(move |res| {
                let _ = tx.send(res);
            }),
        );
        let res = match step {
            SettingUpdateStep::Done(r) => *r,
            SettingUpdateStep::Pending(pending) => {
                let ack = rx.recv().unwrap();
                svc2.finish_update_setting(pending, ack)
            }
        };
        if i == 10 {
            assert!(!res.ok, "10회차 주입 실패는 ok=false여야 한다");
            assert_eq!(res.state.settings.get("draw.color"), Some(&json!("R")), "실패 건은 이전 값으로 롤백되어야 한다");
            failed_update_seen = true;
        } else {
            assert!(res.ok, "i={i} 실패: {:?}", res.error);
        }
    }
    assert!(failed_update_seen);
    assert!(w2.notifier.0.lock().unwrap().states >= 20);

    // 즉시 종료 flush 후 새 서비스로 디스크 재로드
    handle2.flush_and_join();
    drop(svc2);

    let (reloaded_worker, reloaded_handle) = StoreWorker::open_json(&dir, false);
    let w3 = FakeWorld::new();
    let svc3 = InkService::new(w3.ports_with_store(Box::new(reloaded_worker)), Platform::Win, "0.1.0-test");
    assert_eq!(svc3.settings().get("draw.width"), Some(&json!(20)), "마지막 변경 값이 보존되어야 한다");
    assert_eq!(svc3.settings().get("draw.color"), Some(&json!("R")), "실패한 10회차 키는 롤백 상태여야 한다");
    reloaded_handle.flush_and_join();
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn ink_lock_hold_time_under_io_stress() {
    let w = FakeWorld::new();
    w.store.0.lock().unwrap().write_delay = Duration::from_millis(200);
    let (worker, handle) = StoreWorker::new(Box::new(w.store.clone()));
    let mut svc = InkService::new(w.ports_with_store(Box::new(worker)), Platform::Win, "0.1.0-test");
    handle.flush();
    // 기동 시 초기 get_state(i18n OnceLock 워밍업)가 이미 끝난 정상 실행 상태를 기준으로 측정한다.
    let _ = svc.state();

    fn measure_lock<F: FnOnce()>(label: &str, max_hold: &mut Duration, rebuilds_full_state: bool, f: F) {
        // 순수 저장 큐잉 경로는 debug/release 모두 5 ms 이내여야 한다.
        // 73개 단축키 슬롯 전체를 재평가하는 state() 스냅숏 구축은 비최적화 debug 빌드에서만 CPU 5~8ms가 걸릴 수 있다(릴리스는 5ms 이내).
        let budget_ms = if rebuilds_full_state && cfg!(debug_assertions) { 25 } else { 5 };
        let start = Instant::now();
        {
            let _lock = InkLockScope::enter();
            f();
        }
        let elapsed = start.elapsed();
        eprintln!("perf-g2 lock hold [{label}]: {:.3} ms (budget {budget_ms} ms)", elapsed.as_secs_f64() * 1000.0);
        assert!(
            elapsed <= Duration::from_millis(budget_ms),
            "{label} 잠금 보유 시간이 {budget_ms}ms 예산을 초과함: {:?}",
            elapsed
        );
        if elapsed > *max_hold {
            *max_hold = elapsed;
        }
    }

    let mut max_hold = Duration::ZERO;

    // 1) 설정 변경(200ms 저장소 지연 주입 하에서 begin + finish 잠금 구간)
    let (tx1, rx1) = mpsc::sync_channel(1);
    let mut step_opt = None;
    measure_lock("begin_update_setting", &mut max_hold, false, || {
        step_opt = Some(svc.begin_update_setting_with_ack(
            "draw.width",
            &json!(14),
            Box::new(move |r| {
                let _ = tx1.send(r);
            }),
        ));
    });
    let ack1 = rx1.recv().unwrap();
    measure_lock("finish_update_setting", &mut max_hold, true, || {
        if let Some(SettingUpdateStep::Pending(p)) = step_opt.take() {
            let r = svc.finish_update_setting(p, ack1);
            assert!(r.ok);
        }
    });

    // 2) 업데이트 기록 저장
    let (tx2, rx2) = mpsc::sync_channel(1);
    let mut rec_step = None;
    measure_lock("begin_update_record", &mut max_hold, false, || {
        rec_step = Some(
            svc.begin_update_record_with_ack(
                UpdateRecord::LastReleaseSeq(99),
                Box::new(move |r| {
                    let _ = tx2.send(r);
                }),
            )
            .unwrap(),
        );
    });
    let ack2 = rx2.recv().unwrap();
    measure_lock("finish_update_record", &mut max_hold, false, || {
        if let Some(UpdateRecordStep::Pending(p)) = rec_step.take() {
            svc.finish_update_record(p, ack2).unwrap();
        }
    });

    // 3) 설정 창 위치 저장 + 범위 기록 지우기
    measure_lock("save_settings_window_layout", &mut max_hold, false, || {
        let saved = svc.save_settings_window_layout(SettingsWindowLayout {
            width: 960.0,
            height: 640.0,
            offset_x: 10.0,
            offset_y: 10.0,
            maximized: false,
            monitor: None,
        });
        assert_eq!(saved, WindowLayoutSave::Saved);
    });
    measure_lock("clear_ranges", &mut max_hold, true, || {
        let _ = svc.clear_ranges();
    });

    eprintln!("perf-g2 max lock hold under 200ms store stress: {:.3} ms", max_hold.as_secs_f64() * 1000.0);
    handle.flush_and_join();
}

#[test]
fn e2e_15_future_schema_and_invalid_import_preserve_original_file() {
    let dir = temp_dir("e2e15");
    let settings_path = dir.join(ink_store::FILE_NAME);
    let original = br#"{"schemaVersion":4,"sections":{"settings":{"revision":2,"data":{"values":{"draw.width":7}}}}}"#;
    fs::write(&settings_path, original).unwrap();
    let original_mtime = fs::metadata(&settings_path).unwrap().modified().unwrap();

    let (worker, handle) = StoreWorker::open_json(&dir, false);
    let w = FakeWorld::new();
    let mut svc = InkService::new(w.ports_with_store(Box::new(worker)), Platform::Win, "0.1.0-test");
    assert!(svc.is_readonly());

    // 상위 스키마 읽기 전용 모드에서 기록 지우기·설정 변경·창 위치 저장
    assert_eq!(svc.clear_ranges(), 0);
    let _ = svc.update_setting("draw.width", &json!(12));
    assert_eq!(
        svc.save_settings_window_layout(SettingsWindowLayout {
            width: 900.0,
            height: 600.0,
            offset_x: 0.0,
            offset_y: 0.0,
            maximized: false,
            monitor: None,
        }),
        WindowLayoutSave::Readonly
    );

    // version: 0 · 2^32 · 비객체 가져오기 → 전부 오류 반환
    for bad in [
        json!({ "schemaVersion": 0, "settings": { "values": {} } }),
        json!({ "schemaVersion": 1u64 << 32, "settings": { "values": {} } }),
        json!({ "schemaVersion": 3, "settings": null }),
        json!({ "schemaVersion": 3, "settings": { "values": [] } }),
        json!({ "schemaVersion": 3, "settings": { "values": {}, "shortcuts": [] } }),
    ] {
        let preview = svc.preview_import(&bad);
        assert!(!preview.ok, "bad={bad}");
        let res = svc.apply_import(&bad);
        assert!(!res.ok, "bad={bad}");
    }

    handle.flush_and_join();
    assert_eq!(fs::read(&settings_path).unwrap(), original);
    assert_eq!(fs::metadata(&settings_path).unwrap().modified().unwrap(), original_mtime);
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn transient_io_error_never_resets_settings() {
    let dir = temp_dir("perm-denied");
    let path = dir.join(ink_store::FILE_NAME);
    let original = br#"{"schemaVersion":3,"sections":{"settings":{"revision":1,"data":{"values":{"draw.width":15}}}}}"#;
    fs::write(&path, original).unwrap();

    // 실제 파일 권한 거부(chmod 000) 상태로 기동해도 .broken-* 생성·기본값 덮어쓰기 0
    let mut perms = fs::metadata(&path).unwrap().permissions();
    perms.set_mode(0o000);
    fs::set_permissions(&path, perms).unwrap();

    let (worker, handle) = StoreWorker::open_json(&dir, false);
    let w = FakeWorld::new();
    let svc = InkService::new(w.ports_with_store(Box::new(worker)), Platform::Win, "0.1.0-test");
    assert!(svc.is_readonly());
    handle.flush_and_join();

    let mut restore = fs::metadata(&path).unwrap().permissions();
    restore.set_mode(0o644);
    fs::set_permissions(&path, restore).unwrap();

    assert_eq!(fs::read(&path).unwrap(), original);
    assert!(!fs::read_dir(&dir)
        .unwrap()
        .any(|e| e.unwrap().file_name().to_string_lossy().contains(".broken-")));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn c2_28_shortcut_confirmed_free_and_rollback() {
    let w = FakeWorld::new();
    w.running(&["snipaste.exe"]);
    let mut svc = InkService::new(w.ports(), Platform::Win, "0.1.0-test");
    svc.start();

    // Snipaste가 실행 중이어도 실제로 F1 등록이 성공해 있는 슬롯을 동일 키 F1으로 재입력하면 거짓 충돌(Conflict/Snipaste)이 나지 않는다.
    let re_enter = svc.set_shortcut("region", "F1");
    assert!(re_enter.ok);
    assert_ne!(re_enter.status, RowStatus::Conflict);
    assert!(!re_enter.reason.as_deref().unwrap_or("").contains("Snipaste"));

    // 저장 실패 시 OS 단축키 등록과 설정이 이전 값으로 롤백된다.
    w.store.0.lock().unwrap().fail_writes = true;
    let failed = svc.set_shortcut("region", "Alt+Q");
    assert!(!failed.ok);
    assert_eq!(svc.settings().shortcut("region"), "F1");
    assert!(w.is_registered("F1"));
    assert!(!w.is_registered("Alt+Q"));
}

#[test]
#[should_panic(expected = "Ink::lock()")]
fn lock_enforcement_debug_assert_panics_under_ink_lock() {
    let dir = temp_dir("lock-panic");
    let mut store = JsonFileStore::new(&dir, false);
    let _lock = InkLockScope::enter();
    let _ = store.save_section("settings", &json!({}));
}

#[test]
fn b05_recent_thumbnail_lifecycle() {
    let w = FakeWorld::new();
    let fhd = PhysRect::new(0, 0, 1920, 1080);
    {
        let mut s = w.screen.0.lock().unwrap();
        s.layout = MonitorLayout::new(vec![Monitor {
            id: 0,
            bounds: fhd,
            work: PhysRect::new(0, 0, 1920, 1040),
            scale: 1.0,
            primary: true,
        }]);
        s.frames = Some(vec![Frame {
            monitor_id: 0,
            width: 1920,
            height: 1080,
            bgra: Arc::new(vec![90u8; 1920 * 1080 * 4]),
        }]);
        s.cursor = PhysPoint { x: 200, y: 200 };
    }
    let mut svc = InkService::new(w.ports(), Platform::Win, "0.1.0-test");
    svc.start();
    svc.on_hotkey("region");
    svc.capture_input(CaptureInput::Move { x: 240, y: 240 });
    svc.capture_input(CaptureInput::Key {
        key: "Enter".into(),
        code: "Enter".into(),
        ctrl: false,
        shift: false,
        alt: false,
        meta: false,
    });

    assert_eq!(svc.state().recent_captures.len(), 1);
    assert_eq!(w.overlay.0.lock().unwrap().recent_thumbnails.len(), 1);

    // 잠금 이벤트로 최근 캡처 정리 시 OverlayHost의 썸네일 저장소도 비워진다.
    svc.on_system_event(SystemEvent::Lock);
    assert!(svc.state().recent_captures.is_empty());
    assert!(w.overlay.0.lock().unwrap().recent_thumbnails.is_empty());
}

/// 저장 워커 위에서 1단계(잠금 안 예약) → 워커 완료 → 2단계 반영을 한 번에 돈다.
fn update_through_worker(svc: &mut InkService, path: &str, value: Value) -> ink_app::UpdateResult {
    let (tx, rx) = mpsc::sync_channel(1);
    match svc.begin_update_setting_with_ack(path, &value, Box::new(move |res| {
        let _ = tx.send(res);
    })) {
        SettingUpdateStep::Done(r) => *r,
        SettingUpdateStep::Pending(p) => {
            let res = rx.recv_timeout(Duration::from_secs(5)).expect("저장 워커 응답 없음");
            svc.finish_update_setting(p, res)
        }
    }
}

fn shortcut_through_worker(svc: &mut InkService, id: &str, combo: &str) -> ink_app::SetShortcutResult {
    let (tx, rx) = mpsc::sync_channel(1);
    match svc.begin_set_shortcut_with_ack(id, combo, Box::new(move |res| {
        let _ = tx.send(res);
    })) {
        ink_app::SetShortcutStep::Done(r) => r,
        ink_app::SetShortcutStep::Pending(p) => {
            let res = rx.recv_timeout(Duration::from_secs(5)).expect("저장 워커 응답 없음");
            svc.finish_set_shortcut(p, res)
        }
    }
}

fn disk_value(w: &FakeWorld, key: &str) -> Value {
    w.saved()
        .map(|f| f["sections"]["settings"]["data"]["values"][key].clone())
        .unwrap_or(Value::Null)
}

#[test]
fn 마법사_시도_기록은_돌아오기_전에_디스크에_있다() {
    let w = FakeWorld::new();
    w.store.0.lock().unwrap().write_delay = Duration::from_millis(100);
    let (worker, handle) = StoreWorker::new(Box::new(w.store.clone()));
    let mut svc = InkService::new(w.ports_with_store(Box::new(worker)), Platform::Win, "0.1.0-test");
    assert_eq!(svc.startup_wizard_trigger(), ink_app::StartupWizardTrigger::FreshInstall);
    assert!(w.saved().is_none(), "처음 설치는 화면 확인 전 디스크에 쓰지 않는다");

    assert_eq!(svc.record_wizard_attempt(), ink_app::WizardAttemptResult::Proceed(1));
    // 창을 만들기 전(= 돌아온 직후)에 시도 횟수가 디스크에 있어야 창을 만들다 죽어도 3회 상한이 작동한다.
    assert_eq!(disk_value(&w, "onboarding.attempts"), json!(1));
    assert_eq!(disk_value(&w, "onboarding.state"), json!("pending"));
    handle.flush_and_join();
}

#[test]
fn 마법사_중_설정과_단축키_변경은_본_것으로_확정된다() {
    for via_shortcut in [false, true] {
        let w = FakeWorld::new();
        let (worker, handle) = StoreWorker::new(Box::new(w.store.clone()));
        let mut svc = InkService::new(w.ports_with_store(Box::new(worker)), Platform::Win, "0.1.0-test");
        svc.start();
        assert_eq!(svc.record_wizard_attempt(), ink_app::WizardAttemptResult::Proceed(1));
        // 창이 뜨기 전 변경은 본 것으로 치지 않는다.
        assert!(update_through_worker(&mut svc, "draw.width", json!(6)).ok);
        assert_eq!(svc.settings().str("onboarding.state"), "pending");
        svc.wizard_rendered();
        if via_shortcut {
            assert!(shortcut_through_worker(&mut svc, "region", "Ctrl+Alt+7").ok);
        } else {
            assert!(update_through_worker(&mut svc, "draw.width", json!(8)).ok);
        }
        assert_eq!(svc.settings().str("onboarding.state"), "shown", "via_shortcut={via_shortcut}");
        assert!(svc.settings().bool("onboarding.done"));
        handle.flush();
        assert_eq!(disk_value(&w, "onboarding.state"), json!("shown"), "같은 저장에 함께 실린다");
        assert_eq!(disk_value(&w, "onboarding.done"), json!(true));
        handle.flush_and_join();

        let next = InkService::new(w.ports(), Platform::Win, "0.1.0-test");
        assert_eq!(next.startup_wizard_trigger(), ink_app::StartupWizardTrigger::Silent, "다음 실행에 다시 뜨지 않는다");
    }
}

#[test]
fn 모두_처음으로는_대기_마법사를_닫음으로_바꾼다() {
    let w = FakeWorld::new();
    let (worker, handle) = StoreWorker::new(Box::new(w.store.clone()));
    // 로그인 자동 실행으로 시작한 새 사용자 — 마법사는 미뤄져 기다리는 중이다.
    let mut svc = InkService::new_with_context(
        w.ports_with_store(Box::new(worker)),
        Platform::Win,
        "0.1.0-test",
        ink_app::StartupContext { autostart_launch: true, ..Default::default() },
    );
    assert_eq!(svc.settings().str("onboarding.state"), "pending");
    let (tx, rx) = mpsc::sync_channel(1);
    match svc.begin_reset_all_with_ack(Box::new(move |res| {
        let _ = tx.send(res);
    })) {
        ink_app::ResetAllStep::Done(_) => {}
        ink_app::ResetAllStep::Pending(p) => {
            let res = rx.recv_timeout(Duration::from_secs(5)).unwrap();
            let _ = svc.finish_reset_all(p, res);
        }
    }
    assert_eq!(svc.settings().str("onboarding.state"), "dismissed");
    assert!(svc.settings().bool("onboarding.done"));
    handle.flush_and_join();
    assert_eq!(disk_value(&w, "onboarding.state"), json!("dismissed"));
    let next = InkService::new(w.ports(), Platform::Win, "0.1.0-test");
    assert_eq!(next.startup_wizard_trigger(), ink_app::StartupWizardTrigger::Silent, "모두 처음으로 뒤 마법사가 다시 뜨지 않는다");
}

/// 읽는 도중 워커 스레드를 죽게 하는 저장소.
struct PanicOnLoad(FakeWorld);

impl SettingsStore for PanicOnLoad {
    fn load(&mut self) -> Loaded {
        panic!("injected panic while loading settings");
    }

    fn save_section(&mut self, name: &str, data: &Value) -> Result<(), StoreError> {
        self.0.store.clone().save_section(name, data)
    }

    fn location(&self) -> StoreLocation {
        self.0.store.location()
    }
}

#[test]
fn 워커가_로드_중_죽어도_신규_설치로_판정하지_않는다() {
    let w = FakeWorld::new();
    // 기존 사용자 파일이 있지만 워커가 읽다 죽는다.
    w.store.0.lock().unwrap().file = Some(json!({
        "schemaVersion": 3,
        "sections": { "settings": { "revision": 7, "data": { "values": { "onboarding.state": "completed", "onboarding.done": true, "draw.width": 9 }, "shortcuts": {} } } }
    }));
    let before = w.saved();
    let (worker, handle) = StoreWorker::new(Box::new(PanicOnLoad(w.clone())));
    let svc = InkService::new(w.ports_with_store(Box::new(worker)), Platform::Win, "0.1.0-test");
    assert_ne!(svc.startup_wizard_trigger(), ink_app::StartupWizardTrigger::FreshInstall, "기존 사용자에게 마법사를 띄우지 않는다");
    assert_eq!(svc.startup_wizard_decision().reason, ink_app::OnboardingReason::IoError);
    assert!(svc.is_readonly(), "처음 값으로 파일을 덮지 않게 읽기 전용");
    handle.flush_and_join();
    assert_eq!(w.saved(), before, "디스크는 그대로");
}

#[test]
fn 첫_설정_저장이_실패하면_창_위치_범위기록도_안_써서_다음_실행에_마법사가_뜬다() {
    let w = FakeWorld::new();
    // 새 사용자의 첫 쓰기(설정 구역)만 실패한다.
    w.store.0.lock().unwrap().fail_on_write_index = Some(1);
    let mut svc = InkService::new(w.ports(), Platform::Win, "0.1.0-test");
    assert_eq!(svc.startup_wizard_trigger(), ink_app::StartupWizardTrigger::FreshInstall);
    let layout = SettingsWindowLayout { width: 800.0, height: 600.0, offset_x: 10.0, offset_y: 20.0, maximized: false, monitor: None };
    assert_eq!(svc.save_settings_window_layout(layout), WindowLayoutSave::Failed);
    let file = w.saved();
    assert!(
        file.as_ref().map(|f| f["sections"]["window"].is_null()).unwrap_or(true),
        "설정 구역 없이 창 배치만 쓰지 않는다: {file:?}"
    );
    let next = InkService::new(w.ports(), Platform::Win, "0.1.0-test");
    assert_eq!(next.startup_wizard_trigger(), ink_app::StartupWizardTrigger::FreshInstall, "다음 실행에 마법사가 뜬다");
}

#[cfg(unix)]
#[test]
fn 잠김_시작의_메인_대기는_재시도_한_층이다() {
    let dir = temp_dir("locked-start-wait");
    let path = dir.join(ink_store::FILE_NAME);
    fs::write(&path, br#"{"schemaVersion":3,"sections":{"settings":{"revision":1,"data":{"values":{},"shortcuts":{}}}}}"#).unwrap();
    let mut perms = fs::metadata(&path).unwrap().permissions();
    perms.set_mode(0o000);
    fs::set_permissions(&path, perms).unwrap();
    if fs::read(&path).is_ok() {
        // 권한을 무시하는 환경(관리자 계정 등)에서는 잠김을 만들 수 없다.
        let _ = fs::remove_dir_all(&dir);
        return;
    }

    let start = Instant::now();
    let (worker, handle) = StoreWorker::new(Box::new(JsonFileStore::new(&dir, false)));
    let w = FakeWorld::new();
    let svc = InkService::new(w.ports_with_store(Box::new(worker)), Platform::Win, "0.1.0-test");
    let took = start.elapsed();
    assert!(svc.is_readonly());
    eprintln!("locked start main wait: {took:?}");
    // 재시도 한 층의 지연 합(0.55초)은 저장소 단위 시험이 결정적으로 본다. 여기서는 실제 파일·워커 경로에서
    // 두 층이 겹치던 회귀(2초 이상)만 잡게 넉넉히 둔다.
    assert!(took <= Duration::from_millis(1_500), "잠김 시작 메인 대기 {took:?}");
    handle.flush_and_join();

    let mut restore = fs::metadata(&path).unwrap().permissions();
    restore.set_mode(0o644);
    fs::set_permissions(&path, restore).unwrap();
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn 처음_설정_쓰기가_실패해도_종료_때_범위기록을_잃지_않는다() {
    let dir = temp_dir("first-write-fails-history");
    let saves = Arc::new(AtomicUsize::new(0));
    let inner = FailingJsonStore { inner: JsonFileStore::new(&dir, false), saves: Arc::clone(&saves), fail_on_save: 1 };
    let (worker, handle) = StoreWorker::new(Box::new(inner));
    let w = FakeWorld::new();
    {
        let mut s = w.screen.0.lock().unwrap();
        let fhd = PhysRect::new(0, 0, 1920, 1080);
        s.layout = MonitorLayout::new(vec![Monitor { id: 0, bounds: fhd, work: PhysRect::new(0, 0, 1920, 1040), scale: 1.0, primary: true }]);
        s.frames = Some(vec![Frame { monitor_id: 0, width: 1920, height: 1080, bgra: Arc::new(vec![90u8; 1920 * 1080 * 4]) }]);
        s.cursor = PhysPoint { x: 200, y: 200 };
    }
    let mut svc = InkService::new(w.ports_with_store(Box::new(worker)), Platform::Win, "0.1.0-test");
    svc.start();
    // 새 사용자의 첫 캡처: 설정 구역 쓰기(첫 쓰기)가 일시 실패하고 범위 기록이 뒤따른다.
    svc.on_hotkey("region");
    svc.capture_input(CaptureInput::Key { key: "Enter".into(), code: "Enter".into(), ctrl: false, shift: false, alt: false, meta: false });
    assert_eq!(svc.state().history_count, 1);
    handle.flush_and_join();
    drop(svc);

    let (reloaded, reloaded_handle) = StoreWorker::open_json(&dir, false);
    let w2 = FakeWorld::new();
    let svc2 = InkService::new(w2.ports_with_store(Box::new(reloaded)), Platform::Win, "0.1.0-test");
    assert_eq!(svc2.state().history_count, 1, "종료 때 설정 구역부터 써서 범위 기록도 남는다");
    reloaded_handle.flush_and_join();
    let _ = fs::remove_dir_all(&dir);
}
