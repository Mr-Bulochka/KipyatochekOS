# kOS launcher (ASCII only)
#
# Usage:
#   .\run-kos.ps1                - graphical alpha (Sway + kOSb)
#   .\run-kos.ps1 --tui          - text desktop
#   .\run-kos.ps1 --minimal      - pure console
#   .\run-kos.ps1 --headless     - no window, VNC on :5 (for screenshots)
#   .\run-kos.ps1 --iso <file>   - boot from ISO image
#
# Quit QEMU: Ctrl+A, then X
param(
    [switch]$Tui,
    [switch]$Minimal,
    [switch]$Headless,
    [string]$Iso = "",
    [string]$Initrd = "",
    [int]$Memory = 4096,
    [int]$Smp = 4
)

$me = Split-Path -Parent $MyInvocation.MyCommand.Path
$qemu = 'D:\Tools\qemu\qemu-system-x86_64.exe'
$kernel = Join-Path $me 'out\vmlinuz'
$alpha = Join-Path $me 'out\kOS-alpha-initramfs.cpio.gz'
$initrdPath = if ($Initrd) { $Initrd }
              elseif ($Tui -or $Minimal) { Join-Path $me 'out\kOS-initramfs.cpio.gz' }
              elseif (Test-Path $alpha) { $alpha }
              else { Join-Path $me 'out\kOS-initramfs.cpio.gz' }
$persist = Join-Path $me 'out\persist.img'

if (-not (Test-Path $qemu)) { Write-Host "QEMU not found: $qemu" -ForegroundColor Red; exit 1 }
if (-not $Iso -and -not (Test-Path $kernel)) { Write-Host "No kernel. Run build.ps1 first." -ForegroundColor Red; exit 1 }
if (-not $Iso -and -not (Test-Path $initrdPath)) { Write-Host "No initramfs. Run build.ps1 first." -ForegroundColor Red; exit 1 }

$mode = 'alpha'
if ($Tui) { $mode = 'tui' }
if ($Minimal) { $mode = 'minimal' }

$common = @(
    '-m', "$Memory",
    '-smp', "$Smp",
    '-cpu', 'max'
)

if ($Iso) {
    $common += @('-cdrom', $Iso, '-boot', 'd')
} else {
    $common += @('-kernel', $kernel, '-initrd', $initrdPath)
    # В графике последний console=tty0 — тогда /dev/console и анимация загрузки
    # видны на экране, а не только в serial. В TUI/minimal хватает ttyS0.
    $console = if ($mode -eq 'minimal' -or $mode -eq 'tui') { 'ttyS0' } else { 'ttyS0 console=tty0' }
    $common += @('-append', "console=$console quiet kos.mode=$mode")
}

# Persistence disk (presets survive reboots).
if (Test-Path $persist) {
    $common += @('-drive', "file=$persist,format=raw,if=virtio")
}

# Network for kOSb and apk.
$common += @('-netdev', 'user,id=n0', '-device', 'virtio-net-pci,netdev=n0')

if ($Headless) {
    $common += @('-display', 'none', '-vnc', '127.0.0.1:5')
    $common += @('-device', 'virtio-gpu-pci')
} elseif ($mode -eq 'minimal' -or $mode -eq 'tui') {
    $common += @('-nographic')
} else {
    # Graphical: real window, virtual GPU, keyboard + tablet.
    $common += @('-device', 'virtio-gpu-pci', '-vga', 'none')
    $common += @('-device', 'virtio-keyboard-pci', '-device', 'virtio-tablet-pci')
    $common += @('-display', 'gtk')
    $common += @('-serial', 'file:' + (Join-Path $me 'out\graphical-serial.log'))
}

Write-Host "kOS: booting ($mode)..." -ForegroundColor Cyan
& $qemu @common -accel whpx
if ($LASTEXITCODE -ne 0) {
    Write-Host "WHPX unavailable, trying TCG (slower)..." -ForegroundColor Yellow
    & $qemu @common -accel tcg
}
