# 슉쇽(ShookShok) 1.0.0 Microsoft Store 스크린숏·예고편 기획표

- **작성일**: 2026-11-30
- **규격**: PNG (`.png`), 파일당 50 MB 미만, **1920×1080 px** (FHD) 또는 **3840×2160 px** (4K UHD) 16:9 가로형
- **정책 준수**: 실제 Windows 앱 화면만 촬영하고 가짜 UI·타사 화면·타사 로고·개인정보를 절대 포함하지 않는다([Store 정책 10.1](https://learn.microsoft.com/en-us/windows/apps/publish/store-policies)).
- **디자인 규약**: [docs/prd/10-design-system.md](../prd/10-design-system.md) (다크 아일랜드 `#111214` + 주황 한 방울 `#FF9F0A`, `IBM Plex Sans KR` + `IBM Plex Mono`).
- **안전 영역 규칙**: Store 목록 썸네일 하단 1/3에 제목·오버레이가 겹칠 수 있으므로, **문구 띠와 핵심 앱 피사체는 모두 상단 2/3(Y = 0~720 px @1080p) 안에 배치**한다.
- **기존 0.4.0 촬영본 위치**: `docs/store/screenshots/{ko,en}/01..06.png` (1920×1080). 아래 표의 **1~10번 최종본**은 Windows PC에서 1.0.0 화면을 새로 찍은 뒤 [`docs/store/art/caption-template/template.html`](art/caption-template/template.html)로 문구 띠를 얹어 완성한다.

---

## 1. 스크린숏 10장 기획표 (앞 3장이 핵심 약속 1~3번과 1:1 직결)

| 순서 | 파일명 (`{ko,en}/`) | 규격(권장) | 핵심 약속 · 보여 줄 장면 | 큰 문구 (ko / en · 12자 안팎) | 작은 보조 문구 (ko / en) | Store 캡션 (≤200자, ko / en) | 실제 Windows 촬영 절차 (개인정보 0) |
|---:|---|---|---|---|---|---|---|---|
| **1** | `01-smart-capture.png` | `3840×2160` (또는 `1920×1080`) | **약속 ② · F1 스마트 캡처**: 표·버튼 위에 커서를 올려 주황 테두리 + 네 귀 꺾쇠 + 확대경(`#FFFFFF` 16진 코드 포함)이 자동으로 잡힌 순간 | **ko**: `표와 버튼을 알아서 캡처`<br>**en**: `Smart UI Capture in One Click` | **ko**: `F1 누르고 올리면 경계를 자동 인식 · 휠로 범위 조절`<br>**en**: `Press F1 & hover to detect tables, buttons, and cards` | **ko**: `F1을 누르고 마우스를 올리면 표·그림·단추 경계를 알아서 잡아 줍니다. 마우스 휠로 범위를 넓히거나 좁혀 바로 복사하세요.`<br>**en**: `Press F1 and hover to automatically detect tables, images, and buttons. Scroll the wheel to adjust scope and copy in seconds.` | 1) 브라우저 전체 화면으로 `bench/recog/pages/rb01.html` 열기(작업 표시줄 숨김).<br>2) `F1` 누른 뒤 `"물의 순환 정리"` 카드 또는 표 위에 커서 정지(확대경 표시 확인).<br>3) 별도 캡처 유틸 또는 PrintScreen으로 전체 화면 PNG 저장 후 템플릿 적용. |
| **2** | `02-screen-draw.png` | `3840×2160` (또는 `1920×1080`) | **약속 ① · Alt+1 화면 판서**: 수업 도표·수학 그래프 위에서 화면을 멈추고 빨간 펜·화살표·형광펜으로 핵심 풀이를 그린 상태와 하단 다크 아일랜드 도구 막대 | **ko**: `화면 멈추고 그 위에 바로 판서`<br>**en**: `Freeze & Draw Over Any Screen` | **ko**: `Alt+1 · 펜·형광펜·화살표·도형 · 0.1배 휠 확대`<br>**en**: `Alt+1 · Pen, highlighter, arrows & smooth 0.1x zoom` | **ko**: `수업·발표 중 Alt+1로 화면을 멈추고 펜·형광펜·도형·화살표로 바로 필기하세요. 마우스 휠로 0.1배 단위 확대도 됩니다.`<br>**en**: `Press Alt+1 during classes or presentations to freeze the screen, annotate with pens and arrows, and zoom smoothly in 0.1x steps.` | 1) `bench/recog/pages/rb14.html`(또는 개인정보 없는 수학/과학 그래프 샘플 HTML) 열기.<br>2) `Alt+1` 실행 후 휠로 약 `1.5x` 확대.<br>3) 빨간 펜(`R`)과 화살표(`Ctrl+Shift`), 노란 형광펜(`M`)으로 핵심 수치 강조 후 도구 막대가 상단 2/3 경계 침범 없이 보이게 촬영. |
| **3** | `03-live-zoom.png` | `3840×2160` | **약속 ① · Alt+2 실시간 확대**: 움직이는 수업 자료나 표 속 작은 글씨를 커서 따라 2.5배로 또렷하게 키우고 클릭으로 확대 위치를 고정한 장면 | **ko**: `작은 글씨도 최대 8배 실시간 확대`<br>**en**: `Crisp Live Screen Zoom up to 8x` | **ko**: `Alt+2 · 1.2배 시작 · 클릭 위치 고정 · 부드러운 추적`<br>**en**: `Alt+2 · Starts at 1.2x · Click to lock position · Smooth tracking` | **ko**: `Alt+2로 움직이는 영상과 작은 글씨를 커서에 맞춰 최대 8배까지 선명하게 확대하고, 클릭으로 확대 위치를 고정해 설명하세요.`<br>**en**: `Magnify live videos and tiny text around your cursor up to 8x with Alt+2, and click to lock the zoom position while explaining.` | 1) `rb01.html` + 표 화면 배치.<br>2) `Alt+2` 실행 후 휠로 `2.5x` 확대, 좌클릭 위치 고정.<br>3) 실제 OS 화면을 촬영 후 문구 띠 적용. |
| **4** | `04-quick-capture-card.png` | `3840×2160` | **F1 주석 · 모자이크·화살표 & 화면 고정**: `F1`으로 표 범위를 확정한 뒤 모자이크·빨간 화살표를 넣고 하단 주석 막대(고정·저장·복사)를 보여 주는 장면 | **ko**: `영역 잡고 바로 모자이크·화살표 주석`<br>**en**: `Capture & Annotate with Blur & Arrows` | **ko**: `F1 주석 막대 · 모자이크·화살표·도형 · 화면 고정·저장·복사`<br>**en**: `F1 toolbar · Mosaic blur, arrows & shapes · Pin, save & copy` | **ko**: `F1으로 영역을 잡고 모자이크와 화살표로 바로 주석을 단 뒤, 아래 막대에서 화면에 고정·저장·복사하세요.`<br>**en**: `Select an area with F1, annotate right away with mosaic blur and arrows, then pin, save, or copy from the toolbar.` | 1) `rb01.html`에서 `F1`으로 표 범위 확정.<br>2) 모자이크와 빨간 화살표 주석 추가 후 하단 막대와 함께 촬영. |
| **5** | `05-whiteboard.png` | `3840×2160` | **Alt+3 다중 페이지 칠판**: 흰 칠판(`W`) 또는 어두운 칠판(`K`) 위 깔끔한 판서 도형·텍스트(`"물의 순환 3단계"` / `"Water Cycle Steps"`)와 하단 도구 막대·페이지 표시(`2 / 2`) | **ko**: `한 번에 꺼내는 흰색·검정 빈 칠판`<br>**en**: `Instant White & Dark Multi-Page Board` | **ko**: `Alt+3 · 여러 쪽 넘기기 · W/K 전환 · 도형·텍스트`<br>**en**: `Alt+3 · Multiple pages · White/Dark toggle · Shapes` | **ko**: `Alt+3을 누르면 흰색과 검정색을 오가는 다중 페이지 빈 칠판이 즉시 열려 수업 중 깔끔하게 풀이를 이어 갈 수 있습니다.`<br>**en**: `Press Alt+3 anytime to open a multi-page white or dark whiteboard with shapes and text tools for distraction-free explanations.` | 1) `Alt+3` 실행 후 `K`/`W` 전환 및 `PgDn`으로 2쪽 이동.<br>2) 도형과 텍스트 3줄을 상단 2/3 안에 작성 후 촬영. |
| **6** | `06-dual-4k.png` | `3840×2160` | **약속 ② · 4K·혼합 배율 듀얼 모니터 캡처**: 4K(200%) + FHD(100%) 환경에서 보조 화면에서 시작해 주 화면의 `1920×1080` 물리 픽셀을 선명하게 잡은 장면 | **ko**: `4K·듀얼 모니터도 흐림 없이 또렷하게`<br>**en**: `Sharp Across 4K & Mixed-DPI Displays` | **ko**: `4K 200% + FHD 100% 혼합 배율 환경에서 또렷한 캡처·판서`<br>**en**: `Crisp capture & drawing across 4K 200% + FHD 100% displays` | **ko**: `4K 200% 모니터와 FHD 100% 모니터를 함께 쓰는 환경에서도 화면 흐림 없이 또렷하게 캡처하고 판서합니다.`<br>**en**: `Stay crisp across 4K 200% and FHD 100% mixed-scaling dual monitors when capturing and annotating.` | 1) 보조 FHD에서 `F1` 시작 후 주 4K 모니터로 이동해 `1920×1080` 영역 선택.<br>2) 주 화면 4K 촬영 후 상단 문구 띠 적용. |
| **7** | `07-shortcuts-settings.png` | `3840×2160` | **66개 단축키 맞춤 설정 & 충돌 알림**: 설정 › 단축키 화면(`어디서나 15 · 화면 안 51`)에서 깔끔한 키캡 목록, 겹침 경고 배지, `[PDF로 받기]` 버튼이 드러난 장면 | **ko**: `66개 단축키를 내 손에 맞게 설정`<br>**en**: `Customize All 66 Shortcuts Your Way` | **ko**: `전역 15 · 화면 안 51 · 키 겹침 알림 · PDF로 받기`<br>**en**: `15 global · 51 in-mode · Conflict alerts · PDF cheat sheet` | **ko**: `전역 15개와 화면 안 51개 총 66개 단축키를 원하는 키로 바꾸고, 타 앱과 겹침 알림을 확인하며 PDF로 받으세요.`<br>**en**: `Remap all 66 global and in-mode shortcuts with automatic conflict alerts and export a printable PDF cheat sheet anytime.` | 1) 설정 › 단축키 탭을 열고 실제 충돌 상태·`PDF로 받기` 버튼이 보이게 배치해 촬영. |
| **8** | `08-dark-theme.png` | `3840×2160` | **그래파이트·다크 아일랜드 디자인 & 트레이 팝오버**: 다크 모드 설정 창 + 트레이 팝오버(빠른 실행 타일 4개와 모드 목록)가 나란히 보이는 깔끔한 화면 | **ko**: `눈이 편한 다크 아일랜드와 트레이 메뉴`<br>**en**: `Sleek Dark Island UI & Instant Tray Menu` | **ko**: `라이트·다크·시스템 자동 전환 · 한국어·영어 즉시 변경`<br>**en**: `Light, dark, or system theme · Instant KO/EN switch` | **ko**: `시스템 설정을 따르는 다크 아일랜드 테마와 작업 표시줄 트레이 메뉴에서 원하는 기능을 한 번의 클릭으로 바로 실행하세요.`<br>**en**: `Work comfortably in Light or Dark Island themes and trigger any capture, draw, or zoom mode cleanly from the system tray.` | 1) 설정 › 일반에서 테마 `다크` 선택 후 설정 창 + 트레이 팝오버를 나란히 열어 촬영. |
| **9** | `09-offline-free.png` | `3840×2160` | **약속 ③ · 무료·오프라인·개인정보 안내**: 실제 앱의 `설정 › 정보` 화면(개인정보 안내, `1.0.0`, 만든 이, MIT 라이선스 표기) 위에 핵심 신뢰 뱃지 문구 띠 결합 | **ko**: `무료 · 광고 0 · 로그인 0 · 오프라인`<br>**en**: `100% Free · Zero Ads · True Offline` | **ko**: `MIT 오픈소스 · Store판 외부 통신 0 · 창 제목 비기록`<br>**en**: `MIT Open Source · Store zero outbound · No window title logs` | **ko**: `유료 구독, 광고, 계정 로그인 없이 무료로 쓰는 오픈소스(MIT) 앱이며, Store판은 외부 통신 0건으로 동작합니다.`<br>**en**: `100% free and open-source (MIT) with no subscriptions, no ads, no accounts, and zero outbound network traffic in the Store build.` | 1) 설정 › 정보 화면(`1.0.0`, 개인정보 안내, `MIT License`)을 배치해 촬영.<br>2) 문구 띠 템플릿(`09`번 프리셋) 적용. |
| **10** | `10-whats-new-1-0-0.png` | `3840×2160` | **1.0.0 새 기능 · F1 2D 자석 맞춤**: `F1` 영역 조정에서 오른쪽 아래 핸들을 끌 때 주황 선택 테두리 옆에 가로·세로 하늘색 자석 안내선이 나타난 순간 | **ko**: `1.0.0: 더 똑똑해진 F1 자석 맞춤`<br>**en**: `1.0.0: Smarter F1 2D Edge Snapping` | **ko**: `F1 가로·세로 자석 안내선 · Shift 비율 고정 · Alt+Shift+D 창 고정`<br>**en**: `F1 2D snap guides & Shift ratio lock · Alt+Shift+D pin` | **ko**: `1.0.0에서 F1 영역 조정의 가로·세로 자석 맞춤과 Shift 비율 고정, Alt+2 클릭 확대 위치 고정, Alt+Shift+D 창 고정을 만나 보세요.`<br>**en**: `New in 1.0.0: unobtrusive F1 2D edge snapping with Shift aspect lock, Alt+2 click-to-lock zoom, and Alt+Shift+D window pinning.` | 1) `F1` 범위 확정 후 모서리 핸들을 끌어 가로·세로 하늘색 자석 안내선이 동시에 뜬 순간 촬영. |

---

## 2. 기존 0.4.0 촬영본(`docs/store/screenshots/`) 재활용 매핑

현재 저장소에 이미 존재하는 1920×1080 촬영본(`docs/store/screenshots/{ko,en}/01..06.png`)과 새 10장 기획표의 관계는 다음과 같다.
- `01-smart-capture.png` (기존 1번) → 기획표 **#1**의 원본 베이스로 사용 가능(단, 1.0.0에서 상단 여백을 둔 뒤 문구 띠 틀 적용 권장).
- `03-screen-draw.png` (기존 3번) → 기획표 **#2**의 원본 베이스(`Alt+1` 판서).
- `05-live-zoom.png` (기존 5번) → 기획표 **#3**의 원본 베이스(`Alt+2` 확대).
- `02-capture-annotate.png` (기존 2번) → 기획표 **#4** 보조 또는 별도 주석 컷으로 활용 가능(1.0.0 `F2` 미리보기 카드 신규 촬영 권장).
- `04-whiteboard.png` (기존 4번) → 기획표 **#5**(`Alt+3` 칠판).
- `06-settings-shortcuts.png` (기존 6번) → 기획표 **#7**(`59개 단축키`).
- **신규 촬영 필수 4장**: **#6**(4K/혼합 배율 강조), **#8**(다크 테마+트레이 팝오버), **#9**(설정 › 정보 화면), **#10**(1.0.0 F1 자석 맞춤 / F2 미리보기 카드 / `Alt+Shift+D`).

---

## 3. 30초 예고편(Trailer) 화면 녹화 구성안 (선택 사항 · 미촬영)

Microsoft Store 예고편 규격(`.mp4` 또는 `.mov`, 16:9 `1920×1080` 권장, 배경 음악 없이 무음·자막 중심으로도 유효).

| 구간 (누적) | 길이 | 화면 연출 | 자막 (ko / en) |
|---|---:|---|---|
| **0:00 ~ 0:04** | 4초 | 수업 PDF와 표가 열린 바탕화면 → 중앙에 주황 점 키캡 `F1` 등장, 표 영역이 한 번에 주황 테두리로 잡히고 복사 알림 섬 표시 | **ko**: `단축키 하나로 수업 화면을 슉쇽`<br>**en**: `One shortcut for every class & demo.` |
| **0:04 ~ 0:11** | 7초 | 표를 바로 복사해 슬라이드에 붙여 넣은 뒤, 화살표·모자이크로 민감 부분을 2초 만에 가리는 장면 | **ko**: `F1 스마트 캡처 — 표와 버튼을 알아서 잡아요`<br>**en**: `F1 Smart Capture — Auto-snaps to tables & UI.` |
| **0:11 ~ 0:18** | 7초 | `Alt+1` 누르자 화면이 멈추고 빨간 펜·형광펜 밑줄 → 휠로 `1.8x` 확대하며 핵심 수치 강조 | **ko**: `Alt+1 화면 판서 — 멈추고 바로 필기·확대`<br>**en**: `Alt+1 Screen Draw — Freeze, annotate & zoom.` |
| **0:18 ~ 0:24** | 6초 | 움직이는 영상/웹 화면 위에서 `Alt+2` 실행 → 커서 따라 부드럽게 3배 확대 후 클릭으로 고정, 이어 `Alt+3` 검정 칠판 전환 | **ko**: `Alt+2 실시간 확대 · Alt+3 빈 칠판까지 한 앱에`<br>**en**: `Alt+2 Live Zoom · Alt+3 Instant Whiteboard.` |
| **0:24 ~ 0:30** | 6초 | 다크 아일랜드 카드 위 공식 원형 아이콘 + 핵심 약속 3줄 페이드 인 (`무료 · 광고 0 · 로그인 0 · 오프라인 · Microsoft Store`) | **ko**: `광고·로그인·외부 통신 없는 무료 오픈소스 — 슉쇽`<br>**en**: `Free, offline & open source — ShookShok` |
