# 슉쇽(ShookShok) Windows 이어 작업 인수인계 (2026-11-30)

> 사용자는 이제 **Windows PC에서** 이어서 작업한다. 이 맥 미니는 **맥 전용 일**(맥 빌드·자체 서명·맥 실기·맥 릴리스)에만 쓴다.
> 남은 작업별 실행 프롬프트는 [prompts/README.md](prompts/README.md)에 모여 있다. 새 세션을 열 때는 [prompts/00-start-windows-session.md](prompts/00-start-windows-session.md)부터 시작한다.

## 0. 지금 바로 (2026-11-30 08:25 갱신)

- **판**: v0.4.0 게시됨(태그 `18db228`, GitHub 최신 릴리스). 게시 뒤 맥 자동 업데이트 0.3.2 → 0.4.0 실기 통과(권한 유지). 태그 릴리스 워크플로 성공.
- **브랜치**: `feat/foundation` 끝 = 이 문서를 고친 커밋(`git log -1`). 이어 할 일은 모두 여기서 시작한다.
- **사용자가 해 둔 것(2026-11-30)**: Snipaste 끔(작업 노드에서 실행 중 0개 확인 — F1·F3·Shift+F1·Ctrl+F1을 이제 슉쇽이 쓸 수 있다. 시험 사본에서 Ctrl+Alt+F1로 바꾸던 관례는 Snipaste를 다시 켤 때만), `git pull`, `gh` 로그인, Antigravity 연결.
  - 참고: 원격 작업 노드(`ssh win`)의 `C:\dev\screen-ink` 로컬 `feat/foundation`은 08:24에 아직 원격보다 192커밋 뒤였다 — 다른 PC에서 pull했다면 그 노드에서도 `git -C C:\dev\screen-ink pull`(작업 노드 일감은 원격 기준으로 worktree를 만들어 영향은 없다).
- **아직 도는 일감 1개**: Codex X13 — 맥 경미 결함 N1(배경화면 때문에 어두워진 메뉴 막대를 밝다고 판정 → 평상 아이콘 먹색 원이 묻힘)·N2(업데이트 캐시 `update-<판>/`가 판마다 약 19 MB씩 쌓임) 고침, 브랜치 `r3/x13`(다음 판 0.4.1용). 맥 세션이 합치지 못했으면 Windows에서: `git fetch origin && git log --oneline origin/feat/foundation..origin/r3/x13` → diff 확인 → `git cherry-pick` → `cargo test -p tauri-plugin-screen-ink -- --test-threads=1`·`sh scripts/check-windows.sh`(맥 크레이트 시험은 맥에서) → 푸시 → `git push origin --delete r3/x13`.
- **새 세션 시작**: [prompts/00-start-windows-session.md](prompts/00-start-windows-session.md)의 `text` 블록을 그대로 붙여 넣는다. 남은 일별 프롬프트는 [prompts/README.md](prompts/README.md), 남은 23개 항목의 경계 표는 [human-checklist.md 부록](../plans/2026-11-28/human-checklist.md).
- **Windows 환경 실측**: [windows-env-check.md](windows-env-check.md)(도구·빌드 검사 통과).
- **다음 판(0.4.1) 후보**: X13 고침, [14-followups.md](prompts/14-followups.md)의 관찰 항목. 내는 순서는 [13-next-release.md](prompts/13-next-release.md)(맥 빌드·서명·맥 초안은 맥에서).

---

## 1. 지금 상태 한 화면

| 항목 | 현재 값 (근거 기준) |
|---|---|
| 최신 공개 판 | **`v0.4.0`** (게시 2026-11-30 07:46 KST / `2026-11-29T22:46:04Z`, 태그 대상 `18db228`, GitHub Releases 최신 판) |
| 기준 브랜치 | `feat/foundation` 끝 커밋 **`e2fe026`** (`0.4.0 게시 기록: 진척 3-REL-040 끝냄, PRD 진행 기록 갱신`) |
| 전체 진척 | **95.5%** (총 71.4일: 완료 115 · 확인 남음 17 · 진행 중 3 · 안 함 2) — [docs/progress/README.md](../progress/README.md) |
| 플랫폼별 진척 | 공통 **98.4%** · Windows **87.2%** · 맥 **97.0%** |
| 3차 마무리 진척 | **93.0%** (1·2단계 100.0% · 3단계 92.9% · 4단계 96.4% · 5단계 사람 몫 78.8%) |
| 남은 일 요약 | `progress.json` 기준 미완료 **22개** + `D11` SignPath 신청 제출(준비 완료) + 맥 `9683203` 트레이 실화면 확인(맥 잠금으로 미실행). [human-checklist.md](../plans/2026-11-28/human-checklist.md) 부록 23개 중 `3-REL-040`은 게시 완료 |
| CI 상태 | `ci` (`feat/foundation`, `e2fe026`) **성공**(`46319679485`) · `release-msix` (태그 `v0.4.0`, `18db228`) **성공**(`46319604649`, SignPath 미활성으로 무서명 MSIX 2종 + 맥 애드혹 빌드 통과) |

### GitHub `v0.4.0` 게시된 파일 5종

주소: `https://github.com/djqanrudgns12/screen-ink/releases/tag/v0.4.0`

| 파일 | 크기(바이트) | SHA-256 | 용도·비고 |
|---|---:|---|---|
| `Shookshok_0.4.0_x64-setup.exe` | 5,306,293 | `3a96a1d111415c9910189ff5c799392b437d40b4049048d10a282a011f1f9183` | Windows NSIS 현재 사용자 설치본(무서명) |
| `Shookshok_0.4.0_x64-portable.zip` | 6,785,105 | `929e60b8b596a0b9d537603b40fbc3557037c7b6a3b4e1ff4888d169d9119abb` | Windows 포터블 ZIP(무서명) |
| `Shookshok_0.4.0_aarch64.dmg` | 8,560,355 | `4005aacb07d36bef335cd22236bb7e874916cdb71cbe3964840ae42b08f6ed2a` | macOS Apple Silicon DMG(자체 서명) |
| `Shookshok_0.4.0_aarch64.app.zip` | 7,122,629 | `868c40e74d7a3a1c88b43fbdc40873fc327c7322a82c3aff00d4ba12266c8016` | macOS 자동 업데이트용 ZIP |
| `latest-mac.json` | 482 | `8cfbfcc20dc221526859705432f4318917e2d5d1d3b874f6a7bec6abef93ef46` | 맥 자동 업데이트 피드 목록 |

---

## 2. 무엇을 어디서 하나

| 작업 영역 | 어디서 하나 | 구체 내용 및 이유 |
|---|---|---|
| **Windows·공통 개발·시험·패키징** | **Windows PC** | Rust/Svelte 공통 코드 및 Windows 어댑터 개발, `cargo test`·`npm.cmd test`, NSIS·포터블·MSIX 포장, 릴리스 Windows 산출물 생성 |
| **외부 신청·스토어·서명 MSIX 실기** | **Windows PC** (+ 학교 PC) | SignPath Foundation 신청·GitHub Secrets/Variables 등록(`D11`), Microsoft Partner Center 신분증 인증(`찰떡쌤`)·WACK·스토어 제출·`winget`(`D1`·`D5`·`D6`), 서명 MSIX 설치·`StartupTask`·`.appinstaller`·자동 재시작 실기(`D8`·`D3`·`D9`·`D10`) |
| **Windows 사람 실기·현장 측정** | **Windows PC** (+ 학교 PC) | 배율 125%·150%(`3b-dpi`), 관리자 권한 작업 관리자·UAC(`3f-win-cases` RB-13·`2.6`), PowerToys·주요 앱 창 고정(`6.5.1`), 실제 `Win+L` 잠금·절전·모니터 분리(`2.6`·`6.3`·`6.5`), 접근성 동작/투명도 줄이기·고대비(`7.7` S13), Windows 실제 마이크 녹음(`6.5`), 학교 PC 표준 사용자 벤치·학교망·전자칠판 펜 지연(`7.1`·`4.2`), 16 px 아이콘 3명 눈 검사(`0.4c`) |
| **후속 개발** | **Windows PC** | `R2-CAP` 가린 둥근 그림 남은 변 검토, 관찰 항목(창 녹화 크기 변경 정렬 등) 개선 |
| **맥 빌드·자체 서명·맥 릴리스** | **맥 미니 (맥 전용)** | 코드 서명 인증서 **`"Shookshok Self Sign"`**이 맥 키체인에 있고, 지정 요구 사항(DR: `identifier "com.ssamuniverse.shookshok" and certificate leaf = H"1e4c5a0532cb54f46c4e7a22ea42e2d5c1226665"`)이 이전 판과 같아야 기존 사용자의 화면 기록·손쉬운 사용 권한이 유지됨([mac-self-sign.md](mac-self-sign.md)). `scripts/mac-build-dmg.sh`, `scripts/release-mac.sh`는 맥에서만 실행 |
| **맥 실기 잔여** | **맥 미니 (맥 전용)** | `7.5`(0.3.2 맥에서 0.4.0 앱 안 자동 업데이트 흐름), 최종 맥 빌드 `9683203` 트레이 아이콘 실화면 확인, `M5`(알림 배너 거르기), `M11`(맥 잠금·잠자기·모니터 분리·지역 시각), `M15`(맥 녹화 마이크·입 모양 싱크·잠금/잠자기), `7.7` S13 맥 접근성 확인 |
| **맥에서 Windows 컴파일 확인** | **맥 미니 (선택)** | 링크 없이 Windows 대상 문법·clippy만 확인할 때 `sh scripts/check-windows.sh` 사용 |

---

## 3. Windows 개발 환경

> 실측 결과(2026-11-30 08:08, Codex X12): [windows-env-check.md](windows-env-check.md) — Node 24.14.1·Rust 1.94.1·MSVC·Windows SDK·WebView2·NSIS·MakeAppx·SignTool 있음, `npm.cmd ci`·`cargo check -p tauri-plugin-screen-ink` 통과. **처음 할 일**: `C:\dev\screen-ink`가 원격보다 192커밋 뒤라 `git pull`, `gh auth login` 다시, Antigravity를 Windows에서 쓰려면 설치(`agy` 없음).

### 3.1 저장소 위치 · 셸 · 주의사항

- **저장소 위치 예**: `C:\dev\screen-ink` (기존 원격 작업 노드 기준. worktree를 쓸 때는 `C:\dev\wt\<작업>`).
- **공유 빌드 캐시**: 작업 PC에 `CARGO_TARGET_DIR=C:\dev\target`이 이미 잡혀 있다면 그대로 두고 **임의로 바꾸지 않는다**([windows-remote-setup.md](windows-remote-setup.md) §1·§5).
- **기본 셸(Windows PowerShell 5.1) 주의**:
  - PowerShell 5.1은 BOM 없는 UTF-8 `.ps1` 파일을 CP949로 읽어 한글이 깨진다. 한글이 들어간 `.ps1` 스크립트는 **UTF-8 BOM**으로 저장한다.
  - PowerShell에서 `npm` 대신 **`npm.cmd`**를 쓴다(`npm.ps1`이 `--` 구분자를 소비해 Tauri 인자가 잘못 전달되는 문제 방지 — `scripts/release-win.ps1` 27행).

### 3.2 필요한 도구

기준: [WINDOWS-SETUP.md](../WINDOWS-SETUP.md), [windows-remote-setup.md](windows-remote-setup.md) §2.

- **Git** (`2.53+`)
- **Node.js** (`>=22`, 작업 PC `24.14`)
- **Rust MSVC** (`rustup default stable-msvc`, 작업 PC `1.94.1 MSVC`)
- **Visual Studio 2022 Build Tools** ("C++를 사용한 데스크톱 개발" 워크로드)
- **WebView2 런타임** (Windows 11 기본 포함)
- **Windows SDK** (`10.0.26100+` — MSIX 포장 `makeappx.exe`, 서명 검증 `signtool.exe`, 인증 시험 **WACK**)
- **GitHub CLI (`gh`)** — 릴리스 업로드·CI 조회용. 참고: 기존 원격 작업 PC는 `gh` 로그인이 만료돼 있었으므로([windows-remote-setup.md](windows-remote-setup.md) §1), Windows에서 직접 푸시·릴리스하려면 `gh auth login`과 Git 자격 증명을 확인한다.

### 3.3 빌드 · 시험 · 포터블 · 설치본 · 릴리스 명령

아래 명령은 저장소 [package.json](../../package.json)과 `scripts/`·브리프에서 실제로 쓴 명령이다.

```powershell
# 1. 의존성 설치
npm.cmd ci

# 2. 전체 검사 (코드 바꾼 뒤·커밋 직전)
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
npm.cmd test
npm.cmd run check
npm.cmd run i18n:check
npm.cmd run progress -- --check
cargo run -p ink-platform-fake --bin recog-replay -- --no-csv
# 새 장면(hold-out) 재생: --holdout (1차) / --holdout-dir <경로> (2차 등)

# 3. 개발 실행 / UI 단독 미리보기
npm.cmd run app:dev
npm.cmd run ui:dev

# 4. 릴리스 빌드
# NSIS 현재 사용자 설치본 포함 (산출물: target\release\bundle\nsis\Shookshok_<버전>_x64-setup.exe)
npm.cmd run app:build
# 실행 파일만 (포터블·시험 사본용)
npm.cmd run app:build -- --no-bundle
# PowerShell 5.1에서 위 --가 소비되면 아래 배열 전달 사용:
& npm.cmd @('run', 'tauri', '-w', '@screen-ink/app', '--', 'build', '--no-bundle')

# 5. 포터블 ZIP 포장 (Shookshok.exe + 0바이트 Shookshok.portable + LICENSE)
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package-portable.ps1 `
  -ExePath target\release\screen-ink.exe `
  -OutDir <출력폴더>

# 6. MSIX 포장 (무서명 검증 포함)
npm.cmd run msix:store
npm.cmd run msix:direct
# 채널·게시자·패키지명 지정 시:
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package-msix.ps1 `
  -Channel store -OutDir <출력폴더> -PackageName "<예약 Identity>" -Publisher "CN=<발급값>" -Verify

# 7. 직접 배포 MSIX + latest-win.json + shookshok.appinstaller 초안 생성
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/release-win.ps1 `
  -ExePath target\release\screen-ink.exe `
  -UploadDir <출력폴더> `
  -Notes "노트 1", "노트 2", "노트 3"
# 주의: SignPath 인증서 서명 전에는 무서명 latest-win.json·shookshok.appinstaller를 공개 릴리스에 올리지 않는다.
```

### 3.4 Snipaste 충돌과 시험 사본 `Ctrl+Alt+F1` 관례

- 작업 PC에 Snipaste가 켜져 있으면 기본 단축키 **`F1`·`F3`**(및 `Shift+F1`·`Ctrl+F1`) 전역 등록이 충돌한다.
- Snipaste나 사용자 설치본 설정을 건드리지 말고, **시험용 포터블 사본의 설정에서만** `영역 찍기`를 **`Ctrl+Alt+F1`**, `녹화`를 **`Ctrl+Alt+F3`**으로 바꿔 시험한다(W36~W47 공통 관례).

### 3.5 포터블 시험 사본 만드는 법

1. `scripts/package-portable.ps1`로 만든 ZIP을 별도 시험 폴더(예: `C:\dev\test-app\`)에 푼다. 또는 `target\release\screen-ink.exe`를 시험 폴더에 `Shookshok.exe`로 복사하고 같은 폴더에 0바이트 빈 파일 **`Shookshok.portable`**을 만든다.
2. 이렇게 분리하는 이유:
   - 실행 파일 옆 `Shookshok.portable`이 있으면 `%APPDATA%\Shookshok` 대신 같은 폴더의 `data\settings.json`과 `data\logs\Shookshok.log`만 써서 기존 설치본 설정을 건드리지 않는다.
   - 공유 `CARGO_TARGET_DIR` 안의 `screen-ink.exe`는 다음 빌드 때 덮어써지므로, 실행·측정은 반드시 복사한 사본으로 수행한다.

### 3.6 시험용 환경 변수

코드(`crates/`, `apps/`)에서 실제로 읽는 `SCREEN_INK_*` 변수 목록이다.

| 환경 변수 | 용도 | 주의사항 |
|---|---|---|
| `SCREEN_INK_QA_CAPTURABLE=1` | 섬·팝오버·확대 HUD·녹화 꺾쇠를 캡처 제외(`WDA_EXCLUDEFROMCAPTURE` / `kCGWindowSharingNone`)에서 뺌 | 겉모습 스크린숏 실측 전용. **시험 후 반드시 삭제**(`Remove-Item Env:SCREEN_INK_QA_CAPTURABLE -ErrorAction SilentlyContinue`) |
| `SCREEN_INK_UPDATE_DELAY_SECS=<초>` | 앱 시작 후 자동 업데이트 첫 확인 대기(기본 600초)를 단축(예: `5`) | `update.auto = true`일 때만 동작 |
| `SCREEN_INK_LOG=debug` | 우리 크레이트 로그만 `Debug` 수준으로 올려 강조 사슬·V 엔진 시간 등 기록 | 일반 실행은 `Info` |
| `SCREEN_INK_CASE_DIR=<폴더>` | F1 범위 확정 시 인식 시험 사례(`<id>.json` + 모니터별 PNG) 저장 | 개인정보 없는 시험 창에서만 사용 |
| `SCREEN_INK_TRAY_DUMP_DIR=<폴더>` | `cargo test -p tauri-plugin-screen-ink tray_art::tests::트레이_아이콘_png_내보내기 -- --ignored` 실행 시 32·24·20·16 px PNG 내보내기 | — |
| `SCREEN_INK_ZOOM_SHARE=1` | *(맥 전용)* 확대 화면 자체를 스크린숏에 포함 | 배율·이중 비침 확인 전용 |
| `SCREEN_INK_E2E_OLD_APP` · `SCREEN_INK_E2E_NEW_ZIP` | *(맥 전용)* `updater.rs`의 `실제_바꿔_끼우기_확인` ignored 시험용 옛 `.app`·새 `.app.zip` 경로 | — |

---

## 4. 작업 규칙 요약

- **언어**: 모든 대화·문서·커밋 메시지는 **한국어**로 쓴다(코드 식별자·명령·파일 경로만 원문).
- **커밋·푸시**: 의미 있는 단위가 끝나고 바뀐 범위 검사가 통과하면 바로 커밋·푸시한다(`git add <고친 파일>`만, 남의 미커밋 변경 섞지 않음, `--force`·`--no-verify` 금지).
  - 진척 항목을 갱신할 때는 `docs/progress/progress.json`을 고친 뒤 `npm.cmd run progress`로 `docs/progress/README.md`를 재생성하고 `npm.cmd run progress -- --check`를 통과시킨다.
- **비밀값**: Bitwarden이 유일한 원본이다(`~/Desktop/Architecture/mac-secrets/` · `secrets-bitwarden` 규칙). `.env` 파일·API 토큰·인증서 암호·`.p12` 개인 키를 화면·대화·저장소·커밋에 절대 남기지 않는다.
- **권한·안전 경계**:
  - **사람 직접 수행·승인 필수**: 외부 게시(`Publish release`, Microsoft Store 제출, SignPath 신청), 결제, 데이터 영구 삭제, OS 시스템 설정 변경(배율 125%/150%·접근성 효과·알림 허용), 인증서·MSIX 설치, UAC 관리자 승격.
  - **개인정보 0**: 화면 확인·스크린숏·사례 뜨기는 우리가 만든 시험 HTML(`bench/recog/pages/`)이나 빈 메모장만 띄우고, 판정 뒤 임시 스크린숏·MP4는 지운다. 로그에 창 제목·파일 이름·사용자명이 남지 않는 원칙(`R-LOG-1`)을 유지한다.

---

## 5. 남은 일 표

> 참고: [human-checklist.md](../plans/2026-11-28/human-checklist.md) 부록의 23개 중 `3-REL-040`(0.4.0 게시)은 2026-11-30에 완료되었다. 아래 표는 `progress.json` 미완료 **22개** + `D11` 신청 제출 + 맥 `9683203` 트레이 실화면 확인 + 다음 판/후속 개발 프롬프트까지 묶어 정리한 것이다.

| 진척 id | 할 일 | 어디서 | 경계 (사람 필요 이유) | 쓸 프롬프트 파일 |
|---|---|---|---|---|
| — | Windows 새 세션 시작·현재 상태 파악 | Windows PC | — | [prompts/00-start-windows-session.md](prompts/00-start-windows-session.md) |
| `D11` *(준비 완료)* | SignPath Foundation 신청 제출 · GitHub 2FA · Secrets/Variables 등록 | Windows(웹) | 외부 심사·GitHub 2FA·API 토큰·서명 인증서 | [prompts/01-signpath-submit.md](prompts/01-signpath-submit.md) |
| `D1`·`D5`·`D6` | Partner Center 신분증·셀카 인증(`찰떡쌤`) · WACK 통과 · 스토어 인증 제출 · `winget` 설치 확인 | Windows (+ 학교 PC) | 계정·신분증·외부 심사 | [prompts/02-store-submit.md](prompts/02-store-submit.md) |
| `D8`·`D3`·`D9`·`D10` | 서명 MSIX 다른 PC 설치·SmartScreen · `StartupTask` · `.appinstaller` 업그레이드 · 업데이트 섬·자동 재시작 | Windows(다른 PC 포함) | SignPath 승인 뒤 **순서 엄수**(`D11`→`D8`→`D3`→`D9`→`D10`) | [prompts/03-signed-msix-tests.md](prompts/03-signed-msix-tests.md) |
| `3b-dpi` | 디스플레이 배율 125%·150% 전환 후 `F1` 강조·캡처 오차 확인 → 원복 | Windows | 시스템 설정 변경(사용자 허락) | [prompts/04-dpi-125-150.md](prompts/04-dpi-125-150.md) |
| `3f-win-cases`(RB-13) · `2.6`(S13 UAC) | 관리자 권한 작업 관리자 위 `F1`·사례 확인, UAC 보안 데스크톱 위 단축키 무시 확인 | Windows | UAC 관리자 승격 승인 | [prompts/05-admin-uac.md](prompts/05-admin-uac.md) |
| `6.5.1` | PowerToys 항상 위 충돌 · 5개 주요 앱 고정/풀기 · 관리자 창 고정 제한 안내 | Windows | PowerToys 설치 허락·UAC 승인 | [prompts/06-powertoys-pin.md](prompts/06-powertoys-pin.md) |
| `2.6`·`6.3`·`6.5`(자동 중지·복구) | 실제 `Win+L` 잠금·절전·외부 모니터 케이블 분리·강제 종료 후 미완성 녹화 복구 | Windows | 잠금 해제 비밀번호·물리 케이블 조작 | [prompts/07-lock-sleep-monitor.md](prompts/07-lock-sleep-monitor.md) |
| `7.7`(S13) | 동작 줄이기·투명도 줄이기·Windows 고대비(`forced-colors`) 확인 → 원복 | Windows (+ 맥) | OS 접근성 설정 변경 | [prompts/08-accessibility-s13.md](prompts/08-accessibility-s13.md) |
| `7.1`·`4.2` | 학교 PC 표준 사용자 포터블 벤치 M1~M10·학교망(S14) · 전자칠판 실제 펜 지연 G5(240 fps) | 학교 PC(Windows) | 현장 기기·학교망 환경 | [prompts/09-school-pc-bench.md](prompts/09-school-pc-bench.md) |
| `6.5`(마이크) · `M15`(소리 싱크) | Windows WASAPI 실제 마이크 녹음 · 맥 녹화 소리·화면 입 모양 싱크 확인 | Windows / 맥 | 실제 마이크 주변 소리 녹음(사생활) | [prompts/10-mic-sync.md](prompts/10-mic-sync.md) |
| `0.4c` | 앱 아이콘·트레이 4상태(라이트·다크·녹화·꺼짐) 16 px 3명 눈 검사 | Windows/맥(사람 3명) | 사람의 지각 판정 | [prompts/11-icon-eye-check.md](prompts/11-icon-eye-check.md) |
| `M5`·`M11`·`M15`·`7.5`(맥 업데이트)·`9683203` 트레이 | 맥 알림 배너 거르기, 맥 잠금/잠자기/모니터 분리·지역 시각, 0.3.2→0.4.0 앱 안 업데이트, 트레이 실화면, 맥 빌드·릴리스 | **맥 전용** | 맥 잠금 해제·알림 권한·자체 서명 인증서 | [prompts/12-mac-only.md](prompts/12-mac-only.md) |
| 다음 판 릴리스 | `0.4.1` / `0.5.0` 빌드·초안·게시·자동 업데이트 검증 절차 | Windows + 맥 | 사람 최종 승인 후 게시 | [prompts/13-next-release.md](prompts/13-next-release.md) |
| `R2-CAP` · 후속 개발 | 앞 창에 가린 둥근 그림 남은 변 · 관찰 항목 개선 | Windows(공통 코드) | 제품 결정(`R2-CAP-2` 가림 계약과 충돌) | [prompts/14-followups.md](prompts/14-followups.md) |

---

## 6. 문서 지도 요약

전체 문서는 [docs/README.md](../README.md)에 정리되어 있다. Windows에서 가장 자주 열 기준 문서는 아래 7개다.

| 문서 | 용도 |
|---|---|
| [docs/progress/README.md](../progress/README.md) | 전체 진척률(95.5%)·남은 항목 표 (`progress.json`에서 자동 생성) |
| [docs/plans/2026-11-28/human-checklist.md](../plans/2026-11-28/human-checklist.md) | 사람 몫 29줄 따라 하기 절차서 및 부록 표 |
| [docs/plans/2026-11-28/PRD-3차-마무리.md](../plans/2026-11-28/PRD-3차-마무리.md) | 3차 목표치·단계별 관문·결정 기록·진행 기록 |
| [docs/release/notes-0.4.0.md](../release/notes-0.4.0.md) | 0.4.0 한·영 릴리스 노트, 업데이트 섬 3줄, 알려진 한계 |
| [docs/release/runbook-0.4.0.md](../release/runbook-0.4.0.md) | 릴리스 절차서(관문 표·판 번호 3파일·맥/Windows 빌드·게시·롤백) |
| [docs/release/checklist-2.md](../release/checklist-2.md) | 릴리스 품질·통신 0·로그 카나리아·MSIX/NSIS 점검표 |
| [docs/plans/2026-11-28/briefs/README.md](../plans/2026-11-28/briefs/README.md) | 3차 브리프(`W20~W47`·`X1~X10`·`G1~G5`·`MQA`) 상태·커밋·결과 문서 표 |

---

## 7. 알려진 한계 · 관찰

| 항목 | 내용 요약 | 근거 문서 |
|---|---|---|
| **`R2-CAP` 가린 둥근 그림 남은 변 어긋남** | 앞 창이 둥근 그림 오른쪽(1차 5/8점) 또는 왼쪽(2차 6/9점)을 덮을 때 가림 선 안쪽은 침범하지 않지만 남은 변이 어긋남. 가림 계약(`R2-CAP-2`)을 깨지 않고 고치기 어려워 `0.4.0`의 알려진 한계로 보류 | [notes-0.4.0.md](../release/notes-0.4.0.md) §4 · [2026-11-28-holdout.md](../benchmark/2026-11-28-holdout.md) · [2026-11-29-holdout2.md](../benchmark/2026-11-29-holdout2.md) |
| **창 녹화 중 창 크기 바꾸면 영상 크기 고정** | 녹화 시작 해상도(예: 1800×1200)로 영상과 녹화 섬 크기 표기가 고정되며, 창 크기를 바꾸면 내용이 폭에 맞춰 위에 붙고 아래는 검은 띠가 생김(가운데 정렬 아님) | [mac-visuals.md](../qa/2026-11-29/mac-visuals.md) (창 녹화 관찰) |
| **칩 붙은 결과 섬 단추 키 표기 없음** | 단색 범위 복사 시 HEX 추천 칩이 붙으면 `[저장]`·`[그리기로]` 단추의 키캡 표기를 생략함(칩 없는 다색 범위는 키 표기 표시, 디자인 결정 #4) | [mac-visuals.md](../qa/2026-11-29/mac-visuals.md) · [progress/README.md](../progress/README.md) `3e-chip` |
| **Snipaste 실행 중 `Shift+F1`·`Ctrl+F1` 점유** | 시험 사본에서 `F1`·`F3`만 `Ctrl+Alt+F1`·`Ctrl+Alt+F3`으로 바꿔도 `Shift+F1`·`Ctrl+F1` 2개가 이미 등록돼 트레이에 '키 2개 겹침' 표시(점유 앱 미확인) | [win-visuals.md](../qa/2026-11-29/win-visuals.md) (W42·W43·W46) |
| **4K 판서 펜 지연 최대 209.2 ms 1회** | 작업 PC 대리 측정(마우스 주입 224획, 2,909표본)에서 p95 8.3 ms(FHD 8.2 ms)로 G5 기준(50 ms) 안이나 4K에서 최대 209.2 ms 1회 관측(요약 로그만 남아 개별 원인 미확인; 학교 PC 전자칠판 실측 필요) | [2026-11-29-windows-pen-latency.md](../benchmark/2026-11-29-windows-pen-latency.md) |
| **Windows 잠금→풀림 직후 판서 복원 첫 화면** | 메시지 주입 시험에서 잠금→풀림 뒤 `Alt+Shift+1` 첫 화면 캡처에서 획 그리기 지연 관찰(데이터 유실 0, 포인터 이동·내보내기 뒤 정상 확인) | [win-sysevents-sim.md](../qa/2026-11-29/win-sysevents-sim.md) |
| **Snipaste 대조 383점 완료·목록 행 자료 한계** | W39·W44 보충까지 합쳐 383점 전부 대조(슉쇽 94.3% vs Snipaste 56.4%). 단, Win32 목록 첫 행 1점은 보이는 폭(~400 px)보다 긴 정답(720 px) 자료 한계로 미적중 | [2026-11-28-snipaste.md](../benchmark/2026-11-28-snipaste.md) · [notes-0.4.0.md](../release/notes-0.4.0.md) §4 |
| **서명 전 경고 (Windows 무서명 · macOS 자체 서명)** | Windows 설치본·포터블 ZIP은 SignPath 신청 전이라 SmartScreen 경고가 뜰 수 있음. macOS는 미공증 자체 서명이라 첫 실행 시 `그래도 열기` 1회 필요 | [notes-0.4.0.md](../release/notes-0.4.0.md) §4 · [mac-self-sign.md](mac-self-sign.md) |

---

## 8. 다음 판 내는 순서 요약

자세한 명령과 검증 항목은 [runbook-0.4.0.md](../release/runbook-0.4.0.md), [checklist-2.md](../release/checklist-2.md), [prompts/13-next-release.md](prompts/13-next-release.md)를 따른다.

1. **판 번호 3개 파일만 갱신**: `apps/screen-ink/src-tauri/tauri.conf.json`, `apps/screen-ink/package.json`, `package-lock.json` (`Cargo.toml`·`packages/*`는 고치지 않음).
2. **대표 검사 1회 통과**: `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `npm.cmd test`, `npm.cmd run check`, `npm.cmd run i18n:check`, `npm.cmd run progress -- --check`, `cargo run -p ink-platform-fake --bin recog-replay -- --no-csv` (맥에서는 `sh scripts/check-windows.sh` 포함).
3. **릴리스 노트 확정 · 태그 푸시**: 노트 한·영 작성 후 커밋 → `git tag -a vX.Y.Z -m "판 X.Y.Z"` → `git push origin feat/foundation` 및 `git push origin vX.Y.Z` (`.github/workflows/release-msix.yml` 자동 실행 확인).
4. **Windows 산출물 빌드 · 초안 첨부**: NSIS(`npm.cmd run app:build`), 포터블 ZIP(`scripts/package-portable.ps1`), `SHA256SUMS.txt`를 초안에 업로드. SignPath 승인 뒤에는 서명된 `.msix` 기준으로 `latest-win.json`과 `site/shookshok.appinstaller`(`gh-pages`)도 갱신.
5. **맥에서 자체 서명 빌드 · 초안 업로드**: 맥 미니에서 `APPLE_SIGNING_IDENTITY="Shookshok Self Sign" sh scripts/release-mac.sh "<노트1>" "<노트2>" "<노트3>"` 실행 → `"지난 빌드와 DR이 같아요"` 확인, `.app.zip`·`.dmg`·`latest-mac.json` 초안 확인.
6. **사람 승인 뒤 게시 · 즉시 검증**: 사람이 GitHub `[Publish release]`(또는 `gh release edit --draft=false --latest`) 클릭 → 공개 직후 `latest-mac.json` HTTP 200·해시 일치 및 맥 앱 안 자동 업데이트 확인(치명 결함 시 직전 태그를 `--latest`로 돌려 긴급 복구).
