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

// Отдельная таблица страниц для MMIO-устройств (BAR PCI).
// Виртуальный адрес 0xE0000000 не пересекается с identity map 0..64 МиБ.
const MMIO_VIRT_BASE: u32 = 0xE000_0000;
const MMIO_PDE_INDEX: usize = (MMIO_VIRT_BASE >> 22) as usize;
const MMIO_MAX_PAGES: usize = 64; // до 256 КиБ MMIO

#[repr(C, align(4096))]
struct MmioPageTable([u32; 1024]);

static mut MMIO_PT: MmioPageTable = MmioPageTable([0; 1024]);

// Окно для временного отображения физических страниц (ACPI-таблицы и т.п.).
pub const PHYS_WINDOW_VIRT_BASE: u32 = 0xE100_0000;
const PHYS_WINDOW_PDE_INDEX: usize = (PHYS_WINDOW_VIRT_BASE >> 22) as usize;
const PHYS_WINDOW_MAX_PAGES: usize = 256; // до 1 МиБ

#[repr(C, align(4096))]
struct PhysWindowPt([u32; 1024]);

static mut PHYS_WINDOW_PT: PhysWindowPt = PhysWindowPt([0; 1024]);

// Линейный фреймбуфер VBE (до 4 МиБ: 1024x768x32 = 3 МиБ).
pub const FB_VIRT_BASE: u32 = 0xE200_0000;
const FB_PDE_INDEX: usize = (FB_VIRT_BASE >> 22) as usize;
const FB_MAX_PAGES: usize = 1024;

#[repr(C, align(4096))]
struct FbPageTable([u32; 1024]);

static mut FB_PT: FbPageTable = FbPageTable([0; 1024]);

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

/// Отображает физический диапазон MMIO (BAR устройства) по адресу 0xE0000000.
/// Страницы помечаются как uncached (PCD/PWT). Возвращает виртуальный адрес
/// или 0, если размер слишком велик.
pub fn map_mmio(phys: u32, size: u32) -> u32 {
    let pages = ((size as usize) + PAGE_SIZE - 1) / PAGE_SIZE;
    if pages == 0 || pages > MMIO_MAX_PAGES {
        return 0;
    }
    let phys_base = phys & !0xFFF;
    unsafe {
        let pt = &mut *core::ptr::addr_of_mut!(MMIO_PT);
        for i in 0..pages {
            let page_phys = phys_base.wrapping_add((i as u32) * PAGE_SIZE as u32);
            // present + writable + PWT + PCD (MMIO нельзя кэшировать)
            pt.0[i] = page_phys | 0x1B;
        }
        let dir = &mut *core::ptr::addr_of_mut!(PAGE_DIR);
        dir.0[MMIO_PDE_INDEX] = (pt.0.as_ptr() as u32) | 0x03;
        for i in 0..pages {
            let va = MMIO_VIRT_BASE + (i as u32) * PAGE_SIZE as u32;
            core::arch::asm!("invlpg [{}]", in(reg) va, options(nostack, preserves_flags));
        }
    }
    MMIO_VIRT_BASE + (phys & 0xFFF)
}

/// Отображает физический диапазон в окно 0xE1000000 и возвращает виртуальный
/// адрес, соответствующий началу диапазона (с сохранением смещения в странице).
pub fn map_phys_window(phys: u32, size: u32) -> Option<u32> {
    let pages = ((size as usize) + (phys as usize & 0xFFF) + PAGE_SIZE - 1) / PAGE_SIZE;
    if pages == 0 || pages > PHYS_WINDOW_MAX_PAGES {
        return None;
    }
    let phys_base = phys & !0xFFF;
    unsafe {
        let pt = &mut *core::ptr::addr_of_mut!(PHYS_WINDOW_PT);
        for i in 0..pages {
            let page_phys = phys_base.wrapping_add((i as u32) * PAGE_SIZE as u32);
            pt.0[i] = page_phys | 0x03; // present + writable, supervisor
        }
        for i in pages..PHYS_WINDOW_MAX_PAGES.min(1024) {
            pt.0[i] = 0;
        }
        let dir = &mut *core::ptr::addr_of_mut!(PAGE_DIR);
        dir.0[PHYS_WINDOW_PDE_INDEX] = (pt.0.as_ptr() as u32) | 0x03;
        for i in 0..pages {
            let va = PHYS_WINDOW_VIRT_BASE + (i as u32) * PAGE_SIZE as u32;
            core::arch::asm!("invlpg [{}]", in(reg) va, options(nostack, preserves_flags));
        }
    }
    Some(PHYS_WINDOW_VIRT_BASE + (phys & 0xFFF))
}

/// Отображает линейный фреймбуфер (LFB) VBE в ядре по адресу 0xE2000000
/// (uncached, supervisor-only). Возвращает виртуальный адрес начала LFB.
pub fn map_framebuffer(phys: u32, size: u32) -> Option<u32> {
    let pages = ((size as usize) + (phys as usize & 0xFFF) + PAGE_SIZE - 1) / PAGE_SIZE;
    if pages == 0 || pages > FB_MAX_PAGES {
        return None;
    }
    let phys_base = phys & !0xFFF;
    unsafe {
        let pt = &mut *core::ptr::addr_of_mut!(FB_PT);
        for i in 0..pages {
            let page_phys = phys_base.wrapping_add((i as u32) * PAGE_SIZE as u32);
            pt.0[i] = page_phys | 0x1B; // present + writable + PWT + PCD
        }
        for i in pages..FB_MAX_PAGES {
            pt.0[i] = 0;
        }
        let dir = &mut *core::ptr::addr_of_mut!(PAGE_DIR);
        dir.0[FB_PDE_INDEX] = (pt.0.as_ptr() as u32) | 0x03;
        for i in 0..pages {
            let va = FB_VIRT_BASE + (i as u32) * PAGE_SIZE as u32;
            core::arch::asm!("invlpg [{}]", in(reg) va, options(nostack, preserves_flags));
        }
    }
    Some(FB_VIRT_BASE + (phys & 0xFFF))
}

pub fn paging_enabled() -> bool {
    unsafe { *core::ptr::addr_of!(PAGING_ON) }
}

/// Физический адрес (он же виртуальный в identity map) каталога страниц ядра.
pub fn kernel_page_dir() -> u32 {
    core::ptr::addr_of!(PAGE_DIR) as u32
}

/// Загружает CR3: переключает адресное пространство.
pub fn switch_page_dir(phys: u32) {
    unsafe {
        core::arch::asm!(
            "mov cr3, {}",
            in(reg) phys,
            options(nostack, preserves_flags)
        );
    }
}

/// Копирует в пользовательский каталог страниц записи ядра (0..64 МиБ).
/// Они остаются supervisor-only (U/S = 0), поэтому ring 3 их не видит.
pub fn copy_kernel_pdes(dst: &mut [u32; 1024]) {
    unsafe {
        let dir = &*core::ptr::addr_of!(PAGE_DIR);
        for i in 0..1024 {
            // Копируем только supervisor-отображения ядра (identity map, MMIO,
            // окно физических страниц). Пользовательские PDE создаются отдельно.
            let pde = dir.0[i];
            if pde & 1 != 0 && pde & 0x04 == 0 {
                dst[i] = pde;
            } else {
                dst[i] = 0;
            }
        }
    }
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
