# PRD — `Alt+2`·`Alt+1` 확대 화질 대폭 개선 및 필수 성능·최적화 마스터플랜 (`R-ZOOM-QUAL-V3`)

- **문서 ID**: `R-ZOOM-QUAL-V3` (선행 `R-ZOOM-QUAL` 커밋 `f56509e` 이후 후속 근본 개선)
- **작성일**: 2026-12-01
- **분석 대상 버전**: `v1.5.0` (커밋 `cbf0175`, 실행 바이너리 `C:/Users/User/AppData/Local/Shookshok/screen-ink.exe`)
- **심층 분석 협력**: OpenAI Codex (`gpt-6.2-astra`, `model_reasoning_effort="xhigh"`, read-only 교차 분석) × Antigravity 전수 검증

---

## 1. 개요 · 실측 환경 · 문제 정의

### 1.1 보고된 현상 및 실기 맥락
선행 `R-ZOOM-QUAL` 패치(`f56509e`)에서 WebGL2 셰이더, Windows WGC/DXGI 3단 백엔드, macOS Metal 제로카피 파이프라인이 도입되었음에도, 실사용 환경에서 여전히 다음 두 경로 모두 **확대 시 텍스트·UI 화질이 급격히 저하**되는 문제가 재현되고 있다.
1. **`Alt+2` 실시간 확대**: `1.2×` 진입 직후부터 작은 본문·한글 자모·UI 선이 부분적으로 뭉개지거나 흐려지고, 커서를 움직일 때 글자 획이 울렁거리며, `2.0×~8.0×`에서는 곡선(`ㅇ`, `ㅎ`)과 사선(`ㅅ`, `ㅈ`)이 거친 사각 계단으로 깨짐.
2. **`Alt+1` 판서 후 화면 확대 (및 `Alt+2 → Alt+1` 연동 판서)**: 정지 배경 확대 시에도 동일한 배경 텍스처 열화가 나타나며, 판서 중에 직접 그린 필기 획을 고배율로 확대할 때도 곡선 꺾임과 휠 재그리기 지연이 누적됨.

> [!NOTE]
> 첨부 이미지의 JPEG 헤더 실측 해상도는 **1024×575 (4:2:0)** 으로, 증상 위치 맥락(설정 화면 작은 한글·라벨과 판서 도구 모음) 확인용으로 활용했으며, 실제 픽셀 단위 원인 규명은 아래 실측 PC 환경·로그 및 소스 코드·수치 실험을 통해 확정했다.

### 1.2 로컬 실측 환경 및 `Shookshok.log` 지표

| 항목 | 실측 확인값 | 비고 |
|---|---|---|
| **GPU / 디스플레이** | `Intel(R) UHD Graphics 770` · 듀얼 FHD `1920×1080` (`0,0,1920,1080@100 \| 1920,0,1920,1080@100`) | **100% DPI (96 DPI, scale = 1.0)**, **60Hz** |
| **활성 설정 (`settings.json`)** | `zoom.startScale = 1.2`, `zoom.follow = "pointer"`, `zoom.shareCompat = false`, `draw.startZoom = 1.75`, `draw.smoothing = "light"` | 일반 WGC Shader v2 경로 활성 상태 |
| **실기 로그 (`Alt+2` 진입)** | `live zoom started with WGC Shader v2 backend` · `mode enter zoom [381 ms] (probe 0, magnifier 377, scale 1.2)` / `[301 ms] (magnifier 298)` | 콜드 스타트 **301~381 ms** 소요 |
| **실기 로그 (`Alt+2 → Alt+1`)** | `mode enter draw [208 ms] (from zoom, scale 1.8, frame reused, hide 9, capture 0, show 17, ui paint 136)` / `[195 ms] (ui paint 122)` | `capture 0` 뒤에 `original_frame()` GPU→CPU 읽기 선행 포함 |
| **실기 로그 (`Alt+1` 단독)** | `mode enter draw [167 ms] (capture 30, show 18, ui paint 112)` | GDI 30 ms + 웹뷰 `ui paint` **112 ms** |
| **실기 로그 (`ZoomDraw → Alt+2`)** | `zoom_draw return: total=50.8ms from_session=10 warm=true scale=1.80` · `mode exit zoom (421 ticks, 2.5 s)` | `ticks` 미초기화로 `421`은 누적 틱 수치 |

---

## 2. Codex (`gpt-6.2-astra` `xhigh`) 분석 결과 및 교차 검증표

Codex(`gpt-6.2-astra` / `xhigh`)가 수행한 수치 실험·코드 전수 추적 결과와 Antigravity 교차 검증 결과를 결합해 **확정된 사실(Fact)** 과 **추정/설계 제안(Estimate/Proposal)** 을 구분해 정리한다.

### 2.1 핵심 화질 결함 규명 (수치 재현 완료)

1. **주원인 — `Shader v2` Sharp-Bilinear의 저배율(`1.2×~1.8×`) 위상 맥놀이 (Phase Contrast Beating)**
   - Windows `Alt+2`([wgc_magnifier.rs#L190-L200](../../../crates/ink-platform-windows/src/wgc_magnifier.rs#L190-L200)), macOS `Alt+2`([metal_magnifier.rs#L207-L218](../../../crates/ink-platform-macos/src/metal_magnifier.rs#L207-L218)), `Alt+1` WebGL2([webglBg.js#L169-L181](../../../packages/ink-ui/src/lib/ink/webglBg.js#L169-L181)), CPU 참조([zoom_filter.rs#L249-L270](../../../crates/ink-domain/src/zoom_filter.rs#L249-L270)) 모두가 동일한 수식을 사용한다:
     $$t = o + (j + 0.5) \cdot d - 0.5, \quad f = \text{fract}(t), \quad u = \text{clamp}\!\left(\frac{f - 0.5}{d} + 0.5,\; 0,\; 1\right)$$
   - `d <= 1`일 때 한 원본 픽셀 주기 중 두 색을 섞는 보간 구간 폭은 `d`이고, `1 - d`만 평탄하다. **FHD 100% DPI(`1px` 한글 획)** 에서 `1.2×`(\(d = 5/6 \approx 0.833\))를 쓰면 픽셀 주기의 **83.3%가 선형 보간**되어 1px 세로획이 출력 2픽셀에 쪼개질 때 검은 중심이 회색으로 희석된다.
   - Codex가 `cpuReferenceRenderRgba8()`([webglBg.js#L223](../../../packages/ink-ui/src/lib/ink/webglBg.js#L223))에 불투명 흰 바탕(`255`) 위 검은 `1px` 세로획(`0`)을 100개 위상으로 이동해 실측한 결과는 다음과 같다:

| 배율 | Sharp-Bilinear v2 최악 픽셀값 (`0`=검정, `255`=흰색) | 체감 증상 |
|---|---|---|
| **`1.2×`** (`zoom.startScale` 기본값) | **`0 ~ 102`** | 최악 위상에서 검은 1px 획의 피크 대비가 **60% 수준으로 급락** (출력 6px 주기 얼룩) |
| **`1.5×`** | **`0 ~ 64`** | 같은 글자 안에서도 인접 세로획 농도가 ~25%씩 들쑥날쑥 |
| **`1.8×`** | **`0 ~ 26`** | 중심 대비는 개선되나 경계 분배 비율이 위상마다 변동 |
| **`2.0×`, `4.0×`, `8.0×`** | **`0 ~ 0`** | 축 정렬 1px 직선 중심만 보존, 사선·원형 자소는 도트 계단 |

   - 게다가 `follow="pointer"`([zoom.rs#L211-L215](../../../crates/ink-domain/src/zoom.rs#L211-L215))는 커서 `1px` 이동마다 `o`를 `(1 - 1/s)` 원본 px만큼 연속 이동시키므로, 정지 화면 위에서도 패닝할 때마다 글자 획이 **실시간으로 흐려졌다 선명해지는 shimmer 현상**을 만든다.
   - 기존 단위 테스트([zoom_filter.rs#L455](../../../crates/ink-domain/src/zoom_filter.rs#L455))는 고정 원점 `(16, 6)`의 한 행만 검사했기 때문에 이 위상 대비 하락을 놓쳤다.

2. **고배율(`2.0×~8.0×`) 계단 · Dead RCAS · ClearType 번짐**
   - `2×~8×`에서는 각 축 주기의 \(1 - 1/s\) (예: `8×`는 **87.5%**)가 평탄부(최근접 복제)로 처리되어, 방향성 추정 없이 `ㅇ`, `ㅎ`, `ㅅ` 및 대각선 UI 아이콘이 **거친 사각형 도트 계단**으로 확대된다.
   - `cas_strength` uniform과 `FilterMode::EasuExp`·`compute_luma_rcas_gain`([zoom_filter.rs#L25-L29,L147](../../../crates/ink-domain/src/zoom_filter.rs#L25-L29))이 정의돼 있으나, **HLSL·GLSL·MSL 세 셰이더 본문 모두 해당 분기와 샤프닝 코드가 전혀 없어**(`cas_strength = 0.0` 고정, dead uniform) 대비 복원이 0%이다.
   - 100% DPI ClearType 텍스트의 R/G/B 서브픽셀 경계는 확대 후 여러 출력 픽셀로 넓어져 위상별로 명도·색조가 달라지며(`[추정]` 실기 한글 외곽 색번짐 가중), SDR UNORM 코드값 직접 보간과 선형광 보간의 경계 균형도 텍스트 전용으로 다듬어지지 않았다.

3. **백엔드 · `Alt+1` · 판서 획 · 실패 가시성 결함 전수 대조표**

| 구분 | 파일:줄 (교차 검증 완료) | 확정 원인 및 화질·안정성 영향 |
|---|---|---|
| **WGC 치수/빈 프레임** | [wgc_magnifier.rs#L539-L541,L808-L819](../../../crates/ink-platform-windows/src/wgc_magnifier.rs#L539-L541) | `GpuPresenter::render`가 `cap_size`에 `(surf.w, surf.h)` 대신 `(mw, mh)`를 전달해 캐시가 모니터보다 클 때 유효 영역이 잘릴 위험 존재. `ContentSize`가 `0`일 때도 `Ok(cs)`로 첫 프레임 성공 처리 위험. |
| **WGC HDR 클리핑** | [wgc_magnifier.rs#L743,L801](../../../crates/ink-platform-windows/src/wgc_magnifier.rs#L743) · [dxgi_duplication.rs#L195](../../../crates/ink-platform-windows/src/dxgi_duplication.rs#L195) | DXGI는 HDR(`RGBA16F`)을 협상하나 1순위 WGC 풀은 `BGRA8` 고정이어서 HDR 모니터에서 WGC가 먼저 선택되면 하이라이트 클리핑 발생(`[추정]` HDR 실기 확인 필요). |
| **macOS Metal 프레임 누락** | [magnifier.rs#L232,L246](../../../crates/ink-platform-macos/src/magnifier.rs#L232) · [metal_magnifier.rs#L397](../../../crates/ink-platform-macos/src/metal_magnifier.rs#L397) | `render_pixel_buffer()`가 `in_flight >= 2` 또는 `nextDrawable` 실패로 `false`를 반환해도 호출자가 이를 무시하고 Metal 성공으로 간주해 프레임 누락·잔류 가능. |
| **macOS Scaled HiDPI 인계** | [magnifier.rs#L176-L195](../../../crates/ink-platform-macos/src/magnifier.rs#L176-L195) | Scaled HiDPI에서 `Alt+2 → Alt+1` 인계 시 `normalize_bgra_frame`이 물리 크기로 1회 리샘플해 라이브 대비 세부 묘사 차이 발생. |
| **`Alt+1` 판서 획 손실** | [inkEngine.js#L1736,L1896-L1898](../../../packages/ink-ui/src/lib/ink/inkEngine.js#L1736) · [rdp.js#L7](../../../packages/ink-ui/src/lib/ink/rdp.js#L7) | 확정 시 One Euro + RDP `ε = 0.5` 문서 px 단순화 적용 → **`8×` 확대 시 오차가 `4` 물리 px(200% HiDPI는 `8` 물리 px)로 팽창**하여 작은 한글 필기의 꺾임·필압 극값이 소실됨. |
| **`Alt+1` 배경 폴백 불투명성** | [DrawCanvas.svelte#L323-L351](../../../packages/ink-ui/src/lib/components/DrawCanvas.svelte#L323-L351) · [drawUi.js#L541-L549](../../../packages/ink-ui/src/lib/models/drawUi.js#L541-L549) | `usedGl` 및 2D 폴백(`imageSmoothingQuality='high'`) 진입 여부를 Rust 로그로 전혀 알 수 없음. 또한 `bgFailed=true`일 때도 `shouldEmitDrawFirstPaint`가 `true`를 반환해 동결 배경을 숨기고 `#2A2B2E` 자리표시자를 노출함. |
| **스냅샷 레이스 & 200ms 컷** | [live_zoom.rs#L215-L217](../../../crates/ink-app/src/live_zoom.rs#L215-L217) · [wgc_magnifier.rs#L1363](../../../crates/ink-platform-windows/src/wgc_magnifier.rs#L1363) | `original_frame()`과 `pause()`가 분리 호출되어 동적 화면에서 1프레임 어긋남 위험. 복귀 시 타임스탬프 하한이 `200ms` 경과 후 해제되어 지연 프레임 혼입 가능. |

---

## 3. 정량 목표 (현행 실측 vs 개선 목표 SLO)

> [!IMPORTANT]
> 아래 표의 **현행 수치**는 실기 로그·소스 코드·Codex 1차원 수치 실험에서 직접 확인된 값이며, **목표(SLO)** 는 구현 후 GPU Readback·합성 위상 차트·ETW/PresentMon 계측으로 최종 검증할 합격 기준이다.

| 영역 | 지표 | 현행 실측 / 확인값 | 목표 (SLO) | 검증 방법 |
|---|---|---|---|---|
| **화질 (저배율)** | `1.2×` 1px 검은 획 최악 피크값 (`0..255`, 낮을수록 선명) | **102** (분산 `0~102`, 40% 대비 손실) | **≤ 55** (위상 변동폭 ≤ 50% 감축, 획 소실 0) | 100-위상 이동 합성 차트 + GPU Readback |
| **화질 (중·고배율)** | `1.8×~8.0×` 1px 획 대비 / 사선 계단 | `1.8×` 최악 **26**, `2×~8×` 사선 계단 다발 | `1.8×` **≤ 26** 유지 + 사선·원형 엣지 계단 완화 + 오버슈트 **0** | 대각선/원/한글 자모 합성 차트 |
| **색/ClearType** | 무채색 입력 채널 차 증가량 / 1× 패스스루 | 색차 0 / 1× 0-LSB 일치 | 추가 색차 **0** (Luma-Only) / 1× **0-LSB** 불변 | RGB/BGR 서브픽셀 패턴 Readback |
| **진입 (`Alt+2`)** | Windows 콜드 스타트 (`mode enter zoom`) | **301 ~ 381 ms** (`magnifier 298~377`) | 콜드 **≤ 120 ms**, 2회차 이후 **≤ 45 ms (p95)** | 6단계 분해 타이밍 로그 |
| **진입 (`Alt+1` / 연계)** | `ZoomDraw` · `Alt+1` 첫 그림 (`ui paint`) | **112 ~ 136 ms** (+ `original_frame` 읽기 별도) | `ui paint` **≤ 25 ms**, 총 연계 진입 **p50 ≤ 25 / p95 ≤ 45 ms** | Rust+JS 통합 타임스탬프 계측 |
| **프레임·전환** | UHD 770 FHD@60 · M-series 4K@120 GPU 시간 | 8ms/16ms 폴링 혼재 | GPU **p95 ≤ 프레임 예산 70%** (`11.67 ms` / `5.83 ms`), 드롭 **< 1%** | GPU Query Timestamp / PresentMon / Metal |
| **메모리·안정성** | 100회 전환 누수 · 유휴 CPU · `bgEl` 상시 점유 | 2D `bgEl` 임시 할당 후 해제, `KEEP_WARM` 해제 누락 경로 | 100회 왕복 후 핸들·GPU 표면 누수 **0**, 유휴 GPU 워커 CPU **< 0.5%** | 100회 Soak 테스트 + 핸들/RSS 측정 |

---

## 4. 확대 화질 대폭 개선 설계 (`Shader v3` + 판서 잉크 정밀도)

### 4.1 업스케일링 알고리즘 대안 비교 (Codex 1D 수치 실험 결과 포함)

Codex가 동일 1px 검은 세로획 100-위상 차트에서 측정한 1차원 수치 비교(중앙 이웃 Local Min-Max 클램프 적용 기준)는 단일 고정 필터의 트레이드오프를 명확히 보여준다:

| 후보 필터 | `1.2×` 최악값 | `1.8×` 최악값 | `4.0×` 최악값 | 장점 | 단점 및 판정 |
|---|---:|---:|---:|---|---|
| **현행 Sharp-Bilinear v2** | 102 | **26** | **0** | 고배율 축 정렬 획 대비 100% 보존 | `1.2×~1.5×` 위상 변동 극심, 사선 계단 심함 |
| **Clamped Catmull-Rom `(0, 0.5)`** | **83** | 41 | 9 | `1.2×` 최악 대비 개선, 부드러운 전환 | 일괄 적용 시 `1.8×`/`4×` 축 정렬 글자가 뭉개짐 |
| **Clamped Mitchell `(1/3, 1/3)`** | 95 | 61 | 36 | 자연 영상·사진에서 부드러움 | 작은 고대비 한글·UI에 흐림 과다 (기본값 부적합) |
| **B-Spline `(1, 0)`** | 120 | 102 | 89 | 링잉 없음 | 원본 중심까지 흐려져 데스크톱 텍스트 부적합 |
| **1패스 적응형 하이브리드 + Luma-Only RCAS (`Shader v3`, 채택안)** | **≤ 55 목표** | **≤ 26 목표** | **0 (축) / 완화 (사선)** | 저배율 위상 안정 + 축 정렬 대비 유지 + 사선 방향성 보간 + 링잉/색번짐 0 | 셰이더 스칼라 연산량 증가(80~160 ops/px 내 설계 필요) |

### 4.2 채택 규격: 1패스 적응형 `Shader v3` (GLSL · HLSL · MSL 공통 SSOT)

모든 4대 경로(Windows `Alt+2`/`Alt+1`, macOS `Alt+2`/`Alt+1`)에 아래 단일 4단계 파이프라인을 적용한다.

1. **단계 A — `1.0×` 0-LSB 패스스루 및 축별 면적 다운스케일 (기존 무결성 100% 보존)**
   - CPU에서 `f64`로 계산한 `is_axis_grid_aligned` 통과 시 정수 `Load` / `texelFetch` / `read` 직행.
   - 한 축이라도 \(d_a > 1.0\) (Scaled HiDPI 등)이면 해당 축은 기존 Box/Area + sRGB↔Linear 전이(`d ∈ [1.0, 1.25]`) 유지.

2. **단계 B — 국소 구조·방향성 분석 기반 적응형 업스케일링 (\(d_x \le 1.0 \land d_y \le 1.0\))**
   - 4×4 이웃의 Rec.709 휘도 \(Y' = 0.2126 R' + 0.7152 G' + 0.0722 B'\)에서 다음 두 신호를 계산한다:
     - **축 정렬 직선 신뢰도 \(w_{\text{axis}} \in [0, 1]\)**: 수평·수직 1px 획의 고대비 2차 차분과 직교 방향 그래디언트 비율이 높을 때 \(w_{\text{axis}} \to 1\) (Sharp-Bilinear의 날카로운 중심 대비 유지).
     - **대각선·곡선 방향 신뢰도 \(w_{\text{dir}} \in [0, 1]\)** (구조 텐서 / Sobel 기반 접선 \(T\), 법선 \(N\) 추정): 방향 일관성이 높으면 이방성 커널 거리 \(r^2 = (q \cdot T / a)^2 + (a \cdot q \cdot N)^2\) (\(a \ge 1\))로 사선·원형 자소(`ㅇ`, `ㅅ`, `ㅎ`)를 따라 매끄럽게 보간하고, 교차점·모서리에서는 \(a \to 1\)로 연속 복귀해 이중 윤곽을 차단한다.
   - **저배율 위상 안정화 커브 (`1.0 < s < 2.0`)**: \(d \in [0.5, 1.0)\) 구간에서 평탄/전이 폭을 무조건 \(d\)에 고정하지 않고, 국소 대비가 큰 텍스트 경계에 Clamped Cubic(\(B=0, C=0.5\)) 가중치와 대칭 최소/최대 클램핑을 연속 혼합해 `1.2×` 최악 피크(`102`)를 대폭 낮춘다.
   - **링잉 제로(Zero-Overshoot) 클램프**: 모든 4×4 보간 결과 \(B_{\text{cubic}}\)을 중앙 2×2(또는 국소 4-이웃) 채널별 `[lo_c, hi_c]` 범위로 클램핑하고, 최종 기본색 \(B = \text{mix}(B_{\text{sharp}}, B_{\text{dir-cubic}}, \alpha)\) 역시 `[lo_c, hi_c]` 안에 가둔다.

3. **단계 C — 1패스 Luma-Only 대비 복원 (ClearType-Safe)**
   - 이미 읽은 4×4 이웃에서 중심 주위 3×3 Cross 휘도 통계(\(Y_{\min}, Y_{\max}, Y^*\))를 구하고, 배율 연동 게인 \(g(s) = g_{\max} \cdot \text{smoothstep}(1.0, 2.0, s)\)와 **색차 불변 델타 클램프**를 적용한다:
     $$\delta_{\text{raw}} = g(s) \cdot \bigl(\text{clamp}(Y^*, Y_{\min}, Y_{\max}) - Y'(B)\bigr)$$
     $$\delta = \text{clamp}\!\left(\delta_{\text{raw}},\; \max_{c \in \{R,G,B\}}(lo_c - B_c),\; \min_{c \in \{R,G,B\}}(hi_c - B_c)\right)$$
     $$C_{\text{out}} = B + \delta \cdot (1, 1, 1)$$
   - R/G/B에 동일한 스칼라 \(\delta\)를 더하므로 양자화 전 채널 간 차\((R-G, G-B)\) 증가량이 **정확히 0**이며, ClearType 서브픽셀의 무지개 색번짐을 키우지 않으면서 1.2×~8× 전체에서 또렷한 텍스트 대비를 복원한다.

4. **단계 D — 기존 80바이트 Uniform ABI 호환 유지**
   - [zoom_filter.rs#L35-L48](../../../crates/ink-domain/src/zoom_filter.rs#L35-L48)의 80바이트 레이아웃을 깨지 않고 기존 `_pad0`, `_pad1` 슬롯(바이트 오프셋 56, 60)을 `sharp_slope` / `dir_strength` 등 `v3` 실험·튜닝 파라미터로 승격하며, `cas_strength`를 실제 Luma-Only 게인 입력으로 연결한다.
   - 정식 **2패스(EASU → Luma-Only RCAS)** 는 `FLAG_FILTER_EASU_EXP` 비교 트랙으로 유지해 1패스 대비 실기 화질·대역폭 우위가 입증될 때만 승격한다.

#### 대역폭·연산량 예산 (`Intel UHD Graphics 770` 및 Apple Silicon 기준)

| 출력 갱신 모드 | 픽셀 처리량 | v2 (4탭, 20B/px) | v3 1패스 (12~16탭, 52~68B/px) | 2패스 비교 트랙 (76B/px) | 시스템 공유 대역폭 대비 여유 |
|---|---:|---:|---:|---:|---|
| **FHD 60Hz** | 124.4 Mpix/s | 2.49 GB/s | **6.47 ~ 8.46 GB/s** | 9.46 GB/s | UHD 770(i7-12700 기준 76.8 GB/s)에서 **11% 미만**, 1패스 충분히 여유 |
| **4K 60Hz** | 497.7 Mpix/s | 9.95 GB/s | **25.88 ~ 33.84 GB/s** | 37.82 GB/s | 1패스 우선, p95 ≤ 11.67 ms 검증 필수 |
| **4K 120Hz** | 995.3 Mpix/s | 19.91 GB/s | **51.76 ~ 67.68 GB/s** | 75.64 GB/s | Apple Silicon 4K@120에서 p95 ≤ 5.83 ms 관문 필수 |

> [!TIP]
> **텍스트·UI 전용 2-in-1 최적화**: `Shader v3`에서 이웃 4×4 텍스처를 1회만 읽어 방향성 보간과 Luma-Only 대비 복원을 **1패스로 완결**하면, 2패스 중간 렌더타깃(4K 기준 프레임당 66.36 MB 왕복)을 생략해 Intel UHD 770 내장 GPU의 메모리 대역폭 병목을 근본적으로 회피할 수 있다.

### 4.3 `Alt+1` 판서 후 확대 시 벡터 획·캔버스 품질 개선

1. **배율 적응형 벡터 정밀도 보존 ([inkEngine.js#L1896-L1899](../../../packages/ink-ui/src/lib/ink/inkEngine.js#L1896-L1899), [rdp.js#L7](../../../packages/ink-ui/src/lib/ink/rdp.js#L7))**:
   - 현재 확정 시 무조건 `ε = 0.5` 문서 px로 RDP를 돌리고 원본 점(`g.raw`)을 폐기한다. 이를 개선해 ① 획 단순화 허용 오차를 현재 뷰 배율과 DPR에 맞춰 \(\varepsilon_{\text{doc}} \le \min(0.20,\; 0.5 / (s \cdot \text{DPR}))\) 로 강화하고, ② 필압 극값(`p` local min/max)과 급격한 각도 변화(꺾임점)를 RDP 보호 점으로 고정한다. (기존 저장 JSON 스키마 `InkDocument v1` 호환 유지.)
2. **WGC/Metal/WebGL2 정합 및 실패 투명성 보완**:
   - [wgc_magnifier.rs#L541](../../../crates/ink-platform-windows/src/wgc_magnifier.rs#L541)의 `build_win_shader_uniforms` 첫 치수 인자를 `(mw, mh)` 대신 `(surf.w, surf.h)`로 수정하고, WGC `copy_frame`에서 `cw == 0 || ch == 0`이면 첫 프레임 준비 완료(`Ok(true)`)를 보고하지 않게 방어한다.
   - macOS [magnifier.rs#L232,L246](../../../crates/ink-platform-macos/src/magnifier.rs#L232)에서 `render_pixel_buffer()` 실패 시 미렌더 상태를 보존해 다음 `CADisplayLink` / 서비스 틱에서 즉시 재시도한다.
   - `DrawCanvas.svelte`는 `usedGl` 여부, 2D 폴백 사유, `drawingBufferWidth/Height`를 `draw_ready` 계측에 포함해 실기 진단을 투명화하고, `bgFailed=true`일 때는 [drawUi.js#L541](../../../packages/ink-ui/src/lib/models/drawUi.js#L541)이 성공처럼 동결 배경을 숨기지 않고 안전 복구/명시 오류 경로로 분기하게 고친다.

---

## 5. 필수 성능 및 최적화 설계

실측 로그(`Alt+2` 301~381 ms, `Alt+1` `ui paint` 112~136 ms, `ZoomDraw` 195~208 ms)와 코드 검역에서 확인된 4대 병목을 아래 파이프라인으로 제거한다.

```mermaid
flowchart LR
    subgraph OPT1["Opt-1: Alt+2 콜드 스타트 (381ms -> <= 45ms)"]
        DXBC["빌드 타임 Precompiled DXBC 내장 (D3DCompile 제거)"]
        ADAPT["어댑터별 D3D11 Device + Shader 상시 캐시"]
        WGC_SESS["세션별 WGC Capture만 On-Demand 시작/해제"]
        LAZY_WIN["WinMagnifier prewarm 지연 (shareCompat/폴백 시만)"]
        DXBC --> ADAPT --> WGC_SESS
    end

    subgraph OPT2["Opt-2: Alt+1 / ZoomDraw 첫 그림 (ui paint 136ms -> <= 25ms)"]
        SNAP["단일 원자 명령 pause_snapshot() (프레임+뷰 동시 고정)"]
        SHBUF["WebView2 SharedBuffer Packed BGRA8 (CPU 스왑 루프 제거)"]
        GL_UP["JS Uint8Array -> gl.texImage2D 직행 (ImageData/ImageBitmap 생략)"]
        SWIZ["WebGL2 FLAG_SWIZZLE_BGRA GPU 변환"]
        SNAP --> SHBUF --> GL_UP --> SWIZ
    end
```

### 5.1 Opt-1: `Alt+2` 진입 지연 최적화 (`301~381 ms → ≤ 45 ms`)
1. **빌드 타임 사전 컴파일 HLSL → DXBC 바이트코드 내장** ([wgc_magnifier.rs#L482-L496,L869-L897](../../../crates/ink-platform-windows/src/wgc_magnifier.rs#L482-L496)):
   - `build.rs`(또는 Windows 전용 `fxc`/빌드 스크립트 + 안전 폴백)로 `vs_main`/`ps_main`을 SM5 DXBC 바이트코드로 사전 컴파일해 바이너리에 내장한다. 런타임 매 진입마다 실행되던 `D3DCompile()` 2회를 완전히 제거한다.
2. **D3D11 장치·셰이더·표시 호스트 수명 분리 (Warm GPU Resource)**:
   - 현재 `WinZoomMagnifier::start_frame`([wgc_magnifier.rs#L1798](../../../crates/ink-platform-windows/src/wgc_magnifier.rs#L1798))은 매 진입마다 어댑터 열거, D3D11 Device/Context 생성, 숨은 호스트 HWND, SwapChain을 처음부터 다시 만든다.
   - 어댑터별 `ID3D11Device` + 컴파일된 VS/PS + 상수 버퍼를 캐시하고, 직전 모니터의 숨은 호스트 HWND + SwapChain도 짧은 유휴 TTL(또는 디스플레이 변경/device lost 전까지) 재사용해 **WGC 캡처 시작과 첫 프레임 획득만 수행**하도록 단축한다.
   - 단, 화면 캡처 세션(`GraphicsCaptureSession`)과 원본 화면 텍스처는 일반 종료(`Esc`/`Alt+2`) 시 즉시 해제하여 OS 캡처 점유·배터리 소모를 0으로 유지한다.
3. **미사용 `WinMagnifier::prewarm()` 지연 초기화** ([zoom_hud.rs#L150](../../../crates/tauri-plugin-screen-ink/src/zoom_hud.rs#L150)):
   - 현재 앱 시작 시 무조건 `WC_MAGNIFIER` 호스트 스레드·숨은 창을 미리 만들어 띄우지만, 실사용에서는 WGC가 1순위로 쓰여 미사용 상태로 메모리를 점유한다. `zoom.shareCompat == true`이거나 WGC/DXGI가 실패한 환경에서만 생성하도록 지연한다.
4. **6구간 진입 계측 세분화**:
   - `adapter/device`, `hwnd/swapchain`, `shader`, `start_capture→first_valid_frame`, `wait/present`, `hud`를 분리 로깅해 `377ms` 중 실제 지배 항을 수치로 확정한다.

### 5.2 Opt-2: `Alt+1` · `ZoomDraw` 첫 프레임 Zero-Decode 직행 업로드 (`ui paint 112~136 ms → ≤ 25 ms`)
1. **원자 스냅샷 명령 통합 (`pause_snapshot`)** ([live_zoom.rs#L215-L217](../../../crates/ink-app/src/live_zoom.rs#L215-L217)):
   - 기존 `original_frame()` → `pause()` 2단계 호출을 워커 단일 명령 `PauseSnapshot`으로 합쳐, 마지막으로 **실제 화면에 `Present`된 `(frame_id, viewport, valid_rect, format)`** 과 원본 텍스처 복사본을 원자적으로 동결·읽기한다.
2. **CPU 픽셀 변환 및 `createImageBitmap` 완전 제거** ([overlay.rs#L422-L435](../../../crates/tauri-plugin-screen-ink/src/overlay.rs#L422-L435), [drawFrame.js#L27-L39](../../../packages/ink-client/src/drawFrame.js#L27-L39), [webglBg.js#L495](../../../packages/ink-ui/src/lib/ink/webglBg.js#L495)):
   - **기존 5단계**: GPU `CopyResource+Map` → Rust `write_pixels()` 8.3~33.2 MB 전체 루프(`BGRA→RGBA`) → JS `new ImageData()` → `await createImageBitmap()` → `gl.texImage2D(..., ImageBitmap)`.
   - **개선 2단계**: Rust `write_pixels()`는 `copy_from_slice()`(행 패딩 없을 시 단일 `memcpy`)로 **Packed BGRA8 그대로** WebView2 `SharedBuffer`에 기록(메타데이터에 `format: "bgra8"`, `width`, `height`, `stride` 포함) → JS는 `Uint8Array(buffer)` 뷰를 `gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, uint8View)`로 직접 업로드한 뒤 `FLAG_SWIZZLE_BGRA`로 GPU에서 B↔R을 0비용 치환하고 `releaseBuffer` 즉시 해제.
   - **불변 조건**: 스포이트([DrawCanvas.svelte#L531](../../../packages/ink-ui/src/lib/components/DrawCanvas.svelte#L531)), 모자이크/내보내기([DrawOverlay.svelte#L449](../../../packages/ink-ui/src/lib/screens/DrawOverlay.svelte#L449)), 2D 폴백은 CPU 원시 버퍼(또는 지연 `ImageData` 변환)를 쓰도록 분리하고, GDI `BitBlt` 캡처 버퍼의 알파 채널 정책(불투명 `255` 강제 또는 셰이더 내 `alpha=1.0` 보장 + 내보내기 시 1회 처리)을 계약으로 고정한다.

### 5.3 Opt-3: 이벤트 기반 렌더 루프 · 주사율 동기화 · 판서 재그리기 · 수명 누수 수정

1. **Windows `Alt+2` 이벤트 기반 깨우기 ([wgc_magnifier.rs#L69,L1351,L1406](../../../crates/ink-platform-windows/src/wgc_magnifier.rs#L69))**:
   - `IDLE_SLEEP (8ms)` 폴링은 Windows 기본 15.6ms 타이머 해상도 하에서 15ms 이상 지연을 유발할 수 있다. WGC `FramePool::FrameArrived` 콜백과 `SharedState::set_viewport()` / `push_cmd()`가 Win32 Manual/Auto-Reset `Event` 핸들을 시그널링하게 바꾸어, 유휴 시 CPU 0%로 대기하고 새 프레임/뷰포트 변경 즉시 깨어나 `Present(1)`한다.
2. **동적 디스플레이 주사율 동기화 & `ticks` 계측 정상화 ([zoom_hud.rs#L112](../../../crates/tauri-plugin-screen-ink/src/zoom_hud.rs#L112), [live_zoom.rs#L349,L456](../../../crates/ink-app/src/live_zoom.rs#L349))**:
   - Windows `HudMagnifier`도 macOS처럼 대상 모니터 실주사율(60/120/144Hz+)을 조회해 서비스 틱 간격을 맞추고, `resume_zoom_from_draw()`에서도 `ticks = 0`을 초기화하며, `service_tick`과 실제 `gpu_presented` 카운트를 분리 기록한다.
3. **`DrawCanvas` 팬/줌 재그리기 & 메모리 할당 최적화 ([DrawCanvas.svelte#L249,L372,L434](../../../packages/ink-ui/src/lib/components/DrawCanvas.svelte#L249), [canvasRender.js#L265,L400](../../../packages/ink-ui/src/lib/ink/canvasRender.js#L265))**:
   - `ResizeObserver` 콜백에서 `canvasW`/`canvasH`가 기존과 동일하면 `bakedEl`/`activeEl`/`bgGlEl`의 `width`/`height` 재대입(백버퍼 재할당)을 건너뛴다.
   - 첫 이미지 로드 전 `bgEl` 2D 백버퍼(`~31.6 MiB` @ 4K) 할당을 막고, 실제로 GL이 실패했거나 칠판 모드로 바뀔 때만 지연 할당한다.
   - `renderItems()`에 **뷰포트 BBox 컬링**과 고정 필압 획의 **`Path2D` 캐시**(중점 2차 베지어 매 틱 재계산 제거)를 도입하고, 변동 필압 획은 굵기 변화가 미미한 인접 구간을 병합해 draw call 수를 줄인다.
4. **네이티브 핸들 및 WebView2 `KEEP_WARM` 누수 수정**:
   - [wgc_magnifier.rs#L509-L510,L724-L756](../../../crates/ink-platform-windows/src/wgc_magnifier.rs#L509-L510): `GpuPresenter` 생성 후 WGC `FramePool`/`Session` 생성이 실패해 `?`로 조기 반환될 때 `GpuPresenter::close()`가 호출되지 않아 `waitable` 핸들과 호스트 `HWND`가 남는 누수를 `Drop` 구현(RAII)으로 원천 차단한다.
   - [live_zoom.rs#L244,L477](../../../crates/ink-app/src/live_zoom.rs#L244): `ZoomDraw → LiveZoom` 복귀 후 최종 종료(`end_zoom_internal`) 시 `set_keep_warm(false)`가 호출되지 않아 숨은 오버레이 WebView가 저메모리 모드(`COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW`)로 복귀하지 못하는 누수를 수정한다.
   - macOS [magnifier.rs#L391,L812](../../../crates/ink-platform-macos/src/magnifier.rs#L391): SCK 도착과 서비스 틱의 중복 Metal 제출을 `(frame_id, viewport)` 더티 플래그로 통합하고, 매 프레임 `CVMetalTextureCacheFlush(..., 0)` 호출 빈도를 조절한다.

---

## 6. 단계별 구현 계획 (Phase 1 ~ Phase 4)

| 단계 | 목표 | 핵심 수정 대상 파일 · 심볼 | 완료 기준 |
|---|---|---|---|
| **Phase 1: 계측 & 위상 회귀 가드 구축** | 현행/개선 효과를 정량 비교할 위상 차트·계측 기반 확립 | `crates/ink-domain/src/zoom_filter.rs` (100-위상 차트 테스트 추가)<br>`packages/ink-ui/src/lib/ink/webglBg.test.js`<br>`crates/ink-platform-windows/src/wgc_magnifier.rs` (6구간 진입 계측)<br>`packages/ink-ui/src/lib/components/DrawCanvas.svelte` (`usedGl` 보고) | 100-위상 테스트가 현행 `1.2×` `102` 하락을 자동 검출, 실기 로그로 콜드 스타트/WebGL 상태 분해 확인 |
| **Phase 2: `Shader v3` 화질 혁신 (4대 경로 SSOT)** | `1.2×~8.0×` 텍스트·사선 화질 대폭 개선 및 ClearType 보호 | `crates/ink-domain/src/zoom_filter.rs` (`ZoomShaderUniforms` 슬롯 연결, CPU 참조 `v3`)<br>`crates/ink-platform-windows/src/wgc_magnifier.rs` (`HLSL_SHADER` v3, `cap_size` 수정)<br>`crates/ink-platform-macos/src/metal_magnifier.rs` (`MSL_SHADER` v3, `magnifier.rs` 실패 재시도)<br>`packages/ink-ui/src/lib/ink/webglBg.js` (`FRAG_SRC` v3) | `1.2×` 최악값 `102 → ≤ 55`, `1.8× ≤ 26`, 오버슈트 0, 색차 0, 1× 0-LSB 불변, CPU↔3GPU Readback ≤ 1 LSB 일치 |
| **Phase 3: 성능·최적화 및 수명 누수 해결** | `Alt+2` ≤ 45ms, `Alt+1` `ui paint` ≤ 25ms, 0% 유휴 CPU, 판서 획 보존 | `crates/ink-platform-windows/build.rs` + `wgc_magnifier.rs` (DXBC 내장, Warm Device/Shader, Event 대기, `GpuPresenter` `Drop`)<br>`crates/tauri-plugin-screen-ink/src/overlay.rs` + `packages/ink-client/src/drawFrame.js` + `webglBg.js` (Packed BGRA 직행 업로드)<br>`crates/ink-app/src/live_zoom.rs` (`PauseSnapshot`, `ticks` 리셋, `set_keep_warm(false)`)<br>`crates/tauri-plugin-screen-ink/src/zoom_hud.rs` (실주사율 틱)<br>`packages/ink-ui/src/lib/ink/{inkEngine,rdp,canvasRender}.js` + `DrawCanvas.svelte` (적응형 RDP, `Path2D` 캐시, `bgEl` lazy) | 콜드/웜 진입 SLO 달성, `ui paint` ≤ 25 ms, `8×` 필기 꺾임 보존, 100회 전환 핸들/RSS 누수 0 |
| **Phase 4: 회귀 방지 및 실기 최종 관문** | HDR · 혼합 DPI · Zero-Ghost-Ink · 내보내기 전수 검증 | `crates/ink-platform-fake/tests/zoom_draw.rs`<br>`crates/ink-platform-windows/src/zoom_policy.rs`<br>`packages/ink-ui/src/lib/models/drawUi.js` (`bgFailed` 복구 분기) | 0프레임 고스트 잉크, 스포이트/모자이크/Ctrl+C/Ctrl+S 100% 정상, Intel UHD 770 실기 합격 |

---

## 7. 검증 전략 · 리스크 및 완화 방안

### 7.1 회귀 방지 검증 매트릭스 (Codex 권고 기준 통합)

| 우선순위 | 검증 항목 | 합격 기준 |
|---|---|---|
| **P0** | **1× 무손실 & 좌표 정합** | 100%·125%·150%·200%·Scaled HiDPI·음수 좌표 모니터에서 `1×` RGB 불일치 **0 LSB**, `3840→3839` 비정수 격자 패스스루 거부 유지 |
| **P0** | **Zero-Ghost-Ink & 스냅샷 일치** | 동적 영상 패턴에서 `Alt+2 → Alt+1 → Alt+2` 전환 시 마지막 라이브·첫 판서·첫 복귀 프레임 동일 시점 일치, 잉크/툴바 잔상 **0 프레임** (`200ms` 컷 이후 지연 프레임 강제 주입 검증 포함) |
| **P0** | **스포이트 · 모자이크 · 내보내기 · HDR** | BGRA8 직행 업로드 경로에서도 스포이트가 필터링 전 원본 texel과 일치, F1/복원 모자이크 정상 블록화(회색/채널 반전 0), 확대 중 복사/저장이 모니터 전체 물리 해상도 유지 |
| **P1** | **다위상 텍스트·사선 화질 & GPU Readback** | `1.2/1.5/1.75/1.8/2/4/8×` × 100-위상 차트에서 피크 대비·분산·ClearType RGB/BGR 색차·오버슈트 전수 측정, 3개 GPU Readback과 CPU 참조 오차 ≤ 1 LSB |
| **P1** | **성능 및 프레임 페이싱** | Intel UHD 770 1080p@60 기준 `Alt+2` ≤ 45 ms(2회차), `ui paint` ≤ 25 ms, GPU p95 ≤ 11.67 ms, 표시 누락 < 1% |
| **P2** | **100회 전환 Soak & 예외 복구** | 100회 고속 왕복 후 Win32 핸들·DXGI 표면·WebGL 컨텍스트(≤ 1)·RSS(증가 ≤ 15 MB) 누수 0, `bgFailed`·`DXGI_ERROR_ACCESS_LOST`·`webglcontextlost` 자동 복구 |

### 7.2 주요 기술 리스크 및 완화 방안

1. **사전 컴파일 DXBC 도입 시 크로스 빌드 제약 (`AGENTS.md` 준수)**:
   - 저장소는 macOS 로컬에서 `cargo clippy --target x86_64-pc-windows-msvc` 크로스 검증을 수행하므로, `build.rs`가 Windows 전용 `fxc.exe` SDK 도구에 강하게 의존하면 macOS 크로스 체크가 깨질 수 있다.
   - **완화**: 오프라인 생성된 버전 관리 DXBC 바이너리(`crates/ink-platform-windows/shaders/*.dxbc` + 해시/CI 일관성 검사 테스트)를 `include_bytes!`로 포함하거나, `D3DCompile` 캐시를 프로세스 시작 시 `OnceLock` + 디스크 캐시(`%LOCALAPPDATA%\Shookshok\shader_cache`)로 병행해 크로스 컴파일 호환성과 0ms 런타임 로드를 동시에 달성한다.
2. **Packed BGRA WebView2 직행 업로드 시 2D 폴백 / 내보내기 호환성**:
   - JS `texImage2D`에 넘긴 `Uint8Array`만 가지고 있으면 GL 컨텍스트 손실(2D 폴백)이나 `exportImage()`(2D Canvas 합성) 시 원본을 다시 그려야 한다.
   - **완화**: `bgImage` 소스를 `{ kind: 'bgra', bytes, width, height, stride }` 또는 지연 변환 가능한 래퍼로 추상화해, 정상 GL 경로에서는 0-디코드로 업로드하고 2D 폴백/내보내기/스포이트(1×1 픽셀은 `bytes` 배열 직접 O(1) 인덱싱으로 `getImageData`조차 제거!) 시에만 즉시 참조하도록 설계한다.
3. **Adaptive Filter의 과도한 선명화 또는 계조 왜곡**:
   - 고대비 텍스트 튜닝이 사진·영상 그라데이션에 계단/잡음을 유발할 수 있다.
   - **완화**: 국소 대비(Contrast)와 그래디언트 이방성 연속 가중치로 텍스트 경계와 완만한 영역을 부드럽게 블렌딩하며, 모든 튜닝 상수는 `ink_domain::zoom_filter` 단일 SSOT 테이블과 100-위상 자동 시험으로 잠근다.

---

## 8. 확정 결정 사항 (2026-12-01 사용자 승인 완료)

1. **선명도 보정 정책 (B안 채택)**:
   - 설정창 \화면 확대\에 \텍스트 선명도 보정\(\zoom.crispText\, 기본값 \	rue\) 토글을 추가한다. 켜짐(\선명\)은 \Shader v3\ 적응형 + 대각선 이방성 + Luma-Only 대비 복원을, 꺼짐(\표준\)은 Clamped Catmull-Rom 4×4 보간을 적용한다.
2. **구현·배포 범위**:
   - Phase 1~4(계측·100-위상 시험 → \Shader v3\ 4대 경로 SSOT 및 \Alt+1\ 잉크 정밀도 → 성능/수명 누수 최적화 → 회귀 검증 및 \1.5.1\ 정식 배포) 전체를 일괄 실행한다.
