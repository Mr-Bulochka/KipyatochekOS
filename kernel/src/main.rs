#![no_std]
#![no_main]
#![allow(bad_asm_style)]

use core::arch::global_asm;
use core::panic::PanicInfo;

mod acpi;
mod allocator;
mod ata;
mod calc;
mod cmd_disk;
mod cmd_fs;
mod cmd_math;
mod cmd_net;
mod cmd_sys;
mod cmd_text;
mod commands;
mod console;
mod cpuid;
mod dhcp;
mod dns;
mod e1000;
mod fat32;
mod fd;
mod gdt;
mod gfx;
mod hash;
mod interrupts;
mod io;
mod job;
mod keyboard;
mod memory;
mod mouse;
mod net;
mod out;
mod pci;
mod pic;
mod pit;
mod ramfs;
mod rng;
mod rtc;
mod sched;
mod serial;
mod shell;
mod socket;
mod state;
mod tcp;
mod textutil;
mod user;
mod vfs;
mod vga;

#[macro_export]
macro_rules! kprint {
    ($($arg:tt)*) => {
        $crate::console::write_fmt(format_args!($($arg)*))
    };
}

#[macro_export]
macro_rules! kprintln {
    () => {
        $crate::console::write_str("\n")
    };
    ($($arg:tt)*) => {{
        $crate::console::write_fmt(format_args!($($arg)*));
        $crate::console::write_str("\n");
    }};
}

#[macro_export]
macro_rules! oprint {
    ($($arg:tt)*) => {
        $crate::out::write_fmt(format_args!($($arg)*))
    };
}

#[macro_export]
macro_rules! oprintln {
    () => {
        $crate::out::write_str("\n")
    };
    ($($arg:tt)*) => {{
        $crate::out::write_fmt(format_args!($($arg)*));
        $crate::out::write_str("\n");
    }};
}

#[macro_export]
macro_rules! err {
    ($($arg:tt)*) => {
        $crate::out::err_fmt(format_args!($($arg)*))
    };
}

#[macro_export]
macro_rules! errln {
    () => {
        $crate::out::err_str("\n")
    };
    ($($arg:tt)*) => {{
        $crate::out::err_fmt(format_args!($($arg)*));
        $crate::out::err_str("\n");
    }};
}

global_asm!(
    r#"
.att_syntax prefix
.section .multiboot, "a"
.align 4
.long 0x1BADB002
.long 0x00000003
.long -(0x1BADB002 + 0x00000003)

.section .text
.code32
.global _start
_start:
    cli
    mov %eax, %ebp
    mov %ebx, %esi

    mov $__bss_start, %edi
    mov $__bss_end, %ecx
    sub %edi, %ecx
    xor %eax, %eax
    rep stosb

    lgdt gdt32_desc
    ljmp $0x08, $1f
1:
    mov $0x10, %ax
    mov %ax, %ds
    mov %ax, %es
    mov %ax, %fs
    mov %ax, %gs
    mov %ax, %ss

    mov $stack_top, %esp
    push %esi
    push %ebp
    call kmain
2:
    cli
    hlt
    jmp 2b

.section .rodata
.align 8
gdt32:
    .quad 0
    .quad 0x00CF9A000000FFFF
    .quad 0x00CF92000000FFFF
gdt32_end:
gdt32_desc:
    .word gdt32_end - gdt32 - 1
    .long gdt32

.section .bss
.align 16
stack_bottom:
    .skip 65536
stack_top:
"#
);

pub fn halt_loop() -> ! {
    loop {
        unsafe {
            core::arch::asm!("cli; hlt", options(nomem, nostack, preserves_flags));
        }
    }
}

#[no_mangle]
pub extern "C" fn kmain(magic: u32, info: u32) -> ! {
    console::init();
    kprintln!(
        "kOS kernel: booted via multiboot (magic=0x{:08x}, info=0x{:08x})",
        magic,
        info
    );
    memory::init(magic, info);
    let gfx_ok = gfx::init();
    if gfx_ok {
        kprintln!("gfx: VBE 1024x768x32 linear framebuffer active (F1 or 'text' for VGA text)");
    } else {
        kprintln!("gfx: VBE unavailable, staying in VGA text mode");
    }
    acpi::init();
    gdt::init();
    allocator::init();
    state::init();
    ramfs::init();
    user::init();
    interrupts::init();
    sched::init();
    job::init();
    vfs::init();
    interrupts::enable();
    let mouse_ok = mouse::init();
    kprintln!(
        "mouse: PS/2 {}",
        if mouse_ok { "initialized (IRQ12)" } else { "not detected" }
    );
    let net_ok = net::init();
    ata::init();
    fat32::init();
    kprintln!(
        "memory: {} MiB RAM, paging on, heap {} KiB, ramfs {} entries ({} files, {} dirs)",
        memory::total_mb(),
        allocator::total_bytes() / 1024,
        ramfs::entry_count(),
        ramfs::file_count(),
        ramfs::dir_count()
    );
    if net_ok {
        let mac = net::mac();
        let ip = net::our_ip();
        let gw = net::gateway();
        let mask = net::netmask();
        let prefix = mask.iter().map(|b| b.count_ones()).sum::<u32>();
        kprintln!(
            "net: e1000 {} MAC {:02x}:{:02x}:{:02x}:{:02x}:{:02x}:{:02x}, IP {}.{}.{}.{}/{} gw {}.{}.{}.{}",
            if net::link_up() { "link up" } else { "link down" },
            mac[0],
            mac[1],
            mac[2],
            mac[3],
            mac[4],
            mac[5],
            ip[0],
            ip[1],
            ip[2],
            ip[3],
            prefix,
            gw[0],
            gw[1],
            gw[2],
            gw[3]
        );
    } else {
        kprintln!("net: no e1000 NIC found (run QEMU with -netdev user,id=n0 -device e1000,netdev=n0)");
    }
    shell::run()
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    kprintln!();
    kprintln!("!!! KERNEL PANIC !!!");
    if let Some(location) = info.location() {
        kprintln!("at {}:{}:{}", location.file(), location.line(), location.column());
    }
    kprintln!("{}", info.message());
    kprintln!("System halted.");
    halt_loop()
}
