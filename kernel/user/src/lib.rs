// Библиотека пользовательских программ kOS: точка входа, обёртки системных
// вызовов int 0x80, доступ к argv/envp, сигналы, pipe/dup, куча brk/mmap.
#![no_std]
#![allow(bad_asm_style)]

use core::arch::global_asm;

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

pub const AF_INET: u16 = 2;
pub const SOCK_STREAM: u32 = 1;
pub const SOCK_DGRAM: u32 = 2;
pub const SHUT_RD: u32 = 0;
pub const SHUT_WR: u32 = 1;
pub const SHUT_RDWR: u32 = 2;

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

pub const SIG_DFL: u32 = 0;
pub const SIG_IGN: u32 = 1;
pub const SA_NODEFER: u32 = 0x4000_0000;
pub const SA_RESTART: u32 = 0x1000_0000;

pub const SIG_BLOCK: u32 = 0;
pub const SIG_UNBLOCK: u32 = 1;
pub const SIG_SETMASK: u32 = 2;

pub const EINTR: i32 = -4;
pub const WNOHANG: u32 = 1;
pub const WUNTRACED: u32 = 2;
pub const WCONTINUED: u32 = 8;

pub const F_GETFD: u32 = 1;
pub const F_SETFD: u32 = 2;
pub const F_GETFL: u32 = 3;
pub const F_SETFL: u32 = 4;
pub const FD_CLOEXEC: u32 = 1;

pub const O_RDONLY: u32 = 0;
pub const O_WRONLY: u32 = 1;
pub const O_RDWR: u32 = 2;
pub const O_CREAT: u32 = 0x40;
pub const O_TRUNC: u32 = 0x200;
pub const O_APPEND: u32 = 0x400;

pub const PROT_NONE: u32 = 0;
pub const PROT_READ: u32 = 1;
pub const PROT_WRITE: u32 = 2;
pub const PROT_EXEC: u32 = 4;

pub const S_IFMT: u32 = 0xF000;
pub const S_IFDIR: u32 = 0x4000;
pub const S_IFREG: u32 = 0x8000;

// Точка входа: сохраняем начальный ESP (там argc/argv/envp), выравниваем стек
// и вызываем kos_user_start, который уже вызывает user_main из программы.
global_asm!(
    r#"
.att_syntax prefix
.section .text.entry
.global _start
_start:
    mov %esp, %eax
    and $-16, %esp
    sub $12, %esp
    push %eax
    call kos_user_start
1:
    hlt
    jmp 1b
"#
);

extern "C" {
    fn user_main();
}

static mut INITIAL_SP: u32 = 0;

#[no_mangle]
pub extern "C" fn kos_user_start(initial_sp: u32) -> ! {
    unsafe {
        INITIAL_SP = initial_sp;
        user_main();
    }
    exit(0);
}

/// Базовый системный вызов: номер в eax, аргументы в ebx/ecx/edx.
#[inline(always)]
pub unsafe fn syscall3(num: u32, a: u32, b: u32, c: u32) -> i32 {
    let ret: i32;
    core::arch::asm!(
        "int 0x80",
        in("eax") num,
        in("ebx") a,
        in("ecx") b,
        in("edx") c,
        lateout("eax") ret,
        options(nostack)
    );
    ret
}

#[inline(always)]
pub unsafe fn syscall1(num: u32, a: u32) -> i32 {
    syscall3(num, a, 0, 0)
}

/// Аргументы sendto/recvfrom передаются одним указателем (esi в inline asm
/// на i386 занят LLVM).
#[repr(C)]
struct AddrIoArgs {
    fd: u32,
    buf: u32,
    len: u32,
    addr: u32,
}

/// Аргументы exec передаются одним указателем на эту структуру в памяти.
#[repr(C)]
struct ExecArgs {
    path_ptr: u32,
    path_len: u32,
    argv_ptr: u32,
    envp_ptr: u32,
}

/// write(fd, buf, len): fd 1 — stdout, fd 2 — stderr, файлы, pipe.
pub fn write(fd: i32, buf: &[u8]) -> i32 {
    unsafe { syscall3(SYS_WRITE, fd as u32, buf.as_ptr() as u32, buf.len() as u32) }
}

/// read(fd, buf, len): fd 0 — клавиатура, fd >= 3 — файл/pipe.
pub fn read(fd: i32, buf: &mut [u8]) -> i32 {
    unsafe { syscall3(SYS_READ, fd as u32, buf.as_mut_ptr() as u32, buf.len() as u32) }
}

/// Завершает процесс с кодом возврата.
pub fn exit(code: i32) -> ! {
    unsafe {
        syscall1(SYS_EXIT, code as u32);
    }
    loop {}
}

pub fn getpid() -> i32 {
    unsafe { syscall1(SYS_GETPID, 0) }
}

pub fn getppid() -> i32 {
    unsafe { syscall1(SYS_GETPPID, 0) }
}

pub fn getpgid(pid: i32) -> i32 {
    unsafe { syscall1(SYS_GETPGID, pid as u32) }
}

pub fn setpgid(pid: i32, pgid: i32) -> i32 {
    unsafe { syscall3(SYS_SETPGID, pid as u32, pgid as u32, 0) }
}

pub fn yield_now() -> i32 {
    unsafe { syscall1(SYS_YIELD, 0) }
}

pub fn sleep_ms(ms: u32) -> i32 {
    unsafe { syscall1(SYS_SLEEP, ms) }
}

/// open(path, flags): возвращает fd >= 0 или -1.
pub fn open(path: &str) -> i32 {
    unsafe { syscall3(SYS_OPEN, path.as_ptr() as u32, path.len() as u32, O_RDONLY) }
}

pub fn open_flags(path: &str, flags: u32) -> i32 {
    unsafe { syscall3(SYS_OPEN, path.as_ptr() as u32, path.len() as u32, flags) }
}

pub fn close(fd: i32) -> i32 {
    unsafe { syscall1(SYS_CLOSE, fd as u32) }
}

/// pipe(&mut [rfd, wfd]): создаёт канал.
pub fn pipe(fds: &mut [i32; 2]) -> i32 {
    unsafe { syscall1(SYS_PIPE, fds.as_mut_ptr() as u32) }
}

pub fn dup(oldfd: i32) -> i32 {
    unsafe { syscall1(SYS_DUP, oldfd as u32) }
}

pub fn dup2(oldfd: i32, newfd: i32) -> i32 {
    unsafe { syscall3(SYS_DUP2, oldfd as u32, newfd as u32, 0) }
}

pub fn fcntl(fd: i32, cmd: u32, arg: u32) -> i32 {
    unsafe { syscall3(SYS_FCNTL, fd as u32, cmd, arg) }
}

/// fork(): в родителе возвращает pid ребёнка, в ребёнке — 0, при ошибке -1.
pub fn fork() -> i32 {
    unsafe { syscall1(SYS_FORK, 0) }
}

/// Копирует строки в локальный буфер с NUL-терминаторами и вызывает exec.
fn exec_common(path: &str, args: &[&str], envs: &[&str], inherit_env: bool) -> i32 {
    let mut buf = [0u8; 1024];
    let mut len;
    let mut argv = [0u32; 16];
    let mut envp = [0u32; 24];
    let base = buf.as_ptr() as u32;

    if path.len() + 1 > buf.len() {
        return -1;
    }
    let path_ptr = base;
    buf[..path.len()].copy_from_slice(path.as_bytes());
    len = path.len();
    buf[len] = 0;
    len += 1;

    let argc = args.len().min(argv.len() - 1);
    for i in 0..argc {
        let s = args[i].as_bytes();
        if len + s.len() + 1 > buf.len() {
            return -1;
        }
        argv[i] = base + len as u32;
        buf[len..len + s.len()].copy_from_slice(s);
        len += s.len();
        buf[len] = 0;
        len += 1;
    }
    argv[argc] = 0;

    let envc = envs.len().min(envp.len() - 1);
    for i in 0..envc {
        let s = envs[i].as_bytes();
        if len + s.len() + 1 > buf.len() {
            return -1;
        }
        envp[i] = base + len as u32;
        buf[len..len + s.len()].copy_from_slice(s);
        len += s.len();
        buf[len] = 0;
        len += 1;
    }
    envp[envc] = 0;

    let ea = ExecArgs {
        path_ptr,
        path_len: path.len() as u32,
        argv_ptr: argv.as_ptr() as u32,
        envp_ptr: if inherit_env { 0 } else { envp.as_ptr() as u32 },
    };
    unsafe { syscall3(SYS_EXEC, &ea as *const ExecArgs as u32, 0, 0) }
}

/// execve(path, argv, envp): заменяет образ процесса, pid сохраняется.
pub fn execve(path: &str, args: &[&str], envs: &[&str]) -> i32 {
    exec_common(path, args, envs, false)
}

/// exec(path, args): то же, что execve, но envp наследуется от shell.
pub fn exec(path: &str, args: &[&str]) -> i32 {
    exec_common(path, args, &[], true)
}

/// waitpid(pid, &status, options): ждёт ребёнка, пишет POSIX-статус в status.
pub fn waitpid(pid: i32, status: &mut i32, options: u32) -> i32 {
    unsafe {
        syscall3(
            SYS_WAITPID,
            pid as u32,
            status as *mut i32 as u32,
            options,
        )
    }
}

pub fn kill(pid: i32, sig: u32) -> i32 {
    unsafe { syscall3(SYS_KILL, pid as u32, sig, 0) }
}

// --- wait status (POSIX) ---

pub fn wifexited(status: i32) -> bool {
    (status & 0x7f) == 0
}
pub fn wexitstatus(status: i32) -> i32 {
    (status >> 8) & 0xff
}
pub fn wifsignaled(status: i32) -> bool {
    let s = status & 0x7f;
    s != 0 && s != 0x7f
}
pub fn wtermsig(status: i32) -> i32 {
    status & 0x7f
}
pub fn wifstopped(status: i32) -> bool {
    (status & 0xff) == 0x7f
}
pub fn wstopsig(status: i32) -> i32 {
    (status >> 8) & 0xff
}

/// Трамплин возврата из обработчика сигнала: вызывает sigreturn.
#[no_mangle]
pub extern "C" fn __kos_sigreturn() -> ! {
    unsafe {
        syscall1(SYS_SIGRETURN, 0);
    }
    loop {}
}

/// signal(sig, handler): handler = SIG_DFL, SIG_IGN или адрес функции.
pub fn signal(sig: u32, handler: u32) -> i32 {
    unsafe {
        syscall3(
            SYS_SIGNAL,
            sig,
            handler,
            __kos_sigreturn as *const () as usize as u32,
        )
    }
}

/// Устанавливает C-обработчик сигнала.
pub fn catch(sig: u32, handler: extern "C" fn(i32)) -> i32 {
    signal(sig, handler as usize as u32)
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SigAction {
    pub handler: u32,
    pub mask: u32,
    pub flags: u32,
    pub trampoline: u32,
}

/// sigaction(sig, handler, mask, flags): полная версия с маской и флагами.
pub fn sigaction(sig: u32, handler: u32, mask: u32, flags: u32) -> i32 {
    let act = SigAction {
        handler,
        mask,
        flags,
        trampoline: if handler > SIG_IGN {
            __kos_sigreturn as *const () as usize as u32
        } else {
            0
        },
    };
    unsafe { syscall3(SYS_SIGACTION, sig, &act as *const SigAction as u32, 0) }
}

pub fn catch_flags(sig: u32, handler: extern "C" fn(i32), mask: u32, flags: u32) -> i32 {
    sigaction(sig, handler as usize as u32, mask, flags)
}

pub fn sigprocmask(how: u32, set: u32) -> i32 {
    let mut newset = set;
    let mut oldset: u32 = 0;
    let r = unsafe {
        syscall3(
            SYS_SIGPROCMASK,
            how,
            &mut newset as *mut u32 as u32,
            &mut oldset as *mut u32 as u32,
        )
    };
    if r < 0 {
        -1
    } else {
        oldset as i32
    }
}

// --- куча и mmap ---

pub fn brk(addr: u32) -> u32 {
    unsafe { syscall1(SYS_BRK, addr) as u32 }
}

pub fn mmap(addr: u32, len: u32, prot: u32, flags: u32) -> i32 {
    let args = [addr, len, prot, flags];
    unsafe { syscall1(SYS_MMAP, args.as_ptr() as u32) }
}

pub fn munmap(addr: u32, len: u32) -> i32 {
    unsafe { syscall3(SYS_MUNMAP, addr, len, 0) }
}

/// mprotect(addr, len, prot): меняет права доступа к страницам.
pub fn mprotect(addr: u32, len: u32, prot: u32) -> i32 {
    unsafe { syscall3(SYS_MPROTECT, addr, len, prot) }
}

// --- сокеты ---

/// sockaddr_in для IPv4: family (native LE), port (network BE), адрес, padding.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SockAddrIn {
    pub family: u16,
    pub port: u16,
    pub addr: [u8; 4],
    pub zero: [u8; 8],
}

impl SockAddrIn {
    pub fn new(ip: [u8; 4], port: u16) -> Self {
        SockAddrIn {
            family: AF_INET,
            port: port.to_be(),
            addr: ip,
            zero: [0; 8],
        }
    }
    pub fn port(&self) -> u16 {
        u16::from_be(self.port)
    }
    pub fn addr(&self) -> [u8; 4] {
        self.addr
    }
}

/// socket(AF_INET, SOCK_STREAM|SOCK_DGRAM, 0): возвращает fd или -1.
pub fn socket(domain: u32, ty: u32, protocol: u32) -> i32 {
    unsafe { syscall3(SYS_SOCKET, domain, ty, protocol) }
}

pub fn bind(fd: i32, addr: &SockAddrIn) -> i32 {
    unsafe {
        syscall3(
            SYS_BIND,
            fd as u32,
            addr as *const SockAddrIn as u32,
            core::mem::size_of::<SockAddrIn>() as u32,
        )
    }
}

pub fn listen(fd: i32, backlog: i32) -> i32 {
    unsafe { syscall3(SYS_LISTEN, fd as u32, backlog as u32, 0) }
}

pub fn accept(fd: i32) -> i32 {
    unsafe { syscall3(SYS_ACCEPT, fd as u32, 0, 0) }
}

pub fn accept_addr(fd: i32, addr: &mut SockAddrIn) -> i32 {
    let mut len: u32 = core::mem::size_of::<SockAddrIn>() as u32;
    unsafe {
        syscall3(
            SYS_ACCEPT,
            fd as u32,
            addr as *mut SockAddrIn as u32,
            &mut len as *mut u32 as u32,
        )
    }
}

pub fn connect(fd: i32, addr: &SockAddrIn) -> i32 {
    unsafe {
        syscall3(
            SYS_CONNECT,
            fd as u32,
            addr as *const SockAddrIn as u32,
            core::mem::size_of::<SockAddrIn>() as u32,
        )
    }
}

pub fn send(fd: i32, buf: &[u8]) -> i32 {
    unsafe { syscall3(SYS_SEND, fd as u32, buf.as_ptr() as u32, buf.len() as u32) }
}

pub fn recv(fd: i32, buf: &mut [u8]) -> i32 {
    unsafe { syscall3(SYS_RECV, fd as u32, buf.as_mut_ptr() as u32, buf.len() as u32) }
}

pub fn sendto(fd: i32, buf: &[u8], addr: &SockAddrIn) -> i32 {
    let args = AddrIoArgs {
        fd: fd as u32,
        buf: buf.as_ptr() as u32,
        len: buf.len() as u32,
        addr: addr as *const SockAddrIn as u32,
    };
    unsafe { syscall1(SYS_SENDTO, &args as *const AddrIoArgs as u32) }
}

pub fn recvfrom(fd: i32, buf: &mut [u8], addr: &mut SockAddrIn) -> i32 {
    let args = AddrIoArgs {
        fd: fd as u32,
        buf: buf.as_mut_ptr() as u32,
        len: buf.len() as u32,
        addr: addr as *mut SockAddrIn as u32,
    };
    unsafe { syscall1(SYS_RECVFROM, &args as *const AddrIoArgs as u32) }
}

pub fn shutdown(fd: i32, how: u32) -> i32 {
    unsafe { syscall3(SYS_SHUTDOWN, fd as u32, how, 0) }
}

// --- файлы и окружение ---

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Stat {
    pub dev: u32,
    pub ino: u32,
    pub mode: u32,
    pub nlink: u32,
    pub uid: u32,
    pub gid: u32,
    pub rdev: u32,
    pub pad: u32,
    pub size: u32,
    pub blksize: u32,
    pub blocks: u32,
    pub atime: u32,
    pub mtime: u32,
    pub ctime: u32,
    pub r1: u32,
    pub r2: u32,
}

pub fn stat(path: &str, st: &mut Stat) -> i32 {
    unsafe {
        syscall3(
            SYS_STAT,
            path.as_ptr() as u32,
            path.len() as u32,
            st as *mut Stat as u32,
        )
    }
}

pub fn lseek(fd: i32, off: i32, whence: u32) -> i32 {
    unsafe { syscall3(SYS_LSEEK, fd as u32, off as u32, whence) }
}

pub fn unlink(path: &str) -> i32 {
    unsafe { syscall3(SYS_UNLINK, path.as_ptr() as u32, path.len() as u32, 0) }
}

pub fn chdir(path: &str) -> i32 {
    unsafe { syscall3(SYS_CHDIR, path.as_ptr() as u32, path.len() as u32, 0) }
}

pub fn getcwd(buf: &mut [u8]) -> i32 {
    unsafe { syscall3(SYS_GETCWD, buf.as_mut_ptr() as u32, buf.len() as u32, 0) }
}

pub fn time(ptr: &mut u32) -> i32 {
    unsafe { syscall3(SYS_TIME, ptr as *mut u32 as u32, 0, 0) }
}

// --- argv / envp ---

fn cstr(ptr: u32) -> &'static str {
    let mut len = 0usize;
    unsafe {
        while *((ptr + len as u32) as *const u8) != 0 {
            len += 1;
        }
        core::str::from_utf8_unchecked(core::slice::from_raw_parts(ptr as *const u8, len))
    }
}

pub fn argc() -> usize {
    let sp = unsafe { INITIAL_SP };
    if sp == 0 {
        return 0;
    }
    unsafe { *(sp as *const u32) as usize }
}

pub fn arg(i: usize) -> Option<&'static str> {
    let sp = unsafe { INITIAL_SP };
    if sp == 0 || i >= argc() {
        return None;
    }
    let ptr = unsafe { *((sp + 4 + (i as u32) * 4) as *const u32) };
    if ptr == 0 {
        None
    } else {
        Some(cstr(ptr))
    }
}

fn envp_base() -> u32 {
    let sp = unsafe { INITIAL_SP };
    if sp == 0 {
        return 0;
    }
    sp + 4 + ((argc() as u32) + 1) * 4
}

pub fn env_count() -> usize {
    let mut base = envp_base();
    if base == 0 {
        return 0;
    }
    let mut n = 0usize;
    loop {
        let ptr = unsafe { *(base as *const u32) };
        if ptr == 0 {
            return n;
        }
        n += 1;
        base += 4;
    }
}

pub fn env_at(i: usize) -> Option<&'static str> {
    let base = envp_base();
    if base == 0 {
        return None;
    }
    let ptr = unsafe { *((base + (i as u32) * 4) as *const u32) };
    if ptr == 0 {
        None
    } else {
        Some(cstr(ptr))
    }
}

pub fn env(name: &str) -> Option<&'static str> {
    let count = env_count();
    for i in 0..count {
        if let Some(entry) = env_at(i) {
            if let Some(rest) = entry.strip_prefix(name) {
                if let Some(value) = rest.strip_prefix('=') {
                    return Some(value);
                }
            }
        }
    }
    None
}

/// Печатает строку в stdout.
pub fn print(s: &str) {
    write(1, s.as_bytes());
}

/// Печатает целое число в десятичном виде.
pub fn print_i32(value: i32) {
    let mut buf = [0u8; 16];
    let mut n = 0usize;
    let negative = value < 0;
    let mut u = if negative {
        (-(value as i64)) as u32
    } else {
        value as u32
    };
    if u == 0 {
        buf[n] = b'0';
        n += 1;
    } else {
        while u > 0 {
            buf[n] = b'0' + (u % 10) as u8;
            u /= 10;
            n += 1;
        }
    }
    if negative {
        buf[n] = b'-';
        n += 1;
    }
    let mut out = [0u8; 16];
    for i in 0..n {
        out[i] = buf[n - 1 - i];
    }
    write(1, &out[..n]);
}

/// Печатает число в шестнадцатеричном виде (0x...).
pub fn print_hex(value: u32) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = [0u8; 10];
    out[0] = b'0';
    out[1] = b'x';
    for i in 0..8 {
        out[2 + i] = HEX[((value >> (28 - i * 4)) & 0xF) as usize];
    }
    write(1, &out);
}

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    print("user panic!\n");
    exit(101);
}
