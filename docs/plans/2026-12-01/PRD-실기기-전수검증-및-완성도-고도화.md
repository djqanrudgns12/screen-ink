# PRD: macOS · Windows 실기기 전수검증 및 완성도 고도화 (2026-12-01)

- **작성일**: 2026-12-01
- **대상 브랜치 / 커밋**: `feat/foundation` (`b6c7cac4b1eedf406f075efda9eb02781b7722ba`, 작업트리 `feat/real-qa`)
- **검증 범위**: 10종 칠판 고도화뿐 아니라 최근 구현 및 미검증 기능 전체(도메인 A~H)
- **실기기 환경**:
  - **macOS**: Retina + 외장 모니터 듀얼(`D1`/`D2`), 서명 `/Applications/Shookshok.app` (`b6c7cac`)
  - **Windows 11 Pro (Build 26200)**: `DISPLAY2` 3840×2160 192 DPI(200%) + `DISPLAY1` 1920×1080 96 DPI(100%), NVIDIA GeForce RTX 4060 (`W48-real-qa-r1` + `W48b-unverified-r1`)
  - **브라우저 DOM/시각 자동 회귀**: Playwright Chromium + WebKit (`qa-capture-sync.mjs`, `qa-board-visuals.mjs`)

---

## 1. Round 1 전 도메인(A~H) 검증 매트릭스

| 도메인 | 범위 | macOS R1 | Windows R1 (`W48` + `W48b`) | Playwright / DOM | Round 1 판정 |
|---|---|---|---|---|---|
| **A. 10종 칠판** | 10종 순환(`W/K`), `Shift+B` 피커, 자동 색 추천 ON/OFF, 형광펜 투명도/겹침, `+ 새 페이지`, `Cmd/Ctrl+C/S`, 일반 판서 비오염 | 10종 시각·`Cmd+S`·`+ 새 페이지` 통과. **결함**: 선택 후 툴팁 잔존(P2-2) | `A44` OFF 시 툴바·커서 색 불일치(P2), `A29` 피커 세로 공백 252 CSS px(P3), `P07/P08` 툴팁 잔존(P2-2) | 피커 footer 간격(91~96px), `560×440` 섬 겹침, 툴팁 잔존(P2-2/P2-3) | **Fail** |
| **B. F1 영역 캡처** | `4-quad` 단일 표면 이음새, 2축 자석 스냅, `Shift` 비율, 돋보기, 인라인 주석, 통합 토스트, 혼합 DPI | `1000×624` 선택, `M-CAP-SYNC p95=16ms`, 돋보기, 통합 토스트 통과 | **4-quad 이음새 0px**, 스냅·Shift 비율·인라인 주석·토스트·`617×140` 경계 횡단(`CAP-SYNC RTT p95=11.6ms`) 통과 | `qa-capture-sync.mjs` 60프레임(2,710샘플) 이음새 **0px** PASS | **Pass (조건부)** |
| **C. F2 빠른 캡처** | 셔터, 프리뷰 토스트, 연타 시 이전 토스트 자기 제외, hover 일시정지, 저장/다른 위치, 탐색기 열기, `Shift+F2` | `fn+F2` 3840×2160 복사·`420×118` 토스트·연타 자기 제외 통과 | 셔터·hover 일시정지·`3/5/10/15s/Off/Manual`·재F2 자기 제외 0px 통과. **결함**: **Save As 레이스(P1)**, **슬래시 경로 탐색기 미선택(P2)** | — | **Fail** |
| **D. 화면 핀 & 외곽** | 이미지/`#HEX`/텍스트 핀, `pin_fit`, 휠 확대·`Mod+휠` 투명도·드래그, 우클릭 메뉴, 창 외곽선/잔상 | `#2F80ED` 색상 핀·125% 휠 통과. **결함**: **닫기 `SIGABRT` 크래시(P0)**, **우클릭 메뉴 교착(P0)**, **텍스트 핀 800ms 타임아웃/불가시(P1)** | `#2F80ED`·불투명도·메뉴·외곽 검정/잔상 0px 통과. **결함**: **텍스트 핀 `pin_fit` 멈춤(P1)**, **이미지·색상 핀 `pin_zoom` 휠 1회 멈춤(P1)** | — | **Fail (P0)** |
| **E. 화면 확대** | Shader v2 / Metal zero-copy, 배율 `×1.2~×8`, 원클릭 판서, `Alt+1`, 우클릭 복귀 | Metal `×1.7` + 미니맵 통과 | WGC Shader v2, `×2/4/8` 픽셀 검증 통과. **결함**: **우클릭 복귀 후 `VK_RBUTTON` 잔류로 다음 칠판 획 누락(P1)** (실시간 GPU 평면은 `WDA_EXCLUDEFROMCAPTURE` 특성상 캡처 한계) | — | **Fail** |
| **F. F1~F12 & 트레이** | `FKeyVerifyCard`, 충돌 배지, `TrayPopover` 2×2/방금 다시 열기/`⌘,`·`Ctrl+,` | `2×2`·방금 다시 열기 통과. **결함**: **트레이 `⌘,` 무반응·첫 클릭 실패(P2-4)** | `F1~F3` 감지·F1 충돌 1건·트레이 `2×2`·클릭 설정 열기 통과. **결함**: **트레이 `Ctrl+,` 실패(P2)** | — | **Fail** |
| **G. 일반 판서 & F3** | 선·사각형·타원·화살표·텍스트·지우개·실행취소·전체 지우기, `F3` 녹화 MP4 | `Option+1` 도형·색 비오염 통과, `fn+F3` `920×584@30` H.264 3.99s MP4 통과 | 도형 5종·지우개·`Ctrl+Z`·`E` 전체 지우기·방금 다시 열기·`F3` `1200×740@30` H.264 3.067s MP4 통과 | — | **Pass** |
| **H. 설정 UI & 기타** | `Settings` 6탭(`560×440`, `900×600`, ko/en × light/dark), `Ctrl+K`, `CheatSheet`, `UpdateFloatingWindow`, 로그/Clippy | D2 실창 4탭+검색 통과. **결함**: **시작·유휴 `ThemeChange` 24회 로그(P3-1)** | 48개 탭 조건+도움말 8조건+`Ctrl+K` 통과. **결함**: **영문 `900×600` Segmented 잘림(P2/P1-2)**, **`Row` 설명·파일명 입력칸(P3)**, **치트시트 잘림(P3)**, **`ResizeObserver loop` 34회(P3)**, **`Clippy` 실패(P2)** | 71건 DOM 결함 (`CapturePage` Segmented, `Row` 말줄임, `CheatSheet` En, `Update` 640×420 하단 CTA, WebKit lazy 이미지, `BoardPicker` 간격/겹침) | **Fail** |

---

## 2. 확인된 결함 목록 및 근본 원인 · 수정 설계

### P0 · 치명적 크래시 / 메인 스레드 교착 (macOS)

#### [D-P0-1] macOS 핀 닫기(`w.destroy()`) 시 외국 예외 누수로 `SIGABRT` 크래시
- **재현**: `Option+5`(핀 생성) → `Option+6`(숨김) → `Option+6`(표시) → 핀 클릭 → `Esc`(`pin_close`).
- **실측·로그**: CrashReports `screen-ink-2026-12-01-025841.ips` 외 4건 모두 `EXC_CRASH (SIGABRT)` in `CFRunLoopDoObservers`.
- **근본 원인**: `crates/ink-platform-macos/src/window.rs:98-110` `make_panel`이 `TaoWindow` 인스턴스의 ObjC 클래스를 런타임에 `AnyObject::set_class(w, ScreenInkKeyPanel)`(`NSPanel` 하위클래스 + padding ivars)로 치환함. 이후 `crates/tauri-plugin-screen-ink/src/pins.rs:422` `w.destroy()` → `tao::Window::drop` → `WindowDelegate::close()` 경로에서 `NSPanel`/`TaoWindow` 상태 불일치로 ObjC `NSException`이 Rust FFI 경계를 넘어 abort 유발.
- **확정 절차 및 수정**:
  1. Step 5 첫 단계에서 `cargo build -p screen-ink` 디버그 빌드 + `lldb` (`b objc_exception_throw`) 1회 재현으로 정확한 `NSException` 이름/사유/백트레이스를 확정한다.
  2. `window.rs`에서 `make_panel` 시 원본 `TaoWindow` 클래스를 안전히 다루거나, `close`/`destroy` 전 원복/안전 정리 경로를 구현해 반복 열기·숨김·표시·닫기 시 예외가 0건이 되게 한다.

#### [D-P0-2] macOS 핀 우클릭 컨텍스트 메뉴 메인 스레드 교착
- **재현**: macOS에서 핀 위 우클릭(`pin_action(id, "menu")`).
- **실측·로그**: `sample 11458` 백트레이스에서 `WebURLSchemeHandlerCocoa::platformStartTask` → `pin_action` → `pins::popup_menu` → `-[NSMenuTrackingSession startRunningMenuEventLoop:]` → 중첩 `CFRunLoopDoObservers` → `tao` 락 `_pthread_mutex_firstfit_lock_wait` 자기 교착 확인.
- **근본 원인**: `crates/tauri-plugin-screen-ink/src/lib.rs:3115` `pin_action`이 동기 `#[tauri::command]`여서 WebKit URL 스킴 콜백 및 `tao` `CFRunLoopObserver` 실행 문맥 안에서 곧장 모달 메뉴 이벤트 루프를 돌림. (단순 `app.run_on_main_thread` 역시 `tao` `AppState::cleared()` 락 안에서 실행되어 동일 위험)
- **수정**:
  - `pin_action`을 `async fn`으로 전환.
  - `"menu"` 분기에서 macOS는 `ink_platform_macos`에 메인 큐 비동기 디스패치 헬퍼(`dispatch2::DispatchQueue::main().exec_async`)를 두고 `order_front` + `make_key` + `pins::popup_menu`를 WebKit/tao 콜백 바깥의 다음 런루프 턴에서 실행한다. Windows는 `app.run_on_main_thread`로 `focus_raw` + `pins::popup_menu` 실행.

---

### P1 · 앱 응답 정지 / 잘못된 파일 저장 / 입력 잔류 / 조작 잘림

#### [D-P1-1] Windows 텍스트 핀 `pin_fit` 및 핀 `pin_zoom` 직후 앱 응답 정지 (`Responding=false`)
- **재현**:
  - `W48`: 일반 텍스트 클립보드 후 `Alt+5` → `pin fit #1 css=285x83 -> 285x83 show=true` 로그 직후 `Responding=false`.
  - `W48b`: 색상/이미지 핀 위에서 일반 마우스 휠 1칸(`pin_zoom` → 125% 확대) 직후 `IsHungAppWindow=true`. (`Ctrl+휠` 투명도만 조절한 대조는 정상)
- **근본 원인**:
  - `crates/tauri-plugin-screen-ink/src/lib.rs:3162` (`pin_zoom`)과 `3171` (`pin_fit`)이 동기 `#[tauri::command]`로 선언됨.
  - `pin_zoom`은 `pins::zoom`(`pins.rs:558-559`)에서 곧장 `win.set_size`/`win.set_position`을 호출하고, `pin_fit`은 `app.run_on_main_thread`를 호출하는데 `tauri-runtime-wry`는 현재 스레드가 메인 스레드(WebView2 `WebMessageReceived` 콜백 문맥)면 큐잉하지 않고 **즉시 인라인 실행**(`send_user_message`)함 → `WM_SIZE` → `ICoreWebView2Controller::put_Bounds` 동기 COM 재진입 교착.
- **수정**:
  - `pin_fit`과 `pin_zoom`을 `async fn`으로 변경하여 Tauri가 Tokio 워커 스레드에서 커맨드를 실행하도록 분리(`WebMessageReceived`가 즉시 반환되고, UI 변경은 `run_on_main_thread` `proxy.send_event`를 통해 깨끗한 다음 메시지 턴에 실행).
  - `pins::zoom`의 Windows 크기·위치 변경 및 `place_window_phys` 호출도 동일하게 메인 스레드 비동기 큐로 일원화(재진입 방지)하고 단위 테스트 보강.

#### [D-P1-2] macOS 텍스트 핀 `pin_fit` 800ms 타임아웃 및 투명 고착
- **재현**: macOS에서 일반 텍스트 클립보드 → `Option+5`.
- **실측·로그**: `WARN pin 1 fit timed out; applying fallback` + `PinView.svelte:229` `.ink-pin-text-measure { visibility: hidden; }` 고착으로 투명/빈 창 표시.
- **근본 원인**: `.visible(false)` 상태의 macOS `WKWebView` 페인트/레이아웃 지연으로 800ms 내 `pin_fit`이 도착하지 않고, Rust fallback 후에도 JS의 `awaitFit`/`textReady`가 해제되지 않음.
- **수정**:
  - `crates/tauri-plugin-screen-ink/src/pins.rs:397-404`: fallback 적용 시 해당 창에 `pin-fit-fallback` 이벤트(또는 `awaitFit: false` 반영)를 전송하고, macOS 텍스트 핀 생성 시 초기 WebView 부트 지연이 길어지지 않게 처리.
  - `packages/ink-ui/src/lib/screens/PinView.svelte`: fallback 이벤트 수신 및 안전 타이머(예: 650ms) 시 `textReady = true`로 해제해 fallback 이후 100% 가시 텍스트 카드가 그려지도록 보장.

#### [D-P1-3] Windows `Save As`('다른 위치에 저장') 대화상자 중 새 캡처 시 잘못된 이미지 저장
- **재현**: `W48b`: 3840×2160 `F2` 토스트에서 ‘다른 위치…’ 대화상자를 연 상태에서 새 창 `Shift+F2`(1540×960) 실행 후 원래 대화상자에서 저장 확정 → 두 번 모두 `1540×960`이 저장됨.
- **근본 원인**: `crates/tauri-plugin-screen-ink/src/lib.rs:3298-3317` `save_last_as`가 대화상자를 열기 전에는 `last_save_suggestion()`(폴더·파일명만)만 읽고, 대화상자가 닫힌 뒤에 `save_last_to_path(&path)`(`capture.rs:2103`)를 호출해 그 시점의 `self.cap.last`를 다시 읽기 때문.
- **수정**:
  - `capture.rs`에 `capture_seq`(또는 스냅샷 `SaveTargetSnapshot { w, h, bgra, app, target_folder, copied }`) 발급 함수를 추가하고, `save_last_as` 시작 시 스냅샷을 획득해 대화상자 완료 후 **그 스냅샷의 픽셀 데이터**를 저장하는 전용 함수(`save_snapshot_to_path`)로 전달한다.

#### [D-P1-4] Windows 확대 판서 우클릭 복귀 후 `VK_RBUTTON` 눌림 잔류로 다음 칠판 획 누락
- **재현**: `W48`: `Alt+2` → 좌클릭 판서 → 우클릭 복귀 → `Esc` → `Alt+3` → 왼쪽 드래그 시 `(1200,660)` 획 누락(`#E9EDED`, `GetAsyncKeyState(VK_RBUTTON)` 상위 비트 = 1).
- **근본 원인**:
  - `crates/ink-app/src/draw.rs:1026`: `defer_right_click_up = zoom_linked && !supports_click_draw()`로 두어 Windows는 `pointerdown`에서 곧장 `return_to_zoom` 호출.
  - 이어 `crates/ink-platform-windows/src/magnifier.rs:205,714` `arm_return_from_draw`가 `self.swallow_right_up = true`를 세워 `DrawOverlay`로 이미 들어간 `WM_RBUTTONDOWN`의 짝 `WM_RBUTTONUP`을 `WH_MOUSE_LL` 훅이 삼킴 → Windows 키 상태에 `VK_RBUTTON`이 눌린 채 남음.
- **수정**:
  - `crates/ink-app/src/draw.rs:1026`: `let defer_right_click_up = zoom_linked;`로 통일(양 OS 모두 `pointerup`에서 `rightClick` 복귀 발행).
  - `crates/ink-platform-windows/src/magnifier.rs:205,212` (`arm_return_from_draw`, `arm_return_from_draw_until`): `self.swallow_right_up = false;`로 수정(훅이 삼키지 않은 `RightDown`의 `RightUp`은 OS에 통과시키고, `right_debounce_until_ms`로 후속 빠른 `RightDown`만 차단). `magnifier.rs`·`zoom_draw.rs` 단위/회귀 테스트 추가.

#### [D-P1-5] `CapturePage.svelte` 영문 `900×600` Segmented 버튼 잘림 및 `File name` 입력칸 협소
- **재현**: `W48b` 실기기 `900×600` 영어(`H-en-dark-900-detail-preview.png` `Manual` 31.7~34.4 CSS px 잘림, `Pick window` 5.9~7.1px 잘림, `File name` 입력칸 `132px` vs 필요 `195.7px`) 및 Playwright.
- **근본 원인**: `packages/ink-ui/src/lib/components/Row.svelte:280-286` `.ink-row-control`이 `flex: 0 1 auto`로 수축을 허용하고, `stackOnNarrow` 브레이크포인트가 `470px`에 고정돼 `~620px` 폭(`900×600` 본문)에서 긴 `.ink-row-sub`와 넓은 `Segmented`가 한 줄에서 충돌. `CapturePage.svelte:564,568`의 `.ink-template-box`/`max-width: min(260px, 100%)`·`.ink-text-input`(`width: min(174px, 100%)`)도 좁음.
- **수정**:
  - `Row.svelte`: `.ink-row-control`을 `flex: 0 0 auto`로 두고, `stackOnNarrow` 컨테이너 브레이크포인트/래핑 규칙을 개선해 라벨+설명이 넓거나 컨트롤이 크면 자연스럽게 아래 줄로 내림(또는 flex-wrap).
  - `CapturePage.svelte`: `capture.template` 입력 폭 상한을 넓히고(`width: min(100%, 300px)`, `.ink-template-box` `max-width: min(320px, 100%)`), `stackOnNarrow`에서도 입력칸이 넉넉히 보이도록 조정.

---

### P2 · 기능 불일치 / 탐색기 / 트레이 / 빌드 품질 / UI 겹침

#### [D-P2-1] 칠판 자동 색 추천 OFF 시 툴바·커서 색 불일치
- **재현**: `W48` (`A44-release-yellow.png`): 설정에서 `board.autoInkColor = false` 후 밝은 칠판에서 노랑 펜 선택 → 실제 획과 상단 섬은 `#F2B705`, 툴바 점과 커서 고리는 어두운 호박색 `#B45309`.
- **근본 원인**: `DrawToolbar.svelte:177`, `drawUi.js:304/329/340` (`computeCursorRing`), `DrawCanvas.svelte:1221`에서 `resolveInkColor` 호출 시 `minimalSafeOnly: !autoInkColor`를 누락.
- **수정**: `computeCursorRing`, `DrawToolbar` props, `DrawCanvas` 호출부에 `minimalSafeOnly: !autoInkColorState`를 일관 전달하고 단위 테스트 추가.

#### [D-P2-2] Windows `explorer /select,` 슬래시(`/`) 경로 실패
- **재현**: `W48b`: `output.folder`가 슬래시 포함(`C:/agents/.../exports`)일 때 토스트 ‘탐색기에서 열기’ 클릭 시 바탕 화면만 열리고 파일 미선택.
- **근본 원인**: `crates/tauri-plugin-screen-ink/src/lib.rs:1988`에서 Windows `explorer /select,{}`에 `/`가 섞인 `path.display()`를 그대로 전달.
- **수정**: `#[cfg(windows)]` `reveal_path`(및 `open_file`/`open_folder`)에서 Windows 경로 구분자 `\` 정규화 헬퍼를 적용하고 단위 테스트 추가.

#### [D-P2-3] `TrayPopover` `Ctrl+,` / `⌘,` 미동작 및 macOS 첫 클릭 설정 열기
- **재현**: `W48b`(`F-tray-ctrl-comma.png`): 트레이 팝오버 포커스 상태에서 `Ctrl+,` 미동작. macOS Round 1: `⌘,` 미동작 및 첫 클릭 설정 반응 둔화.
- **근본 원인**: `packages/ink-ui/src/lib/models/trayMenu.js:207` `resolveMenuKeyAction`이 `ctrlKey || metaKey`를 즉시 `noop`으로 차단하고 `TrayPopoverScreen.svelte`가 `Mod+,`를 처리하지 않음. 또한 `lib.rs` `POPOVER` 창에 macOS `.accept_first_mouse(true)` 누락.
- **수정**: `trayMenu.js`에 `Mod+,` → `{ type: 'settings' }` 액션(또는 `TrayPopoverScreen` 전역 `Mod+,` 핸들러) 추가 + `trayMenu.test.js` 회귀 테스트, `lib.rs` `POPOVER`에 macOS `.accept_first_mouse(true)` 반영.

#### [D-P2-4] Windows Clippy (`-D warnings`) 실패
- **근본 원인**: `crates/ink-platform-windows/src/clipboard.rs:159` `nonminimal_bool` 경고 2건.
- **수정**: `let use_alpha = bpp == 32 && a_mask != 0 && (bi_size >= 108 || comp == BI_ALPHABITFIELDS);`로 단순화.

#### [D-P2-5] 칠판 배경 선택 후 `칠판 배경 선택 · ⇧B` 말풍선 잔존 (Win/Mac/Playwright)
- **근본 원인**: `DrawCanvas.svelte:978` `handleBoardToggle`이 마우스 클릭 후에도 `closeBoardPicker({ restoreFocus: true })`를 호출하고, `DrawToolbar.svelte:342` `onfocus`가 `:focus-visible` 구분 없이 `scheduleTip`을 예약.
- **수정**: 마우스 선택(`pointerType` 또는 click)은 `restoreFocus: false`, 키보드 닫기(`Esc`)만 `restoreFocus: true` + `DrawToolbar`의 `onfocus`는 `:focus-visible`일 때만 툴팁 표시(클릭·blur·캔버스 pointerdown 시 `clearTip()`).

#### [D-P2-6] `BoardPickerPanel` 252 CSS px 세로 공백 + `560×440` 상단 섬 겹침 + 페이지 그룹 간격
- **근본 원인**: `DrawCanvas.svelte:1260`이 `placeBoardPickerPanel`에 실측 높이 대신 `Math.min(560, ...)` 상한값을 넘김. 또한 `560×440`에서 상단 섬 회피 영역 미전달. `BoardPickerPanel.svelte:610`은 4요소를 `justify-content: space-between`으로 배치.
- **수정**: `BoardPickerPanel` 실측 `offsetWidth`/`offsetHeight` 측정 바인딩 전달 + 상단 섬 avoidRect 반영, `[◀][1 / 1][▶]`를 하나의 `.ink-bp-page-nav` 묶음으로 그룹화.

#### [D-P2-7] `CheatSheet` 중앙 열 라벨 말줄임 잘림 (한/영)
- **재현**: `W48b`(`F-cheat-en.png`, `F-cheat-ko.png`) 및 Playwright `chromium-cheat-en-dark.png`: `White · Black bo…`, `Line · Rect · Ellipse · A…`, `직선 · 사각형 · 원 · 화살표 · …`.
- **근본 원인**: `CheatSheet.svelte:323-329` `.ink-cheat-label`이 `white-space: nowrap; text-overflow: ellipsis;`이고 3열 균등 분할(`repeat(3, minmax(0, 1fr))`)에서 중앙 열에 5키캡+긴 라벨이 집중됨.
- **수정**: `CheatSheet.svelte` 카드 최대 폭·중앙 열 비율(`0.9fr 1.2fr 0.9fr` 또는 충분한 폭 + 두 줄 자연 줄바꿈 허용)을 조정해 한/영 모두 잘림 `...` 0건 달성.

#### [D-P2-8] `UpdateFloatingWindow.svelte` `640×420` 하단 CTA 가림 & `DrawZoomPage` WebKit lazy
- **수정**:
  - `UpdateFloatingWindow.svelte:661`: `.ink-update-panel` 높이를 `height: min(516px, calc(100vh - 16px)); max-height: 100vh;`로 변경해 소형 뷰포트에서도 `.ink-upd-body`만 스크롤되고 `.ink-upd-footer` CTA가 항상 노출되게 함.
  - `DrawZoomPage.svelte:294`: 번들 내 초경량 WebP 10종 썸네일에서 `loading="lazy"` 제거.

---

### P3 · 설명 문구 잘림 / 콘솔 경고 / 테마 로그 연쇄

#### [D-P3-1] `Row.svelte` `.ink-row-sub` 가로 말줄임 잘림
- **근본 원인**: `Row.svelte:236-243` `.ink-row-sub`가 `white-space: nowrap; text-overflow: ellipsis;`여서 `DrawZoomPage`, `CapturePage`, `GeneralPage`의 긴 설명이 `...`로 잘림.
- **수정**: 일반 설명 `.ink-row-sub`는 자연 줄바꿈(`white-space: normal; line-height: 1.4; overflow-wrap: anywhere;`), `subMono`(경로)만 한 줄 말줄임 + `title` 유지.

#### [D-P3-2] `SettingsWindow.svelte` `ResizeObserver loop completed with undelivered notifications` (34회)
- **근본 원인**: `SettingsWindow.svelte:159` `ResizeObserver` 콜백 안에서 동기적으로 `updateWidth` → `isCompactWidth` `$state` 변경 및 `syncPopoverPos()` 수행.
- **수정**: `SettingsWindow.svelte`(및 `CaptureToastHost.svelte`, `Island.svelte` 점검) `ResizeObserver` 콜백을 `requestAnimationFrame`으로 coalescing하여 레이아웃 피드백 루프 차단.

#### [D-P3-3] macOS 시작·유휴 시 `system event ThemeChange` 과다 발행
- **근본 원인**: `crates/ink-platform-macos/src/events.rs:101-110` `viewDidChangeEffectiveAppearance`가 상태바 재구성 시 중복 이벤트 발행 + 디바운스 없음.
- **수정**: `events.rs`에서 실제 유효 외관 변화만 엄격 판별하고 짧은 디바운스/병합 후 `ThemeChange` 발행(시작 시 1회 이하, 유휴 0회).

---

## 3. 정책 확인 · 비결함 분류 항목 (재설계 불필요)

1. **`capture.rs:1531` (`F1` 확정 중/`Alt+1` 중 전역 `Alt+5` 무시)**: 캡처 중 고정은 `defaults-v1.json`의 `c-pin` (`Ctrl+V`/`Cmd+V`) 및 툴바 `[고정]` 버튼으로 일원화되어 있음(`C14-button-pin.png` 정상 동작). 전역 클립보드 `Alt+5`가 판서 중 실수로 클립보드 핀을 띄우지 않는 설계대로 유지한다.
2. **`Shift+F2` 활성 창 캡처**: `defaults-v1.json` 및 `TrayPopover` 2×2 타일 표기대로 `F2` = 전체 화면, `Shift+F2` = 활성 창이므로 W48b의 일반 창 `1540×960` 결과는 정상이다.
3. **`Alt+1` 전체 지우기 단축키 `E`**: `defaults-v1.json` `d-clear = "E"` 정상 동작.
4. **Windows `W48`/`W48b` 노란 1px 테두리**: `00-chart.png`에도 존재하며 QA 캡처 도구의 OS Capture Border로 판별됨(앱 결함 아님).

---

## 4. Round 2 종료 기준 (Exit Criteria)

1. **자동 검증 전수 통과**: `check-board-assets.mjs`, `i18n:check`, `npm test`(신규 회귀 테스트 포함), `npm run check`, `npm run build`, `qa-settings-responsive.mjs`, `qa-capture-sync.mjs`, `qa-board-visuals.mjs`(Chromium+WebKit DOM 결함 0·콘솔 에러 0), `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `check-windows.sh`.
2. **macOS Round 2 실기기 Pass**: 서명 `.app` 기준 D-P0-1/D-P0-2/D-P1-2/D-P2-1/D-P2-3/D-P2-5/D-P2-6/D-P3-3 및 도메인 A~H 전체 통과, `DiagnosticReports` 신규 크래시 0건.
3. **Windows Round 2 (`W49-real-qa-r2`) 실기기 Pass**: `W48` + `W48b` P1~P3 전체(`pin_fit`, `pin_zoom`, `save_last_as` 레이스, `VK_RBUTTON` 잔류, `explorer /select,` 슬래시, 자동 색 추천 OFF, `TrayPopover` `Ctrl+,`, `CapturePage` `900×600` En & `File name`, `Row` 설명, `CheatSheet` 한/영, `ResizeObserver loop` 0회, `Clippy` 통과) 재검증 **P0~P3 = 0건**.

---

## 5. 최종 통합 및 검증 결과 (Round 2 ~ Round 4 완료)

- **최종 통합 커밋**: `1a94b0521c1c6bf833880e4f66a6a2dfaffdee31` (`origin/feat/foundation` `1ad9c48` 기반 통합)
- **macOS 실기기 최종 검증**: `83fce8a`(2차)·`7a75acf`(3차 서명 번들 `Shookshok.app`, `launch 284 ms`, 기동 `ThemeChange` 1회, 텍스트/색상 핀 `MeasuredFit`·우클릭 메뉴·`Esc` 파괴에서 `DiagnosticReports` 신규 크래시 `11→11` 0건, 칠판/Metal 확대/F1/F2/F3 모두 통과). (`1a94b05`는 Windows 전용 경로만 수정.)
- **Windows 실기기 최종 검증 (`W49` → `W50` → `W51-real-qa-r4`)**:
  - `W50` (`7a75acf`)에서 `CapturePage` 파일명 입력칸 8조합 `286/286` (0px 넘침), `magnifier.rs:1365` 테스트(572/572), `F1` 모자이크 243,200/243,200px 통과.
  - `W50`에서 발견된 Windows 특이 엣지 2건은 `1a94b05`에서 근본 수정 후 **`W51-real-qa-r4` (`A61E2251...`, 574 passed / 0 failed, `code=0`)로 최종 PASS** 확정:
    1. 설정 테마 변경 직후 사전 좌클릭 없는 핀 우클릭 `Close`: 전용 비-WebView2 팝업 호스트(`ShookshokPinMenuHost`)로 **3/3 세션 (100%) PASS** (`Copy HEX → Esc`, 바깥 클릭 포함).
    2. `P2-3` 슬래시 경로 `Open in Explorer` 단일 파일 선택: `SHChangeNotify` + `SHOpenFolderAndSelectItems` + `IShellWindows` 검증으로 **콜드 오픈 포함 3/3 (100%) PASS** (`646ms / 502ms / 614ms`).
- **최종 보고서**: [2026-12-01 실기기 전수검증 보고서](../../qa/2026-12-01/real-device-qa.md)
