# Windows 이어받기·남은 작업 프롬프트 묶음 (`docs/handoff/prompts/`)

이 폴더는 `v0.4.0`(2026-11-30, 태그 `18db228`, 기준 커밋 `e2fe026`) 이후 **Windows PC(`C:\dev\screen-ink`)** 및 **맥 전용 작업**에서 에이전트(Claude Code · Codex · Antigravity)에게 **그대로 복사·붙여 넣어 실행**하는 작업 프롬프트 모음입니다.

- 전체 인수인계 본문(있는 경우): [../2026-11-30-windows-handoff.md](../2026-11-30-windows-handoff.md)
- 사람 몫 절차 원문(23개 남은 경계): [../../plans/2026-11-28/human-checklist.md](../../plans/2026-11-28/human-checklist.md)
- 진척 원본 및 계산: [../../progress/progress.json](../../progress/progress.json) (`npm run progress`)

---

## 프롬프트 목록

| 파일 | 용도 | 누가 | 승인 필요 | 진척 id |
|---|---|---|---|---|
| [00-start-windows-session.md](00-start-windows-session.md) | Windows에서 새 세션 시작 · 저장소/진척 파악 · 다음 일 3개 추천 | 사용자 → Windows 에이전트 | 아니오 | 없음 |
| [01-signpath-submit.md](01-signpath-submit.md) | SignPath Foundation 오픈소스 코드 서명 신청 · GitHub 2FA · Secrets/Variables 연동 | 사용자 + Windows 에이전트 | **예** (외부 신청·Secret 등록·수동 승인) | `D11` |
| [02-store-submit.md](02-store-submit.md) | Microsoft Partner Center 계정 인증 → WACK/스토어 제출 → `winget`·학교 PC 설치 (`D1`→`D5`→`D6`) | 사용자 + Windows 에이전트 | **예** (신분증·셀카·외부 제출·앱 설치) | `D1`·`D5`·`D6` |
| [03-signed-msix-tests.md](03-signed-msix-tests.md) | SignPath 서명 MSIX 다른 PC 설치 · `StartupTask` · `.appinstaller` 업그레이드 · 자동 재시작 (`D8`→`D3`→`D9`→`D10`) | 사용자 + Windows 에이전트 | **예** (MSIX 설치·`gh-pages` 발행·업데이트) | `D8`·`D3`·`D9`·`D10` |
| [04-dpi-125-150.md](04-dpi-125-150.md) | Windows 디스플레이 배율 `125%`·`150%` 전환 후 `F1`·`dpi_live` 실측 및 원복 | 사용자 + Windows 에이전트 | **예** (OS 디스플레이 배율 변경) | `3b-dpi` |
| [05-admin-uac.md](05-admin-uac.md) | 관리자 권한 작업 관리자 위 캡처·고정 제한(`RB-13`, `S11`) + UAC 보안 데스크톱(`S13`) | 사용자 + Windows 에이전트 | **예** (관리자 상승·UAC 보안 데스크톱) | `3f-win-cases`·`2.6` |
| [06-powertoys-pin.md](06-powertoys-pin.md) | PowerToys 항상 위 충돌/미해제 + 주요 앱 5종 고정/풀기 + 관리자 창 UIPI 안내 | 사용자 + Windows 에이전트 | **예** (PowerToys 설치/설정·관리자 창) | `6.5.1` |
| [07-lock-sleep-monitor.md](07-lock-sleep-monitor.md) | 실제 `Win+L` 잠금 · 절전 · 외부 모니터 분리/재연결 · 강제 종료 후 미완성 녹화 복구 | 사용자 + Windows 에이전트 | **예** (물리 잠금·절전·케이블 분리·강제 종료) | `2.6`·`6.3`·`6.5` |
| [08-accessibility-s13.md](08-accessibility-s13.md) | Windows 접근성 투명/애니메이션 효과 끔 · 대비 테마(`forced-colors`) 확인 및 원복 | 사용자 + Windows 에이전트 | **예** (OS 접근성 시각 설정 변경) | `7.7` |
| [09-school-pc-bench.md](09-school-pc-bench.md) | 학교 PC 표준 사용자 벤치 `M1~M10`·학교망(`S14`) + 전자칠판 `Alt+1` 펜 지연 `240 fps` (`7.1`→`4.2`) | 사용자(현장) + Windows 에이전트 | **예** (학교 PC 현장 실행·스마트폰 촬영) | `7.1`·`4.2` |
| [10-mic-sync.md](10-mic-sync.md) | Windows 실제 마이크 연결 `F3` 녹화 · 음성 또렷함 · 싱크 확인 | 사용자 + Windows 에이전트 | **예** (실제 음성/주변 소리 녹음) | `6.5` (마이크) |
| [11-icon-eye-check.md](11-icon-eye-check.md) | 16 px 트레이 4상태 · 앱 아이콘 동료/교사 3명 눈 검사 및 어두운 작업 표시줄 확인 | 사용자 + Windows 에이전트 | **예** (동료 3명 검사·테마 변경 시) | `0.4c` |
| [12-mac-only.md](12-mac-only.md) | 맥에서만: `0.3.2→0.4.0` 자동 업데이트 · `9683203` 트레이 · `M5`·`M11`·`M15`·`7.7(맥)`·`M-sign`·맥 빌드 | 사용자 + 맥 에이전트 | **예** (맥 잠금 해제·설정·마이크·키체인) | `7.5`·`M5`·`M11`·`M15`·`7.7` |
| [13-next-release.md](13-next-release.md) | 다음 판(`0.4.1` 등) 릴리스: Windows 판 올리기·빌드 → 맥 고정 서명·초안·게시 구분 | Windows/맥 에이전트 + 사용자 | **예** (태그 푸시·`[Publish release]`·`gh-pages`) | 없음 |
| [14-followups.md](14-followups.md) | 알려진 한계(`R2-CAP` 가린 둥근 그림) 및 W47·W45·벤치 스크립트·맥 관찰 후속 개발 | Windows/맥 에이전트 + 사용자 | 경우에 따라 **예** (제품 계약 변경 시) | `R2-CAP` 등 |

---

## 쓰는 법과 추천 순서

### 1. 쓰는 법
1. 원하는 파일의 맨 위 메타데이터(**언제 쓰나 · 사전 조건 · 승인 필요 여부**)를 먼저 확인합니다.
2. 그 아래 **` ```text ` 코드 블록 안의 내용 전체**를 복사해 Windows PC(`C:\dev\screen-ink`)에서 연 Claude Code · Codex · Antigravity 대화창에 붙여 넣습니다(`12-mac-only.md`만 맥 `~/Desktop/Architecture/screen-ink`에서 실행).
3. 프롬프트 본문은 **에이전트가 할 몫**과 **사용자가 할 몫**(UAC, 비밀번호, 신분증/셀카, 외부 제출, OS 설정 변경, 물리 조작, 눈/귀 판정)으로 나뉘어 있으므로, 에이전트가 준비를 마치면 사용자가 해당 조작만 수행해 결과를 알려 줍니다.
4. 모든 화면 확인·캡처·녹화는 **개인정보 0 원칙**(저장소 `bench/recog/pages/` 시험 HTML과 빈 메모장만 사용, 학생·교직원·메신저·실제 업무 화면 금지)을 지킵니다.
5. OS 설정(배율, 접근성, PowerToys, 마이크 켬, 외부 모니터 분리)을 바꾼 작업은 끝나면 반드시 **되돌리기** 단계까지 확인합니다.

### 2. 추천 진행 순서 (대기 시간 최소화)
1. **세션 열기**: `00-start-windows-session.md`로 저장소 최신화와 상태 파악
2. **외부 심사 대기부터 먼저 걸기**: `01-signpath-submit.md`(`D11`) · `02-store-submit.md` 중 `D1`(신분증 인증·이름 예약) — 심사에 수일이 걸리므로 가장 먼저 제출
3. **Windows 작업 PC에서 한 번에 묶어 끝내기**: `04-dpi-125-150.md` → `05-admin-uac.md` → `06-powertoys-pin.md` → `08-accessibility-s13.md` → `07-lock-sleep-monitor.md` → `10-mic-sync.md` → `11-icon-eye-check.md`
4. **학교 PC 방문 시**: `09-school-pc-bench.md`(`7.1` → `4.2`)
5. **외부 심사 승인 뒤 순서대로 마감**:
   - SignPath 승인 뒤: `03-signed-msix-tests.md`(`D8` → `D3` → `D9` → `D10`)
   - Store 계정 승인 뒤: `02-store-submit.md` 나머지(`D5` → `D6`)
6. **맥 앞에서 한 번에**: `12-mac-only.md`
7. **그 뒤 개발·배포**: 필요에 따라 `14-followups.md`(개선) 및 `13-next-release.md`(다음 판 릴리스)
