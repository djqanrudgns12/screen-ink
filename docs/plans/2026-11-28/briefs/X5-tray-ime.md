# X5 — 트레이 메뉴 한글 첫 글자 이동 보강 + Windows 재확인 브리프 (Codex astra high · deep)

- 보내기: `agent-bridge ask --from claude --to codex --tier deep --cwd <저장소> --wait 14000 - < 이 파일의 --- 아래`
- 맡는 진척: `R2-UI-TRAY`(W26 #1 한국어 결함). 병렬 묶음과 파일이 겹치지 않는다.

---

[일감 X5-tray-ime — 트레이 팝오버를 열면 입력기 표시가 `가`→`A`로 바뀌어 `ㅅ`(T)로 "설정"에 못 가던 것 보강 + Windows 재확인 브리프 W33 (진척 R2-UI-TRAY)]
사용자에게 보이는 보고와 모든 출력은 한국어로 쓴다(커밋 메시지·주석·문서 포함, 코드 식별자·명령·경로만 원문). 맡은 범위는 묻지 않고 끝내고, 자기 브랜치에 커밋·푸시까지 한다. 착오 없이: 수치·해시를 지어내지 않는다.

작업 폴더: /Users/bodyking/Desktop/Architecture/screen-ink 에서
  git fetch origin && git worktree add ../screen-ink-wt/x5 -b r3/x5 origin/feat/foundation
그 worktree 안에서만 일하고 `git push -u origin r3/x5`. feat/foundation에 직접 푸시하지 않는다. docs/progress/progress.json은 고치지 않는다.

고칠 수 있는 파일: `packages/ink-ui/src/lib/models/trayMenu.js`·`trayMenu.test.js`, `packages/ink-ui/src/lib/components/TrayPopover.svelte`, 필요하면 Windows 트레이 팝오버 창의 입력기 처리(`crates/ink-platform-windows/` 또는 `crates/tauri-plugin-screen-ink/`의 `cfg(windows)` 부분만), 새 브리프 `docs/plans/2026-11-28/briefs/W33-win-tray-ime.md`. 그 밖은 고치지 않는다.

먼저 읽기: docs/qa/2026-11-28/win-screen-check.md(W26 재확인 #1: "두벌식 입력을 켠 상태에서 팝오버를 열면 입력 표시가 가에서 A로 바뀝니다. 한/영 → T(ㅅ) → Enter를 눌러도 설정이 열리지 않습니다"), trayMenu.js의 `imeChoseongOf`·`resolveMenuKeyAction`, TrayPopover.svelte, docs/plans/2026-11-28/briefs/W26-recheck032.md(형식).

할 일(TDD — 시험 먼저):
1. 원인 정리: (a) 팝오버가 열리면 글 쓰는 칸이 아닌 메뉴에 초점이 가서 Windows 입력기가 영문 상태(`A`)로 보인다 → 사용자는 `ㅅ`을 누를 생각으로 T를 누르지만 메뉴는 `t`를 받는다. (b) 사용자가 한/영을 눌러 한글로 바꾼 뒤 T를 누르면 `Process`/조합 중 이벤트가 온다 → `imeChoseongOf`가 처리하는지, 조합이 남아 다음 키(Enter)가 먹히지 않는지 확인한다. 각 경우의 KeyboardEvent 값(key·code·isComposing)을 Chromium/WebView2 문서·기존 시험으로 근거를 대고 문서에 적는다.
2. 보강: 라틴 글자가 왔는데 그 글자로 시작하는 항목이 없으면, 같은 물리 키(`code`)의 두벌식 자음(T→ㅅ 등)으로 첫 글자 이동을 한 번 더 시도한다(영어 화면에서는 영어 첫 글자가 먼저). 조합 중 이벤트 뒤 Enter가 항목을 실행하도록 한다(조합이 남으면 끝내거나 무시). 메뉴를 다시 그릴 필요 없이 키 처리만 바꾼다.
3. 시험: trayMenu.test.js에 경우별 시험(영문 상태 T → 설정, 한글 조합 T → 설정, 조합 뒤 Enter 실행, 영어 화면 t → 영어 항목 우선, 대문자·Shift, 일치 없음 → 움직이지 않음). `npm test -w @screen-ink/ui -- trayMenu`(또는 저장소의 해당 시험 명령)로 통과.
4. 브리프 W33(보내지 않는다 — 총괄이 Windows 대기열에서 보낸다): `send-win.sh W33-win-tray-ime standard` 형식. 내용: 이 고침이 든 origin/feat/foundation 릴리스 사본(포터블)으로 한국어 화면에서 ① 입력기 영문 상태로 팝오버 → T → Enter = 설정 열림 ② 한/영으로 한글 → T → Enter = 설정 열림 ③ ↓·Enter 회귀 ④ 영어 화면 첫 글자 회귀. 각 3회, 스크린숏은 판정 뒤 지움, 결과는 docs/qa/2026-11-28/win-screen-check.md에 "W33 재확인" 절.
검사(커밋 직전 한 번): ui 시험(위), Windows 코드를 바꿨으면 `sh scripts/check-windows.sh`, 안 바꿨으면 미실행.
커밋: 한국어 메시지, 끝에 빈 줄 뒤 `Co-Authored-By: Codex <noreply@openai.com>`. force·--no-verify 금지. idea-v1.html·idea-v2.html·prototype-v1.html·research/는 넣지 않는다.
끝 보고: 원인(경우별 이벤트 값과 근거), 바꾼 파일, 시험 수·결과, W33 브리프, 브랜치·커밋 해시, 미실행.
