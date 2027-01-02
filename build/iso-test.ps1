# kOS ISO boot test (ASCII only)
# Boots out\kOS-alpha.iso from the emulated CD-ROM and screenshots the desktop.
param(
    [int[]]$ShotAt = @(150, 200),
    [string[]]$Keys = @(),
    [string]$Name = "iso",
    [string]$Iso = "",
    [switch]$Uefi
)
$me = Split-Path -Parent $MyInvocation.MyCommand.Path
$qemu = 'D:\Tools\qemu\qemu-system-x86_64.exe'
if (-not $Iso) { $Iso = Join-Path $me 'out\kOS-alpha.iso' }
$log = Join-Path $me "out\$Name-serial.log"
$monPort = 4456
Remove-Item $log -ErrorAction SilentlyContinue
Get-ChildItem (Join-Path $me 'out') -Filter "$Name-*.png" -ErrorAction SilentlyContinue | Remove-Item -Force

$qargs = @(
    '-m', '8192', '-smp', '4', '-cpu', 'max',
    '-cdrom', $Iso,
    '-drive', ("file=" + (Join-Path $me 'out\persist.img') + ",format=raw,if=virtio"),
    '-device', 'virtio-gpu-pci',
    '-device', 'virtio-keyboard-pci',
    '-device', 'virtio-tablet-pci',
    '-netdev', 'user,id=n0', '-device', 'virtio-net-pci,netdev=n0',
    '-vga', 'none',
    '-display', 'none',
    '-vnc', '127.0.0.1:5',
    '-monitor', "tcp:127.0.0.1:$monPort,server,nowait",
    '-serial', "file:$log",
    '-accel', 'whpx'
)

if ($Uefi) {
    # OVMF из комплекта QEMU: проверяем именно UEFI-ветку ISO (syslinux.efi).
    $fw = 'D:\Tools\qemu\share\edk2-x86_64-code.fd'
    $varsSrc = 'D:\Tools\qemu\share\edk2-i386-vars.fd'
    $vars = Join-Path $me 'out\efivars.fd'
    if ((Test-Path $fw) -and (Test-Path $varsSrc)) {
        Copy-Item $varsSrc $vars -Force
        $qargs += @(
            '-drive', "if=pflash,format=raw,readonly=on,file=$fw",
            '-drive', "if=pflash,format=raw,file=$vars"
        )
    } else {
        Write-Host "OVMF not found, falling back to BIOS boot" -ForegroundColor Yellow
        $qargs += @('-boot', 'd')
    }
} else {
    $qargs += @('-boot', 'd')
}

$p = Start-Process -FilePath $qemu -ArgumentList $qargs -PassThru `
    -RedirectStandardError (Join-Path $me 'out\iso-qemu.err')

$events = @()
foreach ($t in $ShotAt) { $events += [pscustomobject]@{ At = [int]$t; Kind = 'shot' } }
foreach ($k in $Keys) {
    $parts = $k -split ':', 2
    if ($parts.Count -eq 2) {
        $events += [pscustomobject]@{ At = [int]$parts[0]; Kind = 'keys'; Value = $parts[1] }
    }
}
$events = $events | Sort-Object At

$elapsed = 0
$i = 0
foreach ($e in $events) {
    Start-Sleep -Seconds ([Math]::Max(0, $e.At - $elapsed))
    $elapsed = $e.At
    if ($e.Kind -eq 'shot') {
        $i++
        $ppm = Join-Path $me "out\$Name-$i.ppm"
        try { & python (Join-Path $me 'mon.py') $monPort $ppm | Out-Null } catch {
            Write-Host "screendump $($e.At) s failed: $_" -ForegroundColor Yellow
        }
        if (Test-Path $ppm) {
            $png = Join-Path $me ("out\$Name-$i.png")
            & python -c "from PIL import Image; im=Image.open(r'$ppm'); im.save(r'$png'); print('$($e.At) s -> $Name-$i.png', im.size)"
            Remove-Item $ppm -Force
        }
    } else {
        foreach ($key in ($e.Value -split ',')) {
            & python (Join-Path $me 'hmp.py') $monPort "sendkey $key" | Out-Null
            Write-Host "sendkey $key at $($e.At) s"
            Start-Sleep -Milliseconds 200
        }
    }
}

if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }

Write-Host "--- serial tail ---" -ForegroundColor Cyan
if (Test-Path $log) {
    $t = Get-Content $log -Raw
    $clean = $t -replace "`e\[[0-9;?]*[A-Za-z]", ''
    (($clean -split "`n") | Select-Object -Last 25) -join "`n"
}
