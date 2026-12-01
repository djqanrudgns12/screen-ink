# 0.4.0 전 변경 정확성 검토 및 맥 전체 검사 보고서 (`G4c-review`)

- 작성일: 2026-11-29
- 작업 브랜치: `r3/g4c`
- 기준 태그(`v0.3.2`): `7883f1326b85fc151319854df102422ca37e74c3`
- 검토 대상(`origin/feat/foundation` HEAD): `aa93e8b355546233df4ee36e54290aba8abbe944`
- 코드 diff 범위: `git diff v0.3.2..HEAD -- crates packages apps scripts` (15개 파일: `crates/ink-app/src/{capture.rs,draw.rs,lib.rs}`, `crates/ink-platform-fake/src/{bin/recog-replay.rs,replay.rs}`, `crates/ink-platform-fake/tests/{draw.rs,replay.rs}`, `crates/ink-platform-macos/src/clipboard.rs`, `crates/ink-platform-windows/src/clipboard.rs`, `crates/tauri-plugin-screen-ink/src/{adapters.rs,lib.rs}`, `packages/ink-ui/src/lib/components/TrayPopover.svelte`, `packages/ink-ui/src/lib/models/trayMenu.{js,test.js}`, `scripts/store-assets.mjs`)
- 추가 집중 검토 영역(`v0.3.1..v0.3.2` 포함): F1 범위 손보기(`4efbe9e`, `crates/ink-domain/src/selection.rs` · `CaptureOverlay.svelte` · `SelectionFrame.svelte`), 맥 창 층(`9b8960d`, `window.rs` · `freeze.rs` · `magnifier.rs`), 창 녹화 콜백 `defer`(`4ea376e`), 트레이 팝오버 초점·한글 처리(`69f09d3` · `2a84be7` · `ffcdd7b`)

---

## 1. 확인한 결함 목록 (심각도 순)

### C1. [심각] 트레이 팝오버 `Escape` 닫기 시 DOM 언마운트 후 재열기 불가 (영구 빈 창)
- **위치**: `packages/ink-ui/src/lib/components/TrayPopover.svelte:80-84, 126`, `packages/ink-ui/src/lib/screens/TrayPopoverScreen.svelte:78`, `apps/screen-ink/src/App.svelte:122`, `crates/tauri-plugin-screen-ink/src/lib.rs:721-743, 1967`
- **재현 입력 → 잘못된 결과**: 트레이 아이콘 클릭(포커스 `$effect`가 `menuEl`에 자동 초점) → `Escape` 입력 → `TrayPopover.svelte:82`가 `open = false`로 설정해 `{:else if open}` 블록 전체를 DOM에서 언마운트한 뒤 `onClose()`(`popover.close` → `hide(POPOVER)`)를 호출한다. 이후 다시 트레이 아이콘을 클릭하면 Rust `toggle_popover`는 같은 영구 웹뷰 창에 `show()`/`order_front()`만 호출하고 페이지를 새로고침하지 않으므로, `open`이 `false`인 채 빈 투명 창만 뜨며 포커스 `$effect`도 해제돼 앱 재시작 전까지 트레이 팝오버가 복구되지 않는다.
- **확신**: 확인함
- **고치는 방향**: `trigger` 없는 영구 네이티브 팝오버 창에서는 `Escape` 처리 시 내부 `open`을 `false`로 바꾸지 않고 `onClose?.()`만 호출해 OS 창을 숨기거나, 창 `focus` 시 `open = true`로 복원한다.

### C2. [높음] 판서 비동기 저장(`Ctrl+S`) 동시 실행 시 `write_unique` TOCTOU 경합으로 저장 실패 또는 사진 폴더로 잘못 저장
- **위치**: `crates/tauri-plugin-screen-ink/src/adapters.rs:151-186`, `crates/tauri-plugin-screen-ink/src/lib.rs:981-988, 1774-1780`, `crates/ink-domain/src/settings.rs:54`
- **재현 입력 → 잘못된 결과**: 기본 파일명 템플릿(`Shookshok_{yyyy}{MM}{dd}_{HH}{mm}{ss}`, `{n}` 토큰 없음) 상태에서 판서 중 같은 1초 안에 `Ctrl+S`를 두 번 누르면 두 `begin_draw_export`가 같은 `stem`을 받고 두 `spawn_blocking` 일꾼이 동시에 `save_png_bytes` → `write_unique`에 진입한다. 두 스레드 모두 `dir.join(n).exists()`를 `false`로 통과한 뒤 `OpenOptions::create_new(true)`에서 두 번째 스레드가 `ErrorKind::AlreadyExists`로 실패한다. 기본 폴더(`output.folder == ""`)에서는 두 번째 저장이 실패해 문제 섬(`island.capture.saveError`)이 뜨고, 사용자 지정 폴더에서는 `save_png_bytes:155-158`이 `AlreadyExists`를 폴더 사용 불가로 오인해 `Pictures/Shookshok`에 `fell_back: true`로 잘못 저장한다.
- **확신**: 확인함
- **고치는 방향**: `write_unique`에서 `create_new(true)`가 `ErrorKind::AlreadyExists`를 반환하면 다음 번호(`_2`, `_3`...)로 재시도하는 루프를 두고, `save_png_bytes`는 폴더 접근·권한 불가 오류일 때만 사진 폴더로 대체한다.

### C3. [높음] F1 확정 범위에서 주석 도구/스포이드 활성화 시 `gripCss` 인라인 커서가 지워지지 않고 고정됨
- **위치**: `packages/ink-ui/src/lib/screens/CaptureOverlay.svelte:1277-1296, 1633, 1871-1877`
- **재현 입력 → 잘못된 결과**: F1 범위 확정 뒤 범위 안·변 위로 포인터를 움직여 `gripCss`가 `'move'`·`'ew-resize'` 등으로 설정된 상태에서 주석 도구(예: 펜 `1`)를 고르거나 스포이드(`eyedropperActive`)를 켜면, `handlePointerMove`가 1284줄(`eyedropperActive`) 또는 1287줄(`shouldBlockCapturePointer(annotTool, captureView) === true`)에서 조기 반환되어 1294줄(`gripCss = ''`)에 도달하지 못한다. 그 결과 1633줄의 인라인 `style:cursor={gripCss || undefined}`가 1871·1875줄의 `[data-annot-tool]`/`[data-eyedropper='true']` CSS 커서를 덮어써 주석·스포이드 작업 내내 `move`·`resize` 커서가 남고 1290줄의 `!annotTool` 분기는 죽은 코드가 된다.
- **확신**: 확인함
- **고치는 방향**: `style:cursor`를 `activeFrame?.state === 'confirmed' && !annotTool && !eyedropperActive ? (gripCss || undefined) : undefined`로 제한하고 `handlePointerLeave`에서도 `gripCss = ''`로 초기화한다.

### C4. [높음] F1 `adjust_rect`에서 화면 오른쪽/아래쪽 끝에 붙은 범위의 반대 변을 끝까지 끌면 화면 밖 1 px 사각형이 생성됨
- **위치**: `crates/ink-domain/src/selection.rs:55-72` (`adjust_rect` 67-68줄)
- **재현 입력 → 잘못된 결과**: `bounds = (0, 0, 1920, 1080)`에서 `base = (1500, 300, 420, 300)`(`right() == 1920`)의 왼쪽 변을 `to.x = 1920`까지 끌면 `l = 1920, r = 1920`이 되고 67줄 `l.max(r).max(l.min(r) + 1)`이 `r = 1921`을 만들어 `PhysRect::new(1920, 300, 1, 300)`(`right() = 1921 > bounds.right()`)이 화면 완전히 바깥에 생성된다(위쪽 변을 `bounds.bottom()`까지 끌 때도 68줄에서 동일). 이 상태로 복사·저장하면 `image::crop`에서 모든 모니터와 교집합이 없어 검은 1 px 띠가 나온다.
- **확신**: 확인함
- **고치는 방향**: `l == r`이고 `r == bounds.right()`이면 `l = (r - 1).max(bounds.x)`로 안쪽으로 1 px 확보하고(세로도 `b == bounds.bottom()`이면 `t = (b - 1).max(bounds.y)`), 결과를 `bounds` 안에 가둔다.

### C5. [중간] 맥 판서 비동기 복사 작업 스레드(`spawn_blocking`)에서 `@autoreleasepool` 없이 `NSBitmapImageRep::TIFFRepresentation()` 호출로 ObjC 객체 누적 누수
- **위치**: `crates/ink-platform-macos/src/clipboard.rs:10-17` (`tiff_from_bgra`), `crates/tauri-plugin-screen-ink/src/lib.rs:978, 1774`
- **재현 입력 → 잘못된 결과**: 맥 판서에서 4K `Ctrl+C`를 반복하면 RunLoop와 `autoreleasepool`이 없는 Tokio `spawn_blocking` 작업 스레드에서 `NSBitmapImageRep::initWithCGImage(...).TIFFRepresentation()`이 실행돼 내부 autoreleased Objective-C 객체(및 TIFF `NSData`)가 작업 완료 시 해제되지 않고 풀 스레드가 종료될 때까지 누적된다.
- **확신**: 확인함
- **고치는 방향**: `tiff_from_bgra` 본문을 `objc2::rc::autoreleasepool(|_| { ... })`으로 감싼다.

### C6. [중간] 맥 창 녹화 추적 콜백의 `overlay::defer`가 갱신마다 새 OS 스레드로 `rect`를 값 전달해 역순 덮어쓰기 경합 발생
- **위치**: `crates/tauri-plugin-screen-ink/src/lib.rs:2354-2363`, `crates/tauri-plugin-screen-ink/src/overlay.rs:394-402`, `crates/ink-platform-macos/src/recorder.rs:738-760`, `crates/ink-app/src/record.rs:533`
- **재현 입력 → 잘못된 결과**: 맥 창 녹화 중 대상 창을 빠르게 이동하거나 직후 최소화·닫기(`Some(r1)` → `Some(r2)` → `None`)가 연속 발생하면 콜백마다 `overlay::defer`가 새 OS 스레드를 `std::thread::spawn`으로 띄워 `run_on_main_thread`를 경쟁 호출한다. 스레드 스케줄링 순서가 뒤바뀌거나 250 ms `tick()`의 `take_window_rect()`와 겹치면 오래된 `r1`이 최신 `r2`·`None`을 덮어써 녹화 꺾쇠가 옛 자리로 되돌아가거나 닫힌 창 자리에 남는다.
- **확신**: 확인함
- **고치는 방향**: Windows `rec_frame::queue_windows_rect`처럼 단일 병합 슬롯(`queued` 플래그 + 최신 값 또는 `take_window_rect()` 드레인)으로 묶어 지연 태스크를 한 번에 하나만 띄우고 최신 `rect`만 반영한다.

### C7. [중간] 트레이 팝오버에서 한글 IME 조합 상태(`isComposing`/`Process`)일 때 `Escape`·방향키가 무시됨
- **위치**: `packages/ink-ui/src/lib/models/trayMenu.js:200, 224`
- **재현 입력 → 잘못된 결과**: 텍스트 입력칸이 없는 트레이 팝오버에서 `Enter`(207-208줄)는 `isImeKey(event)`를 허용하면서 `Escape`(200줄)와 방향키/`Home`/`End`(224줄)는 `!event.isComposing`으로 막혀 있다. 한글 IME 활성 상태에서 자음으로 항목을 고른 직후(`isComposing: true` 또는 `key: 'Process', code: 'Escape'`) `Escape`나 방향키를 누르면 `{ type: 'noop' }`을 반환해 첫 키 입력이 무시된다.
- **확신**: 확인함
- **고치는 방향**: `Escape`도 `key === 'Escape' || (event.code === 'Escape' && isImeKey(event))`로 조합 여부와 무관하게 처리하고 방향키·`Home`·`End`도 `event.code` 기준으로 IME 상태와 무관하게 허용한다.

### C8. [낮음] 맥 클립보드 `write_prepared_image`가 `png`·`tiff` 모두 `None`일 때도 `pb.clearContents()`를 먼저 호출해 기존 클립보드를 지움
- **위치**: `crates/ink-platform-macos/src/clipboard.rs:28-45`, `crates/tauri-plugin-screen-ink/src/adapters.rs:62-66`
- **재현 입력 → 잘못된 결과**: `encode_png`와 `tiff_from_bgra`가 모두 실패해 `png == None && tiff == None`이면 `prepare_clipboard_image`(macOS)가 `Ok`를 반환하고, 메인 스레드의 `write_prepared_image`가 `pb.clearContents()`로 기존 사용자 클립보드를 먼저 비운 뒤 `Err("pasteboard refused image")`를 반환한다.
- **확신**: 확인함
- **고치는 방향**: `prepare_clipboard_image`와 `write_prepared_image`에서 `png.is_none() && tiff.is_none()`이면 `clearContents()` 전에 즉시 `Err`를 반환한다.

---

## 2. 가능성 목록

### P1. 판서 내보내기 작업 스레드 패닉·메인 스레드 디스패치 실패 시 문제 섬 알림 누락
- **위치**: `crates/tauri-plugin-screen-ink/src/lib.rs:1767-1780`, `packages/ink-ui/src/lib/screens/DrawOverlay.svelte:335`
- **재현 입력 → 잘못된 결과**: `spawn_blocking` 내부 패닉(`JoinError`), `prepare_draw_export` 실패, 또는 `on_main_thread` 오류 시 `draw_export`가 `Err(...)` 또는 `DrawExported::fail(...)`만 반환하고 `InkService::island(...)`를 호출하지 않으며, `DrawOverlay.svelte:335`도 반환값·rejection을 처리하지 않아 사용자에게 실패 알림이 보이지 않을 수 있다.
- **확신**: 가능성
- **고치는 방향**: `draw_export` 오류 경로에서 `complete_draw_export_copy`/`save`를 오류로 호출해 문제 섬을 띄운다.

### P2. Windows 비동기 클립보드 재시도와 상태 반영 분리로 인한 OS 클립보드-섬 알림 불일치
- **위치**: `crates/tauri-plugin-screen-ink/src/lib.rs:1001-1035`
- **재현 입력 → 잘못된 결과**: `finish_prepared_copy`가 `try_put_prepared_clipboard`(첫 번째 `on_main_thread`)와 `complete_draw_export_copy`(두 번째 `on_main_thread`)로 나뉘어 있어, 첫 번째 호출 직후 잠금이 풀린 사이에 복사 #2가 `latest_copy_seq`를 올리거나 복사 #1이 직후 실패한 경우 OS 클립보드(복사 #1)와 섬 알림(복사 #2 실패)이 어긋날 수 있다.
- **확신**: 가능성
- **고치는 방향**: 단일 `on_main_thread` 안에서 `try_put_prepared_clipboard` 성공 또는 비-`Busy` 실패 시 즉시 `complete_draw_export_copy`까지 완료하고, `Busy`일 때만 클로저 밖에서 재시도한다.

### P3. 판서 비동기 복사 직후 다른 경로(캡처·핀·색 복사)와의 클립보드 역전
- **위치**: `crates/ink-app/src/draw.rs:994-999`, `crates/ink-app/src/capture.rs:953-959`
- **재현 입력 → 잘못된 결과**: 4K 판서 `Ctrl+C` 직후 `Esc`로 판서를 닫고 1초 안에 빠른 캡처나 HEX 색 복사를 실행하면, 판서 `latest_copy_seq`는 갱신되지 않으므로 작업 스레드 완료 뒤 실행된 판서 클립보드 등록이 방금 복사한 캡처·HEX 값을 덮어쓸 수 있다.
- **확신**: 가능성
- **고치는 방향**: `InkService` 공통 `clipboard_seq` 카운터를 두고 모든 클립보드 쓰기 진입 시 증가시킨다.

### P4. Windows `prepare_image` / `dib24` 직접 호출 시 0 크기·짧은 버퍼 검증 부재
- **위치**: `crates/ink-platform-windows/src/clipboard.rs:13-30, 119-134`
- **재현 입력 → 잘못된 결과**: `draw_export` 경로에서는 `DrawExportMeta::parse`·`prepare_draw_export`가 사전에 검증하지만, 공개 함수 `prepare_image`·`dib24` 자체에는 `w == 0 || h == 0 || bgra.len() < w * h * 4` 검사가 없어 직접 호출 시 0×0 DIB 또는 `bgra` 슬라이스 범위 초과 패닉이 날 수 있다.
- **확신**: 가능성
- **고치는 방향**: `prepare_image` 진입부에 크기 0 및 버퍼 길이 검사를 추가한다.

### P5. `Selector::handle(Input::Up)`에서 `State::Adjust`가 놓는 좌표 `p`를 무시함
- **위치**: `crates/ink-domain/src/selection.rs:413-416`
- **재현 입력 → 잘못된 결과**: `State::Drag`는 `Input::Up(p, Left)`에서 마지막 `p`로 `rect_between`을 다시 계산하지만 `State::Adjust`는 직전 `Move`의 `*cur`만 확정하므로, 마지막 `Move` 없이 `Up`으로 좌표가 뛰면 마지막 위치가 반영되지 않는다.
- **확신**: 가능성
- **고치는 방향**: `State::Adjust`의 `Input::Up`에서도 `p`에 대해 자석 보정·`adjust_rect`를 한 번 더 계산한다.

### P6. `recog-replay --min-top1 NaN` 입력 시 부동소수점 비교가 항상 통과로 처리됨
- **위치**: `crates/ink-platform-fake/src/bin/recog-replay.rs:42-45, 106-113`
- **재현 입력 → 잘못된 결과**: `--min-top1 NaN`을 넘기면 `f64::parse`는 성공하고 `got + 1e-9 < min`이 `false`가 되어 종료 코드 0(`통과`)으로 끝난다.
- **확신**: 가능성
- **고치는 방향**: `parse_opts`에서 `!v.is_finite() || !(0.0..=100.0).contains(&v)`를 오류로 거부한다.

---

## 3. 맥 전체 검사 결과 표

모든 무거운 검사는 `/Users/bodyking/.local/bin/resource-guard` 아래에서 순차로 한 번씩 실행했으며, `CARGO_TARGET_DIR=/Users/bodyking/Desktop/Architecture/screen-ink/target`을 사용해 기존 빌드 캐시를 공유했다. JS 시험·타입 검사를 위해 worktree에 임시 `node_modules` 심볼릭 링크를 두었다가 검사 직후 제거했다.

| 검사 항목 | 실행 명령 | 종료 코드 | 통과 | 실패 | 무시 | 비고 |
| --- | --- | ---: | ---: | ---: | ---: | --- |
| macOS Rust 워크스페이스 시험 | `/Users/bodyking/.local/bin/resource-guard run --profile test --wait-seconds 900 -- bash -c 'export PATH=/opt/homebrew/opt/rustup/bin:/opt/homebrew/opt/llvm/bin:$PATH CARGO_TARGET_DIR=/Users/bodyking/Desktop/Architecture/screen-ink/target; cargo test --workspace --exclude screen-ink --exclude ink-platform-windows -- --test-threads=1'` | 0 | 410 | 0 | 5 | 29개 결과(`doc-tests` 7개 포함). 무시 5건은 모두 `ink-platform-macos` 실기·설치판 전용 시험 |
| macOS Rust Clippy | `/Users/bodyking/.local/bin/resource-guard run --profile build --wait-seconds 900 -- bash -c 'export PATH=/opt/homebrew/opt/rustup/bin:/opt/homebrew/opt/llvm/bin:$PATH CARGO_TARGET_DIR=/Users/bodyking/Desktop/Architecture/screen-ink/target; cargo clippy --workspace --exclude screen-ink --all-targets -- -D warnings'` | 0 | 통과 | 0 | - | 경고 0건 (`2.86s`) |
| JS/UI 단위 시험 | `/Users/bodyking/.local/bin/resource-guard run --profile test --wait-seconds 900 -- npm test -- --test-concurrency=1` | 0 | 299 | 0 | 0 | `@screen-ink/client` 37 통과 + `@screen-ink/ui` 262 통과 (`node --test` 기반이므로 `--maxWorkers=1` 대신 `--test-concurrency=1` 사용) |
| Svelte 타입·접근성 검사 | `/Users/bodyking/.local/bin/resource-guard run --profile test --wait-seconds 900 -- npm run check` | 0 | 통과 | 0 | - | `@screen-ink/ui`: 0 errors, 0 warnings / `@screen-ink/app`: 0 errors, 0 warnings |
| Windows 크로스 검사 (`check` + `clippy`) | `CARGO_TARGET_DIR=/Users/bodyking/Desktop/Architecture/screen-ink/target sh scripts/check-windows.sh` | 0 | 통과 | 0 | - | `x86_64-pc-windows-msvc` 대상 `cargo check` (`3.17s`) + `cargo clippy --all-targets -- -D warnings` (`2.90s`), 경고 0건 |
| i18n 키 정합성 검사 | `node scripts/i18n-build.mjs --check` | 0 | 통과 | 0 | - | 출력: `i18n 확인: 1352키` |

- 무시된 Rust 시험 5건(`ink-platform-macos`):
  - `ax::tests::실제_맨앞_창_색인`
  - `recorder::tests::실제_멈춘_화면도_영상이_끝까지`
  - `recorder::tests::실제_모니터_녹화_2초`
  - `updater::tests::실제_설치판으로_받기_확인`
  - `window_shot::tests::실제_맨앞_창_한_장`
- 실패한 검사가 없어 실패 원문은 없다.

## 고침(X6b)

| 항목 | 고친 동작 | 회귀 시험 |
| --- | --- | --- |
| C3 | 확정 범위에서 주석 도구나 스포이트를 켜면 손잡이 커서를 해제하고 포인터가 떠나면 저장된 커서도 지운다. | 오버레이 모델에서 확정·도구·스포이트 상태별 커서를 확인한다. |
| C4 | 화면 끝으로 범위를 줄여도 마지막 1 px이 화면 안에 남는다. | 음수 원점의 화면에서 네 변을 각각 반대 끝 너머로 끈다. |
| P5 | 손잡이를 놓은 물리 좌표에서 자석 보정과 경계 계산을 적용한다. | 마지막 이동 뒤 다른 좌표에서 놓아 창 오른쪽 경계에 붙는지 확인한다. |

---

## 4. 고침(G4d)

- 작업 브랜치: `r3/g4d`

| 결함 id | 고친 커밋 | 시험 이름 | 결과 |
| --- | --- | --- | --- |
| C1 | `5677f9b` | `C1: trigger 없는 영구 팝오버는 Esc 뒤 다시 열어도 항목과 메뉴 초점이 유지된다` | 고침 |
| C7 | `5677f9b` | `C7: 한글 IME 조합 중에도 Escape·방향키·Home·End가 동작한다` | 고침 |
| C2 | `47fb30a` | `adapters::tests::동시_저장_경합에서도_두_파일이_같은_폴더에_생긴다`, `adapters::tests::이미_있는_파일_오류는_사진_폴더로_대체하지_않고_폴더_불가일_때만_대체한다` | 고침 |
| C5 | `55c167f` | `clipboard::tests::작업_스레드_반복_tiff_생성은_autoreleasepool로_메모리를_누적하지_않는다` | 고침 |
| C8 | `55c167f` | `clipboard::tests::빈_준비_이미지는_기존_클립보드를_지우지_않고_오류를_돌려준다`, `adapters::tests::맥_빈_클립보드_이미지는_준비_단계에서_거절한다` | 고침 |
| C6 | `aa80937` | `tests::맥_창_녹화_추적_큐는_연속_갱신을_한_번으로_묶어_최종_none을_반영한다` | 고침 |
| P1 | `18aae71` | `내보내기_오류_알림은_복사와_저장_문제_섬을_띄운다`, `tests::p1_판서_내보내기_패닉과_준비_실패와_디스패치_실패는_실패_알림_경로를_탄다` | 고침 |
| P2 | `18aae71` | `tests::p2_복사_등록과_상태_반영은_성공과_즉시_실패에서_메인_스레드를_한_번만_탄다` | 고침 |
| P4 | `99969e0` | `clipboard::tests::빈_크기나_짧은_버퍼는_dib와_prepare_image에서_거절한다` (`x86_64-pc-windows-msvc` 크로스 `check`/`clippy` 통과, Windows 실기 실행은 미실행) | 고침 |
| P6 | `99969e0` | `tests::min_top1은_유한한_0에서_100_사이만_허용한다` | 고침 |

### Windows 확인(W36)

슉쇽 0.4.0 x64 포터블, `4347da1f142d41ed0f84ff323be4f7589f94ebbf`. C2~C4는 오른쪽 FHD·100% 화면에서 확인했다.

| 항목 | 판정과 실기 결과 |
| --- | --- |
| C1 | 통과 5/5. 팝오버에서 `Esc`, 트레이에서 다시 열기, `↓`·`Enter`로 영역 찍기 실행. [트레이 실기](../2026-11-28/win-screen-check.md#w36-재확인) |
| C2 | 통과. 판서에서 `Ctrl+S` 두 번의 입력 묶음이 380ms 안에 끝났고, 지정한 하나의 시험 폴더에서 PNG 2개(각 130,021바이트)를 확인했다. 같은 초에 157ms 안으로 두 번 누른 재시험에서도 기본 이름과 `(2)`가 붙은 PNG가 같은 폴더에 생성됐다(각 129,993바이트). |
| C3 | 통과. 범위 확정 뒤 왼쪽 손잡이 위에서는 좌우 크기 조절 커서가 나타났다. `P`로 펜을 고른 뒤 해당 커서가 해제되고 본문에는 펜 끝의 붉은 원형 표시가 나왔다. 실제 붉은 획도 그려졌다. |
| C4 | 통과. 오른쪽 끝에 맞춘 `(5400, 410)`의 360×200 범위 왼쪽 변을 x=5759까지 끌었다. `(5759, 410)`의 1×200이 화면 안에 남았고 복사 PNG 200px 모두 원본과 일치했다. 검은 화소 0개였다. |
| C7 | 조합 경로 미확인. 한국어 입력기에서 `한/영`·`T` 뒤 표시 `A`. 이 상태에서 `↓`로 초점 이동, `Esc`로 닫기를 확인했다. |

## 맥 실기(2026-11-29, 서명판 0.4.0 후보 `dae2b18`, 4K 200% 주 화면)

| 항목 | 결과 |
| --- | --- |
| S5 F1 확대경 C 색 복사 | 통과 — 클립보드 글자 `#FFFFFF`(커서 아래 흰 바탕), 캡처는 계속 열려 있음 |
| S5 Shift 표기 바꾸기 | 미실행 — 합성 입력으로 Shift 단독 키가 앱에 전달되지 않음(도구 한계). Windows W36에서 확인 |
| 판서 복사(G4d 뒤 회귀) | 통과 — 클립보드 PNG 3840×2160 |
| C2 판서 1초 안 Ctrl+S 두 번 | 통과 — 같은 폴더에 PNG 2장(3840×2160), 시험 그림은 확인 뒤 지움 |
| C1 트레이 Esc 뒤 다시 열기(최종 빌드 `4f8d507`) | 통과 — 앞 앱이 Claude가 아님을 확인한 뒤 Esc: 팝오버 닫힘 2/2, 다시 연 팝오버에서 ↓·Enter → 첫 항목 "영역 찍기"가 캡처 화면을 엶 2/2(메뉴가 비지 않고 초점이 처음). 첫 회는 아이콘 클릭이 열기가 아니라 닫기로 먹어 제외. C7 한글 조합은 Windows W39에서 입력기 상태로 판정 |

## 맥 자동 업데이트 — 게시 전 확인(2026-11-29)

게시 전에는 앱이 GitHub "최신" 릴리스(0.3.2)만 보므로 끝까지(받기 → 바꿔 끼우기 → 다시 켜기) 시험할 수 없다. 게시 전에 볼 수 있는 것만 확인했다.

| 항목 | 결과 |
| --- | --- |
| 초안의 `latest-mac.json` ↔ `Shookshok_0.4.0_aarch64.app.zip` | SHA-256 일치(`4ef4c629ad391d01…`), 판 0.4.0, 주소 `releases/download/v0.4.0/…app.zip` |
| 풀린 앱 | 판 0.4.0, `codesign --verify --deep --strict` 통과, 서명 요구 사항(DR)이 설치판과 같음 → 덮어 설치 뒤 권한 유지 조건 충족 |
| 업데이트 코드 받기·확인 단계 | `updater::tests::실제_설치판으로_받기_확인`(file:// 목록, 해시 틀리면 거절) 통과 |
| 바꿔 끼우기(업데이트 코드 `stage`→`install`) | 통과 — 공개 0.3.2 app.zip을 푼 **임시 사본**에 초안의 0.4.0 app.zip을 돌림: 판 0.3.2 → 0.4.0, 서명 요구 사항 같음, 옛 꾸러미(`.old-*`) 지워짐(`updater::tests::실제_바꿔_끼우기_확인`, 변수를 줄 때만 도는 시험). 다시 열기는 같은 앱이 켜져 있어 새로 뜨지 않음(실제 업데이트는 옛 앱이 끝난 1초 뒤 연다) |
| 앱 안 흐름(새 판 알림 섬 → [지금 업데이트] → 다시 켠 뒤 권한) | 게시 뒤 확인 — 앱은 GitHub "최신" 릴리스만 보므로 게시 전에는 할 수 없다(runbook-0.4.0.md 게시 뒤 절차) |

## 맥 클립보드를 다른 앱이 읽는지(M6)·알림 배너(M5) — 2026-11-29

| 항목 | 결과 |
| --- | --- |
| M6 판서 복사 → 다른 앱 읽기 | 통과 — 일반 클립보드에 `public.png`·`public.tiff`, `NSImage(pasteboard:)`로 읽은 그림 3840×2160(붙여 넣는 앱이 읽는 길과 같음) |
| M6 F1 범위 복사 → 다른 앱 읽기 | 통과 — PNG·TIFF, 400×300 pt로 끈 범위가 800×580 px(아래 변이 근처 창 경계에 자석으로 붙음, Alt로 끌 수 있음) |
| M5 알림 배너가 떠 있을 때 F2 | 막힘 — `osascript display notification`이 배너를 띄우지 않음(알림 센터 창은 숨은 층 그대로, 새 권한 창도 없음). 스크립트 알림은 시스템 설정 › 알림에서 허용해야 뜬다 → 사용자 권한. 알림 센터 창이 있는 상태의 F2 강조는 1단계에서 통과 |

## 맥 트레이 한글 입력기 실기(2026-11-29, 최종판 `13a63f0`)

입력 소스 `com.apple.inputmethod.Korean.2SetKorean`(두벌식 한글) 상태에서 메뉴 막대 아이콘으로 팝오버를 열고(앞 앱이 Claude가 아님을 확인) `T`(ㅅ) → `Enter` → "슉쇽 설정" 창이 열림 **3/3**(매번 접근성 [닫기]로 창을 닫고 다시). Windows는 팝오버 안에서 입력기가 꺼져(`WM_IME_CONTROL` 0x0) 영문 키 경로로 3/3(W36·W39). 두 OS 모두 한국어 사용자의 `ㅅ` → 설정 경로가 통과.

## 게시 뒤 맥 자동 업데이트 실기(0.3.2 → 0.4.0) — 2026-11-30

공개 `v0.3.2`의 `Shookshok_0.3.2_aarch64.app.zip`(SHA-256 `c28a5dbe…`, 공개 목록과 일치)을 `/Applications`에 풀어 깔고(서명 요구 사항이 0.4.0 후보판과 같음: 인증서 잎 `H"1e4c5a05…"`), `open -g --env SCREEN_INK_UPDATE_DELAY_SECS=15`로 켰다. 4K 200% 주 화면 + FHD 보조 화면, 밝은 모양(`AppleInterfaceStyle` 없음). 앞 앱이 Claude가 아님을 확인한 뒤에만 키를 보냈고, 권한 창(UserNotificationCenter)은 한 번도 뜨지 않았다.

| 단계 | 결과 |
| --- | --- |
| 0.3.2 켜기 | pid 29777, `launch time 282 ms` |
| 새 판 알림 섬 → [지금 업데이트] | 켠 뒤 18초에 섬의 [지금 업데이트]를 접근성(AXPress)으로 누름. 로그 `update staged 0.4.0`(15초 뒤) → `update installed 0.4.0 — relaunching`(1초 뒤) |
| 받은 꾸러미 | 캐시 `update-0_4_0/update.zip` SHA-256 `868c40e7…` = 게시된 `latest-mac.json` |
| 다시 켜짐 | 새 pid 30321(옛 앱이 끝난 1초 뒤), `ShookShok ready`·`launch time 270 ms`. 판 0.4.0, `codesign --verify --deep --strict` 통과, 서명 요구 사항 같음, `/Applications`에 옛 꾸러미(`.old-*`) 남지 않음 |
| 화면 기록 권한 유지 | 통과 — `fn+F1` → 텍스트 편집기 빈 문서 위 400×270 pt 끌기 → `Enter` → 클립보드 PNG 806×540(평균 색 #FFFFFF = 빈 문서. 권한이 없으면 배경화면만 찍힌다) |
| 손쉬운 사용 권한 유지 | 통과 — `fn+F2`에서 커서 아래 창이 잡혀 안내 섬 '창 캡처 · TextEdit · 1312×844'(창 656×422 pt × 2), 로그 `ax index 11 elements in 42 ms` |
| 트레이 아이콘 평상(최종 빌드) | 구별됨, 다만 윤곽 약함 — 메뉴 막대 바탕 RGB(100,83,71). 흰 펜촉 대비 7.3:1로 또렷하지만 먹색 원 몸통은 중앙값 1.25:1, 가장자리 2.2:1 |
| 트레이 아이콘 녹화 중 | 구별됨 — `fn+F3` 범위 806×540 녹화(4.2초, `mic=true`, H.264+AAC) 중 빨간 원(평균 RGB 220,82,82, 휘도 대비 1.84:1이지만 채도 차이가 큼) + 짙은 고리 2.36:1. 멈춘 뒤 평상 그림으로 돌아옴(화소 같음). MP4는 확인 뒤 지움 |

새로 본 것:

- **N1(경미) 밝은 모양 + 어두운 배경화면에서 트레이 고리 빠짐**: 메뉴 막대가 배경화면을 비쳐 어둡게 그려지고 이웃 상태 아이콘은 흰색인데, `menu_bar_is_light()`가 `AppleInterfaceStyle`만 보고 밝은 막대로 판정한다. 그래서 어두운 막대에 넣는 밝은 고리가 빠져 먹색 원이 갈색 막대에 묻힌다(1.25:1). 녹화 고리도 짙은 색(#1A1A1A)으로 그려진다. 상태 아이콘 단추의 `effectiveAppearance`(막대가 실제로 쓰는 모양)로 판정하면 된다.
- **N2(경미) 업데이트 캐시가 쌓임**: `~/Library/Caches/com.ssamuniverse.shookshok/update-<판>/`(zip + 푼 앱, 판마다 약 19MB)를 설치 뒤에도 지우지 않는다. 지금 `update-0_3_0`·`update-0_3_2`·`update-0_4_0` 세 개, 57MB.
- 참고: 로그 시각은 UTC다(07:58 KST가 `22:58`로 찍힘).
