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

Всего 76 тестов. Отдельно запускаются проверки сборочных скриптов Rust и
расширения kOSb:

```sh
python rust/test_build_scripts.py
python kosb/test_extension.py
```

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
  бинарники пропускаются; это и бинарники `kos-files-gui`,
  `kos-installer-gui`);
- `test_wallpaper.py` — `build/gen_wallpaper.py`:
  - обои остаются 1920x1080, палитра берётся из `theme.conf`, фон, волны и
    виньетка обрабатываются плавным фильтром (`LANCZOS`/`BICUBIC`);
  - светило (солнце и луна) и свечение рисуются пиксельно (`NEAREST`,
    `putpixel`/`put_disc`), без `GaussianBlur` и другого размытия;
- `test_repo_hygiene.py` — отсутствие служебного скрытого каталога в дереве
  и истории, отсутствие служебных трейлеров и подписей инструментов в
  сообщениях коммитов git и в документации (README, CHANGELOG, `docs/*.md`,
  `tests/README.md`);
- `test_new_tools.py` — новые утилиты `rootfs-gfx/usr/bin/kos-*`:
  - shebang, отсутствие CRLF, `sh -n`, `--help` и права на исполнение
    (на POSIX), отсутствие служебных маркеров и незавершённых TODO;
  - `kos-calc` (арифметика, проценты, степени, ошибки), `kos-notes`
    и `kos-todo` в изолированных каталогах через `KOS_NOTES_DIR`
    и `KOS_TODO_FILE`, `kos-hash`, `kos-strings`, `kos-hexdump`,
    `kos-encrypt`/`kos-decrypt` (roundtrip и неверный пароль),
    `kos-passgen`, `kos-color`, `kos-vault` (init/add/get/list/remove
    с временным контейнером и паролем), `--selftest` игр
    `kos-mines`, `kos-2048`, `kos-sudoku`;
  - `kos-anon status/help`, `kos-security status/help`,
    `kos-firewall status/help`, `kos-lock status/help`,
    `kos-pentest`/`kos-recon`/`kos-lab` `--help` (если файлы уже есть);
- `test_kosb.py` — браузер kOSb (6 тестов):
  - синхронность `kosb/extension` и `rootfs-gfx/etc/kosb/extension`
    побайтово по всем файлам;
  - валидность `manifest.json` (MV3, разрешения, rule_resources),
    непустые корректные JSON `rules/ads.json`, `trackers.json`,
    `https.json`, `referrer.json`;
  - ключевые защиты в `fingerprint.js` и приватные флаги в `kOSb.ps1`
    и `kos-browser`, отсутствие служебных маркеров;
- `test_kernel_m11.py` — milestone 11 ядра: упоминание в `kernel/README.md`,
  наличие `kernel/src/socket.rs` и демо-исходников `tcpclient.rs`,
  `tcpdemo.rs`, `udpdemo.rs`.

Вне `tests/`:

- `rust/test_build_scripts.py` — сборочные скрипты `rust/build-*.py` без
  `rustc`: наличие исходников, `musl`-сортировка пакетов, распаковка архивов
  и пути готовых бинарников (`kos-desktop`, `kos-settings-pixel`,
  `kos-cal-pixel`, `kos-files-gui`, `kos-installer-gui` и др.);
- `kosb/test_extension.py` — 9 проверок расширения kOSb: манифест, правила
  `rules/*.json`, синхронность копий, флаги лаунчера, приватность,
  обработчики интерфейса и отсутствие внешних ресурсов на страницах.

`run-tests.sh` вызывает `tests/run_tests.py`: он находит все `unittest`-тесты
и запускает каждый тест-метод отдельным процессом (до 8 параллельно), поэтому
набор быстро проходит даже в Git Bash. Для отладки одного теста:

```sh
PYTHONPATH=tests python -m unittest -v test_shortcuts.TestShortcutsRender
```
