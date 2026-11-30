# Microsoft Store 첫 제출 문안 원고 (`슉쇽 (ShookShok)` 1.0.0)

- **작성일**: 2026-11-30
- **대상 버전**: `1.0.0` (Windows Store MSIX, `MsixStore`)
- **Partner Center 제품**: `9P6TXTXNCL95` (`슉쇽 (ShookShok)`, Submission 1 초안)
- **근거 자료**: [README.md](../../README.md) · [notes-1.0.0.md](../release/notes-1.0.0.md) · [msix-packaging.md](msix-packaging.md) · [microsoft-store-listing.md](microsoft-store-listing.md) · [AppxManifest.template.xml](../../apps/screen-ink/src-tauri/packaging/msix/AppxManifest.template.xml) · `site/index.html` · `site/privacy/index.html`

---

## 1. 기본 정보 · 가용성 · 속성 · 시스템 요구 사항

| 항목 | 값 | 근거 / 메모 |
|---|---|---|
| 제품 이름 (예약) | `슉쇽 (ShookShok)` | Partner Center 예약 완료 (`9P6TXTXNCL95`) |
| 가격 책정 및 가용성 | 전 세계 모든 시장 · 공개(Public) · 무료(`Free`) · 인증 후 즉시 출시(일정 기본값) · 평가판/할인 없음 | 무료 오픈소스(MIT) |
| 범주 / 하위 범주 | **생산성 (`Productivity`)** / 하위 범주 **없음** | 보조 범주 비움 |
| 저작권 및 상표 정보 | `© 2026 찰떡쌤` | 요청 기준 |
| 개인정보 처리방침 URL | `https://ink.ssamuniverse.com/privacy/` | `site/privacy/index.html` |
| 웹 사이트 | `https://ink.ssamuniverse.com/` | `site/index.html` |
| 지원 연락처 | `https://github.com/djqanrudgns12/screen-ink/issues` | 공개 이슈 트래커 (개인 이메일 미사용) |
| 개인 정보 접근/수집 | **아니요** (개인정보 수집·전송 없음, 설정·캡처는 로컬에만 저장) | `site/privacy/index.html` §1~§4 (단, `runFullTrust` 정책상 URL 제공이 필요할 수 있어 Partner Center 속성 UI 확인) |
| 시스템 요구 사항 | **최소**: Windows 10 버전 2004(빌드 19041) 이상, x64, 키보드·마우스<br>**권장**: Windows 11, 배율이 다른 다중 모니터 지원 | `AppxManifest.template.xml` (`MinVersion="10.0.19041.0"`, `MaxVersionTested="10.0.26100.0"`) |
| 제출 옵션 | 인증 통과 후 **수동 게시**("지금 게시를 선택할 때까지 이 제출을 게시하지 않습니다.") | 사용자가 공개 시점 결정 |

---

## 2. 한국어 스토어 목록 (`ko-KR`, 기본)

### 2.1 짧은 설명 (`Short description`, 107자 / 270자 이내 권장)

```text
단축키 한 번으로 화면을 똑똑하게 캡처하고, 실시간으로 확대하고, 그 위에 바로 그리는 발표·수업용 도구입니다. 계정이나 개인정보 수집 없이 오프라인으로 동작합니다.
```

### 2.2 설명 (`Description`, 약 1,330자 / 최대 10,000자 · 평문 · HTML/URL 없음)

```text
슉쇽(ShookShok)은 교실이나 발표 자리에서 화면을 공유하며 설명하는 분들을 위해 만든 가벼운 데스크톱 도구입니다. 평소에는 작업 표시줄에 조용히 상주하다가, 단축키 한 번으로 원하는 영역을 똑똑하게 캡처하고, 필요한 부분을 실시간으로 확대하며, 화면 위에 바로 필기할 수 있습니다.

■ 똑똑한 범위 캡처와 화면 주석 (F1)
F1을 누르고 마우스를 올리면 커서 아래의 표, 그림, 단추, 창을 자동으로 인식해 강조합니다. 마우스 휠을 굴려 더 큰 묶음이나 더 작은 요소로 범위를 쉽게 오갈 수 있고, 직접 드래그할 때는 창과 화면 경계에 자석처럼 맞춰지며 방향키로 1px 단위 미세 조정과 Shift 비율 고정도 지원합니다. 범위를 확정한 뒤에는 바로 복사·저장하거나, 사각형·타원·화살표·펜·형광펜·모자이크·글자 도구로 주석을 달고 Ctrl+V 또는 단추로 화면 위에 고정(핀)해 둘 수 있습니다. 단색 영역을 잡으면 HEX 색 코드도 한 번에 복사합니다.

■ 가려진 창 캡처와 화면 녹화 (F2 · F3)
F2를 누르면 다른 창에 일부 가려진 창도 그 창만 깨끗하게 PNG로 캡처하며, 찍은 뒤 오른쪽 아래 미리보기 카드에서 바로 복사·저장·고정할 수 있습니다. F3을 누르면 고른 범위나 모니터 전체를 MP4(H.264) 영상으로 녹화하며, 녹화 중 안내 막대와 테두리 표시는 결과 영상에 찍히지 않습니다.

■ 화면 위 그리기 · 실시간 확대 · 칠판 (Alt+1 · Alt+2 · Alt+3)
발표 중 Alt+1을 누르면 화면을 멈춘 채 펜·형광펜·도형·글자로 필기하고 마우스 휠(0.1배 단위)로 확대할 수 있으며, 우클릭으로 화면 이동(손) 모드를 전환합니다. Alt+2는 움직이는 화면과 영상을 1.2배 시작 배율부터 0.1배 단위로 커서에 맞춰 실시간 확대하며, 좌클릭으로 화면 고정·우클릭으로 추적 재개·5가지 확대 커서를 지원합니다. Alt+3은 흰색과 검은색 전환이 가능한 여러 쪽 빈 칠판을 엽니다. Alt+Shift+D로 중요한 창을 다른 창 맨 위에 고정할 수도 있습니다.

■ 수업·발표 환경에 맞춘 설계
전역 단축키와 모드 안 단축키 59개를 모두 원하는 키로 바꿀 수 있고, 다른 프로그램과 키가 겹치면 미리 알려 줍니다. 단축키 안내표는 한 번에 PDF로 저장할 수 있습니다. 한국어와 영어를 재시작 없이 바로 전환할 수 있으며, 배율이 서로 다른 듀얼 모니터(예: 4K와 FHD)에서도 정확하게 동작합니다.

■ 개인정보를 모으지 않는 무료 오픈소스
계정 로그인, 광고, 사용 통계 수집이 전혀 없습니다. 캡처한 그림과 녹화 영상은 사용자의 컴퓨터와 클립보드에만 남으며, 진단 기록 파일에도 다른 앱의 창 제목이나 개인 파일 이름을 기록하지 않습니다. Microsoft Store 판은 스토어가 업데이트를 전담하여 외부 네트워크 통신을 하지 않습니다.
```

### 2.3 새로운 기능 (`What's new in this version`, 1.0.0 노트 기반)

> **참고**: Microsoft Store 첫 제출에서는 비워 두는 것이 공식 권장이나, 입력 칸이 열려 있을 때 아래 1.0.0 요약을 사용할 수 있습니다(Store판에서 제외된 직접 배포용 인앱 업데이터 내용은 제외).

```text
슉쇽 1.0.0 첫 정식 출시:
- F1 스마트 영역 캡처: 자석 경계 맞춤, Shift 비율 고정, 확정 후 화면 고정(핀) 및 주석 도구 제공
- F2 창 캡처: 가려진 창까지 깔끔한 캡처 및 오른쪽 아래 미리보기 카드(복사·저장·고정) 지원
- F3 화면 녹화: 선택 범위·모니터 전체 MP4 녹화(안내 막대 미노출)
- Alt+1 화면 위 그리기 · Alt+2 실시간 확대(1.2배 시작, 0.1배 휠, 클릭 고정 및 5종 커서) · Alt+3 빈 칠판
- 59개 단축키 맞춤 설정, 한/영 즉시 전환 및 오프라인 동작
```

### 2.4 제품 기능 (`Product features`, 8개 / 각 200자 이내 · 글머리 기호 없음)

```text
F1 한 번으로 커서 아래 표·그림·단추·창을 자동 인식하고 마우스 휠로 범위 크기 조절
직접 드래그 시 창·화면 경계 자석 맞춤, Shift 비율 고정 및 방향키 1px 미세 조정 지원
캡처 확정 뒤 사각형·타원·화살표·펜·형광펜·모자이크·글자 주석과 화면 위 고정(핀) 및 HEX 색 복사
F2로 다른 창에 가려진 창까지 깨끗한 PNG 캡처 및 미리보기 카드에서 바로 복사·저장·고정
F3으로 지정 범위 또는 모니터 전체를 MP4(H.264) 영상으로 녹화(안내 UI 미노출)
Alt+1 화면 위 필기·휠 확대와 Alt+2 실시간 커서 확대(클릭 고정·5종 커서) 및 Alt+3 다중 쪽 빈 칠판
전역·모드 안 단축키 59개 맞춤 설정, 키 겹침 알림, 단축키 안내표 PDF 저장 및 창 항상 위 고정(Alt+Shift+D)
계정·광고·통계 수집 없이 오프라인 동작, 배율 혼합 듀얼 모니터 및 한/영 즉시 전환 지원
```

### 2.5 키워드 (`Keywords`, 7개 / 각 40자 이내)

`화면 캡처`, `스크린샷`, `캡처 도구`, `화면 그리기`, `화면 확대`, `칠판`, `발표 도구`

---

## 3. English Store Listing (`en-US`)

### 3.0 Short description (157 chars / recommended ≤ 270)

```text
Smart screen capture, live magnification, and on-screen drawing built for teachers and presenters. Works offline with no accounts and zero personal data collection.
```

### 3.1 Description (1,996 chars / max 10,000 · plain text · no HTML/URLs)

```text
ShookShok is a lightweight desktop tool built for teachers and presenters who share their screen. Sitting quietly in the notification area, it lets you capture smart UI regions, zoom into live content, and draw directly over your screen with quick keyboard shortcuts.

■ Smart Region Capture and Annotations (F1)
Press F1 and hover over any window to highlight tables, images, buttons, or panels under your cursor. Scroll the mouse wheel to step up to parent containers or down to smaller elements, or drag freely with 2D edge snapping, Shift aspect-ratio lock, and 1px arrow-key nudging. After selecting an area, copy or save it immediately, annotate with rectangles, ellipses, arrows, pen, highlighter, mosaic blur, or text, or pin the capture floating above other windows. Single-color selections also offer one-click HEX color copying.

■ Window Capture and Screen Recording (F2 · F3)
Press F2 to capture a single window cleanly—even parts covered by other windows—with quick copy, save, and pin actions from the preview card. Press F3 to record a selected area or an entire monitor as an MP4 (H.264) video while keeping ShookShok's recording frame and status pill excluded from the video.

■ Screen Drawing, Live Magnifier, and Whiteboard (Alt+1 · Alt+2 · Alt+3)
Press Alt+1 to freeze the screen, draw with pens, highlighters, shapes, and text, zoom in 0.1x wheel steps, and switch to hand pan mode with a right click. Press Alt+2 for live cursor-following magnification starting at 1.2x with 0.1x wheel steps, left-click freeze, right-click resume, and five cursor styles. Press Alt+3 to open a multi-page white or dark whiteboard, or press Alt+Shift+D to pin any window always on top.

■ Built for Classrooms and Mixed-DPI Monitors
Customize all 59 global and in-mode shortcuts with conflict detection, export a shortcut cheat-sheet PDF, switch between Korean and English instantly, and work accurately across mixed-DPI dual monitors.

■ Private, Offline, and Open Source
ShookShok has no accounts, no ads, and no telemetry. Captures and recordings stay on your clipboard or local folder, diagnostic logs never record window titles or personal file names, and the Microsoft Store edition receives updates solely through Microsoft Store with zero outbound network requests.
```

### 3.2 What's new in this version (1.0.0)

```text
ShookShok 1.0.0 initial release:
- F1 smart region capture with 2D edge snapping, Shift aspect lock, annotations, and floating pin
- F2 clean window capture with bottom-right preview card for quick copy, save, and pin
- F3 region and monitor MP4 screen recording (recording UI excluded)
- Alt+1 on-screen drawing, Alt+2 live magnification (1.2x start, 0.1x wheel steps, click-to-freeze, 5 cursor styles), and Alt+3 multi-page whiteboard
- 59 customizable shortcuts, instant Korean/English switching, and offline-first operation
```

### 3.3 Product features (8 items / ≤ 200 chars each · no bullets)

```text
Press F1 to auto-detect tables, images, buttons, and windows under the cursor and resize via mouse wheel
Drag selections with 2D edge snapping, Shift aspect-ratio lock, and 1px arrow-key nudging
Annotate captures with shapes, arrows, pen, highlighter, mosaic, and text, pin on top, or copy HEX colors
Press F2 for clean window capture including covered areas, with quick copy, save, and pin preview card
Press F3 to record a selected region or full monitor as MP4 (H.264) without recording ShookShok UI
Press Alt+1 to draw on a frozen screen, Alt+2 for live cursor zoom (click to freeze), and Alt+3 for a whiteboard
Customize all 59 shortcuts with conflict alerts, export a shortcut PDF guide, and pin windows on top (Alt+Shift+D)
Works offline with no accounts, ads, or telemetry, supporting mixed-DPI dual monitors and instant KR/EN switch
```

### 3.4 Keywords (7 terms / max 40 chars each)

`screen capture`, `screenshot`, `snipping tool`, `screen draw`, `magnifier`, `whiteboard`, `presentation`

---

## 4. 연령 등급 (IARC 설문 답 근거)

| 질문 항목 | 답 | 근거 |
|---|---|---|
| 앱 유형 | **다른 모든 앱 유형** (유틸리티·도구) | 화면 캡처·판서·확대 생산성 도구 |
| 심의 기관 직접 등급 / 실물 매체 배포 | 아니요 | 디지털 Microsoft Store 단독 제출 |
| 폭력·공포·성적 내용·욕설·약물·도박 | 없음 | 콘텐츠 제작/표시 기능 없는 유틸리티 |
| 사용자 간 대화·콘텐츠 공유 기능 | 없음 | 계정·네트워크 공유 기능 없음 (`README.md`) |
| 위치 정보 수집/공유 | 없음 | 위치 권한·수집 코드 없음 (`site/privacy/index.html`) |
| 디지털 상품 구매·인앱 결제·광고 | 없음 | 완전 무료·광고 없음 |
| 제한 없는 인터넷 접근(브라우저 등) | 없음 | Store판 외부 요청 0건 (`MsixStore` 빌드 격리, `site/privacy/index.html` §4) |

---

## 5. 스크린숏 및 스토어 로고 목록

저장소 기존 이미지(`docs/store/screenshots/`, `docs/store/assets/`) 규격 확인 결과: 모두 `PNG`, **1920×1080**(최소 기준 1366×768 이상 충족), 파일당 48KB~284KB(50MB 미만), 개인정보 미포함.

> **참고**: `06-settings-shortcuts.png`(한/영) 좌상단에 `0.4.0` 버전 표기가 남아 있으므로, 1.0.0 최종 제출 전 1.0.0 화면으로 교체 촬영하면 더욱 정확합니다(기능·UI 구성은 동일).

### 5.1 한국어 스크린숏 (`docs/store/screenshots/ko/`)

| 순서 | 파일 경로 | 해상도 | 캡션 (200자 이내) |
|---:|---|---:|---|
| 1 | `docs/store/screenshots/ko/01-smart-capture.png` | 1920×1080 | F1을 누르고 마우스를 올리면 표·그림·단추를 알아서 찾아 강조합니다. |
| 2 | `docs/store/screenshots/ko/02-capture-annotate.png` | 1920×1080 | 캡처한 범위 위에 도형·화살표·형광펜·모자이크를 바로 표시하고 복사합니다. |
| 3 | `docs/store/screenshots/ko/03-screen-draw.png` | 1920×1080 | 수업 자료 위에서 Alt+1로 화면을 멈추고 확대하며 바로 필기할 수 있습니다. |
| 4 | `docs/store/screenshots/ko/04-whiteboard.png` | 1920×1080 | Alt+3으로 빈 칠판을 열어 여러 쪽을 오가며 깔끔하게 판서할 수 있습니다. |
| 5 | `docs/store/screenshots/ko/05-live-zoom.png` | 1920×1080 | Alt+2로 움직이는 화면과 영상을 커서에 맞춰 최대 8배까지 실시간 확대합니다. |
| 6 | `docs/store/screenshots/ko/06-settings-shortcuts.png` | 1920×1080 | 59개 단축키를 원하는 키로 바꾸고 겹침을 바로 확인하며 PDF로도 저장합니다. |

### 5.2 영어 스크린숏 (`docs/store/screenshots/en/`)

| 순서 | 파일 경로 | 해상도 | Caption (≤ 200 chars) |
|---:|---|---:|---|
| 1 | `docs/store/screenshots/en/01-smart-capture.png` | 1920×1080 | Press F1 and hover to automatically highlight tables, images, and buttons. |
| 2 | `docs/store/screenshots/en/02-capture-annotate.png` | 1920×1080 | Annotate selected captures with shapes, arrows, highlighter, and mosaic blur. |
| 3 | `docs/store/screenshots/en/03-screen-draw.png` | 1920×1080 | Freeze the screen with Alt+1, zoom in with the wheel, and draw right on top. |
| 4 | `docs/store/screenshots/en/04-whiteboard.png` | 1920×1080 | Open a multi-page white or dark board with Alt+3 for clean explanations. |
| 5 | `docs/store/screenshots/en/05-live-zoom.png` | 1920×1080 | Magnify live screens and videos up to 8x following your cursor with Alt+2. |
| 6 | `docs/store/screenshots/en/06-settings-shortcuts.png` | 1920×1080 | Customize all 59 shortcuts with conflict detection and export a PDF guide. |

### 5.3 스토어 로고 자산 (`docs/store/assets/`)

| 용도 | 파일 경로 | 해상도 |
|---|---|---:|
| `1:1 App tile icon` | `docs/store/assets/store-tile-300x300.png` | 300×300 |
| `16:9 Super hero art` | `docs/store/assets/store-hero-1920x1080.png` | 1920×1080 |

---

## 6. 인증 담당자 메모 (`Notes for certification`, 영어 / 최대 2,000자)

```text
ShookShok 1.0.0 is an offline-first Win32 desktop app (Tauri 2 + WebView2) packaged as MSIX for teachers and presenters. It declares runFullTrust, graphicsCaptureWithoutBorder, graphicsCaptureProgrammatic, and windows.startupTask (ShookshokStartup) because it:
1. Registers user-customizable global hotkeys (RegisterHotKey) such as F1/F2/F3 and Alt+1/2/3/Alt+Shift+D;
2. Captures monitors/windows via Windows.Graphics.Capture and Magnification API and renders topmost overlay windows;
3. Reads window bounds and UI Automation / MSAA element bounds under the cursor (rectangles and control types only; no text or window titles are stored or logged).

Privacy & Network Behavior:
- No user account, no analytics/telemetry, and no runtime HTTP client crates.
- WebView2 is locked to a local-only CSP with background networking disabled.
- In the Microsoft Store MSIX build (MsixStore), updates are managed solely by Microsoft Store and the app makes zero outbound network requests.

How to test:
1. Launch ShookShok. It runs in the notification area (tray); an onboarding sheet appears on first run.
2. Press F1 and hover over any window to highlight UI elements. Scroll the wheel to adjust scope, click to open the annotation toolbar, and copy, save, or pin the selection.
3. Press F2 to capture a window cleanly, F3 to record an area/monitor to MP4, Alt+1 to draw on a frozen monitor, Alt+2 for live cursor magnification (click to freeze), and Alt+3 for a blank whiteboard. Press Esc to exit any mode.
4. Open Settings from the tray icon to customize all 59 shortcuts or switch between Korean and English immediately.
```
