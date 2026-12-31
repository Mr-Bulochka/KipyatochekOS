# kOS graphical smoke test (ASCII only)
# Boots the alpha image headless with VNC + HMP monitor, takes screenshots and
# can send key chords at given times, then stops QEMU.
#
#   .\graphical-test.ps1 -ShotAt 60,90 -Keys '70:alt-b'   # Alt+B (meta_l = Super)
#   .\graphical-test.ps1 -Gl -ShotAt 90 -Name gfxgl   # virtio-gpu-gl (virgl)
#   .\graphical-test.ps1 -ShotAt 60,90 -Keys '70:meta_l-b'
#   .\graphical-test.ps1 -ShotAt 90 -Clicks '80:75:310'
param(
    [string[]]$ShotAt = @('75'),
    [string[]]$Keys = @(),
    [string[]]$Clicks = @(),
    [string]$Name = "gfx",
    [string]$Initrd = "",
    [string]$Persist = "",
    [string]$Share = "",
    [string]$AppendExtra = "",
    [string]$Mode = "alpha",
    [string]$Console = "ttyS0",
    [int]$Memory = 4096,
    [int]$VncDisplay = 5,
    [int]$MonPort = 4455,
    [int]$QmpPort = 0,
    [switch]$Gl,
    [switch]$NoAudio,
    [switch]$KeepAlive
)
$me = Split-Path -Parent $MyInvocation.MyCommand.Path
$qemu = 'D:\Tools\qemu\qemu-system-x86_64.exe'
if (-not $Initrd) { $Initrd = Join-Path $me 'out\kOS-alpha-initramfs.cpio.gz' }
$log = Join-Path $me "out\$Name-serial.log"
$monPort = $MonPort
# QMP нужен для кликов мышью; порт можно переопределить, чтобы не
# конфликтовать с другими запущенными экземплярами QEMU.
$qmpPort = if ($QmpPort -gt 0) { $QmpPort } else { 4444 }
Remove-Item $log -ErrorAction SilentlyContinue
Get-ChildItem (Join-Path $me 'out') -Filter "$Name-*.png" -ErrorAction SilentlyContinue | Remove-Item -Force

# Графика: по умолчанию virtio-gpu-pci (программный рендер, работает с VNC).
# С -Gl — virtio-gpu-gl-pci + egl-headless (virgl/OpenGL, если QEMU умеет).
$gpu = @('-device', 'virtio-gpu-pci', '-display', 'none')
if ($Gl) {
    $gpu = @('-device', 'virtio-gpu-gl-pci', '-display', 'egl-headless,gl=on')
}

# Звук: intel-hda + hda-duplex, хост-бэкенд DirectSound.
$audio = @()
if (-not $NoAudio) {
    $audio = @('-audiodev', 'dsound,id=snd0', '-device', 'intel-hda', '-device', 'hda-duplex,audiodev=snd0')
}

$qargs = @(
    '-m', "$Memory", '-smp', '4', '-cpu', 'max',
    '-kernel', (Join-Path $me 'out\vmlinuz'),
    '-initrd', $Initrd,
    '-append', "`"console=$Console quiet kos.mode=$Mode $AppendExtra`"",
    '-drive', ("file=" + $(if ($Persist) { $Persist } else { Join-Path $me 'out\persist.img' }) + ",format=raw,if=virtio"),
    '-device', 'virtio-keyboard-pci',
    '-device', 'virtio-tablet-pci',
    '-netdev', 'user,id=n0', '-device', 'virtio-net-pci,netdev=n0',
    '-vga', 'none',
    '-vnc', "127.0.0.1:$VncDisplay",
    '-monitor', "tcp:127.0.0.1:$monPort,server,nowait",
    '-qmp', "tcp:127.0.0.1:$qmpPort,server,nowait",
    '-serial', "file:$log",
    '-accel', 'whpx'
) + $gpu + $audio
if ($Share) {
    # Папка хоста как отдельный FAT-диск (/dev/vdb) — для отладочных файлов.
    $qargs += @('-drive', "file=fat:rw:$Share,format=raw,if=virtio")
}

function Test-PortBusy([int]$port) {
    $client = New-Object System.Net.Sockets.TcpClient
    try {
        $iar = $client.BeginConnect('127.0.0.1', $port, $null, $null)
        if ($iar.AsyncWaitHandle.WaitOne(200)) {
            $client.EndConnect($iar)
            return $true
        }
    } catch { }
    finally { $client.Close() }
    return $false
}
# Не подключаемся к чужому QEMU: порты должны быть свободны до старта.
foreach ($port in @($monPort, $qmpPort, (5900 + $VncDisplay))) {
    if (Test-PortBusy $port) {
        Write-Host "Port $port is already in use; pass free -MonPort/-QmpPort/-VncDisplay" -ForegroundColor Red
        exit 1
    }
}

$p = Start-Process -FilePath $qemu -ArgumentList $qargs -PassThru `
    -RedirectStandardError (Join-Path $me 'out\gfx-qemu.err')
# Ждём, пока наш QEMU откроет порт монитора.
$ready = $false
for ($i = 0; $i -lt 50; $i++) {
    if ($p.HasExited) { break }
    if (Test-PortBusy $monPort) { $ready = $true; break }
    Start-Sleep -Milliseconds 100
}
if (-not $ready) {
    if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue }
    $errText = Get-Content (Join-Path $me 'out\gfx-qemu.err') -Raw -ErrorAction SilentlyContinue
    Write-Host "QEMU failed to start: $errText" -ForegroundColor Red
    exit 1
}

# Расписание: снимки и клавиши в хронологическом порядке.
# При запуске через powershell -File списки через запятую приходят одной
# строкой, поэтому разбираем их вручную.
$events = @()
foreach ($spec in $ShotAt) {
    foreach ($part in ($spec -split ',')) {
        $item = $part.Trim()
        if ($item -ne '') { $events += [pscustomobject]@{ At = [int]$item; Kind = 'shot' } }
    }
}
foreach ($spec in $Keys) {
    $curAt = -1
    foreach ($part in ($spec -split ',')) {
        $item = $part.Trim()
        if ($item -eq '') { continue }
        if ($item -match '^(\d+):(.*)$') {
            $curAt = [int]$Matches[1]
            if ($Matches[2] -ne '') {
                $events += [pscustomobject]@{ At = $curAt; Kind = 'keys'; Value = $Matches[2] }
            }
        } elseif ($curAt -ge 0) {
            # Клавиша без времени — к предыдущему моменту (несколько клавиш подряд).
            $events += [pscustomobject]@{ At = $curAt; Kind = 'keys'; Value = $item }
        }
    }
}
foreach ($spec in $Clicks) {
    foreach ($part in ($spec -split ',')) {
        $item = $part.Trim()
        if ($item -eq '') { continue }
        $bits = $item -split ':'
        if ($bits.Count -eq 3) {
            $events += [pscustomobject]@{ At = [int]$bits[0]; Kind = 'click'; X = [int]$bits[1]; Y = [int]$bits[2] }
        }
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
        & python (Join-Path $me 'click.py') $qmpPort $e.X $e.Y | Out-Null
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
