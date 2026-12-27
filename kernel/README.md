# kOS kernel — экспериментальное ядро на Rust (milestone 2)

Это отдельная экспериментальная ветка «своё ядро kOS на Rust». Она живёт в папке `kernel/`
и никак не связана с альфой в `rootfs/`, `build/` и `kosb/` — те файлы не менялись.

Milestone 1 — минимальное ядро, которое загружается в QEMU и умеет выводить текст,
читать клавиатуру опросом и обрабатывать исключения.
Milestone 2 — шаг вперёд: аппаратные прерывания, таймер, страничная адресация,
куча, ramfs, кооперативный планировщик и много новых команд shell.

## Что уже работает

### Загрузка и вывод
- Загрузка через QEMU `-kernel` (multiboot1, ELF32).
- Вывод текста в VGA text mode (`0xB8000`, 80x25, прокрутка, курсор).
- Вывод в serial-порт COM1 (`0x3F8`, 115200 8N1) — дублируется всё, что пишется на экран.
- Своя GDT и IDT: исключения CPU 0–31 (для `#PF` печатается CR2) и аппаратные IRQ 0–15.
- Обработчик паники (`#[panic_handler]`): сообщение, файл/строка, остановка.

### Прерывания и время
- PIC 8259 перенастроен: IRQ0..7 → векторы 32..39, IRQ8..15 → 40..47.
  Разрешены только IRQ0 (таймер) и IRQ1 (клавиатура).
- PIT (канал 0) настроен на 100 Гц: счётчик тиков, `uptime`, `ticks`, `sleep <ms>`.
- Клавиатура PS/2 работает через IRQ1: обработчик читает скан-код из порта `0x60`
  и кладёт символ в кольцевой буфер, shell забирает символы оттуда.
  Поддерживаются латиница, цифры, Shift, Backspace, Enter.
- RTC CMOS (`date`): дата и время в UTC (как их отдаёт RTC QEMU).

### Память
- Страничная адресация включена: identity map 0..64 МиБ страницами по 4 КиБ
  (16 таблиц по 1024 записи), CR0.PG и CR0.WP.
- Размер оперативной памяти читается из multiboot info (`mem_lower` + `mem_upper`).
- Куча 1 МиБ в `.bss` (не увеличивает размер ELF-файла): простой аллокатор
  со связным списком свободных блоков, разделением и склеиванием блоков.
- Команда `mem` показывает общую RAM, состояние paging, занято/свободно в куче и число файлов.

### Файлы (ramfs)
- Простая in-memory ФС: до 8 файлов, имена до 31 символа, данные лежат в куче.
- При загрузке создаются `readme.txt` и `hello.txt`.
- Команды: `ls`, `cat <file>`, `write <file> <text>`, `rm <file>`.
  При перезаписи файла старый буфер освобождается, при удалении — тоже.

### Планировщик
- Кооперативный планировщик на 3 задачи: `shell`, `idle`, `demo`.
- Переключение контекста — вручную на ассемблере (`context_switch` в `src/sched.rs`):
  сохраняются `ebp/ebx/esi/edi/esp`, у каждой задачи свой стек 8 КиБ.
- `shell` читает клавиатуру и вызывает `yield_now()`, когда ввода нет.
- `idle` выполняет `hlt` до следующего прерывания, `demo` увеличивает счётчик.
- Команда `ps` показывает задачи, состояние, число переключений и счётчик `demo`.

### Команды shell (22)
```
help                  - список команд
clear                 - очистить экран
echo <text>           - напечатать текст
about                 - информация о ядре
reboot                - перезагрузка (порт 0xCF9)
shutdown              - выключение (ACPI-порт QEMU 0x604)
uptime                - время с загрузки
ticks                 - тики PIT
mem                   - RAM, paging, куча, ramfs
color <fg> <bg>       - цвета VGA (0-15 или имена: black, blue, green, cyan,
                        red, magenta, brown, lightgray, darkgray, lightblue,
                        lightgreen, lightcyan, lightred, pink, yellow, white)
cpuid                 - вендор, модель, бренд и флаги CPU
ps                    - список задач планировщика
sleep <ms>            - сон по таймеру PIT (с отдачей управления)
beep [freq] [ms]      - писк PC speaker (по умолчанию 1000 Гц, 200 мс)
history               - последние 8 команд
date                  - дата/время из CMOS RTC (UTC)
ls                    - список файлов ramfs
cat <file>            - вывести файл
write <file> <text>   - создать/перезаписать файл
rm <file>             - удалить файл
fault                 - тест обработчика исключений (деление на ноль)
panic                 - тест обработчика паники
```

## Чего пока нет

- Планировщик кооперативный, без вытеснения по таймеру; нет user mode и системных вызовов.
- Paging только identity map на 64 МиБ, без demand paging и без отображения всей RAM.
- Нет загрузки ELF-программ, дисков, настоящей ФС на диске, сети, мыши.
- Нет Caps Lock, русской раскладки, стрелок и функциональных клавиш.
- Нет SMP и полноценного ACPI (только порт выключения QEMU).
- `beep` в headless-режиме QEMU не слышно (звук не выводится), но команда
  реально программирует канал 2 PIT и порт `0x61` и корректно завершается.

## Почему 32 бита, а не x86_64

Сначала ядро было собрано под `x86_64-unknown-none` (ELF64, long mode).
QEMU при загрузке через `-kernel` отказался его принимать:

```
qemu-system-x86_64.exe: Cannot load x86-64 image, give a 32bit one.
```

Multiboot-загрузчик QEMU понимает только 32-битные ELF. Поэтому сделан свой
target-спецификатор `i686-unknown-none.json` (x86, 32 бита, без SSE/MMX, soft-float ABI),
а `core` собирается из исходников через `-Z build-std=core` (нужен компонент `rust-src`).
Ядро стартует сразу в 32-битном защищённом режиме, который ему передаёт multiboot.

## Как собрать

Нужен Rust, установленный через rustup (в профиле пользователя, `%USERPROFILE%\.cargo\bin`).
Скрипт `build.ps1` сам проверит и при необходимости доустановит в профиль пользователя
(в систему ничего не ставится):

- тулчейн `nightly` (`rustup toolchain install nightly --profile minimal`);
- компонент `rust-src` (`rustup component add rust-src --toolchain nightly`).

Линковка идёт через `rust-lld.exe` из тулчейна (`<sysroot>\lib\rustlib\<host>\bin\rust-lld.exe`),
путь к нему скрипт подставляет в `CARGO_TARGET_I686_UNKNOWN_NONE_LINKER`.

```powershell
cd kernel
.\build.ps1
```

Если PowerShell блокирует запуск скриптов:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File .\build.ps1
```

Результат: `kernel\target\i686-unknown-none\release\kos-kernel` (ELF32, ~62 КБ).
Первая сборка может скачать в кэш cargo зависимости `compiler_builtins` для `build-std`.

## Как запустить

QEMU берётся из `D:\Tools\qemu\qemu-system-x86_64.exe` (можно переопределить `-Qemu`).
Память — 512 МБ, ускорение — TCG (чтобы не конфликтовать с другими программами).

```powershell
cd kernel

# Окно QEMU: печатать прямо в нём, serial пишется в out\serial.log
.\run.ps1

# Без окна: загрузиться, подождать, снять скриншот out\screen.png и выйти
.\run.ps1 -Headless

# Без окна + автоматически напечатать команду и нажать Enter перед скриншотом
.\run.ps1 -Headless -Keys "help"
```

Параметры: `-Memory` (по умолчанию 512), `-Seconds` (ожидание перед скриншотом),
`-QmpPort` (порт QMP для скриншота), `-NoBuild` (не собирать, если бинарника нет).

Скриншот делается через QMP (`qmp_shot.py`, только стандартная библиотека Python):
`send-key` для ввода текста и `screendump` в PNG.

Для проверки нескольких команд за один запуск есть `qmp_session.py`:

```powershell
python qmp_session.py --cmds "uptime|ticks|mem|ps|date" --shot out\screen.png
```

Он сам запускает QEMU без окна, вводит команды через QMP (через `|`), сохраняет
serial-лог (`out\serial.log`) и скриншот, затем закрывает QEMU.

## Доказательства, что оно работает

В папке `docs/` лежат реальные результаты запуска в QEMU:

- `docs/screen-help.png` — скриншот VGA-экрана после команды `help`.
- `docs/serial-help.log` — serial-лог загрузки и вывода `help`.
- `docs/screen-commands.png` — скриншот после серии команд, включая `color 14 1`
  (жёлтый текст на синем фоне), `history`, `sleep`, `beep`, `ps`.
- `docs/serial-commands.log` — serial-лог этой серии: `uptime` растёт
  (2.00 с → 11.45 с), `ticks` растут, `mem` показывает RAM/paging/кучу/ramfs,
  `cpuid` печатает `AuthenticAMD` и `QEMU Virtual CPU version 2.5+`,
  `date` печатает дату RTC, `ls/cat/write/rm` работают с ramfs,
  `ps` показывает 3 задачи и растущее число переключений.
- `docs/serial-edit.log` — проверка Shift и Backspace через IRQ1 (`echo AB<bs><bs>Z` → `Z`,
  `echo Hello Shift` → `Hello Shift`).
- `docs/serial-shutdown.log` — `shutdown`: QEMU завершился по ACPI-порту.
- `docs/serial-reboot.log` — `reboot`: после перезагрузки снова печатается баннер загрузки.
- `docs/serial-fault.log` — `fault`: `CPU EXCEPTION 0 (divide error)`, ядро остановилось.
- `docs/serial-panic.log` — `panic`: `KERNEL PANIC`, файл и строка, ядро остановилось.

Проверить самому:

```powershell
cd kernel
.\build.ps1
.\run.ps1 -Headless -Keys "help"
Get-Content out\serial.log
```

## Файлы

- `Cargo.toml` — пакет `kos-kernel`, без внешних зависимостей.
- `.cargo/config.toml` — target `i686-unknown-none.json` и флаги линковки.
- `i686-unknown-none.json` — описание target'а (x86, 32 бита, no_std, без SSE).
- `linker.ld` — скрипт линкера: загрузка с 1 МиБ, `.multiboot` в начале, `.bss` под стек и кучу.
- `src/main.rs` — точка входа `_start` (asm), GDT, переход в `kmain`, паника, порядок инициализации.
- `src/interrupts.rs` — IDT, 32 заглушки исключений, 16 заглушек IRQ, общий `irq_handler`.
- `src/pic.rs` — перенастройка PIC 8259, маска IRQ, EOI.
- `src/pit.rs` — таймер PIT 100 Гц, тики, `uptime`, `sleep`, PC speaker `beep`.
- `src/keyboard.rs` — драйвер PS/2-клавиатуры через IRQ1 и кольцевой буфер символов.
- `src/memory.rs` — включение paging (identity map 64 МиБ) и размер RAM из multiboot.
- `src/allocator.rs` — аллокатор кучи 1 МиБ со связным списком свободных блоков.
- `src/ramfs.rs` — простая in-memory ФС (файлы в куче).
- `src/sched.rs` — кооперативный планировщик и переключение контекста (asm).
- `src/rtc.rs` — чтение даты/времени из CMOS RTC.
- `src/cpuid.rs` — информация о процессоре через CPUID.
- `src/vga.rs` — драйвер VGA text mode (цвета, прокрутка, курсор).
- `src/serial.rs` — драйвер COM1.
- `src/console.rs` — вывод одновременно в VGA и serial, макросы `kprint!`/`kprintln!`.
- `src/shell.rs` — строка ввода, история и все команды.
- `src/io.rs` — `inb`/`outb`/`outw`, `io_wait`.
- `build.ps1`, `run.ps1`, `qmp_shot.py`, `qmp_session.py` — сборка, запуск в QEMU, скриншоты и сессии команд.
- `docs/` — скриншоты и serial-логи как доказательство работы.

## Что дальше

- Вытесняющий планировщик по таймеру и нормальные состояния задач (sleep/blocked).
- User mode, системные вызовы, загрузка ELF-программ из ramfs.
- Отображение всей доступной RAM и более честный аллокатор (например, buddy/slab).
- Файловая система на диске (ATA/ramdisk) вместо ramfs.
- Caps Lock, русская раскладка, стрелки, функциональные клавиши.
- ACPI-таблицы, перезагрузка/выключение без привязки к портам QEMU, SMP.
