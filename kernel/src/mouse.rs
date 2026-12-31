// PS/2-мышь (порт 0x60/0x64, IRQ12): пакеты 3 байта, кнопки и относительные
// перемещения; координаты и клики передаются в gfx.

use crate::gfx;
use crate::io::{inb, outb};

const PS2_DATA: u16 = 0x60;
const PS2_STATUS: u16 = 0x64;
const PS2_CMD: u16 = 0x64;

static mut INITIALIZED: bool = false;
static mut PACKET: [u8; 3] = [0; 3];
static mut IDX: usize = 0;
static mut PREV_BUTTONS: u8 = 0;

fn wait_write() {
    for _ in 0..200_000 {
        unsafe {
            if inb(PS2_STATUS) & 0x02 == 0 {
                return;
            }
        }
    }
}

fn wait_read() -> bool {
    for _ in 0..200_000 {
        unsafe {
            if inb(PS2_STATUS) & 0x01 != 0 {
                return true;
            }
        }
    }
    false
}

fn ctrl_cmd(cmd: u8) {
    wait_write();
    unsafe {
        outb(PS2_CMD, cmd);
    }
}

fn ctrl_data(data: u8) {
    wait_write();
    unsafe {
        outb(PS2_DATA, data);
    }
}

fn read_data() -> Option<u8> {
    if wait_read() {
        Some(unsafe { inb(PS2_DATA) })
    } else {
        None
    }
}

fn mouse_cmd(cmd: u8) {
    ctrl_cmd(0xD4);
    ctrl_data(cmd);
}

pub fn init() -> bool {
    unsafe {
        if INITIALIZED {
            return true;
        }
        // Очищаем выходной буфер контроллера.
        for _ in 0..64 {
            if inb(PS2_STATUS) & 0x01 != 0 {
                let _ = inb(PS2_DATA);
            } else {
                break;
            }
        }
        // Включаем вспомогательный порт (мышь).
        ctrl_cmd(0xA8);
        // Включаем IRQ12 и aux clock, записывая типовой байт конфигурации 0x47
        // (IRQ1+IRQ12, трансляция скан-кодов).
        ctrl_cmd(0x60);
        ctrl_data(0x47);
        // Сброс настроек мыши и включение передачи данных.
        mouse_cmd(0xF6);
        let _ = read_data();
        mouse_cmd(0xF4);
        let ack = read_data();
        // Частота выборки 100 Гц, разрешение 4 отсчёта/мм, масштаб 1:1.
        mouse_cmd(0xF3);
        let _ = read_data();
        mouse_cmd(0x64);
        let _ = read_data();
        mouse_cmd(0xE8);
        let _ = read_data();
        mouse_cmd(0x03);
        let _ = read_data();
        mouse_cmd(0xE6);
        let _ = read_data();
        // Разрешаем IRQ2 (каскад) и IRQ12 в PIC.
        crate::pic::unmask(2);
        crate::pic::unmask(12);
        INITIALIZED = true;
        ack.is_some()
    }
}

pub fn is_initialized() -> bool {
    unsafe { *core::ptr::addr_of!(INITIALIZED) }
}

pub fn on_irq() {
    unsafe {
        if !*core::ptr::addr_of!(INITIALIZED) {
            return;
        }
        let status = inb(PS2_STATUS);
        if status & 0x21 != 0x21 {
            return;
        }
        let b = inb(PS2_DATA);
        let idx = *core::ptr::addr_of!(IDX);
        if idx == 0 {
            if b & 0x08 == 0 {
                return; // не первый байт пакета
            }
            (*core::ptr::addr_of_mut!(PACKET))[0] = b;
            *core::ptr::addr_of_mut!(IDX) = 1;
        } else if idx == 1 {
            (*core::ptr::addr_of_mut!(PACKET))[1] = b;
            *core::ptr::addr_of_mut!(IDX) = 2;
        } else {
            (*core::ptr::addr_of_mut!(PACKET))[2] = b;
            *core::ptr::addr_of_mut!(IDX) = 0;
            let pkt = *core::ptr::addr_of!(PACKET);
            let flags = pkt[0];
            if flags & 0xC0 != 0 {
                return; // overflow
            }
            let dx = pkt[1] as i32 - if flags & 0x10 != 0 { 256 } else { 0 };
            let dy = pkt[2] as i32 - if flags & 0x20 != 0 { 256 } else { 0 };
            let buttons = flags & 0x07;
            let prev = *core::ptr::addr_of!(PREV_BUTTONS);
            let left_pressed = (buttons & 1 != 0) && (prev & 1 == 0);
            *core::ptr::addr_of_mut!(PREV_BUTTONS) = buttons;
            let (mut x, mut y) = gfx::mouse_pos();
            x = (x + dx).clamp(0, gfx::FB_W as i32 - 1);
            y = (y - dy).clamp(0, gfx::FB_H as i32 - 1);
            gfx::mouse_event(x, y, buttons, left_pressed);
        }
    }
}
