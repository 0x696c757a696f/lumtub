# Where the memory of the apps lies: the pages in the working set by kind,
# by file and by allocation, idle and while a video plays.
param(
    [Parameter(Mandatory)] [string] $NshExe,
    [Parameter(Mandatory)] [string] $FlutterExe,
    [Parameter(Mandatory)] [string] $Video
)
$ErrorActionPreference = 'Stop'
$folder = Split-Path $Video
Add-Type @'
using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
public static class Pages {
    [StructLayout(LayoutKind.Sequential)] struct Info { public IntPtr Base, Allocation; public uint AllocationProtect; public ushort Partition; public IntPtr Size; public uint State, Protect, Type; }
    [StructLayout(LayoutKind.Sequential)] struct Page { public IntPtr Address; public ulong Flags; }
    [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint access, bool inherit, int id);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
    [DllImport("kernel32.dll")] static extern IntPtr VirtualQueryEx(IntPtr process, IntPtr at, out Info info, IntPtr size);
    [DllImport("psapi.dll")] static extern bool QueryWorkingSetEx(IntPtr process, [In, Out] Page[] pages, int size);
    [DllImport("psapi.dll", CharSet = CharSet.Unicode)] static extern uint GetMappedFileName(IntPtr process, IntPtr at, StringBuilder name, uint size);
    static void Add(Dictionary<string, long[]> into, string key, long committed, long resident) {
        long[] sum; if (!into.TryGetValue(key, out sum)) into[key] = sum = new long[3];
        sum[0] += committed; sum[1] += resident; sum[2]++;
    }
    static void Show(StringBuilder to, string title, Dictionary<string, long[]> sums, int most) {
        foreach (var row in sums.OrderByDescending(r => r.Value[1]).Take(most))
            to.AppendLine(title + " " + row.Key + ": resident " + (row.Value[1] / 1048576.0).ToString("0.0") + " of " + (row.Value[0] / 1048576.0).ToString("0.0") + " MiB in " + row.Value[2]);
    }
    public static string Of(int id) {
        var process = OpenProcess(0x0410, false, id);
        var kinds = new Dictionary<string, long[]>(); var files = new Dictionary<string, long[]>();
        var sizes = new Dictionary<string, long[]>(); var blocks = new Dictionary<string, long[]>();
        var allocations = new Dictionary<long, long[]>();
        long at = 0; Info info;
        while (VirtualQueryEx(process, (IntPtr)at, out info, (IntPtr)Marshal.SizeOf(typeof(Info))) != IntPtr.Zero) {
            long size = (long)info.Size;
            if (info.State == 0x1000) {
                long resident = 0; int count = (int)Math.Min(size / 4096, 1 << 22);
                for (int from = 0; from < count; from += 65536) {
                    var pages = new Page[Math.Min(65536, count - from)];
                    for (int i = 0; i < pages.Length; i++) pages[i].Address = (IntPtr)((long)info.Base + (from + (long)i) * 4096);
                    if (QueryWorkingSetEx(process, pages, pages.Length * Marshal.SizeOf(typeof(Page)))) foreach (var p in pages) if ((p.Flags & 1) != 0) resident += 4096;
                }
                string kind = info.Type == 0x1000000 ? "image" : info.Type == 0x40000 ? "mapped" : "private";
                Add(kinds, kind, size, resident);
                if (kind != "private") {
                    var name = new StringBuilder(1000);
                    string file = GetMappedFileName(process, info.Base, name, 1000) > 0 ? System.IO.Path.GetFileName(name.ToString()) : "no file";
                    Add(files, kind + " " + file, size, resident);
                } else {
                    long key = (long)info.Allocation; long[] sum;
                    if (!allocations.TryGetValue(key, out sum)) allocations[key] = sum = new long[2];
                    sum[0] += size; sum[1] += resident;
                }
            }
            long next = (long)info.Base + size; if (next <= at) break; at = next;
        }
        foreach (var a in allocations.Values) {
            double mib = a[0] / 1048576.0;
            string bucket = mib < 0.25 ? "under 0.25" : mib < 1 ? "0.25 to 1" : mib < 4 ? "1 to 4" : mib < 16 ? "4 to 16" : mib < 64 ? "16 to 64" : "64 and more";
            Add(sizes, bucket + " MiB", a[0], a[1]);
            if (mib >= 2) Add(blocks, mib.ToString("0.0") + " MiB", a[0], a[1]);
        }
        CloseHandle(process);
        var text = new StringBuilder();
        Show(text, "KIND", kinds, 3); Show(text, "FILE", files, 22); Show(text, "PRIVATE", sizes, 6); Show(text, "BLOCK", blocks, 22);
        return text.ToString();
    }
}
'@
function Get-Mine([string] $Exe) {
    $full = (Resolve-Path $Exe).Path
    Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $full } | Sort-Object StartTime -Descending | Select-Object -First 1
}
function Measure-App([string] $Name, [string] $Exe, [hashtable] $Environment, [int[]] $Seconds) {
    $info = [System.Diagnostics.ProcessStartInfo]::new($Exe)
    $info.UseShellExecute = $false
    $info.WorkingDirectory = Split-Path $Exe
    foreach ($key in $Environment.Keys) { $info.Environment[$key] = $Environment[$key] }
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    [System.Diagnostics.Process]::Start($info) | Out-Null
    foreach ($second in $Seconds) {
        Start-Sleep -Milliseconds ([math]::Max(0, $second * 1000 - $clock.ElapsedMilliseconds))
        $app = Get-Mine $Exe
        if (-not $app) { Write-Host "MEMORY $Name exited"; return }
        Write-Host "MEMORY $Name at $second s: working set $([math]::Round($app.WorkingSet64 / 1MB)) MiB, private $([math]::Round($app.PrivateMemorySize64 / 1MB)) MiB, $($app.Threads.Count) threads"
        if ($second -eq $Seconds[-1]) { [Pages]::Of($app.Id).TrimEnd() -split "`r?`n" | ForEach-Object { Write-Host "  $Name $_" } }
    }
    & taskkill.exe /PID $app.Id /T /F 2>$null | Out-Null
    Start-Sleep -Seconds 2
}
$play = @{ LUMTUB_NSH_BENCH_VIDEO = $Video }
$smoke = @{ LUMTUB_SMOKE = (Join-Path $folder 'smoke.json'); LUMTUB_SMOKE_VIDEO = $Video; LUMTUB_SMOKE_HOLD = '50'; LUMTUB_SMOKE_WATCH_PAGE = '1' }
Measure-App 'NSH idle' $NshExe @{} @(5, 20)
Measure-App 'NSH playing' $NshExe $play @(5, 10, 20, 35)
Measure-App 'Flutter idle' $FlutterExe @{} @(5, 20)
Measure-App 'Flutter playing' $FlutterExe $smoke @(10, 20, 35)
