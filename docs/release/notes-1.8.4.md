# 슉쇽(ShookShok) 1.8.4 릴리스 노트

- **작성 기준**: `v1.8.1` → `main` (`v1.8.4`, 2026-12-02). 1.8.3은 공개 직전에 취소했고 그 내용은 모두 이번 판에 들어 있다.
- **상태**: 판서·확대·클립보드 핀의 사용감 개선, 캡처 더 보기 6종·저장 해상도 추가, 크래시·버그 수정을 담은 패치 릴리스. Windows(`release-msix.yml` NSIS·Portable·`minisign` 피드 및 Store MSIX 격리 빌드)와 macOS(`Shookshok Self Sign` 고정 DR `.dmg`·`.app.zip`·`latest-mac.json`) 자산을 `release:verify --draft v1.8.4 --require-mac`로 검증한 뒤 공개한다.
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [notes-1.8.3.md](notes-1.8.3.md)(공개 취소) · [notes-1.8.1.md](notes-1.8.1.md)

---

## 1. 업데이트 알림 요약 (각 40자 안팎)

`scripts/sign-release-feeds.mjs`는 아래 표의 문구를 `latest-win-exe.json`의 `notes`로 넣는다(1~2번 강조, 3~5번 변경).

| 순서 | 상태 | 문구 | 글자 수(공백 포함) |
|---|---|---|---:|
| **노트 1** | 확정 | `판서 클릭 고착을 고치고 획이 많아도 그리기가 가벼워졌어요` | 33자 |
| **노트 2** | 확정 | `확대(⌥2·Alt+2) 커서 효과가 커서를 바로 따라오도록 다듬었어요` | 37자 |
| **노트 3** | 확정 | `클립보드 핀(⌥5·Alt+5) 끌기·크기 조절과 판서 휠 확대를 매끄럽게` | 39자 |
| **노트 4** | 확정 | `캡처 더 보기 6종과 저장 해상도 선택을 새로 추가했어요` | 30자 |
| **노트 5** | 확정 | `녹화 중 종료 마무리·복사 멈춤 등 크래시와 버그 30여 건 수정` | 35자 |

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (v1.8.1 → 1.8.4 · 판서·확대·핀 사용감과 안정화)

- **판서 클릭 고착 해결과 가벼워진 그리기 (`Alt+1` / `⌥1`)**: 포인터 캡처를 잃으면 선이 계속 그려지거나 우클릭(닫기·손 모드·확대 복귀)이 먹지 않던 문제를 판서·주석·텍스트·색 패널·타이머 9곳에서 고쳤습니다. 펜·터치에서도 다음 입력이 막히지 않고, 놓친 손떼기는 그린 획을 지우지 않고 마지막 점에서 확정합니다. 그리는 중인 획은 매 프레임 처음부터 다시 그리지 않고 이어 그리며, 지우개는 지운 영역만 다시 그리고, 선택 이동은 점을 복사하지 않아 획이 많아도 느려지지 않습니다. 텍스트 편집기의 색·크기·액션 바 위치와 `Tab` 고착도 바로잡았습니다.
- **확대 커서 효과가 바로 따라옴 (`Alt+2` / `⌥2`)**: 꺾쇠·링·잉크 점·배율 칩·펄스와 위치 지도가 커서를 뒤늦게 따라오던 문제를 고쳤습니다. 효과를 화면 갱신마다 직접 옮기고, 커서를 읽은 시각부터 화면에 보일 때까지의 지연을 보상합니다. macOS는 확대 박자를 화면 주사율(VSync)에 맞춰 주기적인 출렁임을 없앴습니다.
- **클립보드 핀과 판서 휠 확대 (`Alt+5` / `⌥5` · 판서 중 휠)**: macOS에서 클립보드 핀을 끌어도 움직이지 않던 문제를 고쳐, 이제 커서를 그대로 따라옵니다. 큰 그림 핀은 처음부터 화면 크기에 맞는 이미지로 열어 가볍고, 크기 조절 요청이 쌓이지 않습니다. 판서 중 휠 확대는 확대 모드와 같은 방식으로 부드럽게 따라가며, macOS 마우스 휠을 천천히 한 칸 굴려도 바로 반응합니다(캡처 범위·주석 크기 휠도 같음).
- **캡처 더 보기 6종과 저장 해상도**: 트레이의 [캡처 더 보기]에서 지연 캡처·모든 모니터·창 선택·고정 영역·자유형·스크롤 캡처와 마지막 캡처 반복을 쓸 수 있고, 저장 해상도를 고를 수 있습니다. 두 모니터에 걸친 영역, 우리 핀·타이머 창 아래의 스크롤 대상, 긴 이미지의 해상도·확장자 규칙도 다듬었습니다.
- **크래시·버그 30여 건**: 녹화 중 [끝내기]·운영체제 종료·재시작에서도 녹화 파일을 마무리하고, 큰 이미지 복사가 앱을 멈추지 않으며 복사가 실패해도 저장은 됩니다. 확대 중 훅·휠 처리 안정화(전이 안전망 5초, 훅이 풀리면 재설치), 스마트 캡처 경계 패닉, 캡처 취소 뒤 남던 분석 스레드, macOS 녹화 실패 상태의 종료 크래시, 핀 서식 실행 취소 기록 유실, 시작 마법사 반복 갱신, 마이크 권한 안내 미표시, 타이머 최소화 중 종료음 누락, 볼륨 0% 미리듣기 소리, 판서 중 섬 버튼, 상위 버전 설정 보호, 묶음 단축키 복원 등을 고쳤습니다. 일이 없을 때 1초에 4번 깨던 내부 틱은 필요할 때만 돕니다.

### 설치 · 업데이트 채널 안내

- **Windows (Microsoft Store · 1순위)**: Microsoft Store에서 자동 업데이트됩니다(외부 업데이터 통신 0건 · 선택적 익명 통계만 프록시 전송).
- **Windows (직접 설치본 / 포터블)**: `Shookshok_1.8.4_x64-setup.exe` 또는 `Shookshok_1.8.4_x64-portable.zip` (인앱 자동 업데이트 및 `minisign` 서명·SHA-256 무결성 검증 지원).
- **macOS (Apple Silicon)**: `Shookshok_1.8.4_aarch64.dmg` 또는 `Shookshok_1.8.4_aarch64.app.zip` (기존 `Shookshok Self Sign` 사용자는 앱 내 업데이트 시 동일 DR 검증으로 화면 기록·손쉬운 사용 권한이 그대로 유지됩니다).

---

## 3. English Release Notes

### What's Changed (v1.8.1 → 1.8.4)

- **Drawing no longer gets stuck and stays light**: Fixed strokes that kept drawing and right-clicks that stopped working after the pointer capture was lost, across nine drawing, annotation, text, color panel and timer controls, including pen and touch input. A missed release now commits the stroke at its last point. Strokes in progress are drawn incrementally, the eraser redraws only what it touched, and moving a selection no longer copies points, so drawing stays fast with many strokes. Text editor colors, sizes, action bar placement and a stuck `Tab` key are fixed too.
- **Zoom cursor effects keep up**: Brackets, ring, ink dot, scale chip, pulse and the minimap now follow the cursor without lagging. They move on every display refresh and compensate for the delay between reading the cursor and showing it, and on macOS the zoom tick is aligned to the display's refresh (VSync) to remove periodic wobble.
- **Clipboard pins and wheel zoom while drawing**: Clipboard pins (Alt+5 / ⌥5) now follow the cursor when dragged on macOS, large image pins open with a screen-sized image so they stay responsive, and resize requests no longer pile up. Wheel zoom while drawing eases smoothly like zoom mode, and a slow single notch of a macOS mouse wheel now responds right away (also for capture range and annotation size).
- **Six more capture modes and save resolution**: More capture options in the tray adds delayed, all monitors, window pick, fixed area, freehand and scrolling capture plus repeat last capture, and you can choose the saved resolution. Multi-monitor areas, scroll targets under our pins and timers, and long-image resolution and extension rules were refined.
- **30+ crash and bug fixes**: Quitting, shutting down or restarting during a recording now finalizes the file, large clipboard copies no longer freeze the app and saving still succeeds when copying fails, and zoom input handling is steadier (5-second transition safety net, hook reinstall). Also fixed smart capture boundary panics, lingering analysis threads, a macOS crash when quitting a failed recording, lost pin formatting undo history, a startup wizard update loop, a missing microphone notice, skipped timer end sounds while minimized, sound at 0% preview volume, island buttons while drawing, newer-version settings protection and shortcut group restore. The idle internal tick now runs only when needed.

### Install & Update Channels

- **Windows (Microsoft Store · recommended)**: Updates automatically through the Microsoft Store.
- **Windows (direct installer / portable)**: `Shookshok_1.8.4_x64-setup.exe` or `Shookshok_1.8.4_x64-portable.zip` (in-app updates with `minisign` signature and SHA-256 verification).
- **macOS (Apple Silicon)**: `Shookshok_1.8.4_aarch64.dmg` or `Shookshok_1.8.4_aarch64.app.zip` (existing `Shookshok Self Sign` users keep Screen Recording and Accessibility permissions through in-app updates thanks to the same designated requirement).
