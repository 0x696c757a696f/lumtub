# The shader cache check (windows/shader_cache): starts Lumtub twice with
# an empty data folder. The first start compiles its shaders and keeps
# them; the second must find nearly all of them kept and compile few new.
# Each start must also upload pictures on the raster thread
# (windows/runner/image_uploads.cpp).
#
#   shader-cache-check.ps1 <lumtub.exe> <output folder>
param([string]$Exe, [string]$Out)
$ErrorActionPreference = 'Stop'
New-Item -ItemType Directory -Force -Path $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$appData = Join-Path $Out 'localappdata'
New-Item -ItemType Directory -Force -Path $appData | Out-Null
$env:LOCALAPPDATA = $appData
$shaders = Join-Path $appData 'Lumtub\cache\shaders'
$log = Join-Path $appData 'Lumtub\logs\lumtub.log'

$library = Join-Path (Split-Path -Parent $Exe) 'shader-cache\d3dcompiler_47.dll'
if (-not (Test-Path -LiteralPath $library)) { throw "The package has no $library." }

function Start-Once([int]$Round) {
  $app = Start-Process -FilePath $Exe -PassThru `
    -RedirectStandardOutput (Join-Path $Out "stdout-$Round.txt") `
    -RedirectStandardError (Join-Path $Out "stderr-$Round.txt")
  Start-Sleep -Seconds 45
  if ($app.HasExited) { throw "Lumtub ended by itself in round $Round (exit code $($app.ExitCode))." }
  Stop-Process -Id $app.Id -Force
  $app.WaitForExit()
  Start-Sleep -Seconds 2
  $kept = @(Get-ChildItem -LiteralPath $shaders -Filter '*.bin' -File -ErrorAction SilentlyContinue).Count
  $frame = Select-String -LiteralPath $log -Pattern 'First frame shown' -ErrorAction SilentlyContinue | Select-Object -Last 1
  Write-Host "Round ${Round}: $kept shaders kept; $($frame.Line)"
  # windows/runner/image_uploads.cpp must find the engine's callback; when
  # Flutter changes its code, the IO thread's uploads (lumtub#443) are back.
  if ($frame -and $frame.Line -notmatch 'pictures upload on the raster thread') {
    throw "Pictures still upload on the engine's IO thread: $($frame.Line)"
  }
  return $kept
}

$first = Start-Once 1
$second = Start-Once 2
Copy-Item -LiteralPath $log -Destination (Join-Path $Out 'lumtub.log') -ErrorAction SilentlyContinue
if ($first -lt 5) { throw "The first start kept only $first shaders." }
$new = $second - $first
if ($new -gt [Math]::Max(5, [int]($first / 4))) {
  throw "The second start compiled $new shaders again out of $first kept: the cache is not being read."
}
Write-Host "The second start found its shaders kept ($new new of $second)."
