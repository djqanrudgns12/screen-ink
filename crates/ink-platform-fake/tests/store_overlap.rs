//! 저장 워커 쓰기 실패가 다른 쓰기와 겹칠 때의 실패 계약.
//!
//! `GatedStore`는 `MemoryStore`(가짜 디스크)를 감싸 쓰기를 멈춰 두거나(일시 정지) 다음 N번·내용 조건으로
//! 실패시킨다. 쓰기 순서를 시험이 정하므로 겹침 시나리오를 결정적으로 재현한다.

use ink_app::package::UpdateRecord;
use ink_app::{
    InkService, LoadOutcome, Loaded, ResetAllStep, RowStatus, SetShortcutStep, SettingUpdateStep, SettingsStore,
    StartupWizardTrigger, StoreAck, StoreError, StoreLocation, UndoStep,
};
use ink_domain::shortcuts::{to_accelerator, Platform};
use ink_domain::window_layout::SettingsWindowLayout;
use ink_platform_fake::{FakeWorld, MemoryStore};
use ink_store::{StoreHandle, StoreWorker};
use serde_json::{json, Value};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

type FailIf = Box<dyn Fn(&str, &Value) -> bool + Send>;

#[derive(Default)]
struct GateCtl {
    paused: bool,
    entered: usize,
    fail_next: usize,
    fail_if: Option<FailIf>,
}

#[derive(Clone, Default)]
struct Gate(Arc<(Mutex<GateCtl>, Condvar)>);

impl Gate {
    fn with<T>(&self, f: impl FnOnce(&mut GateCtl) -> T) -> T {
        let (m, cv) = &*self.0;
        let mut g = m.lock().unwrap();
        let out = f(&mut g);
        cv.notify_all();
        out
    }

    fn pause(&self) -> usize {
        self.with(|g| {
            g.paused = true;
            g.entered
        })
    }

    fn resume(&self) {
        self.with(|g| g.paused = false);
    }

    fn fail_next(&self, n: usize) {
        self.with(|g| g.fail_next = n);
    }

    fn fail_if(&self, f: Option<FailIf>) {
        self.with(|g| g.fail_if = f);
    }

    /// 워커가 `n`번째 쓰기에 들어갈 때까지 기다린다(일시 정지 중이면 그 쓰기는 멈춰 있다).
    fn wait_entered(&self, n: usize) {
        let (m, cv) = &*self.0;
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut g = m.lock().unwrap();
        while g.entered < n {
            let left = deadline.saturating_duration_since(Instant::now());
            assert!(!left.is_zero(), "워커가 {n}번째 쓰기에 들어가지 않음(현재 {})", g.entered);
            g = cv.wait_timeout(g, left).unwrap().0;
        }
    }
}

struct GatedStore {
    disk: MemoryStore,
    gate: Gate,
}

impl SettingsStore for GatedStore {
    fn load(&mut self) -> Loaded {
        self.disk.load()
    }

    fn save_section(&mut self, name: &str, data: &Value) -> Result<(), StoreError> {
        let fail = {
            let (m, cv) = &*self.gate.0;
            let mut g = m.lock().unwrap();
            g.entered += 1;
            cv.notify_all();
            while g.paused {
                g = cv.wait(g).unwrap();
            }
            let by_count = if g.fail_next > 0 {
                g.fail_next -= 1;
                true
            } else {
                false
            };
            by_count || g.fail_if.as_ref().is_some_and(|f| f(name, data))
        };
        if fail {
            return Err(StoreError::Io("injected disk failure".into()));
        }
        self.disk.save_section(name, data)
    }

    fn location(&self) -> StoreLocation {
        self.disk.location()
    }
}

struct Rig {
    w: FakeWorld,
    gate: Gate,
    svc: InkService,
    handle: StoreHandle,
}

impl Rig {
    fn new() -> Self {
        Self::with_disk(None)
    }

    fn with_disk(file: Option<Value>) -> Self {
        let w = FakeWorld::new();
        w.store.0.lock().unwrap().file = file;
        let gate = Gate::default();
        let (worker, handle) = StoreWorker::new(Box::new(GatedStore { disk: w.store.clone(), gate: gate.clone() }));
        let mut svc = InkService::new(w.ports_with_store(Box::new(worker)), Platform::Win, "0.1.0-test");
        svc.start();
        handle.flush();
        Rig { w, gate, svc, handle }
    }

    fn disk_settings(&self) -> Value {
        self.w.store.0.lock().unwrap().file.as_ref().unwrap()["sections"]["settings"]["data"].clone()
    }

    fn disk_section(&self, name: &str) -> Value {
        self.w
            .store
            .0
            .lock()
            .unwrap()
            .file
            .as_ref()
            .map(|f| f["sections"][name]["data"].clone())
            .unwrap_or(Value::Null)
    }

    /// 메모리 설정과 디스크 `settings` 구역이 같은지.
    fn assert_disk_matches_memory(&self) {
        self.handle.flush();
        assert_eq!(self.disk_settings(), self.svc.settings().to_data(), "메모리와 디스크가 달라졌다");
    }

    fn update_now(&mut self, path: &str, value: Value) {
        let (ack, rx) = ack_pair();
        let r = match self.svc.begin_update_setting_with_ack(path, &value, ack) {
            SettingUpdateStep::Done(r) => *r,
            SettingUpdateStep::Pending(p) => {
                let res = rx.recv().unwrap();
                self.svc.finish_update_setting(p, res)
            }
        };
        assert!(r.ok, "{path} 변경 실패: {:?}", r.error);
        self.handle.flush();
    }

    fn set_shortcut_now(&mut self, id: &str, combo: &str) {
        let (ack, rx) = ack_pair();
        let r = match self.svc.begin_set_shortcut_with_ack(id, combo, ack) {
            SetShortcutStep::Done(r) => r,
            SetShortcutStep::Pending(p) => {
                let res = rx.recv().unwrap();
                self.svc.finish_set_shortcut(p, res)
            }
        };
        assert!(r.ok, "{id}={combo} 실패: {:?}", r.reason);
        self.handle.flush();
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.gate.resume();
        self.gate.fail_next(0);
        self.gate.fail_if(None);
        self.handle.flush_and_join();
    }
}

fn ack_pair() -> (StoreAck, mpsc::Receiver<Result<(), StoreError>>) {
    let (tx, rx) = mpsc::sync_channel(1);
    (
        Box::new(move |res| {
            let _ = tx.send(res);
        }),
        rx,
    )
}

fn recv(rx: &mpsc::Receiver<Result<(), StoreError>>) -> Result<(), StoreError> {
    rx.recv_timeout(Duration::from_secs(5)).expect("저장 워커 응답 없음")
}

fn accel(combo: &str) -> String {
    to_accelerator(combo, Platform::Win).expect("등록 가능한 키")
}

fn width(svc: &InkService) -> Value {
    svc.settings().get("draw.width").cloned().unwrap_or(Value::Null)
}

#[test]
fn 단축키_실패_뒤_같은_슬롯_새_변경이_성공하면_메모리_os_디스크가_모두_최신() {
    let mut r = Rig::new();
    r.set_shortcut_now("region", "Ctrl+Alt+7");
    assert!(r.w.is_registered(&accel("Ctrl+Alt+7")));

    let base = r.gate.pause();
    let (ack_a, rx_a) = ack_pair();
    let SetShortcutStep::Pending(pa) = r.svc.begin_set_shortcut_with_ack("region", "Ctrl+Alt+8", ack_a) else {
        panic!("A→B는 저장 대기여야 한다");
    };
    r.gate.wait_entered(base + 1);
    let (ack_b, rx_b) = ack_pair();
    let SetShortcutStep::Pending(pb) = r.svc.begin_set_shortcut_with_ack("region", "Ctrl+Alt+9", ack_b) else {
        panic!("B→C는 저장 대기여야 한다");
    };
    r.gate.fail_next(1);
    r.gate.resume();
    let res_a = recv(&rx_a);
    let res_b = recv(&rx_b);
    assert!(res_a.is_err(), "A→B 쓰기는 실패해야 한다");
    assert!(res_b.is_ok(), "B→C 쓰기는 성공해야 한다");

    let fa = r.svc.finish_set_shortcut(pa, res_a);
    assert!(!fa.ok);
    let fb = r.svc.finish_set_shortcut(pb, res_b);
    assert!(fb.ok);

    assert_eq!(r.svc.settings().shortcut("region"), "Ctrl+Alt+9", "메모리는 마지막 성공 값");
    assert!(r.w.is_registered(&accel("Ctrl+Alt+9")), "OS 등록도 마지막 성공 값");
    assert!(!r.w.is_registered(&accel("Ctrl+Alt+7")), "옛 키가 되살아나면 안 된다");
    assert!(!r.w.is_registered(&accel("Ctrl+Alt+8")));
    r.assert_disk_matches_memory();
    assert_eq!(r.disk_settings()["shortcuts"]["region"], json!("Ctrl+Alt+9"));
}

#[test]
fn 모두_초기화_실패와_그_사이_다른_쓰기_성공이_겹쳐도_메모리_디스크_일치_내부_키_보존() {
    let mut r = Rig::new();
    r.update_now("draw.width", json!(9));

    let base = r.gate.pause();
    let (ack_reset, rx_reset) = ack_pair();
    let ResetAllStep::Pending(p_reset) = r.svc.begin_reset_all_with_ack(ack_reset) else {
        panic!("모두 초기화는 저장 대기여야 한다");
    };
    r.gate.wait_entered(base + 1);
    let (ack_c, rx_c) = ack_pair();
    let SettingUpdateStep::Pending(p_c) = r.svc.begin_update_setting_with_ack("draw.color", &json!("B"), ack_c) else {
        panic!("색 변경은 저장 대기여야 한다");
    };
    r.svc.enqueue_update_record_detached(UpdateRecord::LastReleaseSeq(99));
    r.gate.fail_next(1);
    r.gate.resume();
    let res_reset = recv(&rx_reset);
    let res_c = recv(&rx_c);
    assert!(res_reset.is_err());
    assert!(res_c.is_ok());

    let _ = r.svc.finish_reset_all(p_reset, res_reset);
    let rc = r.svc.finish_update_setting(p_c, res_c);
    assert!(rc.ok);

    assert_eq!(width(&r.svc), json!(9), "초기화가 바꾼 키는 마지막 디스크 값으로 복원");
    assert_eq!(r.svc.settings().get("draw.color"), Some(&json!("B")), "그 사이 성공한 다른 키 변경은 지우지 않는다");
    assert_eq!(
        r.svc.settings().get("update.lastReleaseSeq"),
        Some(&json!(99)),
        "내부 업데이트 키는 보존"
    );
    r.assert_disk_matches_memory();
}

#[test]
fn 같은_키_연속_실패는_한_번도_저장되지_않은_값을_남기지_않는다() {
    let mut r = Rig::new();
    assert_eq!(width(&r.svc), json!(4));

    let base = r.gate.pause();
    let (ack6, rx6) = ack_pair();
    let SettingUpdateStep::Pending(p6) = r.svc.begin_update_setting_with_ack("draw.width", &json!(6), ack6) else {
        panic!("6 저장 대기");
    };
    r.gate.wait_entered(base + 1);
    let (ack8, rx8) = ack_pair();
    let SettingUpdateStep::Pending(p8) = r.svc.begin_update_setting_with_ack("draw.width", &json!(8), ack8) else {
        panic!("8 저장 대기");
    };
    r.gate.fail_next(2);
    r.gate.resume();
    let res6 = recv(&rx6);
    let res8 = recv(&rx8);
    assert!(res6.is_err() && res8.is_err());

    let r6 = r.svc.finish_update_setting(p6, res6);
    assert!(!r6.ok);
    let r8 = r.svc.finish_update_setting(p8, res8);
    assert!(!r8.ok);
    assert_eq!(width(&r.svc), json!(4), "메모리는 마지막으로 저장에 성공한 4");
    assert_eq!(r8.state.settings.get("draw.width"), Some(&json!(4)), "UI 상태도 4");
    r.assert_disk_matches_memory();
}

#[test]
fn 대기_중_비대기_쓰기가_ack_쓰기_실패에_묻혀도_결국_저장된다() {
    let mut r = Rig::new();

    let base = r.gate.pause();
    let (ack_w, rx_w) = ack_pair();
    let SettingUpdateStep::Pending(p_w) = r.svc.begin_update_setting_with_ack("draw.width", &json!(6), ack_w) else {
        panic!("너비 저장 대기");
    };
    r.gate.wait_entered(base + 1);
    // 앞선 쓰기가 디스크에 있는 동안: 비대기(내부 기록) → ack 쓰기(색)
    r.svc.enqueue_update_record_detached(UpdateRecord::LastReleaseSeq(77));
    let (ack_c, rx_c) = ack_pair();
    let SettingUpdateStep::Pending(p_c) = r.svc.begin_update_setting_with_ack("draw.color", &json!("B"), ack_c) else {
        panic!("색 저장 대기");
    };
    // 색이 B인 스냅숏만 실패
    r.gate.fail_if(Some(Box::new(|name, data| name == "settings" && data["values"]["draw.color"] == json!("B"))));
    r.gate.resume();
    let res_w = recv(&rx_w);
    let res_c = recv(&rx_c);
    assert!(res_w.is_ok());
    assert!(res_c.is_err());
    assert!(r.svc.finish_update_setting(p_w, res_w).ok);
    assert!(!r.svc.finish_update_setting(p_c, res_c).ok);

    r.handle.flush();
    let disk = r.disk_settings();
    assert_eq!(disk["values"]["update.lastReleaseSeq"], json!(77), "비대기 쓰기 내용이 디스크에 남아야 한다");
    assert_eq!(disk["values"]["draw.color"], json!("R"), "실패한 색은 롤백");
    assert_eq!(disk["values"]["draw.width"], json!(6));
    r.assert_disk_matches_memory();
}

#[test]
fn 동기_저장_실패는_감지되어_다시_쓴다() {
    let mut r = Rig::new();

    // 창 위치(비대기 저장) 실패 → 재시도로 결국 디스크에
    let layout = SettingsWindowLayout {
        width: 900.0,
        height: 640.0,
        offset_x: 12.0,
        offset_y: 34.0,
        maximized: false,
        monitor: None,
    };
    r.gate.fail_next(1);
    let _ = r.svc.save_settings_window_layout(layout.clone());
    r.handle.flush();
    assert_eq!(r.disk_section("window")["settings"]["width"], json!(900.0), "실패한 창 위치 쓰기를 다시 써야 한다");

    // 동기 경로(update_setting → save) 실패 → 재시도로 결국 디스크에
    r.gate.fail_next(1);
    let res = r.svc.update_setting("record.firstHintDone", &json!(true));
    assert!(res.ok);
    r.handle.flush();
    assert_eq!(r.disk_settings()["values"]["record.firstHintDone"], json!(true), "실패한 동기 저장을 다시 써야 한다");
    r.assert_disk_matches_memory();
}

#[test]
fn 창_위치는_ack_성공_뒤에만_저장됨으로_기억한다() {
    let mut r = Rig::new();
    let layout = SettingsWindowLayout {
        width: 777.0,
        height: 555.0,
        offset_x: 0.0,
        offset_y: 0.0,
        maximized: false,
        monitor: None,
    };
    // 실패 내용 조건: 창 구역 쓰기는 계속 실패
    r.gate.fail_if(Some(Box::new(|name, _| name == "window")));
    let _ = r.svc.save_settings_window_layout(layout.clone());
    r.handle.flush();
    assert!(r.disk_section("window").is_null());
    r.gate.fail_if(None);
    // 같은 배치를 다시 요청하면 "변경 없음"으로 건너뛰지 않고 다시 저장한다
    let again = r.svc.save_settings_window_layout(layout);
    assert_ne!(again, ink_app::WindowLayoutSave::Unchanged, "디스크에 없는 배치를 저장됨으로 착각하면 안 된다");
    r.handle.flush();
    assert_eq!(r.disk_section("window")["settings"]["width"], json!(777.0));
}

#[test]
fn 쓰기_대기_중_되돌리기는_방금_변경을_되돌린다() {
    let mut r = Rig::new();
    r.update_now("draw.width", json!(6));

    let base = r.gate.pause();
    let (ack8, rx8) = ack_pair();
    let SettingUpdateStep::Pending(p8) = r.svc.begin_update_setting_with_ack("draw.width", &json!(8), ack8) else {
        panic!("8 저장 대기");
    };
    r.gate.wait_entered(base + 1);
    let (ack_u, rx_u) = ack_pair();
    let step = r.svc.begin_undo_with_ack(ack_u);
    assert_eq!(width(&r.svc), json!(6), "대기 중 Ctrl+Z는 방금(8) 변경을 되돌린다");
    r.gate.resume();
    let res8 = recv(&rx8);
    assert!(res8.is_ok());
    assert!(r.svc.finish_update_setting(p8, res8).ok);
    match step {
        UndoStep::Pending(pu) => {
            let res_u = recv(&rx_u);
            assert!(r.svc.finish_undo(pu, res_u).ok);
        }
        UndoStep::Done(u) => assert!(u.ok),
    }
    assert_eq!(width(&r.svc), json!(6));
    r.assert_disk_matches_memory();

    // 다음 되돌리기는 그 앞(4)으로
    let (ack_u2, rx_u2) = ack_pair();
    match r.svc.begin_undo_with_ack(ack_u2) {
        UndoStep::Pending(pu) => {
            let res = recv(&rx_u2);
            assert!(r.svc.finish_undo(pu, res).ok);
        }
        UndoStep::Done(u) => assert!(u.ok),
    }
    assert_eq!(width(&r.svc), json!(4));
    r.assert_disk_matches_memory();
}

#[test]
fn 대기_중_변경이_실패하면_되돌리기_기록에서도_빠진다() {
    let mut r = Rig::new();
    r.update_now("draw.width", json!(6));

    let base = r.gate.pause();
    let (ack8, rx8) = ack_pair();
    let SettingUpdateStep::Pending(p8) = r.svc.begin_update_setting_with_ack("draw.width", &json!(8), ack8) else {
        panic!("8 저장 대기");
    };
    r.gate.wait_entered(base + 1);
    r.gate.fail_next(1);
    r.gate.resume();
    let res8 = recv(&rx8);
    assert!(!r.svc.finish_update_setting(p8, res8).ok);
    assert_eq!(width(&r.svc), json!(6));
    // 남은 되돌리기 기록은 4←6 하나뿐
    let (ack_u, rx_u) = ack_pair();
    match r.svc.begin_undo_with_ack(ack_u) {
        UndoStep::Pending(pu) => {
            let res = recv(&rx_u);
            assert!(r.svc.finish_undo(pu, res).ok);
        }
        UndoStep::Done(u) => assert!(u.ok),
    }
    assert_eq!(width(&r.svc), json!(4));
    assert!(!r.svc.can_undo());
    r.assert_disk_matches_memory();
}

#[test]
fn 시작_로드는_예전_사용자_전역_키를_기본값으로_바꾸지_않고_충돌로_표시한다() {
    let file = json!({
        "schemaVersion": 3,
        "sections": { "settings": { "revision": 1, "data": {
            "values": { "onboarding.done": true },
            "shortcuts": { "region": "F1", "window": "F1" }
        } } }
    });
    let r = Rig::with_disk(Some(file));
    assert_eq!(r.svc.settings().shortcut("region"), "F1");
    assert_eq!(r.svc.settings().shortcut("window"), "F1", "겹친 예전 키도 값은 보존");
    let state = r.svc.state();
    let row = state.shortcuts.iter().find(|row| row.id == "window").expect("window 줄");
    assert_eq!(row.status, RowStatus::Conflict, "겹침은 충돌로 표시");
}

/// 시작 읽기 I/O 오류로 읽기 전용 → 저장소가 원본을 다시 읽으면 설정을 다시 싣고 쓰기 가능으로.
#[derive(Default)]
struct RecoverCtl {
    recovering: bool,
    recovered: Option<Loaded>,
    /// 잠긴 채 시작할 때 저장소가 대신 돌려주는 파일(백업 값). 없으면 파일 없이 시작한다.
    start_file: Option<Value>,
    /// 회복 뒤 다음 N번 쓰기를 실패시킨다.
    fail_next: usize,
}

/// 다시 읽기에 성공한 원본 파일.
fn recovered_file(file: Value) -> Loaded {
    Loaded { file: Some(file), notice: None, outcome: LoadOutcome::Loaded, has_legacy_artifact: true }
}

/// 저장소가 원본을 다시 읽었다고 알린다(디스크에도 같은 내용을 둔다).
fn recover(w: &FakeWorld, ctl: &Mutex<RecoverCtl>, file: Value) {
    w.store.0.lock().unwrap().file = Some(file.clone());
    let mut c = ctl.lock().unwrap();
    c.recovering = false;
    c.recovered = Some(recovered_file(file));
}

fn settings_file(values: Value, shortcuts: Value) -> Value {
    json!({
        "schemaVersion": 3,
        "sections": { "settings": { "revision": 3, "data": { "values": values, "shortcuts": shortcuts } } }
    })
}

/// 잠긴 채 시작한 서비스(읽기 전용, 회복 대기).
fn locked_start(w: &FakeWorld, start_file: Option<Value>) -> (InkService, Arc<Mutex<RecoverCtl>>) {
    let ctl = Arc::new(Mutex::new(RecoverCtl { start_file, ..RecoverCtl::default() }));
    let store = RecoveringStore { disk: w.store.clone(), ctl: Arc::clone(&ctl) };
    let mut svc = InkService::new(w.ports_with_store(Box::new(store)), Platform::Win, "0.1.0-test");
    svc.start();
    assert!(svc.is_readonly());
    (svc, ctl)
}

struct RecoveringStore {
    disk: MemoryStore,
    ctl: Arc<Mutex<RecoverCtl>>,
}

impl SettingsStore for RecoveringStore {
    fn load(&mut self) -> Loaded {
        let mut c = self.ctl.lock().unwrap();
        c.recovering = true;
        Loaded { file: c.start_file.clone(), ..Loaded::unavailable() }
    }

    fn save_section(&mut self, name: &str, data: &Value) -> Result<(), StoreError> {
        {
            let mut c = self.ctl.lock().unwrap();
            if c.recovering {
                return Err(StoreError::Io("read-only".into()));
            }
            if c.fail_next > 0 {
                c.fail_next -= 1;
                return Err(StoreError::Io("injected disk failure".into()));
            }
        }
        self.disk.save_section(name, data)
    }

    fn recovering(&self) -> bool {
        self.ctl.lock().unwrap().recovering
    }

    fn take_recovered(&mut self) -> Option<Loaded> {
        self.ctl.lock().unwrap().recovered.take()
    }

    fn has_recovered(&self) -> bool {
        self.ctl.lock().unwrap().recovered.is_some()
    }

    fn location(&self) -> StoreLocation {
        StoreLocation { path: "memory://settings.json".into(), portable: false, read_only: self.ctl.lock().unwrap().recovering }
    }
}

#[test]
fn 읽기_io_오류는_권한_없음과_다른_알림이고_원본이_다시_읽히면_쓰기_가능으로_회복한다() {
    use ink_domain::i18n::{tr, Lang};
    let w = FakeWorld::new();
    let ctl = Arc::new(Mutex::new(RecoverCtl::default()));
    let store = RecoveringStore { disk: w.store.clone(), ctl: Arc::clone(&ctl) };
    let mut svc = InkService::new(w.ports_with_store(Box::new(store)), Platform::Win, "0.1.0-test");
    svc.start();
    assert!(svc.is_readonly());
    let notices = svc.state().notices;
    assert!(notices.contains(&tr(Lang::Ko, "store.notice.readIoError")), "{notices:?}");
    assert!(!notices.contains(&tr(Lang::Ko, "error.settings.readOnlyDir")), "권한 없음으로 알리지 않는다");
    assert_eq!(svc.next_tick_delay(), None, "회복을 기다리는 동안은 주기 틱 없이 저장소가 깨운다");

    // 원본이 다시 읽힘
    let file = json!({
        "schemaVersion": 3,
        "sections": { "settings": { "revision": 4, "data": { "values": { "draw.width": 13, "onboarding.done": true }, "shortcuts": {} } } }
    });
    {
        let mut c = ctl.lock().unwrap();
        c.recovering = false;
        c.recovered = Some(recovered_file(file));
    }
    svc.tick_at(0);
    assert!(!svc.is_readonly(), "쓰기 가능으로 돌아온다");
    assert_eq!(width(&svc), json!(13), "디스크 설정을 다시 싣는다");
    assert!(!svc.state().notices.contains(&tr(Lang::Ko, "store.notice.readIoError")));
    assert_eq!(
        w.store.0.lock().unwrap().file.as_ref().unwrap()["sections"]["settings"]["data"]["values"]["draw.width"],
        json!(13),
        "회복 직후 지금 설정을 다시 저장한다"
    );
    let r = svc.update_setting("draw.width", &json!(15));
    assert!(r.ok);
    assert_eq!(
        w.store.0.lock().unwrap().file.as_ref().unwrap()["sections"]["settings"]["data"]["values"]["draw.width"],
        json!(15)
    );
}

#[test]
fn 회복_때_마법사_상태와_공유_호환_이관은_디스크_기준이다() {
    let w = FakeWorld::new();
    let (mut svc, ctl) = locked_start(&w, None);
    assert_eq!(svc.settings().str("onboarding.state"), "legacy", "잠긴 동안은 메모리에서만 완료로 둔다");

    // 원본은 아직 시작 마법사를 기다리는 새 사용자(1회 시도), 화면 공유 호환 이관 전.
    recover(
        &w,
        &ctl,
        settings_file(
            json!({ "onboarding.state": "pending", "onboarding.attempts": 1, "onboarding.done": false, "zoom.shareCompat": false }),
            json!({}),
        ),
    );
    svc.tick_at(0);
    assert!(!svc.is_readonly());
    assert_eq!(svc.settings().str("onboarding.state"), "pending", "디스크의 기다림을 메모리 대체 값으로 덮지 않는다");
    assert!(!svc.settings().bool("onboarding.done"));
    assert_eq!(svc.settings().get("onboarding.attempts"), Some(&json!(1)));
    assert!(svc.settings().bool("zoom.shareCompat"), "공유 호환 1회 이관을 디스크 값에 다시 적용한다");
    assert_eq!(svc.startup_wizard_trigger(), StartupWizardTrigger::Silent, "이번 실행에서는 자동으로 열지 않는다");

    let disk = w.saved().unwrap();
    let values = &disk["sections"]["settings"]["data"]["values"];
    assert_eq!(values["onboarding.state"], json!("pending"));
    assert_eq!(values["onboarding.done"], json!(false));
    assert_eq!(values["zoom.shareCompat"], json!(true));
    assert_eq!(values["zoom.shareCompatDefaultV2"], json!(true));

    // 다음 실행은 다시 시작 마법사를 시도한다.
    let next = InkService::new(w.ports(), Platform::Win, "0.1.0-test");
    assert_eq!(next.startup_wizard_trigger(), StartupWizardTrigger::FreshInstall);
}

#[test]
fn 회복_때_읽기_전용_중_바꾼_설정_단축키_범위기록을_지킨다() {
    let w = FakeWorld::new();
    let old = settings_file(json!({ "onboarding.state": "completed", "onboarding.done": true, "draw.width": 4 }), json!({}));
    let (mut svc, ctl) = locked_start(&w, Some(old));
    // 읽기 전용인 동안 사용자가 바꾼 것(메모리에만 있다)
    assert!(svc.update_setting("draw.width", &json!(9)).ok);
    assert!(svc.set_shortcut("region", "Ctrl+Alt+7").ok);
    svc.on_hotkey("region");
    svc.capture_input(ink_app::CaptureInput::Key {
        key: "Enter".into(),
        code: "Enter".into(),
        ctrl: false,
        shift: false,
        alt: false,
        meta: false,
    });
    assert_eq!(svc.state().history_count, 1);

    // 원본: 다른 키는 그사이 바뀌어 있고(다른 곳에서 고친 값), 범위 기록 하나가 있다.
    let mut disk = settings_file(
        json!({ "onboarding.state": "completed", "onboarding.done": true, "draw.width": 5, "draw.color": "B" }),
        json!({}),
    );
    disk["sections"]["history"] = json!({ "revision": 1, "data": { "entries": [
        { "rect": { "x": 1, "y": 2, "w": 30, "h": 40 }, "layout": "disk", "mode": "drag", "at": 1 }
    ] } });
    recover(&w, &ctl, disk);
    svc.tick_at(0);
    assert!(!svc.is_readonly());

    assert_eq!(width(&svc), json!(9), "읽기 전용 중 바꾼 설정을 지킨다");
    assert_eq!(svc.settings().get("draw.color"), Some(&json!("B")), "이번 실행에서 안 바꾼 키는 디스크 값");
    assert_eq!(svc.settings().shortcut("region"), "Ctrl+Alt+7", "읽기 전용 중 바꾼 단축키를 지킨다");
    assert!(w.is_registered(&accel("Ctrl+Alt+7")), "OS 등록도 그대로");
    assert_eq!(svc.state().history_count, 2, "디스크 범위 기록과 이번 실행 기록을 합친다");

    let saved = w.saved().unwrap();
    assert_eq!(saved["sections"]["settings"]["data"]["values"]["draw.width"], json!(9));
    assert_eq!(saved["sections"]["settings"]["data"]["shortcuts"]["region"], json!("Ctrl+Alt+7"));
    assert_eq!(saved["sections"]["history"]["data"]["entries"].as_array().map(Vec::len), Some(2));
    assert_eq!(saved["sections"]["settings"]["data"], svc.settings().to_data(), "회복 뒤 디스크 = 메모리");
}

/// 회복 신호 경합을 재현하는 저장소: 서비스가 회복 표시·파일을 읽는 호출 사이 아무 곳에서나
/// 워커가 파일을 내려놓고 회복 표시를 끈다(`flip_at`번째 호출 직후).
struct RacyRecoverStore {
    disk: MemoryStore,
    st: Arc<Mutex<RacyState>>,
}

struct RacyState {
    recovering: bool,
    recovered: Option<Loaded>,
    file: Value,
    calls: usize,
    flip_at: usize,
}

impl RacyState {
    fn tick(&mut self) {
        self.calls += 1;
        if self.calls == self.flip_at {
            self.recovered = Some(recovered_file(self.file.clone()));
            self.recovering = false;
        }
    }
}

impl SettingsStore for RacyRecoverStore {
    fn load(&mut self) -> Loaded {
        Loaded::unavailable()
    }

    fn save_section(&mut self, name: &str, data: &Value) -> Result<(), StoreError> {
        if self.st.lock().unwrap().recovering {
            return Err(StoreError::Io("read-only".into()));
        }
        self.disk.save_section(name, data)
    }

    fn recovering(&self) -> bool {
        let mut st = self.st.lock().unwrap();
        let now = st.recovering;
        st.tick();
        now
    }

    fn take_recovered(&mut self) -> Option<Loaded> {
        let mut st = self.st.lock().unwrap();
        let now = st.recovered.take();
        st.tick();
        now
    }

    fn location(&self) -> StoreLocation {
        StoreLocation { path: "memory://settings.json".into(), portable: false, read_only: self.st.lock().unwrap().recovering }
    }
}

/// 시드 고정 의사 난수(재현 가능한 반복용).
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }
}

#[test]
fn 회복_뒤_첫_쓰기_실패는_디스크_값으로_되돌린다() {
    let w = FakeWorld::new();
    // 잠긴 동안은 백업 값(굵기 4)으로 돌고, 원본은 굵기 7이다.
    let bak = settings_file(json!({ "onboarding.state": "completed", "onboarding.done": true, "draw.width": 4 }), json!({}));
    let (mut svc, ctl) = locked_start(&w, Some(bak));
    assert_eq!(width(&svc), json!(4));
    recover(&w, &ctl, settings_file(json!({ "onboarding.state": "completed", "onboarding.done": true, "draw.width": 7 }), json!({})));
    // 회복 직후 다시 저장과 그다음 변경 저장이 모두 실패한다.
    ctl.lock().unwrap().fail_next = 2;
    svc.tick_at(0);
    assert!(!svc.is_readonly());
    assert_eq!(width(&svc), json!(7));

    let (ack, rx) = ack_pair();
    let r = match svc.begin_update_setting_with_ack("draw.width", &json!(9), ack) {
        SettingUpdateStep::Done(r) => *r,
        SettingUpdateStep::Pending(p) => svc.finish_update_setting(p, recv(&rx)),
    };
    assert!(!r.ok, "주입한 쓰기 실패");
    assert_eq!(width(&svc), json!(7), "시작 때 대체 값(4)이 아니라 디스크 값(7)으로 되돌린다");
    assert_eq!(
        w.saved().unwrap()["sections"]["settings"]["data"],
        svc.settings().to_data(),
        "실패 뒤 다시 저장으로 디스크 = 메모리"
    );
}

#[test]
fn 회복_표시와_파일_사이를_보아도_회복을_놓치지_않는다() {
    let mut rng = Lcg(0x5EED_0001);
    let mut missed = 0;
    for round in 0..1_000 {
        let w = FakeWorld::new();
        let file = settings_file(json!({ "onboarding.state": "completed", "onboarding.done": true, "draw.width": 11 }), json!({}));
        let st = Arc::new(Mutex::new(RacyState {
            recovering: true,
            recovered: None,
            file,
            calls: 0,
            flip_at: usize::MAX,
        }));
        let store = RacyRecoverStore { disk: w.store.clone(), st: Arc::clone(&st) };
        let mut svc = InkService::new(w.ports_with_store(Box::new(store)), Platform::Win, "0.1.0-test");
        assert!(svc.is_readonly());
        {
            let mut g = st.lock().unwrap();
            g.calls = 0;
            g.flip_at = 1 + (rng.next() % 6) as usize;
        }
        for _ in 0..8 {
            svc.tick_at(0);
        }
        if svc.is_readonly() || width(&svc) != json!(11) {
            missed += 1;
            eprintln!("round {round}: flip_at {} missed", st.lock().unwrap().flip_at);
        }
    }
    assert_eq!(missed, 0, "1,000회 중 회복 신호를 놓친 횟수");
}

#[test]
fn 잠김_시작은_os_부수효과를_보류하고_회복하면_디스크_값으로_맞춘다() {
    let w = FakeWorld::new();
    // 백업에는 예전 값(자동 실행·통계 켬)이 남아 있고, 원본은 둘 다 끈 상태다.
    let bak = settings_file(
        json!({ "onboarding.state": "completed", "onboarding.done": true, "general.autostart": true, "telemetry.enabled": true }),
        json!({}),
    );
    let (mut svc, ctl) = locked_start(&w, Some(bak));
    assert!(svc.runtime_effects_held(), "잠긴 채 시작하면 OS 반영을 보류한다");
    assert!(svc.runtime_key_held("general.autostart") && svc.runtime_key_held("telemetry.enabled"));
    assert_eq!(svc.startup_wizard_trigger(), StartupWizardTrigger::Silent);
    assert!(!svc.take_runtime_resync());

    recover(
        &w,
        &ctl,
        settings_file(
            json!({ "onboarding.state": "completed", "onboarding.done": true, "general.autostart": false, "telemetry.enabled": false }),
            json!({}),
        ),
    );
    svc.tick_at(0);
    assert!(!svc.is_readonly());
    assert!(!svc.runtime_effects_held(), "회복하면 보류를 푼다");
    assert!(!svc.runtime_key_held("general.autostart"));
    assert!(!svc.settings().bool("general.autostart"), "디스크 값으로 맞춘다");
    assert!(!svc.settings().bool("telemetry.enabled"));
    assert!(svc.take_runtime_resync(), "OS 효과를 디스크 값으로 다시 맞추라는 신호");
    assert!(!svc.take_runtime_resync(), "신호는 한 번만");
}

#[test]
fn 잠긴_동안_사용자가_직접_바꾼_키는_보류하지_않는다() {
    let w = FakeWorld::new();
    let (mut svc, _ctl) = locked_start(&w, None);
    assert!(svc.runtime_key_held("telemetry.enabled"));
    let now = svc.settings().bool("telemetry.enabled");
    assert!(svc.update_setting("telemetry.enabled", &json!(!now)).ok);
    assert!(!svc.runtime_key_held("telemetry.enabled"), "사용자가 고른 값은 바로 OS에 반영한다");
    assert!(svc.runtime_key_held("general.autostart"), "안 바꾼 키는 계속 보류");
}

#[test]
fn 단축키_실패_롤백은_다른_칸이_쓰는_키로_되돌리지_않는다() {
    let mut r = Rig::new();
    r.set_shortcut_now("region", "Ctrl+Alt+7");

    // A: region을 옮기는 쓰기(나중에 실패) — 그사이 B: 비게 된 원래 키를 window가 가져간다(성공).
    let base = r.gate.pause();
    let (ack_a, rx_a) = ack_pair();
    let SetShortcutStep::Pending(pa) = r.svc.begin_set_shortcut_with_ack("region", "Ctrl+Alt+8", ack_a) else {
        panic!("A는 저장 대기여야 한다");
    };
    r.gate.wait_entered(base + 1);
    let (ack_b, rx_b) = ack_pair();
    let SetShortcutStep::Pending(pb) = r.svc.begin_set_shortcut_with_ack("window", "Ctrl+Alt+7", ack_b) else {
        panic!("B는 저장 대기여야 한다");
    };
    r.gate.fail_next(1);
    r.gate.resume();
    let (res_a, res_b) = (recv(&rx_a), recv(&rx_b));
    assert!(res_a.is_err() && res_b.is_ok());
    let _ = r.svc.finish_set_shortcut(pa, res_a);
    assert!(r.svc.finish_set_shortcut(pb, res_b).ok);

    let region = r.svc.settings().shortcut("region").to_string();
    let window = r.svc.settings().shortcut("window").to_string();
    assert_ne!(region, window, "두 칸이 같은 키를 갖지 않는다");
    assert_eq!(window, "Ctrl+Alt+7");
    assert!(r.w.is_registered(&accel("Ctrl+Alt+7")));
    let kept_text = ink_domain::i18n::tr(ink_domain::i18n::Lang::Ko, "island.settings.shortcutKeptOnConflict");
    let islands = r.w.notifier.0.lock().unwrap().islands.clone();
    assert_eq!(
        islands.iter().rev().find(|e| e.kind == ink_app::IslandKind::Problem).map(|e| e.text.clone()),
        Some(kept_text),
        "지금 키를 둔 이유 안내가 일반 저장 실패 안내에 덮이지 않는다"
    );
    r.assert_disk_matches_memory();

    // 다음 실행: 같은 키 0, 등록 실패 0
    let disk = r.w.saved();
    let w2 = FakeWorld::new();
    w2.store.0.lock().unwrap().file = disk;
    let mut next = InkService::new(w2.ports(), Platform::Win, "0.1.0-test");
    next.start();
    let rows = next.state().shortcuts;
    assert_eq!(rows.iter().filter(|row| row.status == RowStatus::Conflict).count(), 0, "다음 실행 충돌 0");
}

#[test]
fn 중간_실패_기록은_다음_기록으로_이월된다() {
    let mut r = Rig::new();
    r.update_now("draw.width", json!(4));
    r.svc.begin_settings_session();

    // 4 → 5(실패) → 6(성공): 되돌리기 한 번에 실패 전 값 4로 간다.
    let base = r.gate.pause();
    let (ack_a, rx_a) = ack_pair();
    let SettingUpdateStep::Pending(pa) = r.svc.begin_update_setting_with_ack("draw.width", &json!(5), ack_a) else {
        panic!("A는 저장 대기여야 한다");
    };
    r.gate.wait_entered(base + 1);
    let (ack_b, rx_b) = ack_pair();
    let SettingUpdateStep::Pending(pb) = r.svc.begin_update_setting_with_ack("draw.width", &json!(6), ack_b) else {
        panic!("B는 저장 대기여야 한다");
    };
    r.gate.fail_next(1);
    r.gate.resume();
    let (res_a, res_b) = (recv(&rx_a), recv(&rx_b));
    assert!(res_a.is_err() && res_b.is_ok());
    assert!(!r.svc.finish_update_setting(pa, res_a).ok);
    assert!(r.svc.finish_update_setting(pb, res_b).ok);
    assert_eq!(width(&r.svc), json!(6));

    let (ack_u, rx_u) = ack_pair();
    let u = match r.svc.begin_undo_with_ack(ack_u) {
        UndoStep::Done(u) => *u,
        UndoStep::Pending(p) => r.svc.finish_undo(p, recv(&rx_u)),
    };
    assert!(u.ok);
    assert_eq!(width(&r.svc), json!(4), "저장된 적 없는 5가 아니라 실패 전 값 4로");
    r.assert_disk_matches_memory();
}

#[test]
fn 초기화_실패_복원은_실패한_기록을_되살리지_않는다() {
    let mut r = Rig::new();
    r.update_now("draw.width", json!(4));
    r.svc.begin_settings_session();

    // A(굵기 9) 쓰기가 멈춰 있는 동안 모두 처음으로(R)를 누르고, 둘 다 실패한다.
    let base = r.gate.pause();
    let (ack_a, rx_a) = ack_pair();
    let SettingUpdateStep::Pending(pa) = r.svc.begin_update_setting_with_ack("draw.width", &json!(9), ack_a) else {
        panic!("A는 저장 대기여야 한다");
    };
    r.gate.wait_entered(base + 1);
    let (ack_r, rx_r) = ack_pair();
    let ResetAllStep::Pending(pr) = r.svc.begin_reset_all_with_ack(ack_r) else {
        panic!("R은 저장 대기여야 한다");
    };
    r.gate.fail_next(2);
    r.gate.resume();
    let (res_a, res_r) = (recv(&rx_a), recv(&rx_r));
    assert!(res_a.is_err() && res_r.is_err());
    let _ = r.svc.finish_update_setting(pa, res_a);
    let _ = r.svc.finish_reset_all(pr, res_r);
    assert_eq!(width(&r.svc), json!(4));

    // 되돌리기 기록에 실패한 A가 되살아나 있으면 Ctrl+Z가 저장된 적 없는 값을 다룬다.
    let (ack_u, rx_u) = ack_pair();
    match r.svc.begin_undo_with_ack(ack_u) {
        UndoStep::Done(u) => assert!(!u.ok, "되돌릴 기록이 없어야 한다"),
        UndoStep::Pending(p) => {
            let u = r.svc.finish_undo(p, recv(&rx_u));
            panic!("실패한 기록이 되살아났다: {:?}", u.state.settings.get("draw.width"));
        }
    }
    r.assert_disk_matches_memory();
}

#[test]
fn 저장_대기_중_기록_상한을_줄이다_실패하면_범위기록을_잘라_두지_않는다() {
    let mut disk = settings_file(json!({ "onboarding.state": "completed", "onboarding.done": true, "capture.historyMax": 20 }), json!({}));
    let entry = |x: i32| json!({ "rect": { "x": x, "y": 0, "w": 10, "h": 10 }, "layout": "disk", "mode": "drag", "at": 1 });
    disk["sections"]["history"] = json!({ "revision": 1, "data": { "entries": [entry(1), entry(2), entry(3)] } });
    let mut r = Rig::with_disk(Some(disk));
    assert_eq!(r.svc.state().history_count, 3);

    // 상한 1로 줄이는 쓰기가 멈춰 있는 동안 캡처로 범위 기록이 하나 늘고, 그 쓰기는 실패한다.
    let base = r.gate.pause();
    let (ack, rx) = ack_pair();
    let SettingUpdateStep::Pending(p) = r.svc.begin_update_setting_with_ack("capture.historyMax", &json!(1), ack) else {
        panic!("저장 대기여야 한다");
    };
    r.gate.wait_entered(base + 1);
    r.svc.on_hotkey("region");
    r.svc.capture_input(ink_app::CaptureInput::Key {
        key: "Enter".into(),
        code: "Enter".into(),
        ctrl: false,
        shift: false,
        alt: false,
        meta: false,
    });
    r.gate.fail_next(1);
    r.gate.resume();
    assert!(!r.svc.finish_update_setting(p, recv(&rx)).ok);
    assert_eq!(r.svc.settings().get("capture.historyMax"), Some(&json!(20)), "상한은 되돌아간다");
    assert_eq!(r.svc.state().history_count, 4, "되돌아간 상한 기준으로 기록이 남아 있어야 한다");
}

#[test]
fn 회복을_기다리는_동안은_유휴_틱이_돌지_않는다() {
    let w = FakeWorld::new();
    let (mut svc, ctl) = locked_start(&w, None);
    assert_eq!(svc.next_tick_delay(), None, "회복을 기다리는 동안 주기 틱 0");
    recover(&w, &ctl, settings_file(json!({ "onboarding.state": "completed", "onboarding.done": true }), json!({})));
    assert_eq!(svc.next_tick_delay(), Some(Duration::ZERO), "다시 읽힌 파일이 있으면 바로 틱");
    svc.tick_at(0);
    assert!(!svc.is_readonly());
    assert_eq!(svc.next_tick_delay(), None);
}

#[test]
fn 밀린_쓰기가_나중에_성공하면_롤백_기준도_따라온다() {
    let mut r = Rig::new();
    r.update_now("draw.width", json!(7));
    // 기다리지 않는 저장(9)이 한 번 실패했다가 다시 쓰기로 디스크에 들어간다.
    r.gate.fail_next(1);
    assert!(r.svc.update_setting("draw.width", &json!(9)).ok);
    r.handle.flush();
    assert_eq!(r.disk_settings()["values"]["draw.width"], json!(9), "다시 쓰기로 디스크 반영");

    // 이어진 변경(12)이 실패하면 디스크에 있는 9로 되돌아가야 한다(7이면 저장된 값을 옛 값으로 덮는다).
    r.gate.fail_next(1);
    let (ack, rx) = ack_pair();
    let res = match r.svc.begin_update_setting_with_ack("draw.width", &json!(12), ack) {
        SettingUpdateStep::Done(res) => *res,
        SettingUpdateStep::Pending(p) => r.svc.finish_update_setting(p, recv(&rx)),
    };
    assert!(!res.ok);
    assert_eq!(width(&r.svc), json!(9));
    r.assert_disk_matches_memory();
}

#[test]
fn 실패한_모두_처음으로는_되돌리기_전에_flush해도_디스크에_쓰지_않는다() {
    let mut r = Rig::new();
    let default = ink_domain::settings::Settings::defaults(Platform::Win).get("draw.width").cloned().unwrap();
    let mine = if default == json!(13) { json!(14) } else { json!(13) };
    r.update_now("draw.width", mine.clone());

    r.gate.fail_next(1);
    let (ack, rx) = ack_pair();
    let ResetAllStep::Pending(p) = r.svc.begin_reset_all_with_ack(ack) else {
        panic!("저장 대기여야 한다");
    };
    let res = recv(&rx);
    assert!(res.is_err());
    // 되돌리기(finish)가 메인 스레드에서 돌기 전에 종료·업데이트 전 백업이 flush한다.
    r.handle.flush();
    assert_eq!(r.disk_settings()["values"]["draw.width"], mine, "실패해 취소될 초기화 값이 디스크에 써지지 않는다");
    let _ = r.svc.finish_reset_all(p, res);
    assert_eq!(width(&r.svc), mine);
    r.assert_disk_matches_memory();
}

#[test]
fn 회복한_파일이_없어도_읽기_전용_중_범위기록과_창_배치를_저장한다() {
    let w = FakeWorld::new();
    let (mut svc, ctl) = locked_start(&w, None);
    svc.on_hotkey("region");
    svc.capture_input(ink_app::CaptureInput::Key {
        key: "Enter".into(),
        code: "Enter".into(),
        ctrl: false,
        shift: false,
        alt: false,
        meta: false,
    });
    assert_eq!(svc.state().history_count, 1);
    let layout = SettingsWindowLayout { width: 800.0, height: 600.0, offset_x: 10.0, offset_y: 20.0, maximized: false, monitor: None };
    let _ = svc.save_settings_window_layout(layout.clone());

    // 잠긴 사이 원본이 지워져 다시 읽기는 '파일 없음'으로 끝난다.
    {
        let mut c = ctl.lock().unwrap();
        c.recovering = false;
        c.recovered = Some(Loaded { file: None, notice: None, outcome: LoadOutcome::NotFound, has_legacy_artifact: true });
    }
    svc.tick_at(0);
    assert!(!svc.is_readonly());
    let saved = w.saved().expect("회복 뒤 저장");
    assert_eq!(saved["sections"]["history"]["data"]["entries"].as_array().map(Vec::len), Some(1), "범위 기록 저장");
    assert_eq!(saved["sections"]["window"]["data"]["settings"]["width"], json!(800.0), "창 배치 저장");
}

#[test]
fn 회복_때_잠긴_동안_되돌린_변경도_사용자_마지막_값으로_지킨다() {
    let w = FakeWorld::new();
    let win0 = SettingsWindowLayout { width: 700.0, height: 500.0, offset_x: 1.0, offset_y: 2.0, maximized: false, monitor: None };
    let win1 = SettingsWindowLayout { width: 900.0, height: 650.0, offset_x: 3.0, offset_y: 4.0, maximized: false, monitor: None };
    let win_disk = SettingsWindowLayout { width: 1000.0, height: 700.0, offset_x: 5.0, offset_y: 6.0, maximized: false, monitor: None };
    // 백업: 굵기 4·자동 실행 끔·창 배치 win0
    let mut bak = settings_file(
        json!({ "onboarding.state": "completed", "onboarding.done": true, "draw.width": 4, "general.autostart": false }),
        json!({}),
    );
    bak["sections"]["window"] = json!({ "revision": 1, "data": { "version": 1, "settings": win0 } });
    let (mut svc, ctl) = locked_start(&w, Some(bak));
    let region0 = svc.settings().shortcut("region").to_string();
    assert_eq!(width(&svc), json!(4));
    assert_eq!(svc.settings_window_layout(), Some(win0.clone()));

    // 잠긴 동안 사용자가 바꿨다가 다시 시작 값으로 되돌림(X→Y→X)
    assert!(svc.update_setting("draw.width", &json!(9)).ok);
    assert!(svc.update_setting("draw.width", &json!(4)).ok);
    assert!(svc.update_setting("general.autostart", &json!(true)).ok);
    assert!(svc.update_setting("general.autostart", &json!(false)).ok);
    assert!(svc.set_shortcut("region", "Ctrl+Alt+7").ok);
    assert!(svc.set_shortcut("region", &region0).ok);
    let _ = svc.save_settings_window_layout(win1);
    let _ = svc.save_settings_window_layout(win0.clone());

    // 디스크(원본): 굵기 7·자동 실행 켬·단축키·창 배치가 다른 값
    let mut disk = settings_file(
        json!({ "onboarding.state": "completed", "onboarding.done": true, "draw.width": 7, "general.autostart": true }),
        json!({ "region": "Ctrl+Alt+5" }),
    );
    disk["sections"]["window"] = json!({ "revision": 1, "data": { "version": 1, "settings": win_disk } });
    recover(&w, &ctl, disk);
    svc.tick_at(0);
    assert!(!svc.is_readonly());

    assert_eq!(width(&svc), json!(4), "사용자 마지막 값");
    assert!(!svc.settings().bool("general.autostart"), "사용자가 끈 자동 실행을 디스크 값으로 다시 켜지 않는다");
    assert_eq!(svc.settings().shortcut("region"), region0, "단축키도 사용자 마지막 값");
    assert_eq!(svc.settings_window_layout(), Some(win0), "창 배치도 사용자 마지막 값");
    assert!(svc.take_runtime_resync(), "OS 효과는 이 값(자동 실행 끔)으로 맞춘다");
    let saved = w.saved().unwrap();
    assert_eq!(saved["sections"]["settings"]["data"], svc.settings().to_data(), "디스크 = 메모리");
    assert_eq!(saved["sections"]["window"]["data"]["settings"]["width"], json!(700.0));
}

#[test]
fn 회복으로_바뀐_언어는_떠_있는_섬에도_반영한다() {
    let w = FakeWorld::new();
    let bak = settings_file(json!({ "onboarding.state": "completed", "onboarding.done": true, "general.lang": "ko" }), json!({}));
    let (mut svc, ctl) = locked_start(&w, Some(bak));
    svc.on_hotkey("region");
    let before = w.notifier.0.lock().unwrap().islands.len();
    let ko_text = w.notifier.0.lock().unwrap().islands.iter().rev().find(|e| e.mode.is_some()).map(|e| e.text.clone()).expect("캡처 섬");
    recover(&w, &ctl, settings_file(json!({ "onboarding.state": "completed", "onboarding.done": true, "general.lang": "en" }), json!({})));
    svc.tick_at(0);
    let islands = w.notifier.0.lock().unwrap().islands.clone();
    assert!(
        islands[before..].iter().any(|e| e.mode.is_some() && e.text != ko_text),
        "떠 있던 캡처 섬을 디스크 언어로 다시 보낸다"
    );
}

#[test]
fn 회복_읽기의_손상_복구_안내를_버리지_않는다() {
    use ink_domain::i18n::{tr, Lang};
    let w = FakeWorld::new();
    let (mut svc, ctl) = locked_start(&w, None);
    let file = settings_file(json!({ "onboarding.state": "completed", "onboarding.done": true, "draw.width": 6 }), json!({}));
    w.store.0.lock().unwrap().file = Some(file.clone());
    {
        let mut c = ctl.lock().unwrap();
        c.recovering = false;
        c.recovered = Some(Loaded {
            file: Some(file),
            notice: Some("store.notice.recoveredBackup".into()),
            outcome: LoadOutcome::RecoveredBackup,
            has_legacy_artifact: true,
        });
    }
    svc.tick_at(0);
    let text = tr(Lang::Ko, "store.notice.recoveredBackup");
    assert!(svc.state().notices.contains(&text), "알림 목록에 싣는다: {:?}", svc.state().notices);
    assert!(w.notifier.0.lock().unwrap().islands.iter().any(|e| e.text == text), "안내 섬으로도 알린다");
}

fn completed(values: Value) -> Value {
    let mut v = values;
    v["onboarding.state"] = json!("completed");
    v["onboarding.done"] = json!(true);
    settings_file(v, json!({}))
}

#[test]
#[ignore = "명령 대상 키 기록 보정 전 — 다음 커밋에서 켠다"]
fn 회복_때_잠긴_동안_한_모두_처음으로는_디스크_값보다_앞선다() {
    let w = FakeWorld::new();
    let default = ink_domain::settings::Settings::defaults(Platform::Win).get("draw.width").cloned().unwrap();
    // 백업 굵기는 이미 처음 값, 디스크는 다른 값
    let (mut svc, ctl) = locked_start(&w, Some(completed(json!({ "draw.width": default.clone() }))));
    let _ = svc.reset_all();
    recover(&w, &ctl, completed(json!({ "draw.width": 9 })));
    svc.tick_at(0);
    assert_eq!(width(&svc), default, "사용자가 고른 '모두 처음으로'가 이긴다");
    assert_eq!(w.saved().unwrap()["sections"]["settings"]["data"]["values"]["draw.width"], default);
}

#[test]
#[ignore = "명령 대상 키 기록 보정 전 — 다음 커밋에서 켠다"]
fn 회복_때_잠긴_동안_한_가져오기는_디스크_값보다_앞선다() {
    let w = FakeWorld::new();
    let (mut svc, ctl) = locked_start(&w, Some(completed(json!({ "draw.width": 4 }))));
    let import = json!({ "schemaVersion": 3, "app": "shookshok", "settings": { "values": { "draw.width": 4 }, "shortcuts": {} } });
    assert!(svc.apply_import(&import).ok);
    recover(&w, &ctl, completed(json!({ "draw.width": 9 })));
    svc.tick_at(0);
    assert_eq!(width(&svc), json!(4), "가져온 값이 이긴다(백업 값과 같아도)");
    assert_eq!(w.saved().unwrap()["sections"]["settings"]["data"]["values"]["draw.width"], json!(4));
}

#[test]
#[ignore = "명령 대상 키 기록 보정 전 — 다음 커밋에서 켠다"]
fn 회복_때_잠긴_동안_한_f키_검증을_잃지_않는다() {
    let w = FakeWorld::new();
    let (mut svc, ctl) = locked_start(&w, Some(completed(json!({}))));
    let _ = svc.mark_fkey_verified();
    let verified = svc.settings().str("keyboard.fkeyVerified").to_string();
    assert!(!verified.is_empty());
    recover(&w, &ctl, completed(json!({ "draw.width": 9 })));
    svc.tick_at(0);
    assert_eq!(svc.settings().str("keyboard.fkeyVerified"), verified, "잠긴 동안 한 F키 확인이 남는다");
    assert_eq!(svc.settings().get("draw.width"), Some(&json!(9)), "손대지 않은 키는 디스크 값");
}
