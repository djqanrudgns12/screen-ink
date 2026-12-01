# G3c — 4K 복사 다시 재기 + 시나리오 카드 + 인식 일반화 고침 (Antigravity 네온 오케스트레이션)

- 보내기: `agent-bridge ask --from claude --to antigravity --tier complex --cwd <저장소> --wait 11400 - < 이 파일의 --- 아래`
- 맡는 진척: `4.7`(W31 다시 재기), `7.2`(W28), `3-HOLDOUT`(인식 고침 — 새 장면 1차 78.1% 미달). 다음 묶음 G3d(새 장면 2차 수집 W32 → CI 고정 7.3 → Snipaste 대조 W30)는 이 묶음을 합친 뒤 총괄이 보낸다.

---

[일감 G3c-remeasure-recog — ① W31: 4.7 고침 뒤 4K 판서 복사·저장 다시 재기 ② W28: 시나리오 카드 S1~S15 ③ 인식 일반화 고침(새 장면 1차 Top-1 78.1% → 원인 유형별 고침) ④ W32 브리프(새 장면 2차) — PRD-3차 §2·§5.3]
사용자에게 보이는 보고와 모든 출력은 한국어로 쓴다(커밋 메시지·주석·문서 포함, 코드 식별자·명령·경로만 원문). 맡은 범위는 묻지 않고 끝내고, 자기 브랜치에 커밋·푸시까지 한다. 착오 없이: 아래 순서를 그대로 지키고, 수치·해시를 지어내지 않는다(모두 Windows 보고·파일·명령 출력에서 옮긴다).

작업 폴더: 저장소 /Users/bodyking/Desktop/Architecture/screen-ink 에서
  git fetch origin && git worktree add ../screen-ink-wt/g3c -b r3/g3c origin/feat/foundation
그 worktree 안에서만 일한다. 끝나면 `git push -u origin r3/g3c`. feat/foundation에 직접 푸시하지 않는다. docs/progress/progress.json은 고치지 않는다(총괄이 고친다).

기준 판: origin/feat/foundation(34dcb82 이후). 4.7 고침(작업 스레드 분리)과 총괄의 경합 고침(판서를 닫은 뒤 끝난 복사·저장도 반영, 34dcb82)이 들어 있다.

먼저 읽기: docs/plans/2026-11-28/PRD-3차-마무리.md §2·§5.3·§6, docs/handoff/windows-remote-setup.md(§3·§4·§5), docs/plans/2026-11-28/briefs/README.md·send-win.sh·G3b-export-holdout.md(지난 묶음)·W28-win-scenarios.md·W31-win-export-remeasure.md, docs/benchmark/2026-11-28-holdout.md(새 장면 1차 결과·실패 가설), docs/benchmark/2026-11-28-recog-replay.md(X1 인식 고침·재생 방법), docs/prd/08-smart-capture.md §5.

Windows 일감은 한 번에 하나만: 보내기 전에 `ssh win 'powershell -File C:\agents\status.ps1'`로 실행 중인 일감이 없는지 본다. 받은 뒤에는 꼭 정리한다(일감 이름 <J>):
  ssh win 'git -C C:\dev\screen-ink worktree remove --force C:\dev\wt\<J>; git -C C:\dev\screen-ink branch -D win/<J>; Unregister-ScheduledTask -TaskName agent-<J> -Confirm:$false'
  맥: git update-ref -d refs/remotes/win/<J>  (win/win/<J> 꼴 ref가 생겼으면 그것도)
  끝으로 ssh win 'git -C C:\dev\screen-ink worktree list'가 원본 한 줄인지 확인.
받기는 `~/.local/bin/win-agent fetch <J>` → `git log origin/feat/foundation..refs/remotes/win/<J>` 커밋을 r3/g3c에 cherry-pick → 문서 수치를 보고와 대조. 셸이 끊기면 `~/.local/bin/win-agent wait <J>`.

순서:
1. W31 보내기(맨 먼저): worktree 루트에서 `sh docs/plans/2026-11-28/briefs/send-win.sh W31-win-export-remeasure standard`를 백그라운드로. 브리프 본문은 고치지 않는다. 목표: 4K 판서 복사·저장 각 10회, UI 최대 ≤ 100 ms·100 ms 초과 0·시간 초과 0·결과 10/10, F1 진입 모니터별 20회 p95 ≤ 150 ms·검은 화면 0. 못 닿으면 원인 가설을 문서에 적는다(고치지 않는다).
2. W31을 기다리는 동안 ③ 인식 고침을 한다(아래).
3. W31 받기·정리 → 이어서 W28 보내기: `sh docs/plans/2026-11-28/briefs/send-win.sh W28-win-scenarios standard`. 기다리는 동안 ③을 이어 한다. 끝나면 받기·정리.
4. ③을 끝내고 ④ W32 브리프를 쓴다.

③ 인식 일반화 고침 — 지킬 것(과적합 방지가 이 일의 핵심이다):
  - 새 장면 1차(`bench/recog/holdout/` ho-*)는 이번 고침의 진단 자료로 썼으므로 이제 "개발 세트"다. 고침의 최종 판정은 G3d가 새로 뜨는 새 장면 2차(W32)로 한다. 그래서 고침은 **실패 유형**(가설 문서의 ① 200% 배율에서 1~2 px 어긋난 경계·큰 영역 우선순위 ② 카드·폼·탐색 막대 같은 컨테이너 여백 ③ 가림 인지 뒤 둥근 그림의 남은 변 ④ 대비가 약한 캔버스 안 눈금)에 대한 일반 규칙으로만 한다. 특정 장면의 좌표·크기·색·이름에 맞춘 조건, 사례별 예외, 문턱값을 사례에 맞춰 하나씩 깎는 조정은 하지 않는다. 바꾼 규칙마다 "어떤 유형을 왜 고치는지"를 문서에 적는다.
  - 고칠 수 있는 곳: `crates/ink-domain/src/recog.rs`, `crates/ink-vision/`. 시험 자료(`bench/recog/cases/`·`baseline.json`·`bench/recog/holdout/*.json`의 정답)는 고치지 않는다. ho-win32 `목록 첫 행`(정답 720 px vs 보이는 400 px)은 정답 자료 문제로 보고에만 적는다.
  - 관문(모두 지켜야 커밋한다 — 하나라도 못 지키면 그 규칙 변경은 되돌린다):
    · 기존 실제 287점 재생: Top-1 ≥ 261/287(90.9%), Top-3 ≥ 269/287(93.7%), 기존에 맞히던 점의 손실 ≤ 2점(잃은 점은 이름을 적는다), G3 ≥ 95.3%
    · 합성 사례 16/16, `cargo test -p ink-domain -p ink-vision -p ink-platform-fake` 통과
    · 커서 처리 p95 ≤ 1.0 ms(X1 문서의 측정법)
    · 새 장면 1차(개발 세트) Top-1 ≥ 85%를 목표로 한다(2차에서 80%를 넘길 여유). 못 닿아도 관문을 지킨 개선은 커밋하고 결과를 적는다.
  - 명령: X1 문서와 bench/recog/README.md의 recog-replay 사용법을 따른다(기본 = 287점, `--holdout` = 새 장면). 맥의 무거운 명령은 `/Users/bodyking/.local/bin/resource-guard run --profile test --wait-seconds 600 -- bash -c 'export PATH=/opt/homebrew/opt/rustup/bin:$PATH; …'`.
  - 문서: docs/benchmark/2026-11-28-holdout.md 끝에 "인식 일반화 고침(G3c)" 절 — 바꾼 규칙과 까닭, 전·후 표(287점 Top-1/Top-3/손실, G3, 합성, 커서 p95, 개발 세트 Top-1/Top-3 사례별), 커밋 해시.
  - 검사(커밋 직전 한 번): `cargo test -p ink-domain -p ink-vision -p ink-platform-fake -- --test-threads=1`, `cargo clippy --workspace --exclude screen-ink --all-targets -- -D warnings`, `sh scripts/check-windows.sh`.

④ W32 브리프 `docs/plans/2026-11-28/briefs/W32-win-holdout2.md`(W29 형식, 보내지 않는다 — G3d가 보낸다):
  - 새 장면 2차 ≥ 60점: 1차(ho-web·ho-4k·ho-canvas·ho-occluded·ho-win32)와 **다른 새 시험 페이지·배치**로 만든다(1차 페이지 파일을 재사용하지 않는다). 4K 200% 장면, 가림 장면(둥근 그림 포함), 캔버스, Win32 시험 앱 장면을 고르게 넣는다. 개인정보 0.
  - 저장 위치는 1차와 섞이지 않게 따로(예: `bench/recog/holdout2/`), 필요하면 recog-replay에 세트 지정 옵션(예: `--holdout-dir`)을 ③과 함께 더해 두고 브리프에 사용법을 적는다(시험 하나 포함).
  - 인식 규칙 수정 금지, 287점·1차 자료 변경 금지. 목표 Top-1 ≥ 80%.

커밋: 한국어 메시지, 끝에 빈 줄 뒤 `Co-Authored-By: Gemini (antigravity) <noreply@google.com>`(Windows 커밋은 그대로 cherry-pick). 의미 단위로 나눠 커밋. force·--no-verify 금지. idea-v1.html·idea-v2.html·prototype-v1.html·research/는 넣지 않는다.
시간: 3시간 안에 끝낸다. 모자라면 끝난 것만 푸시하고 남은 단계를 보고에 적는다.
끝 보고(이 순서로): ① W31 — 복사·저장 표(UI 최대·초과·시간 초과·결과)와 F1 회귀, 판정 ② W28 — 카드별 통과/결함/미실행 개수와 결함 목록 ③ 인식 고침 — 바꾼 규칙, 전·후 표, 관문 판정 ④ W32 브리프·추가한 옵션 ⑤ 브랜치·커밋 해시 목록 ⑥ Windows 정리 결과 ⑦ 미실행·사람 확인 필요.
