# SignPath Foundation 신청 자료

> **심사 결과 (2026-11-30 17:47 KST): 1차 신청 미승인(보류)**
> - **사유**: 코드 품질이나 서명 정책 문제가 아니라 **대외 인지도 및 공적 신뢰 신호 부족**(GitHub stars·forks·기여자 수, 외부 기사·YouTube·Reddit·Stack Overflow 등 독립 언급, 기관 후원, 지속 활동)으로 인해 현재 시점에서는 Foundation 명의 인증서 발급이 보류되었습니다.
> - **재신청 안내**: 영구 거절이 아니며, 프로젝트가 더 넓은 인지도를 얻은 뒤 **언제든 재신청 환영** 안내를 받았습니다. 유료 구독 안내는 무료/저비용 원칙상 채택하지 않으며, 우선 **Microsoft Store(MSIX, 1순위 공식 서명)** 및 **PRD 12의 무서명 NSIS `.exe` + `minisign` 인앱 자동 업데이트**로 운영하면서 인지도를 쌓은 뒤 재신청합니다.

## 재신청 전 준비 체크리스트

1. **커뮤니티 신호 축적**: GitHub 스타·포크·기여자 및 연속 공개 릴리스(`v0.4.0` 이후) 이력을 충분히 쌓는다.
2. **외부 언급·소개 확보**: 쌤유니버스, 유튜브 시연 영상, 교사/개발자 커뮤니티 글·후기 등 외부에서 확인 가능한 독립 레퍼런스 링크를 모은다.
3. **크레딧 문구 재반영**: 재신청 직전 `README.md`, `site/index.html`, `site/code-signing/index.html`, `docs/release/signpath/policy.md`에 SignPath 필수 크레딧 문구(`Free code signing provided by SignPath.io, certificate by SignPath Foundation.`)를 다시 활성화한다.

---

## (추후 재신청 참고용) 신청서에 옮길 내용 (`v0.4.0` 기준)

| 항목 | 기입 내용 |
|---|---|
| 프로젝트 이름 | 슉쇽 (ShookShok) |
| 공식 개발자(Maintainer) | 찰떡쌤 ([djqanrudgns12](https://github.com/djqanrudgns12)) |
| 한 줄 소개 | 교사와 발표자가 수업이나 발표 도중 화면을 캡처하고, 그 위에 쓰고, 원하는 부분을 확대하는 데 쓰는 데스크톱 도구입니다. |
| 설명 | 슉쇽은 교실이나 발표 현장에서 화면의 일부를 가리키고 설명하는 작업을 돕습니다. 사용자는 발표 중인 화면에서 필요한 영역을 골라 캡처하고 판서할 수 있습니다. Windows와 macOS용 소스와 빌드 절차를 MIT 라이선스로 공개합니다. |
| 저장소 | [djqanrudgns12/screen-ink](https://github.com/djqanrudgns12/screen-ink) (공개 저장소, 기본 브랜치 `feat/foundation`) |
| 홈페이지 · 다운로드 · 개인정보 · 서명 정책 | [프로젝트 홈페이지](https://ink.ssamuniverse.com/) · [공개 릴리스 (`v0.4.0`)](https://github.com/djqanrudgns12/screen-ink/releases/tag/v0.4.0) · [개인정보 처리방침](https://ink.ssamuniverse.com/privacy/) · [서명 정책](https://ink.ssamuniverse.com/code-signing/) |
| 라이선스 | [MIT 원문](../../../LICENSE) |
| 빌드 시스템 | GitHub Actions ([release-msix.yml](../../../.github/workflows/release-msix.yml)). 태그 커밋을 체크아웃해 잠금 파일(`package-lock.json` · `Cargo.lock`)로 Tauri 실행 파일을 빌드하고, Windows SDK `makeappx.exe`로 MSIX 포장·검증 및 Tauri NSIS 설치본(`.exe`) 빌드를 수행합니다. [실행 증거 (v0.4.0 `46319604649`)](https://github.com/djqanrudgns12/screen-ink/actions/runs/46319604649) · [포장 문서](../../store/msix-packaging.md#ci-릴리스3차) |
| 서명 대상 산출물 | ① **NSIS 설치본** (`Shookshok_*_x64-setup.exe`, `v0.4.0` 공개 릴리스에 실제 배포 중) · ② **직접 배포 MSIX** (`shookshok_*_x64_direct.msix`, CI 아티팩트 `screen-ink-msix-direct-unsigned` 생성·검증 완료) |
| 공개 역할 (확정) | 작성자(Author) · 검토자(Reviewer) · 릴리스 승인자(Approver): **찰떡쌤** (`djqanrudgns12` 단독). [policy.md](policy.md) · [홈페이지 서명 정책](../../../site/code-signing/index.html) |
| 평판·공개 릴리스 | `v0.4.0` 공개 릴리스에 `Shookshok_0.4.0_x64-setup.exe` · `Shookshok_0.4.0_x64-portable.zip` 등 5종 자산 게시됨(`v0.2.0`~`v0.4.0` 연속 릴리스). 재단 심사 결과는 제출 후 확인. |

---

## (추후 재신청 참고용) `https://signpath.org/apply` 기입용 영문 복사 블록

신청서 웹 양식에 아래 내용을 그대로 복사·붙여넣기하고, 신청자 성명·이메일·알게 된 경로와 약관/행동 규범 동의만 직접 입력·체크한다.

- **Project Name**: `ShookShok (screen-ink)`
- **Project Website / Homepage**: `https://ink.ssamuniverse.com/`
- **Source Code Repository URL**: `https://github.com/djqanrudgns12/screen-ink`
- **License**: `MIT License` (`https://github.com/djqanrudgns12/screen-ink/blob/feat/foundation/LICENSE`)
- **Code Signing Policy URL**: `https://ink.ssamuniverse.com/code-signing/` (or `https://github.com/djqanrudgns12/screen-ink/blob/feat/foundation/docs/release/signpath/policy.md`)
- **Privacy Policy URL**: `https://ink.ssamuniverse.com/privacy/`
- **Public Releases / Downloads URL**: `https://github.com/djqanrudgns12/screen-ink/releases`
- **Short Description**:
  ```text
  ShookShok is an open-source (MIT) desktop presentation, screen capture, annotation, and live zoom utility for teachers and presenters on Windows and macOS.
  ```
- **Detailed Description / Purpose & Build / Artifacts**:
  ```text
  ShookShok helps teachers and presenters capture specific windows or UI elements (smart capture), draw annotations directly on screen or on a blackboard, pin reference windows, record regions/windows to MP4, and perform smooth live zoom during classes or presentations.

  The entire source code, build pipeline, and packaging scripts are publicly maintained under the MIT license by maintainer 찰떡쌤 (GitHub: djqanrudgns12). The app collects zero personal data or telemetry; Store builds contain zero networking code, and direct builds only query public GitHub release metadata when the user-controllable auto-update setting is enabled.

  Build & Signing Pipeline:
  All Windows release binaries are built exclusively on GitHub-hosted runners via `.github/workflows/release-msix.yml` from tagged commits (`v*`) using pinned dependencies (`package-lock.json`, `Cargo.lock`).
  Recent public release & CI run evidence:
  - Release v0.4.0 (with NSIS .exe & portable ZIP): https://github.com/djqanrudgns12/screen-ink/releases/tag/v0.4.0
  - CI build & MSIX verification run: https://github.com/djqanrudgns12/screen-ink/actions/runs/46319604649

  Artifacts to sign (two configurations):
  1. NSIS Installer (`nsis` configuration): `Shookshok_*_x64-setup.exe` (Authenticode signing)
  2. Direct-distribution MSIX (`msix` configuration): `shookshok_*_x64_direct.msix` (MSIX package signing; paired with `shookshok.appinstaller`)

  Team Roles & Governance (Single Maintainer):
  - Author / Reviewer / Approver: 찰떡쌤 (GitHub: djqanrudgns12, 2FA enabled).
  - Signing requests are triggered only from official tagged releases on GitHub Actions and manually approved in SignPath by the maintainer.
  ```

---

## 사람이 제출하기 전

1. **역할·문구 확정 완료**: `작성자`·`검토자`·`릴리스 승인자`를 공식 개발자 **찰떡쌤 (`djqanrudgns12`)** 단독으로 확정했고, [policy.md](policy.md)·[루트 README.md](../../../README.md)·[홈페이지 코드 서명 정책](../../../site/code-signing/index.html)에 반영했습니다.
2. **GitHub 2FA 확인**: `https://github.com/settings/security`에서 저장소 소유자(`djqanrudgns12`) 계정의 2단계 인증(2FA)이 켜져 있는지 확인합니다(SignPath 필수 요건).
3. **`gh-pages` 발행**: [site/code-signing/index.html](../../../site/code-signing/index.html)을 `https://ink.ssamuniverse.com/code-signing/`에서 열 수 있도록 `gh-pages` 브랜치로 발행합니다.
4. **신청서 직접 제출**: [https://signpath.org/apply](https://signpath.org/apply) 에서 위 영문 복사 블록을 넣고, 본인 이름·이메일과 재단 행동 규범·개인정보 처리 동의를 직접 체크해 제출합니다.
5. **승인 후 검증**: 아래 설정을 GitHub에 등록하고, 첫 서명 요청 승인 후 서명된 `.msix`와 `.exe`의 인증서 Subject·게시자·제품 버전을 대조한 뒤 깨끗한 Windows PC에서 설치·업데이트·재시작을 확인합니다.

---

## (추후 재신청 승인 후) 연결 절차

SignPath 조직과 프로젝트에 신뢰할 빌드 시스템으로 GitHub.com을 연결하고 이 저장소(`djqanrudgns12/screen-ink`)를 지정합니다. 제출 계정에는 해당 정책의 요청 제출 권한을 주고 승인 권한은 사람(`찰떡쌤` / `djqanrudgns12`)에게 부여합니다. 정책에서 공식 태그(`v*`)의 출처, GitHub 호스팅 러너, 수동 승인을 제한 조건으로 설정합니다. 감사 로그를 사용할 때는 SignPath GitHub App의 저장소 접근을 설정합니다. [GitHub 연동 문서](https://docs.signpath.io/trusted-build-systems/github)

산출물 설정은 **2개(`msix`, `nsis`)** 를 만듭니다 ([Windows 워크플로](../../../.github/workflows/release-msix.yml)):
1. **`msix` 설정**: 입력 아티팩트 `screen-ink-msix-direct-unsigned` (`.msix`와 `shookshok.appinstaller` 포함) → `.msix`에만 서명을 적용하고 이름을 보존하며 제품 이름·버전 제한을 설정합니다. 승인이 완료되면 `screen-ink-msix-direct-signed` 아티팩트로 올라옵니다.
2. **`nsis` 설정**: 입력 아티팩트 `screen-ink-nsis-unsigned` (`Shookshok_*_x64-setup.exe` 포함) → `.exe`에 Authenticode 서명을 적용하고 이름을 보존합니다. 승인이 완료되면 `screen-ink-nsis-signed` 아티팩트로 올라옵니다.

| GitHub 설정 종류 | 이름 | 설정 기준 |
|---|---|---|
| Secret | `SIGNPATH_API_TOKEN` | 요청 제출 전용 CI 계정 토큰. 저장소 관리자가 등록 |
| Variable | `SIGNPATH_ORGANIZATION_ID`, `SIGNPATH_PROJECT_SLUG`, `SIGNPATH_SIGNING_POLICY_SLUG` | 승인된 조직·프로젝트·수동 승인 정책의 식별자 |
| Variable | `SIGNPATH_PUBLISHER` | 직접 배포 MSIX의 `Publisher`. 발급 인증서의 Subject와 글자 하나까지 일치 |
| Variable | `SIGNPATH_ENABLED` | 위 구성을 마친 후 `true`로 활성화. 미설정 시 두 채널 모두 무서명 포장 가능 |
| Variable | `STORE_PACKAGE_NAME`, `STORE_PUBLISHER` | Store 채널용 Partner Center 예약 정보. CI 기본값은 포장 시험용 |
