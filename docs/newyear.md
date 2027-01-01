# Новогодний режим

Праздничное оформление kOS: зимние обои со снегом, гирлянда в верхней панели,
ёлка на месте виджета kos-dash, отдельный экран блокировки, спрайт в kos-welcome
и салют 1 января.

Основной переключатель — `kos-festive`. Его состояние читают остальные
компоненты (`kos-dash`, `kos-welcome`, `kos-screenlock`, `kos-daynight`).
Новогоднее издание системы (`kOS-newyear.iso`) — та же бета 0.2.0-beta, в
которой режим включён по умолчанию через `/etc/kos/festive.conf` (см.
«Новогоднее издание kOS-newyear» ниже).

Снимки режима в галерее: [desktop-newyear.png](screenshots/desktop-newyear.png)
(рабочий стол), [salute.png](screenshots/salute.png) (салют),
[terminal.png](screenshots/terminal.png) (`kos-festive status`/`on`).

## kos-festive

```
kos-festive on        # включить
kos-festive off       # выключить
kos-festive toggle
kos-festive status    # состояние, обои, экран блокировки, флаг салюта
kos-festive is-on     # код возврата 0, если режим включён
kos-festive boot      # применить обои при старте сессии (если включён)
kos-festive render-wallpaper  # пересобрать обои с ёлкой под текущее разрешение
```

Синонимы: `enable` для `on`, `disable` для `off`, `is_on` для `is-on`.
Внутренние команды для Waybar: `waybar` (строка гирлянды из цветных точек),
`side` (пункт сайдбара «✦ Праздник»), `star` (звёздочка для дока). При
выключенном режиме все три ничего не выводят.

### Флаг состояния

- `/persist/kos-festive.conf` — строка `enabled=1` или `enabled=0`. Основной
  путь, если `/persist` существует и доступен на запись.
- `/run/kos/kos-festive.conf` — запасной путь, если `/persist` недоступен;
  в этом случае режим действует до перезагрузки.
- `/persist/kos-festive` — старый флаг (просто файл); его наличие тоже
  считается включением. Удаляется при `off`.
- `/run/kos/festive` — временная метка включения.
- `/etc/kos/festive.conf` — флаг сборки: если файл читается и содержит
  `enabled=1`, режим считается включённым. Так работает новогоднее издание
  `kOS-newyear`. Если при этом существует `/persist/kos-festive.conf` или
  `/run/kos/kos-festive.conf` с `enabled=0`, он перекрывает флаг сборки —
  режим можно выключить командой `kos-festive off`.

Порядок в `is_on()`: сначала проверяется `state_conf()` (переменная
`KOS_FESTIVE_CONF`, затем `/persist/kos-festive.conf`, если `/persist`
доступен на запись, иначе `/run/kos/kos-festive.conf`): `enabled=1` —
включено, `enabled=0` — выключено. Если файла нет, проверяются
`/persist/kos-festive`, `/run/kos/festive` и `/etc/kos/festive.conf`.

При включении, кроме записи флага, `kos-festive` собирает обои под разрешение
экрана, перерисовывает шаблоны через `kos-daynight --render`, меняет обои,
перезагружает Waybar (`SIGUSR2`, без `swaymsg reload`, чтобы не пропали ярлыки
рабочего стола) и перезапускает виджет dash.

Переменные окружения (используются в тестах): `KOS_PERSIST_DIR`,
`KOS_RUN_DIR`, `KOS_FESTIVE_CONF`, `KOS_FESTIVE_WALLPAPER_DIR`,
`KOS_FESTIVE_NO_WALLPAPER=1`, `KOS_FESTIVE_LOCK`, `KOS_DAYNIGHT_BIN`.

### Обои и композит с ёлкой

Исходные обои:

- `/etc/kos/wallpapers/kos-newyear-day.png` — дневной вариант;
- `/etc/kos/wallpapers/kos-newyear-night.png` — ночной вариант.

Выбор по местному часу: с 07:00 до 17:59 — дневные, иначе ночные. Если по
этому пути уже есть скомпонованный файл `/run/kos/kos-newyear-wallpaper-day.png`
или `-night.png`, берётся он.

`render-wallpapers` (он же `kos-festive render-wallpaper`) определяет размер
экрана через `swaymsg -t get_outputs` (без него — 1280×800) и для day/night
вызывает:

```
kos-newyear-art wallpaper <база> <выход> <W> <H> <dx> <dy> <dw> <dh>
```

`kos-newyear-art wallpaper` берёт базовый PNG, растягивает на W×H, поверх
рисует спрайт `/usr/share/kos/festive/dash-newyear.png` (360×200) в центр
прямоугольника dash-виджета (`left = dx + (dw - 360) / 2 - 38`,
`top = dy + (dh - 200) / 2 + 35`, отрицательные значения прижимаются к 0) и
сохраняет результат в `/run/kos/kos-newyear-wallpaper-<day|night>.png`.
В `kos-festive` координаты dash зашиты: `dx=160`, `dy=48`,
`rx = W - 555 - 30`, `dw = max(300, rx - dx - 10)` (ширина до правого края
панели шириной 555 с отступами), `dh = H - 70 - dy` (высота до низа экрана
с отступом 70).

Установка обоев: `wbg -s <файл>` (старые процессы `wbg` убиваются), если
`wbg` нет — `swaybg -i <файл> -m fill`. При выключении режима `kos-festive`
вызывает `kos-daynight --apply`, а если он недоступен — запускает `wbg -s
/etc/kos/wallpaper.png`.

## kos-festive-auto

Фоновый таймер, запускается из конфига Sway при входе в сессию.

- Часовой пояс берётся через `/usr/bin/kos-newyear-lib`: `KOS_TIMEZONE` из
  `/run/kos/theme.env` (как у `kos-clock` и `kos-theme-env`), при его
  отсутствии — `timezone=` из `/persist/kos-theme.conf` /
  `/run/kos/theme-runtime.conf` / `/etc/kos/theme.conf`, затем системный пояс
  (`TZ` / `/etc/localtime`). Смещения `+05:00` переводятся в POSIX TZ
  `UTC-05:00`, имена зон (`Asia/Yekaterinburg`) передаются в `TZ` как есть.
- Салют запускается автоматически только 1 января по местному времени в окне
  `[00:00:00, 00:02:00)`. Если ПК уже включён до полуночи, цикл спит до
  местной полуночи 1 января (шагами не больше 60 с, последний шаг — точно до
  цели) и запускает салют в 00:00:00. При входе 1 января в 00:00–00:02 салют
  стартует сразу и идёт до 00:02:00; при входе в 00:02 и позже, днём 1 января
  или в любой другой день — не запускается.
- Год запуска пишется в `/persist/kos-festive-salute.done` (или в
  `/run/kos/kos-festive-salute.done`, если `/persist` недоступен), затем при
  наличии `WAYLAND_DISPLAY` стартует `/usr/bin/kos-salute --auto` через
  `setsid`. Повторно в тот же год (в том числе при перезаходе в сессию) салют
  не запускается.
- 1 января (`MM-DD = 01-01`): если нет ни `/persist/kos-festive.conf`, ни
  `/run/kos/kos-festive.conf`, ни `/persist/kos-festive` и режим ещё не
  включён (`kos-festive is-on`), вызывается `kos-festive on` —
  авто-включение праздничного оформления. Запуск салюта это не задерживает:
  сначала стартует салют, потом включается оформление.

```
kos-festive-auto           # цикл (обычный запуск из Sway)
kos-festive-auto --check   # местное время, TZ, путь флага и год, окно, следующая цель
kos-festive-auto --target  # эпоха следующего пробуждения (машиночитаемо)
kos-festive-auto --window  # код 0, если сейчас 1 января 00:00–00:02 по местному TZ
kos-festive-auto --fire    # ручной запуск: записать год в флаг и запустить салют сейчас
```

Синонимы: `run`, `--daemon` для цикла; `check`, `target`, `window`, `fire`
для проверок. Переменные: `KOS_PERSIST_DIR`, `KOS_RUN_DIR`, `KOS_SALUTE_BIN`,
`KOS_FESTIVE_BIN`, `KOS_THEME_ENV`, а для тестов — `KOS_FESTIVE_TZ`,
`KOS_FESTIVE_NOW` (эпоха) и `KOS_FESTIVE_NOW_FILE` (файл с эпохой).

## kos-salute и kos-newyear-art

`kos-salute` — обёртка над `/usr/bin/kos-newyear-art salute`:

- `kos-salute` (или `--manual`) — ручной запуск: окно живёт до `q`/`Esc`/`Enter`;
  так работают пункт меню `kos-welcome` и клик по «Праздник» в сайдбаре.
- `kos-salute --auto` — авто-режим из `kos-festive-auto`: проверяет окно
  `[00:00:00, 00:02:00)` 1 января по местному времени (через
  `kos-newyear-lib`) и вне окна тихо выходит; внутри окна запускает
  `kos-newyear-art salute --until <эпоха 00:02:00>`, чтобы салют сам
  закрылся ровно в 00:02:00.
- `kos-salute --seconds N` и `kos-salute --until <эпоха>` — передаются в
  `kos-newyear-art salute` (авто-закрытие для проверок и скриптов).

`kos-newyear-art` — бинарник на Rust (SDL2 + SDL2_image), окна без рамки.
Спрайты лежат в `/usr/share/kos/festive/`:

| Режим | Окно (app_id) | Спрайт |
|---|---|---|
| `dash` | 360×200 в позиции (204, 324), `kos-newyear-dash` | `dash-newyear.png` |
| `welcome` | 320×240, `kos-newyear-welcome` | `welcome-newyear.png` |
| `salute` | 740×550, `kos-newyear-salute` | 12 кадров `salute/salute-00.png` … `salute-11.png` |
| `wallpaper` | без окна | `dash-newyear.png` поверх базовых обоев |

Режимы:

- `dash` — окно kos-newyear-dash: рисует спрайт ёлки и подписи, а под ним —
  вырезку текущих обоев (из `/run/kos/theme.env`, ключ `KOS_WALLPAPER`),
  чтобы окно сливалось с фоном. Запускается из `kos-festive` после включения
  режима; `kos-dash` в праздничном режиме сразу выходит, поэтому обычного
  терминального виджета нет — ёлка впечатана в обои.
- `welcome` — окно kos-newyear-welcome со спрайтом ёлки и подарков (это декор
  праздничного режима, без надписи «00:00»); процесс завершается, когда
  родитель становится PID 1. Запускается `kos-welcome`.
- `salute` — анимация салюта: 12 PNG-кадров по кругу, кадр меняется каждые 4
  тика по 30 мс; `Enter` — повторить с первого кадра, `q` или `Esc` — закрыть.
  С `--seconds N` или `--until <эпоха>` окно само закрывается в дедлайн
  (таймер монотонный, последний кадр не задерживает выход).
- `wallpaper <base> <out> W H DX DY DW DH` — композит обоев со спрайтом dash,
  см. выше.

Правила для окон в `/etc/kos/sway/config`: `kos-newyear-welcome` — плавающее
без рамки 320×240 без фокуса, `kos-newyear-salute` — плавающее 740×550 по
центру. Там же при старте сессии запускаются `kos-festive-auto` и через 2
секунды `kos-festive boot`.

## Интеграция

### kos-dash

Если `kos-festive is-on` возвращает 0 и `/usr/bin/kos-festive` исполняем, цикл
kos-dash сразу завершается с кодом 0. Вместо него на обоях остаётся
скомпонованный спрайт (см. `render-wallpapers`).

### kos-welcome

- При включённом режиме и наличии `WAYLAND_DISPLAY` и `kos-newyear-art`
  запускается окно `kos-newyear-art welcome` со спрайтом
  `/usr/share/kos/festive/welcome-newyear.png` (ёлка и подарки — декор, не
  поздравление 00:00; если его нужно показывать только в окне салюта, в
  условие запуска добавляют `/usr/bin/kos-festive-auto --window`).
- В меню два пункта: `Праздничный режим: включён/выключен` (ключ `festive`,
  вызывает `kos-festive toggle` и запускает или закрывает спрайт welcome) и
  `Салют 1 января в 00:00 (авто)` (ключ `salute`, запускает `kos-salute`
  вручную — до `q`/`Esc`).
- При включённом режиме заголовок меню — «С Новым годом.» (в английском
  интерфейсе — «Happy New Year.», словарь `/usr/share/kos/i18n/welcome.tsv`).
- В меню также есть пункты «Язык интерфейса» (ключ `lang`, вызывает
  `kos-lang toggle`), «Время и часовой пояс», «Доступность» и «Блокировка
  экрана»; выбор языка сохраняется в `/persist/kos-lang.conf`.
- При первом входе приветствие автозапускается через `kos-welcome
  --if-needed` (флаг `/persist/kos-welcome.done`).
- Меню управляется стрелками `↑↓`, `Enter` открывает пункт, `q` — назад.

### kos-screenlock

Если режим включён и читается `/etc/kos/kos-newyear-lock.png` (1920×1080,
готовая картинка экрана блокировки с ёлкой, гирляндой и надписью «С Новым
годом.»), она подставляется вместо обычных обоев. Блокировка по-прежнему
требует заданного пароля: без него `kos-screenlock lock` показывает
подсказку и уведомление, а не закрывает экран.

### Waybar

- Гирлянда: в шаблоне `style.css` есть токен `@FESTIVE_GARLAND@` в блоке
  `window#waybar.top`. `kos-daynight --render` при включённом режиме и
  наличии `/usr/share/kos/festive/garland.png` (тайл 168×8) подставляет
  `background-image: url("/usr/share/kos/festive/garland.png");
  background-repeat: repeat-x; background-position: left bottom;`,
  иначе — пустую строку.
- Сайдбар: модуль `custom/festive-side`, `exec` — `/usr/bin/kos-festive side`,
  на клик открывается `kos-salute` в окне foot. Стили — в `sidebar.css`.
- Док: модуль `custom/festive-dock` первым в `modules-right` в `bottom.json`,
  `exec` — `/usr/bin/kos-festive star`; стиль — в `bottom.css`.
- Шаблоны лежат в `/etc/kos/templates/waybar/`, установленные копии — в
  `/etc/kos/waybar/`; оба набора должны совпадать.

### kos-daynight

При включённом режиме выбирает новогодние обои по дню/ночи и, если есть
скомпонованный файл в `/run/kos/`, использует его. Праздничные обои
статичны: в `/run/kos/wallpaper.state` пишется `anim=0`, поэтому
`kos-wallpaperd` показывает их без плавной анимации (волны, солнце и луна
анимируются только на обычных `wallpaper-*.png`). Рендер шаблонов Waybar
также учитывает режим (см. «Waybar»).

## Сборка

- `build/gen_newyear.py` — генератор спрайтов (PIL, запускается на хосте).
  Создаёт `dash-newyear.png`, `welcome-newyear.png`, `garland.png`,
  `salute/salute-00.png` … `salute-11.png` в
  `rootfs-gfx/usr/share/kos/festive/`, обои `kos-newyear-day.png` и
  `kos-newyear-night.png` из штатных `wallpaper-12.png` и `wallpaper-23.png`
  с редким снегом, экран блокировки `rootfs-gfx/etc/kos/kos-newyear-lock.png`.
  Функция записи sixel оставлена, но sixel-файлы больше не создаются.
- `python rust/build-newyear-art.py [output]` — сборка `kos-newyear-art` из
  `rust/kos-newyear-art/src/main.rs` под musl с динамической линковкой на
  системные `libSDL2-2.0.so.0`, `libSDL2_ttf-2.0.so.0`,
  `libSDL2_image-2.0.so.0` из `build/pkgs`. По умолчанию результат кладётся в
  `rootfs-gfx/usr/bin/kos-newyear-art`.

## Новогоднее издание kOS-newyear

`build\build-beta.ps1 -Newyear` собирает то же самое издание 0.2.0-beta, но
с включённым по умолчанию праздничным режимом:

- метка сборки — `newyear` (вместо `beta`), тег по умолчанию — `v<версия>`
  (переопределяется `-Tag`);
- перед сборкой в `rootfs-gfx/etc/kos/festive.conf` временно пишется
  `enabled=1`, после сборки (в блоке `finally`) файл удаляется из дерева;
  внутрь образа он попадает как `/etc/kos/festive.conf`;
- артефакты в `build/out`: `kOS-newyear-initramfs.cpio.gz`,
  `kOS-newyear.iso` (BIOS + UEFI), `kOS-newyear-vmlinuz`,
  `kOS-newyear.sha256`, `kOS-newyear.version`, `kOS-newyear-build.txt` и
  `SHA256SUMS` (метка `newyear`); метка тома ISO — `KOS_NEWYEAR_0_2_`
  (16 символов, обрезается из `KOS_NEWYEAR_0_2_0_BETA`);
- `build/sign-release.py` подписывает `kOS-newyear.iso`,
  `kOS-newyear-initramfs.cpio.gz`, `kOS-newyear-vmlinuz`,
  `kOS-newyear.sha256`, если они есть в `build/out`.

При загрузке такого образа `kos-festive is-on` возвращает 0 (из-за
`/etc/kos/festive.conf`), Sway запускает `kos-festive-auto` и через 2 секунды
`kos-festive boot`, применяются новогодние обои, гирлянда, пункт «Праздник»,
звёздочка в доке, экран блокировки и спрайт в `kos-welcome`. Пользователь
может выключить режим командой `kos-festive off` — тогда создаётся
`/persist/kos-festive.conf` с `enabled=0`, который перекрывает флаг сборки.
Обычная бета (`build\build-beta.ps1` без `-Newyear`) остаётся с классическим
оформлением.

## Тесты

- `tests/test_templates.py` проверяет, что установленные копии Waybar
  совпадают с шаблонами (с учётом раскрытия `@FESTIVE_GARLAND@`), что в
  шаблонах нет нераскрытых токенов и что все упомянутые в шаблонах бинарники
  существуют, включая `kos-festive` и `kos-salute`; `custom/festive-dock`
  стоит первым в `modules-right`; подписи Waybar сверяются со словарём
  `/usr/share/kos/i18n/waybar.tsv`.

Проверка вручную:

```
kos-festive status
kos-festive on && kos-festive is-on; echo $?   # 0
kos-festive off && kos-festive is-on; echo $?  # 1
kos-festive-auto --check
kos-festive-auto --fire
kos-lang get
kos-lang set en && kos-lang get               # en
kos-lang set ru && kos-lang get               # ru
apk update                                    # локальный kOS 0.2.0-r0 [/usr/share/kos/repo]
apk add --no-network kos-meta                 # установка из локального репозитория
```
