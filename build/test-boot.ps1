# kOS test boot helper (ASCII only)
# Boots the image headless, captures the serial log, prints the useful lines.
param(
    [string]$Mode = "minimal",
    [int]$Seconds = 16,
    [string]$Log = "",
    [string]$Initrd = "",
    [int]$Memory = 4096,
    [switch]$NoDisk,
    [switch]$Full,
    [string]$AppendExtra = "",
    [string]$Extra = ""
)
$me = Split-Path -Parent $MyInvocation.MyCommand.Path
$qemu = 'D:\Tools\qemu\qemu-system-x86_64.exe'
if (-not $Log) { $Log = Join-Path $me ("out\boot-" + $Mode + ".log") }
if (-not $Initrd) { $Initrd = Join-Path $me 'out\kOS-initramfs.cpio.gz' }
Remove-Item $Log -ErrorAction SilentlyContinue

$qargs = @(
    '-m', "$Memory", '-smp', '2', '-cpu', 'max',
    '-kernel', (Join-Path $me 'out\vmlinuz'),
    '-initrd', $Initrd,
    '-append', "`"console=ttyS0 quiet kos.mode=$Mode $AppendExtra`"",
    '-display', 'none',
    '-serial', "file:$Log",
    '-accel', 'whpx'
)
if (-not $NoDisk) {
    $qargs += @('-drive', ("file=" + (Join-Path $me 'out\persist.img') + ",format=raw,if=virtio"))
}
if ($Extra) { $qargs += $Extra.Split(' ') }

$p = Start-Process -FilePath $qemu -ArgumentList $qargs -PassThru -RedirectStandardError (Join-Path $me 'out\qemu.err')
Start-Sleep -Seconds $Seconds
if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }

if (-not (Test-Path $Log)) {
    Write-Host "no serial log; qemu error:" -ForegroundColor Red
    Get-Content (Join-Path $me 'out\qemu.err') | Select-Object -First 10
    exit 1
}

$raw = Get-Content $Log -Raw
$clean = $raw -replace "`e\[[0-9;?]*[A-Za-z]", ''
if ($Full) {
    $clean
} else {
    ($clean -split "`n" | Where-Object { $_ -match 'kOS:|persist|vda|FAT|failed|error|panic|sway|drm|chromium' }) -join "`n"
    "--- tail ---"
    (($clean -split "`n") | Select-Object -Last 15) -join "`n"
}
