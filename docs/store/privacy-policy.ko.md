# 슉쇽(ShookShok) 개인정보 처리방침

- **앱 이름**: 슉쇽 (영문: ShookShok)
- **패키지 식별자**: `com.ssamuniverse.shookshok`
- **게시자**: 찰떡쌤 (Microsoft Store 게시자 계정)
- **개발자**: 찰떡쌤 · 스파크쌤
- **시행일**: 2026-12-08
- **저장소·문의처**: `https://github.com/djqanrudgns12/screen-ink/issues`

슉쇽은 발표자와 교사를 위한 오프라인 중심 화면 캡처·그리기·확대·녹화 데스크톱 앱입니다. 본 개인정보 처리방침은 슉쇽이 어떤 개인정보를 수집하지 않는지, 사용자 컴퓨터 안에서 무엇을 어떻게 처리하는지, 그리고 선택적인 새 판 확인과 익명 사용 통계(언제든 끌 수 있음)의 동작 방식을 설명합니다.

---

## 1. 수집하는 개인정보: 없음

슉쇽은 **개인을 식별할 수 있는 어떠한 정보도 수집하거나 외부 서버로 전송하지 않습니다.**

- 회원 가입, 로그인, 계정이 없습니다.
- 광고, 개인 추적용 영구 기기 식별자, 화면 캡처·그리기 내용·입력 글자·창 제목·개인 파일 이름 수집이 전혀 없습니다.
- **선택적 익명 기능 사용 통계 (`telemetry.enabled`, 설정에서 언제든 끌 수 있음)**: 어떤 도구를 얼마나 자주 쓰는지(예: 캡처·판서·확대·칠판·타이머 사용 횟수, 앱 버전, OS/아키텍처, 배포 채널)만 익명 카운트로 집계해 앱 품질 개선에 활용합니다. 사용자는 **설정 › 정보 › 개인정보·연결 › 관리**에서 이 기능을 켜거나 끌 수 있으며, 같은 시트에서 실제로 전송된 최근 20건의 전체 페이로드를 그대로 확인할 수 있습니다.
- 외부 통신은 위 선택적 익명 통계(1차 프록시 `https://telemetry.ssamuniverse.com/v1/batch`) 및 직접 배포판의 업데이트 확인에만 최소 HTTPS 클라이언트로 수행하며, 앱 내 UI 웹뷰는 로컬 리소스만 허용하는 콘텐츠 보안 정책(`connect-src 'self' ipc: ... ink:`)으로 제한됩니다. Windows에서는 WebView2의 백그라운드 네트워킹·구성 요소 업데이트·프록시 자동 탐색·외부 호스트 조회를 비활성화한 상태로 실행합니다. 예외로, 개발·운영자가 자기 PC의 설정 폴더에 관리자 키 파일(`admin-stats.json`)을 직접 넣어 둔 경우에만 그 PC에서 **설정 › 사용 통계** 화면이 나타나고, 익명 집계 숫자를 PostHog 조회 API(`https://us.posthog.com`)에서 읽어 옵니다. 일반 사용자 PC에는 이 파일이 없으므로 이 통신은 0건이며, 이 조회는 사용자 데이터를 보내지 않고 집계 숫자만 받습니다.

---

## 2. 사용자 컴퓨터 안에서만 처리·저장되는 정보

슉쇽의 모든 화면 캡처, 주석, 그리기, 실시간 확대, 화면 녹화 기능은 사용자의 컴퓨터(로컬 환경)에서만 동작하며, 결과물이나 화면 내용이 외부로 전송되지 않습니다.

| 구분 | 처리·저장 내용 | 저장 위치 | 외부 전송 |
|---|---|---|---|
| **화면 캡처·그리기·녹화 파일** | PNG 이미지, MP4 녹화 영상, 단축키 안내 PDF | 클립보드 또는 사용자가 지정한 로컬 폴더(기본: 사진 폴더 아래 `Shookshok`) | 없음 |
| **앱 설정 및 최근 캡처 범위** | 단축키, 화면·그리기·일반 설정(`settings.json`), 최근 범위 좌표 목록(`capture.history` — 사각형 좌표만 저장하며 이미지·창 제목 미저장) | Windows 일반: `%APPDATA%\Shookshok` / 포터블: 실행 파일 옆 `data\` / MSIX: Windows 패키지 가상화 경로 / macOS: Application Support | 없음 |
| **UI 요소·창 경계 인식** | 커서 아래 UI 요소와 창의 화면 좌표·제어 유형(UI Automation / MSAA / macOS 손쉬운 사용) | 메모리에서 일시 사용 후 폐기(디스크·로그 미저장) | 없음 |
| **마이크 녹음 (선택)** | 사용자가 직접 켠 경우(`record.mic`)에만 화면 녹화 중 음성 입력 | 사용자가 저장하는 로컬 MP4 파일에만 포함 | 없음 |
| **예외 앱 목록** | 사용자가 지정하거나 자동 추가한 실행 파일/앱 이름 목록(`capture.excluded`) | 로컬 `settings.json` | 없음 |
| **클립보드 보관함 스냅샷 (`clipboard-vault/`)** | 사용자가 복사한 텍스트·링크·색상·이미지 스냅샷(창 제목·파일 목록·폴더 제외). 기본 보관 수명은 앱 종료 시 비고정 항목 자동 삭제이며, 앱 업데이트 시에는 유지됨. 수집 제외 앱 이름은 로컬 `settings.json`(`clipboard.excludedApps`)에만 저장되며 텔레메트리·설정 내보내기·진단 로그 ZIP에 포함되지 않음 | 앱 설정 폴더 아래 `clipboard-vault/` | 없음 |
| **요소·스티커 기본 설정** | 최근 사용한 요소 ID, 즐겨찾기 ID 목록(검색어는 저장·전송하지 않음) | 앱 웹뷰 내 로컬 저장소(`localStorage`, 기기 내 저장) | 없음 |

- **화면 기록·손쉬운 사용 권한(macOS)** 및 **화면 캡처 권한(Windows WGC·Magnification API)**은 오직 화면 캡처·요소 경계 찾기·실시간 확대·녹화 기능을 수행하기 위해서만 사용됩니다.

---

## 3. 진단 로그 및 창 제목 비기록 원칙

슉쇽은 문제 해결을 돕기 위해 사용자 컴퓨터에만 로컬 진단 로그(`Shookshok.log`, 파일당 최대 2 MB, 1개 백업 유지)를 기록합니다.

- **기록하지 않는 정보**: **실행 중인 다른 앱의 창 제목, 화면이나 문서 안의 글자, 사용자 개인 파일 이름, 이 컴퓨터에 설치된 시스템 글꼴 목록**은 로그 파일에 남기지 않습니다.
- **기록하는 정보**: 앱 시작·모드 전환·오류 코드·성능 측정 수치·모니터 해상도·배율처럼 문제 진단에 필요한 비식별 기술 정보만 남깁니다.
- **로그 묶기 기능**: 사용자가 설정 › 일반에서 `[기록 묶기]`를 직접 누르면 진단용 ZIP 파일을 로컬 다운로드 폴더에 생성할 뿐, 개발자에게 자동으로 보내지 않습니다. 사용자가 문제 제보를 위해 GitHub Issues에 직접 올릴 때만 공유됩니다.

---

## 4. 외부 네트워크 통신 (새 판 확인 · 선택적 익명 기능 통계)

슉쇽의 모든 핵심 기능은 오프라인으로 동작하며, 외부 요청은 **새 판(업데이트) 확인**과 **선택적 익명 기능 사용 통계** 두 가지뿐입니다.

1. **업데이트 확인**
   - **Microsoft Store 판 (`MsixStore`)**: 업데이트 확인과 설치를 **Microsoft Store가 전담**합니다. Store 빌드에는 외부 업데이터 코드가 컴파일 단계에서 제외되어 외부 업데이트 요청을 전혀 보내지 않습니다.
   - **직접 배포판(Windows NSIS 설치본·포터블, macOS)**: **설정 › 일반 › 업데이트 › 자동으로 새 판 확인**(`update.auto`, 기본값 켜짐)이 켜져 있을 때만 실행 시와 약 15분마다 공개 릴리스 정적 메타데이터만 확인하고, 사용자가 업데이트를 선택할 때 서명 검증된 릴리스 자산을 내려받습니다.
     - Windows 직접 배포판(NSIS·포터블): `https://github.com/djqanrudgns12/screen-ink/releases/latest/download/latest-win-exe.json` (내장 minisign 공개키·SHA-256 검증)
     - macOS: `https://github.com/djqanrudgns12/screen-ink/releases/latest/download/latest-mac.json` (`/usr/bin/curl`·코드 서명 DR 검증)
     - 이 요청에는 사용자 이름, 계정, 기기 고유 식별자, 사용 통계가 실리지 않으며, 일반 HTTPS 접속 기록은 호스팅 서비스(GitHub)의 정책을 따릅니다. 자동 확인을 끄고 `'지금 확인'`을 누르지 않으면 업데이트 관련 백그라운드 외부 통신은 0건입니다.
2. **익명 기능 사용 통계 (모든 배포 형태, 설정에서 언제든 끌 수 있음)**
   - **목적 및 전송 항목**: 기능별 사용 빈도(캡처·판서·칠판·요소 배치·실시간 확대·녹화·핀·교실 타이머·설정)를 파악해 성능과 UX를 개선하기 위해 이벤트 이름, 도구/요소 팩 종류(`pack_kind`)·모드, 버킷화된 개수/시간, 앱 버전, OS/아키텍처, 배포 채널(`win-store` / `win-nsis` / `win-portable` / `mac-app`)만 전송합니다. 요소 검색어 문자열과 개별 요소 ID는 절대 전송하지 않습니다.
   - **비식별·날짜별 일회성 식별자**: 한국 표준시(KST) 자정마다 바뀌는 무작위 일일 식별자만 사용하므로 날짜가 바뀌면 같은 PC나 사용자를 이어서 추적할 수 없습니다. 화면 캡처, 텍스트 내용, 창 제목, 파일 경로, IP 주소 등 개인정보는 수집하거나 전송하지 않습니다.
   - **자체 프록시 및 IP 제거**: 데이터는 직접 운영 프록시(`https://telemetry.ssamuniverse.com/v1/batch`, Cloudflare Workers)를 거쳐 클라이언트 IP(`$ip: '0.0.0.0'`), GeoIP 비활성화(`$geoip_disable: true`), 프로필 생성 차단(`$process_person_profile: false`), 허용 목록 외 속성을 모두 제거한 뒤 익명 집계 저장소(PostHog)에 기록됩니다.
   - **끄는 방법 및 투명성**: **설정 › 정보 › 개인정보·연결 › 관리**(`telemetry.enabled`)에서 끄면 대기 중인 로컬 큐를 즉시 폐기하고 통계 관련 외부 통신을 즉시 0건으로 중단합니다. 같은 시트에서 최근 전송된 20건의 원문을 직접 확인할 수 있습니다.

---

## 5. 사용자의 통제 및 삭제 방법

사용자는 로컬에 저장된 모든 데이터를 언제든 직접 확인·내보내기·초기화·삭제할 수 있습니다.

- **캡처·녹화 결과**: 저장한 폴더에서 파일을 직접 삭제할 수 있습니다.
- **최근 범위 기록·설정**: 설정 › 캡처·녹화의 `[기록 지우기]`, 설정 › 일반의 `[모두 처음으로]` 또는 설정 폴더 직접 삭제로 지울 수 있습니다.
- **클립보드 보관함**: 설정 › 클립보드 보관함에서 항목별 삭제, `[전체 비우기]`, 보관 수명 변경 또는 백그라운드 자동 보관 끄기로 언제든 정리·중단할 수 있습니다.
- **진단 로그**: 설정 › 일반 › 로그 `[폴더 열기]`에서 `Shookshok.log` 파일을 확인하고 삭제할 수 있습니다.
- **앱 제거**: Microsoft Store(MSIX) 판을 제거하면 Windows 패키지 가상화 영역에 저장된 앱 데이터도 함께 정리됩니다. 포터블 판은 해당 폴더를 지우면 모든 흔적이 남지 않습니다.

---

## 6. 아동의 개인정보 및 정책 변경

- 슉쇽은 연령에 관계없이 모든 사용자로부터 개인정보를 수집하지 않습니다.
- 법령, 스토어 정책 또는 앱 기능 변경에 따라 본 개인정보 처리방침을 고칠 경우, 변경 내용과 시행일을 이 문서에 공개합니다.

---

## 7. 문의처

개인정보 처리방침 또는 앱의 데이터 처리에 관한 문의는 아래 공개 저장소 이슈 게시판을 이용해 주십시오.

- **GitHub Issues**: `https://github.com/djqanrudgns12/screen-ink/issues`

---

## 근거 파일 (실제 코드·설정 대조)

이 문서는 다음 실제 코드 및 검증 기록을 근거로 작성되었습니다.

- 웹뷰 CSP·제품 식별자: `apps/screen-ink/src-tauri/tauri.conf.json`
- Windows WebView2 백그라운드 네트워킹·프록시 차단 인자: `crates/tauri-plugin-screen-ink/src/lib.rs`
- 로그 파일·순환 설정(`Shookshok.log`, 2 MB, `KeepOne`): `apps/screen-ink/src-tauri/src/lib.rs`
- 설정 스키마(`update.auto`, `telemetry.enabled`, `capture.historyMax`, `record.mic`, `annotate.font`): `crates/ink-domain/src/settings.rs`
- 익명 사용 통계 수집·큐·일일 KST 식별자 및 1차 프록시(IP 제거): `crates/tauri-plugin-screen-ink/src/telemetry/`, `infra/telemetry-worker/`
- 업데이트 스케줄 및 `update.auto` 꺼짐 시 통신 0 분기: `crates/tauri-plugin-screen-ink/src/update.rs`, `crates/tauri-plugin-screen-ink/src/update/windows.rs`
- Windows·macOS 업데이터(`latest-win-exe.json`/`latest-mac.json`, 컴파일 타임 `MsixStore` 격리): `crates/ink-platform-windows/src/updater/`, `crates/ink-platform-macos/src/updater.rs`
- 로컬·포터블·MSIX 저장 경로 정책: `crates/ink-store/src/lib.rs`, `crates/ink-domain/src/package.rs`
- 익명 통계 화이트리스트·IP/PII 차단 및 창 제목 비기록 검증: `infra/telemetry-worker/test/worker.test.mjs`, `crates/tauri-plugin-screen-ink/src/lib.rs`
