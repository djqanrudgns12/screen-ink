# 03. 서명 MSIX 설치·패키지 모드·업그레이드·자동 재시작 실기 (`D8`·`D3`·`D9`·`D10`)

> **상태 (2026-11-30): 보류** — SignPath Foundation 1차 신청 미승인(대외 인지도 부족) 및 PRD 12 Direct MSIX 신규 공개 동결. 인지도 확보 후 SignPath 재신청 시에만 재개하며, 당면 Windows 배포는 Microsoft Store(`D1`→`D5`→`D6`) + PRD 12 NSIS `.exe`(`minisign`)로 진행.

- **언제 쓰나**: `01-signpath-submit.md`(`D11`) 승인으로 SignPath 서명된 직접 배포 `.msix`가 나온 뒤, 실제 설치부터 자동 업데이트 재시작까지 순서대로 검증할 때
- **누가**: 사용자(다른 Windows PC에서 MSIX 설치·SmartScreen 확인·시작 앱 변경·`gh-pages` 발행 승인·업데이트 클릭) + Windows 에이전트(서명/해시 검증·`appinstaller`/`latest-win.json` 준비·통신 0/로그 확인·문서/진척 갱신)
- **사전 조건**: 순서 엄수 **`D8` → `D3` → `D9` → `D10`**. `D11` SignPath 서명 완료 `.msix` 확보, 시험용 깨끗한 Windows 10/11 PC(인증서 수동 설치 없는 환경)
- **사용자 승인 필요 여부**: **예** (앱 설치/제거, `gh-pages` 배포, 시험용 태그 생성 시 외부 반영)
- **대상 진척 id**: `D8`, `D3`, `D9`, `D10`

```text
SignPath로 서명된 직접 배포 MSIX 실기 4단계(D8 → D3 → D9 → D10)를 순서대로 진행한다.
모든 보고와 문서·커밋 메시지는 한국어로 쓴다(코드 식별자·명령·경로만 원문). 사실을 지어내지 말고 확인 못 한 값은 [미확인]으로 적는다.

[저장소 위치]
- C:\dev\screen-ink (다르면 찾아서 이동). 시작 전 깨끗한 상태에서 git fetch origin && git checkout feat/foundation && git pull --rebase origin feat/foundation 으로 최신을 맞춘다.

[먼저 읽을 문서]
- docs/plans/2026-11-28/human-checklist.md (§1-2 D8, §1-3 D3, §1-4 D9, §1-5 D10)
- docs/store/msix-packaging.md (§2~§4 패키지 모드 런타임 차이)
- docs/release/checklist-2.md (§4 MSIX 통신 0, §8.1 D3, §8.3 D8·D9·D10)
- scripts/release-win.ps1

[할 일 단계 — 순서 엄수: D8 → D3 → D9 → D10]
1. [1단계 D8 — 서명 MSIX 한 파일 다른 Windows PC 설치 · SmartScreen 기록]
   - 에이전트 몫: 서명된 `shookshok_<버전>_x64_direct.msix`에 대해 로컬 서명·SHA-256 검증을 실행해 기록한다:
     signtool verify /pa /v <경로>\shookshok_<버전>_x64_direct.msix
     Get-FileHash -LiteralPath <경로>\shookshok_<버전>_x64_direct.msix -Algorithm SHA256
   - 사용자 몫: 인증서 수동 설치(`.bat`/PowerShell)가 없는 다른 Windows 10/11 PC의 브라우저(Edge/Chrome)로 GitHub Releases에서 서명 `.msix`를 직접 내려받아 더블클릭한다 → 앱 설치 관리자 창의 **게시자 이름**, **SmartScreen 경고 문구 유무**, `[설치]` 후 실행 여부를 기록한다. (선택: WebView2 없는 환경 안내 창 확인.)

2. [2단계 D3 — MSIX 패키지 모드 런타임 실기]
   - 사용자 몫:
     * 슉쇽 실행 → 트레이 아이콘 클릭 → 설정 › 일반 › `설정 위치`가 `"MSIX 패키지"`로 표시되는지 확인.
     * 패키지 폴더 옆 `Shookshok.portable`이 무시되고 설정 하나를 바꾼 뒤 재실행 시 가상화 저장소에서 유지되는지 확인.
     * 설정 › 일반에서 `로그인할 때 자동으로 실행` 켜기 → Windows 설정 › 앱 › 시작프로그램에 `ShookshokStartup` / `슉쇽`이 **켬**으로 뜨는지 확인.
     * Windows 설정 › 앱 › 시작프로그램에서 `슉쇽` 스위치를 **끔**으로 변경 → 슉쇽 설정 › 일반에 `DisabledByUser` 한 줄 안내 표시 확인.
     * (권장) `update.auto = false` 상태의 MSIX 설치판에서 통신 0 여부(`docs/release/checklist-2.md` §4) 확인.

3. [3단계 D9 — `.appinstaller` 고정 주소 호스팅 · 이전 판 → 새 판 업그레이드]
   - 에이전트 몫: `scripts/release-win.ps1`과 `site/shookshok.appinstaller`(또는 템플릿)에 새 버전 `<버전>.0` 및 서명 `.msix` GitHub Releases URL을 맞춰 준비한다.
   - 사용자 몫(발행 승인 후):
     * `gh-pages` 발행 실행:
       git push origin "$(git subtree split --prefix site HEAD):refs/heads/gh-pages"
       curl -fsSL https://ink.ssamuniverse.com/shookshok.appinstaller
     * 시험 PC에 이전 판 서명 MSIX를 먼저 설치하고 설정(저장 폴더·단축키 하나)을 바꿔 둔 뒤, 더 높은 시험 판(서명 `.msix` + `latest-win.json` + `.appinstaller`)으로 업그레이드해 버전 상승 및 기존 `settings.json` 설정 유지를 확인한다.

4. [4단계 D10 — 업데이트 알림 섬 클릭 설치 · 자동 재시작 · 미룸]
   - 에이전트 몫: 지연 시간 단축 실행 명령을 안내한다:
     $env:SCREEN_INK_UPDATE_DELAY_SECS = "5"
     (이후 시작 메뉴 또는 패키지 앱 실행 후 5~10초 대기)
   - 사용자 몫:
     * 5~10초 뒤 화면 위 가운데 새 판 알림 섬(`[지금 업데이트]` · `[오늘은 그만]`) 표시 확인.
     * `[오늘은 그만]` 클릭 시 오늘 하루 다시 뜨지 않음(`update.snooze`), 그리고 `F1`·`Alt+1`·`F3`·전체 화면 슬라이드 쇼 중에는 모드가 끝날 때까지 섬이 미뤄짐을 확인.
     * `[지금 업데이트]`(또는 Enter) 클릭 후 몇 초 안에 설치되고 `RegisterApplicationRestart`로 앱이 스스로 다시 켜지며 새 판으로 올라가는지 확인.

[기대값]
- D8: 수동 인증서 설치 없이 앱 설치 관리자 열림, SignPath 인증서 주체 표시, 설치·실행 정상(SmartScreen 문구 기록).
- D3: 설정 위치 `"MSIX 패키지"`, `StartupTask` 반영, Windows 설정 차단 시 `DisabledByUser` 안내 표시.
- D9: `https://ink.ssamuniverse.com/shookshok.appinstaller` 응답 정상, 업그레이드 뒤 기존 `settings.json` 유지.
- D10: 모드/전체 화면/`오늘은 그만` 중 미룸 동작, `[지금 업데이트]` 1회 클릭으로 설치 및 자동 재시작 완료.

[결과를 적을 문서와 진척 id]
- `docs/release/checklist-2.md` (§4·§8.1·§8.3·§10 서명 표의 MSIX SHA-256)
- `docs/progress/progress.json` (`D8`, `D3`, `D9`, `D10`) 갱신 후 `npm run progress` 및 `npm run progress -- --check` 실행.

[되돌리기]
- D8·D3: Windows 설정 › 앱 › 설치된 앱에서 `슉쇽 (ShookShok)` 제거, 시작프로그램 상태 복구, 내려받은 `.msix` 삭제.
- D9: 시험용 태그/릴리스를 만들었으면 삭제하고, `site/shookshok.appinstaller`를 직전 공개 판으로 되돌려 `gh-pages`에 다시 푸시.
- D10: `Remove-Item Env:SCREEN_INK_UPDATE_DELAY_SECS -ErrorAction SilentlyContinue`, 설정 › 일반 › 업데이트 `update.auto` 원래대로 복구.

[커밋·푸시 규칙]
- 한국어 커밋 메시지, 내가 수정한 파일만 `git add <파일>`(`-A` 금지), `--force`·`--no-verify` 금지, `CARGO_TARGET_DIR` 변경 금지.
- 푸시 권한 유무에 따라 푸시 또는 커밋만 하고 보고.

[끝 보고 형식]
- 항목별(`D8`·`D3`·`D9`·`D10`) 판정 및 관찰 기록(SmartScreen 문구, SHA-256, 재시작 소요/동작)
- 갱신한 문서·진척 id
- 실행한 검사 / 미실행 검사
- 되돌리기 완료 여부, 커밋·푸시 해시, 남은 일
```
