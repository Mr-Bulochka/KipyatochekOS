# kOS user programs - build script (ASCII only)
#
# Builds ring 3 ELF32 programs (hello, echo, counter, bad, spin, forkdemo,
# sigtest, execdemo) and copies them
# to kernel\user\bin\*.elf for embedding into the kernel image.
#
# Usage:
#   .\build.ps1

$ErrorActionPreference = 'Stop'
$me = Split-Path -Parent $MyInvocation.MyCommand.Path
$cargo = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'
$rustc = Join-Path $env:USERPROFILE '.cargo\bin\rustc.exe'
if (-not (Test-Path $cargo)) { $cargo = 'cargo' }
if (-not (Test-Path $rustc)) { $rustc = 'rustc' }

$toolchains = & $rustc +nightly --version 2>$null
if ($LASTEXITCODE -ne 0) {
    Write-Host 'nightly toolchain not found. Run kernel\build.ps1 first.' -ForegroundColor Red
    exit 1
}

$sysroot = (& $rustc +nightly --print sysroot).Trim()
$hostLine = & $rustc +nightly -vV | Select-String '^host:'
$hostTriple = ($hostLine.ToString() -replace '^host:\s*', '').Trim()
$lld = Join-Path $sysroot "lib\rustlib\$hostTriple\bin\rust-lld.exe"
if (-not (Test-Path $lld)) {
    Write-Host "rust-lld not found: $lld" -ForegroundColor Red
    exit 1
}

$oldLinker = $env:CARGO_TARGET_I686_UNKNOWN_NONE_LINKER
$oldFlags = $env:CARGO_ENCODED_RUSTFLAGS
$env:CARGO_TARGET_I686_UNKNOWN_NONE_LINKER = $lld
# Override kernel\.cargo\config.toml rustflags (which point to kernel linker.ld).
$sep = [char]0x1f
$env:CARGO_ENCODED_RUSTFLAGS = "-C${sep}link-arg=-Tuser.ld${sep}-C${sep}link-arg=-melf_i386${sep}-C${sep}relocation-model=static${sep}-C${sep}panic=abort"

Push-Location $me
try {
    & $cargo +nightly build --release -Z build-std=core -Z json-target-spec
    if ($LASTEXITCODE -ne 0) { Write-Host 'User build failed.' -ForegroundColor Red; exit $LASTEXITCODE }
} finally {
    Pop-Location
    if ($null -eq $oldLinker) { Remove-Item Env:CARGO_TARGET_I686_UNKNOWN_NONE_LINKER -ErrorAction SilentlyContinue } else { $env:CARGO_TARGET_I686_UNKNOWN_NONE_LINKER = $oldLinker }
    if ($null -eq $oldFlags) { Remove-Item Env:CARGO_ENCODED_RUSTFLAGS -ErrorAction SilentlyContinue } else { $env:CARGO_ENCODED_RUSTFLAGS = $oldFlags }
}

$binDir = Join-Path $me 'bin'
New-Item -ItemType Directory -Force -Path $binDir | Out-Null
foreach ($name in @('hello', 'echo', 'counter', 'bad', 'spin', 'forkdemo', 'sigtest', 'execdemo', 'heapdemo', 'pipedemo', 'sigchld', 'showargs', 'groupdemo', 'cowdemo', 'protdemo', 'demanddemo', 'tcpdemo', 'udpdemo', 'tcpclient')) {
    $src = Join-Path $me "target\i686-unknown-none\release\$name"
    if (-not (Test-Path $src)) {
        Write-Host "User program not found: $src" -ForegroundColor Red
        exit 1
    }
    Copy-Item -Force $src (Join-Path $binDir "$name.elf")
}
Write-Host "Built user programs: $binDir" -ForegroundColor Green
