# 13. 다음 판 릴리스 절차 (Windows 준비·빌드 → 맥 서명·초안·게시)

- **언제 쓰나**: `v0.4.0` 이후 다음 판(예: `0.4.1`, `0.5.0`)을 낼 때 — Windows PC에서 판 올리기·검사·Windows 배포 파일까지 마치고, 맥에서 해야 하는 단계(맥 빌드·고정 서명·초안·게시)를 구분해 진행할 때
- **누가**: Windows 에이전트(판 번호·노트·대표 검사·Windows 산출물·태그) + 맥 에이전트(맥 고정 서명 빌드·초안 통합) + 사용자(태그/공개 최종 승인)
- **사전 조건**: 합칠 코드 작업이 `feat/foundation`에 정리되고 워킹 트리가 깨끗함. 새 판 번호(`<버전>`) 확정
- **사용자 승인 필요 여부**: **예** (버전 태그 푸시, GitHub `[Publish release]` 공개 — 공개 즉시 기존 맥 사용자 앱이 자동 업데이트를 받음, `gh-pages` 발행)
- **대상 진척 id**: 없음 (새 릴리스 운영 절차)

```text
슉쇽(screen-ink)의 다음 판(예: 0.4.1 / 0.5.0) 릴리스 절차를 Windows 단계와 맥 단계로 나누어 진행한다.
모든 보고와 문서·커밋 메시지는 한국어로 쓴다(코드 식별자·명령·경로만 원문). 사실을 지어내지 말고 확인 못 한 값은 [미확인]으로 적는다.

[저장소 위치]
- Windows 작업: C:\dev\screen-ink (다르면 찾아서 이동)
- 맥 작업(2부): ~/Desktop/Architecture/screen-ink
- 시작 전 깨끗한 상태에서 git fetch origin && git checkout feat/foundation && git pull --rebase origin feat/foundation 으로 최신을 맞춘다.

[먼저 읽을 문서]
- docs/release/runbook-0.4.0.md (판 올리기 3파일, 대표 검사, 맥/Windows 빌드, 게시·롤백 기준)
- docs/release/checklist-2.md (전 항목 점검표 + §10 서명 표)
- docs/release/notes-0.4.0.md (릴리스 노트 형식 — 섬 3줄, 한/영, 알려진 한계)
- scripts/release-win.ps1 · scripts/package-portable.ps1 · scripts/package-msix.ps1 · scripts/release-mac.sh
- .github/workflows/release-msix.yml

================================================================
[1부 — Windows PC에서 하는 단계 (판 올리기 ~ Windows 파일 만들기)]
================================================================
1. [판 번호 올리기 — 아래 3개 파일만 수정]
   - apps/screen-ink/src-tauri/tauri.conf.json (`"version": "<버전>"`)
   - apps/screen-ink/package.json (`"version": "<버전>"`)
   - package-lock.json (`packages["apps/screen-ink"].version`)
   - 건드리지 않는 파일: 루트 Cargo.toml(`0.1.0`), crates/*/Cargo.toml, packages/*/package.json, bench/recog/tools/rb20-frozen/Cargo.lock.

2. [릴리스 노트 · 점검표 준비]
   - docs/release/notes-<버전>.md 를 새로 만든다(docs/release/notes-0.4.0.md 형식 준수):
     * 자동 업데이트 섬 3줄(각 40자 안팎)
     * 한국어 / English GitHub Releases 본문 및 알려진 한계
   - docs/release/checklist-2.md 의 자동/수동 점검 항목과 §10 서명 표를 새 판 기준으로 갱신한다.

3. [커밋 직전 대표 검사 1회]
   cargo test --workspace
   cargo clippy --workspace --all-targets -- -D warnings
   npm test
   npm run check
   npm run i18n:check
   npm run progress -- --check
   cargo run -p ink-platform-fake --bin recog-replay -- --no-csv
   cargo run -p ink-platform-fake --bin recog-replay -- --holdout --min-top1 80
   cargo run -p ink-platform-fake --bin recog-replay -- --holdout-dir bench/recog/holdout2 --min-top1 80
   (Windows에서 맥 전용 크레이트가 걸리면 `cargo clippy --workspace --exclude ink-platform-macos --all-targets -- -D warnings`로 확인하고 맥 몫은 미실행으로 적는다.)

4. [Windows 배포 파일 생성 (CARGO_TARGET_DIR 변경 금지)]
   - NSIS 설치본 빌드:
     npm.cmd run app:build
     (산출물: target\release\bundle\nsis\Shookshok_<버전>_x64-setup.exe)
   - 포터블 ZIP 생성:
     powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package-portable.ps1 -ExePath target\release\screen-ink.exe -OutDir C:\dev\out\rel-<버전>
     (산출물: Shookshok_<버전>_x64-portable.zip)
   - MSIX 생성:
     powershell -NoProfile -ExecutionPolicy Bypass -File scripts/release-win.ps1 -ExePath target\release\screen-ink.exe -UploadDir C:\dev\out\rel-<버전>\msix -Notes "<노트1>", "<노트2>", "<노트3>"
     * 주의: SignPath 인증서 서명 전이라면 무서명 `latest-win.json`·`shookshok.appinstaller`는 공개 릴리스에 절대 올리지 않는다.
   - 해시 목록(`SHA256SUMS.txt`) 생성:
     Get-FileHash Shookshok_<버전>_x64-setup.exe, Shookshok_<버전>_x64-portable.zip -Algorithm SHA256 | Format-Table -AutoSize
   - 포터블 ZIP을 임시 폴더에 풀어 1회 기동(버전 표기 · `F1` · `Alt+1`) 확인 뒤 즉시 종료·임시 폴더 삭제.

5. [커밋 및 태그 푸시 (태그 푸시는 사용자 승인 뒤)]
   - 판 번호·노트·점검표만 한국어 메시지로 커밋(`git add <파일>`).
   - 사용자 승인 후 푸시 및 태그:
     git push origin feat/foundation
     git tag -a v<버전> -m "판 <버전>"
     git push origin v<버전>
   - `.github/workflows/release-msix.yml` 초록 확인:
     gh run list --workflow release-msix.yml -L 5 --repo djqanrudgns12/screen-ink

================================================================
[2부 — 맥에서 해야 하는 단계 (맥 빌드 · 고정 서명 · 초안 · 공개)]
================================================================
1. [맥에서 최신 태그 받기 & 키체인/DR 확인]
   - `git fetch origin && git checkout feat/foundation && git pull --rebase origin feat/foundation`
   - `security find-identity -v -p codesigning` (`"Shookshok Self Sign"` 확인)
   - `cat target/mac-dr.txt`

2. [맥 고정 서명 빌드 + 초안 생성]
   - `APPLE_SIGNING_IDENTITY="Shookshok Self Sign" sh scripts/release-mac.sh "<노트1>" "<노트2>" "<노트3>"`
   - 터미널에 `"지난 빌드와 DR이 같아요"` 출력 확인(다르면 즉시 중단!).
   - 검증:
     codesign --verify --deep --strict target/release/bundle/macos/Shookshok.app
     codesign -dr - target/release/bundle/macos/Shookshok.app
     shasum -a 256 target/release/upload/Shookshok_<버전>_aarch64.app.zip
     cat target/release/upload/latest-mac.json

3. [Windows 산출물을 같은 v<버전> 초안에 첨부]
   gh release upload v<버전> --repo djqanrudgns12/screen-ink --clobber \
     Shookshok_<버전>_x64-setup.exe \
     Shookshok_<버전>_x64-portable.zip \
     SHA256SUMS.txt
   (SignPath 서명된 `.msix`가 있으면 함께 첨부; 무서명 `latest-win.json`은 제외.)

4. [사용자 최종 승인 뒤 공개 및 사후 검증]
   - 사용자가 초안 자산·본문·SHA-256을 확인한 뒤 직접 `[Publish release]` 클릭 또는 승인 하에 실행:
     gh release edit v<버전> --repo djqanrudgns12/screen-ink --draft=false --latest --title "슉쇽 <버전>" --notes-file docs/release/notes-<버전>.md
   - 공개 직후 검증:
     curl -fsSL https://github.com/djqanrudgns12/screen-ink/releases/latest/download/latest-mac.json
   - 맥에서 직전 판 → 새 판 자동 업데이트 1회 확인(`SCREEN_INK_UPDATE_DELAY_SECS=5`).
   - (SignPath 서명 MSIX를 함께 낼 때만) `site/shookshok.appinstaller` 갱신 커밋 후 `gh-pages` 발행.

[기대값]
- 대표 검사 전부 통과, 맥 DR 일치, `latest-mac.json` SHA-256 일치, Windows 포터블 1회 기동 확인, 초안 자산 누락 0.

[결과를 적을 문서와 진척 id]
- `docs/release/notes-<버전>.md`, `docs/release/checklist-2.md` §10 서명 표. (해당 릴리스 진척 항목이 있으면 `docs/progress/progress.json` 갱신 후 `npm run progress`.)

[되돌리기]
- 게시 전 결함: `gh release delete v<버전> --repo djqanrudgns12/screen-ink --yes` + `git tag -d v<버전>` + `git push origin :refs/tags/v<버전>`, 판 번호 커밋 `git revert`.
- 게시 직후 치명 결함: `gh release edit v<버전> --draft=true` + 직전 태그 `--latest` 지정으로 `latest-mac.json` 즉시 복귀(`docs/release/runbook-0.4.0.md` §8.2).

[커밋·푸시 규칙]
- 한국어 커밋 메시지, `--force`·`--no-verify` 금지, `CARGO_TARGET_DIR` 변경 금지. 공개·태그는 반드시 사용자 승인 후 실행.

[끝 보고 형식]
- 완료한 단계(Windows 1부 / 맥 2부 구분) 및 보류·승인 대기 단계
- 산출물 파일 목록·크기·SHA-256
- 실행한 검사 결과 / 미실행 검사, 커밋·태그·푸시 해시
```
