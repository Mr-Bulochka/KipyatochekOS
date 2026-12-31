// ==============================================================================
// kOS — fetch в правом верхнем окне
// ==============================================================================
// Как на референсе: заголовок окна, слева маленькая чашка, справа пары
// «подпись — значение». После вывода остаётся обычный shell, поэтому окно
// не одноразовое.
//
// Это порт rootfs-gfx/usr/bin/kos-fetch с shell на Rust: тот же вывод,
// те же ANSI-цвета и то же поведение (включая exec /bin/sh в конце).
// Цвета читаются из /run/kos/theme.env (демон kos-daynight), поэтому fetch
// меняется вместе с темой «день/ночь».
// ==============================================================================

use std::env;
use std::fs;
use std::io::{self, Write};
use std::os::unix::process::CommandExt;
use std::process::Command;
use std::thread;
use std::time::Duration;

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

// ------------------------------------------------------------------------------
// Тема: читаем /run/kos/theme.env, который пишет демон kos-daynight.
// ------------------------------------------------------------------------------
struct Palette {
    mint: String,
    mint2: String,
    cream: String,
    mute: String,
    dim: String,
    bg_deep: String,
    panel: String,
    phase: String,
}

fn env_value(text: &str, key: &str) -> Option<String> {
    let needle = format!("{}=", key);
    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix(&needle) {
            let value = rest.trim().trim_matches('"').trim_matches('\'');
            return Some(value.to_string());
        }
    }
    None
}

fn rgb_or(text: &str, key: &str, fallback: &str) -> String {
    env_value(text, key).unwrap_or_else(|| fallback.to_string())
}

impl Palette {
    fn load() -> Palette {
        let path = env::var("KOS_THEME_ENV").unwrap_or_else(|_| "/run/kos/theme.env".to_string());
        let text = fs::read_to_string(path).unwrap_or_default();
        let accent = rgb_or(&text, "KOS_ACCENT_RGB", "224;169;122");
        let accent2 = rgb_or(&text, "KOS_ACCENT2_RGB", "231;188;151");
        let text_rgb = rgb_or(&text, "KOS_TEXT_RGB", "234;220;203");
        let muted = rgb_or(&text, "KOS_MUTED_RGB", "166;146;126");
        let dim = rgb_or(&text, "KOS_DIM_RGB", "97;84;72");
        let bg_deep = rgb_or(&text, "KOS_BG_DEEP_RGB", "8;5;3");
        let panel = rgb_or(&text, "KOS_PANEL_RGB", "26;17;11");
        let phase = env_value(&text, "KOS_PHASE").unwrap_or_else(|| "day".to_string());
        Palette {
            mint: format!("\x1b[38;2;{}m", accent),
            mint2: format!("\x1b[1;38;2;{}m", accent2),
            cream: format!("\x1b[38;2;{}m", text_rgb),
            mute: format!("\x1b[38;2;{}m", muted),
            dim: format!("\x1b[38;2;{}m", dim),
            bg_deep: format!("\x1b[48;2;{}m", bg_deep),
            panel: format!("\x1b[48;2;{}m", panel),
            phase,
        }
    }
}

fn push_row(right: &mut Vec<String>, label: &str, value: &str, pal: &Palette) {
    right.push(format!(
        " {}{:<11}{} {}{}{}",
        pal.mint, label, RST, pal.cream, value, RST
    ));
}

fn kos_version() -> &'static str {
    static VER: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    VER.get_or_init(|| {
        std::fs::read_to_string("/etc/kos/version")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "0.2.0-beta".to_string())
    })
}

fn main() {
    // Ждём, пока Sway разложит окно: иначе ширина заголовка будет старой.
    thread::sleep(Duration::from_secs(2));

    let (rows, cols) = terminal_size();
    let pal = Palette::load();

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
    out.push_str(&format!("{}\x1b[2J\x1b[H", pal.bg_deep));
    out.push_str(&format!("  {}>_", pal.mint));
    out.push_str(&format!(
        "{}  {}kOS@desktop: ~  {}\u{00d7} ",
        pal.panel, pal.cream, pal.mute
    ));
    out.push_str(&format!("{} +", pal.bg_deep));
    if cols >= 44 {
        out.push_str(&format!(
            "\x1b[{}G{}\u{2014}  \u{25a1}  \u{2715}{}",
            cols - 11,
            pal.mute,
            RST
        ));
    }
    out.push('\n');
    out.push_str(&format!("{}\x1b[2K\n{}", pal.bg_deep, RST));

    // --- значения -------------------------------------------------------------
    let mut right: Vec<String> = Vec::new();
    right.push(format!(" {}{}{}", pal.mint2, "kOS@desktop", RST));
    right.push(format!(" {}------------{}", pal.dim, RST));

    let os_ver = format!("KipyatochekOS {}", kos_version());
    push_row(&mut right, "OS:", &os_ver, &pal);
    push_row(&mut right, "Kernel:", &kernel, &pal);
    push_row(&mut right, "Uptime:", &uptime, &pal);
    push_row(&mut right, "Packages:", &format!("{} (apk)", packages), &pal);
    push_row(&mut right, "Shell:", "ash", &pal);
    push_row(&mut right, "Resolution:", &format!("{}x{}", w, h), &pal);
    push_row(&mut right, "DE:", "Sway", &pal);
    push_row(&mut right, "WM:", &format!("Sway {}", sway_ver), &pal);
    push_row(
        &mut right,
        "Theme:",
        &format!("kOS ({})", pal.phase),
        &pal,
    );
    push_row(&mut right, "Icons:", "Nerd Font", &pal);
    push_row(&mut right, "Font:", "CaskaydiaCove NF 11", &pal);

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
        out.push_str(&format!("{}{:<21}{}  {}\n", pal.mint, cell, RST, rl));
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
