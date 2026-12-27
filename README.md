# kOS — KipyatochekOS

**Настоящая загрузочная Linux-система**, а не сайт и не макет: своё ядро,
свой `initramfs`, свой PID 1, TUI-десктоп, графический Sway-десктоп в
тёплой кофейной палитре и браузер kOSb на базе Chromium. Всё запускается
в портативном QEMU **без прав администратора**.

> «Всё ещё кипяток.»

---

## Что уже работает

### Загрузка и система
- Настоящее ядро Linux (`vmlinuz-virt`) + собственный `initramfs` на busybox.
- Анимация загрузки: `kOS` посимвольно разворачивается в `KIPYATOCHEKOS`.
- ASCII-чайник: 8 кадров вращения (генерируются `build/gen_teapot.py`).
- `udev`, DHCP, `/dev/shm`, шрифты, кэши — всё поднимается из `init`.
- Режимы: `alpha` (графика), `tui` (текстовый десктоп), `minimal` (чистая консоль).
- Постоянный диск: 512 МБ FAT32 (`build/out/persist.img`), монтируется в
  `/persist`; тема, пресеты и счётчик загрузок переживают перезагрузку.

### Графический десктоп (Sway, тёплый кофейный десктоп)
- Тайловый Wayland-десктоп Sway. Домашний стол — набор плавающих панелей,
  остальные столы — обычный тайлинг. Модификатор — **Alt**:
  `Alt+ЛКМ` двигает окно за любую точку (включая тайловое), `Alt+ПКМ`
  меняет размер.
- Домашний стол `1:home` повторяет референс:
  - слева — постоянный сайдбар Waybar: Дом, Терминал, Файлы, Браузер,
    Настройки, Корзина;
  - в центре — ASCII-чашка, имя KipyatochekOS и цитата
    «Маленький дистрибутив для больших дел» — кипяточек;
  - справа сверху — fetch: OS, ядро, uptime, пакеты, shell, разрешение,
    DE/WM, тема, иконки, шрифт;
  - справа снизу — системный монитор: CPU, MEM, SWAP и таблица процессов;
  - внизу — док-пилюля по центру и карточка `kOS · всё ещё кипяток.`;
  - сверху — панель со знаком `kOS`, Wi-Fi, звуком, русскими датой и
    временем и янтарной кнопкой-точкой выхода.
- Меню разделов — по `Alt+Space` (пункты `1`..`8`, закрыть — `q`).
- Рабочие столы: `1:home`, `2:term`, `3:web`, `4:files`, `5:music`, `6:sys`.
  Приложения открываются на своих столах, домашний стол остаётся чистым.
- Палитра: почти чёрный тёплый фон `#0d0906`, панели `#080503`, рамки
  `#3a2819`, терракотовый акцент `#d98b5f`, кремовый текст `#eadccb`,
  приглушённый `#a6927e`. Шрифт — CaskaydiaCove NF (кириллица и Nerd Font).
- Обои — тонкие топографические волны на тёплой кофейной воде и песочное
  солнце у горизонта. ASCII-чашка с паром генерируется `build/gen_cup.py`
  (крупная для центра, мини — для fetch).
- Арт чашки — «Cup of coffee» (6 строк × 11 символов) с
  [texteditor.com/gallery/food](https://texteditor.com/gallery/food/#art-coffee),
  автор TextEditor.com, лицензия CC BY 4.0; используется и для центральной
  чашки, и для мини-чашки в fetch.

### kOSb
- Chromium внутри kOS: запускается из меню или по `Alt+B`.
- Свой профиль, тёмная тема, русский язык, ASCII-стартовая страница.
- Keyboard-first расширение: `j/k`, `d/u`, `gg/G`, `f` (подсказки ссылок).
- kOSb — это **портативный Chromium с брендингом и своим профилем**, а не
  перекомпилированный с нуля форк Chromium (см. «Честно об ограничениях»).

### Пресеты и темы
- `mint` (по умолчанию), `dark`, `alert`, `pentest`, `coder`.
- СУПЕР-пресет `kos preset super` меняет всё сразу.
- Тема пишется в `/persist/theme`; пресеты и темы применяются в TUI.
- Графический десктоп держит фирменную тёплую кофейную палитру.

---

## Запуск

### Графический десктоп (alpha)
```powershell
build\run-kos.cmd
```
или
```powershell
powershell -ExecutionPolicy Bypass -File build\run-kos.ps1 -Initrd build\out\kOS-alpha-initramfs.cpio.gz
```

### TUI-десктоп
```powershell
build\run-kos-tui.cmd
```

### Minimal (чистая консоль)
```powershell
build\run-kos-minimal.cmd
```

### ISO (для флешки)
```powershell
python build\mkiso.py
```
Готовый образ: `build\out\kOS-alpha.iso` (BIOS + UEFI, syslinux/isolinux).
Писать на флешку — Rufus (режим DD) или `dd`.

### Пересборка
```powershell
powershell -ExecutionPolicy Bypass -File build\build-alpha.ps1
```

> QEMU лежит портативно в `D:\Tools\qemu` — установка и админ не нужны.
> Выход из QEMU: `Ctrl+A`, затем `X`.

---

## Управление

### Графический десктоп (Sway, модификатор Alt)
| Клавиши | Действие |
|---------|----------|
| `Alt+Return` | терминал (foot), тайлинг на столе `term` |
| `Alt+B` | kOSb (Chromium) |
| `Alt+E` | файловый менеджер |
| `Alt+M` | музыка |
| `Alt+S` | системный монитор (`top`) |
| `Alt+Space` | открыть/закрыть меню разделов |
| `Alt+Q` | закрыть окно |
| `Alt+Shift+Q` | выход из kOS (swaynag) |
| `Alt+F` | полноэкранный режим |
| `Alt+Shift+Space` | плавающее/тайловое окно |
| `Alt+H/J/K/L` | фокус влево/вниз/вверх/вправо |
| `Alt+Shift+H/J/K/L` | переместить окно |
| `Alt+Shift+T` / `S` / `D` | табы / стопка / обычная раскладка |
| `Alt+Tab` / `Alt+Shift+Tab` | следующее / предыдущее окно |
| `Alt+1..6` | рабочие столы |
| `Alt+Shift+1..6` | перенести окно на стол |
| `Alt+R` | перезагрузить конфиг Sway |
| `Alt+Shift+I` | скрытая диагностика раскладки (в serial) |

Меню по `Alt+Space`: `1`..`8` — разделы, `q` — закрыть. Иконки сайдбара и
дока кликабельны. Мышь работает, но не обязательна.
`Alt+ЛКМ` в любой точке окна — перетаскивание, `Alt+ПКМ` — изменение размера.

### TUI-десктоп
| Клавиша | Действие |
|---------|----------|
| `1`..`6` | разделы: Дом, Терминал, Файлы, kOSb, Настройки, Система |
| `:` | ввод команды |
| `q` | выход в консоль |

Примеры команд:
```
kos info
kos preset list
kos preset apply pentest
kos preset super
kos theme alert
kos coffee
kos secret
kos selftest
```

---

## Постоянный диск

`build/out/persist.img` — 512 МБ FAT32, подключён как virtio-blk (`/dev/vda`).
Внутри:
- `/persist/boot.count` — счётчик загрузок (доказывает, что запись живёт);
- `/persist/theme` — выбранная тема;
- `/persist/presets/` — пользовательские пресеты (bind-mount в `/etc/kos/presets`).

Проверить самому:
```
kos persist
kos selftest
```
`kos selftest` пишет маркер в `/persist/.selftest` и проверяет, что он читается
после перезагрузки.

---

## Структура
```
kOS/
├── concept/                 # макет-концепт
├── rootfs/                  # базовый initramfs: init, TUI, busybox-утилиты
│   ├── init                 # PID 1
│   ├── etc/kos/presets/     # пресеты
│   ├── etc/kos/boot-anim/   # кадры чайника
│   └── usr/bin/             # kos, kos-tui, kos-boot, kos-readkey, kos-selftest,
│                            # kos-session
├── rootfs-gfx/              # графический слой поверх Alpine
│   ├── etc/kos/sway/        # конфиг Sway (Alt, tiling_drag, столы, рамки)
│   ├── etc/kos/waybar/      # config+style.css (верх), bottom (док),
│   │                        # sidebar (левое меню)
│   ├── etc/kos/ascii/       # ASCII-чашка и логотип
│   ├── etc/xdg/foot/        # терминал, панели и меню
│   ├── etc/kosb/            # стартовая страница и расширение kOSb
│   └── usr/bin/             # kos-menu, kos-dash, kos-fetch,
│                            # kos-sys, kos-clock, kos-arrange, kos-icons,
│                            # kos-ip, kos-files, kos-music, kos-settings,
│                            # kos-browser
├── build/
│   ├── mkcpio.py            # сборка initramfs (newc cpio)
│   ├── mkfat.py             # постоянный диск FAT32
│   ├── mkiso.py             # ISO (pycdlib + syslinux)
│   ├── apkfetch.py          # скачивание Alpine-пакетов
│   ├── gen_teapot.py        # генератор ASCII-чайника
│   ├── gen_wallpaper.py     # генератор обоев (волны и солнце)
│   ├── gen_cup.py           # генератор чашки и мини-чашки для fetch
│   ├── preview_art.py       # локальное превью чашки без QEMU
│   ├── gen_ui_assets.py     # иконки и блочный знак kOS
│   ├── build.ps1            # базовая сборка
│   ├── build-alpha.ps1      # alpha: Alpine + Sway + Chromium
│   ├── run-kos.ps1/.cmd     # запуск
│   └── graphical-test.ps1   # headless-тест со скриншотами
└── kosb/                    # браузер kOSb (Chromium, Windows-портатив)
```

---

## Честно об ограничениях

- **initramfs живёт в памяти.** Система загружается в RAM; постоянными являются
  только `/persist` (FAT32) и то, что туда пишут пресеты/тема. Полноценный
  установщик на диск — следующий шаг, а не спрятанная «магия».
- **kOSb — не форк Chromium с нуля.** Это Chromium с брендингом, своим профилем,
  стартовой страницей и расширением. Полная пересборка Chromium требует
  Linux-хоста с root и часов сборки; здесь её физически негде сделать.
- **Графика — программная.** В QEMU нет GPU, поэтому Sway/Chromium рендерятся
  через llvmpipe/pixman. На реальном железе с GPU будет быстрее.
- **ISO проверен в QEMU.** BIOS-загрузка через isolinux и UEFI через
  `syslinux.efi`; на некоторых прошивках может понадобиться режим CSM/legacy.
- **Без прав администратора** WHPX может быть недоступен — QEMU тогда
  использует TCG (медленнее, но работает).

---

## Скриншоты

- `build/out/gfx77-2.png` (и `build/out/gfx77-1.png`) — финальный домашний
  стол: тёплая кофейная палитра, чашка «Cup of coffee», сайдбар, fetch,
  монитор, док-пилюля и карточка «всё ещё кипяток».
- `build/out/gfx78-2.png` (и `build/out/gfx78-1.png`) — меню разделов по
  `Alt+Space` на финальной сборке.
- `build/out/gfx31-5.png` — архивный снимок kOSb (Chromium) с ASCII-стартовой
  страницей из ранней холодной палитры.
- `build/out/gfx32-2.png` — архивный снимок тайлового терминала на столе
  `term` из ранней холодной палитры.

> «Всё ещё кипяток.» — статус kOS
