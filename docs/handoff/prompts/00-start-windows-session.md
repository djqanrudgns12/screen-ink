# 00. Windows 새 세션 시작·상태 파악

- **언제 쓰나**: Windows PC(`C:\dev\screen-ink`)에서 새 에이전트 세션을 열어 현재 상태와 다음 할 일을 빠르게 파악할 때
- **누가**: 사용자(붙여 넣기) → Windows 에이전트(Claude Code · Codex · Antigravity)
- **사전 조건**: Windows PC 로그인, 저장소 `C:\dev\screen-ink` 존재
- **사용자 승인 필요 여부**: 아니오 (읽기·상태 확인 전용, 코드/설정 변경 없음)
- **대상 진척 id**: 없음

```text
슉쇽(screen-ink) Windows PC 작업을 이어서 시작한다.
모든 보고와 출력은 한국어로 쓰고(코드 식별자·명령·경로만 원문), 사실을 지어내지 마라. 확인 못 한 값은 [미확인]으로 적는다.

[저장소 위치]
- C:\dev\screen-ink 로 이동한다. 경로가 다르면 PC에서 screen-ink 저장소를 찾아 이동한 뒤 실제 경로를 보고에 적는다.

[먼저 할 일 (코드·설정은 고치지 마라)]
1. 현재 git 상태를 확인한다(작업 트리가 깨끗할 때만 최신화):
   git fetch origin
   git status -sb
   git log -n 5 --oneline
   깨끗하면 아래를 실행해 origin/feat/foundation(v0.4.0 태그 18db228 이후, 기준 커밋 e2fe026) 최신을 맞춘다:
   git checkout feat/foundation
   git pull --rebase origin feat/foundation
   (미커밋 변경이나 다른 브랜치가 있으면 건드리지 말고 그대로 보고한다.)
2. 아래 문서를 순서대로 읽는다:
   - docs/progress/README.md (전체 진척 표 · 남은 일 요약)
   - docs/plans/2026-11-28/human-checklist.md (특히 맨 아래 "부록 — 남은 23개 항목" 표)
   - docs/handoff/prompts/README.md (프롬프트 묶음 목록 · 추천 순서)
   - docs/handoff/2026-11-30-windows-handoff.md (있으면 함께 읽고, 없으면 [미확인]으로 적는다)

[끝 보고 형식]
1. 저장소 경로·현재 브랜치·HEAD 해시·워킹 트리 깨끗함 여부
2. 현재 판(v0.4.0 이후)과 진척 현황(전체 % · 남은 항목 수) 5줄 요약
3. 지금 바로 시작할 수 있는 다음 일 3개 추천:
   - 각 항목마다 ① 진척 id 및 한 줄 이유, ② 그대로 쓸 수 있는 docs/handoff/prompts/<파일명>.md 경로, ③ 사용자 승인 필요 여부를 적는다.
4. 아무것도 수정하지 않고 사용자 지시를 기다린다.
```
