# W34 — Microsoft Store 스크린숏 촬영 + NSIS 설치·제거·포터블 실기 (P4)

- 보내기: `sh docs/plans/2026-11-28/briefs/send-win.sh W34-win-store-shots standard` · 혼자(스크린숏 촬영 및 설치·제거 중 화면 간섭 방지를 위해 단독 권장)
- 맡는 진척: `D4`(스토어 스크린숏) · `7.6`(NSIS 설치·제거 및 포터블 ZIP 실기). 총괄이 Windows 대기열에서 직접 보낸다.

---

[일감 W34-win-store-shots — Windows 스토어 스크린숏 12장(ko 6 + en 6) 촬영 + 7.6 NSIS 설치/제거·포터블 ZIP 실기 (PRD-3차 §5.4, 진척 D4·7.6)]
기준: `r3/g4a`가 합쳐진 `origin/feat/foundation`.
먼저 읽기: `docs/store/microsoft-store-listing.md` §4, `docs/plans/2026-11-28/PRD-3차-마무리.md` §5.4, `scripts/package-portable.ps1`, `docs/release/checklist-2.md` §8.4(참고용 — **수정 금지**).

환경과 준비:
1. 작업 시작 전 `C:\agents\status.ps1`로 다른 작업과 화면이 겹치지 않는지 확인한다.
2. 현재 `origin/feat/foundation` 소스로 릴리스 빌드(`npm.cmd run app:build -- --no-bundle`)를 만들고, 실행 파일 사본을 `C:\agents\runs\W34-win-store-shots\app\`에 복사해 `Shookshok.portable`(0바이트 파일)을 둔 포터블 모드로 실행한다(업데이트 확인 끔, 온보딩 완료 처리). 기준 커밋 해시와 실행 파일 SHA-256을 기록한다.
3. 촬영 화면은 **FHD 100% 모니터(`DISPLAY1`, 원점 `3840, 0`, `1920×1080`)**를 사용한다. 촬영 전 `DISPLAY1`의 작업 표시줄을 가리거나(브라우저/칠판/오버레이 전체 화면 또는 깨끗한 시험 창만 표시) 바탕 화면 아이콘·알림·개인 파일·계정명(`rudgn`/`rudgnswh12`)·브라우저 북마크·실제 주소창이 절대 찍히지 않게 준비한다.
4. Snipaste가 `F1`·`F3`을 쥐고 있으면: Shot 6(설정 › 단축키) 촬영 때는 깔끔한 기본 단축키 화면이 보이도록 하거나, 충돌 알림이 뜨지 않게 포터블 설정을 확인한 뒤 촬영한다(단, 시스템 설정이나 다른 사용자의 앱 설정은 건드리지 않는다).
5. **고치지 않는 것**: 앱 코드(`crates/`, `packages/`, `apps/`), `docs/release/checklist-2.md`, `docs/progress/progress.json`, `docs/store/microsoft-store-listing.md`.

할 일:
1. (`D4` 스토어 스크린숏) **Microsoft Store 실제 화면 스크린숏 12장 (한국어 6장 · 영어 6장)**
   - `docs/store/microsoft-store-listing.md` §4 목록 및 순서 그대로, **한국어 6장**을 먼저 찍고 설정 › 일반 › 언어에서 `English`로 전환한 뒤 **영어 6장**을 찍는다. 시험 후 언어를 한국어로 되돌린다.
   - 띄울 시험 내용: 저장소의 개인정보 없는 로컬 시험 HTML(`bench/recog/pages/rb01.html`, `bench/recog/pages/rb14.html`), 단색 배경 HTML(`#f3f4f6`), 메모장 빈 문서(예시 2줄 `"가나다 Abc 123"` / `"Hello ShookShok 123"`)만 사용한다.
   - `C:\agents\tools\shot.ps1`로 화면을 찍은 뒤 `DISPLAY1` 영역(`3840, 0, 1920, 1080`)만 정확히 잘라 **1920×1080 px PNG**로 아래 경로에 저장한다(임시 전체 모니터 PNG는 확인 후 즉시 삭제):
     - 한국어: `docs/store/screenshots/ko/01-smart-capture.png` ~ `06-settings-shortcuts.png`
     - 영어: `docs/store/screenshots/en/01-smart-capture.png` ~ `06-settings-shortcuts.png`
   - 6장 장면:
     1. `01-smart-capture.png`: `F1` — `rb01.html` 위 표 또는 카드에 커서를 올려 주황 테두리·네 귀 꺾쇠·확대경이 보이는 화면
     2. `02-capture-annotate.png`: `F1` 확정 후 주석 — `rb01.html` 영역 안에 사각형·화살표·형광펜 주석을 그리고 아래 유리 알약 툴바가 보이는 화면
     3. `03-screen-draw.png`: `Alt+1` — `rb14.html`을 휠로 1.75배 확대하고 빨간 펜·화살표로 표시한 상태와 아래 그리기 도구 막대
     4. `04-whiteboard.png`: `Alt+3` — 빈 칠판(흰색 또는 검은색) 위 도형·펜·예시 텍스트와 하단 도구 막대·색/굵기 패널
     5. `05-live-zoom.png`: `Alt+2` — `rb01.html` + 예시 메모장을 2배 실시간 확대한 화면(`ink-zoom-hud`·`ink-island`는 `WDA_EXCLUDEFROMCAPTURE` 제외 창이므로 앱 코드를 고치지 말고 확대 화면 선명도 중심으로 촬영하고, 제외 창 동작을 결과 문서에 기록)
     6. `06-settings-shortcuts.png`: 단색 배경(`#f3f4f6`) 위 설정 › 단축키(900×600) 창이 화면 위 2/3 안쪽에 깔끔히 배치된 화면
   - 12장 전수 확인: 각 파일의 PNG 형식, `1920×1080 px` 해상도, 파일 크기(`< 50 MB`), 핵심 요소 위 2/3 배치 여부, **개인정보 노출 0건**을 확인해 표에 적는다.

2. (`7.6` 비패키지 설치·제거·포터블 실기 — **시험 PC에서만, 관리자 권한/UAC/MSIX 설치 금지**)
   - **NSIS 설치본 (`currentUser`)**:
     - `npm.cmd run app:build -- --bundles nsis`로 `Shookshok_*_x64-setup.exe`를 생성하고 바이트·SHA-256을 기록한다.
     - 설치 전 기준 상태(`%LOCALAPPDATA%\Shookshok`, `%APPDATA%\Shookshok`, 시작 메뉴 `%APPDATA%\Microsoft\Windows\Start Menu\Programs\`, 바탕 화면, `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall`, `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`)를 기록한다.
     - 무권한 `currentUser`로 설치를 실행한다(만약 UAC 승격 창이 뜨면 즉시 중단하고 "막힘(사람 승인 필요)"으로 기록).
     - 설치된 폴더 경로, 시작 메뉴·바탕 화면 바로 가기 생성 여부 및 표시 이름(`Shookshok` vs `슉쇽`)을 확인한다.
     - 설치된 실행 파일로 앱을 실행해 기본 동작(트레이·설정 창 열기 등) 1회 확인 후 종료한다.
     - 제거 프로그램(`uninstall.exe`)으로 제거한 뒤 설치 폴더, 바로 가기, 레지스트리(`Uninstall`·`Run`), `%APPDATA%\Shookshok`·`%LOCALAPPDATA%` 잔여 여부를 대조표로 기록하고, 남은 시험용 폴더가 있으면 정리한다.
   - **포터블 ZIP**:
     - `powershell -NoProfile -ExecutionPolicy Bypass -File scripts/package-portable.ps1 -ExePath C:\agents\runs\W34-win-store-shots\app\Shookshok.exe -OutDir C:\agents\runs\W34-win-store-shots\upload`를 실행하고 생성된 ZIP 바이트·SHA-256·내부 목록(`Shookshok.exe`, `Shookshok.portable`, `LICENSE`)을 확인한다.
     - 임시 폴더(`C:\agents\runs\W34-win-store-shots\portable-test\`)에 압축을 풀고, `%APPDATA%\Shookshok`이 없는(또는 별도 확인 가능한) 상태에서 실행 후 설정을 1건 바꾼다.
     - 실행 파일 옆 `data\settings.json`이 생성되고 `%APPDATA%\Shookshok`에는 새 파일이 생기지 않음을 확인한 뒤, 앱을 종료하고 임시 폴더를 삭제한다.

3. **결과 문서 작성 (`docs/qa/2026-11-29/win-install.md`, 새 파일)**
   - `docs/release/checklist-2.md`는 고치지 않는다.
   - 포함 항목: ① 시험 환경(기준 커밋·exe SHA-256·모니터) ② 스토어 스크린숏 12장 검증 표(경로·언어·해상도·바이트·개인정보 0 확인·비고) ③ NSIS 설치/실행/바로 가기/제거 전·후 대조표(산출물 SHA-256·남은 파일·레지스트리 확인) ④ 포터블 ZIP 검증 표(ZIP SHA-256·`data\settings.json` 생성·폴더 삭제 확인) ⑤ 정리 확인(띄운 앱·임시 파일·임시 스크린숏 모두 삭제).

검사:
- 앱 코드를 고치지 않았으므로 `cargo test` / `clippy` / `npm test`는 **미실행**으로 적는다.
- 대신 PNG 12장의 해상도·바이트·개인정보 0 확인과 NSIS·포터블 실기 결과를 증거로 남긴다.

커밋:
- `docs/store/screenshots/` 12장 + `docs/qa/2026-11-29/win-install.md`만 추가·커밋한다(푸시하지 않는다).
- 커밋 메시지 한국어, 끝에 빈 줄 뒤 `Co-Authored-By: Codex <noreply@openai.com>`. force·--no-verify 금지.

끝 보고:
- 스크린숏 12장 목록(해상도·바이트·개인정보 0 확인), NSIS 설치·제거 결과(남은 파일/레지스트리), 포터블 ZIP 결과, 커밋 해시, 미실행 검사, 막힘·사람 확인 필요.
