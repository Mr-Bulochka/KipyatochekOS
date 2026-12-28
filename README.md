# kOS (KipyatochekOS)

kOS — это небольшой самодельный дистрибутив Linux. Он реально загружается в
виртуальной машине: есть ядро, своя система запуска, текстовый рабочий стол и
графический рабочий стол в тёплых кофейных цветах. Внутри есть браузер на
базе Chromium, который называется kOSb.

Это первая альфа-версия. Она сделана для интереса и экспериментов, а не для
серьёзной работы.

![Главный экран kOS](build/out/gfx77-2.png)

## Что умеет

- Загружается как обычная Linux-система в QEMU (портативный, без прав
  администратора).
- Есть три режима: графический рабочий стол, текстовый рабочий стол и просто
  консоль.
- В графическом режиме работают окна, терминал, файловый менеджер, музыка,
  системный монитор и браузер.
- Есть игры: своя «kOS Snake» на SDL2 (клавиатура, мышь, звук), Nethack
  в терминале и пасхалки — Doom и «Косынка» (см. «Игры и пасхалки»).
- Есть меню по `Super+Space`, панель сверху, боковое меню, док внизу и семь
  рабочих столов (седьмой — для игр).
- Тема сама меняется по местному времени: утром и днём — тёплая кофейная
  палитра и солнце над волнами, вечером — закат, ночью — синяя палитра с
  луной. Обои — 24 кадра на каждый час.
- Настройки (тема, пресеты, счётчик загрузок) сохраняются на отдельном
  диске и не пропадают после перезагрузки.
- Спрятана пасхалка: оригинальный Doom 1993 года (ищите в настройках).
- Можно собрать ISO и записать на флешку.

## Какие команды есть

В alpha-образе собрано больше тысячи команд (с учётом апплетов busybox).
Полноценные пакеты Alpine ставятся в `/bin`, `/sbin`, `/usr/bin` и
`/usr/sbin` и перекрывают одноимённые апплеты busybox, поэтому `ls`, `grep`,
`tar`, `ps`, `ip` и другие команды — это полноценные версии из пакетов
Alpine, а не упрощённые встроенные команды.

Основные группы:

- **Файлы и текст:** `ls`, `cp`, `mv`, `rm`, `mkdir`, `find`, `grep`, `sed`,
  `awk`, `diff`, `patch`, `tar`, `gzip`, `bzip2`, `xz`, `zstd`, `zip`,
  `unzip`, `less`, `nano`, `vim`, `mc`.
- **Процессы и система:** `ps`, `top`, `htop`, `free`, `uptime`, `kill`,
  `killall`, `pstree`, `lsof`, `strace`, `sysctl`, `watch`, `iostat`,
  `mpstat`, `pidstat`, `sar`.
- **Сеть:** `ip`, `ifconfig`, `netstat`, `ss`, `route`, `ping`, `traceroute`,
  `dig`, `nslookup`, `host`, `curl`, `wget`, `nc`, `socat`, `ssh`, `scp`,
  `sftp`, `sshd`, `tcpdump`, `ethtool`, `iwconfig`, `brctl`, `whois`.
- **Диски и файловые системы:** `fdisk`, `parted`, `lsblk`, `blkid`,
  `mkfs.ext4`, `e2fsck`, `resize2fs`, `tune2fs`, `mkfs.vfat`, `fsck.fat`,
  `mkfs.exfat`, `mkfs.f2fs`, `mkfs.btrfs`, `mkfs.xfs`, `mksquashfs`,
  `mount`, `umount`, `swapon`, `cryptsetup`, `mdadm`, `lvm`, `smartctl`,
  `hdparm`.
- **Пользователи и права:** `useradd`, `usermod`, `passwd`, `groupadd`,
  `su`, `sudo`, `chown`, `chmod`, `chroot`.
- **Разработка и инструменты:** `git`, `python3`, `bash`, `zsh`, `tmux`,
  `screen`, `openssl`, `sqlite3`, `jq`, `tree`, `file`, `bc`, `which`,
  `dialog`, `lspci`, `lsusb`.
- **Команды kOS:** `kos`, `kos-install`, `kos-fetch`, `kos-sys`, `kos-files`,
  `kos-music`, `kos-settings`, `kos-theme`, `kos-preset`, `kos-selftest`.

Примеры:

```
ls -la /etc
grep -r "kOS" /etc/kos
find /usr/bin -name "python*"
tar -czf /tmp/home.tar.gz /root
ps aux | grep sway
ip addr show
ping -c 3 1.1.1.1
dig example.com
curl -I https://example.com
python3 --version
git --version
vim /etc/profile
htop
```

## Как запустить

Для запуска нужен QEMU и уже собранные образы в `build\out`. Готовые образы
(ядро, initramfs, ISO) в репозиторий не кладутся — они большие, их нужно
собрать самому (см. «Как собрать заново»).

QEMU ожидается в папке `D:\Tools\qemu`. Путь прописан в четырёх скриптах:
`build\run-kos.ps1`, `build\graphical-test.ps1`, `build\iso-test.ps1`,
`build\test-boot.ps1` — поменяй его там, если QEMU лежит в другом месте.

Графический рабочий стол:

```powershell
build\run-kos.cmd
```

Текстовый рабочий стол:

```powershell
build\run-kos-tui.cmd
```

Просто консоль:

```powershell
build\run-kos-minimal.cmd
```

Выход из QEMU: в текстовом режиме — `Ctrl+A`, потом `X`; в графическом
просто закрой окно QEMU.

## Как собрать заново

Для сборки нужны Python 3 с пакетами из `build\requirements.txt` (Pillow и
pycdlib), 7-Zip (им распаковываются модули ядра из `modloop-virt`), интернет
(скрипт `build\apkfetch.py` качает пакеты Alpine) и папка `build\cache` с
файлами `busybox`, `vmlinuz-virt`, `modloop-virt` и `syslinux.zip`. Эти файлы
в репозиторий не входят, их нужно положить в `build\cache` самому.

```powershell
python -m pip install -r build\requirements.txt
powershell -ExecutionPolicy Bypass -File build\build-alpha.ps1
```

После сборки в `build\out` появятся:

- `kOS-alpha-initramfs.cpio.gz` — система, которая грузится в память;
- `vmlinuz` — ядро;
- `kOS-initramfs.cpio.gz` — маленький initramfs для текстового режима;
- `persist.img` — диск на 512 МБ для сохранения настроек.

ISO собирается отдельно:

```powershell
python build\mkiso.py
```

Получится `build\out\kOS-alpha.iso`. Для загрузчика берётся пакет `syslinux`
из `build\pkgs` (версия 6.04, с `linux.c32` для больших initramfs); если его
нет, используется `build\cache\syslinux.zip`. Если в загрузчике есть UEFI-часть,
ISO будет грузиться и через BIOS, и через UEFI; если нет — только через BIOS.

Писать ISO на флешку можно через Rufus (режим DD) или командой `dd`.

Проверить установку на диск целиком (загрузка ISO, `kos install`, загрузка с
диска в BIOS и UEFI, проверка `/persist`) можно так:

```powershell
python build\install-test.py --stage all
```

Скриншоты и логи появятся в `build\out` (`installed-1.png`,
`installed-uefi-1.png`, `install-serial.log` и другие).

## Установка на диск

kOS можно установить на диск или флешку. Установщик уже входит в alpha-образ.

1. Загрузите kOS с ISO (или с флешки, записанной из ISO). В QEMU загрузка с
   ISO может занять пару минут: initramfs большой и читается с CD-ROM медленно.
2. Откройте консоль или терминал и выполните:

```
kos install
```

Можно сразу указать диск:

```
kos install --disk /dev/vda
```

3. Выберите диск из списка, прочитайте предупреждение и введите `ДА`.
4. Дождитесь сообщения «Готово!» и перезагрузитесь:

```
kos reboot
```

5. В QEMU запускайте систему уже без `-kernel` и `-initrd`, с установленным
   диском:

```powershell
D:\Tools\qemu\qemu-system-x86_64.exe -m 4096 -drive file=install-test.img,format=raw,if=virtio
```

Для alpha нужно не меньше ~3,5 ГБ памяти: initramfs распаковывается в память,
и при 2 ГБ он не помещается целиком.

Что происходит при установке:

- диск размечается (таблица MBR) и форматируется в FAT32;
- создаются два раздела:
  - `KOSBOOT` (обычно 1 ГБ) — загрузчик syslinux, ядро `/boot/vmlinuz`,
    initramfs `/boot/initrd.gz` и UEFI-загрузчик `/EFI/BOOT/BOOTX64.EFI`;
  - `KOSDATA` (всё остальное место) — раздел `/persist`: тема, пресеты,
    счётчик загрузок;
- ставится загрузчик syslinux для BIOS (MBR) и, если в пакете есть
  `syslinux.efi`, загрузчик для UEFI;
- настройки с текущего `/persist` (если он есть) переносятся на новый раздел;
- в меню загрузчика можно выбрать режим: `kos` (графический рабочий стол),
  `tui` (текстовый рабочий стол) или `minimal` (консоль).

Ограничения:

- установщик работает в alpha-образе: ему нужны `parted`, `mkfs.vfat`,
  `syslinux`, `mtools` и другие утилиты из alpha;
- ядро и initramfs берутся с загрузочного носителя (ISO или флешки). Если
  запустить alpha через `-kernel`/`-initrd` без ISO, установщик не найдёт
  источник и попросит указать его через `kos install --source /dev/sr0`;
- система по-прежнему загружается в память (initramfs): на диск ставятся
  загрузчик, ядро, initramfs и `/persist`, а не отдельный корень Linux;
- BIOS- и UEFI-загрузка проверены в QEMU (UEFI — через OVMF); на реальном
  железе загрузка зависит от прошивки;
- все данные на выбранном диске стираются без возможности восстановления.

## Управление в графическом режиме

Основная клавиша — `Super` (Win/Cmd). Мышь работает как обычно: клики по
сайдбару, доку, верхней панели и меню, а `Super+ЛКМ` и `Super+ПКМ` двигают и
меняют размер окон.

| Клавиши | Что делают |
|---------|------------|
| `Super+Return` | открыть терминал |
| `Super+B` | открыть браузер kOSb |
| `Super+E` | файловый менеджер |
| `Super+M` | музыка |
| `Super+S` | системный монитор |
| `Super+G` | меню игр |
| `Super+G` | меню игр |
| `Super+Space` | меню разделов |
| `Super+Q` | закрыть окно |
| `Super+Shift+Q` | закрыть графический рабочий стол и вернуться в текстовый |
| `Super+F` | полноэкранный режим |
| `Super+1..7` | переключить рабочий стол |
| `Super+Shift+1..7` | перенести окно на другой стол |
| `Super+Tab` | следующее окно |
| `Super+Shift+Tab` | предыдущее окно |
| `Super+H/J/K/L` | фокус на окно влево/вниз/вверх/вправо |
| `Super+Shift+H/J/K/L` | перенести окно влево/вниз/вверх/вправо |
| `Super+Shift+Space` | плавающее окно |
| `Super+Shift+T/S/D` | раскладка: вкладки / стопка / обычная |
| `Super+R` | перечитать настройки |
| `Super+ЛКМ` | перетащить окно |
| `Super+ПКМ` | изменить размер окна |

В меню по `Super+Space` пункты выбираются цифрами `1`..`9`, закрыть — `q`.

## Игры

В kOS есть своя небольшая игра **kOS Snake** (змейка на SDL2) и классический
**Nethack** в терминале. Открыть меню игр можно по `Super+G`, через пункт «Игры»
в меню `Super+Space` (цифра `6`) или кнопкой с геймпадом в боковой панели и доке.
Игры открываются на седьмом рабочем столе `7:games` (`Super+7`).

Управление в kOS Snake:

| Клавиши / мышь | Что делают |
|----------------|------------|
| стрелки или `WASD` | поворот змейки |
| мышь | змейка поворачивает к курсору |
| ЛКМ | плыть к клику; после проигрыша — начать заново |
| `Space` или ПКМ | пауза |
| `R` или `Enter` | начать заново |
| `Esc` | выход |

Счёт растёт на 10 за каждую еду, скорость постепенно увеличивается. Рекорд
сохраняется на диске `/persist/snake.best` и переживает перезагрузку.

Что добавлено в систему для игр:

- SDL2 (`sdl2`, `sdl2_image`, `sdl2_mixer`, `sdl2_ttf`);
- Vulkan: `vulkan-loader`, `mesa-vulkan-swrast` (lavapipe — программный
  Vulkan), `mesa-vulkan-virtio` (Venus для `virtio-gpu-gl`), `mesa-vulkan-intel`
  (для реальных видеокарт Intel), `vulkan-tools` (`vulkaninfo`);
- звук: `alsa-lib`, `alsa-utils`, `alsa-ucm-conf`, `alsa-topology-conf`;
- ввод: `libevdev`, `evtest`, `linuxconsoletools` (геймпады через evdev);
- игра в терминале: `nethack`.

Честно о производительности: в QEMU графика рисуется программно (Mesa
llvmpipe / lavapipe), поэтому 2D-игры на SDL2 и браузерные игры в kOSb
работают, а тяжёлые 3D-игры не пойдут. `run-kos.ps1` пробует включить
`virtio-gpu-gl-pci` (virgl/OpenGL) с `-display gtk,gl=on`, но на проверенном
QEMU 11.1 под Windows гость всё равно получает llvmpipe: реального
GPU-ускорения в Windows-QEMU нет, а если OpenGL-режим не запустится, скрипт
откатится на `virtio-gpu-pci`. В headless-тесте с VNC (`graphical-test.ps1`)
используется `virtio-gpu-pci` (или `-Gl` с `egl-headless`). Звук идёт через
QEMU `intel-hda` → DirectSound хоста, внутри гостя — ALSA.

Собрать игру заново: `build\build-snake.ps1` (или `rust/build-snake.sh`).
Исходник — `rust/kos-snake/src/main.rs`, готовый бинарник —
`rootfs-gfx/usr/bin/kos-snake`. Он собирается под musl и линкуется с
системными `libSDL2-2.0.so.0` и `libSDL2_ttf-2.0.so.0`; скрипт
`rust/build-snake.py` сам достаёт musl и SDL2 из скачанных пакетов
`build/pkgs`, поэтому ставить SDL2-заголовки на хост не нужно.

Проверить, что доступно в системе, можно командой `kos-games-check` в
терминале: она показывает GPU/DRM, Vulkan-устройства, звуковые карты и
устройства ввода.

## Управление в текстовом режиме

| Клавиша | Что делает |
|---------|------------|
| `1`..`6` | разделы: Дом, Терминал, Файлы, kOSb, Настройки, Система |
| `:` | ввести команду |
| `q` | выйти в консоль |

Примеры команд:

```
kos info
kos preset list
kos preset apply pentest
kos theme alert
kos coffee
kos selftest
```

## Игры и пасхалки

- **«Косынка»** (Klondike Solitaire) — пасьянс на SDL2 в тёплой палитре kOS.
  В настройках (`kos-settings`) нажмите `k` — появится спрятанный пункт
  «Косынка». Включите его: в сайдбаре появится ярлык с пиксельной иконкой,
  выбор сохранится в `/persist` и переживёт перезагрузку. Клик по ярлыку
  запускает игру на весь экран (`app_id kos-solitaire`). Исходник —
  `games/solitaire/`, сборка — `games/solitaire/build.ps1` (или `build.sh`).
  Управление: мышь (перетаскивание, двойной клик — в дом) и клавиатура
  (`←→` — выбор зоны, `↑↓` — карта в столбце, `1–7` — столбцы, `8` — колода,
  `9` — сброс, `0` — дом, `Enter`/`Пробел` — взять/положить, `N` — новая игра,
  `U` — отмена, `A` — автосбор, `Esc` — выход). Включить можно и из
  терминала: `kos solitaire on`.

- **Doom (1993)** — оригинальная shareware-версия как пасхалка. Где-то в
  настройках спрятан портал в 1993 год: тот, кто помнит код бессмертия из
  классического Doom, откроет секретный раздел и включит пасхалку. После
  этого в сайдбаре рядом с Домом, Терминалом, Файлами, Браузером,
  Настройками и Корзиной появляется пиксельный Doomguy, а клик по нему
  запускает Doom на весь экран. Подсказка: Настройки → «секретный раздел
  (не нажимать)» → код из пяти букв. Настройка хранится в `/persist/doom`
  и переживает перезагрузку.

## Тема «день/ночь»

Графический рабочий стол сам меняет оформление по местному времени.
Палитра плавно перетекает между дневной и ночной, а обои — один из 24
заранее нарисованных кадров на каждый час: солнце поднимается над волнами
утром, проходит по небу днём, садится вечером, а ночью его сменяет луна.

За это отвечает демон `kos-daynight` (запускается из Sway). Он раз в
20 секунд смотрит на время, пишет `/run/kos/theme.env`, цвета Sway
(`/run/kos/sway-colors.conf`), CSS Waybar (`/run/kos/waybar/`) и конфиги
foot (`/run/kos/foot/`), меняет обои через `wbg` и перезагружает панели,
Sway и foot. Настройки по умолчанию лежат в `/etc/kos/theme.conf`,
пользовательские — в `/persist/kos-theme.conf` (при первом запуске он
копируется из `/etc/kos/theme.conf` и сохраняется на диске `persist.img`).

Команды:

```sh
kos daynight status                 # режим, фаза, цвета, обои
kos daynight mode auto|day|night|off
kos daynight timezone Asia/Yekaterinburg   # или +05:00
kos daynight set day_accent '#e0a97a'      # любой цвет палитры
kos daynight get day_accent
kos daynight list
kos daynight reset [ключ]
kos daynight hour 19                # подмена часа для теста/скриншотов
kos daynight apply                  # применить настройки сейчас
```

То же самое доступно через `kos theme auto|day|night|off` и старые
пресеты `mint`, `dark`, `alert`; текстовое меню — `kos-theme`.

Ключи конфига: `mode` (`auto`, `day`, `night`, `off`), `timezone`,
`hour` (0..23 или `auto`), цвета `day_bg`, `day_panel`, `day_border`,
`day_accent`, `day_text`, `day_muted`, `night_*`, `sun_morning`,
`sun_evening`, `moon` в формате `#rrggbb`. При `mode=day` всегда
дневная палитра, при `mode=night` — ночная, при `mode=off` смена по
времени выключена — всегда дневная палитра и обои полудня.

Для скриншотов в QEMU можно задать параметры ядра:
`kos.theme.hour=19`, `kos.theme.mode=night`, `kos.theme.tz=+05:00`.
Они действуют как значение по умолчанию на загрузку; команды
`kos daynight ...` их перекрывают.

Ограничения: 24 кадра обоев рисуются на этапе сборки из стандартной
палитры (`build/gen_wallpaper.py`), поэтому смена цветов через
`kos daynight set` меняет интерфейс, но не перекрашивает солнце и
волны. Пользовательские цвета влияют на Waybar, Sway, foot, `kos-dash`,
`kos-sys`, `kos-menu`, `kos-fetch` и остальные виджеты.

## Документация

- [docs/customization.md](docs/customization.md) — как настроить kOS под себя:
  тема и цвета, обои, горячие клавиши, меню, игры, установка на диск.
- [docs/architecture.md](docs/architecture.md) — как устроена система: цепочка
  загрузки, что где лежит, как собираются образы.

## Как это устроено

Основа — ядро Linux от Alpine (`vmlinuz-virt`) и часть пакетов оттуда же:
Chromium, Mesa, шрифты, терминал, панели, а также базовый набор консольных
утилит (coreutils, util-linux, findutils, grep, sed, gawk, tar, архиваторы,
редакторы, сетевые и дисковые утилиты, python3, git и другие). Скрипт
`build/apkfetch.py` скачивает нужные пакеты в `build/pkgs`. При загрузке
`init` создаёт ссылки на апплеты busybox только для тех команд, которых нет
в полноценных пакетах. Звук: в системе есть ALSA (`alsa-lib`, `alsa-utils`),
QEMU отдаёт гостю `intel-hda` (`hda-duplex`), кнопки громкости в Sway
работают через `amixer`.

Поверх ядра лежит свой корень системы:

- `rootfs/` — то, что нужно для загрузки и текстового режима: `init`,
  консольные утилиты, пресеты, анимация загрузки;
- `rootfs-gfx/` — графический слой: настройки Sway, панели, меню, скрипты
  `kos-dash`, `kos-menu` и другие, ASCII-чашка.

Утилита `kos-fetch` (сбор информации о системе для панели) написана на Rust.
Исходник лежит в `rust/kos-fetch/`, собирается в статический бинарник под
Linux командой `build\build-rust.ps1` или `rust/build.sh`.

Игра «Косынка» тоже написана на Rust и рисует через SDL2 (пакет `sdl2` из
Alpine). Исходник лежит в `games/solitaire/`, бинарник —
`rootfs-gfx/usr/bin/kos-solitaire`. Собрать заново:
`powershell -File games\solitaire\build.ps1` (или `games/solitaire/build.sh`).

Пасхалка Doom собрана из исходников [doomgeneric](https://github.com/ozkl/doomgeneric)
(оригинальный код Doom, GPLv2) через `zig cc` под `x86_64-linux-musl` и
работает через SDL2. Исходники, заголовки SDL2 и скрипты сборки лежат в
`games/doom/`, бинарник — `rootfs-gfx/usr/bin/doom`, WAD —
`rootfs-gfx/usr/share/doom/doom1.wad`. Пакеты `sdl2`, `sdl2_mixer` и
`sdl2_net` добавлены в `build/apkfetch.py`.

Образы собираются скриптами на Python:

- `build/mkcpio.py` — собирает `initramfs`;
- `build/mkiso.py` — собирает ISO;
- `build/mkfat.py` — делает диск для сохранения настроек.

Картинки и ассеты рисуются кодом: `build/gen_cup.py` (чашка),
`build/gen_wallpaper.py` (24 кадра обоев), `build/gen_ui_assets.py`
(иконки), `build/gen_teapot.py` (чайник на загрузке),
`build/gen_theme_assets.py` (шаблоны Waybar из палитры). Общая палитра и
расчёт времени суток для сборки — в `build/kos_theme.py`.

Проверка идёт в QEMU: `build/graphical-test.ps1` и `build/iso-test.ps1`
запускают систему, снимают скриншоты через монитор QEMU (`build/mon.py`) и
печатают конец системного лога. Смотреть скриншоты и лог всё равно нужно
глазами.

Браузер kOSb лежит в `kosb/`. Это портативный Chromium со своей стартовой
страницей, профилем и расширением. Расширение умеет блокировать рекламу и
трекеры, искать по странице (`/`), включать режим читалки (`R`) и тёмную
тему для сайтов (`D`), управлять вкладками (`J`/`K`, `t`, `x`) и открывать
ссылки с клавиатуры (`f`). Стартовая страница — быстрый поиск и плитки
закладок. Сам Chromium в репозиторий не входит: его нужно положить в
`kosb/runtime/chrome-win`. Подробности — в `kosb/README.md`.

## Эксперимент: своё ядро на Rust

В папке `kernel/` лежит отдельный эксперимент — маленькое ядро на Rust,
написанное с нуля. Оно не заменяет Linux в альфе, а живёт своей жизнью:
грузится в QEMU, выводит текст на экран и в COM-порт, читает клавиатуру и
понимает 127 команд: файлы и каталоги в памяти (`ls`, `cd`, `mkdir`, `cp`,
`mv`, `rm`, `tree`, `find`, `cat`, `head`, `tail`), текст и хеши (`grep`,
`sed`, `sort`, `uniq`, `cut`, `tr`, `hexdump`, `base64`, `md5sum`, `sha256sum`),
математику (`calc`, `seq`, `rand`, `base`, `factor`, `gcd`), систему (`uptime`,
`mem`, `ps`, `kill`, `date`, `cpuid`, `color`, `beep`, `reboot`, `shutdown`) и
всякое для души (`cowsay`, `coffee`, `fortune`, `banner`). В shell есть
аргументы, кавычки, переменные, пайпы `|`, редиректы `>`/`>>`/`<`, алиасы и
история.

Что уже есть: загрузка через multiboot, текстовый режим VGA, serial-порт,
PS/2-клавиатура через прерывания, PIC и таймер PIT на 100 Гц, страничная
память, аллокатор кучи, файловая система в памяти (ramfs с каталогами),
кооперативный планировщик задач, своя GDT/IDT и обработчики исключений.

Чего пока нет: сети, дисковых драйверов, многозадачности с вытеснением,
пользовательских программ и полноценной файловой системы.

Запуск:

```powershell
cd kernel
.\build.ps1
.\run.ps1
```

Подробности — в `kernel/README.md`.

## Что пока не сделано

- Система по-прежнему грузится в память (initramfs). Установщик `kos install`
  уже ставит на диск загрузчик, ядро, initramfs и раздел `/persist`, но
  отдельного корня Linux на диске пока нет.
- kOSb — это Chromium с оформлением и настройками, а не переписанный с нуля
  браузер.
- В QEMU графика рисуется программно (llvmpipe/lavapipe) и работает медленнее,
  чем на настоящем компьютере; тяжёлые 3D-игры не пойдут. `virtio-gpu-gl-pci`
  (virgl) на проверенном QEMU 11.1 под Windows ускорения не дал — гость всё
  равно остаётся на llvmpipe.
- ISO собирается, но на реальной флешке и на разных компьютерах пока
  проверен мало. На некоторых прошивках может понадобиться режим
  совместимости (CSM/Legacy).
- Без прав администратора QEMU работает медленнее.

## Скриншоты

- `build/out/gfx77-2.png` — главный экран утром;
- `build/out/gfx81-night.png` — главный экран ночью (лунная палитра);
- `build/out/gfx78-2.png` — меню по `Super+Space`;
- `build/out/gfx82-doom.png` — пасхалка Doom;
- `build/out/gfx83-solitaire.png` — пасьянс «Косынка»;
- `build/out/gfx84-games.png` — kOS Snake;
- `build/out/gfx31-5.png` — браузер kOSb (старая версия, другие цвета);
- `build/out/gfx32-2.png` — терминал (старая версия, другие цвета).

## Структура проекта

```
kOS/
├── rootfs/        # загрузка, init, текстовый режим
├── rootfs-gfx/    # графический рабочий стол
├── build/         # сборка образов, запуск и тесты в QEMU
├── games/         # игры kOS (косынка, doom)
├── rust/          # утилиты и игра на Rust (kos-fetch, kos-snake)
├── kernel/        # экспериментальное ядро на Rust
├── kosb/          # браузер kOSb
└── concept/       # первые наброски
```

## Лицензия и благодарности

Код проекта распространяется по лицензии PolyForm Noncommercial 1.0.0 (файл
`LICENSE`): пользоваться, менять и распространять можно в некоммерческих целях,
продавать и использовать в бизнесе — нельзя.

- ASCII-чашка «Cup of coffee» взята с
  [texteditor.com/gallery/food](https://texteditor.com/gallery/food/#art-coffee),
  автор TextEditor.com, лицензия CC BY 4.0.
- Doom и doomgeneric — id Software и ozkl, лицензия GNU GPL v2; `doom1.wad` —
  свободно распространяемый shareware-выпуск.
- Ядро и пакеты — из Alpine Linux, со своими лицензиями.
