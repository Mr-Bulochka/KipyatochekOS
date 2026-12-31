# kOS build (ASCII only, so Windows PowerShell 5.1 reads it safely)
# Builds the base image: tiny busybox rootfs + kOS TUI + persistence disk.
$ErrorActionPreference = "Stop"
$me = Split-Path -Parent $MyInvocation.MyCommand.Path
$root = Split-Path -Parent $me
$cache = Join-Path $me 'cache'
$out = Join-Path $me 'out'
$stage = Join-Path $out 'rootfs'

Write-Host "[kOS] staging..." -ForegroundColor Cyan
Remove-Item -Recurse -Force $stage -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $stage | Out-Null

Write-Host "[kOS] copy rootfs..." -ForegroundColor Cyan
Copy-Item -Recurse -Force (Join-Path $root 'rootfs\*') $stage

Write-Host "[kOS] busybox..." -ForegroundColor Cyan
foreach ($f in 'busybox','vmlinuz-lts') {
    if (-not (Test-Path (Join-Path $cache $f))) {
        throw "missing build/cache/$f (see README: build/cache must contain busybox, vmlinuz-lts, syslinux.zip)"
    }
}
New-Item -ItemType Directory -Force -Path (Join-Path $stage 'bin') | Out-Null
Copy-Item -Force (Join-Path $cache 'busybox') (Join-Path $stage 'bin\busybox')

Write-Host "[kOS] kernel modules..." -ForegroundColor Cyan
# linux-lts modules and firmware come from rootfs/lib (copied above).

foreach ($d in 'proc','sys','dev','tmp','run','var','etc/kos/presets','etc/kos/boot-anim','etc/kos/ascii','usr/bin','usr/sbin') {
    New-Item -ItemType Directory -Force -Path (Join-Path $stage $d) | Out-Null
}

Write-Host "[kOS] cpio.gz..." -ForegroundColor Cyan
python (Join-Path $me 'mkcpio.py') (Join-Path $out 'kOS-initramfs.cpio.gz') "dir:$stage" "link:bin/sh=/bin/busybox"
if ($LASTEXITCODE -ne 0) { throw "mkcpio failed" }

Copy-Item -Force (Join-Path $cache 'vmlinuz-lts') (Join-Path $out 'vmlinuz')

Write-Host "[kOS] persistence disk..." -ForegroundColor Cyan
if (-not (Test-Path (Join-Path $out 'persist.img'))) {
    python (Join-Path $me 'mkfat.py') (Join-Path $out 'persist.img') 512 KOSDATA
    if ($LASTEXITCODE -ne 0) { throw "mkfat failed" }
}

Write-Host ""
Get-ChildItem $out | Select-Object Name, Length | Format-Table
Write-Host "[kOS] done. Run: .\run-kos.cmd" -ForegroundColor Green
