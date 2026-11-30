# F1 캡처 영역 조정 응답성 최적화 및 조작 고도화 PRD (`R-CAP-31`)

> 한 줄 목표: **이중 FHD · 100~200% 배율 환경에서 F1 캡처 영역 지정(`State::Confirmed`) 후 가로·세로·대각선 이동 및 변·귀 조정(`State::Adjust`) 시 발생하는 프레임 버벅임·레이아웃 재계산·캔버스 재할당·멀티 모니터 `gestureId` 드롭·`lostpointercapture` 되감김·`IslandHost ResizeObserver loop`를 제거하고, 2D 공간 자석 · `Shift` 비율 고정 · `M-CAP-SYNC v2` 계측을 도입해 즉시 반응하는 0-레이아웃 조작감을 달성한다.**

- **문서 상태**: 승인 · 구현 착수 (`R-CAP-31`, 기준 브랜치 `feat/foundation`, 선행 설계 `R-CAP-30` 후속)
- **검수 이력**: Claude Opus 5.5 high 아키텍처·회귀·분수 DPI·상태 기계 교차 검수 반영(2026-11-30)
- **기반 실측 근거**: `%LOCALAPPDATA%\com.ssamuniverse.shookshok\logs\Shookshok.log` (`M-CAP-SYNC mon=0 n=368 p50=0.20 p95=0.30 max=0.70 rtt_p95=3.10 rem_p95=0.10 ms coalesced=975 batches=494 stale=0 reconcile=0 ch=393`, `uia index 130~222 elements`, `ui ink-island: ResizeObserver loop completed with undelivered notifications`)

---

## 1. 문제 정의 및 코드 기반 근본 원인 분석

### 1.1 왜 `M-CAP-SYNC` 숫자는 0.30ms인데 체감은 버벅이는가?
`M-CAP-SYNC` v1은 `pointermove` → `flushPointerMove` 동기 시간과 IPC/Rust 처리 시간만 재고 있었다. 그러나 실제 사용자 화면이 멈칫하는 병목은 **그 이후 브라우저 스타일 재계산·레이아웃·페인트·캔버스 재할당·창 이동·222개 1D 자석 함정·상태 동기화 결함**에 집중되어 있었다.

### 1.2 확인된 근본 원인 목록

| 분류 | 파일 및 위치 | 확인된 결함 및 병목 | 체감 영향 |
|---|---|---|---|
| **R1. 4-quad · 테두리 매 프레임 레이아웃 재계산** | `SelectionFrame.svelte` | 4-quad 스크림이 `top/left/width/height` + `{#if}` 조건부 마운트, `.ink-sel-frame`이 `width/height` 직접 변경으로 4변(`.ink-sel-edge`) 레이아웃 재계산을 매 프레임 유발 | 대각선·변 드래그 시 프레임당 전체 DOM/페인트 무효화 |
| **R2. 주석 층 매 프레임 캔버스 재할당** | `AnnotateLayer.svelte` | `liveClip`이 축소 시에만 `bakedRect`를 유지하고 이동(`Grip::Move`)·확장(`Grip::Edges`) 시 매 프레임 백버퍼 2장 재할당 + 전체 획/모자이크 재배이크 + `left/top/width/height` 리플로우 | 주석 있는 상태에서 범위 이동·확장 시 심각한 랙 |
| **R3. 확대경 8단계 CPU↔GPU 복사** | `CaptureOverlay.svelte` · `Magnifier.svelte` | 매 이동 15×15 `getImageData` → JS 배열 복사 → `createImageData` → `putImageData` → `drawImage` 반복 | 매 프레임 불필요한 GC·픽셀 복사 비용 누적 |
| **R4. 무효 서버 에코 재대입 · 툴바 재마운트 · 핫 상태 프록시** | `CaptureOverlay.svelte` | ① `onIncomingCaptureView`가 시각 변화 없는 에코에도 `optimisticView` 재대입 ② `toolbarVisible` 해제로 `confirmed ↔ drag`마다 툴바 SVG/패널 언마운트·재마운트 ③ `captureView`/`cursorCss`/`rgb`/`patch` `$state` 깊은 프록시 ④ `dragging` 중 `gripCss=''` 깜빡임 ⑤ `.ink-size-badge` `bind:offsetWidth` 리플로우 | 드래그 시작/끝 1프레임 튐 및 Svelte 반응성·DOM 재구성 비용 |
| **R5. `IslandHost ResizeObserver loop` & 캡처 중 `reportBounds`** | `IslandHost.svelte` · `lib.rs` | ① `ResizeObserver` 콜백 내부에서 `springW/H` 동기 변이로 매 캡처마다 브라우저 에러 로그 다량 발생 ② 캡처 중에도 매 프레임 `reportBounds` 호출 ③ `Phase::Drag` 중 섬 창 도크/위치 전환 `SetWindowPos` 실행 | 콘솔 에러 폭주 + 드래그 중 Win32 창 이동 경합 |
| **R6. 멀티 모니터 `gestureId` 역전 드롭 (실제 버그)** | `captureSync.js` · `capture.rs` | `moveBatch`가 비제스처 호버에도 창별 독립 `gestureSeq`를 전송하고 `onServerGesture`가 서버 시퀀스를 동기화하지 않아, Mon A(3회) → Mon B(1회) → 우클릭 재호버 시 `gid=1 < gesture_seq=3`으로 Mon B 호버 입력 전량 드롭 | 듀얼 모니터 환경에서 한쪽 모니터 호버/재선택이 먹통처럼 보임 |
| **R7. 정상 `pointerup` 직후 `lostpointercapture` 되감김 (실제 버그)** | `CaptureOverlay.svelte` | `handlePointerUp`이 `capturedPointerId = null` 후 `releasePointerCapture()` 호출 시 브라우저가 즉시 `lostpointercapture`를 발화하고, `handlePointerCancelOrLost`가 이를 취소로 오인해 `optimisticView = captureView` 되감기 및 `cancelGesture` 전송 | 드래그를 놓는 순간 1~2프레임 옛 위치로 튀었다 돌아옴 |
| **R8. 1D 전역 UIA 222개 자석 함정 & Rust 중복 `edges()`/호버** | `capture.rs` · `magnet.rs` · `selection.rs` | ① 130~222개 UIA 사각형 전체의 `x`/`y`를 1D 전역 리스트에 합쳐 화면 먼 곳 북마크·단추 경계까지 8/12px 히스테리시스 함정 다발 발생 ② `Grip::Move`에서도 `ctx.edges()` 계산 및 `Down`→슬롭 초과 시 이중 계산 ③ 정착 호버 coalesced 다중 인식 반복 | 영역 이동/조정 시 8~12px마다 끈적하게 걸리는 조작감 |

---

## 2. 절대 불변식 및 회귀 방지 계약

1. **상수·직접 추적 보존**: `DRAG_SLOP = 4`, `GRAB_LOGICAL = 8`, `RELEASE_LOGICAL = 12`, `GRIP_LOGICAL = 6` 유지. `Grip::Edges`는 계속 커서 절대 좌표(`to`)에 직결(십자선/자석 정렬 보존, `selection.rs:1229` 테스트 불변).
2. **`C` 색 복사 & `magnifierReady` 보존**: `CaptureOverlay.svelte`의 `canSampleColor`는 DOM `patch` 객체 존재가 아니라 픽셀 샘플 가능 여부(`sampleOk`)와 `magnifierVisible`로 판정하되, `Grip::Move`로 이동 중인 동안만 확대경을 숨겨 불필요한 복사를 막는다.
3. **분수 DPI (100%·125%·150%·175%·200%) 무이음새 규칙**: 4-quad `left`/`right`와 4변 테두리는 **`1px` 요소 `scale`을 금지**하고 **`100px` 기준 크기 × `scale3d`**만 사용한다(`100 × {1, 1.25, 1.5, 1.75, 2}` = 정확히 정수 장치 픽셀). `top`/`bottom` quad는 `inset: 0` + `translate3d`로 스케일 없이 배치한다.
4. **F2 · F3 · Preview · `forced-colors` 하위 호환**:
   - `variant === 'window'`(F2 둥근 귀/2px 주황 테두리)와 `state === 'afterimage'`(0.4s 잔상)는 기존 경로를 100% 유지.
   - `RecordFrame.svelte`·`Preview.svelte`·`Magnifier(patch)` 호출부는 기존 props만으로 동일하게 동작.
   - CSS 색상 토큰 및 `forced-colors: active` 가시성 보존.
5. **Win32 `overlay::defer` 불변식**: `CaptureOverlay` / `show_island`에서 WndProc 재진입 방지를 위한 비동기 `overlay::defer` 경로는 절대 동기로 바꾸지 않는다.
6. **`R-LOG-1` 무개인정보 계측**: `M-CAP-SYNC v2` 지표(`eventToNextRaf`, `jankRatio`, `renderTask`)는 숫자 통계만 기록하며 좌표·창 제목·이미지를 포함하지 않는다.

---

## 3. 세부 작업 패키지 (`CAP-OPT-0` ~ `CAP-OPT-6`)

### `CAP-OPT-1`: 상태 동기화 버그 수정 + Rust 백엔드 핫패스 정리
- **멀티 모니터 `gestureId` 동기화 (`captureSync.js`, `state.rs`, `capture.rs`)**:
  - 비제스처 `moveBatch` / `pointerUp`에서는 `gestureId: undefined` 송신; `active`가 없을 때는 `cancelGesture` 미송신.
  - `CaptureView`에 `gestureSeq?: number` 추가, `onServerGesture` / `onServerView`에서 로컬 `gestureSeq = Math.max(gestureSeq, serverSeq)` 동기화.
  - Rust `GestureDown`에서 `self.cap.gesture_seq = self.cap.gesture_seq.saturating_add(1).max(down_gesture_id.unwrap_or(0))`로 단조성 보장.
- **`lostpointercapture` 되감김 차단 (`CaptureOverlay.svelte`)**:
  - `handlePointerCancelOrLost(e)`: `e?.type === 'lostpointercapture' && capturedPointerId === null`이면 즉시 반환.
- **Rust 백엔드 연산 절감 (`selection.rs`, `capture.rs`, `lib.rs`)**:
  - `Selector::armed_gesture(&mut self, ctx)`: `Grip::Move`이면 `ctx.edges()` 호출 생략(`Edges::default()`), 그 외는 `Down` 시 계산 결과를 `armed_edges`에 캐시해 슬롭 초과 시 재사용.
  - `Selector::is_settled_hover()`: `Hover { fresh: false, .. } && pressed.is_none()`일 때 coalesced `MoveBatch`는 `last_input_seq`만 최대치로 반영하고 **마지막 표본 1건**만 인식 실행.
  - `lib.rs` `TauriNotifier::capture()`: `view.selection.phase == Phase::Drag` 동안 `show_island` 창 이동/도크 플립 보류(`Confirmed`/`Hover` 시 즉시 반영).

### `CAP-OPT-2`: 프런트엔드 Zero-Reflow · GPU 합성 전용 전환
- **`SelectionFrame.svelte`**:
  - 4-quad 항상 마운트 + `translate3d` / `100px` `scale3d` + `contain: strict` + `will-change: transform`.
  - `variant !== 'window' && frameState !== 'afterimage'`일 때 `.ink-sel-frame` 크기 `0×0` 고정, 4변 `.ink-sel-edge`를 `100px×1.5px` / `1.5px×100px` 독립 `scale3d` 레이어로 분리, 4꺾쇠·8손잡이 항상 마운트 + `visibility`/`translate3d` 토글.
- **`CaptureOverlay.svelte`**:
  - `captureView`, `cursorCss`, `cursorPhys`, `rgb`, `patch`, `magSampleRect`를 `$state.raw`로 전환.
  - `visualSignatureOf(view)` 기반 무효 서버 에코 `optimisticView` 재대입 스킵.
  - 툴바 `toolbarMounted` / `toolbarShown` 분리: 드래그 중 숨김(`visibility: hidden; pointer-events: none; inert; backdrop-filter: none; clearTip()`), 재진입 시 0-마운트 비용 복원.
  - 드래그 중 `gripCss` 유지, `.ink-size-badge` 순수 문자 폭 계산으로 `ResizeObserver` 재순환 제거 + `contain: layout style paint; will-change: transform`.

### `CAP-OPT-3`: 주석 층(`AnnotateLayer`) · 확대경(`Magnifier`) · 섬(`IslandHost`) 최적화
- **`AnnotateLayer.svelte`**:
  - `liveClip === true` 진입 시 `engine.items` 전체 bbox + 안전 여백(`24 CSS px`) 합집합으로 `bakedRect`를 단 1회 확정하고, 드래그(축소·확장·이동) 동안 캔버스 재할당·재배이크 0회 보장.
  - `liveClip` 중 `.ink-annot`은 `translate3d(bakedRect)` 고정 배치 + `clip-path: inset(...)`로 실시간 클리핑(레이아웃 변경 0).
- **`Magnifier.svelte` & `CaptureOverlay.svelte`**:
  - `lensCanvas` (`willReadFrequently: true`)로 `offscreenCanvas` CPU→CPU `drawImage` 직접 부분 확대 복사, 중심 1×1 `getImageData`로 `rgb` 갱신. `Patch` prop 폴백 유지.
  - `Grip::Move` 이동 중 확대경 일시 숨김(`eyedropperActive` 제외).
- **`IslandHost.svelte`**:
  - `ResizeObserver`에서 `springW`/`springH` 쓰기를 `requestAnimationFrame`으로 지연하여 `ResizeObserver loop` 에러 완전 제거.
  - `captureSession !== null` 동안 `reportBounds` 및 `ResizeObserver`/`transitionrun` 추적 중지, 캡처 종료 직후 즉시 `measure()` 재개(결과 섬 버튼 클릭 보장).
  - `phase === 'drag'` 중 섬 스프링 크기 흔들림 동결.

### `CAP-OPT-4`: `M-CAP-SYNC v2` 계측 · 옵션 예측 미리보기 · Pixel/Golden/Unit 테스트
- `M-CAP-SYNC v2`: `eventToNextRafP50Ms`, `eventToNextRafP95Ms`, `jankRatio`, `renderTaskP95Ms` 수집·로그 기록.
- 숨은 설정 `capture.predictPreview` (기본 `false`): 활성화 시 `Grip::Move` 또는 `altDown`에만 1프레임 `getPredictedEvents()[0]` 표시 전용 미리보기.
- `capture_sync_golden.json` 확장(`spatialSnapSequences`, `adjustRectShift`), Rust↔JS 비트 일치 검증, 듀얼 모니터 `gestureId` 시뮬레이션, `lostpointercapture` 회귀 테스트, Playwright 배율×고대비 스크림 무결성 검사(`qa-snapshots.mjs` 확장).

### `CAP-OPT-5`: 2D 공간 스마트 자석 & `Shift` 코너 비율 고정
- **2D 공간 자석 (`magnet.rs`, `selection.rs`, `captureSync.js`)**:
  - `Edges.rects`에 창·자식·UIA 사각형 전달, 전역 `xs`/`ys`는 모니터·작업영역 + ROI 비전 경계만 유지.
  - `snap_point_spatial` / `snapPointSpatial`: 현재 선택 변의 직교 스팬 `±120 * scale` 안에 겹치는 사각형 변만 후보로 채택하고, 스팬을 완전히 벗어나면 유지 중이던 흡착도 해제.
  - 빠른 통과 억제: 연속 샘플 간 거리 `max(|dx|, |dy|) > round(36 * scale)`이면 신규 흡착 억제(이미 붙은 축 반경 내 유지, 감속 또는 `Up` 시에는 항상 흡착).
- **`Shift` 코너 비율 고정 (`selection.rs`, `capture.rs`, `captureSync.js`, `CaptureOverlay.svelte`)**:
  - 2축 코너 `Grip::Edges` 드래그 중 `Shift` 누름 시 `base.w / base.h` 비율 유지 + 가상 화면 클램프 (`adjust_rect_ext` / `adjustRectExt`, 양수 `floor(v + 0.5)`로 Rust↔JS 1px 일치, 뒤집힘/음수 모니터 포함). 1축 변·이동은 무시.
  - 활성 제스처 중 `Shift` 키는 JS(`colorFormat`) 및 Rust(`magnifier_key`) 양쪽에서 HEX↔RGB 토글을 차단하고, 비제스처 호버·확정 정지 상태에서는 기존 토글 동작 유지.

---

## 4. 검증 게이트 (`G0`~`G5`) 및 롤백 전략

- **G0 (회귀 0)**: `npm test`, `npm run check`, `npm run build`, `node scripts/progress.mjs --check`, `cargo test --workspace --exclude screen-ink --exclude ink-platform-windows`, `cargo test -p ink-platform-windows --lib -- dpi:: msaa:: magnifier::`, `cargo test -p ink-platform-windows --test rb15_16`, `cargo clippy --workspace --exclude screen-ink --all-targets -- -D warnings`, `recog-replay` 3종(`--vision-only`, `--holdout`, `--holdout2`) 모두 100% 통과.
- **G1 (논리/단위/골든)**: 듀얼 모니터 `gestureId` 시뮬레이션, `lostpointercapture` 무효화, `Edges` `Grip::Move` 0회/`Down` 1회, 2D 공간 자석·빠른 이동 억제, `Shift` 4코너 비율 고정(Rust↔JS Golden 비트 일치), `AnnotateLayer` 무재배이크 bbox.
- **G2 (픽셀 무결성 — Playwright)**: 배율 `{1, 1.25, 1.5, 1.75, 2}` × `forcedColors {none, active}`에서 4-quad 경계 틈/겹침 0px 및 `IslandHost` 연속 리사이즈 `ResizeObserver loop` 0건 자동 단언.
- **G3 (실기 Windows 11 듀얼 FHD 검증 — 배포 PC에서 후속 확인)**: 앱 실행 후 `M-CAP-SYNC` `raf_p95`, `jank`, `ResizeObserver` 0건 확인.
- **롤백 전략**: `capture.singleSurface=false` / `SCREEN_INK_LEGACY_FREEZE=1` 기존 긴급 우회 유지, `capture.predictPreview` 기본 비활성(`false`).
