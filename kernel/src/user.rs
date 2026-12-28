// Пользовательские процессы ring 3: пул страниц, загрузчик ELF32,
// системные вызовы int 0x80 и команда shell `run`.

use crate::interrupts::TrapFrame;
use crate::{console, errln, keyboard, memory, oprintln, out, pit, ramfs, sched};

const PAGE_SIZE: u32 = 4096;
const USER_BASE: u32 = 0x4000_0000;
const USER_LIMIT: u32 = 0x8000_0000;
const USER_STACK_TOP: u32 = 0x7FFF_0000;
const USER_STACK_PAGES: usize = 4; // 16 КиБ стека пользователя
const POOL_PAGES: usize = 1024; // 4 МиБ под страницы пользовательских процессов
const MAX_OPEN: usize = 4;
const MAX_PATH: usize = 128;

pub const SYS_WRITE: u32 = 1;
pub const SYS_EXIT: u32 = 2;
pub const SYS_READ: u32 = 3;
pub const SYS_GETPID: u32 = 4;
pub const SYS_YIELD: u32 = 5;
pub const SYS_SLEEP: u32 = 6;
pub const SYS_OPEN: u32 = 7;
pub const SYS_CLOSE: u32 = 8;

#[repr(align(4096))]
struct PagePool([u8; POOL_PAGES * PAGE_SIZE as usize]);

static mut POOL: PagePool = PagePool([0; POOL_PAGES * PAGE_SIZE as usize]);
static mut POOL_USED: [bool; POOL_PAGES] = [false; POOL_PAGES];

#[derive(Clone, Copy)]
struct OpenFile {
    used: bool,
    data: *const u8,
    len: usize,
    offset: usize,
}

const EMPTY_OPEN: OpenFile = OpenFile {
    used: false,
    data: core::ptr::null(),
    len: 0,
    offset: 0,
};

static mut OPEN_FILES: [[OpenFile; MAX_OPEN]; sched::MAX_TASKS] =
    [[EMPTY_OPEN; MAX_OPEN]; sched::MAX_TASKS];

pub struct Builtin {
    pub name: &'static str,
    pub data: &'static [u8],
}

static HELLO_ELF: &[u8] = include_bytes!("../user/bin/hello.elf");
static ECHO_ELF: &[u8] = include_bytes!("../user/bin/echo.elf");
static COUNTER_ELF: &[u8] = include_bytes!("../user/bin/counter.elf");
static BAD_ELF: &[u8] = include_bytes!("../user/bin/bad.elf");
static SPIN_ELF: &[u8] = include_bytes!("../user/bin/spin.elf");

pub static BUILTINS: &[Builtin] = &[
    Builtin { name: "hello", data: HELLO_ELF },
    Builtin { name: "echo", data: ECHO_ELF },
    Builtin { name: "counter", data: COUNTER_ELF },
    Builtin { name: "bad", data: BAD_ELF },
    Builtin { name: "spin", data: SPIN_ELF },
];

fn bin_path<'a>(name: &str, buf: &'a mut [u8; 64]) -> &'a str {
    let prefix = b"/bin/";
    let n = prefix.len() + name.len();
    buf[..prefix.len()].copy_from_slice(prefix);
    buf[prefix.len()..n].copy_from_slice(name.as_bytes());
    unsafe { core::str::from_utf8_unchecked(&buf[..n]) }
}

/// Кладёт встроенные ELF-бинарники в ramfs (/bin/hello и т.д.).
pub fn init() {
    let _ = ramfs::mkdir("/bin");
    for b in BUILTINS {
        let mut buf = [0u8; 64];
        let path = bin_path(b.name, &mut buf);
        let _ = ramfs::write_file(path, b.data);
    }
}

// --- пул физических страниц (identity mapped в .bss ядра) ---

fn pool_base() -> u32 {
    unsafe { (&mut *core::ptr::addr_of_mut!(POOL)).0.as_mut_ptr() as u32 }
}

fn alloc_page() -> Option<u32> {
    unsafe {
        let used = &mut *core::ptr::addr_of_mut!(POOL_USED);
        for i in 0..POOL_PAGES {
            if !used[i] {
                used[i] = true;
                let addr = pool_base() + (i as u32) * PAGE_SIZE;
                core::ptr::write_bytes(addr as *mut u8, 0, PAGE_SIZE as usize);
                return Some(addr);
            }
        }
        None
    }
}

fn free_page(addr: u32) {
    let base = pool_base();
    if addr < base {
        return;
    }
    let diff = addr - base;
    if diff % PAGE_SIZE != 0 {
        return;
    }
    let idx = (diff / PAGE_SIZE) as usize;
    if idx < POOL_PAGES {
        unsafe {
            (*core::ptr::addr_of_mut!(POOL_USED))[idx] = false;
        }
    }
}

fn free_user_space(page_dir: u32) {
    if page_dir == 0 {
        return;
    }
    for pdi in 16..1024 {
        let pde = unsafe { *((page_dir as *const u32).add(pdi)) };
        if pde & 1 == 0 {
            continue;
        }
        let pt = pde & !0xFFF;
        for pti in 0..1024 {
            let pte = unsafe { *((pt as *const u32).add(pti)) };
            if pte & 1 != 0 {
                free_page(pte & !0xFFF);
            }
        }
        free_page(pt);
    }
    free_page(page_dir);
}

fn create_user_space() -> Option<u32> {
    let dir = alloc_page()?;
    let arr = unsafe { &mut *(dir as *mut [u32; 1024]) };
    memory::copy_kernel_pdes(arr);
    Some(dir)
}

/// Отображает страницу пользователя. Возвращает (физический адрес, новая ли страница).
fn map_user_page(page_dir: u32, vaddr: u32, flags: u32) -> Option<(u32, bool)> {
    let pdi = (vaddr >> 22) as usize;
    let pti = ((vaddr >> 12) & 0x3FF) as usize;
    let pde_ptr = (page_dir as *mut u32).wrapping_add(pdi);
    let mut pde = unsafe { *pde_ptr };
    if pde & 1 == 0 {
        let pt = alloc_page()?;
        pde = pt | 0x07; // present + writable + user
        unsafe {
            *pde_ptr = pde;
        }
    }
    let pt = pde & !0xFFF;
    let pte_ptr = (pt as *mut u32).wrapping_add(pti);
    let pte = unsafe { *pte_ptr };
    if pte & 1 != 0 {
        return Some((pte & !0xFFF, false));
    }
    let phys = alloc_page()?;
    unsafe {
        *pte_ptr = phys | flags;
    }
    Some((phys, true))
}

/// Переводит пользовательский виртуальный адрес в физический.
fn translate(page_dir: u32, vaddr: u32) -> Option<(u32, u32)> {
    if page_dir == 0 {
        return None;
    }
    let pdi = (vaddr >> 22) as usize;
    let pti = ((vaddr >> 12) & 0x3FF) as usize;
    let pde = unsafe { *((page_dir as *const u32).add(pdi)) };
    if pde & 1 == 0 {
        return None;
    }
    let pt = pde & !0xFFF;
    let pte = unsafe { *((pt as *const u32).add(pti)) };
    if pte & 1 == 0 {
        return None;
    }
    Some((pte & !0xFFF, pte))
}

/// Проверяет, что диапазон лежит в пользовательском пространстве и отображён.
fn check_user_range(page_dir: u32, addr: u32, len: u32, write: bool) -> bool {
    if len == 0 {
        return true;
    }
    let end = match addr.checked_add(len) {
        Some(e) => e,
        None => return false,
    };
    if addr < USER_BASE || end > USER_LIMIT {
        return false;
    }
    let mut page = addr & !0xFFF;
    let last = (end - 1) & !0xFFF;
    loop {
        let pdi = (page >> 22) as usize;
        let pti = ((page >> 12) & 0x3FF) as usize;
        let pde = unsafe { *((page_dir as *const u32).add(pdi)) };
        if pde & 0x05 != 0x05 {
            return false;
        }
        let pt = pde & !0xFFF;
        let pte = unsafe { *((pt as *const u32).add(pti)) };
        if pte & 0x05 != 0x05 {
            return false;
        }
        if write && pte & 0x02 == 0 {
            return false;
        }
        if page == last {
            break;
        }
        page = page.wrapping_add(PAGE_SIZE);
    }
    true
}

fn copy_from_user(page_dir: u32, user_addr: u32, dst: &mut [u8]) -> bool {
    if !check_user_range(page_dir, user_addr, dst.len() as u32, false) {
        return false;
    }
    let mut off = 0usize;
    while off < dst.len() {
        let va = user_addr.wrapping_add(off as u32);
        let (phys, _) = match translate(page_dir, va) {
            Some(v) => v,
            None => return false,
        };
        let page_off = (va & 0xFFF) as usize;
        let chunk = ((PAGE_SIZE as usize) - page_off).min(dst.len() - off);
        unsafe {
            core::ptr::copy_nonoverlapping(
                (phys as *const u8).add(page_off),
                dst.as_mut_ptr().add(off),
                chunk,
            );
        }
        off += chunk;
    }
    true
}

fn copy_to_user(page_dir: u32, user_addr: u32, src: &[u8]) -> bool {
    if !check_user_range(page_dir, user_addr, src.len() as u32, true) {
        return false;
    }
    let mut off = 0usize;
    while off < src.len() {
        let va = user_addr.wrapping_add(off as u32);
        let (phys, _) = match translate(page_dir, va) {
            Some(v) => v,
            None => return false,
        };
        let page_off = (va & 0xFFF) as usize;
        let chunk = ((PAGE_SIZE as usize) - page_off).min(src.len() - off);
        unsafe {
            core::ptr::copy_nonoverlapping(
                src.as_ptr().add(off),
                (phys as *mut u8).add(page_off),
                chunk,
            );
        }
        off += chunk;
    }
    true
}

fn zero_user_bytes(page_dir: u32, vaddr: u32, len: usize) -> bool {
    let zeros = [0u8; 256];
    let mut off = 0usize;
    while off < len {
        let chunk = (len - off).min(zeros.len());
        if !copy_to_user(page_dir, vaddr.wrapping_add(off as u32), &zeros[..chunk]) {
            return false;
        }
        off += chunk;
    }
    true
}

// --- загрузчик ELF32 ---

fn rd16(data: &[u8], off: usize) -> Option<u16> {
    let end = off.checked_add(2)?;
    if end > data.len() {
        return None;
    }
    Some(u16::from_le_bytes([data[off], data[off + 1]]))
}

fn rd32(data: &[u8], off: usize) -> Option<u32> {
    let end = off.checked_add(4)?;
    if end > data.len() {
        return None;
    }
    Some(u32::from_le_bytes([
        data[off],
        data[off + 1],
        data[off + 2],
        data[off + 3],
    ]))
}

pub struct LoadedImage {
    pub entry: u32,
    pub page_dir: u32,
    pub stack_top: u32,
}

/// Загружает ELF32 (i386, ET_EXEC) в новое адресное пространство.
pub fn load_elf(image: &[u8]) -> Result<LoadedImage, &'static str> {
    if image.len() < 52 {
        return Err("image too small");
    }
    if &image[0..4] != b"\x7fELF" {
        return Err("not an ELF file");
    }
    if image[4] != 1 || image[5] != 1 {
        return Err("not ELF32 little-endian");
    }
    let e_type = rd16(image, 16).ok_or("bad ELF header")?;
    let e_machine = rd16(image, 18).ok_or("bad ELF header")?;
    if e_type != 2 || e_machine != 3 {
        return Err("not an i386 executable");
    }
    let entry = rd32(image, 24).ok_or("bad ELF header")?;
    let phoff = rd32(image, 28).ok_or("bad ELF header")? as usize;
    let phentsize = rd16(image, 42).ok_or("bad ELF header")? as usize;
    let phnum = rd16(image, 44).ok_or("bad ELF header")? as usize;
    if phentsize < 32 || phnum == 0 || phnum > 32 {
        return Err("bad program headers");
    }

    let page_dir = create_user_space().ok_or("out of user memory")?;
    let result = (|| -> Result<(), &'static str> {
        for i in 0..phnum {
            let off = phoff
                .checked_add(i.checked_mul(phentsize).ok_or("bad program header")?)
                .ok_or("bad program header")?;
            let p_type = rd32(image, off).ok_or("bad program header")?;
            if p_type != 1 {
                continue; // PT_LOAD
            }
            let p_offset = rd32(image, off + 4).ok_or("bad program header")? as usize;
            let p_vaddr = rd32(image, off + 8).ok_or("bad program header")?;
            let p_filesz = rd32(image, off + 16).ok_or("bad program header")? as usize;
            let p_memsz = rd32(image, off + 20).ok_or("bad program header")? as usize;
            if p_memsz == 0 {
                continue;
            }
            if p_filesz > p_memsz {
                return Err("bad segment sizes");
            }
            let vend = p_vaddr
                .checked_add(p_memsz as u32)
                .ok_or("segment overflow")?;
            if p_vaddr < USER_BASE || vend > USER_LIMIT {
                return Err("segment outside user space");
            }
            let fend = p_offset.checked_add(p_filesz).ok_or("segment overflow")?;
            if fend > image.len() {
                return Err("segment outside image");
            }
            let start_page = p_vaddr & !0xFFF;
            let end_page = (vend + 0xFFF) & !0xFFF;
            let mut page = start_page;
            while page < end_page {
                if map_user_page(page_dir, page, 0x07).is_none() {
                    return Err("out of user memory");
                }
                page = page.checked_add(PAGE_SIZE).ok_or("segment overflow")?;
            }
            if p_filesz > 0
                && !copy_to_user(page_dir, p_vaddr, &image[p_offset..p_offset + p_filesz])
            {
                return Err("failed to copy segment");
            }
            if p_memsz > p_filesz
                && !zero_user_bytes(
                    page_dir,
                    p_vaddr + p_filesz as u32,
                    p_memsz - p_filesz,
                )
            {
                return Err("failed to zero bss");
            }
        }
        for i in 0..USER_STACK_PAGES {
            let va = USER_STACK_TOP - ((i as u32) + 1) * PAGE_SIZE;
            if map_user_page(page_dir, va, 0x07).is_none() {
                return Err("out of user memory");
            }
        }
        if entry < USER_BASE || entry >= USER_LIMIT || translate(page_dir, entry).is_none() {
            return Err("bad entry point");
        }
        Ok(())
    })();

    if let Err(e) = result {
        free_user_space(page_dir);
        return Err(e);
    }
    Ok(LoadedImage {
        entry,
        page_dir,
        stack_top: USER_STACK_TOP,
    })
}

// --- системные вызовы ---

fn clear_open_files(pid: usize) {
    if pid >= sched::MAX_TASKS {
        return;
    }
    unsafe {
        let files = &mut *core::ptr::addr_of_mut!(OPEN_FILES);
        for f in files[pid].iter_mut() {
            *f = EMPTY_OPEN;
        }
    }
}

/// Завершает текущий пользовательский процесс и переключает на другую задачу.
pub fn terminate_current(code: i32) -> ! {
    let pid = sched::current_pid();
    sched::mark_stopped(pid, code);
    let page_dir = sched::task_page_dir(pid);
    if page_dir != 0 {
        memory::switch_page_dir(memory::kernel_page_dir());
        free_user_space(page_dir);
        sched::clear_page_dir(pid);
    }
    clear_open_files(pid);
    loop {
        sched::yield_now();
    }
}

/// Освобождает память и открытые файлы процесса (после kill из shell).
pub fn release_process(pid: usize) {
    let page_dir = sched::task_page_dir(pid);
    if page_dir != 0 {
        free_user_space(page_dir);
        sched::clear_page_dir(pid);
    }
    clear_open_files(pid);
}

fn sys_write(pid: usize, fd: u32, buf: u32, len: u32) -> i32 {
    if fd != 1 && fd != 2 {
        return -1;
    }
    if len == 0 {
        return 0;
    }
    let page_dir = sched::task_page_dir(pid);
    if !check_user_range(page_dir, buf, len, false) {
        return -1;
    }
    let mut tmp = [0u8; 256];
    let mut off = 0u32;
    while off < len {
        let chunk = ((len - off) as usize).min(tmp.len());
        if !copy_from_user(page_dir, buf + off, &mut tmp[..chunk]) {
            return -1;
        }
        if fd == 1 {
            out::write_bytes(&tmp[..chunk]);
        } else {
            console::write_bytes(&tmp[..chunk]);
        }
        off += chunk as u32;
    }
    len as i32
}

fn sys_read(pid: usize, fd: u32, buf: u32, len: u32) -> i32 {
    if len == 0 {
        return 0;
    }
    let page_dir = sched::task_page_dir(pid);
    if !check_user_range(page_dir, buf, len, true) {
        return -1;
    }
    if fd == 0 {
        let mut tmp = [0u8; 256];
        let max = (len as usize).min(tmp.len());
        // Ждём первый символ, отдавая процессор другим задачам.
        let first = loop {
            if let Some(c) = keyboard::pop_char() {
                break c;
            }
            sched::yield_now();
        };
        tmp[0] = first;
        let mut n = 1usize;
        while n < max {
            match keyboard::pop_char() {
                Some(c) => {
                    tmp[n] = c;
                    n += 1;
                }
                None => break,
            }
        }
        if !copy_to_user(page_dir, buf, &tmp[..n]) {
            return -1;
        }
        return n as i32;
    }
    if fd >= 3 {
        let idx = (fd - 3) as usize;
        if idx >= MAX_OPEN {
            return -1;
        }
        unsafe {
            let files = &mut *core::ptr::addr_of_mut!(OPEN_FILES);
            let f = &mut files[pid][idx];
            if !f.used {
                return -1;
            }
            let remaining = f.len.saturating_sub(f.offset);
            let n = (len as usize).min(remaining).min(256);
            if n == 0 {
                return 0;
            }
            let mut tmp = [0u8; 256];
            core::ptr::copy_nonoverlapping(f.data.add(f.offset), tmp.as_mut_ptr(), n);
            f.offset += n;
            if !copy_to_user(page_dir, buf, &tmp[..n]) {
                return -1;
            }
            return n as i32;
        }
    }
    -1
}

fn sys_open(pid: usize, path_ptr: u32, path_len: u32) -> i32 {
    if path_len == 0 || path_len > MAX_PATH as u32 {
        return -1;
    }
    let page_dir = sched::task_page_dir(pid);
    let mut buf = [0u8; MAX_PATH];
    let n = path_len as usize;
    if !copy_from_user(page_dir, path_ptr, &mut buf[..n]) {
        return -1;
    }
    let path = match core::str::from_utf8(&buf[..n]) {
        Ok(s) => s,
        Err(_) => return -1,
    };
    let data = match ramfs::read_file(path) {
        Some(d) => d,
        None => return -1,
    };
    unsafe {
        let files = &mut *core::ptr::addr_of_mut!(OPEN_FILES);
        for i in 0..MAX_OPEN {
            if !files[pid][i].used {
                files[pid][i] = OpenFile {
                    used: true,
                    data: data.as_ptr(),
                    len: data.len(),
                    offset: 0,
                };
                return (3 + i) as i32;
            }
        }
    }
    -1
}

fn sys_close(pid: usize, fd: u32) -> i32 {
    if fd < 3 {
        return -1;
    }
    let idx = (fd - 3) as usize;
    if idx >= MAX_OPEN {
        return -1;
    }
    unsafe {
        let files = &mut *core::ptr::addr_of_mut!(OPEN_FILES);
        if !files[pid][idx].used {
            return -1;
        }
        files[pid][idx] = EMPTY_OPEN;
    }
    0
}

fn sys_sleep(ms: u32) {
    pit::sleep_ms(ms.min(60_000));
}

/// Обработчик int 0x80: аргументы в ebx/ecx/edx, результат в eax.
pub fn syscall_dispatch(frame: *mut TrapFrame) {
    let f = unsafe { &mut *frame };
    let num = f.eax;
    let a1 = f.ebx;
    let a2 = f.ecx;
    let a3 = f.edx;
    let pid = sched::current_pid();
    let ret: i32 = match num {
        SYS_WRITE => sys_write(pid, a1, a2, a3),
        SYS_EXIT => terminate_current(a1 as i32),
        SYS_READ => sys_read(pid, a1, a2, a3),
        SYS_GETPID => pid as i32,
        SYS_YIELD => {
            sched::yield_now();
            0
        }
        SYS_SLEEP => {
            sys_sleep(a1);
            0
        }
        SYS_OPEN => sys_open(pid, a1, a2),
        SYS_CLOSE => sys_close(pid, a1),
        _ => -1,
    };
    f.eax = ret as u32;
}

/// Исключение CPU, произошедшее в ring 3: печатаем и завершаем процесс.
pub fn handle_user_exception(vector: u32, error: u32, eip: u32, cr2: u32) -> ! {
    let pid = sched::current_pid();
    let name = sched::task_name(pid);
    crate::kprintln!();
    crate::kprintln!(
        "[user] pid {} ({}) killed by exception {} ({}) error=0x{:x} eip=0x{:08x}",
        pid,
        name,
        vector,
        crate::interrupts::exception_name(vector),
        error,
        eip
    );
    if vector == 14 {
        crate::kprintln!(
            "[user] page fault at CR2=0x{:08x} (kernel memory is protected)",
            cr2
        );
    }
    terminate_current(128 + vector as i32);
}

// --- команда shell `run` ---

fn print_usage() {
    oprintln!("usage: run [-b] <program>");
    oprintln!("programs in /bin: hello, echo, counter, bad, spin");
}

pub fn cmd_run(args: &[&str]) -> i32 {
    let mut background = false;
    let mut idx = 0usize;
    while idx < args.len() && args[idx].starts_with('-') {
        match args[idx] {
            "-b" => {
                background = true;
                idx += 1;
            }
            "-h" | "--help" => {
                print_usage();
                return 0;
            }
            other => {
                errln!("run: unknown option '{}'", other);
                return 2;
            }
        }
    }
    if idx >= args.len() {
        print_usage();
        return 0;
    }
    let arg = args[idx];
    let mut path_buf = [0u8; 64];
    let path: &str = if arg.starts_with('/') {
        arg
    } else {
        bin_path(arg, &mut path_buf)
    };
    let data = match ramfs::read_file(path) {
        Some(d) => d,
        None => {
            errln!("run: {}: no such program", arg);
            return 1;
        }
    };
    let img = match load_elf(data) {
        Ok(i) => i,
        Err(e) => {
            errln!("run: {}: {}", arg, e);
            return 1;
        }
    };
    let name: &'static str = match arg {
        "hello" | "/bin/hello" => "hello",
        "echo" | "/bin/echo" => "echo",
        "counter" | "/bin/counter" => "counter",
        "bad" | "/bin/bad" => "bad",
        "spin" | "/bin/spin" => "spin",
        _ => "user",
    };
    let pid = match sched::spawn_user(name, img.page_dir, img.entry, img.stack_top) {
        Ok(p) => p,
        Err(e) => {
            errln!("run: {}", e);
            free_user_space(img.page_dir);
            return 1;
        }
    };
    if background {
        oprintln!("run: started {} as pid {}", name, pid);
        return 0;
    }
    let code = sched::wait_pid(pid);
    oprintln!("run: {} exited with code {}", name, code);
    code
}
