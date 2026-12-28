# 슉쇽(Shookshok) 2.1.11 릴리스 노트

- **작성 기준**: `v2.1.8` → `main` (`v2.1.11`, 2026-12-29)
- **상태**: macOS 전용 수정 판. 캡처 완료 프리뷰 카드가 정한 시간이 지나도 닫히지 않던 결함과, 캡처할 때마다 화면이 잠깐 멈추던 결함을 고친다. Windows는 이 두 결함이 없어 2.1.8을 그대로 두고, 이 릴리스에는 직전 `latest-win-exe.json`·`latest-win-exe.json.minisig`(2.1.8)만 붙인다. Microsoft Store판은 그대로다(2.1.9·2.1.10은 Store판 전용).
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [notes-2.1.8.md](notes-2.1.8.md)

---

## 1. 업데이트 알림 요약

`scripts/release-mac.sh`는 아래 표를 `latest-mac.json`의 `notes`·`note_items`로 넣는다(업데이트 창에는 앞 3개).

| 순서 | 분류 | 제목 | 한 줄 설명 |
|---|---|---|---|
| **노트 1** | `fix` | `완료 카드 닫힘` | `캡처 완료 카드가 정한 시간에 맞춰 닫혀요` |
| **노트 2** | `speed` | `캡처 멈칫함` | `찰칵 소리가 켜져 있어도 캡처가 멈칫하지 않아요` |
| **노트 3** | `polish` | `영어 화면` | `영어 화면에 남은 한국어 단축키 이름을 옮겼어요` |

| 순서 | 분류 | Title | Summary |
|---|---|---|---|
| **Note 1** | `fix` | `Capture card timing` | `The capture card now closes at the time you set` |
| **Note 2** | `speed` | `Smoother capture` | `The shutter sound no longer makes captures stutter` |
| **Note 3** | `polish` | `English screens` | `Leftover Korean shortcut names are now in English` |

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (macOS v2.1.8 → 2.1.11)

- **캡처 완료 카드가 정한 시간에 닫혀요 (macOS)**: 완료 프리뷰 카드를 3·5·10·15초로 정해도 카드가 닫히지 않고, 남은 시간을 보여 주는 가로줄도 줄어들지 않는 문제가 있었습니다. 카드의 단추를 한 번 누르면 그다음 카드부터 마우스가 카드 위에 있다고 잘못 읽어 시간이 멈춘 것이 원인이었습니다. 이제 실제 마우스 위치만 보고 판단합니다. 카드 위에 마우스를 올리면 시간이 멈추고, 벗어나면 다시 줄어듭니다.
- **캡처할 때 화면이 멈칫하지 않아요 (macOS)**: 찰칵 소리를 켜 두면 캡처할 때마다 소리 장치를 여는 동안 슉쇽 화면이 함께 멈췄습니다. USB 스피커·이어폰처럼 여는 데 오래 걸리는 장치에서는 1초 가까이 멈추기도 했습니다. 이제 소리를 따로 준비해 캡처 효과와 완료 카드가 바로 나옵니다.
- **그 밖의 수정**: 영어 화면의 단축키 목록에 한국어로 남아 있던 캡처 이름 6개를 영어로 옮겼습니다. 트레이 메뉴 아래쪽 단추 세 개를 글자 폭에 맞게 나누고, 업데이트 알림 창이 배율이 다른 모니터에서 잘리지 않게 했습니다.

---

### 설치 · 업데이트 채널 안내

- **macOS (Apple Silicon)**: `Shookshok_2.1.11_aarch64.dmg`. 이미 설치했다면 앱 안 업데이트로 바로 올라가고, 화면 기록·손쉬운 사용 권한도 그대로 유지됩니다.
- **Windows (Microsoft Store · 직접 설치본 / 포터블)**: 이번 판은 macOS 수정만 담았습니다. [v2.1.8 릴리스](https://github.com/djqanrudgns12/screen-ink/releases/tag/v2.1.8)의 `Shookshok_2.1.8_x64-setup.exe`·`Shookshok_2.1.8_x64-portable.zip`을 그대로 쓰며, Windows 앱에는 업데이트 알림이 뜨지 않습니다.

---

## 3. English Release Notes

### What's Changed (macOS v2.1.8 → 2.1.11)

- **The capture card closes on time (macOS)**: With the capture card set to 3, 5, 10 or 15 seconds, the card could stay open and the line showing the time left did not shrink. After you clicked a button on the card once, the next card wrongly believed the pointer was still over it and stopped its timer. The card now goes by where the pointer really is: the timer pauses while the pointer is over the card and continues when it leaves.
- **Captures no longer stutter (macOS)**: With the shutter sound on, Shookshok froze during every capture while the sound device was opening. On slower devices such as USB speakers or headsets that could take close to a second. The sound is now prepared separately, so the capture effect and the card appear right away.
- **Other fixes**: Six capture names that were still in Korean on the English shortcut list are now in English. The three buttons at the bottom of the tray menu share the width to fit their labels, and the update window is no longer cut off on monitors with different scaling.

---

### Install & Update Channels

- **macOS (Apple Silicon)**: `Shookshok_2.1.11_aarch64.dmg`. If Shookshok is already installed, the in-app update brings it up to date and keeps your Screen Recording and Accessibility permissions.
- **Windows (Microsoft Store, installer / portable)**: This release only contains macOS fixes. Keep using `Shookshok_2.1.8_x64-setup.exe` or `Shookshok_2.1.8_x64-portable.zip` from the [v2.1.8 release](https://github.com/djqanrudgns12/screen-ink/releases/tag/v2.1.8); the Windows app shows no update prompt.
