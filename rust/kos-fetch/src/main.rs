// ==============================================================================
// kOS — fetch в правом верхнем окне
// ==============================================================================
// Как на референсе: заголовок окна, слева маленькая чашка, справа пары
// «подпись — значение». После вывода остаётся обычный shell, поэтому окно
// не одноразовое.
//
// Это порт rootfs-gfx/usr/bin/kos-fetch с shell на Rust: тот же вывод,
// те же ANSI-цвета и то же поведение (включая exec /bin/sh в конце).
// ==============================================================================

use std::fs;
use std::io::{self, Write};
use std::os::unix::process::CommandExt;
use std::process::Command;
use std::thread;
use std::time::Duration;

const MINT: &str = "\x1b[38;2;217;139;95m";
const MINT2: &str = "\x1b[1;38;2;239;177;133m";
const CREAM: &str = "\x1b[38;2;234;220;203m";
const MUTE: &str = "\x1b[38;2;166;146;126m";
const DIM: &str = "\x1b[38;2;95;76;62m";
const RST: &str = "\x1b[0m";

const TERM: &str = "xterm-256color";

#[repr(C)]
struct Winsize {
    ws_row: u16,
    ws_col: u16,
    ws_xpixel: u16,
    ws_ypixel: u16,
}

extern "C" {
    fn ioctl(fd: i32, request: u64, ...) -> i32;
}

const TIOCGWINSZ: u64 = 0x5413;

// Размер терминала, как `stty size` (читает stdin). Если stdin не tty —
// запасные 60x18, как в прежнем скрипте.
fn terminal_size() -> (i64, i64) {
    let mut ws = Winsize {
        ws_row: 0,
        ws_col: 0,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    let ok = unsafe { ioctl(0, TIOCGWINSZ, &mut ws) } == 0;
    if ok {
        (ws.ws_row as i64, ws.ws_col as i64)
    } else {
        (18, 60)
    }
}

fn run_stdout(program: &str, args: &[&str]) -> String {
    match Command::new(program).args(args).env("TERM", TERM).output() {
        Ok(out) => String::from_utf8_lossy(&out.stdout).into_owned(),
        Err(_) => String::new(),
    }
}

fn kernel_release() -> String {
    let raw = run_stdout("uname", &["-r"]);
    let line = raw.lines().next().unwrap_or("");
    let kernel: String = line.chars().take(22).collect();
    if kernel.is_empty() {
        "?".to_string()
    } else {
        kernel
    }
}

fn uptime() -> String {
    let raw = fs::read_to_string("/proc/uptime").unwrap_or_default();
    let up_s: i64 = raw
        .split_whitespace()
        .next()
        .and_then(|field| field.split('.').next())
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0);
    let up_h = up_s / 3600;
    let up_m = (up_s % 3600) / 60;
    if up_h > 0 {
        format!("{}h {}m", up_h, up_m)
    } else {
        format!("{}m", up_m)
    }
}

fn packages() -> String {
    let raw = fs::read_to_string("/etc/kos/packages").unwrap_or_default();
    let packages = raw.trim_end_matches('\n');
    if !packages.is_empty() {
        return packages.to_string();
    }
    let installed = fs::read_to_string("/lib/apk/db/installed").unwrap_or_default();
    installed
        .lines()
        .filter(|line| line.starts_with("P:"))
        .count()
        .to_string()
}

fn extract_dim(text: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\":", key);
    let start = text.find(&needle)? + needle.len();
    let rest = text[start..].trim_start_matches(' ');
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    if digits.is_empty() {
        None
    } else {
        Some(digits)
    }
}

fn resolution() -> (String, String) {
    let out = run_stdout("swaymsg", &["-t", "get_outputs", "-r"]);
    let w = extract_dim(&out, "width").unwrap_or_else(|| "1280".to_string());
    let h = extract_dim(&out, "height").unwrap_or_else(|| "800".to_string());
    (w, h)
}

fn sway_version() -> String {
    let out = run_stdout("sway", &["--version"]);
    let ver = out.split_whitespace().nth(2).unwrap_or("");
    if ver.is_empty() {
        "?".to_string()
    } else {
        ver.to_string()
    }
}

fn push_row(right: &mut Vec<String>, label: &str, value: &str) {
    right.push(format!(
        " {}{:<11}{} {}{}{}",
        MINT, label, RST, CREAM, value, RST
    ));
}

fn main() {
    // Ждём, пока Sway разложит окно: иначе ширина заголовка будет старой.
    thread::sleep(Duration::from_secs(2));

    let (rows, cols) = terminal_size();

    let kernel = kernel_release();
    let uptime = uptime();
    let packages = packages();
    let (w, h) = resolution();
    let sway_ver = sway_version();

    let mut out = String::new();

    // --- заголовок окна -------------------------------------------------------
    // Сначала весь ряд тёмный, затем «вкладка» с заголовком — светлее. Сброс
    // атрибутов внутри вкладки сбросил бы фон, поэтому фон задаём явно и не
    // сбрасываем до конца строки.
    out.push_str("\x1b[?25l\x1b[?7l");
    out.push_str("\x1b[48;2;8;5;3m\x1b[2K\x1b[H");
    out.push_str(&format!("  {}>_", MINT));
    out.push_str(&format!(
        "\x1b[48;2;26;17;11m  {}kOS@desktop: ~  {}\u{00d7} ",
        CREAM, MUTE
    ));
    out.push_str("\x1b[48;2;8;5;3m +");
    if cols >= 44 {
        out.push_str(&format!(
            "\x1b[{}G{}\u{2014}  \u{25a1}  \u{2715}{}",
            cols - 11,
            MUTE,
            RST
        ));
    }
    out.push('\n');
    out.push_str(&format!("\x1b[48;2;8;5;3m\x1b[2K\n{}", RST));

    // --- значения -------------------------------------------------------------
    let mut right: Vec<String> = Vec::new();
    right.push(format!(" {}{}{}", MINT2, "kOS@desktop", RST));
    right.push(format!(" {}------------{}", DIM, RST));

    push_row(&mut right, "OS:", "KipyatochekOS 0.1.0a");
    push_row(&mut right, "Kernel:", &kernel);
    push_row(&mut right, "Uptime:", &uptime);
    push_row(&mut right, "Packages:", &format!("{} (apk)", packages));
    push_row(&mut right, "Shell:", "ash");
    push_row(&mut right, "Resolution:", &format!("{}x{}", w, h));
    push_row(&mut right, "DE:", "Sway");
    push_row(&mut right, "WM:", &format!("Sway {}", sway_ver));
    push_row(&mut right, "Theme:", "kOS coffee");
    push_row(&mut right, "Icons:", "Nerd Font");
    push_row(&mut right, "Font:", "CaskaydiaCove NF 11");

    // --- две колонки: чашка слева, fetch справа -------------------------------
    let cup_raw = fs::read_to_string("/etc/kos/ascii/cup-mini.txt").unwrap_or_default();
    let cup_n = cup_raw.bytes().filter(|&b| b == b'\n').count();
    let cup_lines: Vec<&str> = cup_raw.split('\n').take(cup_n).collect();
    // Ширина блока — по самой широкой строке; короткие строки дополняем
    // пробелами, чтобы стенки чашки стояли в одних и тех же колонках.
    let cup_w = cup_lines
        .iter()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0);
    let max = cup_n.max(right.len());

    for i in 0..max {
        let cl = cup_lines.get(i).copied().unwrap_or("");
        let cell = format!("{:<width$}", cl, width = cup_w);
        let rl = right.get(i).map(String::as_str).unwrap_or("");
        // Блок чашки (сдвиг 5 + арт 11 = 16 колонок) печатаем в поле 21:
        // 5 + 11 + 5 — арт визуально по центру поля.
        out.push_str(&format!("{}{:<21}{}  {}\n", MINT, cell, RST, rl));
    }

    // Подтянуть приглашение к низу окна.
    let used = 2 + max + 1;
    let blanks = rows - used as i64;
    for _ in 0..blanks.max(0) {
        out.push('\n');
    }

    out.push_str("\x1b[?25h\x1b[?7h");

    let mut stdout = io::stdout();
    let _ = stdout.write_all(out.as_bytes());
    let _ = stdout.flush();

    let err = Command::new("/bin/sh")
        .env("TERM", TERM)
        .env("KOS_KEEP", "1")
        .exec();
    eprintln!("kos-fetch: failed to exec /bin/sh: {}", err);
    std::process::exit(1);
}
