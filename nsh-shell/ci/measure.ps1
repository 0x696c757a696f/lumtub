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

Add-Type @'
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
public static class ThreadNames {
    [DllImport("kernel32.dll")] static extern IntPtr OpenThread(uint access, bool inherit, uint id);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
    [DllImport("kernel32.dll")] static extern IntPtr LocalFree(IntPtr memory);
    [DllImport("kernel32.dll")] static extern int GetThreadDescription(IntPtr thread, out IntPtr text);
    [DllImport("ntdll.dll")] static extern int NtQueryInformationThread(IntPtr thread, int kind, out IntPtr value, int size, IntPtr returned);
    // What a thread of [process] is: its description, else the module its
    // code starts in.
    public static string Of(Process process, int id) {
        IntPtr handle = OpenThread(0x0040 | 0x0800, false, (uint)id);
        if (handle == IntPtr.Zero) return "unknown";
        try {
            IntPtr text;
            if (GetThreadDescription(handle, out text) >= 0 && text != IntPtr.Zero) {
                string name = Marshal.PtrToStringUni(text);
                LocalFree(text);
                if (!string.IsNullOrEmpty(name)) return name;
            }
            IntPtr start;
            if (NtQueryInformationThread(handle, 9, out start, IntPtr.Size, IntPtr.Zero) != 0) return "unknown";
            long at = start.ToInt64();
            foreach (ProcessModule module in process.Modules) {
                long from = module.BaseAddress.ToInt64();
                if (at >= from && at < from + module.ModuleMemorySize) return module.ModuleName;
            }
            return "unknown";
        } finally {
            CloseHandle(handle);
        }
    }
}
'@

# CPU seconds of each thread of process [Id] so far, by thread id, with
# what the thread is.
function Get-Threads([int] $Id) {
    $process = Get-Process -Id $Id -ErrorAction SilentlyContinue
    $out = @{}
    if (-not $process) { return $out }
    foreach ($t in $process.Threads) {
        try {
            $out[$t.Id] = @{ name = [ThreadNames]::Of($process, $t.Id); seconds = $t.TotalProcessorTime.TotalSeconds }
        } catch { }
    }
    $out
}

# The CPU seconds threads spent between two [Get-Threads] samples, summed
# by what the threads are, busiest first.
function Get-ThreadUse($Before, $After) {
    $use = @{}
    foreach ($id in $After.Keys) {
        $spent = $After[$id].seconds - $(if ($Before.ContainsKey($id)) { $Before[$id].seconds } else { 0 })
        $use[$After[$id].name] = [double]$use[$After[$id].name] + $spent
    }
    $ordered = [ordered]@{}
    foreach ($e in $use.GetEnumerator() | Sort-Object Value -Descending | Select-Object -First 15) {
        $ordered[$e.Key] = [math]::Round($e.Value, 2)
    }
    $ordered
}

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

# GPU use of [Ids] as Task Manager shows it: per engine type the summed
# utilisation over one second (the busiest type is the GPU figure), and the
# dedicated and shared GPU memory. Null where Windows has no GPU counters.
function Get-Gpu([int[]] $Ids) {
    try {
        $samples = (Get-Counter -Counter '\GPU Engine(*)\Utilization Percentage', '\GPU Process Memory(*)\Dedicated Usage', '\GPU Process Memory(*)\Shared Usage' -SampleInterval 1 -MaxSamples 1 -ErrorAction Stop).CounterSamples
    } catch {
        return $null
    }
    $mine = @($samples | Where-Object { $_.InstanceName -match '^pid_(\d+)_' -and $Ids -contains [int]$Matches[1] })
    $engines = @{}
    foreach ($s in $mine | Where-Object { $_.Path -like '*utilization percentage' }) {
        $type = if ($s.InstanceName -match 'engtype_(.+)$') { $Matches[1] } else { 'other' }
        $engines[$type] = [double]($engines[$type]) + $s.CookedValue
    }
    $busiest = ($engines.Values | Measure-Object -Maximum).Maximum
    $byType = [ordered]@{}
    foreach ($name in $engines.Keys | Sort-Object) { $byType[$name] = [math]::Round($engines[$name], 1) }
    [ordered]@{
        percent = [math]::Round([double]$busiest, 1)
        engines = $byType
        dedicatedMiB = [math]::Round((($mine | Where-Object { $_.Path -like '*dedicated usage' } | Measure-Object CookedValue -Sum).Sum) / 1MB, 1)
        sharedMiB = [math]::Round((($mine | Where-Object { $_.Path -like '*shared usage' } | Measure-Object CookedValue -Sum).Sum) / 1MB, 1)
    }
}

function Get-Memory([int] $RootId) {
    $tree = @(Get-Tree $RootId)
    [ordered]@{
        processes = $tree.Count
        workingSetMiB = [math]::Round((($tree | Measure-Object WorkingSet64 -Sum).Sum) / 1MB, 1)
        privateMiB = [math]::Round((($tree | Measure-Object PrivateMemorySize64 -Sum).Sum) / 1MB, 1)
        cpuSeconds = [math]::Round((($tree | ForEach-Object { $_.TotalProcessorTime.TotalSeconds } | Measure-Object -Sum).Sum), 2)
        gpu = Get-Gpu @($tree | ForEach-Object { $_.Id })
    }
}

Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms

# The whole primary screen as DWM shows it (composition layers included,
# which the app's own pictures leave out), saved as PNG at [Path].
function Save-Screen([string] $Path) {
    $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $bitmap = [System.Drawing.Bitmap]::new($bounds.Width, $bounds.Height)
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    try {
        $graphics.CopyFromScreen($bounds.Location, [System.Drawing.Point]::Empty, $bounds.Size)
        $bitmap.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    } finally {
        $graphics.Dispose()
        $bitmap.Dispose()
    }
}

# Pictures of the playing window: as it plays, then with the mouse moved
# over it, which shows the controls.
function Save-Playing([string] $Prefix) {
    Save-Screen "$Prefix-playing.png"
    $bounds = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    [System.Windows.Forms.Cursor]::Position = [System.Drawing.Point]::new([int]($bounds.Width / 2), [int]($bounds.Height / 3))
    Start-Sleep -Milliseconds 150
    [System.Windows.Forms.Cursor]::Position = [System.Drawing.Point]::new([int]($bounds.Width / 2) + 20, [int]($bounds.Height / 3) + 10)
    Start-Sleep -Milliseconds 600
    Save-Screen "$Prefix-controls.png"
}

function Stop-Tree([int] $RootId) {
    & taskkill.exe /PID $RootId /T /F 2>$null | Out-Null
    Start-Sleep -Seconds 2
}

# The app's process: the one started, or, once that one has exited, the
# newest process of the same executable. The Flutter app can start again
# on its own (a first run's setup), and a second start of it hands over to
# the one running and quits, so following only the first process measures
# nothing.
function Get-App([System.Diagnostics.Process] $Started, [string] $Exe) {
    if (-not $Started.HasExited) { return $Started }
    $full = (Resolve-Path $Exe).Path
    Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $full } |
        Sort-Object StartTime -Descending | Select-Object -First 1
}

# Ends every process of the executable, so no run hands over to one left
# from the run before.
function Stop-All([string] $Exe) {
    $full = (Resolve-Path $Exe).Path
    Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $full } |
        ForEach-Object { Stop-Tree $_.Id }
}

# One run: start [Exe] with [Environment], wait for its window, then sample
# at [Samples] seconds after start. Repeated [Runs] times; the median start.
function Measure-App([string] $Name, [string] $Exe, [hashtable] $Environment, [int[]] $Samples, [int] $Runs, [string] $Shots = '') {
    $starts = @()
    $last = $null
    for ($run = 1; $run -le $Runs; $run++) {
        $info = [System.Diagnostics.ProcessStartInfo]::new($Exe)
        $info.UseShellExecute = $false
        $info.WorkingDirectory = Split-Path $Exe
        foreach ($key in $Environment.Keys) { $info.Environment[$key] = $Environment[$key] }
        Stop-All $Exe
        $clock = [System.Diagnostics.Stopwatch]::StartNew()
        $started = [System.Diagnostics.Process]::Start($info)
        $shownMs = $null
        while ($clock.Elapsed.TotalSeconds -lt 60) {
            $process = Get-App $started $Exe
            if (-not $process) { break }
            if ([Shown]::HasWindow([uint32]$process.Id)) { $shownMs = $clock.ElapsedMilliseconds; break }
            Start-Sleep -Milliseconds 10
        }
        $starts += $shownMs
        if ($null -eq $shownMs -and $started.HasExited) {
            # Why it ended: its exit code, and the module Windows Error
            # Reporting names when it crashed.
            Write-Host ("$Name run ${run}: exited with code 0x{0:X8} before a window" -f $started.ExitCode)
            Get-WinEvent -FilterHashtable @{ LogName = 'Application'; Id = 1000; StartTime = $started.StartTime } -MaxEvents 3 -ErrorAction SilentlyContinue |
                ForEach-Object { Write-Host $_.Message }
        }
        $sampled = [ordered]@{}
        $threads = $null
        foreach ($at in $Samples) {
            $wait = $at * 1000 - $clock.ElapsedMilliseconds
            if ($wait -gt 0) { Start-Sleep -Milliseconds $wait }
            $process = Get-App $started $Exe
            if (-not $process) { $sampled["at${at}s"] = 'exited'; continue }
            $sampled["at${at}s"] = Get-Memory $process.Id
            $now = Get-Threads $process.Id
            if ($null -ne $threads) { $sampled["threadsTo${at}s"] = Get-ThreadUse $threads $now }
            $threads = $now
            if ($Shots -and $at -eq $Samples[0]) {
                try { Save-Playing $Shots } catch { Write-Host "No pictures: $_" }
            }
        }
        Stop-All $Exe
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
        nsh = Measure-App 'NSH idle' $NshExe @{} @(10, 20) 1
        flutter = Measure-App 'Flutter idle' $FlutterExe @{} @(10, 20) 1
    }
    playing = [ordered]@{
        nsh = Measure-App 'NSH playing' $NshExe @{ LUMTUB_NSH_BENCH_VIDEO = $Video } @(15, 25, 35, 45) 1 (Join-Path (Split-Path $Out) 'nsh')
        nshFull = Measure-App 'NSH playing, two subtitles' $NshExe @{ LUMTUB_NSH_BENCH_VIDEO = $Video; LUMTUB_NSH_BENCH_MPV = "sub-files=$(Split-Path $Video)\a.srt;sub-files-append=$(Split-Path $Video)\b.srt;sid=1;secondary-sid=2" } @(15, 25, 35, 45) 1 (Join-Path (Split-Path $Out) 'nsh-subs')
        flutter = Measure-App 'Flutter playing' $FlutterExe @{
            LUMTUB_SMOKE = $smoke; LUMTUB_SMOKE_VIDEO = $Video; LUMTUB_SMOKE_HOLD = '50'
            LUMTUB_SMOKE_WATCH_PAGE = '1'
        } @(15, 25, 35, 45) 1 (Join-Path (Split-Path $Out) 'flutter')
    }
}
$result | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $Out -Encoding utf8

$i = $result.idle; $p = $result.playing

# NSH's figure against Flutter's as a signed percentage; empty when either
# is missing.
function Get-Change($Nsh, $Flutter) {
    if ($null -eq $Nsh -or $null -eq $Flutter -or [double]$Flutter -eq 0) { return '' }
    $change = [math]::Round(([double]$Nsh - [double]$Flutter) / [double]$Flutter * 100, 0)
    if ($change -gt 0) { "+$change%" } else { "$change%" }
}
function Get-Row([string] $Label, $Nsh, $Flutter) {
    "| $Label | $Nsh | $Flutter | $(Get-Change $Nsh $Flutter) |"
}
$cpu = { param($app) if ($null -ne $app.samples.at25s -and $null -ne $app.samples.at15s) { [math]::Round($app.samples.at25s.cpuSeconds - $app.samples.at15s.cpuSeconds, 2) } }
# Later too: the Flutter app lightens its scaling at the earliest 20 s
# after the video opened, so the first window can end before it does.
$late = { param($app) if ($null -ne $app.samples.at45s -and $null -ne $app.samples.at35s) { [math]::Round($app.samples.at45s.cpuSeconds - $app.samples.at35s.cpuSeconds, 2) } }
$rows = @(
    "| | NSH shell | Flutter app | Change |",
    "|---|---|---|---|",
    (Get-Row 'Window shown, median of 3 (ms)' $i.nsh.windowMedianMs $i.flutter.windowMedianMs),
    (Get-Row 'Idle at 10 s, working set (MiB)' $i.nsh.samples.at10s.workingSetMiB $i.flutter.samples.at10s.workingSetMiB),
    (Get-Row 'Idle at 10 s, private (MiB)' $i.nsh.samples.at10s.privateMiB $i.flutter.samples.at10s.privateMiB),
    (Get-Row 'Playing at 25 s, working set (MiB)' $p.nsh.samples.at25s.workingSetMiB $p.flutter.samples.at25s.workingSetMiB),
    (Get-Row 'Playing at 25 s, private (MiB)' $p.nsh.samples.at25s.privateMiB $p.flutter.samples.at25s.privateMiB),
    (Get-Row 'CPU seconds from 15 s to 25 s of playing' (& $cpu $p.nsh) (& $cpu $p.flutter)),
    (Get-Row 'Same, NSH with two subtitles' (& $cpu $p.nshFull) (& $cpu $p.flutter)),
    (Get-Row 'CPU seconds from 35 s to 45 s of playing' (& $late $p.nsh) (& $late $p.flutter)),
    (Get-Row 'Same, NSH with two subtitles' (& $late $p.nshFull) (& $late $p.flutter)),
    (Get-Row 'GPU at 25 s of playing (%, busiest engine)' $p.nsh.samples.at25s.gpu.percent $p.flutter.samples.at25s.gpu.percent),
    (Get-Row 'GPU at 45 s of playing (%, busiest engine)' $p.nsh.samples.at45s.gpu.percent $p.flutter.samples.at45s.gpu.percent),
    (Get-Row 'GPU memory at 25 s, dedicated (MiB)' $p.nsh.samples.at25s.gpu.dedicatedMiB $p.flutter.samples.at25s.gpu.dedicatedMiB),
    (Get-Row 'GPU memory at 25 s, shared (MiB)' $p.nsh.samples.at25s.gpu.sharedMiB $p.flutter.samples.at25s.gpu.sharedMiB),
    (Get-Row 'App folder (MiB)' $result.size.nshMiB $result.size.flutterMiB)
)
$table = $rows -join "`n"
Write-Host $table
foreach ($app in 'nsh', 'flutter') {
    Write-Host "CPU seconds by thread, $app, idle, 10 s to 20 s:"
    $use = $i[$app].samples.threadsTo20s
    if ($use) { foreach ($k in $use.Keys) { Write-Host ("  {0,-40} {1}" -f $k, $use[$k]) } }
}
foreach ($name in 'nsh', 'nshFull', 'flutter') {
    Write-Host "CPU seconds by thread, $name, 15 s to 25 s of playing:"
    $use = $p[$name].samples.threadsTo25s
    if ($use) { foreach ($k in $use.Keys) { Write-Host ("  {0,-40} {1}" -f $k, $use[$k]) } }
}
if ($env:GITHUB_STEP_SUMMARY) { "## NSH shell vs Flutter app`n`n$($result.machine.cpu), $($result.machine.cores) cores, $($result.machine.memoryGiB) GiB`n`n$table`n" | Add-Content -LiteralPath $env:GITHUB_STEP_SUMMARY }
if (Test-Path $smoke) { Copy-Item $smoke (Join-Path (Split-Path $Out) 'flutter-smoke.json') }
