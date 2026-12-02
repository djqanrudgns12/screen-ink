# 슉쇽(ShookShok) 1.8.3 릴리스 노트

- **작성 기준**: `v1.8.1` → `main` (`v1.8.3`, 2026-12-02)
- **상태**: 캡처 더 보기 6종·저장 해상도 추가와 판서·확대·녹화·클립보드 안정화를 담은 패치 릴리스. Windows(`release-msix.yml` NSIS·Portable·`minisign` 피드 및 Store MSIX 격리 빌드)와 macOS(`Shookshok Self Sign` 고정 DR `.dmg`·`.app.zip`·`latest-mac.json`) 자산을 `release:verify --draft v1.8.3 --require-mac`로 검증한 뒤 공개한다.
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [notes-1.8.1.md](notes-1.8.1.md) · [notes-1.8.0.md](notes-1.8.0.md)

---

## 1. 업데이트 알림 요약 (각 40자 안팎)

`scripts/sign-release-feeds.mjs`는 아래 표의 문구를 `latest-win-exe.json`의 `notes`로 넣는다(1~2번 강조, 3~5번 변경).

| 순서 | 상태 | 문구 | 글자 수(공백 포함) |
|---|---|---|---:|
| **노트 1** | 확정 | `판서 클릭 고착·우클릭 먹통을 고치고 장시간 판서를 안정화했어요` | 35자 |
| **노트 2** | 확정 | `캡처 더 보기 6종과 저장 해상도 선택을 새로 추가했어요` | 30자 |
| **노트 3** | 확정 | `확대 중 마우스 훅·휠 처리를 안정화하고 확대 틱 부담을 줄였어요` | 36자 |
| **노트 4** | 확정 | `녹화 중 앱을 끝내도 파일을 마무리하고 클립보드 복사를 분리했어요` | 36자 |
| **노트 5** | 확정 | `섬·타이머·핀·시작 마법사 등 크래시와 버그 20여 건을 고쳤어요` | 35자 |

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (v1.8.1 → 1.8.3 · 새 캡처 모드와 판서·확대·녹화 안정화)

- **판서 클릭 고착·우클릭 먹통 해결 (`Alt+1` / `⌥1`)**: 포인터 캡처를 잃으면 선이 계속 그려지거나 우클릭(닫기·손 모드·확대 복귀)이 먹지 않던 문제를 판서 캔버스·주석·텍스트·색 패널·타이머 핸들 9곳에서 고쳤습니다. 놓친 손떼기는 그린 획을 지우지 않고 마지막 점에서 확정하며, 펜 지우개 버튼을 임시 지우개로 씁니다. 텍스트 편집기의 색·크기·액션 바 위치, 편집 중 `Tab` 고착, 칠판 배경의 CPU 래스터 강제도 바로잡았습니다.
- **캡처 더 보기 6종과 저장 해상도**: 트레이의 [캡처 더 보기]에서 지연 캡처·모든 모니터·창 선택·고정 영역·자유형·스크롤 캡처와 마지막 캡처 반복을 쓸 수 있고, 저장 해상도(원본·1x 등)를 고를 수 있습니다. 두 모니터에 걸친 자유형·고정 영역 경계, 우리 핀·타이머 창 아래의 스크롤 대상, 긴 이미지의 해상도·확장자 규칙도 다듬었습니다.
- **확대 중 입력 안정화 (`Alt+2` / `⌥2`)**: 확대 연동 판서에서 첫 획의 손떼기가 사라지거나 느린 PC에서 클릭이 잠기던 경로를 고치고(전이 안전망 5초 + 앱 통지), 휠을 한 번에 묶어 처리하며, 훅이 운영체제에 의해 조용히 풀리면 다시 설치합니다. 확대 중 매 틱의 설정 조회·메모리 할당을 없앴습니다.
- **녹화·클립보드·종료 정리**: 녹화 중 [끝내기]·운영체제 종료·재시작에서도 녹화 파일을 마무리한 뒤 끝냅니다. 캡처·핀·창 캡처의 클립보드 복사를 별도 작업자로 옮겨 큰 이미지 복사 중에도 앱이 멈추지 않고, 복사가 실패해도 저장은 그대로 됩니다. 일이 없을 때 1초에 4번 깨던 내부 틱을 필요할 때만 돌게 바꿨습니다.
- **크래시·버그 20여 건**: 스마트 캡처 경계 계산 패닉, 캡처 취소 뒤에도 남던 이미지 분석 스레드, macOS 녹화 실패 상태에서의 종료 크래시, 핀 서식 실행 취소 기록 유실, 시작 마법사 반복 갱신, 마이크 권한 안내 미표시, 타이머 최소화 중 종료음 누락, 볼륨 0% 미리듣기 소리, 섬 버튼이 판서 중 눌리지 않던 문제, 상위 버전 설정을 덮어쓰던 기록 지우기, 묶음 단축키 복원 실패 등을 고쳤습니다.

### 설치 · 업데이트 채널 안내

- **Windows (Microsoft Store · 1순위)**: Microsoft Store에서 자동 업데이트됩니다(외부 업데이터 통신 0건 · 선택적 익명 통계만 프록시 전송).
- **Windows (직접 설치본 / 포터블)**: `Shookshok_1.8.3_x64-setup.exe` 또는 `Shookshok_1.8.3_x64-portable.zip` (인앱 자동 업데이트 및 `minisign` 서명·SHA-256 무결성 검증 지원).
- **macOS (Apple Silicon)**: `Shookshok_1.8.3_aarch64.dmg` 또는 `Shookshok_1.8.3_aarch64.app.zip` (기존 `Shookshok Self Sign` 사용자는 앱 내 업데이트 시 동일 DR 검증으로 화면 기록·손쉬운 사용 권한이 그대로 유지됩니다).

---

## 3. English Release Notes

### What's Changed (v1.8.1 → 1.8.3)

- **Drawing no longer gets stuck**: Fixed strokes that kept drawing and right-clicks that stopped working after the pointer capture was lost, across nine drawing, annotation, text, color panel and timer controls. A missed pointer release now commits the stroke at its last point, and the pen eraser button works as a temporary eraser. Text editor colors, sizes and action bar placement, a stuck `Tab` key, and forced CPU rendering of board backgrounds are fixed too.
- **Six more capture modes and save resolution**: The tray's More capture options adds delayed, all monitors, window pick, fixed area, freehand and scrolling capture plus repeat last capture, and you can choose the saved resolution. Multi-monitor freehand and fixed areas, scroll targets under our pins and timers, and long-image resolution and extension rules were refined.
- **Steadier input while zoomed**: Fixed lost first-stroke releases and locked clicks on slow PCs when drawing from zoom (5-second transition safety net with app notification), coalesced wheel events, and reinstalls the mouse hook if the system silently removes it. Per-tick settings lookups and allocations during zoom are gone.
- **Recording, clipboard and quit**: Quitting, shutting down or restarting during a recording now finalizes the file first. Clipboard copies of captures, pins and window captures run on a separate worker so large copies no longer freeze the app, and saving still succeeds when copying fails. The internal tick that woke four times a second while idle now runs only when needed.
- **20+ crash and bug fixes**: Smart capture boundary panics, analysis threads lingering after a canceled capture, a macOS crash when quitting a failed recording, lost pin formatting undo history, a startup wizard update loop, a missing microphone permission notice, timer end sounds skipped while minimized, sound at 0% preview volume, island buttons not clickable while drawing, history clearing overwriting newer-version settings, and failed shortcut group restore.

### Install & Update Channels

- **Windows (Microsoft Store · recommended)**: Updates automatically through the Microsoft Store.
- **Windows (direct installer / portable)**: `Shookshok_1.8.3_x64-setup.exe` or `Shookshok_1.8.3_x64-portable.zip` (in-app updates with `minisign` signature and SHA-256 verification).
- **macOS (Apple Silicon)**: `Shookshok_1.8.3_aarch64.dmg` or `Shookshok_1.8.3_aarch64.app.zip` (existing `Shookshok Self Sign` users keep Screen Recording and Accessibility permissions through in-app updates thanks to the same designated requirement).
