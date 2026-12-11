# 슉쇽(ShookShok) 2.0.9 릴리스 노트

- **작성 기준**: `v2.0.8` → `main` (`v2.0.9`, 2026-12-11)
- **상태**: Windows 보완 판. Microsoft Store판을 먼저 제출했고(2026-12-11), 직접 설치본에도 같은 증상이 있음을 실기로 확인해 NSIS·포터블도 함께 낸다. macOS는 바뀐 점이 없어 2.0.8을 그대로 두고, 이 릴리스에는 직전 `latest-mac.json`(2.0.8)만 붙인다.
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [notes-2.0.8.md](notes-2.0.8.md)

---

## 1. 업데이트 알림 요약

`scripts/sign-release-feeds.mjs`는 아래 표를 `latest-win-exe.json`의 `notes`·`note_items`로 넣는다(업데이트 창에는 앞 3개).

| 순서 | 분류 | 제목 | 한 줄 설명 |
|---|---|---|---|
| **노트 1** | `fix` | `실행 안내` | `직접 켜면 켜져 있다고 잠깐 알려 줘요` |

| 순서 | 분류 | Title | Summary |
|---|---|---|---|
| **Note 1** | `fix` | `Launch notice` | `A manual launch now shows that it is running` |

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (v2.0.8 → 2.0.9)

- **실행하면 켜졌다고 알려 줌 (Windows)**: 시작 마법사를 이미 마친 뒤 시작 메뉴·바탕 화면 바로 가기·Store의 '열기'로 슉쇽을 켜면 창이 뜨지 않고, Windows 11은 새 트레이 아이콘을 작업 표시줄 ^ 안에 숨겨서 앱이 켜지지 않은 것처럼 보였습니다. 이제 직접 켰을 때는 "슉쇽이 켜져 있어요 · 작업 표시줄 ^ 안의 아이콘에서 열 수 있어요" 안내를 6초 동안 띄웁니다. 로그인할 때 자동으로 켜질 때는 지금처럼 조용히 시작하고, 이미 켜져 있을 때 다시 실행하면 설정 창이 열립니다.

---

### 설치 · 업데이트 채널 안내

- **Windows (Microsoft Store · 1순위)**: Microsoft Store에서 자동 업데이트되고, 앱 안 '지금 업데이트'로 바로 설치할 수도 있습니다(Store 심사 뒤 반영).
- **Windows (직접 설치본 / 포터블)**: `Shookshok_2.0.9_x64-setup.exe` 또는 `Shookshok_2.0.9_x64-portable.zip` (인앱 자동 업데이트 및 `minisign` 서명·SHA-256 무결성 검증 지원).
- **macOS (Apple Silicon)**: 이번 판은 맥에서 바뀐 점이 없습니다. [v2.0.8 릴리스](https://github.com/djqanrudgns12/screen-ink/releases/tag/v2.0.8)의 `Shookshok_2.0.8_aarch64.dmg`를 그대로 쓰며, 맥 앱에는 업데이트 알림이 뜨지 않습니다.

---

## 3. English Release Notes

### What's Changed (v2.0.8 → 2.0.9)

- **Launching now confirms that ShookShok is running (Windows)**: After setup was finished, opening ShookShok from the Start menu, a desktop shortcut or the Store showed no window, and Windows 11 hides new tray icons under ^ on the taskbar, so the app looked like it did not start. A manual launch now shows "ShookShok is running · Open it from the icon under ^ on the taskbar" for 6 seconds. Launches at sign-in stay silent, and launching again while it runs opens Settings.

---

### Install & Update Channels

- **Windows (Microsoft Store)**: Updates automatically through the Microsoft Store, or install right away with Update now in the app.
- **Windows (installer / portable)**: `Shookshok_2.0.9_x64-setup.exe` or `Shookshok_2.0.9_x64-portable.zip`, with in-app updates verified by `minisign` signature and SHA-256.
- **macOS (Apple Silicon)**: Nothing changed on Mac in this release. Keep using `Shookshok_2.0.8_aarch64.dmg` from the [v2.0.8 release](https://github.com/djqanrudgns12/screen-ink/releases/tag/v2.0.8); the Mac app shows no update prompt.
