# The standard range picture under the window: puts a magenta window behind
# the app and plays a standard range video on the watch page twice (the
# smoke check in lib/app/smoke_check.dart, LUMTUB_SMOKE_HOLD seconds of
# playing measured): first as the app does, with the picture in the
# DirectComposition visual under the window (Flutter's drawing in a
# composition visual above it), then with LUMTUB_UNDER_WINDOW=0, with the
# picture in Flutter's texture. Both runs draw a pure green box over the
# middle of the picture (LUMTUB_SMOKE_SENTINEL=1), as the controls are
# drawn. It passes when the first went under the window, its box shows the
# video as the texture does (no more magenta, the desktop through a hole
# with nothing under it, than the texture run; not one flat colour around
# the green box) and the green box shows over that video, and the second
# stayed in the texture. The CPU time and the frames Flutter drew in both
# are printed to compare.
#
#   under-window-check.ps1 <lumtub.exe> <video> <output folder>
param([string]$Exe, [string]$Video, [string]$Out)
$ErrorActionPreference = 'Continue'
New-Item -ItemType Directory -Force -Path $Out | Out-Null
$Out = (Resolve-Path $Out).Path

Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class UnderWindow {
  [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
  [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr window, int attribute, out Rect rect, int size);
}
'@
[UnderWindow]::SetProcessDPIAware() | Out-Null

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

# The share of magenta, the share of the green box and the brightness
# spread of everything else in the middle of the window, where the
# video's box is.
function Measure-Middle([Drawing.Bitmap]$bitmap) {
  $magenta = 0
  $green = 0
  $values = New-Object System.Collections.Generic.List[double]
  for ($i = 0; $i -lt 40; $i++) {
    for ($j = 0; $j -lt 30; $j++) {
      $x = [int]($bitmap.Width * (0.3 + 0.4 * $i / 40))
      $y = [int]($bitmap.Height * (0.35 + 0.3 * $j / 30))
      $c = $bitmap.GetPixel($x, $y)
      if ($c.R -gt 200 -and $c.G -lt 60 -and $c.B -gt 200) { $magenta++ }
      if ($c.R -lt 40 -and $c.G -gt 215 -and $c.B -lt 40) { $green++; continue }
      $values.Add(($c.R + $c.G + $c.B) / 765.0)
    }
  }
  $mean = ($values | Measure-Object -Average).Average
  $spread = [Math]::Sqrt((($values | ForEach-Object { ($_ - $mean) * ($_ - $mean) }) | Measure-Object -Average).Average)
  return @{ magenta = $magenta / 1200.0; green = $green / 1200.0; spread = $spread }
}

# One run; the result.json the smoke check wrote, and the least magenta in
# its frames with a moving picture. What it prints goes to the host, so the
# function returns the table alone.
function Invoke-Run([string]$Name, [string]$UnderWindow) {
  $dir = Join-Path $Out $Name
  New-Item -ItemType Directory -Force -Path $dir | Out-Null
  $env:LUMTUB_SMOKE = Join-Path $dir 'result.json'
  $env:LUMTUB_SMOKE_VIDEO = (Resolve-Path $Video).Path
  $env:LUMTUB_SMOKE_WATCH_PAGE = '1'
  $env:LUMTUB_SMOKE_HOLD = '20'
  $env:LUMTUB_UNDER_WINDOW = $UnderWindow
  $env:LUMTUB_SMOKE_SENTINEL = '1'
  $app = Start-Process -FilePath $Exe -PassThru -RedirectStandardOutput (Join-Path $dir 'stdout.txt') -RedirectStandardError (Join-Path $dir 'stderr.txt')
  $shot = 0
  $least = 1.0
  $covered = $false
  $clock = [Diagnostics.Stopwatch]::StartNew()
  while (-not $app.HasExited -and $clock.Elapsed.TotalSeconds -lt 300) {
    Start-Sleep -Seconds 3
    $app.Refresh()
    $window = $app.MainWindowHandle
    if ($window -eq [IntPtr]::Zero) { continue }
    [UnderWindow]::SetForegroundWindow($window) | Out-Null
    $rect = New-Object UnderWindow+Rect
    [UnderWindow]::DwmGetWindowAttribute($window, 9, [ref]$rect, 16) | Out-Null
    $width = $rect.Right - $rect.Left
    $height = $rect.Bottom - $rect.Top
    if ($width -le 0 -or $height -le 0) { continue }
    $shot++
    $bitmap = New-Object Drawing.Bitmap $width, $height, ([Drawing.Imaging.PixelFormat]::Format24bppRgb)
    $graphics = [Drawing.Graphics]::FromImage($bitmap)
    $graphics.CopyFromScreen($rect.Left, $rect.Top, 0, 0, $bitmap.Size)
    $bitmap.Save((Join-Path $dir ('screen-{0:D2}.png' -f $shot)), [Drawing.Imaging.ImageFormat]::Png)
    $m = Measure-Middle $bitmap
    Write-Host ('{0} screen-{1:D2}: magenta {2:N2}, green {3:N2}, spread {4:N3}' -f $Name, $shot, $m.magenta, $m.green, $m.spread)
    # The least magenta among frames that show a moving picture.
    if ($m.spread -gt 0.08 -and $m.magenta -lt $least) { $least = $m.magenta }
    # Flutter's green box over a moving picture.
    if ($m.spread -gt 0.08 -and $m.green -gt 0.1) { $covered = $true }
    $graphics.Dispose()
    $bitmap.Dispose()
  }
  if (-not $app.HasExited) { Stop-Process -Id $app.Id -Force }
  foreach ($log in (Join-Path (Split-Path $Exe) 'userdata\logs\lumtub.log'), (Join-Path $env:LOCALAPPDATA 'Lumtub\logs\lumtub.log')) {
    if (Test-Path $log) { Copy-Item $log $dir; break }
  }
  Write-Host "--- $Name"
  Select-String -Path ((Join-Path $dir 'stdout.txt'), (Join-Path $dir 'lumtub.log') | Where-Object { Test-Path $_ }) -Pattern 'DirectOutput|Windows: |Smoke check: frames' -ErrorAction SilentlyContinue | Select-Object -Last 20 | ForEach-Object { Write-Host $_.Line }
  $text = Get-Content (Join-Path $dir 'result.json') -Raw -ErrorAction SilentlyContinue
  $result = if ($text) { $text | ConvertFrom-Json } else { $null }
  return @{ result = $result; magenta = $least; covered = $covered }
}

$under = Invoke-Run 'under-window' ''
$texture = Invoke-Run 'texture' '0'
Stop-Process -Id $behind.Id -Force -ErrorAction SilentlyContinue
Remove-Item -Force $backdrop -ErrorAction SilentlyContinue

Write-Output '--- what playing cost (20 s on the watch page)'
foreach ($run in @(@('under the window', $under), @('in the texture', $texture))) {
  $hold = $run[1].result.local.hold
  Write-Output ('{0}: direct {1}, CPU {2}%, Flutter frames {3} (raster {4} ms), played {5} s, output {6}' -f $run[0], $hold.direct, $hold.cpuPercent, $hold.flutterFrames, $hold.rasterMs, $hold.played, $hold.output)
}
$direct = $under.result.local.direct -eq $true -and $under.result.local.hold.shownDirect -eq $true
$textureDirect = $texture.result.local.direct -eq $true
# The picture under the window shows as the texture does: no more of the
# magenta window behind than the texture run, whose middle may take in a
# little of the desktop around a small window.
$seen = $under.magenta -lt 1 -and $under.magenta -le $texture.magenta + 0.02
Write-Output ('magenta in the middle: under the window {0:N2}, in the texture {1:N2}' -f $under.magenta, $texture.magenta)
Write-Output ('green box over the picture: under the window {0}, in the texture {1}' -f $under.covered, $texture.covered)
if (-not ($direct -and $seen -and $under.covered -and $texture.covered -and -not $textureDirect -and $texture.result.local.played)) {
  Write-Output "Under-window check failed: under the window $direct, video seen $seen, controls over it $($under.covered), texture run direct $textureDirect"
  exit 1
}
Write-Output 'Under-window check passed'
