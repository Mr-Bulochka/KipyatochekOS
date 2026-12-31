# Как устроен kOS

Коротко: kOS — это ядро Linux от Alpine, поверх которого лежит свой корень
системы со своими скриптами, рабочим столом и утилитами. Всё грузится в
память (initramfs), а настройки хранятся на отдельном диске `/persist`.

## Цепочка загрузки

1. Загрузчик (QEMU `-kernel`, syslinux с ISO или установленного диска)
   загружает ядро `vmlinuz` и `initramfs`.
2. `/init` (PID 1, busybox sh) монтирует `/proc`, `/sys`, `/dev`, `/tmp`,
   грузит модули ядра, поднимает `udev`, ищет и монтирует `/persist`,
   настраивает сеть (DHCP), собирает кэши шрифтов и картинок, показывает
   анимацию загрузки и выбирает режим:
   - `alpha` — графический рабочий стол;
   - `tui` — текстовый рабочий стол;
   - `minimal` — чистая консоль.
3. В графическом режиме `/usr/bin/kos-session` поднимает D-Bus и Sway.
4. Sway запускает три окна Waybar (верхняя панель, левый сайдбар, нижний
   док), виджеты в окнах foot — `kos-dash` (чашка, имя, цитата), `kos-fetch`
   (сводка о системе) и `kos-sys` (монитор), — а также `kos-arrange`
   (расстановка окон), `kos-daynight` (тема по времени суток, обои и панели)
   и, если включено, kOSb. Меню (`kos-menu`), настройки (`kos-settings`) и
   календарь (`kos-cal`) — терминальные скрипты в окнах foot.

## Что где лежит

```
rootfs/                 базовый слой: init, TUI, пресеты, консольные утилиты
  init                  PID 1
  usr/bin/kos           главная команда (info, preset, theme, install, ...)
  usr/bin/kos-tui       текстовый рабочий стол
  usr/bin/kos-session   запуск графической сессии
  usr/bin/kos-install   установщик на диск
  etc/kos/presets/      пресеты оформления

rootfs-gfx/             графический слой
  etc/kos/sway/         конфиг Sway (клавиши, столы, правила окон)
  etc/kos/templates/waybar/  шаблоны Waybar (верхняя панель, сайдбар, док)
  etc/kos/waybar/       готовые панели по умолчанию (дневная палитра)
  etc/kos/theme.conf    палитра «день/ночь» по умолчанию
  etc/kos/wallpapers/   24 плавных кадра обоев 1920x1080 (по часу) с
                        пиксельными солнцем, луной и свечением
  etc/kos/wallpaper.png дневной запасной кадр обоев
  etc/kos/ascii/        ASCII-арт (чашка для kos-dash и kos-fetch)
  etc/xdg/foot/         конфиги foot (терминал, dash, panel, menu, bar)
  etc/kosb/             стартовая страница и расширение kOSb
  usr/bin/kos-dash      центральный виджет (чашка, имя, цитата)
  usr/bin/kos-fetch     сводка о системе (Rust)
  usr/bin/kos-sys       системный монитор
  usr/bin/kos-menu      меню по Super+Space (окно foot)
  usr/bin/kos-daynight  тема по времени суток, обои и панели
  usr/bin/kos-settings  настройки (TUI)
  usr/bin/kos-cal       календарь (TUI, окно foot)
  usr/bin/kos-arrange*  расстановка плавающих окон на 1:home
  usr/bin/kos-solitaire пасьянс «Косынка» (Rust + SDL2)
  usr/bin/doom          оригинальный Doom (пасхалка)
  usr/bin/kos-snake     kOS Snake (Rust + SDL2)
  usr/share/kos/apps/   реестр приложений (*.desktop, экспериментальный слой)
  usr/share/kos/icons/  пиксельные иконки (экспериментальный слой)
  usr/share/fonts/kos/  шрифт «kOS Pixel» (экспериментальный слой)
  usr/bin/kos-desktop, kos-settings-pixel, kos-cal-pixel  экспериментальный
                        пиксельный слой (Rust + SDL2)
  usr/bin/kos-shortcuts, kos-launch, kos-open  экспериментальные ярлыки

rust/                   исходники на Rust (kos-fetch, kos-snake и
                        экспериментальные kos-desktop, kos-menu, kos-cal,
                        kos-settings)
games/                  исходники игр (solitaire, doom)
kernel/                 экспериментальное ядро на Rust
kosb/                   браузер kOSb (Chromium + расширение)
build/                  сборка образов, генераторы, запуск и тесты в QEMU
tests/                  автотесты скриптов, шаблонов, ярлыков и гигиены
docs/                   эта документация
```

Экспериментальные пиксельные приложения и ярлыки по умолчанию не активны:
Sway запускает терминальные `kos-menu`, `kos-settings`, `kos-cal` и
фиксированные панели Waybar, а не `kos-desktop` и не слой ярлыков.

## Сборка образов

- `build/apkfetch.py` — скачивает пакеты Alpine в `build/pkgs` по списку
  `ROOTS` и зависимостям;
- `build/build.ps1` — базовый initramfs (busybox, модули ядра, persist-диск);
- `build/build-alpha.ps1` — полный alpha-образ: базовый слой + пакеты +
  `rootfs/` + `rootfs-gfx/` + обои (плавный фон с пиксельным светилом) и
  ассеты;
- `build/build-beta.ps1` — бета-образ тем же конвейером (версия из `VERSION`):
  `kOS-beta-initramfs.cpio.gz`, `kOS-beta.iso`, `kOS-beta-vmlinuz`,
  `kOS-beta.sha256`, `kOS-beta.version`, `kOS-beta-build.txt` и общий
  `SHA256SUMS`;
- `build/mkrelease.py`, `build/release-github.ps1` — метаданные релиза,
  проверка контрольных сумм и публикация GitHub-релиза (порядок — в
  `docs/release.md`);
- `build/mkcpio.py` — упаковка в cpio.gz (потоково, чтобы не держать образ
  в памяти);
- `build/mkiso.py` — ISO с syslinux (BIOS и UEFI);
- `build/mkfat.py` — диск `/persist` (FAT32);
- `build/gen_wallpaper.py`, `gen_ui_assets.py`, `gen_theme_assets.py`,
  `gen_cup.py`, `gen_teapot.py` — генераторы плавных обоев 1920x1080 с
  пиксельными солнцем, луной и свечением, иконок Nerd Font (`kos-icons`),
  шаблонов Waybar, ASCII-чашки и загрузочного чайника;
- `build/gen_pixel_icons.py`, `gen_pixel_font.py` — ассеты экспериментального
  пиксельного слоя (иконки и шрифт «kOS Pixel»);
- `rust/build-desktop.py`, `build-menu.py`, `build-cal.py`,
  `build-settings.py` — сборка экспериментальных пиксельных приложений
  (Rust + SDL2).

## Установка на диск и независимая загрузка

`kos install` ставит kOS на диск или флешку так, что потом система грузится
сама — без хоста, ISO и интернета:

- создаёт таблицу MBR и два раздела FAT32: `KOSBOOT` (syslinux для BIOS и
  UEFI, `/boot/vmlinuz`, `/boot/initrd.gz`, модули `linux.c32`) и `KOSDATA`
  (раздел `/persist`: тема, пресеты, ярлыки, счётчик загрузок);
- берёт ядро и initramfs с загрузочного носителя (ISO, флешка или каталог
  `--source`) либо из уже установленной системы; понимает имена
  `initrd.gz`, `kOS-alpha-initramfs.cpio.gz` и `kOS-beta-initramfs.cpio.gz`;
- переносит настройки с текущего `/persist` и пишет лог установки в
  `/persist/logs/install.log`.

На диск кладётся initramfs целиком, поэтому все файлы графического слоя
(`rootfs-gfx`: `kos-dash`, `kos-fetch`, `kos-sys`, `kos-menu`, `kos-settings`,
`kos-cal`, панели Waybar, плавные обои 1920x1080 с пиксельным светилом,
шрифт CaskaydiaCove NF) попадают в установленную систему автоматически —
отдельно их копировать не нужно. При загрузке прошивка запускает syslinux с
раздела `KOSBOOT`, syslinux загружает ядро и initramfs, а `/init` находит
`KOSDATA` по метке (на любом диске, не только `/dev/vda`) и монтирует его
как `/persist`. В меню загрузчика три режима: `kos` (графический рабочий
стол), `tui` (текстовый рабочий стол) и `minimal` (консоль).

Бета собирается тем же конвейером: `build/build-beta.ps1` берёт версию из
`VERSION` (`0.2.0-beta`) и кладёт в `build/out` образ
`kOS-beta-initramfs.cpio.gz`, ISO `kOS-beta.iso`, копию ядра
`kOS-beta-vmlinuz`, контрольную сумму `kOS-beta.sha256`, файл версии
`kOS-beta.version`, описание сборки `kOS-beta-build.txt` и общий
`SHA256SUMS`. Версия и метаданные записываются в образ как
`/etc/kos/version` и `/etc/kos/build` и показываются командой `kos info`.
Обычный `build/build-alpha.ps1` продолжает собирать alpha как раньше; с
флагом `-Beta` он также умеет собрать beta-initramfs.

## Проверка

- `tests/` (`sh tests/run-tests.sh`) — лёгкие автотесты без QEMU: скрипты,
  старые шаблоны Waybar без пиксельных маркеров, генератор обоев (пиксельное
  светило и отсутствие размытия), реестр приложений, `kos-shortcuts` и
  гигиена репозитория;
- `build/graphical-test.ps1` — загрузка alpha в QEMU, скриншоты, отправка
  клавиш и кликов, хвост serial-лога;
- `build/iso-test.ps1` — проверка ISO (BIOS и UEFI);
- `build/install-test.py` — установка на диск и загрузка с него;
- `build/test-boot.ps1` — быстрая проверка текстовых режимов.

## Экспериментальное ядро

`kernel/` — отдельное ядро на Rust (не связано с Linux-образом kOS): multiboot,
VGA-текст, serial, клавиатура, PIC/PIT, paging, аллокатор, ramfs,
планировщик, сеть (e1000, ARP, IPv4, ICMP, DHCP, UDP, TCP-клиент, DNS), диск
ATA PIO и FAT32 (`mkdir`/`rmdir`/`mv`, `cd /disk`), процессы и сигналы
(`fork`, `exec`, `waitpid`, job control, 13 сигналов, `Ctrl+C`), ACPI
(`RSDP`/`RSDT`/`FACP`/`DSDT`, `_S5`, reset), пользовательская память
(`brk`/`mmap`/`munmap`), shell со 148 командами. В milestone 9 добавлен
графический режим: VBE-фреймбуфер 1024x768x32, шрифт 8x16 с кириллицей,
верхняя панель с часами RTC, окно-терминал 80x25, PS/2-мышь и переключение
в текст по `F1`/`text`/`gfx off` с fallback в VGA-текст. В milestone 10
добавлены copy-on-write `fork`, demand-zero страницы для `brk`/`mmap` и
системный вызов `mprotect`; версия ядра — `0.10`. Сейчас ядро прошло
milestone 10, работа над следующими вехами продолжается (планы и текущее
состояние — в `kernel/README.md`, раздел «Что дальше»). Сборка —
`kernel/build.ps1`, запуск — `kernel/run.ps1`; скриншоты и логи — в
`kernel/docs/`.
