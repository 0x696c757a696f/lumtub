# CPU seconds each app uses from 35 s to 45 s of playing the same video,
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

$cases = [ordered]@{
    'old, subtitles' = @($OldExe, @{ LUMTUB_NSH_BENCH_VIDEO = $withLines })
    'new, subtitles' = @($NewExe, @{ LUMTUB_NSH_BENCH_VIDEO = $withLines })
    'new, no subtitles' = @($NewExe, @{ LUMTUB_NSH_BENCH_VIDEO = $Video })
    'Flutter, no subtitles' = @($FlutterExe, @{
            LUMTUB_SMOKE = (Join-Path $folder 'smoke.json'); LUMTUB_SMOKE_VIDEO = $Video; LUMTUB_SMOKE_HOLD = '50'; LUMTUB_SMOKE_WATCH_PAGE = '1'
        })
}
$found = @{}
for ($round = 1; $round -le $Rounds; $round++) {
    foreach ($name in $cases.Keys) {
        $exe, $environment = $cases[$name]
        Stop-Mine $exe
        $info = [System.Diagnostics.ProcessStartInfo]::new($exe)
        $info.UseShellExecute = $false
        $info.WorkingDirectory = Split-Path $exe
        foreach ($key in $environment.Keys) { $info.Environment[$key] = $environment[$key] }
        $clock = [System.Diagnostics.Stopwatch]::StartNew()
        [System.Diagnostics.Process]::Start($info) | Out-Null
        Start-Sleep -Milliseconds (35000 - $clock.ElapsedMilliseconds)
        $before = Get-Cpu $exe
        $from = $clock.Elapsed.TotalSeconds
        Start-Sleep -Seconds 10
        $after = Get-Cpu $exe
        $span = $clock.Elapsed.TotalSeconds - $from
        Stop-Mine $exe
        if ($null -eq $before -or $null -eq $after) { Write-Host "ROUND $round $name exited"; continue }
        $value = [math]::Round(($after - $before) * 10 / $span, 2)
        $found[$name] = @($found[$name] | Where-Object { $_ -ne $null }) + $value
        Write-Host "ROUND $round $name $value"
    }
}
Write-Host "CPU $((Get-CimInstance Win32_Processor | Select-Object -First 1).Name), $([Environment]::ProcessorCount) threads"
foreach ($name in $cases.Keys) {
    $sorted = @($found[$name] | Sort-Object)
    if ($sorted.Count) { Write-Host "RESULT $name median $($sorted[[int][math]::Floor($sorted.Count / 2)]) from $($sorted[0]) to $($sorted[-1]) of $($sorted.Count)" }
}
