//! Windows 캡처 찰칵 소리 재생(`PlaySoundW` 메모리 PCM 비동기 재생).

use windows::core::PCWSTR;
use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};

/// 설정(`capture.sound`)이 켜졌을 때 찰칵 소리를 재생한다(임시 파일 없음, 비동기).
pub fn play_shutter() {
    let wav = ink_domain::sound::shutter_wav();
    // SAFETY: `wav`는 `OnceLock`으로 프로그램 수명 동안 고정된 표준 PCM WAV 버퍼이며
    // `SND_MEMORY`는 `pszSound`를 메모리 WAV 데이터 포인터로 해석한다.
    unsafe {
        let _ = PlaySoundW(PCWSTR(wav.as_ptr().cast::<u16>()), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
    }
}
