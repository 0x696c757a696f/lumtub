# The Windows packages of one processor: the package folder of `nsh package` gets libmpv and its licences,
# the Visual C++ runtime, LICENSE and NOTICE, and becomes the zip
# Lumtub_<version>_<package>.zip and the installer
# Lumtub_<version>_<package>-setup.exe in Out.
#
# A package without nsh- is a formal release's: the installer is then the
# Flutter app's own, which updates an installed one in its folder and takes
# its leftover files away.
#
# Usage: nsh-shell/ci/windows-package.ps1 -Package nsh-windows-x64 -Folder <package folder> -Out <folder> [-Libmpv <unpacked archive> -LibmpvTag <its release>]
# Run from the repository's root with LUMTUB_VERSION set. Without -Libmpv
# the archive .github/pins.env names for the processor is downloaded.
param(
  [Parameter(Mandatory)][ValidatePattern('^(nsh-)?windows-(x64|x64-v3|arm64)$')][string]$Package,
  [Parameter(Mandatory)][string]$Folder,
  [Parameter(Mandatory)][string]$Out,
  [string]$Libmpv,
  [string]$LibmpvTag
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
if (-not $env:LUMTUB_VERSION) { throw 'LUMTUB_VERSION is not set.' }
$packageArch = $Package -replace '^(nsh-)?windows-', ''
$installArch = if ($packageArch -eq 'arm64') { 'arm64' } else { 'x64' }
$Folder = (Resolve-Path -LiteralPath $Folder).Path
if (-not (Test-Path -LiteralPath (Join-Path $Folder 'nsh/icon.ico'))) { throw 'The app has no icon of its own.' }

$flavor = @{ 'x64' = 'x86_64'; 'x64-v3' = 'x86_64-v3'; 'arm64' = 'aarch64' }[$packageArch]
if (-not $Libmpv) {
  $pins = @{}
  foreach ($line in Get-Content -LiteralPath '.github/pins.env') {
    if ($line -match '^([A-Z0-9_]+)=(.*)$') { $pins[$Matches[1]] = $Matches[2] }
  }
  $LibmpvTag = $pins['WINDOWS_MPV_RELEASE']
}
if ($LibmpvTag -notmatch '^libmpv-[0-9]{8}-[0-9a-f]{7,40}$') { throw "Unexpected libmpv release: $LibmpvTag" }
if (-not $Libmpv) {
  $expected = $pins['WINDOWS_MPV_SHA256_' + ($flavor.ToUpperInvariant() -replace '-', '_')]
  if ($expected -notmatch '^[0-9a-f]{64}$') { throw "pins.env has no SHA-256 for $flavor." }
  $archive = Join-Path $env:RUNNER_TEMP 'libmpv.7z'
  Invoke-WebRequest -MaximumRetryCount 5 -RetryIntervalSec 5 -Uri "https://github.com/0x696c757a696f/lumtub-media-builds/releases/download/$LibmpvTag/libmpv-windows-$flavor-$LibmpvTag.7z" -OutFile $archive
  $sum = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
  if ($sum -ne $expected) { throw "The libmpv archive has SHA-256 $sum, not $expected." }
  $Libmpv = Join-Path $env:RUNNER_TEMP 'libmpv'
  7z x -y "-o$Libmpv" $archive | Out-Null
  if ($LASTEXITCODE -ne 0) { throw 'The libmpv archive did not unpack.' }
}
$mpv = Get-ChildItem -LiteralPath $Libmpv -Recurse -File -Filter 'libmpv-2.dll' | Select-Object -First 1
if (-not $mpv) { throw 'The libmpv archive has no libmpv-2.dll.' }
Copy-Item -LiteralPath $mpv.FullName -Destination $Folder -Force
# Which build it is: the app looks for a newer one, and drops a downloaded
# one an update of the app has overtaken.
"$LibmpvTag`n$flavor`n" | Out-File -FilePath (Join-Path $Folder 'libmpv-version.txt') -Encoding ascii -NoNewline
# The licences of everything linked into the DLL, its sources and build
# manifest, as NOTICE says.
$licenses = Join-Path $Folder 'licenses/libmpv'
New-Item -ItemType Directory -Force -Path $licenses | Out-Null
Copy-Item (Join-Path $Libmpv 'licenses/*') $licenses
Copy-Item (Join-Path $Libmpv 'manifest.txt') $licenses
Copy-Item LICENSE, NOTICE $Folder

# yt-dlp solves YouTube's challenges with this instead of starting Deno
# (ytdlp.rs `solver`). A folder packaged before has it.
if (-not (Test-Path -LiteralPath (Join-Path $Folder 'lumtub_solver.dll'))) {
  # With Control Flow Guard, as the app (docs/SECURITY.md).
  $env:RUSTFLAGS = '-C control-flow-guard'
  cargo build --release --locked --manifest-path native/lumtub_core/Cargo.toml -p lumtub-solver
  if ($LASTEXITCODE -ne 0) { throw 'lumtub_solver.dll was not built.' }
  Copy-Item -LiteralPath 'native/lumtub_core/target/release/lumtub_solver.dll' -Destination $Folder
}

# A fresh Windows has no Visual C++ runtime. The redistributable DLLs come
# from the Visual Studio that built the app, so they are never older than it
# needs; every one a bundled program imports must be there.
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$install = & $vswhere -latest -products * -property installationPath
if (-not $install) { throw 'Visual Studio not found.' }
$redist = Join-Path $install 'VC\Redist\MSVC'
$crt = Get-ChildItem -LiteralPath $redist -Directory | Where-Object { $_.Name -match '^\d+(\.\d+)+$' } |
  Sort-Object { [version]$_.Name } -Descending |
  ForEach-Object { Get-ChildItem -LiteralPath (Join-Path $_.FullName $installArch) -Directory -Filter 'Microsoft.VC*.CRT' -ErrorAction SilentlyContinue } |
  Select-Object -First 1
if (-not $crt) { throw "No $installArch Visual C++ runtime under $redist." }
Write-Host "Visual C++ runtime from $($crt.FullName)"
Copy-Item -Path (Join-Path $crt.FullName '*.dll') -Destination $Folder -Force
$dumpbin = Get-ChildItem -LiteralPath $install -Filter dumpbin.exe -File -Recurse | Select-Object -First 1
if (-not $dumpbin) { throw 'dumpbin.exe not found.' }
$missing = @()
foreach ($file in Get-ChildItem -LiteralPath $Folder -Recurse -Include *.dll, *.exe) {
  $dependents = & $dumpbin.FullName /dependents $file.FullName | Out-String
  foreach ($m in [regex]::Matches($dependents, '(?im)^\s+((?:msvcp|vcruntime|concrt|vccorlib|vcomp)\d+\w*\.dll)\s*$')) {
    $name = $m.Groups[1].Value
    if (-not (Test-Path -LiteralPath (Join-Path $Folder $name))) { $missing += "$($file.Name) needs $name" }
  }
}
if ($missing) { throw ('Not bundled: ' + (($missing | Sort-Object -Unique) -join '; ')) }

New-Item -ItemType Directory -Force -Path $Out | Out-Null
$Out = (Resolve-Path -LiteralPath $Out).Path
$zip = Join-Path $Out "Lumtub_$($env:LUMTUB_VERSION)_$Package.zip"
Compress-Archive -Path (Join-Path $Folder '*') -DestinationPath $zip
# The zip is portable (ci/nsh-portable.patch); the installer is made of the
# same folder and is not, so the marker goes into the zip alone.
$marker = Join-Path $env:RUNNER_TEMP 'portable.txt'
"Lumtub keeps its settings, cache and logs in the userdata folder next to this file.`r`nDelete this file to keep them in %LOCALAPPDATA%\Lumtub instead." |
  Out-File -FilePath $marker -Encoding ascii
Compress-Archive -Path $marker -DestinationPath $zip -Update

# The installer is the Flutter app's (windows/installer/lumtub.iss). Every
# change must find its text, so a change to lumtub.iss cannot drop one
# unnoticed.
$script = Get-Content -Raw -LiteralPath 'windows/installer/lumtub.iss'
$testId = 'B8E4D2A7-51C3-4F0E-9D6B-2A7C4E8F1B53'
$cleanup = [regex]'(?s)\[InstallDelete\].*?(?=\[Icons\])'
if (-not $cleanup.IsMatch($script)) { throw 'lumtub.iss no longer has [InstallDelete] before [Icons].' }
# The oldest Windows NSH runs on, 10 1809: an older one keeps what it has.
if (-not $script.Contains('MinVersion=10.0')) { throw 'lumtub.iss no longer has: MinVersion=10.0' }
$script = $script.Replace('MinVersion=10.0', 'MinVersion=10.0.17763')
if ($Package.StartsWith('nsh-')) {
  # A test build has an identity of its own, "Lumtub NSH": with the Flutter
  # app's AppId it would replace an installed Flutter app.
  $changes = [ordered]@{
    '6F1C2E9A-3B7D-4C55-9E2A-8D4F1A7B9C31'        = $testId
    'AppName=Lumtub'                              = 'AppName=Lumtub NSH'
    'AppVerName=Lumtub '                          = 'AppVerName=Lumtub NSH '
    '{autopf}\Lumtub'                             = '{autopf}\Lumtub NSH'
    'DefaultGroupName=Lumtub'                     = 'DefaultGroupName=Lumtub NSH'
    '{group}\Lumtub'                              = '{group}\Lumtub NSH'
    '{cm:UninstallProgram,Lumtub}'                = '{cm:UninstallProgram,Lumtub NSH}'
    '{autodesktop}\Lumtub"'                       = '{autodesktop}\Lumtub NSH"'
    '_windows-{#PackageArch}-setup'               = '_nsh-windows-{#PackageArch}-setup'
  }
  foreach ($change in $changes.GetEnumerator()) {
    if (-not $script.Contains($change.Key)) { throw "lumtub.iss no longer has: $($change.Key)" }
    $script = $script.Replace($change.Key, $change.Value)
  }
  # Nothing of the old YTPlus name is this app's to delete.
  $script = $cleanup.Replace($script, '')
} else {
  # The Flutter app's files, and the entries of a test build this release
  # updates: its folder is now this app's.
  $lines = Get-Content -LiteralPath 'nsh-shell/ext/lumtub-native/flutter-files.txt' |
    Where-Object { $_ -and -not $_.StartsWith('#') } |
    ForEach-Object {
      $type = if ($_.EndsWith('/')) { 'filesandordirs' } else { 'files' }
      "Type: $type; Name: `"{app}\$($_.TrimEnd('/').Replace('/', '\'))`""
    }
  $lines += 'Type: dirifempty; Name: "{app}\data"'
  $lines += 'Type: filesandordirs; Name: "{autoprograms}\Lumtub NSH"; Check: TakesTestBuild'
  $lines += 'Type: files; Name: "{autodesktop}\Lumtub NSH.lnk"; Check: TakesTestBuild'
  $script = $cleanup.Replace($script, { param($found) $found.Value.TrimEnd() + "`r`n" + ($lines -join "`r`n") + "`r`n`r`n" }, 1)
  $script = $script.TrimEnd() + "`r`n" + @"

const
  TestBuildKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{$testId}_is1';

// Whether this folder is an installed test build's.
function TakesTestBuild(): Boolean;
var
  Folder: String;
begin
  Result := RegQueryStringValue(HKCU, TestBuildKey, 'InstallLocation', Folder) and
    (CompareText(AddBackslash(Folder), AddBackslash(ExpandConstant('{app}'))) = 0);
end;

<event('CurStepChanged')>
procedure ForgetTestBuild(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and TakesTestBuild() then
    RegDeleteKeyIncludingSubkeys(HKCU, TestBuildKey);
end;
"@
}
# Beside lumtub.iss, so its relative paths hold.
$iss = 'windows/installer/lumtub-nsh.iss'
Set-Content -LiteralPath $iss -Value $script -Encoding utf8BOM

$iscc = Get-Command iscc.exe -ErrorAction SilentlyContinue
if (-not $iscc) {
  $default = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
  if (-not (Test-Path -LiteralPath $default)) { choco install innosetup -y --no-progress | Out-Null }
  $iscc = Get-Item -LiteralPath $default
}
$compiler = if ($iscc.Source) { $iscc.Source } else { $iscc.FullName }
& $compiler "/DAppVersion=$env:LUMTUB_VERSION" "/DSourceDir=$Folder" "/DOutputDir=$Out" "/DPackageArch=$packageArch" "/DInstallArch=$installArch" $iss
if ($LASTEXITCODE -ne 0) { throw 'Inno Setup failed.' }
Remove-Item -LiteralPath $iss
