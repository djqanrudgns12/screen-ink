# Windows 실기 입력 드라이버

저장소 루트에서 Windows PowerShell 5.1로 실행한다. 모듈을 가져올 때 프로세스의 DPI 인식을 Per-Monitor V2로 설정하므로, 이미 다른 DPI 모드로 초기화된 호스트에서는 새 `powershell.exe -NoProfile`을 사용한다.

```powershell
powershell.exe -NoProfile -STA -File .\bench\win\selftest-input.ps1
Get-Help .\bench\win\sendinput.ps1 -Examples
```

자체 시험은 모니터마다 전용 창을 하나씩 열고 물리 좌표, 버튼 순서, 세로·가로 휠, 수식키 상태와 해제, 확장 키, 100점 획, 한글 입력을 확인한다. 획의 첫 점은 왼쪽 버튼 누름 위치이며, 이어지는 99개 이동 메시지의 좌표를 차례로 대조한다. 시험이 끝나면 창을 닫고 성공 시 0, 실패 시 1을 반환한다.

## 좌표와 시간

`-Move`와 `-Drag`에는 가상 데스크톱 기준 물리 픽셀을 전달한다. 예를 들어 주 모니터가 3840×2160이고 오른쪽 모니터의 원점이 (3840, 0)이면 오른쪽 화면의 (100, 200)은 `-Move 3940,200`이다. 왼쪽이나 위에 배치된 모니터는 음수 좌표를 쓸 수 있다.

`-Drag '100,200;110,205;120,210' -IntervalMs 8,16`은 첫 점에서 누르고 8ms 대기 후 둘째 점, 16ms 대기 후 셋째 점으로 이동한 다음 뗀다. 간격 하나를 주면 모든 구간에 적용한다. `-HoldMs 350 -Button right`와 `-HoldSeconds 0.35 -Button right`는 현재 위치에서 오른쪽 버튼을 같은 시간 동안 유지한다.

입력 전송에 실패하면 예외에 전송 건수와 `GetLastError`가 담긴다. Windows는 UIPI 차단의 전용 오류 코드를 제공하지 않아 드라이버가 대상 창과 현재 프로세스의 무결성 수준을 비교한 진단을 덧붙인다. [Microsoft의 SendInput 문서](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-sendinput)

## M1·M6 벤치 전환 방법

다음 단계에서 `bench/m1-overlay.ps1`과 `bench/m6-zoom.ps1`의 `BenchKey.Native` 선언과 `Send-Hotkey` 구현을 아래 호출로 교체한다. 각 스크립트의 `param(...)` 직후, 화면 정보를 읽기 전에 모듈을 가져온다.

```powershell
Import-Module (Join-Path $PSScriptRoot 'win\SendInput.psm1')
function Send-Hotkey([string]$spec) {
    Send-BenchShortcut -Keys $spec -HoldMs 30
}
```

기본값과 벤치 호출 인수의 표기는 아래처럼 옮긴다. 기존 호출의 축약 표기를 계속 지원해야 한다면 `Send-Hotkey`에서 먼저 새 표기로 변환한다.

| 적용 대상 | 기존 표기 | 새 표기 |
| --- | --- | --- |
| M1 캡처 | `{F1}` | `F1` |
| M6 확대 | `%2` | `Alt+2` |
| 사용자 지정 예시 | `^%{F1}` | `Ctrl+Alt+F1` |

위 호출의 30ms는 주 키를 눌렀다 떼기까지의 시간이다. 두 벤치의 반복 루프에 있는 `$HoldMs`와 `$GapMs`는 단축키 입력 사이의 대기 시간이다.
