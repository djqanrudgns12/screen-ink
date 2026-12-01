# 슉쇽(ShookShok) 사람 몫 체크리스트 — 따라 하기 절차서 (`P5`)

- **기준**: 브랜치 `origin/feat/foundation` (`e3f14f3`, 2026-11-29 기준) · 계획 [PRD-3차-마무리.md](PRD-3차-마무리.md) §10 · 진척 현황 [docs/progress/README.md](../../progress/README.md) (전체 91.1%, 5단계 사람 몫 26개 + `D11` 신청 + `3f-win-cases` RB-13 포함 **총 29줄**)
- **원칙**:
  - 모든 화면 확인·캡처·사례 뜨기는 **우리가 만든 시험 문서나 빈 문서만** 띄운다. 학생·교직원 이름, 성적, 메신저, 메일, 업무 화면을 띄우지 않는다.
  - 설정(디스플레이 배율, PowerToys, 접근성, 자동 업데이트 끄기)을 바꾼 항목은 끝난 뒤 **반드시 되돌리는 법을 실행**한다.
  - 에이전트에게 결과를 알려 줄 때는 **"진척 id + 통과/미달 + 수치·관찰 한 줄"**만 전달해도 된다(에이전트가 `docs/progress/progress.json`과 `README.md`를 갱신한다).

---

## 한 번에 하는 순서 (가장 적게 왔다 갔다 하는 순서)

자리·기기 이동과 외부 심사 대기를 최소화하려면 아래 순서로 묶어서 처리하는 것이 가장 빠르다.

1. **지금 바로 온라인 신청 먼저(외부 심사 대기 시작, 약 35분)**
   - `1-1` [`D11`](#1-1-d11--signpath-foundation-신청-제출--github-2fa--secretsvariables-등록) SignPath Foundation 신청(공개 저장소·GitHub 2FA·Variables/Secrets 준비)
   - `2-1` [`D1`](#2-1-d1--microsoft-partner-center-개인-개발자-계정-신분증셀카-인증) Microsoft Partner Center 개인 개발자 계정 신분증·셀카 인증 및 게시자 표시 이름 `찰떡쌤`·앱 이름(`슉쇽` / `ShookShok`) 예약
2. **지금 앉은 맥에서 한 번에(약 45분)**
   - `6-5` [`M5`](#6-5-m5--맥-알림-배너가-떠-있을-때-f2-창-강조-거르기) 알림 배너 뜬 상태에서 F2 → `6-4` [`M6`](#6-4-m6--맥-클립보드-실제-앱에-붙여-넣기) F1 복사 → 메모/Keynote `⌘V` → `6-6` [`3-MAC-FULLSCREEN`](#6-6-3-mac-fullscreen--맥-실제-claude-앱-전체-화면-위-f1-캡처) Claude 전체 화면 위 F1 → `6-10` [`M13`](#6-10-m13--맥-2-실시간-확대-부드러움-눈-확인) `⌥2` 확대 부드러움 → `6-7`·`6-8`·`6-9` [`4.8`·`5.5`·`6.4`](#6-7-48--판서-섬펜-색-고리minimap-외관-및-맥-휠-확대-눈-확인44-맥-휠-포함) 맥 캡처 제외 창(판서 섬·확대 후광/MiniMap·녹화 빨간 꺾쇠)·맥 휠 확대 → `4-4` [`7.7(S13)`](#4-4-77s13--동작-줄이기투명도-줄이기고대비-켠-상태-확인-후-원복) 맥 동작/투명도 줄이기 켠 상태 확인 후 원복 → `3-4`·`3-5` [`M11`·`M15`](#3-4-m11--맥-시스템-사건잠금잠자기모니터-분리--지역-시각-확인) 맥 잠금(`⌃⌘Q`)·잠자기·외부 모니터 분리·녹화 싱크 확인
3. **Windows 작업 PC에서 한 번에(약 65분)**
   - `6-2` [`3e-paste`](#6-2-3e-paste--windows-한글hwppowerpoint-붙여-넣기-크기색-확인) 한글·PPT 붙여 넣기 + `check-paste.ps1` → `6-3` [`6.5(마이크)`](#6-3-65마이크--windows-실제-마이크-입력-녹음-확인) 마이크 녹음 → `6-7`·`6-8` [`4.8`·`5.5`](#6-7-48--판서-섬펜-색-고리minimap-외관-및-맥-휠-확대-눈-확인44-맥-휠-포함) Windows 캡처 제외 창 외관 → `4-1` [`3b-dpi`](#4-1-3b-dpi--windows-배율-125150-변경-후-캡처-오차-확인--원복) 배율 125%·150% 확인 후 원복 → `4-2` [`3f-win-cases(RB-13)`](#4-2-3f-win-casesrb-13--관리자-권한-작업-관리자-위-캡처-및-사례-확인) 관리자 권한 작업 관리자 위 F1·Alt+1 → `4-3` [`6.5.1`](#4-3-651--powertoys-항상-위-충돌--관리자-창--주요-앱-고정풀기-실기) PowerToys·주요 앱·관리자 창 고정 확인 후 원복 → `4-4` [`7.7(S13)`](#4-4-77s13--동작-줄이기투명도-줄이기고대비-켠-상태-확인-후-원복) Windows 동작/투명도 줄이기·고대비 확인 후 원복 → `3-1`·`3-2`·`3-3` [`2.6`·`6.3`·`6.5(자동 중지)`](#3-1-26--windows-systemevents-잠금절전모니터-분리--uac-보안-데스크톱) 실제 잠금(`Win+L`)·절전·모니터 분리·UAC·미완성 녹화 복구
4. **학교 PC 방문 시 한 번에(약 50분)**
   - `5-1` [`7.1`](#5-1-71--학교-pc-벤치-m1m10--혼합-배율--학교망--표준-사용자-실기) 표준 사용자 계정에서 포터블 ZIP 실행 → M1~M10 + 혼합 배율(100%+150%) + 학교망 SSL(S14) → `5-2` [`4.2`](#5-2-42--학교-pc전자칠판-alt1-판서-m5-펜-지연-g5-측정) Alt+1 펜 지연(G5) 측정 → `2-3` [`D6` 일부](#2-3-d6--microsoft-store-공개-후-winget-설치-및-학교-pc-허용-확인) 학교 PC Store 열림/제한 여부 최종 점검
5. **외부 심사(SignPath · Store) 승인 뒤 배포 실기 — 순서 엄수(약 65분)**
   - SignPath 승인 뒤(순서 엄수): `1-2` [`D8`](#1-2-d8--서명한-msix-한-파일-직접-배포판-다른-windows-pc-설치smartscreen-기록) → `1-3` [`D3`](#1-3-d3--msix-패키지-모드-런타임-실기-startuptask--포터블-무시--저장-위치) → `1-4` [`D9`](#1-4-d9--appinstaller-고정-주소-호스팅-및-이전-판--새-판-업그레이드-실기) → `1-5` [`D10`](#1-5-d10--업데이트-알림-섬-클릭-설치자동-재시작미룸-실기)
   - Store 계정 승인 뒤(순서 엄수): `2-2` [`D5`](#2-2-d5--스토어용-msix-빌드--wack-통과--partner-center-인증-제출-및-통과) → `2-3` [`D6`](#2-3-d6--microsoft-store-공개-후-winget-설치-및-학교-pc-허용-확인)
6. **주변 동료 3명에게 부탁(약 10분)**
   - `6-1` [`0.4c`](#6-1-04c--앱-아이콘트레이-4상태-16-px-눈-검사-3명) 16 px 앱·트레이 아이콘 4상태(라이트·다크·녹화·꺼짐) 구분 눈 검사

---

## 묶음별 줄 수 · 예상 시간 요약

| 묶음 | 줄 수 | 포함 진척 id | 실작업 예상 시간 | 외부 심사·대기 (별도) |
|---|---:|---|---:|---|
| **1. Windows 서명** (순서 엄수) | 5 | `D11` → `D8` → `D3` → `D9` → `D10` | 약 60분 | SignPath 심사(수일) |
| **2. Microsoft Store** (순서 엄수) | 3 | `D1` → `D5` → `D6` | 약 55분 | 신분증·스토어 심사(수일) |
| **3. 실제 잠금·절전·모니터 분리 & 녹화 싱크** | 5 | `2.6`, `6.3`, `6.5`(자동 중지), `M11`, `M15` | 약 45분 | — |
| **4. Windows·OS 설정 바꾸기 승인** (원복 필수) | 4 | `3b-dpi`, `3f-win-cases`(RB-13), `6.5.1`, `7.7`(S13) | 약 40분 | — |
| **5. 학교 PC** (순서 엄수) | 2 | `7.1`, `4.2` | 약 50분 | — |
| **6. 사람 눈·손 확인** | 10 | `0.4c`, `3e-paste`, `6.5`(마이크), `M6`, `M5`, `3-MAC-FULLSCREEN`, `4.8`(+`4.4` 맥 휠), `5.5`, `6.4`, `M13` | 약 45분 | — |
| **합계** | **29** | **P5 26항목 + `D11` + `3f-win-cases(RB-13)`** | **약 295분 (약 4시간 55분)** | **외부 심사 대기 별도** |

---

## 묶음 1. Windows 서명 (순서 엄수 · 5줄)

> **상태 (2026-11-30): 보류** — SignPath Foundation 1차 신청 미승인(대외 인지도 부족) 및 PRD 12 Direct MSIX 신규 공개 동결. 인지도 확보 후 SignPath 재신청 시에만 재개하며, 당면 Windows 배포는 Microsoft Store(`D1`→`D5`→`D6`) + PRD 12 NSIS `.exe`(`minisign`)로 진행.

> 반드시 **`D11` → `D8` → `D3` → `D9` → `D10`** 순서대로 진행한다. SignPath 서명이 완료된 `.msix`가 나와야 `D8`~`D10` 실기가 가능하다.

### 1-1. `D11` — SignPath Foundation 신청 제출 · GitHub 2FA · Secrets/Variables 등록
- **준비물**:
  - 저장소 루트 [README.md](../../../README.md) (`## Code Signing Policy` 문구 확인 완료)
  - [.github/workflows/release-msix.yml](../../../.github/workflows/release-msix.yml), [docs/store/msix-packaging.md](../../store/msix-packaging.md) §3, [docs/prd/11-distribution.md](../../prd/11-distribution.md) §10.3
  - GitHub 저장소 관리자 권한 + 팀원(커미터) 전원의 GitHub 2단계 인증(2FA) 활성화
- **단계**:
  1. GitHub 계정 설정(`Settings › Password and authentication`)에서 **2단계 인증(2FA)**이 켜져 있는지 확인한다.
  2. SignPath Foundation 웹사이트(`https://signpath.org/`)에서 오픈소스 무료 코드 서명 신청서를 작성해 제출한다(저장소 URL `https://github.com/djqanrudgns12/screen-ink`, MIT 라이선스, 빌드 워크플로 `.github/workflows/release-msix.yml`, `README.md`의 `## Code Signing Policy` 기재).
  3. 승인 후 SignPath 대시보드에서 Organization, Project(`screen-ink`), Signing Policy(`release-signing`), Artifact Configuration(`msix`)을 만들고 API 토큰과 인증서 **Subject(`CN=...`)**를 발급받는다.
  4. GitHub 저장소 `Settings › Secrets and variables › Actions`에 아래 항목을 등록한다(값은 화면·문서에 적지 않는다):
     - Secret: `SIGNPATH_API_TOKEN`
     - Variables: `SIGNPATH_ENABLED` (`true`), `SIGNPATH_ORGANIZATION_ID`, `SIGNPATH_PROJECT_SLUG`, `SIGNPATH_SIGNING_POLICY_SLUG`, `SIGNPATH_PUBLISHER` (`CN=...` 글자 그대로)
  5. GitHub Actions에서 `release-msix` 워크플로를 수동 실행(`channel=direct`)해 SignPath 서명 아티팩트(`screen-ink-msix-direct-signed`)가 생성되고 SignPath 화면에서 승인까지 통과하는지 확인한다.
- **기대 결과**: `release-msix` 워크플로에서 서명된 `shookshok_<버전>_x64_direct.msix`가 출력되고, SignPath 인증서 주체와 `SIGNPATH_PUBLISHER`가 글자 하나까지 일치.
- **결과를 적을 곳**: 진척 `D11` (`docs/progress/progress.json` · [docs/release/checklist-2.md](../../release/checklist-2.md) §8.3)
- **걸리는 시간**: 실작업 약 20분 (SignPath 심사 대기 수일 별도)
- **되돌리는 법**: GitHub Actions Variables에서 `SIGNPATH_ENABLED`를 `false`로 바꾸면 서명 단계를 건너뛴 무서명 빌드로 즉시 복귀한다.

### 1-2. `D8` — 서명한 MSIX 한 파일 직접 배포판 다른 Windows PC 설치·SmartScreen 기록
- **준비물**: `D11`에서 SignPath로 서명 완료된 `shookshok_<버전>_x64_direct.msix`, 시험용 다른 Windows 10/11 PC(인증서를 수동으로 설치하지 않은 깨끗한 PC), Windows SDK `signtool.exe`(서명 검증용)
- **단계**:
  1. 빌드/서명된 파일에 대해 로컬에서 서명과 SHA-256을 확인한다:
     ```powershell
     signtool verify /pa /v <경로>\shookshok_<버전>_x64_direct.msix
     Get-FileHash -LiteralPath <경로>\shookshok_<버전>_x64_direct.msix -Algorithm SHA256
     ```
  2. 다른 Windows PC의 브라우저(Edge/Chrome)로 GitHub Releases에서 서명된 `.msix` 파일을 **직접 내려받는다**.
  3. 인증서 수동 설치(`.bat`/PowerShell) 없이 내려받은 `.msix`를 **더블클릭**한다.
  4. 앱 설치 관리자(App Installer) 창에 뜨는 **게시자 이름**, **SmartScreen 경고 문구 유무**, `[설치]` 버튼 클릭 후 설치·실행 여부를 확인하고 문구를 적는다.
  5. (선택) WebView2가 없는 Windows 10 PC 또는 빈 WebView2 경로에서 실행해 기본 안내 창 확인.
- **기대 결과**: 인증서 수동 설치 없이 앱 설치 관리자가 열리고, 게시자 이름이 SignPath 인증서 주체(`SignPath Foundation`)로 표시되며, `[설치]` 후 슉쇽이 정상 실행됨(표시된 한국어 경고·평판 문구 기록).
- **결과를 적을 곳**: 진척 `D8` (`docs/progress/progress.json` · [docs/release/checklist-2.md](../../release/checklist-2.md) §8.3)
- **걸리는 시간**: 약 10분
- **되돌리는 법**: Windows **설정 › 앱 › 설치된 앱**에서 `슉쇽 (ShookShok)`을 찾아 `[제거]`를 누른다. 내려받은 `.msix` 파일은 휴지통으로 삭제한다.

### 1-3. `D3` — MSIX 패키지 모드 런타임 실기 (`StartupTask` · 포터블 무시 · 저장 위치)
- **준비물**: `D8`에서 서명 MSIX를 설치한 Windows PC
- **단계**:
  1. **설치 위치 확인**: 슉쇽 실행 → 트레이 아이콘 클릭 → **설정 › 일반**을 연다. `설정 위치` 항목에 **`"MSIX 패키지"`**로 표시되는지 확인한다.
  2. **포터블 파일 무시 확인**: WindowsApps 패키지 폴더는 읽기 전용이므로 실행 파일 옆 `Shookshok.portable`이 적용되지 않고 패키지 가상화 저장소에 `settings.json`이 저장되는지 확인한다(설정 하나를 바꾼 뒤 재실행해 유지 확인).
  3. **시작 프로그램(`StartupTask`) 확인**: 설정 › 일반에서 `로그인할 때 자동으로 실행`을 켠 뒤, Windows **설정 › 앱 › 시작프로그램**(또는 작업 관리자 › 시작 앱)에 `ShookshokStartup` / `슉쇽`이 **켬**으로 뜨는지 확인한다.
  4. **사용자 차단 안내 확인**: Windows 설정 › 앱 › 시작프로그램에서 `슉쇽` 스위치를 **끔**으로 바꾼 뒤, 슉쇽의 **설정 › 일반**으로 돌아가 `DisabledByUser` 상태의 한 줄 안내(Windows 설정에서 꺼져 있다는 안내)가 뜨는지 확인한다.
- **기대 결과**: 설정 위치 `"MSIX 패키지"` 표시, 로그인 자동 실행 켜기·끄기 반영, Windows 설정에서 껐을 때 일반 탭에 한 줄 안내 표시.
- **결과를 적을 곳**: 진척 `D3` (`docs/progress/progress.json` · [docs/release/checklist-2.md](../../release/checklist-2.md) §8.1)
- **걸리는 시간**: 약 10분
- **되돌리는 법**: 테스트를 마친 뒤 Windows 설정 › 앱 › 시작프로그램과 슉쇽 설정 › 일반의 자동 실행 상태를 원래대로 되돌리고, 필요 시 설치된 앱에서 제거한다.

### 1-4. `D9` — `.appinstaller` 고정 주소 호스팅 및 이전 판 → 새 판 업그레이드 실기
- **준비물**: `D11` 서명 MSIX + `scripts/release-win.ps1`로 만든 `shookshok.appinstaller`와 `latest-win.json`, `site/` 정적 사이트(`gh-pages` 배포 권한)
- **단계**:
  1. `site/shookshok.appinstaller`에 새 버전 `<버전>.0`과 GitHub Releases의 서명 `.msix` URL을 맞춰 커밋한 뒤, 저장소 루트에서 `gh-pages`로 발행한다:
     ```sh
     git push origin "$(git subtree split --prefix site HEAD):refs/heads/gh-pages"
     ```
  2. 브라우저나 `curl -fsSL https://ink.ssamuniverse.com/shookshok.appinstaller`로 XML이 내려오는지 확인한다.
  3. 시험 PC에 **이전 판(예: `v0.4.0` 서명 MSIX)**을 먼저 설치하고 설정(예: 저장 폴더·단축키 하나)을 바꿔 둔다.
  4. GitHub Releases에 **더 높은 판(예: `v0.4.1` 시험 태그)**의 서명 `.msix` + `latest-win.json`을 올리고 `https://ink.ssamuniverse.com/shookshok.appinstaller`를 새 판으로 갱신한 뒤, `.appinstaller`를 실행하거나 Windows 업데이트로 업그레이드한다.
- **기대 결과**: 업그레이드 후 버전이 새 판으로 올라가고, 기존 `settings.json`에 바꿨던 설정(저장 폴더·단축키)이 그대로 유지됨.
- **결과를 적을 곳**: 진척 `D9` (`docs/progress/progress.json` · [docs/release/checklist-2.md](../../release/checklist-2.md) §8.3)
- **걸리는 시간**: 약 10분
- **되돌리는 법**: 시험용 `v0.4.1` 태그/릴리스를 만들었으면 삭제하고, `site/shookshok.appinstaller`를 직전 공개 판으로 되돌려 `gh-pages`에 다시 푸시한 뒤 시험 PC에서 앱을 제거한다.

### 1-5. `D10` — 업데이트 알림 섬 클릭 설치·자동 재시작·미룸 실기
- **준비물**: `D9` 환경(이전 판 서명 MSIX가 설치되어 있고 고정 주소 `.appinstaller`에 새 판이 올라간 상태)
- **단계**:
  1. 슉쇽을 끝낸 뒤 PowerShell에서 첫 확인 지연 시간을 5초로 줄여 실행한다:
     ```powershell
     $env:SCREEN_INK_UPDATE_DELAY_SECS = "5"
     # 시작 메뉴 또는 패키지 앱 실행 후 5~10초 대기
     ```
     (참고: 앱 내부 `crates/tauri-plugin-screen-ink/src/update.rs` 기본 지연 600초 → 환경 변수로 5초)
  2. **알림 섬 확인**: 약 5~10초 뒤 화면 위 가운데에 새 판 알림 섬(`[지금 업데이트]` · `[오늘은 그만]`)이 뜨는지 확인한다.
  3. **모드 중 미룸 확인**: 먼저 `[오늘은 그만]`을 눌러 오늘(`update.snooze`) 하루 다시 뜨지 않는지 확인한다. 또는 새 판 알림이 뜨기 직전에 `F1`·`Alt+1`·`F3`·전체 화면 슬라이드 쇼를 열어 두고 있으면 모드가 끝날 때까지 섬이 방해하지 않고 미뤄지는지 확인한다.
  4. **클릭 설치·자동 재시작 확인**: 알림 섬의 **`[지금 업데이트]`**(또는 Enter)를 누른다. 몇 초 안에 설치가 끝나고 `RegisterApplicationRestart`로 앱이 스스로 다시 켜지는지, 다시 켜진 뒤 버전이 새 판인지 확인한다.
- **기대 결과**: 모드/전체 화면/오늘은 그만 상태에서는 즉시 뜨지 않고 미뤄지며, `[지금 업데이트]` 클릭 한 번으로 몇 초 안에 설치 후 자동 재시작 완료.
- **결과를 적을 곳**: 진척 `D10` (`docs/progress/progress.json` · [docs/release/checklist-2.md](../../release/checklist-2.md) §8.3)
- **걸리는 시간**: 약 10분
- **되돌리는 법**: PowerShell에서 `$env:SCREEN_INK_UPDATE_DELAY_SECS`를 지운다(`Remove-Item Env:SCREEN_INK_UPDATE_DELAY_SECS -ErrorAction SilentlyContinue`). 설정 › 일반 › 업데이트에서 `update.auto`를 원래대로 둔다.

---

## 묶음 2. Microsoft Store (순서 엄수 · 3줄)

> 반드시 **`D1` → `D5` → `D6`** 순서대로 진행한다.

### 2-1. `D1` — Microsoft Partner Center 개인 개발자 계정 신분증·셀카 인증
- **준비물**: 유효한 신분증(여권·주민등록증·운전면허증), 스마트폰/웹캠(셀카 본인 확인), Microsoft 계정, 결정된 게시자 표시 이름 **`찰떡쌤`** ([docs/store/microsoft-store-listing.md](../../store/microsoft-store-listing.md) §0-3)
- **단계**:
  1. 브라우저로 Microsoft Partner Center(`https://storedeveloper.microsoft.com/` 또는 `https://partner.microsoft.com/dashboard`)에 로그인해 **개인 개발자(Individual, 무료)** 등록을 진행한다.
  2. **게시자 표시 이름(Publisher display name)** 입력란에 **`찰떡쌤`**을 넣는다(등록 후 변경이 어렵거나 새 앱으로 취급되므로 처음에 정확히 입력; 실명 외 이름 허용 여부가 등록 화면에서 거절되면 그때 결정).
  3. 안내에 따라 신분증 촬영·셀카 본인 확인을 완료하고 계정 승인을 기다린다.
  4. 계정이 승인되면 Partner Center › Apps and games › New app에서 앱 이름을 한국어 **`슉쇽`**, 영어 **`ShookShok`**으로 예약하고, 발급된 **`CN=...`**(Store Publisher)과 **Identity Name**을 메모한다.
- **기대 결과**: Partner Center 계정 상태 `Verified(승인 완료)`, 앱 이름 `슉쇽`/`ShookShok` 예약 완료, `CN=...` 및 `StoreID` 확보.
- **결과를 적을 곳**: 진척 `D1` (`docs/progress/progress.json`) + `docs/store/microsoft-store-listing.md` §0-3 메모
- **걸리는 시간**: 실작업 약 15분 (신분증 본인 확인·승인 대기 1~3일 별도)
- **되돌리는 법**: 계정 등록 자체는 영구 계정이므로 신중히 입력한다. 앱 이름 예약은 제출 전이면 Partner Center에서 취소 가능하다.

### 2-2. `D5` — 스토어용 MSIX 빌드 · WACK 통과 · Partner Center 인증 제출 및 통과
- **준비물**: `D1`에서 확보한 `CN=...` · 예약 Identity Name, Windows SDK 10.0.26100 + **Windows App Certification Kit (WACK)**, [docs/store/microsoft-store-listing.md](../../store/microsoft-store-listing.md) 완성본(실제 스크린숏·로고 포함, `D4` 완료 기준)
- **단계**:
  1. GitHub Actions Variables(`STORE_PACKAGE_NAME`, `STORE_PUBLISHER`)에 Partner Center 발급값을 넣거나 Windows PC에서 스토어용 무서명 `.msix`를 만든다:
     ```powershell
     powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package-msix.ps1 `
       -Channel store -OutDir D:\dev-cache\screen-ink\store-out -PackageName "<예약 Identity>" -Publisher "CN=<발급값>" -Verify
     ```
     (또는 `npm run msix:store` 실행 후 결과 `.msix` 사용)
  2. Windows 시작 메뉴에서 **Windows App Certification Kit**를 실행 → `Validate a Windows app` → 위 `.msix` 선택 → 기본 테스트 실행 후 **PASSED**를 확인한다(실패 항목이 있으면 로그 저장).
  3. Partner Center 새 제출(Submission)에서 아래 자료를 입력한다([docs/store/microsoft-store-listing.md](../../store/microsoft-store-listing.md) 기준):
     - 가격/시장: 무료, 모든 시장(대한민국 포함), 범주: 생산성(Productivity) / 보조 교육(Education)
     - 개인정보 처리방침 URL: `https://ink.ssamuniverse.com/privacy/`
     - 웹사이트/지원 URL: `https://ink.ssamuniverse.com/` · `https://ink.ssamuniverse.com/support/`
     - 한국어·영어 설명·짧은 설명·기능·검색어·로고(1:1·2:3)·실제 화면 스크린숏(개인정보 0)
     - IARC 연령 등급 설문(전부 없음 → 전체 이용가)
     - Notes for certification(`runFullTrust` 사유·테스트 순서, §6 영문 그대로 붙여 넣기)
  4. `.msix` 파일을 올리고 `[Submit to the Store]`를 눌러 심사를 기다린다.
- **기대 결과**: WACK 로컬 검증 `PASSED`, Partner Center 인증 심사 `Passed` 및 Microsoft Store 공개 상태.
- **결과를 적을 곳**: 진척 `D5` (`docs/progress/progress.json` · [docs/release/checklist-2.md](../../release/checklist-2.md) §8.2)
- **걸리는 시간**: 실작업 약 30분 (WACK 실행 10분 포함, 스토어 심사 대기 1~3일 별도)
- **되돌리는 법**: 심사 통과 후 비공개로 내리려면 Partner Center에서 해당 앱의 공개 범위를 `Hidden` 또는 `Stop selling/acquisition`으로 전환한다.

### 2-3. `D6` — Microsoft Store 공개 후 `winget` 설치 및 학교 PC 허용 확인
- **준비물**: `D5`에서 공개된 Microsoft Store 앱의 `StoreID`(예: `9N...`), 일반 Windows PC + 학교 PC
- **단계**:
  1. 일반 Windows PC의 PowerShell에서 아래 명령으로 스토어 경유 설치가 되는지 확인한다:
     ```powershell
     winget search --source msstore ShookShok
     winget install <StoreID> --source msstore
     ```
  2. 설치된 `슉쇽`을 열어 `F1`·`Alt+1` 동작을 확인한다.
  3. 학교 PC(이미 2026-11-26 Store 열림 확인됨)에서도 Microsoft Store 앱 검색 또는 `winget install <StoreID> --source msstore`로 실제 설치까지 허용되는지 확인한다.
- **기대 결과**: 두 환경(일반 PC·학교 PC)에서 Microsoft Store 서명 앱으로 경고 없이 설치 및 실행 완료.
- **결과를 적을 곳**: 진척 `D6` (`docs/progress/progress.json` · [docs/release/checklist-2.md](../../release/checklist-2.md) §8.2)
- **걸리는 시간**: 약 10분
- **되돌리는 법**: `winget uninstall <StoreID>` 또는 Windows 설정 › 앱 › 설치된 앱에서 `슉쇽`을 제거한다.

---

## 묶음 3. 실제 잠금·절전·모니터 분리 & 녹화 싱크 (5줄)

> 화면 잠금·절전·모니터 물리 분리는 원격 에이전트가 연결을 잃거나 세션이 끊기므로 사람이 PC 앞에서 직접 실행한다.

### 3-1. `2.6` — Windows `SystemEvents` (잠금·절전·모니터 분리 + UAC 보안 데스크톱)
- **준비물**: Windows PC에 최신 `origin/feat/foundation` 포터블(또는 0.4.0) 실행본, 외부 모니터(HDMI/DP 뽑았다 꽂기용), 테스트용 빈 메모장 창
- **단계**:
  1. 슉쇽을 실행한 채 **화면 잠금**(`Win + L`)을 누르고 5초 뒤 잠금을 해제한다 → `F1`과 `Alt+1`이 검은 화면·지연 없이 즉시 열리는지 확인한다.
  2. Windows 시작 메뉴 › 전원 › **절전**으로 진입한 뒤 10초 후 키보드로 깨운다 → 잠금 해제 후 `F1`과 `Alt+1`을 눌러 정지 화면과 단축키가 정상인지 확인한다(시나리오 카드 `S12`).
  3. (외부 모니터가 있을 때) 모니터 케이블을 **뽑았다가 3초 뒤 다시 꽂고** 2초 기다린 뒤 `F1`을 누른다 → 새 모니터 배치에 맞춰 오버레이가 어긋남 없이 뜨는지 확인한다.
  4. **UAC 보안 데스크톱(S13)**: 시작 메뉴에서 `regedit` 또는 `작업 관리자(관리자 권한으로 실행)`를 실행해 어두운 UAC 확인 창이 떠 있는 동안 `F1`·`Alt+1`을 눌러 본다 → UAC 확인 창에서 `[아니요]`를 누른 뒤 슉쇽이 충돌·오류 없이 조용히 무시했는지 확인한다.
- **기대 결과**: 잠금 해제·절전 복귀·모니터 재연결 뒤 단축키·오버레이 정상(검은 화면 0), UAC 보안 데스크톱에서는 조용히 무시(`S12`·`S13` 통과).
- **결과를 적을 곳**: 진척 `2.6` (`docs/progress/progress.json` · [docs/qa/2026-11-28/win-screen-check.md](../../qa/2026-11-28/win-screen-check.md))
- **걸리는 시간**: 약 10분
- **되돌리는 법**: 변경하는 설정 없음. 외부 모니터를 뽑았으면 다시 꽂고 디스플레이 확장 배치가 원래대로 돌아왔는지 확인한다.

### 3-2. `6.3` — Windows F3 녹화 중 실제 잠금·절전·모니터 분리 자동 중지 및 저장
- **준비물**: Windows PC, 슉쇽 실행, 시험용 빈 메모장(또는 시험 HTML)
- **단계**:
  1. `F3`을 눌러 시험 창 위에 적당한 범위를 잡고 녹화를 시작한다(5초 이상 경과 확인).
  2. **사건 1 (잠금)**: 녹화 중인 상태에서 `Win + L`로 화면을 잠근다 → 5초 뒤 잠금을 푼다.
  3. 녹화가 자동으로 중지되어 MP4가 저장되었는지(결과 섬 또는 저장 폴더의 `.mp4` 파일) 확인하고, Windows 기본 **미디어 플레이어**로 끝까지 재생되는지 확인한다.
  4. **사건 2 (절전)**: 다시 `F3`으로 5초 녹화 중 Windows를 **절전**으로 전환 → 깨운 뒤 저장된 `.mp4` 파일이 깨지지 않고 재생되는지 확인한다.
  5. **사건 3 (모니터 분리)**: 녹화 중인 모니터의 케이블을 뽑아(해당 모니터 해제) 녹화가 자동 중지·저장되고 MP4가 재생되는지 확인한다.
- **기대 결과**: 세 사건 모두 1초 안팎으로 녹화가 안전하게 마무리되고 저장된 MP4 파일이 Windows 기본 플레이어에서 오류 없이 재생.
- **결과를 적을 곳**: 진척 `6.3` (`docs/progress/progress.json`)
- **걸리는 시간**: 약 10분
- **되돌리는 법**: 확인이 끝난 시험용 MP4 파일을 저장 폴더에서 삭제하고, 분리한 모니터를 다시 연결한다.

### 3-3. `6.5`(자동 중지·임시 파일 복구) — Windows 잠금·절전 자동 중지 및 비정상 종료 복구 안내
- **준비물**: Windows PC, 슉쇽 실행
- **단계**:
  1. `3-2`에서 확인한 잠금·절전 시 자동 중지 로그가 `%LOCALAPPDATA%\com.ssamuniverse.shookshok\logs\Shookshok.log`(포터블은 `data\logs\`)에 오류 없이 남았는지 확인한다.
  2. 다시 `F3`으로 10초 이상 녹화를 진행하다가 **작업 관리자(`Ctrl + Shift + Esc`)에서 `Shookshok` 프로세스를 [작업 끝내기]**로 강제 종료한다.
  3. 슉쇽을 다시 실행한다 → 앱 시작 시 미완성 녹화 임시 파일을 감지해 **복구 안내 섬/대화**가 뜨는지 확인하고, `[저장]` 또는 `[복구]`를 눌렀을 때 재생 가능한 영상(또는 안내)으로 정리되는지 확인한다.
- **기대 결과**: 잠금·절전 자동 중지 정상, 비정상 종료 후 재실행 시 미완성 녹화 감지 및 복구 안내 1회 표시·임시 파일 정리.
- **결과를 적을 곳**: 진척 `6.5` (`docs/progress/progress.json`)
- **걸리는 시간**: 약 8분
- **되돌리는 법**: 복구된 시험 영상 및 임시 파일을 삭제한다. 강제 종료 후 재실행 시 남아 있던 녹화 상태는 앱이 자동 정리한다.

### 3-4. `M11` — 맥 시스템 사건(잠금·잠자기·모니터 분리) + 지역 시각 확인
- **준비물**: Mac, 최신 서명판(또는 `0.3.2` 이상 `/Applications/Shookshok.app`), 외장 모니터 1대
- **단계**:
  1. 슉쇽 실행 후 **`⌃⌘Q`**(화면 잠금)를 눌러 잠갔다가 암호를 입력해 푼다 → `F1`·`⌥1`이 정상 동작하는지 확인한다.
  2. Apple 메뉴 › **잠자기**를 누르고 10초 뒤 깨운다 → `F1`·`⌥1` 동작을 확인한다.
  3. 외장 모니터 케이블을 뽑고 3초 기다린 뒤 `F1`을 누르고, 다시 꽂은 뒤 2초 후 `F1`을 누른다 → 두 배치 모두 정지 화면·좌표가 어긋나지 않는지 확인한다.
  4. **지역 시각 확인**: 슉쇽 설정 › 단축키 › `[PDF로 받기]`로 PDF를 저장해 파일 이름의 날짜(`YYYY-MM-DD`)와 본문 아래 날짜가 현재 한국 시간(특히 오전 9시 이전에도 UTC 어제 날짜가 아님)과 일치하는지 확인한다.
- **기대 결과**: 잠금·잠자기·모니터 변경 뒤 단축키·오버레이 즉시 정상, PDF 날짜가 시스템 지역 시각(KST)과 일치.
- **결과를 적을 곳**: 진척 `M11` (`docs/progress/progress.json`)
- **걸리는 시간**: 약 8분
- **되돌리는 법**: 외장 모니터를 다시 연결하고 저장한 시험용 PDF를 삭제한다.

### 3-5. `M15` — 맥 F3 녹화 잠금·잠자기 자동 중지 및 마이크 싱크 눈·귀 확인
- **준비물**: Mac(마이크 내장 또는 외장 마이크), `/Applications/Shookshok.app`, 스톱워치 또는 1초마다 숫자가 바뀌는 시험 화면(또는 손뼉 치기)
- **단계**:
  1. `F3`을 눌러 마이크가 **켜진 상태**(녹화 섬의 마이크 아이콘 클릭)로 맞춘 뒤, 화면에 1초 카운터(또는 손동작)를 띄우고 **"하나, 둘, 셋, 짝"** 소리를 내며 15초간 녹화한 뒤 `F3`으로 중지한다.
  2. 저장된 MP4를 QuickTime Player로 열어 **영상의 입 모양/카운터 변화와 소리(박수/숫자)의 싱크**가 어긋나지 않는지 눈과 귀로 확인한다.
  3. 다시 `F3`으로 5초간 녹화하던 중 **`⌃⌘Q`**(화면 잠금)와 **Apple 메뉴 › 잠자기**를 각각 시험해 녹화가 자동 중지·저장되고 MP4가 재생되는지 확인한다.
- **기대 결과**: 오디오·비디오 싱크 체감 오차 없음, 잠금·잠자기 시 자동 중지 및 정상 재생 가능한 MP4 저장.
- **결과를 적을 곳**: 진척 `M15` (`docs/progress/progress.json`)
- **걸리는 시간**: 약 9분
- **되돌리는 법**: 녹화 섬에서 마이크를 다시 기본값(**끔**)으로 돌리고 시험용 MP4 파일을 삭제한다.

---

## 묶음 4. Windows·OS 설정 바꾸기 승인 (끝나면 반드시 원복 · 4줄)

> 이 묶음은 **OS 시스템 설정(배율·관리자 창·PowerToys·접근성)을 건드리므로** 에이전트가 대신 바꿀 수 없다. 끝나면 반드시 **되돌리는 법**을 수행한다.

### 4-1. `3b-dpi` — Windows 배율 125%·150% 변경 후 캡처 오차 확인 → 원복
- **준비물**: Windows PC, 슉쇽 실행, 시험용 HTML(`bench/recog/pages/` 중 하나 또는 메모장·DPI 미인식 구형 Win32 창 `bench/recog/tools/` 시험 앱)
- **단계**:
  1. Windows **설정 › 시스템 › 디스플레이 › 배율**을 현재 값(예: 200% 또는 100%)에서 **`125%`**로 바꾼다. (보조 모니터가 있으면 100% + 150% 혼합 배율로도 맞춰 본다.)
  2. 배율을 바꾼 직후(재시작 없이) 슉쇽 `F1`을 눌러 시험 창의 단추·표 위를 가리킨다 → 강조 테두리가 요소와 정확히 겹치는지(1~2 px 이상 밀림이나 잘림이 없는지) 확인한다.
  3. 배율을 **`150%`**로 한 번 더 바꾼 뒤 같은 창과 두 모니터 경계에서 `F1` 강조 위치와 드래그 복사 크기(`width × height`)가 정확한지 확인한다.
  4. **반드시 아래 되돌리는 법으로 원래 배율로 복구**한다.
- **기대 결과**: 125%·150%·혼합 배율(100%+150%) 전환 직후 별도 재시작 없이 `F1` 강조 위치 및 캡처 좌표 오차 0 px(흐림 없음).
- **결과를 적을 곳**: 진척 `3b-dpi` (`docs/progress/progress.json` · [docs/qa/2026-11-27/win-mixeddpi.md](../../qa/2026-11-27/win-mixeddpi.md))
- **걸리는 시간**: 약 10분
- **되돌리는 법**: Windows **설정 › 시스템 › 디스플레이 › 배율**에서 주 모니터와 보조 모니터를 원래 배율(작업 노드 기준 주 화면 4K **`200%`**, 보조 FHD **`100%`**)로 정확히 되돌린다.

### 4-2. `3f-win-cases(RB-13)` — 관리자 권한 작업 관리자 위 캡처 및 사례 확인
- **준비물**: Windows PC(표준 사용자가 아닌 관리자 권한 상승 가능한 계정, 또는 작업 관리자), 슉쇽(일반 권한 실행)
- **단계**:
  1. `Ctrl + Shift + Esc`로 **작업 관리자**를 연다(표준 사용자면 관리자 권한 실행 승인으로 상승).
  2. 작업 관리자 창 위에 슉쇽 **`F1`**을 누른다 → 작업 관리자 창 화면을 **정지 캡처하고 범위 복사할 수 있는지** 확인한다(UIPI로 인해 UIA 접근성 트리는 비어 있더라도 V 영상 근거로 강조/드래그 캡처가 되어야 함, 시나리오 `S11`).
  3. **`Alt + 1`**을 눌러 판서 진입 및 **`Alt + Shift + D`**(창 고정)를 시도했을 때 입력/고정 제한 안내가 정상적으로 뜨는지 확인한다.
  4. (인식 사례 RB-13을 뜰 때만) 작업 관리자에는 개인 파일/프로세스 이름이 안 보이게 빈/기본 탭(`성능` CPU 그래프 등)만 띄운 상태에서 아래 명령으로 1장 수집 후 눈으로 개인정보 0을 확인한다:
     ```powershell
     $env:SCREEN_INK_CASE_DIR = "$PWD\bench\recog\cases"
     npm run app:dev
     ```
- **기대 결과**: 관리자 권한 창 위에서도 `F1` 정지 캡처·드래그 복사가 정상 동작하고, 창 고정(`Alt+Shift+D`) 시도 시 `"관리자 권한 창이라 고정할 수 없어요"` 안내 표시(`S11` 통과).
- **결과를 적을 곳**: 진척 `3f-win-cases` (`docs/progress/progress.json` · [docs/benchmark/2026-11-27-windows-recog.md](../../benchmark/2026-11-27-windows-recog.md))
- **걸리는 시간**: 약 10분
- **되돌리는 법**: 작업 관리자를 닫고, PowerShell을 썼다면 `Remove-Item Env:SCREEN_INK_CASE_DIR -ErrorAction SilentlyContinue`로 환경 변수를 지운다.

### 4-3. `6.5.1` — PowerToys 항상 위 충돌 · 관리자 창 · 주요 앱 고정/풀기 실기
- **준비물**: Windows PC, Microsoft PowerToys(설치된 경우), 시험 창(Chrome · 한글 · PowerPoint · 파일 탐색기 · 카카오톡 빈/시험 대화방) + 작업 관리자
- **단계**:
  1. **PowerToys 충돌 확인**: PowerToys 설정에서 **항상 위(Always on Top)**를 켜고 기본 키 `Win+Ctrl+T` 또는 `Alt+Shift+D`로 맞춘 뒤 슉쇽을 실행(또는 설정 › 단축키 열기)한다 → 슉쇽 설정 › 단축키에 PowerToys 항상 위 충돌 안내(먼저 끄는 법 안내)가 뜨는지 확인한다.
  2. **PowerToys 고정 창 미해제 확인**: PowerToys 키로 메모장 창을 하나 고정한 뒤, 그 창에서 슉쇽의 창 고정 키(`Alt+Shift+D` 또는 바꾼 키)를 누른다 → 슉쇽이 PowerToys 표시(`AlwaysOnTop_Pinned`)를 건드리지 않고 **"PowerToys가 고정한 창이에요"** 안내를 띄우는지 확인한다.
  3. **주요 앱 조합 확인**: PowerToys 항상 위를 잠시 끈 뒤, **Chrome · 한글 · PowerPoint · 탐색기 · 카카오톡** 창을 차례로 슉쇽 `Alt+Shift+D`로 고정 → 다른 창 클릭 시 맨 위에 남는지 확인 → 다시 `Alt+Shift+D`로 풀기(각 앱 1~2회, 총 5앱 모두 오류 0).
  4. **관리자 권한 창**: 작업 관리자에서 `Alt+Shift+D` 시 `"관리자 권한 창이라 고정할 수 없어요"` 안내 확인.
- **기대 결과**: PowerToys와 상태 엇갈림 0건, 5개 주요 앱 고정·풀기 및 테두리 추종 오류 0건, 관리자 창 UIPI 안내 정상.
- **결과를 적을 곳**: 진척 `6.5.1` (`docs/progress/progress.json`)
- **걸리는 시간**: 약 10분
- **되돌리는 법**: PowerToys 항상 위 설정(켬/끔 및 원래 단축키)을 시험 전 상태로 정확히 되돌리고, 슉쇽 트레이에서 `[모두 풀기]`를 눌러 고정된 창이 0개인지 확인한다.

### 4-4. `7.7(S13)` — 동작 줄이기·투명도 줄이기·고대비 켠 상태 확인 후 원복
- **준비물**: Windows PC + Mac 각각
- **단계**:
  1. **Windows**:
     - Windows **설정 › 접근성 › 시각 효과**에서 **투명 효과 = 끔**, **애니메이션 효과 = 끔**으로 바꾼다.
     - 슉쇽 트레이 팝오버·설정 창·`F1` 선택 툴바·`Alt+2` 확대(HUD/후광/MiniMap)·상단 섬을 열어 깨짐/잔상/읽기 불가 부분이 없는지 눈으로 확인한다.
     - 추가로 **설정 › 접근성 › 대비 테마**를 하나 켜서(`수생` 등) 설정 창과 섬이 `forced-colors`에서 테두리·글자가 보이는지 확인한다.
  2. **macOS**:
     - **시스템 설정 › 손쉬운 사용 › 디스플레이**에서 **동작 줄이기**와 **투명도 줄이기**를 켠다.
     - 메뉴 막대 팝오버·설정 창·`F1` 툴바·`⌥2` 확대 섬을 열어 스프링/흐림 없이도 글자 대비와 테두리가 깔끔한지 확인한다.
  3. **반드시 아래 되돌리는 법으로 두 OS의 접근성 설정을 원래대로 돌린다.**
- **기대 결과**: 동작·투명도 줄이기 및 Windows 고대비 테마에서 모든 UI 글자·아이콘·경계선이 깨짐이나 겹침 없이 정상 판독됨(`S13` 통과).
- **결과를 적을 곳**: 진척 `7.7` (`docs/progress/progress.json` · [docs/qa/2026-11-28/screen-checklist.md](../../qa/2026-11-28/screen-checklist.md) `#29`)
- **걸리는 시간**: 약 10분
- **되돌리는 법**:
  - Windows: **설정 › 접근성 › 시각 효과**에서 `투명 효과 = 켬`, `애니메이션 효과 = 켬` 복구, **대비 테마 = 없음** 복구.
  - macOS: **시스템 설정 › 손쉬운 사용 › 디스플레이**에서 `동작 줄이기` 끔, `투명도 줄이기` 끔으로 복구.

---

## 묶음 5. 학교 PC (순서 엄수 · 2줄)

> 학교 PC는 외부 방문/교실 PC 환경이므로 **포터블 ZIP(`Shookshok_<버전>_x64-portable.zip`)**을 USB 또는 안전한 경로로 가져가 **표준 사용자 계정**에서 순서대로(`7.1` → `4.2`) 한 번에 잰다. 학생·교직원 개인정보가 담긴 화면은 절대 띄우지 않는다.

### 5-1. `7.1` — 학교 PC 벤치 M1~M10 · 혼합 배율 · 학교망 · 표준 사용자 실기
- **준비물**: 학교 PC(표준 사용자 계정, 관리자 권한 없음), `Shookshok_<버전>_x64-portable.zip`, 저장소의 `bench/` 스크립트(`m1-overlay.ps1`, `sample-process.ps1`, `m6-zoom.ps1`, `uia-probe.ps1`), 시험용 HTML(`bench/recog/pages/`), (가능 시) 혼합 배율(100% + 150%) 모니터 2대
- **단계**:
  1. **표준 사용자 실행(S15)**: 학교 PC의 쓰기 가능한 폴더(예: `D:\shookshok-test\`)에 포터블 ZIP을 풀고 `Shookshok.exe`를 실행한다 → UAC 관리자 승격 창 없이 트레이에 떠서 설정이 같은 폴더 `data\settings.json`에 생기는지 확인한다.
  2. **M2 시작 시간**: 앱 로그(`data\logs\Shookshok.log`)에서 `launch time N ms`를 3~5회 확인한다.
  3. **M1 캡처 진입 & M7 혼합 배율**: 기본 키 `F1` 상태에서 아래 명령으로 100회를 돌린다(포터블 로그는 `-Log` 인자로 실제 로그 경로 지정):
     ```powershell
     powershell -ExecutionPolicy Bypass -File bench\m1-overlay.ps1 -Count 100 -Log "<실행폴더>\data\logs\Shookshok.log"
     ```
     이어서 100%+150% 혼합 배율에서 `F1` 드래그 복사 크기가 원본 픽셀과 일치하는지(M7 오차 0 px) 확인한다.
  4. **M3 대기 자원 (10분)**: 아무 입력 없이 10분간 측정한다:
     ```powershell
     powershell -ExecutionPolicy Bypass -File bench\sample-process.ps1 -Name Shookshok -Seconds 600 -IntervalMs 2000 -OutCsv bench\results\school-idle.csv
     ```
     (실행 파일 이름이 `screen-ink.exe`이면 `-Name screen-ink`로 지정)
  5. **M4 판서 진입 · M6 실시간 확대 · M9 200회**:
     ```powershell
     powershell -ExecutionPolicy Bypass -File bench\m6-zoom.ps1 -Entry -Count 20
     # 1080p 영상 전체 화면 재생 중 60초 확대 fps 확인:
     powershell -ExecutionPolicy Bypass -File bench\m6-zoom.ps1 -Seconds 60 -AutoZoom -Label school-1080p
     ```
     로그에서 `mode enter draw [N ms]`(M4)와 `zoom frames` fps(M6)를 읽고, `m1-overlay.ps1 -Count 200` 전후로 `sample-process.ps1` 메모리/핸들 변화(M9)를 기록한다.
  6. **M8 학교 PC 앱 UIA 노출 확인(선택)**: 개인정보 없는 빈 시험 문서 창만 띄운 뒤 `powershell -ExecutionPolicy Bypass -File bench\uia-probe.ps1` 실행.
  7. **학교망(SSL 검사)·오프라인(S14)**: 학교 Wi-Fi/유선망에서 `F1`·`Alt+1`·`Alt+2`·`F3`·단축키 PDF 저장 시 네트워크 오류 팝업이나 지연이 0건인지 확인한다(업데이트 자동 확인을 켰을 때도 앱 동작 멈춤 0).
- **기대 결과** ([PRD-3차-마무리.md](PRD-3차-마무리.md) §2 · [1차 PRD](../../PRD.md) §5 목표):
  - `M1`: p50 ≤ 80 ms · p95 ≤ 150 ms
  - `M2`: 중앙값 ≤ 1,500 ms
  - `M3`: 합산 작업 집합 중앙값 ≤ 550 MiB(본체 ≤ 150 MB), CPU ≈ 0%
  - `M4`: ≤ 150 ms
  - `M6`: 1080p ≥ 30 fps
  - `M7`: 혼합 배율 좌표 오차 0 px
  - `M9`: 20 → 200회 메모리 증가 +5% 미만, 핸들 증가 0
  - `S14`·`S15`: 표준 사용자·학교망 오류 0건
- **결과를 적을 곳**: 진척 `7.1` (`docs/progress/progress.json`) + 새 측정 보고서 `docs/benchmark/<날짜>-school-pc.md` 및 `bench/results/`
- **걸리는 시간**: 약 35분 (M3 10분 대기 포함)
- **되돌리는 법**: 포터블 테스트 폴더(`D:\shookshok-test\`) 통째로 삭제한다(레지스트리·`%APPDATA%`에 남는 파일 없음). 로그인 자동 실행을 켰다면 종료 전 설정 › 일반에서 끈다.

### 5-2. `4.2` — 학교 PC(전자칠판) `Alt+1` 판서 M5 펜 지연 (G5) 측정
- **준비물**: 학교 PC(또는 전자칠판/펜 입력 장치), 240 fps 슬로우 모션 촬영이 가능한 스마트폰, 슉쇽 실행
- **단계**:
  1. `Alt + 1`로 판서 모드에 들어간다.
  2. 전자펜(또는 마우스)으로 빠르고 긴 S자/대각선 획을 10회 이상 그으면서 스마트폰 **240 fps 슬로우 모션**으로 화면과 펜 끝을 함께 촬영한다(1프레임 ≈ 4.17 ms).
  3. 슉쇽 로그(`Shookshok.log`)에 기록된 **펜 지연 타임스탬프**와 슬로우 모션 영상에서 펜 끝이 움직인 프레임 ↔ 화면 획이 따라온 프레임 차이를 비교해 p95(ms)를 계산한다.
  4. (보정 기능 사용 시) 떨림 보정을 약/강으로 켠 상태에서도 같은 방식으로 확인한다.
- **기대 결과**: 펜 지연 **`p95 ≤ 50 ms`** ([docs/PRD.md](../../PRD.md) §5 `M5` / [docs/prd/07-plan.md](../../prd/07-plan.md) `G5`).
- **결과를 적을 곳**: 진척 `4.2` (`docs/progress/progress.json`) + `docs/benchmark/<날짜>-school-pc.md`
- **걸리는 시간**: 약 15분
- **되돌리는 법**: `Esc`로 판서를 나가고, 테스트 중 촬영한 스마트폰 영상에 개인정보가 없는지 확인 후 정리한다.

---

## 묶음 6. 사람 눈·손 확인 (10줄)

> 자동 스크린숏으로 못 잡는 항목(캡처 제외 창 외관, 16 px 아이콘 체감, 실제 앱 붙여 넣기, 실제 알림 배너, 실제 마이크 녹음 등)을 묶었다.

### 6-1. `0.4c` — 앱 아이콘·트레이 4상태 16 px 눈 검사 (3명)
- **준비물**: macOS 메뉴 막대 또는 Windows 작업 표시줄(100% 배율 16 px 환경)에서 슉쇽 실행 상태, 색약자 또는 일반 교사/동료 **3명**
- **단계**:
  1. 16 px 크기 트레이 아이콘을 4가지 상태로 차례로 보여 준다: ① **라이트 대기** ② **다크 대기** ③ **녹화 중**(큰 빨간 원) ④ **단축키 꺼짐**(흐림 + 대각선, `` Alt+` `` / `` ⌥` ``).
  2. 색깔 설명 없이 3명에게 각각 "지금 어떤 상태처럼 보이는가(대기/녹화/꺼짐)"를 묻는다.
  3. 앱 아이콘(`apps/screen-ink/src-tauri/icons/`) 16 px·32 px 목록 보기에서도 `슉쇽` 정체성이 뭉개지지 않는지 본다.
- **기대 결과**: 3명 모두 16 px 크기에서 대기·녹화·꺼짐 3상태를 헷갈리지 않고 구분(모양만으로 구분 가능, [docs/prd/07-plan.md](../../prd/07-plan.md) `0.4c`).
- **결과를 적을 곳**: 진척 `0.4c` (`docs/progress/progress.json`)
- **걸리는 시간**: 약 10분 (3명 확인 합산)
- **되돌리는 법**: 단축키를 껐다면 `` Alt+` `` (맥 `` ⌥` ``) 또는 트레이 스위치로 다시 켠다.

### 6-2. `3e-paste` — Windows 한글(HWP)·PowerPoint 붙여 넣기 크기·색 확인
- **준비물**: Windows PC, 한글(HWP), Microsoft PowerPoint, 저장소의 시험 패턴 [paste-pattern.html](../../../bench/recog/pages/paste-pattern.html), 판별 스크립트 [check-paste.ps1](../../../bench/recog/check-paste.ps1)
- **단계**:
  1. 브라우저로 `bench/recog/pages/paste-pattern.html`을 연다(100% 확대, 400×200 물리 px 격자: 1 px 검은 테두리 + 주황 `#FF9F0A` · 파랑 `#2F6FED` · 초록 `#2E9E6A`).
  2. 슉쇽 `F1`을 눌러 400×200 패턴 상자를 정확히 잡아 **복사**(`Enter` 또는 `[복사]`)한다.
  3. **한글(HWP)** 새 빈 문서를 열어 `Ctrl + V`로 붙여 넣는다 → 붙여 넣은 그림을 우클릭 › `그림을 다른 이름으로 저장`(PNG)으로 `$env:TEMP\paste-hwp.png`에 저장한다.
  4. **PowerPoint** 새 빈 슬라이드를 열어 `Ctrl + V`로 붙여 넣는다 → 우클릭 › `그림으로 저장`(PNG)으로 `$env:TEMP\paste-ppt.png`에 저장한다.
  5. PowerShell에서 아래 두 줄을 실행해 자동 판정한다:
     ```powershell
     powershell -ExecutionPolicy Bypass -File bench\recog\check-paste.ps1 -Png "$env:TEMP\paste-hwp.png" -App 한글
     powershell -ExecutionPolicy Bypass -File bench\recog\check-paste.ps1 -Png "$env:TEMP\paste-ppt.png" -App PowerPoint
     ```
- **기대 결과**: 두 앱 모두 `[한글] 합격` · `[PowerPoint] 합격` 출력(비율 차 ≤ 0.5%, 세 색 채널 차 ≤ 2, 위·아래 검정 테두리 정상·DIB 뒤집힘 없음).
- **결과를 적을 곳**: 진척 `3e-paste` (`docs/progress/progress.json` · [docs/qa/2026-11-28/win-screen-check.md](../../qa/2026-11-28/win-screen-check.md))
- **걸리는 시간**: 약 5분
- **되돌리는 법**: `$env:TEMP\paste-hwp.png`, `$env:TEMP\paste-ppt.png` 및 임시 문서를 저장하지 않고 닫는다.

### 6-3. `6.5(마이크)` — Windows 실제 마이크 입력 녹음 확인
- **준비물**: Windows PC에 실제 마이크(내장/USB/헤드셋) 연결, 슉쇽 실행
- **단계**:
  1. `F3`을 눌러 시험 창 위에 범위를 잡고 녹화를 시작한다.
  2. 상단 녹화 섬의 **마이크 아이콘**을 클릭해 켜진 상태로 바꾼 뒤(또는 시작 전 설정에서 켠 뒤) 15초간 목소리를 내며 녹화하고 `F3`으로 중지한다.
  3. 저장된 MP4를 기본 미디어 플레이어로 재생해 소리가 들어가고 잡음·끊김·음성 싱크 밀림이 없는지 확인한다.
- **기대 결과**: WASAPI 마이크 캡처로 음성이 또렷하게 녹음되고 영상과 싱크가 맞음.
- **결과를 적을 곳**: 진척 `6.5` (`docs/progress/progress.json`)
- **걸리는 시간**: 약 4분
- **되돌리는 법**: 다음 녹화에 마이크가 원치 않게 들어가지 않도록 마이크 아이콘을 기본값(**끔**)으로 돌리고 시험용 MP4를 삭제한다.

### 6-4. `M6` — 맥 클립보드 실제 앱에 붙여 넣기
- **준비물**: Mac, `/Applications/Shookshok.app`, 메모 앱 또는 Keynote/Pages(빈 문서)
- **단계**:
  1. `F1`을 눌러 시험 문서의 아무 영역이나 잡고 `Enter`(또는 `[복사]`)로 복사한다.
  2. **메모** 앱과 **Keynote(또는 Pages)** 빈 문서를 열고 **`⌘V`**로 붙여 넣는다.
  3. 결과 섬에 표시된 해상도(`가로×세로`)와 붙여 넣어진 이미지의 선명도·색·모서리가 깨지지 않았는지 눈으로 확인한다.
- **기대 결과**: 두 앱에 즉시 이미지가 붙여 넣어지고 원본과 색·크기 왜곡 없음.
- **결과를 적을 곳**: 진척 `M6` (`docs/progress/progress.json`)
- **걸리는 시간**: 약 3분
- **되돌리는 법**: 임시 메모·문서를 저장하지 않고 닫는다.

### 6-5. `M5` — 맥 알림 배너가 떠 있을 때 F2 창 강조 거르기
- **준비물**: Mac, `/Applications/Shookshok.app`, 텍스트 편집기(또는 Chrome) 빈 창, 오른쪽 위에 실제 macOS 알림 배너를 띄울 수단
- **단계**:
  1. 텍스트 편집기 빈 창을 화면 오른쪽 위(알림 배너가 뜨는 자리 근처)에 둔다.
  2. 실제 macOS 알림 배너가 오른쪽 위에 뜨도록 한다(예: 터미널에서 알림 허용된 앱의 알림 또는 미리 알림/캘린더 알림 도착 순간).
  3. 알림 배너가 화면에 떠 있는 5초 안에 **`F2`**를 누르고 알림 배너 아래/근처의 텍스트 편집기 창 위로 커서를 올린다.
- **기대 결과**: 슉쇽이 오른쪽 위 알림 배너 창을 대상으로 잡지 않고(거르고) 뒤의 텍스트 편집기 창을 주황 테두리로 강조함.
- **결과를 적을 곳**: 진척 `M5` (`docs/progress/progress.json`)
- **걸리는 시간**: 약 4분
- **되돌리는 법**: 없음(읽기 전용 확인).

### 6-6. `3-MAC-FULLSCREEN` — 맥 실제 Claude 앱 전체 화면 위 F1 캡처
- **준비물**: Mac, `/Applications/Shookshok.app`, Claude 데스크톱 앱
- **단계**:
  1. Claude 데스크톱 앱을 왼쪽 위 초록 버튼(또는 `⌃⌘F`)으로 **macOS 전체 화면(별도 Space)**으로 전환한다(개인 대화 대신 빈 새 대화 창 사용).
  2. **`F1`**(또는 설정한 바로 가기 키)을 누른다.
  3. 정지 화면이 Claude 전체 화면 창 아래로 깔리지 않고 **맨 위로 즉시 올라오는지**, 마우스를 움직이면 강조가 뜨고 클릭 확정 → `Enter` 복사가 정상 동작하는지 확인한다.
- **기대 결과**: Claude 앱의 화면 보호기 층(1000) 위에서 슉쇽 정지 화면(`CGShieldingWindowLevel`)이 맨 위를 유지하며 클릭·복사까지 정상 통과.
- **결과를 적을 곳**: 진척 `3-MAC-FULLSCREEN` (`docs/progress/progress.json`)
- **걸리는 시간**: 약 3분
- **되돌리는 법**: Claude 앱 전체 화면을 `Esc` 또는 `⌃⌘F`로 원래 창 크기로 복원한다.

### 6-7. `4.8` — 판서 섬·펜 색 고리·MiniMap 외관 및 맥 휠 확대 눈 확인(`4.4` 맥 휠 포함)
- **준비물**: Mac 및 Windows PC 각각, 슉쇽 실행
- **단계**:
  1. `⌥1`(Mac) / `Alt+1`(Windows)로 판서 모드로 들어간다.
  2. **판서 섬 확인**: 상단 판서 섬(펜 색 6개·도구·굵기·배율)이 선명하게 보이는지 확인한 뒤, **마우스를 움직이지 않고 4초간 기다려** 섬이 흐리게(약 40%) 물러나는지 본다.
  3. **커서 비켜 감**: 물러난 섬 위로 커서를 가져가면 섬이 커서를 피해 이동하거나 반응하는지 확인한다.
  4. **펜 색 고리·휠 확대·MiniMap**:
     - 펜 색을 바꿔(예: `R`, `B`, `G`) 커서 주위 **펜 색 고리** 색상이 일치하는지 본다.
     - 마우스 휠(맥은 트랙패드 두 손가락 스크롤 또는 마우스 휠)을 위로 올려 **첫 휠 `×1.75` → 연속 확대**와 오른쪽 아래 **`MiniMap` 위치 지도** 외관·주황 뷰포트 사각을 눈으로 확인한다.
     - 확대 상태에서 가장자리로 커서를 밀어 이동하고 **우클릭(손 모드 이동) → 좌클릭(펜 복귀)**을 확인한다.
- **기대 결과**: 캡처 제외 창이라 스크린숏에 안 찍히던 판서 섬(물러남·비켜 감)·MiniMap·맥 실제 휠 확대가 어긋남·잘림·깜빡임 없이 동작.
- **결과를 적을 곳**: 진척 `4.8` (`docs/progress/progress.json`) + [docs/qa/2026-11-28/mac-screen-check.md](../../qa/2026-11-28/mac-screen-check.md) (`#19`·`#21`)
- **걸리는 시간**: 약 5분
- **되돌리는 법**: `Esc`로 판서를 나간다.

### 6-8. `5.5` — 확대 섬·44 px 커서 주황 후광·MiniMap 외관 눈 확인
- **준비물**: Mac 및 Windows PC 각각, 슉쇽 실행
- **단계**:
  1. `⌥2`(Mac) / `Alt+2`(Windows)로 실시간 확대 모드를 연다.
  2. 상단 **확대 섬**(제목·현재 배율 `×2.0`·단축키 안내), 커서를 따라다니는 **44 px 주황 후광**, 오른쪽 아래 **112×70 `MiniMap`**(모니터 이름 + 주황 뷰포트)의 외관과 선명도를 눈으로 확인한다.
  3. 휠로 `×2.0` ~ `×8.0` 사이를 오가며 확대된 화면 안에 확대 섬·후광·MiniMap이 **이중으로 확대되어 찍히지 않는지**(캡처·돋보기 원본 제외) 확인한다.
- **기대 결과**: 44 px 주황 후광·112×70 MiniMap·확대 섬이 어긋남이나 이중 비침 없이 깔끔하게 표시됨.
- **결과를 적을 곳**: 진척 `5.5` (`docs/progress/progress.json`)
- **걸리는 시간**: 약 3분
- **되돌리는 법**: `Esc` 또는 `⌥2`/`Alt+2`로 실시간 확대를 종료한다.

### 6-9. `6.4` — 맥 F3 창·범위 녹화 빨간 네 귀 꺾쇠 위치 눈 확인
- **준비물**: Mac, `/Applications/Shookshok.app`, 텍스트 편집기 빈 창
- **단계**:
  1. 텍스트 편집기 빈 창을 띄우고 **`F3`**을 누른 뒤 **범위 선택**으로 창 크기 근처를 잡아 10초 녹화하면서 빨간 네 귀 꺾쇠 위치·녹화 섬(맥박 빨간 점)·메뉴 막대 빨간 점을 눈으로 확인한다.
  2. 다시 `F3`을 눌러 이번엔 **창 클릭(창 녹화)**을 선택해 녹화를 시작한다.
  3. 녹화 중 텍스트 편집기 창을 드래그해 옮기거나 크기를 바꾸고, 저장된 MP4를 재생해 **녹화 영상 안에 빨간 꺾쇠와 섬이 0 px도 찍히지 않았는지** 확인한다.
- **기대 결과**: 맥 창·범위 녹화에서 빨간 네 귀 꺾쇠가 대상 모서리를 정확히 감싸며 이동을 따라가고, 저장된 MP4 영상에는 꺾쇠·섬이 전혀 찍히지 않음.
- **결과를 적을 곳**: 진척 `6.4` (`docs/progress/progress.json`)
- **걸리는 시간**: 약 4분
- **되돌리는 법**: `F3`으로 녹화를 중지하고 시험용 MP4 파일을 삭제한다.

### 6-10. `M13` — 맥 `⌥2` 실시간 확대 부드러움 눈 확인
- **준비물**: Mac, `/Applications/Shookshok.app`, 움직이는 화면(또는 스크롤할 긴 문서/웹 페이지)
- **단계**:
  1. 문서/영상이 움직이는 상태에서 **`⌥2`**를 눌러 실시간 확대를 켠다.
  2. 마우스/트랙패드로 1× ~ 8× 배율을 부드럽게 오가고, 커서를 화면 네 구석으로 빠르게 움직여 따라가기(지연·끊김·프레임 튐 체감)가 자연스러운지 눈으로 확인한다.
  3. 확대 중 `⌥1`을 눌러 바로 판서로 넘어가지는지도 함께 본다.
- **기대 결과**: 커서 따라가기·배율 변경 시 끊김이나 멀미감 없이 부드럽게 동작하고 `⌥1` 전환 즉시 연결됨.
- **결과를 적을 곳**: 진척 `M13` (`docs/progress/progress.json`)
- **걸리는 시간**: 약 3분
- **되돌리는 법**: `Esc`로 종료한다.

---

## 부록 — 남은 항목: 에이전트가 한 것 · 남은 부분 · 경계 (2026-11-29 22:30)

| 항목 | 에이전트가 한 것 | 남은 부분 | 경계 |
| --- | --- | --- | --- |
| `3-REL-040` 0.4.0 | 맥·Windows 최종 빌드 5개를 비공개 초안에, 본문 확정, CI 통과 | 게시 | 외부 게시 — 사용자 승인 |
| `7.5` 릴리스 점검표 | 전 줄 현행화, 대표 검사, 통신 0·로그 카나리아(맥·Windows) | 게시 뒤 앱 안 업데이트 흐름 | 게시가 먼저(앱은 "최신" 릴리스만 봄) |
| 최종 맥 빌드 `9683203` 실기 | **끝남** — 게시된 app.zip(`868c40e7…`)이 이 빌드. 게시 뒤 0.3.2 → 0.4.0 자동 업데이트로 깔린 이 빌드에서 판 0.4.0·서명 검증·F1(화면 기록)·F2(손쉬운 사용)·트레이 평상/녹화 구별 확인(`6b31889`). 거기서 나온 N1·N2는 `e2956c7`에서 고침(0.4.1용) | 없음 | — |
| `2.6`·`6.3`·`6.5`·`M11` 잠금·절전 | 사건 메시지 주입 10/10(W47), 미완성 녹화 복구 | 실제 잠금·절전·모니터 분리·UAC 보안 화면 | 잠금 해제 비밀번호, 깨우기·케이블은 물리 조작, UAC 승인 |
| `M15` 맥 녹화 소리 | 13초·10분·창 녹화, 정지 화면 길이 고침, 섬·꺾쇠 안 찍힘 | 소리와 화면 입 모양 맞음 | 주변 소리 마이크 녹음(사생활) — 사용자 허락 |
| `3f-win-cases` RB-13 | 16/17종·287점 기준선, 새 장면 2차 85% | 관리자 권한 작업 관리자 위 사례 | UAC 승인 |
| `6.5.1` 창 고정 | 고정·풀기 100회, 4K·FHD 실기 | PowerToys 조합·관리자 창 | PowerToys 미설치(설치 허락), UAC 승인 |
| `3b-dpi` | 200%·100% 실측 12개 | 125%·150% 배율 | 시스템 설정 바꾸기 — 사용자 허락 |
| `7.7` 디자인 관문 | S07·S10·S11·S15·S17 실측 통과 | S13 동작·투명도 줄이기·고대비 | 시스템 설정 바꾸기 — 사용자 허락 |
| `M5` | 알림 센터 창 위 F2 통과 | 알림 배너가 떠 있을 때 | 스크립트 알림 허용(시스템 설정) — 사용자 허락 |
| `4.2` 펜 지연 | 작업 PC 대리 측정 p95 8.3 ms(W45) | 학교 PC 전자칠판·실제 펜 | 그 장소·기기 |
| `7.1` 벤치 | 작업 PC M1·첫 강조·대기·인식 전부 | 학교 PC M1~M10·학교망 | 그 장소·기기 |
| `0.4c` 아이콘 | 18조합 대비·구별 계산 통과(X10), Windows 실측 | 16 px 눈 검사 3명 | 사람의 지각 |
| `R2-CAP` | 합성 16/16, 가림 장면 앞 창·뒤 단추 적중 | 가린 둥근 그림의 남은 변 | 고치면 가림 계약(R2-CAP-2)이 깨짐 — 제품 결정 |
| `D1`·`D5`·`D6` 스토어 | 등록 설명·처리방침·로고·스크린숏 12장 | 신분증 인증·제출·winget | 계정·신분증·외부 심사 |
| `D11`→`D8`·`D3`·`D9`·`D10` 서명 | 릴리스 CI 초록, 신청서·서명 정책 초안, 무서명 MSIX | 신청 제출, 서명 MSIX 설치·업데이트·재시작 | 외부 심사·서명 인증서 |
