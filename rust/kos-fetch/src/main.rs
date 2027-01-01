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
#[cfg(unix)]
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
    if ok && ws.ws_row > 0 && ws.ws_col > 0 {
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

fn format_uptime_text(raw: &str) -> String {
    let up_s: i64 = raw
        .split_whitespace()
        .next()
        .and_then(|field| field.split('.').next())
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0)
        .max(0);
    let up_h = up_s / 3600;
    let up_m = (up_s % 3600) / 60;
    if up_h > 0 {
        format!("{}h {}m", up_h, up_m)
    } else {
        format!("{}m", up_m)
    }
}

fn uptime() -> String {
    let raw = fs::read_to_string("/proc/uptime").unwrap_or_default();
    format_uptime_text(&raw)
}

fn packages_from(etc_packages: &str, installed_db: &str) -> String {
    let packages = etc_packages.trim();
    if !packages.is_empty() {
        return packages.to_string();
    }
    installed_db
        .lines()
        .filter(|line| line.starts_with("P:"))
        .count()
        .to_string()
}

fn packages() -> String {
    let raw = fs::read_to_string("/etc/kos/packages").unwrap_or_default();
    let installed = fs::read_to_string("/lib/apk/db/installed").unwrap_or_default();
    packages_from(&raw, &installed)
}

fn extract_dim(text: &str, key: &str) -> Option<String> {
    let needle = format!("\"{}\":", key);
    let start = text.find(&needle)? + needle.len();
    let rest = text[start..].trim_start();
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

fn valid_rgb(value: &str) -> bool {
    let mut parts = value.split(';');
    let (Some(r), Some(g), Some(b), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    [r, g, b].iter().all(|part| {
        !part.is_empty()
            && part.len() <= 3
            && part.bytes().all(|c| c.is_ascii_digit())
            && part.parse::<u16>().map(|n| n <= 255).unwrap_or(false)
    })
}

fn rgb_or(text: &str, key: &str, fallback: &str) -> String {
    match env_value(text, key) {
        Some(value) if valid_rgb(&value) => value,
        _ => fallback.to_string(),
    }
}

fn parse_phase(text: &str) -> String {
    match env_value(text, "KOS_PHASE").as_deref() {
        Some(phase @ ("morning" | "day" | "evening" | "night")) => phase.to_string(),
        _ => "day".to_string(),
    }
}

fn cup_lines_from(raw: &str) -> Vec<&str> {
    raw.lines().collect()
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
        let phase = parse_phase(&text);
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

fn write_out(text: &str) {
    let mut stdout = io::stdout();
    let _ = stdout.write_all(text.as_bytes());
    let _ = stdout.flush();
}

fn render_card(rows: i64) -> String {
    let pal = Palette::load();

    let kernel = kernel_release();
    let uptime = uptime();
    let packages = packages();
    let (w, h) = resolution();
    let sway_ver = sway_version();

    let mut out = String::new();

    // Заголовок окна — штатная шапка Sway; OSC 0 задаёт имя окна.
    out.push_str("\x1b]0;kOS — fetch\x07");
    out.push_str("\x1b[?25l\x1b[?7l");
    out.push_str(&format!("{}\x1b[2J\x1b[H", pal.bg_deep));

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
    let cup_lines = cup_lines_from(&cup_raw);
    let cup_n = cup_lines.len();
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
    let used = max as i64 + 1;
    let blanks = rows - used as i64;
    for _ in 0..blanks.max(0) {
        out.push('\n');
    }

    out.push_str("\x1b[?25h\x1b[?7h");
    out
}

#[cfg(unix)]
fn run_shell_with_resize() -> ! {
    const SIGINT: i32 = 2;
    const SIGQUIT: i32 = 3;
    const SIGTSTP: i32 = 20;
    const SIGWINCH: i32 = 28;
    const SIG_IGN: usize = 1;

    extern "C" {
        fn signal(sig: i32, handler: usize) -> usize;
        fn kill(pid: i32, sig: i32) -> i32;
    }

    let mut child = match Command::new("/bin/sh")
        .env("TERM", TERM)
        .env("KOS_KEEP", "1")
        .spawn()
    {
        Ok(child) => child,
        Err(err) => {
            eprintln!("kos-fetch: failed to exec /bin/sh: {}", err);
            std::process::exit(1);
        }
    };

    unsafe {
        signal(SIGINT, SIG_IGN);
        signal(SIGQUIT, SIG_IGN);
        signal(SIGTSTP, SIG_IGN);
    }

    let mut last_size = terminal_size();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => std::process::exit(status.code().unwrap_or(0)),
            Ok(None) => {}
            Err(_) => {}
        }
        thread::sleep(Duration::from_millis(80));
        let size = terminal_size();
        if size != last_size {
            last_size = size;
            write_out(&render_card(size.0));
            unsafe {
                kill(child.id() as i32, SIGWINCH);
            }
        }
    }
}

fn main() {
    if std::env::args().skip(1).any(|a| a == "-h" || a == "--help") {
        println!("kos-fetch — карточка системы в окне терминала, затем /bin/sh");
        println!("Использование: kos-fetch");
        return;
    }
    // Ждём, пока Sway разложит окно: иначе размер окна будет старым.
    thread::sleep(Duration::from_secs(2));

    let (rows, _cols) = terminal_size();
    write_out(&render_card(rows));

    #[cfg(unix)]
    run_shell_with_resize();

    #[cfg(not(unix))]
    {
        let _ = Command::new("/bin/sh").env("TERM", TERM).env("KOS_KEEP", "1").status();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_dim_handles_compact_and_spaced_json() {
        assert_eq!(extract_dim(r#"{"width":1920,"height":1080}"#, "width"), Some("1920".to_string()));
        assert_eq!(extract_dim("{\n  \"height\": 800\n}", "height"), Some("800".to_string()));
        assert_eq!(extract_dim(r#"{"width":abc}"#, "width"), None);
        assert_eq!(extract_dim(r#"{"height":600}"#, "width"), None);
    }

    #[test]
    fn env_value_reads_quoted_and_unquoted_values() {
        let text = "KOS_ACCENT_RGB=\"224;169;122\"\nKOS_PHASE='night'\nKOS_TEXT_RGB=1;2;3\n# KOS_MODE=night\n";
        assert_eq!(env_value(text, "KOS_ACCENT_RGB").as_deref(), Some("224;169;122"));
        assert_eq!(env_value(text, "KOS_PHASE").as_deref(), Some("night"));
        assert_eq!(env_value(text, "KOS_TEXT_RGB").as_deref(), Some("1;2;3"));
        assert_eq!(env_value(text, "KOS_MODE"), None);
        assert_eq!(env_value(text, "KOS_ACCENT"), None);
    }

    #[test]
    fn rgb_values_are_validated_before_ansi_use() {
        assert!(valid_rgb("224;169;122"));
        assert!(valid_rgb("0;0;0"));
        assert!(valid_rgb("255;255;255"));
        assert!(!valid_rgb("256;0;0"));
        assert!(!valid_rgb("1;2"));
        assert!(!valid_rgb("1;2;3;4"));
        assert!(!valid_rgb("1;2;3m"));
        assert!(!valid_rgb(";1;2"));
        assert_eq!(rgb_or("KOS_ACCENT_RGB=\"1;2;3\"", "KOS_ACCENT_RGB", "9;9;9"), "1;2;3");
        assert_eq!(rgb_or("KOS_ACCENT_RGB=\"1;2;3m\x1b[2J\"", "KOS_ACCENT_RGB", "9;9;9"), "9;9;9");
        assert_eq!(rgb_or("", "KOS_ACCENT_RGB", "9;9;9"), "9;9;9");
    }

    #[test]
    fn phase_only_accepts_known_values() {
        assert_eq!(parse_phase("KOS_PHASE=night"), "night");
        assert_eq!(parse_phase("KOS_PHASE=\"evening\""), "evening");
        assert_eq!(parse_phase("KOS_PHASE=day\x1b[2J"), "day");
        assert_eq!(parse_phase(""), "day");
    }

    #[test]
    fn uptime_formats_hours_and_minutes() {
        assert_eq!(format_uptime_text(""), "0m");
        assert_eq!(format_uptime_text("59.99 100.0\n"), "0m");
        assert_eq!(format_uptime_text("60.00 100.0\n"), "1m");
        assert_eq!(format_uptime_text("3661.50 0\n"), "1h 1m");
        assert_eq!(format_uptime_text("90000 0\n"), "25h 0m");
        assert_eq!(format_uptime_text("bad 0\n"), "0m");
    }

    #[test]
    fn packages_prefer_marker_file_and_fall_back_to_apk_db() {
        assert_eq!(packages_from("kOS 1.0\n", "P:a\nP:b\n"), "kOS 1.0");
        assert_eq!(packages_from("\n", "P:a\nP:b\nV:1\nP:c\n"), "3");
        assert_eq!(packages_from("", ""), "0");
    }

    #[test]
    fn cup_lines_keep_last_line_without_trailing_newline() {
        assert_eq!(cup_lines_from("a\nb\n"), vec!["a", "b"]);
        assert_eq!(cup_lines_from("a\nb"), vec!["a", "b"]);
        assert_eq!(cup_lines_from("a\r\nb\r\n"), vec!["a", "b"]);
        assert!(cup_lines_from("").is_empty());
    }
}
