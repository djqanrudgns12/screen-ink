# 슉쇽(ShookShok) 개인정보 처리방침

- **앱 이름**: 슉쇽 (영문: ShookShok)
- **패키지 식별자**: `com.ssamuniverse.shookshok`
- **게시자**: 찰떡쌤
- **시행일**: 2026-11-29
- **저장소·문의처**: `https://github.com/djqanrudgns12/screen-ink/issues`

슉쇽은 발표자와 교사를 위한 오프라인 중심 화면 캡처·그리기·확대·녹화 데스크톱 앱입니다. 본 개인정보 처리방침은 슉쇽이 어떤 정보를 수집하지 않는지, 사용자 컴퓨터 안에서 무엇을 어떻게 처리하는지, 그리고 선택적 업데이트 확인 시 외부와 주고받는 통신이 무엇인지 설명합니다.

---

## 1. 수집하는 개인정보: 없음

슉쇽은 **어떠한 개인정보도 수집하거나 외부 서버로 전송하지 않습니다.**

- 회원 가입, 로그인, 계정이 없습니다.
- 광고, 사용 통계(텔레메트리), 분석 SDK, 오류 자동 보고 기능이 없습니다.
- 앱 실행 바이너리에는 외부 통신용 HTTP 클라이언트 라이브러리(`reqwest`, `ureq`, `hyper`, `tauri-plugin-http` 등)를 포함하지 않습니다.
- 앱 내 UI 웹뷰는 로컬 리소스만 허용하는 콘텐츠 보안 정책(`connect-src 'self' ipc: ... ink:`)으로 제한되며, Windows에서는 WebView2의 백그라운드 네트워킹·구성 요소 업데이트·프록시 자동 탐색·외부 호스트 조회를 비활성화한 상태로 실행합니다.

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

- **화면 기록·손쉬운 사용 권한(macOS)** 및 **화면 캡처 권한(Windows WGC·Magnification API)**은 오직 화면 캡처·요소 경계 찾기·실시간 확대·녹화 기능을 수행하기 위해서만 사용됩니다.

---

## 3. 진단 로그 및 창 제목 비기록 원칙

슉쇽은 문제 해결을 돕기 위해 사용자 컴퓨터에만 로컬 진단 로그(`Shookshok.log`, 파일당 최대 2 MB, 1개 백업 유지)를 기록합니다.

- **기록하지 않는 정보**: **실행 중인 다른 앱의 창 제목, 화면이나 문서 안의 글자, 사용자 개인 파일 이름, 이 컴퓨터에 설치된 시스템 글꼴 목록**은 로그 파일에 남기지 않습니다.
- **기록하는 정보**: 앱 시작·모드 전환·오류 코드·성능 측정 수치·모니터 해상도·배율처럼 문제 진단에 필요한 비식별 기술 정보만 남깁니다.
- **로그 묶기 기능**: 사용자가 설정 › 일반에서 `[기록 묶기]`를 직접 누르면 진단용 ZIP 파일을 로컬 다운로드 폴더에 생성할 뿐, 개발자에게 자동으로 보내지 않습니다. 사용자가 문제 제보를 위해 GitHub Issues에 직접 올릴 때만 공유됩니다.

---

## 4. 외부 네트워크 통신 (새 판 확인 요청만 해당, 끌 수 있음)

슉쇽은 기본 기능이 모두 오프라인으로 동작하며, **유일한 외부 요청은 새 판(업데이트) 확인**입니다. 배포 형태에 따라 다음과 같이 나뉩니다.

1. **Microsoft Store 판 (Store MSIX, `MsixStore`)**
   - 업데이트 확인과 설치를 **Microsoft Store가 전담**합니다.
   - Store 빌드에는 외부 업데이터 코드가 컴파일 단계에서 제외되어 외부 업데이트 요청을 전혀 보내지 않습니다.
2. **직접 배포판(Windows NSIS 설치본·포터블, macOS)**
   - **설정 › 일반 › 업데이트 › 자동으로 새 판 확인**(`update.auto`, 기본값 켜짐)이 켜져 있을 때만 하루 1회 공개 릴리스 정적 메타데이터만 확인하고, 사용자가 업데이트를 선택할 때 서명 검증된 릴리스 자산을 내려받습니다.
     - Windows 직접 배포판(NSIS·포터블): `https://github.com/djqanrudgns12/screen-ink/releases/latest/download/latest-win-exe.json` (내장 minisign 공개키·SHA-256 검증)
     - macOS: `https://github.com/djqanrudgns12/screen-ink/releases/latest/download/latest-mac.json` (`/usr/bin/curl`·코드 서명 DR 검증)
   - 이 요청에는 사용자 이름, 계정, 기기 고유 식별자, 사용 통계 등 어떠한 개인정보도 실려 보내지 않습니다. 다만 HTTPS 접속 특성상 공개 호스팅 서버(GitHub 등)에 일반 웹 접속 기록(IP 주소·요청 시각 등)이 남을 수 있으며, 이는 해당 서비스의 개인정보 처리방침을 따릅니다.
   - **끄는 방법**: **설정 › 일반 › 업데이트 › 자동으로 새 판 확인**을 끄면 백그라운드 업데이트 확인을 포함한 **모든 자동 외부 통신이 0건으로 중단**됩니다(단, 사용자가 설정에서 `[지금 확인]`을 직접 누른 경우에만 1회 확인).

---

## 5. 사용자의 통제 및 삭제 방법

사용자는 로컬에 저장된 모든 데이터를 언제든 직접 확인·내보내기·초기화·삭제할 수 있습니다.

- **캡처·녹화 결과**: 저장한 폴더에서 파일을 직접 삭제할 수 있습니다.
- **최근 범위 기록·설정**: 설정 › 캡처·녹화의 `[기록 지우기]`, 설정 › 일반의 `[모두 처음으로]` 또는 설정 폴더 직접 삭제로 지울 수 있습니다.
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
- 설정 스키마(`update.auto`, `capture.historyMax`, `record.mic`, `annotate.font`): `crates/ink-domain/src/settings.rs`
- 업데이트 스케줄 및 `update.auto` 꺼짐 시 통신 0 분기: `crates/tauri-plugin-screen-ink/src/update.rs`, `crates/tauri-plugin-screen-ink/src/update/windows.rs`
- Windows·macOS 업데이터(`latest-win-exe.json`/`latest-mac.json`, 컴파일 타임 `MsixStore` 격리): `crates/ink-platform-windows/src/updater/`, `crates/ink-platform-macos/src/updater.rs`
- 로컬·포터블·MSIX 저장 경로 정책: `crates/ink-store/src/lib.rs`, `crates/ink-domain/src/package.rs`
- 네트워크 0(`R-NET-2`·W14 실측) 및 창 제목 0(`R-LOG-1` 카나리아 시험) 검증 기록: `docs/release/checklist-2.md`
