# Code signing policy · 슉쇽 서명 정책

> **현재 상태 (2026-11-30): 보류** — SignPath Foundation 1차 신청이 대외 인지도 부족으로 미승인되어 재신청 승인 시 활성화할 예정입니다. 현재 Windows 직접 배포본(NSIS `.exe`·포터블 `.zip`)은 Authenticode 무서명(`minisign`+SHA-256 무결성 검증) 상태이며, 1순위 공식 서명 채널은 **Microsoft Store(MSIX)** 입니다.

**적용 대상**은 공식 저장소의 GitHub 호스팅 러너에서 빌드한 **Windows 직접 배포용 MSIX(`.msix`)** 및 **Windows NSIS 설치본(`.exe`)** 입니다. Microsoft Store용 MSIX의 배포 서명은 Microsoft Store에서 처리하며, macOS 빌드는 자체 서명(CI에서는 애드혹 서명)을 사용합니다.

- **공식 개발자(Maintainer)**: **찰떡쌤** ([djqanrudgns12](https://github.com/djqanrudgns12)) · **스파크쌤**
- **홈페이지 정책 주소**: [https://ink.ssamuniverse.com/code-signing/](https://ink.ssamuniverse.com/code-signing/)

| 역할 (Role) | 책임 | 확정 구성원 |
|---|---|---|
| **작성자 (Author)** | 제품 소스와 빌드·포장 스크립트 유지보수 | **찰떡쌤** ([djqanrudgns12](https://github.com/djqanrudgns12)) · **스파크쌤** |
| **검토자 (Reviewer)** | 모든 코드 변경·외부 PR·릴리스 워크플로 변경 검토 | **찰떡쌤** ([djqanrudgns12](https://github.com/djqanrudgns12)) · **스파크쌤** |
| **릴리스 승인자 (Approver)** | 공식 태그·커밋·빌드 출처 확인 후 SignPath 매 서명 요청 수동 승인 | **찰떡쌤** ([djqanrudgns12](https://github.com/djqanrudgns12)) · **스파크쌤** |

본 프로젝트는 공동 개발자(**찰떡쌤 · 스파크쌤**, 저장소 관리자 `djqanrudgns12`)가 유지보수하며, 외부 기여가 들어올 때도 직접 검토한 뒤 병합합니다. GitHub 계정에는 다중 인증(2FA)을 적용합니다.

공식 저장소의 검토된 릴리스 커밋에 대응하는 버전 태그(`v*`)만 서명 요청 대상으로 삼습니다. GitHub 호스팅 러너가 [release-msix.yml](../../../.github/workflows/release-msix.yml)로 해당 커밋을 빌드하고 포장 검사를 통과한 뒤 직접 배포용 산출물(`msix` · `nsis`)의 아티팩트 ID를 SignPath에 제출합니다. 승인자는 요청의 출처 저장소, 태그와 커밋, 워크플로 실행, 패키지 이름·버전·게시자가 릴리스와 일치하는지 대조하고 SignPath 대시보드에서 직접 수동 승인합니다. 등록한 승인자가 직접 승인한 결과만 공식 서명판으로 배포합니다.

개인정보 처리와 운영체제 구성 요소의 동작은 프로젝트 개인정보 처리방침에서 안내합니다. [개인정보 처리방침](https://ink.ssamuniverse.com/privacy/)

> *(추후 SignPath Foundation 재신청 승인 시 활성화할 예정 문구)* Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

---

## Code Signing Policy (English)

> **Current Status (2026-11-30): Deferred** — Our initial SignPath Foundation OSS application was declined due to early-stage public visibility and will be activated upon future reapplication approval. Windows direct-distribution builds are currently unsigned for Authenticode (verified via `minisign` + SHA-256), and **Microsoft Store (MSIX)** is our primary official signed channel.

This Code Signing Policy governs official Windows release artifacts built from the public repository [`djqanrudgns12/screen-ink`](https://github.com/djqanrudgns12/screen-ink) under the MIT License.

- **Scope**: Official Windows direct-distribution **MSIX packages (`.msix`)** and **NSIS installers (`.exe`)** built by GitHub-hosted runners in [`.github/workflows/release-msix.yml`](../../../.github/workflows/release-msix.yml). (Microsoft Store MSIX packages are signed by Microsoft Store; macOS builds use self-signing / ad-hoc signing in CI.)
- **Official Developers / Maintainers**: **찰떡쌤 · 스파크쌤 (Chaltteok-ssaem & Spark-ssaem)** — GitHub [`djqanrudgns12`](https://github.com/djqanrudgns12)

| Role | Responsibility | Member |
|---|---|---|
| **Author** | Maintains source code, build scripts, and packaging configuration | **찰떡쌤** ([`djqanrudgns12`](https://github.com/djqanrudgns12)) · **스파크쌤** |
| **Reviewer** | Reviews all changes, external pull requests, and release workflow edits | **찰떡쌤** ([`djqanrudgns12`](https://github.com/djqanrudgns12)) · **스파크쌤** |
| **Approver** | Verifies tag, commit, and GitHub Actions run provenance before manually approving each SignPath signing request | **찰떡쌤** ([`djqanrudgns12`](https://github.com/djqanrudgns12)) · **스파크쌤** |

- **Build & Signing Governance**: Only tagged releases (`v*`) built from verified commits on GitHub-hosted runners are submitted to SignPath (`artifact-configuration-slug`: `msix` and `nsis`). Every signing request requires explicit manual approval in SignPath by the designated Approver, protected with multi-factor authentication (2FA).
- **Privacy Policy**: ShookShok collects no personal data; optional opt-out anonymous feature counters (daily ephemeral ID, IP-stripped via first-party proxy) are documented in [https://ink.ssamuniverse.com/privacy/](https://ink.ssamuniverse.com/privacy/).
- **Code Signing Credit (pending future reapplication approval)**: Free code signing provided by [SignPath.io](https://about.signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).
