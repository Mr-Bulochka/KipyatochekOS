# История изменений kOS

## v0.2.0-beta — 31 декабря 2026

Бета-релиз 0.2.0: визуальный слой возвращён к прежнему кофейному
оформлению, солнце, луна и свечение в обоях — пиксельные как деталь;
ярлыки рабочего стола, защита/анонимность/пентест/форензика, новые
приложения и игры, браузер kOSb уровня Helium, ядро milestone 8–11,
сборка бета-образа и ISO, автотесты и исправления после ночных проверок.

### Пересборка беты — 1 января 2027

- Окна Sway 1.12: серверные шапки (titlebar), перетаскивание за шапку и
  `Super+ЛКМ` из любой точки окна (`floating_modifier` + `tiling_drag`),
  ресайз `Super+ПКМ`; тайлинг и `Super+Shift+Space` (floating toggle)
  работают как раньше.
- `kos-window`: в правом краю шапки активного окна рисует кнопки
  свернуть/развернуть/закрыть и держит трей свёрнутых окон (чипы над
  доком, клик возвращает окно). `Super+Z` возвращает последнее свёрнутое
  окно (`restore-next`), `Super+Shift+Z` сворачивает активное в scratchpad;
  исправлено восстановление тайлового окна — после `scratchpad show`
  снимается `floating`, и окно возвращается в тайлинг.
- Сайдбар стал лаунчером окон на текущем рабочем столе: `kos-sidebar
  term|files|web|settings|solitaire|trash|doom`, `home` возвращает на
  `1:home`. Окно приложения с другого стола переносится на текущий,
  свёрнутое возвращается из scratchpad, иначе приложение запускается.
- Плавные анимированные обои `kos-wallpaperd` (Wayland layer-shell, слой
  bottom, 2 кадра/с): волны медленно переливаются (16 фаз бликов,
  бесшовный цикл 60 с), солнце опускается и в той же точке превращается в
  луну (утром обратно), небо — crossfade `anim/day.png` → `anim/night.png`.
  Ассеты `anim/` (day/night, shimmer-00..15, anim.json) собирает
  `build/gen_wallpaper.py`; 24 статичных кадра остаются запасным фоном для
  `wbg` и превью. При `reduce-motion` анимация замирает, праздничные обои
  статичны (`anim=0`).
- `kos-daynight`: плавная палитра всей ОС (Waybar, Sway, foot) без резкого
  синего перехода — закат 16:00–22:00, рассвет 04:30–07:00; панели, Sway и
  foot перезагружаются только при реальном изменении hex-цвета; демон пишет
  `/run/kos/wallpaper.state` и запускает `kos-wallpaperd`.
- Раскладка клавиатуры: `Super+Space` (`kos-layout-toggle`) и Caps Lock
  (`xkb_options grp:caps_toggle`) переключают EN/RU; `kos-layout-watch`
  следит за сменой раскладки через Sway IPC и шлёт Waybar `SIGRTMIN+8`,
  `kos-clock` показывает текущую раскладку в часах («… · RU/EN»).
  Настройки — `/etc/kos/layout.conf`, команды `kos-layout-get` и
  `kos-layout-toggle`.
- Меню `kos-menu` перенесено на `Super+Shift+M` (`Super+Space` теперь
  переключает раскладку); шпаргалка `kos-keys` и подписи обновлены.
- `kos-welcome` снова автозапускается при первом входе (`--if-needed`, флаг
  `/persist/kos-welcome.done`): язык интерфейса ru/en, время и часовой
  пояс, доступность (крупный шрифт, контраст, уменьшение анимаций,
  озвучка), блокировка экрана (пароль, блокировать сейчас); `--reset`
  снимает флаг, `--dismiss` ставит его.
- Экран блокировки `kos-screenlock`: swaylock + PAM (`kos-screenlock
  pam-auth`, без правки `/etc/shadow`), при недоступности или сбое
  swaylock — TUI-фолбэк `kos-lock`; без заданного пароля показывает
  подсказку и уведомление; автозапуск `swayidle` и `kos-login-start`
  (блокировка при старте по `login_lock=1`).
- Браузер `kos-browser`: исправлен запуск на FAT32 `/persist` — профиль
  выбирается только на ФС с поддержкой симлинков (`/persist/kosb-profile`
  или `/run/kos/kosb-profile` на live-USB), лог — `/run/kos/browser.log`;
  при сбое полного набора флагов скрипт пробует минимальный Wayland, X11
  и чистый профиль, права профиля 700/600.
- Sway: буквенные хоткеи переведены на `bindsym --to-code`, поэтому
  сочетания работают и при русской раскладке.
- Документация и сайт: README, `docs/*` и исходники сайта обновлены под
  новые окна, сайдбар, обои, раскладку, приветствие, блокировку и браузер;
  добавлены разделы «Первый запуск», «Экран блокировки», «Раскладка и
  язык», «Обои и день/ночь».

### Пересборка беты: исправления рабочего стола — 1 января 2027

- Ярлыки и виджеты `1:home` (`kos-desktop --band`, `kos-dash`, `kos-fetch`,
  `kos-sys` и новогодние спрайты) больше не перекрывают окна: `kos-window
  daemon` убирает их на скрытый стол `9:home-widgets`, пока на `1:home`
  открыто обычное окно приложения, и возвращает обратно (с перерасстановкой
  `kos-arrange-once`), когда окон нет. Меню, шпаргалка, питание, игры,
  календарь и салют их не скрывают.
- `kos-launch` запускает приложение на текущем рабочем столе и больше не
  переключает воркспейс из поля `Workspace` в `.desktop`; старое поведение —
  `kos-launch --workspace <app>` или `KOS_LAUNCH_WORKSPACE=1`.
- `kos-files-gui` — обычное окно с серверной шапкой Sway и кнопками
  свернуть/развернуть/закрыть (`border normal 1`, `SDL_WINDOW_RESIZABLE`),
  раскладка адаптируется под размер окна (компактные кнопки при ширине
  < 760 px).
- `kos-fetch` и `kos-sys` используют штатную шапку Sway с рабочими кнопками
  вместо нарисованной в TUI полосы заголовка (`border normal 1`, имя окна
  через OSC 0: `kOS — fetch`, `kOS — система`).
- Системный часовой пояс: `kos-daynight` при выборе пояса обновляет
  `/etc/localtime` и `/etc/timezone` (резервно `/run/kos/localtime`,
  `/run/kos/timezone.env` и `/run/kos/tz.env` для shell), поэтому `date`,
  терминал, часы Waybar и виджеты показывают одно местное время; часы
  обновляются сразу сигналом Waybar `SIGRTMIN+8`.
- `kos-welcome` показывает выбранный часовой пояс (учитывает
  `/run/kos/kos-theme.conf` и `/persist/kos-theme.conf`), проверяет имя зоны
  по `/usr/share/zoneinfo` и сразу обновляет цвета после смены пояса/темы.
- Новогодний салют: `kos-festive-auto` запускает его только 1 января по
  местному времени в окне `[00:00:00, 00:02:00)` (TZ из темы/системы через
  `kos-newyear-lib`), `kos-salute --auto` сам закрывается в 00:02:00; при
  входе в 00:02 и позже, днём 1 января или в другой день салют не
  запускается и не повторяется в том же году. Ручной `kos-salute` работает
  до `q`/`Esc`. `kos-festive status` показывает часовой пояс и окно салюта.
- Пересобраны образы 0.2.0-beta (commit `8036677`): обновлены
  `kOS-beta.iso`, `kOS-newyear.iso`, initramfs, `.sha256`, `build.txt` и
  `SHA256SUMS`.

### Пересборка беты: исправления окон и бренд — 2 января 2027

- Геометрия окон: правила Sway привязаны к точным `app_id` (`^kos-menu$`,
  `^kos-welcome$`, `^kos-cal$`, `^kos-cal-pixel$`, `^kos-fetch$`,
  `^kos-files-gui$` и т.д.), чтобы `kos-cal` не перехватывал `kos-cal-pixel`
  и соседние окна. `kos-arrange-once` сначала меняет размер, затем позицию и
  повторяет раскладку через 0.2 с; `kos-window` восстанавливает
  floating-геометрию после maximize с повторными попытками; `kos-daynight`
  возвращает плавающие окна после перерисовки темы/доступности (Waybar
  CSS/config).
- Заголовки окон: `kos-term` задаёт `--title` (`kOS — терминал`,
  `kOS — калькулятор`, `kOS — настройки`, `kOS — система`), `kos-calc`,
  `kos-settings` и `kos-sys` выставляют OSC 0; `kos-fetch` перерисовывает
  карточку при изменении размера окна; часы Waybar обновляются раз в
  секунду.
- Корзина: `kos-sidebar trash` создаёт `/persist/.Trash` (при смонтированном
  `/persist`) или `/run/kos/.Trash` и всегда передаёт `--path` в
  `kos-files-gui`.
- Часовой пояс и доступность: системный TZ применяется через
  `/etc/localtime` и `/run/kos/tz.env` для shell; после смены доступности
  или темы плавающие окна возвращаются на место.
- Бренд и ASCII-чашка: `kos-boot` показывает каноническую ASCII-чашку
  `cup-big.txt` (перекрывает базовый чайник), `/etc/kos/shrc` печатает её в
  новом интерактивном терминале, если `kos-fetch` уже не нарисовал чашку.
  `kos-brand` (`cup`, `cup-mini`, `mug`, `lockup`, `paths`, `check`) даёт
  лок-ап из ASCII-чашки и пиксельной «Кружки >_»; лок-ап добавлен в
  `kos-welcome`, TUI `kos-lock` и `kos-sysinfo`, иконка чашки — в
  `kos-games`/`kos-menu`.
- Бренд-ассеты: в PNG/SVG кружки вырезы `>_` и ручки прозрачные (`alpha=0`),
  фавикон — кружка на тёмной скруглённой плитке `#1A120C`; в
  `/usr/share/kos/brand/` лежат `kos-mug-*.png`, `kos-mug.svg`, `kos-mug.xpm`,
  `kos-mug.ans` и README.
- Сайт: в шапке, футере и админке восстановлена пиксельная надпись kOS
  (`kos-mark.png`, 31×15, 62×30 без растягивания), добавлены фавиконы,
  Open Graph и секция «Бренд» на `/about`.
- Пересобраны образы 0.2.0-beta (commit `4fa4fd5`): обновлены
  `kOS-beta.iso`, `kOS-newyear.iso`, initramfs, `.sha256`, `build.txt` и
  `SHA256SUMS`.

### Оформление рабочего стола

- Обои — плавная анимация `kos-wallpaperd` (Wayland layer-shell, 2 кадра/с):
  волны переливаются, солнце опускается и превращается в луну; небо —
  crossfade `anim/day.png` → `anim/night.png`. 24 статичных кадра 1920x1080
  (`/etc/kos/wallpapers/wallpaper-00.png` … `wallpaper-23.png`) и дневной
  запасной `wallpaper.png` остаются фоном для `wbg` и превью. Само светило
  (солнце и луна) и свечение вокруг него нарисованы пиксельно, в стиле
  пиксельной версии, без размытия; фон, волны и виньетка остаются плавными.
  Рисует `build/gen_wallpaper.py` (кадры, `anim/` и `wallpaper.png`).
- Панели Waybar (верхняя панель, левый сайдбар, нижний док) со шрифтом
  CaskaydiaCove NF (Nerd Font, пакет `font-cascadia-code-nerd`) и иконками
  Nerd Font; шаблоны — в `rootfs-gfx/etc/kos/templates/waybar/`,
  `kos-daynight` подставляет цвета текущей фазы, `build/gen_theme_assets.py`
  обновляет статические копии в `rootfs-gfx/etc/kos/waybar/`. Часы верхней
  панели показывают текущую раскладку (`… · RU/EN`), сайдбар — лаунчер окон
  (`kos-sidebar`), свёрнутые окна — в трее `kos-window`.
- Виджеты рабочего стола в окнах foot: `kos-dash` (ASCII-чашка, имя
  «KipyatochekOS» и цитата), `kos-fetch` (карточка системы на Rust) и
  `kos-sys` (монитор CPU, памяти и процессов); расставляет их `kos-arrange`
  через `kos-arrange-once`.
- Меню `kos-menu` по `Super+Shift+M` — плавающее окно foot с иконками Nerd
  Font и пунктами `1`..`9`, `0`, `q`; настройки `kos-settings` — текстовое
  TUI (тема и день/ночь, пресеты, система, нижняя полоса, секретный раздел,
  установка на диск); календарь `kos-cal` — текстовый виджет в окне foot с
  русским месяцем, сеткой Пн–Вс и подсветкой сегодняшнего дня.
- Пиксельные наработки остаются в репозитории: исходники на Rust + SDL2
  (`rust/kos-desktop/`, `rust/kos-menu/`, `rust/kos-cal/`,
  `rust/kos-settings/` и скрипты `rust/build-desktop.py`, `build-menu.py`,
  `build-cal.py`, `build-settings.py`), готовые бинарники `kos-desktop`,
  `kos-settings-pixel`, `kos-cal-pixel`, пиксельные иконки
  `/usr/share/kos/icons/`, шрифт «kOS Pixel»
  (`/usr/share/fonts/kos/kos-pixel.ttf`) и генераторы
  `build/gen_pixel_icons.py`, `build/gen_pixel_font.py`. В стандартном
  интерфейсе запускается только полоса ярлыков `kos-desktop --band`;
  `kos-settings-pixel`/`kos-cal-pixel` и полный режим `kos-desktop` не
  используются.
- Ярлыки рабочего стола и таскбара (`kos-shortcuts`, `kos-launch`,
  `kos-open`, реестр `/usr/share/kos/apps/*.desktop`, конфиги
  `/persist/kos-shortcuts.conf` и `/persist/kos-desktop.conf`): полоса
  ярлыков `kos-desktop --band` активна на `1:home` (её запускает Sway),
  нижний док и сайдбар — модули Waybar, `kos-shortcuts render` собирает
  динамический таскбар по запросу.

### Ярлыки рабочего стола

- Sway запускает `kos-desktop --band` — лёгкое окно 537x190 в (160,40) с
  ярлыками рабочего стола поверх `1:home`, без обоев и карточек.
- Новое: `Super+D` — вернуться на рабочий стол (`1:home`);
  `kos-arrange-once` ставит полосу ярлыков, не перекрывая сайдбар.
- `kos-desktop` (Rust + SDL2): полоса ярлыков 5x2 заполняется построчно,
  перетаскивание, двойной клик, правый клик (открыть/убрать, добавить
  приложение/папку/файл, сбросить ярлыки), клавиатура (стрелки, Enter,
  Delete, Esc), сохранение позиций в `/persist/kos-desktop-band.conf`;
  по умолчанию 10 ярлыков (Терминал, Файлы, Браузер, Магазин, Защита, Музыка,
  Монитор, Заметки, Счёт, Настройки); полный режим и пиксельные
  `kos-settings-pixel`/`kos-cal-pixel` в стандартном интерфейсе не
  запускаются.
- `kos-menu`: вторая страница «ещё» (Магазин, Безопасность, Анонимность,
  Пентест, Обновления, Заметки, Калькулятор, Приветствие, Бэкапы), переход
  по `e`/Tab, возврат по `0`; пункт «Установка» запускает графический
  установщик, «Файлы» — графический файловый менеджер.
- `kos-welcome`: центр знакомства (версия, железо, память, диск, быстрые
  действия), `--if-needed`/`--dismiss`/`--status`/`--reset`, флаг
  `/persist/kos-welcome.done`; автозапуск при первом входе
  (`kos-welcome --if-needed`), в меню — язык интерфейса, время и часовой
  пояс, доступность, блокировка экрана/пароль, тема, праздник, магазин,
  обновления, бэкапы, безопасность, настройки и документация.
- Новые пиксельные иконки `store`, `shield`, `anon`, `pentest`,
  `update`, `calc` в `build/gen_pixel_icons.py` (все размеры XPM/PNG).

### Безопасность и анонимность

- `init`: `umask 077`, `/tmp` и `/dev/shm` монтируются с `noexec`, права
  `700` на `/run/kos`, `/run/user/0`, `/root` и профиль kOSb, `umask 077` в
  `/etc/profile` и `/etc/kos/shrc`; харденинг sysctl применяется при
  загрузке (dmesg/kptr_restrict, ptrace_scope, bpf/perf/kexec, RASP,
  protected symlinks/hardlinks/fifos/regular, rp_filter, SYN-cookies и др.)
  и из `/etc/sysctl.d/99-kos.conf`.
- `kos-firewall` (nftables/iptables с честным fallback): входящие по
  умолчанию закрыты, разрешены loopback, established/related, DHCP-ответы,
  ICMPv6 ND и ICMP echo; правила — `/etc/kos/firewall.conf`,
  `/persist/kos-firewall.conf`, автозапуск из `/etc/security.conf`.
- `kos-security` (и `kos security`) — статус, аудит, рекомендации,
  управление фаерволом, блокировкой и sysctl; `kos-lock` — блокировка экрана
  и консоли паролем (хэш SHA-512 crypt в `/persist/kos-lock.conf`, 600;
  пароль по умолчанию не задан).
- `kos-anon` — TUI/CLI-центр анонимности: Tor/прокси, DoH, kill switch,
  MAC/hostname, проверка утечек, очистка следов; шаблоны
  `/etc/kos/anonymity/{torrc,proxychains.conf}`, состояние 700/600.
- `kos-vault` (AES-256-CBC + PBKDF2-SHA256, 120000 итераций),
  `kos-wipe` (затирание файлов и следов), `kos-passgen` (пароли и фразы из
  256 слов с оценкой энтропии).

### Пентест, форензика и пароли

- `kos-pentest` (TUI/CLI: разведка, сканирование, сниффинг, соединения,
  хэши, этика), `kos-recon` (быстрая разведка по одной цели), `kos-lab`
  (учебный стенд только на 127.0.0.1: HTTP 8080, TCP 9001, UDP 9002,
  SLOW 9003), `kos-netcheck` (интерфейсы, маршруты, DNS, ARP, шлюз,
  слушающие порты по `/proc`/`/sys`).
- `kos-hash`, `kos-strings`, `kos-hexdump`, `kos-forensics`,
  `kos-passaudit`, `kos-encrypt`/`kos-decrypt` (контейнер `KOS-ENC-v1` с
  AES-256-CBC, PBKDF2 и проверкой SHA-256).
- Пакеты для легального white-hat: `nmap` (+ скрипты, ncat, nping),
  `masscan`, `arp-scan`, `nbtscan`, `mtr`, `iperf3`, `net-snmp-tools`,
  `ngrep`, `tcpflow`, `nethogs`, `iftop`, `sslscan`, `ffuf`, `aircrack-ng`,
  `ltrace`, `binutils`, `gdb`; словарь `common-web.txt`.
- Методичка и честные ограничения — `rootfs-gfx/usr/share/kos/pentest/README.md`.

### Приложения, медиа и игры

- Продуктивность: `kos-notes`, `kos-calc` (свой парсер без `eval`),
  `kos-todo`, `kos-timer` (таймер, секундомер, будильник).
- Медиа и система: `kos-screenshot` (grim/slurp), `kos-clip` (wl-copy или
  файл-фолбэк, история без паролей), `kos-volume`, `kos-brightness`,
  `kos-color`, `kos-fonts`.
- Терминальные игры: `kos-mines`, `kos-2048`, `kos-sudoku` с рекордами в
  `/persist`, `--selftest` и восстановлением терминала.
- Справки — `/usr/share/kos/apps-help/README.md`, `/usr/share/kos/games/README.md`.

### Магазин, обновления, бэкапы и свой репозиторий

- `kos-store` — магазин приложений (TUI/CLI): каталог 89 реальных пакетов
  Alpine v3.24 по разделам, поиск, установка и удаление через apk (`kos-pkg`),
  подтверждение и понятные ошибки; `kos-pkg` — обёртка над apk.
- `kos-update` — центр обновлений (check/apply/status/log/rollback и TUI),
  журнал `/persist/kos-update.log`, автоматический снапшот конфигов через
  `kos-backup` перед обновлением.
- `kos-backup` — резервные копии конфигов в `/persist/backups` (tar.gz),
  backup/list/restore/prune/status, защита от path traversal.
- Собственный APK-репозиторий `/usr/share/kos/repo/x86_64`: пакеты
  `kos-tools`, `kos-games`, `kos-docs`, `kos-meta`, подписанный
  APKINDEX.tar.gz (RSA256), публичный ключ
  `/etc/apk/keys/kos@kipyatochek.rsa.pub`, локальный репозиторий в
  `/etc/apk/repositories`; сборка `build/kos_repo.py`.

### Графический установщик, файловый менеджер, блокировка и настройки

- `kos-installer-gui` (Rust + SDL2, 760x520): выбор диска, защита live-диска,
  подтверждение, запуск `/usr/bin/kos-install`, прогресс и результат;
  `--list-disks`, `--dry-run`, `--disk`, `--disks`; `kos-recover` —
  проверка диска, переустановка загрузчика и восстановление из бэкапа.
- `kos-files-gui` (Rust + SDL2, 960x600): сайдбар мест, сортировка, иконки,
  мышь и клавиатура, адресная строка, новая папка, переименование, удаление в
  корзину, копирование/вставка, открытие через `kos-open`, терминал,
  `--path`/`--help`/`--version`; `files.desktop` и `Super+E` теперь
  запускают GUI-версию.
- `kos-screenlock`: swaylock + PAM (`kos-screenlock pam-auth`, без правки
  `/etc/shadow`), `Super+L` (в конце sway config с `--no-warn --to-code`,
  чтобы не конфликтовать с focus right; `Super+Right` — фокус вправо),
  общий пароль с `kos-lock`, автоблокировка по простою
  (`idle_timeout=600`), `login_lock` и `kos-login-start`; без заданного
  пароля показывает подсказку и уведомление, при недоступности или сбое
  swaylock — TUI-фолбэк `kos-lock`; в `apkfetch.py` добавлены `swaylock`,
  `swayidle`, `linux-pam`.
- `kos-settings`: разделы «Экран и доступность», «Звук», «Сеть»,
  «Пользователи», «Приложения», «Обновления», «Безопасность»; новые
  `kos-users` (list/groups/add/del/passwd/lock/unlock/backup/restore) и
  `kos-accessibility` (крупный шрифт, высокий контраст, уменьшение
  анимаций, лупа, озвучивание).
- `kos-games`: меню дополнено «Сапёром», «2048», «Судоку», пасхалками
  «Косынка» и Doom (если включены).

### Лицензии, GPL-комплектация и подписи

- `build/gen_third_party.py` и `THIRD_PARTY_NOTICES.md`: 525 пакетов
  Alpine v3.24 с версиями, выражениями лицензий и ссылками на aports и
  upstream; `SOURCE_OFFER.md`: предложение исходников для GPLv2 §3,
  GPLv3 §6, LGPL и AGPL (aports, dl-cdn, upstream, GitHub issues, 3 года,
  mere aggregation); `licenses/`: 15 канонических текстов (GPL-2.0/3.0,
  LGPL-2.1/3.0, AGPL-3.0, MIT, BSD-2/3, Apache-2.0, MPL-2.0, ISC, Zlib,
  OFL-1.1, CC-BY-4.0, X11) и README; копии в `/usr/share/doc/kos/`.
- GPG-подпись релиза: ключ kos-release (`keys/kos-release.asc`,
  `keys/README.md`), `build/sign-release.py` подписывает SHA256SUMS и
  релизные файлы (`.asc`), `--verify-only` проверяет подписи; приватный
  ключ в репозиторий не входит.

### Браузер kOSb

- Правила блокировки расширены: `rules/ads.json` — 234 домена,
  `rules/trackers.json` — 220 правил.
- Антифингерпринт: шум в `getImageData`, подмена `screen`, `plugins`,
  `getBattery`, `enumerateDevices`, `NetworkInformation`, WebGPU
  `GPUAdapterInfo`, Client Hints и `getBoundingClientRect`; WebRTC-политика
  `disable_non_proxied_udp`.
- Опасные разрешения (геолокация, камера, микрофон, уведомления, датчики,
  буфер обмена, автозапуск) блокируются по умолчанию; переключатель в
  настройках возвращает стандартный запрос.
- Исключения для сайтов (щит и антифингерпринт), панель защиты активного
  сайта в боковой панели, разрешающие DNR-правила для исключений.
- Приватные флаги дополнены (без сетевого предсказания/преконнекта/
  пререндера, автозапуска служб и фонового режима); профиль получает права
  `0700` (`chmod`/`umask` в `kos-browser`, `icacls` в `kOSb.ps1`).
- Исправлен запуск на FAT32 `/persist`: профиль выбирается только на ФС с
  поддержкой симлинков (`/persist/kosb-profile` или `/run/kos/kosb-profile`
  на live-USB), лог — `/run/kos/browser.log`; при сбое полного набора флагов
  `kos-browser` пробует минимальный Wayland, X11 и чистый профиль.

### Исправления и оболочка

- `kos-desktop` (экспериментальный слой): исправлены координаты мыши SDL
  (клики и перетаскивание ярлыков), сохранение позиций ярлыков (слияние с
  существующим конфигом, запись через временный файл и проверка монтирования
  `/persist`), пустой список ярлыков, запасные иконки, перетаскивание с
  ограничением по экрану, перерисовка при изменении размера окна, корректное
  завершение дочерних процессов.
- `kos-shortcuts` (экспериментальный слой): `render` собирает нижний таскбар
  из `custom/pin-*` с CSS `background-image` (иконки 32x32) вместо модулей
  `image#`, которые зависали в Waybar; корректное экранирование имён и команд
  в JSON и `on-click`, `--` для `kos-open`, перезагрузка только нижнего
  таскбара.
- `kos-open` принимает `--` и открывает `.svg`; `kos-launch` проверяет
  `Hidden`/`Requires` и возвращает коды ошибок; `kos-files`, `kos-sys`,
  `kos-games`, `kos-install`, `kos-readkey`, `kos` — мелкие исправления
  (защита live-диска и целых дисков в установщике, `/run/kos` вместо `/tmp`,
  кавычки и пути).
- `kos-daynight`, `kos-clock`, `kos-theme-env`: часовые пояса `±HH:MM` и
  `±HHMM`, безопасное чтение и экранирование `theme.env`, сброс ключа,
  понятные коды выхода.
- `kos-cal` (текстовый календарь): исправлены месяцы 01–09.
- Версия в интерфейсе (`kos-fetch`, `kos info`) теперь читается из
  `/etc/kos/version`: alpha показывает `0.2.0-alpha`, бета — `0.2.0-beta`.
- Исправления окружения Waybar: `update-mime-database /usr/share/mime` в
  `init`, пакеты `glycin-loaders-all` и `mount` в `apkfetch.py`, `rbind`+
  `chroot` в `kos-session` — иконки и панели снова рисуются.
- Правки раскладки Sway: `kos-arrange-once` расставляет `kos-dash`,
  `kos-fetch`, `kos-sys`, меню и календарь на `1:home`, не перекрывая
  сайдбар.

### Ядро на Rust (milestone 8–11)

- Milestone 8: job control (`&`, `jobs`, `fg`, `bg`, группы процессов),
  `pipe`/`dup`/`dup2`/`fcntl`/`FD_CLOEXEC`, POSIX `waitpid`, 13 сигналов,
  маски, `sigaction`, `SIGCHLD`/`SIGSTOP`/`SIGTSTP`/`SIGCONT`, `Ctrl+Z`
  по группе; `brk`/`mmap`/`munmap`; `stat`, `lseek`, `unlink`, `chdir`,
  `getcwd`, `time`, `getppid`, `setpgid`/`getpgid`; shebang и поиск в `PATH`;
  русская раскладка ЙЦУКЕН, Caps Lock, стрелки, Home/End/Delete/PgUp/PgDn;
  ACPI (`RSDP`/`RSDT`/`FACP`/`DSDT`, `_S5`, reset); DHCP, UDP, TCP-клиент, DNS;
  FAT32 `mkdir`/`rmdir`/`mv`, `cd /disk`. Новые демо-программы `groupdemo`,
  `heapdemo`, `pipedemo`, `showargs`, `sigchld`.
- Milestone 9: графический режим — VBE-фреймбуфер 1024x768x32 (Bochs VBE DISPI,
  BAR0, отображение в ядро), теневой буфер, пиксельный шрифт 8x16 с кириллицей,
  верхняя панель с часами RTC, окно-терминал 80x25, PS/2-мышь (курсор, клики,
  фокус окна), переключение `F1`/`TEXT`/`text`/`gfx off` и обратно `gfx`,
  fallback в VGA-текст. Всего 148 команд. Скриншоты и логи — в `kernel/docs/`.
- Milestone 10: copy-on-write `fork` (счётчики ссылок на страницы пула,
  разделяемые read-only страницы с `PTE_COW`, копирование при записи в
  родителе и ребёнке), demand-zero страницы для `brk`/`mmap` (физическая
  страница выделяется по первому обращению из ring 3 или ядра), системный
  вызов `mprotect` (33) с `PROT_NONE`/`READ`/`WRITE`/`EXEC` и приватной
  копией расшаренных страниц, статистика пула в `mem`/`lsmem` (used/peak,
  shared, cow faults, fork shared, demand faults). Новые демо-программы
  `cowdemo`, `protdemo`, `demanddemo`; версия ядра — `0.10`. Доказательства —
  `kernel/docs/serial-m10-*.log` и `screen-m10-*.png`.
- Milestone 11: пользовательские сокеты — системные вызовы 34–43
  `socket`/`bind`/`listen`/`accept`/`connect`/`send`/`recv`/`sendto`/
  `recvfrom`/`shutdown` (`src/socket.rs`), TCP-сервер и несколько
  TCP-соединений, UDP, `read`/`write` на сокетах, блокирующие вызовы с
  `EINTR`, loopback для `127.0.0.0/8` и собственного IP (работает и без
  NIC), статистика сокетов и loopback в `netstat`. Демо-программы
  `tcpdemo`, `udpdemo`, `tcpclient`; версия ядра — `0.11`. Доказательства —
  `kernel/docs/serial-m11-*.log` и `screen-m11-*.png`.
- Текущее состояние и ограничения ядра — в `kernel/README.md`.

### Системные скрипты и Rust-приложения

- `rootfs/init`, `kos-install`, `kos-session`: `persist` монтируется только
  после проверки маркеров (загрузочный раздел не принимается за `/persist`),
  установщик проверяет аргументы, диапазон выбора диска и ошибки копирования,
  переносит настройки темы, ярлыков и игр, сессия проверяет сокеты seatd/dbus.
- `kos`, `kos-theme-env`, `kos-clock`, `kos-daynight`, `kos-status`,
  `kos-bottom`, `kos-notice`: безопасный разбор `theme.env` без `source`,
  корректный `TZ` для именованных и числовых поясов, проверка ошибок записи,
  фоновый сон демона не задерживает завершение.
- `kos-boot`, `kos-tui`, `kos-readkey`, `kos-cal`, `kos-dash`, `kos-keybar`,
  `kos-menu`, `kos-music`, `kos-sys`, `kos-games`, `kos-files`, `kos-presets`,
  `kos-settings`: восстановление курсора и терминала по сигналам, выход по
  EOF/пустому ключу, исправлена арифметика CPU в `kos-sys`, `kos-settings`
  запускается в `kos-term` без терминала.
- `kos-selftest`, `kos-diag`, `kos-ip`, `kos-launch`, `kos-browser`,
  `kos-shortcuts`, переключатели и `kos-arrange-once`: проверка `/persist`,
  регистронезависимый `Hidden`, якорные шаблоны `pgrep`, экранирование
  workspace и CSS, проверка ошибок записи.
- Rust-приложения (`rust/`): исправлена сборка `kos-snake` (выбор musl),
  естественная сортировка пакетов, `build-menu.py` по умолчанию собирает
  `kos-menu-pixel` и не перезаписывает классическое меню; RAII-очистка
  SDL-ресурсов, таймауты внешних утилит, saturating-арифметика скролла,
  атомарная запись рекорда змейки, защита от path traversal в иконках,
  валидация `theme.env` в `kos-fetch`, обработка `--help`. Добавлены
  юнит-тесты (69 Rust + 6 Python, `rust/run-tests.sh`).

### Сборка бета-релиза

- `VERSION` (`0.2.0-beta`), `build/build-beta.ps1`: бета-initramfs, ISO
  (BIOS + UEFI), ядро, `kOS-beta.sha256`, `kOS-beta.version`,
  `kOS-beta-build.txt` и `SHA256SUMS`.
- `build/mkrelease.py` (метаданные, заметки, проверка `SHA256SUMS`, проверка
  ASCII и служебных подписей инструментов) и `build/release-github.ps1`
  (публикация релиза через `gh`, `--prerelease` для бета-версий).
- `docs/release.md` — порядок сборки и публикации бета-релиза.
- `build/build-alpha.ps1` всегда запускает `apkfetch.py` (кэш пакетов
  переиспользуется, новые `ROOTS` подхватываются без ручного удаления
  `out/apk-list.txt`); в `apkfetch.py` добавлены пакеты пентеста/white-hat.
- В `build/requirements.txt` добавлен `fonttools` для `gen_pixel_font.py`.
- `build/build-alpha.ps1` также запускает `gen_third_party.py`, копирует
  LICENSE/THIRD_PARTY_NOTICES.md/SOURCE_OFFER.md/licenses в
  `/usr/share/doc/kos/` и собирает локальный репозиторий `kos_repo.py`.
- `build/sign-release.py` и `keys/`: GPG-подпись SHA256SUMS, ISO, initramfs,
  ядра, sha256-файла и публикация `kos-release.asc` в ассетах релиза.

### Новогодний режим, языки и локальный APK-репозиторий

- `kos-festive on|off|toggle|status|is-on|boot|render-wallpaper` — праздничное
  оформление: обои `kos-newyear-day.png`/`kos-newyear-night.png` с ёлкой и
  редким снегом, гирлянда в верхней панели, пункт «Праздник» в сайдбаре,
  звёздочка в доке, экран блокировки `kos-newyear-lock.png`, спрайт в
  `kos-welcome`; состояние в `/persist/kos-festive.conf` (или `/run/kos` до
  перезагрузки), флаг `/etc/kos/festive.conf` — для новогоднего издания.
- `kos-salute` и `kos-newyear-art` (Rust + SDL2) — окно салюта 740×550
  (12 PNG-кадров, часы 00:00, «С НОВЫМ ГОДОМ!», Enter — повторить, q/Esc —
  закрыть), спрайты `dash-newyear.png`, `welcome-newyear.png`, `garland.png`;
  генератор `build/gen_newyear.py`, сборка `rust/build-newyear-art.py`.
- `kos-festive-auto` — фоновый таймер из Sway: 1 января по местному времени
  в окне 00:00–00:02 один раз в год запускает салют (флаг
  `/persist/kos-festive-salute.done`, салют сам закрывается в 00:02) и при
  необходимости сам включает праздничный режим; `--check`, `--window`,
  `--fire`.
- Новогоднее издание `kOS-newyear.iso`: `build/build-beta.ps1 -Newyear`
  собирает `kOS-newyear-initramfs.cpio.gz`, `kOS-newyear.iso`,
  `kOS-newyear-vmlinuz`, `kOS-newyear.sha256`, `kOS-newyear.version`,
  `kOS-newyear-build.txt` с включённым по умолчанию праздничным режимом
  (`/etc/kos/festive.conf`, `enabled=1`); подписи `kOS-newyear.*` добавлены в
  `build/sign-release.py`, `docs/release.md` описывает `-Newyear`.
- `kos-lang get|set ru|en|toggle|list|conf` и `/usr/bin/kos-lang-env` —
  двуязычный интерфейс (ru/en), словари `/usr/share/kos/i18n/*.tsv` (12
  доменов: common, menu, welcome, keys, power, store, settings, security,
  waybar, lock, games, dash); язык в `/persist/kos-lang.conf`, переключается
  в `kos-settings` (`[l]`), `kos-welcome` и командой `kos-lang set`;
  переведены меню, приветствие, горячие клавиши, питание, магазин,
  настройки, безопасность, Waybar, ярлыки и экран блокировки.
- Локальный APK-репозиторий `kOS 0.2.0-r0`: `apk update` и
  `apk add --no-network kos-meta` работают без сети (пакеты `kos-tools`,
  `kos-games`, `kos-docs`, `kos-meta`, подписанный `APKINDEX.tar.gz`); в
  `build/kos_repo.py` исправлены формат `APKINDEX.tar.gz`/подписи (USTAR) и
  выравнивание control-tar.
- `kos-keys`: шпаргалка переведена на ru/en, строки приведены к текущим
  привязкам Sway (`Super+Space` — раскладка, `Super+Shift+M` — меню,
  `Super+F / Super+Q`, `Super+Shift+Q`, `Super+Z / Shift+Z`,
  `Super+1..7 / Shift`, `Super+Tab / Alt+Tab`, `Super+H/J/K/→`,
  `Super+Ctrl+T`, `Super+Shift+P / Super+R`); `Super+L` — блокировка, фокус
  вправо — `Super+Right`.
- Документация: `docs/newyear.md`, разделы «Первый запуск», «Экран
  блокировки», «Раскладка и язык», «Обои и день/ночь» и «Локальный
  APK-репозиторий» в README, обновлённые `docs/customization.md`,
  `docs/architecture.md`, `docs/release.md`; скриншоты в `docs/screenshots/`.

### Тесты и проверки

- Набор автотестов `tests/` (`sh tests/run-tests.sh`): тесты на
  `kos-shortcuts` (render, конфиг, ярлыки, иконки, экранирование), шаблоны
  Waybar (старые, без пиксельных маркеров), генератор обоев (плавный фон и
  пиксельные солнце/луна/свечение без размытия), реестр приложений, скрипты
  (LF, `sh -n`, служебные подписи) и гигиену репозитория.
- `build/gen_pixel_font.py`: добавлены глифы `#`, `@`, `&` (107 глифов).
- `build/build-alpha.ps1`: проверка `LASTEXITCODE`, поддержка `-Beta` и
  `-Version`.
- Проверено в QEMU: рабочий стол с `kos-dash`, `kos-fetch` и `kos-sys`,
  меню `kos-menu`, настройки `kos-settings`, календарь `kos-cal`, панели
  Waybar и переключение темы «день/ночь».

## v0.2.0-alpha — 30 декабря 2026

Ядро milestone 7, обновлённый браузер kOSb, усиленная безопасность и
экспериментальные пиксельное оформление и ярлыки, которые в бете возвращены к
прежнему кофейному виду.

### Экспериментальный пиксельный интерфейс (возвращён к прежнему виду в бете)

- В alpha были добавлены 21 цветная пиксельная иконка (16/24/32/48/64),
  шрифт «kOS Pixel» из пиксельных глифов 5x7, набор пиксельных кадров обоев
  1280x800, пиксельные панели Waybar и генераторы `build/gen_pixel_icons.py`,
  `build/gen_pixel_font.py`, `build/gen_wallpaper.py`.
- В бете оформление возвращено к прежнему кофейному виду: плавные обои
  1920x1080 (солнце, луна и свечение — пиксельные как деталь), панели Waybar
  со шрифтом CaskaydiaCove NF, виджеты `kos-dash`, `kos-fetch` и `kos-sys` в
  окнах foot, терминальные меню, настройки и календарь. Пиксельные иконки,
  шрифт, генераторы и приложения на Rust + SDL2 остаются в репозитории как
  экспериментальный слой и по умолчанию не запускаются.

### Рабочий стол и окна

- `Alt+Tab` / `Alt+Shift+Tab` — переключение окон, `Super+Ctrl+T` —
  закрепить окно поверх всех.
- Клавиши разделения окон `Super+V` / `Super+Shift+V` и переключения
  `Super+Shift+E`; уведомления mako (закрепление окна, громкость).
- «Игры» убраны из сайдбара и дока — меню игр открывается по `Super+G`
  или пунктом в меню приложений (`Super+Shift+M`).
- Солнце вечером опускается к горизонту, луна ночью стоит ниже.

### Экспериментальные ярлыки и рабочий стол (не активны по умолчанию)

- Реестр приложений `/usr/share/kos/apps/<id>.desktop` (`Name`, `Exec`,
  `Icon`, `Category`, `Workspace`, `Hidden`, `Requires`).
- Утилита `kos-shortcuts` (`list`, `get`, `add`, `remove`, `toggle`, `reset`,
  `render`, `icon`, `name`) и команды `kos shortcut ...`; конфиг
  `/persist/kos-shortcuts.conf` (`taskbar=app:term,dir:/путь,file:/путь`).
- Запуск из реестра: `kos-launch <id>` (переключает `Workspace`, проверяет
  `Requires`) и `kos-open <путь>` (папка — `kos-files`, текст — `less`,
  картинка — папка в `kos-files`).
- `kos-desktop` на Rust + SDL2: обои, кружка с цитатой, карточка системы,
  системный монитор и ярлыки рабочего стола (перетаскивание мышью, позиции в
  `/persist/kos-desktop.conf`, двойной клик — запуск, правая кнопка — меню).
  В стандартном интерфейсе беты `kos-desktop` не запускается, а нижний док
  собирается из фиксированных модулей Waybar.

### Ядро на Rust (milestone 7)

- `fork`, `exec` и `waitpid`: копия адресного пространства, дескрипторов и
  обработчиков сигналов при `fork`, замена образа с `argv`/`envp` и
  сохранением pid, ожидание детей.
- Сигналы `SIGINT`, `SIGTERM`, `SIGKILL`; обработчики `SIG_DFL`, `SIG_IGN`
  и своя функция; `Ctrl+C` посылает `SIGINT` программе на переднем плане.
- Команды `wait` и `kill`; демонстрационные программы `forkdemo`, `sigtest`,
  `execdemo`. Всего 136 команд.
- Скриншоты и подробности — в `kernel/README.md` и `kernel/docs/screen-m7-*.png`.

### Браузер kOSb

- Приватность: HTTPS-only (редирект `http://` → `https://`), DNS-over-HTTPS
  (Cloudflare, Quad9, Google, AdGuard, свой шаблон; `/etc/kosb/doh.conf`),
  блокировка сторонних cookie, защита от фингерпринтинга (canvas, WebGL,
  аудио, `navigator`, WebRTC), запрет Referer, отключённый Privacy Sandbox,
  очистка данных при выходе и счётчик приватности.
- Вертикальные вкладки (боковая панель и страница `tabs.html`), группы
  вкладок, закрепление, недавно закрытые вкладки.
- Сплит-вью: два окна рядом или страница `split.html` с двумя iframe.
- Омнибокс на стартовой странице: подсказки из истории, закладок и плиток.
- Честные ограничения — в `kosb/README.md`.

### Безопасность

- `/persist` монтируется с `nosuid,nodev,noexec` и `umask=077`; конфиги
  ярлыков — обычные текстовые данные.
- `kos.run=` выполняет только команды из allowlist (`kos-diag`,
  `kos-selftest`); произвольный shell-код отклоняется.
- Проверка имён пресетов (`[a-z0-9_-]+`) и схем URL в `kos-browser`.
- В образе есть `sudo` и `su` из Alpine, `sudo` проверен в QEMU.

### Документация

- README, `docs/customization.md` и `docs/architecture.md` обновлены под
  новую систему (тема, обои, панели, меню, настройки, игры, установка).

## v0.1.0-alpha — 28 декабря 2026

Первая альфа kOS (KipyatochekOS): загрузочный Linux-дистрибутив на базе
Alpine-ядра со своим рабочим столом, браузером, играми и экспериментальным
ядром на Rust.

### Система

- Загрузка в QEMU (портативно, без прав администратора), три режима:
  графический рабочий стол, текстовый рабочий стол и консоль.
- Свой `init` (PID 1): модули ядра, `udev`, сеть по DHCP, `/persist` на
  отдельном диске FAT32, анимация загрузки, выбор режима.
- 483 пакета Alpine: полноценные консольные утилиты (coreutils, grep, sed,
  gawk, tar, архиваторы, nano, vim, python3, git, curl, ssh, htop, tmux,
  bash, zsh и другие) — больше 1000 команд в `PATH`.
- Установщик на диск `kos install`: разметка, копирование системы, загрузчик
  syslinux (BIOS и UEFI), перенос настроек. Проверено загрузкой с
  установленного диска в BIOS и UEFI.
- ISO для флешки (BIOS и UEFI) и постоянный диск `/persist`.

### Графический рабочий стол

- Sway + Waybar: верхняя панель, сайдбар, док, меню приложений.
- Модификатор — `Super` (Win/Cmd); мышь работает полностью: клики по
  сайдбару, доку и меню, `Super+ЛКМ` — перетащить окно, `Super+ПКМ` —
  изменить размер.
- Семь рабочих столов, включая `7:games` для игр.
- Тёплая кофейная палитра, ASCII-чашка «Cup of coffee», подпись «Кипяточек».
- Тема «день/ночь» по часовому поясу: утром и днём тёплый кофе, вечером
  закат, ночью лунная пастельно-голубая палитра с тёплым акцентом; плавные
  обои (солнце днём, луна ночью). Настраивается без кода: режим, часовой
  пояс, свои цвета дня и ночи, сброс.
- Утилита `kos-fetch` переписана на Rust (статический бинарник под musl).

### Браузер kOSb

- Chromium со своей стартовой страницей, историей, закладками и настройками.
- Расширение: блокировка рекламы и трекеров, vim-навигация, поиск по
  странице, режим читалки, тёмная тема для сайтов, управление вкладками,
  масштаб, режим «только текст».

### Игры и пасхалки

- **kOS Snake** — своя змейка на Rust + SDL2 (клавиатура, мышь, звук).
- **Nethack** в терминале.
- **«Косынка»** (Klondike Solitaire) на Rust + SDL2 — пасхалка в настройках.
- **Doom (1993)** — оригинальная shareware-версия (doomgeneric + SDL2) как
  пасхалка в секретном разделе настроек.
- Звук (ALSA, QEMU `intel-hda`), Vulkan (lavapipe), геймпады через evdev.

### Экспериментальное ядро на Rust (`kernel/`)

- Multiboot-загрузка, VGA-текст, serial, PS/2-клавиатура через прерывания,
  PIC и таймер PIT, paging, аллокатор кучи, ramfs с каталогами, планировщик.
- 135 команд shell, пайпы `|`, редиректы `>`, `>>`, `<`, алиасы, история.
- Сеть: драйвер e1000, ARP, IPv4, ICMP (`ping` работает).
- Пользовательские программы в ring 3: свои адресные пространства,
  системные вызовы `write`, `exit`, `read`, `getpid`, `yield`, `sleep`,
  `open`, `close`, вытеснение по таймеру.
- Диск: драйвер ATA PIO и файловая система FAT32 (чтение, запись, удаление,
  длинные имена, каталоги).

### Документация и лицензия

- README простым русским языком, `docs/customization.md` (как настроить под
  себя), `docs/architecture.md` (как устроено).
- Лицензия PolyForm Noncommercial 1.0.0.
