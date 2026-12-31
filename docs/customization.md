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
`/etc/kos/wallpapers/wallpaper-00.png` … `wallpaper-23.png`.

## Пиксельные обои, иконки и шрифт

Всё пиксельное оформление рисуется генераторами в `build/`.

### Обои

`build/gen_wallpaper.py` делает 24 кадра 1280x800 (по одному на каждый час)
и дневной запасной `wallpaper.png`. Картинка рисуется на холсте 320x200 и
увеличивается в 4 раза без сглаживания: небо с дизерингом, звёзды, море с
бликами, солнце с ореолом и луна с кратерами. В системе кадры лежат в
`/etc/kos/wallpapers/wallpaper-00.png` … `wallpaper-23.png` и
`/etc/kos/wallpaper.png` (в репозитории — `rootfs-gfx/etc/kos/wallpapers/`).

```
python build/gen_wallpaper.py                 # все 24 кадра + wallpaper.png
python build/gen_wallpaper.py --hour 19       # только один кадр
python build/gen_wallpaper.py --hour 19 --out build/out/test-19.png
python build/gen_wallpaper.py --config rootfs-gfx/etc/kos/theme.conf
```

Цвета неба, солнца и луны берутся из `theme.conf` (по умолчанию
`rootfs-gfx/etc/kos/theme.conf`; другой файл можно указать через
`--config`), поэтому кадры можно пересобрать под свою палитру. Уже готовые
обои от `kos daynight set ...` не перекрашиваются — для новых цветов нужно
пересобрать кадры генератором.

### Иконки

`build/gen_pixel_icons.py` рисует 21 цветную иконку 16x16 (`app`,
`calendar`, `cup`, `doom`, `file`, `file-image`, `file-text`, `files`,
`folder`, `games`, `home`, `install`, `monitor`, `music`, `power`,
`settings`, `snake`, `solitaire`, `term`, `trash`, `web`) и раскладывает её
в пяти размерах:

- 16, 24 и 32 — XPM (для Waybar) и PNG;
- 48 и 64 — PNG (для `kos-desktop`).

Готовые файлы лежат в `rootfs-gfx/usr/share/kos/icons/` (в системе —
`/usr/share/kos/icons/`), превью — `build/out/pixel-icons.png`. Чтобы
добавить иконку, допиши сетку 16x16 из символов палитры в словарь `ICONS`
(или поменяй цвета в `PALETTE`) и пересобери:

```
python build/gen_pixel_icons.py
```

Потом укажи её имя в поле `Icon=` у приложения (без расширения).

### Шрифт

`build/gen_pixel_font.py` собирает настоящий TrueType-шрифт «kOS Pixel»
(`rootfs-gfx/usr/share/fonts/kos/kos-pixel.ttf`) из пиксельных глифов 5x7
«Косынки» (`games/solitaire/src/font.rs`): латиница, кириллица, цифры и
знаки. Один пиксель глифа — 100 единиц при размере 1000, поэтому в Waybar
шрифт чёткий при `font-size: 20px` (1 пиксель = 2 px). Строчные буквы ведут
на те же глифы, что и заглавные.

```
python build/gen_pixel_font.py
```

Скрипту нужен `fontTools` (`pip install fonttools`). Шрифт используется в
CSS панелей (`font-family: "kOS Pixel", ...` в
`rootfs-gfx/etc/kos/templates/waybar/*.css`) и в `kos-desktop`. Чтобы
поменять глифы, правь `games/solitaire/src/font.rs` или сам генератор и
пересобирай шрифт.

### Панели Waybar

Шаблоны верхней панели, сайдбара и таскбара лежат в
`rootfs-gfx/etc/kos/templates/waybar/` (`config`, `style.css`, `bottom.*`,
`sidebar.*`). Цвета подставляются из палитры:

```
python build/gen_theme_assets.py
```

Это обновляет запасные файлы в `rootfs-gfx/etc/kos/waybar/`. Во время
работы `kos-daynight --render` рендерит те же шаблоны в `/run/kos/waybar/`
и вызывает `kos-shortcuts render` для нижнего таскбара.

### Рабочий стол kos-desktop

Исходник — `rust/kos-desktop/src/main.rs`, бинарник —
`rootfs-gfx/usr/bin/kos-desktop`. Он рисует обои, кружку, карточку системы,
системный монитор и ярлыки. Пересобрать:

```
python rust/build-desktop.py
```

Нужны `rustc` с целью `x86_64-unknown-linux-musl` и скачанные пакеты в
`build/pkgs` (`musl`, `sdl2-compat` или `sdl2`, `sdl2_ttf`, `sdl2_image`);
скрипт сам достаёт из них библиотеки для линковки. Готовый бинарник
кладётся в `rootfs-gfx/usr/bin/kos-desktop`. При обычной сборке образа
(`build/build-alpha.ps1`) генераторы обоев, иконок, шрифта и шаблонов Waybar
запускаются автоматически, а `kos-desktop` собирается отдельно командой
`python rust/build-desktop.py`.

## Горячие клавиши и рабочие столы

Всё в `rootfs-gfx/etc/kos/sway/config`. Основная клавиша — `Super` (Win/Cmd):

- `Super+Return` — терминал, `Super+B` — браузер, `Super+E` — файлы,
  `Super+M` — музыка, `Super+S` — монитор, `Super+G` — игры;
- `Super+Space` — меню разделов, `Super+Q` — закрыть окно;
- `Super+1..7` — рабочие столы, `Super+Shift+1..7` — перенести окно;
- `Super+ЛКМ` — перетащить окно, `Super+ПКМ` — изменить размер.

Чтобы добавить свою комбинацию, допиши строку:

```
bindsym $mod+x exec /usr/bin/моя-программа
```

## Меню, сайдбар и таскбар

- `rootfs-gfx/usr/bin/kos-menu` — меню по `Super+Space` (пункты и цифры);
- `rootfs-gfx/etc/kos/templates/waybar/sidebar.json` и `sidebar.css` — левый
  сайдбар (Дом, Терминал, Файлы, Браузер, Настройки, Корзина; «Косынка» и
  Doom появляются, когда включены пасхалки). Он всегда на экране и не
  закрепляется;
- `rootfs-gfx/etc/kos/templates/waybar/config` и `style.css` — верхняя
  панель (меню, терминал, IP, звук, часы, выход);
- `rootfs-gfx/etc/kos/templates/waybar/bottom.json` и `bottom.css` —
  шаблон нижнего таскбара. Сам `bottom.json` в `/run/kos/waybar/` собирает
  `kos-shortcuts render` из `/persist/kos-shortcuts.conf`, поэтому ярлыки
  таскбара лучше менять командой `kos shortcut`, а не руками.

Пункт меню — это строка `item "иконка" "Название" "цифра"` и строка в
`case` с командой. Пункт сайдбара — объект в `sidebar.json` с полями
`format` и `on-click`; иконка задаётся в `sidebar.css` через
`background-image` из `/usr/share/kos/icons/24/`.

## Ярлыки рабочего стола и таскбара

Ярлыки устроены как в Windows: приложения описаны в реестре, а что где
закреплено — в отдельном конфиге. По умолчанию и на рабочем столе, и в
нижнем таскбаре закреплены четыре ярлыка: Терминал, Файлы, Браузер,
Настройки.

### Как закрепить и открепить

Команды `kos shortcut ...` (то же самое делает `kos-shortcuts ...`):

```
kos shortcut list                          # приложения: id|имя|иконка|таскбар|стол
kos shortcut get taskbar                   # что закреплено на таскбаре
kos shortcut get desktop                   # что закреплено на рабочем столе
kos shortcut add taskbar term              # закрепить программу по id
kos shortcut add desktop files             # ещё одну программу
kos shortcut add taskbar /root/Documents   # закрепить папку
kos shortcut add desktop /root/readme.txt  # закрепить файл
kos shortcut remove taskbar term           # открепить
kos shortcut toggle desktop app:web        # переключить (есть — убрать, нет — добавить)
kos shortcut reset                         # вернуть набор по умолчанию
```

Вместо id можно писать `app:<id>`, а путь — сразу `dir:/путь` или
`file:/путь`; обычный путь существующей папки или файла тоже понимается.
У `kos-shortcuts` есть ещё служебные команды: `render [каталог]` (пересобрать
`bottom.json` и `bottom.css` и перезагрузить Waybar), `icon <элемент>` и
`name <элемент>` (имя иконки и подпись элемента).

То же самое можно делать без терминала: в `kos-settings` открой раздел
`[8] ярлыки (таскбар и рабочий стол)` — там включаются и выключаются
программы, добавляется папка или файл по пути и сбрасывается набор.

На рабочем столе ярлыки ещё и управляются мышью: перетаскивание меняет
позицию, двойной клик открывает, правая кнопка по ярлыку показывает меню
«Открыть» / «Убрать с рабочего стола», а правая кнопка на пустом месте —
«Добавить на стол» (список программ из реестра) и «Сбросить ярлыки».
`Enter` на выбранном ярлыке открывает его, `Esc` закрывает меню.

### Где что хранится

- `/persist/kos-shortcuts.conf` — что закреплено на таскбаре и столе
  (если `/persist` не смонтирован — `/run/kos/kos-shortcuts.conf`):

  ```
  taskbar=app:term,app:files,app:web,app:settings
  desktop=app:term,dir:/root/Documents,file:/root/readme.txt
  ```

  Элемент — `app:<id>` (программа из реестра), `dir:<путь>` (папка) или
  `file:<путь>` (файл). Строки `taskbar=` и `desktop=` можно править руками;
  после правки выполни `kos-shortcuts render`, чтобы пересобрать таскбар, а
  `kos-desktop` подхватит изменения сам в течение секунды.
- `/persist/kos-desktop.conf` — позиции ярлыков рабочего стола (если
  `/persist` нет — `/run/kos/kos-desktop.conf`). Формат — `ключ=x,y`,
  например `app:term=184,64`. Файл перезаписывается после каждого
  перетаскивания; чтобы вернуть ярлыки на места по умолчанию, удали этот
  файл (или поправь координаты вручную).
- Запускают ярлыки `kos-launch <id>` (программа из реестра: переключает
  `Workspace`, проверяет `Requires` и запускает `Exec`) и `kos-open <путь>`
  (папка — в `kos-files`, текстовый файл — в `less`, картинка — в
  `kos-files` в её папке).

### Как добавить своё приложение

Положи файл `/usr/share/kos/apps/<id>.desktop` (в репозитории —
`rootfs-gfx/usr/share/kos/apps/<id>.desktop`). `<id>` — только латинские
буквы, цифры, `_` и `-` (например, `myapp`). Внутри — обычный
`[Desktop Entry]`:

```
[Desktop Entry]
Name=Моя программа
Exec=/usr/bin/my-app
Icon=app
Category=Система
Workspace=6:sys
```

Поля:

- `Name` — подпись на ярлыке и в списке;
- `Exec` — команда запуска (запускается в фоне через `sh -c`);
- `Icon` — имя пиксельной иконки из `/usr/share/kos/icons` без расширения
  (`term`, `folder`, `file-text`…); если такой иконки нет, берётся `app`;
- `Category` — категория (например, `Система`, `Игры`, `Интернет`);
  хранится в реестре, на показ ярлыков сейчас не влияет;
- `Workspace` — необязательный рабочий стол Sway, на который переключиться
  перед запуском (например, `2:term` или `6:sys`);
- `Hidden=true` — скрыть приложение из списков (так скрыты `games` и
  `snake`);
- `Requires=solitaire` или `Requires=doom` — показывать и запускать только
  когда включена соответствующая пасхалка.

После этого приложение появится в `kos shortcut list`, и его можно закрепить:

```
kos shortcut add taskbar myapp
kos shortcut add desktop myapp
```

Исходники и бинарники приложения тоже нужно положить в образ
(`rootfs-gfx/usr/bin/my-app` должен быть исполняемым), затем пересобрать
`initramfs` через `build/build-alpha.ps1`.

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

## Браузер kOSb

Своя стартовая страница, история, закладки, вертикальные вкладки и
настройки — в `kosb/`. Настройки открываются по клавише `,` в браузере:
поисковик по умолчанию, блокировка рекламы и трекеров, тёмная тема для
сайтов, читалка, размер шрифта, свои правила блокировки. В разделе
«Приватность» включаются HTTPS-only, DNS-over-HTTPS (в kOS настройки DoH
лежат в `/etc/kosb/doh.conf`), блокировка сторонних cookie, защита от
фингерпринтинга, запрет Referer и очистка данных при выходе. Подробности и
честные ограничения — в `kosb/README.md`.

## Установка на диск и независимая загрузка

```
kos install
```

Или в настройках (`kos-settings`) выбери пункт `[7] установить kOS на диск`.
Установщик покажет диски, спросит подтверждение, разметит диск (FAT32),
скопирует ядро и систему, поставит загрузчик (BIOS и UEFI) и перенесёт
настройки из `/persist`. Можно сразу указать диск: `kos install --disk /dev/vda`.

После установки система грузится сама: на разделе `KOSBOOT` лежат syslinux,
ядро `/boot/vmlinuz` и `/boot/initrd.gz`, а на `KOSDATA` — `/persist`.
Хост, ISO и интернет для загрузки не нужны. Рабочий стол и все новые файлы
графического слоя (`kos-desktop`, `kos-settings`, `kos-cal-pixel`,
`kos-menu`, `kos-launch`, `kos-open`, `kos-shortcuts`, иконки, шрифт и обои)
уже внутри initramfs, поэтому установщик копирует их вместе с системой.
В меню загрузчика можно выбрать `kos` (графика), `tui` (текст) или
`minimal` (консоль).

Бету собирает `build/build-beta.ps1` (тот же конвейер, что и alpha, версия
берётся из `VERSION` — `0.2.0-beta`): в `build/out` появятся
`kOS-beta-initramfs.cpio.gz`, `kOS-beta.iso`, `kOS-beta-vmlinuz`,
`kOS-beta.sha256`, `kOS-beta.version`, `kOS-beta-build.txt` и `SHA256SUMS`.
Установщик понимает и alpha-, и beta-initramfs; версия видна в `kos info`.

## Своё ядро

В папке `kernel/` — отдельное экспериментальное ядро на Rust: свой shell
(136 команд), файловая система в памяти, планировщик, сеть (ping), процессы
(`fork`, `exec`, `waitpid`) и сигналы (`SIGINT`, `SIGTERM`, `SIGKILL`,
`Ctrl+C`, команды `wait` и `kill`). Собрать и запустить:

```
cd kernel
.\build.ps1
.\run.ps1
```

Оно не связано с Linux-альфой и живёт своей жизнью — это площадка для
экспериментов.
