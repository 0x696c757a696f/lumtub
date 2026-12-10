# Leaving 铺满窗口 (fill window) with the mouse after dragging the window by
# its picture: the smoke check (lib/app/smoke_check.dart) plays a video on
# the watch page and lets it fill the window; this script then drags the
# picture with the real mouse, which moves the window through the system's
# move loop, and right-clicks the picture, which should bring the page
# back. The move loop takes the button's release, so without
# AppWindow._releaseInView Flutter keeps the left button pressed and never
# sees the right click.
#
#   fill-window-check.ps1 <lumtub.exe> <video> <output folder>
param([string]$Exe, [string]$Video, [string]$Out)
$ErrorActionPreference = 'Continue'
New-Item -ItemType Directory -Force -Path $Out | Out-Null
$Out = (Resolve-Path $Out).Path

Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class FillWindow {
  [StructLayout(LayoutKind.Sequential)] public struct Rect { public int Left, Top, Right, Bottom; }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Rect rect);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, int dx, int dy, uint data, UIntPtr extra);
}
'@
[FillWindow]::SetProcessDPIAware() | Out-Null
$leftDown = 0x2; $leftUp = 0x4; $rightDown = 0x8; $rightUp = 0x10

function Save-Shot([IntPtr]$Window, [string]$Path) {
  $rect = New-Object FillWindow+Rect
  [FillWindow]::GetWindowRect($Window, [ref]$rect) | Out-Null
  $width = $rect.Right - $rect.Left
  $height = $rect.Bottom - $rect.Top
  if ($width -le 0 -or $height -le 0) { return }
  $bitmap = New-Object Drawing.Bitmap $width, $height
  $graphics = [Drawing.Graphics]::FromImage($bitmap)
  $graphics.CopyFromScreen($rect.Left, $rect.Top, 0, 0, $bitmap.Size)
  $bitmap.Save($Path, [Drawing.Imaging.ImageFormat]::Png)
  $graphics.Dispose()
  $bitmap.Dispose()
}

function Get-Center([IntPtr]$Window) {
  $rect = New-Object FillWindow+Rect
  [FillWindow]::GetWindowRect($Window, [ref]$rect) | Out-Null
  return @{ x = [int](($rect.Left + $rect.Right) / 2); y = [int](($rect.Top + $rect.Bottom) / 2); left = $rect.Left; top = $rect.Top }
}

# One run; what the smoke check wrote about the fill window, and how far
# the drag moved the window.
function Invoke-Run([string]$Name, [string]$Release) {
  $dir = Join-Path $Out $Name
  New-Item -ItemType Directory -Force -Path $dir | Out-Null
  $ready = Join-Path $dir 'filling.txt'
  $env:LUMTUB_SMOKE = Join-Path $dir 'result.json'
  $env:LUMTUB_SMOKE_VIDEO = (Resolve-Path $Video).Path
  $env:LUMTUB_SMOKE_WATCH_PAGE = '1'
  $env:LUMTUB_SMOKE_HOLD = ''
  $env:LUMTUB_SMOKE_FILL_WINDOW = '1'
  $env:LUMTUB_SMOKE_FILL_WINDOW_READY = $ready
  $env:LUMTUB_DRAG_RELEASE = $Release
  $app = Start-Process -FilePath $Exe -PassThru -RedirectStandardOutput (Join-Path $dir 'stdout.txt') -RedirectStandardError (Join-Path $dir 'stderr.txt')
  $clock = [Diagnostics.Stopwatch]::StartNew()
  while (-not $app.HasExited -and -not (Test-Path $ready) -and $clock.Elapsed.TotalSeconds -lt 240) {
    Start-Sleep -Milliseconds 500
  }
  $moved = $null
  if (Test-Path $ready) {
    $app.Refresh()
    $window = $app.MainWindowHandle
    [FillWindow]::SetForegroundWindow($window) | Out-Null
    Start-Sleep -Seconds 1
    Save-Shot $window (Join-Path $dir '1-filling.png')
    # Drag the picture: the window moves with the mouse.
    $from = Get-Center $window
    [FillWindow]::SetCursorPos($from.x, $from.y) | Out-Null
    Start-Sleep -Milliseconds 300
    [FillWindow]::mouse_event($leftDown, 0, 0, 0, [UIntPtr]::Zero)
    for ($i = 1; $i -le 20; $i++) {
      Start-Sleep -Milliseconds 30
      [FillWindow]::SetCursorPos($from.x + 4 * $i, $from.y + 2 * $i) | Out-Null
    }
    Start-Sleep -Milliseconds 200
    [FillWindow]::mouse_event($leftUp, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Seconds 1
    $to = Get-Center $window
    $moved = @{ x = $to.left - $from.left; y = $to.top - $from.top }
    Save-Shot $window (Join-Path $dir '2-dragged.png')
    # Right click on the picture: leaves fill window.
    [FillWindow]::SetCursorPos($to.x, $to.y) | Out-Null
    Start-Sleep -Milliseconds 300
    [FillWindow]::mouse_event($rightDown, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 60
    [FillWindow]::mouse_event($rightUp, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Seconds 2
    Save-Shot $window (Join-Path $dir '3-right-clicked.png')
  }
  $app.WaitForExit(120000) | Out-Null
  if (-not $app.HasExited) { Stop-Process -Id $app.Id -Force }
  foreach ($log in (Join-Path (Split-Path $Exe) 'userdata\logs\lumtub.log'), (Join-Path $env:LOCALAPPDATA 'Lumtub\logs\lumtub.log')) {
    if (Test-Path $log) { Copy-Item $log $dir; break }
  }
  Select-String -Path (Join-Path $dir 'lumtub.log') -Pattern 'Fill window|Full screen' -ErrorAction SilentlyContinue | Select-Object -Last 6 | ForEach-Object { Write-Host "$Name log: $($_.Line)" }
  $text = Get-Content (Join-Path $dir 'result.json') -Raw -ErrorAction SilentlyContinue
  $fill = if ($text) { ($text | ConvertFrom-Json).local.fillWindow } else { $null }
  Write-Output ('{0}: entered {1}, left {2} after {3} s, window dragged by {4},{5}' -f $Name, $fill.entered, $fill.left, $fill.seconds, $moved.x, $moved.y)
  return @{ fill = $fill; moved = $moved }
}

$without = Invoke-Run 'release-not-sent' '0'
$with = Invoke-Run 'release-sent' ''
$dragged = $with.moved -and ([Math]::Abs($with.moved.x) + [Math]::Abs($with.moved.y)) -ge 20
if (-not ($with.fill.entered -and $dragged -and $with.fill.left)) {
  Write-Output "Fill window check failed: entered $($with.fill.entered), window dragged $dragged, left by right click $($with.fill.left)"
  exit 1
}
Write-Output 'Fill window check passed'
