# Windows 시스템 확대기(WC_MAGNIFIER)의 '부드럽게 그리기'가 이 PC에서 실제로 먹는지 잰다.
# 앱 없이 돈다. 관리자 권한이 필요 없고, 끝나면 아무것도 남기지 않는다.
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\win-magnifier-smoothing-check.ps1
# 화면에 1px 세로선 무늬와 확대 창이 몇 초 동안 뜬다(로그인한 화면에서 실행).
# 결과: 배율별로 '부드럽게 끔/켬'의 선마다 획 진하기 변동(%). 켬이 1% 안팎이면 효과 있음,
# 끔과 같으면(약 33%) 이 Windows에서는 효과 없음(최근접 확대 그대로).
# 이 측정은 화면 캡처(= 녹화·화상회의 공유에 찍히는 모습) 기준이다.
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public static class MagCheck {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
  [DllImport("Magnification.dll")] public static extern bool MagInitialize();
  [DllImport("Magnification.dll")] public static extern bool MagUninitialize();
  [DllImport("Magnification.dll")] public static extern bool MagSetWindowSource(IntPtr h, RECT r);
  [DllImport("Magnification.dll")] public static extern bool MagSetWindowTransform(IntPtr h, float[] m);
  [DllImport("kernel32.dll", CharSet = CharSet.Ansi)] public static extern IntPtr GetProcAddress(IntPtr m, string name);
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr GetModuleHandle(string name);
  [UnmanagedFunctionPointer(CallingConvention.StdCall)] public delegate bool SetSmoothing(IntPtr h, bool on);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr CreateWindowEx(int ex, string cls, string name, int style, int x, int y, int w, int h, IntPtr parent, IntPtr menu, IntPtr inst, IntPtr p);
  [DllImport("user32.dll")] public static extern bool InvalidateRect(IntPtr h, IntPtr r, bool erase);
  [DllImport("user32.dll")] public static extern IntPtr GetDC(IntPtr h);
  [DllImport("user32.dll")] public static extern int ReleaseDC(IntPtr h, IntPtr dc);
  [DllImport("gdi32.dll")] public static extern bool BitBlt(IntPtr dst, int x, int y, int w, int h, IntPtr src, int sx, int sy, uint rop);
}
'@
[MagCheck]::SetProcessDpiAwarenessContext([IntPtr](-4)) | Out-Null
Add-Type -AssemblyName System.Windows.Forms, System.Drawing

function Pump([int]$ms) { $sw = [Diagnostics.Stopwatch]::StartNew(); while ($sw.ElapsedMilliseconds -lt $ms) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 4 } }
function NewForm([int]$x, [int]$y, [int]$w, [int]$h) {
  $f = New-Object Windows.Forms.Form
  $f.FormBorderStyle = 'None'; $f.StartPosition = 'Manual'; $f.TopMost = $true; $f.ShowInTaskbar = $false; $f.AutoScaleMode = 'None'
  $f.Location = New-Object Drawing.Point($x, $y); $f.ClientSize = New-Object Drawing.Size($w, $h); $f
}
# 확대 창 한 줄(가운데)을 잡아 1px 선마다의 잉크량 변동계수를 구한다
function InkVariation([int]$x, [int]$y, [int]$w) {
  $b = New-Object Drawing.Bitmap $w, 1; $g = [Drawing.Graphics]::FromImage($b); $hdc = $g.GetHdc(); $sdc = [MagCheck]::GetDC([IntPtr]::Zero)
  [MagCheck]::BitBlt($hdc, 0, 0, $w, 1, $sdc, $x, $y, [uint32]0x40CC0020) | Out-Null
  [MagCheck]::ReleaseDC([IntPtr]::Zero, $sdc) | Out-Null; $g.ReleaseHdc($hdc); $g.Dispose()
  $inks = New-Object Collections.Generic.List[double]; $acc = 0.0; $inRun = $false
  for ($i = 0; $i -lt $w; $i++) {
    $c = $b.GetPixel($i, 0); $v = 0.299 * $c.R + 0.587 * $c.G + 0.114 * $c.B
    if ($v -lt 250) { $acc += (255 - $v) / 255; $inRun = $true } elseif ($inRun) { $inks.Add($acc); $acc = 0.0; $inRun = $false }
  }
  $b.Dispose()
  if ($inks.Count -lt 10) { return $null }
  $a = $inks.GetRange(1, $inks.Count - 2); $mu = ($a | Measure-Object -Average).Average
  $sd = [Math]::Sqrt((($a | ForEach-Object { ($_ - $mu) * ($_ - $mu) }) | Measure-Object -Average).Average)
  [Math]::Round(100 * $sd / $mu, 1)
}

if (-not [MagCheck]::MagInitialize()) { throw 'MagInitialize 실패' }
$mod = [MagCheck]::GetModuleHandle('magnification.dll')
$proc = [MagCheck]::GetProcAddress($mod, 'MagSetLensUseBitmapSmoothing')
$setSmooth = $null
if ($proc -ne [IntPtr]::Zero) { $setSmooth = [Runtime.InteropServices.Marshal]::GetDelegateForFunctionPointer($proc, [MagCheck+SetSmoothing]) }

$scr = [Windows.Forms.Screen]::PrimaryScreen.Bounds
$px = $scr.X + 100; $py = $scr.Y + 100
$bmp = New-Object Drawing.Bitmap 1000, 200
$g = [Drawing.Graphics]::FromImage($bmp); $g.Clear([Drawing.Color]::White)
for ($x = 10; $x -le 990; $x += 17) { $g.FillRectangle([Drawing.Brushes]::Black, $x, 0, 1, 200) }
$g.Dispose()
$pattern = NewForm $px $py 1000 200
$pb = New-Object Windows.Forms.PictureBox; $pb.Image = $bmp; $pb.Dock = 'Fill'; $pattern.Controls.Add($pb); $pattern.Show()
$host_ = NewForm $px ($py + 260) 1100 200; $host_.Show(); Pump 300
$mag = [MagCheck]::CreateWindowEx(0, 'Magnifier', 'smoothing check', 0x50000000, 0, 0, 1100, 200, $host_.Handle, [IntPtr]::Zero, [MagCheck]::GetModuleHandle($null), [IntPtr]::Zero)
if ($mag -eq [IntPtr]::Zero) { throw 'WC_MAGNIFIER 생성 실패' }

$os = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
"Windows {0} (빌드 {1}.{2}) / 부드럽게 그리기 함수: {3}" -f $os.DisplayVersion, $os.CurrentBuild, $os.UBR, $(if ($setSmooth) { '있음' } else { '없음' })
$rows = @()
try {
  foreach ($s in 1.2, 1.25, 1.5, 2.0) {
    [MagCheck]::MagSetWindowTransform($mag, [single[]]@($s, 0, 0, 0, $s, 0, 0, 0, 1)) | Out-Null
    $src = New-Object MagCheck+RECT; $src.L = $px; $src.T = $py; $src.R = $px + [int](1100 / $s); $src.B = $py + [int](200 / $s)
    [MagCheck]::MagSetWindowSource($mag, $src) | Out-Null
    [MagCheck]::InvalidateRect($mag, [IntPtr]::Zero, $false) | Out-Null; Pump 700
    $r = [ordered]@{ '배율' = $s }
    foreach ($on in $false, $true) {
      if ($setSmooth) { $setSmooth.Invoke($mag, $on) | Out-Null }
      [MagCheck]::InvalidateRect($mag, [IntPtr]::Zero, $false) | Out-Null; Pump 400
      $r[$(if ($on) { '켬 변동(%)' } else { '끔 변동(%)' })] = InkVariation $px ($py + 360) 1100
    }
    $rows += New-Object PSObject -Property $r
  }
} finally {
  $host_.Close(); $pattern.Close(); $bmp.Dispose(); [MagCheck]::MagUninitialize() | Out-Null
}
$rows | Format-Table -AutoSize | Out-String
$frac = $rows | Where-Object { $_.'배율' -ne 2.0 }
if (-not $setSmooth) { '판정: 이 Windows에는 부드럽게 그리기 함수가 없다(최근접 확대).' }
elseif (($frac | Where-Object { $_.'켬 변동(%)' -lt 5 }).Count -eq $frac.Count) { '판정: 부드럽게 그리기가 캡처에도 적용된다(분수 배율 획 진하기 고름).' }
else { '판정: 부드럽게 그리기가 캡처에는 적용되지 않는다(분수 배율에서 최근접 확대 그대로).' }
