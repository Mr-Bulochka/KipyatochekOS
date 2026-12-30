// Пользовательские процессы ring 3: пул страниц, загрузчик ELF32,
// системные вызовы int 0x80 и команда shell `run`.

use crate::gdt;
use crate::interrupts::TrapFrame;
use crate::state;
use crate::vfs;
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
pub const SYS_FORK: u32 = 9;
pub const SYS_EXEC: u32 = 10;
pub const SYS_WAITPID: u32 = 11;
pub const SYS_KILL: u32 = 12;
pub const SYS_SIGNAL: u32 = 13;
pub const SYS_SIGRETURN: u32 = 14;

pub const SIGINT: u32 = 2;
pub const SIGKILL: u32 = 9;
pub const SIGTERM: u32 = 15;
const SIG_DFL: u32 = 0;
const SIG_IGN: u32 = 1;
const EINTR: i32 = -4;
const WNOHANG: u32 = 1;

const MAX_ARGS: usize = 16;
const MAX_ENVS: usize = 24;
const MAX_STR_BYTES: usize = 2048;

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

// --- состояние сигналов ---

const EMPTY_FRAME: TrapFrame = TrapFrame {
    gs: 0,
    fs: 0,
    es: 0,
    ds: 0,
    edi: 0,
    esi: 0,
    ebp: 0,
    esp_dummy: 0,
    ebx: 0,
    edx: 0,
    ecx: 0,
    eax: 0,
    vector: 0,
    error: 0,
    eip: 0,
    cs: 0,
    eflags: 0,
    user_esp: 0,
    user_ss: 0,
};

// Обработчики для SIGINT, SIGTERM, SIGKILL (индексы 0, 1, 2).
static mut SIG_HANDLERS: [[u32; 3]; sched::MAX_TASKS] = [[SIG_DFL; 3]; sched::MAX_TASKS];
static mut SIG_TRAMPOLINE: [u32; sched::MAX_TASKS] = [0; sched::MAX_TASKS];
static mut SIG_PENDING: [u32; sched::MAX_TASKS] = [0; sched::MAX_TASKS];
static mut SIG_SAVED_FRAME: [TrapFrame; sched::MAX_TASKS] = [EMPTY_FRAME; sched::MAX_TASKS];
static mut SIG_SAVED_VALID: [bool; sched::MAX_TASKS] = [false; sched::MAX_TASKS];

fn sig_index(sig: u32) -> Option<usize> {
    match sig {
        SIGINT => Some(0),
        SIGTERM => Some(1),
        SIGKILL => Some(2),
        _ => None,
    }
}

fn pending_for(pid: usize) -> u32 {
    if pid >= sched::MAX_TASKS {
        return 0;
    }
    unsafe { (*core::ptr::addr_of!(SIG_PENDING))[pid] }
}

fn set_pending(pid: usize, sig: u32) {
    if pid >= sched::MAX_TASKS {
        return;
    }
    unsafe {
        let pending = &mut *core::ptr::addr_of_mut!(SIG_PENDING);
        pending[pid] |= 1u32 << sig;
    }
}

fn clear_signal_state(pid: usize) {
    if pid >= sched::MAX_TASKS {
        return;
    }
    unsafe {
        let handlers = &mut *core::ptr::addr_of_mut!(SIG_HANDLERS);
        let pending = &mut *core::ptr::addr_of_mut!(SIG_PENDING);
        let saved = &mut *core::ptr::addr_of_mut!(SIG_SAVED_VALID);
        let tramp = &mut *core::ptr::addr_of_mut!(SIG_TRAMPOLINE);
        handlers[pid] = [SIG_DFL; 3];
        pending[pid] = 0;
        saved[pid] = false;
        tramp[pid] = 0;
    }
}

fn copy_signal_state(dst: usize, src: usize) {
    if dst >= sched::MAX_TASKS || src >= sched::MAX_TASKS {
        return;
    }
    unsafe {
        let handlers = &mut *core::ptr::addr_of_mut!(SIG_HANDLERS);
        let tramp = &mut *core::ptr::addr_of_mut!(SIG_TRAMPOLINE);
        let pending = &mut *core::ptr::addr_of_mut!(SIG_PENDING);
        let saved = &mut *core::ptr::addr_of_mut!(SIG_SAVED_VALID);
        handlers[dst] = handlers[src];
        tramp[dst] = tramp[src];
        pending[dst] = 0;
        saved[dst] = false;
    }
}

// --- аргументы argv/envp для пользовательских программ ---

#[derive(Clone, Copy)]
struct ArgStore {
    data: [u8; MAX_STR_BYTES],
    offs: [u16; MAX_ENVS],
    lens: [u16; MAX_ENVS],
    count: usize,
    data_len: usize,
}

const EMPTY_STORE: ArgStore = ArgStore {
    data: [0; MAX_STR_BYTES],
    offs: [0; MAX_ENVS],
    lens: [0; MAX_ENVS],
    count: 0,
    data_len: 0,
};

static mut ARG_STORE: ArgStore = EMPTY_STORE;
static mut ENV_STORE: ArgStore = EMPTY_STORE;

impl ArgStore {
    fn clear(&mut self) {
        self.count = 0;
        self.data_len = 0;
    }

    fn push_bytes(&mut self, bytes: &[u8]) -> bool {
        if self.count >= MAX_ENVS {
            return false;
        }
        let end = self.data_len + bytes.len();
        if end > MAX_STR_BYTES {
            return false;
        }
        self.data[self.data_len..end].copy_from_slice(bytes);
        self.offs[self.count] = self.data_len as u16;
        self.lens[self.count] = bytes.len() as u16;
        self.count += 1;
        self.data_len = end;
        true
    }

    fn push_str(&mut self, s: &str) -> bool {
        self.push_bytes(s.as_bytes())
    }

    fn push_pair(&mut self, name: &str, value: &str) -> bool {
        if self.count >= MAX_ENVS {
            return false;
        }
        let total = name.len() + 1 + value.len();
        if self.data_len + total > MAX_STR_BYTES {
            return false;
        }
        let start = self.data_len;
        self.data[start..start + name.len()].copy_from_slice(name.as_bytes());
        self.data[start + name.len()] = b'=';
        self.data[start + name.len() + 1..start + total].copy_from_slice(value.as_bytes());
        self.offs[self.count] = start as u16;
        self.lens[self.count] = total as u16;
        self.count += 1;
        self.data_len += total;
        true
    }

    fn get(&self, i: usize) -> &str {
        let off = self.offs[i] as usize;
        let len = self.lens[i] as usize;
        unsafe { core::str::from_utf8_unchecked(&self.data[off..off + len]) }
    }
}

pub struct Builtin {
    pub name: &'static str,
    pub data: &'static [u8],
}

static HELLO_ELF: &[u8] = include_bytes!("../user/bin/hello.elf");
static ECHO_ELF: &[u8] = include_bytes!("../user/bin/echo.elf");
static COUNTER_ELF: &[u8] = include_bytes!("../user/bin/counter.elf");
static BAD_ELF: &[u8] = include_bytes!("../user/bin/bad.elf");
static SPIN_ELF: &[u8] = include_bytes!("../user/bin/spin.elf");
static FORKDEMO_ELF: &[u8] = include_bytes!("../user/bin/forkdemo.elf");
static SIGTEST_ELF: &[u8] = include_bytes!("../user/bin/sigtest.elf");
static EXECDEMO_ELF: &[u8] = include_bytes!("../user/bin/execdemo.elf");

pub static BUILTINS: &[Builtin] = &[
    Builtin { name: "hello", data: HELLO_ELF },
    Builtin { name: "echo", data: ECHO_ELF },
    Builtin { name: "counter", data: COUNTER_ELF },
    Builtin { name: "bad", data: BAD_ELF },
    Builtin { name: "spin", data: SPIN_ELF },
    Builtin { name: "forkdemo", data: FORKDEMO_ELF },
    Builtin { name: "sigtest", data: SIGTEST_ELF },
    Builtin { name: "execdemo", data: EXECDEMO_ELF },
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

/// Копирует пользовательское адресное пространство (для fork): новые таблицы
/// страниц и новые физические страницы с тем же содержимым и флагами.
fn copy_user_space(src_dir: u32) -> Option<u32> {
    let dst_dir = create_user_space()?;
    let ok = (|| -> Option<()> {
        for pdi in 16..1024 {
            let pde = unsafe { *((src_dir as *const u32).add(pdi)) };
            if pde & 1 == 0 {
                continue;
            }
            let src_pt = pde & !0xFFF;
            let dst_pt = alloc_page()?;
            unsafe {
                *((dst_dir as *mut u32).add(pdi)) = dst_pt | (pde & 0xFFF);
            }
            for pti in 0..1024 {
                let pte = unsafe { *((src_pt as *const u32).add(pti)) };
                if pte & 1 == 0 {
                    continue;
                }
                let src_phys = pte & !0xFFF;
                let dst_phys = alloc_page()?;
                unsafe {
                    core::ptr::copy_nonoverlapping(
                        src_phys as *const u8,
                        dst_phys as *mut u8,
                        PAGE_SIZE as usize,
                    );
                    *((dst_pt as *mut u32).add(pti)) = dst_phys | (pte & 0xFFF);
                }
            }
        }
        Some(())
    })();
    if ok.is_none() {
        free_user_space(dst_dir);
        return None;
    }
    Some(dst_dir)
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

/// Читает NUL-терминированную строку из пользовательского пространства.
fn copy_user_string(page_dir: u32, addr: u32, dst: &mut [u8]) -> Option<usize> {
    if addr < USER_BASE || addr >= USER_LIMIT {
        return None;
    }
    for i in 0..dst.len() {
        let va = addr.wrapping_add(i as u32);
        if va >= USER_LIMIT {
            return None;
        }
        let (phys, pte) = translate(page_dir, va)?;
        if pte & 0x04 == 0 {
            return None;
        }
        let b = unsafe { *((phys + (va & 0xFFF)) as *const u8) };
        if b == 0 {
            return Some(i);
        }
        dst[i] = b;
    }
    None
}

fn push_user_u32(page_dir: u32, sp: &mut u32, value: u32) -> bool {
    let next = match sp.checked_sub(4) {
        Some(v) => v,
        None => return false,
    };
    if !copy_to_user(page_dir, next, &value.to_le_bytes()) {
        return false;
    }
    *sp = next;
    true
}

/// Раскладывает argv/envp на пользовательском стеке и возвращает начальный ESP:
/// [argc][argv[0]..argv[n-1]][NULL][envp[0]..envp[m-1]][NULL][строки...].
fn setup_user_stack(
    page_dir: u32,
    stack_top: u32,
    argv: &ArgStore,
    envp: &ArgStore,
) -> Option<u32> {
    let stack_bottom = stack_top - (USER_STACK_PAGES as u32) * PAGE_SIZE;
    let mut sp = stack_top;
    let mut env_addrs = [0u32; MAX_ENVS];
    for i in 0..envp.count {
        let bytes = envp.get(i).as_bytes();
        sp = sp.checked_sub((bytes.len() + 1) as u32)?;
        if sp < stack_bottom + 64 {
            return None;
        }
        if !copy_to_user(page_dir, sp, bytes) {
            return None;
        }
        if !copy_to_user(page_dir, sp + bytes.len() as u32, &[0u8]) {
            return None;
        }
        env_addrs[i] = sp;
    }
    let mut arg_addrs = [0u32; MAX_ENVS];
    for i in 0..argv.count {
        let bytes = argv.get(i).as_bytes();
        sp = sp.checked_sub((bytes.len() + 1) as u32)?;
        if sp < stack_bottom + 64 {
            return None;
        }
        if !copy_to_user(page_dir, sp, bytes) {
            return None;
        }
        if !copy_to_user(page_dir, sp + bytes.len() as u32, &[0u8]) {
            return None;
        }
        arg_addrs[i] = sp;
    }
    sp &= !3;
    // envp: NULL, затем указатели в обратном порядке.
    if !push_user_u32(page_dir, &mut sp, 0) {
        return None;
    }
    for i in (0..envp.count).rev() {
        if !push_user_u32(page_dir, &mut sp, env_addrs[i]) {
            return None;
        }
    }
    // argv: NULL, затем указатели в обратном порядке.
    if !push_user_u32(page_dir, &mut sp, 0) {
        return None;
    }
    for i in (0..argv.count).rev() {
        if !push_user_u32(page_dir, &mut sp, arg_addrs[i]) {
            return None;
        }
    }
    if !push_user_u32(page_dir, &mut sp, argv.count as u32) {
        return None;
    }
    if sp < stack_bottom + 64 {
        return None;
    }
    Some(sp)
}

fn fill_env_from_state(envs: &mut ArgStore) {
    let count = state::var_count();
    for i in 0..count {
        if let Some((name, value)) = state::var_at(i) {
            if !envs.push_pair(name, value) {
                break;
            }
        }
    }
}

/// Разбирает argv/envp из старого адресного пространства перед exec.
fn parse_user_args(old_dir: u32, argv_ptr: u32, envp_ptr: u32, path: &str) -> bool {
    unsafe {
        let args = &mut *core::ptr::addr_of_mut!(ARG_STORE);
        let envs = &mut *core::ptr::addr_of_mut!(ENV_STORE);
        args.clear();
        envs.clear();
        if argv_ptr != 0 {
            for i in 0..MAX_ARGS {
                let mut raw = [0u8; 4];
                if !copy_from_user(old_dir, argv_ptr.wrapping_add((i as u32) * 4), &mut raw) {
                    return false;
                }
                let ptr = u32::from_le_bytes(raw);
                if ptr == 0 {
                    break;
                }
                let mut buf = [0u8; 128];
                let len = match copy_user_string(old_dir, ptr, &mut buf) {
                    Some(n) => n,
                    None => return false,
                };
                let s = match core::str::from_utf8(&buf[..len]) {
                    Ok(s) => s,
                    Err(_) => return false,
                };
                if !args.push_str(s) {
                    return false;
                }
            }
        }
        if args.count == 0 && !args.push_str(path) {
            return false;
        }
        if envp_ptr != 0 {
            for i in 0..MAX_ENVS {
                let mut raw = [0u8; 4];
                if !copy_from_user(old_dir, envp_ptr.wrapping_add((i as u32) * 4), &mut raw) {
                    return false;
                }
                let ptr = u32::from_le_bytes(raw);
                if ptr == 0 {
                    break;
                }
                let mut buf = [0u8; 128];
                let len = match copy_user_string(old_dir, ptr, &mut buf) {
                    Some(n) => n,
                    None => return false,
                };
                let s = match core::str::from_utf8(&buf[..len]) {
                    Ok(s) => s,
                    Err(_) => return false,
                };
                if !envs.push_str(s) {
                    return false;
                }
            }
        } else {
            fill_env_from_state(envs);
        }
        true
    }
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
    clear_signal_state(pid);
    sched::reparent_children(pid);
    loop {
        sched::yield_now();
    }
}

/// Освобождает память, открытые файлы и состояние сигналов процесса.
pub fn release_process(pid: usize) {
    let page_dir = sched::task_page_dir(pid);
    if page_dir != 0 {
        free_user_space(page_dir);
        sched::clear_page_dir(pid);
    }
    clear_open_files(pid);
    clear_signal_state(pid);
}

// --- сигналы ---

/// Отправляет сигнал пользовательскому процессу.
/// SIGKILL завершает сразу, SIGINT/SIGTERM ставятся в очередь до возврата в ring 3.
pub fn send_signal(pid: usize, sig: u32) -> Result<(), &'static str> {
    if sig_index(sig).is_none() {
        return Err("bad signal");
    }
    if pid >= sched::MAX_TASKS || !sched::task_is_user(pid) {
        return Err("no such process");
    }
    if sched::task_is_stopped(pid) {
        return Err("already stopped");
    }
    if sig == SIGKILL {
        if pid == sched::current_pid() {
            terminate_current(128 + SIGKILL as i32);
        }
        sched::mark_stopped(pid, 128 + SIGKILL as i32);
        sched::reparent_children(pid);
        release_process(pid);
        return Ok(());
    }
    set_pending(pid, sig);
    Ok(())
}

/// Ctrl+C из клавиатуры: SIGINT текущему foreground-процессу и его детям.
pub fn on_ctrl_c() {
    let fg = sched::foreground_pid();
    if fg < 3 || !sched::task_is_user(fg) || sched::task_is_stopped(fg) {
        return;
    }
    console::write_str("^C\n");
    send_signal_tree(fg, SIGINT);
}

fn send_signal_tree(pid: usize, sig: u32) {
    if pid >= sched::MAX_TASKS || !sched::task_is_user(pid) || sched::task_is_stopped(pid) {
        return;
    }
    let _ = send_signal(pid, sig);
    for child in 3..sched::MAX_TASKS {
        if sched::task_is_user(child) && sched::task_parent(child) == pid {
            send_signal_tree(child, sig);
        }
    }
}

fn sys_signal(pid: usize, sig: u32, handler: u32, trampoline: u32) -> i32 {
    let idx = match sig_index(sig) {
        Some(i) => i,
        None => return -1,
    };
    if sig == SIGKILL {
        return -1; // SIGKILL нельзя перехватить или игнорировать
    }
    let page_dir = sched::task_page_dir(pid);
    if handler > SIG_IGN {
        if handler < USER_BASE || handler >= USER_LIMIT {
            return -1;
        }
        if translate(page_dir, handler).is_none() {
            return -1;
        }
        if trampoline < USER_BASE || trampoline >= USER_LIMIT {
            return -1;
        }
        if translate(page_dir, trampoline).is_none() {
            return -1;
        }
    }
    unsafe {
        let handlers = &mut *core::ptr::addr_of_mut!(SIG_HANDLERS);
        let old = handlers[pid][idx];
        handlers[pid][idx] = handler;
        if handler > SIG_IGN {
            (*core::ptr::addr_of_mut!(SIG_TRAMPOLINE))[pid] = trampoline;
        }
        old as i32
    }
}

/// Доставляет отложенные сигналы перед возвратом в ring 3.
pub fn deliver_signals(frame: *mut TrapFrame) {
    let pid = sched::current_pid();
    if pid < 3 || !sched::task_is_user(pid) {
        return;
    }
    loop {
        let pending = pending_for(pid);
        if pending == 0 {
            return;
        }
        // Берём младший установленный бит.
        let sig = pending.trailing_zeros();
        unsafe {
            let p = &mut *core::ptr::addr_of_mut!(SIG_PENDING);
            p[pid] &= !(1u32 << sig);
        }
        if sig == SIGKILL {
            terminate_current(128 + SIGKILL as i32);
        }
        let idx = match sig_index(sig) {
            Some(i) => i,
            None => continue,
        };
        let handler = unsafe { (*core::ptr::addr_of!(SIG_HANDLERS))[pid][idx] };
        if handler == SIG_IGN {
            continue;
        }
        if handler == SIG_DFL {
            terminate_current(128 + sig as i32);
        }
        // Если обработчик уже выполняется, отложим сигнал до sigreturn.
        let saved_valid = unsafe { (*core::ptr::addr_of!(SIG_SAVED_VALID))[pid] };
        if saved_valid {
            set_pending(pid, sig);
            return;
        }
        let trampoline = unsafe { (*core::ptr::addr_of!(SIG_TRAMPOLINE))[pid] };
        let page_dir = sched::task_page_dir(pid);
        let f = unsafe { &mut *frame };
        let old_esp = f.user_esp;
        // Выравниваем стек под вызов обработчика: esp % 16 == 12 на входе.
        let base = old_esp.wrapping_sub(16) & !15;
        let new_esp = base.wrapping_sub(4);
        let mut call_frame = [0u8; 8];
        call_frame[0..4].copy_from_slice(&trampoline.to_le_bytes());
        call_frame[4..8].copy_from_slice(&sig.to_le_bytes());
        if !copy_to_user(page_dir, new_esp, &call_frame) {
            terminate_current(128 + sig as i32);
        }
        unsafe {
            (*core::ptr::addr_of_mut!(SIG_SAVED_FRAME))[pid] = *f;
            (*core::ptr::addr_of_mut!(SIG_SAVED_VALID))[pid] = true;
        }
        f.eip = handler;
        f.user_esp = new_esp;
        f.eax = 0;
        return;
    }
}

fn sys_sigreturn(pid: usize, frame: *mut TrapFrame) -> bool {
    let valid = unsafe { (*core::ptr::addr_of!(SIG_SAVED_VALID))[pid] };
    if !valid {
        return false;
    }
    unsafe {
        let saved = (*core::ptr::addr_of!(SIG_SAVED_FRAME))[pid];
        *frame = saved;
        (*core::ptr::addr_of_mut!(SIG_SAVED_VALID))[pid] = false;
    }
    true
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
            if pending_for(pid) != 0 {
                return EINTR;
            }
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

fn sys_sleep(pid: usize, ms: u32) -> i32 {
    let ms = ms.min(60_000);
    let start = pit::ticks();
    let need = (ms + 9) / 10;
    while pit::ticks().wrapping_sub(start) < need {
        if pending_for(pid) != 0 {
            return EINTR;
        }
        sched::yield_now();
    }
    0
}

fn sys_fork(pid: usize, frame: *mut TrapFrame) -> i32 {
    let parent_dir = sched::task_page_dir(pid);
    if parent_dir == 0 {
        return -1;
    }
    let child_dir = match copy_user_space(parent_dir) {
        Some(d) => d,
        None => return -1,
    };
    let child_frame = unsafe { *frame };
    let child_pid = match sched::spawn_forked(pid, child_dir, &child_frame) {
        Ok(p) => p,
        Err(_) => {
            free_user_space(child_dir);
            return -1;
        }
    };
    // Наследуем открытые файлы и обработчики сигналов.
    unsafe {
        let files = &mut *core::ptr::addr_of_mut!(OPEN_FILES);
        files[child_pid] = files[pid];
    }
    copy_signal_state(child_pid, pid);
    child_pid as i32
}

fn sys_exec(pid: usize, frame: *mut TrapFrame, args_ptr: u32) -> i32 {
    let old_dir = sched::task_page_dir(pid);
    // Структура ExecArgs: path_ptr, path_len, argv_ptr, envp_ptr.
    let mut raw = [0u8; 16];
    if !copy_from_user(old_dir, args_ptr, &mut raw) {
        return -1;
    }
    let path_ptr = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
    let path_len = u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]);
    let argv_ptr = u32::from_le_bytes([raw[8], raw[9], raw[10], raw[11]]);
    let envp_ptr = u32::from_le_bytes([raw[12], raw[13], raw[14], raw[15]]);
    if path_len == 0 || path_len > MAX_PATH as u32 {
        return -1;
    }
    let mut path_buf = [0u8; MAX_PATH];
    let n = path_len as usize;
    if !copy_from_user(old_dir, path_ptr, &mut path_buf[..n]) {
        return -1;
    }
    let path_str = match core::str::from_utf8(&path_buf[..n]) {
        Ok(s) => s,
        Err(_) => return -1,
    };
    // Короткое имя ищем в /bin, полный путь используем как есть.
    let mut full_buf = [0u8; MAX_PATH + 8];
    let full_path: &str = if path_str.starts_with('/') {
        path_str
    } else {
        let prefix = b"/bin/";
        let total = prefix.len() + path_str.len();
        if total > full_buf.len() {
            return -1;
        }
        full_buf[..prefix.len()].copy_from_slice(prefix);
        full_buf[prefix.len()..total].copy_from_slice(path_str.as_bytes());
        unsafe { core::str::from_utf8_unchecked(&full_buf[..total]) }
    };
    if !parse_user_args(old_dir, argv_ptr, envp_ptr, path_str) {
        return -1;
    }
    let data = match vfs::read_file(full_path) {
        Some(d) => d,
        None => return -1,
    };
    let img = match load_elf(data) {
        Ok(i) => i,
        Err(_) => return -1,
    };
    let user_sp = unsafe {
        let args = &*core::ptr::addr_of!(ARG_STORE);
        let envs = &*core::ptr::addr_of!(ENV_STORE);
        setup_user_stack(img.page_dir, img.stack_top, args, envs)
    };
    let user_sp = match user_sp {
        Some(sp) => sp,
        None => {
            free_user_space(img.page_dir);
            return -1;
        }
    };
    // Переключаем адресное пространство и освобождаем старое.
    memory::switch_page_dir(img.page_dir);
    free_user_space(old_dir);
    sched::set_page_dir(pid, img.page_dir);
    sched::set_task_name(pid, program_name(full_path));
    clear_signal_state(pid);
    // Готовим кадр возврата в ring 3 на точку входа нового ELF.
    unsafe {
        let f = &mut *frame;
        f.eip = img.entry;
        f.user_esp = user_sp;
        f.cs = gdt::USER_CODE as u32;
        f.user_ss = gdt::USER_DATA as u32;
        f.ds = gdt::USER_DATA as u32;
        f.es = gdt::USER_DATA as u32;
        f.fs = gdt::USER_DATA as u32;
        f.gs = gdt::USER_DATA as u32;
        f.eflags = 0x202;
        f.eax = 0;
        f.ebx = 0;
        f.ecx = 0;
        f.edx = 0;
        f.esi = 0;
        f.edi = 0;
        f.ebp = 0;
    }
    0
}

fn sys_waitpid(pid: usize, target: i32, status_ptr: u32, options: u32) -> i32 {
    let page_dir = sched::task_page_dir(pid);
    if status_ptr != 0 && !check_user_range(page_dir, status_ptr, 4, true) {
        return -1;
    }
    let nohang = options & WNOHANG != 0;
    loop {
        let mut chosen: Option<usize> = None;
        if target > 0 {
            let t = target as usize;
            if t >= sched::MAX_TASKS
                || !sched::task_is_user(t)
                || sched::task_parent(t) != pid
                || sched::task_reaped(t)
            {
                return -1;
            }
            chosen = Some(t);
        } else if target == -1 {
            for t in 3..sched::MAX_TASKS {
                if sched::task_is_user(t)
                    && sched::task_parent(t) == pid
                    && !sched::task_reaped(t)
                {
                    if sched::task_is_stopped(t) {
                        chosen = Some(t);
                        break;
                    }
                    if chosen.is_none() {
                        chosen = Some(t);
                    }
                }
            }
            if chosen.is_none() {
                return -1;
            }
        } else {
            return -1;
        }
        let t = chosen.unwrap();
        if sched::task_is_stopped(t) {
            let code = sched::task_exit_code(t);
            sched::mark_reaped(t);
            if status_ptr != 0 {
                let bytes = (code as u32).to_le_bytes();
                if !copy_to_user(page_dir, status_ptr, &bytes) {
                    return -1;
                }
            }
            return t as i32;
        }
        if nohang {
            return 0;
        }
        if pending_for(pid) != 0 {
            return EINTR;
        }
        sched::yield_now();
    }
}

fn sys_kill(target: i32, sig: u32) -> i32 {
    if target <= 0 {
        return -1;
    }
    match send_signal(target as usize, sig) {
        Ok(()) => 0,
        Err(_) => -1,
    }
}

/// Обработчик int 0x80: аргументы в ebx/ecx/edx, результат в eax.
pub fn syscall_dispatch(frame: *mut TrapFrame) {
    let (num, a1, a2, a3) = unsafe {
        let f = &*frame;
        (f.eax, f.ebx, f.ecx, f.edx)
    };
    let pid = sched::current_pid();
    if num == SYS_SIGRETURN {
        if sys_sigreturn(pid, frame) {
            return;
        }
        unsafe {
            (*frame).eax = (-1i32) as u32;
        }
        return;
    }
    let ret: i32 = match num {
        SYS_WRITE => sys_write(pid, a1, a2, a3),
        SYS_EXIT => terminate_current(a1 as i32),
        SYS_READ => sys_read(pid, a1, a2, a3),
        SYS_GETPID => pid as i32,
        SYS_YIELD => {
            sched::yield_now();
            0
        }
        SYS_SLEEP => sys_sleep(pid, a1),
        SYS_OPEN => sys_open(pid, a1, a2),
        SYS_CLOSE => sys_close(pid, a1),
        SYS_FORK => sys_fork(pid, frame),
        SYS_EXEC => sys_exec(pid, frame, a1),
        SYS_WAITPID => sys_waitpid(pid, a1 as i32, a2, a3),
        SYS_KILL => sys_kill(a1 as i32, a2),
        SYS_SIGNAL => sys_signal(pid, a1, a2, a3),
        _ => -1,
    };
    unsafe {
        (*frame).eax = ret as u32;
    }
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

// --- команды shell `run` и `wait` ---

fn program_name(arg: &str) -> &'static str {
    let base = match arg.rfind('/') {
        Some(pos) => &arg[pos + 1..],
        None => arg,
    };
    match base {
        "hello" => "hello",
        "echo" => "echo",
        "counter" => "counter",
        "bad" => "bad",
        "spin" => "spin",
        "forkdemo" => "forkdemo",
        "sigtest" => "sigtest",
        "execdemo" => "execdemo",
        _ => "user",
    }
}

fn print_usage() {
    oprintln!("usage: run [-b] <program> [args]...");
    oprintln!("programs in /bin: hello, echo, counter, bad, spin, forkdemo, sigtest, execdemo");
}

fn prepare_run_args(prog: &str, extra: &[&str]) -> bool {
    unsafe {
        let args = &mut *core::ptr::addr_of_mut!(ARG_STORE);
        let envs = &mut *core::ptr::addr_of_mut!(ENV_STORE);
        args.clear();
        envs.clear();
        if !args.push_str(prog) {
            return false;
        }
        for &a in extra {
            if !args.push_str(a) {
                return false;
            }
        }
        fill_env_from_state(envs);
        true
    }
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
    let extra = &args[idx + 1..];
    let mut path_buf = [0u8; 64];
    let path: &str = if arg.starts_with('/') {
        arg
    } else {
        bin_path(arg, &mut path_buf)
    };
    let data = match vfs::read_file(path) {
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
    if !prepare_run_args(arg, extra) {
        errln!("run: arguments too long");
        free_user_space(img.page_dir);
        return 1;
    }
    let user_sp = unsafe {
        let args = &*core::ptr::addr_of!(ARG_STORE);
        let envs = &*core::ptr::addr_of!(ENV_STORE);
        setup_user_stack(img.page_dir, img.stack_top, args, envs)
    };
    let user_sp = match user_sp {
        Some(sp) => sp,
        None => {
            errln!("run: arguments too long");
            free_user_space(img.page_dir);
            return 1;
        }
    };
    let name = program_name(arg);
    let pid = match sched::spawn_user(name, img.page_dir, img.entry, user_sp, 0) {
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
    sched::set_foreground(pid);
    let code = sched::wait_pid(pid);
    sched::set_foreground(0);
    oprintln!("run: {} exited with code {}", name, code);
    code
}

pub fn cmd_wait(args: &[&str]) -> i32 {
    if args.len() > 1 {
        errln!("usage: wait [pid]");
        return 2;
    }
    if args.len() == 1 {
        let pid = match crate::textutil::parse_i64(args[0]) {
            Some(v) if v >= 0 => v as usize,
            _ => {
                errln!("wait: bad pid '{}'", args[0]);
                return 2;
            }
        };
        if pid >= sched::MAX_TASKS || !sched::task_is_user(pid) {
            errln!("wait: {}: no such process", pid);
            return 1;
        }
        sched::set_foreground(pid);
        let code = sched::wait_pid(pid);
        sched::set_foreground(0);
        oprintln!("wait: pid {} exited with code {}", pid, code);
        return code;
    }
    let mut any = false;
    let mut status = 0;
    for pid in 3..sched::MAX_TASKS {
        if sched::task_is_user(pid) && sched::task_parent(pid) == 0 && !sched::task_reaped(pid) {
            any = true;
            sched::set_foreground(pid);
            let code = sched::wait_pid(pid);
            sched::set_foreground(0);
            oprintln!("wait: pid {} exited with code {}", pid, code);
            status = code;
        }
    }
    if !any {
        oprintln!("wait: no child processes");
    }
    status
}
