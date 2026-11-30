# 슉쇽(ShookShok) F2 빠른 캡처 & 우측 하단 프리뷰 카드(시안 C) 고도화 PRD

> 한 줄 목표: **`F2`를 누르는 즉시 작업표시줄까지 포함한 화면 전체를 원샷 캡처·클립보드 복사하고, 모든 캡처 완료 결과 알림을 우측 하단 다크 글래스 프리뷰 카드(시안 C 최종안)로 통일해 스마트 반대 제안·유연한 저장 경로·6단계 표시 시간 커스터마이징을 제공한다.**

- **문서 상태**: **최종 PRD (승인 대기 · 구현 전)**
- **작성일**: `2026-11-30`
- **선정 디자인 방향**: **시안 C — 컴팩트 가로형 스냅 도크** (`420 × 118 px`)
- **상위 문서 연계**: [10-design-system.md](../../prd/10-design-system.md) · [09-design-directions.md](../../prd/09-design-directions.md) · [04-screens.md](../../prd/04-screens.md) · [03-architecture.md](../../prd/03-architecture.md)

---

## 1. 배경 및 해결하려는 문제

| 현재 구조 (`window_capture.rs` · `IslandHost.svelte`) | 문제점 | 목표 구조 (본 PRD) |
|---|---|---|
| `F2` → 창 고르기 오버레이 진입 → 커서 이동 후 클릭/`Enter` 확정 | 전체·창 화면을 빠르게 찍어 바로 붙여넣기까지 불필요한 2단계 조작 | `F2` 1회 입력 → **작업표시줄 포함 화면 전체 즉시 캡처 + 클립보드 복사** *(설정에서 활성 창/창 고르기로 전환 가능)* |
| 캡처 확정 후 상단 중앙 검은 알약(`ink-island`)이 `1.2초` 뒤 소멸 (`56×36px` 썸네일) | 찍힌 결과 확인·파일 저장 여부를 판단할 시간과 썸네일 시인성이 부족 | **모든 캡처 완료 결과 알림**을 **우측 하단 `420×118px` 프리뷰 카드**로 통일, 기본 **5초** 유지(호버 시 일시정지) |
| 공용 `capture.result` / `output.folder` 중심의 단일 설정 | `F2` 전용 동작·저장 위치·팝업 유지 시간을 개별 제어할 수 없음 | 설정 › `캡처·녹화`에 **빠른 캡처(F2)** 및 **캡처 완료 팝업** 섹션 신설 + **6단계 표시 시간** 제공 |
| `F2`가 전체 캡처가 되면 기존 `Ctrl+F1`(`full`)과 역할 100% 중복 | 단축키 표와 트레이 2×2 타일의 역할 중복 및 키 충돌 위험 | **`Ctrl+F1`(`full`) 슬롯 제거**, `F1`·`F2`·`Shift+F2`·`F3` 4각 체계로 정돈 |

---

## 2. 핵심 제품 결정 (D1 ~ D5)

| 결정 ID | 항목 | 확정 규칙 |
|---|---|---|
| **D1** | **F2 원샷 빠른 캡처 기본화** | `F2` 기본 동작(`capture.quickMode`)은 **`screen`(작업표시줄 포함 커서 모니터 전체 즉시 캡처)** 이다. 설정에서 `active`(지금 활성 창 즉시 캡처) 또는 `pick`(기존 창 고르기 오버레이)로 언제든 전환할 수 있다. |
| **D2** | **캡처 완료 결과 알림 전면 통일** | 모든 이미지 캡처 완료 결과 알림은 **우측 하단 프리뷰 카드(`ink-capture-toast`, 시안 C)** 로 통일한다. F1 영역 선택 중 상단 힌트 알약(`도구를 골라요…`)과 하단 편집 툴바는 변경 없이 유지하며, 상단 `ink-island`는 모드 HUD(선택·그리기·확대·녹화·지연)·오류(`Problem`)·시스템 안내 전담으로 분리한다. |
| **D3** | **스마트 반대 제안 & 일회성 Save As** | 팝업은 사용자가 방금 완료한 작업의 **반대/다음 동작**을 1클릭으로 제안한다. `복사` 완료 시 → `파일로 저장할까요?` + `[파일로 저장]` `[다른 위치…]`; `저장` 완료 시 → `클립보드에도 복사할까요?` + `[클립보드에 복사]` `[탐색기에서 열기]`. `[다른 위치…]`는 기본 설정 폴더를 변경하지 않는 **일회성 다른 이름으로 저장(Save As)** 이다. |
| **D4** | **표시 시간 6단계 단일 통합 제어** | 팝업 표시 시간(`capture.toastDuration`)은 **`off`(끄기) · `3s`(3초) · `5s`(5초, 기본) · `10s`(10초) · `15s`(15초) · `stay`(직접 닫기)** 6단계로 통합한다. 별도 On/Off 토글 없이 `끔` 선택 시 프리뷰 팝업을 띄우지 않고 조용히 복사/저장만 수행한다(단, 복사·저장 실패 오류는 상단 `ink-island`로 항상 알림). |
| **D5** | **`Ctrl+F1` 제거 및 4각 단축키 정돈** | 전역 단축키 `full`(`Ctrl+F1` / `Ctrl+Option+F1`) 슬롯을 제거한다. 트레이 팝오버 2×2 타일은 **`[영역 F1]` · `[전체/창 F2(동적)]` · `[활성 창 Shift+F2]` · `[녹화 F3]`** 로 구성한다. |

---

## 3. 범위 및 비범위

### 3.1 포함 범위
- **적용 캡처 진입점 (6종 전체)**:
  1. `F1` 범위 캡처 확정 (`Enter` / 더블클릭 / 툴바 복사·저장 / 주석 합성 완료)
  2. `F2` 빠른 캡처 (`screen` · `active` · `pick`)
  3. `Shift+F1` 직전 범위 바로 캡처
  4. `Shift+F2` 활성 창 바로 캡처
  5. `Alt+F1` 지연 캡처 완료
  6. 화면 고정 핀(`ink-pin-*`) 컨텍스트 메뉴의 `[복사]` / `[저장]` 결과
- **신규 전용 창**: Class B 투명 창 `ink-capture-toast` (포커스 비탈취 · 캡처 제외 · 클릭 통과 여백)
- **설정 및 UI**: `CapturePage.svelte`, `TrayPopoverScreen.svelte`, `settings.rs`, `settingsMeta.js`, `settingsSearch.js`, `i18n(ko/en)`
- **단축키 카탈로그·프리셋 정리**: `catalog-v1.json`, `catalog-en-v1.json`, `defaults-v1.json`, `presets.json`, PDF 치트시트(`layoutModel.js`)

### 3.2 제외 범위
- `F1` 오버레이 선택·편집 중 상단 안내 알약, `SelectionFrame`, `Magnifier`, 하단 `CaptureToolbar` 및 `ColorWidthPanel`
- `Alt+1` 판서 / `Alt+3` 칠판 내보내기 완료 섬 및 `HEX` 컬러 피커(`C` 키) 복사 섬 (기존 `ink-island` 유지)
- 화면 녹화(`F3`), 실시간 확대(`Alt+2`), 단축키 변경/오류(`Problem`) 알림 (기존 `ink-island` 유지)

---

## 4. 최종 시안 C — 픽셀 단위 디자인 & 심미성 고도화 명세

본 명세는 [10-design-system.md](../../prd/10-design-system.md)의 **「무채색 도구 위에 주황 잉크 한 방울」** 과 AI Slop 금지 원칙(카드 안 카드 금지 · 주황 절제 · 이모지/느낌표 금지 · 한 줄 문구)을 준수하며, 초안 C의 시각 밀도·정렬·타이포그래피를 고도화한 최종 규격이다.

### 4.1 패널 크기 · 창 여백 · 화면 배치

| 속성 | 규격 (논리 CSS px) | 비고 |
|---|---|---|
| **카드 본체 크기** | **`420 × 118 px`** (고정 폭 `420px`, 최소/목표 높이 `118px`) | `16:9` 썸네일(`152×94`)과 우측 3단 컨트롤이 한눈에 안정적으로 들어오는 3.56:1 비율 |
| **네이티브 창 캔버스** | **`484 × 194 px`** | 좌 `40px` · 우 `24px` · 상 `32px` · 하 `44px` 투명 그림자 여유 패딩 (그림자 `blur 44px` 절단 방지) |
| **화면 배치 기준** | 커서(또는 캡처 대상) 모니터의 **`work_area` 우측 하단에서 안쪽 `16px, 16px`** | 상·하·좌·우 어느 위치의 작업표시줄도 가리지 않음 (`work` 기준 배치) |
| **창 좌표 보정** | `win_x = work.right() - px(420 + 16 + 24)`<br>`win_y = work.bottom() - px(118 + 16 + 44)` | 멀티모니터·혼합 DPI 환경에서 `show_island`의 2단계 `SetWindowPos` 패턴으로 `WM_DPICHANGED` 왜곡 방지 |

### 4.2 표면 · 색 토큰 (`packages/ink-ui/src/lib/tokens.css` 추가)

다크 아일랜드 표면은 라이트/다크 OS 테마와 무관하게 **항상 짙은 옵시디언 글래스**를 유지해 어떤 바탕 위의 스크린샷이라도 갤러리 액자처럼 또렷하게 띄운다.

| 토큰 이름 | 값 | 역할 |
|---|---|---|
| `--ink-toast-bg` | `rgba(18, 19, 23, 0.92)` | 카드 바탕 (`backdrop-filter: blur(22px) saturate(1.2)`) |
| `--ink-toast-bg-solid` | `#141519` | `prefers-reduced-transparency: reduce` 폴백 단색 |
| `--ink-toast-ring` | `inset 0 1px 0 rgba(255, 255, 255, 0.09), inset 0 0 0 1px rgba(255, 255, 255, 0.07)` | 상단 1px 유리 림 라이트 + 외곽 1px 헤어라인 |
| `--ink-toast-shadow` | `0 18px 44px rgba(0, 0, 0, 0.48), 0 4px 12px rgba(0, 0, 0, 0.28)` | 이중 레이어 깊이 그림자 |
| `--ink-toast-thumb-bg` | `#0A0B0E` | 레터박스(`contain`) 영역 바탕 |
| `--ink-toast-thumb-ring` | `inset 0 0 0 1px rgba(255, 255, 255, 0.08)` | 썸네일 경계 구분선 (밝은 화면 캡처 시 윤곽 유지) |
| `--ink-toast-badge-bg` | `rgba(10, 11, 14, 0.78)` | 좌하단 `W×H` 해상도 배지 바탕 |
| `--ink-toast-btn-sec` | `rgba(255, 255, 255, 0.08)` (hover `0.13`) | 보조 알약 버튼 및 원형 닫기/그리기 버튼 바탕 |
| `--ink-toast-track` | `rgba(255, 255, 255, 0.07)` | 바닥 `2px` 진행 바 트랙 |

### 4.3 내부 요소별 레이아웃 · 패딩 · 타이포그래피 정밀 명세

```text
┌────────────────────────────────────────────────────────────────────────────┐  radius: 16px, overflow: hidden
│  pad: 10px 12px 12px 10px · gap: 12px                                      │
│  ┌──────────────────────────┐  [✓] 클립보드에 복사했어요               (×)  │  1행: 22px (광학 수평 정렬)
│  │                          │  파일로 저장할까요? · 사진\Shookshok          │  2행: 18px (mt: 2px)
│  │   ( 152 × 94 px 썸네일 )  │                                              │
│  │ [1920×1080]              │  [ 파일로 저장 ]  [ 다른 위치… ]       (✎)    │  3행: 28px (mt: auto, gap: 6px)
│  └──────────────────────────┘                                              │
│▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓▓░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░│  바닥 2px flush 진행 바
└────────────────────────────────────────────────────────────────────────────┘
```

1. **좌측 썸네일 스테이지 (`152 × 94 px`, `flex: none`)**:
   - `border-radius: 10px`, `overflow: hidden`, 바탕 `--ink-toast-thumb-bg`, 테두리 `--ink-toast-thumb-ring`.
   - **스마트 종횡비 피팅**: `0.75 ≤ (w / h) ≤ 2.6`인 일반 창·모니터 캡처는 `object-fit: cover`로 꽉 채우고, 초장폭(예: 막대 그래프·가로 띠)이나 세로로 긴 캡처는 `object-fit: contain`으로 잘림 없이 전체를 보여준다.
   - **해상도 배지** (썸네일 좌하단 `left: 6px; bottom: 6px`):
     - `height: 18px; padding: 0 6px; border-radius: 5px; background: var(--ink-toast-badge-bg); backdrop-filter: blur(8px);`
     - 폰트: `var(--ink-font-mono)` (`IBM Plex Mono`), **`10.5px / 500`**, `tabular-nums`, 색 `#F7F8FA`.
   - **단색 HEX 칩** (단색 캡처에서 `hex` 값이 있을 때만 썸네일 우하단 `right: 6px; bottom: 6px`):
     - `10×10px` 색상 견본 + `#RRGGBB` (`IBM Plex Mono 10.5px`), 클릭 시 `capture.copyHex` 실행.

2. **우측 정보 & 액션 열 (`flex: 1; min-width: 0; height: 94px; display: flex; flex-direction: column;`)** — 가용 폭 **`234 px`**:
   - **1행 — 상태 헤더 (`height: 22px; display: flex; align-items: center; gap: 6px;`)**:
     - 상태 아이콘: `16×16px` 원형 배지(`rgba(61, 214, 140, 0.16)`) 내부 `--ink-ok`(`#3DD68C`) `check` 아이콘 `12px` *(시각적 무게감 보정)*.
     - 제목: `Freesentation`, **`13.5px / 600`**, `line-height: 1.2`, `letter-spacing: -0.01em`, 색 `#F7F8FA`, `white-space: nowrap; overflow: hidden; text-overflow: ellipsis;`.
     - 닫기 버튼 (`×`, `margin-left: auto`): **`22 × 22 px`**, `border-radius: 50%`, 평소 `color: #8E939E; background: transparent`, 호버 `color: #F7F8FA; background: var(--ink-toast-btn-sec)`. **제목 텍스트와 정확히 수평 중심선 정렬**.
   - **2행 — 제안 & 대상 메타 (`height: 18px; margin-top: 2px; display: flex; align-items: center; gap: 5px; min-width: 0;`)**:
     - 제안 문구 (`파일로 저장할까요?` / `클립보드에도 복사할까요?`): `Freesentation`, **`11.5px / 400`**, 색 `#969BA6`, `flex: none`.
     - 구분점 `·`: `color: #5C616E`.
     - 폴더/파일명 (`사진\Shookshok` 또는 `Shookshok_164326.png`): `var(--ink-font-mono)` (`IBM Plex Mono` + `Freesentation` 폴백), **`11px / 400`**, 색 `#B8BDC9`, `min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap;` + `title` 속성에 전체 경로 제공.
   - **3행 — 액션 바 (`height: 28px; margin-top: auto; display: flex; align-items: center; gap: 6px;`)**:
     - **주 버튼 (제안 상태)**: `background: var(--ink-accent)` (`#FF9F0A`), `color: #111315`, `height: 28px; padding: 0 12px; border-radius: 999px; font-size: 12px; font-weight: 600; white-space: nowrap;`
     - **주 버튼 (완료 상태 — `둘 다` 또는 인플레이스 저장 완료)**: 시선을 자극하지 않도록 **`background: #F7F8FA; color: #111315`** (흰 반전 알약)으로 톤 다운.
     - **보조 버튼 (`다른 위치…` / `탐색기에서 열기`)**: `background: var(--ink-toast-btn-sec)`, `box-shadow: inset 0 0 0 1px rgba(255,255,255,0.08)`, `color: #E4E6EC`, `height: 28px; padding: 0 10px; border-radius: 999px; font-size: 12px; font-weight: 500; white-space: nowrap;`
     - **그리기 진입 아이콘 버튼 (`✎`)** (`handoff`가 있을 때만 표시, `margin-left: auto`): **`28 × 28 px`**, `border-radius: 50%`, `background: var(--ink-toast-btn-sec)`, `color: #D1D4DC`, `14px` `draw` 아이콘, `title` 툴팁으로 단축키(`그리기로 · Alt+1`) 안내.
     - **가용 폭 검증 (`234px`)**: 한국어 최장 조합(`파일로 저장` ~62px + `다른 위치…` ~64px + `28px` + `gap 12px` = `166px`), 영어 최장 조합(`Copy to clipboard` ~108px + `Open folder` ~80px + `28px` + `gap 12px` = `228px`) → 한국어·영어 모두 `234px` 내 1줄 수용 가능(단, 영어 보조 버튼은 `Save as…` / `Show folder`로 간결히 작성해 여유 `35px+` 확보).

3. **바닥 매립형 진행 바 (`position: absolute; left: 0; right: 0; bottom: 0; height: 2px;`)**:
   - 카드 본체의 `border-radius: 16px` + `overflow: hidden`에 의해 양 끝단이 자연스럽게 곡선 클립된다.
   - 트랙 `var(--ink-toast-track)`, 진행 바 `var(--ink-accent)` (`#FF9F0A`), `transform-origin: left center`, 선형 감소(`linear forwards`).
   - **호버 일시 정지 피드백**: 카드 위에 마우스를 올리면 애니메이션이 `paused` 되고 진행 바 색이 `#FF9F0A` → `rgba(255, 255, 255, 0.38)`로 부드럽게 전환되어 "타이머가 멈췄음"을 직관적으로 알린다. 마우스를 떼면 **남은 시간이 1.5초 미만이어도 최소 `1,500ms`를 보장**해 클릭 직전 사라짐을 막는다.
   - `toastDuration === "stay"`(직접 닫기)이거나 `prefers-reduced-motion: reduce`일 때는 진행 바를 숨긴다.

### 4.4 스마트 4상태 전환 표 & 모션 규약

| 상태 | 제목 | 보조 메타 | 주 버튼 | 보조 버튼 | 아이콘 | 비고 |
|---|---|---|---|---|---|---|
| **① 복사 완료** | `클립보드에 복사했어요` | `파일로 저장할까요? · <폴더>` | **주황** `파일로 저장` | `다른 위치…` | `✎` | `capture.result=copy` 또는 F2 `quickResult=copy` |
| **② 저장 완료** | `파일로 저장했어요` | `클립보드에도 복사할까요? · <파일명>` | **주황** `클립보드에 복사` | `탐색기에서 열기` | `✎` | `capture.result=save` 또는 F2 `quickResult=save` |
| **③ 둘 다 완료** | `복사하고 저장했어요` | `<파일명> · <폴더>` | **흰 반전** `탐색기에서 열기` | `다른 위치…` | `✎` | `capture.result=both` 또는 F2 `quickResult=both` |
| **④ 인플레이스 전환** | `파일로 저장했어요` *(또는 `복사하고 저장했어요`)* | `<파일명> · <폴더>` | **흰 반전** `탐색기에서 열기` | — *(제거)* | `✎` | ①에서 `[파일로 저장]`/`[다른 위치…]` 성공 또는 ②에서 `[클립보드에 복사]` 성공 시 **같은 카드 안에서 모핑** 후 잔여 `2.5초` 뒤 퇴장 |

- **모션 규격**:
  - **등장**: `opacity: 0 → 1`, `transform: translateY(10px) scale(0.97) → translateY(0) scale(1)`, `200ms cubic-bezier(0.2, 0, 0, 1)`
  - **퇴장**: `opacity: 1 → 0`, `transform: translateY(6px)`, `160ms ease-in`
  - **연속 캡처 교체**: 카드가 이미 떠 있는 상태에서 새 캡처가 오면 창을 닫지 않고 `120ms` 썸네일·텍스트 크로스페이드로 즉시 갱신 + 타이머 리셋
  - **제스처**: 좌측 닫기(`×`) 외에 **카드 우클릭(`oncontextmenu`)** 으로 즉시 닫기 지원
  - **접근성**: `role="status"`, `aria-live="polite"`, `forced-colors: active` 시 `Canvas`/`CanvasText`/`Highlight` 매핑

---

## 5. 설정 스키마 & `CapturePage.svelte` UX 명세

### 5.1 `crates/ink-domain/src/settings.rs` 신규 설정 4종

| 경로 | 검증 규칙 (`Rule`) | 기본값 | 설명 |
|---|---|---|---|
| `capture.quickMode` | `Choice(&["screen", "active", "pick"])` | `"screen"` | `F2` 동작: 작업표시줄 포함 화면 전체(`screen`) · 활성 창(`active`) · 창 고르기 오버레이(`pick`) |
| `capture.quickResult` | `Choice(&["copy", "save", "both"])` | `"copy"` | `F2` 찍은 뒤 결과: 클립보드 복사(`copy`) · 파일 저장(`save`) · 둘 다(`both`) |
| `capture.quickFolder` | `Folder` | `""` | `F2` 전용 저장 폴더. 빈 문자열(`""`)이면 공용 `output.folder`(미지정 시 `사진\Shookshok`) 상속 |
| `capture.toastDuration` | `Choice(&["off", "3s", "5s", "10s", "15s", "stay"])` | `"5s"` | 캡처 완료 프리뷰 카드 유지 시간: 끔 · 3초 · 5초 · 10초 · 15초 · 직접 닫기 |

> [!IMPORTANT]
> **기존 `capture.result` 보존**: `capture.result`는 `F1`·`Shift+F1`·`Alt+F1` 결과 동작으로 그대로 유지하며, `F2` 및 `Shift+F2`는 `capture.quickResult`와 `capture.quickFolder`를 따르도록 분리한다(또는 `F2` 전용 설정으로 명확히 구분).

### 5.2 설정 › `캡처·녹화` (`CapturePage.svelte`) 배치 순서

기존 `결과` · `저장` · `자동 영역 인식` · `녹화` · `기록` 섹션 흐름을 유지하면서, 최상단 캡처 섹션을 다음과 같이 정리한다:

1. **섹션 ① `빠른 캡처` (`data-setting-id` 부여 → `Ctrl+K` 설정 찾기 연동)**
   - **단축키(예: `F2`) 누르면**: `Segmented` (`화면 전체` · `활성 창` · `창 고르기`) — 보조 문구: `작업표시줄까지 포함해 한 번에 찍어요` (`screen`일 때 동적 안내 또는 고정 보조 문구)
   - **찍은 뒤 동작**: `Segmented` (`복사` · `저장` · `둘 다`)
   - **전용 저장 폴더**: 경로(`비어 있으면 기본 저장 폴더 사용` / 지정 시 `shortenPath`) + `[열기]` `[변경]` + *(지정된 경우만)* `[기본값]`
2. **섹션 ② `캡처 결과 및 알림`**
   - **영역 캡처(`Enter` · 더블클릭) 하면**: `Segmented` (`복사` · `저장` · `둘 다`) *(기존 `capture.result`)*
   - **완료 프리뷰 카드**: `Segmented` (`끔` · `3초` · `5초` · `10초` · `15초` · `직접 닫기`) — 보조 문구: `우측 하단 미리보기 · 마우스를 올리면 머물러요`
   - **마우스 커서도 찍기**: `Switch` *(기존 `capture.cursor`)*
   - **찰칵 소리**: `Switch` *(기존 `capture.sound`)*
3. **섹션 ③ `저장`** *(기존 `output.folder`, `output.template` 유지)*
4. **섹션 ④ `자동 영역 인식`** · **⑤ `녹화`** · **⑥ `기록`** *(기존 유지)*

- `packages/ink-ui/src/lib/models/settingsMeta.js` (가져오기 diff 라벨), `settingsSearch.js` (한/영 검색 키워드: `"F2"`, `"작업표시줄"`, `"토스트"`, `"프리뷰"`, `"5초"`, `"저장 경로"`), `packages/ink-client/src/fake.js` (기본값 4키)를 모두 동기화한다.

---

## 6. 단축키(`Ctrl+F1` 제거) & 트레이 팝오버 정리 명세

### 6.1 `full` (`Ctrl+F1`) 슬롯 제거 범위
`F2` 기본값이 작업표시줄 포함 화면 전체 즉시 캡처가 됨에 따라 중복되는 `full` 슬롯을 제거한다:
- **카탈로그·기본값·프리셋**:
  - `docs/shortcuts/catalog-v1.json`, `docs/shortcuts/catalog-en-v1.json`, `docs/shortcuts/defaults-v1.json`에서 `"full"` 항목 삭제
  - `packages/ink-ui/src/lib/shortcuts/presets.json` (`presentation`, `snipaste`, `lefthand`)에서 `"full"` 키 삭제
  - `packages/ink-ui/src/lib/models/shortcutLabels.js`, `packages/ink-ui/src/lib/pdf/layoutModel.js` (`GLOBAL_EXTRA_ORDER`)에서 `'full'` 제거
- **도메인·서비스·테스트**:
  - `crates/ink-domain/src/settings.rs` 단위 테스트 슬롯 수 갱신: Windows `67 → 66`, macOS `66 → 65`
  - **기존 사용자 `settings.json` 마이그레이션**: `Settings::from_data_for`는 이미 `!valid_ids.contains(id)`인 구 슬롯을 경고 없이 건너뛰므로(387행), 기존 사용자의 저장 파일에 `"full": "Ctrl+F1"`이 남아 있어도 무손실·무경고로 자동 정리된다.
  - `crates/ink-app/src/quick.rs` / `record.rs`의 `quick_hotkey("full")`은 단축키 슬롯에서는 빠지되, `start_quick("full")` 내부 호출 또는 `capture.quick` 액션 라우팅으로 정리한다.

### 6.2 트레이 팝오버 2×2 타일 (`trayMenu.js` · `TrayPopoverScreen.svelte`)

| 위치 | 타일 ID | 아이콘 | 라벨 | 단축키 표시 | 실행 동작 |
|---|---|---|---|---|---|
| 좌상 | `region` | `region` | `영역` | `region` (`F1`) | `capture.region` |
| 우상 | `quick` | `monitor` *(또는 `pick`일 때 `window`)* | **`전체`** *(`pick`일 때 `창`, `active`일 때 `지금 창`)* | `window` (`F2`) | `capture.window` *(설정된 `capture.quickMode` 실행)* |
| 좌하 | `active` | `window` | **`활성 창`** | `active` (`Shift+F2`) | `capture.active` *(신규 `InkAction`)* |
| 우하 | `record` | `record` | `녹화` / `중지` | `record` (`F3`) | `record.toggle` |

---

## 7. 기술 아키텍처 & IPC / 창 / 썸네일 설계

### 7.1 `F2` 실행 분기 (`crates/ink-app/src/service.rs` · `quick.rs` · `window_capture.rs`)

```rust
// on_hotkey_at / start_capture("window")에서 capture.quickMode 분기
match self.settings.str("capture.quickMode") {
    "pick" => self.begin_capture(CaptureKind::Window, pressed), // 기존 창 고르기 오버레이
    "active" => { self.end_capture(); self.capture_active_window(); } // 활성 창 즉시 캡처
    _ /* "screen" */ => { self.end_capture(); self.capture_quick_screen(); } // 작업표시줄 포함 모니터 전체 즉시 캡처
}
```

- **F2 더블프레스(`mode.rs`) 분기**:
  - `capture.quickMode == "pick"`일 때만 400ms 내 `F2` 두 번 = `ActiveWindow` 규칙 유지.
  - `capture.quickMode`가 `screen` 또는 `active`일 때는 첫 `F2`에서 바로 캡처를 완료하고 `Mode::Idle`로 남으므로 두 번째 `F2`도 곧바로 새 원샷 캡처를 수행한다(연속 캡처 지원).
- **빠른 캡처 전용 결과 경로 (`deliver_quick_capture`)**:
  - 결과 동작: `self.settings.str("capture.quickResult")` (`copy` | `save` | `both`)
  - 저장 폴더: `self.settings.str("capture.quickFolder")`가 비어 있지 않으면 해당 폴더, 비어 있으면 `self.settings.str("output.folder")` 사용 (`next_save_target_in(folder, app)` 헬퍼 추출).
  - 단색 캡처(`uniform_color`)이면 `hex` 추출 포함, `remember_range(rect)`로 `Shift+F1` 직전 범위와도 호환, `handoff_of`로 `[그리기로]` 지원.

### 7.2 전용 창 `ink-capture-toast` & 이벤트 계약

- **창 생성 (`crates/tauri-plugin-screen-ink/src/lib.rs`)**:
  - 창 라벨: `CAPTURE_TOAST = "ink-capture-toast"` (`/?view=capture-toast`)
  - 크기: `484 × 194` (논리 px), `.transparent(true)`, `.decorations(false)`, `.always_on_top(true)`, `.skip_taskbar(true)`, `.focused(false)`, `.visible(false)`
  - `chrome::apply_class_b(&w, true)` + `exclude_from_capture(&app, CAPTURE_TOAST)` (`WDA_EXCLUDEFROMCAPTURE` / `NSWindowSharingNone`) 적용 → 연속 `F2` 캡처 시 토스트 자신이 절대 찍히지 않음.
  - `capabilities/default.json`의 `"windows"` 배열에 `"ink-capture-toast"` 추가.
- **투명 여백 클릭 통과 (`island_hit.rs` 일반화)**:
  - 기존 `island_hit.rs`는 `Sender<Change>`를 `app.manage`로 단 1개만 등록했으므로, `HitTracker(Sender<Change>)`를 창 라벨별 맵(`HashMap<String, Sender<Change>>`) 또는 인스턴스 상태로 일반화해 `ink-island`와 `ink-capture-toast` 양쪽 모두 투명 그림자 여백은 뒤 창으로 클릭이 통과하고 `420×118px` 본체 영역 위에서만 마우스 입력을 받도록 구현한다.
  - `CaptureToastHost.svelte`가 `.ink-toast-card`의 `getBoundingClientRect()`를 `screen-ink://capture-toast-bounds`로 보고한다.
- **고화질 썸네일 생성 (`ink-domain/src/image.rs` · `ThumbStore`)**:
  - 기존 `recent.rs`는 트레이용 `96×96` 썸네일을 유지하되, 결과 토스트에는 `image::thumbnail(w, h, bgra, 560, 360)`(최대 `560×360` 비율 유지, `152×94` @2x~3x 레티나 선명도 확보)을 `TauriOverlayHost::thumbnail` → `ThumbStore`(`ink://thumb/<id>`)에 올려 전달한다.
  - `ThumbStore`는 최근 4개만 유지하고 `bmp` 인코딩해 메모리 점유를 제한한다.

### 7.3 `CaptureToastEvent` & `InkAction` 계약

```rust
// crates/ink-app/src/state.rs
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureToastEvent {
    pub seq: u64,
    pub mode: &'static str,          // "copied" | "saved" | "both"
    pub title: String,               // "클립보드에 복사했어요" 등
    pub detail: String,              // 제안 문구 또는 파일명
    pub path_label: Option<String>,  // 축약 폴더명 ("사진\Shookshok")
    pub path_full: Option<String>,   // 툴팁용 전체 경로
    pub size: String,                // "1920×1080"
    pub thumb_url: Option<String>,
    pub hex: Option<String>,         // 단색 캡처 시 "#RRGGBB"
    pub can_draw: bool,              // [✎ 그리기로] 표시 여부
    pub can_open_folder: bool,       // 저장된 파일이 있어 [탐색기에서 열기] 가능 여부
    pub duration_ms: Option<u32>,    // None = "stay"(직접 닫기), Some(3000|5000|10000|15000)
    pub morph: bool,                 // true면 인플레이스 전환 (썸네일/크로스페이드 생략, 2.5초 후 종료)
}
```

- **신규/보강 이벤트 및 액션**:
  - 이벤트: `screen-ink://capture-toast` (`CaptureToastEvent | null`, `null`이면 즉시 숨김) — `packages/ink-client/src/hub.js`의 `EVENT_MAP`에 `{ type: 'captureToast', toast }` 추가.
  - 액션 (`InkClient.run`):
    - `capture.saveLast` — 기본(또는 F2 지정) 폴더에 저장 후 **`morph: true` 토스트 재발행** (`파일로 저장했어요` + `[탐색기에서 열기]`)
    - `capture.saveLastAs` — `tauri-plugin-dialog`의 `blocking_save_file`(기본 파일명 `naming::render` 결과, `.png` 필터)로 일회성 경로 지정 저장 후 **`morph: true` 토스트 재발행**. 다이얼로그가 열려 있는 동안 토스트 타이머는 일시정지(`toastDialogOpen`)되고, 취소 시 원래 상태로 유지.
    - `capture.copyLast` — `LastCapture`를 클립보드에 복사 후 **`morph: true` 토스트 재발행** (`복사하고 저장했어요` + `[탐색기에서 열기]`)
    - `capture.openLastSaved` — 방금 저장된 `last_saved_path: Option<PathBuf>`를 `reveal_path`로 열어 탐색기/Finder에서 해당 파일을 선택한 상태로 표시
    - `capture.active` — 트레이 타일에서 `Shift+F2` 활성 창 캡처 실행
    - `folder.pickQuick` / `folder.openQuick` / `folder.resetQuick` — `capture.quickFolder` 변경·열기·초기화
    - `captureToast.hidden` — 퇴장 애니메이션 종료 후 네이티브 창 숨김 (`ink-capture-toast`)
- **오류 및 안전 타이머 처리**:
  - `toastDuration == "off"`일 때 성공 시에는 `CaptureToastEvent`를 발행하지 않지만, 클립보드/저장/화면 오류(`IslandKind::Problem`)는 기존 상단 `ink-island`로 항상 출력한다.
  - Rust 안전 타이머: `duration_ms`가 `Some(ms)`일 때 `ms + 1500ms` 안전 백업을 걸되, 사용자가 카드에 호버하거나 `Save As` 다이얼로그가 열리면 UI가 `captureToast.pause`/`resume` 또는 세대 토큰을 통해 조기 강제 숨김이 일어나지 않게 보호한다(`duration_ms == None`인 `stay` 모드에서는 Rust 안전 타이머를 걸지 않음).
  - 화면 구성 변경(`DisplayChanged`)·잠금(`SessionLock`) 시 `screen-ink://capture-toast`에 `null`을 발행해 안전하게 숨긴다.

---

## 8. 단계별 구현 로드맵 및 파일 목록

| Phase | 목표 | 수정·신규 파일 |
|---|---|---|
| **Phase 1: 도메인·설정·단축키 정리** | 설정 4키 검증, `full` 슬롯 제거, `66/65` 슬롯 정합 | `crates/ink-domain/src/settings.rs`, `docs/shortcuts/catalog-v1.json`, `docs/shortcuts/catalog-en-v1.json`, `docs/shortcuts/defaults-v1.json`, `packages/ink-ui/src/lib/shortcuts/presets.json` |
| **Phase 2: 서비스 캡처 라우팅 & 토스트 상태** | F2 원샷 분기, 전용 저장 경로, `CaptureToastEvent` 및 인플레이스 모핑, 고화질 썸네일 | `crates/ink-app/src/state.rs`, `crates/ink-app/src/ports.rs`, `crates/ink-app/src/service.rs`, `crates/ink-app/src/quick.rs`, `crates/ink-app/src/window_capture.rs`, `crates/ink-app/src/capture.rs`, `crates/ink-app/src/recent.rs`, `crates/ink-platform-fake/tests/*.rs` |
| **Phase 3: Tauri 창 · 클라이언트 · Svelte UI · i18n** | `ink-capture-toast` 창/히트테스트, Save As 명령, 시안 C 컴포넌트, `CapturePage`·`TrayPopover`·검색·i18n | `crates/tauri-plugin-screen-ink/src/lib.rs`, `island_hit.rs`, `chrome.rs`, `adapters.rs`, `apps/screen-ink/src/App.svelte`, `apps/screen-ink/src-tauri/capabilities/default.json`, `packages/ink-client/src/{index.js,tauri.js,hub.js,fake.js}`, `packages/ink-ui/src/lib/{tokens.css,components/CaptureToast.svelte,screens/CaptureToastHost.svelte,screens/CapturePage.svelte,screens/TrayPopoverScreen.svelte,models/trayMenu.js,models/settingsMeta.js,models/settingsSearch.js,models/shortcutLabels.js,pdf/layoutModel.js}`, `packages/ink-ui/src/lib/i18n/areas/*.json` |
| **Phase 4: 자동 검증 & 실기 QA** | 전체 단위·통합·i18n·타입·빌드 테스트 + Windows/macOS 실기 게이트 통과 | `packages/ink-ui/src/preview/Preview.svelte` (토스트 4상태 프리뷰 추가), 테스트 추가 |

---

## 9. 검증 게이트 & 인수 기준 (Acceptance Criteria)

### 9.1 자동 검증 명령
1. `cargo test --workspace` — 설정 검증, 마이그레이션(`full` 자동 무시), F2 3모드(`screen`/`active`/`pick`), `captureToast` 이벤트 페이로드, 인플레이스 모핑 테스트 전수 통과
2. `npm run i18n` 및 `npm run i18n:check` — 한/영 키 누락·미번역·OS 변형 정합 0오류
3. `npm test` — `trayMenu`, `settingsSearch`, 신규 `captureToast` 상태 모델, `presets.test.js` 통과
4. `npm run check` & `npm run build` — Svelte 타입 체크 및 번들 빌드 오류 0건

### 9.2 실기 검증 체크리스트 (AC)
- [ ] **AC-1**: `F2` 1회 입력 시 오버레이·클릭 없이 커서 모니터 전체(작업표시줄 포함)가 즉시 캡처되어 클립보드에 들어가며, 다른 앱(메모장·Word·Slack)에 포커스 손실 없이 즉시 `Ctrl+V`가 동작한다.
- [ ] **AC-2**: 우측 하단(`work_area` 우하단 `16px` 여백)에 `420×118px` 시안 C 카드가 뜨며, 작업표시줄(하단·상단·좌·우)을 침범하지 않는다.
- [ ] **AC-3**: 토스트가 떠 있는 `5초` 이내에 `F2`를 다시 눌러도 토스트 카드 자체는 캡처 이미지에 찍히지 않으며, 카드만 새 썸네일로 교체되고 타이머가 리셋된다.
- [ ] **AC-4**: 카드 위에 마우스를 올리면 진행 바가 멈추고(`paused` 시각 변화) 떠나기 전까지 닫히지 않으며, 마우스를 떼면 최소 `1.5초` 여운 후 닫힌다.
- [ ] **AC-5**: `[파일로 저장]` 클릭 시 설정된 경로(`capture.quickFolder` 또는 `output.folder`)에 즉시 저장되고, 카드가 인플레이스 전환되어 `[탐색기에서 열기]` 클릭 시 저장된 파일이 선택된 탐색기가 열린다.
- [ ] **AC-6**: `[다른 위치…]` 클릭 시 Save As 대화상자가 열리고(열린 동안 타이머 정지), 원하는 위치에 저장 후 기본 설정 폴더(`capture.quickFolder`, `output.folder`)는 변경되지 않는다.
- [ ] **AC-7**: `capture.toastDuration` 6단계(`끔`·`3초`·`5초`·`10초`·`15초`·`직접 닫기`) 모두 설정 즉시 다음 캡처부터 정확히 반영되며, `끔` 상태에서도 복사·저장 오류는 상단 섬으로 표시된다.
- [ ] **AC-8**: `F1` 범위 캡처 확정·`Shift+F1`·`Shift+F2`·`Alt+F1`·핀 복사/저장 모두 우측 하단 시안 C 카드로 통일 동작하며, `F1` 선택 중 상단 힌트·하단 툴바는 기존대로 동작한다.
- [ ] **AC-9**: 설정 › 단축키 및 트레이 2×2 타일에 `Ctrl+F1`이 제거되고 `[영역 F1] · [전체/창 F2] · [활성 창 Shift+F2] · [녹화 F3]`이 정상 표시된다.
- [ ] **AC-10**: 멀티모니터 + 혼합 DPI(100% + 150%) 환경에서 `F2` 캡처 시 커서가 있는 모니터의 우측 하단에 정확한 물리 크기(`420×118px` 논리 크기 비례)로 배치된다.
