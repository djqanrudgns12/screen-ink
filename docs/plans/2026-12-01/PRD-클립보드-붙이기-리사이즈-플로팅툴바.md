# 슉쇽(ShookShok) 클립보드 붙이기(`Alt+5`) 8방향 리사이즈 · 화질 보전 · 외부 비모달 플로팅 툴바 PRD (v2.0)

> 한 줄 목표: **이미지 핀에 8방향(가로·세로·대각) 비율 고정 리사이즈, `Shift` 자유 비율 늘리기, 은은한 호버 힌트, 그리고 2단계 화질 보전 파이프라인을 도입하고; 텍스트 핀에는 변(리플로우) vs 모서리(벡터 글자 크기 비례 연동) 스마트 리사이즈와, 노트 내부를 1px도 가리지 않고 노트 하단 외부에 뜨는 전용 싱글턴 비모달 팝업 창(`ink-pinbar`) 기반 Tidy 고도화 플로팅 툴바를 구축한다.**

- **문서 상태**: **정식 PRD v2.0 & 무결점 세부 구현 계획 (외부 비모달 팝업 고강도 강화본)**
- **작성일**: `2026-12-01`
- **상위 문서**: [PRD-클립보드-붙이기-크래시소거-고도화-디자인.md](./PRD-클립보드-붙이기-크래시소거-고도화-디자인.md) · [PRD-전역-화면고정-숨기기보이기.md](./PRD-전역-화면고정-숨기기보이기.md) · [PRD.md](../../PRD.md)
- **인터랙티브 시안 (v2)**: [clipboard-pin-v2/index.html](../../mockups/clipboard-pin-v2/index.html)
- **기준 코드 대조 출처**:
  - **screen-ink**: `crates/ink-domain/src/pin.rs`, `crates/ink-app/src/{capture.rs, ports.rs}`, `crates/tauri-plugin-screen-ink/src/{pins.rs, overlay.rs, chrome.rs, island_hit.rs, lib.rs}`, `crates/ink-platform-windows/src/events.rs`, `crates/ink-platform-macos/src/window.rs`, `apps/screen-ink/src/App.svelte`, `apps/screen-ink/src-tauri/capabilities/default.json`, `packages/ink-client/src/{index.js, tauri.js, fake.js}`, `packages/ink-ui/src/lib/screens/PinView.svelte`, `packages/ink-ui/src/lib/components/{FontPicker.svelte, timer/TimerResizeHandles.svelte}`, `packages/ink-ui/src/lib/models/{pin.js, pinThemes.js, palette.js, fontPicker.js}`, `packages/ink-ui/src/lib/tokens.css`, `packages/ink-ui/src/lib/i18n/areas/pin.{ko,en}.json`
  - **Tidy-Task-Local**: `D:\vibecoding\Tidy-Task-Local\src\components\{FloatingRTE.svelte, FontSizeInput.svelte, StickerWindow.svelte}`, `src\lib\editor\richTextFormat.js`, `src\lib\{fontSize.js, editorConstants.js}`, `src\lib\fonts\fontPickerClient.svelte.js`, `src\lib\windows\popupPlacement.js`

---

## 0. 사용자 확정 결정 (3대 원칙)

1. **텍스트 핀 — 권장안 A + 노트 외부 하단 비모달 팝업 창(`ink-pinbar`) 확정**
   - **노트 내부 가림 0%**: 플로팅 툴바(블록 선택 서식)와 카드 전체 스타일 바(`[Aa]`) 모두 **노트 내부 DOM이 아닌 전용 싱글턴 비모달 외부 팝업 창(`ink-pinbar`)** 으로 노트 하단 외부에 띄운다(작은 노트에서도 툴바/글꼴/팔레트가 절대 잘리거나 본문을 가리지 않음).
   - **가로·세로 변(`N·S·E·W`)** 드래그 → 노트 박스 크기 조절(줄바꿈 리플로우 + 긴 글 스크롤 열람).
   - **대각선 모서리(`NE·NW·SE·SW`)** 드래그 → 노트 크기 + 실제 `font-size` 벡터 비례 조절 (`Shift` 동반 시 글자 크기 고정 박스만 조절).
2. **텍스트 핀 — 영역별 제스처 분리 확정**
   - **상단 헤더 바**(`studio-window` 25px 바 및 6종 테마 상단 바) 드래그 = 창 이동 / 더블클릭 = 창 닫기 / 우측 `[Aa]` · `[복사]` · `[×]`.
   - **본문 영역**(`user-select: text`) 드래그 = 텍스트 블록 선택 / 더블클릭 = 단어 선택(실수로 창 닫힘 방지) / `Ctrl/Cmd+C` = 선택 구간이 있으면 선택 평문 복사, 없으면 전체 원본 복사.
3. **이미지 핀 — 8방향 비율 고정 + `Shift` 자유 비율 + 은은한 안내 문구**
   - 8방향(`N·S·E·W·NE·NW·SE·SW`) 어디를 끌어도 **기본은 원본 종횡비 고정**(찌그러짐 0%).
   - **`Shift` 키**(드래그 도중 누르고 떼는 실시간 전환 포함)로 **자유 비율 늘리기** 지원.
   - 리사이즈 테두리·모서리에 커서를 올리면 창 크기에 맞춘 **은은한 유리 알약 안내(`비율 고정 · Shift 자유 비율`)** 표시.

---

## 1. 현행 코드 정밀 감사 & Tidy Task 플로팅 툴바 대조·고도화 매트릭스

### 1.1 현행 `screen-ink` 코드 결함·제약 5건

| # | 코드 위치 | 현행 구현 및 문제점 | 개선 방향 |
|---|---|---|---|
| 1 | `crates/tauri-plugin-screen-ink/src/pins.rs:420, 690-691` | 창 생성 시 `.resizable(false)` 고정이며 `WindowEvent::Resized` 미구독. `zoom()`도 `set_size`와 `set_position`을 분리 호출해 Windows에서 N/W/NW/NE/SW 앵커 이동 시 1프레임 깜빡임 발생 가능 | 커스텀 8방향 비율 제어 IPC(`pin_resize_*`) + Windows 단일 `SetWindowPos` 원자 배치 + macOS `place_rect_logical` 단일 갱신 |
| 2 | `PinView.svelte:462-475, 655-660` | 프레임 없는 이미지는 `object-fit: fill`, 테마 프레임(`studio-window` 25px 바 + 4px 패딩 + 1px 보더)은 내부 크롬 오프셋을 비율 계산에서 분리하지 않음 | `PinChromeInsets`로 순수 이미지 슬롯에만 원본 종횡비 적용 + `Shift` 자유 비율 시 슬롯도 `object-fit: fill` 전환 |
| 3 | `PinView.svelte:543-552, 972-1025` & `pin.rs:43-52` | 텍스트 핀이 `transform: scale(zoom/100)`으로 DOM을 확대해 고배율에서 글자가 흐려지며, `TEXT_CARD_MAX_LOGICAL(480×420)` + `overflow: hidden` + 30줄 절단으로 창을 키워도 숨은 줄을 볼 수 없음 | `transform: scale()` 제거 → 실제 `fontSizePx`(10~96px) 벡터 렌더링 + 사용자 리사이즈 상한 `work*0.90` + 표시 상한 200줄/16,000자(본문 스크롤) |
| 4 | `PinView.svelte:272-287, 445, 605` | 루트 전역에 `user-select: none`, `3px` 드래그 즉시 창 이동, 전역 `ondblclick` 즉시 닫기가 걸려 본문 텍스트 선택 불가 | 텍스트 핀에 한해 헤더 바 = 창 이동/더블클릭 닫기, 본문 = `user-select: text` 블록/단어 선택으로 분리 |
| 5 | `FontPicker.svelte:11-12` (`264×320px`) & 독립 핀 창 | 핀 창은 최소 `120×44pt`~`180×72pt`까지 작아지는 독립 투명 창이므로, 툴바·글꼴·팔레트를 핀 내부 DOM에 두면 본문을 덮거나 창 경계에 잘림 | **노트 외부 싱글턴 비모달 팝업 창(`ink-pinbar`)** 으로 분리해 노트 하단 외부에 띄워 본문 가림·잘림 **0%** 달성 |

### 1.2 Tidy Task → 슉쇽(ShookShok) 9대 고도화 매트릭스

| # | 영역 | Tidy Task 원본 (`Tidy-Task-Local`) | 슉쇽(ShookShok) v2.0 고도화 설계 |
|---|---|---|---|
| **1** | **서식 데이터 모델 & 편집 엔진** | `contenteditable="true"` + `document.execCommand()` + `cleanInnerFragment` 수동 DOM `<span>` 정리 (`richTextFormat.js:335-447`) | **순수 문자 오프셋 스타일 구간 모델 (`pinRichText.js`)**: 불변 평문 + 정렬된 비중첩 `runs[]` + 선언적 Svelte `<span>` 렌더. HTML 인젝션·IME 깨짐·중첩 span 찌꺼기 **0%** + **50스텝 Undo/Redo** + **원본 평문 복사 100% 보존** |
| **2** | **혼합 상태 판정** | `readSelectionFormat()` (`richTextFormat.js:255-326`) — 선택 범위 DOM 워커 순회 | **구간 교집합 계산(`readSelectionStyle`)**: `runs[]`와 `[start, end)` 교집합만 O(K) 순회해 `isMixedFont`, `isMixedSize`, `isMixedColor`, `allBold/Italic/Underline` 즉시 산출 |
| **3** | **선택 보존 & 위치 프리징** | `rAF` 병합 + `50ms` 디바운스 + `mousedown preventDefault()` + `lockPosition(300ms)` + `GripVertical` 이동 (`FloatingRTE.svelte`) | 4가지 타이밍·포커스 가드 전부 계승 + DOM `Range` 대신 **문자 오프셋 `{ start, end }` 저장/복원**으로 리렌더·포커스 대여 후에도 선택 유지율 **100%** |
| **4** | **글자 크기 입력 & 비례 연동** | `FontSizeInput.svelte` (`inputmode="decimal"`, `↑↓` 1pt 증감, `0.5pt` 반올림, `Enter`/blur 확정, `lastApplied` 중복 방지) | 계승 + 원클릭 **`−` / `+` 스텝 버튼** + **카드 기준 크기(`cardFontPx`) × 구간 상대 배율(`sizeRatio`)** 모델(대각 리사이즈 시 강조 글자도 비례 확대) |
| **5** | **글꼴 선택 팝오버** | 별도 OS 창 `font-picker` (`fontPickerClient.svelte.js`) — 작은 창 클리핑 회피 | 제3의 OS 창을 또 띄우지 않고 **`ink-pinbar` 단일 창 내부에서 동적 높이 확장**으로 글꼴 목록·검색·호버 실시간 미리보기까지 일체형 제공 |
| **6** | **2계층 스마트 팔레트** | `editorConstants.js` 60색 일괄 그리드 + 형광펜 투명 제거 (`FloatingRTE.svelte:539-567`) | 1행 **현재 핀 테마(라이트 6종 / 다크 `obsidian-glass`) WCAG 대비 보장 추천 8색** + `[기본색]`/`[투명]`, 확장 토글(`+60색`) 시 Tidy 60색 그리드 제공 |
| **7** | **창 배치 & 혼합 DPI** | `popupPlacement.js` (`placePopup` — 모니터 작업영역 기준 4면 배치 + 목표 모니터 scale 환산) + `2-pass` 위치/크기 | `place_pin_toolbar` (Rust 도메인)로 **노트 하단(`Below`) 최우선 → `Above` → `Right` → `Left` → `BottomEdgeDocked`** 4단계 외부 배치 + 혼합 DPI 2-pass 적용 |
| **8** | **핀 특화 도구 & `[Aa]` 통합** | 링크 삽입(`<a>`) · 문단 정렬 · `StickerWindow` `tiny-overflow-bar` | 핀 목적에 맞게 **`[부분 복사]` · `[서식 지우기]`** 전면에 배치 + 헤더 `[Aa]` 클릭 시에도 **노트 본문을 밀지 않고 같은 외부 `ink-pinbar`가 `전체` 모드로 노트 하단 외부에 열림** |
| **9** | **싱글턴 외부 비모달 팝업 창** *(신규)* | `FloatingRTE`가 호스트 창 DOM 내부 `position: fixed`라 작은 창에서 본문을 가림 | **`ink-pinbar` 싱글턴 비모달 외부 팝업**: 사전 예열 + `NonactivatingPanel`/`WS_EX_NOACTIVATE` + **`island_hit` 멀티 사각형 클릭 통과** + **2트랙 포커스 대여/반납** + **9대 수명주기 자동 닫힘** |

---

## 2. Part 1 — 이미지 핀: 8방향 리사이즈 · `Shift` 자유 비율 · 은은한 안내 · 화질 보전

### 2.1 8방향 기하 & 앵커 고정 수학 (`crates/ink-domain/src/pin.rs`)

1. **데이터 모델 확장**:
   - `ResizeDir`: `N | S | E | W | NE | NW | SE | SW`
   - `PinChromeInsets`:
     - `auto` / `none`: `{ top: 0, right: 0, bottom: 0, left: 0 }`
     - `theme` (6종 갤러리 매트): `{ top: 5, right: 5, bottom: 5, left: 5 }`
     - `studio-window`: `{ top: 30, right: 5, bottom: 5, left: 5 }`
   - `PinRecord` / `PinEntry`:
     - `natural_logical: (f64, f64)` — 100% 원본 논리 크기(불변 기준).
     - `base_logical: (f64, f64)` — 현재 100% 기준 논리 크기(`Shift` 자유 비율 적용 시 종횡비 갱신).
     - `zoom: u32` — 비율 고정 시 휠/드래그 통합 배율(`10..=400`).
     - `aspect_locked: bool` — 현재 원본 비율 일치 여부(`pin_reset_size` 시 `true` 복구).

2. **앵커 고정 & 비율 계산 (`compute_pin_resize`)**:
   - 드래그 시작 시 `ResizeSession { dir, start_rect_logical, start_cursor_logical, natural_slot_logical, insets }`를 1회 스냅숏 고정(누적 오차 0%, **드래그 중 `Shift` 실시간 전환 시 튐 0%**).
   - **기본 모드 (`!shift_free`, 원본 종횡비 고정)**:
     - `E`/`W`: 가로 변만 당겨도 세로가 비율대로 연동(반대쪽 가로 변 고정, 세로는 중심 유지).
     - `N`/`S`: 세로 변만 당겨도 가로가 비율대로 연동(반대쪽 세로 변 고정, 가로는 중심 유지).
     - `NE`/`NW`/`SE`/`SW`: 반대쪽 꼭짓점 완전 고정 + `scale = max(cand_w / nat_w, cand_h / nat_h)`.
   - **`Shift` 자유 비율 모드 (`shift_free == true`)**:
     - 드래그 변/모서리만 독립 이동(반대쪽 변/꼭짓점 고정), 축별 최소 `max(36pt, nat_axis*0.10)` ~ 최대 `min(work*0.90, nat_axis*4.00)`, 극단 왜곡 방지 종횡비 배수 `0.20x ~ 5.00x`.
   - **100% 원본 자석 스냅(±5pt)**: `!shift_free` 상태에서 `|new_slot_w - natural_slot.0| <= 5.0`이면 정확히 `natural_slot`으로 스냅(`snapped_100 = true`).

3. **더블클릭 & 단축키 100% 복원**:
   - 타이머 `TimerResizeHandles.svelte`의 더블탭 가드(`340ms`, 반경 `14px`, 후속 `dblclick` 억제 `120ms`)를 계승해, 핸들 더블클릭(또는 포커스 중 `0`/`1` 키) 시 `pin_reset_size(id)`로 100% 원본 크기·비율 즉시 복원 + `"● 100% 원본"` 플래시.

### 2.2 은은한 호버 & 드래그 안내 UX 규격

| 상태 | 시각 표현 | 문구 (한국어 / English) | 표시 조건 |
|---|---|---|---|
| **리사이즈 핸들 호버** | 해당 변/모서리에 2px 반투명 액센트 가이드선(`opacity: 0.52`) + 하단 중앙 유리 알약(`--ink-pt-pill-bg/fg/border`, `backdrop-filter: blur(10px)`, `pointer-events: none`) | 폭 `>= 210px`: `비율 고정 · Shift 자유 비율` (`Locked ratio · Shift to stretch`)<br>폭 `120~209px`: `Shift: 자유 비율` (`Shift: Free ratio`) | 이미지 핀 & 창 폭 `>= 120px` & 비드래그 |
| **드래그 중 (비율 고정)** | 4모서리 미세 가이드 + 실시간 배지 | `{zoom}% · Shift 자유 비율` (`{zoom}% · Shift free`) | `!shift_free && !snapped_100` |
| **드래그 중 (100% 스냅)** | 액센트 도트 + 스냅 피드백 | `● 100% 원본` (`● 100% Original`) | `!shift_free && snapped_100` |
| **드래그 중 (`Shift` 자유)** | 점선 외곽 림(`--ink-pt-accent`) + 배지 강조 | `자유 비율 · {w} × {h}` (`Free · {w} × {h}`) | `shift_free` |

### 2.3 화질 보전 5대 엔진 규격

1. **원본 BGRA 불변성**: `[복사]`(`Ctrl/Cmd+C`)·`[저장]`(`Ctrl/Cmd+S`)은 리사이즈·자유비율·다운샘플 상태와 무관하게 언제나 원본 100% 픽셀 사용.
2. **CSS `transform: scale()` 금지 & 정수 물리 픽셀 정렬**: `<img>`는 OS 창 물리 픽셀(`round(slot_logical * scale)`)에 1:1 정렬.
3. **2단계 고화질 다운샘플링 (`< 65%` 축소 방어)**:
   - 드래그 중: 네이티브 `<img>`로 60fps 즉시 반응.
   - 드래그 종료 `120ms` 후 `dw < orig_w * 0.65 || dh < orig_h * 0.65`이면 백그라운드 스레드에서 **`ink_domain::resample::downsample_bgra_lanczos3`** (투명 PNG dark halo 방지를 위한 **premultiplied-alpha 분리형 Lanczos3**, `< 0.25x`는 Box 2× 프리필터) 생성 → `PinStore::display_cache`에 핀당 최대 1장만 보관 → `ink://localhost/pin/<id>?dw=W&dh=H&rev=R`로 교체.
4. **확대(`> 100%`) & `Shift` 자유 비율**: 확대 시 재인코딩 없이 원본 GPU 보간(`image-rendering: auto`), `Shift` 자유 비율 시 액자 슬롯도 `object-fit: fill` 전환.
5. **무깜빡임 원자 리사이즈 IPC**: OS 커서 직접 조회(`GetCursorPos` / `NSEvent::mouseLocation`) + Windows 단일 `SetWindowPos(..., SWP_NOACTIVATE | SWP_NOZORDER)` / macOS `place_rect_logical`.

---

## 3. Part 2 — 클립보드 텍스트 핀: 스마트 리사이즈 · 오프셋 엔진 · 외부 비모달 플로팅 툴바

### 3.1 스마트 리사이즈 역할 분담 (변 vs 모서리)

| 조작 | 동작 | 범위 및 공식 | 호버 은은한 힌트 |
|---|---|---|---|
| **변 (`N·S·E·W`)** | **노트 박스 리플로우** (`cardFontPx` 유지, 줄바꿈 확장/세로 스크롤) | 최소 `180 × 72pt`, 최대 `monitor.work * 0.90` | `변 드래그: 노트 크기 조절` |
| **모서리 (`NE·NW·SE·SW`)** | **노트 박스 + 실제 `font-size` (`10~96px`) 벡터 비례 연동** (`transform: scale()` 제거) | `scale = hypot(nw, nh) / hypot(sw, sh)` | `모서리: 글자 크기 연동 · Shift: 박스만` |
| **`Shift` + 모서리** | 글자 크기 고정 + 가로×세로 박스만 조절 | 변 드래그와 동일 | 배지: `박스 크기 · {w}×{h}` |
| **핸들 더블클릭** | 기본 크기 + 기준 `13px` 복원 | — | 플래시: `기본 크기 복원` |

- **긴 텍스트 열람**: 초기 `pin_fit` 상한(`480×420`)은 유지하되 사용자 리사이즈는 `work*0.90`까지 허용하고, 표시 상한은 **`200줄 / 16,000자`**(`full` 64 KiB 원본 보존)로 확장하며 본문 `overflow-y: auto` 얇은 스크롤바 제공.
- **마우스 휠**: 스크롤 가능한 본문 = 일반 스크롤 / 헤더 위·짧은 노트·`Shift+휠` = 벡터 글자 크기(`±1.5px`)+창 비례 조절 / `Ctrl/Cmd+휠` = 투명도 `20~100%`.

### 3.2 영역별 제스처 분리 계약

- **상단 슬림 헤더 바** (`24~26px`, 7종 테마 공통): 드래그 = 창 이동 / 더블클릭 = 닫기 / 우측 `[Aa]` · `[복사]` · `[×]`.
- **본문 영역**: `user-select: text`, `cursor: text`, 드래그 = 블록 선택, 더블클릭 = 단어 선택, 트리플클릭 = 줄 선택.
- **복사 분기**: 선택 구간 존재 시 선택 평문 복사(`✓ 선택 복사됨`), 선택 없을 시 전체 원본 복사(`✓ 복사됨`).

### 3.3 순수 문자 오프셋 스타일 구간 엔진 (`packages/ink-ui/src/lib/models/pinRichText.js`)

```ts
type PinCardStyle = {
  fontFamily: string;   // 'Freesentation' | 'Paperlogy' | 'IBM Plex Mono' | 시스템 글꼴
  fontWeight: number;   // 400 | 500 | 600 | 700
  fontSizePx: number;   // 10 ~ 96 (벡터 기준 크기)
  bold: boolean;
  color: string;        // '' = 테마 기본 --ink-pt-ink
};

type PinTextRun = {
  start: number; end: number;
  bold?: boolean; italic?: boolean; underline?: boolean;
  color?: string; bg?: string; fontFamily?: string; fontWeight?: number;
  sizeRatio?: number;   // cardStyle.fontSizePx 대비 배율 (대각 리사이즈 시 비례 유지)
};
```

- **불변식**: 평문 불변, `normalizeRuns()`(비중첩·정렬·인접 병합), `splitTextToSegments()` 선언적 Svelte `{#each}` 렌더(`{@html}`/`innerHTML` **0줄**), `domSelectionToOffsets` ↔ `offsetsToDomSelection` 양방향 복원, `readSelectionStyle()` 혼합 판정, `createHistoryStack(50)` Undo/Redo.

---

### 3.4 전용 싱글턴 비모달 외부 팝업 창 아키텍처 (`PIN_TOOLBAR = "ink-pinbar"`)

> **핵심 원칙**: 플로팅 툴바(`선택` 모드)와 헤더 `[Aa]` 카드 스타일 바(`전체` 모드)는 **절대 노트 창(`ink-pin-<id>`) 내부에 띄우지 않는다.** 두 기능 모두 **노트 바깥 하단에 독립적으로 떠 있는 비모달 싱글턴 팝업 창 `ink-pinbar`** 로 통합 제공하여 **노트 본문 가림 0% · 작은 노트 경계 잘림 0% · 모달 블로킹 0%** 를 보장한다.

#### 1) 창 라벨 충돌 방지 & 생성·사전 예열 (`prewarm`)
- **라벨**: `pub const PIN_TOOLBAR: &str = "ink-pinbar";` — 기존 `pins::PREFIX = "ink-pin-"`과 접두사 충돌이 0%이며, `apps/screen-ink/src-tauri/capabilities/default.json`의 `"windows"` 목록에 `"ink-pinbar"`를 추가한다.
- **뷰 라우팅**: `index.html?view=pin-toolbar` → `apps/screen-ink/src/App.svelte`에 `<PinToolbarWindow {client} />` 마운트 + 투명 배경 CSS 적용.
- **사전 예열**: 앱 부팅 1.5초 후 유휴 시점에 `visible(false)`, `focused(false)`, `focusable(false)`, `decorations(false)`, `transparent(true)`, `shadow(false)`, `always_on_top(true)`, `skip_taskbar(true)`로 1개만 미리 생성해 상주시켜 **첫 텍스트 드래그 시 0ms 지연**으로 뜬다.

#### 2) OS별 완전 비모달·비활성(Non-Activating) 팝업 보장
| OS | 생성 및 창 속성 | Z-Order 층 & 캡처 제외 | 포커스 비탈취 메커니즘 |
|---|---|---|---|
| **macOS** | `tabbing_identifier(PANEL_NOKEY_TAG)`로 태생 `TaoPanel` (`NSPanel` + `NonactivatingPanel`, `object_setClass` 0줄) | `Role::PinToolbar` → `PIN_TOOLBAR_LEVEL = PIN_LEVEL + 1 = 4` (모든 핀 `3` 위, 트레이 팝오버 `101`·오버레이·섬 아래), `ALL_SPACES`, `exclude_from_capture` (`NSWindowSharingNone`) | 기본 `focusable(false)`, 표시/숨김은 `orderFrontRegardless` / `orderOut`만 사용(앱 활성화·Space 점프 0). `<input>` 타이핑 시에만 일시 `set_focusable(true)` + `ensure_text_input()`(2벌식 한글 조합 보장) |
| **Windows** | `apply_class_b(&w, true)` (`TRANSPARENT_BG`, DWM 코너/테두리 제거) + `restore_all_transparent_windows` (`R-SYS-6`) 포함 | `HWND_TOPMOST`, `exclude_from_capture` (`WDA_EXCLUDEFROMCAPTURE`), `SetIsVisible(true)` 선활성 + `SetWindowPos(..., SWP_NOACTIVATE \| SWP_SHOWWINDOW)` | `apply_pin_toolbar_window(hwnd)`: `WS_EX_TOOLWINDOW \| WS_EX_NOACTIVATE` + 서브클래싱으로 `!focus_borrowed`일 때 **`WM_MOUSEACTIVATE` → `MA_NOACTIVATE`** 반환(WebView2 `Chrome_WidgetWin_0`의 암묵적 포커스 탈취까지 원천 차단!) |

#### 3) 노트 가림 0% — 하단 우선 4단계 외부 배치 알고리즘 (`crates/ink-domain/src/pin.rs::place_pin_toolbar`)
- **기준 앵커**: 노트 내부 텍스트가 아닌 **호스트 텍스트 핀 창의 외곽 물리 사각형(`pin_rect_phys`)** 을 기준으로 삼는다.
- **목표 모니터 & 혼합 DPI 환산**: `pin_rect_phys` 중심이 속한 모니터(없으면 최단 거리 모니터)의 `scale`로 팝업 논리 크기(`bar_w, bar_h, sub_w, sub_h`)와 투명 그림자 여백(`pad = 14pt`)을 물리 픽셀로 환산한다. Windows 모니터 경계 교차 시 **2-pass `SetWindowPos`**(이동 → 목표 모니터 DPI 확정 → 최종 크기)로 2배/반토막 크기 왜곡을 막는다.

```
[1순위: Below (노트 하단 외부)]         [2순위: Above (하단 공간 부족 시)]
┌─────────────────────────┐          ┌─────────────────────────┐
│ ● NOTE       [Aa][복사][×]│          │ [B][I][U][A][HL][복사]   │  ← gap=8pt
├─────────────────────────┤          └─────────────────────────┘
│  본문 1px도 가리지 않음    │          ┌─────────────────────────┐
└─────────────────────────┘          │ ● NOTE       [Aa][복사][×]│
         ↕ gap = 8pt                 ├─────────────────────────┤
┌─────────────────────────┐          │  하단 작업표시줄 경계 시   │
│ [글꼴][13][B][I][U][A][HL]│          └─────────────────────────┘
└─────────────────────────┘
  ↓ 서브 팝오버 열림 시 아래로 확장    [3순위: Right → Left (세로 꽉 참)]
┌─────────────────────────┐          [4순위: BottomEdgeDocked (화면 전체 시)]
│  글꼴 / 60색 팔레트       │
└─────────────────────────┘
```

- **4단계 배치 캐스케이드 (`gap = 8pt`, `edge = 8pt`, `pad = 14pt`)**:
  1. **`Below` (최우선 · 노트 하단 외부)**: `card.y = pin_rect.bottom() + gap`, 가로는 `pin_rect` 중심 정렬 후 모니터 `work` 좌우 `edge` 클램핑.
  2. **`Above` (2순위 · 노트 상단 외부)**: 하단 작업표시줄/모니터 끝까지 공간이 부족하면 `card.y = pin_rect.y - gap - card.h` (여전히 노트 가림 0%).
  3. **`Right` → `Left` (3순위 · 노트 우측/좌측 외부)**: 노트가 세로로 화면 대부분을 차지할 때 노트 옆 외부에 배치(이때는 세로로 넘치지 않도록 컴팩트 폭 우선 적용).
  4. **`BottomEdgeDocked` (4순위 · 최후 폴백)**: 노트가 화면 4면을 모두 덮을 때만 `work` 하단 끝 중앙에 도킹 + `GripVertical` 자유 이동.
- **단일 창 동적 서브 팝오버 확장 (메인 바 0px 흔들림)**:
  - 메인 바만 열렸을 때 창 크기 = `(bar_w + 2*pad) × (bar_h + 2*pad)` (기본 1줄 `~336×36pt`, 좁은/사이드 배치 2줄 컴팩트 `~206×64pt`).
  - 서브 팝오버(`font` · `size` · `color` · `bg`) 열림 시:
    - `Below` 배치: 메인 바는 창 상단(`top = pad`)에 고정하고 서브 팝오버를 **아래로** 확장(`y` 불변 → 메인 바가 1px도 움직이지 않음). 단 하단 잔여 공간 `< 130pt`이면 창 통째로 `Above`로 전환하거나 `sub_max_h = clamp(avail, 130, 260)` 적용.
    - `Above` 배치: 메인 바는 창 하단(`bottom = pad`)에 고정하고 서브 팝오버를 **위로** 확장(`bottom` 불변 → 메인 바 고정).
- **멀티 사각형 클릭 통과 (`island_hit.rs` 확장)**:
  - `island_hit.rs`의 히트 메시지 포맷을 `Body | Vec<Body>` (`#[serde(untagged)]`)로 하위 호환 확장한다.
  - `ink-pinbar`가 `[mainBarRect]` 또는 `[mainBarRect, subPopoverRect]`를 보고하면 투명 그림자 여백과 빈 모서리는 **100% OS 클릭 통과**되어 뒤쪽 노트·외부 앱 조작을 방해하지 않는다.

#### 4) `[Aa]` 전체 스타일 모드와 블록 선택 모드의 단일 팝업 통합
- **블록 선택(`Selection` 모드)**: 본문 드래그 시 `ink-pinbar` 하단 외부 오픈 → 좌측 뱃지 `선택` + 글꼴·크기(`−`/직접입력/`+`/프리셋)·`B`·`I`·`U`·2계층 글자색·형광펜·`[복사]`(부분 복사)·`[지움]`(선택 서식 초기화).
- **헤더 `[Aa]`(`Card` 모드)**: 헤더 `[Aa]` 클릭 시 같은 `ink-pinbar` 하단 외부 오픈 → 좌측 뱃지 `전체` + 카드 기본 글꼴·기준 크기(`−`/직접입력/`+`)·전체 `B`·전체 글자색·`[전체 초기화]` (노트 내부를 밀거나 가리지 않음).
- **무깜빡임 모드 전환**: `전체` 모드가 열린 상태에서 본문을 드래그하면 창을 닫지 않고 내부 콘텐츠만 즉시 `선택` 모드로 전환된다.

---

### 3.5 포커스 · 수명주기 · 양방향 동기화 상태 기계 (디버깅 여지 0 설계)

#### 1) Rust SSOT 상태 구조 (`PinToolbarStore`)
- **전역 잠금 순서 엄수**: **`Ink` → `PinStore` → `PinToolbarStore`** (역순 잠금 금지, 비-메인 스레드 OS 창 좌표 조회 금지).
- **상태 필드**:
  ```rust
  pub struct PinToolbarState {
      pub owner_pin_id: Option<u64>,
      pub session_seq: u64,        // 모든 명령·타이머·이벤트 세대 검증용 단조 증가 ID
      pub mode: ToolbarMode,       // Selection | Card
      pub side: ToolbarSide,       // Below | Above | Right | Left | Docked
      pub user_dragged: bool,      // GripVertical로 사용자가 직접 옮겼는지 여부
      pub focus_borrowed: bool,    // 입력창 타이핑 중 일시 포커스 대여 여부
      pub sub_popup: Option<String>,
      pub reattach_pending: bool,  // 핀 이동/리사이즈 중 일시 숨김 후 재부착 대기
      pub anchor_pin_rect: Option<PhysRect>,
  }
  ```

#### 2) 2트랙 포커스 상태 기계 (클릭 무탈취 + 입력창 대여/반납)

```
[평상시: focus_borrowed = false]
  • ink-pinbar: WS_EX_NOACTIVATE / NonactivatingPanel(focusable=false)
  • 버튼 클릭(B/I/U/크기±/색상/형광펜/글꼴선택/복사/지움) → ink-pin-<id> 포커스 0% 유지!

[트랙 B 진입: 크기 <input> 또는 폰트 검색 <input> pointerdown]
  1. 툴바 → pin_toolbar_set_focusable(session_seq, true)
  2. Rust: focus_borrowed = true 선기록 → set_pin_toolbar_noactivate(false) / set_focusable(true) + set_focus()
     (macOS: ink-text-focus → ensure_text_input()으로 2벌식 한글 조합 보장)
  3. 호스트 핀(ink-pin-<id>): focus_borrowed == true 이므로 Focused(false) 무시 + 선택 오프셋에 영구 하이라이트 유지

[트랙 B 종료: Enter / Esc / blur / 외부 앱 클릭]
  • Enter/Esc/blur → pin_toolbar_set_focusable(session_seq, false) → focus_borrowed = false 복구 + 호스트 핀으로 포커스 반납
  • 외부 앱 클릭 → ink-pinbar Focused(false) → 60ms 유예 후 focus_borrowed 해제 + 툴바 자동 닫기
```

#### 3) 고아 팝업(Orphan Popup) 0건 — 9대 수명주기 결정론적 규칙

| # | 발생 사건 | Rust 결정론적 처리 (`PinToolbarStore`) |
|---|---|---|
| 1 | **핀 이동 (`WindowEvent::Moved`)** | 이동 시작 즉시 `ink-pinbar` 임시 숨김 + `user_dragged = false` + `reattach_pending = true` → 이동 정지 `80ms` 디바운스 후 선택/`Aa`가 유효하면 새 위치 하단 외부에 즉시 재부착(느리게 쫓아오는 잔상 0) |
| 2 | **핀 리사이즈 (`pin_resize_start` / `end`)** | `pin_resize_start` 시 숨김 → `pin_resize_end` 시 새 `pin_rect` 기준 하단 외부에 즉시 재계산·재표시 |
| 3 | **핀 닫기 (`pin_close` / `Destroyed` / `pin_close_all`)** | `owner_pin_id == Some(id)`이면 같은 틱에 `ink-pinbar` 즉시 숨김 + `owner_pin_id = None` + `session_seq += 1` |
| 4 | **핀 숨기기 (`pinToggle` / `hide_all_pins`)** | 대상 핀이 숨김 목록에 포함되면 즉시 툴바 숨김 |
| 5 | **우클릭 메뉴 (`pin_action('menu')`)** | 네이티브 메뉴 띄우기 직전 즉시 툴바 숨김 |
| 6 | **앱 모드 전환 (`Capture` / `Draw` / `LiveZoom`)** | `Idle`/`Recording` 외 모드 진입 시 즉시 툴바 숨김 |
| 7 | **바깥 클릭 (`WindowEvent::Focused(false)`)** | `!focus_borrowed`일 때 `60ms` 유예 후 `owner_pin`·`ink-pinbar` 둘 다 포커스 없으면 닫기. 다른 핀 `B` 클릭 시 `B`의 `open`이 `session_seq`를 올려 `A`의 `60ms` 타이머 자동 무효화 |
| 8 | **디스플레이 / DPI 변경 (`DisplayChange`)** | 즉시 숨김 또는 새 `MonitorLayout` 재계산 |
| 9 | **창 닫기 (`CloseRequested`) / 앱 종료** | `ink-pinbar`의 `CloseRequested`는 `prevent_close() + hide()`로 싱글턴 보존, 앱 종료 시에만 단일 관문 파괴 |

#### 4) 3단계 `Esc` 안전 계층
- **1차 `Esc`**: 열린 서브 팝오버(`font` · `size` · `color` · `bg`)만 닫기(포커스 대여 중이었으면 호스트 핀에 반납).
- **2차 `Esc`**: `ink-pinbar` 닫기 + 텍스트 선택 해제(`Card` 모드였으면 모드 종료 — **노트 창은 닫히지 않음**).
- **3차 `Esc`**: 툴바·선택이 모두 없는 상태에서 누르면 텍스트 핀 창 닫기.

#### 5) 12대 잠재 버그·디버깅 요소 사전 차단 체크표

| # | 잠재 버그 / 위험 요소 | 사전 차단 설계 (코드 레벨 보장) |
|---|---|---|
| 1 | `pins::PREFIX("ink-pin-")`와 라벨 충돌 | `PIN_TOOLBAR = "ink-pinbar"`로 완전히 분리 + `capabilities/default.json` 명시 등록 |
| 2 | Windows WebView2 `Chrome_WidgetWin_0` 암묵적 포커스 탈취 | `WS_EX_NOACTIVATE` + 서브클래싱 `WM_MOUSEACTIVATE` → `MA_NOACTIVATE` 강제 반환 |
| 3 | 혼합 DPI(4K 200% ↔ FHD 100%) 이동 시 창 크기 2배/반토막 오차 | `place_pin_toolbar`에서 목표 모니터 `scale` 산출 + Windows 2-pass `SetWindowPos` 적용 |
| 4 | 다중 핀 빠른 전환 시 이전 핀 타이머가 새 핀 툴바를 닫는 레이스 | 모든 타이머(`60ms` blur, `80ms` reattach, `120ms` downsample)에 **`session_seq` 비교 가드** 필수 |
| 5 | 입력창 포커스 대여 순간 호스트 핀 `Focused(false)`로 툴바가 즉시 사라짐 | `pin_toolbar_set_focusable(true)`가 먼저 `focus_borrowed = true` 기록 후 포커스 전환 + 영구 하이라이트 |
| 6 | 투명 그림자 여백(`pad = 14pt`)이 뒤쪽 노트 클릭을 삼킴 | `island_hit.rs`를 `Vec<Body>` 멀티 사각형으로 확장해 실제 바/서브 팝오버 영역 외 100% 통과 |
| 7 | 호버 글꼴 미리보기 중 창 닫힘/이탈 시 임시 폰트 잔류 | `preview = null` 클린업을 `onDestroy`, `hide` 이벤트, `Esc`, 호스트 선택 변경 4곳에 모두 바인딩 |
| 8 | 절전 복귀·테마 전환 후 `ink-pinbar` 투명 배경 검은 깨짐 | `chrome::restore_all_transparent_windows` (`R-SYS-6`) 조건에 `PIN_TOOLBAR` 포함 |
| 9 | `R-LOG-1` 위반(시스템 글꼴명·선택 문장 진단 로그 유출) | 모든 IPC 에러/디버그 로그에 선택 텍스트·시스템 폰트명 기록 금지(`session_seq`, `pin_id`, `mode`만 로깅) |
| 10 | macOS 창 닫기 `KVO + object_setClass` 크래시 & 한글 2벌식 IME 미동작 | 태생 `TaoPanel(PANEL_NOKEY_TAG)` + `PIN_TOOLBAR_LEVEL = 4`, 검색 `<input>` 포커스 시 `ensure_text_input()` 호출 |
| 11 | 정지 캡처·화면 녹화 시 플로팅 툴바가 캡처에 찍힘 | macOS `NSWindowSharingNone` + Windows `WDA_EXCLUDEFROMCAPTURE`를 `ink-pinbar`에 기본 적용 |
| 12 | `Esc`로 폰트 팝오버만 닫으려다 노트 창까지 한 번에 닫힘 | 3단계 `Esc` 상태 분기(서브 팝오버 → 외부 툴바/선택 해제 → 핀 닫기) 엄격 적용 |

---

### 3.6 양방향 IPC & 이벤트 계약 상세

| 방향 | 커맨드 / 이벤트 | 페이로드 & 동작 |
|---|---|---|
| **핀 → Rust** | `pin_toolbar_open` | `{ pinId, mode: 'selection' \| 'card', selStart?, selEnd?, cardStyle, selectionStyle?, subPopup?: null }` |
| **핀 → Rust** | `pin_toolbar_sync` | `{ pinId, sessionSeq, mode, selStart?, selEnd?, cardStyle, selectionStyle? }` (선택 이동·Undo 후 툴바 UI 동기화) |
| **핀 → Rust** | `pin_toolbar_close` | `{ pinId, sessionSeq, reason }` |
| **툴바 → Rust** | `pin_toolbar_command` | `{ sessionSeq, action: 'patchSelection' \| 'toggleFlag' \| 'clearSelection' \| 'copySelection' \| 'patchCard' \| 'resetCard' \| 'previewFont' \| 'closeSelf', payload }` |
| **툴바 → Rust** | `pin_toolbar_layout` | `{ sessionSeq, barW, barH, subPopup, subW, subH, hitRects: Body[] }` → Rust가 `place_pin_toolbar` 재계산 후 창 크기/위치 원자 조정 + `island_hit` 갱신 |
| **툴바 → Rust** | `pin_toolbar_set_focusable` | `{ sessionSeq, borrow: boolean }` |
| **툴바 → Rust** | `pin_toolbar_drag_start/step/end` | `GripVertical` 자유 이동 (`user_dragged = true`, 모니터 `work` 클램프) |
| **Rust → 툴바** | `screen-ink://pin-toolbar-open` / `sync` / `hide` | 툴바 상태·배치(`side`: `below\|above\|right\|left\|docked`)·최대 서브 높이 전달 |
| **Rust → 핀** | `screen-ink://pin-toolbar-cmd` / `state` | 서식 명령 전달 및 `detached` / `closed` / `focusBorrowed` 상태 통지 |

---

## 4. 단계별 세부 구현 계획 (Phase 1 ~ Phase 6)

### 4.1 영향 파일 전체 인벤토리

| Phase | 파일 경로 | 변경 | 핵심 심볼 / 변경 내용 |
|---|---|---|---|
| **1** | `crates/ink-domain/src/pin.rs` | 수정 | `ResizeDir`, `PinChromeInsets`, `compute_pin_resize`, `snap_to_100`, `TEXT_USER_MIN_LOGICAL`, 표시 상한 200줄/16,000자, **`place_pin_toolbar`**(4단계 외부 배치+서브 확장+혼합 DPI) |
| **1** | `crates/ink-domain/src/resample.rs` | 신규 | `downsample_bgra_lanczos3` (premultiplied-alpha 분리형 Lanczos3 + `<0.25x` Box 2× 프리필터) |
| **1** | `crates/ink-domain/src/lib.rs` | 수정 | `pub mod resample;` 등록 |
| **2** | `crates/ink-platform-windows/src/events.rs` | 수정 | `cursor_pos_phys()`, `set_window_rect_atomic()`, `apply_pin_toolbar_window()`, `set_pin_toolbar_noactivate()` (`WM_MOUSEACTIVATE` 서브클래싱) |
| **2** | `crates/ink-platform-macos/src/window.rs` | 수정 | `Role::PinToolbar` (`PIN_TOOLBAR_LEVEL = 4`), `cursor_pos_logical()` |
| **2** | `crates/ink-app/src/ports.rs` | 수정 | `PinHost::apply_resize`, `PinHost::pin_rect` 등 포트 메서드 |
| **2** | `crates/ink-app/src/capture.rs` | 수정 | `PinRecord::natural_logical`, `pin_resize_commit()`, `pin_reset_size()`, `pin_copy_text_slice()`, 모드/닫기/숨김/메뉴 시 툴바 자동 닫기 훅 |
| **2** | `crates/tauri-plugin-screen-ink/src/pins.rs` | 수정 | `ResizeSession`, `DisplayCache`, `resize_start/step/end`, `reset_size`, 120ms 다운샘플 워커, `Moved` 80ms 재부착 훅 |
| **2** | `crates/tauri-plugin-screen-ink/src/pin_toolbar.rs` | 신규 | `PIN_TOOLBAR = "ink-pinbar"`, `PinToolbarStore`, 사전 예열(`prewarm`), 9대 수명주기, 60ms 포커스 유예, 2-pass DPI 배치, Grip 드래그 |
| **2** | `crates/tauri-plugin-screen-ink/src/island_hit.rs` | 수정 | `Body \| Vec<Body>` 멀티 사각형 히트 리전 하위 호환 확장 + `ink-pinbar` 등록 |
| **2** | `crates/tauri-plugin-screen-ink/src/{overlay.rs, chrome.rs, lib.rs}` | 수정 | `/pin/<id>?dw=..&dh=..&rev=..` 서빙, `restore_all_transparent_windows`에 `PIN_TOOLBAR` 추가, 신규 핀/툴바 IPC 등록 및 메뉴 직전 툴바 닫기 |
| **2** | `crates/tauri-plugin-screen-ink/permissions/default.toml` & `apps/screen-ink/src-tauri/capabilities/default.json` | 수정 | 신규 커맨드 권한 허용 + `"ink-pinbar"` capability 추가 (`cargo check -p tauri-plugin-screen-ink` 자동 생성 갱신) |
| **3** | `packages/ink-client/src/{index.js, tauri.js, fake.js, fake.test.js}` | 수정 | `pinResize*`, `pinResetSize`, `pinCopyText`, `pinToolbar*` API·이벤트 타입·fake 목업 추가 |
| **4** | `packages/ink-ui/src/lib/models/{pinResize, pinRichText, pinPalette, pinToolbarPlacement}.js` (+ `.test.js`) | 신규 | 8방향 힌트/벡터 폰트 계산, 오프셋 `runs[]` 엔진+50스텝 Undo/Redo, 7종 테마 2계층 팔레트, 4단계 외부 배치 순수 함수 |
| **5** | `apps/screen-ink/src/App.svelte` | 수정 | `view === 'pin-toolbar'` 라우트(`PinToolbarWindow`) + 투명 CSS 추가 |
| **5** | `packages/ink-ui/src/lib/screens/PinToolbarWindow.svelte` | 신규 | 싱글턴 외부 비모달 팝업 UI(`선택`/`전체` 통합, `<290px` 2줄 래핑, 서브 팝오버 위/아래 고정 확장, `island_hit` 멀티 사각형 보고) |
| **5** | `packages/ink-ui/src/lib/components/{PinResizeHandles.svelte, PinFontMiniPicker.svelte}` | 신규 | 8방향 리사이즈 핸들(340ms 더블탭 가드 + `Shift` 실시간 힌트), 적응형 글꼴 팝오버+호버 미리보기 |
| **5** | `packages/ink-ui/src/lib/screens/PinView.svelte` | 수정 | 이미지/텍스트/색상 리사이즈 통합, 제스처 분리, 오프셋 리치텍스트 렌더, 외부 툴바 IPC 연동(`focus_borrowed` 영구 하이라이트, 3단계 `Esc`), 120ms 다운샘플 URL 갱신 |
| **5** | `packages/ink-ui/src/lib/tokens.css` & `i18n/areas/{pin,plugin}.{ko,en}.json` | 수정 | `--ink-pt-sel-borrowed`·스크롤바 토큰, 리사이즈 힌트·툴바 다국어 키 + `npm run i18n` |

### 4.2 Phase 6 — 전수 자동 검증 & 실기기 체크리스트

- **자동 검증**: `npm run i18n:check`, `npm test`, `npm run check`, `npm run build`, `cargo test --workspace -- --test-threads=1`, `cargo clippy --workspace --exclude screen-ink --all-targets -- -D warnings`, `cargo check -p tauri-plugin-screen-ink`.
- **이미지 핀 실기 검증**:
  1. 8방향 드래그 시 찌그러짐·1프레임 깜빡임 0건 + 드래그 중 `Shift` 실시간 전환 확인.
  2. 100% 자석 스냅(±5pt) + 핸들 더블클릭/`0` 키 원본 복원 + 호버 은은한 힌트 확인.
  3. 45% 축소 후 `120ms` 뒤 2단계 Lanczos3 선명도 + 투명 PNG 반투명 테두리 0건 + `[복사]`/`[저장]` 원본 해상도 유지 확인.
- **텍스트 핀 & 외부 비모달 팝업 실기 검증 (10개 시나리오)**:
  1. **노트 가림 0%**: 본문 블록 선택 또는 헤더 `[Aa]` 클릭 시 `ink-pinbar`가 노트 하단 외부에 뜨며 노트 본문/헤더를 1px도 가리지 않음 확인.
  2. **하단 경계 자동 플립**: 텍스트 핀을 화면 맨 아래 작업표시줄 위로 옮긴 뒤 선택 → `Above`(노트 상단 외부)로 자동 전환 확인.
  3. **세로 최대화 대응**: 노트를 세로로 꽉 채운 상태에서 선택 → `Right`/`Left` 외부 배치 확인.
  4. **서브 팝오버 무튐 확장**: `Below`에서는 아래로, `Above`에서는 위로 글꼴/60색 팝오버가 펼쳐지며 메인 바가 1px도 움직이지 않음 확인.
  5. **투명 여백 클릭 통과**: `ink-pinbar` 주변 그림자 여백 클릭 시 뒤쪽 노트/외부 앱이 정상 클릭됨 확인.
  6. **버튼 클릭 포커스 무탈취**: `B`/`I`/`U`/색상/형광펜/글꼴 항목 클릭 시 텍스트 핀 포커스와 선택 하이라이트가 0ms 유지됨 확인.
  7. **입력창 포커스 대여 & 한글 IME**: 글자 크기 `<input>`/글꼴 검색 타이핑 중 호스트 노트에 영구 선택 하이라이트 유지 + macOS 2벌식 한글 조합 정상 + `Enter`/`Esc` 시 호스트 노트로 포커스 반납 확인.
  8. **고아 팝업 0건**: 노트 이동(`80ms` 재부착)·리사이즈·닫기·`⌥6` 숨기기·우클릭 메뉴·외부 클릭·모드 전환 시 툴바 잔존 0건 확인.
  9. **혼합 DPI(4K + FHD)**: 보조 모니터로 옮긴 텍스트 핀 선택 시 팝업 크기가 정확히 목표 모니터 배율로 2-pass 배치됨 확인.
  10. **3단계 `Esc` & 50회 무크래시**: 서브 팝오버 → 외부 툴바/선택 해제 → 핀 닫기 순서 보장 및 macOS `Role::Pin`/`Role::PinToolbar` 50회 무크래시 확인.

---

## 5. 인터랙티브 시안 v2 동기화 ([clipboard-pin-v2/index.html](../../mockups/clipboard-pin-v2/index.html))

시안에서도 위 PRD v2.0 스펙을 그대로 검증할 수 있도록, 플로팅 툴바와 `[Aa]` 스타일 바를 **노트 내부에서 꺼내 `#desktopStage` 직속의 노트 외부 하단 비모달 팝업(`#pinToolbarPopup`)** 으로 분리했다.
- **`하단 경계 플립 테스트`** 버튼으로 노트가 화면 맨 아래에 있을 때 `Below` → `Above` 자동 전환을 즉시 확인할 수 있고, 세로로 꽉 채우면 `Right` / `Left` 배치를 확인할 수 있다.
- **`좁은 창(220px) 테스트`** 시에도 220px 노트 밖 하단에 풀 기능 외부 팝업이 잘림 없이 떠서 노트를 전혀 가리지 않음을 직접 체감할 수 있다.
