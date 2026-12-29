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
        sched::yield_now();
    }
}

fn kprintln_banner() {
    crate::kprintln!();
    crate::kprintln!("kOS experimental kernel (Rust) - milestone 7");
    crate::kprintln!("{} commands, ring 3 user programs, fork/exec/signals, network, ATA/FAT32 disk", commands::COMMANDS.len());
    crate::kprintln!("Type 'help' for commands.");
    crate::kprintln!();
}

fn handle(c: u8) {
    unsafe {
        let line = &mut *core::ptr::addr_of_mut!(LINE);
        let len = &mut *core::ptr::addr_of_mut!(LEN);
        match c {
            b'\n' | b'\r' => {
                console::write_str("\n");
                line[*len] = 0;
                let text = core::str::from_utf8_unchecked(&line[..*len]);
                execute_line(text);
                *len = 0;
                prompt();
            }
            0x08 => {
                if *len > 0 {
                    *len -= 1;
                    console::write_str("\x08 \x08");
                }
            }
            0x1B => {}
            0x20..=0x7E => {
                if *len < MAX_LINE - 1 {
                    line[*len] = c;
                    *len += 1;
                    console::write_str(core::str::from_utf8_unchecked(&[c]));
                }
            }
            _ => {}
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
                    None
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
                    || (c == b'&' && i + 1 < bytes.len() && bytes[i + 1] == b'&')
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
                        status = run_pipeline(depth, &tokens[..ntok]);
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
                    b'&' => skip_next = status != 0,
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

fn run_pipeline(depth: usize, toks: &[Token]) -> i32 {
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
            status = execute_simple(depth, &cmd);
        } else {
            if !out::capture_start(slot) {
                errln!("shell: capture stack full");
                out::stdin_restore(saved_stdin);
                return 2;
            }
            let cmd_status = execute_simple(depth, &cmd);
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

fn execute_simple(depth: usize, cmd: &SimpleCmd) -> i32 {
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
    let status = commands::run(name, &cmd.args[1..cmd.argc]);
    state::set_status(status);
    status
}
