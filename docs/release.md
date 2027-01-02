# Релизы kOS

Документ описывает подготовку бета-релиза 0.2.0: сборку образов, контрольные
суммы, метаданные версии и создание GitHub-релиза. Сборка не запускает QEMU и
не выполняет коммиты или пуш.

В бета-образ входят те же `rootfs/` и `rootfs-gfx/`, что и в alpha, включая
новые слои 0.2.0-beta: ярлыки рабочего стола (`kos-desktop --band`), защиту
(`kos-security`, `kos-firewall`, `kos-lock`, sysctl-харденинг), анонимность
(`kos-anon`, `kos-vault`, `kos-wipe`, `kos-passgen`), пентест и форензику
(`kos-pentest`, `kos-recon`, `kos-lab`, `kos-hash`, `kos-forensics` и др.),
приложения и терминальные игры (`kos-notes`, `kos-calc`, `kos-todo`,
`kos-timer`, `kos-screenshot`, `kos-mines`, `kos-2048`, `kos-sudoku`),
справки `/usr/share/kos/{apps-help,games,tools,pentest}/`, пакеты
пентеста из `build/apkfetch.py`, собственный локальный APK-репозиторий
`/usr/share/kos/repo` (собирает `build/kos_repo.py`; `apk update` и
`apk add --no-network kos-meta` работают без сети), новогодний режим
(`kos-festive`, `kos-festive-auto`, `kos-salute`, `kos-newyear-art` и
спрайты `/usr/share/kos/festive/`), двуязычный интерфейс (`kos-lang`,
`kos-lang-env`, словари `/usr/share/kos/i18n/*.tsv`), утилиты
`kos-store`, `kos-update`, `kos-backup`, `kos-recover`, `kos-welcome`,
`kos-files-gui`, `kos-installer-gui`, `kos-screenlock`, `kos-users`,
`kos-accessibility`, окна с кнопками и треем (`kos-window`), сайдбар-лаунчер
(`kos-sidebar`), раскладка EN/RU с индикатором в часах (`kos-layout-toggle`,
`kos-layout-watch`, `kos-layout-get`, `/etc/kos/layout.conf`), плавные
анимированные обои (`kos-wallpaperd`, ассеты `/etc/kos/wallpapers/anim/`),
автозапуск приветствия при первом входе (`kos-welcome --if-needed`) и
исправленный запуск браузера на FAT32 (`/run/kos/kosb-profile`,
`/run/kos/browser.log`), а также лицензии (`LICENSE`, `THIRD_PARTY_NOTICES.md`,
`SOURCE_OFFER.md`, `licenses/` в `/usr/share/doc/kos/`). Ядро на Rust
(`kernel/`) в образ не входит и собирается отдельно (`kernel/build.ps1`,
версия `0.11`, milestone 11).

## Версия и метка сборки

- Версия хранится в файле `VERSION` в корне репозитория (`0.2.0-beta`).
- `build/build-beta.ps1` читает версию оттуда; её можно переопределить
  параметром `-Version`.
- Метка бета-сборки — `beta`; она задаёт имена артефактов:
  `kOS-beta-initramfs.cpio.gz`, `kOS-beta.iso`, `kOS-beta-vmlinuz`.
- С флагом `-Newyear` метка — `newyear`, имена артефактов —
  `kOS-newyear-initramfs.cpio.gz`, `kOS-newyear.iso`, `kOS-newyear-vmlinuz`,
  `kOS-newyear.sha256`, `kOS-newyear.version`, `kOS-newyear-build.txt`.
- Тег GitHub по умолчанию — `v<версия>` (`v0.2.0-beta`); для новогоднего
  издания тег можно переопределить параметром `-Tag`.
- В образ записываются `/etc/kos/version`, `/etc/kos/build` и
  `/etc/kos/packages` (версия, метка, тег, время сборки, коммит, число пакетов).
  В новогоднем издании в образ также попадает `/etc/kos/festive.conf` с
  `enabled=1`.
- Рядом с образом создаются `kOS-beta.sha256` и `kOS-beta.version` (или
  `kOS-newyear.*`), а также `kOS-beta-build.txt` (или
  `kOS-newyear-build.txt`) с метаданными сборки.
- Метка тома ISO формируется из метки и версии, недопустимые символы заменяются на `_`, и обрезается до 16 символов (для 0.2.0-beta: `KOS_BETA_0_2_0_B` у беты и `KOS_NEWYEAR_0_2_` у `-Newyear`), чтобы поместиться в Joliet.

## Сборка бета-образа

Нужны Python 3 с пакетами из `build/requirements.txt` (Pillow и pycdlib),
7-Zip, папка `build/cache` (`busybox`, `vmlinuz-virt`, `modloop-virt`,
`syslinux.zip`) и пакеты Alpine в `build/pkgs` (скачивает `apkfetch.py`).

```powershell
python -m pip install -r build\requirements.txt
powershell -ExecutionPolicy Bypass -File build\build-beta.ps1
```

Что делает `build-beta.ps1`:

1. Вызывает `build/build-alpha.ps1 -Beta -Version <версия>` (для `-Newyear` —
   с `-Label newyear`): базовый слой, пакеты Alpine, генераторы
   (`gen_third_party.py` обновляет `THIRD_PARTY_NOTICES.md`, копирует
   лицензии и `licenses/` в `/usr/share/doc/kos/`; `gen_newyear.py` рисует
   спрайты и новогодние обои), сборку APK-репозитория (`kos_repo.py`),
   `kOS-<label>-initramfs.cpio.gz`, запись версии и метаданных в образ
   (`/etc/kos/version`, `/etc/kos/build`).
2. Собирает `build/out/kOS-<label>.iso` через `mkiso.py` (BIOS + UEFI, метка
   тома из версии и метки).
3. Копирует ядро в `build/out/kOS-<label>-vmlinuz`.
4. Перезаписывает `kOS-<label>.sha256` и `kOS-<label>.version` с LF-переводами
   строк.
5. Пишет `kOS-<label>-build.txt` и `SHA256SUMS` с LF-переводами строк.

С `-Newyear` перед сборкой в `rootfs-gfx/etc/kos/festive.conf` пишется
`enabled=1`, а после сборки (в `finally`) файл удаляется из дерева; в образе
остаётся `/etc/kos/festive.conf`, поэтому праздничный режим включён по
умолчанию (подробнее — `docs/newyear.md`).

Параметры `build-beta.ps1`:

| Параметр | Назначение |
|----------|------------|
| `-Version 0.2.0-beta` | переопределить версию из `VERSION` |
| `-Tag v0.2.0-beta` | тег для метаданных и релиза |
| `-Newyear` | собрать новогоднее издание (`kOS-newyear.*`, `festive.conf` с `enabled=1`) |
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

QEMU для загрузки ISO/initramfs нужен с не менее 8 ГБ RAM (8192 МБ): образ с
Wi-Fi прошивками распаковывается в память (~3,5 ГБ), при 4 ГБ не хватает места
(ENOSPC в rootfs, графика не стартует). Скрипты `run-kos.ps1`,
`graphical-test.ps1`, `iso-test.ps1`, `test-boot.ps1` и `install-test.py`
по умолчанию выделяют 8192 МБ.

## Проверка SHA256SUMS

`SHA256SUMS` записывается в формате `sha256sum` (LF, `<hash>  <file>`) и
покрывает файлы той метки, с которой запускался `build-beta.ps1`:
`kOS-beta-initramfs.cpio.gz`, `kOS-beta.iso`, `kOS-beta-vmlinuz`,
`kOS-beta.sha256`, `kOS-beta.version`, `kOS-beta-build.txt` (или
`kOS-newyear-*` при `-Newyear`). При сборке обоих изданий подряд
`SHA256SUMS` соответствует последней сборке — проверяйте и подписывайте его
сразу после нужной сборки.

```powershell
python build\mkrelease.py verify --dir build\out
```

Linux:

```bash
cd build/out
sha256sum -c SHA256SUMS
```

## Подпись и проверка GPG

Релизные файлы подписываются отдельным GPG-ключом kOS:

- Публичный ключ: `keys/kos-release.asc`.
- Отпечаток: `3843 B7A5 57B5 ED15 BF67  2545 B984 A975 5517 343C`
  (`kOS Release Signing Key <release@kos.local>`, RSA 4096, только подпись,
  срок 5 лет).
- Приватный ключ в репозиторий не входит: локально он лежит только в
  `build/out/kos-release-secret.asc` (каталог `build/out` исключён из git).
  Домашний каталог GnuPG для подписи — `build/out/gnupg-home`; если ключ
  защищён паролем, он передаётся через `KOS_GPG_PASSPHRASE` и не попадает
  в логи и командную строку.

Подписать текущие артефакты (`SHA256SUMS`, а также `kOS-beta.iso`,
`kOS-beta-initramfs.cpio.gz`, `kOS-beta-vmlinuz`, `kOS-beta.sha256`,
`kOS-newyear.iso`, `kOS-newyear-initramfs.cpio.gz`, `kOS-newyear-vmlinuz`,
`kOS-newyear.sha256`, если они есть) и проверить подписи:

```bash
python build/sign-release.py
python build/sign-release.py --verify-only
```

Скрипт создаёт detached-подписи `.asc` в ASCII-armor. Публичный ключ
`keys/kos-release.asc` копируется в `build/out/kos-release.asc` и
прикладывается к релизу.

Проверка на другой машине (Linux):

```bash
gpg --import keys/kos-release.asc
gpg --fingerprint release@kos.local
gpg --verify build/out/SHA256SUMS.asc build/out/SHA256SUMS
gpg --verify build/out/kOS-beta.iso.asc build/out/kOS-beta.iso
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
`kOS-beta-build.txt`, а также подписи `SHA256SUMS.asc`, `kOS-beta.iso.asc`,
`kOS-beta-initramfs.cpio.gz.asc`, `kOS-beta-vmlinuz.asc`,
`kOS-beta.sha256.asc` и публичный ключ `kos-release.asc`. Для новогоднего
издания скрипт понимает `-Label newyear` (заметки `kOS-newyear-*`) и `-Tag`;
вложения при этом берутся из `SHA256SUMS` текущей сборки (`kOS-newyear.*` и
их подписи `.asc`).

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

## Лицензии и собственный репозиторий

`build/gen_third_party.py` пересобирает `THIRD_PARTY_NOTICES.md` по
`.PKGINFO` пакетов из `build/pkgs/*.apk`; `build-alpha.ps1` запускает его и
кладёт `LICENSE`, `THIRD_PARTY_NOTICES.md`, `SOURCE_OFFER.md` и тексты из
`licenses/` в `/usr/share/doc/kos/` образа. `build/kos_repo.py` собирает
`.apk` (`kos-tools`, `kos-games`, `kos-docs`, `kos-meta`), `APKINDEX` и
подписывает его RSA-ключом (приватный ключ — `build/out/kos-repo.rsa`,
открытый — `rootfs-gfx/etc/apk/keys/kos@kipyatochek.rsa.pub`), результат
лежит в `rootfs-gfx/usr/share/kos/repo/` и подключён в
`rootfs-gfx/etc/apk/repositories`.

## Проверка бета-релиза

- Прогнать лёгкие автотесты: `sh tests/run-tests.sh` (скрипты,
  шаблоны Waybar, генератор обоев с пиксельным светилом, реестр приложений,
  `kos-shortcuts`, kOSb и гигиена репозитория), а также
  `python rust/test_build_scripts.py`.
- Собрать образ и ISO: `powershell -ExecutionPolicy Bypass -File build\build-beta.ps1`
  (для новогоднего издания — с `-Newyear`).
- Загрузить ISO в QEMU (BIOS и UEFI):
  `powershell -ExecutionPolicy Bypass -File build\iso-test.ps1 -Iso build\out\kOS-beta.iso`
  и с параметром `-Uefi` (для новогоднего издания — `kOS-newyear.iso`).
- Проверить установку на диск:
  `python build\install-test.py --iso build\out\kOS-beta.iso --stage all`.
- Проверить в гостевой системе локальный APK-репозиторий без сети:
  `apk update` (должен появиться `kOS 0.2.0-r0 x86_64 [/usr/share/kos/repo]`)
  и `apk add --no-network kos-meta`.
- Проверить новогодний режим и языки: `kos-festive status`,
  `kos-festive on`/`off`, `kos-festive-auto --check`, `kos-lang get`,
  `kos-lang set en`/`ru`; в `kOS-newyear.iso` режим должен быть включён сразу.
- Проверить новые возможности: `kos-layout-get`, переключение `Super+Space` и
  Caps Lock, `kos-wallpaperd --status`, `kos-window status`, `kos-sidebar`,
  `kos-welcome --status`, `kos-screenlock status` и запуск `kos-browser` с
  логом `/run/kos/browser.log` (в том числе на live-USB с FAT32 `/persist`).
- Проверить контрольные суммы: `python build\mkrelease.py verify --dir build\out`.
- Подписать и проверить подписи: `python build\sign-release.py` и
  `python build\sign-release.py --verify-only`.
- Проверить отсутствие ASCII-арта и служебных подписей:
  `python build\mkrelease.py check build\build-beta.ps1 build\release-github.ps1 build\mkrelease.py VERSION docs\release.md`.
- Создать тег `v<версия>`, отправить его в `origin` и опубликовать релиз
  (`build\release-github.ps1` или GitHub Releases вручную).
