# 슉쇽(ShookShok) 설정창 v5 · 사용 설명서 전면 리뉴얼 선행 감사 보고서 (Phase A)

> 작성일: 2026-12-01 · 성격: Phase A 선행 감사 정본(3개 활성 Antigravity 세션 완료·커밋·푸시 후 Phase B `docs/prd/14-settings-and-guide-renewal.md`의 1차 근거로 통합)

---

## 1. 추적 대상 활성 세션 및 2026-12-01 신규 기능 현황

`ConversationService` 조회 및 저장소·워크트리 점검으로 확인된 작업 범위는 다음과 같다.

| 구분 | 세션 ID / 브랜치 | 핵심 작업 & 설정·사용 설명서 영향 |
|---|---|---|
| **세션 1 (진행 중)** | `640dd1ad-...` (`feat/timer-prod`) | 타이머 4종(`aperture`/`flip`/`vernier`/`swiss`) 구현 · **`timer.*` 19개 신규 설정 키** · `timer` 단축키(`Alt+4`/`⌥4`) `later: false` 정식 오픈 |
| **세션 2 (진행 중)** | `3b9a94cc-...` (`feat/foundation`) | `화면에 고정` → **`클립보드 붙이기`(`⌥5`) / `붙인 항목 숨기기·보이기`(`⌥6`)** 명칭 개편 · macOS KVO/NSPanel 크래시 소거 · macOS `topmost` 제외 · **10종 맥 감성 디자인 & `pin.*` 5종 키** |
| **세션 3 (진행 중)** | `169afa37-...` (`feat/real-qa`) | **10종 칠판 템플릿(`board.*` 5종 키 · 피커 UI)** + 미검증 구현사항 전수 macOS/Windows 실기기 QA·디버깅 |
| **세션 4 (검수 대기)** | `cd371a10-...` (`feat/phase-1.5-updater`) | **PRD 12 Phase 1.5 고속 업데이트 스케줄러**(약 1시간 주기 확인) · `INTERNAL_RUNTIME_KEYS` 내보내기/diff 격리 |
| **이미 반영된 12/01 PRD·커밋** | `1cb76bd`, `3bd81d9`, `f56509e`, `fd899c0` | 캡처·녹화 화질/포맷(`output.format`/`quality`/`scaleMode`/`dateSubfolder`, `record.quality`/`maxResolution`) · 실시간 확대 원클릭 판서(`Alt+2` 좌클릭→판서, 우클릭→확대) · Shader v2/Metal/WGC·DXGI · 칠판 10종 |

---

## 2. 현행 설정창 노출 항목 및 `settingsSearch.js` 누락 실측표

현행 `SettingsWindow.svelte` 기준 6개 탭(`단축키`, `캡처·녹화`, `그리기·확대`, `일반`, `사용 설명서`, 하단 `정보`)에 노출된 항목을 전수 대조한 결과다.

| 현행 위치 | 설정 키 / 항목 | 현행 UI 노출 상태 | `settingsSearch.js` 등록 여부 | v5 리뉴얼 처리 방향 |
|---|---|---|---|---|
| `CapturePage` | `capture.result` (`Enter·더블클릭`) | 노출 | 등록 | `[기능] 캡처`에 유지, 정제 카피 적용 |
| `CapturePage` | `capture.toastDuration` (`완료 프리뷰 카드`) | 노출 (6칸 세그먼트, 밀림 원인) | 등록 | `[기능] 캡처` 유지, **드롭다운**으로 전환 |
| `CapturePage` | `capture.cursor` | 노출 | 등록 | `[기능] 캡처` 유지 |
| `CapturePage` | `capture.sound` | 노출 | 등록 | `[기능] 캡처` 유지 + **미리 듣기** 버튼 제안 |
| `CapturePage` | `capture.quickMode` | 노출 (`F2 눌렀을 때`) | 등록 | `빠른 캡처` 섹션으로 묶음, 키 라벨 동적 표시 |
| `CapturePage` | `capture.quickResult` | 노출 | 등록 | `↳ 빠른 캡처 뒤` 종속 행화 |
| `CapturePage` | `capture.quickFolder` | 노출 | 등록 | `↳ 빠른 캡처 저장 위치` 종속 행화 |
| `CapturePage` | `output.folder` | 노출 | 등록 | `[공통] 파일 · 저장`으로 승격 |
| `CapturePage` | `output.template` | 노출 (`토큰: {...}`) | 등록 | `[공통] 파일 · 저장`으로 승격 + **클릭 칩** 도입 |
| `CapturePage` | `capture.element` | 노출 | 등록 | `[기능] 캡처 › 자동 영역 인식` 유지 |
| `CapturePage` | `capture.magnet` | 노출 | 등록 | `[기능] 캡처 › 자동 영역 인식` 유지 |
| `CapturePage` | `capture.excluded` | 노출 | 등록 | `[기능] 캡처 › 자동 영역 인식` 유지 |
| `CapturePage` | `record.fps`, `record.mic`, `record.micDevice` | 노출 (`CapturePage` 하단 혼재) | `fps`/`mic` 등록, `micDevice` 미등록 | 독립 **`[기능] 화면 녹화`** 메뉴로 분리 |
| `CapturePage` | `capture.historyMax` | **불완전 노출**: 개수 표시 + `[지우기]` 버튼만 있고 최대 보관 개수 변경 불가 | 등록 | **`[공통] 파일 · 저장`** (또는 캡처 기록)에 개수 선택(`끔/10/20/50`+직접값 호환)과 `[지우기]` 함께 제공 |
| `DrawZoomPage` | `draw.color`, `draw.width`, `draw.smoothing`, `draw.straighten`, `draw.shapeOnHold`, `draw.shapeApply`, `draw.keep`, `draw.esc`, `draw.rightClickPan` | 노출 (`shapeApply`는 종속 행 구현됨) | 모두 등록 | **`[기능] 그리기 · 칠판`** 으로 분리·고도화 |
| `DrawZoomPage` | `board.defaultTemplate`, `board.autoInkColor` | 노출 (10종 칠판 피커 이미 구현) | 등록 | `[기능] 그리기 · 칠판` 하단 전용 섹션으로 정돈 |
| `DrawZoomPage` | `zoom.startScale`, `zoom.follow`, `zoom.cursorStyle`, `zoom.minimap`, `zoom.shareCompat` | 노출 (`DrawZoomPage` 하단 혼재) | 모두 등록 | 독립 **`[기능] 화면 확대`** 메뉴로 분리 |
| `GeneralPage` | 권한/충돌/F키 점검, `general.theme`, `general.lang`, `general.autostart`, `firstRun`, `topmost.*` (Win 전용), 데이터(위치·옮기기·로그·진단묶기·초기화), `update.auto`, `update.check` | 노출 (`10개+` 이질 섹션이 `일반` 1장에 집중) | `about.diag`, `update.storeManaged` 검색 누락 확인 | `firstRun`→사용 설명서, `topmost`→Windows 전용 창 관리/붙이기 하단 분리, `update`→`일반`/`정보` 역할 명확화 |
| `ShortcutsPage` | 전역/앱 내 단축키, 프리셋, F키 검증, 충돌 배너, PDF 내보내기 | 노출 (`어디서나 14 / 화면 안 51`) | 개별 단축키 동적 검색 포함 | `[공통] 단축키` 유지 + 그룹별 접기/검색 + `클립보드 붙이기(⌥5)`·`타이머(⌥4)` 반영 |
| `HelpPage` | 8장 카드 + 모달 (`찍기 3종`~`문제 해결`) | 노출 (모달 내 아이콘 3개 도식만 있고 **실사진 없음**) | **8장 중 3장(`capture`, `draw`, `troubleshoot`)만 검색 등록, 5장 누락** | **전면 리뉴얼**: 패널 깨짐 수정 + 실기능·실사진 중심 10종 가이드 + 전 카드 검색 색인 |
| `SettingsShell` (정보) | 앱 아이콘·버전·개인정보·오픈소스·크레딧 | 노출 | `info.about` 등록 | `[하단] 정보` 정돈 + 업데이트 상태·신규 크레이트(`jpeg-encoder`, `libwebp` 등) 고지 반영 |

---

## 3. 코드에 이미 존재하나 설정 UI에 빠진 키 감사 (`crates/ink-domain/src/settings.rs`)

### 3.1 UI 노출로 승격해야 할 실동작 키 (4건 + `historyMax` 조절)

| 키 | `settings.rs` 규칙 & 기본값 | 실제 소비 지점 검증 결과 | 권장 배치 & UI |
|---|---|---|---|
| `capture.delay` | `IntSet(&[3, 5, 10])`, 기본 `3` | `crates/ink-app/src/quick.rs:135`에서 `Alt+F1` 카운트다운 초수로 **실제 소비** | `[기능] 캡처 › 빠른 캡처·타이머` (`3초` / `5초` / `10초` 세그먼트) |
| `record.cursor` | `Bool`, 기본 `true` | `crates/ink-app/src/record.rs:266`에서 `capture_cursor`로 **실제 소비** | `[기능] 화면 녹화 › 화면 표시` (스위치) |
| `draw.startZoom` | `NumSet(&[1.25, 1.5, 1.75, 2.0, 3.0, 4.0])`, 기본 `1.75` | `packages/ink-ui/src/lib/ink/inkEngine.js:735, 1136`에서 `nextZoomStep(..., this.config.startZoom)`로 **실제 소비** | `[기능] 그리기 · 칠판 › 확대·동작` (`1.25×`~`4.0×` 드롭다운 — 6칸이므로 세그먼트 대신 셀렉트) |
| `capture.historyMax` | `IntRange(0, 50)`, 기본 `20` | `crates/ink-app/src/capture.rs:1477`에서 최대 보관 개수 제한으로 **실제 소비** (현재 UI는 비우기 버튼만 있음) | `[공통] 파일 · 저장 › 최근 캡처 기록` (`끔 / 10개 / 20개 / 50개` 드롭다운 + `[지금 비우기]`) |

### 3.2 UI 비노출 유지 대상 (내부 상태·운영·하위호환 전용 키)

아래 키들은 UI에 노출하면 사용자 혼동만 키우므로 내부 상태/마이그레이션 전용으로 유지한다(`INTERNAL_RUNTIME_KEYS` 포함):
- `annotate.style`, `annotate.font` (마지막 주석 도구 상태 기억)
- `board.recentTemplates`, `board.lastLightTemplate`, `board.lastDarkTemplate` (칠판 피커 내부 최근·W/K 전환 기억)
- `record.firstHintDone`, `onboarding.done`, `onboarding.step` (1회성 안내 상태)
- `mac.hadScreenPerm`, `mac.hadAxPerm`, `keyboard.fkeyVerified` (권한/키보드 환경 감지 캐시)
- `update.snooze`, `update.lastCheckAt`, `update.lastReleaseSeq`, `update.inflight`, `update.coexistenceNotified` (업데이터 런타임 저널, `phase-1.5-updater`에서 내보내기/가져오기 제외 처리)
- `capture.evidence`, `capture.singleSurface`, `capture.predictPreview` (진단·오버레이 디버그 플래그)

---

## 4. 2026-12-01 신규 기능 및 추가 편의 옵션 검토

### 4.1 신규 기능 설정 통합 목록

1. **캡처·녹화 화질·포맷 (`PRD-캡처-녹화-화질-포맷-고도화.md`)**:
   - `output.format` (`png` / `jpg` / Phase 4 `webp`) — "파일 저장에만 적용 · 복사는 항상 원본" 안내
   - `output.quality` (`sharp` / `balanced` / `compact`) — `PNG` 선택 시 종속 행 비활성 + 무손실 안내
   - `output.scaleMode` (`native` / `logical1x`, **OS 공통** — Windows HiDPI 포함)
   - `output.dateSubfolder` (`bool`, `YYYY-MM-DD` 하위 폴더 자동 생성)
   - `record.quality` (`high` / `standard` / `compact` + `recording::bytes_per_minute()` 기반 추정 `MB/분` 표기)
   - `record.maxResolution` (`original` / `1080p` / `720p`)
2. **타이머 4종 (`PRD-타이머-고도화.md`, `timer-prod`) — 19개 키의 초보자 친화 묶음화**:
   - 19개 키를 한 화면에 평면 나열하면 과밀해지므로 3개 논리 섹션으로 구조화한다:
     - **기본 동작·시계 모양**: `timer.defaultFace` (`aperture`/`flip`/`vernier`/`swiss` **4종 시각 썸네일 카드**), `timer.defaultDurationSec` (자주 쓰는 프리셋 `1분/3분/5분/10분/15분` + 직접 입력), `timer.swissStepMode` (*스위스 선택 시 또는 항상 하위 행: 1초 끊어짐 철도 모드*)
     - **화면 글꼴·제목/설명 배치**: `timer.fontId` (`mono`/`paperlogy`/`freesentation`/`system` 4종 미리보기), `timer.layoutFocus` (`balanced`/`note`/`timer`), `timer.noteAlign` (`auto`/`center`/`left`), `timer.titleScale` (`80~160%`), `timer.noteScale` (`80~180%`)
     - **소리·화면 제외**: `timer.muted` · `timer.volume` (`0~100%`), `timer.tickEnabled` → `↳ tickSound` (9종 + 미리 듣기), `timer.warningEnabled` → `↳ warningSound` (5종) · `warningLeadSec` · `warningDurationSec` (`0`="종료까지"), `timer.endEnabled` → `↳ endSound` (5종), `timer.excludeFromCapture` (스위치)
3. **클립보드 붙이기 (`PRD-클립보드-붙이기-크래시소거-고도화-디자인.md`, `3b9a94cc`)**:
   - 명칭 일관화: `화면에 고정` → **`클립보드 붙이기`(`⌥5`/`Alt+5`)**, `고정 숨기기·보이기` → **`붙인 항목 숨기기·보이기`(`⌥6`/`Alt+6`)**, `c-pin` → **`캡처 붙이기`**
   - Windows `창 항상 위`(`topmost.*`)는 별개 기능으로 완전 분리 유지, macOS에서는 `topmost` 완전 숨김
   - `pin.themeMode`, `pin.theme`, `pin.mixPool`, `pin.kindThemes`, `pin.imageFrame`은 세션 2의 최종 구현 스키마를 확인한 뒤 Phase B에서 정확히 매핑
4. **칠판 10종 & 실시간 확대 원클릭 판서 (`fd899c0`, `3bd81d9`, `f56509e`)**:
   - 칠판 10종 피커(`board.defaultTemplate` 라이트 5 : 다크 5 + `board.autoInkColor`)와 `draw.rightClickPan` + 확대 원클릭 판서 흐름을 설정 설명과 사용 설명서에 일관되게 연결

### 4.2 추가 편의 옵션 채택 후보 & 의도적 제외

| 분류 | 항목 | 근거 |
|---|---|---|
| **채택 권장** | **UI 글자 크기(`general.textScale`: `normal` / `large`)** | 사용자가 "글자 크기와 사용감 편의성"을 명시적으로 지적; 125~150% DPI 환경에서 즉시 효용 |
| **채택 권장** | **사운드 미리 듣기 버튼** (`capture.sound`, `timer.*Sound`) | 소리를 켜기 전에 설정창에서 바로 들어보고 결정할 수 있어 시행착오 감소 |
| **채택 권장** | **파일 이름 구성 요소 클릭 칩** (`+날짜`, `+시각`, `+순번`) | `{yyyy}{MM}{dd}` 문법을 외우지 않아도 초보자가 클릭만으로 규칙 편집 |
| **채택 권장** | **`settingsSearch.js` 검색 색인 100% 확장** | 새로 분리된 탭·신규 키(`output.*`, `record.*`, `timer.*`, `pin.*`) + 사용 설명서 10종 전체를 `⌘K` 검색에 편입 |
| **의도적 제외** | JPG 1~100 숫자 슬라이더, 수동 Mbps, 24fps, 웹캠·클라우드, 확대 GPU 셰이더 내부 파라미터 | 초보자에게 난해하고 오조작 위험만 큼(`PRD-캡처-녹화-화질-포맷-고도화` §5-2와 합의) |

---

## 5. 현행 사용 설명서(`HelpPage` · `HelpGuideModal`) 실측 진단 — 패널 깨짐 원인 및 콘텐츠 결핍

### 5.1 "미세하게 패널이 깨지는 듯한 효과" 3대 근본 원인

실제 코드([HelpPage.svelte](../../packages/ink-ui/src/lib/screens/HelpPage.svelte), [HelpGuideModal.svelte](../../packages/ink-ui/src/lib/components/help/HelpGuideModal.svelte), [HelpDiagram.svelte](../../packages/ink-ui/src/lib/components/help/HelpDiagram.svelte), [tokens.css](../../packages/ink-ui/src/lib/tokens.css)) 검사로 아래 3가지 CSS/렌더링 원인을 특정했다.

1. **Outset `box-shadow` 테두리의 스크롤 컨테이너 클리핑 (`HelpGuideModal.svelte:221-229`, `tokens.css:40`)**:
   - `--ink-group-ring`이 `0 0 0 1px #DDDDD8` (바깥쪽 1px 그림자)이고, `.ink-hmodal-body`가 `overflow-y: auto; padding-right: 2px;` (좌·상·하 패딩 `0px`)이다.
   - CSS `overflow-y: auto`는 `overflow-x`도 `auto`로 계산되므로, 자식인 `<HelpDiagram>`과 `.ink-hmodal-trouble-list`의 좌·상·하 **바깥쪽 1px 링이 스크롤 영역 경계에서 잘려** 모서리와 외곽선이 미세하게 깨진 것처럼 보인다.
   - **영구 수정**: 모든 패널/카드는 바깥 그림자 대신 **`border: 1px solid var(--ink-line)` + `background-clip: padding-box`**(내부 박스 기준 1px 실선)를 쓰고, 스크롤 컨테이너에 사방 안전 패딩을 확보한다.
2. **모달 `transform: translate(-50%, -50%)` 서브픽셀 블러 (`HelpGuideModal.svelte:136-140`)**:
   - 고정 `left: 50%; top: 50%; transform: translate(-50%, -50%)`은 부모 뷰포트나 모달 높이가 홀수 px일 때 `.5px` 좌표에 걸려 1px 테두리·키캡·텍스트에 서브픽셀 안티앨리어싱 번짐과 모서리 이음새 이상을 유발한다.
   - **영구 수정**: 사용 설명서 상세를 **인페이지 마스터-상세 전환(또는 상단 2열/상하 정수 격자 상세 뷰)**으로 전환해 모달 중첩·반픽셀 이동 자체를 없애고, 필요한 모달은 Flexbox/Grid 중앙 정렬(`place-items: center`)을 사용한다.
3. **카드 `box-shadow` + `:hover` 배경 전환 이음새 & 아이콘 타일 (`HelpPage.svelte:208-246`)**:
   - 카드가 `border: 0` + `box-shadow: var(--ink-group-ring)`인 상태에서 호버 시 배경만 `#EFEFEC`로 바뀌어 8px 라운드 코너 경계에 미세한 회색 틈(halo)이 보인다.
   - `background-clip: padding-box` + `border: 1px solid var(--ink-line)`으로 교체해 코너 틈새를 완전히 제거한다.

### 5.2 설명서 내용·시각 결핍 진단
- 현재 `HelpDiagram.svelte`는 텍스트 1줄짜리 아이콘 3개(`→`) 도식만 있고 **실제 앱 화면 사진이나 시각 프리뷰가 전무**하다 (`guides.js` 주석에도 "실제 화면 캡처 없이 맞춤 아이콘만으로" 명시).
- **기능 누락**: 2026-12-01 추가된 **타이머 4종(`⌥4`)**, **클립보드 붙이기 10종 디자인(`⌥5`/`⌥6`)**, **칠판 10종 템플릿 & 스마트 고대비**, **실시간 확대 중 좌클릭 즉시 판서·우클릭 복귀**, **PNG/JPG/WebP 저장 형식·1× 저장**, **F2 빠른 캡처 프리뷰 카드**가 설명서에 미반영이거나 구식 설명(흰/검은 칠판 2종만 설명 등)에 머물러 있다.
- **검색 누락**: `settingsSearch.js`에 사용 설명서 8개 중 3개만 등록되어 있다.

> Phase B에서는 3개 세션의 최종 커밋 결과를 반영하여 전체 실기능·실사진 기반 사용 설명서 및 v5 통합 설정창 PRD를 확정한다.

---

## 6. 최종 동기화 추록 (`origin/feat/foundation` `0eeaef9` 기준 · 2026-12-01 06:40 KST)

세션 1·2·3이 모두 완료되어 `origin/feat/foundation`에 푸시되었으며, 최종 구현 스키마·에셋·실기기 QA 교훈을 모두 대조 확정했다.

### 6.1 전 세션 최종 반영 내역 및 SHA

| 구분 | 세션 ID | 최종 커밋 / 상태 | 설정창 · 사용 설명서 v5 반영 요약 |
|---|---|---|---|
| **세션 1 (타이머 4종)** | `640dd1ad` | `bfc2cd5` (`origin/feat/foundation` 반영) | `timer` 전역 단축키(`⌥4`/`Alt+4`, `later: false`), 4종 페이스(`aperture`, `flip`, `vernier`, `swiss`), 4종 숫자 글꼴(`mono`, `paperlogy`, `freesentation`, `system`), 틱 9종·예고 5종·종료 5종 음원, 총 **19개 `timer.*` 설정 키**, 실물 베젤/섀시 `.webp` 6종 추출 확인. |
| **세션 2 (클립보드 붙이기)** | `3b9a94cc` | `1ad9c48` (`origin/feat/foundation` 반영) | `화면에 고정` → **`클립보드 붙이기`(`⌥5`/`Alt+5`)**, `고정 숨기기·보이기` → **`붙인 항목 숨기기·보이기`(`⌥6`/`Alt+6`)**, `c-pin` → **`캡처 붙이기`**, Windows 전용 `topmost` 완전 분리. 사용자 선택 **7종 테마 (`01·02·03·05·06·07·10`)** (`frosted-tahoe`, `obsidian-glass`, `butter-note`, `mist-slate`, `studio-window`, `sage-botanical`, `lavender-mist`) + **5개 `pin.*` 키** (`pin.themeMode`, `pin.theme`, `pin.mixPool`, `pin.kindThemes`, `pin.imageFrame`) + 실시간 미리보기 UI 확정. |
| **세션 3 (양 OS 실기기 전수 QA)** | `169afa37` | `7a75acf` · `1a94b05` · `0eeaef9` (`origin/feat/foundation` 반영) | 도메인 A~H 1~4차 macOS/Windows 실기기 전수 검증 완료. **5대 UI 계약 도출**: ① `SettingsWindow` `ResizeObserver` `requestAnimationFrame` coalescing (`D-P3-2`), ② `Row` `.ink-row-sub` 가로 잘림 방지 다줄 래핑 (`D-P3-1`), ③ `CapturePage` 파일명 입력 308px & 영문 `900×600` Segmented 비잘림 (`D-P1-5`), ④ `DrawZoomPage` WebKit `loading="lazy"` 제거 (`D-P2-8`), ⑤ `BoardPickerPanel`·`UpdateFloatingWindow` 소형 창(`560×440`, `640×420`) 겹침 방지 여백. |
| **칠판 10종 & 원클릭 확대 판서** | — | `fd899c0` / `b6c7cac` | `board.defaultTemplate` 10종(밝은 5 + 어두운 5), `board.autoInkColor`, 실물 10종 `*-thumb.webp` 썸네일 추출 확인. 실시간 확대(`⌥2`/`Alt+2`) 중 좌클릭 고정 판서·우클릭 즉시 복귀(`ZoomDraw ↔ LiveZoom`) 사용 설명서·확대 탭 반영. |
| **화질·포맷 고도화 PRD** | — | `1cb76bd` | `output.format` (`png`/`jpg`/Phase 4 `webp`), `output.quality` (`sharp`/`balanced`/`compact`, PNG 시 무손실 비활성), `output.scaleMode` (`native`/`logical1x`, OS 공통), `output.dateSubfolder`, `record.quality` (`high`/`standard`/`compact` + 분당 MB 추정), `record.maxResolution` (`original`/`1080p`/`720p`) 반영. |
| **참고 세션 4 (자동 업데이터)** | `cd371a10` | `wt/phase-1.5-updater` (Codex 재검수 대기 중) | `update.auto` 시작 + 1시간 주기, `GeneralPage` `[지금 확인]` 인라인 결과 피드백(`checkNotice`), `INTERNAL_RUNTIME_KEYS` 내보내기/가져오기 제외(향후 v5 `일반`/`정보` 탭에 이질감 없이 수용되도록 호환 설계 반영). |

### 6.2 `catalog-v1.json` 단축키 현행 확정 집계 (`0eeaef9`)
- **어디서나 (전역)**: 총 15슬롯 — **macOS 14개 / Windows 15개** (`topmost` 1개만 `windowsOnly: true`).
  - `timer` (`⌥4`/`Alt+4`), `pin` (`⌥5`/`Alt+5`), `pinToggle` (`⌥6`/`Alt+6`) 모두 `later: false`로 활성화 완료.
  - v4 이전의 `준비 중` 뱃지는 v5에서 모두 제거한다.
- **화면 안 (인앱)**: 총 52슬롯 (`captureMode` · `drawMode` · `zoomMode`).

### 6.3 실물 제품 그래픽 추출 현황 (`docs/mockups/settings-v5/assets/product/`)
- 칠판 10종 실물 썸네일 (`boards/*-thumb.webp` 10종) 및 타이머 4종 실물 베젤·섀시 (`timer/{aperture-bezel-light,aperture-bezel-dark,flap-chassis,swiss-bezel,vernier-rail-light,vernier-rail-dark}.webp`) 추출 완료 — v5 설정 시안 및 사용 설명서 실사진 에셋 제작에 직접 결합한다.
