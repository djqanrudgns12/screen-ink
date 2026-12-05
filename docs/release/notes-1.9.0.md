# 슉쇽(ShookShok) 1.9.0 릴리스 노트

- **작성 기준**: `v1.8.9`(GitHub Releases) · `1.8.10`(Microsoft Store) → `main` (`v1.9.0`, 2026-12-06). `1.8.10`은 Microsoft Store판 전용 바탕화면 바로가기 보완 판이라 직접 설치본·포터블·macOS는 `v1.8.9`에서 `1.9.0`으로 올라간다.
- **상태**: 화면 녹화·스크롤 캡처 비동기 처리와 저장 안정화, 파일 순번 정확도 개선, Windows 설치·제거 화면 한국어 지원, <!-- zoom -->화면 확대 종료·입력 안정화, <!-- /zoom -->영역 확정 5초 안전 탈출을 담은 마이너 릴리스. Windows(NSIS·Portable·서명 피드·Store MSIX)와 macOS 자산을 함께 낸다.
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [notes-1.8.10.md](notes-1.8.10.md) · [notes-1.8.9.md](notes-1.8.9.md)

---

## 1. 업데이트 알림 요약 (각 40자 안팎)

`scripts/sign-release-feeds.mjs`는 아래 표의 문구를 `latest-win-exe.json`의 `notes`로 넣는다(1~2번 강조, 3~5번 변경).

| 순서 | 상태 | 문구 | 글자 수(공백 포함) |
|---|---|---|---:|
| **노트 1** | 확정 | `화면 녹화 시작·종료·복구가 앱 멈칫 없이 가벼워졌어요` | 30자 |
| **노트 2** | 확정 | `스크롤 캡처 중 취소가 바로 반응하고 더 안정적이에요` | 29자 |
| **노트 3** | 확정 | `다른 드라이브 녹화 저장을 보호하고 임시 파일을 정리해요` | 31자 |
| **노트 4** | 확정 | `자동·판서 저장이 가벼워지고 파일 순번이 정확해졌어요` | 29자 |
| **노트 5** | 확정 | `영역 렌더 5초 탈출과 Windows 설치 한국어를 더했어요` | 33자 |

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (v1.8.9 → 1.9.0)

- **화면 녹화가 더 가볍고 안정적으로**: 녹화 시작·종료·복구를 별도 작업에서 처리해, 녹화를 켜고 끄거나 영상을 마무리하는 동안 앱이 멈칫하지 않습니다. 녹화 중 파일 크기 확인도 가벼워졌고, 화면 잠금·절전·창 닫힘 같은 외부 상황으로 녹화가 멈추면 끝난 직후 차례대로 바로 안내합니다. 시작 단계의 인코더 오류와 사용자가 직접 버린 경우를 구분해 알맞은 안내를 보여 줍니다.
- **스크롤 캡처 즉시 취소·안정성 향상**: 스크롤 캡처의 촬영과 이어 붙이기를 별도 작업으로 옮겨, 긴 화면을 찍는 도중에도 취소가 바로 반응하며 결과 화질은 그대로입니다. 도중 예기치 않은 오류가 나도 세션이 굳지 않고 정리되며 안내를 띄웁니다. Windows에서는 비활성 창 전환이 막혀도 멈추지 않고 스크롤을 이어 가고, macOS에서는 스크롤 캡처 중 메모리 누적과 화면 배치 정보 흔들림을 막았습니다.
- **다른 드라이브 녹화 저장 보호·임시 파일 정리**: 녹화 파일을 다른 드라이브로 저장할 때 임시 파일에 완전히 기록하고 크기를 확인한 뒤 최종 파일로 바꿔, 복사 중 실패해도 원본이 손실되지 않습니다. 임시 파일 삭제에 실패해도 저장된 최종 영상은 그대로 남습니다. 이전 실행에서 남은 녹화 임시 파일도 자동으로 정리합니다.
- **저장 반응성과 파일 순번 정확도**: 캡처 자동 저장·판서 저장·다른 이름으로 저장 시 폴더 확인과 중복 파일 이름 찾기를 저장 작업으로 옮겨, 파일이 많은 폴더에서도 저장 순간 화면이 멈칫하지 않습니다. 실제 저장 형식의 확장자에 맞춰 중복을 확인하며, 다른 위치에 저장할 때는 오늘의 자동 저장 순번을 건너뛰지 않고, 판서 저장이 실패하면 순번을 올리지 않습니다.
- **영역 캡처 확정 5초 안전 탈출**: 영역을 확정한 뒤 이미지 생성이 5초 안에 끝나지 않으면 해당 캡처를 실패로 정리하고 안내를 띄웁니다. 생성 멈춤 때문에 Esc로도 빠져나오지 못하는 상황을 막습니다.
- **Windows 설치·제거 화면 한국어 지원 (직접 설치본)**: 직접 설치본(`.exe`)의 설치·제거 화면이 영어로만 나오던 문제를 고쳐, Windows 언어 설정에 맞춰 한국어 또는 영어로 표시됩니다(그 밖의 언어는 영어).
- **지연 촬영 카운트다운 보호**: 지연 촬영 대기 중에도 진행 중인 작업으로 인식해, 자동 업데이트 재시작이 촬영을 방해하지 않습니다.
- **종료 마무리·설정 조회 반응성**: 앱을 끝낼 때(시스템 종료나 업데이트 재시작 포함) 녹화 마무리, 설정 저장, 로그인 시 자동 실행 변경이 안정적으로 반영되도록 종료 대기 시간을 다듬었습니다. 로그인 시 자동 실행 적용, 설정 창의 글꼴 목록 조회, macOS 마이크 권한 확인·요청도 별도 작업으로 처리해 앱이 잠깐 멈추지 않습니다.
<!-- zoom -->
- **화면 확대 종료 후 깔끔한 전환**: 확대를 끄고 곧바로 캡처·판서·녹화로 넘어갈 때 확대 창이 화면에서 실제로 사라졌는지 확인한 뒤 진행해, 닫히는 중인 확대 화면이 캡처에 섞이지 않습니다. 아직 닫히는 중이면 잠시 뒤 다시 시도하라는 안내를 띄우고, 숨김이 지연되거나 실패한 뒤에도 녹화 중지와 다음 캡처를 정상적으로 이어 갑니다.
- **Windows 화면 확대 박자·입력 안정화 (Windows)**: 화면 갱신 박자와 주사율 처리를 정리하고, 주사율 캐시와 캡처 제외 창 목록 관리로 확대 진입·갱신 부담을 줄였습니다. 종료 시 입력 처리를 순서대로 정리하고 마우스 버튼 눌림 상태를 유지해 클릭이 꼬이거나 늦은 명령이 뒤늦게 적용되는 문제를 막았으며, 확대 안내 문구도 실제 가능한 조작에 맞게 다듬었습니다.
<!-- /zoom -->

### 설치 · 업데이트 채널 안내

- **Windows (Microsoft Store · 1순위)**: Microsoft Store에서 자동 업데이트됩니다(Store 심사 뒤 반영, 외부 업데이터 통신 0건 · 선택적 익명 통계만 프록시 전송).
- **Windows (직접 설치본 / 포터블)**: `Shookshok_1.9.0_x64-setup.exe` 또는 `Shookshok_1.9.0_x64-portable.zip` (인앱 자동 업데이트 및 `minisign` 서명·SHA-256 무결성 검증 지원).
- **macOS (Apple Silicon)**: `Shookshok_1.9.0_aarch64.dmg` 또는 `Shookshok_1.9.0_aarch64.app.zip` (앱 내 업데이트 뒤에도 화면 기록·손쉬운 사용 권한 유지).

---

## 3. English Release Notes

### What's Changed (v1.8.9 → 1.9.0)

- **Lighter, more reliable screen recording**: Recording start, stop and recovery now run in background workers so the app stays responsive while toggling or finalizing a video. Size tracking is lighter, stops from screen lock, sleep or closing the target window report immediately in order, and startup encoder errors are clearly separated from user-discarded recordings.
- **Instant cancel and stability for scrolling capture**: Scrolling capture stepping and stitching moved to a background worker so canceling responds immediately with identical output quality. Unexpected errors clean up the session and show a notice. On Windows, scrolling continues without stalling when activating a background window is blocked; on macOS, memory buildup and display-layout cache pollution during scrolling are prevented.
- **Safer cross-drive recording saves and temp cleanup**: Saving a recording to another drive writes, syncs and checks the size of a temporary file before atomically renaming it, keeping the source intact if copying fails. A failed temporary-file deletion never removes the saved video, and leftover temporary recording files from earlier runs are cleaned up automatically.
- **Snappier saves and accurate file numbering**: Folder checks and duplicate-name lookups for auto-save, drawing save and Save As now run in the save worker using the actual encoded format extension, avoiding brief stalls in crowded folders. Save As no longer skips today's auto-save counter, and failed drawing saves no longer advance it.
- **5-second safety timeout on region confirm**: If rendering a confirmed region takes longer than 5 seconds, the capture exits with a failure notice instead of staying stuck while Esc is held off.
- **Korean installer and uninstaller UI (Windows direct installer)**: The `.exe` installer and uninstaller now match the Windows display language in Korean or English (defaulting to English for other languages).
- **Delayed capture countdown protection**: Delayed capture countdowns now count as active sessions so automatic update restarts do not interrupt them.
- **Cleaner shutdown and responsive settings lookups**: Shutdown timing was tuned so recording finalization, settings saves and login-autostart changes finish cleanly, including on OS shutdown or update restarts. Login-autostart sync, system font lookup and macOS microphone permission checks also run without blocking the app.
<!-- zoom -->
- **Clean transitions after leaving Zoom**: Switching from Zoom straight into capture, drawing or recording now verifies that the zoom window has actually hidden so a closing frame is never captured. If it is still closing, a notice asks you to try again shortly, and stopping a recording or starting the next capture still recovers cleanly after a slow or failed hide.
- **Refined Zoom pacing and input cleanup (Windows)**: Refined frame pacing, refresh-rate caching and capture-excluded window tracking to reduce overhead when entering and updating Zoom. Closing Zoom now tears down input hooks in order and preserves mouse-button pairs so clicks do not get stuck or fire late commands, and the Zoom hint text reflects available controls accurately.
<!-- /zoom -->

---

### Install & Update Channels

- **Windows (Microsoft Store · recommended)**: Updates automatically through the Microsoft Store after certification.
- **Windows (direct installer / portable)**: `Shookshok_1.9.0_x64-setup.exe` or `Shookshok_1.9.0_x64-portable.zip` (in-app updates with `minisign` signature and SHA-256 verification).
- **macOS (Apple Silicon)**: `Shookshok_1.9.0_aarch64.dmg` or `Shookshok_1.9.0_aarch64.app.zip` (Screen Recording and Accessibility permissions persist through in-app updates).
