// Shell ядра: строка ввода, история, разбор команд, кавычки, переменные,
// пайпы (|), перенаправления (> >> <), ; && ||, алиасы и вызов команд.

use crate::commands;
use crate::console;
use crate::state;
use crate::{errln, keyboard, out, sched};
use core::fmt::{self, Write};

const MAX_LINE: usize = 256;
const HISTORY_LEN: usize = 16;
const MAX_TOKENS: usize = 48;
const ARENA_CAP: usize = 4096;
const MAX_DEPTH: usize = 4;
const MAX_STAGES: usize = 16;
const MAX_ARGS: usize = 32;

static mut LINE: [u8; MAX_LINE] = [0; MAX_LINE];
static mut LEN: usize = 0;
static mut CURSOR: usize = 0;
static mut HIST_POS: usize = 0;
static mut ESC_STATE: u8 = 0;
static mut ESC_NUM: u32 = 0;
static mut UTF8_BUF: [u8; 4] = [0; 4];
static mut UTF8_LEN: usize = 0;
static mut UTF8_NEED: usize = 0;
static mut HISTORY: [[u8; MAX_LINE]; HISTORY_LEN] = [[0; MAX_LINE]; HISTORY_LEN];
static mut HIST_COUNT: usize = 0;
static mut HIST_NEXT: usize = 0;
static mut CURRENT_DEPTH: usize = 0;

#[derive(Clone, Copy, PartialEq)]
enum TokKind {
    Word,
    Pipe,
    Out,
    Append,
    In,
    Semi,
    And,
    Or,
    Amp,
}

#[derive(Clone, Copy)]
struct Token {
    kind: TokKind,
    off: u16,
    len: u16,
}

static mut ARENAS: [[u8; ARENA_CAP]; MAX_DEPTH] = [[0; ARENA_CAP]; MAX_DEPTH];

fn prompt() {
    console::write_str("> ");
}

pub fn run() -> ! {
    kprintln_banner();
    prompt();
    loop {
        while let Some(c) = keyboard::pop_char() {
            handle(c);
        }
        crate::net::poll();
        crate::gfx::poll_ui();
        sched::yield_now();
    }
}

fn kprintln_banner() {
    crate::kprintln!();
    crate::kprintln!("kOS experimental kernel (Rust) - milestone 11");
    crate::kprintln!("{} commands, job control, signals, heap/mmap, keyboard layouts, network, FAT32, VBE graphics", commands::COMMANDS.len());
    crate::kprintln!("Type 'help' for commands.");
    crate::kprintln!();
}

fn emit_cursor_left(n: usize) {
    for _ in 0..n {
        console::write_bytes(&[0x10]);
    }
}

fn emit_cursor_right(n: usize) {
    for _ in 0..n {
        console::write_bytes(&[0x11]);
    }
}

fn line_snapshot() -> ([u8; MAX_LINE], usize, usize) {
    unsafe {
        (
            *core::ptr::addr_of!(LINE),
            *core::ptr::addr_of!(LEN),
            *core::ptr::addr_of!(CURSOR),
        )
    }
}

fn prev_boundary(pos: usize) -> usize {
    let (line, _, _) = line_snapshot();
    if pos == 0 {
        return 0;
    }
    let mut p = pos - 1;
    while p > 0 && line[p] & 0xC0 == 0x80 {
        p -= 1;
    }
    p
}

fn next_boundary(pos: usize) -> usize {
    let (line, len, _) = line_snapshot();
    if pos >= len {
        return len;
    }
    let mut p = pos + 1;
    while p < len && line[p] & 0xC0 == 0x80 {
        p += 1;
    }
    p
}

fn insert_bytes(bytes: &[u8]) {
    unsafe {
        let line = &mut *core::ptr::addr_of_mut!(LINE);
        let len = &mut *core::ptr::addr_of_mut!(LEN);
        let cursor = &mut *core::ptr::addr_of_mut!(CURSOR);
        if bytes.is_empty() || *len + bytes.len() >= MAX_LINE - 1 {
            return;
        }
        let at = *cursor;
        let n = bytes.len();
        let mut i = *len;
        while i > at {
            i -= 1;
            line[i + n] = line[i];
        }
        line[at..at + n].copy_from_slice(bytes);
        *len += n;
        *cursor = at + n;
        console::write_bytes(&line[at..*len]);
        let back = *len - *cursor;
        emit_cursor_left(back);
    }
}

fn redraw_tail(start: usize, target: usize) {
    let (line, len, _) = line_snapshot();
    if start < len {
        console::write_bytes(&line[start..len]);
    }
    console::write_bytes(&[b' ']);
    let visual_end = len + 1;
    if visual_end > target {
        emit_cursor_left(visual_end - target);
    }
}

fn delete_at_cursor() {
    unsafe {
        let line = &mut *core::ptr::addr_of_mut!(LINE);
        let len = &mut *core::ptr::addr_of_mut!(LEN);
        let cursor = &mut *core::ptr::addr_of_mut!(CURSOR);
        if *cursor >= *len {
            return;
        }
        let end = next_boundary(*cursor);
        let n = end - *cursor;
        for i in end..*len {
            line[i - n] = line[i];
        }
        *len -= n;
        let at = *cursor;
        redraw_tail(at, at);
    }
}

fn backspace_key() {
    unsafe {
        let line = &mut *core::ptr::addr_of_mut!(LINE);
        let len = &mut *core::ptr::addr_of_mut!(LEN);
        let cursor = &mut *core::ptr::addr_of_mut!(CURSOR);
        if *cursor == 0 {
            return;
        }
        let start = prev_boundary(*cursor);
        let n = *cursor - start;
        for i in *cursor..*len {
            line[i - n] = line[i];
        }
        *len -= n;
        *cursor = start;
        emit_cursor_left(n);
        redraw_tail(start, start);
    }
}

fn clear_input_line() {
    unsafe {
        let len = *core::ptr::addr_of!(LEN);
        let cursor = *core::ptr::addr_of!(CURSOR);
        emit_cursor_left(cursor);
        for _ in 0..len {
            console::write_bytes(&[b' ']);
        }
        emit_cursor_left(len);
        *core::ptr::addr_of_mut!(LEN) = 0;
        *core::ptr::addr_of_mut!(CURSOR) = 0;
    }
}

fn history_entry(idx: usize, out: &mut [u8; MAX_LINE]) -> usize {
    unsafe {
        let count = *core::ptr::addr_of!(HIST_COUNT);
        if idx >= count {
            return 0;
        }
        let next = *core::ptr::addr_of!(HIST_NEXT);
        let start = if count < HISTORY_LEN { 0 } else { next };
        let slot = (start + idx) % HISTORY_LEN;
        let history = &*core::ptr::addr_of!(HISTORY);
        let entry = &history[slot];
        let n = entry.iter().position(|&b| b == 0).unwrap_or(MAX_LINE);
        out[..n].copy_from_slice(&entry[..n]);
        n
    }
}

fn load_input_line(text: &[u8]) {
    clear_input_line();
    unsafe {
        let line = &mut *core::ptr::addr_of_mut!(LINE);
        let n = text.len().min(MAX_LINE - 1);
        line[..n].copy_from_slice(&text[..n]);
        *core::ptr::addr_of_mut!(LEN) = n;
        *core::ptr::addr_of_mut!(CURSOR) = n;
        console::write_bytes(&line[..n]);
    }
}

fn history_up() {
    unsafe {
        let count = *core::ptr::addr_of!(HIST_COUNT);
        let pos = &mut *core::ptr::addr_of_mut!(HIST_POS);
        if count == 0 || *pos == 0 {
            return;
        }
        *pos -= 1;
        let mut buf = [0u8; MAX_LINE];
        let n = history_entry(*pos, &mut buf);
        load_input_line(&buf[..n]);
    }
}

fn history_down() {
    unsafe {
        let count = *core::ptr::addr_of!(HIST_COUNT);
        let pos = &mut *core::ptr::addr_of_mut!(HIST_POS);
        if *pos >= count {
            return;
        }
        *pos += 1;
        if *pos >= count {
            load_input_line(&[]);
        } else {
            let mut buf = [0u8; MAX_LINE];
            let n = history_entry(*pos, &mut buf);
            load_input_line(&buf[..n]);
        }
    }
}

fn function_key(n: u32) {
    console::write_str("\n");
    match n {
        1 => {
            commands::print_help(&[]);
        }
        2 => {
            console::clear();
        }
        3 => {
            print_history();
        }
        4 => {
            sched::print_tasks();
        }
        5 | 12 => {
            keyboard::toggle_layout();
            crate::oprintln!("layout: {}", keyboard::layout_name());
        }
        6 => {
            crate::job::print_jobs();
        }
        7 => {
            let _ = commands::run("df", &[]);
        }
        8 => {
            let _ = commands::run("mount", &[]);
        }
        9 => {
            let _ = commands::run("free", &[]);
        }
        10 => {
            let _ = commands::run("uptime", &[]);
        }
        11 => {
            let _ = commands::run("version", &[]);
        }
        _ => {}
    }
    prompt();
    let (line, len, cursor) = line_snapshot();
    if len > 0 {
        console::write_bytes(&line[..len]);
    }
    if len > cursor {
        emit_cursor_left(len - cursor);
    }
}

fn handle_normal(c: u8) {
    if c >= 0x80 {
        unsafe {
            let buf = &mut *core::ptr::addr_of_mut!(UTF8_BUF);
            let ulen = &mut *core::ptr::addr_of_mut!(UTF8_LEN);
            let need = &mut *core::ptr::addr_of_mut!(UTF8_NEED);
            if *ulen == 0 {
                *need = if c & 0xE0 == 0xC0 {
                    2
                } else if c & 0xF0 == 0xE0 {
                    3
                } else if c & 0xF8 == 0xF0 {
                    4
                } else {
                    0
                };
                if *need == 0 {
                    return;
                }
            }
            buf[*ulen] = c;
            *ulen += 1;
            if *ulen == *need {
                let bytes = *buf;
                let n = *ulen;
                *ulen = 0;
                *need = 0;
                insert_bytes(&bytes[..n]);
            }
        }
        return;
    }
    match c {
        b'\n' | b'\r' => {
            console::write_str("\n");
            let (line, len, _) = line_snapshot();
            let text = unsafe { core::str::from_utf8_unchecked(&line[..len]) };
            execute_line(text);
            unsafe {
                *core::ptr::addr_of_mut!(LEN) = 0;
                *core::ptr::addr_of_mut!(CURSOR) = 0;
                *core::ptr::addr_of_mut!(HIST_POS) = *core::ptr::addr_of!(HIST_COUNT);
                *core::ptr::addr_of_mut!(UTF8_LEN) = 0;
                *core::ptr::addr_of_mut!(UTF8_NEED) = 0;
            }
            prompt();
        }
        0x08 | 0x7F => backspace_key(),
        0x0C => {
            console::clear();
            prompt();
            let (line, len, cursor) = line_snapshot();
            if len > 0 {
                console::write_bytes(&line[..len]);
            }
            if len > cursor {
                emit_cursor_left(len - cursor);
            }
        }
        0x15 => clear_input_line(),
        0x09 => insert_bytes(b"    "),
        0x20..=0x7E => insert_bytes(&[c]),
        _ => {}
    }
}

fn handle(c: u8) {
    unsafe {
        let state = &mut *core::ptr::addr_of_mut!(ESC_STATE);
        match *state {
            0 => {
                if c == 0x1B {
                    *state = 1;
                    return;
                }
                handle_normal(c);
            }
            1 => {
                if c == b'[' {
                    *state = 2;
                    *core::ptr::addr_of_mut!(ESC_NUM) = 0;
                } else if c == b'O' {
                    *state = 3;
                } else {
                    *state = 0;
                }
            }
            2 => {
                let cursor = &mut *core::ptr::addr_of_mut!(CURSOR);
                let len = *core::ptr::addr_of!(LEN);
                match c {
                    b'A' => {
                        history_up();
                        *state = 0;
                    }
                    b'B' => {
                        history_down();
                        *state = 0;
                    }
                    b'C' => {
                        if *cursor < len {
                            let next = next_boundary(*cursor);
                            emit_cursor_right(next - *cursor);
                            *cursor = next;
                        }
                        *state = 0;
                    }
                    b'D' => {
                        if *cursor > 0 {
                            let prev = prev_boundary(*cursor);
                            emit_cursor_left(*cursor - prev);
                            *cursor = prev;
                        }
                        *state = 0;
                    }
                    b'H' => {
                        emit_cursor_left(*cursor);
                        *cursor = 0;
                        *state = 0;
                    }
                    b'F' => {
                        if *cursor < len {
                            emit_cursor_right(len - *cursor);
                            *cursor = len;
                        }
                        *state = 0;
                    }
                    b'0'..=b'9' => {
                        let num = &mut *core::ptr::addr_of_mut!(ESC_NUM);
                        *num = num.wrapping_mul(10).wrapping_add((c - b'0') as u32);
                        *state = 4;
                    }
                    b'~' => *state = 0,
                    _ => *state = 0,
                }
            }
            3 => {
                match c {
                    b'P' => function_key(1),
                    b'Q' => function_key(2),
                    b'R' => function_key(3),
                    b'S' => function_key(4),
                    _ => {}
                }
                *state = 0;
            }
            4 => {
                if c == b'~' {
                    let num = *core::ptr::addr_of!(ESC_NUM);
                    match num {
                        1 | 7 => {
                            let cursor = &mut *core::ptr::addr_of_mut!(CURSOR);
                            emit_cursor_left(*cursor);
                            *cursor = 0;
                        }
                        4 | 8 => {
                            let cursor = &mut *core::ptr::addr_of_mut!(CURSOR);
                            let len = *core::ptr::addr_of!(LEN);
                            if *cursor < len {
                                emit_cursor_right(len - *cursor);
                                *cursor = len;
                            }
                        }
                        3 => delete_at_cursor(),
                        5 => history_up(),
                        6 => history_down(),
                        15 => function_key(5),
                        17 => function_key(6),
                        18 => function_key(7),
                        19 => function_key(8),
                        20 => function_key(9),
                        21 => function_key(10),
                        23 => function_key(11),
                        24 => function_key(12),
                        _ => {}
                    }
                    *state = 0;
                } else if c.is_ascii_digit() {
                    let num = &mut *core::ptr::addr_of_mut!(ESC_NUM);
                    *num = num.wrapping_mul(10).wrapping_add((c - b'0') as u32);
                } else {
                    *state = 0;
                }
            }
            _ => *state = 0,
        }
    }
}

fn remember(line: &str) {
    unsafe {
        let history = &mut *core::ptr::addr_of_mut!(HISTORY);
        let count = &mut *core::ptr::addr_of_mut!(HIST_COUNT);
        let next = &mut *core::ptr::addr_of_mut!(HIST_NEXT);
        let bytes = line.as_bytes();
        let n = bytes.len().min(MAX_LINE - 1);
        history[*next][..n].copy_from_slice(&bytes[..n]);
        history[*next][n] = 0;
        *next = (*next + 1) % HISTORY_LEN;
        if *count < HISTORY_LEN {
            *count += 1;
        }
    }
}

pub fn print_history() {
    unsafe {
        let history = &*core::ptr::addr_of!(HISTORY);
        let count = *core::ptr::addr_of!(HIST_COUNT);
        let next = *core::ptr::addr_of!(HIST_NEXT);
        let start = if count < HISTORY_LEN { 0 } else { next };
        for i in 0..count {
            let idx = (start + i) % HISTORY_LEN;
            let entry = &history[idx];
            let len = entry.iter().position(|&b| b == 0).unwrap_or(MAX_LINE);
            let text = core::str::from_utf8_unchecked(&entry[..len]);
            crate::oprintln!("  {}: {}", i + 1, text);
        }
        if count == 0 {
            crate::oprintln!("(history is empty)");
        }
    }
}

pub fn clear_history() {
    unsafe {
        let count = &mut *core::ptr::addr_of_mut!(HIST_COUNT);
        let next = &mut *core::ptr::addr_of_mut!(HIST_NEXT);
        *count = 0;
        *next = 0;
    }
}

// --- разбор строки ---

fn push_byte(buf: &mut [u8], alen: &mut usize, b: u8) -> Result<(), &'static str> {
    if *alen >= buf.len() {
        return Err("command too long");
    }
    buf[*alen] = b;
    *alen += 1;
    Ok(())
}

fn push_bytes(buf: &mut [u8], alen: &mut usize, bytes: &[u8]) -> Result<(), &'static str> {
    for &b in bytes {
        push_byte(buf, alen, b)?;
    }
    Ok(())
}

struct BufWriter<'a> {
    buf: &'a mut [u8],
    alen: &'a mut usize,
}

impl<'a> fmt::Write for BufWriter<'a> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        let _ = push_bytes(self.buf, self.alen, s.as_bytes());
        Ok(())
    }
}

fn expand_var(
    bytes: &[u8],
    i: usize,
    buf: &mut [u8],
    alen: &mut usize,
) -> Result<usize, &'static str> {
    // bytes[i] == b'$'
    if i + 1 >= bytes.len() {
        push_byte(buf, alen, b'$')?;
        return Ok(i + 1);
    }
    let next = bytes[i + 1];
    if next == b'?' {
        let status = state::last_status();
        let mut w = BufWriter { buf, alen };
        let _ = write!(w, "{}", status);
        return Ok(i + 2);
    }
    if next == b'$' {
        push_byte(buf, alen, b'1')?;
        return Ok(i + 2);
    }
    if next == b'{' {
        let mut j = i + 2;
        while j < bytes.len() && bytes[j] != b'}' {
            j += 1;
        }
        if j >= bytes.len() {
            return Err("unterminated ${...}");
        }
        let name = unsafe { core::str::from_utf8_unchecked(&bytes[i + 2..j]) };
        if let Some(v) = state::get(name) {
            push_bytes(buf, alen, v.as_bytes())?;
        }
        return Ok(j + 1);
    }
    let mut j = i + 1;
    while j < bytes.len() && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
        j += 1;
    }
    if j == i + 1 {
        push_byte(buf, alen, b'$')?;
        return Ok(i + 1);
    }
    let name = unsafe { core::str::from_utf8_unchecked(&bytes[i + 1..j]) };
    if let Some(v) = state::get(name) {
        push_bytes(buf, alen, v.as_bytes())?;
    }
    Ok(j)
}

fn tokenize(
    line: &str,
    depth: usize,
) -> Result<([Token; MAX_TOKENS], usize), &'static str> {
    let arena = unsafe { &mut *core::ptr::addr_of_mut!(ARENAS) };
    let buf = &mut arena[depth];
    let mut alen = 0usize;
    let mut tokens = [Token {
        kind: TokKind::Word,
        off: 0,
        len: 0,
    }; MAX_TOKENS];
    let mut ntok = 0usize;
    let bytes = line.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        let b = bytes[i];
        let op = match b {
            b'|' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'|' {
                    i += 2;
                    Some(TokKind::Or)
                } else {
                    i += 1;
                    Some(TokKind::Pipe)
                }
            }
            b';' => {
                i += 1;
                Some(TokKind::Semi)
            }
            b'&' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'&' {
                    i += 2;
                    Some(TokKind::And)
                } else {
                    i += 1;
                    Some(TokKind::Amp)
                }
            }
            b'>' => {
                if i + 1 < bytes.len() && bytes[i + 1] == b'>' {
                    i += 2;
                    Some(TokKind::Append)
                } else {
                    i += 1;
                    Some(TokKind::Out)
                }
            }
            b'<' => {
                i += 1;
                Some(TokKind::In)
            }
            _ => None,
        };
        if let Some(kind) = op {
            if ntok >= MAX_TOKENS {
                return Err("too many tokens");
            }
            tokens[ntok] = Token {
                kind,
                off: 0,
                len: 0,
            };
            ntok += 1;
            continue;
        }
        let start_off = alen;
        let mut has_content = false;
        let mut quote: u8 = 0;
        while i < bytes.len() {
            let c = bytes[i];
            if quote == 0 {
                if c == b' '
                    || c == b'\t'
                    || c == b'|'
                    || c == b';'
                    || c == b'>'
                    || c == b'<'
                    || c == b'&'
                {
                    break;
                }
                if c == b'\'' {
                    quote = b'\'';
                    i += 1;
                    has_content = true;
                    continue;
                }
                if c == b'"' {
                    quote = b'"';
                    i += 1;
                    has_content = true;
                    continue;
                }
                if c == b'\\' && i + 1 < bytes.len() {
                    i += 1;
                    push_byte(buf, &mut alen, bytes[i])?;
                    i += 1;
                    has_content = true;
                    continue;
                }
                if c == b'$' {
                    i = expand_var(bytes, i, buf, &mut alen)?;
                    has_content = true;
                    continue;
                }
                if c == b'~'
                    && alen == start_off
                    && (i + 1 >= bytes.len() || bytes[i + 1] == b'/')
                {
                    if let Some(home) = state::get("HOME") {
                        push_bytes(buf, &mut alen, home.as_bytes())?;
                        if home.ends_with('/') && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                            i += 2;
                        } else {
                            i += 1;
                        }
                        has_content = true;
                        continue;
                    }
                }
                push_byte(buf, &mut alen, c)?;
                i += 1;
                has_content = true;
            } else if quote == b'\'' {
                if c == b'\'' {
                    quote = 0;
                    i += 1;
                } else {
                    push_byte(buf, &mut alen, c)?;
                    i += 1;
                }
            } else {
                if c == b'"' {
                    quote = 0;
                    i += 1;
                } else if c == b'\\'
                    && i + 1 < bytes.len()
                    && matches!(bytes[i + 1], b'"' | b'\\' | b'$' | b'`')
                {
                    i += 1;
                    push_byte(buf, &mut alen, bytes[i])?;
                    i += 1;
                } else if c == b'$' {
                    i = expand_var(bytes, i, buf, &mut alen)?;
                } else {
                    push_byte(buf, &mut alen, c)?;
                    i += 1;
                }
            }
        }
        if quote != 0 {
            return Err("unterminated quote");
        }
        if !has_content {
            continue;
        }
        if ntok >= MAX_TOKENS {
            return Err("too many tokens");
        }
        tokens[ntok] = Token {
            kind: TokKind::Word,
            off: start_off as u16,
            len: (alen - start_off) as u16,
        };
        ntok += 1;
    }
    Ok((tokens, ntok))
}

fn tok_text(depth: usize, tok: &Token) -> &'static str {
    unsafe {
        let arena = &*core::ptr::addr_of!(ARENAS);
        let s = &arena[depth][tok.off as usize..tok.off as usize + tok.len as usize];
        core::str::from_utf8_unchecked(s)
    }
}

// --- выполнение ---

pub fn execute_line(line: &str) {
    let line = line.trim();
    if line.is_empty() {
        return;
    }
    remember(line);
    let status = execute_line_depth(line, 0);
    state::set_status(status);
}

pub fn execute_sub(line: &str) -> i32 {
    let d = unsafe { *core::ptr::addr_of!(CURRENT_DEPTH) } + 1;
    if d >= MAX_DEPTH {
        errln!("shell: command nesting too deep");
        return 1;
    }
    let status = execute_line_depth(line, d);
    state::set_status(status);
    status
}

fn execute_line_depth(line: &str, depth: usize) -> i32 {
    if depth >= MAX_DEPTH {
        errln!("shell: command nesting too deep");
        return 1;
    }
    let old_depth = unsafe {
        let cur = &mut *core::ptr::addr_of_mut!(CURRENT_DEPTH);
        let old = *cur;
        *cur = depth;
        old
    };
    let bytes = line.as_bytes();
    let mut pos = 0usize;
    let mut status = 0i32;
    let mut skip_next = false;
    loop {
        let start = pos;
        let mut i = pos;
        let mut quote = 0u8;
        let mut sep: Option<(usize, usize, u8)> = None;
        while i < bytes.len() {
            let c = bytes[i];
            if quote == b'\'' {
                if c == b'\'' {
                    quote = 0;
                }
                i += 1;
                continue;
            }
            if quote == b'"' {
                if c == b'\\' && i + 1 < bytes.len() {
                    i += 2;
                    continue;
                }
                if c == b'"' {
                    quote = 0;
                }
                i += 1;
                continue;
            }
            if c == b'\'' {
                quote = b'\'';
                i += 1;
                continue;
            }
            if c == b'"' {
                quote = b'"';
                i += 1;
                continue;
            }
            if c == b'\\' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if c == b';' {
                sep = Some((i, i + 1, b';'));
                break;
            }
            if c == b'&' && i + 1 < bytes.len() && bytes[i + 1] == b'&' {
                sep = Some((i, i + 2, b'&'));
                break;
            }
            if c == b'|' && i + 1 < bytes.len() && bytes[i + 1] == b'|' {
                sep = Some((i, i + 2, b'|'));
                break;
            }
            if c == b'&' {
                if i + 1 < bytes.len() && bytes[i + 1] == b'&' {
                    sep = Some((i, i + 2, b'&'));
                } else {
                    sep = Some((i, i + 1, b'&'));
                }
                break;
            }
            i += 1;
        }
        let seg_end = sep.map(|(s, _, _)| s).unwrap_or(bytes.len());
        let seg = line[start..seg_end].trim();
        let has_sep = sep.is_some();
        if !skip_next {
            if seg.is_empty() {
                if has_sep {
                    errln!("shell: syntax error near operator");
                    status = 2;
                    state::set_status(status);
                }
            } else {
                match tokenize(seg, depth) {
                    Ok((tokens, ntok)) => {
                        let bg = matches!(sep, Some((_, _, b'&')));
                        status = run_pipeline(depth, &tokens[..ntok], bg);
                        state::set_status(status);
                    }
                    Err(e) => {
                        errln!("shell: {}", e);
                        status = 2;
                        state::set_status(status);
                    }
                }
            }
        }
        match sep {
            None => break,
            Some((_, end, kind)) => {
                match kind {
                    b'&' => skip_next = false,
                    b'|' => skip_next = status == 0,
                    _ => skip_next = false,
                }
                pos = end;
            }
        }
    }
    unsafe {
        *core::ptr::addr_of_mut!(CURRENT_DEPTH) = old_depth;
    }
    status
}

#[derive(Clone, Copy)]
struct SimpleCmd {
    args: [&'static str; MAX_ARGS],
    argc: usize,
    out_file: Option<&'static str>,
    append: bool,
    in_file: Option<&'static str>,
}

fn parse_simple(depth: usize, toks: &[Token]) -> Result<SimpleCmd, &'static str> {
    let mut cmd = SimpleCmd {
        args: [""; MAX_ARGS],
        argc: 0,
        out_file: None,
        append: false,
        in_file: None,
    };
    let mut i = 0usize;
    while i < toks.len() {
        let t = &toks[i];
        match t.kind {
            TokKind::Word => {
                if cmd.argc >= MAX_ARGS {
                    return Err("too many arguments");
                }
                cmd.args[cmd.argc] = tok_text(depth, t);
                cmd.argc += 1;
                i += 1;
            }
            TokKind::Out | TokKind::Append => {
                if i + 1 >= toks.len() || toks[i + 1].kind != TokKind::Word {
                    return Err("redirection needs a file name");
                }
                cmd.out_file = Some(tok_text(depth, &toks[i + 1]));
                cmd.append = t.kind == TokKind::Append;
                i += 2;
            }
            TokKind::In => {
                if i + 1 >= toks.len() || toks[i + 1].kind != TokKind::Word {
                    return Err("input redirection needs a file name");
                }
                cmd.in_file = Some(tok_text(depth, &toks[i + 1]));
                i += 2;
            }
            _ => return Err("unexpected operator"),
        }
    }
    Ok(cmd)
}

fn write_redirect(path: &str, data: &[u8], append: bool) -> Result<(), &'static str> {
    if append {
        crate::vfs::append_file(path, data)
    } else {
        crate::vfs::write_file(path, data)
    }
}

fn run_pipeline(depth: usize, toks: &[Token], background: bool) -> i32 {
    let mut stages: [(usize, usize); MAX_STAGES] = [(0, 0); MAX_STAGES];
    let mut nstages = 0usize;
    let mut start = 0usize;
    for i in 0..=toks.len() {
        if i == toks.len() || toks[i].kind == TokKind::Pipe {
            if nstages >= MAX_STAGES {
                errln!("shell: too many pipeline stages");
                return 2;
            }
            stages[nstages] = (start, i);
            nstages += 1;
            start = i + 1;
        }
    }
    if nstages == 0 {
        return 0;
    }
    let saved_stdin = out::stdin_save();
    let cap_depth = out::capture_depth();
    let base = (cap_depth * 2) % out::MAX_SLOTS;
    if base + 1 >= out::MAX_SLOTS {
        errln!("shell: pipeline nesting too deep");
        return 2;
    }
    let mut pipe_data: &'static [u8] = &[];
    let mut status = 0i32;
    for si in 0..nstages {
        let (a, b) = stages[si];
        if a == b {
            errln!("shell: empty pipeline stage");
            out::stdin_restore(saved_stdin);
            return 2;
        }
        let cmd = match parse_simple(depth, &toks[a..b]) {
            Ok(c) => c,
            Err(e) => {
                errln!("shell: {}", e);
                out::stdin_restore(saved_stdin);
                return 2;
            }
        };
        if let Some(f) = cmd.in_file {
            match crate::vfs::read_file(f) {
                Some(d) => out::set_stdin(d),
                None => {
                    errln!("{}: no such file", f);
                    out::stdin_restore(saved_stdin);
                    return 1;
                }
            }
        } else if si == 0 {
            out::stdin_restore(saved_stdin);
        } else {
            out::set_stdin(pipe_data);
        }
        let is_last = si + 1 == nstages;
        let slot = base + (si % 2);
        if is_last && cmd.out_file.is_none() {
            status = execute_simple(depth, &cmd, background && nstages == 1);
        } else {
            if !out::capture_start(slot) {
                errln!("shell: capture stack full");
                out::stdin_restore(saved_stdin);
                return 2;
            }
            let cmd_status = execute_simple(depth, &cmd, false);
            let (_, _, overflow) = out::capture_stop();
            if overflow {
                errln!("shell: output truncated at {} KiB", out::SLOT_CAP / 1024);
            }
            let data = out::captured(slot);
            if let Some(f) = cmd.out_file {
                match write_redirect(f, data, cmd.append) {
                    Ok(()) => {
                        if is_last {
                            status = cmd_status;
                        }
                    }
                    Err(e) => {
                        errln!("{}: {}", f, e);
                        if is_last {
                            status = 1;
                        }
                    }
                }
                pipe_data = &[];
            } else {
                pipe_data = data;
            }
        }
    }
    out::stdin_restore(saved_stdin);
    status
}

fn append_quoted(buf: &mut [u8], len: &mut usize, arg: &str) -> bool {
    let simple = !arg.is_empty()
        && arg.bytes().all(|b| {
            b.is_ascii_alphanumeric()
                || matches!(b, b'_' | b'-' | b'.' | b'/' | b':' | b'=' | b'+' | b',' | b'@' | b'%')
        });
    if simple {
        let bytes = arg.as_bytes();
        if *len + bytes.len() > buf.len() {
            return false;
        }
        buf[*len..*len + bytes.len()].copy_from_slice(bytes);
        *len += bytes.len();
        return true;
    }
    for &b in b"'" {
        if *len >= buf.len() {
            return false;
        }
        buf[*len] = b;
        *len += 1;
    }
    for &b in arg.as_bytes() {
        if b == b'\'' {
            let esc = b"'\\''";
            if *len + esc.len() > buf.len() {
                return false;
            }
            buf[*len..*len + esc.len()].copy_from_slice(esc);
            *len += esc.len();
        } else {
            if *len >= buf.len() {
                return false;
            }
            buf[*len] = b;
            *len += 1;
        }
    }
    if *len >= buf.len() {
        return false;
    }
    buf[*len] = b'\'';
    *len += 1;
    true
}

fn execute_simple(depth: usize, cmd: &SimpleCmd, background: bool) -> i32 {
    if cmd.argc == 0 {
        return 0;
    }
    let name = cmd.args[0];
    if let Some(alias_val) = state::alias_get(name) {
        if depth + 1 >= MAX_DEPTH {
            errln!("shell: alias nesting too deep");
            return 1;
        }
        let mut buf = [0u8; 512];
        let mut len = 0usize;
        let av = alias_val.as_bytes();
        if av.len() > buf.len() {
            errln!("shell: alias too long");
            return 1;
        }
        buf[..av.len()].copy_from_slice(av);
        len += av.len();
        for &a in &cmd.args[1..cmd.argc] {
            if len >= buf.len() {
                errln!("shell: alias expansion too long");
                return 1;
            }
            buf[len] = b' ';
            len += 1;
            if !append_quoted(&mut buf, &mut len, a) {
                errln!("shell: alias expansion too long");
                return 1;
            }
        }
        let line = unsafe { core::str::from_utf8_unchecked(&buf[..len]) };
        return execute_line_depth(line, depth + 1);
    }
    if name == "run" || name == "exec" {
        let status = crate::user::cmd_run_with_bg(&cmd.args[1..cmd.argc], background);
        state::set_status(status);
        return status;
    }
    if commands::find(name).is_none() {
        // Не встроенная команда: ищем исполняемый файл в PATH.
        let mut probe = [0u8; 160];
        if crate::user::resolve_shell_program(name, &mut probe).is_some() {
            let status = crate::user::cmd_run_with_bg(&cmd.args[..cmd.argc], background);
            state::set_status(status);
            return status;
        }
        errln!("{}: command not found", name);
        state::set_status(127);
        return 127;
    }
    let status = commands::run(name, &cmd.args[1..cmd.argc]);
    state::set_status(status);
    status
}
