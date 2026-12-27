# Сборка статического kos-fetch под kOS (x86_64-unknown-linux-musl).
# Результат кладётся в rootfs-gfx\usr\bin\kos-fetch.
$ErrorActionPreference = "Stop"
$me = Split-Path -Parent $MyInvocation.MyCommand.Path
$root = Split-Path -Parent $me
$src = Join-Path $root 'rust\kos-fetch\src\main.rs'
$out = Join-Path $root 'rootfs-gfx\usr\bin\kos-fetch'
$rustc = Join-Path $env:USERPROFILE '.cargo\bin\rustc.exe'
if (-not (Test-Path $rustc)) { $rustc = 'rustc' }

& $rustc --edition 2021 `
    --target x86_64-unknown-linux-musl `
    -C linker=rust-lld `
    -C link-self-contained=yes `
    -C opt-level=s `
    -C strip=symbols `
    -C panic=abort `
    -C codegen-units=1 `
    $src -o $out
if ($LASTEXITCODE -ne 0) { throw "rustc failed" }

Write-Host ("[kOS] kos-fetch built: {0} ({1:N0} bytes)" -f $out, (Get-Item $out).Length) -ForegroundColor Green
