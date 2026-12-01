#requires -Version 5.1
$ErrorActionPreference = 'Stop'

if (-not ('ScreenInk.Bench.Input' -as [type])) {
    Add-Type -ReferencedAssemblies System.Drawing,System.Windows.Forms -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Security.Principal;
using System.Threading;
using System.Windows.Forms;

namespace ScreenInk.Bench {
    public static class Input {
        [StructLayout(LayoutKind.Sequential)]
        struct MouseInput { public int x, y, data; public uint flags, time; public UIntPtr extra; }
        [StructLayout(LayoutKind.Sequential)]
        struct KeyInput { public ushort vk, scan; public uint flags, time; public UIntPtr extra; }
        [StructLayout(LayoutKind.Explicit)]
        struct Payload {
            [FieldOffset(0)] public MouseInput mouse;
            [FieldOffset(0)] public KeyInput key;
        }
        [StructLayout(LayoutKind.Sequential)]
        struct NativeInput { public uint type; public Payload payload; }

        [DllImport("user32", SetLastError=true)] static extern uint SendInput(uint count, ref NativeInput input, int size);
        [DllImport("user32", SetLastError=true)] static extern bool SetProcessDpiAwarenessContext(IntPtr context);
        [DllImport("user32")] static extern IntPtr GetDpiAwarenessContextForProcess(IntPtr process);
        [DllImport("user32")] static extern IntPtr GetThreadDpiAwarenessContext();
        [DllImport("user32")] static extern bool AreDpiAwarenessContextsEqual(IntPtr a, IntPtr b);
        [DllImport("user32")] static extern int GetSystemMetrics(int index);
        [DllImport("user32")] static extern IntPtr MonitorFromPoint(Point p, uint flags);
        [DllImport("user32")] static extern IntPtr WindowFromPoint(Point p);
        [DllImport("user32")] static extern IntPtr GetForegroundWindow();
        [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
        [DllImport("user32")] static extern uint MapVirtualKey(uint vk, uint mode);
        [DllImport("kernel32")] static extern void SetLastError(uint error);
        [DllImport("kernel32")] static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
        [DllImport("kernel32")] static extern bool CloseHandle(IntPtr handle);
        [DllImport("advapi32")] static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);
        [DllImport("advapi32")] static extern bool GetTokenInformation(IntPtr token, int kind, IntPtr buffer, int size, out int needed);

        static readonly IntPtr perMonitorV2 = new IntPtr(-4);
        static readonly int inputSize = Marshal.SizeOf(typeof(NativeInput));
        // 실기 시험에서만 지정한다. 각 입력 직전에 대상 창과 포커스를 검사한다.
        [ThreadStatic] public static Action<string, Point> BeforeSend;

        public static void Initialize() {
            using (Process current = Process.GetCurrentProcess()) {
                if (!AreDpiAwarenessContextsEqual(GetDpiAwarenessContextForProcess(current.Handle), perMonitorV2)
                    && !SetProcessDpiAwarenessContext(perMonitorV2)) {
                    int error = Marshal.GetLastWin32Error();
                    throw new Win32Exception(error, "프로세스 DPI를 Per-Monitor V2로 설정할 수 없습니다. 새 powershell.exe -NoProfile에서 실행하세요. GetLastError=" + error);
                }
            }
            if (!AreDpiAwarenessContextsEqual(GetThreadDpiAwarenessContext(), perMonitorV2))
                throw new InvalidOperationException("현재 입력 스레드의 DPI가 Per-Monitor V2가 아닙니다.");
        }

        // TokenIntegrityLevel의 SID에서 마지막 하위 권한(무결성 수준)을 읽는다.
        static int IntegrityLevel(IntPtr token) {
            int size;
            GetTokenInformation(token, 25, IntPtr.Zero, 0, out size);
            if (size == 0) return -1;
            IntPtr buffer = Marshal.AllocHGlobal(size);
            try {
                if (!GetTokenInformation(token, 25, buffer, size, out size)) return -1;
                IntPtr sid = Marshal.ReadIntPtr(buffer);
                int count = Marshal.ReadByte(sid, 1);
                return count == 0 ? -1 : Marshal.ReadInt32(sid, 8 + (count - 1) * 4);
            } finally { Marshal.FreeHGlobal(buffer); }
        }

        static string DiagnoseUipi(string kind, Point point) {
            IntPtr window = kind == "키" ? GetForegroundWindow() :
                WindowFromPoint(kind == "이동" ? point : Cursor.Position);
            uint pid;
            GetWindowThreadProcessId(window, out pid);
            IntPtr process = OpenProcess(0x1000, false, pid);
            if (process != IntPtr.Zero) {
                try {
                    IntPtr token;
                    if (OpenProcessToken(process, 8, out token)) {
                        try {
                            using (WindowsIdentity current = WindowsIdentity.GetCurrent()) {
                                int from = IntegrityLevel(current.Token), to = IntegrityLevel(token);
                                if (from >= 0 && to >= 0) {
                                    if (to > from) return "대상 창의 무결성 수준이 더 높습니다. UIPI 차단이 의심됩니다.";
                                    return "대상 창의 무결성 수준이 같거나 낮습니다. UIPI 차단을 뒷받침하는 수준 차이가 없습니다.";
                                }
                            }
                        } finally { CloseHandle(token); }
                    }
                } finally { CloseHandle(process); }
            }
            return "대상 창의 무결성 수준을 조회할 수 없어 UIPI 차단 여부를 판별할 수 없습니다.";
        }

        static void Send(NativeInput input, string kind, Point point) {
            if (BeforeSend != null) BeforeSend(kind, point);
            SetLastError(0);
            uint sent = SendInput(1, ref input, inputSize);
            if (sent != 1) {
                int error = Marshal.GetLastWin32Error();
                throw new Win32Exception(error, String.Format("{0} 전송 실패({1}/1), GetLastError={2}. {3}",
                    kind, sent, error, DiagnoseUipi(kind, point)));
            }
        }

        static NativeInput Mouse(uint flags, int data) {
            NativeInput input = new NativeInput();
            input.payload.mouse.flags = flags;
            input.payload.mouse.data = data;
            return input;
        }

        static int Normalize(int value, int origin, int length) {
            // 음수 원점도 고려해 해당 물리 픽셀을 나타내는 정규화 구간의 중앙을 택한다.
            return (int)(((2L * (value - (long)origin) + 1) * 32768) / length);
        }

        static void CheckPoint(Point p) {
            if (MonitorFromPoint(p, 0) == IntPtr.Zero)
                throw new ArgumentOutOfRangeException("p", "모니터 밖의 물리 좌표입니다. " + p);
        }

        public static void Move(Point p) {
            CheckPoint(p);
            // 이동 | 절대 좌표 | 가상 데스크톱 | 이동 메시지 병합 방지
            NativeInput input = Mouse(0x0001 | 0x8000 | 0x4000 | 0x2000, 0);
            input.payload.mouse.x = Normalize(p.X, GetSystemMetrics(76), GetSystemMetrics(78));
            input.payload.mouse.y = Normalize(p.Y, GetSystemMetrics(77), GetSystemMetrics(79));
            Send(input, "이동", p);
        }

        public static void Button(string button, bool down) {
            uint flag;
            switch (button.ToLowerInvariant()) {
                case "left": flag = 2; break;
                case "right": flag = 8; break;
                case "middle": flag = 32; break;
                default: throw new ArgumentException("버튼은 left, right, middle 중 하나여야 합니다.");
            }
            Send(Mouse(down ? flag : flag << 1, 0), "마우스", Point.Empty);
        }

        public static void Hold(string button, int ms) {
            if (ms < 0) throw new ArgumentException("유지 시간은 0 이상이어야 합니다.");
            Button(button, true);
            try { if (ms > 0) Thread.Sleep(ms); }
            finally { Button(button, false); }
        }

        public static void Wheel(int delta, bool horizontal) {
            Send(Mouse(horizontal ? 0x1000u : 0x0800u, delta), "마우스", Point.Empty);
        }

        public static void Drag(Point[] points, int[] intervals, string button) {
            if (points.Length < 2 || (intervals.Length != 1 && intervals.Length != points.Length - 1))
                throw new ArgumentException("두 점 이상과 공통 간격 하나 또는 구간별 간격이 필요합니다.");
            foreach (Point p in points) CheckPoint(p);
            foreach (int ms in intervals)
                if (ms < 0) throw new ArgumentException("점 사이의 간격은 0 이상이어야 합니다.");
            Move(points[0]);
            Button(button, true);
            try {
                for (int i = 1; i < points.Length; i++) {
                    int ms = intervals.Length == 1 ? intervals[0] : intervals[i - 1];
                    if (ms > 0) Thread.Sleep(ms);
                    Move(points[i]);
                }
            } finally { Button(button, false); }
        }

        static void Keyboard(ushort vk, ushort scan, uint flags) {
            NativeInput input = new NativeInput();
            input.type = 1;
            input.payload.key.vk = vk;
            input.payload.key.scan = scan;
            input.payload.key.flags = flags;
            Send(input, "키", Point.Empty);
        }

        public static void Key(int vk, bool down) {
            if (vk < 1 || vk > 254) throw new ArgumentException("가상 키 코드는 1~254여야 합니다.");
            uint scan = MapVirtualKey((uint)vk, 4);
            // 탐색 키는 숫자 패드와 스캔 코드를 공유한다. 키보드 레이아웃에 따라
            // MapVirtualKey가 접두사를 생략해도 독립된 탐색 키에는 E0를 지정한다.
            bool extended = (scan >> 8) == 0xE0 || (vk >= 0x21 && vk <= 0x28) ||
                vk == (int)Keys.Insert || vk == (int)Keys.Delete || vk == (int)Keys.NumLock ||
                vk == (int)Keys.RControlKey || vk == (int)Keys.RMenu;
            Keyboard((ushort)vk, (ushort)(scan & 255), (extended ? 1u : 0u) | (down ? 0u : 2u));
        }

        static int KeyCode(string name) {
            string key = name.Trim().ToUpperInvariant();
            switch (key) {
                case "CTRL": return (int)Keys.ControlKey;
                case "SHIFT": return (int)Keys.ShiftKey;
                case "ALT": return (int)Keys.Menu;
                case "WIN": return (int)Keys.LWin;
                case "ESC": return (int)Keys.Escape;
            }
            if (key.Length == 1 && key[0] >= '0' && key[0] <= '9') return key[0];
            Keys parsed;
            if (!Enum.TryParse<Keys>(key, true, out parsed) || !Enum.IsDefined(typeof(Keys), parsed)
                || key.Contains(",") || (int)parsed < 1 || (int)parsed > 254)
                throw new ArgumentException("인식할 수 없는 키 이름입니다. " + name);
            return (int)parsed;
        }

        public static void Chord(string chord, int holdMs) {
            if (holdMs < 0) throw new ArgumentException("유지 시간은 0 이상이어야 합니다.");
            string[] names = chord.Split('+');
            List<int> keys = new List<int>();
            foreach (string name in names) {
                int vk = KeyCode(name);
                if (keys.Contains(vk)) throw new ArgumentException("단축키에 같은 키가 두 번 들어 있습니다.");
                if (keys.Count < names.Length - 1 && vk != 16 && vk != 17 && vk != 18 && vk != 91)
                    throw new ArgumentException("주 키는 단축키의 마지막에 지정하세요.");
                keys.Add(vk);
            }
            PressChord(keys, 0, holdMs);
        }

        static void PressChord(List<int> keys, int index, int holdMs) {
            Key(keys[index], true);
            try {
                if (index + 1 < keys.Count) PressChord(keys, index + 1, holdMs);
                else if (holdMs > 0) Thread.Sleep(holdMs);
            }
            finally { Key(keys[index], false); }
        }

        public static void Text(string value) {
            // UTF-16 코드 단위 순서대로 보내므로 보조 평면 문자도 대리 쌍을 유지한다.
            foreach (char unit in value) {
                Keyboard(0, unit, 4);
                Keyboard(0, unit, 4 | 2);
            }
        }
    }
}
'@
}
[ScreenInk.Bench.Input]::Initialize()

function ConvertTo-BenchPoint {
    param([string]$Coordinates)
    if ($Coordinates -notmatch '^\s*(-?\d+)\s*,\s*(-?\d+)\s*$') {
        throw "물리 좌표는 x,y 형식이어야 합니다. 받은 값: $Coordinates"
    }
    [Drawing.Point]::new([int]$Matches[1], [int]$Matches[2])
}

function Send-BenchShortcut {
    param([Parameter(Mandatory)][string]$Keys, [ValidateRange(0,2147483647)][int]$HoldMs = 0)
    [ScreenInk.Bench.Input]::Chord($Keys, $HoldMs)
}

Export-ModuleMember -Function ConvertTo-BenchPoint,Send-BenchShortcut
