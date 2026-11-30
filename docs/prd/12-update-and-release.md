# 12. Windows·macOS 배포 채널 및 인앱 자동 업데이트 고도화 PRD

- **문서 상태**: **v2 고도화판** (Phase 0~1 `v1.0.0` GitHub 공개 · Partner Center 인증 제출 완료 · **Phase 1.5 고속 알림 주기 및 무결함 스케줄러 설계 확정**)
- **최초 작성일**: `2026-11-30` · **v2 고도화일**: `2026-12-01`
- **기준 커밋**: `8393918` (`v1.0.0` `139415f` GitHub 정식 공개 · Microsoft Partner Center `9P6TXTXNCL95` `Submission 1` 인증 제출 완료 후속, SignPath Foundation 1차 미승인 보류 반영)
- **선행·연관 문서**: [11-distribution.md](11-distribution.md) · [13-function-keys.md](13-function-keys.md) · [msix-packaging.md](../store/msix-packaging.md) · [RELEASE-RULES.md](../release/RELEASE-RULES.md) · [runbook-1.0.0.md](../release/runbook-1.0.0.md) · [signpath/README.md](../release/signpath/README.md) · [signpath/policy.md](../release/signpath/policy.md)
- **비교 참조**: `D:\vibecoding\Tidy-Task-Local` (`src-tauri/src/app_update.rs`, `scripts/release-build.mjs`, `scripts/release-verify.mjs`, `scripts/lib/updaterRelease.mjs`)
- **교차 검토 반영**: Claude Opus 5.5 (`xhigh`) 1차 아키텍처 검토 + Astra 6.2 (`xhigh`) 코드·정책 교차 검수 통합 + Phase 1.5 업데이터·스케줄러 전수 코드 감사(`B-01`~`B-13`) 반영

---

## 1. 목적 · 4대 목표 · 범위 · 코드 기준 전제

### 1.1 최우선 가치 및 4대 목표
- **최우선 가치**: **사용자 편의성**(수동 재다운로드·설치 과정 소거, **새 판 출시 직후 빠른 체감 발견**)과 **배포 안정성**(서명 무결성·학교망 호환·수업 방해 0·장애 시 기존 앱 보존).
- **4대 목표**:
  1. **SmartScreen 무경고/최소화 배포**: 일반 사용자는 **Microsoft Store(첫날부터 SmartScreen 0)** 를 1순위 공식 서명 채널로 사용하고, 직접 배포 파일은 초기 무서명(`minisign` 무결성 검증 + 인앱 자동 업데이트로 MotW 미부착)으로 운영하다가 추후 SignPath 재신청 승인(또는 공인 CA 확보) 시 Authenticode 코드 서명을 추가한다.
  2. **학교 PC 등 전 환경 호환성**: 관리자 권한 없음(`currentUser`), 동일 공용 NAT IP(50~300대 동시 부팅), 조직 루트 TLS 검사 프록시, PowerShell 제한, Store/AppInstaller 차단, 복원 솔루션(C: 매일 초기화) 환경에서 모두 정상 동작한다.
  3. **Microsoft Store 동시 배포**: Microsoft Store Policy 10.2를 준수하기 위해 Store 빌드에서 외부 자체 업데이터 코드를 컴파일 단계부터 완전히 제외한다.
  4. **인앱 푸시 알림 & 원클릭 자동 진행**: 실행 직후(**5~15초** 이내)와 정기 주기(**1시간**)·절전 복귀 시점에 새 버전을 신속히 감지하되 수업·발표·녹화 중에는 방해하지 않고, 준비된 시점에 기존 업데이트 팝업을 띄워 변경 내역 확인 → 다운로드 → 검증 → 자동 설치·재시작까지 인앱에서 완료한다. 초기 우선 배포 사용자도 추후 공인 서명판(SignPath 재신청 승인 등)으로 수동 재다운로드 없이 자동 승계된다.

### 1.2 범위 및 비목표 (Non-Goals)
- **범위에 포함**:
  - *(Phase 0~1 · 완료)* Windows `win-exe` 인앱 자동 업데이트 백엔드 구현 및 기존 `UpdateFloatingWindow.svelte` 연결
  - *(Phase 0~1 · 완료)* Store MSIX vs NSIS `.exe` 빌드 경계 분리(`exe-updater` Cargo feature) 및 동시 설치 감지·충돌 방지
  - *(Phase 0~1 · 완료, Phase 2 보류)* `screen-ink` 전용 `minisign` 이중 서명 CI 파이프라인(SignPath Authenticode는 재신청 승인 후 Phase 2 연계)
  - *(Phase 0~1 · 완료)* `latest-win-exe.json` 정적 피드 스키마 및 `scripts/release-verify.mjs` 자동 검증 스크립트
  - *(Phase 1.5 · 신규)* **고속 업데이트 알림 주기(시작 5~15초 · 재실행 쿨다운 3분 · 정기 1시간 · 절전 복귀/잠금 해제/`update.auto` 재활성화 감지 · 부팅 오프라인 백오프)**
  - *(Phase 1.5 · 신규)* **무결함 통합 단일 스케줄러 상태 머신(`Condvar` 기반 재귀 스레드 제거), 활성 다운로드/준비 상태 보호 가드, 수업 방해 방지 가드(`PopupGate`), `X`/`Esc` 세션 억제 vs `"오늘은 그만"` 스누즈 계약 분리**
  - *(Phase 1.5 · 신규)* **`If-None-Match`(`304 Not Modified`) + `Retry-After` 백오프 기반 학교 NAT 트래픽 최적화, macOS `curl` 하드닝, `settings.json` 쓰기 최소화 및 내보내기/초기화 격리, UI·개인정보 처리방침 동기화**
- **비목표 (명시적 제외)**:
  - **업데이트 알림 UI 재설계 및 추가 알림 층 신설 금지**: `UpdateFloatingWindow.svelte` · `updatePopup.js` · `UpdateSnapshot` 계약과 모양은 그대로 재사용하며, 별도의 3층 알림(상단 배너·트레이 배지 등)은 신설하지 않는다. *(단, 초기 초안에 있던 "수업 방해 방지 가드 비목표" 조항은 v2에서 해제한다 — 알림 주기를 5~15초·1시간으로 앞당긴 환경에서는 수업·발표·전체화면·보안 데스크톱·온보딩 중 팝업 침입 차단이 필수 안전 요건이므로 Phase 1.5 **`PopupGate`로 P0 승격**한다.)*
  - **Direct MSIX (`.appinstaller`) 신규 공개 영구 동결**: 실사용자가 0명이고 이중 설치·학교 차단 리스크가 크며, 2026-11-30 SignPath 1차 미승인으로 심사 증거 유지 필요도 종료되어 신규 공개를 중단한다(공개 Draft 미첨부).
  - **Portable ZIP 자동 자기 교체(1단계 제외)**: 1단계·1.5단계에서는 새 버전 알림·검증된 ZIP 다운로드·기존 `data\` 보존 안내까지만 제공한다(자기 교체는 Phase 3 `W3-1`).

### 1.3 코드에서 확인한 필수 전제 (v1.0.0 실물 + Phase 1.5 전수 감사 반영)
1. **`v1.0.0`(`139415f`)까지 Phase 0~1 구현·리허설·공개 완료**:
   - Windows `win-exe` / `win-portable` 백엔드(`crates/ink-platform-windows/src/updater/`, `crates/tauri-plugin-screen-ink/src/update/windows.rs`), Store 컴파일 격리(`exe-updater` feature), `release:verify`가 구현되었고, Windows 인앱 업데이트 7/7 리허설 및 macOS `0.4.0 → 1.0.0` DR 일치 업데이트 실기를 통과했다.
   - `v1.0.0`이 GitHub(`releases/tag/v1.0.0`, `latest`)에 정식 공개되었으며, Microsoft Partner Center(`9P6TXTXNCL95`, `Submission 1`)에 Store MSIX 제출·사전 처리(`인증 중`)가 완료되었다.
2. **공개 `v0.4.0` Windows 사용자는 1회 수동 갱신 불가피**:
   - `v0.4.0`의 비패키지 업데이터는 `latest-win.json`에서 `.msix`만 허용하므로 어떤 피드를 올려도 NSIS `.exe`로 자동 승계할 수 없다.
   - **`latest-win.json`은 앞으로도 영구 미게시**하여 `0.4.0` 사용자가 별개 MSIX 앱으로 이중 설치되지 않도록 막고, `0.4.0` 사용자에 한해 새 설치본(`v1.0.0`+) 1회 덮어쓰기(같은 `identifier` · `%APPDATA%\Shookshok` 설정 보존)를 안내한다.
3. **`latest-mac.json` 하위 호환 유지**:
   - 기존 맥 클라이언트는 `notes: Vec<String>`으로 파싱한다(`crates/ink-platform-macos/src/updater.rs`). `latest-mac.json`은 추가 필드만 허용하고 기존 `notes` 배열 형식을 깨뜨리지 않는다.
4. **개인정보 처리방침·UI 문구·주기 일치 동기화 필수**:
   - `updateUi.autoSub`와 `site/privacy/index.html` §4, `docs/store/privacy-policy.{ko,en}.md` §4는 Phase 1.5에서 확인 주기(`1시간` 등)를 당길 때 실제 동작과 함께 동기화해야 한다.
5. **Phase 1.5 전수 코드 감사에서 확인된 선결 결함 13건 (`B-01` ~ `B-13`)**:
   - `v1.0.0` 코드는 macOS `FIRST_DELAY = 600초(10분)` + `EVERY = 24시간` 및 Windows `MIN_AUTO_CHECK_INTERVAL_SECS = 20시간` + `22~26시간` 루프를 기준으로 작성되어 있어, 단순 상수 축소만 하면 **macOS 무한 재귀 스레드 누수(`B-01`), 활성 다운로드/준비 상태 덮어쓰기(`B-02`), Windows 수업/전체화면 중 팝업 침입 및 포커스 탈취(`B-03`), `X`/`Esc` 닫기 후 반복 재팝업 루프(`B-04`), 부팅 직후 오프라인 실패 시 장시간 침묵(`B-05`), 절전 복귀 미감지(`B-06`), 학교 NAT `429` 재시도 폭주(`B-07`), 매 주기 `settings.json` 쓰기/백업 회전 및 미래 시계 역행 영구 차단(`B-08`), macOS `auto=false` 수동 확인 거부(`B-09`), macOS `curl` 하드닝 누락(`B-10`), 수동 `[지금 확인]` 드롭(`B-11`), 온보딩 충돌·내부 키 내보내기 유출(`B-12`), UI/개인정보 문구 불일치(`B-13`)** 가 발현한다. → **§9의 단일 통합 스케줄러 아키텍처로 일괄 차단한 뒤 주기를 단축한다.**

---

## 2. 배포 채널 전략 · 단일 설치 형태 · 공존 정책

### 2.1 채널별 설치 형태 및 역할 (3트랙 + macOS)

| 우선순위 | 채널 | 사용자 설치 형태 | SmartScreen | 업데이트 주체 | 주 대상 환경 |
|---|---|---|---|---|---|
| **1순위 (일반·Store 허용 학교)** | **Microsoft Store MSIX** | **Store 링크 클릭 1번**(ZIP·`.bat`·인증서 설치 불필요) | **첫날부터 0** (Microsoft 서명) | **Microsoft Store(OS) 전담** (앱 내 외부 통신 0) | 개인 PC, Store 열리는 학교 PC, AppLocker가 사용자 폴더 실행을 막는 PC |
| **1순위 대체 (Store 차단 학교·직접 공유)** | **NSIS `.exe` (`currentUser`)** *(당분간 무서명 + `minisign` · 추후 SignPath 재신청 승인 시 Authenticode 추가)* | **단일 `.exe` 더블클릭 1번**(무관리자, ZIP·`.bat` 불필요) | 최초 웹 다운로드 시 평판 누적 필요 → **인앱 업데이트 시 0** | **인앱 자동 업데이트** (`win-exe` 채널, `latest-win-exe.json`) | Store/AppInstaller 차단 학교 PC, 관리자 권한 없는 교실 PC, 파일 직접 전달 |
| **3순위 (예외·공용 PC)** | **Portable ZIP** *(당분간 무서명 + `minisign` · 추후 SignPath 재신청 승인 시 내부 PE 서명)* | ZIP 압축 해제 후 `Shookshok.exe` 실행(`data\` 폴더 저장) | 최초 웹 다운로드 시 평판 누적 필요 | 1단계: **인앱 알림·내역·검증 ZIP 다운로드** + `data\` 보존 안내 | 복원 솔루션 PC(C: 매일 초기화 → D:/USB 운용), 설치 금지 PC |
| **동결** | Direct MSIX (`.appinstaller`) | — | — | **신규 공개 영구 동결** | 실사용자 0명 및 SignPath 1차 미승인(2026-11-30). 공개 Draft 첨부 제외 |
| **macOS** | **로컬 고정 서명 `.dmg` / `.app.zip`** | DMG 드래그 설치 / 인앱 `.app.zip` 자동 교체 | 자체 서명 1회 허용 | 기존 `latest-mac.json` + 동일 DR 검증 교체 유지 | Apple Silicon Mac (로컬 `Shookshok Self Sign` 인증서 필수, CI ad-hoc `-` 배포 금지) |

#### Microsoft Store(MSIX) 단일 파일/단일 클릭 구조 확인
- **개발자 측**: Partner Center에 **`shookshok_<버전>_x64_store.msix` 단일 파일 1개만** 업로드한다(ZIP·`.bat`·인증서 동봉 불필요). Store 인증 통과 시 Microsoft가 자체 인증서로 서명해 배포한다.
- **사용자 측**: 웹페이지나 안내 링크(`ms-windows-store://pdp/?productid=<StoreID>`)를 누르면 Microsoft Store에서 `[설치]` 1번으로 완료된다. 다운로드 파일에 SmartScreen 경고가 뜨지 않으며, 제거 시 패키지 가상화 영역까지 깔끔하게 정리된다.
- **직접 배포(NSIS `.exe`) 측**: Store가 막힌 학교 PC에서도 ZIP이나 `.bat` 없이 `Shookshok_<버전>_x64-setup.exe` **단일 `.exe` 1개**만 받아 실행하면 관리자 권한 없이 현재 사용자 계정에 설치되고, 이후 업데이트는 인앱에서 자동 처리된다.

### 2.2 Store ↔ NSIS 동시 설치 충돌 방지 (P0)
- `tauri-plugin-single-instance 2.5.5`는 Windows에서 Tauri `identifier`(`com.ssamuniverse.shookshok`) 기반으로 단일 mutex와 숨은 창 이름을 생성한다(`apps/screen-ink/src-tauri/src/lib.rs`).
- 단순히 채널별로 mutex 이름을 분리하면 Store판과 NSIS판이 동시에 떠서 전역 단축키(`F1` 등)·로그인 자동 시작·설정 쓰기가 충돌한다.
- **충돌 방지 규칙**:
  1. 한 Windows 사용자 세션에서는 트레이·전역 단축키 소유자를 1개로 유지한다.
  2. 중복 실행 콜백 처리 전에 **실행 중 채널(`MsixStore` vs `Unpackaged`)과 새로 실행된 채널을 판별**하여, 서로 다른 채널이 이미 실행 중이면 충돌 안내를 띄우고 기존 창 제어만 위임한다.
  3. 앱 시작 시 반대 채널 설치 흔적(`%LOCALAPPDATA%\Packages\<Store PFN>` ↔ `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Shookshok`)을 1회 확인해 둘 다 설치되어 있으면 *"두 판이 함께 설치되어 있어 하나만 남기는 편이 좋아요"* 안내를 표시한다.
  4. 비패키지 실행 중 `Shookshok.portable`이 없더라도, **같은 폴더의 `uninstall.exe` 존재 + `HKCU` 제거 레지스트리 `InstallLocation` 일치**가 확인될 때만 NSIS 자동 설치 대상으로 판정한다(ZIP을 임의로 풀어 쓴 `.exe`는 알림+공식 배포 페이지 안내만 제공).

---

## 3. 인앱 업데이터 기술 아키텍처 (`win-exe` 백엔드 + Store 컴파일 격리)

### 3.1 Microsoft Store Policy 10.2 컴파일 경계 분리
- Cargo feature `exe-updater`(기본값 `off`)를 `apps/screen-ink` → `crates/tauri-plugin-screen-ink` → `crates/ink-platform-windows` 전체로 전파한다.
  - **Store MSIX 빌드**: `exe-updater` 없이 빌드(별도 `CARGO_TARGET_DIR` 또는 명시적 `-ExePath`로 NSIS 빌드와 절대 섞이지 않게 분리).
    - 외부 피드 URL, HTTP 클라이언트(`reqwest`), `minisign-verify`, 다운로드·검증·NSIS 실행 모듈, 자동 스케줄(`update::schedule`), IPC 명령(`update.check`/`install`/`relaunch`), `update.auto` 설정 토글이 **Store 바이너리에 컴파일되지 않는다.**
    - 현재 `crates/tauri-plugin-screen-ink/src/update.rs`가 `ink_platform_windows::updater::local_date`를 참조하는 의존성은 공용 날짜 유틸(`crates/ink-platform-windows/src/time.rs` 등)로 분리한다.
    - Store 판 설정 화면(`GeneralPage.svelte`)에는 `"Microsoft Store에서 업데이트를 관리해요"` 안내와 현재 설치 버전만 표시하고 `update.auto` 토글·GitHub 링크는 숨긴다.
    - `#[cfg(all(feature = "store-build", feature = "exe-updater"))]` 조합은 `compile_error!`로 차단한다.
  - **NSIS/Portable 빌드**: `--features exe-updater` 활성화.
  - **도메인 모델 정리**: `crates/ink-domain/src/package.rs`의 `UpdateBackend`를 `Store | NsisInstaller | PortableGuide | NoticeOnly`로 재정의하고, `update_backend(channel, storage_mode, is_nsis_install)`로 판정한다.

### 3.2 다운로드 · 무결성 검증 · 안전 적용 계층 (`exe-updater` 전용)

1. **인프로세스 스트리밍 다운로드 (`reqwest` + `native-tls` + `system-proxy`)**
   - `curl.exe`·PowerShell 자식 프로세스 스폰을 제거하고, `exe-updater` feature 내부에 `reqwest = { default-features = false, features = ["native-tls", "system-proxy"] }`를 사용한다.
   - Windows Schannel(`native-tls`) + `system-proxy`를 쓰므로 학교가 GPO로 배포한 조직 루트 인증서와 시스템 프록시 설정을 그대로 따른다.
   - **안전 가드**:
     - 피드 응답 상한 256 KB, 설치본/ZIP 스트리밍 상한 64 MB
     - 연결 타임아웃 10초, 조각 읽기 타임아웃 30초(느린 학교망에서 정상 다운로드 보호), 즉시 취소 토큰(`update.hide`/`cancel`)
     - 매 리디렉션마다 `https://` + 허용 호스트(`github.com`, `objects.githubusercontent.com`, `release-assets.githubusercontent.com`)만 통과
     - `Cache-Control: no-cache`, 일반 User-Agent(`Shookshok-Updater`, 버전·기기 식별자 미포함), `Retry-After` 존중 및 제한적 지수 백오프

2. **이중 무결성 검증 (피드 서명 + 자산 서명 + Authenticode)**
   - **① 피드 서명 검증**: `latest-win-exe.json`과 동반 서명 `latest-win-exe.json.minisig`를 내려받아 **소스에 내장된 `screen-ink` 전용 minisign 공개키 2개(현재 키 `K1` + 예비 키 `K2`)** 로 검증한 뒤에만 JSON을 파싱하고 UI에 표시한다.
     - 피드 trusted comment 형식: `shookshok|win|feed|<release_seq>|<version>`
     - 단조 증가 검증: `version > current_version` 및 `release_seq > last_seen_seq`, `now <= expires_at` 확인.
   - **② 자산 무결성 검증**: 내려받은 `.exe`/`.zip`의 `size` · `SHA-256` + `assets.<target>.signature`(minisign) 검증.
     - 자산 trusted comment 형식: `shookshok|win|<target>|<version>|<filename>` → 구판 재전송·자산 바꿔치기·다운그레이드 차단.
   - **③ Authenticode 검증 (PowerShell 제거)**: `WinVerifyTrust`(`windows` 크레이트 `Win32_Security_WinTrust`)를 직접 호출해 `return == 0`, 신뢰 체인 유효, 타임스탬프 존재, **허용 서명 키/지문 집합**을 함께 확인한다(Subject 문자열 단독 판정 금지).
   - **④ Authenticode 강제 정책 (보류 — 추후 SignPath 재신청 승인 등 공인 CA 확보 시 활성화)**:
     - 2026-11-30 SignPath 1차 미승인에 따라 당분간 비서명 다리판(`minisign` + `SHA-256` 검증, `require-authenticode` off)으로 운영한다.
     - 추후 SignPath 재신청 승인(또는 공인 CA 확보) 후 첫 정식 서명판부터 컴파일 타임 기능(`require-authenticode`)을 켜서 **서명판 → 무서명판 하향을 영구 차단**한다.
     - 무서명 다리판에서 서명판으로 넘어갈 때는 서명된 피드의 `"authenticode_policy": "required"`를 검증해 전환한다. 이후 `WinVerifyTrust` 실패, 인증서 조회 오류 시 즉시 중단한다.

3. **확인 주기 · 기존 팝업 연동 · 안전 적용 순서**
   - **확인 주기 (Phase 0~1 `v1.0.0` 기준선 → Phase 1.5 목표 주기, 상세는 §9 참조)**:
     - `v1.0.0` 기준선: Windows `10~45초` 시작 지연 + `20시간` 재실행 쿨다운 + `22~26시간` 루프, macOS `600초(10분)` 시작 지연 + `24시간` 루프.
     - **Phase 1.5 목표 주기 (`v1.0.1`+ 대상)**: 양 OS 공통 **앱 시작 후 `5~15초`**(Windows `10~15초` 무작위 지터 / macOS `5~10초` 무작위 지터) 뒤 첫 확인, **재실행 최소 쿨다운 `3분(180초)`**, 실행 중 **정기 주기 `1시간` (`54~66분` 무작위 지터)**, 절전 복귀/잠금 해제 **`10~20초` (`15분` 최소 재확인 가드)**, `update.auto` OFF→ON 재활성화 **`3초`**, 부팅 직후 오프라인 백오프 **`+30초 → +2분 → +10분`**.
     - `update.auto = false`일 때는 양 OS 모두 자동 확인 통신 0을 유지하되, 설정 › 일반의 `[지금 확인]` 수동 클릭은 `update.auto` 상태 및 쿨다운과 무관하게 즉시 확인을 허용한다(단, Store 판은 안내 섬만 표시).
   - **기존 `UpdateFloatingWindow.svelte` 연동 및 수업 방해 방지 (`PopupGate`)**:
     - 새 판이 확인되면 **§9.5의 `PopupGate`(모드·전체화면·보안 데스크톱·온보딩/키테스트 비활성) 및 억제 규칙(세션 닫기 `SessionDismiss` · 당일 `"오늘은 그만"` `update.snooze`)** 을 통과했을 때만 기존 `UpdateSnapshot`(`channel: "win-exe"`/`"win-portable"`/`"mac-app"`, `notes.highlights`/`changes`, `size_bytes`, `release_url`)을 발행해 `UpdateFloatingWindow.svelte`를 연다.
     - `"오늘은 그만"` 클릭 시 `update.snooze`에 오늘 지역 날짜(`YYYY-MM-DD`)를 저장해 오늘 자정 전까지 자동으로 띄우지 않고, 창 닫기(`X`/`Esc`)는 현재 앱 세션에서 동일 버전 이하의 재팝업을 억제한다.
     - **Portable 판(`channel: "win-portable"`)** 은 1단계·1.5단계에서 다운로드·minisign/SHA-256 검증까지 수행한 뒤 `reveal_path` + `data\` 보존 안내를 표시한다.
   - **NSIS 안전 적용 및 저널 복구 (`update.inflight`)**:
     1. `[지금 업데이트]` 클릭 → 스트리밍 다운로드·서명 검증 진행률(`screen-ink://update`) 발행.
     2. 검증 통과 후 `[지금 다시 시작하여 적용]` 클릭 시:
        - 활성 판서·녹화 파일 저장이 진행 중이면 완료/종료 확인 후 진행
        - `ink-store`로 `settings.pre-<from>.json` 백업 생성
        - `update.inflight = { from, to, target_exe, notes, attempts }` 저장
        - 전역 단축키 해제 → 훅·트레이 아이콘 정리 → 설정 flush
     3. **설치 위치 밖 임시 경로의 적용 실행기(또는 NSIS `/P /UPDATE /R`)** 가 기존 앱 프로세스 핸들이 완전히 종료되길 기다린 뒤 NSIS 설치기(`"path\to\setup.exe" /P /UPDATE /R`, 경로 반드시 따옴표 감싸기)를 실행하고 현재 앱은 `app.exit(0)`으로 종료한다.
        - Tauri `2.12.6` 기본 NSIS 템플릿의 `/UPDATE`는 일반 덮어쓰기 시 기존 제거 단계를 건너뛰어 `%APPDATA%\Shookshok` 데이터를 보존한다(단, `v0.4.0` 위 덮어쓰기는 실기 게이트에서 직접 검증한다).
     4. **재실행 후 검증**: 새 앱 시작 시 `update.inflight` 확인 → `현재 버전 == to`이고 채널·경로가 정상이면 저널 정리(선택적으로 1회 완료 알림), `현재 버전 == from`이면 실패 안내(`다시 시도` / `공식 배포 페이지`). **같은 대상판에서 2회 연속 실패 시 자동 제안을 멈추고** 기존 앱은 정상 작동시킨다(복원 솔루션 PC 무한 루프 방지).

---

## 4. 정적 피드 스키마 (`latest-win-exe.json`) & 학교 NAT 대응

- **`api.github.com` 완전 금지**: 학교 공용 NAT IP는 비인증 REST API 한도(IP당 시간당 60회)에 즉시 걸리므로, 오직 GitHub Releases 정적 CDN 주소만 사용한다.
  - 피드 URL: `https://github.com/djqanrudgns12/screen-ink/releases/latest/download/latest-win-exe.json`
  - 피드 서명 URL: `https://github.com/djqanrudgns12/screen-ink/releases/latest/download/latest-win-exe.json.minisig`
- **긴급 중단 & 롤포워드**: 문제 판 발견 시 `gh release edit <직전 태그> --latest`로 추가 확산을 즉시 멈춘다. 이미 올라간 PC는 항상 상위 패치판으로 롤포워드한다(다운그레이드 금지).
- **Mac 피드 동시 유지**: Windows 전용 패치를 `latest`로 올리더라도, 직전 유효 `latest-mac.json`(기존 불변 Mac ZIP 태그 URL 가리킴)을 해당 릴리스에 함께 첨부해 Mac 업데이터 404를 방지한다.

```json
{
  "schema": 1,
  "product": "shookshok",
  "os": "windows",
  "release_seq": 10,
  "version": "1.0.1",
  "pub_date": "2026-12-15T00:00:00Z",
  "expires_at": "2027-06-15T00:00:00Z",
  "min_inapp_version": "0.5.0",
  "authenticode_policy": "required",
  "notes": [
    "!F1 스마트 캡처 정확도를 높였어요",
    "!4K 판서 복사·저장 멈춤을 없앴어요",
    "학교 PC 인앱 자동 업데이트 안정성을 개선했어요"
  ],
  "notes_en": [
    "!Improved F1 smart-capture accuracy",
    "!Eliminated 4K draw copy/save UI stalls",
    "Improved in-app auto-update reliability on school PCs"
  ],
  "release_url": "https://github.com/djqanrudgns12/screen-ink/releases/tag/v1.0.1",
  "assets": {
    "nsis-x64": {
      "filename": "Shookshok_1.0.1_x64-setup.exe",
      "url": "https://github.com/djqanrudgns12/screen-ink/releases/download/v1.0.1/Shookshok_1.0.1_x64-setup.exe",
      "size": 7123456,
      "sha256": "<64-hex>",
      "signature": "<minisign-sig>"
    },
    "portable-x64": {
      "filename": "Shookshok_1.0.1_x64-portable.zip",
      "url": "https://github.com/djqanrudgns12/screen-ink/releases/download/v1.0.1/Shookshok_1.0.1_x64-portable.zip",
      "size": 6987654,
      "sha256": "<64-hex>",
      "signature": "<minisign-sig>"
    }
  }
}
```
*(규칙: `notes`는 `FeedNotes`와 호환되도록 `!` 접두사 포함 `string[]` 또는 `{ highlights, changes }` 객체 모두 지원하되, `latest-mac.json`은 반드시 기존 `string[]` 유지. `latest-win.json`은 영구 미게시.)*

---

## 5. SignPath + minisign 이중 서명 · 키 관리 · CI/CD 파이프라인

### 5.1 불변 서명 순서 규칙 (P0)
> **① Store MSIX(무서명, `exe-updater` 미포함) 빌드 → ② EXE 빌드(`--features exe-updater`) → ③ 패치된 내부 앱 PE + 제거기(`!uninstfinalize`) + 포터블 내부 PE SignPath 서명 → ④ 외부 NSIS `setup.exe` SignPath 서명 → ⑤ SignPath 서명이 끝난 최종 바이트에 `minisign` 서명 및 `latest-win-exe.json` 생성·서명**

- **왜 내부 PE까지 반드시 서명해야 하는가**:
  - Tauri `2.12.6` 번들러는 NSIS 포장 시 `screen-ink.exe`를 인플레이스 패치한 뒤 끝나면 원본을 복원한다. 바깥 `setup.exe`만 SignPath로 서명하면 사용자가 실제로 실행하는 설치 폴더 안 `Shookshok.exe`는 무서명으로 남아 Smart App Control(SAC)·학교 EDR 차단 위험이 남고, 내부 PE 기준 Authenticode 강제도 작동할 수 없다.
  - 따라서 SignPath 승인 직후 ① `windows.signCommand` 훅 연동 또는 ② 패치된 PE + `!uninstfinalize` 분리 서명 후 `makensis` 실행 방식 중 SignPath Foundation 출처 검증·제3자 NSIS 플러그인 DLL 미서명 약관에 맞는 경로를 확정·검증한다.
  - `minisign`은 반드시 SignPath 서명이 모두 끝난 최종 바이트에 적용해야 한다(순서가 바뀌면 PE 서명 시 파일 해시가 바뀌어 전 사용자 `BAD_SIGNATURE` 발생).

### 5.2 단일 게시 파이프라인 (`.github/workflows/release-msix.yml` 고도화)
1. **`build-win-store` (`v*` 태그 푸시)**:
   - `exe-updater` 없이 별도 타깃 디렉터리에 빌드 → `package-msix.ps1 -Channel store` → `store-msix` 산출물.
   - **바이너리 격리 검사**: 생성된 exe에 `latest-win-exe.json`, `releases/latest/download`, `reqwest` 업데이터 문자열 0건 확인.
2. **`build-win-exe` (`v*` 태그 푸시)**:
   - `--features exe-updater`로 빌드 → 내부 PE 서명(활성 시) → NSIS `setup.exe` + `package-portable.ps1` 포터블 ZIP 생성.
   - *(2026-11-30 SignPath 1차 미승인으로 심사 증거 유지 목적이 종료되었으므로, Direct MSIX 아티팩트 단계는 공개 Draft에서 계속 제외하고 추후 CI 정리 시 제거 또는 선택화 검토.)*
3. **`sign-authenticode` (`vars.SIGNPATH_ENABLED == 'true'`)**:
   - `wait-for-completion-timeout-in-seconds`를 수동 승인 대기 시간에 맞게 명시(현재 미지정으로 인한 CI 타임아웃 방지). 서명 필수 빌드에서 실패 시 즉시 중단.
4. **`mac-signed-input` (로컬 Mac 고정 서명 유지)**:
   - 로컬 Mac 키체인(`Shookshok Self Sign`)으로 빌드한 `.app.zip`/`.dmg` 사용. `scripts/mac-build-dmg.sh`에서 DR 불일치 시 경고 대신 즉시 실패로 종료.
   - CI의 macOS `ad-hoc(-)` 빌드는 검증 전용 아티팩트로만 남기고 릴리스에는 절대 첨부하지 않는다.
5. **`sign-feeds` (GitHub Environment `release-signing`: 승인자 필수 + `v*` 태그 제한)**:
   - Authenticode 기대 상태 검증(서명판=`Valid`+타임스탬프, 다리판=`NotSigned`, 혼재 금지) → 최종 자산 minisign 서명 → `docs/release/notes-<v>.md`에서 ko/en 노트 추출 → `latest-win-exe.json`(+`.minisig`) · `latest-mac.json` · `SHA256SUMS.txt` 생성.
6. **`attach-draft` → `release:verify --draft` → 사람 수동 Publish → `release:verify --live`**:
   - 단일 Draft에 모든 플랫폼 자산이 모였을 때만 검증 후 수동 Publish.

### 5.3 `screen-ink` 전용 minisign 키 운영 규칙
- `D:\vibecoding\Tidy task key`는 절대 재사용하지 않고, 오프라인 PC에서 **`screen-ink` 전용 minisign 키쌍 2개(현재 `K1`, 예비 `K2`, 암호 보호)** 를 새로 발급한다.
- **보관**:
  - `K1` 개인키: GitHub Environment `release-signing` Secret 1곳 + 서로 다른 물리 오프라인 매체 2곳에 암호화 백업(암호는 별도 비밀번호 관리자).
  - `K2` 개인키: CI에 등록하지 않고 오프라인 매체에만 보관.
  - `K1`·`K2` **공개키 2개**는 첫 업데이터 탑재판부터 소스에 상수로 내장한다.
- **교체·폐기**: `K1` 분실/유출 시 `K2`로 서명 전환하고, 새 앱 버전에서 `K1`을 명시적으로 폐기(영구 동시 허용 금지). 연 1회 백업 복호화·서명 복구 훈련 실시.

---

## 6. 세부 구현 계획 (Phase 0 ~ Phase 3 WBS)

### 버전 및 출시 현황 (2026-12-01 기준)
- **`v1.0.0` (`139415f`)**: **A안 확정·공개 완료 (`2026-11-30`)** — Windows NSIS/Portable 인앱 업데이터, Store 컴파일 격리, `release:verify --live v1.0.0`, Windows 7/7 리허설, macOS `0.4.0 → 1.0.0` 실기 검증, GitHub 정식 릴리스 공개, Microsoft Partner Center `Submission 1` 인증 제출 완료.
- **`v1.0.1`+ (Phase 1.5 대상)**: §9의 **고속 업데이트 알림 주기 및 무결함 통합 스케줄러(`W1.5-1`~`W1.5-7`)** 를 적용한 첫 패치판으로 배포한다. 이미 공개된 `v1.0.0` 사용자가 기존 주기(`macOS 10분` / `Windows 10~45초 + 20시간 쿨다운`)로 한 번 갱신하면 이후부터 즉시 고속 주기로 동작한다.
- **`Phase 2` (SignPath 재신청 승인 시)**: 공인 Authenticode 서명판(`v1.1.0` 등)으로 승계.

### Phase 0: 심사 정합성 & 선행 정리 (완료 · 2026-11-30)

| ID | 상태 | 작업 항목 | 대상 파일 | 세부 내용 및 완료 기준(DoD) |
|---|---|---|---|---|
| **W0-1** | **완료** | 개인정보·신청 문구 일치 정정 | `site/privacy/index.html`, `docs/store/privacy-policy.ko.md`, `docs/store/privacy-policy.en.md`, `docs/release/signpath/README.md` | ① Store 판 = 통신 0, ② NSIS/Portable/Mac = `update.auto` 켜짐 시 정적 피드만 조회(끄면 통신 0), ③ 구 주소 `latest-win.json`·`curl.exe` 문구 현행화, ④ `gh-pages` 재발행 *(Phase 1.5 `W1.5-6`에서 "하루 한 번 → 1시간마다" 재동기화)* |
| **W0-2** | **완료** | 공개 Draft 첨부 안전장치 | `.github/workflows/release-msix.yml`, `scripts/release-win.ps1` | 공개 Draft에서 무서명 Direct MSIX·`.appinstaller`·무서명 Store MSIX 및 `latest-win.json` 제외 |
| **W0-3** | **완료** | 전용 minisign 키 발급·백업 | (오프라인 생성, 소스에 공개키만 상수 등록) | `K1`/`K2` 키쌍 생성, 오프라인 백업 2곳 + GitHub `release-signing` Environment 생성(승인자 필수, `v*` 태그 제한) |

### Phase 1: `win-exe` 백엔드 · Store 격리 · 검증 도구 구현 (완료 · `v1.0.0` `139415f`)

| ID | 상태 | 작업 항목 | 대상 파일 | 세부 내용 및 완료 기준(DoD) |
|---|---|---|---|---|
| **W1-1** | **완료** | Store 컴파일 경계 분리 | `apps/screen-ink/src-tauri/Cargo.toml`, `crates/tauri-plugin-screen-ink/Cargo.toml`, `crates/ink-platform-windows/Cargo.toml`, `crates/ink-domain/src/package.rs`, `crates/ink-platform-windows/src/lib.rs`, `crates/tauri-plugin-screen-ink/src/update.rs` | `exe-updater` feature 전파(기본 off), `time.rs` 분리, Store+`exe-updater` `compile_error!` 가드, `UpdateBackend` 재정의. `#12` Store PE 외부 업데이터 문자열 0건 실측 통과 |
| **W1-2** | **완료** | `win-exe` 다운로드·검증·NSIS 적용 구현 | `crates/ink-platform-windows/src/updater/` (`mod.rs`, `feed.rs`, `fetch.rs`, `verify.rs`, `keys.rs`, `apply_nsis.rs`), `crates/tauri-plugin-screen-ink/src/update/windows.rs` | `reqwest(native-tls, system-proxy)` 스트리밍 다운로드, 피드 `.minisig` + 자산 `SHA-256`/minisign 검증, `WinVerifyTrust`, `settings.pre-<from>.json` 백업 + `update.inflight` + `/P /UPDATE /R`, Portable ZIP 안내 구현 |
| **W1-3** | **완료** | 기존 팝업 UI 연결 & Store↔NSIS 공존 | `crates/tauri-plugin-screen-ink/src/update/windows.rs`, `crates/tauri-plugin-screen-ink/src/lib.rs`, `packages/ink-ui/src/lib/screens/GeneralPage.svelte`, `crates/ink-domain/src/settings.rs` | `UpdateFloatingWindow.svelte` 연결, 초기 주기(`10~45초` + `20h`/`24±2h`), Store↔NSIS 중복 감지, Store 화면 토글 숨김 구현 *(고속 주기·무결함 스케줄러 고도화는 Phase 1.5에서 대체)* |
| **W1-4** | **완료** | 로컬 Mac DR 강제 & 단일 게시 준비 | `scripts/mac-build-dmg.sh`, `crates/ink-platform-macos/src/updater.rs`, `docs/release/notes-1.0.0.md` | `mac-build-dmg.sh` DR 불일치 하드 에러화, Mac `file://` 테스트 격리, `0.4.0 → 1.0.0` 실기 권한 유지 확인 |
| **W1-5** | **완료** | 릴리스 운영 규칙 & 자동 검증 스크립트 | `docs/release/RELEASE-RULES.md`, `scripts/release-verify.mjs`, `package.json` | `npm run release:verify` (`--draft` / `--live`) 구현 및 `v1.0.0` 검증 통과 |
| **W1-6** | **완료** | `v1.0.0` 리허설·GitHub 공개·Store 제출 | `docs/release/runbook-1.0.0.md` | Windows `#12` 7/7 인앱 업데이트 리허설·Portable 스모크 통과, GitHub `v1.0.0` 정식 공개, Partner Center `Submission 1` 인증 제출 완료 |

### Phase 1.5: 고속 업데이트 알림 주기 · 무결함 통합 스케줄러 고도화 (`v1.0.1`+ 대상 · 설계 확정)

> **목표**: `B-01`~`B-13` 결함을 원천 차단한 상태에서 **시작 5~15초 · 재실행 쿨다운 3분 · 정기 1시간(±10%) · 절전 복귀 10~20초** 알림 체계를 양 OS에 무결함 적용한다. (상세 설계·상태 머신·가드는 **§9** 참조)

| ID | 작업 항목 | 대상 파일 | 세부 내용 및 완료 기준(DoD) | 결함 대응 |
|---|---|---|---|---|
| **W1.5-1** | 순수 스케줄러 상태 머신 · `PopupGate` · `SessionDismiss` 도메인 코어 구현 | `crates/tauri-plugin-screen-ink/src/update/scheduler.rs` *(신규)*, `crates/tauri-plugin-screen-ink/src/update.rs` | ① OS 비종속 순수 `SchedulerCore`(`SchedulerEvent` → `Vec<SchedulerAction>`) 구현, ② `UpdateLifecycle`(`Idle` / `Checking` / `Available` / `Downloading` / `Verifying` / `Ready` / `Applying` / `Error`) 및 활성 상태 덮어쓰기 가드, ③ `PopupGate`(모드·전체화면·보안 데스크톱·온보딩·키테스트·세션닫기·당일스누즈), ④ 오프라인 부팅 백오프(`+30s → +2m → +10m`) 및 `429 Retry-After` 백오프 계산, ⑤ 결정적 시계 주입 단위 시험 ≥ 15개 통과 | `B-01`~`B-06`, `B-08`, `B-11` |
| **W1.5-2** | 단일 `Condvar` 스케줄러 스레드 & 시스템 이벤트·`Mode`·온보딩 배선 | `crates/tauri-plugin-screen-ink/src/update.rs`, `crates/tauri-plugin-screen-ink/src/update/windows.rs`, `crates/tauri-plugin-screen-ink/src/lib.rs`, `crates/ink-platform-macos/src/window.rs` *(또는 `events.rs`)* | ① macOS `offer()` 재귀 `std::thread::spawn` 완전 제거(단일 `Condvar` 루프로 통합), ② `SystemEvent::Resume` / `Unlock` · `update.auto` OFF→ON · `Mode::Idle` 복귀 · `onboarding.done` 완료 시 스케줄러에 이벤트 전달, ③ `PopupGate` 5조건 연결(macOS 전경 전체화면 감지 포함) 및 `X`/`Esc` 시 `SessionDismiss(version)` 기록, ④ 창 이미 존재 시에만 `open_window()`가 포커스 요청하거나 수업 비활성 확인 후 표시, ⑤ `MANUAL_PENDING` 승격 플래그 연결 (`#!exe-updater` Store 스텁 제외 유지) | `B-01`, `B-02`, `B-03`, `B-04`, `B-06`, `B-11`, `B-12` |
| **W1.5-3** | 네트워크 · `If-None-Match`(`304`) · `429` 백오프 & macOS `curl` 하드닝 | `crates/ink-platform-windows/src/updater/fetch.rs`, `crates/ink-platform-windows/src/updater/mod.rs`, `crates/ink-platform-macos/src/updater.rs`, `crates/tauri-plugin-screen-ink/src/update/windows.rs` | ① 메모리 전용 `VerifiedFeedCache` 도입(서명 검증을 통과한 응답의 `ETag`·파싱 결과만 보관, `manual` 및 `expires_at` 초과 시 우회), ② Windows `reqwest::Client` 스케줄러 수명 동안 재사용(연결 풀 유지) + `304 Not Modified` 시 `.minisig` 재다운로드 생략 + `429`/`503` `Retry-After` 최대 `300초` 존중, ③ macOS `curl`에 `--connect-timeout 10` · `-H "Cache-Control: no-cache"` · `--max-filesize 262144` · `If-None-Match` (`-D` 헤더 덤프) · `SCREEN_INK_UPDATE_FEED` 로컬 테스트 지원 · `CANCEL_DOWNLOAD` 시 `child.kill()` 즉시 중단 추가, ④ macOS `update.auto == false`여도 수동 `[지금 확인]` 허용 | `B-07`, `B-09`, `B-10` |
| **W1.5-4** | 설정 영속성 · 디스크 쓰기 최소화 · 시계 역행 복구 · 내보내기/초기화 격리 | `crates/ink-domain/src/settings.rs`, `crates/ink-app/src/package.rs`, `crates/ink-app/src/service.rs`, `crates/tauri-plugin-screen-ink/src/update/windows.rs` | ① `lastCheckAt`은 메모리 우선 유지 + 저장 주기 쓰로틀(`≥ 15분` 경과 또는 `lastReleaseSeq` 상승 시에만 `settings.json` 기록)로 `JsonFileStore::rotate_backup()` 불필요 회전 차단, ② `prev > now + 60` 미래 시계 역행 감지 시 즉시 허용 및 `lastCheckAt` 갱신, ③ `export_file()`/`preview_import()`에서 내부 운영 키(`update.lastCheckAt`·`lastReleaseSeq`·`inflight`·`coexistenceNotified`·`snooze`) 제외, ④ `reset_all()`에서 `onboarding.done`과 함께 `update.lastReleaseSeq`·`update.inflight` 보존 | `B-08`, `B-12` |
| **W1.5-5** | 온보딩·F1 키테스트 보호 & `[지금 확인]` UI 상태 동기화 | `crates/tauri-plugin-screen-ink/src/lib.rs`, `packages/ink-ui/src/lib/screens/GeneralPage.svelte`, `packages/ink-ui/src/lib/screens/ShortcutsPage.svelte` | ① `first_run` 온보딩 중 또는 `FKeyVerifyCard` 테스트 활성 중 `PopupGate` 보류(종료 직후 대기 중인 업데이트 표시), ② `GeneralPage.svelte`의 `[지금 확인]` 클릭 후 `screen-ink://update` 또는 확인 완료 섬 수신/타임아웃 시점까지 진행 표시 유지(1ms 조기 해제 제거) | `B-11`, `B-12` |
| **W1.5-6** | UI 문구 · 개인정보 처리방침 · 코드 주석 동기화 | `packages/ink-ui/src/lib/i18n/areas/update-ui.{ko,en}.json`, `packages/ink-ui/src/lib/i18n/{ko,en}.json`, `site/privacy/index.html`, `docs/store/privacy-policy.{ko,en}.md`, `crates/ink-domain/src/settings.rs`, `crates/tauri-plugin-screen-ink/src/lib.rs` | `"하루 한 번"`/`"once a day"` 문구를 **`"1시간마다"` / `"Checks every hour · No network use when off"`** 로 일괄 현행화(`gh-pages` 재발행 포함) | `B-13` |
| **W1.5-7** | 자동 회귀 시험 · Store 격리 확인 · 양 OS 실기 검증(`G-CAD-1`~`G-CAD-8`) | `crates/tauri-plugin-screen-ink/`, `crates/ink-platform-windows/`, `crates/ink-platform-macos/`, `scripts/release-verify.mjs` | §8.3 `G-CAD-1`~`G-CAD-8` 전수 통과 + `release:verify --check-store-pe` 0건 재확인 + `cargo test --workspace` / `npm test` 통과 | 전체 |

### Phase 2: *(보류)* SignPath 재신청 승인(또는 공인 CA 확보) 전환 & 내부 PE 서명

> **보류 사유 (2026-11-30)**: SignPath Foundation 1차 신청이 대외 인지도 부족으로 미승인되어, Phase 1의 무서명 NSIS(`minisign` 검증) + Microsoft Store 1순위 전략으로 먼저 운영하며 인지도를 확보한 뒤 재신청 승인 시점에 Phase 2를 착수한다.

| ID | 작업 항목 | 대상 파일 | 세부 내용 및 완료 기준(DoD) |
|---|---|---|---|
| **W2-1** | 내부 PE·제거기→외부 NSIS 서명 파이프라인 | `.github/workflows/release-msix.yml`, `scripts/package-portable.ps1` | SignPath 재신청 승인(또는 공인 CA 확보) 후 Secrets/Variables 등록(`SIGNPATH_ENABLED=true`), `wait-for-completion-timeout-in-seconds` 설정, 내부 PE + 제거기 + 포터블 내부 PE + 외부 `setup.exe` 순차 서명 확정, **서명 완료 바이트에 minisign 서명** |
| **W2-2** | Authenticode 강제 정책 활성화 | `crates/ink-platform-windows/Cargo.toml`, `crates/ink-platform-windows/src/updater.rs` | `require-authenticode` feature 활성화 + 허용 서명 키/지문 고정 + 타임스탬프 검증. 서명판에서 무서명판 하향 시도 시 `WinVerifyTrust` 거부 확인 |
| **W2-3** | 무서명판 → 서명판 승계 검증 & 전면 전환 | — | 기존 Phase 1 배포판에서 정식 서명판으로 원클릭 자동 승계 + 후속 서명판 연속 갱신 검증 후 Store(1순위) + 서명 NSIS(2순위) 전환 |

### Phase 3: 후속 고도화 (선택)

| ID | 작업 항목 | 세부 내용 |
|---|---|---|
| **W3-1** | Portable 쓰기 가능 볼륨 자기 교체 | 읽기 전용 USB가 아닌 로컬 쓰기 가능 경로에서 `data\` 제외 페이로드 교체 + `single-instance` 전 `--wait-pid` 대기 |
| **W3-2** | 학교 GitHub 차단 대비 거울 피드 | `ink.ssamuniverse.com/update/latest-win-exe.json` 미러 추가(피드·자산 모두 minisign 서명으로 보호되므로 거울 신뢰 불필요) |
| **W3-3** | CI 종단 업그레이드 자동 시험 | Windows 러너에서 구판 무인 설치 → 로컬 시험 피드로 갱신 → 재실행 버전·설정 보존 확인 |

---

## 7. 릴리스 운영 규칙(`RELEASE-RULES.md`) & `release:verify` 규격

`npm run release:verify -- --draft <tag>` 및 `--live <tag>`는 아래 8개 항목을 모두 통과해야 종료 코드 `0`을 반환한다.

1. **버전 일관성**: 태그(`vX.Y.Z`) · `tauri.conf.json` · `package.json` · 피드 `version` · 자산 파일명 일치, 직전 Latest 대비 단조 증가(`release_seq` 증가), MSIX 4번째 자리 `0`.
2. **자산 완비·금지 목록**:
   - 필수: `Shookshok_<v>_x64-setup.exe`, `Shookshok_<v>_x64-portable.zip`, `latest-win-exe.json`, `latest-win-exe.json.minisig`, `Shookshok_<v>_aarch64.app.zip`, `Shookshok_<v>_aarch64.dmg`, `latest-mac.json`, `SHA256SUMS.txt`.
   - **금지(존재 시 실패)**: 공개 Draft 내 `latest-win.json`, 무서명 Direct `.msix`, `.appinstaller`, Store 제출용 무서명 `.msix`.
3. **하위 호환 피드 검사**: `latest-mac.json`이 `0.4.0` 맥 파서 규칙(`notes: Vec<String>`, `releases/download/v<v>/`, 64자리 hex sha256)을 통과하는지 검사.
4. **이중 무결성 검증**: 실제 자산을 내려받아 `size` · `SHA-256` · **소스에 내장된 공개키(`K1`/`K2`)** 로 피드·자산 minisign 서명 및 trusted comment(`shookshok|win|...`) 검증.
5. **Authenticode & 내부 PE 검증**: 서명 릴리스(`SIGNPATH_ENABLED=true`)에서는 NSIS 설치기뿐 아니라 **실제 무인 설치 후 설치 경로의 `Shookshok.exe` · `uninstall.exe` · 포터블 ZIP 내부 `Shookshok.exe`** 의 Authenticode `Valid` + 타임스탬프 + 허용 서명 키 일치 확인. 비서명 다리판에서는 전부 미서명 일관성 확인(혼재 금지).
6. **Store 격리 검증**: `store.msix`를 열어 내부 PE에 `latest-win-exe.json`, `exe-updater`, `reqwest` 등 외부 업데이터 문자열·의존성 0건 및 Partner Center Identity·Publisher 일치 확인.
7. **포터블 구성 검증**: 포터블 ZIP 내부 `Shookshok.exe`, `Shookshok.portable`, `LICENSE` 3종 존재 확인.
8. **라이브 확인(`--live`)**: Publish 직후 비인증 요청(`api.github.com` 미사용)으로 `releases/latest/download/latest-win-exe.json`과 `latest-mac.json` 모두 HTTP 200·내용 일치 확인.

---

## 8. 필수 실기 검증 게이트 & 핵심 리스크 대응표

### 8.1 출고 전 필수 실기 게이트 (8개)
| 게이트 | 통과 기준 |
|---|---|
| **1. 최초 설치·학교 호환성** | 관리자 권한 없는 표준 계정에서 Store 설치, 브라우저 다운로드 NSIS 설치, 압축 해제 Portable 실행 통과. 한글·공백 경로, WebView2 있음/없음(오프라인 학교 PC 고려), Store·AppInstaller·PowerShell 차단 조합 확인 |
| **2. SmartScreen·SAC·EDR** | 브라우저 다운로드(MotW 유지) 파일로 Store 경고 0, Smart App Control 켠 Win11 및 학교 보안 솔루션에서 설치·첫 실행·업데이트·제거 결과 기록 |
| **3. 업그레이드 연속성** | 공개 `v0.4.0` 위 1회 덮어쓰기 → `다리판 → 리허설판 → 첫 SignPath 서명판 → 후속 서명판` 과정에서 수동 재다운로드 0회, UAC 0회, 설정·단축키·자동 시작·바로가기 보존, 서명판의 무서명 후속판 거부 확인 |
| **4. 학교 NAT·프록시·복원 PC** | 동일 NAT 다수 기동 시 `api.github.com` 호출 0·시각 분산 확인, 조직 루트 TLS 검사·시스템 프록시·오프라인·C: 복원 PC에서 무한 재설치 루프 0 |
| **5. 데이터 보호·저널 복구** | 설정 백업(`settings.pre-<from>.json`) 및 `update.inflight` 기록 후 정상 재시작·실패 복구(2회 실패 시 자동 제안 중단) 확인 |
| **6. 무결성·위변조 차단** | 변조 공개키·잘못된 trusted comment·만료 피드·하향 버전·잘린 파일·폐기 인증서 실행 0회 |
| **7. Store 격리·공존** | 최종 Store MSIX 내부 PE 검사 + 자동/수동/IPC 호출 모두 외부 통신 0건, Store↔NSIS 양방향 동시 설치 시 채널 안내·단축키 소유자 1개 확인 |
| **8. Mac DR/TCC·동시 게시** | 기존 로컬 서명 Mac 앱에서 새 로컬 서명 ZIP 적용 후 DR·번들 버전·화면 기록/손쉬운 사용 권한 유지, ad-hoc 후보 거부, Windows 단독 패치에서도 Mac 피드 200 OK 확인 |

### 8.2 핵심 리스크 & 대응 요약
| 리스크 | 결과 | 대응 |
|---|---|---|
| 바깥 `setup.exe`만 SignPath 서명 | 내부 `Shookshok.exe` 무서명 → SAC 차단·래칫 불가 | Phase 2에서 내부 PE·제거기→외부 NSIS 순차 서명 + 빌드 정책 고정 |
| SignPath 서명 전 minisign 생성 | 파일 바이트 변경으로 전원 `BAD_SIGNATURE` | 파이프라인 순서 고정 + `release:verify` 4번 검증 |
| `minisign` 비밀키 분실/유출 | 전 사용자 자동 업데이트 고립 또는 위변조 위험 | `K1`+`K2` 공개키 2개 내장, 오프라인 백업 2곳, 환경 승인자 제한, 명시적 키 폐기 |
| Windows 단독 릴리스 시 Mac 피드 누락 | 구형 Mac 업데이터 404 | 단일 Draft 정책 + 직전 유효 `latest-mac.json` 동반 유지 + `release:verify` 차단 |
| `latest-win.json` 실수로 게시 | `0.4.0` 사용자가 별개 MSIX 앱으로 이중 설치 | `latest-win.json` 영구 미게시, 새 피드 `latest-win-exe.json` 분리 + `release:verify` 금지 목록 검사 |
| SignPath 수동 승인 대기 타임아웃 | CI 워크플로 실패 | `wait-for-completion-timeout-in-seconds` 명시 |

### 8.3 Phase 1.5 자동 시험 & 실기 검증 게이트 (`G-CAD-1` ~ `G-CAD-8`)

| 게이트 | 검증 방법 | 통과 기준 |
|---|---|---|
| **G-CAD-1. 앱 시작 즉시 알림** | Windows NSIS/Portable + macOS 실기 & 단위 시험(`SCREEN_INK_UPDATE_DELAY_SECS=0` 결정적 재현) | ① 양 OS 모두 시작 `5~15초` 안에 첫 확인 실행, ② `3분(180초)` 이내 재실행 시 자동 확인 생략, ③ `3분` 경과 후 재실행 시 즉시 확인, ④ `v1.0.0` 이후 버전 게시 환경에서 실행 직후 팝업 노출 확인 |
| **G-CAD-2. 스레드 누수·상태 덮어쓰기 0** | 순수 스케줄러 단위 시험 + 로컬 HTTP 목 시뮬레이션 | ① `"오늘은 그만"` 스누즈/모드 비유휴 상태가 `10회` 이상 연속 반복돼도 스케줄러 스레드 수는 `1개`로 불변(재귀 스폰 `0`), ② `Downloading`/`Verifying`/`Ready`/`Applying` 중 정기 주기 도래 시 확인을 건너뛰어 `PENDING.verified_file`/`STAGED_MAC`이 소실되지 않음 |
| **G-CAD-3. 수업 방해 0 (`PopupGate`)** | Windows·macOS 실기 + 단위 시험 | ① `Mode::{Capture, Draw, LiveZoom, Recording}`, `fullscreen_app_active`, `secure_desktop`, `first_run` 온보딩, `FKeyVerifyCard` 테스트 중에는 백그라운드 다운로드 완료 후에도 팝업을 띄우지 않고 `UpdateAvailable`(대기)만 유지, ② 전 조건 해제(`Mode::Idle`) 직후 대기 팝업을 **정확히 1회**만 표시 |
| **G-CAD-4. 억제·스누즈 5×5 진리표** | `scheduler.rs` 단위 시험 25케이스 전수 검증 | `X`/`Esc` 닫기(`SessionDismiss`), `"오늘은 그만"`(`update.snooze`), 상위 버전(`v1.0.2 > v1.0.1`) 출시, 앱 재실행, 수동 `[지금 확인]` 조합에서 §9.5 진리표와 오차 0건 |
| **G-CAD-5. 오프라인 백오프 & 시스템 이벤트** | 로컬 서버 차단/복구 + `SystemEvent` 주입 시험 | ① 부팅 직후 오프라인 실패 시 `+30초 → +2분 → +10분` 백오프 후 성공 시 `1시간` 정기 주기 복귀, ② `SystemEvent::Resume`/`Unlock`(마지막 성공 확인 ≥ 15분 경과 시 `10~20초` 내 확인) 및 `update.auto` `false→true`(`3초` 내 확인) 동작 |
| **G-CAD-6. ETag `304` & `429` 백오프** | 로컬 HTTP 목(3-hop 302 리디렉션 · `ETag` · `429 Retry-After` 포함) | ① 유효 서명 통과 후 저장된 메모리 `ETag`로 `If-None-Match` → `304 Not Modified` 수신 시 `.minisig` 호출 0회, ② `expires_at` 초과 또는 수동 확인 시 조건부 헤더 미전송, ③ 미검증/변조 응답에서는 `ETag` 미저장, ④ `429 Retry-After: 120` 수신 시 `120초` 백오프(단, `max 300초`) |
| **G-CAD-7. 설정 쓰기 0 & 격리** | `ink-store`·`settings`·`package` 단위 시험 | ① 업데이트 없음/`304` 주기 반복 시 `settings.json` mtime 및 `revision` 증가 0(`lastCheckAt` 저장 쓰로틀), ② `lastCheckAt > now + 60` 미래 시계 역행 시 무한 차단 없이 즉시 복구, ③ `export_file()`/`preview_import()`에 `update.lastCheckAt` 등 내부 키 0건, ④ `reset_all()` 뒤 `lastReleaseSeq`/`inflight` 보존 |
| **G-CAD-8. 자원 예산 & Store 격리 & 문구 일치** | 학교 PC 기준선 + `release:verify` + i18n/HTML diff | ① 10분 대기 CPU 중앙값 `0%` 유지(§9.6 참조), ② Store MSIX 빌드(`!exe-updater`) PE에 외부 업데이터 문자열 0건, ③ `updateUi.autoSub` · `site/privacy/index.html` · `docs/store/privacy-policy.{ko,en}.md` 주기 문구 일치 |

---

## 9. 고속 업데이트 알림 주기 및 무결함 통합 스케줄러 상세 설계 (Phase 1.5)

### 9.1 배경 및 `v1.0.0` 체감 지연 원인

`v1.0.0` 출시 직후 실기 확인에서 **"앱을 켰을 때 업데이트 알림이 바로 뜨지 않는다"** 는 UX 결함이 확인되었다. 코드 근거로 본 지연 원인은 네 가지다.

1. **macOS `FIRST_DELAY = 600`초(10분) + `EVERY = 24시간`**: [crates/tauri-plugin-screen-ink/src/update.rs](../../crates/tauri-plugin-screen-ink/src/update.rs#L31-L36)에서 앱 실행 후 10분을 기다려야 첫 확인이 돌며, 실패하거나 놓치면 다음 자동 확인까지 24시간을 대기한다.
2. **Windows `MIN_AUTO_CHECK_INTERVAL_SECS = 20 * 3600`(20시간) 영속 쿨다운**: [crates/tauri-plugin-screen-ink/src/update/windows.rs](../../crates/tauri-plugin-screen-ink/src/update/windows.rs#L16) 및 `L134-L146`에서 `settings.json`의 `update.lastCheckAt`을 기준으로 **20시간 이내 재실행 시 자동 확인을 무조건 건너뛴다.** 새 릴리스가 나와도 사용자가 그날 안에 앱을 껐다 켜면 다음 날까지 팝업이 뜨지 않는다.
3. **절전·수면(`sleep`) 비인지 & 이벤트 미연동**: 교실 PC가 절전 상태에서 깨어나거나(`SystemEvent::Resume`) 화면 잠금이 풀려도(`Unlock`), 스케줄러 스레드는 커널 대기(`std::thread::sleep`)에 묶여 남은 20+시간을 그대로 기다린다.
4. **부팅 직후 오프라인 실패 시 장기 침묵**: `general.autostart = true`로 PC가 켜진 직후 Wi-Fi/인증 포털 연결 전 첫 확인이 실패하면, 다음 확인까지 정규 주기(Windows 22~26h, Mac 24h) 동안 재시도하지 않는다.

---

### 9.2 코드 전수 감사 기반 13대 결함·리스크 매트릭스 (`B-01` ~ `B-13`)

단순히 `FIRST_DELAY`나 `MIN_AUTO_CHECK_INTERVAL_SECS` 상수만 줄이면 **1시간·5~15초 주기에서 잠복 중이던 동시성·상태·UX·네트워크 결함 13건**이 즉시 드러난다.

| ID | 심각도 | 현행 코드 위치 | 결함 메커니즘 (주기를 앞당겼을 때의 파급) | Phase 1.5 해결 방향 |
|---|---|---|---|---|
| **B-01** | **P0** | `crates/tauri-plugin-screen-ink/src/update.rs:605-623`, `L577-601` | **macOS `offer()` 무한 재귀 스레드 누수**: `!Idle` 또는 `snooze`일 때 5분(`RETRY`)마다 새 `std::thread::spawn`으로 자기 자신을 재귀 호출한다. 1시간마다 새 `check()`가 돌면 이전 재귀 체인과 새 체인이 겹쳐 자정 직후 동일 팝업이 다중 발화하고 스레드가 누적된다. | 재귀 스폰 **전면 제거**, 단일 `Condvar` 스케줄러 상태 머신으로 통합 (`W1.5-1`, `W1.5-2`) |
| **B-02** | **P0** | `crates/tauri-plugin-screen-ink/src/update/windows.rs:158-231`, `update.rs:497-550` | **활성 다운로드/`ready` 상태 덮어쓰기**: 사용자가 `[지금 업데이트]`를 눌러 다운로드·검증 중이거나 `ready` 상태여도 **자동 확인**은 활성 상태 가드 없이 `fetch_available`/`check_once`를 다시 돌려 `*PENDING`을 새 `Arc`로 교체(`verified_file: None`, `Arc::ptr_eq` 실패)하거나 `*STAGED_MAC = None`으로 초기화한다. 주기 1시간에서는 다운로드 중 상태 유실 확률이 24배 증가한다. | `UpdateLifecycle` 상태가 `Downloading`/`Verifying`/`Ready`/`Applying`이면 자동 확인 **즉시 건너뛰기** (`W1.5-1`, `W1.5-2`) |
| **B-03** | **P0** | `crates/tauri-plugin-screen-ink/src/update/windows.rs:233-275`, `update.rs:355-364`, `ink-platform-macos/src/lib.rs:127-162` | **수업 방해 및 포커스 탈취**: Windows `offer()`는 `Mode::Idle`·`fullscreen_app_active()`·`secure_desktop()`을 전혀 검사하지 않고 즉시 `open_window()` + `set_focus()`를 부른다. macOS는 `MacProbe::fullscreen_app_active()`가 기본값 `false`다. 시작 5~15초·정기 1시간 주기가 되면 수업 판서·전체화면 PPT 중 팝업이 튀어나와 전경을 탈취한다. | 공통 `PopupGate` 5조건 + 이벤트 기반 `Idle` 복귀 시 1회 표시 + macOS 전경 전체화면 감지 구현 (`W1.5-2`) |
| **B-04** | **P0** | `crates/tauri-plugin-screen-ink/src/update.rs:339-345` | **`X`/`Esc`(`update.hide`) 닫기 후 매시간 재팝업 루프**: 창을 `X`/`Esc`로 닫아도 `update.snooze`가 저장되지 않아 1시간마다 `open_window()` + `set_focus()`가 반복 호출된다. 사용자는 하루에 수 차례 같은 팝업을 강제로 마주친다. | `SessionDismiss(version)` 도입 — `X`/`Esc`는 현재 세션 동안 **동일 버전 이하** 자동 재팝업만 억제 (`W1.5-1`, `W1.5-2`) |
| **B-05** | **P1** | `crates/tauri-plugin-screen-ink/src/update.rs:412-454` | **부팅 직후 오프라인 실패 시 1시간 침묵**: Wi-Fi 연결 전에 시작 확인이 실패하면 다음 1시간 주기까지 조용히 실패가 묻힌다. | 부팅 초기 네트워크 실패 전용 단기 백오프(`+30s → +2m → +10m`, 최대 3회) 후 정규 1시간 주기로 이행 (`W1.5-1`) |
| **B-06** | **P1** | `crates/tauri-plugin-screen-ink/src/lib.rs:3959-3978`, `update.rs:431, 450` | **절전 복귀·잠금 해제·설정 재활성화 미연동**: 교실 PC가 절전(`Suspend`) 후 다음 날 아침 깨어나거나(`Resume`), 사용자가 `update.auto`를 켰을 때 `Condvar`를 깨우는 경로가 없어 최대 1시간을 허비한다. | `SystemEvent::{Resume, Unlock}`(`10~20초` 지연, `15분` 재확인 가드) 및 `update.auto` `false→true`(`3초` 지연) 스케줄러 이벤트 연결 (`W1.5-2`) |
| **B-07** | **P1** | `crates/ink-platform-windows/src/updater/fetch.rs:50-100`, `mod.rs:30-55` | **학교 NAT `429` 재시도 증폭**: ① 매번 `.json` + `.minisig` 2건 + 3-hop 리디렉션으로 요청량이 증가, ② `retry_delay_from`이 `Retry-After`를 최대 **10초**로 잘라 3회 즉시 재시도해 200대 NAT 환경에서 GitHub 레이트 리밋(`429`)을 오히려 증폭시킨다. ③ 매 확인마다 `Client::builder().build()`로 TLS 세션을 새로 연다. | 메모리 전용 `VerifiedFeedCache` + `If-None-Match` (`304 Not Modified`), `Retry-After` 최대 **300초** 존중 + 반복 실패 지터, `reqwest::Client` 재사용 (`W1.5-3`) |
| **B-08** | **P1** | `crates/ink-app/src/package.rs:47-53`, `crates/ink-store/src/lib.rs:179-196`, `update/windows.rs:134-146` | **`settings.json` 과도한 쓰기 & 시계 역행 영구 차단**: ① 변경 없는 1시간 확인마다 `lastCheckAt`을 디스크에 써 `JsonFileStore::rotate_backup()`(5분 주기)이 불필요하게 백업을 덮어쓴다(사용자 복구용 직전 정상 설정 백업 희석 위험). ② `unix_now().saturating_sub(prev)` 때문에 CMOS/NTP 시계가 잠깐 미래에 있었다가 돌아오면 `prev > now` 동안 자동 확인이 영구 차단된다. | `lastCheckAt` 메모리 우선 + 디스크 저장 쓰로틀(`≥ 15분` 또는 `lastReleaseSeq` 변경 시), `prev > now + 60` 미래 시각 감지 시 즉시 허용·자가 복구 (`W1.5-4`) |
| **B-09** | **P1** | `crates/tauri-plugin-screen-ink/src/update.rs:490-496` | **macOS `auto=false` 시 수동 `[지금 확인]` 거부**: Windows(`windows.rs:149`)·개인정보 처리방침은 자동 확인을 꺼도 `[지금 확인]` 1회 확인을 허용하지만, macOS는 `update.autoOff` 섬을 띄우고 차단해 OS 간 계약이 불일치한다. | macOS도 `!manual && !auto_on()`일 때만 자동 확인을 건너뛰어 수동 `[지금 확인]` 허용 (`W1.5-3`) |
| **B-10** | **P1** | `crates/ink-platform-macos/src/updater.rs:123-127, 200-260` | **macOS `curl` 하드닝·취소·테스트 환경변수 부재**: `fetch_feed`에 `--connect-timeout`, `Cache-Control: no-cache`, `--max-filesize`, `If-None-Match`, `SCREEN_INK_UPDATE_FEED`가 없고, 다운로드 중 사용자가 취소/스누즈해도 실행 중인 `/usr/bin/curl` 프로세스를 종료(`kill`)하지 못한다. | macOS `updater.rs`에 연결 타임아웃·캐시/크기 가드·ETag·`SCREEN_INK_UPDATE_FEED`·자식 프로세스 취소 플래그 추가 (`W1.5-3`) |
| **B-11** | **P2** | `crates/tauri-plugin-screen-ink/src/update.rs:505`, `windows.rs:166`, `GeneralPage.svelte:63-73` | **수동 `[지금 확인]` 조용한 드롭 & UI 1ms 완료 오인**: 1시간 주기 백그라운드 확인과 동시에 사용자가 `[지금 확인]`을 누르면 `CHECKING.swap(true)`에 걸려 아무 안내 없이 버려지며, `ACTION_CHECK`가 비동기 스레드만 띄우고 즉시 `Ok`를 반환해 설정 버튼 스피너가 1ms 만에 끝난다. | `MANUAL_PENDING` 승격 플래그 도입(진행 중인 확인 종료 시 UI 피드백/오류 알림 의무화) 및 UI 진행 상태 연동 (`W1.5-2`, `W1.5-5`) |
| **B-12** | **P2** | `crates/tauri-plugin-screen-ink/src/lib.rs:3933-3936`, `crates/ink-domain/src/settings.rs:234-236`, `crates/ink-app/src/service.rs:1664-1683` | **온보딩 충돌 & 내부 키 내보내기/초기화 결함**: ① 첫 실행 5~10초 직후 `FirstRunSheet`·F1 실기 테스트 중 업데이트 팝업이 겹쳐 `always_on_top` 창 충돌, ② `export_file()`이 `update.lastCheckAt`·`inflight`·`lastReleaseSeq`·`snooze`까지 내보내 다른 PC로 설정을 옮기면 쿨다운·저널까지 오염, ③ `reset_all()`이 `lastReleaseSeq`를 `0`으로 초기화해 순번 롤백 방어선이 풀림. | 온보딩/키테스트 `PopupGate` 포함, `export_file()` 내부 운영 키 제외, `reset_all()`에서 `lastReleaseSeq`/`inflight` 보존 (`W1.5-4`, `W1.5-5`) |
| **B-13** | **P2** | `packages/ink-ui/src/lib/i18n/areas/update-ui.{ko,en}.json`, `site/privacy/index.html`, `docs/store/privacy-policy.{ko,en}.md` | **고지 문구 불일치**: UI(`"하루 한 번 확인해요"`), 개인정보 처리방침(`"하루 한 번"`/`"once per day"`)과 실제 주기(`1시간마다`)가 불일치한다. | 주기 확정과 동시에 i18n · 개인정보 처리방침 · 주석 일괄 현행화 (`W1.5-6`) |

---

### 9.3 목표 알림 주기 및 트리거 정책표

> **설계 원칙**: GitHub Releases 정적 파일은 비인증 REST API(`api.github.com`, IP당 시간당 60회) 한도에 걸리지 않는 정적 CDN 자산이다. 그럼에도 `v1.0.0` 이상의 안정성과 학교 NAT(50~300대 동시 기동) 보호를 모두 만족시키기 위해 **앱 시작·절전 복귀는 즉각(초 단위)**, **정기 폴링은 1시간(지터 + ETag `304`)**, **오류/오프라인 백오프는 단계적 확장**으로 설계한다.

| 이벤트 / 트리거 | Windows (`exe-updater`) | macOS | 비고 및 가드 | Store판 (`!exe-updater`) |
|---|---|---|---|---|
| **앱 시작 첫 확인 (`Startup`)** | **10~15초** *(무작위 지터)* | **5~10초** *(무작위 지터)* | 개발·리허설 재현용 `SCREEN_INK_UPDATE_DELAY_SECS` 최우선 존중(허용 범위 `0..=3600`초 클램프, `0`초 즉시 실행 허용) | 비활성 (스텁 · 통신 0) |
| **재실행 최소 쿨다운 (`MIN_RELAUNCH_COOLDOWN`)** | **3분 (180초)** | **3분 (180초)** | 마지막 **성공** 확인(`lastCheckAt`) 기준. 양 OS 동일하게 메모리 + `settings.json` 쿨다운 적용, `prev > now + 60` 시 즉시 리셋 | 해당 없음 |
| **실행 중 정기 주기 (`Periodic`)** | **1시간** (`54~66분` 무작위) | **1시간** (`54~66분` 무작위) | `±10%` 지터로 200대 학교 NAT 동시 호출 분산 + `If-None-Match` (`304 Not Modified`) 적용 | 해당 없음 |
| **절전 복귀 / 화면 잠금 해제 (`Resume` / `Unlock`)** | **10~20초** 지연 | **10~20초** 지연 | 마지막 **성공** 확인 후 **15분(900초)** 이상 경과 시에만 수행 (`SystemEvent::{Resume, Unlock}` 수신 시 `Condvar` 즉시 기상) | 해당 없음 |
| **설정 재활성화 (`update.auto: false → true`)** | **3초** 지연 | **3초** 지연 | 자동 확인을 끈 채 지내다 다시 켠 순간 즉시 최신 여부 점검 | 해당 없음 |
| **부팅 직후 오프라인 백오프 (`BootRetry`)** | **+30초 → +2분 → +10분** | **+30초 → +2분 → +10분** | 시작 첫 확인이 네트워크/DNS/프록시 오류로 실패한 경우 최대 3회 단기 재시도(±20% 지터) 후 정규 1시간 주기 합류 | 해당 없음 |
| **서버 혼잡 백오프 (`429` / `5xx`)** | `Retry-After` (상한 **300초**) 또는 지수 백오프(`30s/60s/120s`) + 지터 | `Retry-After` (상한 **300초**) 또는 `30s/60s/120s` + 지터 | 단일 확인 내 3회 즉시 재시도 금지 → 다음 스케줄 대기 슬롯으로 양보 | 해당 없음 |
| **수동 `[지금 확인]` (`Manual`)** | **즉시** (쿨다운·스누즈·`auto` 무시) | **즉시** (쿨다운·스누즈·`auto` 무시) | 진행 중인 자동 확인과 겹치면 `MANUAL_PENDING` 승격해 결과/최신/오류 섬을 반드시 반환 | 안내 섬(`update.storeManaged`)만 표시 |

---

### 9.4 통합 스케줄러 아키텍처 & 상태 머신 (`scheduler.rs`)

기존처럼 플랫폼마다 `std::thread::spawn` 루프와 재귀 타이머를 따로 두지 않고, **`crates/tauri-plugin-screen-ink/src/update/scheduler.rs`** 에 OS 비종속 순수 상태 머신(`SchedulerCore`)을 두고, 실제 런타임에서는 **`Condvar` 기반 단일 상주 스레드 1개**만 띄워 모든 이벤트를 직렬 처리한다.

```mermaid
stateDiagram-v2
    [*] --> Idle : "앱 시작 · Startup(5~15s) 예약"
    Idle --> Checking : "Due 도달 / Manual / Resume·Unlock / AutoOn"
    Checking --> Idle : "최신 버전(NoUpdate) 또는 304 · 다음 1h 예약"
    Checking --> BootBackoff : "시작 직후 네트워크 실패(BootRetry 1~3회)"
    BootBackoff --> Checking : "+30s / +2m / +10m 백오프 만료"
    BootBackoff --> Idle : "3회 모두 실패 · 정규 1h 예약"
    Checking --> Available : "새 버전 발견(OfferedUpdate)"
    Available --> PopupOpen : "PopupGate 통과(Idle·비전체화면·비잠금·미억제)"
    Available --> Deferred : "PopupGate 차단(모드·전체화면·온보딩 등)"
    Deferred --> PopupOpen : "GateCleared(Mode::Idle 등) 이벤트 즉시 수신"
    Available --> Downloading : "사용자가 [지금 업데이트] 클릭"
    PopupOpen --> Downloading : "사용자가 [지금 업데이트] 클릭"
    PopupOpen --> Suppressed : "X/Esc 닫기(SessionDismiss) 또는 오늘은 그만(Snooze)"
    Downloading --> Verifying : "다운로드 100% 완료"
    Downloading --> Error : "네트워크 오류 · 취소 시 이전 Available 복귀"
    Verifying --> Ready : "SHA-256 · minisign · DR/Authenticode 통과"
    Verifying --> Error : "서명·해시 검증 실패"
    Ready --> Applying : "사용자가 [지금 다시 시작하여 적용] 클릭"
    Error --> Downloading : "사용자가 [다시 시도] 클릭"
    Applying --> [*] : "외부 적용기/NSIS 실행 후 app.exit(0)"
```

#### 핵심 상태·동시성 불변식 (7대 규칙)
1. **단일 스케줄러 스레드 + `Condvar` (스레드 누수 0)**:
   - macOS의 `offer()` 재귀 `std::thread::spawn`을 완전히 제거한다. 모든 타이머 계산(`next_check_at`, `boot_retry_count`, `backoff_until`, `dismissed_version`)은 `Mutex<SchedulerCore>` 안에서 관리하고, 스케줄러 스레드는 `Condvar::wait_timeout`으로만 대기한다.
   - `SystemEvent::Resume`, `SystemEvent::Unlock`, `update.auto` 변경, `Mode::Idle` 복귀, `onboarding.done` 완료, `Manual` 클릭 시 `condvar.notify_one()`으로 즉시 깨워 다음 동작을 결정한다.
2. **활성 작업 중 확인 금지 (`B-02` 원천 차단)**:
   - `UpdateLifecycle`이 `Downloading`, `Verifying`, `Ready`, `Applying` 중일 때는 **정기·재시작·복귀·수동 확인을 포함한 어떤 백그라운드 메타데이터 교체도 실행하지 않는다.**
   - 수동 `[지금 확인]`만 예외적으로 현재 진행 중인 팝업(`open_window`)을 다시 앞으로 띄운다.
   - Windows `PENDING`과 macOS `OFFERED_MAC`·`STAGED_MAC`은 확인 스레드가 **새 후보를 실제로 수신했고(non-`304`) + 현재 상태가 `Idle`/`Available`/`Error`일 때만** 원자적으로 교체한다.
3. **`MANUAL_PENDING` 승격 플래그 (`B-11` 해소)**:
   - 자동 확인이 이미 `Checking`을 수행 중일 때 사용자가 설정 › 일반에서 `[지금 확인]`을 누르면, 두 번째 네트워크 요청을 중복 발송하는 대신 `MANUAL_PENDING = true`를 세우고, 진행 중인 확인이 끝나면 `manual == true` 규칙(최신이면 `update.latest` 섬, 실패면 `update.failed` 섬, 새 판이면 억제 여부와 무관하게 `open_window()`)을 그대로 적용한다.
4. **지속적 오프라인·일시적 네트워크 실패 처리**:
   - 앱 시작 첫 확인이 실패한 경우(`boot_attempt < 3`)에는 `+30초 → +2분 → +10분`(±20% 지터) 간격으로만 최대 3회 재시도한 뒤 정규 `1시간` 주기로 복귀한다.
   - 이후 정기 확인 실패 시에는 즉시 재시도하지 않고 다음 `1시간` 주기에 다시 확인한다(`429`/`5xx`의 경우 `Retry-After` 하한 적용).
5. **절전 시간 보정**:
   - 대기 목표 시각(`next_due_instant` 또는 `next_due_unix`)을 **절대 UTC 초(`unix_now()`) 기준으로도 함께 판정**한다. OS가 절전 모드로 들어가 단조 시계(`Instant`)가 멈추더라도, `Resume`/`Unlock` 이벤트 수신 시 `unix_now() - last_success_unix >= 900초(15분)`이면 `10~20초` 지터 뒤 즉시 확인을 수행한다.
6. **취소 토큰 단일화**:
   - 사용자가 다운로드 중 `"오늘은 그만"`(`update.snooze`)을 누르면 Windows(`CANCEL_DOWNLOAD`)와 macOS(`CANCEL_DOWNLOAD_MAC` + `curl` 자식 프로세스 `kill()`) 모두 진행 중인 전송을 즉시 중단하고 임시 캐시 파일을 정리한 뒤 상태를 `Available`(스누즈됨)로 되돌린다.
7. **Store 빌드 컴파일 격리 절대 유지**:
   - `[cfg(all(windows, not(feature = "exe-updater")))]` 경로(`windows_store_stub.rs`)는 §9의 스케줄러·HTTP·`SystemEvent` 업데이터 훅을 **일절 컴파일하지 않는다.** `Update::schedule` 호출부만 동일한 시그니처를 유지하고 내부는 기존 `startup_housekeeping` 스텁만 실행한다.

---

### 9.5 방해 금지 가드(`PopupGate`) & 팝업 억제 진리표

주기를 `5~15초` / `1시간`으로 앞당겨도 수업·발표·녹화 중 사용자가 방해받지 않도록 **표시 게이트(`PopupGate`)** 를 P0 계약으로 강제한다.

#### 1) `PopupGate` 5조건 (모두 참이어야 자동 팝업 허용)
| 번호 | 조건 | Windows 판정 근거 | macOS 판정 근거 | 차단 시 동작 |
|---|---|---|---|---|
| **G1** | **앱 모드 유휴 (`Mode::Idle`)** | `Ink::mode()`가 `Idle` (`Capture`/`Draw`/`LiveZoom`/`Recording` 제외) | 동일 (`Ink::mode() == Mode::Idle`) | `Deferred` 대기 → `Mode::Idle` 복귀 이벤트 시 1회 표시 |
| **G2** | **전경 전체화면 앱 없음** | `ink_platform_windows::package::fullscreen_app_active()` (`SHQueryUserNotificationState` + `foreground_covers_monitor()`) | *(신규 구현)* `MacProbe::fullscreen_app_active()` (`NSApplication` 프레젠테이션 옵션 / 최상위 일반 창 전체화면 커버 확인) | `Deferred` 대기 (다음 스케줄러 틱 또는 `Resume`/`DisplayChange` 시 재확인) |
| **G3** | **보안 데스크톱·잠금 화면 아님** | `WinProbe::secure_desktop()` (`OpenInputDesktop != Default`) | `MacProbe::secure_desktop()` (`CGSSessionScreenIsLocked`) | `Deferred` 대기 → `SystemEvent::Unlock` 시 재평가 |
| **G4** | **온보딩·단축키 자가진단 비활성** | `!first_run` active & `!fkey_testing_active` (`onboarding.done == true` 또는 온보딩 닫힘) | 동일 | 온보딩/`FKeyVerifyCard` 완료 직후 대기 중인 업데이트가 있으면 1회 표시 |
| **G5** | **창 포커스 안전 표시** | 최초 표시 시에만 전경 확인 후 열기; 이미 열린 뒤에는 백그라운드 이벤트로 재포커스하지 않음 | 동일 (`UpdateFloatingWindow.svelte` 기존 규칙) | 수업 중 작업 창 포커스 탈취 방지 |

#### 2) 억제 계약: `X`/`Esc` (세션 닫기) vs `"오늘은 그만"` (당일 스누즈) — 5×5 진리표

| 사용자/시스템 동작 | 현재 세션 동일 버전 (`v1.0.1`) | 현재 세션 **더 새로운 버전** (`v1.0.2`) | 같은 날 앱 재실행 (`v1.0.1`) | 다음 날(지역 자정 경과) (`v1.0.1`) | 설정 › `[지금 확인]` 수동 클릭 |
|---|---|---|---|---|---|
| **아무것도 안 누름** | 이미 창 열림 시 재팝업 안 함 | 새 버전으로 스냅숏 갱신 | `3분` 경과 후 다시 안내 | 다시 안내 | 즉시 창 앞으로 표시 |
| **`X` / `Esc` 닫기 (`update.hide`)** | **억제** (`SessionDismiss = "1.0.1"`, 매시간 재팝업 안 함) | **즉시 표시** (`1.0.2 > 1.0.1`이므로 억제 해제) | **다시 안내** (`3분` 쿨다운 경과 후) | **다시 안내** | **즉시 표시** (`manual = true`) |
| **`"오늘은 그만"` (`update.snooze`)** | **억제** (`update.snooze = 오늘 YYYY-MM-DD`) | **억제 유지** (당일 피로 방지; 단, 수동 확인으로는 열 수 있음) | **억제** (오늘 날짜 일치) | **다시 안내** (`local_today != snooze`) | **즉시 표시** (`manual = true`) |
| **`[지금 업데이트]` 후 숨김 (`update.hide` during busy)** | 진행 중 백그라운드 유지, `ready` 완료 시 창 재표시 *(단, 당일 snooze 상태가 아닐 때)* | 완료 시까지 기존 진행 보존 | 재실행 시 재확인 | 재확인 | **즉시 진행 창 앞으로** |
| **적용 2회 연속 실패 (`update.inflight`)** | `blocks_offer == true` 자동 팝업 중단 | **다시 안내** (`attempts` 초기화) | **억제** (무한 루프 차단) | **억제** | **수동 시도는 허용** (`manual = true`) |

---

### 9.6 네트워크 · CDN · 학교 NAT 트래픽 설계 (`2026-12-01` 실측 근거)

#### 1) GitHub Releases 실측 응답 구조 (`2026-12-01 00:00 KST` 실측)
`curl -sIL https://github.com/djqanrudgns12/screen-ink/releases/latest/download/latest-win-exe.json` 실측 결과:
1. **Hop 1**: `github.com/.../releases/latest/download/latest-win-exe.json` → `HTTP/2 302` (`location: .../releases/download/v1.0.0/latest-win-exe.json`, `cache-control: no-cache`)
2. **Hop 2**: `github.com/.../releases/download/v1.0.0/latest-win-exe.json` → `HTTP/2 302` (`location: https://release-assets.githubusercontent.com/...`)
3. **Hop 3**: `release-assets.githubusercontent.com` → `HTTP/2 200` (`etag: "0x8DF4EE70B254088"`, `last-modified: Mon, 30 Nov 2026 13:37:14 GMT`, `content-length: 2069`)
4. **조건부 요청 검증**: 동일 URL에 `-H 'If-None-Match: "0x8DF4EE70B254088"'`를 전달해 리디렉션을 따라가면 최종 Hop 3에서 **`HTTP/2 304` (본문 0바이트)** 를 반환함을 실측 확인했다.

#### 2) 교차 출처 리디렉션 `If-None-Match` 전달 + **메모리 전용 `VerifiedFeedCache`** 보안 불변식
- **성능 효과**: 정기 1시간 확인 중 새 릴리스가 없을 때는 Hop 3가 `304 Not Modified`(본문 `0 B`)로 끝나고, **`latest-win-exe.json.minisig` 요청 자체를 생략(2요청 → 1요청)** 한다.
- **리디렉션 주의**: 일부 HTTP 클라이언트는 교차 출처 리디렉션(`github.com` → `release-assets.githubusercontent.com`) 시 `If-None-Match` 헤더를 벗길 수 있다. 허용 호스트(`ALLOWED_HTTPS_HOSTS`) 내부의 최종 자산 URL이 `etag`와 매핑되므로, ① 리디렉션 체인 내에서는 허용 호스트에 한해 `If-None-Match`를 보존하거나(또는 Hop 1→3 URL/ETag 쌍을 함께 검증), ② `github.com`에서 새 태그(`location: .../releases/download/v1.0.1/...`)로 이동했다면 이전 `v1.0.0` ETag와 일치할 수 없으므로 자동으로 `200 OK`를 받게 된다.
- **보안 불변식 (필수)**:
  1. `etag`와 캐시된 `VerifiedFeed`는 **오직 인메모리(`Mutex<Option<VerifiedFeedCache>>`)에만 저장**하며 디스크(`settings.json` 등)에 쓰지 않는다(로컬 캐시 변조 공격면 차단).
  2. **minisign + trusted comment + 만료(`expires_at`) + 순번(`release_seq`) 검증을 완전히 통과한 응답**에 대해서만 `etag`를 메모리에 기록한다. 서명 검증에 실패한 응답의 `ETag`는 절대 저장하지 않는다.
  3. **`304` 신뢰 조건**: `cache.feed_url`이 동일하고, **메모리에 보관된 `expires_at`이 현재 UTC 시각보다 크며(`now <= cached.expires_at`)**, **`manual == false`** 인 자동 확인일 때만 `If-None-Match`를 붙인다. 수동 `[지금 확인]` 또는 만료 초과 시에는 무조건 `200` 전체 재검증(`.json` + `.minisig`)을 수행한다.
  4. `304 Not Modified` 수신 시에만 메모리 `lastCheckAt`을 갱신하고 팝업 재평가 없이 종료한다(이미 같은 판에 대해 `Available` 또는 `Suppressed` 상태를 유지).

#### 3) 학교 공용 NAT(200대 동시 운용) & PC 자원 예산 산출
- **요청 분산**:
  - PC 200대가 08:50 동시 부팅 시 시작 지터 `10~15초` 분산 → 약 `200 / 5s ≈ 40 req/s` (초기 Hop 1~3 기준). 만약 `429`가 반환되면 `Retry-After`(최대 `300초`) + 지터로 분산 수렴한다.
  - 정기 1시간(`54~66분` = `720초` 창)에는 **`200 / 720s ≈ 0.28 req/s`** (약 3.6초에 1건), 대부분 `304 Not Modified`(0바이트)로 처리된다.
- **클라이언트 PC CPU·메모리 영향**:
  - `docs/benchmark/2026-11-30-school-pc.md` (`M3` 10분 대기 실측) 기준, 대기 중 CPU 중앙값 `0%`(평균 `0.044%`), `Shookshok.exe` 작업 집합 `112.19 MB`.
  - 1시간마다 깨어나는 `Condvar` + 1회 TLS 연결 재사용(`reqwest::blocking::Client` 1개 유지, ~2 KB 페이로드 또는 `304`)은 CPU 평균에 사실상 `0%` 변화(< 50 ms/hour)만 일으킨다.

#### 4) OS별 HTTP 클라이언트 하드닝
- **Windows (`crates/ink-platform-windows/src/updater/fetch.rs`)**:
  - `Client::builder()`로 생성한 클라이언트를 **스케줄러 수명 동안 재사용**(매 확인 TLS 핸드셰이크 제거). 단 `SCREEN_INK_UPDATE_FEED` 등 로컬 테스트 전환 시에만 재생성.
  - `429`/`503`/`502`/`504` 수신 시 `fetch_small` 내부 3회 연속 블로킹 대기 대신 **스케줄러 수준 `Backoff` 결과**로 반환해 `Retry-After` 값을 최대 **`300초`** 까지 안전하게 준수한다.
- **macOS (`crates/ink-platform-macos/src/updater.rs`)**:
  - `fetch_feed`에 `--connect-timeout 10`, `--max-time 15`, `-H "Cache-Control: no-cache"`, `--max-filesize 262144`, (유효 캐시 시) `-H "If-None-Match: ..."` 및 `-D <header_tmp>` 또는 `-w "%{http_code}"`를 추가한다.
  - `SCREEN_INK_UPDATE_FEED`(`http://127.0.0.1:...` / `http://localhost:...` / 공식 GitHub URL 허용)를 macOS에도 지원해 양 OS 동일 자동화 리허설을 가능하게 한다.
  - `download_with_progress`에 `cancel: &dyn Fn() -> bool` 콜백을 추가해 `CANCEL_DOWNLOAD_MAC` 설정 시 `/usr/bin/curl` 자식 프로세스를 `child.kill()` + 임시 폴더 삭제로 즉시 정리한다.

---

### 9.7 설정 영속성 · 시계 역행 · 내보내기/초기화 격리 규격

1. **`update.lastCheckAt` 쓰기 쓰로틀 (디스크 마모 & 백업 회전 보호)**:
   - 자동 확인 중 버전 변동 없음/`304 Not Modified`일 때는 **인메모리 원자 타임스탬프**만 즉시 갱신한다.
   - `settings.json`에 `update.lastCheckAt`을 기록하는 조건은 다음 네 가지로 제한한다:
     - ① `update.lastReleaseSeq`가 실제로 증가했을 때
     - ② **앱 시작 첫 성공 확인**(또는 프로세스 종료 시 `lastCheckAt` dirty flush)
     - ③ 디스크에 마지막으로 기록한 `lastCheckAt`으로부터 **15분 이상** 지났고 기존 값과 다를 때 *(예: 절전 복귀·수동 확인 직후 1회)* — 1시간 정기 주기가 돌더라도 매번 `JsonFileStore::rotate_backup()`이 5분마다 발동하지 않도록 불필요한 중복 저장을 억제한다.
     - ④ 미래 시각 자가 복구(`prev > now + 60`)가 발생했을 때
   - 단, `3분` 재실행 쿨다운(`MIN_RELAUNCH_COOLDOWN = 180초`)의 정확도를 위해 앱 정상 종료(`RunEvent::Exit` / 트레이 종료 / `relaunch`) 시 메모리의 최신 `lastCheckAt`이 디스크보다 크면 1회 flush한다.
2. **시계 역행 자가 복구**:
   - `auto_check_if_due` 판정 시:
     - `prev > now + 60` (과거의 잘못된 미래 시계에서 기록된 값): 쿨다운 무시하고 **즉시 확인 허용 + `lastCheckAt = now` 교정**.
     - `prev <= now + 60`이고 `now.saturating_sub(prev) < 180`: 3분 쿨다운 적용(건너뛰기).
3. **`export_file()` / `preview_import()` / `reset_all()` 경계**:
   - `crates/ink-domain/src/settings.rs`에 내부 운영 키 목록(`INTERNAL_RUNTIME_KEYS = ["update.snooze", "update.lastCheckAt", "update.lastReleaseSeq", "update.inflight", "update.coexistenceNotified"]`)을 정의해 `export_file()` 출력에서 제외한다(`update.auto` 사용자 설정 토글만 내보내기/가져오기 대상).
   - `InkService::reset_all()`은 현재 `onboarding.done`만 보존하던 것을 **`onboarding.done` + `update.lastReleaseSeq` + `update.inflight`** 까지 보존해 초기화 후에도 순번 롤백 방어선과 진행 중인 업데이트 저널이 깨지지 않게 한다.

---

### 9.8 UI 문구 · 개인정보 처리방침 · Microsoft Store Policy 10.2 정합성

| 대상 파일 | 현행 (`v1.0.0`) | Phase 1.5 변경 문구 | 근거 |
|---|---|---|---|
| `packages/ink-ui/src/lib/i18n/areas/update-ui.ko.json` (`updateUi.autoSub`) & `ko.json` | `"하루 한 번 확인해요 · 끄면 통신하지 않아요"` | **`"1시간마다 확인해요 · 끄면 통신하지 않아요"`** | 실제 정기 주기(`1시간`)와 일치 |
| `packages/ink-ui/src/lib/i18n/areas/update-ui.en.json` (`updateUi.autoSub`) & `en.json` | `"Checks once a day · No network use when off"` | **`"Checks every hour · No network use when off"`** | 영문 UI 일치 |
| `site/privacy/index.html` (§4 한국어/영문) | `"하루 한 번 ... 조회하고"` / `"once per day"` | **`"실행 시와 1시간마다 ... 조회하고"`** / **`"on launch and every hour"`** + `gh-pages` 재발행 | 개인정보 처리방침 투명성 |
| `docs/store/privacy-policy.ko.md` / `.en.md` (§4) | `"하루 1회"` / `"once per day"` | **`"실행 시와 1시간마다"`** / **`"on launch and every hour"`** | Store 제출 문서 동기화 |
| `crates/ink-domain/src/settings.rs:94`, `crates/tauri-plugin-screen-ink/src/lib.rs:3871` | `"하루 한 번"` 주석 | **`"시작 5~15초·1시간마다"`** 주석 | 코드 문서 일치 |

- **Microsoft Store Policy 10.2 불변 확인**: 위 §9의 모든 기능(`scheduler.rs`, `VerifiedFeedCache`, `SystemEvent::Resume/Unlock` 업데이터 훅, `CLIENT`, `304`/`429` 처리, `curl` 하드닝)은 Windows 빌드에서 **`#[cfg(feature = "exe-updater")]` 내부에만 존재**한다. Store MSIX 빌드(`!exe-updater`)는 계속 `windows_store_stub.rs`만 컴파일하며 외부 통신 0건·Store PE 격리(`release:verify --check-store-pe`) 100%를 유지한다.
