# 슉쇽(ShookShok) `클립보드 붙이기` 크래시 완전 소거 · 수명주기 극도 보강 · 7종 맥 감성 디자인 PRD (v3.1 확정 구현판)

> 한 줄 목표: **macOS 패널 창 닫기 시 발생하는 `KVO + object_setClass` 치명적 `SIGABRT` 크래시를 `TaoPanel` 생성 시점 할당으로 100% 영구 소거하고, 비동기 생성·숨기기/보이기(`pinToggle`)·다중 모니터·메뉴·복사·인코딩 수명주기를 빈틈없이 보강하며, 명칭을 `클립보드 붙이기`로 전면 개편하고 사용자 확정 맥 감성 7종 디자인(`01, 02, 03, 05, 06, 07, 10`)과 설정·혼합 시스템을 완비한다.**

- **문서 상태**: **정식 PRD v3.1 (사용자 확정 7종 선택 반영 · 구현 직결판)**
- **작성일**: `2026-12-01`
- **상위 문서**: [PRD-전역-화면고정-숨기기보이기.md](./PRD-전역-화면고정-숨기기보이기.md) · [PRD.md](../../PRD.md) · [10-design-system.md](../../prd/10-design-system.md)
- **협업 검수**: `codex` **Astra 6.2 xhigh** (`critical:gpt-6.2-astra/xhigh`, 스레드 `20261130T173849-75726c`)
- **인터랙티브 시안**: [clipboard-pin-v1/index.html](../../mockups/clipboard-pin-v1/index.html) (`01, 02, 03, 05, 06, 07, 10` 확정 · `04, 08, 09` 제외)
- **기준 브랜치**: `origin/feat/foundation` (`bfc2cd5` 이후 작업)

---

## 0. 사용자 확정 결정 및 협업 검수 핵심 요약

### 0.1 사용자 확정 결정 (3대 원칙)
1. **크래시 100% 소거 & 수명주기 극도 보강**: 핀 창 닫기 크래시를 임시 방편이 아닌 **구조적 원인 제거**로 소거하고, 숨기기·보이기(`pinToggle`)와 모든 경합·엣지 케이스를 최고 수준으로 보강한다.
2. **명칭 일괄 개편 (`화면에 고정` → `클립보드 붙이기`)**: PowerToys "항상 위"와 혼동되던 `화면에 고정` 계열 명칭을 **Snipaste식 클립보드/캡처 붙이기** 의미가 직관적으로 드러나는 용어로 전면 개명한다.
3. **macOS `창 항상 위`(`topmost`) 영구 제외 확정**: macOS는 타 앱 프로세스의 `NSWindow.level`을 올리는 공개 API가 없으므로 맥용 창 항상 위 구현은 공식 종료하고(Windows 전용 기능 유지), 두 기능의 용어·아이콘·설정을 완전히 분리한다.

### 0.2 Astra 6.2 xhigh 협업 검수 결론 요약
| 검수 항목 | 초기 가설 | Astra 6.2 xhigh 적대적 검증 결과 | 최종 채택 설계 |
|---|---|---|---|
| **macOS 크래시 수정 방식** | KVO 서브뷰 분리 후 `object_setClass` + 파괴 시 `origClass` 복원 (안 1) | **`objc2 0.6.5` 안전 조건 위반** (`ScreenInkKeyPanel` 부모는 `NSPanel`이고 `TaoWindow`가 아님) + 수명 중 AppKit/VoiceOver/macOS 27 KVO 추가 등록 시 복원 기준 붕괴 + `make_panel` `ptr::eq` 재호출 함정 | **실행 중 창에 대한 `object_setClass` 전 역할 완전 폐기**, 창 생성 시점에 실제 `NSPanel` 선택 (주 경로: Tao/Tauri 생성 명세 확장 / 핀 우선 경로: `NSPanel + WKWebView` 직접 소유) |
| **패널 닫기/파괴 관문** | `pins.rs`에서만 정리 | `w.destroy()`가 `CloseRequested`를 우회하며 `Tao::Drop`과 이중 `close()` 위험, `overlay.rs:601`·`zoom_hud.rs:60`에도 동일 패턴 존재 | **`CloseRequested` 차단 후 단일 관문 파괴** + 전 역할(`Overlay`/`Island`/`Popover`/`RecordFrame`/`Pin`/`ZoomHud`) 일괄 적용 |
| **800ms 워치독** (`71a7850`) | 타임아웃 시 `pin_fit(320, 140)` 호출 | 조기 발동 시 `fit_applied=true`가 되어 늦은 진짜 DOM 실측 결과가 영구 폐기됨 | **`Unmeasured` → `ProvisionalFit` → `MeasuredFit`** 3단계 분리 + 웹뷰 부팅 실패 시 `OpenFailed` 종결 |
| **테마 변경 재측정** | `pin_fit()` 재호출 | `pin_fit()`은 최초 `anchor_cursor`에서 다시 배치해 사용자가 옮긴 창이 텔레포트됨 | **`pin_reflow(pinId, layoutRevision, w, h)`** 신규 도입: 현재 위치·배율 유지, 크기만 갱신 |
| **우클릭 `hideAll` · PNG · 복사** | 기존 `pin_action` 재사용 | 메뉴 `hideAll`이 토글을 호출해 상태 역전 가능, PNG 워커가 `store.put` 전에 실행돼 캐시 유실, 복사는 실패해도 `✓` 선표시 | **멱등한 `pins.hideAll`**, 메뉴 세션 세대 바인딩, **`store.put` 후 PNG 1회 인코딩**, 복사 IPC 성공 확인 후 `✓` 표시 |

---

## 1. Part 1 — macOS KVO/NSPanel 크래시 100% 영구 소거 & 창 수명주기

### 1.1 크래시 근본 원인 해부 (실증 근거 완비)
- **현장 크래시 로그 3건** (`screen-ink-2026-12-01-021011.ips`, `021141.ips`, `021449.ips`): 모두 macOS 27.2.1 (`26B131`) 메인 스레드에서 `tao` `control_flow_end_handler` → `AppState::cleared` → `tauri_runtime_wry::on_window_close` → `tao::Window::drop` 경로로 `fatal runtime error: Rust cannot catch foreign exceptions, aborting` (`SIGABRT`).
- **이중 KVO 불일치 (Swift 단독 재현으로 2건 모두 입증)**:
  1. **WebKit KVO (`contentLayoutRect`, `titlebarAppearsTransparent`)**: `builder.build()` 시 `WKWebView`가 붙으면서 `WKWindowVisibilityObserver`가 `TaoWindow`에 KVO를 걸어 `isa`가 `NSKVONotifying_TaoWindow`로 바뀐다. 이후 [window.rs](file:///Users/bodyking/Desktop/Architecture/screen-ink/crates/ink-platform-macos/src/window.rs#L98-L120) `make_panel`이 `AnyObject::set_class(w, ScreenInkKeyPanel)`을 호출해 KVO 동적 서브클래스 체인을 덮어쓰면, [pins.rs](file:///Users/bodyking/Desktop/Architecture/screen-ink/crates/tauri-plugin-screen-ink/src/pins.rs#L401) `w.destroy()` → `InnerWebView::drop` → `removeFromSuperview()` 시 `NSRangeException`이 발생한다.
  2. **AppKit 기본 KVO (`_windowLayerContext`)**: `WKWebView`가 전혀 없는 새 `NSWindow`도 초기화 시 AppKit `NSKVOForwarder`가 `_windowLayerContext` KVO를 등록한다. 따라서 서브뷰 분리만으로는 해결되지 않으며 `dealloc` 시 `-[NSWindow dealloc]` → `_NSKVOPerformWithDeallocatingObservable`에서 동일한 `NSRangeException`이 재발한다.
- **왜 우회 패치(안 1·안 2)를 버리고 근본 제거를 선택하는가**:
  1. `ScreenInkKeyPanel`의 슈퍼클래스는 `NSPanel`이고 `TaoWindow`가 아니므로, `objc2 0.6.5` `AnyObject::set_class`의 상속·메서드·ivar 호환 안전 조건을 위반한다([window.rs](file:///Users/bodyking/Desktop/Architecture/screen-ink/crates/ink-platform-macos/src/window.rs#L76-L110)).
  2. KVO가 `NSKVONotifying_ScreenInkKeyPanel`로 다시 감싼 뒤 `configure()`가 재호출([overlay.rs](file:///Users/bodyking/Desktop/Architecture/screen-ink/crates/tauri-plugin-screen-ink/src/overlay.rs#L584))되면 `std::ptr::eq(w.class(), cls)` 검사가 실패해 새 KVO 클래스를 또 덮어쓴다.
  3. VoiceOver, 입력기, AppKit, macOS 향후 버전이 수명 도중 추가 KVO를 창에 붙일 수 있으므로 런타임 `isa` 교체 자체를 **0으로 제거**해야 영구 무충돌을 보장할 수 있다.

### 1.2 최종 아키텍처: 생성 시점 실제 `NSPanel` 선택 (`object_setClass` 0줄)

일반 `NSWindow`는 `NSWindowStyleMaskNonactivatingPanel` (`1 << 7`)을 무시함이 실증되었으므로(Swift Probe 1: `before=0, after=0`), 전체 화면 앱 위 Space 전환 없는 유틸리티/오버레이/핀 창은 반드시 **태생부터 `NSPanel` 인스턴스**여야 한다. 구현은 저장소 구조에 따라 아래 **주 권고(전 역할 통합)** 를 채택하며, 필요 시 핀만 먼저 격리 적용할 수 있는 대안 경로를 병기한다.

- **주 권고: 전 역할(`Role` 6종) 통합 — `TaoPanel` 생성 명세 확장 (`[patch.crates-io]`)**
- **원리**: `tao::platform_impl::macos::window_delegate::create_window()`가 `TaoWindow`(`NSWindow` 자식)만 하드코딩하는 대신([window_delegate.rs](file:///Users/bodyking/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/tao-0.37.3/src/platform_impl/macos/window_delegate.rs#L230)), Tauri `WebviewWindowBuilder::tabbing_identifier(PANEL_KEY_TAG | PANEL_NOKEY_TAG)`로 센티넬 태그를 전달받아(`setTabbingIdentifier`에는 전달하지 않고 가로챔) 처음부터 **`TaoPanel` (`super(NSPanel, NSWindow, NSResponder, NSObject)`, `NSWindowStyleMask::NonactivatingPanel`)** 로 `alloc/init`한다.
- **적용 대상(6개 역할 전수)**:
  | 역할 (`Role`) | 적용 창 | 태그 (`tabbing_identifier`) | `TaoPanel` 키 허용 | 창 층(`level`) | 비고 |
  |---|---|---|---|---|---|
  | `Pin` | `ink-pin-*` | `PANEL_KEY_TAG` | `true` (클릭 시 키 획득) | `3` (`PIN_LEVEL`) | 초기 표시는 `orderFrontRegardless`만(포커스 비탈취) |
  | `Overlay` | `ink-overlay-*` | `PANEL_KEY_TAG` | `true` | `CGShieldingWindowLevel()` | [overlay.rs](file:///Users/bodyking/Desktop/Architecture/screen-ink/crates/tauri-plugin-screen-ink/src/overlay.rs) |
  | `ZoomHud` | `ink-zoom-hud` | `PANEL_NOKEY_TAG` | **`false`** (기존 `Overlay` 오용 정정) | `overlay_level() + 1` | [zoom_hud.rs](file:///Users/bodyking/Desktop/Architecture/screen-ink/crates/tauri-plugin-screen-ink/src/zoom_hud.rs): `focusable(false)`와 일치 |
  | `Island` | `ink-island`, `ink-capture-toast` | `PANEL_NOKEY_TAG` | `false` | `island_level()` | 클릭 중 포커스 탈취 0 |
  | `Popover` | `ink-popover` | `PANEL_KEY_TAG` | `true` | `101` (`POPOVER_LEVEL`) | 그림자 켬 |
  | `RecordFrame` | `ink-rec-frame` | `PANEL_NOKEY_TAG` | `false` | `101` (`POPOVER_LEVEL`) | [rec_frame.rs](file:///Users/bodyking/Desktop/Architecture/screen-ink/crates/tauri-plugin-screen-ink/src/rec_frame.rs) |
  *(일반 창 `SETTINGS`, `ink-timer-*`는 기존 `TaoWindow` 유지)*
- **부수 이득**: [window.rs](file:///Users/bodyking/Desktop/Architecture/screen-ink/crates/ink-platform-macos/src/window.rs)의 비공개 `_setPreventsActivation:` 셀렉터 의존, `panel_class()`, 바이트 패딩 ivar `_screenInkPad*`, `AnyObject::set_class()`를 **코드베이스에서 완전히 삭제**하고, 기존 Tauri IPC·권한·`ink://` 프로토콜·Svelte 뷰 100% 그대로 유지한다.

#### 병기 대안 (서드파티 패치 없이 핀 크래시만 우선 격리 시): 핀 전용 네이티브 `NSPanel` + `WKWebView`
- [freeze.rs](file:///Users/bodyking/Desktop/Architecture/screen-ink/crates/ink-platform-macos/src/freeze.rs#L149-L179) 선례처럼 macOS `PinHost` 어댑터가 `NSPanel::initWithContentRect_styleMask_backing_defer`와 `WKWebView` (`WKURLSchemeHandler` + `WKScriptMessageHandler`)를 직접 소유한다.
- 단, Tauri IPC(`pinInfo`/`pinAction`/`pinZoom`/`pinFit`/`updateSetting`)와 `ink://localhost/pin/<id>` 프로토콜·글꼴·다국어를 핀 전용 브리지로 재연결해야 하며 `overlay.rs:601` 모니터 분리 파괴 문제는 별도 패치가 필요하다. 따라서 **주 권고(전 역할 `TaoPanel`)를 1안으로 채택**한다.

### 1.3 닫기·파괴 단일 관문 불변식
1. **외부 OS 닫기(`⌘W`·창 닫기) 일원화**: `win.on_window_event`에서 `WindowEvent::CloseRequested { api, .. }`를 만나면 **`api.prevent_close()`** 를 호출하고, 서비스(`InkService::pin_close(id)`) 또는 호스트의 단일 닫기 관문 `request_close_pin(id)`만 통과시킨다.
2. **이중 종료 금지**: `tao` macOS `Window::drop`이 이미 `delegate.close()`를 부르므로([tao window.rs:653](file:///Users/bodyking/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/tao-0.37.3/src/platform_impl/macos/window.rs#L653)), 직접 `NSWindow.close()`를 부른 뒤 `w.destroy()`를 연달아 호출하지 않는다.
3. **닫기 전 상호작용 정리 순서**:
   - 상태 전이 `Closing` 기록(이 시점부터 추가 `show`/`fit`/`zoom`/`menu` 차단) → 열린 우클릭 `NSMenu` `cancelTracking` → 진행 중 드래그가 있으면 드래그 종료 콜백 후 → `orderOut(nil)` + `makeFirstResponder(nil)` → 이벤트 루프 다음 틱에서 `w.destroy()` 단 1회 실행.
4. **표시 vs 키 입력 엄격 분리**:
   - 처음 열기 · `pinToggle` 전체 다시 보이기 · `pin_fit` 완료 표시는 **`orderFrontRegardless`만** 호출한다(키 창 획득 금지, 다른 앱 포커스/전체 화면 Space 전환 0).
   - 사용자가 핀 창을 실제 클릭했을 때(드래그/우클릭/클릭)만 비활성 패널(`NonactivatingPanel`)로서 키 패널(`makeKeyWindow`)이 되어 `Esc`·`⌘C`·`⌘W`를 받는다.

---

## 2. Part 2 — 숨기기·보이기(`pinToggle`) 및 핀 전체 수명주기 극도 보강

### 2.1 소유권 모델 & 상태 기계

```
[InkService (상태 SSOT: intended_visible, pin_epoch, resolved_theme_id, layout_revision, content)]
     │  (락 안에서 스냅숏만 읽고, 락 해제 후 커맨드 큐잉)
     ▼
[PinWindowManager (메인 스레드 창 소유자: Opening → Ready(FitStage) → Closing → Closed)]
```

| 단계 | 상태 | 설명 및 전이 가드 |
|---|---|---|
| **생성 중** | `Opening { generation, intended_visible, deferred_fit }` | `open()` 호출 즉시 개수/픽셀 예산 예약. `builder.build()` 또는 메인 스레드 전달 실패 시 **`OpenFailed`** 로 예산/레코드/저장소 전량 롤백. |
| **준비 완료** | `Ready { fit_stage, actual_visible, snapshot }` | `fit_stage`는 **`Unmeasured` → `ProvisionalFit` → `MeasuredFit`** 3단계. `ProvisionalFit`(800ms 워치독)가 먼저 와도 `MeasuredFit`(실제 DOM 측정)을 막지 않는다. 웹뷰 자체가 부팅 실패한 경우 빈 창을 띄우지 않고 `OpenFailed`로 조용히 정리한다. |
| **보임/숨김 판단** | 단일 조정기 (`reconcile(id)`) | **`fit`, 워치독, 디스플레이 변경 이벤트는 창을 직접 `order_front`할 권한이 없다.** 오직 조정기 한 곳만이 `(mode == Idle \| Recording) && intended_visible && panel_ready && (not text \|\| fit_stage != Unmeasured)`가 모두 참일 때만 표시한다. |
| **닫기 중** | `Closing` | `Closing` 진입 후 모든 늦은 `fit`/`zoom`/`menu`/`pinToggle` 메시지 무효화. |

### 2.2 적대적 검수로 발굴한 결함 8종 및 수정 계약
1. **P0 · `Ink` 락 내부 동기 창 조회/이동 제거**:
   - 현재 [capture.rs](file:///Users/bodyking/Desktop/Architecture/screen-ink/crates/ink-app/src/capture.rs#L1499)와 `rescue()`([pins.rs](file:///Users/bodyking/Desktop/Architecture/screen-ink/crates/tauri-plugin-screen-ink/src/pins.rs#L456))가 `Ink::lock()`을 쥔 상태에서 창 좌표 API를 부른다. 비메인 스레드 호출 시 `pins.rs:223` Tauri `outer_position()` 폴백이 메인 스레드 동기 대기로 교착 위험 및 혼합 DPI 오차(50~190pt)를 만든다.
   - **계약**: 메인 스레드 이동/줌/디스플레이 이벤트가 발생할 때마다 `PinStore`에 스냅숏(`rect`, `display_id`, `scale`, `layout_revision`)을 갱신한다. `InkService`는 락 안에서 스냅숏만 읽고, 실제 `rescue`/배치/표시 명령은 **반드시 `Ink` 락을 푼 뒤** 메인 스레드 대기열에 넣는다. macOS에서 `MainThreadMarker::new()`가 `None`이면 Tauri 물리 좌표 폴백을 쓰지 않고 메인 스레드 재실행을 예약한다.
2. **P0 · 비동기 `open()`과 `pinToggle`/`closeAll`/`pin_fit` 경합 차단**:
   - `Opening` 도중 `pinToggle(hide)`가 오면 `intended_visible = false`로 기록 → 뒤늦게 창 생성이 끝나도 숨김 상태로 두고 절대 `order_front`하지 않는다.
   - `Opening` 도중 `close` 또는 `closeAll`이 오면 해당 세대를 폐기 표시 → 창이 늦게 만들어지면 화면에 1프레임도 보이지 않고 즉시 안전 파괴한다.
   - `configure(Role::Pin)` 완료 전에 도착한 `pin_fit`은 `deferred_fit`에 보관했다가 패널 구성 완료 직후 적용한다.
3. **P1 · 부분 숨김 및 `pinToggle` 정책 명확화**:
   - 기존 시험([pin.rs 테스트](file:///Users/bodyking/Desktop/Architecture/screen-ink/crates/ink-platform-fake/tests/pin.rs#L186)) 정책을 고수·정밀화한다:
     - **숨김 N개 상태에서 새 핀 1개 생성**: 새 핀만 `intended_visible = true`(즉시 참조용), 기존 N개는 숨김 유지.
     - **부분 보임(보임≥1 & 숨김≥1)에서 `pinToggle` 실행**: **전부 숨김** (`N+1`개 모두 `false`).
     - **전부 숨김에서 `pinToggle` 실행**: **전부 보임** (`rescue` 선행 후 비활성 표시).
   - **트레이·섬 문구 일관화**: 상태 판정과 개수 집계를 동일 스냅숏 버전에서 산출해 부분 숨김 시에도 `붙이기 {total}개 ({hidden}개 숨김)` 등 실제 상태와 1:1 일치시킨다.
   - **`Capture`/`Draw`/`LiveZoom` 모드 상호작용**: `Capture`/`Draw` 중 `pin`·`pinToggle`은 조용히 `Ignored`. `LiveZoom` 중 숨김 토글/다시 보이기는 모드 유지 + `deferred_show` 보류 후 `Idle`/`Recording` 최종 복귀 시 일괄 표시한다.
   - **`SCShareableContent` 핀 제외 목록**: `set_visible_pin_windows`는 실제 창 표시/숨김이 메인 스레드에서 완료된 뒤의 `actually_visible` 목록으로만 갱신한다.
4. **P1 · 우클릭 메뉴 `hideAll` 역전 버그 및 드래그 경합**:
   - 우클릭 메뉴의 `[모두 숨기기]`(`pin:hideAll:<id>`)가 `toggle_pins_visibility()`를 호출하던 버그([lib.rs](file:///Users/bodyking/Desktop/Architecture/screen-ink/crates/tauri-plugin-screen-ink/src/lib.rs#L3870))를 **멱등한 `pins.hideAll()` (`set_all_visible(false)`)** 로 교체한다. 메뉴가 열린 상태에서 `⌥6`으로 이미 숨겼는데 메뉴 항목을 눌러 다시 보이는 역전 현상을 원천 차단한다.
   - 메뉴 항목 ID에 `pin_epoch`를 함께 묶거나 액션 실행 시 해당 핀/세대 유효성을 검사해 닫힌 뒤 늦게 도착한 `close`/`closeAll` 이벤트를 무시한다.
5. **P1 · macOS 안정 디스플레이 ID & 다중 DPI `rescue` 크기 재계산**:
   - `coords.rs`의 위치 정렬 인덱스 `Monitor.id` 대신 **`CGDirectDisplayID`** 기반 영구 ID와 `layout_revision`을 사용해 모니터 분리/재배치 후 엉뚱한 화면에 붙는 버그를 막는다.
   - `rescue_rect_to_layout()`이 `phys_w × phys_h`만 유지하던 버그([pin.rs](file:///Users/bodyking/Desktop/Architecture/screen-ink/crates/ink-domain/src/pin.rs#L187-L209))를 고쳐, `2×` Retina에서 `1×` 모니터로 구조될 때 **`base_logical × zoom × target_scale`** 로 물리 크기까지 함께 재계산한다.
6. **P1 · 투명 PNG 중복 인코딩 및 메모리 회계 누락 수정**:
   - [pins.rs](file:///Users/bodyking/Desktop/Architecture/screen-ink/crates/tauri-plugin-screen-ink/src/pins.rs#L272-L280)에서 `store.put` **이전에** 스폰되던 PNG 인코딩 워커를 **`store.put` 이후**로 옮기고, 인코딩 중/완료 캐시를 공유(단일 `OnceCell`/`Condvar` 또는 공유 future)하여 HTTP `ink://localhost/pin/<id>` 요청과 중복 인코딩되지 않게 한다.
7. **P1 · 복사 성공 UI 오표시 제거**:
   - [PinView.svelte](file:///Users/bodyking/Desktop/Architecture/screen-ink/packages/ink-ui/src/lib/screens/PinView.svelte#L179-L193)와 [lib.rs](file:///Users/bodyking/Desktop/Architecture/screen-ink/crates/tauri-plugin-screen-ink/src/lib.rs#L3133) / [capture.rs](file:///Users/bodyking/Desktop/Architecture/screen-ink/crates/ink-app/src/capture.rs#L1950): `pin_copy` / `pin_copy_rgb` 실패 시 `Result::Err`를 IPC로 반환하고, `PinView`는 **`await` 성공 시에만 `✓` ("복사됨")를 표시**한다.
8. **P1 · Windows `ShowWindow` · WebView2 가시성 · 포커스 대칭 보강**:
   - [events.rs](file:///Users/bodyking/Desktop/Architecture/screen-ink/crates/ink-platform-windows/src/events.rs#L135) `ShowWindow(SW_HIDE)`의 반환값(이전 가시성)을 실패 코드로 오해하지 않도록 정리하고, `show_raw()` 결과를 로그로 추적한다.
   - 숨김→보이기 전환 시 WebView2 `SetIsVisible(true)`와 부모 HWND `SetWindowPos(HWND_TOPMOST, ..., SWP_NOACTIVATE | SWP_SHOWWINDOW)`를 모두 재확인해 빈 투명 창 현상을 막는다.
   - Windows 우클릭 메뉴는 `focus_raw` 대신 비활성 팝업 메뉴 또는 메뉴 종료 후 직전 전경 복원을 검토해 포커스 침해 최소화.

---

## 3. Part 3 — 명칭 일괄 개편 (`화면에 고정` → `클립보드 붙이기`) & 맥 `topmost` 제외

### 3.1 기능 용어 완전 분리 (PowerToys `창 항상 위`와 0% 혼동)
| 식별자 | 현재 한국어 (현재 영문) | **새 한국어 (권장)** | **새 영문 (권장)** | 비고 |
|---|---|---|---|---|
| 전역 단축키 `pin` (`⌥5` / `Alt+5`) | 화면에 고정 (Pin to screen) | **클립보드 붙이기** | **Paste clipboard to screen** | 핵심 개명 대상 |
| 전역 단축키 `pinToggle` (`⌥6` / `Alt+6`) | 고정 숨기기·보이기 (Show/hide pins) | **붙인 항목 숨기기·보이기** | **Show/hide pasted items** | 직관적 짝 맞춤 |
| 캡처 툴바 `c-pin` (`⌘V` / `Ctrl+V`) | 화면에 고정 / 화면에 고정(핀) | **캡처 붙이기** | **Pin capture** | 클립보드가 아닌 선택 영역 직접 붙이기 구분 |
| 트레이 `tray.item.pinsCount` | 고정 {n}개 | **붙인 항목 {n}개** | **{n} pasted** | |
| 트레이 `tray.item.pinsHidden` | 고정 {n}개 · 숨겨짐 | **붙인 항목 {n}개 · 숨겨짐** | **{n} pasted · hidden** | |
| 트레이·메뉴 `[모두 닫기]` / `[모두 숨기기]` | 모두 닫기 / 모두 숨기기 | **모두 닫기 / 모두 숨기기** | Close all / Hide all | 유지 |
| 핀 창 제목 (`plugin.window.pin`) | 슉쇽 고정 캡처 | **슉쇽 붙인 항목** | **ShookShok Pinned Item** | |
| 핀 UI ARIA (`pin.view.*`) | 화면에 고정한 캡처/텍스트/색상 | **화면에 붙인 캡처/텍스트/색상** | Pasted capture/text/color | 닫기 → `붙인 항목 닫기` |
| 상단 섬 (`island.pin.*`) | 클립보드에 고정할 내용이 없어요 / 고정 {n}개를 숨겼어요 등 | **클립보드에 붙일 내용이 없어요 / 붙인 항목 {n}개를 숨겼어요** 등 | Nothing to paste… / Hid {n}… | 전체 12키 일관 치환 |
| Windows 전용 `topmost` (`Alt+Shift+D`) | 창을 맨 위에 / 창 항상 위 | **창 항상 위** *(유지)* | **Keep window on top** *(유지)* | **macOS 영구 제외** (`mac: null`) |

### 3.2 영향 파일 인벤토리
- **단축키 원본·생성기**: `docs/shortcuts/shortcut-picker.html`, `npm run shortcuts:data` (`catalog-v1.json`, `catalog-en-v1.json`, `defaults-v1.json`), `docs/shortcuts/README.md`
- **한국어·영어 번역 원본**: `packages/ink-ui/src/lib/i18n/areas/{shortcuts,capture,tray,plugin,pin,island,help,icon,page,meta}.{ko,en}.json` → 병합 빌드(`ko.json`, `en.json`)
- **검색·모델·PDF**: `packages/ink-ui/src/lib/models/{settingsSearch,cheatSheet,shortcutLabels,captureToolbar}.js`, `packages/ink-ui/src/lib/pdf/layoutModel.js`
- **macOS `topmost` 제외 유지 검증**: [PRD.md §4.12](../../PRD.md#L230), `GeneralPage.svelte:477` (`platform !== 'macos'`), `layoutModel.js:295`, `settingsSearch.test.js:51`, `defaults-v1.json` `"mac": null`.

---

## 4. Part 4 — 사용자 확정 7종 맥 감성 디자인 규격 & 설정창 선택·혼합 시스템

> 사용자 최종 확정(2026-12-01): **7종(`01, 02, 03, 05, 06, 07, 10`) 구현**, 미선택 3종(`04` Graphite Paper · `08` Ink Editorial · `09` Mono Terminal) 제외.

### 4.1 범용 커버 규격 (텍스트 · 불투명 UI 캡처 · 투명 PNG · 색상 카드)
**"어떤 캡처본이든 텍스트든 세련되고 깔끔한 맥 감성으로 커버"** 하기 위해 3종 콘텐츠 모두에 통일된 광학 규칙을 적용한다.

1. **투명·극단적 배경 대비 이중 림(Dual Optical Rim)**:
   - 모든 **라이트/미색/파스텔 테마**는 외곽 `0 0 0 0.5px rgba(15, 23, 42, 0.12)` 링 + 내부 하이라이트를 가져 순백 화면(`Keynote`) 위에서도 경계가 선명하다.
   - **다크 테마(`obsidian-glass`)** 는 `inset 0 1px 0 rgba(255,255,255,0.16)` + `1px solid rgba(255,255,255,0.15)` 글래스 림을 가져 칠흑 배경(`Midnight Dark`) 위에서도 카드가 배경에 파묻히지 않는다.
2. **텍스트 상한 통일 (DOM vs 도메인 계약 일치)**:
   - 기존 도메인 `TEXT_CARD_MAX_LOGICAL = (480.0, 520.0)`과 CSS(`max-height: 420px`) 불일치를 해소해 **단일 상한 `(480.0, 420.0)`** 으로 통일하고(컴팩트 노트이면서 긴 프롬프트 12~16줄까지 여유롭게 수용, 그 이상은 깔끔한 푸터 `+N줄 더 있음`), 본문은 `13px / line-height 1.56` (`Freesentation`), 코드/스워치는 `IBM Plex Mono`를 쓴다.
3. **이미지 캡처 프레임 3모드 (`pin.imageFrame`)**:
   - `auto` *(기본)*: 불투명 캡처는 광학 섀도 + 미세 1px 스페큘러 림(프레임 최소), 투명 PNG는 호버 시 점선 가이드와 미세 백플레이트로 원본 픽셀 존중. (`studio-window` 선택 시에는 항상 슬림 25px 창 헤더 + 프레임 적용)
   - `theme`: 현재 배정된 디자인의 **4~6px 갤러리 매트 베젤 + 1px 내측 림**(또는 `studio-window`의 25px 미니 창 헤더) + 투명 PNG 자동 체커보드로 어떤 캡처본도 동일한 맥 유틸리티 카드 미학으로 통일.
   - `none`: 순수 이미지 픽셀 + 다층 에어 섀도만.
   - **원본 보존 불변식**: 어느 모드를 쓰더라도 `[복사]`(`⌘C`)·`[저장]`(`⌘S`)은 장식 베젤이나 모서리 라운딩 없이 **원본 캡처/클립보드 픽셀 그대로** 내보낸다.

### 4.2 확정 7종 맥 감성 디자인 카탈로그
참조 시안: [docs/mockups/clipboard-pin-v1/index.html](../../mockups/clipboard-pin-v1/index.html)

| # | 저장 ID (`themeId`) | 한국어 이름 | 영문 이름 | 계열 | 시각 시그니처 & 맥 감성 디테일 | 최적 활용처 |
|---|---|---|---|---|---|---|
| 01 | `frosted-tahoe` | **프로스티드 타호** | Frosted Tahoe | Glass · 라이트 | macOS Liquid Glass 반투명 유리(`blur 26px`) + 상단 1.5px 스페큘러 림 + 사파이어 글로우 도트 | **기본값** · 맥 네이티브 감성 |
| 02 | `obsidian-glass` | **옵시디언 글래스** | Obsidian Glass | Glass · 다크 | 딥 차콜 그라디언트 유리 + 이중 유리 림 + 웜 주황 글로우 도트 + 다크 체커보드 | 다크 앱 위·야간 참고 자료 |
| 03 | `butter-note` | **버터 노트** | Butter Note | Paper · 웜 | Apple Notes × 고급 미색지(`#FFFDF5`→`#FAF2DC`) + **상단 3px 허니 골드 바** + 웜 에스프레소 잉크 | 할 일·아이디어 메모·회의 노트 |
| 05 | `mist-slate` | **미스트 슬레이트** | Mist Slate | Metal · 실버 | MacBook 아노다이징 알루미늄 쿨 실버-슬레이트 + 상단/하단 미세 베벨 에지 | UI 캡처본 액자·중립 메모 |
| 06 | `studio-window` | **스튜디오 윈도우** | Studio Window | Chrome · 창형 | **초슬림 25px 맥 미니 유틸리티 창 헤더**(핀 도트·종류/크기 타이틀·호버 복사/닫기) | 캡처본 여러 개 정리·창형 감성 |
| 07 | `sage-botanical` | **세이지 보태니컬** | Sage Botanical | Calm · 세이지 | 초저채도 뮤트 세이지 그린(`#F5F9F6`) + 유칼립투스 보더 + 포레스트 그린 도트 | 장시간 띄워 두는 번역·참고문 |
| 10 | `lavender-mist` | **라벤더 미스트** | Lavender Mist | Glass · 파스텔 | 페리윙클·라벤더 틴트 프로스티드 글래스 + 라벤더 림 + 아이리스 인디고 도트 | 프레젠테이션·혼합 모드 포인트 |

*(미선택 `04` Graphite Paper · `08` Ink Editorial · `09` Mono Terminal 은 제품 카탈로그에서 제외)*

### 4.3 설정 v3 스키마 (`crates/ink-domain/src/settings.rs`) & 마이그레이션

| 설정 키 | 타입 / 검증 `Rule` | 기본값 | 설명 |
|---|---|---|---|
| `pin.themeMode` | `Choice(&["single", "mix-sequential", "mix-random", "by-kind"])` | `"single"` | 단일 / 순차 혼합 / 랜덤 혼합 / 콘텐츠 종류별 맞춤 |
| `pin.theme` | `Choice(&PIN_THEMES)` *(7종 ID)* | `"frosted-tahoe"` | 단일 모드 및 안전 폴백 기준 테마 |
| `pin.mixPool` | `PinMixPool` *(배열: 유효 7종 ID 1..=7개, 순서 유지 중복 제거)* | `["frosted-tahoe", "butter-note", "sage-botanical", "lavender-mist"]` | 혼합 모드에서 사용할 디자인 목록. 마지막 1개 해제는 UI·검증에서 차단 |
| `pin.kindThemes` | `PinKindThemes` (`{ image, color, text }`, **중첩 객체를 `flatten()` 단일 리프로 보존**) | `{ "image": "studio-window", "color": "frosted-tahoe", "text": "butter-note" }` | 콘텐츠 종류별 지정 테마 |
| `pin.imageFrame` | `Choice(&["auto", "theme", "none"])` | `"auto"` | 이미지 캡처 프레임(자동 / 노트 프레임 / 프레임 없음) |

- **혼합 배정 및 영속 규칙**:
  - 테마 결정은 Rust `InkService::pin_theme_picker`가 핀 생성 시점에 `theme_id`로 1회 배정해 `PinRecord`에 저장한다.
  - **`mix-sequential`**: 순차 인덱스 기반으로 `pin.mixPool` 순회.
  - **`mix-random`**: xorshift64 기반으로 직전 생성된 핀의 테마 ID와 **연속 동일하지 않도록** (`pool.len() >= 2`일 때 제외 추첨) 선택.
  - 숨기기·다시 보이기(`pinToggle`), 드래그, 줌, `PinView` 재로드 시에는 배정된 `theme_id`를 **절대 재추첨하지 않는다**.
- **설정 변경 시 실시간 반영 + 제자리 재측정(In-place Reflow)**:
  - 설정 창에서 `pin.*` 값을 바꾸면 `InkService::on_pin_style_settings_changed()`가 열려 있는 모든 핀에 `reconcile_open`을 적용하고, 바뀐 핀에 `layout_rev += 1`과 함께 `screen-ink://pin-style` 이벤트를 브로드캐스트한다.
  - **색상/재질/테두리 변경**: 리로드 없이 `data-theme` 즉시 전환.
  - **패딩·헤더·프레임 유무처럼 외곽 크기를 바꾸는 변경(`studio-window`, `imageFrame`)**: 텍스트 핀은 100% 배율 숨김 측정 요소로 `pin_reflow(id, layoutRev, width, height)`를 보내 **현재 창 위치와 배율(`zoom`)은 유지한 채** 새 크기만 반영(모니터 work 영역 밖만 최소 보정)한다.

### 4.4 설정창 UI 설계 (`PinStyleSection.svelte` → `GeneralPage.svelte`)
- **위치**: 맥·Windows 공통 설정이므로 **`일반` 탭(`GeneralPage.svelte`)**의 `시작 및 첫 실행` 아래, `창 항상 위`(Windows 전용) 위에 배치한다(맥에서는 `창 항상 위` 섹션이 숨겨지므로 혼동 여지 0).
- **구성 요소**:
  1. **실시간 미리보기 스테이지**: macOS 월페이퍼 무대 위에서 현재 설정(단일 / 혼합 풀 다중 겹침 또는 다음 전환 / 종류별)에 따라 `텍스트`·`이미지`·`색상` 샘플 카드를 실시간 렌더링.
  2. **적용 방식 `Segmented` (`pin.themeMode`)**: `[단일]` / `[순차 혼합]` / `[랜덤 혼합]` / `[종류별]`.
  3. **7종 비주얼 디자인 카드 그리드**: 단일 모드면 라디오 선택, 혼합 모드면 체크 풀 멀티 선택(순차 모드 순서 배지 + 마지막 1개 해제 방지 + 빠른 프리셋 3종: `파스텔 4종` · `라이트 6종` · `전체 7종`), `종류별`이면 `텍스트` / `이미지·캡처` / `색상` 3행 7종 선택 칩.
  4. **이미지 캡처 프레임 `Segmented` (`pin.imageFrame`)**: `[자동]` / `[노트 프레임]` / `[프레임 없음]`.

---

## 5. Part 5 — 검증 · 회귀 · 실기 소크 테스트 기준

1. **Rust 도메인·서비스 자동 시험 (`cargo test --workspace`)**:
   - `Opening` 실패 롤백(개수·픽셀 예산 0 누수), `fit_stage` 3단계(`ProvisionalFit` 이후 `MeasuredFit` 역전 허용), `open()` 중 `pinToggle`/`closeAll` 경합, 부분 숨김 3단 토글, 우클릭 `hideAll` 멱등성, 다중 DPI `rescue_rect_to_layout` 논리 크기 보존, `pin.*` 설정 검증·마이그레이션·`flatten()` 왕복.
2. **프런트엔드 단위 시험 (`npm --prefix packages/ink-ui test`)**:
   - 개명 i18n/검색 키워드/치트시트/PDF 레이아웃 모델, `PinView` 복사 실패 시 `✓` 미표시, 테마 전환 시 `pin_reflow` 호출(위치 유지).
3. **macOS 실기 소크 테스트 (필수 통과 관문)**:
   - macOS 27.2.1 `/Applications/Shookshok.app` 실기 실행 후:
     - `⌥5` 붙이기 → **50회 연속 닫기** (`×` 버튼 · `Esc` · 더블클릭 · 우클릭 메뉴 `닫기` · `⌘W` 각 10회씩) → 앱 생존 확인 + `~/Library/Logs/DiagnosticReports/screen-ink*.ips` **신규 생성 0건**.
     - `⌥6` 숨기기·보이기 **30회 연속 토글**(부분 숨김 포함) + **전체 화면 앱 Space** 위 포커스/Space 전환 0건 확인.
     - **VoiceOver 켠 상태**에서 핀 열기·이동·닫기 크래시 0건 확인.
     - **모니터 분리/재연결** 시 `Overlay`/`Pin` 모두 크래시 0건 + 안전한 영역 구조 확인.
     - **전 역할(`Overlay`, `Island`, `Popover`, `RecordFrame`, `ZoomHud`, `Pin`) 활성화 후 앱 정상 종료** 시 크래시 0건 확인.
4. **Windows 교차 검증**:
   - `cargo check --target x86_64-pc-windows-msvc` + 다중 DPI 이동·숨기기/보이기 후 `HWND`·WebView2 가시성·`HWND_TOPMOST`·전경 창 비탈취 확인.
