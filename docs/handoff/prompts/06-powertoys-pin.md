# 06. PowerToys 항상 위 충돌 · 주요 앱 5종 · 관리자 창 고정 (`6.5.1`)

- **언제 쓰나**: `WindowPinner`의 PowerToys 항상 위 충돌 감지/미해제, 5개 주요 앱 고정/풀기, 관리자 권한 창 안내를 실기로 마감할 때
- **누가**: 사용자(PowerToys 설치/설정 변경 · 주요 앱 고정/풀기 · 관리자 창 확인 · 원복) + Windows 에이전트(PowerToys 설치 여부 확인 · 시험 창 안내 · 로그 점검 · 문서/진척 갱신)
- **사전 조건**: Windows PC, Microsoft PowerToys(미설치면 설치 여부를 사용자에게 확인), 시험 창(Chrome · 한글 · PowerPoint · 탐색기 · 카카오톡 빈/시험 대화방) + 작업 관리자
- **사용자 승인 필요 여부**: **예** (PowerToys 설치/설정 변경, 관리자 권한 창 대상 시도)
- **대상 진척 id**: `6.5.1`

```text
WindowPinner(창 항상 위 고정)의 PowerToys 충돌·주요 앱 5종·관리자 권한 창 실기(6.5.1)를 진행한다.
모든 보고와 문서·커밋 메시지는 한국어로 쓴다(코드 식별자·명령·경로만 원문). 사실을 지어내지 말고 확인 못 한 값은 [미확인]으로 적는다.

[저장소 위치]
- C:\dev\screen-ink (다르면 찾아서 이동). 시작 전 깨끗한 상태에서 git fetch origin && git checkout feat/foundation && git pull --rebase origin feat/foundation 으로 최신을 맞춘다.

[먼저 읽을 문서]
- docs/plans/2026-11-28/human-checklist.md (§4-3 6.5.1)
- docs/qa/2026-11-28/win-recframe-pin.md
- docs/progress/progress.json (`6.5.1` 항목)

[할 일 단계]
1. [에이전트 몫 — 사전 점검 및 시험 창 준비]
   - PowerToys가 설치·실행 중인지 확인한다(직접 설치·설정 변경 금지):
     Get-Process PowerToys -ErrorAction SilentlyContinue
     Get-ItemProperty "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*", "HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*" -ErrorAction SilentlyContinue | Where-Object { $_.DisplayName -like "*PowerToys*" } | Select-Object DisplayName, DisplayVersion
   - 설치되어 있지 않으면 사용자에게 PowerToys 설치 허락을 묻는다(설치하지 않기로 하면 그 이유를 [미확인]으로 남기고 3~4번만 진행할지 결정 요청).
   - Chrome(시험 HTML), 탐색기(빈 시험 폴더), 메모장 등 개인정보 없는 시험 창 준비를 안내한다.
2. [사용자 몫 — PowerToys 충돌 및 고정 창 미해제 확인]
   - PowerToys 설정에서 **항상 위(Always on Top)**를 켜고 기본 키 `Win+Ctrl+T` 또는 `Alt+Shift+D`로 맞춘 뒤 슉쇽 설정 › 단축키를 연다 → PowerToys 항상 위 충돌 안내(먼저 끄는 법 안내)가 뜨는지 확인한다.
   - PowerToys 키로 메모장 창을 하나 고정한 뒤, 그 창에서 슉쇽 `Alt+Shift+D`(또는 바꾼 키)를 눌러 슉쇽이 PowerToys 표시(`AlwaysOnTop_Pinned`)를 풀지 않고 **"PowerToys가 고정한 창이에요"** 안내를 띄우는지 확인한다.
3. [사용자 몫 — 주요 앱 5종 조합 확인]
   - PowerToys 항상 위를 잠시 끈 뒤, **Chrome · 한글 · PowerPoint · 파일 탐색기 · 카카오톡(빈/시험 대화방)** 창을 차례로 슉쇽 `Alt+Shift+D`로 고정 → 다른 창을 클릭했을 때 맨 위에 남는지 확인 → 다시 `Alt+Shift+D`로 풀기(각 앱 1~2회, 총 5앱 모두 주황 테두리 추종·고정/풀기 오류 0).
4. [사용자 몫 — 관리자 권한 창 UIPI 안내 확인]
   - `Ctrl + Shift + Esc`로 연 작업 관리자 위에서 `Alt+Shift+D`를 눌러 `"관리자 권한 창이라 고정할 수 없어요"` 안내를 확인한다.
5. [에이전트 몫 — 로그 점검 및 원복 확인]
   - 앱 로그(`%LOCALAPPDATA%\com.ssamuniverse.shookshok\logs\Shookshok.log` 또는 포터블 `data\logs\Shookshok.log`)에서 오류 0건과 고정/풀기 기록을 확인한다.
   - 사용자가 원복을 마친 뒤 트레이 `[모두 풀기]` 상태로 고정 창 0개인지 확인한다.

[기대값]
- PowerToys와 상태 엇갈림 0건(충돌 안내 + PowerToys 고정 창 미해제).
- 5개 주요 앱(Chrome·한글·PowerPoint·탐색기·카카오톡) 고정·풀기 및 테두리 추종 오류 0건.
- 관리자 창 UIPI 안내 정상 표시.

[결과를 적을 문서와 진척 id]
- `docs/qa/2026-11-28/win-recframe-pin.md` 끝 또는 새 날짜 QA 보고서 `docs/qa/<날짜>/win-powertoys-pin.md`에 앱별 표 기록.
- `docs/progress/progress.json` (`6.5.1` → `done`) 갱신 후 `npm run progress` 및 `npm run progress -- --check` 실행.

[되돌리기]
- PowerToys 항상 위 설정(켬/끔 및 원래 단축키)을 시험 전 상태로 정확히 되돌린다.
- 슉쇽 트레이에서 `[모두 풀기]`를 눌러 고정된 창이 0개인지 확인한다. 시험용 창을 모두 닫는다.

[커밋·푸시 규칙]
- 한국어 커밋 메시지, 내가 수정한 파일만 `git add <파일>`(`-A` 금지). 개인정보 화면·임시 스크린숏 커밋 금지.
- `--force`·`--no-verify` 금지, `CARGO_TARGET_DIR` 변경 금지. 푸시 권한 유무에 따라 푸시 또는 커밋만 하고 보고.

[끝 보고 형식]
- PowerToys 충돌·미해제, 5개 주요 앱 표, 관리자 창 UIPI 안내 판정
- 갱신한 문서·진척 id(`6.5.1`)
- 실행한 검사 / 미실행 검사
- PowerToys 설정 원복 및 고정 창 0개 확인, 커밋·푸시 해시
```
