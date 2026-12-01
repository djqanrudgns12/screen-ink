# 슉쇽(ShookShok) 설정 창 8방향 리사이즈 & 반응형 레이아웃 최종 PRD

> 한 줄 목표: **`ink-settings` 설정 창의 기본 크기(`900×600`)와 시각 정체성을 유지하면서 Windows·macOS에서 네이티브 8방향(가로·세로·대각선) 리사이즈, 최대화/복원, 5구간 Container Query 반응형 레이아웃, 포털 모달 적응, 마지막 창 배치 영속화 및 멀티모니터/혼합 DPI 안전 복구를 제공한다.**

- **문서 상태**: **최종 PRD (승인 대기 · 구현 전)**
- **작성일**: `2026-11-30`
- **검수 출처**: **Astra 6.2 high** (`codex-cli 0.172.0` · `gpt-6.2-astra` · `model_reasoning_effort="high"`, 읽기 전용 코드 대조 검수 → 조건부 승인, Must-Fix/Should-Fix 전항목 반영)
- **검수 기준 의존성**: Tauri `2.12.7`, `tauri-runtime-wry` `2.12.5`, Tao `0.37.3`, Wry `0.57.4`, Svelte `5.59.1`, `bits-ui` `2.19.2` ([Cargo.lock](../../../Cargo.lock), [package-lock.json](../../../package-lock.json))
- **상위 문서 연계**: [04-screens.md](../../prd/04-screens.md) (`S02~S06`), [10-design-system.md](../../prd/10-design-system.md), [03-architecture.md](../../prd/03-architecture.md)

---

## 1. 1차 설계 초안 대비 Astra 6.2 high 검수 반영 결정표

1차 초안의 기술 가정을 잠긴 런타임·프레임워크 코드와 대조한 결과, 구현 전에 반드시 수정해야 하는 7개 핵심 결정을 아래와 같이 확정한다.

| 항목 | 1차 설계 초안 | 코드 대조 검수 발견 | 최종 PRD 확정 결정 |
|---|---|---|---|
| **8방향 리사이즈 입력 경로** | 8구역 DOM 히트 핸들 + `startResizeDragging(dir)` 일괄 도입 | Windows(`tauri-runtime-wry 2.12.5`)는 `is_resizable() && !is_decorated()`이면 DPI 인식 자식 HWND로 이미 8방향 리사이즈·최대화 해제를 처리. 반면 macOS(`tao 0.37.3`)의 `drag_resize_window`는 `NotSupported`를 반환하고 상위 런타임이 무시(`let _ = ...`). | **OS별 네이티브 경로 우선.** `.resizable(true).maximizable(true)`만 먼저 적용해 Windows 리사이즈 HWND 및 macOS AppKit `Borderless \| Resizable` 기본 경계로 8방향 판정. 실기에서 실패한 방향이 확인될 때만 해당 OS 경로를 보완. |
| **헤더 더블클릭 최대화** | 헤더 `data-tauri-drag-region`에 Svelte `ondblclick` 추가 | 잠긴 `tauri 2.12.7` `drag.js`가 이미 Windows 2번째 `mousedown` / macOS 정지 `mouseup`에서 `internal_toggle_maximize` 호출. | **Svelte `ondblclick` 추가 금지**(중복 토글 방지). 명시적 `[최대화/복원]` 버튼만 `toggleMaximize()` 호출. |
| **권한 범위(Capabilities)** | `capabilities/default.json`에 `allow-start-resize-dragging`, `allow-toggle-maximize`, `allow-is-maximized` 추가 | `default.json`은 팝오버·섬·오버레이·핀 7종 창에 공통 적용. `core:default`에 `allow-is-maximized`·`allow-internal-toggle-maximize` 이미 포함. | **`ink-settings` 전용 capability 파일 신설**(`capabilities/settings.json`), `core:window:allow-toggle-maximize`만 부여. `allow-start-resize-dragging`은 Windows 폴백 채택 시에만 추가. |
| **Windows 작업 표시줄·테두리** | 최대화 시 작업 표시줄 보정 및 둥근 모서리 커스텀 처리 검토 | `tao 0.37.3` `WM_NCCALCSIZE`가 이미 `rcWork` 보정 및 자동 숨김 작업 표시줄 1px 남김을 수행. `.shadow(true)`는 Windows 프레임리스 창에서 1px 흰 테두리 유발 가능. | **자체 `WM_GETMINMAXINFO`·`WS_THICKFRAME` 제거 금지.** 최대화는 네이티브 명령만 사용. 다크 테마 상단 흰 띠는 일반·최대화 × shadow 설정 분리 실측으로 판정. |
| **창 배치 영속화 소유권** | `settings.json` 내 `sections["window"]` 저장 | `SettingsStore` 트레이트 변경은 불필요하나, 별도 `JsonFileStore` 인스턴스 생성 시 동시 설정 변경 덮어쓰기 위험 + `NewerSchema` `readonly` 상태에서 `schemaVersion` 강등 위험 + `run_on_main_thread` 즉시 실행 재진입 위험. | **`InkService`가 소유한 단일 `JsonFileStore`로만 직렬화**, `readonly` 쓰기 차단, `InkState`/undo/revision 무부작용 전용 경로, 세대(`generation`) 토큰 + 닫기/종료 flush 계약 적용. |
| **반응형 기준 & Short 검색** | Medium에서 `main < 520px` 2단 스택, `Short`에서 사이드바 `overflow-y: auto` | `W=700`에서 `main=536px`(좌우 패딩 `46px` 제외 콘텐츠 ~`490px`)이므로 `main < 520px`는 Medium 전체에서 오작동/미작동. 또한 사이드바 내부에 `286px` 절대 위치 검색 팝오버를 둔 채 `overflow-y: auto`를 걸면 팝오버가 좌우로 잘림. | 행 2단 전환은 **실제 행 가용 콘텐츠 폭** 기준으로 전환. **`Short(H < 520)`에서 검색 팝오버를 스크롤되는 사이드바 바깥(형제 레이어)으로 분리**하고 동적 `max-height` 적용. |
| **포털 모달 레이아웃** | 모달 4종을 `@container settings-win` 또는 `vh`로 제어 | 실제 포털 대화상자 표면은 **5개**(`FirstRunSheet` 본체 + 건너뛰기 확인 + `ConflictHowtoModal` + `HelpGuideModal` + `Sheet`). `bits-ui` `Dialog.Portal`은 `body`로 포털되므로 `@container settings-win` 미적용(`cqw`/`cqh`는 뷰포트로 폴백). | 포털 외곽은 **`vw/vh` + `dvw/dvh`**, 내부 열 전환은 **대화상자 자체 `container-type: inline-size`** 사용. 5개 표면 모두 헤더/푸터 고정 + `min-height: 0` 스크롤 본문 의무화. |

---

## 2. 범위 및 비범위

### 2.1 포함 범위
- 대상 창: 설정 창(`ink-settings`, [lib.rs](../../../crates/tauri-plugin-screen-ink/src/lib.rs#L844-L889))
- UI 화면 6개 탭 전체: 단축키(`ShortcutsPage`), 캡처·녹화(`CapturePage`), 그리기·확대(`DrawZoomPage`), 일반(`GeneralPage`), 사용 설명서(`HelpPage`), 정보(`SettingsWindow` 내 info 뷰)
- 설정 창 내 대화상자/포털 5개 표면: `FirstRunSheet` 본체, `FirstRunSheet` 건너뛰기 확인 다이얼로그, `ConflictHowtoModal`, `HelpGuideModal`, `Sheet`(마이크 선택 · 가져오기 확인 · 전체 초기화 확인)
- 사이드바 검색(`Ctrl+K` / `Cmd+K`), 창 제어 버튼(`[최대화/복원]`, `[닫기]`), `sections["window"]` 배치 저장/복원, 프리뷰·QA 감사 도구 확장

### 2.2 제외 범위 (고정 크기 유지 창)
- 트레이 팝오버(`ink-popover`), 플로팅 섬(`ink-island`), 캡처/판서 오버레이(`ink-overlay-*`), 핀 창(`ink-pin-*`), 실시간 확대 HUD(`ink-zoom-hud`), 녹화 범위 꺾쇠(`ink-rec-frame`)는 기존 창 정책을 유지하며 본 PRD에서 리사이즈를 허용하지 않는다.

---

## 3. 창 생성 · 8방향 리사이즈 · 최대화 아키텍처

### 3.1 창 생성 규격 ([lib.rs](../../../crates/tauri-plugin-screen-ink/src/lib.rs#L850-L889))
- `open_settings_with`에서 `SETTINGS` 창 생성 시:
  - `.resizable(true)`
  - `.maximizable(true)`
  - `.decorations(false)` (유지)
  - `.min_inner_size(560.0, 440.0)` (기본 통상 최소 클라이언트 크기, 논리 px)
  - 저장된 배치가 없을 때 기본 클라이언트 크기 `900.0 × 600.0` + `.center()`
- **저해상도·고배율 예외 규칙**:
  - 대상 모니터의 가용 작업 영역(`work_area`)을 논리 크기로 환산했을 때 폭 `< 560` 또는 높이 `< 440`이면, 해당 화면에 있는 동안 유효 최소 크기를 `(min(560, avail_w), min(440, avail_h))`로 낮추어 창이 화면 밖으로 잘리지 않게 한다.
  - 더 큰 화면/낮은 배율로 이동하면 통상 최소 크기 `(560.0, 440.0)`를 즉시 복구한다.

### 3.2 OS별 8방향 리사이즈 전략
1. **Windows 10 / 11**:
   - `tauri-runtime-wry 2.12.5`는 `!is_decorated() && is_resizable()`인 창에 대해 DPI별 시스템 프레임 두께를 사용하는 리사이즈용 자식 HWND(`undecorated_resizing`)를 부착하고 최대화 시 자동 제거한다.
   - **원칙**: DOM 히트 핸들 없이 네이티브 경로로 먼저 8방향(`N, S, E, W, NE, NW, SE, SW`) 전체를 검증한다.
   - **예외 보완**: 실기에서 특정 Windows 버전·DPI·`shadow` 조합에서 실패하는 방향(예: 상단 `N` 1~2px 또는 모서리)이 발견될 때만 해당 방향에 한해 명시적 보완 경로(`core:window:allow-start-resize-dragging` 또는 런타임 설정 조정)를 추가한다.
2. **macOS (14+ 및 검수 대상 최신 macOS)**:
   - `tao 0.37.3`의 `drag_resize_window`는 macOS에서 `NotSupported`를 반환하므로 JS `startResizeDragging()`에 의존하지 않는다.
   - `Borderless | Resizable` 스타일의 AppKit 기본 창 경계로 8방향 리사이즈를 수행한다.
   - **판정 기준**: JS Promise 이행이나 커서 아이콘 변경이 아니라 **실제 창 프레임이 8방향 모두 반대편 변을 고정한 채 확대·축소되는지**로 합격 여부를 판정한다. 일부 방향이 실패할 경우 AppKit 창 스타일/마우스 추적 보완을 적용한다.
3. **모달이 열린 상태의 리사이즈**:
   - 포털 모달(`Sheet`, `FirstRunSheet`, `HelpGuideModal`, `ConflictHowtoModal`)이 열려 있어도 네이티브 창 경계 드래그로 창 크기를 조절할 수 있어야 하며, 경계 드래그나 스크림 클릭이 뒤쪽 설정 컨트롤을 오작동시키지 않아야 한다.

### 3.3 드래그 영역 · 창 제어 버튼 · 최대화 동기화
- **드래그 영역(`data-tauri-drag-region`)**:
  - 기존 사이드바 브랜드·빈 스페이서, 각 탭 헤더/제목 영역의 `data-tauri-drag-region`을 유지한다.
  - **Svelte `ondblclick` 추가 금지**: Tauri 2 내장 `drag.js`의 더블클릭 → `internal_toggle_maximize` 동작을 그대로 사용한다.
  - PDF 버튼, 범위 탭, 검색 입력/트리거, `[최대화/복원]` 버튼, `[닫기]` 버튼, 모든 인터랙티브 요소에는 `data-tauri-drag-region`을 절대 부여하지 않는다.
- **우측 상단 창 제어 컨트롤**:
  - 배치: 우측 상단에 `[최대화/복원]` 버튼과 `[닫기]` 버튼을 가로 나란히 배치(`gap: 4px`, 버튼 `26×26px` 이상, 키보드 포커스 링 및 접근성 라벨 제공).
  - 상태 연동: 최대화 상태에 따라 버튼 아이콘(최대화 ↔ 복원)과 `aria-label`(예: `창 크게` / `원래 크기로`)을 전환한다.
  - **헤더 예약 폭 공통화**: 기존 각 탭 `.ink-page-head`의 `padding-right: 60px`는 닫기 버튼 1개 기준이므로, 2개 버튼 폭+여백을 반영해 공통 CSS 변수(예: `--ink-win-controls-reserve: 88px` 또는 `92px`)로 모든 탭(`ShortcutsPage`, `CapturePage`, `DrawZoomPage`, `GeneralPage`, `HelpPage`, `SettingsWindow` 정보 헤더)에 일괄 적용한다.
- **최대화 상태 동기화 및 비파괴 재열기**:
  - `maximized` 상태 구독(`isMaximized()` 초기 조회 + Tauri 창 `onResized` 리스너)은 [App.svelte](../../../apps/screen-ink/src/App.svelte)에서 `SettingsWindow` 마운트와 독립적으로 **단 1회**만 등록한다. 또한 `FirstRunSheet` 다시 보기(`screen-ink://first-run`)는 `SettingsWindow`를 리마운트하지 않고 `firstRunNonce` 신호만 전달해 현재 탭과 포커스를 유지한다.
  - 최대화(`maximized === true`) 시: Preview/UI 카드 모드(`.ink-settings-win`)의 `border-radius: 0`·그림자 제거로 화면 끝단 틈을 방지하며, 복원 시 `var(--ink-r-window)`를 복구한다. 단, Tauri 네이티브 앱 창(`apps/screen-ink/src/app.css`, Windows `.transparent(false)`/OS 창 외곽 전담)에서는 WebView 루트에 `border-radius: 0`을 유지하고 OS 프레임이 외곽 라운드를 처리한다.
- **macOS 보조 모니터 최대화 주의사항**:
  - `tao 0.37.3`의 macOS borderless 창은 최대화 판정 시 해당 창의 `visibleFrame` 비교를, 실행 시 `NSScreen::mainScreen().visibleFrame()`을 비동기로 참조한다.
  - 따라서 **보조 모니터에서 최대화 상태로 종료 → 같은 보조 모니터에 최대화 복원 → 복원 버튼 클릭 시 직전 일반 프레임 복귀** 시나리오를 필수 출시 게이트로 포함한다.
- **작업 표시줄 · 흰 띠 정책**:
  - Windows 최대화 시 작업 표시줄(고정/자동 숨김/상하좌우 위치) 침범 여부는 **클라이언트 가시 영역 기준**으로 판정한다.
  - 다크 테마 상단 1px 흰 띠 발생 여부는 일반/최대화 상태 및 `.shadow(...)` 설정을 분리하여 실기 검증한다.

### 3.4 Capability 및 패키지 경계 규칙
- **신규 파일**: `apps/screen-ink/src-tauri/capabilities/settings.json`
  - `"windows": ["ink-settings"]`
  - `"permissions": ["core:window:allow-toggle-maximize"]`
  - (`default.json`의 기존 `windows` 목록 및 권한은 불필요하게 넓히지 않는다.)
- **패키지 의존성 격리**:
  - `@screen-ink/ui`는 `@tauri-apps/api`에 직접 의존하지 않는다.
  - `SettingsWindow.svelte` props 확장:
    - `fluid?: boolean` (기본 `false` — Preview의 `900×600` 고정 호환 유지)
    - `maximized?: boolean` (기본 `false`)
    - `onToggleMaximize?: () => void` (미전달 시 최대화 버튼 미표시 또는 비활성, Preview에서는 크기 토글 데모 연결 가능)
    - `onClose?: () => void` (기존 유지)
  - `App.svelte`의 `view === 'settings'` 분기에서만 `getCurrentWindow()`로 `maximized` 상태를 구독하고 `toggleMaximize()` 콜백을 주입한다.
  - **금지 사항**: `App.svelte` 팝오버(`view === 'popover'`)에 있는 `ResizeObserver → win.setSize()` 패턴을 설정 창에 절대 적용하지 않는다(OS 드래그와 DOM 측정 간 크기 루프 방지).

### 3.5 키보드 리사이즈 & 접근성
- `[최대화/복원]`·`[닫기]` 버튼은 `Tab` 순서에 포함되고, 명확한 `aria-label` 및 `:focus-visible` 링(`.ink-focus`)을 가진다.
- Windows 프레임리스 창에서 `Alt+Space` 시스템 메뉴의 `크기 조정`이 실제로 키보드 방향키로 동작하는지 실기 검증한다. OS 기본 경로가 프레임리스 창에서 차단될 경우에만 창 메뉴/단축키를 통한 방향키 크기 조정(`10px`/`1px`, `Enter` 확정, `Esc` 취소) 보조 경로를 제공한다.

---

## 4. 창 배치 영속화 · 멀티모니터 · 혼합 DPI 복구 (`sections["window"]`)

### 4.1 저장소 구조 및 소유권 (무오염 · 무부작용)
- **저장 위치**: `settings.json` v3 루트 안의 독립 섹션 `sections["window"]` ([ink-store/src/lib.rs](../../../crates/ink-store/src/lib.rs#L151-L168)의 `save_section("window", &data)` 그대로 활용, `SettingsStore` 트레이트 변경 불필요).
- **초기 로드**: `InkService::new`([service.rs](../../../crates/ink-app/src/service.rs#L254-L295))에서 `/sections/history/data`를 읽는 것과 동일하게 `/sections/window/data`를 읽어 메모리에 보관한다.
- **단일 소유권**: 반드시 `InkService`가 소유한 **동일한 `ports.store`(`JsonFileStore`) 인스턴스**를 통해서만 읽고 쓴다. 두 번째 `JsonFileStore` 인스턴스 생성은 엄격히 금지한다(오래된 메모리 캐시로 `settings`·`history` 섹션을 덮어쓰는 데이터 유실 방지).
- **미래 스키마 `readonly` 가드**: `LoadError::NewerSchema(v)`로 `InkService.readonly == true`가 된 경우 창 배치 섹션의 디스크 저장도 차단한다(`JsonFileStore::save_section`이 `schemaVersion`을 `3`으로 되돌리는 사고 방지).
- **읽기 전용 포터블 / 쓰기 실패 환경**: 디스크 쓰기 실패 시 오류를 무시하고 현재 프로세스 메모리에만 마지막 배치를 유지하며 설정 창은 정상 개폐된다.
- **무부작용 보장**: 창 배치 저장은 `update_setting`을 사용하지 않고 전용 서비스 메서드로 구현한다. 창 이동/크기 변경만으로는 다음이 절대 발생하지 않아야 한다:
  - `InkState` 전체 브로드캐스트 (`Notifier::state`)
  - `undo` 스택 기록 (`Ctrl+Z` / `Cmd+Z` 대상 아님)
  - `sections.settings.revision` 증가
  - 전역 단축키 재등록 또는 설정 세션 재시작

### 4.2 데이터 스키마 (`sections.window.data`)
```json
{
  "version": 1,
  "settings": {
    "width": 900,
    "height": 600,
    "offsetX": 210,
    "offsetY": 120,
    "maximized": false,
    "monitor": {
      "name": "\\\\.\\DISPLAY1",
      "workWidthPhys": 1920,
      "workHeightPhys": 1040,
      "posXPhys": 0,
      "posYPhys": 0,
      "scaleMilli": 1000
    }
  }
}
```
- `width`, `height`: 일반(비최대화) 상태의 **논리 클라이언트 크기**.
- `offsetX`, `offsetY`: 대상 모니터 `work_area` 좌상단 기준 **창 외곽(outer) 좌상단의 논리 오프셋**.
  - `(0, 0)`은 유효한 위치이며, 주 모니터 왼쪽/위에 배치된 보조 모니터의 음수 좌표 역시 유효값으로 허용한다.
- `monitor`: 모니터 열거 인덱스나 단일 이름(`name`)에만 의존하지 않고, 이름 + 물리 작업영역 크기 + 물리 위치 + 배율(`scaleMilli`) 복합 단서로 매칭해 동일 모델 듀얼 모니터·재연결 시 오매칭을 줄인다.
- `maximized`: 마지막 창 닫힘/안정 시점의 최대화 여부(`bool`). 최대화 중에도 직전 일반 상태의 `width`, `height`, `offsetX`, `offsetY`는 덮어쓰지 않고 보존한다.
- **최소화 판정**: `(0, 0)` 또는 `(-32000, -32000)` 같은 좌표 휴리스틱 대신 OS의 `is_minimized()` 및 유효 크기(`> 0`) 검사로 판정한다.

### 4.3 이벤트 코얼레싱 · 잠금 안전 · 세대(Generation) 토큰
- **메모리 내 정상 프레임 추적**:
  - Rust 어댑터가 창별 상태(`last_normal_frame`, `maximized`, `dirty`, `generation: u64`)를 유지한다.
  - `WindowEvent::Moved`, `Resized`, `ScaleFactorChanged` 수신 시 최대화/최소화/복원 적용 중인 중간 사각형은 `last_normal_frame`을 덮어쓰지 않는다.
- **300ms 디바운스 & 중복 쓰기 방지**:
  - 연속 드래그 중에는 파일 쓰기(`JsonFileStore::write_atomic` + `sync_all`)를 절대 수행하지 않는다.
  - 마지막 변경 후 `300ms` 경과 시 직전 디스크 기록값과 실제로 달라진 경우에만 `sections["window"]`에 1회 기록한다.
- **잠금 안전 (`run_on_main_thread` 재진입 방지)**:
  - `tauri-runtime-wry 2.12.5`의 `run_on_main_thread`는 이미 메인 스레드에서 호출되면 큐에 넣지 않고 즉시 동기 실행한다.
  - 따라서 `on_window_event` 콜백 내부에서 `Ink` 뮤텍스를 직접 잠근 채 창 조회를 중첩하지 않도록, 이벤트 콜백은 가벼운 상태/스냅숏 후보만 갱신하고 **메인 스레드 창 조회 → `Ink` 잠금 및 섹션 저장** 순서를 엄격히 분리한다.
- **세대(Generation) 토큰 & 종료 Flush**:
  - `open_settings_with`로 새 창을 생성할 때마다 `generation`을 `1` 증가시킨다. 지연된 `300ms` 디바운스 타이머는 자신의 `generation`이 현재 창과 일치할 때만 저장을 수행한다(빠른 닫기 → 재오픈 경쟁 차단).
  - `WindowEvent::CloseRequested`, `settings.close` 액션, 앱 명시 종료(`RunEvent::ExitRequested { code: Some(_), .. }` / `RunEvent::Exit`) 시 `Destroyed` 이전(창 핸들 유효 시점)에 미저장 dirty 스냅숏을 즉시 1회 flush한다(이미 동일 값이 저장됐으면 중복 기록 생략).

### 4.4 창 복원 순서 & 화면 변경 대응
1. **초기 생성 시**:
   - `sections.window`가 없거나 JSON 손상/형식 불일치 시: 해당 섹션만 기본값(`900×600`, 주 모니터 중앙, `maximized: false`)으로 폴백(일반 설정·단축키는 유지).
   - 유효한 배치가 있을 때:
     1. 연결된 모니터 목록에서 복합 단서로 대상 모니터 탐색.
     2. **매칭 실패 또는 모호한 경우**: 주 모니터 `work_area` 중앙으로 복구(저장된 `width`, `height`는 주 모니터 가용 영역으로 클램프).
     3. **매칭 성공 시**: 대상 모니터의 현재 배율(`scale_factor`)을 기준으로 논리 클라이언트 크기 및 외곽 오프셋을 환산 → **클라이언트 크기로 생성하고 외곽 크기 기준 `work_area` 내로 클램프**(제목 드래그 영역·창 제어 버튼·본문이 항상 화면 내에 들어오도록 보장).
     4. `maximized == true`였다면 일반 프레임을 먼저 세팅한 뒤 네이티브 최대화를 적용하고 창을 표시한다(복원 시 직전 일반 크기로 정확히 돌아가기 위함).
2. **이미 열린 창 재호출 (`unminimize → show → focus`)**:
   - 사용자가 열어 둔 채 이동/조절한 현재 창 위치·크기를 디스크 저장값으로 되감지 않는다.
3. **창이 열린 동안 모니터 분리 (`DisplayChange`)**:
   - 기존 `listen_system_events` → `SystemEvent::DisplayChange` 경로에서 설정 창이 열려 있으면 현재 창 프레임이 연결된 어느 모니터 작업 영역에도 충분히 보이지 않을 때 주 모니터 작업 영역 내로 자동 복구한다.
4. **macOS 혼합 배율 좌표 일관성**:
   - macOS는 [crates/ink-platform-macos/src/window.rs](../../../crates/ink-platform-macos/src/window.rs)에 이미 존재하는 `Space`, `frame_phys`, `place_rect` 기반 좌표 변환 규칙과 동일한 기준을 저장·복원 양쪽에 사용해 혼합 Retina/비Retina 모니터 왕복 시 누적 이동이나 오차를 방지한다.

### 4.5 데이터 격리 & 개인정보 경계
- `settings.export`([settings.rs](../../../crates/ink-domain/src/settings.rs#L217)) · `apply_import` · `reset_all`([service.rs](../../../crates/ink-app/src/service.rs#L1319)) · `undo`: `sections["window"]`를 내보내지 않고 덮어쓰지도 않으며 초기화/가져오기/되돌리기 시에도 사용자의 창 배치를 보존한다.
- **진단 ZIP(`exportDiagnostics`) & 로그**: 기존 진단이 수집하는 `environment.json`의 현재 모니터 레이아웃과 별개로, **새로 저장한 `sections["window"]`의 창 좌표·모니터 식별 단서가 `settings.json` 진단 사본이나 앱 로그에 유출되지 않도록** `sanitize_settings_for_diag` 및 로그 정책을 검증한다.

---

## 5. 반응형 레이아웃 아키텍처 (5구간 Container Queries)

### 5.1 컨테이너 구조 및 Preview 공존 원칙
- **루트 컨테이너**:
  - `SettingsWindow.svelte`의 `.ink-settings-win`:
    - `fluid = false` (기본값, 기존 Preview `900×600` 기준샷 호환): `width: 900px; height: 600px;` 유지.
    - `fluid = true` (실제 앱 `App.svelte` 및 반응형 Preview 모드): 부모가 `100vw × 100vh`(또는 지정 테스트 프레임)의 명시적 크기를 제공하고, `.ink-settings-win`은 `width: 100%; height: 100%; container: settings-win / size;`.
- **본문/행 컨테이너**:
  - CSS Container Query 명세상 컨테이너 자신은 자기 쿼리 규칙의 대상이 될 수 없으며, Svelte scoped CSS 경계를 존중해야 한다.
  - 따라서 `settings-win / size`는 직계/하위 영역(사이드바·헤더·페이지 레이아웃)을 제어하고, `.ink-main` 또는 각 페이지 스크롤 컨테이너 내부 콘텐츠 래퍼에 `container: settings-main / inline-size;`를 두며, `Row`·`Banner` 등 재사용 컴포넌트는 자기 내부 컨테이너/가용폭 또는 명시적 의미 prop에 기반해 각 컴포넌트 파일 내부에서 스타일을 선언한다.

### 5.2 5구간 브레이크포인트 및 레이아웃 규칙 (논리 px)
> **하한 미달 폴백**: `560px × 440px` 미만(저해상도/고배율 클램프 상황)에서도 가장 좁은 규칙(`W < 700`, `H < 520`)이 그대로 연속 적용되어 가로 넘침 없이 스크롤로 도달 가능해야 한다.

| 구간 | 조건 (`settings-win`) | 사이드바 (`.ink-sidebar`) | 본문 · 헤더 · 그리드 · 행 동작 |
|---|---|---|---|
| **Compact** | `W < 700` | **`58px` 아이콘 레일** (`padding: 12px 6px`, 브랜드 아이콘만 표시, 검색 아이콘 버튼, 탭 아이콘 + 호버/포커스 툴팁, 접근성 이름 `aria-label` 유지, 하단 `정보` 아이콘 고정) | - 헤더 좌우 패딩 축소(`14px var(--ink-win-controls-reserve) 10px 16px`), `ShortcutsPage` 헤더 2줄 wrap 허용<br>- 프리셋 카드(`ShortcutPresetPicker`) `1열` (`W < 640` 또는 `main < 480`), `HelpPage` 카드 `1열`<br>- 긴 컨트롤 `Row` 2단 스택<br>- `Banner` 텍스트·액션 줄바꿈 허용 |
| **Medium** | `700 ≤ W < 860` | **`164px` 축소 사이드바**, 검색 입력 내 `Ctrl+K` 배지 숨김, 브랜드/탭 패딩 소폭 압축 | - `ShortcutsPage` 프리셋: `3열` 유지(여백 압축)하되 본문 가용폭 부족 시 `2열/1열` 전환<br>- `HelpPage`: `2열` 유지<br>- **행 2단 스택 기준**: `W=700`에서 `main=536px`(좌우 패딩 `46px` 제외 콘텐츠 폭 ~`490px`)이므로, **`main < 520px`가 아니라 실제 행/본문 콘텐츠 가용폭(`≤ 490px` 또는 행 자체 `inline-size ≤ 460px`) 기준**으로 긴 컨트롤 행을 2단 스택한다. |
| **Standard** | `860 ≤ W < 1120` | **`196px` 기본 사이드바** | - **현재 `900×600` 시각 디자인 100% 보존.**<br>- 시각 회귀에서 허용되는 유일한 차이는 우측 상단 `[최대화/복원]` 버튼 추가 및 헤더 우측 예약 폭 확장뿐이다. |
| **Wide** | `W ≥ 1120` | **`clamp(196px, 18cqw, 232px)`** 유동 확장 | - **가독성 최대폭 제한**: 스크롤 영역(`.ink-page-body`, `.ink-info-body`) 바깥이 아니라 **그 안쪽 콘텐츠 래퍼**에 `max-width` 적용(스크롤바는 창 우측 가장자리 유지).<br>- 일반 탭(`Shortcuts`, `Capture`, `DrawZoom`, `General`, `Info`) 콘텐츠 `max-width: 880px`<br>- `HelpPage` 그리드 `max-width: 1080px`, 실제 가용폭에 카드 3개가 들어갈 때 `3열` 자동 확장 |
| **Short** *(직교 보조)* | `H < 520` *(4개 폭 구간 모두에 중첩)* | - 사이드바 항목 최소 클릭 높이(`31px`) 보존 + **`overflow-y: auto`** 허용해 하단 `정보` 탭 잘림 방지<br>- 브랜드/검색 상하 여백만 압축 | - 헤더 상하 패딩 압축(`12px ... 8px`)<br>- **검색 팝오버 위치**: 사이드바 내부에 `overflow-y: auto`가 걸리면 `286px` 팝오버가 잘리므로 **검색 팝오버를 스크롤되는 사이드바 바깥(`.ink-settings-win` 직계/형제 레이어)에 배치**하고 `max-height: min(310px, calc(100cqh - 100px))` 동적 제한.<br>- 본문 마지막 컨트롤·푸터까지 세로 스크롤로 100% 도달 가능. |

### 5.3 컴포넌트 · 6개 탭 · 검색 세부 설계

#### 5.3.1 `Row.svelte` 및 `Banner.svelte`
- **`Row.svelte`** ([Row.svelte](../../../packages/ink-ui/src/lib/components/Row.svelte)):
  - 현재 클릭 가능(`clickable`) 분기와 일반 분기 각각에서 `{@render children?.()}`를 직접 렌더링하므로, 두 분기 모두 공통 `.ink-row-control` 래퍼로 감싸 일관된 정렬·줄바꿈 규칙을 적용한다.
  - 긴 컨트롤을 가진 호출부(다중 `Segmented`, `Slider`, `TemplateBox`, `BoardPreview`, `Chips`, 복수 버튼 `InlineActions`)에 **`stackOnNarrow={true}`** 같은 의미 있는 prop을 부여하고, 실제 1단↔2단 전환은 CSS 컨테이너 쿼리(행 가용폭)로 처리한다.
  - 짧은 컨트롤(`Switch`, 단일 짧은 `[열기]`/`[변경]` 버튼, 단일 키캡) 행은 `560px` 폭에서도 불필요하게 2단으로 떨어지지 않고 1줄을 유지하되, 라벨이 극단적으로 길면 말줄임 대신 `white-space: normal` 줄바꿈을 허용해 텍스트 손실을 막는다.
- **`Banner.svelte`** ([Banner.svelte](../../../packages/ink-ui/src/lib/components/Banner.svelte)):
  - 현재 `.ink-banner-text`의 `white-space: nowrap; text-overflow: ellipsis`를 좁은 폭(또는 `container-type: inline-size` `< 500px`)에서 `white-space: normal; overflow: visible`로 풀고, `.ink-banner-actions`도 필요 시 다음 줄로 자연스럽게 배치되어 경고/충돌 문구와 버튼이 잘리지 않게 한다.

#### 5.3.2 6개 탭별 반응형 전수 체크리스트
1. **단축키 (`ShortcutsPage.svelte`, `ShortcutPresetPicker.svelte`)**:
   - 헤더: `flex-wrap: wrap` 지원(제목 + `[PDF로 받기]` + `[어디서나 | 화면 안]` 탭), 우측 창 컨트롤 영역과 절대 겹치지 않게 `padding-right` 확보.
   - 추천 묶음 카드: `3열` → 가용폭 부족 시 `2열`/`1열` 자동 전환, 미리보기 행(`.ink-preset-diff-row`) 좁은 폭 줄바꿈, 적용 완료 배너 버튼 줄바꿈.
   - 단축키 행: 녹화 중 안내(`sub`)·오류(`error`)·추천 칩(`.ink-row-suggestions` `flex-wrap: wrap`) 좁은 폭 넘침 방지.
2. **캡처·녹화 (`CapturePage.svelte`)**:
   - **결함 수정**: `.ink-chips`의 `flex-wrap: nowrap` → **`flex-wrap: wrap`** 변경, `justify-content: flex-end`(2단 시 좌측 정렬) 및 긴 앱 이름 칩 안전 표시.
   - `.ink-template-box` / `.ink-text-input`: 고정 `174px`/`260px` → `width: min(260px, 100%)` 유동폭, `.ink-template-preview` `max-width: 100%` 말줄임 + `title` 유지.
   - `Segmented`(캡처 결과 3항목, 30/60fps) 및 폴더 `[열기][변경]`·마이크 `[변경]+Switch` 좁은 폭 안전 배치.
3. **그리기·확대 (`DrawZoomPage.svelte`)**:
   - 펜 색 6개 스와치: `flex-wrap: wrap` 안전장치.
   - 펜 굵기 슬라이더: `.ink-slider` `width: clamp(104px, 30cqi, 150px)`.
   - 하위 행(`.ink-row-sub-item`) 들여쓰기(`28px`) 및 연결선(`::before`)이 2단 스택 전환 시에도 어긋나지 않게 상하 정렬 보정.
   - 시작 배율 `Segmented` 5옵션(`1.25 / 1.5 / 1.75 / 2 / 3`), 칠판 미리보기 2장(`.ink-board-previews` `flex-wrap: wrap` 또는 축소) 좁은 폭 대응.
4. **일반 (`GeneralPage.svelte`)**:
   - 체크업 헤더(`.ink-checkup-head`) 긴 영문/한글 문구 줄바꿈 허용.
   - 진단 번들(`단축키 포함` 체크박스 + `[진단 묶기]` 버튼), 설정 `[내보내기][가져오기]`, 언어/테마/테두리 `Segmented` 2단 대응.
   - 가져오기 미리보기 목록(`.ink-import-row`): 키캡/값 차이가 길 때 줄바꿈 허용.
5. **사용 설명서 (`HelpPage.svelte`)**:
   - 카드 그리드: 좁은 폭 `1열` → 기본 `2열` → Wide 가용폭 충분 시 `3열`(`max-width: 1080px`).
6. **정보 (`SettingsWindow.svelte` info 탭)**:
   - 오픈소스 폰트·아이콘·라이브러리 긴 `sub` 문구 줄바꿈(`stackOnNarrow`) 및 하단 `MakerCredit` 여백 확보.

#### 5.3.3 Compact 검색 UX & 키보드·스크린리더
- **단일 검색 상태 및 포커스 흐름**:
  - Compact(`W < 700`)에서는 사이드바에 돋보기 아이콘 버튼만 표시한다.
  - 아이콘 클릭 또는 `Ctrl+K` / `Cmd+K` 입력 시:
    1. 먼저 검색 패널/오버레이를 열고(`searchOpen = true`),
    2. `await tick()` 이후 **현재 표시 중인 단일 `<input>`**에 `focus()` + `select()`를 수행한다.
- **키보드 내비게이션 & `Esc` 우선순위**:
  - `ArrowDown` / `ArrowUp`: 결과 목록 순환 탐색, `aria-activedescendant` 및 `aria-controls`로 스크린리더에 활성 결과 전달.
  - `Enter`: 선택 항목 탭 전환 + 스크롤 + 반짝임 강조(`jumpToSetting`).
  - `Escape`: ① 검색어가 있으면 검색어 비움, ② 검색어가 비어 있으면 검색 패널만 닫고(창 자체는 닫지 않음 — `e.stopPropagation()`), **Compact에서 닫힐 때는 사이드바 검색 트리거 버튼으로 포커스 복귀**.
  - 기존 가드 유지: 단축키 녹화 중(`isRecordingShortcut`), 첫 실행 시트(`firstRunOpen`), 포털 모달 열린 상태(`[data-dialog-content]`)에서는 `Ctrl+K` 가로채기 비활성화.

### 5.4 포털 모달 5개 표면 반응형 규칙
대상 5개 표면: `FirstRunSheet`(본체 다이얼로그 + 건너뛰기 확인 다이얼로그), `ConflictHowtoModal`, `HelpGuideModal`, `Sheet`.
- **포털 제약**: `bits-ui`의 `Dialog.Portal`은 `document.body`에 마운트되므로 조상 `@container settings-win`을 참조할 수 없다(`cqw`/`cqh` 사용 금지).
- **외곽 및 세로 스크롤 표준(`HelpGuideModal` 기준 통일)**:
  - `width: min(<모달기본폭>, calc(100vw - 28px)); width: min(<모달기본폭>, calc(100dvw - 28px));`
  - `max-height: calc(100vh - 28px); max-height: calc(100dvh - 28px);` (또는 각 모달 상한 `min(620px, calc(100dvh - 28px))`)
  - `display: flex; flex-direction: column;`
  - 헤더·푸터 `flex: none;` 고정, 본문 래퍼 `flex: 1; min-height: 0; overflow-y: auto;` 적용(긴 가져오기 변경 목록 + 경고, 혹은 `H=440` 짧은 창에서도 확인/닫기 버튼이 절대 잘리지 않음).
- **모달 내부 컨테이너 쿼리**:
  - 각 대화상자 콘텐츠 루트에 `container-type: inline-size;` 선언.
  - `FirstRunSheet`: 3열 핵심 기능 카드(`.ink-first-pillars`)는 모달 폭이 좁을 때 `1열`로 전환, `ShortcutPresetPicker` `compact` 프리셋 3열 역시 좁은 모달 폭에서 `1열` 전환.
  - `HelpDiagram`: 좁은 폭에서 3단계 노드/화살표 간격 압축 또는 줄바꿈 안전 처리.

---

## 6. 영향 파일 및 구현 로드맵 (승인 후 진행)

| 단계 | 작업 내용 | 주요 대상 파일 |
|---|---|---|
| **Phase 1** | 창 리사이즈/최대화 활성화, 최소 크기, `settings.json` capability 분리, `App.svelte` 단일 `maximized` 구독·props 주입 | [lib.rs](../../../crates/tauri-plugin-screen-ink/src/lib.rs), `apps/screen-ink/src-tauri/capabilities/settings.json` *(신규)*, [App.svelte](../../../apps/screen-ink/src/App.svelte) |
| **Phase 2** | `sections["window"]` 스키마·클램프 순수 로직, `InkService` 단일 store 무부작용 저장/로드, 300ms 디바운스·세대 토큰·종료 flush, 모니터 분리/`DisplayChange` 복구, macOS 좌표 변환 일원화 | `crates/ink-domain/` *(배치 모듈)*, [service.rs](../../../crates/ink-app/src/service.rs), [lib.rs](../../../crates/tauri-plugin-screen-ink/src/lib.rs), [window.rs](../../../crates/ink-platform-macos/src/window.rs) |
| **Phase 3** | 5구간 Container Query, 우측 상단 창 컨트롤 & 헤더 예약 폭, Compact 검색 오버레이(사이드바 밖 형제 레이어), `Row`/`Banner`/6개 탭 반응형, 5개 포털 모달 스크롤·컨테이너 쿼리 | [SettingsWindow.svelte](../../../packages/ink-ui/src/lib/screens/SettingsWindow.svelte), [ShortcutsPage.svelte](../../../packages/ink-ui/src/lib/screens/ShortcutsPage.svelte), [CapturePage.svelte](../../../packages/ink-ui/src/lib/screens/CapturePage.svelte), [DrawZoomPage.svelte](../../../packages/ink-ui/src/lib/screens/DrawZoomPage.svelte), [GeneralPage.svelte](../../../packages/ink-ui/src/lib/screens/GeneralPage.svelte), [HelpPage.svelte](../../../packages/ink-ui/src/lib/screens/HelpPage.svelte), [Row.svelte](../../../packages/ink-ui/src/lib/components/Row.svelte), [Banner.svelte](../../../packages/ink-ui/src/lib/components/Banner.svelte), [ShortcutPresetPicker.svelte](../../../packages/ink-ui/src/lib/components/ShortcutPresetPicker.svelte), [Sheet.svelte](../../../packages/ink-ui/src/lib/components/Sheet.svelte), [HelpGuideModal.svelte](../../../packages/ink-ui/src/lib/components/help/HelpGuideModal.svelte), [HelpDiagram.svelte](../../../packages/ink-ui/src/lib/components/help/HelpDiagram.svelte), [FirstRunSheet.svelte](../../../packages/ink-ui/src/lib/screens/FirstRunSheet.svelte), [ConflictHowtoModal.svelte](../../../packages/ink-ui/src/lib/screens/onboarding/ConflictHowtoModal.svelte) |
| **Phase 4** | 가변 크기 Preview 모드 추가(기존 `900×600` 보존), QA 스냅숏/DOM 감사 스크립트 보완, Rust/JS 자동 테스트 | [Preview.svelte](../../../packages/ink-ui/src/preview/Preview.svelte), [qa-snapshots.mjs](../../../scripts/qa-snapshots.mjs), Rust/JS 테스트 파일 |

---

## 7. 출시 수락 기준 (Acceptance Criteria) & QA 보완 요건

### 7.1 출시 수락 기준 (`AC-1` ~ `AC-7`)

| ID | 영역 | 통과 조건 |
|---|---|---|
| **AC-1** | **8방향 리사이즈** | Windows 10, Windows 11, 지원 하한 macOS 14 및 검수 대상 최신 macOS에서 상·하·좌·우·네 모서리를 각각 잡아 확대·축소한다. 반대편 변은 고정되고 포인터가 창 밖을 지나도 드래그가 유지되며, 버튼을 놓으면 즉시 끝난다. 모달이 열린 상태에서도 네이티브 경계로 창 크기를 조절할 수 있고 뒤쪽 컨트롤이 눌리지 않는다. |
| **AC-2** | **최대화 · OS 창 장식** | 헤더 더블클릭 1회당 상태가 정확히 1회 토글된다. 버튼, OS 경로(Snap 등), 복원 후 버튼 이름·아이콘·`border-radius`가 일치한다. 최대화 중 경계 드래그로 크기가 변하지 않는다. Win10/11 작업 표시줄(고정·자동 숨김), 보조 화면, Win11 Snap/복원, macOS Dock·메뉴 막대·보조 화면에서 창 컨트롤과 본문 끝이 가려지지 않는다. 다크 테마에서 예기치 않은 상단 흰 띠가 없다. |
| **AC-3** | **지속성 · 좌표 · 종료** | 일반 창 이동·크기 변경 직후 300ms 이내 닫기, 최대화 상태 닫기, 최소화 후 종료, 트레이 `[끝내기]`, 빠른 닫기·재오픈, 이미 열린 창 재호출(`settings.open`)을 검증한다. 동일 DPI 재시작에서 일반 프레임은 좌표 환산 반올림 오차 이내로 복원되며, 최대화 복원 후에도 직전 일반 크기로 돌아간다. |
| **AC-4** | **멀티모니터 · DPI 변화** | Windows 100/125/150/200%, macOS Retina↔비Retina, 주 모니터 왼쪽/위의 음수 좌표, `(0,0)`, 주 화면 교체, 창이 열린 동안·닫힌 동안의 모니터 분리, 작업 영역보다 큰 저장값 및 최소 크기 미만 작업 영역을 검증한다. 화면이 사라지면 보이는 주 화면으로 복구되며 제목·창 버튼·본문에 접근할 수 있다. 왕복 이동 시 위치/크기가 누적 드리프트하지 않는다. |
| **AC-5** | **저장 격리 · 보안** | `window` 섹션 부재·손상·미래 스키마(`readonly`)·읽기 전용 폴더·쓰기 실패에서도 창이 정상 개폐된다. 일반 설정 변경과 창 배치 저장이 겹쳐도 어떤 값도 유실되지 않는다. 창 이동/크기 조절만으로는 `undo` 항목과 `sections.settings.revision`이 증가하지 않는다. `export`, `import` 미리보기/적용, `reset_all`, `Ctrl/Cmd+Z`에서 배치 섹션 격리 및 진단 ZIP/로그 내 창 좌표·모니터 식별자 비유출을 확인한다. |
| **AC-6** | **반응형 UI · 접근성** | `560×440`, 폭 경계 양쪽(`699/700`, `859/860`, `1119/1120`), 높이 경계(`519/520`), `900×600`, Wide 대형 화면과 `Short` 중첩 조합에서 6개 탭·5개 포털 모달 표면을 검수한다. 한/영, 라이트/다크, 긴 경로·다수 제외 앱 칩·충돌 문구에서 전체 창 가로 스크롤, 창 버튼 겹침, 도달 불가능한 액션이 0건이어야 한다. 중첩 모달의 `Tab`/`Esc`는 최상위 다이얼로그에서 처리되고 닫히면 원래 컨트롤로 포커스가 복귀한다. Compact 검색 열기·이동·닫기 포커스 흐름이 유지된다. |
| **AC-7** | **성능 · 회귀 안전성** | 연속 대각선 드래그 중 프레임당 디스크 쓰기, `InkState` 전체 브로드캐스트, 페이지 재마운트, `ResizeObserver → setSize()` 루프가 없어야 한다. 리사이즈 중 현재 선택 탭·스크롤 위치·입력 중인 값이 유지된다. 연속 변경이 멈춘 뒤 마지막 값만 1회 기록하며, 동일 값 닫기 flush는 중복 기록하지 않는다. |

### 7.2 기존 QA 스크립트 한계 및 필수 보완 요건
현재 [qa-snapshots.mjs](../../../scripts/qa-snapshots.mjs)는 아래와 같은 구조적 한계가 있으므로 Phase 4에서 함께 보완해야 `AC-6` 자동 게이트로 신뢰할 수 있다.
1. **고정 뷰포트(`1280×820`, DPR 1)**: 모달의 `vw`/`vh`/`dvw`/`dvh` 동작까지 검증하려면 테스트 대상 창 크기(`560×440`, `699×519`, `700×600`, `859×600`, `860×600`, `900×600`, `1120×700`, `1440×900`)에 맞춰 브라우저 뷰포트도 함께 변경하고, 기존 `900×600` Preview 기준샷은 그대로 보존하는 가변 크기 Preview 모드를 추가한다.
2. **포털 모달 감사 대상 오류 위험**: [qa-snapshots.mjs](../../../scripts/qa-snapshots.mjs#L160)의 `auditDom`은 `document.querySelector('[data-dialog-content], .ink-settings-win')`처럼 첫 번째 DOM 노드를 선택하므로, `body` 포털 순서나 중첩 모달에서 뒤쪽 창/하위 모달을 감사할 수 있다. 열린 **최상위 다이얼로그**를 직접 지정해 감사하도록 보완한다.
3. **실기 전용 항목 분리**: `platform=macos` 쿼리는 UI 문구·키캡 분기만 바꿀 뿐 AppKit을 실행하지 않으므로 `AC-1`~`AC-4`는 Windows/macOS 실제 앱 빌드에서 별도 수동/네이티브 검증으로 완료한다.
