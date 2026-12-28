# kOS graphical smoke test (ASCII only)
# Boots the alpha image headless with VNC + HMP monitor, takes screenshots and
# can send key chords at given times, then stops QEMU.
#
#   .\graphical-test.ps1 -ShotAt 60,90 -Keys '70:meta_l-b'
#   .\graphical-test.ps1 -ShotAt 90 -Clicks '80:75:310'
param(
    [int[]]$ShotAt = @(75),
    [string[]]$Keys = @(),
    [string[]]$Clicks = @(),
    [string]$Name = "gfx",
    [string]$Initrd = "",
    [string]$Share = "",
    [string]$AppendExtra = "",
    [string]$Mode = "alpha",
    [string]$Console = "ttyS0",
    [int]$Memory = 4096,
    [switch]$KeepAlive
)
$me = Split-Path -Parent $MyInvocation.MyCommand.Path
$qemu = 'D:\Tools\qemu\qemu-system-x86_64.exe'
if (-not $Initrd) { $Initrd = Join-Path $me 'out\kOS-alpha-initramfs.cpio.gz' }
$log = Join-Path $me "out\$Name-serial.log"
$monPort = 4455
Remove-Item $log -ErrorAction SilentlyContinue
Get-ChildItem (Join-Path $me 'out') -Filter "$Name-*.png" -ErrorAction SilentlyContinue | Remove-Item -Force

$qargs = @(
    '-m', "$Memory", '-smp', '4', '-cpu', 'max',
    '-kernel', (Join-Path $me 'out\vmlinuz'),
    '-initrd', $Initrd,
    '-append', "`"console=$Console quiet kos.mode=$Mode $AppendExtra`"",
    '-drive', ("file=" + (Join-Path $me 'out\persist.img') + ",format=raw,if=virtio"),
    '-device', 'virtio-gpu-pci',
    '-device', 'virtio-keyboard-pci',
    '-device', 'virtio-tablet-pci',
    '-netdev', 'user,id=n0', '-device', 'virtio-net-pci,netdev=n0',
    '-vga', 'none',
    '-display', 'none',
    '-vnc', '127.0.0.1:5',
    '-monitor', "tcp:127.0.0.1:$monPort,server,nowait",
    '-qmp', 'tcp:127.0.0.1:4444,server,nowait',
    '-serial', "file:$log",
    '-accel', 'whpx'
)
if ($Share) {
    # Папка хоста как отдельный FAT-диск (/dev/vdb) — для отладочных файлов.
    $qargs += @('-drive', "file=fat:rw:$Share,format=raw,if=virtio")
}

$p = Start-Process -FilePath $qemu -ArgumentList $qargs -PassThru `
    -RedirectStandardError (Join-Path $me 'out\gfx-qemu.err')

# Расписание: снимки и клавиши в хронологическом порядке.
$events = @()
foreach ($t in $ShotAt) { $events += [pscustomobject]@{ At = [int]$t; Kind = 'shot' } }
foreach ($k in $Keys) {
    $parts = $k -split ':', 2
    if ($parts.Count -eq 2) {
        $events += [pscustomobject]@{ At = [int]$parts[0]; Kind = 'keys'; Value = $parts[1] }
    }
}
foreach ($c in $Clicks) {
    $parts = $c -split ':'
    if ($parts.Count -eq 3) {
        $events += [pscustomobject]@{ At = [int]$parts[0]; Kind = 'click'; X = [int]$parts[1]; Y = [int]$parts[2] }
    }
}
$events = $events | Sort-Object At

$elapsed = 0
$shot = 0
foreach ($e in $events) {
    Start-Sleep -Seconds ([Math]::Max(0, $e.At - $elapsed))
    $elapsed = $e.At
    if ($e.Kind -eq 'shot') {
        $shot++
        $ppm = Join-Path $me "out\$Name-$shot.ppm"
        try { & python (Join-Path $me 'mon.py') $monPort $ppm | Out-Null } catch {
            Write-Host "screendump $($e.At) s failed: $_" -ForegroundColor Yellow
        }
        if (Test-Path $ppm) {
            $png = Join-Path $me ("out\$Name-$shot.png")
            & python -c "from PIL import Image; im=Image.open(r'$ppm'); im.save(r'$png'); print('$($e.At) s -> $Name-$shot.png', im.size)"
            Remove-Item $ppm -Force
        }
    } elseif ($e.Kind -eq 'click') {
        & python (Join-Path $me 'click.py') 4444 $e.X $e.Y | Out-Null
        Write-Host "click $($e.X),$($e.Y) at $($e.At) s"
    } else {
        foreach ($key in ($e.Value -split ',')) {
            & python (Join-Path $me 'hmp.py') $monPort "sendkey $key" | Out-Null
            Write-Host "sendkey $key at $($e.At) s"
            Start-Sleep -Milliseconds 200
        }
    }
}

if (-not $KeepAlive) {
    if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
} else {
    Write-Host "QEMU PID $($p.Id), monitor on $monPort, VNC :5" -ForegroundColor Yellow
}

Write-Host "--- serial tail ---" -ForegroundColor Cyan
if (Test-Path $log) {
    $t = Get-Content $log -Raw
    $clean = $t -replace "`e\[[0-9;?]*[A-Za-z]", ''
    (($clean -split "`n") | Where-Object { $_ -match 'kOS:|sway|drm|error|failed|chromium|foot|wbg|bar' } | Select-Object -Last 15) -join "`n"
}
