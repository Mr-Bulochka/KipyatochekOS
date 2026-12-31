// Графический режим VBE (Bochs/QEMU VBE DISPI + линейный фреймбуфер PCI BAR0),
// простой рабочий стол: фон, верхняя панель с временем, окно-терминал 80x25,
// курсор мыши и переключение обратно в VGA-текст (F1 / команда text).

use crate::io::{inb, outb, inw, outw};
use crate::pci;
use crate::pit;
use crate::rtc;
use crate::{console, keyboard, memory};

pub const FB_W: usize = 1024;
pub const FB_H: usize = 768;
const BPP: u32 = 32;

const PANEL_H: usize = 30;
const COLS: usize = 80;
const ROWS: usize = 25;
const CELL_W: usize = 8;
const CELL_H: usize = 16;

const WIN_BORDER: usize = 4;
const WIN_TITLE_H: usize = 24;
const WIN_W: usize = COLS * CELL_W + WIN_BORDER * 2;
const WIN_H: usize = WIN_BORDER + WIN_TITLE_H + ROWS * CELL_H + WIN_BORDER;
const WIN_X: usize = (FB_W - WIN_W) / 2;
const WIN_Y: usize = PANEL_H + (FB_H - PANEL_H - WIN_H) / 2 - 6;
const CLIENT_X: usize = WIN_X + WIN_BORDER;
const CLIENT_Y: usize = WIN_Y + WIN_BORDER + WIN_TITLE_H;

const BTN_W: usize = 80;
const BTN_H: usize = 22;
const BTN_X: usize = FB_W - BTN_W - 12;
const BTN_Y: usize = 4;

const C_DESKTOP_TOP: u32 = 0x14263D;
const C_DESKTOP_BOT: u32 = 0x080D16;
const C_PANEL: u32 = 0x0B1220;
const C_PANEL_LINE: u32 = 0x38BDF8;
const C_TEXT: u32 = 0xE2E8F0;
const C_TEXT_DIM: u32 = 0x94A3B8;
const C_TERM_BG: u32 = 0x060A12;
const C_WIN_BORDER: u32 = 0x334155;
const C_WIN_BORDER_FOCUS: u32 = 0x38BDF8;
const C_TITLE: u32 = 0x1E293B;
const C_TITLE_FOCUS: u32 = 0x0EA5E9;
const C_TITLE_TEXT: u32 = 0xF8FAFC;
const C_BUTTON: u32 = 0x1E293B;
const C_BUTTON_BORDER: u32 = 0x64748B;
const C_CURSOR: u32 = 0x38BDF8;
const C_ACCENT: u32 = 0x22D3EE;

const VBE_INDEX: u16 = 0x1CE;
const VBE_DATA: u16 = 0x1CF;

const CURSOR_W: usize = 12;
const CURSOR_H: usize = 19;
const CURSOR_MASK: [u16; CURSOR_H] = [
    0x800, 0xC00, 0xE00, 0xF00, 0xF80, 0xFC0, 0xFE0, 0xFF0, 0xFF8, 0xFFC,
    0xFFE, 0xFFF, 0xFE0, 0xF80, 0xE80, 0xC40, 0x840, 0x040, 0x000,
];

static mut SHADOW: [u32; FB_W * FB_H] = [0; FB_W * FB_H];
static mut FB_VIRT: u32 = 0;
static mut FB_PHYS: u32 = 0;
static mut INITIALIZED: bool = false;
static mut AVAILABLE: bool = false;
static mut ACTIVE: bool = false;
static mut WANT_TEXT: bool = false;

static mut FONT: [u8; 8192] = [0; 8192];
static mut FONT_NONZERO: u32 = 0;

#[derive(Clone, Copy)]
struct VgaRegs {
    misc: u8,
    seq: [u8; 5],
    crtc: [u8; 25],
    gr: [u8; 9],
    attr: [u8; 21],
}

const EMPTY_VGA_REGS: VgaRegs = VgaRegs {
    misc: 0,
    seq: [0; 5],
    crtc: [0; 25],
    gr: [0; 9],
    attr: [0; 21],
};

static mut SAVED_VGA: VgaRegs = EMPTY_VGA_REGS;

static mut GRID: [[u8; COLS]; ROWS] = [[b' '; COLS]; ROWS];
static mut T_ROW: usize = 0;
static mut T_COL: usize = 0;

static mut UTF8_BUF: [u8; 4] = [0; 4];
static mut UTF8_LEN: usize = 0;
static mut UTF8_NEED: usize = 0;

static mut MOUSE_X: i32 = (FB_W as i32) / 2;
static mut MOUSE_Y: i32 = (FB_H as i32) / 2;
static mut CURSOR_DRAWN: bool = false;
static mut FOCUSED: bool = false;
static mut CLICK_COUNT: u32 = 0;
static mut LAST_CLICK_X: i32 = -1;
static mut LAST_CLICK_Y: i32 = -1;
static mut LAST_CLICK_BTN: u8 = 0;
static mut LAST_TIME_TICK: u32 = 0;
static mut LAST_LAYOUT_UI: u8 = 0xFF;
static mut LAST_FOCUS_UI: u8 = 0xFF;

fn vbe_read(idx: u16) -> u16 {
    unsafe {
        outw(VBE_INDEX, idx);
        inw(VBE_DATA)
    }
}

fn vbe_write(idx: u16, val: u16) {
    unsafe {
        outw(VBE_INDEX, idx);
        outw(VBE_DATA, val);
    }
}

fn fb_ptr() -> *mut u32 {
    unsafe { *core::ptr::addr_of!(FB_VIRT) as *mut u32 }
}

fn put_shadow(x: usize, y: usize, color: u32) {
    if x < FB_W && y < FB_H {
        unsafe {
            *((core::ptr::addr_of_mut!(SHADOW) as *mut u32).add(y * FB_W + x)) = color;
        }
    }
}

fn put_px(x: usize, y: usize, color: u32) {
    if x < FB_W && y < FB_H {
        let idx = y * FB_W + x;
        unsafe {
            *((core::ptr::addr_of_mut!(SHADOW) as *mut u32).add(idx)) = color;
            if ACTIVE {
                core::ptr::write_volatile(fb_ptr().add(idx), color);
            }
        }
    }
}

fn fill_rect(x: usize, y: usize, w: usize, h: usize, color: u32) {
    let x0 = x.min(FB_W);
    let y0 = y.min(FB_H);
    let x1 = (x + w).min(FB_W);
    let y1 = (y + h).min(FB_H);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    unsafe {
        let shadow = core::ptr::addr_of_mut!(SHADOW) as *mut u32;
        let fb = fb_ptr();
        let active = *core::ptr::addr_of!(ACTIVE);
        for yy in y0..y1 {
            let row = yy * FB_W;
            for xx in x0..x1 {
                let idx = row + xx;
                *shadow.add(idx) = color;
                if active {
                    core::ptr::write_volatile(fb.add(idx), color);
                }
            }
        }
    }
}

fn flush_rect_from_shadow(x: usize, y: usize, w: usize, h: usize) {
    let x0 = x.min(FB_W);
    let y0 = y.min(FB_H);
    let x1 = (x + w).min(FB_W);
    let y1 = (y + h).min(FB_H);
    if x0 >= x1 || y0 >= y1 {
        return;
    }
    unsafe {
        if !*core::ptr::addr_of!(ACTIVE) {
            return;
        }
        let shadow = core::ptr::addr_of!(SHADOW) as *const u32;
        let fb = fb_ptr();
        for yy in y0..y1 {
            let row = yy * FB_W;
            for xx in x0..x1 {
                let idx = row + xx;
                core::ptr::write_volatile(fb.add(idx), *shadow.add(idx));
            }
        }
    }
}

fn lerp_color(a: u32, b: u32, t: u32) -> u32 {
    let ar = (a >> 16) & 0xFF;
    let ag = (a >> 8) & 0xFF;
    let ab = a & 0xFF;
    let br = (b >> 16) & 0xFF;
    let bg = (b >> 8) & 0xFF;
    let bb = b & 0xFF;
    let r = ar + (br.wrapping_sub(ar) * t) / 255;
    let g = ag + (bg.wrapping_sub(ag) * t) / 255;
    let bl = ab + (bb.wrapping_sub(ab) * t) / 255;
    (r << 16) | (g << 8) | bl
}

fn font_row(code: u8, row: usize) -> u8 {
    unsafe {
        let font = &*core::ptr::addr_of!(FONT);
        let off = (code as usize) * 32 + row;
        if off < font.len() {
            font[off]
        } else {
            0
        }
    }
}

fn draw_glyph_code(x: usize, y: usize, code: u8, fg: u32, bg: u32) {
    for row in 0..CELL_H {
        let bits = font_row(code, row);
        for col in 0..CELL_W {
            let on = bits & (0x80 >> col) != 0;
            put_px(x + col, y + row, if on { fg } else { bg });
        }
    }
}

fn draw_text(x: usize, y: usize, text: &str, fg: u32, bg: u32) {
    let mut cx = x;
    for b in text.bytes() {
        if b == b'\n' {
            break;
        }
        draw_glyph_code(cx, y, b, fg, bg);
        cx += CELL_W;
    }
}

fn draw_text_centered(x: usize, y: usize, w: usize, text: &str, fg: u32, bg: u32) {
    let tw = text.len() * CELL_W;
    let start = if tw < w { x + (w - tw) / 2 } else { x };
    draw_text(start, y, text, fg, bg);
}

fn draw_mouse_cursor_overlay() {
    let x = unsafe { *core::ptr::addr_of!(MOUSE_X) };
    let y = unsafe { *core::ptr::addr_of!(MOUSE_Y) };
    if x < 0 || y < 0 {
        return;
    }
    let bx = x as usize;
    let by = y as usize;
    let fb = fb_ptr();
    unsafe {
        if !*core::ptr::addr_of!(ACTIVE) {
            return;
        }
        // Сначала кладём фон из shadow в области курсора, затем рисуем стрелку.
        flush_rect_from_shadow(bx, by, CURSOR_W + 1, CURSOR_H + 1);
        for row in 0..CURSOR_H {
            let bits = CURSOR_MASK[row];
            for col in 0..CURSOR_W {
                let on = bits & (0x800 >> col) != 0;
                let edge = on
                    && (row == 0
                        || col == 0
                        || row + 1 >= CURSOR_H
                        || col + 1 >= CURSOR_W
                        || (CURSOR_MASK[row - 1] & (0x800 >> col)) == 0
                        || (CURSOR_MASK[row + 1] & (0x800 >> col)) == 0
                        || (CURSOR_MASK[row] & (0x800 >> (col + 1))) == 0
                        || (col == 0 || (CURSOR_MASK[row] & (0x800 >> (col - 1))) == 0));
                if on || edge {
                    let color = if on && !edge { 0xFFFFFF } else if on { 0x000000 } else { 0x000000 };
                    let px = bx + col;
                    let py = by + row;
                    if px < FB_W && py < FB_H {
                        core::ptr::write_volatile(fb.add(py * FB_W + px), color);
                    }
                }
            }
        }
    }
}

fn refresh_mouse_cursor() {
    unsafe {
        if *core::ptr::addr_of!(ACTIVE) && *core::ptr::addr_of!(CURSOR_DRAWN) {
            draw_mouse_cursor_overlay();
        }
    }
}

fn render_term_cell(row: usize, col: usize) {
    if row >= ROWS || col >= COLS {
        return;
    }
    let code = unsafe { (*core::ptr::addr_of!(GRID))[row][col] };
    let x = CLIENT_X + col * CELL_W;
    let y = CLIENT_Y + row * CELL_H;
    draw_glyph_code(x, y, code, C_TEXT, C_TERM_BG);
}

fn draw_term_cursor() {
    let row = unsafe { *core::ptr::addr_of!(T_ROW) };
    let col = unsafe { *core::ptr::addr_of!(T_COL) };
    if row < ROWS && col < COLS {
        let x = CLIENT_X + col * CELL_W;
        let y = CLIENT_Y + row * CELL_H + CELL_H - 2;
        fill_rect(x, y, CELL_W, 2, C_CURSOR);
    }
}

fn render_all_cells() {
    for r in 0..ROWS {
        for c in 0..COLS {
            render_term_cell(r, c);
        }
    }
    draw_term_cursor();
}

fn redraw_window() {
    if !unsafe { *core::ptr::addr_of!(ACTIVE) } {
        return;
    }
    let focused = unsafe { *core::ptr::addr_of!(FOCUSED) };
    let border = if focused { C_WIN_BORDER_FOCUS } else { C_WIN_BORDER };
    fill_rect(WIN_X, WIN_Y, WIN_W, WIN_H, border);
    let title_bg = if focused { C_TITLE_FOCUS } else { C_TITLE };
    fill_rect(WIN_X + WIN_BORDER, WIN_Y + WIN_BORDER, WIN_W - WIN_BORDER * 2, WIN_TITLE_H, title_bg);
    draw_text(WIN_X + 12, WIN_Y + WIN_BORDER + 4, "kOS Terminal - shell", C_TITLE_TEXT, title_bg);
    let right = if focused { "FOCUSED" } else { "CLICK TO FOCUS" };
    let rw = right.len() * CELL_W;
    if rw + 16 < WIN_W {
        draw_text(WIN_X + WIN_W - rw - 12, WIN_Y + WIN_BORDER + 4, right, C_TITLE_TEXT, title_bg);
    }
    fill_rect(CLIENT_X, CLIENT_Y, COLS * CELL_W, ROWS * CELL_H, C_TERM_BG);
    render_all_cells();
    refresh_mouse_cursor();
}

fn time_string() -> [u8; 8] {
    let dt = rtc::read();
    let h = dt.hour.min(23);
    let m = dt.minute.min(59);
    let s = dt.second.min(59);
    let mut out = *b"00:00:00";
    out[0] = b'0' + h / 10;
    out[1] = b'0' + h % 10;
    out[3] = b'0' + m / 10;
    out[4] = b'0' + m % 10;
    out[6] = b'0' + s / 10;
    out[7] = b'0' + s % 10;
    out
}

fn draw_time_area() {
    fill_rect(BTN_X - 116, 4, 108, 20, C_PANEL);
    let t = time_string();
    let s = unsafe { core::str::from_utf8_unchecked(&t) };
    draw_text(BTN_X - 108, 7, s, C_TEXT, C_PANEL);
}

fn draw_panel_status() {
    fill_rect(230, 4, 180, 20, C_PANEL);
    let focused = unsafe { *core::ptr::addr_of!(FOCUSED) };
    if focused {
        draw_text(240, 7, "FOCUS: TERMINAL", C_ACCENT, C_PANEL);
    } else {
        draw_text(240, 7, "FOCUS: NONE", C_TEXT_DIM, C_PANEL);
    }
    fill_rect(430, 4, 150, 20, C_PANEL);
    let layout = if keyboard::layout_ru() { "LAYOUT: RU" } else { "LAYOUT: EN" };
    draw_text(440, 7, layout, C_TEXT, C_PANEL);
    let caps = keyboard::caps_on();
    if caps {
        draw_text(540, 7, "CAPS", C_ACCENT, C_PANEL);
    } else {
        draw_text(540, 7, "    ", C_TEXT_DIM, C_PANEL);
    }
}

fn draw_panel() {
    fill_rect(0, 0, FB_W, PANEL_H, C_PANEL);
    fill_rect(0, PANEL_H - 2, FB_W, 2, C_PANEL_LINE);
    draw_text(12, 7, "kOS 0.10", C_TEXT, C_PANEL);
    draw_text(90, 7, "GRAPHICS", C_TEXT_DIM, C_PANEL);
    draw_panel_status();
    draw_time_area();
    // Кнопка переключения в текстовый режим.
    fill_rect(BTN_X, BTN_Y, BTN_W, BTN_H, C_BUTTON_BORDER);
    fill_rect(BTN_X + 1, BTN_Y + 1, BTN_W - 2, BTN_H - 2, C_BUTTON);
    draw_text_centered(BTN_X, BTN_Y + 3, BTN_W, "TEXT", C_TEXT, C_BUTTON);
}

fn draw_desktop() {
    if !unsafe { *core::ptr::addr_of!(ACTIVE) } {
        return;
    }
    for y in 0..FB_H {
        let t = (y * 255 / (FB_H - 1)) as u32;
        let color = lerp_color(C_DESKTOP_TOP, C_DESKTOP_BOT, t);
        fill_rect(0, y, FB_W, 1, color);
    }
    draw_panel();
    redraw_window();
    refresh_mouse_cursor();
}

// --- VBE и чтение шрифта ---

fn save_vga_regs() {
    unsafe {
        let regs = &mut *core::ptr::addr_of_mut!(SAVED_VGA);
        regs.misc = inb(0x3CC);
        for i in 0..5 {
            outb(0x3C4, i as u8);
            regs.seq[i] = inb(0x3C5);
        }
        for i in 0..25 {
            outb(0x3D4, i as u8);
            regs.crtc[i] = inb(0x3D5);
        }
        for i in 0..9 {
            outb(0x3CE, i as u8);
            regs.gr[i] = inb(0x3CF);
        }
        for i in 0..21 {
            let _ = inb(0x3DA);
            outb(0x3C0, i as u8);
            regs.attr[i] = inb(0x3C1);
        }
        // Возвращаем атрибутному контроллеру режим показа (bit5 = palette source).
        let _ = inb(0x3DA);
        outb(0x3C0, 0x20);
    }
}

fn restore_vga_regs() {
    unsafe {
        let regs = &*core::ptr::addr_of!(SAVED_VGA);
        outb(0x3C2, regs.misc);
        for i in 0..5 {
            outb(0x3C4, i as u8);
            outb(0x3C5, regs.seq[i]);
        }
        // Снимаем защиту CRTC-регистров 0..7 (бит 7 регистра 0x11), затем пишем все.
        outb(0x3D4, 0x11);
        let crtc11 = inb(0x3D5);
        outb(0x3D4, 0x11);
        outb(0x3D5, crtc11 & 0x7F);
        for i in 0..25 {
            if i == 0x11 {
                continue;
            }
            outb(0x3D4, i as u8);
            outb(0x3D5, regs.crtc[i]);
        }
        outb(0x3D4, 0x11);
        outb(0x3D5, regs.crtc[0x11]);
        for i in 0..9 {
            outb(0x3CE, i as u8);
            outb(0x3CF, regs.gr[i]);
        }
        let _ = inb(0x3DA);
        for i in 0..21 {
            outb(0x3C0, i as u8);
            outb(0x3C0, regs.attr[i]);
        }
        outb(0x3C0, 0x20);
    }
}

fn read_vga_font(out: &mut [u8; 8192]) {
    unsafe {
        let save_seq = [read_seq(0), read_seq(1), read_seq(2), read_seq(3), read_seq(4)];
        let save_gr = [
            read_gr(0), read_gr(1), read_gr(2), read_gr(3), read_gr(4),
            read_gr(5), read_gr(6), read_gr(7), read_gr(8),
        ];
        write_seq(0, 0x01);
        write_seq(2, 0x04); // plane 2
        write_seq(4, 0x06); // chain4 off, odd/even off
        write_seq(0, 0x03);
        write_gr(4, 0x02); // read map select = plane 2
        write_gr(5, 0x00);
        write_gr(6, 0x04); // A0000 64K
        let base = 0xA0000 as *const u8;
        for code in 0..256usize {
            let off = code * 32;
            for row in 0..32usize {
                out[off + row] = core::ptr::read_volatile(base.add(off + row));
            }
        }
        for (idx, val) in save_seq.iter().enumerate() {
            write_seq(idx as u8, *val);
        }
        for (idx, val) in save_gr.iter().enumerate() {
            write_gr(idx as u8, *val);
        }
    }
}

fn write_vga_font(src: &[u8; 8192]) {
    unsafe {
        let save_seq = [read_seq(0), read_seq(1), read_seq(2), read_seq(3), read_seq(4)];
        let save_gr = [
            read_gr(0), read_gr(1), read_gr(2), read_gr(3), read_gr(4),
            read_gr(5), read_gr(6), read_gr(7), read_gr(8),
        ];
        write_seq(0, 0x01);
        write_seq(2, 0x04); // plane 2
        write_seq(4, 0x06); // chain4 off, odd/even off
        write_seq(0, 0x03);
        write_gr(4, 0x00);
        write_gr(5, 0x00);
        write_gr(6, 0x04);
        let base = 0xA0000 as *mut u8;
        for i in 0..8192usize {
            core::ptr::write_volatile(base.add(i), src[i]);
        }
        for (idx, val) in save_seq.iter().enumerate() {
            write_seq(idx as u8, *val);
        }
        for (idx, val) in save_gr.iter().enumerate() {
            write_gr(idx as u8, *val);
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

pub fn init() -> bool {
    unsafe {
        if *core::ptr::addr_of!(INITIALIZED) {
            return *core::ptr::addr_of!(AVAILABLE);
        }
        *core::ptr::addr_of_mut!(INITIALIZED) = true;
        // Читаем шрифт из plane 2 до переключения в графический режим.
        let font = &mut *core::ptr::addr_of_mut!(FONT);
        save_vga_regs();
        read_vga_font(font);
        let mut nz = 0u32;
        for b in font.iter() {
            if *b != 0 {
                nz += 1;
            }
        }
        *core::ptr::addr_of_mut!(FONT_NONZERO) = nz;

        let vga = match pci::find_vga() {
            Some(d) => d,
            None => return false,
        };
        let id = vbe_read(0);
        if id < 0xB0C0 || id > 0xB0C6 {
            return false;
        }
        vbe_write(4, 0); // disable
        vbe_write(1, FB_W as u16);
        vbe_write(2, FB_H as u16);
        vbe_write(3, BPP as u16);
        vbe_write(6, FB_W as u16);
        vbe_write(7, FB_H as u16);
        vbe_write(4, 0x41); // enable + LFB
        let rx = vbe_read(1);
        let ry = vbe_read(2);
        let rbpp = vbe_read(3);
        let ren = vbe_read(4);
        if rx as usize != FB_W || ry as usize != FB_H || rbpp as u32 != BPP || (ren & 0x41) != 0x41 {
            vbe_write(4, 0);
            return false;
        }
        let phys = vga.bar0 & !0xF;
        let fb = match memory::map_framebuffer(phys, (FB_W * FB_H * 4) as u32) {
            Some(v) => v,
            None => {
                vbe_write(4, 0);
                return false;
            }
        };
        *core::ptr::addr_of_mut!(FB_PHYS) = phys;
        *core::ptr::addr_of_mut!(FB_VIRT) = fb;
        *core::ptr::addr_of_mut!(AVAILABLE) = true;
        *core::ptr::addr_of_mut!(ACTIVE) = true;
        *core::ptr::addr_of_mut!(LAST_LAYOUT_UI) = 0xFF;
        *core::ptr::addr_of_mut!(LAST_FOCUS_UI) = 0xFF;
        *core::ptr::addr_of_mut!(LAST_TIME_TICK) = 0;
        // Синхронизируем уже выведенный текст (строка загрузки) в терминал.
        grid_from_vga();
        draw_desktop();
        true
    }
}

fn grid_from_vga() {
    let mut cells = [b' '; COLS * ROWS];
    console::vga().snapshot_cells(&mut cells);
    unsafe {
        let grid = &mut *core::ptr::addr_of_mut!(GRID);
        for r in 0..ROWS {
            for c in 0..COLS {
                grid[r][c] = cells[r * COLS + c];
            }
        }
        let (row, col) = console::vga().cursor_pos();
        *core::ptr::addr_of_mut!(T_ROW) = row.min(ROWS - 1);
        *core::ptr::addr_of_mut!(T_COL) = col.min(COLS - 1);
    }
}

fn grid_to_vga() {
    let mut cells = [b' '; COLS * ROWS];
    unsafe {
        let grid = &*core::ptr::addr_of!(GRID);
        for r in 0..ROWS {
            for c in 0..COLS {
                cells[r * COLS + c] = grid[r][c];
            }
        }
    }
    let row = unsafe { *core::ptr::addr_of!(T_ROW) };
    let col = unsafe { *core::ptr::addr_of!(T_COL) };
    console::vga().load_cells(&cells, row, col);
}

// --- Переключение режимов ---

pub fn is_active() -> bool {
    unsafe { *core::ptr::addr_of!(ACTIVE) }
}

pub fn is_available() -> bool {
    unsafe { *core::ptr::addr_of!(AVAILABLE) }
}

pub fn request_text_mode() {
    unsafe {
        *core::ptr::addr_of_mut!(WANT_TEXT) = true;
    }
}

pub fn switch_to_text() {
    unsafe {
        if !*core::ptr::addr_of!(ACTIVE) {
            return;
        }
        vbe_write(4, 0);
        restore_vga_regs();
        // Линейный фреймбуфер использует ту же VRAM, поэтому шрифт BIOS/кириллицы
        // в plane 2 затёрт графикой — восстанавливаем его из сохранённой копии.
        write_vga_font(&*core::ptr::addr_of!(FONT));
        grid_to_vga();
        let row = *core::ptr::addr_of!(T_ROW);
        let col = *core::ptr::addr_of!(T_COL);
        console::vga().set_cursor_pos(row, col);
        *core::ptr::addr_of_mut!(ACTIVE) = false;
        *core::ptr::addr_of_mut!(CURSOR_DRAWN) = false;
        *core::ptr::addr_of_mut!(WANT_TEXT) = false;
    }
}

pub fn switch_to_graphics() -> bool {
    unsafe {
        if !*core::ptr::addr_of!(AVAILABLE) {
            return false;
        }
        if *core::ptr::addr_of!(ACTIVE) {
            return true;
        }
        grid_from_vga();
        vbe_write(4, 0x41);
        *core::ptr::addr_of_mut!(ACTIVE) = true;
        *core::ptr::addr_of_mut!(LAST_LAYOUT_UI) = 0xFF;
        *core::ptr::addr_of_mut!(LAST_FOCUS_UI) = 0xFF;
        draw_desktop();
        true
    }
}

// --- Консоль в графическом терминале ---

pub fn console_clear() {
    unsafe {
        let grid = &mut *core::ptr::addr_of_mut!(GRID);
        for r in 0..ROWS {
            for c in 0..COLS {
                grid[r][c] = b' ';
            }
        }
        *core::ptr::addr_of_mut!(T_ROW) = 0;
        *core::ptr::addr_of_mut!(T_COL) = 0;
        *core::ptr::addr_of_mut!(UTF8_LEN) = 0;
        *core::ptr::addr_of_mut!(UTF8_NEED) = 0;
    }
    fill_rect(CLIENT_X, CLIENT_Y, COLS * CELL_W, ROWS * CELL_H, C_TERM_BG);
    render_all_cells();
    refresh_mouse_cursor();
}

fn scroll_grid() {
    unsafe {
        let grid = &mut *core::ptr::addr_of_mut!(GRID);
        for r in 1..ROWS {
            for c in 0..COLS {
                grid[r - 1][c] = grid[r][c];
            }
        }
        for c in 0..COLS {
            grid[ROWS - 1][c] = b' ';
        }
        *core::ptr::addr_of_mut!(T_ROW) = ROWS - 1;
    }
    render_all_cells();
}

fn term_advance_line(erase_old_cursor: bool) {
    unsafe {
        let row = *core::ptr::addr_of!(T_ROW);
        let col = *core::ptr::addr_of!(T_COL);
        if erase_old_cursor && col < COLS {
            render_term_cell(row, col);
        }
        *core::ptr::addr_of_mut!(T_COL) = 0;
        if row + 1 >= ROWS {
            scroll_grid();
        } else {
            *core::ptr::addr_of_mut!(T_ROW) = row + 1;
        }
    }
    draw_term_cursor();
}

fn term_newline() {
    term_advance_line(true);
}

fn term_move_cursor(old_row: usize, old_col: usize) {
    render_term_cell(old_row, old_col);
    draw_term_cursor();
}

fn term_write_code(code: u8) {
    unsafe {
        let mut col = *core::ptr::addr_of!(T_COL);
        let mut row = *core::ptr::addr_of!(T_ROW);
        if col >= COLS {
            term_newline();
            col = 0;
            row = *core::ptr::addr_of!(T_ROW);
        }
        let grid = &mut *core::ptr::addr_of_mut!(GRID);
        grid[row][col] = code;
        render_term_cell(row, col);
        col += 1;
        if col >= COLS {
            // После 80-го символа переводим строку, не стирая только что записанный символ.
            *core::ptr::addr_of_mut!(T_COL) = COLS - 1;
            *core::ptr::addr_of_mut!(T_ROW) = row;
            term_advance_line(false);
        } else {
            *core::ptr::addr_of_mut!(T_COL) = col;
            draw_term_cursor();
        }
    }
}

fn cyr_code(ch: char) -> Option<u8> {
    match ch {
        'А'..='Я' => Some(0x80 + (ch as u32 - 'А' as u32) as u8),
        'а'..='я' => Some(0xA0 + (ch as u32 - 'а' as u32) as u8),
        'Ё' => Some(0xC0),
        'ё' => Some(0xC1),
        _ => None,
    }
}

fn term_feed_utf8(b: u8) {
    unsafe {
        let need = *core::ptr::addr_of!(UTF8_NEED);
        if need == 0 {
            let n = if b & 0xE0 == 0xC0 {
                2
            } else if b & 0xF0 == 0xE0 {
                3
            } else if b & 0xF8 == 0xF0 {
                4
            } else {
                0
            };
            if n == 0 {
                term_write_code(b'?');
                return;
            }
            let buf = &mut *core::ptr::addr_of_mut!(UTF8_BUF);
            buf[0] = b;
            *core::ptr::addr_of_mut!(UTF8_LEN) = 1;
            *core::ptr::addr_of_mut!(UTF8_NEED) = n;
            return;
        }
        let len = *core::ptr::addr_of!(UTF8_LEN);
        let buf = &mut *core::ptr::addr_of_mut!(UTF8_BUF);
        if len < 4 {
            buf[len] = b;
        }
        let new_len = len + 1;
        *core::ptr::addr_of_mut!(UTF8_LEN) = new_len;
        if new_len >= need {
            let s = core::str::from_utf8(&buf[..need]).ok();
            let code = s
                .and_then(|s| s.chars().next())
                .and_then(cyr_code)
                .unwrap_or(b'?');
            *core::ptr::addr_of_mut!(UTF8_LEN) = 0;
            *core::ptr::addr_of_mut!(UTF8_NEED) = 0;
            term_write_code(code);
        }
    }
}

pub fn console_write(bytes: &[u8]) {
    unsafe {
        if !*core::ptr::addr_of!(ACTIVE) {
            return;
        }
    }
    for &b in bytes {
        if b >= 0x80 {
            term_feed_utf8(b);
            continue;
        }
        // Сброс незавершённой UTF-8 последовательности при ASCII-байте.
        unsafe {
            *core::ptr::addr_of_mut!(UTF8_LEN) = 0;
            *core::ptr::addr_of_mut!(UTF8_NEED) = 0;
        }
        match b {
            b'\n' => term_newline(),
            b'\r' => unsafe {
                let row = *core::ptr::addr_of!(T_ROW);
                let col = *core::ptr::addr_of!(T_COL);
                *core::ptr::addr_of_mut!(T_COL) = 0;
                term_move_cursor(row, col);
            },
            0x08 => unsafe {
                let row = *core::ptr::addr_of!(T_ROW);
                let col = *core::ptr::addr_of!(T_COL);
                if col > 0 {
                    let new_col = col - 1;
                    let grid = &mut *core::ptr::addr_of_mut!(GRID);
                    grid[row][new_col] = b' ';
                    *core::ptr::addr_of_mut!(T_COL) = new_col;
                    term_move_cursor(row, col);
                }
            },
            b'\t' => {
                for _ in 0..4 {
                    term_write_code(b' ');
                }
            }
            0x10 => unsafe {
                let row = *core::ptr::addr_of!(T_ROW);
                let col = *core::ptr::addr_of!(T_COL);
                if col > 0 {
                    *core::ptr::addr_of_mut!(T_COL) = col - 1;
                    term_move_cursor(row, col);
                }
            },
            0x11 => unsafe {
                let row = *core::ptr::addr_of!(T_ROW);
                let col = *core::ptr::addr_of!(T_COL);
                if col + 1 < COLS {
                    *core::ptr::addr_of_mut!(T_COL) = col + 1;
                    term_move_cursor(row, col);
                }
            },
            0x12 => unsafe {
                let row = *core::ptr::addr_of!(T_ROW);
                let col = *core::ptr::addr_of!(T_COL);
                let grid = &mut *core::ptr::addr_of_mut!(GRID);
                for c in col..COLS {
                    grid[row][c] = b' ';
                }
                for c in col..COLS {
                    render_term_cell(row, c);
                }
                draw_term_cursor();
            },
            _ => term_write_code(b),
        }
    }
    refresh_mouse_cursor();
}

// --- Мышь, панель и UI ---

fn inside(x: i32, y: i32, rx: usize, ry: usize, rw: usize, rh: usize) -> bool {
    x >= rx as i32 && y >= ry as i32 && x < (rx + rw) as i32 && y < (ry + rh) as i32
}

pub fn mouse_event(x: i32, y: i32, buttons: u8, left_pressed: bool) {
    unsafe {
        let old_x = *core::ptr::addr_of!(MOUSE_X);
        let old_y = *core::ptr::addr_of!(MOUSE_Y);
        let was_drawn = *core::ptr::addr_of!(CURSOR_DRAWN);
        let active = *core::ptr::addr_of!(ACTIVE);
        if active && was_drawn && (old_x != x || old_y != y) {
            flush_rect_from_shadow(old_x.max(0) as usize, old_y.max(0) as usize, CURSOR_W + 1, CURSOR_H + 1);
        }
        *core::ptr::addr_of_mut!(MOUSE_X) = x.clamp(0, FB_W as i32 - 1);
        *core::ptr::addr_of_mut!(MOUSE_Y) = y.clamp(0, FB_H as i32 - 1);
        if !active {
            return;
        }
        *core::ptr::addr_of_mut!(CURSOR_DRAWN) = true;
        if left_pressed {
            *core::ptr::addr_of_mut!(CLICK_COUNT) += 1;
            *core::ptr::addr_of_mut!(LAST_CLICK_X) = x;
            *core::ptr::addr_of_mut!(LAST_CLICK_Y) = y;
            *core::ptr::addr_of_mut!(LAST_CLICK_BTN) = buttons;
            if inside(x, y, BTN_X, BTN_Y, BTN_W, BTN_H) {
                *core::ptr::addr_of_mut!(WANT_TEXT) = true;
            } else if inside(x, y, WIN_X, WIN_Y, WIN_W, WIN_H) {
                let was = *core::ptr::addr_of!(FOCUSED);
                *core::ptr::addr_of_mut!(FOCUSED) = true;
                if !was {
                    redraw_window();
                }
                draw_panel_status();
            } else {
                let was = *core::ptr::addr_of!(FOCUSED);
                *core::ptr::addr_of_mut!(FOCUSED) = false;
                if was {
                    redraw_window();
                }
                draw_panel_status();
            }
        }
        draw_mouse_cursor_overlay();
    }
}

pub fn poll_ui() {
    unsafe {
        if !*core::ptr::addr_of!(ACTIVE) {
            *core::ptr::addr_of_mut!(WANT_TEXT) = false;
            return;
        }
        if *core::ptr::addr_of!(WANT_TEXT) {
            switch_to_text();
            return;
        }
        let now = pit::ticks();
        let last = *core::ptr::addr_of!(LAST_TIME_TICK);
        if last == 0 || now.wrapping_sub(last) >= 100 {
            *core::ptr::addr_of_mut!(LAST_TIME_TICK) = now;
            draw_time_area();
            refresh_mouse_cursor();
        }
        let focus = if *core::ptr::addr_of!(FOCUSED) { 1u8 } else { 0u8 };
        if focus != *core::ptr::addr_of!(LAST_FOCUS_UI) {
            *core::ptr::addr_of_mut!(LAST_FOCUS_UI) = focus;
            draw_panel_status();
            refresh_mouse_cursor();
        }
        let layout = (if keyboard::layout_ru() { 2u8 } else { 0u8 })
            | (if keyboard::caps_on() { 1u8 } else { 0u8 });
        if layout != *core::ptr::addr_of!(LAST_LAYOUT_UI) {
            *core::ptr::addr_of_mut!(LAST_LAYOUT_UI) = layout;
            draw_panel_status();
            refresh_mouse_cursor();
        }
    }
}

pub fn print_status() {
    unsafe {
        let avail = *core::ptr::addr_of!(AVAILABLE);
        let active = *core::ptr::addr_of!(ACTIVE);
        if !avail {
            crate::oprintln!("gfx: VBE unavailable (VGA text mode only)");
            return;
        }
        crate::oprintln!(
            "gfx: VBE {}x{}x{} LFB phys=0x{:08x} virt=0x{:08x} active={}",
            FB_W,
            FB_H,
            BPP,
            *core::ptr::addr_of!(FB_PHYS),
            *core::ptr::addr_of!(FB_VIRT),
            if active { "yes" } else { "no" }
        );
        crate::oprintln!(
            "gfx: font bytes nonzero={}, terminal {}x{}, focus={}, mouse=({}, {}) clicks={} last=({}, {})",
            *core::ptr::addr_of!(FONT_NONZERO),
            COLS,
            ROWS,
            if *core::ptr::addr_of!(FOCUSED) { "terminal" } else { "none" },
            *core::ptr::addr_of!(MOUSE_X),
            *core::ptr::addr_of!(MOUSE_Y),
            *core::ptr::addr_of!(CLICK_COUNT),
            *core::ptr::addr_of!(LAST_CLICK_X),
            *core::ptr::addr_of!(LAST_CLICK_Y)
        );
    }
}

pub fn mouse_pos() -> (i32, i32) {
    unsafe {
        (
            *core::ptr::addr_of!(MOUSE_X),
            *core::ptr::addr_of!(MOUSE_Y),
        )
    }
}

