# G3b — 4K 판서 복사 멈칫 고침 + 새 장면 수집·판정 + 인식 CI 기준선 (Antigravity 네온 오케스트레이션)

- 보내기: `agent-bridge send --from claude --to antigravity --wake --tier complex --cwd <저장소> - < 이 파일의 --- 아래`
- 맡는 진척: `4.7`(고침), `3-HOLDOUT`·`3f-docs`·`3f-win-cases`·`R2-CAP`(W29), `7.3`(CI). 다음 묶음 G3c(W31 다시 재기·W28 시나리오)·G3d(W30 Snipaste)는 이 묶음을 합친 뒤 총괄이 보낸다.

---

[일감 G3b-export-holdout — ① 판서 복사·저장의 무거운 변환을 UI 스레드 밖으로(4.7) ② Windows 새 장면 ≥ 60점 수집·판정(W29) ③ 새 장면 재생을 CI 기준선에 고정(7.3) — PRD-3차 §2·§5.3]
사용자에게 보이는 보고와 모든 출력은 한국어로 쓴다(커밋 메시지·주석·문서 포함, 코드 식별자·명령·경로만 원문). 맡은 범위는 묻지 않고 끝내고, 자기 브랜치에 커밋·푸시까지 한다. 착오 없이: 아래 순서를 그대로 지키고, 수치·해시를 지어내지 않는다(모두 Windows 보고·파일·명령 출력에서 옮긴다).

작업 폴더: 저장소 /Users/bodyking/Desktop/Architecture/screen-ink 에서
  git fetch origin && git worktree add ../screen-ink-wt/g3b -b r3/g3b origin/feat/foundation
그 worktree 안에서만 일한다. 끝나면 `git push -u origin r3/g3b`. feat/foundation에 직접 푸시하지 않는다. docs/progress/progress.json은 고치지 않는다(총괄이 고친다).

먼저 읽기: docs/plans/2026-11-28/PRD-3차-마무리.md §2·§5.3·§6, docs/handoff/windows-remote-setup.md(§3 일감 받기·§4 화면 도우미·§5 머리말), docs/plans/2026-11-28/briefs/README.md·send-win.sh·G3a-win-measure.md(지난 묶음 본보기)·W29-win-holdout.md, docs/benchmark/2026-11-28-windows-p3-measure.md(특히 "미달 원인 가설 및 다음 일감 제안"), bench/recog/holdout/README.md.

순서(②를 먼저 보내고, 기다리는 동안 ①을 한다):

② W29 보내기 — 맨 먼저.
  1. `ssh win 'powershell -File C:\agents\status.ps1'`로 실행 중인 Windows 일감이 없는지 본다. 있으면 끝날 때까지 기다린다(다른 일감과 겹쳐 보내지 않는다).
  2. worktree 루트에서 `sh docs/plans/2026-11-28/briefs/send-win.sh W29-win-holdout complex`를 백그라운드로 돌린다. 브리프 W29-win-holdout.md 본문은 고치지 않는다(머리의 "W28 끝난 뒤"는 혼자 실행하라는 뜻이고, 지금은 W28을 뒤로 미뤘으니 W29 단독 실행이면 된다). 셸이 끊기면 `~/.local/bin/win-agent wait W29-win-holdout`으로 다시 기다린다.
  3. 끝나면 받기: `~/.local/bin/win-agent fetch W29-win-holdout` → `git log origin/feat/foundation..refs/remotes/win/W29-win-holdout`의 커밋을 r3/g3b에 cherry-pick → 문서·사례 수치가 보고와 같은지 대조. 규칙 확인: `crates/ink-domain/src/recog.rs`·`crates/ink-vision/`이 바뀌었으면 그 커밋은 받지 않고 보고에 적는다. 새 사례는 `bench/recog/holdout/`에만 있어야 하고 `bench/recog/cases/`·`baseline.json`은 그대로여야 한다.
  4. 맥에서 재생: `/Users/bodyking/.local/bin/resource-guard run --profile test --wait-seconds 600 -- bash -c 'export PATH=/opt/homebrew/opt/rustup/bin:$PATH; cargo run -q -p ink-platform-fake --bin recog-replay -- --holdout --min-top1 80'`. 결과(점 수·Top-1·Top-3·실패 장면)를 W29 문서의 Windows 결과와 나란히 적는다. 목표: 새 장면 ≥ 60점, Top-1 ≥ 80%. 못 닿으면 인식 규칙은 고치지 말고 실패 장면별 원인 가설을 문서 끝에 적는다.
  5. Windows 정리(꼭): `ssh win 'git -C C:\dev\screen-ink worktree remove --force C:\dev\wt\W29-win-holdout; git -C C:\dev\screen-ink branch -D win/W29-win-holdout; Unregister-ScheduledTask -TaskName agent-W29-win-holdout -Confirm:$false'`, 맥에서 `git update-ref -d refs/remotes/win/W29-win-holdout`. 끝으로 `ssh win 'git -C C:\dev\screen-ink worktree list'`가 원본 한 줄인지 확인.

③ 7.3 CI 기준선 — ②의 4가 통과(Top-1 ≥ 80%)했을 때만.
  - `.github/workflows/ci.yml`의 "크롬·웹뷰2의 V 단독…" 단계 뒤에 새 단계 "새 장면(hold-out) 인식 Top-1 80% 검사"를 더한다: `cargo run -p ink-platform-fake --bin recog-replay -- --holdout --min-top1 80`. CI가 Windows 러너인지 맥 러너인지 ci.yml을 읽고 같은 job에 넣는다. 사례 파일이 CI에서 쓰일 수 있게 저장소에 들어 있는지(.gitignore에 걸리지 않는지) `git ls-files bench/recog/holdout | wc -l`로 확인한다.
  - 못 닿았으면 CI 단계는 더하지 않고 그 까닭을 보고한다.

① 4.7 고침 — W29를 기다리는 동안.
  문제(실측): Windows 4K에서 판서 복사(Ctrl+C) 10회 중 UI 메시지 루프 멈춤 최대 104.59 ms·100 ms 초과 4회(목표 ≤ 100 ms·초과 0). 저장은 최대 85.29 ms로 통과. 원인 가설: `crates/tauri-plugin-screen-ink/src/lib.rs`의 `draw_export`가 동기 명령이라 메인 스레드에서 33 MB 복제·`rgba_to_bgra`·썸네일·PNG 인코딩·`crates/ink-platform-windows/src/clipboard.rs`의 dib24 변환·GlobalAlloc 복사·SetClipboardData를 모두 한다.
  목표: 메인 스레드에 남는 일을 "서비스 상태 갱신 + 결과 알림 + 클립보드 핸들 등록"으로 줄이고, 픽셀 변환·PNG 인코딩·DIB 만들기·파일 쓰기는 작업 스레드에서 한다. 저장·복사 결과(그림 크기·색·PNG 유효성·클립보드 형식 CF_DIB·PNG)는 지금과 같아야 한다.
  지킬 것:
   - 서비스(`Ink` 잠금 안의 `ink_app` 서비스)는 메인 스레드에서만 만진다는 기존 불변식을 지킨다(주석 참고). 바꾸는 쪽은 "무거운 순수 계산을 서비스 호출 앞·뒤로 빼서 작업 스레드로" 하는 것이다. 예: 명령을 `async`로 바꾸고 `tauri::async_runtime::spawn_blocking`에서 검증·변환·인코딩을 한 뒤, `app.run_on_main_thread`로 서비스에 준비된 결과를 넘기는 방식. 더 나은 방식이 있으면 써도 되지만 문서에 까닭을 적는다.
   - 같은 길을 쓰는 다른 곳(F1 캡처 Enter 복사·저장, 핀 복사)은 이번 범위 밖이다. 공용 함수를 바꾸면 그 호출부의 동작이 그대로인지 시험으로 확인한다.
   - 맥(`crates/ink-platform-macos/src/clipboard.rs`, NSPasteboard)도 결과가 같아야 한다. 맥 쪽은 컴파일·시험만 하고 실기는 총괄이 합칠 때 한다.
   - 순서 보장: 복사를 빠르게 두 번 눌러도 마지막 결과가 클립보드에 남고, 판서가 닫힌 뒤 늦게 끝난 작업이 서비스를 망가뜨리지 않는다(세션 번호 검사는 지금 `draw_export`에 있다 — 유지).
   - `crates/ink-platform-fake/tests/draw.rs`의 draw_export 시험은 모두 통과해야 하고, 새 경로(준비 단계와 반영 단계 분리)에 시험을 더한다: 크기 불일치 거절, 세션 불일치 거절, 복사 결과 바이트가 이전과 같음.
  검사(바뀐 범위 한 번, 커밋 직전 한 번):
   - resource-guard로 `cargo test -p ink-app -p ink-platform-fake -p tauri-plugin-screen-ink -- --test-threads=1`, `cargo clippy --workspace --exclude screen-ink --all-targets -- -D warnings`
   - `sh scripts/check-windows.sh`(Windows 대상 교차 검사·clippy)
  문서: docs/benchmark/2026-11-28-windows-p3-measure.md 끝 "미달 원인 가설" 절 아래에 "고침(G3b)" 소절 — 바꾼 구조(메인 스레드에 남은 일 목록), 커밋 해시, 검사 결과, "Windows 다시 재기는 W31에서".
  W31 브리프: `docs/plans/2026-11-28/briefs/W31-win-export-remeasure.md`를 W27 브리프 형식으로 써서 커밋한다(보내지는 않는다 — 다음 묶음 G3c가 보낸다). 내용: r3/g3b가 합쳐진 origin/feat/foundation 릴리스 빌드 사본, W27과 같은 조건(포터블·전용 프로필·Ctrl+Alt+F1/F3·단색 격자 HTML·rb20-watch.ps1)으로 4K 판서 복사·저장 각 10회, 목표 UI 최대 ≤ 100 ms·초과 0·시간 초과 0·결과 10/10, 이어서 회귀 확인(모니터별 F1 진입 20회 p95 ≤ 150 ms·검은 화면 0), 결과는 같은 문서에 "다시 재기(W31)" 절로.

커밋: 한국어 메시지, 끝에 빈 줄 뒤 `Co-Authored-By: Gemini (antigravity) <noreply@google.com>`(Windows 커밋은 그대로 cherry-pick). 고침·CI·문서·브리프를 의미 단위로 나눠 커밋. force·--no-verify 금지. idea-v1.html·idea-v2.html·prototype-v1.html·research/는 넣지 않는다.
시간: 3시간 안에 끝낸다. W29가 늦어 시간이 모자라면 끝난 것만 푸시하고 남은 단계를 보고에 적는다.
끝 보고(이 순서로): ① 4.7 고침 — 메인 스레드에 남긴 일, 바꾼 파일, 시험 수·결과 ② W29 — 새 장면 점 수·Windows Top-1/Top-3·맥 재생 Top-1/Top-3·실패 장면, #12 가린 그림 결과, 3f-docs·3f-win-cases 판정 ③ 7.3 — CI 단계 더했는지 ④ 브랜치·커밋 해시 목록 ⑤ Windows 정리 결과 ⑥ 미실행·사람 확인 필요.
