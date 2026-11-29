# 05. 관리자 권한 작업 관리자 캡처(RB-13) · UAC 보안 데스크톱 (`3f-win-cases` · `2.6`)

- **언제 쓰나**: 남은 유일한 인식 사례 종류 `RB-13`(관리자 권한 작업 관리자 위 캡처·고정 제한 안내)과 `S13` UAC 보안 데스크톱 무시 동작을 확인할 때
- **누가**: 사용자(작업 관리자 실행·UAC 보안 데스크톱에서 키 누르기·RB-13 사례 저장 승인) + Windows 에이전트(사례 환경 준비·개인정보 0 검증·인식 재생 회귀 확인·문서/진척 갱신)
- **사전 조건**: Windows PC(관리자 상승 가능한 계정), 일반 권한으로 실행된 슉쇽
- **사용자 승인 필요 여부**: **예** (관리자 권한 상승 창 및 UAC 보안 데스크톱 조작)
- **대상 진척 id**: `3f-win-cases` (`RB-13` 마감 → `done`), `2.6` (`S13` UAC 부분 기록)

```text
관리자 권한 작업 관리자 위 캡처·사례 수집(RB-13)과 UAC 보안 데스크톱(S13) 실기를 진행한다.
모든 보고와 문서·커밋 메시지는 한국어로 쓴다(코드 식별자·명령·경로만 원문). 사실을 지어내지 말고 확인 못 한 값은 [미확인]으로 적는다.

[저장소 위치]
- C:\dev\screen-ink (다르면 찾아서 이동). 시작 전 깨끗한 상태에서 git fetch origin && git checkout feat/foundation && git pull --rebase origin feat/foundation 으로 최신을 맞춘다.

[먼저 읽을 문서]
- docs/plans/2026-11-28/human-checklist.md (§4-2 3f-win-cases(RB-13), §3-1 4번 UAC 보안 데스크톱)
- bench/recog/README.md (사례 뜨기 및 개인정보 0 규칙)
- bench/recog/RUNBOOK-windows.md (§4 사례 뜨기 17종)
- docs/benchmark/2026-11-27-windows-recog.md (기존 16종·287점 기준선)

[할 일 단계]
1. [에이전트 몫 — 수집 환경 안내 및 개인정보 사전 안내]
   - Snipaste 등 F1 충돌 앱이 있으면 시험 사본 단축키를 안내하고, RB-13 사례를 수집할 때는 아래 환경 변수로 실행하도록 준비한다:
     $env:SCREEN_INK_CASE_DIR = "$PWD\bench\recog\cases"
     npm run app:dev (또는 포터블 사본 실행)
   - 주의: 작업 관리자에서는 개인 파일·계정명·민감한 프로세스 목록이 노출되지 않도록 **`성능` 탭(CPU 그래프 등)**만 띄우고, 바깥 사용자 창은 가리거나 최소화한다.
2. [사용자 몫 — 관리자 권한 작업 관리자 실기 & RB-13 수집]
   - `Ctrl + Shift + Esc`로 **작업 관리자**를 연다(표준 사용자면 관리자 승인으로 상승).
   - 일반 권한 슉쇽으로 작업 관리자 창 위에서 **`F1`**을 눌러 V 영상 근거로 정지 캡처·요소 강조·드래그 범위 복사가 되는지 확인한다(`S11`).
   - **`Alt + 1`** 판서 진입 및 **`Alt + Shift + D`**(창 고정)를 눌러 `"관리자 권한 창이라 고정할 수 없어요"` 제한 안내가 뜨는지 확인한다.
   - `RB-13` 사례 1장(note에 `RB-13` 포함)을 수집하고, 에이전트가 개인정보 0을 검수할 수 있게 알린다.
3. [사용자 몫 — UAC 보안 데스크톱(S13)]
   - 시작 메뉴에서 `regedit` 또는 `작업 관리자(관리자 권한으로 실행)`를 띄워 어두운 UAC 확인 창(보안 데스크톱)이 뜬 동안 `F1`·`Alt+1`을 눌러 본다.
   - UAC 창에서 `[아니요]`를 눌러 나온 뒤 슉쇽이 충돌·오류·화면 멈춤 없이 조용히 무시했는지 확인한다.
4. [에이전트 몫 — 개인정보 0 검수 · 인식 회귀 실행]
   - 수집된 RB-13 PNG/JSON에 개인정보·계정명·창 제목이 0건인지 눈과 픽셀로 반드시 확인한다(조금이라도 담겼으면 즉시 삭제하고 재수집).
   - 재생 시험과 기준선 점검:
     cargo run -p ink-platform-fake --bin recog-replay -- --no-csv
     cargo test -p ink-platform-fake --test replay
   - 기존 16종(287점, Top-1 94.8%)에 회귀가 없는지 확인하고, `bench/recog/cases/baseline.json` 반영이 필요하면 기존 사례 점수 하락 없이 갱신한다.

[기대값]
- 관리자 권한 작업 관리자 위에서 `F1` 정지 캡처·드래그 복사 정상(`S11` 통과).
- `Alt + Shift + D` 시도 시 `"관리자 권한 창이라 고정할 수 없어요"` 안내 표시.
- UAC 보안 데스크톱에서 충돌·오류 없이 조용히 무시(`S13` 통과).
- `RB-13` 사례 추가 후에도 `recog-replay` 및 `replay` 테스트 회귀 0.

[결과를 적을 문서와 진척 id]
- `docs/benchmark/2026-11-27-windows-recog.md` (또는 새 날짜 보고서)에 `RB-13` 결과 추가.
- `docs/progress/progress.json` (`3f-win-cases` → `done`, UAC 결과는 `2.6` note에 추가 — 단 `2.6`은 `07-lock-sleep-monitor.md` 완료 시 `done`) 갱신 후 `npm run progress` 및 `npm run progress -- --check`.

[되돌리기]
- 작업 관리자 닫기, 환경 변수 삭제:
  Remove-Item Env:SCREEN_INK_CASE_DIR -ErrorAction SilentlyContinue
- 개인정보가 포함된 임시 PNG/사례 파일이 있으면 즉시 삭제한다.

[커밋·푸시 규칙]
- 한국어 커밋 메시지, 내가 수정한 파일(개인정보 0 검수 끝난 RB-13 사례·문서·진척)만 `git add <파일>`(`-A` 금지).
- `--force`·`--no-verify` 금지, `CARGO_TARGET_DIR` 변경 금지. 푸시 권한 유무에 따라 푸시 또는 커밋만 하고 보고.

[끝 보고 형식]
- 작업 관리자 `F1`/`Alt+1`/`Alt+Shift+D`, UAC `S13`, `RB-13` 사례 개인정보 0 검수 결과
- `recog-replay` 및 `cargo test -p ink-platform-fake --test replay` 결과
- 갱신한 문서·진척 id(`3f-win-cases`, `2.6` note)
- 되돌리기 확인, 커밋·푸시 해시
```
