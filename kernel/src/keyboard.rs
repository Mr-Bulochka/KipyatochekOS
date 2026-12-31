use crate::io::inb;
use core::sync::atomic::{AtomicU32, Ordering};

// Состояние декодера скан-кодов (трогает только обработчик IRQ1).
static mut SHIFT: bool = false;
static mut CTRL_L: bool = false;
static mut CTRL_R: bool = false;
static mut ALT: bool = false;
static mut CAPS: bool = false;
static mut LAYOUT_RU: bool = false;
static mut EXTENDED: bool = false;

// Кольцевой буфер байтов ввода: IRQ1 пишет, shell/программы читают.
const BUF_SIZE: usize = 128;
static mut BUF: [u8; BUF_SIZE] = [0; BUF_SIZE];
static HEAD: AtomicU32 = AtomicU32::new(0);
static TAIL: AtomicU32 = AtomicU32::new(0);

const MAP_EN: [u8; 0x3A] = [
    0x00, 0x1B, b'1', b'2', b'3', b'4', b'5', b'6', b'7', b'8', b'9', b'0', b'-', b'=', 0x08, b'\t',
    b'q', b'w', b'e', b'r', b't', b'y', b'u', b'i', b'o', b'p', b'[', b']', b'\n', 0x00, b'a', b's',
    b'd', b'f', b'g', b'h', b'j', b'k', b'l', b';', b'\'', b'`', 0x00, b'\\', b'z', b'x', b'c', b'v',
    b'b', b'n', b'm', b',', b'.', b'/', 0x00, 0x00, 0x00, b' ',
];

// Русская раскладка ЙЦУКЕН (нижний регистр, UTF-8).
const RU_MAP: [&str; 0x3A] = [
    "", "", "1", "2", "3", "4", "5", "6", "7", "8", "9", "0", "-", "=", "", "	",
    "й", "ц", "у", "к", "е", "н", "г", "ш", "щ", "з", "х", "ъ", "
", "", "ф", "ы",
    "в", "а", "п", "р", "о", "л", "д", "ж", "э", "ё", "", "", "я", "ч", "с", "м",
    "и", "т", "ь", "б", "ю", ".", "", "", "", " ",
];

fn shifted(c: u8) -> u8 {
    match c {
        b'a'..=b'z' => c - 32,
        b'1' => b'!',
        b'2' => b'@',
        b'3' => b'#',
        b'4' => b'$',
        b'5' => b'%',
        b'6' => b'^',
        b'7' => b'&',
        b'8' => b'*',
        b'9' => b'(',
        b'0' => b')',
        b'-' => b'_',
        b'=' => b'+',
        b'[' => b'{',
        b']' => b'}',
        b';' => b':',
        b'\'' => b'"',
        b'`' => b'~',
        b'\\' => b'|',
        b',' => b'<',
        b'.' => b'>',
        b'/' => b'?',
        other => other,
    }
}

fn push_byte(c: u8) {
    let head = HEAD.load(Ordering::Relaxed);
    let tail = TAIL.load(Ordering::Relaxed);
    if head.wrapping_sub(tail) as usize >= BUF_SIZE {
        return; // буфер переполнен — символ теряется
    }
    unsafe {
        let buf = &mut *core::ptr::addr_of_mut!(BUF);
        buf[(head as usize) % BUF_SIZE] = c;
    }
    HEAD.store(head.wrapping_add(1), Ordering::Release);
    crate::sched::wake_kind(crate::sched::BlockKind::Input);
}

fn push_str(s: &str) {
    for b in s.bytes() {
        push_byte(b);
    }
}

fn push_char(ch: char) {
    let mut buf = [0u8; 4];
    let s = ch.encode_utf8(&mut buf);
    push_str(s);
}

fn ru_upper(c: char) -> char {
    match c {
        'а'..='я' => char::from_u32(c as u32 - 0x20).unwrap_or(c),
        'ё' => 'Ё',
        other => other,
    }
}

pub fn layout_ru() -> bool {
    unsafe { *core::ptr::addr_of!(LAYOUT_RU) }
}

pub fn set_layout_ru(ru: bool) {
    unsafe {
        *core::ptr::addr_of_mut!(LAYOUT_RU) = ru;
    }
}

pub fn toggle_layout() -> bool {
    let v = !layout_ru();
    set_layout_ru(v);
    v
}

pub fn caps_on() -> bool {
    unsafe { *core::ptr::addr_of!(CAPS) }
}

pub fn layout_name() -> &'static str {
    if layout_ru() {
        "ru"
    } else {
        "en"
    }
}

fn handle_normal(scancode: u8, shift: bool, ctrl: bool, alt: bool, caps: bool, ru: bool) {
    if ctrl && scancode == 0x2E {
        crate::user::on_ctrl_c();
        return;
    }
    if ctrl && scancode == 0x2C {
        crate::user::on_ctrl_z();
        return;
    }
    if ctrl && scancode == 0x26 {
        // Ctrl+L — очистка экрана (передаём управляющий байт shell).
        push_byte(0x0C);
        return;
    }
    if ctrl && scancode == 0x2D {
        // Ctrl+X
        push_byte(0x18);
        return;
    }
    if ctrl && scancode == 0x16 {
        // Ctrl+V
        push_byte(0x16);
        return;
    }
    if ctrl && scancode == 0x2F {
        // Ctrl+U — очистить строку
        push_byte(0x15);
        return;
    }
    if ctrl && scancode == 0x20 {
        // Ctrl+D
        push_byte(0x04);
        return;
    }
    if alt {
        // Alt+1..4 переключают виртуальные консоли в других ОС; здесь игнорируем.
    }
    if ru {
        if (scancode as usize) < RU_MAP.len() {
            let s = RU_MAP[scancode as usize];
            if !s.is_empty() {
                let first = s.as_bytes()[0];
                if first >= 0x80 {
                    let mut chars = s.chars();
                    if let Some(ch) = chars.next() {
                        let up = shift ^ caps;
                        let ch2 = if up { ru_upper(ch) } else { ch };
                        push_char(ch2);
                    }
                } else {
                    let c = first;
                    let out = if shift { shifted(c) } else { c };
                    push_byte(out);
                }
            }
        }
        return;
    }
    let c = match MAP_EN.get(scancode as usize) {
        Some(&c) if c != 0 => c,
        _ => return,
    };
    let is_letter = c.is_ascii_lowercase();
    let out = if is_letter {
        if shift ^ caps {
            c - 32
        } else {
            c
        }
    } else if shift {
        shifted(c)
    } else {
        c
    };
    push_byte(out);
}

/// Обработчик IRQ1: читает скан-код из порта 0x60 и кладёт символ в буфер.
pub fn on_irq() {
    let scancode = unsafe { inb(0x60) };
    unsafe {
        let shift = &mut *core::ptr::addr_of_mut!(SHIFT);
        let ctrl_l = &mut *core::ptr::addr_of_mut!(CTRL_L);
        let ctrl_r = &mut *core::ptr::addr_of_mut!(CTRL_R);
        let alt = &mut *core::ptr::addr_of_mut!(ALT);
        let caps = &mut *core::ptr::addr_of_mut!(CAPS);
        let layout = &mut *core::ptr::addr_of_mut!(LAYOUT_RU);
        let extended = &mut *core::ptr::addr_of_mut!(EXTENDED);

        if scancode == 0xE0 {
            *extended = true;
            return;
        }
        if *extended {
            *extended = false;
            let release = scancode & 0x80 != 0;
            let code = scancode & 0x7F;
            match code {
                0x1D => {
                    *ctrl_r = !release;
                    return;
                }
                0x38 => {
                    *alt = !release;
                    return;
                }
                0x1C => {
                    if !release {
                        push_byte(b'\n');
                    }
                    return;
                }
                0x48 => {
                    if !release {
                        push_str("\x1b[A");
                    }
                    return;
                }
                0x50 => {
                    if !release {
                        push_str("\x1b[B");
                    }
                    return;
                }
                0x4D => {
                    if !release {
                        push_str("\x1b[C");
                    }
                    return;
                }
                0x4B => {
                    if !release {
                        push_str("\x1b[D");
                    }
                    return;
                }
                0x47 => {
                    if !release {
                        push_str("\x1b[H");
                    }
                    return;
                }
                0x4F => {
                    if !release {
                        push_str("\x1b[F");
                    }
                    return;
                }
                0x49 => {
                    if !release {
                        push_str("\x1b[5~");
                    }
                    return;
                }
                0x51 => {
                    if !release {
                        push_str("\x1b[6~");
                    }
                    return;
                }
                0x52 => {
                    if !release {
                        push_str("\x1b[2~");
                    }
                    return;
                }
                0x53 => {
                    if !release {
                        push_str("\x1b[3~");
                    }
                    return;
                }
                _ => return,
            }
        }

        let ctrl = *ctrl_l || *ctrl_r;
        let shift_now = *shift;

        match scancode {
            0x1D => {
                *ctrl_l = true;
                return;
            }
            0x9D => {
                *ctrl_l = false;
                return;
            }
            0x38 => {
                *alt = true;
                return;
            }
            0xB8 => {
                *alt = false;
                return;
            }
            0x2A | 0x36 => {
                // Ctrl+Shift или Alt+Shift переключает раскладку.
                if ctrl || *alt {
                    *layout = !*layout;
                    *shift = true;
                    return;
                }
                *shift = true;
                return;
            }
            0xAA | 0xB6 => {
                *shift = false;
                return;
            }
            0x3A => {
                *caps = !*caps;
                return;
            }
            0xBA => return,
            _ => {}
        }

        if scancode & 0x80 != 0 {
            return;
        }

        // Функциональные клавиши F1..F12.
        let fkey = match scancode {
            0x3B => Some(1),
            0x3C => Some(2),
            0x3D => Some(3),
            0x3E => Some(4),
            0x3F => Some(5),
            0x40 => Some(6),
            0x41 => Some(7),
            0x42 => Some(8),
            0x43 => Some(9),
            0x44 => Some(10),
            0x57 => Some(11),
            0x58 => Some(12),
            _ => None,
        };
        if let Some(n) = fkey {
            match n {
                1 => {
                    if crate::gfx::is_active() {
                        crate::gfx::request_text_mode();
                    } else {
                        push_str("\x1bOP");
                    }
                }
                2 => push_str("\x1bOQ"),
                3 => push_str("\x1bOR"),
                4 => push_str("\x1bOS"),
                5 => push_str("\x1b[15~"),
                6 => push_str("\x1b[17~"),
                7 => push_str("\x1b[18~"),
                8 => push_str("\x1b[19~"),
                9 => push_str("\x1b[20~"),
                10 => push_str("\x1b[21~"),
                11 => push_str("\x1b[23~"),
                12 => push_str("\x1b[24~"),
                _ => {}
            }
            return;
        }

        handle_normal(scancode, shift_now, ctrl, *alt, *caps, *layout);
    }
}

/// Достаёт следующий байт из буфера (не блокируется).
pub fn pop_char() -> Option<u8> {
    let tail = TAIL.load(Ordering::Relaxed);
    let head = HEAD.load(Ordering::Acquire);
    if tail == head {
        return None;
    }
    let c = unsafe {
        let buf = &*core::ptr::addr_of!(BUF);
        buf[(tail as usize) % BUF_SIZE]
    };
    TAIL.store(tail.wrapping_add(1), Ordering::Release);
    Some(c)
}
