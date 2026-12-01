//! macOS 캡처 찰칵 소리 재생(`NSSound` 비동기 재생).

use objc2::rc::Retained;
use objc2::AnyThread;
use objc2_app_kit::NSSound;
use objc2_foundation::{NSData, NSString};
use std::cell::RefCell;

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

/// 설정(`capture.sound`)이 켜졌을 때 메인 스레드에서 찰칵 소리를 재생한다(블로킹 없음).
pub fn play_shutter() {
    thread_local! {
        static RING: RefCell<(Vec<Retained<NSSound>>, usize)> = const { RefCell::new((Vec::new(), 0)) };
    }
    RING.with(|cell| {
        let mut guard = cell.borrow_mut();
        let (pool, next_idx) = &mut *guard;
        // 아직 재생 중이지 않은 슬롯이 있으면 재사용하고, 모두 사용 중이고 상한 전이면 새 슬롯을 만든다.
        let slot = if let Some(idx) = pool.iter().position(|s| !s.isPlaying()) {
            idx
        } else if pool.len() < RING_SLOTS {
            if let Some(s) = load_shutter_sound() {
                pool.push(s);
                pool.len() - 1
            } else {
                return;
            }
        } else {
            let idx = *next_idx % pool.len();
            *next_idx = idx + 1;
            idx
        };
        let sound = &pool[slot];
        if sound.isPlaying() {
            sound.stop();
        }
        sound.setCurrentTime(0.0);
        sound.play();
    });
}
