# X4 — 릴리스 CI 초록 + SignPath 신청 자료 (Codex astra high · deep)

- 보내기: `agent-bridge ask --from claude --to codex --tier deep --cwd <저장소> --wait 14000 - < 이 파일의 --- 아래`
- 맡는 진척: `D11`, P4 관문 "CI 릴리스 빌드 초록". 병렬 묶음(G3c·X5·G4a·G4b)과 파일이 겹치지 않는다.

---

[일감 X4-release-ci — release-msix 워크플로를 초록으로 + 맥 릴리스 빌드 작업 추가 + SignPath Foundation 신청 자료 (PRD-3차 §5.4·D11)]
사용자에게 보이는 보고와 모든 출력은 한국어로 쓴다(커밋 메시지·주석·문서 포함, 코드 식별자·명령·경로만 원문). 맡은 범위는 묻지 않고 끝내고, 자기 브랜치에 커밋·푸시까지 한다. 착오 없이: 수치·해시·실행 번호를 지어내지 않는다(모두 명령 출력에서 옮긴다).

작업 폴더: /Users/bodyking/Desktop/Architecture/screen-ink 에서
  git fetch origin && git worktree add ../screen-ink-wt/x4 -b r3/x4 origin/feat/foundation
그 worktree 안에서만 일하고 `git push -u origin r3/x4`. feat/foundation·main에 직접 푸시하지 않는다. 태그를 만들거나 푸시하지 않는다. 릴리스(초안 포함)를 만들지 않는다. docs/progress/progress.json은 고치지 않는다.

고칠 수 있는 파일: `.github/workflows/release-msix.yml`, 새 워크플로 파일(예: `.github/workflows/release-mac.yml`), `docs/store/msix-packaging.md`, 새 `docs/release/signpath/` 아래 파일, 워크플로가 부르는 포장 스크립트(`scripts/package-*.ps1`·`scripts/*msix*`)의 CI 전용 수정. **고치지 않는 것**: `.github/workflows/ci.yml`(다른 일감이 인식 검사를 더한다), `docs/release/checklist-2.md`, `docs/store/microsoft-store-listing.md`, 앱 코드(crates·packages·apps의 소스).

먼저 읽기: docs/plans/2026-11-28/PRD-3차-마무리.md §5.4·§10, docs/store/msix-packaging.md, .github/workflows/release-msix.yml, scripts/release-win.ps1·scripts/package-portable.ps1·scripts/release-mac.sh·scripts/mac-build-dmg.sh.

할 일:
1. 실패 원인 찾기: `gh run list --workflow release-msix.yml -L 5`, `gh run view <id> --log-failed`(v0.3.2 실행 46131617616 포함). 실패 단계와 원인을 문서에 적는다.
2. 고치기: release-msix를 고쳐 **workflow_dispatch에서는 산출물(artifact)만 올리고 릴리스는 만들지 않게**, 태그 push일 때만 초안 릴리스에 붙이게 한다(지금 동작을 확인하고 그렇지 않으면 바꾼다). SignPath 단계는 `SIGNPATH_ENABLED != 'true'`면 건너뛰는 그대로 둔다(비밀값 없이 초록이어야 한다).
3. 맥 작업: 맥 러너에서 서명 없이(애드혹 서명) `.app`·`.dmg`를 빌드해 산출물로 올리는 워크플로(dispatch·태그 push). 비밀값 없이 초록.
4. 실제로 돌려 초록 확인: `gh workflow run <파일> --ref r3/x4`(입력이 있으면 기본값) → `gh run watch <id> --exit-status`. 실패하면 로그를 읽고 고쳐 다시. 같은 실패 3회면 그 접근을 바꾸고, 끝내 안 되면 막힘으로 보고. 산출물 이름·크기를 `gh run view <id>`에서 옮겨 적는다. (네트워크·gh가 막혀 돌릴 수 없으면 그 사실을 보고하고 actionlint 같은 정적 검사까지만.)
5. SignPath Foundation 신청 자료 `docs/release/signpath/`: 신청서에 넣을 프로젝트 설명(오픈 소스·라이선스·저장소·빌드가 GitHub Actions에서 재현 가능함), 서명 정책 문구(무엇을·누가·어떤 조건에서 서명하는지, 릴리스 승인자), 워크플로 연결 방법(필요한 Variables·Secrets 이름 — 값은 쓰지 않는다), 신청 절차와 사람이 할 일 목록. 공식 요구 사항은 SignPath Foundation 공개 문서 원문을 열어 확인하고 출처 URL을 적는다(확인 못 한 것은 [미확인]).
6. 문서 `docs/store/msix-packaging.md`에 "CI 릴리스(3차)" 절: 실패 원인, 고친 것, 초록 실행 번호·산출물, 태그 때 동작.
검사: 워크플로 실행 결과가 검사다. 로컬 코드 검사는 미실행(코드 안 바꿈).
커밋: 한국어 메시지, 끝에 빈 줄 뒤 `Co-Authored-By: Codex <noreply@openai.com>`. force·--no-verify 금지. idea-v1.html·idea-v2.html·prototype-v1.html·research/는 넣지 않는다.
끝 보고: 실패 원인, 고친 파일, 초록 실행(워크플로·실행 번호·산출물), SignPath 자료 파일 목록, 사람이 할 일, 브랜치·커밋 해시, 미실행·막힘.
