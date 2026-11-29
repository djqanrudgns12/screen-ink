# G4c — 0.3.2 이후 변경 검토 + 전체 시험 (Antigravity 네온 오케스트레이션, 읽기·보고만)

- 보내기: `agent-bridge ask --from claude --to antigravity --tier complex --cwd <저장소> --wait 11400 - < 이 파일의 --- 아래`
- 맡는 진척: 0.4.0 전 회귀 확인. 코드는 고치지 않는다(보고서만) — 다른 병렬 묶음과 겹치지 않게.

---

[일감 G4c-review — v0.3.2 이후 앱 코드 변경을 정확성 위주로 검토 + 맥에서 전체 시험·린트·빌드 검사 한 번 (0.4.0 전)]
사용자에게 보이는 보고와 모든 출력은 한국어로 쓴다(커밋 메시지·주석·문서 포함, 코드 식별자·명령·경로만 원문). 맡은 범위는 묻지 않고 끝내고, 자기 브랜치에 커밋·푸시까지 한다. 착오 없이: 수치·해시·URL을 지어내지 않는다(모두 파일·명령 출력·원문에서 옮긴다).

작업 폴더: /Users/bodyking/Desktop/Architecture/screen-ink 에서
  git fetch origin && git worktree add ../screen-ink-wt/g4c -b r3/g4c origin/feat/foundation
그 worktree 안에서만 일한다. **코드·설정 파일은 고치지 않는다.** 만드는 파일은 보고서 `docs/qa/2026-11-29/pre-040-review.md` 하나. 끝나면 그 파일만 커밋해 `git push -u origin r3/g4c`.

범위: `git diff v0.3.2..origin/feat/foundation -- crates packages apps scripts`(문서·시험 자료 제외). 특히 판서 내보내기 비동기화(crates/ink-app/src/draw.rs·crates/tauri-plugin-screen-ink/src/lib.rs·adapters.rs·ink-platform-windows/src/clipboard.rs·ink-platform-macos/src/clipboard.rs), F1 범위 손보기(crates/ink-domain/src/selection.rs·CaptureOverlay.svelte·SelectionFrame.svelte), 맥 창 층(window.rs·freeze.rs·magnifier.rs), 창 녹화 콜백 defer, 트레이 팝오버 초점·한글 처리.

할 일:
1. 변경마다 읽고 실제로 틀린 동작이 나는 결함만 찾는다: 경합·교착(메인 스레드 불변식 — 서비스는 메인 스레드에서만), 자원 누수(전역 핸들·CGImage·파일), 경계 값(0 크기·홀수·두 모니터 걸침·배율 혼합), 오류 경로에서 섬 알림 누락, Windows/맥 cfg 분기 누락. 스타일·취향은 적지 않는다.
2. 결함마다: 파일:줄, 재현 입력 → 잘못된 결과, 확신(확인함/가능성), 고치는 방향 한 줄. 의심만 가는 것은 "가능성"으로 따로.
3. 전체 검사 한 번(모두 resource-guard로, 무거운 것 하나씩): `/Users/bodyking/.local/bin/resource-guard run --profile test --wait-seconds 900 -- bash -c 'export PATH=/opt/homebrew/opt/rustup/bin:/opt/homebrew/opt/llvm/bin:$PATH; cargo test --workspace --exclude screen-ink --exclude ink-platform-windows -- --test-threads=1'`, 같은 방식으로 `cargo clippy --workspace --exclude screen-ink --all-targets -- -D warnings`, `npm test --workspaces --if-present -- --maxWorkers=1`(저장소 시험 명령을 package.json에서 확인), `sh scripts/check-windows.sh`, `node scripts/i18n-build.mjs --check`(있으면). 결과 수(통과·실패·무시)를 옮긴다. 실패가 있으면 실패 원문 몇 줄과 원인 추정.
검사: 위 3이 검사다.
커밋: 보고서만, 한국어 메시지, 끝에 빈 줄 뒤 `Co-Authored-By: Gemini (antigravity) <noreply@google.com>`. force·--no-verify 금지.
시간: 3시간 안.
끝 보고: 확인한 결함 목록(심각한 것 먼저), 가능성 목록, 전체 검사 결과 표, 브랜치·커밋 해시.
