// Библиотека пользовательских программ kOS: обёртки системных вызовов int 0x80.
#![no_std]

pub const SYS_WRITE: u32 = 1;
pub const SYS_EXIT: u32 = 2;
pub const SYS_READ: u32 = 3;
pub const SYS_GETPID: u32 = 4;
pub const SYS_YIELD: u32 = 5;
pub const SYS_SLEEP: u32 = 6;
pub const SYS_OPEN: u32 = 7;
pub const SYS_CLOSE: u32 = 8;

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
