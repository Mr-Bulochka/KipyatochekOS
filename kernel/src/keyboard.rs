use crate::io::inb;

static mut SHIFT: bool = false;
static mut EXTENDED: bool = false;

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

pub fn read_char() -> Option<u8> {
    unsafe {
        if inb(0x64) & 0x01 == 0 {
            return None;
        }
        let scancode = inb(0x60);

        if scancode == 0xE0 {
            EXTENDED = true;
            return None;
        }
        if EXTENDED {
            EXTENDED = false;
            if scancode == 0x1C {
                return Some(b'\n');
            }
            return None;
        }

        match scancode {
            0x2A | 0x36 => {
                SHIFT = true;
                return None;
            }
            0xAA | 0xB6 => {
                SHIFT = false;
                return None;
            }
            _ => {}
        }

        if scancode & 0x80 != 0 {
            return None;
        }

        let c = *MAP.get(scancode as usize)?;
        if c == 0 {
            return None;
        }
        Some(if SHIFT { shifted(c) } else { c })
    }
}
