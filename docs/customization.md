# Как настроить kOS под себя

kOS устроен так, чтобы его можно было менять без пересборки: почти всё —
это обычные текстовые файлы и скрипты с понятными названиями. Ниже — что где
лежит и как это поменять.

## Тема и цвета

Вся палитра системы живёт в одном файле:

- `/etc/kos/theme.conf` — значения по умолчанию (в образе);
- `/persist/kos-theme.conf` — твои настройки, они перекрывают значения по
  умолчанию и сохраняются после перезагрузки.

Менять можно вручную (это обычный текст `ключ=значение`) или командой
`kos daynight`:

```
kos daynight status                 # что сейчас: режим, время, цвета
kos daynight mode auto              # по времени суток
kos daynight mode day               # всегда дневная
kos daynight mode night             # всегда ночная
kos daynight mode off               # смена выключена
kos daynight timezone Asia/Yekaterinburg
kos daynight set day_accent #ffaa66
kos daynight reset                  # вернуть значения по умолчанию
```

Ключи цветов: `day_bg`, `day_panel`, `day_border`, `day_accent`, `day_text`,
`day_muted` и такие же `night_*`. Цвета задаются в формате `#rrggbb`.

Днём система тёплая, кофейная; вечером солнце опускается к горизонту и
палитра плавно уходит в холодную; ночью — лунные пастельно-голубые тона с
тёплым акцентом. Обои для каждого часа лежат в
`/etc/kos/wallpapers/wallpaper-00.png` … `wallpaper-23.png`. Фон, волны и
виньетка обоев плавные, а солнце, луна и свечение вокруг них — пиксельные,
в стиле пиксельной версии.

## Обои, панели и шрифт

Графический слой — тёплое кофейное оформление: плавные обои с пиксельными
солнцем, луной и свечением, панели Waybar со шрифтом CaskaydiaCove NF
(Nerd Font) и виджеты в окнах foot.

### Обои

`build/gen_wallpaper.py` делает 24 кадра 1920x1080 (по одному на каждый час)
и дневной запасной `wallpaper.png` (кадр на 12:00). Фон — плавный
вертикальный градиент, в нижней трети тонкие контурные волны, утром и днём
над ними поднимается пиксельное солнце с пиксельным свечением, вечером оно
опускается к горизонту, ночью появляется пиксельная луна; по краям виньетка.
Пиксельные светило и свечение — деталь в стиле пиксельной версии, без
размытия; остальной кадр остаётся плавным. В системе кадры лежат в
`/etc/kos/wallpapers/wallpaper-00.png` … `wallpaper-23.png` и
`/etc/kos/wallpaper.png` (в репозитории — `rootfs-gfx/etc/kos/wallpapers/`).

```
python build/gen_wallpaper.py                 # все 24 кадра + wallpaper.png
python build/gen_wallpaper.py --hour 19       # только один кадр
python build/gen_wallpaper.py --hour 19 --out build/out/test-19.png
python build/gen_wallpaper.py --config rootfs-gfx/etc/kos/theme.conf
```

Цвета неба, волн, солнца и луны берутся из `theme.conf` (по умолчанию
`rootfs-gfx/etc/kos/theme.conf`; другой файл можно указать через
`--config`), поэтому кадры можно пересобрать под свою палитру. Уже готовые
обои от `kos daynight set ...` не перекрашиваются — для новых цветов нужно
пересобрать кадры генератором.

### Панели Waybar

Верхняя панель, левый сайдбар и нижний док — три окна Waybar. Шаблоны лежат
в `rootfs-gfx/etc/kos/templates/waybar/`:

- `config` и `style.css` — верхняя панель (высота 32 px): `kOS`, кнопка
  терминала `>_`, IP-адрес, звук, часы и выход;
- `sidebar.json` и `sidebar.css` — левый сайдбар (ширина 150 px): Дом,
  Терминал, Файлы, Браузер, Настройки, Корзина, а также «Косынка» и Doom,
  когда включены пасхалки;
- `bottom.json` и `bottom.css` — нижний док (высота 60 px): Терминал, Файлы,
  Браузер, Настройки, Выход и карточка «kOS · Всё ещё кипяток».

В шаблонах вместо цветов стоят токены `@BG@`, `@PANEL@`, `@ACCENT@` и другие.
Во время работы `kos-daynight --render` подставляет палитру текущей фазы в
`/run/kos/waybar/`. Статические копии для запасного варианта в
`rootfs-gfx/etc/kos/waybar/` обновляет:

```
python build/gen_theme_assets.py
```

### Шрифт и иконки

Панели, меню, виджеты и терминал используют шрифт `CaskaydiaCove NF` из
пакета Alpine `font-cascadia-code-nerd` (в `build/apkfetch.py`; запасной —
`DejaVu Sans Mono`). Он задан в CSS Waybar
(`font-family: "CaskaydiaCove NF", "DejaVu Sans Mono"` в
`rootfs-gfx/etc/kos/templates/waybar/*.css`), в конфиге Sway
(`font pango:CaskaydiaCove NF 10`) и в конфигах foot
(`rootfs-gfx/etc/xdg/foot/*.ini`).

Иконки — глифы Nerd Font из `/usr/bin/kos-icons` (файл подключают
`kos-menu`, `kos-dash`, `kos-sys` и другие скрипты). Вместе с логотипом,
иконкой «Косынки» и Doomguy его генерирует:

```
python build/gen_ui_assets.py
```

### Виджеты рабочего стола

На столе `1:home` работают три виджета в окнах foot:

- `kos-dash` — центр экрана: ASCII-чашка из `/etc/kos/ascii/cup-big.txt`,
  имя «KipyatochekOS» и цитата; окно прозрачное (`dash.ini`);
- `kos-fetch` — карточка системы справа сверху: ОС, версия из
  `/etc/kos/version`, ядро, пакеты, разрешение, DE/WM, тема, шрифт и
  мини-чашка из `cup-mini.txt`. Бинарник на Rust, исходник —
  `rust/kos-fetch/`, сборка — `build\build-rust.ps1` или `rust/build.sh`;
- `kos-sys` — системный монитор справа снизу: CPU, память, swap и таблица
  процессов (`panel.ini`).

Цвета виджеты берут из `/run/kos/theme.env`; `kos-fetch` читает его при
старте, поэтому `kos-daynight` перезапускает его при смене темы. Позиции окон
задаёт `kos-arrange-once` (его несколько раз вызывает `kos-arrange`): сайдбар
слева, чашка в центре, fetch и sys — в правой колонке. Если поменять размеры
окон или добавить свой виджет, поправь координаты в
`rootfs-gfx/usr/bin/kos-arrange-once`.

## Горячие клавиши и рабочие столы

Всё в `rootfs-gfx/etc/kos/sway/config`. Основная клавиша — `Super` (Win/Cmd):

- `Super+Return` — терминал, `Super+B` — браузер, `Super+E` — файлы,
  `Super+M` — музыка, `Super+S` — монитор, `Super+G` — игры;
- `Super+Space` — меню разделов, `Super+Q` — закрыть окно, `Super+D` —
  вернуться на рабочий стол (`1:home`);
- `Super+1..7` — рабочие столы, `Super+Shift+1..7` — перенести окно;
- `Super+ЛКМ` — перетащить окно, `Super+ПКМ` — изменить размер.

Чтобы добавить свою комбинацию, допиши строку:

```
bindsym $mod+x exec /usr/bin/моя-программа
```

## Меню, сайдбар и док

- `rootfs-gfx/usr/bin/kos-menu` — меню по `Super+Space`: плавающее окно foot
  (`app_id kos-menu`), иконки Nerd Font, пункты `1`..`9`, `0` — выход,
  `q` — закрыть. Второе меню (`0` — «Назад») открывает магазин, безопасность,
  анонимность, пентест, обновления, заметки, калькулятор, приветствие и
  бэкапы. Открывает и закрывает меню `kos-menu-toggle`.
- `rootfs-gfx/etc/kos/templates/waybar/sidebar.json` и `sidebar.css` — левый
  сайдбар (Дом, Терминал, Файлы, Браузер, Настройки, Корзина; «Косынка» и
  Doom появляются, когда включены пасхалки). Он всегда на экране и не
  закрепляется.
- `rootfs-gfx/etc/kos/templates/waybar/config` и `style.css` — верхняя
  панель (меню, терминал, IP, звук, часы, выход).
- `rootfs-gfx/etc/kos/templates/waybar/bottom.json` и `bottom.css` — нижний
  док и карточка «kOS · Всё ещё кипяток».

Пункт меню — это строка `item "иконка" "Название" "цифра"` и строка в
`case` с командой; иконка берётся из `/usr/bin/kos-icons`. Пункт сайдбара —
объект в `sidebar.json` с полями `format` и `on-click`.

## Настройки и календарь

- `rootfs-gfx/usr/bin/kos-settings` — текстовые настройки (TUI в терминале):
  тема и день/ночь, экран и доступность, звук, сеть, пользователи,
  приложения, обновления, безопасность, пресеты, система, нижняя полоса,
  установка kOS на диск и секретный раздел. Открываются из меню (пункт 8),
  из сайдбара и дока (кнопка «Настройки») или командой `kos-settings`;
  `kos-settings --theme` (и `kos-theme`) сразу открывает раздел темы,
  `kos-settings --status` печатает краткую сводку.
- `rootfs-gfx/usr/bin/kos-cal` — текстовый календарь в окне foot
  (`app_id kos-cal`): русский месяц, сетка Пн–Вс и подсветка сегодняшнего
  дня; позицию окна задаёт `kos-arrange-once`.

Оба скрипта читают палитру из `/run/kos/theme.env` и перерисовываются при
смене темы.

## Ярлыки рабочего стола и пиксельный слой

Полоса ярлыков рабочего стола активна в стандартном интерфейсе: Sway
запускает `kos-desktop --band` (537x190 в (160,40) на `1:home`), а
`kos-arrange-once` ставит её, не перекрывая сайдбар. Позиции ярлыков полосы
хранятся отдельно в `/persist/kos-desktop-band.conf` (без `/persist` — в
`/run/kos/kos-desktop-band.conf`), а не в `/persist/kos-desktop.conf` полного
режима. Без конфига ярлыков в полосе десять приложений по умолчанию:
`app:term`, `app:files`, `app:web`, `app:store`, `app:security`,
`app:settings`, `app:music`, `app:monitor`, `app:notes`, `app:calc`. Меню,
настройки и календарь по-прежнему
терминальные (`kos-menu`, `kos-settings`, `kos-cal`), нижний док — Waybar;
полный режим `kos-desktop` и пиксельные `kos-settings-pixel`/`kos-cal-pixel`
в стандартном интерфейсе не запускаются.

- **Приложения на Rust + SDL2.** Исходники — `rust/kos-desktop/`,
  `rust/kos-menu/`, `rust/kos-cal/`, `rust/kos-settings/`,
  `rust/kos-files-gui/`, `rust/kos-installer/`; сборка —
  `python rust/build-desktop.py`, `rust/build-menu.py`,
  `rust/build-cal.py`, `rust/build-settings.py`,
  `rust/build-files-gui.py`, `rust/build-installer.py` (нужны `rustc` с
  целью `x86_64-unknown-linux-musl` и пакеты в `build/pkgs`). Готовые
  бинарники `kos-desktop`, `kos-settings-pixel`, `kos-cal-pixel`,
  `kos-files-gui`, `kos-installer-gui` лежат в `rootfs-gfx/usr/bin/`,
  пиксельные иконки — в
  `rootfs-gfx/usr/share/kos/icons/`, шрифт «kOS Pixel» — в
  `rootfs-gfx/usr/share/fonts/kos/kos-pixel.ttf`. Генераторы —
  `build/gen_pixel_icons.py` и `build/gen_pixel_font.py` (второму нужен
  `fontTools`, `pip install fonttools`).
- **Реестр приложений и ярлыки.** Приложения описаны в
  `/usr/share/kos/apps/<id>.desktop` (в репозитории —
  `rootfs-gfx/usr/share/kos/apps/`): `Name`, `Exec`, `Icon`, `Category`,
  `Workspace`, `Hidden`, `Requires`. Что где закреплено, хранит
  `/persist/kos-shortcuts.conf`
  (`taskbar=app:term,app:files,app:web,app:settings`, `desktop=...`;
  элементы `app:<id>`, `dir:<путь>`, `file:<путь>`), позиции ярлыков —
  `/persist/kos-desktop.conf` (`app:term=184,64`). Команды:
  `kos shortcut list|get|add|remove|toggle|reset` (то же самое у
  `kos-shortcuts`), запуск — `kos-launch <id>` и `kos-open <путь>`.
  `kos-shortcuts render` собирает нижний таскбар `bottom.json`/`bottom.css`
  по конфигу, если нужен динамический док вместо фиксированного шаблона.
- **Файловый менеджер `kos-files-gui`.** Запускается по `Super+E` и из
  меню; окно 960x600, слева места (Дом, `/persist`, `/disk`, `/run/kos`,
  `/etc/kos`, `/usr/share/kos`, корень, Корзина), справа список файлов;
  двойной клик открывает папку или файл через `kos-open`, F2 — переименовать,
  Delete — в корзину с подтверждением, Ctrl+Shift+N — новая папка,
  Ctrl+C/Ctrl+V — копировать/вставить, скрытые файлы — по переключателю.

Свои приложения добавляйте файлом `.desktop` в
`rootfs-gfx/usr/share/kos/apps/` (поля `Name`, `Exec`, `Icon`, `Category`,
`Workspace`, `Hidden`, `Requires`).

## Пресеты и текстовый режим

Пресеты лежат в `rootfs/etc/kos/presets/*.conf` (`mint`, `dark`, `alert`,
`pentest`, `coder`). Свои можно положить в `/persist/presets/`. Имя пресета —
только строчные латинские буквы, цифры, `_` и `-`, файл называется
`<имя>.conf`. Внутри — обычные строки `ключ=значение` (`THEME`, `HOSTNAME`,
`PROMPT_MODE`), а не shell-скрипт: `kos preset apply` разбирает их как данные.
Команды:

```
kos preset list
kos preset apply pentest
kos theme alert
kos selftest
```

## Игры и пасхалки

- **kOS Snake** — `Super+G` или пункт «Игры» в меню; исходник
  `rust/kos-snake/src/main.rs`.
- **«Косынка»** — в настройках (`kos-settings`) нажми `k`, появится пункт
  «Косынка»; включи его, и в сайдбаре появится ярлык. Или из терминала:
  `kos solitaire on`. Исходник — `games/solitaire/`.
- **Doom (1993)** — Настройки → «секретный раздел (не нажимать)» → код из
  пяти букв (кто играл в Doom, тот помнит). После включения в сайдбаре
  появляется пиксельный Doomguy. Исходник — `games/doom/`.
- **Терминальные игры:** `kos-mines`, `kos-2048`, `kos-sudoku` — лёгкие
  игры на POSIX sh, запускаются из терминала; рекорды хранятся в
  `/persist/kos-mines.best`, `/persist/kos-2048.best`. Справка —
  `/usr/share/kos/games/README.md`.

## Браузер kOSb

Своя стартовая страница, история, закладки, вертикальные вкладки и
настройки — в `kosb/`. Настройки открываются по клавише `,` в браузере:
поисковик по умолчанию, блокировка рекламы и трекеров, тёмная тема для
сайтов, читалка, размер шрифта, свои правила блокировки. В разделе
«Приватность» включаются HTTPS-only, DNS-over-HTTPS (в kOS настройки DoH
лежат в `/etc/kosb/doh.conf`), блокировка сторонних cookie, защита от
фингерпринтинга, запрет Referer и очистка данных при выходе. Подробности и
честные ограничения — в `kosb/README.md`.

Профиль браузера постоянный: `/persist/kosb-profile` (права 700/600), без
`/persist` — `/run/kos/kosb-profile`; загрузки — в `/persist/Downloads`
(или `/run/kos/Downloads`). Политики Chromium лежат в
`rootfs-gfx/etc/chromium/policies/managed/kosb.json` (без входа в аккаунт и
телеметрии, DuckDuckGo по умолчанию, каталог загрузок и т. д.), ассоциации
браузера по умолчанию для `http`, `https`, `text/html` и PDF — в
`rootfs-gfx/etc/xdg/mimeapps.list` (`kosb.desktop`). Свои правила
блокировки — `rootfs-gfx/etc/kosb/extension/rules/*.json`.

## Магазин, обновления и резервные копии

- **Магазин приложений** — `kos-store`: TUI-каталог пакетов по разделам
  (Браузеры, Игры, Утилиты, Сеть, Разработка, Мультимедиа), установка и
  удаление через `apk`. Неинтерактивно: `kos-store --list`, `--search`,
  `--install <пакет> --yes`, `--remove`, `--update`, `--status`. Обёртка над
  `apk` для терминала — `kos-pkg` (`search`, `info`, `install`, `remove`,
  `update`, `upgrade`, `list`, `clean`). Пакеты ставятся в образ: в
  live-режиме изменения живут до перезагрузки.
- **Свой APK-репозиторий** лежит в `/usr/share/kos/repo` и подключён в
  `/etc/apk/repositories`; его ключ — `/etc/apk/keys/kos@kipyatochek.rsa.pub`.
  Пересобирает репозиторий `python build/kos_repo.py` (пакеты `kos-tools`,
  `kos-games`, `kos-docs` и метапакет `kos-meta`).
- **Центр обновлений** — `kos-update`: `check` (apk update и список),
  `apply [--yes]` (apk upgrade), `status`, `log [N]`, `rollback` (откат
  конфигов через `kos-backup`). История пишется в `/persist/kos-update.log`
  (без `/persist` — в `/run/kos/kos-update.log`).
- **Резервные копии** — `kos-backup`: `backup`, `list`,
  `restore <файл> [--yes]`, `prune [N]` (по умолчанию оставить 5), `status`.
  Архивы конфигов `/persist` лежат в `/persist/backups/kos-backup-*.tar.gz`
  с правами 600 (без `/persist` — в `/run/kos/backups`).
- **Восстановление** — `kos-recover`: `status`, `check`, `restore [архив]`,
  `reset-config`, `fix-persist`, `hints`; запускается и из второго меню
  («Спасение»).
- **Приветствие** — `kos-welcome`: меню первого запуска (тема, часовой
  пояс, магазин, обновления, бэкапы, безопасность, настройки,
  документация), флаг «больше не показывать» — `/persist/kos-welcome.done`,
  автозапуск — `kos-welcome --if-needed`.

## Пользователи, доступность и блокировка экрана

- **Пользователи** — `kos-users`: `list`, `groups [имя]`, `add`, `del`,
  `passwd`, `lock`, `unlock`, `backup`, `restore`. Системные пользователи
  (UID < 1000) защищены, при наличии `/persist` копии
  `passwd`/`shadow`/`group`/`gshadow` сохраняются в `/persist/users`.
- **Доступность** — `kos-accessibility`: `on`/`off`, `large-font`,
  `high-contrast`, `reduce-motion`, `apply`, `magnifier` (честно
  недоступна), `speak [текст]` через espeak/espeak-ng. Настройки —
  `/persist/kos-accessibility.conf` (по умолчанию всё выключено, значения
  в `/etc/kos/accessibility.conf`); крупный шрифт и контраст применяются к
  конфигам foot в `/run/kos/foot`.
- **Экран блокировки** — `kos-screenlock`: `lock` (swaylock, fallback —
  TUI), `idle` (swayidle), `status`, `set-password`/`clear-password`
  (делегирует `kos-lock`), `pam-auth`. `Super+L` и автозапуск `swayidle`
  подключены в `/etc/kos/sway/lock.conf`. Настройки — `/etc/kos/screenlock.conf`
  и `/persist/kos-screenlock.conf`: `idle_timeout=600` (0 — выключить
  автоблокировку), `login_lock=0` (1 — блокировать при старте сессии).

## Установка на диск и независимая загрузка

```
kos install
```

Или графический установщик `kos-installer-gui` (Rust + SDL2, окно 760x520,
запускается из меню пунктом 9 и ярлыком `install.desktop`; вызывает
`kos-install`, лог — `/run/kos/kos-install.log`). В настройках
(`kos-settings`) тоже есть раздел установки. Установщик покажет диски,
спросит подтверждение, разметит диск (FAT32), скопирует ядро и систему,
поставит загрузчик (BIOS и UEFI) и перенесёт настройки из `/persist`. Можно
сразу указать диск: `kos install --disk /dev/vda`.

После установки система грузится сама: на разделе `KOSBOOT` лежат syslinux,
ядро `/boot/vmlinuz` и `/boot/initrd.gz`, а на `KOSDATA` — `/persist`.
Хост, ISO и интернет для загрузки не нужны. Рабочий стол и все файлы
графического слоя (`kos-dash`, `kos-fetch`, `kos-sys`, `kos-menu`,
`kos-settings`, `kos-cal`, панели Waybar, обои 1920x1080 и шрифт
CaskaydiaCove NF) уже внутри initramfs, поэтому установщик копирует их вместе
с системой.
В меню загрузчика можно выбрать `kos` (графика), `tui` (текст) или
`minimal` (консоль).

Бету 0.2.0-beta собирает `build/build-beta.ps1` (тот же конвейер, что и
alpha, версия берётся из `VERSION`): в `build/out` появятся
`kOS-beta-initramfs.cpio.gz`, `kOS-beta.iso`, `kOS-beta-vmlinuz`,
`kOS-beta.sha256`, `kOS-beta.version`, `kOS-beta-build.txt` и `SHA256SUMS`.
Установщик понимает и alpha-, и beta-initramfs; версия видна в `kos info`.
Порядок сборки, проверки контрольных сумм и публикации релиза — в
`docs/release.md`.

## Безопасность, анонимность и пентест

Политика безопасности и фаервола — обычные текстовые конфиги:

- `/etc/kos/security.conf` — автозапуск фаервола, пути к правилам и паролю
  блокировки, профиль браузера, минимальная длина пароля;
- `/etc/kos/firewall.conf` — правила (`enabled`, `allow_tcp`, `allow_udp`,
  `allow_icmp`); изменения сохраняются в `/persist/kos-firewall.conf`
  (он перекрывает `/etc/kos/firewall.conf`);
- `/etc/sysctl.d/99-kos.conf` — харденинг ядра и сети, применяется при
  загрузке и командой `kos security sysctl`;
- `/etc/kos/anonymity/torrc` и `proxychains.conf` — шаблоны для `kos-anon`;
- `/persist/kos-lock.conf` — хэш пароля блокировки (600, создаёт
  `kos-lock set-password`, по умолчанию пароля нет);
- `/persist/kos-vault.enc` (или `~/.kos-vault`) — зашифрованное хранилище
  `kos-vault`.

Команды:

```
kos security status | audit | firewall --help | lock --help | sysctl
kos-firewall status | on | off | restart | rules | set allow_tcp 22
kos-lock set-password | lock | clear-password | status
kos-anon status | check | proxy on | dns doh cloudflare | killswitch on
kos-vault init | add <имя> | get <имя>
kos-wipe <файл>            # затереть и удалить
kos-passgen -l 24 -s -e    # пароль
```

Пентест и форензика (только свои системы, стенд `kos-lab` или цели с
письменным разрешением): `kos-pentest`, `kos-recon <цель>`,
`kos-lab start|status|stop|tasks`, `kos-netcheck`, `kos-hash`, `kos-strings`,
`kos-hexdump`, `kos-forensics`, `kos-passaudit`, `kos-encrypt`/`kos-decrypt`.
Справки — `/usr/share/kos/pentest/README.md` и
`/usr/share/kos/tools/README.md`.

## Приложения, игры и медиа

- Продуктивность: `kos-notes`, `kos-calc`, `kos-todo`, `kos-timer` —
  данные в `/persist` (без него — в `/run/kos`).
- Медиа: `kos-screenshot`, `kos-clip`, `kos-volume`, `kos-brightness`,
  `kos-color`, `kos-fonts`.
- Файлы: `kos-files-gui` — графический менеджер, `kos-files` — терминальный.
- Терминальные игры: `kos-mines`, `kos-2048`, `kos-sudoku` (рекорды в
  `/persist`, `--selftest`); справка — `/usr/share/kos/games/README.md`.
- Исходники `games/` (solitaire, doom) и `rust/` (kos-fetch, kos-snake,
  kos-desktop и другие) — рядом в репозитории.

## Лицензии и исходники

- `LICENSE` — лицензия самого kOS (PolyForm Noncommercial 1.0.0).
- `THIRD_PARTY_NOTICES.md` — перечень пакетов Alpine в образе с версиями,
  лицензиями, `origin` и коммитом `aports`; генерируется
  `python build/gen_third_party.py` по `build/pkgs/*.apk`.
- `SOURCE_OFFER.md` — письменное предложение исходников для компонентов
  GPL/LGPL/AGPL.
- `licenses/` — канонические тексты лицензий; в образе всё это лежит в
  `/usr/share/doc/kos/` (`LICENSE`, `THIRD_PARTY_NOTICES.md`,
  `SOURCE_OFFER.md`, `licenses/`).

## Своё ядро

В папке `kernel/` — отдельное экспериментальное ядро на Rust: свой shell
(148 команд), файловая система в памяти, планировщик, сеть (e1000, ARP, IPv4,
ICMP, DHCP, UDP, TCP-клиент, DNS), процессы и сигналы (`fork`, `exec`,
`waitpid`, job control, 13 сигналов, `Ctrl+C`, команды `wait` и `kill`),
пользовательская память (`brk`, `mmap`, `munmap`), ACPI и FAT32
(`mkdir`/`rmdir`/`mv`, `cd /disk`). В milestone 9 появился графический режим:
VBE-фреймбуфер 1024x768x32, шрифт 8x16 с кириллицей, верхняя панель с часами
RTC, окно-терминал 80x25, PS/2-мышь и переключение в текст по `F1`/`text`.
В milestone 10 добавлены copy-on-write `fork`, demand-zero страницы для
`brk`/`mmap`, системный вызов `mprotect` и демо-программы `cowdemo`,
`protdemo`, `demanddemo`. В milestone 11 появились пользовательские сокеты
(`socket`/`bind`/`listen`/`accept`/`connect`/`send`/`recv`/`sendto`/
`recvfrom`/`shutdown`), TCP-сервер и несколько соединений, UDP, loopback
(работает и без NIC), демо `tcpdemo`, `udpdemo`, `tcpclient`; версия ядра —
`0.11`. Текущее состояние и ограничения — в `kernel/README.md`.
Собрать и запустить:

```
cd kernel
.\build.ps1
.\run.ps1
```

Оно не связано с Linux-образом kOS и живёт своей жизнью — это площадка для
экспериментов.
