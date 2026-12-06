# 슉쇽(ShookShok) 1.9.9 릴리스 노트

- **작성 기준**: `v1.9.1` → `main` (`v1.9.9`, 2026-12-07).
- **상태**: 판서·칠판·확대판서 화면 저장, 확대·판서 중 캡처, 캡처 '다른 이름으로 저장', 기능 화면의 단축키 바로 바꾸기를 더하고 작은 화면·혼합 배율·녹화 결함을 고친 기능 릴리스. Windows(NSIS·Portable·서명 피드·Store MSIX)와 macOS 자산을 함께 낸다.
- **관련 문서**: [RELEASE-RULES.md](RELEASE-RULES.md) · [notes-1.9.1.md](notes-1.9.1.md)

---

## 1. 업데이트 알림 요약 (각 40자 안팎)

`scripts/sign-release-feeds.mjs`는 아래 표의 문구를 `latest-win-exe.json`의 `notes`로 넣는다(1~2번 강조, 3~5번 변경).

| 순서 | 상태 | 문구 | 글자 수(공백 포함) |
|---|---|---|---:|
| **노트 1** | 확정 | `판서·칠판·확대판서 화면을 툴바에서 바로 저장해요` | 28자 |
| **노트 2** | 확정 | `확대·판서 중에도 F1·F2로 지금 보이는 화면을 캡처해요` | 31자 |
| **노트 3** | 확정 | `캡처 저장 단추에서 다른 이름으로 저장을 고를 수 있어요` | 31자 |
| **노트 4** | 확정 | `캡처 다른 이름 저장은 Ctrl+Shift+S, 빠른 저장은 Ctrl+Alt+S` | 40자 |
| **노트 5** | 확정 | `설정의 기능 화면 제목 옆에서 단축키를 바로 바꿔요` | 28자 |

---

## 2. 릴리스 노트 (한국어 · GitHub Releases용)

### 바뀐 점 (v1.9.1 → 1.9.9)

- **판서·칠판·확대판서 화면 저장**: 판서(`Alt+1`)·확대판서(`Alt+2`)·칠판(`Alt+3`) 하단 툴바에 저장 단추가 생겼습니다. '지정 폴더에 저장'과 '다른 이름으로 저장…'을 고를 수 있고, 확대·이동한 지금 시야 그대로 배경과 판서를 한 장으로 저장합니다(툴바·미니맵은 빠짐). `Ctrl+S`·`Ctrl+C`(맥 `⌘S`·`⌘C`)도 같은 그림을 저장·복사합니다.
- **확대·판서 중 캡처**: 화면 확대 중이나 판서·칠판·확대판서 중에 `F1`·`F2`를 누르면 지금 보이는 화면(확대 화면과 판서 포함)을 캡처하고, 캡처를 마치거나 취소하면 원래 확대·판서 상태로 돌아갑니다.
- **캡처 '다른 이름으로 저장'**: 캡처 툴바의 저장 단추가 '지정 폴더에 저장'과 '다른 이름으로 저장…' 메뉴로 열립니다. 다른 이름으로 저장은 직전에 고른 폴더를 기억합니다.
- **캡처 저장 단축키 정리**: 캡처 중 `Ctrl+Shift+S`(맥 `⇧⌘S`)는 '다른 이름으로 저장', 빠른 저장 폴더에 바로 저장은 `Ctrl+Alt+S`(맥 `⌥⌘S`)로 바뀌었습니다. 기본값을 쓰던 분만 자동으로 옮기고, 직접 바꾼 키는 그대로 둡니다.
- **단축키 바로 바꾸기**: 설정의 캡처·녹화·그리기·확대·붙이기·타이머 화면 제목 옆에 단축키가 보이고, 눌러서 바로 바꿀 수 있습니다. 겹치면 이유와 추천 키를 알려 줍니다.
- **작은 화면·혼합 배율 수정**: 작은 화면에서 첫 실행 마법사·업데이트 창의 아래 단추가 잘리던 문제, 배율이 다른 모니터로 옮긴 핀 도구 모음 크기가 달라지던 문제를 고쳤습니다.
- **녹화 수정**: 두 화면에 걸친 창을 녹화할 때 녹화 테두리가 한쪽만 보이던 문제, 영역 녹화 시작점이 1px 밀리던 문제, 녹화를 시작하는 순간 멈추면 파일이 사라질 수 있던 문제를 고쳤습니다.
- **저장·입력 수정**: 대체 폴더에 저장된 뒤 '폴더 열기'가 실제 저장 위치를 열고, 안내 섬과 캡처 알림이 펜·터치의 첫 탭을 바로 받습니다.

### 설치 · 업데이트 채널 안내

- **Windows (Microsoft Store · 1순위)**: Microsoft Store에서 자동 업데이트됩니다(Store 심사 뒤 반영, 외부 업데이터 통신 0건 · 선택적 익명 통계만 프록시 전송).
- **Windows (직접 설치본 / 포터블)**: `Shookshok_1.9.9_x64-setup.exe` 또는 `Shookshok_1.9.9_x64-portable.zip` (인앱 자동 업데이트 및 `minisign` 서명·SHA-256 무결성 검증 지원).
- **macOS (Apple Silicon)**: `Shookshok_1.9.9_aarch64.dmg` 또는 `Shookshok_1.9.9_aarch64.app.zip` (앱 내 업데이트 뒤에도 화면 기록·손쉬운 사용 권한 유지).

---

## 3. English Release Notes

### What's Changed (v1.9.1 → 1.9.9)

- **Save from Draw, Board and Zoom Draw**: The bottom toolbar in Draw (`Alt+1`), Zoom Draw (`Alt+2`) and Board (`Alt+3`) now has a Save button with "Save to folder" and "Save as…". It saves exactly what you see, including the current zoom and pan, background and ink (toolbars and minimap excluded). `Ctrl+S`/`Ctrl+C` (`⌘S`/`⌘C` on Mac) save and copy the same image.
- **Capture while zooming or drawing**: Press `F1` or `F2` during Zoom, Draw, Board or Zoom Draw to capture what is on screen, including the zoomed view and ink. When you finish or cancel, you return to where you were.
- **Capture "Save as"**: The capture toolbar's Save button opens a menu with "Save to folder" and "Save as…". Save as remembers the last folder you chose.
- **Capture save shortcuts**: During capture, `Ctrl+Shift+S` (`⇧⌘S` on Mac) is now Save as, and quick save to the quick-save folder moved to `Ctrl+Alt+S` (`⌥⌘S`). Only default keys are moved; keys you changed stay as they are.
- **Change shortcuts in place**: The Capture, Recording, Draw, Zoom, Paste and Timer pages in Settings show their shortcuts next to the title, and you can click to change them. Conflicts show the reason and a suggested key.
- **Small screens and mixed scaling**: Bottom buttons of the welcome wizard and update window are no longer cut off on small screens, and the pin toolbar keeps its size when moved to a monitor with different scaling.
- **Recording fixes**: Window recording across two monitors shows the frame on both, region recording no longer shifts by 1px, and stopping right as recording starts no longer loses the file.
- **Saving and input fixes**: After saving to a fallback folder, Open folder opens the real location, and the guide island and capture toast respond to the first pen or touch tap.

---

### Install & Update Channels

- **Windows (Microsoft Store · recommended)**: Updates automatically through the Microsoft Store after certification.
- **Windows (direct installer / portable)**: `Shookshok_1.9.9_x64-setup.exe` or `Shookshok_1.9.9_x64-portable.zip` (in-app updates with `minisign` signature and SHA-256 verification).
- **macOS (Apple Silicon)**: `Shookshok_1.9.9_aarch64.dmg` or `Shookshok_1.9.9_aarch64.app.zip` (Screen Recording and Accessibility permissions persist through in-app updates).
