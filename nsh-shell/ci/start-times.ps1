param([string]$Zip)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
Get-MpComputerStatus -ErrorAction SilentlyContinue | Format-List RealTimeProtectionEnabled, AntivirusEnabled
$env:RUST_LOG = 'debug,nsh::perf=trace,nsh::startup=info'
function Start-One([string]$Folder, [string]$Label) {
  $exe = (Get-ChildItem -LiteralPath $Folder -Recurse -Filter 'Lumtub.exe' | Select-Object -First 1).FullName
  New-NetFirewallRule -DisplayName $Label -Direction Outbound -Program $exe -Action Block | Out-Null
  $data = Join-Path (Split-Path $exe) 'userdata'
  $from = (Get-Date).ToUniversalTime()
  $p = Start-Process -FilePath $exe -WorkingDirectory (Split-Path $exe) -PassThru
  $rows = @()
  $watch = [Diagnostics.Stopwatch]::StartNew()
  while ($watch.ElapsedMilliseconds -lt 9000) {
    $p.Refresh()
    if ($p.HasExited) { "ended: $($p.ExitCode)"; break }
    if ($rows.Count -lt 60) { $rows += "$($watch.ElapsedMilliseconds):$([int]$p.TotalProcessorTime.TotalMilliseconds)/$([int]($p.WorkingSet64/1MB))M/w$([int]($p.MainWindowHandle -ne 0))" }
    Start-Sleep -Milliseconds 80
  }
  & taskkill.exe /PID $p.Id /T /F 2>$null | Out-Null
  Start-Sleep -Seconds 1
  "=== $Label, started $($from.ToString('HH:mm:ss.fff'))"
  "elapsed:cpu/memory/window  $($rows -join ' ')"
  Get-ChildItem -LiteralPath $data, (Join-Path $env:APPDATA 'io.github.lumtub.nsh') -Recurse -Filter '*.log' -ErrorAction SilentlyContinue | ForEach-Object {
    "--- $($_.Name)"
    Get-Content -LiteralPath $_.FullName | Select-Object -First 170 | ForEach-Object { if ($_.Length -gt 260) { $_.Substring(0, 260) } else { $_ } }
    Remove-Item -LiteralPath $_.FullName -ErrorAction SilentlyContinue
  }
}
$a = Join-Path $env:RUNNER_TEMP 'a'
Expand-Archive -LiteralPath $Zip -DestinationPath $a
Start-One $a 'first start, new data'
Start-One $a 'second start'
Start-One $a 'third start'
$b = Join-Path $env:RUNNER_TEMP 'b'
Copy-Item -Recurse $a $b
Start-One $b 'new files, same data'
Start-One $b 'same again'
