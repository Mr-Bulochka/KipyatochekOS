# Лёгкие автотесты kOS

Без QEMU, Docker, root-прав и сборки образа: нужны только POSIX `sh`/`bash`,
Python 3 (стандартная библиотека) и `git`.

## Запуск

```sh
sh tests/run-tests.sh
# или
bash tests/run-tests.sh
```

Код возврата `0` — все проверки прошли, иначе `1`. Тесты работают во временных
каталогах и не трогают `/run`, `/persist` и файлы репозитория.

## Что проверяется

- `test_shortcuts.py` — `rootfs-gfx/usr/bin/kos-shortcuts`:
  - `render`: генерация `bottom.json`/`bottom.css` утилитой `kos-shortcuts`
    (утилита остаётся в репозитории; активные шаблоны Waybar — старые, их
    проверяет `test_templates.py`), по умолчанию и в свой каталог, валидность
    JSON, цвета темы из `theme.env`, экранирование
    кавычек/обратных слэшей/апострофов, фильтрация скрытых и `Requires`,
    иконки и `on-click` для приложений, папок и файлов;
  - ярлыки из конфигурации: `get`/`add`/`remove`/`toggle`/`reset` для
    `taskbar` и `desktop`, запись `kos-shortcuts.conf`, разбор комментариев,
    пробелов, CRLF и значений по умолчанию, `icon`, `name`, `list`.
  - окружение изолируется временными `KOS_APPS_DIR`, `KOS_ICONS_DIR`,
    `KOS_RUN_DIR`, `KOS_THEME_RUN`, `KOS_SHORTCUTS_USER`,
    `KOS_SHORTCUTS_NO_RELOAD=1`;
- `test_templates.py` — старые шаблоны Waybar и реестр приложений:
  - валидность JSON всех `rootfs-gfx/etc/kos/templates/waybar/*.json`
    (а также `config` и установленных копий в `rootfs-gfx/etc/kos/waybar/`);
  - старую раскладку модулей: верхняя панель (`custom/logo`,
    `custom/termbox`, `custom/ip`, `custom/volume`, `custom/clock`,
    `custom/power`), нижний док (`custom/dock-*`, `custom/card`) и сайдбар
    (`custom/side-*`); пиксельных модулей (`custom/pin-*`,
    `custom/logo-icon`, `custom/power-icon`) и `kos-launch` в шаблонах нет;
  - согласованность `modules-*` с определениями `custom/*`, CSS-селекторы
    под старые модули, токены темы `@...@` вместо жёстких цветов, отсутствие
    пиксельного шрифта, `box-shadow` и `background-image` в шаблонах;
  - установленные копии Waybar совпадают с шаблонами после подстановки
    цветов и не содержат нераскрытых токенов;
  - команды шаблонов ссылаются на существующие `/usr/bin/kos-*`;
  - `.desktop` из `rootfs-gfx/usr/share/kos/apps/` (секция, ключи,
    `Name`/`Exec`/`Icon`, существование иконок и исполняемых файлов,
    `Workspace`/`Hidden`/`Requires`, рабочие столы описаны в sway config);
- `test_scripts.py` — наличие shebang и отсутствие CRLF в Unix-скриптах
  (`rootfs*/usr/bin/kos-*`, `rootfs/init`, `*.sh`, `*.py` вне `tests/` и
  файлы с `#!`), а также `sh -n` для всех `rootfs*/usr/bin/kos-*` (ELF-
  бинарники пропускаются);
- `test_wallpaper.py` — `build/gen_wallpaper.py`:
  - обои остаются 1920x1080, палитра берётся из `theme.conf`, фон, волны и
    виньетка обрабатываются плавным фильтром (`LANCZOS`/`BICUBIC`);
  - светило (солнце и луна) и свечение рисуются пиксельно (`NEAREST`,
    `putpixel`/`put_disc`), без `GaussianBlur` и другого размытия;
- `test_repo_hygiene.py` — отсутствие служебного скрытого каталога в дереве
  и истории, отсутствие служебных трейлеров и подписей инструментов в
  сообщениях коммитов git и в документации (README, CHANGELOG, `docs/*.md`,
  `tests/README.md`).

`run-tests.sh` вызывает `tests/run_tests.py`: он находит все `unittest`-тесты
и запускает каждый тест-метод отдельным процессом (до 8 параллельно), поэтому
набор быстро проходит даже в Git Bash. Для отладки одного теста:

```sh
PYTHONPATH=tests python -m unittest -v test_shortcuts.TestShortcutsRender
```
