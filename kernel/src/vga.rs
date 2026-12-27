use crate::io::outb;
use core::fmt;
use core::ptr::{read_volatile, write_volatile};

const VGA_ADDR: usize = 0xB8000;
const WIDTH: usize = 80;
const HEIGHT: usize = 25;
const DEFAULT_COLOR: u8 = 0x07;

pub struct Vga {
    col: usize,
    row: usize,
    color: u8,
}

impl Vga {
    pub const fn new() -> Self {
        Self {
            col: 0,
            row: 0,
            color: DEFAULT_COLOR,
        }
    }

    fn blank_cell(&self) -> u16 {
        ((self.color as u16) << 8) | b' ' as u16
    }

    pub fn clear(&mut self) {
        let blank = self.blank_cell();
        for i in 0..WIDTH * HEIGHT {
            unsafe { write_volatile((VGA_ADDR as *mut u16).add(i), blank) };
        }
        self.col = 0;
        self.row = 0;
        self.update_cursor();
    }

    /// Меняет цвета текста (0..15) и перекрашивает уже выведенные символы.
    pub fn set_color(&mut self, fg: u8, bg: u8) {
        self.color = ((bg & 0x0F) << 4) | (fg & 0x0F);
        let attr = (self.color as u16) << 8;
        unsafe {
            let buf = VGA_ADDR as *mut u16;
            for i in 0..WIDTH * HEIGHT {
                let ch = read_volatile(buf.add(i)) & 0x00FF;
                write_volatile(buf.add(i), attr | ch);
            }
        }
    }

    pub fn color(&self) -> u8 {
        self.color
    }

    fn update_cursor(&self) {
        let pos = (self.row * WIDTH + self.col) as u16;
        unsafe {
            outb(0x3D4, 0x0F);
            outb(0x3D5, (pos & 0xFF) as u8);
            outb(0x3D4, 0x0E);
            outb(0x3D5, (pos >> 8) as u8);
        }
    }

    fn scroll(&mut self) {
        let blank = self.blank_cell();
        unsafe {
            let buf = VGA_ADDR as *mut u16;
            for row in 1..HEIGHT {
                for col in 0..WIDTH {
                    let value = read_volatile(buf.add(row * WIDTH + col));
                    write_volatile(buf.add((row - 1) * WIDTH + col), value);
                }
            }
            for col in 0..WIDTH {
                write_volatile(buf.add((HEIGHT - 1) * WIDTH + col), blank);
            }
        }
        self.row = HEIGHT - 1;
    }

    pub fn newline(&mut self) {
        self.col = 0;
        if self.row + 1 >= HEIGHT {
            self.scroll();
        } else {
            self.row += 1;
        }
        self.update_cursor();
    }

    pub fn backspace(&mut self) {
        if self.col > 0 {
            self.col -= 1;
        } else if self.row > 0 {
            self.row -= 1;
            self.col = WIDTH - 1;
        } else {
            return;
        }
        let cell = self.blank_cell();
        unsafe { write_volatile((VGA_ADDR as *mut u16).add(self.row * WIDTH + self.col), cell) };
        self.update_cursor();
    }

    pub fn write_byte(&mut self, byte: u8) {
        match byte {
            b'\n' => self.newline(),
            b'\r' => {
                self.col = 0;
                self.update_cursor();
            }
            b'\x08' => self.backspace(),
            b'\t' => {
                for _ in 0..4 {
                    self.write_byte(b' ');
                }
            }
            _ => {
                if self.col >= WIDTH {
                    self.newline();
                }
                let cell = ((self.color as u16) << 8) | byte as u16;
                unsafe {
                    write_volatile((VGA_ADDR as *mut u16).add(self.row * WIDTH + self.col), cell)
                };
                self.col += 1;
                if self.col >= WIDTH {
                    self.newline();
                }
                self.update_cursor();
            }
        }
    }

    pub fn write_str(&mut self, s: &str) {
        for byte in s.bytes() {
            self.write_byte(byte);
        }
    }
}

impl fmt::Write for Vga {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        Vga::write_str(self, s);
        Ok(())
    }
}
