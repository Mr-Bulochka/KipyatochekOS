// Доступ к конфигурационному пространству PCI через механизм #1
// (порты 0xCF8/0xCFC) и поиск сетевой карты Intel e1000.

use crate::io::{inl, outl};

const CONFIG_ADDR: u16 = 0xCF8;
const CONFIG_DATA: u16 = 0xCFC;

#[derive(Clone, Copy)]
pub struct PciDevice {
    pub bus: u8,
    pub dev: u8,
    pub func: u8,
    pub vendor: u16,
    pub device: u16,
    pub bar0: u32,
}

fn config_addr(bus: u8, dev: u8, func: u8, offset: u8) -> u32 {
    0x8000_0000
        | ((bus as u32) << 16)
        | ((dev as u32) << 11)
        | ((func as u32) << 8)
        | ((offset as u32) & 0xFC)
}

pub unsafe fn read32(bus: u8, dev: u8, func: u8, offset: u8) -> u32 {
    outl(CONFIG_ADDR, config_addr(bus, dev, func, offset));
    inl(CONFIG_DATA)
}

pub unsafe fn write32(bus: u8, dev: u8, func: u8, offset: u8, value: u32) {
    outl(CONFIG_ADDR, config_addr(bus, dev, func, offset));
    outl(CONFIG_DATA, value);
}

/// Включает доступ к памяти (bit 1) и bus mastering (bit 2) для устройства.
pub unsafe fn enable_bus_master(bus: u8, dev: u8, func: u8) {
    let cmd = read32(bus, dev, func, 0x04);
    write32(bus, dev, func, 0x04, cmd | 0x0006);
}

/// Ищет e1000 на шине 0. Поддерживаются 82540EM (0x100E, QEMU по умолчанию),
/// 82574L (0x10D3) и близкие модели Intel.
pub fn find_e1000() -> Option<PciDevice> {
    for dev in 0..32u8 {
        for func in 0..8u8 {
            let id = unsafe { read32(0, dev, func, 0x00) };
            let vendor = (id & 0xFFFF) as u16;
            let device = (id >> 16) as u16;
            if vendor == 0xFFFF {
                if func == 0 {
                    break; // устройства нет
                }
                continue;
            }
            if vendor == 0x8086 && is_e1000(device) {
                let bar0 = unsafe { read32(0, dev, func, 0x10) };
                return Some(PciDevice {
                    bus: 0,
                    dev,
                    func,
                    vendor,
                    device,
                    bar0,
                });
            }
        }
    }
    None
}

/// Ищет VGA-совместимое устройство с memory BAR0 (QEMU std VGA: 1234:1111).
pub fn find_vga() -> Option<PciDevice> {
    for dev in 0..32u8 {
        for func in 0..8u8 {
            let id = unsafe { read32(0, dev, func, 0x00) };
            let vendor = (id & 0xFFFF) as u16;
            let device = (id >> 16) as u16;
            if vendor == 0xFFFF {
                if func == 0 {
                    break;
                }
                continue;
            }
            let class = unsafe { read32(0, dev, func, 0x08) };
            let base_class = (class >> 24) & 0xFF;
            if base_class == 0x03 {
                let bar0 = unsafe { read32(0, dev, func, 0x10) };
                if bar0 & 1 == 0 && bar0 & !0xF != 0 {
                    unsafe {
                        enable_bus_master(0, dev, func);
                    }
                    return Some(PciDevice {
                        bus: 0,
                        dev,
                        func,
                        vendor,
                        device,
                        bar0,
                    });
                }
            }
        }
    }
    None
}

fn is_e1000(device: u16) -> bool {
    matches!(
        device,
        0x100E // 82540EM (QEMU e1000)
            | 0x100F // 82545EM
            | 0x10D3 // 82574L (e1000e)
            | 0x1004 // 82543GC
            | 0x1015 // 82540EP
            | 0x1026 // 82545GM
            | 0x1027 // 82545GM
            | 0x1028 // 82545GM
    )
}
