#![no_std]
#![no_main]
#![allow(bad_asm_style)]

use core::arch::global_asm;
use core::panic::PanicInfo;

mod allocator;
mod console;
mod cpuid;
mod interrupts;
mod io;
mod keyboard;
mod memory;
mod pic;
mod pit;
mod ramfs;
mod rtc;
mod sched;
mod serial;
mod shell;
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
    allocator::init();
    ramfs::init();
    interrupts::init();
    sched::init();
    interrupts::enable();
    kprintln!(
        "memory: {} MiB RAM, paging on, heap {} KiB, ramfs {} file(s)",
        memory::total_mb(),
        allocator::total_bytes() / 1024,
        ramfs::file_count()
    );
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
