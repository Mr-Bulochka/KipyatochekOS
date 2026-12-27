// Математика и утилиты: calc/expr, seq, rand, yes, test, base, factor, gcd и т.д.

use crate::calc;
use crate::pit;
use crate::ramfs;
use crate::rng;
use crate::textutil::{self, Lines};
use crate::{errln, oprint, oprintln, out};

fn join_args(args: &[&str]) -> ([u8; 256], usize) {
    let mut buf = [0u8; 256];
    let mut len = 0usize;
    for (i, a) in args.iter().enumerate() {
        if i > 0 && len < buf.len() {
            buf[len] = b' ';
            len += 1;
        }
        let bytes = a.as_bytes();
        let n = bytes.len().min(buf.len() - len);
        buf[len..len + n].copy_from_slice(&bytes[..n]);
        len += n;
    }
    (buf, len)
}

pub fn calc_cmd(args: &[&str]) -> i32 {
    let (buf, len) = join_args(args);
    let mut expr_buf = [0u8; 256];
    let expr = if len > 0 {
        unsafe { core::str::from_utf8_unchecked(&buf[..len]) }
    } else {
        match out::stdin() {
            Some(data) => {
                let text = unsafe { core::str::from_utf8_unchecked(data) };
                let t = text.trim();
                let n = t.len().min(expr_buf.len());
                expr_buf[..n].copy_from_slice(&t.as_bytes()[..n]);
                unsafe { core::str::from_utf8_unchecked(&expr_buf[..n]) }
            }
            None => {
                errln!("usage: calc <expression>");
                return 2;
            }
        }
    };
    match calc::eval(expr) {
        Ok(v) => {
            oprintln!("{}", v);
            0
        }
        Err(e) => {
            errln!("calc: {}", e);
            1
        }
    }
}

pub fn seq(args: &[&str]) -> i32 {
    if args.is_empty() || args.len() > 3 {
        errln!("usage: seq [first [step]] last");
        return 2;
    }
    let mut nums = [0i64; 3];
    for (i, &a) in args.iter().enumerate() {
        match textutil::parse_i64(a) {
            Some(v) => nums[i] = v,
            None => {
                errln!("seq: bad number '{}'", a);
                return 2;
            }
        }
    }
    let (first, step, last) = match args.len() {
        1 => (1, 1, nums[0]),
        2 => (nums[0], 1, nums[1]),
        _ => (nums[0], nums[1], nums[2]),
    };
    if step == 0 {
        errln!("seq: step cannot be zero");
        return 2;
    }
    let count = if step > 0 && first <= last {
        (last as i128 - first as i128) / step as i128 + 1
    } else if step < 0 && first >= last {
        (first as i128 - last as i128) / (-(step as i128)) + 1
    } else {
        0
    };
    if count > 10000 {
        errln!("seq: too many numbers (max 10000)");
        return 2;
    }
    let mut v = first;
    loop {
        if (step > 0 && v > last) || (step < 0 && v < last) {
            break;
        }
        oprintln!("{}", v);
        match v.checked_add(step) {
            Some(n) => v = n,
            None => break,
        }
    }
    0
}

pub fn rand(args: &[&str]) -> i32 {
    let max = if args.is_empty() {
        100i64
    } else {
        match textutil::parse_i64(args[0]) {
            Some(v) if v > 0 => v,
            _ => {
                errln!("usage: rand [max]");
                return 2;
            }
        }
    };
    let r = (rng::next_u32() as u64 % max as u64) as i64;
    oprintln!("{}", r);
    0
}

pub fn yes(args: &[&str]) -> i32 {
    let mut count = 10usize;
    let mut text_args = args;
    if args.len() >= 2 {
        if let Some(v) = textutil::parse_i64(args[args.len() - 1]) {
            if v >= 0 {
                count = (v as usize).min(10000);
                text_args = &args[..args.len() - 1];
            }
        }
    }
    let (buf, len) = join_args(text_args);
    let text: &str = if len == 0 {
        "y"
    } else {
        unsafe { core::str::from_utf8_unchecked(&buf[..len]) }
    };
    for _ in 0..count {
        oprintln!("{}", text);
    }
    0
}

pub fn true_cmd(_args: &[&str]) -> i32 {
    0
}

pub fn false_cmd(_args: &[&str]) -> i32 {
    1
}

fn test_unary(op: &str, arg: &str) -> bool {
    match op {
        "-e" => ramfs::resolve(arg).is_some(),
        "-f" => match ramfs::resolve(arg) {
            Some(i) => i != ramfs::ROOT && ramfs::get(i).map(|e| !e.is_dir).unwrap_or(false),
            None => false,
        },
        "-d" => match ramfs::resolve(arg) {
            Some(i) => i == ramfs::ROOT || ramfs::get(i).map(|e| e.is_dir).unwrap_or(false),
            None => false,
        },
        "-z" => arg.is_empty(),
        "-n" => !arg.is_empty(),
        "-s" => ramfs::read_file(arg).map(|d| !d.is_empty()).unwrap_or(false),
        _ => false,
    }
}

fn eval_test(args: &[&str]) -> bool {
    if args.is_empty() {
        return false;
    }
    if args[0] == "!" {
        return !eval_test(&args[1..]);
    }
    if args[0] == "(" && args[args.len() - 1] == ")" {
        return eval_test(&args[1..args.len() - 1]);
    }
    for i in 1..args.len() {
        if args[i] == "-o" {
            return eval_test(&args[..i]) || eval_test(&args[i + 1..]);
        }
    }
    for i in 1..args.len() {
        if args[i] == "-a" {
            return eval_test(&args[..i]) && eval_test(&args[i + 1..]);
        }
    }
    match args.len() {
        1 => !args[0].is_empty(),
        2 => test_unary(args[0], args[1]),
        3 => match args[1] {
            "=" | "==" => args[0] == args[2],
            "!=" => args[0] != args[2],
            "-eq" | "-ne" | "-lt" | "-le" | "-gt" | "-ge" => {
                let a = textutil::parse_i64(args[0]);
                let b = textutil::parse_i64(args[2]);
                match (a, b) {
                    (Some(x), Some(y)) => match args[1] {
                        "-eq" => x == y,
                        "-ne" => x != y,
                        "-lt" => x < y,
                        "-le" => x <= y,
                        "-gt" => x > y,
                        "-ge" => x >= y,
                        _ => false,
                    },
                    _ => false,
                }
            }
            _ => false,
        },
        _ => false,
    }
}

pub fn test_cmd(args: &[&str]) -> i32 {
    if eval_test(args) {
        0
    } else {
        1
    }
}

pub fn bracket_cmd(args: &[&str]) -> i32 {
    if args.is_empty() || args[args.len() - 1] != "]" {
        errln!("[: missing ']'");
        return 2;
    }
    test_cmd(&args[..args.len() - 1])
}

fn parse_base_arg(s: &str) -> Option<u32> {
    let v = textutil::parse_i64(s)?;
    if (2..=36).contains(&v) {
        Some(v as u32)
    } else {
        None
    }
}

pub fn base(args: &[&str]) -> i32 {
    if args.len() < 2 || args.len() > 3 {
        errln!("usage: base <value> [from_base] <to_base>");
        return 2;
    }
    let (val_s, from, to) = if args.len() == 2 {
        let to = match parse_base_arg(args[1]) {
            Some(b) => b,
            None => {
                errln!("base: bad base '{}'", args[1]);
                return 2;
            }
        };
        (args[0], 10u32, to)
    } else {
        let from = match parse_base_arg(args[1]) {
            Some(b) => b,
            None => {
                errln!("base: bad base '{}'", args[1]);
                return 2;
            }
        };
        let to = match parse_base_arg(args[2]) {
            Some(b) => b,
            None => {
                errln!("base: bad base '{}'", args[2]);
                return 2;
            }
        };
        (args[0], from, to)
    };
    let v = match textutil::parse_base(val_s, from) {
        Some(v) => v,
        None => {
            errln!("base: bad number '{}' for base {}", val_s, from);
            return 2;
        }
    };
    let mut buf = [0u8; 80];
    let s = textutil::format_base(v, to, false, &mut buf);
    oprintln!("{}", unsafe { core::str::from_utf8_unchecked(s) });
    0
}

fn print_prefixed(v: i64, base: u32, prefix: &str) -> i32 {
    let mut buf = [0u8; 80];
    if v < 0 {
        oprint!("-{}", prefix);
        let s = textutil::format_base(v.unsigned_abs() as i64, base, false, &mut buf);
        oprintln!("{}", unsafe { core::str::from_utf8_unchecked(s) });
    } else {
        oprint!("{}", prefix);
        let s = textutil::format_base(v, base, false, &mut buf);
        oprintln!("{}", unsafe { core::str::from_utf8_unchecked(s) });
    }
    0
}

pub fn hex(args: &[&str]) -> i32 {
    if args.len() != 1 {
        errln!("usage: hex <number>");
        return 2;
    }
    match textutil::parse_i64(args[0]) {
        Some(v) => print_prefixed(v, 16, "0x"),
        None => {
            errln!("hex: bad number '{}'", args[0]);
            2
        }
    }
}

pub fn bin(args: &[&str]) -> i32 {
    if args.len() != 1 {
        errln!("usage: bin <number>");
        return 2;
    }
    match textutil::parse_i64(args[0]) {
        Some(v) => print_prefixed(v, 2, "0b"),
        None => {
            errln!("bin: bad number '{}'", args[0]);
            2
        }
    }
}

pub fn oct(args: &[&str]) -> i32 {
    if args.len() != 1 {
        errln!("usage: oct <number>");
        return 2;
    }
    match textutil::parse_i64(args[0]) {
        Some(v) => print_prefixed(v, 8, "0o"),
        None => {
            errln!("oct: bad number '{}'", args[0]);
            2
        }
    }
}

pub fn dec(args: &[&str]) -> i32 {
    if args.len() != 1 {
        errln!("usage: dec <number>");
        return 2;
    }
    match textutil::parse_i64(args[0]) {
        Some(v) => {
            oprintln!("{}", v);
            0
        }
        None => {
            errln!("dec: bad number '{}'", args[0]);
            2
        }
    }
}

pub fn sleep(args: &[&str]) -> i32 {
    if args.len() != 1 {
        errln!("usage: sleep <ms|Ns>");
        return 2;
    }
    let s = args[0];
    let (num_s, mult) = if let Some(rest) = s.strip_suffix("ms") {
        (rest, 1u64)
    } else if let Some(rest) = s.strip_suffix('s') {
        (rest, 1000u64)
    } else {
        (s, 1u64)
    };
    let n = match textutil::parse_i64(num_s) {
        Some(v) if v >= 0 => v as u64,
        _ => {
            errln!("sleep: bad time '{}'", s);
            return 2;
        }
    };
    let ms = n.saturating_mul(mult).min(60_000) as u32;
    pit::sleep_ms(ms);
    oprintln!("slept {} ms", ms);
    0
}

pub fn time_cmd(args: &[&str]) -> i32 {
    if args.is_empty() {
        errln!("usage: time <command> [args...]");
        return 2;
    }
    let (buf, len) = join_args(args);
    let line = unsafe { core::str::from_utf8_unchecked(&buf[..len]) };
    let start = pit::ticks();
    let status = crate::shell::execute_sub(line);
    let elapsed = pit::ticks().wrapping_sub(start).wrapping_mul(1000 / pit::TICK_HZ);
    oprintln!("real {}.{:02}s", elapsed / 1000, (elapsed % 1000) / 10);
    status
}

pub fn factor(args: &[&str]) -> i32 {
    if args.len() != 1 {
        errln!("usage: factor <number>");
        return 2;
    }
    let n = match textutil::parse_i64(args[0]) {
        Some(v) if v > 0 && v <= 1_000_000_000 => v as u64,
        _ => {
            errln!("factor: need 1..1000000000");
            return 2;
        }
    };
    oprint!("{}:", n);
    let mut x = n;
    let mut d = 2u64;
    while d * d <= x {
        while x % d == 0 {
            oprint!(" {}", d);
            x /= d;
        }
        d = if d == 2 { 3 } else { d + 2 };
    }
    if x > 1 {
        oprint!(" {}", x);
    }
    oprintln!();
    0
}

fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

pub fn gcd(args: &[&str]) -> i32 {
    if args.len() != 2 {
        errln!("usage: gcd <a> <b>");
        return 2;
    }
    let a = textutil::parse_i64(args[0]).map(|v| v.unsigned_abs());
    let b = textutil::parse_i64(args[1]).map(|v| v.unsigned_abs());
    match (a, b) {
        (Some(x), Some(y)) => {
            oprintln!("{}", gcd_u64(x, y));
            0
        }
        _ => {
            errln!("gcd: bad number");
            2
        }
    }
}

pub fn lcm(args: &[&str]) -> i32 {
    if args.len() != 2 {
        errln!("usage: lcm <a> <b>");
        return 2;
    }
    let a = textutil::parse_i64(args[0]).map(|v| v.unsigned_abs());
    let b = textutil::parse_i64(args[1]).map(|v| v.unsigned_abs());
    match (a, b) {
        (Some(x), Some(y)) => {
            if x == 0 || y == 0 {
                oprintln!("0");
                return 0;
            }
            let g = gcd_u64(x, y);
            match (x / g).checked_mul(y) {
                Some(v) => {
                    oprintln!("{}", v);
                    0
                }
                None => {
                    errln!("lcm: overflow");
                    1
                }
            }
        }
        _ => {
            errln!("lcm: bad number");
            2
        }
    }
}

fn is_prime(n: u64) -> bool {
    if n < 2 {
        return false;
    }
    if n % 2 == 0 {
        return n == 2;
    }
    let mut d = 3u64;
    while d * d <= n {
        if n % d == 0 {
            return false;
        }
        d += 2;
    }
    true
}

pub fn prime(args: &[&str]) -> i32 {
    if args.len() != 1 {
        errln!("usage: prime <number>");
        return 2;
    }
    let n = match textutil::parse_i64(args[0]) {
        Some(v) if v >= 0 => v as u64,
        _ => {
            errln!("prime: bad number");
            return 2;
        }
    };
    if is_prime(n) {
        oprintln!("{} is prime", n);
        0
    } else {
        oprintln!("{} is not prime", n);
        1
    }
}

static mut SIEVE: [bool; 10001] = [false; 10001];

pub fn primes(args: &[&str]) -> i32 {
    if args.len() != 1 {
        errln!("usage: primes <max>");
        return 2;
    }
    let n = match textutil::parse_i64(args[0]) {
        Some(v) if (0..=10000).contains(&v) => v as usize,
        _ => {
            errln!("primes: need 0..10000");
            return 2;
        }
    };
    unsafe {
        let sieve = &mut *core::ptr::addr_of_mut!(SIEVE);
        for i in 0..=n {
            sieve[i] = true;
        }
        sieve[0] = false;
        if n >= 1 {
            sieve[1] = false;
        }
        let mut p = 2usize;
        while p * p <= n {
            if sieve[p] {
                let mut m = p * p;
                while m <= n {
                    sieve[m] = false;
                    m += p;
                }
            }
            p += 1;
        }
        for i in 2..=n {
            if sieve[i] {
                oprintln!("{}", i);
            }
        }
    }
    0
}

pub fn uuid(_args: &[&str]) -> i32 {
    let a = rng::next_u64().to_le_bytes();
    let b = rng::next_u64().to_le_bytes();
    let mut bytes = [0u8; 16];
    bytes[..8].copy_from_slice(&a);
    bytes[8..].copy_from_slice(&b);
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    oprint!("{:02x}{:02x}{:02x}{:02x}-", bytes[0], bytes[1], bytes[2], bytes[3]);
    oprint!("{:02x}{:02x}-", bytes[4], bytes[5]);
    oprint!("{:02x}{:02x}-", bytes[6], bytes[7]);
    oprint!("{:02x}{:02x}-", bytes[8], bytes[9]);
    oprintln!(
        "{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]
    );
    0
}

pub fn sum(args: &[&str]) -> i32 {
    let mut total: i64 = 0;
    if args.is_empty() {
        let data = match out::stdin() {
            Some(d) => d,
            None => {
                errln!("usage: sum <number>...");
                return 2;
            }
        };
        let mut lines = Lines::new(data);
        while let Some(line) = lines.next() {
            let s = unsafe { core::str::from_utf8_unchecked(line) }.trim();
            if s.is_empty() {
                continue;
            }
            match textutil::parse_i64(s) {
                Some(v) => match total.checked_add(v) {
                    Some(t) => total = t,
                    None => {
                        errln!("sum: overflow");
                        return 1;
                    }
                },
                None => {
                    errln!("sum: bad number '{}'", s);
                    return 1;
                }
            }
        }
    } else {
        for &a in args {
            match textutil::parse_i64(a) {
                Some(v) => match total.checked_add(v) {
                    Some(t) => total = t,
                    None => {
                        errln!("sum: overflow");
                        return 1;
                    }
                },
                None => {
                    errln!("sum: bad number '{}'", a);
                    return 2;
                }
            }
        }
    }
    oprintln!("{}", total);
    0
}

pub fn roman(args: &[&str]) -> i32 {
    if args.len() != 1 {
        errln!("usage: roman <1..3999>");
        return 2;
    }
    let n = match textutil::parse_i64(args[0]) {
        Some(v) if (1..=3999).contains(&v) => v as usize,
        _ => {
            errln!("roman: need 1..3999");
            return 2;
        }
    };
    let values = [1000, 900, 500, 400, 100, 90, 50, 40, 10, 9, 5, 4, 1];
    let symbols = ["M", "CM", "D", "CD", "C", "XC", "L", "XL", "X", "IX", "V", "IV", "I"];
    let mut x = n;
    for i in 0..values.len() {
        while x >= values[i] {
            oprint!("{}", symbols[i]);
            x -= values[i];
        }
    }
    oprintln!();
    0
}

pub fn dice(args: &[&str]) -> i32 {
    let sides = if args.is_empty() {
        6u32
    } else {
        match textutil::parse_i64(args[0]) {
            Some(v) if (2..=1000).contains(&v) => v as u32,
            _ => {
                errln!("usage: dice [sides 2..1000]");
                return 2;
            }
        }
    };
    let roll = rng::next_u32() % sides + 1;
    oprintln!("dice: {}", roll);
    0
}

pub fn coin(_args: &[&str]) -> i32 {
    if rng::next_u32() & 1 == 0 {
        oprintln!("heads");
    } else {
        oprintln!("tails");
    }
    0
}
