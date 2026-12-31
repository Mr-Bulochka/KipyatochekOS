// ACPI: поиск RSDP/RSDT/FADT/DSDT, разбор _S5, выключение и перезагрузка
// через ACPI-регистры (без привязки к портам конкретной ВМ).

use crate::io::{outb, outw};
use crate::memory;
use crate::{kprintln, oprintln};

const MAX_TABLES: usize = 16;

#[derive(Clone, Copy)]
struct TableRef {
    sig: [u8; 4],
    addr: u32,
}

const EMPTY_TABLE: TableRef = TableRef {
    sig: [0; 4],
    addr: 0,
};

struct AcpiInfo {
    found: bool,
    rsdp: u32,
    revision: u8,
    oem: [u8; 6],
    rsdt: u32,
    fadt: u32,
    dsdt: u32,
    dsdt_len: u32,
    pm1a_cnt: u16,
    pm1b_cnt: u16,
    reset_space: u8,
    reset_addr: u32,
    reset_value: u8,
    slp_typa: u8,
    slp_typb: u8,
    has_s5: bool,
    table_count: usize,
    tables: [TableRef; MAX_TABLES],
}

const EMPTY_INFO: AcpiInfo = AcpiInfo {
    found: false,
    rsdp: 0,
    revision: 0,
    oem: [0; 6],
    rsdt: 0,
    fadt: 0,
    dsdt: 0,
    dsdt_len: 0,
    pm1a_cnt: 0,
    pm1b_cnt: 0,
    reset_space: 0,
    reset_addr: 0,
    reset_value: 0,
    slp_typa: 0,
    slp_typb: 0,
    has_s5: false,
    table_count: 0,
    tables: [EMPTY_TABLE; MAX_TABLES],
};

static mut INFO: AcpiInfo = EMPTY_INFO;

fn rd16(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

fn rd32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn checksum(data: &[u8]) -> u8 {
    let mut sum = 0u8;
    for &b in data {
        sum = sum.wrapping_add(b);
    }
    sum
}

fn read_phys_bytes(phys: u32, len: usize) -> Option<&'static [u8]> {
    let va = memory::map_phys_window(phys, len as u32)?;
    Some(unsafe { core::slice::from_raw_parts(va as *const u8, len) })
}

/// Копирует заголовок таблицы (36 байт) из физической памяти.
fn read_header(phys: u32) -> Option<([u8; 4], u32, u8)> {
    let s = read_phys_bytes(phys, 36)?;
    let mut sig = [0u8; 4];
    sig.copy_from_slice(&s[0..4]);
    let len = rd32(s, 4);
    let rev = s[8];
    Some((sig, len, rev))
}

fn scan_for_rsdp(start: u32, len: u32) -> Option<u32> {
    let mut addr = start;
    let end = start.saturating_add(len);
    while addr + 20 <= end {
        let ok = unsafe {
            let p = addr as *const u8;
            let mut sig = [0u8; 8];
            for i in 0..8 {
                sig[i] = core::ptr::read_volatile(p.add(i));
            }
            if &sig == b"RSD PTR " {
                let mut sum = 0u8;
                for i in 0..20 {
                    sum = sum.wrapping_add(core::ptr::read_volatile(p.add(i)));
                }
                sum == 0
            } else {
                false
            }
        };
        if ok {
            return Some(addr);
        }
        addr += 16;
    }
    None
}

fn find_rsdp() -> Option<u32> {
    // 1) EBDA: указатель в 0x40E (сегмент), сканируем первый килобайт EBDA.
    let ebda = unsafe { rd16(&[
        core::ptr::read_volatile(0x40E as *const u8),
        core::ptr::read_volatile(0x40F as *const u8),
    ], 0) as u32 }
        << 4;
    if ebda >= 0x80000 && ebda < 0xA0000 {
        if let Some(a) = scan_for_rsdp(ebda, 1024) {
            return Some(a);
        }
    }
    // 2) Область BIOS ROM 0xE0000..0x100000.
    scan_for_rsdp(0xE0000, 0x20000)
}

fn parse_s5(data: &[u8]) -> Option<(u8, u8)> {
    let mut pos = None;
    let mut i = 0usize;
    while i + 4 <= data.len() {
        if &data[i..i + 4] == b"_S5_" {
            pos = Some(i);
            break;
        }
        i += 1;
    }
    let p = pos?;
    let mut i = p + 4;
    let mut found_pkg = false;
    for k in 0..12usize {
        if i + k < data.len() && data[i + k] == 0x12 {
            i += k;
            found_pkg = true;
            break;
        }
    }
    if !found_pkg {
        return None;
    }
    i += 1; // PackageOp
    if i >= data.len() {
        return None;
    }
    let lead = data[i];
    let plen_bytes = if lead & 0xC0 == 0 {
        1
    } else if lead & 0xC0 == 0x40 {
        2
    } else if lead & 0xC0 == 0x80 {
        3
    } else {
        4
    };
    i += plen_bytes;
    if i >= data.len() {
        return None;
    }
    i += 1; // NumElements
    let mut vals = [0u8; 2];
    for v in 0..2 {
        if i >= data.len() {
            return None;
        }
        let op = data[i];
        match op {
            0x00 => {
                vals[v] = 0;
                i += 1;
            }
            0x01 => {
                vals[v] = 1;
                i += 1;
            }
            0xFF => {
                vals[v] = 0xFF;
                i += 1;
            }
            0x0A => {
                if i + 1 >= data.len() {
                    return None;
                }
                vals[v] = data[i + 1];
                i += 2;
            }
            0x0B => {
                if i + 2 >= data.len() {
                    return None;
                }
                vals[v] = rd16(data, i + 1) as u8;
                i += 3;
            }
            _ => return None,
        }
    }
    Some((vals[0], vals[1]))
}

pub fn init() {
    let info = unsafe { &mut *core::ptr::addr_of_mut!(INFO) };
    *info = EMPTY_INFO;
    let rsdp = match find_rsdp() {
        Some(a) => a,
        None => {
            kprintln!("acpi: RSDP not found");
            return;
        }
    };
    let rsdp_bytes = match read_phys_bytes(rsdp, 20) {
        Some(b) => b,
        None => return,
    };
    let revision = rsdp_bytes[15];
    let rsdt = rd32(rsdp_bytes, 16);
    info.rsdp = rsdp;
    info.revision = revision;
    info.rsdt = rsdt;
    for i in 0..6 {
        info.oem[i] = rsdp_bytes[9 + i];
    }
    let (sig, rsdt_len, _) = match read_header(rsdt) {
        Some(h) => h,
        None => {
            kprintln!("acpi: cannot read RSDT at 0x{:08x}", rsdt);
            return;
        }
    };
    if &sig != b"RSDT" {
        kprintln!("acpi: bad RSDT signature at 0x{:08x}", rsdt);
        return;
    }
    let map_len = (rsdt_len as usize).min(65536);
    let rsdt_data = match read_phys_bytes(rsdt, map_len) {
        Some(d) => d,
        None => return,
    };
    let mut entries = [0u32; 64];
    let mut n_entries = 0usize;
    let count = (map_len.saturating_sub(36)) / 4;
    for i in 0..count {
        if n_entries >= entries.len() {
            break;
        }
        entries[n_entries] = rd32(rsdt_data, 36 + i * 4);
        n_entries += 1;
    }
    let mut fadt_addr = 0u32;
    let mut dsdt_addr = 0u32;
    let mut table_count = 0usize;
    for idx in 0..n_entries {
        let addr = entries[idx];
        if addr == 0 {
            continue;
        }
        let (tsig, tlen, _) = match read_header(addr) {
            Some(h) => h,
            None => continue,
        };
        if table_count < MAX_TABLES {
            info.tables[table_count] = TableRef { sig: tsig, addr };
            table_count += 1;
        }
        if &tsig == b"FACP" && fadt_addr == 0 {
            fadt_addr = addr;
            let flen = (tlen as usize).clamp(116, 512);
            if let Some(fd) = read_phys_bytes(addr, flen) {
                info.pm1a_cnt = rd16(fd, 64);
                info.pm1b_cnt = rd16(fd, 68);
                dsdt_addr = rd32(fd, 40);
                if flen >= 128 {
                    info.reset_space = fd[116];
                    info.reset_addr = rd32(fd, 120);
                    info.reset_value = fd[128.min(flen - 1)];
                }
            }
        }
    }
    info.table_count = table_count;
    info.fadt = fadt_addr;
    info.dsdt = dsdt_addr;
    if dsdt_addr != 0 {
        if let Some((_, dlen, _)) = read_header(dsdt_addr) {
            info.dsdt_len = dlen;
            let mlen = (dlen as usize).min(512 * 1024);
            if let Some(dd) = read_phys_bytes(dsdt_addr, mlen) {
                if let Some((a, b)) = parse_s5(dd) {
                    info.slp_typa = a;
                    info.slp_typb = b;
                    info.has_s5 = true;
                }
            }
        }
    }
    info.found = true;
    kprintln!(
        "acpi: RSDP 0x{:x} rev {} RSDT 0x{:x} FACP 0x{:x} DSDT 0x{:x} ({} tables)",
        info.rsdp,
        info.revision,
        info.rsdt,
        info.fadt,
        info.dsdt,
        info.table_count
    );
    kprintln!(
        "acpi: PM1a_CNT=0x{:x} PM1b_CNT=0x{:x} SLP_TYP={} reset={}:0x{:x}/0x{:x}",
        info.pm1a_cnt,
        info.pm1b_cnt,
        if info.has_s5 { info.slp_typa as u32 } else { 0xFFFF },
        info.reset_space,
        info.reset_addr,
        info.reset_value
    );
}

pub fn is_found() -> bool {
    unsafe { (*core::ptr::addr_of!(INFO)).found }
}

pub fn print_info() -> i32 {
    let info = unsafe { &*core::ptr::addr_of!(INFO) };
    if !info.found {
        oprintln!("ACPI: not found");
        return 1;
    }
    let mut oem = [0u8; 6];
    oem.copy_from_slice(&info.oem);
    let oem_str = unsafe { core::str::from_utf8_unchecked(&oem) };
    oprintln!("ACPI: found");
    oprintln!("  RSDP: 0x{:08x} (revision {})", info.rsdp, info.revision);
    oprintln!("  OEM:  {}", oem_str.trim());
    oprintln!("  RSDT: 0x{:08x}", info.rsdt);
    oprintln!("  FADT: 0x{:08x}", info.fadt);
    oprintln!("  DSDT: 0x{:08x} ({} bytes)", info.dsdt, info.dsdt_len);
    oprintln!(
        "  PM1a_CNT_BLK: 0x{:04x}, PM1b_CNT_BLK: 0x{:04x}",
        info.pm1a_cnt, info.pm1b_cnt
    );
    if info.has_s5 {
        oprintln!(
            "  _S5: SLP_TYPa={} SLP_TYPb={} (shutdown value 0x{:04x})",
            info.slp_typa,
            info.slp_typb,
            ((info.slp_typa as u16) << 10) | 0x2000
        );
    } else {
        oprintln!("  _S5: not found in DSDT");
    }
    oprintln!(
        "  reset register: space {} addr 0x{:08x} value 0x{:02x}",
        info.reset_space, info.reset_addr, info.reset_value
    );
    oprintln!("  tables ({}):", info.table_count);
    for i in 0..info.table_count {
        let t = info.tables[i];
        let s = unsafe { core::str::from_utf8_unchecked(&t.sig) };
        oprintln!("    {} @ 0x{:08x}", s.trim(), t.addr);
    }
    0
}

/// Выключает питание через ACPI PM1a/PM1b_CNT. Возвращает true, если запись сделана.
pub fn poweroff() -> bool {
    let info = unsafe { &*core::ptr::addr_of!(INFO) };
    if !info.found || info.pm1a_cnt == 0 || !info.has_s5 {
        return false;
    }
    let val_a = ((info.slp_typa as u16) << 10) | 0x2000;
    unsafe {
        outw(info.pm1a_cnt, val_a);
        if info.pm1b_cnt != 0 {
            let val_b = ((info.slp_typb as u16) << 10) | 0x2000;
            outw(info.pm1b_cnt, val_b);
        }
    }
    true
}

/// Перезагрузка через ACPI reset register / контроллер клавиатуры / 0xCF9.
pub fn reboot() -> bool {
    let info = unsafe { &*core::ptr::addr_of!(INFO) };
    if info.found && info.reset_addr != 0 && info.reset_space == 1 {
        unsafe {
            outb(info.reset_addr as u16, info.reset_value);
        }
        return true;
    }
    // Keyboard controller pulse reset line.
    unsafe {
        outb(0x64, 0xFE);
    }
    true
}
