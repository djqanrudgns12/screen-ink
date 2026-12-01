# 16. 스마트 캡처 v3 — 자기 창·저대비 분할 레이아웃·미세 위치 의도 인식·전역 디버깅 고도화 PRD (v3.2)

2026-12-01 · PRD v3.2 (전역 코드 조사 · 15건 미적중 픽셀/JSON 부검 · 수치 시뮬레이션 반영판) · 기준선 `feat/foundation`  
선행 문서: [02-smart-logic.md](02-smart-logic.md) · [08-smart-capture.md](08-smart-capture.md) · [10-design-system.md](10-design-system.md) · [14-settings-and-guide-renewal.md](14-settings-and-guide-renewal.md)  
자문 및 교차 검수 근거: `Astra xhigh 6.2 (gpt-6.2-astra, xhigh)` 코드 기반 자문 + 프로젝트 전역 23개 모듈 정밀 감사 + `bench/recog/cases` 287점 전수 부검 및 `SIM 1~3` 시뮬레이션

> **우선순위 규약**: F1 범위 캡처(및 F2 창 고르기 · F3 녹화 범위 고르기가 공용하는 인식·융합·공간 의도·입력 동기화 계층)에 관해 [02-smart-logic.md](02-smart-logic.md) 및 [08-smart-capture.md](08-smart-capture.md)와 충돌하거나 보강된 사항은 본 문서가 우선한다. 단, "F1 진입 직후 커서 이동 전 기본 강조 = 커서 모니터 전체(작업 표시줄 포함)" 확정 원칙은 그대로 유지한다.

---

## 0. 배경 · v3.1 자체 검수 교정 대장 · 정량 합격선

### 0.1 해결해야 할 3대 핵심 결함 축
1. **슉쇽(ShookShok) 자체 창 통창·내부 영역 인식 및 정지 프레임 일관성 결함**
   - 사용자가 슉쇽 설정 창(`980×680`, Studio Graphite 라이트/다크)이나 타이머·핀·업데이트 창을 F1으로 캡처할 때, 자체 창이 통창으로 잡히지 않고 바탕화면이나 뒤 창 요소가 유령처럼 투과된다.
   - macOS에서는 ScreenCaptureKit 필터가 자기 앱 전체를 배제하고 일부 핀·타이머만 예외로 넣어, 설정·업데이트 창 자체가 정지 이미지에서 누락된다.
2. **저대비 현대 UI · 분할 패널 · 미세 커서 위치 의도 탐색 미숙**
   - 왼쪽 사이드바만, 오른쪽 본문만, 카드 묶음만, 행만, 스위치만, 혹은 창 통으로를 커서 위치와 휠·클릭으로 매끄럽게 고르려 할 때, 저대비 단차(`ΔY = 4..14`) 누락·30만 화소 예산 중단·비대칭 `IoU ≥ 0.90` 병합 증발·200% DPI 4px 보더 안쪽 스냅·T-교차 감점·드래그 속성 오판으로 원하는 후보가 사슬에서 빠지거나 Top-1이 어긋난다.
3. **전역 조사로 드러난 라이브 회귀 및 상호작용·마감 결함 (총 23건)**
   - 단일 표면 전환 중 F2 창 고르기 입력이 통째로 먹지 않는 라이브 회귀(`BUG-M01`), 트랙패드 미세 스크롤 휠 폭주(`BUG-U01`), 좌클릭 Down→Up 사이 비동기 `refresh()` 경쟁 조건(`BUG-U02`), Windows 200% Unaware 창의 UIA `0.5x` 좌표 미보정(`BUG-M05`), ROI 단계 `v_ready` 스냅 비활성 버그(`BUG-M06`)까지 한 번에 청산한다.

### 0.2 v3.1 → v3.2 자체 검수 및 시뮬레이션 교정 대장 (5대 핵심 교정)

초안 v3.1을 코드와 벤치마크 실측 데이터에 대입해 전수 재검증한 결과 아래 5가지 설계 결함을 발견하고 즉시 교정했다.

| 교정 번호 | v3.1 가정 / 초안 내용 | 실측 / 시뮬레이션에서 드러난 결함 | v3.2 확정 교정 |
|---|---|---|---|
| **교정 1** | `cases` 287점 Top-3 ≥ `99.0%` (285/287) 목표 | 15개 미적중 지점을 PNG·JSON 수준으로 전수 부검한 결과 **7개 지점**(`rb01/02/03/12/19 · 문단` 5개 = UIA 텍스트 아래 27px 허공 순백 `Y=255` 무신호 영역, `rb04/18 · 목록 첫 행` 2개 = `400px` ListView 바깥 옆 TreeView까지 삐져나온 비클립 `truth.w=720` 픽스처 한계)은 정보이론상 관측 불능 상한임을 증명함.<br/>즉, 불변 `cases/`(287점)의 **수학적 최대 상한은 `280/287 = 97.56%`**이고 나머지 8건은 100% 해결 가능함. | `cases` 합격선을 **272점 무회귀 + 전체 Top-1 ≥ `96.9%`(278/287) · Top-3 ≥ `97.2%`(279/287)** 및 **관측 가능 280점 기준 Top-1 ≥ `99.3%` · Top-3 ≥ `99.6%`**로 정밀 분리·확정. |
| **교정 2** | `is_structural_duplicate`를 `IoU >= 0.85` 전제로 분기 | `SIM 2` 시뮬레이션에서 WinUI ComboBox의 4px 대칭 포커스 패딩(`161×40` vs `153×32`)은 작은 컨트롤이라 **`IoU = 0.760 < 0.85`**로 떨어져 래퍼 병합이 누락됨을 발견(`rb06` 감점 요인). | `IoU >= 0.85` 전제를 폐기하고 **무차원 변 이동량 + 띠(`strip`) 근거 검사**로 일반화: 대칭/전면 인셋(`gap < max(16물리, 14*scale)` 또는 4변 모두 `<= max(8물리, 6*scale)`)이면서 띠 안에 `Cut`/독립 평탄 면/상호작용 컨트롤이 없으면 크기와 무관하게 병합. |
| **교정 3** | 외곽 스냅(`snap_rect`)이 첫 기울기 경계에 정지 | `rb01`/`rb12`의 `카드 단추 2`·`확인란` PNG 프로파일 실측 결과, `2px CSS`(= 200%에서 `4px` 물리 두께: `[255, 135, 135, 135, 135, 255]`) 보더 안쪽에서 바깥으로 스캔할 때 보더 내벽(`padding-box`)에 걸려 `edge_err = 4px > 2px`로 실패함 규명. | **`border_ring_snap` 신설**: 4변 바깥쪽에 배경과 대비되는 폭 `1..=ceil(3 * scale)` 물리 px의 균일 색/휘도 보더 링이 감지되면 내벽이 아닌 **바깥쪽 `border-box` 외곽선**으로 스냅(`edge_err 4px → 0px`). |
| **교정 4** | `dpi.rs:5` 가정("UIA는 정상, MSAA만 보정") 유지 | `rb12-win32`(200% 모니터 위 Unaware Win32 창) JSON 전수 확인 결과, UIA `elements` 전부가 `0.5x` 논리 좌표(`(111, 275, 360, 19)` 등)로 수집되어 `목록 첫 행`·`트리 뿌리 항목`·`첫 탭` 3건이 모두 실패하고 창 좌상단에 유령 박스를 형성함 확인. | `uia.rs`에 창 DPI 가상화 판별(`classify_space` 적용)을 도입하고, `recog::normalize_virtualized_elements` 도메인 안전망으로 과거 사례(`rb12-win32`) 및 혼합 배율 호스트까지 완전 구제. |
| **교정 5** | `Shift` 색 토글과 `Shift+클릭` 병합·`Ctrl+Z` 복원 병존 | `CaptureOverlay.svelte:1891`이 `Shift` 누름 즉시 `HEX↔RGB`를 뒤집고, `captureSync.js:770` `GestureDown`에 `shift`가 없으며, `Ctrl+Z`는 주석 라우트(`CaptureOverlay.svelte:1880`)가 선점해 영역 복원을 삼킬 위험 확인. | ① `HEX↔RGB`는 **순수 `Shift` 단독 탭(`keyup` 시점 무클릭·무드래그·무조합키)**으로 전환, ② `GestureDown` 스키마에 `shift: Option<bool>` 추가, ③ `Ctrl+Z` 모달 우선순위: `annotTool == None && annotHistory.isEmpty`일 때 `Selector::undo_confirmed_rect()` 실행. |

### 0.3 정량 합격선 (Success Metrics — v3.2 보정)

| 평가 묶음 | 지표 | 현행 기준 | v3.2 목표 합격선 | 비고 |
|---|---|---|---|---|
| **기존 기준선** (`bench/recog/cases`, 287점) | 점별 무회귀 / 전체 Top-1 / Top-3 | Top-1 **94.8%** (272/287)<br/>Top-3 **95.1%** (273/287) | **기존 272점 0건 하락** +<br/>전체 Top-1 ≥ **96.9%** (278/287)<br/>전체 Top-3 ≥ **97.2%** (279/287) | 관측 불능 픽스처 7점 제외 **280점 중 99.3%+ / 99.6%+** |
| **기존 기준선** 경계 정밀도 | 평균 경계 오차 & `≤ 1 물리 px` 비율 | 평균 **0.64 px** | 평균 **≤ 0.35 px** · `≤ 1px` **≥ 96%** | `border_ring_snap`으로 200% DPI `2px→0px` 단축 포함 |
| **신규 `RB-21`** 자기 창 캡처 (설정·타이머·핀·업데이트) | 6단 계층(통창/좌패널/우패널/카드/행/컨트롤) | 미측정(사실상 실패) | **Top-1 ≥ 95%**, **Top-3 = 100%**<br/>뒤 창 유령 0건 · 자체 UIA/AX 0회 | 라이트/다크, 58/204/224px 레일, 100/150/200% DPI |
| **신규 `RB-22`** 저대비·분할 레이아웃 | 순수 `W+V` 모드(`SelfDOM OFF` 강제) | 미측정 | **순수 `W+V` Top-1 ≥ 90%**, **Top-3 ≥ 98%** | `ΔY=4..10` 면, `1..3px` 선, 그라데이션·ClearType 음성 방어 |
| **신규 `RB-23`** 복합 가림 + 봉인 `holdout` | 앞면 오염·가시 복원 | `holdout` **92.7%** (`ho-occluded` **62.5%**) | **뒤 창 오선택 0건**, **순수 V 앞창 경계 오염 0건**, `ho-occluded` 대폭 상승 | 9+ 가림막, 십자 가시, 색 유사 앞뒤 창 |
| **성능·안정성 예산** | 첫 강조 / 이동 p95 / 4K 전처리 / 메모리 | 이동 p95 **1.6 ms** (합성) | 준비 후 첫 강조 **≤ 25 ms**, 이동 **p95 ≤ 5.0 ms**, 4K 전처리 **≤ 40 ms**, 100 ms 멈춤 **0회** | 4K 모니터당 인식기 피크 **≤ 96 MiB**, 종료 후 0 MiB 반환 |

---

## 1. 기존 15개 미적중 지점 전수 부검 및 자체 시뮬레이션 검증

### 1.1 `bench/recog/cases` (287점) 현행 미적중 15건 전수 부검표

현행 `recog-replay` 실행 결과(`Top-1 272/287 = 94.8%`, `Top-3 273/287 = 95.1%`)에서 실패한 15개 점을 PNG 픽셀 프로파일과 JSON `windows`/`elements`/`children`으로 100% 해부한 결과는 다음과 같다.

| # | 사례 ID | 라벨 | 커서 `at` / `truth` | 현행 (`IoU`, `steps`) | 실측 픽셀 · JSON 부검 근거 | 근본 원인 & 판정 분류 | v3.2 해결 메커니즘 & 예상 결과 |
|---|---|---|---|---|---|---|---|
| **1~5** | `rb01`, `rb02`, `rb03`, `rb12`, `rb19` | `rb01 · 문단` | `(4776,532)` / `(4464,432,624,200)`<br/>(`rb12`: `(1872,1064)` / `(1248,864,1248,400)`) | `0.060~0.081`, `fail` | `rb01.m1.png` 검증: UIA 텍스트 노드는 `(4464,434,621,71)` (`y=505` 종료). 커서 `at.y=532`는 아래 **27px 순백(`RGB(255,255,255)`) 여백**. `truth` 4변 `[-3..+4]` 전 구간 균일 `255`. | **픽스처 관측 불능 상한 (5건)**<br/>(픽셀 경계 0, UIA 박스 0) | 현행 `cases/` 불변 원칙상 상한(보존). 신규 HTML 카드/문단은 DOM 또는 테두리로 분리. |
| **6~7** | `rb04`, `rb18` | `목록 첫 행` | `(4333,312)` / `(3973,303,720,18)` | `0.553`, `fail` | `rb04.m1.png` 검증: ListView `H` 자식 창이 `(3972,281,400,200)`(`x=532`에 `Y=100` 회색 외곽선 존재, 우측은 `Y=240` 대화창 바닥 + 인접 TreeView). `elements`는 가시 폭 `398` + 열 조각만 제공. | **픽스처 정답 비클립 상한 (2건)**<br/>(인식기는 실제 가시 행 `398×18`을 정확히 적중 중) | `398×18` 가시 행 출력이 실사용 정답이므로 과적합 예외/상한 분리 유지. |
| **8** | `rb11-tip` | `도구 설명` | `(4135,289)` / `(4080,280,110,19)` | `0.206`, `steps=1`, `edge=0` | `windows[0]`이 `tool: true, topmost: true, rect: (4080,280,110,19)`, `elements=[]`, `children=[]`. Top-3 안에는 있으나 V 내부 글자 조각이 Top-1을 빼앗음. | **알고리즘 결함 (1/8)**<br/>(소형 `tool` 창 우선순위 부재) | **`w.tool && area <= 8000·scale²` 시 창 우선 규칙** (`steps=1 → 0`, `IoU=1.000`). |
| **9** | `rb06` | `디스플레이 확장` | `(5187,453)` / `(5111,437,153,32)` | `0.400`, `fail` | `rb06.m1.png`: ComboBox 4변 휘도 `[242, 228, 251]`/`[251, 203, 242]` (`ΔY=14/23/9 < GRAD_THRESHOLD=24`). UIA는 `(5107,433,161,40)`(4px 패딩)과 내장 텍스트 `(5123,443,103,19)`만 제공 → V 미검출로 내장 텍스트가 승리. | **알고리즘 결함 (2/8)**<br/>(`GRAD_THRESHOLD=24` 누락 + 소형 컨트롤 래퍼 미병합) | **`WeakEdge` + Hit-Zone #8 컨트롤 우선 + 무차원 래퍼 병합** (`steps=0`, `IoU=1.000`). |
| **10~11** | `rb12` | `rb01 · 카드 단추 2`<br/>`rb01 · 확인란` | `단추2`: `(864,680,240,72)`<br/>`확인란`: `(1376,1344,48,48)` | `0.859`, `fail`<br/>`0.694`, `fail` | 1x(`255,255,255 -> 135,135 -> 255` & `83,83`)와 동일 도안의 200% 배율 → **`4px` 물리 두께 외곽선**! V 스냅이 안쪽 `padding-box`에 걸려 4변 모두 `4px` 안으로 축소(`edge_err=4px > 2px`). | **알고리즘 결함 (3~4/8)**<br/>(다중 px 외곽선 내벽 스냅 — `rb01/02/03/19` 8건도 2px 오차 유발) | **`border_ring_snap` 외벽 스냅** (`steps=0, IoU=1.000, edge_err=0px` + 기존 8건도 `2px → 0px` 정밀화). |
| **12** | `rb14` | `rb14 · 영상 틀` | `(4432,223)` / `(4248,120,368,207)` | `0.838`, `fail` | `rb14.m1.png`: 전체 영상 플레이어 `368×247` 내부 `y=327` 경계 왼쪽 60%가 어두운 면 단차 **`19 → 23` (`ΔY=4`)**이라 강경계 지지율 미달로 `368×207`과 하단 바(`368×40`) 분리가 누락됨. | **알고리즘 결함 (5/8)**<br/>(저대비 어두운 분할선 미검출) | **`WeakStep(T=4)` + 로컬 서브루트 XY-Cut** (`steps=0, IoU=1.000`). |
| **13~15** | `rb12-win32` | `목록 첫 행`<br/>`트리 뿌리 항목`<br/>`첫 탭` | `(222,549,720,37)`<br/>`(1104,509,117,38)`<br/>`(223,958,99,41)` | `0.083`, `fail`<br/>`0.013`, `fail`<br/>`0.005`, `fail` | 200% 모니터 위 Unaware Win32 창 `(171,130,1858,1509)`. `H children`은 `2x` 물리 좌표인데 **UIA `elements` 전부가 `0.5x` 논리 좌표**(`(111,275,360,19)`, `(552,255,59,19)`, `(112,479,50,21)`)로 들어옴! `2x` 환산 시 `(222,550,720,38)`, `(1104,510,118,38)`, `(224,958,100,42)`로 정답과 1px 이내 일치! | **알고리즘/DPI 결함 (6~8/8)**<br/>(`dpi.rs:5` `"UIA는 정상"` 전제 오류 + UIA 가상화 미보정) | **`uia.rs` 가상화 판별 + `recog::normalize_virtualized_elements`** (`3건 모두 steps=0` 전환!). |

> **결론**: 기존 287점 중 관측 불능 픽스처 7건을 제외한 **알고리즘 결함 8건(`rb11-tip`, `rb06`, `rb12 ×2`, `rb14`, `rb12-win32 ×3`) 전부를 v3.2 메커니즘으로 직접 격파**할 수 있으며, 8건이 통과할 경우 전체 점수는 **280/287 (97.6%)**에 도달한다.

### 1.2 핵심 수식·임계값 자체 수치 시뮬레이션 검증 결과 (`SIM 1~3`)

구현 전 수식의 오탐·미탐 위험을 검증하기 위해 Python 정량 시뮬레이션을 수행해 전 임계값을 캘리브레이션했다.

| 시뮬레이션 | 검증 대상 | 테스트 시나리오 및 수치 결과 | 도출된 설계 확정 사항 |
|---|---|---|---|
| **`SIM 1`**<br/>(`WeakEdge` & Veto) | 8px 접선 적분 + `T=max(4, 3σ+2)` + 7/8 접선 점유율 + 단조 계단 기각(`Monotonic Staircase Veto`) | • **양성 10/10 통과**: Studio Graphite 라이트(`235→245` SNR 2.63, `245→233→255` SNR 2.63, 1px 행선 `255-238-255` SNR 4.47) · 다크(`23→29` SNR 1.58, `29→36` SNR 1.84, 1px 행선 `36-41-36` SNR 1.32, 2px@200% SNR 1.32) · 3px@200% 보더(2.63) · `rb06` ComboBox(2.37) · `rb14` 영상 분기(`19→23` `ΔY=4`, **SNR 1.05**)<br/>• **음성 4/4 기각**: 그림자 램프(`-2/px` veto), 8bit 계단 밴딩(`-4 every 3px` veto), Mica `±2` 디더링 노이즈(0건), ClearType 텍스트 획(접선 3/8 < 7/8 기각) | `ΔY=4` 최소 경계(`rb14` 및 다크 행선 `ΔY=5`)까지 포착하면서 그림자/밴딩/디더링/글꼴 오탐 0% 달성을 위해 `8px` 접선 평균 고정소수점 합 + `7/8` 점유율 + `Monotonic Staircase Veto` 조합 확정. |
| **`SIM 2`**<br/>(구조적 중복 vs 비대칭 분할) | 레일·헤더·상태바 보존과 대칭 래퍼 병합 | • **비대칭 보존 4/4**: 58px 레일(`IoU 0.941`), 58px 헤더(`0.915`), VS Code 48px 액티비티바(`0.963`), 36px 상태바(`0.970`) 모두 분할 마디 유지.<br/>• **래퍼 병합 보정**: `800×120` vs `790×110`(`5px` 인셋, `IoU 0.905`) 병합 PASS. 단, `161×40` vs `153×32`(`4px` WinUI 포커스 링)는 **`IoU 0.760 < 0.85`**로 실패하여 `IoU >= 0.85` 전제를 제거한 **무차원 변-델타 판정**으로 교정. | `IoU` 하한선 의존을 버리고 **최대 변 이동량 `gap` + 이동 변 개수(`1..=2` vs `3..=4`) + 빠진 띠(`strip`) 내 `Cut`/평탄 면/컨트롤 근거 유무**로 판정 통일. |
| **`SIM 3A / 3B`**<br/>(`XY-Cut Q` & Hit-Zone & 떨림) | `Q = 0.40L+0.25J+0.20F+0.15B` + `980×680` 설정창 8대 Hit-Zone + `2.5px` 데드밴드 | • **`XY-Cut` 6/6 판정 일치**: 라이트 사이드바(`Q=0.990`), 다크 사이드바(`0.967`), 58px 레일(`0.984`), 본문 상단 헤더(`0.934`) 채택 · 반쪽 카드(`0.464`), 텍스트 열(`0.273`) 기각.<br/>• **Hit-Zone 10/10 적중**: 스마트 림(`S=1.04`), 닫기 버튼 우선(`1.12`), 헤더 빈 곳(`1.04`), 분할선(`1.04`), `.ink-nav-spacer`(`SidebarPanel 1.08`), NavItem(`1.08`), 본문 여백(`1.08`), 카드 패딩(`CardGroup 1.14`), 행(`1.08`), 스위치(`1.15`).<br/>• **손떨림 검증**: `x=278..280` `±2px` 경계 왕복 시 전환 **0회**, `5px` 의도적 진입(`x=283`) 시 즉시 `RowItem` 전환. | 스마트 림 `8 논리 px`(창 제어 버튼 제외) + 분할선 `±4 논리 px` 완충지 + 순수 공간 데드밴드(`2.5 논리 px` + `ΔS ≥ 0.12`)가 상충 없이 동작함을 정량 입증. |

---

## 2. 스마트 캡처 v3.2 핵심 아키텍처 상세 설계

```mermaid
flowchart LR
  K["F1/F2/F3 단축키"] --> SR["SurfaceSnapshot 동결 (역할·실체경계·SCK 예외)"]
  K --> CAP["정지 프레임 + W 목록 동시 수집"]
  SR --> CAP
  CAP --> PRE["배경 전처리 (무잠금 Arc<Prepared>)"]
  PRE --> V3["V v3: 강·약 이중 CSR + 8x8 배리어 타일 + XY-Cut + 보더 외벽 스냅"]
  PRE --> A3["A/H/DOM: 외부 창(DPI 보정 UIA/AX/H) + 자체 DOM (자체 UIA/AX 0회)"]
  V3 --> F3["융합 엔진 v3 (스캔라인 가림 · 부분지지 · 구조보존 병합 · 포함 DAG)"]
  A3 --> F3
  F3 --> HZ["8대 Spatial Hit-Zone & 2.5px 공간 히스테리시스"]
  HZ --> SEL["Selector v3 (Hover/Confirmed + Shift+클릭 병합 + rect_undo)"]
```

### 2.1 `SurfaceRegistry` & 무교착 자기 창 파이프라인

#### 2.1.1 명시적 창 역할 등록 (`SurfaceRole` & `SurfaceRecord`)
`chrome.rs`의 `Class A/B` 구분이나 창 제목 휴리스틱 대신 모든 자체 창이 생성·표시 시점에 단일 진실 원천 `SurfaceRegistry`에 역할을 등록한다(창 제목·텍스트 수집 **0건**):

```rust
pub enum SurfaceRole {
    /// 사용자에게 보이며 통창·하위 영역 캡처 대상이 되는 자체 창
    UserSettings,   // ink-settings
    UserTimer,      // ink-timer-* (exclude_from_capture가 꺼진 경우)
    UserPin,        // ink-pin-*
    UserUpdater,    // ink-update
    /// 일반 F1/F2에서는 제외하되, 지연 촬영(Alt+F1) 만료 시 열려 있으면 캡처 허용 가능한 팝업
    TransientMenu,  // ink-popover
    /// 캡처·안내 인프라 창 (항상 정지 프레임·W 후보·가림막에서 제외)
    CaptureInfra,   // ink-overlay-*, ScreenInkFreeze, ink-island, ink-capture-toast, ink-zoom-hud, ink-rec-frame
}

pub struct SurfaceRecord {
    pub native_window_id: u64,            // Windows HWND / macOS CGWindowID
    pub owner_pid: u32,
    pub creation_epoch: u64,              // 핸들 재사용·숨김/재표시 구분 세대 번호
    pub role: SurfaceRole,
    pub visible: bool,
    pub exclude_from_capture: bool,
    pub included_in_frame: bool,          // 정지 프레임 포함 여부
    pub pickable: bool,                   // F1/F2 W 후보 포함 여부
    pub occludes: bool,                   // 뒤 창 가림막(occluders) 포함 여부
    pub content_bounds: Option<PhysRect>, // ink-pin-* 투명 그림자 여백을 뺀 실체 본체 사각형
    pub corner_radius_logical: f32,
    pub geometry_rev: u64,
}
```

- **불변식 5계명**:
  1. `RawWindow`와 `SurfaceSnapshot`은 `(native_window_id, owner_pid, creation_epoch)`로만 조인한다.
  2. `ink-pin-*` 창은 주변 투명 그림자 패딩(`--ink-shadow-pin`) 때문에 HWND 전체 사각형이 실제 카드보다 크므로, 반드시 `PinStore`의 **`content_bounds`만** W 후보·가림막에 사용한다.
  3. `UserSettings`, `UserTimer`, `UserPin`, `UserUpdater`가 모니터의 90% 이상을 덮더라도 `suspect_overlay`로 탈락시키지 않는다.
  4. **macOS SCK 일원화**: `PIN_WINDOW_IDS`와 `TIMER_INCLUDE_WINDOW_IDS` 이원화 목록을 폐지하고 `SurfaceSnapshot`의 `included_in_frame == true`인 모든 자체 `CGWindowID`를 단일 `exceptingWindows`에 전달한다. 창 표시/숨김 시 `SCWindow` 캐시를 세대별로 예열하며, F1 시점 미해석 항목은 뒤 화면에 가짜 자체 DOM을 띄우지 않도록 `W+V`로 안전 강등한다.
  5. **F1·F2·바로 캡처 일관성**: `snapshot::filter_windows` (`snapshot.rs:148`), F2 `window_capture.rs:140`, 바로 캡처 `quick.rs:107`, macOS `pick_foreground` (`macos/windows.rs:140`), `write_case` (`service.rs:1299`) 모두 `own_pid` 일괄 제외 대신 `SurfaceSnapshot.pickable` 정책을 따른다(자체 `User*` 창 위에서 `{app}` 파일명 및 F2 활성 창 캡처 정상 동작).

#### 2.1.2 비식별 자체 DOM 레이아웃 스냅숏 (`SelfLayoutSnapshot`) & 교착 0 보장
- **이중 교착 차단**: `warm_evidence` 및 `Ctx::chain_at`에서 `SurfaceSnapshot` 등록 창은 UIA/MSAA/AX로 보내지 않으며, `uia.rs`, `msaa.rs`, `ax.rs` 일꾼 스레드 진입점에서도 `pid == std::process::id()` 또는 `SurfaceRegistry` 핸들이면 즉시 빈 결과를 반환한다(**자체 UIA/MSAA/AX 질의 0회**).
- **비차단 rAF 푸시**: `ink-settings`, `ink-timer-*`, `ink-pin-*`, `ink-update` 웹뷰는 레이아웃 변경 직후 다음 `requestAnimationFrame`에 1회 묶어 Rust로 `SelfDomNode` 배열을 비동기 푸시한다(F1 시점 동기 IPC 호출 0회).
- **비식별 스키마**: `{ id, parent_id, role, border_box_css, clip_rect_css, paint_order, interactive, is_drag_region, is_window_control }` (텍스트·이름·URL·값 수집 **0건**).
- **독립 변 물리 좌표 변환**:
  $$x_{\text{phys}} = \text{round}(O_x + x_{\text{css}} \cdot s_{\text{eff}}),\quad r_{\text{phys}} = \text{round}(O_x + r_{\text{css}} \cdot s_{\text{eff}})$$
  `geometry_rev` · 뷰포트 크기 · 클라이언트 원점이 F1 정지 프레임과 불일치하면 해당 스냅숏은 폐기하고 즉시 순수 `W+V`로 폴백한다.

---

### 2.2 `ink-vision` v3: 약경계 CSR · 보더 외벽 스냅 · 무제한 `8×8` 타일

#### 2.2.1 `WeakEdge` 이중 CSR & `Monotonic Staircase Veto`
기존 강경계(`h_prefix`, `v_prefix`, `GRAD_THRESHOLD = 24`)는 단 1px도 변경하지 않고 그대로 유지하여 기존 287점의 안정성을 100% 보존하면서, 별도 CSR(`weak_h_segs` / `weak_v_segs`)을 1패스 전처리에 추가한다.

1. **8px 접선 슬라이딩 적분**: 법선 경계마다 접선 방향 `8px` 휘도 합(`u16` 고정소수점)을 계산해 Mica 디더링(`±2`)과 서브픽셀 노이즈를 1/8로 감쇠시킨다.
2. **동적 문턱 및 3종 가설**: 양측 참조 구간 $L, R$ 내부 편차 최댓값을 $\sigma = \max(\sigma_L, \sigma_R)$라 할 때 $T = \max(4,\; 3\sigma + 2)$로 두고 아래 셋 중 하나를 만족하며 접선 8열 중 **7열 이상(`≥ 7/8`)** 동의할 때만 통과시킨다:
   - **가설 A (`WeakStep`)**: $|R - L| \ge T$, $\sigma_L, \sigma_R \le 2$, 중앙 1~2px 전환 집중도 $\ge 0.70$ (`ΔY = 4..23` 면 단차 포착).
   - **가설 B (`HairlineRidgeValley`)**: $(C - L)(C - R) > 0$, $\min(|C - L|, |C - R|) \ge T$, 폭 $w \in \{1, 2, 3\}$ 물리 px, $\sigma_L, \sigma_R \le 2$ (1~3px 행선/카드 테두리 포착, 2~3px 선은 외곽/중심 단일 대표 좌표로 정규화).
   - **가설 C (`WeakChromaStep`)**: 등휘도 유채색 경계에서 최대 채널 차 $\Delta C_{\max} \ge \max(5, 3\sigma_c + 2)$ 및 양측 내 채널 편차 $\le 2$.
3. **단조 계단 밴딩 기각 (`Monotonic Staircase Veto`)**: 법선 $\pm 8\text{px}$ 구간을 `2px` 간격으로 표본화했을 때 동일 부호 단조 계단이 5단계 이상 이어지거나 전체 명암 변화 대비 중앙 단차 비중 $< 0.55$이면 그라데이션·드롭 그림자로 간주해 기각한다.
4. **접선 길이 필터**: 최소 연속 길이 `≥ 24px` (점유율 `≥ 0.85`, 틈 `≤ 2px`)인 구간만 `WeakRun` CSR에 적재해 본문 텍스트 획 유입을 원천 차단한다.

#### 2.2.2 `border_ring_snap`: 다중 픽셀 보더 바깥 경계(`border-box`) 스냅
`rb01/12` `카드 단추 2` 및 `확인란` 부검에서 드러난 `2px~4px` 외곽선 안쪽 잘림 현상을 해결한다:
- 후보 사각형의 4변을 원해상도 픽셀에 스냅할 때, 탐색 지점 바로 바깥 $w \in [1,\; \lceil 3 \cdot \text{scale} \rceil]$ 물리 px 구간 뒤에 배경 평탄면으로 복귀하는 얇은 동색 링(내벽 단차와 외벽 단차가 동일 부호 혹은 양쪽 대칭)이 4변 중 **3변 이상**에서 일관되게 관측되면, 내벽(`padding-box`)이 아니라 **링의 최외곽(`border-box`)** 좌표로 스냅한다.

#### 2.2.3 `8×8` 배리어 보존 타일 연결 성분 (30만 화소 제한 폐지)
- `flat.rs:184`의 `FLAT_PIXEL_BUDGET = 300_000` 제한을 폐지하고, 전처리 시 `8×8` 블록 격자(`4K = 480×270 = 129,600타일`, 약 `2 MiB`)를 구축한다.
- 각 타일의 `barrier_mask: u8`(상/하/좌/우 4비트)에 원해상도 강/약 세그먼트 통과 여부를 보존하므로 `1px` 행선·사이드바 분할선이 `8×8` 축소에서도 절대 뚫리지 않는다.
- 타일 BFS/Union-Find 시 인접 타일 색차 `≤ 6` 이면서 **성분 누적 색 범위(채널별 `max - min`) `≤ 14`**일 때만 병합해 거대 그라데이션 벽 폭주를 막고, 외곽을 원해상도 강/약 경계에 `±8px` 스냅한다. ROI 경계에 닿은 미완성 성분에는 `open_sides` 비트를 표기한다.

---

### 2.3 구조적 분할 트리 (`XY-Cut`) & 사다리(`ladder.rs`) 보강

#### 2.3.1 W 루트 & 로컬 서브루트 재귀 XY-Cut 분할기
- **대상**: 1차 루트 = 창 `W`, 2차 서브루트 = 고신뢰 닫힌 컨테이너/모달(`rb14` 영상 플레이어 틀, 브라우저 내 대시보드 카드 등).
- **품질 점수 $Q$**:
  $$Q = 0.40 \cdot L + 0.25 \cdot J + 0.20 \cdot F + 0.15 \cdot B$$
  - $L$: 가림 `O`를 제외한 유효 직교 지지 길이 / 부모 변 길이
  - $J \in \{0.0, 0.5, 1.0\}$: 양 끝의 부모 변 또는 상위 절단선 접촉 비율(`±4px` 허용)
  - $F$: 양측 `8~16px` 스트립 내부 평탄성(텍스트 열 우연 정렬 배제)
  - $B$: 양측 배경 대표색 차(`ΔY ≥ 4` 또는 `ΔC ≥ 5`) 또는 자식 구조 차이 근거
- **채택 규칙**: $Q \ge 0.75 \land L \ge 0.75 \land J \ge 0.5$ 인 최고 점수 `Cut`으로 부모를 두 자식으로 **동시 분할**(`MAX_SPLIT_DEPTH = 4`, 공유 경계 ID 보존). 단, 표처럼 균일 간격으로 3줄 이상 반복되는 내부 선은 표 컨테이너 내부에서만 평가한다. 수직/수평이 경합하는 4분할(십자형)에서는 대안 분할 노드도 함께 생성한다.

#### 2.3.2 사다리(`ladder.rs`) & DPI 적응형 라운드 코너
- **계층 엣지 샘플링**: `MAX_DIR_EDGES` / `MAX_GRID_EDGES`를 **근거리 12개 + 장거리 구조선(변 길이 ≥ 25% 또는 고지지) 12개**로 분리해 촘촘한 행선 사이에서도 바깥 패널·카드 선을 100% 보존한다.
- **적응형 코너 탐색**: `CORNER_SEARCH = max(16, round(28 * scale))`, 추정 반지름 기반 최대 `min(64, ceil(r) + 2)` 물리 px까지 직교 벽을 추적해 150~200% DPI 라운드 코너를 복원한다.
- **T-교차 정상 결합 인정**: 꼭짓점이 부모 변이나 상위 `Cut`에 닿아 직교 벽이 계속 이어지는 `T-Junction`에는 `closure_score` 감점을 주지 않는다.

---

### 2.4 `recog` v3: 무차원 구조 보존 병합 · DPI 정규화 · 가림 스캔라인 · 공간 의도

#### 2.4.1 무차원 `is_structural_duplicate` (`SIM 2` 교정 반영)
두 동반/부모-자식 후보 $O$(바깥)과 $I$(안쪽)에 대해 4변 간격을 `(dl, dt, dr, db)`라 하자:
1. **1px 동치 별칭**: $\max(dl, dt, dr, db) \le 1\text{px}$ 이면 무조건 병합한다.
2. **비대칭 분할 패널 보존**: $O$를 한 변 또는 직교 두 변만 `min_strip = max(16 물리, round(14 * scale))` 이상 안으로 줄어들고 나머지 `≥ 2`변이 부모 변과 `<= round(4 * scale)`로 맞물려 있으며, 빠진 띠(아이콘 레일 `58px`, 헤더 `48~58px`, 상태바 `24~36px`) 내부에 `Cut`/독립 평탄 면/컨트롤 근거가 존재하면 **서로 다른 구조 마디로 양쪽 모두 사슬에 보존**한다.
3. **래퍼 중복 병합**: 그 외 3변 이상이 안쪽으로 인셋되었거나 모든 변 이동이 `min_strip` 미만(`5px` `ListItem/Group` 래퍼, `161×40` vs `153×32` `4px` WinUI 포커스 링 등 — **크기와 무관하게**)이면서 빠진 띠 안에 독립 분할/컨트롤 근거가 없으면 하나로 병합한다.

#### 2.4.2 엄격 포함 사슬 DAG & 연속 `size_fit_v3` & `normalize_virtualized_elements`
- **엄격 포함 불변식**: 인접한 모든 사슬 쌍은 `contains_tol(Chain[i+1], Chain[i], 1px) && area(Chain[i+1]) > area(Chain[i])`를 만족해야 하며 교차하는 비포함 후보(행 vs 열)는 사슬에 억지로 섞지 않는다. 창 내부 `XY-Cut` 분할 패널(좌/우/헤더)은 사다리 5개 예산 제한에서 면제한다.
- **소형 툴팁 창 규칙 (`rb11-tip` 교정)**: `w.tool == true && area(W) <= 8000 * scale²`이고 내부에 상호작용 자식 컨트롤이 없으면, V 내부 텍스트 조각보다 **툴팁 창 자체(`W`)**를 기본 Top-1로 선택한다.
- **연속 `size_fit_v3`**:
  $$\text{size\_fit\_v3}(R, W) = \begin{cases} 0.30 & \text{if } (w < 24 \lor h < 16) \land \neg \text{native\_control} \\ 1.0 - 0.25 \cdot \text{smoothstep}(0.55,\; 0.98,\; \text{area}(R)/\text{area}(W)) & \text{otherwise} \end{cases}$$
  XY-Cut/DOM 구조 패널(`SidebarPanel`, `MainPanel`, `TitleHeader`)은 크기 감점 면제(`1.0`), `native_control_eligible` 플래그는 독립 분리한다.
- **가상화 UIA 안전망 (`normalize_virtualized_elements`)**: 창 `W`가 속한 모니터 배율 $s > 1.05$이고 창 `W`의 폭/높이가 충분히 큰데(`w >= 300`), 해당 창에서 수집된 요소 전체의 바운딩 박스가 창 좌상단 $(W_x, W_y)$ 기준으로 $\frac{1}{s}$ 스케일에 몰려 있고(`W` 우하단과 비례 불일치), $s$배 보정 시 `H` 자식 창 또는 `W` 경계에 $\le 4\text{px}$ 오차로 정합되면 도메인 차원에서 좌표를 $s$배 복원한다(`uia.rs` 실시간 보정과 이중 방어).

#### 2.4.3 스캔라인 가림 합집합 `O` & 부분 변 지지율 & ROI `v_ready` 수정
1. **무제한 스캔라인 가림 `O`**: 8개 창 상한을 폐지하고 창 앞의 모든 가림 창(`UserPin`은 `content_bounds` 사용)을 스캔라인 구간 합집합 `O`로 계산한다.
2. **가시율 & 최대 직사각형 분리**: `|R \ O| / |R| >= 0.30`으로 생존 판정 후 압축 격자에서 커서 $p \in B$인 최대 직사각형 $B \subseteq R \setminus O$를 추출하되(`|B| / |R| >= 0.18` 허용), 십자형 가림도 구제한다.
3. **변별 가시 구간 지지율 (`support_visible`)**: 변이 앞 창에 `1px` 스쳐도 변 전체를 0으로 날리던 기존 로직을 수정하여, 앞 창 경계 `±2px` 오염 구간만 뺀 유효 서브 구간의 합으로 지지율과 커버리지(`>= 0.25`)를 계산한다.
4. **ROI `v_ready` 버그 수정 (`capture.rs:549`)**: 모니터 전체 `vision.support(monitor).is_some()` 대신 **후보 사각형 단위 `vision.support_occluded(r, &occ)` 반환 여부**로 즉시 스냅과 지지율을 활성화하며, `windows.children(w.handle)` 동기 호출은 배경 일꾼으로 이관한다.

#### 2.4.4 8대 미세 커서 위치(Spatial Hit-Zone) · 공간 히스테리시스 · `LevelIntent v2` · `Shift+클릭` 병합

| 커서 위치 (Hit-Zone) | 판정 조건 (논리 px / 구조 근거) | Top-1 (첫 강조) | 휠 위 (`-1`) | 반례 방어 |
|---|---|---|---|---|
| **① 창 외곽 스마트 림** | 창 가시 외곽 안쪽 `8 논리 px` 이내 & 제어 버튼/스크롤바 밖 | **창 통으로 (`Window`)** | 모니터 → 가상 | 닫기/최소/최대 버튼 우선 |
| **② 상단 헤더 빈 여백** | 상단 타이틀·페이지 헤더 빈 곳 & 검색/탭/버튼 밖 | **창 통으로 (`Window`)** | 모니터 → 가상 | **사이드바 `ink-nav-spacer`는 제외** |
| **③ 패널 분할선 완충지** | 두 분할 패널 경계(`Cut`) 기준 `±4 논리 px` & 컨트롤 밖 | **공통 부모 (`Window` 등)** | 상위 | 경계 깜빡임 원천 차단 |
| **④ 사이드바 빈칸·스페이서** | `SidebarPanel` 여백 및 `.ink-nav-spacer` (`NavItem` 밖) | **왼쪽 패널만** | 창 통으로 | `data-tauri-drag-region` 이겨냄 |
| **⑤ 사이드바 메뉴 항목** | `NavItem` 전체 박스 안 | **메뉴 항목 (`NavItem`)** | 왼쪽 패널 → 창 | 내부 아이콘 조각이 쪼개지 않음 |
| **⑥ 본문 여백·카드 사이** | `MainPanel` 바탕 & 카드/헤더 밖 | **오른쪽 패널만** | 창 통으로 | 58px 레일 제외 본문도 보존 |
| **⑦ 카드 패딩·행 사이 여백** | `CardGroup` 안 & `RowItem` 밖 | **카드 묶음 (`CardGroup`)** | 오른쪽 패널 → 창 | `WeakEdge` + DOM 정밀 스냅 |
| **⑧ 행 빈 곳 vs 인라인 컨트롤** | `RowItem` 라벨·빈 곳 vs 우측 `Control`(Switch/Segmented/Button) | 빈 곳 = **행 전체**<br/>컨트롤 안 = **해당 컨트롤** | 컨트롤 → 행 → 카드 | 행 내 글자 조각은 휠 아래(`+1`) |

- **통합 우선 점수 $S$**:
  $$S = S_0 + 0.30 H + 0.18 G + 0.12 P - 0.25 U,\qquad G(P,p) = (1 - \rho_{\text{children}}) \cdot \text{clamp}\!\left(\frac{d_{\text{child}}}{6\cdot\text{scale}},\;0,\;1\right)$$
- **순수 공간 히스테리시스 (`transition_anchor` 기반)**: 타이머를 쓰지 않아 결정론(`recog-replay`)을 100% 보존한다. 같은 창에서 직전 후보 `old`가 커서를 여전히 포함하고 유효할 때 `new`로의 전환은 ① `new`가 직접 상호작용 컨트롤 hit-box 안쪽으로 `>= 2 논리 px` 진입했거나, ② 직전 **전환 고정점 `transition_anchor`로부터 포인터가 `>= 2.5 논리 px` 이상 이동하고 `S_new - S_old >= 0.12`**인 경우에만 허용한다(창 전환/휠/Tab 시 즉시 초기화).
- **`LevelIntent v2`**: `{ window_key, semantic_role, parent_role, split_axis, depth_from_window, log_area_ratio, stable_id }`로 기억해 오른쪽 패널 선택 후 왼쪽으로 커서를 옮기면 동일 계층인 **왼쪽 패널만**을 자동 매칭한다.
- **`Confirmed` `Shift+클릭` 외접 병합 & `Ctrl+Z`**: `Phase::Confirmed`에서 현재 사각형 바깥의 다른 영역에 커서를 올린 뒤 `Shift + 좌클릭`(`<= DRAG_SLOP`)하면 `current_rect.union(&clicked_candidate)`로 외접 합집합 확장하고 직전 사각형을 `Selector::rect_undo_stack`에 저장한다(`Ctrl+Z`는 주석 도구 비활성 + 주석 실행 취소 스택이 비어 있을 때 영역 복원을 수행; `Shift + 코너 드래그`(`> DRAG_SLOP`)와 무충돌).

---

## 3. 작업 효율 극대화 중심의 단계별 우선순위 설계 (Phase 0 ~ Phase 4)

단순 기능 나열이 아니라 **① 가장 적은 공수로 라이브 치명 결함과 회귀 위험을 첫날 제거하고(ROI 극대화), ② 독립된 백엔드/프론트엔드 트랙을 병렬화하며, ③ 모든 단계에 즉시 롤백 가능한 환경 스위치를 두는** 5단계(`Phase 0..4`) 의존성 DAG로 설계한다.

```mermaid
flowchart LR
  P0A["Phase 0-A: 점별 회귀 하네스"] --> P1A["Phase 1-A: SurfaceRegistry + 자기 창"]
  P0B["Phase 0-B: 라이브 P0 핫픽스 7종"] --> P1B["Phase 1-B: UIA DPI 보정 + 툴팁"]
  P1A --> P3["Phase 3: 융합 v3 + 스캔라인 + Hit-Zone"]
  P1B --> P3
  P0A --> P2A["Phase 2-A: WeakEdge CSR + 보더 외벽 스냅"]
  P0A --> P2B["Phase 2-B: 8x8 타일 + XY-Cut + 사다리"]
  P2A --> P3
  P2B --> P3
  P3 --> P4A["Phase 4-A: 자체 DOM rAF 스냅숏"]
  P3 --> P4B["Phase 4-B: LevelIntent v2 + Shift병합 + i18n"]
```

| 단계 (트랙) | 공수 비중 | 체감 ROI / 리스크 격리 전략 | 대상 파일 · 핵심 구현 심볼 | 비상 롤백 스위치 | 정량 완료 게이트 (Exit Criteria) |
|---|---|---|---|---|---|
| **Phase 0**<br/>(`0-A` 하네스 + `0-B` 라이브 P0 핫픽스) | **12%** | **즉시 체감 효과 최상 (Day 1)**. 코드 리팩토링 없이도 F2 먹통(`BUG-M01`), 트랙패드 폭주(`BUG-U01`), ROI `v_ready` 먹통(`BUG-M06`), 클릭 경쟁(`BUG-U02`), 우하단 1px 어긋남(`BUG-U03/04`)을 즉시 제거하고 점별 무회귀 안전망 확보. | • `0-A`: `replay.rs`(점별 diff + `±1px` 지표 + 픽스처 7점 분리 보고), `case.rs`(v2 필드)<br/>• `0-B`: `window_capture.rs:48`, `capture.rs:540,549,119`, `selection.rs:681`, `captureOverlay.js:36,380,494`, `CaptureOverlay.svelte:1733,1891` | UI 휠 누적기/Shift 탭 플래그 상수 토글 | • F2 창 고르기 입력 100% 복구<br/>• 트랙패드 연속 휠 1칸/36px 정규화<br/>• ROI 준비 구간 A 스냅 즉시 동작<br/>• `cases` 기존 272점 변동 **0건** |
| **Phase 1**<br/>(`1-A` 자기 창 + `1-B` UIA DPI) | **23%** | **핵심 결함 #1 (자기 창 통창/프레임 누락) 해소 + `rb12-win32` 3건·`rb11-tip` 1건 즉각 해결 (`cases` 94.8% → 96.2%+ 조기 달성)**. | • `1-A`: `snapshot.rs`, `service.rs`, `quick.rs`, `pins.rs`(`content_bounds`), `timer.rs`, `macos/capture.rs`(`exceptingWindows`), `uia/msaa/ax.rs` 자체 차단<br/>• `1-B`: `uia.rs` `classify_space`, `recog.rs`(`normalize_virtualized_elements`, 소형 툴팁 규칙) | `SCREEN_INK_SELF_CAPTURE=legacy` | • 자기 창 뒤 유령 침투 **0건**, 자체 UIA/AX 호출 **0회**<br/>• macOS 프레임 내 설정·업데이트 창 정상 포함<br/>• `rb12-win32` **100%** · `rb11-tip` **Top-1 100%** |
| **Phase 2**<br/>(`2-A` 약경계 + `2-B` 타일·XY-Cut) | **28%** | **순수 픽셀 비전 v3 완성**. Phase 1과 병렬 착수 가능하며 DOM 없이도 `W+V`만으로 저대비·200% 보더(`rb12` 2건)·영상 분기(`rb14`)를 해결. | • `2-A`: `prep.rs`(`WeakEdge` CSR + `Veto` + `border_ring_snap`), `vision.rs` 무잠금 `Arc<Prepared>`<br/>• `2-B`: `flat.rs`(`8×8` 배리어 타일), `xycut.rs`(W/서브루트 XY-Cut), `ladder.rs`(계층 12+12·적응 코너·T-교차) | `SCREEN_INK_VISION_V3=0` | • `SelfDOM OFF` 순수 `W+V`에서 `RB-22` **Top-1 ≥ 90% · Top-3 ≥ 98%**<br/>• `rb12` 2건 & `rb14` 해결, 4K 전처리 **≤ 40ms**, 이동 p95 **≤ 5.0ms** |
| **Phase 3**<br/>(융합 v3 · 스캔라인 가림 · Hit-Zone) | **20%** | Phase 1·2의 출력을 통합해 `rb06`·58px 레일 증발·가림 오염·경계 손떨림을 일괄 해소. 순수 Rust `ink-domain` 단위 시험으로 1초 내 검증. | • `recog.rs`: 무차원 `is_structural_duplicate`, 엄격 포함 DAG, `size_fit_v3`, 스캔라인 `O` & `support_visible`, 8대 Hit-Zone `S` + `2.5px` 공간 데드밴드 | `SCREEN_INK_HITZONE_V3=0` | • `cases` 287점 중 **Top-1 ≥ 96.9% · Top-3 ≥ 97.2%** (280점 기준 99.3%+)<br/>• `RB-23` 뒤 창 오선택 0건<br/>• 경계 ±2px 떨림 전환 **0건** |
| **Phase 4**<br/>(`4-A` 자체 DOM + `4-B` UX·다국어 마감) | **17%** | UI 리포터(`Settings/Timer/Pin/Update`) + 다중 영역 병합 UX + 한영 로컬라이제이션으로 **100% 마감**. | • `4-A`: `SettingsWindow.svelte` 등 비식별 rAF `SelfLayoutSnapshot`, `.ink-nav-spacer` 방어<br/>• `4-B`: `selection.rs`(`LevelIntent v2`, `Shift+클릭` 합집합, `rect_undo`), `areas/capture.{ko,en}.json`, `Magnifier`/`SelectionFrame` 마감 | `SCREEN_INK_SELF_DOM=0` | • `RB-21` 6단 계층 **Top-1 ≥ 95% · Top-3 = 100%**<br/>• 영어 UI 브레드크럼 한국어 유출 **0건**<br/>• `AGENTS.md` 전 검증 명령 green |

---

## 4. 전역 버그 카탈로그 & 정밀 디버깅 플레이북 (총 23건)

코드 전역 감사를 통해 확인한 **구조적 대형 버그 8건(`BUG-M01..M08`)**과 **미세·인터랙션·좌표·마감 버그 15건(`BUG-U01..U15`)**의 발생 메커니즘과 정확한 수리 처방을 아래와 같이 박제한다.

### 4.1 구조적 대형 버그 (`BUG-M01` ~ `BUG-M08`)

| ID (심각도) | 영향 모드 · 정확한 위치 | 발생 메커니즘 & 재현 시나리오 | 진단 프로브 / 로그 확인 | 정확한 수정 해법 & 검증 테스트 |
|---|---|---|---|---|
| **`BUG-M01`**<br/>P0 라이브 회귀 | **F2 창 고르기**<br/>`window_capture.rs:48-70`<br/>`capture.rs:213-249, 904-906` | `captureSync.js`는 F2 단일 표면에서도 `MoveBatch`·`GestureDown`·`GestureUp`을 보내고 `CaptureInput::from`이 이를 `MoveWithMods`·`DownWithAlt`·`UpWithMods`로 변환한다. 그러나 `window_input`은 구형 `Move`/`Down`/`Up`만 매칭하고 나머지는 `_ => {}`로 버려 **F2 오버레이에서 마우스 이동·클릭이 무반응**이 될 수 있음. | F2 진입 후 창 위 이동/클릭 시 `hover_window` 로그 미출력 및 강조 고정. | `window_input`이 `MoveWithMods`, `DownWithAlt`, `UpWithMods`와 `MoveBatch`/`GestureUp`의 마지막 표본까지 `hover_window`/`shoot_hovered`/`end_capture`로 라우팅하도록 수정. 단위 테스트: `f2_단일표면_배치_입력으로_창을_고르고_찍는다`. |
| **`BUG-M02`**<br/>P0 핵심 결함 | **F1·F2·F3·Quick**<br/>`snapshot.rs:148`<br/>`macos/capture.rs:195-217`<br/>`window_capture.rs:140`, `quick.rs:107` | `own_pid` 일괄 배제로 설정/타이머/핀/업데이트 창 위에서 뒤 창 UIA/배경이 잡히고, macOS SCK 정지 프레임에서 설정 창이 사라지며, Quick 캡처 `{app}` 이름이 오탐됨. | 설정 창 위 F1 시 `evidence`에 뒤 창 `W`/`A`가 표시됨. | `SurfaceRegistry` + `SurfaceSnapshot` 도입, 핀 `content_bounds` 분리, macOS `exceptingWindows` 일원화, 자체 UIA/AX 0회 차단. 테스트: `rb21_자기_창_통합_시험`. |
| **`BUG-M03`**<br/>P1 비전 맹점 | **F1·F3**<br/>`ink-vision/src/lib.rs:14-20`<br/>`prep.rs:170-208, 299-314` | `GRAD_THRESHOLD=24`, `FLAT_STEP_LUMA=15`, `is_flat_step` 양측 2px 평탄 조건이 Studio Graphite (`ΔY=5..10`)와 1px 헤어라인, Win11 `rb06` 외곽(`ΔY=9..23`)을 모두 누락. | `rb06`/`RB-22`에서 `weak_h_segs`/`h_prefix` 모두 경계 0건. | `WeakEdge` 별도 CSR + 8px 접선 평균 + 7/8 점유율 + `Monotonic Staircase Veto` 도입. 테스트: `weak_edge_대비별_분할_및_음성_기각`. |
| **`BUG-M04`**<br/>P1 대형/분할 실종 | **F1·F3**<br/>`ink-vision/src/lib.rs:22`<br/>`flat.rs:184`, `ladder.rs:9-17` | `FLAT_PIXEL_BUDGET=300_000`으로 `756×680` 오른쪽 본문 중단, `MAX_DIR_EDGES=16/6`으로 바깥 패널선 탈락, `CORNER_SEARCH=16` 고배율 코너 미달, `closure_score` T-교차 감점. | 오른쪽 패널 빈 여백 클릭 시 본문 대신 통창이나 글자 조각 선택. | `8×8` 배리어 보존 타일(예산 제한 폐지) + W/서브루트 재귀 `XY-Cut` + 계층 `12+12` 샘플링 + 적응형 코너 + T-교차 허용. |
| **`BUG-M05`**<br/>P1 DPI 가상화 오류 | **F1·F3 (Win)**<br/>`dpi.rs:5`<br/>`uia.rs`, `recog.rs` | 200% 모니터 위 Unaware Win32 창(`rb12-win32`)의 UIA 요소가 `0.5x` 논리 좌표로 들어와 창 좌상단 1/4에만 유령 요소가 뭉침. | `rb12-win32`에서 `목록 첫 행`·`트리 뿌리 항목`·`첫 탭` `IoU < 0.1`. | `uia.rs` `classify_space` 보정 + `recog::normalize_virtualized_elements` 도메인 안전망. 테스트: `rb12_win32_가상화_정규화`. |
| **`BUG-M06`**<br/>P1 골든타임 먹통 | **F1·F3**<br/>`capture.rs:540, 549` | `let v_ready = vision.support(monitor).is_some()` 때문에 `1024²` ROI만 준비된 첫 20ms 동안 `snap`/`support`가 전면 비활성화되고, `windows.children()` 동기 호출이 UI 스레드를 블로킹. | 첫 강조 직후 A 요소가 2px 어긋나거나 `FirstHighlight` 지연 증가. | 후보 사각형별 `support_occluded(r, &occ).is_some()` 즉시 판정으로 변경 + `children()` 배경 일꾼 수집. |
| **`BUG-M07`**<br/>P1 패널 증발 | **F1·F3**<br/>`recog.rs:240, 412, 575, 595, 647, 702` | `MERGE_IOU=0.90`이 58px 레일(`IoU 0.941`)·헤더(`0.915`) 제외 본문을 창에 병합해 지우고, `size_fit` 60% 절벽이 본문 점수를 깎으며, 비포함 교차 사각형을 사슬에 삽입. | 컴팩트 창에서 본문 패널이 사슬(`path`)에 전혀 나타나지 않음. | 무차원 `is_structural_duplicate` + 엄격 포함 DAG + 연속 `size_fit_v3` + `native_control_eligible` 분리. |
| **`BUG-M08`**<br/>P1 복합 가림 손실 | **F1·F3**<br/>`recog.rs:357-395`<br/>`ladder.rs:79-118` | `occluders` 8개 상한 + 단일 최대 직사각형 `30%` 판정(십자 가림 탈락) + `rect_support_local_excluding`의 `1px` 스침 변 전체 0점화. | `holdout` `ho-occluded` **62.5%** 저조. | 무제한 스캔라인 합집합 `O`, 가시율(`≥0.30`)·최대 직사각형(`≥0.18`) 분리, 서브 구간별 `support_visible`. |

### 4.2 미세 · 인터랙션 · 좌표 · 마감 버그 (`BUG-U01` ~ `BUG-U15`)

| ID (심각도) | 위치 (파일:라인) | 문제 메커니즘 | 진단 방법 | 정확한 수정 해법 & 회귀 테스트 |
|---|---|---|---|---|
| **`BUG-U01`**<br/>P1 체감 최악 | `captureOverlay.js:380-383`<br/>`CaptureOverlay.svelte:1733` | `toCaptureWheelInput`이 0이 아닌 **모든 `deltaY`**를 즉시 `Wheel(±1)` 1단계로 발행해 MacBook 트랙패드·고해상도 휠 한 번 스침에 `Control → Window → Monitor → Virtual`까지 50ms 만에 폭주함 (`annotWheelStep` 40px 누적기와 불일치). | 트랙패드로 살짝 스크롤 시 한 번에 여러 단계 건너뜀. | **`WheelAccum(36 CSS px)` 누적기** 도입(`deltaMode === 1`이나 `|deltaY| >= 100` 마우스 노치는 즉시 1칸, 정밀 휠은 36px마다 1칸 + `180ms` 무입력/반전 시 잔량 초기화 + 사슬 끝 포화 시 미누적). |
| **`BUG-U02`**<br/>P1 클릭 오작동 | `selection.rs:681-694, 790`<br/>`capture.rs:1187-1226` | 사용자가 강조 영역을 좌클릭(`Down`, `self.pressed = Some`)한 뒤 `Up` 직전 5ms 사이에 늦게 도착한 `on_elements_ready` / `on_vision_ready`가 `sel.refresh()`를 불러 **`State::Hover` 사슬을 교체**, 뗄 때 의도치 않은 다른 사각형이 확정됨. | 느린 앱 로딩 직후 클릭 시 강조와 다른 영역이 캡처됨. | `sel.refresh()` 첫 줄에 `if self.pressed.is_some() || !matches!(self.state, State::Hover { fresh: false, .. }) { return Effect::None; }` 가드 추가 + `Down` 시점 강조 사각형 잠금. |
| **`BUG-U03`**<br/>P2 1px 경계 | `captureOverlay.js:36-44, 70-74`<br/>`overlay.rs:183` | CSS 뷰포트 최우측/최하단 `clientX = viewportW` 부근에서 `Math.round(bx + clientX * scale)`이 `bx + bw`를 반환해 반열린 `isPhysicalPointInMonitor`가 `false`가 되고 OS 커서 폴백을 불필요하게 호출함. | 모니터 우측·하단 끝 1px에 커서를 댈 때 확대경이 깜빡이거나 `last_outside` 오작동. | 포인터 호버/뷰포트 내부 변환 시 `Math.floor(bx + clientX * scale)` 적용 후 모니터 내부 포인터(`0 <= localX <= viewportW`)에 한해 `[bx, bx+bw-1]` 클램프(드래그 중 모니터 밖 이탈은 비클램프 유지). |
| **`BUG-U04`**<br/>P2 확대경 오차 | `CaptureOverlay.svelte:1486`<br/>`captureOverlay.js:494-504` | `cursorPhys`는 `Math.round`, 확대경 샘플러 `clientToImagePixel`은 `Math.floor`를 써 분수 배율(125%/150%) 경계 픽셀에서 확대경 숫자 좌표 `(x, y)`와 십자선 아래 RGB 색이 `1px` 어긋남. | 150% DPI 모니터에서 1px 격자무늬 위 천천히 이동 시 확대경 RGB 불일치. | `cursorPhys`와 `magnifierImagePixel`이 동일한 `clientToPhysicalPixel`(half-open `floor` + 모니터 내 클램프) 단일 함수를 공유하도록 통합. |
| **`BUG-U05`**<br/>P1 단축키 충돌 | `CaptureOverlay.svelte:1891-1895` | `keydown`에서 `e.key === 'Shift'` 즉시 `colorFormat = toggleColorFormat(colorFormat)`를 실행하므로, `Shift+클릭`(외접 병합)이나 `Shift+코너 드래그`(비율 고정)만 쓰려 해도 색 표기가 매번 `HEX↔RGB`로 바뀜. | `Shift` 누르고 드래그할 때마다 확대경 크기가 186↔214px로 출렁임. | `Shift` 단독 눌렀다 뗌(`keyup` 시 `shiftWasCleanTap`: 그 사이 마우스 클릭/드래그/휠/타 키 조합이 전혀 없었을 때만)에만 `HEX↔RGB` 토글. |
| **`BUG-U06`**<br/>P2 동기화 누락 | `capture.rs:119-130`<br/>`captureSync.js:770-778` | `GestureUp`에는 `shift`가 있으나 `GestureDown` 스키마에 `shift`가 없어, 이미 `Shift`를 누른 채 누르는 순간 Rust가 `Shift` 상태(`Shift+클릭` 외접 병합 예비 상태)를 놓칠 수 있음. | `Shift` 누른 뒤 1프레임 내 빠르게 클릭 시 Rust 측 `self.shift` 지연. | `CaptureInput::GestureDown` 및 `captureSync.js` `onPointerDown` payload에 `shift: Option<bool>` 필드 추가. |
| **`BUG-U07`**<br/>P1 외곽선 2~4px | `ink-vision/src/prep.rs`<br/>`rb01/02/03/12/19` | `2px CSS`(=200% DPI 4px) 테두리 버튼·체크박스 안쪽에서 스캔 시 테두리 내벽에 멈춰 `edge_err = 2~4px` 손실. | `rb12` `카드 단추 2`·`확인란` `fail` (`IoU 0.859 / 0.694`). | `border_ring_snap`으로 균일 보더 링의 바깥쪽 `border-box` 경계로 스냅. |
| **`BUG-U08`**<br/>P2 툴팁 | `recog.rs` (`rb11-tip`) | 초소형 툴팁 창(`tool: true`) 안의 V 텍스트 조각이 창 자체보다 높은 우선순위를 받아 `steps=1`. | `rb11-tip` Top-1 0.0%, Top-3 100.0%. | `w.tool && w.area <= 8000·scale²` + 내부 상호작용 자식 없음일 때 `W` 우선. |
| **`BUG-U09`**<br/>P1 드래그 트랩 | `SettingsWindow.svelte:642`<br/>`recog.rs:693` | 프레임리스 창은 UIA `TitleBar`가 없고, `.ink-nav-spacer`처럼 사이드바 여백에도 `data-tauri-drag-region`이 달려 드래그 속성만 보면 좌측 패널에서 통창이 잡힘. | 설정 창 왼쪽 사이드바 아래 빈 곳에서 왼쪽 패널만 잡히지 않음. | `SelfDomNode.role` (`SidebarPanel` vs `TitleHeader`) + `is_drag_region` 조합 판정으로 사이드바 스페이서에서는 `SidebarPanel` 우선. |
| **`BUG-U10`**<br/>P2 의도 손실 | `recog.rs:658`, `selection.rs:933` | `LevelIntent`가 `{kind, depth_from_window}`만 저장해 왼쪽/오른쪽 패널 모두 `Vision(Box)`일 때 커서 이동 시 일관된 패널 층 복원 실패. | 오른쪽 패널 선택 후 좌측으로 옮기면 통창이나 엉뚱한 깊이로 튐. | `LevelIntentV2` (`semantic_role`, `parent_role`, `split_axis`, `log_area_ratio`, `stable_id`) 도입. |
| **`BUG-U11`**<br/>P2 궤적 유실 | `capture.rs:971-979` | `sel.is_settled_hover()`일 때 `MoveBatch` 중간 표본을 모두 건너뛰고 마지막 표본만 넘기는데, 공간 히스테리시스를 "직전 입력 간 거리"로 재면 배치 병합 후 점프와 미세 떨림이 혼동됨. | 고주사율 마우스에서 배치 크기 변동 시 떨림 억제 임계 왜곡. | 공간 데드밴드 거리를 직전 입력 간 거리가 아니라 **`transition_anchor`로부터의 누적 거리**로 계산해 배치 병합과 무관하게 불변 유지. |
| **`BUG-U12`**<br/>P1 경계 깜빡임 | `recog.rs`, `selection.rs` | 카드 테두리나 행 경계 위에서 손이 `±1~2px` 떨리면 Top-1이 프레임마다 카드↔행 사이를 왕복 깜빡임. | 카드 패딩 끝에서 주황 강조 박스가 두 개 크기 사이를 진동. | `transition_anchor` 기반 `2.5 논리 px` + `ΔS >= 0.12` 순수 공간 데드밴드. |
| **`BUG-U13`**<br/>P2 실행 취소 충돌 | `CaptureOverlay.svelte:1880-1884`<br/>`capture.rs:912-915` | `Confirmed` 상태에서 주석이 하나도 없을 때도 `if (annot)` 분기가 `Ctrl+Z`를 `swallow` 또는 `annotHistory('undo')`로 삼켜 `Shift+클릭` 외접 병합 취소(`rect_undo_stack`)가 막힐 수 있음. | 주석 없이 `Shift+클릭` 두 번 후 `Ctrl+Z` 무반응. | `CaptureOverlay.svelte`에서 `!annotTool && !annotCanUndo && effectiveView?.phase === 'confirmed'`일 때는 `Ctrl+Z`를 `captureInput(Key)`로 통과시켜 Rust `rect_undo_stack` pop 수행. |
| **`BUG-U14`**<br/>P2 벤치 기록 누락 | `service.rs:1299`, `capture.rs:1305` | `self.cap.raw`에 자기 창이 빠지면 `SCREEN_INK_CASE_DIR`이 `RB-21` 자기 창 회귀 사례 JSON을 남기지 못함. | `SCREEN_INK_CASE_DIR` 켜고 설정 창 캡처 시 자기 창/DOM 기록 없음. | `Case v2`에 익명화 `self_surfaces` + `self_dom`(텍스트 0건) 동시 기록. |
| **`BUG-U15`**<br/>P1 다국어 누출 | `recog.rs:101-128, 160-172` | `Control::label()`과 `NodeKind::label()`이 `"단추"`, `"창"`, `"묶음"` 한국어 문자열 리터럴을 하드코딩 반환해 **영어(`en`) 모드에서도 캡처 섬 경로 브레드크럼에 한국어가 노출**됨. | 설정 언어를 English로 바꾼 뒤 F1 호버 시 경로 칩에 `"창 > 묶음 > 단추"` 표시. | `NodeKind`에 i18n 키(`role_key()`)를 추가하고 `InkService::emit_capture`가 현재 언어로 `capture.path.*` 번역(기존 `Selector::view()` 한국어 기본값은 도메인 단위 테스트 호환 유지). |

### 4.3 실전 5단계 디버깅 플레이북 (장애 발생 시 5분 내 원인 분리)
1. **1단계 — 현장 박제 (`SCREEN_INK_CASE_DIR` v2 덤프)**: 문제 화면 위에서 `SCREEN_INK_CASE_DIR=/path`로 F1→클릭 1회 실행해 프레임 PNG + `windows` + `self_surfaces` + `self_dom` + `elements` + `children` JSON 박제.
2. **2단계 — 3원 격리 실행 (`W+A+H+V+D` vs `W+V` vs `NodeKind` 단위)**:
   - `recog-replay --filter <id> --vision-only`로 A/H를 끈 상태 비교 → `--vision-only`만 실패면 `uia/ax` 결함(`BUG-M05`), `--vision-only`도 실패면 `prep/flat/xycut/ladder` 결함(`BUG-M03/04`), `--vision-only`는 성공인데 풀모드가 실패면 융합 가중치/병합 결함(`BUG-M07`).
3. **3단계 — 근거 시각화 (`capture.evidence = true` 확장 모드)**: 오버레이 위에 `W·H·A·M·V·D·Cut` 출처 태그, 상위 3개 후보 통합 점수 `S`, `WeakEdge` 지지율, 스캔라인 가림 마스크를 직접 띄워 `BUG-M08/U09/U12` 육안 검증.
4. **4단계 — 좌표·입력 파이프라인 4점 대조**: `clientToPhysical` ↔ `resolve_cross_monitor_input` ↔ `magnifierImagePixel` ↔ `image::crop`의 `(x, y)`를 동일 반열린 계약 `[x, x+w)`로 왕복 검사(`BUG-U03/04`).
5. **5단계 — 영구 잠금**: 발견 즉시 `bench/recog/cases/` 신규 포인트 또는 `crates/ink-*/` 단위 테스트 1개를 추가해 재발 봉쇄.

---

## 5. 고완성도 마이크로 디테일(High-Craftsmanship Polish) 7대 계약

| # | 마감 영역 | 세밀한 동작 계약 및 수치 규격 | 체감 효과 |
|---|---|---|---|
| **1** | **반열린 물리 픽셀 4자 일치** `[x, x+w) × [y, y+h)` | `clientToPhysicalPixel`(뷰포트 내 `floor` + `[bx, bx+bw-1]` 클램프), `SelectionFrame` A-1 공유 변 `(edge - origin) / scale`, `Magnifier` 십자선 중심 픽셀, `image::crop`이 **단 1 물리 px도 어긋나지 않도록** 단일 수학 규약으로 통일. | 분수 배율(125%/150%/175%)에서도 확대경 십자선이 가리킨 픽셀이 잘라낸 이미지의 (0, 0) 픽셀과 100% 일치. |
| **2** | **트랙패드 · 고해상도 휠 감도** | `WHEEL_NOTCH_PX = 36` 누적기(`deltaMode === 1` / `|deltaY| >= 100`은 즉시 `±1`, 정밀 휠은 `36px`마다 1칸). **`180ms` 정지 또는 스크롤 방향 반전 시 잔여 누적량 0 초기화**, 사슬 끝(`0` 또는 `len-1`) 도달 시 초과량 미축적. | 맥북 트랙패드에서 한 손가락으로 1칸씩 `컨트롤 → 행 → 카드 → 오른쪽 패널 → 창`을 정확히 밟고 올라감. |
| **3** | **클릭 다운-업 잠금 & `Shift` 3중 분리** | ① 좌클릭 `Down` 동안 배경 `refresh()` 보류(클릭 대상 사각형 잠금), ② `Shift` 단독 탭(`keyup`)만 `HEX↔RGB` 토글, ③ `Confirmed`에서 다른 후보 위 `Shift+클릭`(`<= DRAG_SLOP`)은 외접 병합(`Ctrl+Z` 복원), ④ 코너 위 `Shift+드래그`(`> DRAG_SLOP`)는 비율 고정. | 늦은 UIA 응답으로 인한 엉뚱한 클릭 확정이 0건이며 3가지 `Shift` 조작이 서로 전혀 간섭하지 않음. |
| **4** | **다중 모니터·혼합 배율 이음새** | 모니터 2대 이상을 걸친 창 호버 시 `Window → Virtual` 포함 연결 및 `Ctrl+A` 1회로 커서 모니터 단일 전환 유지. A-1 단일 표면 프레임에서 접합부 가짜 테두리/모서리 숨김 유지, 확대경·툴바·상단 섬 상호 회피 위치 확인. | 4K(200%) + FHD(100%) 경계에서도 테두리 끊김이나 좌표 점프 없음. |
| **5** | **시맨틱 브레드크럼 한·영 완결성** | `packages/ink-ui/src/lib/i18n/areas/capture.{ko,en}.json`에 `capture.path.{window, leftPanel, rightPanel, topHeader, bottomBar, card, row, navItem, switch, control, ...}` 키 추가 및 `npm run i18n` 재생성. | 영어 UI에서 `"Window > Right panel > Card > Row > Switch"`로 깔끔하게 표기. |
| **6** | **라운드 코너 시각 vs 실제 크롭의 정직성** | F2 창 캡처(`CaptureKind::Window`)는 실제로 투명 라운드 코너 마스크가 적용되므로 라운드 틀 유지. F1 영역 캡처(`CaptureKind::Region`)는 직사각형 픽셀이 저장되므로 직각 정밀 브래킷을 유지(설정 창 캡처 시에도 모서리 밖 투명/그림자 오인 방지). | 눈에 보이는 선택 테두리와 클립보드에 들어가는 실제 픽셀 사각형이 100% 일치. |
| **7** | **결정론 · 개인정보 0 · 메모리 위생** | 타이머 없는 순수 공간 히스테리시스(`recog-replay` 결정론 100%), 자체 DOM 텍스트·제목 수집 0건, 캡처 종료(`hide`/`drop_session`) 시 `WeakEdge` CSR·`8×8` 타일 버퍼 즉시 해제(대기 메모리 증가 **0 MiB**). | 4K 다중 모니터 환경에서도 세션 종료 직후 메모리 점유가 원상 복구됨. |

---

## 6. 검증 · 벤치마크 · 무회귀 게이트

1. **표준 저장소 검증 명령 (`AGENTS.md` 1절 전수 통과 필수)**:
   - `npm run i18n:check` (`areas/*.json` 수정 후 `npm run i18n` 선행)
   - `npm test && npm run check && npm run build`
   - `node scripts/check-board-assets.mjs && node scripts/check-timer-assets.mjs && node scripts/progress.mjs --check`
   - `cargo test --workspace -- --test-threads=1`
   - Windows PC: `cargo clippy --workspace --exclude screen-ink --all-targets -- -D warnings`, `cargo clippy -p ink-platform-windows -p tauri-plugin-screen-ink --features exe-updater --all-targets -- -D warnings`
   - `cargo run -p ink-platform-fake --bin recog-replay -- --no-csv`
2. **점별 무회귀 게이트 (`cases/` 287점)**: 기존 Top-1 적중 **272점 중 단 1점이라도 깨지면 FAIL**. `HIT_TOLERANCE=2px`와 엄격 `1px` 지표를 병기하고, 픽스처 상한 7점 제외한 **관측 가능 280점 기준 지표**를 함께 출력한다.
3. **신규 자동화 평가 세트**:
   - **`RB-21` 자기 창 통합 시험**: 설정(라이트/다크, 58/204/224px 레일), 타이머(제외 on/off), 핀(투명 패딩 `content_bounds`), 업데이트 창 뒤 고대비 패턴 창 중첩 상태에서 ① 프레임 픽셀 포함, ② `window_at` 소유권, ③ 6단 계층 Top-1/Top-3, ④ 자체 UIA/AX 0회 검증.
   - **`RB-22` 저대비 · 분할 레이아웃 자동 정답 생성기**: `100/125/150/200%` DPI, 라이트/다크, 2단/3단 분할, `1~3px` 선, 그라데이션/ClearType 음성 사례. **`SelfDOM OFF` (`W+V` 단독)와 `ON` 모드 이중 측정**.
   - **`RB-23` 복합 가림 & 봉인 `holdout` 사후 1회 판정**: 9+ 가림막, 십자형 가시, 색 유사 앞뒤 창 검증 후, 파라미터 동결 상태에서 `recog-replay --holdout`을 **사후 1회** 실행한다(개발 중 `bench/recog/holdout/`·`holdout2/` 열람·튜닝 절대 금지).

---

## 7. 구현 착수 전 사용자 결정 확인 사항

1. **지연 촬영(`Alt+F1`) 시 트레이 팝오버(`ink-popover`) 캡처 허용 정책**: 일반 F1/F2에서는 `ink-popover`를 캡처 인프라로 제외하되, 지연 촬영 카운트다운 종료 시점에 열린 `ink-popover`는 사용자가 해당 팝오버를 찍으려 지연 촬영을 켰을 가능성이 높으므로 캡처 대상(`included_in_frame = true`)에 포함할지 여부 *(권장: 지연 촬영 만료 시점에 한해 포함)*.
2. **창 외곽 스마트 림 두께**: 커서가 창 외곽 안쪽 몇 논리 px 이내에 있을 때 내부 패널/카드 대신 "창 통으로"를 우선할지 (`8 논리 px` vs `10 논리 px`, *권장: `8 논리 px` — `SIM 3B` 기준 Fitts 조준성과 사이드바 끝 버튼 무간섭 균형*).
3. **`Confirmed` 상태 `Shift+클릭` 다중 영역 외접 병합 & `Ctrl+Z` 복원 포함 여부**: Phase 4에 포함할지 여부 *(권장: 포함, 3단 패널 중 2개나 연속 카드 2개를 한 번에 묶어 찍는 핵심 사용자 의도 충족)*.
4. **구현 착수 방식**: **Phase 0(즉시 체감 P0 핫픽스 7종 + 점별 회귀 하네스)** 및 **Phase 1(자기 창 통창 + UIA DPI 보정)**부터 순차 착수·실기 검증 후 Phase 2~4로 이어갈지, 아니면 Phase 0~4 전 단계를 일괄 구현 후 통합 검증할지 여부 *(권장: Phase 0→1 선행 실기 체감 검증 후 Phase 2→3→4 순차 완주)*.
