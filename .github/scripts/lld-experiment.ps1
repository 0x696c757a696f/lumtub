# Temporary: link.exe against rust-lld for the core, timed on this runner.
$ErrorActionPreference = 'Stop'
$manifest = 'native/lumtub_core/Cargo.toml'
$lib = 'native/lumtub_core/src/lib.rs'

function Step([string] $label, [string[]] $cargoArgs) {
  (Get-Item $lib).LastWriteTime = Get-Date
  $watch = [Diagnostics.Stopwatch]::StartNew()
  & cargo @cargoArgs 2>&1 | Tee-Object -Variable out | Out-Null
  $code = $LASTEXITCODE
  $compiled = ($out | Select-String '^\s+Compiling ').Count
  Write-Host ("TIMING {0}: {1:n0} s, {2} crates compiled, exit {3}" -f $label, $watch.Elapsed.TotalSeconds, $compiled, $code)
  if ($code -ne 0) { $out | Select-Object -Last 40 | Write-Host; throw "$label failed" }
}

function Guard([string] $path) {
  $bytes = [IO.File]::ReadAllBytes($path)
  $pe = [BitConverter]::ToInt32($bytes, 0x3c)
  $characteristics = [BitConverter]::ToUInt16($bytes, $pe + 24 + 70)
  $cfg = ($characteristics -band 0x4000) -ne 0
  Write-Host ("SIZE {0}: {1:n0} bytes, guard:cf {2}" -f $path, (Get-Item $path).Length, $cfg)
}

$test = @('test', '--manifest-path', $manifest, '--release', '--no-run')
Step 'tests, link.exe (warm cache)' $test
Step 'tests, link.exe' $test
Step 'tests, link.exe again' $test
$env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER = 'rust-lld.exe'
Step 'tests, rust-lld (first)' $test
Step 'tests, rust-lld' $test
Step 'tests, rust-lld again' $test
Remove-Item Env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER

# The shipped library: fat LTO, one codegen unit, Control Flow Guard.
$env:CARGO_PROFILE_RELEASE_LTO = 'fat'
$env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS = '1'
$env:RUSTFLAGS = '-C control-flow-guard'
$env:CARGO_TARGET_DIR = 'native/lumtub_core/target/lto'
$target = 'x86_64-pc-windows-msvc'
$dll = "native/lumtub_core/target/lto/$target/release/lumtub_core.dll"
$build = @('build', '--manifest-path', $manifest, '--release', '--lib', '--target', $target)
Step 'dll, link.exe (cold)' $build
Step 'dll, link.exe' $build
Guard $dll
Copy-Item $dll "$env:RUNNER_TEMP/core-link.dll"
$env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER = 'rust-lld.exe'
Step 'dll, rust-lld (first)' $build
Step 'dll, rust-lld' $build
Guard $dll
Remove-Item Env:CARGO_TARGET_DIR, Env:CARGO_PROFILE_RELEASE_LTO, Env:CARGO_PROFILE_RELEASE_CODEGEN_UNITS, Env:RUSTFLAGS

# The Rust tests and the Dart tests on the rust-lld builds.
$env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER = 'rust-lld.exe'
cargo test --manifest-path $manifest --release
if ($LASTEXITCODE -ne 0) { throw 'Rust core tests failed with rust-lld.' }
Remove-Item Env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_LINKER
"LUMTUB_CORE_DLL=$((Resolve-Path $dll).Path)" | Out-File -FilePath $env:GITHUB_ENV -Append -Encoding utf8
