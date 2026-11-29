# G3d — 새 장면 2차 판정 + 인식 CI 고정 + Snipaste 대조 (Antigravity 네온 오케스트레이션, Windows 대기열)

- 보내기: `agent-bridge ask --from claude --to antigravity --tier complex --cwd <저장소> --wait 11400 - < 이 파일의 --- 아래`
- 맡는 진척: `3-HOLDOUT`(최종 판정), `7.3`(CI), `3f-snipaste`(W30). 그 뒤 Windows 대기열 G3e(W33 트레이·W34 스토어 스크린숏·설치·W35 캡처 진입)는 총괄이 보낸다.

---

[일감 G3d-holdout2-snipaste — ① W32: 처음 보는 새 장면 2차 ≥ 60점 수집·판정(Top-1 ≥ 80%) ② 통과하면 인식 CI 기준선 고정(7.3) ③ W30: Snipaste 대조·D1~D22 재발 점검 — PRD-3차 §2·§5.3]
사용자에게 보이는 보고와 모든 출력은 한국어로 쓴다(커밋 메시지·주석·문서 포함, 코드 식별자·명령·경로만 원문). 맡은 범위는 묻지 않고 끝내고, 자기 브랜치에 커밋·푸시까지 한다. 착오 없이: 아래 순서를 그대로 지키고, 수치·해시를 지어내지 않는다(모두 Windows 보고·파일·명령 출력에서 옮긴다).

작업 폴더: /Users/bodyking/Desktop/Architecture/screen-ink 에서
  git fetch origin && git worktree add ../screen-ink-wt/g3d -b r3/g3d origin/feat/foundation
그 worktree 안에서만 일하고 `git push -u origin r3/g3d`. feat/foundation에 직접 푸시하지 않는다. docs/progress/progress.json은 고치지 않는다.

기준 판: origin/feat/foundation(9a350f9 이후) — G3c 인식 일반화 고침(de5bc31)과 `recog-replay --holdout-dir`가 들어 있다.

먼저 읽기: docs/plans/2026-11-28/PRD-3차-마무리.md §2·§5.3, docs/handoff/windows-remote-setup.md(§3·§4·§5), docs/plans/2026-11-28/briefs/README.md·send-win.sh·G3c-remeasure-recog.md(지난 묶음 — Windows 받기·정리 절차 그대로 쓴다)·W32-win-holdout2.md·W30-win-snipaste.md, docs/benchmark/2026-11-28-holdout.md(1차·G3c 고침), bench/recog/README.md.

Windows 일감은 한 번에 하나만(보내기 전 `ssh win 'powershell -File C:\agents\status.ps1'`). 받기: `~/.local/bin/win-agent fetch <J>` → `git log origin/feat/foundation..refs/remotes/win/<J>` 커밋을 cherry-pick → 수치 대조. 정리(꼭): `ssh win 'git -C C:\dev\screen-ink worktree remove --force C:\dev\wt\<J>; git -C C:\dev\screen-ink branch -D win/<J>; Unregister-ScheduledTask -TaskName agent-<J> -Confirm:$false'`, 맥 `git update-ref -d refs/remotes/win/<J>`(win/win/<J>도), 끝에 `ssh win 'git -C C:\dev\screen-ink worktree list'`가 원본 한 줄. 빈 폴더가 남으면 `ssh win 'Remove-Item -Recurse -Force C:\dev\wt\<J>'`. 셸이 끊기면 `win-agent wait <J>`.

순서:
1. W32: `sh docs/plans/2026-11-28/briefs/send-win.sh W32-win-holdout2 complex`(백그라운드). 브리프 본문은 고치지 않는다. 받기 규칙: `crates/ink-vision/`·`crates/ink-domain/src/recog.rs`·`bench/recog/cases/`·`baseline.json`·`bench/recog/holdout/`(1차)가 바뀐 커밋은 받지 않고 보고한다. 새 사례는 `bench/recog/holdout2/`에만.
2. 맥 재생: `cargo run -q -p ink-platform-fake --bin recog-replay -- --holdout-dir bench/recog/holdout2 --min-top1 80`(resource-guard). Windows 결과와 나란히 사례별 표. **이 판정이 최종이다 — 2차 장면을 보고 인식 규칙을 고치지 않는다.** 미달이면 실패 유형 가설만 문서에 적는다.
3. 7.3 CI(2가 통과했을 때만): `.github/workflows/ci.yml`의 "크롬·웹뷰2의 V 단독…" 단계 뒤에 "새 장면 인식 Top-1 80% 검사" 단계 두 줄 — `--holdout --min-top1 80`(1차·개발 세트)과 `--holdout-dir bench/recog/holdout2 --min-top1 80`(2차). 같은 job에. `git ls-files bench/recog/holdout2 | wc -l`로 사례 파일이 저장소에 들어갔는지 확인. 푸시 뒤 `gh run watch`로 r3/g3d의 ci 실행이 초록인지 확인(안 되면 막힘으로 보고).
4. W30: `sh docs/plans/2026-11-28/briefs/send-win.sh W30-win-snipaste standard`. 점 집합은 287점 + 새 장면 1차 + 2차(2차가 없으면 1차까지). 받기·정리.
문서: 2차 결과는 docs/benchmark/2026-11-28-holdout.md에 "새 장면 2차(W32) — 최종 판정" 절, Snipaste는 W30 브리프가 정한 문서.
검사(커밋 직전 한 번): `cargo test -p ink-platform-fake -- --test-threads=1`, 워크플로를 바꿨으면 CI 실행 결과.
커밋: 한국어 메시지, 끝에 빈 줄 뒤 `Co-Authored-By: Gemini (antigravity) <noreply@google.com>`(Windows 커밋은 그대로 cherry-pick). force·--no-verify 금지. idea-v1.html·idea-v2.html·prototype-v1.html·research/는 넣지 않는다.
시간: 3시간 안. 모자라면 W30을 남기고 끝난 것만 푸시한 뒤 남은 단계를 보고한다.
끝 보고(이 순서로): ① W32 — 점 수·장면별 Windows/맥 Top-1·Top-3, 최종 판정 ② 7.3 — CI 단계·실행 번호·결과 ③ W30 — 슉쇽 대 Snipaste 표, D1~D22 재발 여부 ④ 브랜치·커밋 해시 ⑤ Windows 정리 결과 ⑥ 미실행·사람 확인 필요.
