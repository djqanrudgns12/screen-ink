# 슉쇽(ShookShok) 1.9.1 릴리스 노트

- **작성 기준**: `v1.9.0` → `main` (`v1.9.1`, 2026-12-06).
- **상태**: 사용자 PC에서 확인된 화면 결함과 Windows N판 실행 문제를 고친 수정 릴리스. Windows(NSIS·Portable·서명 피드·Store MSIX)와 macOS 자산을 함께 낸다.
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [notes-1.9.0.md](notes-1.9.0.md)

---

## 1. 업데이트 알림 요약 (각 40자 안팎)

`scripts/sign-release-feeds.mjs`는 아래 표의 문구를 `latest-win-exe.json`의 `notes`로 넣는다(1~2번 강조, 3~5번 변경).

| 순서 | 상태 | 문구 | 글자 수(공백 포함) |
|---|---|---|---:|
| **노트 1** | 확정 | `화면 배율이 바뀐 뒤 트레이 메뉴가 좁아지던 문제를 고쳤어요` | 33자 |
| **노트 2** | 확정 | `미디어 기능이 없는 Windows N판에서도 앱이 켜져요` | 30자 |
| **노트 3** | 확정 | `배율이 다른 화면에서 확대 커서 표시가 제자리에 붙어요` | 30자 |
| **노트 4** | 확정 | `첫 녹화 때 마이크 확인이 늦어도 화면이 멈추지 않아요` | 30자 |
| **노트 5** | 확정 | `녹화를 못 쓰는 PC에서는 미디어 기능 팩 설치 방법을 안내해요` | 34자 |

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (v1.9.0 → 1.9.1)

- **트레이 메뉴가 좁아져 잘리던 문제 수정**: 앱이 켜진 채로 화면 배율이 바뀌면(모니터 절전·깨어남, 원격 접속, 모니터 연결·배율 변경) 트레이 아이콘 메뉴가 매번 조금씩 좁아져, 메뉴 글자와 단축키가 잘리던 문제를 고쳤습니다. 이제 메뉴는 화면 배율에 맞춰 항상 원래 폭으로 열립니다(Windows·macOS).
- **Windows N판 실행 지원 (Windows)**: 미디어 기능이 빠진 Windows N판에서는 녹화를 쓰지 않아도 앱이 켜지지 않던 문제를 고쳤습니다. 녹화에 필요한 부품은 녹화할 때만 불러오고, 없으면 '미디어 기능 팩' 설치 방법을 안내합니다.
- **확대 커서 표시 위치 수정**: 화면 확대 중 커서 표시(조준점 등)가 일부 PC에서 실제 마우스 위치와 떨어져 보이던 문제를 고쳤습니다. 모니터 배율과 화면 배율이 다르거나, 배율이 다른 모니터를 오갈 때도 커서 위치에 붙어 있습니다.
- **첫 녹화의 멈춤 방지 (Windows)**: 마이크 녹음을 켜 둔 상태에서 마이크 권한 확인이 늦어지면 첫 녹화 시작 때 화면이 잠시 멈출 수 있던 문제를 고쳤습니다. 최대 3초만 기다리고, 그래도 확인되지 않으면 영상만 녹화한다고 알립니다.

### 설치 · 업데이트 채널 안내

- **Windows (Microsoft Store · 1순위)**: Microsoft Store에서 자동 업데이트됩니다(Store 심사 뒤 반영, 외부 업데이터 통신 0건 · 선택적 익명 통계만 프록시 전송).
- **Windows (직접 설치본 / 포터블)**: `Shookshok_1.9.1_x64-setup.exe` 또는 `Shookshok_1.9.1_x64-portable.zip` (인앱 자동 업데이트 및 `minisign` 서명·SHA-256 무결성 검증 지원).
- **macOS (Apple Silicon)**: `Shookshok_1.9.1_aarch64.dmg` 또는 `Shookshok_1.9.1_aarch64.app.zip` (앱 내 업데이트 뒤에도 화면 기록·손쉬운 사용 권한 유지).

---

## 3. English Release Notes

### What's Changed (v1.9.0 → 1.9.1)

- **Tray menu no longer shrinks after a display scale change**: When the display scale changed while the app was running (monitor sleep and wake, remote sessions, connecting a monitor or changing scaling), the tray menu got narrower each time and its labels and shortcuts were cut off. The menu now always opens at its full width for the current scale (Windows and macOS).
- **Runs on Windows N editions (Windows)**: On Windows N editions without media features the app failed to start even if you never recorded. Media components now load only when recording, and the app explains how to install the Media Feature Pack if they are missing.
- **Zoom cursor stays on the pointer**: During Zoom the cursor highlight could appear away from the real pointer on some PCs. It now stays on the pointer even when the monitor scale and the window scale differ or when moving between monitors with different scaling.
- **No freeze on the first recording (Windows)**: With microphone recording on, a slow microphone permission check could briefly freeze the screen when the first recording started. It now waits at most 3 seconds and otherwise records video only with a notice.

---

### Install & Update Channels

- **Windows (Microsoft Store · recommended)**: Updates automatically through the Microsoft Store after certification.
- **Windows (direct installer / portable)**: `Shookshok_1.9.1_x64-setup.exe` or `Shookshok_1.9.1_x64-portable.zip` (in-app updates with `minisign` signature and SHA-256 verification).
- **macOS (Apple Silicon)**: `Shookshok_1.9.1_aarch64.dmg` or `Shookshok_1.9.1_aarch64.app.zip` (Screen Recording and Accessibility permissions persist through in-app updates).
