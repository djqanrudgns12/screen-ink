# 슉쇽(ShookShok) 타이머 v2 벤치마킹 전수조사 · 통합 멀티탭 아키텍처 · 7종 시안 제안서

작성일: 2026-12-01 · 대상: `screen-ink` (슉쇽) · 벤치마킹 기준: `Tidy-Task-Local` `c3061fe` (v6.1.0) · 상태: **4종 확정(어퍼처 · 스플릿 플립 · 버니어 · 스위스) → [정식 PRD v2 (PRD-타이머-고도화.md)](file:///Users/bodyking/Desktop/Architecture/screen-ink/docs/plans/2026-12-01/PRD-타이머-고도화.md)로 격상 완료**

> [!NOTE]
> 사용자 최종 선택으로 **어퍼처(`aperture`) · 스플릿 플립(`flip`) · 버니어(`vernier`) · 스위스(`swiss`)** 4종 페이스가 확정되었습니다. 물리 애니메이션·Lookahead 오디오 싱크·에셋 정규화·Tidy Task 전수 로직·`screen-ink` Rust/Tauri 계약 및 Astra 6.2 xhigh 정밀 검수 결과는 정식 구현 기준서인 **[PRD-타이머-고도화.md](file:///Users/bodyking/Desktop/Architecture/screen-ink/docs/plans/2026-12-01/PRD-타이머-고도화.md)**를 따릅니다.

---

## 1. 핵심 방향 전환 요약 (v1 → v2)

1. **기능·UI/UX 완전 통일 + 멀티탭 전환**:
   - 모든 타이머는 **동일한 상단 타이틀바(시계 디자인 탭 + 핀/캡처 숨김/위젯/전체화면/설정), 활동 제목·바로 밑 활동 설명, 하단 제어·5단계 증감 독, 우측 설정 인스펙터, 위젯 팝오버**를 공유한다.
   - 중앙 시계 무대(`#clockStage`)만 플러그인형 페이스 렌더러(`FACE_FACTORIES`)로 교체되며, 탭을 바꿔도 진행 중인 시간·제목·설명·글꼴·크기 배율이 그대로 보존된다.
2. **수용 2종 개편 (`어퍼처`, `스플릿 플립`)**:
   - `어퍼처`·`스플릿 플립` 모두 상단에 **3열 중앙 정렬 제목 + 바로 아래 활동 설명** 구조를 채택했다.
3. **Tidy Task Toolkit v6.1.0 고도화 로직 전수조사 및 강화 이식**:
   - `layout.js`, `fontMetrics.js`, `timerDisplayPreferences.js`, `alarmPlan.js`, `soundLibrary.js`, `windowBounds.js`, `TimerResizeHandles.svelte`, `WidgetDisplayPopover.svelte`, `toolkit.css`까지 빠짐없이 감사해 이식하고, 특히 **한국어 줄바꿈 방지·제목/설명 독립 글자 크기·글꼴 실측 메트릭·패널 반응형 드로어**를 강화했다.

---

## 2. Tidy Task Toolkit v6.1.0 전수조사 매트릭스

| Tidy Task 모듈 | 핵심 기법 · 설계 의도 | 슉쇽(ShookShok) v2 이식 및 고도화 내용 |
|---|---|---|
| `src/lib/timers/layout.js` | **무진동 분리 측정(`winW/winH` vs `mainW/mainH`)**, 4종 위젯 `±6px/±0.05` 히스테리시스, 14단계 이진 탐색, `18%` 타이핑 성장 히스테리시스, `minCpl` 줄바꿈 폭 상한 | 전수 이식 + **한국어 어절 단위(`word-break: keep-all`) 토큰 기반 줄 수 추정(`estimateWrappedLinesKeepAll`)**, **단일 문장 1줄 유지 바이어스(Anti-Orphan Guard)**, `minCpl` 상향(표준 14자/전체 18자) 강화 |
| `src/lib/timers/timerDisplayPreferences.js` | `titleScale` (`80~160%`), `noteScale` (`80~180%`), 5% 스테퍼 + 4프리셋, `noteAlign` (`auto/center/left`), `layoutFocus` (`balanced/note/timer`), 최소화 `-32000` 좌표 저장 거부 | 동일 규격 채택 + `WidgetDisplayPopover`로 일반 창 인스펙터와 위젯 내부 팝오버 양쪽에서 동일한 5% 스테퍼/프리셋/초기화 제어 |
| `src/lib/toolkit/fontMetrics.js` | 오프스크린 `<canvas>` `200px` 실측으로 `--tk-num-ink / shift / advance / colon / track-min` 5종 CSS 변수 생성 | `font-metrics.js`로 이식 (`IBM Plex Mono`, `Paperlogy`, `Freesentation`, `SF Pro · 시스템` 4종 실시간 실측 + 인스펙터 메트릭 요약 바 제공) |
| `src/lib/toolkit/toolkit.css` | `grid-template-columns: minmax(0,1fr) minmax(0,auto) minmax(max-content,1fr)` 3열 제목 행, `field-sizing: content`, `@container`, `@supports (width: round(down, ...))`, 스크롤 마스크 페이드 | `unified-shell.css`에 전수 이식. `round(down, var(--note-max-h), 1.54em)`로 설명 영역 하단 줄 반짤림 원천 차단 |
| `src/lib/timers/engine.js` · `alarmPlan.js` | `performance.now()` 단조 시계, `runId` 격리, 일시정지/증감 중 경고 스케줄 재계산 | `timer-core.js`에 전수 이식 + 자연어 빠른 입력(`5m`, `90s`, `2:30`, `15분`) 및 카운트다운↔스톱워치 전환 통합 |
| `src/lib/timers/soundLibrary.js` · `audio.js` | `clock/rhythm/light`, `beep/tone/tension`, `bell/calm/bright` 그룹 구조 + 미리듣기 + 정밀 예약 | 그룹화된 `<optgroup>` 셀렉터 + 오프라인 Web Audio 스튜디오 신스 미리듣기 통합(`R-NET-1` 네트워크 0) |
| `src/components/timers/TimerResizeHandles.svelte` | 8방향 리사이즈 핸들, 모서리 `5px` 드래그 임계값(더블클릭 전체화면 충돌 방지) | 프로덕션 Svelte 구현 시 그대로 채택 |
| `src/lib/timers/windowBounds.js` | 2-pass `setPosition + setSize` (4K↔FHD DPI 이동 보정), 자석 도킹(`16pt`/`8pt`), 다중 위젯 계단식 배치 | `crates/ink-platform-macos`·`windows` 및 창 관리 서비스에 편입 예정 |
| `src-tauri/src/toolkit.rs` (`dab8efd`) | 투명 배경 유령 창 결함 교훈 (`svelte:boundary` + 준비 완료 전 숨김/오류 복구 카드) | 모든 타이머 루트 창에 `svelte:boundary` 및 fallback 닫기 버튼 의무화 |

---

## 3. 고도화 핵심 로직 3대 축 상세 설계

### 3.1 제목 · 설명 독립 구조 및 강화 한국어 줄바꿈 방지 엔진 (`smart-layout.js`)
1. **독립 계층(제목 바로 아래 설명)**:
   - 제목이 비어도 설명이 제목 칸으로 흡수되거나 숨겨지지 않는다(`resolveWidgetHeadline`).
   - 제목 행은 `minmax(0, 1fr) minmax(0, auto) minmax(max-content, 1fr)` 3열 그리드 + `field-sizing: content`로 우측 보조 배지/도구 유무와 무관하게 **정확한 수평 중앙**을 유지한다.
   - 설명이 비어 있고 포커스가 없을 때는 `+ 설명 추가` 1줄 필로 접혀 시계 무대 공간을 확보하고, 입력이 있으면 제목 바로 아래에서 스마트 크기로 펼쳐진다.
2. **한국어 줄바꿈 방지 4중 방어선**:
   - **① 가용 폭 극대화**: 표준 창에서 `availNoteWidth = Math.min(safeW - 36, Math.max(660, safeW * 0.92))`, 제목은 `Math.max(160, safeW - 116)` + `(availTitleWidth * 0.94) / titleUnits`로 일반 한국어 제목이 한 줄에 안정적으로 들어가게 한다.
   - **② 한국어 어절 단위(`keep-all`) 시각 폭 계산**: 한글 음절 `0.98em`, 공백 `0.34em`, 좁은 문장부호 `0.38em`, ASCII `0.55em` 정밀 가중치와 공백/어절 토큰 분할(`estimateWrappedLinesKeepAll`)을 적용한다.
   - **③ 단일 문장 1줄 유지 바이어스 (Anti-Orphan Guard)**: 명시적 줄바꿈이 없고 시각 폭이 30유닛(표준) / 36유닛(전체화면) / 24유닛(카드 위젯) 이하인 설명 문장은, `singleLinePx = (availNoteWidth - 22) / (units * 1.04)`로 1줄 피팅 상한을 걸어 1~2단어가 다음 줄로 떨어지는 고아 줄바꿈을 차단한다. (단, 사용자가 `noteScale > 100%`로 명시 확대한 경우 `hardNoteMax`까지 커지고 `text-wrap: balance`로 균형 있게 줄바꿈한다.)
   - **④ 줄 반짤림 차단 CSS**: `word-break: keep-all`, `overflow-wrap: break-word`, 가운데 정렬 시 `text-wrap: balance`, `@supports (width: round(down, 10px, 3px))`로 `max-height`를 `1.54em` 정수배로 내림 정렬한다.
3. **제목·설명 개별 크기 조절 및 화면 비중**:
   - **제목 배율**: `80% ~ 160%` (`5%` 증감 스테퍼 + 프리셋 `작게 85% / 자동 100% / 크게 115% / 더 크게 135%`)
   - **설명 배율**: `80% ~ 180%` (`5%` 증감 스테퍼 + 프리셋 `작게 85% / 자동 100% / 크게 120% / 더 크게 145%`)
   - **설명 정렬**: `자동`(3줄 이상 또는 번호/불릿 목록이면 `left`, 짧은 1~2줄은 `center`) · `가운데` · `왼쪽`
   - **화면 비중 (`layoutFocus`)**: `균형`(기본) · `설명 강조`(노트 높이 비율 상향) · `시계 강조`(시계 무대 공간 극대화)

### 3.2 글꼴 실측 메트릭 & 컨테이너 쿼리 숫자 렌더링 (`font-metrics.js`)
- 글꼴마다 숫자 캡 높이(`ink`), 기준선 치우침(`shift`), 최대 숫자 폭(`advance`), 자간 여유(`trackMin`)가 크게 다르다(Playwright 실측 확인: `IBM Plex Mono` `ink 0.722 / trackMin -0.036` vs `Paperlogy` `ink 0.7754 / advance 0.648 / trackMin +0.0513` vs `Freesentation` `ink 0.776 / shift -0.0043`).
- 폰트 전환 시마다 `document.fonts.load` 완료 후 `200px` 오프스크린 캔버스로 `0123456789:`를 실측하여 5개 CSS 변수(`--tk-num-*`)를 주입하므로, 어떤 글꼴을 골라도 상하 클리핑이나 숫자 맞닿음, 중앙 오프셋이 발생하지 않는다.

### 3.3 창 · 패널 크기 반응형 및 무진동 규격
- **설정 인스펙터**: 너비 `clamp(336px, 31vw, 392px)`, `container-name: timer-settings; container-type: inline-size;` 적용.
- **오버레이 드로어 자동 전환**: `winW < 820 || winH < 480` 또는 랩 타임라인(`252px`)과 인스펙터 동시 열림 시 자동으로 우측 오버레이 드로어(`width: min(360px, calc(100% - 20px))`) + 백드롭으로 전환.
- **컴팩트 컨트롤**: `winW <= 760 || winH < 540` 시 탭 배지·넓은 10분/30초 칩을 자동 축약해 버튼 줄바꿈·잘림 방지.
- **위젯 4종(`card / strip / tile / tall`)**: Zero-Halo Flush 카드 + 호버 플로팅 필(`Aa` 팝오버, 핀, 일반 창 복귀), `< 320×280` 소형 위젯에서는 `WidgetDisplayPopover`를 풀시트(`compact-popover`)로 확장.
- **전체화면**: 포인터 유휴 3초 후 상단 탭/하단 독 자동 숨김.

---

## 4. 7종 시계 디자인 구성안 (수용 2종 개편 + 신규 제안 5종)

통합 비교 갤러리: [index.html](file:///Users/bodyking/Desktop/Architecture/screen-ink/docs/mockups/timer-v2/index.html)

| 구분 | # | 시안명 · 파일 링크 | 디자인 컨셉 & 시각 언어 | 고유 인터랙션 · 에셋 |
|---|---|---|---|---|
| **수용 · 개편** | **01** | **어퍼처 (Aperture Precision)**<br>[01-aperture.html](file:///Users/bodyking/Desktop/Architecture/screen-ink/docs/mockups/timer-v2/01-aperture.html) | 라이카·브라운 아노다이즈드 베젤 × 슉쇽 조리개 링 + 정중앙 대형 숫자 + 상단 제목/설명 통일 배치 | 베젤 외곽 포인터 드래그(`advanceAngle`), 숫자 클릭 빠른 입력, 라이트/다크 어퍼처 베젤 자동 전환 |
| **수용 · 개편** | **02** | **스플릿 플립 (Tactile Split-Flap)**<br>[02-split-flap.html](file:///Users/bodyking/Desktop/Architecture/screen-ink/docs/mockups/timer-v2/02-split-flap.html) | Braun × Teenage Engineering CNC 알루미늄 스플릿 플립 + 상단 제목/설명 통일 배치 | 3D 플립 펄스 카드, 우측 앰버 노브 클릭(`+1분`)/우클릭(`-1분`)/휠(`±10초`) |
| **신규 1** | **03** | **호라이즌 버니어 (Vernier Linear Scale)**<br>[03-horizon-vernier.html](file:///Users/bodyking/Desktop/Architecture/screen-ink/docs/mockups/timer-v2/03-horizon-vernier.html) | Apple Studio × Leica 정밀 CNC 수평 버니어 눈금자 레일 + 대형 폰트-메트릭 숫자 | 수평 레일 슬라이더 직접 드래그로 시간 조절(30분/60분 자동 스케일), 라이트/다크 전용 실사 레일 PNG 2종 |
| **신규 2** | **04** | **스위스 호롤로지 (Swiss Horology)**<br>[04-swiss-horology.html](file:///Users/bodyking/Desktop/Architecture/screen-ink/docs/mockups/timer-v2/04-swiss-horology.html) | Mondaine × Braun BC02 초박형 브러시드 티타늄 베젤 + 바통 인덱스 + 앰버 부채꼴 | 바통 핸드 드래그(`60분` 경계 보존) + 6시 방향 미니멀 디지털 판독 창 (`04-swiss-bezel.png`) |
| **신규 3** | **05** | **스튜디오 쿼츠 모래시계 (Quartz Hourglass)**<br>[05-quartz-hourglass.html](file:///Users/bodyking/Desktop/Architecture/screen-ink/docs/mockups/timer-v2/05-quartz-hourglass.html) | 무인양품 × Apple Studio 붕규산 유리 오브제 + 우측 대형 디지털 판독 | `sandHeights()` 곡선 유리 부피 적분 기반 앰버 모래 흐름 + 실행 중 모래 줄기, 라이트/다크 유리 PNG |
| **신규 4** | **06** | **도트 매트릭스 글래스 (Dot Matrix Slate)**<br>[06-dot-matrix.html](file:///Users/bodyking/Desktop/Architecture/screen-ink/docs/mockups/timer-v2/06-dot-matrix.html) | TE × Braun 무광 그래파이트 알루미늄 모노블록 + 리세스드 블랙 글래스 | 수학적 `5×7` 원형 도트 매트릭스 SVG 숫자(네온 블러 0) + 30-도트 진행 바 + 우측 오렌지 물리 버튼 시작/정지 (`06-matrix-slate.png`) |
| **신규 5** | **07** | **스튜디오 크로노그래프 (Studio Chronograph)**<br>[07-studio-chrono.html](file:///Users/bodyking/Desktop/Architecture/screen-ink/docs/mockups/timer-v2/07-studio-chrono.html) | 스페이스 그레이 와이드 오벌 크로노그래프 + 콘센트릭 60초 눈금 + 랩 타임라인 | 상단 크라운 클릭으로 **스톱워치(`MM:SS.cc`) ↔ 카운트다운(`MM:SS`) 즉시 전환**, 좌/우 푸셔 클릭 연동 (`07-chrono-graphite.png`) |

---

## 5. 프로덕션 편입 계획 (`screen-ink` Rust / Svelte)

사용자 선택 확정 후 다음 순서로 본 코드를 구현한다:
1. **`crates/ink-domain/src/settings.rs`**: `timer.activeTabs`, `timer.defaultTab`, `timer.fontId`, `timer.displayPrefs` (`titleScale`, `noteScale`, `noteAlign`, `layoutFocus`), `timer.soundPrefs` 추가(제목/설명/남은 시간/랩/좌표는 `R-LOG-1` 비영속 유지).
2. **`packages/ink-ui/src/lib/models/timer/`**: 검증된 순수 JS 모델(`engine.js`, `alarmPlan.js`, `geometry.js`, `smart-layout.js`, `font-metrics.js`) 및 Vitest 단위 테스트 추가.
3. **`packages/ink-ui/src/lib/components/timer/`**: 통합 멀티탭 셸 + 선택된 시계 페이스 컴포넌트 + `WidgetDisplayPopover` + `TimerResizeHandles` + `svelte:boundary` 오류 복구 래퍼.
4. **`crates/tauri-plugin-screen-ink/src/timer.rs`**: 다중 독립 창 생성, `windowBounds` 2-pass DPI 이동 보정, 자석 도킹, 캡처/녹화 제외(`WDA_EXCLUDEFROMCAPTURE` / `NSWindow.sharingType = .none`) 연동.
