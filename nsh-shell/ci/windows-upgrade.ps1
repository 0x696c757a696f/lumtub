# Updates the released Flutter app to this one as that app does it itself
# (crates/lumtub-net/src/update.rs) and checks that everything is there: once
# an installed copy by the installer, once a portable one by the zip. The
# released app runs first, so that it makes its data folder, gets
# review/upgrade-data.json and has kept all of it. Afterwards this app must
# start in the same folder, have the library and the settings, and have left
# none of the Flutter app's files; what the released app kept is unchanged.
# Then the release before this one, made with NSH too, is updated both ways.
#
# Usage: nsh-shell/ci/windows-upgrade.ps1 -OldSetup <exe> -OldZip <zip> -LastSetup <exe> -LastZip <zip> -Setup <exe> -Zip <zip>
# The new packages are the ones windows-package.ps1 makes for a formal
# release. Run from the repository's root on a machine without Lumtub.
param(
  [Parameter(Mandatory)][string]$OldSetup,
  [Parameter(Mandatory)][string]$OldZip,
  [Parameter(Mandatory)][string]$LastSetup,
  [Parameter(Mandatory)][string]$LastZip,
  [Parameter(Mandatory)][string]$Setup,
  [Parameter(Mandatory)][string]$Zip
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$OldSetup, $OldZip, $LastSetup, $LastZip, $Setup, $Zip = $OldSetup, $OldZip, $LastSetup, $LastZip, $Setup, $Zip |
  ForEach-Object { (Resolve-Path $_).Path }
$uninstall = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{6F1C2E9A-3B7D-4C55-9E2A-8D4F1A7B9C31}_is1'

# Runs [Exe] until the log in [Data], which both apps write, says once more
# that it has shown itself, and ten seconds longer for its saves, then ends
# it. The released app can start itself again at a first run, so its
# processes are found by their file.
function Invoke-App([string]$Exe, [string]$Data) {
  $log = Join-Path $Data 'logs\lumtub.log'
  $count = { @(Select-String -LiteralPath $log -SimpleMatch 'First frame shown' -ErrorAction SilentlyContinue).Count }
  $before = & $count
  $running = { Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $Exe } }
  $stop = {
    & $running | ForEach-Object { & taskkill.exe /PID $_.Id /T /F 2>$null | Out-Null }
    Start-Sleep -Seconds 2
  }
  Start-Process -FilePath $Exe -WorkingDirectory (Split-Path $Exe)
  foreach ($second in 1..120) {
    Start-Sleep -Seconds 1
    if ((& $count) -gt $before) {
      Start-Sleep -Seconds 10
      if (-not (& $running)) { throw "$Exe ended by itself." }
      & $stop
      return
    }
  }
  & $stop
  if (Test-Path $log) { Get-Content -LiteralPath $log -Tail 40 }
  throw "$Exe showed no window in two minutes."
}

function Invoke-Setup([string]$File, [string[]]$Arguments) {
  $run = Start-Process -FilePath $File -ArgumentList $Arguments -Wait -PassThru
  if ($run.ExitCode -ne 0) { throw "$(Split-Path -Leaf $File) ended with $($run.ExitCode)." }
}

function Invoke-Check([string[]]$Arguments) {
  $lines = python -I nsh-shell/ci/upgrade.py @Arguments
  if ($LASTEXITCODE -ne 0) { $lines | Write-Host; throw "upgrade.py $($Arguments[0]) failed." }
  $lines
}

# The update of the copy in [Folder], whose data is in [Data] and whose
# interface storage goes to [Storage], by [Update].
function Test-Update([string]$Name, [string]$Folder, [string]$Data, [string]$Storage, [scriptblock]$Update) {
  Write-Host "== $Name"
  $exe = Join-Path $Folder 'lumtub.exe'
  Invoke-App $exe $Data
  Invoke-Check seed, $Data
  Invoke-App $exe $Data
  $before = Invoke-Check lists, $Data
  if (-not $before) { throw 'The released app kept nothing.' }
  $names = Get-Content -LiteralPath 'nsh-shell/ext/lumtub-native/flutter-files.txt' |
    Where-Object { $_ -and -not $_.StartsWith('#') }
  $missing = $names | Where-Object { -not (Test-Path (Join-Path $Folder $_)) }
  if ($missing) { throw "The released app has no $($missing -join ', '): flutter-files.txt is out of date." }

  & $Update
  if (-not (Test-Path (Join-Path $Folder 'nsh'))) { throw 'This app is not in the folder of the released one.' }
  Invoke-App $exe $Data
  Invoke-Check check, $Storage | Write-Host
  $after = Invoke-Check lists, $Data
  if (Compare-Object $before $after) { throw 'What the released app kept has changed.' }
  $left = $names | Where-Object { Test-Path (Join-Path $Folder $_) }
  if ($left) { throw "Left of the Flutter app: $($left -join ', ')" }
}

# The update of the last release's copy in [Folder], whose data the updates
# from the Flutter app left, by [Update]; it makes its storage anew.
function Test-NextUpdate([string]$Name, [string]$Folder, [string]$Data, [string]$Storage, [scriptblock]$Update) {
  Write-Host "== $Name"
  $exe = Join-Path $Folder 'lumtub.exe'
  Remove-Item -LiteralPath $Storage -Recurse
  Invoke-App $exe $Data
  Invoke-Check check, $Storage | Write-Host
  & $Update
  Invoke-App $exe $Data
  Invoke-Check check, $Storage | Write-Host
}

# The installer over the copy in [Folder], with the arguments
# `setup_arguments` gives.
function Invoke-Update([string]$Folder) {
  $log = Join-Path $work 'update.log'
  Remove-Item -LiteralPath $log -ErrorAction SilentlyContinue
  Invoke-Setup $Setup '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/CLOSEAPPLICATIONS', "/DIR=`"$Folder`"", "/LOG=`"$work\setup.log`"", '/WAITPID=0', "/UPDATELOG=`"$log`""
  if (-not (Select-String -LiteralPath $log -SimpleMatch 'updated' -Quiet)) { throw 'The installer noted no update.' }
}

$work = Join-Path $env:RUNNER_TEMP 'upgrade'
New-Item -ItemType Directory -Force -Path $work | Out-Null

# An installed copy.
Invoke-Setup $OldSetup '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'
$folder = (Get-ItemProperty $uninstall).InstallLocation.TrimEnd('\')
Test-Update 'Installed copy' $folder (Join-Path $env:LOCALAPPDATA 'Lumtub') (Join-Path $env:APPDATA 'io.github.lumtub.nsh') {
  Invoke-Update $folder
}
$entry = Get-ItemProperty $uninstall
$version = (Split-Path -Leaf $Setup) -replace '^Lumtub_([^_]+)_.*$', '$1'
if ($entry.DisplayVersion -ne $version) { throw "Windows lists Lumtub $($entry.DisplayVersion), not $version." }
if ($entry.InstallLocation.TrimEnd('\') -ne $folder) { throw 'The installer changed the folder.' }

# A portable copy, whose data is beside it.
$portable = Join-Path $work 'portable'
Expand-Archive -LiteralPath $OldZip -DestinationPath $portable
$data = Join-Path $portable 'userdata'
Test-Update 'Portable copy' $portable $data (Join-Path $data 'nsh') {
  Expand-Archive -LiteralPath $Zip -DestinationPath $portable -Force
}

# The entry in Windows' settings removes this app and keeps the data.
Invoke-Setup (Join-Path $folder 'unins000.exe') '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'
if (Test-Path $uninstall) { throw 'Lumtub is still listed after it was removed.' }
if (-not (Test-Path (Join-Path $env:LOCALAPPDATA 'Lumtub\data\lumtub.db'))) { throw 'Removing Lumtub took the data.' }

# The last release, installed and portable.
Invoke-Setup $LastSetup '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART'
$folder = (Get-ItemProperty $uninstall).InstallLocation.TrimEnd('\')
Test-NextUpdate 'Installed copy of the last release' $folder (Join-Path $env:LOCALAPPDATA 'Lumtub') (Join-Path $env:APPDATA 'io.github.lumtub.nsh') {
  Invoke-Update $folder
}
$listed = (Get-ItemProperty $uninstall).DisplayVersion
if ($listed -ne $version) { throw "Windows lists Lumtub $listed, not $version." }
$last = Join-Path $work 'last'
Expand-Archive -LiteralPath $LastZip -DestinationPath $last
Copy-Item -LiteralPath $data -Destination $last -Recurse
$data = Join-Path $last 'userdata'
Test-NextUpdate 'Portable copy of the last release' $last $data (Join-Path $data 'nsh') {
  Expand-Archive -LiteralPath $Zip -DestinationPath $last -Force
}
Write-Host 'All copies were updated and kept everything.'
