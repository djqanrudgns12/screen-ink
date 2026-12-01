# 16. 스마트 캡처 v3 — 자기 창·저대비 분할 레이아웃·미세 위치 의도 인식·전역 디버깅 고도화 PRD (v3.2)

2026-12-01 · PRD v3.2 (전역 코드 조사 · 15건 미적중 픽셀/JSON 부검 · 수치 시뮬레이션 반영판) · 저장소 정본: [16-smart-capture-v3.md](file:///c:/Users/User/Desktop/vibecoding/screen-ink/docs/prd/16-smart-capture-v3.md)  
선행 문서: [02-smart-logic.md](file:///c:/Users/User/Desktop/vibecoding/screen-ink/docs/prd/02-smart-logic.md) · [08-smart-capture.md](file:///c:/Users/User/Desktop/vibecoding/screen-ink/docs/prd/08-smart-capture.md) · [10-design-system.md](file:///c:/Users/User/Desktop/vibecoding/screen-ink/docs/prd/10-design-system.md) · [14-settings-and-guide-renewal.md](file:///c:/Users/User/Desktop/vibecoding/screen-ink/docs/prd/14-settings-and-guide-renewal.md)

> [!IMPORTANT]
> F1 범위 캡처(및 F2 창 고르기 · F3 녹화 범위 고르기가 공용하는 인식·융합·공간 의도·입력 동기화 계층)에 관해 기존 [02-smart-logic.md](file:///c:/Users/User/Desktop/vibecoding/screen-ink/docs/prd/02-smart-logic.md) 및 [08-smart-capture.md](file:///c:/Users/User/Desktop/vibecoding/screen-ink/docs/prd/08-smart-capture.md)와 충돌하거나 보강된 사항은 본 명세가 우선한다. 단, "F1 진입 직후 커서 이동 전 기본 강조 = 커서 모니터 전체(작업 표시줄 포함)" 확정 원칙은 유지한다.

---

## 0. 배경 · v3.1 자체 검수 교정 대장 · 정량 합격선

### 0.1 해결 대상 3대 축
1. **슉쇽(ShookShok) 자체 창 통창·내부 영역 인식 및 정지 프레임 일관성 결함**: Windows에서는 자체 창이 `own_pid` 배제 때문에 뒤 창 요소가 유령처럼 잡히고, macOS에서는 SCK `exceptingWindows` 누락으로 설정·업데이트 창이 정지 프레임에서 통째로 빠진다.
2. **저대비 현대 UI · 분할 패널 · 미세 커서 위치 의도 탐색 미숙**: `ΔY = 4..14` 저대비 경계 누락, 30만 화소 평탄 예산 중단, `IoU ≥ 0.90` 병합 증발, 200% DPI `4px` 보더 내벽 스냅, `T-Junction` 감점, `.ink-nav-spacer` 드래그 속성 오판으로 인해 왼쪽/오른쪽 패널이나 카드·행·스위치 분리·통창 조준이 어긋난다.
3. **전역 조사로 드러난 라이브 회귀 및 상호작용·마감 결함 (총 23건)**: F2 단일 표면 배치 입력 유실 회귀(`BUG-M01`), 트랙패드 연속 휠 폭주(`BUG-U01`), 좌클릭 Down→Up 비동기 `refresh()` 경쟁 조건(`BUG-U02`), Windows 200% Unaware 창 UIA `0.5x` 좌표 미보정(`BUG-M05`), ROI `v_ready` 스냅 비활성(`BUG-M06`)까지 한 번에 청산한다.

### 0.2 v3.1 → v3.2 자체 검수 및 시뮬레이션 5대 교정 대장

| 교정 번호 | v3.1 초안 가정 | 실측 / 시뮬레이션에서 드러난 결함 | v3.2 확정 교정 |
|---|---|---|---|
| **교정 1** | `cases` 287점 Top-3 ≥ `99.0%` | 15개 실패 지점 전수 PNG·JSON 부검 결과 **7개 지점**(`rb01/02/03/12/19 · 문단` 5건 = 텍스트 아래 27px 순백 무신호, `rb04/18 · 목록 첫 행` 2건 = `400px` ListView 밖 비클립 `w=720` 픽스처)은 관측 불능 상한임. 즉 **이론적 최대 상한 = `280/287 (97.56%)`**이며 나머지 8건은 100% 해결 가능. | `cases` 합격선을 **기존 272점 0건 하락 + 전체 Top-1 ≥ `96.9%`(278/287) · Top-3 ≥ `97.2%`(279/287)** 및 **관측 가능 280점 기준 99.3%+ / 99.6%+**로 정밀 보정. |
| **교정 2** | `is_structural_duplicate`에 `IoU >= 0.85` 전제 | `SIM 2`에서 WinUI ComboBox 4px 포커스 패딩(`161×40` vs `153×32`)이 `IoU = 0.760 < 0.85`로 떨어져 래퍼 병합이 누락됨(`rb06`). | `IoU` 하한을 제거하고 **무차원 변 이동량 + 빠진 띠(`strip`) 내 `Cut`/평탄 면/컨트롤 근거 유무**로 일반화. |
| **교정 3** | 외곽 스냅이 첫 경계에서 정지 | `rb01`/`rb12` `카드 단추 2`·`확인란`이 200% DPI의 `4px` 외곽선(`[255, 135,135,135,135, 255]`) 안쪽 `padding-box`에 걸려 `edge_err = 4px > 2px` 탈락. | **`border_ring_snap` 신설**: 균일 보더 링(`1..=ceil(3*scale)` px) 감지 시 바깥쪽 `border-box` 외곽선으로 스냅(`4px → 0px`). |
| **교정 4** | [dpi.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-platform-windows/src/dpi.rs#L5) "UIA는 정상" 가정 | `rb12-win32`(200% Unaware Win32 창) JSON에서 **UIA 요소 전부가 `0.5x` 논리 좌표**로 기록되어 3건(`목록 첫 행`, `트리 뿌리 항목`, `첫 탭`) 모두 실패함 확인. | [uia.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-platform-windows/src/uia.rs) 가상화 판별 보정 + [recog.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-domain/src/recog.rs) `normalize_virtualized_elements` 이중 안전망 적용. |
| **교정 5** | `Shift` 색 토글과 `Shift+클릭`·`Ctrl+Z` 공존 | [CaptureOverlay.svelte](file:///c:/Users/User/Desktop/vibecoding/screen-ink/packages/ink-ui/src/lib/screens/CaptureOverlay.svelte#L1891-L1895)가 `Shift` keydown 즉시 `HEX↔RGB`를 바꾸고, `GestureDown`에 `shift`가 없으며, `Ctrl+Z`가 주석 경로에 선점됨. | ① `HEX↔RGB`는 **순수 `Shift` 단독 탭(`keyup`)**, ② `GestureDown.shift` 추가, ③ `Ctrl+Z`는 주석 비활성·빈 스택일 때 `rect_undo_stack` 복원. |

### 0.3 정량 합격선 (Success Metrics)

| 평가 묶음 | 지표 | 현행 기준 | v3.2 목표 합격선 | 비고 |
|---|---|---|---|---|
| **기존 기준선** (`bench/recog/cases`, 287점) | 점별 무회귀 / Top-1 / Top-3 | Top-1 **94.8%** (272/287)<br/>Top-3 **95.1%** (273/287) | **기존 272점 0건 하락** +<br/>Top-1 ≥ **96.9%** (278/287)<br/>Top-3 ≥ **97.2%** (279/287) | 관측 가능 280점 기준 **99.3%+ / 99.6%+** |
| **기존 기준선** 경계 정밀도 | 평균 오차 & `≤ 1px` 비율 | 평균 **0.64 px** | 평균 **≤ 0.35 px** · `≤ 1px` **≥ 96%** | 200% `4px` 보더 `0px` 정렬 포함 |
| **신규 `RB-21`** 자기 창 캡처 | 6단 계층(통창/좌/우/카드/행/컨트롤) | 미측정(사실상 실패) | **Top-1 ≥ 95%**, **Top-3 = 100%**<br/>뒤 창 유령 0건 · 자체 UIA/AX 0회 | 라이트/다크, 58/204/224px 레일, 100~200% DPI |
| **신규 `RB-22`** 저대비·분할 레이아웃 | 순수 `W+V` (`SelfDOM OFF`) | 미측정 | **순수 `W+V` Top-1 ≥ 90%**, **Top-3 ≥ 98%** | `ΔY=4..10`, `1..3px` 선, 그라데이션·ClearType 기각 |
| **신규 `RB-23`** 복합 가림 + `holdout` | 앞면 오염·가시 복원 | `holdout` **92.7%** (`ho-occluded` **62.5%**) | **뒤 창 오선택 0건**, **경계 오염 0건** | 9+ 가림막, 십자 가시 |
| **성능·메모리 예산** | 첫 강조 / 이동 p95 / 4K 전처리 | 이동 p95 **1.6 ms** (합성) | 첫 강조 **≤ 25 ms**, 이동 **p95 ≤ 5.0 ms**, 4K 전처리 **≤ 40 ms**, 100ms 멈춤 **0회** | 4K 모니터당 **≤ 96 MiB**, 종료 시 0 MiB 반환 |

---

## 1. 기존 15개 미적중 지점 전수 부검 및 자체 시뮬레이션 검증

### 1.1 `bench/recog/cases` (287점) 미적중 15건 전수 부검표

| # | 사례 ID | 라벨 | 현행 (`IoU`, `steps`) | 실측 픽셀 · JSON 부검 근거 | 판정 분류 | v3.2 해법 & 예상 결과 |
|---|---|---|---|---|---|---|
| **1~5** | `rb01`, `rb02`, `rb03`, `rb12`, `rb19` | `rb01 · 문단` | `0.060~0.081`, `fail` | UIA 텍스트 하단(`y=505`) 아래 27px 순백(`Y=255`) 여백에 커서(`at.y=532`) 위치. `truth` 4변 전 구간 균일 `255`. | **픽스처 관측 불능 상한 (5건)** | 불변 기준선 상한(보존). |
| **6~7** | `rb04`, `rb18` | `목록 첫 행` | `0.553`, `fail` | ListView(`H` 폭 `400px`, `x=532` 회색 경계 존재) 밖으로 넘친 비클립 `truth.w=720`. 인식기는 실제 가시 행 `398×18` 적중 중. | **픽스처 비클립 상한 (2건)** | 실사용 가시 행 정합 유지. |
| **8** | `rb11-tip` | `도구 설명` | `0.206`, `steps=1` | `110×19` 툴팁 창(`tool: true`) 내부 V 글자 조각이 창 자체보다 먼저 선택됨. | **해결 가능 (1/8)** | **소형 `tool` 창 우선 규칙** (`steps=0, IoU=1.000`). |
| **9** | `rb06` | `디스플레이 확장` | `0.400`, `fail` | ComboBox 외곽 `[242, 228, 251]`/`[251, 203, 242]` (`ΔY=9..23 < 24`) 미검출 + `4px` 패딩 UIA 래퍼(`161×40`) 미병합으로 내장 글자 승리. | **해결 가능 (2/8)** | **`WeakEdge` + Hit-Zone #8 + 무차원 병합** (`steps=0`). |
| **10~11** | `rb12` | `카드 단추 2`<br/>`확인란` | `0.859`, `fail`<br/>`0.694`, `fail` | 200% DPI `4px` 물리 보더(`135` / `83`) 안쪽 `padding-box` 스냅으로 `edge_err = 4px > 2px` 탈락. | **해결 가능 (3~4/8)** | **`border_ring_snap` 외벽 스냅** (`edge_err 4px→0px`). |
| **12** | `rb14` | `rb14 · 영상 틀` | `0.838`, `fail` | 영상 하단 분기선 `y=327` 좌측 60%가 어두운 면 단차 **`19 → 23` (`ΔY=4`)**이라 `368×207`과 하단 바(`368×40`) 분리 실패. | **해결 가능 (5/8)** | **`WeakStep(T=4)` + 로컬 서브루트 XY-Cut** (`steps=0`). |
| **13~15** | `rb12-win32` | `목록 첫 행`<br/>`트리 뿌리 항목`<br/>`첫 탭` | `0.083`, `fail`<br/>`0.013`, `fail`<br/>`0.005`, `fail` | 200% 모니터 Unaware 창에서 `H`는 `2x`인데 **UIA `elements` 전부가 `0.5x` 논리 좌표**(`(111,275,360,19)` 등)로 들어옴. `2x` 환산 시 정답과 1px 일치. | **해결 가능 (6~8/8)** | **`uia.rs` 가상화 판별 + `normalize_virtualized_elements`** (`3건 모두 steps=0`). |

### 1.2 자체 수치 시뮬레이션 3종 검증 요약 (`SIM 1~3`)

- **`SIM 1` (`WeakEdge` + `Monotonic Staircase Veto`, 14개 프로파일)**: Studio Graphite 라이트/다크 7종 · `3px@200%` 보더 · `rb06` ComboBox · `rb14` 영상 분기(`ΔY=4`, SNR 1.05) **양성 10/10 검출**, 그림자 램프(`-2/px`) · 8bit 계단 밴딩 · Mica `±2` 디더링 · ClearType 텍스트 획(접선 `3/8 < 7/8`) **음성 4/4 기각**.
- **`SIM 2` (무차원 `is_structural_duplicate`, 6종)**: `58px` 레일(`IoU 0.941`), `58px` 헤더(`0.915`), VS Code `48px` 바(`0.963`), `36px` 상태바(`0.970`) **4종 모두 보존**; `5px` ListItem/Group(`IoU 0.905`) 및 `4px` WinUI 포커스 링(`IoU 0.760`) **래퍼 병합 확인**.
- **`SIM 3A/3B` (`XY-Cut` `Q` & 8대 Hit-Zone & 떨림 히스테리시스)**: `Q ≥ 0.75` 기준 6/6 판정 일치(`Q=0.934~0.990` 채택 vs `0.273~0.464` 기각), `980×680` 설정 창 `HZ-1..8b` **10/10 Top-1 일치**, `x=278..280` `±2px` 떨림 시 전환 **0회**, `5px` 진입 시 즉시 전환 확인.

---

## 2. 스마트 캡처 v3.2 핵심 아키텍처 상세 설계

```mermaid
flowchart LR
  K["F1/F2/F3 단축키"] --> SR["SurfaceSnapshot 동결 (역할·실체경계·SCK 예외)"]
  K --> CAP["정지 프레임 + W 목록 동시 수집"]
  SR --> CAP
  CAP --> PRE["배경 전처리 (무잠금 Arc Prepared)"]
  PRE --> V3["V v3: 강·약 이중 CSR + 8x8 타일 + XY-Cut + 보더 외벽 스냅"]
  PRE --> A3["A/H/DOM: 외부 창(DPI 보정 UIA/AX/H) + 자체 DOM (자체 UIA/AX 0회)"]
  V3 --> F3["융합 엔진 v3 (스캔라인 가림 · 부분지지 · 무차원 병합 · 포함 DAG)"]
  A3 --> F3
  F3 --> HZ["8대 Spatial Hit-Zone & 2.5px 공간 히스테리시스"]
  HZ --> SEL["Selector v3 (Hover/Confirmed + Shift+클릭 병합 + rect_undo)"]
```

### 2.1 `SurfaceRegistry` & 무교착 자기 창 파이프라인
- **명시적 `SurfaceRole` ([snapshot.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-domain/src/snapshot.rs))**: `UserSettings` · `UserTimer` · `UserPin` (`PinStore` 투명 패딩 제외한 `content_bounds` 사용) · `UserUpdater` · `TransientMenu` (`Alt+F1` 지연 촬영 정책 분리) · `CaptureInfra`. `chrome.rs` Class 구분 및 `own_pid` 일괄 제외를 대체하며 F1/F2([window_capture.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-app/src/window_capture.rs#L140))/Quick([quick.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-app/src/quick.rs#L107))/macOS SCK([capture.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-platform-macos/src/capture.rs#L195-L217))가 단일 진실 원천을 공유한다.
- **이중 교착 차단 & 비식별 `SelfLayoutSnapshot`**: `warm_evidence` 및 [uia.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-platform-windows/src/uia.rs)·[msaa.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-platform-windows/src/msaa.rs)·[ax.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-platform-macos/src/ax.rs) 진입점에서 자체 창 질의를 0회로 차단하고, 자체 웹뷰는 레이아웃 변경 후 `rAF` 1회 비동기 구조 노드(텍스트·URL 0건)만 푸시한다.
- **독립 변 물리 변환**: $x_{\text{phys}} = \text{round}(O_x + x_{\text{css}} \cdot s_{\text{eff}})$ (프레임 크기·`geometry_rev` 불일치 시 폐기 후 `W+V` 폴백).

### 2.2 `ink-vision` v3: 약경계 CSR · `border_ring_snap` · `8×8` 배리어 타일
- **약경계 이중 CSR ([prep.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-vision/src/prep.rs))**: 기존 강경계(`GRAD_THRESHOLD=24`)를 100% 보존하고 별도 `weak_h_segs`/`weak_v_segs` CSR을 추가한다. 8px 접선 합 + $T = \max(4, 3\sigma + 2)$ + 3종 가설(`WeakStep`, `HairlineRidgeValley w=1..3`, `WeakChromaStep`) + `7/8` 접선 점유율 + `Monotonic Staircase Veto`(법선 $\pm 8\text{px}$ 단조 계단 기각) + `≥ 24px` 길이 필터.
- **`border_ring_snap`**: 4변 중 3변 이상에서 폭 `1..=ceil(3*scale)` 물리 px의 동색 보더 링이 감지되면 안쪽 내벽 대신 바깥 `border-box` 경계로 스냅.
- **`8×8` 배리어 타일 ([flat.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-vision/src/flat.rs))**: 30만 화소 예산 중단(`FLAT_PIXEL_BUDGET`) 폐지, 타일당 `barrier_mask` 4비트로 1px 선 보존, 성분 누적 색 범위 `≤ 14` 제한으로 그라데이션 벽 폭주 방지.

### 2.3 재귀 `XY-Cut` · 사다리([ladder.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-vision/src/ladder.rs)) · `recog` v3 ([recog.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-domain/src/recog.rs))
- **W & 로컬 서브루트 재귀 `XY-Cut`**: $Q = 0.40 L + 0.25 J + 0.20 F + 0.15 B \ge 0.75$ ($L \ge 0.75, J \ge 0.5$)로 창 및 고신뢰 닫힌 컨테이너를 하향식 절단(`MAX_SPLIT_DEPTH = 4`).
- **계층 사다리 & 적응형 라운드 코너**: 근거리 12 + 장거리 구조선 12 분리 샘플링, `CORNER_SEARCH = max(16, round(28 * scale))`, `T-Junction` 결합 시 닫힘 감점 제거.
- **무차원 `is_structural_duplicate` & 엄격 포함 DAG**: `gap < max(16 물리, round(14*scale))`와 빠진 띠 근거 유무로 래퍼 병합 vs 비대칭 레일/헤더/상태바 보존 결정. 사슬 인접 쌍 엄격 포함 보장 및 `size_fit_v3` 연속식 + `native_control_eligible` 분리 + `rb11-tip` 소형 `tool` 창 우선 + `normalize_virtualized_elements`.
- **스캔라인 가림 `O` & ROI `v_ready` 수정 ([capture.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-app/src/capture.rs#L540-L549))**: 무제한 스캔라인 앞면 합집합 `O`, 가시율(`≥0.30`)과 최대 직사각형(`≥0.18`) 분리, 유효 서브 구간 지지율 `support_visible`, 후보별 `support_occluded(r, &occ).is_some()` 즉시 검증.

### 2.4 8대 Hit-Zone · 공간 히스테리시스 · `LevelIntent v2` · `Shift+클릭` 병합

| Hit-Zone | 판정 조건 (논리 px / 구조 근거) | Top-1 | 휠 위 (`-1`) | 반례 방어 |
|---|---|---|---|---|
| **① 창 외곽 스마트 림** | 창 외곽 안쪽 `8 논리 px` 이내 & 제어 버튼/스크롤바 밖 | **창 통으로** | 모니터 → 가상 | 창 제어 버튼 우선 |
| **② 상단 헤더 빈 여백** | 상단 타이틀·페이지 헤더 빈 곳 | **창 통으로** | 모니터 → 가상 | 사이드바 `ink-nav-spacer` 제외 |
| **③ 패널 분할선 완충지** | 분할선(`Cut`) `±4 논리 px` & 컨트롤 밖 | **공통 부모** | 상위 | 경계 깜빡임 차단 |
| **④ 사이드바 빈칸·스페이서** | `SidebarPanel` 여백 및 `.ink-nav-spacer` | **왼쪽 패널만** | 창 통으로 | `data-tauri-drag-region` 이겨냄 |
| **⑤ 사이드바 메뉴 항목** | `NavItem` 전체 박스 안 | **메뉴 항목** | 왼쪽 패널 → 창 | 아이콘 조각 비분할 |
| **⑥ 본문 여백·카드 사이** | `MainPanel` 바탕 & 카드/헤더 밖 | **오른쪽 패널만** | 창 통으로 | 58px 레일 본문 보존 |
| **⑦ 카드 패딩·행 사이** | `CardGroup` 안 & `RowItem` 밖 | **카드 묶음** | 오른쪽 패널 → 창 | 약경계/DOM 1px 스냅 |
| **⑧ 행 빈 곳 vs 컨트롤** | `RowItem` 라벨·빈 곳 vs 우측 `Control` | **행 전체** / **컨트롤** | 컨트롤→행→카드 | 글자 조각은 휠 아래 |

- **통합 점수 $S$ & 순수 공간 데드밴드**: $S = S_0 + 0.30 H + 0.18 G + 0.12 P - 0.25 U$. 전환은 `new`가 직접 컨트롤 안 `>= 2 논리 px` 진입했거나 **`transition_anchor`로부터 `>= 2.5 논리 px` 이동 + `ΔS >= 0.12`**일 때만 허용(`recog-replay` 100% 결정론).
- **`LevelIntent v2` & `Shift+클릭` 병합**: `{ semantic_role, parent_role, split_axis, depth_from_window, log_area_ratio, stable_id }`로 좌↔우 패널 이동을 일관 매칭하고, `Phase::Confirmed`에서 범위 밖 후보 `Shift+클릭`(`<= DRAG_SLOP`) 시 외접 합집합 병합 + `rect_undo_stack`(`Ctrl+Z` 복원).

---

## 3. 작업 효율 극대화 5단계 우선순위 로드맵 (Phase 0 ~ Phase 4)

```mermaid
flowchart LR
  P0A["Phase 0-A: 점별 회귀 하네스"] --> P1A["Phase 1-A: SurfaceRegistry + 자기 창"]
  P0B["Phase 0-B: 라이브 P0 핫픽스 7종"] --> P1B["Phase 1-B: UIA DPI 보정 + 툴팁"]
  P1A --> P3["Phase 3: 융합 v3 + 스캔라인 + Hit-Zone"]
  P1B --> P3
  P0A --> P2A["Phase 2-A: WeakEdge CSR + 보더 스냅"]
  P0A --> P2B["Phase 2-B: 8x8 타일 + XY-Cut + 사다리"]
  P2A --> P3
  P2B --> P3
  P3 --> P4A["Phase 4-A: 자체 DOM rAF 스냅숏"]
  P3 --> P4B["Phase 4-B: LevelIntent v2 + Shift병합 + i18n"]
```

| 단계 (트랙) | 공수 비중 | 효율·ROI & 롤백 스위치 | 대상 파일 · 주요 구현 | 정량 완료 기준 |
|---|---|---|---|---|
| **Phase 0**<br/>`0-A` 하네스 + `0-B` 라이브 핫픽스 | **12%** | **Day 1 최상 ROI** (트랙패드/F2/ROI/클릭 버그 즉시 제거 + 점별 무회귀 안전망) | `replay.rs`, `case.rs`, `window_capture.rs`, `capture.rs`, `selection.rs`, `captureOverlay.js`, `CaptureOverlay.svelte` | F2 입력 복구, 휠 `36px` 정규화, 기존 272점 하락 **0건** |
| **Phase 1**<br/>`1-A` 자기 창 + `1-B` UIA DPI | **23%** | `SCREEN_INK_SELF_CAPTURE=legacy` 롤백 스위치 제공 | `snapshot.rs`, `service.rs`, `quick.rs`, `pins.rs`, `timer.rs`, `macos/capture.rs`, `uia/msaa/ax.rs`, `recog.rs` | 뒤 창 유령 **0건**, 자체 UIA/AX **0회**, `rb12-win32` **100%**, `rb11-tip` **Top-1 100%** |
| **Phase 2**<br/>`2-A` 약경계 + `2-B` 타일/XY-Cut | **28%** | Phase 1과 병렬 개발, `SCREEN_INK_VISION_V3=0` 롤백 | `prep.rs`, `flat.rs`, `xycut.rs`, `ladder.rs`, `vision.rs` | `SelfDOM OFF` 순수 `W+V`에서 `RB-22` **Top-1 ≥ 90% · Top-3 ≥ 98%**, `rb12`/`rb14` 해결 |
| **Phase 3**<br/>융합 v3 · 스캔라인 · Hit-Zone | **20%** | `SCREEN_INK_HITZONE_V3=0` 롤백 | `recog.rs` | `cases` **Top-1 ≥ 96.9% · Top-3 ≥ 97.2%**, `RB-23` 오선택 **0건**, 떨림 전환 **0회** |
| **Phase 4**<br/>`4-A` 자체 DOM + `4-B` UX·i18n | **17%** | `SCREEN_INK_SELF_DOM=0` 롤백 | `SettingsWindow.svelte` 등 리포터, `selection.rs`, `areas/capture.{ko,en}.json` | `RB-21` **Top-1 ≥ 95% · Top-3 = 100%**, 영어 브레드크럼 완결 |

---

## 4. 전역 버그 카탈로그 (23건) & 5단계 디버깅 플레이북

### 4.1 구조적 대형 버그 (`BUG-M01` ~ `BUG-M08`)
- **`BUG-M01` (P0 라이브 회귀 · F2 무반응)**: [window_capture.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-app/src/window_capture.rs#L48-L70)의 `window_input`이 단일 표면 배치 입력(`MoveBatch` → `MoveWithMods`, `GestureDown` → `DownWithAlt`, `GestureUp` → `UpWithMods`)을 매칭하지 않고 `_ => {}`로 버려 F2 창 고르기가 멈출 수 있음 → `window_input` 확장으로 즉시 수정.
- **`BUG-M02` (P0 · 자기 창 유령/누락)**: [snapshot.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-domain/src/snapshot.rs#L148), macOS [capture.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-platform-macos/src/capture.rs#L195-L217), [quick.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-app/src/quick.rs#L107) `own_pid` 배제 → `SurfaceRegistry` 통합.
- **`BUG-M03` (P1 · 저대비 맹점)**: [prep.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-vision/src/prep.rs#L170-L208) `GRAD_THRESHOLD=24` / `FLAT_STEP_LUMA=15` → `WeakEdge` 이중 CSR + `Veto`.
- **`BUG-M04` (P1 · 30만 화소 포기/사다리 트렁케이션)**: [flat.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-vision/src/flat.rs#L184), [ladder.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-vision/src/ladder.rs#L9-L17) → `8×8` 배리어 타일 + `XY-Cut` + 계층 `12+12` + 적응 코너.
- **`BUG-M05` (P1 · UIA 0.5x 가상화)**: [dpi.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-platform-windows/src/dpi.rs#L5) 통념 반례(`rb12-win32`) → `uia.rs` 보정 + `normalize_virtualized_elements`.
- **`BUG-M06` (P1 · ROI `v_ready` 스냅 비활성)**: [capture.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-app/src/capture.rs#L540-L549) `vision.support(monitor)` → 후보별 `support_occluded` 전환 + `children()` 비동기화.
- **`BUG-M07` (P1 · 비대칭 패널 증발/비포함 사슬)**: [recog.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-domain/src/recog.rs#L575-L702) `MERGE_IOU=0.90`, `size_fit` 60% 절벽 → 무차원 `is_structural_duplicate` + 포함 DAG + `size_fit_v3`.
- **`BUG-M08` (P1 · 복합 가림 손실)**: [recog.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-domain/src/recog.rs#L357-L395) 8개 상한 + 단일 최대 사각형 30% + 변 전체 0점화 → 무제한 스캔라인 `O` + `support_visible`.

### 4.2 미세 · 인터랙션 · 좌표 · 마감 버그 (`BUG-U01` ~ `BUG-U15`)
- **`BUG-U01`**: [captureOverlay.js](file:///c:/Users/User/Desktop/vibecoding/screen-ink/packages/ink-ui/src/lib/models/captureOverlay.js#L380-L383) 트랙패드 연속 `deltaY` 0 누적 폭주 → `WheelAccum(36 CSS px)` + `180ms`/반전 초기화.
- **`BUG-U02`**: [selection.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-domain/src/selection.rs#L681-L694) 클릭 `Down→Up` 사이 `refresh()` 사슬 변조 → `self.pressed.is_some()` 시 `refresh()` 차단.
- **`BUG-U03`**: [captureOverlay.js](file:///c:/Users/User/Desktop/vibecoding/screen-ink/packages/ink-ui/src/lib/models/captureOverlay.js#L36-L44) 우하단 `clientX = viewportW` 반올림 시 `bx + bw` 경계 이탈 → `floor` + 뷰포트 내 `[bx, bx+bw-1]` 클램프.
- **`BUG-U04`**: [CaptureOverlay.svelte](file:///c:/Users/User/Desktop/vibecoding/screen-ink/packages/ink-ui/src/lib/screens/CaptureOverlay.svelte#L1486) `cursorPhys(round)` vs 확대경 `clientToImagePixel(floor)` `1px` 어긋남 → 단일 `clientToPhysicalPixel` 통합.
- **`BUG-U05` / `BUG-U06`**: [CaptureOverlay.svelte](file:///c:/Users/User/Desktop/vibecoding/screen-ink/packages/ink-ui/src/lib/screens/CaptureOverlay.svelte#L1891) `Shift` keydown 즉시 색 전환 vs `Shift+클릭`/`Shift+드래그` 간섭 + `GestureDown.shift` 누락 → 순수 탭(`keyup`) 토글 및 `GestureDown.shift` 추가.
- **`BUG-U07` / `BUG-U08`**: 200% `4px` 보더 내벽 스냅(`rb12`) → `border_ring_snap`; `rb11-tip` 초소형 툴팁 창 내 V 조각 우선 → 소형 `tool` 창 우선.
- **`BUG-U09` / `BUG-U10`**: [SettingsWindow.svelte](file:///c:/Users/User/Desktop/vibecoding/screen-ink/packages/ink-ui/src/lib/screens/SettingsWindow.svelte#L642) `.ink-nav-spacer` `data-tauri-drag-region` 트랩 및 `LevelIntent` 패널 구분 불가 → `SelfDomNode.role` 우선 + `LevelIntentV2`.
- **`BUG-U11` / `BUG-U12`**: [capture.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-app/src/capture.rs#L971-L979) `settled_hover` 배치 스킵과 히스테리시스 충돌 → `transition_anchor` 기준 `2.5 논리 px` + `ΔS ≥ 0.12` 공간 데드밴드.
- **`BUG-U13` / `BUG-U14` / `BUG-U15`**: `Confirmed` `Ctrl+Z` 주석 라우트 충돌(`annotCanUndo == false`일 때 `rect_undo` 실행), `write_case` 자체 창 미기록(`self_surfaces`/`self_dom` 확장), [recog.rs](file:///c:/Users/User/Desktop/vibecoding/screen-ink/crates/ink-domain/src/recog.rs#L101-L128) 하드코딩 한국어 라벨의 영어 UI 유출(`capture.path.*` i18n 키 도입).

### 4.3 5단계 디버깅 플레이북
`SCREEN_INK_CASE_DIR` v2 현장 박제 → `--vision-only` vs 풀모드 3원 격리 → `capture.evidence` 시각 검증 → 반열린 좌표 4점 왕복 대조 → 단위/`cases/` 회귀 테스트 영구 잠금.

---

## 5. 고완성도 마이크로 디테일 7대 마감 계약

1. **반열린 물리 픽셀 `[x, x+w) × [y, y+h)` 4자 일치**: 포인터 변환·A-1 오버레이 변·확대경 십자선 중심·`image::crop` 1px 오차 `0`.
2. **트랙패드 `36 CSS px` 노치 누적 + `180ms`/방향 반전 리셋**: 사슬 끝 포화 미누적.
3. **클릭 `pressed` 잠금 & `Shift` 3종(`단독 탭` / `Shift+클릭` / `Shift+코너 드래그`) 무충돌**.
4. **혼합 배율(200%+100%) 접합부 A-1 가짜 테두리 숨김 + `Ctrl+A` 모니터/전체 토글 일관성**.
5. **브레드크럼 한·영 완결 (`areas/capture.{ko,en}.json` + `npm run i18n`)**.
6. **F2 라운드 코너 vs F1 직각 정밀 크롭의 시각-실제 픽셀 1:1 정직성**.
7. **타이머 0 결정론 · 개인정보 0 · 세션 종료 후 버퍼 즉시 0 MiB 반환**.

---

## 6. 검증 및 완료 게이트

- `AGENTS.md` 대표 검증 전수 실행: `npm run i18n:check`, `npm test`, `npm run check`, `npm run build`, 에셋/진행 검사 3종, `cargo test --workspace -- --test-threads=1`, Windows `clippy` 2종, `recog-replay --no-csv`.
- **점별 무회귀 + 신규 3종(`RB-21`, `RB-22` `SelfDOM OFF` 교차, `RB-23`) + 파라미터 동결 후 `recog-replay --holdout` 사후 1회 검증**(`holdout/`/`holdout2/` 열람·튜닝 절대 금지).

---

## 7. 구현 착수 전 사용자 결정 확인 사항

1. **지연 촬영(`Alt+F1`) 시 트레이 팝오버(`ink-popover`) 캡처 허용 정책**: 일반 F1/F2에서는 제외하고 지연 촬영 카운트다운 만료 시점에 열려 있는 경우에 한해 포함할지 여부 *(권장: 지연 촬영에 한해 포함)*.
2. **창 외곽 스마트 림 두께**: 창 테두리 안쪽 몇 논리 px를 "창 통으로" 우선 조준 림으로 둘지 (`8 논리 px` vs `10 논리 px`, *권장: `8 논리 px`*).
3. **`Confirmed` 상태 `Shift+클릭` 다중 영역 외접 병합 & `Ctrl+Z` 복원 포함 여부**: Phase 4 포함 여부 *(권장: 포함)*.
4. **구현 진행 순서**: `Phase 0`(라이브 핫픽스 + 점별 하네스) 및 `Phase 1`(자기 창 통창 + UIA DPI 보정)부터 먼저 실기 체감 검증 후 Phase 2~4로 이어갈지, 일괄 진행할지 여부 *(권장: Phase 0→1 선행 실기 검증 후 Phase 2→3→4 순차 완주)*.
