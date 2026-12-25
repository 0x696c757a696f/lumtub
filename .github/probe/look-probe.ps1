# A probe, never merged: starts the NSH package with window transparency on
# over a magenta sheet and says what its storage, its log and its window's
# styles hold, to see whether the window is made see-through.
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
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr hwnd);
    [DllImport("user32.dll", EntryPoint = "GetWindowLongPtrW")] public static extern IntPtr GetStyle(IntPtr hwnd, int index);
    public static long Style = 0, ExStyle = 0;
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll", EntryPoint = "SystemParametersInfoW")] public static extern bool SetParameter(uint action, uint param, IntPtr value, uint flags);
    [DllImport("user32.dll", EntryPoint = "SystemParametersInfoW")] public static extern bool GetParameter(uint action, uint param, ref int value, uint flags);
    public static uint Dpi = 96;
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
        if (front != IntPtr.Zero) {
            SetForegroundWindow(front); Dpi = GetDpiForWindow(front);
            Style = GetStyle(front, -16).ToInt64(); ExStyle = GetStyle(front, -20).ToInt64();
        }
        return front != IntPtr.Zero;
    }
}
'@

# How long a window is given to draw its first page.
$Settle = 20
# More of the environment of the app started next.
$Extra = @{}

function Stop-All([string] $Exe) {
    $full = (Resolve-Path $Exe).Path
    Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $full } |
        ForEach-Object { & taskkill.exe /PID $_.Id /T /F 2>$null | Out-Null }
    Start-Sleep -Seconds 2
}

# The picture of [Name]'s window: the whole screen as a PNG, the frame's
# colours and a small JPEG of the window in the log.
function Save-Look([string] $Name, [string] $Exe, [string] $Data = '') {
    Stop-All $Exe
    $info = [System.Diagnostics.ProcessStartInfo]::new($Exe)
    $info.UseShellExecute = $false
    if ($Data) { $info.EnvironmentVariables['LUMTUB_HOME'] = $Data }
    foreach ($key in $Extra.Keys) { $info.EnvironmentVariables[$key] = $Extra[$key] }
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
        $scale = [Look]::Dpi / 96.0
        Write-Host "${Name}: window $width x $height at $left,$top on a $($bounds.Width) x $($bounds.Height) screen, $([Look]::Dpi) dpi"
        Write-Host ("${Name}: style 0x{0:x8}, extended 0x{1:x8} (0x00200000 = no redirection bitmap, 0x00080000 = layered)" -f [Look]::Style, [Look]::ExStyle)
        # Where the frame's parts are, as shares of the window or points
        # from its edges.
        $places = [ordered]@{
            'title bar' = @([int]($width * 0.5), [int](16 * $scale))
            'top bar' = @([int]($width * 0.75), [int](62 * $scale))
            'side bar, upper' = @([int](40 * $scale), [int]($height * 0.55))
            'side bar, lower' = @([int](40 * $scale), [int]($height * 0.85))
            'side bar, edge' = @([int](8 * $scale), [int]($height * 0.7))
            'status bar' = @([int]($width * 0.8), ($height - [int](14 * $scale)))
            'page, right' = @(($width - [int](12 * $scale)), [int]($height * 0.5))
        }
        foreach ($place in $places.Keys) {
            $x = [math]::Min($bounds.Width - 1, $left + $places[$place][0])
            $y = [math]::Min($bounds.Height - 1, $top + $places[$place][1])
            $colour = $screen.GetPixel($x, $y)
            Write-Host ("${Name}: {0,-16} #{1:x2}{2:x2}{3:x2}" -f $place, $colour.R, $colour.G, $colour.B)
        }
        # The window's edge: a shadow darkens the sheet outside it, round
        # corners show the sheet inside its box.
        $right = $left + $width; $bottom = $top + $height
        $across = foreach ($d in -6, -3, -2, -1, 0, 1, 2, 3, 4, 6, 8, 12, 16, 24, 32) {
            $c = $screen.GetPixel([math]::Min($bounds.Width - 1, $right + $d), $top + [int]($height / 2))
            '{0}:{1:x2}{2:x2}{3:x2}' -f $d, $c.R, $c.G, $c.B
        }
        Write-Host "${Name}: right edge, across: $($across -join ' ')"
        $down = foreach ($d in -6, -3, -2, -1, 0, 1, 2, 3, 4, 6, 8, 12, 16, 24, 32) {
            $c = $screen.GetPixel($left + [int]($width / 2), [math]::Min($bounds.Height - 1, $bottom + $d))
            '{0}:{1:x2}{2:x2}{3:x2}' -f $d, $c.R, $c.G, $c.B
        }
        Write-Host "${Name}: bottom edge, down: $($down -join ' ')"
        $corner = foreach ($d in -16, -12, -10, -8, -6, -5, -4, -3, -2, -1, 0, 1, 2) {
            $c = $screen.GetPixel([math]::Min($bounds.Width - 1, $right + $d), [math]::Min($bounds.Height - 1, $bottom + $d))
            '{0}:{1:x2}{2:x2}{3:x2}' -f $d, $c.R, $c.G, $c.B
        }
        Write-Host "${Name}: bottom right corner, along the diagonal: $($corner -join ' ')"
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
[Look]::SetProcessDpiAwarenessContext([IntPtr]::new(-4)) | Out-Null
try {
    Set-DisplayResolution -Width 1920 -Height 1080 -Force | Out-Null
} catch {
    Write-Host "The screen keeps its size: $_"
}

# NSH's own storage and log.
$Kept = Join-Path $env:APPDATA 'io.github.lumtub.nsh'
function Clear-Storage {
    Get-ChildItem -LiteralPath @((Join-Path (Split-Path $NshExe) 'userdata'), (Join-Path $env:APPDATA 'io.github.lumtub.nsh')) -Recurse -File -Force -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -like 'storage.*' } | Remove-Item -Force
}

# What a portable copy keeps beside the program, and what its storage holds
# of the window and of glass.
function Show-Kept([string] $When, [string] $Data) {
    $folder = Split-Path $NshExe
    Write-Host "${When}: portable.txt $(Test-Path (Join-Path $folder 'portable.txt')), in $folder"
    Get-ChildItem -LiteralPath @((Join-Path $folder 'userdata'), (Join-Path $env:APPDATA 'io.github.lumtub.nsh')) -Recurse -File -Force -ErrorAction SilentlyContinue |
        ForEach-Object {
            Write-Host "${When}: $($_.FullName), $($_.Length) bytes"
            if ($_.Name -like 'storage*') {
                $text = Get-Content -Raw -LiteralPath $_.FullName
                foreach ($found in [regex]::Matches($text, '.{0,30}(nsh\.window:main[^"\\]*|\\?"glass\\?").{0,100}')) {
                    Write-Host "${When}:   $($found.Value -replace '\s+', ' ')"
                }
            }
            if ($_.Name -like '*.log' -and $_.Name -ne 'storage.log') {
                Select-String -LiteralPath $_.FullName -Pattern 'transparen|backdrop|panick|window' |
                    Select-Object -Last 10 | ForEach-Object { Write-Host "${When}:   $($_.Line.Substring(0, [math]::Min(220, $_.Line.Length)))" }
            }
        }
}

function New-Data([string] $Name, [string] $Looks) {
    $data = Join-Path $Out "home-$Name"
    New-Item -ItemType Directory -Force -Path (Join-Path $data 'config') | Out-Null
    Set-Content -LiteralPath (Join-Path $data 'config/appearance.json') -Value $Looks -Encoding utf8
    $data
}

$effects = Get-ItemProperty -Path 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize' -ErrorAction SilentlyContinue
Write-Host "Transparency effects: $($effects.EnableTransparency); Windows build $([Environment]::OSVersion.Version.Build)"

$sheet = [System.Windows.Forms.Form]::new()
$sheet.FormBorderStyle = 'None'
$sheet.StartPosition = 'Manual'
$sheet.Bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$sheet.BackColor = [System.Drawing.Color]::Magenta
$sheet.ShowInTaskbar = $false
$sheet.Show()
$sheet.Refresh()
function Show-Log([string] $When, [int] $From = 0) {
    $folder = Join-Path (Split-Path $NshExe) 'userdata/nsh'
    $log = Join-Path $folder 'logs/app.log'
    $lines = @()
    if (Test-Path $log) { $lines = @(Get-Content -LiteralPath $log) }
    $lines | Select-Object -Skip $From |
        Where-Object { $_ -match '^\S+ +\w+ +nsh_' -and $_ -notmatch 'signal was' } | Select-Object -First 500 |
        ForEach-Object { Write-Host "${When}: app.log: $($_.Substring(0, [math]::Min(300, $_.Length)))" }
    Get-ChildItem -LiteralPath $folder -File -ErrorAction SilentlyContinue |
        ForEach-Object { Write-Host "${When}: has $($_.Name), $($_.Length) bytes" }
    $kept = Join-Path $folder 'storage.log'
    if (Test-Path $kept) {
        Get-Content -LiteralPath $kept | ForEach-Object { Write-Host "${When}: storage.log: $($_.Substring(0, [math]::Min(200, $_.Length)))" }
    }
    $lines.Count
}
try {
    # What the system draws around the window: the usual one, then one
    # asked see-through in the package's app.json.
    Clear-Storage
    Save-Look 'usual' $NshExe (New-Data 'usual' '{}')
    $sheet.Refresh()
    $appJson = Join-Path (Split-Path $NshExe) 'nsh/app.json'
    $app = Get-Content -Raw -LiteralPath $appJson | ConvertFrom-Json
    $app.window | Add-Member -NotePropertyName transparent -NotePropertyValue $true -Force
    $app | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $appJson -Encoding utf8
    Clear-Storage
    $data = New-Data 'clear' '{"windowGlass": true, "windowGlassClarity": 1, "windowGlassWhole": true, "windowGlassBlur": false}'
    Save-Look 'asked-first' $NshExe $data
    $sheet.Refresh()
    Save-Look 'asked-second' $NshExe $data
} finally {
    $sheet.Dispose()
}
