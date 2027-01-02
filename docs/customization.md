# Как настроить kOS под себя

kOS устроен так, чтобы его можно было менять без пересборки: почти всё —
это обычные текстовые файлы и скрипты с понятными названиями. Ниже — что где
лежит и как это поменять.

## Первый запуск

При первом входе в графическую сессию Sway через 4 секунды запускает
`/usr/bin/kos-welcome --if-needed`: если флага «больше не показывать» ещё
нет, открывается окно приветствия `kos-welcome` (TUI в плавающем окне foot
1084x648, `app_id kos-welcome`). В меню:

- язык интерфейса (русский/английский) — `kos-lang`;
- время и часовой пояс — `kos-daynight timezone` (пояс применяется ко всей
  системе через `/etc/localtime` и `/etc/timezone`; `kos-welcome` показывает
  выбранный пояс и проверяет имя зоны по `/usr/share/zoneinfo`);
- доступность: крупный шрифт, высокий контраст, уменьшение анимаций,
  проверка озвучки — `kos-accessibility`;
- блокировка экрана: задать/сменить/удалить пароль и заблокировать сейчас —
  `kos-screenlock`;
- тема «день/ночь», праздничный режим, салют 1 января, магазин,
  обновления, бэкапы, безопасность, настройки и документация.

Флаг `/persist/kos-welcome.done` ставит `kos-welcome --dismiss` (пункт
«Больше не показывать при входе»); без смонтированного `/persist` флаг
живёт до перезагрузки в `/run/kos/kos-welcome.done`. Снять флаг —
`kos-welcome --reset`, открыть приветствие вручную — `kos-welcome` (или
ярлык «Знакомство»), сводка — `kos-welcome --status`. Автозапуск подключён
в `rootfs-gfx/etc/kos/sway/config` строкой
`exec --no-startup-id sh -c 'sleep 4; /usr/bin/kos-welcome --if-needed'`.
Подписи — из `/usr/share/kos/i18n/welcome.tsv`.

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

Часовой пояс применяется и к системе: `kos-daynight` обновляет
`/etc/localtime` и `/etc/timezone` (при недоступном `/etc` —
`/run/kos/localtime`, `/run/kos/timezone.env` и `/run/kos/tz.env` для
shell), поэтому `date`, терминал, часы Waybar и виджеты показывают одно
местное время. Часы перезапускаются сразу сигналом Waybar `SIGRTMIN+8`.

Днём система тёплая, кофейная; вечером солнце опускается к горизонту и
палитра плавно уходит в холодную; ночью — лунные пастельно-голубые тона с
тёплым акцентом. Переходы растянуты, чтобы смена не была резкой: закат
идёт с 16:00 до 22:00, рассвет — с 04:30 до 07:00. Обои для каждого часа
лежат в `/etc/kos/wallpapers/wallpaper-00.png` … `wallpaper-23.png` (24
статичных кадра — запасной фон для `wbg` и превью), а плавную анимацию
рисует `kos-wallpaperd` (см. «Обои и день/ночь»). Фон, волны и виньетка
обоев плавные, а солнце, луна и свечение вокруг них — пиксельные, в стиле
пиксельной версии.

## Обои и день/ночь

- `kos-daynight` (демон из Sway) раз в 20 секунд считает фазу по местному
  времени и плавно интерполирует палитру между дневной и ночной. Он пишет
  `/run/kos/theme.env`, цвета Sway `/run/kos/sway-colors.conf`, CSS Waybar
  `/run/kos/waybar/`, конфиги foot `/run/kos/foot/` и
  `/run/kos/wallpaper.state`; Waybar, Sway и foot перезагружаются только
  когда реально изменился хотя бы один hex-цвет.
- `kos-wallpaperd` — демон анимированных обоев: рисует на Wayland
  layer-shell (слой bottom) с частотой 2 кадра в секунду (интервал 0.5 с)
  поверх статичной подложки `wbg`. Небо — линейный crossfade
  `anim/day.png` → `anim/night.png` по той же кривой, что у темы; солнце
  медленно опускается и в той же точке превращается в луну (утром
  обратно); 16 фаз бликов `anim/shimmer-00.png` … `shimmer-15.png`
  замыкаются в бесшовный цикл 60 секунд. Состояние — в
  `/run/kos/wallpaper.state` (его пишет `kos-daynight`), pid —
  `/run/kos/kos-wallpaperd.pid`, лог — `/run/kos/kos-wallpaperd.log`.
- 24 статичных кадра `/etc/kos/wallpapers/wallpaper-00.png` …
  `wallpaper-23.png` и дневной `wallpaper.png` остаются запасным фоном для
  `wbg` и для превью. Если нет python3, libcairo, libwayland-client или
  layer-shell, `kos-wallpaperd` выходит, а `wbg` показывает статичный кадр.
  При `reduce_motion=on` (`kos-accessibility reduce-motion on`) анимация
  замирает на статичном кадре.
- Праздничные обои `kos-newyear-*.png` статичны: `kos-daynight` пишет
  `anim=0` в `/run/kos/wallpaper.state`, поэтому `kos-wallpaperd` показывает
  их без анимации.
- Команды: `kos-wallpaperd --status`, `--stop`, `--selftest`, `--once`,
  `--dump FILE [--hour 0..23]`; `kos daynight ...` — режим, часовой пояс и
  цвета (см. «Тема и цвета»).

## Пересборка обоев, панелей и шрифта

Графический слой — тёплое кофейное оформление: плавные обои с пиксельными
солнцем, луной и свечением, панели Waybar со шрифтом CaskaydiaCove NF
(Nerd Font) и виджеты в окнах foot.

### Генератор обоев

`build/gen_wallpaper.py` делает 24 статичных кадра 1920x1080 (по одному на
каждый час), дневной запасной `wallpaper.png` (кадр на 12:00) и ассеты
анимации в `/etc/kos/wallpapers/anim/`: `day.png` и `night.png` (чистый день
и чистая ночь без светила для crossfade), `shimmer-00.png` …
`shimmer-15.png` (блики на гребнях волн, цикл 60 секунд) и `anim.json`
(кривые `night`, `lum_y`, `sun_a`, `moon_a` с шагом 5 минут). Фон —
плавный вертикальный градиент, в нижней трети тонкие контурные волны, утром
и днём над ними поднимается пиксельное солнце с пиксельным свечением,
вечером оно опускается к горизонту и в той же точке превращается в
пиксельную луну; по краям виньетка. Пиксельные светило и свечение — деталь
в стиле пиксельной версии, без размытия; остальной кадр остаётся плавным. В
системе кадры лежат в `/etc/kos/wallpapers/wallpaper-00.png` …
`wallpaper-23.png`, анимация — в `/etc/kos/wallpapers/anim/`,
`/etc/kos/wallpaper.png` (в репозитории — `rootfs-gfx/etc/kos/wallpapers/`).
Новогодние обои `kos-newyear-day.png` и `kos-newyear-night.png` (с ёлкой и
редким снегом) рисует `build/gen_newyear.py`; они включаются режимом
`kos-festive on` (см. [newyear.md](newyear.md)).

```
python build/gen_wallpaper.py                 # 24 кадра + анимация + wallpaper.png
python build/gen_wallpaper.py --hour 19       # только один кадр
python build/gen_wallpaper.py --hour 19 --out build/out/test-19.png
python build/gen_wallpaper.py --config rootfs-gfx/etc/kos/theme.conf
```

Цвета неба, волн, солнца и луны берутся из `theme.conf` (по умолчанию
`rootfs-gfx/etc/kos/theme.conf`; другой файл можно указать через
`--config`), поэтому кадры и ассеты анимации можно пересобрать под свою
палитру. Уже готовые кадры и `anim/` от `kos daynight set ...` не
перекрашиваются — для новых цветов нужно пересобрать их генератором.

### Панели Waybar

Верхняя панель, левый сайдбар и нижний док — три окна Waybar. Шаблоны лежат
в `rootfs-gfx/etc/kos/templates/waybar/`:

- `config` и `style.css` — верхняя панель (высота 32 px): `kOS`, кнопка
  терминала `>_`, IP-адрес, звук, часы с текущей раскладкой (`… · RU/EN`) и
  выход; в новогоднем режиме под панелью появляется гирлянда
  (`@FESTIVE_GARLAND@` → `garland.png`);
- `sidebar.json` и `sidebar.css` — левый сайдбар (ширина 150 px), лаунчер
  окон на текущем столе (`kos-sidebar`): Дом (возврат на `1:home`),
  Терминал, Файлы, Браузер, Настройки, Корзина, а также «Косынка» и Doom,
  когда включены пасхалки, и «Праздник» в новогоднем режиме
  (`custom/festive-side`, первым модулем);
- `bottom.json` и `bottom.css` — нижний док (высота 60 px): Терминал, Файлы,
  Браузер, Настройки, Выход и карточка «kOS · Всё ещё кипяток»; в
  новогоднем режиме первым идёт `custom/festive-dock` (звёздочка).

В шаблонах вместо цветов стоят токены `@BG@`, `@PANEL@`, `@ACCENT@` и другие,
а вместо подписей — `@T_HOME@`, `@T_TERM@`, `@T_FILES@` и т. д. Во время
работы `kos-daynight --render` подставляет палитру текущей фазы и строки из
`/usr/share/kos/i18n/waybar.tsv` в `/run/kos/waybar/`. Статические копии для
запасного варианта в `rootfs-gfx/etc/kos/waybar/` обновляет:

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
  карточка перерисовывается при изменении размера окна;
- `kos-sys` — системный монитор справа снизу: CPU, память, swap и таблица
  процессов (`panel.ini`).

`kos-fetch` и `kos-sys` используют штатную шапку Sway с рабочими кнопками
свернуть/развернуть/закрыть (имя окна задаётся через OSC 0), а не рисуют
собственную полосу заголовка. Пока на `1:home` открыто обычное окно
приложения, `kos-window` убирает виджеты и полосу ярлыков `kos-desktop` на
скрытый стол `9:home-widgets` и возвращает их, когда окон нет; меню,
шпаргалка, питание, игры, календарь и салют их не скрывают. В этом случае
`kos-arrange-once` не перекладывает скрытые виджеты.

Правила Sway привязаны к точным `app_id` (`^kos-...$`), `kos-arrange-once`
сначала меняет размер, затем позицию и повторяет раскладку через 0.2 с;
`kos-window` возвращает floating-геометрию после разворачивания с
повторными попытками, а `kos-daynight` восстанавливает плавающие окна после
перерисовки темы или доступности. `kos-term` задаёт заголовки окон
(`kOS — терминал`, `kOS — калькулятор`, `kOS — настройки`, `kOS — система`),
часы Waybar обновляются раз в секунду.

Цвета виджеты берут из `/run/kos/theme.env`; `kos-fetch` читает его при
старте, поэтому `kos-daynight` перезапускает его при смене темы. Позиции окон
задаёт `kos-arrange-once` (его несколько раз вызывает `kos-arrange`): сайдбар
слева, чашка в центре, fetch и sys — в правой колонке. Если поменять размеры
окон или добавить свой виджет, поправь координаты в
`rootfs-gfx/usr/bin/kos-arrange-once`.

## Бренд и ASCII-чашка

Главный маскот ОС — каноническая ASCII-чашка «Cup of coffee»
(`/etc/kos/ascii/cup-big.txt` и `cup-mini.txt`): она используется в
`kos-dash`, `kos-fetch`, загрузочной анимации `kos-boot`, приветствии
интерактивного терминала (`/etc/kos/shrc`), `kos-welcome`, TUI-экране
блокировки `kos-lock`, «О системе» (`kos-sysinfo`) и `kos-games`/`kos-menu`.
Пиксельная «Кружка >_» — маркетинговый логотип: в системе она появляется в
лок-апе `kos-brand lockup` (ASCII-чашка + кружка рядом) в `kos-welcome`,
`kos-lock` и `kos-sysinfo`, а также в `/usr/share/kos/brand/`
(`kos-mug-*.png`, `kos-mug.svg`, `kos-mug.xpm`, `kos-mug.ans`).

Команды `kos-brand`: `cup`, `cup-mini`, `mug [BG]`, `lockup [BG]`, `paths`,
`check`. В PNG/SVG логотипа вырезы `>_` и ручки прозрачные (`alpha=0`);
фавикон и иконки — кружка на тёмной скруглённой плитке `#1A120C`. На сайте
в шапке, футере и админке выводится пиксельная надпись kOS
(`website/public/assets/kos-mark.png`, 31×15, масштаб 2× без растягивания),
есть секция «Бренд» на `/about` и Open Graph-обложка. Полный бренд-пак для
GitHub и печати лежит в `assets/brand/`, его README —
`assets/brand/README.md`.

## Горячие клавиши и рабочие столы

Всё в `rootfs-gfx/etc/kos/sway/config` и `rootfs-gfx/etc/kos/sway/lock.conf`.
Основная клавиша — `Super` (Win/Cmd).

Окна Sway 1.12 рисуют серверные шапки (titlebar): окно тащится за шапку и
`Super+ЛКМ` из любой точки (`floating_modifier` + `tiling_drag`), `Super+ПКМ`
меняет размер. `kos-window daemon` рисует в правом краю шапки активного окна
кнопки свернуть/развернуть/закрыть и трей свёрнутых окон (чипы над доком,
клик возвращает окно). `Super+Z` возвращает последнее свёрнутое окно,
`Super+Shift+Z` сворачивает активное в scratchpad.

- `Super+Return` — терминал, `Super+B` — браузер, `Super+E` — файлы
  (`kos-files-gui`), `Super+M` — музыка, `Super+S` — монитор, `Super+G` —
  игры;
- `Super+Space` — переключить раскладку EN/RU (`kos-layout-toggle`; Caps Lock
  тоже переключает, см. «Раскладка и язык»);
- `Super+Shift+M` — меню разделов (`e`/`Tab` — вторая страница, `1`..`9`,
  `0` — выход/назад, `q` — закрыть), `Super+Q` — закрыть окно,
  `Super+D` — вернуться на рабочий стол (`1:home`);
- `Super+Z` — вернуть следующее свёрнутое окно (`kos-window restore-next`),
  `Super+Shift+Z` — свернуть активное окно (`kos-window minimize`);
- `Super+F` — полноэкранный режим, `Super+Shift+Q` — выйти из графического
  рабочего стола (подтверждение `swaynag`), `Super+Shift+Space` — переключить
  плавающее окно (`floating toggle`);
- `Super+1..7` — рабочие столы, `Super+Shift+1..7` — перенести окно;
- `Super+Tab` / `Alt+Tab` — следующее окно, `Super+Shift+Tab` /
  `Alt+Shift+Tab` — предыдущее;
- `Super+H/J/K` (и `Super+Right`) — фокус на окно, `Super+Shift+H/J/K/L` —
  перенести окно;
- `Super+V` / `Super+Shift+V` — разделить окно вертикально / горизонтально,
  `Super+Shift+E` — переключить разделение, `Super+Shift+T/S/D` — раскладка
  (вкладки / стопка / обычная);
- `Super+Ctrl+T` — закрепить окно поверх всех, `Super+R` / `Super+Shift+C` —
  перечитать настройки Sway, `Super+Shift+I` — отладочное дерево окон;
- `Super+ЛКМ` — перетащить окно (в том числе тайловое; окно также тащится за
  шапку), `Super+ПКМ` — изменить размер;
- `Super+L` — заблокировать экран (swaylock + PAM, пароль из
  `kos-screenlock set-password`); старая привязка `Super+L` (фокус вправо)
  переопределена в `lock.conf`, поэтому фокус вправо — `Super+Right` или
  `Super+H/J/K/→`;
- `Super+F1` — шпаргалка по горячим клавишам (`kos-keys`, переведена на ru/en);
- `Super+Shift+P` — меню питания (`kos-power`: блокировка, выход, перезагрузка, выключение);
- `XF86AudioRaiseVolume` / `XF86AudioLowerVolume` / `XF86AudioMute` — громкость
  через `amixer` (если звук есть).

Чтобы добавить свою комбинацию, допиши строку:

```
bindsym $mod+x exec /usr/bin/моя-программа
```

## Новогодний режим

Праздничное оформление включается командой `kos-festive on` и выключается
`kos-festive off` (ещё есть `toggle`, `status`, `is-on`, `boot`,
`render-wallpaper`). Состояние — `/persist/kos-festive.conf` (`enabled=1`),
без `/persist` — `/run/kos/kos-festive.conf`; флаг `/persist/kos-festive`
(просто файл) и `/etc/kos/festive.conf` с `enabled=1` (новогоднее издание
`kOS-newyear`) тоже считаются включением.

Что меняется: обои `kos-newyear-day.png` / `kos-newyear-night.png` (по
времени суток, с ёлкой и редким снегом), гирлянда в верхней панели, пункт
«Праздник» в сайдбаре, звёздочка в доке, экран блокировки
`kos-newyear-lock.png`, спрайт в `kos-welcome` и заголовок «С Новым годом.».
`kos-dash` в этом режиме не запускается — ёлка впечатана в обои
(`kos-festive render-wallpaper` пересобирает их под текущее разрешение).
Салют 1 января запускает `kos-festive-auto` только в окне 00:00–00:02 по
местному времени (TZ из темы или системы через `kos-newyear-lib`); салют сам
закрывается в 00:02, год пишется в `/persist/kos-festive-salute.done`, и
повторно в том же году он не запускается. При входе в 00:02 и позже или
днём 1 января салют не появляется. Проверка — `kos-festive-auto --check` и
`--window`; вручную — `kos-salute` (до `q`/`Esc`) или
`kos-festive-auto --fire`.

Свои спрайты лежат в `rootfs-gfx/usr/share/kos/festive/` (`dash-newyear.png`
360×200, `welcome-newyear.png` 320×240, `garland.png` 168×8,
`salute/salute-00.png` … `salute-11.png` 740×550), исходники —
`rust/kos-newyear-art/`, генератор — `build/gen_newyear.py`. Подробности — в
[docs/newyear.md](newyear.md).

## Раскладка и язык

### Раскладка клавиатуры

- В Sway включены раскладки `us,ru` (`input type:keyboard xkb_layout us,ru`
  в `/etc/kos/sway/config`). `Super+Space` (`kos-layout-toggle`) и Caps Lock
  (`xkb_options grp:caps_toggle`) переключают EN/RU.
- В часах верхней панели (`kos-clock`) показывается текущая раскладка:
  «Вт, 6 мая 16:42 · RU». `kos-layout-watch` следит за сменой раскладки
  через Sway IPC (в том числе по Caps Lock) и посылает Waybar
  `SIGRTMIN+8`, поэтому подпись обновляется сразу.
- Настройки — `/etc/kos/layout.conf`: `layouts=us,ru`, `labels=EN,RU`,
  `waybar_signal=8`, `state_file=layout`. Запасной state-файл —
  `/run/kos/layout` (его пишут `kos-layout-toggle` и `kos-layout-watch`).
- Команды: `kos-layout-toggle` (переключить раскладку), `kos-layout-get`
  (`--index`, `--count`, `--name`, `--code`, по умолчанию — подпись EN/RU).

### Язык интерфейса

- `kos-lang get | set ru|en | toggle | list | conf` — текущий язык и
  переключение. По умолчанию `ru`; язык хранится в `/persist/kos-lang.conf`
  (`KOS_LANG=ru` или `en`), без `/persist` — в `/run/kos/kos-lang.conf`.
- Переключить язык можно в `kos-settings` (пункт `[l]` «Язык интерфейса»), в
  `kos-welcome` (пункт «Язык интерфейса») и командой `kos-lang set en`.
  `kos-lang set` сразу применяет язык: вызывает `kos-daynight apply`, если
  есть Wayland-сессия (панели Waybar перерисовываются с новыми подписями).
- Словари — `/usr/share/kos/i18n/*.tsv`, колонки `ключ<TAB>ru<TAB>en`;
  `common.tsv` подключается всегда, остальные домены — по `KOS_I18N_DOMAIN`:
  `menu`, `welcome`, `keys`, `power`, `store`, `settings`, `security`,
  `waybar`, `lock`, `games`, `dash`.
- Скрипты подключают `/usr/bin/kos-lang-env` (экспортирует `KOS_LANG`,
  определяет `t <ключ>` и `tf <ключ> [аргументы]`). Чтобы добавить строку,
  допишите `ключ<TAB>русский<TAB>English` в нужный `.tsv`; пустая колонка
  `en` оставит русский вариант. Пример:

```sh
KOS_I18N_DOMAIN=menu
. /usr/bin/kos-lang-env
printf '%s\n' "$(t title_menu)"
```

## Меню, сайдбар и док

- `rootfs-gfx/usr/bin/kos-menu` — меню по `Super+Shift+M`: плавающее окно foot
  (`app_id kos-menu`), иконки Nerd Font, пункты `1`..`9`, `0` — выход
  (на второй странице — «Назад»), `e`/`Tab` — вторая страница, `q` —
  закрыть. Второе меню открывает магазин, безопасность, анонимность,
  пентест, обновления, заметки, калькулятор, приветствие и бэкапы. Подписи
  берутся из `/usr/share/kos/i18n/menu.tsv` (`kos-lang`). Открывает и
  закрывает меню `kos-menu-toggle`. `Super+Space` меню больше не открывает —
  это переключение раскладки.
- `rootfs-gfx/etc/kos/templates/waybar/sidebar.json` и `sidebar.css` — левый
  сайдбар (ширина 150 px) — лаунчер окон на текущем рабочем столе, а не
  переключатель воркспейсов: Дом (возврат на `1:home`), Терминал, Файлы,
  Браузер, Настройки, Корзина; «Косынка» и Doom появляются, когда включены
  пасхалки; «Праздник» — в новогоднем режиме, модуль `custom/festive-side`
  (первым). Клики вызывают `kos-sidebar term|files|web|settings|solitaire|
  trash|doom` (и `swaymsg workspace "1:home"` для Дома): если окно
  приложения уже открыто на другом столе, оно переносится на текущий,
  свёрнутое — возвращается из scratchpad, иначе приложение запускается.
  Сайдбар всегда на экране и не закрепляется.
- `rootfs-gfx/usr/bin/kos-sidebar` — логика лаунчера: `home` возвращает на
  `1:home` (или фокусирует `kos-dash`/`kos-desktop`, если уже там), `trash`
  создаёт при необходимости и открывает `kos-files-gui --path /persist/.Trash`
  (или `/run/kos/.Trash`), остальные команды поднимают/переносят/возвращают
  окно приложения либо запускают его.
- `rootfs-gfx/usr/bin/kos-window` — кнопки окон, трей свёрнутых и скрытие
  виджетов: демон `kos-window daemon` рисует на layer-shell в правом краю
  шапки активного окна кнопки «свернуть» (`[—]`), «развернуть» (`[□]`) и
  «закрыть» (`[×]`), а свёрнутые в scratchpad окна показывает чипами в трее
  над доком (клик — вернуть). Пока на `1:home` открыто обычное окно
  приложения, демон убирает ярлыки и виджеты `1:home` на скрытый стол
  `9:home-widgets` и возвращает их обратно, когда окон нет. После
  разворачивания демон возвращает floating-геометрию окна с повторными
  попытками. Команды: `restore-next`, `restore <id>`, `minimize [id]`,
  `maximize [id]`, `close [id]`, `status`, `list`, `reload`, `ping`; сокет —
  `/run/kos/kos-window.sock`, лог — `/run/kos/kos-window.log`, цвета — из
  `/run/kos/theme.env`. Цвета и геометрия шапок — из `rootfs-gfx/etc/kos/sway/config`
  (`titlebar_padding`, `titlebar_border_thickness`, `default_border normal`).
- `rootfs-gfx/etc/kos/templates/waybar/config` и `style.css` — верхняя
  панель (меню, терминал, IP, звук, часы с текущей раскладкой `… · RU/EN`,
  выход; в новогоднем режиме — гирлянда под панелью).
- `rootfs-gfx/etc/kos/templates/waybar/bottom.json` и `bottom.css` — нижний
  док и карточка «kOS · Всё ещё кипяток»; в новогоднем режиме первым идёт
  `custom/festive-dock` (звёздочка).

Пункт меню — это строка `item "иконка" "Название" "цифра"` и строка в
`case` с командой; иконка берётся из `/usr/bin/kos-icons`. Пункт сайдбара —
объект в `sidebar.json` с полями `format` и `on-click`. Шаблоны Waybar и
их установленные копии в `rootfs-gfx/etc/kos/waybar/` должны совпадать
(это проверяет `tests/test_templates.py`).

## Настройки и календарь

- `rootfs-gfx/usr/bin/kos-settings` — текстовые настройки (TUI в терминале):
  тема и день/ночь, экран и доступность, звук, сеть, пользователи,
  приложения, обновления, безопасность, пресеты, система, нижняя полоса,
  установка kOS на диск, язык интерфейса (`[l]`) и секретный раздел.
  Открываются из меню (пункт 8), из сайдбара и дока (кнопка «Настройки») или
  командой `kos-settings`; `kos-settings --theme` (и `kos-theme`) сразу
  открывает раздел темы, `kos-settings --status` печатает краткую сводку.
  Подписи — из `/usr/share/kos/i18n/settings.tsv`.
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
  `kos-launch` запускает приложение на текущем рабочем столе и не
  переключает воркспейс из поля `Workspace` (старое поведение —
  `kos-launch --workspace <id>` или `KOS_LAUNCH_WORKSPACE=1`).
  `kos-shortcuts render` собирает нижний таскбар `bottom.json`/`bottom.css`
  по конфигу, если нужен динамический док вместо фиксированного шаблона.
- **Файловый менеджер `kos-files-gui`.** Запускается по `Super+E` и из
  меню; обычное окно 960x600 с серверной шапкой Sway и кнопками
  свернуть/развернуть/закрыть (`border normal 1`, `SDL_WINDOW_RESIZABLE`),
  раскладка подстраивается под размер окна (при ширине < 760 px кнопки
  компактные). Слева места (Дом, `/persist`, `/disk`, `/run/kos`,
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

kOSb — браузер kOS на базе Chromium: отдельного движка нет, рендеринг и сеть —
Chromium; kOSb добавляет лаунчер, приватные флаги, политики Chromium и
локальную стартовую страницу. Стартовая страница лежит в
`rootfs-gfx/usr/share/kosb/` (`start.html`, `start.css`, `start.js`,
`logo.png` — канонический пиксельный спрайт «Кружка >_») и открывается как
`file:///usr/share/kosb/start.html`; копии для Windows — в `kosb/`. На
стартовой: поиск (DuckDuckGo, Google, Яндекс, Brave, Википедия) с переходом
по адресу/домену и быстрые ссылки (до 16, в `localStorage`). История и
закладки — штатные страницы Chromium (`Ctrl+H`, `Ctrl+Shift+O`). Приватность —
штатными средствами Chromium: флаги запуска в `kos-browser` и `kOSb.ps1`
(без синхронизации, фоновой сети, телеметрии, crash-дампов, сетевых
предсказаний; WebRTC только через прокси; DoH) и политики
`rootfs-gfx/etc/chromium/policies/managed/kosb.json` (HTTPS-only, блокировка
сторонних cookie, запрет геолокации/уведомлений/камеры/микрофона,
Privacy Sandbox off, DuckDuckGo по умолчанию, домашняя/новая вкладка —
локальная стартовая страница). Своих списков блокировки рекламы, подмены
отпечатка и т. п. нет. Подробности и честные ограничения — в `kosb/README.md`.

Профиль браузера выбирается по файловой системе: Chromium создаёт в профиле
симлинки `SingletonLock`/`SingletonSocket`, а на FAT32/exFAT они не работают
(браузер падал с «Failed to create a ProcessSingleton»). Поэтому
`kos-browser` проверяет поддержку симлинков (`ln -s`) и выбирает:
`/persist/kosb-profile` (если `/persist` смонтирован и это не FAT32), иначе
`/run/kos/kosb-profile` (основной путь на live-USB с FAT32), затем
`/root/.config/kosb`, затем `/tmp/kosb-profile`. Права — `700`, `Preferences`
— `600`; старый `/root/.config/kosb` при первом запуске переносится в
выбранный профиль (best-effort). Загрузки — `/persist/Downloads` (для
настоящего KOSDATA или ФС с симлинками) либо `/run/kos/Downloads`. Лог
запуска и всех попыток — `/run/kos/browser.log` (fallback
`/tmp/kos-browser.log`). Если запуск с полным набором приватных флагов не
дал окна, скрипт автоматически пробует минимальный набор Wayland-флагов,
X11 (при наличии `$DISPLAY`) и в последнюю очередь чистый профиль
`/run/kos/kosb-profile`. Политики Chromium лежат в
`rootfs-gfx/etc/chromium/policies/managed/kosb.json` (без входа в аккаунт и
телеметрии, HTTPS-only, блокировка сторонних cookie и опасных разрешений,
DuckDuckGo по умолчанию, локальная стартовая страница, каталог загрузок и
т. д.), ассоциации браузера по умолчанию для `http`, `https`, `text/html` и
PDF — в `rootfs-gfx/etc/xdg/mimeapps.list` (`kosb.desktop`). Настройки DoH —
в `/etc/kosb/doh.conf` (если файл создан), параметрах `kos-browser` или по
умолчанию `secure` + Cloudflare.

## Магазин, обновления и резервные копии

- **Магазин приложений** — `kos-store`: TUI-каталог пакетов по разделам
  (Браузеры, Игры, Утилиты, Сеть, Разработка, Мультимедиа), установка и
  удаление через `apk`. Неинтерактивно: `kos-store --list`, `--search`,
  `--install <пакет> --yes`, `--remove`, `--update`, `--status`. Обёртка над
  `apk` для терминала — `kos-pkg` (`search`, `info`, `install`, `remove`,
  `update`, `upgrade`, `list`, `clean`). Пакеты ставятся в образ: в
  live-режиме изменения живут до перезагрузки.
- **Свой APK-репозиторий** лежит в `/usr/share/kos/repo/x86_64`
  (`kos-tools`, `kos-games`, `kos-docs`, `kos-meta` версии `0.2.0-r0`,
  подписанный `APKINDEX.tar.gz` RSA256) и подключён в `/etc/apk/repositories`
  строкой `/usr/share/kos/repo`; его ключ —
  `/etc/apk/keys/kos@kipyatochek.rsa.pub`. Локальный репозиторий работает
  без сети:

  ```sh
  apk update                       # обновить индексы (внешние зеркала без сети дадут предупреждения)
  apk add --no-network kos-meta    # поставить все пакеты kOS из локального репозитория
  apk add --no-network kos-tools   # или один пакет
  apk info kos-tools
  ```

  Внешние `main`/`community` Alpine требуют интернет. Пересобирает
  репозиторий `python build/kos_repo.py` (пакеты и подпись обновляются,
  приватный ключ — `build/out/kos-repo.rsa`).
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
- **Приветствие** — `kos-welcome`: окно первого запуска (автозапуск при
  первом входе через `kos-welcome --if-needed`, флаг
  `/persist/kos-welcome.done`) со стрелками `↑↓`/`Enter`/`q`: язык
  интерфейса (ru/en), время и часовой пояс (показывается выбранный пояс,
  неизвестная зона отклоняется по `/usr/share/zoneinfo`, после смены пояса
  цвета окна обновляются сразу), вверху — бренд-лок-ап `kos-brand lockup` с
  фоном темы, доступность (крупный шрифт,
  контраст, уменьшение анимаций, озвучка), блокировка экрана (пароль,
  заблокировать сейчас), тема «день/ночь», праздничный режим, салют
  1 января, магазин, обновления, бэкапы, безопасность, настройки,
  документация, «больше не показывать», выход. В новогоднем режиме заголовок
  меняется на «С Новым годом.», а рядом показывается спрайт ёлки
  `kos-newyear-art welcome`. Команды: `--status`, `--dismiss`, `--reset`.
  Подписи — из `/usr/share/kos/i18n/welcome.tsv`.

## Пользователи и доступность

- **Пользователи** — `kos-users`: `list`, `groups [имя]`, `add`, `del`,
  `passwd`, `lock`, `unlock`, `backup`, `restore`. Системные пользователи
  (UID < 1000) защищены, при наличии `/persist` копии
  `passwd`/`shadow`/`group`/`gshadow` сохраняются в `/persist/users`.
- **Доступность** — `kos-accessibility`: `on`/`off`, `large-font`,
  `high-contrast`, `reduce-motion`, `apply`, `magnifier` (честно
  недоступна), `speak [текст]` через espeak/espeak-ng. Настройки —
  `/persist/kos-accessibility.conf` (по умолчанию всё выключено, значения
  в `/etc/kos/accessibility.conf`); крупный шрифт и контраст применяются к
  конфигам foot в `/run/kos/foot`, а `reduce-motion` останавливает анимацию
  обоев `kos-wallpaperd`. После перерисовки доступности `kos-daynight`
  возвращает плавающие окна на прежние места.

## Экран блокировки

- `kos-screenlock` — графический экран блокировки поверх TUI `kos-lock`:
  `lock` (swaylock; без него, вне Wayland или при сбое — TUI `kos-lock`),
  `idle` (swayidle), `status`, `set-password`/`clear-password` (делегируют
  `kos-lock`), `has-password`, `pam-auth`.
- `Super+L` и автозапуск `swayidle` подключены в `/etc/kos/sway/lock.conf`
  (старая привязка `Super+L` — фокус вправо — переопределена, фокус вправо
  остаётся на `Super+Right`). Пароль общий с `kos-lock` и хранится только
  хэшем в `/persist/kos-lock.conf` (600); `swaylock` проверяет его через PAM
  (`/etc/pam.d/swaylock` → `kos-screenlock pam-auth`), `/etc/shadow` не
  трогается.
- Если пароль не задан, `kos-screenlock lock` не запускает `swaylock`, а
  печатает подсказку и показывает уведомление `notify-send` с командой
  `kos-screenlock set-password` (пароль также задаётся в `kos-welcome`).
  Если `swaylock` недоступен, PAM не настроен или `swaylock` упал —
  запускается TUI-блокировка `kos-lock lock`; вверху она показывает
  бренд-лок-ап `kos-brand lockup` с фоном темы.
- Фон и цвета берутся из `/run/kos/theme.env`; в новогоднем режиме вместо
  обоев подставляется `/etc/kos/kos-newyear-lock.png` (1920×1080).
- Настройки — `/etc/kos/screenlock.conf` и `/persist/kos-screenlock.conf`:
  `idle_timeout=600` (0 — выключить автоблокировку), `login_lock=0`
  (1 — блокировать при старте сессии; также `KOS_LOGIN_LOCK=1`), `wallpaper`
  (запасной фон). Подписи — из `/usr/share/kos/i18n/lock.tsv`.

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
Записать установочный ISO на флешку из Windows или Linux можно скриптом
`python build/usb-install.py --iso build/out/kOS-beta.iso --disk N --letter F --yes`
(копирует файлы ISO, ставит syslinux BIOS и EFI, помечает раздел `KOSBETA`).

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
Новогоднее издание собирается тем же скриптом с флагом `-Newyear`:
получаются `kOS-newyear.iso`, `kOS-newyear-initramfs.cpio.gz`,
`kOS-newyear-vmlinuz` и метаданные, а в образ записывается
`/etc/kos/festive.conf` с `enabled=1` (праздничный режим включён по
умолчанию). Установщик понимает и alpha-, и beta-initramfs; версия видна в
`kos info`. Порядок сборки, проверки контрольных сумм и публикации релиза —
в [release.md](release.md).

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
  `kos-lock set-password`, по умолчанию пароля нет; его же использует
  `kos-screenlock`/swaylock через PAM);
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
