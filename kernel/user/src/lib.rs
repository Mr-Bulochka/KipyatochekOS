// Библиотека пользовательских программ kOS: точка входа, обёртки системных
// вызовов int 0x80, доступ к argv/envp и сигналам.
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

pub const SIGINT: u32 = 2;
pub const SIGKILL: u32 = 9;
pub const SIGTERM: u32 = 15;
pub const SIG_DFL: u32 = 0;
pub const SIG_IGN: u32 = 1;
pub const EINTR: i32 = -4;
pub const WNOHANG: u32 = 1;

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

/// Аргументы exec передаются одним указателем на эту структуру в памяти.
#[repr(C)]
struct ExecArgs {
    path_ptr: u32,
    path_len: u32,
    argv_ptr: u32,
    envp_ptr: u32,
}

/// write(fd, buf, len): fd 1 — stdout, fd 2 — stderr.
pub fn write(fd: i32, buf: &[u8]) -> i32 {
    unsafe { syscall3(SYS_WRITE, fd as u32, buf.as_ptr() as u32, buf.len() as u32) }
}

/// read(fd, buf, len): fd 0 — клавиатура, fd >= 3 — открытый файл ramfs.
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

pub fn yield_now() -> i32 {
    unsafe { syscall1(SYS_YIELD, 0) }
}

pub fn sleep_ms(ms: u32) -> i32 {
    unsafe { syscall1(SYS_SLEEP, ms) }
}

/// open(path, flags): возвращает fd >= 3 или -1.
pub fn open(path: &str) -> i32 {
    unsafe { syscall3(SYS_OPEN, path.as_ptr() as u32, path.len() as u32, 0) }
}

pub fn close(fd: i32) -> i32 {
    unsafe { syscall1(SYS_CLOSE, fd as u32) }
}

/// fork(): в родителе возвращает pid ребёнка, в ребёнке — 0, при ошибке -1.
pub fn fork() -> i32 {
    unsafe { syscall1(SYS_FORK, 0) }
}

/// Копирует строки в локальный буфер с NUL-терминаторами и вызывает exec.
/// Rust-строки не завершаются нулём, поэтому копируем их вручную.
fn exec_common(path: &str, args: &[&str], envs: &[&str], inherit_env: bool) -> i32 {
    let mut buf = [0u8; 1024];
    let mut len = 0usize;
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
/// При успехе не возвращается; при ошибке возвращает -1.
pub fn execve(path: &str, args: &[&str], envs: &[&str]) -> i32 {
    exec_common(path, args, envs, false)
}

/// exec(path, args): то же, что execve, но envp наследуется от shell.
pub fn exec(path: &str, args: &[&str]) -> i32 {
    exec_common(path, args, &[], true)
}

/// waitpid(pid, &status, options): ждёт ребёнка, пишет код возврата в status.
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

/// kill(pid, sig): посылает сигнал процессу.
pub fn kill(pid: i32, sig: u32) -> i32 {
    unsafe { syscall3(SYS_KILL, pid as u32, sig, 0) }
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

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    print("user panic!\n");
    exit(101);
}
