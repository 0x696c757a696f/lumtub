# The HDR check under the window: puts a magenta window behind the app,
# plays a PQ BT.2020 video (the smoke check in lib/app/smoke_check.dart,
# with the display counted as HDR) and takes pictures of the window. It
# passes when the picture went to the visual under the window and the
# video's box shows the video: not magenta (the desktop through a hole
# with nothing under it) and not one flat colour.
#
#   hdr-check.ps1 <lumtub.exe> <video> <output folder>
param([string]$Exe, [string]$Video, [string]$Out)
$ErrorActionPreference = 'Continue'
New-Item -ItemType Directory -Force -Path $Out | Out-Null
$Out = (Resolve-Path $Out).Path

Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class HdrWindow {
  [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
  [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr window, int attribute, out Rect rect, int size);
}
'@
[HdrWindow]::SetProcessDPIAware() | Out-Null

$backdrop = Join-Path $Out 'backdrop.ps1'
@'
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
$form = New-Object Windows.Forms.Form
$form.FormBorderStyle = 'None'
$form.WindowState = 'Maximized'
$form.BackColor = [Drawing.Color]::FromArgb(255, 0, 255)
$form.ShowInTaskbar = $false
[Windows.Forms.Application]::Run($form)
'@ | Set-Content -Path $backdrop
$behind = Start-Process -FilePath powershell -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', $backdrop -PassThru
Start-Sleep -Seconds 4

Write-Output "Windows $([Environment]::OSVersion.Version)"
$env:LUMTUB_SMOKE = Join-Path $Out 'result.json'
$env:LUMTUB_SMOKE_VIDEO = (Resolve-Path $Video).Path
$env:LUMTUB_SMOKE_HDR_SCREEN = '1'
$env:LUMTUB_UNDER_WINDOW = '1'
$app = Start-Process -FilePath $Exe -PassThru -RedirectStandardOutput (Join-Path $Out 'stdout.txt') -RedirectStandardError (Join-Path $Out 'stderr.txt')

# The share of magenta and the brightness spread in the middle of the
# window, where the video's box is.
function Measure-Middle([Drawing.Bitmap]$bitmap) {
  $magenta = 0
  $values = New-Object System.Collections.Generic.List[double]
  for ($i = 0; $i -lt 40; $i++) {
    for ($j = 0; $j -lt 30; $j++) {
      $x = [int]($bitmap.Width * (0.3 + 0.4 * $i / 40))
      $y = [int]($bitmap.Height * (0.35 + 0.3 * $j / 30))
      $c = $bitmap.GetPixel($x, $y)
      if ($c.R -gt 200 -and $c.G -lt 60 -and $c.B -gt 200) { $magenta++ }
      $values.Add(($c.R + $c.G + $c.B) / 765.0)
    }
  }
  $mean = ($values | Measure-Object -Average).Average
  $spread = [Math]::Sqrt((($values | ForEach-Object { ($_ - $mean) * ($_ - $mean) }) | Measure-Object -Average).Average)
  return @{ magenta = $magenta / 1200.0; spread = $spread }
}

$shot = 0
$seen = $false
$clock = [Diagnostics.Stopwatch]::StartNew()
while (-not $app.HasExited -and $clock.Elapsed.TotalSeconds -lt 300) {
  Start-Sleep -Seconds 3
  $app.Refresh()
  $window = $app.MainWindowHandle
  if ($window -eq [IntPtr]::Zero) { continue }
  [HdrWindow]::SetForegroundWindow($window) | Out-Null
  $rect = New-Object HdrWindow+Rect
  [HdrWindow]::DwmGetWindowAttribute($window, 9, [ref]$rect, 16) | Out-Null
  $width = $rect.Right - $rect.Left
  $height = $rect.Bottom - $rect.Top
  if ($width -le 0 -or $height -le 0) { continue }
  $shot++
  $bitmap = New-Object Drawing.Bitmap $width, $height, ([Drawing.Imaging.PixelFormat]::Format24bppRgb)
  $graphics = [Drawing.Graphics]::FromImage($bitmap)
  $graphics.CopyFromScreen($rect.Left, $rect.Top, 0, 0, $bitmap.Size)
  $bitmap.Save((Join-Path $Out ('screen-{0:D2}.png' -f $shot)), [Drawing.Imaging.ImageFormat]::Png)
  $m = Measure-Middle $bitmap
  Write-Output ('screen-{0:D2}: magenta {1:N2}, spread {2:N3}' -f $shot, $m.magenta, $m.spread)
  if ($m.magenta -lt 0.05 -and $m.spread -gt 0.08) { $seen = $true }
  # A coarse map of the window, for reading the layout from the log.
  $cells = for ($r = 0; $r -lt 5; $r++) {
    for ($c = 0; $c -lt 8; $c++) {
      $p = $bitmap.GetPixel([int]($bitmap.Width * ($c + 0.5) / 8), [int]($bitmap.Height * ($r + 0.5) / 5))
      '{0:X2}{1:X2}{2:X2}' -f $p.R, $p.G, $p.B
    }
  }
  Write-Output ($cells -join ' ')
  $graphics.Dispose()
  $bitmap.Dispose()
}
if (-not $app.HasExited) { Stop-Process -Id $app.Id -Force }
Stop-Process -Id $behind.Id -Force -ErrorAction SilentlyContinue
Remove-Item -Force $backdrop -ErrorAction SilentlyContinue
# The portable package keeps its log in userdata next to lumtub.exe.
foreach ($log in (Join-Path (Split-Path $Exe) 'userdata\logs\lumtub.log'), (Join-Path $env:LOCALAPPDATA 'Lumtub\logs\lumtub.log')) {
  if (Test-Path $log) { Copy-Item $log $Out; break }
}

Write-Output '--- result'
Get-Content (Join-Path $Out 'result.json') -ErrorAction SilentlyContinue
Write-Output '--- the HDR path'
Select-String -Path ((Join-Path $Out 'stdout.txt'), (Join-Path $Out 'lumtub.log') | Where-Object { Test-Path $_ }) -Pattern 'DirectOutput|HDR \(|Smoke check' -ErrorAction SilentlyContinue | Select-Object -Last 30 | ForEach-Object { $_.Line }
$result = Get-Content (Join-Path $Out 'result.json') -Raw -ErrorAction SilentlyContinue
$direct = $result -match '"direct":\s*true'
if (-not ($direct -and $seen)) {
  Write-Output "HDR check failed: under the window $direct, video seen $seen"
  exit 1
}
Write-Output 'HDR check passed'
