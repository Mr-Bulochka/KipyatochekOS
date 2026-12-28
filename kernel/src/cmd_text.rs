// Текстовые команды: echo, printf, grep, sort, uniq, cut, tr, rev, hexdump,
// base64, md5sum/sha1sum/sha256sum/crc32, strings и другие.

use crate::hash;
use crate::textutil::{self, Lines};
use crate::{errln, oprint, oprintln, out};

const MAX_LINES: usize = 2048;
static mut LINE_OFFS: [(u32, u32); MAX_LINES] = [(0, 0); MAX_LINES];

fn write_escaped(bytes: &[u8]) {
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b != b'\\' || i + 1 >= bytes.len() {
            out::write_bytes(&[b]);
            i += 1;
            continue;
        }
        i += 1;
        let e = bytes[i];
        i += 1;
        match e {
            b'n' => out::write_str("\n"),
            b't' => out::write_str("\t"),
            b'r' => out::write_str("\r"),
            b'\\' => out::write_str("\\"),
            b'a' => out::write_bytes(&[0x07]),
            b'b' => out::write_bytes(&[0x08]),
            b'f' => out::write_bytes(&[0x0c]),
            b'v' => out::write_bytes(&[0x0b]),
            b'e' => out::write_bytes(&[0x1b]),
            b'0' => out::write_bytes(&[0]),
            b'x' => {
                let mut v = 0u8;
                let mut n = 0;
                while n < 2 && i < bytes.len() {
                    if let Some(d) = textutil::digit_val(bytes[i]) {
                        if d < 16 {
                            v = v * 16 + d as u8;
                            i += 1;
                            n += 1;
                            continue;
                        }
                    }
                    break;
                }
                if n > 0 {
                    out::write_bytes(&[v]);
                } else {
                    out::write_str("\\x");
                }
            }
            other => {
                out::write_bytes(&[b'\\', other]);
            }
        }
    }
}

pub fn echo(args: &[&str]) -> i32 {
    let mut newline = true;
    let mut escapes = false;
    let mut i = 0usize;
    while i < args.len() {
        let a = args[i];
        if a == "--" {
            i += 1;
            break;
        }
        if a.starts_with('-') && a.len() > 1 && a[1..].bytes().all(|b| matches!(b, b'n' | b'e' | b'E')) {
            for b in a[1..].bytes() {
                match b {
                    b'n' => newline = false,
                    b'e' => escapes = true,
                    b'E' => escapes = false,
                    _ => {}
                }
            }
            i += 1;
        } else {
            break;
        }
    }
    let mut first = true;
    for &a in &args[i..] {
        if !first {
            out::write_str(" ");
        }
        first = false;
        if escapes {
            write_escaped(a.as_bytes());
        } else {
            out::write_str(a);
        }
    }
    if newline {
        out::write_str("\n");
    }
    0
}

fn format_unsigned(mut v: u64, base: u64, upper: bool, buf: &mut [u8]) -> &[u8] {
    let digits: &[u8] = if upper {
        b"0123456789ABCDEF"
    } else {
        b"0123456789abcdef"
    };
    let mut pos = buf.len();
    if v == 0 {
        if pos > 0 {
            pos -= 1;
            buf[pos] = b'0';
        }
    } else {
        while v > 0 && pos > 0 {
            pos -= 1;
            buf[pos] = digits[(v % base) as usize];
            v /= base;
        }
    }
    &buf[pos..]
}

fn format_signed(v: i64, base: u64, upper: bool, buf: &mut [u8]) -> &[u8] {
    if v < 0 {
        let mut tmp = [0u8; 32];
        let s = format_unsigned(v.unsigned_abs(), base, upper, &mut tmp);
        let n = s.len();
        if n + 1 > buf.len() {
            return &[];
        }
        buf[0] = b'-';
        buf[1..1 + n].copy_from_slice(s);
        &buf[..1 + n]
    } else {
        format_unsigned(v as u64, base, upper, buf)
    }
}

fn print_padded(s: &[u8], width: usize, left: bool, zero: bool) {
    if s.len() >= width {
        out::write_bytes(s);
        return;
    }
    let pad = width - s.len();
    if left {
        out::write_bytes(s);
        for _ in 0..pad {
            out::write_str(" ");
        }
    } else if zero {
        if s.first() == Some(&b'-') || s.first() == Some(&b'+') {
            out::write_bytes(&s[..1]);
            for _ in 0..pad {
                out::write_str("0");
            }
            out::write_bytes(&s[1..]);
        } else {
            for _ in 0..pad {
                out::write_str("0");
            }
            out::write_bytes(s);
        }
    } else {
        for _ in 0..pad {
            out::write_str(" ");
        }
        out::write_bytes(s);
    }
}

pub fn printf(args: &[&str]) -> i32 {
    if args.is_empty() {
        errln!("usage: printf <format> [args...]");
        return 2;
    }
    let fmt = args[0].as_bytes();
    let vals = &args[1..];
    let mut vi = 0usize;
    let mut i = 0usize;
    while i < fmt.len() {
        let b = fmt[i];
        if b == b'\\' {
            let start = i;
            i += 1;
            if i >= fmt.len() {
                out::write_str("\\");
                break;
            }
            let e = fmt[i];
            i += 1;
            match e {
                b'n' => out::write_str("\n"),
                b't' => out::write_str("\t"),
                b'r' => out::write_str("\r"),
                b'\\' => out::write_str("\\"),
                b'"' => out::write_str("\""),
                b'a' => out::write_bytes(&[0x07]),
                b'b' => out::write_bytes(&[0x08]),
                b'f' => out::write_bytes(&[0x0c]),
                b'v' => out::write_bytes(&[0x0b]),
                b'0' => out::write_bytes(&[0]),
                b'x' => {
                    let mut v = 0u8;
                    let mut n = 0;
                    while n < 2 && i < fmt.len() {
                        if let Some(d) = textutil::digit_val(fmt[i]) {
                            if d < 16 {
                                v = v * 16 + d as u8;
                                i += 1;
                                n += 1;
                                continue;
                            }
                        }
                        break;
                    }
                    if n > 0 {
                        out::write_bytes(&[v]);
                    } else {
                        out::write_str("\\x");
                    }
                }
                _ => {
                    out::write_bytes(&fmt[start..i]);
                }
            }
            continue;
        }
        if b != b'%' {
            out::write_bytes(&[b]);
            i += 1;
            continue;
        }
        i += 1;
        if i >= fmt.len() {
            out::write_str("%");
            break;
        }
        if fmt[i] == b'%' {
            out::write_str("%");
            i += 1;
            continue;
        }
        let mut left = false;
        let mut zero = false;
        while i < fmt.len() && (fmt[i] == b'-' || fmt[i] == b'0') {
            if fmt[i] == b'-' {
                left = true;
            } else {
                zero = true;
            }
            i += 1;
        }
        let mut width = 0usize;
        while i < fmt.len() && fmt[i].is_ascii_digit() {
            width = width.saturating_mul(10).saturating_add((fmt[i] - b'0') as usize);
            i += 1;
        }
        if i >= fmt.len() {
            break;
        }
        let spec = fmt[i];
        i += 1;
        let arg = if vi < vals.len() {
            let v = vals[vi];
            vi += 1;
            v
        } else {
            ""
        };
        match spec {
            b's' => print_padded(arg.as_bytes(), width, left, false),
            b'c' => {
                let c = arg.as_bytes().first().copied().unwrap_or(0);
                print_padded(&[c], width, left, false);
            }
            b'd' | b'i' => {
                let v = textutil::parse_i64(arg).unwrap_or(0);
                let mut buf = [0u8; 32];
                let s = format_signed(v, 10, false, &mut buf);
                print_padded(s, width, left, zero);
            }
            b'u' => {
                let v = textutil::parse_i64(arg).unwrap_or(0) as u64;
                let mut buf = [0u8; 32];
                let s = format_unsigned(v, 10, false, &mut buf);
                print_padded(s, width, left, zero);
            }
            b'x' => {
                let v = textutil::parse_i64(arg).unwrap_or(0) as u64;
                let mut buf = [0u8; 32];
                let s = format_unsigned(v, 16, false, &mut buf);
                print_padded(s, width, left, zero);
            }
            b'X' => {
                let v = textutil::parse_i64(arg).unwrap_or(0) as u64;
                let mut buf = [0u8; 32];
                let s = format_unsigned(v, 16, true, &mut buf);
                print_padded(s, width, left, zero);
            }
            b'o' => {
                let v = textutil::parse_i64(arg).unwrap_or(0) as u64;
                let mut buf = [0u8; 32];
                let s = format_unsigned(v, 8, false, &mut buf);
                print_padded(s, width, left, zero);
            }
            b'p' => {
                let v = textutil::parse_i64(arg).unwrap_or(0) as u64;
                let mut buf = [0u8; 32];
                let s = format_unsigned(v, 16, false, &mut buf);
                out::write_str("0x");
                print_padded(s, width, left, zero);
            }
            other => {
                out::write_bytes(&[b'%', other]);
            }
        }
    }
    0
}

fn grep_one(
    data: &[u8],
    label: Option<&str>,
    pat: &[u8],
    ic: bool,
    inv: bool,
    num: bool,
    count_only: bool,
    quiet: bool,
    multi: bool,
) -> (bool, usize) {
    let mut any = false;
    let mut count = 0usize;
    let mut lines = Lines::new(data);
    let mut line_no = 1usize;
    while let Some(line) = lines.next() {
        let mut m = textutil::regex_match(pat, line, ic);
        if inv {
            m = !m;
        }
        if m {
            any = true;
            if quiet {
                return (true, 1);
            }
            if count_only {
                count += 1;
            } else {
                if multi {
                    if let Some(l) = label {
                        oprint!("{}:", l);
                    }
                }
                if num {
                    oprint!("{}:", line_no);
                }
                out::write_bytes(line);
                out::write_str("\n");
            }
        }
        line_no += 1;
    }
    if count_only {
        if multi {
            if let Some(l) = label {
                oprint!("{}:", l);
            }
        }
        oprintln!("{}", count);
    }
    (any, count)
}

pub fn grep(args: &[&str]) -> i32 {
    let mut ic = false;
    let mut inv = false;
    let mut num = false;
    let mut count_only = false;
    let mut quiet = false;
    let mut pattern: Option<&str> = None;
    let mut files: [&str; 16] = [""; 16];
    let mut nf = 0usize;
    let mut i = 0usize;
    while i < args.len() {
        let a = args[i];
        if a == "-e" && i + 1 < args.len() {
            pattern = Some(args[i + 1]);
            i += 2;
            continue;
        }
        if a.starts_with('-') && a.len() > 1 && a != "-" {
            for c in a[1..].bytes() {
                match c {
                    b'i' => ic = true,
                    b'v' => inv = true,
                    b'n' => num = true,
                    b'c' => count_only = true,
                    b'q' => quiet = true,
                    b'F' | b'E' => {}
                    _ => {
                        errln!("grep: unknown option -{}", c as char);
                        return 2;
                    }
                }
            }
            i += 1;
            continue;
        }
        if pattern.is_none() {
            pattern = Some(a);
            i += 1;
            continue;
        }
        if nf < files.len() {
            files[nf] = a;
            nf += 1;
        }
        i += 1;
    }
    let pat = match pattern {
        Some(p) => p,
        None => {
            errln!("usage: grep [-i] [-v] [-n] [-c] [-q] <pattern> [file]...");
            return 2;
        }
    };
    let mut any = false;
    let mut status = 0;
    if nf == 0 {
        match out::stdin() {
            Some(data) => {
                let (m, _) = grep_one(
                    data, None, pat.as_bytes(), ic, inv, num, count_only, quiet, false,
                );
                any |= m;
            }
            None => {
                errln!("grep: no input (give a file or use a pipe)");
                return 2;
            }
        }
    } else {
        let multi = nf > 1;
        for &f in &files[..nf] {
            let data = if f == "-" {
                out::stdin()
            } else {
                crate::vfs::read_file(f)
            };
            match data {
                Some(d) => {
                    let (m, _) = grep_one(
                        d,
                        Some(f),
                        pat.as_bytes(),
                        ic,
                        inv,
                        num,
                        count_only,
                        quiet,
                        multi,
                    );
                    any |= m;
                }
                None => {
                    errln!("grep: {}: no such file", f);
                    status = 2;
                }
            }
        }
    }
    if quiet {
        return if any { 0 } else { 1 };
    }
    if status == 2 {
        return 2;
    }
    if any {
        0
    } else {
        1
    }
}

fn compare_numeric(a: &[u8], b: &[u8]) -> core::cmp::Ordering {
    let sa = unsafe { core::str::from_utf8_unchecked(a) };
    let sb = unsafe { core::str::from_utf8_unchecked(b) };
    let va = textutil::parse_i64(sa.trim()).unwrap_or(0);
    let vb = textutil::parse_i64(sb.trim()).unwrap_or(0);
    va.cmp(&vb).then_with(|| a.cmp(b))
}

pub fn sort(args: &[&str]) -> i32 {
    let mut reverse = false;
    let mut numeric = false;
    let mut unique = false;
    let mut files: [&str; 16] = [""; 16];
    let mut nf = 0usize;
    for &a in args {
        if a.starts_with('-') && a.len() > 1 && a != "-" {
            for c in a[1..].bytes() {
                match c {
                    b'r' => reverse = true,
                    b'n' => numeric = true,
                    b'u' => unique = true,
                    _ => {
                        errln!("sort: unknown option -{}", c as char);
                        return 2;
                    }
                }
            }
        } else if nf < files.len() {
            files[nf] = a;
            nf += 1;
        }
    }
    let data = match textutil::load_input(&files[..nf]) {
        Ok(d) => d,
        Err(e) => {
            errln!("sort: {}", e);
            return 1;
        }
    };
    let mut lines = Lines::new(data);
    let mut n = 0usize;
    unsafe {
        let arr = &mut *core::ptr::addr_of_mut!(LINE_OFFS);
        while let Some(line) = lines.next() {
            if n >= arr.len() {
                errln!("sort: too many lines (max {})", MAX_LINES);
                return 1;
            }
            let start = line.as_ptr() as usize - data.as_ptr() as usize;
            arr[n] = (start as u32, line.len() as u32);
            n += 1;
        }
        let slice = &mut arr[..n];
        slice.sort_unstable_by(|a, b| {
            let la = &data[a.0 as usize..a.0 as usize + a.1 as usize];
            let lb = &data[b.0 as usize..b.0 as usize + b.1 as usize];
            let ord = if numeric {
                compare_numeric(la, lb)
            } else {
                la.cmp(lb)
            };
            if reverse {
                ord.reverse()
            } else {
                ord
            }
        });
        let mut prev: Option<&[u8]> = None;
        for &(start, len) in slice.iter() {
            let line = &data[start as usize..start as usize + len as usize];
            if unique {
                if let Some(p) = prev {
                    if p == line {
                        continue;
                    }
                }
            }
            prev = Some(line);
            out::write_bytes(line);
            out::write_str("\n");
        }
    }
    0
}

pub fn uniq(args: &[&str]) -> i32 {
    let mut count = false;
    let mut only_dup = false;
    let mut only_uniq = false;
    let mut ic = false;
    let mut files: [&str; 16] = [""; 16];
    let mut nf = 0usize;
    for &a in args {
        if a.starts_with('-') && a.len() > 1 && a != "-" {
            for c in a[1..].bytes() {
                match c {
                    b'c' => count = true,
                    b'd' => only_dup = true,
                    b'u' => only_uniq = true,
                    b'i' => ic = true,
                    _ => {
                        errln!("uniq: unknown option -{}", c as char);
                        return 2;
                    }
                }
            }
        } else if nf < files.len() {
            files[nf] = a;
            nf += 1;
        }
    }
    let data = match textutil::load_input(&files[..nf]) {
        Ok(d) => d,
        Err(e) => {
            errln!("uniq: {}", e);
            return 1;
        }
    };
    let mut lines = Lines::new(data);
    let mut cur: Option<&[u8]> = None;
    let mut cnt = 0usize;
    let emit = |line: &[u8], cnt: usize| {
        if only_dup && cnt < 2 {
            return;
        }
        if only_uniq && cnt > 1 {
            return;
        }
        if count {
            oprint!("{:>7} ", cnt);
        }
        out::write_bytes(line);
        out::write_str("\n");
    };
    while let Some(line) = lines.next() {
        let same = match cur {
            Some(c) => {
                if ic {
                    textutil::eq_ignore_case(c, line)
                } else {
                    c == line
                }
            }
            None => false,
        };
        if same {
            cnt += 1;
        } else {
            if let Some(c) = cur {
                emit(c, cnt);
            }
            cur = Some(line);
            cnt = 1;
        }
    }
    if let Some(c) = cur {
        emit(c, cnt);
    }
    0
}

fn parse_field_list(s: &str, selected: &mut [bool; 256]) -> bool {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let mut any = false;
    while i < bytes.len() {
        if bytes[i] == b',' {
            i += 1;
            continue;
        }
        let mut a = 0usize;
        let mut digits = 0;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            a = a.saturating_mul(10).saturating_add((bytes[i] - b'0') as usize);
            i += 1;
            digits += 1;
        }
        if digits == 0 || a == 0 || a >= 256 {
            return false;
        }
        let mut b = a;
        if i < bytes.len() && bytes[i] == b'-' {
            i += 1;
            let mut d2 = 0;
            let mut bval = 0usize;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                bval = bval.saturating_mul(10).saturating_add((bytes[i] - b'0') as usize);
                i += 1;
                d2 += 1;
            }
            if d2 == 0 || bval == 0 || bval >= 256 || bval < a {
                return false;
            }
            b = bval;
        }
        for k in a..=b {
            selected[k] = true;
        }
        any = true;
        if i < bytes.len() && bytes[i] != b',' {
            return false;
        }
    }
    any
}

pub fn cut(args: &[&str]) -> i32 {
    let mut delim = b'\t';
    let mut field_list: Option<&str> = None;
    let mut char_list: Option<&str> = None;
    let mut suppress = false;
    let mut files: [&str; 16] = [""; 16];
    let mut nf = 0usize;
    let mut i = 0usize;
    while i < args.len() {
        let a = args[i];
        if a == "-d" && i + 1 < args.len() {
            let d = args[i + 1];
            delim = if d == "\\t" {
                b'\t'
            } else {
                d.as_bytes().first().copied().unwrap_or(b'\t')
            };
            i += 2;
        } else if a == "-f" && i + 1 < args.len() {
            field_list = Some(args[i + 1]);
            i += 2;
        } else if a == "-c" && i + 1 < args.len() {
            char_list = Some(args[i + 1]);
            i += 2;
        } else if a == "-s" {
            suppress = true;
            i += 1;
        } else if a.starts_with('-') && a.len() > 1 && a != "-" {
            errln!("cut: unknown option {}", a);
            return 2;
        } else if nf < files.len() {
            files[nf] = a;
            nf += 1;
            i += 1;
        } else {
            i += 1;
        }
    }
    if field_list.is_none() && char_list.is_none() {
        errln!("usage: cut [-d C] -f LIST | -c LIST [file]...");
        return 2;
    }
    let mut selected = [false; 256];
    if let Some(fl) = field_list {
        if !parse_field_list(fl, &mut selected) {
            errln!("cut: bad field list '{}'", fl);
            return 2;
        }
    } else if let Some(cl) = char_list {
        if !parse_field_list(cl, &mut selected) {
            errln!("cut: bad char list '{}'", cl);
            return 2;
        }
    }
    let data = match textutil::load_input(&files[..nf]) {
        Ok(d) => d,
        Err(e) => {
            errln!("cut: {}", e);
            return 1;
        }
    };
    let char_mode = char_list.is_some();
    let mut lines = Lines::new(data);
    while let Some(line) = lines.next() {
        if char_mode {
            for (idx, &b) in line.iter().enumerate() {
                let pos = idx + 1;
                if pos < 256 && selected[pos] {
                    out::write_bytes(&[b]);
                }
            }
            out::write_str("\n");
        } else {
            let mut field_idx = 1usize;
            let mut start = 0usize;
            let mut first_out = true;
            let mut found_delim = false;
            for j in 0..=line.len() {
                if j == line.len() || line[j] == delim {
                    if j < line.len() {
                        found_delim = true;
                    }
                    if field_idx < 256 && selected[field_idx] {
                        if !first_out {
                            out::write_bytes(&[delim]);
                        }
                        out::write_bytes(&line[start..j]);
                        first_out = false;
                    }
                    field_idx += 1;
                    start = j + 1;
                }
            }
            if !found_delim && suppress {
                continue;
            }
            out::write_str("\n");
        }
    }
    0
}

fn unescape_char(c: u8) -> u8 {
    match c {
        b'n' => b'\n',
        b't' => b'\t',
        b'r' => b'\r',
        b'\\' => b'\\',
        b'0' => 0,
        other => other,
    }
}

fn expand_set(s: &str, out_set: &mut [u8]) -> usize {
    let b = s.as_bytes();
    let mut i = 0usize;
    let mut n = 0usize;
    while i < b.len() {
        let c = if b[i] == b'\\' && i + 1 < b.len() {
            i += 1;
            unescape_char(b[i])
        } else {
            b[i]
        };
        i += 1;
        if i + 1 < b.len() && b[i] == b'-' {
            let mut j = i + 1;
            let d = if b[j] == b'\\' && j + 1 < b.len() {
                j += 1;
                unescape_char(b[j])
            } else {
                b[j]
            };
            if c <= d {
                let mut x = c;
                loop {
                    if n < out_set.len() {
                        out_set[n] = x;
                        n += 1;
                    }
                    if x == d {
                        break;
                    }
                    x += 1;
                }
            }
            i = j + 1;
        } else if n < out_set.len() {
            out_set[n] = c;
            n += 1;
        }
    }
    n
}

pub fn tr(args: &[&str]) -> i32 {
    let mut delete = false;
    let mut squeeze = false;
    let mut sets: [&str; 4] = [""; 4];
    let mut ns = 0usize;
    for &a in args {
        if a.starts_with('-') && a.len() > 1 && a != "-" {
            for c in a[1..].bytes() {
                match c {
                    b'd' => delete = true,
                    b's' => squeeze = true,
                    _ => {
                        errln!("tr: unknown option -{}", c as char);
                        return 2;
                    }
                }
            }
        } else if ns < sets.len() {
            sets[ns] = a;
            ns += 1;
        }
    }
    if ns == 0 {
        errln!("usage: tr [-d] [-s] <set1> [set2]");
        return 2;
    }
    let mut set1 = [0u8; 256];
    let mut set2 = [0u8; 256];
    let n1 = expand_set(sets[0], &mut set1);
    let n2 = if ns > 1 {
        expand_set(sets[1], &mut set2)
    } else {
        0
    };
    if !delete && ns < 2 && !squeeze {
        errln!("tr: missing set2");
        return 2;
    }
    let data = match textutil::load_input(&[]) {
        Ok(d) => d,
        Err(e) => {
            errln!("tr: {}", e);
            return 1;
        }
    };
    if delete {
        for &b in data {
            if !set1[..n1].contains(&b) {
                out::write_bytes(&[b]);
            }
        }
        return 0;
    }
    let mut map = [0u8; 256];
    for i in 0..256 {
        map[i] = i as u8;
    }
    if n2 > 0 {
        for i in 0..n1 {
            map[set1[i] as usize] = set2[i.min(n2 - 1)];
        }
    }
    let squeeze_set: &[u8] = if n2 > 0 { &set2[..n2] } else { &set1[..n1] };
    let mut last: Option<u8> = None;
    for &b in data {
        let m = map[b as usize];
        if squeeze && last == Some(m) && squeeze_set.contains(&m) {
            continue;
        }
        out::write_bytes(&[m]);
        last = Some(m);
    }
    0
}

pub fn rev(args: &[&str]) -> i32 {
    let data = match textutil::load_input(args) {
        Ok(d) => d,
        Err(e) => {
            errln!("rev: {}", e);
            return 1;
        }
    };
    let mut lines = Lines::new(data);
    while let Some(line) = lines.next() {
        for &b in line.iter().rev() {
            out::write_bytes(&[b]);
        }
        out::write_str("\n");
    }
    0
}

pub fn tac(args: &[&str]) -> i32 {
    let data = match textutil::load_input(args) {
        Ok(d) => d,
        Err(e) => {
            errln!("tac: {}", e);
            return 1;
        }
    };
    let mut lines = Lines::new(data);
    let mut n = 0usize;
    unsafe {
        let arr = &mut *core::ptr::addr_of_mut!(LINE_OFFS);
        while let Some(line) = lines.next() {
            if n >= arr.len() {
                errln!("tac: too many lines (max {})", MAX_LINES);
                return 1;
            }
            let start = line.as_ptr() as usize - data.as_ptr() as usize;
            arr[n] = (start as u32, line.len() as u32);
            n += 1;
        }
        for i in (0..n).rev() {
            let (start, len) = arr[i];
            out::write_bytes(&data[start as usize..start as usize + len as usize]);
            out::write_str("\n");
        }
    }
    0
}

pub fn nl(args: &[&str]) -> i32 {
    let data = match textutil::load_input(args) {
        Ok(d) => d,
        Err(e) => {
            errln!("nl: {}", e);
            return 1;
        }
    };
    let mut lines = Lines::new(data);
    let mut n = 1usize;
    while let Some(line) = lines.next() {
        oprint!("{:6}\t", n);
        out::write_bytes(line);
        out::write_str("\n");
        n += 1;
    }
    0
}

pub fn tee(args: &[&str]) -> i32 {
    let mut append = false;
    let mut file: Option<&str> = None;
    for &a in args {
        if a == "-a" {
            append = true;
        } else if file.is_none() {
            file = Some(a);
        }
    }
    let f = match file {
        Some(f) => f,
        None => {
            errln!("usage: tee [-a] <file>");
            return 2;
        }
    };
    let data = match out::stdin() {
        Some(d) => d,
        None => {
            errln!("tee: no stdin (use a pipe or < file)");
            return 1;
        }
    };
    let res = if append {
        crate::vfs::append_file(f, data)
    } else {
        crate::vfs::write_file(f, data)
    };
    let mut status = 0;
    if let Err(e) = res {
        errln!("tee: {}: {}", f, e);
        status = 1;
    }
    out::write_bytes(data);
    status
}

fn hexdump_data(data: &[u8]) {
    let mut off = 0usize;
    while off < data.len() {
        let end = (off + 16).min(data.len());
        oprint!("{:08x}  ", off);
        for i in 0..16 {
            if off + i < end {
                oprint!("{:02x} ", data[off + i]);
            } else {
                oprint!("   ");
            }
            if i == 7 {
                oprint!(" ");
            }
        }
        oprint!(" |");
        for i in off..end {
            let b = data[i];
            let c = if (0x20..0x7f).contains(&b) {
                b as char
            } else {
                '.'
            };
            oprint!("{}", c);
        }
        oprintln!("|");
        off = end;
    }
}

pub fn hexdump(args: &[&str]) -> i32 {
    let mut limit: Option<usize> = None;
    let mut skip = 0usize;
    let mut files: [&str; 16] = [""; 16];
    let mut nf = 0usize;
    let mut i = 0usize;
    while i < args.len() {
        let a = args[i];
        if a == "-C" {
            i += 1;
        } else if a == "-n" && i + 1 < args.len() {
            match textutil::parse_i64(args[i + 1]) {
                Some(v) if v >= 0 => limit = Some(v as usize),
                _ => {
                    errln!("hexdump: bad -n value");
                    return 2;
                }
            }
            i += 2;
        } else if a == "-s" && i + 1 < args.len() {
            match textutil::parse_i64(args[i + 1]) {
                Some(v) if v >= 0 => skip = v as usize,
                _ => {
                    errln!("hexdump: bad -s value");
                    return 2;
                }
            }
            i += 2;
        } else if a.starts_with('-') && a.len() > 1 && a != "-" {
            errln!("hexdump: unknown option {}", a);
            return 2;
        } else if nf < files.len() {
            files[nf] = a;
            nf += 1;
            i += 1;
        } else {
            i += 1;
        }
    }
    let data = match textutil::load_input(&files[..nf]) {
        Ok(d) => d,
        Err(e) => {
            errln!("hexdump: {}", e);
            return 1;
        }
    };
    let start = skip.min(data.len());
    let mut end = data.len();
    if let Some(l) = limit {
        end = (start + l).min(data.len());
    }
    hexdump_data(&data[start..end]);
    0
}

const B64_CHARS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn b64_val(c: u8) -> Option<u8> {
    match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' => Some(62),
        b'/' => Some(63),
        _ => None,
    }
}

pub fn base64(args: &[&str]) -> i32 {
    let mut decode = false;
    let mut files: [&str; 16] = [""; 16];
    let mut nf = 0usize;
    for &a in args {
        if a == "-d" || a == "--decode" {
            decode = true;
        } else if a == "-e" || a == "--encode" {
            decode = false;
        } else if nf < files.len() {
            files[nf] = a;
            nf += 1;
        }
    }
    let data = match textutil::load_input(&files[..nf]) {
        Ok(d) => d,
        Err(e) => {
            errln!("base64: {}", e);
            return 1;
        }
    };
    if !decode {
        let mut col = 0usize;
        let mut i = 0usize;
        while i < data.len() {
            let b0 = data[i];
            let b1 = if i + 1 < data.len() { data[i + 1] } else { 0 };
            let b2 = if i + 2 < data.len() { data[i + 2] } else { 0 };
            let n = (data.len() - i).min(3);
            let c0 = B64_CHARS[(b0 >> 2) as usize];
            let c1 = B64_CHARS[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize];
            let c2 = if n > 1 {
                B64_CHARS[(((b1 & 0x0f) << 2) | (b2 >> 6)) as usize]
            } else {
                b'='
            };
            let c3 = if n > 2 {
                B64_CHARS[(b2 & 0x3f) as usize]
            } else {
                b'='
            };
            for &c in &[c0, c1, c2, c3] {
                out::write_bytes(&[c]);
                col += 1;
                if col == 76 {
                    out::write_str("\n");
                    col = 0;
                }
            }
            i += 3;
        }
        if col != 0 {
            out::write_str("\n");
        }
        return 0;
    }
    // Сначала проверяем весь ввод, чтобы не печатать мусор при ошибке.
    let mut vcnt = 0usize;
    let mut vpad = 0usize;
    for &b in data {
        if b.is_ascii_whitespace() {
            continue;
        }
        if b == b'=' {
            if vcnt < 2 {
                errln!("base64: bad padding");
                return 1;
            }
            vpad += 1;
        } else {
            if vpad > 0 {
                errln!("base64: bad padding");
                return 1;
            }
            if b64_val(b).is_none() {
                errln!("base64: invalid character");
                return 1;
            }
        }
        vcnt += 1;
        if vcnt == 4 {
            if vpad > 2 {
                errln!("base64: bad padding");
                return 1;
            }
            vcnt = 0;
            vpad = 0;
        }
    }
    if vcnt != 0 {
        errln!("base64: truncated input");
        return 1;
    }
    let mut vals = [0u8; 4];
    let mut pad = 0usize;
    let mut cnt = 0usize;
    for &b in data {
        if b.is_ascii_whitespace() {
            continue;
        }
        if b == b'=' {
            vals[cnt] = 0;
            pad += 1;
        } else {
            vals[cnt] = b64_val(b).unwrap_or(0);
        }
        cnt += 1;
        if cnt == 4 {
            let n = 3 - pad;
            let b0 = (vals[0] << 2) | (vals[1] >> 4);
            let b1 = (vals[1] << 4) | (vals[2] >> 2);
            let b2 = (vals[2] << 6) | vals[3];
            out::write_bytes(&[b0]);
            if n >= 2 {
                out::write_bytes(&[b1]);
            }
            if n >= 3 {
                out::write_bytes(&[b2]);
            }
            cnt = 0;
            pad = 0;
        }
    }
    0
}

fn hash_files(name: &str, args: &[&str], kind: u8) -> i32 {
    if args.is_empty() && out::stdin().is_none() {
        errln!("usage: {} <file>...", name);
        return 2;
    }
    let mut status = 0;
    if args.is_empty() {
        let data = out::stdin().unwrap();
        print_hash(kind, data, "-");
        return 0;
    }
    for &f in args {
        let data = if f == "-" {
            match out::stdin() {
                Some(d) => d,
                None => {
                    errln!("{}: -: no stdin", name);
                    status = 1;
                    continue;
                }
            }
        } else {
            match crate::vfs::read_file(f) {
                Some(d) => d,
                None => {
                    errln!("{}: {}: no such file", name, f);
                    status = 1;
                    continue;
                }
            }
        };
        print_hash(kind, data, f);
    }
    status
}

fn print_hash(kind: u8, data: &[u8], name: &str) {
    match kind {
        0 => {
            let d = hash::md5(data);
            for b in d {
                oprint!("{:02x}", b);
            }
        }
        1 => {
            let d = hash::sha1(data);
            for b in d {
                oprint!("{:02x}", b);
            }
        }
        2 => {
            let d = hash::sha256(data);
            for b in d {
                oprint!("{:02x}", b);
            }
        }
        _ => {
            oprint!("{:08x}", hash::crc32(data));
        }
    }
    oprintln!("  {}", name);
}

pub fn md5sum(args: &[&str]) -> i32 {
    hash_files("md5sum", args, 0)
}

pub fn sha1sum(args: &[&str]) -> i32 {
    hash_files("sha1sum", args, 1)
}

pub fn sha256sum(args: &[&str]) -> i32 {
    hash_files("sha256sum", args, 2)
}

pub fn crc32(args: &[&str]) -> i32 {
    hash_files("crc32", args, 3)
}

pub fn strings(args: &[&str]) -> i32 {
    let mut min = 4usize;
    let mut files: [&str; 16] = [""; 16];
    let mut nf = 0usize;
    let mut i = 0usize;
    while i < args.len() {
        if args[i] == "-n" && i + 1 < args.len() {
            match textutil::parse_i64(args[i + 1]) {
                Some(v) if v > 0 => min = v as usize,
                _ => {
                    errln!("strings: bad -n value");
                    return 2;
                }
            }
            i += 2;
        } else if nf < files.len() {
            files[nf] = args[i];
            nf += 1;
            i += 1;
        } else {
            i += 1;
        }
    }
    let data = match textutil::load_input(&files[..nf]) {
        Ok(d) => d,
        Err(e) => {
            errln!("strings: {}", e);
            return 1;
        }
    };
    let mut run_start = 0usize;
    let mut in_run = false;
    for i in 0..=data.len() {
        let printable = i < data.len() && (data[i] == b'\t' || (0x20..0x7f).contains(&data[i]));
        if printable {
            if !in_run {
                run_start = i;
                in_run = true;
            }
        } else if in_run {
            if i - run_start >= min {
                out::write_bytes(&data[run_start..i]);
                out::write_str("\n");
            }
            in_run = false;
        }
    }
    0
}

pub fn upper(args: &[&str]) -> i32 {
    let data = match textutil::load_input(args) {
        Ok(d) => d,
        Err(e) => {
            errln!("upper: {}", e);
            return 1;
        }
    };
    for &b in data {
        out::write_bytes(&[b.to_ascii_uppercase()]);
    }
    0
}

pub fn lower(args: &[&str]) -> i32 {
    let data = match textutil::load_input(args) {
        Ok(d) => d,
        Err(e) => {
            errln!("lower: {}", e);
            return 1;
        }
    };
    for &b in data {
        out::write_bytes(&[b.to_ascii_lowercase()]);
    }
    0
}

pub fn rot13(args: &[&str]) -> i32 {
    let data = match textutil::load_input(args) {
        Ok(d) => d,
        Err(e) => {
            errln!("rot13: {}", e);
            return 1;
        }
    };
    for &b in data {
        let c = match b {
            b'a'..=b'z' => b'a' + (b - b'a' + 13) % 26,
            b'A'..=b'Z' => b'A' + (b - b'A' + 13) % 26,
            other => other,
        };
        out::write_bytes(&[c]);
    }
    0
}

pub fn fold(args: &[&str]) -> i32 {
    let mut width = 80usize;
    let mut files: [&str; 16] = [""; 16];
    let mut nf = 0usize;
    let mut i = 0usize;
    while i < args.len() {
        if args[i] == "-w" && i + 1 < args.len() {
            match textutil::parse_i64(args[i + 1]) {
                Some(v) if v > 0 => width = v as usize,
                _ => {
                    errln!("fold: bad width");
                    return 2;
                }
            }
            i += 2;
        } else if nf < files.len() {
            files[nf] = args[i];
            nf += 1;
            i += 1;
        } else {
            i += 1;
        }
    }
    let data = match textutil::load_input(&files[..nf]) {
        Ok(d) => d,
        Err(e) => {
            errln!("fold: {}", e);
            return 1;
        }
    };
    let mut lines = Lines::new(data);
    while let Some(line) = lines.next() {
        if line.is_empty() {
            out::write_str("\n");
            continue;
        }
        let mut pos = 0usize;
        while pos < line.len() {
            let end = (pos + width).min(line.len());
            out::write_bytes(&line[pos..end]);
            out::write_str("\n");
            pos = end;
        }
    }
    0
}

pub fn sed(args: &[&str]) -> i32 {
    if args.is_empty() {
        errln!("usage: sed 's/old/new/[g]' [file]...");
        return 2;
    }
    let script = args[0].as_bytes();
    if script.len() < 4 || script[0] != b's' {
        errln!("sed: only s/old/new/[g] is supported");
        return 2;
    }
    let delim = script[1];
    let mut parts: [&[u8]; 2] = [&[], &[]];
    let mut part = 0usize;
    let mut start = 2usize;
    let mut i = 2usize;
    while i < script.len() {
        if script[i] == b'\\' && i + 1 < script.len() {
            i += 2;
            continue;
        }
        if script[i] == delim {
            parts[part] = &script[start..i];
            part += 1;
            start = i + 1;
            if part == 2 {
                break;
            }
        }
        i += 1;
    }
    if part < 2 {
        errln!("sed: bad substitution");
        return 2;
    }
    let old = parts[0];
    let new = parts[1];
    if old.is_empty() {
        errln!("sed: empty pattern");
        return 2;
    }
    let global = script[start..].contains(&b'g');
    let data = match textutil::load_input(&args[1..]) {
        Ok(d) => d,
        Err(e) => {
            errln!("sed: {}", e);
            return 1;
        }
    };
    let mut lines = Lines::new(data);
    while let Some(line) = lines.next() {
        let mut pos = 0usize;
        let mut replaced = false;
        while pos <= line.len() {
            if (!replaced || global)
                && pos + old.len() <= line.len()
                && &line[pos..pos + old.len()] == old
            {
                out::write_bytes(new);
                pos += old.len();
                replaced = true;
                if !global {
                    out::write_bytes(&line[pos..]);
                    break;
                }
            } else if pos < line.len() {
                out::write_bytes(&line[pos..pos + 1]);
                pos += 1;
            } else {
                break;
            }
        }
        out::write_str("\n");
    }
    0
}
