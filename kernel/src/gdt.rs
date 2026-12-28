// GDT с сегментами ring 3 и TSS для перехода ring 3 -> ring 0 по прерыванию.

use core::arch::global_asm;

pub const KERNEL_CODE: u16 = 0x08;
pub const KERNEL_DATA: u16 = 0x10;
pub const USER_CODE: u16 = 0x1B; // селектор 0x18 с RPL 3
pub const USER_DATA: u16 = 0x23; // селектор 0x20 с RPL 3
pub const TSS_SEL: u16 = 0x28;

/// 32-битный TSS (104 байта). Нужен только для esp0/ss0 при переходе в ring 0.
#[repr(C, packed)]
pub struct Tss {
    prev_tss: u32,
    esp0: u32,
    ss0: u32,
    esp1: u32,
    ss1: u32,
    esp2: u32,
    ss2: u32,
    cr3: u32,
    eip: u32,
    eflags: u32,
    eax: u32,
    ecx: u32,
    edx: u32,
    ebx: u32,
    esp: u32,
    ebp: u32,
    esi: u32,
    edi: u32,
    es: u32,
    cs: u32,
    ss: u32,
    ds: u32,
    fs: u32,
    gs: u32,
    ldt: u32,
    trap: u16,
    iomap_base: u16,
}

const ZERO_TSS: Tss = Tss {
    prev_tss: 0,
    esp0: 0,
    ss0: 0,
    esp1: 0,
    ss1: 0,
    esp2: 0,
    ss2: 0,
    cr3: 0,
    eip: 0,
    eflags: 0,
    eax: 0,
    ecx: 0,
    edx: 0,
    ebx: 0,
    esp: 0,
    ebp: 0,
    esi: 0,
    edi: 0,
    es: 0,
    cs: 0,
    ss: 0,
    ds: 0,
    fs: 0,
    gs: 0,
    ldt: 0,
    trap: 0,
    iomap_base: 0,
};

static mut TSS: Tss = ZERO_TSS;
static mut GDT: [u64; 6] = [0; 6];

#[repr(C, packed)]
struct Gdtr {
    limit: u16,
    base: u32,
}

global_asm!(
    r#"
.att_syntax prefix
.section .text
.code32

// void gdt_flush(const Gdtr *desc): загружает GDT, сегменты и TSS.
.global gdt_flush
gdt_flush:
    mov 4(%esp), %eax
    lgdt (%eax)
    mov $0x10, %ax
    mov %ax, %ds
    mov %ax, %es
    mov %ax, %fs
    mov %ax, %gs
    mov %ax, %ss
    ljmp $0x08, $1f
1:
    mov $0x28, %ax
    ltr %ax
    ret
"#
);

extern "C" {
    fn gdt_flush(desc: *const Gdtr);
}

/// Собирает 8-байтовый дескриптор GDT.
fn make_desc(base: u32, limit: u32, access: u8, flags: u8) -> u64 {
    let mut d = 0u64;
    d |= (limit & 0xFFFF) as u64;
    d |= ((base & 0x00FF_FFFF) as u64) << 16;
    d |= (access as u64) << 40;
    d |= (((limit >> 16) & 0x0F) as u64) << 48;
    d |= ((flags & 0x0F) as u64) << 52;
    d |= (((base >> 24) & 0xFF) as u64) << 56;
    d
}

/// Загружает новую GDT (ring 0/3 + TSS) и регистр TR.
pub fn init() {
    unsafe {
        let tss = &mut *core::ptr::addr_of_mut!(TSS);
        *tss = ZERO_TSS;
        tss.ss0 = KERNEL_DATA as u32;
        tss.esp0 = 0;
        // iomap_base за пределами лимита TSS: битмапа ввода-вывода нет,
        // поэтому in/out из ring 3 вызывают #GP.
        tss.iomap_base = core::mem::size_of::<Tss>() as u16;

        let gdt = &mut *core::ptr::addr_of_mut!(GDT);
        gdt[0] = 0;
        gdt[1] = make_desc(0, 0xFFFFF, 0x9A, 0xC); // kernel code
        gdt[2] = make_desc(0, 0xFFFFF, 0x92, 0xC); // kernel data
        gdt[3] = make_desc(0, 0xFFFFF, 0xFA, 0xC); // user code (DPL 3)
        gdt[4] = make_desc(0, 0xFFFFF, 0xF2, 0xC); // user data (DPL 3)
        let tss_base = tss as *const Tss as u32;
        let tss_limit = (core::mem::size_of::<Tss>() - 1) as u32;
        gdt[5] = make_desc(tss_base, tss_limit, 0x89, 0x0); // 32-bit TSS

        let desc = Gdtr {
            limit: (core::mem::size_of::<[u64; 6]>() - 1) as u16,
            base: gdt.as_ptr() as u32,
        };
        gdt_flush(&desc);
    }
}

/// Задаёт стек ядра (esp0), на который CPU переключится при входе из ring 3.
pub fn set_kernel_stack(esp0: u32) {
    unsafe {
        let tss = &mut *core::ptr::addr_of_mut!(TSS);
        tss.esp0 = esp0;
    }
}
