# 09. 학교 PC 벤치 M1~M10 · 학교망 · 판서 펜 지연 G5 (`7.1` → `4.2`)

- **언제 쓰나**: 학교 PC(표준 사용자 계정 · 전자칠판/교실 PC)에 포터블 ZIP을 가져가 실측 벤치(`7.1`)와 `Alt+1` 펜 지연 240 fps 측정(`4.2`)을 순서대로 진행할 때
- **누가**: 사용자(학교 PC 현장 실행 · 표준 사용자 계정 · 240 fps 스마트폰 촬영 · 결과 파일 회수) + Windows 에이전트(사전 스크립트/USB 묶음 준비 · 사후 CSV/로그/프레임 차 집계 · 보고서/진척 갱신)
- **사전 조건**: 순서 엄수 **`7.1` → `4.2`**. `Shookshok_0.4.0_x64-portable.zip`, `bench/` 스크립트(`m1-overlay.ps1`, `sample-process.ps1`, `m6-zoom.ps1`, `uia-probe.ps1`), 시험 HTML(`bench/recog/pages/`), 240 fps 슬로우 모션 촬영 스마트폰. **개인정보가 담긴 학생·교직원·업무 화면 절대 금지.**
- **사용자 승인 필요 여부**: **예** (학교 PC 현장 실행 · 교내 네트워크 접속 · 스마트폰 촬영)
- **대상 진척 id**: `7.1`, `4.2`

```text
학교 PC 현장 벤치(7.1)와 전자칠판/펜 지연(4.2 G5) 측정을 준비·집계한다.
모든 보고와 문서·커밋 메시지는 한국어로 쓴다(코드 식별자·명령·경로만 원문). 사실을 지어내지 말고 확인 못 한 값은 [미확인]으로 적는다.

[저장소 위치]
- C:\dev\screen-ink (다르면 찾아서 이동). 시작 전 깨끗한 상태에서 git fetch origin && git checkout feat/foundation && git pull --rebase origin feat/foundation 으로 최신을 맞춘다.

[먼저 읽을 문서]
- docs/plans/2026-11-28/human-checklist.md (§5-1 7.1, §5-2 4.2)
- docs/plans/2026-11-28/PRD-3차-마무리.md (§2 목표치)
- docs/benchmark/2026-11-29-windows-pen-latency.md (작업 PC 대리 측정 결과: 4K p95 8.3 ms · FHD 8.2 ms)
- bench/m1-overlay.ps1 · bench/sample-process.ps1 · bench/m6-zoom.ps1 · bench/uia-probe.ps1

[중요 — 포터블 벤치 스크립트 주의사항]
- 현재 저장소의 `bench/m1-overlay.ps1`과 `bench/m6-zoom.ps1`은 코드 안에서 `Get-Process screen-ink`를 검사하고 기본 `-Log` 경로가 `$env:LOCALAPPDATA\kr.screenink.desktop\logs\screen-ink.log`로 되어 있다.
- 따라서 포터블 `Shookshok.exe`로 학교 PC에서 실행할 때는:
  1) 반드시 `-Log "<실행폴더>\data\logs\Shookshok.log"` 인자를 함께 넘긴다.
  2) 방문 전 준비 단계에서 두 스크립트의 `Get-Process` 검사가 `Shookshok` 프로세스 이름 때문에 막히는지 확인하고, 필요하면 사용자에게 알려 두 스크립트(`Shookshok` 또는 `screen-ink` 모두 허용)를 보완하거나 포터블 테스트 폴더의 실행 파일 사본 이름을 안내한다(임의로 학교 PC에서 우회하지 말고 사전 준비에서 결정).

[할 일 단계 — 순서 엄수: 7.1 → 4.2]
1. [에이전트 몫 — 학교 PC 반출 묶음 준비 (방문 전)]
   - 학교 PC에 가져갈 `Shookshok_0.4.0_x64-portable.zip`, `bench/*.ps1`, `bench/recog/pages/`, 그리고 복사해 붙여 넣기만 하면 되는 PowerShell 실행 명령 메모를 정리한다.
   - 학교 PC에 Rust/Node 개발 환경이 없을 수 있으므로 순수 PowerShell + 포터블 ZIP만으로 끝나게 준비한다.

2. [사용자 몫 — 1단계 `7.1` 학교 PC 벤치 (표준 사용자 계정 · 약 35분)]
   - 개인정보 없는 빈 시험 HTML/빈 메모장만 띄운다.
   - **S15 (표준 사용자 실행)**: 쓰기 가능 폴더(예: `D:\shookshok-test\` 또는 바탕화면 테스트 폴더)에 포터블 ZIP을 풀고 실행 → UAC 관리자 승격 창 없이 트레이에 뜨며 같은 폴더 `data\settings.json`이 생기는지 확인.
   - **M2 (시작 시간)**: `<실행폴더>\data\logs\Shookshok.log`에서 `launch time N ms`를 3~5회 확인.
   - **M1 · M7 (캡처 진입 & 혼합 배율)**: 기본 `F1` 상태에서 100회 실행(가능 시 100%+150% 혼합 배율에서 `F1` 드래그 복사 크기 오차 0 px 확인):
     powershell -ExecutionPolicy Bypass -File bench\m1-overlay.ps1 -Count 100 -Log "<실행폴더>\data\logs\Shookshok.log"
   - **M3 (대기 자원 10분)**: 아무 입력 없이 10분간 측정:
     powershell -ExecutionPolicy Bypass -File bench\sample-process.ps1 -Name Shookshok -Seconds 600 -IntervalMs 2000 -OutCsv bench\results\school-idle.csv
   - **M4 · M6 · M9 (판서 진입 · 실시간 확대 · 200회 반복)**:
     powershell -ExecutionPolicy Bypass -File bench\m6-zoom.ps1 -Entry -Count 20 -Log "<실행폴더>\data\logs\Shookshok.log"
     powershell -ExecutionPolicy Bypass -File bench\m6-zoom.ps1 -Seconds 60 -AutoZoom -Label school-1080p -Log "<실행폴더>\data\logs\Shookshok.log"
     (1080p 영상 전체 화면 재생 중 실행; `m1-overlay.ps1 -Count 200` 전후 `sample-process.ps1`로 메모리/핸들 변화 기록.)
   - **M8 (선택, 빈 시험 창만)**: `powershell -ExecutionPolicy Bypass -File bench\uia-probe.ps1`
   - **S14 (학교망 SSL 검사 · 오프라인)**: 학교 Wi-Fi/유선망에서 `F1`·`Alt+1`·`Alt+2`·`F3`·단축키 PDF 저장 시 네트워크 오류 팝업/지연 0건 확인(업데이트 자동 확인을 켠 상태에서도 앱 멈춤 0).

3. [사용자 몫 — 2단계 `4.2` 학교 PC/전자칠판 `Alt+1` 펜 지연 G5 (약 15분)]
   - `Alt + 1` 판서 모드 진입 → 전자펜(또는 마우스)으로 빠르고 긴 S자/대각선 획을 10회 이상 그으면서 스마트폰 **240 fps 슬로우 모션**(1프레임 ≈ 4.17 ms)으로 화면과 펜 끝을 함께 촬영한다.
   - 떨림 보정 약/강을 켠 상태에서도 동일하게 확인한다.
   - `Esc`로 판서를 끝내면 `Shookshok.log`에 남는 `pen latency` 요약 줄도 함께 챙긴다.

4. [에이전트 몫 — 방문 후 수치 집계 및 보고서 작성]
   - 사용자가 가져온 로그, `school-idle.csv`, `uia-probe` 결과, 240 fps 영상 프레임 차(펜 끝 이동 프레임 ↔ 화면 획 표시 프레임 × 4.17 ms)를 집계해 표로 정리한다.
   - **개인정보가 포함된 파일이나 스크린숏이 섞였으면 절대 커밋하지 않고 즉시 삭제**한다.

[기대값]
- M1: p50 ≤ 80 ms · p95 ≤ 150 ms
- M2: 중앙값 ≤ 1,500 ms
- M3: 합산 작업 집합 중앙값 ≤ 550 MiB(본체 ≤ 150 MB), CPU ≈ 0%
- M4: ≤ 150 ms
- M6: 1080p ≥ 30 fps
- M7: 혼합 배율 좌표 오차 0 px
- M9: 20 → 200회 메모리 증가 +5% 미만, 핸들 증가 0
- S14·S15: 표준 사용자·학교망 오류 0건
- M5(G5): 펜 지연 `p95 ≤ 50 ms`

[결과를 적을 문서와 진척 id]
- 새 측정 보고서 `docs/benchmark/<날짜>-school-pc.md` 및 `bench/results/school-idle.csv` 등(개인정보 0 확인 후).
- `docs/progress/progress.json` (`7.1`, `4.2`) 갱신 후 `npm run progress` 및 `npm run progress -- --check` 실행.

[되돌리기]
- 학교 PC의 포터블 테스트 폴더(`D:\shookshok-test\` 등)를 통째로 삭제한다(레지스트리·`%APPDATA%`에 남는 파일 없음; 자동 실행을 켰다면 종료 전 설정 › 일반에서 끈다).
- 스마트폰 슬로우 모션 영상에 개인정보가 없는지 확인하고 정리한다.

[커밋·푸시 규칙]
- 한국어 커밋 메시지, 내가 수정한 파일만 `git add <파일>`(`-A` 금지). 영상 파일·개인정보 포함 로그 커밋 절대 금지.
- `--force`·`--no-verify` 금지, `CARGO_TARGET_DIR` 변경 금지. 푸시 권한 유무에 따라 푸시 또는 커밋만 하고 보고.

[끝 보고 형식]
- 학교 PC 사양·환경(OS·CPU·배율·전자칠판/펜 종류) 및 M1~M10 · S14 · S15 · G5 펜 지연 표
- 목표 대비 통과/미달 판정
- 갱신한 문서·진척 id(`7.1`, `4.2`), 실행한 검사 / 미실행 검사
- 학교 PC 정리 확인, 커밋·푸시 해시
```
