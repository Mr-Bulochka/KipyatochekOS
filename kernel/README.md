# kOS kernel — экспериментальное ядро на Rust (milestone 1)

Это отдельная экспериментальная ветка «своё ядро kOS на Rust». Она живёт в папке `kernel/`
и никак не связана с альфой в `rootfs/`, `build/` и `kosb/` — те файлы не менялись.

Цель milestone 1 — минимальное ядро, которое реально загружается в QEMU и работает:
выводит текст на экран (VGA) и в serial-порт (COM1), читает клавиатуру PS/2,
выполняет простые команды и показывает сообщение при исключении/панике вместо тройной ошибки.

## Что уже работает

- Загрузка через QEMU `-kernel` (multiboot1, ELF32).
- Вывод текста в VGA text mode (`0xB8000`, 80x25, прокрутка, курсор).
- Вывод в serial-порт COM1 (`0x3F8`, 115200 8N1) — дублируется всё, что пишется на экран.
- Клавиатура PS/2 (опрос портов `0x64`/`0x60`, set 1): латиница, цифры, пробел,
  Shift, Backspace, Enter.
- Простейший shell: строка ввода, редактирование Backspace, команды:
  - `help` — список команд;
  - `clear` — очистить экран;
  - `echo <текст>` — напечатать текст;
  - `about` — информация о ядре;
  - `reboot` — перезагрузка (порт `0xCF9`);
  - `fault` — тест обработчика исключений (деление на ноль);
  - `panic` — тест обработчика паники.
- Своя GDT и IDT: обработчики исключений CPU 0–31 (для #PF дополнительно печатается CR2).
  При исключении ядро печатает вектор, имя, код ошибки и останавливается (`cli; hlt`).
- Обработчик паники (`#[panic_handler]`): печатает сообщение, файл/строку и останавливается.

## Чего пока нет

- Прерываний нет: клавиатура опрашивается в цикле (`pause`), таймера нет.
- Нет paging и long mode: ядро работает в 32-битном защищённом режиме.
- Нет аллокатора памяти, планировщика, процессов, системных вызовов.
- Нет файловой системы, дисков, сети, мыши, звука.
- Нет Caps Lock, русской раскладки, стрелок и функциональных клавиш.
- Нет SMP и ACPI.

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

Результат: `kernel\target\i686-unknown-none\release\kos-kernel` (ELF32, ~38 КБ).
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

## Доказательства, что оно работает

В папке `docs/` лежат реальные результаты запуска в QEMU:

- `docs/screen-help.png` — скриншот VGA-экрана после команды `help`
  (получен через `.\run.ps1 -Headless -Keys "help"`).
- `docs/serial-help.log` — serial-лог загрузки и вывода `help`.
- `docs/serial-edit.log` — проверка Shift и Backspace (`echo ABC<bs><bs>Z` → `AZ`).
- `docs/serial-fault.log` — `fault`: `CPU EXCEPTION 0 (divide error)`, ядро остановилось.
- `docs/serial-panic.log` — `panic`: `KERNEL PANIC`, файл и строка, ядро остановилось.
- `docs/serial-reboot.log` — `reboot`: после перезагрузки снова печатается баннер загрузки.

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
- `linker.ld` — скрипт линкера: загрузка с 1 МиБ, `.multiboot` в начале, `.bss` под стек.
- `src/main.rs` — точка входа `_start` (asm), GDT, переход в `kmain`, паника.
- `src/interrupts.rs` — IDT, 32 заглушки исключений, обработчик исключений.
- `src/vga.rs` — драйвер VGA text mode.
- `src/serial.rs` — драйвер COM1.
- `src/console.rs` — вывод одновременно в VGA и serial, макросы `kprint!`/`kprintln!`.
- `src/keyboard.rs` — опрос PS/2-клавиатуры и таблица скан-кодов.
- `src/shell.rs` — строка ввода и команды.
- `src/io.rs` — `inb`/`outb`.
- `build.ps1`, `run.ps1`, `qmp_shot.py` — сборка, запуск в QEMU, скриншот.
- `docs/` — скриншот и serial-логи как доказательство работы.
