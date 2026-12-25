# A probe, never merged: does the script that installs a portable update run
# to its end when Lumtub starts it the way it does?
param([Parameter(Mandatory)] [string] $NshExe, [Parameter(Mandatory)] [string] $Zip)
$ErrorActionPreference = 'Stop'
$work = Join-Path $env:RUNNER_TEMP 'update probe'
New-Item -ItemType Directory -Force -Path $work | Out-Null
$launcher = Join-Path $work 'launcher.exe'
$source = Join-Path $PSScriptRoot 'launcher.cs'
& "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -Command "Add-Type -Path '$source' -OutputAssembly '$launcher' -OutputType WindowsApplication"
if (-not (Test-Path $launcher)) { throw 'The launcher was not built.' }
Write-Host "Windows PowerShell: $(& "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -Command '$PSVersionTable.PSVersion.ToString()')"

$ways = [ordered]@{
    'as Lumtub does' = @('none', '08000008', 'hidden')
    'no window alone' = @('none', '08000000', 'hidden')
    'no window, own group' = @('none', '08000200', 'hidden')
    'detached alone' = @('none', '00000008', 'hidden')
    'detached, no window style' = @('none', '00000008', 'shown')
}
foreach ($mode in $ways.Keys) {
    $folder = Join-Path $work "lumtub nsh $($mode -replace '[ ,]+', '-')"
    Copy-Item -LiteralPath (Split-Path $NshExe) -Destination $folder -Recurse
    Remove-Item -LiteralPath (Join-Path $folder 'LICENSE') -Force
    Remove-Item -LiteralPath (Join-Path $folder 'portable.txt') -Force -ErrorAction SilentlyContinue
    $updates = Join-Path $work "updates $($mode -replace '[ ,]+', '-')"
    New-Item -ItemType Directory -Force -Path $updates | Out-Null
    $package = Join-Path $updates 'Lumtub_0.3.0-probe_nsh-windows-x64.zip'
    Copy-Item -LiteralPath $Zip -Destination $package
    $log = Join-Path $updates 'update.log'
    $exe = Join-Path $folder 'Lumtub.exe'
    $template = Join-Path $updates 'template.ps1'
    @(
        "`$ErrorActionPreference = 'Stop'"
        'try {'
        '  Wait-Process -Id @PID@ -Timeout 120 -ErrorAction SilentlyContinue'
        "  `$unpacked = Join-Path `$env:TEMP ('lumtub-update-' + [guid]::NewGuid())"
        "  Expand-Archive -LiteralPath '$package' -DestinationPath `$unpacked -Force"
        "  Remove-Item -LiteralPath (Join-Path `$unpacked 'portable.txt') -Force -ErrorAction SilentlyContinue"
        "  Copy-Item -Path (Join-Path `$unpacked '*') -Destination '$folder' -Recurse -Force"
        "  Remove-Item -LiteralPath `$unpacked -Recurse -Force"
        "  Remove-Item -LiteralPath '$package' -Force"
        "  `"`$(Get-Date -Format o) updated`" | Out-File -FilePath '$log' -Append -Encoding utf8"
        '} catch {'
        "  `"`$(Get-Date -Format o) `$_`" | Out-File -FilePath '$log' -Append -Encoding utf8"
        '}'
        "Start-Process -FilePath '$exe'"
    ) -join "`r`n" | Set-Content -LiteralPath $template -Encoding utf8 -NoNewline
    $script = Join-Path $updates 'install-update.ps1'
    $began = Get-Date
    Start-Process -FilePath $launcher -ArgumentList "`"$template`"", "`"$script`"", $ways[$mode][0], $ways[$mode][1], $ways[$mode][2]
    $done = $false
    foreach ($try in 1..100) {
        Start-Sleep -Seconds 2
        if ($try -eq 3) {
            Write-Host "${mode}: $(Get-Content -LiteralPath "$script.launched" -ErrorAction SilentlyContinue)"
            Get-CimInstance Win32_Process -Filter "Name = 'powershell.exe'" | ForEach-Object {
                Write-Host "${mode}: after 6 s, powershell.exe $($_.ProcessId) runs: $($_.CommandLine)"
            }
        }
        if (Test-Path $log) { $done = $true; break }
        if ($try -ge 5 -and -not (Get-Process -Name powershell -ErrorAction SilentlyContinue)) { break }
    }
    $took = [int]((Get-Date) - $began).TotalSeconds
    if ($done) {
        Start-Sleep -Seconds 5
        Write-Host "${mode}: update.log after $took s: $(Get-Content -LiteralPath $log -Raw)"
    } else {
        Write-Host "${mode}: no update.log after $took s"
        Get-CimInstance Win32_Process -Filter "Name = 'powershell.exe'" | ForEach-Object {
            Write-Host "${mode}: still running: powershell.exe $($_.ProcessId): $($_.CommandLine)"
        }
    }
    Write-Host "${mode}: the removed file is back: $(Test-Path (Join-Path $folder 'LICENSE')); the package is gone: $(-not (Test-Path $package))"
    $started = @(Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe })
    Write-Host "${mode}: Lumtub started again: $($started.Count -gt 0)"
    $started | Stop-Process -Force -ErrorAction SilentlyContinue
    Get-Process -Name powershell -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
}
