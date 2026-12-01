# 17. 설정창 시각 위계 · 아이콘 · 문구 · 맥 감성 고도화 (v6.1 · Studio Craft)

> **기준 버전**: `v1.5.0` (`main`) · **최초 작성**: 2026-12-01 · **고도화 검수(v6.1)**: 2026-12-01  
> **선행 PRD**: [10-design-system.md](./10-design-system.md) · [14-settings-and-guide-renewal.md](./14-settings-and-guide-renewal.md)  
> **연동 계획 시안**: [v6.1 전체 시안](../mockups/settings-v6/00-all-in-one.html) · [시안 PNG 디렉터리](../mockups/settings-v6/png/)

---

## 1. 전역 감사 결과 · 현행 결함 목록 · 목표(`G1`~`G6`) · 비목표

### 1.1 현행 v1.5.0 설정창 4대 시각/UX 진단
1. **상위·중간 영역 시각 위계 부재**
   - 상단 헤더가 `<h1>` 텍스트 1줄로만 구성되어 탭 진입 시 기능의 성격·범위를 잡아주는 시각 앵커가 없다.
   - `SectionLabel` 역시 아이콘 없이 텍스트(`15px`)만 단독 배치되어 `Row` 라벨(`14px`)과 크기·무게 차이가 1px에 불과해 섹션 구분이 약하다.
2. **행(`Row`) 1줄 인라인 설명 정렬 붕괴 (`Row.svelte:193-287`)**
   - `[.ink-row-label] [.ink-row-sub] [.ink-row-control]`을 1줄 가로 배치(`display: flex`)해 라벨 길이에 따라 보조 설명 시작 `X`좌표가 매 행마다 흔들린다.
   - 우측 세그먼트 폭이 넓은 행(`완료 프리뷰 카드`, `F2 눌렀을 때`)에서는 가운데 낀 설명이 좁은 폭에서 2~3줄로 찌그러진다.
3. **문구 어미 4종 혼용 및 장문 과다**
   - `'~요'`체(`띄워요`, `내요`), `'~합니다'`체(`맞춥니다`, `키웁니다`), `'~세요'`체(`고르세요`, `켜세요`), `'~음/함'`체(`기본 저장 폴더와 같음`, `Alt 누르는 동안 끔`)가 한 화면 안에 뒤섞여 있다.
   - 구어체 장문과 빈 설명(`완료 후 동작`, `부드러움`, `처음 색`, `떨림 보정`, `테마`, `언어`, `첫 실행 안내` 등)이 공존해 스캔 속도와 정보 밀도가 불균일하다.
4. **맥 감성(macOS Studio Craft) 디테일 및 폰트 대비 미완**
   - `Paperlogy 500/600`은 탑재되어 있으나 `Paperlogy 700 Bold`가 부재하고, 풀폭 1px 구분선(`border-top`)·세그먼트 세퍼레이터 부재·스퀘어클 아이콘 부재 등으로 정밀한 macOS 시스템 설정 질감이 부족하다.

### 1.2 전역 코드베이스 감사 및 v6 초안 검수에서 추가 적발한 9대 결함·누락 사항

코드베이스(`packages/ink-ui/src/lib/`, `i18n/areas/`, 테스트·QA 스크립트)와 v6 초안 시안을 전수 대조한 결과 아래 9건이 추가 확인되었다.

| 번호 | 분류 | 근거 위치 | 발견 내용 | v6.1 설계 반영 |
|---|---|---|---|---|
| **D1** | 실앱 기능 누락 | [`ZoomPage.svelte:58, 107-118`](../../packages/ink-ui/src/lib/screens/ZoomPage.svelte#L107-L118) | v6 초안에서 `zoom.crispText` (`텍스트 선명도 보정` · `선명`/`표준` 요체 설명) 행이 누락됨 | §3.5 · `04-zoom` 시안 정식 편입 |
| **D2** | 미정의 CSS 변수 5종 & 무효 배너 테두리 | [`tokens.css`](../../packages/ink-ui/src/lib/tokens.css), [`DrawBoardPage.svelte:378`](../../packages/ink-ui/src/lib/screens/DrawBoardPage.svelte#L378), [`AboutPage.svelte:251`](../../packages/ink-ui/src/lib/screens/AboutPage.svelte#L251), [`Banner.svelte:66`](../../packages/ink-ui/src/lib/components/Banner.svelte#L66) | `--ink-t-fast`, `--ink-ease`(15개 이상 파일 사용), `--ink-r-card`(Zoom/Pin/Help/About 사용), `--ink-line-2`(DrawBoard 스워치 구분선), `--ink-font-heading`(AboutPage 오타)이 `tokens.css`에 **미정의** 상태. `Banner.svelte`가 참조하는 `--ink-group-ring`도 `tokens.css:53`에서 `none`이라 배너 테두리/그림자가 소멸됨 | Phase 0에서 `tokens.css` 3블록 복구, `AboutPage`는 `--ink-font-display` 교정, `Banner` 1px border 복구 |
| **D3** | `GeneralPage` DOM 래퍼 결함 & 우측정렬 핵 | [`GeneralPage.svelte:417-687, 962-979`](../../packages/ink-ui/src/lib/screens/GeneralPage.svelte#L417-L687) | `<Group>` 안에서 15개 `<Row>`가 `<div data-setting-id="...">`로 감싸져 있어 모든 `.ink-row-wrap`이 `:first-child`로 취급됨 → **Inset Divider(`.ink-row-wrap + .ink-row-wrap`) 전면 붕괴**. 또한 `about.diag`에만 `text-align: right` 레거시 핵이 남아 있음 | `<div data-setting-id>` 제거 후 `<Row settingId="...">` 직전달(이미 `Row.svelte:44,74` 지원), `about.diag` 핵 제거 |
| **D4** | 버튼 6종 파편화 & 단축키 탭 톤 충돌 | [`GeneralPage.svelte:839-886`](../../packages/ink-ui/src/lib/screens/GeneralPage.svelte#L839-L886), [`ShortcutsPage.svelte:460-528`](../../packages/ink-ui/src/lib/screens/ShortcutsPage.svelte#L460-L528), [`PinStyleSection.svelte:267`](../../packages/ink-ui/src/lib/components/PinStyleSection.svelte#L267), `ShortcutPresetPicker.svelte`, `Sheet.svelte` | `.ink-btn`, `.ink-sec-btn`, `.ink-pdf-btn`, `.ink-preset-btn`, `.ink-danger-btn`, `.ink-sheet-btn` 6종이 각기 다른 높이(24/26/28/30px)·배경 사용. `ShortcutsPage`의 `.ink-scope-tab[data-state='active']`만 검은 반전 알약(`--ink-invert`)을 써 다른 `Segmented`(화이트 상승 알약)와 충돌 | 단일 `.ink-btn` 5변형 체계 통합 + `ShortcutsPage` 스코프 탭을 `Segmented` 문법으로 통일 |
| **D5** | 모달 0.5px 서브픽셀 블러 | [`Sheet.svelte:115-123`](../../packages/ink-ui/src/lib/components/Sheet.svelte#L115-L123), `ConflictHowtoModal.svelte:89` | `top: 50%; left: 50%; transform: translate(-50%, -50%)` 사용으로 홀수 뷰포트 높이에서 모달 경계가 0.5px 흐려짐 | CSS Grid 중앙 래퍼(`inset: 0; display: grid; place-items: center;`) 전환 |
| **D6** | 한글+모노스페이스 혼합 버그 | [`StoragePage.svelte:249-250`](../../packages/ink-ui/src/lib/screens/StoragePage.svelte#L249-L250), [`GeneralPage.svelte:582, 672-673`](../../packages/ink-ui/src/lib/screens/GeneralPage.svelte#L582) | `저장 예시: Shookshok_...`, `설치 · C:\...`, `v1.5.0 · Microsoft Store...` 전체에 `subMono={true}`를 적용해 한글까지 모노 폴백 자간으로 벌어짐 | `Row.svelte`에 `subLead` + `subCode` 구조화 prop 도입(한글 `Freesentation`, 경로·예시만 `IBM Plex Mono`) |
| **D7** | 폰트·테스트·i18n 숨은 결합 | [`manifest.json`](../../packages/ink-ui/src/lib/fonts/manifest.json), [`fontCoverage.test.js`](../../packages/ink-ui/src/lib/fonts/fontCoverage.test.js), `osWords.test.js`, `check-contrast.mjs`, `icons.test.js`, `settingsSearch.js` | ① `fontCoverage.test.js`가 `files.length === 5`, `totalBytes <= 1 MiB`(현재 `642,152 B`), `emptyHangulCount === 0` 강제(raw `vibecoding/fonts/Paperlogy-7Bold.woff2`는 빈 한글 글리프 8,392개 포함 + 현 Win Python에 `fontTools` 미설치). ② v6 초안의 `general.checkup.micOff`에 `'시스템 설정'`이 기본 키로 들어가 `osWords.test.js` 위반 위험. ③ `check-contrast.mjs`의 `parseColor()`는 `linear-gradient()` 파싱 불가 + `[data-theme='dark']`/`prefers-color-scheme: dark` 100% 미러링 필수. ④ `icons.test.js`는 `ICON_NAMES` 모든 항목의 `labelKey`가 `icon.{ko,en}.json`에 존재해야 통과. ⑤ `settingsSearch.js`·`meta.{ko,en}.json`·`settingsMeta.test.js` 라벨 동기화 필요 | Option A/B 폰트 전략, OS 분기표, 단색 쌍 토큰, 검색 구키워드 보존, `icon.{ko,en}.json`·`Lucide Icons (ISC)` 고지까지 Phase별 명문화 |
| **D8** | v6 초안 시안 자체 결함 4건 | [`shared.js`](../mockups/settings-v6/shared.js), [`shared.css`](../mockups/settings-v6/shared.css) | ① `07-storage` `저장 예시:` 모노 벌어짐 + `직접 규칙 쓰기` 토글 누락. ② `08-shortcuts` 그룹 접기 화살표(`▾`) 및 `기본값` 버튼 누락. ③ `09-general` 라벨 옆 초록 점 + 우측 `준비됨` 알약 **이중 표시** + `단축키 포함` 체크박스 누락. ④ 설명 내 단축키 표기(`Alt F1`, `Ctrl+휠` 등) 인라인 `<kbd>` 부재 | v6.1 시안에서 4건 모두 수정·재렌더링 검증 완료 |
| **D9** | 하단 2탭 톤 편차 & 데드 코드 | [`HelpPage.svelte`](../../packages/ink-ui/src/lib/screens/HelpPage.svelte), [`AboutPage.svelte`](../../packages/ink-ui/src/lib/screens/AboutPage.svelte), `DrawZoomPage.svelte` | `HelpPage`/`AboutPage` 헤더·섹션 아이콘이 미적용되면 창 전체 톤이 분리됨. 또한 레거시 `DrawZoomPage.svelte`는 참조 0건의 데드 파일로 남아 있음 | Phase 5에서 `HelpPage`/`AboutPage` 조화, `DrawZoomPage.svelte` 정리 검토 |

### 1.3 목표 (`G1`~`G6`) 및 비목표

- **`G1` (3단계 시각 위계 확립)**: `PageHeader`(38×38 스퀘어클 타일 + `Paperlogy` 제목 + 함/음체 1줄 부제 + 동적 키캡/액션 + 스크롤 감지 하단 헤어라인) → `SectionLabel`(14px Lucide 라인 아이콘 + 13px SemiBold 제목 + 모노 태그) → `Row`(2단 좌측 `X = 16px` 일직선 정렬 + Inset Divider + 수직 2px 인덴트 바).
- **`G2` (AI Slop 0% 정밀 아이콘 체계)**: 기존 커스텀 모드 아이콘 6종 + UI 아이콘을 계승하고 Lucide(ISC, 24×24 격자·광학 획 보정 `14px→1.85 / 16px→1.75 / 19px→1.65 / 20px+→1.60`) 정품 패스 **28종**을 `icons.js`에 통합 편입한다. 이모지·무지개 타일·스파클 장식 전면 금지.
- **`G3` (전 탭 + 보조 영역 100% 함/음체 문구 & `osWords` 무결성)**: 기능 6탭 + 공통 3탭 + 검색/진단/시트/F키 안내/업데이트 보조 문구까지 함/음체로 통일(`~해요/돼요/아요/어요/예요/합니다/습니다/세요` 0건), `base` vs `~mac` vs `~win` 분기로 `osWords.test.js` 100% 통과, `settingsSearch` 구키워드 하위호환 유지.
- **`G4` (macOS Studio Craft 표면 · 타이포 · 컨트롤 정밀화)**: 깨진 CSS 변수 5종 복구 + 신규 표면/스페큘러/인셋 구분선/인라인 `<kbd>`/통합 `.ink-btn`/커스텀 range & select/Grid 중앙 모달 적용.
- **`G5` (전체 창 톤 조화)**: 하단 `사용 설명서(10)`·`정보(11)`에도 `PageHeader`와 섹션 아이콘을 연동하고 `AboutPage` 오픈소스 고지에 `Lucide Icons (ISC)`를 추가한다.
- **`G6` (기존 품질·접근성·반응형 QA 100% 계승)**: `contrast.test.js`, `hardcodedColors.test.js`, `buttons.test.js`, `fontCoverage.test.js`, `icons.test.js`, `core.test.js`, `osWords.test.js`, `qa-settings-responsive.mjs`(9뷰포트 × 11탭) 전수 통과 및 주황 잉크 예산(화면당 ≤ 3곳) 준수.

**비목표**:
- 백엔드 설정 스키마(`settings.rs`) 신규 키 추가나 IA(11개 사이드바 메뉴 구조) 변경은 하지 않는다.
- `사용 설명서` 가이드 9종 본문 콘텐츠 개편이나 타이머/오버레이 윈도우 리디자인은 범위 외로 둔다.

---

## 2. 심미성 고도화 세부 설계 (v6.1 · Studio Craft)

### 2.1 타이포그래피 & 폰트 조달 전략 (`ClearType` 정수 스케일 보존)

기존 `tokens.css`의 5단계 정수 스케일(`12/13/14/15/22px`)은 Windows ClearType 힌팅, 트레이·타이머 공유 토큰 및 `"보통 (14px)"` 사용자 약속과 결합되어 있으므로 **전역 스케일은 보존**하고, `SectionLabel` 2단계 위계를 위한 의미 토큰 `--ink-fs-section`을 신설한다.

| 역할 | 토큰 | 폰트 패밀리 | Weight | 크기 (`normal` / `large`) | 자간 / 줄높이 | 비고 |
|---|---|---|---|---|---|---|
| **페이지 제목** | `--ink-fs-lg` | `Paperlogy` | **700 Bold** *(B: 600)* | `22px` / `24px` | `-0.025em` / `1.20` | Option A/B 전략 참조 |
| **브랜드명 · 히어로명** | `13.5px` / `--ink-fs-md` | `Paperlogy` | 600 SemiBold | `13.5px` / `15px` | `-0.015em` / `1.25` | `Paperlogy-6SemiBold.woff2` (`AboutPage` 오타 수정) |
| **섹션 제목** *(신설)* | `--ink-fs-section` | `Freesentation` | 600 SemiBold | `13px` / `15px` | `-0.006em` / `1.30` | `14px` Lucide 아이콘과 짝 |
| **행 라벨 · 사이드바** | `--ink-fs-base` | `Freesentation` | 500 Medium | `14px` / `16px` | `-0.004em` / `1.38` | `일반` `"보통 (14px)"` 계약 유지 |
| **행 설명 · 헤더 부제** | `--ink-fs-sm` | `Freesentation` | 400 Regular | `13px` / `15px` | `-0.003em` / `1.44` | 2단 좌측 `X=16px` 스택 |
| **보조 칩 · 세그 · 버튼** | `--ink-fs-xs` | `Freesentation` | 500 Medium | `12px` / `14px` | `-0.002em` / `1.35` | 배지·인풋·셀렉트 |
| **키캡 · 경로 · 모노 코드** | `11~12px` | `IBM Plex Mono` | 400 · 500 · 600 | `11~12px` | `tabular-nums` | 한글은 `Freesentation` 분리 |

#### `Paperlogy-7Bold.woff2` 조달 2트랙 전략 (`fontCoverage.test.js` 결합 해소)
> **사전 조사 사실**: `c:\Users\User\Desktop\vibecoding\fonts\Paperlogy-7Bold.woff2`(165KB) 원본에는 `emptyHangulCount` 검증에 걸리는 빈 한글 글리프가 포함되어 있으며, 현 Windows 환경의 Python에는 `fontTools`가 미설치 상태다. 또한 [`fontCoverage.test.js:16-17`](../../packages/ink-ui/src/lib/fonts/fontCoverage.test.js#L16-L17)은 `files.length === 5`와 `totalBytes <= 1 MiB`(현재 `642,152 B`)를 검증한다.

- **Option A (1순위 — 700 Bold 서브셋 편입)**:
  - `uvx --from fonttools[woff] pyftsubset` 또는 macOS dev 환경의 `pyftsubset`으로 [`manifest.json`](../../packages/ink-ui/src/lib/fonts/manifest.json#L60)의 `Paperlogy` 동일 2,480 코드포인트(빈 한글 `큑`, `뷁` 제외)만 서브셋하여 `packages/ink-ui/src/lib/fonts/Paperlogy-7Bold.woff2`(~112 KB, 합계 ~754 KB ≤ 1 MiB)로 저장한다.
  - `fonts.css`에 `@font-face { font-family: 'Paperlogy'; font-weight: 700; ... }` 등록(동일 메트릭 보정 `size-adjust: 97.2%; ascent-override: 100.89%; descent-override: 22.57%;`), `manifest.json` 항목 추가 및 `fontCoverage.test.js` 파일 수 조건을 `5 → 6`으로 갱신한다.
- **Option B (폴백 — 서브셋 도구 미가용 시 무블로커 진행)**:
  - `Paperlogy-6SemiBold.woff2` (`font-weight: 600; letter-spacing: -0.025em`)을 `.ink-page-title`에 그대로 적용하여 번들 증가 0B·테스트 변경 0건으로 출시하고, 이후 서브셋 환경 확보 시 700 Bold로 즉시 승격한다.

### 2.2 아이콘 아키텍처 & 전체 매핑표 (기존 18종 재사용 + Lucide 28종 편입)

- **원칙**: `icons.js` + `Icon.svelte` 단일 SVG 파이프라인(`24×24` viewBox, `stroke-linecap="round"`, `stroke-linejoin="round"`, 광학 획 보정 `<=14px→1.85`, `<=16px→1.75`, `>16px→1.65`)으로 통합한다. `lucide-svelte` 개별 패키지 분리 대신 `icons.js` 내 **Lucide ISC 정품 패스 28종** 편입으로 기존 커스텀 모드 6종과 획 굵기·안티앨리어싱을 100% 일치시킨다.
- **필수 계약 (`icons.test.js` · 오픈소스 고지)**:
  1. `ICON_NAMES`에 추가하는 28종 모두에 `labelKey: 'icon.<name>'`을 부여하고 [`icon.ko.json`](../../packages/ink-ui/src/lib/i18n/areas/icon.ko.json) 및 `icon.en.json`에 동일 키를 등록한다.
  2. [`about.ko.json`](../../packages/ink-ui/src/lib/i18n/areas/about.ko.json) (`about.opensource.iconsSub`, `about.ossLibs`) 및 `settings.info.opensourceList`에 `Lucide Icons (ISC)` 라이선스 고지를 반영한다.

#### 전체 11개 탭 헤더 · 섹션 · UI 아이콘 매핑표

| 탭 | 헤더 아이콘 (38×38 타일 · 19px) | 섹션 / 그룹 / UI | 아이콘 (`icons.js`) | 상태 (기존/신규 Lucide) | `labelKey` |
|---|---|---|---|---|---|
| **01 화면 캡처** | `region` (커스텀 모드) | 캡처 결과 · 알림 | `image` | 신규 Lucide | `icon.image` |
| | | 빠른 캡처 `[F2]` | `zap` | 신규 Lucide | `icon.zap` |
| | | 자동 영역 인식 | `scan-search` | 신규 Lucide | `icon.scanSearch` |
| **02 화면 녹화** | `record` (커스텀 모드) | 영상 · 화질 | `film` | 신규 Lucide | `icon.film` |
| | | 오디오 · 마이크 | `mic` | 기존 | `icon.mic` |
| **03 그리기·칠판** | `draw` (커스텀 모드) | 펜 기본 | `pen-tool` | 신규 Lucide | `icon.penTool` |
| | | 보정 · 동작 | `sliders-horizontal` | 신규 Lucide | `icon.slidersHorizontal` |
| | | 칠판 템플릿 | `presentation` | 신규 Lucide | `icon.presentation` |
| **04 화면 확대** | `zoom` (커스텀 모드) | 확대 배율 · 이동 | `zoom-in` | 신규 Lucide | `icon.zoomIn` |
| | | 커서 강조 · 표시 | `mouse-pointer-2` | 신규 Lucide | `icon.mousePointer` |
| | | 원클릭 판서 콜아웃 | `compass` | 신규 Lucide | `icon.compass` |
| **05 클립보드 붙이기** | `pin` (기존) | 노트 디자인 | `palette` | 신규 Lucide | `icon.palette` |
| | | 창 항상 위 `[WINDOWS]` | `pin` | 기존 | `icon.pin` |
| **06 타이머** | `timer` (커스텀 모드) | 시계 디자인 · 기본 시간 | `clock` | 신규 Lucide | `icon.clock` |
| | | 글꼴 · 화면 배치 | `type` | 신규 Lucide | `icon.type` |
| | | 소리 · 알림 | `volume-2` | 신규 Lucide | `icon.volume` |
| **07 파일·저장** | `folder` (기존) | 저장 위치 · 파일 이름 | `folder-open` | 신규 Lucide | `icon.folderOpen` |
| | | 이미지 형식 · 화질 | `file-image` | 신규 Lucide | `icon.fileImage` |
| | | 최근 영역 기록 | `history` | 신규 Lucide | `icon.history` |
| **08 단축키** | `shortcuts` (기존) | 추천 묶음 | `layout-grid` | 신규 Lucide | `icon.layoutGrid` |
| | | 전역: 찍기·녹화 / 화면 도구 / 빠른 동작 | `camera` / `pen-tool` / `zap` | 신규 Lucide | `icon.camera` 등 |
| | | 화면 안: 찍은 뒤 / 그리는 중 / 확대 중 | `crop` / `pencil` / `zoom-in` | 신규 Lucide | `icon.crop` / `icon.pencil` |
| **09 일반** | `settings` (기존) | 권한 · 상태 점검 | `shield-check` | 기존 | `icon.shieldCheck` |
| | | 화면 · 언어 | `sun-moon` | 신규 Lucide | `icon.sunMoon` |
| | | 시작 · 안내 | `power` | 신규 Lucide | `icon.power` |
| | | 데이터 · 기록 | `database` | 신규 Lucide | `icon.database` |
| | | 업데이트 | `refresh-cw` | 신규 Lucide | `icon.refreshCw` |
| **10 사용 설명서** *(P5)* | `help-circle` (기존) | 기본 익히기 / 문제 해결 | `book-open` / `shield-check` | 신규 Lucide / 기존 | `icon.bookOpen` |
| **11 정보** *(P5)* | `info` (기존) | 앱 / 개인정보·연결 / 오픈소스 | `info` / `lock` / `file-text` | 기존 / 기존 / 신규 Lucide | `icon.fileText` |
| **공통 컨트롤** | — | 셀렉트 / 아코디언 / 접기 화살표 | `chevron-down` | 신규 Lucide | `icon.chevronDown` |

### 2.3 컴포넌트별 Micro-Craft 명세 (12항목)

1. **`PageHeader.svelte` (신규)**:
   - 구성: `[38×38 스퀘어클 타일(icon, 19px, radius 10px)]` + `[<h1>(22px Paperlogy) + <p>(13px 부제)]` + `[우측 actions 스니펫]`.
   - 모든 `<header class="ink-page-head">`와 내부 타이틀 스택에 `data-tauri-drag-region`을 부여해 창 드래그 UX를 유지한다.
   - Windows `.ink-win-controls` 충돌 회피: 상단 패딩 `38px`(Win) / `24px`(Mac) 유지(좁은 창에서 우측 액션이 `.ink-win-controls`와 겹치지 않도록 `max-width` · `flex-wrap: wrap` 처리).
   - **스크롤 연동 헤어라인**: `.ink-page-body`의 `scrollTop > 4`일 때 `.ink-page-head[data-scrolled='true']`에 `box-shadow: var(--ink-header-scroll-shadow)`를 적용해 스크롤 중 깊이감을 준다.
   - **동적 단축키 키캡**: `CapturePage` (`F1`, `F2`), `RecordingPage` (`record`), `DrawBoardPage` (`draw`), `ZoomPage` (`zoom`), `PinPage` (`pin`, `pinToggle`) 헤더 우측 키캡은 하드코딩 없이 `shortcuts` 상태에서 동적으로 읽어 `<Keycap>`으로 렌더링한다(`osWords.test.js` 준수 + 사용자 커스텀 키 반영).
2. **`SectionLabel.svelte` (확장)**:
   - `icon?: string` prop 추가. `<Icon name={icon} size={14} accent={false} />` + `13px SemiBold` 제목 + 선택적 모노 태그(`F2`, `WINDOWS`) + 우측 슬롯(`right` 스니펫).
   - 간격 리듬: 상단 `22px`(첫 섹션 `2px`), 하단 `8px`, 좌우 `2px`.
3. **`ShortcutsPage` 접기 가능 그룹 헤더**:
   - 구조: `[13px chevron-down (접힘 시 -90deg 회전)]` + `[14px Lucide 아이콘]` + `[13px SemiBold 제목]` + `[모노 개수 카운트]` … `[우측 .ink-btn.is-ghost.is-sm 기본값 버튼]`.
4. **`Row.svelte` (2단 좌측 정렬 + Inset Divider + 혼합 모노 분리 + 인라인 키캡)**:
   - **2단 수직 적층**: `.ink-row-body` (`flex: 1 1 0%; min-width: 0; display: flex; flex-direction: column; gap: 2px;`) 안에 `.ink-row-title-line`과 `.ink-row-sub`를 배치해 모든 설명의 시작점을 좌측 **`X = 16px`에 100% 고정 정렬**한다.
   - **Inset Divider**: 기존 `.ink-row-wrap { border-top: 1px solid var(--ink-hair) }` 대신 `.ink-row-wrap + .ink-row-wrap::before { left: 16px; right: 16px; height: 1px; background: var(--ink-row-divider); }`를 적용한다.
   - **`subItem` 수직 가이드 바**: `└` 텍스트 접두사(`Row.svelte:461-467`)를 폐지하고, 좌측 `17px`에 `2px` 수직 라인(`var(--ink-line-strong)`)을 그리며 `padding-left: 30px` 인덴트 적용.
   - **한글+모노 분리 (`subLead` / `subCode` prop 또는 `subContent` 스니펫)**:
     - `StoragePage`(`저장 예시: ` + `Shookshok_20261201_001.png`), `GeneralPage`(`설치 · ` + `C:\...`, `v1.5.0 · ` + `최신 버전 사용 중임`)에서 한글 접두사는 `Freesentation` 본문 서체로, 경로·버전·파일명만 `.ink-sub-code`(`IBM Plex Mono`)로 렌더링한다.
   - **인라인 단축키 `<kbd class="ink-inline-kbd">`**:
     - 문구 안 단축키(`{key}`, `{shortcut}`, `Shift+휠`, `B` 등)는 경량 파서/스니펫으로 `<kbd class="ink-inline-kbd">` 칩 처리(`height: 18px; padding: 0 5px; border-radius: 4px; font-size: 11px;`)해 줄높이를 해치지 않고 즉시 식별되게 한다.
   - **`ShortcutsPage` 컴팩트 행 & `hoverSub` 보존**:
     - `clickable && !sub && !recording`인 단축키 행은 불필요한 빈 2번째 줄 공간을 예약하지 않고 `min-height: 44px; padding: 9px 16px;`로 컴팩트하게 유지한다. `hoverSub`는 레이아웃 시프트 없는 오버레이/트레일링 또는 녹화 중 힌트로 전환한다.
   - `@container ink-row (max-width: 430px)`의 레거시 `.ink-row-sub { max-width: 45%; }` 규칙을 삭제해 2단 스택이 좁은 창에서도 100% 너비를 쓰도록 한다.
5. **단일 상태 배지 문법 (`GeneralPage` 점검)**:
   - 기존 라벨 옆 작은 점(`status` dot) + 우측 `준비됨` 알약의 **이중 표시를 폐지**한다.
   - 우측 컨트롤 앞 단일 의미 알약(`.ink-status-pill.is-ok` / `.is-attn`) 내부에 `7px` 점 + 상태 라벨(`준비됨`, `활성됨`, `정상`, `확인 필요`)을 통합하고, `status` dot은 단축키 충돌 행처럼 알약이 없는 특수 행에만 제한한다.
6. **통합 버튼 시스템 (`.ink-btn`)**:
   - [`GeneralPage.svelte`](../../packages/ink-ui/src/lib/screens/GeneralPage.svelte#L839-L886), `PinStyleSection.svelte`, [`ShortcutsPage.svelte`](../../packages/ink-ui/src/lib/screens/ShortcutsPage.svelte#L460-L486), `ShortcutPresetPicker.svelte`, [`Sheet.svelte`](../../packages/ink-ui/src/lib/components/Sheet.svelte#L174-L209)의 6개 파편 버튼 클래스를 `tokens.css`(또는 `buttons.css`) 전역 `.ink-btn` 5변형으로 통합한다:
     - 기본(`.ink-btn`): `height: 28px; padding: 0 11px; border-radius: 7.5px; border: 1px solid var(--ink-btn-border); background: var(--ink-btn-bg); box-shadow: var(--ink-btn-shadow);`
     - 강조(`.is-primary`): `--ink-invert` / `--ink-on-invert` (`타이머 열기`, 시트 확인 등)
     - 위험(`.is-danger`): `--ink-danger-soft` + 28% border → 호버 시 `--ink-danger` 반전 (`모두 처음으로`)
     - 고스트(`.is-ghost`): 투명 배경 → 호버 시 `--ink-hover` (`기본값`, `직접 규칙 쓰기`)
     - 소형(`.is-sm`): `height: 24px; padding: 0 9px; font-size: 11.5px;`
7. **`Segmented.svelte` & `ShortcutsPage` 스코프 탭 통일**:
   - 비활성 옵션 사이 `1px × 12px` 세퍼레이터(`var(--ink-seg-sep)`) 배치, 활성 옵션 양옆 세퍼레이터 자동 숨김.
   - `ShortcutsPage.svelte:515-528`의 검은 반전 활성 탭(`--ink-invert`)을 제거하고 `--ink-seg-active-bg` / `--ink-seg-active-shadow` 상승 알약으로 통일한다.
8. **커스텀 macOS Range Slider & Select**:
   - `<input type="range" class="ink-range">`: `appearance: none; height: 4px; border-radius: 999px; background: var(--ink-line-strong);` + `16px × 16px` 화이트 썸(`border: 1px solid var(--ink-btn-border); box-shadow: var(--ink-shadow-slider-thumb);`).
   - `<select class="ink-select">`: `appearance: none; padding-right: 26px;` + 우측 8px 위치에 13px Lucide `chevron-down` 래퍼(`.ink-select-wrap`).
9. **피커 그리드 하단 Inset Divider 통일**:
   - `DrawBoardPage` 칠판 10종 박스, `ZoomPage` 커서 5종 그리드, `PinStyleSection` 테마 7종 그리드, `TimerPage` 시계 4종 그리드의 하단 구분선(`border-bottom: 1px solid var(--ink-line)`)을 좌우 `16px` 인셋 가상선(`var(--ink-row-divider)`)으로 통일한다.
10. **`Banner.svelte` 테두리 복구**:
    - 무효화된 `box-shadow: var(--ink-group-ring)` (`none`)을 `border: 1px solid var(--ink-card-border); box-shadow: var(--ink-card-shadow), var(--ink-card-sheen);`로 복구하고 `kind="conflict"|"problem"`일 때 은은한 semantic 보더 틴트를 부여한다.
11. **모달 서브픽셀 블러 제거 (`Sheet.svelte`, `ConflictHowtoModal.svelte`)**:
    - `position: fixed; left: 50%; top: 50%; transform: translate(-50%, -50%)`를 제거하고, DialogOverlay 위에 `.ink-dialog-wrap { position: fixed; inset: 0; display: grid; place-items: center; padding: 14px; pointer-events: none; }`를 두어 정수 좌표 중앙 정렬한다.
    - 모달 제목에 `font-family: var(--ink-font-display); font-weight: 600;`를 적용하고 푸터 버튼은 `.ink-btn`으로 통일한다.
12. **사이드바 마이크로 폴리시 (`SettingsWindow.svelte`)**:
    - 브랜드 옆 `1.5.0` 버전 캡슐 모노 배지화, 검색창 `Ctrl+K` / `⌘K` 우측 힌트 정렬, 활성 메뉴 카드화(`--ink-nav-on-bg` + `--ink-nav-on-shadow`), 모든 호버/액티브에 복구된 `--ink-t-fast` · `--ink-ease` 트랜지션 적용.

### 2.4 복구 및 신규 디자인 토큰 전체 표 (`tokens.css` 3블록 동기화 + `check-contrast.mjs`)

> **중요 규칙 (`contrast.test.js` & 다크 모드 동기화)**:
> 1. `check-contrast.mjs`의 `parseColor()`는 `linear-gradient(...)`를 파싱하지 못하므로 그라데이션 표면마다 **단색 대비 검사용 토큰**(`--ink-tile-solid`, `--ink-btn-sec-bg`)을 반드시 병행 선언한다.
> 2. `:root/[data-theme='light']`, `[data-theme='dark']`, `@media (prefers-color-scheme: dark) { :root:not([data-theme='light']) }` **3개 블록에 100% 동일 키·값**을 기록한다.

| 분류 | 토큰명 | 라이트 값 | 다크 값 | 용도 |
|---|---|---|---|---|
| **복구** | `--ink-t-fast` | `120ms` | `120ms` | 15+ Svelte 파일의 마이크로 호버/전환 복구 |
| **복구** | `--ink-t-base` | `180ms` | `180ms` | 아코디언/시트 전환 |
| **복구** | `--ink-ease` | `cubic-bezier(0.22, 1, 0.36, 1)` | `cubic-bezier(0.22, 1, 0.36, 1)` | macOS 감속 이징 복구 |
| **복구** | `--ink-r-card` | `12px` | `12px` | `Zoom`/`Pin`/`Help`/`About` 카드 모서리 복구 |
| **복구** | `--ink-line-2` | `#CECEC6` | `#424552` | `DrawBoard` 색상 스워치 세퍼레이터 복구 |
| **개선** | `--ink-card-sheen` | `inset 0 1px 0 rgba(255,255,255,0.8)` | `inset 0 1px 0 rgba(255,255,255,0.045)` | 라이트 모드 카드 상단 1px 스페큘러 활성화 |
| **신규** | `--ink-fs-section` | `calc(13px + var(--ink-font-bump))` | `calc(13px + var(--ink-font-bump))` | `SectionLabel` 2단계 위계 크기 |
| **신규** | `--ink-tile-bg` | `linear-gradient(180deg, #FFFFFF 0%, #F3F3EE 100%)` | `linear-gradient(180deg, #2E3039 0%, #24262D 100%)` | `PageHeader` 38×38 스퀘어클 타일 |
| **신규** | `--ink-tile-solid` | `#F9F9F7` | `#292B33` | `check-contrast.mjs`용 단색 대응 토큰 |
| **신규** | `--ink-tile-border` | `rgba(15, 23, 42, 0.10)` | `rgba(255, 255, 255, 0.11)` | 헤더 아이콘 타일 경계 |
| **신규** | `--ink-tile-shadow` | `inset 0 1px 0 #FFFFFF, 0 1px 3px rgba(15,23,42,0.06)` | `inset 0 1px 0 rgba(255,255,255,0.09), 0 2px 6px rgba(0,0,0,0.32)` | 스퀘어클 입체감 |
| **신규** | `--ink-header-hair` | `rgba(15, 23, 42, 0.07)` | `rgba(255, 255, 255, 0.075)` | `PageHeader` 하단 구분선 |
| **신규** | `--ink-header-scroll-shadow` | `0 4px 12px -4px rgba(15,23,42,0.08)` | `0 6px 16px -4px rgba(0,0,0,0.38)` | 스크롤 중 헤더 하단 분리감 |
| **신규** | `--ink-row-divider` | `rgba(15, 23, 42, 0.065)` | `rgba(255, 255, 255, 0.07)` | `Group` 내 Inset Divider |
| **신규** | `--ink-seg-sep` | `rgba(15, 23, 42, 0.12)` | `rgba(255, 255, 255, 0.12)` | `Segmented` 비활성 항목 세퍼레이터 |
| **신규** | `--ink-btn-bg` | `linear-gradient(180deg, #FFFFFF 0%, #F8F8F5 100%)` | `linear-gradient(180deg, #30323B 0%, #292B33 100%)` | 통합 `.ink-btn` 기본 표면 (`sec-bg` 단색 유지) |
| **신규** | `--ink-btn-shadow` | `0 1px 1.5px rgba(15,23,42,0.045), inset 0 1px 0 #FFFFFF` | `inset 0 1px 0 rgba(255,255,255,0.07)` | macOS 푸시 버튼 질감 |
| **신규** | `--ink-inline-kbd-bg` | `#F4F4EF` | `#2E3037` | 설명 문구 내 인라인 `<kbd>` 배경 |
| **신규** | `--ink-inline-kbd-border` | `#D4D4CC` | `#40434F` | 인라인 `<kbd>` 1px 경계 |

- **`check-contrast.mjs` 추가 검증 페어**: `--ink-text` on `--ink-tile-solid`, `--ink-accent-icon` on `--ink-tile-solid`, `--ink-text-2` on `--ink-window-bg`(섹션 제목), `--ink-ok` on `--ink-ok-soft`(상태 알약).

---

## 3. 전 탭 100% 함/음체 문구 정제 · OS 중립 · 영문 동기화 명세

### 3.1 문구 정제 5대 원칙
1. **어미 100% 단일화 (`함/음/됨`체 및 간결한 명사구)**: 모든 부제, 행 설명, 콜아웃, 점검 요약, F키 안내, 배너, 시트 설명, 에러/업데이트 결과에서 `~해요`, `~돼요`, `~아요`, `~어요`, `~예요`, `~합니다`, `~습니다`, `~세요`, `~할게요`, `~까요`를 **0건**으로 제거한다(단, 질문형 다이얼로그 제목 `...되돌릴까요?` 등 시트 질문 제목은 `...되돌릴지 확인함` 또는 `모든 설정을 초기화함`으로, 오류는 `...필요함`/`...불가함`으로 통일).
2. **길이 제한**: 행 설명은 가능한 **1줄 ≤ 34자(한글 기준)**로 정제해 2줄 줄바꿈 피로를 최소화한다.
3. **라벨 자명화**: `Enter · 더블클릭 하면` → `확정 시 기본 동작`, `부드러움` → `프레임 속도`, `나갈 때 보관` → `종료 시 필기 유지`, `Esc 키` → `Esc 키 동작`.
4. **설명 공백 해소**: 설명이 없던 행(`확정 시 기본 동작`, `완료 후 동작`, `프레임 속도`, `기본 색상`, `손떨림 보정`, `직선 자동 보정`, `Esc 키 동작`, `테마`, `언어`, `첫 실행 안내`, `설정 백업 · 복원`, `타이머` 글꼴/소리 행)에 1줄 함/음체 설명을 일관 배치한다.
5. **검색 하위호환**: `settingsSearch.js`의 `titleKo`/`titleEn`은 새 라벨로 갱신하되, 기존 표현(`Enter`, `더블클릭`, `찰칵`, `부드러움`, `떨림`, `시작 프로그램` 등)을 `keywords` 배열에 반드시 남겨 기존 사용자 검색이 깨지지 않게 한다.

---

### 3.2 `osWords.test.js` 100% 통과용 `base` / `~mac` / `~win` 분리 매트릭스

> **`osWords.test.js` 핵심 규칙**: `~mac` / `~win` 접미사가 **없는 기본 키**와 `.svelte`/`.js` 코드 안에는 `Ctrl`, `Alt`, `Win`, `⌘`, `⌥`, `⇧`, `⌃`, `작업 표시줄`, `메뉴 막대`, `탐색기`, `Finder`, `시스템 설정`, `Windows` 등 OS 특화 단어가 1건도 들어가면 안 된다.

| i18n 키 | `base` (OS 중립 · 테스트 통과용) | `~mac` | `~win` |
|---|---|---|---|
| `page.capture.quickModeSub.screen` | `여백 없이 커서 화면 전체를 즉시 캡처함` | `메뉴 막대 포함 커서 화면 전체를 즉시 캡처함` | `작업 표시줄 포함 커서 화면 전체를 즉시 캡처함` |
| `page.capture.magnetSub` | `보조 키를 누르는 동안 경계 흡착을 해제함` | `화면·창 경계에 자동 흡착 · ⌥ 누르는 동안 해제함` | `화면·창 경계에 자동 흡착 · Alt 누르는 동안 해제함` |
| `page.draw.widthSub` | `판서 중 보조 키+휠로 실시간 조절함` | `판서 중 ⌘+휠로 실시간 조절함` | `판서 중 Ctrl+휠로 실시간 조절함` |
| `general.startup.autostartSub` | `로그인 시 백그라운드에서 조용히 시작함` | `로그인 시 메뉴 막대에서 조용히 시작함` | `로그인 시 작업 표시줄 트레이에서 조용히 시작함` |
| `general.checkup.micOff` | `꺼짐 · 기기 설정에서 마이크 허용 필요함` *(v6 초안 버그 교정!)* | `꺼짐 · 시스템 설정 › 마이크에서 Shookshok 허용 필요함` | `꺼짐 · Windows 설정 › 개인 정보 › 마이크에서 허용 필요함` |
| `timer.excludeHint` | `캡처와 화면 녹화에서 이 창을 제외함` | `자체 캡처·녹화에서 제외함 (외부 화면 공유 제외 가능)` | `Windows 캡처·녹화 보호를 이 창에 적용함` |
| `fkey.banner.macMedia` | `표준 기능 키가 꺼져 있어 fn 없이 동작하지 않을 수 있음` | `표준 기능 키 꺼짐 · 시스템 설정에서 켜거나 동작 확인 필요함` | — |
| `fkey.guide.macSettings` | `키보드 설정 › 기능 키에서 표준 기능 키 사용 활성화함` | `시스템 설정 › 키보드 단축키 › 기능 키에서 표준 기능 키 켜기` | — |

---

### 3.3 탭 01~06 (기능 영역) 상세 Before → After

#### 01 화면 캡처 (`CapturePage.svelte` · `page.capture.*`)
- **신규 헤더 부제 (`page.capture.headerSub`)**: `영역·빠른 캡처 동작과 자동 경계 인식을 설정함`
- **섹션**: `캡처 결과 · 알림` (`image`) / `빠른 캡처` + `F2` (`zap`) / `자동 영역 인식` (`scan-search`)

| 키 (`page.capture.*`) | 기존 (Before) | v6.1 정제안 (After) | English (`en` 동기화) |
|---|---|---|---|
| `result` | `Enter · 더블클릭 하면` / *(없음)* | **확정 시 기본 동작** / `영역 확정 후 Enter·더블클릭 시 실행할 동작` | **Default confirm action** / `Action when pressing Enter or double-clicking a selection` |
| `toastDuration` | `완료 프리뷰 카드` / `우측 하단에 ... 띄워요 · 마우스를 올리면 멈춰요` | **완료 프리뷰 카드** / `우측 하단에 미리보기 표시 · 커서를 올리면 유지됨` | *(제목 유지)* / `Shows bottom-right preview card · pauses on hover` |
| `cursor` | `마우스 커서도 찍기` / `캡처 중 {key} 키` | **마우스 커서 포함** / `캡처 화면에 커서 포함 · 촬영 중 {key} 키로 전환함` | **Include mouse cursor** / `Capture pointer in screenshot · toggle with {key}` |
| `sound` / `soundSub` | `찰칵 소리` / `...소리를 내요` | **셔터 효과음** / `복사·저장 시 짧은 찰칵음 재생함` | **Shutter sound** / `Plays a brief shutter click on capture or copy` |
| `delaySub` | `...시간을 주고 촬영해요 ({key})` | **지연 촬영 대기** / `지연 촬영({key}) 실행 후 지정 시간 뒤 캡처함` | **Capture delay** / `Waits before capturing after triggering {key}` |
| `quickMode` | `F2 눌렀을 때` / `...바로 캡처해요` | **캡처 대상** / *(active)* `현재 활성 창을 선택 없이 바로 캡처함`, *(pick)* `커서 아래 창을 강조하고 클릭 시 캡처함`, *(screen)* §3.2 참조 | **Quick capture target** / `Instantly captures...` |
| `quickResult` | `완료 후 동작` / *(없음)* | **완료 후 동작** / `빠른 캡처 직후 클립보드 복사 또는 파일 저장함` | **After capture** / `Copy to clipboard or save immediately after quick capture` |
| `quickFolder` | `빠른 캡처 저장 위치` / `기본 저장 폴더와 같음` | **저장 위치** / `기본 저장 폴더와 동일함` *(지정 시 경로)* | **Save folder** / `Same as default save folder` |
| `element` | `세부 영역까지 찾기` / `끄면 창 전체만 찾아요` | **세부 요소 인식** / `창 내부 버튼·영역까지 인식 · 끄면 창 전체만 찾음` | **Detect inner elements** / `Detects UI controls inside windows · windows only when off` |
| `magnet` | `자동 맞춤` / `Alt 누르는 동안 끔` | **경계 자동 맞춤** / §3.2 참조 | **Snap to edges** / `Snaps to screen and window edges · hold modifier to pause` |
| `excluded` | `찾지 않을 앱` / `느린 앱은 자동으로 창만 찾아요` | **인식 제외 앱** / `반응이 느린 앱은 자동으로 창 단위만 인식함` | **Excluded apps** / `Slower apps fall back to window-level detection automatically` |

#### 02 화면 녹화 (`RecordingPage.svelte` · `page.recording.*`, `page.capture.*`)
- **신규 헤더 부제 (`page.recording.headerSub`)**: `영상 화질·해상도·프레임과 마이크 입력을 설정함`
- **섹션**: `영상 · 화질` (`film`) / `오디오 · 마이크` (`mic`)

| 키 | 기존 (Before) | v6.1 정제안 (After) | English (`en` 동기화) |
|---|---|---|---|
| `recordQualitySub` | `{res} {fps}fps 기준 분당 약 {mb} MB` | **녹화 화질** / `{res} · {fps}fps 기준 분당 약 {mb} MB 예상됨` *(옵션: `선명하게`·`표준`·`가볍게`)* | `About {mb} MB/min at {res} · {fps}fps` |
| `recordRes` / `Sub` | `최대 녹화 해상도` / `...줄여 저장해요` | **최대 해상도** / `고해상도 화면도 지정 크기 이하로 자동 축소함` | **Max resolution** / `Scales larger displays down to this resolution ceiling` |
| `fps` / `fpsSub` | `부드러움` / *(없음)* | **프레임 속도** / `움직임이 많은 화면은 60fps가 부드럽게 녹화됨` | **Frame rate** / `60fps captures fast motion more smoothly` |
| `recording.cursor` | `마우스 커서도 녹화` / `...잘 보여요` | **마우스 커서 녹화** / `설명·강의 영상에 마우스 움직임을 함께 기록함` | **Record mouse cursor** / `Includes pointer movement in demos and tutorials` |
| `mic` / `micSub` / `micSheetDesc` | `마이크 소리` / `...녹음해요` / `...골라요` | **마이크 녹음** / `화면 녹화 시 내 목소리를 함께 녹음함` · 시트: `녹화에 사용할 마이크 장치 선택함` | **Microphone** / `Records microphone audio alongside screen video` |

#### 03 그리기·칠판 (`DrawBoardPage.svelte` · `page.draw.*`)
- **신규 헤더 부제 (`page.draw.headerSub`)**: `화면 판서 펜 설정·보정 방식과 기본 칠판을 관리함`
- **섹션**: `펜 기본` (`pen-tool`) / `보정 · 동작` (`sliders-horizontal`) / `칠판 템플릿` (`presentation`)

| 키 (`page.draw.*`) | 기존 (Before) | v6.1 정제안 (After) |
|---|---|---|
| `color` / `colorSub` | `처음 색` / *(없음)* | **기본 색상** / `판서 시작 시 선택되는 기본 펜 색` |
| `width` / `widthSub` | `굵기` / `Ctrl+휠` | **기본 굵기** / §3.2 참조 (`판서 중 ⌘+휠 / Ctrl+휠로 실시간 조절함`) |
| `smoothing` / `smoothingSub` | `떨림 보정` / *(없음)* | **손떨림 보정** / `필기선의 미세한 흔들림을 부드럽게 보정함` |
| `straighten` / `straightenSub` | `거의 곧은 선은 곧게` / *(없음)* | **직선 자동 보정** / `수평·수직에 가까운 선을 반듯하게 정렬함` |
| `shapeOnHold` / `Sub*` | `멈추면 도형으로` / `0.5초 멈추면 바꿀지 물어봐요` · `0.5초 · {undo}로 원래 선` | **정지 시 도형 변환** / `선을 그린 뒤 0.5초 멈추면 도형 변환 제안함` · auto: `0.5초 정지 시 즉시 변환 · {undo}로 원복함` |
| `shapeApply` | `도형 바꾸는 방식` (`묻고 바꾸기`·`바로 바꾸기`) | **변환 방식** (`묻고 변환` · `바로 변환`) |
| `startZoom` / `startZoomSub` | `처음 확대 크기` / `...배율이에요` | **판서 시작 배율** / `그리기 중 휠을 올릴 때 처음 적용되는 배율` |
| `keep` / `keepSub` | `나갈 때 보관` / `{key}로 다시 열기` | **종료 시 필기 유지** / `마지막 필기를 보관하고 {key}로 다시 불러옴` |
| `esc` / `escSub` | `Esc 키` (`하나씩 닫기`·`바로 나가기`) | **Esc 키 동작** / `열린 패널부터 닫거나 그리기 모드를 즉시 종료함` (`단계별 닫기`·`바로 종료`) |
| `rightClickPan` | `확대 중 오른쪽 클릭` / `화면 옮기기 · ...` | **확대 중 우클릭 이동** / `우클릭 드래그로 화면 이동 · 재클릭 시 판서 복귀함` |
| `boardDefault*` | `기본 칠판` / `...바꿀 수 있어요` | **기본 칠판** / `칠판 시작 바탕 지정 · 화면에서 {shortcut}로 즉시 전환함` |
| `boardAutoInk*` | `칠판에 맞는 펜 색 자동 추천` / `...보이게 해요` | **칠판 맞춤 펜 색 추천** / `배경 밝기에 맞춰 잘 보이는 펜 색을 자동 선택함` |

#### 04 화면 확대 (`ZoomPage.svelte` · `page.zoom.*`, `page.draw.zoom*`) — **`zoom.crispText` 포함**
- **신규 헤더 부제 (`page.zoom.headerSub`)**: `실시간 확대 배율·추적 방식과 커서 강조를 설정함`
- **섹션**: `확대 배율 · 이동` (`zoom-in`) / `커서 강조 · 표시` (`mouse-pointer-2`) / 콜아웃 (`compass`)

| 키 | 기존 (Before) | v6.1 정제안 (After) |
|---|---|---|
| `zoomStartScale` / `startScaleSub` | `처음 확대 크기` / `...확대돼요` | **시작 확대 배율** / `실시간 확대({key}) 시작 시 적용되는 초기 배율` |
| `zoomFollow` / `followSub.*` | `커서 따라가기` / `...따라가요`·`...맞춰요`·`...옮겨요` | **화면 추적 방식** (`마우스 따라`·`중앙 추적`·`즉시 이동`) / `커서 이동 방향을 따라 화면을 자연스럽게 이동함` · `커서가 화면 중앙에 오도록 부드럽게 추적함` · `지연 없이 커서 위치로 화면을 즉시 이동함` |
| **`zoom.crispText` *(누락 보완)*** | `텍스트 선명도 보정` / `선명 · ...보정해요` · `표준 · ...확대해요` | **텍스트 선명도 보정** / `선명 · 작은 글자와 대각선 획까지 또렷하게 보정함` · `표준 · 추가 윤곽 보정 없이 부드럽게 확대함` |
| `zoomCursorStyle` / `Sub` | `커서 모양` / *(설명 없음)* + 타일 부제 | **커서 강조 모양** / `확대 화면에서 포인터 위치를 돋보이게 표시함` *(타일: `네 모서리 프레임`, `22px 투명 링`, `우하단 주황 점`, `우하단 배율 배지`, `전환 시 펄스 표시`)* |
| `zoomMinimap` / `Sub` | `위치 지도 보이기` / `모서리에 작게` | **위치 지도(미니맵)** / `화면 모서리에 현재 확대 영역 위치를 표시함` |
| `zoomShareCompat` / `Sub` | `화면 공유 호환 모드` / `...켜세요` | **화면 공유 호환 모드** `[WINDOWS]` / `화상 회의 공유 화면에 확대가 안 보일 때 활성화함` |
| `zoom.callout*` | `확대 중에도 한 번에...` / `...돌아가요 · ...스크롤합니다` | **확대 중 원클릭 판서 · 복귀** / `좌클릭으로 화면을 고정해 바로 판서하고, 우클릭으로 지운 뒤 확대 화면으로 복귀함 · Shift+휠로 아래 창 스크롤 가능함` |

#### 05 클립보드 붙이기 (`PinPage.svelte` · `PinStyleSection.svelte` · `general.pin.*`, `general.topmost.*`)
- **신규 헤더 부제 (`page.pin.headerSub`)**: `복사한 텍스트·이미지·색상을 화면 위에 띄우는 노트를 설정함` *(기존 `PinPage` 상단 중복 콜아웃 카드는 헤더 부제 + 우측 동적 키캡 2종으로 흡수)*
- **섹션**: `노트 디자인` (`palette`) / `창 항상 위` `[WINDOWS]` (`pin`)
- **주요 정제**: `sampleNote` (`{key}로 복사한 메모·색상·캡처를 화면 위에 고정함.`), `modeLabel` (`디자인 적용 방식` / `화면에 고정할 노트의 테마 적용 규칙을 선택함`), `mixPoolHint` (`선택한 {n}종을 번갈아 적용함 · 최소 1개 유지 필요`), `minOneGuard` (`혼합 모드에서는 최소 1개 이상 선택을 유지해야 함`), `imageFrame` (`스튜디오 윈도우를 제외한 캡처 이미지 테두리 스타일`), `topmost.border` (`고정 창 테두리` / `맨 위에 고정된 창 둘레에 강조 테두리 표시함`), `topmost.sound` (`고정 시 효과음` / `창 고정·해제 시 짧은 확인음 재생함`), `topmost.pinned` (`현재 고정된 창` / `현재 {n}개 고정됨`).

#### 06 타이머 (`TimerPage.svelte` · `page.timer.*`, `timer.*`)
- **신규 헤더 부제 (`page.timer.headerSub`)**: `시계 디자인·기본 시간·글꼴 비율과 알림음을 설정함` *(우측: `[타이머 열기]` `.is-primary` CTA 유지)*
- **섹션**: `시계 디자인 · 기본 시간` (`clock`) / `글꼴 · 화면 배치` (`type`) / `소리 · 알림` (`volume-2`)
- **주요 정제**:
  - 기존 설명 공백이던 11개 행에 1줄 함/음체 설명 부여: `defaultFace`(`타이머를 열 때 기본 표시할 페이스 선택함`), `defaultDuration`(`프리셋 선택 또는 초 단위(1~3600초) 직접 입력함`), `swissStepMode`(`스위스 페이스 초침을 1초 단위로 끊어 이동함`), `font`(`타이머 숫자 표시에 사용할 서체 선택함`), `titleScale`(`활동 제목 텍스트의 표시 배율 조절함`), `noteScale`(`활동 안내 문구의 표시 배율 조절함`), `noteAlign`(`창 너비에 따른 안내 문구 정렬 방식 지정함`), `layoutFocus`(`시계와 설명 영역의 공간 배분 비율 선택함`), `muted`(`틱·예고·종료 알림 소리를 한 번에 끔`), `volume`(`타이머 효과음의 재생 볼륨 조절함`), `tickEnabled`(`타이머 진행 중 매초 틱 효과음 재생함`), `warningEnabled`(`종료 전 지정 시점에 예고 알림음 재생함`), `endEnabled`(`제한 시간 완료 시 종료 알림음 재생함`).
  - `timer.excludeHint*`는 §3.2 OS 분기표 참조(`...제외합니다` 제거).

---

### 3.4 탭 07~09 (공통 영역) 및 전역 보조 문구 Before → After

#### 07 파일·저장 (`StoragePage.svelte` · `page.storage.*`, `page.capture.*`)
- **신규 헤더 부제 (`page.storage.headerSub`)**: `저장 경로·파일 이름 규칙·이미지 형식과 영역 기록을 관리함`
- **섹션**: `저장 위치 · 파일 이름` (`folder-open`) / `이미지 형식 · 화질` (`file-image`) / `최근 영역 기록` (`history`)
- **주요 정제**:
  - `folder`: **기본 저장 폴더** / `subMono` + 우측 배지 `사진 {n}장`
  - `dateSubfolder`: **날짜별 폴더 정리** / `오늘 날짜(YYYY-MM-DD) 하위 폴더에 자동 분류함`
  - `template`: **파일 이름 규칙** / **`subLead`: `저장 예시: ` + `subCode`: `{previewName}`** *(혼합 모노 버그 해결!)*, 직접 규칙 활성 시 `사용자 지정 규칙 적용 중`
  - `tokensQuickAdd` / 오류 5종: `토큰을 클릭해 파일 이름 뒤에 추가함`, `파일 이름 입력 필요함`, `\ / : * ? " < > | { } 문자는 사용 불가함`, `중괄호 '}'를 닫아야 함`, `지원하지 않는 항목임: {token}`
  - `format`: `파일 저장에만 적용됨 · 클립보드 복사는 항상 원본 유지함`
  - `quality`: `PNG는 항상 무손실 원본 화질로 저장됨` / `글자·UI 선명도와 파일 용량 균형 선택함`
  - `scaleMode`: **고해상도 저장 크기** / `1× 선택 시 고DPI 배율을 줄여 일반 문서 크기에 맞춤`
  - `historyMax`: `현재 {count}개 / 최대 {max}개 · 재캡처용 영역 좌표만 저장함` / `캡처 영역 좌표를 기록하지 않음`

#### 08 단축키 (`ShortcutsPage.svelte` · `ShortcutPresetPicker.svelte` · `FKeyVerifyCard.svelte` · `shortcuts.*` · `meta.conflict.*`)
- **신규 헤더 부제 (`page.shortcuts.headerSub`)**: `전역 단축키와 모드별 화면 안 조작 키를 확인·변경함`
- **그룹 헤더 (`ShortcutsPage.svelte:319-338`)**: `[chevron-down] [Lucide 14px 아이콘] [그룹명] [모노 개수] ... [기본값]`
- **문구 정제 (프리셋 · 충돌 · F키 카드 포함 전수)**:
  - `page.shortcuts.preset.*`: `작업 스타일에 맞는 단축키 구성을 한 번에 적용함` · `발표용 기본`(`기능 키와 숫자 키로 캡처·그리기·확대를 바로 실행함`) · `캡처 중심`(`F1으로 캡처하고 F3으로 화면에 바로 고정함`) · `한 손으로(왼손)`(`오른손은 마우스에 둔 채 왼손만으로 조작함`) · 상태: `추천 묶음 적용 완료됨` / `일부 키가 충돌하여 이전 단축키만 복원함` / `{n}개 키는 충돌로 건너뜀` / `현재 사용 중인 묶음과 동일함` / `충돌 여부 확인 중…`
  - `shortcuts.conflict.*` & `meta.conflict.*`: `단축키 {n}개 충돌 발생함`, `에서 키 {n}개 사용 중임`, `에서 {keys} 등 {n}개 사용 중임`, `에서 {keys} 외 {extra}개 사용 중임`, `에서 {key} 키 사용 중임`
  - `shortcuts.recording.hint` & `error`: `새 키 입력 · Esc 취소 · ⌫ 비우기`, `등록할 수 없는 키임`
  - `fkey.*` (`FKeyVerifyCard.svelte` 20+키): `~요`·`~세요` 전면 제거 → `지금 fn을 떼고 {key} 키만 1회 입력함`, `fn 키를 뗀 상태에서 {key}만 입력함`, `보조 키 없이 {key}만 입력함`, `{pressed} 키가 입력됨 · {key} 키 입력 필요함`, `fn 없이 {key} 키 정상 동작 확인됨`, `이 키보드에서는 F키 안내를 숨김`, `Fn 없이 쓰는 단축키 묶음으로 변경됨`, `{key} 대신 특수 기능({pressed})이 실행됨`, `{key} 입력 감지 안 됨 — 밝기·음량·기기 전환 동작 여부 확인함`, `키보드에서 Fn + Esc 누른 뒤 재확인 필요함`, `Logi Options+ › 키보드에서 ‘F1~F12 표준 기능 키 사용’ 활성화함` 등 함/음체 일관 적용.

#### 09 일반 (`GeneralPage.svelte` · `general.*` · `updateUi.*` · `update.*` · `about.diag.*`)
- **신규 헤더 부제 (`page.general.headerSub`)**: `권한 점검·화면 모양·자동 실행·데이터 및 업데이트를 관리함`
- **섹션**: `권한 · 상태 점검` (`shield-check`) / `화면 · 언어` (`sun-moon`) / `시작 · 안내` (`power`) / `데이터 · 기록` (`database`) / `업데이트` (`refresh-cw`)
- **주요 정제**:
  - 점검 요약: `모든 항목 준비됨` / `확인 필요 {n}건`
  - 상태 알약 문법: 우측 `.ink-status-pill` 1곳에만 `준비됨` / `활성됨` / `정상` / `확인 필요` 표시(라벨 옆 중복 점 제거).
  - 점검 6종 설명: `허용됨 · 화면과 창 캡처 가능함` / `꺼짐 · 캡처를 위해 권한 필요함` / `업데이트 후 재허용 필요함` / `재시작 필요 · 권한 변경 후 앱 다시 시작함` / `허용됨 · 창 인식과 전역 단축키 동작함` / `충돌 없음 · 모든 단축키 사용 가능함` / `켜짐 · 로그인 시 백그라운드 자동 시작함` / `허용됨 · 녹화에 목소리 포함 가능함` / §3.2 `micOff` / `확인됨 · fn 없이 바로 동작함`.
  - 화면·언어·시작: **테마**(`시스템 설정을 따르거나 라이트·다크로 고정함`), **글자 크기**(`설정창과 안내 문구 크기를 +2px 확대함`), **언어**(`앱 메뉴와 안내 문구에 표시할 언어 선택함`), **로그인 시 자동 실행**(§3.2), **첫 실행 안내**(`기본 단축키와 핵심 기능 온보딩 카드를 다시 표시함`).
  - 데이터·기록: **설정 위치**(`subLead` + `subCode`), **설정 백업 · 복원**(`현재 설정과 단축키를 JSON 파일로 내보내거나 불러옴` / `슉쇽 설정 파일 형식이 아님` / `설정 가져오기에 실패함`), **실행 로그**(`최근 7일 보관 · 창 제목과 개인정보는 기록하지 않음`), **진단 기록 묶기**(`로그·환경·설정을 ZIP으로 묶음 · 화면 이미지 미포함`), **모든 설정 초기화**(`변경한 단축키와 설정을 기본값으로 되돌림`).
  - Import/Reset 시트: `{n}개 항목 변경 예정임` / `변경되는 항목 없음` / `현재 설정과 다른 항목만 아래에 표시함` / `현재 설정과 내용이 동일함` / `모든 설정 초기화 확인` / `변경한 단축키와 설정이 모두 기본값으로 복원됨`.
  - 업데이트 (`updateUi.*`, `update.*`): **자동 업데이트 확인**(`실행 시와 1시간마다 확인함 · 꺼도 수동 확인 가능함`), **현재 버전**(`subLead`: `v{version} · ` + `최신 버전 사용 중임` / `이미 업데이트 준비 중임` / `작업 종료 후 안내 예정임` / `버전 확인 실패함 · 잠시 후 재시도 필요함` / `Microsoft Store에서 자동 업데이트 관리함`).

#### 전역 보조 & 하단 2탭 (`settings.ko.json` · `about.ko.json` · Phase 5)
- `settings.readonly`: `다른 버전이 만든 설정이라 변경 시 저장하지 않음`
- `settings.search.empty` / `emptyHint`: `일치하는 설정 없음` / `기능 이름·단축키·파일 형식으로 검색 가능함`
- `settings.info.updatesSub`: `네트워크 전송 없이 설정만 로컬에 보관함`
- `about.privacy.sub`: `설정과 캡처 기록은 이 컴퓨터에만 보관함 · 업데이트 확인은 일반에서 끄고 켤 수 있음`
- `about.opensource.iconsSub`: `슉쇽 맞춤 세트 · Lucide Icons (ISC)`
- `about.ossLibs` / `settings.info.opensourceList`: `Lucide (ISC)` 추가

---

## 4. 효율적 우선순위 기반 구현 로드맵 (Phase 0 ~ Phase 5)

> 의존성 방향(`토큰·폰트 → 공통 프리미티브 → 기능 탭 → 공통 탭 → 다국어·검색·테스트 → 하단 탭·모달·최종 QA`)과 결함 제거 우선순위에 따라 **6개 Phase**로 분할한다.

| Phase | 우선순위 | 목표 및 포함 이유 | 주요 수정 대상 | 완료 게이트 |
|---|---|---|---|---|
| **Phase 0** | **P0** | 기반 CSS 결함 5종 복구 + contrast-safe 토큰 추가 + `Paperlogy-7Bold` 조달 확정 | `tokens.css`, `fonts.css`, `Paperlogy-7Bold.woff2` *(Option A)*, `manifest.json`, `fontCoverage.test.js`, `check-contrast.mjs` | `fontCoverage.test.js`, `contrast.test.js`, `hardcodedColors.test.js` 통과 |
| **Phase 1** | **P0** | 3단계 위계 공통 컴포넌트 8종 구축(이후 11개 탭 일괄 조립 기반) | `icons.js`, `icon.{ko,en}.json`, `PageHeader.svelte` *(신규)*, `SectionLabel.svelte`, `Row.svelte`, `Segmented.svelte`, `Banner.svelte`, `SettingsWindow.svelte` | `icons.test.js`, `buttons.test.js`, `npm run check` |
| **Phase 2** | **P1** | 기능 영역 6개 탭(`01`~`06`) 일괄 적용 (가장 눈에 띄는 핵심 설정 화면 우선 고도화) | `CapturePage`, `RecordingPage`, `DrawBoardPage`, `ZoomPage` *(crispText 포함)*, `PinPage`, `PinStyleSection`, `TimerPage` | `npm run check`, `hardcodedColors.test.js`, `buttons.test.js` |
| **Phase 3** | **P1** | 공통 영역 3개 탭(`07`~`09`) 적용 & `GeneralPage` DOM/버튼/단축키 탭 결함 일괄 교정 | `StoragePage`, `ShortcutsPage`, `ShortcutPresetPicker`, `FKeyVerifyCard`, `GeneralPage` | `npm run check`, `buttons.test.js` |
| **Phase 4** | **P2** | 전 탭 + 보조 영역 `ko`/`en` 100% 함/음체 동기화, 검색 색인·메타·단위 테스트 정렬 | `i18n/areas/{page,general,shortcuts,settings,timer,update-ui,update,about,meta,icon}.{ko,en}.json`, `npm run i18n`, `settingsSearch.js`, `settingsMeta.test.js`, `shortcutDisplay.test.js` | `npm run i18n:check`, `core.test.js`, `osWords.test.js`, `settingsSearch.test.js`, `settingsMeta.test.js` |
| **Phase 5** | **P2** | 하단 `HelpPage`/`AboutPage` 창 톤 조화 + 모달 0.5px 블러 교정 + 데드 코드 정리 + 최종 QA 게이트 | `HelpPage.svelte`, `AboutPage.svelte`, `Sheet.svelte`, `ConflictHowtoModal.svelte`, *(선택)* `DrawZoomPage.svelte` 제거 검토 | **`npm test` · `npm run build` · `qa-settings-responsive.mjs` (9뷰포트 × 11탭) 전수 통과** |

---

## 5. 자동 검증 매트릭스 & 리스크 레지스터

### 5.1 실앱 적용 시 필수 검증 게이트
| 검증 명령 / 테스트 | 검증 범위 | 통과 조건 |
|---|---|---|
| `npm run i18n:check` | `areas/*.json` → `ko.json`/`en.json` 동기화 | 미커밋 drift 0건, 키/플레이스홀더 100% 일치 |
| `npm test` | `fontCoverage`, `contrast`, `hardcodedColors`, `buttons`, `icons`, `core`, `osWords`, `settingsSearch`, `settingsMeta`, `shortcutDisplay` | 전 테스트 Suite 100% PASS, 금지 어미·OS단어·하드코딩 색 0건 |
| `npm run check` | Svelte 5 runes + JS 타입 체크 (`svelte-check`) | error 0, warning 0 |
| `npm run build` | Vite 프로덕션 번들 빌드 | 빌드 에러 0, 번들 자산 누락 0 |
| `node scripts/qa-settings-responsive.mjs` | 9개 뷰포트 × 11개 탭 × 라이트/다크/영문 + 5개 모달(`560×440`) | 가로 오버플로 0px, `.ink-win-controls` 겹침 0건 |

### 5.2 리스크 및 완화 방안
1. **`Paperlogy-7Bold` 서브셋 도구 미설치(Win)**: Option B(`Paperlogy-6SemiBold`)로 즉시 착수 가능하며, `uvx --from fonttools[woff] pyftsubset` 또는 macOS dev에서 Option A 전환 시 UI 컴포넌트 수정 없이 `@font-face` 1블록 + `manifest.json`만 추가하면 된다.
2. **기존 검색어 단절 위험**: `settingsSearch.js`의 `keywords`에 변경 전 라벨(`Enter`, `더블클릭`, `찰칵`, `부드러움`, `떨림` 등)을 모두 보존한다.
3. **고대비/다크 모드 대비 저하**: `tokens.css` 3블록 동기화와 함께 `--ink-tile-solid`, `--ink-ok` on `--ink-ok-soft`, `--ink-inline-kbd` 색상을 `check-contrast.mjs`에 편입해 자동 방어한다.

---

## 6. v6.1 계획 시안 목록 및 Playwright 실측 검증 결과

> v6.1 고도화 반영 시안([`docs/mockups/settings-v6/`](../mockups/settings-v6/)) 렌더링 및 `node docs/mockups/settings-v6/render-pngs.mjs` 실측 검증 결과.

### 6.1 생성 시안 PNG 목록 (총 13종 · 2× Retina)

| 파일명 | 대상 화면 / 조건 | v6.1 핵심 확인 포인트 |
|---|---|---|
| `01-capture.png` | `01 화면 캡처` (Light · Win) | 38×38 스퀘어클 타일 · 섹션 아이콘 3종 · `Row` 2단 좌측 `X=16px` 정렬 · 인라인 `<kbd>` 칩 · 함/음체 |
| `02-recording.png` | `02 화면 녹화` (Light · Win) | 예상 용량 · 화질 3단 · 커서 녹화 · 마이크 섹션 아이콘 |
| `03-draw-board.png` | `03 그리기·칠판` (Light · Win) | 8색 스워치 + 세퍼레이터 · 커스텀 macOS 슬라이더 · 인라인 `<kbd>` |
| `03-draw-board-templates.png` | `03 그리기·칠판` 하단 (스크롤) | 10종 실물 칠판 5×2 피커 · 인셋 하단선 · `칠판 템플릿` 아이콘 |
| `04-zoom.png` | `04 화면 확대` (Light · Win) | **`텍스트 선명도 보정` 행 추가** · 5종 커서 타일 · Windows 호환 모드 · 인라인 `<kbd>` 원클릭 판서 콜아웃 |
| `05-clipboard-pin.png` | `05 클립보드 붙이기` (Light · Win) | 중복 콜아웃 제거 · 4탭 실시간 미리보기 · 7종 카드 · 창 항상 위 |
| `06-timer.png` | `06 타이머` (Light · Win) | 4종 실물 타이머 베젤 카드 · `[타이머 열기]` CTA · 커스텀 select/슬라이더 |
| `07-storage.png` | `07 파일·저장` (Light · Win) | **한글 `저장 예시:`/`IBM Plex Mono` 분리** · `직접 규칙 쓰기 ▾` 토글 · 형식/화질/기록 |
| `08-shortcuts.png` | `08 단축키` (Light · Win) | `[PDF로 받기]` · `[어디서나/화면 안]` · 추천 묶음 3종 · **그룹 `▾` 접기 + Lucide 아이콘 + 개수 + `기본값` 버튼** |
| `09-general.png` | `09 일반` (Light · Win) | **단일 상태 알약(`● 준비됨`/`● 활성됨`, 중복 점 제거)** · `단축키 포함` 체크박스 · 모노 경로/버전 분리 |
| `dark-01-capture.png` | `01 화면 캡처` (Dark · Mac) | 다크 티타늄 스퀘어클 · Inset Divider · macOS 신호등 · `⌥F1`/`⌥` 인라인 키캡 |
| `dark-09-general.png` | `09 일반` (Dark · Mac) | 다크 단일 상태 알약 · 메뉴 막대 문구 분기 · `⌘K` 검색창 |
| `contact-sheet-v6.png` | 9개 탭 전체 요약 (3×3 그리드) | 9개 전 탭 일관된 3단계 위계·아이콘·정렬·맥 감성 한눈 비교 |

### 6.2 v6.1 Playwright 자동 검증 결과 (실측)

- **검증 명령**: `node docs/mockups/settings-v6/render-pngs.mjs` (`exit code 0`)
- **로드 완료 폰트 (8종)**: `Freesentation:400/500/600`, `Paperlogy:600/700`, `IBM Plex Mono:400/500/600`
- **콘솔 오류 / 페이지 오류 / 깨진 이미지**: 각 `0건`
- **사이드바·뷰포트 가로 오버플로**: `0px` (`980×680`, `900×600`, `1060×700`, `720×520`, `560×440` 5종 뷰포트 × `01`·`03`·`04`·`06`·`08`·`09` 전수 통과)
- **어미 위반(`~요/합니다/세요`)**: `0건`
- **v6.1 회귀 어서션 (`4종`)**: `0건` 위반(`04-zoom` `텍스트 선명도 보정` 포함, `08-shortcuts` 그룹 `.ink-group-reset-btn` ≥3개, `09-general`/`dark-09-general` 중복 제목 상태 점 `0개`, `07-storage` 한글 모노 누수 `0건`)
- **주황 잉크 사용량**: 화면당 `1~2곳` (예산 ≤ 3곳 100% 준수)
