#requires -Version 5.1
# 실행: powershell.exe -NoProfile -STA -File .\bench\win\selftest-input.ps1
$ErrorActionPreference = 'Stop'
$driver = Join-Path $PSScriptRoot 'sendinput.ps1'
$rows = [Collections.Generic.List[object]]::new()
$windows = [Collections.Generic.List[object]]::new()

function Add-Result([string]$name, [bool]$passed, [string]$observed) {
    $rows.Add([pscustomobject]@{
        모니터 = $monitor; 검사 = $name; 결과 = @('실패','통과')[[int]$passed]; 실측 = $observed
    })
}

try {
    Import-Module (Join-Path $PSScriptRoot 'SendInput.psm1')
    if (-not ('ScreenInk.Bench.ProbeWindow' -as [type])) {
        Add-Type -ReferencedAssemblies System.Drawing,System.Windows.Forms -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Windows.Forms;

namespace ScreenInk.Bench {
    public class ProbeWindow : Form, IMessageFilter {
        [StructLayout(LayoutKind.Sequential)]
        struct GuiInfo {
            public int size, flags;
            public IntPtr active, focus, capture, menu, move, caret;
            public Rectangle caretRect;
        }
        [DllImport("user32")] static extern IntPtr WindowFromPoint(Point p);
        [DllImport("user32")] static extern IntPtr GetForegroundWindow();
        [DllImport("user32", SetLastError=true)] static extern bool GetGUIThreadInfo(uint id, ref GuiInfo info);
        [DllImport("user32", SetLastError=true)] static extern bool GetCursorPos(out Point p);
        [DllImport("user32")] static extern short GetAsyncKeyState(int vk);
        [DllImport("user32")] public static extern uint GetDpiForWindow(IntPtr window);
        [DllImport("user32")] static extern bool RegisterHotKey(IntPtr window, int id, uint modifiers, uint vk);
        [DllImport("user32")] static extern bool UnregisterHotKey(IntPtr window, int id);

        public readonly TextBox Editor = new TextBox();
        public readonly List<string> Buttons = new List<string>();
        public readonly List<int> Vertical = new List<int>(), Horizontal = new List<int>();
        public readonly List<Point> Stroke = new List<Point>();
        public Keys ChordModifiers;
        public bool ChordReceived;
        public readonly List<string> Extended = new List<string>();
        public bool Activating;
        public Action<string, Point> InputGuard { get { return Guard; } }

        public ProbeWindow(Screen screen) {
            Text = "입력 드라이버 실기 시험";
            StartPosition = FormStartPosition.Manual;
            FormBorderStyle = FormBorderStyle.None;
            AutoScaleMode = AutoScaleMode.None;
            TopMost = true;
            ShowInTaskbar = false;
            Rectangle area = screen.WorkingArea;
            Bounds = new Rectangle(area.Left + (area.Width-400)/2, area.Top + (area.Height-240)/2, 400, 240);
            Editor.SetBounds(16, 16, 360, 28);
            Controls.Add(Editor);
            Application.AddMessageFilter(this);
        }

        protected override void Dispose(bool disposing) {
            if (disposing) Application.RemoveMessageFilter(this);
            base.Dispose(disposing);
        }

        public static Point CursorPoint() {
            Point p;
            if (!GetCursorPos(out p)) throw new Win32Exception(Marshal.GetLastWin32Error(), "물리 커서 위치 조회 실패");
            return p;
        }

        public static void CheckIdle() {
            foreach (int vk in new int[] {1, 2, 4, 5, 6, 16, 17, 18, 91, 92})
                if (GetAsyncKeyState(vk) < 0) throw new InvalidOperationException("마우스 버튼 또는 수식키가 이미 눌려 있습니다.");
        }

        public void CheckChordAvailable() {
            // 다른 앱이 등록한 전역 단축키를 시험 중 호출하지 않도록 확인한다.
            if (!RegisterHotKey(Handle, 1, 2 | 4, (uint)Keys.F24))
                throw new InvalidOperationException("시험용 Ctrl+Shift+F24를 다른 창이 사용 중입니다.");
            if (!UnregisterHotKey(Handle, 1)) throw new InvalidOperationException("시험용 단축키 등록 해제 실패");
        }

        public void Guard(string kind, Point destination) {
            Application.DoEvents();
            GuiInfo info = new GuiInfo();
            info.size = Marshal.SizeOf(typeof(GuiInfo));
            if (IsDisposed || !GetGUIThreadInfo(0, ref info))
                throw new InvalidOperationException("입력 대상 창을 확인할 수 없습니다.");
            if (info.capture != IntPtr.Zero && info.capture != Handle)
                throw new InvalidOperationException("다른 창이 마우스를 캡처 중입니다.");
            if ((!Activating || kind == "키") && GetForegroundWindow() != Handle)
                throw new InvalidOperationException("시험 창이 전경 창이 아닙니다.");
            if (kind == "키") {
                if (info.focus != Editor.Handle) throw new InvalidOperationException("시험 입력란이 키보드 포커스를 잃었습니다.");
            } else {
                Point p = kind == "이동" ? destination : CursorPoint();
                if (WindowFromPoint(p) != Handle)
                    throw new InvalidOperationException("시험 창의 빈 영역을 벗어난 마우스 입력입니다. " + p);
            }
        }

        public bool PreFilterMessage(ref Message m) {
            if (m.HWnd != Handle && m.HWnd != Editor.Handle) return false;
            int w = unchecked((int)m.WParam.ToInt64()), l = unchecked((int)m.LParam.ToInt64());
            Point p = new Point((short)l, (short)(l >> 16));
            switch (m.Msg) {
                // 같은 위치의 두 번째 누름은 Windows가 두 번 클릭 메시지로 배달한다.
                case 0x203: case 0x201: Buttons.Add("왼쪽↓"); Stroke.Add(PointToScreen(p)); break;
                case 0x202: Buttons.Add("왼쪽↑"); break;
                case 0x206: case 0x204: Buttons.Add("오른쪽↓"); break;
                case 0x205: Buttons.Add("오른쪽↑"); break;
                case 0x209: case 0x207: Buttons.Add("가운데↓"); break;
                case 0x208: Buttons.Add("가운데↑"); break;
                case 0x200: if ((w & 1) != 0) Stroke.Add(PointToScreen(p)); break;
                case 0x20A: Vertical.Add((short)(w >> 16)); break;
                case 0x20E: Horizontal.Add((short)(w >> 16)); break;
                case 0x100:
                    if (m.HWnd == Editor.Handle && w == (int)Keys.F24) {
                        ChordReceived = true;
                        ChordModifiers = Control.ModifierKeys;
                    }
                    goto case 0x101;
                case 0x101:
                    if (w == (int)Keys.Home && (l & (1 << 24)) != 0)
                        Extended.Add(m.Msg == 0x100 ? "누름" : "뗌");
                    break;
            }
            return false;
        }
    }
}
'@
    }

    function Sync-Window {
        # 비동기로 배달되는 마지막 메시지까지 처리한다.
        $timer = [Diagnostics.Stopwatch]::StartNew()
        do {
            [Windows.Forms.Application]::DoEvents()
            Start-Sleep -Milliseconds 5
        } while ($timer.ElapsedMilliseconds -lt 80)
    }

    $screens = @([Windows.Forms.Screen]::AllScreens | Sort-Object @{Expression='Primary';Descending=$true},DeviceName)
    if (!$screens.Count) { throw '실기 시험에 사용할 모니터가 없습니다.' }
    foreach ($screen in $screens) {
        $window = [ScreenInk.Bench.ProbeWindow]::new($screen)
        $windows.Add($window)
        $window.Show()
    }
    Sync-Window

    for ($i = 0; $i -lt $windows.Count; $i++) {
        $window = $windows[$i]
        $screen = $screens[$i]
        $scale = [Math]::Round([ScreenInk.Bench.ProbeWindow]::GetDpiForWindow($window.Handle) * 100 / 96)
        $monitor = '{0}×{1} {2}%' -f $screen.Bounds.Width,$screen.Bounds.Height,$scale
        try {
            [ScreenInk.Bench.ProbeWindow]::CheckIdle()
            if ([Windows.Forms.Screen]::FromHandle($window.Handle).DeviceName -ne $screen.DeviceName) {
                throw '시험 창이 지정한 모니터에 열리지 않았습니다.'
            }
            [ScreenInk.Bench.Input]::BeforeSend = $window.InputGuard
            $target = $window.PointToScreen([Drawing.Point]::new(82,120))
            $window.Activating = $true
            $window.Activate()
            & $driver -Move $target.X,$target.Y
            Sync-Window
            $actual = [ScreenInk.Bench.ProbeWindow]::CursorPoint()
            $match = [Math]::Abs($actual.X-$target.X) -le 1 -and [Math]::Abs($actual.Y-$target.Y) -le 1
            Add-Result '물리 좌표' $match ("목표 {0},{1} / 수신 {2},{3}" -f $target.X,$target.Y,$actual.X,$actual.Y)
            if (!$match) { throw '좌표 검사 실패로 이 창의 입력을 중단합니다.' }
            & $driver -Click left
            Sync-Window
            $window.Activating = $false
            $window.Buttons.Clear()
            foreach ($button in 'left','right') {
                & $driver -Down $button
                & $driver -Up $button
            }
            & $driver -HoldSeconds 0.08 -Button middle
            Sync-Window
            $events = $window.Buttons -join ' '
            Add-Result '버튼 순서' ($events -eq '왼쪽↓ 왼쪽↑ 오른쪽↓ 오른쪽↑ 가운데↓ 가운데↑') $events

            & $driver -Wheel -120
            & $driver -Wheel 240 -Horizontal
            Sync-Window
            $v = $window.Vertical -join ','
            $h = $window.Horizontal -join ','
            Add-Result '휠 델타' ($v -eq '-120' -and $h -eq '240') "세로 $v / 가로 $h"

            $null = $window.Editor.Focus()
            $window.CheckChordAvailable()
            & $driver -Keys 'Ctrl+Shift+F24' -HoldMs 30
            Sync-Window
            $mods = [Windows.Forms.Keys]::Control -bor [Windows.Forms.Keys]::Shift
            $released = [Windows.Forms.Control]::ModifierKeys -eq [Windows.Forms.Keys]::None
            Add-Result '수식키' ($window.ChordReceived -and $window.ChordModifiers -eq $mods -and $released) ("F24 수신 시 {0} / 해제 {1}" -f $window.ChordModifiers,@('실패','확인')[[int]$released])
            & $driver -KeyDown 0x24
            & $driver -KeyUp 0x24
            Sync-Window
            $events = $window.Extended -join '·'
            Add-Result '확장 키' ($events -eq '누름·뗌') "Home $events"

            $window.Stroke.Clear()
            $window.Buttons.Clear()
            $points = @(0..99 | ForEach-Object {
                $window.PointToScreen([Drawing.Point]::new((70 + 2*$_),(150 + ($_ % 12))))
            })
            $path = ($points | ForEach-Object { '{0},{1}' -f $_.X,$_.Y }) -join ';'
            & $driver -Drag $path -IntervalMs 8 -Button left
            Sync-Window
            $count = $window.Stroke.Count
            $last = '없음'
            $match = $count -eq 100 -and ($window.Buttons -join ' ') -eq '왼쪽↓ 왼쪽↑'
            if ($count) { $last = '{0},{1}' -f $window.Stroke[$count-1].X,$window.Stroke[$count-1].Y }
            for ($j = 0; $match -and $j -lt 100; $j++) { $match = $window.Stroke[$j].Equals($points[$j]) }
            Add-Result '100점 끌기' $match ("이동 {0}/99, 끝 {1}" -f ([Math]::Max(0,$count-1)),$last)

            $null = $window.Editor.Focus()
            $window.Editor.Clear()
            & $driver -Text '슉쇽 ABC'
            Sync-Window
            Add-Result '유니코드' ($window.Editor.Text -ceq '슉쇽 ABC') $window.Editor.Text
        } catch {
            Add-Result '실행 중단' $false $_.Exception.Message
        } finally {
            [ScreenInk.Bench.Input]::BeforeSend = $null
        }
    }
} catch {
    $monitor = '준비'
    Add-Result '실행 중단' $false $_.Exception.Message
} finally {
    foreach ($window in $windows) { $window.Dispose() }
}
$rows | Format-Table -AutoSize -Wrap | Out-String -Width 160 | Write-Output
if ($rows.결과 -contains '실패') { exit 1 }
exit 0
