<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/png/logo-cup-256.png">
    <img src="assets/brand/png/logo-cup-dark-256.png" alt="kOS — пиксельная кружка >_" width="160" height="160" />
  </picture>
</p>

# kOS (KipyatochekOS)

kOS — это небольшой самодельный дистрибутив Linux. Он реально загружается в
виртуальной машине: есть ядро, своя система запуска, текстовый рабочий стол и
графический рабочий стол в тёплых кофейных цветах: плавные анимированные
обои с пиксельными солнцем, луной и свечением, панели Waybar со шрифтом
CaskaydiaCove NF (Nerd Font), окна с серверными шапками и кнопками, виджеты
рабочего стола в окнах foot и терминальное меню. Внутри есть браузер на базе
Chromium, который называется kOSb.

Это бета-версия 0.2.0-beta: система уже умеет то, что нужно для повседневного
эксперимента, но сделана для интереса и тестов, а не для серьёзной работы.

![Рабочий стол kOS днём](docs/screenshots/desktop-day.png)

![Новогодний рабочий стол kOS](docs/screenshots/desktop-newyear.png)

В релизе `v0.2.0-beta` два образа: `kOS-beta.iso` — обычная финальная бета и
`kOS-newyear.iso` — та же система с включённым новогодним режимом (гирлянда,
ёлка на буквах OS, снег, праздничный экран блокировки и салют 1 января в
00:00–00:02 по местному времени). Оба образа подписаны, контрольные суммы — в
`SHA256SUMS`.

Остальные скриншоты рабочего стола и приложений — в `docs/screenshots/` и на
сайте.

## Что умеет

- Загружается как обычная Linux-система в QEMU (портативный, без прав
  администратора).
- Есть три режима: графический рабочий стол, текстовый рабочий стол и просто
  консоль.
- В графическом режиме работают окна, терминал, файловый менеджер, музыка,
  системный монитор и браузер.
- Оформление в тёплой кофейной палитре: плавные анимированные обои 1920x1080
  (`kos-wallpaperd`, 2 кадра/с — волны медленно переливаются, солнце
  опускается и превращается в луну; 24 статичных кадра по часам остаются
  запасными для `wbg` и превью; само светило и свечение вокруг него
  нарисованы пиксельно, как деталь в стиле пиксельной версии), панели Waybar
  со шрифтом CaskaydiaCove NF (Nerd Font) и иконками, а также виджеты
  рабочего стола в окнах foot.
- Рабочий стол на `1:home`: в центре — ASCII-чашка, имя и цитата
  (`kos-dash`), справа сверху — карточка системы (`kos-fetch`), справа
  снизу — системный монитор (`kos-sys`). Всё это окна foot со штатной
  шапкой Sway и кнопками, которые перекрашиваются вместе с темой. Пока на
  `1:home` открыто обычное окно приложения, ярлыки и виджеты скрываются на
  скрытый стол `9:home-widgets` и возвращаются, когда окон нет.
- Окна Sway 1.12 с серверными шапками (titlebar): окно тащится за шапку или
  `Super+ЛКМ` (включая тайловое — `floating_modifier` и `tiling_drag`),
  `Super+ПКМ` меняет размер; `kos-window` рисует в шапке активного окна
  кнопки свернуть/развернуть/закрыть и держит трей свёрнутых окон (`Super+Z`
  — вернуть, `Super+Shift+Z` — свернуть).
- Загрузка и терминал показывают каноническую ASCII-чашку kOS (`kos-boot`,
  `/etc/kos/shrc`), а `kos-brand` собирает её в бренд-лок-ап с пиксельной
  «Кружкой >_» для `kos-welcome`, TUI-экрана блокировки `kos-lock` и
  «О системе» (`kos-sysinfo`). В бренд-паке вырезы `>_` и ручки PNG/SVG
  прозрачные, фавикон — кружка на тёмной плитке `#1A120C`.
- Меню по `Super+Shift+M` (`kos-menu`) — плавающее окно foot с иконками Nerd
  Font: две страницы (основная и «ещё» по `e`: Магазин, Безопасность,
  Анонимность, Пентест, Обновления, Заметки, Калькулятор, Приветствие,
  Бэкапы); настройки (`kos-settings`) и календарь (`kos-cal`) — текстовые
  TUI-программы в терминале.
- Раскладка клавиатуры: `Super+Space` (`kos-layout-toggle`) или Caps Lock
  переключают EN/RU, а текущая раскладка видна в часах верхней панели
  (`… · RU`); настройки — `/etc/kos/layout.conf`.
- Графический установщик `kos-installer-gui` (Rust + SDL2) с выбором диска и
  подтверждением, восстановление `kos-recover`, графический файловый менеджер
  `kos-files-gui` (Rust + SDL2, обычное окно с шапкой и кнопками,
  открывается по `Super+E`), центр знакомства
  `kos-welcome`, который сам открывается при первом входе (`--if-needed`,
  флаг `/persist/kos-welcome.done`): язык интерфейса ru/en, часовой пояс,
  доступность (крупный шрифт, контраст, уменьшение анимаций) и блокировка
  экрана/пароль. Вверху окна — бренд-лок-ап из ASCII-чашки и пиксельной
  «Кружки >_» (`kos-brand lockup`) с фоном темы.
- Экран блокировки `kos-screenlock`: swaylock + PAM (`Super+L`), автоблокировка
  по простою через swayidle, общий пароль с `kos-lock`; если пароль не задан,
  показывается подсказка и уведомление, а при недоступности swaylock
  используется TUI-фолбэк `kos-lock`.
- Шпаргалка горячих клавиш `kos-keys` (`Super+F1`) и меню питания
  `kos-power` (`Super+Shift+P` и кнопка питания в панели): блокировка,
  выход в консоль, перезагрузка, выключение.
- Магазин приложений `kos-store` (89 пакетов Alpine v3.24, TUI/CLI),
  `kos-pkg`, центр обновлений `kos-update` с журналом и откатом, резервные
  копии `kos-backup`, собственный подписанный локальный APK-репозиторий kOS
  (`kos-tools`, `kos-games`, `kos-docs`, `kos-meta`): `apk update` и
  `apk add --no-network kos-meta` работают без сети, а внешние репозитории
  Alpine требуют интернет (подробнее — «Локальный APK-репозиторий»).
- Настройки `kos-settings` с разделами «Экран и доступность», «Звук»,
  «Сеть», «Пользователи», «Приложения», «Обновления», «Безопасность» и
  «Язык интерфейса»; `kos-users` и `kos-accessibility` (крупный шрифт,
  контраст, анимации, лупа, озвучивание).
- Новогодний режим `kos-festive` (`on`/`off`/`toggle`/`status`/`boot`):
  зимние обои с ёлкой и снегом, гирлянда в верхней панели, пункт «Праздник»
  в сайдбаре, звёздочка в доке, отдельный экран блокировки, спрайт в
  `kos-welcome` и салют 1 января (`kos-salute`, `kos-festive-auto`).
  Подробности — в [docs/newyear.md](docs/newyear.md).
- Двуязычный интерфейс: русский (по умолчанию) и английский —
  `kos-lang get|set ru|en|toggle`. Переведены меню, приветствие, горячие
  клавиши, питание, магазин, настройки, безопасность, подписи Waybar, ярлыки
  рабочего стола (`.desktop`, поля `Name[en]`) и экран блокировки; словари
  лежат в `/usr/share/kos/i18n/*.tsv`. Язык переключается также в
  `kos-settings` и `kos-welcome`.
- Новогоднее издание `kOS-newyear.iso` — та же бета 0.2.0-beta с включённым
  по умолчанию праздничным режимом (`/etc/kos/festive.conf`); собирается
  `build\build-beta.ps1 -Newyear`. Обычная бета остаётся с классическим
  оформлением.
- Есть игры: своя «kOS Snake» на SDL2 (клавиатура, мышь, звук), Nethack
  в терминале и пасхалки — Doom и «Косынка» (см. «Игры и пасхалки»).
- Есть меню по `Super+Shift+M`, верхняя панель, левый сайдбар — лаунчер
  окон на текущем рабочем столе (`kos-sidebar`: term, files, web, settings,
  solitaire, trash, doom; home возвращает на `1:home`), нижний док и семь
  рабочих столов (седьмой — для игр).
- Тема сама меняется по местному времени: палитра всей ОС (Waybar, Sway,
  foot) плавно перетекает между дневной и ночной (закат 16:00–22:00,
  рассвет 04:30–07:00), а `kos-wallpaperd` рисует обои на layer-shell с
  частотой 2 кадра/с — волны переливаются, солнце опускается и в той же
  точке превращается в луну. 24 статичных кадра на каждый час остаются
  запасным вариантом для `wbg`. Режим, часовой пояс и свои цвета для дня и
  ночи можно менять без кода — в настройках.
- Настройки (тема, пресеты, счётчик загрузок) сохраняются на
  отдельном диске и не пропадают после перезагрузки.
- Браузер kOSb — браузер kOS на базе Chromium: локальная пиксельная стартовая
  страница (`file:///usr/share/kosb/start.html`) с поиском и быстрыми
  ссылками, приватные флаги Chromium (без синхронизации, фоновой сети и
  телеметрии, WebRTC только через прокси, DoH) и политики Chromium
  (HTTPS-only, блокировка сторонних cookie, запрет опасных разрешений,
  Privacy Sandbox off). Профиль выбирается на ФС с поддержкой симлинков
  (`/persist/kosb-profile` на обычном диске, `/run/kos/kosb-profile` на
  live-USB с FAT32), лог запуска — `/run/kos/browser.log`, при сбое флагов
  скрипт сам пробует минимальный Wayland/X11 и чистый профиль.
- Ярлыки рабочего стола как в Windows: полоса ярлыков `kos-desktop --band`
  на столе `1:home`, реестр приложений `/usr/share/kos/apps/*.desktop`,
  настройка `kos-shortcuts` и `Super+D` — вернуться на рабочий стол.
- Безопасность: `kos-security` (статус, аудит, рекомендации), `kos-firewall`
  (nftables/iptables, входящие по умолчанию закрыты), `kos-lock` (блокировка
  паролем), харденинг sysctl при загрузке, `umask 077` и закрытые профили.
- Анонимность: `kos-anon` (TUI/CLI: Tor/прокси, DNS, kill switch, MAC и
  hostname, проверка утечек, очистка следов), `kos-vault` (зашифрованные
  секреты), `kos-wipe` (затирание файлов и следов), `kos-passgen`.
- Пентест и сети: `kos-pentest`, `kos-recon`, `kos-lab` (учебный стенд на
  loopback), `kos-netcheck`, пакеты `nmap`, `masscan`, `arp-scan`, `mtr`,
  `iperf3`, `ngrep`, `tcpflow`, `nethogs`, `iftop`, `sslscan`, `ffuf`,
  `aircrack-ng`, `ltrace`, `gdb` и другие.
- Форензика и пароли: `kos-hash`, `kos-strings`, `kos-hexdump`,
  `kos-forensics`, `kos-passaudit`, `kos-encrypt`/`kos-decrypt`, `kos-netcheck`.
- Продуктивность: `kos-notes`, `kos-calc`, `kos-todo`, `kos-timer`.
- Медиа и система: `kos-screenshot`, `kos-clip`, `kos-volume`,
  `kos-brightness`, `kos-color`, `kos-fonts`.
- Терминальные игры: «Сапёр» (`kos-mines`), «2048» (`kos-2048`) и «Судоку»
  (`kos-sudoku`) в дополнение к kOS Snake, Nethack и пасхалкам.
- Спрятана пасхалка: оригинальный Doom 1993 года (ищите в настройках).
- Можно собрать ISO, записать на флешку и установить систему на диск
  (`kos install`).

Рабочий стол и панели остаются в прежнем кофейном оформлении с пиксельным
светилом: меню, настройки и календарь — терминальные скрипты в окнах foot,
нижний док — Waybar. Пиксельные приложения (`kos-settings-pixel`,
`kos-cal-pixel`, исходники `rust/kos-*` на Rust + SDL2) остаются в
репозитории, а полоса ярлыков рабочего стола `kos-desktop --band` стала
частью стандартного интерфейса: её запускает Sway.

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
  `kos-music`, `kos-settings`, `kos-theme`, `kos-presets`, `kos-selftest`,
  `kos-shortcuts`, `kos-launch`, `kos-open`, `kos-sidebar`, `kos-window`,
  `kos-brand`, `kos-boot`, `kos-sysinfo`, `kos-layout-toggle`,
  `kos-wallpaperd`, `kos security`.
- **Безопасность и анонимность:** `kos-security`, `kos-firewall`, `kos-lock`,
  `kos-anon`, `kos-vault`, `kos-wipe`, `kos-passgen`.
- **Пентест, форензика и пароли:** `kos-pentest`, `kos-recon`, `kos-lab`,
  `kos-netcheck`, `kos-hash`, `kos-strings`, `kos-hexdump`, `kos-forensics`,
  `kos-passaudit`, `kos-encrypt`, `kos-decrypt`.
- **Приложения, медиа и игры:** `kos-notes`, `kos-calc`, `kos-todo`,
  `kos-timer`, `kos-screenshot`, `kos-clip`, `kos-volume`, `kos-brightness`,
  `kos-color`, `kos-fonts`, `kos-mines`, `kos-2048`, `kos-sudoku`.
- **Магазин, обновления и бэкапы:** `kos-store`, `kos-pkg`, `kos-update`,
  `kos-backup`, `kos-welcome`, `kos-recover`.
- **Система и доступность:** `kos-settings`, `kos-users`,
  `kos-accessibility`, `kos-screenlock`, `kos-files-gui`,
  `kos-installer-gui`.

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

Скрипты запуска по умолчанию выделяют гостю 8192 МБ памяти (8 ГБ): initramfs
с Wi-Fi прошивками распаковывается в память (~3,5 ГБ), и при 4 ГБ не хватает
места (ENOSPC в rootfs, графика не стартует). Объём можно переопределить
параметром `-Memory` (например, `.\run-kos.ps1 -Memory 6144`).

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

Для беты 0.2.0-beta используется тот же конвейер (версия берётся из `VERSION`):

```powershell
powershell -ExecutionPolicy Bypass -File build\build-beta.ps1
```

В `build\out` появятся `kOS-beta-initramfs.cpio.gz`, `kOS-beta.iso`,
`kOS-beta-vmlinuz`, `kOS-beta.sha256`, `kOS-beta.version`,
`kOS-beta-build.txt` и `SHA256SUMS`. Версия также записывается внутрь образа
(`/etc/kos/version`) и показывается командой `kos info`. Обычная сборка
`build\build-alpha.ps1` продолжает работать как раньше. Порядок сборки,
проверки контрольных сумм и публикации релиза — в `docs/release.md`.

Новогоднее издание `kOS-newyear.iso` собирается тем же скриптом с флагом
`-Newyear`:

```powershell
powershell -ExecutionPolicy Bypass -File build\build-beta.ps1 -Newyear
```

На время сборки в `rootfs-gfx/etc/kos/festive.conf` пишется `enabled=1`
(после сборки файл удаляется из дерева), поэтому в образе праздничный режим
включён по умолчанию. В `build\out` появятся `kOS-newyear-initramfs.cpio.gz`,
`kOS-newyear.iso`, `kOS-newyear-vmlinuz`, `kOS-newyear.sha256`,
`kOS-newyear.version`, `kOS-newyear-build.txt` и `SHA256SUMS`; обычная бета
остаётся с классическим оформлением. Подробности — в
[docs/newyear.md](docs/newyear.md) и [docs/release.md](docs/release.md).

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
2. Запустите графический установщик: пункт «Установка» в меню
   `Super+Shift+M` (клавиша `9`), ярлык «Установка» на рабочем столе или
   команда `kos-installer-gui`. Он покажет диски, защитит live-диск,
   спросит подтверждение и запустит установку с прогрессом. Текстовый
   вариант — `kos install` в консоли/терминале или пункт «Установка
   (консоль)» в настройках:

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
D:\Tools\qemu\qemu-system-x86_64.exe -m 8192 -drive file=install-test.img,format=raw,if=virtio
```

Для alpha/beta нужно не меньше 8 ГБ памяти (8192 МБ): initramfs с Wi-Fi
прошивками распаковывается в память и занимает ~3,5 ГБ; при 4 ГБ не хватает
места (ENOSPC в rootfs, графика не стартует).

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

## Первый запуск

При первом входе в графическую сессию Sway через 4 секунды запускает
`kos-welcome --if-needed`. Если флага «больше не показывать» ещё нет,
открывается окно приветствия `kos-welcome` (TUI в окне foot, `app_id
kos-welcome`, 1084x648): версия, железо, память, диск и быстрые действия.

В меню можно выбрать:

- язык интерфейса (русский/английский) — `kos-lang`;
- время и часовой пояс — `kos-daynight timezone` (например,
  `Asia/Yekaterinburg` или `+05:00`); выбранный пояс применяется ко всей
  системе через `/etc/localtime` и `/etc/timezone`, поэтому `date`, терминал,
  часы Waybar и виджеты показывают одно местное время, а `kos-welcome`
  показывает выбранный пояс и проверяет имя зоны;
- доступность: крупный шрифт, высокий контраст, уменьшение анимаций,
  проверка озвучки — `kos-accessibility`;
- блокировку экрана: задать/сменить/удалить пароль и заблокировать экран
  сейчас — `kos-screenlock`;
- тему «день/ночь», праздничный режим, салют, магазин, обновления, бэкапы,
  безопасность, настройки и документацию.

Флаг «больше не показывать при входе» ставится пунктом меню или командой
`kos-welcome --dismiss` и хранится в `/persist/kos-welcome.done`; без
смонтированного `/persist` он живёт до перезагрузки в
`/run/kos/kos-welcome.done`. Снять флаг — `kos-welcome --reset` (после этого
приветствие снова откроется при следующем входе или по `kos-welcome
--if-needed`), открыть вручную — `kos-welcome` (или ярлык «Знакомство»),
сводка — `kos-welcome --status`.

## Управление в графическом режиме

Основная клавиша — `Super` (Win/Cmd). Мышь работает как обычно: клики по
сайдбару, доку, верхней панели и меню. У окон серверные шапки Sway 1.12:
окно можно тащить за заголовок или `Super+ЛКМ` (в том числе тайловое —
включены `floating_modifier` и `tiling_drag`), `Super+ПКМ` меняет размер.
В правом краю шапки активного окна `kos-window` рисует кнопки «свернуть»
`[—]`, «развернуть» `[□]` и «закрыть» `[×]`; свёрнутые окна уходят в
scratchpad и показываются чипами в трее над доком (клик — вернуть).
`Super+Z` возвращает последнее свёрнутое окно, `Super+Shift+Z` сворачивает
активное.

Правила Sway привязаны к точным `app_id` (`^kos-...$`), `kos-arrange-once`
сначала меняет размер, затем позицию и повторяет раскладку через 0.2 с;
`kos-window` возвращает floating-геометрию после разворачивания с
повторными попытками, а `kos-daynight` — после перерисовки темы или
доступности. `kos-term` задаёт заголовки окон (`kOS — терминал`,
`kOS — калькулятор`, `kOS — настройки`, `kOS — система`), часы Waybar
обновляются раз в секунду, а `kos-fetch` перерисовывает карточку при
изменении размера окна.

На рабочем столе (стол `1:home`):

- в центре — ASCII-чашка, имя «KipyatochekOS» и цитата (`kos-dash`);
- справа сверху — карточка системы `kos-fetch` (ОС, ядро, пакеты, тема,
  шрифт и другое), справа снизу — системный монитор `kos-sys` (CPU, память,
  swap и процессы);
- все три виджета — окна foot со штатной шапкой Sway и рабочими кнопками,
  их цвета берутся из текущей темы;
- поверх `1:home` работает полоса ярлыков `kos-desktop --band` (537x190 в
  верхней части стола): ярлыки приложений из `/usr/share/kos/apps/`,
  перетаскивание мышью, двойной клик — запуск, позиции хранятся в
  `/persist/kos-desktop.conf`. Список ярлыков рабочего стола и таскбара
  задаётся в `/persist/kos-shortcuts.conf` (`kos-shortcuts ...`);
- пока на `1:home` открыто обычное окно приложения, `kos-window` убирает
  ярлыки и виджеты на скрытый стол `9:home-widgets` и возвращает их, когда
  окон нет — они больше не перекрывают окна. Меню, шпаргалка, питание, игры,
  календарь и салют их не скрывают.

Верхняя панель: логотип `kOS` (клик — на стол `1:home`), кнопка терминала
`>_`, IP-адрес, звук, часы с текущей раскладкой (`… · RU`/`EN`) и кнопка
выхода. Левый сайдбар — лаунчер окон на текущем рабочем столе, а не
переключатель воркспейсов: `kos-sidebar` открывает `term`, `files`, `web`,
`settings`, `solitaire`, `trash`, `doom`, а «Дом» возвращает на `1:home`.
Если окно приложения уже открыто на другом столе, сайдбар переносит его на
текущий; свёрнутое окно возвращает из scratchpad, иначе запускает
приложение. Пункт «Корзина» создаёт `/persist/.Trash` (или `/run/kos/.Trash`)
и открывает её в `kos-files-gui`. Ярлыки и `kos-launch <id>` запускают
приложение на текущем столе и не переключают воркспейс из поля `Workspace`
(старое поведение — `kos-launch --workspace <id>` или
`KOS_LAUNCH_WORKSPACE=1`). Сайдбар не
закрепляется и не скрывается; «Косынка» и Doom
появляются, когда включены пасхалки, а в новогоднем режиме сверху есть пункт
«Праздник». Нижний док — Терминал, Файлы, Браузер, Настройки и Выход, справа
от него — карточка «kOS · Всё ещё кипяток».

Меню по `Super+Shift+M` (`kos-menu`) открывается плавающим окном foot: пункты
выбираются цифрами `1`..`9`, `0` — выход (на второй странице — «Назад»),
`e`/`Tab` — вторая страница, `q` — закрыть. Пункт «Настройки» (как и кнопка
в сайдбаре или доке) открывает текстовые настройки `kos-settings` в
терминале: тема и день/ночь, экран и доступность, звук, сеть, пользователи,
приложения, обновления, безопасность, пресеты, система, нижняя полоса,
установка на диск, язык интерфейса (`l`) и секретный раздел. Календарь
`kos-cal` — такой же текстовый виджет в окне foot.

Основные привязки из `/etc/kos/sway/config` (и `/etc/kos/sway/lock.conf`):

| Клавиши | Что делают |
|---------|------------|
| `Super+Return` | открыть терминал (стол `2:term`) |
| `Super+B` | открыть браузер kOSb (стол `3:web`) |
| `Super+E` | файловый менеджер `kos-files-gui` (стол `4:files`) |
| `Super+M` | музыка (стол `5:music`) |
| `Super+S` | системный монитор (`top`, стол `6:sys`) |
| `Super+G` | меню игр (`kos-games-toggle`) |
| `Super+D` | показать рабочий стол (вернуться на `1:home`) |
| `Super+Space` | переключить раскладку EN/RU (`kos-layout-toggle`; Caps Lock тоже переключает) |
| `Super+Shift+M` | меню разделов (`kos-menu-toggle`; `e` — вторая страница) |
| `Super+Z` | вернуть следующее свёрнутое окно (`kos-window restore-next`) |
| `Super+Shift+Z` | свернуть активное окно в трей (`kos-window minimize`) |
| `Super+L` | заблокировать экран (swaylock + PAM); фокус вправо — `Super+Right` |
| `Super+F1` | шпаргалка по горячим клавишам (`kos-keys`) |
| `Super+Shift+P` | меню питания: блокировка, выход, перезагрузка, выключение (`kos-power`) |
| `Super+Q` | закрыть окно |
| `Super+Shift+Q` | выйти из графического рабочего стола (подтверждение `swaynag`) |
| `Super+F` | полноэкранный режим |
| `Super+1..7` | переключить рабочий стол |
| `Super+Shift+1..7` | перенести окно на другой стол |
| `Super+Tab` / `Alt+Tab` | следующее окно |
| `Super+Shift+Tab` / `Alt+Shift+Tab` | предыдущее окно |
| `Super+Ctrl+T` | закрепить окно поверх всех (повторно — открепить) |
| `Super+V` / `Super+Shift+V` | разделить окно вертикально / горизонтально |
| `Super+Shift+E` | переключить разделение окна |
| `Super+H/J/K` и `Super+Right` | фокус на окно влево/вниз/вверх/вправо |
| `Super+Shift+H/J/K/L` | перенести окно влево/вниз/вверх/вправо |
| `Super+Shift+Space` | переключить плавающее окно (`floating toggle`) |
| `Super+Shift+T/S/D` | раскладка: вкладки / стопка / обычная |
| `Super+R` / `Super+Shift+C` | перечитать настройки Sway |
| `Super+Shift+I` | отладочное дерево окон (`kos-debug-tree`) |
| `Super+ЛКМ` | перетащить окно (в том числе тайловое; окно также тащится за шапку) |
| `Super+ПКМ` | изменить размер окна |
| `XF86AudioRaiseVolume` / `XF86AudioLowerVolume` / `XF86AudioMute` | громкость через `amixer` (если звук есть) |

`Super+L` объявлен в конце конфигурации (в `lock.conf`) и переопределяет
старую привязку `focus right`, поэтому фокус вправо — `Super+Right` или
`Super+H/J/K/→`. `Super+Space` больше не открывает меню: раскладку
переключают `Super+Space` или Caps Lock (`xkb_options grp:caps_toggle`), а
меню открывается по `Super+Shift+M`. Шпаргалка `kos-keys` (`Super+F1`)
показывает переведённый на ru/en список этих же клавиш.

## Оформление рабочего стола

Графический слой выполнен в тёплой кофейной палитре; цвета меняются по
времени суток.

- **Обои.** Плавные анимированные обои 1920x1080 рисует `kos-wallpaperd`
  на layer-shell слое bottom с частотой 2 кадра в секунду: небо перетекает
  crossfade `anim/day.png` → `anim/night.png` по той же кривой, что и тема;
  солнце медленно опускается и в той же точке превращается в луну (утром
  обратно); 16 фаз бликов на гребнях волн дают бесшовный цикл 60 секунд.
  Под ним остаётся статичная подложка `wbg`; 24 статичных кадра 1920x1080
  (`/etc/kos/wallpapers/wallpaper-00.png` … `wallpaper-23.png`) и дневной
  запасной `wallpaper.png` — запасной вариант и превью. Почти чёрный фон с
  вертикальным градиентом, тонкие контурные волны в нижней трети, пиксельные
  диск и свечение солнца утром и днём или луны ночью (деталь в стиле
  пиксельной версии, без размытия), виньетка по краям; фон, градиент и волны
  остаются плавными. При `reduce_motion=on` анимация замирает на статичном
  кадре. Рисует `build/gen_wallpaper.py` из палитры `theme.conf` (кадры,
  `anim/` и `wallpaper.png`).
- **Панели Waybar.** Верхняя панель (32 px), левый сайдбар (150 px) и нижний
  док (60 px) — три окна Waybar со шрифтом `CaskaydiaCove NF` (Nerd Font,
  пакет `font-cascadia-code-nerd`) и иконками Nerd Font. Шаблоны с цветовыми
  токенами лежат в `rootfs-gfx/etc/kos/templates/waybar/`; `kos-daynight
  --render` подставляет цвета текущей фазы и подписи из
  `/usr/share/kos/i18n/waybar.tsv` в `/run/kos/waybar/`, а
  `build/gen_theme_assets.py` обновляет статические копии в
  `rootfs-gfx/etc/kos/waybar/`. Верхняя панель: `kOS`, терминал `>_`, IP,
  звук, часы с текущей раскладкой (`… · RU/EN`), выход. Сайдбар — лаунчер
  окон на текущем столе (`kos-sidebar`): Дом (возврат на `1:home`),
  Терминал, Файлы, Браузер, Настройки, Корзина (плюс «Косынка» и Doom,
  когда включены пасхалки; в новогоднем режиме первым — пункт «Праздник»).
  Нижний док: Терминал, Файлы, Браузер, Настройки, Выход и карточка «kOS ·
  Всё ещё кипяток» (в новогоднем режиме первым идёт значок-звёздочка).
- **Виджеты рабочего стола.** Окна foot на столе `1:home`: `kos-dash` в
  центре (ASCII-чашка из `/etc/kos/ascii/`, имя «KipyatochekOS» и цитата),
  `kos-fetch` справа сверху (карточка системы, бинарник на Rust из
  `rust/kos-fetch/`) и `kos-sys` справа снизу (CPU, память, swap и процессы).
  `kos-fetch` и `kos-sys` используют штатную шапку Sway с рабочими кнопками;
  `kos-fetch` перерисовывает карточку при изменении размера окна.
  Пока на `1:home` открыто обычное окно приложения, `kos-window` убирает
  виджеты и полосу ярлыков на скрытый стол `9:home-widgets` и возвращает их
  обратно, когда окон нет. Расставляет их `kos-arrange` через
  `kos-arrange-once`; цвета виджеты берут из `/run/kos/theme.env`, а
  `kos-fetch` при смене темы перезапускается.
- **Меню, настройки и календарь.** `kos-menu` — меню по `Super+Shift+M` в
  плавающем окне foot с иконками Nerd Font и пунктами `1`..`9`, `0`, `q`.
  `kos-settings` — текстовые настройки (тема и день/ночь, экран и
  доступность, звук, сеть, пользователи, приложения, обновления,
  безопасность, пресеты, система, нижняя полоса, установка на диск, язык
  интерфейса и секретный раздел), открываются из меню, сайдбара, дока или
  командой `kos-settings`. `kos-cal` — текстовый календарь в окне foot:
  русский месяц, сетка Пн–Вс и подсветка сегодняшнего дня. Все три читают
  палитру из `/run/kos/theme.env`, а подписи меню и настроек — из
  `/usr/share/kos/i18n/*.tsv` (`kos-lang`).

Пересобрать обои и ассеты:

```
python build/gen_wallpaper.py
python build/gen_theme_assets.py
python build/gen_ui_assets.py     # иконки Nerd Font (kos-icons), логотип и пасхалки
python build/gen_cup.py
```

При обычной сборке образа (`build/build-alpha.ps1`) `gen_wallpaper.py`,
`gen_theme_assets.py` и `gen_cup.py` запускаются автоматически (как и
генераторы пиксельного слоя). Как поменять обои, панели,
шрифт и виджеты — в `docs/customization.md`.

## Пиксельный слой и ярлыки

Полоса ярлыков рабочего стола теперь часть стандартного интерфейса: Sway
запускает `kos-desktop --band` (лёгкое окно только с ярлыками, без обоев и
карточек — их рисуют Waybar и виджеты foot). Меню, настройки и календарь
по-прежнему терминальные (`kos-menu`, `kos-settings`, `kos-cal`), а нижний
док и сайдбар — модули Waybar; пиксельные `kos-settings-pixel` и
`kos-cal-pixel` и полный режим `kos-desktop` остаются в репозитории и в
стандартном интерфейсе не запускаются.

- **Пиксельные приложения на Rust + SDL2:** исходники в
  `rust/kos-desktop/`, `rust/kos-menu/`, `rust/kos-cal/`, `rust/kos-settings/`
  и скрипты сборки `rust/build-desktop.py`, `build-menu.py`, `build-cal.py`,
  `build-settings.py`; готовые бинарники `kos-desktop`, `kos-settings-pixel`
  и `kos-cal-pixel` лежат в `rootfs-gfx/usr/bin/`. Пиксельные иконки
  (`/usr/share/kos/icons/`), шрифт «kOS Pixel»
  (`/usr/share/fonts/kos/kos-pixel.ttf`) и генераторы
  `build/gen_pixel_icons.py`, `build/gen_pixel_font.py` тоже остаются в
  репозитории.
- **Ярлыки рабочего стола и таскбара:** реестр приложений
  `/usr/share/kos/apps/<id>.desktop` (в репозитории —
  `rootfs-gfx/usr/share/kos/apps/`, поля `Name`, `Exec`, `Icon`, `Category`,
  `Workspace`, `Hidden`, `Requires`), конфиги `/persist/kos-shortcuts.conf`
  (`taskbar=app:term,app:files,app:web,app:settings`, `desktop=...`, элементы
  `app:<id>`, `dir:<путь>`, `file:<путь>`) и `/persist/kos-desktop.conf`
  (позиции ярлыков), утилиты `kos-shortcuts`, `kos-launch` и `kos-open`.
  Команды `kos shortcut list|get|add|remove|toggle|reset` меняют набор
  ярлыков; `kos-shortcuts render` умеет собирать нижний таскбар
  (`bottom.json`/`bottom.css`), а ярлыки рабочего стола рисует
  `kos-desktop --band`. Клавиша `Super+D` возвращает на `1:home`.

Подробнее про свой `.desktop`, конфиги и пересборку — в
`docs/customization.md`.

## Бренд и ASCII-чашка

Главный маскот ОС — каноническая ASCII-чашка «Cup of coffee»
(`/etc/kos/ascii/cup-big.txt` и `cup-mini.txt`): она используется в
`kos-dash`, `kos-fetch`, загрузочной анимации `kos-boot`, приветствии
интерактивного терминала (`/etc/kos/shrc`), `kos-welcome`, TUI-экране
блокировки `kos-lock`, «О системе» (`kos-sysinfo`) и `kos-games`/`kos-menu`.
Пиксельная «Кружка >_» — маркетинговый логотип: в системе она появляется в
лок-апе `kos-brand lockup` (ASCII-чашка + кружка рядом) в `kos-welcome`,
`kos-lock` и `kos-sysinfo`, а также в `/usr/share/kos/brand/`
(`kos-mug-*.png`, `kos-mug.svg`, `kos-mug.xpm`, `kos-mug.ans`).

Команды `kos-brand`: `cup`, `cup-mini`, `mug [BG]`, `lockup [BG]`, `paths`,
`check`. В PNG/SVG логотипа вырез ручки прозрачный (`alpha=0`), `>_` залито
тёмным `#1C120C`; фавикон и иконки — кружка без плитки, на прозрачном фоне.
На сайте в шапке, футере и админке выводится исправленный блочный знак kOS
(`website/public/assets/kos-mark.png`, 209×63: три плитки 63×63 с сеткой
7×7 по 9 px и прозрачными зазорами 10 px, у буквы K добавлена верхняя правая
диагональная палочка), есть секция «Бренд» на `/about` и Open Graph-обложка.
Полный бренд-пак для GitHub и печати лежит в `assets/brand/`, его README —
`assets/brand/README.md`.

## Игры

В kOS есть своя небольшая игра **kOS Snake** (змейка на SDL2) и классический
**Nethack** в терминале. Открыть меню игр можно по `Super+G` или через пункт
«Игры» в меню `Super+Shift+M` (цифра `6`). Игры открываются на седьмом
рабочем столе `7:games` (`Super+7`).

Есть и лёгкие терминальные игры без зависимостей (POSIX sh + busybox,
запускаются из терминала, рекорды — в `/persist`):

- `kos-mines` — «Сапёр» (9×9, 12×12, 16×16; первый ход безопасен, флаги,
  рекорд времени);
- `kos-2048` — «2048» (поле 4×4, рекорд счёта);
- `kos-sudoku` — «Судоку» (три сложности, подсказки, проверка, новая сетка
  с единственным решением).

У всех трёх есть `--help`, `--selftest`, восстановление терминала при выходе
и понятное сообщение, если окно терминала слишком маленькое. Подробнее —
`/usr/share/kos/games/README.md`.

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
QEMU 11.1 гость всё равно получает llvmpipe: реального GPU-ускорения в такой
конфигурации нет, а если OpenGL-режим не запустится, скрипт откатится на
`virtio-gpu-pci`. В headless-тесте с VNC (`graphical-test.ps1`)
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

## Приложения, медиа и продуктивность

Лёгкие терминальные утилиты в `/usr/bin` (POSIX sh + busybox, у всех есть
`--help`, данные — в `/persist`, без него — в `/run/kos`):

- **Заметки:** `kos-notes` — список, создание/редактирование (nano/vi или
  встроенный ввод), поиск, удаление; хранение `/persist/kos-notes` (700/600).
- **Калькулятор:** `kos-calc` — `+ - * / ( )`, степень `^`, проценты `%`
  (свой парсер без `eval`), интерактивный режим и история
  `/persist/kos-calc.history`.
- **Задачи:** `kos-todo` — приоритеты, выполнено/вернуть, фильтры;
  `/persist/kos-todo.txt`, атомарная запись.
- **Таймер:** `kos-timer` — обратный отсчёт (`5m`, `1h30m`, `1:30`),
  секундомер и будильник (`--alarm 07:30`), уведомление `notify-send`, если
  есть.
- **Скриншоты:** `kos-screenshot` — весь экран, область или окно через
  `grim`/`slurp` (Sway/Wayland), сохранение в `/persist/screenshots`.
- **Буфер обмена:** `kos-clip copy|paste|clear|history` — `wl-copy`/`wl-paste`
  или файл `/run/kos/clipboard.txt` (600), история без паролей.
- **Звук:** `kos-volume status|up|down|mute|set` — `wpctl`/`pactl`/`amixer`,
  честно сообщает, если звука нет.
- **Яркость:** `kos-brightness` — `brightnessctl` или sysfs; в QEMU без
  подсветки сообщает об отсутствии поддержки.
- **Цвет и шрифты:** `kos-color` (hex/rgb/hsl, палитра из
  `/run/kos/theme.env`) и `kos-fonts` (`list`/`check`/`sample`).
- **Справки по приложениям:** `/usr/share/kos/apps-help/README.md`,
  игры — `/usr/share/kos/games/README.md`.

## Безопасность и анонимность

Инструменты собраны в `/usr/bin` и работают на busybox sh; подробности — в
`rootfs-gfx/etc/kos/anonymity/README.md` и `rootfs-gfx/usr/share/kos/tools/README.md`.

- **Центр безопасности:** `kos-security` (или `kos security`) — статус,
  аудит и рекомендации, управление фаерволом, блокировкой и sysctl.
- **Фаервол:** `kos-firewall status|on|off|restart|rules|set` — nftables или
  iptables (честный fallback); входящие по умолчанию закрыты, разрешены
  loopback, established/related, DHCP-ответы, ICMPv6 ND, ICMP echo (можно
  выключить); исходящие разрешены. Правила — `/etc/kos/firewall.conf` и
  `/persist/kos-firewall.conf`, автозапуск при загрузке — `/etc/kos/security.conf`.
- **Блокировка:** `kos-lock` — пароль хранится только хэшем (`openssl passwd
  -6`, запасной SHA-256) в `/persist/kos-lock.conf` (600); по умолчанию пароль
  не задан, пока его не задать командой `kos-lock set-password`.
- **Центр анонимности:** `kos-anon` — TUI/CLI: Tor/прокси, DNS (DoH),
  kill switch, MAC/hostname, проверка утечек, очистка следов. Шаблоны —
  `/etc/kos/anonymity/torrc` и `proxychains.conf`, состояние — в `/persist/kos-anon`
  или `/run/kos/anonymity` (700/600). Анонимность не абсолютна — инструмент
  сам об этом предупреждает.
- **Хранилище секретов:** `kos-vault` — контейнер AES-256-CBC + PBKDF2-SHA256
  (120000 итераций), пароль не попадает в аргументы; файл
  `/persist/kos-vault.enc` (600) или `~/.kos-vault`.
- **Затирание следов:** `kos-wipe` — перезапись файлов, очистка shell-истории,
  `/tmp`, логов и кэшей; честно предупреждает, что на SSD/CoW/виртуальных
  дисках перезапись не гарантирует уничтожения.
- **Генератор паролей:** `kos-passgen` — пароли и парольные фразы из 256 слов
  с оценкой энтропии.

## Пентест, форензика и пароли

Для легального white-hat (только свои системы, стенд или цели с письменным
разрешением; этика и ограничения — `rootfs-gfx/usr/share/kos/pentest/README.md`):

- `kos-pentest` — TUI/CLI-центр: разведка, сканирование, сниффинг,
  соединения, хэши, справка/этика; разделы открываются сразу
  (`kos-pentest scan` и т. п.) и не падают, если утилита не установлена.
- `kos-recon <цель>` — быстрая разведка по одной цели (DNS, whois,
  HTTP-заголовки, TLS-сертификат, ping, traceroute).
- `kos-lab start|status|stop|tasks` — учебный стенд только на 127.0.0.1
  (HTTP :8080 с заданиями, TCP :9001 и UDP :9002 echo, SLOW :9003).
- `kos-netcheck` — диагностика сети и безопасности по `/proc`/`/sys`:
  интерфейсы, маршруты, DNS, ARP (включая дубли MAC), шлюз, слушающие порты.
- `kos-hash` (md5/sha1/sha256/sha512, рекурсия, сравнение, строки),
  `kos-strings` (ASCII/UTF-8, фильтр по ERE, смещения), `kos-hexdump`
  (смещение, длина, ширина, ASCII-колонка), `kos-forensics` (обзор файла или
  каталога: тип, права, хэши, ELF, строки, подозрительные признаки).
- `kos-passaudit` — аудит `/etc/shadow` и `/etc/passwd` (права, пустые
  пароли, слабые алгоритмы, сроки, дубликаты UID 0) без вывода хэшей.
- `kos-encrypt` / `kos-decrypt` — шифрование файла паролем
  (AES-256-CBC + PBKDF2, контейнер `KOS-ENC-v1` с SHA-256 и размером).
- В образ добавлены пакеты `nmap` (+ скрипты, ncat, nping), `masscan`,
  `arp-scan`, `nbtscan`, `mtr`, `iperf3`, `net-snmp-tools`, `ngrep`,
  `tcpflow`, `nethogs`, `iftop`, `sslscan`, `ffuf`, `aircrack-ng`, `ltrace`,
  `binutils`, `gdb`; словарь `common-web.txt` — для `ffuf`.
- Чего нет и почему (честно): `hashcat` отсутствует в Alpine 3.24,
  `john`, `tshark`/`wireshark`, `nikto`, `hydra`, `metasploit`, `sqlmap` и
  другие тяжёлые инструменты в образ не включены.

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

## Обои и день/ночь

Графический рабочий стол сам меняет оформление по местному времени.
Палитра всей ОС — Waybar, Sway и конфиги foot — плавно перетекает между
дневной и ночной: закат растянут с 16:00 до 22:00, рассвет — с 04:30 до
07:00, поэтому резкого синего перехода нет. Обои рисует демон
`kos-wallpaperd` (Wayland layer-shell, слой bottom, 2 кадра в секунду):
небо плавно перетекает из дневного в ночное, волны медленно переливаются
(16 фаз бликов, бесшовный цикл 60 секунд), солнце опускается к горизонту и
в той же точке превращается в луну (утром — обратно). Пиксельные светило и
свечение — деталь в стиле пиксельной версии, фон, волны и виньетка остаются
плавными.

24 статичных кадра 1920x1080 (`/etc/kos/wallpapers/wallpaper-00.png` …
`wallpaper-23.png`) и дневной `wallpaper.png` остаются запасным статичным
фоном для `wbg` и для превью/скриншотов. `kos-wallpaperd` работает поверх
подложки `wbg` и читает состояние из `/run/kos/wallpaper.state`, который
пишет `kos-daynight`. Если `kos-wallpaperd` недоступен (нет python3,
libcairo, libwayland-client или layer-shell) или включён
`kos-accessibility reduce-motion`, остаётся статичный кадр.

За это отвечает демон `kos-daynight` (запускается из Sway). Он раз в
20 секунд смотрит на время, пишет `/run/kos/theme.env`, цвета Sway
(`/run/kos/sway-colors.conf`), CSS Waybar (`/run/kos/waybar/`), конфиги
foot (`/run/kos/foot/`) и `/run/kos/wallpaper.state`, ставит статичную
подложку через `wbg`, запускает `kos-wallpaperd` и перезагружает панели,
Sway и foot — только когда реально изменился хотя бы один hex-цвет.
Настройки по умолчанию лежат в `/etc/kos/theme.conf`, пользовательские — в
`/persist/kos-theme.conf` (при первом запуске он копируется из
`/etc/kos/theme.conf` и сохраняется на диске `persist.img`). Виджеты
`kos-dash`, `kos-sys` и `kos-menu` тоже читают `/run/kos/theme.env` и
перерисовываются при смене темы.

При смене темы демон перезапускает окно `kos-fetch` (оно читает
`/run/kos/theme.env` при старте), поэтому строка `Theme:` и цвета fetch
всегда соответствуют текущей фазе. Плавающие виджеты после перезагрузки
панелей возвращаются на свои места через `kos-arrange-once`. Иконки
пасхалок Doom и «Косынки» в сайдбаре тоже берут цвета из
`/run/kos/theme.env`: днём они тёплые, ночью — в лунной палитре.

При включённом новогоднем режиме (`kos-festive on`) `kos-daynight` берёт
новогодние обои `kos-newyear-day.png` / `kos-newyear-night.png` (или
скомпонованный файл из `/run/kos/`) и добавляет гирлянду в верхнюю панель;
праздничные обои статичны (`anim=0` в `wallpaper.state`), поэтому
`kos-wallpaperd` показывает их без анимации. Подробности — в
[docs/newyear.md](docs/newyear.md).

### Настройки темы без кода

Откройте «Настройки» в графическом меню (или выполните `kos-settings` в
терминале) и выберите `[1] тема и день/ночь`. Там можно:

- переключить режим: авто (по местному времени), день, ночь или выключено;
- ввести часовой пояс, например `Asia/Yekaterinburg` или `+05:00`;
- посмотреть, как выглядят утро, день, вечер и ночь: в меню показаны
  образцы цветов и обои, а выбор сразу применяет фазу на рабочем столе;
- задать свои цвета для дня и ночи: фон, панели, рамки, акцент, текст и
  приглушённый цвет (hex, например `#0d0906`);
- сбросить всё к значениям по умолчанию.

Все изменения сохраняются в `/persist/kos-theme.conf` и применяются сразу.
Экран настроек сам вызывает `kos daynight`, поэтому меню и терминал всегда
показывают одно и то же. Быстро открыть только раздел темы можно командой
`kos-theme`.

Выбранный часовой пояс применяется и ко всей системе: `kos-daynight`
обновляет `/etc/localtime` и `/etc/timezone` (если `/etc` недоступен на
запись — `/run/kos/localtime` и `/run/kos/timezone.env`), поэтому `date`,
новые терминалы, часы Waybar и виджеты показывают одно местное время.
`kos-welcome` показывает выбранный пояс и проверяет имя зоны по
`/usr/share/zoneinfo`.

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
kos daynight preview evening        # цвета и обои фазы без применения
kos daynight apply                  # применить настройки сейчас

kos-wallpaperd --status             # состояние анимации обоев
kos-wallpaperd --stop               # остановить анимацию (останется wbg)
kos-wallpaperd --dump out.png --hour 19   # кадр в PNG без Wayland
```

То же самое доступно через `kos theme auto|day|night|off` и старые
пресеты `mint`, `dark`, `alert`; текстовое меню `kos-theme` открывает
раздел «Тема и день/ночь».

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

Ограничения: 24 статичных кадра и ассеты анимации обоев (`anim/day.png`,
`anim/night.png`, `anim/shimmer-00.png` … `shimmer-15.png`, `anim/anim.json`)
рисуются на этапе сборки из стандартной палитры (`build/gen_wallpaper.py`),
поэтому смена цветов через `kos daynight set` меняет интерфейс, но не
перекрашивает пиксельные солнце, луну, свечение и волны. Пользовательские
цвета влияют на Waybar, Sway, foot, `kos-dash`, `kos-sys`, `kos-menu`,
`kos-fetch`, иконки пасхалок в сайдбаре и остальные виджеты.

## Экран блокировки

Экран блокировки — `kos-screenlock` (обёртка над `swaylock` и `swayidle`):

- `Super+L` или `kos-screenlock lock` блокирует экран; пароль общий с
  `kos-lock` и хранится только хэшем в `/persist/kos-lock.conf` (600).
- `swaylock` проверяет пароль через PAM (`/etc/pam.d/swaylock` →
  `kos-screenlock pam-auth`), `/etc/shadow` не трогается. Фон и цвета берутся
  из текущей темы (`/run/kos/theme.env`), в новогоднем режиме —
  `/etc/kos/kos-newyear-lock.png`.
- Если пароль не задан, экран не блокируется: показывается сообщение и
  всплывающее уведомление с подсказкой `kos-screenlock set-password` (или
  пункт «Блокировка экрана» в `kos-welcome`).
- Если `swaylock` недоступен, PAM не настроен или `swaylock` завершился с
  ошибкой, используется TUI-фолбэк `kos-lock lock` (полноэкранное окно foot)
  с бренд-лок-апом `kos-brand lockup` вверху.
- Автоблокировка по простою — `swayidle`, таймаут `idle_timeout=600` с в
  `/etc/kos/screenlock.conf` (перекрывается `/persist/kos-screenlock.conf`;
  `0` — выключить). `login_lock=1` (или `KOS_LOGIN_LOCK=1`) блокирует экран
  при старте сессии, если пароль задан; по умолчанию выключено.
- Команды: `kos-screenlock lock|idle|status|set-password|clear-password|
  has-password`. `set-password` и `clear-password` делегируют `kos-lock`.

## Документация

- [CHANGELOG.md](CHANGELOG.md) — что вошло в релизы.

- [docs/newyear.md](docs/newyear.md) — новогодний режим: `kos-festive`,
  салют 1 января (`kos-salute`, `kos-festive-auto`), спрайты
  `kos-newyear-art`, новогоднее издание `kOS-newyear` и интеграция с
  `kos-daynight`, `kos-welcome`, `kos-screenlock` и Waybar.
- [docs/customization.md](docs/customization.md) — как настроить kOS под себя:
  первый запуск, тема и цвета, обои и день/ночь, панели Waybar, шрифт,
  меню, окна и сайдбар, настройки и календарь, горячие клавиши, раскладка и
  язык (`kos-lang`), экран блокировки, браузер, новогодний режим, игры,
  установка на диск.
- [docs/architecture.md](docs/architecture.md) — как устроена система: цепочка
  загрузки, что где лежит, как собираются образы.
- [docs/release.md](docs/release.md) — как собирается бета-релиз и
  новогоднее издание: версия, ISO, контрольные суммы, метаданные и
  публикация на GitHub.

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

- `rootfs/` — то, что нужно для загрузки и текстового режима: `init`
  (sysctl-харденинг, `umask 077`, запуск фаервола), консольные утилиты,
  пресеты, анимация загрузки;
- `rootfs-gfx/` — графический слой: настройки Sway, панели Waybar, меню,
  скрипты `kos-dash`, `kos-menu`, `kos-settings`, `kos-cal`, `kos-window`
  (кнопки окон и трей свёрнутых), `kos-sidebar` (лаунчер окон), `kos-layout-*`
  (раскладка EN/RU и индикатор в часах), `kos-wallpaperd` (анимированные
  обои), `kos-welcome` и `kos-screenlock` (первый запуск и блокировка),
  ASCII-чашка, реестр приложений и ярлыки (`kos-shortcuts`, `kos-launch`,
  `kos-open`), полоса ярлыков `kos-desktop`, пиксельные иконки и шрифт «kOS
  Pixel», приложения/игры, инструменты безопасности, анонимности, пентеста и
  форензики (`kos-security`, `kos-firewall`, `kos-lock`, `kos-anon`,
  `kos-vault`, `kos-pentest` и др.), новогодний режим (`kos-festive`,
  `kos-festive-auto`, `kos-salute`, `kos-newyear-art` и спрайты
  `/usr/share/kos/festive/`), словари ru/en `/usr/share/kos/i18n/*.tsv`
  (`kos-lang`, `kos-lang-env`) и локальный APK-репозиторий
  `/usr/share/kos/repo/x86_64` с ключом `/etc/apk/keys/kos@kipyatochek.rsa.pub`.

Утилита `kos-fetch` (сбор информации о системе для панели) написана на Rust.
Исходник лежит в `rust/kos-fetch/`, собирается в статический бинарник под
Linux командой `build\build-rust.ps1` или `rust/build.sh`. Цвета и строка
`Theme:` берутся из `/run/kos/theme.env` при старте, поэтому при смене темы
`kos-daynight` перезапускает окно fetch.

Остальные виджеты рабочего стола — окна foot: `kos-dash` (ASCII-чашка, имя и
цитата) и `kos-sys` (системный монитор) написаны на shell и читают
`/run/kos/theme.env`; расставляет их `kos-arrange`. Полоса ярлыков
`kos-desktop --band` (Rust + SDL2) запускается Sway поверх `1:home`;
пиксельные `kos-settings-pixel`, `kos-cal-pixel` и полный режим
`kos-desktop` остаются в репозитории и в стандартном интерфейсе не
запускаются.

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

Картинки и ассеты рисуются кодом: `build/gen_wallpaper.py` (24 статичных
кадра обоев 1920x1080 с пиксельными солнцем, луной и свечением, ассеты
анимации `anim/` и `wallpaper.png`),
`build/gen_ui_assets.py` (иконки Nerd Font
`kos-icons`, логотип и пасхалки), `build/gen_theme_assets.py` (шаблоны
Waybar из палитры), `build/gen_cup.py` (ASCII-чашка для `kos-dash`,
`kos-fetch`, `kos-boot`, `shrc` и `kos-brand`), `build/gen_teapot.py`
(базовый чайник для TUI; в графической сборке `rootfs-gfx/usr/bin/kos-boot`
показывает ASCII-чашку). Бренд-помощник `kos-brand` и ассеты
`/usr/share/kos/brand/` (`kos-mug-*.png`, `kos-mug.svg`, `kos-mug.xpm`,
`kos-mug.ans`) описаны в `rootfs-gfx/usr/share/kos/brand/README.md`. Общая палитра и
расчёт времени суток для сборки — в `build/kos_theme.py`. Генераторы
пиксельных иконок и шрифта (`gen_pixel_icons.py`, `gen_pixel_font.py`)
остаются для пиксельного слоя (иконки ярлыков, шрифт «kOS Pixel»).

Проверка идёт в QEMU: `build/graphical-test.ps1` и `build/iso-test.ps1`
запускают систему, снимают скриншоты через монитор QEMU (`build/mon.py`) и
печатают конец системного лога. Смотреть скриншоты и лог всё равно нужно
глазами.

Браузер kOSb лежит в `kosb/`. Это браузер kOS на базе Chromium: отдельного
движка нет, страницы рендерит и сеть качает штатный Chromium. kOSb добавляет
локальную стартовую страницу в пиксельном стиле kOS
(`file:///usr/share/kosb/start.html`): официальный PNG-спрайт «Кружка >_»,
поиск DuckDuckGo/Google/Яндекс/Brave/Википедия и быстрые ссылки в
`localStorage`. Плюс профиль (0700) на ФС с поддержкой симлинков, приватные
флаги запуска (без синхронизации, фоновой сети, сетевого предсказания,
crash-дампов, телеметрии и автозапуска; WebRTC только через прокси; DoH) и
политики Chromium в образе (HTTPS-only, блокировка сторонних cookie, запрет
геолокации/уведомлений/камеры/микрофона, Privacy Sandbox off, поиск
DuckDuckGo по умолчанию, домашняя и новая вкладка — локальная стартовая
страница). Своих списков блокировки рекламы, подмены отпечатка, вертикальных
вкладок и сплит-вью нет — используются штатные возможности Chromium; история
и закладки открываются встроенными страницами Chromium (`Ctrl+H`,
`Ctrl+Shift+O`). Сам Chromium в репозиторий не входит: его нужно положить в
`kosb/runtime/chrome-win`. Подробности и честные ограничения — в
`kosb/README.md`.

## Эксперимент: своё ядро на Rust

В папке `kernel/` лежит отдельный эксперимент — маленькое ядро на Rust,
написанное с нуля. Оно не заменяет Linux в бета-образе, а живёт своей
жизнью: грузится в QEMU, выводит текст на экран и в COM-порт, читает
клавиатуру и понимает 148 команд: файлы и каталоги в памяти (`ls`, `cd`,
`mkdir`, `cp`, `mv`, `rm`, `tree`, `find`, `cat`, `head`, `tail`), текст и
хеши (`grep`, `sed`, `sort`, `uniq`, `cut`, `tr`, `hexdump`, `base64`,
`md5sum`, `sha256sum`), математику (`calc`, `seq`, `rand`, `base`, `factor`,
`gcd`), систему (`uptime`,
`mem`, `ps`, `kill`, `wait`, `date`, `cpuid`, `color`, `beep`, `reboot`,
`shutdown`) и всякое для души (`cowsay`, `coffee`, `fortune`, `banner`). В
shell есть аргументы, кавычки, переменные, пайпы `|`, редиректы `>`/`>>`/`<`,
алиасы и история.

Что уже есть (milestones 1–7): загрузка через multiboot, текстовый режим VGA,
serial-порт, PS/2-клавиатура через прерывания, PIC и таймер PIT на 100 Гц,
страничная память, аллокатор кучи, файловая система в памяти (ramfs с
каталогами), планировщик задач, своя GDT/IDT и обработчики исключений, сеть
(драйвер e1000, ARP, IPv4, ICMP — `ping` работает), пользовательские
программы в ring 3 со своими адресными пространствами, вытеснение
пользовательских задач по таймеру, диск (драйвер ATA PIO) и файловая система
FAT32 (чтение, запись, удаление, длинные имена, каталоги).

В milestone 7 добавлены процессы и сигналы: системные вызовы `fork`, `exec`
и `waitpid`; сигналы `SIGINT`, `SIGTERM` и `SIGKILL`; обработчики `SIG_DFL`,
`SIG_IGN` и своя функция; `Ctrl+C` в консоли посылает `SIGINT` программе на
переднем плане; команды `wait` и `kill` (например, `kill -9 <pid>`). В `/bin`
появились демонстрационные программы `forkdemo`, `sigtest` и `execdemo`;
команда `run hello` запускает программу из `/bin`, `run bad` показывает, что
попытка прочитать память ядра из пользовательского режима убивает только
процесс, а не ядро. Файлы с диска видны в `/disk` (`ls /disk`,
`cat /disk/readme.txt`).

В milestone 8 добавлены полноценные состояния задач и вытеснение ядра,
job control (`&`, `jobs`, `fg`, `bg`, группы процессов), `pipe`/`dup`/`dup2`/
`fcntl`/`FD_CLOEXEC`, 13 сигналов, маски, `sigaction`, `SIGCHLD`/`SIGSTOP`/
`SIGTSTP`/`SIGCONT`, пользовательская память (`brk`/`mmap`/`munmap`),
shebang и поиск программ в `PATH`, русская раскладка ЙЦУКЕН, Caps Lock,
стрелки и Home/End/Delete/PgUp/PgDn, ACPI-таблицы (`RSDP`/`RSDT`/`FACP`/
`DSDT`, `_S5`, reset), DHCP-клиент, UDP, TCP-клиент, DNS, а также `mkdir`/
`rmdir`/`mv` и `cd /disk` на FAT32.

В milestone 9 появился графический режим: VBE-фреймбуфер 1024x768x32, теневой
буфер экрана, пиксельный шрифт 8x16 с кириллицей, верхняя панель с часами RTC
и индикаторами, окно-терминал 80x25, PS/2-мышь (курсор, клики, фокус окна),
переключение в VGA-текст по `F1`, кнопке `TEXT` или командам `text`/`gfx off`
и обратно `gfx`; при отсутствии VBE — честный fallback в текстовый режим.

В milestone 10 добавлены copy-on-write `fork` (разделяемые страницы с
подсчётом ссылок и копированием при записи), demand-zero страницы для
`brk`/`mmap` (физическая память выделяется по первому обращению) и системный
вызов `mprotect` с `PROT_NONE`/`READ`/`WRITE`/`EXEC`; в `mem`/`lsmem` видна
статистика пула (used/peak, shared, cow faults, fork shared, demand faults).
Добавлены демо-программы `cowdemo`, `protdemo` и `demanddemo`, версия ядра —
`0.10`.

В milestone 11 добавлены пользовательские сокеты: системные вызовы 34–43
`socket`/`bind`/`listen`/`accept`/`connect`/`send`/`recv`/`sendto`/`recvfrom`/
`shutdown` (`src/socket.rs`), TCP-сервер и несколько TCP-соединений, UDP,
`read`/`write` на сокетах, блокирующие вызовы с `EINTR`, loopback для
`127.0.0.0/8` и собственного IP (работает и без NIC), статистика сокетов и
loopback в `netstat`. Демо-программы — `tcpdemo`, `udpdemo`, `tcpclient`.
Версия ядра — `0.11`.

Ядро прошло milestone 11; текущее состояние и ограничения — в
`kernel/README.md`.

Чего пока нет: DMA в драйвере диска, `alarm`/`sigwait`/`SA_RESTART`,
маршрутизации и сети за пределами DHCP/UDP/TCP/DNS (не больше 16 сокетов),
установки ядра на диск вместо загрузки через `-kernel`, а также графических
драйверов кроме VBE.

Запуск:

```powershell
cd kernel
.\build.ps1
.\run.ps1
```

Подробности — в `kernel/README.md`. Скриншоты milestone 7 —
`kernel/docs/screen-m7-fork.png`, `screen-m7-wait.png`, `screen-m7-sig.png`,
`screen-m7-ctrlc.png`, `screen-m7-exec.png`; milestone 8 — `screen-m8-fs.png`,
`screen-m8-jobs.png`, `screen-m8-net.png`, `screen-m8-kbd.png`; milestone 9 —
`screen-m9-desktop.png`, `screen-m9-mouse.png`, `screen-m9-toggle.png`,
`screen-m9-f1-text.png`, `screen-m9-fallback.png`; milestone 10 —
`screen-m10-cow.png`, `screen-m10-demand.png`, `screen-m10-prot.png`,
`screen-m10-regress.png`, `screen-m10-net.png`; milestone 11 —
`screen-m11-tcp.png`, `screen-m11-net.png`, `screen-m11-regress.png`,
`screen-m11-fallback.png` (логи — `kernel/docs/serial-m11-*.log`).

## Честные ограничения

- Система грузится в память (initramfs). Установщик `kos install` ставит на
  диск загрузчик, ядро, initramfs и раздел `/persist`; отдельного корня Linux
  на диске нет — это осознанная схема live-дистрибутива.
- kOSb — браузер kOS на базе Chromium (не отдельный движок и не форк):
  рендеринг и сеть — Chromium, kOSb добавляет лаунчер, приватные флаги,
  политики Chromium и локальную стартовую страницу.
- В QEMU графика рисуется программно (llvmpipe/lavapipe) и работает медленнее,
  чем на настоящем компьютере; тяжёлые 3D-игры не идут. `virtio-gpu-gl-pci`
  (virgl) на проверенном QEMU 11.1 ускорения не дал — гость остаётся на
  llvmpipe.
- ISO проверен в QEMU (BIOS + UEFI, установка на диск и загрузка с него); на
  реальной флешке и на разных прошивках он не тестировался. На некоторых
  прошивках может понадобиться режим совместимости (CSM/Legacy).
- Меню, настройки и календарь — текстовые (TUI в окнах foot); пиксельные
  `kos-settings-pixel`/`kos-cal-pixel` и полный режим `kos-desktop` в
  стандартном интерфейсе не запускаются, активна только полоса ярлыков
  `kos-desktop --band`. Нижний док и сайдбар — модули Waybar.
- Своё ядро на Rust — отдельный эксперимент: умеет текстовый и графический
  рабочий стол, сеть, пользовательские программы и сокеты (milestone 11), но
  не заменяет Linux в бета-образе; см. `kernel/README.md`.
- Анонимность и пентест ограничены составом образа: Tor/прокси включаются
  только если установлены, `hashcat`, `john`, `tshark`/`wireshark`, `nikto`,
  `hydra`, `metasploit`, `sqlmap` в образ не входят (см. разделы выше),
  анонимность не абсолютна.
- Безопасность рассчитана на одного пользователя `root`: пароль блокировки
  `kos-lock` задаётся вручную, фаервол включается из `kos-firewall`/`kos-security`
  (автозапуск — при наличии бэкенда).
- Анимированные обои `kos-wallpaperd` требуют python3, libcairo и
  libwayland-client (layer-shell); без них, а также при `reduce-motion`,
  остаются статичные кадры `wbg`.
- Flatpak в kOS не поддерживается и в бету не входит (осознанное решение).
- ARM64-сборка и Wi-Fi/Bluetooth-оборудование не проверялись: образ собран и
  протестирован для x86_64 в QEMU; Wi-Fi/Bluetooth-пакеты не добавлялись,
  на реальном железе беспроводные модули не тестировались.
- Свой APK-репозиторий содержит четыре пакета kOS (`kos-tools`,
  `kos-games`, `kos-docs`, `kos-meta`, версия `0.2.0-r0`); это локальный
  набор, а не замена полноценному репозиторию Alpine. Без сети работают
  `apk update` (с предупреждениями для внешних зеркал) и
  `apk add --no-network ...`; внешние `main`/`community` требуют интернет.
- Новогодний режим и языки: `kos-newyear.iso` — та же бета 0.2.0-beta с
  `enabled=1` в `/etc/kos/festive.conf`, отдельных отличий в ядре или
  пакетах нет; переводы ru/en покрывают перечисленные в разделе «Раскладка
  и язык» скрипты и словари, а не каждую строку в системе (например,
  собственные сообщения `kos-festive` и часть справок остаются на русском).
- Отдельного свежего снимка окна `kos-installer-gui` в `build/out` нет:
  установка на диск проверялась в QEMU, в галерее — снимок установленной
  системы `installed-bios.png`.
- Полные тексты редких лицензий (около 60 нестандартных выражений) в
  `licenses/` не включены — в `THIRD_PARTY_NOTICES.md` и `licenses/README.md`
  даны ссылки на aports/upstream; перед большим публичным запуском стоит
  показать комплектацию юристу.
- Без прав администратора QEMU работает медленнее.

## Безопасность

Система работает от одного пользователя `root` — это rescue-подобная
live-среда, а не многопользовательский дистрибутив. Опасные места всё же
закрыты:

- `/persist` (FAT32 с настройками) монтируется с `nosuid,nodev,noexec` и
  `umask=077`: на диске хранятся только данные — тема, пресеты, рекорды игр,
  заметки, конфиги ярлыков и безопасности. Пресеты читаются как обычные пары
  `ключ=значение`, а не исполняются как shell-скрипты.
- `/tmp` и `/dev/shm` монтируются как `tmpfs` с `mode=1777,nodev,nosuid,noexec`;
  в `init`, `/etc/profile` и `/etc/kos/shrc` выставлен `umask 077`, каталог
  `/root` доступен только владельцу (`700`), профиль kOSb — `700` (`600` для
  `Preferences`).
- При загрузке `init` применяет харденинг sysctl (dmesg/kptr_restrict,
  `ptrace_scope`, отключение bpf/perf/kexec, RASP, protected symlinks/
  hardlinks/fifos/regular, запрет ip_forward и редиректов, rp_filter,
  SYN-cookies, rfc1337) и `/etc/sysctl.d/99-kos.conf`.
- Фаервол `kos-firewall` применяется при загрузке (`kos-firewall boot`):
  входящие по умолчанию закрыты, разрешены loopback, established/related,
  DHCP-ответы, ICMPv6 ND и ICMP echo (настраивается), исходящие разрешены.
  Правила — `/etc/kos/firewall.conf` и `/persist/kos-firewall.conf`,
  настройки автозапуска — `/etc/kos/security.conf`.
- `kos-security` (и `kos security`) показывает сводку, проводит аудит и
  управляет фаерволом, блокировкой и sysctl. `kos-lock` хранит пароль только
  хэшем (`openssl passwd -6`, запасной SHA-256) в `/persist/kos-lock.conf`
  (600); этот же пароль использует `kos-screenlock` (swaylock проверяет его
  через PAM), без заданного пароля блокировка не включается.
- Параметр ядра `kos.run=` запускает только диагностические команды из
  allowlist: `kos-diag` и `kos-selftest` (можно писать с `/usr/bin/` или без).
  Произвольный shell-код в `kos.run=` отклоняется.
- Имена пресетов — только `[a-z0-9_-]+`. `kos preset apply` не принимает
  пути и `../`, `kos preset import` принимает только файл `<имя>.conf` с
  допустимым именем. Пресет — это текст `THEME=...`, `HOSTNAME=...`,
  `PROMPT_MODE=...`; команды из файла не выполняются.
- `kos-browser` принимает только URL со схемами `http://`, `https://` и
  `file://` и отклоняет аргументы, начинающиеся с `-` (флаги Chromium);
  профиль выбирается на ФС с поддержкой симлинков (`/persist/kosb-profile`
  или `/run/kos/kosb-profile` на FAT32) и имеет права `0700`; лог запуска —
  `/run/kos/browser.log`. Опасные разрешения (геолокация, уведомления,
  камера/микрофон) блокируются политиками Chromium (`kosb.json`), плюс
  используются приватные флаги запуска.
- Настройки ярлыков (`/persist/kos-shortcuts.conf`,
  `/persist/kos-desktop.conf`) — обычные текстовые файлы-данные: списки
  `app:`/`dir:`/`file:` и координаты, они не исполняются. `kos-open` только
  открывает папку или файл.
- Секреты `kos-vault` шифруются AES-256-CBC + PBKDF2-SHA256 (120000
  итераций), файл — `600`; `kos-encrypt` — AES-256-CBC + PBKDF2 с проверкой
  SHA-256; пароли не передаются в аргументах процессов.
- В образе есть `sudo` и `su` из пакетов Alpine; `sudo` проверен в QEMU.
  Система по-прежнему рассчитана на одного пользователя `root`.
- Релизные файлы подписываются GPG-ключом kOS (`keys/kos-release.asc`,
  отпечаток `3843 B7A5 57B5 ED15 BF67 2545 B984 A975 5517 343C`); приватный
  ключ в репозиторий не входит. Проверка:
  `gpg --import keys/kos-release.asc`,
  `gpg --verify build/out/SHA256SUMS.asc build/out/SHA256SUMS`,
  `sha256sum -c SHA256SUMS` и `gpg --verify build/out/kOS-beta.iso.asc
  build/out/kOS-beta.iso` (подробнее — [docs/release.md](docs/release.md)).

## Новогодний режим

Праздничное оформление kOS: зимние обои со снегом и ёлкой на буквах OS,
гирлянда в верхней панели, пункт «Праздник» в сайдбаре, звёздочка в доке,
новогодний экран блокировки и спрайт в `kos-welcome`.

- `kos-festive on|off|toggle|status|boot` — включение и выключение режима;
  состояние хранится в `/persist/kos-festive.conf` (`enabled=1`), без
  `/persist` — в `/run/kos/kos-festive.conf` до перезагрузки. `kos-festive
  is-on` возвращает 0, если режим включён; `kos-festive render-wallpaper`
  пересобирает обои с ёлкой под текущее разрешение.
- `kos-salute` — окно 740×550 с 12 PNG-кадрами салюта, часами 00:00 и
  надписью «С НОВЫМ ГОДОМ!» (`Enter` — повторить, `q`/`Esc` — закрыть).
  В авто-режиме `kos-salute --auto` окно само закрывается ровно в 00:02.
- `kos-festive-auto` — фоновый таймер из Sway: запускает салют только
  1 января по местному времени в окне 00:00–00:02 (часовой пояс — из темы
  или системы через `kos-newyear-lib`), причём салют сам закрывается в
  00:02. Если ПК включён до полуночи, салют стартует в 00:00; при входе в
  00:00–00:02 — сразу до 00:02; при входе в 00:02 и позже, днём 1 января или
  в другой день салют не запускается. Год пишется в
  `/persist/kos-festive-salute.done`, поэтому повторно в том же году салют
  не показывается. Таймер также сам включает режим 1 января, если его ещё не
  настраивали. Проверка — `kos-festive-auto --check` и `--window`, запуск
  вручную — `kos-festive-auto --fire`.
- В праздничном режиме `kos-screenlock` показывает отдельный экран
  блокировки `/etc/kos/kos-newyear-lock.png`, `kos-welcome` — спрайт ёлки и
  пункты «Праздничный режим» и «Салют 1 января в 00:00 (авто)», а `kos-dash`
  не запускается: ёлка впечатана в обои. Подробное устройство, флаги и
  интеграция — в [docs/newyear.md](docs/newyear.md).
- Новогоднее издание `kOS-newyear.iso` — та же бета 0.2.0-beta с включённым
  по умолчанию праздничным режимом (`/etc/kos/festive.conf`, `enabled=1`).
  Собирается `build\build-beta.ps1 -Newyear`; в `build\out` появляются
  `kOS-newyear.iso`, `kOS-newyear-initramfs.cpio.gz`, `kOS-newyear-vmlinuz`,
  `kOS-newyear.sha256`, `kOS-newyear.version`, `kOS-newyear-build.txt`
  (BIOS + UEFI). Обычная бета остаётся с классическим оформлением.

## Раскладка и язык

### Раскладка клавиатуры

- В Sway включены раскладки `us,ru` (`input type:keyboard xkb_layout us,ru`
  в `/etc/kos/sway/config`); `Super+Space` (`kos-layout-toggle`) и Caps Lock
  (`xkb_options grp:caps_toggle`) переключают EN/RU.
- В часах верхней панели (`kos-clock`) показывается текущая раскладка:
  «Вт, 6 мая 16:42 · RU». `kos-layout-watch` следит за сменой раскладки
  через Sway IPC (в том числе по Caps Lock) и посылает Waybar
  `SIGRTMIN+8`, поэтому подпись обновляется сразу.
- Настройки — `/etc/kos/layout.conf`: `layouts=us,ru`, `labels=EN,RU`,
  `waybar_signal=8`, `state_file=layout`; запасной state-файл —
  `/run/kos/layout`. Команды: `kos-layout-toggle`, `kos-layout-get`
  (`--index`, `--count`, `--name`, `--code`).

### Язык интерфейса

- `kos-lang get|set ru|en|toggle|list|conf` — переключение языка (по
  умолчанию `ru`). Язык хранится в `/persist/kos-lang.conf` (`KOS_LANG=ru`
  или `en`), без `/persist` — в `/run/kos/kos-lang.conf`.
- Выбрать язык можно также в `kos-settings` (пункт `[l]` «Язык интерфейса»)
  и в `kos-welcome` (пункт «Язык интерфейса»).
- Словари лежат в `/usr/share/kos/i18n/*.tsv` (колонки `ключ`, `ru`, `en`):
  `common`, `menu`, `welcome`, `keys`, `power`, `store`, `settings`,
  `security`, `waybar`, `lock`, `games`, `dash`. Скрипты подключают
  `/usr/bin/kos-lang-env` и используют функции `t`/`tf`; `kos-daynight
  --render` подставляет переведённые подписи Waybar, а `kos-lang set`
  применяет язык к рабочему столу (вызывает `kos-daynight apply`).
- Переведены меню, приветствие, горячие клавиши, меню питания, магазин,
  настройки, центр безопасности, подписи Waybar, ярлыки рабочего стола и
  экран блокировки.

## Локальный APK-репозиторий

В образе есть собственный подписанный APK-репозиторий kOS:

- `/usr/share/kos/repo/x86_64/` — четыре пакета версии `0.2.0-r0`:
  `kos-tools` (утилиты kOS и справки), `kos-games` (терминальные игры),
  `kos-docs` (документация и лицензии), `kos-meta` (метапакет, тянет
  остальные три); рядом `APKINDEX.tar.gz`, подписанный RSA256 (SHA-256).
- Публичный ключ — `/etc/apk/keys/kos@kipyatochek.rsa.pub`.
- Локальный репозиторий подключён в `/etc/apk/repositories` строкой
  `/usr/share/kos/repo` (рядом — штатные `main` и `community` Alpine v3.24).

Команды:

```sh
apk update                       # обновить индексы (локальный репозиторий читается без сети)
apk add --no-network kos-meta    # поставить все пакеты kOS из локального репозитория
apk add --no-network kos-tools   # или только нужный пакет
apk info kos-tools               # сведения о пакете
```

Без сети `apk update` печатает предупреждения для внешних зеркал Alpine
(`dl-cdn.alpinelinux.org`), но локальный репозиторий читает и показывает
`kOS 0.2.0-r0 x86_64 [/usr/share/kos/repo]` и доступные пакеты. Для установки
только из локального репозитория используйте `--no-network`; внешние пакеты
Alpine требуют интернет. Обёртки — `kos-pkg` (`search`, `info`, `install`,
`remove`, `update`, `upgrade`, `list`, `clean`) и `kos-store` (TUI-каталог).

Пересобрать репозиторий после изменения файлов `rootfs-gfx`:

```powershell
python build\kos_repo.py
```

Скрипт заново собирает `.apk`, `APKINDEX.tar.gz`, подпись и обновляет
публичный ключ; приватный ключ остаётся в `build/out/kos-repo.rsa`.

## Скриншоты

Обои лежат в репозитории: `rootfs-gfx/etc/kos/wallpaper.png` (дневной кадр
1920x1080), 24 статичных кадра — в `rootfs-gfx/etc/kos/wallpapers/`, ассеты
анимации — в `rootfs-gfx/etc/kos/wallpapers/anim/`. Свежие скриншоты рабочего
стола и приложений — в `docs/screenshots/` (1280x800, сняты в QEMU; часть —
в 0.2.0-alpha, часть — в 0.2.0-beta). Часть снимков сделана до появления
шапок окон с кнопками, сайдбара-лаунчера и анимированных обоев — обновление
снимков запланировано после QA:

- `docs/screenshots/desktop-day.png` — обычный рабочий стол днём: обои с
  пиксельным солнцем, `kos-dash` в центре, `kos-fetch` и `kos-sys` справа,
  панели Waybar и 10 ярлыков рабочего стола;
- `docs/screenshots/desktop-night.png` — обычный рабочий стол ночью
  (0.2.0-beta): лунная палитра, пиксельная луна, ярлыки и виджеты;
- `docs/screenshots/desktop-newyear.png` — новогодний рабочий стол
  (0.2.0-beta): обои с ёлкой и «С Новым годом.», гирлянда в верхней панели,
  пункт «Праздник» в сайдбаре, звёздочка в доке, ярлыки и виджеты;
- `docs/screenshots/files.png` — графический файловый менеджер
  `kos-files-gui`: `/persist`, созданная папка «Новая папка», места слева;
- `docs/screenshots/store.png` — магазин `kos-store`: каталог пакетов Alpine
  по разделам с размерами и статусом установки;
- `docs/screenshots/settings.png` — `kos-settings`, раздел «Экран и
  доступность», в том числе пункт `[5] Язык интерфейса (ru/en)`;
- `docs/screenshots/security.png` — центр безопасности `kos-security`:
  статус фаервола (nft), sysctl, права `/persist`, `/run/kos`, `/root`,
  `/tmp` и `/dev/shm`, профиль kOSb, блокировка;
- `docs/screenshots/games.png` — игра kOS Snake;
- `docs/screenshots/installed-bios.png` — рабочий стол системы 0.2.0-beta,
  установленной на диск и загруженной в QEMU (BIOS; результат `kos install`
  и `build/install-test.py`);
- `docs/screenshots/welcome.png` — окно приветствия `kos-welcome`
  (0.2.0-beta): тема, время и часовой пояс, праздничный режим, салют,
  магазин, обновления, бэкапы, безопасность, настройки, документация, язык
  интерфейса, «больше не показывать»;
- `docs/screenshots/lock.png` — экран блокировки `kos-screenlock` (swaylock);
- `docs/screenshots/salute.png` — окно «kOS — САЛЮТ» 740×550: 00:00,
  «С НОВЫМ ГОДОМ!», «1 ЯНВАРЯ 2027 · KOS 0.2.0», подсказка
  `ENTER — ПОВТОРИТЬ · Q — ЗАКРЫТЬ`;
- `docs/screenshots/terminal.png` — терминал в новогоднем режиме: команды
  `kos-festive status` и `kos-festive on`, гирлянда и пункт «Праздник»;
- `docs/screenshots/apk-repo.png` — английский интерфейс (`kos-lang set en`)
  и `apk update` в терминале: локальный репозиторий
  `kOS 0.2.0-r0 x86_64 [/usr/share/kos/repo]` и 4 доступных пакета (для
  внешних зеркал Alpine без сети выводятся предупреждения).

Другие скриншоты в репозитории:

- `kosb/preview.png` — стартовая страница kOSb;
- `kernel/docs/screen-m7-fork.png`, `screen-m7-exec.png`, `screen-m7-sig.png`,
  `screen-m7-ctrlc.png`, `screen-m7-wait.png` — ядро на Rust, milestone 7;
- `kernel/docs/screen-m8-*.png` — ядро на Rust, milestone 8 (файлы, job control,
  сеть, клавиатура);
- `kernel/docs/screen-m9-*.png` — ядро на Rust, milestone 9 (графический
  рабочий стол, мышь, переключение в текст);
- `kernel/docs/screen-m10-*.png` — ядро на Rust, milestone 10 (copy-on-write
  `fork`, demand-zero страницы, `mprotect`, регрессия и сеть);
- `kernel/docs/screen-m11-*.png` — ядро на Rust, milestone 11 (пользовательские
  сокеты, TCP-сервер и loopback, регрессия и fallback).

## Структура проекта

```
kOS/
├── rootfs/        # загрузка, init (sysctl, umask, фаервол), текстовый режим
├── rootfs-gfx/    # рабочий стол, панели, меню, виджеты, ярлыки, приложения,
│                  # безопасность/анонимность/пентест/форензика, пиксельный слой
├── build/         # сборка образов, генераторы обоев и ассетов, тесты в QEMU
├── assets/brand/  # бренд-пакет: логотип-кружка >_, фавиконы, social preview
├── games/         # игры kOS (косынка, doom)
├── rust/          # утилиты и приложения на Rust (kos-fetch, kos-snake, kos-desktop и др.)
├── tests/         # автотесты скриптов, шаблонов, ярлыков и гигиены
├── kernel/        # экспериментальное ядро на Rust (milestone 11)
├── kosb/          # браузер kOSb
└── concept/       # первые наброски
```

## Лицензия и благодарности

Собственный код kOS (оболочка, рабочий стол, утилиты, скрипты сборки,
сгенерированные ассеты) распространяется по лицензии PolyForm Noncommercial
1.0.0 (файл `LICENSE`): пользоваться, менять и распространять можно в
некоммерческих целях, продавать и использовать в бизнесе — нельзя.

Сторонние компоненты в образе сохраняют свои лицензии и под PolyForm NC не
попадают. Образ собирается из пакетов Alpine Linux v3.24 и включает, в
частности, компоненты под GNU GPL (Alpine-пакеты, Doom/doomgeneric), LGPL,
Apache-2.0, MIT, BSD, MPL-2.0, OFL-1.1 и другие; они распространяются как
отдельные неизменённые пакеты в одной сборке (mere aggregation), их лицензии не
меняются и не ограничиваются.

- `THIRD_PARTY_NOTICES.md` — полный список пакетов образа (имя, версия,
  лицензия, origin, коммит Alpine aports); генерируется скриптом
  `build/gen_third_party.py` из `build/pkgs/*.apk`.
- `licenses/` — канонические тексты основных лицензий; в `licenses/README.md`
  сопоставление SPDX-идентификаторов с файлами и указания, где взять тексты
  остальных лицензий.
- `SOURCE_OFFER.md` — письменное предложение исходного кода для
  GPL/LGPL/AGPL-компонентов (Alpine aports, зеркала Alpine, upstream; запрос
  через GitHub issues).
- `keys/kos-release.asc` и `build/sign-release.py` — публичный GPG-ключ
  kos-release и подпись релизных артефактов (SHA256SUMS, ISO, initramfs, ядро,
  sha256); приватный ключ в репозиторий не входит.
- ASCII-чашка «Cup of coffee» (используется в `kos-dash`, `kos-fetch`,
  `kos-boot`, приветствии терминала, `kos-welcome`, `kos-lock`, `kos-sysinfo`
  и `kos-brand`, файлы в `rootfs-gfx/etc/kos/ascii/`) взята с
  [texteditor.com/gallery/food](https://texteditor.com/gallery/food/#art-coffee),
  автор TextEditor.com, лицензия CC BY 4.0.
- Doom и doomgeneric — id Software и ozkl, лицензия GNU GPL v2, исходники в
  `games/doom/doomgeneric/`; `doom1.wad` — свободно распространяемый
  shareware-выпуск.

При сборке образа `LICENSE`, `THIRD_PARTY_NOTICES.md`, `SOURCE_OFFER.md` и
`licenses/` копируются в образ в `/usr/share/doc/kos/`.
