# kOS experimental kernel - build script (ASCII only)
#
# Usage:
#   .\build.ps1
#
# Requires: Rust (rustup) in %USERPROFILE%\.cargo\bin.
# Installs nightly + rust-src into the user profile if missing (nothing system-wide).

$ErrorActionPreference = 'Stop'
$me = Split-Path -Parent $MyInvocation.MyCommand.Path
$cargo = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'
$rustc = Join-Path $env:USERPROFILE '.cargo\bin\rustc.exe'
$rustup = Join-Path $env:USERPROFILE '.cargo\bin\rustup.exe'

if (-not (Test-Path $cargo)) { $cargo = 'cargo' }
if (-not (Test-Path $rustc)) { $rustc = 'rustc' }
if (-not (Test-Path $rustup)) { $rustup = 'rustup' }

$toolchains = & $rustup toolchain list 2>$null
if (-not ($toolchains -match '^nightly')) {
    Write-Host 'nightly toolchain not found, installing (user profile only)...' -ForegroundColor Yellow
    & $rustup toolchain install nightly --profile minimal
    if ($LASTEXITCODE -ne 0) { Write-Host 'Failed to install nightly toolchain.' -ForegroundColor Red; exit 1 }
}

$components = & $rustup component list --toolchain nightly --installed 2>$null
if (-not ($components -match 'rust-src')) {
    Write-Host 'rust-src component not found, installing (user profile only)...' -ForegroundColor Yellow
    & $rustup component add rust-src --toolchain nightly
    if ($LASTEXITCODE -ne 0) { Write-Host 'Failed to install rust-src.' -ForegroundColor Red; exit 1 }
}

$sysroot = (& $rustc +nightly --print sysroot).Trim()
$hostLine = & $rustc +nightly -vV | Select-String '^host:'
$hostTriple = ($hostLine.ToString() -replace '^host:\s*', '').Trim()
$lld = Join-Path $sysroot "lib\rustlib\$hostTriple\bin\rust-lld.exe"
if (-not (Test-Path $lld)) {
    Write-Host "rust-lld not found: $lld" -ForegroundColor Red
    exit 1
}

$env:CARGO_TARGET_I686_UNKNOWN_NONE_LINKER = $lld

Write-Host 'Building ring 3 user programs...' -ForegroundColor Cyan
& (Join-Path $me 'user\build.ps1')
if ($LASTEXITCODE -ne 0) { Write-Host 'User build failed.' -ForegroundColor Red; exit $LASTEXITCODE }

Push-Location $me
try {
    & $cargo +nightly build --release -Z build-std=core -Z json-target-spec
    if ($LASTEXITCODE -ne 0) { Write-Host 'Build failed.' -ForegroundColor Red; exit $LASTEXITCODE }
} finally {
    Pop-Location
}

$kernel = Join-Path $me 'target\i686-unknown-none\release\kos-kernel'
if (-not (Test-Path $kernel)) {
    Write-Host "Kernel binary not found: $kernel" -ForegroundColor Red
    exit 1
}
$size = (Get-Item $kernel).Length
Write-Host "Built: $kernel ($size bytes)" -ForegroundColor Green
