# X6 — F1 확대경 C 색 복사 + 제자리 진입 강조 (Codex astra high · deep)

- 보내기: `agent-bridge ask --from claude --to codex --tier deep --cwd <저장소> --wait 14000 - < 이 파일의 --- 아래`
- 맡는 진척: `7.2`의 S5(실패)·S1(부분). W28(docs/benchmark/2026-11-28-win-scenarios.md)에서 나옴.

---

[일감 X6-capture-entry-color — ① F1 캡처 중 C로 확대경 색 값 복사(설계된 기능인데 처리 코드가 없음) ② F1을 누른 자리의 요소를 마우스를 움직이기 전에 바로 강조 — 맥·Windows 공통 (시나리오 카드 S5·S1)]
사용자에게 보이는 보고와 모든 출력은 한국어로 쓴다(커밋 메시지·주석·문서 포함, 코드 식별자·명령·경로만 원문). 맡은 범위는 묻지 않고 끝내고, 자기 브랜치에 커밋·푸시까지 한다. 착오 없이: 수치·해시를 지어내지 않는다.

작업 폴더: /Users/bodyking/Desktop/Architecture/screen-ink 에서
  git fetch origin && git worktree add ../screen-ink-wt/x6 -b r3/x6 origin/feat/foundation
그 worktree 안에서만 일하고 `git push -u origin r3/x6`. feat/foundation에 직접 푸시하지 않는다. docs/progress/progress.json은 고치지 않는다.

고칠 수 있는 곳: `crates/ink-domain/src/selection.rs`, `crates/ink-app/src/capture.rs`(와 필요한 ink-app 파일), `crates/tauri-plugin-screen-ink/src/`(명령 연결), `packages/ink-ui/src/lib/screens/CaptureOverlay.svelte`·`packages/ink-ui/src/lib/models/captureOverlay.js`와 그 시험, 확대경 컴포넌트, i18n `packages/ink-ui/src/lib/i18n/areas/*.json`(고친 뒤 `node scripts/i18n-build.mjs`), `crates/ink-platform-fake/tests/`. **고치지 않는 것**: `crates/ink-vision/`·`crates/ink-domain/src/recog.rs`(인식 규칙 — 2차 판정 전이라 고정), `.github/workflows/`, 트레이 파일.

먼저 읽기: docs/benchmark/2026-11-28-win-scenarios.md(S1·S5 재현 순서와 기대/실제), docs/benchmark/README.md §6(S1·S5 정의), docs/shortcuts/defaults-v1.json·catalog-v1.json의 `c-color`(기본 키 C, 맥·Windows), i18n `islandUi.magnifier.copyHex`("C copy · ⇧ format"), CaptureOverlay.svelte의 `colorFormat`('hex'|'rgb')과 확대경 표시, crates/ink-app/src/capture.rs의 `copy_last_hex`(섬 칩 복사 — 같은 클립보드 글자 길), docs/prd/04-screens.md·docs/prd/08-smart-capture.md의 확대경·첫 강조 설명.

할 일(TDD — 시험 먼저):
1. S5 C 색 복사: 범위를 확정하기 전(확대경이 보일 때) 수식 없는 C를 누르면 확대경 가운데 화소의 색을 지금 보이는 형식(hex `#RRGGBB` 또는 rgb — Shift로 바꾸는 기존 형식)으로 클립보드에 글자로 넣고, 결과 섬으로 "<값> 복사" 같은 짧은 알림을 띄운다(기존 섬 문구가 있으면 재사용, 없으면 ko·en 추가, OS별 글은 `~mac`·`~win`). 캡처는 끝내지 않는다(계속 고를 수 있게). 확정 뒤나 주석 도구 키(C가 다른 도구에 쓰이면 그 단계 규칙)와 겹치지 않는지 확인하고, 사용자가 `c-color` 키를 바꿨으면 그 키를 따른다(단축키 설정을 읽는 기존 방식대로). 색 값은 정지 화면 원본(물리 화소)에서 읽는다 — 확대경이 보여 주는 값과 같아야 한다.
2. S1 제자리 진입: F1을 누를 때 커서가 이미 요소 위에 있으면, 마우스를 움직이지 않아도 첫 프레임부터 그 요소를 강조해야 한다(W28 실제: 움직이기 전엔 모니터 전체 강조). 원인을 찾아(Rust 상태 기계가 첫 이동 입력을 기다리는지, 웹뷰가 pointermove를 기다리는지) 진입 때 현재 커서 좌표로 첫 후보를 한 번 구하게 고친다. 맥·Windows 모두. 첫 강조 지연 목표(4K ≤ 30 ms, docs/benchmark/2026-11-28-windows-highlight.md)를 깨지 않게, 진입 경로에 무거운 동기 작업을 더하지 않는다.
3. 시험: ink-platform-fake 통합 시험(진입 직후 후보 = 커서 아래 요소, C → 클립보드 글자 = 그 화소 hex, Shift 형식 rgb, 확정 뒤 C 동작, 키 바꿈 반영), UI 모델 시험(`node --test` — packages/ink-ui 시험 명령은 package.json의 `node --test "src/lib/**/*.test.js"`).
4. 브리프 W35(보내지 않는다 — 총괄이 Windows 대기열에서 보낸다): `docs/plans/2026-11-28/briefs/W35-win-capture-entry.md`, W28 형식. 이 고침이 든 origin/feat/foundation 포터블로 S1·S5를 각 5회 다시(4K·FHD), 결과는 docs/benchmark/2026-11-28-win-scenarios.md에 "W35 재확인" 절.
검사(커밋 직전 한 번): resource-guard로 `cargo test -p ink-domain -p ink-app -p ink-platform-fake -p tauri-plugin-screen-ink -- --test-threads=1`, `cargo clippy --workspace --exclude screen-ink --all-targets -- -D warnings`, `sh scripts/check-windows.sh`, packages/ink-ui `npm test`. 맥 무거운 명령: `/Users/bodyking/.local/bin/resource-guard run --profile test --wait-seconds 900 -- bash -c 'export PATH=/opt/homebrew/opt/rustup/bin:/opt/homebrew/opt/llvm/bin:$PATH; …'`.
커밋: 한국어 메시지, 끝에 빈 줄 뒤 `Co-Authored-By: Codex <noreply@openai.com>`. force·--no-verify 금지. idea-v1.html·idea-v2.html·prototype-v1.html·research/는 넣지 않는다.
끝 보고: S5·S1 원인(파일:줄), 고친 구조, 바꾼 파일, 시험 수·결과, W35 브리프, 브랜치·커밋 해시, 미실행(맥 실기는 총괄이 합칠 때 한다).
