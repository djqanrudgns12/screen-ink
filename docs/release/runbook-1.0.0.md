# 슉쇽(ShookShok) 1.0.0 릴리스 절차서 (`runbook-1.0.0`)

- **대상 판**: `1.0.0` (태그 `v1.0.0` → 커밋 `139415f` / 빌드 `#12`, 직전 공개 판 `v0.4.0` `18db228`)
- **기준 문서**: [12-update-and-release.md](../prd/12-update-and-release.md) · [RELEASE-RULES.md](RELEASE-RULES.md) · [notes-1.0.0.md](notes-1.0.0.md) · [runbook-0.4.0.md](runbook-0.4.0.md)
- **배포 전략**: SignPath 1차 반려(2026-11-30)에 따라 무료 ①안(**Microsoft Store MSIX 1순위** + **무서명 NSIS `.exe`/Portable 및 `minisign` 인앱 업데이터** 병행, 추후 SignPath 재신청, `8e194d4`)으로 진행한다.
- **원칙**:
  - 초안(Draft) 생성과 검증 준비까지는 자동화/에이전트가 수행할 수 있으나, **GitHub 공개(`--draft=false --latest`)와 Microsoft Store 제출은 사람이 직접 확인·승인한 뒤** 진행한다(공개하는 순간 기존 `0.4.0` 맥 앱이 하루 안에 받는다).
  - 아래 모든 실기·실행 결과 칸은 실기 담당 에이전트/사람이 채울 때까지 `[ ] 대기`로 둔다.

---

## 0. 현재 상태 표 (2026-11-30 기준)

| # | 항목 | 상태 | 근거 · 커밋 | 결과 |
|---:|---|---|---|---|
| 1 | 전역 `1.0.0` 판 번호 상향 및 이동형 업데이트 팝업 UI | 완료 | `tauri.conf.json` · `Cargo.toml` · `package.json` · `UpdateFloatingWindow.svelte` · `75dff8f` | 완료 |
| 2 | Windows `win-exe` 인앱 업데이터·Store 격리·이중 서명 파이프라인 | 완료 | `exe-updater` / `store-build` 격리 · `sign-release-feeds.mjs` · `release-verify.mjs` · `18569a0` | 완료 |
| 3 | SignPath 1차 반려 반영 및 무료 ①안 전략 확정 | 완료 | Store 1순위 + 무서명 NSIS/Portable + `minisign`, [12-update-and-release.md](../prd/12-update-and-release.md) · `8e194d4` | 완료 |
| 4 | `release-msix.yml` Direct MSIX(SignPath 심사 증거) 수동 전용 분리 | 완료 | `workflow_dispatch(channel=both\|direct)` 전용 분리 · `6985286` | 완료 |
| 5 | `1.0.0` 릴리스 노트 원본 작성 | 완료 | [notes-1.0.0.md](notes-1.0.0.md) (`§1` Windows/Mac 공용 3줄 · `§2` 한 · `§3` 영) · `8503abb` | 완료 |
| 6 | GitHub Environment `release-signing` 설정 | 완료 | 시크릿 `SHOOKSHOK_UPDATER_PRIVATE_KEY` 등록 · 배포 규칙 `v*` 태그 1건(승인자 없음) | 완료 |
| 7 | `scripts/release-mac.sh` 기존 Draft 합류 보강 | 완료 | 기존 Draft에 `gh release upload --clobber`, 공개된 릴리스면 중단 · `e72f35f` | 완료 |
| 8 | `v1.0.0` 태그 Windows 태그 빌드 및 Draft 생성 | 완료 | `release-msix.yml` 빌드 `#12` (`46425394772`, `v1.0.0` → `139415f`) | 통과 |
| 9 | Windows 실기 관문 (`v0.4.0` 덮어쓰기 + `1.0.0→1.0.1` 리허설) | 완료 | §3 절차 (`v0.4.0→1.0.0` + `#12` `1.0.0→1.0.1` 7항목 + Portable) | 통과 |
| 10 | 맥 서명 빌드 합류 (`Shookshok Self Sign`, 동일 DR `1e4c5a05…`) | 완료 | §4 절차 (`139415f` 격리 worktree, DR 일치) | 통과 |
| 11 | Draft 검증 → 사용자 승인 → 공개 → 라이브 검증 | 완료 | §5 절차 (`--draft v1.0.0 --require-mac` · `--live v1.0.0` · `2026-11-30T13:40:20Z`) | 통과 |
| 12 | 공개 뒤 확인 (맥 `0.4.0→1.0.0` 권한 유지, Windows 안내) | 대기 | §6 절차 (맥 실기 1회 확인은 사용자 실행 대기) | [ ] 대기 |
| 13 | Microsoft Store 제출 (사람 몫) | 진행 중 | §7 절차 (`9P6TXTXNCL95`, `shookshok_1.0.0.0_x64_store.msix` 준비 완료 · 제출은 사람) | [ ] 대기 |

---

## 1. 사전 준비 (환경 · 시크릿 · 태그 규칙)

1. **GitHub Environment (`release-signing`) 확인**:
   - 시크릿 `SHOOKSHOK_UPDATER_PRIVATE_KEY` 등록 완료(`minisign` `K1` 개인키).
   - 배포 규칙: `v*` 태그 1건(승인자 없음).
   - 개인키 원본 위치: 맥 `~/Desktop/Architecture/Shookshok key/` *(키 값은 문서·로그·커밋에 절대 기록하지 않는다).*
2. **저장소 Variables 상태 확인**:
   - `SIGNPATH_ENABLED`: 미설정/비활성 → 무서명 다리판(`authenticode_policy: "optional"`)으로 빌드·서명한다.
   - Store용 `STORE_PACKAGE_NAME`, `STORE_PUBLISHER`: Partner Center 앱 이름 예약 후 7절에서 등록한다.
3. **버전 일치 대상 확인 (`1.0.0`, `75dff8f`)**:
   - `apps/screen-ink/src-tauri/tauri.conf.json` (`"version": "1.0.0"`)
   - 루트 `Cargo.toml` (`[workspace.package] version = "1.0.0"`)
   - `apps/screen-ink/package.json` (`"version": "1.0.0"`)
4. **노트 원본 확인 ([notes-1.0.0.md](notes-1.0.0.md), `8503abb`)**:
   - `sign-feeds`는 [notes-1.0.0.md](notes-1.0.0.md) `§1` 표의 3줄을 Windows 피드 `latest-win-exe.json`의 `notes`로 넣고, 맥은 같은 세 줄을 `scripts/release-mac.sh` 인자로 전달한다.

| 점검 항목 | 확인 내용 | 결과 |
|---|---|---|
| Environment `release-signing` | `SHOOKSHOK_UPDATER_PRIVATE_KEY` + `v*` 태그 규칙(승인자 없음) | 통과 |
| 버전 파일 3종 일치 | `tauri.conf.json` · `Cargo.toml` · `apps/screen-ink/package.json` = `1.0.0` | 통과 |
| 노트 원본 확인 | [notes-1.0.0.md](notes-1.0.0.md) `§1` 3줄 고정 | 통과 |

---

## 2. Windows 태그 빌드와 Draft 점검

`v1.0.0` 태그(`8503abb`)가 푸시되면 [`.github/workflows/release-msix.yml`](../../.github/workflows/release-msix.yml) 이 아래 순서로 실행된다(`6985286`):

1. **`package-msix`** (`windows-latest`):
   - **Store 격리 빌드**: `CARGO_TARGET_DIR=target-store` + `--features store-build` 빌드 → `release-verify.mjs --check-store-pe` PE 격리 검사 → Store MSIX 포장·재검사 → Actions 아티팩트 **`screen-ink-msix-store`** 로만 업로드(Draft 미첨부).
   - **Direct MSIX (SignPath 심사 증거)**: `workflow_dispatch(channel=both|direct)` 전용이므로 태그 빌드에서는 실행되지 않는다.
   - **NSIS · Portable 빌드**: `--features exe-updater`로 `Shookshok_1.0.0_x64-portable.zip` 및 `Shookshok_1.0.0_x64-setup.exe` 생성.
2. **`sign-feeds`** (`ubuntu-latest`, `environment: release-signing`):
   - `scripts/sign-release-feeds.mjs`가 `latest-win-exe.json`, `latest-win-exe.json.minisig`, `SHA256SUMS.txt` 생성([notes-1.0.0.md](notes-1.0.0.md) `§1` 표 반영) 후 `release-verify.mjs --local` 통과.
3. **`attach-draft`** (`ubuntu-latest`):
   - 금지 자산(`latest-win.json`, `*.msix`, `*.appinstaller`) 포함 시 즉시 실패 차단 후, 허용된 Windows 자산 5개만 `v1.0.0` **Draft** 릴리스로 생성·첨부한다.
   - *(참고)* `package-mac` 잡이 생성하는 GitHub Actions 맥 `ad-hoc(-)` 산출물은 릴리스 Draft에 붙이지 않는다.

### 점검 명령
```sh
gh run list --workflow release-msix.yml -L 5 --repo djqanrudgns12/screen-ink
gh run view <run-id> --repo djqanrudgns12/screen-ink
gh release view v1.0.0 --repo djqanrudgns12/screen-ink --json isDraft,assets
```

### 기대 자산 목록 및 차단 확인

| 구분 | 파일명 / 아티팩트 | 비고 | 결과 |
|---|---|---|---|
| **Draft 기대 (Windows 태그 빌드, 5개)** | `Shookshok_1.0.0_x64-setup.exe` | NSIS `currentUser` (`exe-updater`) | 통과 (5,865,710B) |
| **Draft 기대 (Windows 태그 빌드, 5개)** | `Shookshok_1.0.0_x64-portable.zip` | Portable (`Shookshok.exe`·`Shookshok.portable`·`LICENSE`) | 통과 (7,570,287B) |
| **Draft 기대 (Windows 태그 빌드, 5개)** | `latest-win-exe.json` | Windows 인앱 업데이터 정적 피드 | 통과 (2,069B) |
| **Draft 기대 (Windows 태그 빌드, 5개)** | `latest-win-exe.json.minisig` | 피드 `K1` 서명 (`shookshok\|win\|feed\|...`) | 통과 (291B) |
| **Draft 기대 (Windows 태그 빌드, 5개)** | `SHA256SUMS.txt` | 자산 SHA-256 목록 | 통과 (375B) |
| **Draft 기대 (4절 맥 합류 뒤 추가, +3개)** | `Shookshok_1.0.0_aarch64.app.zip` | 로컬 `Shookshok Self Sign` 서명 ZIP | 통과 (7,382,218B) |
| **Draft 기대 (4절 맥 합류 뒤 추가, +3개)** | `Shookshok_1.0.0_aarch64.dmg` | 로컬 `Shookshok Self Sign` 서명 DMG | 통과 (8,806,712B) |
| **Draft 기대 (4절 맥 합류 뒤 추가, +3개)** | `latest-mac.json` | `notes` 문자열 3개 · SHA-256 일치 | 통과 (451B) |
| **Actions 아티팩트 (Draft 미첨부)** | `screen-ink-msix-store` | `shookshok_1.0.0.0_x64_store.msix` (Store 제출용) | 통과 (`--check-store-pe`, 6,927,728B) |
| **영구 금지 자산 (존재 시 즉시 중단)** | `latest-win.json`, `*.msix`, `*.appinstaller`, CI 맥 ad-hoc | Draft 내 0건 확인 | 통과 (0건 · `latest-win.json` 404) |

---

## 3. Windows 실기 관문

Windows 실기에서 Draft 산출물(`Shookshok_1.0.0_x64-setup.exe`, `Shookshok_1.0.0_x64-portable.zip`)을 내려받아 아래 세 단계를 통과한다.

### 3.1 `v0.4.0` 위 덮어쓰기 설치
1. 기존 `v0.4.0` NSIS 설치 상태에서 설정·단축키 값을 하나 이상 사용자 지정으로 두고 앱을 종료한다.
2. `Shookshok_1.0.0_x64-setup.exe`를 실행해 관리자 권한 없이(`currentUser`) 덮어쓰기 설치한다.
3. 앱 실행 뒤 버전 `1.0.0` 표기, `%APPDATA%\Shookshok` 기존 설정·단축키 보존, `F1`·`Alt+1`·`Alt+2` 정상 동작을 확인한다.

| 항목 | 확인 내용 | 결과 |
|---|---|---|
| `v0.4.0 → 1.0.0` 덮어쓰기 | UAC 없음, `%APPDATA%\Shookshok` 설정·단축키 보존, `1.0.0` 정상 기동 | 통과 (`rehearsal-v100`) |

### 3.2 로컬 시험 피드 `1.0.0 → 1.0.1` 인앱 업데이트 리허설
`crates/ink-platform-windows/src/updater/feed.rs`의 `SCREEN_INK_UPDATE_FEED` 로컬 허용 규칙(`http://127.0.0.1:<포트>/...`)을 사용해 `1.0.0 → 1.0.1` 가상 업데이트 리허설을 돌린다(로컬 HTTP 서버로 `1.0.1` 시험 NSIS 설치본과 `sign-release-feeds.mjs --url-base http://127.0.0.1:<포트>`로 서명한 시험 피드 제공).

```powershell
$env:SCREEN_INK_UPDATE_FEED = "http://127.0.0.1:<포트>/latest-win-exe.json"
$env:SCREEN_INK_UPDATE_DELAY_SECS = "5"
& "$env:LOCALAPPDATA\Shookshok\Shookshok.exe"
```

| 순서 | 검증 항목 | 통과 기준 | 결과 |
|---:|---|---|---|
| 1 | 업데이트 팝업 | `1.0.1` 알림 창 표시 및 `notes` 문구 출력 | 통과 (`#12`, `seq=14`, `NsisInstaller`) |
| 2 | `"오늘은 그만"` | 클릭 시 `update.snooze`에 오늘 날짜 기록, 재실행 시 당일 자동 팝업 억제 | 통과 (`2026-11-30` · 재실행 억제) |
| 3 | 진행률 표시 | `[지금 업데이트]` 클릭 후 다운로드 진행률 정상 갱신(`update.snooze` 초기화 또는 `[지금 확인]`으로 재진입) | 통과 (`100% 5.6 MB / 5.6 MB`) |
| 4 | 무결성 검증 | `minisign` 서명 · SHA-256 · 파일 크기 검증 통과 | 통과 (`검증 통과 · 일치`) |
| 5 | 설정 백업 | 적용 전 `%APPDATA%\Shookshok\settings.pre-1.0.0.json` 생성 확인 | 통과 (`settings.pre-1.0.0.json` 4,464B) |
| 6 | 인플라이트 저널 | `update.inflight` 기록 후 새 판 재실행 뒤 저널 정상 정리 | 통과 (기록 후 `""` 정리) |
| 7 | 무인 재시작 | `/P /UPDATE /R` 적용 뒤 `1.0.1` 무인 재시작 및 기존 설정 유지 | 통과 (`PID 37436`, `1.0.1`, `dark` 유지) |

### 3.3 Portable ZIP 1회 기동 확인
1. `Shookshok_1.0.0_x64-portable.zip`을 임시 폴더에 압축 해제하고 내부 3종(`Shookshok.exe`, `Shookshok.portable`, `LICENSE`) 존재를 확인한다.
2. `Shookshok.exe` 1회 실행 → 버전 `1.0.0` 및 `data\` 저장 동작 확인 → 종료 뒤 임시 폴더 삭제.

| 항목 | 확인 내용 | 결과 |
|---|---|---|
| Portable ZIP 기동 | 3종 파일 존재 · `1.0.0` 실행 및 `data\` 생성 확인 후 정리 | 통과 (`PID 37616`, `data\` 생성) |

---

## 4. 맥 합류

> **중요**: Windows 태그 빌드(`release-msix.yml`)가 `v1.0.0` **Draft를 먼저 만든 뒤**, 로컬 Mac에서 `feat/foundation` 최신(`e72f35f` 이상 — `v1.0.0` 태그는 `8503abb`이므로 브랜치 체크아웃 상태에서 실행)으로 합류한다. GitHub Actions의 맥 `ad-hoc` 산출물은 릴리스에 절대 붙이지 않는다.

1. **키체인 인증서 및 DR 사전 확인**:
   ```sh
   security find-identity -v -p codesigning
   cat target/mac-dr.txt
   ```
   - `"Shookshok Self Sign"` 존재 및 직전 `0.4.0`과 동일한 DR(`identifier "com.ssamuniverse.shookshok" and certificate leaf = H"1e4c5a0532cb54f46c4e7a22ea42e2d5c1226665"`, `1e4c5a05…`)을 확인한다.
2. **맥 서명 빌드 + 기존 Draft 합류 실행**:
   - [notes-1.0.0.md](notes-1.0.0.md) `§1`의 세 줄을 인자로 그대로 넘긴다:
   ```sh
   APPLE_SIGNING_IDENTITY="Shookshok Self Sign" sh scripts/release-mac.sh \
     "Windows 설치판도 앱 안에서 바로 업데이트돼요" \
     "Alt+2 확대가 더 선명해지고 클릭으로 확대 위치를 고정해요" \
     "F1 영역 조정에 자석 맞춤과 Shift 비율 고정이 생겼어요"
   ```
   - `e72f35f` 동작: `v1.0.0` Draft가 이미 있으면 `gh release upload v1.0.0 --repo djqanrudgns12/screen-ink --clobber`로 맥 자산 3종(`Shookshok_1.0.0_aarch64.app.zip`, `Shookshok_1.0.0_aarch64.dmg`, `latest-mac.json`)을 기존 Draft에 합류시킨다. 이미 공개된 릴리스면 `exit 1`로 중단한다.
   - **DR 불일치 중단 규칙**: `scripts/mac-build-dmg.sh`가 DR 불일치를 감지하면 `exit 1`로 즉시 중단한다. **`ALLOW_DR_CHANGE=1`은 원인을 확인·보고한 뒤 의도한 인증서 교체일 때만** 사용한다.
3. **로컬 서명 · 피드 확인**:
   ```sh
   codesign --verify --deep --strict target/release/bundle/macos/Shookshok.app
   codesign -dr - target/release/bundle/macos/Shookshok.app
   shasum -a 256 target/release/upload/Shookshok_1.0.0_aarch64.app.zip
   cat target/release/upload/latest-mac.json
   ```
   - `latest-mac.json`의 `version` = `"1.0.0"`, `notes` 길이 3개(`string[]`), `url` = `https://github.com/djqanrudgns12/screen-ink/releases/download/v1.0.0/Shookshok_1.0.0_aarch64.app.zip`, `sha256` 64자리 hex 일치 확인.

| 항목 | 확인 내용 | 결과 |
|---|---|---|
| DR 일치 확인 | `1e4c5a05…` (`0.4.0`과 동일, `ALLOW_DR_CHANGE` 미사용) | 통과 |
| Draft 합류 | 맥 3종(`app.zip`·`dmg`·`latest-mac.json`) `v1.0.0` Draft 업로드 완료 | 통과 |

---

## 5. 검증 · 공개

1. **Draft 전체 자동 검증** (Windows 5개 + 맥 3개 = 총 8개 자산 완비 및 금지 자산 0건):
   ```sh
   npm run release:verify -- --draft v1.0.0 --require-mac
   ```
2. **릴리스 본문 반영**: [notes-1.0.0.md](notes-1.0.0.md) `§2`·`§3` 본문(제목 `"슉쇽 1.0.0"`)을 `v1.0.0` Draft 본문에 반영한다.
3. **공개 실행 (사용자 최종 승인 뒤에만 실행)**:
   > **주의**: `--draft=false --latest` 실행 즉시 `releases/latest/download/latest-mac.json`과 `latest-win-exe.json`이 `1.0.0`을 가리킨다. **반드시 사용자 승인 뒤 실행한다.**
   ```sh
   gh release edit v1.0.0 --repo djqanrudgns12/screen-ink --draft=false --latest
   ```
   *(필요 시 `--title "슉쇽 1.0.0" --notes-file <정리된-본문.md>` 함께 지정)*
4. **공개 직후 라이브 검증**:
   ```sh
   npm run release:verify -- --live v1.0.0
   ```

| 단계 | 명령 / 확인 내용 | 결과 |
|---|---|---|
| Draft 검증 | `npm run release:verify -- --draft v1.0.0 --require-mac` | 통과 (8개 자산) |
| 사용자 승인 · 공개 | `gh release edit v1.0.0 --repo djqanrudgns12/screen-ink --draft=false --latest` | 통과 (`2026-11-30T13:40:20Z`) |
| 라이브 검증 | `npm run release:verify -- --live v1.0.0` | 통과 (`mac=1.0.0`) |

---

## 6. 공개 뒤 확인

1. **맥 권한 유지 실기 (`0.4.0 → 1.0.0`)**:
   - 맥 업데이터는 `https://github.com/djqanrudgns12/screen-ink/releases/latest/download/latest-mac.json`만 보므로 **공개 뒤에만 실기 검증이 가능하다**(공개 전 근거는 4절의 DR `1e4c5a05…`가 설치된 `0.4.0`과 동일함).
   - `/Applications/Shookshok.app`(기존 `0.4.0` 서명판, 화면 기록·손쉬운 사용 허용 상태)을 완전히 종료한 뒤 아래 명령으로 5초 뒤 업데이트를 확인하거나 설정 › 일반 › `[지금 확인]`으로 실행한다:
     ```sh
     SCREEN_INK_UPDATE_DELAY_SECS=5 /Applications/Shookshok.app/Contents/MacOS/screen-ink
     ```
   - `1.0.0` 알림 창 → `[지금 업데이트]` → SHA-256 및 DR 서명 검증 → 재실행 뒤 버전 `1.0.0` 및 화면 기록·손쉬운 사용 권한 유지(`F1`·`F2` 정상 작동)를 확인한다.
2. **Windows `v0.4.0` 실사용자 1회 덮어쓰기 안내**:
   - `latest-win.json`은 영구 미게시(`v0.4.0` 사용자가 별개 MSIX 앱으로 이중 설치되는 것을 방지)하므로, 기존 `v0.4.0` Windows 사용자는 `Shookshok_1.0.0_x64-setup.exe`를 1회 덮어쓰기 설치하도록 안내한다(`%APPDATA%\Shookshok` 설정 보존, 이후 `1.0.0+`부터 인앱 자동 업데이트 승계).

| 항목 | 확인 내용 | 결과 |
|---|---|---|
| 맥 `0.4.0 → 1.0.0` 권한 유지 | 인앱 업데이트 뒤 버전 `1.0.0` + 화면 기록·손쉬운 사용 권한 유지(`F1`·`F2`) | [ ] 대기 |
| Windows `v0.4.0` 안내 | `v0.4.0` 실사용자 대상 `Shookshok_1.0.0_x64-setup.exe` 1회 덮어쓰기 안내 | [ ] 대기 |

---

## 7. Store 제출 (사람 몫)

Microsoft Store 1순위 채널 제출은 Partner Center 계정 작업이 필요하므로 사람이 직접 진행한다.

1. Partner Center 신원 인증 완료 및 앱 이름 예약.
2. GitHub 저장소 Variables에 `STORE_PACKAGE_NAME`, `STORE_PUBLISHER`(`CN=...`) 등록.
3. GitHub Actions에서 `.github/workflows/release-msix.yml`을 **`workflow_dispatch` (`channel=store`)** 로 수동 실행한다(`v1.0.0` 태그 기준).
4. 생성된 Actions 아티팩트 `screen-ink-msix-store`에서 **`shookshok_1.0.0.0_x64_store.msix` 1개**만 내려받는다(`exe-updater` 미포함, `check-store-pe` 통과).
5. Partner Center에 `shookshok_1.0.0.0_x64_store.msix` 1개와 개인정보 처리방침 URL **`https://ink.ssamuniverse.com/privacy/`** 를 등록해 제출한다.

| 항목 | 확인 내용 | 결과 |
|---|---|---|
| Partner Center · 변수 등록 | 신원 인증·이름 예약 및 `STORE_PACKAGE_NAME` · `STORE_PUBLISHER` 등록 | [ ] 대기 |
| Store MSIX 빌드·제출 | `workflow_dispatch(channel=store)` → `shookshok_1.0.0.0_x64_store.msix` + 개인정보 URL 제출 | [ ] 대기 |

---

## 8. 다시 태그해야 할 때

> **절대 원칙**: **이미 공개된 태그는 절대 삭제하거나 다시 쓰지 않는다.**

### 8.1 초안(Draft) 단계(공개 전 문제 발견)
반드시 **Draft 릴리스 → 로컬 태그 → 원격 태그** 순서로 삭제해 태그 없는 유령 Draft가 남지 않게 한다:
```sh
gh release delete v1.0.0 --repo djqanrudgns12/screen-ink --yes
git tag -d v1.0.0
git push origin :refs/tags/v1.0.0
```
- 코드를 수정해 커밋·푸시한 뒤 새 태그 `v1.0.0`을 다시 생성·푸시한다(`--force` 푸시 금지).

### 8.2 이미 공개된 뒤(긴급 중단 및 롤포워드)
1. **확산 즉시 중단 (`latest` 포인터 복구)**:
   ```sh
   gh release edit v1.0.0 --repo djqanrudgns12/screen-ink --draft=true
   gh release edit v0.4.0 --repo djqanrudgns12/screen-ink --latest
   curl -fsSL https://github.com/djqanrudgns12/screen-ink/releases/latest/download/latest-mac.json
   ```
   - `latest-mac.json`의 `version`이 `"0.4.0"`으로 복구되었는지 확인한다(이미 `1.0.0`을 받은 Windows/Mac 앱이 있더라도 태그는 그대로 둔다).
2. **롤포워드(Roll-forward)**:
   - 수정 커밋 뒤 상위 패치 버전(`v1.0.1`)과 더 큰 `release_seq`로 새 릴리스를 발행한다(하향 버전 재사용 금지).
