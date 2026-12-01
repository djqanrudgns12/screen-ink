# 12. Windows·macOS 배포 채널 및 인앱 자동 업데이트 고도화 PRD

- **문서 상태**: **v3 마스터 플랜** `(Phase 0~1 v1.0.0 공개 완료 · Phase 1.5 24대 결함 B-01~B-24 전수 대응 · 3축 직교 통합 스케줄러 청사진 확정)`
- **최초 작성일**: `2026-11-30` · **v3 마스터 플랜 확정일**: `2026-12-01`
- **기준 커밋**: `9e7442f` (`v1.0.0` `139415f` GitHub 공개 · Microsoft Partner Center `9P6TXTXNCL95` `Submission 1` 인증 제출 완료 후속, SignPath Foundation 1차 미승인 보류 반영)
- **선행·연관 문서**: [11-distribution.md](11-distribution.md) · [13-function-keys.md](13-function-keys.md) · [msix-packaging.md](../store/msix-packaging.md) · [RELEASE-RULES.md](../release/RELEASE-RULES.md) · [runbook-1.0.0.md](../release/runbook-1.0.0.md) · [signpath/README.md](../release/signpath/README.md) · [signpath/policy.md](../release/signpath/policy.md)
- **비교 참조**: `D:\vibecoding\Tidy-Task-Local` (`src-tauri/src/app_update.rs`, `scripts/release-build.mjs`, `scripts/release-verify.mjs`, `scripts/lib/updaterRelease.mjs`)
- **교차 검토 반영**: 1차(Claude Opus 5.5 `xhigh` + Astra 6.2 `xhigh`) + **v3 마스터 플랜 심층 코드·아키텍처 교차 검수(Codex `gpt-6.2-astra/xhigh` + `/usr/bin/curl 8.7.1` 루프백 실측 + `reqwest 0.13.5`·`hyper-util` 원문 대조)** *(참고: Claude 3개 계정은 2026-12-02 19:00 KST까지 주간 한도 소진으로 미실행)*

---

## 1. 목적 · 4대 목표 · 범위 · 코드 기준 전제

### 1.1 최우선 가치 및 4대 목표
- **최우선 가치**: **사용자 편의성**(수동 재다운로드·설치 과정 소거, **새 판 출시 직후 빠른 체감 발견**)과 **배포 안정성**(서명 무결성·학교망 호환·수업 방해 0·장애 시 기존 앱 보존).
- **4대 목표**:
  1. **SmartScreen 무경고/최소화 배포**: 일반 사용자는 **Microsoft Store(첫날부터 SmartScreen 0)** 를 1순위 공식 서명 채널로 사용하고, 직접 배포 파일은 초기 무서명(`minisign` 무결성 검증 + 인앱 자동 업데이트로 MotW 미부착)으로 운영하다가 추후 SignPath 재신청 승인(또는 공인 CA 확보) 시 Authenticode 코드 서명을 추가한다.
  2. **학교 PC 등 전 환경 호환성**: 관리자 권한 없음(`currentUser`), 동일 공용 NAT IP(50~300대 동시 부팅), 조직 루트 TLS 검사 프록시, PowerShell 제한, Store/AppInstaller 차단, 복원 솔루션(C: 매일 초기화) 환경에서 모두 정상 동작한다.
  3. **Microsoft Store 동시 배포**: Microsoft Store Policy 10.2를 준수하기 위해 Store 빌드에서 외부 자체 업데이터 코드를 컴파일 단계부터 완전히 제외한다.
  4. **인앱 푸시 알림 & 원클릭 자동 진행**: **적응형 시작 지연(일반 재실행 `3~8초` · 콜드 부팅 `15~45초`)** 과 정기 주기(**`1시간` · `54~66분`**)·절전 복귀(**`10~20초`**) 시점에 새 버전을 신속히 감지하되 수업·발표·녹화 중에는 방해하지 않고(`PopupGate`), 준비된 시점에 기존 업데이트 팝업을 띄워 변경 내역 확인 → 다운로드 → 검증 → 자동 설치·재시작까지 인앱에서 완료한다. 초기 우선 배포 사용자도 추후 공인 서명판(SignPath 재신청 승인 등)으로 수동 재다운로드 없이 자동 승계된다.

### 1.2 범위 및 비목표 (Non-Goals)
- **범위에 포함**:
  - *(Phase 0~1 · 완료)* Windows `win-exe` 인앱 자동 업데이트 백엔드 구현 및 기존 `UpdateFloatingWindow.svelte` 연결
  - *(Phase 0~1 · 완료)* Store MSIX vs NSIS `.exe` 빌드 경계 분리(`exe-updater` Cargo feature) 및 동시 설치 감지·충돌 방지
  - *(Phase 0~1 · 완료, Phase 2 보류)* `screen-ink` 전용 `minisign` 이중 서명 CI 파이프라인(SignPath Authenticode는 재신청 승인 후 Phase 2 연계)
  - *(Phase 0~1 · 완료)* `latest-win-exe.json` 정적 피드 스키마 및 `scripts/release-verify.mjs` 자동 검증 스크립트
  - *(Phase 1.5 · v3 확정)* **적응형 고속 업데이트 알림 주기(일반 재실행 `3~8초` · 콜드 부팅 `15~45초` · 재실행 쿨다운 `3분` · 정기 `1시간(54~66분)` · 절전 복귀/잠금 해제 `10~20초` · `update.auto` 재활성화 `3초` · 부팅 오프라인 백오프 `+30초→+2분→+10분`)**
  - *(Phase 1.5 · v3 확정)* **3축 직교 통합 스케줄러(`PollState` × `OfferLifecycle` × `PopupState`), 단일 락 계층 불변식, 작업 ID/후보 ID 일치 원자 확정(`expected_offer_id`), `PresentationProbe` 기반 수업 방해 방지 가드(`PopupGate`), `X`/`Esc` 세션 억제 vs `"오늘은 그만"` 스누즈 계약 분리**
  - *(Phase 1.5 · v3 확정)* **`If-None-Match`(`304` + 자정/게이트 재평가 + 태그 기반 캐시 키) · `Retry-After` 백오프 · 논리 확인당 `reqwest::Client` · macOS `curl` 하드닝 및 실제 번들 검증 · `app_cache_dir/update-check-state.json` 분리 저장 · 설정 격리 · `screen-ink://update-check-finished` 단발 종결 · 구조화 관측 로그(PII 0)**
- **비목표 (명시적 제외)**:
  - **업데이트 알림 UI 재설계 및 추가 알림 층 신설 금지**: `UpdateFloatingWindow.svelte` · `updatePopup.js` · `UpdateSnapshot` 계약과 레이아웃은 그대로 재사용하며(`revision` · `expected_offer_id` · `OpenRelease` 분기 등 계약 보강만 허용), 별도의 3층 알림(상단 배너·트레이 배지 등)은 신설하지 않는다. *(수업 방해 방지 가드 `PopupGate`는 알림 주기를 초·1시간 단위로 앞당긴 환경의 필수 안전 요건이므로 Phase 1.5 P0로 승격한다.)*
  - **Direct MSIX (`.appinstaller`) 신규 공개 영구 동결**: 실사용자가 0명이고 이중 설치·학교 차단 리스크가 크며, 2026-11-30 SignPath 1차 미승인으로 심사 증거 유지 필요도 종료되어 신규 공개를 중단한다(공개 Draft 미첨부).
  - **Portable ZIP 자동 자기 교체(1단계·1.5단계 제외)**: 1단계·1.5단계에서는 새 버전 알림·검증된 ZIP 다운로드·`reveal_path` 후 `Completed` 전이 및 `data\` 보존 안내까지만 제공한다(자기 교체는 Phase 3 `W3-1`).

### 1.3 코드에서 확인한 필수 전제 (v1.0.0 실물 + 24대 선결 결함 통합)
1. **`v1.0.0`(`139415f`)까지 Phase 0~1 구현·리허설·공개 완료**:
   - Windows `win-exe` / `win-portable` 백엔드(`crates/ink-platform-windows/src/updater/`, `crates/tauri-plugin-screen-ink/src/update/windows.rs`), Store 컴파일 격리(`exe-updater` feature), `release:verify`가 구현되었고, Windows 인앱 업데이트 7/7 리허설 및 macOS `0.4.0 → 1.0.0` DR 일치 업데이트 실기를 통과했다.
   - `v1.0.0`이 GitHub(`releases/tag/v1.0.0`, `latest`)에 정식 공개되었으며, Microsoft Partner Center(`9P6TXTXNCL95`, `Submission 1`)에 Store MSIX 제출·사전 처리(`인증 중`)가 완료되었다.
2. **공개 `v0.4.0` Windows 사용자는 1회 수동 갱신 불가피**:
   - `v0.4.0`의 비패키지 업데이터는 `latest-win.json`에서 `.msix`만 허용하므로 어떤 피드를 올려도 NSIS `.exe`로 자동 승계할 수 없다.
   - **`latest-win.json`은 앞으로도 영구 미게시**하여 `0.4.0` 사용자가 별개 MSIX 앱으로 이중 설치되지 않도록 막고, `0.4.0` 사용자에 한해 새 설치본(`v1.0.0`+) 1회 덮어쓰기(같은 `identifier` · `%APPDATA%\Shookshok` 설정 보존)를 안내한다.
3. **`latest-mac.json` 하위 호환 유지**:
   - 기존 맥 클라이언트는 `notes: Vec<String>`으로 파싱한다(`crates/ink-platform-macos/src/updater.rs`). `latest-mac.json`은 추가 필드만 허용하고 기존 `notes` 배열 형식을 깨뜨리지 않는다.
4. **개인정보 처리방침·UI 문구·주기 일치 동기화 필수**:
   - `updateUi.autoSub`와 `site/privacy/index.html` §4, `docs/store/privacy-policy.{ko,en}.md` §4는 Phase 1.5에서 실제 주기(`실행 시와 약 1시간마다`) 및 수동 확인 동작과 일치시켜야 한다.
5. **Phase 1.5 전수 감사 및 교차 검수에서 확인된 24대 선결 결함 (`B-01` ~ `B-24`)**:
   - v2 초안(13건 `B-01`~`B-13`)에 대한 Codex(`gpt-6.2-astra/xhigh`) 교차 검수에서 **v2를 그대로 구현하면 사용자가 본 버전과 실제 설치 대상이 달라질 수 있고(`B-14`·`B-15`), 철회된 후보가 남으며(`B-15`·`B-17`), 조건부 `304` 자동 확인에 합류한 수동 확인이 전체 재검증 없이 끝날 수 있음(`§9.4`·`§9.7`)** 등 11건의 추가 결함(`B-14`~`B-24`)이 확인되었다.
   - 따라서 Phase 1.5는 **§9의 3축 직교 통합 스케줄러·락 순서 불변식·캐시 분리·안전 적용 청사진으로 `B-01`~`B-24` 전부를 먼저 닫은 뒤** 주기 단축을 적용한다.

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
   - **확인 주기 (Phase 0~1 `v1.0.0` 기준선 → Phase 1.5 v3 적응형 주기, 상세는 §9.3 참조)**:
     - `v1.0.0` 기준선: Windows `10~45초` 시작 지연 + `20시간` 재실행 쿨다운 + `22~26시간` 루프, macOS `600초(10분)` 시작 지연 + `24시간` 루프.
     - **Phase 1.5 목표 주기 (`v1.0.1`+ 대상, 측정 기준 = 첫 메타데이터 요청 시작 시각)**: 양 OS 공통 **적응형 시작 지연(부팅 경과 `<180초` 또는 조회 실패 → `15~45초` · 일반 재실행 `≥180초` → `3~8초`)**, **재실행 최소 쿨다운 `3분(180초)`**(이내면 남은 쿨다운 만료 시점에 1회 예약), 실행 중 **정기 주기 `1시간` (`54~66분` 무작위 지터)**, 절전 복귀/잠금 해제 **`10~20초` (`15분` 최소 재확인 가드)**, `update.auto` OFF→ON 재활성화 **`3초`**, 시작 직후 오프라인 백오프 **`+30초 → +2분 → +10분`(±20% 지터, 최대 3회)**.
     - `update.auto = false`일 때는 양 OS 모두 자동 확인 통신 0을 유지하되, 설정 › 일반의 `[지금 확인]` 수동 클릭은 `update.auto` 상태 및 쿨다운과 무관하게 즉시 확인을 허용한다(단, Store 판은 안내 섬만 표시하며, 유효한 서버 `Retry-After` 백오프 중에는 남은 시간을 즉시 회신한다).
   - **기존 `UpdateFloatingWindow.svelte` 연동 및 수업 방해 방지 (`PopupGate`)**:
     - 새 판이 확인되면 **§9.6의 `PopupGate` · `PresentationProbe` · 억제 규칙(세션/일일 `X`/`Esc` 닫기 vs 당일 `"오늘은 그만"` `update.snooze`)** 을 통과했을 때만 `ShowTicket` 검증 후 `UpdateFloatingWindow.svelte`를 연다.
     - UI의 설치(`update.install`)·재시도(`update.retry`)·재시작(`update.relaunch`) 명령은 **사용자가 실제로 본 `expected_offer_id`** 를 포함해 후보 불일치를 차단하고(`B-15`), `NoticeOnly`는 `OpenRelease` 전용 동작으로 연결하며(`B-20`), Portable 판(`channel: "win-portable"`)은 파일 위치 열기 성공 후 `Completed` 상태로 전이한다(`B-20`).
   - **NSIS / Mac 안전 적용 및 저널 복구 (`update.inflight`)**:
     1. `[지금 업데이트]` 클릭 → 스트리밍 다운로드·서명 검증 진행률(`screen-ink://update`, 단조 `revision` 포함) 발행.
     2. 검증 통과 후 `[지금 다시 시작하여 적용]` 클릭 시(단일 승인, 판서·녹화 파일 저장 중이면 보류):
        - 적용 직전 **`Ready` 산출물의 유효 기간(`expires_at`)과 철회 여부를 재확인**(`B-17`).
        - **Windows**: `ink-store` `settings.pre-<from>.json` 백업 → `update.inflight` 기록(필수 복구 필드 우선 보장 + 2,000자 제한 내 선택 노트 절단, `B-24`) → 최종 해시 통과까지 성공한 뒤에만 종료 준비(단축키 해제·핀 정리·플러시); **실행 실패 시 해제했던 단축키·사용 상태를 복원**한다(`B-18`).
        - **macOS**: 같은 볼륨의 임시 번들을 `DR`·**`CFBundleIdentifier`·실제 `CFBundleShortVersionString` > 현재 버전**까지 검증(`B-16`)해 교체하고, **새 버전이 정상 기동(`update` 이전 백업 정리 시점)한 뒤**에만 옛 `.old` 백업을 삭제한다(`B-18`).
     3. **실행기(NSIS `/P /UPDATE /R`)**: 설치 위치 밖 임시 경로의 설치기(`"path\to\setup.exe" /P /UPDATE /R`, 경로 반드시 따옴표 감싸기)를 실행하고 현재 앱은 `app.exit(0)`으로 종료한다. Tauri `2.12.6` 기본 NSIS 템플릿의 `/UPDATE`는 `%APPDATA%\Shookshok` 데이터를 보존한다.
     4. **재실행 후 검증**: 새 앱 시작 시 `update.inflight` 확인 → `현재 버전 == to`이고 채널·경로가 정상이면 저널 정리, `현재 버전 == from`이면 실패 안내(`다시 시도` / `공식 배포 페이지`). **같은 대상판에서 2회 연속 실패 시 자동 제안을 멈추고** 기존 앱은 정상 작동시킨다.

---

## 4. 정적 피드 스키마 (`latest-win-exe.json`) & 학교 NAT 대응

- **`api.github.com` 완전 금지**: 학교 공용 NAT IP는 비인증 REST API 한도(IP당 시간당 60회)에 즉시 걸리므로, 오직 GitHub Releases 정적 CDN 주소만 사용한다.
  - 피드 URL: `https://github.com/djqanrudgns12/screen-ink/releases/latest/download/latest-win-exe.json`
  - 피드 서명 URL: `https://github.com/djqanrudgns12/screen-ink/releases/latest/download/latest-win-exe.json.minisig`
- **긴급 중단 · 철회 & 롤포워드 (`B-17` 보강)**:
  - **1차 확산 차단**: 문제 판 발견 시 즉시 `gh release edit <직전 안정 태그> --latest`로 신규 조회 PC의 추가 확산을 멈춘다.
  - **기존 세션 및 `Ready` 강제 철회 (필수 보완)**: 이미 고순번(`release_seq = N`) 후보를 본 실행 중 세션과 장기 보관 `Ready`는 단순 `--latest` 되돌리기만으로는 순번 롤백 방어선에 걸려 철회되지 않는다. 따라서 이미 다운받은 사용자까지 즉시 철회해야 할 결함 시에는 **더 높은 순번(`release_seq = N + 1`)과 현재 안정 버전을 가리키는 서명된 철회/안정판 피드**를 게시해 모든 클라이언트의 `OfferLifecycle`과 유휴 `Ready` 산출물을 안전하게 무효화(`NoUpdate`)한다.
  - 이미 올라간 PC는 항상 상위 패치판으로 롤포워드한다(다운그레이드 금지).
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
- **`v1.0.1`+ (Phase 1.5 대상)**: §9의 **24대 결함(`B-01`~`B-24`) 전수 대응 · 3축 직교 통합 스케줄러 · 4단계 구현 청사진(`W1.5-1`~`W1.5-8`)** 을 적용한 첫 패치판으로 배포한다. 이미 공개된 `v1.0.0` 사용자가 기존 주기(`macOS 10분` / `Windows 10~45초 + 20시간 쿨다운`)로 한 번 갱신하면 이후부터 즉시 적응형 고속 주기로 동작한다.
- **`Phase 2` (SignPath 재신청 승인 시)**: 공인 Authenticode 서명판(`v1.1.0` 등)으로 승계.

### Phase 0: 심사 정합성 & 선행 정리 (완료 · 2026-11-30)

| ID | 상태 | 작업 항목 | 대상 파일 | 세부 내용 및 완료 기준(DoD) |
|---|---|---|---|---|
| **W0-1** | **완료** | 개인정보·신청 문구 일치 정정 | `site/privacy/index.html`, `docs/store/privacy-policy.ko.md`, `docs/store/privacy-policy.en.md`, `docs/release/signpath/README.md` | ① Store 판 = 통신 0, ② NSIS/Portable/Mac = `update.auto` 켜짐 시 정적 피드만 조회(끄면 통신 0), ③ 구 주소 `latest-win.json`·`curl.exe` 문구 현행화, ④ `gh-pages` 재발행 *(Phase 1.5 `W1.5-6`에서 "실행 시와 약 1시간마다"로 재동기화)* |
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

### Phase 1.5: 고속 업데이트 알림 주기 · 무결함 3축 직교 통합 스케줄러 (`v1.0.1`+ 대상 · v3 마스터 플랜 확정)

> **목표**: `B-01`~`B-24` 전수 결함을 4단계(Stage 1~4) 순차 청사진으로 닫고, **적응형 시작 지연(일반 재실행 `3~8초` · 콜드 부팅 `15~45초`) · 재실행 쿨다운 `3분` · 정기 `1시간(54~66분)` · 절전 복귀 `10~20초` · `auto` 재활성화 `3초`** 체계를 양 OS에 무결함 적용한다. (상세 아키텍처·타입·락 순서·전이표는 **§9** 참조)

| ID | Stage | 작업 항목 | 대상 파일 | 세부 내용 및 완료 기준(DoD) | 결함 대응 |
|---|---|---|---|---|---|
| **W1.5-1** | **S1** | 3축 직교 상태 머신 · `SchedulerCore` 도메인 코어 구현 | `crates/tauri-plugin-screen-ink/src/update/scheduler.rs` *(신규)* | ① `PollState` × `OfferLifecycle` × `PopupState` 3축 직교 모델, `SchedulerCore`, `reduce()`, `next_deadline()`, `evaluate_popup()` 순수 구현, ② 단조 `revision`·`CheckId`·`OfferId`·`JobId`·`ShowTicket`·`RequestId` 세대 관리, ③ 적응형 시작 지연(부팅 `<180s` `15~45s` vs `≥180s` `3~8s`), 오프라인 백오프(`+30s→+2m→+10m`, ±20% 지터), `Retry-After`(초+HTTP-date), `304` 재평가, 수동 대기자 합류·무조건부 재확인 승격, ④ 결정적 시계·배리어 단위 시험 전수 통과 | `B-01`~`B-07`, `B-11`, `B-14`, `B-15`, `B-17`, `B-20`, `B-21` |
| **W1.5-2** | **S1** | 단일 `Condvar` 조정 스레드 & 락 계층 불변식 · 후보 ID 원자 확정 | `crates/tauri-plugin-screen-ink/src/update.rs`, `crates/tauri-plugin-screen-ink/src/update/windows.rs` | ① 단일 `Condvar` 상주 조정 스레드 + 제한 일회성 워커(기존 Mac 확인별 재시도 체인 완전 제거), ② 단일 락 계층(`Ink` 복사·해제 → `SchedulerCore` 전이·해제 → 무락 I/O/OS/메인 큐), ③ `ACTION_*`·`CloseRequested`·`update.hide`·완료 콜백 단일 `reduce` 통과, ④ `JobId`+`OfferId`+단계 일치 시에만 `verified_file`/`STAGED_MAC`/`Ready`/`revision` 원자 확정, `NoUpdate`/철회 시 유휴 후보·스냅숏 무효화, `expected_offer_id` 검증, 포터블 `Completed`·`NoticeOnly` `OpenRelease` 분기, ⑤ 기존 `windows.rs:590` 테스트 분리(무교착 저장 시험 vs 온보딩 보류 시험) | `B-01`, `B-02`, `B-14`, `B-15`, `B-20`, `B-21` |
| **W1.5-3** | **S2** | HTTP · 태그 ETag 캐시 · `Retry-After` · macOS `curl` 하드닝 & 번들 실측 검증 | `crates/ink-platform-windows/src/updater/{mod.rs,feed.rs,fetch.rs,verify.rs}`, `crates/ink-platform-macos/src/updater.rs` | ① 구조화 `ValidatedFeed { seq, expires, identity, offer }` & `FeedReply`/`CheckError` 반환(문자열 오류 step 판정 폐기), ② Windows 논리 확인당 `Client` 1개 공유 + `(feed, tag/asset_id, etag, backend, policy)` 캐시 키 + 서명 GET도 해석된 동일 태그에서 수신 + HTTP 함수 내 `sleep/retry` 제거 + 작업별 취소 토큰(전송·검증·확정 전 구간), ③ 포터블 ZIP vs 내부 PE Authenticode 검증 분리, ④ macOS Phase 1.5 전체 GET + `Info.plist` `CFBundleIdentifier`·실제 `CFBundleShortVersionString` > 현재판 검증 + `curl` 하드닝(종료코드+최종상태 결합, `CONNECT`/`1xx`/`3xx` 헤더 버림, 앱 바이트 제한, 홉 호스트 검사, `kill`+`wait` 정리, `SCREEN_INK_UPDATE_FEED`, `auto=false` 수동 허용) | `B-07`, `B-09`, `B-10`, `B-16`, `B-17`, `B-22`, `B-24` |
| **W1.5-4** | **S2** | 안전 적용·롤백 · `update-check-state.json` 캐시 분리 · 설정 격리 | `crates/tauri-plugin-screen-ink/src/update/windows.rs`, `crates/ink-platform-windows/src/updater/apply_nsis.rs`, `crates/ink-platform-macos/src/updater.rs`, `crates/ink-domain/src/settings.rs`, `crates/ink-app/src/{package.rs,service.rs}`, `crates/tauri-plugin-screen-ink/src/lib.rs` | ① 양 OS 적용 단일 승인 + 판서/녹화 저장 중 보류 + 적용 직전 `Ready` 만료·철회 재확인, ② Windows 백업·저널(필수 필드 우선 보장 + 선택 노트 절단 ≤ 2,000자)·최종 해시 성공 후에만 종료 준비 및 실패 시 단축키/핀 복원, ③ Mac 같은 볼륨 임시 번들 검증 교체 + 새 버전 기동 확인 후 `.old` 정리, ④ `app_cache_dir/update-check-state.json` 분리 저장(`last_success_utc`·`retry_not_before_utc`, 포터블 읽기 전용은 메모리 전용, 미래 시각 교정 저장 허용), ⑤ 내보내기·미리보기·가져오기·`Undo::Whole`·`reset_all` 동일 사용자 설정 필터 적용 + `update_setting` IPC 내부 키 차단 | `B-08`, `B-12`, `B-17`, `B-18`, `B-19`, `B-24` |
| **W1.5-5** | **S3** | `PresentationProbe` (`G2`) · `G4` 온보딩/키테스트 · `PopupGate` · 종료 훅 | `crates/ink-app/src/ports.rs`, `crates/ink-platform-windows/src/package.rs`, `crates/ink-platform-macos/src/{windows.rs,events.rs,lib.rs}`, `crates/tauri-plugin-screen-ink/src/lib.rs` | ① 업데이터용 `PresentationProbe`(`Clear \| Blocked \| Unknown`) 양 OS 주입(macOS는 `capture::warm()` 없는 `CGWindowListCopyWindowInfo` 기반 다중 디스플레이·비Zero layer·노치/메뉴바 허용 오차·Finder 일반 창 처리), ② `Deferred` 외부 화면 전용 `15~30초` 타이머(그 외 폴링 0회), 자동 표시 `set_focus()` 0회, ③ `G4` 네이티브 온보딩 예정 플래그 + 창 세대별 `firstRunOpen` + `shortcutCapture` 소유자 단일화 + 20초 타이머 메인 큐 내 세대 확인, ④ `ExitRequested { code: None }` 무시 + 실제 종료 `Stopping` + `Exit` 멱등 flush(메인 스레드 join 금지) | `B-03`, `B-04`, `B-06`, `B-12`, `B-23` |
| **W1.5-6** | **S3** | UI 계약(`revision`·`expected_offer_id`·`update-check-finished`) · 문구·정책 동기화 | `packages/ink-ui/src/lib/screens/{GeneralPage.svelte,UpdateFloatingWindow.svelte,SettingsWindow.svelte}`, `packages/ink-ui/src/lib/components/FKeyVerifyCard.svelte`, `packages/ink-client/src/{index.js,tauri.js,hub.js,fake.js}`, `packages/ink-ui/src/lib/i18n/`, `site/privacy/index.html`, `docs/store/privacy-policy.{ko,en}.md` | ① `UpdateFloatingWindow.svelte` 구독 준비 후 초기 조회 + `revision` 역행 무시 + 철회 수신 처리 + `expected_offer_id` 전달, ② `GeneralPage.svelte` `[지금 확인]` `requestId` + `screen-ink://update-check-finished` 단발 종결(`latest\|available\|active\|deferred\|rateLimited\|failed\|storeManaged\|cancelled`), ③ UI/개인정보/주석 문구 일괄 통일(`"자동 확인은 실행 시와 약 1시간마다 합니다. 꺼도 '지금 확인'을 누르면 한 번 연결합니다."` + `gh-pages` 재발행) | `B-11`, `B-13`, `B-15`, `B-21` |
| **W1.5-7** | **S4** | Microsoft Store 경계 보강 & PII 0 관측성 로그 | `crates/tauri-plugin-screen-ink/src/update/windows_store_stub.rs`, `crates/tauri-plugin-screen-ink/src/lib.rs`, `crates/tauri-plugin-screen-ink/src/update.rs`, `scripts/release-verify.mjs` | ① `cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))` 코어·HTTP·시스템 이벤트 훅 일괄 격리 + 공통 `ACTION_OPEN` Store 빈 팝업 차단, ② PII 0 구조화 관측 로그(`check_started`, `check_finished`, `popup_shown`, `focus_requested`, `stale_result_dropped`) 적용 | 전체 |
| **W1.5-8** | **S4** | 출시 전 5대 시험군 · `G-CAD-1`~`G-CAD-10` 검증 & 릴리스 | `crates/tauri-plugin-screen-ink/`, `crates/ink-platform-{windows,macos}/`, `packages/ink-ui/`, `scripts/release-verify.mjs` | §8.3 `G-CAD-1`~`G-CAD-10` 전수 통과 + Store PE·feature 그래프·무통신 3중 검증 + `cargo test --workspace` / `npm test` 통과 후 `v1.0.1` 출고 | 전체 |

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

### 8.3 Phase 1.5 자동 시험 & 실기 검증 게이트 (`G-CAD-1` ~ `G-CAD-10`)

| 게이트 | 5대 시험군 | 검증 방법 | 합격 기준 |
|---|---|---|---|
| **G-CAD-1. 적응형 시작 지연 & 결정적 경계** | 시계·전이 | 양 OS 실기 + 단위 시험(`SCREEN_INK_UPDATE_DELAY_SECS=0` 포함) | ① 부팅 경과 `<180초`(또는 조회 실패) → `15~45초`, 일반 재실행 `≥180초` → `3~8초`, ② 재실행 `179/180초`, 복귀 `899/900초`, 미래 시각 `+60/+61초` 경계 검증, ③ `SCREEN_INK_UPDATE_DELAY_SECS=0`일 때 기존 Windows 고정 `3초` 대기 없이 즉시 실행 |
| **G-CAD-2. 배리어 동시성 & WebView2 무교착** | 동시성 | 제어 배리어 테스트 + Windows/macOS 실기 | ① 확인 출발 후 설치 클릭, 취소↔검증 완료 교차, 이전 후보 완료 지연, queued show 직전 잠금·재닫기, 늦은 초기 `getUpdateState()` `revision` 역행, 연속 적용 클릭, 조회 중 종료 전수 통과, ② Windows 첫 창 생성·닫기 교착 0회, ③ `Arc::ptr_eq` 우회·잘못된 `Ready`·중복 적용 0회, 스레드 수 불변 |
| **G-CAD-3. 양 OS 방해 금지 실기** | 방해 금지 | Windows·macOS 실기 + 단위 시험 | ① Mac TCC 양쪽 거부/허용, 혼합 Retina·보조 화면 발표·미러링·노치·메뉴바 자동 숨김·Finder·Stage Manager·Spaces 스와이프·Keynote/PowerPoint/Safari, Windows 슬라이드쇼·잠금·UAC·온보딩·F1 테스트 중 팝업 보류, ② `ready` 포함 자동 `set_focus()` `0회`, ③ 외부 차단 해제 뒤 `≤30초` 내 `1회`만 표시, `Deferred` 밖 외부 창 폴링 `0회` |
| **G-CAD-4. 억제·자정·수동 합류 전수 검증** | 시계·전이 | `scheduler.rs` 단위 시험 + UI 통합 시험 | ① `X`/`Esc` `(세션, 지역 날짜, 닫은 최대 정규화 버전)` vs `"오늘은 그만"` 당일 억제 vs 자정·DST·시간대 변경 vs `304` 중 자정 vs `AutoOff→On` 정확히 전이, ② 조건부 `304`에 합류한 수동 대기자 전원 **무조건부 전체 재확인 1회** 합류, 백오프 중 수동 요청 남은 시간 즉시 회신, ③ 수동 `[지금 확인]` `requestId` 종결 정확히 `1회` |
| **G-CAD-5. 오프라인 백오프 & 복귀 병합** | 시계·전이 | 로컬 서버 차단/복구 + `SystemEvent` 주입 | ① 시작 직후 네트워크 실패 `+30초 → +2분 → +10분`(±20% 지터, 최대 3회), 서명·형식 오류는 미재시도, ② `Resume`/`Unlock`/`AutoOn` 연속 이벤트는 최초 유효 예약 1개로 병합, 유효 서버 `Retry-After` 하한 우선 |
| **G-CAD-6. HTTP · ETag · `Retry-After` · 프록시** | HTTP·저장 | 로컬 HTTP 목(3홉 + 프록시 전환) + `/usr/bin/curl` 실측 | ① 서로 다른 origin 3홉 전달, 태그 교체+동일 `ETag` 오판 0건, 빈 캐시 `304` 전체 GET 복구, 서명 GET만 `429` 처리, ② 초·HTTP-date(`Date` 시계 편차 보정)·`600초` 장시간 `Retry-After` 존중, 프록시 교체·PAC/WPAD 실기, ③ Mac `curl` chunked 상한·멀티홉 헤더 버림·홉 호스트 검사 |
| **G-CAD-7. 영속 캐시 분리 & 설정 격리** | HTTP·저장 | `ink-store`·`settings`·`package` 단위 시험 | ① `app_cache_dir/update-check-state.json` 분리로 같은 순번 무변경/`304` 2시간+ 진행 시 `settings.json` `mtime`·`revision`·백업 회전 변화 `0`, 새 검증 순번 1회 저장, ② 구형 파일 가져오기·`Undo::Whole`·`reset_all` 뒤 로컬 `lastReleaseSeq`·`inflight` 보존, `update_setting` IPC 내부 키 차단, ③ 포터블 읽기 전용 메모리 동작·캐시 파일 손상 복구 |
| **G-CAD-8. 철회 · Mac 실측 대조 · 적용 복구** | 복구·격리 | 로컬 목 + Windows/macOS 실기 | ① `NoUpdate`/고순번 철회 피드 시 유휴 후보·버튼·스냅숏 무효화, `expected_offer_id` 불일치 거부, ② Mac 교체 전 `Info.plist` `CFBundleIdentifier`·실제 버전 대조 + 새 기동 확인 후 `.old` 삭제, ③ Windows 백업·저널(≤2,000자 노트 절단)·실행 실패 시 단축키/핀 복원, 포터블 열기 후 `Completed` 전이 및 다음 판 발견 |
| **G-CAD-9. 학교 NAT 200대 부하 & CPU 예산** | 부하·성능 | 200대 모의 부하 + 학교 PC `M3` 기준선 | ① 200대 부팅 확인 시작률(`6.7/s`) vs 3홉 실제 HTTP 요청률(`~1,200 req`)·재시도 분리 집계, ② 10분 대기 CPU 중앙값 `0%` 유지 |
| **G-CAD-10. Store Policy 10.2 3중 격리 & 문구·로그** | 복구·격리 | feature 그래프 + MSIX PE + 실기 + 로그 감사 | ① Windows Store feature 그래프 + 최종 MSIX PE + 자동·수동·IPC 후 네트워크 요청 `0건`, ② `ACTION_OPEN` 빈 팝업 차단, ③ `updateUi.autoSub`·`site/privacy`·`privacy-policy` 문구 일치, ④ `Shookshok.log` PII `0` 고정 열거값 포맷 준수 |

---

## 9. 고속 업데이트 알림 주기 및 무결함 3축 직교 통합 스케줄러 아키텍처 (Phase 1.5 마스터 플랜)

### 9.1 배경 및 `v1.0.0` 체감 지연 원인

`v1.0.0` 출시 직후 실기 확인에서 **"앱을 켰을 때 업데이트 알림이 바로 뜨지 않는다"** 는 UX 결함이 확인되었다. 코드 근거로 본 지연 원인은 네 가지다.

1. **macOS `FIRST_DELAY = 600`초(10분) + `EVERY = 24시간`**: [crates/tauri-plugin-screen-ink/src/update.rs](../../crates/tauri-plugin-screen-ink/src/update.rs#L31-L36)에서 앱 실행 후 10분을 기다려야 첫 확인이 돌며, 실패하거나 놓치면 다음 자동 확인까지 24시간을 대기한다.
2. **Windows `MIN_AUTO_CHECK_INTERVAL_SECS = 20 * 3600`(20시간) 영속 쿨다운**: [crates/tauri-plugin-screen-ink/src/update/windows.rs](../../crates/tauri-plugin-screen-ink/src/update/windows.rs#L16) 및 `L134-L146`에서 `settings.json`의 `update.lastCheckAt`을 기준으로 **20시간 이내 재실행 시 자동 확인을 무조건 건너뛴다.** 또한 `L423`에 고정 `3초` 선행 대기가 있어 `SCREEN_INK_UPDATE_DELAY_SECS=0`도 즉시 실행되지 못한다.
3. **절전·수면(`sleep`) 비인지 & 이벤트 미연동**: 교실 PC가 절전 상태에서 깨어나거나(`SystemEvent::Resume`) 화면 잠금이 풀려도(`Unlock`), 스케줄러 스레드는 `std::thread::sleep`에 묶여 남은 20+시간을 그대로 기다린다.
4. **부팅 직후 오프라인 실패 시 장기 침묵**: `general.autostart = true`로 PC가 켜진 직후 Wi-Fi/인증 포털 연결 전 첫 확인이 실패하면, 다음 확인까지 정규 주기(Windows 22~26h, Mac 24h) 동안 재시도하지 않는다.

---

### 9.2 코드 전수 감사 + 교차 검수 기반 24대 결함 매트릭스 (`B-01` ~ `B-24`)

단순 상수 축소만 적용하거나 v2 초안을 그대로 구현하면 **동시성·상태 일관성·후보 불일치·설치 복구 결함 24건**이 발현한다.

#### Part A: 1차 전수 감사 결함 (`B-01` ~ `B-13`)
| ID | 심각도 | 확인 코드 위치 | 결함 메커니즘 | v3 해결 방향 |
|---|---|---|---|---|
| **B-01** | **P0** | `crates/tauri-plugin-screen-ink/src/update.rs:605-623`, `L577-601` | **macOS 확인별 독립 재시도 체인 & 옛 스냅숏 재발행**: `!Idle` 또는 `snooze` 시 5분(`RETRY`)마다 `std::thread::spawn` 재귀 체인이 살아나며, 이후 새 `check()`가 돌아도 이전 체인이 종료되지 않아 옛 스냅숏을 다시 발행하거나 자정 직후 다중 발화한다. | 재귀 체인 **전면 제거**, 단일 `Condvar` 조정 스레드 + 3축 reducer 통합 (`W1.5-1`, `W1.5-2`) |
| **B-02** | **P0** | `crates/tauri-plugin-screen-ink/src/update/windows.rs:158-231`, `update.rs:497-550` | **활성 다운로드/`ready` 상태 덮어쓰기**: 다운로드·검증 중이거나 `ready` 상태여도 자동 확인이 가드 없이 `*PENDING`을 새 `Arc`로 교체(`verified_file: None`)하거나 `*STAGED_MAC = None`으로 초기화한다. | `OfferLifecycle` 3축 분리 + 작업 중인 후보 교체/철회 차단 (`W1.5-1`, `W1.5-2`) |
| **B-03** | **P0** | `update/windows.rs:233-275`, `update.rs:355-364`, `ink-app/src/ports.rs:449` | **수업 방해 및 포커스 탈취**: Windows `offer()`에 `PopupGate`가 없고 `show_update_window`가 무조건 `set_focus()`를 부른다. macOS는 `PresentationProbe` 연결이 없어 `fullscreen_app_active()`가 항상 `false`다. | 양 OS `PresentationProbe` 명시 주입 + `PopupGate` + 자동 표시 `set_focus()` 제거 (`W1.5-5`) |
| **B-04** | **P0** | `crates/tauri-plugin-screen-ink/src/update.rs:339-345` | **`X`/`Esc` 닫기 후 매시간 재팝업 루프**: 창을 닫아도 억제 기록이 없어 1시간마다 다시 열리고 포커스를 빼앗는다. | `(세션, 지역 날짜, 닫은 최대 정규화 버전)` 기반 `Suppression::Dismissed` 도입 (`W1.5-1`) |
| **B-05** | **P1** | `crates/tauri-plugin-screen-ink/src/update.rs:412-454` | **부팅 직후 오프라인 실패 시 1시간 침묵**: Wi-Fi 연결 전 첫 확인 실패 시 1시간 대기. | 시작 직후 네트워크 실패 시 `+30s → +2m → +10m`(±20% 지터, 최대 3회) 백오프 (`W1.5-1`) |
| **B-06** | **P1** | `crates/tauri-plugin-screen-ink/src/lib.rs:3959-3978`, `update.rs:431, 450` | **절전 복귀·잠금 해제·설정 재활성화 미연동**: 교실 PC가 깨어나거나 `update.auto`를 다시 켜도 `sleep`이 깨어나지 않는다. | `Resume`/`Unlock`(`15분` 가드, `10~20초`), `AutoOn`(`3초`) `Condvar` 즉시 기상 (`W1.5-2`, `W1.5-5`) |
| **B-07** | **P1** | `crates/ink-platform-windows/src/updater/fetch.rs:50-100`, `mod.rs:30-55` | **학교 NAT `429` 재시도 증폭**: `Retry-After`를 10초로 잘라 3회 블로킹 재시도하고 HTTP 함수 내 `sleep/retry`가 스케줄러를 막는다. | HTTP 내 `sleep/retry` 제거 → `RateLimited` 반환 + 초/HTTP-date 파싱 + 양의 지터 (`W1.5-3`) |
| **B-08** | **P1** | `crates/ink-app/src/package.rs:47-53`, `ink-store/src/lib.rs:179-196`, `windows.rs:134-146` | **`settings.json` 과도한 쓰기 & 시계 역행 영구 차단**: 매 확인마다 `settings.json`을 써 `rotate_backup()`을 희석시키며 `prev > now` 시 `saturating_sub`로 영구 차단된다. | `app_cache_dir/update-check-state.json` 분리 + `prev > now + 60` 즉시 리셋·저작 (`W1.5-4`) |
| **B-09** | **P1** | `crates/tauri-plugin-screen-ink/src/update.rs:490-496` | **macOS `auto=false` 시 수동 `[지금 확인]` 거부**: 개인정보 처리방침·Windows와 모순. | macOS도 `manual == true`일 때 `update.auto` 무시하고 1회 확인 허용 (`W1.5-3`) |
| **B-10** | **P1** | `crates/ink-platform-macos/src/updater.rs:123-127, 200-260` | **macOS `curl` 하드닝·취소·테스트 환경변수 부재**: 타임아웃/캐시/크기 제한/`SCREEN_INK_UPDATE_FEED`/`child.kill()` 누락. | `curl` 하드닝(종료코드+상태 결합, 멀티홉 헤더 파싱, 앱 바이트 제한, 홉 호스트 검사, `kill`+`wait`) (`W1.5-3`) |
| **B-11** | **P2** | `update.rs:505`, `windows.rs:166`, `GeneralPage.svelte:63-73` | **수동 `[지금 확인]` 조용한 드롭 & UI 1ms 완료 오인**: 경합 시 드롭되며 `ACTION_CHECK` 즉시 반환으로 스피너가 바로 꺼진다. | `manual_waiters` 합류 + `requestId` + `screen-ink://update-check-finished` 단발 종결 (`W1.5-2`, `W1.5-6`) |
| **B-12** | **P2** | `lib.rs:3972` *(커밋 `3934`)*, `settings.rs:234`, `service.rs:1664` | **온보딩 충돌 & 내보내기/초기화 결함**: `onboarding.done`이 시트 열기 전 `true`가 되며, 내보내기가 내부 키를 노출한다. | 창 세대별 `firstRunOpen`·`shortcutCapture` 가드 + 내보내기/초기화 필터 통일 (`W1.5-4`, `W1.5-5`) |
| **B-13** | **P2** | `update-ui.{ko,en}.json`, `site/privacy/index.html`, `privacy-policy.{ko,en}.md` | **고지 문구 불일치**: `"하루 한 번"` 문구가 실제 주기(`실행 시·1시간`)와 다름. | `"자동 확인은 실행 시와 약 1시간마다 합니다. 꺼도 '지금 확인'을 누르면 한 번 연결합니다."` 통일 (`W1.5-6`) |

#### Part B: 교차 검수 추가 발굴 결함 (`B-14` ~ `B-24`)
| ID | 심각도 | 확인 코드 위치 | 결함 메커니즘 | v3 수용 조건 |
|---|---|---|---|---|
| **B-14** | **P0** | `update/windows.rs:417`, `update.rs:707` | **완료 레이스 & `INSTALLING` 조기 해제**: Windows는 `Arc::ptr_eq` 실패로 `verified_file`을 저장 못 해도 바로 아래에서 옛 후보 `ready`를 발행한다. 양 OS 모두 완료 상태 확정 전에 `INSTALLING`을 먼저 `false`로 풀어 중복 작업 경합이 가능하다. | `JobId` + `OfferId` + `Step` 모두 일치할 때만 검증 파일·`Ready`·UI `revision`을 단일 락 안에서 원자 확정; 지연 완료는 `stale_result_dropped`로 폐기 |
| **B-15** | **P0** | `update/windows.rs:211`, `update.rs:530`, `UpdateFloatingWindow.svelte:292` | **철회 후보 잔존 & `expected_offer_id` 부재**: 수동/정기 확인으로 `NoUpdate`를 받아도 Windows `PENDING`·`CURRENT`와 macOS `CURRENT`가 남아 옛 업데이트 버튼이 살아있다. UI `install`·`relaunch`에 후보 ID가 없어 클릭과 후보 교체가 겹치면 잘못된 버전을 설치한다. | 검증된 전체 응답이 제안을 철회(`NoUpdate`)하면 유휴 후보·버튼·스냅숏을 `revision`과 함께 무효화; 모든 설치·재시도·적용 명령은 `expected_offer_id` 검증 |
| **B-16** | **P0** | `ink-platform-macos/src/updater.rs:50`, `L297` | **macOS 미서명 피드 & 실제 번들 버전 미검증**: macOS `Feed`에는 `release_seq`, `expires_at`, 피드 서명이 없다. 또한 `ditto` 풀기 뒤 `Info.plist`의 `CFBundleIdentifier`·실제 `CFBundleShortVersionString`을 읽지 않고 피드의 `feed.version`을 그대로 `Staged.version`에 신뢰해 넣는다. | Phase 1.5의 macOS 메타데이터는 **매번 전체 GET** (조건부 ETag 캐시 미사용). 스테이징 검증 시 `DR` + `CFBundleIdentifier` + **실제 번들 버전 > 현재 버전** 확인 후에만 `Ready` 전이 *(서명된 Mac 피드 도입 시 ETag 캐시 활성화)* |
| **B-17** | **P0** | `feed.rs:311`, `update/windows.rs:198`, §4(`142`) | **파서 순번 손실 & 긴급 중단 불완전**: 현재판 이상이면 `Ok(None)`을 반환해 확인한 `release_seq`·`expires_at`을 잃는다. 제안 있을 때만 순번 저장하고 저장 실패에도 진행하며, `--latest` 롤백만으로는 고순번을 본 기존 세션/보유 `Ready`를 철회하지 못한다. | `ValidatedFeed { seq, expires, identity, offer: Option<_> }` 반환; `Ready` 적용 직전 만료/철회 재확인; 긴급 철회는 **더 높은 순번의 서명된 안정판/철회 레코드** 게시 |
| **B-18** | **P0** | `update/windows.rs:533`, `apply_nsis.rs:38`, `ink-platform-macos/src/updater.rs:320` | **적용 직전 실패 미복구 & Mac 성급한 백업 삭제**: Windows는 설정 백업 실패를 경고만 하고 계속하며, 단축키 해제·핀 정리 뒤에 해시/NSIS 실행이 실패해도 복구 분기가 없다. Mac은 `open` 성공만으로 직후 `.old`를 `rm -rf`해 새 앱 기동 실패 시 복구본이 사라진다. | 적용은 1회만 승인(판서/녹화 저장 중 보류). Windows는 백업·저널·최종 해시 통과 후에만 단축키 해제/종료 준비하며 실행 실패 시 사용 상태 복원. Mac은 같은 볼륨 임시 번들 교체 후 **새 버전 정상 기동 확인(`prune_installed_updates` 등)** 뒤 `.old` 삭제 |
| **B-19** | **P1** | `ink-app/src/service.rs:1625`, `L1593`, `lib.rs:2306` | **가져오기·`Undo::Whole`·`update_setting` IPC의 내부 키 오염**: 내보내기 필터만 빼도 가져오기(`Settings::from_data_for`)와 `Undo::Whole`이 로컬 `lastReleaseSeq`·`inflight`를 기본값/과거값으로 덮어쓴다. `update_setting` IPC도 경로 제한 없이 내부 키를 쓸 수 있다. | 내보내기·미리보기·가져오기·되돌리기에 동일 사용자 설정 필터 적용 + 반영 순간 로컬 운영 값 보존. 내부 키 쓰기는 타입 검증된 전용 명령으로만 허용 |
| **B-20** | **P1** | `update/windows.rs:502`, `L27` | **포터블 `Ready` 영구 고착 & `NoticeOnly` 오분류**: 포터블에서 폴더 열기 후에도 `Ready`가 남아 이후 새 판 확인이 영구 차단된다. `NoticeOnly`도 채널이 `win-exe`로 내려가 버튼이 "지금 업데이트"로 보인다. | 포터블은 폴더 열기 성공 후 `Completed` 전이해 다음 확인 예약; `NoticeOnly`는 팝업 버튼 동작을 `OpenRelease`로 명시; NSIS/Mac 장기 `Ready`는 유효기간·보류 해제 경로 부여 |
| **B-21** | **P1** | `UpdateFloatingWindow.svelte:55`, `packages/ink-client/src/hub.js:32` | **UI 초기 조회 vs 구독 이벤트 역전**: 비동기 `getUpdateState()` 응답이 나중에 도착해 이미 수신한 `ready` 이벤트를 과거 `downloading`으로 덮어쓸 수 있다. | 구독 등록 완료 후 초기 조회 수행 + 조회·이벤트 모두 단조 `revision` 탑재(더 낮은 revision 폐기, 철회 `None`도 revision 메시지로 발행) |
| **B-22** | **P1** | `fetch.rs:167`, `updater/mod.rs:109`, `UpdateFloatingWindow.svelte:625` | **Windows 취소 구간 공백 & 바쁜 창 취소 UI 부재**: Windows 취소 검사가 블로킹 `read()` 전에만 있고 검증↔확정(`persist`) 사이에는 없다. UI의 진행 화면에는 `숨기기`만 있어 전송 중 취소 경로가 없다. | 숨기기(`update.hide`)는 전송 유지(창만 숨김); 취소 지원 명령(또는 진행 중 스누즈)은 작업별 `CancelToken`으로 전송·검증·확정 전 구간 검사해 `Cancelled` 반환(Mac은 `kill` + `wait` + 해당 임시 폴더 정리; 블로킹 읽기 최대 지연 시험 포함) |
| **B-23** | **P1** | `ink-app/src/ports.rs:449`, `lib.rs:3736`, `ink-platform-macos/src/lib.rs:135` | **`G2` 포트 경계 불일치**: `fullscreen_app_active()`는 `SystemProbe`가 아닌 `PackageRuntime`에 정의돼 있고, Mac에 주입되는 `UnpackagedRuntime`은 무조건 `false`를 반환한다. | 업데이터 전용 `PresentationProbe` 트레이트를 양 OS에 명시 주입(`Clear \| Blocked \| Unknown`), 자동 표시는 `Clear`에서만 허용 |
| **B-24** | **P1** | `settings.rs:99`, `update.rs:75`, `feed.rs:355`, `verify.rs:129` | **저널 2,000자 초과 거절 & 포터블 ZIP PE 검증 오류**: `update.inflight` 상한(2,000자) 때문에 긴 노트/경로 릴리스가 적용 직전 저장 실패할 수 있다. `authenticode_policy = required` 시 포터블 `.zip`에 `WinVerifyTrust`(PE용)를 호출해 실패한다. | 저널 직렬화 시 필수 복구 필드(`from`, `to`, `target_exe`, `attempts`, `awaiting_restart`) 우선 보장 후 선택 `notes` 절단; 포터블 ZIP의 minisign/SHA와 내부 `Shookshok.exe` PE Authenticode 검증 대상 분리(Phase 2 게이트 연동) |

---

### 9.3 적응형 알림 주기 및 트리거 정책표

> **측정 기준**: 모든 확인 지연/주기 수치는 **첫 메타데이터 HTTP 요청을 시작한 시각**을 기준으로 측정한다(네트워크 응답 및 `PopupGate` 해제는 별도 이벤트). Windows의 현행 고정 `3초` 선행 대기(`update.rs:423`)는 제거한다.

| 이벤트 / 트리거 | Windows (`exe-updater`) | macOS | 가드 및 세부 동작 | Store판 (`!exe-updater`) |
|---|---|---|---|---|
| **앱 시작 — 콜드 부팅 직후** (`OS uptime < 180초` 또는 조회 실패) | **15~45초** *(독립 난수)* | **15~45초** *(독립 난수)* | 200대 동시 부팅 시 평균 **6.7 확인 시작/초**(총 3홉 ~1,200 HTTP req 분산, 부하 완화 정책). Win `GetTickCount64` / Mac `sysctl kern.boottime`(`CLOCK_UPTIME_RAW`는 수면 제외라 미사용). | 비활성 (스텁 · 통신 0) |
| **앱 시작 — 일반 재실행** (`OS uptime ≥ 180초`) | **3~8초** *(독립 난수)* | **3~8초** *(독립 난수)* | 마지막 성공 후 `180초` 미경과 시 **남은 쿨다운 만료 시점에 1회** 즉시 예약(다음 1시간까지 밀리지 않음). `SCREEN_INK_UPDATE_DELAY_SECS` (`0..=3600` 클램프, `0` = 즉시) 최우선. | 해당 없음 |
| **재실행 최소 쿨다운 (`MIN_RELAUNCH_COOLDOWN`)** | **3분 (180초)** | **3분 (180초)** | `app_cache_dir/update-check-state.json`의 `last_success_utc` 기준. `prev > now + 60` 미래 시각 감지 시 즉시 교정·실행. | 해당 없음 |
| **실행 중 정기 주기 (`Periodic`)** | **1시간** (`54~66분` 무작위) | **1시간** (`54~66분` 무작위) | `Available`/`Deferred`/`Suppressed`/`Open`/재시도 가능 `Error`에서도 조회(전송·적용 중인 경우만 스킵). Win은 태그 키 기반 `If-None-Match`(`304`) 적용, Mac은 전체 GET. | 해당 없음 |
| **절전 복귀 / 잠금 해제 (`Resume` / `Unlock`)** | **10~20초** 지연 | **10~20초** 지연 | 마지막 **성공** 확인 후 **15분(900초)** 이상 경과 시 실행. 연속 이벤트는 최초 유효 예약 1개로 병합, 유효 서버 백오프 우선. | 해당 없음 |
| **설정 재활성화 (`update.auto: false → true`)** | **3초** 지연 | **3초** 지연 | 최종 반영 후 `update.auto`가 실제 `false→true`로 변했을 때만 1회 예약(유효 서버 백오프 우선). | 해당 없음 |
| **시작 직후 오프라인 백오프 (`BootRetry`)** | **+30초 → +2분 → +10분** | **+30초 → +2분 → +10분** | 전송·DNS·프록시 오류에 한해 **±20% 지터** 적용 **최대 3회** 추가 시도 후 정규 1시간 주기 합류. 서명·형식·버전 오류(`InvalidFeed`)는 미재시도. | 해당 없음 |
| **서버 혼잡 백오프 (`RateLimited` / `5xx`)** | `Retry-After` 전수 존중 (자체 백오프 상한 **300초**) | `Retry-After` 전수 존중 (자체 백오프 상한 **300초**) | 서버가 `600초`를 요청하면 **600초 전 재요청 0회**(양의 지터 추가); `300초`는 클라이언트 자체 백오프 상한. `Manual`·`Resume`·`AutoOn`도 이 하한을 지키며 `Manual`은 남은 시간을 즉시 회신. | 해당 없음 |
| **수동 `[지금 확인]` (`Manual`)** | **즉시** | **즉시** | `update.auto`·`3분` 쿨다운·`snooze`·`Dismissed` 무시(단, 서버 `retry_not_before_utc` 하한 준수). `requestId`로 정확히 1회 종결 보장. | 안내 섬 + `storeManaged` 종결 |

---

### 9.4 3축 직교 통합 스케줄러 아키텍처 & Rust 핵심 계약 (`scheduler.rs`)

v2의 단일 flat state diagram은 *"창이 열려 있거나 억제·보류된 상태에서 1시간 정기 확인이 다시 도래할 때"*, *"자정이 지나거나 `304`를 받았을 때"* 의 전이를 표현할 수 없다. 따라서 스케줄러 상태 머신을 **서로 직교하는 3개의 축(`PollState` × `OfferLifecycle` × `PopupState`)** 으로 분리해 `crates/tauri-plugin-screen-ink/src/update/scheduler.rs`에 구현한다.

```mermaid
flowchart LR
    subgraph Axes["SchedulerCore (단일 Mutex 소유 · 3축 직교 상태)"]
        direction TB
        P["PollState: Disabled | Waiting | Checking | Backoff | Stopping"]
        O["OfferLifecycle: Empty | Available | Downloading | Verifying | Ready | Applying | Error | Completed"]
        U["PopupState: Hidden | Deferred | Suppressed | Opening | Open | HiddenDuringTransfer"]
    end

    EV["Event (Startup / Tick / Manual / SystemEvent / GateChange / TransferResult / UI Action / Shutdown)"] -->|"reduce(core, event, now)"| Axes
    Axes -->|"Vec<Effect>"| FX["무락 실행기 (HTTP Check / Stream Job / PresentationProbe / MainThread Show / Cache Write / Log)"]
    FX -->|"결과 Event + 세대 ID(CheckId, JobId, ShowTicket)"| EV
```

#### 핵심 Rust 타입 및 순수 함수 시그니처
```rust
pub enum PollState {
    Disabled,
    Waiting(Deadline),
    Checking { id: CheckId, mode: FetchMode },
    Backoff { until: Deadline, cause: RetryCause },
    Stopping,
}

pub enum OfferLifecycle {
    Empty,
    Available(Offer),
    Downloading(Job),
    Verifying(Job),
    Ready(VerifiedArtifact),
    Applying(Job),
    Error { offer: Offer, step: Step, retry: RetryAction },
    Completed(OfferId),
}

pub enum PopupState {
    Hidden,
    Deferred { offer: OfferId, reasons: GateReasons },
    Suppressed { offer: OfferId, reason: Suppression },
    Opening { offer: OfferId, ticket: ShowTicket },
    Open { offer: OfferId },
    HiddenDuringTransfer(JobId),
}

pub struct SchedulerCore {
    pub poll: PollState,
    pub offer: OfferLifecycle,
    pub popup: PopupState,
    pub revision: u64,
    pub manual_waiters: Vec<RequestId>,
    pub deadlines: Deadlines,
    pub suppression: SuppressionPolicy,
}

pub fn reduce(core: &mut SchedulerCore, event: Event, now: ClockSample) -> Vec<Effect>;
pub fn next_deadline(core: &SchedulerCore, now: ClockSample) -> Option<Deadline>;
pub fn evaluate_popup(core: &SchedulerCore, gate: GateSnapshot, now: ClockSample) -> PopupDecision;
pub fn fetch_metadata(req: CheckRequest, cancel: &CancelToken) -> Result<FeedReply, CheckError>;
```

#### 전수 사건 전이 규약 (v3 확정)
| 사건 | 3축 상태 전이 및 불변식 |
|---|---|
| **정기 시각 도달 (`Tick`)** | `OfferLifecycle`이 `Available`, `Completed`, 재시도 가능 `Error`이거나 `PopupState`가 `Deferred`, `Suppressed`, `Open`이어도 메타데이터를 조회한다(`Downloading`/`Verifying`/`Ready`/`Applying` 중일 때만 교체 생략 또는 만료 확인). **같은 `OfferId`(동일 버전·동일 자산 식별자)** 면 사용자의 닫기(`Suppressed`)·오류(`Error`)·현재 탭을 그대로 유지한다. **더 새로운 후보**면 `OfferId`를 교체하고 게이트를 재평가하며, 창이 이미 `Open`이면 포커스 요청 없이 내용(`revision`)만 갱신한다. |
| **`304 Not Modified` 수신** | 메모리의 유효 검증 캐시(`now <= expires`)를 확인한 뒤 `last_success_utc`를 갱신하고 **현재 현지 날짜·`Dismissed`/`snooze` 만료·`PopupGate`를 다시 평가**한다(`Deferred`·자정 경과 해제를 즉시 반영, `.minisig` 호출은 `0회`). 캐시가 비었거나 응답 중 만료됐다면 **무조건부 전체 GET 1회**로 자동 복구한다. |
| **자정·시간대 변경·`Resume`/`Unlock`** | `304`나 다음 정기 시각을 기다리지 않고 보유 중인 유효 후보(`Available`/`Ready`)의 억제·게이트를 즉시 재평가한다. `X`/`Esc` 억제는 **`(세션, 지역 날짜, 닫은 최대 정규화 버전)`** 으로 기록해 같은 날에는 더 높은 상위 버전만 통과시키고 **자정 다음 날(또는 재실행)에는 다시 안내**한다. `"오늘은 그만"`(`update.snooze`)은 당일 상위 버전도 억제하고 다음 날 해제된다. 버전 비교는 양 OS 모두 정규화된 숫자 세그먼트 비교기를 사용한다. |
| **확인 출발 ↔ 설치 클릭 경합** | 사용자가 `[지금 업데이트]`를 클릭해 `OfferLifecycle`이 `Downloading`으로 수락되면 해당 `OfferId`를 고정한다. 이미 출발했던 백그라운드 `CheckResult`가 나중에 도착해도 세대(`CheckId` / 활성 상태) 검사를 통과하지 못하면 폐기한다(`stale_result_dropped`). 작업 중 수동 확인은 진행 중인 상태를 그대로 반환한다. |
| **숨긴 다운로드가 `Ready` 도달** | 먼저 `JobId`+`OfferId` 일치를 검증해 `VerifiedArtifact`를 `Ready`로 보존한다. 이미 `Open`인 창에는 `revision` 스냅숏만 발행(`set_focus` 0회). `HiddenDuringTransfer`였다면 `G1`~`G5` · `snooze` · `update.auto` 허용 여부를 다시 평가해 통과 시에만 표시한다(사용자가 `Ready` 상태에서 다시 닫으면 다음 틱에 강제 재개방하지 않음). |
| **수동 확인(`Manual`)이 자동 확인에 합류** | `PollState::Checking`이 **전체 GET(또는 검증 중)** 이면 `manual_waiters`에 `requestId`를 넣어 결과를 공유한다. 이미 전송된 요청이 **조건부(`If-None-Match`)이고 `304`로 끝나면**, 대기자 전원을 **`Manual` 무조건부 전체 확인 1회**에 합쳐 서명까지 검증한 뒤 종결한다. 유효한 서버 `Backoff` 중이면 네트워크 호출 없이 남은 대기 시간을 즉시 종결 회신한다. |
| **검증된 철회 (`NoUpdate` / 고순번 철회 피드)** | 서명된 전체 응답이 `NoUpdate`이면 유휴 `Available`/`Error`/스냅숏/버튼을 `Empty`로 무효화하고 `revision` 증가 이벤트를 발행한다(`B-15`). |
| **`Error` · 취소 · `Stopping`** | 같은 후보의 전송 오류는 사용자가 `[다시 시도]`를 누를 때만 재다운로드한다. 적용 오류는 `VerifiedArtifact` 유효성에 따라 적용 재시도 또는 재다운로드로 분기한다. 전송 취소는 스누즈된 `Available`로 복귀한다. `Stopping` 전환 이후 도착하는 모든 확인/다운로드 완료·표시 콜백은 폐기한다. |

- **단일 조정 스레드 + 일회성 워커**: `Condvar`는 상주 조정 스레드 **1개**가 큐·`Stopping`·마감 시각을 보호하는 mutex와 함께 사용하며, 매 기상 시 조건을 재평가한다. HTTP 조회·스트리밍 다운로드는 제한된 일회성 작업으로 넘겨 실행 중에도 `AutoOff`·`Manual`·`Shutdown`을 즉시 수용하고, 진행률은 작업별 최신 값으로 coalescing하되 완료·취소 이벤트는 절대 유실시키지 않는다.

---

### 9.5 잠금 계층 불변식 & 교착(Deadlock) 0 규약

Windows WebView2 생성 교착 이력(`73b7c59`)의 재발을 막기 위해 **업데이터 전체 경로에서 "한 번에 한 종류의 락만 소유"** 하는 단일 잠금 규약을 강제한다.

1. **잠금 단계 분리 (절대 중첩 금지)**:
   - **Step A (`Ink` 락 단독)**: 설정(`update.auto`, `update.snooze`, `lastReleaseSeq`, `inflight`), `mode()`, `onboarding_pending` 등 필요한 불변 스냅숏만 값 복사하고 **즉시 `Ink` 락을 해제**한다.
   - **Step B (`SchedulerCore` 락 단독)**: 스냅숏과 이벤트를 입력으로 `reduce()`를 실행해 상태 전이와 `Vec<Effect>` 목록만 꺼내고 **즉시 `SchedulerCore` 락을 해제**한다.
   - **Step C (무락 I/O · OS 질의 · UI 실행)**: HTTP 요청, 파일 I/O, `PresentationProbe` OS 질의, `app.emit()`, `app.run_on_main_thread(...)`는 **어떤 뮤텍스도 잡지 않은 상태**에서만 호출한다.
2. **레거시 전역 락 통합**:
   - 기존의 `CURRENT`, `PENDING`, `OFFERED_MAC`, `STAGED_MAC` 개별 뮤텍스는 과도기 중 `SchedulerCore` 소유 후보·산출물과 파생 스냅숏으로 통합하며, 과도기에도 한 락을 쥔 채 다른 락이나 메인 스레드를 기다리지 않는다.
   - `InkService::save_update_record()`의 **"서비스 잠금 안에서는 트레이·웹뷰 통지를 기다리지 않는다"** 불변식(`crates/ink-app/src/package.rs:36`)을 그대로 유지한다.
3. **`Opening` → `Open` 티켓 검증**:
   - `PopupState::Opening { offer, ticket }`을 발행한 뒤 `app.run_on_main_thread` 내부에서 창을 실제로 보이기 직전에 `ticket` 세대·`offer` 일치·`PresentationProbe` 차단 여부를 한 번 더 확인하고, 실제로 창이 표시된 뒤에야 `PopupShown(ticket)` 이벤트로 `Open`을 확정한다. 빌드·표시 실패 시 `PopupShowFailed`를 회신해 `Hidden`/`Deferred`로 복구한다.

---

### 9.6 방해 금지 가드(`PopupGate`) · `PresentationProbe` · 억제 진리표

#### 1) `PopupGate` 5조건 & `PresentationProbe` 계약
| 조건 | Windows 판정 | macOS 판정 | 비고 |
|---|---|---|---|
| **G1. 앱 모드 유휴** | `Ink::mode() == Mode::Idle` | 동일 | `Capture`·`Draw`·`LiveZoom`·`Recording` 중 차단 |
| **G2. 전경 전체화면 없음 (`PresentationProbe`)** | `PresentationProbe::probe()` → `SHQueryUserNotificationState` + `foreground_covers_monitor()` (`Clear \| Blocked \| Unknown`) | *(신규)* `CGWindowListCopyWindowInfo(.optionOnScreenOnly \| .excludeDesktopElements)` 재사용(`windows.rs:87`) | **자동 표시는 `Clear`에서만 허용**(`Blocked`/`Unknown`은 모두 `Deferred`). Mac은 추가 TCC 권한(화면 기록·손쉬운 사용) 불필요, `capture::warm()` 호출 `MacScreen::layout()` 사용 금지, 활성 모든 디스플레이(주 화면 발표자 노트+보조 화면 슬라이드 포함)·비Zero layer 특수 발표 창·노치/자동 숨김 메뉴바 허용 오차·Finder 일반 창 포함 평가, 일반 최대화/Stage Manager 불확실 시 `Unknown` 보류 |
| **G3. 보안 데스크톱·잠금 아님** | `OpenInputDesktop != Default` | `CGSSessionScreenIsLocked` | `Unlock` 이벤트 시 즉시 `GateChange` 재평가 |
| **G4. 온보딩·키테스트 비활성** | 네이티브 `onboarding_pending` 플래그 + 창 세대별 `firstRunOpen` + `shortcutCapture(active)`(`arming` 포함) | 동일 | `lib.rs:3972`에서 `onboarding.done`이 시트 표시 전 `true`로 저장되므로 설정값 대신 **런타임 UI/창 세대 상태**로 판정. 부모 `SettingsWindow.svelte`가 `shortcutCapture` 소유자 단일화(`FKeyVerifyCard` 중복 호출 제거), `20초` 안전 타이머는 **메인 큐 내부에서 세대 재확인**, `blur`는 키 캡처만 풀고 열린 온보딩은 유지 |
| **G5. 안전 표시(포커스 미탈취)** | `show_update_window` **자동 표시 경로에서는 `set_focus()` 제거** | 동일 | `set_focus()`는 사용자가 트레이/설정에서 직접 열 때만 호출 |

- **게이트 해제 감시 전략**:
  - `Mode`, 잠금·해제, 디스플레이 변경, 설정/온보딩 생명주기는 **이벤트**로 즉시 깨운다.
  - 외부 앱 전체화면 종료(`Blocked/Unknown → Clear`)는 OS 방송 이벤트가 없으므로, **`PopupState::Deferred`이고 외부 화면 판정이 이유에 포함된 동안에만 `15~30초` 타이머 1개**를 둔다. 잠금·스누즈·`auto=false` 등 다른 이유로 표시 불가일 때는 외부 창을 열거하지 않는다(**`Deferred` 밖 게이트 폴링 `0회`**).

#### 2) 억제 계약 5×5 진리표 (`X`/`Esc` vs `"오늘은 그만"`)
| 사용자/시스템 동작 | 현재 세션 동일 버전 (`v1.0.1`) | 현재 세션 상위 버전 (`v1.0.2`) | 같은 날 앱 재실행 (`v1.0.1`) | 다음 날 지역 자정/시간대 변경 (`v1.0.1`) | 수동 `[지금 확인]` 클릭 |
|---|---|---|---|---|---|
| **아무것도 안 누름** | 이미 `Open` 시 재팝업 0 | `OfferId` 교체, `Open` 시 내용만 갱신 | `3분` 경과 후 다시 안내 | 다시 안내 | 즉시 창 앞으로(`set_focus`) |
| **`X` / `Esc` (`update.hide`)** | **억제** `(세션, 오늘, "1.0.1")` | **즉시 표시** (`1.0.2 > 1.0.1`) | **다시 안내** (`3분` 경과 후) | **다시 안내** (`304` 포함 자정 재평가) | **즉시 표시** |
| **`"오늘은 그만"` (`update.snooze`)** | **억제** (`update.snooze = 오늘 YYYY-MM-DD`) | **억제 유지** (당일 피로 방지) | **억제** | **다시 안내** (`304` 포함 자정 재평가) | **즉시 표시** |
| **진행 중 숨김 → `Ready` 도달** | 진행 보존; 완료 시 `G1~G5`·스누즈·`auto` 재적용 후 표시 | 완료 시까지 기존 진행 보존 | 재실행 시 재확인 | 재확인 | **즉시 진행 창 앞으로** |
| **적용 2회 연속 실패 (`update.inflight`)** | `blocks_offer == true` 자동 팝업 중단 | **다시 안내** (`attempts` 리셋) | **억제** (무한 루프 차단) | **억제** | **수동 시도 허용** |

---

### 9.7 HTTP · 조건부 캐시 · 플랫폼 어댑터 · 안전 적용/롤백 규격

#### 1) Windows (`reqwest 0.13.5` + 태그 기반 ETag + 프록시 대응)
- **교차 출처 리디렉션 & ETag**: `reqwest 0.13.5` 원문상 자격증명 헤더만 제거하고 `If-None-Match`는 홉 간 유지되므로 별도 헤더 재주입이 필요 없다. 단, **다른 태그에서 같은 ETag 문자열이 절대 나오지 않는다는 가정은 폐기**하고, 메모리 캐시 키를 **`(논리 피드 URL, 해석된 태그/자산 식별자, ETag, 대상 백엔드, authenticode_policy)`** 로 고정한다. 각 리디렉션 홉은 `ALLOWED_HTTPS_HOSTS`로 검증하고, `.minisig` 역시 피드가 최종 해석된 **동일 버전 태그 URL**에서 받아 `latest` 교체 중 경합을 막는다. 서명된 일시 CDN 쿼리 URL은 캐시하지 않는다.
- **학교 프록시 대응**: **논리 확인 1회당 `reqwest::Client` 1개**를 생성해 `.json`과 `.minisig` 요청이 TLS 세션을 공유하되, 다음 확인에서는 OS의 최신 `ProxyEnable`/`ProxyServer`/`ProxyOverride`를 즉시 반영한다(PAC/WPAD 학교망은 별도 실기 확인).
- **구조화 응답 & `Retry-After` 통합**: HTTP 함수 내부의 `sleep/retry` 루프를 제거하고 `FeedReply { NotModified | Fresh(ValidatedFeed) }` 또는 `CheckError { RateLimited(retry_at) | InvalidFeed | Transport }`를 반환한다. `Retry-After`는 정수 초와 RFC 9110 HTTP-date(응답 `Date` 헤더가 유효하면 시계 편차 보정)를 모두 파싱해 스케줄러의 단조 마감으로 넘긴다.

#### 2) macOS (`curl` 하드닝 + `Info.plist` 실측 검증)
- **Phase 1.5 전체 GET 정책 (`B-16`)**: 현행 `latest-mac.json`은 `release_seq`, `expires_at`, 피드 서명이 없으므로 `VerifiedFeedCache` 조건부 캐시를 쓰지 않고 매 확인 시 전체 GET한다(추후 서명된 Mac 피드 도입 시 활성화).
- **`/usr/bin/curl` 하드닝 (실측 `curl 8.7.1` 근거)**: `-f -L` 조합에서 `302 → 304`는 종료 `0`(본문 0B), `429`는 종료 `22`지만 `Retry-After` 헤더 판독 가능, chunked 응답에서 `--max-filesize` 초과는 종료 `63`으로 동작한다. 구현 시 ① 종료 코드와 최종 HTTP 상태 함께 판정, ② `-D` 덤프에서 `CONNECT`·`1xx`·`3xx` 중간 헤더 제거 후 최종 200 응답만 채택, ③ 8.4.0 미만 `curl` 대비 앱 측 바이트 상한(`256 KiB`) 초과 시 자식 회수, ④ 홉 이동 전 허용 호스트 검사, ⑤ `--connect-timeout 10`, `--max-time 15`, `-H "Cache-Control: no-cache"`, `SCREEN_INK_UPDATE_FEED` 지원, 취소 시 `child.kill()` + `wait()` + 해당 작업 임시 폴더만 정리를 구현한다.
- **스테이징·교체 검증 강화 (`B-16`, `B-18`)**: `ditto` 해제 후 **새 `.app/Contents/Info.plist`에서 `CFBundleIdentifier`와 실제 `CFBundleShortVersionString`을 직접 읽어** DR 일치 + 실제 번들 버전 > 현재 실행 버전이 확인될 때만 `Ready`로 전이한다. `install()`은 같은 볼륨의 임시 경로를 통해 교체하고, **`open` 직후 백업을 지우지 않고 새 버전 정상 기동 후(`prune_installed_updates` 시점)에만 옛 `.old`를 정리**한다.

#### 3) Windows 안전 적용 · 복구 · 포터블/PE 분리 (`B-18`, `B-20`, `B-24`)
- **적용 직전 재검사**: `Ready` 후 장시간 대기한 경우 `[지금 다시 시작하여 적용]` 시점에 만료(`expires_at`)·철회 여부를 확인하고, 판서·녹화 저장 중이면 보류한다.
- **저널 크기 보장 & 롤백**: `update.inflight`(최대 2,000자)는 필수 복구 필드(`from`, `to`, `target_exe`, `attempts`, `awaiting_restart`)를 우선 직렬화한 뒤 남는 바이트에 맞춰 `notes`를 절단한다. 설정 백업 → `update.inflight` 기록 → 최종 SHA-256 검증을 모두 통과한 뒤에만 단축키 해제·핀 정리·종료(`app.exit(0)`)를 실행하며, `launch_nsis_update` 실패 시 해제한 단축키와 사용 상태를 즉시 복원한다.
- **포터블 & `NoticeOnly`**: 포터블 ZIP은 `reveal_path` 성공 시 `OfferLifecycle::Completed`로 전이해 다음 판 탐색을 재개한다. `authenticode_policy == required`일 때 포터블은 ZIP 자체(`WinVerifyTrust` 미지원)가 아니라 내부 `Shookshok.exe` PE를 대상으로 검증한다. `NoticeOnly`는 팝업 내 `OpenRelease` 동작으로 분기한다.

---

### 9.8 영속성 · 캐시 분리 · 설정 격리 · 종료 생명주기

1. **`app_cache_dir/update-check-state.json` 분리 저장 (`G-CAD-7` & `B-08`)**:
   - `last_success_utc`와 `retry_not_before_utc`를 `settings.json`이 아닌 설치·채널별 `app_cache_dir/update-check-state.json`에 원자 교체로 저장한다(`ETag`·피드 본문·노트·URL 저장 금지).
   - 최초 업그레이드 시 기존 `settings.json`의 `update.lastCheckAt`을 1회 호환 읽기로 승계하며, 이후 **같은 `release_seq`의 무변경/`304` 확인에서는 `settings.json` `mtime`·`revision`·`JsonFileStore::rotate_backup()` 변동이 `0건`** 이어야 한다(최신 `lastReleaseSeq` 상승·저널·`update.snooze` 변경만 `settings.json` 내구성 사건으로 기록).
   - **시계 역행 자가 복구**: `prev > now + 60` 감지 시 즉시 쿨다운을 해제하고 더 작은 값이라도 `last_success_utc`에 교정 저장한다.
   - **포터블 읽기 전용 모드**: 쓰기 가능한 위치가 없으면 `update-check-state.json` 및 `data\`/사용자 프로필에 몰래 기록하지 않고 메모리 전용으로만 동작한다(세션 내 억제·검증·수동 확인 유지, 프로세스 간 3분/순번 영속 보장은 제외).
2. **설정 내보내기 · 가져오기 · 되돌리기 · IPC 격리 (`B-19`)**:
   - `export_file()`, `preview_import()`, `apply_import()`, `Undo::Whole`, `reset_all()` 모두에 **동일한 사용자 설정 필터**(`update.auto`만 포함; `INTERNAL_RUNTIME_KEYS = ["update.snooze", "update.lastCheckAt", "update.lastReleaseSeq", "update.inflight", "update.coexistenceNotified"]` 제외)를 적용해 반영 시점의 로컬 순번·저널이 지워지거나 과거 값으로 되돌아가지 않게 한다.
   - 일반 `update_setting` IPC(`lib.rs:2306`)에서 `INTERNAL_RUNTIME_KEYS` 직접 쓰기를 거부하고, 타입 검증된 전용 명령(`ACTION_SNOOZE`·내부 `save_update_record`)만 허용한다.
3. **종료 생명주기 (`lib.rs:4116-4128`)**:
   - 트레이 상주용 `RunEvent::ExitRequested { code: None }`에서는 스케줄러를 끄지 않는다. 실제 종료(`ExitRequested { code: Some(_), .. }`)에서 `Stopping`을 통지해 대기/예약을 닫고 `RunEvent::Exit`에서 남은 dirty 상태를 멱등 flush한다(단, 메인 스레드에서 네트워크 스레드를 `join()`해 종료가 멈추지 않게 한다).

---

### 9.9 UI 이벤트 계약 · 문구 · 개인정보 처리방침 · Store Policy 10.2 경계

1. **스냅숏 역전 차단 & 수동 종결 이벤트 (`B-15`, `B-21`)**:
   - `UpdateFloatingWindow.svelte`는 이벤트 구독 등록을 마친 뒤 `getUpdateState()`를 호출하며, 조회와 이벤트 양쪽에 단조 `revision`을 포함해 더 낮은 `revision`을 폐기한다. 철회(`Empty`)도 `revision`을 올려 버튼을 무효화한다.
   - `update.install`·`update.retry`·`update.relaunch`는 `expected_offer_id`를 전달하고, `UpdateSnapshot`에 `availableActions`(또는 `NoticeOnly` → `OpenRelease`)를 명시한다.
   - `GeneralPage.svelte` `[지금 확인]`은 고유 `requestId`를 생성해 `screen-ink://update-check-finished` 이벤트가 `latest | available | active | deferred | rateLimited | failed | storeManaged | cancelled` 중 하나로 **정확히 1회 종결**될 때만 스피너를 푼다(유실·재마운트 시 `requestId` 상태 조회, 타임아웃을 `"최신"`으로 오표시 금지).
2. **UI · 개인정보 처리방침 · 주석 통일 문구 (`B-13`)**:
   - **한국어**: `"자동 확인은 실행 시와 약 1시간마다 합니다. 꺼도 '지금 확인'을 누르면 한 번 연결합니다."` (대상: `updateUi.autoSub`, `site/privacy/index.html` §4 + `gh-pages` 재발행, `docs/store/privacy-policy.ko.md` §4, `settings.rs`·`lib.rs` 주석)
   - **영어**: `"Automatically checks on launch and about every hour. Clicking 'Check now' connects once even when off."` (대상: `updateUi.autoSub` en, `site/privacy/index.html` `#en`, `docs/store/privacy-policy.en.md`)
3. **Microsoft Store Policy 10.2 경계 (`!exe-updater`)**:
   - `scheduler.rs`, HTTP 클라이언트, `PresentationProbe` 업데이터 배선, `SystemEvent::Resume/Unlock` 업데이터 훅은 **`#[cfg(any(target_os = "macos", all(windows, feature = "exe-updater")))]`** 로 감싸 Store 바이너리에서 완전 제외한다.
   - Store 스텁(`windows_store_stub.rs`)은 `check(manual)` 시 `update.storeManaged` 섬 + `storeManaged` 종결만 발행하며, **공통 `ACTION_OPEN`에서도 Store 판·유효 후보 없음 시 빈 팝업을 열지 않도록 차단**한다.
   - 출시 검증은 **feature 그래프 점검 + 최종 Store MSIX 내부 PE 문자열 검사 + Store 앱 실행 중 자동/수동/IPC 네트워크 `0건`** 의 3중으로 확인한다.

---

### 9.10 관측성 & 개인정보 0 (`R-LOG-1`) 구조화 로그 규격

`Shookshok.log`(2 MB, `KeepOne`)에는 **고정 열거값·프로세스 내 일련번호(`check_id`, `job_id`, `request_id`)·수치(`http`, `elapsed_ms`, `gate`)만** 기록한다.
- **표준 이벤트 키**: `check_started`, `check_finished`, `popup_shown`, `popup_deferred`, `focus_requested`, `stale_result_dropped`, `transfer_finished`, `apply_prepared`, `apply_rollback`
- **로그 예시**: `event=check_finished platform=win channel=nsis trigger=resume check_id=7 outcome=not_modified http=304 elapsed_ms=184 popup=deferred gate=fullscreen`
- **절대 기록 금지**: 전체 URL/서명 쿼리 파라미터, 프록시 주소, 외부 앱 창 제목/소유 앱/PID, 사용자 경로/파일명, 원문 HTTP 본문 또는 자식 프로세스 stderr 원문.

---

### 9.11 4단계 파일별 구현 순서 (Implementation Blueprint)

| 단계 | 순서 | 핵심 대상 파일 | 완료 조건 |
|---|---|---|---|
| **Stage 1** | 코어 상태 머신 & 락 계층 (`W1.5-1`, `W1.5-2`) | `update/scheduler.rs`, `update.rs`, `update/windows.rs` | 3축 reducer · `Condvar` 단일 스레드 · 락 분리 · `JobId`/`OfferId`/`expected_offer_id` 원자 확정 · `windows.rs:590` 테스트 분리(무교착 저장 vs 온보딩 보류) |
| **Stage 2** | HTTP · 캐시 · 안전 적용 · 설정 격리 (`W1.5-3`, `W1.5-4`) | `ink-platform-windows/src/updater/*`, `ink-platform-macos/src/updater.rs`, `ink-app/src/{package.rs,service.rs}`, `ink-domain/src/settings.rs` | `ValidatedFeed`/`FeedReply`/`CheckError`, `Client` 공유·태그 ETag, `curl` 하드닝·번들 실측 대조, `update-check-state.json` 분리, 백업·저널·실패 복원, 내보내기/가져오기/되돌리기/`update_setting` 필터 통일 |
| **Stage 3** | `PresentationProbe` · `G4` · 종료 훅 · UI (`W1.5-5`, `W1.5-6`) | `ink-app/src/ports.rs`, `ink-platform-{windows,macos}/`, `lib.rs`, `packages/ink-client/`, `packages/ink-ui/`, `site/privacy/`, `docs/store/` | 양 OS `PresentationProbe`, `Deferred` 외부 화면 `15~30초` 폴링, `G4` 창 세대/`shortcutCapture` 단일화, `revision` + `update-check-finished`, 문구·개인정보 동기화 |
| **Stage 4** | Store 경계 · 관측 로그 · 5대 시험군 (`W1.5-7`, `W1.5-8`) | `windows_store_stub.rs`, `lib.rs`, `scripts/release-verify.mjs`, 전체 테스트 스위트 | `cfg` 경계 + `ACTION_OPEN` 차단, `R-LOG-1` 로그 검증, §8.3 `G-CAD-1`~`G-CAD-10` 전수 통과 |
