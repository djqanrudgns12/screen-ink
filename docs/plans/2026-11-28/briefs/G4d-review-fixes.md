# G4d — 0.4.0 전 검토 결함 고침 (Antigravity 네온 오케스트레이션)

- 보내기: `agent-bridge ask --from claude --to antigravity --tier complex --cwd <저장소> --wait 11400 - < 이 파일의 --- 아래`
- 근거: docs/qa/2026-11-29/pre-040-review.md(G4c). C3·C4·P5(CaptureOverlay.svelte·selection.rs)는 X6이 같은 파일을 고치는 중이라 **이 묶음에서 빼고** 총괄이 뒤에 한다.

---

[일감 G4d-review-fixes — 검토 보고서의 확정 결함 C1·C2·C5·C6·C7·C8과 가능성 P1·P2·P4·P6 고침 (0.4.0 전)]
사용자에게 보이는 보고와 모든 출력은 한국어로 쓴다(커밋 메시지·주석·문서 포함, 코드 식별자·명령·경로만 원문). 맡은 범위는 묻지 않고 끝내고, 자기 브랜치에 커밋·푸시까지 한다. 착오 없이: 결함마다 **먼저 실패하는 시험(또는 재현)을 만들고** 고친다. 재현이 안 되면 고치지 말고 "결함 아님"과 근거를 보고한다. 수치·해시를 지어내지 않는다.

작업 폴더: /Users/bodyking/Desktop/Architecture/screen-ink 에서
  git fetch origin && git worktree add ../screen-ink-wt/g4d -b r3/g4d origin/feat/foundation
그 worktree 안에서만 일하고 `git push -u origin r3/g4d`. feat/foundation에 직접 푸시하지 않는다. docs/progress/progress.json은 고치지 않는다.

**고치지 않는 파일(다른 일감이 고치는 중)**: `crates/ink-domain/src/selection.rs`, `packages/ink-ui/src/lib/screens/CaptureOverlay.svelte`, `packages/ink-ui/src/lib/models/captureOverlay.js`, `crates/ink-app/src/capture.rs`, `crates/ink-vision/`, `crates/ink-domain/src/recog.rs`, `.github/workflows/`. `crates/tauri-plugin-screen-ink/src/lib.rs`는 X6이 캡처 명령 쪽을 고칠 수 있으니 **판서 내보내기(`draw_export`·`finish_prepared_copy`·`on_main_thread`)와 창 녹화 콜백 부분만** 건드린다.

먼저 읽기: docs/qa/2026-11-29/pre-040-review.md 전체(위치·재현·고치는 방향이 있다), docs/benchmark/2026-11-28-windows-p3-measure.md의 "고침(G3b)"·"총괄 보완(34dcb82)"(판서 내보내기 설계 — 닫은 뒤 늦은 결과도 반영, 순번은 세션을 넘어 이어짐: 이 동작은 유지).

고칠 것(우선순위 순):
1. **C1 [심각] 트레이 Esc 뒤 빈 창**: `TrayPopover.svelte`는 `open`을 `$bindable(true)`로 두고 Esc에서 `open = false`로 바꿔 `{:else if open}` 블록을 없앤다. `TrayPopoverScreen.svelte`는 `open`을 묶지 않으므로 같은 영구 창을 다시 보여 줘도 메뉴가 되살아나지 않는다. 고침: trigger 없는 영구 창 팝오버에서는 Esc가 `onClose()`만 부르고(창 숨김) 내부 상태를 지우지 않게 하거나, 창이 다시 보일 때(`focus`/보임 사건) `open = true`로 되돌린다 — 둘 중 단순하고 확실한 쪽. 맥·Windows 공통. 시험: 모델/컴포넌트 수준에서 Esc → 다시 열기 → 항목이 있고 초점이 메뉴로 감.
2. **C7 트레이 IME 조합 중 Esc·방향키 무시**: `trayMenu.js` — Esc는 `key === 'Escape' || (code === 'Escape' && isImeKey)`로, 방향키·Home·End도 `code` 기준으로 조합 여부와 무관하게. 시험 추가.
3. **C2 동시 저장 TOCTOU**: `adapters.rs`의 `write_unique`가 `create_new`에서 `AlreadyExists`면 다음 번호로 다시 시도(루프). `save_png_bytes`는 폴더 접근·권한 오류일 때만 사진 폴더로 대체(AlreadyExists로 대체하지 않음). 시험: 두 스레드가 같은 stem으로 동시에 저장 → 두 파일 모두 생기고 같은 폴더.
4. **C5 맥 작업 스레드 autoreleasepool**: `ink-platform-macos/src/clipboard.rs`의 `tiff_from_bgra` 본문을 `objc2::rc::autoreleasepool`로 감싼다(작업 스레드에서 도는 다른 AppKit/CoreGraphics 호출이 판서 내보내기 길에 있으면 같이).
5. **C8 맥 빈 그림에 클립보드 지움**: `write_prepared_image`·`prepare_clipboard_image`(macOS)에서 png·tiff가 둘 다 없으면 `clearContents()` 전에 `Err`.
6. **C6 맥 창 녹화 꺾쇠 역순 덮어쓰기**: 콜백마다 `overlay::defer`로 새 스레드를 띄우지 말고, Windows `rec_frame::queue_windows_rect`처럼 최신 값 한 칸 + 대기 표시로 묶어 지연 작업을 한 번에 하나만, 최신 rect만 반영. 시험: Some(r1)→Some(r2)→None 순서 입력 → 최종 None.
7. **P1·P2 판서 내보내기 오류 경로**: `draw_export`의 작업 스레드 패닉·준비 실패·메인 스레드 디스패치 실패에서도 문제 섬(복사/저장 실패)을 띄운다. `finish_prepared_copy`는 클립보드 등록 성공(또는 Busy가 아닌 실패) 때 같은 `on_main_thread` 안에서 `complete_draw_export_copy`까지 끝낸다(Busy일 때만 밖에서 재시도).
8. **P4** `ink-platform-windows/src/clipboard.rs`의 `prepare_image`·`dib24` 진입부에 0 크기·짧은 버퍼 검사. **P6** `recog-replay`의 `--min-top1`이 유한하지 않거나 0~100 밖이면 오류.
보고서 갱신: docs/qa/2026-11-29/pre-040-review.md 끝에 "고침(G4d)" 표 — 결함 id·고친 커밋·시험 이름·결과(고침/결함 아님).
검사(커밋 직전 한 번, resource-guard로 하나씩): `cargo test -p ink-app -p ink-platform-fake -p tauri-plugin-screen-ink -p ink-platform-macos -- --test-threads=1`, `cargo clippy --workspace --exclude screen-ink --all-targets -- -D warnings`, `sh scripts/check-windows.sh`, packages/ink-ui `npm test`, `npm run check`. 맥 무거운 명령: `/Users/bodyking/.local/bin/resource-guard run --profile test --wait-seconds 900 -- bash -c 'export PATH=/opt/homebrew/opt/rustup/bin:/opt/homebrew/opt/llvm/bin:$PATH; …'`.
커밋: 결함 묶음별로, 한국어 메시지, 끝에 빈 줄 뒤 `Co-Authored-By: Gemini (antigravity) <noreply@google.com>`. force·--no-verify 금지. idea-v1.html·idea-v2.html·prototype-v1.html·research/는 넣지 않는다.
시간: 3시간 안. 모자라면 우선순위 위에서부터 끝낸 것만 푸시하고 남은 것을 보고.
끝 보고: 결함별 결과 표(id·재현 여부·고친 파일·시험·커밋), 검사 결과 표, 브랜치·커밋 해시, 미실행(맥 실기는 총괄이 합칠 때 한다).
