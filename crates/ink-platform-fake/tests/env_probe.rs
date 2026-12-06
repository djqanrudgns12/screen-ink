//! 1.8.6 스토어판 "응답 없음" 회귀 시험: 설정 창·마법사·권한 감시·녹화 시작이 잠금 안(UI 스레드)에서
//! OS 권한 서비스(마이크·패키지 정보)를 부르지 않고, 탐지 일꾼이 모아 온 값을 반영만 하는지 본다.

use ink_app::{CaptureInput, EnvRefresh, EnvRefresher, EnvSnapshot, InkService, MicAccess, MicStatus, PackageRuntime};
use ink_domain::package::InstallChannel;
use ink_domain::shortcuts::{KeyboardEnv, Platform};
use ink_platform_fake::FakeWorld;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// 일꾼에게 간 부탁을 적어 두는 가짜 탐지 일꾼.
#[derive(Clone, Default)]
struct Requests(Arc<Mutex<Vec<EnvRefresh>>>);

impl EnvRefresher for Requests {
    fn request(&self, scope: EnvRefresh) {
        self.0.lock().unwrap().push(scope);
    }
}

impl Requests {
    fn take(&self) -> Vec<EnvRefresh> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
}

fn service(w: &FakeWorld, platform: Platform) -> (InkService, Requests) {
    {
        let mut r = w.recorder.0.lock().unwrap();
        r.mic = true;
        r.mic_access = MicAccess::Granted;
    }
    let mut s = InkService::new(w.ports(), platform, "test");
    s.start();
    w.install_recorder(&mut s);
    let requests = Requests::default();
    s.set_env_refresher(Box::new(requests.clone()));
    (s, requests)
}

fn reset_reads(w: &FakeWorld) {
    w.probe.0.lock().unwrap().env_reads = 0;
    w.recorder.0.lock().unwrap().mic_reads = 0;
}

fn reads(w: &FakeWorld) -> (usize, usize) {
    (w.probe.0.lock().unwrap().env_reads, w.recorder.0.lock().unwrap().mic_reads)
}

fn states(w: &FakeWorld) -> usize {
    w.notifier.0.lock().unwrap().states
}

fn snapshot(mic: Option<MicAccess>, running: &[&str]) -> EnvSnapshot {
    EnvSnapshot {
        permissions: Some((true, false)),
        mic,
        keyboard: KeyboardEnv::default(),
        apps: Some((running.iter().map(|s| s.to_string()).collect(), None)),
    }
}

#[test]
fn 시작할_때는_마이크_권한을_묻지_않는다() {
    let w = FakeWorld::new();
    w.probe.0.lock().unwrap().running = vec!["Snipaste.exe".into()];
    let s = InkService::new(w.ports(), Platform::Win, "test");
    // 대체 앱은 시작 때 바로 읽는다(마이크는 녹화기를 끼운 뒤 일꾼이 채운다)
    assert_eq!(s.environment().keep.get("snipaste"), Some(&true));
    assert_eq!(w.recorder.0.lock().unwrap().mic_reads, 0);
}

#[test]
fn 설정_창_열기는_잠금_안에서_탐지하지_않고_일꾼에게_맡긴다() {
    let w = FakeWorld::new();
    let (mut s, requests) = service(&w, Platform::Win);
    requests.take();
    reset_reads(&w);
    let before = states(&w);
    s.begin_settings_session();
    assert_eq!(reads(&w), (0, 0), "설정 창을 여는 순간 OS 권한·앱 목록을 읽지 않는다");
    assert_eq!(requests.take(), vec![EnvRefresh::Full]);
    assert_eq!(states(&w), before + 1, "지금 가진 값으로 바로 그린다");
}

#[test]
fn 일꾼_결과_반영은_다른_프로세스를_부르지_않고_바뀔_때만_상태를_보낸다() {
    let w = FakeWorld::new();
    let (mut s, _requests) = service(&w, Platform::Mac);
    reset_reads(&w);
    let before = states(&w);
    assert!(s.apply_environment(snapshot(Some(MicAccess::Denied), &["Snipaste.exe"])));
    assert_eq!(states(&w), before + 1);
    assert_eq!(reads(&w), (0, 0), "반영은 모아 온 값만 쓴다");
    let st = s.state();
    assert_eq!(st.microphone, Some(MicStatus::Denied));
    assert_eq!(st.permissions.map(|p| (p.screen, p.accessibility)), Some((true, false)));
    assert_eq!(s.environment().keep.get("snipaste"), Some(&true));
    // 같은 값이면 다시 보내지 않는다(권한 점검은 1초마다 묻는다)
    assert!(!s.apply_environment(snapshot(Some(MicAccess::Denied), &["Snipaste.exe"])));
    assert_eq!(states(&w), before + 1);
    // 앱을 끄면 다시 보낸다
    assert!(s.apply_environment(snapshot(Some(MicAccess::Denied), &[])));
    assert_eq!(s.environment().keep.get("snipaste"), Some(&false));
}

#[test]
fn 마이크를_못_읽은_탐지는_앞_값을_지킨다() {
    let w = FakeWorld::new();
    let (mut s, _requests) = service(&w, Platform::Win);
    s.apply_environment(snapshot(Some(MicAccess::Granted), &[]));
    assert_eq!(s.state().microphone, Some(MicStatus::Granted));
    // 권한 서비스가 멈춰 시간 안에 못 읽었다 → None
    assert!(!s.apply_environment(snapshot(None, &[])));
    assert_eq!(s.state().microphone, Some(MicStatus::Granted));
}

#[test]
fn 녹화기를_끼우기_전의_지원_안_함은_탐지가_늦어도_남지_않는다() {
    let w = FakeWorld::new();
    let mut s = InkService::new(w.ports(), Platform::Win, "test");
    assert_eq!(s.state().microphone, Some(MicStatus::Unsupported), "가짜 기본 녹화기는 마이크 없음");
    w.recorder.0.lock().unwrap().mic = true;
    w.install_recorder(&mut s);
    s.apply_environment(snapshot(None, &[]));
    assert_eq!(s.state().microphone, None, "모름으로 두고 다음 탐지를 기다린다");
}

#[test]
fn 녹화_시작은_일꾼이_읽어_둔_마이크_값을_쓴다() {
    let w = FakeWorld::new();
    let (mut s, requests) = service(&w, Platform::Mac);
    assert!(s.update_setting("record.mic", &serde_json::json!(true)).ok);
    s.apply_environment(snapshot(Some(MicAccess::Granted), &[]));
    requests.take();
    reset_reads(&w);
    s.on_hotkey("record");
    assert_eq!(requests.take(), vec![EnvRefresh::Permissions], "고르는 동안 새로 읽어 달라고 부탁한다");
    s.capture_input(CaptureInput::Down { x: 400, y: 300, button: 0 });
    s.capture_input(CaptureInput::Up { x: 400, y: 300, button: 0 });
    assert!(s.recording_active());
    assert_eq!(w.recorder.0.lock().unwrap().mic_reads, 0, "녹화 시작이 OS 권한 서비스를 기다리지 않는다");
    assert!(w.recorder.0.lock().unwrap().started.last().unwrap().mic_device.is_some());
    s.stop_recording();

    // 일꾼이 거부를 읽어 왔으면 그 값대로 영상만 녹화
    s.apply_environment(snapshot(Some(MicAccess::Denied), &[]));
    s.on_hotkey("record");
    s.capture_input(CaptureInput::Down { x: 400, y: 300, button: 0 });
    s.capture_input(CaptureInput::Up { x: 400, y: 300, button: 0 });
    assert_eq!(w.recorder.0.lock().unwrap().mic_reads, 0);
    assert_eq!(w.recorder.0.lock().unwrap().started.last().unwrap().mic_device, None);
    s.stop_recording();
}

#[test]
fn 첫_녹화에서_권한_탐지가_시간을_넘겨도_동기로_묻지_않는다() {
    let w = FakeWorld::new();
    let (mut s, requests) = service(&w, Platform::Win);
    s.set_record_async(true);
    assert!(s.update_setting("record.mic", &serde_json::json!(true)).ok);
    reset_reads(&w);
    requests.take();
    s.on_hotkey("record");
    assert_eq!(requests.take(), vec![EnvRefresh::Permissions]);
    s.apply_environment(snapshot(None, &[]));
    s.capture_input(CaptureInput::Down { x: 400, y: 300, button: 0 });
    s.capture_input(CaptureInput::Up { x: 400, y: 300, button: 0 });

    assert!(w.recorder.0.lock().unwrap().started.is_empty());
    assert_eq!(w.last_island().unwrap().text, "마이크 권한을 확인하고 있어요");
    s.tick_at(s.clock_ms() + 3_000);

    let waiter = s.record_waiter().expect("시간 만료 뒤 인코더 시작");
    assert!(waiter.wait_timeout(std::time::Duration::from_secs(3)));
    while s.poll_record_worker() {}
    assert!(s.recording_active());
    assert_eq!(w.recorder.0.lock().unwrap().mic_reads, 0);
    assert_eq!(w.recorder.0.lock().unwrap().started.last().unwrap().mic_device, None);
    let notice = w.last_island().unwrap();
    assert_eq!(notice.text, "마이크 권한을 확인하고 있어요");
    assert_eq!(notice.detail.as_deref(), Some("영상만 녹화해요"));
    s.stop_recording();
}

#[test]
fn 첫_녹화_권한_대기는_취소할_수_있고_제때_허용되면_마이크를_켠다() {
    let w = FakeWorld::new();
    let (mut s, _) = service(&w, Platform::Win);
    assert!(s.update_setting("record.mic", &serde_json::json!(true)).ok);
    for cancel in [true, false] {
        s.on_hotkey("record");
        s.capture_input(CaptureInput::Down { x: 400, y: 300, button: 0 });
        s.capture_input(CaptureInput::Up { x: 400, y: 300, button: 0 });
        assert!(w.recorder.0.lock().unwrap().started.is_empty());
        if cancel {
            s.on_hotkey("record");
            s.tick_at(s.clock_ms() + 3_000);
            assert!(!s.recording_active());
        }
    }
    s.apply_environment(snapshot(Some(MicAccess::Granted), &[]));
    s.tick();
    assert!(s.state().recording.mic_on);
    assert_eq!(w.recorder.0.lock().unwrap().mic_reads, 0);
    s.stop_recording();
}

#[test]
fn 마이크를_끈_녹화는_탐지를_부탁하지_않는다() {
    let w = FakeWorld::new();
    let (mut s, requests) = service(&w, Platform::Win);
    assert!(s.update_setting("record.mic", &serde_json::json!(false)).ok);
    requests.take();
    s.on_hotkey("record");
    assert!(requests.take().is_empty());
}

struct CountingRuntime(Arc<AtomicUsize>);

impl PackageRuntime for CountingRuntime {
    fn channel(&self) -> InstallChannel {
        self.0.fetch_add(1, Ordering::SeqCst);
        InstallChannel::MsixStore
    }
}

#[test]
fn 설치_채널은_런타임을_꽂을_때_한_번만_판정한다() {
    let w = FakeWorld::new();
    let (mut s, _requests) = service(&w, Platform::Win);
    let calls = Arc::new(AtomicUsize::new(0));
    s.set_package_runtime(Box::new(CountingRuntime(calls.clone())));
    for _ in 0..50 {
        let _ = s.state();
        assert!(s.is_packaged());
        assert_eq!(s.install_channel(), InstallChannel::MsixStore);
    }
    assert_eq!(calls.load(Ordering::SeqCst), 1, "상태를 보낼 때마다 패키지 정보를 다시 묻지 않는다");
}

#[test]
fn 녹화기_장착시_마이크_권한을_동기_조회하지_않고_탐지_결과로_갱신한다() {
    use ink_domain::geometry::PhysRect;
    use ink_domain::recording::{RecPhase, RecTarget};

    let w = FakeWorld::new();
    {
        let mut r = w.recorder.0.lock().unwrap();
        r.mic = true;
        r.mic_access = MicAccess::Denied;
    }
    let mut s = InkService::new(w.ports(), Platform::Win, "test");
    s.start();
    reset_reads(&w);
    w.install_recorder(&mut s);

    assert_eq!(w.recorder.0.lock().unwrap().mic_reads, 0, "set_recorder는 마이크 권한을 동기 조회하면 안 된다");
    assert_eq!(s.state().microphone, None, "탐지 일꾼 결과 전까지 마이크 권한은 미확인(None)이어야 한다");

    // 탐지 일꾼이 읽어 온 결과로 갱신
    assert!(s.apply_environment(snapshot(Some(MicAccess::Denied), &[])));
    assert_eq!(s.state().microphone, Some(MicStatus::Denied));
    assert_eq!(w.recorder.0.lock().unwrap().mic_reads, 0);

    // 탐지 결과가 도착한 뒤에만 비동기 인코더를 시작한다.
    let w2 = FakeWorld::new();
    {
        let mut r = w2.recorder.0.lock().unwrap();
        r.mic = true;
        r.mic_access = MicAccess::Granted;
    }
    let layout = w2.screen.0.lock().unwrap().layout.clone();
    let mut s2 = InkService::new(w2.ports(), Platform::Win, "test");
    s2.start();
    w2.install_recorder(&mut s2);
    s2.set_record_async(true);
    assert!(s2.update_setting("record.mic", &serde_json::json!(true)).ok);
    reset_reads(&w2);

    s2.start_recording(RecTarget::Monitor { monitor_id: 0, rect: PhysRect::new(0, 0, 1920, 1080) }, &layout);
    assert_eq!(w2.recorder.0.lock().unwrap().mic_reads, 0, "start_recording 잠금 안에서 마이크 권한을 동기 조회하면 안 된다");
    assert_eq!(s2.state().recording.phase, RecPhase::Starting);
    assert!(s2.record_waiter().is_none());
    assert!(w2.recorder.0.lock().unwrap().started.is_empty());
    s2.apply_environment(snapshot(Some(MicAccess::Granted), &[]));
    s2.tick();
    let waiter = s2.record_waiter().expect("시작 작업 대기 핸들");
    assert!(waiter.wait_timeout(std::time::Duration::from_secs(3)));
    while s2.poll_record_worker() {}
    assert_eq!(s2.state().recording.phase, RecPhase::Recording);
    assert_eq!(s2.state().microphone, Some(MicStatus::Granted));
    assert!(s2.state().recording.mic_on);
    assert_eq!(w2.recorder.0.lock().unwrap().mic_reads, 0, "인코더는 탐지 일꾼의 결과만 쓴다");
    s2.stop_recording();
    if let Some(waiter) = s2.record_waiter() {
        assert!(waiter.wait_timeout(std::time::Duration::from_secs(3)));
    }
    while s2.poll_record_worker() {}
}
