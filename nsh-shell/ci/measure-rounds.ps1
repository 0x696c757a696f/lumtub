# CPU seconds each app uses from 28 s to 38 s of playing the same video,
# in rounds: every app once a round, so what drifts on the machine meets
# all of them alike.
param(
    [Parameter(Mandatory)] [string] $OldExe,
    [Parameter(Mandatory)] [string] $NewExe,
    [Parameter(Mandatory)] [string] $FlutterExe,
    [Parameter(Mandatory)] [string] $Video,
    [int] $Rounds = 5
)
$ErrorActionPreference = 'Stop'
$folder = Split-Path $Video
# The subtitles are in the file: with LUMTUB_NSH_BENCH_MPV set the app never
# changes its scaling, so nothing measured with it says what a user gets.
$withLines = Join-Path $folder 'subs.mkv'

function Get-Tree([int] $RootId) {
    $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId
    $ids = [System.Collections.Generic.List[int]]::new()
    $ids.Add($RootId)
    for ($i = 0; $i -lt $ids.Count; $i++) {
        foreach ($p in $all) { if ($p.ParentProcessId -eq $ids[$i] -and -not $ids.Contains([int]$p.ProcessId)) { $ids.Add([int]$p.ProcessId) } }
    }
    $ids | ForEach-Object { Get-Process -Id $_ -ErrorAction SilentlyContinue }
}
function Get-Mine([string] $Exe) {
    $full = (Resolve-Path $Exe).Path
    Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $full } | Sort-Object StartTime -Descending
}
function Stop-Mine([string] $Exe) {
    Get-Mine $Exe | ForEach-Object { & taskkill.exe /PID $_.Id /T /F 2>$null | Out-Null }
    Start-Sleep -Seconds 2
}
function Get-Cpu([string] $Exe) {
    $app = Get-Mine $Exe | Select-Object -First 1
    if (-not $app) { return $null }
    (Get-Tree $app.Id | ForEach-Object { $_.TotalProcessorTime.TotalSeconds } | Measure-Object -Sum).Sum
}

Add-Type @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
public static class Windows {
    public delegate bool EnumProc(IntPtr hwnd, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumWindows(EnumProc proc, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr parent, EnumProc proc, IntPtr data);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr hwnd, IntPtr after, int x, int y, int w, int h, uint flags);
    [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr hwnd, int how);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr hwnd, System.Text.StringBuilder text, int max);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
    static List<IntPtr> Of(uint pid) {
        var found = new List<IntPtr>();
        EnumWindows((hwnd, data) => {
            uint owner; RECT r;
            GetWindowThreadProcessId(hwnd, out owner);
            if (owner == pid && IsWindowVisible(hwnd) && GetWindowRect(hwnd, out r) && r.Right - r.Left >= 200 && r.Bottom - r.Top >= 150) found.Add(hwnd);
            return true;
        }, IntPtr.Zero);
        return found;
    }
    static string Text(IntPtr hwnd) {
        var name = new System.Text.StringBuilder(200); RECT r;
        GetClassName(hwnd, name, 200); GetWindowRect(hwnd, out r);
        return name + " " + (r.Right - r.Left) + "x" + (r.Bottom - r.Top);
    }
    static IntPtr Main(uint pid) {
        IntPtr best = IntPtr.Zero; long most = 0;
        foreach (var hwnd in Of(pid)) { RECT r; GetWindowRect(hwnd, out r); long area = (long)(r.Right - r.Left) * (r.Bottom - r.Top); if (area > most) { most = area; best = hwnd; } }
        return best;
    }
    public static void Resize(uint pid, int w, int h) { SetWindowPos(Main(pid), IntPtr.Zero, 0, 0, w, h, 0x0016); }
    public static void Minimise(uint pid) { ShowWindow(Main(pid), 6); }
    public static string List(uint pid) {
        var all = new List<string>();
        foreach (var hwnd in Of(pid)) {
            all.Add(Text(hwnd));
            EnumChildWindows(hwnd, (child, data) => { if (IsWindowVisible(child)) all.Add("- " + Text(child)); return true; }, IntPtr.Zero);
        }
        return string.Join(", ", all);
    }
}
'@

$nsh = @{ LUMTUB_NSH_BENCH_VIDEO = $Video }
$flutter = @{ LUMTUB_SMOKE = (Join-Path $folder 'smoke.json'); LUMTUB_SMOKE_VIDEO = $Video; LUMTUB_SMOKE_HOLD = '50'; LUMTUB_SMOKE_WATCH_PAGE = '1' }
$cases = [ordered]@{
    'NSH new' = @($NewExe, $nsh, 1280, 800)
    'NSH 0.3.0' = @($OldExe, $nsh, 1280, 800)
    'Flutter' = @($FlutterExe, $flutter, 1280, 800)
    'NSH new minimised' = @($NewExe, $nsh, 0, 0)
    'NSH 0.3.0 minimised' = @($OldExe, $nsh, 0, 0)
}
$held = @{}
$found = @{}
for ($round = 1; $round -le $Rounds; $round++) {
    foreach ($name in $cases.Keys) {
        $exe, $environment, $width, $height = $cases[$name]
        Stop-Mine $exe
        $info = [System.Diagnostics.ProcessStartInfo]::new($exe)
        $info.UseShellExecute = $false
        $info.WorkingDirectory = Split-Path $exe
        foreach ($key in $environment.Keys) { $info.Environment[$key] = $environment[$key] }
        $clock = [System.Diagnostics.Stopwatch]::StartNew()
        [System.Diagnostics.Process]::Start($info) | Out-Null
        Start-Sleep -Milliseconds (15000 - $clock.ElapsedMilliseconds)
        $id = (Get-Mine $exe | Select-Object -First 1).Id
        if ($id) { if ($width) { [Windows]::Resize($id, $width, $height) } else { [Windows]::Minimise($id) } }
        Start-Sleep -Milliseconds (28000 - $clock.ElapsedMilliseconds)
        if ($round -eq 1 -and $id) { Write-Host "SIZES $name $([Windows]::List($id))" }
        $before = Get-Cpu $exe
        $from = $clock.Elapsed.TotalSeconds
        Start-Sleep -Seconds 10
        $after = Get-Cpu $exe
        $span = $clock.Elapsed.TotalSeconds - $from
        $memory = [math]::Round((Get-Mine $exe | Select-Object -First 1).WorkingSet64 / 1MB)
        Stop-Mine $exe
        if ($null -eq $before -or $null -eq $after) { Write-Host "ROUND $round $name exited"; continue }
        $value = [math]::Round(($after - $before) * 10 / $span, 2)
        $found[$name] = @($found[$name] | Where-Object { $_ -ne $null }) + $value
        $held[$name] = @($held[$name] | Where-Object { $_ -ne $null }) + $memory
        Write-Host "ROUND $round $name $value s, $memory MiB"
    }
}
Write-Host "CPU $((Get-CimInstance Win32_Processor | Select-Object -First 1).Name), $([Environment]::ProcessorCount) threads"
foreach ($name in $cases.Keys) {
    $sorted = @($found[$name] | Sort-Object)
    if ($sorted.Count) { Write-Host "RESULT $name median $($sorted[[int][math]::Floor($sorted.Count / 2)]) from $($sorted[0]) to $($sorted[-1]) of $($sorted.Count)" }
    $memory = @($held[$name] | Sort-Object)
    if ($memory.Count) { Write-Host "MEMORY $name median $($memory[[int][math]::Floor($memory.Count / 2)]) MiB from $($memory[0]) to $($memory[-1])" }
}
exit 0
