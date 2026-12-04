# Windows MSIX 포장 · 패키지 모드 대응 안내 (`D2` · `D3`)

## 1. 포장 파일 구성 (`D2`)

- 템플릿·설정: `apps/screen-ink/src-tauri/packaging/msix/`
  - `AppxManifest.template.xml`: 스토어판(`store`)·직접 배포판(`direct`) 공용 매니페스트 템플릿 (`runFullTrust`, `windows.startupTask`, `uap11` WGC 기능, 녹화용 `microphone` 장치 기능 선언 포함).
  - `shookshok.appinstaller.template.xml`: 직접 배포판 2021 스키마 `.appinstaller` 템플릿 (`https://shookshok.link/shookshok.appinstaller`).
  - `msix.config.json`: 앱 표시 이름(`슉쇽 (ShookShok)`), Identity Name(`com.ssamuniverse.shookshok`, 스토어판은 `-PackageName` / `vars.STORE_PACKAGE_NAME`으로 Partner Center 예약값 덮어쓰기 가능), 게시자 표시 이름(`찰떡쌤` — Partner Center 게시자 표시 이름과 글자까지 같아야 Store 제출 검증을 통과한다. 공동 개발자 표기는 앱 정보 화면·LICENSE와 Store 목록의 개발자(Developed by) 칸에 둔다), `StartupTask` ID(`ShookshokStartup`), 산출물 접두어(`shookshok`), 실행 파일 후보(`shookshok.exe`·`screen-ink.exe`), `.appinstaller` 주소 단일 원본.
- 아이콘: `apps/screen-ink/src-tauri/icons/`의 기존 PNG(`StoreLogo.png`, `Square44x44Logo.png`, `Square71x71Logo.png`, `Square150x150Logo.png`)를 스테이징 폴더로 **읽어서 복사만** 한다.
  - 작업표시줄·시작 메뉴용 판 없는 변형 `Square44x44Logo.targetsize-{16,24,32,48,256}_altform-{unplated,lightunplated}.png`는 `icon.ico`의 같은 크기 PNG 프레임을 그대로 꺼내 만든다(NSIS판 exe 아이콘과 같은 픽셀).
  - 이 변형은 `makepri`로 만든 `resources.pri`가 있어야 Windows가 고른다. 둘 중 하나라도 빠지면 작업표시줄 아이콘 뒤에 `BackgroundColor`(#141416) 사각 판이 깔린다. `-Verify`가 파일과 PRI 후보를 함께 확인한다.
- 포장 스크립트: `scripts/package-msix.ps1`
  - 릴리스 실행 파일(`shookshok.exe` 또는 `screen-ink.exe`)을 찾아 실제 파일 이름으로 매니페스트 `Executable`을 채운다.
  - 산출물: `shookshok_<버전>_x64_<채널>.msix`, `shookshok.appinstaller`.

## 2. 로컬 실행 방법

### Windows SDK 요구 사항

`makeappx.exe`·`makepri.exe`(및 시험 서명 시 `signtool.exe`)가 필요하다. 스크립트는 `PATH`와 `C:\Program Files (x86)\Windows Kits\10\bin\<최신>\<arch>\`를 자동 탐색한다.

없을 때 설치 방법:

```powershell
winget install --id Microsoft.WindowsSDK.10.0.26100 -e
```

### 스토어용 무서명 `.msix` 포장 + 검증

```powershell
# npm scripts 사용 (빌드 포함)
npm run msix:store

# 이미 빌드한 release exe로 출력 폴더 지정
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package-msix.ps1 `
  -Channel store -SkipBuild -OutDir D:\dev-cache\screen-ink\out -Verify
```

### 직접 배포용 `.msix` + `.appinstaller` 생성

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package-msix.ps1 `
  -Channel direct -SkipBuild -OutDir D:\dev-cache\screen-ink\out `
  -Publisher "CN=SignPath Foundation, ..." -EmitAppInstaller -ReleaseTag v0.1.0 -Verify
```

### 시험용 자체 서명(선택)

로컬 개발 PC 검증 전용 옵션이다. 인증서·비밀번호를 파일·명령줄·로그에 남기지 않도록 환경 변수 이름으로만 비밀번호를 받는다. 시스템 인증서 저장소는 스크립트가 건드리지 않는다.

```powershell
$env:MSIX_TEST_CERT_PW = "<비밀번호>"
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package-msix.ps1 `
  -Channel direct -SkipBuild -SelfSign -CertPfx <경로.pfx> -CertPasswordEnv MSIX_TEST_CERT_PW -Verify
Remove-Item Env:MSIX_TEST_CERT_PW
```

## 3. 릴리스 CI & SignPath Foundation 준비 (`D11`)

> **상태 갱신 (2026-11-30)**: SignPath Foundation 1차 신청이 대외 인지도 부족으로 미승인되어 `SIGNPATH_ENABLED`는 당분간 비활성(`false`)을 유지하며, 직접 배포용 Direct MSIX(`.appinstaller`) 신규 공개는 동결했습니다. 공식 Windows 서명 배포는 **Microsoft Store MSIX(1순위)** 로 진행하고, 직접 배포는 **NSIS `.exe` + `minisign` 인앱 업데이터**로 운영한 뒤 인지도가 쌓이면 SignPath에 재신청합니다.

`.github/workflows/release-msix.yml`은 태그(`v*`) 푸시 또는 수동 실행 시 `windows-latest`에서 스토어용·직접 배포용 `.msix`와 `shookshok.appinstaller`를 생성·검증한다.

- SignPath 서명 단계는 `vars.SIGNPATH_ENABLED == 'true'`이고 버전 태그가 푸시될 때만 실행된다.
- 필요한 GitHub Secrets / Variables:
  - Secret: `SIGNPATH_API_TOKEN`
  - Variables: `SIGNPATH_ENABLED`, `SIGNPATH_ORGANIZATION_ID`, `SIGNPATH_PROJECT_SLUG`, `SIGNPATH_SIGNING_POLICY_SLUG`, `SIGNPATH_PUBLISHER`, `STORE_PACKAGE_NAME`, `STORE_PUBLISHER`
- [서명 정책](../release/signpath/policy.md)의 역할별 담당자 규정에 따라 홈페이지와 다운로드 페이지에 연결한다.

## 4. 패키지 모드 런타임 동작 차이 (`D3`)

- 순수 규칙: `crates/ink-domain/src/package.rs`
- 포트·연결: `crates/ink-app/src/ports.rs`, `crates/ink-app/src/package.rs` (`PackageRuntime`, `AutostartControl`, `Updater`, 기본 Noop)
- 저장소 위치 분기: `crates/ink-store/src/lib.rs` (`resolve_dir`가 `resolve_storage_policy` 사용, `Shookshok.portable`·`screen-ink.portable` 모두 인식)
- Windows 어댑터: `crates/ink-platform-windows/src/package.rs` (`GetCurrentPackageFullName`, WinRT `Package::Current`, `StartupTask("ShookshokStartup")`, `SHQueryUserNotificationState`, `RegisterApplicationRestart`)
- 플러그인·설정 화면: `crates/tauri-plugin-screen-ink/src/lib.rs`(`sync_autostart` 분기), `packages/ink-ui/src/lib/screens/GeneralPage.svelte`(저장 위치 `MSIX 패키지`/`설치`/`포터블`, `DisabledByUser` 한 줄 안내)

| 항목 | 비패키지 (`Unpackaged`) | 스토어 MSIX (`MsixStore`) | 직접 배포 MSIX (`MsixDirect`) |
|---|---|---|---|
| 판정 근거 | `GetCurrentPackageFullName` = `15700` | 패키지 + `Store` 서명(AppInstaller 없음) | 패키지 + `GetAppInstallerInfo()` 또는 비스토어 서명 |
| 로그인 자동 실행 | Run 레지스트리(`tauri-plugin-autostart`) | `StartupTask("ShookshokStartup")` | `StartupTask("ShookshokStartup")` |
| `Shookshok.portable` · `screen-ink.portable` | 있으면 `exe_dir\data` 사용 | **무시**(설치 폴더 읽기 전용) | **무시**(설치 폴더 읽기 전용) |
| 설정·로그 저장 위치 | 포터블(`data`) 또는 `%APPDATA%`·`%LOCALAPPDATA%` | 패키지 가상화 경로(제거 시 함께 정리) | 패키지 가상화 경로(제거 시 함께 정리) |
| 업데이트 경로 | `win-exe` 인앱 업데이터 (`latest-win-exe.json`, `exe-updater` 피처) | `StoreContext` (외부 업데이터 0바이트) | `.appinstaller` + `PackageManager` |
| 바탕화면 바로가기 | NSIS 설치 프로그램이 `Shookshok.lnk` 생성 | 앱이 첫 실행에 `슉쇽 (ShookShok).lnk` 생성 → 마법사 첫 장·설정 › 일반 스위치로 끄고 켬 | 스토어판과 같음 |

- MSIX 바탕화면 바로가기는 `shell:AppsFolder\<AUMID>`를 가리킨다(`crates/ink-platform-windows/src/desktop_shortcut.rs`, `crates/tauri-plugin-screen-ink/src/desktop_shortcut.rs`). 매니페스트 `desktop7:Shortcut`은 설치 폴더 exe를 직접 가리켜 패키지 정체성 없이 실행될 수 있고(개발자 모드 등록 시험에서 확인) Windows 10 22H2에서는 생성되지 않아 쓰지 않는다.
- "첫 실행"은 시작 마법사가 새 설치로 열릴 때(`FreshInstall`)다. 기존 `%APPDATA%\Shookshok` 설정(온보딩 완료)이 있는 PC에서 스토어판으로 옮기면 MSIX도 그 설정을 읽어 만들지 않는다. 이때는 설정 › 일반에서 켠다.
- 사용자가 지운 바로가기는 다시 만들지 않는다(첫 실행 때만 자동). 설정 창을 열거나 앞으로 가져올 때 실제 파일 유무를 다시 읽어 스위치에 반영한다.
- 앱을 제거해도 바로가기 파일은 남는다(MSIX는 제거 때 앱 코드를 돌리지 않는다. 2026-12-04 개발자 모드 등록·제거로 확인).

## CI 릴리스(3차)

`v0.2.0`부터 `v0.3.2`까지 네 번 모두 Store MSIX 포장 단계에서 중단됐다. PowerShell 배열의 첫 문자열 `-Channel`이 위치 인자로 바인딩되어 `ValidateSet('store','direct')`에서 거부됐다. 두 채널 모두 해시 테이블로 이름과 값을 전달한다. 실행 파일 빌드는 `npm.cmd`를 사용해 PowerShell에서 `--no-bundle` 인자를 보존한다. [v0.3.2 실패 로그](https://github.com/djqanrudgns12/screen-ink/actions/runs/46131617616)

| 실행 방법 | 결과 |
|---|---|
| `gh workflow run release-msix.yml --ref <브랜치>` | 기본값으로 Windows 두 채널과 맥을 함께 빌드한다. 직접 배포용 설치 관리자 URL은 앱 버전에서 만들고 필요하면 `release_tag`로 지정한다. 수동 실행은 Actions 산출물만 올린다. |
| `gh workflow run release-mac.yml --ref <브랜치>` | 워크플로가 기본 브랜치에 등록된 뒤 맥만 따로 빌드할 수 있다. `ditto`로 묶은 애드혹 서명 앱 ZIP과 DMG를 하나의 산출물로 올린다. |
| `v*` 태그 푸시 | 두 빌드가 성공하면 Windows 전용 첨부 작업이 해당 태그의 초안을 만들거나 기존 초안에 파일을 추가한다. 이미 공개된 릴리스이면 중단한다. 공개 허용 Windows 직접 배포 자산(`Shookshok_*_x64-setup.exe`, `Shookshok_*_x64-portable.zip`, `latest-win-exe.json`, `.minisig`, `SHA256SUMS.txt`)만 초안에 첨부한다(MSIX 및 `.appinstaller`, Actions 맥 애드혹 묶음은 CI 아티팩트로만 유지하며 공개 릴리스/Draft 미첨부). |

무서명 직접 배포 MSIX는 포장 검증용이다. 공식 게시 전에는 배포자가 인증서와 설치를 확인한다. 맥 사용자에게 업데이트를 제공하려면 기존 배포 신원으로 서명한 앱과 그 앱의 업데이트 피드를 준비한다.

### 수동 실행 결과

2026-11-29 `r3/x4`의 커밋 `18fc42c1cc01c8bb4fe78b34265c25fe561af9b9`에서 기본 입력으로 실행했다. Windows 두 채널의 포장·검증과 맥의 `codesign --verify --deep --strict`, 애드혹 서명 확인, `hdiutil verify`가 통과했다. SignPath 요청과 초안 첨부는 건너뛰었다. 아래 크기는 실행 로그의 최종 업로드 바이트 수다. [release-msix #5 · 실행 46239975257](https://github.com/djqanrudgns12/screen-ink/actions/runs/46239975257)

| 산출물 | 포함된 파일 | 크기(바이트) |
|---|---|---:|
| `screen-ink-msix-store` | `shookshok_0.3.2.0_x64_store.msix` | 6,650,158 |
| `screen-ink-msix-direct-unsigned` | `shookshok_0.3.2.0_x64_direct.msix`, `shookshok.appinstaller` | 6,650,973 |
| `screen-ink-macos-adhoc` | `Shookshok.app.zip`, DMG | 15,708,208 |

태그 푸시와 초안 첨부, 실제 인증서 서명, 설치·업데이트 실기는 이번 검증에서 미실행이다.
