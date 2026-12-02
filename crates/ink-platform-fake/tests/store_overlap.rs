//! 저장 워커 쓰기 실패가 다른 쓰기와 겹칠 때의 실패 계약(H1~H5·M1·M5).
//!
//! `GatedStore`는 `MemoryStore`(가짜 디스크)를 감싸 쓰기를 멈춰 두거나(일시 정지) 다음 N번·내용 조건으로
//! 실패시킨다. 쓰기 순서를 시험이 정하므로 겹침 시나리오를 결정적으로 재현한다.

use ink_app::package::UpdateRecord;
use ink_app::{
    InkService, Loaded, ResetAllStep, RowStatus, SetShortcutStep, SettingUpdateStep, SettingsStore, StoreAck,
    StoreError, StoreLocation, UndoStep,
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
fn h1_단축키_실패_뒤_같은_슬롯_새_변경이_성공하면_메모리_os_디스크가_모두_최신() {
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
fn h2_모두_초기화_실패와_그_사이_다른_쓰기_성공이_겹쳐도_메모리_디스크_일치_내부_키_보존() {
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
fn h3_같은_키_연속_실패는_한_번도_저장되지_않은_값을_남기지_않는다() {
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
fn h4_대기_중_비대기_쓰기가_ack_쓰기_실패에_묻혀도_결국_저장된다() {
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
fn h5_동기_저장_실패는_감지되어_다시_쓴다() {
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
fn h5_창_위치는_ack_성공_뒤에만_저장됨으로_기억한다() {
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
fn m1_쓰기_대기_중_되돌리기는_방금_변경을_되돌린다() {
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
fn m1_대기_중_변경이_실패하면_되돌리기_기록에서도_빠진다() {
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
fn m5_시작_로드는_예전_사용자_전역_키를_기본값으로_바꾸지_않고_충돌로_표시한다() {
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

/// 시작 읽기 I/O 오류로 읽기 전용 → 저장소가 원본을 다시 읽으면 설정을 다시 싣고 쓰기 가능으로(M3).
#[derive(Default)]
struct RecoverCtl {
    recovering: bool,
    recovered: Option<Loaded>,
}

struct RecoveringStore {
    disk: MemoryStore,
    ctl: Arc<Mutex<RecoverCtl>>,
}

impl SettingsStore for RecoveringStore {
    fn load(&mut self) -> Loaded {
        self.ctl.lock().unwrap().recovering = true;
        Loaded { file: None, notice: Some(ink_app::STORE_NOTICE_READ_IO.into()) }
    }

    fn save_section(&mut self, name: &str, data: &Value) -> Result<(), StoreError> {
        if self.ctl.lock().unwrap().recovering {
            return Err(StoreError::Io("read-only".into()));
        }
        self.disk.save_section(name, data)
    }

    fn recovering(&self) -> bool {
        self.ctl.lock().unwrap().recovering
    }

    fn take_recovered(&mut self) -> Option<Loaded> {
        self.ctl.lock().unwrap().recovered.take()
    }

    fn location(&self) -> StoreLocation {
        StoreLocation { path: "memory://settings.json".into(), portable: false, read_only: self.ctl.lock().unwrap().recovering }
    }
}

#[test]
fn m3_읽기_io_오류는_권한_없음과_다른_알림이고_원본이_다시_읽히면_쓰기_가능으로_회복한다() {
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
    assert!(svc.next_tick_delay().is_some(), "회복을 살피는 틱이 돈다");

    // 원본이 다시 읽힘
    let file = json!({
        "schemaVersion": 3,
        "sections": { "settings": { "revision": 4, "data": { "values": { "draw.width": 13, "onboarding.done": true }, "shortcuts": {} } } }
    });
    {
        let mut c = ctl.lock().unwrap();
        c.recovering = false;
        c.recovered = Some(Loaded { file: Some(file), notice: None });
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
