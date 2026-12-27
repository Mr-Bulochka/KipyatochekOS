# ==============================================================================
# kOSb — лаунчер браузера kOSb (kipyatochekOS Browser) на базе Chromium
# Запуск без прав администратора.
# ==============================================================================

$root    = Split-Path -Parent $MyInvocation.MyCommand.Path
$chrome  = Join-Path $root 'runtime\chrome-win\chrome.exe'
$profile = Join-Path $root 'profile'
$ext     = Join-Path $root 'extension'
$start   = (Join-Path $root 'start.html') -replace '\\','/'
$startUrl = "file:///$start"

if (-not (Test-Path $chrome)) {
    Write-Host "Chromium не найден: $chrome" -ForegroundColor Red
    exit 1
}

New-Item -ItemType Directory -Force -Path $profile | Out-Null

$argsList = @(
    "--user-data-dir=$profile",
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-features=Translate,OptimizationHints,MediaRouter",
    "--force-dark-mode",
    "--load-extension=$ext",
    "--homepage=$startUrl",
    "--window-size=1440,900",
    $startUrl
)

Write-Host "kOSb: запуск Chromium..." -ForegroundColor Cyan
Start-Process -FilePath $chrome -ArgumentList $argsList

# ==============================================================================
# Идеи для будущего (переписывай смело):
#  --incognito              — приватный режим по умолчанию
#  --proxy-server=socks5://127.0.0.1:9050 — анонимность через Tor
#  --disable-features=...   — отключить телеметрию/фоновые запросы
# ==============================================================================
