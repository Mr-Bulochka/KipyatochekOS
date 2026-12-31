# Релизы kOS

Документ описывает подготовку бета-релиза 0.2.0: сборку образов, контрольные
суммы, метаданные версии и создание GitHub-релиза. Сборка не запускает QEMU и
не выполняет коммиты или пуш.

## Версия и метка сборки

- Версия хранится в файле `VERSION` в корне репозитория (`0.2.0-beta`).
- `build/build-beta.ps1` читает версию оттуда; её можно переопределить
  параметром `-Version`.
- Метка бета-сборки — `beta`; она задаёт имена артефактов:
  `kOS-beta-initramfs.cpio.gz`, `kOS-beta.iso`, `kOS-beta-vmlinuz`.
- Тег GitHub по умолчанию — `v<версия>` (`v0.2.0-beta`).
- В образ записываются `/etc/kos/version`, `/etc/kos/build` и
  `/etc/kos/packages` (версия, метка, тег, время сборки, коммит, число пакетов).
- Рядом с образом создаются `kOS-beta.sha256` и `kOS-beta.version`, а также
  `kOS-beta-build.txt` с метаданными сборки.
- Метка тома ISO формируется из метки и версии и обрезается до 16 символов (`KOS_BETA_0_2_0`), чтобы поместиться в Joliet.

## Сборка бета-образа

Нужны Python 3 с пакетами из `build/requirements.txt` (Pillow и pycdlib),
7-Zip, папка `build/cache` (`busybox`, `vmlinuz-virt`, `modloop-virt`,
`syslinux.zip`) и пакеты Alpine в `build/pkgs` (скачивает `apkfetch.py`).

```powershell
python -m pip install -r build\requirements.txt
powershell -ExecutionPolicy Bypass -File build\build-beta.ps1
```

Что делает `build-beta.ps1`:

1. Вызывает `build/build-alpha.ps1 -Beta -Version <версия>`: базовый слой,
   пакеты Alpine, генераторы, `kOS-beta-initramfs.cpio.gz`, запись версии и
   метаданных в образ (`/etc/kos/version`, `/etc/kos/build`).
2. Собирает `build/out/kOS-beta.iso` через `mkiso.py` (BIOS + UEFI, метка
   тома из версии и метки).
3. Копирует ядро в `build/out/kOS-beta-vmlinuz`.
4. Перезаписывает `kOS-beta.sha256` и `kOS-beta.version` с LF-переводами строк.
5. Пишет `kOS-beta-build.txt` и `SHA256SUMS` с LF-переводами строк.

Параметры `build-beta.ps1`:

| Параметр | Назначение |
|----------|------------|
| `-Version 0.2.0-beta` | переопределить версию из `VERSION` |
| `-Tag v0.2.0-beta` | тег для метаданных и релиза |
| `-SkipIso` | не собирать ISO |
| `-SkipChecksums` | не создавать `build.txt` и `SHA256SUMS` |
| `-ManifestOnly` | только метаданные и `SHA256SUMS` по готовым артефактам |
| `-OutDir <путь>` | каталог артефактов для `-ManifestOnly` |

Отдельного файла установочного образа нет: `kos install` уже входит в
initramfs и ISO. Загрузочный и установочный образ — это ISO (BIOS + UEFI);
после сборки его можно проверить вручную (QEMU в сборку не входит):

```powershell
powershell -ExecutionPolicy Bypass -File build\iso-test.ps1 -Iso build\out\kOS-beta.iso
python build\install-test.py --iso build\out\kOS-beta.iso --stage all
```

Для запуска без ISO:

```powershell
build\run-kos.ps1 -Initrd out\kOS-beta-initramfs.cpio.gz
```

## Проверка SHA256SUMS

`SHA256SUMS` записывается в формате `sha256sum` (LF, `<hash>  <file>`) и
покрывает `kOS-beta-initramfs.cpio.gz`, `kOS-beta.iso`, `kOS-beta-vmlinuz`,
`kOS-beta.sha256`, `kOS-beta.version` и `kOS-beta-build.txt`.

```powershell
python build\mkrelease.py verify --dir build\out
```

Linux:

```bash
cd build/out
sha256sum -c SHA256SUMS
```

## Создание GitHub-релиза

Порядок действий (сейчас ничего из этого не запускается):

1. Обновите `CHANGELOG.md` (раздел `## v0.2.0-beta — ...`) или создайте
   `docs/release-notes-0.2.0-beta.md`. Если раздела нет, `mkrelease.py notes`
   соберёт краткие заметки из метаданных и списка файлов.
2. Соберите артефакты командой `build\build-beta.ps1`.
3. Когда решите публиковать, создайте и отправьте тег:
   ```powershell
   git tag -a v0.2.0-beta -m "kOS 0.2.0-beta"
   git push origin v0.2.0-beta
   ```
4. Проверьте сценарий без отправки:
   ```powershell
   powershell -ExecutionPolicy Bypass -File build\release-github.ps1 -DryRun
   ```
   Скрипт проверит `SHA256SUMS`, подготовит заметки, напечатает команду `gh`
   и ничего не отправит.
5. Публикация (нужен установленный и авторизованный `gh`):
   ```powershell
   powershell -ExecutionPolicy Bypass -File build\release-github.ps1
   ```
   Бета-версии автоматически получают `--prerelease`; для стабильной версии
   без суффикса `-alpha`/`-beta`/`-rc` флаг не ставится. Полезные параметры:
   `-Draft`, `-Latest`, `-Stable`, `-NotesFile`, `-Repo owner/repo`, `-Tag`,
   `-Version`, `-OutDir`, `-SkipVerify`.

`release-github.ps1` проверяет, что тег уже существует (`--verify-tag`),
поэтому тег нужно создать и отправить заранее. Вложения берутся из
`SHA256SUMS`: `kOS-beta.iso`, `kOS-beta-initramfs.cpio.gz`,
`kOS-beta-vmlinuz`, `kOS-beta.sha256`, `kOS-beta.version`,
`kOS-beta-build.txt`.

Вручную через веб-интерфейс GitHub: Releases → Draft a new release → выбрать
тег `v0.2.0-beta` → отметить «This is a pre-release» → прикрепить файлы из
`build/out` → вставить заметки из `build/out/kOS-beta-release-notes.md`.

## Проверка скриптов на ASCII-арт и служебные подписи

```powershell
python build\mkrelease.py check --ascii build\build-beta.ps1 build\release-github.ps1 build\mkrelease.py VERSION
python build\mkrelease.py check docs\release.md
```

Релизные скрипты не содержат ASCII-арта, эмодзи и служебных подписей
инструментов; `.ps1` и `.py` — чистый ASCII.
Декоративные ASCII-файлы `rootfs-gfx/etc/kos/ascii/` (чашка для `kos-dash` и
`kos-fetch`) и генераторы обоев (плавный фон с пиксельными солнцем, луной и
свечением), иконок и шаблонов Waybar — часть самой системы, их не трогаем.

## Проверка бета-релиза

- Прогнать лёгкие автотесты: `sh tests/run-tests.sh` (скрипты, старые
  шаблоны Waybar, генератор обоев с пиксельным светилом, реестр приложений,
  `kos-shortcuts` и гигиена репозитория).
- Собрать образ и ISO: `powershell -ExecutionPolicy Bypass -File build\build-beta.ps1`.
- Загрузить ISO в QEMU (BIOS и UEFI):
  `powershell -ExecutionPolicy Bypass -File build\iso-test.ps1 -Iso build\out\kOS-beta.iso`
  и с параметром `-Uefi`.
- Проверить установку на диск:
  `python build\install-test.py --iso build\out\kOS-beta.iso --stage all`.
- Проверить контрольные суммы: `python build\mkrelease.py verify --dir build\out`.
- Проверить отсутствие ASCII-арта и служебных подписей:
  `python build\mkrelease.py check build\build-beta.ps1 build\release-github.ps1 build\mkrelease.py VERSION docs\release.md`.
- Создать тег `v<версия>`, отправить его в `origin` и опубликовать релиз
  (`build\release-github.ps1` или GitHub Releases вручную).
