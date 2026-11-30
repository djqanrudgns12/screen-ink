# 14. 설정창 · 사용 설명서 통합 리뉴얼 (v5 · Studio Graphite)

> 기준 기준선: `origin/feat/foundation` (`0eeaef9`) · 작성일: 2026-12-01  
> 연동 시안: [v5 전체 시안](file:///Users/bodyking/Desktop/Architecture/screen-ink/docs/mockups/settings-v5/00-all-in-one.html) · [선행 감사 추록](file:///Users/bodyking/Desktop/Architecture/screen-ink/docs/plans/2026-12-01/settings-v5-prework-audit.md)

---

## 1. 배경 · 리뉴얼 목표 · 전 세션 통합 매트릭스

### 1.1 문제 정의
현행 슉쇽 설정창(`SettingsWindow.svelte` 6탭: `단축키 · 캡처·녹화 · 그리기·확대 · 일반 · 사용 설명서 · 정보`)과 사용 설명서(`HelpPage.svelte` · `HelpGuideModal.svelte`)는 대규모 기능 추가(타이머 4종, 클립보드 붙이기 7종, 칠판 10종, 실시간 확대 원클릭 판서, 저장 형식·화질 3단)를 거치며 다음 네 가지 구조적 한계에 직면했다.

1. **정보 구조(IA) 과밀과 하위 유목 부족**: `캡처·녹화`에 저장 위치/파일명 규칙이 섞여 있고, `그리기·확대`가 긴 세로 스크롤로 얽혀 있으며, 신규 `클립보드 붙이기(7종)`와 `타이머(19개 설정)`까지 `일반` 탭이나 별도 서랍에 흩어져 사용자가 원하는 기능을 찾기 어렵다.
2. **가독성과 사용감 저하**: `13px` 중심 소형 본문과 조밀한 행 여백으로 고배율(125~150% DPI / Retina) 환경에서 글자가 작게 느껴지고, 저장 형식·화질·1× 축소 같은 프로젝트/출력 커스터마이징 옵션이 빠져 있다.
3. **실소비 중인 백엔드 설정 키 4종의 UI 미노출**: `capture.delay`, `record.cursor`, `draw.startZoom`, `capture.historyMax`가 실제로 Rust/JS 런타임에서 소비되고 있으나 설정 UI가 불완전하거나 누락돼 있다.
4. **사용 설명서 패널 깨짐 현상 및 콘텐츠 결핍**: Outset `box-shadow` 테두리의 스크롤 클리핑, 모달 `translate(-50%, -50%)`의 `.5px` 서브픽셀 블러, 호버 코너 틈새로 패널 경계가 미세하게 깨져 보이며, 다이어그램이 3개 흑백 아이콘에 머물고 실제 화면 사진과 신규 기능(타이머 4종·클립보드 붙이기 7종·칠판 10종·원클릭 확대 판서)이 빠져 있다.

### 1.2 목표 (`G1`~`G5`) 및 비목표

- **`G1` (누락 0% · 직관적 11뷰 유목화)**: 사이드바 스크롤 없이 한눈에 들어오는 `6 기능 + 3 공통 + 2 하단 고정 = 11뷰` 체계로 모든 기존·신규 기능을 100% 수용한다.
- **`G2` (맥 스튜디오 감성 디자인 · AI 슬롭 0%)**: 정밀한 5단계 정수 타이포(`12·13·14·15·22`, 큰 글씨 `+2px`), 내측 `border: 1px solid` + `background-clip: padding-box` 표면 계층, 절제된 주황 잉크(`≤ 3곳/화면`)로 시선 분산을 없앤다.
- **`G3` (초보자 친화 정제 카피 + 프로젝트/출력 제어 강화)**: 장황한 설명을 줄이고 핵심 효용을 한 줄로 정리하며, 이미지 형식(PNG/JPG/WebP)·화질 3단·1× 축소·녹화 화질·예상 용량·파일명 구성 칩·음원 미리듣기를 제공한다.
- **`G4` (사용 설명서 실사진 전면 리뉴얼 + 패널 깨짐 소거)**: 깨짐 3대 CSS/DOM 원인을 영구 제거하고, 2× Retina 실사진 9종 + 인페이지 마스터-상세 전환 + `⌘K` 100% 검색 색인을 제공한다.
- **`G5` (양 OS 실기기 QA 계약 계승)**: 세션 3에서 검증된 5대 UI 회귀 방지 계약(rAF ResizeObserver, 비말줄임 다줄 래핑, 입력 폭 308px, `loading="lazy"` 금지 등)을 표준으로 고정한다.

**비목표(의도적 제외)**: 초보자에게 혼란과 오조작 위험만 키우는 세부 엔지니어링 수치(JPG 1~100 슬라이더, 수동 Mbps 비트레이트, 24fps, 확대 GPU 셰이더 내부 파라미터 `zoom.macMetal`/`zoom.dxgi`, 웹캠/클라우드 업로더)는 설정 UI에 노출하지 않는다.

### 1.3 전 세션 · 신규 PRD 통합 반영 매트릭스

| 출처 세션 / PRD | 확정 커밋 SHA / 기준 | v5 설정창 & 사용 설명서 통합 내역 |
|---|---|---|
| **세션 1 · 타이머 4종 (`640dd1ad`)** | `origin/feat/foundation` `bfc2cd5` | `timer` 전역 키(`⌥4`/`Alt+4`, `later: false`), 4종 페이스(`aperture`·`flip`·`vernier`·`swiss`), 글꼴 4종, 틱 9종·예고 5종·종료 5종 음원 등 **19개 `timer.*` 키**를 전용 `[기능] 타이머` 메뉴 3섹션으로 구조화 + 실물 베젤 텍스처 6종 직접 활용. |
| **세션 2 · 클립보드 붙이기 (`3b9a94cc`)** | `origin/feat/foundation` `1ad9c48` | 용어 통일(`클립보드 붙이기` `⌥5`, `붙인 항목 숨기기·보이기` `⌥6`, `캡처 붙이기`), 확정 **7종 맥 감성 테마 (`01·02·03·05·06·07·10`)**, **`pin.*` 5키**, 4탭 실시간 미리보기를 `일반`에서 분리해 전용 `[기능] 클립보드 붙이기` 메뉴로 승격. |
| **세션 3 · 양 OS 실기기 QA (`169afa37`)** | `origin/feat/foundation` `7a75acf` · `1a94b05` · `0eeaef9` | 도메인 A~H 1~4차 실기기 검증 반영. 설정창 5대 UI 계약(`D-P1-5`, `D-P2-6`, `D-P2-8`, `D-P3-1`, `D-P3-2`)을 v5 표준 스타일 시스템에 영구 통합. |
| **칠판 10종 & 원클릭 확대 (`fd899c0`)** | `origin/feat/foundation` `b6c7cac` · `f56509e` | 실물 10종 칠판 `*-thumb.webp`(밝은 5 + 어두운 5) + `board.autoInkColor`를 `[기능] 그리기·칠판`에 배치, `ZoomDraw ↔ LiveZoom` 원클릭 흐름을 `[기능] 화면 확대`와 설명서 6번에 반영. |
| **캡처·녹화 화질·포맷 (`1cb76bd`)** | `PRD-캡처-녹화-화질-포맷-고도화` | `output.{format, quality, scaleMode, dateSubfolder}` 및 `record.{quality, maxResolution}` 스키마와 PNG 무손실 역설 차단을 `02 화면 녹화`, `07 파일·저장`에 반영. |
| **세션 4 (참고) · 업데이터 Phase 1.5 (`cd371a10`)** | `wt/phase-1.5-updater` 미커밋 diff 참고 | 시작 + 1시간 주기 `update.auto`, `GeneralPage` `[지금 확인]` 인라인 결과(`checkNotice`), `INTERNAL_RUNTIME_KEYS` 내보내기 제외 계약을 `09 일반`, `11 정보`, §3에 호환 수용. |

---

## 2. 설정창 정보 구조(IA) · 11뷰 유목화 및 전 기능 매핑

### 2.1 현행 6탭 → v5 11뷰 재편 원칙
현행 `6탭` 구조를 기능 목적(단위 도구별)과 공통 관리(저장·단축키·시스템)로 분리해 **인지 부하 없이 한 번에 목표 메뉴로 도달**하게 재구성한다. `980×680` 기본 창에서 11개 사이드바 항목의 전체 높이는 사이드바 스크롤 없이 100% 수용된다(실측 `navOverflow = 0px`).

| 구역 | 순서 | 메뉴 ID / 파일 | 제목 | 수용 핵심 기능 (누락 0%) |
|---|---|---|---|---|
| **기능** (6) | `01` | `capture` | **화면 캡처** | Enter/더블클릭 결과, 프리뷰 카드 시간, 커서/찰칵 소리(미리듣기), **지연 시간(`capture.delay`)**, F2 빠른 캡처(대상·결과·폴더), 자동 영역 인식·제외 앱 |
| | `02` | `recording` | **화면 녹화** | **녹화 화질 3단(`record.quality`) + 실시간 예상 용량**, **최대 해상도(`original`/`1080p`/`720p`)**, FPS(30/60), **커서 녹화(`record.cursor`)**, 마이크 토글·장치 선택 |
| | `03` | `draw` | **그리기·칠판** | 펜 처음 색 8종·굵기, 손떨림·직선·0.5초 도형 보정(방식), 필기 보관, Esc 동작, **그리기 시작 배율(`draw.startZoom`)**, 우클릭 이동, **10종 칠판 실물 피커 + 자동 펜 색** |
| | `04` | `zoom` | **화면 확대** | 처음 확대 배율(1.2~3×), 화면 따라가기 3종, 커서 강조 5종 시각 타일, 위치 지도(미니맵), 원클릭 판서·복귀 요약 카드, *(Windows)* 화면 공유 호환 |
| | `05` | `pin` | **클립보드 붙이기** | `pin.themeMode` 4모드, 확정 **7종 노트 테마(`01·02·03·05·06·07·10`)**, 혼합 풀·프리셋·최소 1개 가드, 종류별 배정, `pin.imageFrame`, 4탭 실시간 미리보기, *(Windows)* **창 항상 위(`topmost.*`)** |
| | `06` | `timer` | **타이머** | 3섹션 **19개 `timer.*` 전수**: 4종 실물 페이스, 기본 시간, 스위스 초침, 캡처 제외 / 숫자 글꼴·제목·설명 배율·정렬·화면 비율 / 음량·음소거·틱 9·예고 5·종료 5(미리듣기 포함) |
| **공통** (3) | `07` | `storage` | **파일·저장** | 기본 폴더, 날짜별 하위 폴더, 파일명 입력(308px) + **클릭 구성 칩**·실시간 예시, **이미지 형식(PNG/JPG/WebP)**·화질 3단(PNG 무손실 비활성)·**고해상도 1× 크기**, **최근 기록 개수(`capture.historyMax`)**·비우기 |
| | `08` | `shortcuts` | **단축키** | 프리셋, 그룹 접기/펼치기, 충돌 요약 배너+추천 3개, (macOS) F키 실기 점검 배너, `[어디서나]`(Mac 14 / Win 15)·`[화면 안]`(52) 전환, `[PDF로 받기]` |
| | `09` | `general` | **일반** | OS 상태 점검(Mac 권한 3종 / Win 단축키·시작), 테마, **글자 크기(`general.textScale` 보통/크게 +2px)**, 언어, 자동 시작, 첫 실행 안내, 자동 업데이트+인라인 확인, 데이터 내보내기/기록 묶기/초기화 |
| **하단** (2) | `10` | `guide` | **사용 설명서** | **실사진 9종 3×3 카드 그리드 + 인페이지 마스터-상세 전환**, 첫 실행 안내 버튼, 관련 설정 딥링크 |
| | `11` | `about` | **정보** | 앱 버전(`1.0.0`)·제작(`찰떡쌤`), 업데이트 상태·확인 버튼, 로컬 우선 개인정보 선언, 글꼴/아이콘/오픈소스 크레딧 |

### 2.2 macOS vs Windows OS 조건부 분기표

| 항목 | macOS 노출 및 동작 | Windows 노출 및 동작 |
|---|---|---|
| **창 항상 위 (`topmost.*`)** | **완전 숨김** (`05 클립보드 붙이기` 하단 섹션 미노출) | **`05 클립보드 붙이기` 하단에 `[WINDOWS]` 태그로 조건부 노출** (`border`, `sound`, `releaseAll`) |
| **화면 공유 호환 (`zoom.shareCompat`)** | **숨김** | **`04 화면 확대` 하단에 `[WINDOWS]` 태그로 조건부 노출** |
| **상태 점검 (`09 일반`)** | `화면 기록` · `손쉬운 사용` · `마이크` 3대 권한 점검 + `[열기]` | `단축키·시작 점검` · `마이크 장치` 점검 |
| **단축키 범위 & F키 배너 (`08 단축키`)** | 전역 `어디서나 14` (`topmost` 제외) · `F1~F3` Fn 점검 배너 표시 | 전역 `어디서나 15` (`Alt+T` 포함) · Fn 배너 숨김(단, 외장 키보드 검증 시 표시) |
| **타이머 캡처 제외 안내** | *자체 캡처·녹화 제외 적용(외부 화면공유 앱은 제외되지 않을 수 있음)* | *Windows 화면 캡처 및 녹화 보호를 타이머 창에 적용합니다* |
| **보조 키 표기** | `⌘` · `⌥` · `⇧` · `⌘K` | `Ctrl` · `Alt` · `Shift` · `Ctrl+K` |

---

## 3. 설정 스키마 계약 · 키 승격 · 숨김 키 정책 (`settings.rs`)

### 3.1 기존 미노출 실소비 키 승격 4종
감사 결과, 아래 4개 키는 이미 백엔드/프론트엔드에서 실제로 읽고 동작하나 설정창에 없거나 불완전하므로 v5에서 정식 UI를 부여한다.

| 설정 키 | 타입 · 허용값 · 기본값 | 실제 소비 근거 | v5 배치 |
|---|---|---|---|
| `capture.delay` | `IntSet(&[3, 5, 10])`, 기본 `3` | `crates/ink-app/src/quick.rs:135` 지연 찍기 초 카운트다운 | `01 화면 캡처 › 결과 · 프리뷰` |
| `record.cursor` | `Bool`, 기본 `true` | `crates/ink-app/src/record.rs:266` 녹화기 커서 포함 여부 전달 | `02 화면 녹화 › 영상 · 화질` |
| `draw.startZoom` | `NumSet(&[1.25, 1.5, 1.75, 2.0, 3.0, 4.0])`, 기본 `1.75` | `packages/ink-ui/src/lib/ink/inkEngine.js:735, 1136` `nextZoomStep()` | `03 그리기·칠판 › 보정 · 그리기 동작` |
| `capture.historyMax` | `IntRange(0, 50)`, 기본 `20` | `crates/ink-app/src/capture.rs:1477` 최근 범위 보관 상한 (`0`/`10`/`20`/`50` UI 제공) | `07 파일·저장 › 최근 캡처 보관` |

### 3.2 화질·포맷 및 신규 UX 편의 키 추가 계약

| 신규 키 | 규칙(`Rule`) · 기본값 | UI 동작 및 제약 |
|---|---|---|
| `output.format` | `Choice(&["png", "jpg", "webp"])` *(Phase 4까지 `webp` 비활성)*, 기본 `"png"` | 파일 저장 전용. 클립보드 복사는 항상 무손실 원본 유지 |
| `output.quality` | `Choice(&["sharp", "balanced", "compact"])`, 기본 `"balanced"` | `png` 선택 시 **"PNG는 항상 손실 없는 원본 화질로 저장돼요"** 안내와 함께 비활성화 |
| `output.scaleMode` | `Choice(&["native", "logical1x"])`, 기본 `"native"` | OS 공통(macOS Retina & Windows HiDPI). 혼합 DPI 걸침·미지 배율 시 원본 안전 폴백 |
| `output.dateSubfolder` | `Bool`, 기본 `false` | 저장 시 `{folder}/YYYY-MM-DD/` 하위 폴더 자동 생성 |
| `record.quality` | `Choice(&["high", "standard", "compact"])`, 기본 `"standard"` | 비트레이트 계수(`0.12`/`0.08`/`0.05`, 1~16Mbps) & 분당 예상 MB 실시간 표시 |
| `record.maxResolution` | `Choice(&["original", "1080p", "720p"])`, 기본 `"1080p"` | 종횡비 유지 상한 다운스케일 (세로 화면 대응) |
| `general.textScale` | `Choice(&["normal", "large"])`, 기본 `"normal"` | `normal`(본문 `14px`) / `large`(전체 `+2px`, 본문 `16px`) 즉시 반영 |

### 3.3 의도적 숨김 내부 상태 키 (`INTERNAL_RUNTIME_KEYS`)
설정 UI에 노출하지 않고 JSON 내보내기/가져오기(`settings export/import`)에서도 제외(참고 세션 4와 동일 규약)하는 내부·기기 종속 키 목록:
- 온보딩·권한 이력: `onboarding.done`, `onboarding.step`, `mac.hadScreenPerm`, `mac.hadAxPerm`, `keyboard.fkeyVerified`, `record.firstHintDone`
- 최근 편집/기기 로컬 캐시: `annotate.style`, `annotate.font`, `board.recentTemplates`, `board.lastLightTemplate`, `board.lastDarkTemplate`
- 업데이트 저널: `update.snooze`, `update.lastCheckAt`, `update.lastReleaseSeq`, `update.inflight`, `update.coexistenceNotified`
- 진단/내부 실험 플래그: `capture.evidence`, `capture.singleSurface`, `capture.predictPreview`

---

## 4. 맥 감성 스튜디오 디자인 시스템 (v5) & QA 회귀 방지 계약

### 4.1 창 · 레이아웃 규격
- **창 크기**: 기본 **`980 × 680 px`** (최소 `760 × 540`, 대형 `1060 × 700` 대응). v4(`920×660`) 대비 폭 `+60px`로 2×2 타이머·4×2 노트 카드·10종 칠판 5×2 배열이 답답함 없이 호흡한다.
- **사이드바**: 고정 **`224px`** (`@container settings-win (width < 880px)`에서 `204px`, `< 700px`에서 `58px` 아이콘 레일). 11개 항목이 `980×680` 높이 내에서 **스크롤 없이(`navOverflow = 0px`)** 배치된다.
- **단일 시선 축 콘텐츠 칼럼**: `.ink-page-inner { max-width: 660px; margin: 0 auto; }`로 시선이 좌우로 흩어지지 않는다.
- **상단 안전 간격**: `.ink-win-controls`를 `top: 10px; right: 12px;`에 두고 `.ink-page-head`에 **`padding: 36px 32px 14px`** 를 부여해 우측 상단 액션 버튼(`[첫 실행 안내 다시 보기]`, `[< 전체 목록]`)이 창 제어 버튼과 절대 겹치지 않는다.

### 4.2 타이포그래피 & 표면 계층 토큰
- **폰트 스택**: 제목 `Paperlogy` (500·600) · 본문 `Freesentation` (400·500·600) · 숫자/키/경로 `IBM Plex Mono` (400·500, `tabular-nums`).
- **5단계 정수 스케일 (`--font-bump: 0px` 보통 / `2px` 크게)**:
  - `--fs-xs`: `12px` (`14px`) — 배지·키캡·보조 라벨
  - `--fs-sm`: `13px` (`15px`) — 행 부제·사용 순서·팁·버튼 라벨
  - `--fs-base`: `14px` (`16px`) — 행 주 라벨·사이드바 항목·카드 제목
  - `--fs-md`: `15px` (`17px`) — 섹션 제목·검색 입력
  - `--fs-lg`: `22px` (`24px`) — 페이지 제목
- **인라인 키캡**: `.ink-inline-kbd { height: 18px; vertical-align: middle; margin: -1px 2px 0; }`로 본문 줄간격을 방해하지 않는다.
- **표면 & 경계 규칙**: 바깥 그림자 링(`box-shadow: 0 0 0 1px`) 대신 **내측 `border: 1px solid var(--ink-card-border)` + `background-clip: padding-box`** 를 모든 그룹·카드·타일에 일괄 적용한다.
- **색상 & 주황 잉크 예산**: 라이트(`#ECECE8` 사이드바 / `#F6F6F3` 캔버스 / `#FFFFFF` 카드) · 다크(`#16171A` / `#1C1D21` / `#232429`). 세그먼트·토글·기본 버튼은 먹색(`#18181B` / `#F7F8FA`)을 사용하고, 시그니처 주황(`#FF9F0A` / `#D97706`)은 **화면당 3곳 이하**(활성 아이콘 점, 선택된 비주얼 타일 테두리, 실시간 예시 경로/겹침 점)로 엄격히 제한한다.

### 4.3 세션 3 실기기 QA 5대 회귀 방지 계약 (필수 계승)
1. **`D-P3-2` (`SettingsWindow`)**: `ResizeObserver` 콜백은 반드시 `requestAnimationFrame`으로 병합(coalesce)하여 `undelivered notifications` 콘솔 경고를 0건으로 유지한다.
2. **`D-P3-1` (`Row`)**: `.ink-row-sub`에는 `white-space: normal; word-break: keep-all; overflow-wrap: anywhere;`를 고정해 긴 부제가 가로 말줄임으로 잘리지 않게 한다.
3. **`D-P1-5` (`CapturePage`/`StoragePage`)**: 파일 이름 입력 박스는 `width: min(308px, 100%)`를 보장하고, 영문 `900×600`에서도 6버튼 Segmented가 잘리지 않는다.
4. **`D-P2-8` (`WebKit lazy 금지`)**: Tauri/WebKit 뷰포트 안의 모든 `<img>`(칠판 10종·타이머 4종·사용 설명서 9종)에 `loading="lazy"`를 **절대 사용하지 않는다**.
5. **`D-P2-6` (`560×440` 소형 창 대응)**: `@container settings-win (width < 700px)`에서 모든 행은 제어부 우측 정렬 래핑(`.ink-row { flex-wrap: wrap }`)하고, 그리드는 2열로 축소해 가로 오버플로 0px를 지킨다.

---

## 5. 11개 전체 메뉴별 상세 명세 (UI · 카피 · 키)

| 메뉴 | 섹션 | 행 라벨 & 초보자 정제 카피 | 컨트롤 & 옵션 | 연결 키 / 비고 |
|---|---|---|---|---|
| **01 화면 캡처** | 결과·프리뷰 | **Enter · 더블클릭 하면** — *범위를 확정한 뒤 바로 이어질 기본 동작이에요* | 3단 (`복사` · `저장` · `둘 다`) | `capture.result` |
| | | **완료 프리뷰 카드** — *우측 하단에 미리보기와 후속 동작을 띄워요 · 마우스를 올리면 멈춰요* | 6단 (`끔`·`3초`·`5초`·`10초`·`15초`·`직접 닫기`) | `capture.toastDuration` |
| | | **마우스 커서도 찍기** — *캡처 중 C 키로도 바로 켜고 끌 수 있어요* | 토글 스위치 | `capture.cursor` |
| | | **찰칵 소리** — *화면이 찍혔을 때 짧은 효과음을 들려줘요* | `[▶ 미리듣기]` + 토글 스위치 | `capture.sound` |
| | | **지연 찍기 대기 시간** — *`⌥F1`을 누른 뒤 실제로 찍힐 때까지 기다리는 시간이에요* | 3단 (`3초` · `5초` · `10초`) | **`capture.delay` (승격)** |
| | 빠른 캡처(F2) | **F2 눌렀을 때** / **완료 후 동작** / **빠른 캡처 저장 위치** | 3단(`화면 전체`·`활성 창`·`창 고르기`) / 3단 / `[열기][바꾸기]` | `capture.quick{Mode,Result,Folder}` |
| | 자동 영역 인식 | **세부 영역까지 찾기** / **자동 맞춤** / **찾지 않을 앱** | 토글 / 토글 / 태그 칩 목록 + `[추가]` | `capture.{element,magnet,excluded}` |
| **02 화면 녹화** | 영상·화질 | **녹화 화질** — *선명함과 파일 용량 사이의 균형을 골라요* | 3단 (`선명하게` · `표준` · `가볍게`) | **`record.quality` (신규)** |
| | | **최대 녹화 해상도** — *4K 모니터에서도 알맞게 줄여 가볍게 저장해요* | 3단 (`원본 크기` · `1080p` · `720p`) | **`record.maxResolution` (신규)** |
| | | **초당 프레임** — *화면 움직임이 많은 영상에는 60fps가 부드러워요* | 2단 (`30 fps` · `60 fps`) | `record.fps` |
| | | **커서도 녹화** — *영상 안에 마우스 화살표 움직임을 함께 담아요* | 토글 스위치 | **`record.cursor` (승격)** |
| | | *(정보 띠)* **현재 예상 용량** — `1080p · 30fps` 기준 실시간 MB/분 계산 표시 | 읽기 전용 배지 (`~42 MB/분` 등) | — |
| | 소리·마이크 | **내 목소리 함께 녹음** → *(조건부 하위)* **사용할 마이크** | 토글 → 장치 선택 드롭다운 | `record.mic`, `record.micDevice` |
| **03 그리기·칠판** | 펜 기본 | **처음 색** (8색 스워치) / **처음 굵기** (`⌘+휠` 실시간 조절 안내) | 8색 원형 칩 / 슬라이더 `1~30 px` | `draw.color`, `draw.width` |
| | 보정·동작 | **떨림 보정**(`끔`·`약`·`강`) / **거의 곧은 선은 곧게**(±4°) / **멈추면 도형으로**(0.5초) → **도형 바꾸는 방식**(`묻고`·`바로`) / **나갈 때 필기 보관** / **Esc 키 동작** / **처음 확대 배율** / **확대 중 오른쪽 클릭** | 세그먼트·토글·선택 목록 | `draw.{smoothing,straighten,shapeOnHold,shapeApply,keep,esc,rightClickPan}` + **`draw.startZoom` (승격)** |
| | 칠판 (`⌥3`) | **기본 칠판 템플릿 (10종)** / **배경에 맞춰 펜 색 자동 추천** | 실물 `.webp` 5×2 그리드 + 토글 | `board.defaultTemplate`, `board.autoInkColor` |
| **04 화면 확대** | 확대 화면·조작 | **처음 확대 크기** (`1.2×`~`3×`) / **화면 따라가기** (`마우스 따라`·`부드럽게`·`바로 이동`) / **커서 강조 모양** (5종 시각 타일) / **위치 지도(미니맵)** | 세그먼트 · 5종 타일 · 토글 | `zoom.{startScale,follow,cursorStyle,minimap}` |
| | 원클릭 동작 카드 | `좌클릭 → 고정 후 즉시 판서` · `우클릭 → 지우고 실시간 확대 복귀` · `⇧+휠 → 아래 앱 스크롤` 요약 | 정보 카드 (설정 없음 안내) | `ZoomDraw ↔ LiveZoom` |
| | *(Windows)* | **화상 회의 앱과 호환 모드** — *Zoom·Teams에서 화면이 어둡게 보이면 켜세요* | `[WINDOWS]` 토글 | `zoom.shareCompat` |
| **05 클립보드 붙이기** | 노트 디자인(7종) | **디자인 적용 방식** (`단일`·`순차 혼합`·`랜덤 혼합`·`종류별`) / **7종 맥 감성 노트 디자인** (`01 타호`·`02 옵시디언`·`03 버터`·`05 미스트`·`06 스튜디오`·`07 세이지`·`10 라벤더`) + 프리셋(`전체 7종`·`라이트 6종`·`파스텔 4종`)·최소 1개 가드 / **이미지 프레임** (`자동`·`노트 프레임`·`없음`) / **실시간 4탭 미리보기** (`텍스트`·`이미지`·`투명 PNG`·`색상`) | 세그먼트 · 7종 카드 · 드롭다운 · 라이브 노트 목업 | `pin.{themeMode,theme,mixPool,kindThemes,imageFrame}` |
| | *(Windows)* | **고정한 창 테두리**(`끔`·`2px`·`4px`·`6px`) / **고정할 때 소리** / **지금 고정한 창** `[모두 풀기]` | `[WINDOWS]` 섹션 | `topmost.{border,sound}` |
| **06 타이머** | 기본 시계·모양 | **기본 시계 모양** (`어퍼처`·`스플릿 플립`·`버니어`·`스위스` 실물 베젤/섀시 4종) / **기본 제한 시간** (`1·3·5·10·15·30분` + 숫자) / **스위스 초침 움직임** / **캡처·녹화에서 숨기기** | 4종 실물 카드 · 칩 · 토글 | `timer.{defaultFace,defaultDurationSec,swissStepMode,excludeFromCapture}` |
| | 화면 글꼴·배치 | **숫자 글꼴**(`IBM Plex Mono`·`Paperlogy`·`Freesentation`·`시스템`) / **제목 크기**(80~160%) / **설명 크기**(80~180%) / **설명 정렬**(`자동`·`가운데`·`왼쪽`) / **화면 비율**(`균형`·`설명 강조`·`시계 강조`) | 드롭다운 · 슬라이더 · 세그먼트 | `timer.{fontId,titleScale,noteScale,noteAlign,layoutFocus}` |
| | 소리·알림 | **음량·전체 음소거** / **초당 틱 소리** (9종 + `[▶]`) / **종료 예고 알림** (5종 + `[▶]` + **예고 시점** + **예고 길이**) / **종료 알림** (5종 + `[▶]`) | 슬라이더 · 토글 · 드롭다운 + 미리듣기 | `timer.{volume,muted,tickEnabled,tickSound,warningEnabled,warningSound,warningLeadSec,warningDurationSec,endEnabled,endSound}` |
| **07 파일·저장** | 위치·이름 | **기본 저장 폴더** `[열기][바꾸기]` / **날짜별 폴더에 정리** / **파일 이름 형식** (`min(308px, 100%)` 입력 + `[+날짜]` `[+시각]` `[+순번]` + 실시간 예시) | 버튼 · 토글 · 입력+칩 | `output.{folder,dateSubfolder,template}` |
| | 형식·화질 | **이미지 저장 형식**(`PNG`·`JPG`·`WebP 예정`) / *(조건부)* **이미지 화질**(`선명`·`균형`·`가볍게`, PNG 시 무손실 안내) / **고해상도 화면 크기**(`원본`·`1× 표준`) | 세그먼트 · 무손실 안내 띠 | **`output.{format,quality,scaleMode}` (신규)** |
| | 최근 보관 | **최근 캡처 기록 보관**(`0`·`10`·`20`·`50개`) / **지금 쌓인 최근 기록 비우기** | 드롭다운 · `[기록 지우기]` | **`capture.historyMax` (승격)** |
| **08 단축키** | 툴바·그룹 | `[어디서나]` / `[화면 안]` 범위 탭 · `[PDF로 받기]` · 프리셋(`슉쇽 기본`·`맥 표준 친화`) · `[모두 접기·펼치기]` · 실시간 충돌 배너(주황 점 + 추천 3개) · (macOS) `F1~F3` 점검 카드 | **모든 항목 활성화(`준비 중` 뱃지 0건)** | `catalog-v1.json` 100% 반영 |
| **09 일반** | 점검·화면·데이터 | **권한/상태 점검** / **테마** / **글자 크기(`보통 14px` · `크게 16px`)** / **언어** / **로그인 실행** / **첫 실행 안내** / **자동 업데이트**(1시간 주기 + `[지금 확인]` 인라인 결과) / **설정 위치·옮기기·진단 묶기·초기화** | 상태 배지 · 세그먼트 · 토글 · 버튼 | `general.{theme,textScale,lang,autostart}`, `update.auto` |
| **10 사용 설명서** | 3×3 + 상세 | 실사진 9종 카드 그리드 → 인페이지 마스터-상세 전환 + `[첫 실행 안내 다시 보기]` | 실사진 배너 · `[< 전체 목록]` · 딥링크 | §6 상세 명세 |
| **11 정보** | 정보·크레딧 | 버전·제작(`찰떡쌤`), 업데이트 요약+`[지금 확인]`, 외부 전송 0 로컬 우선 안내, 글꼴(`SIL OFL 1.1`)·오픈소스 크레딧 | 히어로 카드 · 상태 배지 · 라이선스 보기 | `AboutPage` |

---

## 6. 사용 설명서 (`HelpPage` · `HelpGuideModal`) 전면 리뉴얼

### 6.1 현행 패널 깨짐 3대 CSS/DOM 근본 원인 및 영구 수정

| 원인 번호 | 현행 파일 · 위치 | 결함 메커니즘 | v5 영구 수정 계약 |
|---|---|---|---|
| **C-1** | `tokens.css:40`, `HelpGuideModal.svelte:221-229` | `--ink-group-ring: 0 0 0 1px #DDDDD8` (바깥쪽 shadow)를 가진 `<HelpDiagram>`·목록이 `overflow-y: auto; padding-right: 2px;` (좌·상·하 여백 `0px`) 컨테이너에 들어가 외곽선 1px이 클리핑됨 | 모든 패널/카드는 바깥 shadow 링 폐지, **내측 `border: 1px solid var(--ink-card-border)` + `background-clip: padding-box`** 고정 및 스크롤 내부 사방 패딩 확보 |
| **C-2** | `HelpGuideModal.svelte:136-140` | `left: 50%; top: 50%; transform: translate(-50%, -50%)`가 홀수 px 높이에서 `.5px` 반픽셀 좌표로 떨어져 1px 테두리·키캡을 흐리게 만듦 | 설명서 상세 보기를 **인페이지 마스터-상세 전환**으로 교체해 모달 중첩 제거. `⌘K` 검색 등 필요한 모달은 `display: grid; place-items: start center;` 정렬 사용 |
| **C-3** | `HelpPage.svelte:208-246` | 카드가 `border: 0` + 바깥 shadow인 상태에서 `:hover` 시 배경색만 변해 라운드 코너 모서리에 회색 이음새(halo) 발생 | 카드 자체에 `border: 1px solid` + `background-clip: padding-box` + 호버 시 테두리·배경 동시 미세 전환 |

### 6.2 실사진 중심 UX 구조 & 통합 검색 (`settingsSearch.js`) 100% 확장
- **카드 그리드 (`10-guide.html`)**: 3열(`width < 880px` 2열) 9종 카드. 각 카드 상단에 **`16:9` 2× Retina 실사진 배너(`loading="lazy"` 금지)**, 하단에 제목·단축키 키캡·정제된 1줄 요약을 배치한다.
- **인페이지 상세 뷰 (`?detail=<id>`)**: `[< 전체 목록]` 상단 복귀 버튼 + 고해상도 실사진 스테이지(`① ② ③` 콜아웃 핀) + 번호 순서 3단계(`[[키캡]]` OS 자동 변환) + 알아 두면 좋은 팁 2개 + `[관련 설정 열기]` 딥링크 + `[기능 바로 실행]` CTA.
- **`settingsSearch.js` 확장**: 기존 8개 중 3개만 등록됐던 사용 설명서 색인을 **9종 전수 + 11뷰 전 설정 항목(25개 설정 그룹 + 9개 설명서 = 34개 색인 엔트리)** 으로 확장해 `⌘K` 검색만으로 설명서 상세 화면까지 1클릭 이동한다.

### 6.3 사용 설명서 9종 실기능·실사진 상세 매핑

| # | 가이드 ID · 제목 | 실사진 에셋 (`docs/mockups/settings-v5/assets/guides/`) | 핵심 포함 동작 & 콜아웃 (`①②③`) | 연동 설정 메뉴 |
|---|---|---|---|---|
| `1` | **화면 캡처 · 찍기 3종** (`F1`) | `guide-01-capture.webp` (`26.4 KB`) | ① 영역 선택 + 크기 배지(휠 넓히기·`⌥` 미세 맞춤) · ② 툴바 · ③ 완료 프리뷰 카드(`PNG/JPG` 전환) | `01 화면 캡처` |
| `2` | **찍은 뒤 표시 · 붙이기** (`⌘C`) | `guide-02-annotate.webp` (`24.3 KB`) | ① 모자이크 가림·사각형·화살표 · ② 저장 전 캡처 붙이기 · ③ `Enter` 즉시 복사 후 `⌘V` | `01 화면 캡처` |
| `3` | **화면 녹화 · 화질 최적화** (`F3`) | `guide-03-record.webp` (`36.8 KB`) | ① 상단 다크 경과/일시정지/중지 막대 · ② 마이크·`1080p` 배지 · ③ 분당 예상 용량 | `02 화면 녹화` |
| `4` | **화면에 그리기 · 도형 보정** (`⌥1`) | `guide-04-draw.webp` (`23.3 KB`) | ① 화면 멈춤 툴바(`펜·형광·도형·글자·칠판`) · ② 0.5초 도형 보정 · ③ `⌥⇧1` 필기 보관 | `03 그리기·칠판` |
| `5` | **10종 칠판 · 스마트 고대비** (`⌥3`) | `guide-05-board.webp` (`28.8 KB`) | ① 실물 밝은 5+어두운 5 템플릿 · ② 자동 펜 색 추천 · ③ `W`/`K` 빠른 전환 | `03 그리기·칠판` |
| `6` | **실시간 확대 · 원클릭 판서** (`⌥2`) | `guide-06-zoom.webp` (`32.4 KB`) | ① 휠 1~8×(`⇧+휠` 아래 스크롤) · ② 좌클릭 즉시 고정 판서 · ③ 우클릭 확대 복귀 | `04 화면 확대` |
| `7` | **클립보드 붙이기 · 7종 노트** (`⌥5`) | `guide-07-pin.webp` (`32.6 KB`) | ① 확정 7종 디자인(글자·코드·이미지 액자·색상 예시) · ② 적용 4모드·`⌥6` 숨기기/보이기 | `05 클립보드 붙이기` |
| `8` | **타이머 4종 · 스튜디오 시계** (`⌥4`) | `guide-08-timer.webp` (`37.6 KB`) | ① 실물 4종 페이스(`어퍼처·플립·버니어·스위스`) · ② 틱 9/예고 5/종료 5음 · ③ 캡처 제외 | `06 타이머` |
| `9` | **단축키 · 파일·권한 한눈에** (`?`) | `guide-09-shortcuts-help.webp` (`29.8 KB`) | ① `?` 한 장 요약·충돌 추천 3개·PDF · ② 권한/F키 1초 점검 · ③ `⌘K` 검색·개인정보 `.zip` | `08 단축키` / `09 일반` |

---

## 7. 에셋 제작·최적화 파이프라인 및 번들 용량 예산

1. **스튜디오 배경 2종 (`assets/studio-bg-{light,dark}.webp`)**: 1280px 폭 WebP(라이트 `5.0 KB` / 다크 `10.7 KB`, 합계 **`15.7 KB`**). 단색 알라바스터·매트 티타늄 톤으로 AI 슬롭 0%.
2. **실물 제품 그래픽 (`assets/product/`)**: 앱 번들 기존 리소스 재활용(`boards/*-thumb.webp` 10종 `14.5 KB`, `timer/*.webp` 6종 `167.6 KB`). 신규 중복 제작 0%.
3. **사용 설명서 실사진 9종 (`assets/guides/guide-01`~`09.webp`)**: `640×360` 논리 해상도(`1280×720` Retina 2×), `cwebp -q 86 -m 6` 무손실급 압축.
   - 장당 실측 범위 **`23.3 KB ~ 37.6 KB`** (장당 예산 `≤ 80 KB` 대비 47% 이내), **9장 총합 `262 KB`**.
4. **배포 시 최적화**: Svelte 앱 실제 구현(`Phase 3`) 시 `docs/mockups/settings-v5/assets/guides/*.webp`를 `packages/ink-ui/src/lib/assets/guides/`로 편입해 Vite 정적 해시 인라인/번들링하며, 전체 바이너리 증가폭은 **약 `262 KB` 이하**로 제한한다.

---

## 8. 구현 로드맵 (Phase 0~4) · 검증 및 합격 기준

### 8.1 단계별 구현 로드맵
- **Phase 0 (기반 토큰 & 깨짐 소거)**: `tokens.css`에서 `--ink-group-ring` outset 제거 → `border: 1px solid` + `background-clip: padding-box` 전환, `general.textScale`(`--font-bump: 2px`) 배선, `Row.svelte`·`SettingsWindow.svelte` QA 계약 반영.
- **Phase 1 (11뷰 사이드바 · 라우팅 분리)**: `SettingsWindow.svelte`를 11뷰로 확장하고 기존 `CapturePage`·`DrawZoomPage`·`GeneralPage`에서 `RecordingPage`·`ZoomPage`·`PinPage`·`TimerPage`·`StoragePage` 컴포넌트 분리(`PinStyleSection.svelte` 이관 포함).
- **Phase 2 (승격 4키 · 화질 6키 · 타이머 19키 배선)**: `settings.rs`에 `output.{format,quality,scaleMode,dateSubfolder}`, `record.{quality,maxResolution}`, `general.textScale` 추가(하위 호환 + `INTERNAL_RUNTIME_KEYS` 내보내기 제외), `capture.delay`·`record.cursor`·`draw.startZoom`·`capture.historyMax` UI 연결, 타이머 4종 19키 설정 페이지 & Web Audio 미리듣기 배선.
- **Phase 3 (사용 설명서 9종 실사진 & 통합 검색)**: `HelpPage.svelte` 실사진 카드 그리드 + 인페이지 마스터-상세 전환(`HelpGuideModal` 제거 또는 그리드 중앙화), `help.ko.json`/`help.en.json`·`settingsSearch.js` 34항목 확장.
- **Phase 4 (다국어 `ko`/`en` · 시각/실기기 검증)**: 영문 길이 기준 `900×600` 잘림 0건 확인, macOS·Windows 실기기 검수.

### 8.2 시안 자동·시각 검증 결과 (완료 기준선) & 실앱 합격 게이트
v5 시안(`docs/mockups/settings-v5/render-pngs.mjs`) 기준 아래 정량 검증을 100% 통과했으며, 실앱 구현(`Phase 0~4`)도 동일 기준을 합격 게이트로 삼는다.
- 콘솔/페이지 에러 `0`건 · 깨진 이미지 `0`건
- 사이드바 `980×680` 세로 스크롤 오버플로 `0px` (`navOverflow = 0`)
- 4개 창 크기(`980×680`, `900×600`, `1060×700`, `560×440`) × 라이트/다크/큰 글씨(+2px) 가로 오버플로 `0px`
- 로컬 번들 폰트 3종(`Freesentation`, `Paperlogy`, `IBM Plex Mono`) 로드 완료
- 화면당 주황 잉크 요소 `≤ 3`개 (`08-shortcuts` 최대 3, 타 화면 0~2개)
- 실앱 추가 게이트: `cargo test` · `cargo clippy -- -D warnings` (macOS + Windows 크로스) · `npm run build` · 양 OS 실기기 스크린샷 육안 확인 통과.
