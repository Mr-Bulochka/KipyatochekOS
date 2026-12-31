# ==============================================================================
# kOSb — лаунчер браузера kOSb (kipyatochekOS Browser) на базе Chromium
# ==============================================================================
# Запуск без прав администратора. Портативный Chromium должен лежать в
# kosb\runtime\chrome-win\chrome.exe (в репозиторий он не входит).
#
# Параметры:
#   -Url <адрес>       открыть указанный адрес вместо стартовой страницы
#   -Incognito         приватный режим (история и cookies не сохраняются)
#   -DohMode <режим>   secure | automatic | off (переопределяет настройки)
#   -DohProvider <имя> cloudflare | quad9 | google | adguard | custom
#   -DohTemplate <url> свой DoH-шаблон (для provider=custom)
#   -DryRun            только показать команду запуска, ничего не запуская
#
# Настройки DoH берутся по порядку:
#   1) параметры командной строки;
#   2) kosb\doh.conf (строки mode=, provider=, template=);
#   3) настройки расширения kOSb (chrome.storage.local в профиле);
#   4) значения по умолчанию: secure + Cloudflare.
#
# Примеры:
#   powershell -ExecutionPolicy Bypass -File .\kOSb.ps1
#   powershell -ExecutionPolicy Bypass -File .\kOSb.ps1 -Url https://example.com
#   powershell -ExecutionPolicy Bypass -File .\kOSb.ps1 -Incognito
#   powershell -ExecutionPolicy Bypass -File .\kOSb.ps1 -DohProvider quad9
#   powershell -ExecutionPolicy Bypass -File .\kOSb.ps1 -DryRun
# ==============================================================================

param(
    [string]$Url = '',
    [switch]$Incognito,
    [string]$DohMode = '',
    [string]$DohProvider = '',
    [string]$DohTemplate = '',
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
# DoH: читаем настройки расширения из профиля (best-effort) и kosb\doh.conf.
# ------------------------------------------------------------------------------
function Read-KosbSettingsFromProfile {
    param([string]$ProfileDir, [string]$ExtensionId)
    $dir = Join-Path $ProfileDir "Default\Local Extension Settings\$ExtensionId"
    if (-not (Test-Path $dir)) { return $null }
    $files = Get-ChildItem -Path $dir -File -ErrorAction SilentlyContinue |
        Where-Object { $_.Extension -eq '.log' -or $_.Extension -eq '.ldb' } |
        Sort-Object LastWriteTime -Descending
    foreach ($file in $files) {
        try {
            $bytes = [System.IO.File]::ReadAllBytes($file.FullName)
            $text = [System.Text.Encoding]::UTF8.GetString($bytes)
            $searchFrom = $text.Length
            while ($true) {
                $keyIndex = $text.LastIndexOf('kosb:settings', $searchFrom)
                if ($keyIndex -lt 0) { break }
                $start = $text.IndexOf('{', $keyIndex)
                if ($start -ge 0) {
                    $depth = 0
                    $inString = $false
                    $escape = $false
                    $end = -1
                    for ($i = $start; $i -lt $text.Length; $i++) {
                        $ch = $text[$i]
                        if ($inString) {
                            if ($escape) { $escape = $false }
                            elseif ($ch -eq '\') { $escape = $true }
                            elseif ($ch -eq '"') { $inString = $false }
                        } else {
                            if ($ch -eq '"') { $inString = $true }
                            elseif ($ch -eq '{') { $depth++ }
                            elseif ($ch -eq '}') {
                                $depth--
                                if ($depth -eq 0) { $end = $i; break }
                            }
                        }
                    }
                    if ($end -gt $start) {
                        $json = $text.Substring($start, $end - $start + 1)
                        try { return ($json | ConvertFrom-Json) } catch {}
                    }
                }
                $searchFrom = $keyIndex - 1
            }
        } catch {}
    }
    return $null
}

function Read-KosbDohConf {
    param([string]$Path)
    $result = @{}
    if (-not (Test-Path $Path)) { return $result }
    try {
        foreach ($line in Get-Content -Path $Path -ErrorAction SilentlyContinue) {
            $trim = $line.Trim()
            if (-not $trim -or $trim.StartsWith('#')) { continue }
            $idx = $trim.IndexOf('=')
            if ($idx -lt 1) { continue }
            $key = $trim.Substring(0, $idx).Trim().ToLower()
            $value = $trim.Substring($idx + 1).Trim()
            $result[$key] = $value
        }
    } catch {}
    return $result
}

$dohProviders = @{
    cloudflare = @{
        template  = 'https://cloudflare-dns.com/dns-query'
        bootstrap = 'MAP cloudflare-dns.com 1.1.1.1, MAP cloudflare-dns.com 1.0.0.1'
    }
    quad9 = @{
        template  = 'https://dns.quad9.net/dns-query'
        bootstrap = 'MAP dns.quad9.net 9.9.9.9, MAP dns.quad9.net 149.112.112.112'
    }
    google = @{
        template  = 'https://dns.google/dns-query'
        bootstrap = 'MAP dns.google 8.8.8.8, MAP dns.google 8.8.4.4'
    }
    adguard = @{
        template  = 'https://dns.adguard-dns.com/dns-query'
        bootstrap = 'MAP dns.adguard-dns.com 94.140.14.14, MAP dns.adguard-dns.com 94.140.15.15'
    }
}

$resolvedMode = 'secure'
$resolvedProvider = 'cloudflare'
$resolvedTemplate = ''

$profileSettings = Read-KosbSettingsFromProfile -ProfileDir $profile -ExtensionId $extId
if ($profileSettings) {
    if ($profileSettings.dohMode) { $resolvedMode = [string]$profileSettings.dohMode }
    if ($profileSettings.dohProvider) { $resolvedProvider = [string]$profileSettings.dohProvider }
    if ($profileSettings.dohTemplate) { $resolvedTemplate = [string]$profileSettings.dohTemplate }
}

$dohConf = Read-KosbDohConf -Path (Join-Path $root 'doh.conf')
if ($dohConf.ContainsKey('mode')) { $resolvedMode = $dohConf['mode'] }
if ($dohConf.ContainsKey('provider')) { $resolvedProvider = $dohConf['provider'] }
if ($dohConf.ContainsKey('template')) { $resolvedTemplate = $dohConf['template'] }

if (-not [string]::IsNullOrWhiteSpace($DohMode)) { $resolvedMode = $DohMode }
if (-not [string]::IsNullOrWhiteSpace($DohProvider)) { $resolvedProvider = $DohProvider }
if (-not [string]::IsNullOrWhiteSpace($DohTemplate)) { $resolvedTemplate = $DohTemplate }

$resolvedMode = $resolvedMode.Trim().ToLower()
if ($resolvedMode -notin @('secure', 'automatic', 'off')) { $resolvedMode = 'secure' }
$resolvedProvider = $resolvedProvider.Trim().ToLower()

$dohTemplateUrl = ''
$dohBootstrap = ''
if ($resolvedProvider -eq 'custom') {
    $dohTemplateUrl = $resolvedTemplate.Trim()
} else {
    if (-not $dohProviders.ContainsKey($resolvedProvider)) { $resolvedProvider = 'cloudflare' }
    $dohTemplateUrl = $dohProviders[$resolvedProvider].template
    $dohBootstrap = $dohProviders[$resolvedProvider].bootstrap
}

# ------------------------------------------------------------------------------
# Флаги запуска. Сгруппированы по смыслу, чтобы было легко менять.
# ------------------------------------------------------------------------------
$argsList = @(
    # --- Свой профиль и чистый первый запуск ---
    "--user-data-dir=`"$profile`"",
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-background-mode",               # не оставаться в фоне после закрытия окон
    "--no-service-autorun",                    # не автозапускать службы Chromium

    # --- Приватность: без синхронизации и телеметрии ---
    "--disable-sync",                          # не синхронизировать профиль с аккаунтом
    "--disable-background-networking",         # отключить фоновые запросы Chromium
    "--disable-component-update",              # не скачивать обновления компонентов
    "--disable-default-apps",                  # не устанавливать стандартные приложения
    "--disable-breakpad",                      # не отправлять crash-дампы
    "--disable-crash-reporter",                # без отдельного crash-репортёра
    "--no-pings",                              # не отправлять <a ping> при кликах
    "--disable-domain-reliability",            # без телеметрии доменов
    "--disable-client-side-phishing-detection",# без проверки URL на фишинг через Google
    "--webrtc-ip-handling-policy=disable_non_proxied_udp",      # WebRTC только через прокси
    "--force-webrtc-ip-handling-policy=disable_non_proxied_udp",# принудительно, без локальных IP

    # --- Выключаем лишние фоновые функции и рекламные API Chromium ---
    "--disable-features=NetworkPrediction,PreconnectToSearch,PreconnectToAnyOrigin,Prerender2,SpeculationRulesPrefetch,SpeculationRulesPrerender,Translate,TranslateUI,LanguageDetection,OptimizationHints,MediaRouter,DialMediaRouteProvider,InterestFeedContentSuggestions,PrivacySandboxSettings4,PrivacySandboxAdsAPIs,TopicsAPI,InterestGroupStorage,AttributionReporting,Fledge,BrowsingTopics,AutofillServerCommunication",

    # --- Оформление и расширение kOSb ---
    "--force-dark-mode",
    "--autoplay-policy=document-user-activation-required", # без автозапуска видео/звука
    "--load-extension=`"$ext`"",
    "--homepage=`"$startUrl`"",
    "--window-size=1440,900"
)

# --- DNS через HTTPS (DoH), без падения на обычный DNS ---
# Режим и сервер берутся из настроек расширения kOSb (раздел «Приватность»),
# kosb\doh.conf или параметров -DohMode/-DohProvider/-DohTemplate.
if ($resolvedMode -ne 'off' -and -not [string]::IsNullOrWhiteSpace($dohTemplateUrl)) {
    $argsList += "--dns-over-https-mode=$resolvedMode"
    $argsList += "--dns-over-https-templates=$dohTemplateUrl"
    if (-not [string]::IsNullOrWhiteSpace($dohBootstrap)) {
        $argsList += "--host-resolver-rules=`"$dohBootstrap`""
    }
}

if ($Incognito) { $argsList += '--incognito' }
$argsList += "`"$Url`""

if ($DryRun) {
    Write-Host "kOSb: команда запуска (DryRun):" -ForegroundColor Cyan
    # В отладочном выводе не печатаем сам URL, чтобы не оставлять его в логах.
    $displayArgs = $argsList
    if ($Url -ne $startUrl) {
        $displayArgs = $argsList | ForEach-Object { if ($_ -eq "`"$Url`"") { '"<url>"' } else { $_ } }
    }
    Write-Host "$chrome $($displayArgs -join ' ')"
    Write-Host "kOSb: DoH: mode=$resolvedMode, provider=$resolvedProvider, template=$dohTemplateUrl" -ForegroundColor DarkGray
    exit 0
}

if (-not (Test-Path $chrome)) {
    Write-Host "Chromium не найден: $chrome" -ForegroundColor Red
    Write-Host "Положи портативный Chromium в kosb\runtime\chrome-win (см. kosb\README.md)." -ForegroundColor Yellow
    exit 1
}

New-Item -ItemType Directory -Force -Path $profile | Out-Null
# Профиль доступен только текущему пользователю (аналог chmod 700 в kOS).
try {
    $sid = [System.Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    if ($sid) {
        $null = & icacls $profile /inheritance:r /grant:r "*${sid}:(OI)(CI)F" /T /C /Q 2>$null
    }
} catch {}

Write-Host "kOSb: запуск Chromium..." -ForegroundColor Cyan
Start-Process -FilePath $chrome -ArgumentList $argsList

# ==============================================================================
# Идеи для будущего (переписывай смело):
#  --proxy-server=socks5://127.0.0.1:9050 — анонимность через Tor
#  --disable-webgl / --disable-3d-apis     — меньше поверхности атаки
# ==============================================================================
