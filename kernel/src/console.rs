use crate::serial::Serial;
use crate::vga::Vga;
use core::fmt::{self, Write};

static mut VGA: Vga = Vga::new();
static SERIAL: Serial = Serial::new();

pub fn init() {
    SERIAL.init();
    vga().clear();
}

pub fn vga() -> &'static mut Vga {
    unsafe { &mut *core::ptr::addr_of_mut!(VGA) }
}

pub fn write_str(s: &str) {
    vga().write_str(s);
    SERIAL.write_str(s);
}

pub fn write_fmt(args: fmt::Arguments) {
    let _ = vga().write_fmt(args);
    let mut serial = &SERIAL;
    let _ = serial.write_fmt(args);
}

pub fn write_bytes(bytes: &[u8]) {
    for &b in bytes {
        vga().write_byte(b);
    }
    SERIAL.write_bytes(bytes);
}

pub fn clear() {
    vga().clear();
    SERIAL.write_str("\x1b[2J\x1b[H");
}
