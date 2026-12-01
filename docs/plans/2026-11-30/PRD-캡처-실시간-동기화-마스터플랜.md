# 슉쇽 캡처 영역 지정 실시간 동기화·무잔상 고도화 마스터 플랜 (`R-CAP-30` / `M-CAP-SYNC`) — 2026-11-30

> 한 줄 목표: **이중 OS 창 비동기 어긋남과 70ms·GDI 재그리기 지연을 제거하기 위해, 네이티브 정지 창을 순수 정지 원본 배경 전용으로 분리하고 WebView 오버레이 단일 표면(`A-1` 4-quad 스크림 + 고정 장식, 전 구간 `0 ms`)과 Rust 제스처 문맥·순서 보장 `Channel` 동기화를 결합해 같은 화면 `0 px` 일치·무잔상 드래그를 달성한다.**

- **기준 상태**: 브랜치 `feat/foundation` · **Antigravity × Astra 6.2 high (`gpt-6.2-astra`) 공동 설계 검토안(2026-11-30)**.
- **구분 원칙**: 아래 원인 분석 중 정적 코드 구조는 저장소 파일 대조로 확인한 사실이며, 실제 프레임 시차(`1~3`프레임 여부)·PresentMon/ETW·고속 촬영 지연과 새 렌더러의 실기 성능은 **구현 전후 계측(`M-CAP-SYNC`, `M1`, `W20`, `M3`, `RB-20`)으로 확정**한다.
- **기본 활성화 원칙**: 새 경로는 단계 ② 시제품 관문과 기기별 실기(`CAP-SYNC-5` Windows · `CAP-SYNC-6` macOS)를 모두 통과하기 전까지 기능 플래그 뒤에 두며, 기본 활성화는 `W5`(`v0.4.1`) 배포 후보에서 결정한다.

---

## 1. 문제 정의 및 코드 검증 원인 분석

| 항목 | 코드에서 확인한 사실 | 보완·정밀화 및 실측 필요 사항 |
|---|---|---|
| **1. 이중 OS 창 비동기 어긋남 + 왕복 IPC 지연** | Windows(`nativeFrame=true`)는 `crates/ink-app/src/capture.rs` `redraw()`가 `overlay.highlight()`로 Win32 `ScreenInkFreeze`(`crates/ink-platform-windows/src/freeze.rs`)를 `UpdateWindow()`로 **동기** 갱신해 밝게 뚫고, 뒤이어 `emit_capture()`로 비동기 `screen-ink://capture` IPC를 WebView2(`CaptureOverlay.svelte`)에 보내 주황 테두리·꺾쇠·안내선을 그린다. `CaptureOverlay.svelte`는 `pointermove` → 다음 `rAF` 대기 후 `captureInput()`을 호출하고 응답 이벤트를 기다리며, 로컬 낙관적 드래그 미리보기와 in-flight 병합이 없다. macOS(`crates/ink-platform-macos/src/freeze.rs`)도 별도 `NSPanel`의 4개 dim `CALayer`와 `WKWebView` 간 동일한 이중 창 구조다. | 커서·확대경이 먼저 움직이고 밝은 영역과 주황 선의 갱신 시점이 갈라지는 구조는 확정됐다. 다만 실제 화면에서 벌어지는 시차가 정확히 `1~3`프레임인지는 **실기 계측 전까지 가설**로 다루며 `M-CAP-SYNC`에서 실측한다. |
| **2. Windows `freeze.rs` 큰 무효화 영역 동기 `SetDIBitsToDevice`** | `freeze.rs` `set_highlight()`는 `InvalidateRect(old)` + `InvalidateRect(rect)` 후 `UpdateWindow()`를 호출한다. `WM_PAINT`는 `ps.rcPaint`(외접 바운딩 박스)와 강조 영역의 교차를 구해 필요 시 `dim` 후 `bright`를 `SetDIBitsToDevice`로 그린다. 동일 사각형은 건너뛰고 `BeginPaint` DC는 갱신 영역에 클리핑되지만, 큰 영역을 조금만 움직여도 큰 갱신 사각형 전체의 동기 DIB 전송이 메인 스레드(`fn capture_input`)에서 일어난다. | 4K(3840×2160) BGRA 한 장의 물리 크기는 **31.64 MiB**이며 200% 배율이 이 물리 픽셀 크기를 다시 늘리지는 않는다. 매번 전체 화면을 복사한다고 단정할 수는 없으나, 축소·이동 시 `dim` + `bright` 2회 전송과 메인 스레드 블로킹이 IPC 적체를 악화시킨다. |
| **3. `SelectionFrame` 70ms 트랜지션 분리 + `aligned=false` 오프셋 + 핫패스** | `SelectionFrame.svelte`의 `.ink-sel-frame`은 `left/top/width/height`에 `70ms ease-out` 트랜지션을 두고, `captureOverlay.js` `resolveCaptureFrame()`은 `view.phase === 'drag'`일 때만 `instant: true`를 준다. 호버 이동·드래그 종료(`confirmed`)·방향키 조정 시 바깥 `div`는 70ms 미끄러지는 반면 내부 `<svg width/height>`와 네이티브 밝은 영역은 0ms 즉시 점프한다. 이동 경로에 매 프레임 `rootEl.getBoundingClientRect()`와 확대경 `getImageData()`가 포함된다. | 정지 상태에서도 기본 `aligned=false`일 때 SVG 패딩(`pad = 8`)과 꺾쇠 기준(`corner = 1`)의 차이로 꺾쇠가 선택 경계보다 약 **7 CSS px** 바깥에 놓인다. 이 의도된 간격은 지연·잔상과 구분해 설계 문서에 명시한다. 숨은 툴바의 `$derived` 및 `bind:offsetWidth`의 실제 레이아웃 비용은 프로파일로 확인한다. |
| **4. 중복 `Redraw`·전 창 브로드캐스트·`Up` 일관성 틈** | `crates/ink-domain/src/selection.rs` `State::Drag`는 자석에 붙어 `cur`가 그대로여도 매번 `Effect::Redraw`를 반환한다. `State::Adjust`는 사각형 동등성 가드가 있으나 같은 사각형에서 `Alt`·안내선만 바뀌는 경우까지 포괄하는 표시값 가드가 필요하다. `crates/tauri-plugin-screen-ink/src/lib.rs` `TauriNotifier::capture()`는 `app.emit()`으로 전 WebView 창에 브로드캐스트하고 `IslandHost.svelte`가 매번 `applyCaptureView()`를 탄다. 또한 `Drag::Up`은 직전 `self.magnet`을, `Adjust::Up`은 현재 `ctx.alt_down()`을 읽는 불일치가 있다. | 표시값 동등성 가드는 `(rect, guides, magnet, phase)` 전체를 비교해야 하며, `Drag`·`Adjust`의 `virtual_bounds` 클램프 및 `Up` 시점 `Alt` 판정을 통일해야 JS↔Rust 동등성이 보장된다. |

---

## 2. 아키텍처 대안 비교 및 최종 결정 (`A-1` 채택 · `B` 폴백)

### 2.1 단일 표면 아키텍처 후보 비교

| 방안 | 핵심 구조 | 장점 | 단점 및 리스크 | 판정 |
|---|---|---|---|---|
| **A-1: 네이티브 정지 원본 + WebView `4-quad` 스크림 & 고정 크기 장식** *(채택)* | 네이티브 정지 창(`ScreenInkFreeze` / macOS `NSPanel`)은 **순수 정지 원본 화면만 1회 표시**(드래그 중 갱신 0회). WebView 오버레이가 **겹치지 않는 4개 스크림 사각형(상·하 전폭, 좌·우 선택 높이) + 4변 테두리 + 고정 크기 꺾쇠·손잡이 + 1px 안내선 + 크기 배지 + `AnnotateLayer` 클립**을 단일 프레임에서 원자적으로 렌더링. | • 같은 화면 내 밝은 경계 ↔ 주황 선 ↔ 안내선 ↔ 주석 클립 **어긋남 0 물리 px** 보장<br>• 전체 화면 Canvas 할당(4K 33.18 MB) 회피<br>• 선 굵기·꺾쇠 모양 왜곡 없이 면은 이동/축척, 테두리는 변 길이만, 장식은 위치만 이동<br>• Windows·macOS·웹 미리보기 경로 일원화 | • 레이어 승격·투명 WebView 합성 비용 및 GPU 메모리가 실제로 0인지 보장되지 않음 → **Stage ② 시제품 실측 필수**<br>• 분수 DPI(125%·150%) 이음새 방지 규칙 및 초기 화면 섬광 방지 핸드오프 엄수 필요 | **1순위 채택** |
| **A-2: WebView 단일 `<canvas>` 2D** | 전체 화면 투명 `<canvas>` 하나에 `evenodd` 채움과 선·꺾쇠를 직접 그림. | • 둥근 구멍(F2)과 선을 한 드로잉 패스에 그리기 쉬움. | • DPR 적용 4K RGBA8 백버퍼 1장만 **33.18 MB** + 합성 버퍼 + 기존 확대경 오프스크린 버퍼가 추가됨.<br>• `desynchronized: true`는 지연을 줄일 수 있는 힌트일 뿐 HTML 표준상 tearing 가능성 존재(실험 시 `alpha:true, desynchronized:false` 시작 필요). | 미채택 |
| **A-3: `clip-path: polygon(evenodd)`** | 전체 화면 스크림 `div`에 동적 `polygon(evenodd, ...)` 적용. | • F1 사각 구멍 표현이 간결함. | • 매 프레임 변하는 4K 전체 화면 `clip-path` 마스크 재래스터 비용이 엔진마다 불안정하고, F2 둥근 창 곡선을 폴리곤만으로 정밀 표현하기 어려움. | 미채택 |
| **B: 네이티브 통합 (`GDI DIB+차분 BitBlt` / `Direct2D` + macOS `CALayer`)** | Windows `freeze.rs`가 DIB section/메모리 DC를 유지해 `old \ new`, `new \ old` 차분만 `BitBlt`하거나 Direct2D/Core Animation으로 스크림+테두리+꺾쇠+안내선을 직접 합성. | • WebView 스케줄링 의존도를 최소화할 수 있고 Snipaste/Snipping Tool에 가장 근접함. | • Windows(GDI/D2D)·macOS(`CALayer`)·웹 대체 경로 3곳에 테두리·꺾쇠·F2 둥근 귀·고대비(`forced-colors`)를 중복 유지해야 하며, WebView 확대경·배지·확정 손잡이·`AnnotateLayer`와의 창 간 시차가 남음. | **Stage ② 실패 시 폴백** |
| **C: 가상 화면 전체 단일 WebView 창** | 모니터별 창을 없애고 가상 데스크톱 전체를 덮는 단일 창 사용. | • 창 경계 횡단 IPC 제거. | • 혼합 배율·다른 주사율·macOS 전체 화면/Space 배치를 단일 창에서 다시 풀어야 해 회귀 범위가 과도함. | 기각 |

### 2.2 분수 DPI(125%·150%·200%) 이음새 0px 좌표 규약

1. **공유 정수 물리 경계 우선 계산**: 전역 선택 사각형을 정수 물리 좌표 `[L, R) × [T, B)`(`PhysRect`)로 단 한 번 확정한다.
2. **양 끝 공유 변환 (독립 반올림 금지)**: 각 모니터 `m`과 교차한 사각형 `[cL, cR) × [cT, cB)`에 대해 CSS `x`와 `width`를 각각 반올림하지 않고, **경계 4선(`xL, xR, yT, yB`)을 `(edge - origin) / scale`로 계산**한 뒤 사각형 폭·높이를 `xR - xL`, `yB - yT`로 맞춰 4개 스크림 조각과 테두리가 **정확히 같은 물리 경계를 공유**하게 한다(반투명 면 1px 겹침 금지 → 밝은 실금 및 짙은 겹침줄 원천 차단).
3. **모니터 접합부 가짜 변 제거**: 테두리와 네 귀 꺾쇠·손잡이는 교차 결과 사각형이 아니라 **전역 선택 `[L, R) × [T, B)`의 실제 외곽 변·귀만** 해당 모니터 영역에서 클리핑해 그린다. 멀티 모니터 경계선에 가짜 주황 선이나 꺾쇠가 생기지 않는다.
4. **F2 창 캡처 둥근 귀 & 스크림 색상 정합**:
   - F2(`variant='window'`)는 기존 `windowCornerRadius`(Windows 8 CSS px / macOS 10 CSS px)를 따르는 **작은 모서리 마스크 4개**를 네 귀에만 배치해 4-quad 스크림과 결합한다(출력 PNG의 귀 알파 `0` 처리는 기존과 분리 유지).
   - F1 캡처 스크림은 네이티브 `dim_half`(검정 50%)와 시각적으로 동일하도록 **F1 전용 캡처 스크림 토큰(`--ink-scrim-capture`: `rgba(0, 0, 0, 0.5)`)**을 정의해, 기존 일반 유색 `--ink-scrim`(`rgba(12,12,14,0.5)` / `rgba(8,8,10,0.55)`)과의 혼선을 없앤다.

### 2.3 첫 화면 핸드오프 규약 (섬광·이중 dim 0회)

- **채택 방식 — ‘네이티브 정지 원본 + 미리 준비한 웹 스크림’**:
  1. 진입 시 정지 스냅숏 캡처와 창 목록 수집을 완료한다(`R-CAP-1`).
  2. 네이티브 정지 창(`ScreenInkFreeze` / `NSPanel`)은 **50% 어둡게(`dim_half`) 없이 순수 밝은 원본만** 그린다(진입 CPU 복사 절감).
  3. 예열된 각 모니터 WebView는 초기 상태(커서 모니터 밝음 + 비커서 보조 모니터 50% dim 스크림)를 준비하고, 모니터별 준비 신호 **`(session, monitorId, epoch)`**를 보고한 뒤 네이티브 원본 창과 함께 노출 순서를 맞춘다.
- **기각 방식 — ‘네이티브 선 dim → 기존 `overlayReady`로 원본 전환’**:
  - 기존 `overlayReady`는 웹뷰 내부에서 `rAF` 2회 뒤에 발송되고 `service.rs`는 첫 모니터 응답 1건만 소비하므로, 이를 두 창 표시 전환 스위치로 쓰면 보조 모니터 이중 dim이나 밝은 섬광이 발생할 수 있다. 따라서 채택하지 않으며, 숨은 웹뷰의 첫 페인트 시간이 항상 `16 ms` 이하라는 가정도 두지 않는다.

---

## 3. 입력·자석 동등성·멀티 모니터 동기화 프로토콜

### 3.1 입력 수집 및 핫패스 경량화
- **입력 경로**: 기본 입력은 `pointermove`, 표시 갱신은 **rAF당 최대 1회**로 한다. `pointerrawupdate`와 예측 포인트(predicted points)는 기본 경로에서 제외한다.
- **자석 경계 추적**: `pointermove` 수신 시 브라우저가 지원하는 `e.getCoalescedEvents()` 표본을 함께 수집해 자석 히스테리시스(13px 이탈 후 10px 재접근 등) 판정 정확도를 유지한다.
- **역할 분리**: 확대경(`Magnifier`)은 **실제 커서 물리 좌표**의 원본 픽셀을 읽고, 선택 끝점·테두리·안내선은 **자석 스냅이 적용된 좌표**를 사용한다.
- **WebView2 핫패스 제거**:
  - `rootEl.getBoundingClientRect()`는 세션 진입·뷰포트 `resize` 때만 캐시(이동 루프 내 강제 레이아웃 호출 제거).
  - 드래그·조정 중 `.ink-size-badge`의 `backdrop-filter: blur(14px)` 제거(투명 합성기 readback 회피).
  - `AnnotateLayer`는 문서 원점(`anchor`)을 고정한 채 현재 선택 `frame`에 맞춰 **클립 영역만** 실시간으로 따라간다.

### 3.2 Rust 제스처 문맥 발급 및 JS↔Rust 순수 로직 동등성
- **제스처 문맥 1회 발급**: 사용자가 눌렀거나(`down`) 확정 범위를 잡기 시작하면 Rust가 해당 제스처용 문맥을 1회 발급한다.
  - Payload: `{ session, gestureId, baseSeq, mode: 'drag'|'adjust', grip, anchor|base|from, edges: { xs, ys }, snapState: { x, y }, layoutVersion }`.
  - 경계 수집 시점은 기존 Rust 규칙(새 드래그는 눌린 점 주위 `edges(down)`, 조정은 임계값 초과 점 주위 `edges(p)` + 모니터 경계)을 그대로 유지한다.
- **JS ↔ Rust 동등성 계약 (공유 Golden Fixture 필수)**:
  - 드래그 진입 임계(`DRAG_SLOP > 4` 물리 px), 자석 흡착/해제(`GRAB_LOGICAL = 8`, `RELEASE_LOGICAL = 12` × 현재 점 모니터 배율), 동률 우선순위, `Grip::Move` 무자석, 최소 `1×1`, 변 뒤집기 규칙이 양쪽에서 비트·정수 단위로 일치해야 한다.
  - **선행 정합성 수정(`selection.rs`)**:
    1. `Drag::Up`은 직전 `self.magnet`을, `Adjust::Up`은 `ctx.alt_down()`을 읽던 차이를 통일해 **놓기(`Up`) 직전 `Alt` 상태 변경을 즉시 반영**.
    2. 일반 `Drag`의 `rect_between()`에도 `Adjust`와 동일한 `virtual_bounds` 클램프 정책 명시·통일.
    3. `Redraw` 억제 가드를 `rect` 단독 비교가 아닌 **`(rect, guides, magnet, phase)` 표시 상태 전체 동등성 비교**로 확장.

### 3.3 순서 보존 배치, 장벽, 조정(`Reconcile`)
- **In-flight 제한 & 순서 보존**: 이동 IPC는 **진행 중 1묶음 + 대기 1묶음**으로 제한하되, 자석 히스테리시스 상태 전이가 어긋나지 않도록 마지막 점만 떼어 보내지 않고 **큐에 쌓인 순서 표본을 묶음으로 전달**해 Rust와 JS가 같은 순서의 표본을 소비한다.
- **순서 장벽(Ordering Barriers)**: `down`, `Alt` 누름/해제, `up`, 키보드 확정(`Enter`/`Ctrl+C`/저장)/취소(`Esc`)는 배치를 기다리지 않고 즉시 순서 장벽으로 직렬 처리한다. 특히 `up`은 마지막 좌표와 수식키를 실어 Rust가 최종 확정한 뒤 복사·저장·핀을 실행한다.
- **세대 폐기 & Tail Replay**: 모든 상태 응답에 `(session, gestureId, seq)`를 포함해 구세대/구순번 응답은 폐기하고, Rust 확정 상태가 로컬 낙관적 상태와 다를 때만 그 이후 미확인 표본만 재적용(reconcile)한다.

### 3.4 멀티 모니터 횡단 동기화 및 채널 분리
- **단일 입력 소유자**: `setPointerCapture`를 잡은 소유 모니터 WebView가 끝까지 입력을 받는다.
- **창 밖 전역 물리 좌표 보정 (Windows + macOS 공통)**: 소유 창 밖으로 커서가 나가도 소유 창의 DPI 배율로 좌표를 외삽하지 않는다. **macOS뿐 아니라 Windows 네이티브 어댑터에서도** 창 밖 좌표는 이벤트 시점에 대응하는 OS 전역 물리 좌표로 보정한다(현재 macOS처럼 처리 시점 커서를 뒤늦게 재조회해 지연된 `up`이 어긋나지 않게 이벤트 대응 좌표 검증 포함). 포인터 취소·캡처 상실·디스플레이 변경 시 `gestureId` 세대를 즉시 닫는다.
- **Tauri 순서 보장 `Channel` 타겟 전송**:
  - 연속 선택 표시값 `(seq, rect, guides, cursor, phase)`는 전역 `app.emit()`이나 `BroadcastChannel` 대신 **모니터별 등록된 Tauri `Channel`**로 전송한다.
  - 수신 대상은 **`oldRect ∪ newRect ∪ cursor`와 교차하는 모니터 합집합**으로 한정한다(방금 벗어난 모니터의 잔여 선도 즉시 지우기 위함).
- **섬(`IslandHost`) 델타 동기화**: 섬에는 크기(`W×H`)·경로·자석 태그·배치(`avoidRect`) 중 실제로 바뀐 값만 보내 `S09` 실시간 크기 표시를 유지하면서 불필요한 DOM/스프링 갱신을 차단한다.
- **`InkClient` / `FakeInkClient` 계약 유지**: 모든 신규 채널·제스처 문맥·준비 신호는 `packages/ink-client` 포트 계약과 가짜 클라이언트에 동일하게 반영해 브라우저 미리보기와 CI 재생 시험을 유지한다.

---

## 4. 움직임·UX 및 접근성 정책

1. **전 구간 선택 기하 위치 보간 `0 ms`**:
   - 기존 `SelectionFrame`의 `70 ms ease-out` 트랜지션을 제거하고 **`hover` · `drag` · `adjust` · 방향키 `1 px` · `confirmed` 전 구간에서 `0 ms` 즉시 전환**한다.
   - 이유: 호버에서만 70ms 보간을 남겨도 이동 직후 클릭 시 화면상 미끄러지는 중간 사각형과 실제 확정되는 후보 사각형이 불일치하고 잔상 감각을 만든다. `rAF`는 프레임 내 원자 합성을 위한 시계로만 쓴다.
2. **후속 완료 잔상(`R-CAP-26`) 보존**:
   - 선택 확정(복사·저장 등) 직후 **고른 자리 주황 잔상 `0.4초` (`35% → 0`)**는 완료 피드백이므로 그대로 유지한다(`prefers-reduced-motion: reduce` 시 비활성).
3. **고대비(`forced-colors`) 및 접근성(`R-UI-4`)**:
   - Windows 고대비 모드에서도 `A-1` 4-quad 스크림·4변 테두리·꺾쇠·손잡이가 시스템 강조색/텍스트색으로 명확히 구분되어야 한다.

---

## 5. 정량 관문(`M-CAP-SYNC`) 및 무회귀 판정 매트릭스

> 기존 진척표(`docs/progress/progress.json`)에서 `M11`은 이미 macOS 시스템 사건 항목에 사용 중이므로, 새 캡처 동기화 지표 ID는 **`M-CAP-SYNC`**로 고정한다. (`T` = 대상 디스플레이에서 실제 측정한 1 주사 주기)

### 5.1 `M-CAP-SYNC` 세부 합격 기준

| 측정 축 | 합격 기준 | 측정·검증 방법 및 주의사항 |
|---|---|---|
| **같은 화면 내 일치도** | 합성 격자에서 스크림 경계 · 주황 테두리 기준선 · 자석 안내선 · `AnnotateLayer` 클립의 설계 기준점 차이 **0 물리 px**, 직전 위치 잔여 선 **0프레임** | 드래그 확대뿐 아니라 **역방향 축소 · 모서리 반전 · 모니터 횡단 직후 · 호버→클릭** 검사. 의도된 선 굵기·꺾쇠 오프셋(`aligned=false` 7 CSS px)·F2 둥근 귀 AA는 기대 마스크에 포함. |
| **입력 추종 및 원격 표시 지연** | 합성 입력 발생 → 화면 실제 표시까지: 소유 화면 **`p95 ≤ 2T`** (60Hz 약 33.3 ms), 비소유 원격 화면 **`p95 ≤ 3T`** (60Hz 약 50.0 ms), 동일 `seq` 양 화면 시차 **`p95 ≤ 느린 화면 1T`** (60Hz 약 16.7 ms) | 60Hz / 120Hz 혼합 구성은 화면별 `T`로 각각 판정. 서로 다른 시계의 시각을 보정 없이 직접 빼지 않는다. |
| **프레임 누락 · 순서 · 확정 일치** | 고정 부하 합격 시나리오에서 앱 원인 표시 기회 누락 **0회**, 구 `seq` 회귀 **0회**, `up` 직전 유효 미리보기 ↔ 최종 crop 불일치 **0 px** | 자석에 고정돼 화면이 같거나 1주기 내 병합된 표본은 별도 집계. |
| **증거 기준 및 개인정보 0** | 앱 내부 구간 히스토그램(수신·판정·전송·장면 적용, 병합/폐기/보정 횟수) + **Windows PresentMon/ETW** + **합성 격자 프레임 번호·외부 고속 촬영** | **`rAF` 완료 콜백이나 IPC ACK는 화면 표시 완료 증거로 인정하지 않음.** `WDA_EXCLUDEFROMCAPTURE` 창이 빠질 수 있는 단순 화면 녹화 단독 판정도 금지. 로그에 실제 좌표 이력·창 제목·화면 이미지·인증값 저장 0건(`R-LOG-1`). |

### 5.2 기존 관문 무회귀 조건

- **`M1` & `W20` (진입 및 첫 후보 강조)**:
  - 학교 PC `n ≥ 100`에서 `M1`: **p50 ≤ 80 ms, p95 ≤ 150 ms, 캡처 단계 p50 ≤ 55 ms** 유지.
  - `W20` 4K 첫 후보 강조(`p95 ≤ 30 ms`): 기존 `W38` 27.8 ms의 종료점은 네이티브 GDI 반영이었다. `A-1`에서는 **실제 WebView 장면 적용 시점**을 종료점으로 재측정한다(기존 로그 자리에 스텁 로그만 남겨 허위 개선 금지). 커서 화면 첫 정상 장면 · 마지막 보조 화면 정상 dim · 첫 후보 표시를 분리 계측.
- **`M2` · `M3` · `M9` (시작·대기 메모리·장기 안정성)**:
  - 추가 상주 WebView 생성 금지(기존 예열 + 숨김 시 `MemoryUsageTargetLevel = Low` 유지).
  - 문서상 1차 원안 기준(`R-SYS-2`: 앱 본체 `≤ 150 MB`)과 3차/4차 현행 배포 관문(`앱 본체 ≤ 150 MB + Windows WebView2 합산 작업 집합 중앙값 ≤ 550 MiB`, `W23` 실측 229.7 MiB)의 적용 범위를 구분해 병기하고, 활성 중 GPU 메모리/최고점 및 종료 후 회수까지 기록한다. 200회 반복 후 증가 `< 5%`, 핸들 증가 `0`.
- **`M4~M8` · `M10` · `RB-20`**:
  - `M7` 100% + 125/150/200% 혼합 배율·음수 원점·좌우/상하 횡단에서 crop·확대경 색·핀 위치 오차 **0 px**.
  - `M8`/`M10` 인식 재생 Top-1/Top-3 기준선 유지 및 `RB-20` UI 멈춤 **100 ms 초과 0회** 재확인.
- **`R-SYS-6` · `R-UI-4` · `R-NET-1~2`**:
  - 장시간 대기·절전·DPI 변경·모니터 재연결 뒤 검은 화면·보조 화면 섬광·이중 dim `0회`. `nativeFrame=false` 경로도 동일 렌더러로 검증. 진단·동기화는 로컬 IPC만 사용(`R-NET-1~2`).

---

## 6. 5단계 세부 실행 마스터 플랜 (`CAP-SYNC-1` ~ `CAP-SYNC-6`)

> **핵심 배치 전략**: Stage ②(`CAP-SYNC-2`)에서 **첫 화면·스크림·M1·W20·분수 DPI 이음새 단독 시제품 관문**을 먼저 통과시킨 뒤 입력/자석/멀티 모니터 최적화를 쌓는다. Stage ② 실패 시 즉시 **방안 B(네이티브 통합)**로 전환한다.

| 진척 ID | 단계 | 범위 및 주요 대상 파일 | 완료 기준(관문) | 주 실행 기기 |
|---|---|---|---|---|
| **`CAP-SYNC-1`** | ① 기준선 · 픽셀 fixture · 선행 정합성 | • 현행 경로 지연/어긋남 기준선 계측<br>• 합성 격자 픽셀 fixture 및 JS↔Rust 공유 자석 fixture 구축<br>• `crates/ink-domain/src/selection.rs`: `Drag::Up` Alt 통일, `Drag` `virtual_bounds` 클램프 통일, `(rect, guides, magnet, phase)` 표시값 가드<br>• `packages/ink-ui/src/lib/models/captureOverlay.js`: 공유 정수 경계 변환 순수 함수 | • JS↔Rust 자석/클램프 golden test 100% 일치<br>• 기존 `cargo test` · `npm test` 통과 | 공통 (개발 환경) |
| **`CAP-SYNC-2`** | ② `A-1` 단일 표면 시제품 **(조기 Go/No-Go 관문)** | • `SelectionFrame.svelte` / `CaptureOverlay.svelte`: 4-quad 스크림 + 4변 테두리 + 고정 꺾쇠·손잡이 + `--ink-scrim-capture` + `0 ms` 위치 전환<br>• `crates/ink-platform-windows/src/freeze.rs` · `crates/ink-platform-macos/src/freeze.rs`: 순수 원본 1회 표시 경로(플래그 뒤)<br>• `crates/tauri-plugin-screen-ink/src/overlay.rs` · `crates/ink-app/src/service.rs`: 모니터별 `(session, monitorId, epoch)` 준비 신호 | • **M1** p50 ≤ 80 / p95 ≤ 150 ms<br>• **W20** 실제 WebView 적용 p95 ≤ 30 ms<br>• 초기 섬광·이중 dim **0회**, 125/150/200% 실금 **0 px**<br>• *(미달 시 방안 B 전환 결정)* | 개발 PC + 4K/분수 DPI Windows |
| **`CAP-SYNC-3`** | ③ 입력 · 낙관적 로컬 드래그 · 핫패스 정리 | • `crates/ink-app/src/capture.rs`: 제스처 문맥 발급(`session, gestureId, baseSeq, edges, snapState`), 순서 장벽(`down`/`Alt`/`up`/키), `(session, gestureId, seq)` 응답 태그<br>• `CaptureOverlay.svelte`: `pointermove` + `getCoalescedEvents()`, rAF 1회 병합, bounded ordered batching, tail replay 조정, 루트 rect 캐시, 드래그 중 배지 blur 제거 | • 소유 화면 추종 **p95 ≤ 2T**<br>• 구 `seq` 회귀 **0회**, `up` 미리보기↔crop 오차 **0 px**<br>• RB-20 멈춤 > 100 ms **0회** | 공통 + Windows |
| **`CAP-SYNC-4`** | ④ 멀티 모니터 `Channel` · 주석/F2/F3 통합 · `M-CAP-SYNC` 계측 | • `crates/tauri-plugin-screen-ink/src/lib.rs` · `packages/ink-client/src/`: 모니터별 Tauri `Channel`(`oldRect ∪ newRect ∪ cursor` 타겟팅), 창 밖 전역 물리 좌표 보정(Windows·macOS), 섬 델타 전용 갱신, `FakeInkClient` 동기화<br>• `AnnotateLayer.svelte`: 고정 원점 + 실시간 클립 동기화<br>• F2 4-corner 마스크, F3 녹화 선택 통합, `M-CAP-SYNC` 구간 히스토그램 계측 | • 원격 화면 **p95 ≤ 3T**, 양 화면 시차 **p95 ≤ 느린 1T**<br>• M7 혼합 배율/음수 원점/횡단 **0 px**<br>• F2/F3/주석/고대비 회귀 **0건** | 공통 |
| **`CAP-SYNC-5`** | ⑤ Windows 실기 검증 (`W2`·`W3` 연동) | • 학교 PC(듀얼 FHD 100%, `W2` 벤치 시트) 및 집 Windows(4K 200% + FHD 100%, 125%/150% 분수 DPI)<br>• PresentMon/ETW 프레임 간격 + 합성 격자 고속 판정 + `M1`/`W20`/`M3`(≤ 550 MiB, GPU 피크)/`M9`/`RB-20`/`R-SYS-6` | • Windows 전 관문 합격 보고서(`docs/benchmark/2026-11-30-cap-sync-win.md`) 작성 | **학교 PC** + **집 Windows** |
| **`CAP-SYNC-6`** | ⑥ macOS 실기 검증 (`W4` 연동) | • 맥 미니 Retina + 외장 모니터 횡단, `NSPanel` 순수 원본 핸드오프, `M-CAP-SYNC`·`M1`·`M7`·`F2`·`F3`·`R-SYS-6` 검증 | • macOS 합격 보고서 작성<br>• `CAP-SYNC-5` + `CAP-SYNC-6` 통과 후 **`W5` (`v0.4.1`) 기본 활성화 결정** | **맥 미니** |

---

## 7. 위험 관리 · 롤백 · 검증 예산

1. **기능 플래그 격리 및 즉시 롤백**:
   - `CAP-SYNC-2~4` 구현 중에는 기존 이중 창 경로를 보존한 채 설정/환경 플래그로 전환하며, `M1`·`W20`·`M-CAP-SYNC`·`M3` 중 하나라도 미달하면 기본값을 기존 경로로 유지한다.
2. **Stage ② 조기 피벗 규칙**:
   - WebView2 투명 합성에서 4-quad 스크림만으로 `W20`(4K 첫 후보 ≤ 30 ms) 또는 초기 섬광 0회를 달성할 수 없다면, 입력·자석 프로토콜로 넘어가기 전에 즉시 **방안 B(네이티브 차분 `BitBlt` / Direct2D + macOS `CALayer`)**로 전환해 매몰 비용을 막는다.
3. **기존 진척 보호**:
   - `docs/progress/progress.json`의 기존 macOS `M11`(시스템 사건·지역 시각)은 변경하지 않고 보존하며, `CAP-SYNC-1~6`은 새 트랙(`r4`)·단계(`P6`)에 초기 상태 `todo`로 편입한다. 실제 코드 구현과 기기별 실기 보고서가 확보될 때만 상태를 승격한다.
