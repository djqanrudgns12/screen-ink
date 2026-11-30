# 슉쇽(ShookShok) 타이머 벤치마킹 · 고도화 로직 · macOS 디자인 시안 5종 제안서

작성일: 2026-12-01 · 대상: `screen-ink` (슉쇽) · 기준: `Tidy-Task-Local` `c3061fe` (v6.1.0) · 상태: **디자인 시안 5종 제작·시각 검수 완료 → 사용자 선택 대기**

> [!NOTE]
> 이 문서와 함께 제작된 5종의 인터랙티브 시안([index.html](../../mockups/timer-v1/index.html))은 프로덕션 Rust/Svelte 코드를 변경하지 않은 상태에서 로직 검증과 심미적 완성도를 확인하기 위한 기준서다. 사용자가 시안을 선택하면 `ink-domain` → `ink-app` → `tauri-plugin-screen-ink` → `packages/ink-ui` 순으로 단계적 구현에 착수한다.

---

## 1. Tidy Task Toolkit v6.1.0 타이머 정밀 감사

### 1.1 최신화 (`git pull`) 결과 및 교훈
- `/Users/bodyking/Desktop/Architecture/Tidy-Task-Local`에서 `git pull --ff-only origin main`을 실행해 **`83f6ceb` (v6.0.0) → `c3061fe` (v6.1.0)** 으로 최신화했다.
- 특히 `dab8efd` (*fix(toolkit): 툴킷 설정 창이 빈 투명 창으로 떠 툴바 클릭·이동을 막던 문제*)에서 확인된 교훈은 슉쇽 타이머 멀티-창 설계에 직접 반영해야 한다:
  - 투명 배경의 독립 Tauri 창(`transparent: true`)은 프런트엔드 렌더링이 예외로 중단될 경우 **화면 가운데 투명한 유령 창이 남아 아래 앱/오버레이 클릭을 전부 가로막는 치명적 결함**을 일으킨다.
  - 따라서 슉쇽 타이머 창은 **모든 루트 뷰를 `svelte:boundary`(에러 경계)로 감싸** 렌더링 예외 시 즉시 불투명 오류 카드 + `[창 닫기]` 버튼을 표시하고, 창을 실제로 `show()` 하기 전 준비 완료 상태를 보장해야 한다.

### 1.2 Tidy Task 타이머 코어 10종 모듈 분석 및 슉쇽 이식 매트릭스

Tidy Task 툴킷의 타이머는 단순 뷰가 아니라 **단조 시계 연산, 극좌표/부피 기하학, Web Audio 오프라인 스케줄러, 다중 모니터 DPI 보정, 4대 반응형 위젯 폼팩터**가 분리된 고성숙 아키텍처를 갖추고 있다.

| 모듈 (`Tidy-Task-Local`) | 핵심 역할 | 성숙도·장점 | 슉쇽(ShookShok) 이식·개선 전략 |
|---|---|---|---|
| `src/lib/timers/engine.js` | `createTimer`, `sampleTimer`, `transitionTimer`, `formatTime`, `sandFraction` | `performance.now()` 단조 시계 기반으로 `setInterval` 누적 오차 원천 차단. 60분 상한·일시정지 중 증감·`runId` 격리 완벽 | **100% 직수입** + `parseQuickDuration` 자연어 시간 파서(`5m`, `90s`, `2:30`) 및 준비 상태 모드 즉시 전환(`switchKind`) 추가 |
| `src/lib/timers/alarmPlan.js` | `alarmPlan` · `createAlarmTracker` | 실행 중 시간 추가(`+1분`)로 경고 구간을 벗어나면 경고를 멈추고, 재진입 시 새로 울리는 상태 기계 | **100% 직수입** (`ink-ui` 순수 모델 + Vitest 회귀 테스트 동반) |
| `src/lib/timers/audio.js` · `soundLibrary.js` | `AudioContext` 미리 예약 재생 · `minimumLoopSeconds` 무음 패딩 · CC0 음원 40종 카탈로그 | UI 프레임 드롭과 무관하게 `ctx.currentTime`으로 정확한 틱·경고·종료 재생, 오프라인 로컬 완결 | **로직 직수입 + 음원 큐레이션**(슉쇽 `R-NET-1` 네트워크 0 준수, 40종 중 macOS/발표 환경에 맞는 고품격 10종 선별 번들 + 마스터 볼륨/`M` 음소거 추가) |
| `src/lib/timers/geometry.js` | `pointAt`, `sectorPath`, `pointerAngle`, `advanceAngle`, `sandHeights` | 바늘 0↔360° 경계 튐 방지(`advanceAngle`), 곡선 유리 내부 단면적 $82 - 75t^2$ 적분 역산 모래 높이 | **100% 직수입** (아날로그 다이얼·모래시계 라이브 SVG 렌더링 핵심 엔진) |
| `src/lib/timers/layout.js` | `classifyTimerSurface`, `computeSmartTypography`, `snapWidgetToMonitorEdges`, `resolveNonOverlappingWidgetBounds` | `card / strip / tile / tall` 4종 폼팩터 분류(±6px 데드밴드), 이진 탐색 폰트 피팅, 자석 도킹, 다중 위젯 계단식 배치 | **핵심 알고리즘 이식** + 슉쇽 `Island` 노치/알약 미니 모드(`pill`)를 5번째 초경량 폼팩터로 통합 |
| `src/lib/timers/windowBounds.js` | `applyTimerWindowBounds` (2-pass 이동/크기 적용) | 4K(200%) ↔ FHD(100%) 이기종 모니터 이동 시 OS 배율 재계산 왜곡 방지 | **100% 이식** (슉쇽 `crates/ink-platform-macos`/`windows` 좌표 규약과 통합) |
| `src/lib/timers/timerDisplayPreferences.js` | `titleScale`, `noteScale`, `noteAlign`, `layoutFocus`, `widgetBounds` 정규화 | 최소화 좌표(`-32000`) 저장 방지 가드 완비 | 슉쇽 `ink-domain::settings` 4종 공통 타이포 규격으로 통합 |
| `src/components/timers/TimerApp.svelte` | 창 상태 머신 (`normal ↔ widget ↔ fullscreen`), 3초 유휴 크롬 숨김 | `winW/winH`와 `mainW/mainH` 분리로 리사이즈 진동 원천 차단 | 슉쇽 `InkClient` 포트 패턴 및 `bits-ui` 접근성으로 재구성 |
| `src-tauri/src/toolkit.rs` | `timer-{id}` 독립 창 생성, `work_window_size` 산정, 원자적 JSON 저장 | 다중 인스턴스 격리 및 창별 독립 수명 | `crates/tauri-plugin-screen-ink/src/timer.rs`로 분리 편입 |

---

## 2. 슉쇽(ShookShok) 전용 타이머 아키텍처 & 로직 고도화 제안

### 2.1 클린 아키텍처 편입 구조
`docs/prd/03-architecture.md`의 계층 규칙(`ink-domain ← ink-app ← adapters ← shell`)을 그대로 따른다:
1. **`crates/ink-domain/src/settings.rs`**:
   - 설정 스키마에 `timer.*` 항목 추가 (`timer.defaultKind`, `timer.defaultDurationSec`, `timer.tickEnabled`, `timer.tickSound`, `timer.warningEnabled`, `timer.warningLeadSec`, `timer.endEnabled`, `timer.endSound`, `timer.volume`, `timer.excludeFromCapture`, `timer.displayScale`).
   - **비영속 프라이버시 계약**: 활동 제목, 활동 메모, 현재 남은 시간, 스톱워치 랩 기록, 창 좌표는 **절대 디스크에 저장하지 않으며 로그에도 남기지 않는다** (`R-LOG-1` 준수).
2. **`crates/ink-app` & `crates/tauri-plugin-screen-ink/src/timer.rs`**:
   - `timer.open` / `timer.new` / `timer.closeAll` 커맨드 제공. 고유 ID(`timer-1`, `timer-2`, …)의 독립 Tauri 창 생성.
   - macOS는 `NSVisualEffectView` vibrancy + 신호등 크롬, Windows는 Mica/Acrylic 반투명 + 자체 ✕ 버튼 지원.
   - **캡처·녹화 제외 토글**: `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)`(Windows) / `NSWindow.sharingType = .none`(macOS)를 창 단위 토글로 노출해, 교사가 수업 중 타이머를 띄워 두고 강의 녹화(`F3`)나 화면 캡처(`F1`)할 때 영상에 타이머가 찍히게 할지 숨길지를 즉석에서 고를 수 있다.
3. **`packages/ink-ui/src/lib/models/timer/`**:
   - 순수 JS 모듈(`engine.js`, `geometry.js`, `alarmPlan.js`, `quickParse.js`, `layout.js`)을 배치해 Node/Vitest 환경에서 OS 의존 없이 100% 단위 검증한다.

### 2.2 Tidy Task 대비 핵심 로직 고도화 6선
1. **단일 단축키 진입(`⌥4` / `Alt+4`) & 준비 중 모드 자유 전환**:
   - Tidy Task는 툴킷 메뉴에서 4종을 골라 띄운 뒤 종류가 고정되지만, 슉쇽은 트레이 팝오버(`TrayPopoverScreen`)와 단일 단축키(`⌥4`)로 바로 창을 띄우고 **준비(Ready) 상태에서는 창 상단 세그먼트로 `디지털 ↔ 아날로그 ↔ 모래시계 ↔ 스톱워치`를 0ms 즉시 전환**한다. 여러 개가 필요하면 `⌘N`/`Ctrl+N`으로 독립 창을 추가한다.
2. **슉쇽 `Island` 노치/알약 연동 (화면 가림 0)**:
   - 기존 `Island.svelte` 규격을 확장해, 일반 창/위젯 외에도 맥 상단 노치 아래 **244×40px 미니 알약 섬**으로 접어 둘 수 있다. 판서(`Alt+1`)·칠판(`Alt+3`) 위에서도 수업 내용을 가리지 않는다.
3. **자연어 빠른 시간 입력 (`/` 키 또는 숫자 클릭)**:
   - 분/초 두 칸 입력 외에 숫자를 클릭하거나 `/`를 누르면 `5m`, `90s`, `2:30`, `15분`을 한 번에 파싱해 즉시 적용한다.
4. **판서·칠판 공존 & 1/100초 크로노그래프**:
   - 타이머 창 `항상 위`가 켜져 있으면 판서·칠판 오버레이 위에서도 떠 있어 수업 흐름을 끊지 않는다. 스톱워치는 Tidy Task의 랩타임 타임라인과 스크롤 고정(과거 기록 열람 중 스크롤 점프 방지)을 그대로 계승한다.
5. **네트워크 0 로컬 오디오 + 무음 시각 펄스**:
   - `R-NET-1`에 따라 모든 효과음은 앱 번들 로컬 파일 + Web Audio 스케줄러로만 재생하며, `M` 키 음소거 시에도 종료 5초 전 테두리 주황 림 & 완료 녹색 피드백으로 무음 발표 환경(도서관·화상회의)에 완벽 대응한다.
6. **즉시 반영 설정(`R-SET-0`)**:
   - 별도 저장/취소 버튼 없이 소리·배율·정렬 변경 즉시 `updateSetting`으로 원자적 반영한다.

---

## 3. 핀터레스트 · macOS 디자인 벤치마킹 & 에셋 전략

### 3.1 레퍼런스 분석 요약
- **Alcove / NotchNook (macOS Dynamic Island)**: 화면을 점유하지 않는 최소 알약 상태와 클릭/호버 시 스프링으로 펼쳐지는 컨트롤 카드의 2단 전환 UX.
- **Minimalist macOS Glass Widget (Pinterest)**: `backdrop-filter: blur(28px) saturate(1.55)` + 1px 스페큘러 상단 테두리 빛 + 넉넉한 여백으로 맥 배경화면 위에 유리처럼 떠 있는 감성.
- **Braun (Dieter Rams) × Teenage Engineering (Pocket Operator/OP-1)**: "Less, but better" 무채색 아노다이징 금속·세라믹 몸체에 단 하나의 주황(`#FF9F0A`) 크라운/인덱스 포인트만 두고 물리적 조작감(노브 회전·스플릿 플립)을 살리는 산업 디자인 언어.
- **슉쇽 그래파이트 v4 (`docs/plans/2026-11-30/settings-renewal-proposal.md`)**: 무채색 90% 이상, 한 화면 주황 3곳 이하 예산, 이모지 0%, 카드 안 카드 중첩 금지, 로컬 번들 글꼴(`Paperlogy`, `Freesentation`, `IBM Plex Mono`) 사용.

### 3.2 "물리 정면 직교 에셋 + 수학적 정밀 SVG" 하이브리드 파이프라인
- AI 이미지 생성 시 숫자·눈금·바늘을 함께 그리면 뭉개지거나 실제 시간 계산과 어긋난다.
- 이를 해결하기 위해 **90도 완전 정면 직교(Orthographic) · 내부 무문자/무숫자/무바늘** 규격으로 **맞춤 하드웨어/유리 PNG 에셋 10종**을 생성하고 ImageMagick 경계 플로드필로 투명 알파를 정제했다(`docs/mockups/timer-v1/assets/`).
- 그 정중앙에 `geometry.js`가 계산하는 **1px 단위 정밀 SVG 눈금·부채꼴·드래그 바늘·부피 비례 모래·3D 스플릿 플립 카드**를 얹어, **하드웨어 실물감과 소프트웨어 수학적 정밀도를 동시에 달성**했다.

---

## 4. 시안 5종 상세 비교 및 최종 추천

통합 비교 런처: [index.html](../../mockups/timer-v1/index.html)

| # | 시안명 · 파일 | 디자인 컨셉 & 핵심 레퍼런스 | 주요 맞춤 에셋 | 강점 · 편의성 특징 | 추천 용도 |
|---|---|---|---|---|---|
| **01** | **어퍼처 프리시전**<br>[01-aperture-dial.html](../../mockups/timer-v1/01-aperture-dial.html) | 슉쇽 6날 조리개 × Leica·Braun 정밀 광학 계측기 (아일랜드 다크 기본) | 흑연 널링 베젤, 보로실리케이트 모래시계 | 숫자 클릭 자연어 입력(`/`, `5m`, `90s`), 조리개 아크 프로그레스, 접이식 우측 인스펙터 | 다크 모드 선호자, 개발/디자인 작업 집중용 |
| **02** | **아일랜드 모프**<br>[02-island-morph.html](../../mockups/timer-v1/02-island-morph.html) | 슉쇽 `Island` × Alcove × NotchNook 3단 스프링 모핑 | 옵시디언 티타늄 링, 사파이어 캡슐 모래시계 | **244×40px 노치 미니 섬 → 확장 카드 → 발표 풀스테이지** 3단 변신, 화면 가림 제로 | **발표·판서·슬라이드 쇼 병행 시 위젯 UX 최강** |
| **03** | **에디토리얼 글래스**<br>[03-editorial-glass.html](../../mockups/timer-v1/03-editorial-glass.html) | macOS 프로스티드 글래스 × Apple Studio 새틴 실버 | 새틴 실버 알루미늄 링, 초투명 유리 모래시계 | **Tidy Task 4종 위젯(`Card·Strip·Tile·Tall`)** + 일반 창 실시간 전환, 모서리 자석 도킹 시뮬 | 맥 데스크톱 상시 플로팅 위젯 선호자 |
| **04** | **택타일 플립 & 로터**<br>[04-tactile-flap.html](../../mockups/timer-v1/04-tactile-flap.html) | Dieter Rams Braun × Teenage Engineering 스플릿 플립 | 알루미늄 플립 섀시(우측 주황 노브), 브라운 사각 다이얼 | **우측 주황 노브 클릭/우클릭/휠로 시간 조절**, 3D 분할 플립 숫자, 압도적 원거리 시인성 | **교실 대형 TV·프로젝터 원거리 가독성 최강** |
| **05** | **스튜디오 포커스 덱**<br>[05-minimal-deck.html](../../mockups/timer-v1/05-minimal-deck.html) | **Tidy Task v6.1.0 완전 승계 × 슉쇽 그래파이트 v4** | 세라믹 스톤 다이얼, **스페이스 그레이 크로노그래프(리마스터)** | 활동 제목·설명 스마트 크기/정렬, 10종 프리셋, ±10초~±10분 5단 독, 3종 소리·랩타임 패널 완비 | **1차 프로덕션 기본 창(올라운더 완성형)** |

### 💡 최종 추천 조합안 (하이브리드 1차 구현 로드맵)
시안 5종 중 하나만 고르셔도 바로 구현 가능하지만, **가장 슉쇽답고 빈틈없는 사용자 경험**을 원하신다면 아래 조합을 1차 구현안으로 추천한다:
1. **기본 창 구조 = 시안 05 (스튜디오 포커스 덱)**: Tidy Task에서 이미 현업 교사·발표자로 검증된 모든 기능(제목·설명·10종 프리셋·5단 증감 독·스톱워치 크로노그래프·소리 세부 설정)을 슉쇽 그래파이트 v4로 빠짐없이 수용.
2. **최소화/위젯 모드 = 시안 02 (아일랜드 모프) + 시안 03 (글래스 4-폼팩터)**: 창을 줄이면 상단 노치 아래 **미니 알약 섬(`pill`)** 또는 **유리 위젯(`card/strip/tile/tall`)**으로 전환되어 판서·녹화 화면을 방해하지 않음.
3. **프리미엄 페이스 옵션 = 시안 01·04 에셋 선택**: 설정에서 기본 스튜디오 덱 외에 `어퍼처 다크` 또는 `브라운 플립` 페이스를 선택할 수 있도록 확장 여지를 열어 둠.
