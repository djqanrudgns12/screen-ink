# 01. SignPath Foundation 신청·연결 (`D11`)

> **상태 (2026-11-30): 보류** — SignPath Foundation 1차 신청 미승인(대외 인지도 부족) 및 PRD 12 Direct MSIX 신규 공개 동결. 인지도 확보 후 SignPath 재신청 시에만 재개하며, 당면 Windows 배포는 Microsoft Store(`D1`→`D5`→`D6`) + PRD 12 NSIS `.exe`(`minisign`)로 진행.

- **언제 쓰나**: Windows 직접 배포용 `.msix` 코드 서명을 위해 SignPath Foundation 오픈소스 신청과 GitHub Actions 연동을 마칠 때
- **누가**: 사용자(GitHub 2FA·SignPath 신청서 제출·Secrets/Variables 등록·첫 서명 수동 승인) + Windows 에이전트(자료 점검·명령 안내·워크플로 확인·진척 갱신)
- **사전 조건**: 팀원/소유자 GitHub 2단계 인증(2FA) 활성화, 저장소 공개(`D7` 완료) 및 `README.md`의 `## Code Signing Policy` 유지
- **사용자 승인 필요 여부**: **예** (외부 사이트 신청서 작성·제출, GitHub Secrets/Variables 등록, SignPath 수동 서명 승인)
- **대상 진척 id**: `D11` (이미 CI/초안 단계 완료 처리되었으나 실제 제출·승인·서명 통과 기록으로 최종 현행화)

```text
슉쇽(screen-ink)의 SignPath Foundation 신청 및 GitHub Actions 코드 서명 연동(D11)을 진행한다.
모든 보고와 문서·커밋 메시지는 한국어로 쓴다(코드 식별자·명령·경로만 원문). 사실을 지어내지 말고, 확인 못 한 값은 [미확인]으로 적는다.

[저장소 위치]
- C:\dev\screen-ink (다르면 찾아서 이동). 시작 전 깨끗한 상태에서 git fetch origin && git checkout feat/foundation && git pull --rebase origin feat/foundation 으로 최신을 맞춘다.

[먼저 읽을 문서]
- docs/plans/2026-11-28/human-checklist.md (§1-1 D11)
- docs/release/signpath/README.md (신청서 기입 표·승인 후 연결·GitHub 설정 표)
- docs/release/signpath/policy.md (서명 정책 초안·미확정 역할)
- docs/store/msix-packaging.md (§3 릴리스 CI & SignPath Foundation 준비)
- .github/workflows/release-msix.yml
- README.md (## Code Signing Policy 절)

[할 일 단계]
1. [에이전트 몫 — 제출 전 점검]
   - README.md의 `## Code Signing Policy` 문구와 docs/release/signpath/README.md·policy.md의 최신 상태(기준 릴리스 v0.4.0 태그 18db228 포함)를 점검한다.
   - docs/release/signpath/policy.md에서 미확정인 역할(`작성자`, `검토자`, `릴리스 승인자`)과 SignPath 재단이 요구하는 공개 MSIX 릴리스 근거 여부를 정리해 사용자에게 알려 준다.
   - `gh release view v0.4.0 --repo djqanrudgns12/screen-ink` 또는 GitHub 공개 릴리스에 첨부된 자산 목록을 확인한다(Windows에 `gh` 로그인이 없으면 사용자에게 확인을 요청한다).
2. [사용자 몫 — 외부 신청 및 승인 대기]
   - GitHub `Settings › Password and authentication`에서 커미터/소유자 계정의 2단계 인증(2FA)이 켜져 있는지 확인한다.
   - https://signpath.org/apply 에서 docs/release/signpath/README.md의 내용을 참고해 신청서를 직접 작성·제출한다(행동 규범·개인정보 처리 동의는 사용자가 직접 읽고 동의).
   - SignPath 승인 후 대시보드에서 Organization, Project(`screen-ink`), Signing Policy(`release-signing`), Artifact Configuration(`msix`)을 생성하고 API 토큰과 인증서 Subject(`CN=...`)를 발급받는다.
   - GitHub 저장소 `Settings › Secrets and variables › Actions`에 아래 값을 사용자가 직접 입력한다(비밀값은 대화·파일·커밋에 절대 적지 않는다):
     * Secret: `SIGNPATH_API_TOKEN`
     * Variables: `SIGNPATH_ENABLED` (`true`), `SIGNPATH_ORGANIZATION_ID`, `SIGNPATH_PROJECT_SLUG`, `SIGNPATH_SIGNING_POLICY_SLUG`, `SIGNPATH_PUBLISHER` (`CN=...` 글자 그대로)
3. [에이전트 + 사용자 몫 — 첫 서명 워크플로 검증]
   - 사용자 승인 뒤 `gh workflow run release-msix.yml --ref feat/foundation` (또는 태그 푸시) 실행 상태와 결과를 확인한다:
     gh run list --workflow release-msix.yml -L 5 --repo djqanrudgns12/screen-ink
   - 사용자가 SignPath 웹 대시보드에서 해당 서명 요청을 수동 승인한다.
   - 생성된 `screen-ink-msix-direct-signed` 아티팩트의 서명 인증서 Subject가 `SIGNPATH_PUBLISHER`와 글자 하나까지 일치하는지 확인한다.

[기대값]
- `.github/workflows/release-msix.yml`에서 SignPath 서명 단계가 성공하고 서명된 `shookshok_<버전>_x64_direct.msix`가 출력됨.
- 인증서 Subject(`CN=...`)와 `SIGNPATH_PUBLISHER` 변수 값이 글자 하나까지 일치함.

[결과를 적을 문서와 진척 id]
- docs/release/signpath/policy.md (확정된 역할 담당자 반영)
- docs/release/checklist-2.md §8.3 (실제 SignPath 신청 승인 및 첫 서명 워크플로 실행 ID 기록)
- docs/progress/progress.json (`D11` note에 제출·승인·서명 실행 ID·날짜 반영) 후 `npm run progress` 및 `npm run progress -- --check` 실행.

[되돌리기]
- 서명 연동에 문제가 생기면 GitHub Actions Variables에서 `SIGNPATH_ENABLED`를 `false`로 바꿔 무서명 빌드로 즉시 복귀한다.

[커밋·푸시 규칙]
- 커밋 메시지는 한국어로 쓰고, 내가 수정한 파일만 `git add <파일>`로 담는다(`git add -A` 금지, 비밀값·토큰 절대 커밋 금지).
- `--force`·`--no-verify` 금지, `CARGO_TARGET_DIR` 변경 금지.
- Windows PC에 원격 푸시 권한이 있으면 푸시하고, 없으면 커밋만 하고 맥에서 가져갈 브랜치·커밋 해시를 보고한다.

[끝 보고 형식]
- 한 일 요약 (에이전트 몫 / 사용자 완료 몫 구분)
- 워크플로 실행 ID 및 서명 `.msix` 확인 결과(인증서 Subject 일치 여부, 토큰 값 미노출)
- 갱신한 문서·진척 id(`D11`)
- 실행한 검사 / 미실행 검사
- 커밋·푸시 해시, 남은 일·막힘(있다면 `03-signed-msix-tests.md`로 이어짐)
```
