# kOS alpha build (ASCII only)
# Base rootfs + real Alpine userland (Sway, Chromium, foot, mesa) in one initramfs.
$ErrorActionPreference = "Stop"
$me = Split-Path -Parent $MyInvocation.MyCommand.Path
$root = Split-Path -Parent $me
$out = Join-Path $me 'out'
$stage = Join-Path $out 'rootfs'

Write-Host "[kOS] base image..." -ForegroundColor Cyan
& (Join-Path $me 'build.ps1') | Out-Null

Write-Host "[kOS] apk packages..." -ForegroundColor Cyan
$list = Join-Path $out 'apk-list.txt'
if (-not (Test-Path $list)) {
    python (Join-Path $me 'apkfetch.py')
    if ($LASTEXITCODE -ne 0) { throw "apkfetch failed" }
}

Write-Host "[kOS] wallpaper + theme assets..." -ForegroundColor Cyan
python (Join-Path $me 'gen_wallpaper.py') | Out-Null
python (Join-Path $me 'gen_pixel_icons.py') | Out-Null
python (Join-Path $me 'gen_pixel_font.py') | Out-Null
python (Join-Path $me 'gen_theme_assets.py') | Out-Null
python (Join-Path $me 'gen_cup.py') | Out-Null

# Число пакетов для системной панели и fetch: apk-база в live-системе не
# устанавливается, поэтому кладём готовый счётчик рядом с остальными данными.
$pkgCount = (Get-Content $list | Measure-Object -Line).Lines
$kosEtc = Join-Path $stage 'etc/kos'
New-Item -ItemType Directory -Force -Path $kosEtc | Out-Null
Set-Content -Path (Join-Path $kosEtc 'packages') -Value $pkgCount -Encoding ascii -NoNewline

Write-Host "[kOS] packing alpha initramfs (this takes a while)..." -ForegroundColor Cyan
$alpha = Join-Path $out 'kOS-alpha-initramfs.cpio.gz'
python (Join-Path $me 'mkcpio.py') $alpha "dir:$stage" "@$list" "dir:$(Join-Path $root 'rootfs')" "dir:$(Join-Path $root 'rootfs-gfx')" "link:bin/sh=/bin/busybox"
if ($LASTEXITCODE -ne 0) { throw "mkcpio failed" }

Write-Host ""
Get-ChildItem $out -Filter 'kOS-*.cpio.gz' | Select-Object Name, Length | Format-Table
Write-Host "[kOS] alpha ready. Run: .\run-kos.ps1 -Initrd out\kOS-alpha-initramfs.cpio.gz" -ForegroundColor Green
