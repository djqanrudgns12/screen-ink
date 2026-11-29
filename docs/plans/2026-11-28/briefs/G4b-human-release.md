# G4b — 사람 몫 체크리스트 + 릴리스 점검표 + 0.4.0 준비 (Antigravity 네온 오케스트레이션)

- 보내기: `agent-bridge ask --from claude --to antigravity --tier complex --cwd <저장소> --wait 11400 - < 이 파일의 --- 아래`
- 맡는 진척: P5 관문(PRD-3차 §10), `7.5`, `3-REL-040`(준비만). 병렬 묶음과 파일이 겹치지 않는다.

---

[일감 G4b-human-release — ① 사람 몫 체크리스트를 따라 하기만 하면 되는 절차서로 ② 릴리스 점검표(7.5) 남은 줄 정리 ③ 0.4.0 릴리스 노트·절차서 초안 (PRD-3차 §5.4·§5.5·§10)]
사용자에게 보이는 보고와 모든 출력은 한국어로 쓴다(커밋 메시지·주석·문서 포함, 코드 식별자·명령·경로만 원문). 맡은 범위는 묻지 않고 끝내고, 자기 브랜치에 커밋·푸시까지 한다. 착오 없이: 수치·해시·URL을 지어내지 않는다(모두 파일·명령 출력·원문에서 옮긴다).

작업 폴더: /Users/bodyking/Desktop/Architecture/screen-ink 에서
  git fetch origin && git worktree add ../screen-ink-wt/g4b -b r3/g4b origin/feat/foundation
그 worktree 안에서만 일하고 `git push -u origin r3/g4b`. feat/foundation에 직접 푸시하지 않는다. docs/progress/progress.json은 읽기만 한다(고치지 않는다). 판 번호를 올리지 않는다. 태그·릴리스를 만들지 않는다.

고칠 수 있는 파일: 새 `docs/plans/2026-11-28/human-checklist.md`, `docs/plans/2026-11-28/PRD-3차-마무리.md`의 §10 끝에 그 파일을 가리키는 한 줄만, `docs/release/checklist-2.md`, 새 `docs/release/notes-0.4.0.md`, 새 `docs/release/runbook-0.4.0.md`. 그 밖은 고치지 않는다.

먼저 읽기: docs/plans/2026-11-28/PRD-3차-마무리.md 전체, docs/progress/progress.json(`phase`가 P4·P5인 항목과 note), docs/release/checklist-2.md, docs/store/*.md, docs/handoff/mac-self-sign.md, scripts/release-mac.sh·scripts/release-win.ps1, git log v0.3.2..origin/feat/foundation --oneline.

할 일:
1. human-checklist.md: §10의 6묶음을 진척 항목(id)별로 펼친다. 줄마다 — 준비물, 단계(누를 키·열 화면·실행할 명령을 그대로), 기대 결과(수치 목표는 PRD §2에서), 결과를 적을 곳(진척 id와 문서 경로), 걸리는 시간, 되돌리는 법(설정 바꾸기 줄은 꼭). 학교 PC·서명·스토어처럼 순서가 있는 묶음은 순서를 지킨다. 맨 위에 "한 번에 하는 순서"(가장 적게 왔다 갔다 하는 순서)와 전체 예상 시간. 한 사람이 처음 봐도 따라 할 수 있게 쓴다.
2. checklist-2.md: 각 줄을 지금 상태로(통과·남음·사람 몫), 근거 커밋·문서를 단다. 7.5의 남은 줄이 무엇인지 끝에 요약.
3. notes-0.4.0.md: v0.3.2 이후 바뀐 것(git log)을 사용자 말로 묶은 릴리스 노트(한·영), 자동 업데이트 섬에 들어갈 세 줄(release-mac.sh의 노트1~3 인자로 쓰는 것, 각 40자 안팎), 알려진 한계. 아직 안 끝난 일(새 장면 인식 2차·Snipaste 대조·W31 등)은 "확정 전" 표시로 자리만 둔다.
4. runbook-0.4.0.md: 0.4.0 내는 순서 — 관문 확인 표(PRD §2 목표 대 현재 값, 진척 근거), 판 번호 올리는 파일 목록(tauri.conf.json·package.json·package-lock 등 실제 파일을 찾아서), 맥 빌드·초안(release-mac.sh), Windows 빌드·초안(release-win.ps1·CI), 게시 전 확인, 게시 명령, 게시 뒤 자동 업데이트 확인(맥 0.3.2 → 0.4.0, SCREEN_INK_UPDATE_DELAY_SECS 사용법), 되돌리기.
검사: 문서만이라 코드 검사 미실행. 문서 안 링크가 실제 파일을 가리키는지 한 번 확인(깨진 링크 0).
커밋: 한국어 메시지, 끝에 빈 줄 뒤 `Co-Authored-By: Gemini (antigravity) <noreply@google.com>`. force·--no-verify 금지. idea-v1.html·idea-v2.html·prototype-v1.html·research/는 넣지 않는다.
시간: 3시간 안.
끝 보고: 체크리스트 줄 수·묶음별 예상 시간, 7.5 남은 줄, 0.4.0 관문 표(목표·현재·판정), 바꾼·만든 파일, 브랜치·커밋 해시, 미실행.
