use crate::io::{inb, outb};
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

    pub fn cursor_pos(&self) -> (usize, usize) {
        (self.row, self.col)
    }

    pub fn set_cursor_pos(&mut self, row: usize, col: usize) {
        self.row = row.min(HEIGHT - 1);
        self.col = col.min(WIDTH - 1);
        self.update_cursor();
    }

    /// Снимает символы текстового буфера 80x25 (только коды, без атрибутов).
    pub fn snapshot_cells(&self, out: &mut [u8; WIDTH * HEIGHT]) {
        let buf = VGA_ADDR as *const u16;
        for i in 0..WIDTH * HEIGHT {
            out[i] = (unsafe { read_volatile(buf.add(i)) } & 0x00FF) as u8;
        }
    }

    /// Загружает символы 80x25 в текстовый буфер и ставит курсор.
    pub fn load_cells(&mut self, cells: &[u8; WIDTH * HEIGHT], row: usize, col: usize) {
        let buf = VGA_ADDR as *mut u16;
        let attr = (DEFAULT_COLOR as u16) << 8;
        for i in 0..WIDTH * HEIGHT {
            unsafe {
                write_volatile(buf.add(i), attr | cells[i] as u16);
            }
        }
        self.color = DEFAULT_COLOR;
        self.set_cursor_pos(row, col);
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

    fn write_glyph(&mut self, code: u8) {
        if self.col >= WIDTH {
            self.newline();
        }
        let cell = ((self.color as u16) << 8) | code as u16;
        unsafe {
            write_volatile((VGA_ADDR as *mut u16).add(self.row * WIDTH + self.col), cell)
        };
        self.col += 1;
        if self.col >= WIDTH {
            self.newline();
        }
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
            0x10 => {
                if self.col > 0 {
                    self.col -= 1;
                } else if self.row > 0 {
                    self.row -= 1;
                    self.col = WIDTH - 1;
                }
                self.update_cursor();
            }
            0x11 => {
                if self.col + 1 < WIDTH {
                    self.col += 1;
                } else {
                    self.newline();
                }
                self.update_cursor();
            }
            0x12 => {
                let cell = self.blank_cell();
                for c in self.col..WIDTH {
                    unsafe {
                        write_volatile((VGA_ADDR as *mut u16).add(self.row * WIDTH + c), cell);
                    }
                }
                self.update_cursor();
            }
            _ => self.write_glyph(byte),
        }
    }

    pub fn write_str(&mut self, s: &str) {
        self.write_bytes(s.as_bytes());
    }

    /// Пишет байты, декодируя UTF-8; кириллица отображается своими глифами.
    pub fn write_bytes(&mut self, bytes: &[u8]) {
        let mut i = 0usize;
        while i < bytes.len() {
            let b = bytes[i];
            if b < 0x80 {
                self.write_byte(b);
                i += 1;
                continue;
            }
            let need = if b & 0xE0 == 0xC0 {
                2
            } else if b & 0xF0 == 0xE0 {
                3
            } else if b & 0xF8 == 0xF0 {
                4
            } else {
                1
            };
            if i + need > bytes.len() {
                self.write_glyph(b'?');
                i += 1;
                continue;
            }
            let ch = core::str::from_utf8(&bytes[i..i + need])
                .ok()
                .and_then(|s| s.chars().next());
            if let Some(c) = ch {
                if let Some(g) = cyr_glyph(c) {
                    self.write_glyph(g);
                } else {
                    self.write_glyph(b'?');
                }
            } else {
                self.write_glyph(b'?');
            }
            i += need;
        }
    }

    /// Загружает в VGA plane 2 глифы кириллицы (коды 0x80..0xC1).
    pub fn load_cyrillic_font(&mut self) {
        unsafe {
            let save_seq = [read_seq(0), read_seq(1), read_seq(2), read_seq(3), read_seq(4)];
            let save_gr = [
                read_gr(0),
                read_gr(1),
                read_gr(2),
                read_gr(3),
                read_gr(4),
                read_gr(5),
                read_gr(6),
                read_gr(7),
                read_gr(8),
            ];
            write_seq(0, 0x01);
            write_seq(2, 0x04); // map mask: plane 2
            write_seq(4, 0x06); // ext memory, odd/even off, chain4 off
            write_seq(0, 0x03);
            write_gr(4, 0x00);
            write_gr(5, 0x00);
            write_gr(6, 0x04);
            let base = 0xA0000 as *mut u8;
            // Коды 0x80..0xC1: пишем в 16-строчный слот (32 байта на код).
            // Прописные занимают строки 2..10, строчные — строки 4..10 (6 строк),
            // чтобы строчные визуально отличались от прописных.
            for idx in 0..32usize {
                let up = &CYR_UPPER[idx];
                let up_code = 0x80 + idx as u8;
                let low_code = 0xA0 + idx as u8;
                for row in 0..16usize {
                    write_volatile(base.add((up_code as usize) * 32 + row), 0);
                    write_volatile(base.add((low_code as usize) * 32 + row), 0);
                }
                for r in 0..8usize {
                    write_volatile(base.add((up_code as usize) * 32 + 2 + r), up[r]);
                }
                for r in 0..6usize {
                    write_volatile(base.add((low_code as usize) * 32 + 4 + r), up[r]);
                }
            }
            for row in 0..16usize {
                write_volatile(base.add(0xC0 * 32 + row), 0);
                write_volatile(base.add(0xC1 * 32 + row), 0);
            }
            for r in 0..8usize {
                write_volatile(base.add(0xC0 * 32 + 2 + r), CYR_YO_UPPER[r]);
            }
            for r in 0..6usize {
                write_volatile(base.add(0xC1 * 32 + 4 + r), CYR_YO_UPPER[r]);
            }
            // Восстанавливаем исходные регистры текстового режима.
            for (idx, val) in save_seq.iter().enumerate() {
                write_seq(idx as u8, *val);
            }
            for (idx, val) in save_gr.iter().enumerate() {
                write_gr(idx as u8, *val);
            }
        }
    }
}

fn read_seq(idx: u8) -> u8 {
    unsafe {
        outb(0x3C4, idx);
        inb(0x3C5)
    }
}
fn write_seq(idx: u8, val: u8) {
    unsafe {
        outb(0x3C4, idx);
        outb(0x3C5, val);
    }
}
fn read_gr(idx: u8) -> u8 {
    unsafe {
        outb(0x3CE, idx);
        inb(0x3CF)
    }
}
fn write_gr(idx: u8, val: u8) {
    unsafe {
        outb(0x3CE, idx);
        outb(0x3CF, val);
    }
}

fn cyr_glyph(ch: char) -> Option<u8> {
    match ch {
        'А'..='Я' => Some(0x80 + (ch as u32 - 'А' as u32) as u8),
        'а'..='я' => Some(0xA0 + (ch as u32 - 'а' as u32) as u8),
        'Ё' => Some(0xC0),
        'ё' => Some(0xC1),
        _ => None,
    }
}

const CYR_UPPER: [[u8; 8]; 32] = [
    [0x18, 0x24, 0x42, 0x42, 0x7E, 0x42, 0x42, 0x00], // А
    [0x7E, 0x40, 0x40, 0x7C, 0x42, 0x42, 0x7C, 0x00], // Б
    [0x7C, 0x42, 0x42, 0x7C, 0x42, 0x42, 0x7C, 0x00], // В
    [0x7E, 0x40, 0x40, 0x40, 0x40, 0x40, 0x40, 0x00], // Г
    [0x1C, 0x24, 0x24, 0x24, 0x24, 0x24, 0x7E, 0x42], // Д
    [0x7E, 0x40, 0x40, 0x7C, 0x40, 0x40, 0x7E, 0x00], // Е
    [0x49, 0x49, 0x2A, 0x1C, 0x2A, 0x49, 0x49, 0x00], // Ж
    [0x3C, 0x42, 0x02, 0x1C, 0x02, 0x42, 0x3C, 0x00], // З
    [0x42, 0x42, 0x46, 0x4A, 0x52, 0x62, 0x42, 0x00], // И
    [0x18, 0x42, 0x42, 0x46, 0x4A, 0x52, 0x62, 0x42], // Й
    [0x42, 0x44, 0x48, 0x70, 0x48, 0x44, 0x42, 0x00], // К
    [0x1E, 0x22, 0x22, 0x22, 0x22, 0x22, 0x42, 0x00], // Л
    [0x42, 0x66, 0x5A, 0x5A, 0x42, 0x42, 0x42, 0x00], // М
    [0x42, 0x42, 0x42, 0x7E, 0x42, 0x42, 0x42, 0x00], // Н
    [0x3C, 0x42, 0x42, 0x42, 0x42, 0x42, 0x3C, 0x00], // О
    [0x7E, 0x42, 0x42, 0x42, 0x42, 0x42, 0x42, 0x00], // П
    [0x7C, 0x42, 0x42, 0x7C, 0x40, 0x40, 0x40, 0x00], // Р
    [0x3C, 0x42, 0x40, 0x40, 0x40, 0x42, 0x3C, 0x00], // С
    [0x7E, 0x18, 0x18, 0x18, 0x18, 0x18, 0x18, 0x00], // Т
    [0x42, 0x42, 0x24, 0x18, 0x18, 0x18, 0x10, 0x20], // У
    [0x18, 0x3C, 0x5A, 0x5A, 0x5A, 0x3C, 0x18, 0x00], // Ф
    [0x42, 0x24, 0x18, 0x18, 0x18, 0x24, 0x42, 0x00], // Х
    [0x42, 0x42, 0x42, 0x42, 0x42, 0x42, 0x7E, 0x02], // Ц
    [0x42, 0x42, 0x42, 0x3E, 0x02, 0x02, 0x02, 0x00], // Ч
    [0x49, 0x49, 0x49, 0x49, 0x49, 0x49, 0x7F, 0x00], // Ш
    [0x49, 0x49, 0x49, 0x49, 0x49, 0x49, 0x7F, 0x01], // Щ
    [0x60, 0x20, 0x20, 0x3C, 0x22, 0x22, 0x3C, 0x00], // Ъ
    [0x42, 0x42, 0x42, 0x72, 0x4A, 0x4A, 0x72, 0x00], // Ы
    [0x40, 0x40, 0x40, 0x7C, 0x42, 0x42, 0x7C, 0x00], // Ь
    [0x3C, 0x42, 0x02, 0x1E, 0x02, 0x42, 0x3C, 0x00], // Э
    [0x42, 0x4A, 0x4A, 0x7A, 0x4A, 0x4A, 0x42, 0x00], // Ю
    [0x3E, 0x42, 0x42, 0x3E, 0x0A, 0x12, 0x22, 0x00], // Я
];

const CYR_YO_UPPER: [u8; 8] = [0x24, 0x7E, 0x40, 0x40, 0x7C, 0x40, 0x40, 0x7E];

impl fmt::Write for Vga {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        Vga::write_str(self, s);
        Ok(())
    }
}
