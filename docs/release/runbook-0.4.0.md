# 슉쇽(ShookShok) 0.4.0 릴리스 절차서 (`runbook-0.4.0`)

- **대상 판**: `0.4.0` (태그 `v0.4.0`, 직전 공개 판 `v0.3.2` `7883f13`)
- **기준 문서**: [PRD-3차-마무리.md](../plans/2026-11-28/PRD-3차-마무리.md) §2·§5.4·§8 · [checklist-2.md](checklist-2.md) · [notes-0.4.0.md](notes-0.4.0.md)
- **원칙**:
  - 초안(Draft) 생성까지는 자동화/에이전트가 준비할 수 있으나, **GitHub `[Publish release]` 클릭(또는 공개 명령 실행)은 사람이 직접 확인한 뒤** 진행한다(공개하는 순간 기존 0.3.2 맥 앱들이 하루 안에 받는다).
  - 앱 판 번호는 마지막 Windows 확인([W36-win-final-check.md](../plans/2026-11-28/briefs/W36-win-final-check.md))을 0.4.0 후보판으로 돌리기 위해 `4e0cf03`에서 이미 `0.4.0`으로 올렸다. **태그(`v0.4.0`)·초안 생성 및 공개**는 W36 관문이 닫힌 릴리스 시점에 실행한다.

---

## 1. 0.4.0 관문 확인 표 (PRD-3차 §2·§5 목표 대 현재 값, 2026-11-29 `0c69d28` 기준)

| # | 지표 / 항목 | 3차 관문 목표 ([PRD-3차 §2·§5](../plans/2026-11-28/PRD-3차-마무리.md#2-3차-목표치-현실적으로)) | 현재 값 (실측·근거) | 진척 id · 문서 · 커밋 | 판정 |
|---:|---|---|---|---|---|
| 1 | Windows 4K 첫 강조 p95 | ≤ 30 ms (`n ≥ 100`) | **4K 29.6 ms** · FHD 22.9 ms (`n=100`) | `2.5` · [2026-11-28-windows-highlight.md](../benchmark/2026-11-28-windows-highlight.md) · `ea037a5` | **통과** |
| 2 | Windows RB-20 굳음 | 100 ms 초과 0회 (4모드 × 133표본) | **0/631회** (최대 86.4 ms) | `3f-frozen` · [2026-11-28-windows-idle.md](../benchmark/2026-11-28-windows-idle.md) · `8aab169` | **통과** |
| 3 | Windows 대기 메모리 (합산 작업 집합 중앙값) | ≤ 550 MiB, M1 p95 ≤ 150 ms 유지 | 10분 **229.70 MiB** (M1 66 ms) · 60분 **238.57 MiB** (대기 뒤 첫 4K 120·FHD 69 ms, 검은 화면 0/42) | `3-MEM-W`·`2.2`·`R-win-regress` · [2026-11-28-windows-idle.md](../benchmark/2026-11-28-windows-idle.md)·[2026-11-28-windows-p3-measure.md](../benchmark/2026-11-28-windows-p3-measure.md) · `8aab169`·`00163f2` | **통과** |
| 4 | 맥 대기 자원 기준선 | 기준선 기록 (본체 + 웹 화면 10분) | 본체 footprint 36 MB·RSS 139.8 MiB, 합산 RSS 중앙 1,003 MiB, CPU 0.48% | `3-MAC-IDLE` · [PRD-3차 §11](../plans/2026-11-28/PRD-3차-마무리.md#p1-관문-2026-11-28-0900-kst) · `7aaaf00` | **통과** |
| 5 | 인식 재생 (실제 287점) | Top-1 ≥ 85% · Top-3 ≥ 93% | **Top-1 94.8%(272/287)** · **Top-3 95.1%(273/287)** (고침 전 90.9%·93.7%, 손실 0점) | `3-RECOG` · [2026-11-28-recog-replay.md](../benchmark/2026-11-28-recog-replay.md)·[2026-11-28-holdout.md](../benchmark/2026-11-28-holdout.md) · `e9b2d50`·`2f3a85e`·`978b460` | **통과** |
| 6 | 인식 회귀 (합성·G3·사례 기준선·CI) | 합성 16/16 · G3 ≥ 80% · 기준선 −1 이내 · CI 고정 | 합성 16/16 · **G3 96.9%(62/64)** · 손실 0 · 커서 p95 0.8 ms · CI 새 장면 1·2차 Top-1 ≥ 80% 고정(실행 `46243415151` 성공) | `3-RECOG`·`7.3` · [2026-11-28-holdout.md](../benchmark/2026-11-28-holdout.md) · `2f3a85e`·`28396a4` | **통과** |
| 7 | 인식 일반화 (새 장면 `≥ 60점`) | Top-1 ≥ 80% | **2차 100점 Top-1 85.0%(85/100) · Top-3 92.0%(92/100) · 평균 경계 오차 0.28 px** (Windows·맥 일치, 1차 96점은 고침 뒤 92.7%; 가린 둥근 그림 남은 변은 알려진 한계) | `3-HOLDOUT`·`R2-CAP`·`7.3` · [2026-11-29-holdout2.md](../benchmark/2026-11-29-holdout2.md)·[2026-11-28-holdout.md](../benchmark/2026-11-28-holdout.md) · `b43a394`·`28396a4` | **통과** |
| 8 | M10 Snipaste 대비 | 같은 점에서 Top-1 ≥ Snipaste | **같은 370점에서 슉쇽 Top-1 94.3%(349/370) 대 Snipaste 58.1%(215/370)** (+134점), 미적중 155점 중 **90.3%(140/155)** 적중 · D1~D22 재발 0 · 미실행 13점 | `3f-snipaste` · [2026-11-28-snipaste.md](../benchmark/2026-11-28-snipaste.md) · `4347da1` | **통과** |
| 9 | 맥 판서 진입 · Alt+1 · 트레이 팝오버 | ≤ 150 ms · ≤ 150 ms · ≤ 140 ms | 판서 97~121 ms · 확대→판서 126~141 ms · 트레이 p95 **99.8 ms** | `3-DRAW-MAC`·`5.3`·`1.3` · [PRD-3차 §11](../plans/2026-11-28/PRD-3차-마무리.md#p1-관문-2026-11-28-0900-kst) · `f0ab8c6`·`7aaaf00` | **통과** |
| 10 | 맥 200회 반복 | 20 → 200회 +5% 미만 | 20회 1688 → 200회 1773 MiB(+5.0%) → 쉰 뒤 **1606 MiB**(미축적) | `7.4` · [PRD-3차 §11](../plans/2026-11-28/PRD-3차-마무리.md#p1-관문-2026-11-28-0900-kst) · `7aaaf00` | **통과(경계)** |
| 11 | 맥 4K 확대 CPU | ≥ 30 fps에서 한 코어 ≤ 40% | **평균 7.6%·최대 8.3%**, 62 Hz | `M13` · `docs/progress/README.md` · `7aaaf00` | **통과** |
| 12 | 두 OS 화면 확인 (ko/en) | 점검표 결함 0(고침·사유) | 맥 27줄·Win 30줄 통과, 트레이 한글(`ffcdd7b`)·`Esc` 빈 창 방지 및 조합 중 `Esc`/방향키(`288c63e`) 단위 시험 통과 → **Windows 실기 확인 W36 남음** | `3-CHECKLIST`·`R2-UI-TRAY` · [mac-screen-check.md](../qa/2026-11-28/mac-screen-check.md)·[win-screen-check.md](../qa/2026-11-28/win-screen-check.md)·[pre-040-review.md](../qa/2026-11-29/pre-040-review.md) · `ffcdd7b`·`288c63e` | **W36 남음** |
| 13 | 4K 판서 복사·저장 UI 멈춤 | UI 멈춤 ≤ 100 ms | **W31 복사 최대 50.17 ms · 저장 최대 45.05 ms** (각 10/10, 초과·시간 초과 0회), F1 진입 p95 4K 79·FHD 78 ms(검은 화면 0), 맥 4K·동시 저장(C2) 실기 통과(Windows C2 재확인은 W36) | `4.7` · [2026-11-28-windows-p3-measure.md](../benchmark/2026-11-28-windows-p3-measure.md)·[pre-040-review.md](../qa/2026-11-29/pre-040-review.md) · `8915561`·`34dcb82`·`a6dfa3d`·`45d6051`·`e18921f` | **통과** |
| 14 | Windows 시나리오 카드 S1~S15 | 카드별 판정 표 | W28 1차 통과 6(S2·S3·S6·S7·S8·S9) · S1 정의 확정(`a584d84`) · S5 `C` 색 복사 고침(`7ca9275`, 맥 실기 통과) · **S4·S5·S10·S15 Windows 확인 W36 남음** · 사람 몫 4(S11~S14) | `7.2` · [2026-11-28-win-scenarios.md](../benchmark/2026-11-28-win-scenarios.md)·[pre-040-review.md](../qa/2026-11-29/pre-040-review.md) · `a75f260`·`7ca9275`·`e18921f` | **W36 남음** |
| 15 | 릴리스 CI 초록 · 스토어 자료 · 설치 확인 | CI 초록(서명 건너뜀) · 스크린숏/로고 · NSIS 설치 | 릴리스 CI 초록(`46239975257`, MSIX 2종·맥 애드혹 DMG/ZIP)·SignPath 자료(`a2f9309`)·스토어 설명/개인정보/로고(`cb1b247`)·점검표 현행화(`9f7ee51`) 완료 · **스토어 Windows 스크린숏 12장(`D4`)·NSIS 설치/제거 및 포터블 실기(`7.6`) W36 남음** | `D11`·`D4`·`7.5`·`7.6` · [msix-packaging.md](../store/msix-packaging.md)·[checklist-2.md](checklist-2.md) · `9c9c87c`·`8950a61`·`cb1b247`·`a2f9309`·`9f7ee51` | **W36 남음** |
| 16 | 판 번호 0.4.0 · 전 변경 검토 고침 | 판 번호 `0.4.0` 반영 + 검토 결함 고침·전체 검사 | **판 번호 `0.4.0` 이미 반영(`4e0cf03`)**, `G4c` 맥 전체 검사 통과(Rust 410·JS 299·clippy·check-windows·i18n), `X6b`·`G4d` 결함 C1~C8·P1·P2·P4~P6 고침·맥 실기 통과(Windows C1~C4·C7 확인은 W36) | `3-REL-040` · [pre-040-review.md](../qa/2026-11-29/pre-040-review.md) · `4e0cf03`·`432d64c`·`7ca9275`·`dae2b18`·`e18921f` | **완료(W36 일부 확인)** |

> **0.4.0 판정 결과 ([PRD-3차 §5.3](../plans/2026-11-28/PRD-3차-마무리.md#53-p3--측정--인식))**: #7 새 장면 2차가 Top-1 **85.0%(85/100)**로 80% 관문을 통과했으므로, G3c 인식 일반화 개선을 포함해 `0.4.0` 릴리스를 진행한다. 남은 관문은 Windows 마지막 확인 묶음([W36-win-final-check.md](../plans/2026-11-28/briefs/W36-win-final-check.md))뿐이다.

---

## 2. 판 번호 올리는 파일 목록 (실제 파일 · `4e0cf03` 반영 완료)

직전 릴리스 커밋 `7883f13`(`v0.3.2`)과 동일하게 **아래 3개 파일만** `0.3.2` → `0.4.0`으로 올린다. 마지막 Windows 확인(`W36`)을 0.4.0 후보판으로 돌리기 위해 **`4e0cf03`에서 이미 반영 완료**했다.

| 순서 | 파일 경로 | 바꿀 위치 / 설명 | 확인 포인트 |
|---:|---|---|---|
| 1 | `apps/screen-ink/src-tauri/tauri.conf.json` | 4행 `"version": "0.3.2"` → `"0.4.0"` | 앱 `package_info().version`, macOS `CFBundleShortVersionString`/`CFBundleVersion`, `scripts/release-mac.sh`, `scripts/release-win.ps1`, `scripts/package-msix.ps1`·`package-portable.ps1`의 단일 원본 |
| 2 | `apps/screen-ink/package.json` | 3행 `"version": "0.3.2"` → `"0.4.0"` | `@screen-ink/app` 워크스페이스 패키지 버전 |
| 3 | `package-lock.json` | 22행(`packages["apps/screen-ink"].version`) `"0.3.2"` → `"0.4.0"` | `npm ci` 정합성 유지 (`7883f13`과 동일) |

### 건드리지 않는 파일 (고치지 않는다)
- 루트 `Cargo.toml` (`workspace.package.version = "0.1.0"`) 및 `crates/*/Cargo.toml` (`version.workspace = true`)
- `packages/ink-ui/package.json`, `packages/ink-client/package.json` (`"version": "0.1.0"`)
- `bench/recog/tools/rb20-frozen/Cargo.lock` (별도 고정 도구 잠금 파일)
- MSIX 매니페스트 4자리 버전(`0.4.0.0`)은 `scripts/package-msix.ps1`가 `tauri.conf.json`에서 읽어 자동 변환하므로 수동 수정 불필요.

### 판 번호 커밋 직전 대표 검사 ([PRD-3차 §8](../plans/2026-11-28/PRD-3차-마무리.md#8-검증))

```sh
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
sh scripts/check-windows.sh
npm test
npm run check
npm run i18n:check
npm run progress -- --check
cargo run -p ink-platform-fake --bin recog-replay -- --no-csv
```

위 검사가 모두 통과하고 `W36` 결과를 반영해 [notes-0.4.0.md](notes-0.4.0.md)에서 `[W36 뒤 확정]` 표시를 정리한 뒤 최종 정리 커밋과 태그 `v0.4.0`을 만든다. (판 번호 3개 파일은 `4e0cf03`에서 이미 `0.4.0`으로 반영되어 있으므로 `git grep '"0.4.0"'` 등으로 일치 여부만 확인한다.)

```sh
git push origin feat/foundation
git tag -a v0.4.0 -m "판 0.4.0"
git push origin v0.4.0
```

---

## 3. 맥 빌드 · 초안 (`scripts/release-mac.sh`)

> **중요**: 맥 앱은 반드시 **자체 서명 고정 신원(`Shookshok Self Sign`)**으로 빌드해야 기존 `0.3.2` 사용자와 지정 요구 사항(DR)이 같아 업데이트 뒤 화면 기록·손쉬운 사용 권한이 풀리지 않는다([mac-self-sign.md](../handoff/mac-self-sign.md)).

1. **키체인 인증서·이전 DR 확인**:
   ```sh
   security find-identity -v -p codesigning
   cat target/mac-dr.txt
   ```
   - `"Shookshok Self Sign"`이 출력되어야 한다.
2. **서명 빌드 + 초안 업로드 실행**:
   - [notes-0.4.0.md](notes-0.4.0.md) §1에서 확정한 3줄 노트를 인자로 넣어 실행한다:
   ```sh
   APPLE_SIGNING_IDENTITY="Shookshok Self Sign" sh scripts/release-mac.sh \
     "<확정 노트 1>" \
     "<확정 노트 2>" \
     "<확정 노트 3>"
   ```
3. **스크립트 출력 및 산출물 3종 확인 (`target/release/upload/`)**:
   - 터미널에 `"지난 빌드와 DR이 같아요"`가 출력되었는지 확인(다르면 즉시 중단하고 원인 확인).
   - 아래 3개 파일이 `target/release/upload/`와 GitHub `v0.4.0` **초안(Draft)**에 모두 올라갔는지 확인:
     - `Shookshok_0.4.0_aarch64.app.zip`
     - `Shookshok_0.4.0_aarch64.dmg`
     - `latest-mac.json`
4. **로컬 검증**:
   ```sh
   codesign --verify --deep --strict target/release/bundle/macos/Shookshok.app
   codesign -dr - target/release/bundle/macos/Shookshok.app
   shasum -a 256 target/release/upload/Shookshok_0.4.0_aarch64.app.zip
   cat target/release/upload/latest-mac.json
   ```
   - `latest-mac.json`의 `version` = `"0.4.0"`, `notes` 길이 ≤ 3, `url` = `https://github.com/djqanrudgns12/screen-ink/releases/download/v0.4.0/Shookshok_0.4.0_aarch64.app.zip`, `sha256` 64자리 소문자 hex 일치 확인.

---

## 4. Windows 빌드 · 초안 (`scripts/release-win.ps1` · NSIS · 포터블 · CI)

### 4.1 Windows 작업 노드 빌드·산출물 생성 (`W25-release032` 절차 준용)
Windows 작업 노드에서 `origin/feat/foundation` (`v0.4.0` 커밋 이후) 기준으로 실행한다:

1. **NSIS 설치본 빌드** (`apps/screen-ink/src-tauri/tauri.conf.json`의 `targets: ["nsis"]`, `installMode: "currentUser"`):
   ```powershell
   npm.cmd run app:build
   # 산출물: target\release\bundle\nsis\Shookshok_0.4.0_x64-setup.exe
   ```
2. **포터블 ZIP 생성** (`scripts/package-portable.ps1`, `Shookshok.exe` + `Shookshok.portable` + `LICENSE`):
   ```powershell
   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package-portable.ps1 `
     -ExePath target\release\screen-ink.exe `
     -OutDir C:\agents\runs\rel-040\upload
   # 산출물: Shookshok_0.4.0_x64-portable.zip
   ```
3. **MSIX 생성 (`scripts/release-win.ps1`)**:
   - **SignPath 인증서가 아직 없을 때**: 참고/검증용 무서명 MSIX만 만든다(`-ExePath`를 재사용하면 재빌드 생략). **주의**: 무서명 상태에서 만든 `latest-win.json`과 `shookshok.appinstaller`는 공개 릴리스에 올리지 않는다(자동 업데이트가 무서명 파일로 깨지지 않도록).
     ```powershell
     powershell -NoProfile -ExecutionPolicy Bypass -File scripts/release-win.ps1 `
       -ExePath target\release\screen-ink.exe `
       -UploadDir C:\agents\runs\rel-040\msix-draft `
       -Notes "노트 1", "노트 2", "노트 3"
     ```
   - **SignPath CI 서명본을 받은 뒤**: 서명된 `shookshok_0.4.0.0_x64_direct.msix`의 SHA-256으로 `latest-win.json`과 `site/shookshok.appinstaller`를 생성·갱신한다.
4. **해시 목록(`SHA256SUMS.txt`) 작성 및 GitHub `v0.4.0` 초안에 첨부**:
   ```powershell
   Get-FileHash Shookshok_0.4.0_x64-setup.exe, Shookshok_0.4.0_x64-portable.zip -Algorithm SHA256 |
     Format-Table -AutoSize
   ```
   - 맥(또는 `gh` CLI가 있는 환경)으로 파일을 가져온 뒤 GitHub `v0.4.0` 초안에 업로드:
   ```sh
   gh release upload v0.4.0 --repo djqanrudgns12/screen-ink --clobber \
     Shookshok_0.4.0_x64-setup.exe \
     Shookshok_0.4.0_x64-portable.zip \
     SHA256SUMS.txt
   ```

### 4.2 GitHub Actions CI 경로 (`.github/workflows/release-msix.yml` · `release-mac.yml`)
- 태그 `v0.4.0`이 푸시되면 `.github/workflows/release-msix.yml`(Windows 스토어·직접 배포 MSIX와 맥 애드혹 빌드 포함, `9c9c87c`·`8950a61`에서 초록 확인, 실행 `46239975257`)이 자동 실행된다. 맥만 따로 빌드할 때는 `.github/workflows/release-mac.yml`을 수동 실행한다.
- `vars.SIGNPATH_ENABLED != 'true'`이면 SignPath 서명 단계만 건너뛰고 무서명 direct/store `.msix` 아티팩트를 생성하며 초록으로 끝난다. 이미 공개된 릴리스면 첨부 단계를 건너뛰고 성공으로 끝난다.
- 실행 상태 확인:
  ```sh
  gh run list --workflow release-msix.yml -L 5 --repo djqanrudgns12/screen-ink
  gh run view <run-id> --repo djqanrudgns12/screen-ink
  ```

---

## 5. 게시 전 확인

GitHub 릴리스 초안(`v0.4.0`)을 공개하기 전에 아래 5가지를 모두 확인한다.

1. **초안 자산 및 본문 확인**:
   ```sh
   gh release view v0.4.0 --repo djqanrudgns12/screen-ink
   ```
   - 자산 목록 확인: `Shookshok_0.4.0_aarch64.app.zip`, `Shookshok_0.4.0_aarch64.dmg`, `latest-mac.json`, `Shookshok_0.4.0_x64-setup.exe`, `Shookshok_0.4.0_x64-portable.zip`, `SHA256SUMS.txt` (무서명 `latest-win.json`은 미포함).
2. **`latest-mac.json` 내용 검증**:
   - `version` = `"0.4.0"`
   - `url` 태그가 `v0.4.0`이고 파일명이 실제 업로드된 `.app.zip`과 일치
   - `sha256`가 업로드된 `.app.zip` 해시와 정확히 일치
   - `notes`가 3줄 이하이고 사용자 말로 작성됨
3. **릴리스 본문 갱신**: [notes-0.4.0.md](notes-0.4.0.md)에서 `[W36 뒤 확정]` 표시를 정리한 최종 한·영 노트를 초안 본문에 반영.
4. **Windows 포터블 ZIP 1회 기동 확인**: 임시 폴더에 풀어 실행 → `0.4.0` 표기, `F1`·`Alt+1` 1회 확인 뒤 종료·폴더 삭제.
5. **[checklist-2.md](checklist-2.md) §10 서명 표 작성**: 기준 커밋 SHA, DR 일치 여부, `.app.zip` 및 Windows 파일 SHA-256 기록.

---

## 6. 게시 명령 (사람 최종 승인 뒤에만 실행)

> **주의**: GitHub에서 초안을 공개(`--draft=false`)하면 `releases/latest/download/latest-mac.json`이 즉시 `0.4.0`을 가리키며 기존 `0.3.2` 맥 사용자 앱이 자동 업데이트를 받는다. **반드시 사람 최종 확인·승인 뒤 실행한다.**

1. **GitHub 릴리스 공개** (웹 UI `[Publish release]` 클릭 또는 아래 명령):
   ```sh
   gh release edit v0.4.0 --repo djqanrudgns12/screen-ink \
     --draft=false --latest \
     --title "슉쇽 0.4.0" \
     --notes-file <최종-정리된-notes.md>
   ```
2. **공개 직후 엔드포인트 즉시 검증**:
   ```sh
   curl -fsSL https://github.com/djqanrudgns12/screen-ink/releases/latest/download/latest-mac.json
   curl -fsSLI https://github.com/djqanrudgns12/screen-ink/releases/download/v0.4.0/Shookshok_0.4.0_aarch64.app.zip | head -n 10
   ```
   - `HTTP/2 200`(또는 GitHub CDN 리디렉션 뒤 `200`)과 `latest-mac.json`의 `version: "0.4.0"` · `sha256` 일치 확인.
3. **(SignPath 서명 MSIX를 함께 내는 경우에만)** `site/shookshok.appinstaller`를 새 버전·서명 `.msix` URL로 갱신 커밋한 뒤 `gh-pages` 발행:
   ```sh
   git push origin "$(git subtree split --prefix site HEAD):refs/heads/gh-pages"
   curl -fsSL https://ink.ssamuniverse.com/shookshok.appinstaller
   ```

---

## 7. 게시 뒤 자동 업데이트 확인 (맥 `0.3.2 → 0.4.0`, `SCREEN_INK_UPDATE_DELAY_SECS`)

원리(`crates/tauri-plugin-screen-ink/src/update.rs` 47~63행):
- 앱 시작 후 기본 **`FIRST_DELAY = 600초(10분)`** 뒤에 첫 업데이트 확인을 돌린다.
- 시험 시 환경 변수 **`SCREEN_INK_UPDATE_DELAY_SECS`**를 지정하면(예: `5`) 지정한 초 뒤에 바로 `latest-mac.json`을 확인한다.
- 단, **`update.auto` 설정이 `true`여야** 자동 확인이 돌며, 현재 모드가 `Mode::Idle`이 아니거나 오늘 `[오늘은 그만]`(`update.snooze`)을 누른 상태면 5분(`RETRY = 300초`) 뒤로 미룬다.

### 7.1 `0.3.2 → 0.4.0` 자동 업데이트 실기 순서 (맥)
1. **사전 상태**: `/Applications/Shookshok.app`에 직전 **`0.3.2` 서명판**이 설치되어 있고, 화면 기록·손쉬운 사용 권한이 켜져 있으며 `F1`·`F2` 동작을 확인한 상태에서 앱을 완전히 종료한다.
2. **환경 변수로 5초 뒤 자동 확인 실행**:
   ```sh
   SCREEN_INK_UPDATE_DELAY_SECS=5 /Applications/Shookshok.app/Contents/MacOS/screen-ink
   ```
   *(앱 바이너리 이름 확인: `ls /Applications/Shookshok.app/Contents/MacOS/`)*
   - 또는 앱을 그냥 연 뒤 메뉴 막대 아이콘 › **설정 › 일반 › 업데이트 `[지금 확인]`**을 눌러 즉시 확인할 수도 있다.
3. **알림 섬 및 설치**:
   - 5초 뒤 화면 위 가운데에 **`0.4.0` 새 판 알림 섬**(노트 3줄·`[지금 업데이트]`)이 뜨는지 확인한다.
   - **`[지금 업데이트]`** 클릭 → SHA-256 검증 → `codesign --verify -R=<DR>` 검증 → 앱 교체 및 자동 재실행까지 확인한다.
4. **업데이트 뒤 판 번호·권한 유지 확인**:
   ```sh
   defaults read /Applications/Shookshok.app/Contents/Info.plist CFBundleShortVersionString
   # 기대 출력: 0.4.0
   ```
   - `F1`(범위 캡처·AX 요소 강조)과 `F2`(창 캡처)를 한 번씩 눌러 **화면 기록·손쉬운 사용 권한이 풀리지 않고 유지**되는지 확인한다.
   - *(참고)* 새 서명 빌드가 처음 화면을 찍을 때 macOS가 "화면 및 오디오에 직접 접근" 확인 창을 한 번 더 물으면 **[허용]**을 누른다(`M-sign` 메모).
5. **업데이트 끈 상태 통신 0 확인 (`R2-UPD-4`, 맥 첫 10분 포함)**:
   - 설정 › 일반 › 업데이트에서 **자동 업데이트 확인 끄기**(`update.auto = false`) 후 앱을 종료한다.
   - 다시 `SCREEN_INK_UPDATE_DELAY_SECS=5`로 켠 뒤 30초 이상 동안 바깥 소켓이 0건인지 확인한다:
     ```sh
     SCREEN_INK_UPDATE_DELAY_SECS=5 /Applications/Shookshok.app/Contents/MacOS/screen-ink &
     APP_PID=$!
     sleep 15
     lsof -nP -i -a -p "$APP_PID"
     ```
   - 외부 IPv4/IPv6 연결 **0건** 확인 후 종료한다.

---

## 8. 되돌리기 (Rollback)

### 8.1 게시 전(초안 단계에서 문제 발견)
- GitHub 초안 릴리스와 태그만 지우고 코드를 고쳐 다시 만든다:
  ```sh
  gh release delete v0.4.0 --repo djqanrudgns12/screen-ink --yes
  git tag -d v0.4.0
  git push origin :refs/tags/v0.4.0
  ```
- 판 번호 커밋을 되돌려야 하면 `git revert <판-번호-커밋>`을 사용한다(`--force` 푸시 금지).

### 8.2 게시 직후 치명 결함 발견 (긴급 복구)
1. **즉시 최신 판 내리기 (`releases/latest`를 `v0.3.2`로 복귀)**:
   - `v0.4.0`을 다시 초안(또는 사전 릴리스)으로 내리고 `v0.3.2`를 `latest`로 지정하면 `releases/latest/download/latest-mac.json`이 즉시 `0.3.2`를 반환하므로 추가 자동 업데이트가 멈춘다:
   ```sh
   gh release edit v0.4.0 --repo djqanrudgns12/screen-ink --draft=true
   gh release edit v0.3.2 --repo djqanrudgns12/screen-ink --latest
   curl -fsSL https://github.com/djqanrudgns12/screen-ink/releases/latest/download/latest-mac.json
   ```
   - `curl` 출력의 `version`이 **`"0.3.2"`**로 돌아왔는지 반드시 확인한다.
2. **이미 `0.4.0`으로 올라간 사용자 복구**:
   - `ink_platform_macos::updater::is_newer`는 새 판 번호가 더 클 때만 받으므로 `0.3.2`로 자동 다운그레이드되지 않는다.
   - 해결: 고친 버전 **`0.4.1`**을 빠르게 내어 자동 업데이트로 전진 복구하거나, 긴급 시 릴리스 페이지의 `Shookshok_0.3.2_aarch64.dmg`를 내려받아 `/Applications/Shookshok.app` 위에 덮어 설치하도록 안내한다(고정 DR이 같아 권한 유지).
3. **(직접 배포 MSIX `.appinstaller`도 올렸던 경우)** `site/shookshok.appinstaller`를 직전 판 내용으로 `git revert`한 뒤 `gh-pages`에 다시 푸시한다:
   ```sh
   git push origin "$(git subtree split --prefix site HEAD):refs/heads/gh-pages"
   ```
