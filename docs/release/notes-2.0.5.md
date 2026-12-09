# 슉쇽(ShookShok) 2.0.5 릴리스 노트

- **작성 기준**: `v1.9.9` → `main` (`v2.0.5`, 2026-12-09).
- **상태**: 클립보드 보관함, 요소 라이브러리, 타이머 위젯, 텍스트 핀 글자 수정을 더하고 Windows 빠른 캡처 기본 키를 `Ctrl+F1`로 바꾼 기능 릴리스. Windows(NSIS·Portable·서명 피드·Store MSIX)와 macOS 자산을 함께 낸다.
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [notes-1.9.9.md](notes-1.9.9.md)

---

## 1. 업데이트 알림 요약 (각 40자 안팎)

`scripts/sign-release-feeds.mjs`는 아래 표의 문구를 `latest-win-exe.json`의 `notes`로 넣는다(1~2번 강조, 3~5번 변경).

| 순서 | 상태 | 문구 | 글자 수(공백 포함) |
|---|---|---|---:|
| **노트 1** | 확정 | `클립보드 보관함: Alt+V로 최근 복사한 글·그림을 다시 써요` | 33자 |
| **노트 2** | 확정 | `요소 라이브러리: 캡처·판서에 도형·스티커·아이콘을 넣어요` | 32자 |
| **노트 3** | 확정 | `타이머를 테두리 없는 위젯으로 띄우고 크기를 바꿔요` | 28자 |
| **노트 4** | 확정 | `붙여 넣은 텍스트 핀의 글자를 바로 고칠 수 있어요` | 28자 |
| **노트 5** | 확정 | `Windows 빠른 캡처 기본 키가 Ctrl+F1로 바뀌었어요` | 32자 |

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (v1.9.9 → 2.0.5)

- **클립보드 보관함**: 최근 복사한 글과 그림을 이 PC에만 모아 두고 `Alt+V`(맥 `⌥V`)로 열어 다시 복사합니다. 1~8 숫자로 바로 고르고, 검색·고정·삭제·화면에 고정·판서로 열기를 지원합니다. 암호 관리자처럼 비밀로 표시된 항목은 기본으로 저장하지 않고, 제외할 앱을 정할 수 있습니다. 설정의 '클립보드 보관함' 탭에서 끄거나 모두 지울 수 있습니다.
- **요소 라이브러리**: 캡처·판서·확대판서·칠판에서 도형·스티커·이모지·아이콘을 한/영으로 검색해 넣고, 크기를 자유롭게 조절합니다. 모든 요소의 한·영 이름을 다시 달아 '칼'·'sword'처럼 어느 말로 쳐도 정확히 찾고, 관련 없는 결과와 글자뿐인 요소는 뺐습니다. 패널을 키워 한 번에 더 많이 보여 줍니다. 인터넷 없이 동작하고, 출처 표시가 필요한 요소는 저장·복사한 그림에 출처 정보를 함께 담습니다.
- **타이머 위젯**: 타이머(`Alt+4`)를 테두리 없는 위젯으로 띄워 원하는 크기로 바꾸고, 시간을 직접 입력할 수 있습니다. 캡처에 타이머를 포함할지도 고를 수 있습니다.
- **텍스트 핀 글자 수정**: 클립보드에서 붙여 넣은 텍스트 핀을 '글자 수정' 단추(`Ctrl+E`, 맥 `⌘E`)나 오른쪽 클릭 '텍스트 수정'으로 바로 고칩니다. 실행 취소·다시 실행과 한글 입력을 지원합니다.
- **Windows 빠른 캡처 기본 키 `Ctrl+F1`**: 다른 프로그램과 겹치기 쉬운 `F2` 대신 `Ctrl+F1`이 새 기본값입니다. 기존 `F2` 사용자는 그대로 쓰고, 한 번 안내를 받아 원하면 바꿀 수 있습니다. 맥은 그대로 `F2`입니다.
- **트레이 메뉴도 캡처**: 트레이 메뉴를 연 채 캡처하면 메뉴까지 찍히고, 메뉴에서 기능을 고를 때 메뉴 잔상이 남지 않습니다.
- **익명 사용 통계 정리**: 정보 탭의 '개인정보·연결'에서 통계를 켜고 끄며, 최근 보낸 항목을 그대로 볼 수 있습니다.
- **안정성**: 다른 프로그램이 클립보드를 잠시 잡고 있어도 다시 시도해 복사가 실패하지 않고, 업데이트 적용 중 대기와 내려받기 실패 안내를 보강했습니다. 맥에서 앱을 켠 뒤 두 번째 화면 녹화부터 저장되지 않던 문제를 고쳤습니다.

### 설치 · 업데이트 채널 안내

- **Windows (Microsoft Store · 1순위)**: Microsoft Store에서 자동 업데이트됩니다(Store 심사 뒤 반영, 외부 업데이터 통신 0건 · 선택적 익명 통계만 프록시 전송).
- **Windows (직접 설치본 / 포터블)**: `Shookshok_2.0.5_x64-setup.exe` 또는 `Shookshok_2.0.5_x64-portable.zip` (인앱 자동 업데이트 및 `minisign` 서명·SHA-256 무결성 검증 지원).
- **macOS (Apple Silicon)**: `Shookshok_2.0.5_aarch64.dmg` 또는 `Shookshok_2.0.5_aarch64.app.zip` (앱 내 업데이트 뒤에도 화면 기록·손쉬운 사용 권한 유지).

---

## 3. English Release Notes

### What's Changed (v1.9.9 → 2.0.5)

- **Clipboard Vault**: Keeps your recent copied text and images on this PC only. Press `Alt+V` (`⌥V` on Mac) to copy them again, pick with 1–8, search, pin, delete, pin to screen or open in Draw. Items marked as secret, such as from password managers, are not saved by default, and you can exclude apps. Turn it off or clear it in the Clipboard Vault tab in Settings.
- **Elements library**: Search shapes, stickers, emoji and icons in Korean or English and place them in Capture, Draw, Zoom Draw and Board, then resize freely. Every element was relabeled in Korean and English so searches like "knife" or "칼" find exactly what you mean, without unrelated or text-only results, and the larger panel shows more at once. Works offline, and elements that need attribution carry it in saved or copied images.
- **Timer widget**: Show the Timer (`Alt+4`) as a borderless widget, resize it freely and type the time directly. You can choose whether captures include the timer.
- **Edit text pins**: Use the Edit text button (`Ctrl+E`, `⌘E` on Mac) or right-click and choose Edit text to fix a text pin pasted from the clipboard in place, with undo, redo and IME input.
- **New Windows quick capture key `Ctrl+F1`**: `Ctrl+F1` replaces `F2`, which often conflicts with other apps. Existing `F2` users keep their key and get a one-time notice to switch if they like. Mac stays on `F2`.
- **Capture the tray menu**: Capturing with the tray menu open now includes the menu, and choosing a feature from the menu leaves no afterimage.
- **Anonymous usage stats**: Turn stats on or off under Privacy & network in the About tab, and see exactly what was sent recently.
- **Stability**: Copying retries when another app briefly holds the clipboard, and update waits and download-failure guidance are improved. Fixed screen recordings on Mac failing to save after the first one in a session.

---

### Install & Update Channels

- **Windows (Microsoft Store)**: Updates automatically through the Microsoft Store.
- **Windows (installer / portable)**: `Shookshok_2.0.5_x64-setup.exe` or `Shookshok_2.0.5_x64-portable.zip`, with in-app updates verified by `minisign` signature and SHA-256.
- **macOS (Apple Silicon)**: `Shookshok_2.0.5_aarch64.dmg` or `Shookshok_2.0.5_aarch64.app.zip`. Screen Recording and Accessibility permissions are kept after in-app updates.
