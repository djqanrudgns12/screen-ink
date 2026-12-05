# 슉쇽(ShookShok) 1.9.0 릴리스 노트

- **작성 기준**: `v1.8.9`(GitHub Releases) · `1.8.10`(Microsoft Store) → `main` (`v1.9.0`, 2026-12-06). `1.8.10`은 Microsoft Store판 전용 바탕화면 바로가기 보완 판이라 직접 설치본·포터블·macOS는 `v1.8.9`에서 `1.9.0`으로 올라간다.
- **상태**: 화면 확대 종료·전환 안정화, Windows 화면 확대 박자·입력 정리, 영역 확정 5초 안전 탈출, Windows 직접 설치·제거 화면 한국어 지원을 담은 마이너 릴리스. Windows(NSIS·Portable·서명 피드·Store MSIX)와 macOS 자산을 함께 낸다.
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [notes-1.8.10.md](notes-1.8.10.md) · [notes-1.8.9.md](notes-1.8.9.md)

---

## 1. 업데이트 알림 요약 (각 40자 안팎)

`scripts/sign-release-feeds.mjs`는 아래 표의 문구를 `latest-win-exe.json`의 `notes`로 넣는다(1~2번 강조, 3~5번 변경).

| 순서 | 상태 | 문구 | 글자 수(공백 포함) |
|---|---|---|---:|
| **노트 1** | 확정 | `확대를 끄고 바로 캡처·판서해도 닫히는 화면이 안 섞여요` | 31자 |
| **노트 2** | 확정 | `Windows 화면 확대의 갱신 박자와 클릭 안정성이 좋아졌어요` | 35자 |
| **노트 3** | 확정 | `확대 창 닫힘이 늦어져도 안내 후 녹화·캡처를 이어가요` | 30자 |
| **노트 4** | 확정 | `영역 확정 뒤 이미지 생성이 5초를 넘으면 안전하게 빠져나와요` | 34자 |
| **노트 5** | 확정 | `Windows 직접 설치·제거 화면이 한국어를 지원해요` | 30자 |

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (v1.8.9 → 1.9.0)

- **화면 확대 종료 후 깔끔한 전환**: 확대를 끄고 곧바로 캡처·판서·녹화로 넘어갈 때 확대 창이 화면에서 실제로 사라졌는지 확인한 뒤 진행해, 닫히는 중인 확대 화면이 캡처에 섞이지 않습니다. 아직 닫히는 중이면 잠시 뒤 다시 시도하라는 안내를 띄우고, 숨김이 지연되거나 실패한 뒤에도 녹화 중지와 다음 캡처를 정상적으로 이어 갑니다.
- **Windows 화면 확대 박자·입력 안정화 (Windows)**: 화면 갱신 박자와 주사율 처리를 정리하고, 주사율 캐시와 캡처 제외 창 목록 관리로 확대 진입·갱신 부담을 줄였습니다. 종료와 전환 시 입력 처리를 순서대로 정리하고 마우스 버튼 눌림 상태를 유지해 클릭이 꼬이거나 늦은 명령이 뒤늦게 적용되는 문제를 막았으며, 확대 안내 문구도 실제 가능한 조작에 맞게 다듬었습니다.
- **영역 캡처 확정 5초 안전 탈출**: 영역을 확정한 뒤 이미지 생성이 5초 안에 끝나지 않으면 해당 캡처를 실패로 정리하고 안내를 띄웁니다. 생성 멈춤 때문에 Esc로도 빠져나오지 못하는 상황을 막습니다.
- **Windows 설치·제거 화면 한국어 지원 (직접 설치본)**: 직접 설치본(`.exe`)의 설치·제거 화면이 영어로만 나오던 문제를 고쳐, Windows 언어 설정에 맞춰 한국어 또는 영어로 표시됩니다(그 밖의 언어는 영어).

### 설치 · 업데이트 채널 안내

- **Windows (Microsoft Store · 1순위)**: Microsoft Store에서 자동 업데이트됩니다(Store 심사 뒤 반영, 외부 업데이터 통신 0건 · 선택적 익명 통계만 프록시 전송).
- **Windows (직접 설치본 / 포터블)**: `Shookshok_1.9.0_x64-setup.exe` 또는 `Shookshok_1.9.0_x64-portable.zip` (인앱 자동 업데이트 및 `minisign` 서명·SHA-256 무결성 검증 지원).
- **macOS (Apple Silicon)**: `Shookshok_1.9.0_aarch64.dmg` 또는 `Shookshok_1.9.0_aarch64.app.zip` (앱 내 업데이트 뒤에도 화면 기록·손쉬운 사용 권한 유지).

---

## 3. English Release Notes

### What's Changed (v1.8.9 → 1.9.0)

- **Clean transitions after leaving Zoom**: Switching from Zoom straight into capture, drawing or recording now verifies that the zoom window has actually hidden so a closing frame is never captured. If it is still closing, a notice asks you to try again shortly, and stopping a recording or starting the next capture still recovers cleanly after a slow or failed hide.
- **Refined Zoom pacing and input cleanup (Windows)**: Refined frame pacing, refresh-rate caching and capture-excluded window tracking to reduce overhead when entering and updating Zoom. Closing and switching out of Zoom now tears down input hooks in order, recovers hooks during transitions and preserves mouse-button pairs so clicks do not get stuck or fire late commands, and the Zoom hint text reflects available controls accurately.
- **5-second safety timeout on region confirm**: If rendering a confirmed region takes longer than 5 seconds, the capture exits with a failure notice instead of staying stuck while Esc is held off.
- **Korean installer and uninstaller UI (Windows direct installer)**: The `.exe` installer and uninstaller now match the Windows display language in Korean or English (defaulting to English for other languages).

---

### Install & Update Channels

- **Windows (Microsoft Store · recommended)**: Updates automatically through the Microsoft Store after certification.
- **Windows (direct installer / portable)**: `Shookshok_1.9.0_x64-setup.exe` or `Shookshok_1.9.0_x64-portable.zip` (in-app updates with `minisign` signature and SHA-256 verification).
- **macOS (Apple Silicon)**: `Shookshok_1.9.0_aarch64.dmg` or `Shookshok_1.9.0_aarch64.app.zip` (Screen Recording and Accessibility permissions persist through in-app updates).
