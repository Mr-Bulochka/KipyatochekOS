// Драйвер ATA PIO (LBA28): определение дисков через IDENTIFY, чтение и запись
// секторов по 512 байт. Работает опросом, без прерываний.
// Поддерживаются оба канала (primary/secondary) и master/slave.

use crate::io::{inb, inw, outb, outw};
use crate::kprintln;

const BUS_PORTS: [u16; 2] = [0x1F0, 0x170];
const ALT_PORTS: [u16; 2] = [0x3F6, 0x376];

const STATUS_ERR: u8 = 0x01;
const STATUS_DRQ: u8 = 0x08;
const STATUS_DF: u8 = 0x20;
const STATUS_BSY: u8 = 0x80;

const CMD_READ_SECTORS: u8 = 0x20;
const CMD_WRITE_SECTORS: u8 = 0x30;
const CMD_FLUSH_CACHE: u8 = 0xE7;
const CMD_IDENTIFY: u8 = 0xEC;

#[derive(Clone, Copy)]
pub struct Drive {
    pub present: bool,
    pub model: [u8; 40],
    pub model_len: usize,
    pub sectors: u32,
}

impl Drive {
    const fn empty() -> Self {
        Self {
            present: false,
            model: [0; 40],
            model_len: 0,
            sectors: 0,
        }
    }

    pub fn model_str(&self) -> &str {
        unsafe { core::str::from_utf8_unchecked(&self.model[..self.model_len]) }
    }

    pub fn size_mb(&self) -> u32 {
        self.sectors / 2048
    }
}

static mut DRIVES: [Drive; 4] = [Drive::empty(); 4];

fn base(idx: usize) -> u16 {
    BUS_PORTS[idx / 2]
}

fn alt(idx: usize) -> u16 {
    ALT_PORTS[idx / 2]
}

fn is_master(idx: usize) -> bool {
    idx % 2 == 0
}

/// Задержка ~400 нс: четыре чтения альтернативного регистра статуса.
unsafe fn delay400(idx: usize) {
    for _ in 0..4 {
        let _ = inb(alt(idx));
    }
}

unsafe fn wait_not_busy(idx: usize) -> Result<(), &'static str> {
    let b = base(idx);
    for _ in 0..10_000_000 {
        let st = inb(b + 7);
        if st == 0xFF {
            return Err("drive not present");
        }
        if st & STATUS_BSY == 0 {
            return Ok(());
        }
    }
    Err("ATA busy timeout")
}

unsafe fn wait_drq(idx: usize) -> Result<(), &'static str> {
    let b = base(idx);
    for _ in 0..10_000_000 {
        let st = inb(b + 7);
        if st == 0xFF {
            return Err("drive not present");
        }
        if st & STATUS_BSY != 0 {
            continue;
        }
        if st & STATUS_ERR != 0 {
            return Err("ATA error");
        }
        if st & STATUS_DF != 0 {
            return Err("ATA device fault");
        }
        if st & STATUS_DRQ != 0 {
            return Ok(());
        }
    }
    Err("ATA timeout")
}

unsafe fn identify(idx: usize) -> Option<Drive> {
    let b = base(idx);
    let select = if is_master(idx) { 0xA0 } else { 0xB0 };
    outb(b + 6, select);
    delay400(idx);
    outb(b + 2, 0);
    outb(b + 3, 0);
    outb(b + 4, 0);
    outb(b + 5, 0);
    outb(b + 7, CMD_IDENTIFY);
    delay400(idx);

    let st = inb(b + 7);
    if st == 0 || st == 0xFF {
        return None;
    }
    if wait_not_busy(idx).is_err() {
        return None;
    }
    // У ATAPI в LBA mid/hi лежит сигнатура 0x14/0xEB — это не ATA-диск.
    if inb(b + 4) != 0 || inb(b + 5) != 0 {
        return None;
    }

    let mut ready = false;
    for _ in 0..2_000_000 {
        let s = inb(b + 7);
        if s == 0xFF {
            return None;
        }
        if s & STATUS_BSY != 0 {
            continue;
        }
        if s & STATUS_ERR != 0 {
            return None;
        }
        if s & STATUS_DRQ != 0 {
            ready = true;
            break;
        }
    }
    if !ready {
        return None;
    }

    let mut words = [0u16; 256];
    for w in words.iter_mut() {
        *w = inw(b);
    }

    // Модель — слова 27..46, байты в каждом слове в big-endian порядке.
    let mut model = [0u8; 40];
    for i in 0..20 {
        let w = words[27 + i];
        model[i * 2] = (w >> 8) as u8;
        model[i * 2 + 1] = (w & 0xFF) as u8;
    }
    let mut model_len = 40usize;
    while model_len > 0 && (model[model_len - 1] == b' ' || model[model_len - 1] == 0) {
        model_len -= 1;
    }

    let sectors = (words[60] as u32) | ((words[61] as u32) << 16);
    if sectors == 0 {
        return None;
    }

    Some(Drive {
        present: true,
        model,
        model_len,
        sectors,
    })
}

/// Определяет все ATA-диски на primary/secondary каналах.
pub fn init() {
    let mut found = 0usize;
    for idx in 0..4 {
        if let Some(d) = unsafe { identify(idx) } {
            unsafe {
                let drives = &mut *core::ptr::addr_of_mut!(DRIVES);
                drives[idx] = d;
            }
            found += 1;
            kprintln!(
                "ata: ide{} {}: {} ({} sectors, {} MiB, LBA28)",
                idx / 2,
                if is_master(idx) { "master" } else { "slave" },
                d.model_str(),
                d.sectors,
                d.size_mb()
            );
        }
    }
    if found == 0 {
        kprintln!("ata: no ATA drives found");
    }
}

pub fn count() -> usize {
    unsafe {
        let drives = &*core::ptr::addr_of!(DRIVES);
        drives.iter().filter(|d| d.present).count()
    }
}

pub fn get(idx: usize) -> Option<&'static Drive> {
    if idx >= 4 {
        return None;
    }
    unsafe {
        let drives = &*core::ptr::addr_of!(DRIVES);
        if drives[idx].present {
            Some(&drives[idx])
        } else {
            None
        }
    }
}

/// Индекс первого найденного диска (обычно 0 — primary master).
pub fn first_present() -> Option<usize> {
    for idx in 0..4 {
        if get(idx).is_some() {
            return Some(idx);
        }
    }
    None
}

pub fn drive_name(idx: usize) -> &'static str {
    match idx {
        0 => "ide0 master",
        1 => "ide0 slave",
        2 => "ide1 master",
        3 => "ide1 slave",
        _ => "?",
    }
}

fn check_drive(idx: usize) -> Result<&'static Drive, &'static str> {
    let d = get(idx).ok_or("no such drive")?;
    if d.sectors == 0 {
        return Err("drive has no sectors");
    }
    Ok(d)
}

/// Читает один сектор (512 байт) по LBA28.
pub fn read_sector(idx: usize, lba: u32, buf: &mut [u8; 512]) -> Result<(), &'static str> {
    let _ = check_drive(idx)?;
    if lba >= 0x1000_0000 {
        return Err("LBA out of LBA28 range");
    }
    unsafe {
        let b = base(idx);
        wait_not_busy(idx)?;
        let select = 0xE0 | (((lba >> 24) & 0x0F) as u8) | if is_master(idx) { 0 } else { 0x10 };
        outb(b + 6, select);
        delay400(idx);
        outb(b + 2, 1);
        outb(b + 3, (lba & 0xFF) as u8);
        outb(b + 4, ((lba >> 8) & 0xFF) as u8);
        outb(b + 5, ((lba >> 16) & 0xFF) as u8);
        outb(b + 7, CMD_READ_SECTORS);
        delay400(idx);
        wait_drq(idx)?;
        for i in 0..256 {
            let w = inw(b);
            buf[i * 2] = (w & 0xFF) as u8;
            buf[i * 2 + 1] = (w >> 8) as u8;
        }
        delay400(idx);
        let _ = wait_not_busy(idx);
    }
    Ok(())
}

/// Записывает один сектор (512 байт) по LBA28 и сбрасывает кэш диска.
pub fn write_sector(idx: usize, lba: u32, buf: &[u8; 512]) -> Result<(), &'static str> {
    let _ = check_drive(idx)?;
    if lba >= 0x1000_0000 {
        return Err("LBA out of LBA28 range");
    }
    unsafe {
        let b = base(idx);
        wait_not_busy(idx)?;
        let select = 0xE0 | (((lba >> 24) & 0x0F) as u8) | if is_master(idx) { 0 } else { 0x10 };
        outb(b + 6, select);
        delay400(idx);
        outb(b + 2, 1);
        outb(b + 3, (lba & 0xFF) as u8);
        outb(b + 4, ((lba >> 8) & 0xFF) as u8);
        outb(b + 5, ((lba >> 16) & 0xFF) as u8);
        outb(b + 7, CMD_WRITE_SECTORS);
        delay400(idx);
        wait_drq(idx)?;
        for i in 0..256 {
            let w = (buf[i * 2] as u16) | ((buf[i * 2 + 1] as u16) << 8);
            outw(b, w);
        }
        delay400(idx);
        wait_not_busy(idx)?;
        outb(b + 7, CMD_FLUSH_CACHE);
        delay400(idx);
        wait_not_busy(idx).map_err(|_| "ATA flush timeout")?;
    }
    Ok(())
}


