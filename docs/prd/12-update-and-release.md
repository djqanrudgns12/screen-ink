# 12. Windows·macOS 배포 채널 및 인앱 자동 업데이트 고도화 PRD

- **문서 상태**: 초안 (구현 계획 포함 · **2026-11-30 SignPath 1차 미승인 반영**)
- **작성일**: 2026-11-30
- **기준 커밋**: `50145a0` (`75dff8f` 이후) · `2026-11-30 17:47 KST` SignPath Foundation 1차 신청 미승인(대외 인지도 부족, 보류·추후 재신청) 반영
- **선행·연관 문서**: [11-distribution.md](11-distribution.md) · [msix-packaging.md](../store/msix-packaging.md) · [signpath/README.md](../release/signpath/README.md) · [signpath/policy.md](../release/signpath/policy.md)
- **비교 참조**: `D:\vibecoding\Tidy-Task-Local` (`src-tauri/src/app_update.rs`, `scripts/release-build.mjs`, `scripts/release-verify.mjs`, `scripts/lib/updaterRelease.mjs`)
- **교차 검토 반영**: Claude Opus 5.5 (`xhigh`) 1차 아키텍처 검토 + Astra 6.2 (`xhigh`) 코드·정책 교차 검수 통합

---

## 1. 목적 · 4대 목표 · 범위 · 코드 기준 전제

### 1.1 최우선 가치 및 4대 목표
- **최우선 가치**: **사용자 편의성**(수동 재다운로드·설치 과정 소거)과 **배포 안정성**(서명 무결성·학교망 호환·장애 시 기존 앱 보존).
- **4대 목표**:
  1. **SmartScreen 무경고/최소화 배포**: 일반 사용자는 **Microsoft Store(첫날부터 SmartScreen 0)** 를 1순위 공식 서명 채널로 사용하고, 직접 배포 파일은 초기 무서명(`minisign` 무결성 검증 + 인앱 자동 업데이트로 MotW 미부착)으로 운영하다가 추후 SignPath 재신청 승인(또는 공인 CA 확보) 시 Authenticode 코드 서명을 추가한다.
  2. **학교 PC 등 전 환경 호환성**: 관리자 권한 없음(`currentUser`), 동일 공용 NAT IP(50~300대 동시 부팅), 조직 루트 TLS 검사 프록시, PowerShell 제한, Store/AppInstaller 차단, 복원 솔루션(C: 매일 초기화) 환경에서 모두 정상 동작한다.
  3. **Microsoft Store 동시 배포**: Microsoft Store Policy 10.2를 준수하기 위해 Store 빌드에서 외부 자체 업데이터 코드를 컴파일 단계부터 완전히 제외한다.
  4. **인앱 푸시 알림 & 원클릭 자동 진행**: 실행 시 새 버전이 있으면 이미 구현된 업데이트 팝업을 띄워 변경 내역 확인 → 다운로드 → 검증 → 자동 설치·재시작까지 인앱에서 완료하고, 초기 우선 배포 사용자도 추후 공인 서명판(SignPath 재신청 승인 등)으로 수동 재다운로드 없이 자동 승계된다.

### 1.2 범위 및 비목표 (Non-Goals)
- **범위에 포함**:
  - Windows `win-exe` 인앱 자동 업데이트 백엔드 구현 및 기존 `UpdateFloatingWindow.svelte` 연결
  - Store MSIX vs NSIS `.exe` 빌드 경계 분리(`exe-updater` Cargo feature) 및 동시 설치 감지·충돌 방지
  - SignPath Foundation(Authenticode) + `screen-ink` 전용 `minisign` 이중 서명 CI 파이프라인
  - `latest-win-exe.json` 정적 피드 스키마 및 `scripts/release-verify.mjs` 자동 검증 스크립트
  - 개인정보 처리방침·SignPath 신청 문서의 실제 네트워크 동작 일치 정정
- **비목표 (명시적 제외)**:
  - **업데이트 알림 UI 재설계 금지**: `75dff8f`에서 구현된 `UpdateFloatingWindow.svelte` · `updatePopup.js` · `UpdateSnapshot` 계약을 그대로 재사용한다.
  - **추가 알림 UX / 수업 방해 고도화 금지**: 별도의 3층 알림(상단 배너·트레이 배지 등) 신설이나 수업 중 알림 지연·차단 UX 고도화는 하지 않는다. 실행 시 새 판이 있으면 팝업으로 알리고, 사용자가 `"오늘은 그만"`(`update.snooze`)을 누르면 오늘 다시 띄우지 않는 기존 동작을 유지한다.
  - **Direct MSIX (`.appinstaller`) 신규 공개 영구 동결**: 실사용자가 0명이고 이중 설치·학교 차단 리스크가 크며, 2026-11-30 SignPath 1차 미승인으로 심사 증거 유지 필요도 종료되어 신규 공개를 중단한다(공개 Draft 미첨부).
  - **Portable ZIP 자동 자기 교체(1단계 제외)**: 1단계에서는 새 버전 알림·검증된 ZIP 다운로드·기존 `data\` 보존 안내까지만 제공한다.

### 1.3 코드에서 확인한 필수 전제
1. **`75dff8f` 커밋으로 UI·상태 계약은 이미 준비됨**:
   - `packages/ink-ui/src/lib/models/updatePopup.js`에 `'win-exe'` 채널 프로파일(`minisign · SHA-256 검증`, `지금 다시 시작하여 적용`, `stepApply`), `UpdateSnapshot`, `FeedNotes`(`highlights` 최대 2 + `changes` 최대 3 또는 `string[]` 자동 분리)가 이미 구현되어 있다.
   - `apps/screen-ink/src-tauri/tauri.conf.json`, `Cargo.toml`, `package.json` 등은 `75dff8f`에서 전역 `1.0.0`으로 상향 커밋되어 있다.
2. **현재 비어 있는 영역 (`win-exe` 백엔드 · 빌드 격리 · 이중 서명 CI)**:
   - `crates/ink-platform-windows/src/updater.rs`와 `crates/tauri-plugin-screen-ink/src/update/windows.rs`는 여전히 `latest-win.json`과 `.msix` URL만 허용(`OfferSource::MsixFile`)하고 탐색기 열기(`reveal_path`)로 끝난다.
   - `.github/workflows/release-msix.yml`은 Store MSIX와 NSIS가 같은 `--no-bundle` exe를 공유하고, `latest-win-exe.json` 및 `minisign` 서명·검증 단계가 없다.
3. **공개 `v0.4.0` Windows 사용자는 1회 수동 갱신 불가피**:
   - `v0.4.0`의 비패키지 업데이터는 `latest-win.json`에서 `.msix`만 허용하므로 어떤 피드를 올려도 NSIS `.exe`로 자동 승계할 수 없다.
   - **`latest-win.json`은 앞으로도 영구 미게시**하여 `0.4.0` 사용자가 별개 MSIX 앱으로 이중 설치되지 않도록 막고, `0.4.0` 사용자에 한해 새 설치본 1회 덮어쓰기(같은 `identifier` · `%APPDATA%\Shookshok` 설정 보존)를 안내한다.
4. **개인정보 처리방침·신청 문구 불일치 즉시 정정**:
   - `site/privacy/index.html` §4(업데이트 통신을 OS만 처리한다고 기재), `docs/release/signpath/README.md` 40행(네트워크 요청 0이라고 기재), `docs/store/privacy-policy.ko.md` §4(`latest-win.json` · `curl.exe` 기재)를 실제 동작과 일치하도록 즉시 정정해야 한다.
5. **`latest-mac.json` 하위 호환 유지**:
   - 기존 맥 클라이언트는 `notes: Vec<String>`으로 파싱한다(`crates/ink-platform-macos/src/updater.rs`). `latest-mac.json`은 추가 필드만 허용하고 기존 `notes` 배열 형식을 깨뜨리지 않는다.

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
   - **확인 주기**:
     - 앱 시작 후 **10~45초 무작위 지연** 뒤 첫 확인(실행 직후 알림 요구 충족 + 학교 NAT 수십~수백 대 동시 기동 요청 분산)
     - 이후 **24시간 ± 2시간 무작위** 주기(`update.lastCheckAt` 저장으로 당일 재부팅 시 중복 호출 생략)
     - `update.auto = false`일 때는 자동 확인 통신 0을 유지하되, 설정 › 일반의 `[지금 확인]` 수동 클릭은 즉시 확인을 허용한다.
   - **기존 `UpdateFloatingWindow.svelte` 연동**:
     - 새 판이 확인되고 오늘 `update.snooze` 날짜와 다르면, 기존 `UpdateSnapshot`(`channel: "win-exe"`, `notes.highlights`/`changes`, `size_bytes`, `release_url`)을 발행해 `UpdateFloatingWindow.svelte`를 연다.
     - `"오늘은 그만"` 클릭 시 `update.snooze`에 오늘 지역 날짜(`YYYY-MM-DD`)를 저장해 오늘 더 이상 자동으로 띄우지 않는다.
     - **Portable 판(`channel: "win-portable"`)** 은 1단계에서 다운로드·minisign/SHA-256 검증까지 수행한 뒤 `reveal_path` + `data\` 보존 안내를 표시한다.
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

### 버전 전략 결정 사항 (착수 전 1회 확정 필요)
현재 커밋(`75dff8f`)이 이미 `1.0.0`으로 상향되어 있으므로 아래 두 옵션 중 하나를 택해 진행한다:
- **A안 (권장 — `1.0.0` 유지 + 출고 전 리허설 분리)**: 현재 `1.0.0`에 `win-exe` 업데이터·Store 격리를 구현하되, `v1.0.0` 태그를 **일반 공개하기 전** 로컬/비공개 시험 피드(`SCREEN_INK_UPDATE_FEED`)로 `1.0.0 → 1.0.1-rc` 자동 업데이트 리허설을 먼저 통과한다. 이후 시험군에 `v1.0.0`을 우선 배포하고, SignPath 승인 완료 시 `v1.0.1` 서명판으로 자동 승계 후 Store와 함께 대대적 공개.
- **B안 (보수적 — `0.5.0 → 0.5.1 → 1.0.0`)**: 작업 버전만 `0.5.0`으로 내려 시험군 배포(`0.5.0`) 및 현장 자동 업데이트 리허설(`0.5.1`)을 마치고, SignPath+Store 승인 완료 시점에 `1.0.0` 정식 번호를 붙인다.

### Phase 0: 심사 정합성 & 선행 정리 (코드 기능 변경 없음)

| ID | 작업 항목 | 대상 파일 | 세부 내용 및 완료 기준(DoD) |
|---|---|---|---|
| **W0-1** | 개인정보·신청 문구 일치 정정 | `site/privacy/index.html`, `docs/store/privacy-policy.ko.md`, `docs/store/privacy-policy.en.md`, `docs/release/signpath/README.md` | ① Store 판 = 통신 0, ② NSIS/Portable/Mac = `update.auto` 켜짐 시 GitHub Releases 정적 피드만 조회(식별자 미전송, 끄면 통신 0), ③ 구 주소 `latest-win.json`·`curl.exe` 문구 현행화, ④ `gh-pages` 재발행 |
| **W0-2** | 공개 Draft 첨부 안전장치 | `.github/workflows/release-msix.yml`, `scripts/release-win.ps1` | SignPath 심사 증거용 Direct MSIX 빌드는 유지하되 `attach-draft` 목록에서 무서명 Direct MSIX·`.appinstaller`·무서명 Store MSIX 제외. `release-win.ps1`의 `latest-win.json` 기본 첨부 경로 차단 |
| **W0-3** | 전용 minisign 키 발급·백업 | (오프라인 생성, 소스에 공개키만 상수 등록) | `K1`/`K2` 키쌍 생성, 오프라인 백업 2곳 + GitHub `release-signing` Environment 생성(승인자 필수, `v*` 태그 제한) |

### Phase 1: `win-exe` 백엔드 · Store 격리 · 검증 도구 구현 (초기 우선 배포판)

| ID | 작업 항목 | 대상 파일 | 세부 내용 및 완료 기준(DoD) |
|---|---|---|---|
| **W1-1** | Store 컴파일 경계 분리 | `apps/screen-ink/src-tauri/Cargo.toml`, `crates/tauri-plugin-screen-ink/Cargo.toml`, `crates/ink-platform-windows/Cargo.toml`, `crates/ink-domain/src/package.rs`, `crates/ink-platform-windows/src/lib.rs`, `crates/tauri-plugin-screen-ink/src/update.rs` | `exe-updater` feature 전파(기본 off), 공용 날짜 유틸 분리, Store+`exe-updater` `compile_error!` 가드, `UpdateBackend` 열거형 재정의. Store 빌드 PE에서 외부 업데이터 심볼·URL 문자열 0건 확인 |
| **W1-2** | `win-exe` 다운로드·검증·NSIS 적용 구현 | `crates/ink-platform-windows/src/updater.rs` (하위 모듈 `feed.rs`, `fetch.rs`, `verify.rs`, `apply_nsis.rs`), `crates/tauri-plugin-screen-ink/src/update/windows.rs` | ① `reqwest(native-tls, system-proxy)` 스트리밍 다운로드(64MB 상한·조각 30초·취소·허용 호스트 리디렉션 검사), ② 피드 `.minisig` + 자산 `SHA-256`/minisign(이중 공개키 `K1`/`K2`, trusted comment 바인딩) 검증, ③ PowerShell 대신 `WinVerifyTrust` 구현, ④ `settings.pre-<from>.json` 백업 + `update.inflight` 저널 + 정상 종료 후 `/P /UPDATE /R` 적용, ⑤ Portable 판은 ZIP 검증 다운로드 + `reveal_path` + `data\` 안내, ⑥ 수동 `[지금 확인]`은 `update.auto=false`여도 허용 |
| **W1-3** | 기존 팝업 UI 연결 & Store↔NSIS 공존 | `crates/tauri-plugin-screen-ink/src/update/windows.rs`, `crates/tauri-plugin-screen-ink/src/lib.rs`, `packages/ink-ui/src/lib/screens/GeneralPage.svelte`, `crates/ink-domain/src/settings.rs` | ① 기존 `UpdateFloatingWindow.svelte`에 `channel: "win-exe"`/`"win-portable"` 연결(UI 재설계 없음), ② 시작 지연 10~45초 무작위 + `update.lastCheckAt` 기반 24±2시간 주기, ③ Store↔NSIS 중복 실행·이중 설치 감지 1회 안내, ④ Store판 설정 화면 `update.auto` 토글 숨김 + Store 안내 문구, ⑤ 재실행 시 `update.inflight` 확인(2회 실패 시 자동 제안 중단) |
| **W1-4** | 로컬 Mac DR 강제 & 단일 게시 준비 | `scripts/mac-build-dmg.sh`, `crates/ink-platform-macos/src/updater.rs`, `docs/release/notes-*.md` | `mac-build-dmg.sh` DR 불일치 시 하드 에러로 변경, `crates/ink-platform-macos/src/updater.rs`에서 배포용 `file://` 경로 `#[cfg(test)]` 분리·새 앱 기동 확인 후 `.old` 삭제 보강 |
| **W1-5** | 릴리스 운영 규칙 & 자동 검증 스크립트 | `docs/release/RELEASE-RULES.md`, `scripts/release-verify.mjs`, `package.json` | `npm run release:verify` (`--draft` / `--live`) 구현(§7의 8대 검증 자동화) 및 운영 체크리스트 문서화 |
| **W1-6** | 시험군 우선 배포 & Store 첫 제출 | — | ① 로컬 시험 피드로 N → N+1 실전 리허설 통과, ② 제한된 시험군에 NSIS `.exe` 배포(`0.4.0` 사용자는 1회 덮어쓰기 안내), ③ Partner Center에 Store MSIX 제출 |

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
