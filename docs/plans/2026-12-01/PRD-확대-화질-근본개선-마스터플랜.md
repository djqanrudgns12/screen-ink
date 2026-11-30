# PRD — Alt+1·Alt+2 확대 화질 근본 개선 및 전 경로 통일 마스터 플랜 (`R-ZOOM-QUAL`)

- **문서 ID**: `R-ZOOM-QUAL` (`ZOOM-QUAL-1` ~ `ZOOM-QUAL-6`)
- **작성일**: 2026-12-01
- **기준 브랜치**: `feat/foundation`
- **설계 주체**: Antigravity × Codex `gpt-6.2-astra/xhigh` 대체 교차 검수 (`agent-bridge` 스레드 `20261130T154857-a3601c`, 판정: **조건부 채택**)
  - *참고(Claude 검수 차단 경위)*: 사용자 요청 1순위 검수자인 Claude Opus 5.5 xhigh는 `bridge_status` 실측 기준 연결된 3개 계정(`max 토큰`, `pro 토큰`, `dhrcjswh29`) 전체가 `2026-12-02 19:00`까지 토큰 한도 소진 상태로 차단되어 `codex (critical: gpt-6.2-astra/xhigh)`로 대체 교차 검수를 수행했다.
- **관련 문서**:
  - [PRD-실시간확대-원클릭-판서-고도화.md](file:///Users/bodyking/Desktop/Architecture/screen-ink/docs/plans/2026-12-01/PRD-실시간확대-원클릭-판서-고도화.md) (`R-ZOOM-DRAW`)
  - [PRD-캡처-실시간-동기화-마스터플랜.md](file:///Users/bodyking/Desktop/Architecture/screen-ink/docs/plans/2026-11-30/PRD-캡처-실시간-동기화-마스터플랜.md) (`R-CAP-30`)
  - [PRD-확대-커서-스타일-고도화.md](file:///Users/bodyking/Desktop/Architecture/screen-ink/docs/plans/2026-11-30/PRD-확대-커서-스타일-고도화.md)
  - [2026-11-30-school-pc.md](file:///Users/bodyking/Desktop/Architecture/screen-ink/docs/benchmark/2026-11-30-school-pc.md)

---

## 1. 배경 · 핵심 목표 · 제안 SLO

### 1.1 문제 정의 및 실측 환경
사용자는 `Alt+1`(정지 판서 확대) 및 `Alt+2`(실시간 확대)에서 확대하거나 줌인·줌아웃할 때 **배경 화면의 화질이 심각하게 저하되어 글자·UI가 심하게 깨지는 치명적 결함**을 보고했다.

전수 코드 검역과 실기 환경·로그 대조 결과, 선행 커밋 `0945af6`이 WebGL2(`webglBg.js`)와 Windows WGC D3D11 셰이더(`wgc_magnifier.rs`)를 도입했음에도 **4대 경로의 구조적 결함** 때문에:
1. **macOS `Alt+1`**에서는 CSS `<img>` `transform: matrix(...)` 분기(`DrawCanvas.svelte:268-276`)가 WebGL2를 **100% 우회**하고,
2. **macOS `Alt+2`**에는 GPU 셰이더가 전혀 없으며 베어 `CALayer`(`kCAFilterLinear`)에 `contentsScale`조차 미설정(`1.0` 고착)이고,
3. **Windows `Alt+2`**는 언패키지 Win32 빌드(NSIS `.exe`·포터블·`tauri dev`)에서 `graphicsCaptureWithoutBorder` 사전 검사에 탈락해 구형 흐린 `WC_MAGNIFIER`로 폴백하며 `Smooth`/`Instant`에서도 강제 폴백되고,
4. **공통 셰이더(`webglBg.js`, `wgc_magnifier.rs`)**조차 현행 수식·활성화·가시성 레이스·비정수 DPI 불일치 문제를 안고 있음이 확인되었다.

**검증 시점 실측 환경**:
- macOS `27.2.1` (Build `26B131`), Apple M6 (12-core GPU, Metal 4)
- 혼합 DPI 듀얼 모니터 (`cargo test -p ink-platform-macos -- 이_맥의_모니터와_창 --nocapture` 통과 실측):
  - 주 모니터: `DELL S2725QC` 물리 `3840×2160` (`1920×1080` 논리, `scale = 2.0`, `120Hz`)
  - 보조 모니터: `QX2716-HDMI1` 물리 `1920×1080` (`1920×1080` 논리, `scale = 1.0`, `144Hz`)
- 실행 로그 확인 (`~/Library/Logs/com.ssamuniverse.shookshok/Shookshok.log`): 질문 직전(2026-12-01 00:00~00:22 KST) `Alt+2` 및 `Alt+2 → Alt+1` (`frame reused`, `scale 1.2` / `scale 1.93`, `ui paint 62~220 ms`) 실행 확인.

> **fact vs proposal 구분 원칙**: 아래 표에서 **기존 실측**(`docs/progress/README.md`, `Shookshok.log`, `docs/benchmark/2026-11-30-school-pc.md`)과 **제안 합격선(SLO)**은 명확히 구분하며, 새 파이프라인의 최종 성능·무플래시·무잔상은 구현 후 자동 회귀 테스트 및 실기/외부 고속 촬영 관문(§10)을 통과해 확정한다.

### 1.2 핵심 목표
1. **4대 경로 단일 수학 규격 통일**: macOS `Alt+1`, macOS `Alt+2`, Windows `Alt+1`, Windows `Alt+2`가 모두 **동일한 GPU 샘플링·업스케일링·다운스케일링·1× 무손실 규칙**을 따른다.
2. **1.0× 무손실 + 1.01×~8.0× 텍스트 선명도 보장**: `1×`는 원본 픽셀과 0 LSB 일치하고, 확대 구간에서는 링잉·ClearType 색번짐 추가 없이 1px 한글/영문/코드 획을 또렷하게 보존한다.
3. **고주사율(120Hz/144Hz) + 혼합·분수 DPI(100/125/150/200%) 무결성**: macOS 120Hz/144Hz 및 Windows 언패키지·Optimus·HDR 환경에서도 구형 저화질 폴백 없이 부드러운 확대·패닝을 제공한다.
4. **`R-ZOOM-DRAW` 100% 무손실 통합**: `Alt+2 ↔ Alt+1`(원클릭 좌/우 왕복) 전환 시 동일 표시 시점 스냅샷·Zero-Pop·Zero-Flash·Zero-Ghost-Ink를 보장한다.

### 1.3 정량 목표 (제안 SLO vs 기존 실측)

| 지표 | 기존 실측(참고) | 제안 합격선 (SLO) | 검증 방법 |
|---|---|---|---|
| `1.0×` 원본 정합 (동일 SDR 격자) | 미계측 (macOS matrix/Scaled 이탈 위험) | 원본 RGB 불일치 **0 픽셀** (0 LSB 일치) | 비대칭 모서리·RGB/BGR·1px 격자·홀수 크기 패턴 해시 비교 |
| 확대 화질 (`1.2×~8.0×`, 기본 `v2-core`) | 베어 바이리니어 / 하드 클램프 Catmull-Rom | 독립 CPU 참조 대비 채널 오차 **≤ 1 LSB**, 오버슈트 **0**, 무채색 입력 새 색차 **0** | 합성 차트 + 실기 한글 받침/코드 판독 |
| macOS 콜드 `Alt+1` 진입 (`M4`) | 97~121 ms (`<img>` BMP, WebGL 업로드 미포함) | **p95 ≤ 150 ms** (BMP+WebGL 우선 측정 → 초과 시 `raw=bgra` 승격) | 8구간 분해 계측 로그 |
| `Alt+2 → ZoomDraw` 진입 (`M-ZD-ENTER`) | macOS 확대→판서 126~141 ms (재사용 미스) | Win WGC/DXGI **p50 ≤ 25 / p95 ≤ 45 ms**, macOS **p50 ≤ 45 / p95 ≤ 80 ms** | `R-ZOOM-DRAW` 계측 연동 |
| `ZoomDraw → Alt+2` 복귀 (`M-ZD-RETURN`) | `R-ZOOM-DRAW` 목표와 동일 | WGC/DXGI/Metal **p50 ≤ 16 / p95 ≤ 30 ms** | `R-ZOOM-DRAW` 계측 연동 |
| 전환 간 바탕 플래시 / 고스트 잉크 | 미확정 (가설 구간) | WGC/DXGI/Metal **0 프레임 플래시**, 고스트 잉크 **0 프레임** (`WinMagnifier`만 ≤ 1프레임) | 프레임 번호 패턴 + 외부 고속 촬영 |
| 고주사율 패닝 (`60 / 120 / 144Hz`) | macOS `CMTime(1,60)`·`16ms` HUD, 학교 PC 30fps(앱 루프) | GPU 시간 **p95 ≤ 프레임 예산(16.67 / 8.33 / 6.94 ms)의 70%**, 표시 누락 **< 1%** | PresentMon(Win) / Metal `presentedTime`(Mac) |
| 100회 왕복 자원 누수 | `WEBGL_lose_context` 누락 | **RSS 증가 ≤ 15 MB**, 활성 WebGL 컨텍스트 **≤ 1**, IOSurface/DXGI 누수 **0** | 100회 고속 Soak 테스트 |

---

## 2. 전수 검역 및 `codex` 교차 검수 확정 결함 카탈로그 (`Q-1` ~ `Q-7` + 추가 `P0`/`P1`)

정적 코드 대조로 100% 확인된 사실과 실기 계측으로 확정할 항목을 구분하여 기록한다.

### 2.1 핵심 화질·구조 결함 (`Q-1` ~ `Q-7`)

| ID | 경로 / 대상 | 코드에서 직접 확인한 사실 | 실제 영향 & 실기 검증 포인트 |
|---|---|---|---|
| **`Q-1`** | macOS `Alt+1` (`DrawCanvas.svelte:268-276`, `overlay.rs:284-290, 881-884`, `DrawOverlay.svelte:120-127`) | `overlay.rs`가 macOS `frame_url`로 `ink://localhost/frame/{session}/{monitor}?rgb=24`를 발급하므로 `DrawCanvas.svelte:268`의 `if (bg === 'frame' && frameLayer && image instanceof HTMLImageElement && image.src.startsWith('ink://localhost/frame/'))` 조건이 매번 참이 된다. **`glActive = false`로 WebGL2(`webglBg.js`)가 100% 우회**되고 `<img>`에 CSS `transform: matrix(s, 0, 0, s, tx, ty)`가 적용된다. (`overlay.rs:493` `Access-Control-Allow-Origin: *` 및 `DrawOverlay.svelte:122` `crossOrigin='anonymous'`는 이미 존재.) | 4K@2x 8× 시 기하학적 크기가 `30,720×17,280 px`에 달해 `WKWebView` `GraphicsLayerCA`의 저해상도 타일 클램핑·`kCAFilterLinear` 바이리니어 합성·줌아웃 후 열화 유발(WebKit Bug `#27684`/`#131873`). *(주: WebKit 내부 실제 할당 텍스처 한도와 1× 복귀 후 잔존 캐시 여부는 WKWebView 실측으로 확정.)* |
| **`Q-2`** | WebGL2 생명주기·메모리 (`DrawCanvas.svelte:246, 363-379, 882, 950-956, 1094`, `webglBg.js:153, 245-307`) | ① `bgEl`이 `getContext('2d', { alpha: false, willReadFrequently: true })`로 상시 4K(약 33.18 MB) 리사이즈됨(GL 정상 시 미사용). ② `<canvas bind:this={bgGlEl} hidden={!glActive}>`가 `display: none` 상태에서 `glBg.render()`가 먼저 실행되고 `preserveDrawingBuffer: false`와 맞물린다. ③ 언마운트 시 `layer.width = 0`이 `glBg?.destroy()`보다 먼저 실행되고, `destroy()`에 `WEBGL_lose_context`가 빠져 있다(`B-2`). ④ `webglBg.js`가 `drawingBufferWidth/Height`, `MAX_VIEWPORT_DIMS`를 확인하지 않으며, 업로드 영구 실패 이미지도 매 팬/줌마다 재시도한다. | `bgEl` 할당을 단순히 빼면 `paint()` 라인 247의 `!bgCtx` 가드가 즉시 반환하므로 함께 수정 필요. `hidden` 레이스/컨텍스트 고갈 시 첫 프레임 누락·검은 화면·2D 폴백 발생. |
| **`Q-3`** | 비정수 DPI 축 불일치 (`DrawCanvas.svelte:255-264, 278-298`, `canvasRender.js:87-89, 434-502`) | 배경은 `(dprX, dprY)`를 분리 계산해 전달하지만 `bakedEl`/`activeEl`(`base` 객체)에는 스칼라 `dpr`만 전달한다. `setViewTransform`, `drawSelection`, `drawMarquee`, `toCanvasRect`(이전/현재 dirty rect) 모두 스칼라 `dpr`을 사용한다. | Windows 125%/150%/175%에서 고배율 확대 시 배경 픽셀과 잉크/선택 손잡이/dirty rect 소거 영역이 서브픽셀 단위로 어긋남. |
| **`Q-4`** | `1×` passthrough 이탈 (`webglBg.js:13-43`, `coords.js:146-172`, `wgc_magnifier.rs:156-165`) | `webglBg.js:33-40`은 `texW === outW && texH === outH && |tx|<1e-3 && |ty|<1e-3 && |stepX-1|<1e-4`를 요구한다. `codex` 단위 검증 상 문서·뷰포트가 일치하는 125% 사례에서 `zoomAt()`은 정확히 `(1,0,0)`으로 돌아오나, **1px 크기 차이(`3840→3839` 등)에서 원점 0으로 `1×`를 강제하면 우측 끝 오차가 `0.99987 원본 px`가 되며**, 반대로 유효 크기 차이나 반픽셀 이동 시 passthrough 조건이 깨져 불필요한 보간 블러가 걸린다. | "부동소수 오차 정규화"와 "실제 픽셀 격자/크기 불일치 보호"를 분리하지 않으면 1× 복귀 후 흐려지거나, 반대로 1px 잘림·우측 밀림이 발생. |
| **`Q-5`** | macOS `Alt+2` 셰이더 부재·배율 누락·주사율 60Hz (`magnifier.rs:200-233, 563-573, 625-638, 679-691`, `freeze.rs:74-100`, `zoom_hud.rs:292`) | ① `MacMagnifier`는 GPU 셰이더 없이 베어 `CALayer` (`kCAFilterLinear`) + `setContentsRect`만 사용. ② `make_panel()`이 1×1 `NSPanel`에서 layer-hosting `NSView`(`setLayer` → `setWantsLayer(true)`)를 쓰고 하위 `image`·`cursor`를 수동 부착하지만 `root`/`image`/`cursor`(및 `freeze.rs` `Layers`) 어디에도 `setContentsScale(placed.scale)` 호출이 없어 기본 `1.0`에 고착된다. ③ `SCStreamConfiguration`이 `CMTime(1,60)` 고정이며 `zoom_hud.rs`도 `16ms`(62.5Hz) 고정이다. *(정정: 기존 목록의 `setScalesToFit(false)` 누락은 Apple 문서상 독립 창 캡처 전용이므로 Q-5 수정 대상에서 제외.)* | 진입 기본 `1.2×`부터 1px 글자가 바이리니어 블러로 뭉개지고, Retina `2.0×` ↔ FHD `1.0×` 모니터 간 이질감·120Hz/144Hz 스터터 발생. Scaled HiDPI는 `tex_size != out_size` 축소 필터링 필요. |
| **`Q-6`** | 현행 GPU 셰이더 한계 (`webglBg.js:66-116`, `wgc_magnifier.rs:65-136, 175`) | ① 두 셰이더 모두 4×4 등방성 Catmull-Rom 결과에 인접 2×2 `clamp(c, cmin, cmax)`를 건다. *(정정: `[0,0,1,1]` 위상 0.25에서 클램프된 Catmull-Rom은 `0.203125`, 바이리니어는 `0.25`로 동일 수렴은 아니지만, 1px 획 양옆 음의 로브 절단 및 등방성 4×4 분리의 한계로 2×~8× 텍스트·대각선이 번진다.)* ② HLSL `cas_strength`는 `0.0`일 뿐 아니라 `ps_main` 본문에서 **전혀 읽히지 않는다**(그리고 AMD `FsrRcasCon(0)`은 최대 선명도여서 이름과 의미도 반대). GLSL은 해당 uniform조차 없다. | 2×~8× 확대 시 1px 한글/영문 획이 굵고 뿌연 회색 띠로 번지며 엣지/대비 복원이 전무함. |
| **`Q-7`** | Windows `Alt+2` 언패키지 폴백·강제 폴백·Optimus (`wgc_magnifier.rs:246-251, 374, 503-509, 1019-1039, 1147, 1186`, `magnifier.rs:860-888`) | ① `borderless_allowed()`의 `AppCapability("graphicsCaptureWithoutBorder")`가 NSIS·포터블·`tauri dev` 같은 언패키지 Win32에서 실패해 `should_use_wgc`가 `false`가 되고 구형 흐린 `WC_MAGNIFIER`로 사전 탈락(무음 폴백, 로그 없음). ② `start_frame:1147` 및 `update_frame:1186`이 `follow != FollowMode::Pointer`면 `WgcMagnifier`를 강제 종료하고 `WC_MAGNIFIER`로 전환. ③ `D3D11CreateDevice(None, HARDWARE, ...)`는 대상 `HMONITOR`의 `IDXGIAdapter1`을 고른다는 보장이 없음(Optimus). ④ `wgc_magnifier.rs:508`에서 `SetIsCursorCaptureEnabled(false)` 에러를 `_ =`로 무시함. ⑤ `1024`행에서 waitable 32ms 미신호 `continue` 시 직전 프레임/뷰포트 갱신이 누락될 수 있고 유휴 시 `8ms` 폴링. | Windows 릴리스(NSIS/포터블)와 `Smooth`/`Instant` 사용자가 WGC 고화질 셰이더 혜택을 전혀 못 받고 ~30fps 흐린 `WC_MAGNIFIER`만 사용하게 됨. |

### 2.2 전수 검역 × `codex` 교차 검수 추가 발견 결함 (`P0` 2건 · `P1` 4건)

| 심각도 | ID | 위치 (파일:줄) | 발견된 사실 및 영향 |
|---|---|---|---|
| **P0** | **`P0-MAC-SELF`** | `crates/ink-platform-macos/src/magnifier.rs:547-562` | `shareable_me()`가 `None`을 반환해도 빈 `apps` 배열로 `SCStream`을 시작(`excludes_self: false`)한다. Apple `NSWindowSharingNone`은 SCK 캡처 제외 수단으로 보장되지 않으므로, `original_frame()`만 막아도 라이브 돋보기 자체가 **자기 패널을 무한 재포획**할 수 있다. |
| **P0** | **`P0-SCALED-HIDPI`** | `crates/ink-platform-macos/src/magnifier.rs:136`, `crates/ink-app/src/draw.rs:770, 1020` | `Placed` 동치 조건에서 `work` 영역만 제외해도 Scaled HiDPI(예: 캡처 `5120×2880`, 물리 패널 `3840×2160`) 문제가 남는다. 플랫폼 `original_frame()`, 서비스 `reuse` 검사, `begin_draw_export` 모두 `frame.w/h == monitor.bounds.w/h` 일치를 강제해 **서로 다른 캡처·출력 크기를 쓰면 재사용·내보내기가 깨지거나 좌표가 어긋난다.** |
| **P1** | **`P1-MOSAIC-EXPORT`** | `packages/ink-ui/src/lib/screens/DrawOverlay.svelte:355`, `canvasRender.js:327-345, 529` | `exportImage()`가 `renderDocument(ctx, doc, { image: bgImage })` 호출 시 **`createCanvas`를 넘기지 않아** `drawMosaic`의 `if (o.image && o.createCanvas)`가 항상 거짓이 되며 모자이크가 `#8A8F98` 회색 단색 칸으로 출력된다. *(현행 `inkEngine.js:2077` `d-mosaic` 키는 예약 no-op이지만, 모자이크 도구가 활성화되거나 복원 문서에 모자이크 항목이 있을 때 즉시 재현됨.)* |
| **P1** | **`P1-EYEDROPPER-SYNC`** | `packages/ink-ui/src/lib/components/DrawCanvas.svelte:217-244, 299, 452-480` | `refreshEyedropperCapability()`가 배경·뷰가 바뀔 때마다(팬/줌 포함) `1×1` `drawImage + getImageData`를 동기 실행해 불필요한 GPU readback을 유발하며, 2D 폴백 스포이트는 스칼라 `dpr` `round(x*dpr)`을 사용한다. |
| **P1** | **`P1-DECODE-FAIL`** | `packages/ink-ui/src/lib/models/drawUi.js:491-512` | 이미지 디코드 실패(`bgFailed = true`) 시 `isDrawCanvasReady()`는 `true`로 오버레이를 노출하지만 `shouldEmitDrawFirstPaint()`는 `hasImage === false`로 `false`를 반환해 `drawReady`가 영구 미발송된다. 여기에 400ms 강제 `hide_paused()`를 얹으면 바탕에 자리표시자만 남는다. |
| **P1** | **`P1-BGRA-PIPE`** | `crates/ink-platform-macos/src/capture.rs:147`, `pixels.rs:61-93`, `wgc_magnifier.rs:503-595` | ① macOS `opaque_bgra()`는 `bgra_like`면 Display P3 프로파일을 sRGB로 변환하지 않고 그대로 복사한다(`SCStreamConfiguration`이 `kCGColorSpaceSRGB`로 설정된 경우는 sRGB 보장). ② Windows WGC 풀/캐시/스테이징/스왑체인은 `BGRA8` 고정이어서 HDR 출력에 그대로 쓰면 하이라이트 클리핑이 발생한다. |

---

## 3. 외부 사례 · 기술 조사 종합

1. **WebKit `GraphicsLayerCA` CSS `transform: scale()` 열화 (WebKit Bugzilla `#27684`, `#131873`)**:
   - `<img>`에 큰 CSS `scale()`/`matrix()`를 적용하면 WebKit이 타일 메모리 보호를 위해 `contentsScale`을 클램핑하고 저해상도 캐시 텍스처를 바이리니어로 확대한다.
   - **적용**: CSS transform으로 비트맵을 키우지 않고, 뷰포트 물리 크기 WebGL2 캔버스의 프래그먼트 셰이더에서 원본 텍스처를 직접 샘플링한다.
2. **데스크톱 UI·텍스트 업스케일링 (`Blinue/Magpie`, `GPUOpen-Effects/FidelityFX-FSR`, `mpv`)**:
   - 텍스트·UI에서 Catmull-Rom/Lanczos는 음의 로브 링잉과 2×~8× 번짐을 유발하고, RGB 샤프닝(표준 CAS)은 Windows ClearType / macOS 서브픽셀 안티에일리어싱에 무지개 색번짐을 만든다.
   - **적용**: 1차 기본안으로 **1× 비트-정확 패스스루 + 1패스 Sharp-Bilinear(4-tap 양수 가중치, 링잉 0, 추가 색차 0)** + **축별 면적 다운스케일**을 고정하고, `Blinue/Magpie`·`FSR 1.0`의 **1패스 EASU & 2패스 EASU → Luma-Only RCAS**는 정량 화질·성능 시험으로 비교·승격한다.
3. **macOS ScreenCaptureKit + `IOSurface` + `CAMetalLayer` + `CADisplayLink` (`screencapturekit-rs`, Apple Docs)**:
   - `CVMetalTextureCacheCreateTextureFromImage`로 `CVPixelBuffer(IOSurface)`를 `MTLTexture`에 제로카피 매핑하되, GPU 명령이 완료될 때까지 `CVMetalTexture`와 원본 `CVPixelBuffer`를 `addCompletedHandler`로 강하게 보유한다.
   - macOS 14+ `NSScreen.displayLink(target:selector:)`(`CADisplayLink`)로 디스플레이 수직 동기에 맞춰 120Hz/144Hz 패닝을 구동하며, `SCStreamConfiguration.scalesToFit`은 디스플레이 필터가 아닌 창 캡처 전용이므로 제외한다.
4. **Windows 언패키지 캡처 (`Microsoft Docs`, `OBS`, `Blinue/Magpie`)**:
   - `graphicsCaptureWithoutBorder` (`IsBorderRequired = false`)는 MSIX 패키지 ID + `RequestAccessAsync(Borderless)` 동의가 공식 계약이며, 언패키지 Win32에서는 거부될 수 있다.
   - **DXGI Desktop Duplication (`IDXGIOutputDuplication`)**은 언패키지 `.exe`에서도 **노란 테두리 없이** 네이티브 GPU 텍스처를 제공하고 Win10 2004+/Win11에서 `WDA_EXCLUDEFROMCAPTURE`를 지원한다. 단, Optimus 어댑터 매칭(`IDXGIAdapter1` + `D3D_DRIVER_TYPE_UNKNOWN`), `DuplicateOutput1` HDR 포맷 협상·색공간 검증, `LastPresentTime`/`ACCESS_LOST`/출력 회전을 반드시 명시 처리해야 한다.

---

## 4. 아키텍처 대안 비교 및 최종 의사결정

### 4.1 공통 GPU 업스케일링 셰이더

| 후보 | 장점 | 단점 및 리스크 | 판정 |
|---|---|---|---|
| **Sharp-Bilinear (1패스) + 축별 면적 다운스케일 + 1× 패스스루** *(1차 기본안 `v2-core`)* | • 양수 4-tap 가중치만 사용해 **링잉 0 · 오버슈트 0 · 추가 색차 0**<br>• 1px 한글·영문 획·격자 경계 폭을 출력 기준 1px로 날카롭게 유지<br>• 중간 RT 불필요 → Intel UHD 4K@60 / Apple M 4K@120 여유 충족<br>• GLSL ES 3.00 / HLSL SM5 / MSL 3.x 완벽 동일 구현 가능 | • 6×~8× 고배율에서 원 픽셀의 사각형/계단 형상이 드러남 | **1차 기본안 채택** |
| **1패스 EASU (방향성 Lanczos-2) / 2패스 EASU → Luma-Only RCAS** *(비교 트랙 `v2-exp`)* | • 대각선·곡선 경계의 계단 완화에 유리<br>• Luma-Only RCAS로 ClearType 색차 증가 없이 대비 복원 | • AMD 원본 EASU도 4-corner min/max 클램프 사용 → 얇은 받침·마침표 보존 미보장<br>• 2nd pass는 확대 결과 이웃을 읽어야 해 4K RGBA8 중간 RT 대역폭 **66.36 MB/frame**(60Hz 3.98 GB/s, 120Hz 7.96 GB/s) 추가<br>• WebGL2 `textureGather` 미보장 | **실험·비교 트랙** (실기·합성 시험 승리 시 승격) |
| **EWA Lanczos2 / Mitchell / 현행 Catmull-Rom** | • 회전·비등방 축소에 강점(EWA) 또는 부드러운 윤곽(Mitchell) | • 축 정렬 확대에서 과도한 12~16+ tap 샘플 비용, 음의 로브 링잉 또는 얇은 획 대비 저하 | 미채택 (비교 기준으로만 활용) |

### 4.2 macOS `Alt+1` 배경 전송·렌더 경로

| 후보 | 1차 채택 여부 | 핵심 근거 및 조건 |
|---|---|---|
| **WebGL2 통합 + 기존 24비트 BMP (`freeze::draw_bmp`, 24.88 MB) 1회 업로드** | **1차 채택** | CSS `matrix()` 우회 제거 + `Access-Control-Allow-Origin: *` 이미 확보. `<img>.decode()` → `texImage2D` 8구간 실측 선행. |
| **WebGL2 + `?raw=bgra` (33.18 MB) 직접 바이너리 업로드** | **2차 승격 경로** | 1차 실측이 `M4 p95 > 150 ms` 또는 `M-ZD-ENTER p50 > 45 / p95 > 80 ms` 초과 시 전환. `width/height/stride/format=bgra8/origin=top-left/colorspace=srgb/session` 명시 및 스포이트·내보내기 공용 원본 일치 필수. |

### 4.3 macOS `Alt+2` 네이티브 렌더러

| 후보 | 판정 | 핵심 근거 |
|---|---|---|
| **`NSPanel` + `CAMetalLayer` 직접 호스팅 + `CVMetalTextureCache` + `CADisplayLink`** | **채택** | 기존 `NSPanel` 레벨(`overlay_level - 1`), `ALL_SPACES`, 클릭 통과, 커서 층을 그대로 유지하면서 GPU 제로카피·커스텀 MSL 셰이더·디스플레이 주사율 동기화·`R-ZOOM-DRAW` Pause/Resume 통합 가능. (`objc2-metal` + `objc2-quartz-core` `CAMetalLayer` 최소 feature 사용.) |
| `MTKView` 래핑 | 조건부 대안 | 자체 draw 루프가 기존 `ZoomHud` 틱 및 동결 제어와 충돌 소지. `CAMetalLayer` 직접 호스팅이 제어 정밀도 우위. |
| 현행 베어 `CALayer` (`setContentsScale`만 보완) | **최종 안전 폴백** | Metal 초기화 실패 시에만 사용. |

### 4.4 Windows `Alt+2` 캡처 백엔드 계층

| 순위 | 조건 | 백엔드 | 핵심 동작 |
|---|---|---|---|
| **직행** | `zoom.shareCompat == true` | **`WinMagnifier`** (`WC_MAGNIFIER`) | `MagSetWindowFilterList` 기반 화면공유 제외 호환 유지. |
| **1순위** | `!shareCompat && IsSupported() && borderless_allowed()` | **`WgcMagnifier`** (D3D11 + Shader v2) | 공식 borderless 권한 환경에서 노란 테두리 없는 WGC + HDR/커서 검사 포함. |
| **2순위** | `!shareCompat && !borderless_allowed()` (언패키지 NSIS/포터블/`dev`) + 적격 출력 | **`DxgiMagnifier`** (`IDXGIOutputDuplication` + `WDA_EXCLUDEFROMCAPTURE` + D3D11 + Shader v2) | **노란 테두리 없이** 언패키지 환경에서 고화질 60~144Hz GPU 셰이더 구현. (적격 조건: 대상 `HMONITOR` 어댑터 일치, 자기 창 제외·무커서 원본 또는 커서 합성 규칙 만족, 검증된 SDR/HDR 색변환.) |
| **3순위** | WGC·DXGI 모두 불가/실패 또는 원격 데스크톱/비적격 드라이버 | **`WinMagnifier`** | 안전 폴백. 백엔드 선택·폴백 사유·OS 빌드·어댑터·HDR 여부를 반드시 `log::info!` 기록. |

---

## 5. 공통 GPU 업스케일링 수학 규격 v2 (GLSL · HLSL · MSL SSOT)

세 GPU 백엔드(WebGL2 GLSL ES 3.00 · D3D11 HLSL SM5 · Metal MSL)는 아래 **단일 수학 규격**을 따른다.

### 5.1 좌표 변환 및 픽셀 중심 규약
- 출력 버퍼 크기: $(W_{out}, H_{out})$, 입력 텍스처 크기: $(W_{tex}, H_{tex})$, 유효 콘텐츠 사각형 내 좌상단 기준 출력 픽셀 인덱스 $j_x \in [0, W_{out}-1],\; j_y \in [0, H_{out}-1]$.
- *(GLSL 주의)* WebGL2 `gl_FragCoord`는 좌하단 원점이므로 $j_y = \text{out\_size}.y - \text{gl\_FragCoord}.y$ (정수 픽셀 인덱스 $\lfloor j_y \rfloor$)로 뒤집어 세 API가 동일한 좌상단 원점을 갖는다.
- 축별 원본 원점 $o = (o_x, o_y)$ (물리 텍셀 단위), 출력 1픽셀당 원본 텍셀 step $d = (d_x, d_y)$:
  - **라이브 확대 (`Alt+2`)**: `ox_oy = (vp.ox, vp.oy)` (유효 텍스처 스케일 반영), $d_x = \frac{W_{tex}}{W_{out} \cdot s},\; d_y = \frac{H_{tex}}{H_{out} \cdot s}$.
  - **판서 (`Alt+1`)**: $\text{scale}_x = W_{tex} / W_{doc},\; \text{scale}_y = H_{tex} / H_{doc}$, $o_x = (-tx / s) \cdot \text{scale}_x$, $d_x = \text{scale}_x / (\text{dpr}_x \cdot s)$ (y축 동일).
  - 정변환 `to_draw_transform(v, ms)` $\implies o_x = (-tx / s) \cdot (W_{tex}/W_{doc}) = ox$, $d_x = \frac{1}{s}$로 `Alt+1`과 `Alt+2`가 서브픽셀까지 일치한다.
- 연속 원본 텍셀 중심 좌표 (반픽셀 오프셋 정렬):
  $$t_a = o_a + (j_a + 0.5) \cdot d_a - 0.5 \qquad (a \in \{x, y\})$$

### 5.2 `1×` 무손실 패스스루 판정 (실제 픽셀 격자 검증)
기존의 느슨한 `tx ≈ 0` 가정 대신, **축별 실제 픽셀 정렬을 양 끝 인덱스에서 검증**한다:
- 각 축 $a \in \{x, y\}$에 대해 가장 가까운 정수 오프셋 $k_a = \text{round}(o_a)$를 구한다.
- 양 끝 출력 인덱스 $j \in \{0, N_a - 1\}$에서 실제 오차를 검사한다:
  $$\max_{j \in \{0, N_a - 1\}} \bigl| (o_a - k_a) + (j + 0.5)(d_a - 1.0) \bigr| \le \varepsilon_{px} \quad (\text{권고 } \varepsilon_{px} = 10^{-3})$$
- **전체 모니터 `1×` 복사**: $k_x = k_y = 0$, $W_{tex} == W_{out}$, $H_{tex} == H_{out}$ AND 위 부등식 통과 시에만 `passthrough = true` → **`load(j_x + k_x, j_y + k_y)`** 직접 반환(필터 연산 0, 원색 그대로).
- 의도한 정수 크롭 시에도 유효 범위 내 `load(j + k)`만 허용하며, `3840 → 3839`처럼 1px 크기 불일치가 있으면 위 부등식이 자동 탈락(우측 오차 `0.99987 px`)해 강제 `1×` 스냅으로 우측이 잘리지 않는다.

### 5.3 확대 축 (`d_a < 1.0`): 1패스 Sharp-Bilinear (`v2-core`)
각 축 $a \in \{x, y\}$가 독립적으로 $d_a < 1.0$일 때:
$$i_a = \lfloor t_a \rfloor, \quad f_a = t_a - i_a \in [0, 1)$$
$$u_a = \text{clamp}\!\left(\frac{f_a - 0.5}{d_a} + 0.5,\; 0.0,\; 1.0\right)$$
4개 최근접 텍셀 $(i_x, i_y),\; (i_x+1, i_y),\; (i_x, i_y+1),\; (i_x+1, i_y+1)$을 유효 콘텐츠 사각형 `[0, tex_size - 1]`로 클램핑하여 읽은 뒤 이중 선형 혼합한다:
$$C_{out} = \text{mix}\bigl(\text{mix}(C_{00}, C_{10}, u_x),\; \text{mix}(C_{01}, C_{11}, u_x),\; u_y\bigr)$$
- $d_a \to 1$일 때 $u_a \to f_a$로 일반 바이리니어에 부드럽게 연속 수렴하고, $d_a \le 0.5$($\ge 2\times$)부터는 픽셀 중심 부근은 평탄한 원색을, 픽셀 경계 $1$ 출력픽셀 폭만 선형 전환해 1px 획의 위치·색·내부 대비를 100% 보존한다.

### 5.4 축소 축 (`d_a > 1.0`, Scaled HiDPI 등): 축별 면적(Box/Area) 필터
한 축만 $d_a > 1.0$이어도 그 축에만 독립 적용(다른 축은 Sharp-Bilinear 또는 1×):
- 출력 픽셀 $j_a$가 덮는 원본 텍셀 구간 $[a, b] = [o_a + j_a \cdot d_a,\; o_a + (j_a + 1) \cdot d_a]$.
- 교차하는 원본 정수 텍셀 $i \in [\lfloor a \rfloor, \lceil b \rceil - 1]$마다 겹침 길이 $w_i = \min(b, i+1) - \max(a, i)$를 구해 정규화 가중평균한다.
- **감마 전이 구간 연속화**: SDR 확대·필터링은 3개 GPU 모두 **sRGB 코드값**을 공통 도메인으로 두고 출력 프로파일 변환을 최종 1회만 둔다. 축소 시 $d_a \approx 1.0$을 넘나들 때 밝기가 튀지 않도록 좁은 전이 구간($d \in [1.0, 1.25]$)에서 sRGB 코드값 평균과 선형광 평균($\text{sRGB}^{-1} \to \sum w_i C_{lin} \to \text{sRGB}$)을 연속 혼합한다. (Sigmoid는 기본 규격에서 제외.)

### 5.5 비교·승격 트랙 (`v2-exp`): EASU + Luma-Only RCAS
- **기본값**: `cas_strength = 0.0` (`v2-core` 1패스).
- **비교용 Luma-Only 샤프닝 규격** (2nd pass로 확대 결과의 이웃 참조):
  1. Rec.709 휘도 추출: $Y' = 0.2126 R' + 0.7152 G' + 0.0722 B'$
  2. 배율 연동 강도: $g(s) = 0.20 \cdot \text{smoothstep}(1.0, 2.0, s)$
  3. 색차 불변 델타 클램프:
     $$\delta = \text{clamp}\!\bigl(g(s)\cdot(Y'_{sharp} - Y'),\; -\min(R',G',B'),\; 1.0 - \max(R',G',B')\bigr)$$
     $$C_{out} = C_{in} + \delta \cdot (1, 1, 1)$$
  - 위 수식은 양자화 전 $(R-G, G-B)$ 색차를 **0 증가**시키므로 ClearType 텍스트에 새로운 색 프린지를 만들지 않는다(단, 원본 캡처에 이미 존재하는 ClearType 서브픽셀 색 테두리는 보존된다).

### 5.6 공통 Uniform / Constant Buffer 레이아웃 (48 바이트 정렬)

| 필드 | 타입 | 설명 |
|---|---|---|
| `origin` | `vec2` / `float2` | 원본 좌상단 연속 원점 $(o_x, o_y)$ (텍셀 단위) |
| `step` | `vec2` / `float2` | 출력 1px당 원본 텍셀 증분 $(d_x, d_y)$ (축별 지원!) |
| `tex_size` | `vec2` / `float2` | 원본 텍스처 크기 $(W_{tex}, H_{tex})$ |
| `out_size` | `vec2` / `float2` | 유효 출력 버퍼 크기 $(W_{out}, H_{out})$ |
| `valid_max` | `vec2` / `float2` | 유효 콘텐츠 우하단 클램프 경계 $(W_{valid}-1, H_{valid}-1)$ |
| `passthrough_k` | `ivec2` / `int2` | 1× 패스스루 정수 오프셋 $(k_x, k_y)$ |
| `flags` | `uint` | 비트 `0`: passthrough 활성 · 비트 `1`: BGRA→RGBA swizzle(`raw=bgra` 전용) · 비트 `2..3`: 필터 모드 (`0=SharpBilinear`, `1=EASU_EXP`) |
| `cas_strength` | `float` | Luma-Only RCAS 강도 (기본 `0.0`) |
| `placeholder_rgb` | `vec3` / `float3` | 경계 밖 배경색 (`#2A2B2E`) |

---

## 6. OS·경로별 저수준 파이프라인 및 시퀀스 설계

### 6.1 전체 파이프라인 통합 아키텍처

```mermaid
flowchart TD
    subgraph ALT1["Alt+1 / ZoomDraw (공통 WebGL2 파이프라인)"]
        IMG["원본 Frame: BMP24(1차) 또는 raw=bgra(2차 승격)"]
        GL["webglBg.js v2 (GLSL ES 3.00): 1x / Sharp-Bilinear / Area"]
        INK["bakedEl + activeEl (dprX, dprY 양축 일치)"]
        IMG --> GL
        GL --> COMP1["WebView 컴포지터 합성"]
        INK --> COMP1
    end

    subgraph MAC2["macOS Alt+2 (Metal 제로카피)"]
        SCK["SCStream (excludes_self 필수 검증, sRGB BGRA8)"]
        CVTC["CVMetalTextureCache + addCompletedHandler 수명 고정"]
        MTL["NSPanel + CAMetalLayer (contentsScale=backing, CADisplayLink)"]
        MSL["Metal MSL 셰이더 v2 (1x / Sharp-Bilinear / Area)"]
        SCK --> CVTC --> MSL --> MTL
    end

    subgraph WIN2["Windows Alt+2 (3단 캡처 계층)"]
        ROUTE{"shareCompat / borderless?"}
        WGC["1순위: WGC Borderless"]
        DXGI["2순위: DXGI OutputDuplication (Optimus 어댑터 매칭 · WDA · HDR)"]
        WINMAG["3순위: WinMagnifier 폴백"]
        D3D["D3D11 Flip SwapChain + HLSL 셰이더 v2 (1x / Sharp-Bilinear / Area)"]
        ROUTE -->|"borderless 허용"| WGC --> D3D
        ROUTE -->|"언패키지 Win32"| DXGI --> D3D
        ROUTE -->|"shareCompat / 비적격"| WINMAG
    end
```

### 6.2 `Alt+1` WebGL2 통합 (`DrawCanvas.svelte` · `webglBg.js` · `canvasRender.js` · `DrawOverlay.svelte`)
1. **macOS `<img>` CSS `matrix()` 우회 제거**: `DrawCanvas.svelte:268-276` 분기를 삭제해 macOS와 Windows가 동일하게 `glBg.render()`를 타도록 통합한다.
2. **2D 배경 `bgEl` 지연(Lazy) 할당**:
   - `paint()` 초반의 `!bgCtx` 조기 반환을 제거한다.
   - `glBg`가 정상 활성(`bg === 'frame' && !glLost`)이면 2D `bgEl` 컨텍스트 생성·리사이즈·전체 `clearRect`를 **건너뛰어 4K CPU 백버퍼 33.18 MB 상시 점유를 없앤다**.
   - 칠판(`white`/`black`) 전환 또는 GL 컨텍스트 실패(`glLost || !glBg`) 시에만 `bgEl` 크기 동기화 및 `getContext('2d', ...)`를 지연 생성한다.
3. **`hidden` 레이스 및 버퍼 수명 순서 고정**:
   - `preserveDrawingBuffer: false`를 유지한다.
   - `<canvas bind:this={bgGlEl}>`는 `hidden={!glActive}`(`display: none`) 대신 레이아웃이 확정된 상태(예: `opacity: 0/1` 또는 컨테이너 준비 후 표시)에서 `glBg.render()`를 먼저 그린 뒤 DOM 반영하고, 그 다음 동결 배경을 숨긴다.
   - `webglBg.js`는 `gl.drawingBufferWidth / gl.drawingBufferHeight`와 `MAX_VIEWPORT_DIMS`를 실제 `viewport`·Y-반전에 사용하고, 동일 `image`에서 업로드가 실패하면 해당 이미지를 실패 캐시에 기록해 팬/줌마다 재시도하지 않는다.
   - 언마운트 순서를 **`cancelAnimationFrame` → 리스너 제거 → GL 자원(`tex`/`vao`/`prog`) 삭제 → `WEBGL_lose_context?.loseContext()` → 마지막에 `canvas.width = canvas.height = 0`**로 고정한다(`createWebglBg` 중간 실패 `null` 반환 경로도 동일 정리).
4. **양축 `(dprX, dprY)` 전 계층 통일 + 스포이트·모자이크·디코드 실패 수정**:
   - `DrawCanvas.svelte:255-264`의 `base`와 `canvasRender.js`(`setViewTransform`, `drawSelection`, `drawMarquee`, `toCanvasRect`, `renderItems`, `bakeItem`, `renderActive`)가 모두 `(dprX, dprY)`를 받아 125%/150%/175%에서 배경↔잉크↔dirty rect 불일치를 제거한다.
   - `refreshEyedropperCapability()`는 매 `paint()` 팬/줌 호출을 빼고 `backgroundImage`·GL 상태 변경 시 1회만 확인하며, 2D 폴백 스포이트도 `dprX`/`dprY`를 쓴다.
   - `DrawOverlay.svelte:355`의 `renderDocument(ctx, doc, { image: bgImage, createCanvas })`에 `createCanvas`를 전달하고, 두 축 비율 불일치에도 `imageScaleX`/`imageScaleY`를 지원한다.
   - `drawUi.js` + `DrawOverlay.svelte`: 이미지 디코드 실패(`bgFailed`) 시 캔버스 노출만으로 끝나지 않게 `drawFrameFailed`를 Rust에 통지해 동결 배경 정리·복구로 연결한다.

### 6.3 macOS `Alt+2` Metal 제로카피 파이프라인 (`magnifier.rs` · `metal_magnifier.rs` · `freeze.rs` · `zoom_hud.rs`)
1. **`CAMetalLayer` + `CVMetalTextureCache` 수명 관리**:
   - `make_panel()`의 `image` 층을 `CAMetalLayer`로 교체(또는 `image` 위에 배치)하고 `root`·`metal_layer`·`cursor` 모두 **`setContentsScale(placed.scale)`**을 창 이동·모니터 전환 시마다 설정한다(`freeze.rs` `Layers`도 동일).
   - `drawableSize`는 `CGSize(monitor.w, monitor.h)`(뷰 backing px)로 맞추고 `presentsWithTransaction = false`를 기본으로 사용한다.
   - 프레임 도착 시 `CVMetalTextureCacheCreateTextureFromImage`로 `BGRA8Unorm` `MTLTexture`를 생성하고, **`CVMetalTexture` 래퍼와 원본 `CVPixelBuffer`를 command buffer의 `addCompletedHandler`에서 해제**한다(GPU 진행 중 덮어쓰기/조기 해제 방지, 인플라이트 수·최신 슬롯 상한 1~2개 제한).
   - **Scaled HiDPI 이중 축소 방지**: `SCStream` 프레임 `CVPixelBuffer` 크기, `contentRect`, `CAMetalLayer.drawableSize` 3자를 대조해 동일하면 `d = 1.0`, 캡처가 더 크면(예: `5120×2880` → `3840×2160`) 셰이더의 축별 면적 다운스케일이 1회만 실행되도록 계측·보정한다.
   - **sRGB 색공간 일관성**: `SCStreamConfiguration` `kCGColorSpaceSRGB` + `MTLPixelFormatBGRA8Unorm`(비-`_sRGB`) + `CAMetalLayer.colorspace = sRGB` + `NSWindow.colorSpace = sRGB`로 이중 감마 인코딩을 차단한다.
2. **자기 앱 제외 필수화 (`P0-MAC-SELF`)**:
   - `open_stream()`에서 `shareable_me()`가 `None`이면 **빈 필터로 스트림을 시작하지 않는다**. 캐시 강제 갱신 1회 재시도 후에도 자기 앱/패널을 제외할 수 없으면(또는 대상 창 제외를 확정할 수 없으면) 라이브 스트림을 열지 않고 명시 오류/안전 폴백한다.
3. **고주사율 동기화 (`CADisplayLink`)**:
   - macOS 14+ `NSScreen.displayLink(target:selector:)`(`CADisplayLink`)를 주 시계로 사용해 60/120/144Hz 디스플레이 VSync에 맞춰 틱·커서·Metal 드로우를 구동한다(SCK `minimumFrameInterval`도 대상 디스플레이 주사율에 맞춤, 상한 120Hz; 미지원 시 실제 `dt` 타이머 폴백). **정적 화면(새 SCK 프레임 없음)에서도** 표시 틱마다 최신 커서·뷰로 마지막 `MTLTexture`를 다시 그린다.

### 6.4 Windows `Alt+2` DXGI Desktop Duplication · WGC · Zero-Ghost-Ink 타임스탬프
1. **Optimus/회전·HDR 대응**:
   - 대상 `HMONITOR`를 가진 `IDXGIOutput`과 부모 `IDXGIAdapter1`을 열거해 `D3D11CreateDevice(Some(&adapter), D3D_DRIVER_TYPE_UNKNOWN, ...)`로 어댑터를 정확히 일치시킨다(WGC·DXGI 공용).
   - `DXGI_OUTPUT_DESC::Rotation`을 셰이더 좌표·포인터·`original_frame()`에 일관 반영한다.
   - `DuplicateOutput1` 호출 시 `BGRA8` 외 HDR 후보 포맷을 협상하되, 실제 리소스 포맷과 출력 색공간(`DXGI_OUTPUT_DESC1::ColorSpace`)을 확인해 알려진 HDR(scRGB/PQ)에서는 **단일 톤매핑 + SDR white 스케일**을 적용해 `original_frame()` 인계 시에도 클리핑 없는 일관된 SDR을 전달한다(미확정 색공간 조합은 안전 폴백).
2. **`WDA_EXCLUDEFROMCAPTURE` · MPO/DirectFlip · 커서 정책**:
   - 호스트 창·HUD 창 제외와 `ink-overlay`의 F3 녹화 포함(`R-REC-2`)을 동시 만족해야 하며, `ProtectedContentMaskedOut`는 정상 동작으로 처리한다.
   - DXGI 드라이버에 따라 커서가 원본 프레임에 합성되어 나오거나 WGC `SetIsCursorCaptureEnabled(false)`가 실패하는 경우, 이를 **무결점 `ZoomDraw` 원본 인계 대상에서 제외**하고 `original_frame()`은 숨김 후 깨끗한 재캡처로 폴백한다.
   - `Smooth`/`Instant` 추적 시 `WinZoomMagnifier`가 `follow != Pointer`라는 이유만으로 `WinMagnifier`로 강제 전환하지 않고, OS 커서 숨김 주체 단일화 + 배경과 같은 `viewport_id`의 HUD 1× 포인터를 그려 GPU 백엔드를 유지한다(모니터 이탈·Pointer/Locked 전환·pause·장치 손실 시 즉시 OS 커서 복구).
3. **`R-ZOOM-DRAW` 통합 — 원자 스냅샷 & 타임스탬프 기반 Zero-Ghost-Ink**:

```mermaid
sequenceDiagram
    participant Ov as "ink-overlay"
    participant Svc as "InkService"
    participant Mag as "Win/Mac Magnifier (Render Thread)"

    Note over Ov,Mag: "[1] 좌클릭 진입: 동일 표시 시점 스냅샷 고정"
    Svc->>Mag: "pause_snapshot() -> (frame_id, viewport, Frame, scale)"
    Mag-->>Svc: "원본 Frame + 동결된 표시 시점 반환 (동일 frame_id)"
    Svc->>Ov: "show_draw(ds, Frame, to_draw_transform)"
    Ov->>Ov: "GL 캔버스 레이아웃 확정 -> glBg.render() -> draw_ready(session, epoch)"
    Svc->>Mag: "hide_paused() (배경 동결창 숨김; bgFailed 시 복구 분기)"

    Note over Ov,Mag: "[2] 우클릭 복귀: 지연 프레임 타임스탬프 차단"
    Ov->>Svc: "draw_finish(ReturnToZoom, keep=false, view)"
    Svc->>Mag: "resume_frame(updated_vp): 동결 clean src_tex 선렌더 -> 최상위 오버레이 아래 표시"
    Svc->>Ov: "overlay.hide(session) (Mac: reset_cursor() -> orderOut)"
    Svc->>Mag: "finish_resume(hide_ts): DwmFlush 후 hide_ts 이전 프레임 전량 폐기"
    Mag->>Mag: "WGC SystemRelativeTime / DXGI LastPresentTime(>0) <= hide_ts 폐기 -> 새 프레임만 수락"
```

---

## 7. `R-ZOOM-DRAW` (`PRD-실시간확대-원클릭-판서-고도화.md`) 통합 계약 및 소유권

두 PRD는 같은 파일(`DrawCanvas.svelte`, `webglBg.js`, `magnifier.rs`, `wgc_magnifier.rs`, `overlay.rs`, `draw.rs`, `live_zoom.rs`, `zoom_hud.rs`)을 공유하므로 충돌·이중 작업을 막기 위해 아래 계약을 고정한다.

1. **선행 계약 고정 (`R-ZOOM-DRAW` 우선 구간)**:
   - `crates/ink-app/src/{ports,live_zoom,draw,state}.rs` 및 `crates/tauri-plugin-screen-ink/src/zoom_hud.rs`의 상태기계·`Magnifier` trait 서명은 `R-ZOOM-DRAW`가 먼저 고정한다.
   - 단, `Magnifier`의 `pause`/`original_frame` 구현은 **동일 표시 시점 스냅샷 `(session, monitor, frame_id, viewport, 색변환, 필터 버전)`**을 반환·보존하도록 설계하고, `400ms` 만료 시 무조건 `hide_paused()` 하지 않고 `bgFailed`/미수신 시 대체 배경 또는 `LiveZoom` 안전 복구로 분기한다.
2. **Scaled HiDPI 크기 계약 통일 (`P0-SCALED-HIDPI`)**:
   - `Frame` 또는 `OverlaySession`/`DrawStart`에 `valid_w/h` 또는 정규화 규칙을 두어, 캡처 프레임 크기가 논리/물리 모니터 크기와 달라도 `reuse`(`draw.rs:770`), `begin_draw_export`(`draw.rs:1020`), `webglBg`가 축별 변환을 일치시켜 깨지지 않게 한다.
3. **단일 파일 단일 담당 원칙**:
   - `DrawCanvas.svelte` + `webglBg.js` + `canvasRender.js` (GL 수명 · `bgEl` lazy · `dprX/dprY` · `createCanvas` 모자이크 · 첫 페인트)는 프론트엔드 1담당자가 두 PRD 요구를 1회 패치로 통합 구현한다.
   - `crates/ink-platform-macos/src/magnifier.rs` (`+ metal_magnifier.rs`)와 `crates/ink-platform-windows/src/wgc_magnifier.rs` (`+ dxgi_duplication.rs`)는 각각 OS 담당자가 `Warm Pause/Resume` + `신규 GPU 파이프라인`을 함께 통합한다.

---

## 8. 심각도별 버그 예방·디버깅 카탈로그 (`P0` ~ `P3`)

### 8.1 `P0` ~ `P3` 전수 목록

| 등급 | ID | 증상 / 위험 | 근본 원인 | 예방 · 복구 설계 |
|---|---|---|---|---|
| **P0** | **`P0-Q1`** | macOS `Alt+1` 줌인·아웃 시 글자 심하게 깨짐 | `DrawCanvas.svelte:268` CSS `matrix()` 우회 + WebKit 래스터 클램프 | CSS `matrix()` 분기 제거 → WebGL2 셰이더 v2 전 플랫폼 통일 |
| **P0** | **`P0-Q2`** | macOS `Alt+2` 자기 패널 무한 재포획 | `shareable_me() == None`일 때 빈 필터로 `SCStream` 시작 (`magnifier.rs:547`) | 자기 앱/제외 창 확인 없이 스트림 개시 금지 (`warm` 강제 재시도 → 실패 시 에러) |
| **P0** | **`P0-Q3`** | macOS Scaled HiDPI 인계·내보내기 거부 | `original_frame`/`reuse`/`begin_draw_export`의 `bounds.w/h` 강제 일치 | 유효 사각형·축별 스케일 계약 도입 또는 인계 시 1회 정규화 |
| **P0** | **`P0-Q4`** | Metal/DXGI 백엔드 초기화·`ACCESS_LOST` 시 먹통/무한 거울 | GPU 제출 중 `CVPixelBuffer` 해제, `ReleaseFrame` 누락, `WDA` 미검증 노출 | `addCompletedHandler` retain/release, RAII `FrameGuard`, 노출 전 `WDA` 검증 + `ACCESS_LOST` 재초기화 |
| **P0** | **`P0-Q5`** | WebGL2 컨텍스트 고갈 검은 화면 (`B-2`) | `destroy()` 내 `WEBGL_lose_context` 누락 + `layer.width=0` 선실행 | 언마운트 순서 고정(콜백→리스너→GL삭제→`loseContext`→`width/height=0`) |
| **P1** | **`P1-Q1`** | Windows 언패키지·`Smooth`/`Instant`에서 흐린 30fps `WC_MAGNIFIER` 폴백 | `AppCapability` 사전 탈락 + `follow != Pointer` 강제 폴백 | `WGC → DXGI Duplication → WinMagnifier` 3단 계층 + `needs_hud_pointer` 연동 |
| **P1** | **`P1-Q2`** | 우클릭 복귀 직후 지연 도착 프레임으로 1프레임 잉크 잔상 | `drain` 이후 늦게 온 `overlay.hide` 이전 프레임 렌더링 | `SystemRelativeTime` / `LastPresentTime(>0)` 경계 타임스탬프 이전 프레임 폐기 |
| **P1** | **`P1-Q3`** | Windows 비정수 DPI(125/150/175%) 잉크↔배경↔dirty rect 어긋남 | `bakedEl`/`activeEl`/`canvasRender.js` 스칼라 `dpr` 사용 | 전 계층 `(dprX, dprY)` 분리 전달 + `toCanvasRect` 축별 보정 |
| **P1** | **`P1-Q4`** | GL `hidden` 경합·`bgFailed` 영구 고착·모자이크 회색 내보내기 | `hidden={!glActive}` 레이스, `shouldEmitDrawFirstPaint` 미발송, `createCanvas` 미전달 | 가시 레이아웃 선렌더, 디코드 실패 명시 복구, `renderDocument(..., { createCanvas })` 전달 |
| **P1** | **`P1-Q5`** | macOS `Alt+2` 바이리니어 블러 + `contentsScale=1.0` 고착 + 60Hz 캡 | 베어 `CALayer`, `setContentsScale` 누락(`magnifier.rs`/`freeze.rs`), `CMTime(1,60)` | `CAMetalLayer` + 셰이더 v2 + `setContentsScale(placed.scale)` + `CADisplayLink` |
| **P2** | **`P2-Q1`** | `1.0×` 원복 시 미세 오차 또는 1px 크기 차이로 흐려짐/잘림 | 느슨한 passthrough 조건 및 강제 스냅 | 양 끝 픽셀 격자 오차 검증(0 LSB일 때만 1× 패스스루) |
| **P2** | **`P2-Q2`** | waitable 32ms 미신호 시 정적 화면 마지막 팬/줌 갱신 증발 | `wgc_magnifier.rs:1024` `continue`로 새 프레임 소비 후 미렌더 | `pending_frame`/`pending_view`를 `Present` 성공까지 보존 |
| **P2** | **`P2-Q3`** | 매 팬/줌마다 스포이트 capability 동기 GPU readback 스파이크 | `DrawCanvas.svelte:299`에서 뷰 변경마다 `getImageData(1,1)` 호출 | `backgroundImage`·GL 컨텍스트 변경 시 1회만 확인 |
| **P3** | **`P3-Q1`** | GL 정상 경로에서 33 MB 2D `bgEl` 유휴 할당 + 칠판 전환 깜박임 | `onMount` 시 `bgCtx` 즉시 생성 | `bgEl` lazy 생성·리사이즈 생략 + `glLost`/칠판 시에만 활성화 |

### 8.2 진단 계측 로그 규약 (`R-LOG-1` 엄수)
창 제목·사용자 입력 문자열·화면 내용·좌표 이력은 절대 남기지 않고, 성능·백엔드·오차 수치만 단일 줄로 기록한다:
- macOS/Windows `Alt+1` 8구간 계측: `log::info!("draw pipe: mode={} fmt={} total={:.1}ms snap={:.1}ms copy={:.1}ms ipc={:.1}ms dec={:.1}ms upload={:.1}ms paint={:.1}ms gl={}", ...)`
- Windows 백엔드 선택/전환: `log::info!("win zoom backend: selected={} reason={} os_build={} hdr={} adapter={}", ...)`
- macOS Metal / SCK 초기화: `log::info!("mac zoom metal: scale={:.2} cap={}x{} drawable={}x{} hz={} excludes_self={}", ...)`
- 디버그 1× / 셰이더 상태: `log::debug!("zoom shader: path={} filter={} passthrough={} step=({:.4},{:.4})", ...)`

---

## 9. 병렬 실행 가능 Phase 분할 마스터 플랜 (`Phase 0` ~ `Phase 5`)

```mermaid
flowchart LR
    P0["Phase 0: WebGL2 수명 · dprX/Y · 모자이크 · P0 안전가드"]
    P1["Phase 1: 공통 셰이더 v2 수학 SSOT + 합성 화질 검증 하네스"]
    P2["Phase 2: Alt+1 WebGL2 전 플랫폼 통합 + 8구간 실측 (macOS BMP->raw 판정)"]
    P3["Phase 3: macOS Alt+2 Metal 제로카피 + CADisplayLink + freeze 배율"]
    P4["Phase 4: Windows Alt+2 DXGI Duplication + WGC/Smooth/타임스탬프"]
    P5["Phase 5: R-ZOOM-DRAW 통합 · 합성/외부고속촬영/양 OS 실기 관문"]

    P0 --> P1
    P0 --> P2
    P1 --> P2
    P1 --> P3
    P1 --> P4
    P2 --> P5
    P3 --> P5
    P4 --> P5
```

- **기능 플래그 및 롤백 전략**: macOS Metal 렌더러(`zoom.macMetal = true/false` 안전 폴백)와 Windows DXGI Duplication(`zoom.dxgi = true/false` 안전 폴백), 비교용 셰이더 트랙(`v2-exp` EASU+Luma-RCAS)은 런타임 플래그/폴백 경로를 두어 드라이버 이상 시 즉시 이전 안전 경로로 회귀할 수 있게 한다.

### Phase 0 — `P0`/`P1` 기반 결함 소거 및 공용 계약 고정 (`ZOOM-QUAL-1`)
- **수정 대상**:
  - [webglBg.js](file:///Users/bodyking/Desktop/Architecture/screen-ink/packages/ink-ui/src/lib/ink/webglBg.js) (`drawingBufferWidth/Height`, `MAX_VIEWPORT_DIMS`, 업로드 영구 실패 차단, `destroy()` 내 `WEBGL_lose_context` 순서 고정)
  - [DrawCanvas.svelte](file:///Users/bodyking/Desktop/Architecture/screen-ink/packages/ink-ui/src/lib/components/DrawCanvas.svelte), [canvasRender.js](file:///Users/bodyking/Desktop/Architecture/screen-ink/packages/ink-ui/src/lib/ink/canvasRender.js), [DrawOverlay.svelte](file:///Users/bodyking/Desktop/Architecture/screen-ink/packages/ink-ui/src/lib/screens/DrawOverlay.svelte), [drawUi.js](file:///Users/bodyking/Desktop/Architecture/screen-ink/packages/ink-ui/src/lib/models/drawUi.js) (`dprX/dprY` 전 계층 통일, `bgEl` lazy, `refreshEyedropperCapability` 1회화, `renderDocument` `createCanvas` 전달, `bgFailed` 명시 복구)
  - [magnifier.rs](file:///Users/bodyking/Desktop/Architecture/screen-ink/crates/ink-platform-macos/src/magnifier.rs), [draw.rs](file:///Users/bodyking/Desktop/Architecture/screen-ink/crates/ink-app/src/draw.rs) (`P0-MAC-SELF` `shareable_me()` 확인 필수, `P0-SCALED-HIDPI` 크기 계약 정리)
- **완료 관문**: `cargo test -p ink-app -p ink-platform-macos` 및 `npm test` 통과; `20회` WebGL 생성·파괴 및 모자이크 내보내기 단위 테스트 통과.

### Phase 1 — 공통 GPU 업스케일링 셰이더 v2 수학 SSOT & 합성 화질 하네스 (`ZOOM-QUAL-2`)
- **수정 대상**:
  - [webglBg.js](file:///Users/bodyking/Desktop/Architecture/screen-ink/packages/ink-ui/src/lib/ink/webglBg.js) + [webglBg.test.js](file:///Users/bodyking/Desktop/Architecture/screen-ink/packages/ink-ui/src/lib/ink/webglBg.test.js)
  - 신규/공유 순수 수학 & CPU 참조 구현(Rust/JS) + 합성 차트 픽스처(비대칭 모서리·1px 격자·한글 받침·코드·45° 대각선·RGB ClearType·4/3 축소 체크무늬)
- **핵심 구현**: `v2-core` (**실제 픽셀 격자 기반 `1×` 패스스루 + 1패스 Sharp-Bilinear + 축별 면적 다운스케일**) 확정, 및 비교 트랙 `v2-exp`(**1패스 EASU & 2패스 EASU → Luma-Only RCAS**) 병렬 구축.
- **완료 관문**: `1×` 0 LSB 일치, `v2-core` CPU 참조 대비 오차 ≤ 1 LSB·링잉 0·무채색 색차 0 자동 단위 테스트 통과.

### Phase 2 — macOS `Alt+1` WebGL2 통합 & 8구간 지연 계측 (`ZOOM-QUAL-3`, Phase 3·4와 병렬 가능)
- **수정 대상**:
  - [DrawCanvas.svelte](file:///Users/bodyking/Desktop/Architecture/screen-ink/packages/ink-ui/src/lib/components/DrawCanvas.svelte) (라인 268-276 `<img>` CSS `matrix()` 우회 제거, `hidden` 레이아웃/렌더 순서 수정)
  - [overlay.rs](file:///Users/bodyking/Desktop/Architecture/screen-ink/crates/tauri-plugin-screen-ink/src/overlay.rs) & [drawFrame.js](file:///Users/bodyking/Desktop/Architecture/screen-ink/packages/ink-client/src/drawFrame.js) (1차 BMP24 실측 후 목표 초과 시 `?raw=bgra` 바이너리 경로 + 헤더 규약 + swizzle 활성화)
- **완료 관문**: macOS 4K@2x / FHD@1x에서 `Alt+1` `1.0× ↔ 8.0×` 줌인·아웃 깨짐 0건, 8구간 계측 실측으로 `M4 p95 ≤ 150 ms` (미달 시 `raw=bgra` 승격 후 통과).

### Phase 3 — macOS `Alt+2` Metal 제로카피 + `CADisplayLink` (`ZOOM-QUAL-4`, Phase 2·4와 병렬 가능)
- **수정 대상**:
  - [Cargo.toml](file:///Users/bodyking/Desktop/Architecture/screen-ink/crates/ink-platform-macos/Cargo.toml) (`objc2-quartz-core` `CAMetalLayer`, `objc2-metal`, CoreVideo feature)
  - 신규 `crates/ink-platform-macos/src/metal_magnifier.rs` + [magnifier.rs](file:///Users/bodyking/Desktop/Architecture/screen-ink/crates/ink-platform-macos/src/magnifier.rs) + [freeze.rs](file:///Users/bodyking/Desktop/Architecture/screen-ink/crates/ink-platform-macos/src/freeze.rs) (`setContentsScale` 포함)
  - [zoom_hud.rs](file:///Users/bodyking/Desktop/Architecture/screen-ink/crates/tauri-plugin-screen-ink/src/zoom_hud.rs) (`CADisplayLink` 연동 + 정적 화면 커서/뷰 재렌더)
- **완료 관문**: `cargo test -p ink-platform-macos`, Metal `CVPixelBuffer` `addCompletedHandler` retain/release 무누수 검증, 4K@120Hz · FHD@144Hz `Alt+2` 실기 선명도 & `Alt+2 → Alt+1` Zero-Pop 확인.

### Phase 4 — Windows `Alt+2` DXGI Duplication · WGC 보완 · `Smooth`/`Instant` 통합 (`ZOOM-QUAL-5`, Phase 2·3과 병렬 가능)
- **수정 대상**:
  - 신규 `crates/ink-platform-windows/src/dxgi_duplication.rs` + [wgc_magnifier.rs](file:///Users/bodyking/Desktop/Architecture/screen-ink/crates/ink-platform-windows/src/wgc_magnifier.rs) + [zoom_hud.rs](file:///Users/bodyking/Desktop/Architecture/screen-ink/crates/tauri-plugin-screen-ink/src/zoom_hud.rs)
- **핵심 구현**: 3단 백엔드 선택 + 선택 로그, `IDXGIAdapter1` 어댑터 매칭, 출력 회전, `DuplicateOutput1` HDR 대응, `WDA`·MPO·커서 검사, `pending_view/frame` 보존, `SystemRelativeTime`/`LastPresentTime` 기반 Zero-Ghost-Ink 타임스탬프 필터, `Smooth`/`Instant` `needs_hud_pointer` 연동 및 OS 커서 단일 주체화.
- **완료 관문**: `cargo test -p ink-platform-windows`, 언패키지 Win32 빌드에서 노란 테두리 없이 DXGI GPU 셰이더 v2 활성 + `ACCESS_LOST` 복구 + HDR/Optimus/혼합 DPI 확인.

### Phase 5 — `R-ZOOM-DRAW` 합류 검증 · 합성/실기/외부 고속 촬영 관문 (`ZOOM-QUAL-6`)
- **검증 내용**: §10 전체 관문 실행, `v2-core`(Sharp-Bilinear) vs `v2-exp`(EASU / EASU→Luma-RCAS) 비교 판정, 100회 Soak 및 최종 활성화 판정.

---

## 10. 객관적 자동 화질 회귀 검증 & 실기 관문 · Non-Goals

### 10.1 자동 회귀 및 실기 관문
1. **`1×` 및 좌표 정합**: 비대칭 모서리 색, RGB/BGR 순서, 1px 격자, 홀수 크기 이미지로 동일 SDR 격자 0 LSB 일치 확인; `1→8→1`, 상하좌우 끝, 125/150/175%, 음수 원점, 도메인 왕복 `< 1e-6` 물리 px 및 독립 서브픽셀 위상 패턴 검증.
2. **확대·축소 화질 + `v2-core` vs `v2-exp` 비교**: 고정된 한글 받침·영문 코드·소수점·표·45° 대각선·RGB/BGR ClearType 차트 + 4/3 축소 체크무늬·주파수 스윕을 3개 GPU에 동일 입력. 비교 항목은 **획 소실 수, 10–90% 엣지 경계 폭, halo(오버슈트), 이동 중 깜박임(shimmer), 한글 실기 판독, 프레임타임(≤ 예산 70%)**으로 한다.
3. **전환·무잔상·무플래시 (외부 고속 촬영 포함)**: 움직이는 프레임 번호 + 색 표식 위에서 `Last LiveZoom ↔ First ZoomDraw` 및 `Last ZoomDraw ↔ First Resumed` 대조(3초 이상 판서, 8ms 이내 즉시 복귀, F3 녹화 병행, `W`/`K` 칠판, `Esc`, `keptInk` 비오염 포함). 0프레임 플래시·고스트 잉크·컨텍스트 메뉴 0건은 외부 고속 촬영으로 최종 판정한다.
4. **고주사율·장비 매트릭스**:
   - macOS: 제시된 `DELL S2725QC 4K@2x 120Hz` + `QX2716 FHD@1x 144Hz` 혼합, Scaled HiDPI(예: `5120×2880` 백버퍼 → `3840×2160` 패널), Metal `presentedTime` 간격 측정.
   - Windows: Intel UHD 4K@60Hz 학교 PC, Windows 11 22H2/24H2 언패키지 NSIS/포터블, Optimus, HDR, `shareCompat`, 100%/125%/150% DPI, PresentMon 표시 간격 측정.

### 10.2 범위 밖 (Non-Goals)
- **`Alt+1` 캔버스 위 잉크 획 자체의 GPU 벡터 재렌더링**: 잉크·도형·텍스트 레이어(`bakedEl`/`activeEl`)는 이미 `(dprX, dprY)` 풀 해상도로 벡터 재래스터화되므로 2D Canvas 아키텍처를 유지한다.
- **`d-mosaic` 사용자 키 활성화**: 본 PRD에서는 기존 `renderDocument` 내보내기의 `createCanvas` 누락 결함 수정까지만 다루고, `d-mosaic` 도구 UX 개방은 별도 트랙으로 둔다.
- **임의 컬러 데스크톱 화면의 ClearType 서브픽셀 완전 탈색**: 원본 색을 왜곡하지 않고는 수학적으로 불가능하므로 Luma-Only 보정으로 **추가 색차 0**을 보장하는 범위로 한정한다.
