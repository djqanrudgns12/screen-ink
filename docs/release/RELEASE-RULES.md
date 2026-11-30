# 슉쇽 (ShookShok) 배포 및 자동 업데이트 운영 규칙

> 기준 문서: [`docs/prd/12-update-and-release.md`](../prd/12-update-and-release.md)

## 1. 채널 구성 및 사용자 설치 원칙

| 채널 | 대상 환경 | 빌드 feature | 배포 형태 | 업데이트 방식 |
|---|---|---|---|---|
| **Microsoft Store (1순위)** | 일반 사용자, Store 허용 학교 PC | `store-build` (**`exe-updater` 미포함**) | Store 단일 `.msix` 제출 | OS Store 자동 업데이트(앱 내 외부 통신 0건) |
| **NSIS `.exe` (1순위 대체)** | Store 차단 학교 PC, 관리자 권한 없음(`currentUser`) | `exe-updater` (`require-authenticode`는 추후 SignPath 재신청 승인 등 공인 CA 확보 시 활성화) | 단일 `Shookshok_<v>_x64-setup.exe` | 인앱 `win-exe` 자동 업데이트 (`latest-win-exe.json`) |
| **Portable ZIP (예외)** | C: 초기화(복원) PC, USB 운용 | `exe-updater` | `Shookshok_<v>_x64-portable.zip` (`Shookshok.portable` 포함) | 인앱 알림·검증 ZIP 다운로드 + `data\` 보존 안내 |
| **macOS** | Apple Silicon Mac | 기본(OS 도구 사용) | 로컬 `Shookshok Self Sign` `.dmg` / `.app.zip` | `latest-mac.json` + 동일 DR 서명 검증 교체 |

- Direct MSIX (`.appinstaller`)는 신규 공개를 **영구 동결**한다(2026-11-30 SignPath 1차 미승인에 따라 심사 증거 유지 목적도 종료; 공개 Draft 미첨부).

---

## 2. 불변 서명 순서 (P0)

1. Store MSIX (`store-build`, `exe-updater` 제외)를 별도 타깃(`target-store`)에 빌드·격리 검증한다.
2. NSIS/Portable 바이너리(`--features exe-updater`)를 빌드한다.
3. **(추후 SignPath 재신청 승인 등 Authenticode 서명 활성 시)** 내부 `screen-ink.exe` · `uninstall.exe` · 포터블 `Shookshok.exe` → 외부 `setup.exe` 순으로 Authenticode 서명을 완료한다.
4. **모든 Authenticode 서명이 끝난 최종 바이트**에 대해 `minisign` (`scripts/sign-release-feeds.mjs`) 서명을 생성한다.
   - SignPath 서명 전에 `minisign`을 찍으면 PE 서명 시 해시가 바뀌어 전 사용자 업데이트 검증이 실패한다.

---

## 3. 공개 Draft 자산 규칙 및 영구 금지 목록

### 필수 공개 자산
- Windows: `Shookshok_<v>_x64-setup.exe`, `Shookshok_<v>_x64-portable.zip`, `latest-win-exe.json`, `latest-win-exe.json.minisig`, `SHA256SUMS.txt`
- macOS: `Shookshok_<v>_aarch64.app.zip`, `Shookshok_<v>_aarch64.dmg`, `latest-mac.json`
  - Windows 전용 패치라도 해당 릴리스에 **직전 유효 `latest-mac.json`** 을 반드시 함께 첨부하여 맥 업데이터 404를 막는다.
  - `latest-mac.json`의 `notes`는 구버전 맥 앱 호환을 위해 반드시 `string[]` 형태를 유지한다.

### 공개 릴리스 / Draft 첨부 영구 금지 목록
- **`latest-win.json`** (영구 미게시: `v0.4.0` 사용자가 별개 MSIX로 이중 설치되는 것을 방지)
- **`*.appinstaller`** 및 직접 배포 **`.msix`**
- Microsoft Store 제출용 **`.msix`** (Partner Center 전용 업로드)
- GitHub Actions macOS 러너의 **`ad-hoc(-)` 빌드** (CI 검증 아티팩트로만 유지, 릴리스 미첨부)

---

## 4. `minisign` 서명 키 운영 (`K1` · `K2`)

- **공개키 2개 내장**: `crates/ink-platform-windows/src/updater/keys.rs`에 `PUBKEY_CURRENT`(`K1`)와 `PUBKEY_NEXT`(`K2`)가 함께 내장되어 있다.
- **개인키 보관**:
  - `K1` 개인키: GitHub Environment `release-signing` (필수 승인자 1명 + `v*` 태그 제한) Secret `SHOOKSHOK_UPDATER_PRIVATE_KEY` 1곳 + 오프라인 물리 백업 매체.
  - `K2` 개인키: CI에 올리지 않고 오프라인 안전 매체에만 보관한다(긴급 교체용).
- **키 교체·폐기 절차**:
  1. `K1` 유출·교체 필요 시 `K2` 개인키로 피드·자산을 서명 전환한다.
  2. 다음 패치 버전에서 `keys.rs`의 `REVOKED_KEY_IDS`에 `K1`의 `keyId`를 추가하고 새 `K3` 공개키로 교체한다.

---

## 5. 릴리스 표준 절차 및 긴급 중단

1. 버전 확인 (`tauri.conf.json`, `Cargo.toml`, `package.json` 일치 + `release-verify` 통과).
2. 태그 푸시 (`vX.Y.Z`) → `release-msix.yml`이 Draft 생성 및 `latest-win-exe.json` 서명.
3. 로컬 Mac (`Shookshok Self Sign`)에서 `APPLE_SIGNING_IDENTITY="Shookshok Self Sign" sh scripts/release-mac.sh ...` 실행(DR 변경 시 `exit 1` 중단) 후 Draft에 합류.
4. 게시 전 검증: `npm run release:verify -- --draft vX.Y.Z`
5. GitHub UI에서 Draft 수동 Publish → 직후 `npm run release:verify -- --live vX.Y.Z` 실행.
6. **긴급 확산 중단 / 롤포워드**: 문제 판 발견 시 즉시 `gh release edit <직전 정상 태그> --latest`로 `latest` 포인터를 되돌리고, 수정 후 항상 상위 패치 버전과 더 큰 `release_seq`로 재배포한다(하향 버전 재사용 금지).
