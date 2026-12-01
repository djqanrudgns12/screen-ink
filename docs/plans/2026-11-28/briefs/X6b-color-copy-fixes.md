# X6b — F1 확대경 C 색 복사만 + 검토 결함 C3·C4·P5 (Codex astra high · deep)

- 보내기: `agent-bridge ask --from claude --to codex --tier deep --cwd <저장소> --wait 14000 - < 이 파일의 --- 아래`
- X6(r3/x6, 4c81226)은 **합치지 않는다**: S1 "제자리 진입 강조"는 결함이 아니라 사용자 결정(docs/prd/08-smart-capture.md:165 — 진입 순간 기본값 = 커서가 있는 모니터 전체, 사용자 확정 2026-11-25)인데 X6이 그 동작을 바꿨다. 총괄 브리프의 잘못.

---

[일감 X6b-color-copy-fixes — ① F1 확대경 C 색 복사(S5)만 다시 구현(진입 동작은 그대로) ② 검토 결함 C3·C4·P5 ③ 시나리오 카드 S1 정의를 사용자 결정에 맞춤]
사용자에게 보이는 보고와 모든 출력은 한국어로 쓴다(커밋 메시지·주석·문서 포함, 코드 식별자·명령·경로만 원문). 맡은 범위는 묻지 않고 끝내고, 자기 브랜치에 커밋·푸시까지 한다. 착오 없이: 수치·해시를 지어내지 않는다.

작업 폴더: /Users/bodyking/Desktop/Architecture/screen-ink 에서
  git fetch origin && git worktree add ../screen-ink-wt/x6b -b r3/x6b origin/feat/foundation
그 worktree 안에서만 일하고 `git push -u origin r3/x6b`. feat/foundation에 직접 푸시하지 않는다. docs/progress/progress.json은 고치지 않는다. 일이 끝나면 옛 브랜치를 지운다: `git push origin --delete r3/x6` 그리고 `git worktree remove --force ../screen-ink-wt/x6`(있으면).

**절대 지킬 것 — F1 진입 동작은 바꾸지 않는다**: 커서를 움직이기 전 첫 강조 = 커서가 있는 모니터 전체(F1·F3), F2 = 커서 아래 창(`Snapshot::default_highlight`). `service.rs`의 진입 경로(`warm_evidence`·`start_selection`·Windows `first_native_move`)와 `selection.rs`의 hover 조건(3 px)은 손대지 않는다. 첫 강조 지연(4K ≤ 30 ms)·진입 지연에 영향을 주는 변경 금지.

고칠 수 있는 곳: `crates/ink-app/src/capture.rs`(색 복사·키 처리 부분), `crates/ink-app/src/state.rs`(필요한 필드), `crates/ink-domain/src/selection.rs`(`adjust_rect`·`State::Adjust`의 Up 처리·색 고르기 판정만), `crates/tauri-plugin-screen-ink/src/`(입력 연결만 — 판서 내보내기·창 녹화 콜백 부분은 다른 일감이 고치는 중이라 건드리지 않는다), `packages/ink-ui/src/lib/screens/CaptureOverlay.svelte`·`packages/ink-ui/src/lib/models/captureOverlay.js`·`Magnifier.svelte`와 시험, i18n `packages/ink-ui/src/lib/i18n/areas/*.json`(고친 뒤 `node scripts/i18n-build.mjs`), `crates/ink-platform-fake/tests/`, `docs/benchmark/README.md` §6의 S1 한 줄, `docs/plans/2026-11-28/briefs/W35-win-capture-entry.md`. **고치지 않는 곳**: `crates/ink-app/src/service.rs`의 진입 경로, `crates/ink-vision/`, `crates/ink-domain/src/recog.rs`, `TrayPopover*.svelte`·`trayMenu.js`, `crates/tauri-plugin-screen-ink/src/adapters.rs`, `crates/ink-platform-macos/src/clipboard.rs`, `.github/workflows/`.

참고: X6 커밋 `4c81226`(origin/r3/x6)에 C 색 복사 구현이 있다(`magnifier_key`·`copy_color_text`·`MagnifierReady`·Shift 형식 전환·i18n). **그중 색 복사에 필요한 부분만** 옮겨 쓰고, 진입 경로를 바꾼 부분(`prepare_selection`·`service.rs` 진입 재배치·`first_native_move` 삭제·`cap.drawn` 초기값 변경)은 가져오지 않는다.

할 일(TDD — 시험 먼저):
1. S5 C 색 복사: 범위를 확정하기 전 확대경이 보일 때 `c-color` 키(기본 C, 사용자가 바꾸면 그 키)를 누르면 확대경 가운데 정지 원본 화소를 지금 표기(hex `#RRGGBB` / rgb, Shift로 전환)로 클립보드 글자에 넣고 결과 섬. 캡처는 계속. 확정 뒤에는 색 복사 안 함. 시험: fake 통합 시험(화소 값 = 클립보드, Shift → rgb, 키 바꿈 반영, 확정 뒤 무시, **진입 직후 강조 = 모니터 전체 그대로**).
2. C3: F1 확정 범위에서 주석 도구·스포이트를 켜면 `gripCss` 인라인 커서가 남는 것 — `style:cursor`를 확정 상태이고 도구·스포이트가 꺼졌을 때만, `handlePointerLeave`에서도 `gripCss = ''`. 시험(모델 수준).
3. C4: `adjust_rect`에서 화면 오른쪽·아래 끝에 붙은 범위의 반대 변을 끝까지 끌면 화면 밖 1 px 사각형 — 결과를 bounds 안에 가두고 최소 1 px을 안쪽으로 확보. 시험(오른쪽·아래·왼쪽·위 끝 네 경우).
4. P5: `State::Adjust`의 `Input::Up(p)`에서도 `p`로 자석 보정·`adjust_rect`를 한 번 더 계산. 시험.
5. 문서: docs/benchmark/README.md §6 S1 기대 칸을 "진입 때는 커서 모니터 전체(사용자 확정 2026-11-25), 커서를 움직이면 버튼 테두리에 맞춰 강조, 클릭하면 그 범위"로. W35 브리프는 S5 5회 + S1(새 정의) 5회 확인으로 고쳐 쓴다(보내지 않는다).
6. docs/qa/2026-11-29/pre-040-review.md 끝 "고침" 표에 C3·C4·P5 줄(다른 일감 G4d도 같은 표에 줄을 더하므로 **표 끝에 줄만 추가**하고 기존 줄은 고치지 않는다; 표가 없으면 "고침(X6b)" 소절을 새로).
검사(커밋 직전 한 번): resource-guard로 `cargo test -p ink-domain -p ink-app -p ink-platform-fake -p tauri-plugin-screen-ink -- --test-threads=1`, `cargo clippy --workspace --exclude screen-ink --all-targets -- -D warnings`, `sh scripts/check-windows.sh`, packages/ink-ui `npm test`·`npm run check`. 맥 무거운 명령: `/Users/bodyking/.local/bin/resource-guard run --profile test --wait-seconds 900 -- bash -c 'export PATH=/opt/homebrew/opt/rustup/bin:/opt/homebrew/opt/llvm/bin:$PATH; …'`.
커밋: 한국어 메시지, 끝에 빈 줄 뒤 `Co-Authored-By: Codex <noreply@openai.com>`. force·--no-verify 금지. idea-v1.html·idea-v2.html·prototype-v1.html·research/는 넣지 않는다.
끝 보고: 결과 표(S5·C3·C4·P5 — 고친 파일·시험), 진입 동작을 바꾸지 않았다는 근거(service.rs diff 0줄 등), 검사 결과, 브랜치·커밋 해시, 옛 브랜치 정리 결과, 미실행(맥 실기는 총괄).
