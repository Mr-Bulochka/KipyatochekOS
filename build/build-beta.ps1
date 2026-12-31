# kOS beta build (ASCII only)
# Uses build-alpha.ps1 -Beta, then builds the ISO, copies the kernel and writes
# build metadata and SHA256SUMS. Does not start QEMU or touch git remotes.
param(
    [string]$Version = "",
    [string]$Tag = "",
    [string]$OutDir = "",
    [switch]$Newyear,
    [switch]$SkipIso,
    [switch]$SkipChecksums,
    [switch]$ManifestOnly
)

$ErrorActionPreference = "Stop"
$me = Split-Path -Parent $MyInvocation.MyCommand.Path
$root = Split-Path -Parent $me
$defaultOut = Join-Path $me 'out'
$stage = Join-Path $defaultOut 'rootfs'
$Label = if ($Newyear) { 'newyear' } else { 'beta' }
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)

if ($OutDir) {
    if (-not $ManifestOnly) {
        throw "-OutDir is only supported with -ManifestOnly"
    }
    $out = $OutDir
} else {
    $out = $defaultOut
}
if (-not (Test-Path $out)) {
    New-Item -ItemType Directory -Force -Path $out | Out-Null
}
$out = (Resolve-Path $out).Path

if (-not $Version) {
    $versionFile = Join-Path $root 'VERSION'
    if (-not (Test-Path $versionFile)) { throw "VERSION file not found: $versionFile" }
    $Version = (Get-Content $versionFile -Raw).Trim()
}
if ($Version -notmatch '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z][0-9A-Za-z.-]*)?$') {
    throw "Invalid version '$Version' (expected semver like 0.2.0-beta)"
}
if (-not $Tag) { $Tag = "v$Version" }
if ($Tag -notmatch '^v?[0-9A-Za-z][0-9A-Za-z._-]*$') {
    throw "Invalid tag '$Tag'"
}

$buildTime = [DateTime]::UtcNow.ToString("yyyy-MM-ddTHH:mm:ssZ")
$commit = ""
$commitDate = ""
if (Get-Command git -ErrorAction SilentlyContinue) {
    $c = & git -C $root rev-parse --short=12 HEAD 2>$null
    if ($LASTEXITCODE -eq 0 -and $c) { $commit = ($c | Out-String).Trim() }
    $d = & git -C $root log -1 --format=%cI 2>$null
    if ($LASTEXITCODE -eq 0 -and $d) { $commitDate = ($d | Out-String).Trim() }
}

$initrdName = "kOS-$Label-initramfs.cpio.gz"
$isoName = "kOS-$Label.iso"
$kernelName = "kOS-$Label-vmlinuz"
$shaName = "kOS-$Label.sha256"
$versionName = "kOS-$Label.version"
$infoName = "kOS-$Label-build.txt"
$initrd = Join-Path $out $initrdName
$iso = Join-Path $out $isoName
$kernel = Join-Path $out $kernelName
$shaFile = Join-Path $out $shaName
$versionFileOut = Join-Path $out $versionName
$pkgCount = ""

if (-not $ManifestOnly) {
    $festiveConf = Join-Path $root 'rootfs-gfx/etc/kos/festive.conf'
    if ($Newyear) {
        $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
        [IO.File]::WriteAllText($festiveConf, "enabled=1`n", $utf8NoBom)
    }
    try {
        Write-Host "[kOS] building $Label initramfs via build-alpha.ps1 -Beta..." -ForegroundColor Cyan
        & (Join-Path $me 'build-alpha.ps1') -Beta -Version $Version -Label $Label
        if ($LASTEXITCODE -ne 0) { throw "build-alpha failed" }
    } finally {
        if ($Newyear -and (Test-Path $festiveConf)) { Remove-Item -Force $festiveConf }
    }
    if (-not (Test-Path $initrd)) { throw "Missing $Label initramfs: $initrd" }
    if (-not (Test-Path (Join-Path $defaultOut 'vmlinuz'))) { throw "Missing kernel: $(Join-Path $defaultOut 'vmlinuz')" }

    if (-not $SkipIso) {
        Write-Host "[kOS] building $Label ISO..." -ForegroundColor Cyan
        $volId = ("KOS_" + $Label + "_" + $Version).ToUpper() -replace '[^A-Z0-9_]', '_'
        if ($volId.Length -gt 16) { $volId = $volId.Substring(0, 16) }
        $savedEnv = @{}
        foreach ($name in @('KOS_KERNEL', 'KOS_INITRD', 'KOS_ISO', 'KOS_VOL_ID')) {
            $savedEnv[$name] = [Environment]::GetEnvironmentVariable($name, 'Process')
        }
        try {
            $env:KOS_KERNEL = Join-Path $defaultOut 'vmlinuz'
            $env:KOS_INITRD = $initrd
            $env:KOS_ISO = $iso
            $env:KOS_VOL_ID = $volId
            python (Join-Path $me 'mkiso.py')
            if ($LASTEXITCODE -ne 0) { throw "mkiso failed" }
        } finally {
            foreach ($name in $savedEnv.Keys) {
                [Environment]::SetEnvironmentVariable($name, $savedEnv[$name], 'Process')
            }
        }
    }

    Copy-Item -Force (Join-Path $defaultOut 'vmlinuz') $kernel
} else {
    if (-not (Test-Path $initrd)) { throw "Missing artifact: $initrd" }
    if (-not $SkipIso -and -not (Test-Path $iso)) { throw "Missing artifact: $iso" }
    if (-not (Test-Path $kernel)) {
        $baseKernel = Join-Path $out 'vmlinuz'
        if (Test-Path $baseKernel) {
            Copy-Item -Force $baseKernel $kernel
        } else {
            throw "Missing artifact: $kernel"
        }
    }
    $pkgFile = Join-Path $stage 'etc/kos/packages'
    if (Test-Path $pkgFile) { $pkgCount = (Get-Content $pkgFile -Raw).Trim() }
}

$hash = (Get-FileHash -Algorithm SHA256 -Path $initrd).Hash.ToLowerInvariant()
[IO.File]::WriteAllText($shaFile, "$hash  $initrdName`n", $utf8NoBom)
[IO.File]::WriteAllText($versionFileOut, "$Version`n", $utf8NoBom)

if (-not $SkipChecksums) {
    $files = @($initrdName, $kernelName, $shaName, $versionName)
    if (-not $SkipIso) { $files = @($initrdName, $isoName, $kernelName, $shaName, $versionName) }
    $argsList = @(
        (Join-Path $me 'mkrelease.py'), 'release',
        '--dir', $out,
        '--version', $Version,
        '--label', $Label,
        '--tag', $Tag,
        '--build-time', $buildTime,
        '--info-name', $infoName
    )
    if ($commit) { $argsList += @('--commit', $commit) }
    if ($commitDate) { $argsList += @('--commit-date', $commitDate) }
    if ($pkgCount) { $argsList += @('--packages', "$pkgCount") }
    foreach ($f in $files) { $argsList += @('--file', $f) }
    & python @argsList
    if ($LASTEXITCODE -ne 0) { throw "mkrelease failed" }
}

Write-Host ""
Write-Host "[kOS] $Label artifacts in $out" -ForegroundColor Green
$names = @($initrdName, $kernelName, $shaName, $versionName)
if (-not $SkipIso) { $names += $isoName }
if (-not $SkipChecksums) { $names += @($infoName, 'SHA256SUMS') }
foreach ($name in $names) {
    $path = Join-Path $out $name
    if (Test-Path $path) {
        Write-Host ("  {0} ({1:N0} bytes)" -f $name, (Get-Item $path).Length)
    }
}
Write-Host "[kOS] version $Version, label $Label, tag $Tag"
if (-not $SkipIso) {
    Write-Host "[kOS] run ISO: .\run-kos.ps1 -Iso out\$isoName"
} else {
    Write-Host "[kOS] run initramfs: .\run-kos.ps1 -Initrd out\$initrdName"
}
