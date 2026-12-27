use crate::{keyboard, kprintln, pic, pit};
use core::arch::global_asm;

global_asm!(
    r#"
.att_syntax prefix
.section .text
.code32

.macro ISR_NOERR num
.global isr_\num
isr_\num:
    pushl $0
    pushl $\num
    jmp isr_common
.endm

.macro ISR_ERR num
.global isr_\num
isr_\num:
    pushl $\num
    jmp isr_common
.endm

ISR_NOERR 0
ISR_NOERR 1
ISR_NOERR 2
ISR_NOERR 3
ISR_NOERR 4
ISR_NOERR 5
ISR_NOERR 6
ISR_NOERR 7
ISR_ERR   8
ISR_NOERR 9
ISR_ERR   10
ISR_ERR   11
ISR_ERR   12
ISR_ERR   13
ISR_ERR   14
ISR_NOERR 15
ISR_NOERR 16
ISR_ERR   17
ISR_NOERR 18
ISR_NOERR 19
ISR_NOERR 20
ISR_ERR   21
ISR_NOERR 22
ISR_NOERR 23
ISR_NOERR 24
ISR_NOERR 25
ISR_NOERR 26
ISR_NOERR 27
ISR_NOERR 28
ISR_ERR   29
ISR_ERR   30
ISR_NOERR 31

isr_common:
    pusha
    push %ds
    push %es
    push %fs
    push %gs
    mov 48(%esp), %eax
    mov 52(%esp), %edx
    push %edx
    push %eax
    call exception_handler
1:
    cli
    hlt
    jmp 1b

.macro IRQ num, vec
.global irq_\num
irq_\num:
    pushl $0
    pushl $\vec
    jmp irq_common
.endm

IRQ 0, 32
IRQ 1, 33
IRQ 2, 34
IRQ 3, 35
IRQ 4, 36
IRQ 5, 37
IRQ 6, 38
IRQ 7, 39
IRQ 8, 40
IRQ 9, 41
IRQ 10, 42
IRQ 11, 43
IRQ 12, 44
IRQ 13, 45
IRQ 14, 46
IRQ 15, 47

irq_common:
    pusha
    push %ds
    push %es
    push %fs
    push %gs
    mov $0x10, %ax
    mov %ax, %ds
    mov %ax, %es
    mov %ax, %fs
    mov %ax, %gs
    mov 48(%esp), %eax
    push %eax
    call irq_handler
    add $4, %esp
    pop %gs
    pop %fs
    pop %es
    pop %ds
    popa
    add $8, %esp
    iret

.section .rodata
.align 4
.global isr_table
isr_table:
    .long isr_0, isr_1, isr_2, isr_3, isr_4, isr_5, isr_6, isr_7
    .long isr_8, isr_9, isr_10, isr_11, isr_12, isr_13, isr_14, isr_15
    .long isr_16, isr_17, isr_18, isr_19, isr_20, isr_21, isr_22, isr_23
    .long isr_24, isr_25, isr_26, isr_27, isr_28, isr_29, isr_30, isr_31

.global irq_table
irq_table:
    .long irq_0, irq_1, irq_2, irq_3, irq_4, irq_5, irq_6, irq_7
    .long irq_8, irq_9, irq_10, irq_11, irq_12, irq_13, irq_14, irq_15
"#
);

#[repr(C, packed)]
#[derive(Clone, Copy)]
struct IdtEntry {
    offset_low: u16,
    selector: u16,
    zero: u8,
    type_attr: u8,
    offset_high: u16,
}

impl IdtEntry {
    const fn zero() -> Self {
        Self {
            offset_low: 0,
            selector: 0,
            zero: 0,
            type_attr: 0,
            offset_high: 0,
        }
    }

    fn new(addr: u32) -> Self {
        Self {
            offset_low: addr as u16,
            selector: 0x08,
            zero: 0,
            type_attr: 0x8E,
            offset_high: (addr >> 16) as u16,
        }
    }
}

#[repr(C, align(8))]
struct Idt([IdtEntry; 256]);

static mut IDT: Idt = Idt([IdtEntry::zero(); 256]);

#[repr(C, packed)]
struct IdtDescriptor {
    limit: u16,
    base: u32,
}

extern "C" {
    static isr_table: [usize; 32];
    static irq_table: [usize; 16];
}

/// Настраивает IDT (исключения 0..31 и IRQ 32..47), перенастраивает PIC и PIT.
/// Сами прерывания включает `enable()` после инициализации планировщика.
pub fn init() {
    unsafe {
        let table = &mut *core::ptr::addr_of_mut!(IDT);
        for i in 0..32 {
            table.0[i] = IdtEntry::new(isr_table[i] as u32);
        }
        for i in 0..16 {
            table.0[32 + i] = IdtEntry::new(irq_table[i] as u32);
        }
        let desc = IdtDescriptor {
            limit: (core::mem::size_of::<Idt>() - 1) as u16,
            base: table.0.as_ptr() as u32,
        };
        core::arch::asm!(
            "lidt [{}]",
            in(reg) &desc,
            options(readonly, nostack, preserves_flags)
        );
    }
    pic::remap();
    pit::init();
}

/// Разрешает аппаратные прерывания (sti).
pub fn enable() {
    unsafe {
        core::arch::asm!("sti", options(nomem, nostack));
    }
}

/// Запрещает прерывания и возвращает прежний EFLAGS.
#[inline]
pub fn disable_and_save() -> u32 {
    let flags: u32;
    unsafe {
        core::arch::asm!("pushfd; pop {}", out(reg) flags, options(nomem));
        core::arch::asm!("cli", options(nomem, nostack, preserves_flags));
    }
    flags
}

/// Восстанавливает EFLAGS (включая флаг IF).
#[inline]
pub fn restore(flags: u32) {
    unsafe {
        core::arch::asm!("push {}; popfd", in(reg) flags, options(nomem));
    }
}

fn exception_name(vector: u32) -> &'static str {
    match vector {
        0 => "divide error",
        1 => "debug",
        2 => "non-maskable interrupt",
        3 => "breakpoint",
        4 => "overflow",
        5 => "bound range exceeded",
        6 => "invalid opcode",
        7 => "device not available",
        8 => "double fault",
        9 => "coprocessor segment overrun",
        10 => "invalid TSS",
        11 => "segment not present",
        12 => "stack-segment fault",
        13 => "general protection fault",
        14 => "page fault",
        16 => "x87 floating-point exception",
        17 => "alignment check",
        18 => "machine check",
        19 => "SIMD floating-point exception",
        20 => "virtualization exception",
        21 => "control protection exception",
        _ => "unknown",
    }
}

#[no_mangle]
pub extern "C" fn exception_handler(vector: u32, error: u32) -> ! {
    kprintln!();
    kprintln!("!!! CPU EXCEPTION {} ({}) error=0x{:x}", vector, exception_name(vector), error);
    if vector == 14 {
        let cr2: u32;
        unsafe { core::arch::asm!("mov {}, cr2", out(reg) cr2, options(nomem, nostack, preserves_flags)) };
        kprintln!("faulting address (CR2): 0x{:x}", cr2);
    }
    kprintln!("System halted.");
    crate::halt_loop()
}

/// Общий обработчик аппаратных прерываний (векторы 32..47).
#[no_mangle]
pub extern "C" fn irq_handler(vector: u32) {
    let irq = vector - 32;
    match irq {
        0 => pit::on_tick(),
        1 => keyboard::on_irq(),
        _ => {}
    }
    pic::send_eoi(irq as u8);
}
