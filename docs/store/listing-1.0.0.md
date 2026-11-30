# Microsoft Store 첫 제출 문안 원고 (`슉쇽 (ShookShok)` 1.0.0 · ASO 고도화본)

- **작성·고도화일**: 2026-11-30
- **대상 버전**: `1.0.0` (Windows Store MSIX, `MsixStore`)
- **Partner Center 제품**: `9P6TXTXNCL95` (`슉쇽 (ShookShok)`, Submission 1 초안)
- **근거 및 전략 문서**: [aso-strategy.md](aso-strategy.md) · [screenshot-shotlist.md](screenshot-shotlist.md) · [notes-1.0.0.md](../release/notes-1.0.0.md) · [msix-packaging.md](msix-packaging.md) · [AppxManifest.template.xml](../../apps/screen-ink/src-tauri/packaging/msix/AppxManifest.template.xml) · `site/index.html` · `site/privacy/index.html`

---

## 1. 기본 정보 · 가용성 · 속성 · 시스템 요구 사항

| 항목 | 값 | 근거 / 메모 |
|---|---|---|
| 제품 이름 (예약) | `슉쇽 (ShookShok)` | Partner Center 예약 완료 (`9P6TXTXNCL95`). 키워드 결합 부제 추가 예약 여부는 [aso-strategy.md](aso-strategy.md) §2.5 참조 |
| 가격 책정 및 가용성 | 전 세계 모든 시장 · 공개(Public) · 무료(`Free`) · 인증 후 즉시 출시(일정 기본값) · 평가판/할인 없음 | 무료 오픈소스(MIT) |
| 범주 / 하위 범주 | **생산성 (`Productivity`)** / 하위 범주 **없음** | 보조 범주 비움 |
| 저작권 및 상표 정보 | `© 2026 찰떡쌤` | 요청 기준 |
| 개인정보 처리방침 URL | `https://ink.ssamuniverse.com/privacy/` | `site/privacy/index.html` |
| 웹 사이트 | `https://ink.ssamuniverse.com/` | `site/index.html` |
| 지원 연락처 | `https://github.com/djqanrudgns12/screen-ink/issues` | 공개 이슈 트래커 (개인 이메일 미사용) |
| 개인 정보 접근/수집 | **아니요** (개인정보 수집·전송 없음, 설정·캡처는 로컬에만 저장) | `site/privacy/index.html` §1~§4 (`속성`에서 아니요 선택 시 URL 칸이 숨겨질 수 있으므로 인증 시 요구 여부 확인) |
| 시스템 요구 사항 | **최소**: Windows 10 버전 2004(빌드 19041) 이상, 64비트(x64), 키보드·마우스<br>**권장**: Windows 11, 4K 고해상도 및 다중·혼합 배율 모니터 지원 | `AppxManifest.template.xml` (`MinVersion="10.0.19041.0"`, `MaxVersionTested="10.0.26100.0"`) |
| 제출 옵션 | 인증 통과 후 **수동 게시**("지금 게시를 선택할 때까지 이 제출을 게시하지 않습니다.") | 사용자가 공개 시점 결정 |

---

## 2. 한국어 스토어 목록 (`ko-KR`, 기본 · A안 최종본)

*(A/B 대조용 B안은 [aso-strategy.md](aso-strategy.md) §3.1 참조)*

### 2.1 짧은 설명 (`Short description`, 115자 / 270자 이내 권장)

```text
수업과 발표 중 단축키 하나로 화면 캡처, 화면 판서, 실시간 확대를 바로 쓰는 무료 오프라인 도구입니다. F1 스마트 캡처가 표와 버튼을 알아서 잡아 주고, 광고·로그인·외부 통신 없이 가볍게 동작합니다.
```

### 2.2 설명 (`Description`, 1,715자 / 최대 10,000자 · 평문 · 이모지/URL 없음)

```text
수업과 발표 흐름을 끊지 않고, 단축키 하나로 화면 캡처·화면 판서·실시간 확대를 끝내세요.
표·그림·버튼을 알아서 잡는 F1 스마트 캡처와 4K·듀얼 모니터에서도 또렷한 화면을 제공합니다.
광고, 계정 로그인, 외부 통신 없이 무료로 쓰는 오픈소스 화면 도구입니다.

이럴 때 써 보세요

• 교실 대면·원격 수업에서
교과서 PDF나 웹 화면의 작은 글씨를 Alt+2로 8배까지 실시간 확대해 보여 주고, Alt+1로 화면을 멈춘 채 펜과 형광펜으로 바로 밑줄을 긋습니다. 빈 칠판이 필요할 때는 Alt+3으로 흰색·검정 여러 쪽 칠판을 꺼내 풀이를 이어 갑니다.

• 학원·온라인 강의 준비할 때
문제집 표나 그래프를 일일이 마우스로 끌지 않아도 F1 한 번이면 경계를 알아서 잡아 줍니다. F3으로 영역이나 모니터를 골라 MP4 영상으로 녹화할 때 안내 막대와 테두리는 영상에 찍히지 않아 깔끔합니다.

• 발표·화상 회의 진행할 때
공유 화면 위에서 Alt+1로 핵심 수치를 짚어 주고, Alt+Shift+D로 중요한 참고 창을 다른 창 맨 위에 고정해 두세요. 4K 200%와 FHD 100%처럼 배율이 다른 듀얼 모니터를 넘나들어도 흐림 없이 또렷합니다.

• 튜토리얼·안내 자료 만들 때
캡처한 영역 위에서 곧바로 화살표·도형·글자·모자이크로 민감 정보를 가리고 복사·저장·화면에 고정할 수 있습니다. F2 빠른 캡처 설정에서 '창 고르기'를 켜면 다른 창에 일부 가려진 창도 둥근 모서리 그대로 깨끗하게 저장합니다.

• 매일 쓰는 빠른 스크린샷이 필요할 때
작업 표시줄에 조용히 대기하다가 F1과 마우스 휠만으로 원하는 묶음을 골라 클립보드에 바로 복사합니다. 단색 영역을 잡으면 HEX 색상 코드도 클릭 한 번에 복사됩니다.

단축키 한눈에

• F1: 스마트 영역 캡처 (표·버튼·창 자동 인식, 휠로 범위 조절, 방향키 1px 이동)
• F2: 빠른 원클릭 캡처 (기본: 커서 모니터 전체 / 설정 시 창 고르기)
• F3: 지정 영역 또는 전체 모니터 MP4 화면 녹화
• Alt+1: 화면 고정 후 판서·도형·글자 필기 및 휠 확대
• Alt+2: 움직이는 화면·영상을 커서 따라 1배~8배 실시간 확대 (클릭으로 확대 위치 고정)
• Alt+3: 흰색·검정 다중 페이지 칠판 모드
• Alt+Shift+D: 현재 창을 항상 맨 위에 고정

믿고 쓰는 이유

• 완전 무료 오픈소스(MIT): 유료 구독, 기능 잠금, 워터마크가 없습니다.
• 광고·로그인·외부 통신 0: Microsoft Store 버전은 외부 업데이트 요청조차 보내지 않는 완전 오프라인으로 동작하며, 진단 로그에도 다른 앱의 창 제목이나 파일 이름을 남기지 않습니다.
• 학교·공용 PC 친화적: 관리자 권한 없이 사용자 단위로 설치되며, 제거 시 앱 데이터도 깔끔히 정리됩니다. 전역 15개·화면 안 51개 총 66개 단축키를 전부 원하는 키로 바꾸고 충돌 알림도 받을 수 있습니다.

1.0.0에서 새로워진 점

• Alt+2 실시간 확대가 시작 배율 1.2배·휠 0.1배 단위로 더 정밀해졌고, 클릭으로 확대 위치 고정·우클릭으로 추적 재개가 가능합니다.
• Alt+1 판서 중에도 0.1배 단위 휠 확대와 우클릭 손 모드 전환을 통일했습니다.
• F1 영역 조정 도구가 화면을 가리지 않도록 다듬고, 가로·세로 자석 맞춤과 Shift 비율 고정을 더했습니다.
• F2 빠른 캡처 직후 오른쪽 아래 미리보기 카드에서 바로 복사·저장·그리기 열기 등을 이어갈 수 있습니다.

자세한 안내와 개인정보 처리방침, 문의는 아래 스토어 추가 정보의 웹 사이트 및 지원 링크에서 확인할 수 있습니다.
```

### 2.3 새로운 기능 (`What's new in this version`, 312자 / 1.0.0 노트 기반)

> **참고**: Microsoft Learn 가이드는 첫 제출에서 공란을 권장하나, Partner Center 제출 화면에 칸이 활성화되어 있는 경우 아래 사용자 언어 요약을 입력한다.

```text
• Alt+2 실시간 확대가 시작 배율 1.2배와 0.1배 휠 조절로 더 정밀해졌고, 클릭으로 확대 위치 고정·우클릭으로 추적 재개 및 5종 커서 선택을 지원합니다.
• Alt+1 화면 판서에서도 0.1배 휠 확대와 우클릭 손 모드 이동을 똑같이 쓸 수 있습니다.
• F1 영역 조정 도구가 화면을 가리지 않게 다듬어졌고, 가로·세로 자석 맞춤과 Shift 비율 고정이 추가되었습니다.
• F2 빠른 캡처 뒤 오른쪽 아래 미리보기 카드에서 바로 복사·저장·그리기 열기를 이어갈 수 있고, F1 확정 뒤 Ctrl+V 고정과 설정 창 최소화 버튼을 더했습니다.
```

### 2.4 제품 기능 (`Product features`, 8개 / 각 200자 이내 · 글머리 기호 없음)

```text
F1 스마트 화면 캡처로 커서 아래 표·그림·단추·창 경계를 자동 인식하고 휠로 범위를 조절하세요
캡처 영역에 사각형·화살표·펜·형광펜·모자이크·글자 주석을 넣고 화면 위에 고정하거나 HEX 색을 복사하세요
Alt+1 화면 판서로 공유 화면을 멈추고 펜·도형으로 필기하며 0.1배 단위로 세밀하게 확대하세요
Alt+2 실시간 화면 확대로 움직이는 영상과 작은 글씨를 커서 따라 최대 8배까지 선명하게 키우고 클릭으로 확대 위치를 고정하세요
F2 빠른 캡처로 모니터 전체나 고른 창을 바로 찍고 오른쪽 아래 미리보기 카드에서 복사·저장하세요
F3 화면 녹화로 고른 범위나 모니터를 안내 창 노출 없이 깔끔한 MP4 영상으로 저장하세요
Alt+3 발표 칠판으로 흰색·검정 여러 쪽을 넘기며 판서하고 Alt+Shift+D로 중요한 창을 맨 위에 고정하세요
전역·화면 안 단축키 66개를 자유롭게 바꾸고, 광고·로그인·외부 통신 0건의 Store 무료 앱을 4K·듀얼 모니터에서 쓰세요
```

### 2.5 검색어 (`Keywords`, 7개 · 각 ≤40자 · 고유 단어 9개 ≤21 · 가격어/타사명 없음)

`화면 캡처`, `화면 판서`, `화면 확대`, `스크린샷`, `화면 그리기`, `화면 녹화`, `발표 칠판`

### 2.6 추가 시스템 요구 사항 (`Additional system requirements`)

- **최소**: `Windows 10 버전 2004(빌드 19041) 이상, 64비트(x64), 키보드 및 마우스`
- **권장**: `Windows 11, 4K 고해상도 및 다중·혼합 배율 모니터 지원`

---

## 3. English Store Listing (`en-US` · Final A-Variant)

*(B-Variant for sequential comparison is documented in [aso-strategy.md](aso-strategy.md) §3.2.)*

### 3.0 Short description (181 chars / recommended ≤ 270)

```text
Capture smartly, annotate over any screen, and zoom live with one shortcut for classes and presentations. Works offline with zero ads, zero logins, and free open-source reliability.
```

### 3.1 Description (2,487 chars / max 10,000 · plain text · no HTML/emojis/URLs)

```text
Capture smartly, draw over any screen, and zoom live with a single shortcut—without breaking your class or presentation flow.
Press F1 to snap to tables, images, and buttons automatically with crisp clarity across 4K and mixed-DPI dual monitors.
ShookShok is free, open-source software with zero ads, zero logins, and zero outbound telemetry.

Built for Every Screen Workflow

• Classroom & Online Teaching: Zoom up to 8x around your cursor with Alt+2 so students read small text effortlessly. Press Alt+1 to freeze the screen and annotate with pens and highlighters, or open a multi-page white or dark whiteboard with Alt+3.
• Course & Video Creation: Stop dragging boxes around charts and problem sets—F1 detects content boundaries for you. Recording with F3 saves MP4 videos while hiding ShookShok's own frame and bar.
• Presentations & Meetings: Pause live slides with Alt+1 to draw arrows and callouts, and keep reference windows pinned on top with Alt+Shift+D. Mixed-DPI setups (such as 4K 200% plus 1080p 100%) stay crisp and clear.
• Tutorials & Docs: Add arrows, shapes, text, or mosaic blur right after selecting an area, then copy, save, or pin on top. Switch F2 quick capture to window mode to capture partially covered windows cleanly with rounded corners.
• Everyday Screenshots: Sitting quietly in your tray, ShookShok responds instantly to F1 and wheel adjustments, and copies HEX color codes from solid areas in one click.

Core Shortcuts at a Glance

• F1: Smart capture (auto-detects UI elements, wheel scope, 1px nudge)
• F2: One-press quick capture (monitor by default, or window picker)
• F3: Region or monitor MP4 screen recording
• Alt+1: Freeze screen to draw, highlight, and zoom
• Alt+2: Live 1x–8x cursor magnification (click to lock zoom position)
• Alt+3: Multi-page white or dark whiteboard
• Alt+Shift+D: Pin or unpin the active window on top

Why People Trust ShookShok

• Free & Open Source (MIT): No paid tiers, watermarks, or paywalls.
• Zero Ads, Accounts, or Telemetry: The Store build omits external update checks for true offline use and never logs other apps' window titles.
• Per-User & Customizable: Installs without admin prompts and lets you remap all 66 shortcuts (15 global, 51 in-mode) with conflict alerts and PDF cheat-sheet export.

What's New in 1.0.0

• Alt+2 starts at 1.2x with 0.1x steps, click to lock zoom position, and 5 cursor styles.
• Alt+1 adds 0.1x wheel zoom and right-click hand panning.
• F1 adds 2D edge snapping and Shift ratio lock; F2 adds a preview card.

Visit the website, privacy policy, and support links in the Store listing info below.
```

### 3.2 What's new in this version

```text
• Alt+2 live zoom now starts at 1.2x with 0.1x wheel steps, click to lock the zoom position, right-click tracking resume, and 5 cursor styles.
• Alt+1 screen drawing now supports unified 0.1x wheel zoom and right-click hand panning.
• F1 region adjustment features a non-intrusive layout, 2D edge snapping, and Shift aspect lock.
• F2 quick capture adds a bottom-right preview card for instant copy, save, or draw follow-ups, alongside Ctrl+V pin after F1 and a Settings minimize button.
```

### 3.3 Product features (8 items / ≤ 200 chars each · no bullets)

```text
Capture tables, images, buttons, and windows automatically with F1 and resize scope with the scroll wheel
Annotate captures immediately with arrows, shapes, highlighter, mosaic blur, or text, pin on top, or copy HEX colors
Freeze any screen with Alt+1 to draw crisp annotations and zoom smoothly in 0.1x wheel steps with right-click pan
Magnify live videos and tiny text up to 8x around your cursor with Alt+2, starting at 1.2x with click-to-lock position
Capture the active monitor or a picked window with F2 and copy or save straight from the preview card
Record regions or monitors to MP4 with F3 while keeping ShookShok's own overlay UI out of the video
Open a multi-page white or dark whiteboard with Alt+3 and pin key reference windows on top with Alt+Shift+D
Customize all 66 shortcuts with conflict alerts and work offline with zero ads or logins in the Store build across 4K monitors
```

### 3.4 Keywords (7 terms · ≤ 40 chars each · 9 unique words ≤ 21)

`screen capture`, `screenshot`, `screen annotation`, `screen zoom`, `whiteboard`, `screen recorder`, `presentation draw`

### 3.5 Additional system requirements

- **Minimum**: `Windows 10 version 2004 (Build 19041) or later, 64-bit (x64), keyboard and mouse`
- **Recommended**: `Windows 11, 4K HiDPI and multi-monitor mixed-DPI setups supported`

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

## 5. 스크린숏 기획표 및 스토어 그래픽 자산

- **10장 기획표 · 촬영 절차 · 문구 띠 틀**: [screenshot-shotlist.md](screenshot-shotlist.md) 및 [art/caption-template/](art/caption-template/README.md) 참조.
- **기존 0.4.0 촬영본** (`docs/store/screenshots/{ko,en}/01..06.png`, `1920×1080` PNG)은 1.0.0 신규 촬영 전까지 베이스로 보관하되, 1.0.0 최종본은 문구 띠와 1.0.0 화면을 반영해 촬영한다.

### 5.1 스토어 그래픽 자산 (`docs/store/assets/` · `docs/store/art/`)

| 용도 | 파일 경로 | 해상도 |
|---|---|---:|
| `1:1 App tile icon` | `docs/store/assets/store-tile-300x300.png` | `300×300` |
| `16:9 Super hero art (4K)` | `docs/store/art/store-hero-3840x2160.png` | `3840×2160` |
| `1:1 Box art` | `docs/store/art/store-box-2160x2160.png` | `2160×2160` |
| `2:3 Poster art` | `docs/store/art/store-poster-1440x2160.png` | `1440×2160` |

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
3. Press F2 for quick capture (current monitor by default, or window picker in settings), F3 to record an area/monitor to MP4, Alt+1 to draw on a frozen monitor, Alt+2 for live cursor magnification (click to lock zoom position), and Alt+3 for a blank whiteboard. Press Esc to exit any mode.
4. Open Settings from the tray icon to customize all 66 shortcuts or switch between Korean and English immediately.
```
