# 슉쇽(ShookShok) 2.0.8 릴리스 노트

- **작성 기준**: `v2.0.6` → `main` (`v2.0.8`, 2026-12-10). 2.0.7은 태그 없이 건너뛰었다.
- **상태**: 2.0.6에서 Windows 확대 중 클릭 판서가 실패하던 결함의 긴급 수정과 기본 단축키 2판을 담은 릴리스. Windows(NSIS·Portable·서명 피드·Store MSIX)와 macOS 자산을 함께 낸다.
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [notes-2.0.6.md](notes-2.0.6.md)

---

## 1. 업데이트 알림 요약

`scripts/sign-release-feeds.mjs`는 아래 표를 `latest-win-exe.json`의 `notes`·`note_items`로 넣는다(업데이트 창에는 앞 3개).

| 순서 | 분류 | 제목 | 한 줄 설명 |
|---|---|---|---|
| **노트 1** | `fix` | `확대 중 클릭 판서` | `확대 중 클릭이 판서로 이어지지 않던 문제를 고쳤어요` |
| **노트 2** | `feature` | `새 기본 단축키` | `화면 모드 Ctrl+1~4, 창·보관함 Alt+1~4` |

| 순서 | 분류 | Title | Summary |
|---|---|---|---|
| **Note 1** | `fix` | `Click to draw while zoomed` | `Clicking while zoomed opens drawing again` |
| **Note 2** | `feature` | `New default shortcuts` | `Screen modes on Ctrl+1~4, windows and vault on Alt+1~4` |

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (v2.0.6 → 2.0.8)

- **확대 중 클릭 판서 (Windows)**: 2.0.6에서 주사율 60 Hz 화면(교실 TV·일반 모니터 대부분)으로 확대 중 클릭하면 판서 대신 '화면을 가져오지 못했어요'가 뜨고 확대가 꺼지던 문제를 고쳤습니다. 확대 화면을 멈추는 데 허용 시간보다 조금 더 걸리던 것이 원인이었습니다. 이제 넉넉히 기다리고, 그래도 늦으면 확대 창을 내린 뒤 화면을 새로 찍어 같은 확대 위치에서 판서를 엽니다. 확대 중 F1·F2 캡처도 같은 방식으로 고쳤습니다.
- **새 기본 단축키**: 새로 설치하면 그리기 Ctrl+1, 확대 Ctrl+2, 타이머 Ctrl+3, 칠판 Ctrl+4, 창 맨 위 Alt+1(Windows), 클립보드 보관함 Alt+2, 핀 붙이기 Alt+3, 핀 숨기기 Alt+4를 씁니다(맥은 ⌃1~4, ⌥2~4). 이미 쓰던 분은 업데이트해도 키가 바뀌지 않고, 옛 기본 키를 쓰고 있으면 새 키로 바꿀지 한 번만 묻습니다. 직접 바꾼 키와 다른 앱과 겹치는 키는 그대로 둡니다.

---

### 설치 · 업데이트 채널 안내

- **Windows (Microsoft Store · 1순위)**: Microsoft Store에서 자동 업데이트되고, 앱 안 '지금 업데이트'로 바로 설치할 수도 있습니다(Store 심사 뒤 반영, 외부 업데이터 통신 0건 · 선택적 익명 통계만 프록시 전송).
- **Windows (직접 설치본 / 포터블)**: `Shookshok_2.0.8_x64-setup.exe` 또는 `Shookshok_2.0.8_x64-portable.zip` (인앱 자동 업데이트 및 `minisign` 서명·SHA-256 무결성 검증 지원).
- **macOS (Apple Silicon)**: `Shookshok_2.0.8_aarch64.dmg` 또는 `Shookshok_2.0.8_aarch64.app.zip` (앱 내 업데이트 뒤에도 화면 기록·손쉬운 사용 권한 유지).

---

## 3. English Release Notes

### What's Changed (v2.0.6 → 2.0.8)

- **Click to draw while zoomed (Windows)**: Fixed a 2.0.6 issue where clicking while zoomed on a 60 Hz display (most classroom TVs and everyday monitors) showed "Couldn't capture screen" and closed the zoom instead of starting to draw. Freezing the zoomed view took slightly longer than allowed. The app now waits longer, and if it is still late it hides the zoom window, captures the screen again and opens drawing at the same zoom position. F1 and F2 captures while zoomed were fixed the same way.
- **New default shortcuts**: New installs use Ctrl+1 Draw, Ctrl+2 Zoom, Ctrl+3 Timer, Ctrl+4 Board, Alt+1 Keep window on top (Windows), Alt+2 Clipboard vault, Alt+3 Pin and Alt+4 Hide pins (⌃1~4 and ⌥2~4 on Mac). Existing users keep their keys after updating; if you still use the old defaults, the app asks once whether to switch. Keys you changed yourself and keys taken by other apps stay as they are.

---

### Install & Update Channels

- **Windows (Microsoft Store)**: Updates automatically through the Microsoft Store, or install right away with Update now in the app.
- **Windows (installer / portable)**: `Shookshok_2.0.8_x64-setup.exe` or `Shookshok_2.0.8_x64-portable.zip`, with in-app updates verified by `minisign` signature and SHA-256.
- **macOS (Apple Silicon)**: `Shookshok_2.0.8_aarch64.dmg` or `Shookshok_2.0.8_aarch64.app.zip`. Screen Recording and Accessibility permissions are kept after in-app updates.
