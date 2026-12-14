# Measures the NSH shell against the Flutter app on the same Windows
# machine, the same way for both: time until the main window shows, memory
# when idle, and memory and CPU while playing the same local video with the
# same libmpv. Writes the numbers as JSON to -Out and a table to the job's
# summary.
param(
    [Parameter(Mandatory)] [string] $NshExe,
    [Parameter(Mandatory)] [string] $FlutterExe,
    [Parameter(Mandatory)] [string] $Video,
    [Parameter(Mandatory)] [string] $Out
)
$ErrorActionPreference = 'Stop'

Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Shown {
    public delegate bool EnumProc(IntPtr hwnd, IntPtr data);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc proc, IntPtr data);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    // Whether process [pid] has a visible top-level window at least 300 x 200.
    public static bool HasWindow(uint pid) {
        bool found = false;
        EnumWindows((hwnd, data) => {
            uint owner;
            GetWindowThreadProcessId(hwnd, out owner);
            RECT r;
            if (owner == pid && IsWindowVisible(hwnd) && GetWindowRect(hwnd, out r)
                && r.Right - r.Left >= 300 && r.Bottom - r.Top >= 200) { found = true; return false; }
            return true;
        }, IntPtr.Zero);
        return found;
    }
}
'@

# The process and every process it started (yt-dlp, helpers), by parent id.
function Get-Tree([int] $RootId) {
    $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId
    $ids = [System.Collections.Generic.List[int]]::new()
    $ids.Add($RootId)
    for ($i = 0; $i -lt $ids.Count; $i++) {
        foreach ($p in $all) { if ($p.ParentProcessId -eq $ids[$i] -and -not $ids.Contains([int]$p.ProcessId)) { $ids.Add([int]$p.ProcessId) } }
    }
    $ids | ForEach-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue }
}

function Get-Memory([int] $RootId) {
    $tree = @(Get-Tree $RootId)
    [ordered]@{
        processes = $tree.Count
        workingSetMiB = [math]::Round((($tree | Measure-Object WorkingSet64 -Sum).Sum) / 1MB, 1)
        privateMiB = [math]::Round((($tree | Measure-Object PrivateMemorySize64 -Sum).Sum) / 1MB, 1)
        cpuSeconds = [math]::Round((($tree | Measure-Object TotalProcessorTime -Sum).Sum.TotalSeconds), 2)
    }
}

function Stop-Tree([int] $RootId) {
    & taskkill.exe /PID $RootId /T /F 2>$null | Out-Null
    Start-Sleep -Seconds 2
}

# One run: start [Exe] with [Environment], wait for its window, then sample
# at [Samples] seconds after start. Repeated [Runs] times; the median start.
function Measure-App([string] $Name, [string] $Exe, [hashtable] $Environment, [int[]] $Samples, [int] $Runs) {
    $starts = @()
    $last = $null
    for ($run = 1; $run -le $Runs; $run++) {
        $info = [System.Diagnostics.ProcessStartInfo]::new($Exe)
        $info.UseShellExecute = $false
        $info.WorkingDirectory = Split-Path $Exe
        foreach ($key in $Environment.Keys) { $info.Environment[$key] = $Environment[$key] }
        $clock = [System.Diagnostics.Stopwatch]::StartNew()
        $process = [System.Diagnostics.Process]::Start($info)
        $shownMs = $null
        while ($clock.Elapsed.TotalSeconds -lt 60) {
            if ([Shown]::HasWindow([uint32]$process.Id)) { $shownMs = $clock.ElapsedMilliseconds; break }
            if ($process.HasExited) { break }
            Start-Sleep -Milliseconds 10
        }
        $starts += $shownMs
        $sampled = [ordered]@{}
        foreach ($at in $Samples) {
            $wait = $at * 1000 - $clock.ElapsedMilliseconds
            if ($wait -gt 0) { Start-Sleep -Milliseconds $wait }
            if ($process.HasExited) { $sampled["at${at}s"] = 'exited'; continue }
            $sampled["at${at}s"] = Get-Memory $process.Id
        }
        if (-not $process.HasExited) { Stop-Tree $process.Id }
        $last = $sampled
        Write-Host "$Name run ${run}: window in $shownMs ms"
    }
    $sorted = @($starts | Where-Object { $_ -ne $null } | Sort-Object)
    [ordered]@{
        windowMs = $starts
        windowMedianMs = if ($sorted.Count) { $sorted[[int][math]::Floor($sorted.Count / 2)] } else { $null }
        samples = $last
    }
}

$scratch = Join-Path $env:RUNNER_TEMP 'lumtub-measure'
New-Item -ItemType Directory -Force -Path $scratch | Out-Null
$smoke = Join-Path $scratch 'smoke.json'

$result = [ordered]@{
    machine = [ordered]@{
        cpu = (Get-CimInstance Win32_Processor | Select-Object -First 1).Name
        cores = [Environment]::ProcessorCount
        memoryGiB = [math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB, 1)
        os = (Get-CimInstance Win32_OperatingSystem).Caption
    }
    size = [ordered]@{
        nshMiB = [math]::Round(((Get-ChildItem (Split-Path $NshExe) -Recurse -File | Measure-Object Length -Sum).Sum) / 1MB, 1)
        flutterMiB = [math]::Round(((Get-ChildItem (Split-Path $FlutterExe) -Recurse -File | Measure-Object Length -Sum).Sum) / 1MB, 1)
    }
    idle = [ordered]@{
        nsh = Measure-App 'NSH idle' $NshExe @{} @(10) 3
        flutter = Measure-App 'Flutter idle' $FlutterExe @{} @(10) 3
    }
    playing = [ordered]@{
        nsh = Measure-App 'NSH playing' $NshExe @{ LUMTUB_NSH_BENCH_VIDEO = $Video } @(15, 25) 1
        flutter = Measure-App 'Flutter playing' $FlutterExe @{
            LUMTUB_SMOKE = $smoke; LUMTUB_SMOKE_VIDEO = $Video; LUMTUB_SMOKE_HOLD = '30'
        } @(15, 25) 1
    }
}
$result | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $Out -Encoding utf8

$i = $result.idle; $p = $result.playing
$rows = @(
    "| | NSH shell | Flutter app |",
    "|---|---|---|",
    "| Window shown, median of 3 (ms) | $($i.nsh.windowMedianMs) | $($i.flutter.windowMedianMs) |",
    "| Idle at 10 s, working set (MiB) | $($i.nsh.samples.at10s.workingSetMiB) | $($i.flutter.samples.at10s.workingSetMiB) |",
    "| Idle at 10 s, private (MiB) | $($i.nsh.samples.at10s.privateMiB) | $($i.flutter.samples.at10s.privateMiB) |",
    "| Playing at 25 s, working set (MiB) | $($p.nsh.samples.at25s.workingSetMiB) | $($p.flutter.samples.at25s.workingSetMiB) |",
    "| Playing at 25 s, private (MiB) | $($p.nsh.samples.at25s.privateMiB) | $($p.flutter.samples.at25s.privateMiB) |",
    "| CPU seconds from 15 s to 25 s of playing | $([math]::Round($p.nsh.samples.at25s.cpuSeconds - $p.nsh.samples.at15s.cpuSeconds, 2)) | $([math]::Round($p.flutter.samples.at25s.cpuSeconds - $p.flutter.samples.at15s.cpuSeconds, 2)) |",
    "| App folder (MiB) | $($result.size.nshMiB) | $($result.size.flutterMiB) |"
)
$table = $rows -join "`n"
Write-Host $table
if ($env:GITHUB_STEP_SUMMARY) { "## NSH shell vs Flutter app`n`n$($result.machine.cpu), $($result.machine.cores) cores, $($result.machine.memoryGiB) GiB`n`n$table`n" | Add-Content -LiteralPath $env:GITHUB_STEP_SUMMARY }
if (Test-Path $smoke) { Copy-Item $smoke (Join-Path (Split-Path $Out) 'flutter-smoke.json') }
