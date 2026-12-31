# kOS kernel — экспериментальное ядро на Rust (milestone 11)

Это отдельная экспериментальная ветка «своё ядро kOS на Rust». Она живёт в папке `kernel/`
и никак не связана с альфой в `rootfs/`, `build/` и `kosb/` — те файлы не менялись.

- Milestone 1 — минимальное ядро: загрузка в QEMU, VGA/serial, клавиатура опросом, исключения.
- Milestone 2 — PIC, PIT 100 Гц, IRQ1, paging, куча, ramfs, кооперативный планировщик, 22 команды.
- Milestone 3 — shell как в минимальном rescue-дистрибутиве: **127 команд** по категориям,
  каталоги и пути в ramfs, куча 2 МиБ, кавычки, переменные, алиасы, пайпы `|`,
  перенаправления `>`, `>>`, `<`, операторы `;`, `&&`, `||`, постраничный `more`/`less`.
- Milestone 4 — сеть в ядре: драйвер Intel e1000 (PCI + MMIO, опрос колец RX/TX),
  Ethernet, ARP с таблицей, IPv4, ICMP echo (`ping`), статический адрес
  10.0.2.15/24 и шлюз 10.0.2.2; команды `ifconfig`/`ip`, `arp`, `ping`, `netstat`.
- Milestone 5 — пользовательские программы (ring 3) и системные вызовы:
  GDT с сегментами ring 3 и TSS, `int 0x80`, отдельное адресное пространство,
  загрузчик ELF32, программы `hello`, `echo`, `counter`, `bad`, `spin`, команда `run`,
  вытеснение пользовательских задач по таймеру, `ps`/`kill` для процессов.
- Milestone 6 — работа с диском: драйвер **ATA PIO** (LBA28, чтение/запись секторов),
  файловая система **FAT32** (BPB/MBR, FAT, каталоги, LFN, чтение/запись/удаление),
  автоматическое монтирование на `/disk`, команды `disks`, `mount`, `ls`/`cat`/`df`/`write`/`cp`/`append`/`touch`/`rm`.
- Milestone 7 — `fork`/`exec`/`waitpid` и сигналы: копия адресного пространства,
  файловых дескрипторов и обработчиков при `fork`; `exec` с `argv`/`envp` и сохранением pid;
  `waitpid`; `SIGINT`/`SIGTERM`/`SIGKILL`, обработчики `SIG_DFL`/`SIG_IGN`/своя функция,
  `kill`, `Ctrl+C`; программы `forkdemo`, `sigtest`, `execdemo`.
- **Milestone 8** — полноценные состояния задач и вытеснение ядра; job control
  (`&`, `jobs`, `fg`, `bg`, группы процессов); `pipe`/`dup`/`dup2`/`fcntl`/`FD_CLOEXEC`
  и POSIX `waitpid`; 13 сигналов, маски, `sigaction`, `SA_NODEFER`, вложенные
  обработчики, `SIGCHLD`/`SIGSTOP`/`SIGTSTP`/`SIGCONT`, `Ctrl+C`/`Ctrl+Z` по группе;
  пользовательская память (`brk`/`mmap`/`munmap`) и новые syscall'ы (`stat`, `lseek`,
  `unlink`, `chdir`, `getcwd`, `time`, `getppid`, `setpgid`/`getpgid`);
  shebang и поиск программ в `PATH`; русская раскладка ЙЦУКЕН, Caps Lock, стрелки,
  Home/End/Delete/PgUp/PgDn, F1–F12 и редактирование строки с UTF-8 и историей;
  ACPI-таблицы (`RSDP`/`RSDT`/`FACP`/`DSDT`, `_S5`, reset) и `shutdown`/`reboot`;
  сеть: DHCP-клиент, UDP, TCP-клиент, DNS; FAT32 `mkdir`/`rmdir`/`mv` и `cd /disk`.
- **Milestone 9** — графический режим и рабочий стол: VBE-фреймбуфер
  **1024x768x32** (Bochs/QEMU VBE DISPI + линейный фреймбуфер PCI BAR0, отображён
  в ядро на `0xE2000000`), теневая копия экрана, примитивы (пиксель, прямоугольник,
  пиксельный шрифт 8x16 из VGA BIOS + кириллица), фон-градиент, верхняя панель
  с часами RTC и индикаторами, окно-терминал 80x25 с выводом shell и курсором,
  PS/2-мышь (IRQ12: стрелка-курсор, клики, фокус окна, кнопка TEXT), переключение
  в VGA-текст по **F1**, клику по кнопке TEXT или команде `text`/`gfx off`
  (с сохранением текста, восстановлением VGA-регистров и шрифта) и обратно `gfx`;
  при отсутствии VBE — честный fallback в VGA-текст. Команды `gfx`, `text`;
  всего **148 команд**.
- **Milestone 10** — память: **copy-on-write `fork`** (счётчики ссылок на страницы
  пула, PTE-биты COW/demand, обработка `#PF` из ring 3 с возвратом через `iret`),
  **demand-zero** для `brk`/`mmap` (страницы выделяются по первому обращению),
  **`mprotect`** (`PROT_NONE`/`READ`/`WRITE`/`EXEC`, приватная копия расшаренных
  страниц при выдаче записи), syscall 33 `mprotect`, статистика пула в `mem`/`lsmem`;
  программы `cowdemo`, `protdemo`, `demanddemo`.
- **Milestone 11** — пользовательские сокеты: syscall'ы 34–43 `socket`/`bind`/
  `listen`/`accept`/`connect`/`send`/`recv`/`sendto`/`recvfrom`/`shutdown`
  поверх e1000/IPv4 и loopback, TCP-сервер и несколько TCP-соединений
  (`src/socket.rs`), UDP-сокеты, `read`/`write` на сокетах, блокирующие вызовы
  с `EINTR`, loopback для `127.0.0.0/8` и собственного IP (работает и без NIC),
  статистика сокетов и loopback в `netstat`; программы `tcpdemo`, `udpdemo`,
  `tcpclient`.

## Что работает

### Загрузка и вывод
- Загрузка через QEMU `-kernel` (multiboot1, ELF32).
- Вывод текста в VGA text mode (`0xB8000`, 80x25, прокрутка, курсор).
  Кириллица выводится своими глифами: при загрузке в plane 2 дописываются
  глифы 0x80..0xC1 (строчные/прописные `А..Я`, `а..я`, `Ё`, `ё`), при этом
  ASCII-глифы BIOS не затираются. UTF-8 декодируется в `vga::write_bytes`.
- Вывод в serial-порт COM1 (`0x3F8`, 115200 8N1) — дублируется всё, что пишется на экран;
  в serial уходит UTF-8.
- Своя GDT и IDT: исключения CPU 0–31 (для `#PF` печатается CR2) и аппаратные IRQ 0–15.
- Обработчик паники (`#[panic_handler]`): сообщение, файл/строка, остановка.

### Графический рабочий стол и мышь (milestone 9)
- **VBE и фреймбуфер** (`src/gfx.rs`): поиск VGA-устройства через PCI
  (`pci::find_vga`, QEMU std VGA `1234:1111`), Bochs VBE DISPI через порты
  `0x1CE/0x1CF` (ID `0xB0C0..0xB0C6`, XRES/YRES/BPP/VIRT_WIDTH, ENABLE=0x41 —
  LFB+enable), проверка считанных параметров. BAR0 (в QEMU `0xfd000000`)
  отображается в ядро через `memory::map_framebuffer` по адресу `0xE2000000`
  (страницы uncached PCD/PWT, supervisor-only, до 4 МиБ). Формат 32bpp BGRX.
- **Примитивы рисования**: `put_px`, `fill_rect`, `draw_glyph_code`, `draw_text`,
  `draw_text_centered`; одновременно пишут в теневой буфер `SHADOW` (1024x768 u32,
  3 МиБ в `.bss`) и в MMIO-фреймбуфер. Теневой буфер используется для быстрого
  восстановления области под курсором мыши.
- **Шрифт**: при инициализации до включения VBE шрифт читается из VGA plane 2
  (256 глифов по 32 байта, строки 0..15) в `FONT[8192]`; ASCII-глифы BIOS и
  кириллические глифы 0x80..0xC1 сохраняются. При переключении в VGA-текст шрифт
  восстанавливается в plane 2 (линейный фреймбуфер использует ту же VRAM и затирает
  его). Кириллица: прописные в строках 2..9, строчные — 6 строк в строках 4..9.
- **Рабочий стол**: вертикальный градиентный фон; верхняя панель (30 px) с надписями
  `kOS 0.11`, `GRAPHICS`, `FOCUS: NONE|TERMINAL`, `LAYOUT: EN|RU`, `CAPS`, часами
  `HH:MM:SS` из CMOS RTC (обновляются в `gfx::poll_ui` раз в секунду) и кнопкой
  `TEXT`; окно-терминал `kOS Terminal - shell` (648x432) с рамкой, заголовком
  (`CLICK TO FOCUS` / `FOCUSED`), клиентской областью 80x25 (8x16) и подчёркнутым
  курсором.
- **Терминал**: `console.rs` при активной графике направляет весь вывод shell
  в `gfx::console_write` (и дублирует в serial). Реализованы сетка 80x25,
  прокрутка, перенос после 80-й колонки, `\n`, `\r`, Backspace, Tab, управляющие
  коды shell 0x10/0x11/0x12 (влево/вправо/стереть до конца строки), UTF-8 декодер
  и кириллические глифы, перерисовка только изменившихся клеток.
- **Мышь PS/2** (`src/mouse.rs`): порт 0x60/0x64, включение aux-порта (0xA8),
  запись байта конфигурации 0x47 (IRQ12+IRQ1+трансляция), сброс/включение мыши
  (0xF6/0xF4), частота 100 Гц, разрешение, масштаб 1:1; IRQ12 разрешён в PIC
  (`pic::unmask(2)` + `unmask(12)`), обработчик IRQ12 в `interrupts.rs`. Пакеты
  3 байта (sync-бит 3, кнопки, dx/dy со знаком), координаты ограничиваются
  экраном, стрелка-курсор 12x19 рисуется поверх фреймбуфера с восстановлением фона
  из `SHADOW`. Клик ЛКМ: внутри окна — фокус (`FOCUS: TERMINAL`, голубая рамка и
  заголовок), по кнопке `TEXT` — запрос перехода в VGA-текст (обрабатывается в
  `gfx::poll_ui`), по рабочему столу — снятие фокуса. `gfx status` показывает
  разрешение, LFB, активный режим, фокус, позицию мыши, число и координаты кликов.
- **Переключение режимов**: `switch_to_text()` выключает VBE (ENABLE=0), снимает
  защиту CRTC (регистр 0x11 бит 7), восстанавливает сохранённые при загрузке
  VGA-регистры (misc, sequencer, CRTC 0..24, graphics, attribute 0..20 с
  re-enable bit5), восстанавливает шрифт в plane 2, копирует сетку терминала в
  текстовый буфер `0xB8000` (атрибут 0x07) и ставит курсор. `switch_to_graphics()`
  снимает символы из `0xB8000` в сетку, включает VBE и перерисовывает рабочий стол.
  F1 в графическом режиме перехватывается клавиатурой (`gfx::request_text_mode`),
  в текстовом — по-прежнему вызывает help. Команды: `gfx [on|off|status]`/`desktop`,
  `text` (синоним `gfx off`).
- **Fallback**: если VGA-устройство не найдено, ID Bochs VBE не подходит или режим
  не подтвердился, `gfx::init()` возвращает false, ядро печатает
  `gfx: VBE unavailable, staying in VGA text mode` и остаётся в VGA-тексте
  (проверено на `-vga cirrus`: `gfx status` → `VBE unavailable (VGA text mode only)`,
  shell и все команды milestone 8 работают).

### Прерывания, время и клавиатура
- PIC 8259 перенастроен: IRQ0..7 → векторы 32..39, IRQ8..15 → 40..47.
  Разрешены только IRQ0 (таймер) и IRQ1 (клавиатура).
- PIT (канал 0) настроен на 100 Гц: счётчик тиков, `uptime`, `ticks`, `sleep <ms|Ns>`.
- RTC CMOS (`date`): дата и время в UTC; syscall `time()` возвращает Unix-время.
- Клавиатура PS/2 через IRQ1 (`src/keyboard.rs`):
  - латиница и русская раскладка **ЙЦУКЕН**, переключение `Ctrl+Shift`,
    `Alt+Shift`, клавишами `F5`/`F12` и командой `layout [en|ru|toggle]`;
  - `Shift`, `Ctrl`, `Alt`, **Caps Lock** (индикатор в `layout`);
  - стрелки, Home/End, PgUp/PgDn, Insert/Delete (E0-префикс), F1–F12
    (ANSI-последовательности);
  - `Ctrl+C` → `on_ctrl_c()`, `Ctrl+Z` → `on_ctrl_z()`, `Ctrl+L/U/D/X/V`;
  - символы кладутся в кольцевой буфер как UTF-8 (кириллица — 2 байта).
- Редактор строки shell (`src/shell.rs`): курсор, вставка/удаление/Backspace
  с учётом UTF-8 boundary, Left/Right/Home/End/Delete, история Up/Down,
  Ctrl+L/U, Tab-дополнение, F-клавиши: F1 help, F2 clear, F3 history, F4 ps,
  F5/F12 переключение раскладки, F6 jobs, F7 df, F8 mount, F9 free, F10 uptime,
  F11 version.

### Память (milestone 8 + 10)
- Страничная адресация включена: identity map 0..64 МиБ страницами по 4 КиБ
  (16 таблиц по 1024 записи), CR0.PG и CR0.WP.
- Размер оперативной памяти читается из multiboot info (`mem_lower` + `mem_upper`).
- Куча **2 МиБ** в `.bss`: простой аллокатор со связным списком свободных блоков,
  разделением и склеиванием блоков.
- Окно физической памяти `0xE1000000` (до 256 страниц) для чтения ACPI-таблиц;
  MMIO PCI-устройств отображается на `0xE0000000` (uncached). В пользовательские
  каталоги страниц копируются только supervisor-PDE (identity map, MMIO, окно).
- Пул пользовательских страниц — 1024 страницы (4 МиБ) в `.bss`, из него же
  берутся каталоги и таблицы страниц процессов. Для каждой физической страницы
  хранится счётчик ссылок `POOL_REFS`; `alloc_page` ставит 1, `free_page`
  уменьшает и возвращает страницу в пул только при нуле.
- **Copy-on-write `fork`** (`clone_user_space_cow` + `mark_parent_cow`): таблицы
  страниц копируются, физические страницы расшариваются (refcount +1), а
  записываемые пользовательские PTE в ребёнке и (после успешного `spawn_forked`)
  в родителе переводятся в read-only с программным битом `PTE_COW` (0x200);
  страницы данных не копируются. Родительский TLB сбрасывается перезагрузкой CR3.
  При записи в такую страницу `#PF` из ring 3 обрабатывается в ядре: если
  `refs > 1`, выделяется новая страница и содержимое копируется, иначе (последний
  владелец) просто возвращается writable-бит; PTE обновляется, `invlpg`, возврат
  через `iret` повторяет инструкцию. Read-only страницы при `fork` расшариваются
  без COW-бита и становятся writable только через приватную копию при `mprotect`.
- **Demand-zero**: рост `brk` и `mmap` создают PTE без present-бита с маркером
  `PTE_DEMAND` (0x400) и логическими правами user/writable. Первое обращение из
  ring 3 (`#PF` с `P=0`) или доступ ядра через `translate`/`copy_*_user`
  материализует нулевую страницу с сохранением прав; `munmap`/уменьшение `brk`/
  `free_user_space` корректно снимают как present, так и demand-заготовки.
  Загрузчик ELF и стек по-прежнему отображаются сразу.
- **`mprotect(addr, len, prot)`** (syscall 33): `PROT_NONE` оставляет страницу
  present, но supervisor-only (user-бит снят — ring 3 получает `#PF`, а
  `copy_from_user`/`check_user_range` отклоняют буфер); `PROT_READ`/`PROT_EXEC`
  дают read-only user-страницу и снимают COW (расшаренные страницы остаются
  read-only благодаря refcount); `PROT_WRITE` при `refs > 1` или COW создаёт
  приватную копию (`mprotect_make_writable`), иначе ставит writable. Demand-заготовки
  обновляются на месте. Проверяются выравнивание адреса, диапазон
  `[0x40000000, 0x80000000)`, отображённость всех страниц и валидность `prot`;
  `len == 0` возвращает 0, ошибки — `-1`. `PROT_EXEC` не даёт аппаратного NX
  (32-битный paging без PAE его не имеет).
- **Запись ядра в пользовательскую память**: `check_user_range` допускает
  COW-страницы и demand-заготовки для записи, а `copy_to_user` перед записью
  ломает CoW (чтобы syscall/доставка сигнала не испортили страницу другого
  процесса через identity map).
- **Статистика**: `mem` и `lsmem` показывают пул (`used/1024`, peak, shared/peak,
  `cow faults`/`copies`/`reuse`, `fork shared`, `demand faults`), а также RAM,
  paging, кучу и ramfs.

### Планировщик и job control
- Состояния задач: `Ready`, `Running`, `Sleeping`, `Blocked`, `Stopped`, `Zombie`.
  Причина блокировки: `None`, `Input`, `Child`, `Pipe`.
- `on_tick()` (IRQ0, 100 Гц) будит задачи, у которых истёк `wake_tick`, и вытесняет
  **все** задачи, включая задачи ядра, по кванту 5 тиков (50 мс). `sleep_ms`/
  `sleep_ticks` переводят задачу в `Sleeping`; `block_current(kind)` — в `Blocked`;
  `wake`/`wake_kind` будят ожидающих; `wait_pid` блокирует shell до завершения ребёнка.
- `kill`/сигналы будят заблокированные `read(0)`/`waitpid`/`pipe` с `-EINTR` (`-4`).
- Таблица задач: 3 задачи ядра (`shell` pid 0, `idle` pid 1, `demo` pid 2) и
  5 слотов пользовательских процессов (pid 3..7); у задачи есть `parent`, `reaped`,
  `pgid`, `stop_sig`, `stop_reported`, `slice`, `wake_tick`, `block_kind`.
- Job control (`src/job.rs`, `src/shell.rs`, `src/cmd_sys.rs`): таблица заданий
  на 8 записей, `run -b` и синтаксис `команда &` запускают в фоне, `jobs`
  показывает `[id] pid Running|Stopped (signal N)|Done (...) name`, `fg`/`bg`
  работают с номером задания, `fg` делает группу foreground и ждёт её завершения.
- Группы процессов: `setpgid`/`getpgid`, `pgid` у задачи, `FOREGROUND_PGID`;
  `Ctrl+C`/`Ctrl+Z` посылают сигнал всей foreground-группе, фоновые задания
  не затрагиваются. `kill` с отрицательным pid шлёт сигнал группе.
- POSIX-статусы: `exit << 8`, остановка `0x7f | (sig << 8)`, продолжение `0xffff`;
  `encode_exit`, `encode_signal`, `encode_stop`, `status_to_code`.
- `ps` показывает PID, имя, тип, состояние (`running`/`ready`/`sleeping`/`blocked`/
  `stopped`/`zombie`), переключения, PGID и код выхода/сигнал.

### Пользовательский режим и системные вызовы
- **GDT** (`src/gdt.rs`): kernel code `0x08`, kernel data `0x10`, user code `0x1B`,
  user data `0x23`, TSS `0x28`; TSS.esp0 обновляется при переключении на процесс.
- **Адресные пространства**: ядро identity-map 0..64 МиБ supervisor-only; у каждого
  процесса свой каталог страниц (копии supervisor-PDE + пользовательские страницы
  U/S=1); при `fork` страницы расшариваются по CoW, `brk`/`mmap` растут лениво
  (demand-zero). Код/данные грузятся на `0x40000000`, стек — 16 КиБ на `0x7FFEC000..0x7FFF0000`.
- **Загрузчик ELF32** (`src/user.rs`): `ELF32`, little-endian, i386, `ET_EXEC`,
  `PT_LOAD` (`p_filesz` копируется, `p_memsz - p_filesz` обнуляется), стек, проверка входа.
- **Программы в `/bin`** (ramfs, встроены через `include_bytes!`): `hello`, `echo`,
  `counter`, `bad`, `spin`, `forkdemo`, `sigtest`, `execdemo`, `showargs`, `heapdemo`,
  `pipedemo`, `sigchld`, `groupdemo`, `cowdemo`, `protdemo`, `demanddemo`;
  скрипты `/bin/script.ksh` и `/tmp/script.ksh` (`#!/bin/showargs script-opt`).
- **Запуск по shebang и PATH**: `exec`/`run` читает первую строку `#!интерпретатор [arg]`,
  подставляет интерпретатор (с поиском в PATH), аргумент и путь к скрипту:
  `run script.ksh alpha beta` → `argv = [/bin/showargs, script-opt, /bin/script.ksh, alpha, beta]`.
  Короткое имя ищется в `/bin`, затем в каталогах `PATH` (`/bin:/`); shell также
  умеет запускать программы из PATH как обычные команды (`showargs direct1`).
- **Файловые дескрипторы** (`src/fd.rs`): таблица 16 fd на процесс, объекты файлов
  с refcount (console, ramfs/FAT32-файл, pipe-концы, сокеты); `pipe`, `dup`, `dup2`,
  `fcntl(F_GETFD/F_SETFD/F_GETFL/F_SETFL)`, `FD_CLOEXEC` (закрывается при `exec`),
  блокирующее чтение pipe (`BlockKind::Pipe`), наследование при `fork`; сокет
  получает refcount и закрывается при последней ссылке (FIN/RST).
- **Системные вызовы `int 0x80`** (номер в `eax`, аргументы `ebx/ecx/edx/esi`,
  результат в `eax`):
  1 `write`, 2 `exit`, 3 `read` (консоль/файл/pipe), 4 `getpid`, 5 `yield`,
  6 `sleep`, 7 `open(path, len, flags)` (`O_CREAT`/`O_TRUNC` и др.),
  8 `close`, 9 `fork`, 10 `exec`, 11 `waitpid(pid, status, options)`
  (`WNOHANG=1`, `WUNTRACED=2`, POSIX-статус, группы), 12 `kill(pid, sig)`
  (отрицательный pid — группа), 13 `signal`, 14 `sigreturn`,
  15 `pipe`, 16 `dup`, 17 `dup2`, 18 `fcntl`, 19 `brk`, 20 `mmap`, 21 `munmap`,
  22 `stat` (64-байтная структура `Stat`), 23 `lseek`, 24 `unlink`,
  25 `chdir`, 26 `getcwd`, 27 `time`, 28 `getppid`, 29 `sigaction`,
  30 `sigprocmask` (`SIG_BLOCK`/`SIG_UNBLOCK`/`SIG_SETMASK`),
  31 `setpgid`, 32 `getpgid`, 33 `mprotect(addr, len, prot)`
  (`PROT_NONE=0`, `PROT_READ=1`, `PROT_WRITE=2`, `PROT_EXEC=4`),
  34 `socket(domain, type, protocol)`, 35 `bind(fd, sockaddr, len)`,
  36 `listen(fd, backlog)`, 37 `accept(fd, sockaddr, addrlen)`,
  38 `connect(fd, sockaddr, len)`, 39 `send(fd, buf, len)`,
  40 `recv(fd, buf, len)`, 41 `sendto(fd, {buf,len,addr})`,
  42 `recvfrom(fd, {buf,len,addr})`, 43 `shutdown(fd, how)`.
  `sockaddr_in` — 16 байт: family LE (`AF_INET=2`), port BE, IPv4 4 байта,
  padding; `sendto`/`recvfrom` принимают указатель на структуру `AddrIoArgs`
  из 4 u32 (fd, buf, len, addr), потому что `esi` занят LLVM в inline asm.
- **Сигналы**: `SIGHUP=1`, `SIGINT=2`, `SIGQUIT=3`, `SIGKILL=9`, `SIGUSR1=10`,
  `SIGUSR2=12`, `SIGPIPE=13`, `SIGALRM=14`, `SIGTERM=15`, `SIGCHLD=17`,
  `SIGCONT=18`, `SIGSTOP=19`, `SIGTSTP=20`. Очередь на 16 сигналов, маска
  заблокированных, `sigaction` с `handler`/`mask`/`flags`/`trampoline`
  (`SA_NODEFER`), стек сохранённых кадров до 4 (вложенные обработчики),
  `SIGCHLD` при exit/stop/continue, `SIGSTOP`/`SIGTSTP` останавливают процесс,
  `SIGCONT` продолжает, `SIGKILL` не перехватывается. Действия по умолчанию:
  завершить (код `128+sig`), остановить или игнорировать.
- **Исключения из ring 3**: `#PF` (вектор 14) сначала пытается обработать
  `user::handle_user_page_fault` (demand-zero или CoW) и при успехе возвращается
  через `iret`; неразрешённые исключения ядро печатает как `[user] pid ... killed
  by exception ...` (для `#PF` — CR2 и пометка `user protection violation` /
  `kernel memory is protected`) и завершает только процесс (код `128+vector`,
  для `#PF` — 142); исключения ring 0 останавливают ядро.
- **Программы**:
  - `hello` — приветствие, PID, argc/argv, env, чтение `/hello.txt`.
  - `echo` — читает строку с клавиатуры через `read(0)` до Enter; `EINTR` → код 130.
  - `counter` — печатает 1..10 с `sleep(50)`.
  - `bad` — читает память ядра `0x00100000` → `#PF` (error=0x5), код 142.
  - `spin` — бесконечный цикл в ring 3 (проверка вытеснения и Ctrl+C).
  - `forkdemo` — `fork`, наследование fd, `waitpid` с POSIX-статусом `0x00002a00`.
  - `sigtest` — ловит `SIGINT`, игнорирует `SIGTERM`, печатает `alive`, убивается `SIGKILL`.
  - `execdemo` — `exec("/bin/hello", ["hello","from-execdemo","arg2"])`.
  - `showargs` — печатает pid/ppid/argc/argv/env/PATH/cwd.
  - `heapdemo` — `brk` (рост/уменьшение), `mmap`/`munmap`, `stat`, `lseek`, `time`,
    `chdir`/`getcwd`, относительный `stat` на `/disk`, `open(O_CREAT)`/`unlink`.
  - `pipedemo` — `pipe`, `FD_CLOEXEC`, `dup`, `fork`+`dup2`+`exec showargs`,
    чтение из pipe (147 байт в тесте).
  - `sigchld` — маска `SIGUSR1`, вложенный `SIGUSR2` (depth=2), `SIGCHLD`,
    `waitpid` с `WNOHANG`, `WUNTRACED` (stop 19, статус `0x0000137f`), `SIGCONT` → exit 5.
  - `groupdemo` — родитель и ребёнок в одной группе; `Ctrl+C` завершает обоих (130).
  - `cowdemo` — `mmap` (4 страницы) + `brk` + локальная переменная на стеке;
    `fork`, ребёнок пишет свои значения (CoW-копии), родитель пишет страницу 0,
    пока ребёнок жив (копия при `refs > 1`), после `waitpid` пишет страницу 1
    (reuse без копии); проверяет, что данные родителя и ребёнка изолированы.
  - `protdemo` — `mprotect`: ошибки аргументов (unaligned/unmapped/len 0),
    `PROT_READ` (запись из ring 3 → `#PF`, код 142), `PROT_NONE` (ядро отклоняет
    `write()` с `-1`, чтение из ring 3 → `#PF`), `mprotect(PROT_READ)` +
    `mprotect(PROT_WRITE)` на CoW-странице (приватная копия, родитель не меняется),
    запись после `mprotect(PROT_READ)` на CoW-странице → `#PF`.
  - `demanddemo` — `mmap` 64 страницы без выделения физических страниц; трогает
    только 0/32/63, проверяет нули в нетронутой странице, `fork` + CoW страницы 0
    + demand-страницы 40/41 в ребёнке и родителе, ленивый `brk` (3 страницы).
  - `tcpdemo` — TCP-сервер и клиент через loopback `127.0.0.1:7000`: `socket`/
    `bind`/`listen`/`accept`/`connect`, `send`/`recv`, `write`/`read` на сокете,
    `shutdown(SHUT_WR)` → EOF, повторный `bind` → -1, `connect` на закрытый порт → -1.
  - `udpdemo` — UDP через loopback `127.0.0.1:7001`: `bind`/`recvfrom`/`sendto`
    на сервере и `connect`/`send`/`recv` + `sendto`/`recvfrom` на клиенте.
  - `tcpclient` — пользовательский TCP-клиент к произвольному адресу:
    `run tcpclient <ip> <port> [text]` (проверен с host echo `10.0.2.2:7777`).

### Пользовательские сокеты (milestone 11)
- `src/socket.rs`: таблица из 16 сокетов с refcount; TCP-состояния `Closed`/
  `Listen`/`SynSent`/`SynRecv`/`Established`/`FinWait1`/`FinWait2`/`CloseWait`/
  `LastAck`/`TimeWait`, очередь `accept` на 4 соединения, буфер приёма 4 КиБ,
  отправка чанками до 1400 байт с ожиданием ACK и повтором (1.5 с), SYN с
  повтором каждые 300 мс и таймаутом 3 с, эфемерные порты с 49152, закрытие
  FIN/RST и уборка осиротевших сокетов по таймауту 2 с. Один порт — один
  слушатель (`bind` занятого порта возвращает -1), одновременно можно держать
  несколько TCP-соединений и слушателей.
- UDP-сокеты: `bind`/`connect`/`send`/`recv`/`sendto`/`recvfrom`, очередь из
  2 датаграмм по 1024 байта, порты UDP отдельные от TCP; порты 68 (DHCP) и
  53 (DNS) по-прежнему обслуживаются ядром, остальные идут в сокеты, затем в
  старую команду `udp` (порт 4444).
- **Loopback** (`src/net.rs`): адреса `127.0.0.0/8` и собственный IP не уходят
  в e1000/ARP, а кладутся в очередь из 8 пакетов и разбираются в `net::poll()`;
  поэтому TCP/UDP-демо работают даже с `--no-net` (без NIC). SYN на закрытый
  локальный порт получает RST; `shutdown(SHUT_WR)` и закрытие шлют FIN.
- Блокирующие `connect`/`accept`/`send`/`recv`/`sendto`/`recvfrom` крутят
  `net::poll()`, спят по тику PIT и возвращают `-4` (`EINTR`) при отложенном
  сигнале; `read`/`write` на fd сокета работают как `recv`/`send`.
- `netstat` показывает строки `Sockets: tcp active/listeners, rx/tx bytes, udp,
  rx/tx dgrams` и `Loopback: rx/tx packets`; счётчики TCP-сегментов идут через
  совместимый фасад `src/tcp.rs` (команда `tcp` использует его же).

### Сеть (milestone 8)
- Драйвер **Intel e1000** (`src/e1000.rs`): PCI 0, MMIO на `0xE0000000`, кольца
  RX/TX по 64 дескриптора, опрос (`net::poll()`), MAC из RAL/RAH/EEPROM.
- Сетевой стек (`src/net.rs`): Ethernet II, ARP (таблица 16 записей, ответ на
  запросы для своего IP), IPv4 (проверка checksum, без фрагментации), ICMP echo.
  Конфигурация динамическая: `our_ip()`, `netmask()`, `gateway()`, `dns_server()`,
  `set_ip_config()`; по умолчанию `10.0.2.15/24`, gw `10.0.2.2`, DNS `10.0.2.3`.
- **DHCP-клиент** (`src/dhcp.rs`): DISCOVER → OFFER → REQUEST → ACK (broadcast,
  порты 68/67, опции 53/1/3/6/51/54, xid, lease). Запускается при загрузке
  (таймаут 3000 мс, QEMU SLIRP отвечает с задержкой около секунды) и командой
  `dhcp`; при неудаче остаётся статический адрес. Печатает `net: dhcp bound ...`.
- **UDP** (`src/net.rs`): `udp_send`/`udp_send_raw` с checksum, диспетчер
  `handle_udp` (порт 68 → DHCP, 5353 → DNS, 4444 → ответ для команды `udp`).
- **DNS-клиент** (`src/dns.rs`): A-запрос (UDP 53, ID, RD), разбор ответа с
  compression pointers, CNAME пропускаются, проверка rcode/ID, 2 попытки;
  команды `dns <name>`, `nslookup <name>`, `dns server <ip>`.
- **TCP** (`src/socket.rs`, фасад `src/tcp.rs`): активное открытие SYN → SYN-ACK →
  ACK с checksum и ARP/маршрутом, пассивное открытие (listen/accept), seq/ack,
  передача чанками по 1400 байт с ожиданием ACK и повтором, приём в буфер 4096
  байт, ACK на входящие сегменты, FIN/ACK при закрытии, RST → `connection refused`.
  Несколько TCP-соединений и слушателей; shell-команда `tcp` использует одно
  соединение через `tcp::connect/send/recv/close`.
- **Команды**: `ifconfig [ip [mask] [gw] | dhcp]`, `ip [addr|link|route|set ...]`,
  `arp [-c]`, `ping [-c N] <ip>`, `netstat` (кадры, ARP, IPv4, ICMP, UDP, TCP,
  DHCP/DNS-конфиг), `dhcp [status]`, `dns`/`nslookup`, `tcp <ip> <port> [text...]`,
  `udp <ip> <port> <text...>`.
- Проверено в QEMU user-mode: DHCP при загрузке и командой (`10.0.2.15`, lease 86400s),
  `ping 10.0.2.2`, `dns example.com` → `172.66.147.243`, TCP echo к host-серверу
  `10.0.2.2:7777` (`ECHO:hello-tcp`), UDP echo к `10.0.2.2:9999`
  (`UDP-ECHO:hello-udp`), `netstat` показывает UDP/TCP-сегменты и ARP-таблицу.
  Без NIC (`-NoNet`) `net::init` возвращает false, команды выдают ошибки, shell работает.

### ACPI и питание
- `src/acpi.rs`: поиск RSDP в EBDA и `0xE0000..0xFFFFF`, RSDT, FACP, DSDT,
  разбор AML `_S5` (SLP_TYPa/SLP_TYPb), `PM1a_CNT_BLK`/`PM1b_CNT_BLK`, reset register
  (FACP offset 116), список таблиц (FACP/APIC/HPET/WAET).
- Команда `acpi [poweroff|reboot]` печатает таблицы, `_S5` и значения shutdown/reset;
  `shutdown`/`halt`/`poweroff` выключают машину через ACPI (fallback на порт QEMU),
  `reboot` перезагружает через ACPI reset (fallback на `0xCF9`).
- Проверено: `shutdown` завершает QEMU; `reboot` даёт вторую загрузку в serial-логе;
  в `docs/serial-m8-acpi.log` видны обе загрузки, `_S5: SLP_TYPa=0 ... shutdown 0x2000`.

### Диск и FAT32 (milestone 6 + 8)
- **ATA PIO** (`src/ata.rs`): primary/secondary master/slave, `IDENTIFY`, чтение
  (`0x20`) и запись (`0x30` + `FLUSH CACHE`), LBA28, сектора 512 байт.
- **FAT32** (`src/fat32.rs`): BPB/MBR (типы `0x0B`/`0x0C`), обе копии FAT, FSInfo,
  цепочки кластеров, каталоги/подкаталоги, 8.3 + LFN (UTF-16 → UTF-8, кириллица,
  суррогатные пары), чтение/запись/удаление файлов, **`mkdir`** (кластер с `.`/`..`,
  `ATTR_DIRECTORY`, LFN), **`rmdir`** (проверка пустоты, освобождение цепочки),
  **`rename`/`mv`** (переименование и перенос в другой каталог, overwrite файла,
  обновление `..`, запрет вложить каталог в себя), `dir_parent_cluster`,
  `update_dotdot`, `write_new_dir_entry(..., attr)`.
- **VFS и CWD shell** (`src/vfs.rs`): `shell_cwd`/`set_shell_cwd`/`normalize`/`abs_path`;
  все файловые команды разрешают относительные пути от текущего каталога shell,
  в том числе внутри `/disk`; `mkdir_p`. `cd /disk` и `cd ..` работают.
- **Команды**: `ls`, `cd`, `pwd`, `stat`, `rm`, `cp`, `mv`, `mkdir`, `rmdir`,
  `realpath`, `pushd`/`popd`/`dirs`, `disks`, `mount`, `df`, `cat`, `write`, `append`,
  `touch`, `head`, `tail`, `wc`, `grep`, `hexdump`, `base64`, `md5sum`/`sha1sum`/`sha256sum`,
  `crc32` и др. читают/пишут `/disk` через vfs.
- Проверено в QEMU с `out/disk.img`: `cd /disk`, `pwd` → `/disk`, `ls`, `cat readme.txt`,
  `mkdir testdir`, `mkdir testdir/sub`, `write testdir/sub/a.txt hello-disk`,
  `mv testdir/sub/a.txt testdir/b.txt`, `cat testdir/b.txt` → `hello-disk`,
  `rm testdir/b.txt`, `rmdir testdir/sub`, `rmdir testdir`, `cd ..`, `pwd` → `/`,
  `df` показывает FAT32 (64496K, 128992 clusters).

### Shell: синтаксис и возможности
- Аргументы разделяются пробелами и табуляцией; кавычки `'...'` и `"..."`,
  экранирование `\`, переменные `$NAME`, `${NAME}`, `$?`, `~`.
- Пайпы `cmd1 | cmd2` (до 16 стадий, 64 КиБ на стадию), перенаправления
  `>`, `>>`, `<` (ramfs), операторы `;`, `&&`, `||`.
- Алиасы `alias`/`unalias`, история последних 16 команд (`history`), Tab-дополнение,
  редактирование строки со стрелками/Home/End/Delete/UTF-8, история Up/Down.
- Фон: `команда &` и `run -b ...`; задания в `jobs`, управление `fg`/`bg`;
  `wait [pid]` / `wait -n` (WNOHANG) для фоновых детей.
- Встроенная справка `help`, `help <команда>`, `man <команда>`.

## Полный список команд (148)

### Файлы и ramfs (31)
Команды `ls`, `cat`, `head`, `tail`, `wc`, `more`/`less`, `write`, `append`, `file`,
`stat`, `cp`, `touch`, `rm`, `cmp`, `df`, `test`, `mkdir`, `rmdir`, `mv` и текстовые
фильтры понимают пути `/disk/...` (FAT32) и относительные пути от CWD shell.
- `ls [-l] [-a] [path]...` — список файлов и каталогов.
- `cd [dir]` — сменить каталог (включая `/disk` и `..`); без аргумента — в `/`; `cd -`.
- `pwd` — показать текущий каталог.
- `mkdir [-p] <dir>...` — создать каталоги (ramfs и FAT32).
- `rmdir <dir>...` — удалить пустые каталоги (ramfs и FAT32).
- `rm [-r] [-f] <path>...` — удалить файлы/каталоги (на `/disk` — файлы).
- `cp [-r] <src>... <dst>` — копировать файлы (ramfs ↔ диск); каталоги только ramfs.
- `mv <src>... <dst>` — переместить/переименовать (ramfs и FAT32).
- `touch <file>...`, `stat <path>...`, `tree [path]`, `find [path] [-name pattern]`,
  `du [-h] [path]`, `df`, `cat [-n]`, `head [-n N]`, `tail [-n N]`, `wc [-l] [-w] [-c]`,
  `more`/`less`, `write <file> <text>`, `append <file> <text>`, `file`, `basename`,
  `dirname`, `realpath`, `mkfile`, `cmp`, `pushd`, `popd`, `dirs`.

### Текст (25)
`echo`, `printf`, `grep`, `sort`, `uniq`, `cut`, `tr`, `rev`, `tac`, `nl`, `tee`,
`hexdump`/`od`/`xxd`, `base64`, `md5sum`, `sha1sum`, `sha256sum`, `crc32`, `strings`,
`upper`, `lower`, `rot13`, `fold`, `sed` — с прежними возможностями (см. `help <cmd>`).

### Математика и утилиты (26)
`calc`/`expr`, `seq`, `rand`, `yes`, `true`, `false`, `test`/`[`, `base`, `hex`, `bin`,
`oct`, `dec`, `sleep`, `time`, `factor`, `gcd`, `lcm`, `prime`, `primes`, `uuid`,
`sum`, `roman`, `dice`, `coin`.

### Система (51)
- `uptime`, `ticks`, `mem`, `free`, `lsmem`, `ps`, `sysinfo`, `date`, `uname`,
  `whoami`, `id`, `tty`, `hostname`, `about`, `version`, `clear`, `motd`.
- `kill [-SIG] <pid>` — послать сигнал процессу (по умолчанию `SIGTERM`;
  `-9`/`-KILL`, `-INT`/`-2`, `-TERM`/`-15`, `-STOP`/`-19`, `-CONT`/`-18`, `-TSTP`/`-20`;
  отрицательный pid — группе); `shell`/`idle` защищены, `demo` останавливается.
- `run [-b] <program> [args]...` / `exec` — запустить программу ring 3 из `/bin`
  или по пути (включая shebang и поиск в PATH); `-b` — в фоне.
- `wait [pid] [-n]` — дождаться ребёнка и напечатать POSIX-статус/код.
- `jobs`, `fg [job]`, `bg [job]` — список заданий, foreground/background.
- `layout [en|ru|toggle]` — раскладка клавиатуры и состояние Caps Lock.
- `gfx [on|off|status]` (или `desktop`) — включить графический рабочий стол VBE,
  выключить его или показать статус (разрешение, LFB, фокус, мышь, клики).
- `text` — переключиться обратно в VGA-текст (синоним `gfx off`).
- `cpuid`/`lscpu`, `disks`, `mount [drive] [/disk]`, `history [-c]`,
  `alias`/`unalias`, `env`/`set`/`export`/`unset`, `help`/`man`, `which`/`type`.
- `acpi [poweroff|reboot]` — таблицы ACPI, `_S5`, reset и действия питания.
- `reboot` — перезагрузка (ACPI reset); `shutdown`/`halt`/`poweroff` — выключение (ACPI).
- `color`, `beep`, `fault`, `panic`.

### Сеть (10)
- `ifconfig [ip [mask] [gw] | dhcp]` — интерфейс `eth0`: драйвер, PCI, линк, MAC,
  IP/маска/шлюз/DNS, DHCP-lease, счётчики RX/TX/ошибок; умеет задать статический
  адрес или запросить DHCP.
- `ip [addr|link|route|set <ip> [mask] [gw]]` — адреса, маршруты, настройка.
- `arp [-c]` — таблица ARP; `-c`/`-d` очищает.
- `ping [-c count] <ip>` — ICMP echo (до 20 пакетов, таймаут 1 с).
- `netstat` — кадры RX/TX, ARP, IPv4, ICMP, UDP, TCP, статистика сокетов и
  loopback, конфигурация DHCP/DNS, таблица ARP.
- `dhcp [status]` — запустить DHCP-клиент (DISCOVER/OFFER/REQUEST/ACK) или показать статус.
- `dns <name>` / `nslookup <name>` — резолв A-записи через DNS.
- `dns server <ip>` — задать DNS-сервер.
- `tcp <ip> <port> [text...]` — TCP-клиент: connect, send, recv, close.
- `udp <ip> <port> <text...>` — UDP-запрос и ожидание ответа на порт 4444.

### Для души (5)
`banner`, `cowsay`, `coffee`, `fortune`, `logo`.

## Чего пока нет и честные ограничения

### Ядро, планировщик и память
- Планировщик вытесняет все задачи по кванту 5 тиков, но нет приоритетов,
  реального времени, SMP и блокировок; таблица задач — 8 слотов (3 ядра + 5 процессов).
- Пул пользовательских страниц — 4 МиБ (1024 страницы, из них же выделяются
  каталоги и таблицы страниц процессов); нет swap/вытеснения и OOM-killer: при
  исчерпании пула `fork`/`mmap`/`brk`/demand-fault возвращают ошибку или завершают
  процесс; фрагментация возможна.
- Paging ядра — identity map только 0..64 МиБ плюс MMIO/окно физпамяти;
  всей RAM ядро не отображает.
- Нет `mmap` с файлами и `munmap` части региона (регион освобождается целиком);
  demand-zero работает для `brk`/`mmap`, но ELF-сегменты и стек отображаются
  сразу; `mprotect` не делит регионы mmap и при нехватке страниц может применить
  изменения частично; `PROT_EXEC` не имеет аппаратного NX (32-битный paging без
  PAE), код ELF по-прежнему загружается writable (защитить можно через `mprotect`).
- `fork` по-прежнему копирует таблицы страниц (одна PT-страница на каждые 4 МиБ
  адресного пространства) и обновляет refcount; при нехватке пула возвращает `-1`.

### Процессы, сигналы, job control
- 13 сигналов (список выше); нет `SIGALRM`-таймера (константа есть, `alarm` нет),
  `sigwait`, `sigsuspend`, `SA_RESTART` не реализован, `WCONTINUED` не реализован.
- Очередь сигналов — до 16 записей на процесс; вложенных кадров обработчиков до 4.
- Группы процессов есть, но нет полноценного управляющего терминала/tty-сессий,
  `setsid`, `%job`-спецификаторов в `kill` (используйте pid или номер задания в `fg`/`bg`).
- `waitpid` поддерживает `pid > 0`, `pid == -1`, `WNOHANG`, `WUNTRACED`; нет
  `waitid`, `waitpid(-pgid)`, лимитов ресурсов.
- `fd` на процесс — 16; pipe-буфер ограничен; нет `select`/`poll`/`epoll`,
  неблокирующего ввода-вывода, `O_APPEND` для пользовательских открытий
  (shell `>>` работает). Сокеты есть (см. milestone 11), но их не больше 16,
  нет `getsockname`/`getpeername`/`setsockopt`, `O_NONBLOCK` и таймаутов
  ожидания на уровне сокета (только `EINTR` по сигналу).

### Загрузчик и syscall'ы
- ELF32 `ET_EXEC` i386; нет PIE, релокаций, динамических библиотек, ELF64.
- Shebang поддерживает одну строку `#!интерпретатор [один аргумент]`; вложенный
  shebang не разворачивается; `PATH` — `/bin:/`, без `execve` с произвольным envp
  (envp формируется из переменных shell).
- `argv`/`envp` по собственному соглашению стека (`argc`, `argv`, `NULL`, `envp`,
  `NULL`, строки), без Linux `auxv`; лимиты: 16 аргументов, 24 переменных, 2 КиБ строк.
- `stat` заполняет базовые поля (тип/размер/режим и т.п.), время файлов не хранится.

### Клавиатура, VGA и графика
- Только раскладки EN и RU ЙЦУКЕН; нет AltGr-символов, мёртвых клавиш, других
  языков; Caps Lock влияет на буквы; кириллические глифы — собственный набор 8x16
  для кодов 0x80..0xC1 (ASCII-глифы BIOS сохраняются).
- Графика: только Bochs/QEMU VBE DISPI через порты `0x1CE/0x1CF` + линейный
  фреймбуфер PCI BAR0 (QEMU `-vga std`), фиксированный режим **1024x768x32**;
  нет real-mode `int 10h`/VESA BIOS, multiboot video info, смены разрешения,
  virtio-gpu, двойной буферизации/вертикальной синхронизации (пишем напрямую в
  LFB, есть теневой буфер для курсора и перерисовки). На других VGA-устройствах
  (например, `-vga cirrus`) — fallback в VGA-текст.
- Рабочий стол: одно фиксированное окно-терминал 80x25 (8x16), без перетаскивания,
  изменения размера, нескольких окон, сворачивания, меню и буфера обмена; панель
  с часами RTC и кнопкой TEXT; фокус — только визуальная подсветка (ввод клавиатуры
  всегда идёт в терминал). Нет аппаратного ускорения, альфа-смешивания, курсоров
  кроме PS/2-стрелки и виджетов.
- Мышь только PS/2 (3-байтные пакеты): левая/правая/средняя кнопки читаются, но
  обрабатывается только левая; колесо прокрутки не поддерживается; нет абсолютных
  координат/vmmouse, тачпада, USB-мыши; курсор может перекрывать текст (рисуется
  поверх фреймбуфера).
- Шрифт 8x16: ASCII из VGA BIOS + собственные кириллические глифы; строчные
  кириллические буквы упрощённые (уменьшенные прописные, без настоящих выносных
  элементов); не-кириллические UTF-8 символы выводятся как `?`.
- VGA-текст 80x25 (720x400) сохранён как режим переключения; serial получает UTF-8,
  VGA/графика — глифы. При переключении в текст шрифт в plane 2 и VGA-регистры
  восстанавливаются из сохранённой копии (VRAM общая с фреймбуфером).
- В serial при перемещении курсора стрелками возможны артефакты эхо-строки
  (VGA/графика перерисовывают строку корректно).

### Диск и FAT32
- ATA PIO опросом, без DMA/прерываний; только LBA28 (до 128 ГиБ), сектора 512 байт;
  один том FAT32 в `/disk`; нет LBA48, AHCI, virtio-blk, USB, ATAPI.
- FAT32: чтение/запись/удаление файлов, `mkdir`, `rmdir`, `mv`/`rename`,
  `cd /disk`, относительные пути. Нет `cp -r` каталогов на/с диска, изменения прав
  и времени, `tree`/`find`/`du`/`realpath`/`pushd`/`popd` работают только с ramfs,
  нет fsck/журнала, кэша и отложенной записи; чтение файла целиком ограничено
  статическим буфером 1 МиБ; `ls` показывает до 128 записей.
- После записи FSInfo помечается «неизвестно», поэтому `df` может пересчитывать
  свободные кластеры по FAT (на больших дисках заметно).

### Сеть
- Только Intel e1000, драйвер на опросе (без прерываний); нет virtio-net/rtl8139.
- IPv4 без фрагментации и ICMP-ошибок; ARP-таблица на 16 записей без таймаутов;
  один шлюз по умолчанию; нет IPv6, DHCP-сервера, ICMP redirect.
- DHCP-клиент один (при загрузке и по команде), без renew/rebind и опций кроме
  базовых; при загрузке таймаут 3 с (QEMU SLIRP отвечает ~1 с).
- DNS — только A-запросы по UDP 53 (CNAME пропускаются, AAAA/SRV/MX нет);
  DNS-сервер фиксированный порт 53.
- TCP: до 16 сокетов, несколько соединений и сервер (bind/listen/accept), но
  нет скользящего окна (объявляется 4096, отправка с ожиданием ACK), SACK и
  оконного масштабирования, полноценного TIME_WAIT (закрытые сокеты убираются
  по таймауту 2 с), повторной сборки вне очереди и приёма данных в SYN-ACK.
  Слушатель на порт один, очередь accept — 4, буфер приёма — 4 КиБ.
- UDP-сокеты: очередь из 2 датаграмм по 1024 байта, `sendto`/`recvfrom` без
  флагов; UDP-команда shell по-прежнему использует порт 4444 и один буфер.
- Нет входящих соединений извне (QEMU user-mode NAT): hostfwd не настраивается,
  сервер доступен только изнутри гостя через loopback/собственный IP.

### ACPI
- Разбираются RSDP/RSDT/FACP/DSDT и `_S5`/reset; AML-интерпретатора нет,
  поэтому произвольные ACPI-методы (батарея, термальные зоны, CPU-состояния) недоступны.
- Нет SMP, APIC/IOAPIC, HPET-таймера (таблицы только показываются в `acpi`).

### Shell
- Нет `2>`, heredoc `<<`, подстановки команд `$(...)`, glob-раскрытия `*`
  (шаблоны понимает только `find`), конструкций `if`/`for`/`while`, функций,
  массивов; пайп/редирект — 64 КиБ на стадию.
- `sort`/`tac` — до 2048 строк; `yes`/`seq` — до 10000; `sleep` — до 60 с;
  `mkfile` — до 1 МиБ; `calc` — целые `i64`; `grep` — только `^ $ . *`;
  `sed` — только `s/old/new/[g]`.
- `run` с `< file` и пайпом в `read(0)` пользовательской программы не подставляет
  файл/пайп (stdin программы — клавиатура); shell-команды и фильтры пайпы понимают.

### ramfs
- До 64 записей, имя до 63 символов, нет прав/времени/ссылок; `cp`/`mv` каталогов
  и `tree`/`find`/`du` — только внутри ramfs; `touch` не обновляет время.

## Почему 32 бита, а не x86_64

QEMU при загрузке через `-kernel` понимает только 32-битный ELF (для x86_64
выдаёт `Cannot load x86-64 image, give a 32bit one`). Поэтому используется свой
target `i686-unknown-none.json` (x86, 32 бита, без SSE/MMX, soft-float ABI) и
`core` из исходников через `-Z build-std=core`. Ядро стартует сразу в 32-битном
защищённом режиме, который передаёт multiboot.

## Как собрать

Нужен Rust через rustup (`%USERPROFILE%\.cargo\bin`). `build.ps1` при необходимости
доустановит в профиль пользователя тулчейн `nightly` и компонент `rust-src`.
Сборка пользовательских программ идёт первой (`user\build.ps1` → `user\bin\*.elf`),
затем ядро встраивает их через `include_bytes!`. Линковка — `rust-lld` из тулчейна,
target `i686-unknown-none.json`, линкер-скрипты `linker.ld` и `user/user.ld`
(база пользовательских программ `0x40000000`).

```powershell
cd kernel
.\build.ps1
# или: powershell -NoProfile -ExecutionPolicy Bypass -File .\build.ps1
```

Результат: `kernel\target\i686-unknown-none\release\kos-kernel` (ELF32, ~600 КБ).
Папки `kernel\user\target\` и `kernel\user\bin\` создаются при сборке и не коммитятся.

## Как запустить

QEMU: `D:\Tools\qemu\qemu-system-x86_64.exe` (переопределяется `-Qemu`),
512 МБ RAM, TCG. `run.ps1` по умолчанию подключает e1000 с user-mode сетью
и FAT32-диск `out\disk.img` (создаётся `mkdisk.py`, если отсутствует).

```powershell
cd kernel

# Окно QEMU; serial пишется в out\serial.log
.\run.ps1

# Headless: загрузка, скриншот out\screen.png, выход
.\run.ps1 -Headless

# Headless + ввести команду перед скриншотом
.\run.ps1 -Headless -Keys "help"

# Сеть: DHCP при загрузке, ping, DNS, TCP/UDP
.\run.ps1 -Headless -Keys "ifconfig"
.\run.ps1 -Headless -Keys "ping 10.0.2.2"
.\run.ps1 -Headless -Keys "dns example.com"

# Без сети / без диска / свой образ
.\run.ps1 -NoNet
.\run.ps1 -NoDisk
.\run.ps1 -Disk D:\path\to\disk.img
```

Для сценариев из нескольких команд и клавиш удобен `qmp_session.py`
(стандартная библиотека Python):

```powershell
# команды разделяются |; @wait N, @ctrl-c, @key <qcode>, @type <text>
python qmp_session.py --cmds "uptime|ticks|mem|ps|date" --shot out\screen.png
python qmp_session.py --no-net --cmds "run forkdemo|run sigchld|ps" --no-shot
python qmp_session.py --disk out\disk.img --cmds "cd /disk|ls|mkdir testdir|rmdir testdir|df" --shot out\screen.png

# клавиатура: раскладка RU через F5, Caps Lock, стрелки, F-клавиши
python qmp_session.py --cmds "layout|@type echo |@key f5|@type ghbdtn|@key f5|@type  ok|@key ret" --shot out\kbd.png

# job control: фон, SIGSTOP, bg, fg, Ctrl+C, группа процессов
python qmp_session.py --cmds "run -b spin|jobs|kill -STOP 3|jobs|bg 1|jobs|fg 1|@wait 0.4|@ctrl-c|jobs|ps" --shot out\jobs.png

# сеть с локальными echo-серверами на 127.0.0.1:7777 (TCP) и 9999 (UDP)
python qmp_session.py --cmds "dhcp|ifconfig|ping -c 2 10.0.2.2|dns example.com|tcp 10.0.2.2 7777 hello-tcp|udp 10.0.2.2 9999 hello-udp|netstat" --shot out\net.png

# ACPI reboot и shutdown
python qmp_session.py --cmds "acpi|reboot|@wait 3.0|acpi|shutdown" --no-shot

# milestone 10: память — demand paging, CoW fork, mprotect
python qmp_session.py --no-net --cmds "mem|run demanddemo|mem|run cowdemo|mem|run protdemo|mem" --shot out\mem.png

# milestone 11: пользовательские сокеты, TCP-сервер и loopback (работает без NIC)
python qmp_session.py --no-net --cmds "run tcpdemo|run udpdemo|run tcpdemo|ps|mem" --shot out\sock.png
# сеть + пользовательский tcpclient и loopback-демо, локальные echo-серверы на 127.0.0.1:7777/9999
python qmp_session.py --cmds "dhcp|ifconfig|ping -c 2 10.0.2.2|dns example.com|tcp 10.0.2.2 7777 hello-tcp|run tcpclient 10.0.2.2 7777 user-tcp|udp 10.0.2.2 9999 hello-udp|run tcpdemo|run udpdemo|netstat" --shot out\net.png

# milestone 9: графический рабочий стол, мышь, переключение в VGA-текст
python qmp_session.py --no-net --cmds "version|gfx status" --shot out\gfx.png
python qmp_session.py --no-net --cmds "@mouse -162 -194|@wait 0.3|@click|@wait 0.4|gfx status" --shot out\mouse.png
python qmp_session.py --no-net --cmds "@mouse 460 -369|@wait 0.3|@click|@wait 0.6|@type echo text-ok|@key ret" --shot out\text.png
python qmp_session.py --no-net --cmds "@key f1|@wait 0.5|@type echo f1-ok|@key ret" --shot out\f1.png
python qmp_session.py --no-net --cmds "text|@wait 0.4|@type echo in-text|@key ret|gfx|@wait 0.4|@type echo in-gfx|@key ret" --shot out\toggle.png
python qmp_session.py --no-net --cmds "@type echo |@key f5|@type ghbdtn|@key f5|@type  ok|@key ret" --shot out\cyr.png
# fallback при отсутствии VBE (QEMU cirrus)
python qmp_session.py --vga cirrus --no-net --cmds "version|gfx status" --shot out\fallback.png
```

`qmp_session.py` запускает QEMU без окна, вводит команды через QMP, сохраняет
serial-лог (`--serial`, по умолчанию `out\serial.log`) и скриншот (`--shot`),
затем закрывает QEMU. Флаги: `--no-net` (`-nic none`), `--disk <образ>`,
`--vga <std|cirrus|...>` (по умолчанию `std`), `--no-shot`, `--boot-wait N`,
`--wait N`, `--sep`, `--tb-size N` (буфер трансляции TCG в МиБ, по умолчанию 64 —
меньше памяти на машинах с малым файлом подкачки). В `--cmds`: `@ctrl-c` (`sendkey ctrl-c`), `@wait N`,
`@key <qcode>` (например `f5`, `left`, `caps_lock`, `ret`), `@type <текст>`
(пробелы сохраняются), `@mouse dx dy` (относительное движение PS/2-мыши через
QMP `input-send-event` rel), `@click [left|right|middle]` (нажатие/отпускание
кнопки). `ping` автоматически ждёт дольше.

## Доказательства, что оно работает

Все логи и скриншоты лежат в `docs/`.

### Milestone 11 (пользовательские сокеты, TCP-сервер, loopback)
- `docs/screen-m11-tcp.png`, `docs/serial-m11-tcp.log` — loopback без NIC
  (`--no-net`): `version`/`uname -a` → 0.11 (milestone 11); `run tcpdemo`:
  `listen socket=3`, `bind=0 listen=0`, `duplicate bind=-1`,
  `child connect=0 fd=3`, `child send=16`, `parent accept=4 peer_port=49152`,
  `parent recv=16 data=hello-tcp-socket`, `parent send reply=21`,
  `child recv=21 data=ECHO:hello-tcp-socket`, `child write=9`/`parent read=9
  data=via-write`, `parent write=7`/`child read=7 data=READ-OK`,
  `parent shutdown=0`, `child eof=0`, `child refused=-1`, `child ok=1`,
  `waitpid=4 status=0x00000000`, `done ok=1`, `run: tcpdemo exited with code 0`.
  `run udpdemo`: `bind=0`, `child connect=0`, `server recvfrom=8 data=ping-udp`,
  `child recv=17 data=UDP-ECHO:ping-udp`, `server recvfrom=9 data=ping-udp2`,
  `child sendto=9 recvfrom=18 from_port=7001 data=UDP-ECHO:ping-udp2`,
  `done ok=1`, `run: udpdemo exited with code 0`. Повторный `run tcpdemo`:
  `pid=7`, `parent accept=4 peer_port=49155`, `done ok=1`, exit 0 (порты и
  сокеты освобождаются). `mem`: `user pool: 0/1024 pages ... peak 14 pages,
  cow faults 6 (copies 3, reuse 3), fork shared 20`.
- `docs/screen-m11-net.png`, `docs/serial-m11-net.log` — сеть + локальные
  echo-серверы на `127.0.0.1:7777/9999`: DHCP `10.0.2.15/24`, `ping -c 2
  10.0.2.2` (2/2), `dns example.com` → `172.66.147.243`, `tcp 10.0.2.2 7777
  hello-tcp` → `ECHO:hello-tcp` (14 байт), `run tcpclient 10.0.2.2 7777
  user-tcp` → `connect=0 fd=3`, `sent=8`, `recv=13 data=ECHO:user-tcp`,
  `done ok=1`, exit 0; `udp 10.0.2.2 9999 hello-udp` → `UDP-ECHO:hello-udp`;
  затем loopback `tcpdemo`/`udpdemo` (оба `done ok=1`); `netstat`:
  `UDP rx=10 tx=10`, `TCP rx segments=27 tx segments=29`, `Sockets: tcp
  active=0 listeners=0 rx/tx bytes=80/70, udp=0 rx/tx dgrams=4/4`,
  `Loopback: rx/tx packets=21/21`, ARP-таблица `10.0.2.2`/`10.0.2.3`.
- `docs/screen-m11-regress.png`, `docs/serial-m11-regress.log` — регрессия
  milestone 1–10 с `--no-net` и FAT32-диском `out/disk.img`: `version`/`uname -a`
  (0.11/milestone 11), `gfx status` (VBE 1024x768x32 active), `layout`, `ls /`,
  `df`, `cd /disk` (`pwd` → `/disk`, `ls`, `cat readme.txt`), `cd /`,
  `run hello`, `run forkdemo` (статус `0x00002a00`), `run execdemo`,
  `run heapdemo`, `run pipedemo` (147 байт), `run sigchld` (вложенные сигналы,
  `WUNTRACED` `0x0000137f`, `SIGCONT` → 5), `run script.ksh alpha beta`,
  `run bad` (код 142), `run -b spin` → `jobs` → `kill -STOP 3` → `bg 1` →
  `fg 1` + `Ctrl+C` (`killed by signal 2`), `ps`, `run demanddemo`,
  `run cowdemo`, `run protdemo` (все exit 0), `run tcpdemo`/`run udpdemo`
  (оба `done ok=1`, exit 0), `mem` (`peak 25 pages, cow faults 32 (copies 20,
  reuse 15), fork shared 69, demand faults 21`). На скриншоте — рабочий стол
  `kOS 0.11` с результатами `udpdemo`/`mem`.
- `docs/screen-m11-fallback.png`, `docs/serial-m11-fallback.log` — fallback
  `--vga cirrus`: `gfx: VBE unavailable, staying in VGA text mode`,
  `gfx status` → `VBE unavailable (VGA text mode only)`, `version` → 0.11,
  `run tcpdemo` → `done ok=1`, exit 0 (loopback-сокеты работают без графики).

### Milestone 10 (CoW fork, demand paging, mprotect)
- `docs/screen-m10-demand.png`, `docs/serial-m10-demand.log` — demand-zero:
  `version`/`uname -a` → 0.10 (milestone 10), `mem` до запуска — `user pool:
  0/1024 pages ... demand faults 0`; `run demanddemo`: `mmap 64 pages at
  0x60000000`, `page0=0x12345678 page63=0x87654321 untouched32=0x00000000`,
  `child ok=1`, `child status=0x00000900 ok=1`, `parent page0=0x12345678
  page40=0x00000000 page41=0x7777bbbb`, ленивый `brk`: `first=0xaaaa0001
  middle=0x00000000 last=0xaaaa0002`, `run: demanddemo exited with code 0`.
  `mem` после: `peak 20 pages` (64-страничный mmap не выделен целиком),
  `shared 0 (peak 9), cow faults 3 (copies 2, reuse 1), fork shared 9,
  demand faults 9`. На скриншоте — графический рабочий стол 1024x768 с окном
  терминала и выводом shell.
- `docs/screen-m10-cow.png`, `docs/serial-m10-cow.log` — copy-on-write `fork`:
  `run cowdemo` — `mmap=0x60000000`, `child sees parent data=ok`,
  `child own writes=ok`, `parent wrote page0 while child alive`, `child done`,
  `waitpid=4 status=0x00002a00 code=42`, `parent data intact=ok`, `run: cowdemo
  exited with code 0`; `mem` после: `peak 25 pages, shared 0 (peak 11), cow
  faults 9 (copies 6, reuse 3), fork shared 11, demand faults 5` (копии при
  `refs > 1`, reuse после выхода ребёнка). На скриншоте — `kOS 0.10` в панели и
  вывод обеих команд `mem`/`run cowdemo` в терминале.
- `docs/screen-m10-prot.png`, `docs/serial-m10-prot.log` — `mprotect`:
  `bad args unaligned=-1 unmapped=-1 len0=0`; `mprotect(page0, READ)=0`;
  child1 пишет в read-only страницу → `[user] pid 4 (protdemo) killed by
  exception 14 (page fault) error=0x7 ... [user] page fault at CR2=0x60000000
  (user protection violation)`, `child1 status=0x00008e00 killed_by_pf=1`;
  `mprotect(all, RW)=0`; `mprotect(page0, NONE)=0`, `write(PROT_NONE)=-1`,
  child2 убит `error=0x5`, `status=0x00008e00 killed_by_pf=1`;
  `child3 mprotect=0/0 saw=0x44440001 now=0x55550001`, `child3 status=0x00000700
  ok=1`, `parent page0=0x44440001` (CoW-изоляция после mprotect READ→RW);
  child4 после `mprotect(READ)` на CoW-странице убит `error=0x7`,
  `status=0x00008e00 killed_by_pf=1`; `run: protdemo exited with code 0`.
  `mem` после: `peak 19 pages, shared 0 (peak 9), cow faults 8 (copies 5,
  reuse 6), fork shared 15, demand faults 3`. На скриншоте — вывод protdemo.
- `docs/screen-m10-regress.png`, `docs/serial-m10-regress.log` — регрессия
  milestone 1–9 с сетью выключенной и FAT32-диском `out/disk.img`:
  `version`/`uname -a` (0.10/milestone 10), `gfx status` (VBE 1024x768x32
  active, LFB `0xfd000000`→`0xe2000000`), `layout` (en, caps off), `ls /`,
  `df`, `cd /disk` (`pwd` → `/disk`, `ls`, `cat readme.txt`), `cd /`,
  `run hello`, `run forkdemo` (статус `0x00002a00`), `run execdemo`,
  `run heapdemo` (`chdir(/disk)=0`, `brk`/`mmap`/`munmap`, `open O_CREAT`),
  `run pipedemo` (pipe 147 байт), `run sigchld` (вложенные сигналы, `SIGCHLD`,
  `WUNTRACED` `0x0000137f`, `SIGCONT` → 5), `run script.ksh alpha beta`
  (shebang), `run bad` (код 142), `run -b spin` → `jobs` → `kill -STOP 3` →
  `bg 1` → `fg 1` + `Ctrl+C` (`killed by signal 2`), `ps`, затем
  `demanddemo`/`cowdemo`/`protdemo` (все exit 0), `mem` (`peak 25 pages,
  cow faults 28 (copies 18, reuse 13), fork shared 56, demand faults 21`).
  На скриншоте — графический рабочий стол с результатами регрессии.
- `docs/screen-m10-net.png`, `docs/serial-m10-net.log` — сеть milestone 8 не
  сломана (QEMU user-mode + локальные echo-серверы на 127.0.0.1:7777/9999):
  DHCP `10.0.2.15/24` gw `10.0.2.2` dns `10.0.2.3` lease 86400s, `ping -c 2
  10.0.2.2` (2/2), `dns example.com` (A-запись получена), `tcp 10.0.2.2 7777
  hello-tcp` → `ECHO:hello-tcp` (14 байт), `udp 10.0.2.2 9999 hello-udp` →
  `UDP-ECHO:hello-udp` (18 байт), `netstat` (ARP rep=2, UDP rx/tx=6/6, TCP
  segments rx/tx=5/6, ARP-таблица `10.0.2.2`/`10.0.2.3`).
- Дополнительно проверено (без сохранения отдельных логов): fallback `-vga
  cirrus` с новыми программами (`gfx: VBE unavailable, staying in VGA text
  mode`, `run cowdemo` → exit 0) и `shutdown` в прогонах без скриншота.

### Milestone 9 (VBE-графика, рабочий стол, мышь)
- `docs/screen-m9-desktop.png`, `docs/serial-m9-desktop.log` — загрузка с сетью и
  FAT32-диском: `gfx: VBE 1024x768x32 linear framebuffer active`, `mouse: PS/2
  initialized (IRQ12)`, DHCP/ATA/FAT32, `version` → 0.9 (milestone 9), `ifconfig`,
  `cd /disk`, `ls`, `run forkdemo` (POSIX-статус `0x00002a00`), `gfx status`:
  `LFB phys=0xfd000000 virt=0xe2000000 active=yes`, `font bytes nonzero=2080`,
  `terminal 80x25`. На скриншоте — градиентный фон, панель с часами и кнопкой
  TEXT, окно `kOS Terminal - shell` с выводом shell, курсор и стрелка мыши.
- `docs/screen-m9-mouse.png`, `docs/serial-m9-mouse.log` — мышь PS/2:
  `@mouse -162 -194` + `@click` по заголовку окна, затем `echo mouse-focus-ok`,
  `gfx status`: `focus=terminal, mouse=(350, 190) clicks=1 last=(350, 190)`.
  На скриншоте заголовок и рамка окна подсвечены голубым (`FOCUSED`), в панели
  `FOCUS: TERMINAL`, стрелка курсора на заголовке, команда выполнена.
- `docs/screen-m9-click-text.png`, `docs/serial-m9-click-text.log` — клик ЛКМ по
  кнопке `TEXT` в панели: `@mouse 460 -369` + `@click` переключает в VGA-текст;
  `echo click-switched-to-text` выполняется уже в текстовом режиме; `gfx status`:
  `active=no`, `mouse=(972, 15) clicks=1`. На скриншоте — настоящий VGA-текст
  720x400 с сохранённым содержимым и шрифтом.
- `docs/screen-m9-f1-text.png`, `docs/serial-m9-f1.log` — переключение по F1:
  `@key f1` → VGA-текст (720x400), `echo f1-text-ok` → `f1-text-ok`,
  `version` → `kOS kernel 0.9 (milestone 9)`; скриншот VGA-текста.
- `docs/screen-m9-toggle.png`, `docs/serial-m9-toggle.log` — команды `text` и
  `gfx`: `text` → VGA-текст, `echo back-in-text`, `gfx` → возврат в графику,
  `echo back-in-gfx`; на скриншоте рабочий стол с сохранённой историей обеих
  команд и строкой `gfx: graphics mode 1024x768x32`.
- `docs/screen-m9-kbd.png`, `docs/serial-m9-kbd.log` — клавиатура в графическом
  терминале: F5 → `layout: ru`, ввод `ghbdtn` → `привет`, F5 → en, `echo привет ok`
  → `привет ok` (UTF-8 в serial и кириллические глифы в окне терминала).
- `docs/screen-m9-fallback.png`, `docs/serial-m9-fallback.log` — fallback на
  `-vga cirrus` (нет Bochs VBE): `gfx: VBE unavailable, staying in VGA text mode`,
  `gfx status` → `gfx: VBE unavailable (VGA text mode only)`, `version` работает,
  скриншот 720x400 VGA-текст.
- `docs/serial-m9-regress.log` — регрессия milestone 8 в графическом режиме:
  `version`/`uname -a` (0.9/milestone 9), `ls /`, `df`, `run -b spin` → `jobs`
  → `kill -STOP 3` (`Stopped (signal 19)`) → `bg` → `fg` + `Ctrl+C`
  (`fg: spin killed by signal 2`), `run hello`, `run forkdemo`, `run sigchld`
  (вложенные сигналы, `SIGCHLD`, `WUNTRACED`, `SIGCONT`), `run pipedemo`,
  `run script.ksh alpha beta` (shebang), `run bad` (код 142), `ps`, `shutdown`.

### Milestone 8
- `docs/screen-m8-jobs.png`, `docs/serial-m8-jobs.log` — job control и группы:
  `run -b spin` → `jobs` `[1] 3 Running spin`; `kill -STOP 3` → `Stopped (signal 19)`;
  `bg 1` → снова `Running`; `fg 1` + `Ctrl+C` → `fg: spin killed by signal 2
  (status 0x0002)`, `jobs` пуст; `spin &` (синтаксис `&`) создаёт задание;
  `run groupdemo` + `Ctrl+C` завершает и родителя, и ребёнка (`run: user exited
  with code 130`), фоновый `spin` pid 4 остаётся `Running`; `ps` показывает
  `zombie`/`ready`, PGID 3/4/5 и коды 130.
- `docs/serial-m8-sig.log` — `forkdemo` (POSIX-статус `0x00002a00`), `sigchld`
  (маска SIGUSR1, вложенный SIGUSR2 depth=2, `SIGCHLD`, `waitpid WNOHANG`,
  `WUNTRACED` статус `0x0000137f` stop 19, `SIGCONT` → exit 5), `pipedemo`
  (`pipe` 3/4, `FD_CLOEXEC=1`, `dup=5`, `fork`+`dup2`+`exec`, 147 байт из pipe),
  `heapdemo` (`brk` 0x40003000→0x40005000, shrink, `mmap=0x60000000`, `munmap=0`,
  `stat`, `lseek`, `time`, `chdir(/disk)=0`, относительный `stat(readme.txt)` 150,
  `open(O_CREAT)`/`unlink`), `run script.ksh alpha beta` (shebang:
  `argv[0]=/bin/showargs`, `argv[1]=script-opt`, `argv[2]=/bin/script.ksh`, `alpha`, `beta`),
  `showargs direct1` (поиск в PATH), `run bad` (page fault, код 142).
- `docs/screen-m8-fs.png`, `docs/serial-m8-fs.log` — FAT32 и `cd /disk`:
  `cd /disk`, `pwd` → `/disk`, `ls`, `cat readme.txt`, `mkdir testdir`,
  `mkdir testdir/sub`, `write testdir/sub/a.txt hello-disk`, `mv testdir/sub/a.txt
  testdir/b.txt`, `cat testdir/b.txt` → `hello-disk`, `rm`, `rmdir testdir/sub`,
  `rmdir testdir`, `cd ..`, `pwd` → `/`, `df` (fat32 64496K, 128992 clusters).
- `docs/screen-m8-net.png`, `docs/serial-m8-net.log` — сеть:
  `net: dhcp bound 10.0.2.15 mask 255.255.255.0 gw 10.0.2.2 dns 10.0.2.3 lease 86400s`;
  `dhcp` и `ifconfig` (DHCP bound via 10.0.2.2); `ping -c 2 10.0.2.2` (2/2, 0% loss);
  `dns example.com -> 172.66.147.243`; `tcp 10.0.2.2 7777 hello-tcp` →
  `ECHO:hello-tcp` (14 байт); `udp 10.0.2.2 9999 hello-udp` → `UDP-ECHO:hello-udp`
  (18 байт); `netstat`: ARP rep=2, ICMP rep=2, UDP rx=6 tx=6, TCP rx segments=5
  tx segments=6, ARP-таблица `10.0.2.2`/`10.0.2.3`, `dhcp bound`.
- `docs/serial-m8-nonet.log` — режим без NIC (`-NoNet`): `net: no e1000 NIC found`,
  `ifconfig`/`netstat`/`ping`/`dns` аккуратно сообщают об отсутствии интерфейса,
  `ls` и `run hello` работают.
- `docs/screen-m8-kbd-edit.png`, `docs/serial-m8-kbd-edit.log` — клавиатура:
  `layout` (en/caps off), F5 → `layout: ru`, ввод `ghbdtn` → `привет`,
  F5 → en, `echo привет ok` печатает `привет ok` (UTF-8 в serial, кириллица на VGA);
  Caps Lock + `hello` → `echo HELLO` → `HELLO`; `echo abc` + Left/Left + `X`
  → `echo aXbc` → `aXbc`; Up повторяет последнюю команду (`echo aXbc`).
- `docs/screen-m8-kbd.png`, `docs/serial-m8-kbd.log` — функциональные клавиши:
  F4 `ps`, F6 `jobs`, F7 `df`, F8 `mount`, F9 `free`, F10 `uptime`, F11 `version`
  (`kOS kernel 0.8 (milestone 8)`), F12 переключает на ru, ввод `ghbdtn` → `привет`
  на экране; VGA-скриншот показывает обычный текст и кириллицу (ASCII-глифы не затёрты).
- `docs/serial-m8-acpi.log` — `acpi` (RSDP 0xf52e0, RSDT, FACP, DSDT, `_S5:
  SLP_TYPa=0 ... shutdown 0x2000`), `reboot` → вторая загрузка `kOS kernel: booted`
  в том же логе, затем `acpi` и `shutdown` (QEMU завершился).
- `docs/serial-m8-ctrlz.log` — `Ctrl+Z`: `run spin` + `@key ctrl-z` → `^Z`,
  `run: spin stopped by signal 20 [job 1]`, `jobs` показывает
  `Stopped (signal 20)`, `bg 1` → `Running`, `fg 1` + `Ctrl+C` → `killed by
  signal 2 (status 0x0002)`, `jobs` пуст, `shutdown`. (При остановке из IRQ1
  EOI отправляется до ухода в планировщик, поэтому клавиатура продолжает работать.)
- `docs/serial-m8-regress.log` — регрессия: `version`/`uname -a` (0.8, milestone 8),
  `help` (146 команд), `ls /`, `df`, `mount`, `run hello`, `echo regress-ok`,
  `run execdemo`, `run forkdemo`, `run bad` (код 142), `run -b counter`,
  `wait` (`pid 3 exited with code 0 (status 0x0000)`), `jobs`, `ps`, `shutdown`.

### Более ранние milestone
- Milestone 7: `docs/screen-m7-fork.png`, `screen-m7-exec.png`, `screen-m7-sig.png`,
  `screen-m7-ctrlc.png`, `screen-m7-wait.png`, `screen-m7-regress.png`,
  `screen-m7-netdisk.png` и соответствующие `serial-m7-*.log`.
- Milestone 6: `docs/screen-m6-*.png` и `serial-m6-*.log` (ATA PIO, FAT32, LFN,
  запись, персистентность, MBR, no-disk/not-fat, регрессия).
- Milestone 5: `docs/screen-m5-*.png` и `serial-m5-*.log` (ring 3, ELF, syscall,
  fork/exec, fault, регрессия).
- Milestone 4: `docs/screen-m4-net*.png`, `serial-m4-net*.log` (e1000, ARP, ping, no-net).
- Milestone 3: `docs/screen-m3-*.png`, `serial-m3-*.log` (команды shell, пайпы,
  редиректы, файлы, математика, справка, shutdown/reboot).
- Milestone 2: `docs/serial-*.log` (ранние проверки ядра, fault/panic/shutdown/reboot).

## Файлы

- `Cargo.toml`, `.cargo/config.toml`, `i686-unknown-none.json`, `linker.ld` — сборка ядра.
- `src/main.rs` — `_start`, `kmain`, порядок инициализации (memory, ACPI, gdt, allocator,
  state, ramfs, user, interrupts, sched, job, vfs, net, ata, fat32, shell), паника, макросы.
- `src/gdt.rs` — GDT ring 0/3, TSS, `set_kernel_stack`.
- `src/interrupts.rs` — IDT, исключения (включая возврат через `iret` после
  обработанного `#PF`), IRQ, `int 0x80`, `TrapFrame`, вытеснение по таймеру,
  доставка сигналов перед возвратом в ring 3.
- `src/pic.rs`, `src/pit.rs` — PIC 8259 (включая `unmask` для IRQ2/IRQ12) и PIT 100 Гц
  (`ticks`, `uptime_ms`, `sleep_ms`, `beep`).
- `src/keyboard.rs` — PS/2 IRQ1: EN/RU ЙЦУКЕН, Shift/Ctrl/Alt/Caps, E0-клавиши,
  F1–F12, UTF-8, Ctrl+C/Ctrl+Z, Ctrl+L/U/D/X/V.
- `src/vga.rs` — VGA text mode, UTF-8 декодер, кириллические глифы в plane 2
  (с сохранением ASCII-глифов BIOS), курсор, прокрутка, неразрушающие коды 0x10–0x12,
  снимок/загрузка 80x25 (`snapshot_cells`/`load_cells`).
- `src/serial.rs`, `src/console.rs` — COM1, дублирование VGA/serial/графики, UTF-8;
  при активной графике вывод идёт в `gfx::console_write`.
- `src/memory.rs` — paging 0..64 МиБ, MMIO `0xE0000000`, окно физпамяти `0xE1000000`,
  фреймбуфер VBE `0xE2000000` (`map_framebuffer`), `copy_kernel_pdes`, `switch_page_dir`.
- `src/gfx.rs` — VBE DISPI 1024x768x32, LFB, теневой буфер, примитивы, шрифт 8x16,
  рабочий стол (фон, панель с часами/фокусом/раскладкой/кнопкой TEXT, окно-терминал
  80x25), курсор мыши, клики/фокус, `console_write`/`console_clear`, переключение
  `switch_to_text`/`switch_to_graphics` с сохранением/восстановлением VGA-регистров
  и шрифта, fallback, `poll_ui`, `print_status`.
- `src/mouse.rs` — драйвер PS/2-мыши (порт 0x60/0x64, IRQ12, 3-байтные пакеты,
  кнопки, dx/dy, `mouse_event`).
- `src/allocator.rs` — куча 2 МиБ.
- `src/ramfs.rs`, `src/vfs.rs`, `src/fat32.rs`, `src/ata.rs`, `src/cmd_disk.rs` — ФС и диск:
  ramfs, vfs с shell CWD и `/disk`, FAT32 (включая mkdir/rmdir/rename), ATA PIO.
- `src/acpi.rs` — RSDP/RSDT/FACP/DSDT, `_S5`, reset, `poweroff`/`reboot`.
- `src/pci.rs`, `src/e1000.rs` — PCI-конфигурация и драйвер e1000 (опрос RX/TX).
- `src/net.rs` — Ethernet/ARP/IPv4/ICMP, динамический IP-конфиг, UDP, диспетчер
  DHCP/DNS/UDP-ответа и пользовательских сокетов, loopback-очередь
  (`127.0.0.0/8` и свой IP), `ping`, `poll`, статистика.
- `src/socket.rs` — пользовательские сокеты: TCP (connect/bind/listen/accept,
  несколько соединений, send/recv, FIN/RST, retransmit, статистика), UDP
  (bind/connect/sendto/recvfrom, очередь датаграмм), refcount, loopback-вызовы.
- `src/dhcp.rs` — DHCP-клиент (DISCOVER/OFFER/REQUEST/ACK, Lease, `run`, `on_udp`).
- `src/dns.rs` — DNS A-клиент (UDP 53, compression pointers, `resolve`, `on_udp`).
- `src/tcp.rs` — совместимый фасад TCP для shell-команды `tcp` и `netstat`
  поверх `socket.rs` (connect/send/recv/close/stats).
- `src/fd.rs` — таблица 16 fd, объекты файлов, pipe, сокеты (`FdKind::Socket`),
  dup/dup2/fcntl, FD_CLOEXEC, блокировка Pipe.
- `src/job.rs` — таблица заданий (8), `add/get/remove/update/default_job/print_jobs`.
- `src/sched.rs` — задачи, состояния, `BlockKind`, `on_tick` (сон + вытеснение всех),
  `sleep_ticks`, `block_current`, `wake`, `wake_kind`, `wait_pid`, `spawn_forked`,
  `pgid`, `FOREGROUND_PGID`, POSIX-статусы, `ps`/`kill`/`wait`.
- `src/user.rs` — пул страниц со счётчиками ссылок, ELF32, адресные пространства,
  CoW-fork (`clone_user_space_cow`/`mark_parent_cow`/`break_cow_page`),
  demand-zero (`map_user_page_lazy`), обработчик `#PF` (`handle_user_page_fault`),
  `mprotect` (`sys_mprotect`/`mprotect_make_writable`), fork/exec/shebang/PATH,
  brk/mmap/munmap, CWD, syscall'ы 1–43 (включая сокеты), сигналы (очередь,
  маски, `sigaction`, вложенные кадры, SIGCHLD/STOP/CONT),
  `on_ctrl_c`/`on_ctrl_z`, `run`/`wait`, статистика пула для `mem`/`lsmem`.
- `src/state.rs` — переменные/алиасы, PATH `/bin:/`, `envp`.
- `src/shell.rs` — редактор строки (UTF-8, стрелки, история, F-клавиши, Tab),
  разбор (пайпы, редиректы, `;`/`&&`/`||`, `&`), задания, запуск программ.
- `src/commands.rs` — таблица 148 команд, справка и диспетчер.
- `src/cmd_fs.rs` — файловые команды (ramfs + `/disk` через vfs).
- `src/cmd_text.rs`, `src/cmd_math.rs`, `src/hash.rs`, `src/calc.rs`, `src/rng.rs`,
  `src/textutil.rs` — текстовые фильтры, математика, хеши, утилиты.
- `src/cmd_sys.rs` — система, процессы (`ps`, `kill`, `run`, `wait`, `jobs`, `fg`, `bg`),
  `layout`, `gfx`/`text`, `acpi`, `reboot`/`shutdown`, `version`/`uname`,
  `mem`/`lsmem` (включая статистику пула страниц), прочее.
- `src/cmd_net.rs` — `ifconfig`/`ip`, `arp`, `ping`, `netstat`, `dhcp`, `dns`/`nslookup`,
  `tcp`, `udp`.
- `src/rtc.rs`, `src/cpuid.rs`, `src/out.rs` — RTC, CPUID, вывод команд (пайпы/редиректы).
- `user/` — `Cargo.toml`, `.cargo/config.toml`, `user.ld`, `build.ps1`, `src/lib.rs`
  (обёртки syscall'ов, `Stat`, `SigAction`, `SockAddrIn`, `socket`/`bind`/`listen`/
  `accept`/`connect`/`send`/`recv`/`sendto`/`recvfrom`/`shutdown`, `pipe`/`dup`/`fcntl`,
  `brk`/`mmap`/`munmap`/`mprotect`, `sigaction`/`sigprocmask`, `wait`-макросы, `print_hex`),
  `src/bin/{hello,echo,counter,bad,spin,forkdemo,sigtest,execdemo,showargs,heapdemo,pipedemo,sigchld,groupdemo,cowdemo,protdemo,demanddemo,tcpdemo,udpdemo,tcpclient}.rs`.
- `build.ps1`, `run.ps1`, `qmp_shot.py`, `qmp_session.py` (`@ctrl-c`, `@wait`, `@key`,
  `@type`, `@mouse`, `@click`, `--no-net`, `--disk`, `--vga`), `mkdisk.py` — сборка,
  запуск, скриншоты, FAT32-образ.
- `docs/` — скриншоты и serial-логи доказательств.

## Направления развития

- Отображение всей RAM, buddy/slab-аллокатор, swap/OOM, read-only/exec-only
  сегменты ELF (`p_flags`), файловый `mmap`, `munmap` части региона, `mremap`,
  `PROT_EXEC` через PAE/NX или программную защиту, VMA-регионы с правами и
  разбиением, COW для `exec` больших процессов.
- Сокеты: `select`/`poll`/`epoll`, неблокирующий ввод-вывод (`O_NONBLOCK`),
  `getsockname`/`getpeername`/`setsockopt`, скользящее окно/SACK/оконное
  масштабирование, полноценный TIME_WAIT, входящие соединения извне через
  hostfwd, очереди UDP-датаграмм больше 2, IPv6, фрагментация IP, ICMP-ошибки,
  DNS AAAA/MX/SRV, DHCP renew, прерывания e1000, virtio-net.
- Диск: DMA/прерывания ATA, LBA48, кэш, несколько томов, `cp -r` с FAT32,
  `tree`/`find`/`du` на `/disk`, ext2 и fsck.
- Сигналы: `alarm`/`setitimer`, `sigwait`/`sigsuspend`, `SA_RESTART`, `WCONTINUED`,
  управляющий терминал/сессии (`setsid`), `%job`-спецификаторы, `waitid`.
- ACPI AML-интерпретатор (батарея, термальные зоны), APIC/IOAPIC, HPET, SMP.
- Shell: `2>`, heredoc, `$(...)`, glob, `if`/`for`/`while`, функции, массивы.
- Графика: перетаскивание/изменение размера и несколько окон, оконный менеджер,
  кнопки/меню/скроллбар, выбор разрешения (1280x800/800x600) и VBE через
  `int 10h`/multiboot video info, двойная буферизация/vsync, аппаратный курсор,
  колесо мыши, GUI-программы ring 3 и оконный syscall/API, шрифты с полноценными
  строчными кириллическими глифами.
- Клавиатура: AltGr, другие раскладки, мёртвые клавиши.
