// Пользовательские процессы ring 3: пул страниц, загрузчик ELF32,
// системные вызовы int 0x80 и команда shell `run`.

use crate::fd;
use crate::gdt;
use crate::job;
use crate::interrupts::TrapFrame;
use crate::rtc;
use crate::socket;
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
pub const SYS_PIPE: u32 = 15;
pub const SYS_DUP: u32 = 16;
pub const SYS_DUP2: u32 = 17;
pub const SYS_FCNTL: u32 = 18;
pub const SYS_BRK: u32 = 19;
pub const SYS_MMAP: u32 = 20;
pub const SYS_MUNMAP: u32 = 21;
pub const SYS_STAT: u32 = 22;
pub const SYS_LSEEK: u32 = 23;
pub const SYS_UNLINK: u32 = 24;
pub const SYS_CHDIR: u32 = 25;
pub const SYS_GETCWD: u32 = 26;
pub const SYS_TIME: u32 = 27;
pub const SYS_GETPPID: u32 = 28;
pub const SYS_SIGACTION: u32 = 29;
pub const SYS_SIGPROCMASK: u32 = 30;
pub const SYS_SETPGID: u32 = 31;
pub const SYS_GETPGID: u32 = 32;
pub const SYS_MPROTECT: u32 = 33;
pub const SYS_SOCKET: u32 = 34;
pub const SYS_BIND: u32 = 35;
pub const SYS_LISTEN: u32 = 36;
pub const SYS_ACCEPT: u32 = 37;
pub const SYS_CONNECT: u32 = 38;
pub const SYS_SEND: u32 = 39;
pub const SYS_RECV: u32 = 40;
pub const SYS_SENDTO: u32 = 41;
pub const SYS_RECVFROM: u32 = 42;
pub const SYS_SHUTDOWN: u32 = 43;

// Биты PTE, которые использует ядро (младшие 12 бит — флаги, старшие — физический адрес).
const PTE_PRESENT: u32 = 0x001;
const PTE_WRITABLE: u32 = 0x002;
const PTE_USER: u32 = 0x004;
const PTE_COW: u32 = 0x200; // страница расшарена при fork, запись требует копии
const PTE_DEMAND: u32 = 0x400; // страница ещё не выделена (demand-zero)
const PTE_FLAGS_MASK: u32 = 0xFFF;

const PROT_READ: u32 = 1;
const PROT_WRITE: u32 = 2;
const PROT_EXEC: u32 = 4;
const PROT_VALID_MASK: u32 = PROT_READ | PROT_WRITE | PROT_EXEC;

pub const SIGHUP: u32 = 1;
pub const SIGINT: u32 = 2;
pub const SIGQUIT: u32 = 3;
pub const SIGKILL: u32 = 9;
pub const SIGUSR1: u32 = 10;
pub const SIGUSR2: u32 = 12;
pub const SIGPIPE: u32 = 13;
pub const SIGALRM: u32 = 14;
pub const SIGTERM: u32 = 15;
pub const SIGCHLD: u32 = 17;
pub const SIGCONT: u32 = 18;
pub const SIGSTOP: u32 = 19;
pub const SIGTSTP: u32 = 20;
const SIG_DFL: u32 = 0;
const SIG_IGN: u32 = 1;
const SA_NODEFER: u32 = 0x4000_0000;
const SA_RESTART: u32 = 0x1000_0000;
const EINTR: i32 = -4;
const WNOHANG: u32 = 1;
const WUNTRACED: u32 = 2;
const WCONTINUED: u32 = 8;

const MAX_ARGS: usize = 16;
const MAX_ENVS: usize = 24;
const MAX_STR_BYTES: usize = 2048;

#[repr(align(4096))]
struct PagePool([u8; POOL_PAGES * PAGE_SIZE as usize]);

static mut POOL: PagePool = PagePool([0; POOL_PAGES * PAGE_SIZE as usize]);
static mut POOL_USED: [bool; POOL_PAGES] = [false; POOL_PAGES];
static mut POOL_REFS: [u16; POOL_PAGES] = [0; POOL_PAGES];
static mut POOL_USED_COUNT: u32 = 0;
static mut POOL_PEAK_USED: u32 = 0;
static mut SHARED_COUNT: u32 = 0;
static mut SHARED_PEAK: u32 = 0;
static mut COW_FAULTS: u32 = 0;
static mut COW_COPIES: u32 = 0;
static mut COW_REUSE: u32 = 0;
static mut FORK_SHARED: u32 = 0;
static mut DEMAND_FAULTS: u32 = 0;

/// Статистика пула пользовательских страниц для команды `mem`.
#[derive(Clone, Copy)]
pub struct PoolStats {
    pub used: u32,
    pub total: u32,
    pub peak: u32,
    pub shared: u32,
    pub shared_peak: u32,
    pub cow_faults: u32,
    pub cow_copies: u32,
    pub cow_reuse: u32,
    pub fork_shared: u32,
    pub demand_faults: u32,
}

pub fn pool_stats() -> PoolStats {
    unsafe {
        PoolStats {
            used: *core::ptr::addr_of!(POOL_USED_COUNT),
            total: POOL_PAGES as u32,
            peak: *core::ptr::addr_of!(POOL_PEAK_USED),
            shared: *core::ptr::addr_of!(SHARED_COUNT),
            shared_peak: *core::ptr::addr_of!(SHARED_PEAK),
            cow_faults: *core::ptr::addr_of!(COW_FAULTS),
            cow_copies: *core::ptr::addr_of!(COW_COPIES),
            cow_reuse: *core::ptr::addr_of!(COW_REUSE),
            fork_shared: *core::ptr::addr_of!(FORK_SHARED),
            demand_faults: *core::ptr::addr_of!(DEMAND_FAULTS),
        }
    }
}

// --- состояние процессов: cwd, куча brk, mmap ---

const MAX_CWD: usize = 128;
const MAX_MMAP: usize = 16;
const MMAP_BASE: u32 = 0x6000_0000;
const MMAP_LIMIT: u32 = 0x7000_0000;

#[derive(Clone, Copy)]
struct MmapRegion {
    used: bool,
    addr: u32,
    len: u32,
}

const EMPTY_MMAP: MmapRegion = MmapRegion {
    used: false,
    addr: 0,
    len: 0,
};

static mut CWD_PATHS: [[u8; MAX_CWD]; sched::MAX_TASKS] = [[0; MAX_CWD]; sched::MAX_TASKS];
static mut CWD_LENS: [usize; sched::MAX_TASKS] = [0; sched::MAX_TASKS];
static mut BRK_BASE: [u32; sched::MAX_TASKS] = [0; sched::MAX_TASKS];
static mut BRK_CUR: [u32; sched::MAX_TASKS] = [0; sched::MAX_TASKS];
static mut MMAPS: [[MmapRegion; MAX_MMAP]; sched::MAX_TASKS] =
    [[EMPTY_MMAP; MAX_MMAP]; sched::MAX_TASKS];
static mut MMAP_NEXT: [u32; sched::MAX_TASKS] = [MMAP_BASE; sched::MAX_TASKS];

fn init_proc_state(pid: usize, brk_base: u32) {
    if pid >= sched::MAX_TASKS {
        return;
    }
    unsafe {
        let cwd = &mut (*core::ptr::addr_of_mut!(CWD_PATHS))[pid];
        cwd[0] = b'/';
        (*core::ptr::addr_of_mut!(CWD_LENS))[pid] = 1;
        (*core::ptr::addr_of_mut!(BRK_BASE))[pid] = brk_base;
        (*core::ptr::addr_of_mut!(BRK_CUR))[pid] = brk_base;
        (*core::ptr::addr_of_mut!(MMAPS))[pid] = [EMPTY_MMAP; MAX_MMAP];
        (*core::ptr::addr_of_mut!(MMAP_NEXT))[pid] = MMAP_BASE;
    }
}

fn reset_heap_state(pid: usize, brk_base: u32) {
    if pid >= sched::MAX_TASKS {
        return;
    }
    unsafe {
        (*core::ptr::addr_of_mut!(BRK_BASE))[pid] = brk_base;
        (*core::ptr::addr_of_mut!(BRK_CUR))[pid] = brk_base;
        (*core::ptr::addr_of_mut!(MMAPS))[pid] = [EMPTY_MMAP; MAX_MMAP];
        (*core::ptr::addr_of_mut!(MMAP_NEXT))[pid] = MMAP_BASE;
    }
}

fn copy_proc_state(dst: usize, src: usize) {
    if dst >= sched::MAX_TASKS || src >= sched::MAX_TASKS {
        return;
    }
    unsafe {
        (*core::ptr::addr_of_mut!(CWD_PATHS))[dst] = (*core::ptr::addr_of!(CWD_PATHS))[src];
        (*core::ptr::addr_of_mut!(CWD_LENS))[dst] = (*core::ptr::addr_of!(CWD_LENS))[src];
        (*core::ptr::addr_of_mut!(BRK_BASE))[dst] = (*core::ptr::addr_of!(BRK_BASE))[src];
        (*core::ptr::addr_of_mut!(BRK_CUR))[dst] = (*core::ptr::addr_of!(BRK_CUR))[src];
        (*core::ptr::addr_of_mut!(MMAPS))[dst] = (*core::ptr::addr_of!(MMAPS))[src];
        (*core::ptr::addr_of_mut!(MMAP_NEXT))[dst] = (*core::ptr::addr_of!(MMAP_NEXT))[src];
    }
}

fn clear_mmaps(pid: usize) {
    if pid >= sched::MAX_TASKS {
        return;
    }
    unsafe {
        (*core::ptr::addr_of_mut!(MMAPS))[pid] = [EMPTY_MMAP; MAX_MMAP];
    }
}

fn cwd_of(pid: usize) -> &'static str {
    if pid >= sched::MAX_TASKS {
        return "/";
    }
    unsafe {
        let len = (*core::ptr::addr_of!(CWD_LENS))[pid];
        if len == 0 {
            return "/";
        }
        let buf = &(*core::ptr::addr_of!(CWD_PATHS))[pid];
        core::str::from_utf8_unchecked(&buf[..len])
    }
}

fn set_cwd(pid: usize, path: &str) {
    if pid >= sched::MAX_TASKS || path.is_empty() || path.len() >= MAX_CWD {
        return;
    }
    unsafe {
        let buf = &mut (*core::ptr::addr_of_mut!(CWD_PATHS))[pid];
        buf[..path.len()].copy_from_slice(path.as_bytes());
        (*core::ptr::addr_of_mut!(CWD_LENS))[pid] = path.len();
    }
}

/// Нормализует путь относительно cwd процесса в абсолютный.
fn resolve_user_path(pid: usize, path: &str, out: &mut [u8; 160]) -> Option<usize> {
    let base = if path.starts_with('/') { "/" } else { cwd_of(pid) };
    let mut comps: [(&str, usize); 32] = [("", 0); 32];
    let mut n = 0usize;
    for c in base.split('/') {
        if !c.is_empty() && c != "." {
            if n >= comps.len() {
                return None;
            }
            comps[n] = (c, c.len());
            n += 1;
        }
    }
    for c in path.split('/') {
        if c.is_empty() || c == "." {
            continue;
        }
        if c == ".." {
            if n > 0 {
                n -= 1;
            }
            continue;
        }
        if n >= comps.len() {
            return None;
        }
        comps[n] = (c, c.len());
        n += 1;
    }
    let mut pos = 0usize;
    if n == 0 {
        out[0] = b'/';
        return Some(1);
    }
    for &(comp, clen) in &comps[..n] {
        if pos + 1 + clen > out.len() {
            return None;
        }
        out[pos] = b'/';
        pos += 1;
        out[pos..pos + clen].copy_from_slice(comp.as_bytes());
        pos += clen;
    }
    Some(pos)
}

fn resolve_user_path_str<'a>(pid: usize, path: &str, out: &'a mut [u8; 160]) -> Option<&'a str> {
    let n = resolve_user_path(pid, path, out)?;
    Some(unsafe { core::str::from_utf8_unchecked(&out[..n]) })
}

fn path_to_ramfs(path: &str, out: &mut [u8; 160]) -> Option<usize> {
    if path.len() >= out.len() {
        return None;
    }
    out[..path.len()].copy_from_slice(path.as_bytes());
    Some(path.len())
}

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

const MAX_SIG: usize = 32;
const SIG_QUEUE_CAP: usize = 16;
const SIG_FRAME_MAX: usize = 4;

#[derive(Clone, Copy)]
struct SigQueue {
    items: [u32; SIG_QUEUE_CAP],
    len: usize,
}

const EMPTY_SIG_QUEUE: SigQueue = SigQueue {
    items: [0; SIG_QUEUE_CAP],
    len: 0,
};

#[derive(Clone, Copy)]
struct SavedSigFrame {
    frame: TrapFrame,
    old_mask: u32,
}

const EMPTY_SAVED_FRAME: SavedSigFrame = SavedSigFrame {
    frame: EMPTY_FRAME,
    old_mask: 0,
};

static mut SIG_HANDLERS: [[u32; MAX_SIG]; sched::MAX_TASKS] =
    [[SIG_DFL; MAX_SIG]; sched::MAX_TASKS];
static mut SIG_MASKS: [u32; sched::MAX_TASKS] = [0; sched::MAX_TASKS];
static mut SIG_FLAGS: [[u32; MAX_SIG]; sched::MAX_TASKS] = [[0; MAX_SIG]; sched::MAX_TASKS];
static mut SIG_ACTION_MASKS: [[u32; MAX_SIG]; sched::MAX_TASKS] =
    [[0; MAX_SIG]; sched::MAX_TASKS];
static mut SIG_TRAMP: [[u32; MAX_SIG]; sched::MAX_TASKS] = [[0; MAX_SIG]; sched::MAX_TASKS];
static mut SIG_QUEUES: [SigQueue; sched::MAX_TASKS] = [EMPTY_SIG_QUEUE; sched::MAX_TASKS];
static mut SIG_FRAMES: [[SavedSigFrame; SIG_FRAME_MAX]; sched::MAX_TASKS] =
    [[EMPTY_SAVED_FRAME; SIG_FRAME_MAX]; sched::MAX_TASKS];
static mut SIG_FRAME_DEPTH: [usize; sched::MAX_TASKS] = [0; sched::MAX_TASKS];

fn valid_sig(sig: u32) -> bool {
    sig >= 1 && sig < MAX_SIG as u32
}

fn default_action(sig: u32) -> u8 {
    // 0 = terminate, 1 = ignore, 2 = stop, 3 = continue
    match sig {
        18 => 3,
        17 | 23 | 28 => 1,
        19 | 20 | 21 | 22 => 2,
        _ => 0,
    }
}

fn is_ignored_default(sig: u32) -> bool {
    default_action(sig) == 1 || default_action(sig) == 3
}

fn unmaskable(mask: u32) -> u32 {
    mask & !((1u32 << SIGKILL) | (1u32 << SIGSTOP))
}

fn queue_contains(pid: usize, sig: u32) -> bool {
    unsafe {
        let q = &(*core::ptr::addr_of!(SIG_QUEUES))[pid];
        q.items[..q.len].contains(&sig)
    }
}

fn enqueue_signal(pid: usize, sig: u32) {
    if pid >= sched::MAX_TASKS || !valid_sig(sig) {
        return;
    }
    if sig == SIGKILL || sig == SIGSTOP || sig == SIGCONT {
        // Эти сигналы не маскируются и не теряются; для простоты храним и их.
    }
    unsafe {
        let q = &mut (*core::ptr::addr_of_mut!(SIG_QUEUES))[pid];
        if q.items[..q.len].contains(&sig) {
            return;
        }
        if q.len < SIG_QUEUE_CAP {
            q.items[q.len] = sig;
            q.len += 1;
        }
    }
}

fn dequeue_signal(pid: usize, sig: u32) {
    if pid >= sched::MAX_TASKS {
        return;
    }
    unsafe {
        let q = &mut (*core::ptr::addr_of_mut!(SIG_QUEUES))[pid];
        if let Some(pos) = q.items[..q.len].iter().position(|&s| s == sig) {
            for i in pos..q.len - 1 {
                q.items[i] = q.items[i + 1];
            }
            q.len -= 1;
        }
    }
}

fn queue_mask(pid: usize) -> u32 {
    if pid >= sched::MAX_TASKS {
        return 0;
    }
    unsafe {
        let q = &(*core::ptr::addr_of!(SIG_QUEUES))[pid];
        let mut mask = 0u32;
        for &s in &q.items[..q.len] {
            if valid_sig(s) {
                mask |= 1u32 << s;
            }
        }
        mask
    }
}

/// Маска сигналов, которые реально прервут системный вызов.
fn pending_for(pid: usize) -> u32 {
    if pid >= sched::MAX_TASKS {
        return 0;
    }
    let mask = unsafe { (*core::ptr::addr_of!(SIG_MASKS))[pid] };
    let raw = queue_mask(pid) & !mask;
    if raw == 0 {
        return 0;
    }
    let mut interrupt = 0u32;
    unsafe {
        let handlers = &*core::ptr::addr_of!(SIG_HANDLERS);
        for sig in 1..MAX_SIG {
            if raw & (1u32 << sig) == 0 {
                continue;
            }
            let h = handlers[pid][sig];
            if h == SIG_IGN {
                continue;
            }
            if h == SIG_DFL && is_ignored_default(sig as u32) {
                continue;
            }
            interrupt |= 1u32 << sig;
        }
    }
    interrupt
}

/// Возвращает первый доставляемый (не заблокированный маской) сигнал из очереди.
fn next_deliverable(pid: usize) -> Option<u32> {
    if pid >= sched::MAX_TASKS {
        return None;
    }
    let mask = unsafe { (*core::ptr::addr_of!(SIG_MASKS))[pid] };
    unsafe {
        let q = &(*core::ptr::addr_of!(SIG_QUEUES))[pid];
        for &sig in &q.items[..q.len] {
            if valid_sig(sig) && (mask & (1u32 << sig) == 0) {
                return Some(sig);
            }
        }
    }
    None
}

fn clear_signal_state(pid: usize) {
    if pid >= sched::MAX_TASKS {
        return;
    }
    unsafe {
        (*core::ptr::addr_of_mut!(SIG_HANDLERS))[pid] = [SIG_DFL; MAX_SIG];
        (*core::ptr::addr_of_mut!(SIG_FLAGS))[pid] = [0; MAX_SIG];
        (*core::ptr::addr_of_mut!(SIG_ACTION_MASKS))[pid] = [0; MAX_SIG];
        (*core::ptr::addr_of_mut!(SIG_TRAMP))[pid] = [0; MAX_SIG];
        (*core::ptr::addr_of_mut!(SIG_MASKS))[pid] = 0;
        (*core::ptr::addr_of_mut!(SIG_QUEUES))[pid] = EMPTY_SIG_QUEUE;
        (*core::ptr::addr_of_mut!(SIG_FRAME_DEPTH))[pid] = 0;
    }
}

fn copy_signal_state(dst: usize, src: usize) {
    if dst >= sched::MAX_TASKS || src >= sched::MAX_TASKS {
        return;
    }
    unsafe {
        (*core::ptr::addr_of_mut!(SIG_HANDLERS))[dst] = (*core::ptr::addr_of!(SIG_HANDLERS))[src];
        (*core::ptr::addr_of_mut!(SIG_FLAGS))[dst] = (*core::ptr::addr_of!(SIG_FLAGS))[src];
        (*core::ptr::addr_of_mut!(SIG_ACTION_MASKS))[dst] = (*core::ptr::addr_of!(SIG_ACTION_MASKS))[src];
        (*core::ptr::addr_of_mut!(SIG_TRAMP))[dst] = (*core::ptr::addr_of!(SIG_TRAMP))[src];
        (*core::ptr::addr_of_mut!(SIG_MASKS))[dst] = (*core::ptr::addr_of!(SIG_MASKS))[src];
        (*core::ptr::addr_of_mut!(SIG_QUEUES))[dst] = EMPTY_SIG_QUEUE;
        (*core::ptr::addr_of_mut!(SIG_FRAME_DEPTH))[dst] = 0;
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
static HEAPDEMO_ELF: &[u8] = include_bytes!("../user/bin/heapdemo.elf");
static PIPEDEMO_ELF: &[u8] = include_bytes!("../user/bin/pipedemo.elf");
static SIGCHLD_ELF: &[u8] = include_bytes!("../user/bin/sigchld.elf");
static SHOWARGS_ELF: &[u8] = include_bytes!("../user/bin/showargs.elf");
static GROUPDEMO_ELF: &[u8] = include_bytes!("../user/bin/groupdemo.elf");
static COWDEMO_ELF: &[u8] = include_bytes!("../user/bin/cowdemo.elf");
static PROTDEMO_ELF: &[u8] = include_bytes!("../user/bin/protdemo.elf");
static DEMANDDEMO_ELF: &[u8] = include_bytes!("../user/bin/demanddemo.elf");
static TCPDEMO_ELF: &[u8] = include_bytes!("../user/bin/tcpdemo.elf");
static UDPDEMO_ELF: &[u8] = include_bytes!("../user/bin/udpdemo.elf");
static TCPCLIENT_ELF: &[u8] = include_bytes!("../user/bin/tcpclient.elf");

pub static BUILTINS: &[Builtin] = &[
    Builtin { name: "hello", data: HELLO_ELF },
    Builtin { name: "echo", data: ECHO_ELF },
    Builtin { name: "counter", data: COUNTER_ELF },
    Builtin { name: "bad", data: BAD_ELF },
    Builtin { name: "spin", data: SPIN_ELF },
    Builtin { name: "forkdemo", data: FORKDEMO_ELF },
    Builtin { name: "sigtest", data: SIGTEST_ELF },
    Builtin { name: "execdemo", data: EXECDEMO_ELF },
    Builtin { name: "heapdemo", data: HEAPDEMO_ELF },
    Builtin { name: "pipedemo", data: PIPEDEMO_ELF },
    Builtin { name: "sigchld", data: SIGCHLD_ELF },
    Builtin { name: "showargs", data: SHOWARGS_ELF },
    Builtin { name: "groupdemo", data: GROUPDEMO_ELF },
    Builtin { name: "cowdemo", data: COWDEMO_ELF },
    Builtin { name: "protdemo", data: PROTDEMO_ELF },
    Builtin { name: "demanddemo", data: DEMANDDEMO_ELF },
    Builtin { name: "tcpdemo", data: TCPDEMO_ELF },
    Builtin { name: "udpdemo", data: UDPDEMO_ELF },
    Builtin { name: "tcpclient", data: TCPCLIENT_ELF },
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
    let _ = ramfs::write_file("/bin/script.ksh", b"#!/bin/showargs script-opt\n");
    let _ = ramfs::write_file("/tmp/script.ksh", b"#!/bin/showargs tmp-opt\n");
}

// --- пул физических страниц (identity mapped в .bss ядра) ---

fn pool_base() -> u32 {
    unsafe { (&mut *core::ptr::addr_of_mut!(POOL)).0.as_mut_ptr() as u32 }
}

fn pool_index(addr: u32) -> Option<usize> {
    let base = pool_base();
    if addr < base {
        return None;
    }
    let diff = addr - base;
    if diff % PAGE_SIZE != 0 {
        return None;
    }
    let idx = (diff / PAGE_SIZE) as usize;
    if idx < POOL_PAGES {
        Some(idx)
    } else {
        None
    }
}

fn alloc_page() -> Option<u32> {
    unsafe {
        let used = &mut *core::ptr::addr_of_mut!(POOL_USED);
        let refs = &mut *core::ptr::addr_of_mut!(POOL_REFS);
        for i in 0..POOL_PAGES {
            if !used[i] {
                used[i] = true;
                refs[i] = 1;
                let addr = pool_base() + (i as u32) * PAGE_SIZE;
                core::ptr::write_bytes(addr as *mut u8, 0, PAGE_SIZE as usize);
                let count = &mut *core::ptr::addr_of_mut!(POOL_USED_COUNT);
                *count += 1;
                let peak = &mut *core::ptr::addr_of_mut!(POOL_PEAK_USED);
                if *count > *peak {
                    *peak = *count;
                }
                return Some(addr);
            }
        }
        None
    }
}

/// Освобождает одну ссылку на страницу; физическая страница возвращается в пул,
/// только когда счётчик ссылок (CoW-расшаривание) доходит до нуля.
fn free_page(addr: u32) {
    let idx = match pool_index(addr) {
        Some(i) => i,
        None => return,
    };
    unsafe {
        let used = &mut *core::ptr::addr_of_mut!(POOL_USED);
        let refs = &mut *core::ptr::addr_of_mut!(POOL_REFS);
        if !used[idx] || refs[idx] == 0 {
            return;
        }
        let old = refs[idx];
        refs[idx] = old - 1;
        if old == 2 {
            let sc = &mut *core::ptr::addr_of_mut!(SHARED_COUNT);
            if *sc > 0 {
                *sc -= 1;
            }
        }
        if refs[idx] == 0 {
            used[idx] = false;
            let count = &mut *core::ptr::addr_of_mut!(POOL_USED_COUNT);
            if *count > 0 {
                *count -= 1;
            }
        }
    }
}

fn page_ref_inc(addr: u32) {
    let idx = match pool_index(addr) {
        Some(i) => i,
        None => return,
    };
    unsafe {
        let used = &mut *core::ptr::addr_of_mut!(POOL_USED);
        let refs = &mut *core::ptr::addr_of_mut!(POOL_REFS);
        if !used[idx] || refs[idx] == 0 {
            return;
        }
        let old = refs[idx];
        refs[idx] = old.saturating_add(1);
        if old == 1 {
            let sc = &mut *core::ptr::addr_of_mut!(SHARED_COUNT);
            *sc += 1;
            let peak = &mut *core::ptr::addr_of_mut!(SHARED_PEAK);
            if *sc > *peak {
                *peak = *sc;
            }
        }
    }
}

fn page_refs(addr: u32) -> u16 {
    match pool_index(addr) {
        Some(i) => unsafe { (*core::ptr::addr_of!(POOL_REFS))[i] },
        None => 0,
    }
}

fn free_user_space(page_dir: u32) {
    if page_dir == 0 {
        return;
    }
    for pdi in 16..1024 {
        let pde = unsafe { *((page_dir as *const u32).add(pdi)) };
        if pde & PTE_PRESENT == 0 || pde & PTE_USER == 0 {
            continue;
        }
        let pt = pde & !PTE_FLAGS_MASK;
        for pti in 0..1024 {
            let pte = unsafe { *((pt as *const u32).add(pti)) };
            if pte & PTE_PRESENT != 0 {
                // free_page уменьшает счётчик ссылок: расшаренные CoW-страницы
                // останутся живы, пока на них ссылается другой процесс.
                free_page(pte & !PTE_FLAGS_MASK);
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

/// Создаёт адресное пространство ребёнка при fork по технологии copy-on-write:
/// таблицы страниц копируются, а физические страницы расшариваются с ростом
/// счётчика ссылок; записываемые страницы помечаются PTE_COW и становятся
/// read-only в обоих процессах. Сами страницы не копируются до первой записи.
fn clone_user_space_cow(src_dir: u32) -> Option<u32> {
    let dst_dir = create_user_space()?;
    let ok = (|| -> Option<()> {
        for pdi in 16..1024 {
            let pde = unsafe { *((src_dir as *const u32).add(pdi)) };
            if pde & PTE_PRESENT == 0 || pde & PTE_USER == 0 {
                continue;
            }
            let src_pt = pde & !PTE_FLAGS_MASK;
            let dst_pt = alloc_page()?;
            unsafe {
                *((dst_dir as *mut u32).add(pdi)) = dst_pt | (pde & PTE_FLAGS_MASK);
                let src_tbl = src_pt as *const u32;
                let dst_tbl = dst_pt as *mut u32;
                for pti in 0..1024 {
                    let pte = *src_tbl.add(pti);
                    if pte & PTE_PRESENT != 0 {
                        page_ref_inc(pte & !PTE_FLAGS_MASK);
                        let mut child_pte = pte;
                        if pte & PTE_WRITABLE != 0 && pte & PTE_USER != 0 {
                            // В ребёнке записываемая страница тоже read-only + COW.
                            child_pte = (pte & !PTE_WRITABLE) | PTE_COW;
                        }
                        *dst_tbl.add(pti) = child_pte;
                    } else {
                        // Demand-zero заготовка или пустая запись: копируем как есть,
                        // физической страницы ещё нет и расшаривать нечего.
                        *dst_tbl.add(pti) = pte;
                    }
                }
            }
        }
        Some(())
    })();
    if ok.is_none() {
        // Откат: free_user_space уменьшит счётчики уже расшаренных страниц.
        free_user_space(dst_dir);
        return None;
    }
    Some(dst_dir)
}

/// Переводит записываемые страницы родителя в read-only + COW после успешного
/// клонирования. Возвращает число расшаренных страниц.
fn mark_parent_cow(src_dir: u32) -> u32 {
    let mut shared = 0u32;
    for pdi in 16..1024 {
        let pde = unsafe { *((src_dir as *const u32).add(pdi)) };
        if pde & PTE_PRESENT == 0 || pde & PTE_USER == 0 {
            continue;
        }
        let pt = pde & !PTE_FLAGS_MASK;
        for pti in 0..1024 {
            let ptr = unsafe { (pt as *mut u32).add(pti) };
            let pte = unsafe { *ptr };
            if pte & PTE_PRESENT != 0 && pte & PTE_WRITABLE != 0 && pte & PTE_USER != 0 {
                unsafe {
                    *ptr = (pte & !PTE_WRITABLE) | PTE_COW;
                }
                shared += 1;
            }
        }
    }
    unsafe {
        *core::ptr::addr_of_mut!(FORK_SHARED) += shared;
    }
    shared
}

/// Возвращает указатель на PTE пользовательской страницы (PDE обязан быть
/// present+user). Для PROT_NONE PTE может быть present без user-бита.
fn pte_ptr_user(page_dir: u32, vaddr: u32) -> Option<*mut u32> {
    if page_dir == 0 {
        return None;
    }
    let pdi = (vaddr >> 22) as usize;
    if pdi < 16 || pdi >= 1024 {
        return None;
    }
    let pde = unsafe { *((page_dir as *const u32).add(pdi)) };
    if pde & (PTE_PRESENT | PTE_USER) != (PTE_PRESENT | PTE_USER) {
        return None;
    }
    let pt = pde & !PTE_FLAGS_MASK;
    let pti = ((vaddr >> 12) & 0x3FF) as usize;
    Some((pt as *mut u32).wrapping_add(pti))
}

fn ensure_user_pt(page_dir: u32, pdi: usize) -> Option<u32> {
    if pdi < 16 || pdi >= 1024 {
        return None;
    }
    let pde_ptr = (page_dir as *mut u32).wrapping_add(pdi);
    let pde = unsafe { *pde_ptr };
    if pde & PTE_PRESENT != 0 {
        if pde & PTE_USER == 0 {
            return None;
        }
        return Some(pde & !PTE_FLAGS_MASK);
    }
    let pt = alloc_page()?;
    unsafe {
        *pde_ptr = pt | PTE_PRESENT | PTE_WRITABLE | PTE_USER;
    }
    Some(pt)
}

/// Отображает страницу пользователя сразу (используется загрузчиком ELF и стеком).
/// Возвращает (физический адрес, новая ли страница).
fn map_user_page(page_dir: u32, vaddr: u32, flags: u32) -> Option<(u32, bool)> {
    let pdi = (vaddr >> 22) as usize;
    let pti = ((vaddr >> 12) & 0x3FF) as usize;
    let pt = ensure_user_pt(page_dir, pdi)?;
    let pte_ptr = (pt as *mut u32).wrapping_add(pti);
    let pte = unsafe { *pte_ptr };
    if pte & PTE_PRESENT != 0 {
        return Some((pte & !PTE_FLAGS_MASK, false));
    }
    let phys = alloc_page()?;
    unsafe {
        *pte_ptr = phys | (flags & PTE_FLAGS_MASK) | PTE_PRESENT;
    }
    Some((phys, true))
}

/// Создаёт demand-zero заготовку: PTE без present-бита, но с PTE_DEMAND и
/// логическими правами (user/writable). Физическая страница выделяется при
/// первом обращении (page fault или доступ ядра через translate).
fn map_user_page_lazy(page_dir: u32, vaddr: u32, flags: u32) -> Option<()> {
    let pdi = (vaddr >> 22) as usize;
    let pti = ((vaddr >> 12) & 0x3FF) as usize;
    let pt = ensure_user_pt(page_dir, pdi)?;
    let pte_ptr = (pt as *mut u32).wrapping_add(pti);
    let pte = unsafe { *pte_ptr };
    if pte & (PTE_PRESENT | PTE_DEMAND) != 0 {
        return None;
    }
    unsafe {
        *pte_ptr = (flags & PTE_FLAGS_MASK & !PTE_PRESENT) | PTE_DEMAND;
    }
    Some(())
}

fn is_page_mapped(page_dir: u32, vaddr: u32) -> bool {
    if page_dir == 0 {
        return false;
    }
    let pdi = (vaddr >> 22) as usize;
    if pdi < 16 || pdi >= 1024 {
        return false;
    }
    let pde = unsafe { *((page_dir as *const u32).add(pdi)) };
    if pde & (PTE_PRESENT | PTE_USER) != (PTE_PRESENT | PTE_USER) {
        return false;
    }
    let pt = pde & !PTE_FLAGS_MASK;
    let pti = ((vaddr >> 12) & 0x3FF) as usize;
    let pte = unsafe { *((pt as *const u32).add(pti)) };
    pte & (PTE_PRESENT | PTE_DEMAND) != 0
}

/// Снимает отображение пользовательской страницы: освобождает физическую
/// страницу (если она была выделена) или demand-заготовку.
fn unmap_user_page(page_dir: u32, vaddr: u32) -> bool {
    let ptr = match pte_ptr_user(page_dir, vaddr) {
        Some(p) => p,
        None => return false,
    };
    let pte = unsafe { *ptr };
    if pte == 0 {
        return false;
    }
    if pte & PTE_PRESENT != 0 {
        free_page(pte & !PTE_FLAGS_MASK);
    }
    unsafe {
        *ptr = 0;
        core::arch::asm!("invlpg [{}]", in(reg) vaddr, options(nostack, preserves_flags));
    }
    true
}

/// Переводит пользовательский виртуальный адрес в физический. Demand-zero
/// страница материализуется здесь же (для системных вызовов, копирующих данные
/// в/из пользовательской памяти).
fn translate(page_dir: u32, vaddr: u32) -> Option<(u32, u32)> {
    let ptr = pte_ptr_user(page_dir, vaddr)?;
    let pte = unsafe { *ptr };
    if pte & PTE_PRESENT != 0 {
        if pte & PTE_USER == 0 {
            return None;
        }
        return Some((pte & !PTE_FLAGS_MASK, pte));
    }
    if pte & (PTE_DEMAND | PTE_USER) == (PTE_DEMAND | PTE_USER) {
        let phys = alloc_page()?;
        let new_pte = phys | (pte & PTE_FLAGS_MASK & !PTE_DEMAND) | PTE_PRESENT;
        unsafe {
            *ptr = new_pte;
            core::arch::asm!("invlpg [{}]", in(reg) vaddr, options(nostack, preserves_flags));
            *core::ptr::addr_of_mut!(DEMAND_FAULTS) += 1;
        }
        return Some((phys, new_pte));
    }
    None
}

/// Проверяет, что диапазон лежит в пользовательском пространстве и отображён
/// (включая demand-zero заготовки). Для записи допускает COW-страницы.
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
        if pde & (PTE_PRESENT | PTE_USER) != (PTE_PRESENT | PTE_USER) {
            return false;
        }
        let pt = pde & !PTE_FLAGS_MASK;
        let pte = unsafe { *((pt as *const u32).add(pti)) };
        if pte & PTE_USER == 0 {
            return false;
        }
        let present = pte & PTE_PRESENT != 0;
        let demand = pte & PTE_DEMAND != 0;
        if !present && !demand {
            return false;
        }
        if write {
            if present {
                if pte & PTE_WRITABLE == 0 && pte & PTE_COW == 0 {
                    return false;
                }
            } else if pte & PTE_WRITABLE == 0 {
                return false;
            }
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
        let (mut phys, pte) = match translate(page_dir, va) {
            Some(v) => v,
            None => return false,
        };
        if pte & PTE_WRITABLE == 0 {
            // Запись ядра в CoW-страницу должна сначала сделать её приватной,
            // иначе мы испортили бы страницу другого процесса через identity map.
            if pte & PTE_COW == 0 || !break_cow_page(page_dir, va) {
                return false;
            }
            phys = match translate(page_dir, va) {
                Some((p, _)) => p,
                None => return false,
            };
        }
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

/// Ломает CoW для страницы: если на неё есть другие ссылки, копирует содержимое
/// в новую физическую страницу, иначе просто возвращает writable-бит.
fn break_cow_page(page_dir: u32, vaddr: u32) -> bool {
    let ptr = match pte_ptr_user(page_dir, vaddr) {
        Some(p) => p,
        None => return false,
    };
    let pte = unsafe { *ptr };
    if pte & (PTE_PRESENT | PTE_USER | PTE_COW) != (PTE_PRESENT | PTE_USER | PTE_COW) {
        return false;
    }
    let old_phys = pte & !PTE_FLAGS_MASK;
    let flags = pte & PTE_FLAGS_MASK & !PTE_COW;
    if page_refs(old_phys) > 1 {
        let new_phys = match alloc_page() {
            Some(p) => p,
            None => return false,
        };
        unsafe {
            core::ptr::copy_nonoverlapping(
                old_phys as *const u8,
                new_phys as *mut u8,
                PAGE_SIZE as usize,
            );
            *ptr = new_phys | flags | PTE_WRITABLE;
            core::arch::asm!("invlpg [{}]", in(reg) vaddr, options(nostack, preserves_flags));
            *core::ptr::addr_of_mut!(COW_COPIES) += 1;
        }
        free_page(old_phys);
    } else {
        unsafe {
            *ptr = (pte & !PTE_COW) | PTE_WRITABLE;
            core::arch::asm!("invlpg [{}]", in(reg) vaddr, options(nostack, preserves_flags));
            *core::ptr::addr_of_mut!(COW_REUSE) += 1;
        }
    }
    true
}

/// Делает страницу доступной для записи по mprotect(PROT_WRITE): если страница
/// расшарена (refs > 1) или была COW, создаёт приватную копию.
fn mprotect_make_writable(ptr: *mut u32, pte: u32, vaddr: u32) -> bool {
    let old_phys = pte & !PTE_FLAGS_MASK;
    let base_flags = (pte & PTE_FLAGS_MASK & !(PTE_COW | PTE_WRITABLE)) | PTE_USER;
    let was_cow = pte & PTE_COW != 0;
    if page_refs(old_phys) > 1 {
        let new_phys = match alloc_page() {
            Some(p) => p,
            None => return false,
        };
        unsafe {
            core::ptr::copy_nonoverlapping(
                old_phys as *const u8,
                new_phys as *mut u8,
                PAGE_SIZE as usize,
            );
            *ptr = new_phys | base_flags | PTE_WRITABLE;
            core::arch::asm!("invlpg [{}]", in(reg) vaddr, options(nostack, preserves_flags));
            *core::ptr::addr_of_mut!(COW_COPIES) += 1;
        }
        free_page(old_phys);
    } else {
        unsafe {
            // Физический адрес страницы сохраняем, меняем только флаги PTE.
            *ptr = old_phys | base_flags | PTE_WRITABLE;
            core::arch::asm!("invlpg [{}]", in(reg) vaddr, options(nostack, preserves_flags));
            if was_cow {
                *core::ptr::addr_of_mut!(COW_REUSE) += 1;
            }
        }
    }
    true
}

/// Обработчик page fault из ring 3: demand-zero и copy-on-write.
/// Возвращает true, если исключение обработано и инструкцию нужно повторить.
pub fn handle_user_page_fault(error: u32, cr2: u32) -> bool {
    let pid = sched::current_pid();
    if pid < 3 || !sched::task_is_user(pid) || sched::task_is_zombie(pid) {
        return false;
    }
    if cr2 < USER_BASE || cr2 >= USER_LIMIT {
        return false;
    }
    let page_dir = sched::task_page_dir(pid);
    let ptr = match pte_ptr_user(page_dir, cr2) {
        Some(p) => p,
        None => return false,
    };
    let pte = unsafe { *ptr };
    if error & 0x01 == 0 {
        // Demand-zero: страница ещё не выделена.
        if error & 0x04 == 0 {
            return false;
        }
        if pte & (PTE_DEMAND | PTE_USER) != (PTE_DEMAND | PTE_USER) {
            return false;
        }
        if error & 0x02 != 0 && pte & PTE_WRITABLE == 0 {
            return false;
        }
        let phys = match alloc_page() {
            Some(p) => p,
            None => return false,
        };
        let new_pte = phys | (pte & PTE_FLAGS_MASK & !PTE_DEMAND) | PTE_PRESENT;
        unsafe {
            *ptr = new_pte;
            core::arch::asm!("invlpg [{}]", in(reg) cr2, options(nostack, preserves_flags));
            *core::ptr::addr_of_mut!(DEMAND_FAULTS) += 1;
        }
        return true;
    }
    // Copy-on-write: запись в присутствующую read-only страницу с битом COW.
    if error & 0x02 == 0 || error & 0x04 == 0 {
        return false;
    }
    if pte & (PTE_PRESENT | PTE_USER | PTE_COW) != (PTE_PRESENT | PTE_USER | PTE_COW) {
        return false;
    }
    if break_cow_page(page_dir, cr2) {
        unsafe {
            *core::ptr::addr_of_mut!(COW_FAULTS) += 1;
        }
        true
    } else {
        false
    }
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
    pub end_addr: u32,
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
    let mut image_end: u32 = USER_BASE + PAGE_SIZE;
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
            if end_page > image_end {
                image_end = end_page;
            }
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
        end_addr: image_end,
    })
}

// --- системные вызовы ---

fn clear_open_files(pid: usize) {
    fd::close_all(pid);
}

/// Завершает текущий пользовательский процесс и переключает на другую задачу.
pub fn terminate_current(code: i32) -> ! {
    terminate_with_status(sched::encode_exit(code))
}

pub fn terminate_with_status(status: u32) -> ! {
    let pid = sched::current_pid();
    finish_process(pid, status);
    loop {
        sched::yield_now();
    }
}

pub fn finish_process(pid: usize, status: u32) {
    sched::mark_zombie(pid, status);
    let page_dir = sched::task_page_dir(pid);
    if page_dir != 0 {
        if sched::current_pid() == pid {
            memory::switch_page_dir(memory::kernel_page_dir());
        }
        free_user_space(page_dir);
        sched::clear_page_dir(pid);
    }
    clear_open_files(pid);
    clear_signal_state(pid);
    sched::reparent_children(pid);
    let parent = sched::task_parent(pid);
    if parent < sched::MAX_TASKS {
        sched::wake(parent);
    }
    notify_parent_event(pid, SIGCHLD);
}

/// Освобождает память, открытые файлы и состояние сигналов процесса.
pub fn release_process(pid: usize) {
    let page_dir = sched::task_page_dir(pid);
    if page_dir != 0 {
        free_user_space(page_dir);
        sched::clear_page_dir(pid);
    }
    clear_open_files(pid);
    clear_mmaps(pid);
    clear_signal_state(pid);
}

// --- сигналы ---

fn notify_parent_event(pid: usize, sig: u32) {
    let parent = sched::task_parent(pid);
    if parent < sched::MAX_TASKS {
        sched::wake(parent);
    }
    if parent >= 3
        && parent < sched::MAX_TASKS
        && sched::task_is_user(parent)
        && !sched::task_is_zombie(parent)
    {
        enqueue_signal(parent, sig);
    }
}

/// Отправляет сигнал пользовательскому процессу.
pub fn send_signal(pid: usize, sig: u32) -> Result<(), &'static str> {
    if !valid_sig(sig) {
        return Err("bad signal");
    }
    if pid >= sched::MAX_TASKS || !sched::task_is_user(pid) {
        return Err("no such process");
    }
    if sched::task_is_zombie(pid) {
        return Err("already stopped");
    }
    if sig == SIGKILL {
        if pid == sched::current_pid() {
            terminate_with_status(sched::encode_signal(SIGKILL));
        }
        finish_process(pid, sched::encode_signal(SIGKILL));
        notify_parent_event(pid, SIGCHLD);
        return Ok(());
    }
    if sig == SIGSTOP || sig == SIGTSTP {
        let was_stopped = sched::task_is_job_stopped(pid);
        sched::mark_job_stopped(pid, sig);
        if !was_stopped {
            notify_parent_event(pid, SIGCHLD);
        }
        return Ok(());
    }
    if sig == SIGCONT {
        let resumed = sched::resume_job(pid);
        enqueue_signal(pid, SIGCONT);
        sched::wake(pid);
        if resumed {
            notify_parent_event(pid, SIGCHLD);
        }
        return Ok(());
    }
    enqueue_signal(pid, sig);
    sched::wake(pid);
    Ok(())
}

/// Посылает сигнал группе процессов (pgid).
pub fn send_signal_group(pgid: usize, sig: u32) -> usize {
    let mut count = 0usize;
    for pid in 3..sched::MAX_TASKS {
        if sched::task_is_user(pid)
            && !sched::task_is_zombie(pid)
            && sched::task_pgid(pid) == pgid
        {
            if send_signal(pid, sig).is_ok() {
                count += 1;
            }
        }
    }
    count
}

/// Ctrl+C из клавиатуры: SIGINT всей foreground-группе процессов.
pub fn on_ctrl_c() {
    let pgid = sched::foreground_pgid();
    if pgid == 0 {
        return;
    }
    let mut any = false;
    for pid in 3..sched::MAX_TASKS {
        if sched::task_is_user(pid) && !sched::task_is_zombie(pid) && sched::task_pgid(pid) == pgid {
            any = true;
            break;
        }
    }
    if !any {
        return;
    }
    console::write_str("^C\n");
    send_signal_group(pgid, SIGINT);
}

/// Ctrl+Z из клавиатуры: SIGTSTP foreground-группе.
pub fn on_ctrl_z() {
    let pgid = sched::foreground_pgid();
    if pgid == 0 {
        return;
    }
    let mut any = false;
    for pid in 3..sched::MAX_TASKS {
        if sched::task_is_user(pid) && !sched::task_is_zombie(pid) && sched::task_pgid(pid) == pgid {
            any = true;
            break;
        }
    }
    if !any {
        return;
    }
    console::write_str("^Z\n");
    send_signal_group(pgid, SIGTSTP);
}

fn sys_signal(pid: usize, sig: u32, handler: u32, trampoline: u32) -> i32 {
    if !valid_sig(sig) || sig == SIGKILL || sig == SIGSTOP {
        return -1;
    }
    let page_dir = sched::task_page_dir(pid);
    if handler > SIG_IGN {
        if handler < USER_BASE || handler >= USER_LIMIT || translate(page_dir, handler).is_none() {
            return -1;
        }
        if trampoline < USER_BASE || trampoline >= USER_LIMIT || translate(page_dir, trampoline).is_none() {
            return -1;
        }
    }
    unsafe {
        let idx = sig as usize;
        let old = (*core::ptr::addr_of!(SIG_HANDLERS))[pid][idx];
        (*core::ptr::addr_of_mut!(SIG_HANDLERS))[pid][idx] = handler;
        if handler > SIG_IGN {
            (*core::ptr::addr_of_mut!(SIG_TRAMP))[pid][idx] = trampoline;
        }
        (*core::ptr::addr_of_mut!(SIG_FLAGS))[pid][idx] = 0;
        old as i32
    }
}

fn sys_sigaction(pid: usize, sig: u32, act_ptr: u32, oldact_ptr: u32) -> i32 {
    if !valid_sig(sig) || sig == SIGKILL || sig == SIGSTOP {
        return -1;
    }
    let page_dir = sched::task_page_dir(pid);
    let idx = sig as usize;
    if oldact_ptr != 0 {
        if !check_user_range(page_dir, oldact_ptr, 16, true) {
            return -1;
        }
        let old = unsafe {
            [
                (*core::ptr::addr_of!(SIG_HANDLERS))[pid][idx],
                (*core::ptr::addr_of!(SIG_MASKS))[pid] & 0, // per-signal mask ниже
                (*core::ptr::addr_of!(SIG_FLAGS))[pid][idx],
                (*core::ptr::addr_of!(SIG_TRAMP))[pid][idx],
            ]
        };
        // Храним маску sigaction отдельно в старших битах? Используем SIG_MASKS как
        // текущую маску, а маску обработчика — в дополнительном массиве ниже.
        let sm = unsafe { (*core::ptr::addr_of!(SIG_ACTION_MASKS))[pid][idx] };
        let mut buf = [0u8; 16];
        buf[0..4].copy_from_slice(&old[0].to_le_bytes());
        buf[4..8].copy_from_slice(&sm.to_le_bytes());
        buf[8..12].copy_from_slice(&old[2].to_le_bytes());
        buf[12..16].copy_from_slice(&old[3].to_le_bytes());
        if !copy_to_user(page_dir, oldact_ptr, &buf) {
            return -1;
        }
    }
    if act_ptr != 0 {
        if !check_user_range(page_dir, act_ptr, 16, false) {
            return -1;
        }
        let mut buf = [0u8; 16];
        if !copy_from_user(page_dir, act_ptr, &mut buf) {
            return -1;
        }
        let handler = u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]);
        let mask = u32::from_le_bytes([buf[4], buf[5], buf[6], buf[7]]);
        let flags = u32::from_le_bytes([buf[8], buf[9], buf[10], buf[11]]);
        let tramp = u32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]);
        if handler > SIG_IGN {
            if handler < USER_BASE || handler >= USER_LIMIT || translate(page_dir, handler).is_none() {
                return -1;
            }
            if tramp < USER_BASE || tramp >= USER_LIMIT || translate(page_dir, tramp).is_none() {
                return -1;
            }
        }
        unsafe {
            (*core::ptr::addr_of_mut!(SIG_HANDLERS))[pid][idx] = handler;
            (*core::ptr::addr_of_mut!(SIG_ACTION_MASKS))[pid][idx] = mask;
            (*core::ptr::addr_of_mut!(SIG_FLAGS))[pid][idx] = flags;
            if handler > SIG_IGN {
                (*core::ptr::addr_of_mut!(SIG_TRAMP))[pid][idx] = tramp;
            }
        }
    }
    0
}

fn sys_sigprocmask(pid: usize, how: u32, set_ptr: u32, oldset_ptr: u32) -> i32 {
    let page_dir = sched::task_page_dir(pid);
    let old = unsafe { (*core::ptr::addr_of!(SIG_MASKS))[pid] };
    if oldset_ptr != 0 {
        if !check_user_range(page_dir, oldset_ptr, 4, true) {
            return -1;
        }
        if !copy_to_user(page_dir, oldset_ptr, &old.to_le_bytes()) {
            return -1;
        }
    }
    if set_ptr != 0 {
        if !check_user_range(page_dir, set_ptr, 4, false) {
            return -1;
        }
        let mut buf = [0u8; 4];
        if !copy_from_user(page_dir, set_ptr, &mut buf) {
            return -1;
        }
        let set = unmaskable(u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]));
        let new = match how {
            0 => unmaskable(old | set), // SIG_BLOCK
            1 => unmaskable(old & !set), // SIG_UNBLOCK
            2 => set,                   // SIG_SETMASK
            _ => return -1,
        };
        unsafe {
            (*core::ptr::addr_of_mut!(SIG_MASKS))[pid] = new;
        }
    }
    0
}

/// Доставляет один отложенный сигнал перед возвратом в ring 3.
pub fn deliver_signals(frame: *mut TrapFrame) {
    let pid = sched::current_pid();
    if pid < 3 || !sched::task_is_user(pid) || sched::task_is_zombie(pid) {
        return;
    }
    let sig = match next_deliverable(pid) {
        Some(s) => s,
        None => return,
    };
    dequeue_signal(pid, sig);
    if sig == SIGKILL {
        terminate_with_status(sched::encode_signal(SIGKILL));
    }
    let handler = unsafe { (*core::ptr::addr_of!(SIG_HANDLERS))[pid][sig as usize] };
    let flags = unsafe { (*core::ptr::addr_of!(SIG_FLAGS))[pid][sig as usize] };
    if handler == SIG_IGN {
        return;
    }
    if handler == SIG_DFL {
        match default_action(sig) {
            0 => terminate_with_status(sched::encode_signal(sig)),
            1 => return,
            2 => {
                let was_stopped = sched::task_is_job_stopped(pid);
                sched::mark_job_stopped(pid, sig);
                if !was_stopped {
                    notify_parent_event(pid, SIGCHLD);
                }
                return;
            }
            _ => return,
        }
    }
    let depth = unsafe { (*core::ptr::addr_of!(SIG_FRAME_DEPTH))[pid] };
    if depth >= SIG_FRAME_MAX {
        enqueue_signal(pid, sig);
        return;
    }
    let tramp = unsafe { (*core::ptr::addr_of!(SIG_TRAMP))[pid][sig as usize] };
    let action_mask = unsafe { (*core::ptr::addr_of!(SIG_ACTION_MASKS))[pid][sig as usize] };
    let old_mask = unsafe { (*core::ptr::addr_of!(SIG_MASKS))[pid] };
    let page_dir = sched::task_page_dir(pid);
    let f = unsafe { &mut *frame };
    let old_esp = f.user_esp;
    // Выравниваем стек под вызов обработчика: esp % 16 == 12 на входе.
    let base = old_esp.wrapping_sub(16) & !15;
    let new_esp = base.wrapping_sub(4);
    let mut call_frame = [0u8; 8];
    call_frame[0..4].copy_from_slice(&tramp.to_le_bytes());
    call_frame[4..8].copy_from_slice(&sig.to_le_bytes());
    if !copy_to_user(page_dir, new_esp, &call_frame) {
        terminate_with_status(sched::encode_signal(sig));
    }
    unsafe {
        let stack = &mut (*core::ptr::addr_of_mut!(SIG_FRAMES))[pid];
        stack[depth] = SavedSigFrame {
            frame: *f,
            old_mask,
        };
        (*core::ptr::addr_of_mut!(SIG_FRAME_DEPTH))[pid] = depth + 1;
        let mut new_mask = old_mask | action_mask;
        if flags & SA_NODEFER == 0 {
            new_mask |= 1u32 << sig;
        }
        (*core::ptr::addr_of_mut!(SIG_MASKS))[pid] = unmaskable(new_mask);
    }
    f.eip = handler;
    f.user_esp = new_esp;
    f.eax = 0;
}

fn sys_sigreturn(pid: usize, frame: *mut TrapFrame) -> bool {
    let depth = unsafe { (*core::ptr::addr_of!(SIG_FRAME_DEPTH))[pid] };
    if depth == 0 {
        return false;
    }
    unsafe {
        let saved = (*core::ptr::addr_of!(SIG_FRAMES))[pid][depth - 1];
        *frame = saved.frame;
        (*core::ptr::addr_of_mut!(SIG_FRAME_DEPTH))[pid] = depth - 1;
        (*core::ptr::addr_of_mut!(SIG_MASKS))[pid] = saved.old_mask;
    }
    true
}

fn read_user_path(pid: usize, ptr: u32, len: u32, out: &mut [u8; MAX_PATH]) -> Option<usize> {
    if len == 0 || len as usize >= out.len() {
        return None;
    }
    let page_dir = sched::task_page_dir(pid);
    let n = len as usize;
    if !copy_from_user(page_dir, ptr, &mut out[..n]) {
        return None;
    }
    Some(n)
}

fn unix_time() -> u32 {
    let dt = rtc::read();
    let mut y = dt.year as i64;
    let m = dt.month as i64;
    let d = dt.day as i64;
    if m <= 2 {
        y -= 1;
    }
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    let secs = days * 86400
        + dt.hour as i64 * 3600
        + dt.minute as i64 * 60
        + dt.second as i64;
    secs.max(0) as u32
}

fn sys_write(pid: usize, fd_num: u32, buf: u32, len: u32) -> i32 {
    let fd_idx = fd_num as usize;
    let entry = match fd::get(pid, fd_idx) {
        Some(e) => e,
        None => return -1,
    };
    if len == 0 {
        return 0;
    }
    let page_dir = sched::task_page_dir(pid);
    if !check_user_range(page_dir, buf, len, false) {
        return -1;
    }
    let mut tmp = [0u8; 256];
    match entry.kind {
        fd::FdKind::ConsoleOut => {
            let mut off = 0u32;
            while off < len {
                let chunk = ((len - off) as usize).min(tmp.len());
                if !copy_from_user(page_dir, buf + off, &mut tmp[..chunk]) {
                    return -1;
                }
                out::write_bytes(&tmp[..chunk]);
                off += chunk as u32;
            }
            len as i32
        }
        fd::FdKind::ConsoleErr => {
            let mut off = 0u32;
            while off < len {
                let chunk = ((len - off) as usize).min(tmp.len());
                if !copy_from_user(page_dir, buf + off, &mut tmp[..chunk]) {
                    return -1;
                }
                console::write_bytes(&tmp[..chunk]);
                off += chunk as u32;
            }
            len as i32
        }
        fd::FdKind::File {
            file,
            offset,
            writable,
            append,
        } => {
            if !writable {
                return -1;
            }
            let mut off = 0u32;
            let mut total = 0usize;
            let mut cur_off = offset;
            while off < len {
                let chunk = ((len - off) as usize).min(tmp.len());
                if !copy_from_user(page_dir, buf + off, &mut tmp[..chunk]) {
                    return -1;
                }
                let ok = if append {
                    fd::file_append(file, &tmp[..chunk])
                } else {
                    fd::file_write_at(file, cur_off, &tmp[..chunk])
                };
                if !ok {
                    return -1;
                }
                if !append {
                    cur_off += chunk;
                }
                total += chunk;
                off += chunk as u32;
            }
            if append {
                if let Some((_, flen)) = fd::file_data(file) {
                    fd::set_offset(pid, fd_idx, flen);
                }
            } else {
                fd::set_offset(pid, fd_idx, cur_off);
            }
            total as i32
        }
        fd::FdKind::PipeWrite { pipe } => {
            let mut off = 0u32;
            while off < len {
                let chunk = ((len - off) as usize).min(tmp.len());
                if !copy_from_user(page_dir, buf + off, &mut tmp[..chunk]) {
                    return -1;
                }
                loop {
                    if pending_for(pid) != 0 {
                        return if off > 0 { off as i32 } else { EINTR };
                    }
                    match fd::pipe_write(pipe, &tmp[..chunk]) {
                        fd::PipeWriteResult::Written(n) => {
                            off += n as u32;
                            break;
                        }
                        fd::PipeWriteResult::Full => {
                            sched::block_current(sched::BlockKind::Pipe);
                        }
                        fd::PipeWriteResult::Closed | fd::PipeWriteResult::Invalid => {
                            return if off > 0 { off as i32 } else { -1 };
                        }
                    }
                }
            }
            len as i32
        }
        fd::FdKind::Socket { sock } => user_sock_send(pid, sock, buf, len),
        _ => -1,
    }
}

fn sys_read(pid: usize, fd_num: u32, buf: u32, len: u32) -> i32 {
    let fd_idx = fd_num as usize;
    let entry = match fd::get(pid, fd_idx) {
        Some(e) => e,
        None => return -1,
    };
    if len == 0 {
        return 0;
    }
    let page_dir = sched::task_page_dir(pid);
    if !check_user_range(page_dir, buf, len, true) {
        return -1;
    }
    match entry.kind {
        fd::FdKind::ConsoleIn => {
            let mut tmp = [0u8; 256];
            let max = (len as usize).min(tmp.len());
            let first = loop {
                if pending_for(pid) != 0 {
                    return EINTR;
                }
                if let Some(c) = keyboard::pop_char() {
                    break c;
                }
                sched::block_current(sched::BlockKind::Input);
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
            n as i32
        }
        fd::FdKind::File { file, offset, .. } => {
            let (data, flen) = match fd::file_data(file) {
                Some(v) => v,
                None => return -1,
            };
            let remaining = flen.saturating_sub(offset);
            let n = (len as usize).min(remaining).min(256);
            if n == 0 {
                return 0;
            }
            let mut tmp = [0u8; 256];
            unsafe {
                core::ptr::copy_nonoverlapping(data.add(offset), tmp.as_mut_ptr(), n);
            }
            fd::set_offset(pid, fd_idx, offset + n);
            if !copy_to_user(page_dir, buf, &tmp[..n]) {
                return -1;
            }
            n as i32
        }
        fd::FdKind::PipeRead { pipe } => {
            let mut tmp = [0u8; 256];
            let max = (len as usize).min(tmp.len());
            loop {
                if pending_for(pid) != 0 {
                    return EINTR;
                }
                match fd::pipe_read(pipe, &mut tmp[..max]) {
                    fd::PipeReadResult::Data(n) => {
                        if !copy_to_user(page_dir, buf, &tmp[..n]) {
                            return -1;
                        }
                        return n as i32;
                    }
                    fd::PipeReadResult::Empty(writers) => {
                        if !writers {
                            return 0;
                        }
                        sched::block_current(sched::BlockKind::Pipe);
                    }
                    fd::PipeReadResult::Invalid => return -1,
                }
            }
        }
        fd::FdKind::Socket { sock } => user_sock_recv(pid, sock, buf, len, 0),
        _ => -1,
    }
}

fn sys_open(pid: usize, path_ptr: u32, path_len: u32, flags: u32) -> i32 {
    let page_dir = sched::task_page_dir(pid);
    let mut raw = [0u8; MAX_PATH];
    let n = match read_user_path(pid, path_ptr, path_len, &mut raw) {
        Some(n) => n,
        None => return -1,
    };
    let path_str = match core::str::from_utf8(&raw[..n]) {
        Ok(s) => s,
        Err(_) => return -1,
    };
    let mut absbuf = [0u8; 160];
    let abs = match resolve_user_path_str(pid, path_str, &mut absbuf) {
        Some(p) => p,
        None => return -1,
    };
    if !vfs::exists(abs) {
        if flags & fd::O_CREAT == 0 {
            return -1;
        }
        if let Err(_) = vfs::touch(abs) {
            return -1;
        }
    }
    if vfs::is_dir(abs) {
        return -1;
    }
    if flags & fd::O_TRUNC != 0 {
        let _ = vfs::write_file(abs, &[]);
    }
    let data = match vfs::read_file(abs) {
        Some(d) => d,
        None => return -1,
    };
    let file_obj = match fd::create_file_obj(data) {
        Some(o) => o,
        None => return -1,
    };
    let new_fd = match fd::alloc_fd(pid) {
        Some(f) => f,
        None => {
            fd::unref_file(file_obj);
            return -1;
        }
    };
    let writable = flags & (fd::O_WRONLY | fd::O_RDWR) != 0;
    let append = flags & fd::O_APPEND != 0;
    if !fd::install_file(pid, new_fd, file_obj, 0, writable, append, flags) {
        fd::unref_file(file_obj);
        return -1;
    }
    // install_file добавляет ссылку, освобождаем исходную ссылку create_file_obj.
    fd::unref_file(file_obj);
    let _ = page_dir;
    new_fd as i32
}

fn sys_close(pid: usize, fd_num: u32) -> i32 {
    fd::close(pid, fd_num as usize)
}

fn sys_pipe(pid: usize, fds_ptr: u32) -> i32 {
    let page_dir = sched::task_page_dir(pid);
    if !check_user_range(page_dir, fds_ptr, 8, true) {
        return -1;
    }
    let (rfd, wfd) = match fd::pipe_create(pid) {
        Some(v) => v,
        None => return -1,
    };
    let mut buf = [0u8; 8];
    buf[0..4].copy_from_slice(&(rfd as u32).to_le_bytes());
    buf[4..8].copy_from_slice(&(wfd as u32).to_le_bytes());
    if !copy_to_user(page_dir, fds_ptr, &buf) {
        fd::close(pid, rfd);
        fd::close(pid, wfd);
        return -1;
    }
    0
}

fn sys_dup(pid: usize, old: u32) -> i32 {
    fd::dup(pid, old as usize, 0)
}

fn sys_dup2(pid: usize, old: u32, new: u32) -> i32 {
    fd::dup2(pid, old as usize, new as usize)
}

fn sys_fcntl(pid: usize, fd_num: u32, cmd: u32, arg: u32) -> i32 {
    fd::fcntl(pid, fd_num as usize, cmd, arg)
}

fn sys_brk(pid: usize, addr: u32) -> i32 {
    let base = unsafe { (*core::ptr::addr_of!(BRK_BASE))[pid] };
    let cur = unsafe { (*core::ptr::addr_of!(BRK_CUR))[pid] };
    if addr == 0 {
        return cur as i32;
    }
    if addr < base || addr >= USER_STACK_TOP - 64 * PAGE_SIZE {
        return cur as i32;
    }
    let page_dir = sched::task_page_dir(pid);
    let old_end = (cur + 0xFFF) & !0xFFF;
    let new_end = (addr + 0xFFF) & !0xFFF;
    if new_end > old_end {
        let mut page = old_end;
        while page < new_end {
            // brk растёт лениво: физические страницы выделяются по первому обращению.
            if map_user_page_lazy(page_dir, page, PTE_USER | PTE_WRITABLE).is_none() {
                // Откатываем уже созданные demand-заготовки.
                let mut undo = old_end;
                while undo < page {
                    unmap_user_page(page_dir, undo);
                    undo += PAGE_SIZE;
                }
                return cur as i32;
            }
            page += PAGE_SIZE;
        }
    } else if new_end < old_end {
        let mut page = new_end;
        while page < old_end {
            unmap_user_page(page_dir, page);
            page += PAGE_SIZE;
        }
    }
    unsafe {
        (*core::ptr::addr_of_mut!(BRK_CUR))[pid] = addr;
    }
    addr as i32
}

fn sys_mmap(pid: usize, args_ptr: u32) -> i32 {
    let page_dir_chk = sched::task_page_dir(pid);
    if !check_user_range(page_dir_chk, args_ptr, 16, false) {
        return -1;
    }
    let mut raw = [0u8; 16];
    if !copy_from_user(page_dir_chk, args_ptr, &mut raw) {
        return -1;
    }
    let addr_hint = u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]);
    let len = u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]);
    let prot = u32::from_le_bytes([raw[8], raw[9], raw[10], raw[11]]);
    let flags = u32::from_le_bytes([raw[12], raw[13], raw[14], raw[15]]);
    let _ = flags;
    if len == 0 || prot & !PROT_VALID_MASK != 0 {
        return -1;
    }
    let plen = match len.checked_add(0xFFF) {
        Some(v) => v & !0xFFF,
        None => return -1,
    };
    let page_dir = sched::task_page_dir(pid);
    let mmaps = unsafe { &mut (*core::ptr::addr_of_mut!(MMAPS))[pid] };
    let slot = match mmaps.iter().position(|m| !m.used) {
        Some(s) => s,
        None => return -1,
    };
    let mut addr = unsafe { (*core::ptr::addr_of!(MMAP_NEXT))[pid] };
    if addr_hint >= MMAP_BASE
        && addr_hint < MMAP_LIMIT
        && addr_hint & 0xFFF == 0
        && addr_hint >= addr
    {
        let mut free = true;
        let mut p = addr_hint;
        while p < addr_hint + plen {
            if is_page_mapped(page_dir, p) {
                free = false;
                break;
            }
            p += PAGE_SIZE;
        }
        if free {
            addr = addr_hint;
        }
    }
    if addr.checked_add(plen).map(|e| e > MMAP_LIMIT).unwrap_or(true) {
        return -1;
    }
    let mut page = addr;
    while page < addr + plen {
        if is_page_mapped(page_dir, page) {
            return -1;
        }
        page += PAGE_SIZE;
    }
    let pte_flags = prot_to_flags(prot);
    page = addr;
    while page < addr + plen {
        // mmap тоже ленивый: создаём demand-zero заготовки с правами из prot.
        if map_user_page_lazy(page_dir, page, pte_flags).is_none() {
            let mut undo = addr;
            while undo < page {
                unmap_user_page(page_dir, undo);
                undo += PAGE_SIZE;
            }
            return -1;
        }
        page += PAGE_SIZE;
    }
    mmaps[slot] = MmapRegion {
        used: true,
        addr,
        len: plen,
    };
    unsafe {
        let next = &mut *core::ptr::addr_of_mut!(MMAP_NEXT);
        if addr + plen > next[pid] {
            next[pid] = addr + plen;
        }
    }
    addr as i32
}

fn sys_munmap(pid: usize, addr: u32, len: u32) -> i32 {
    if len == 0 {
        return -1;
    }
    let plen = (len + 0xFFF) & !0xFFF;
    let page_dir = sched::task_page_dir(pid);
    let mmaps = unsafe { &mut (*core::ptr::addr_of_mut!(MMAPS))[pid] };
    for m in mmaps.iter_mut() {
        if m.used && m.addr == addr {
            let mut page = addr;
            while page < addr + plen.min(m.len) {
                unmap_user_page(page_dir, page);
                page += PAGE_SIZE;
            }
            m.used = false;
            return 0;
        }
    }
    -1
}

/// Права mmap/mprotect -> биты PTE (без present). PROT_NONE оставляет страницу
/// present, но supervisor-only, чтобы любое обращение ring 3 давало #PF.
fn prot_to_flags(prot: u32) -> u32 {
    if prot == 0 {
        return 0;
    }
    let mut f = PTE_USER;
    if prot & PROT_WRITE != 0 {
        f |= PTE_WRITABLE;
    }
    f
}

/// mprotect(addr, len, prot): меняет права страниц (PROT_NONE/READ/WRITE/EXEC).
/// При выдаче PROT_WRITE расшаренные CoW-страницы копируются приватно.
fn sys_mprotect(pid: usize, addr: u32, len: u32, prot: u32) -> i32 {
    if prot & !PROT_VALID_MASK != 0 {
        return -1;
    }
    if len == 0 {
        return 0;
    }
    if addr & 0xFFF != 0 {
        return -1;
    }
    let plen = match len.checked_add(0xFFF) {
        Some(v) => v & !0xFFF,
        None => return -1,
    };
    let end = match addr.checked_add(plen) {
        Some(e) => e,
        None => return -1,
    };
    if addr < USER_BASE || end > USER_LIMIT {
        return -1;
    }
    let page_dir = sched::task_page_dir(pid);
    if page_dir == 0 {
        return -1;
    }
    // Сначала проверяем, что весь диапазон отображён (present или demand).
    let mut page = addr;
    while page < end {
        if !is_page_mapped(page_dir, page) {
            return -1;
        }
        page = page.wrapping_add(PAGE_SIZE);
    }
    let new_flags = prot_to_flags(prot);
    page = addr;
    while page < end {
        let ptr = match pte_ptr_user(page_dir, page) {
            Some(p) => p,
            None => return -1,
        };
        let pte = unsafe { *ptr };
        if pte & PTE_PRESENT == 0 {
            if pte & PTE_DEMAND == 0 {
                return -1;
            }
            // Demand-zero заготовка: физической страницы ещё нет, меняем только права.
            unsafe {
                *ptr = (pte & !(PTE_WRITABLE | PTE_USER | PTE_COW)) | new_flags | PTE_DEMAND;
            }
        } else if new_flags & PTE_WRITABLE != 0 {
            if !mprotect_make_writable(ptr, pte, page) {
                return -1;
            }
        } else {
            // Снимаем запись/COW и при необходимости user-бит (PROT_NONE);
            // страница может остаться расшаренной read-only, счётчик ссылок
            // защитит её от освобождения.
            let npte =
                (pte & !(PTE_WRITABLE | PTE_COW | PTE_USER)) | (new_flags & PTE_USER);
            unsafe {
                *ptr = npte;
                core::arch::asm!("invlpg [{}]", in(reg) page, options(nostack, preserves_flags));
            }
        }
        page = page.wrapping_add(PAGE_SIZE);
    }
    0
}

fn write_user_u32(page_dir: u32, ptr: u32, value: u32) -> bool {
    copy_to_user(page_dir, ptr, &value.to_le_bytes())
}

fn sys_stat(pid: usize, path_ptr: u32, path_len: u32, stat_ptr: u32) -> i32 {
    let page_dir = sched::task_page_dir(pid);
    if !check_user_range(page_dir, stat_ptr, 64, true) {
        return -1;
    }
    let mut raw = [0u8; MAX_PATH];
    let n = match read_user_path(pid, path_ptr, path_len, &mut raw) {
        Some(n) => n,
        None => return -1,
    };
    let path_str = match core::str::from_utf8(&raw[..n]) {
        Ok(s) => s,
        Err(_) => return -1,
    };
    let mut absbuf = [0u8; 160];
    let abs = match resolve_user_path_str(pid, path_str, &mut absbuf) {
        Some(p) => p,
        None => return -1,
    };
    if !vfs::exists(abs) {
        return -1;
    }
    let is_dir = vfs::is_dir(abs);
    let size = vfs::size(abs).unwrap_or(0) as u32;
    let now = unix_time();
    let mut st = [0u32; 16];
    st[0] = 1; // dev
    st[1] = 1; // ino
    st[2] = if is_dir { 0x41ED } else { 0x81A4 };
    st[3] = 1; // nlink
    st[4] = 0; // uid
    st[5] = 0; // gid
    st[6] = 0; // rdev
    st[8] = size;
    st[9] = 512; // blksize
    st[10] = (size + 511) / 512;
    st[11] = now;
    st[12] = now;
    st[13] = now;
    let mut bytes = [0u8; 64];
    for i in 0..16 {
        bytes[i * 4..i * 4 + 4].copy_from_slice(&st[i].to_le_bytes());
    }
    if !copy_to_user(page_dir, stat_ptr, &bytes) {
        return -1;
    }
    0
}

fn sys_lseek(pid: usize, fd_num: u32, off: i32, whence: u32) -> i32 {
    let entry = match fd::get(pid, fd_num as usize) {
        Some(e) => e,
        None => return -1,
    };
    match entry.kind {
        fd::FdKind::File { file, offset, .. } => {
            let (_, len) = match fd::file_data(file) {
                Some(v) => v,
                None => return -1,
            };
            let base = match whence {
                0 => 0i64,
                1 => offset as i64,
                2 => len as i64,
                _ => return -1,
            };
            let new_off = base + off as i64;
            if new_off < 0 || new_off > len as i64 {
                return -1;
            }
            fd::set_offset(pid, fd_num as usize, new_off as usize);
            new_off as i32
        }
        _ => -1,
    }
}

fn sys_unlink(pid: usize, path_ptr: u32, path_len: u32) -> i32 {
    let mut raw = [0u8; MAX_PATH];
    let n = match read_user_path(pid, path_ptr, path_len, &mut raw) {
        Some(n) => n,
        None => return -1,
    };
    let path_str = match core::str::from_utf8(&raw[..n]) {
        Ok(s) => s,
        Err(_) => return -1,
    };
    let mut absbuf = [0u8; 160];
    let abs = match resolve_user_path_str(pid, path_str, &mut absbuf) {
        Some(p) => p,
        None => return -1,
    };
    if vfs::is_dir(abs) {
        return -1;
    }
    match vfs::remove_file(abs) {
        Ok(()) => 0,
        Err(_) => -1,
    }
}

fn sys_chdir(pid: usize, path_ptr: u32, path_len: u32) -> i32 {
    let mut raw = [0u8; MAX_PATH];
    let n = match read_user_path(pid, path_ptr, path_len, &mut raw) {
        Some(n) => n,
        None => return -1,
    };
    let path_str = match core::str::from_utf8(&raw[..n]) {
        Ok(s) => s,
        Err(_) => return -1,
    };
    let mut absbuf = [0u8; 160];
    let abs = match resolve_user_path_str(pid, path_str, &mut absbuf) {
        Some(p) => p,
        None => return -1,
    };
    if !vfs::is_dir(abs) {
        return -1;
    }
    let abs_owned = abs;
    set_cwd(pid, abs_owned);
    0
}

fn sys_getcwd(pid: usize, buf_ptr: u32, len: u32) -> i32 {
    let page_dir = sched::task_page_dir(pid);
    let cwd = cwd_of(pid);
    let need = cwd.len() + 1;
    if need > len as usize || !check_user_range(page_dir, buf_ptr, need as u32, true) {
        return -1;
    }
    let mut tmp = [0u8; MAX_CWD + 1];
    tmp[..cwd.len()].copy_from_slice(cwd.as_bytes());
    tmp[cwd.len()] = 0;
    if !copy_to_user(page_dir, buf_ptr, &tmp[..need]) {
        return -1;
    }
    cwd.len() as i32
}

fn sys_time(pid: usize, ptr: u32) -> i32 {
    let now = unix_time();
    if ptr != 0 {
        let page_dir = sched::task_page_dir(pid);
        if !write_user_u32(page_dir, ptr, now) {
            return -1;
        }
    }
    now as i32
}

fn sys_setpgid(pid: usize, target: i32, pgid: i32) -> i32 {
    let t = if target == 0 { pid } else { target as usize };
    if t >= sched::MAX_TASKS || !sched::task_is_user(t) || sched::task_is_zombie(t) {
        return -1;
    }
    if t != pid && sched::task_parent(t) != pid {
        return -1;
    }
    let g = if pgid == 0 { t } else { pgid as usize };
    if g >= sched::MAX_TASKS && g != 0 {
        return -1;
    }
    sched::set_pgid(t, g);
    0
}

fn sys_sleep(pid: usize, ms: u32) -> i32 {
    let ms = ms.min(60_000);
    let need = (ms + 9) / 10;
    if need == 0 {
        return 0;
    }
    let start = pit::ticks();
    loop {
        if pending_for(pid) != 0 {
            return EINTR;
        }
        let elapsed = pit::ticks().wrapping_sub(start);
        if elapsed >= need {
            return 0;
        }
        sched::sleep_ticks(need - elapsed);
    }
}

#[derive(Clone, Copy)]
struct ShebangInfo {
    interp: [u8; 128],
    interp_len: usize,
    arg: [u8; 128],
    arg_len: usize,
}

fn parse_shebang(data: &[u8]) -> Option<ShebangInfo> {
    if data.len() < 2 || data[0] != b'#' || data[1] != b'!' {
        return None;
    }
    let mut end = data.len();
    for i in 2..data.len() {
        if data[i] == b'\n' {
            end = i;
            break;
        }
    }
    let line = &data[2..end];
    let mut i = 0usize;
    while i < line.len() && (line[i] == b' ' || line[i] == b'\t') {
        i += 1;
    }
    let start = i;
    while i < line.len() && line[i] != b' ' && line[i] != b'\t' && line[i] != b'\r' {
        i += 1;
    }
    if i == start || i - start > 128 {
        return None;
    }
    let mut info = ShebangInfo {
        interp: [0; 128],
        interp_len: i - start,
        arg: [0; 128],
        arg_len: 0,
    };
    info.interp[..info.interp_len].copy_from_slice(&line[start..i]);
    while i < line.len() && (line[i] == b' ' || line[i] == b'\t') {
        i += 1;
    }
    let arg_start = i;
    let mut arg_end = line.len();
    while arg_end > arg_start && (line[arg_end - 1] == b'\r' || line[arg_end - 1] == b' ') {
        arg_end -= 1;
    }
    if arg_end > arg_start {
        let alen = (arg_end - arg_start).min(128);
        info.arg[..alen].copy_from_slice(&line[arg_start..arg_start + alen]);
        info.arg_len = alen;
    }
    Some(info)
}

fn env_path(pid: usize) -> &'static str {
    let envs = unsafe { &*core::ptr::addr_of!(ENV_STORE) };
    for i in 0..envs.count {
        let s = envs.get(i);
        if let Some(rest) = s.strip_prefix("PATH=") {
            if !rest.is_empty() {
                return rest;
            }
        }
    }
    let _ = pid;
    state::get("PATH").unwrap_or("/bin:/")
}

/// Ищет исполняемый файл по имени в PATH (или разрешает путь относительно cwd).
fn resolve_exec_path(pid: usize, path_str: &str, out: &mut [u8; 160]) -> Option<usize> {
    if path_str.contains('/') {
        return resolve_user_path(pid, path_str, out);
    }
    let path_env = env_path(pid);
    let mut cand = [0u8; 160];
    for dir in path_env.split(':') {
        let d = if dir.is_empty() { "/" } else { dir };
        let dtrim = d.trim_end_matches('/');
        let total = dtrim.len() + 1 + path_str.len();
        if total >= cand.len() {
            continue;
        }
        let mut pos = 0usize;
        if dtrim.is_empty() {
            // корень
            cand[0] = b'/';
            pos = 1;
        } else {
            cand[..dtrim.len()].copy_from_slice(dtrim.as_bytes());
            pos = dtrim.len();
            cand[pos] = b'/';
            pos += 1;
        }
        cand[pos..pos + path_str.len()].copy_from_slice(path_str.as_bytes());
        pos += path_str.len();
        let s = unsafe { core::str::from_utf8_unchecked(&cand[..pos]) };
        if vfs::is_file(s) {
            out[..pos].copy_from_slice(&cand[..pos]);
            return Some(pos);
        }
    }
    // Запасной вариант: /bin/<name>.
    let prefix = "/bin/";
    let total = prefix.len() + path_str.len();
    if total < out.len() {
        out[..prefix.len()].copy_from_slice(prefix.as_bytes());
        out[prefix.len()..total].copy_from_slice(path_str.as_bytes());
        let s = unsafe { core::str::from_utf8_unchecked(&out[..total]) };
        if vfs::is_file(s) {
            return Some(total);
        }
    }
    None
}

/// Перестраивает argv для shebang-скрипта: [interp, opt_arg?, script_path, orig_args[1..]].
fn apply_shebang_args(
    full_path: &str,
    info: &ShebangInfo,
) -> Option<()> {
    unsafe {
        let args_ptr = core::ptr::addr_of_mut!(ARG_STORE);
        let orig = *args_ptr;
        let mut new_args = EMPTY_STORE;
        let interp_str = core::str::from_utf8(&info.interp[..info.interp_len]).ok()?;
        if !new_args.push_str(interp_str) {
            return None;
        }
        if info.arg_len > 0 {
            let opt = core::str::from_utf8(&info.arg[..info.arg_len]).ok()?;
            if !new_args.push_str(opt) {
                return None;
            }
        }
        if !new_args.push_str(full_path) {
            return None;
        }
        for i in 1..orig.count {
            if !new_args.push_str(orig.get(i)) {
                return None;
            }
        }
        *args_ptr = new_args;
    }
    Some(())
}

fn sys_fork(pid: usize, frame: *mut TrapFrame) -> i32 {
    let parent_dir = sched::task_page_dir(pid);
    if parent_dir == 0 {
        return -1;
    }
    let child_dir = match clone_user_space_cow(parent_dir) {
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
    // Только после успешного создания ребёнка переводим страницы родителя в COW.
    mark_parent_cow(parent_dir);
    // Сбрасываем TLB родителя: его записываемые страницы стали read-only.
    memory::switch_page_dir(parent_dir);
    fd::clone_task(child_pid, pid);
    copy_proc_state(child_pid, pid);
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
    if !parse_user_args(old_dir, argv_ptr, envp_ptr, path_str) {
        return -1;
    }
    let mut full_buf = [0u8; 160];
    let full_len = match resolve_exec_path(pid, path_str, &mut full_buf) {
        Some(l) => l,
        None => return -1,
    };
    let full_path = unsafe { core::str::from_utf8_unchecked(&full_buf[..full_len]) };
    let data = match vfs::read_file(full_path) {
        Some(d) => d,
        None => return -1,
    };
    let mut image: &[u8] = data;
    let mut exec_path_len = full_len;
    let mut exec_path_buf = full_buf;
    if let Some(info) = parse_shebang(data) {
        let interp_str = match core::str::from_utf8(&info.interp[..info.interp_len]) {
            Ok(s) => s,
            Err(_) => return -1,
        };
        if apply_shebang_args(full_path, &info).is_none() {
            return -1;
        }
        let mut interp_buf = [0u8; 160];
        let interp_len = match resolve_user_path(pid, interp_str, &mut interp_buf) {
            Some(l) => l,
            None => return -1,
        };
        let interp_path = unsafe { core::str::from_utf8_unchecked(&interp_buf[..interp_len]) };
        let interp_data = match vfs::read_file(interp_path) {
            Some(d) => d,
            None => return -1,
        };
        image = interp_data;
        exec_path_buf[..interp_len].copy_from_slice(&interp_buf[..interp_len]);
        exec_path_len = interp_len;
    }
    let img = match load_elf(image) {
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
    let exec_path = unsafe { core::str::from_utf8_unchecked(&exec_path_buf[..exec_path_len]) };
    // Переключаем адресное пространство и освобождаем старое.
    memory::switch_page_dir(img.page_dir);
    free_user_space(old_dir);
    sched::set_page_dir(pid, img.page_dir);
    sched::set_task_name(pid, program_name(exec_path));
    clear_signal_state(pid);
    fd::close_cloexec(pid);
    reset_heap_state(pid, img.end_addr);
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

fn child_matches(pid: usize, t: usize, target: i32) -> bool {
    if !sched::task_is_user(t) || sched::task_reaped(t) || sched::task_parent(t) != pid {
        return false;
    }
    match target {
        t if t > 0 => t == target,
        -1 => true,
        0 => sched::task_pgid(t) == sched::task_pgid(pid),
        neg => sched::task_pgid(t) == (-neg) as usize,
    }
}

fn sys_waitpid(pid: usize, target: i32, status_ptr: u32, options: u32) -> i32 {
    let page_dir = sched::task_page_dir(pid);
    if status_ptr != 0 && !check_user_range(page_dir, status_ptr, 4, true) {
        return -1;
    }
    let nohang = options & WNOHANG != 0;
    let wuntraced = options & WUNTRACED != 0;
    let _ = WCONTINUED;
    loop {
        let mut any_child = false;
        let mut found: Option<(usize, u32, bool)> = None;
        for t in 3..sched::MAX_TASKS {
            if !child_matches(pid, t, target) {
                continue;
            }
            any_child = true;
            if sched::task_is_zombie(t) {
                found = Some((t, sched::task_exit_status(t), true));
                break;
            }
            if wuntraced && sched::task_is_job_stopped(t) && sched::take_stop_report(t) {
                found = Some((t, sched::encode_stop(sched::task_stop_sig(t)), false));
                break;
            }
        }
        if let Some((t, status, is_dead)) = found {
            if is_dead {
                sched::mark_reaped(t);
            }
            if status_ptr != 0 {
                let bytes = status.to_le_bytes();
                if !copy_to_user(page_dir, status_ptr, &bytes) {
                    return -1;
                }
            }
            return t as i32;
        }
        if !any_child {
            return -1;
        }
        if nohang {
            return 0;
        }
        if pending_for(pid) != 0 {
            return EINTR;
        }
        sched::block_current(sched::BlockKind::Child);
    }
}

fn sys_kill(target: i32, sig: u32) -> i32 {
    let pid = sched::current_pid();
    if sig != 0 && !valid_sig(sig) {
        return -1;
    }
    if target < 0 {
        let pgid = (-target) as usize;
        if sig == 0 {
            for t in 3..sched::MAX_TASKS {
                if sched::task_is_user(t) && !sched::task_is_zombie(t) && sched::task_pgid(t) == pgid {
                    return 0;
                }
            }
            return -1;
        }
        if send_signal_group(pgid, sig) > 0 {
            0
        } else {
            -1
        }
    } else if target == 0 {
        let pgid = sched::task_pgid(pid);
        if sig == 0 {
            return 0;
        }
        if send_signal_group(pgid, sig) > 0 {
            0
        } else {
            -1
        }
    } else {
        let t = target as usize;
        if sig == 0 {
            return if sched::task_is_user(t) && !sched::task_is_zombie(t) {
                0
            } else {
                -1
            };
        }
        match send_signal(t, sig) {
            Ok(()) => 0,
            Err(_) => -1,
        }
    }
}

// --- сокеты: socket/bind/listen/accept/connect/send/recv/sendto/recvfrom ---

/// Читает sockaddr_in (16 байт): family LE, port BE, адрес 4 байта.
fn read_sockaddr(pid: usize, ptr: u32, len: u32, allow_zero_port: bool) -> Option<socket::Addr> {
    if len < 16 {
        return None;
    }
    let page_dir = sched::task_page_dir(pid);
    if !check_user_range(page_dir, ptr, 16, false) {
        return None;
    }
    let mut buf = [0u8; 16];
    if !copy_from_user(page_dir, ptr, &mut buf) {
        return None;
    }
    let family = u16::from_le_bytes([buf[0], buf[1]]);
    if family != socket::AF_INET {
        return None;
    }
    let port = u16::from_be_bytes([buf[2], buf[3]]);
    if !allow_zero_port && port == 0 {
        return None;
    }
    Some(socket::Addr {
        ip: [buf[4], buf[5], buf[6], buf[7]],
        port,
    })
}

fn write_sockaddr_user(pid: usize, ptr: u32, ip: [u8; 4], port: u16) -> bool {
    let page_dir = sched::task_page_dir(pid);
    if !check_user_range(page_dir, ptr, 16, true) {
        return false;
    }
    let mut buf = [0u8; 16];
    buf[0..2].copy_from_slice(&socket::AF_INET.to_le_bytes());
    buf[2..4].copy_from_slice(&port.to_be_bytes());
    buf[4..8].copy_from_slice(&ip);
    copy_to_user(page_dir, ptr, &buf)
}

fn socket_of_fd(pid: usize, fd_num: u32) -> Option<usize> {
    let e = fd::get(pid, fd_num as usize)?;
    match e.kind {
        fd::FdKind::Socket { sock } => Some(sock),
        _ => None,
    }
}

fn user_sock_send(pid: usize, sock: usize, buf: u32, len: u32) -> i32 {
    if len == 0 {
        return 0;
    }
    let page_dir = sched::task_page_dir(pid);
    if !check_user_range(page_dir, buf, len, false) {
        return -1;
    }
    match socket::kind_of(sock) {
        Some(socket::SockKind::Tcp) => {
            let mut tmp = [0u8; 1400];
            let mut off = 0u32;
            while off < len {
                if pending_for(pid) != 0 {
                    return if off > 0 { off as i32 } else { EINTR };
                }
                let chunk = ((len - off) as usize).min(tmp.len());
                if !copy_from_user(page_dir, buf + off, &mut tmp[..chunk]) {
                    return -1;
                }
                if socket::send_begin(sock, &tmp[..chunk]).is_err() {
                    return if off > 0 { off as i32 } else { -1 };
                }
                loop {
                    crate::net::poll();
                    if pending_for(pid) != 0 {
                        return if off > 0 { off as i32 } else { EINTR };
                    }
                    match socket::send_progress(sock) {
                        socket::SendProgress::Done => break,
                        socket::SendProgress::Pending => sched::sleep_ticks(1),
                        socket::SendProgress::Reset | socket::SendProgress::Timeout => {
                            return if off > 0 { off as i32 } else { -1 };
                        }
                    }
                }
                off += chunk as u32;
            }
            off as i32
        }
        Some(socket::SockKind::Udp) => {
            if len > 1472 {
                return -1;
            }
            let mut tmp = [0u8; 1472];
            if !copy_from_user(page_dir, buf, &mut tmp[..len as usize]) {
                return -1;
            }
            socket::udp_send_connected(sock, &tmp[..len as usize])
        }
        _ => -1,
    }
}

fn user_sock_recv(pid: usize, sock: usize, buf: u32, len: u32, addr_ptr: u32) -> i32 {
    if len == 0 {
        return 0;
    }
    let page_dir = sched::task_page_dir(pid);
    if !check_user_range(page_dir, buf, len, true) {
        return -1;
    }
    if addr_ptr != 0 && !check_user_range(page_dir, addr_ptr, 16, true) {
        return -1;
    }
    match socket::kind_of(sock) {
        Some(socket::SockKind::Tcp) => {
            let mut tmp = [0u8; 256];
            let max = (len as usize).min(tmp.len());
            loop {
                crate::net::poll();
                if pending_for(pid) != 0 {
                    return EINTR;
                }
                match socket::recv_try(sock, &mut tmp[..max]) {
                    socket::RecvResult::Data(n) => {
                        if !copy_to_user(page_dir, buf, &tmp[..n]) {
                            return -1;
                        }
                        if addr_ptr != 0 {
                            if let Some((ip, port)) = socket::peer_addr(sock) {
                                if !write_sockaddr_user(pid, addr_ptr, ip, port) {
                                    return -1;
                                }
                            }
                        }
                        return n as i32;
                    }
                    socket::RecvResult::Eof => return 0,
                    socket::RecvResult::Pending => sched::sleep_ticks(1),
                    socket::RecvResult::Error => return -1,
                }
            }
        }
        Some(socket::SockKind::Udp) => {
            let mut tmp = [0u8; 1024];
            let max = (len as usize).min(tmp.len());
            loop {
                crate::net::poll();
                if pending_for(pid) != 0 {
                    return EINTR;
                }
                match socket::udp_recv_try(sock, &mut tmp[..max]) {
                    socket::DgramResult::Data(n, ip, port) => {
                        if !copy_to_user(page_dir, buf, &tmp[..n]) {
                            return -1;
                        }
                        if addr_ptr != 0 && !write_sockaddr_user(pid, addr_ptr, ip, port) {
                            return -1;
                        }
                        return n as i32;
                    }
                    socket::DgramResult::Pending => sched::sleep_ticks(1),
                    socket::DgramResult::Error => return -1,
                }
            }
        }
        _ => -1,
    }
}

fn sys_socket(pid: usize, domain: u32, ty: u32, protocol: u32) -> i32 {
    if domain != socket::AF_INET as u32 {
        return -1;
    }
    if protocol != 0 {
        let ok = (ty == socket::SOCK_STREAM && protocol == 6)
            || (ty == socket::SOCK_DGRAM && protocol == 17);
        if !ok {
            return -1;
        }
    }
    let sock = match socket::create(ty) {
        Some(s) => s,
        None => return -1,
    };
    let new_fd = match fd::alloc_fd(pid) {
        Some(f) => f,
        None => {
            socket::unref(sock);
            return -1;
        }
    };
    if !fd::install_socket(pid, new_fd, sock) {
        socket::unref(sock);
        return -1;
    }
    new_fd as i32
}

fn sys_bind(pid: usize, fd_num: u32, addr_ptr: u32, addr_len: u32) -> i32 {
    let sock = match socket_of_fd(pid, fd_num) {
        Some(s) => s,
        None => return -1,
    };
    let addr = match read_sockaddr(pid, addr_ptr, addr_len, true) {
        Some(a) => a,
        None => return -1,
    };
    match socket::kind_of(sock) {
        Some(socket::SockKind::Udp) => socket::udp_bind(sock, addr),
        Some(socket::SockKind::Tcp) => socket::bind(sock, addr),
        _ => -1,
    }
}

fn sys_listen(pid: usize, fd_num: u32, backlog: u32) -> i32 {
    let sock = match socket_of_fd(pid, fd_num) {
        Some(s) => s,
        None => return -1,
    };
    socket::listen(sock, backlog as i32)
}

fn sys_accept(pid: usize, fd_num: u32, addr_ptr: u32, addrlen_ptr: u32) -> i32 {
    let sock = match socket_of_fd(pid, fd_num) {
        Some(s) => s,
        None => return -1,
    };
    let page_dir = sched::task_page_dir(pid);
    if addr_ptr != 0 && !check_user_range(page_dir, addr_ptr, 16, true) {
        return -1;
    }
    if addrlen_ptr != 0 && !check_user_range(page_dir, addrlen_ptr, 4, true) {
        return -1;
    }
    loop {
        match socket::accept_try(sock) {
            socket::AcceptResult::Accepted(child) => {
                let new_fd = match fd::alloc_fd(pid) {
                    Some(f) => f,
                    None => {
                        socket::unref(child);
                        return -1;
                    }
                };
                if !fd::install_socket(pid, new_fd, child) {
                    socket::unref(child);
                    return -1;
                }
                if addr_ptr != 0 {
                    if let Some((ip, port)) = socket::peer_addr(child) {
                        if !write_sockaddr_user(pid, addr_ptr, ip, port) {
                            fd::close(pid, new_fd);
                            return -1;
                        }
                    }
                }
                if addrlen_ptr != 0 {
                    if !write_user_u32(page_dir, addrlen_ptr, 16) {
                        fd::close(pid, new_fd);
                        return -1;
                    }
                }
                return new_fd as i32;
            }
            socket::AcceptResult::Pending => {
                crate::net::poll();
                if pending_for(pid) != 0 {
                    return EINTR;
                }
                sched::sleep_ticks(1);
            }
            socket::AcceptResult::Error => return -1,
        }
    }
}

fn sys_connect(pid: usize, fd_num: u32, addr_ptr: u32, addr_len: u32) -> i32 {
    let sock = match socket_of_fd(pid, fd_num) {
        Some(s) => s,
        None => return -1,
    };
    let addr = match read_sockaddr(pid, addr_ptr, addr_len, false) {
        Some(a) => a,
        None => return -1,
    };
    match socket::kind_of(sock) {
        Some(socket::SockKind::Udp) => socket::udp_connect(sock, addr),
        Some(socket::SockKind::Tcp) => {
            if socket::start_connect(sock, addr.ip, addr.port, 3000).is_err() {
                return -1;
            }
            loop {
                crate::net::poll();
                if pending_for(pid) != 0 {
                    return EINTR;
                }
                match socket::connect_progress(sock) {
                    socket::ConnectResult::Done => return 0,
                    socket::ConnectResult::Pending => sched::sleep_ticks(1),
                    socket::ConnectResult::Refused | socket::ConnectResult::Timeout => return -1,
                }
            }
        }
        _ => -1,
    }
}

fn sys_send(pid: usize, fd_num: u32, buf: u32, len: u32) -> i32 {
    let sock = match socket_of_fd(pid, fd_num) {
        Some(s) => s,
        None => return -1,
    };
    user_sock_send(pid, sock, buf, len)
}

fn sys_recv(pid: usize, fd_num: u32, buf: u32, len: u32) -> i32 {
    let sock = match socket_of_fd(pid, fd_num) {
        Some(s) => s,
        None => return -1,
    };
    user_sock_recv(pid, sock, buf, len, 0)
}

fn read_addr_io_args(pid: usize, ptr: u32) -> Option<(u32, u32, u32, u32)> {
    let page_dir = sched::task_page_dir(pid);
    if !check_user_range(page_dir, ptr, 16, false) {
        return None;
    }
    let mut raw = [0u8; 16];
    if !copy_from_user(page_dir, ptr, &mut raw) {
        return None;
    }
    Some((
        u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]),
        u32::from_le_bytes([raw[4], raw[5], raw[6], raw[7]]),
        u32::from_le_bytes([raw[8], raw[9], raw[10], raw[11]]),
        u32::from_le_bytes([raw[12], raw[13], raw[14], raw[15]]),
    ))
}

fn sys_sendto(pid: usize, args_ptr: u32) -> i32 {
    let (fd_num, buf, len, addr_ptr) = match read_addr_io_args(pid, args_ptr) {
        Some(v) => v,
        None => return -1,
    };
    let sock = match socket_of_fd(pid, fd_num) {
        Some(s) => s,
        None => return -1,
    };
    match socket::kind_of(sock) {
        Some(socket::SockKind::Udp) => {
            if addr_ptr == 0 {
                return user_sock_send(pid, sock, buf, len);
            }
            let addr = match read_sockaddr(pid, addr_ptr, 16, false) {
                Some(a) => a,
                None => return -1,
            };
            if len > 1472 {
                return -1;
            }
            let page_dir = sched::task_page_dir(pid);
            if len > 0 && !check_user_range(page_dir, buf, len, false) {
                return -1;
            }
            let mut tmp = [0u8; 1472];
            if len > 0 && !copy_from_user(page_dir, buf, &mut tmp[..len as usize]) {
                return -1;
            }
            socket::udp_send(sock, addr.ip, addr.port, &tmp[..len as usize])
        }
        Some(socket::SockKind::Tcp) => user_sock_send(pid, sock, buf, len),
        _ => -1,
    }
}

fn sys_recvfrom(pid: usize, args_ptr: u32) -> i32 {
    let (fd_num, buf, len, addr_ptr) = match read_addr_io_args(pid, args_ptr) {
        Some(v) => v,
        None => return -1,
    };
    let sock = match socket_of_fd(pid, fd_num) {
        Some(s) => s,
        None => return -1,
    };
    user_sock_recv(pid, sock, buf, len, addr_ptr)
}

fn sys_shutdown(pid: usize, fd_num: u32, how: u32) -> i32 {
    let sock = match socket_of_fd(pid, fd_num) {
        Some(s) => s,
        None => return -1,
    };
    socket::shutdown(sock, how)
}

/// Обработчик int 0x80: аргументы в ebx/ecx/edx/esi, результат в eax.
pub fn syscall_dispatch(frame: *mut TrapFrame) {
    let (num, a1, a2, a3, a4) = unsafe {
        let f = &*frame;
        (f.eax, f.ebx, f.ecx, f.edx, f.esi)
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
        SYS_OPEN => sys_open(pid, a1, a2, a3),
        SYS_CLOSE => sys_close(pid, a1),
        SYS_FORK => sys_fork(pid, frame),
        SYS_EXEC => sys_exec(pid, frame, a1),
        SYS_WAITPID => sys_waitpid(pid, a1 as i32, a2, a3),
        SYS_KILL => sys_kill(a1 as i32, a2),
        SYS_SIGNAL => sys_signal(pid, a1, a2, a3),
        SYS_PIPE => sys_pipe(pid, a1),
        SYS_DUP => sys_dup(pid, a1),
        SYS_DUP2 => sys_dup2(pid, a1, a2),
        SYS_FCNTL => sys_fcntl(pid, a1, a2, a3),
        SYS_BRK => sys_brk(pid, a1),
        SYS_MMAP => sys_mmap(pid, a1),
        SYS_MUNMAP => sys_munmap(pid, a1, a2),
        SYS_STAT => sys_stat(pid, a1, a2, a3),
        SYS_LSEEK => sys_lseek(pid, a1, a2 as i32, a3),
        SYS_UNLINK => sys_unlink(pid, a1, a2),
        SYS_CHDIR => sys_chdir(pid, a1, a2),
        SYS_GETCWD => sys_getcwd(pid, a1, a2),
        SYS_TIME => sys_time(pid, a1),
        SYS_GETPPID => sched::task_parent(pid) as i32,
        SYS_SIGACTION => sys_sigaction(pid, a1, a2, a3),
        SYS_SIGPROCMASK => sys_sigprocmask(pid, a1, a2, a3),
        SYS_SETPGID => sys_setpgid(pid, a1 as i32, a2 as i32),
        SYS_GETPGID => {
            let t = if a1 == 0 { pid } else { a1 as usize };
            if t < sched::MAX_TASKS && sched::task_is_user(t) {
                sched::task_pgid(t) as i32
            } else {
                -1
            }
        }
        SYS_MPROTECT => sys_mprotect(pid, a1, a2, a3),
        SYS_SOCKET => sys_socket(pid, a1, a2, a3),
        SYS_BIND => sys_bind(pid, a1, a2, a3),
        SYS_LISTEN => sys_listen(pid, a1, a2),
        SYS_ACCEPT => sys_accept(pid, a1, a2, a3),
        SYS_CONNECT => sys_connect(pid, a1, a2, a3),
        SYS_SEND => sys_send(pid, a1, a2, a3),
        SYS_RECV => sys_recv(pid, a1, a2, a3),
        SYS_SENDTO => sys_sendto(pid, a1),
        SYS_RECVFROM => sys_recvfrom(pid, a1),
        SYS_SHUTDOWN => sys_shutdown(pid, a1, a2),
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
        if cr2 >= USER_BASE && cr2 < USER_LIMIT {
            crate::kprintln!(
                "[user] page fault at CR2=0x{:08x} (user protection violation)",
                cr2
            );
        } else {
            crate::kprintln!(
                "[user] page fault at CR2=0x{:08x} (kernel memory is protected)",
                cr2
            );
        }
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
        "heapdemo" => "heapdemo",
        "pipedemo" => "pipedemo",
        "sigchld" => "sigchld",
        "showargs" => "showargs",
        "cowdemo" => "cowdemo",
        "protdemo" => "protdemo",
        "demanddemo" => "demanddemo",
        "tcpdemo" => "tcpdemo",
        "udpdemo" => "udpdemo",
        "tcpclient" => "tcpclient",
        _ => "user",
    }
}

fn print_usage() {
    oprintln!("usage: run [-b] <program> [args]...");
    oprintln!("programs in /bin: hello, echo, counter, bad, spin, forkdemo, sigtest, execdemo,");
    oprintln!("  heapdemo, pipedemo, sigchld, showargs, groupdemo, cowdemo, protdemo, demanddemo,");
    oprintln!("  tcpdemo, udpdemo, tcpclient");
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

pub fn resolve_shell_program(arg: &str, out: &mut [u8; 160]) -> Option<usize> {
    if arg.contains('/') {
        let mut abs = [0u8; 160];
        let s = vfs::abs_path(arg, &mut abs);
        if vfs::is_file(s) {
            let n = s.len();
            out[..n].copy_from_slice(s.as_bytes());
            return Some(n);
        }
        return None;
    }
    let path_env = state::get("PATH").unwrap_or("/bin:/");
    let mut cand = [0u8; 160];
    for dir in path_env.split(':') {
        let d = if dir.is_empty() { "/" } else { dir };
        let dtrim = d.trim_end_matches('/');
        let mut pos = 0usize;
        if dtrim.is_empty() {
            cand[0] = b'/';
            pos = 1;
        } else {
            if dtrim.len() + 1 + arg.len() >= cand.len() {
                continue;
            }
            cand[..dtrim.len()].copy_from_slice(dtrim.as_bytes());
            pos = dtrim.len();
            cand[pos] = b'/';
            pos += 1;
        }
        if pos + arg.len() >= cand.len() {
            continue;
        }
        cand[pos..pos + arg.len()].copy_from_slice(arg.as_bytes());
        pos += arg.len();
        let s = unsafe { core::str::from_utf8_unchecked(&cand[..pos]) };
        if vfs::is_file(s) {
            out[..pos].copy_from_slice(&cand[..pos]);
            return Some(pos);
        }
    }
    let prefix = "/bin/";
    let total = prefix.len() + arg.len();
    if total < out.len() {
        out[..prefix.len()].copy_from_slice(prefix.as_bytes());
        out[prefix.len()..total].copy_from_slice(arg.as_bytes());
        let s = unsafe { core::str::from_utf8_unchecked(&out[..total]) };
        if vfs::is_file(s) {
            return Some(total);
        }
    }
    None
}

fn remove_job_for_pid(pid: usize) {
    for id in 1..=job::MAX_JOBS + 1 {
        if let Some(j) = job::get(id) {
            if j.leader == pid {
                job::remove(id);
                break;
            }
        }
    }
}

fn report_wait(pid: usize, prefix: &str) -> i32 {
    let status = sched::task_exit_status(pid);
    let code = sched::status_to_code(status);
    if sched::task_is_job_stopped(pid) {
        let sig = sched::task_stop_sig(pid);
        oprintln!("{}: pid {} stopped by signal {} (status 0x{:04x})", prefix, pid, sig, status);
        return 128 + sig as i32;
    }
    if status & 0x7f != 0 && status & 0x7f != 0x7f {
        oprintln!(
            "{}: pid {} killed by signal {} (status 0x{:04x})",
            prefix,
            pid,
            status & 0x7f,
            status
        );
    } else {
        oprintln!(
            "{}: pid {} exited with code {} (status 0x{:04x})",
            prefix,
            pid,
            code,
            status
        );
    }
    code
}

pub fn cmd_run(args: &[&str]) -> i32 {
    cmd_run_with_bg(args, false)
}

pub fn cmd_run_with_bg(args: &[&str], shell_bg: bool) -> i32 {
    let mut background = shell_bg;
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
    let mut path_buf = [0u8; 160];
    let path_len = match resolve_shell_program(arg, &mut path_buf) {
        Some(n) => n,
        None => {
            errln!("run: {}: no such program", arg);
            return 1;
        }
    };
    let path_str = unsafe { core::str::from_utf8_unchecked(&path_buf[..path_len]) };
    let data = match vfs::read_file(path_str) {
        Some(d) => d,
        None => {
            errln!("run: {}: no such program", arg);
            return 1;
        }
    };
    let mut image: &[u8] = data;
    let mut name = program_name(path_str);
    if let Some(info) = parse_shebang(data) {
        unsafe {
            let args_ptr = core::ptr::addr_of_mut!(ARG_STORE);
            let envs_ptr = core::ptr::addr_of_mut!(ENV_STORE);
            let args_store = &mut *args_ptr;
            let envs_store = &mut *envs_ptr;
            args_store.clear();
            envs_store.clear();
            let interp_str = match core::str::from_utf8(&info.interp[..info.interp_len]) {
                Ok(s) => s,
                Err(_) => {
                    errln!("run: bad shebang");
                    return 1;
                }
            };
            let mut ok = args_store.push_str(interp_str);
            if ok && info.arg_len > 0 {
                if let Ok(opt) = core::str::from_utf8(&info.arg[..info.arg_len]) {
                    ok = args_store.push_str(opt);
                } else {
                    ok = false;
                }
            }
            if ok {
                ok = args_store.push_str(path_str);
            }
            for &a in extra {
                if ok {
                    ok = args_store.push_str(a);
                }
            }
            fill_env_from_state(envs_store);
            if !ok {
                errln!("run: arguments too long");
                return 1;
            }
        }
        let mut interp_buf = [0u8; 160];
        let interp_str = unsafe {
            core::str::from_utf8_unchecked(&info.interp[..info.interp_len])
        };
        let abs = vfs::abs_path(interp_str, &mut interp_buf);
        let interp_path = unsafe { core::str::from_utf8_unchecked(abs.as_bytes()) };
        let interp_data = match vfs::read_file(interp_path) {
            Some(d) => d,
            None => {
                errln!("run: {}: interpreter not found", interp_str);
                return 1;
            }
        };
        image = interp_data;
        name = program_name(interp_path);
    } else {
        if !prepare_run_args(arg, extra) {
            errln!("run: arguments too long");
            return 1;
        }
    }
    let img = match load_elf(image) {
        Ok(i) => i,
        Err(e) => {
            errln!("run: {}: {}", arg, e);
            return 1;
        }
    };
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
    let pid = match sched::spawn_user(name, img.page_dir, img.entry, user_sp, 0, 0) {
        Ok(p) => p,
        Err(e) => {
            errln!("run: {}", e);
            free_user_space(img.page_dir);
            return 1;
        }
    };
    fd::init_task(pid);
    init_proc_state(pid, img.end_addr);
    clear_signal_state(pid);
    let job_id = job::add(pid, pid, name);
    if background {
        oprintln!("run: started {} as pid {} [job {}]", name, pid, job_id);
        return 0;
    }
    sched::set_foreground(pid);
    let code = sched::wait_pid(pid);
    sched::set_foreground(0);
    job::update();
    if sched::task_is_job_stopped(pid) {
        let sig = sched::task_stop_sig(pid);
        oprintln!("run: {} stopped by signal {} [job {}]", name, sig, job_id);
        return 128 + sig as i32;
    }
    oprintln!("run: {} exited with code {}", name, code);
    remove_job_for_pid(pid);
    code
}

pub fn cmd_wait(args: &[&str]) -> i32 {
    let mut nohang = false;
    let mut pid_arg: Option<&str> = None;
    for &a in args {
        if a == "-n" {
            nohang = true;
        } else if pid_arg.is_none() {
            pid_arg = Some(a);
        } else {
            errln!("usage: wait [-n] [pid]");
            return 2;
        }
    }
    if let Some(ps) = pid_arg {
        let pid = match crate::textutil::parse_i64(ps) {
            Some(v) if v >= 0 => v as usize,
            _ => {
                errln!("wait: bad pid '{}'", ps);
                return 2;
            }
        };
        if pid >= sched::MAX_TASKS || !sched::task_is_user(pid) || sched::task_parent(pid) != 0 {
            errln!("wait: {}: no such child", pid);
            return 1;
        }
        if nohang {
            if sched::task_is_zombie(pid) {
                sched::mark_reaped(pid);
                let code = report_wait(pid, "wait");
                remove_job_for_pid(pid);
                return code;
            }
            if sched::task_is_job_stopped(pid) {
                return report_wait(pid, "wait");
            }
            oprintln!("wait: pid {} is still running (WNOHANG)", pid);
            return 0;
        }
        sched::set_foreground(pid);
        let code = sched::wait_pid(pid);
        sched::set_foreground(0);
        job::update();
        let code = report_wait(pid, "wait");
        if !sched::task_is_job_stopped(pid) {
            remove_job_for_pid(pid);
        }
        let _ = code;
        return code;
    }
    let mut any = false;
    let mut status = 0;
    if nohang {
        let mut ready = false;
        for pid in 3..sched::MAX_TASKS {
            if sched::task_is_user(pid) && sched::task_parent(pid) == 0 && !sched::task_reaped(pid) {
                any = true;
                if sched::task_is_zombie(pid) {
                    sched::mark_reaped(pid);
                    status = report_wait(pid, "wait");
                    remove_job_for_pid(pid);
                    ready = true;
                } else if sched::task_is_job_stopped(pid) {
                    status = report_wait(pid, "wait");
                    ready = true;
                }
            }
        }
        if !any {
            oprintln!("wait: no child processes");
        } else if !ready {
            oprintln!("wait: no child ready (WNOHANG)");
        }
        return status;
    }
    for pid in 3..sched::MAX_TASKS {
        if sched::task_is_user(pid) && sched::task_parent(pid) == 0 && !sched::task_reaped(pid) {
            any = true;
            sched::set_foreground(pid);
            sched::wait_pid(pid);
            sched::set_foreground(0);
            job::update();
            status = report_wait(pid, "wait");
            if !sched::task_is_job_stopped(pid) {
                remove_job_for_pid(pid);
            }
        }
    }
    if !any {
        oprintln!("wait: no child processes");
    }
    status
}
