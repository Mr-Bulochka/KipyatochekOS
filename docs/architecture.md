# Как устроен kOS

Коротко: kOS — это ядро Linux от Alpine, поверх которого лежит свой корень
системы со своими скриптами, рабочим столом и утилитами. Всё грузится в
память (initramfs), а настройки хранятся на отдельном диске `/persist`.

## Цепочка загрузки

1. Загрузчик (QEMU `-kernel`, syslinux с ISO или установленного диска)
   загружает ядро `vmlinuz` и `initramfs`.
2. `/init` (PID 1, busybox sh) выставляет `umask 077`, монтирует `/proc`,
   `/sys`, `/dev`, `/tmp` (tmpfs с `nodev,nosuid,noexec`), грузит модули
   ядра, поднимает `udev`, применяет харденинг sysctl (встроенный минимум и
   `/etc/sysctl.d/99-kos.conf`), ищет и монтирует `/persist`, настраивает
   сеть (DHCP), запускает `kos-firewall boot` в фоне, собирает кэши шрифтов и
   картинок, показывает анимацию загрузки `kos-boot` с канонической
   ASCII-чашкой и выбирает режим:
   - `alpha` — графический рабочий стол;
   - `tui` — текстовый рабочий стол;
   - `minimal` — чистая консоль.
3. В графическом режиме `/usr/bin/kos-session` поднимает D-Bus и Sway.
4. Sway запускает три окна Waybar (верхняя панель, левый сайдбар, нижний
   док), виджеты в окнах foot — `kos-dash` (чашка, имя, цитата), `kos-fetch`
   (сводка о системе) и `kos-sys` (монитор), — полосу ярлыков
   `kos-desktop --band`, а также `kos-arrange` (расстановка окон),
   `kos-window daemon` (кнопки свернуть/развернуть/закрыть в шапке активного
   окна, трей свёрнутых, скрытие виджетов `1:home` на стол `9:home-widgets`
   и возврат floating-геометрии после maximize), `kos-layout-watch`
   (индикатор раскладки в часах), `kos-daynight` (тема по времени суток,
   обои, панели и системный часовой пояс через `/etc/localtime` и
   `/etc/timezone`; он же запускает `kos-wallpaperd` для плавной анимации
   обоев), `kos-festive-auto` (таймер салюта 1 января в окне 00:00–00:02 по
   местному времени через `kos-newyear-lib`) и через 2 секунды
   `kos-festive boot` (обои праздничного
   режима, если он включён), и, если включено, kOSb. Меню (`kos-menu`),
   настройки (`kos-settings`) и календарь (`kos-cal`) — терминальные скрипты
   в окнах foot. Через 4 секунды после старта Sway запускает
   `kos-welcome --if-needed` (приветствие при первом входе), а
   `kos-login-start` блокирует экран при старте сессии, если задан пароль и
   включён `login_lock`. Подписи интерфейса берутся из
   `/usr/share/kos/i18n/*.tsv` через `/usr/bin/kos-lang-env` (язык —
   `/persist/kos-lang.conf` или `/run/kos/kos-lang.conf`, по умолчанию `ru`).
   Заголовки окон задаёт `kos-term` (`kOS — терминал`, `kOS — калькулятор`,
   `kOS — настройки`, `kOS — система`), а `kos-brand` собирает бренд-лок-ап
   из ASCII-чашки и пиксельной «Кружки >_» для `kos-welcome`, `kos-lock` и
   `kos-sysinfo`.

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
  etc/kos/sway/         конфиг Sway (клавиши, столы, правила окон, шапки)
  etc/kos/sway/lock.conf  блокировка Super+L и автозапуск swayidle
  etc/kos/layout.conf   раскладки us,ru, подписи EN,RU и сигнал Waybar
  etc/kos/screenlock.conf  автоблокировка, login_lock, запасной фон
  etc/kos/accessibility.conf  крупный шрифт, контраст, reduce_motion
  etc/kos/templates/waybar/  шаблоны Waybar (верхняя панель, сайдбар, док)
  etc/kos/waybar/       готовые панели по умолчанию (дневная палитра)
  etc/kos/theme.conf    палитра «день/ночь» по умолчанию
  etc/kos/wallpapers/   24 статичных кадра обоев 1920x1080 (по часу) с
                        пиксельными солнцем, луной и свечением; там же
                        anim/ (day.png, night.png, shimmer-00..15.png,
                        anim.json) для kos-wallpaperd и
                        kos-newyear-day.png / kos-newyear-night.png
  etc/kos/wallpaper.png дневной запасной кадр обоев
  etc/kos/kos-newyear-lock.png  новогодний экран блокировки 1920x1080
  etc/kos/ascii/        ASCII-арт (чашка для kos-dash, kos-fetch, kos-boot,
                        shrc и kos-brand)
  etc/kos/shrc          приветствие интерактивного shell с ASCII-чашкой
  etc/xdg/foot/         конфиги foot (терминал, dash, panel, menu, bar)
  usr/share/kosb/       стартовая страница kOSb (file://, PNG-спрайт)
  etc/apk/repositories, etc/apk/keys/kos@kipyatochek.rsa.pub  локальный
                        APK-репозиторий kOS и его публичный ключ
  usr/share/kos/repo/x86_64/  .apk и подписанный APKINDEX.tar.gz (kos-tools,
                        kos-games, kos-docs, kos-meta)
  usr/bin/kos-boot      загрузочная анимация с ASCII-чашкой (перекрывает
                        базовый чайник)
  usr/bin/kos-brand     ASCII-чашка, кружка >_ и бренд-лок-ап
  usr/bin/kos-dash      центральный виджет (чашка, имя, цитата)
  usr/bin/kos-fetch     сводка о системе (Rust)
  usr/bin/kos-sys       системный монитор
  usr/bin/kos-menu      меню по Super+Shift+M (окно foot)
  usr/bin/kos-sidebar   лаунчер окон в сайдбаре (текущий стол, 1:home)
  usr/bin/kos-window    кнопки окон в шапке, трей свёрнутых, скрытие виджетов
                        1:home и возврат floating-геометрии
  usr/bin/kos-sysinfo   «О системе» с бренд-лок-апом
  usr/bin/kos-layout-toggle, kos-layout-watch, kos-layout-get, kos-layout-lib
                        раскладка EN/RU и индикатор в часах
  usr/bin/kos-daynight  тема по времени суток, обои и панели
  usr/bin/kos-wallpaperd  плавные обои (layer-shell, 2 кадра/с)
  usr/bin/kos-welcome   приветствие первого входа (--if-needed)
  usr/bin/kos-screenlock, kos-lock, kos-login-start  экран блокировки
  usr/bin/kos-browser   запуск Chromium/kOSb (профиль, флаги, лог)
  usr/bin/kos-clock     часы верхней панели с текущей раскладкой
  usr/bin/kos-festive, kos-festive-auto  праздничный режим и таймер салюта
  usr/bin/kos-newyear-lib  общий TZ и окно салюта 00:00–00:02 для kos-festive*
  usr/bin/kos-salute, kos-newyear-art  окно салюта и PNG-спрайты (Rust + SDL2)
  usr/bin/kos-lang, kos-lang-env  язык интерфейса ru/en и функция t()
  usr/share/kos/i18n/   словари ru/en (*.tsv: common, menu, welcome, keys,
                        power, store, settings, security, waybar, lock, games,
                        dash)
  usr/share/kos/festive/  спрайты dash-newyear.png, welcome-newyear.png,
                        garland.png и salute/salute-00..11.png
  usr/bin/kos-settings  настройки (TUI)
  usr/bin/kos-cal       календарь (TUI, окно foot)
  usr/bin/kos-arrange*  расстановка плавающих окон на 1:home (включая полосу
                        ярлыков kos-desktop 537x190 в 160,40; resize до move,
                        повторный проход; скрытые на 9:home-widgets виджеты
                        не перекладывает)
  usr/share/kos/brand/  kos-mug-*.png, kos-mug.svg, kos-mug.xpm, kos-mug.ans и
                        README бренда ОС
  usr/bin/kos-desktop   полоса ярлыков рабочего стола (--band) и полный
                        пиксельный режим (Rust + SDL2)
  usr/bin/kos-settings-pixel, kos-cal-pixel  пиксельные приложения (не
                        запускаются в стандартном интерфейсе)
  usr/bin/kos-shortcuts, kos-launch, kos-open  реестр и ярлыки
  usr/share/kos/apps/   реестр приложений (*.desktop)
  usr/share/kos/icons/  пиксельные иконки ярлыков
  usr/share/fonts/kos/  шрифт «kOS Pixel»
  usr/bin/kos-solitaire, kos-snake, doom  игры и пасхалки
  usr/bin/kos-mines, kos-2048, kos-sudoku  терминальные игры
  usr/bin/kos-notes, kos-calc, kos-todo, kos-timer  приложения
  usr/bin/kos-screenshot, kos-clip, kos-volume, kos-brightness, kos-color,
          kos-fonts  медиа и системные утилиты
  usr/bin/kos-security, kos-firewall, kos-lock  безопасность
  usr/bin/kos-anon, kos-vault, kos-wipe, kos-passgen  анонимность
  usr/bin/kos-pentest, kos-recon, kos-lab, kos-netcheck  пентест и сети
  usr/bin/kos-hash, kos-strings, kos-hexdump, kos-forensics, kos-passaudit,
          kos-encrypt, kos-decrypt  форензика и пароли
  etc/kos/security.conf, firewall.conf  политика безопасности и фаервола
  etc/sysctl.d/99-kos.conf              харденинг ядра и сети
  etc/kos/anonymity/    шаблоны torrc и proxychains.conf
  usr/share/kos/apps-help/, games/, tools/, pentest/  встроенные справки и
                        словарь common-web.txt

rust/                   исходники на Rust (kos-fetch, kos-snake, kos-desktop
                        и др.)
games/                  исходники игр (solitaire, doom)
kernel/                 экспериментальное ядро на Rust (milestone 11)
kosb/                   браузер kOSb (лаунчер и стартовая страница для Chromium)
build/                  сборка образов, генераторы, запуск и тесты в QEMU
tests/                  автотесты скриптов, шаблонов, ярлыков и гигиены
docs/                   эта документация
```

Стандартный интерфейс: Sway запускает `kos-desktop --band` (полоса ярлыков
рабочего стола), терминальные `kos-menu`, `kos-settings`, `kos-cal`,
`kos-window` (кнопки в шапках окон, трей свёрнутых, скрытие ярлыков/виджетов
`1:home` при открытом окне и возврат геометрии), `kos-term` (заголовки окон),
`kos-layout-watch` (индикатор раскладки),
`kos-daynight`/`kos-wallpaperd` (тема, системный TZ и плавные обои),
`kos-welcome --if-needed` (первый вход) и модули Waybar (верхняя панель,
сайдбар-лаунчер `kos-sidebar`, нижний док). `kos-launch` запускает
приложения на текущем столе, не переключая воркспейс. Полный режим
`kos-desktop` и пиксельные `kos-settings-pixel`/`kos-cal-pixel` в нём не
запускаются; `kos-shortcuts render` умеет собирать нижний таскбар по
конфигу ярлыков.

## Сборка образов

- `build/apkfetch.py` — скачивает пакеты Alpine в `build/pkgs` по списку
  `ROOTS` и зависимостям (включая набор пентеста/white-hat: `nmap`,
  `masscan`, `arp-scan`, `ngrep`, `tcpflow`, `nethogs`, `iftop`, `sslscan`,
  `ffuf`, `aircrack-ng`, `ltrace`, `binutils`, `gdb`); `build-alpha.ps1`
  всегда запускает его, кэшированные пакеты не скачиваются заново;
- `build/build.ps1` — базовый initramfs (busybox, модули ядра, persist-диск);
- `build/build-alpha.ps1` — полный alpha-образ: базовый слой + пакеты +
  `rootfs/` + `rootfs-gfx/` + обои и ассеты анимации `anim/` (плавный фон с
  пиксельным светилом), новогодние спрайты (`gen_newyear.py`) и ассеты;
- `build/build-beta.ps1` — бета-образ тем же конвейером (версия из `VERSION`):
  `kOS-beta-initramfs.cpio.gz`, `kOS-beta.iso`, `kOS-beta-vmlinuz`,
  `kOS-beta.sha256`, `kOS-beta.version`, `kOS-beta-build.txt` и общий
  `SHA256SUMS`; с флагом `-Newyear` собирает новогоднее издание (метка
  `newyear`, `kOS-newyear.*`) и временно пишет
  `rootfs-gfx/etc/kos/festive.conf` с `enabled=1`;
- `build/mkrelease.py`, `build/release-github.ps1` — метаданные релиза,
  проверка контрольных сумм и публикация GitHub-релиза (порядок — в
  `docs/release.md`);
- `build/mkcpio.py` — упаковка в cpio.gz (потоково, чтобы не держать образ
  в памяти);
- `build/mkiso.py` — ISO с syslinux (BIOS и UEFI);
- `build/mkfat.py` — диск `/persist` (FAT32);
- `build/gen_wallpaper.py`, `gen_newyear.py`, `gen_ui_assets.py`,
  `gen_theme_assets.py`, `gen_cup.py`, `gen_teapot.py` — генераторы
  24 статичных кадров и ассетов анимации обоев 1920x1080 (`anim/day.png`,
  `night.png`, `shimmer-00..15.png`, `anim.json`) с пиксельными солнцем,
  луной и свечением, новогодних спрайтов и обоев (`kos-newyear-*.png`,
  `kos-newyear-lock.png`), иконок Nerd Font (`kos-icons`), шаблонов Waybar,
  ASCII-чашки (в графической сборке `kos-boot` показывает её вместо
  загрузочного чайника) и бренд-ассетов `assets/brand/`;
- `build/kos_repo.py` — локальный APK-репозиторий (`kos-tools`, `kos-games`,
  `kos-docs`, `kos-meta`, подписанный `APKINDEX.tar.gz`, публичный ключ);
- `build/gen_pixel_icons.py`, `gen_pixel_font.py` — ассеты пиксельного
  слоя (иконки и шрифт «kOS Pixel»);
- `rust/build-desktop.py`, `build-menu.py`, `build-cal.py`,
  `build-settings.py`, `build-newyear-art.py` — сборка приложений и
  `kos-newyear-art` (Rust + SDL2).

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
`kos-cal`, `kos-window`, `kos-sidebar`, `kos-layout-*`, `kos-wallpaperd`,
`kos-welcome`, `kos-screenlock`, панели Waybar, статичные кадры и ассеты
анимации обоев 1920x1080, шрифт CaskaydiaCove NF) попадают в установленную
систему автоматически —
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
  шаблоны Waybar (включая гирлянду `@FESTIVE_GARLAND@`, модули
  `custom/festive-*`, подписи из `waybar.tsv` и наличие `kos-festive` /
  `kos-salute`), генератор обоев (пиксельное светило и отсутствие
  размытия), реестр приложений, `kos-shortcuts` и гигиена репозитория;
- `build/graphical-test.ps1` — загрузка alpha в QEMU, скриншоты, отправка
  клавиш и кликов, хвост serial-лога;
- `build/iso-test.ps1` — проверка ISO (BIOS и UEFI);
- `build/install-test.py` — установка на диск и загрузка с него;
- `build/test-boot.ps1` — быстрая проверка текстовых режимов;
- QEMU-скриптам нужно не меньше 8 ГБ RAM (по умолчанию 8192 МБ): initramfs с
  Wi-Fi прошивками занимает в памяти ~3,5 ГБ, при 4 ГБ графика не стартует;
- проверка вручную в гостевой системе: `kos-festive status`,
  `kos-festive on`/`off`, `kos-festive-auto --check` и `--window`,
  `kos-lang get`, `kos-lang set en`/`ru`, `kos-layout-get`,
  `kos-wallpaperd --status`, `kos-window status`, `kos-screenlock status`,
  `kos-welcome --status`, `date` и `kos-clock` (общий TZ), `kos-brand check`,
  `kos-brand lockup`, `apk update` и `apk add --no-network kos-meta`
  (локальный репозиторий kOS).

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
системный вызов `mprotect`. В milestone 11 добавлены пользовательские
сокеты (syscall'ы 34–43 `socket`/`bind`/`listen`/`accept`/`connect`/`send`/
`recv`/`sendto`/`recvfrom`/`shutdown`), TCP-сервер и несколько соединений,
UDP, `read`/`write` на сокетах, блокирующие вызовы с `EINTR`, loopback
(работает и без NIC), статистика сокетов в `netstat`; демо `tcpdemo`,
`udpdemo`, `tcpclient`; версия ядра — `0.11`. Текущее состояние и
ограничения — в `kernel/README.md`. Сборка — `kernel/build.ps1`, запуск —
`kernel/run.ps1`; скриншоты и логи — в `kernel/docs/`.
