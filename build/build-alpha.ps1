# kOS alpha/beta build (ASCII only)
# Base rootfs + real Alpine userland (Sway, Chromium, foot, mesa) in one initramfs.
param(
    [switch]$Beta,
    [string]$Version = "",
    [string]$Label = ""
)
$ErrorActionPreference = "Stop"
$me = Split-Path -Parent $MyInvocation.MyCommand.Path
$root = Split-Path -Parent $me
$out = Join-Path $me 'out'
$stage = Join-Path $out 'rootfs'
$label = if ($Beta) { if ($Label) { $Label } else { 'beta' } } else { 'alpha' }
if (-not $Version) {
    if ($Beta) {
        $versionFile = Join-Path $root 'VERSION'
        if (Test-Path $versionFile) { $Version = (Get-Content $versionFile -Raw).Trim() }
        if (-not $Version) { $Version = '0.2.0-beta' }
    } else {
        $Version = '0.2.0-alpha'
    }
}

Write-Host "[kOS] base image..." -ForegroundColor Cyan
& (Join-Path $me 'build.ps1') | Out-Null

Write-Host "[kOS] apk packages..." -ForegroundColor Cyan
$list = Join-Path $out 'apk-list.txt'
# Always refresh the list: apkfetch is a no-op for cached packages and picks
# up new ROOTS without a manual delete of out/apk-list.txt.
python (Join-Path $me 'apkfetch.py')
if ($LASTEXITCODE -ne 0) { throw "apkfetch failed" }

Write-Host "[kOS] wallpaper + theme assets..." -ForegroundColor Cyan
python (Join-Path $me 'gen_wallpaper.py') | Out-Null
if ($LASTEXITCODE -ne 0) { throw "gen_wallpaper failed" }
python (Join-Path $me 'gen_newyear.py') | Out-Null
if ($LASTEXITCODE -ne 0) { throw "gen_newyear failed" }
python (Join-Path $me 'gen_pixel_icons.py') | Out-Null
if ($LASTEXITCODE -ne 0) { throw "gen_pixel_icons failed" }
python (Join-Path $me 'gen_pixel_font.py') | Out-Null
if ($LASTEXITCODE -ne 0) { throw "gen_pixel_font failed" }
python (Join-Path $me 'gen_theme_assets.py') | Out-Null
if ($LASTEXITCODE -ne 0) { throw "gen_theme_assets failed" }
python (Join-Path $me 'gen_cup.py') | Out-Null
if ($LASTEXITCODE -ne 0) { throw "gen_cup failed" }

# Число пакетов для системной панели и fetch: apk-база в live-системе не
# устанавливается, поэтому кладём готовый счётчик рядом с остальными данными.
$pkgCount = (Get-Content $list | Measure-Object -Line).Lines
$kosEtc = Join-Path $stage 'etc/kos'
New-Item -ItemType Directory -Force -Path $kosEtc | Out-Null
Set-Content -Path (Join-Path $kosEtc 'packages') -Value $pkgCount -Encoding ascii -NoNewline
Set-Content -Path (Join-Path $kosEtc 'version') -Value $Version -Encoding ascii -NoNewline
$buildTime = [DateTime]::UtcNow.ToString("yyyy-MM-ddTHH:mm:ssZ")
$commit = "unknown"
if (Get-Command git -ErrorAction SilentlyContinue) {
    $c = & git -C $root rev-parse --short=12 HEAD 2>$null
    if ($LASTEXITCODE -eq 0 -and $c) { $commit = ($c | Out-String).Trim() }
}
$buildLine = "version=$Version label=$label tag=v$Version build_time_utc=$buildTime commit=$commit packages=$pkgCount"
Set-Content -Path (Join-Path $kosEtc 'build') -Value $buildLine -Encoding ascii

Write-Host "[kOS] third-party notices..." -ForegroundColor Cyan
try { python (Join-Path $me 'gen_third_party.py') | Out-Null } catch { Write-Warning "gen_third_party failed: $_" }
$docDir = Join-Path $root 'rootfs-gfx/usr/share/doc/kos'
$docLic = Join-Path $docDir 'licenses'
New-Item -ItemType Directory -Force -Path $docLic | Out-Null
foreach ($f in @('LICENSE', 'THIRD_PARTY_NOTICES.md', 'SOURCE_OFFER.md')) {
    $srcFile = Join-Path $root $f
    if (Test-Path $srcFile) { Copy-Item -Force -Path $srcFile -Destination (Join-Path $docDir $f) }
}
$licSrc = Join-Path $root 'licenses'
if (Test-Path $licSrc) {
    Get-ChildItem -Path $licSrc -File | ForEach-Object { Copy-Item -Force -Path $_.FullName -Destination (Join-Path $docLic $_.Name) }
}

Write-Host "[kOS] kOS package repository..." -ForegroundColor Cyan
python (Join-Path $me 'kos_repo.py')
if ($LASTEXITCODE -ne 0) { throw "kos_repo failed" }

Write-Host "[kOS] packing $label initramfs (this takes a while)..." -ForegroundColor Cyan
$image = Join-Path $out "kOS-$label-initramfs.cpio.gz"
python (Join-Path $me 'mkcpio.py') $image "dir:$stage" "@$list" "dir:$(Join-Path $root 'rootfs')" "dir:$(Join-Path $root 'rootfs-gfx')" "link:bin/sh=/bin/busybox"
if ($LASTEXITCODE -ne 0) { throw "mkcpio failed" }

Write-Host ""
if ($Beta) {
    Get-ChildItem $out -Filter "kOS-$label-*.cpio.gz" | Select-Object Name, Length | Format-Table
    $hash = (Get-FileHash -Algorithm SHA256 -Path $image).Hash.ToLowerInvariant()
    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    [IO.File]::WriteAllText((Join-Path $out "kOS-$label.sha256"), "$hash  kOS-$label-initramfs.cpio.gz`n", $utf8NoBom)
    [IO.File]::WriteAllText((Join-Path $out "kOS-$label.version"), "$Version`n", $utf8NoBom)
    Write-Host "[kOS] $label version: $Version"
    Write-Host "[kOS] $label sha256: $hash"
    Write-Host "[kOS] $label ready. Run: .\run-kos.ps1 -Initrd out\kOS-$label-initramfs.cpio.gz" -ForegroundColor Green
} else {
    Get-ChildItem $out -Filter 'kOS-*.cpio.gz' | Select-Object Name, Length | Format-Table
    Write-Host "[kOS] alpha ready. Run: .\run-kos.ps1 -Initrd out\kOS-alpha-initramfs.cpio.gz" -ForegroundColor Green
}
