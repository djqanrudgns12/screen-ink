# 슉쇽(ShookShok) 릴리스 점검표 2차판 (`R2-REL-1`)

- **대상 판**: 2차 고도화 이후 `0.2.0`~`0.4.0` macOS · Windows 공통 릴리스 기준
- **현행화 기준**: 2026-11-29 (`origin/feat/foundation` `e3f14f3`, 직전 공개 판 `v0.3.2` `7883f13`) — **0.4.0 릴리스 준비 및 `7.5` 정리**
- **통합 원본**:
  - 1차 릴리스 체크리스트 및 완료 정의: [docs/prd/07-plan.md](../prd/07-plan.md) §4(7.5)·§6, [docs/plans/2026-11-26/G-stabilize.md](../plans/2026-11-26/G-stabilize.md) §2.2
  - 3차 마무리 계획 및 사람 몫 절차서: [PRD-3차-마무리.md](../plans/2026-11-28/PRD-3차-마무리.md), [human-checklist.md](../plans/2026-11-28/human-checklist.md)
  - 0.4.0 릴리스 문서: [notes-0.4.0.md](notes-0.4.0.md), [runbook-0.4.0.md](runbook-0.4.0.md)
  - macOS 서명·권한·업데이트: [docs/handoff/mac-self-sign.md](../handoff/mac-self-sign.md), [docs/plans/2026-11-26/I-mac.md](../plans/2026-11-26/I-mac.md), `scripts/release-mac.sh`, `crates/ink-platform-macos/src/updater.rs`
  - Windows MSIX·배포: [docs/plans/2026-11-26/H-distribution.md](../plans/2026-11-26/H-distribution.md), [docs/store/msix-packaging.md](../store/msix-packaging.md)
  - 2차 고도화 PRD: [docs/plans/2026-11-27/PRD-2차-고도화.md](../plans/2026-11-27/PRD-2차-고도화.md) §4·§6·§7·§8
- **상태 표기**: `[x]` **통과**(근거 확인 완료) · `[ ]` **남음**(0.4.0 전 에이전트/CI/판 번호 작업으로 닫을 줄) · `[ ]` **사람 몫**(사람 실기·외부 승인 필요 → [human-checklist.md](../plans/2026-11-28/human-checklist.md)).
- **원칙**: 자동 검사 항목은 명령 출력으로 증거를 남기고, 사람 실기·게시 항목은 확인자와 날짜를 §10 서명 표에 기록한다. **남음** 줄이 해소되지 않으면 0.4.0을 공개하지 않는다(초안 유지). 사람 몫 중 서명·스토어·학교 PC처럼 외부 대기가 있는 항목은 무서명/포터블/맥 자체 서명 배포와 분리해 관리한다([PRD-3차-마무리.md](../plans/2026-11-28/PRD-3차-마무리.md) §9).

---

## 1. 공통 코드·품질·버전 관문 (1차 + 2차 + 3차 통합)

### 1.1 버전·메타데이터 일치
- [ ] **남음 (0.4.0 판 번호 올릴 때)**: `apps/screen-ink/src-tauri/tauri.conf.json`의 `version`을 릴리스 판(`0.4.0`)으로 올렸는지 확인 (macOS 자동 업데이터가 `package_info().version`과 `latest-mac.json`을 비교; `apps/screen-ink/package.json`·`package-lock.json` 동시 갱신). — 직전 `0.3.2`는 `7883f13`에서 3파일 일치 확인.
- [x] **통과 (`MSIX` 4자리 변환 확인)**: 루트 `Cargo.toml`의 `workspace.package.version`(`0.1.0`)과 별개로 Windows MSIX 4자리 버전(`X.Y.Z.0`)은 `scripts/package-msix.ps1`·`scripts/release-win.ps1`가 `tauri.conf.json`의 `version`을 읽어 생성한다(`4ce8bf1` · [msix-packaging.md](../store/msix-packaging.md)).
- [ ] **남음 (0.4.0 태그 푸시 시)**: `git status`에 미커밋 변경·임시 파일·비밀값이 없고, 릴리스 기준 태그(`v0.4.0`) 커밋이 원격에 푸시되었는지 확인. (`v0.3.2`는 `7883f13`·`dc94e64`에서 확인.)

### 1.2 자동 시험·정적 검사
- [ ] **남음 (0.4.0 커밋 직전 대표 검사 1회)**: Rust 전체 시험·린트 통과:
  ```bash
  cargo test --workspace
  cargo clippy --workspace --all-targets -- -D warnings
  ```
  - 직전 근거: `0.3.2` P2 관문(`dc94e64`)에서 Rust 426 · `clippy` 경고 0 통과, 이후 `8915561`·`34dcb82`·`f8edf42`에서도 부분 크레이트 및 Windows 교차 검사(`sh scripts/check-windows.sh`) 통과. 0.4.0 직전 한 번 다시 확인한다.
- [ ] **남음 (0.4.0 커밋 직전 대표 검사 1회)**: 프런트엔드 단위 시험·타입 검사·카탈로그 정합성 통과:
  ```bash
  npm test
  npm run check
  npm run i18n:check
  npm run progress -- --check
  ```
  - 직전 근거: `0.3.2` P2 관문(`dc94e64`)에서 화면 시험 293 · `svelte-check` 경고 0 통과, `ffcdd7b`에서 `trayMenu.test.js` 12/12 통과.
- [ ] **남음 (`7.3` · G3c/W32 진행 중)**: 인식 회귀 기준선(`bench/recog/cases/baseline.json`) 하락 0건 및 새 장면 2차(`3-HOLDOUT`) 확인 (`recog-replay` / CI 통과).
  - 현재 근거: 287점 재생 Top-1 **261/287(90.9%)**, Top-3 **269/287(93.7%)**, G3 **61/64(95.3%)**, 합성 16/16 통과(`e9b2d50`·[2026-11-28-recog-replay.md](../benchmark/2026-11-28-recog-replay.md)). 새 장면 1차(`f8edf42`·`d226216`) 96점은 Top-1 **78.1%(75/96)**로 80% 관문에 미달해 일반화 고침(G3c) 뒤 2차 판정 및 CI 기준선 고정 대기 중([2026-11-28-holdout.md](../benchmark/2026-11-28-holdout.md)).

### 1.3 2차 UI·다국어·OS 맞춤·접근성·성능 관문
- [x] **통과 — OS 표기 섞임 0건 (`R2-OSFIT-3` · `R2-OSFIT`)**: `packages/ink-ui/src/lib/i18n/osWords.test.js` 통과 + 스냅숏 168장 및 PDF 4조합 0건([snapshots.md](../qa/2026-11-27/snapshots.md) §1·§4) + 실제 창 두 OS 확인(`69f09d3`·`6edb109`·[mac-screen-check.md](../qa/2026-11-28/mac-screen-check.md) `#9`·[win-screen-check.md](../qa/2026-11-28/win-screen-check.md)).
- [x] **통과 — 화면 스냅숏 넘침·잘림 0건 (`R2-QA-1` · `3-CHECKLIST`)**: `node scripts/qa-snapshots.mjs` 고침 뒤(`f09caf4`) 가로 넘침 12장 → **0장**, 두 OS 실제 창 화면 확인 통과(`ba8c8af`·`2825123`·`6edb109`·`dc94e64`). (`R2-UI-TRAY` 한국어 입력기 영문 상태 `T`→`ㅅ` 보강분 `ffcdd7b`의 Windows 재확인 W33만 남음.)
- [x] **통과 — 단축키 PDF 검증 (`R2-PDF-3` · `R2-PDF`)**: `packages/ink-ui/src/lib/pdf/pdf.test.js` 및 `snapshots.md` §4 4조합 통과, 맥 실기 날짜 지역 시각 고침(`fb2f16f`) 및 P1 통과(`7aaaf00`).
- [ ] **사람 몫 일부 남음 — 접근성 (`R2-A11Y-1~3` · `7.7` S13)**: 글자 대비 4.5:1·아이콘 3:1 자동 146쌍 통과(`afee97e`), 두 OS 실제 창 디자인 관문 통과([design-gate.md](../qa/2026-11-27/design-gate.md)·`dc94e64`). **남은 것(사람 몫)**: OS `동작 줄이기·투명도 줄이기`·Windows 고대비(`forced-colors`) 실기 (`S13`, [human-checklist.md](../plans/2026-11-28/human-checklist.md#4-4-77s13--동작-줄이기투명도-줄이기고대비-켠-상태-확인-후-원복)).
- [ ] **남음 (`4.7` W31 · `7.1` 학교 PC) — 성능 예산 (`R2-PERF-1` + 1차·3차 목표)**:
  - **통과(2차 UI 예산, [perf.md](../qa/2026-11-27/perf.md))**: 글꼴 첫 표시 Cold `17.4 ms` ≤ 30 ms · 색/굵기 패널 `8.8 ms` ≤ 16 ms · 글꼴 패널 `8.7 ms` ≤ 120 ms.
  - **통과(3차 P1·P2·P3 주요 지표)**: Windows 4K 첫 강조 p95 `29.6 ms` ≤ 30 ms(`ea037a5`·[2026-11-28-windows-highlight.md](../benchmark/2026-11-28-windows-highlight.md)), RB-20 굳음 `0/631회`(`8aab169`), Windows 대기 작업 집합 `229.70 MiB`(60분 `238.57 MiB`) ≤ 550 MiB(`8aab169`·`00163f2`), 60분 대기 뒤 첫 진입 `4K 120 ms`·`FHD 69 ms` ≤ 150 ms(`00163f2`), 맥 판서 진입 `97~121 ms`·확대→판서 `126~141 ms`(`f0ab8c6`), 맥 200회·4K 확대 CPU 7.6%(`7aaaf00`).
  - **남음(에이전트 재측정 W31)**: `4.7` 4K 판서 복사 UI 멈춤(W27에서 `104.59 ms` 미달 → `8915561`·`34dcb82` 작업 스레드 분리 고침 → W31 Windows 재측정 남음, [2026-11-28-windows-p3-measure.md](../benchmark/2026-11-28-windows-p3-measure.md)).
  - **사람 몫 남음**: 학교 PC 벤치 `M1~M10`(`7.1`) 및 판서 펜 지연 `G5`(`4.2`, [human-checklist.md](../plans/2026-11-28/human-checklist.md#묶음-5-학교-pc-순서-엄수--2줄)).

---

## 2. macOS 서명 · 지정 요구 사항(DR) · 권한 유지 (`M-sign` · `R2-ONB`)

### 2.1 자체 서명 인증서 및 백업
- [x] **통과**: 빌드 맥 키체인에 고정 자체 서명 코드 서명 인증서(`Shookshok Self Sign`)가 유효함 (`7aaaf00` · `dc94e64` · [mac-self-sign.md](../handoff/mac-self-sign.md)):
  ```bash
  security find-identity -p codesigning
  ```
- [ ] **사람 몫**: 인증서 개인 키(`.p12`, 암호 설정)가 **사람의 안전한 백업(Bitwarden `ops` 등)**에 보관되어 있는지 확인 (저장소·대화·로그·메신저 업로드 절대 금지; 분실 후 재발급하면 DR이 달라져 전 사용자의 권한이 풀린다).

### 2.2 서명 무결성 및 DR 동일성
- [ ] **남음 (0.4.0 빌드 때 실행)**: 고정 서명 빌드 수행 (`0.1.0`→`0.2.0`→`0.3.0`→`0.3.2`까지 동일 DR 확인 완료, `M-sign`·`dc94e64`):
  ```bash
  APPLE_SIGNING_IDENTITY="Shookshok Self Sign" sh scripts/mac-build-dmg.sh
  ```
- [ ] **남음 (0.4.0 빌드 때 실행)**: 엄격 서명 검증 통과:
  ```bash
  codesign --verify --deep --strict target/release/bundle/macos/Shookshok.app
  ```
- [ ] **남음 (0.4.0 빌드 때 실행)**: **지정 요구 사항(DR)이 직전 릴리스(`target/mac-dr.txt`)와 글자 하나까지 동일한지 확인**:
  ```bash
  codesign -dr - target/release/bundle/macos/Shookshok.app
  ```
  - 임시(ad-hoc) 서명(`cdhash` 기반 DR)이 **아니어야** 한다. `mac-build-dmg.sh` 출력에 `"지난 빌드와 DR이 같아요"`가 표시되어야 한다.

### 2.3 덮어쓰기·업데이트 뒤 권한 유지 실기
- [x] **통과 (`0.3.2` 실기, `dc94e64`)**: `0.3.1` → `0.3.2` 자동 업데이트 적용·재실행 뒤 화면 기록 및 손쉬운 사용 권한이 풀리지 않고 유지되어 F1 캡처·AX 색인이 즉시 동작함 확인. (0.4.0 게시 뒤 [runbook-0.4.0.md](runbook-0.4.0.md) §7대로 한 번 더 확인.)
- [x] **통과 (`M10` · `R2-ONB`, [mac-screen-check.md](../qa/2026-11-28/mac-screen-check.md) `#2`·`#3`)**: 첫 실행 권한 카드 5장과 설정 › 일반 › 권한 점검 한국어·영어 정상 확인.
- [ ] **사람 몫 ([mac-self-sign.md](../handoff/mac-self-sign.md) §3)**: 미공증 앱 첫 실행 안내(시스템 설정 › 개인정보 보호 및 보안 › **그래도 열기**)가 최신 macOS UI와 일치하는지 확인하고 `site/support/`용 스크린숏 1장을 받는 맥에서 촬영.

---

## 3. macOS 자동 업데이트 & 릴리스 초안 게시 (`R2-UPD`)

> **구현 구조 참고**: 맥 자동 업데이터(`crates/ink-platform-macos/src/updater.rs`, `crates/tauri-plugin-screen-ink/src/update.rs`)는 외부 HTTP 크레이트 없이 macOS 기본 도구(`/usr/bin/curl`·`shasum`·`ditto`·`codesign`)만 사용한다. `latest-mac.json`의 다운로드 주소는 `https://github.com/djqanrudgns12/screen-ink/releases/download/`만 허용하고, SHA-256 해시와 **현재 설치된 앱의 지정 요구 사항(DR) 일치 여부**를 `codesign --verify -R=<DR>`로 검증한다.

- [ ] **남음 (0.4.0 초안 생성 시)**: `scripts/release-mac.sh`로 **초안(Draft)** 릴리스 생성 ([notes-0.4.0.md](notes-0.4.0.md) §1의 3줄 인자 사용):
  ```bash
  APPLE_SIGNING_IDENTITY="Shookshok Self Sign" sh scripts/release-mac.sh \
    "바뀐 점 1" "바뀐 점 2" "바뀐 점 3"
  ```
- [ ] **남음 (0.4.0 초안 생성 시)**: `target/release/upload/` 및 GitHub 초안에 파일 3종이 모두 올라갔는지 확인 (`Shookshok_0.4.0_aarch64.app.zip`, `Shookshok_0.4.0_aarch64.dmg`, `latest-mac.json`).
- [x] **통과**: 로컬 업데이트 스테이징·서명 검증 회귀 시험 및 변조 시나리오 방어(`updater.rs` 단위/무시 시험 `목록은_github_주소와_올바른_해시만`, `실제_설치판으로_받기_확인` 통과, `dc94e64`에서 실기 0.3.1 → 0.3.2 완료).
- [x] **통과 (`dc94e64` · `update.rs`)**: 알림 미룸(`Idle` 아닐 때·`update.snooze`) 및 오프라인 실패 격리 구현·실기 확인.
- [ ] **사람 몫 (최종 게시 승인)**: GitHub 릴리스 초안에서 버전·노트·파일 3종·SHA-256을 확인한 뒤 **사람이 직접 `[Publish release]` 클릭** (에이전트가 자동 게시하지 않는다).

---

## 4. 네트워크 0 & 업데이트 끈 상태 통신 0 (`R-NET-1·2` · `R2-UPD-4`)

- [x] **통과 — Rust 런타임 HTTP 크레이트 금지 (`R-NET-2`)**:
  - `cargo tree --workspace --edges normal`에서 `reqwest|ureq|hyper|surf|isahc|curl|tauri-plugin-http|tauri-plugin-updater` **0건**, Windows `0.2.0` PE 직접 가져오기에서 `winhttp.dll`·`wininet.dll`·`ws2_32.dll` **0건**(W14, `5a264b6`).
- [x] **통과 — 웹뷰 CSP 확인 (`apps/screen-ink/src-tauri/tauri.conf.json`)**:
  - `connect-src 'self' ipc: http://ipc.localhost ws://localhost:1420 ink: http://ink.localhost;` — 외부 `http://`·`https://` 도메인 없음.
- [ ] **남음 (맥 첫 10분 실측) / 통과(Windows 포터블) — 업데이트 끈 상태(`update.auto = false`) 통신 0 실측 (`R2-UPD-4`)**:
  - **Windows 포터블 통과(W14, `5a264b6`)**: `update.auto = false`, 첫 확인 5초 설정 후 187.2초 동안 본체·`msedgewebview2.exe` 외부 TCP 0건·UDP 0건·업데이터 실행 0건(소켓 표본 3,577회 + `Get-NetTCPConnection` 435회).
  - **맥 대기 60초 통과([mac-net0.md](../qa/2026-11-27/mac-net0.md), `1ad2dcd`)**: `screen-ink` + `com.apple.WebKit.Networking` 60초 동안 바깥 TCP 0건·UDP 0건.
  - **남음(에이전트/0.4.0 때)**: 맥에서 `update.auto = false` + `SCREEN_INK_UPDATE_DELAY_SECS=5`로 새로 켠 직후 30초 이상(`lsof -i -a -p <PID>`) 0건 확인.
  - **사람 몫**: 설치형 MSIX 상태에서의 통신 0 실기(`D8` 이후).
- [x] **통과 — Windows PE Import 검사 (1차 7.5)**:
  - 0.2.0 x64 릴리스 사본에서 `dumpbin /imports /headers`로 `winhttp.dll`·`wininet.dll`·`ws2_32.dll`·`VCRUNTIME140.dll` 직접 가져오기 0건 확인, W14(`5a264b6`)에서 모든 Windows 웹뷰에 백그라운드 통신 차단 인자 적용.
- [ ] **사람 몫 (`7.1` S14)**: 학교망(SSL 검사)·오프라인 환경에서 앱 실행·캡처·그리기·단축키 PDF 저장 시 오류·지연 0건 확인 ([human-checklist.md](../plans/2026-11-28/human-checklist.md#5-1-71--학교-pc-벤치-m1m10--혼합-배율--학교망--표준-사용자-실기)).

---

## 5. 개인정보 보호 & 기록에 창 제목 0 (`R-LOG-1` · 2차 원칙 5)

- [x] **통과(Windows 0.2.0) / 남음(맥 0.4.0 카나리아 1회) — 로그 카나리아 시험(창 제목·파일명·사용자명 0건)**:
  - **Windows 통과(`4ce8bf1`)**: 고유 카나리아 제목 창을 띄우고 범위·창 캡처·녹화 범위·판서·글꼴 목록(246개)·트레이 클릭 통지 실행 후 전체 로그에서 창 제목 **0건**, 계정명 **0건**, 시스템 글꼴 이름 **0건**.
  - **남음(맥 0.4.0 1회)**: macOS `~/Library/Logs/com.ssamuniverse.shookshok/Shookshok.log`에서 동일 카나리아 문자열·사용자명·시스템 글꼴 이름 0건 확인 1회.
- [x] **통과 — 로그 순환·기본 레벨 확인 (`apps/screen-ink/src-tauri/src/lib.rs`)**:
  - `SCREEN_INK_LOG` 미설정 시 기본 `Info`, 상한 2 MB, `RotationStrategy::KeepOne`, `tray click:` 계측에 숫자·참거짓만 남고 창 제목 0건 확인.
- [x] **통과 — 출력물 개인정보 0건 확인 (`R-OUT-3` · `R2-PDF-3`)**:
  - 단축키 PDF 텍스트 조각 4조합 검사(`snapshots.md` §4), PNG 알파 제거·메타데이터 미포함·`capture.history` 사각형 좌표만 저장 구현 및 시험 통과.

---

## 6. 글꼴 라이선스 고지 & 번들 글꼴 검증 (`R2-FONT-2·3`)

### 6.1 포함 글꼴 및 라이선스 대조표
현재 저장소(`packages/ink-ui/src/lib/fonts/`)에 포함된 글꼴과 라이선스 원문(`LICENSES/`):

| 글꼴 | 용도 | 포함 파일 | 용량 합계 | 라이선스 | 원문 파일 |
|---|---|---|---:|---|---|
| **Freesentation** | UI 본문 (400·500·600) + PDF 본문 (400·600) | `Freesentation-{4Regular,5Medium,6SemiBold}.woff2`, `pdf/Freesentation-{4Regular,6SemiBold}.ttf` | 약 1,096 KiB | SIL OFL 1.1 (© 2024 PT&) | `LICENSES/Freesentation-OFL.txt` |
| **Paperlogy** | 트레이·제목 (500·600) + PDF 머리 (600) | `Paperlogy-{5Medium,6SemiBold}.woff2`, `pdf/Paperlogy-6SemiBold.ttf` | 약 556 KiB | SIL OFL 1.1 (© 2024 PT&) | `LICENSES/Paperlogy-OFL.txt` |
| **IBM Plex Mono** | 숫자·키캡 (400·500) + PDF 키캡 (500) | `@fontsource/ibm-plex-mono` woff2 + `pdf/IBMPlexMono-Medium.ttf` | 약 55 KiB | SIL OFL 1.1 (© 2017 IBM Corp.) | `LICENSES/IBMPlexMono-OFL.txt` |
| **Pretendard** | PDF macOS 기호 (`⌥⌘⇧⌃` 등 54자) | `pdf/Pretendard-Symbols.ttf` | 약 21 KiB | SIL OFL 1.1 (© 2021 Kil Hyung-jin) | `LICENSES/Pretendard-OFL.txt` |

### 6.2 릴리스 전 필수 점검
- [x] **통과 (`f09caf4` [G16] · `snapshots.md` §5)**: **앱 내 고지 일치 확인 (`설정 › 정보`, `about.opensource.fontsSub`)** — `packages/ink-ui/src/lib/i18n/areas/about.ko.json`과 `about.en.json` 모두 **`Freesentation · Paperlogy · IBM Plex Mono · Pretendard (SIL OFL 1.1)`**로 `Pretendard`가 추가되었고 `settings-info` 스냅숏에서 넘침·잘림 0건 확인.
- [x] **통과**: `packages/ink-ui/src/lib/fonts/LICENSES/` 4개 OFL 전문 파일(`Freesentation-OFL.txt`, `Paperlogy-OFL.txt`, `IBMPlexMono-OFL.txt`, `Pretendard-OFL.txt`) 모두 존재 및 유효 확인.
- [x] **통과**: 임베딩·수정 금지 글꼴(`Eulyoo1945`, `Bookk` 등)이 UI·PDF·에셋 어디에도 포함되지 않음.
- [x] **통과**: 글꼴 부분 집합·커버리지 검사(`packages/ink-ui/src/lib/fonts/fontCoverage.test.js`) 통과 — 카탈로그 글자 빠짐 0건, `Paperlogy` 빈 한글 글리프 `emptyHangulCount: 0`, 번들 크기 약 1.70 MiB ≤ 2 MB.

---

## 7. macOS `Info.plist` 권한 문구 · 다국어 표시 이름 (`R2-ONB-8`)

- [x] **통과 (`apps/screen-ink/src-tauri/Info.plist` · `tauri.macos.conf.json`)**:
  - `CFBundleIdentifier` = `com.ssamuniverse.shookshok` (`tauri.conf.json`)
  - `CFBundleDisplayName` = `슉쇽`, `CFBundleDevelopmentRegion` = `ko`, `CFBundleLocalizations` = `["ko", "en"]`, `LSHasLocalizedDisplayName` = `true`
  - `LSMinimumSystemVersion` = `14.0` (`apps/screen-ink/src-tauri/tauri.macos.conf.json`)
  - `CFBundleShortVersionString` / `CFBundleVersion`은 빌드 시 `tauri.conf.json`의 `version`이 주입됨(0.4.0 빌드 뒤 `Shookshok.app/Contents/Info.plist` 한 번 확인).
- [x] **통과 (`f09caf4` [G16]) — 다국어 앱 표시 이름 (`InfoPlist.strings`)**:
  - `apps/screen-ink/src-tauri/ko.lproj/InfoPlist.strings`(`슉쇽`)·`en.lproj/InfoPlist.strings`(`ShookShok`)가 생성되었고, `tauri.conf.json`의 `bundle.macOS.files`에서 `Resources/ko.lproj/InfoPlist.strings`·`Resources/en.lproj/InfoPlist.strings`로 번들 포함 설정 완료.
- [x] **통과 (`7b9569f` [G17]) — 권한 설명 문구**:
  - **화면 기록·손쉬운 사용**: 첫 실행 권한 카드(②·③) 및 설정 › 일반 › 권한 점검 한국어·영어 확인 완료([mac-screen-check.md](../qa/2026-11-28/mac-screen-check.md)).
  - **마이크 녹음(`NSMicrophoneUsageDescription`)**: `Info.plist`·`ko.lproj/InfoPlist.strings`·`en.lproj/InfoPlist.strings` 세 파일 모두에 `NSMicrophoneUsageDescription`이 추가되었고, 맥 마이크 녹음 실기(`354c412`·`M10`) 통과.
- [x] **통과**: 사용하지 않는 민감 권한 키(`NSCameraUsageDescription`, `NSLocationUsageDescription`, `NSContactsUsageDescription`, `NSAppleEventsUsageDescription`) 없음(`Info.plist` 확인).

---

## 8. Windows MSIX · 스토어 · 직접 배포 · 비패키지 (1차 7.5·7.6 + H 시안)

### 8.1 MSIX 포장 및 매니페스트 (`D2` · `D3`)
- [x] **통과 (`4ce8bf1`)**: 직접 배포용 0.2.0.0 x64 MSIX의 매니페스트와 자산을 `MakeAppx unpack`으로 검사 완료. (`AppxManifest.template.xml`·`msix.config.json`·타일 PNG 자산 일치.)
- [ ] **사람 몫 (`D3`) — 패키지 모드(`MsixStore` / `MsixDirect`) 런타임 실기**:
  - 정적·단위 확인 14개 통과(`4ce8bf1`: `ink-domain` 5, `ink-store` 5, `ink-platform-windows` 4).
  - **남은 것(사람 몫)**: 실제 서명 MSIX 설치 후 시작 앱 목록 `ShookshokStartup`, Windows 설정 차단 시 `DisabledByUser` 한 줄 안내, `"MSIX 패키지"` 표기 실기 ([human-checklist.md](../plans/2026-11-28/human-checklist.md#1-3-d3--msix-패키지-모드-런타임-실기-startuptask--포터블-무시--저장-위치)).

### 8.2 Microsoft Store 채널 (`MsixStore` · `D5` · `D6`)
- [ ] **남음 (CI 자동화 확인 X4 / `D5`)**: 스토어용 무서명 `.msix` 빌드·검증 통과 (`npm run msix:store` / `.github/workflows/release-msix.yml`).
- [ ] **사람 몫 (`D1` · `D5`)**: Partner Center 신분증 인증 후 발급 `CN=...`과 `Publisher` 일치, **WACK** 로컬 통과, 인증 제출·통과.
- [ ] **남음 (`D4`, G4a 진행 중 / W34)**: 스토어 등록 자료([docs/store/microsoft-store-listing.md](../store/microsoft-store-listing.md)) 실제 화면 스크린숏·로고 완성.
- [ ] **사람 몫 (`D6`)**: 스토어 공개 후 `winget install <StoreID> --source msstore` 설치·실행 확인.

### 8.3 직접 배포 MSIX & `.appinstaller` (`MsixDirect` · `D8` · `D9` · `D11`)
- [x] **정정 완료 (`2026-11-30`)**: 루트 `README.md`·`site/index.html`·`site/code-signing/index.html`에서 SignPath 활성 크레딧 문구를 제거하고 현재 상태(무서명 + `minisign` 검증, Store 1순위, SignPath 보류)로 정정 완료.
- [ ] **보류 (`D11` 1차 미승인 — 재신청 예정)**: `2026-11-30 17:47 KST` SignPath Foundation 1차 신청이 대외 인지도·공적 신뢰 신호 부족으로 미승인됨(코드/CI 문제는 아니며 인지도 확보 후 재신청 환영 안내). CI 연동(`.github/workflows/release-msix.yml` `46338106177`)·서명 정책(`docs/release/signpath/`) 준비는 완료되었으나 `SIGNPATH_ENABLED`는 비활성 유지. 한편 [PRD 12](../prd/12-update-and-release.md)에서 Direct MSIX(`.appinstaller`) 신규 공개는 동결됨.
- [x] **통과 (`4ce8bf1`)**: `shookshok.appinstaller` XML 템플릿 및 패키지 `Uri` 일치 확인(단, PRD 12에서 신규 공개 동결).
- [ ] **보류 (`D8` · `D9` · `D10` — Direct MSIX 공개 동결 / 추후 SignPath 재신청 시 재검토)**: 직접 배포 주 경로가 PRD 12의 NSIS `.exe`(`minisign` 인앱 업데이터)로 전환됨 ([human-checklist.md](../plans/2026-11-28/human-checklist.md#묶음-1-windows-서명-순서-엄수--5줄)).

### 8.4 비패키지(NSIS · 포터블 ZIP) & 보안·호환 (1차 7.5·7.6)
- [x] **통과 (`4ce8bf1`)**: 0.2.0 x64 앱 실행 파일 PE 섹션 `UPX0`·`UPX1` 0건 확인.
- [ ] **남음 (`7.6` W34 / 사람 몫 `7.1` S15)**: **표준 사용자 계정**에서 NSIS `currentUser` 설치·실행·전역 단축키·제거가 깨끗하게 동작하는지 실기 확인 (`0.3.2`까지 빌드만 확인, W34 브리프에서 설치/제거 실기 예정).
- [x] **통과 (`4ce8bf1` · `2825123` · `6edb109` · `00163f2`)**: **포터블 ZIP**(`Shookshok.exe` + 0바이트 `Shookshok.portable` + `LICENSE`)에서 같은 폴더 `data/settings.json`만 사용하고 `%APPDATA%`에 쓰지 않음 확인. (W34에서 0.4.0 기준 한 번 더 확인.)
- [x] **통과 (`4ce8bf1`)**: WebView2 런타임 부재 시 기본 안내 창 확인.
- [ ] **사람 몫**: 0.4.0 최종 바이너리(NSIS·포터블 ZIP·MSIX)에 대해 **Windows Defender(최신 정의)** 검사 및 오탐 0건 확인.

**직전 릴리스 참고(`v0.3.2` W25)**: `0.2.0` 배포물 검증 기록(`4ce8bf1`) 이후 `v0.3.2`(`7883f13`)에서 맥(`.app.zip`·`.dmg`·`latest-mac.json`)과 Windows(NSIS 설치본·포터블 ZIP·무서명 MSIX·`SHA256SUMS.txt`) 초안 산출물 및 해시 대조를 완료했다(`dc94e64`). `0.4.0` 산출물·해시는 §10 표에 기록한다.

---

## 9. 두 OS 사람 실기 최종 확인

### 9.1 macOS 실기
- [x] **통과 (`R2-BUG-TRAY`)**: 전체 화면 앱 위 트레이 팝오버 열림(`on space now true`) 및 `tray click:` 로그 기록.
- [x] **통과 (`R2-TXT-0` · `M16`)**: 캡처 글 상자 한글 조합 `"안녕하세요"` 정상 및 결과 굽힘.
- [x] **통과 (`R2-KEY-REC-3`)**: `fn+F1` 포함 F 키 녹화 중 전역 키 미발동 및 취소/창 닫힘 후 복구(`72b3ac6`·`7aaaf00`).
- [x] **통과 (`R2-PDF-5`)**: 설정 › 단축키 `[PDF로 받기]` → 맥 기호(`⌥⌘⇧⌃`)·KST 지역 날짜 정상(`fb2f16f`·`7aaaf00`).
- [x] **통과 (`R2-I18N-2`)**: 설정 › 일반 한국어 ↔ 영어 즉시 전환 및 영어 탭 제목 일치(`ba8c8af`·[mac-screen-check.md](../qa/2026-11-28/mac-screen-check.md)).
- [ ] **사람 몫 (맥 눈·손 확인 잔여)**: `M5` 알림 배너 거르기, `M6` 실제 앱 `⌘V` 붙여 넣기, `3-MAC-FULLSCREEN` 실제 Claude 전체 화면 `F1`, `4.8`/`4.4` 판서 섬·MiniMap·맥 휠 확대, `5.5` 확대 섬/후광/MiniMap, `6.4` 맥 녹화 빨간 꺾쇠, `M13` 확대 부드러움, `M11`·`M15` 잠금·잠자기·싱크 ([human-checklist.md](../plans/2026-11-28/human-checklist.md)).

### 9.2 Windows 실기
- [x] **통과 (`M7` · `S10`)**: 200% + 100% 혼합 배율 범위 캡처 정확도 0 px 및 핀/툴바 정상(`9070297`·`2825123`·`6edb109`). **사람 몫 남음**: `125%`·`150%` 배율 전환(`3b-dpi`).
- [x] **통과 (`Alt+2` · `Alt+Shift+D` · `F3`)**: 4K 82.5 fps, 창 항상 위(`Alt+Shift+D`) 테두리 추종 및 F1 제외, 녹화 섬/꺾쇠 제외(`W22` `8c0806f`·`2825123`·`6edb109`).
- [ ] **남음 (W33) / 통과(영어)**: **트레이 팝오버 첫 키 이동(`R2-UI-TRAY`)** — 영어 `S`→`Enter` 통과(`6edb109`), 한국어 영문 상태 `T`→`ㅅ`·조합 `Enter` 보강(`ffcdd7b`)은 W33 Windows 재확인 남음. **업데이트 알림 미룸(`D10`)**은 서명 MSIX 후 사람 실기.
- [x] **통과 (`R2-PDF-5`, `2825123`·`6edb109`)**: Windows 단축키 PDF 키 표기(`Ctrl·Alt·Shift·Win`) 확인.
- [ ] **사람 몫 (Windows 잔여)**: `3e-paste` 한글·PPT 붙여 넣기, `6.5` 실제 마이크 녹음, `2.6`·`6.3` 잠금·절전·모니터 분리·UAC, `6.5.1` PowerToys·관리자 창, `3f-win-cases(RB-13)` 작업 관리자 캡처, `7.1`·`4.2` 학교 PC ([human-checklist.md](../plans/2026-11-28/human-checklist.md)).

---

## 10. 릴리스 확인 서명 표

| 항목 | 값 / 결과 | 확인자 | 일시 |
|---|---|---|---|
| 직전 공개 판 / 태그 (`0.3.2`) | `v0.3.2` / `7883f13` (맥 자동 업데이트 0.3.1→0.3.2 통과, 권한 유지) | 총괄 · W25 | 2026-11-28 |
| 목표 릴리스 판 번호 / 태그 | `v0.4.0` (예정) | | |
| 기준 커밋 SHA | | | |
| macOS 서명 신원 & DR 일치 | `Shookshok Self Sign` / 일치(예·아니오) | | |
| macOS `.app.zip` SHA-256 | | | |
| Windows 무서명/포터블/NSIS SHA-256 | (`SHA256SUMS.txt` 값 기록) | | |
| Windows MSIX (store / direct) SHA-256 | (SignPath 서명 뒤 재산출 예정; 0.2.0 참고 `73e09cd31c49a42d9c03c23740a5a4e6ea0bcee958d2fbd17e42c7a0281294e6`) | | |
| 업데이트 끈 상태 통신 0 실측 | Windows 포터블 187.2초 외부 TCP·UDP 0건(`5a264b6`); 맥 대기 60초 0건(`1ad2dcd`) + 첫 10분 관측 남음 | W14-net0 · 총괄 | 2026-11-27 |
| 로그 카나리아(창 제목 0건) | Windows 포터블 0건(`4ce8bf1`); 맥 0.4.0 1회 확인 남음 | W12-dist | 2026-11-27 |
| 자동 스냅숏·성능 예산 통과 | [snapshots.md](../qa/2026-11-27/snapshots.md) · [perf.md](../qa/2026-11-27/perf.md) · 3차 P1~P3([2026-11-28-windows-p3-measure.md](../benchmark/2026-11-28-windows-p3-measure.md)) | G15·G16·W20~W27 | 2026-11-28 |
| 최종 게시 승인 (GitHub / Store) | 초안 확인 후 사람 게시 | | |

---

## 11. `7.5` 릴리스 점검표 남은 줄 요약

진척 `7.5`(릴리스 체크리스트) 관점에서 **이미 통과한 항목**(Rust HTTP 크레이트 0·PE Import 0·WebView2 통신 차단·Windows 통신 0 187.2초·맥 대기 60초·로그 창 제목 0·CSP·글꼴 라이선스 `Pretendard`·`InfoPlist.strings`·`NSMicrophoneUsageDescription`·UPX 0·포터블 `data/` 격리)을 제외하고 **지금 남은 줄**은 아래 두 묶음이다.

### 11.1 에이전트가 0.4.0 게시 전 닫을 남은 줄 (8건)

| 점검표 위치 | 남은 줄 | 담당 / 예정 일감 | 비고 |
|---|---|---|---|
| §1.1 | `0.4.0` 판 번호(`tauri.conf.json`·`package.json`·`package-lock.json`) 일치 및 `v0.4.0` 태그 푸시 | 릴리스 총괄 ([runbook-0.4.0.md](runbook-0.4.0.md)) | 게시 직전 |
| §1.2 | 대표 검사(`cargo test`·`clippy`·`npm test`·`check`·`i18n:check`·`progress --check`) 0.4.0 커밋 직전 1회 | 릴리스 총괄 | 문서만 변경한 뒤가 아닌 코드 합친 뒤 1회 |
| §1.2 | `7.3` 인식 회귀 기준선 고정 + 새 장면 2차(`3-HOLDOUT`, Top-1 ≥ 80%) | G3c · W32 | 미달 시 0.4.0에서 인식 규칙 제외 |
| §1.3 | `4.7` 4K 판서 복사 UI 멈춤 ≤ 100 ms 재측정 | W31 | 고침 `8915561`·`34dcb82` 완료, 재측정만 남음 |
| §1.3 · §9.2 | `R2-UI-TRAY` 한국어 트레이 첫 글자(`T`→`ㅅ`·조합 `Enter`) Windows 재확인 | W33 | 고침 `ffcdd7b` 완료, 실기 확인만 남음 |
| §8.2 · §8.3 | `D4` 스토어 스크린숏/로고 + `D11` CI 릴리스 워크플로 초록(무서명 건너뜀) | G4a · X4 · W34 | — |
| §8.4 | `7.6` NSIS `currentUser` 설치·실행·제거 실기 + 0.4.0 포터블 확인 | W34 | — |
| §2.2·§3·§4·§5 | `0.4.0` 맥 서명 빌드·DR 일치 확인, 초안 3종 업로드, 맥 `update.auto=false` 첫 10분 관측, 맥 로그 카나리아 1회 | 릴리스 총괄 ([runbook-0.4.0.md](runbook-0.4.0.md)) | 0.4.0 빌드·게시 직전 |

#### 맥 통신 0·로그 카나리아(2026-11-29)

§4 맥 `update.auto=false` 첫 10분 관측과 §5 맥 로그 카나리아 1회를 0.4.0 최종판으로 닫는다. 판은 `/Applications/Shookshok.app`(`feat/foundation` `13a63f0` 서명판 0.4.0, 다시 빌드하지 않음), 맥 미니 주 화면 4K 200%·보조 FHD. 같은 실행에서 섬 클릭 통과 실기([mac-visuals.md](../qa/2026-11-29/mac-visuals.md) 끝 절)를 함께 했다.

| 줄 | 방법 | 결과 | 판정 |
|---|---|---|---|
| §4 업데이트 끈 상태 통신 0(맥) | 슉쇽을 끄고 설정 파일에서 `update.auto`를 `false`로(원래 `true`) 바꾼 뒤 **시험 변수 없이** `open -g`로 켬(21:04:58, 로그 `0 hotkey(s) not registered`). 10초마다 `lsof -nP -iTCP -iUDP -a -p <PID>`를 본체 `screen-ink`·`pgrep -P` 자식·앱과 같이 뜬 WebKit XPC 8개(GPU 1·Networking 1·WebContent 6, Networking은 `~/Library/WebKit/com.ssamuniverse.shookshok` 파일을 열어 둔 것으로 슉쇽 것임을 확인)에 돌림. 이 사이에 판서·범위 캡처 4번·[저장]·범위 녹화 2번·창 캡처를 실제로 함 | 본 표본 60회(21:05:06~21:15:13) + 첫 업데이트 확인 시각(켠 뒤 600 s `FIRST_DELAY` = 21:14:58) 앞뒤 연장 24회(21:12:30~21:16:27). **84회 모두 인터넷 소켓 0개**(바깥 0, 127.0.0.1·::1 0, 원격 없는 UDP 0). `pgrep -P` 자식 0개. 앱 로그 `update` 줄 0 | 통과 |
| §5 로그 카나리아(맥) | 제목에 무작위 글자열 `cnry7uv78vyn8mat`이 든 빈 `cnry7uv78vyn8mat.txt`를 `open -a TextEdit`로 열고(창 (271,136) 656×422 pt), 커서를 그 창 위에 두고 `fn+F2` → 섬 '창 캡처 · TextEdit · 1312×844' → `Enter`로 복사(클립보드 1312×844 px, 로그 `window shot sck 1312x844 in 20 ms`) → 접근성 닫기 단추로 창을 닫음 | 글자열: `Shookshok.log` **0회**, 로그 폴더 파일 0개, `~/Library/Application Support/Shookshok`(설정·기록) 0, `~/Library/Caches`·`~/Library/WebKit`의 `com.ssamuniverse.shookshok` 0, 통합 로그(`process == "screen-ink"`, 최근 6분 35,197줄, 대부분 `com.apple.WebKit`) 0. 이번 실행 로그 36줄에 사용자명·`/Users/`·글꼴 이름·`TextEdit`·파일 이름 0 | 통과 |

- 끝 상태: 슉쇽을 끄고 설정 파일을 시험 전 사본 그대로 되돌린 뒤(`update.auto`·`record.mic` 모두 `true`, 시험 캡처 기록 5건 빠짐) 변수 없이 `open -g`로 다시 켰다(로그 `0 hotkey(s) not registered`, `SCREEN_INK_` 변수 0). 카나리아 `.txt`·시험 파일은 지웠다.
- 남음: 위 줄로 §11.1 마지막 행의 "맥 `update.auto=false` 첫 10분 관측, 맥 로그 카나리아 1회"는 닫힌다. 맥 글꼴 목록(글자 도구 글꼴 고르기)을 연 뒤의 시스템 글꼴 이름 0건은 이번에 글꼴 목록을 열지 않아 미실행이다.

### 11.2 사람 몫으로 남은 줄 (외부 승인·실기 — [human-checklist.md](../plans/2026-11-28/human-checklist.md) 연결)

| 점검표 위치 | 남은 줄 | 진척 id | 절차서 위치 |
|---|---|---|---|
| §2.1 · §2.3 | 맥 자체 서명 인증서 `.p12` 안전 백업 + 받는 맥 미공증 첫 실행(`그래도 열기`) 화면 그림 1장 | `M-sign` | [mac-self-sign.md](../handoff/mac-self-sign.md) §1·§3 |
| §3 · §10 | GitHub 릴리스 초안 최종 확인 후 `[Publish release]` 클릭 | `3-REL-040` | [runbook-0.4.0.md](runbook-0.4.0.md) §6 |
| §8.3 · §4 | SignPath 신청 제출(`D11`) → 서명 MSIX 다른 PC 설치·SmartScreen(`D8`) → `StartupTask`(`D3`) → `.appinstaller` 업그레이드(`D9`) → 알림 섬·자동 재시작(`D10`) · MSIX 통신 0 | `D11`·`D8`·`D3`·`D9`·`D10` | [human-checklist.md](../plans/2026-11-28/human-checklist.md#묶음-1-windows-서명-순서-엄수--5줄) |
| §8.2 | Partner Center 신분증 인증(`D1`) → WACK 통과·인증 제출(`D5`) → `winget`·학교 PC Store 확인(`D6`) | `D1`·`D5`·`D6` | [human-checklist.md](../plans/2026-11-28/human-checklist.md#묶음-2-microsoft-store-순서-엄수--3줄) |
| §4 · §8.4 · §1.3 | 학교망(SSL 검사)·오프라인(`7.1` S14), 최신 Windows Defender 오탐 0건, 배율 125%·150%(`3b-dpi`), 접근성 동작/투명도 줄이기·고대비(`7.7` S13) | `7.1`·`3b-dpi`·`7.7` | [human-checklist.md](../plans/2026-11-28/human-checklist.md#묶음-4-windowsos-설정-바꾸기-승인-끝나면-반드시-원복--4줄) |
| §9 | 두 OS 사람 눈·손 실기 잔여(잠금·절전·모니터 분리·녹화 싱크·마이크·한글/PPT 붙여 넣기·PowerToys·관리자 창·16 px 아이콘·맥 캡처 제외 창 등) | `2.6`·`6.3`·`6.5`·`M11`·`M15`·`6.5.1`·`3f-win-cases(RB-13)`·`4.2`·`0.4c`·`3e-paste`·`M5`·`M6`·`3-MAC-FULLSCREEN`·`4.8`·`5.5`·`6.4`·`M13` | [human-checklist.md](../plans/2026-11-28/human-checklist.md#묶음-3-실제-잠금절전모니터-분리--녹화-싱크-5줄) |
