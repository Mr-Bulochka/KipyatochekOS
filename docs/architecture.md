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
4. Sway запускает Waybar (верхняя панель, сайдбар, док), `kos-dash`
   (чашка, имя, цитата), `kos-fetch` (сводка о системе), `kos-sys`
   (монитор), `kos-arrange` (расстановка окон), `kos-daynight` (тема по
   времени суток) и, если включено, kOSb.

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
  etc/kos/waybar/       верхняя панель, сайдбар, док
  etc/kos/theme.conf    палитра «день/ночь» по умолчанию
  etc/kos/wallpapers/   24 кадра обоев (по часу)
  etc/kos/ascii/        ASCII-чашка
  etc/kosb/             стартовая страница и расширение kOSb
  usr/bin/kos-dash      центральный виджет (чашка, имя, цитата)
  usr/bin/kos-fetch     сводка о системе (Rust)
  usr/bin/kos-sys       системный монитор
  usr/bin/kos-menu      меню по Super+Space
  usr/bin/kos-daynight  тема по времени суток
  usr/bin/kos-settings  настройки (TUI)
  usr/bin/kos-solitaire пасьянс «Косынка» (Rust + SDL2)
  usr/bin/doom          оригинальный Doom (пасхалка)
  usr/bin/kos-snake     kOS Snake (Rust + SDL2)

rust/                   исходники утилит на Rust (kos-fetch, kos-snake)
games/                  исходники игр (solitaire, doom)
kernel/                 экспериментальное ядро на Rust
kosb/                   браузер kOSb (Chromium + расширение)
build/                  сборка образов, запуск и тесты в QEMU
docs/                   эта документация
```

## Сборка образов

- `build/apkfetch.py` — скачивает пакеты Alpine в `build/pkgs` по списку
  `ROOTS` и зависимостям;
- `build/build.ps1` — базовый initramfs (busybox, модули ядра, persist-диск);
- `build/build-alpha.ps1` — полный alpha-образ: базовый слой + пакеты +
  `rootfs/` + `rootfs-gfx/` + обои и ассеты;
- `build/mkcpio.py` — упаковка в cpio.gz (потоково, чтобы не держать образ
  в памяти);
- `build/mkiso.py` — ISO с syslinux (BIOS и UEFI);
- `build/mkfat.py` — диск `/persist` (FAT32);
- `build/gen_wallpaper.py`, `gen_cup.py`, `gen_ui_assets.py`,
  `gen_teapot.py`, `gen_theme_assets.py` — генераторы картинок и иконок.

## Проверка

- `build/graphical-test.ps1` — загрузка alpha в QEMU, скриншоты, отправка
  клавиш и кликов, хвост serial-лога;
- `build/iso-test.ps1` — проверка ISO (BIOS и UEFI);
- `build/install-test.py` — установка на диск и загрузка с него;
- `build/test-boot.ps1` — быстрая проверка текстовых режимов.

## Экспериментальное ядро

`kernel/` — отдельное ядро на Rust (не связано с Linux-альфой): multiboot,
VGA-текст, serial, клавиатура, PIC/PIT, paging, аллокатор, ramfs,
кооперативный планировщик, сеть (e1000, ARP, IP, ICMP), shell со 127+
командами. Сборка — `kernel/build.ps1`, запуск — `kernel/run.ps1`.
