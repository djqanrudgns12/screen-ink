# 슉쇽 Windows 개발 환경 점검

2026-11-30 08:08 (한국 표준시)에 Windows 노드의 SSH 세션에서 확인했다. 기본 저장소는 원격보다 192커밋 뒤에 있어, 빌드 검사는 원격 커밋을 가리키는 임시 worktree에서 진행했다.

## 저장소와 개발 도구

| 항목 | 기대 | 실제 | 판정 |
|---|---|---|---|
| 기본 저장소 | 작업 위치와 원격 동기화 상태 확인 | `C:\dev\screen-ink`, `feat/foundation`, HEAD `a5b3682b807f18a35b6722f076ca9024d9bc5811`. `git fetch origin` 성공 후 `status -sb` 결과 `[behind 192]`. 로컬만 0커밋, 원격만 192커밋 | 업데이트 필요 |
| 미커밋 변경 | 추적 파일과 미추적 파일 확인 | `git status --porcelain=v1 -uall` 결과 0개 | 깨끗함 |
| Git · PowerShell | Windows 명령 실행 | Git `2.53.0.windows.3`, Windows PowerShell `5.1.26100.9818` | 확인 |
| Node.js · npm | 루트 `package.json` 기준 Node.js 22 이상 | Node.js `v24.14.1`, `npm.cmd` `11.12.1` | 충족 |
| Rust | 워크스페이스 기준 Rust 1.80 이상, x64 MSVC 대상 | rustup `1.29.0`, cargo·rustc `1.94.1`. 기본 도구 체인 `stable-x86_64-pc-windows-msvc`, 설치 대상·호스트 모두 `x86_64-pc-windows-msvc` | 충족 |
| Visual Studio C++ 빌드 도구 | x64용 MSVC | `vswhere`에서 C++ 구성 요소가 있는 Community `18.5.11716.220`과 `17.14.37111.16` 확인. 각각 MSVC `14.50.35717`과 `14.44.35207`, x64 `cl.exe` 파일 판은 `19.50.35729.0`과 `19.44.35225.0` | 확인 |
| Windows SDK | 헤더와 x64 포장·서명 도구 | SDK `10.0.26100.0`의 `um\Windows.h` 확인. `C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64`에 `makeappx.exe`와 `signtool.exe` 존재. MakeAppx 파일 판과 SignTool 제품 판 모두 `10.0.26100.7705` | 확인 |
| WebView2 | Tauri용 런타임 | EdgeUpdate 레지스트리에 Microsoft Edge WebView2 런타임 `158.0.4370.45` 등록 | 확인 |
| NSIS | 설치본 생성용 컴파일러 | `$env:LOCALAPPDATA\tauri\NSIS\makensis.exe`의 `/VERSION` 결과 `v3.13`. SSH의 `PATH`에서는 검색되지 않음 | Tauri 캐시에 있음 |

## 에이전트와 작업 폴더

| 항목 | 기대 | 실제 | 판정 |
|---|---|---|---|
| Claude Code | CLI와 로그인 | `claude --version` 결과 `2.1.220`, `claude auth status`의 `loggedIn` 값이 참 | 사용 가능 |
| Codex | CLI와 로그인 | `codex-cli 0.167.0-alpha.3.2`, `login status`에서 ChatGPT 로그인 확인. SSH의 `PATH`에는 없으며 실행 파일은 `$env:LOCALAPPDATA\OpenAI\Codex\bin\5449c1f0f26f1f98\codex.exe` | 전체 경로로 사용 가능 |
| Antigravity | 터미널용 `agy` | SSH의 `PATH`와 공식 기본 위치 `$env:LOCALAPPDATA\agy\bin\agy.exe`에서 찾지 못함. 설치 목록에는 Antigravity `2.35.2`, Antigravity IDE `2.5.5`가 있음 | CLI 필요 시 설치. CLI 판·로그인 [미확인] |
| GitHub CLI | GitHub 인증 | `gh` `2.96.0`. `gh auth status --hostname github.com` 종료 코드 1, 기존 인증 무효 | 재로그인 필요 |
| 작업 도우미 | 접수·상태·화면 도구 | `C:\agents`에 `dispatch.ps1`, `gui.ps1`, `status.ps1`, `worker.ps1`. `C:\agents\tools`에 `keys.ps1`, `monitors.ps1`, `shot.ps1` | 파일 확인 |
| 기존 일감 용량 | 임시 worktree 생성 전 파일 길이 합계 | `C:\dev\wt` 4,058,692,586바이트, `C:\agents\runs` 3,966,341,273바이트. 재귀 집계 오류 0건 | 측정 완료 |
| Snipaste | 실행 여부와 설정 위치 | 프로세스 1개 실행 중. 실행 파일 옆에 `$env:USERPROFILE\Downloads\Snipaste-2.11.3-x64 (1)\config.ini` 확인 | 실행 중 |
| 단축키 | `F1`, `F3`, `Shift+F1`, `Ctrl+F1` 점유 여부 | 이번 점검은 프로세스와 설정 파일 위치만 조회했다. 이전 실기에서는 시험 사본의 `F1`·`F3`을 바꾼 뒤에도 `Shift+F1`·`Ctrl+F1` 등록이 실패했다. [Windows 실기 기록](../qa/2026-11-29/win-visuals.md) | 현재 네 키의 점유 앱 [미확인] |

## Windows에서 새로 시작할 때

1. 기본 저장소에서 최신 작업을 이어가려면 `git -C C:\dev\screen-ink status -sb`로 상태를 보고, 계속 깨끗하고 원격보다 뒤에만 있으면 `git -C C:\dev\screen-ink pull --ff-only origin feat/foundation`을 실행한다.
2. GitHub CLI를 쓰려면 Windows에서 `gh auth login --hostname github.com --web`으로 로그인한다. 이 PC에서 인증 상태를 조회할 때는 `gh auth status --hostname github.com`을 쓴다.
3. Antigravity를 터미널에서 쓸 경우에만 Windows PowerShell에서 공식 설치 명령 `irm https://antigravity.google/cli/install.ps1 | iex`를 실행한다. 새 터미널에서 `agy --version`을 확인하고 `agy`로 첫 로그인을 진행한다. [Google Antigravity CLI 설치 안내](https://antigravity.google/docs/getting-started?tab=cli)
4. SSH에서 Codex를 바로 열려면 아래 명령을 쓴다. 앱 갱신으로 실행 파일의 상위 폴더 이름이 바뀔 수 있다.

   ```powershell
   $codex = Get-ChildItem "$env:LOCALAPPDATA\OpenAI\Codex\bin\*\codex.exe" -File |
       Sort-Object LastWriteTime -Descending | Select-Object -First 1
   & $codex.FullName
   ```

## 빌드 검사

`origin/feat/foundation`의 `e6a7ad5a1530702e9ecee4c9ab4f97898c8a346c`를 `C:\dev\wt\X12-envcheck`에 분리해 검사했다.

| 항목 | 기대 | 실제 | 판정 |
|---|---|---|---|
| `npm.cmd ci` | 잠금 파일로 의존성 설치 | 08:08:47 시작, 6초, 종료 코드 0. 패키지 85개 추가 | 통과 |
| `cargo check -p tauri-plugin-screen-ink -j 1` | Windows 네이티브 플러그인 컴파일 검사 | 08:08:53 시작, 3분 46초, 종료 코드 0. `ink-platform-windows` 포함 | 통과 |
| 릴리스 실행 파일·설치본·서명·화면 | 배포와 실기 확인 | 이번 검사에서는 미실행 | [미확인] |

검사 뒤 Tauri 자동 생성 권한 파일 34개가 변경으로 표시됐다. 줄 끝 차이를 제외한 HEAD 대비 내용 차이는 0건이었다. 08:13:32에 이번 임시 폴더와 Git worktree 등록이 모두 제거됐음을 확인했다.


## 갱신(2026-11-30 08:25)

사용자가 Snipaste를 끄고(작업 노드 실행 중 0개 확인), `git pull`, `gh` 로그인, Antigravity 연결을 마쳤다. 위 표의 `gh` 재로그인 필요·`agy` 없음·Snipaste 실행 중 줄은 이 갱신으로 대체한다(작업 노드 `C:\dev\screen-ink` 로컬 브랜치는 08:24에 아직 192커밋 뒤 — 필요하면 그 노드에서도 pull).
