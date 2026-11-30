# PRD: 11종 칠판 템플릿 고도화 · 멀티규격 스마트 렌더링 · 자동 색상 선택

- 작성일: 2026-12-01
- 브랜치 기준: `feat/foundation` (`4c5ea1c` 이후)
- 상태: **v2 보완 강화 완료** (클로드 토큰 한도 소진으로 Codex `deep` 교차 검수 14건 전수 반영; 클로드 한도 해제 `12. 2. 19:00` 이후 최종 확인 가능)
- 관련 파일:
  - Rust 도메인/앱: `crates/ink-domain/src/settings.rs`, `crates/ink-domain/src/shortcuts.rs`, `crates/ink-app/src/draw.rs`, `crates/ink-app/src/state.rs`
  - 클라이언트 계약/가짜 어댑터: `packages/ink-client/src/index.js`, `packages/ink-client/src/fake.js`, `packages/ink-client/src/fake.test.js`
  - 프런트엔드 코어: `packages/ink-ui/src/lib/ink/boardTemplates.js` *(신규)*, `packages/ink-ui/src/lib/ink/boardContrast.js` *(신규)*, `packages/ink-ui/src/lib/ink/boardSurface.js` *(신규)*, `packages/ink-ui/src/lib/ink/canvasRender.js`, `packages/ink-ui/src/lib/ink/inkEngine.js`, `packages/ink-ui/src/lib/ink/drawKeys.js`
  - UI/모델: `packages/ink-ui/src/lib/models/drawToolbar.js`, `packages/ink-ui/src/lib/models/drawUi.js`, `packages/ink-ui/src/lib/models/palette.js`, `packages/ink-ui/src/lib/models/settingsMeta.js`, `packages/ink-ui/src/lib/models/settingsSearch.js`, `packages/ink-ui/src/lib/models/cheatSheet.js`
  - Svelte 컴포넌트/화면: `packages/ink-ui/src/lib/components/DrawCanvas.svelte`, `packages/ink-ui/src/lib/components/DrawToolbar.svelte`, `packages/ink-ui/src/lib/components/BoardPickerPanel.svelte` *(신규)*, `packages/ink-ui/src/lib/components/Island.svelte`, `packages/ink-ui/src/lib/screens/DrawOverlay.svelte`, `packages/ink-ui/src/lib/screens/DrawZoomPage.svelte`
  - 단축키/번역/에셋: `docs/shortcuts/shortcut-picker.html`, `docs/shortcuts/catalog-v1.json`, `docs/shortcuts/catalog-en-v1.json`, `docs/shortcuts/defaults-v1.json`, `packages/ink-ui/src/lib/i18n/areas/*.json`, `packages/ink-ui/src/lib/assets/boards/*` *(신규)*

---

## 1. 배경 및 현재 로직 진단

현재 `screen-ink`의 칠판(`Alt+3`) 및 판서 중 칠판 전환(`W`·`K`) 기능은 아래와 같은 구조적 한계를 가진다.

1. **단색 2종 하드코딩과 밋밋한 시인성**
   - `canvasRender.js`의 `BOARD_COLORS`가 `{ white: '#FFFFFF', black: '#121212' }` 단색 `fillRect`만 수행해, 눈부신 순백 화면과 단조로운 단색 배경 외에 실물 칠판·노트·청사진 질감을 제공하지 못한다.
   - `resolveInkColor()`와 `applyAlpha()`가 `background === 'black'` 1건만 분기하고 있어, 초록 칠판이나 딥 블루프린트 등 어두운 계열 배경 확장 시 검정(`K`) 펜 반전 및 형광펜 대비 보정이 동작하지 않는다.
2. **화면 비율·해상도·DPI 변화에 취약한 정적 배경 이미지 한계**
   - 16:9 단일 래스터 이미지를 `cover` 크롭하면 21:9·32:9 울트라와이드에서는 상하 테두리(원목/실버 프레임·보더)가 잘리고, 4:3·16:10·세로 모니터(9:16)에서는 좌우가 잘린다.
   - 단순 비트맵 확대는 4K·5K 모니터나 줌(`1.0×~8.0×`) 상태에서 도트·모눈·줄·테두리가 흐려지는 품질 저하를 일으킨다.
3. **설정 기본값 부재, Rust-JS 첫 프레임 불일치, 비대화형 미리보기**
   - `settings.rs`에 기본 칠판 템플릿 키가 없고 `DrawSession`(`state.rs`)에도 초기 템플릿/자동색 정보가 실리지 않아, JS가 비동기 `getState()`를 받기 전에 흰색 기본 보드로 먼저 그려졌다가 뒤늦게 바뀌는 경합 위험이 있다.
   - `DrawZoomPage.svelte`의 `.ink-board-previews`가 `pointer-events: none` 비대화형 프리뷰에 그쳐 설정창에서 기본 보드를 고르거나 즉시 확인할 수 없다.
4. **인보드 전환 유틸리티 부재 및 색상 상태 오염 위험**
   - `drawToolbar.js`의 `resolveBoardToggleAction()`이 2상태 토글만 지원해 다종 보드 탐색·즉시 전환·기본값 고정이 불가능하다.
   - 현재 `inkEngine.js`의 `setColor()`는 `this.editing`과 `this.selection` 항목까지 직접 변경하고 `setAttr` Undo 명령을 쌓으므로, 자동 색상 로직이 `setColor()`를 호출하면 **기존 필기 색 오염 및 Undo 스택 2단계 분리(`[setBg, setAttr]`) 결함**이 발생한다.

---

## 2. 확정 11종 칠판 카탈로그 및 네이밍

확정된 11종 시안을 담백하고 직관적인 이름으로 정의한다. UI 표시명은 과장된 수식어를 배제하고 재질과 패턴이 바로 드러나도록 정한다.

| # | 원 시안 | ID (`templateId`) | 그룹 | 한국어 이름 | 영문 이름 | 톤(`tone`) | 렌더링 전략 |
|---|---|---|---|---|---|---|---|
| 1 | `1-B` | `white-dot` *(기본)* | 화이트보드 | 도트 화이트보드 | Dot Whiteboard | `light` | `vector-over-material` |
| 2 | `1-D` | `white-frame` | 화이트보드 | 실버 화이트보드 | Framed Whiteboard | `light` | `nine-slice-frame` |
| 3 | `2-B` | `green-chalk` | 초록 칠판 | 초록 칠판 | Green Chalkboard | `dark` | `aspect-bucket-master` |
| 4 | `2-D` | `green-wood` | 초록 칠판 | 원목 초록 칠판 | Wood-Frame Chalkboard | `dark` | `nine-slice-frame` |
| 5 | `3-B` | `black-slate` | 검정 보드 | 블랙 슬레이트 | Slate Blackboard | `dark` | `aspect-bucket-master` |
| 6 | `3-C` | `black-dot` | 검정 보드 | 다크 도트 보드 | Dark Dot Board | `dark` | `vector-over-material` |
| 7 | `4-A` | `paper-dot` | 노트 | 아이보리 도트 | Ivory Dot Paper | `light` | `vector-over-material` |
| 8 | `4-B` | `paper-grid` | 노트 | 모눈 노트 | Grid Paper | `light` | `vector-over-material` |
| 9 | `4-C` | `paper-ruled` | 노트 | 줄 노트 | Ruled Paper | `light` | `vector-over-material` |
| 10 | `5-C` | `blue-dot` | 블루프린트 | 네이비 도트 | Navy Dot Blueprint | `dark` | `vector-over-material` |
| 11 | `5-D` | `blue-grid` | 블루프린트 | 청사진 모눈 | Petrol Grid Blueprint | `dark` | `vector-over-material` |

### 하위 호환 Alias 및 `KeptInk` 복원 정책
- `normalizeBoardId(id)` 순수 함수로 레거시 ID를 정규화한다:
  - `'white'` → `'white-dot'`, `'black'` → `'black-slate'`, `'frame'` → `'frame'`, 알 수 없는 값 → `'white-dot'`.
- **`createInkDocument()` 및 `restoreKept()` 전수 정규화**: 문서 루트의 `doc.background`뿐 아니라 `doc.pages[].background` **모든 페이지**에 `normalizeBoardId()`를 적용해 구버전 `keptInk` JSON을 열어도 즉시 신규 템플릿으로 승격된다.
- **칠판(`mode === 'board'`) ↔ 판서(`mode === 'draw'`) 교차 복원 규칙**:
  - `Alt+3` 칠판 진입 시 Rust는 정지 화면을 캡처하지 않으므로(`frameUrl` 없음), 칠판 세션에서 `restoreKept()`가 `'frame'` 페이지를 만나면 `'frame'`을 유지하지 않고 **현재 세션의 기본 칠판(`this.doc.background`)**으로 자동 치환해 회색 플레이스홀더 화면이 뜨는 결함을 차단한다.
  - 반대로 `Alt+1` 판서 세션에서 칠판 `keptInk`를 복원할 때는 `'frame'`이 아닌 페이지의 칠판 템플릿을 그대로 허용한다(판서 중에도 칠판 배경 사용 가능).
- **보관(`draw.keep`) 정책**: 기존과 동일하게 `ink_items(&document) > 0`인(실제 필기/도형/텍스트 항목이 1개 이상 있는) 세션만 보관한다. 아무것도 그리지 않고 배경만 전환한 빈 칠판은 보관 대상에서 제외한다(다음에 `Alt+3`을 열면 `board.defaultTemplate`로 깨끗하게 시작).

---

## 3. 화면·해상도별 완벽 규격 및 무열화 3-전략 하이브리드 렌더러

에셋의 구조에 따라 **3가지 렌더링 전략으로 분리**하고, 모니터의 `(docSize, physSize, scale, dprX, dprY, view)`를 읽어 규격에 맞게 합성하는 **`BoardSurfaceEngine`**(`boardSurface.js`)을 도입한다.

### 3.1 지원 규격 매트릭스
- **화면 비율**: `4:3` (1600×1200), `5:4` (1280×1024), `16:10` (1920×1200·2560×1600·3024×1964), `16:9` (1920×1080·2560×1440·3840×2160), `21:9` (3440×1440), `32:9` (5120×1440), 세로 회전 `9:16`·`10:16` (1080×1920·1440×2560)
- **DPI / 배율**: Windows `100%`~`250%` (분수 DPI `1.25`, `1.5`, `1.75` 포함), macOS Retina `2.0`
- **멀티모니터 & 줌**: 모니터별 독립 캐시 키, `1.0×`~`8.0×` 확대·패닝 시 벡터 오버레이 실시간 재스냅.

### 3.2 좌표 변환 및 물리 픽셀 스냅 수식 (분수 DPI 무오차)
실제 `DrawCanvas.svelte` / `canvasRender.js`의 문서→장치 픽셀 변환은 축별 실측 배율(`dprX = canvasW / cssW`, `dprY = canvasH / cssH`)을 따른다:

```
X_dev = dprX * (view.s * x_doc + view.tx)
Y_dev = dprY * (view.s * y_doc + view.ty)
```

- **이중 배율 적용 방지**: 1물리픽셀 선(모눈·줄·블루프린트 보더)은 문서 좌표 컨텍스트에서 그리지 않고 **단위 행렬(`setTransform(1, 0, 0, 1, 0, 0)`)의 장치 좌표에서 직접** 그린다:
  - 수직선 x: `x_dev = Math.round(dprX * (view.s * x_doc + view.tx)) + 0.5`
  - 수평선 y: `y_dev = Math.round(dprY * (view.s * y_doc + view.ty)) + 0.5`
  - `ctx.lineWidth = 1` (장치 1px 고정, 분수 DPI 125%·150%에서도 굵기 들쭉날쭉 현상 0%).
- **타일 위상 고정**: 텍스처 타일링(`createPattern`)을 쓸 때는 **재질 전용 베이스 레이어(패턴 없음)**에만 적용하고, 줌 시 타일 원점도 `translate(dprX * view.tx, dprY * view.ty)`로 문서 원점에 위상을 고정해 패닝 중 타일 경계 흔들림이나 인접 타일 사이 1px 틈새가 생기지 않게 한다.

### 3.3 전략 A: `vector-over-material` (7종 — 정밀 패턴·질감 분리형)
대상: `white-dot`, `black-dot`, `paper-dot`, `paper-grid`, `paper-ruled`, `blue-dot`, `blue-grid`

1. **재질 베이스 레이어 (`MaterialBaseCache` — 패턴 미포함)**
   - 원 시안에서 색감과 초미세 입자감을 추출한 **512×512 @2x Seamless WebP(Q92)** 타일을 물리 픽셀 1:1(`texel = 1px`)로 반복 타일링하고, 종횡비 적응형 타원 방사 비네팅(`rx = w * 0.68, ry = h * 0.68`)을 합성한다.
   - **재질 전용 캐시 vs 패턴 포함 캐시 분리**:
     - `view.s === 1` 정배율: 재질 + 벡터 패턴을 합친 `1×` 완성 버퍼를 캐시해 매 프레임 재드로잉 비용을 `0`으로 유지한다.
     - `view.s > 1` 확대·패닝 시: `1×` 완성 버퍼를 늘려 쓰지 않고(패턴 이중 겹침·흐림 원천 차단), **재질 전용(패턴 없는) 베이스**를 그리거나 비네팅 재합성한 뒤, 현재 `view` 변환에 맞춰 **벡터 패턴을 장치 좌표로 1회 실시간 재스냅**해 그린다.
2. **종횡비·해상도 적응형 벡터 패턴 규격**
   - **도트 (`white-dot`, `black-dot`, `paper-dot`, `blue-dot`)**: 문서 좌표 `step = 28` CSS px 정방 격자. `(docW / 2, docH / 2)` 중심 대칭 배치, 외곽 안전 여백 `margin >= 16` CSS px로 가장자리 잘린 점 0개. `blue-dot`은 외곽 헤어라인 보더를 `inset = clamp(Math.round(Math.min(docW, docH) * 0.014), 10, 18)` CSS px 위치에 장치 1px 스냅 사각형으로 배치한다.
   - **모눈 (`paper-grid`, `blue-grid`)**: 문서 좌표 `minor = 24` CSS px, `major = 120` CSS px (5×5 블록) 1:1 정사각 격자, 중심 대칭 오프셋 + 장치 1px 스냅.
   - **줄 노트 (`paper-ruled`)**: `marginX = clamp(Math.round(docW * 0.045), 36, 96)` CSS px, `marginY = clamp(Math.round(docH * 0.065), 48, 96)` CSS px. 기본 줄간 `36` CSS px 기준으로 상하 안전 여백 내 **정수 줄 수**만 균등 배치한다.

### 3.4 전략 B: `nine-slice-frame` (2종 — 실물 테두리형)
대상: `white-frame`, `green-wood`

1. **9-Slice 아틀라스 구조**: 4K 마스터에서 4개 코너(45° 마이터 조인트) + 4개 에지 타일을 **공유 절단 좌표 `slicePx`**(마스터 프레임 실제 폭과 1px 오차 없이 일치하는 정수 픽셀 경계)로 잘라 WebP(Q95)로 저장하고, 내부 필기면은 Seamless 재질 타일 + 내측 4px 미세 음영으로 채운다.
2. **스마트 두께 & 줌/내보내기 기준**:
   - 논리 프레임 두께 `t = clamp(Math.round(Math.min(docW, docH) * 0.016), 12, 24)` CSS px.
   - 코너는 `t × t` 정사각형, 에지는 `t` 두께 고정 + 직선 방향 타일링(`repeat`)으로 4:3·21:9·32:9·9:16 모두 테두리 찌그러짐 0%.
   - **문서 경계 고정(줌/출력 기대 기준)**: 프레임은 문서 전체 외곽(`0..docW, 0..docH`)에 속한다.
     - `1×` 전체 화면 및 `renderDocument()` 내보내기: 네 변 프레임과 4개 마이터 코너가 모두 정확히 보인다.
     - `8×` 확대·중앙 패닝: 문서 외곽에 있는 프레임은 뷰포트 밖에 위치하는 것이 정상 동작이며, 문서 모서리·가장자리로 패닝했을 때 해당 변/코너 프레임이 `t * view.s` 폭으로 선명하게 노출된다.

### 3.5 전략 C: `aspect-bucket-master` (2종 — 대형 유기 질감형)
대상: `green-chalk`, `black-slate`

1. **종횡비 전용 네이티브 마스터 3버킷 (크롭률 상한 통제)**:
   - 초크 워시(`green-chalk`)와 천연 점판암(`black-slate`)의 유기적 비반복 질감을 보존하되 과도한 크롭을 막기 위해 버킷 경계와 허용 크롭률을 엄격히 둔다:
     - `standard` (**2560×1440**, 16:9): `1.1 <= aspect < 2.0` (`4:3`, `5:4`, `16:10`, `16:9` — 5:4 폭 크롭 29.7%, 안전 영역 중앙 70% 내 균일 톤 유지로 구도 손실 0)
     - `wide` (**3440×1440**, 21:9): `2.0 <= aspect < 2.9` (`21:9` 무크롭)
     - `superwide` 또는 **심리스 가로 확장**: `aspect >= 2.9` (`32:9` 등 5120×1440)에서는 `wide`를 높이 32.8% 크롭해 쓰지 않고, **중앙 마스터(3440×1440) 좌우에 미러-블렌드된 Seamless 사이드 확장(5120×1440 대응)** 또는 `5120×1440`용 저주파 비네팅+그레인 합성을 적용해 **모든 비율에서 세로·가로 크롭률 ≤ 30% 및 구도 왜곡 0%**를 보장한다.
     - `portrait` (**1440×2560**, 9:16): `aspect < 1.1` (세로 회전 모니터 전용)
2. **4K/5K 및 8× 확대 시 디테일 보강**:
   - 물리 해상도가 마스터보다 크거나 `view.s > 1`일 때, 공용 **256×256 @1:1 물리 밀도 고주파 슬레이트 마이크로 그레인 타일**(`soft-light`, α `0.14`)을 합성해 확대 시에도 뭉개짐을 방지한다. (검증 시 마스터 원본 디테일 보존과 그레인 합성 품질을 분리 판정한다.)

---

## 4. 성능 · 메모리 · 번들 · 비동기 내보내기 최적화

### 4.1 배포 번들 및 메모리 상한
- **배포 파일 전체 합계 ≤ 2.0 MB**: 전략 A 타일(7종) + 전략 B 아틀라스·내부타일(2종) + 전략 C 버킷 마스터(6장) + 공용 그레인(1장) + 설정/피커 썸네일(11장) **모두 합산해 2.0 MB 이하**로 빌드 시 검사(`scripts/check-board-assets.mjs`)한다.
- **초기 부팅 영향 0ms**: 동적 `import()`로 칠판 진입 또는 설정 `그리기·확대` 탭 오픈 시에만 에셋 로더를 적재한다.
- **캐시 바이트 상한 & `ImageBitmap` 해제**:
  - `BoardSurfaceCache`는 5K(`5120×2880` RGBA = **56.25 MiB/장**)를 고려해 **총 바이트 상한 `≤ 96 MiB` (최대 2장, 5K 기준은 1장만 캐시하고 재질 타일/즉시 렌더 폴백)**로 관리한다.
  - LRU 퇴출 및 `DrawCanvas` 언마운트 시 오프스크린 캔버스(`canvas.width = 0; canvas.height = 0`)와 미사용 `ImageBitmap.close()`를 즉시 호출한다.

### 4.2 첫 페인트 3단계 계측 & 에셋 재도장 트리거
- 현행 `shouldEmitDrawFirstPaint()`는 단색 `fallbackHex`만 칠해도 완료 신호를 내므로, 성능을 정직하게 3구간으로 분리 계측한다:
  1. **폴백 첫 표시 (`drawReady`)**: `< 16 ms` (`fallbackHex` 즉시 도장으로 대기 시간 0)
  2. **완성 템플릿 표시 (`boardAssetReady`)**: `createImageBitmap` 완료 후 `bgReadyVersion` 상태 리비전을 올려 `DrawCanvas.paint()`가 `bgChanged` 조건을 우회하고 `bgEl`을 즉시 재도장(`drawn.assetRev !== assetRev`).
  3. **8× 패닝 프레임 시간**: 60fps 예산(`≤ 16.6 ms/frame`) 이내.

### 4.3 내보내기(`Ctrl+C` · `Ctrl+S`) 비동기 경합·순서 역전 방지 계약
`exportImage()`가 `ensureBoardAssetsLoaded(bg)`를 `await`하는 동안 사용자가 보드를 바꾸거나 `Ctrl+C`를 연타하거나 `Esc`로 닫을 수 있으므로 다음 계약을 강제한다:
1. **호출 시점 스냅샷 + 단조 순번**: `Ctrl+C`/`Ctrl+S` 입력 즉시 `const snapDoc = engine.exportDocument(); const seq = ++localExportSeq;`로 그 순간의 문서·활성 페이지·배경을 고정한다.
2. **최신 복사 우선(순서 역전 차단)**: 에셋 디코딩 완료 후 `action === 'copy'`이고 `seq < latestLocalCopySeq`이면 늦게 끝난 이전 복사를 즉시 폐기한다(`drawExport` 미호출).
3. **종료 시 미완료 내보내기 플러시 (`Ctrl+C → Esc`)**: `DrawOverlay.finish()`가 즉시 `drawFinish`를 쏘기 전에 진행 중인 `pendingExports`(`Promise.allSettled`)가 최대 400ms 이내에 완료될 수 있도록 대기하거나, Rust `begin_draw_export` / `complete_draw_export_copy` 규약에 따라 **오버레이가 이미 시작 스냅샷을 가지고 내보내기 요청을 완수할 수 있게** 동기화한다(기존 `draw.rs:1038`의 "닫혀도 이미 시작한 복사·저장 완수" 정책과 정합성 확보).
4. **화면·출력 합성 일관성**: 비교 기준은 **동일 페이지의 `1×` 전체 문서(`doc.physSize`)**다. `renderDocument()`와 `DrawCanvas`의 `applyAlpha()` 합성 방식을 통일해, 라이트/다크 톤 모두에서 겹쳐 그린 형광펜·펜 획의 색상과 겹침 순서가 `1×` 화면과 출력 PNG 간에 일치하도록 한다.

---

## 5. 에셋별 스마트 자동 색상 선택 (`boardContrast.js`)

### 5.1 WCAG 2.1 대비 기준 분리 및 보드별 팔레트
WCAG 2.1 상대 휘도 공식 기준으로 **용도별 최소 대비 기준**을 명확히 분리한다:
- **펜 · 도형 · 입력/확정 텍스트**: 배경 대비 **`CR >= 3.0`** (소형 UI 텍스트는 **`CR >= 4.5`**)
- **선택 테두리 · 커서 링**: 배경 대비 **`CR >= 3.0`**
- **형광펜 (`marker`)**: 형광펜은 배경 위에 반투명 하이라이트로 깔고 **그 위에 있는 주 텍스트/획(`K` 또는 `W`)이 읽혀야 하므로**, ① 배경 위에 형광펜(`alpha`) 합성 시 원 보드와의 시각적 구분(휘도차/채도)이 확실하고 ② **형광펜 합성면 위 주 잉크(`K` on Light / `W` on Dark) 대비율 `CR >= 4.5`**을 만족하는 색을 권장 형광펜으로 지정한다. *(기존 `Y` #F2B705가 라이트 배경 위 1.71:1이라 펜/도형 색으로 쓰면 안 되는 이유를 반영해, 밝은 보드의 펜/도형 추천 팔레트에서는 저대비 `Y`·`O`(2.64:1)를 제외한다.)*

| 보드 ID | 배경 대표색 | 톤 | 기본 자동 펜 (`CR`) | 형광펜 기본 (위 주잉크 대비) | 추천 고대비 5색 (`CR >= 3.0` 검증) | 선택 강조색 |
|---|---|---|---|---|---|---|
| `white-dot` | `#F7F8FA` | Light | `K` (`16.4:1`) | `Y` (위 `K` ≥ `11:1`) | `K, NV, BR, R, B` | `#D97706` |
| `white-frame` | `#F6F7F9` | Light | `K` (`16.2:1`) | `Y` (위 `K` ≥ `11:1`) | `K, NV, BR, R, B` | `#D97706` |
| `paper-dot` | `#F7F3EA` | Light | `K` (`15.8:1`) | `Y` (위 `K` ≥ `10:1`) | `K, NV, BR, R, B` | `#D97706` |
| `paper-grid` | `#F5F1E8` | Light | `K` (`15.4:1`) | `Y` (위 `K` ≥ `10:1`) | `K, NV, BR, R, B` | `#D97706` |
| `paper-ruled` | `#F8F4EC` | Light | `K` (`16.0:1`) | `Y` (위 `K` ≥ `11:1`) | `K, NV, BR, R, B` | `#D97706` |
| `green-chalk` | `#1C3C31` | Dark | `W` (`12.2:1`) | `LY` (위 `W` / 원 배경 구분, 또는 `O`) | `W, LY, Y, SB, O` | `#FF9F0A` |
| `green-wood` | `#1B392E` | Dark | `W` (`12.7:1`) | `LY` | `W, LY, Y, SB, O` | `#FF9F0A` |
| `black-slate` | `#16181C` | Dark | `W` (`17.8:1`) | `Y` | `W, Y, O, SB, LY` | `#FF9F0A` |
| `black-dot` | `#131519` | Dark | `W` (`18.4:1`) | `Y` | `W, SB, O, LY, R` | `#FF9F0A` |
| `blue-dot` | `#162235` | Dark | `W` (`15.6:1`) | `Y` | `W, O, Y, SB, LY` | `#FF9F0A` |
| `blue-grid` | `#12262E` | Dark | `W` (`15.2:1`) | `Y` | `W, O, LY, SB, PK` | `#FF9F0A` |

*(수치 근거: `white-dot` #F7F8FA 대비 `K` #1A1A1A ≈ 16.4:1, `NV` #1E3A8A ≈ 9.2:1, `BR` #92400E ≈ 6.5:1, `B` #2F6FED ≈ 4.1:1, `R` #E5484D ≈ 3.6:1 — 모두 3.0:1 이상 확보. `green-chalk` #1C3C31 대비 `W` ≈ 12.2:1, `LY` ≈ 10.6:1, `Y` ≈ 7.2:1, `SB` ≈ 7.3:1, `O` ≈ 4.3:1.)*

### 5.2 상태 분리형 자동 색상 기계 (`InkEngine` — 기존 항목 비오염)
**절대 원칙**: 자동 색상 선택은 **"다음 획에 쓸 색(`activeColor`)"**만 결정하며, **`this.setColor()`를 호출해 선택 항목이나 편집 중인 기존 텍스트 항목을 바꾸거나 `setAttr` Undo 명령을 생성하지 않는다.**

- **상태 필드 4개 분리**:
  1. `userPenColor`: 사용자가 직접 고른 펜/도형/텍스트 원색 (없으면 `null`)
  2. `userMarkerColor`: 사용자가 직접 고른 형광펜 원색 (없으면 `null`)
  3. `preBoardPenColor` / `preBoardMarkerColor`: `frame`에서 처음 칠판으로 나갈 때 **단 1회** 스냅샷 저장 (`frame` 복귀 시 이 값으로 복원; 칠판끼리 이동할 때는 덮어쓰지 않음)
  4. `effectiveColor` (파생 계산): `computeEffectiveColor(background, tool, state, autoInkColor)`가 매 전환 완료 시 계산.

- **상태 전이 규칙**:
  1. **칠판 진입 (`Alt+3`, `board === true`)**:
     - `autoInkColor === true`: `userPenColor = null`로 시작 → 보드 `recommendedColor`(라이트 `K`, 다크 `W`)를 `effectiveColor`로 사용. (`draw.color` 영구 설정에는 쓰지 않음)
     - `autoInkColor === false`: `draw.color` 그대로 유지.
  2. **배경/페이지/이력 전환 (`setBackground`, `toggleBackground`, `gotoPage`, `addPage`, `undo`, `redo`, `restoreKept`)**:
     - 모든 전환이 끝난 뒤 공통 훅 `syncActiveInkColor()`를 1회 실행한다.
     - **`setBg` Undo 불변식**: `setBackground()`는 오직 **`{ type: 'setBg', ... }` 1건만** Undo 스택에 쌓는다. `Ctrl+Z` 한 번이면 배경과 파생 표시색(`effectiveColor`)이 함께 원래대로 돌아간다.
     - `autoInkColor === true`:
       - 현재 도구(`marker` vs `pen/shape/text`)의 `user*Color`가 `null`이면 새 배경의 권장색으로 자동 추적.
       - 사용자가 직접 고른 색이 있을 때, 새 배경 대비 `CR < 3.0` (형광펜은 주 잉크 대비/시인성 기준 미달 또는 `K`/`W`)이면 일시적 표시색만 권장색으로 대체하고 상단 섬에 1.8초 안내(`"배경에 맞춰 흰색 펜으로 바꿨어요"`)를 띄운다. (`user*Color` 원본은 보존하므로 다시 어울리는 보드나 `frame`으로 돌아오면 원래 고른 색이 복구된다!)
     - `autoInkColor === false`: 사용자 색 그대로 유지(자동 치환 없음), 단 5.3절의 비파괴 렌더 타임 최소 안전장치만 적용.
  3. **도구 전환 (`setTool`)**:
     - `marker`로 전환 시 `userMarkerColor`가 없거나 `K`/`W`·부적합 색이면 보드의 `recommendedMarkerColor` 사용. 다시 `pen`/`shape`/`text`로 돌아오면 펜 원색/권장색 사용.
  4. **기존 텍스트 편집 (`editing`)**:
     - 기존 텍스트(`editing.id != null`)를 수정하는 도중 배경이 바뀌면, **DOM 입력창 미리보기 색(`textBox.color`)만 `resolveInkColor()`로 보이게 처리**하고 `editing.color` 원본은 건드리지 않는다. 따라서 글자 내용 수정 없이 끝내도 원치 않는 `setAttr`/색상 변질이 저장되지 않는다.
  5. **보드에서 사용자가 직접 색을 고른 경우 설정 저장 정책**:
     - 일반 화면(`frame`) 판서에서 바꾼 색만 `draw.color`에 저장하고, 칠판 모드(`mode === 'board'` 또는 `background !== 'frame'`)에서 고른 색은 **세션 내 `userPenColor`에만 반영하고 `draw.color` 영구 설정은 덮어쓰지 않는다**(칠판용 흰색 선택이 일반 화면 판서 기본색을 망가뜨리지 않도록 분리).

### 5.3 기존 필기 항목 비파괴 렌더 타임 보정 (`resolveInkColor`)
- 저장된 `item.color`는 변경하지 않고 그리기 시점에만 최소 침습 보정:
  - `background === 'frame'`: 기존과 100% 동일(무변환).
  - `tone === 'dark'` 보드: `K` → `#FFFFFF`, `CR < 2.8`인 암색(`NV`, `BR` 등)은 밝은 톤(`#93C5FD`, `#FDBA74` 등)으로 자동 리프트.
  - `tone === 'light'` 보드: `W` → `#1A1A1A`, 펜/도형/텍스트에서 `CR < 2.8`인 극단적 저대비 명색(`LY`, `SB`, `Y` 중 `CR < 2.8`)은 보정 팔레트(예: `LY`/`Y` → `#B45309`, `SB` → `#0369A1`)로 가독성 보정. *(단, 반투명 `marker`의 `Y`/`LY`/`SB`는 하이라이트 본연의 색상을 위해 원색 유지.)*
- **도형 제안 고스트(`ghostOf`) 분리**: `inkEngine.js:560`의 `ghostOf`는 `opacity: 0.55`를 쓰더라도 `marker`가 아니므로, `applyAlpha()`에서 `item.tool === 'marker'`와 `item.id === 'ghost'`(또는 `isGhost: true`)를 명확히 분리해 형광펜 `multiply` 합성으로 오인되지 않게 한다.

### 5.4 누락 0% 전수 적용 & 상단 섬 IPC 계약 확장 (12개 지점)
1. `canvasRender.js`: `drawStroke`(펜), `drawStroke`+`applyAlpha`(형광펜 — 다크 3종 `alpha=0.45, source-over`, 라이트 2종 `alpha=0.38`, 화면/내보내기 합성 통일), `drawShape`, `ghostOf`, `drawText`, `drawSelection`/`drawMarquee`(라이트 `#D97706` / 다크 `#FF9F0A`), `renderDocument`.
2. `DrawCanvas.svelte` & `drawUi.js`: `textBox.color`, `computeCursorRing`(라이트 배경 위 고대비 외곽 1px 대비 링 추가).
3. `DrawToolbar.svelte`, `DrawZoomPage.svelte`: 툴바 색 점 및 설정 라이브 미리보기.
4. **상단 섬 IPC 확장 (`drawToolbar.js` · `draw.rs` · `ink-client` · `Island.svelte`)**:
   - 기존 `drawIslandColor()`와 `Look::merge()`가 기본 8색(`R·Y·G·O·B·L·W·K`)만 허용하고 `Island.svelte`가 `var(--ink-pen-${activePenColor})`를 참조해 `LY`/`SB`/HEX가 투명해지는 문제를 해결한다.
   - `DrawIslandPatch`, `IslandEvent`, `packages/ink-client/src/index.js` 타입에 **`penHex?: string`**(선택적 CSS HEX) 필드를 추가하고, `Island.svelte`는 `penHex`가 있으면 우선 `style:background={penHex}`로 표시(경계선 필요 여부도 `isLightColor(penHex)`로 자동 판정)해 `LY`·`SB`·16색·자동 보정색 모두 상단 섬 색 점에 정확히 출력한다.

---

## 6. 설정창 · 칠판창 유틸리티성 · 접근성(A11y) 및 Rust-JS 계약

### 6.1 Rust 도메인 · 세션 · 상태 동기화
- **`crates/ink-domain/src/settings.rs`** (`SCHEMA_VERSION = 3` 유지):
  - `board.defaultTemplate`: `Rule::Choice(&["white-dot", "white-frame", "green-chalk", "green-wood", "black-slate", "black-dot", "paper-dot", "paper-grid", "paper-ruled", "blue-dot", "blue-grid"])`, 기본 `"white-dot"`.
  - `board.autoInkColor`: `Rule::Bool`, 기본 `true`.
  - `board.recentTemplates`: **전용 커스텀 검증 규칙 `Rule::BoardRecent`** (쉼표 구분 문자열: 유효 11종 ID만 허용, 중복 제거, 최대 4개 트림 — 기존 `Rule::Text(256)` 대신 구조적 무결성 보장).
  - `board.lastLightTemplate` / `board.lastDarkTemplate`: 각각 라이트 5종 / 다크 6종 `Rule::Choice`, 기본 `"white-dot"` / `"black-slate"` (밝은 보드만 4번 골라 최근 4개가 모두 라이트로 차더라도 `K` 키가 직전 다크 보드를 잃지 않도록 톤별 마지막 ID를 별도 보존).
- **`crates/ink-app/src/state.rs` (`DrawSession`) & `draw.rs`**:
  - `DrawSession`에 **`board_template: String`**, **`auto_ink_color: bool`** 필드를 추가해 Rust가 진입 순간 확정한 기본 템플릿과 자동색 설정을 웹뷰 첫 생성(`new InkEngine(...)`)부터 동기식으로 전달한다(늦은 `getState()`와 첫 캔버스 간 레이스/깜빡임 0%).
  - `Look::from_settings(s, board)`: `board == true`일 때 `board.defaultTemplate`과 `board.autoInkColor`에 맞춰 `look.background`, `look.color`, `look.pen_hex`를 초기화해 상단 섬과 웹뷰 첫 프레임이 100% 일치한다.

### 6.2 설정 화면 고도화 (`DrawZoomPage.svelte` · `settings-renewal-proposal.md` 호환)
1. **라이브 칠판 미리보기 스테이지**: 선택된 보드 썸네일 위에 자동 선택(또는 사용자 기본) 색의 펜 획·형광펜·도형·텍스트(`"Aa 가나다"`)를 실시간 표시.
2. **5그룹 11종 비주얼 라디오 카드 그리드**: 그룹 헤더 아래 `aspect-ratio: 16/9` 썸네일 카드(`role="radio"`), `560×440` 극한 소형 창에서도 `grid-template-columns: repeat(auto-fill, minmax(112px, 1fr))`로 가로 넘침 0건.
3. **`배경에 맞춰 펜 색 자동 선택` (`board.autoInkColor`) 스위치** 및 **`settingsMeta.js` · `settingsSearch.js`** 검색 키워드 등록.

### 6.3 칠판·판서 중 실시간 전환 UI (`DrawToolbar.svelte` + `BoardPickerPanel.svelte`)
1. **도구 막대 트리거**: 하단 유리 알약 막대의 칠판 버튼을 **`[현재 보드 미니 스와치 + ▾]`** 버튼으로 고도화하고 `BoardPickerPanel.svelte`를 띄운다(`ColorWidthPanel`과 상호 배타).
2. **팝오버 내부 유틸리티**:
   - (`mode === 'draw'` & 보드 상태일 때) **`[원래 화면 복귀]`** 상단 버튼
   - **최근 사용 보드 4종 퀵 칩** + **`[기본 칠판으로 고정 ★]`** 원클릭 핀 토글
   - **5그룹 11종 비주얼 카드 목록** (내부 스크롤 영역 `max-height: calc(var(--avail-h) - 헤더/푸터)`로 `560×440` 뷰포트에서도 11번째 카드까지 스크롤·선택 보장; `placeDrawColorPanel` 호출 시 가용 높이 내 동적 크기 전달)
   - (`mode === 'board'`일 때) 하단 페이지 유틸리티 스트립 `[< 이전]  1 / N  [다음 >]  [+ 새 페이지]`
3. **단축키 계약 (`shortcut-picker.html` → `catalog-v1.json`)**:
   - `docs/shortcuts/shortcut-picker.html`에 `d-board-picker` (`"칠판 고르기"`, Win/Mac 기본 `"Shift+B"`)를 추가한 뒤 **`npm run shortcuts:data`**로 `catalog-v1.json`을 재생성하고, `catalog-en-v1.json`, `defaults-v1.json`, `drawKeys.js`, `drawKeys.test.js` (`38→39`), `settings.rs` / `fake.test.js` (`66/65→67/66`)를 함께 갱신한다.
   - 기존 사용자가 `Shift+B`를 이미 점유한 경우 마이그레이션에서 새 슬롯이 빈 값(`""`)으로 남을 수 있으므로, 툴바/피커 툴팁은 항상 **실제 배정된 단축키**를 읽어 표시하고 비어 있으면 라벨만 표기한다.
   - `W` (`d-white`) · `K` (`d-black`) 동작:
     - 판서 모드(`draw`): `W` → `frame ↔ board.lastLightTemplate` 토글, `K` → `frame ↔ board.lastDarkTemplate` 토글.
     - 칠판 모드(`board`): `W` → 라이트 5종 순환, `K` → 다크 6종 순환.

### 6.4 키보드 입력 격리 · 포커스 · 접근성(A11y)
- **키 입력 우선순위 (`DrawCanvas.svelte`)**: 피커가 열려 있는 동안에는 `Tab` 억제 및 판서 수정키 가로채기를 일시 해제하고 피커 내부로 포커스를 이동시킨다(`Shift+B` 토글, `Arrow` 11종 카드 이동, `Tab` 상단/목록/페이지 버튼 이동, `Enter`/`Space` 선택 적용).
- **한글 IME & 반복 입력 가드**: `isComposing` 또는 `keyCode === 229` 조합 중에는 `Shift+B`를 무시하며, `d-board-picker`를 `NO_REPEAT`에 포함해 키를 누르고 있을 때 깜빡거리는 현상을 막는다.
- **2단계 `Esc` & 포커스 복귀**: 첫 `Esc`는 열려 있는 `BoardPickerPanel`만 닫고 트리거 버튼으로 포커스를 복귀시키며, `d-exit`(판서 종료)로는 전파하지 않는다. 두 번째 `Esc`부터 기존 `draw.esc` 정책을 따른다. 숨긴 툴바(`V` 키) 상태에서 `Shift+B`로 피커를 연 경우 팝오버만 화면 중앙 하단 안전 위치에 띄우고 닫히면 캔버스로 포커스를 돌린다.
- **시스템 환경 & i18n**: `prefers-reduced-motion`, `prefers-reduced-transparency`, `forced-colors: active` 대응 및 11종 한/영 i18n 완비.

---

## 7. 단계별 구현 로드맵

| 단계 | 범위 | 핵심 산출물 |
|---|---|---|
| **Phase 1: 에셋 파이프라인 & 순수 모델** | 11종 에셋 빌드(`scripts/build-board-assets.mjs`), `boardTemplates.js`, `boardContrast.js`, `boardSurface.js` 및 Node 테스트 | 배포 합계 ≤ 2.0 MB WebP 팩, 3-전략 렌더 엔진, WCAG 대비 테스트 |
| **Phase 2: Rust 계약 · 단축키 · 엔진** | `settings.rs`, `draw.rs`, `state.rs`, `shortcut-picker.html`→`catalog`, `ink-client`, `inkEngine.js`, `canvasRender.js` | `DrawSession` 동기 전달, 12지점 적용, `penHex` 섬 계약, 비오염 자동색 상태기계, 경합 없는 비동기 export |
| **Phase 3: 설정창 & 인보드 UI/UX** | `DrawZoomPage.svelte`, `DrawToolbar.svelte`, `BoardPickerPanel.svelte`, `DrawCanvas.svelte`, `Island.svelte`, `i18n` | 11종 설정 피커, 인보드 드롭다운·스크롤·A11y, `560×440` 반응형 |
| **Phase 4: 멀티규격·성능·회귀 검증** | 6종 비율/DPI/줌 매트릭스 검증, `1×` 화면 vs `renderDocument()` 겹침 획 비교, 성능 3구간 계측 | 단위·통합·반응형 QA 전수 통과 |

---

## 8. 검증 기준 (구현 완료 시 필수 통과)

1. `npm run shortcuts:data && npm run i18n && npm run i18n:check`: 단축키 카탈로그·i18n 누락 0건.
2. `npm test` · `npm run check` · `npm run build`: `boardTemplates`, `boardContrast`, `boardSurface`, `inkEngine`(Undo 1회 복귀·교차 복원 포함), `canvasRender`, `drawKeys`, `fake.test.js` 등 단위 테스트 및 Svelte/Vite 빌드 통과.
3. `cargo test -p ink-domain -p ink-app -p ink-platform-fake -p ink-platform-windows` & `cargo clippy --workspace --all-targets -- -D warnings`: 스키마 검증, `DrawSession`·`Look` 동기화, 경고 0건.
4. `node scripts/qa-settings-responsive.mjs`: `560×440` 포함 9개 뷰포트(ko/light, en/dark)에서 설정 피커 가로 넘침·겹침 0건 + 인보드 `560×440` 팝오버에서 11번째 카드 스크롤·선택 검증.
5. **에셋·멀티규격·성능·대비 검증**:
   - 배포 에셋 실파일 총합 `≤ 2.0 MB`, 타일 이음새 차분 `≤ 2/255`.
   - `4:3(1.0×)`, `16:10(2.0×)`, `16:9(1.25×)`, `21:9(3440×1440)`, `32:9(5120×1440)`, `9:16 세로`에서 11종 전수 무잘림 확인(`1×` 전체·`8×` 모서리·`8×` 중앙 판정 기준 분리).
   - 폴백 첫 표시 `< 16ms`, 에셋 완성 후 무누락 재도장, `8×` 패닝 프레임 시간 `≤ 16.6ms`, 캐시 상한 `≤ 96 MiB` 준수.
   - 12개 전수 지점에서 펜/도형/텍스트 `CR >= 3.0`, 형광펜 위 주 잉크 `CR >= 4.5` 통과.

---

## 9. 교차 검수 이력 및 보완 내역

- **검수 현황**:
  - **Claude (`deep`)**: 요청 ID `20261130T154041-1ad0a7` 시도 결과 3개 계정(`max`, `pro`, `dhrcjswh29 · pro`) 모두 `12. 2. 19:00`까지 토큰 한도 소진으로 깨우기 실패. (한도 해제 후 추가 검수 가능)
  - **Codex (`deep:gpt-6.2-astra/high`)**: 스레드 `20261130T154057-5ce1e3`으로 실제 코드베이스 대조 · `InkEngine` 재현 · WCAG 대비 수치 검산 수행 후 **14건 보완 사항 제시 → PRD v2에 전수 반영 완료**.
- **주요 보완 반영 요약**:
  1. `setColor()` 호출 분리 → `user*Color`/`preBoard*Color`/`effectiveColor` 상태 분리로 기존 항목 비오염 및 `setBg` Undo 1회 원자성 보장 (§5.2)
  2. `DrawSession`에 `board_template`, `auto_ink_color` 동기 전달 → 첫 프레임 Rust-JS 불일치 제거 (§6.1)
  3. `restoreKept()` 전 페이지 정규화 및 `board` 세션 내 `frame` 페이지 안전 치환 규정 (§2)
  4. `renderDocument()`와 화면 `1×` 기준 통일, `exportImage()` 스냅샷+순번+종료 플러시로 비동기 복사 경합/역전 방지 (§4.3)
  5. 분수 DPI 변환(`dprX`, `dprY`, `tx`, `ty`) 장치 좌표 1px 스냅 수식 보정 및 재질 전용 캐시 vs 패턴 캐시 분리 (§3.2, §3.3)
  6. `9-slice` 줌 기대 상태 분리 및 `32:9` 심리스 확장으로 크롭률 ≤ 30% 유지 (§3.4, §3.5)
  7. WCAG 2.1 수치 재검산에 따른 라이트 보드 추천 팔레트 교체(`Y`/`O` 제외 → `NV`/`BR`/`B`/`R`) 및 형광펜/고스트 분리 (§5.1, §5.3)
  8. `DrawIslandPatch`·`ink-client`·`Island.svelte`에 `penHex` 계약 추가 (§5.4)
  9. `shortcut-picker.html` 원본 갱신, `Rule::BoardRecent`, 톤별 마지막 ID(`lastLightTemplate`/`lastDarkTemplate`), 피커 키보드/IME/`560×440` 스크롤, 캐시 바이트 상한(`≤ 96 MiB`) 및 3구간 성능 계측 명시 (§4.1, §4.2, §6.1, §6.3, §6.4)
