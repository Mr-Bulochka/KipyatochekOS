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
  - `render`: генерация `bottom.json`/`bottom.css` (по умолчанию и в свой
    каталог), валидность JSON, цвета темы из `theme.env`, экранирование
    кавычек/обратных слэшей/апострофов, фильтрация скрытых и `Requires`,
    иконки и `on-click` для приложений, папок и файлов;
  - ярлыки из конфигурации: `get`/`add`/`remove`/`toggle`/`reset` для
    `taskbar` и `desktop`, запись `kos-shortcuts.conf`, разбор комментариев,
    пробелов, CRLF и значений по умолчанию, `icon`, `name`, `list`.
  - окружение изолируется временными `KOS_APPS_DIR`, `KOS_ICONS_DIR`,
    `KOS_RUN_DIR`, `KOS_THEME_RUN`, `KOS_SHORTCUTS_USER`,
    `KOS_SHORTCUTS_NO_RELOAD=1`;
- `test_templates.py` — валидность JSON всех
  `rootfs-gfx/etc/kos/templates/waybar/*.json` (а также `config` и
  установленных копий в `rootfs-gfx/etc/kos/waybar/`) и `.desktop` из
  `rootfs-gfx/usr/share/kos/apps/` (секция, ключи, `Name`/`Exec`/`Icon`,
  существование иконок и исполняемых файлов, `Workspace`/`Hidden`/`Requires`);
- `test_scripts.py` — наличие shebang и отсутствие CRLF в Unix-скриптах
  (`rootfs*/usr/bin/kos-*`, `rootfs/init`, `*.sh`, `*.py` вне `tests/` и
  файлы с `#!`), а также `sh -n` для всех `rootfs*/usr/bin/kos-*` (ELF-
  бинарники пропускаются);
- `test_repo_hygiene.py` — отсутствие `.agents` в дереве и истории и
  отсутствие ИИ-трейлеров (`Co-authored-by: Capy/Claude…`, `Generated with…`
  и т. п.) в сообщениях коммитов git.

`run-tests.sh` вызывает `tests/run_tests.py`: он находит все `unittest`-тесты
и запускает каждый тест-метод отдельным процессом (до 8 параллельно), поэтому
набор быстро проходит даже на Windows Git Bash. Для отладки одного теста:

```sh
PYTHONPATH=tests python -m unittest -v test_shortcuts.TestShortcutsRender
```
