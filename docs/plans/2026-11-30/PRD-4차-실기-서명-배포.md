# 슉쇽 4차 실기·서명·배포 계획 (PRD v4.0) — 2026-11-30

> 한 줄 목표: **Microsoft Store 신분증 대기(약 3주)를 우회해 SignPath Foundation 무료 코드 서명 + `.appinstaller`로 Windows 정식 배포를 먼저 열고, 남은 21개 항목(+ `D11` 제출)을 "SignPath 신청 → 학교 PC → 집 Windows → 맥 → 서명 배포(`v0.4.1`) → 3주 뒤 Store" 순서로 마감한다.**

- **기준 상태**: 브랜치 `feat/foundation` 커밋 `05ac353` (`v0.4.0` 태그 `18db228` 게시 완료 + Codex X13 `e2956c7` 병합 + `7.5`·`9683203` 맥 실기 완료).
- **원본 계획·규칙**: 1차 [PRD.md](../../PRD.md)·[11-distribution.md](../../prd/11-distribution.md), 3차 [PRD-3차-마무리.md](../2026-11-28/PRD-3차-마무리.md), **캡처 실시간 동기화·무잔상 마스터 플랜 [PRD-캡처-실시간-동기화-마스터플랜.md](PRD-캡처-실시간-동기화-마스터플랜.md)**, 사람 몫 절차 [human-checklist.md](../2026-11-28/human-checklist.md), 진척 원본 [progress.json](../../progress/progress.json)([progress/README.md](../../progress/README.md))의 계약과 원칙을 그대로 잇는다.
- **3기기 분업 환경**:
  - **학교 PC (현재 PC)**: `c:\Users\User\Desktop\vibecoding\screen-ink`, 듀얼 FHD(`1920×1080` × 2, 배율 100% / 96 DPI), 비관리자 토큰(`IsAdminProcess=False`), `winget` 설치됨, 현재 `Snipaste`(PID `23124`) 실행 중.
  - **집 Windows 데스크톱**: `C:\dev\screen-ink` (기존 맥 미니 SSH 원격 작업 노드), 4K(200%) + FHD(100%), 관리자 승격 가능, 기존 W20~W47 측정 기준 PC([2026-11-30-windows-handoff.md](../../handoff/2026-11-30-windows-handoff.md)).
  - **맥 미니**: `~/Desktop/Architecture/screen-ink`, 키체인 자체 서명 인증서 `"Shookshok Self Sign"`(DR 고정) 보유, 맥 전용 빌드·실기·릴리스 담당.

---

## 1. 현재 진척도 한눈에 (`%` 기준)

원본 [progress.json](../../progress/progress.json)(전체 143개 항목, 총 75.90일) 기준 계산(`완료 100%` · `확인 남음 80%` · `진행 중 50%` · `안 함 0%`)이다.

| 구분 | 항목 수 | 총 작업일 | 현재 진척도 | 남은 환산일 | 비고 |
|---|---:|---:|---:|---:|---|
| **전체** | 143 | 75.90일 | **90.1%** | 7.49일 | 완료 116 · 확인 남음 16 · 진행 중 4 · 안 함 7 |
| **공통** | — | 42.82일 | **90.4%** | 4.12일 | 남은 항목: `0.4c`, `4.2`, `7.7`, `R2-CAP`, `D1`, `CAP-SYNC-1~4` |
| **Windows** | — | 17.48일 | **86.1%** | 2.42일 | 남은 항목: 14개(`CAP-SYNC-5` 포함) |
| **맥** | — | 15.60일 | **93.9%** | 0.95일 | 남은 항목: `M5`, `M11`, `M15`, `CAP-SYNC-6` |
| **남은 27개 자체 진척** | 27 | 15.59일 | **51.9%** | 7.49일 | 기존 확인 남음 16 + 진행 중 4 + 안 함 1 + `CAP-SYNC` 6(`todo`) |

### 4차 단계별(W1~W7 · `CAP-SYNC`) 진척도 및 누적 달성률

| 단계 | 포함 진척 id | 항목 수 | 단계 현재 진척 | 남은 환산일 | 완료 시 전체 진척 | 주 실행 기기 |
|---|---|---:|---:|---:|---:|---|
| **W1** SignPath 서명 신청·연결 | `D11` *(제출·승인)* | 1 *(CI 완료)* | **100.0%** *(제출 완료·대기)* | 0.00일 | **90.1%** *(병목 해제)* | 웹 (어디서나) |
| **W2** 학교 PC 현장 벤치·펜·눈 검사 | `7.1`, `4.2`, `0.4c` | 3 | **69.0%** | 0.30일 | **90.5%** | **학교 PC (지금)** |
| **W3** Windows 로컬 실기 묶음 | `3b-dpi`, `3f-win-cases`, `6.5.1`, `7.7`, `2.6`, `6.3`, `6.5` | 7 | **75.8%** | 0.69일 | **91.4%** | 집 Windows *(일부 학교 PC 가능)* |
| **W4** 맥 미니 전용 실기 | `M5`, `M11`, `M15` *(+ `7.7` 맥)* | 3 | **80.0%** | 0.45일 | **92.0%** | 맥 미니 |
| **W2.5 / W6b** 캡처 실시간 동기화·무잔상(`R-CAP-30`) | `CAP-SYNC-1`~`CAP-SYNC-6` | 6 | **0.0%** | 4.50일 | **98.0%** | 공통 + 학교/집 Win + 맥 |
| **W5** SignPath 서명 배포 & `v0.4.1` | `D8`, `D3`, `D9`, `D10` *(+ `winget-pkgs`)* | 4 | **80.0%** | 0.50일 | **98.6%** | Windows + 맥(빌드) |
| **W6** 제품 결정·후속 개선 *(선택/병렬)* | `R2-CAP` *(+ 관찰 5건)* | 1 | **80.0%** | 0.30일 | **99.0%** | Windows / 맥 |
| **W7** *(3주 보류)* Microsoft Store 출시 | `D1`, `D5`, `D6` | 3 | **25.0%** | 0.75일 | **100.0%** | 웹 + Windows + 학교 PC |

> **핵심 결론**: Microsoft Store 신분증 발급(3주 보류) 없이도 **W1~W5**(`CAP-SYNC-1~6` 포함)까지 마치면 전체 **98.6%**(W6 포함 **99.0%**)에 도달한다. 특히 **`CAP-SYNC`는 W2~W4 사이 병렬 트랙(`W2.5 / W6b`)으로 진행하되 Stage ② 조기 시제품 관문과 기기 실기(`M1` + `W20` + `M-CAP-SYNC`)를 통과한 뒤 `W5`(`v0.4.1`) 기본 활성화를 결정**한다.

---

## 2. 코드 서명 가능 여부 및 Microsoft Store 3주 보류 대체 전략

### 2.1 지금 당장 코드 서명이 가능한가? → **가능 (`SignPath Foundation` 무료 오픈소스 서명)**

- **개인 신분증 불필요**: 인증서가 개인이나 사업자가 아닌 **`SignPath Foundation`** 명의로 발급되므로, 신분증 제출이나 Microsoft Partner Center 계정이 없어도 즉시 신청할 수 있다. 대신 재단은 **공개 저장소 + GitHub Actions 신뢰 빌드 + 사람 수동 승인**의 무결성을 검증한다.
- **이미 완료된 요건**:
  - 공개 GitHub 저장소 전환 완료 (`D7`) 및 MIT 라이선스 적용([LICENSE](../../../LICENSE)).
  - GitHub Actions 릴리스 빌드 워크플로 통과([release-msix.yml](../../../.github/workflows/release-msix.yml), v0.4.0 실행 `46319604649`).
  - 루트 정책 문구(`## Code Signing Policy`, [README.md](../../../README.md)) 및 신청서·서명 정책 초안 작성([signpath/README.md](../../release/signpath/README.md), [policy.md](../../release/signpath/policy.md)).
- **지원 형식**: `.msix` 패키지뿐 아니라 **NSIS 설치본(`Shookshok_*_x64-setup.exe`)과 포터블 실행 파일(`Shookshok.exe`)의 Authenticode 서명도 지원**한다.
- **신청 전 확인할 점 2가지**:
  1. [policy.md](../../release/signpath/policy.md)에서 미확정인 역할(`작성자`·`검토자`·`릴리스 승인자`)을 저장소 소유자(`djqanrudgns12`) 기준으로 확정하고, GitHub 계정의 2단계 인증(2FA) 활성 여부를 확인한다.
  2. SignPath 재단은 서명 대상 형식의 기존 공개 릴리스와 프로젝트 평판을 확인한다. 현재 GitHub 공개 `v0.4.0` 자산에는 NSIS/포터블만 있고 MSIX는 CI 워크플로 아티팩트(`release-msix` 실행 `46319604649`)에만 있으므로, 신청 시 CI 무서명 MSIX 실행 증거를 함께 제시하거나 NSIS `.exe` 서명까지 함께 신청하는 구성을 검토한다.
- **소요 기간**: 신청서 제출 실작업 **약 20~25분**, 재단 심사 대기 **약 1주**(신분증 3주 대기보다 약 2주 이상 빠름).

| 서명 수단 | 지금(신분증 없이) 가능 여부 | 비용 | 비고 |
|---|---|---|---|
| **SignPath Foundation** | **가능 (채택)** | 무료 | 신분증 불필요, MSIX·EXE 지원, 심사 ~1주, 게시자=`SignPath Foundation` |
| **Microsoft Store 서명** | 불가 (3주 보류) | 무료 | Partner Center 개인 신분증·셀카 필요 → `W7`에서 진행 |
| **Certum 오픈소스** | 불가 (신분증 필요) | €49/년 | 신분증 + 주소 증명 고지서 필요 → 보류/불필요 |
| **Azure Trusted Signing** | 불가 | $9.99/월 | 한국 개인 개발자 미지원 |
| **로컬 자체 서명 테스트 인증서** | 내부 테스트만 가능 | 무료 | SignPath 대기 중 `D3` 패키지 모드 로컬 리허설 전용. **외부 배포 절대 금지** |

### 2.2 Microsoft Store 3주 보류 기간 대체 배포 수단 3단계

1. **1순위 대체 (Store 동등 UX · 무료 · 약 1주 내 개통) — SignPath 서명 MSIX + 고정 주소 `.appinstaller`**
   - 고정 주소 `https://ink.ssamuniverse.com/shookshok.appinstaller`와 GitHub Releases의 서명 `.msix`를 연결해 배포한다([release-win.ps1](../../../scripts/release-win.ps1)).
   - 관리자 권한 없이 더블클릭으로 설치되고, 앱 내 `[지금 업데이트]` 클릭 1회·자동 재시작(`D9`·`D10`)이 그대로 동작한다.
   - **전환 주의**: 3주 뒤 Microsoft Store판은 `Publisher`가 달라 Windows가 별도 앱으로 인식한다. 다운로드 안내 페이지에 "Store판으로 갈아탈 때는 기존 직접 배포판을 먼저 제거" 안내 1줄을 둔다([11-distribution.md](../../prd/11-distribution.md) §6).
2. **2순위 대체 (SignPath 승인 직후 · 무료) — `winget` 커뮤니티 저장소 (`microsoft/winget-pkgs`) PR 등록**
   - Store(`--source msstore`) 없이도 `winget install` 명령으로 일반 PC·학교 PC에 설치할 수 있다.
   - SignPath로 서명한 NSIS `.exe` 또는 서명 `.msix`를 GitHub Releases에 게시한 뒤 매니페스트 PR을 제출한다(서명본이므로 SmartScreen 및 기업/기관 정책 통과에 유리).
3. **3순위 대체 (오늘 즉시 · 대기 0일) — GitHub Releases `v0.4.0` 포터블 ZIP + 안내 페이지**
   - 교실 PC나 동료 교사 시범 배포는 [notes-0.4.0.md](../../release/notes-0.4.0.md)와 함께 공개된 포터블 ZIP으로 UAC 없이 즉시 시작한다(초기 SmartScreen 경고 안내 병기).
   - 만약 3주 안에 학교 전산망 전체 일괄 배포가 필요하면 학교 정보 담당자 협조로 자체 서명 인증서를 정책 배포하는 방법만 예외 옵션으로 남긴다([11-distribution.md](../../prd/11-distribution.md) §1.1).

---

## 3. 남은 작업 전체 정렬 표 (진척 `%` · 기기 · 예상 소요시간)

| 단계 | 진척 id | 작업 내용 | 현재 진척 | 실행 기기 | 주체 | 실작업 예상 | 외부 대기 | 참고 프롬프트/문서 |
|---|---|---|---:|---|---|---:|---|---|
| **W1** | `D11` | SignPath 신청 제출 · GitHub 2FA · Secrets/Variables 연동 | 100% *(제출 0%)* | 웹 (어디서나) | 사용자 + 에이전트 | 25분 | ~1주 | [01-signpath-submit.md](../../handoff/prompts/01-signpath-submit.md) |
| **W2** | `7.1` | 학교 PC 벤치 `M1~M10` · 혼합 배율 · 학교망(`S14`) · 표준 사용자(`S15`) | **0%** *(안 함)* | **학교 PC** | 사용자 + 에이전트 | 35분 *(점검 +10분)* | — | [09-school-pc-bench.md](../../handoff/prompts/09-school-pc-bench.md) |
| **W2** | `4.2` | 학교 PC(전자칠판) `Alt+1` 판서 `M5` 펜 지연 `240 fps` (`G5`) | **80%** *(확인 남음)* | **학교 PC** | 사용자 + 에이전트 | 15분 | — | [09-school-pc-bench.md](../../handoff/prompts/09-school-pc-bench.md) |
| **W2** | `0.4c` | 16 px 트레이 4상태 · 앱 아이콘 동료/교사 3명 눈 검사 | **80%** *(확인 남음)* | **학교 PC**(100% 배율) | 사용자(3명) | 10분 | — | [11-icon-eye-check.md](../../handoff/prompts/11-icon-eye-check.md) |
| **W3** | `3b-dpi` | Windows 배율 `125%`·`150%` 전환 `F1` 오차 확인 → 원복 | **80%** *(확인 남음)* | 집 Windows *(학교 가능)* | 사용자 + 에이전트 | 10분 | — | [04-dpi-125-150.md](../../handoff/prompts/04-dpi-125-150.md) |
| **W3** | `3f-win-cases` | 관리자 권한 작업 관리자 위 캡처 · `RB-13` 사례 확인 | **50%** *(진행 중)* | 집 Windows(관리자) | 사용자 + 에이전트 | 10분 | — | [05-admin-uac.md](../../handoff/prompts/05-admin-uac.md) |
| **W3** | `6.5.1` | PowerToys 항상 위 충돌 · 주요 앱 5종 고정/풀기 · 관리자 창 안내 | **80%** *(확인 남음)* | 집 Windows | 사용자 + 에이전트 | 15분 | — | [06-powertoys-pin.md](../../handoff/prompts/06-powertoys-pin.md) |
| **W3** | `7.7` | 디자인 관문 `S13` 동작/투명도 줄이기 · 고대비(`forced-colors`) 확인 → 원복 | **80%** *(확인 남음)* | 집 Windows + 맥 | 사용자 | 12분 *(Win 8+맥 4)* | — | [08-accessibility-s13.md](../../handoff/prompts/08-accessibility-s13.md) |
| **W3** | `2.6` | 실제 `Win+L` 잠금 · 절전 · 모니터 분리 + UAC 보안 데스크톱 | **80%** *(확인 남음)* | 집 Windows | 사용자 | 10분 | — | [07-lock-sleep-monitor.md](../../handoff/prompts/07-lock-sleep-monitor.md) |
| **W3** | `6.3` | `F3` 녹화 중 실제 잠금 · 절전 · 모니터 분리 자동 중지 및 MP4 재생 | **80%** *(확인 남음)* | 집 Windows | 사용자 | 10분 | — | [07-lock-sleep-monitor.md](../../handoff/prompts/07-lock-sleep-monitor.md) |
| **W3** | `6.5` | 강제 종료 후 미완성 녹화 복구 + Windows WASAPI 실제 마이크 녹음 | **80%** *(확인 남음)* | 집 Windows | 사용자 | 12분 *(복구 8+마이크 4)* | — | [07-lock-sleep-monitor.md](../../handoff/prompts/07-lock-sleep-monitor.md) · [10-mic-sync.md](../../handoff/prompts/10-mic-sync.md) |
| **W4** | `M5` | 맥 알림 배너가 떠 있을 때 `F2` 창 강조 거르기 | **80%** *(확인 남음)* | 맥 미니 | 사용자 | 4분 | — | [12-mac-only.md](../../handoff/prompts/12-mac-only.md) |
| **W4** | `M11` | 맥 잠금(`⌃⌘Q`) · 잠자기 · 외장 모니터 분리 · PDF 지역 시각(KST) | **80%** *(확인 남음)* | 맥 미니 | 사용자 | 8분 | — | [12-mac-only.md](../../handoff/prompts/12-mac-only.md) |
| **W4** | `M15` | 맥 `F3` 녹화 잠금·잠자기 자동 중지 및 마이크 입 모양 싱크 | **80%** *(확인 남음)* | 맥 미니 | 사용자 | 9분 | — | [12-mac-only.md](../../handoff/prompts/12-mac-only.md) |
| **W2.5/W6b** | `CAP-SYNC-1` | F1 동기화 기준선 계측·합성 픽셀 fixture·JS↔Rust 자석/경계 동등성(`Drag::Up`·클램프·가드) | **0%** *(안 함)* | 공통 | 에이전트 | 0.5일 | — | [마스터 플랜](PRD-캡처-실시간-동기화-마스터플랜.md) |
| **W2.5/W6b** | `CAP-SYNC-2` | `A-1` 단일 표면 시제품(4-quad 스크림·0ms·순수 원본 `freeze`·모니터별 준비 신호) 및 `M1`/`W20`/분수 DPI 관문 | **0%** *(안 함)* | 공통 + Win | 에이전트 | 1.0일 | — | [마스터 플랜](PRD-캡처-실시간-동기화-마스터플랜.md) |
| **W2.5/W6b** | `CAP-SYNC-3` | 입력·낙관적 로컬 드래그(제스처 문맥·`getCoalescedEvents`·순서 보존 배치·조정·핫패스) | **0%** *(안 함)* | 공통 + Win | 에이전트 | 1.0일 | — | [마스터 플랜](PRD-캡처-실시간-동기화-마스터플랜.md) |
| **W2.5/W6b** | `CAP-SYNC-4` | 멀티 모니터 `Channel` 동기화·양 OS 창 밖 전역 좌표 보정·`AnnotateLayer` 클립·F2/F3/섬 델타·`M-CAP-SYNC` | **0%** *(안 함)* | 공통 | 에이전트 | 1.0일 | — | [마스터 플랜](PRD-캡처-실시간-동기화-마스터플랜.md) |
| **W2.5/W6b** | `CAP-SYNC-5` | Windows `M-CAP-SYNC` 실기(학교 PC 듀얼 FHD · 집 4K+125/150% · PresentMon/ETW · `M1`/`W20`/`M3`/`RB-20` 무회귀) | **0%** *(안 함)* | 학교 PC + 집 Win | 사용자 + 에이전트 | 0.5일 | — | [마스터 플랜](PRD-캡처-실시간-동기화-마스터플랜.md) |
| **W2.5/W6b** | `CAP-SYNC-6` | macOS `M-CAP-SYNC` 실기(Retina+외장 횡단 · `NSPanel` 순수 원본 핸드오프 · `M1`/`F2`/`F3` 무회귀) | **0%** *(안 함)* | 맥 미니 | 사용자 + 에이전트 | 0.5일 | — | [마스터 플랜](PRD-캡처-실시간-동기화-마스터플랜.md) |
| **W5** | `D8` | *(SignPath 승인 뒤)* 서명 MSIX 다른 PC 설치 · SmartScreen 기록 | **80%** *(확인 남음)* | 다른 Windows PC | 사용자 + 에이전트 | 10분 | *(W1 후)* | [03-signed-msix-tests.md](../../handoff/prompts/03-signed-msix-tests.md) |
| **W5** | `D3` | 서명 MSIX 패키지 모드(`StartupTask` · 포터블 무시 · 저장 위치) 실기 | **80%** *(확인 남음)* | Windows | 사용자 | 10분 | *(D8 뒤)* | [03-signed-msix-tests.md](../../handoff/prompts/03-signed-msix-tests.md) |
| **W5** | `D9` | `.appinstaller` 고정 주소 호스팅(`gh-pages`) · 업그레이드·설정 유지 | **80%** *(확인 남음)* | Windows + `gh-pages` | 사용자 + 에이전트 | 10분 | *(D3 뒤)* | [03-signed-msix-tests.md](../../handoff/prompts/03-signed-msix-tests.md) |
| **W5** | `D10` | 업데이트 알림 섬 클릭 설치 · 자동 재시작 · 모드/전체 화면 중 미룸 | **80%** *(확인 남음)* | Windows | 사용자 | 10분 | *(D9 뒤)* | [03-signed-msix-tests.md](../../handoff/prompts/03-signed-msix-tests.md) |
| **W6** | `R2-CAP` | *(선택)* 가린 둥근 그림 남은 변 어긋남 + 관찰 5건 후속 개선 | **80%** *(확인 남음)* | 공통 (Win / 맥) | 에이전트 + 결정 | 0.5~1일 | — | [14-followups.md](../../handoff/prompts/14-followups.md) |
| **W7** | `D1` | *(3주 보류)* Partner Center 개인 개발자 신분증·셀카 인증 · 이름 예약 | **50%** *(진행 중)* | 웹 | 사용자 | 15분 | **신분증 3주 + 심사 1~3일** | [02-store-submit.md](../../handoff/prompts/02-store-submit.md) |
| **W7** | `D5` | *(D1 승인 뒤)* 스토어용 MSIX · WACK 통과 · Partner Center 인증 제출 | **0%** *(안 함)* | Windows + 웹 | 사용자 + 에이전트 | 30분 | **심사 1~3일** | [02-store-submit.md](../../handoff/prompts/02-store-submit.md) |
| **W7** | `D6` | *(D5 공개 뒤)* `winget --source msstore` 설치 및 학교 PC 최종 확인 | **50%** *(진행 중)* | Windows + 학교 PC | 사용자 | 10분 | *(D5 뒤)* | [02-store-submit.md](../../handoff/prompts/02-store-submit.md) |

---

## 4. 단계별 실행 방법 및 완료 관문

### W1. SignPath Foundation 신청·연동 (`D11` 마무리)
1. **사전 점검(에이전트)**: [policy.md](../../release/signpath/policy.md)의 미확정 역할 채우기 확인, `v0.4.0` 공개 릴리스 자산 및 CI MSIX 실행(`46319604649`) 증빙 정리.
2. **제출(사용자)**: GitHub 계정 2FA 확인 후 [signpath/README.md](../../release/signpath/README.md) 내용을 바탕으로 `https://signpath.org/apply`에 오픈소스 무료 서명 신청 제출(NSIS `.exe` 병행 서명 여부 함께 결정).
3. **완료 관문**: SignPath 신청 접수 완료(약 25분) → 승인 후 `SIGNPATH_API_TOKEN`·`SIGNPATH_ENABLED=true` 등 GitHub Settings 등록 및 [release-msix.yml](../../../.github/workflows/release-msix.yml) 서명 아티팩트 `screen-ink-msix-direct-signed` 생성 확인([01-signpath-submit.md](../../handoff/prompts/01-signpath-submit.md)).

### W2. 학교 PC 현장 벤치 · 전자칠판 · 16 px 눈 검사 (`7.1` → `4.2`, `0.4c`)
1. **사전 준비(에이전트)**:
   - [m1-overlay.ps1](../../../bench/m1-overlay.ps1)·[m6-zoom.ps1](../../../bench/m6-zoom.ps1)이 포터블 `Shookshok.exe` 프로세스명과 `data\logs\Shookshok.log` 경로를 기본으로 허용하도록 점검·보완한다.
   - 현재 빌드된 `target\release\screen-ink.exe`와 [package-portable.ps1](../../../scripts/package-portable.ps1)로 포터블 시험 폴더를 구성한다(또는 `Shookshok.exe` + 0바이트 `Shookshok.portable`).
   - 측정 동안 학교 PC의 `Snipaste`(PID `23124`)는 사용자 승인을 받아 일시 종료하거나 포터블 사본 단축키를 분리한다.
2. **측정·확인(사용자 + 에이전트)**:
   - `7.1`: 표준 사용자 계정 실행(`S15`) → M2 시작 시간 → `m1-overlay.ps1` 100회(`M1`) 및 100%+150% 혼합 배율 복사(`M7`) → [sample-process.ps1](../../../bench/sample-process.ps1) 10분 대기(`M3`) → [m6-zoom.ps1](../../../bench/m6-zoom.ps1) 판서/확대(`M4`·`M6`) 및 200회 반복(`M9`) → [uia-probe.ps1](../../../bench/uia-probe.ps1)(`M8`, 빈 시험 창만) → 학교망 SSL·오프라인(`S14`).
   - `4.2`: 교실 전자칠판/펜으로 `Alt+1` 판서 획을 그리며 스마트폰 240 fps 슬로우 모션 촬영 + 로그 `pen latency` 집계(`p95 ≤ 50 ms`).
   - `0.4c`: 현재 100% 배율(16 px) 작업 표시줄에서 동료 교사 3명에게 대기(라이트/다크)·녹화·꺼짐 4상태 구분 눈 검사.
3. **완료 관문 & 정리**: 목표치(M1 p95 ≤ 150 ms · M2 ≤ 1,500 ms · M3 ≤ 550 MiB · M4 ≤ 150 ms · M6 ≥ 30 fps · M7 0 px · M9 < +5% · G5 p95 ≤ 50 ms) 판정 후 새 보고서 작성, 포터블 시험 폴더·임시 영상 삭제, 보조 모니터 배율 원복.

### W3. Windows 로컬 실기 묶음 (`3b-dpi` · `3f-win-cases` · `6.5.1` · `7.7` · `2.6` · `6.3` · `6.5`)
- **권장 실행**: 집 Windows 데스크톱(`C:\dev\screen-ink`, 4K+FHD, 관리자 승격·PowerToys 가능)에서 한 번에 진행하되, 원하면 `3b-dpi`·`7.7`·`2.6` 일부는 학교 PC에서 먼저 분할 수행할 수 있다.
- **수행 순서**: `3b-dpi`(125%·150% 배율) → `3f-win-cases`(관리자 작업 관리자 RB-13·S11) → `6.5.1`(PowerToys 충돌·주요 앱 5종·관리자 창 UIPI) → `7.7`(접근성 투명/애니메이션 끔·고대비 S13) → `2.6`·`6.3`·`6.5`(실제 `Win+L` 잠금·절전·모니터 분리·강제 종료 복구·WASAPI 실제 마이크 녹음).
- **완료 관문 & 정리**: OS 디스플레이 배율·PowerToys·접근성 설정 반드시 원복, 시험용 MP4·임시 파일 삭제([04](../../handoff/prompts/04-dpi-125-150.md)~[08](../../handoff/prompts/08-accessibility-s13.md), [10](../../handoff/prompts/10-mic-sync.md)).

### W4. 맥 미니 전용 실기 (`M5` · `M11` · `M15` + `7.7` 맥)
- **실행 기기**: 맥 미니(`~/Desktop/Architecture/screen-ink`, `/Applications/Shookshok.app` 0.4.0 서명본 또는 `e2956c7` 포함 0.4.1 후보).
- **수행 순서**: `M5`(알림 배너 뜬 상태에서 F2 거르기) → `7.7`(맥 동작·투명도 줄이기 확인 후 원복) → `M11`(잠금 `⌃⌘Q`·잠자기·외장 모니터 분리·PDF 한국 시각 날짜) → `M15`(마이크 켠 15초 녹화 입 모양·소리 싱크 + 녹화 중 잠금/잠자기 자동 중지).
- **참고 프롬프트**: [12-mac-only.md](../../handoff/prompts/12-mac-only.md).

### W5. SignPath 서명 배포 & `v0.4.1` 릴리스 (`D8` → `D3` → `D9` → `D10` + `winget-pkgs`)
- **순서 엄수**: SignPath 승인 및 첫 서명 MSIX 생성 직후 **`D8`(다른 깨끗한 Windows PC 설치·SmartScreen 기록) → `D3`(패키지 모드 `StartupTask`·포터블 무시·저장 위치) → `D9`(`.appinstaller` `gh-pages` 발행·업그레이드 설정 유지) → `D10`(업데이트 섬 클릭 설치·자동 재시작·모드 중 미룸)** 순으로 검증한다([03-signed-msix-tests.md](../../handoff/prompts/03-signed-msix-tests.md)).
- **`v0.4.1` 병행 릴리스**: 맥 트레이/업데이트 캐시 수정(`e2956c7`) + `W2~W4`에서 발견된 보완 사항 + `CAP-SYNC-1~6`(`M1`·`W20`·`M-CAP-SYNC` 실기 통과 시 기본 활성화) + SignPath 서명 Windows MSIX/`.appinstaller`를 묶어 `v0.4.1`로 배포한다([13-next-release.md](../../handoff/prompts/13-next-release.md)).
- **`winget-pkgs` PR 제출**: Store 3주 공백을 메우기 위해 `v0.4.1` 서명 산출물로 `microsoft/winget-pkgs`에 매니페스트 PR을 올린다.

### W2.5 / W6b. F1 캡처 실시간 동기화·무잔상 고도화 (`CAP-SYNC-1` ~ `CAP-SYNC-6`, `R-CAP-30`)
- **목표 및 원칙**: 이중 OS 창 비동기 시차와 `70 ms` 분리·GDI 대면적 재그리기를 해소하기 위해 **`A-1` 단일 표면(네이티브 순수 원본 `freeze` + WebView 4-quad 스크림·고정 장식·`0 ms` 전환) + Rust 제스처 문맥 낙관적 로컬 드래그 + Tauri `Channel` 횡단 동기화**를 구현한다([마스터 플랜](PRD-캡처-실시간-동기화-마스터플랜.md)).
- **실행 순서(시제품 조기 관문 우선)**:
  1. `CAP-SYNC-1`: 현행 경로 기준선 계측 + 합성 픽셀 fixture + JS↔Rust 자석/경계 동등성 선행 정리(`Drag::Up` `Alt` 통일, `Drag` `virtual_bounds` 클램프, 표시값 가드).
  2. `CAP-SYNC-2`: **`A-1` 첫 화면·스크림 단독 시제품** — `M1`(p50 ≤ 80 / p95 ≤ 150 ms), `W20`(실제 WebView 적용 p95 ≤ 30 ms), 초기 섬광·이중 dim `0회`, 분수 DPI 실금 `0 px`를 먼저 판정한다(미달 시 즉시 **방안 B 네이티브 통합**으로 전환).
  3. `CAP-SYNC-3`: `pointermove` + `getCoalescedEvents()` + rAF 1회 병합 + 순서 보존 배치·장벽(`down`/`Alt`/`up`/키) + `(session, gestureId, seq)` 조정 + 핫패스 경량화.
  4. `CAP-SYNC-4`: 멀티 모니터 Tauri `Channel`(`oldRect ∪ newRect ∪ cursor` 타겟팅) + 양 OS 창 밖 전역 물리 좌표 보정 + `AnnotateLayer` 클립 + F2/F3/섬 델타 통합 + `M-CAP-SYNC` 구간 히스토그램 계측.
  5. `CAP-SYNC-5`·`CAP-SYNC-6`: Windows(학교 PC `W2` · 집 Windows `W3` 4K/분수 DPI · PresentMon/ETW) 및 macOS(`W4` 맥 미니 Retina+외장 화면) 실기 검증.
- **기본 활성화 관문**: 새 경로는 구현 중 기능 플래그 뒤에 유지하며, `CAP-SYNC-5`와 `CAP-SYNC-6`에서 **`M1` · `W20` · `M-CAP-SYNC` · `M3`(≤ 550 MiB) · `RB-20`을 모두 동시 통과한 경우에만 `W5` (`v0.4.1`) 기본값으로 활성화**한다.

### W6. 제품 결정·후속 개선 (`R2-CAP` + 관찰 항목, 선택/병렬)
- `R2-CAP` 가린 둥근 그림 남은 변 어긋남(1차 5/8 · 2차 6/9)은 가림 계약(`R2-CAP-2`) 완화 여부에 대한 **사용자 제품 결정**이 먼저 필요하다.
- W47 관찰(`Alt+Shift+1` 첫 프레임 지연, 녹화 종료 섬 문구), W45 4K 펜 지연 1회 스파이크(209.2 ms) 원인 계측, 맥 관찰 3건(`Option+1` 가로채기 감지, 확대→판서 프레임 재사용, WebKit 대기 RSS 절감)은 [14-followups.md](../../handoff/prompts/14-followups.md) 기준으로 별도 브랜치에서 처리한다.

### W7. Microsoft Store 정식 출시 (`D1` → `D5` → `D6`, 3주 뒤 재개)
- 신분증 수령 즉시 Partner Center 개인 개발자 등록(`찰떡쌤`) 및 앱 이름(`슉쇽` / `ShookShok`) 예약(`D1`) → 발급 `CN=...`으로 [package-msix.ps1](../../../scripts/package-msix.ps1) `-Channel store` 포장·WACK `PASSED` 확인 후 스토어 제출(`D5`, 자료는 [microsoft-store-listing.md](../../store/microsoft-store-listing.md) 완료됨) → 공개 후 일반 PC·학교 PC `winget install <StoreID> --source msstore` 검증(`D6`)([02-store-submit.md](../../handoff/prompts/02-store-submit.md)).

---

## 5. 전체 일정 및 예상 소요시간 로드맵

| 시기 | 실행 단계 | 사람 실작업 시간 | 외부 대기 | 누적 전체 진척 | 핵심 산출물 · 이정표 |
|---|---|---:|---|---|---|
| **0~1일차 (오늘~내일)** | **W1** + **W2** | **약 1시간 25분** *(W1 25분 + W2 60분, 에이전트 10분 별도)* | SignPath 심사 ~1주 시작 | **90.5%** | SignPath 신청 완료 · 학교 PC 벤치/펜/눈 검사 마감 |
| **2~5일차 (대기 중 병렬)** | **W3** + **W4** + **W2.5/W6b(`CAP-SYNC-1~6`)** *(+ 선택 W6)* | **약 1시간 40분** *(Win 79분 + 맥 25분, `CAP-SYNC` 에이전트 4.5일 병렬)* | *(SignPath 대기 활용)* | **98.0%** *(W6 포함 98.4%)* | 두 OS 로컬 실기 + `A-1` 단일 표면 무잔상 동기화 실기 통과 |
| **약 1주 뒤 (승인 직후)** | **W5** + `v0.4.1` + `winget-pkgs` | **약 1시간 25분** *(D8~D10 40분 + 릴리스 30분 + PR 15분)* | `winget-pkgs` PR 봇 검증 ~1일 | **98.6%** *(W6 포함 **99.0%**)* | **Windows 서명 배포·자동 업데이트 정식 개통 + `R-CAP-30` 기본 활성화** |
| **약 3~4주 뒤 (신분증 수령 후)** | **W7** (`D1`→`D5`→`D6`) | **약 55분** *(D1 15분 + D5 30분 + D6 10분)* | Partner Center 1~3일 + Store 인증 1~3일 | **100.0%** | **Microsoft Store + `msstore` `winget` 정식 출시** |
| **전체 합계** | **W1 ~ W7 + `CAP-SYNC`** | **약 5시간 25분** *(에이전트 `CAP-SYNC` 4.5일·W6 선택 제외)* | SignPath ~1주 · 신분증 3주 *(병렬)* | **100.0%** | 모든 플랫폼·배포 채널·무잔상 캡처 동기화 완성 |

---

## 6. 위험 요소 · 가드레일 · 검증 규칙

1. **SignPath 공개 MSIX 근거 심사 리스크**: 공개 릴리스(`v0.4.0`)에 MSIX 자산이 없어 재단이 추가 소명을 요구할 수 있다. 신청 시 CI `release-msix` 성공 아티팩트(`46319604649`)와 [msix-packaging.md](../../store/msix-packaging.md)를 증빙하고, 필요 시 NSIS `.exe` 서명도 병행 신청한다.
2. **직접 배포판(SignPath) ↔ Store판 `Publisher` 차이**: 두 패키지는 게시자 주체가 달라 Windows가 서로 다른 앱으로 취급한다. 3주 뒤 Store 전환 시 사용자 안내 문구를 제공한다.
3. **학교 PC `Snipaste` 단축키 점유**: 현재 실행 중인 `Snipaste`와 `F1`·`F3`·`Shift+F1`·`Ctrl+F1`이 충돌한다. 벤치 실행 시 사용자 허락 하에 잠시 종료하거나 포터블 사본에서 `Ctrl+Alt+F1`·`Ctrl+Alt+F3`을 사용한다.
4. **OS 설정 원복 및 개인정보 0 원칙**: 배율(`3b-dpi`, `M7`), 접근성(`7.7` S13), PowerToys(`6.5.1`)는 완료 즉시 원래 값으로 복구한다. 모든 캡처·녹화·벤치에는 `bench/recog/pages/` 시험 HTML과 빈 메모장만 사용하고 임시 영상·개인 경로 로그가 커밋되지 않게 확인한다.
5. **진척 갱신 규칙**: 항목을 마칠 때마다 [progress.json](../../progress/progress.json)을 수정하고 반드시 `npm.cmd run progress`와 `npm.cmd run progress -- --check`로 [progress/README.md](../../progress/README.md) 정합성을 검증한다([checklist-2.md](../../release/checklist-2.md)).
6. **`R-CAP-30` 기능 플래그 격리 및 폴백 기준**: `CAP-SYNC-2~4` 구현은 기능 플래그 뒤에 격리하며, Stage ②(`CAP-SYNC-2`)에서 `M1`·`W20`·무섬광·분수 DPI 이음새를 넘지 못하면 즉시 **방안 B(네이티브 통합)**로 전환한다. `CAP-SYNC-5`와 `CAP-SYNC-6` 실기 모두 통과하기 전에는 기존 경로를 기본값으로 유지한다.
