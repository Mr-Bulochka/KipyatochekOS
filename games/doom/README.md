# Doom в kOS (пасхалка)

Оригинальный Doom (1993, id Software) как секретная пасхалка kOS.

- **Движок:** [doomgeneric](https://github.com/ozkl/doomgeneric) — оригинальный
  исходный код Doom (GPLv2) с тонким платформенным слоем. В `doomgeneric/`
  лежит копия исходников, а `doomgeneric_sdl.c` доработан под kOS:
  полноэкранное окно, `app_id=doom`, программный рендер как запасной,
  масштабирование 640×400 с сохранением пропорций, мышь.
- **WAD:** `doom1.wad` — бесплатный shareware-выпуск (первый эпизод
  «Knee-Deep in the Dead»). Лежит в `rootfs-gfx/usr/share/doom/doom1.wad`.
- **Графика:** SDL2 + SDL2_mixer из Alpine (`sdl2`, `sdl2_mixer`, `sdl2_net`
  добавлены в `ROOTS` в `build/apkfetch.py`). Заголовки SDL2 лежат в
  `sdl2/include/SDL2/`.
- **Сборка:** `zig cc -target x86_64-linux-musl` — компилятор не ставится в
  систему, zig можно положить в `~/zig` (или указать путь в переменной `ZIG`).

## Как пересобрать

```powershell
# один раз: скачать apk-пакеты (в том числе sdl2) в build/pkgs
python build\apkfetch.py

# собрать rootfs-gfx\usr\bin\doom
powershell -ExecutionPolicy Bypass -File games\doom\build.ps1
```

В git bash / Linux:

```sh
sh games/doom/build.sh
```

Скрипт ищет zig в `PATH`, в переменной `ZIG` или в `~/zig/zig-*`.
Библиотеки SDL2 берутся из `build/pkgs/sdl2-*.apk` и `sdl2_mixer-*.apk`
(распаковываются в `games/doom/.cache`).

## Где искать пасхалку

В графическом режиме открой **Настройки** (сайдбар слева или `Alt+Space` → 7).
В самом низу меню есть пункт «секретный раздел (не нажимать)». Он спросит код
портала — это классический чит бессмертия из Doom. После него появится
переключатель Doom: когда он включён, в сайдбаре рядом с остальными ярлыками
появляется пиксельный Doomguy, а клик по нему запускает игру на весь экран.
Настройка хранится в `/persist/doom` и переживает перезагрузку.

## Лицензия

Исходники Doom и doomgeneric распространяются по GNU GPL v2 (см.
`doomgeneric/LICENSE`). `doom1.wad` — shareware-версия id Software, её можно
свободно копировать и распространять.
