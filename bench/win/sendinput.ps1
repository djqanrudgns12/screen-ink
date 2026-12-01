#requires -Version 5.1
<#
.SYNOPSIS
    가상 데스크톱의 물리 픽셀 좌표로 마우스와 키보드를 조작한다.
.EXAMPLE
    .\sendinput.ps1 -Move 100,200
    .\sendinput.ps1 -Click right
    .\sendinput.ps1 -Down middle
    .\sendinput.ps1 -Up middle
    .\sendinput.ps1 -Wheel -120
    .\sendinput.ps1 -Wheel 240 -Horizontal
.EXAMPLE
    .\sendinput.ps1 -Drag '100,200;110,205;120,210' -IntervalMs 8 -Button left
    .\sendinput.ps1 -Drag '100,200;110,205;120,210' -IntervalMs 8,16 -Button right
    .\sendinput.ps1 -HoldMs 350 -Button left
    .\sendinput.ps1 -HoldSeconds 1.5 -Button middle
.EXAMPLE
    .\sendinput.ps1 -Keys 'Alt+2' -HoldMs 30
    .\sendinput.ps1 -Keys 'Ctrl+Shift+F1'
    .\sendinput.ps1 -Keys F1
    .\sendinput.ps1 -Keys Esc
    .\sendinput.ps1 -KeyDown 0x25
    .\sendinput.ps1 -KeyUp 0x25
    .\sendinput.ps1 -Text '슉쇽 ABC'
.NOTES
    한 번에 한 동작을 지정한다. 클릭·휠·유지는 현재 포인터에서, 키 입력은 현재 포커스에서 실행한다.
    powershell.exe -NoProfile -File로 호출할 때 배열은 '100,200', '8,16'처럼 한 인수로 전달한다.
#>
[CmdletBinding(DefaultParameterSetName='HoldMs',PositionalBinding=$false)]
param(
    [Parameter(Mandatory,ParameterSetName='Move')][string[]]$Move,
    [Parameter(Mandatory,ParameterSetName='Click')][ValidateSet('left','right','middle')][string]$Click,
    [Parameter(Mandatory,ParameterSetName='Down')][ValidateSet('left','right','middle')][string]$Down,
    [Parameter(Mandatory,ParameterSetName='Up')][ValidateSet('left','right','middle')][string]$Up,
    [Parameter(Mandatory,ParameterSetName='Wheel')][int]$Wheel,
    [Parameter(ParameterSetName='Wheel')][switch]$Horizontal,
    [Parameter(Mandatory,ParameterSetName='Drag')][string]$Drag,
    [Parameter(ParameterSetName='Drag')][string[]]$IntervalMs = '8',
    [Parameter(Mandatory,ParameterSetName='HoldMs')][Parameter(ParameterSetName='Keys')]
    [ValidateRange(0,2147483647)][int]$HoldMs,
    [Parameter(Mandatory,ParameterSetName='HoldSeconds')][ValidateRange(0,2147483.647)][double]$HoldSeconds,
    [Parameter(ParameterSetName='Drag')][Parameter(ParameterSetName='HoldMs')][Parameter(ParameterSetName='HoldSeconds')]
    [ValidateSet('left','right','middle')][string]$Button = 'left',
    [Parameter(Mandatory,ParameterSetName='KeyDown')][int]$KeyDown,
    [Parameter(Mandatory,ParameterSetName='KeyUp')][int]$KeyUp,
    [Parameter(Mandatory,ParameterSetName='Keys')][string]$Keys,
    [Parameter(Mandatory,ParameterSetName='Text')][AllowEmptyString()][string]$Text
)
$ErrorActionPreference = 'Stop'
Import-Module (Join-Path $PSScriptRoot 'SendInput.psm1')
switch ($PSCmdlet.ParameterSetName) {
    'Move' { [ScreenInk.Bench.Input]::Move((ConvertTo-BenchPoint ($Move -join ','))) }
    'Click' { [ScreenInk.Bench.Input]::Hold($Click, 0) }
    'Down' { [ScreenInk.Bench.Input]::Button($Down, $true) }
    'Up' { [ScreenInk.Bench.Input]::Button($Up, $false) }
    'Wheel' { [ScreenInk.Bench.Input]::Wheel($Wheel, $Horizontal.IsPresent) }
    'Drag' {
        $points = foreach ($pair in $Drag.Split(';')) { ConvertTo-BenchPoint $pair }
        $delays = foreach ($item in (($IntervalMs -join ',').Split(','))) {
            if ($item -notmatch '^\s*\d+\s*$') { throw "점 간격은 0 이상의 밀리초 정수여야 합니다. 받은 값: $item" }
            [int]$item
        }
        [ScreenInk.Bench.Input]::Drag([Drawing.Point[]]@($points), [int[]]@($delays), $Button)
    }
    'HoldMs' { [ScreenInk.Bench.Input]::Hold($Button, $HoldMs) }
    'HoldSeconds' { [ScreenInk.Bench.Input]::Hold($Button, [int][Math]::Round($HoldSeconds * 1000)) }
    'KeyDown' { [ScreenInk.Bench.Input]::Key($KeyDown, $true) }
    'KeyUp' { [ScreenInk.Bench.Input]::Key($KeyUp, $false) }
    'Keys' { Send-BenchShortcut $Keys -HoldMs $HoldMs }
    'Text' { [ScreenInk.Bench.Input]::Text($Text) }
}
