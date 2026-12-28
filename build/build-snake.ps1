# Сборка kos-snake под kOS (Rust, musl + системные SDL2/SDL2_ttf).
# Результат кладётся в rootfs-gfx\usr\bin\kos-snake.
$ErrorActionPreference = "Stop"
$me = Split-Path -Parent $MyInvocation.MyCommand.Path
$root = Split-Path -Parent $me
$out = Join-Path $root 'rootfs-gfx\usr\bin\kos-snake'

python (Join-Path $root 'rust\build-snake.py') $out
if ($LASTEXITCODE -ne 0) { throw "build-snake failed" }

Write-Host ("[kOS] kos-snake built: {0} ({1:N0} bytes)" -f $out, (Get-Item $out).Length) -ForegroundColor Green
