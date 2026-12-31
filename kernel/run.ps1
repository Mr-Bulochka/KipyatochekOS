# kOS experimental kernel - run in QEMU (ASCII only)
#
# Usage:
#   .\run.ps1                      - QEMU window, type in it (serial goes to out\serial.log)
#   .\run.ps1 -Headless            - no window: boot, screenshot to out\screen.png, serial log
#   .\run.ps1 -Headless -Keys "help" - same, but type a command before the screenshot
#   .\run.ps1 -NoNet              - start without the e1000 network card
#   .\run.ps1 -Disk path.img      - attach a FAT32 image as an IDE disk (default out\disk.img)
#   .\run.ps1 -NoDisk             - start without the IDE disk
#
# Network: QEMU user-mode network (10.0.2.0/24, gateway 10.0.2.2) + Intel e1000.
# Disk: by default out\disk.img is created by mkdisk.py (if missing) and attached
# as -drive file=...,format=raw,if=ide (primary master, ATA PIO).
# QEMU path: D:\Tools\qemu\qemu-system-x86_64.exe (override with -Qemu)

param(
    [switch]$Headless,
    [string]$Keys = "",
    [int]$Memory = 512,
    [int]$Seconds = 4,
    [int]$QmpPort = 45455,
    [string]$Qemu = 'D:\Tools\qemu\qemu-system-x86_64.exe',
    [switch]$NoBuild,
    [switch]$NoNet,
    [string]$Disk = '',
    [switch]$NoDisk
)

$ErrorActionPreference = 'Stop'
$me = Split-Path -Parent $MyInvocation.MyCommand.Path
$kernel = Join-Path $me 'target\i686-unknown-none\release\kos-kernel'
$outDir = Join-Path $me 'out'
$serial = Join-Path $outDir 'serial.log'
$shot = Join-Path $outDir 'screen.png'

if (-not (Test-Path $Qemu)) { Write-Host "QEMU not found: $Qemu" -ForegroundColor Red; exit 1 }
if (-not (Test-Path $kernel)) {
    if ($NoBuild) { Write-Host "Kernel not built: $kernel" -ForegroundColor Red; exit 1 }
    Write-Host 'Kernel not built yet, running build.ps1...' -ForegroundColor Yellow
    & (Join-Path $me 'build.ps1')
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
New-Item -ItemType Directory -Force -Path $outDir | Out-Null
Remove-Item -Force -ErrorAction SilentlyContinue $serial, $shot

$common = @(
    '-m', "$Memory",
    '-kernel', $kernel,
    '-accel', 'tcg,tb-size=64',
    '-vga', 'std'
)
if (-not $NoNet) {
    $common += @('-netdev', 'user,id=n0', '-device', 'e1000,netdev=n0')
} else {
    $common += @('-nic', 'none')
}
if (-not $NoDisk) {
    if (-not $Disk) { $Disk = Join-Path $outDir 'disk.img' }
    if (-not (Test-Path $Disk)) {
        Write-Host "Disk image not found, creating with mkdisk.py: $Disk" -ForegroundColor Yellow
        & python (Join-Path $me 'mkdisk.py') $Disk
        if ($LASTEXITCODE -ne 0) { Write-Host 'mkdisk.py failed.' -ForegroundColor Red; exit 1 }
    }
    $common += @('-drive', "file=$Disk,format=raw,if=ide")
}

if ($Headless) {
    $qmp = "tcp:127.0.0.1:$QmpPort,server,nowait"
    $qemuArgs = $common + @(
        '-display', 'none',
        '-monitor', 'none',
        '-serial', "file:$serial",
        '-qmp', $qmp
    )
    $proc = Start-Process -FilePath $Qemu -ArgumentList $qemuArgs -PassThru -WindowStyle Hidden
    try {
        Start-Sleep -Seconds $Seconds
        if ($proc.HasExited) {
            Write-Host "QEMU exited early (code $($proc.ExitCode))." -ForegroundColor Red
        } else {
            $pyArgs = @((Join-Path $me 'qmp_shot.py'), "$QmpPort", $shot, '--wait', '1.0')
            if ($Keys) { $pyArgs += @('--keys', $Keys) }
            & python @pyArgs
            if ($LASTEXITCODE -ne 0) { Write-Host 'Screenshot helper failed.' -ForegroundColor Yellow }
        }
        Start-Sleep -Milliseconds 500
        if (-not $proc.HasExited) { $proc.WaitForExit(3000) | Out-Null }
        if (-not $proc.HasExited) { $proc.Kill() }
    } finally {
        if (-not $proc.HasExited) { $proc.Kill() }
    }
    Write-Host ''
    Write-Host '--- serial.log ---' -ForegroundColor Cyan
    if (Test-Path $serial) { Get-Content -Raw $serial } else { Write-Host '(no serial log)' }
    if (Test-Path $shot) { Write-Host "Screenshot: $shot" -ForegroundColor Green }
} else {
    $qemuArgs = $common + @(
        '-monitor', 'none',
        '-serial', "file:$serial"
    )
    Write-Host 'Starting QEMU window (close it or use the reboot command to restart)...' -ForegroundColor Cyan
    Write-Host "Serial log: $serial"
    & $Qemu @qemuArgs
}
