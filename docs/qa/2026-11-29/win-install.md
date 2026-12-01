# Windows 0.4.0 스토어 촬영과 설치·제거 실기

2026-11-29 · W36 · Windows 11 Pro x64 빌드 26200. 기준 소스는 `origin/feat/foundation`의 `4347da1f142d41ed0f84ff323be4f7589f94ebbf`다. `npm.cmd ci` 뒤 `npm.cmd run app:build -- --bundles nsis`를 한 번 실행했고, 이 릴리스 실행 파일로 `scripts/package-portable.ps1`에서 ZIP을 만들었다. `DISPLAY2`는 (0, 0) 3840×2160·200%, `DISPLAY1`은 (3840, 0) 1920×1080·100%였다. 설치와 실행은 현재 사용자의 비승격 세션에서 했다.

| 산출물 | 바이트 | SHA-256 |
|---|---:|---|
| `Shookshok.exe` 포터블 사본 | 16,466,944 | `AD61E11316DD640E9E9DEE9B830D898D6B9442066766E03460894B08C963D9DC` |
| `Shookshok_0.4.0_x64-setup.exe` | 5,294,565 | `7A7B235964BE96E5826E041212FB826FA5F23325ED711BF8AE31D931AA63E095` |
| `Shookshok_0.4.0_x64-portable.zip` | 6,572,591 | `1FA376F011C015A3DEB9DE456C9EFABDE345BB010EDEDD299B21C49FC2806C51` |

## 스토어 스크린숏 D4

`shot.ps1`로 찍은 5760×2160 전체 화면에서 `DISPLAY1`의 (3840, 0)~(5760, 1080)만 잘랐다. 12장 모두 실제 앱 화면의 1920×1080 PNG이며 50 MB 미만이다. 원본과 최종 파일을 확인해 개인 파일, 계정명, 브라우저 주소·북마크, 바탕 화면 및 작업 표시줄 노출 0건을 확인했다. 범위 찍기와 녹화는 시험 사본의 `Ctrl+Alt+F1`·`Ctrl+Alt+F3`을 썼다. 단축키 화면에서 충돌 안내를 피하려고 충돌한 ‘방금 범위 바로 찍기’와 ‘모니터 전체 바로 찍기’도 시험 사본에서만 각각 `Ctrl+Alt+Shift+F1`·`Ctrl+Alt+Shift+F2`로 바꿨다.

| 파일 (`docs/store/screenshots/` 아래) | 언어 | 해상도 | 바이트 | 개인정보 | 위 2/3 배치 |
|---|---|---|---:|---|---|
| `ko/01-smart-capture.png` | 한국어 | 1920×1080 | 73,606 | 0건 | 카드 강조·네 귀·확대경 |
| `ko/02-capture-annotate.png` | 한국어 | 1920×1080 | 75,220 | 0건 | 확정 범위·주석 세 종류·도구 막대 |
| `ko/03-screen-draw.png` | 한국어 | 1920×1080 | 251,850 | 0건 | 빨간 펜·화살표. 도구 막대와 미니맵은 하단 |
| `ko/04-whiteboard.png` | 한국어 | 1920×1080 | 48,793 | 0건 | 예시 글자·도형·펜. 색·굵기 패널과 도구 막대는 하단 |
| `ko/05-live-zoom.png` | 한국어 | 1920×1080 | 250,550 | 0건 | 2배 확대된 표와 예시 메모장 |
| `ko/06-settings-shortcuts.png` | 한국어 | 1920×1080 | 79,838 | 0건 | 단축키 설정 창 900×600 |
| `en/01-smart-capture.png` | 영어 | 1920×1080 | 73,986 | 0건 | 카드 강조·네 귀·확대경 |
| `en/02-capture-annotate.png` | 영어 | 1920×1080 | 75,469 | 0건 | 확정 범위·주석 세 종류·도구 막대 |
| `en/03-screen-draw.png` | 영어 | 1920×1080 | 290,404 | 0건 | 빨간 펜·화살표. 도구 막대와 미니맵은 하단 |
| `en/04-whiteboard.png` | 영어 | 1920×1080 | 51,693 | 0건 | 예시 글자·도형·펜. 색·굵기 패널과 도구 막대는 하단 |
| `en/05-live-zoom.png` | 영어 | 1920×1080 | 251,597 | 0건 | 2배 확대된 표와 예시 메모장 |
| `en/06-settings-shortcuts.png` | 영어 | 1920×1080 | 92,176 | 0건 | 단축키 설정 창 900×600 |

- 03은 RB-14를 휠로 1.75배 확대했다. 03·04의 네 장에서 앱이 화면 아래에 고정하는 도구 막대와 관련 패널이 위 2/3 기준을 벗어난다. 위쪽에 놓인 주석과 칠판 내용은 그대로 읽을 수 있다.
- 05에는 실시간 확대 본문과 시험 메모장이 담겼다. `WDA_EXCLUDEFROMCAPTURE`가 적용된 `ink-zoom-hud`·`ink-island`는 화면 캡처에 나타나지 않았다. 영어 촬영 뒤 시험 사본을 한국어로 돌렸다.

## 현재 사용자 NSIS 설치와 제거 7.6

`currentUser` 번들, 설치 파일 매니페스트 `asInvoker`. `/S` 설치·제거 종료 코드 각각 0, UAC 요청 0회. 설치된 `screen-ink.exe`의 승격 토큰은 0이었다. 설치판 SHA-256은 `9BA4BA14F5B1B1BEEBD7016F13E0D561353763AC079F04F37C5614AA63201F8F`다. 포터블 실행 파일과 길이가 같고, 번들 종류 표식 세 바이트(`UNK` → `NSS`)만 달랐다.

| 위치 | 설치 전 | 설치·실행 후 | 제거 직후 | 시험 정리 후 |
|---|---|---|---|---|
| `%LOCALAPPDATA%\Shookshok` | 없음 | `screen-ink.exe` 및 `uninstall.exe` | 없음 | 없음 |
| 시작 메뉴 | 없음 | `Shookshok.lnk` | 없음 | 없음 |
| 바탕 화면 | 없음 | `Shookshok.lnk` | 없음 | 없음 |
| `HKCU\…\Uninstall\Shookshok` | 없음 | 표시 이름 `Shookshok` | 없음 | 없음 |
| `HKCU\…\Run`의 `Shookshok` | 없음 | 첫 실행 후 설치판 경로 | 없음 | 없음 |
| `%APPDATA%\Shookshok` | 없음 | 첫 실행으로 설정 생성 | `settings.json` 및 `.bak` | 없음 |
| `HKCU\Software\ssamuniverse\Shookshok` | 미기록 | 설치 경로 | 설치 경로 값만 남음 | 시험 설치 경로와 일치한 제품 키 정리 |
| `%LOCALAPPDATA%\com.ssamuniverse.shookshok` | 기존 웹뷰·로그 폴더 | 있음 | 있음 | 기존 폴더 보존 |

설치된 실행 파일로 첫 실행 안내와 설정 창을 확인했다. 같은 설치판을 한 번 더 호출하자 기존 설정 창이 전경에 왔고, FHD에서 `Alt+1`로 판서가 열렸다. 설치판 트레이 팝오버는 미확인이다. 같은 설치 파일로 다시 시험했지만 숨은 아이콘 창에서 슉쇽 아이콘을 식별하지 못했다. 두 번째 설치·제거도 각각 종료 코드 0이었고 같은 항목을 정리했다.

## 포터블 ZIP 7.6

| 확인 항목 | 결과 |
|---|---|
| 내부 파일 | `Shookshok.exe` 16,466,944바이트, `Shookshok.portable` 0바이트, `LICENSE` 1,087바이트 |
| 실행 파일 일치 | 압축을 푼 실행 파일 SHA-256이 W36 시험 사본과 일치 |
| 첫 실행 | 새로운 `portable-test`에 풀어 비승격 실행. 첫 실행 안내에서 언어를 `English`로 바꾸자 `ShookShok Settings`가 전경에 나타남 |
| 설정 저장 | 실행 파일 옆 `data/settings.json` 생성, `general.lang = en` 확인. `%APPDATA%\Shookshok`과 로그인 실행 항목은 생기지 않음 |
| 시험 정리 | 앱 종료, `portable-test` 삭제 확인 |

시험 앱과 브라우저·메모장 창을 모두 닫았다. 임시 화면 PNG 78장과 별도 채증·내보내기 파일을 삭제했고 일감 실행 폴더의 임시 PNG 잔여는 0장이다. 스토어 PNG 12장과 시험용 배포 산출물 NSIS·ZIP을 보관했다.

`cargo test -p ink-platform-windows`, `cargo clippy -p ink-platform-windows --all-targets -- -D warnings`, `npm test`는 앱 코드 변경이 없어 미실행이다. 순수 표준 사용자 계정, Defender 최종 배포물 확인, 서명·MSIX 설치 및 스토어 제출은 사람 몫이다.

## 최종 설치본(W39)

2026-11-29 · 7.6 · W38에서 만든 `Shookshok_0.4.0_x64-setup.exe`를 시험했다.

| 단계 | 결과 |
|---|---|
| SHA-256 | `4a2a8661a679f52460b3ce9ff03258393352a33cef789b69ff5054593d565efe` 일치 |
| 현재 사용자 설치 | 매니페스트 `asInvoker`, NSIS `/S` 종료 코드 0. 시험 세션과 설치 앱의 승격 토큰은 각각 0이었다. |
| 실행과 판 확인 | 설치 경로의 `screen-ink.exe`가 시작 완료 로그를 남겼다. 실행 파일의 제품·파일 버전과 ‘슉쇽 설정’ 화면에서 각각 0.4.0을 확인했다. 시작 로그에는 별도 버전 필드가 없었다. |
| 트레이에서 영역 찍기 | 숨은 슉쇽 아이콘을 **왼쪽 클릭**하자 팝오버가 전경에 떴다. `↓` 한 번과 `Enter` 한 번으로 영역 찍기 덮개가 열렸고 `Esc`로 닫혔다. |
| 전역 영역 찍기 키 | 시작 로그와 설정에 Snipaste의 `F1` 점유가 표시됐다. 설치판의 ‘영역 찍기’만 `Ctrl+Alt+F1`로 임시 변경했다. 메모장이 전경일 때 한 번 눌러 덮개 실행과 `hotkey region` 로그를 확인했다. 설정에서 `Ctrl+Z`로 되돌린 뒤 화면과 설정 파일의 `F1`을 확인했다. |
| 제거 | 시험 앱을 종료했다. 제거 파일의 매니페스트는 `asInvoker`였고 NSIS `/S` 종료 코드는 0이었다. |

| 확인 위치 | 설치·실행 후 | 제거 직후 | 시험 정리 후 |
|---|---|---|---|
| `%LOCALAPPDATA%\Shookshok`, 시작 메뉴·바탕 화면 `Shookshok.lnk` | 모두 있음 | 0건 | 0건 |
| `HKCU\…\Uninstall\Shookshok`, `HKCU\…\Run`의 `Shookshok` | 모두 있음 | 0건 | 0건 |
| `%APPDATA%\Shookshok` | 있음 | `settings.json`, `settings.json.bak` | 0건 |
| `HKCU\Software\ssamuniverse\Shookshok` | 있음 | 시험 설치 경로 값 1개 | 0건 |

NSIS 제거 뒤 시험 설정 파일 두 개와 값 하나가 든 제품 키가 남았다. 두 경로 모두 설치 전에 없었으며 시험 자료를 정리한 뒤 잔여가 0건이었다. 기존 `%LOCALAPPDATA%\com.ssamuniverse.shookshok` 웹뷰·로그 폴더는 보존했다. 순수 표준 사용자 계정, MSIX, 서명 검증은 미실행이다.

## 초안 최종 설치본(W44)

2026-11-29 · 7.6 · `C:\agents\runs\W43-win-hit-final\upload\Shookshok_0.4.0_x64-setup.exe`(5,306,689바이트)를 현재 사용자 세션에서 시험했다.

| 단계 | 결과 |
|---|---|
| SHA-256 | `fad14c62793e767e475c52a873b009c90112e0507643d24acc4c84708cb3c6b9` 일치 |
| 현재 사용자 설치 | `asInvoker`, NSIS `/S` 종료 코드 0. 설치 앱의 승격 토큰은 0이었다. |
| 실행과 판 확인 | 설치 경로 `screen-ink.exe`의 시작 완료를 로그에서, 제품·파일 버전과 슉쇽 설정 화면에서 각각 0.4.0을 확인했다. 웹뷰 데이터는 시험 폴더에 분리했다. 첫 기동에만 화면 채증용 플래그를 썼고 기능 시험은 기본 캡처 보호로 다시 시작해 진행했다. |
| 트레이에서 영역 찍기 | 숨은 슉쇽 아이콘 왼쪽 클릭으로 팝오버가 전경에 떴다. `↓` 한 번과 `Enter` 한 번으로 영역 찍기 덮개가 열렸고 `Esc`로 닫았다. |
| 전역 영역 찍기 키 | 설정 화면에 Snipaste의 `F1` 점유가 표시됐다. 설치판의 ‘영역 찍기’만 `Ctrl+Alt+F1`로 임시 변경했다. 시험 창을 전경에 놓고 한 번 눌러 영역 찍기 덮개가 열린 것을 확인했다. 설정에서 `Ctrl+Z`로 되돌린 뒤 설정 파일에서 `F1`을 확인했다. |
| `Alt+1` 판서와 섬 클릭 통과 | FHD 화면에서 판서를 열었다. 섬 창의 투명 여백 안에서 실제 입력 대상이 판서 덮개임을 확인하고 한 획을 그었다. 획 주변의 빨간 화소가 44개에서 273개로 늘었고 `Esc`로 판서를 닫았다. |
| 제거 | 트레이 팝오버에서 종료했다. 제거 파일은 `asInvoker`, NSIS `/S` 종료 코드는 0이었다. |

| 확인 위치 | 설치·실행 후 | 제거 직후 | 시험 정리 후 |
|---|---|---|---|
| `%LOCALAPPDATA%\Shookshok`, 시작 메뉴·바탕 화면 `Shookshok.lnk` | 모두 있음 | 0건 | 0건 |
| `HKCU\…\Uninstall\Shookshok`, `HKCU\…\Run`의 `Shookshok` | 모두 있음 | 0건 | 0건 |
| `%APPDATA%\Shookshok` | 있음 | `settings.json`, `settings.json.bak` | 0건 |
| `HKCU\Software\ssamuniverse\Shookshok` | 있음 | 시험 설치 경로 값 1개 | 0건 |

남은 시험 설정 파일 2개와 제품 키 1개를 정리했다. 기존 웹뷰·로그 폴더는 보존했다. 기존 로그에 덧붙은 51줄은 시험 표준 출력과 순서까지 대조한 뒤 정리했다. 분리한 시험 웹뷰 데이터도 삭제했다. 순수 표준 사용자 계정, 서명 검증, MSIX 설치는 미실행이다.
