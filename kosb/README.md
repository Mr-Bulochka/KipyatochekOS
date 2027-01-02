# kOSb — браузер kOS на базе Chromium

kOSb — это браузер kOS, собранный вокруг штатного Chromium. Отдельного
движка и форка Chromium здесь нет: страницы рендерит и сеть качает Chromium,
а kOSb добавляет к нему лаунчер с флагами, профиль, локальную стартовую
страницу, политики Chromium и интеграцию с kOS (ярлык, `Super+B`, открытие
ссылок и файлов по умолчанию).

## Что внутри

```
kosb/
├── start.html / start.css / start.js # локальная стартовая страница (file://)
├── logo.png                        # официальный пиксельный спрайт «Кружка >_» (RGBA, alpha=0)
├── kOSb.ps1                        # лаунчер для Windows (флаги, профиль, DoH)
├── kOSb.cmd                        # двойной клик для Windows
├── runtime/chrome-win/chrome.exe   # портативный Chromium (в репозиторий не входит)
├── preview.png                     # скриншот стартовой страницы
└── profile/                        # создаётся при первом запуске (в git не попадает)
```

В образе kOS:

```
rootfs-gfx/usr/bin/kos-browser                    # запуск Chromium/kOSb в live-системе
rootfs-gfx/usr/share/kosb/start.*, logo.png       # та же стартовая страница и спрайт
rootfs-gfx/etc/chromium/policies/managed/kosb.json # политики Chromium для kOSb
rootfs-gfx/usr/share/applications/kosb.desktop    # ярлык и ассоциации файлов
```

Копии `start.html`, `start.css`, `start.js`, `logo.png` в `kosb/` и
`rootfs-gfx/usr/share/kosb/` должны совпадать побайтово. Спрайт `logo.png` —
копия канонического `rootfs-gfx/usr/share/kos/brand/kos-mug-128.png`.

## Запуск

### Windows

Положи портативный Chromium в `kosb/runtime/chrome-win/chrome.exe` (в
репозиторий он не входит — это большой бинарник). Затем двойной клик по
`kOSb.cmd` или:

```powershell
powershell -ExecutionPolicy Bypass -File .\kOSb.ps1
powershell -ExecutionPolicy Bypass -File .\kOSb.ps1 -Url https://example.com
powershell -ExecutionPolicy Bypass -File .\kOSb.ps1 -Incognito
powershell -ExecutionPolicy Bypass -File .\kOSb.ps1 -DohMode automatic -DohProvider quad9
powershell -ExecutionPolicy Bypass -File .\kOSb.ps1 -DohProvider custom -DohTemplate https://dns.example/dns-query
powershell -ExecutionPolicy Bypass -File .\kOSb.ps1 -DryRun   # показать команду, не запуская
```

Стартовая страница открывается как локальный файл
`file:///.../kosb/start.html` (и прописана в `--homepage`).

Настройки DoH берутся по порядку:

1. параметры `-DohMode`, `-DohProvider`, `-DohTemplate`;
2. файл `kosb/doh.conf` (строки `mode=`, `provider=`, `template=`);
3. значения по умолчанию: `secure` + Cloudflare.

### Внутри kOS (live-система)

`kos-browser` (или `Super+B` в рабочем столе) запускает Chromium с локальной
стартовой страницей `file:///usr/share/kosb/start.html` (она же указана в
`--homepage` и политиках `HomepageLocation`/`NewTabPageLocation`/
`RestoreOnStartupURLs`). В командной строке Chromium передаётся обычный
`file://` URL — без внутренних страниц браузера и без загрузки дополнений.

Лаунчер понимает `--help`, `--version`, `--incognito`/`--private`,
`--new-window`, `--new-tab`, `--app=URL`, `--doh-mode=`,
`--doh-provider=`, `--doh-template=` и одну цель (URL `http/https/file` или
локальный файл — HTML, PDF, картинка — преобразуется в `file://`). Остальные
флаги и цели с `-` отклоняются, чтобы нельзя было подсунуть опции Chromium.

Настройки DoH в kOS берутся из `/etc/kosb/doh.conf` (если файл создан), а
если его нет — по умолчанию `secure` + Cloudflare:

```
# /etc/kosb/doh.conf
mode=secure          # secure | automatic | off
provider=cloudflare  # cloudflare | quad9 | google | adguard | custom
# template=https://dns.example/dns-query   # для provider=custom
```

Приоритет: параметры командной строки → `/etc/kosb/doh.conf` → значения по
умолчанию.

## Что умеет kOSb

### Локальная стартовая страница

- Открывается при запуске и как домашняя страница/новая вкладка (через
  политики Chromium).
- Чистый пиксельный стиль kOS: фон `#0d0906`, рамки `#3a2819`, текст
  `#eadccb`, акцент `#e0a97a`/`#d98b5f`; без градиентов, теней и скруглений.
- Логотип — настоящий PNG-спрайт `logo.png` с прозрачным фоном (`alpha=0`),
  вырезанной ручкой и непрозрачным лицом `>_`; масштабируется целыми
  пикселями (`image-rendering: pixelated`).
- Поиск: поле «Поиск или адрес». Если ввести `http://`, `https://`,
  `file://` или домен вроде `example.com` — переход по адресу; иначе поиск
  выбранным поисковиком (DuckDuckGo, Google, Яндекс, Brave, Википедия).
  Выбор поисковика запоминается в `localStorage`.
- Быстрые ссылки (плитки): до 16 штук, по умолчанию 6 стандартных. Можно
  добавлять и убирать прямо на странице; хранятся в `localStorage` профиля
  (`kosb:tiles:v1`). Это локальные закладки стартовой, а не база закладок
  Chromium.
- Клавиша `/` фокусирует поиск, `Esc` закрывает форму добавления или снимает
  фокус с поиска.
- История и закладки Chromium открываются штатно: `Ctrl+H` и
  `Ctrl+Shift+O` (подсказка в подвале страницы). Собственных страниц
  истории/закладок/настроек у kOSb нет.

### Приватность и защита — штатные средства Chromium

Флаги запуска (в `kOSb.ps1` и `kos-browser`):

- без синхронизации профиля и входа в аккаунт (`--disable-sync`,
  `BrowserSignin: 0`);
- без фоновой сети, обновлений компонентов, стандартных приложений,
  crash-дампов, `<a ping>`, телеметрии доменов и проверки фишинга через
  Google (`--disable-background-networking`, `--disable-component-update`,
  `--disable-default-apps`, `--disable-breakpad`, `--disable-crash-reporter`,
  `--no-pings`, `--disable-domain-reliability`,
  `--disable-client-side-phishing-detection`);
- без фонового режима и автозапуска служб (`--disable-background-mode`,
  `--no-service-autorun`);
- сетевые предсказания, преконнект, пререндер, перевод, оптимизация,
  Media Router, Privacy Sandbox / Topics / FLEDGE и autofill-сервер
  отключены через `--disable-features=...`;
- WebRTC только через прокси, без локальных IP:
  `--webrtc-ip-handling-policy=disable_non_proxied_udp` и
  `--force-webrtc-ip-handling-policy=disable_non_proxied_udp`;
- без автозапуска видео/звука:
  `--autoplay-policy=document-user-activation-required`.

Политики Chromium в kOS (`rootfs-gfx/etc/chromium/policies/managed/kosb.json`):

- `HttpsOnlyMode: "force_enabled"` и `HttpsUpgradesEnabled: true` — режим
  HTTPS-only штатными средствами Chromium;
- `BlockThirdPartyCookies: true` — блокировка сторонних cookie;
- `WebRtcIPHandling: "disable_non_proxied_udp"`;
- `DefaultGeolocationSetting: 2`, `DefaultNotificationsSetting: 2`,
  `DefaultMediaStreamSetting: 2` — геолокация, уведомления, камера и
  микрофон по умолчанию запрещены до изменения в настройках Chromium;
- `PrivacySandboxAdTopicsEnabled: false`,
  `PrivacySandboxSiteEnabledAdsEnabled: false`,
  `PrivacySandboxAdMeasurementEnabled: false`;
- `BrowserSignin: 0`, `SyncDisabled: true`, отключены метрики, отзывы,
  URL-телеметрия и фоновый режим;
- поиск по умолчанию — DuckDuckGo, домашняя/новая вкладка — локальная
  стартовая страница, загрузки — `/persist/Downloads` или `/run/kos/Downloads`
  (актуальный каталог дописывается в `kosb-runtime.json` при запуске);
- `HardwareAccelerationModeEnabled: false` (программный рендер в QEMU),
  `DeveloperToolsAvailability: 2` (DevTools доступны).

DoH:

- режимы `secure` (только HTTPS), `automatic` (HTTPS, при недоступности —
  обычный DNS) и `off`; провайдеры Cloudflare, Quad9, Google, AdGuard и свой
  шаблон;
- передаётся флагами `--dns-over-https-mode`, `--dns-over-https-templates`,
  `--host-resolver-rules` (bootstrap-пин для известных провайдеров);
- настраивается в `kosb/doh.conf` (Windows) или `/etc/kosb/doh.conf` (kOS),
  а также параметрами командной строки; применяется при следующем запуске.

Профиль и диагностика:

- `umask 077`; профиль `0700`, `Preferences` — `600`; в Windows права
  ограничиваются через `icacls`;
- профиль выбирается только на ФС с поддержкой симлинков: `/persist/kosb-profile`
  (если `/persist` смонтирован и это не FAT32/exFAT), иначе
  `/run/kos/kosb-profile` (live-USB), затем `/root/.config/kosb`, затем
  `/tmp/kosb-profile`. Причина: Chromium создаёт в профиле симлинки
  `SingletonLock`/`SingletonSocket`, а на FAT32 они не работают;
- весь вывод Chromium и попытки запуска пишутся в `/run/kos/browser.log`
  (fallback `/tmp/kos-browser.log`);
- если полный набор флагов не дал окна, `kos-browser` пробует минимальный
  набор Wayland-флагов, X11 (при наличии `$DISPLAY`) и в последнюю очередь
  чистый профиль `/run/kos/kosb-profile`;
- старый профиль `/root/.config/kosb` при первом запуске переносится в
  выбранный каталог (best-effort).

## Честно: что kOSb умеет, а чего нет

kOSb — это **Chromium с лаунчером, политиками и локальной стартовой
страницей**, а не отдельный движок, не форк Chromium и не набор
браузерных дополнений. Всё рендерит и качает Chromium; kOSb настраивает его
штатные возможности и добавляет стартовую страницу.

Чего нет и где ограничения:

- **собственного движка и собственной сетевой стеки** — всё делает Chromium;
- **собственной блокировки рекламы и трекеров по спискам доменов** — своих
  DNR-правил, косметической блокировки, uBlock-подобных фильтров и счётчика
  заблокированного нет. Приватность ограничена штатными средствами Chromium:
  HTTPS-only, блокировка сторонних cookie, запрет опасных разрешений,
  отключение Privacy Sandbox и фоновых сетевых функций;
- **подмены отпечатка (canvas/WebGL/audio/navigator и т. п.)** — защиты от
  фингерпринтинга уровня специализированных браузеров нет; остаются штатные
  механизмы Chromium;
- **запрета Referer, очистки данных при выходе, своих исключений для сайтов
  и панели защиты** — этих функций в kOSb нет; историю/cookie можно очистить
  штатными средствами Chromium;
- **вертикальных вкладок, групп вкладок, сплит-вью, списка недавно закрытых,
  читалки, тёмной темы для сайтов, vim-навигации и поиска по странице** —
  используются обычные вкладки и возможности Chromium;
- **своей страницы настроек kOSb** — настройки приватности/поиска/браузера
  меняются в штатных настройках Chromium и политиках; стартовая страница
  хранит только выбранный поисковик и плитки в `localStorage`;
- **истории и закладок kOSb** — открываются встроенные страницы Chromium
  (`Ctrl+H`, `Ctrl+Shift+O`); плитки на стартовой — отдельный локальный
  список, не синхронизируемый с закладками Chromium;
- **HTTPS-only на Windows-портативе** — политики Chromium применяются в
  образе kOS; в портативном запуске на Windows доступны флаги лаунчера и
  настройки самого Chromium;
- **обхода блокировок и анонимности уровня Tor** — прокси/Tor по умолчанию
  не включён, VPN нет; при необходимости можно добавить `--proxy-server`
  вручную;
- **синхронизации и собственного менеджера паролей** — используются
  стандартные возможности Chromium, синхронизация отключена флагом.

## Где что менять

| Что нужно | Где менять |
|-----------|------------|
| Стартовая страница, поиск, плитки | `kosb/start.html`, `start.css`, `start.js` и копии в `rootfs-gfx/usr/share/kosb/` |
| Логотип на стартовой | `kosb/logo.png` и `rootfs-gfx/usr/share/kosb/logo.png` (копия `rootfs-gfx/usr/share/kos/brand/kos-mug-128.png`) |
| Политики Chromium в kOS | `rootfs-gfx/etc/chromium/policies/managed/kosb.json` |
| Браузер по умолчанию | `rootfs-gfx/etc/xdg/mimeapps.list`, `rootfs-gfx/usr/share/applications/kosb.desktop` |
| Профиль, флаги, DoH, лог в kOS | `rootfs-gfx/usr/bin/kos-browser`, `/etc/kosb/doh.conf` |
| Флаги и DoH в Windows | `kosb/kOSb.ps1`, `kosb/doh.conf` |
| Версия/подпись на стартовой | `rootfs-gfx/usr/share/kosb/start.html` (подвал `.foot`) |

После правок в `kosb/start.*` или `logo.png` не забудь обновить копии в
`rootfs-gfx/usr/share/kosb/`.

## Проверка

```bash
node --check kosb/start.js
sh -n rootfs-gfx/usr/bin/kos-browser
powershell -NoProfile -ExecutionPolicy Bypass -File kosb/kOSb.ps1 -DryRun
sh tests/run-tests.sh
```

`-DryRun` показывает итоговую команду запуска и ничего не запускает — удобно
проверить флаги, `file://` стартовой и выбранный DoH, даже если Chromium ещё
не скачан.
