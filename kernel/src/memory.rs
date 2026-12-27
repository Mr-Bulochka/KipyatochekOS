use core::ptr::read_volatile;

const PAGE_SIZE: usize = 4096;
// 16 таблиц по 1024 записи = 16 * 4 МиБ = 64 МиБ identity-отображения.
const PAGE_TABLES: usize = 16;
const MAPPED_MB: u32 = (PAGE_TABLES * 4) as u32;

#[repr(C, align(4096))]
#[derive(Clone, Copy)]
struct PageDirectory([u32; 1024]);

#[repr(C, align(4096))]
#[derive(Clone, Copy)]
struct PageTable([u32; 1024]);

static mut PAGE_DIR: PageDirectory = PageDirectory([0; 1024]);
static mut PAGE_TABLES_DATA: [PageTable; PAGE_TABLES] = [PageTable([0; 1024]); PAGE_TABLES];

static mut TOTAL_KB: u32 = 0;
static mut PAGING_ON: bool = false;

/// Включает страничную адресацию: identity map 0..64 МиБ страницами по 4 КиБ.
/// Также читает размер памяти из multiboot info (поля mem_lower/mem_upper).
pub fn init(magic: u32, info: u32) {
    unsafe {
        // multiboot1: magic 0x2BADB002, flags по info+0, mem_lower по info+4, mem_upper по info+8.
        if magic == 0x2BAD_B002 && info != 0 {
            let flags = read_volatile(info as *const u32);
            if flags & 1 != 0 {
                let lower = read_volatile((info + 4) as *const u32);
                let upper = read_volatile((info + 8) as *const u32);
                TOTAL_KB = lower.saturating_add(upper);
            }
        }

        let dir = &mut *core::ptr::addr_of_mut!(PAGE_DIR);
        let tables = &mut *core::ptr::addr_of_mut!(PAGE_TABLES_DATA);
        for t in 0..PAGE_TABLES {
            for p in 0..1024 {
                let phys = (t * 1024 + p) * PAGE_SIZE;
                tables[t].0[p] = (phys as u32) | 0x03; // present + writable
            }
            dir.0[t] = (tables[t].0.as_ptr() as u32) | 0x03;
        }

        let dir_addr = dir.0.as_ptr() as u32;
        core::arch::asm!(
            "mov cr3, {}",
            in(reg) dir_addr,
            options(nostack, preserves_flags)
        );
        let mut cr0: u32;
        core::arch::asm!("mov {}, cr0", out(reg) cr0, options(nomem, nostack, preserves_flags));
        cr0 |= 0x8001_0000; // PG (бит 31) + WP (бит 16)
        core::arch::asm!("mov cr0, {}", in(reg) cr0, options(nostack, preserves_flags));
        PAGING_ON = true;
    }
}

pub fn paging_enabled() -> bool {
    unsafe { *core::ptr::addr_of!(PAGING_ON) }
}

pub fn total_kb() -> u32 {
    unsafe { *core::ptr::addr_of!(TOTAL_KB) }
}

pub fn total_mb() -> u32 {
    total_kb() / 1024
}

pub fn mapped_mb() -> u32 {
    MAPPED_MB
}
