use crate::serial::Serial;
use crate::vga::Vga;
use core::fmt::{self, Write};

static mut VGA: Vga = Vga::new();
static SERIAL: Serial = Serial::new();

pub fn init() {
    SERIAL.init();
    vga().load_cyrillic_font();
    vga().clear();
}

pub fn vga() -> &'static mut Vga {
    unsafe { &mut *core::ptr::addr_of_mut!(VGA) }
}

pub fn write_str(s: &str) {
    if crate::gfx::is_active() {
        crate::gfx::console_write(s.as_bytes());
    } else {
        vga().write_str(s);
    }
    SERIAL.write_str(s);
}

pub fn write_fmt(args: fmt::Arguments) {
    if crate::gfx::is_active() {
        struct GfxWriter;
        impl fmt::Write for GfxWriter {
            fn write_str(&mut self, s: &str) -> fmt::Result {
                crate::gfx::console_write(s.as_bytes());
                Ok(())
            }
        }
        let _ = fmt::write(&mut GfxWriter, args);
    } else {
        let _ = vga().write_fmt(args);
    }
    let mut serial = &SERIAL;
    let _ = serial.write_fmt(args);
}

pub fn write_bytes(bytes: &[u8]) {
    if crate::gfx::is_active() {
        crate::gfx::console_write(bytes);
    } else {
        vga().write_bytes(bytes);
    }
    // В serial не отправляем управляющие коды перемещения курсора 0x10/0x11/0x12.
    for &b in bytes {
        if b != 0x10 && b != 0x11 && b != 0x12 {
            SERIAL.write_bytes(&[b]);
        }
    }
}

pub fn clear() {
    if crate::gfx::is_active() {
        crate::gfx::console_clear();
    } else {
        vga().clear();
    }
    SERIAL.write_str("\x1b[2J\x1b[H");
}
