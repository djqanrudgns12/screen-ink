# 17. 설정창 시각 위계 · 아이콘 · 문구 · 맥 감성 고도화 (v6 · Studio Craft)

> 기준 버전: `v1.5.0` (`main`) · 작성일: 2026-12-01  
> 선행 PRD: [10-design-system.md](./10-design-system.md) · [14-settings-and-guide-renewal.md](./14-settings-and-guide-renewal.md)  
> 연동 계획 시안: [v6 전체 시안](../mockups/settings-v6/00-all-in-one.html) · [시안 PNG 디렉터리](../mockups/settings-v6/png/)

---

## 1. 배경 · 현행 진단 · 목표(`G1`~`G5`) · 비목표

### 1.1 현행 v1.5.0 설정창(v5 구현본) 4대 진단
`v1.5.0`에서 11개 뷰 유목화(기능 6 + 공통 3 + 하단 2)는 정착되었으나, 실앱 화면 검수 결과 기능~공통(`화면 캡처`~`일반`) 9개 탭 전반에서 다음 4가지 심미적·구조적 아쉬움이 확인되었다.

1. **상위·중간 영역 시각 위계 부재**
   - 페이지 상단이 `<h1>화면 캡처</h1>` 텍스트 단 1줄로만 구성되어, 화면에 진입했을 때 기능의 성격·범위를 한눈에 잡아주는 시각 앵커가 없다.
   - 중간 영역(`SectionLabel`: `결과`, `빠른 캡처 (F2)`, `자동 영역 인식`) 역시 아이콘 없이 `15px` 텍스트만 단독 배치되어, 하단 `Row` 라벨(`14px`)과 크기·무게 차이가 1px에 불과해 계층 구분이 약하다.
2. **행(`Row`) 1줄 인라인 설명 정렬 붕괴**
   - 현행 `Row.svelte`는 `[.ink-row-label] [.ink-row-sub] [.ink-row-control]`을 1줄 가로 배치(`display: flex`)한다. 그 결과 라벨 길이에 따라 보조 설명의 시작 X좌표가 매 행마다 들쭉날쭉하다.
   - 특히 우측 세그먼트 폭이 넓은 행(`완료 프리뷰 카드`, `F2 눌렀을 때` 등)에서는 가운데 낀 설명이 좁은 폭에서 2줄로 찌그러져 가독성이 떨어진다.
3. **문구 어미 혼용 및 장문 과다**
   - 한 화면 안에 `'~요'`체(`띄워요`, `내요`, `촬영해요`), `'~합니다'`체(`맞춥니다`, `키웁니다`, `합니다`), `'~세요'`체(`고르세요`, `켜세요`), `'~음/함'`체(`기본 저장 폴더와 같음`, `Alt 누르는 동안 끔`) 등 4가지 어미가 뒤섞여 있다.
   - 불필요하게 길거나 구어체인 문구(`단축키를 누른 뒤 메뉴나 팝업이 열릴 시간을 주고 촬영해요`, `지금 앞에 열린 창을 선택 없이 바로 캡처해요`)가 많아 정보 밀도와 스캔 속도를 낮춘다.
4. **맥 감성(macOS Studio Craft) 디테일 및 폰트 위계 미완**
   - 레포에 `Paperlogy 500/600`이 이미 들어와 있으나 `Paperlogy 700 Bold`(`vibecoding/fonts/Paperlogy-7Bold.woff2`)가 빠져 있어 페이지 헤드라인의 힘과 본문(`Freesentation`) 간 체감 대비가 약하다.
   - 그룹 내 구분선이 좌우 끝까지 붙은 풀폭 1px(`border-top`)이라 빽빽해 보이며, 세그먼트 비활성 항목 구분선·헤더 아이콘 타일·표면 스페큘러 등 정밀한 macOS 시스템 설정 감성이 부족하다.

### 1.2 목표 (`G1`~`G5`) 및 비목표

- **`G1` (3단계 시각 위계 확립)**:
  - **1단계 (`PageHeader`)**: `36×36` 스퀘어클 아이콘 타일 + `Paperlogy 700 21px` 제목 + 1줄 함/음체 부제 + 우측 핵심 키캡/액션 + 하단 1px 구분선.
  - **2단계 (`SectionLabel`)**: `14px` Lucide 정밀 라인 아이콘 + `13px SemiBold` 섹션 제목 + 모노 태그(`F2`, `WINDOWS`) + 우측 액션/요약.
  - **3단계 (`Row`)**: 2단 좌측 일직선 스택(라벨 바로 아래 `X = 16px` 고정 정렬 설명) + macOS Inset Divider(`left: 16px; right: 16px`).
- **`G2` (AI Slop 0% 정밀 아이콘 체계)**:
  - Lucide Icons(MIT, 24×24 격자 · 둥근 끝/이음 · 광학 획 보정 `16px→1.75 / 20px→1.60`) 기반 정밀 라인 아이콘을 도입해 기존 `Icon.svelte` 6종 커스텀 모드 아이콘(`region`, `record`, `draw`, `zoom`, `pin`, `timer`)과 100% 시각 톤을 맞춘다.
  - 이모지, 원색 무지개 아이콘 타일, 스파클/로켓/글로시 그라데이션 장식을 전면 금지한다.
- **`G3` (전 탭 100% 함/음체 문구 정제 & 행 정렬 통일)**:
  - `기능 6탭 + 공통 3탭 = 9개 전 탭`의 헤더 부제, 행 라벨, 행 설명, 상태 요약, 콜아웃을 간결하고 명확한 **함/음체(1줄 ≤ 34자 권장)**로 전면 통일한다.
  - `~해요`, `~돼요`, `~아요`, `~어요`, `~예요`, `~합니다`, `~습니다`, `~세요` 어미 잔존 `0건`을 보증한다.
- **`G4` (macOS Studio Craft 표면·타이포 고도화)**:
  - 레포 기존 폰트(`Freesentation 400·500·600`, `Paperlogy 500·600`, `IBM Plex Mono 400·500·600`)에 `vibecoding/fonts/Paperlogy-7Bold.woff2`(165KB)를 헤드라인용으로 편입한다.
  - 3-Tier 그래파이트 표면 계층, Inset Divider, `NSSegmentedControl` 스타일 세퍼레이터, 미세 스페큘러 하이라이트를 적용한다.
- **`G5` (기존 품질·접근성·QA 계약 100% 계승)**:
  - `contrast.test.js`(글자 4.5:1 / UI 3:1), `hardcodedColors.test.js`(하드코딩 색 리터럴 0건), 주황 잉크 예산(화면당 ≤ 3곳), 5대 실기기 QA 회귀 방지 계약(`D-P3-2`, `D-P3-1`, `D-P1-5`, `D-P2-8`, `D-P2-6`) 및 `ko`/`en` i18n 동기화를 100% 유지한다.

**비목표**:
- 백엔드 설정 스키마(`settings.rs`) 신규 키 추가나 IA(11뷰 메뉴 구조) 변경은 하지 않는다.
- `사용 설명서(10)`와 `정보(11)`의 콘텐츠 개편은 범위 외로 둔다(단, 실앱 적용 시 `PageHeader`·`SectionLabel` 공통 컴포넌트를 연동해 창 전체 톤을 맞출 수 있다).

---

## 2. 디자인 시스템 고도화 명세 (v6 Studio Craft)

### 2.1 타이포그래피 & 폰트 체계

| 역할 | 폰트 패밀리 | Weight | 크기 (`normal` / `large`) | 자간 / 줄높이 | 출처 · 비고 |
|---|---|---|---|---|---|
| **페이지 제목** | `Paperlogy` | **700 Bold** | `21px` / `23px` | `-0.025em` / `1.20` | `vibecoding/fonts/Paperlogy-7Bold.woff2` 신규 편입 |
| **브랜드명 · 강조 타이틀** | `Paperlogy` | 600 SemiBold | `13.5px` / `15.5px` | `-0.015em` / `1.25` | 레포 기존 `Paperlogy-6SemiBold.woff2` |
| **섹션 제목** | `Freesentation` | 600 SemiBold | `13px` / `15px` | `-0.005em` / `1.30` | 레포 기존 `Freesentation-6SemiBold.woff2` |
| **행 라벨 · 사이드바 · 버튼** | `Freesentation` | 500 Medium | `13.5px` / `15.5px` | `-0.004em` / `1.38` | 레포 기존 `Freesentation-5Medium.woff2` |
| **행 설명 · 부제 · 콜아웃** | `Freesentation` | 400 Regular | `12.5px` / `14.5px` | `-0.003em` / `1.44` | 레포 기존 `Freesentation-4Regular.woff2` |
| **키캡 · 숫자 · 경로 · 태그** | `IBM Plex Mono` | 400 · 500 · 600 | `11~12.5px` | `tabular-nums` | `@fontsource/ibm-plex-mono` |

- **광학 메트릭 보정 유지 (`fonts.css` 규약 준수)**:
  - `Freesentation`: `size-adjust: 105.15%; ascent-override: 92.43%; descent-override: 21.69%; line-gap-override: 0%;`
  - `Paperlogy` (500·600·**700**): `size-adjust: 97.2%; ascent-override: 100.89%; descent-override: 22.57%; line-gap-override: 0%;`
  - `IBM Plex Mono`: latin `unicode-range` 유지로 `⌥⌘⇧⌃` 기호는 시스템 글꼴 폴백.

### 2.2 아이콘 아키텍처 & 9개 탭 × 23개 섹션 Lucide 매핑

#### 아이콘 도입 방식 비교 및 결정
1. **권장안(1순위): Lucide MIT 정품 SVG Path를 `packages/ink-ui/src/lib/icons/icons.js`에 표준 편입**
   - `Icon.svelte` 단일 컴포넌트(`24×24` viewBox, `stroke-linecap="round"`, `stroke-linejoin="round"`, 광학 획 보정 `14~16px→1.75`, `18~19px→1.65`, `20px+→1.60`)를 그대로 유지한다.
   - 기존 `Icon.svelte`의 `accent` / `inverted` / `danger` / `dot` 역할 시스템과 `icons.test.js` 정적 검증에 완벽히 호환되며, 외부 런타임 번들 증가를 `~3KB` 이내로 억제한다.
2. **대안: `lucide-svelte` 패키지 직접 임포트**
   - 트리셰이킹은 가능하나 기존 커스텀 6종 모드 아이콘(`region`, `record`, `draw`, `zoom`, `pin`, `timer`)과 두 개의 아이콘 렌더링 경로가 공존해 획 두께(`strokeWidth`) 광학 보정이 어긋날 수 있으므로, `icons.js` 통합 방식을 정본으로 채택한다.

#### 9개 탭 전체 헤더 · 섹션 · 콜아웃 아이콘 매핑표

| 탭 | 헤더 아이콘 (36×36 타일 내 19px) | 섹션 / 콜아웃 | 섹션 아이콘 (14px) | 비고 |
|---|---|---|---|---|
| **01 화면 캡처** | `region` (커스텀 모드) | 캡처 결과 · 알림 | `image` (Lucide) | 기본 결과 · 프리뷰 · 커서 · 효과음 · 지연 |
| | | 빠른 캡처 | `zap` (Lucide) | `[F2]` 모노 태그 |
| | | 자동 영역 인식 | `scan-search` (Lucide) | 세부 요소 · 경계 맞춤 · 제외 앱 |
| **02 화면 녹화** | `record` (커스텀 모드) | 영상 · 화질 | `film` (Lucide) | 화질 · 해상도 · FPS · 커서 |
| | | 오디오 · 마이크 | `mic` (기존/Lucide) | 마이크 녹음 · 장치 선택 |
| **03 그리기·칠판** | `draw` (커스텀 모드) | 펜 기본 | `pen-tool` (Lucide) | 8색 스워치 · 굵기 슬라이더 |
| | | 보정 · 동작 | `sliders-horizontal` (Lucide) | 보정 · 도형 · 시작 배율 · 보관 · Esc · 우클릭 |
| | | 칠판 템플릿 | `presentation` (Lucide) | 10종 실물 5×2 피커 · 자동 펜 색 |
| **04 화면 확대** | `zoom` (커스텀 모드) | 확대 배율 · 이동 | `zoom-in` (Lucide) | 시작 배율 · 화면 추적 방식 |
| | | 커서 강조 · 표시 | `mouse-pointer-2` (Lucide) | 5종 타일 · 미니맵 · Windows 공유 호환 |
| | | 원클릭 조작 콜아웃 | `compass` (Lucide) | 좌클릭 고정 판서 · 우클릭 복귀 안내 |
| **05 클립보드 붙이기** | `pin` (커스텀/Lucide) | 노트 디자인 | `palette` (Lucide) | 실시간 4탭 미리보기 · 7종 카드 · 프레임 |
| | | 창 항상 위 | `pin` (기존) | `[WINDOWS]` 조건부 섹션 |
| **06 타이머** | `timer` (커스텀 모드) | 시계 디자인 · 기본 시간 | `clock` (Lucide) | 4종 실물 카드 · 시간 · 초침 · 캡처 제외 |
| | | 글꼴 · 화면 배치 | `type` (Lucide) | 글꼴 · 제목/설명 크기 · 정렬 · 비율 |
| | | 소리 · 알림 | `volume-2` (Lucide) | 음소거 · 음량 · 틱 9 · 예고 5 · 종료 5 |
| **07 파일·저장** | `folder` (기존/Lucide) | 저장 위치 · 파일 이름 | `folder-open` (Lucide) | 폴더 · 날짜 폴더 · 규칙 · 칩 · 미리보기 |
| | | 이미지 형식 · 화질 | `file-image` (Lucide) | PNG/JPG/WebP · 화질 · 1× 크기 |
| | | 최근 영역 기록 | `history` (Lucide) | 보관 개수 · 비우기 |
| **08 단축키** | `shortcuts` (기존) | 추천 묶음 | `layout-grid` (Lucide) | 3종 프리셋 + diff 미리보기 |
| | | 전역: 찍기·녹화 / 화면 도구 / 빠른 동작 | `camera` / `pen-tool` / `zap` | 접기·펼치기 그룹 헤더에 14px 아이콘 배치 |
| | | 안: 찍은 뒤 / 그리는 중 / 확대 중 | `crop` / `pencil` / `zoom-in` | 접기·펼치기 그룹 헤더에 14px 아이콘 배치 |
| **09 일반** | `settings` (기존) | 권한 · 상태 점검 | `shield-check` (기존) | 우측 상태 요약 배지(`모든 항목 준비됨`) |
| | | 화면 · 언어 | `sun-moon` (Lucide) | 테마 · 글자 크기 · 언어 |
| | | 시작 · 안내 | `power` (Lucide) | 자동 실행 · 첫 실행 안내 |
| | | 데이터 · 기록 | `database` (Lucide) | 위치 · 백업/복원 · 로그 · 진단 · 초기화 |
| | | 업데이트 | `refresh-cw` (Lucide) | 자동 확인 · 수동 확인 |

### 2.3 3단계 시각 위계 & 컴포넌트 상세 명세

1. **`PageHeader.svelte` (신규 컴포넌트)**
   - **구조**: `[36×36 스퀘어클 타일(icon, 19px)]` + `[제목(21px Paperlogy 700) + 부제(12.5px Freesentation 400 --ink-sub)]` + `[우측 actions 스니펫: 핵심 키캡/타이머 열기/범위 탭]`
   - **표면 질감**:
     - 라이트: `background: var(--ink-tile-bg)` (`linear-gradient(180deg, #FFFFFF 0%, #F4F4F0 100%)`), `border: 1px solid var(--ink-tile-border)`, `box-shadow: var(--ink-tile-shadow)` (`inset 0 1px 0 #FFFFFF, 0 1px 3px rgba(15,23,42,0.06)`), `border-radius: 10px`.
     - 다크: `linear-gradient(180deg, #2D2F37 0%, #23252B 100%)`, `border: 1px solid rgba(255,255,255,0.10)`, `box-shadow: inset 0 1px 0 rgba(255,255,255,0.08), 0 2px 6px rgba(0,0,0,0.3)`.
   - **하단 경계**: `.ink-page-head` 하단 `padding-bottom: 14px; border-bottom: 1px solid var(--ink-header-hair);`로 고정 헤더와 스크롤 본문을 명확히 분리한다.
2. **`SectionLabel.svelte` (확장)**
   - `icon?: string` prop 추가.
   - **구성**: `<span class="ink-section-icon"><Icon name={icon} size={14} accent={false} /></span>` + `<span class="ink-section-title-text">{title}</span>` + 선택적 모노 태그(`F2`, `WINDOWS`).
   - **간격 리듬**: 섹션 상단 `margin-top: 22px` (첫 섹션 `0px`), 하단 `margin-bottom: 8px`, 좌우 패딩 `2px`.
3. **`Row.svelte` (2단 좌측 일직선 정렬 + Inset Divider 개편)**
   - **정렬 계약**: 기존 1줄 인라인 배치를 폐지하고, `.ink-row-body` (`flex: 1 1 0%; min-width: 0; display: flex; flex-direction: column; gap: 2px;`) 안에 `.ink-row-title-line`과 `.ink-row-sub`를 수직 적층한다.
   - **결과**: `label` 길이와 무관하게 모든 행의 설명 시작점이 **좌측 `X = 16px`에 100% 일직선 정렬**된다.
   - **긴 설명 보호**: `sub`는 `white-space: normal; word-break: keep-all; overflow-wrap: anywhere;`를 유지하며(`D-P3-1`), 컨트롤과 16px 간격을 둔 채 우측에 여유 공간을 확보한다.
   - **Inset Divider**: `.ink-row-wrap + .ink-row-wrap::before { content: ''; position: absolute; left: 16px; right: 16px; top: 0; height: 1px; background: var(--ink-row-divider); }` (macOS System Settings 표준).
   - **`subItem` 계층**: `padding-left: 30px` 및 좌측 `16px` 위치에 `2px × 20px` 수직 인덴트 가이드 바(`var(--ink-line-strong)`)로 부모 항목과의 종속 관계를 표현한다.
4. **`Segmented.svelte` (`NSSegmentedControl` 정밀화)**
   - 비활성 옵션 사이 `1px × 12px` 세퍼레이터(`var(--ink-seg-sep)`)를 추가하되, 활성 옵션(`data-state="checked"`)의 좌우 인접 세퍼레이터는 숨긴다.
   - 활성 썸은 라이트에서 `#FFFFFF` + 이중 엣지 그림자, 다크에서 `#343742` + 상단 1px 스페큘러 하이라이트를 사용한다.

### 2.4 신규 디자인 토큰 (`tokens.css` 라이트/다크/prefers-color-scheme 동기화)

| 토큰명 | 라이트 값 | 다크 값 | 용도 |
|---|---|---|---|
| `--ink-tile-bg` | `linear-gradient(180deg, #FFFFFF 0%, #F3F3EE 100%)` | `linear-gradient(180deg, #2D2F37 0%, #23252B 100%)` | `PageHeader` 36×36 스퀘어클 타일 |
| `--ink-tile-border` | `rgba(15, 23, 42, 0.10)` | `rgba(255, 255, 255, 0.10)` | 헤더 아이콘 타일 경계 |
| `--ink-tile-shadow` | `inset 0 1px 0 #FFFFFF, 0 1px 3px rgba(15, 23, 42, 0.06)` | `inset 0 1px 0 rgba(255, 255, 255, 0.08), 0 2px 6px rgba(0, 0, 0, 0.3)` | 헤더 아이콘 타일 입체감 |
| `--ink-header-hair` | `rgba(15, 23, 42, 0.07)` | `rgba(255, 255, 255, 0.07)` | `PageHeader` 하단 구분선 |
| `--ink-row-divider` | `rgba(15, 23, 42, 0.065)` | `rgba(255, 255, 255, 0.07)` | `Group` 내 행 Inset Divider |
| `--ink-seg-sep` | `rgba(15, 23, 42, 0.12)` | `rgba(255, 255, 255, 0.12)` | 세그먼트 비활성 항목 구분선 |
| `--ink-btn-bg` | `linear-gradient(180deg, #FFFFFF 0%, #F9F9F7 100%)` | `#2E3037` | 2차 버튼 표면 |
| `--ink-btn-shadow` | `0 1px 1.5px rgba(15, 23, 42, 0.05), inset 0 1px 0 #FFFFFF` | `inset 0 1px 0 rgba(255, 255, 255, 0.06)` | macOS 푸시 버튼 질감 |

### 2.5 AI Slop 방지 10대 관문 & 검증 계약
1. **주황 잉크 예산**: 화면당 주황(`#FF9F0A` / `#D97706`)은 최대 3곳 이하(사이드바 활성 아이콘 점, 선택 타일 테두리, 실시간 예시/주의 배지)로 제한.
2. **무채색 우선**: 헤더 타일과 섹션 아이콘은 흑연 무채색(`--ink-text` / `--ink-sub`) 기반이며, 기능별 원색 배경 타일을 쓰지 않음.
3. **장식 금지**: 그라데이션 배너, 좌측 컬러 바, 스파클/이모지, 불필요한 pill 남발 금지.
4. **접근성·정적 계약**: `contrast.test.js`(4.5:1 / 3:1), `hardcodedColors.test.js`(하드코딩 색 0건), `D-P3-2`·`D-P3-1`·`D-P1-5`·`D-P2-8`·`D-P2-6` 100% 준수.

---

## 3. 문구(Copy) 전면 정제 표준 및 전 탭 Before → After 매핑표

### 3.1 문구 정제 5대 원칙
1. **어미 단일화(함/음체 100%)**: 모든 부제·행 설명·콜아웃·상태 메시지는 `~함`, `~음`, `~됨`, 또는 간결한 명사구로 통일한다. `~해요`, `~돼요`, `~아요`, `~어요`, `~예요`, `~합니다`, `~습니다`, `~세요`는 `0건`으로 제거한다.
2. **길이 제한**: 행 설명은 가능한 **1줄 ≤ 34자(한글 기준)**로 정제해 2줄 줄바꿈 피로를 줄인다.
3. **라벨 자명화**: `Enter · 더블클릭 하면`, `부드러움`, `나갈 때 보관`, `Esc 키`처럼 동작이 모호한 라벨을 `확정 시 기본 동작`, `프레임 속도`, `종료 시 필기 유지`, `Esc 키 동작`으로 명확히 다듬는다.
4. **설명 누락 보완**: 기존에 설명이 비어 있던 주요 행(`완료 후 동작`, `프레임 속도`, `기본 색상`, `손떨림 보정`, `직선 자동 보정`, `Esc 키 동작`, `테마`, `언어`, `첫 실행 안내`, `설정 백업·복원`)에 1줄 함/음체 설명을 부여해 일관된 밀도를 만든다.
5. **중점(`·`) 절제**: 한 문장 내 중점(`·`) 구분은 최대 2절까지만 허용한다.

---

### 3.2 01 화면 캡처 (`CapturePage` · `page.capture.*`)

| 대상 (i18n 키) | 기존 (Before) | v6 정제안 (After) |
|---|---|---|
| **헤더 부제** *(신규)* | *(없음)* | `영역·빠른 캡처 동작과 자동 경계 인식을 설정함` |
| **섹션 1** (`section.result`) | `결과` | `캡처 결과 · 알림` |
| `capture.result` | `Enter · 더블클릭 하면` / *(설명 없음)* | **확정 시 기본 동작** / `영역 확정 후 Enter·더블클릭 시 실행할 동작` |
| `capture.toastDuration` | `완료 프리뷰 카드` / `우측 하단에 미리보기와 후속 동작을 띄워요 · 마우스를 올리면 멈춰요` | **완료 프리뷰 카드** / `우측 하단에 미리보기 표시 · 커서를 올리면 유지됨` |
| `capture.cursor` | `마우스 커서도 찍기` / `캡처 중 {key} 키` | **마우스 커서 포함** / `캡처 화면에 커서 포함 · 촬영 중 {key} 키로 전환함` |
| `capture.sound` | `찰칵 소리` / `저장되거나 복사될 때 짧은 찰칵 소리를 내요` | **셔터 효과음** / `복사·저장 시 짧은 찰칵음 재생함` |
| `capture.delay` | `지연 촬영` / `단축키를 누른 뒤 메뉴나 팝업이 열릴 시간을 주고 촬영해요 ({key})` | **지연 촬영 대기** / `지연 촬영({key}) 실행 후 지정 시간 뒤 캡처함` |
| **섹션 2** (`section.quick`) | `빠른 캡처 (F2)` | `빠른 캡처` + 태그 `F2` |
| `capture.quickMode` | `F2 눌렀을 때` / `작업 표시줄까지 포함해 커서 화면을 바로 캡처해요` | **캡처 대상** / `작업 표시줄 포함 커서 화면 전체를 즉시 캡처함` *(Mac: `메뉴 막대 포함 커서 화면 전체를 즉시 캡처함` / active: `현재 활성 창을 선택 없이 바로 캡처함` / pick: `커서 아래 창을 강조하고 클릭 시 캡처함`)* |
| `capture.quickResult` | `완료 후 동작` / *(설명 없음)* | **완료 후 동작** / `빠른 캡처 직후 클립보드 복사 또는 파일 저장함` |
| `capture.quickFolder` | `빠른 캡처 저장 위치` / `기본 저장 폴더와 같음` | **저장 위치** / `기본 저장 폴더와 동일함` *(지정 시 축약 경로)* |
| **섹션 3** (`section.smart`) | `자동 영역 인식` | `자동 영역 인식` |
| `capture.element` | `세부 영역까지 찾기` / `끄면 창 전체만 찾아요` | **세부 요소 인식** / `창 내부 버튼·영역까지 인식 · 끄면 창 전체만 찾음` |
| `capture.magnet` | `자동 맞춤` / `Alt 누르는 동안 끔` | **경계 자동 맞춤** / `화면·창 경계에 자동 흡착 · Alt 누르는 동안 해제함` *(Mac: `⌥ 누르는 동안 해제함`)* |
| `capture.excluded` | `찾지 않을 앱` / `느린 앱은 자동으로 창만 찾아요` | **인식 제외 앱** / `반응이 느린 앱은 자동으로 창 단위만 인식함` |

### 3.3 02 화면 녹화 (`RecordingPage` · `page.recording.*` / `page.capture.*`)

| 대상 (i18n 키) | 기존 (Before) | v6 정제안 (After) |
|---|---|---|
| **헤더 부제** *(신규)* | *(없음)* | `영상 화질·해상도·프레임과 마이크 입력을 설정함` |
| **섹션 1** (`section.video`) | `영상 화질 · 해상도` | `영상 · 화질` |
| `record.quality` | `녹화 화질` / `{res} {fps}fps 기준 분당 약 {mb} MB` | **녹화 화질** / `{res} · {fps}fps 기준 분당 약 {mb} MB 예상됨` *(옵션: `선명하게`·`표준`·`가볍게`)* |
| `record.maxResolution` | `최대 녹화 해상도` / `고해상도 화면도 선택한 크기 이하로 줄여 저장해요` | **최대 해상도** / `고해상도 화면도 지정 크기 이하로 자동 축소함` |
| `record.fps` | `부드러움` / *(설명 없음)* | **프레임 속도** / `움직임이 많은 화면은 60fps가 부드럽게 녹화됨` |
| `record.cursor` | `마우스 커서도 녹화` / `강의나 설명 영상에서는 커서를 켜 두면 흐름이 잘 보여요` | **마우스 커서 녹화** / `설명·강의 영상에 마우스 움직임을 함께 기록함` |
| **섹션 2** (`section.audio`) | `소리 · 커서` | `오디오 · 마이크` |
| `record.mic` | `마이크 소리` / `녹화 중 내 목소리를 함께 녹음해요` | **마이크 녹음** / `화면 녹화 시 내 목소리를 함께 녹음함` *(권한 꺼짐 배너: `마이크 접근이 꺼져 있음 · 권한 허용 후 녹음 가능함`)* |

### 3.4 03 그리기·칠판 (`DrawBoardPage` · `page.draw.*`)

| 대상 (i18n 키) | 기존 (Before) | v6 정제안 (After) |
|---|---|---|
| **헤더 부제** *(신규)* | *(없음)* | `화면 판서 펜 설정·보정 방식과 기본 칠판을 관리함` |
| **섹션 1** (`section.pen`) | `펜` | `펜 기본` |
| `draw.color` | `처음 색` / *(설명 없음)* | **기본 색상** / `판서 시작 시 선택되는 기본 펜 색` |
| `draw.width` | `굵기` / `Ctrl+휠` | **기본 굵기** / `판서 중 Ctrl+휠로 실시간 조절함` *(Mac: `⌘+휠`)* |
| **섹션 2** (`section.draw`) | `그리기` | `보정 · 동작` |
| `draw.smoothing` | `떨림 보정` / *(설명 없음)* | **손떨림 보정** / `필기선의 미세한 흔들림을 부드럽게 보정함` |
| `draw.straighten` | `거의 곧은 선은 곧게` / *(설명 없음)* | **직선 자동 보정** / `수평·수직에 가까운 선을 반듯하게 정렬함` |
| `draw.shapeOnHold` | `멈추면 도형으로` / `0.5초 멈추면 바꿀지 물어봐요` · `0.5초 · {undo}로 원래 선` | **정지 시 도형 변환** / `선을 그린 뒤 0.5초 멈추면 도형 변환 제안함` *(auto: `0.5초 정지 시 즉시 변환 · {undo}로 원복함`)* |
| `draw.shapeApply` | `도형 바꾸는 방식` (`묻고 바꾸기`·`바로 바꾸기`) | **변환 방식** (`묻고 변환` · `바로 변환`) |
| `draw.startZoom` | `처음 확대 크기` / `화면에 그리며 휠을 올리면 처음 시작하는 배율이에요` | **판서 시작 배율** / `그리기 중 휠을 올릴 때 처음 적용되는 배율` |
| `draw.keep` | `나갈 때 보관` / `{key}로 다시 열기` | **종료 시 필기 유지** / `마지막 필기를 보관하고 {key}로 다시 불러옴` |
| `draw.esc` | `Esc 키` (`하나씩 닫기`·`바로 나가기`) | **Esc 키 동작** / `열린 패널부터 닫거나 그리기 모드를 즉시 종료함` *(`단계별 닫기`·`바로 종료`)* |
| `draw.rightClickPan` | `확대 중 오른쪽 클릭` / `화면 옮기기 · 다시 우클릭·좌클릭으로 쓰기 복귀 · 확대 전엔 끝내기` | **확대 중 우클릭 이동** / `우클릭 드래그로 화면 이동 · 재클릭 시 판서 복귀함` |
| **섹션 3** (`boardSection`) | `칠판 템플릿` | `칠판 템플릿` |
| `board.defaultTemplate` | `기본 칠판` / `칠판 모드를 열 때 처음 보이는 바탕 · 화면 안에서도 {shortcut}로 바로 바꿀 수 있어요` | **기본 칠판** / `칠판 시작 바탕 지정 · 화면에서 {shortcut}로 즉시 전환함` |
| `board.autoInkColor` | `칠판에 맞는 펜 색 자동 추천` / `어두운 칠판엔 밝은 색, 밝은 칠판엔 짙은 색을 자동으로 골라 잘 보이게 해요` | **칠판 맞춤 펜 색 추천** / `배경 밝기에 맞춰 잘 보이는 펜 색을 자동 선택함` |

### 3.5 04 화면 확대 (`ZoomPage` · `page.zoom.*` / `page.draw.zoom*`)

| 대상 (i18n 키) | 기존 (Before) | v6 정제안 (After) |
|---|---|---|
| **헤더 부제** *(신규)* | *(없음)* | `실시간 확대 배율·추적 방식과 커서 강조를 설정함` |
| **섹션 1** (`section.behavior`) | `확대 배율 · 따라가기` | `확대 배율 · 이동` |
| `zoom.startScale` | `처음 확대 크기` / `실시간 확대({key})를 켜면 이 배율부터 부드럽게 확대돼요` | **시작 확대 배율** / `실시간 확대({key}) 시작 시 적용되는 초기 배율` |
| `zoom.follow` | `커서 따라가기` / `커서가 움직이는 쪽으로 화면이 따라가요` 등 | **화면 추적 방식** / `커서 이동 방향을 따라 화면을 자연스럽게 이동함` *(smooth: `커서가 화면 중앙에 오도록 부드럽게 추적함` / instant: `지연 없이 커서 위치로 화면을 즉시 이동함`, 옵션: `마우스 따라`·`중앙 추적`·`즉시 이동`)* |
| **섹션 2** (`section.cursor`) | `커서 모양 · 화면 공유` | `커서 강조 · 표시` |
| `zoom.cursorStyle` | `커서 모양` / *(설명 없음)* | **커서 강조 모양** / `확대 화면에서 포인터 위치를 돋보이게 표시함` *(타일 부제: `네 모서리 프레임`, `22px 투명 링`, `우하단 주황 점`, `우하단 배율 배지`, `전환 시 펄스 표시`)* |
| `zoom.minimap` | `위치 지도 보이기` / `모서리에 작게` | **위치 지도(미니맵)** / `화면 모서리에 현재 확대 영역 위치를 표시함` |
| `zoom.shareCompat` | `화면 공유 호환 모드` / `화상회의 공유 화면에 확대가 안 보일 때 켜세요` | **화면 공유 호환 모드** `[WINDOWS]` / `화상 회의 공유 화면에 확대가 안 보일 때 활성화함` |
| **하단 콜아웃** | `확대 중에도 한 번에 그리기 · 복귀` / `확대 중 좌클릭하면 그 배율 그대로 바로 그리고, 우클릭하면 그린 선을 지우고 확대 화면으로 돌아가요 · Shift+휠은 아래 창을 스크롤합니다` | **확대 중 원클릭 판서 · 복귀** / `좌클릭으로 화면을 고정해 바로 판서하고, 우클릭으로 지운 뒤 확대 화면으로 복귀함 · Shift+휠로 아래 창 스크롤 가능함` |

### 3.6 05 클립보드 붙이기 (`PinPage` · `PinStyleSection` · `general.pin.*` · `general.topmost.*`)

| 대상 (i18n 키) | 기존 (Before) | v6 정제안 (After) |
|---|---|---|
| **헤더 부제** *(신규)* | *(없음)* | `복사한 텍스트·이미지·색상을 화면 위에 띄우는 노트를 설정함` *(기존 중복 상단 콜아웃은 헤더 부제+우측 키캡으로 흡수해 상단 공간 절약)* |
| **섹션 1** (`general.pin.title`) | `클립보드 붙이기` | `노트 디자인` |
| 샘플 노트 (`sampleNote`) | `{key}로 복사한 메모·색상·캡처를 화면 위에 바로 붙일 수 있어요.` | `{key}로 복사한 메모·색상·캡처를 화면 위에 고정함.` |
| `pin.themeMode` | `디자인 적용` / `텍스트·캡처·색상을 화면에 붙일 때 쓰일 노트 디자인을 골라요` | **디자인 적용 방식** / `화면에 고정할 노트의 테마 적용 규칙을 선택함` |
| 혼합 풀 힌트 / 가드 | `선택한 {n}종을 번갈아 띄워요 · 최소 1개 필요` / `혼합 모드에서는 최소 1개 이상의 디자인을 남겨야 해요` | `선택한 {n}종을 번갈아 적용함 · 최소 1개 유지 필요` / `혼합 모드에서는 최소 1개 이상 선택을 유지해야 함` |
| `pin.imageFrame` | `이미지 프레임` / `스튜디오 윈도우 제외 캡처 이미지 테두리` | **이미지 프레임** / `스튜디오 윈도우를 제외한 캡처 이미지 테두리 스타일` |
| **섹션 2** (`general.topmost.title`) | `창을 맨 위에` `[WINDOWS]` | `창 항상 위` `[WINDOWS]` |
| `topmost.border` | `고정한 창 테두리` / *(설명 없음)* | **고정 창 테두리** / `맨 위에 고정된 창 둘레에 강조 테두리 표시함` |
| `topmost.sound` | `고정할 때 소리` / *(설명 없음)* | **고정 시 효과음** / `창 고정·해제 시 짧은 확인음 재생함` |
| `topmost.pinned` | `고정한 창` / `{n}개` | **현재 고정된 창** / `현재 {n}개 고정됨` |

### 3.7 06 타이머 (`TimerPage` · `page.timer.*` · `timer.settings.*`)

| 대상 (i18n 키) | 기존 (Before) | v6 정제안 (After) |
|---|---|---|
| **헤더 부제** *(신규)* | *(없음)* | `시계 디자인·기본 시간·글꼴 비율과 알림음을 설정함` *(우측: `[타이머 열기]` CTA 유지)* |
| **섹션 1** (`section.face`) | `시계 디자인 · 기본 시간` | `시계 디자인 · 기본 시간` |
| `timer.defaultFace` | `기본 시계 디자인` / `{선택 페이스 설명}` | **기본 시계 디자인** / `타이머를 열 때 기본 표시할 페이스 선택함` |
| `timer.defaultDurationSec` | `기본 시간` / *(기본 시 설명 없음)* | **기본 제한 시간** / `프리셋 선택 또는 초 단위(1~3600초) 직접 입력함` |
| `timer.swissStepMode` | `스위스 초침 1초 스텝` / *(설명 없음)* | **스위스 초침 1초 스텝** / `스위스 페이스 초침을 1초 단위로 끊어 이동함` |
| `timer.excludeFromCapture` | `캡처 · 녹화에서 숨기기` / `Windows 화면 캡처 및 녹화 보호를 이 창에 적용합니다` | **캡처 · 녹화에서 숨기기** / `Windows 캡처·녹화 화면에서 타이머 창을 제외함` *(Mac: `자체 캡처·녹화에서 제외함 (외부 화면 공유 제외 가능)`)* |
| **섹션 2** (`section.typography`) | `글꼴 · 크기 · 배치` | `글꼴 · 화면 배치` |
| `timer.fontId` ~ `layoutFocus` | `숫자 글꼴` · `제목 크기` · `설명 크기` · `설명 정렬` · `화면 비율` *(모두 설명 없음)* | 각 행에 1줄 함/음체 설명 부여(`타이머 숫자 표시에 사용할 서체 선택함`, `활동 제목 텍스트의 표시 배율 조절함`, `활동 안내 문구의 표시 배율 조절함`, `창 너비에 따른 안내 문구 정렬 방식 지정함`, `시계와 설명 영역의 공간 배분 비율 선택함`) |
| **섹션 3** (`section.sound`) | `소리 · 예고 · 종료 알림` | `소리 · 알림` |
| `timer.muted` ~ `endEnabled` | `전체 음소거` · `음량` · `초당 틱 소리` · `종료 예고 알림` · `종료 알림` *(모두 설명 없음)* | 각 행에 1줄 함/음체 설명 부여(`틱·예고·종료 알림 소리를 한 번에 끔`, `타이머 효과음의 재생 볼륨 조절함`, `타이머 진행 중 매초 틱 효과음 재생함`, `종료 전 지정 시점에 예고 알림음 재생함`, `제한 시간 완료 시 종료 알림음 재생함`) |

### 3.8 07 파일·저장 (`StoragePage` · `page.storage.*` · `page.capture.*`)

| 대상 (i18n 키) | 기존 (Before) | v6 정제안 (After) |
|---|---|---|
| **헤더 부제** *(신규)* | *(없음)* | `저장 경로·파일 이름 규칙·이미지 형식과 영역 기록을 관리함` |
| **섹션 1** (`section.folder`) | `저장 위치 · 파일 이름` | `저장 위치 · 파일 이름` |
| `output.folder` | `저장 폴더` / `{경로}` | **기본 저장 폴더** / `{경로}` (monospace) + 배지 `사진 {n}장` |
| `output.dateSubfolder` | `날짜별 폴더에 정리` / `오늘 날짜(예: 2026-11-28) 폴더를 자동으로 만들어 모아요` | **날짜별 폴더 정리** / `오늘 날짜(YYYY-MM-DD) 하위 폴더에 자동 분류함` |
| `output.template` | `파일 이름` / `저장 예시: ...` · `직접 지정한 규칙을 쓰고 있어요` | **파일 이름 규칙** / `저장 예시: {previewName}` *(직접 규칙: `사용자 지정 규칙 적용 중`)* |
| **섹션 2** (`section.format`) | `이미지 화질 · 형식` | `이미지 형식 · 화질` |
| `output.format` | `이미지 파일 형식` / `파일 저장에만 적용돼요 · 복사는 항상 원본 화질` | **이미지 파일 형식** / `파일 저장에만 적용됨 · 클립보드 복사는 항상 원본 유지함` |
| `output.quality` | `이미지 저장 화질` / `PNG는 원본 그대로 저장돼요 (무손실)` · `글자·UI 선명도와 파일 크기의 균형을 고르세요` | **이미지 저장 화질** / PNG: `PNG는 항상 무손실 원본 화질로 저장됨`, JPG·WebP: `글자·UI 선명도와 파일 용량 균형 선택함` |
| `output.scaleMode` | `고해상도 화면 저장 크기` / `화면 크기(1×)는 확대 배율을 줄여 일반 크기 문서에 맞춥니다` | **고해상도 저장 크기** / `1× 선택 시 고DPI 배율을 줄여 일반 문서 크기에 맞춤` |
| **섹션 3** (`section.history`) | `최근 캡처 영역 기록` | `최근 영역 기록` |
| `capture.historyMax` | `영역 기록 보관 개수` / `현재 {count}개 / 최대 {max}개 · 다시 캡처용 영역 좌표만 저장돼요` · `캡처 영역 좌표를 기록하지 않아요` | **영역 기록 보관 개수** / 활성: `현재 {count}개 / 최대 {max}개 · 재캡처용 영역 좌표만 저장함`, 0: `캡처 영역 좌표를 기록하지 않음` |

### 3.9 08 단축키 (`ShortcutsPage` · `ShortcutPresetPicker` · `shortcuts.*`)

| 대상 (i18n 키) | 기존 (Before) | v6 정제안 (After) |
|---|---|---|
| **헤더 부제** *(신규)* | *(없음)* | `전역 단축키와 모드별 화면 안 조작 키를 확인·변경함` *(우측: `[PDF로 받기]` + `[어디서나 / 화면 안]` 탭)* |
| `preset.title` / `preset.sub` | `추천 묶음` / `자주 쓰는 방식에 맞춰 한 번에 바꿔요` | **추천 묶음** (`layout-grid` 아이콘) / `작업 스타일에 맞는 단축키 구성을 한 번에 적용함` |
| 프리셋 3종 설명 | `...바로 열어요` / `...붙여요` / `...찍어요` | `기능 키와 숫자 키로 캡처·그리기·확대를 바로 실행함` / `F1으로 캡처하고 F3으로 화면에 바로 고정함` / `오른손은 마우스에 둔 채 왼손만으로 조작함` |
| 상태 · 배너 · 오류 | `새 키를 눌러요...` / `단축키 {n}개가 겹치고 있어요` / `이 키는 등록할 수 없어요` | `새 키 입력 · Esc 취소 · ⌫ 비우기` / `단축키 {n}개 충돌 발생함` / `이 키는 등록할 수 없음` |

### 3.10 09 일반 (`GeneralPage` · `general.*` · `updateUi.*` · `about.diag.*`)

| 대상 (i18n 키) | 기존 (Before) | v6 정제안 (After) |
|---|---|---|
| **헤더 부제** *(신규)* | *(없음)* | `권한 점검·화면 모양·자동 실행·데이터 및 업데이트를 관리함` |
| **섹션 1** (`checkup.title`) | `점검` (`권한 점검` / `단축키·권한 점검`) · `모든 항목이 준비됐어요` | **권한 · 상태 점검** (`shield-check`) · 요약: `모든 항목 준비됨` / `확인 필요 {n}건` |
| 점검: `screenLabel` | `켜짐 · 화면과 창을 찍을 수 있어요` / `꺼짐 · 찍으려면 권한이 필요해요` | **화면 기록** / `허용됨 · 화면과 창 캡처 가능함` / `꺼짐 · 캡처를 위해 권한 필요함` / `업데이트 후 재허용 필요함` / `재시작 필요 · 권한 변경 후 앱 다시 시작함` |
| 점검: `axLabel` | `켜짐 · 창 찾기와 단축키가 동작해요` | **손쉬운 사용** / `허용됨 · 창 인식과 전역 단축키 동작함` / `꺼짐 · 창 인식과 전역 단축키에 필요함` |
| 점검: `conflictsLabel` | `겹침 없음 · 모든 키를 쓸 수 있어요` / `{app}와 {n}개 겹침` | **단축키 충돌** / `충돌 없음 · 모든 단축키 사용 가능함` / `{app}와 {n}개 충돌함` / `{n}개 충돌 · 키 변경으로 해결 가능함` |
| 점검: `autostartLabel` | `시작 프로그램에 등록 여부` / `켜짐 · 로그인하면 자동으로 켜져요` | **로그인 시 자동 실행** / `켜짐 · 로그인 시 백그라운드 자동 시작함` / `꺼짐 · 필요할 때 직접 실행함` |
| 점검: `micLabel` | `켜짐 · 녹화에 목소리를 담을 수 있어요` | **마이크** / `허용됨 · 녹화에 목소리 포함 가능함` / `미허용 · 녹음 시 권한 허용 필요함` / `꺼짐 · 시스템 설정에서 마이크 허용 필요함` |
| 점검: `fkeyLabel` | `확인됨 · fn 없이 바로 작동해요` | **기능 키 (F1~F3)** / `확인됨 · fn 없이 바로 동작함` / `표준 기능 키 꺼짐 · fn 조합 또는 설정 변경 필요함` / `외장 키보드 감지됨 · fn 없이 동작 여부 확인 필요함` |
| **섹션 2** (`appearance.title`) | `모양` | `화면 · 언어` (`sun-moon`) |
| `general.theme` | `테마` / *(설명 없음)* | **테마** / `시스템 설정을 따르거나 라이트·다크로 고정함` |
| `general.textScale` | `글자 크기` / `설정 창과 안내 문구를 +2px 키웁니다` | **글자 크기** / `설정창과 안내 문구 크기를 +2px 확대함` |
| `general.lang` | `언어` / *(설명 없음)* | **언어** / `앱 메뉴와 안내 문구에 표시할 언어 선택함` |
| **섹션 3** (`startup.title`) | `시작` | `시작 · 안내` (`power`) |
| `general.autostart` | `시작 프로그램에 등록` / `작업 표시줄에 조용히` | **로그인 시 자동 실행** / `로그인 시 작업 표시줄 트레이에서 조용히 시작함` *(Mac: `로그인 시 메뉴 막대에서 조용히 시작함`)* |
| `general.firstRun` | `첫 실행 안내` / *(설명 없음)* | **첫 실행 안내** / `기본 단축키와 핵심 기능 온보딩 카드를 다시 표시함` |
| **섹션 4** (`data.title`) | `데이터` | `데이터 · 기록` (`database`) |
| `general.location` | `설정 위치` / `{종류} · {경로}` | **설정 위치** / `{종류} · {경로}` |
| `general.transfer` | `설정 옮기기` / *(설명 없음)* | **설정 백업 · 복원** / `현재 설정과 단축키를 JSON 파일로 내보내거나 불러옴` |
| `general.logs` | `로그` / `7일 보관 · 창 제목은 남기지 않아요` | **실행 로그** / `최근 7일 보관 · 창 제목과 개인정보는 기록하지 않음` |
| `about.diag` | `문제 보고용 기록 묶기` / `기록·환경·설정을 zip으로 묶어요 · 창 제목과 화면 그림은 넣지 않아요` | **진단 기록 묶기** / `로그·환경·설정을 ZIP으로 묶음 · 화면 이미지 미포함` |
| `general.reset` | `모두 처음으로` / `바꾼 단축키와 설정이 기본값으로 돌아가요` | **모든 설정 초기화** / `변경한 단축키와 설정을 기본값으로 되돌림` |
| **섹션 5** (`updateUi.sectionTitle`) | `업데이트` | `업데이트` (`refresh-cw`) |
| `updateUi.autoLabel` | `자동으로 새 판 확인` / `자동 확인은 실행 시와 약 1시간마다 합니다. 꺼도 '지금 확인'을 누르면 한 번 연결합니다.` | **자동 업데이트 확인** / `실행 시와 1시간마다 확인함 · 꺼도 수동 확인 가능함` |
| `updateUi.versionLabel` | `지금 판` / `v1.5.0` | **현재 버전** / `v1.5.0` *(결과: `최신 버전 사용 중임`, `이미 업데이트 준비 중임`, `작업 종료 후 안내 예정임`, `버전 확인 실패함 · 잠시 후 재시도 필요`, Store: `Microsoft Store에서 자동 업데이트 관리함`)* |

---

## 4. 컴포넌트 변경 명세 & 구현 로드맵 (Phase 0~4)

> 아래 구현 단계는 **이번 PRD 및 계획 시안 승인 후** 실제 코드베이스(`packages/ink-ui`)에 적용하는 실행 로드맵이다.

- **Phase 0 (기반 토큰 & 폰트)**:
  - `c:\Users\User\Desktop\vibecoding\fonts\Paperlogy-7Bold.woff2` → `packages/ink-ui/src/lib/fonts/Paperlogy-7Bold.woff2` 복사 및 `fonts.css` `font-weight: 700` `@font-face` 등록.
  - `tokens.css`에 §2.4 신규 토큰(`--ink-tile-*`, `--ink-header-hair`, `--ink-row-divider`, `--ink-seg-sep`, `--ink-btn-*`)을 라이트·다크·`@media (prefers-color-scheme: dark)` 3곳에 동기화.
- **Phase 1 (공통 컴포넌트 6종)**:
  - `icons.js`: Lucide MIT 정품 22종 추가(`image`, `zap`, `scan-search`, `film`, `pen-tool`, `sliders-horizontal`, `presentation`, `zoom-in`, `mouse-pointer-2`, `compass`, `palette`, `clock`, `type`, `volume-2`, `folder-open`, `file-image`, `history`, `layout-grid`, `camera`, `crop`, `pencil`, `sun-moon`, `power`, `database`, `refresh-cw`).
  - `PageHeader.svelte` 신설.
  - `SectionLabel.svelte` `icon` prop 추가.
  - `Row.svelte` 2단 좌측 일직선 스택 + Inset Divider + `subItem` 인덴트 바 적용.
  - `Segmented.svelte` 비활성 구분선 + 엣지 하이라이트 정밀화.
  - `SettingsWindow.svelte` 사이드바 활성 필·버전 캡슐 스타일 정밀화.
- **Phase 2 (9개 설정 페이지 적용)**:
  - `CapturePage.svelte`, `RecordingPage.svelte`, `DrawBoardPage.svelte`, `ZoomPage.svelte`, `PinPage.svelte`, `PinStyleSection.svelte`, `TimerPage.svelte`, `StoragePage.svelte`, `ShortcutsPage.svelte`, `ShortcutPresetPicker.svelte`, `GeneralPage.svelte`에 `PageHeader`·`SectionLabel icon` 적용.
- **Phase 3 (다국어 `ko`/`en` 동기화)**:
  - `packages/ink-ui/src/lib/i18n/areas/{page,general,settings,shortcuts,timer,update-ui,update,about}.{ko,en}.json` 수정 후 `npm run i18n`으로 재생성.
- **Phase 4 (자동 검증 & 실기기 검수)**:
  - `npm run i18n:check`, `npm test`(`contrast.test.js`, `hardcodedColors.test.js`, `icons.test.js`), `npm run check`, `npm run build` 통과 및 Windows·macOS 양 OS 시각 검수.

---

## 5. 계획 시안 목록 및 자동 검증 결과

> v6 계획 시안([`docs/mockups/settings-v6/`](../mockups/settings-v6/)) 렌더링 및 Playwright 자동 검증 실측 결과.

### 5.1 생성 시안 PNG 목록 (총 13종 · 2× Retina)

| 파일명 | 대상 화면 / 조건 | 핵심 확인 포인트 |
|---|---|---|
| `01-capture.png` | `01 화면 캡처` (Light · Win) | 스퀘어클 헤더 타일 · 섹션 아이콘 3종 · `Row` 2단 좌측 X=16px 정렬 · 함/음체 |
| `02-recording.png` | `02 화면 녹화` (Light · Win) | 예상 용량 · 화질 3단 · 커서 녹화 · 마이크 섹션 아이콘 |
| `03-draw-board.png` | `03 그리기·칠판` (Light · Win) | 8색 스워치 · 슬라이더 · 보정/동작 섹션 |
| `03-draw-board-templates.png` | `03 그리기·칠판` 하단 (스크롤) | 10종 실물 칠판 5×2 피커 · `칠판 템플릿` 아이콘 |
| `04-zoom.png` | `04 화면 확대` (Light · Win) | 5종 커서 강조 타일 · Windows 호환 모드 · 원클릭 판서 콜아웃 |
| `05-clipboard-pin.png` | `05 클립보드 붙이기` (Light · Win) | 중복 콜아웃 제거 · 4탭 실시간 미리보기 · 7종 카드 · 창 항상 위 |
| `06-timer.png` | `06 타이머` (Light · Win) | 4종 실물 타이머 베젤 카드 · `[타이머 열기]` CTA · 글꼴/소리 섹션 |
| `07-storage.png` | `07 파일·저장` (Light · Win) | 경로 모노스페이스 · 파일명 프리셋/앞말/예시 · 형식/화질/기록 |
| `08-shortcuts.png` | `08 단축키` (Light · Win) | `[PDF로 받기]` · `[어디서나/화면 안]` · 추천 묶음 3종 · 그룹 아이콘 |
| `09-general.png` | `09 일반` (Light · Win) | 권한/상태 점검 배지 · 화면/언어 · 시작 · 데이터 · 업데이트 |
| `dark-01-capture.png` | `01 화면 캡처` (Dark · Mac) | 다크 티타늄 스퀘어클 · Inset Divider · macOS 신호등 |
| `dark-09-general.png` | `09 일반` (Dark · Mac) | 다크 모드 대비 · 권한 점검 · 데이터·업데이트 |
| `contact-sheet-v6.png` | `01~09` 전 탭 3×3 요약 | 9개 탭 전체 톤·위계·정렬 일관성 한눈에 비교 |

### 5.2 정량 검증 실측 결과
`node docs/mockups/settings-v6/render-pngs.mjs` 실행 실측 결과:
- **로드 완료 로컬 폰트**: `Freesentation:400, Freesentation:500, Freesentation:600, IBM Plex Mono:400, IBM Plex Mono:500, IBM Plex Mono:600, Paperlogy:600, Paperlogy:700` (`Paperlogy-7Bold.woff2` 포함 전 8개 페이스 로드 확인)
- **콘솔 / 페이지 에러**: `0건` / `0건`
- **깨진 이미지(`img.naturalWidth === 0`)**: `0건`
- **사이드바 세로 오버플로 (`980×680`)**: `0px` (`0건`)
- **4개 뷰포트(`980×680`, `900×600`, `1060×700`, `560×440`) × 4개 대표 화면 가로 오버플로**: `0px` (`0건`)
- **어미 혼용(`~해요`, `~돼요`, `~아요`, `~어요`, `~예요`, `~합니다`, `~습니다`, `~세요`) 검사**: `0건` (전 탭 100% 함/음체 달성)
- **화면당 주황 잉크 사용 요소**: 전 12개 시안 `1~2개` (예산 `≤ 3개` 충족)
