//! 패키지 모드(MSIX)·로그인 자동 실행·OS 업데이터 포트 연결(D3 · 11-distribution §5·§7).
//!
//! `Ports` 구조체를 늘리지 않고 `InkService::set_*`로 꽂는다(기본 = `UnpackagedRuntime`·`NoopAutostart`·`NoopUpdater`).
//! 맥·가짜 어댑터는 손대지 않고 그대로 빌드된다.

use crate::ports::{AutostartControl, NoopAutostart, NoopUpdater, PackageRuntime, ReadyUpdate, StoreAck, StoreError, UnpackagedRuntime, Updater};
use crate::service::InkService;
use crate::state::{IslandEvent, IslandKind};
use ink_domain::package::{AutostartNotice, InstallChannel};
use serde_json::Value;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

type SharedAutostart = Arc<Mutex<Box<dyn AutostartControl>>>;

/// 서비스 잠금 밖에서 자동 실행 포트를 부르는 손잡이(Store `StartupTask` WinRT 호출이 잠금을 쥐지 않게).
/// 요청마다 번호를 받아, 더 새 요청이 들어왔으면 OS 호출도 안내 반영도 건너뛴다(마지막 요청이 이긴다).
pub struct AutostartSync {
    seq: u64,
    latest: Arc<AtomicU64>,
    port: SharedAutostart,
}

impl AutostartSync {
    /// OS에 반영한다(잠금 밖에서 부른다). 더 새 요청이 있으면 `None`.
    pub fn run(&self, enabled: bool) -> Option<Result<AutostartNotice, String>> {
        let mut port = self.port.lock().unwrap_or_else(|e| e.into_inner());
        if self.latest.load(Ordering::Acquire) != self.seq {
            return None;
        }
        Some(port.set_enabled(enabled))
    }
}

/// 사용자 설정과 별개로 업데이터가 기록하는 값.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateRecord {
    Checked { at: u64, release_seq: Option<u64> },
    LastReleaseSeq(u64),
    Snooze(String),
    Inflight(String),
    CoexistenceNotified,
    WindowKeyNotice(&'static str),
    /// 기본 단축키 2판 1회 질문 상태(`asked`·`kept`·`switched`).
    DefaultsNotice(&'static str),
}

pub struct PendingUpdateRecord {
    pub(crate) changes: Vec<(String, Value, u64)>,
}

pub enum UpdateRecordStep {
    Done,
    Pending(PendingUpdateRecord),
}

pub(crate) struct PackageState {
    pub(crate) runtime: Box<dyn PackageRuntime>,
    /// 런타임을 꽂을 때 한 번 판정한 설치 채널. 상태를 보낼 때마다 OS 패키지 정보를 다시 묻지 않는다.
    pub(crate) channel: InstallChannel,
    pub(crate) autostart: SharedAutostart,
    pub(crate) autostart_seq: Arc<AtomicU64>,
    pub(crate) updater: Box<dyn Updater>,
    pub(crate) autostart_notice: Option<AutostartNotice>,
    /// MSIX판 바탕화면 바로가기 유무(작업 스레드가 확인해 알려 준 값). 다루지 않는 판이면 `None`.
    pub(crate) desktop_shortcut: Option<bool>,
    /// 새 설치 마법사 첫 장에서 바로가기를 제안 중인지(기본 켜짐, 사용자가 '다음'을 누를 때 적용).
    pub(crate) desktop_shortcut_offer: bool,
}

impl Default for PackageState {
    fn default() -> Self {
        Self {
            runtime: Box::new(UnpackagedRuntime),
            channel: InstallChannel::Unpackaged,
            autostart: Arc::new(Mutex::new(Box::new(NoopAutostart))),
            autostart_seq: Arc::new(AtomicU64::new(0)),
            updater: Box::new(NoopUpdater),
            autostart_notice: None,
            desktop_shortcut: None,
            desktop_shortcut_offer: false,
        }
    }
}

impl InkService {
    fn stage_update_record(&mut self, record: UpdateRecord) -> Result<Vec<(String, Value, u64)>, String> {
        if self.readonly {
            return Err(self.t("error.settings.readOnlyDir"));
        }
        let mut next = self.settings.clone();
        let lang = self.lang();
        let mut touched: Vec<String> = Vec::new();
        let mut set = |key: &str, value: Value| {
            next.set_for(key, &value, self.platform, lang)
                .map_err(|e| e.message(lang))?;
            touched.push(key.to_string());
            Ok::<_, String>(())
        };
        match record {
            UpdateRecord::Checked { at, release_seq } => {
                set("update.lastCheckAt", Value::String(at.to_string()))?;
                let previous = self.settings.get("update.lastReleaseSeq").and_then(Value::as_u64).unwrap_or(0);
                if let Some(seq) = release_seq.filter(|seq| *seq > previous) {
                    set("update.lastReleaseSeq", Value::from(seq))?;
                }
            }
            UpdateRecord::LastReleaseSeq(seq) => {
                let previous = self.settings.get("update.lastReleaseSeq").and_then(Value::as_u64).unwrap_or(0);
                if seq > previous {
                    set("update.lastReleaseSeq", Value::from(seq))?;
                }
            }
            UpdateRecord::Snooze(date) => {
                set("update.snooze", Value::String(date))?;
            }
            UpdateRecord::Inflight(journal) => {
                set("update.inflight", Value::String(journal))?;
            }
            UpdateRecord::CoexistenceNotified => {
                set("update.coexistenceNotified", Value::Bool(true))?;
            }
            UpdateRecord::WindowKeyNotice(state) => {
                set("keyboard.windowKeyNotice", Value::String(state.into()))?;
            }
            UpdateRecord::DefaultsNotice(state) => {
                set(ink_domain::settings::DEFAULTS_V2_NOTICE_KEY, Value::String(state.into()))?;
            }
        }
        if self.settings == next {
            return Ok(Vec::new());
        }
        self.settings_revision += 1;
        let rev = self.settings_revision;
        let mut rollback_entries = Vec::new();
        for key in touched {
            let prev_val = self.settings.get(&key).cloned().unwrap_or(Value::Null);
            if next.get(&key) != Some(&prev_val) {
                self.setting_key_rev.insert(key.clone(), rev);
                rollback_entries.push((key, prev_val, rev));
            }
        }
        self.settings = next;
        Ok(rollback_entries)
    }

    /// 내부 기록을 한 번에 저장한다(동기/테스트용). 저장 워커면 디스크 반영(`flush`)까지 기다리고 오류를 돌려준다.
    pub fn save_update_record(&mut self, record: UpdateRecord) -> Result<(), String> {
        let lang = self.lang();
        let prev = self.settings.clone();
        let changes = self.stage_update_record(record)?;
        if changes.is_empty() {
            return Ok(());
        }
        if let Err(e) = self.persist_settings_now().and_then(|()| self.ports.store.flush()) {
            self.settings = prev;
            // 워커가 실패한 스냅숏을 나중에 다시 쓰지 않게 되돌린 메모리 값으로 바로 덮는다(디스크 = 메모리).
            self.resave_settings();
            return Err(e.message(lang));
        }
        Ok(())
    }

    /// 1단계(잠금 안): 내부 업데이트 기록을 메모리에 반영하고 `StoreWorker`에 직렬 저장을 예약한다.
    pub fn begin_update_record_with_ack(&mut self, record: UpdateRecord, ack: StoreAck) -> Result<UpdateRecordStep, String> {
        if self.readonly {
            // 저장할 수 없으니 메모리에도 올리지 않는다 — 실패 되돌림이 '이번 실행에서 손댄 키'로 남지 않게.
            let lang = self.lang();
            drop(ack);
            return Err(StoreError::Io("read-only".into()).message(lang));
        }
        let changes = self.stage_update_record(record)?;
        if changes.is_empty() {
            return Ok(UpdateRecordStep::Done);
        }
        self.enqueue_settings_save(Some(ack));
        Ok(UpdateRecordStep::Pending(PendingUpdateRecord { changes }))
    }

    /// 2단계(잠금 안): 워커 완료 결과를 반영한다. 실패 시 같은 키를 다른 변경이 덮지 않은 경우에만
    /// 마지막으로 디스크에 성공한 값으로 롤백하고, 조건 없이 지금 메모리를 다시 저장한다.
    pub fn finish_update_record(&mut self, pending: PendingUpdateRecord, write_res: Result<(), StoreError>) -> Result<(), String> {
        let revs: Vec<u64> = pending.changes.iter().map(|(_, _, rev)| *rev).collect();
        let _inflight = self.inflight_guard(&revs);
        let lang = self.lang();
        match write_res {
            Ok(()) => Ok(()),
            Err(e) => {
                for (key, prev_val, rev) in pending.changes {
                    self.restore_failed_keys(std::slice::from_ref(&key), rev, &|_| Some(prev_val.clone()));
                }
                self.resave_settings();
                Err(e.message(lang))
            }
        }
    }

    /// 메인 스레드에서 결과를 기다리지 않고 내부 업데이트 기록을 저장 워커에 적재한다.
    pub fn enqueue_update_record_detached(&mut self, record: UpdateRecord) {
        if let Ok(changes) = self.stage_update_record(record) {
            if !changes.is_empty() {
                self.enqueue_settings_save(None);
            }
        }
    }

    /// 패키지 런타임 어댑터를 꽂는다(기본 = `UnpackagedRuntime`).
    pub fn set_package_runtime(&mut self, runtime: Box<dyn PackageRuntime>) {
        self.pkg.channel = runtime.channel();
        self.pkg.runtime = runtime;
    }

    /// 로그인 자동 실행 어댑터를 꽂는다(기본 = `NoopAutostart`).
    pub fn set_autostart(&mut self, autostart: Box<dyn AutostartControl>) {
        *self.pkg.autostart.lock().unwrap_or_else(|e| e.into_inner()) = autostart;
    }

    /// OS 업데이터 어댑터를 꽂는다(기본 = `NoopUpdater`).
    pub fn set_updater(&mut self, updater: Box<dyn Updater>) {
        self.pkg.updater = updater;
    }

    /// 현재 설치 채널(`Unpackaged` | `MsixStore` | `MsixDirect`).
    pub fn install_channel(&self) -> InstallChannel {
        self.pkg.channel
    }

    /// MSIX 패키지 모드 여부.
    pub fn is_packaged(&self) -> bool {
        self.install_channel().is_packaged()
    }

    /// 현재 로그인 자동 실행 안내(`DisabledByUser`·정책 차단 시 설정 화면에 한 줄 표시).
    pub fn autostart_notice(&self) -> Option<&AutostartNotice> {
        self.pkg.autostart_notice.as_ref()
    }

    /// 자동 실행 안내 상태를 갱신하고 바뀌면 UI로 알린다.
    pub fn set_autostart_notice(&mut self, notice: Option<AutostartNotice>) {
        let next = notice.filter(|n| n.guidance_ko.is_some());
        if self.pkg.autostart_notice != next {
            self.pkg.autostart_notice = next;
            self.emit_state();
        }
    }

    /// 바탕화면 바로가기 유무를 기록하고 바뀌면 UI로 알린다. 패키지가 아니면 늘 `None`으로 둔다.
    /// 바로가기를 실제로 만들고 지우는 일은 셸을 거쳐 느릴 수 있어 플러그인 작업 스레드가 잠금 밖에서 한다.
    pub fn set_desktop_shortcut(&mut self, present: Option<bool>) {
        let next = present.filter(|_| self.is_packaged());
        if self.pkg.desktop_shortcut != next {
            self.pkg.desktop_shortcut = next;
            self.emit_state();
        }
    }

    /// 새 설치 마법사 첫 장 제안이 아직 적용되지 않았는지(마법사 창이 그냥 닫힐 때 기본값을 적용할지 정한다).
    pub fn desktop_shortcut_offer(&self) -> bool {
        self.pkg.desktop_shortcut_offer
    }

    /// 기존 사용자에게 바로가기를 자동으로 만든 뒤 한 번 알린다(무엇을 했는지와 끄는 곳, 바로 지우는 단추).
    pub fn notify_desktop_shortcut_created(&self) {
        if !self.is_packaged() {
            return;
        }
        let event = IslandEvent::new(IslandKind::Info, self.t("island.desktopShortcut.created"))
            .detail(self.t("island.desktopShortcut.detail"))
            .button(&self.t("island.desktopShortcut.remove"), "desktopShortcut.remove", None)
            .duration_ms(12_000);
        self.island(event);
    }

    /// 작업 스레드가 바로가기를 다룬 결과를 반영한다. `force_emit`이면 값이 같아도 다시 알린다 —
    /// 화면이 스위치를 먼저 바꿔 두었는데 만들기가 막힌 경우(폴더 접근 제어 등) 실제 값으로 되돌리게 한다.
    /// `offer`가 `None`이면 첫 장 제안 상태를 그대로 둔다(다시 확인만 한 경우).
    pub fn report_desktop_shortcut(&mut self, present: Option<bool>, offer: Option<bool>, force_emit: bool) {
        let packaged = self.is_packaged();
        let next = present.filter(|_| packaged);
        let next_offer = offer.unwrap_or(self.pkg.desktop_shortcut_offer) && packaged;
        let changed = self.pkg.desktop_shortcut != next || self.pkg.desktop_shortcut_offer != next_offer;
        self.pkg.desktop_shortcut = next;
        self.pkg.desktop_shortcut_offer = next_offer;
        if changed || force_emit {
            self.emit_state();
        }
    }

    /// 연결된 `AutostartControl` 포트로 자동 실행을 반영하고 안내 문구를 상태에 기록한다.
    /// 잠금을 쥔 채 OS를 부르므로 실제 앱은 `begin_autostart_sync` → `AutostartSync::run`(잠금 밖) →
    /// `finish_autostart_sync`로 나눠 쓴다.
    pub fn sync_autostart_via_port(&mut self, enabled: bool) -> Result<AutostartNotice, String> {
        let sync = self.begin_autostart_sync();
        let res = sync.run(enabled).unwrap_or_else(|| Err("superseded".into()));
        self.finish_autostart_sync(&sync, &res);
        res
    }

    /// 자동 실행 반영 요청 번호를 받고 잠금 밖에서 부를 손잡이를 돌려준다.
    pub fn begin_autostart_sync(&mut self) -> AutostartSync {
        let seq = self.pkg.autostart_seq.fetch_add(1, Ordering::AcqRel) + 1;
        AutostartSync { seq, latest: Arc::clone(&self.pkg.autostart_seq), port: Arc::clone(&self.pkg.autostart) }
    }

    /// 잠금 밖 OS 호출 결과의 안내 문구를 상태에 남긴다. 그 사이 더 새 요청이 들어왔으면 그 요청이 남긴다.
    pub fn finish_autostart_sync(&mut self, sync: &AutostartSync, res: &Result<AutostartNotice, String>) {
        if self.pkg.autostart_seq.load(Ordering::Acquire) != sync.seq {
            return;
        }
        if let Ok(notice) = res {
            self.set_autostart_notice(Some(notice.clone()));
        }
    }

    /// 연결된 `Updater` 포트로 준비된 새 버전을 확인한다(1차 비패키지는 `NoopUpdater` → `Ok(None)`).
    pub fn check_update(&mut self) -> Result<Option<ReadyUpdate>, String> {
        self.pkg.updater.check_and_stage()
    }

    /// 연결된 `Updater` 포트로 업데이트 설치 및 자동 재시작을 실행한다.
    pub fn install_update(&mut self) -> Result<(), String> {
        self.pkg.updater.install_and_restart()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ports::*;
    use crate::state::{InkState, IslandEvent, OverlaySession};
    use ink_domain::geometry::{MonitorLayout, PhysPoint};
    use ink_domain::naming::NameContext;
    use ink_domain::package::{evaluate_startup_task, AutostartBackend, StartupTaskState};
    use ink_domain::shortcuts::{LiveBinding, Platform};
    use ink_domain::snapshot::RawWindow;
    use serde_json::Value;
    use std::sync::{Arc, Mutex};

    struct DummyHotkeys;
    impl HotkeyRegistry for DummyHotkeys {
        fn register(&mut self, _s: &str, _a: &str) -> Result<(), HotkeyError> {
            Ok(())
        }
        fn unregister(&mut self, _a: &str) {}
    }
    struct DummyProbe;
    impl SystemProbe for DummyProbe {
        fn running_apps(&self) -> Vec<String> {
            vec![]
        }
        fn live_bindings(&self) -> Option<Vec<LiveBinding>> {
            Some(vec![])
        }
    }
    struct DummyStore {
        portable: bool,
    }
    impl SettingsStore for DummyStore {
        fn load(&mut self) -> Loaded {
            Loaded::default()
        }
        fn save_section(&mut self, _name: &str, _data: &Value) -> Result<(), StoreError> {
            Ok(())
        }
        fn location(&self) -> StoreLocation {
            StoreLocation {
                path: "C:\\Users\\t\\AppData\\Roaming\\Shookshok\\settings.json".into(),
                portable: self.portable,
                read_only: false,
            }
        }
    }
    #[derive(Clone, Default)]
    struct CountingNotifier(Arc<Mutex<usize>>);
    impl Notifier for CountingNotifier {
        fn state(&self, _state: &InkState) {
            *self.0.lock().unwrap() += 1;
        }
        fn island(&self, _event: &IslandEvent) {}
    }
    struct DummyScreen;
    impl ScreenSource for DummyScreen {
        fn capture(&mut self, _layout: &MonitorLayout) -> Result<Vec<Frame>, String> {
            Ok(vec![])
        }
    }
    impl WindowCatalog for DummyScreen {
        fn windows(&self) -> Vec<RawWindow> {
            vec![]
        }
    }
    impl MonitorProbe for DummyScreen {
        fn layout(&self) -> MonitorLayout {
            MonitorLayout::default()
        }
        fn cursor(&self) -> PhysPoint {
            PhysPoint::default()
        }
    }
    struct DummyOverlay;
    impl OverlayHost for DummyOverlay {
        fn prepare(&mut self, _layout: &MonitorLayout) {}
        fn show(&mut self, _s: &OverlaySession, _f: Vec<Frame>) -> Result<Option<std::time::Instant>, String> {
            Ok(None)
        }
        fn highlight(&mut self, _s: u64, _r: Option<ink_domain::geometry::PhysRect>) {}
        fn hide(&mut self, _s: u64) {}
    }
    struct DummyElements;
    impl ElementSource for DummyElements {
        fn request(&self, _w: u64, _e: &str) {}
        fn elements_at(&self, _w: u64, _p: PhysPoint) -> Vec<ink_domain::recog::ElementCand> {
            vec![]
        }
        fn clear(&self) {}
    }
    struct DummyDesk;
    impl Clipboard for DummyDesk {
        fn set_image(&mut self, _w: u32, _h: u32, _bgra: &[u8]) -> Result<(), String> {
            Ok(())
        }
        fn set_text(&mut self, _text: &str) -> Result<(), String> {
            Ok(())
        }
    }
    impl FileSink for DummyDesk {
        fn save_png(&mut self, _f: &str, _s: &str, _w: u32, _h: u32, _b: &[u8]) -> Result<SavedFile, String> {
            Ok(SavedFile { name: "a.png".into(), path: "a.png".into(), fell_back: false, bytes: 0 })
        }
    }
    struct DummyClock;
    impl Clock for DummyClock {
        fn local(&self) -> NameContext {
            NameContext { year: 2026, month: 11, day: 26, hour: 12, minute: 0, second: 0, app: None, n: 0 }
        }
        fn unix(&self) -> u64 {
            0
        }
    }

    fn make_service(portable: bool) -> (InkService, CountingNotifier) {
        let notifier = CountingNotifier::default();
        let ports = Ports {
            hotkeys: Box::new(DummyHotkeys),
            probe: Box::new(DummyProbe),
            store: Box::new(DummyStore { portable }),
            notifier: Box::new(notifier.clone()),
            screen: Box::new(DummyScreen),
            windows: Box::new(DummyScreen),
            monitors: Box::new(DummyScreen),
            overlay: Box::new(DummyOverlay),
            elements: Box::new(DummyElements),
            vision: Box::new(NoVision),
            clipboard: Box::new(DummyDesk),
            files: Box::new(DummyDesk),
            pins: Box::new(NoPins),
            clock: Box::new(DummyClock),
        };
        (InkService::new(ports, Platform::Win, "0.1.0"), notifier)
    }

    struct StubMsixRuntime;
    impl PackageRuntime for StubMsixRuntime {
        fn channel(&self) -> InstallChannel {
            InstallChannel::MsixStore
        }
        fn package_full_name(&self) -> Option<String> {
            Some("com.ssamuniverse.shookshok_0.1.0.0_x64__abc".into())
        }
    }

    struct StubBlockedAutostart;
    impl AutostartControl for StubBlockedAutostart {
        fn backend(&self) -> AutostartBackend {
            AutostartBackend::StartupTask
        }
        fn set_enabled(&mut self, enabled: bool) -> Result<AutostartNotice, String> {
            Ok(evaluate_startup_task(enabled, StartupTaskState::DisabledByUser))
        }
    }

    struct StubUpdater;
    impl Updater for StubUpdater {
        fn check_and_stage(&mut self) -> Result<Option<ReadyUpdate>, String> {
            Ok(Some(ReadyUpdate { version: "0.2.0.0".into(), channel: "store" }))
        }
    }

    #[test]
    fn 기본값은_비패키지_noop이고_어댑터를_꽂으면_상태에_반영된다() {
        let (mut svc, notifier) = make_service(true);
        assert_eq!(svc.install_channel(), InstallChannel::Unpackaged);
        assert!(!svc.is_packaged());
        assert!(svc.state().location.portable);
        assert_eq!(svc.state().autostart_notice, None);
        assert_eq!(svc.check_update(), Ok(None));

        // MSIX 런타임 연결 시 channel이 msix-store로 바뀌고 포터블 표시는 꺼진다.
        svc.set_package_runtime(Box::new(StubMsixRuntime));
        assert!(svc.is_packaged());
        let st = svc.state();
        assert_eq!(st.channel, InstallChannel::MsixStore);
        assert!(!st.location.portable);

        // DisabledByUser 시 설정 화면 안내 한 줄이 상태에 실리고 알림이 나간다.
        let before = *notifier.0.lock().unwrap();
        svc.set_autostart(Box::new(StubBlockedAutostart));
        let notice = svc.sync_autostart_via_port(true).unwrap();
        assert!(notice.blocked_by_user);
        assert_eq!(svc.state().autostart_notice.as_deref(), Some("Windows 시작 앱 설정에서 켜 주세요"));
        assert!(*notifier.0.lock().unwrap() > before);

        // 끄기로 전환하면 안내가 걷힌다.
        svc.sync_autostart_via_port(false).unwrap();
        assert_eq!(svc.state().autostart_notice, None);

        // 업데이터 포트 연결 확인
        svc.set_updater(Box::new(StubUpdater));
        assert_eq!(svc.check_update(), Ok(Some(ReadyUpdate { version: "0.2.0.0".into(), channel: "store" })));
    }

    #[test]
    fn 바탕화면_바로가기_상태는_패키지일_때만_싣고_바뀔_때만_알린다() {
        let (mut svc, notifier) = make_service(false);
        svc.set_desktop_shortcut(Some(true));
        assert_eq!(svc.state().desktop_shortcut, None, "비패키지는 바로가기를 다루지 않는다");

        svc.set_package_runtime(Box::new(StubMsixRuntime));
        let before = *notifier.0.lock().unwrap();
        svc.set_desktop_shortcut(Some(true));
        assert_eq!(svc.state().desktop_shortcut, Some(true));
        let after = *notifier.0.lock().unwrap();
        assert!(after > before);

        svc.set_desktop_shortcut(Some(true));
        assert_eq!(*notifier.0.lock().unwrap(), after, "같은 값이면 다시 알리지 않는다");

        svc.set_desktop_shortcut(Some(false));
        assert_eq!(svc.state().desktop_shortcut, Some(false));
        let json = serde_json::to_value(svc.state()).unwrap();
        assert_eq!(json["desktopShortcut"], Value::Bool(false));
        assert!(json.get("desktopShortcutOffer").is_none(), "제안 중이 아니면 싣지 않는다");

        svc.report_desktop_shortcut(Some(false), Some(true), false);
        assert_eq!(serde_json::to_value(svc.state()).unwrap()["desktopShortcutOffer"], Value::Bool(true));
        let before = *notifier.0.lock().unwrap();
        svc.report_desktop_shortcut(Some(false), None, true);
        assert_eq!(serde_json::to_value(svc.state()).unwrap()["desktopShortcutOffer"], Value::Bool(true), "None은 제안 상태를 그대로 둔다");
        assert!(*notifier.0.lock().unwrap() > before, "만들기가 막혀 값이 같아도 화면을 실제 값으로 되돌린다");
    }

    #[test]
    fn 비패키지는_바로가기_제안을_싣지_않는다() {
        let (mut svc, _notifier) = make_service(false);
        svc.report_desktop_shortcut(Some(true), Some(true), true);
        let json = serde_json::to_value(svc.state()).unwrap();
        assert!(json.get("desktopShortcut").is_none());
        assert!(json.get("desktopShortcutOffer").is_none());
    }

    #[test]
    fn 업데이트_기록_저장은_비동기_저장소_flush까지_동기화하고_오류를_전파한다() {
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

        struct FlushTrackingStore {
            flushes: Arc<AtomicUsize>,
            fail_flush: Arc<AtomicBool>,
        }
        impl SettingsStore for FlushTrackingStore {
            fn load(&mut self) -> Loaded {
                Loaded::default()
            }
            fn save_section(&mut self, _name: &str, _data: &Value) -> Result<(), StoreError> {
                Ok(())
            }
            fn flush(&mut self) -> Result<(), StoreError> {
                self.flushes.fetch_add(1, Ordering::SeqCst);
                if self.fail_flush.load(Ordering::SeqCst) {
                    Err(StoreError::Io("disk full".into()))
                } else {
                    Ok(())
                }
            }
            fn location(&self) -> StoreLocation {
                StoreLocation {
                    path: "C:\\Users\\t\\AppData\\Roaming\\Shookshok\\settings.json".into(),
                    portable: false,
                    read_only: false,
                }
            }
        }

        let flushes = Arc::new(AtomicUsize::new(0));
        let fail_flush = Arc::new(AtomicBool::new(false));
        let ports = Ports {
            hotkeys: Box::new(DummyHotkeys),
            probe: Box::new(DummyProbe),
            store: Box::new(FlushTrackingStore {
                flushes: flushes.clone(),
                fail_flush: fail_flush.clone(),
            }),
            notifier: Box::new(CountingNotifier::default()),
            screen: Box::new(DummyScreen),
            windows: Box::new(DummyScreen),
            monitors: Box::new(DummyScreen),
            overlay: Box::new(DummyOverlay),
            elements: Box::new(DummyElements),
            vision: Box::new(NoVision),
            clipboard: Box::new(DummyDesk),
            files: Box::new(DummyDesk),
            pins: Box::new(NoPins),
            clock: Box::new(DummyClock),
        };
        let mut svc = InkService::new(ports, Platform::Win, "0.1.0");

        svc.save_update_record(UpdateRecord::LastReleaseSeq(7)).unwrap();
        assert_eq!(flushes.load(Ordering::SeqCst), 1);
        assert_eq!(svc.settings().get("update.lastReleaseSeq").and_then(Value::as_u64), Some(7));

        fail_flush.store(true, Ordering::SeqCst);
        let err = svc.save_update_record(UpdateRecord::Inflight("{\"v\":1}".into()));
        assert!(err.is_err());
        assert_eq!(flushes.load(Ordering::SeqCst), 2);
        assert_eq!(svc.settings().str("update.inflight"), "");
    }

    #[test]
    fn 자동_실행_반영은_잠금_밖에서_돌고_더_새_요청이_있으면_앞_요청은_건너뛴다() {
        use std::sync::atomic::AtomicUsize;
        struct CountingAutostart(Arc<AtomicUsize>);
        impl AutostartControl for CountingAutostart {
            fn set_enabled(&mut self, enabled: bool) -> Result<AutostartNotice, String> {
                self.0.fetch_add(1, Ordering::SeqCst);
                Ok(evaluate_startup_task(enabled, StartupTaskState::DisabledByUser))
            }
        }
        let (mut svc, _) = make_service(true);
        let calls = Arc::new(AtomicUsize::new(0));
        svc.set_autostart(Box::new(CountingAutostart(Arc::clone(&calls))));

        // 켜기 요청 뒤 곧바로 끄기 요청 — 앞 요청은 OS를 부르지도, 안내를 남기지도 않는다
        let on = svc.begin_autostart_sync();
        let off = svc.begin_autostart_sync();
        assert!(on.run(true).is_none(), "밀린 요청은 OS를 부르지 않는다");
        let res = off.run(false).expect("최신 요청은 반영한다");
        svc.finish_autostart_sync(&off, &res);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(svc.state().autostart_notice, None);

        // 잠금 밖 손잡이는 서비스와 따로 다른 스레드에서 돈다
        let on = svc.begin_autostart_sync();
        let res = std::thread::spawn(move || {
            let r = on.run(true).expect("최신 요청");
            (on, r)
        })
        .join()
        .unwrap();
        svc.finish_autostart_sync(&res.0, &res.1);
        assert_eq!(svc.state().autostart_notice.as_deref(), Some("Windows 시작 앱 설정에서 켜 주세요"));
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }
}
