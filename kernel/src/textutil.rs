// Общие утилиты для текстовых команд: строки, числа, шаблоны, буферы ввода.

use crate::out;
use crate::ramfs;

const INPUT_CAP: usize = 64 * 1024;
static mut INPUT_BUF: [u8; INPUT_CAP] = [0; INPUT_CAP];

/// Итератор по строкам: возвращает строки без завершающего '\n' (и без '\r').
pub struct Lines<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Lines<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub fn next_line(&mut self) -> Option<&'a [u8]> {
        if self.pos >= self.data.len() {
            return None;
        }
        let start = self.pos;
        let mut end = start;
        while end < self.data.len() && self.data[end] != b'\n' {
            end += 1;
        }
        self.pos = if end < self.data.len() { end + 1 } else { end };
        let mut line = &self.data[start..end];
        if line.last() == Some(&b'\r') {
            line = &line[..line.len() - 1];
        }
        Some(line)
    }
}

impl<'a> Iterator for Lines<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<Self::Item> {
        self.next_line()
    }
}

pub fn digit_val(c: u8) -> Option<u32> {
    match c {
        b'0'..=b'9' => Some((c - b'0') as u32),
        b'a'..=b'z' => Some((c - b'a' + 10) as u32),
        b'A'..=b'Z' => Some((c - b'A' + 10) as u32),
        _ => None,
    }
}

/// Разбирает целое число: десятичное, 0x..., 0b..., 0o..., со знаком.
pub fn parse_i64(s: &str) -> Option<i64> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let bytes = s.as_bytes();
    let mut i = 0;
    let mut neg = false;
    if bytes[0] == b'-' {
        neg = true;
        i = 1;
    } else if bytes[0] == b'+' {
        i = 1;
    }
    if i >= bytes.len() {
        return None;
    }
    let mut base = 10u32;
    if bytes[i] == b'0' && i + 1 < bytes.len() {
        match bytes[i + 1] {
            b'x' | b'X' => {
                base = 16;
                i += 2;
            }
            b'b' | b'B' => {
                base = 2;
                i += 2;
            }
            b'o' | b'O' => {
                base = 8;
                i += 2;
            }
            _ => {}
        }
    }
    if i >= bytes.len() {
        return None;
    }
    let mut val: u64 = 0;
    while i < bytes.len() {
        let d = digit_val(bytes[i])?;
        if d >= base {
            return None;
        }
        val = val.checked_mul(base as u64)?.checked_add(d as u64)?;
        i += 1;
    }
    if neg {
        if val > (i64::MAX as u64) + 1 {
            None
        } else if val == (i64::MAX as u64) + 1 {
            Some(i64::MIN)
        } else {
            Some(-(val as i64))
        }
    } else if val > i64::MAX as u64 {
        None
    } else {
        Some(val as i64)
    }
}

/// Разбирает число в заданной системе счисления (2..36).
pub fn parse_base(s: &str, base: u32) -> Option<i64> {
    if !(2..=36).contains(&base) {
        return None;
    }
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let bytes = s.as_bytes();
    let mut i = 0;
    let mut neg = false;
    if bytes[0] == b'-' {
        neg = true;
        i = 1;
    } else if bytes[0] == b'+' {
        i = 1;
    }
    if i + 1 < bytes.len() && bytes[i] == b'0' {
        let skip = match (base, bytes[i + 1]) {
            (16, b'x') | (16, b'X') => true,
            (2, b'b') | (2, b'B') => true,
            (8, b'o') | (8, b'O') => true,
            _ => false,
        };
        if skip {
            i += 2;
        }
    }
    if i >= bytes.len() {
        return None;
    }
    let mut val: u64 = 0;
    while i < bytes.len() {
        let d = digit_val(bytes[i])?;
        if d >= base {
            return None;
        }
        val = val.checked_mul(base as u64)?.checked_add(d as u64)?;
        i += 1;
    }
    if neg {
        if val > (i64::MAX as u64) + 1 {
            None
        } else if val == (i64::MAX as u64) + 1 {
            Some(i64::MIN)
        } else {
            Some(-(val as i64))
        }
    } else if val > i64::MAX as u64 {
        None
    } else {
        Some(val as i64)
    }
}

/// Форматирует число в системе счисления 2..36. Возвращает срез внутри `buf`.
pub fn format_base(value: i64, base: u32, upper: bool, buf: &mut [u8]) -> &[u8] {
    const LOWER: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    const UPPER: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let digits = if upper { UPPER } else { LOWER };
    let base = base.clamp(2, 36) as u64;
    let neg = value < 0;
    let mut v = value.unsigned_abs();
    let mut pos = buf.len();
    if v == 0 {
        if pos == 0 {
            return &[];
        }
        pos -= 1;
        buf[pos] = b'0';
    } else {
        while v > 0 && pos > 0 {
            pos -= 1;
            buf[pos] = digits[(v % base) as usize];
            v /= base;
        }
    }
    if neg && pos > 0 {
        pos -= 1;
        buf[pos] = b'-';
    }
    &buf[pos..]
}

/// Загружает входные данные: файлы (склеиваются) или stdin, если файлов нет.
pub fn load_input(files: &[&str]) -> Result<&'static [u8], &'static str> {
    if files.is_empty() {
        return out::stdin().ok_or("no input (give a file or use a pipe)");
    }
    if files.len() == 1 {
        if files[0] == "-" {
            return out::stdin().ok_or("no input on stdin");
        }
        return ramfs::read_file(files[0]).ok_or("no such file");
    }
    unsafe {
        let buf = &mut *core::ptr::addr_of_mut!(INPUT_BUF);
        let mut len = 0usize;
        for f in files {
            let data = if *f == "-" {
                out::stdin().ok_or("no input on stdin")?
            } else {
                ramfs::read_file(f).ok_or("no such file")?
            };
            if len > 0 && buf[len - 1] != b'\n' && !data.is_empty() {
                if len >= INPUT_CAP {
                    return Err("input too large");
                }
                buf[len] = b'\n';
                len += 1;
            }
            if len + data.len() > INPUT_CAP {
                return Err("input too large");
            }
            buf[len..len + data.len()].copy_from_slice(data);
            len += data.len();
        }
        Ok(&buf[..len])
    }
}

/// Сравнение без учёта регистра для ASCII.
pub fn eq_ignore_case(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(x, y)| x.to_ascii_lowercase() == y.to_ascii_lowercase())
}

/// Простой glob: * и ?.
pub fn glob_match(pat: &[u8], text: &[u8]) -> bool {
    let mut p = 0usize;
    let mut t = 0usize;
    let mut star: Option<usize> = None;
    let mut match_pos = 0usize;
    while t < text.len() {
        if p < pat.len() && (pat[p] == b'?' || pat[p] == text[t]) {
            p += 1;
            t += 1;
        } else if p < pat.len() && pat[p] == b'*' {
            star = Some(p);
            p += 1;
            match_pos = t;
        } else if let Some(s) = star {
            p = s + 1;
            match_pos += 1;
            t = match_pos;
        } else {
            return false;
        }
    }
    while p < pat.len() && pat[p] == b'*' {
        p += 1;
    }
    p == pat.len()
}

fn char_eq(pat: u8, text: u8, ic: bool) -> bool {
    if ic {
        pat.to_ascii_lowercase() == text.to_ascii_lowercase()
    } else {
        pat == text
    }
}

fn match_here(pat: &[u8], text: &[u8], ic: bool) -> bool {
    if pat.is_empty() {
        return true;
    }
    if pat.len() >= 2 && pat[1] == b'*' {
        let mut i = 0usize;
        loop {
            if match_here(&pat[2..], &text[i..], ic) {
                return true;
            }
            if i >= text.len() || !(pat[0] == b'.' || char_eq(pat[0], text[i], ic)) {
                return false;
            }
            i += 1;
        }
    }
    if pat[0] == b'$' && pat.len() == 1 {
        return text.is_empty();
    }
    if text.is_empty() {
        return false;
    }
    if pat[0] == b'.' || char_eq(pat[0], text[0], ic) {
        return match_here(&pat[1..], &text[1..], ic);
    }
    false
}

/// Простое регулярное выражение: ^, $, ., *.
pub fn regex_match(pat: &[u8], text: &[u8], ic: bool) -> bool {
    let anchored = pat.first() == Some(&b'^');
    let pat = if anchored { &pat[1..] } else { pat };
    if anchored {
        return match_here(pat, text, ic);
    }
    for i in 0..=text.len() {
        if match_here(pat, &text[i..], ic) {
            return true;
        }
    }
    false
}
