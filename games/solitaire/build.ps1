# kOS «Косынка» — сборка бинарника под x86_64-unknown-linux-musl.
# Результат: rootfs-gfx\usr\bin\kos-solitaire.
$ErrorActionPreference = "Stop"
$me = Split-Path -Parent $MyInvocation.MyCommand.Path
$root = Split-Path -Parent (Split-Path -Parent $me)
$out = Join-Path $root 'rootfs-gfx\usr\bin\kos-solitaire'

# Пакеты Alpine (sdl2, musl) должны быть в build\pkgs.
if (-not (Get-ChildItem (Join-Path $root 'build\pkgs') -Filter 'sdl2-*.apk' -ErrorAction SilentlyContinue) -or
    -not (Get-ChildItem (Join-Path $root 'build\pkgs') -Filter 'musl-*.apk' -ErrorAction SilentlyContinue)) {
    Write-Host "[kOS] downloading Alpine packages (sdl2)..." -ForegroundColor Cyan
    python (Join-Path $root 'build\apkfetch.py')
    if ($LASTEXITCODE -ne 0) { throw "apkfetch failed" }
}

python (Join-Path $me 'link_libs.py')
if ($LASTEXITCODE -ne 0) { throw "link_libs failed" }

$rustc = Join-Path $env:USERPROFILE '.cargo\bin\rustc.exe'
if (-not (Test-Path $rustc)) { $rustc = 'rustc' }
$linkDir = Join-Path $root 'build\cache\sdl2-link'

& $rustc --edition 2021 `
    --target x86_64-unknown-linux-musl `
    -C target-feature=-crt-static `
    -C link-self-contained=yes `
    -C linker=rust-lld `
    -C link-arg=--dynamic-linker=/lib/ld-musl-x86_64.so.1 `
    -C opt-level=s `
    -C strip=symbols `
    -C panic=abort `
    -C codegen-units=1 `
    -L "native=$linkDir" `
    (Join-Path $me 'src\main.rs') -o $out
if ($LASTEXITCODE -ne 0) { throw "rustc failed" }

Write-Host ("[kOS] kos-solitaire built: {0} ({1:N0} bytes)" -f $out, (Get-Item $out).Length) -ForegroundColor Green
