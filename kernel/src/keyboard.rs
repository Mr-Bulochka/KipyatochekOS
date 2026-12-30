use crate::io::inb;
use core::sync::atomic::{AtomicU32, Ordering};

// Состояние декодера скан-кодов (трогает только обработчик IRQ1).
static mut SHIFT: bool = false;
static mut CTRL: bool = false;
static mut EXTENDED: bool = false;

// Кольцевой буфер символов: IRQ1 пишет, shell читает.
const BUF_SIZE: usize = 64;
static mut BUF: [u8; BUF_SIZE] = [0; BUF_SIZE];
static HEAD: AtomicU32 = AtomicU32::new(0);
static TAIL: AtomicU32 = AtomicU32::new(0);

const MAP: [u8; 0x3A] = [
    0x00, 0x1B, b'1', b'2', b'3', b'4', b'5', b'6', b'7', b'8', b'9', b'0', b'-', b'=', 0x08, b'\t',
    b'q', b'w', b'e', b'r', b't', b'y', b'u', b'i', b'o', b'p', b'[', b']', b'\n', 0x00, b'a', b's',
    b'd', b'f', b'g', b'h', b'j', b'k', b'l', b';', b'\'', b'`', 0x00, b'\\', b'z', b'x', b'c', b'v',
    b'b', b'n', b'm', b',', b'.', b'/', 0x00, 0x00, 0x00, b' ',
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

fn push_char(c: u8) {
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
}

/// Обработчик IRQ1: читает скан-код из порта 0x60 и кладёт символ в буфер.
pub fn on_irq() {
    let scancode = unsafe { inb(0x60) };
    unsafe {
        let shift = &mut *core::ptr::addr_of_mut!(SHIFT);
        let ctrl = &mut *core::ptr::addr_of_mut!(CTRL);
        let extended = &mut *core::ptr::addr_of_mut!(EXTENDED);

        if scancode == 0xE0 {
            *extended = true;
            return;
        }
        if *extended {
            *extended = false;
            if scancode == 0x1C {
                push_char(b'\n');
            }
            return;
        }

        match scancode {
            0x1D => {
                *ctrl = true;
                return;
            }
            0x9D => {
                *ctrl = false;
                return;
            }
            0x2A | 0x36 => {
                *shift = true;
                return;
            }
            0xAA | 0xB6 => {
                *shift = false;
                return;
            }
            _ => {}
        }

        if scancode & 0x80 != 0 {
            return;
        }

        // Ctrl+C посылает SIGINT текущему foreground-процессу.
        if *ctrl && scancode == 0x2E {
            crate::user::on_ctrl_c();
            return;
        }

        let c = match MAP.get(scancode as usize) {
            Some(&c) if c != 0 => c,
            _ => return,
        };
        push_char(if *shift { shifted(c) } else { c });
    }
}

/// Достаёт следующий символ из буфера (не блокируется).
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
