// Драйвер сетевой карты Intel e1000 (82540EM в QEMU).
// Работает через MMIO (BAR0) и опрос колец дескрипторов RX/TX.

use crate::memory;
use crate::pci::{self, PciDevice};

// Регистры e1000.
const REG_CTRL: u32 = 0x0000;
const REG_STATUS: u32 = 0x0008;
const REG_EERD: u32 = 0x0014;
const REG_ICR: u32 = 0x00C0;
const REG_IMC: u32 = 0x00D8;
const REG_RCTL: u32 = 0x0100;
const REG_TCTL: u32 = 0x0400;
const REG_TIPG: u32 = 0x0410;
const REG_RDBAL: u32 = 0x2800;
const REG_RDBAH: u32 = 0x2804;
const REG_RDLEN: u32 = 0x2808;
const REG_RDH: u32 = 0x2810;
const REG_RDT: u32 = 0x2818;
const REG_TDBAL: u32 = 0x3800;
const REG_TDBAH: u32 = 0x3804;
const REG_TDLEN: u32 = 0x3808;
const REG_TDH: u32 = 0x3810;
const REG_TDT: u32 = 0x3818;
const REG_MTA: u32 = 0x5200;
const REG_RAL: u32 = 0x5400;
const REG_RAH: u32 = 0x5404;

// Биты CTRL/STATUS.
const CTRL_LRST: u32 = 0x0000_0008;
const CTRL_ASDE: u32 = 0x0000_0020;
const CTRL_SLU: u32 = 0x0000_0040;
const CTRL_RST: u32 = 0x0400_0000;
const STATUS_LU: u32 = 0x0000_0002;

// Размеры колец и буферов кадров.
const RX_COUNT: usize = 64;
const TX_COUNT: usize = 64;
const BUF_SIZE: usize = 2048;
const MMIO_SIZE: u32 = 0x20000; // 128 КиБ регионов e1000

#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct RxDesc {
    addr: u64,
    length: u16,
    checksum: u16,
    status: u8,
    errors: u8,
    special: u16,
}

#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct TxDesc {
    addr: u64,
    length: u16,
    cso: u8,
    cmd: u8,
    status: u8,
    css: u8,
    special: u16,
}

#[repr(C, align(16))]
struct RxRing([RxDesc; RX_COUNT]);

#[repr(C, align(16))]
struct TxRing([TxDesc; TX_COUNT]);

#[repr(C, align(16))]
struct RxBuffers([[u8; BUF_SIZE]; RX_COUNT]);

#[repr(C, align(16))]
struct TxBuffers([[u8; BUF_SIZE]; TX_COUNT]);

static mut RX_RING: RxRing = RxRing(
    [RxDesc {
        addr: 0,
        length: 0,
        checksum: 0,
        status: 0,
        errors: 0,
        special: 0,
    }; RX_COUNT],
);

static mut TX_RING: TxRing = TxRing(
    [TxDesc {
        addr: 0,
        length: 0,
        cso: 0,
        cmd: 0,
        status: 0,
        css: 0,
        special: 0,
    }; TX_COUNT],
);

static mut RX_BUFS: RxBuffers = RxBuffers([[0; BUF_SIZE]; RX_COUNT]);
static mut TX_BUFS: TxBuffers = TxBuffers([[0; BUF_SIZE]; TX_COUNT]);

static mut MMIO_BASE: u32 = 0;
static mut MAC: [u8; 6] = [0; 6];
static mut LINK_UP: bool = false;
static mut INITIALIZED: bool = false;
static mut RX_CUR: usize = 0;
static mut TX_CUR: usize = 0;
static mut RX_PACKETS: u32 = 0;
static mut TX_PACKETS: u32 = 0;
static mut RX_ERRORS: u32 = 0;
static mut TX_ERRORS: u32 = 0;
static mut PCI_INFO: Option<PciDevice> = None;

#[inline]
unsafe fn reg_read(offset: u32) -> u32 {
    core::ptr::read_volatile((MMIO_BASE + offset) as *const u32)
}

#[inline]
unsafe fn reg_write(offset: u32, value: u32) {
    core::ptr::write_volatile((MMIO_BASE + offset) as *mut u32, value);
}

unsafe fn eeprom_read(addr: u8) -> u16 {
    reg_write(REG_EERD, ((addr as u32) << 8) | 1);
    for _ in 0..100_000 {
        let value = reg_read(REG_EERD);
        if value & (1 << 4) != 0 {
            return ((value >> 16) & 0xFFFF) as u16;
        }
    }
    0
}

/// Инициализирует e1000: находит карту на PCI, отображает MMIO, настраивает
/// кольца RX/TX и MAC-адрес. Возвращает false, если карта не найдена.
pub fn init() -> bool {
    unsafe {
        if INITIALIZED {
            return true;
        }
        let dev = match pci::find_e1000() {
            Some(d) => d,
            None => return false,
        };
        // BAR0 должен быть памятью (бит 0 = 0).
        if dev.bar0 & 1 != 0 {
            return false;
        }
        let phys = dev.bar0 & !0xF;
        if phys == 0 {
            return false;
        }
        pci::enable_bus_master(dev.bus, dev.dev, dev.func);
        let virt = memory::map_mmio(phys, MMIO_SIZE);
        if virt == 0 {
            return false;
        }
        MMIO_BASE = virt;
        PCI_INFO = Some(dev);

        // Сброс контроллера.
        let ctrl = reg_read(REG_CTRL);
        reg_write(REG_CTRL, ctrl | CTRL_RST);
        for _ in 0..1_000_000 {
            if reg_read(REG_CTRL) & CTRL_RST == 0 {
                break;
            }
        }

        // Прерывания не используем: драйвер опрашивает кольца.
        reg_write(REG_IMC, 0xFFFF_FFFF);
        let _ = reg_read(REG_ICR);

        // Поднимаем линк.
        let ctrl = reg_read(REG_CTRL);
        reg_write(REG_CTRL, (ctrl & !CTRL_LRST) | CTRL_SLU | CTRL_ASDE);

        // MAC-адрес: сначала RAL/RAH, если там пусто — из EEPROM.
        let ral = reg_read(REG_RAL);
        let rah = reg_read(REG_RAH);
        let mut mac = [0u8; 6];
        if ral != 0 && ral != 0xFFFF_FFFF {
            mac[0] = (ral & 0xFF) as u8;
            mac[1] = ((ral >> 8) & 0xFF) as u8;
            mac[2] = ((ral >> 16) & 0xFF) as u8;
            mac[3] = ((ral >> 24) & 0xFF) as u8;
            mac[4] = (rah & 0xFF) as u8;
            mac[5] = ((rah >> 8) & 0xFF) as u8;
        } else {
            let w0 = eeprom_read(0);
            let w1 = eeprom_read(1);
            let w2 = eeprom_read(2);
            mac[0] = (w0 & 0xFF) as u8;
            mac[1] = (w0 >> 8) as u8;
            mac[2] = (w1 & 0xFF) as u8;
            mac[3] = (w1 >> 8) as u8;
            mac[4] = (w2 & 0xFF) as u8;
            mac[5] = (w2 >> 8) as u8;
        }
        if mac == [0; 6] || mac == [0xFF; 6] {
            return false;
        }
        MAC = mac;

        // Приёмный фильтр: свой MAC + broadcast.
        reg_write(
            REG_RAL,
            u32::from_le_bytes([mac[0], mac[1], mac[2], mac[3]]),
        );
        reg_write(
            REG_RAH,
            u32::from_le_bytes([mac[4], mac[5], 0, 0]) | 0x8000_0000,
        );
        for i in 0..128u32 {
            reg_write(REG_MTA + i * 4, 0);
        }

        // Инициализация кольца приёма.
        let rx_ring = &mut *core::ptr::addr_of_mut!(RX_RING);
        let rx_bufs = &mut *core::ptr::addr_of_mut!(RX_BUFS);
        for i in 0..RX_COUNT {
            rx_ring.0[i] = RxDesc {
                addr: rx_bufs.0[i].as_ptr() as u64,
                length: 0,
                checksum: 0,
                status: 0,
                errors: 0,
                special: 0,
            };
        }
        // Инициализация кольца передачи.
        let tx_ring = &mut *core::ptr::addr_of_mut!(TX_RING);
        let tx_bufs = &mut *core::ptr::addr_of_mut!(TX_BUFS);
        for i in 0..TX_COUNT {
            tx_ring.0[i] = TxDesc {
                addr: tx_bufs.0[i].as_ptr() as u64,
                length: 0,
                cso: 0,
                cmd: 0,
                status: 0,
                css: 0,
                special: 0,
            };
        }

        let rx_ring_phys = rx_ring.0.as_ptr() as u32;
        let tx_ring_phys = tx_ring.0.as_ptr() as u32;
        reg_write(REG_RDBAL, rx_ring_phys);
        reg_write(REG_RDBAH, 0);
        reg_write(REG_RDLEN, (RX_COUNT * 16) as u32);
        reg_write(REG_RDH, 0);
        reg_write(REG_RDT, (RX_COUNT - 1) as u32);
        reg_write(REG_TDBAL, tx_ring_phys);
        reg_write(REG_TDBAH, 0);
        reg_write(REG_TDLEN, (TX_COUNT * 16) as u32);
        reg_write(REG_TDH, 0);
        reg_write(REG_TDT, 0);
        RX_CUR = 0;
        TX_CUR = 0;

        // Включаем передачу и приём.
        reg_write(REG_TIPG, 0x0060_200A);
        reg_write(REG_TCTL, 0x0004_00FA);
        reg_write(REG_RCTL, 0x0400_803E);

        // Ждём, пока линк станет активным.
        let mut status = reg_read(REG_STATUS);
        for _ in 0..1_000_000 {
            status = reg_read(REG_STATUS);
            if status & STATUS_LU != 0 {
                break;
            }
        }
        LINK_UP = status & STATUS_LU != 0;
        INITIALIZED = true;
        true
    }
}

/// Отправляет Ethernet-кадр (без FCS). Ждёт завершения передачи.
pub fn send_frame(frame: &[u8]) -> bool {
    unsafe {
        if !INITIALIZED || frame.is_empty() || frame.len() > 1514 {
            return false;
        }
        let idx = TX_CUR;
        let tx_bufs = &mut *core::ptr::addr_of_mut!(TX_BUFS);
        tx_bufs.0[idx][..frame.len()].copy_from_slice(frame);

        let tx_ring = &mut *core::ptr::addr_of_mut!(TX_RING);
        let desc_ptr = &mut tx_ring.0[idx] as *mut TxDesc;
        let desc = TxDesc {
            addr: tx_bufs.0[idx].as_ptr() as u64,
            length: frame.len() as u16,
            cso: 0,
            cmd: 0x0B, // EOP | IFCS | RS
            status: 0,
            css: 0,
            special: 0,
        };
        core::ptr::write_volatile(desc_ptr, desc);
        core::arch::asm!("mfence", options(nostack, preserves_flags));

        let next = (idx + 1) % TX_COUNT;
        reg_write(REG_TDT, next as u32);

        let start = crate::pit::ticks();
        loop {
            let status = core::ptr::read_volatile(core::ptr::addr_of!((*desc_ptr).status));
            if status & 0x01 != 0 {
                break;
            }
            if crate::pit::ticks().wrapping_sub(start) > 100 {
                TX_ERRORS = TX_ERRORS.wrapping_add(1);
                return false;
            }
        }
        TX_CUR = next;
        TX_PACKETS = TX_PACKETS.wrapping_add(1);
        true
    }
}

/// Забирает один принятый кадр из кольца RX. Возвращает длину кадра.
pub fn recv_frame(out: &mut [u8]) -> Option<usize> {
    unsafe {
        if !INITIALIZED {
            return None;
        }
        loop {
            let idx = RX_CUR;
            let rx_ring = &mut *core::ptr::addr_of_mut!(RX_RING);
            let desc_ptr = &mut rx_ring.0[idx] as *mut RxDesc;
            let status = core::ptr::read_volatile(core::ptr::addr_of!((*desc_ptr).status));
            if status & 0x01 == 0 {
                return None; // дескриптор ещё не заполнен
            }
            let len = core::ptr::read_volatile(core::ptr::addr_of!((*desc_ptr).length)) as usize;
            let errors = core::ptr::read_volatile(core::ptr::addr_of!((*desc_ptr).errors));
            let eop = status & 0x02 != 0;
            let n = len.min(BUF_SIZE).min(out.len());
            if errors == 0 && eop && n > 0 {
                let rx_bufs = &*core::ptr::addr_of!(RX_BUFS);
                out[..n].copy_from_slice(&rx_bufs.0[idx][..n]);
            }
            // Освобождаем дескриптор и возвращаем его карте.
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*desc_ptr).status), 0);
            core::ptr::write_volatile(core::ptr::addr_of_mut!((*desc_ptr).errors), 0);
            reg_write(REG_RDT, idx as u32);
            RX_CUR = (idx + 1) % RX_COUNT;
            if errors != 0 || !eop || n == 0 {
                RX_ERRORS = RX_ERRORS.wrapping_add(1);
                continue;
            }
            RX_PACKETS = RX_PACKETS.wrapping_add(1);
            return Some(n);
        }
    }
}

#[derive(Clone, Copy)]
pub struct E1000Stats {
    pub rx_packets: u32,
    pub tx_packets: u32,
    pub rx_errors: u32,
    pub tx_errors: u32,
}

pub fn stats() -> E1000Stats {
    unsafe {
        E1000Stats {
            rx_packets: *core::ptr::addr_of!(RX_PACKETS),
            tx_packets: *core::ptr::addr_of!(TX_PACKETS),
            rx_errors: *core::ptr::addr_of!(RX_ERRORS),
            tx_errors: *core::ptr::addr_of!(TX_ERRORS),
        }
    }
}

pub fn mac() -> [u8; 6] {
    unsafe { *core::ptr::addr_of!(MAC) }
}

pub fn link_up() -> bool {
    unsafe { *core::ptr::addr_of!(LINK_UP) }
}

pub fn pci_info() -> Option<PciDevice> {
    unsafe { *core::ptr::addr_of!(PCI_INFO) }
}
