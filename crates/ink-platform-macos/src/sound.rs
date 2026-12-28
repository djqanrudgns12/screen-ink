//! macOS 캡처 찰칵 소리 재생(전용 스레드의 `NSSound`).

use objc2::rc::{autoreleasepool, Retained};
use objc2::AnyThread;
use objc2_app_kit::NSSound;
use objc2_foundation::{NSData, NSString};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::OnceLock;

const SYSTEM_SHUTTER: &str = "/System/Library/Components/CoreAudio.component/Contents/SharedSupport/SystemSounds/system/Screen Capture.aif";
const RING_SLOTS: usize = 3;

fn load_shutter_sound() -> Option<Retained<NSSound>> {
    if std::path::Path::new(SYSTEM_SHUTTER).exists() {
        let path = NSString::from_str(SYSTEM_SHUTTER);
        if let Some(s) = NSSound::initWithContentsOfFile_byReference(NSSound::alloc(), &path, true) {
            return Some(s);
        }
    }
    let data = NSData::with_bytes(ink_domain::sound::shutter_wav());
    NSSound::initWithData(NSSound::alloc(), &data)
}

/// 소리 객체를 돌려 쓰는 묶음. 재생 스레드 하나만 만들고 쓴다.
#[derive(Default)]
struct Ring {
    pool: Vec<Retained<NSSound>>,
    next: usize,
}

impl Ring {
    fn play(&mut self) {
        // 아직 재생 중이지 않은 슬롯이 있으면 재사용하고, 모두 사용 중이고 상한 전이면 새 슬롯을 만든다.
        let slot = if let Some(idx) = self.pool.iter().position(|s| !s.isPlaying()) {
            idx
        } else if self.pool.len() < RING_SLOTS {
            let Some(s) = load_shutter_sound() else { return };
            self.pool.push(s);
            self.pool.len() - 1
        } else {
            let idx = self.next % self.pool.len();
            self.next = idx + 1;
            idx
        };
        let sound = &self.pool[slot];
        if sound.isPlaying() {
            sound.stop();
        }
        sound.setCurrentTime(0.0);
        sound.play();
    }
}

fn player() -> Option<&'static SyncSender<()>> {
    static PLAYER: OnceLock<Option<SyncSender<()>>> = OnceLock::new();
    PLAYER
        .get_or_init(|| {
            let (tx, rx) = sync_channel::<()>(RING_SLOTS);
            std::thread::Builder::new()
                .name("ink-shutter".into())
                .spawn(move || {
                    let mut ring = Ring::default();
                    while rx.recv().is_ok() {
                        autoreleasepool(|_| ring.play());
                    }
                })
                .map_err(|e| log::warn!("찰칵 소리 스레드 시작 실패: {e}"))
                .ok()
                .map(|_| tx)
        })
        .as_ref()
}

/// 설정(`capture.sound`)이 켜졌을 때 찰칵 소리를 재생하도록 맡기고 바로 돌아온다.
///
/// `NSSound`는 재생을 시작할 때 출력 장치를 여는데, USB 오디오 등에서는 1초 가까이 걸린다.
/// 메인 스레드에서 부르면 그동안 화면 효과와 완료 카드가 멈추므로 전용 스레드에서 연다.
/// 장치가 막혀 요청이 밀리면 뒤늦게 몰아서 울리지 않게 넘치는 요청은 버린다.
pub fn play_shutter() {
    if let Some(tx) = player() {
        let _ = tx.try_send(());
    }
}
