# PRD v3: 10종 칠판 템플릿 고도화 · 멀티규격 스마트 렌더링 · 자동 색상 선택

- 작성일: 2026-12-01
- 브랜치 기준: `feat/foundation` (`4c5ea1c` 이후)
- 상태: **v3.1 최종 보완 완료 (2차 교차 검수 8건 반영)** (`5-D` 제외 확정 10종 · 5:5 대칭 UX · 실측 시뮬레이션 검증 · Phase 0~5 효율 로드맵 · P0~P3 디버깅 플레이북 · Micro-Polish 마감 설계)
- 영향 파일 전체:
  - Rust 도메인/앱: `crates/ink-domain/src/settings.rs`, `crates/ink-domain/src/shortcuts.rs`, `crates/ink-app/src/draw.rs`, `crates/ink-app/src/state.rs`, `crates/ink-platform-fake/tests/draw.rs`
  - 클라이언트 계약/가짜 어댑터: `packages/ink-client/src/index.js`, `packages/ink-client/src/fake.js`, `packages/ink-client/src/fake.test.js`
  - 프런트엔드 코어: `packages/ink-ui/src/lib/ink/boardTemplates.js` *(신규)*, `packages/ink-ui/src/lib/ink/boardContrast.js` *(신규)*, `packages/ink-ui/src/lib/ink/boardSurface.js` *(신규)*, `packages/ink-ui/src/lib/ink/canvasRender.js`, `packages/ink-ui/src/lib/ink/inkEngine.js`, `packages/ink-ui/src/lib/ink/drawKeys.js`, `packages/ink-ui/src/lib/index.js`
  - UI/모델/2차 참조: `packages/ink-ui/src/lib/models/drawToolbar.js`, `packages/ink-ui/src/lib/models/drawUi.js`, `packages/ink-ui/src/lib/models/palette.js`, `packages/ink-ui/src/lib/models/settingsMeta.js`, `packages/ink-ui/src/lib/models/settingsSearch.js`, `packages/ink-ui/src/lib/models/cheatSheet.js`, `packages/ink-ui/src/lib/models/shortcutLabels.js`, `packages/ink-ui/src/lib/pdf/layoutModel.js`
  - Svelte 컴포넌트/화면/프리뷰: `packages/ink-ui/src/lib/components/DrawCanvas.svelte`, `packages/ink-ui/src/lib/components/DrawToolbar.svelte`, `packages/ink-ui/src/lib/components/BoardPickerPanel.svelte` *(신규)*, `packages/ink-ui/src/lib/components/Island.svelte`, `packages/ink-ui/src/lib/screens/IslandHost.svelte`, `packages/ink-ui/src/lib/screens/DrawOverlay.svelte`, `packages/ink-ui/src/lib/screens/DrawZoomPage.svelte`, `packages/ink-ui/src/preview/DrawPreview.svelte`, `packages/ink-ui/src/preview/Preview.svelte`
  - 단축키/번역/에셋/빌드: `docs/shortcuts/shortcut-picker.html`, `docs/shortcuts/catalog-v1.json`, `docs/shortcuts/catalog-en-v1.json`, `docs/shortcuts/defaults-v1.json`, `packages/ink-ui/src/lib/i18n/areas/*.json`, `packages/ink-ui/src/lib/assets/boards/*` *(신규)*, `scripts/build-board-assets.mjs` *(신규)*, `scripts/check-board-assets.mjs` *(신규)*

---

## 1. 배경 및 전역 코드 감사 결과

현재 `screen-ink`의 칠판(`Alt+3`) 및 판서 중 칠판 전환(`W`·`K`) 기능에 대해 전역 코드베이스 감사를 수행한 결과, 다음 구조적 결함이 확인되었다.

1. **단색 2종 하드코딩 & `background === 'white' | 'black'` 분기 산재**
   - `canvasRender.js`의 `BOARD_COLORS`가 `{ white: '#FFFFFF', black: '#121212' }` 단색 채우기만 수행한다.
   - `resolveInkColor()`, `applyAlpha()`, `drawUi.js:312` 지우개 커서 링(`background === 'white' ? '#1A1A1A' : '#FFFFFF'`), `draw.rs:452`, `fake.js:446`, `DrawPreview.svelte:304` 등이 `'white'`/`'black'` 이분법에 묶여 있어, 밝은 5종에서 지우개 링이 실종되거나 어두운 5종에서 `K → W` 자동 치환이 누락된다.
2. **화면 비율·해상도·DPI 변화에 취약한 정적 배경 이미지 한계**
   - 16:9 단일 래스터를 `cover` 크롭하면 21:9·32:9에서는 실버/원목 테두리나 도면 보더가 잘리고, 4:3·5:4·9:16 세로 모니터에서는 좌우가 25~33% 잘린다.
   - 4K·5K 모니터나 `1.0×~8.0×` 확대·패닝 시 단순 비트맵 확대는 도트·격자·줄·테두리가 흐려진다.
3. **설정 기본값 부재, Rust-JS 첫 프레임 레이스, 칠판 색의 일반 설정 오염**
   - `DrawSession`(`state.rs:443`)에 `board: bool`만 있어 JS가 비동기 `getState()`를 받기 전에 흰색 기본 보드로 먼저 그려졌다가 뒤늦게 바뀌는 경합이 발생한다.
   - `DrawCanvas.svelte:773` `handlePanelColor()`와 `DrawOverlay.svelte:178` `handleStyleChange()`가 칠판 중 색을 바꿔도 `draw.color`와 `annotate.style`에 저장하므로, 칠판용 흰색(`W`)이나 고대비 색이 일반 화면 판서(`Alt+1`) 기본 색을 오염시킨다.
   - `inkEngine.js:1165` `setColor()`가 `this.editing`과 `this.selection`까지 바꾸고 `setAttr` Undo를 쌓으므로, 자동 색상 로직이 `setColor()`를 호출하면 **기존 필기 오염 + Undo 2단계 분리(`[setBg, setAttr]`)**가 발생한다.
4. **상단 섬 IPC 8색 제한 & 2차 참조처 누락**
   - `drawToolbar.js:135` `drawIslandColor()`와 `draw.rs:415` `Look::merge()`가 기본 8색만 통과시키고 `Island.svelte:359`가 `--ink-pen-${activePenColor}` CSS 변수만 참조해, 16색(`NV`, `BR`, `LY`, `SB`) 또는 자동 보정 HEX가 상단 섬에 투명하게 깨진다.
   - 단축키·PDF 출력(`pdf/layoutModel.js`), 치트시트(`cheatSheet.js`), 단축키 카탈로그 생성 원본(`shortcut-picker.html`), 프리뷰(`DrawPreview.svelte`, `Preview.svelte`), CSP(`tauri.conf.json`)까지 일괄 갱신해야 계약이 어긋나지 않는다.

---

## 2. 확정 10종 칠판 카탈로그 (라이트 5 : 다크 5 대칭)

`5-D`를 제외하고 확정된 **10종 시안**을 담백하고 직관적인 이름으로 정의한다. 라이트 5종(`W`)과 다크 5종(`K`)이 정확히 **5:5 대칭**을 이뤄 UI 그리드와 단축키 순환 구조가 1:1로 맞물린다.

| # | 원 시안 | ID (`templateId`) | 그룹 | 한국어 이름 | 영문 이름 | 실측 `fallbackHex` | 톤(`tone`) | 렌더링 전략 |
|---|---|---|---|---|---|---|---|---|
| 1 | `1-B` | `white-dot` *(기본)* | 화이트보드 | 도트 화이트보드 | Dot Whiteboard | `#ECF1F2` | `light` | `vector-over-material` |
| 2 | `1-D` | `white-frame` | 화이트보드 | 실버 화이트보드 | Framed Whiteboard | `#F1F5F6` | `light` | `nine-slice-frame` |
| 3 | `4-A` | `paper-dot` | 노트 | 아이보리 도트 | Ivory Dot Paper | `#F8F4E8` | `light` | `vector-over-material` |
| 4 | `4-B` | `paper-grid` | 노트 | 모눈 노트 | Grid Paper | `#F3EFE5` | `light` | `vector-over-material` |
| 5 | `4-C` | `paper-ruled` | 노트 | 줄 노트 | Ruled Paper | `#F5F1E6` | `light` | `vector-over-material` |
| 6 | `2-B` | `green-chalk` | 초록 칠판 | 초록 칠판 | Green Chalkboard | `#214637` | `dark` | `aspect-bucket-master` |
| 7 | `2-D` | `green-wood` | 초록 칠판 | 원목 초록 칠판 | Wood-Frame Chalkboard | `#243B2E` | `dark` | `nine-slice-frame` |
| 8 | `3-B` | `black-slate` | 검정 보드 | 블랙 슬레이트 | Slate Blackboard | `#232322` | `dark` | `aspect-bucket-master` |
| 9 | `3-C` | `black-dot` | 검정 보드 | 다크 도트 보드 | Dark Dot Board | `#101418` | `dark` | `vector-over-material` |
| 10 | `5-C` | `blue-dot` | 블루프린트 | 네이비 도트 | Navy Dot Blueprint | `#142537` | `dark` | `vector-over-material` |

*(실측 근거: 2026-12-01 Swift CoreGraphics로 10종 원본 이미지 중앙 85% 필기 영역의 sRGB 평균 픽셀을 직접 계측)*

### 하위 호환 Alias 및 `KeptInk` 복원 정책
- `normalizeBoardId(id)`: `'white'` → `'white-dot'`, `'black'` → `'black-slate'`, `'frame'` → `'frame'`, 기타 알 수 없는 값 → `'white-dot'`.
- `createInkDocument()` 및 `restoreKept()`에서 루트 `doc.background`와 `doc.pages[].background` **모든 페이지**를 정규화한다.
- **교차 모드 복원 안전장치**: `Alt+3` 칠판(`mode === 'board'`)은 화면 정지 캡처(`frameUrl`)가 없으므로, `restoreKept()`가 `'frame'` 페이지를 만나면 현재 세션의 기본 칠판(`this.doc.background`)으로 치환한다. `Alt+1` 판서 세션(`mode === 'draw'`)에서는 칠판 페이지를 그대로 복원 허용한다.
- **보관 정책**: `ink_items(&document) > 0`인 세션만 보관한다(아무것도 안 그린 빈 보드는 보관 제외).

---

## 3. 화면·해상도별 완벽 규격 & 무열화 3-전략 하이브리드 렌더러

에셋 구조에 따라 **3가지 렌더링 전략**(`vector-over-material` 6종 · `nine-slice-frame` 2종 · `aspect-bucket-master` 2종)으로 분리하고, 모니터의 `(docSize, physSize, scale, dprX, dprY, view)`에 맞춰 동적 생성/합성하는 **`BoardSurfaceEngine`**(`boardSurface.js`)을 도입한다.

### 3.1 좌표 변환 & 분수 DPI 장치 픽셀 스냅 수식
실제 `DrawCanvas.svelte` / `canvasRender.js`의 축별 실측 배율(`dprX = canvasW / cssW`, `dprY = canvasH / cssH`) 기준 변환:

```
X_dev = dprX * (view.s * x_doc + view.tx)
Y_dev = dprY * (view.s * y_doc + view.ty)
```

- 1물리픽셀 선(모눈·줄·블루프린트 보더)은 문서 좌표가 아닌 **단위 행렬(`setTransform(1, 0, 0, 1, 0, 0)`) 장치 좌표**에서 그린다:
  - `x_dev = Math.round(dprX * (view.s * x_doc + view.tx)) + 0.5`, `y_dev = Math.round(dprY * (view.s * y_doc + view.ty)) + 0.5`, `lineWidth = 1`.
- 텍스처 타일링(`createPattern`)은 **패턴 없는 재질 전용 레이어**에만 적용하며, 줌 시 타일 원점을 `translate(dprX * view.tx, dprY * view.ty)`로 문서 원점에 위상을 고정한다.

### 3.2 전략 A: `vector-over-material` (6종 — 정밀 패턴·질감 분리형)
대상: `white-dot`, `paper-dot`, `paper-grid`, `paper-ruled`, `black-dot`, `blue-dot`

1. **재질 베이스 (512×512 @2x Seamless WebP Q92)**: 원 시안의 색감·미세 질감만 추출해 물리 1:1(`texel = 1px`)로 반복 타일링하고 종횡비 적응형 타원 비네팅(`rx = w*0.68, ry = h*0.68`)을 합성한다.
2. **캐시 분리(확대 시 패턴 이중 겹침 방지)**:
   - `view.s === 1`: 재질 + 벡터 패턴을 합친 `1×` 완성 버퍼를 캐시(매 프레임 재드로우 0).
   - `view.s > 1`: 패턴 없는 **재질 전용 베이스** 위에 현재 `view` 변환에 맞춰 벡터 패턴만 실시간 재스냅해 그리므로 **8× 확대에서도 칼같은 선명도**를 유지한다.
3. **패턴 기하 규격 (전 비율 대칭 & 무잘림)**:
   - **도트 (`white-dot`, `paper-dot`, `black-dot`, `blue-dot`)**: `step = 28` CSS px, 화면 중심 `(docW/2, docH/2)` 대칭 배치, 안전 여백 `margin >= 20` CSS px. `blue-dot`의 외곽 1px 헤어라인 보더는 `inset = clamp(round(min(docW, docH) * 0.014), 10, 14)` CSS px로 배치해 **최외곽 도트와 최소 `6 CSS px` 이상 간격**을 무조건 확보한다.
   - **모눈 (`paper-grid`)**: `minor = 24` CSS px, `major = 120` CSS px (5×5 블록) 1:1 정사각 격자, 중심 대칭 + 장치 1px 스냅.
   - **줄 노트 (`paper-ruled`)**: `marginX = clamp(round(docW * 0.045), 36, 96)`, `marginY = clamp(round(docH * 0.065), 48, 96)` CSS px. 기본 줄간 `36` CSS px 기준으로 안전 여백 내 **정수 개수의 줄만 균등 배치**(하단 반쪽 잘린 줄 0개).

### 3.3 전략 B: `nine-slice-frame` (2종 — 실물 테두리형)
대상: `white-frame`, `green-wood`

- 4K 마스터에서 **공유 절단 좌표 `slicePx`**로 4코너(45° 마이터) + 4에지 타일을 추출해 WebP(Q95)로 저장하고, 내부 필기면은 Seamless 타일 + 내측 4px 미세 음영으로 채운다.
- 논리 두께 `t = clamp(round(min(docW, docH) * 0.016), 12, 24)` CSS px. 코너 `t × t` 정사각 배치로 어떤 비율(`4:3`~`32:9`·`9:16`)에서도 마이터 각도 왜곡 0%.
- **줌 기대 기준 분리**: 프레임은 문서 외곽(`0..docW, 0..docH`)에 고정된다. `1×` 전체 화면·`renderDocument()` 출력에서는 네 변이 모두 보이고, `8×` 중앙 패닝 시 화면 밖에 있는 것이 정상이며 모서리 패닝 시 해당 변/코너가 `t * view.s` 폭으로 선명히 나타난다.

### 3.4 전략 C: `aspect-bucket-master` (2종 — 대형 유기 질감형)
대상: `green-chalk`, `black-slate`

- **4버킷 네이티브 마스터(지원 8종 모니터 프로파일 크롭률 ≤ 29.7% 보장; 1:1 정사각 등 비정규 비율 제외)**:
  - `standard` (`2560×1440`, 16:9): `1.1 <= aspect < 2.0` (`4:3`, `5:4`, `16:10`, `16:9` — 최대 크롭 29.7%)
  - `wide` (`3440×1440`, 21:9): `2.0 <= aspect < 2.9` (`21:9` 무크롭)
  - `superwide` (`5120×1440`, 32:9): `aspect >= 2.9` (`3440×1440` 좌우 심리스 미러 확장으로 `32:9` 크롭 0%)
  - `portrait` (`1440×2560`, 9:16): `aspect < 1.1` (세로 회전 모니터 크롭 0%; 참고로 `1:1` 비정규 비율 시 폭 크롭 43.8%이나 안전 중앙 56% 구도 유지)
- **4K/5K/8× 디테일 합성**: 물리 해상도가 마스터보다 크거나 `view.s > 1`일 때 공용 **256×256 @1:1 고주파 슬레이트 그레인 타일**(`soft-light`, α `0.14`)을 합성한다.

---

## 4. 성능 · CSP · 메모리 · 비동기 내보내기 최적화

1. **Tauri CSP 호환 에셋 로딩 (`tauri.conf.json`)**:
   - 현재 CSP는 `img-src 'self' data: blob: ink: http://ink.localhost`이므로, Vite 정적/동적 import 에셋(`self` URL)은 `fetch()` 대신 **`Image` (`src = url`) → `img.decode()` → `createImageBitmap(img)`** (실패 시 `img` 직접 사용 폴백) 경로로 디코딩해 WKWebView/WebView2 CSP 및 CORS 마찰을 0으로 만든다.
   - `bgLoadSeq` 단조 증가 토큰으로 빠른 연속 보드 전환 시 이전 디코딩이 뒤늦게 도장되는 레이스를 차단한다.
2. **번들 & 메모리 상한**:
   - 배포 에셋 전체(전략 A 타일 6장 + 전략 B 아틀라스·타일 2세트 + 전략 C 마스터 8장 + 공용 그레인 1장 + 썸네일 10장) 합계 **≤ 1.8 MB** (`scripts/check-board-assets.mjs` 빌드 게이트).
   - 동적 `import()`로 일반 캡처·판서·부팅 영향 **0ms / 0KB**.
   - `BoardSurfaceCache`: **총 바이트 상한 `≤ 96 MiB`** (5K `5120×2880` 1장 = `56.25 MiB`이므로 5K는 1장 상한, 초과 시 즉시 타일 폴백). LRU 퇴출·종료·`DisplayChange`/`Lock` 시 `canvas.width = 0; canvas.height = 0` 및 `ImageBitmap.close()` 즉시 실행.
3. **3단계 성능 계측**: ① 폴백 첫 표시(`< 16ms`) · ② 에셋 완성 재도장(`bgReadyVersion` 리비전 트리거) · ③ `8×` 패닝 프레임 시간(`≤ 16.6ms`).
4. **비동기 `exportImage()` 경합/역전/유실 방지 계약**:
   - `Ctrl+C`/`Ctrl+S` 입력 즉시 ① `snapDoc = engine.exportDocument()`·`seq = ++localExportSeq` 고정, ② Rust `begin_draw_export_ticket` (`drawExportReserve`)로 **입력 시점에 세션·모니터·순번 티켓을 먼저 예약**한다(디코딩이 `500ms` 이상 걸린 직후 `Esc`로 닫히더라도 Rust가 발급된 티켓의 복사/저장을 완료까지 수용).
   - 에셋 대기 완료 후 최신 `copy` 순번(`seq === latestCopySeq`)만 픽셀을 채워 예약된 티켓으로 전달한다(이전 연속 복사는 폐기).
   - `DrawOverlay.finish()` 시 `drawFinish` 직전 진행 중인 `pendingExports` (`Promise.allSettled`) 완료까지 안전 대기해(가드 타임아웃 `5000ms`), `500ms 디코딩 → 즉시 Esc` 흐름에서도 복사·저장이 각각 정확히 1회 완수되도록 보장한다.
   - **화면·출력 합성 통일**: `renderDocument()`에서 보드 모드(`background !== 'frame'`)일 때는 화면 `bakedEl`과 동일하게 **`source-over`**로 합성해 유색 보드(`paper-*`) 위 겹친 두 획의 픽셀이 `1×` 화면과 출력 PNG 간에 100% 일치하게 한다. (`frame` 모드의 `multiply`와 공용 렌더러를 쓰는 캡처 주석 `AnnotateLayer`도 회귀 테스트 범위에 포함)

---

## 5. 에셋별 스마트 자동 색상 선택 & 전 도구 대비 보장 (`boardContrast.js`)

### 5.1 실측 기반 WCAG 2.1 대비 프로파일
실측 `fallbackHex` 기준으로 10종 × 16색 × 4용도(640조합) 시뮬레이션을 통과한 프로파일이다.
- **펜·도형·텍스트·커서·선택 강조**: `CR >= 3.0` (소형 UI 텍스트 `>= 4.5`)
- **라이트 선택 강조색 보정**: 기존 `--ink-accent-icon` `#D97706`은 실측 `#ECF1F2` 위에서 **`2.80:1`**(< 3.0)이었으므로, 라이트 5종 선택/핸들 강조색은 주황 브랜드 톤을 유지하면서 **`3.63:1~3.79:1`**을 확보하는 **`#C26204`**로 지정한다.
- **형광펜(`marker`) 기준**: 형광펜 합성면 위 주 잉크(`K` on Light / `W` on Dark) 대비 **`CR >= 4.5`** 및 배경 대비 시각적 구분(`>= 1.25`). 전 보드 공용 권장 형광펜을 `Y` (`#F2B705`)로 통일하며, `green-chalk`·`green-wood`는 기존 `MARKER_OPACITY_ON_BLACK = 0.45` 유지 시에도 `4.51:1`/`4.77:1`을 통과하고, 초록 칠판 전용 미세 조정(`0.40`) 시 `4.94:1`+ 여유까지 확보할 수 있다(`green-chalk`/`green-wood`에만 `markerAlpha: 0.40` 적용 시 기존 `black` 테스트 100% 유지).

| 보드 ID | 실측 배경색 | 기본 펜 (`CR`) | 기본 형광펜 (주잉크 `CR` · 시인성) | 고대비 추천 5색 (`CR >= 3.0`) | 선택 색 (`CR`) |
|---|---|---|---|---|---|
| `white-dot` | `#ECF1F2` | `K` (`15.28`) | `Y` (`12.08` · `1.26`) | `K, NV, BR, B, R` | `#C26204` (`3.65`) |
| `white-frame` | `#F1F5F6` | `K` (`15.86`) | `Y` (`12.57` · `1.26`) | `K, NV, BR, B, R` | `#C26204` (`3.79`) |
| `paper-dot` | `#F8F4E8` | `K` (`15.83`) | `Y` (`12.64` · `1.25`) | `K, NV, BR, B, R` | `#C26204` (`3.79`) |
| `paper-grid` | `#F3EFE5` | `K` (`15.16`) | `Y` (`12.06` · `1.26`) | `K, NV, BR, B, R` | `#C26204` (`3.63`) |
| `paper-ruled` | `#F5F1E6` | `K` (`15.42`) | `Y` (`12.29` · `1.25`) | `K, NV, BR, B, R` | `#C26204` (`3.69`) |
| `green-chalk` | `#214637` | `W` (`10.52`) | `Y` (`4.51`@0.45 / `5.15`@0.38) | `W, LY, SB, Y, O` | `#FF9F0A` (`5.12`) |
| `green-wood` | `#243B2E` | `W` (`12.07`) | `Y` (`4.77`@0.45 / `5.53`@0.38) | `W, LY, SB, Y, O` | `#FF9F0A` (`5.87`) |
| `black-slate` | `#232322` | `W` (`15.73`) | `Y` (`5.48` · `2.87`) | `W, LY, SB, Y, O` | `#FF9F0A` (`7.65`) |
| `black-dot` | `#101418` | `W` (`18.50`) | `Y` (`6.28` · `2.94`) | `W, LY, SB, Y, O` | `#FF9F0A` (`9.00`) |
| `blue-dot` | `#142537` | `W` (`15.56`) | `Y` (`5.58` · `2.79`) | `W, LY, SB, Y, O` | `#FF9F0A` (`7.57`) |

### 5.2 비오염 자동 색상 상태 기계 (`InkEngine`)
- **상태 분리**: `userPenColor`, `userMarkerColor`, **`preBoardPenColor` AND `preBoardMarkerColor`** (`frame`에서 처음 보드로 나갈 때 각 도구 원색을 1회만 스냅샷), 파생값 `effectiveColor`로 분리하고 **자동 전환 시 절대 `this.setColor()`를 호출하지 않는다.**
- **원자적 Undo & 복귀 대칭**: `setBackground()`는 오직 `{ type: 'setBg', ... }` 1건만 스택에 쌓는다. `frame` 복귀 시와 `Undo`/`Redo`로 `frame`에 돌아올 때 모두 `preBoardPenColor`와 `preBoardMarkerColor`를 각각 `userPenColor`/`userMarkerColor`로 원상 복구하고 스냅샷을 비운다. (`화면 형광펜 G → 칠판 B 선택 → 화면 복귀` 시에도 형광펜 `G` 완벽 복구)
- **공통 동기화 훅**: `setBackground`, `toggleBackground`, `gotoPage`, `addPage`, `undo`, `redo`, `restoreKept`, `setTool` 종료 후 `syncActiveInkColor()` 1회 실행.
- **텍스트 편집 중 보호**: `editing.id != null`일 때 배경이 바뀌면 `<textarea>`의 표시 색(`textBox.color`)만 `resolveInkColor()`로 치환하고 `editing.color` 원본은 유지한다.
- **설정 비오염 격리**: `background !== 'frame'` 상태에서 색·굵기를 바꿀 때, `DrawCanvas.handlePanelColor`/`handlePanelSize` 및 `DrawOverlay.handleStyleChange`는 **세션 전용 스타일 상태만 갱신**하고 `draw.color`, `annotate.style.lastColor`, `annotate.style.tools[key].color`에는 절대 덮어쓰지 않는다(`recentColors`만 선택적 공유). 따라서 `칠판 색 선택 → 굵기 변경 → 재진입` 뒤에도 일반 판서 기본 색과 `annotate.style` 도구별 저장색이 100% 보존된다.
- **`autoInkColor === false` 정책**: 새 획/도구의 `effectiveColor`는 사용자 `draw.color`(또는 직접 고른 색)를 그대로 유지하되, 기존 필기 항목에 대한 최소 가독성 안전장치(다크 보드 `K → W`, 라이트 보드 `W → K` 렌더 타임 보정)는 유지해 그린 글씨가 완전히 사라지는 사고만 막는다.

### 5.3 비파괴 렌더 타임 보정 & 12개 전수 지점
- `resolveInkColor(code, background, { tool })`: `frame`은 무변환, 다크 5종에서 `CR < 3.0` 암색(`K → #FFFFFF`, `NV → #93C5FD`, `BR → #FDBA74`, `R → #FCA5A5`, `G → #6EE7B7` 등) 리프트, 라이트 5종에서 `CR < 3.0` 명색(`W → #1A1A1A`, `LY/Y → #B45309`, `SB → #0369A1`, `O → #C2410C` 등 — `marker` 도구는 원색 유지) 보정.
- **레거시 `ShapeItem` 형광펜 & `ghostOf` 구분**: 기존 `ShapeItem`은 `tool` 필드 없이 `opacity: MARKER_OPACITY (0.38)`만 가지므로(`inkEngine.js:1644`), `applyAlpha()`는 **`item.tool === 'marker' || (item.opacity < 1 && item.id !== 'ghost' && !item.isGhost)`** 조건으로 레거시 형광펜 도형까지 빠짐없이 인식하고 `ghostOf`만 `marker`에서 제외한다.
- **12개 전수 지점 + 상단 섬 IPC (`IslandHost` 포함)**: 펜 · 형광펜(획+도형) · 도형 · 도형 고스트 · `<textarea>` · 확정 텍스트 · 커서 링(지우개 `isLightBoard` 포함) · 툴바 색 점 · 상단 섬(`DrawIslandPatch → Look → IslandEvent → IslandHost → Island` 전 구간 `penHex` 및 `sig` 포함) · 선택/마키(`#C26204` vs `#FF9F0A`) · 설정 미리보기 · `renderDocument()` 내보내기(캡처 주석 회귀 포함).

---

## 6. 설정창 · 칠판창 유틸리티성 · 접근성(A11y) 및 계약

1. **Rust 도메인 (`settings.rs`) & 세션 (`state.rs` · `draw.rs`)**:
   - `board.defaultTemplate`: 10종 `Rule::Choice`, 기본 `"white-dot"`.
   - `board.autoInkColor`: `Rule::Bool`, 기본 `true`.
   - `board.recentTemplates`: 전용 `Rule::BoardRecent` (유효 10종만 허용, 중복 제거, 최대 4개).
   - `board.lastLightTemplate` / `board.lastDarkTemplate`: 라이트 5종(`"white-dot"`) / 다크 5종(`"black-slate"`).
   - `DrawSession`에 **`board_template`**, **`auto_ink_color`**, **`initial_draw_color`** 3개 값을 동기 공급해 `autoInkColor === false`·저장 색 `B`일 때도 웹뷰 첫 프레임과 Rust `Look::from_settings`가 0ms부터 일치한다. 또한 첫 사용자 색 입력(`hasUserColorInput`) 이후 늦게 도착한 `getState()`가 사용자 색을 덮어쓰지 못하게 가드한다.
2. **설정창 (`DrawZoomPage.svelte` · 5:5 대칭 레이아웃)**:
   - 상단 라이브 미리보기 스테이지 + **`밝은 칠판 5종 (W)` / `어두운 칠판 5종 (K)` 2행 5열(소형 창 2열 5행)** 라디오 카드 그리드 + `board.autoInkColor` 스위치 + `settingsMeta.js` / `settingsSearch.js` 키워드 등록.
3. **인보드 UI (`DrawToolbar.svelte` + `BoardPickerPanel.svelte`)**:
   - 툴바 `[미니 스와치 + ▾]` 트리거(`Shift+B`, `d-board-picker`).
   - 팝오버 내부: `[원래 화면 복귀(draw 전용)]`, 최근 4종 칩, `[기본 칠판으로 고정 ★]`, **`밝은 칠판 (W)` 5종 / `어두운 칠판 (K)` 5종** 스크롤 목록(`560×440` 10번째 카드 도달 보장), `[< 이전] 1/N [다음 >] [+ 새 페이지]`.
   - **팝오버 상호 배타 & 포커스 상태 전이표**:
     | 트리거 | 허용 상태 (`toolbarHidden` · `panelOpen` · `boardPickerOpen` · `eyedropperActive`) | 포커스 목적지 |
     |---|---|---|
     | **`V`로 툴바 숨김** | `toolbarHidden=true`, `panelOpen=false`, `boardPickerOpen=false`, `eyedropperActive=false` | 캔버스 (`rootEl`) |
     | **숨긴 뒤 `Shift+B`** | `toolbarHidden=true`(툴바 숨김 유지), `boardPickerOpen=true`(화면 하단 안전 위치 단독 오픈), `panelOpen=false`, `eyedropperActive=false` | `BoardPickerPanel` 목록 |
     | **스포이트 중 `Shift+B` / 피커 클릭** | `eyedropperActive=false`, `panelOpen=false`, `boardPickerOpen=true` (단, 스포이트는 기존 `panelOpen` 색 패널과는 공존 유지) | `BoardPickerPanel` 목록 |
     | **첫 `Esc` (피커 열림 중)** | `boardPickerOpen=false`, 기존 `toolbarHidden` 유지, `d-exit` 전파 차단 | 툴바 보드 버튼(또는 숨김 시 캔버스) |
   - 피커 열림 중에는 `Tab`/방향키/IME(`isComposing`)/반복 입력(`NO_REPEAT`)을 격리·보호하며, `W`/`K` 키는 판서 중엔 `frame ↔ lastLight/lastDark`, 칠판 중엔 라이트 5종 / 다크 5종 순환한다.
4. **단축키 카탈로그 & 2차 참조처**:
   - `shortcut-picker.html`에 `d-board-picker` 추가 후 `npm run shortcuts:data` 실행, `catalog-en-v1.json`, `defaults-v1.json`, `drawKeys.js`, `drawKeys.test.js` (`38→39`), `settings.rs` / `fake.test.js` (`66/65→67/66`), `cheatSheet.js`, `pdf/layoutModel.js`, `shortcutLabels.js`, `DrawPreview.svelte`, `Preview.svelte` 동시 갱신.

---

## 7. 작업 효율 최우선 Phase 0 ~ Phase 5 로드맵

```mermaid
flowchart TD
  P0["Phase 0: 기반 SSOT & 10종 WebP 에셋 빌드"] --> P1A["Phase 1-A (병렬): 렌더 엔진·대비·커서<br/>boardSurface · canvasRender · drawUi"]
  P0 --> P1B["Phase 1-B (병렬): Rust 계약·세션·단축키<br/>settings · state · draw · shortcuts · ink-client"]
  P1A --> P2["Phase 2: 엔진 상태기계 · 비동기 Export · 색 저장 격리<br/>inkEngine · DrawOverlay · DrawCanvas(handlePanelColor/Size)"]
  P1B --> P2
  P2 --> P3["Phase 3: 설정창·인보드 UI & IslandHost & 2차 참조처<br/>BoardPickerPanel · DrawToolbar · DrawCanvas · IslandHost · Island · DrawZoomPage · i18n · PDF/치트시트"]
  P3 --> P4["Phase 4: P0~P3 전방위 디버깅 & 멀티규격·성능 회귀 QA"]
  P4 --> P5["Phase 5: 사소한 디테일(Micro-Polish) 마감 & Phase 4 회귀 게이트"]
```

| Phase | 목표 | 담당 파일(핵심) | 병렬 | Exit Gate (통과 조건) |
|---|---|---|---|---|
| **Phase 0** | 10종 단일 SSOT + WebP 에셋 생성·계측 자동화 | `boardTemplates.js`, `boardContrast.js`, `scripts/build-board-assets.mjs`, `scripts/check-board-assets.mjs` | 단독 시작 | 총 용량 `≤ 1.8 MB`, 타일 이음새 `≤ 2/255`, 640조합 WCAG `PASS` |
| **Phase 1-A** | 3-전략 하이브리드 렌더러 + 지우개/커서/선택 대비 | `boardSurface.js`, `canvasRender.js`, `drawUi.js`, `canvasRender.test.js` | **1-B와 병렬** | 8개 모니터 기하 테스트 PASS, `marker` vs `ghost` 분리 PASS |
| **Phase 1-B** | Rust 설정·세션·`Look`·`penHex`·단축키 카탈로그 | `settings.rs`, `state.rs`, `draw.rs`, `shortcut-picker.html`, `ink-client`, `fake.test.js` | **1-A와 병렬** | `cargo test` PASS, `shortcuts:data` 일치, 67/66 슬롯 수 PASS |
| **Phase 2** | 비오염 자동색 상태기계 + `exportImage` 예약/플러시 + 색 저장 격리 | `inkEngine.js`, `DrawOverlay.svelte`, `DrawCanvas.svelte` (`handlePanelColor`/`Size`), `inkEngine.test.js` | 순차 | `setBg` Undo 1회, `500ms→Esc` export 완수, `draw.color`/`tools[].color` 비오염 PASS |
| **Phase 3** | 5:5 대칭 설정·인보드 UI + `IslandHost` + 2차 참조처 마감 | `BoardPickerPanel.svelte`, `DrawToolbar.svelte`, `DrawCanvas.svelte`(피커 UI/키격리), `IslandHost.svelte`, `Island.svelte`, `DrawZoomPage.svelte`, `i18n`, `pdf/cheatSheet/preview` | UI 내부 분업 | `i18n:check` 0건, `npm run check/build` PASS, `560×440` 넘침 0건 |
| **Phase 4** | P0~P3 전방위 디버깅 플레이북 전수 소탕 | 전 모듈 통합 | 집중 검증 | §8 P0~P3 26개 시나리오 + 캡처 주석 회귀 100% PASS |
| **Phase 5** | Micro-Polish 15항목 마감 & 릴리스 게이트 | 전체 (마감 수정 시 Phase 4 영향 시나리오 재검증 포함) | 최종 확인 | `clippy 0`, 실환경 8프로파일 시각·프레임(`≤16.6ms`)·Phase 4 재검증 통과 |

---

## 8. 전방위 디버깅 플레이북 (P0 ~ P3 · 26건)

### P0 — 치명적 결함 (데이터 손상 · 크래시 · OOM · 레이스)
| ID | 버그 증상 | 근본 원인 | 방어 설계 | 검증 테스트 |
|---|---|---|---|---|
| **B-01** | 배경 전환 후 `Ctrl+Z` 1회 시 배경이 안 돌아오고 글자 색만 복귀 | 자동 색상이 `setColor()`를 호출해 `[setBg, setAttr]` 2건을 쌓음 | 자동색은 파생 `effectiveColor`만 갱신, `setColor()` 호출 금지 | `inkEngine.test`: `setBg` 후 `undoStack.length === 1` |
| **B-02** | 칠판 전환만으로 기존 선택 항목/편집 텍스트 원본 색이 변질 | `setColor()`가 `selection`·`editing.color`를 직접 덮어씀 | `item.color`/`editing.color` 불변, 렌더/`textBox.color`만 치환 | `inkEngine.test`: 배경 전환 전후 `items[].color` 불변 |
| **B-03** | 보드→화면 복귀 시 `frame` 진입 전 펜/형광펜 원색(`NV`/`G`) 분실 | `preBoardMarkerColor` 미저장·미복구 또는 다중 보드 경유 추실 | `preBoardPenColor` + `preBoardMarkerColor` 1회 스냅샷, 복귀·Undo 시 복원 | `inkEngine.test`: `형광펜 G → black B → frame` 복구 |
| **B-04** | `Alt+3` 칠판 진입 첫 순간 캔버스 보드/초기색이 Rust 섬과 다름 | `DrawSession`에 초기 템플릿·자동색·초기펜색 미포함, 늦은 `getState()` 덮어쓰기 | `DrawSession` 3필드(`board_template`, `auto_ink_color`, `initial_draw_color`) 동기 공급 + 사용자 입력 후 덮어쓰기 가드 | `draw.rs` + `DrawOverlay` 첫 프레임 일치 검사 |
| **B-05** | `Ctrl+C` 연타·전환 역전 또는 `500ms 디코딩 → 즉시 Esc` 시 복사/저장 유실 | 400ms 타임아웃 하드컷 및 완료 시점 티켓 발급 | 입력 즉시 Rust 티켓 예약 + 스냅샷·순번 고정 + `finish()` `Promise.allSettled` 플러시(가드 5s) | `DrawOverlay` `500ms→Esc` 완수 & 연속 복사 mock 테스트 |
| **B-06** | 5K 모니터에서 보드 전환 반복 시 WebView 메모리 100MiB+ 급증/OOM | `5120×2880` RGBA 2장 = 112.5MiB + 미해제 `ImageBitmap` | 캐시 바이트 상한 `≤ 96 MiB` + LRU·종료 시 `width=0`·`close()` | `boardSurface.test`: 5K 3회 전환 후 캐시 `≤ 96 MiB` |
| **B-07** | 칠판 세션에서 `Alt+Shift+1` 복원 시 회색 빈 화면(`frame`) 노출 | 칠판 세션에 `frameUrl` 없는데 `frame` 페이지 그대로 복원 | `mode === 'board'`일 때 `restoreKept` 내 `'frame'` → 기본 보드 치환 | `inkEngine.test`: 교차 모드 `restoreKept` 정규화 |
| **B-08** | 칠판 색 선택 후 굵기 변경·재진입 시 일반 판서(`Alt+1`) 기본 색 오염 | `handlePanelColor`·`handleStyleChange`가 `draw.color`·`lastColor`·`tools[].color`에 저장 | `background !== 'frame'`이면 세션 메모리 스타일만 갱신(`draw.color`/`tools[].color` 저장 차단) | `DrawCanvas` `칠판 색→굵기 변경→재진입` 불변 검사 |

### P1 — 핵심 기능 결함 (기하 · 대비 · IPC · 접근성)
| ID | 버그 증상 | 근본 원인 | 방어 설계 | 검증 테스트 |
|---|---|---|---|---|
| **B-09** | `white-dot` 등 밝은 보드에서 선택 테두리(`#D97706`)가 흐릿함 | 실측 `#ECF1F2` 위 `#D97706` 대비율 `2.80:1` (< 3.0) | 라이트 보드 선택 색을 **`#C26204` (`3.65:1`)**로 상향 | `boardContrast.test`: 10종 선택 색 `CR >= 3.0` |
| **B-10** | `green-chalk` 위 `LY` 형광펜 사용 시 흰 글자(`W`)가 안 읽힘 | `LY` 알파 0.45 합성 시 흰 글자 대비 `3.33:1` (< 4.5) | 전 보드 권장 형광펜 `Y` 통일 + 초록 칠판 α=`0.40` (`4.94:1`) | `boardContrast.test`: 형광펜 위 주 잉크 `CR >= 4.5` |
| **B-11** | 밝은 5종 보드(`white-dot`, `paper-*`)에서 지우개 커서 링이 실종됨 | `drawUi.js:312`가 `background === 'white'`만 검정 링 처리 | `isLightBoard(background)` 헬퍼로 밝은 5종 일괄 `#1A1A1A` | `drawUi.test`: 10종 지우개 커서 링 대비 검사 |
| **B-12** | 상단 섬에서 `NV`/`BR`/`LY`/`SB` 또는 자동 보정 색 점이 투명 깨짐 | `drawIslandColor` 8색 필터 + `IslandHost` `penHex` 미전달 + `Island` CSS 변수 의존 | `DrawIslandPatch → Look → IslandEvent → IslandHost → Island` 전체 `penHex`·`sig` 연결 | `fake.test.js` + `draw.rs` + `IslandHost` 색 점 왕복 테스트 |
| **B-13** | 125%·150% Windows 분수 DPI에서 모눈/줄 굵기가 번지거나 들쭉날쭉 | 문서 좌표에서 `1px` 선을 그려 비정수 장치 좌표에 안티에일리어싱 | 장치 좌표 스냅(`Math.round(pos) + 0.5`), `lineWidth = 1` | `boardSurface.test`: 1.25/1.5/1.75 DPI 스냅 좌표 검증 |
| **B-14** | `32:9` 울트라와이드·`5:4` 모니터에서 유기 보드 세로/가로가 33% 잘림 | `wide` 1종으로 `32:9`까지 커버해 상하 32.8% 손실 | `superwide` (`5120×1440` 좌우 심리스 확장) 버킷 추가 | 기하 시뮬레이터: 8모니터 크롭 `<= 29.7%` |
| **B-15** | `BoardPickerPanel` 열렸을 때 `Tab` 키가 안 먹고 한글 조합 중 단축키 오동작 | `DrawCanvas` `ev.code === 'Tab'` 전역 `preventDefault()` + IME 미가드 | 피커 오픈 시 창 키 가로채기 우회 + `isComposing`/`229` 가드 | UI 키보드·IME 통합 테스트 |
| **B-16** | `560×440` 극소 창에서 인보드 피커 하단 10번째 보드가 잘려 클릭 불가 | `placeDrawColorPanel`이 전체 높이를 넘겨 뷰포트 하단 넘침 | 피커 내부 스크롤(`max-height`) + 가용 높이 기반 배치 | `560×440` 피커 10번째 카드 스크롤·클릭 QA |
| **B-17** | `npm run shortcuts:data` 실행 시 수동 추가한 `d-board-picker`가 증발 | `catalog-v1.json`이 `shortcut-picker.html`에서 자동 생성됨 | `shortcut-picker.html` 원본에 슬롯 추가 후 생성 스크립트 실행 | `shortcuts:data` + `drawKeys.test` + `fake.test` |

### P2 — 시각 · 경합 · 상태 결함
| ID | 버그 증상 | 근본 원인 | 방어 설계 | 검증 테스트 |
|---|---|---|---|---|
| **B-18** | 다크/라이트 보드에서 텍스트 입력 상자(`.ink-draw-text`) 점선 테두리 실종 | `--ink-annot-outline`이 보드 톤이 아닌 OS 테마를 따름 | `DrawCanvas`에 `data-board-tone` 부여, 톤별 아웃라인 지정 | `DrawCanvas` 톤별 CSS 토큰 확인 |
| **B-19** | `0.55` 투명도 고스트 또는 레거시 형광펜 `ShapeItem` 합성 오동작 | `applyAlpha()`가 `opacity < 1`만으로 고스트를 오인하거나 `tool` 없는 `ShapeItem` 누락 | `item.tool === 'marker' || (item.opacity < 1 && item.id !== 'ghost' && !item.isGhost)` + 보드 모드 `source-over` 통일 | `canvasRender.test`: 레거시 도형·고스트·겹친 획 `1×` 일치 |
| **B-20** | `8×` 확대 시 `1×` 도트/모눈 버퍼 위에 새 벡터 패턴이 이중으로 겹쳐 보임 | `view.s > 1`에서도 패턴이 구워진 `1×` 버퍼를 바탕에 그림 | `view.s === 1` 캐시 vs `view.s > 1` **재질 전용 베이스** 분리 | `boardSurface.test`: 8× 시 패턴 미중복 확인 |
| **B-21** | 보드 A→B 빠른 연속 클릭 시 늦게 디코딩된 A 이미지가 B를 덮어씀 | 비동기 `ImageBitmap` 완료 콜백에 최신 요청 검증 없음 | `bgLoadSeq` 단조 토큰 대조, 구버전 `Bitmap.close()` 폐기 | `boardSurface.test`: 비동기 역전 시 최신만 반영 |
| **B-22** | 툴바 숨김(`V`) 또는 캔버스 밖 클릭·다른 팝오버 오픈 시 피커가 겹쳐 남음 | `panelOpen`, `boardPickerOpen`, `eyedropperActive` 간 상호 배타 부재 | 상호 배타 닫기 매트릭스 일원화 | `DrawCanvas` 상태 전이 단위 테스트 |
| **B-23** | 밝은 보드만 4번 고르면 `K` 키가 직전 어두운 보드를 잊고 기본값으로 리셋 | 최근 4개 배열(`recentTemplates`) 하나로 두 톤을 모두 관리 | `lastLightTemplate`, `lastDarkTemplate` 별도 저장 | `settings.rs` 톤별 마지막 ID 보존 테스트 |

### P3 — 자잘한 엣지 디테일
| ID | 버그 증상 | 근본 원인 | 방어 설계 | 검증 테스트 |
|---|---|---|---|---|
| **B-24** | `paper-ruled` 맨 아래 줄이 화면 하단 경계에 반쯤 잘려 걸침 | 고정 줄간 `36px` 단순 반복으로 끝 여백 미보정 | `usableH` 내 **정수 줄 수** 산출 후 균등 간격 보정 | 8모니터 `clippedLines === 0` 검증 |
| **B-25** | `blue-dot`의 외곽 1px 도면 보더와 최외곽 도트가 겹쳐 지저분함 | 도트 여백과 보더 `inset`이 동일 좌표대에 위치 | 도트 안전 여백 `≥ 20px` vs 보더 `inset ≤ 14px` (최소 6px 이격) | 8모니터 `minEdgeDist - inset >= 6` 검증 |
| **B-26** | `Shift+B` 키를 꾹 누르거나 기존 `Shift+B` 충돌 시 안내가 꼬임 | `NO_REPEAT` 누락 및 하드코딩 `"Shift+B"` 문자열 출력 | `d-board-picker` `NO_REPEAT` 등록 + 동적 `combos` 라벨 읽기 | `drawKeys.test` + `drawToolbar.test` |

---

## 9. 사소한 디테일(Micro-Polish) 마감 설계 (15항목)

1. **0ms 폴백 → 무깜빡임 스왑**: `fallbackHex`로 첫 프레임을 0ms에 채운 뒤, `createImageBitmap` 완료 프레임에서 `bgReadyVersion` 리비전으로 `bgEl`만 1회 재도장해 눈에 거슬리는 번쩍임을 없앤다.
2. **`W`/`K` 순환 피드백**: 칠판 모드에서 `W`/`K`로 순환 전환할 때마다 상단 섬과 피커에 `"도트 화이트보드 · 1 / 5"`처럼 현재 그룹 내 순번과 이름을 짧게 비춰 길을 잃지 않게 한다.
3. **자동 색상 변경 알림의 비방해성**: 사용자가 직접 고른 색이 저대비로 자동 전환될 때만 상단 섬에 1.8초(`"배경에 맞춰 흰색 펜으로 바꿨어요"`) 알림을 띄우고, `userPenColor === null`인 자동 추적 중 전환은 조용히 바꿔 시각 피로를 줄인다.
4. **커서 링 1px 외곽 대비 그림자**: 모든 10종 보드 위에서 펜·형광펜·지우개 고리가 경계에 묻히지 않도록 `data-board-tone`에 맞춰 라이트 보드는 옅은 흰/어두운 이중 헤어라인, 다크 보드는 밝은 헤어라인을 씌운다.
5. **텍스트 입력 상자(`textarea`) 톤 적응**: `.ink-draw-text`의 점선 아웃라인과 캐럿 색상이 OS 다크/라이트 테마가 아니라 현재 보드의 `data-board-tone`을 따르도록 CSS 변수를 분리한다.
6. **9-Slice 내측 미세 음영**: `white-frame`과 `green-wood`는 테두리 안쪽 4px에 `rgba(0,0,0,0.08)` 미세 그라데이션 음영을 얹어 평면 보드지만 고급스러운 깊이감을 준다.
7. **확대 미니맵(`MiniMap`) 시인성**: 다크 5종 위에서도 우하단 미니맵 테두리가 어둠에 묻히지 않게 반투명 보더 대비를 유지한다.
8. **피커 카드 호버 & 선택 마이크로 피드백**: 카드 우측 상단에 작은 원형 체크(`--ink-accent`), 하단에 보드명과 자동 추천 펜 색 점을 함께 표시해 누르기 전에 어떤 필기감인지 직관적으로 알 수 있게 한다.
9. **새 페이지(`+` / `PgDn`) 템플릿 상속**: 현재 보고 있는 페이지의 보드 템플릿을 새 페이지가 자연스럽게 물려받는다.
10. **툴바 숨김(`V`) 상태 호환**: 툴바를 숨긴 채 `Shift+B`를 눌러도 화면 하단 중앙 안전 위치에 피커만 깔끔하게 뜨고, 선택하거나 첫 `Esc`를 누르면 다시 캔버스 포커스로 돌아온다(§6.3 상태 전이표 기준).
11. **멀티모니터·DPI 이동 무결성**: `DisplayChange` 시 Rust(`draw.rs:969`)가 세션을 안전 종료하고 오프스크린 캐시를 즉시 해제(재진입 시 새 모니터 규격으로 시작)하며, 동일 세션 중 창 내부 DPR/리사이즈 전이 시에만 캐시 키 `${id}|${physW}x${physH}|${dprX.toFixed(2)}x${dprY.toFixed(2)}`가 새 규격을 생성하고 구버퍼를 퇴출한다.
12. **`prefers-reduced-motion` / `prefers-reduced-transparency` / `forced-colors`**: 모션 감소 시 카드 트랜지션 생략, 투명도 감소 시 불투명 유리(`--ink-glass-solid`), Windows 고대비 모드 시 `Highlight`/`CanvasText` 시스템 색으로 강제 매핑한다.
13. **24px 이하 극소 폭 버튼 터치 여유**: 툴바 `[미니 스와치 + ▾]` 버튼의 최소 높이 `32px`·패딩을 확보해 펜/터치 환경에서도 오클릭이 없다.
14. **단축키 도움말(`CheatSheet`) & PDF 내보내기 일관성**: `F1`/`?` 한 장 도움말과 A4 단축키 PDF(`layoutModel.js`)에도 `d-board-picker`와 개편된 `W`/`K` 설명을 반영한다.
15. **오프라인·CSP 0 의존성**: 모든 10종 에셋·썸네일을 로컬 앱 번들에 포함해 네트워크 요청 0건, 프라이버시/오프라인 환경 100% 동작을 보장한다.

---

## 10. 자체 시뮬레이션 실측 결과 (`simulate-board-prd.mjs`)

2026-12-01 기준 확정 10종 원본 픽셀 실측(Swift CoreGraphics) + Node.js 전수 시뮬레이션 실행 결과:

- **픽셀 실측 & WCAG 2.1 전수 검증**:
  - **640 / 640 조합 PASS** (10종 × 16색 × 4용도 `pen/shape/text/cursor`, 저대비 252건 자동 리프트/싱크 후 전수 `CR >= 3.0`)
  - **10 / 10 형광펜 PASS** (`inkOnMarkerCr`: 라이트 `12.06~12.64`, 다크 `4.51~6.28` 전부 `>= 4.5`; `markerVisCr`: `1.25~2.94` 전부 `>= 1.25`)
  - **선택 색 PASS**: 라이트 `#C26204` (`3.63~3.79`), 다크 `#FF9F0A` (`5.12~9.00`) 전부 `>= 3.0`
- **8개 실환경 모니터 기하·메모리 시뮬레이션 (8 / 8 PASS)**:
  - `4:3 (1024×768@1.0)` · `5:4 (1280×1024@1.0)` · `16:9 (1920×1080@1.25)` · `16:10 Retina (3024×1964@2.0)` · `21:9 (3440×1440@1.0)` · `32:9 (5120×1440@1.0)` · `9:16 세로 (1080×1920@1.5)` · `5K (5120×2880@2.0)`
  - 도트 비대칭 오차 `0.00px`, `blue-dot` 보더-도트 간격 `>= 6.0 CSS px`, `paper-ruled` 실제 모든 줄 Y좌표 검사상 잘린 줄 `0개`, `9-slice` 코너 실제 좌표 비율 `1.0`, 지원 8개 모니터 프로파일 내 버킷 크롭 `<= 29.7% (5:4)` / `0% (32:9 superwide)`, `BoardSurfaceCache` 5K 2장 삽입 시 `56.25 MiB <= 96 MiB` 상한 준수 확인.
- **상태 기계 시뮬레이션**: `setBg` Undo 1건 원자성, 기존 항목 `item.color` 불변, `NV → black → marker → frame` 및 **`화면 형광펜 G → 칠판 B → frame` 원색 복구**, `draw.color` 비오염, `W`/`K` 실제 5:5 인덱스 순환 **ALL PASS**.

---

## 11. 교차 검수 이력 및 보완 내역

- **1차 검수**:
  - **Claude (`deep`)**: 요청 `20261130T154041-1ad0a7` 시도 시 3개 계정 모두 `12. 2. 19:00`까지 토큰 한도 소진으로 깨우기 실패.
  - **Codex (`deep:gpt-6.2-astra/high`)**: 스레드 `20261130T154057-5ce1e3` 검수 14건(Undo 오염, `DrawSession` 동기화, `keptInk` 교차 복원, 비동기 `exportImage` 경합, 분수 DPI 스냅, `9-slice`/크롭 기준, WCAG 대비 수치, `penHex` 계약, `shortcut-picker.html`, 캐시 바이트 상한 등) 전수 반영.
- **v3 전면 보강 (`5-D` 제외 & 전역 감사 & 자체 시뮬레이션)**:
  - `5-D` (`blue-grid`) 완전 제거 → **10종(5:5 대칭)** 확정.
  - 전역 감사 추가 발굴 6건(`drawUi.js` 지우개 링 `isLightBoard`, `data-board-tone` 텍스트 아웃라인, `handlePanelColor`/`handleStyleChange` 설정 오염 격리, `tauri.conf.json` CSP 호환, 2차 참조처 전수, 상호 배타 팝오버 매트릭스) + 자체 시뮬레이션 적발 2건(라이트 선택 색 `#C26204`, 초록 칠판 형광펜 `Y` 통일) 반영 + Phase 0~5 · P0~P3 26건 · Micro-Polish 15항목 완비.
- **2차 최종 검수 (`Codex deep`, 스레드 `20261130T160126-029d3f`) → v3.1 최종 보완 완료**:
  - **반영 8건**: ① 입력 시점 티켓 예약 + `5000ms` 플러시(`500ms→Esc` 완수), ② `preBoardMarkerColor` 복구 & `localStyle.tools[].color`/`lastColor` 칠판 격리, ③ `DrawSession.initial_draw_color` 동기 공급 & 늦은 `getState()` 덮어쓰기 가드, ④ 레거시 `ShapeItem` 형광펜(`opacity < 1` + 고스트 분리) & 보드 `source-over` 통일(캡처 주석 회귀 포함), ⑤ `IslandHost.svelte` `penHex`/`sig` 전파 추가, ⑥ 4행 팝오버 상태 전이표 & `DisplayChange` 종료 vs 내부 DPR 리사이즈 구분, ⑦ `DrawCanvas` 색 저장 격리 Phase 2 이동 + Phase 5 재검증 연결, ⑧ 시뮬레이터 엄밀성(`>= 1.25`, `preBoardMarkerColor` 반례, `W`/`K` 인덱스 순환, `paper-ruled`/`nine-slice` 계산, 8프로파일 크롭 범위 명시) 전수 수정 및 재실행 통과. *(Claude 한도 해제 `12. 2. 19:00` 이후 추가 확인 가능)*
