# Starts the NSH package and the Flutter app one after the other on the
# runner's desktop and takes a picture of each as Windows draws it, so the
# two can be laid side by side (AGENTS.md: the look is checked by pictures).
# A third picture is of the package with window transparency on and no
# blur, over a magenta sheet: where the window is see-through its frame
# turns pink. The pictures go to -Out; the colours of each window's frame
# and a small copy of each picture, base64 between marks, go to the job's
# log.
param(
    [Parameter(Mandatory)] [string] $NshExe,
    [Parameter(Mandatory)] [string] $FlutterExe,
    [Parameter(Mandatory)] [string] $Out
)
$ErrorActionPreference = 'Stop'

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Look {
    public delegate bool EnumProc(IntPtr hwnd, IntPtr data);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc proc, IntPtr data);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hwnd);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    // The largest visible top-level window of process [pid], at least 300 x 200.
    public static bool Window(uint pid, out RECT found) {
        RECT best = new RECT();
        IntPtr front = IntPtr.Zero;
        EnumWindows((hwnd, data) => {
            uint owner;
            GetWindowThreadProcessId(hwnd, out owner);
            RECT r;
            if (owner == pid && IsWindowVisible(hwnd) && GetWindowRect(hwnd, out r)
                && r.Right - r.Left >= 300 && r.Bottom - r.Top >= 200
                && (r.Right - r.Left) * (r.Bottom - r.Top) > (best.Right - best.Left) * (best.Bottom - best.Top)) {
                best = r;
                front = hwnd;
            }
            return true;
        }, IntPtr.Zero);
        found = best;
        if (front != IntPtr.Zero) SetForegroundWindow(front);
        return front != IntPtr.Zero;
    }
}
'@

# How long a window is given to draw its first page.
$Settle = 20

function Stop-All([string] $Exe) {
    $full = (Resolve-Path $Exe).Path
    Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $full } |
        ForEach-Object { & taskkill.exe /PID $_.Id /T /F 2>$null | Out-Null }
    Start-Sleep -Seconds 2
}

# The colours read from each picture, by "<name>/<place>".
$Seen = @{}

# The picture of [Name]'s window: the whole screen as a PNG, the frame's
# colours and a small JPEG of the window in the log.
function Save-Look([string] $Name, [string] $Exe, [string] $Data = '') {
    Stop-All $Exe
    $info = [System.Diagnostics.ProcessStartInfo]::new($Exe)
    $info.UseShellExecute = $false
    if ($Data) { $info.EnvironmentVariables['LUMTUB_HOME'] = $Data }
    $info.WorkingDirectory = Split-Path $Exe
    [System.Diagnostics.Process]::Start($info) | Out-Null
    $full = (Resolve-Path $Exe).Path
    $rect = [Look+RECT]::new()
    $shown = $false
    # The Flutter app can start again on its own at a first run: the newest
    # process of the executable is the one with the window.
    foreach ($try in 1..60) {
        Start-Sleep -Seconds 1
        $process = Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $full } |
            Sort-Object StartTime -Descending | Select-Object -First 1
        if ($process -and [Look]::Window([uint32]$process.Id, [ref]$rect)) { $shown = $true; break }
    }
    if (-not $shown) { Write-Host "${Name}: no window in 60 s"; Stop-All $Exe; return }
    Start-Sleep -Seconds $Settle
    $process = Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $full } |
        Sort-Object StartTime -Descending | Select-Object -First 1
    if (-not $process -or -not [Look]::Window([uint32]$process.Id, [ref]$rect)) {
        Write-Host "${Name}: the window went away"; Stop-All $Exe; return
    }
    Start-Sleep -Milliseconds 500
    $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $screen = [System.Drawing.Bitmap]::new($bounds.Width, $bounds.Height)
    $graphics = [System.Drawing.Graphics]::FromImage($screen)
    try {
        $graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
        $screen.Save((Join-Path $Out "$Name.png"), [System.Drawing.Imaging.ImageFormat]::Png)
        $left = [math]::Max(0, $rect.Left); $top = [math]::Max(0, $rect.Top)
        $width = [math]::Min($bounds.Width, $rect.Right) - $left
        $height = [math]::Min($bounds.Height, $rect.Bottom) - $top
        Write-Host "${Name}: window $width x $height at $left,$top on a $($bounds.Width) x $($bounds.Height) screen"
        # Where the frame's parts are, as shares of the window or points
        # from its edges.
        $places = [ordered]@{
            'title bar' = @([int]($width * 0.5), 16)
            'top bar' = @([int]($width * 0.75), 62)
            'side bar, upper' = @(40, [int]($height * 0.55))
            'side bar, lower' = @(40, [int]($height * 0.85))
            'status bar' = @([int]($width * 0.8), ($height - 14))
            'page' = @([int]($width * 0.5), [int]($height * 0.5))
        }
        foreach ($place in $places.Keys) {
            $x = $left + $places[$place][0]; $y = $top + $places[$place][1]
            $colour = $screen.GetPixel($x, $y)
            Write-Host ("${Name}: {0,-16} #{1:x2}{2:x2}{3:x2}" -f $place, $colour.R, $colour.G, $colour.B)
            $Seen["$Name/$place"] = $colour
        }
        $small = [System.Drawing.Bitmap]::new(640, [int](640 * $height / $width))
        $draw = [System.Drawing.Graphics]::FromImage($small)
        try {
            $draw.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
            $draw.DrawImage($screen, [System.Drawing.Rectangle]::new(0, 0, $small.Width, $small.Height),
                [System.Drawing.Rectangle]::new($left, $top, $width, $height), [System.Drawing.GraphicsUnit]::Pixel)
            $jpeg = Join-Path $Out "$Name-small.jpg"
            $small.Save($jpeg, [System.Drawing.Imaging.ImageFormat]::Jpeg)
            Write-Host "-----BEGIN LOOK $Name-----"
            [Convert]::ToBase64String([IO.File]::ReadAllBytes($jpeg), 'InsertLineBreaks') | Write-Host
            Write-Host "-----END LOOK $Name-----"
        } finally {
            $draw.Dispose()
            $small.Dispose()
        }
    } finally {
        $graphics.Dispose()
        $screen.Dispose()
        Stop-All $Exe
    }
}

New-Item -ItemType Directory -Force -Path $Out | Out-Null
# The runner's desktop starts at 1024 x 768; a wider one shows the windows
# as a PC does. Where it cannot be changed the pictures are taken as it is.
try {
    Set-DisplayResolution -Width 1920 -Height 1080 -Force | Out-Null
} catch {
    Write-Host "The screen keeps its size: $_"
}
Save-Look 'nsh' $NshExe
Save-Look 'flutter' $FlutterExe

# The interface's own storage, where the first start below keeps its wish
# for a see-through window; the runner's later steps find none.
function Clear-Storage {
    Get-ChildItem -LiteralPath (Join-Path $env:APPDATA 'io.github.lumtub.nsh') -Filter 'storage.*' -File -ErrorAction SilentlyContinue |
        Remove-Item -Force
}

# Window transparency as the Flutter settings carry it, clear and without
# blur: Windows makes a window see-through only as it opens, so the first
# start keeps the wish and the second shows it.
$data = Join-Path $Out 'glass-data'
New-Item -ItemType Directory -Force -Path (Join-Path $data 'config') | Out-Null
Set-Content -LiteralPath (Join-Path $data 'config/appearance.json') -Encoding utf8 `
    -Value '{"windowGlass": true, "windowGlassClarity": 1, "windowGlassWhole": false, "windowGlassBlur": false}'
$sheet = [System.Windows.Forms.Form]::new()
try {
    $sheet.FormBorderStyle = 'None'
    $sheet.StartPosition = 'Manual'
    $sheet.Bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $sheet.BackColor = [System.Drawing.Color]::Magenta
    $sheet.ShowInTaskbar = $false
    $sheet.Show()
    $sheet.Refresh()
    Clear-Storage
    $info = [System.Diagnostics.ProcessStartInfo]::new($NshExe)
    $info.UseShellExecute = $false
    $info.WorkingDirectory = Split-Path $NshExe
    $info.EnvironmentVariables['LUMTUB_HOME'] = $data
    [System.Diagnostics.Process]::Start($info) | Out-Null
    Start-Sleep -Seconds $Settle
    Stop-All $NshExe
    $sheet.Refresh()
    # The runner says how it made the window (ci/nsh-window-kept-transparent.patch).
    $env:RUST_LOG = 'warn,nsh_platform_windows=debug,nsh_engine=debug'
    Save-Look 'nsh-glass' $NshExe $data
    $log = Join-Path $env:APPDATA 'io.github.lumtub.nsh/logs/app.log'
    if (Test-Path $log) {
        Select-String -LiteralPath $log -Pattern 'nsh_\S+ window: |see-through|storage could not' |
            Select-Object -Last 12 |
            ForEach-Object { Write-Host "nsh-glass: log: $($_.Line.Substring(0, [math]::Min(200, $_.Line.Length)))" }
    }
} finally {
    $env:RUST_LOG = $null
    $sheet.Dispose()
    Clear-Storage
}

# The frame is drawn thin only over a window the desktop shows through. Over
# one that is not, its white shows instead and the side bar turns paler
# than the solid one of the first picture. The workflow fails on the file
# this leaves (the step itself may fail without failing the job).
$solid = $Seen['nsh/side bar, upper']
$glass = $Seen['nsh-glass/side bar, upper']
if ($solid -and $glass -and $glass.R -ge $solid.R + 2 -and $glass.G -ge $solid.G + 2 -and $glass.B -ge $solid.B + 2) {
    $fault = 'The frame is drawn see-through over a window that is not: the side bar is paler than the solid one.'
    Write-Host "::error::$fault"
    Set-Content -LiteralPath (Join-Path $Out 'fault.txt') -Value $fault
}
