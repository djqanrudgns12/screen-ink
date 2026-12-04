//! 이 PC 사정(권한·마이크·대체 앱·키보드) 탐지 일꾼.
//!
//! OS 권한 서비스(Windows camsvc·`Package.Current`, 맥 TCC)는 다른 프로세스를 거쳐 몇 초씩 멈출 수 있다.
//! 1.8.6 스토어판은 이것을 UI 스레드에서 `Ink` 잠금을 쥔 채 불러 설정 마법사가 "응답 없음"이 됐다.
//! 여기서는 전용 스레드가 잠금 없이 모으고, 반영만 메인 스레드에서 짧게 잠가 한다
//! ([`ink_app::InkService::apply_environment`] — 바뀐 게 있을 때만 상태를 보낸다).

use crate::Ink;
use ink_app::{EnvRefresh, EnvRefresher, EnvSnapshot, MicAccess, SystemProbe};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Manager, Runtime};

/// 마이크 권한 읽기를 기다리는 최대 시간. 넘으면 이번에는 앞 값을 그대로 두고, 멈춘 읽기가 끝날 때까지 다시 묻지 않는다.
const MIC_READ_TIMEOUT: Duration = Duration::from_secs(3);

/// 밀린 부탁 하나(넓은 쪽으로 합친다: `Full` > `Permissions`).
type Pending = Arc<(Mutex<Option<EnvRefresh>>, Condvar)>;

/// 탐지 부탁 창구. 복제해도 같은 일꾼을 가리킨다.
#[derive(Clone)]
pub(crate) struct EnvProbeWorker {
    pending: Pending,
}

impl EnvProbeWorker {
    /// 일꾼 스레드를 띄운다. `probe`는 서비스가 가진 것과 별도의 인스턴스다(잠금 밖에서 쓰므로).
    pub(crate) fn start<R: Runtime>(app: AppHandle<R>, probe: Box<dyn SystemProbe>) -> Self {
        let pending: Pending = Arc::new((Mutex::new(None), Condvar::new()));
        let queue = pending.clone();
        let spawned = std::thread::Builder::new().name("screen-ink-env-probe".into()).spawn(move || {
            let mut mic = MicReader::start();
            loop {
                let scope = next_request(&queue);
                let mut snap = autoreleased(|| EnvSnapshot::collect(&*probe, scope));
                snap.mic = mic.read();
                let h = app.clone();
                if app
                    .run_on_main_thread(move || {
                        if let Some(ink) = h.try_state::<Ink>() {
                            ink.lock().apply_environment(snap);
                        }
                    })
                    .is_err()
                {
                    // 이벤트 루프가 끝났다(앱 종료).
                    return;
                }
            }
        });
        if let Err(e) = spawned {
            log::warn!("env probe worker spawn failed: {e}");
        }
        Self { pending }
    }

    /// 다시 모아 달라고 부탁한다. 기다리지 않는다 — 이미 밀린 부탁이 있으면 넓은 쪽 하나로 합친다.
    pub(crate) fn request(&self, scope: EnvRefresh) {
        let (slot, wake) = &*self.pending;
        let mut slot = slot.lock().unwrap_or_else(|e| e.into_inner());
        *slot = Some(slot.map_or(scope, |prev| prev.max(scope)));
        wake.notify_one();
    }
}

impl EnvRefresher for EnvProbeWorker {
    fn request(&self, scope: EnvRefresh) {
        EnvProbeWorker::request(self, scope);
    }
}

fn next_request(pending: &Pending) -> EnvRefresh {
    let (slot, wake) = &**pending;
    let mut slot = slot.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        if let Some(scope) = slot.take() {
            return scope;
        }
        slot = wake.wait(slot).unwrap_or_else(|e| e.into_inner());
    }
}

/// 마이크 권한을 별도 스레드에서 시간 제한을 두고 읽는다. 읽기가 멈추면 끝날 때까지 새로 묻지 않고 `None`(앞 값 유지).
struct MicReader {
    link: Option<(mpsc::Sender<()>, mpsc::Receiver<MicAccess>)>,
    in_flight: bool,
}

impl MicReader {
    fn start() -> Self {
        let link = read_mic_access_fn().and_then(|read| {
            let (ask_tx, ask_rx) = mpsc::channel::<()>();
            let (answer_tx, answer_rx) = mpsc::channel::<MicAccess>();
            std::thread::Builder::new()
                .name("screen-ink-mic-probe".into())
                .spawn(move || {
                    while ask_rx.recv().is_ok() {
                        if answer_tx.send(autoreleased(read)).is_err() {
                            return;
                        }
                    }
                })
                .map_err(|e| log::warn!("mic probe spawn failed: {e}"))
                .ok()
                .map(|_| (ask_tx, answer_rx))
        });
        Self { link, in_flight: false }
    }

    fn read(&mut self) -> Option<MicAccess> {
        let (ask, answer) = self.link.as_ref()?;
        if self.in_flight {
            // 앞서 멈춘 읽기가 이제 끝났으면 그 값을 쓴다. 아직이면 이번에는 건너뛴다.
            return match answer.try_recv() {
                Ok(access) => {
                    self.in_flight = false;
                    Some(access)
                }
                Err(_) => None,
            };
        }
        ask.send(()).ok()?;
        match answer.recv_timeout(MIC_READ_TIMEOUT) {
            Ok(access) => Some(access),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                log::warn!("microphone permission read exceeded {}s; keeping previous value", MIC_READ_TIMEOUT.as_secs());
                self.in_flight = true;
                None
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                self.link = None;
                None
            }
        }
    }
}

/// 맥: 일꾼 스레드에는 자동 해제 풀이 없다 — 한 번 돌 때마다 비운다.
fn autoreleased<T>(f: impl FnOnce() -> T) -> T {
    #[cfg(target_os = "macos")]
    {
        ink_platform_macos::autoreleased(f)
    }
    #[cfg(not(target_os = "macos"))]
    {
        f()
    }
}

/// 이 OS의 마이크 권한 읽기(묻지 않음). 마이크 녹음을 지원하지 않는 OS는 `None`.
fn read_mic_access_fn() -> Option<fn() -> MicAccess> {
    #[cfg(windows)]
    {
        Some(ink_platform_windows::microphone::access)
    }
    #[cfg(target_os = "macos")]
    {
        Some(ink_platform_macos::permissions::microphone)
    }
    #[cfg(all(not(windows), not(target_os = "macos")))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 밀린_부탁은_넓은_쪽_하나로_합친다() {
        let pending: Pending = Arc::new((Mutex::new(None), Condvar::new()));
        let worker = EnvProbeWorker { pending: pending.clone() };
        worker.request(EnvRefresh::Permissions);
        worker.request(EnvRefresh::Full);
        worker.request(EnvRefresh::Permissions);
        assert_eq!(next_request(&pending), EnvRefresh::Full);
        assert!(pending.0.lock().unwrap().is_none());
    }

    #[test]
    fn 멈춘_마이크_읽기는_기다리지_않고_앞_값을_유지한다() {
        let (ask_tx, ask_rx) = mpsc::channel::<()>();
        let (answer_tx, answer_rx) = mpsc::channel::<MicAccess>();
        let mut reader = MicReader { link: Some((ask_tx, answer_rx)), in_flight: true };
        // 앞 읽기가 아직 안 끝났다: 묻지 않고 바로 None
        let started = std::time::Instant::now();
        assert_eq!(reader.read(), None);
        assert!(started.elapsed() < Duration::from_millis(500));
        assert!(ask_rx.try_recv().is_err(), "멈춘 동안 새로 묻지 않는다");
        // 멈춘 읽기가 끝나면 그 값을 쓰고 다음부터 다시 묻는다
        answer_tx.send(MicAccess::Denied).unwrap();
        assert_eq!(reader.read(), Some(MicAccess::Denied));
        assert!(!reader.in_flight);
    }
}
