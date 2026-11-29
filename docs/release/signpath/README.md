# SignPath Foundation 신청 자료

## 신청서에 옮길 내용

| 항목 | 기입 내용 |
|---|---|
| 프로젝트 이름 | 슉쇽 (Shookshok) |
| 한 줄 소개 | 교사와 발표자가 수업이나 발표 도중 화면을 캡처하고, 그 위에 쓰고, 원하는 부분을 확대하는 데 쓰는 데스크톱 도구입니다. |
| 설명 | 슉쇽은 교실이나 발표 현장에서 화면의 일부를 가리키고 설명하는 작업을 돕습니다. 사용자는 발표 중인 화면에서 필요한 영역을 골라 캡처하고 판서할 수 있습니다. Windows와 macOS용 소스와 빌드 절차를 MIT 라이선스로 공개합니다. |
| 저장소 | [djqanrudgns12/screen-ink](https://github.com/djqanrudgns12/screen-ink) |
| 홈페이지 · 다운로드 · 개인정보 | [프로젝트 홈페이지](https://ink.ssamuniverse.com/) · [공개 릴리스](https://github.com/djqanrudgns12/screen-ink/releases) · [개인정보 처리방침](https://ink.ssamuniverse.com/privacy/) |
| 라이선스 | [MIT 원문](../../../LICENSE) |
| 빌드 시스템 | GitHub Actions. 저장소의 커밋을 체크아웃하고 잠금 파일을 사용해 Tauri 실행 파일을 빌드합니다. Windows SDK로 MSIX를 포장한 뒤 다시 풀어 실행 파일 해시와 매니페스트를 검사합니다. 같은 커밋의 포장 절차는 수동으로 다시 실행할 수 있습니다. [워크플로](../../../.github/workflows/release-msix.yml) · [실행 증거](../../store/msix-packaging.md#ci-릴리스3차) |
| 평판 | 2026-11-29 기준 `v0.3.2` Windows 설치 파일과 포터블 ZIP의 GitHub 다운로드 횟수는 각각 2회입니다. 신청 시 최신 수치와 공개 사용 사례를 첨부합니다. 재단의 평판 심사 결과는 **[미확인]**입니다. [공개 통계](https://api.github.com/repos/djqanrudgns12/screen-ink/releases/tags/v0.3.2) |

## 사람이 제출하기 전

1. 배포판에 포함되는 코드·의존성의 라이선스와 출처를 점검합니다. 재단은 유지보수 중인 공개 프로젝트와 서명하려는 형식의 기존 릴리스를 요구합니다. 2026-11-29 확인한 GitHub 공개 릴리스에는 Windows 설치 실행 파일과 포터블 ZIP이 있고 MSIX는 없었습니다. 신청자는 실제 MSIX 배포 근거를 확보하거나 재단에 인정 범위를 문의합니다. CI 산출물의 인정 여부는 **[미확인]**입니다. [재단 조건](https://signpath.org/terms)
2. 작성자·검토자·릴리스 승인자를 실명 또는 공개 계정으로 확정하고 팀원의 GitHub·SignPath 다중 인증을 확인합니다. 홈페이지와 다운로드 페이지에 `Code signing policy` 링크, 역할별 구성원, 개인정보 방침과 제공자 표기를 반영합니다. 제공자 표기는 승인 상태에 맞춥니다. 자동 업데이트가 접근하는 GitHub 및 제삼자 서비스 설명도 실제 배포판과 맞춥니다. [서명 정책 초안](policy.md)
3. 신청자가 양식에서 프로젝트 분류, 평판 근거, 본인의 이름·연락처·알게 된 경로를 기입합니다. 재단 행동 규범과 개인정보 처리 동의를 직접 읽고 제출합니다. [공식 신청서](https://signpath.org/apply)
4. 승인 후 아래 설정을 적용하고, 첫 서명 결과의 인증서·게시자·제품 버전을 대조합니다. 직접 배포판은 깨끗한 Windows 기기에서 설치·업데이트·재시작을 확인한 뒤 게시합니다.

## 승인 후 연결

SignPath 조직과 프로젝트에 신뢰할 빌드 시스템으로 GitHub.com을 연결하고 이 저장소를 지정합니다. 제출 계정에는 해당 정책의 요청 제출 권한을 주고 승인 권한은 사람에게 부여합니다. 정책에서 공식 태그의 출처, GitHub 호스팅 러너, 수동 승인을 제한 조건으로 설정합니다. 감사 로그를 사용할 때는 SignPath GitHub App의 저장소 접근을 설정합니다. [GitHub 연동 문서](https://docs.signpath.io/trusted-build-systems/github)

산출물 설정 이름은 `msix`입니다. 입력 ZIP에는 직접 배포용 MSIX 하나와 `shookshok.appinstaller`가 들어갑니다. MSIX에만 서명을 적용하고 이름을 보존하며 제품 이름과 버전 제한을 설정합니다. 워크플로는 무서명 산출물의 GitHub ID로 요청을 보내고 승인이 완료되면 서명된 MSIX를 별도 산출물로 올립니다. [Windows 워크플로](../../../.github/workflows/release-msix.yml)

| GitHub 설정 종류 | 이름 | 설정 기준 |
|---|---|---|
| Secret | `SIGNPATH_API_TOKEN` | 요청 제출 전용 CI 계정 토큰. 저장소 관리자가 등록 |
| Variable | `SIGNPATH_ORGANIZATION_ID`, `SIGNPATH_PROJECT_SLUG`, `SIGNPATH_SIGNING_POLICY_SLUG` | 승인된 조직·프로젝트·수동 승인 정책의 식별자 |
| Variable | `SIGNPATH_PUBLISHER` | 직접 배포 MSIX의 Publisher. 발급 인증서의 Subject와 일치 |
| Variable | `SIGNPATH_ENABLED` | 위 구성을 마친 후 활성화. 미설정 시 두 채널 모두 무서명 포장 가능 |
| Variable | `STORE_PACKAGE_NAME`, `STORE_PUBLISHER` | Store 채널용 Partner Center 예약 정보. CI 기본값은 포장 시험용 |
