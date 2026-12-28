# ==============================================================================
# kOSb — лаунчер браузера kOSb (kipyatochekOS Browser) на базе Chromium
# ==============================================================================
# Запуск без прав администратора. Портативный Chromium должен лежать в
# kosb\runtime\chrome-win\chrome.exe (в репозиторий он не входит).
#
# Параметры:
#   -Url <адрес>   открыть указанный адрес вместо стартовой страницы
#   -Incognito     приватный режим (история и cookies не сохраняются)
#   -DryRun        только показать команду запуска, ничего не запуская
#
# Примеры:
#   powershell -ExecutionPolicy Bypass -File .\kOSb.ps1
#   powershell -ExecutionPolicy Bypass -File .\kOSb.ps1 -Url https://example.com
#   powershell -ExecutionPolicy Bypass -File .\kOSb.ps1 -Incognito
# ==============================================================================

param(
    [string]$Url = '',
    [switch]$Incognito,
    [switch]$DryRun
)

$root     = Split-Path -Parent $MyInvocation.MyCommand.Path
$chrome   = Join-Path $root 'runtime\chrome-win\chrome.exe'
$profile  = Join-Path $root 'profile'
$ext      = Join-Path $root 'extension'
# Постоянный ID расширения задан полем "key" в extension/manifest.json.
# Стартовая страница открывается как страница расширения, чтобы ей были
# доступны настройки (chrome.storage) и закладки (chrome.bookmarks).
$extId    = 'elleenocadebamblnnbjpkknaabhpfee'
$startUrl = "chrome-extension://$extId/start.html"

if ([string]::IsNullOrWhiteSpace($Url)) { $Url = $startUrl }

# ------------------------------------------------------------------------------
# Флаги запуска. Сгруппированы по смыслу, чтобы было легко менять.
# ------------------------------------------------------------------------------
$argsList = @(
    # --- Свой профиль и чистый первый запуск ---
    "--user-data-dir=`"$profile`"",
    "--no-first-run",
    "--no-default-browser-check",

    # --- Приватность: без синхронизации и телеметрии ---
    "--disable-sync",                          # не синхронизировать профиль с аккаунтом
    "--disable-background-networking",         # отключить фоновые запросы Chromium
    "--disable-component-update",              # не скачивать обновления компонентов
    "--disable-default-apps",                  # не устанавливать стандартные приложения
    "--disable-breakpad",                      # не отправлять crash-дампы
    "--no-pings",                              # не отправлять <a ping> при кликах
    "--disable-domain-reliability",            # без телеметрии доменов
    "--disable-client-side-phishing-detection",# без проверки URL на фишинг через Google

    # --- DNS через HTTPS (DoH), без падения на обычный DNS ---
    # Шаблон можно заменить на https://dns.quad9.net/dns-query или https://dns.google/dns-query.
    # Если провайдер блокирует DoH-сервер, замените secure на automatic.
    "--dns-over-https-mode=secure",
    "--dns-over-https-templates=https://cloudflare-dns.com/dns-query",
    "--host-resolver-rules=`"MAP cloudflare-dns.com 1.1.1.1, MAP cloudflare-dns.com 1.0.0.1`"",

    # --- Выключаем лишние фоновые функции и рекламные API Chromium ---
    "--disable-features=Translate,TranslateUI,LanguageDetection,OptimizationHints,MediaRouter,DialMediaRouteProvider,InterestFeedContentSuggestions,PrivacySandboxSettings4,PrivacySandboxAdsAPIs,TopicsAPI,InterestGroupStorage,AttributionReporting,Fledge,BrowsingTopics",

    # --- Оформление и расширение kOSb ---
    "--force-dark-mode",
    "--load-extension=`"$ext`"",
    "--homepage=`"$startUrl`"",
    "--window-size=1440,900"
)

if ($Incognito) { $argsList += '--incognito' }
$argsList += "`"$Url`""

if ($DryRun) {
    Write-Host "kOSb: команда запуска (DryRun):" -ForegroundColor Cyan
    Write-Host "$chrome $($argsList -join ' ')"
    exit 0
}

if (-not (Test-Path $chrome)) {
    Write-Host "Chromium не найден: $chrome" -ForegroundColor Red
    Write-Host "Положи портативный Chromium в kosb\runtime\chrome-win (см. kosb\README.md)." -ForegroundColor Yellow
    exit 1
}

New-Item -ItemType Directory -Force -Path $profile | Out-Null

Write-Host "kOSb: запуск Chromium..." -ForegroundColor Cyan
Start-Process -FilePath $chrome -ArgumentList $argsList

# ==============================================================================
# Идеи для будущего (переписывай смело):
#  --proxy-server=socks5://127.0.0.1:9050 — анонимность через Tor
#  --disable-webgl / --disable-3d-apis     — меньше поверхности атаки
# ==============================================================================
