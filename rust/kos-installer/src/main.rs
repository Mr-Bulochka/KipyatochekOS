use std::collections::BTreeSet;
use std::env;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::ptr;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

const VERSION: &str = "1.0.0";
const WIN_W: i32 = 760;
const WIN_H: i32 = 520;
const KOS_INSTALL: &str = "/usr/bin/kos-install";
const KOS_INSTALL_LOG: &str = "/run/kos/kos-install.log";
const THEME_ENV: &str = "/run/kos/theme.env";
const THEME_CONF: &str = "/etc/kos/theme.conf";
const DISK_ROWS: usize = 5;

const SDL_INIT_VIDEO: u32 = 0x20;
const SDL_INIT_EVENTS: u32 = 0x4000;
const SDL_WINDOW_SHOWN: u32 = 0x4;
const SDL_WINDOWPOS_CENTERED: c_int = 0x2fff0000;
const SDL_RENDERER_SOFTWARE: u32 = 0x1;
const SDL_BLENDMODE_BLEND: c_int = 1;

const SDL_QUIT: u32 = 0x100;
const SDL_WINDOWEVENT: u32 = 0x200;
const SDL_KEYDOWN: u32 = 0x300;
const SDL_MOUSEMOTION: u32 = 0x400;
const SDL_MOUSEBUTTONDOWN: u32 = 0x401;
const SDL_MOUSEWHEEL: u32 = 0x403;

const SDL_WINDOWEVENT_EXPOSED: u8 = 3;
const SDL_WINDOWEVENT_CLOSE: u8 = 14;

const SDLK_ESCAPE: i32 = 27;
const SDLK_RETURN: i32 = 13;
const SDLK_TAB: i32 = 9;
const SDLK_SPACE: i32 = 32;
const SDLK_1: i32 = 49;
const SDLK_5: i32 = 53;
const SDLK_RIGHT: i32 = 0x4000_004F;
const SDLK_LEFT: i32 = 0x4000_0050;
const SDLK_DOWN: i32 = 0x4000_0051;
const SDLK_UP: i32 = 0x4000_0052;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SdlRect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl SdlRect {
    fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
struct SdlColor {
    r: u8,
    g: u8,
    b: u8,
    a: u8,
}

#[repr(C, align(8))]
struct EventBuf([u8; 64]);

extern "C" {
    fn SDL_InitSubSystem(flags: u32) -> c_int;
    fn SDL_Quit();
    fn SDL_GetError() -> *const c_char;
    fn SDL_CreateWindow(
        title: *const c_char,
        x: c_int,
        y: c_int,
        w: c_int,
        h: c_int,
        flags: u32,
    ) -> *mut c_void;
    fn SDL_DestroyWindow(window: *mut c_void);
    fn SDL_CreateRenderer(window: *mut c_void, index: c_int, flags: u32) -> *mut c_void;
    fn SDL_DestroyRenderer(renderer: *mut c_void);
    fn SDL_SetRenderDrawColor(renderer: *mut c_void, r: u8, g: u8, b: u8, a: u8) -> c_int;
    fn SDL_SetRenderDrawBlendMode(renderer: *mut c_void, blend: c_int) -> c_int;
    fn SDL_RenderClear(renderer: *mut c_void) -> c_int;
    fn SDL_RenderFillRect(renderer: *mut c_void, rect: *const SdlRect) -> c_int;
    fn SDL_RenderPresent(renderer: *mut c_void);
    fn SDL_PollEvent(event: *mut c_void) -> c_int;
    fn SDL_Delay(ms: u32);
    fn SDL_CreateTextureFromSurface(renderer: *mut c_void, surface: *mut c_void) -> *mut c_void;
    fn SDL_FreeSurface(surface: *mut c_void);
    fn SDL_QueryTexture(
        texture: *mut c_void,
        format: *mut u32,
        access: *mut c_int,
        w: *mut c_int,
        h: *mut c_int,
    ) -> c_int;
    fn SDL_RenderCopy(
        renderer: *mut c_void,
        texture: *mut c_void,
        srcrect: *const SdlRect,
        dstrect: *const SdlRect,
    ) -> c_int;
    fn SDL_DestroyTexture(texture: *mut c_void);

    fn TTF_Init() -> c_int;
    fn TTF_OpenFont(path: *const c_char, ptsize: c_int) -> *mut c_void;
    fn TTF_RenderUTF8_Blended(font: *mut c_void, text: *const c_char, fg: SdlColor) -> *mut c_void;
    fn TTF_SizeUTF8(font: *mut c_void, text: *const c_char, w: *mut c_int, h: *mut c_int) -> c_int;
    fn TTF_CloseFont(font: *mut c_void);
    fn TTF_Quit();
}

fn sdl_error() -> String {
    unsafe {
        let e = SDL_GetError();
        if e.is_null() {
            "неизвестная ошибка SDL".to_string()
        } else {
            CStr::from_ptr(e).to_string_lossy().into_owned()
        }
    }
}

fn buf_u32(b: &[u8; 64], off: usize) -> u32 {
    u32::from_ne_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn buf_i32(b: &[u8; 64], off: usize) -> i32 {
    i32::from_ne_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

type Rgb = (u8, u8, u8);

#[derive(Clone, Debug)]
struct Theme {
    bg: Rgb,
    bg_deep: Rgb,
    panel: Rgb,
    panel_alt: Rgb,
    border: Rgb,
    border_hi: Rgb,
    accent: Rgb,
    accent2: Rgb,
    text: Rgb,
    text_bright: Rgb,
    muted: Rgb,
    dim: Rgb,
    urgent: Rgb,
}

impl Default for Theme {
    fn default() -> Self {
        Theme {
            bg: (0x0d, 0x09, 0x06),
            bg_deep: (0x08, 0x05, 0x03),
            panel: (0x1a, 0x11, 0x0b),
            panel_alt: (0x2a, 0x1d, 0x13),
            border: (0x3a, 0x28, 0x19),
            border_hi: (0x58, 0x3f, 0x2a),
            accent: (0xe0, 0xa9, 0x7a),
            accent2: (0xe7, 0xbc, 0x97),
            text: (0xea, 0xdc, 0xcb),
            text_bright: (0xf1, 0xe8, 0xdd),
            muted: (0xa6, 0x92, 0x7e),
            dim: (0x5d, 0x4a, 0x3a),
            urgent: (0xd3, 0x7e, 0x60),
        }
    }
}

fn unquote(s: &str) -> &str {
    let s = s.trim();
    let b = s.as_bytes();
    if b.len() >= 2
        && ((b[0] == b'"' && b[b.len() - 1] == b'"')
            || (b[0] == b'\'' && b[b.len() - 1] == b'\''))
    {
        &s[1..s.len() - 1]
    } else {
        s
    }
}

fn parse_hex(s: &str) -> Option<Rgb> {
    let s = unquote(s).trim().trim_start_matches('#');
    if s.len() != 6 || !s.is_ascii() {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some((r, g, b))
}

fn apply_theme_text(t: &mut Theme, text: &str) {
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            match k.trim() {
                "KOS_BG" | "day_bg" => if let Some(c) = parse_hex(v) { t.bg = c },
                "KOS_BG_DEEP" => if let Some(c) = parse_hex(v) { t.bg_deep = c },
                "KOS_PANEL" | "day_panel" => if let Some(c) = parse_hex(v) { t.panel = c },
                "KOS_PANEL_ALT" => if let Some(c) = parse_hex(v) { t.panel_alt = c },
                "KOS_BORDER" | "day_border" => if let Some(c) = parse_hex(v) { t.border = c },
                "KOS_BORDER_HI" => if let Some(c) = parse_hex(v) { t.border_hi = c },
                "KOS_ACCENT" | "day_accent" => if let Some(c) = parse_hex(v) { t.accent = c },
                "KOS_ACCENT2" => if let Some(c) = parse_hex(v) { t.accent2 = c },
                "KOS_TEXT" | "day_text" => if let Some(c) = parse_hex(v) { t.text = c },
                "KOS_TEXT_BRIGHT" => if let Some(c) = parse_hex(v) { t.text_bright = c },
                "KOS_MUTED" | "day_muted" => if let Some(c) = parse_hex(v) { t.muted = c },
                "KOS_DIM" => if let Some(c) = parse_hex(v) { t.dim = c },
                "KOS_URGENT" => if let Some(c) = parse_hex(v) { t.urgent = c },
                _ => {}
            }
        }
    }
}

fn load_theme() -> Theme {
    let mut t = Theme::default();
    if let Ok(text) = fs::read_to_string(THEME_CONF) {
        apply_theme_text(&mut t, &text);
    }
    if let Ok(text) = fs::read_to_string(THEME_ENV) {
        apply_theme_text(&mut t, &text);
    }
    t
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Disk {
    dev: String,
    bytes: u64,
    model: String,
    live: bool,
}

impl Disk {
    fn size_text(&self) -> String {
        if self.bytes == 0 {
            "размер неизвестен".to_string()
        } else {
            human_size(self.bytes)
        }
    }
}

fn human_size(bytes: u64) -> String {
    if bytes >= 1_000_000_000 {
        format!("{:.1} ГБ", bytes as f64 / 1_000_000_000.0)
    } else if bytes >= 1_000_000 {
        format!("{:.0} МБ", bytes as f64 / 1_000_000.0)
    } else {
        format!("{:.0} КБ", bytes as f64 / 1_000.0)
    }
}

fn candidate_name(name: &str) -> bool {
    if name.is_empty()
        || ["loop", "ram", "zram", "sr", "fd", "dm-", "md", "nbd", "rbd"]
            .iter()
            .any(|p| name.starts_with(p))
    {
        return false;
    }
    if let Some(rest) = name.strip_prefix("nvme") {
        return !rest.is_empty()
            && rest.chars().all(|c| c.is_ascii_digit() || c == 'n')
            && rest.matches('n').count() == 1
            && !rest.starts_with('n')
            && !rest.ends_with('n')
            && rest.split('n').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    }
    if let Some(rest) = name.strip_prefix("mmcblk") {
        return !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit());
    }
    for prefix in ["sd", "vd", "hd", "xvd"] {
        if let Some(rest) = name.strip_prefix(prefix) {
            return !rest.is_empty() && rest.chars().all(|c| c.is_ascii_lowercase());
        }
    }
    false
}

fn parent_disk(dev: &str) -> String {
    let Some(name) = dev.strip_prefix("/dev/") else {
        return dev.to_string();
    };
    if name.starts_with("nvme") || name.starts_with("mmcblk") {
        if let Some(pos) = name.rfind('p') {
            if pos + 1 < name.len() && name[pos + 1..].chars().all(|c| c.is_ascii_digit()) {
                return format!("/dev/{}", &name[..pos]);
            }
        }
    } else {
        for prefix in ["sd", "vd", "hd", "xvd"] {
            if let Some(rest) = name.strip_prefix(prefix) {
                if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit() || c.is_ascii_lowercase()) {
                    let stem: String = rest.chars().take_while(|c| c.is_ascii_lowercase()).collect();
                    return format!("/dev/{}{}", prefix, stem);
                }
            }
        }
    }
    dev.to_string()
}

fn disk_from_path(dev: &str) -> String {
    if dev.starts_with("/dev/") {
        dev.to_string()
    } else if dev.starts_with("dev/") {
        format!("/{}", dev)
    } else {
        format!("/dev/{}", dev)
    }
}

fn disk_name<'a>(dev: &'a str) -> &'a str {
    dev.strip_prefix("/dev/").unwrap_or(dev)
}

fn is_whole_disk(dev: &str) -> bool {
    let name = disk_name(dev);
    dev.starts_with("/dev/") && candidate_name(name) && parent_disk(dev) == dev
}

fn live_disks_from(mounts: &str, cmdline: &str, live_hint: Option<&str>) -> BTreeSet<String> {
    let mut live = BTreeSet::new();
    for line in mounts.lines() {
        let mut fields = line.split_whitespace();
        let Some(dev) = fields.next() else { continue };
        let Some(mp) = fields.next() else { continue };
        if mp == "/persist" || !dev.starts_with("/dev/") {
            continue;
        }
        let disk = parent_disk(dev);
        if is_whole_disk(&disk) {
            live.insert(disk);
        }
    }
    for tok in cmdline.split_whitespace() {
        if let Some(src) = tok.strip_prefix("kos.source=") {
            if src.starts_with("/dev/") {
                let disk = parent_disk(src);
                if is_whole_disk(&disk) {
                    live.insert(disk);
                }
            }
        }
    }
    if let Some(hint) = live_hint {
        let hint = hint.trim();
        if !hint.is_empty() {
            let disk = parent_disk(&disk_from_path(hint));
            if is_whole_disk(&disk) {
                live.insert(disk);
            }
        }
    }
    live
}

fn current_live_disks() -> BTreeSet<String> {
    let mounts = fs::read_to_string("/proc/mounts").unwrap_or_default();
    let cmdline = fs::read_to_string("/proc/cmdline").unwrap_or_default();
    let hint = fs::read_to_string("/run/kos/live-disk").ok();
    live_disks_from(&mounts, &cmdline, hint.as_deref())
}

fn read_u64(path: &str) -> Option<u64> {
    fs::read_to_string(path).ok()?.trim().parse::<u64>().ok()
}

fn read_trim(path: &str) -> Option<String> {
    let s = fs::read_to_string(path).ok()?;
    let s = s.trim().replace('\n', " ");
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

fn discover_disks(explicit: &[String]) -> Vec<Disk> {
    let live = current_live_disks();
    let mut names: Vec<String> = Vec::new();
    if explicit.is_empty() {
        if let Ok(rd) = fs::read_dir("/sys/block") {
            for ent in rd.flatten() {
                let name = ent.file_name().to_string_lossy().into_owned();
                if candidate_name(&name) {
                    names.push(name);
                }
            }
        }
    } else {
        for raw in explicit {
            let dev = disk_from_path(raw.trim());
            let name = disk_name(&dev).to_string();
            if candidate_name(&name) && is_whole_disk(&dev) {
                names.push(name);
            }
        }
    }
    names.sort();
    names.dedup();

    let mut disks = Vec::new();
    for name in names {
        let dev = format!("/dev/{}", name);
        let base = format!("/sys/block/{}", name);
        let bytes = read_u64(&format!("{}/size", base))
            .map(|sectors| sectors.saturating_mul(512))
            .unwrap_or(0);
        if explicit.is_empty() && bytes == 0 {
            continue;
        }
        let model = read_trim(&format!("{}/device/model", base))
            .or_else(|| read_trim(&format!("{}/device/vendor", base)))
            .unwrap_or_else(|| "—".to_string());
        let is_live = live.contains(&dev) || live.contains(&parent_disk(&dev));
        disks.push(Disk {
            dev,
            bytes,
            model,
            live: is_live,
        });
    }
    disks
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Screen {
    Welcome,
    ChooseDisk,
    Confirm,
    Installing,
    Done,
    Error,
    Missing,
}

fn step_number(screen: Screen) -> usize {
    match screen {
        Screen::Welcome => 1,
        Screen::ChooseDisk => 2,
        Screen::Confirm => 3,
        Screen::Installing => 4,
        Screen::Done => 5,
        Screen::Error | Screen::Missing => 0,
    }
}

fn step_label(screen: Screen) -> &'static str {
    match screen {
        Screen::Welcome => "Приветствие",
        Screen::ChooseDisk => "Выбор диска",
        Screen::Confirm => "Подтверждение",
        Screen::Installing => "Установка",
        Screen::Done => "Готово",
        Screen::Error | Screen::Missing => "Ошибка",
    }
}

fn next_screen(screen: Screen) -> Option<Screen> {
    match screen {
        Screen::Welcome => Some(Screen::ChooseDisk),
        Screen::ChooseDisk => Some(Screen::Confirm),
        Screen::Confirm => Some(Screen::Installing),
        Screen::Installing => Some(Screen::Done),
        Screen::Done | Screen::Error | Screen::Missing => None,
    }
}

fn prev_screen(screen: Screen) -> Option<Screen> {
    match screen {
        Screen::ChooseDisk => Some(Screen::Welcome),
        Screen::Confirm => Some(Screen::ChooseDisk),
        Screen::Error => Some(Screen::ChooseDisk),
        _ => None,
    }
}

fn select_disk(disks: &[Disk], index: usize) -> Result<usize, &'static str> {
    let Some(disk) = disks.get(index) else {
        return Err("Диск не найден.");
    };
    if disk.live {
        return Err("Этот диск защищён: с него загружена live-система.");
    }
    if disk.bytes == 0 {
        return Err("Не удалось определить размер диска.");
    }
    Ok(index)
}

fn stage_for_line(line: &str) -> Option<(u8, &'static str)> {
    let l = line.to_lowercase();
    if l.contains("готово!") || l.contains("kos установлен") {
        return Some((100, "Готово"));
    }
    if l.contains("/persist") || l.contains("kos-persist") || l.contains("kosdata") {
        return Some((86, "Создание /persist..."));
    }
    if l.contains("syslinux") || l.contains("загрузчик") || l.contains("mbr") {
        return Some((74, "Запись загрузчика..."));
    }
    if l.contains("копирование ядра")
        || l.contains("копирование") && l.contains("initramfs")
        || l.contains("initramfs")
        || l.contains("vmlinuz")
    {
        return Some((60, "Копирование ядра и initramfs..."));
    }
    if l.contains("форматирование") || l.contains("mkfs") {
        return Some((46, "Форматирование разделов..."));
    }
    if l.contains("разметка") || l.contains("parted") || l.contains("mkpart") {
        return Some((32, "Разметка диска..."));
    }
    if l.contains("контрольн") || l.contains("sha-256") {
        return Some((24, "Проверка источника..."));
    }
    if l.contains("источник") || l.contains("источника") {
        return Some((20, "Поиск источника установки..."));
    }
    if l.contains("выбран диск") {
        return Some((18, "Подготовка к установке..."));
    }
    None
}

fn stage_from_text(text: &str) -> Option<(u8, &'static str)> {
    let mut best: Option<(u8, &'static str)> = None;
    for line in text.lines() {
        if let Some(s) = stage_for_line(line) {
            if best.map_or(true, |b| s.0 >= b.0) {
                best = Some(s);
            }
        }
    }
    best
}

fn stage_for_percent(pct: u8) -> &'static str {
    match pct {
        0..=8 => "Подготовка...",
        9..=19 => "Поиск источника установки...",
        20..=31 => "Проверка источника...",
        32..=45 => "Разметка диска...",
        46..=59 => "Форматирование разделов...",
        60..=73 => "Копирование ядра и initramfs...",
        74..=85 => "Запись загрузчика...",
        86..=95 => "Создание /persist...",
        96..=99 => "Завершение...",
        _ => "Готово",
    }
}

fn last_lines(text: &str, n: usize) -> Vec<String> {
    let mut lines: Vec<String> = text
        .lines()
        .map(|l| l.trim_end().to_string())
        .filter(|l| !l.is_empty())
        .collect();
    if lines.len() > n {
        lines = lines.split_off(lines.len() - n);
    }
    lines
}

#[derive(Default, Debug)]
struct Args {
    help: bool,
    version: bool,
    list_disks: bool,
    dry_run: bool,
    disks: Vec<String>,
}

fn parse_args<I: Iterator<Item = String>>(iter: I) -> Result<Args, String> {
    let mut args = Args::default();
    let mut rest = iter.peekable();
    while let Some(a) = rest.next() {
        match a.as_str() {
            "-h" | "--help" => args.help = true,
            "-V" | "--version" => args.version = true,
            "--list-disks" => args.list_disks = true,
            "--dry-run" => args.dry_run = true,
            "--disks" => {
                let Some(list) = rest.next() else {
                    return Err("Параметр --disks требует список устройств.".to_string());
                };
                for p in list.split(',') {
                    let p = p.trim();
                    if !p.is_empty() {
                        args.disks.push(p.to_string());
                    }
                }
            }
            "--disk" => {
                let Some(p) = rest.next() else {
                    return Err("Параметр --disk требует устройство.".to_string());
                };
                if p.trim().is_empty() {
                    return Err("Параметр --disk не может быть пустым.".to_string());
                }
                args.disks.push(p);
            }
            "--" => {
                args.disks.extend(rest);
                break;
            }
            other if other.starts_with('/') => args.disks.push(other.to_string()),
            other => return Err(format!("Неизвестный параметр: {}", other)),
        }
    }
    Ok(args)
}

fn usage() -> &'static str {
    "kOS — графический установщик\n\n\
     Использование: kos-installer-gui [ПАРАМЕТРЫ] [ДИСК ...]\n\n\
     Параметры:\n\
       --help, -h          показать эту справку\n\
       --version, -V       показать версию\n\
       --list-disks        вывести найденные диски и выйти\n\
       --dry-run           пройти шаги без запуска установки\n\
       --disk /dev/vdX     ограничить список указанным диском\n\
       --disks /dev/vdA,/dev/vdB  ограничить список дисками\n\n\
     Без параметров открывает окно 760x520. Установка запускает\n\
     /usr/bin/kos-install только после экрана подтверждения.\n\n\
     Управление: мышь, Tab — выбор, Enter — подтвердить, Esc — назад.\n"
}

fn list_disks(disks: &[Disk]) {
    if disks.is_empty() {
        println!("Подходящие диски не найдены.");
        return;
    }
    for d in disks {
        let mark = if d.live { "\tlive — защищён" } else { "" };
        println!("{}\t{}\t{}{}", d.dev, d.size_text(), d.model, mark);
    }
}

fn open_first(paths: &[&str], size: c_int) -> *mut c_void {
    for p in paths {
        if !Path::new(p).is_file() {
            continue;
        }
        let Ok(cpath) = CString::new(*p) else { continue };
        let f = unsafe { TTF_OpenFont(cpath.as_ptr(), size) };
        if !f.is_null() {
            return f;
        }
    }
    ptr::null_mut()
}

struct Fonts {
    h1: *mut c_void,
    h2: *mut c_void,
    body: *mut c_void,
    small: *mut c_void,
    tiny: *mut c_void,
    inited: bool,
}

const FONT_PATHS: [&str; 7] = [
    "/usr/share/fonts/cascadia-code-nerd/CaskaydiaCoveNerdFont-Regular.ttf",
    "/usr/share/fonts/cascadia-code-nerd/CaskaydiaCoveNerdFontMono-Regular.ttf",
    "/usr/share/fonts/cascadia-code-nerd/CaskaydiaCoveNerdFontPropo-Regular.ttf",
    "/usr/share/fonts/kos/kos-pixel.ttf",
    "/usr/share/fonts/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/liberation/LiberationSans-Regular.ttf",
    "/usr/share/fonts/noto/NotoSans-Regular.ttf",
];

impl Fonts {
    fn open() -> Result<Fonts, String> {
        let inited = unsafe { TTF_Init() } == 0;
        if !inited {
            return Err(format!("TTF_Init: {}", sdl_error()));
        }
        let h1 = open_first(&FONT_PATHS, 30);
        let h2 = open_first(&FONT_PATHS, 22);
        let body = open_first(&FONT_PATHS, 17);
        let small = open_first(&FONT_PATHS, 14);
        let tiny = open_first(&FONT_PATHS, 12);
        if h1.is_null() || h2.is_null() || body.is_null() || small.is_null() || tiny.is_null() {
            unsafe {
                for f in [h1, h2, body, small, tiny] {
                    if !f.is_null() {
                        TTF_CloseFont(f);
                    }
                }
                TTF_Quit();
            }
            return Err("Не найден шрифт интерфейса (CaskaydiaCove NF / kos-pixel / DejaVu).".to_string());
        }
        Ok(Fonts {
            h1,
            h2,
            body,
            small,
            tiny,
            inited,
        })
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        unsafe {
            for f in [self.h1, self.h2, self.body, self.small, self.tiny] {
                if !f.is_null() {
                    TTF_CloseFont(f);
                }
            }
            if self.inited {
                TTF_Quit();
            }
        }
    }
}

fn text_size(font: *mut c_void, text: &str) -> (i32, i32) {
    if font.is_null() || text.is_empty() {
        return (0, 0);
    }
    let Ok(ctext) = CString::new(text) else { return (0, 0) };
    let mut w = 0;
    let mut h = 0;
    unsafe {
        TTF_SizeUTF8(font, ctext.as_ptr(), &mut w, &mut h);
    }
    (w, h)
}

fn text_width(font: *mut c_void, text: &str) -> i32 {
    text_size(font, text).0
}

fn fit_text(font: *mut c_void, text: &str, max_w: i32) -> String {
    if max_w <= 0 {
        return String::new();
    }
    if text_width(font, text) <= max_w {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut n = chars.len();
    while n > 0 {
        let mut s: String = chars[..n].iter().collect();
        s.push_str("..");
        if text_width(font, &s) <= max_w {
            return s;
        }
        n -= 1;
    }
    "..".to_string()
}

fn wrap_text(font: *mut c_void, text: &str, max_w: i32) -> Vec<String> {
    if text.is_empty() || max_w <= 0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for para in text.lines() {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{} {}", line, word)
            };
            if text_width(font, &candidate) <= max_w {
                line = candidate;
            } else {
                if !line.is_empty() {
                    out.push(line);
                }
                if text_width(font, word) <= max_w {
                    line = word.to_string();
                } else {
                    let mut part = String::new();
                    for ch in word.chars() {
                        let mut test = part.clone();
                        test.push(ch);
                        if text_width(font, &test) > max_w && !part.is_empty() {
                            out.push(part);
                            part = String::new();
                        }
                        part.push(ch);
                    }
                    line = part;
                }
            }
        }
        out.push(line);
    }
    out
}

fn fill(renderer: *mut c_void, x: i32, y: i32, w: i32, h: i32, c: Rgb, a: u8) {
    if w <= 0 || h <= 0 {
        return;
    }
    let r = SdlRect { x, y, w, h };
    unsafe {
        SDL_SetRenderDrawColor(renderer, c.0, c.1, c.2, a);
        SDL_RenderFillRect(renderer, &r);
    }
}

fn frame(renderer: *mut c_void, x: i32, y: i32, w: i32, h: i32, c: Rgb, a: u8, t: i32) {
    fill(renderer, x, y, w, t, c, a);
    fill(renderer, x, y + h - t, w, t, c, a);
    fill(renderer, x, y, t, h, c, a);
    fill(renderer, x + w - t, y, t, h, c, a);
}

fn draw_text(
    renderer: *mut c_void,
    font: *mut c_void,
    text: &str,
    x: i32,
    y: i32,
    color: Rgb,
    shadow: Option<Rgb>,
) -> i32 {
    if font.is_null() || text.is_empty() {
        return 0;
    }
    let Ok(ctext) = CString::new(text) else { return 0 };
    let col = SdlColor {
        r: color.0,
        g: color.1,
        b: color.2,
        a: 255,
    };
    unsafe {
        if let Some(sh) = shadow {
            let surf = TTF_RenderUTF8_Blended(
                font,
                ctext.as_ptr(),
                SdlColor { r: sh.0, g: sh.1, b: sh.2, a: 255 },
            );
            if !surf.is_null() {
                let tex = SDL_CreateTextureFromSurface(renderer, surf);
                SDL_FreeSurface(surf);
                if !tex.is_null() {
                    let mut w = 0;
                    let mut h = 0;
                    SDL_QueryTexture(tex, ptr::null_mut(), ptr::null_mut(), &mut w, &mut h);
                    let dst = SdlRect { x: x + 2, y: y + 2, w, h };
                    SDL_RenderCopy(renderer, tex, ptr::null(), &dst);
                    SDL_DestroyTexture(tex);
                }
            }
        }
        let surf = TTF_RenderUTF8_Blended(font, ctext.as_ptr(), col);
        if surf.is_null() {
            return 0;
        }
        let tex = SDL_CreateTextureFromSurface(renderer, surf);
        SDL_FreeSurface(surf);
        if tex.is_null() {
            return 0;
        }
        let mut w = 0;
        let mut h = 0;
        SDL_QueryTexture(tex, ptr::null_mut(), ptr::null_mut(), &mut w, &mut h);
        let dst = SdlRect { x, y, w, h };
        SDL_RenderCopy(renderer, tex, ptr::null(), &dst);
        SDL_DestroyTexture(tex);
        w
    }
}

fn draw_text_center(renderer: *mut c_void, font: *mut c_void, text: &str, cx: i32, y: i32, color: Rgb) {
    let w = text_width(font, text);
    draw_text(renderer, font, text, cx - w / 2, y, color, None);
}

fn draw_heading(renderer: *mut c_void, fonts: &Fonts, t: &Theme, title: &str, sub: &str) {
    draw_text(renderer, fonts.h1, title, 40, 86, t.text_bright, Some(t.bg_deep));
    if !sub.is_empty() {
        draw_text(renderer, fonts.small, sub, 40, 126, t.muted, None);
    }
}

fn draw_panel(renderer: *mut c_void, t: &Theme, r: SdlRect, accent: bool) {
    fill(renderer, r.x, r.y, r.w, r.h, t.panel, 255);
    frame(renderer, r.x, r.y, r.w, r.h, if accent { t.accent } else { t.border }, 255, 1);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BtnKind {
    Start,
    Exit,
    Back,
    Next,
    Install,
    Retry,
    Reboot,
    Close,
}

#[derive(Clone, Copy, Debug)]
struct Button {
    rect: SdlRect,
    kind: BtnKind,
    label: &'static str,
    primary: bool,
    danger: bool,
    disabled: bool,
}

fn buttons_for(screen: Screen, has_selection: bool) -> Vec<Button> {
    let b = |x, w, kind, label, primary, danger, disabled| Button {
        rect: SdlRect { x, y: 456, w, h: 40 },
        kind,
        label,
        primary,
        danger,
        disabled,
    };
    match screen {
        Screen::Welcome => vec![
            b(424, 144, BtnKind::Exit, "Выход", false, false, false),
            b(584, 144, BtnKind::Start, "Начать установку", true, false, false),
        ],
        Screen::ChooseDisk => vec![
            b(424, 144, BtnKind::Back, "Назад", false, false, false),
            b(584, 144, BtnKind::Next, "Далее", true, false, !has_selection),
        ],
        Screen::Confirm => vec![
            b(360, 144, BtnKind::Back, "Назад", false, false, false),
            b(520, 208, BtnKind::Install, "Стереть и установить", true, true, false),
        ],
        Screen::Done => vec![
            b(400, 144, BtnKind::Close, "Закрыть", false, false, false),
            b(560, 168, BtnKind::Reboot, "Перезагрузить", true, false, false),
        ],
        Screen::Error => vec![
            b(424, 144, BtnKind::Close, "Закрыть", false, false, false),
            b(584, 144, BtnKind::Retry, "Повторить", true, false, false),
        ],
        Screen::Missing => vec![b(584, 144, BtnKind::Close, "Закрыть", true, false, false)],
        Screen::Installing => Vec::new(),
    }
}

fn draw_button(
    renderer: *mut c_void,
    font: *mut c_void,
    t: &Theme,
    btn: &Button,
    focused: bool,
    hovered: bool,
) {
    let r = btn.rect;
    let (bg, fg, border) = if btn.disabled {
        (t.panel, t.dim, t.border)
    } else if btn.danger {
        (t.urgent, t.bg_deep, if focused || hovered { t.text_bright } else { t.urgent })
    } else if btn.primary {
        (t.accent, t.bg_deep, if focused || hovered { t.text_bright } else { t.accent })
    } else {
        (t.panel_alt, t.text, if focused || hovered { t.accent2 } else { t.border_hi })
    };
    fill(renderer, r.x, r.y, r.w, r.h, bg, 255);
    frame(renderer, r.x, r.y, r.w, r.h, border, 255, if focused { 2 } else { 1 });
    if focused && !btn.disabled {
        frame(renderer, r.x - 3, r.y - 3, r.w + 6, r.h + 6, t.accent2, 110, 1);
    }
    let (tw, th) = text_size(font, btn.label);
    let fitted = fit_text(font, btn.label, r.w - 18);
    let (_, fh) = text_size(font, &fitted);
    draw_text(
        renderer,
        font,
        &fitted,
        r.x + (r.w - tw.min(r.w - 18)) / 2,
        r.y + (r.h - if fitted == btn.label { th } else { fh }) / 2,
        if btn.disabled { t.dim } else { fg },
        None,
    );
}

fn draw_header(renderer: *mut c_void, fonts: &Fonts, t: &Theme, screen: Screen) {
    fill(renderer, 0, 0, WIN_W, 68, t.bg_deep, 255);
    fill(renderer, 32, 20, 4, 26, t.accent, 255);
    draw_text(renderer, fonts.h2, "kOS", 46, 17, t.accent2, None);
    draw_text(renderer, fonts.small, "Установщик системы", 112, 25, t.muted, None);
    let n = step_number(screen);
    let right = if n == 0 {
        "Ошибка".to_string()
    } else {
        format!("Шаг {} из 5 · {}", n, step_label(screen))
    };
    let w = text_width(fonts.small, &right);
    draw_text(renderer, fonts.small, &right, WIN_W - 32 - w, 25, t.text, None);
    let seg_w = (WIN_W - 64 - 4 * 6) / 5;
    for i in 0..5 {
        let x = 32 + i as i32 * (seg_w + 6);
        let c = if n > i + 1 { t.accent2 } else if n == i + 1 { t.accent } else { t.border };
        fill(renderer, x, 60, seg_w, 4, c, 255);
    }
}

fn step_buttons_offset(screen: Screen, disk_count: usize) -> usize {
    if screen == Screen::ChooseDisk {
        disk_count
    } else {
        0
    }
}

fn visible_start(scroll: usize, count: usize) -> usize {
    let visible = DISK_ROWS.min(count);
    if count <= visible {
        0
    } else {
        scroll.min(count - visible)
    }
}

fn disk_row_rect(visible_index: usize) -> SdlRect {
    SdlRect {
        x: 40,
        y: 150 + visible_index as i32 * 52,
        w: 680,
        h: 44,
    }
}

struct App {
    screen: Screen,
    disks: Vec<Disk>,
    selected: Option<usize>,
    focus: usize,
    scroll: usize,
    mouse: (i32, i32),
    dry_run: bool,
    progress: u8,
    stage: String,
    log: Vec<String>,
    job: Option<Receiver<JobEvent>>,
    dry_started: Option<Instant>,
    last_log_poll: Instant,
    error: Option<String>,
    notice: String,
    running: bool,
}

enum JobEvent {
    Line(String),
    Finished(Result<i32, String>),
}

impl App {
    fn new(disks: Vec<Disk>, dry_run: bool, missing: bool) -> App {
        let selected = disks.iter().position(|d| !d.live && d.bytes > 0);
        let screen = if missing { Screen::Missing } else { Screen::Welcome };
        App {
            screen,
            disks,
            selected,
            focus: 0,
            scroll: 0,
            mouse: (-1, -1),
            dry_run,
            progress: 0,
            stage: "Подготовка...".to_string(),
            log: Vec::new(),
            job: None,
            dry_started: None,
            last_log_poll: Instant::now(),
            error: None,
            notice: String::new(),
            running: true,
        }
    }

    fn has_selection(&self) -> bool {
        self.selected
            .and_then(|i| select_disk(&self.disks, i).ok())
            .is_some()
    }

    fn button_count(&self) -> usize {
        buttons_for(self.screen, self.has_selection()).len()
    }

    fn focus_items(&self) -> usize {
        if self.screen == Screen::ChooseDisk {
            self.disks.len() + self.button_count()
        } else {
            self.button_count()
        }
    }

    fn focused_button(&self) -> Option<usize> {
        let off = step_buttons_offset(self.screen, self.disks.len());
        if self.focus >= off {
            let idx = self.focus - off;
            if idx < self.button_count() {
                return Some(idx);
            }
        }
        None
    }

    fn set_focus(&mut self, focus: usize) {
        let total = self.focus_items();
        if total == 0 {
            self.focus = 0;
            return;
        }
        self.focus = focus % total;
        if self.screen == Screen::ChooseDisk && self.focus < self.disks.len() {
            let row = self.focus;
            let visible = DISK_ROWS;
            if row < self.scroll {
                self.scroll = row;
            } else if row >= self.scroll + visible {
                self.scroll = row + 1 - visible;
            }
        }
    }

    fn go(&mut self, screen: Screen) {
        self.screen = screen;
        self.notice.clear();
        self.focus = if screen == Screen::ChooseDisk {
            self.selected.unwrap_or(0)
        } else {
            0
        };
        if self.screen == Screen::ChooseDisk {
            self.ensure_selected_visible();
        }
    }

    fn ensure_selected_visible(&mut self) {
        if let Some(idx) = self.selected {
            if idx < self.scroll {
                self.scroll = idx;
            } else if idx >= self.scroll + DISK_ROWS {
                self.scroll = idx + 1 - DISK_ROWS;
            }
        }
        let start = visible_start(self.scroll, self.disks.len());
        self.scroll = start;
    }

    fn selected_disk(&self) -> Option<&Disk> {
        self.selected.and_then(|i| self.disks.get(i))
    }

    fn pick_disk(&mut self, idx: usize) {
        match select_disk(&self.disks, idx) {
            Ok(_) => {
                self.selected = Some(idx);
                self.focus = idx;
                self.ensure_selected_visible();
                self.notice.clear();
            }
            Err(msg) => {
                self.notice = msg.to_string();
            }
        }
    }

    fn move_disk(&mut self, delta: i32) {
        if self.disks.is_empty() {
            return;
        }
        let n = self.disks.len() as i32;
        let cur = self.selected.unwrap_or(0) as i32;
        for step in 1..=n {
            let idx = (cur + delta * step).rem_euclid(n) as usize;
            if !self.disks[idx].live && self.disks[idx].bytes > 0 {
                self.pick_disk(idx);
                return;
            }
        }
    }

    fn activate_button(&mut self, kind: BtnKind) {
        match kind {
            BtnKind::Start => {
                if let Some(next) = next_screen(self.screen) {
                    self.go(next);
                }
            }
            BtnKind::Exit | BtnKind::Close => self.running = false,
            BtnKind::Back => {
                if let Some(prev) = prev_screen(self.screen) {
                    self.go(prev);
                }
            }
            BtnKind::Next => {
                if self.screen == Screen::ChooseDisk
                    && self.has_selection()
                    && next_screen(self.screen) == Some(Screen::Confirm)
                {
                    self.go(Screen::Confirm);
                }
            }
            BtnKind::Install => {
                if self.screen == Screen::Confirm && self.has_selection() {
                    self.start_install();
                }
            }
            BtnKind::Retry => {
                if self.screen == Screen::Error {
                    self.go(Screen::Confirm);
                }
            }
            BtnKind::Reboot => {
                if self.screen == Screen::Done {
                    self.reboot();
                }
            }
        }
    }

    fn hit(&self, x: i32, y: i32) -> Option<Hit> {
        if self.screen == Screen::ChooseDisk {
            let start = visible_start(self.scroll, self.disks.len());
            let visible = DISK_ROWS.min(self.disks.len().saturating_sub(start));
            for vi in 0..visible {
                let idx = start + vi;
                if disk_row_rect(vi).contains(x, y) {
                    return Some(Hit::Disk(idx));
                }
            }
        }
        let off = step_buttons_offset(self.screen, self.disks.len());
        for (i, b) in buttons_for(self.screen, self.has_selection()).iter().enumerate() {
            if b.rect.contains(x, y) {
                return Some(Hit::Button(off + i, b.kind, b.disabled));
            }
        }
        None
    }

    fn click(&mut self, x: i32, y: i32) {
        match self.hit(x, y) {
            Some(Hit::Disk(idx)) => self.pick_disk(idx),
            Some(Hit::Button(focus, kind, disabled)) => {
                self.focus = focus;
                if !disabled {
                    self.activate_button(kind);
                }
            }
            None => {}
        }
    }

    fn key_tab(&mut self, shift: bool) {
        let total = self.focus_items();
        if total == 0 {
            return;
        }
        let next = if shift {
            (self.focus + total - 1) % total
        } else {
            (self.focus + 1) % total
        };
        self.set_focus(next);
    }

    fn key_enter(&mut self) {
        if self.screen == Screen::ChooseDisk && self.focus < self.disks.len() {
            self.pick_disk(self.focus);
            return;
        }
        let off = step_buttons_offset(self.screen, self.disks.len());
        if self.focus >= off {
            let idx = self.focus - off;
            if let Some(b) = buttons_for(self.screen, self.has_selection()).get(idx) {
                if !b.disabled {
                    let kind = b.kind;
                    self.activate_button(kind);
                }
            }
        }
    }

    fn key_escape(&mut self) {
        match self.screen {
            Screen::Welcome => self.running = false,
            Screen::ChooseDisk => self.go(Screen::Welcome),
            Screen::Confirm => self.go(Screen::ChooseDisk),
            Screen::Error => self.go(Screen::ChooseDisk),
            Screen::Done => self.running = false,
            Screen::Installing | Screen::Missing => {}
        }
    }

    fn start_install(&mut self) {
        let Some(disk) = self.selected_disk().cloned() else {
            return;
        };
        if !self.has_selection() {
            return;
        }
        self.progress = 0;
        self.stage = "Подготовка...".to_string();
        self.log.clear();
        self.error = None;
        self.notice.clear();
        self.last_log_poll = Instant::now();
        self.screen = Screen::Installing;

        if self.dry_run {
            self.dry_started = Some(Instant::now());
            self.job = None;
            return;
        }
        if !Path::new(KOS_INSTALL).is_file() {
            self.screen = Screen::Missing;
            return;
        }

        let mut cmd = Command::new(KOS_INSTALL);
        cmd.arg("--disk")
            .arg(&disk.dev)
            .arg("--yes")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                self.fail_install(format!("Не удалось запустить {}: {}", KOS_INSTALL, e));
                return;
            }
        };
        let (tx, rx) = mpsc::channel();
        if let Some(stdout) = child.stdout.take() {
            let tx = tx.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                    if tx.send(JobEvent::Line(line)).is_err() {
                        break;
                    }
                }
            });
        }
        if let Some(stderr) = child.stderr.take() {
            let tx = tx.clone();
            std::thread::spawn(move || {
                for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                    if tx.send(JobEvent::Line(line)).is_err() {
                        break;
                    }
                }
            });
        }
        std::thread::spawn(move || {
            let result = match child.wait() {
                Ok(status) => Ok(status.code().unwrap_or(-1)),
                Err(e) => Err(e.to_string()),
            };
            let _ = tx.send(JobEvent::Finished(result));
        });
        self.job = Some(rx);
    }

    fn fail_install(&mut self, message: String) {
        self.error = Some(message);
        self.screen = Screen::Error;
    }

    fn apply_stage_line(&mut self, line: &str) {
        if let Some((pct, stage)) = stage_for_line(line) {
            if pct >= self.progress {
                self.progress = pct;
                self.stage = stage.to_string();
            }
        }
    }

    fn push_log(&mut self, line: &str) {
        let line = line.trim_end();
        if line.is_empty() {
            return;
        }
        self.log.push(line.to_string());
        if self.log.len() > 7 {
            let drop = self.log.len() - 7;
            self.log.drain(0..drop);
        }
        self.apply_stage_line(line);
    }

    fn poll_job(&mut self) {
        if self.screen != Screen::Installing {
            return;
        }
        if self.dry_run {
            let elapsed = self
                .dry_started
                .map(|t| t.elapsed().as_secs_f32())
                .unwrap_or(0.0);
            self.progress = ((elapsed / 3.6) * 100.0).min(100.0) as u8;
            self.stage = stage_for_percent(self.progress).to_string();
            if self.progress >= 100 {
                self.progress = 100;
                self.stage = "Готово".to_string();
                self.dry_started = None;
                self.go(Screen::Done);
            }
            return;
        }

        let mut finished: Option<Result<i32, String>> = None;
        let mut lines = Vec::new();
        if let Some(rx) = &self.job {
            loop {
                match rx.try_recv() {
                    Ok(JobEvent::Line(line)) => lines.push(line),
                    Ok(JobEvent::Finished(res)) => {
                        finished = Some(res);
                        break;
                    }
                    Err(TryRecvError::Empty) | Err(TryRecvError::Disconnected) => break,
                }
            }
        }
        for line in lines {
            self.push_log(&line);
        }

        if self.last_log_poll.elapsed() >= Duration::from_millis(250) {
            self.last_log_poll = Instant::now();
            if let Ok(text) = fs::read_to_string(KOS_INSTALL_LOG) {
                if let Some((pct, stage)) = stage_from_text(&text) {
                    if pct >= self.progress {
                        self.progress = pct;
                        self.stage = stage.to_string();
                    }
                }
                let tail = last_lines(&text, 7);
                if !tail.is_empty() && tail != self.log {
                    self.log = tail;
                }
            }
        }

        if let Some(res) = finished {
            self.job = None;
            match res {
                Ok(0) => {
                    self.progress = 100;
                    self.stage = "Готово".to_string();
                    self.go(Screen::Done);
                }
                Ok(code) => {
                    self.fail_install(format!(
                        "kos-install завершился с кодом {}. Проверьте /run/kos/kos-install.log.",
                        code
                    ));
                }
                Err(e) => {
                    self.fail_install(format!("Не удалось дождаться kos-install: {}", e));
                }
            }
        }
    }

    fn reboot(&mut self) {
        if self.dry_run {
            self.notice = "Демонстрационный режим: перезагрузка не выполнена.".to_string();
            return;
        }
        let result = Command::new("/usr/bin/kos")
            .arg("reboot")
            .status()
            .or_else(|_| Command::new("reboot").status());
        match result {
            Ok(status) if status.success() => self.running = false,
            Ok(_) => self.notice = "Не удалось перезагрузить систему. Выполните: kos reboot".to_string(),
            Err(e) => self.notice = format!("Не удалось перезагрузить систему: {}", e),
        }
    }
}

enum Hit {
    Disk(usize),
    Button(usize, BtnKind, bool),
}

fn draw_button_row(
    renderer: *mut c_void,
    fonts: &Fonts,
    t: &Theme,
    app: &App,
) {
    let off = step_buttons_offset(app.screen, app.disks.len());
    for (i, b) in buttons_for(app.screen, app.has_selection()).iter().enumerate() {
        let focused = app.focused_button() == Some(i);
        let hovered = b.rect.contains(app.mouse.0, app.mouse.1);
        draw_button(renderer, fonts.small, t, b, focused, hovered);
        let _ = off;
    }
}

fn draw_welcome(renderer: *mut c_void, fonts: &Fonts, t: &Theme) {
    draw_heading(
        renderer,
        fonts,
        t,
        "Добро пожаловать в kOS",
        "Графический установщик запишет систему, загрузчик и настройки на диск.",
    );
    let cards = [
        ("01", "Установка на диск", "Система, загрузчик и /persist\nна одном выбранном диске."),
        ("02", "Без терминала", "Мышь и клавиатура:\nTab, Enter и Esc."),
        ("03", "Восстановление", "kos-recover вернёт конфиги\nи подскажет, что делать."),
    ];
    for (i, (num, title, body)) in cards.iter().enumerate() {
        let x = 40 + i as i32 * 232;
        let r = SdlRect { x, y: 188, w: 216, h: 132 };
        draw_panel(renderer, t, r, false);
        draw_text(renderer, fonts.tiny, num, x + 16, 202, t.accent, None);
        draw_text(renderer, fonts.h2, title, x + 16, 222, t.text_bright, None);
        for (li, line) in body.lines().enumerate() {
            draw_text(renderer, fonts.small, line, x + 16, 258 + li as i32 * 21, t.muted, None);
        }
    }
    let r = SdlRect { x: 40, y: 350, w: 680, h: 58 };
    fill(renderer, r.x, r.y, r.w, r.h, t.panel_alt, 255);
    frame(renderer, r.x, r.y, r.w, r.h, t.border_hi, 255, 1);
    fill(renderer, r.x, r.y, 4, r.h, t.urgent, 255);
    draw_text(renderer, fonts.body, "Внимание:", r.x + 18, r.y + 8, t.urgent, None);
    draw_text(
        renderer,
        fonts.small,
        "все данные на выбранном диске будут безвозвратно стёрты.",
        r.x + 98,
        r.y + 12,
        t.text,
        None,
    );
    draw_text(
        renderer,
        fonts.small,
        "Проверьте, что важные файлы сохранены на другом носителе.",
        r.x + 18,
        r.y + 31,
        t.muted,
        None,
    );
}

fn draw_choose_disk(renderer: *mut c_void, fonts: &Fonts, t: &Theme, app: &App) {
    draw_heading(
        renderer,
        fonts,
        t,
        "Выберите диск для установки",
        "Будет создан загрузочный раздел KOSBOOT и раздел настроек KOSDATA.",
    );
    if app.disks.is_empty() {
        let r = SdlRect { x: 40, y: 170, w: 680, h: 180 };
        draw_panel(renderer, t, r, false);
        draw_text(renderer, fonts.h2, "Подходящие диски не найдены", 64, 196, t.text_bright, None);
        for (i, line) in wrap_text(
            fonts.body,
            "Подключите диск и перезапустите установщик. Проверьте, что диск виден в /sys/block и не используется live-системой.",
            620,
        )
        .iter()
        .enumerate()
        {
            draw_text(renderer, fonts.body, line, 64, 238 + i as i32 * 25, t.muted, None);
        }
    } else {
        let start = visible_start(app.scroll, app.disks.len());
        let visible = DISK_ROWS.min(app.disks.len().saturating_sub(start));
        for vi in 0..visible {
            let idx = start + vi;
            let d = &app.disks[idx];
            let r = disk_row_rect(vi);
            let selected = app.selected == Some(idx);
            let focused = app.focus == idx;
            fill(renderer, r.x, r.y, r.w, r.h, if selected { t.panel_alt } else { t.panel }, 255);
            frame(
                renderer,
                r.x,
                r.y,
                r.w,
                r.h,
                if d.live { t.border } else if focused || selected { t.accent } else { t.border },
                255,
                if focused { 2 } else { 1 },
            );
            if selected {
                fill(renderer, r.x, r.y, 4, r.h, if d.live { t.dim } else { t.accent }, 255);
            }
            let num = format!("{}", vi + 1);
            draw_text(
                renderer,
                fonts.tiny,
                &num,
                r.x + 14,
                r.y + 14,
                if d.live { t.dim } else { t.accent },
                None,
            );
            draw_text(
                renderer,
                fonts.body,
                &d.dev,
                r.x + 38,
                r.y + 11,
                if d.live { t.muted } else { t.text_bright },
                None,
            );
            draw_text(renderer, fonts.small, &d.size_text(), r.x + 192, r.y + 14, t.accent2, None);
            let model = fit_text(fonts.small, &d.model, 230);
            draw_text(renderer, fonts.small, &model, r.x + 300, r.y + 14, t.muted, None);
            if d.live {
                let badge = SdlRect { x: r.x + r.w - 156, y: r.y + 10, w: 142, h: 24 };
                fill(renderer, badge.x, badge.y, badge.w, badge.h, t.panel, 255);
                frame(renderer, badge.x, badge.y, badge.w, badge.h, t.urgent, 200, 1);
                draw_text_center(renderer, fonts.tiny, "live — защищён", badge.x + badge.w / 2, badge.y + 5, t.urgent);
            } else if selected {
                draw_text_center(renderer, fonts.tiny, "выбран", r.x + r.w - 52, r.y + 15, t.accent);
            }
        }
        if app.disks.len() > DISK_ROWS {
            let first = start + 1;
            let last = start + visible;
            draw_text(
                renderer,
                fonts.tiny,
                &format!("Показаны диски {}–{} из {}", first, last, app.disks.len()),
                40,
                414,
                t.muted,
                None,
            );
        }
        if !app.notice.is_empty() {
            draw_text(renderer, fonts.small, &fit_text(fonts.small, &app.notice, 680), 40, 424, t.urgent, None);
        }
    }
}

fn draw_confirm(renderer: *mut c_void, fonts: &Fonts, t: &Theme, app: &App) {
    let disk_text = app
        .selected_disk()
        .map(|d| format!("{} ({})", d.dev, d.size_text()))
        .unwrap_or_else(|| "не выбран".to_string());
    draw_heading(
        renderer,
        fonts,
        t,
        "Подтвердите установку",
        "Это последний шаг перед изменением диска.",
    );
    let warn = SdlRect { x: 40, y: 152, w: 680, h: 144 };
    fill(renderer, warn.x, warn.y, warn.w, warn.h, t.panel_alt, 255);
    frame(renderer, warn.x, warn.y, warn.w, warn.h, t.urgent, 255, 1);
    fill(renderer, warn.x, warn.y, 6, warn.h, t.urgent, 255);
    draw_text(renderer, fonts.h2, "Все данные на диске будут стёрты", warn.x + 24, warn.y + 18, t.urgent, None);
    draw_text(renderer, fonts.body, &format!("Целевой диск: {}", disk_text), warn.x + 24, warn.y + 56, t.text_bright, None);
    let lines = wrap_text(
        fonts.small,
        "Разметка удалит существующие разделы и файлы. Восстановить их после установки будет нельзя.",
        630,
    );
    for (i, line) in lines.iter().enumerate() {
        draw_text(renderer, fonts.small, line, warn.x + 24, warn.y + 86 + i as i32 * 21, t.muted, None);
    }
    let plan = SdlRect { x: 40, y: 312, w: 680, h: 104 };
    draw_panel(renderer, t, plan, false);
    draw_text(renderer, fonts.small, "План установки", plan.x + 18, plan.y + 12, t.accent2, None);
    draw_text(
        renderer,
        fonts.small,
        "KOSBOOT (FAT32) — загрузчик, ядро и initramfs",
        plan.x + 18,
        plan.y + 40,
        t.text,
        None,
    );
    draw_text(
        renderer,
        fonts.small,
        "KOSDATA (FAT32) — настройки и /persist",
        plan.x + 18,
        plan.y + 62,
        t.text,
        None,
    );
    draw_text(
        renderer,
        fonts.tiny,
        "Для продолжения нажмите «Стереть и установить».",
        plan.x + 18,
        plan.y + 84,
        t.muted,
        None,
    );
    if !app.notice.is_empty() {
        draw_text(renderer, fonts.small, &fit_text(fonts.small, &app.notice, 680), 40, 426, t.urgent, None);
    }
}

fn draw_progress(renderer: *mut c_void, fonts: &Fonts, t: &Theme, app: &App) {
    let disk = app.selected_disk().map(|d| d.dev.as_str()).unwrap_or("");
    draw_heading(
        renderer,
        fonts,
        t,
        "Установка kOS",
        &format!("Целевой диск: {}. Не выключайте компьютер до завершения.", disk),
    );
    draw_text(renderer, fonts.body, &app.stage, 40, 160, t.accent2, None);
    let pct_text = format!("{}%", app.progress);
    let pw = text_width(fonts.small, &pct_text);
    draw_text(renderer, fonts.small, &pct_text, WIN_W - 40 - pw, 162, t.text, None);
    let bar = SdlRect { x: 40, y: 194, w: 680, h: 28 };
    fill(renderer, bar.x, bar.y, bar.w, bar.h, t.panel, 255);
    frame(renderer, bar.x, bar.y, bar.w, bar.h, t.border_hi, 255, 1);
    let inner = bar.w - 6;
    let fill_w = (inner as f32 * app.progress as f32 / 100.0).round() as i32;
    if fill_w > 0 {
        fill(renderer, bar.x + 3, bar.y + 3, fill_w, bar.h - 6, t.accent, 255);
        fill(renderer, bar.x + 3, bar.y + 3, fill_w, 3, t.accent2, 200);
    }
    let lp = SdlRect { x: 40, y: 244, w: 680, h: 174 };
    draw_panel(renderer, t, lp, false);
    draw_text(renderer, fonts.small, "Последние сообщения", lp.x + 16, lp.y + 12, t.accent2, None);
    if app.log.is_empty() {
        draw_text(renderer, fonts.tiny, "Ожидание вывода kos-install...", lp.x + 16, lp.y + 44, t.muted, None);
    } else {
        let start = app.log.len().saturating_sub(5);
        for (i, line) in app.log[start..].iter().enumerate() {
            let fitted = fit_text(fonts.tiny, line, lp.w - 32);
            draw_text(renderer, fonts.tiny, &fitted, lp.x + 16, lp.y + 42 + i as i32 * 23, t.muted, None);
        }
    }
    let dots = ((Instant::now().elapsed().as_millis() / 350) % 4) as usize;
    let waiting = format!("Идёт установка{}", ".".repeat(dots));
    draw_text(renderer, fonts.small, &waiting, 40, 430, t.dim, None);
}

fn draw_done(renderer: *mut c_void, fonts: &Fonts, t: &Theme, app: &App) {
    let disk = app.selected_disk().map(|d| d.dev.as_str()).unwrap_or("");
    draw_heading(
        renderer,
        fonts,
        t,
        "Готово!",
        "Установка kOS успешно завершена.",
    );
    let card = SdlRect { x: 40, y: 166, w: 680, h: 208 };
    fill(renderer, card.x, card.y, card.w, card.h, t.panel, 255);
    frame(renderer, card.x, card.y, card.w, card.h, t.accent, 255, 1);
    fill(renderer, card.x, card.y, 6, card.h, t.accent, 255);
    draw_text(renderer, fonts.h2, &format!("kOS установлен на {}", disk), card.x + 24, card.y + 22, t.text_bright, None);
    let lines = if app.dry_run {
        vec![
            "Демонстрационный режим: disk не изменялся, установка не запускалась.".to_string(),
            "В реальном запуске здесь будет записан загрузчик и создан /persist.".to_string(),
        ]
    } else {
        vec![
            "Загрузчик записан, настройки сохранены в /persist.".to_string(),
            "Извлеките установочный носитель и перезагрузите компьютер.".to_string(),
        ]
    };
    for (i, line) in lines.iter().enumerate() {
        draw_text(
            renderer,
            fonts.body,
            &fit_text(fonts.body, line, 620),
            card.x + 24,
            card.y + 72 + i as i32 * 30,
            if app.dry_run { t.urgent } else { t.text },
            None,
        );
    }
    draw_text(
        renderer,
        fonts.small,
        "Лог установки: /persist/logs/install.log",
        card.x + 24,
        card.y + 154,
        t.muted,
        None,
    );
    draw_text(
        renderer,
        fonts.small,
        "Если система не загрузится, запустите kos-recover с live-носителя.",
        card.x + 24,
        card.y + 178,
        t.muted,
        None,
    );
    if !app.notice.is_empty() {
        draw_text(renderer, fonts.small, &fit_text(fonts.small, &app.notice, 680), 40, 426, t.urgent, None);
    }
}

fn draw_error(renderer: *mut c_void, fonts: &Fonts, t: &Theme, app: &App) {
    draw_heading(
        renderer,
        fonts,
        t,
        "Установка не завершена",
        "Диск мог остаться частично изменённым. Не загружайтесь с него до проверки.",
    );
    let card = SdlRect { x: 40, y: 162, w: 680, h: 250 };
    fill(renderer, card.x, card.y, card.w, card.h, t.panel_alt, 255);
    frame(renderer, card.x, card.y, card.w, card.h, t.urgent, 255, 1);
    fill(renderer, card.x, card.y, 6, card.h, t.urgent, 255);
    let msg = app
        .error
        .clone()
        .unwrap_or_else(|| "Неизвестная ошибка установки.".to_string());
    for (i, line) in wrap_text(fonts.body, &msg, 620).iter().take(2).enumerate() {
        draw_text(renderer, fonts.body, line, card.x + 24, card.y + 20 + i as i32 * 26, t.urgent, None);
    }
    draw_text(renderer, fonts.small, "Последние строки лога:", card.x + 24, card.y + 84, t.accent2, None);
    if app.log.is_empty() {
        draw_text(renderer, fonts.small, "Лог пуст. Проверьте /run/kos/kos-install.log.", card.x + 24, card.y + 112, t.muted, None);
    } else {
        let start = app.log.len().saturating_sub(5);
        for (i, line) in app.log[start..].iter().enumerate() {
            let fitted = fit_text(fonts.small, line, 620);
            draw_text(renderer, fonts.small, &fitted, card.x + 24, card.y + 112 + i as i32 * 23, t.muted, None);
        }
    }
    draw_text(
        renderer,
        fonts.tiny,
        "Подробности: /run/kos/kos-install.log. Восстановление: kos-recover.",
        40,
        424,
        t.muted,
        None,
    );
}

fn draw_missing(renderer: *mut c_void, fonts: &Fonts, t: &Theme) {
    draw_heading(
        renderer,
        fonts,
        t,
        "Установщик не найден",
        "Графический установщик запускается только из live-образа kOS.",
    );
    let card = SdlRect { x: 40, y: 172, w: 680, h: 196 };
    fill(renderer, card.x, card.y, card.w, card.h, t.panel_alt, 255);
    frame(renderer, card.x, card.y, card.w, card.h, t.urgent, 255, 1);
    draw_text(renderer, fonts.h2, "Не найден /usr/bin/kos-install", card.x + 24, card.y + 24, t.urgent, None);
    let msg = "Файл установщика отсутствует или систему не загрузили с установочного носителя. Загрузитесь с ISO kOS и запустите «Установка kOS» снова. Если ошибка повторяется, проверьте целостность /usr/share/kos через kos-recover.";
    for (i, line) in wrap_text(fonts.body, msg, 620).iter().enumerate() {
        draw_text(renderer, fonts.body, line, card.x + 24, card.y + 68 + i as i32 * 26, t.text, None);
    }
}

fn draw_ui(renderer: *mut c_void, fonts: &Fonts, t: &Theme, app: &App) {
    unsafe {
        SDL_SetRenderDrawColor(renderer, t.bg.0, t.bg.1, t.bg.2, 255);
        SDL_RenderClear(renderer);
    }
    fill(renderer, 0, 68, WIN_W, WIN_H - 68, t.bg, 255);
    draw_header(renderer, fonts, t, app.screen);
    match app.screen {
        Screen::Welcome => draw_welcome(renderer, fonts, t),
        Screen::ChooseDisk => draw_choose_disk(renderer, fonts, t, app),
        Screen::Confirm => draw_confirm(renderer, fonts, t, app),
        Screen::Installing => draw_progress(renderer, fonts, t, app),
        Screen::Done => draw_done(renderer, fonts, t, app),
        Screen::Error => draw_error(renderer, fonts, t, app),
        Screen::Missing => draw_missing(renderer, fonts, t),
    }
    if app.screen != Screen::Installing {
        draw_button_row(renderer, fonts, t, app);
    }
    draw_text(
        renderer,
        fonts.tiny,
        "Tab — выбор   Enter — подтвердить   Esc — назад",
        40,
        501,
        t.dim,
        None,
    );
}

struct SdlGuard;
impl Drop for SdlGuard {
    fn drop(&mut self) {
        unsafe { SDL_Quit() };
    }
}

struct WindowGuard(*mut c_void);
impl Drop for WindowGuard {
    fn drop(&mut self) {
        unsafe { SDL_DestroyWindow(self.0) };
    }
}

struct RendererGuard(*mut c_void);
impl Drop for RendererGuard {
    fn drop(&mut self) {
        unsafe { SDL_DestroyRenderer(self.0) };
    }
}

fn run_gui(disks: Vec<Disk>, dry_run: bool) -> Result<(), String> {
    unsafe {
        if SDL_InitSubSystem(SDL_INIT_VIDEO | SDL_INIT_EVENTS) != 0 {
            return Err(format!("SDL_Init: {}", sdl_error()));
        }
    }
    let _sdl = SdlGuard;
    let fonts = Fonts::open()?;
    let theme = load_theme();
    let missing = !dry_run && !Path::new(KOS_INSTALL).is_file();
    let mut app = App::new(disks, dry_run, missing);

    let title = CString::new("Установка kOS").map_err(|_| "неверный заголовок окна".to_string())?;
    let window = unsafe {
        SDL_CreateWindow(
            title.as_ptr(),
            SDL_WINDOWPOS_CENTERED,
            SDL_WINDOWPOS_CENTERED,
            WIN_W,
            WIN_H,
            SDL_WINDOW_SHOWN,
        )
    };
    if window.is_null() {
        return Err(format!("окно не создано: {}", sdl_error()));
    }
    let _window = WindowGuard(window);
    let mut renderer = unsafe { SDL_CreateRenderer(window, -1, SDL_RENDERER_SOFTWARE) };
    if renderer.is_null() {
        renderer = unsafe { SDL_CreateRenderer(window, -1, 0) };
    }
    if renderer.is_null() {
        return Err(format!("рендерер не создан: {}", sdl_error()));
    }
    let _renderer = RendererGuard(renderer);
    unsafe {
        SDL_SetRenderDrawBlendMode(renderer, SDL_BLENDMODE_BLEND);
    }

    let mut dirty = true;
    let mut last_tick = Instant::now();
    while app.running {
        let mut ev = EventBuf([0; 64]);
        unsafe {
            while SDL_PollEvent(ev.0.as_mut_ptr() as *mut c_void) != 0 {
                let et = buf_u32(&ev.0, 0);
                match et {
                    SDL_QUIT => {
                        if app.screen != Screen::Installing {
                            app.running = false;
                        }
                    }
                    SDL_WINDOWEVENT => {
                        let we = ev.0[12];
                        if we == SDL_WINDOWEVENT_CLOSE {
                            if app.screen != Screen::Installing {
                                app.running = false;
                            }
                        } else if we == SDL_WINDOWEVENT_EXPOSED {
                            dirty = true;
                        }
                    }
                    SDL_MOUSEMOTION => {
                        let mx = buf_i32(&ev.0, 20);
                        let my = buf_i32(&ev.0, 24);
                        if app.mouse != (mx, my) {
                            app.mouse = (mx, my);
                            dirty = true;
                        }
                    }
                    SDL_MOUSEBUTTONDOWN => {
                        let button = ev.0[16];
                        let mx = buf_i32(&ev.0, 20);
                        let my = buf_i32(&ev.0, 24);
                        if button == 1 {
                            app.mouse = (mx, my);
                            app.click(mx, my);
                            dirty = true;
                        }
                    }
                    SDL_MOUSEWHEEL => {
                        let dy = buf_i32(&ev.0, 20);
                        if app.screen == Screen::ChooseDisk && dy != 0 {
                            if dy > 0 {
                                app.move_disk(-1);
                            } else {
                                app.move_disk(1);
                            }
                            dirty = true;
                        }
                    }
                    SDL_KEYDOWN => {
                        let sym = buf_i32(&ev.0, 20);
                        let repeat = ev.0[13] != 0;
                        let shift = (buf_u32(&ev.0, 24) & 0x0003) != 0;
                        if repeat && !matches!(sym, SDLK_UP | SDLK_DOWN) {
                            continue;
                        }
                        match sym {
                            SDLK_ESCAPE => {
                                app.key_escape();
                                dirty = true;
                            }
                            SDLK_TAB => {
                                app.key_tab(shift);
                                dirty = true;
                            }
                            SDLK_RETURN | SDLK_SPACE => {
                                app.key_enter();
                                dirty = true;
                            }
                            SDLK_UP => {
                                if app.screen == Screen::ChooseDisk {
                                    app.move_disk(-1);
                                    dirty = true;
                                }
                            }
                            SDLK_DOWN => {
                                if app.screen == Screen::ChooseDisk {
                                    app.move_disk(1);
                                    dirty = true;
                                }
                            }
                            SDLK_LEFT => {
                                if app.screen != Screen::ChooseDisk && app.button_count() > 0 {
                                    app.key_tab(true);
                                    dirty = true;
                                }
                            }
                            SDLK_RIGHT => {
                                if app.screen != Screen::ChooseDisk && app.button_count() > 0 {
                                    app.key_tab(false);
                                    dirty = true;
                                }
                            }
                            SDLK_1..=SDLK_5 => {
                                if app.screen == Screen::ChooseDisk {
                                    let start = visible_start(app.scroll, app.disks.len());
                                    let idx = start + (sym - SDLK_1) as usize;
                                    if idx < app.disks.len() {
                                        app.pick_disk(idx);
                                        dirty = true;
                                    }
                                }
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
        }
        app.poll_job();
        if app.screen == Screen::Installing && !app.dry_run {
            dirty = true;
        }
        if dirty || last_tick.elapsed() >= Duration::from_millis(100) {
            draw_ui(renderer, &fonts, &theme, &app);
            unsafe { SDL_RenderPresent(renderer) };
            dirty = false;
            last_tick = Instant::now();
        }
        unsafe { SDL_Delay(16) };
    }
    Ok(())
}

fn main() {
    let args = match parse_args(env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("kos-installer-gui: {}", e);
            eprintln!("{}", usage());
            std::process::exit(2);
        }
    };
    if args.help {
        print!("{}", usage());
        return;
    }
    if args.version {
        println!("kos-installer-gui {}", VERSION);
        return;
    }
    let disks = discover_disks(&args.disks);
    if args.list_disks {
        list_disks(&disks);
        return;
    }
    if let Err(e) = run_gui(disks, args.dry_run) {
        eprintln!("kos-installer-gui: {}", e);
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disk(dev: &str, bytes: u64, live: bool) -> Disk {
        Disk {
            dev: dev.to_string(),
            bytes,
            model: "test".to_string(),
            live,
        }
    }

    #[test]
    fn accepts_whole_disk_names_and_rejects_partitions() {
        for name in ["sda", "vda", "hdb", "xvda", "nvme0n1", "mmcblk0"] {
            assert!(candidate_name(name), "{}", name);
        }
        for name in ["loop0", "ram0", "zram0", "sr0", "sda1", "vda2", "nvme0n1p1", "mmcblk0p1", "dm-0"] {
            assert!(!candidate_name(name), "{}", name);
        }
    }

    #[test]
    fn parent_disk_handles_linux_device_families() {
        assert_eq!(parent_disk("/dev/sda1"), "/dev/sda");
        assert_eq!(parent_disk("/dev/vdb12"), "/dev/vdb");
        assert_eq!(parent_disk("/dev/nvme0n1p2"), "/dev/nvme0n1");
        assert_eq!(parent_disk("/dev/mmcblk0p1"), "/dev/mmcblk0");
        assert_eq!(parent_disk("/dev/vda"), "/dev/vda");
        assert_eq!(parent_disk("/dev/sda"), "/dev/sda");
        assert_eq!(parent_disk("overlay"), "overlay");
        assert!(is_whole_disk("/dev/vda"));
        assert!(!is_whole_disk("/dev/vda1"));
    }

    #[test]
    fn human_size_is_readable() {
        assert_eq!(human_size(1_000), "1 КБ");
        assert_eq!(human_size(2_600_000), "3 МБ");
        assert_eq!(human_size(20_000_000_000), "20.0 ГБ");
    }

    #[test]
    fn live_disk_detection_skips_persist_and_protects_root_disk() {
        let mounts = "/dev/vda2 / ext4 rw 0 0\n\
                      /dev/vda3 /persist ext4 rw 0 0\n\
                      /dev/sdb1 /media/usb vfat rw 0 0\n\
                      tmpfs /run tmpfs rw 0 0\n";
        let live = live_disks_from(mounts, "root=/dev/vda2 quiet", None);
        assert!(live.contains("/dev/vda"));
        assert!(live.contains("/dev/sdb"));
        assert!(!live.contains("/dev/vda3"));
        assert!(!live.contains("/dev/sdb1"));
    }

    #[test]
    fn live_disk_hint_and_source_are_protected() {
        let live = live_disks_from("", "console=tty0 kos.source=/dev/sr0", Some("/dev/nvme0n1"));
        assert!(live.contains("/dev/nvme0n1"));
        assert!(!live.contains("/dev/sr0"));
    }

    #[test]
    fn select_disk_rejects_live_and_invalid() {
        let disks = vec![disk("/dev/vda", 20_000_000_000, true), disk("/dev/sdb", 8_000_000_000, false)];
        assert_eq!(select_disk(&disks, 1), Ok(1));
        assert!(select_disk(&disks, 0).is_err());
        assert!(select_disk(&disks, 9).is_err());
    }

    #[test]
    fn steps_form_a_safe_linear_flow() {
        assert_eq!(next_screen(Screen::Welcome), Some(Screen::ChooseDisk));
        assert_eq!(next_screen(Screen::ChooseDisk), Some(Screen::Confirm));
        assert_eq!(next_screen(Screen::Confirm), Some(Screen::Installing));
        assert_eq!(next_screen(Screen::Installing), Some(Screen::Done));
        assert_eq!(next_screen(Screen::Done), None);
        assert_eq!(prev_screen(Screen::Confirm), Some(Screen::ChooseDisk));
        assert_eq!(prev_screen(Screen::Installing), None);
        assert_eq!(prev_screen(Screen::Done), None);
        assert_eq!(step_number(Screen::Welcome), 1);
        assert_eq!(step_number(Screen::Done), 5);
        assert_eq!(step_number(Screen::Error), 0);
    }

    #[test]
    fn install_button_is_only_offered_on_confirmation() {
        let screens = [Screen::Welcome, Screen::ChooseDisk, Screen::Confirm, Screen::Installing, Screen::Done, Screen::Error, Screen::Missing];
        for s in screens {
            let has_install = buttons_for(s, true).iter().any(|b| b.kind == BtnKind::Install);
            assert_eq!(has_install, s == Screen::Confirm, "{:?}", s);
            let has_back = buttons_for(s, true).iter().any(|b| b.kind == BtnKind::Back);
            assert_eq!(has_back, matches!(s, Screen::ChooseDisk | Screen::Confirm), "{:?}", s);
        }
    }

    #[test]
    fn next_button_is_disabled_without_a_disk() {
        let buttons = buttons_for(Screen::ChooseDisk, false);
        let next = buttons.iter().find(|b| b.kind == BtnKind::Next).unwrap();
        assert!(next.disabled);
        let enabled = buttons_for(Screen::ChooseDisk, true);
        let next = enabled.iter().find(|b| b.kind == BtnKind::Next).unwrap();
        assert!(!next.disabled);
    }

    #[test]
    fn theme_env_overrides_conf_palette() {
        let mut t = Theme::default();
        apply_theme_text(&mut t, "mode=auto\nday_bg=#010203\nday_accent=#a0b0c0\nday_text=#112233\n");
        assert_eq!(t.bg, (1, 2, 3));
        assert_eq!(t.accent, (0xa0, 0xb0, 0xc0));
        assert_eq!(t.text, (0x11, 0x22, 0x33));
        apply_theme_text(&mut t, "KOS_BG=\"#0a0b0c\"\nKOS_ACCENT='#ddeeff'\n");
        assert_eq!(t.bg, (10, 11, 12));
        assert_eq!(t.accent, (0xdd, 0xee, 0xff));
    }

    #[test]
    fn stage_parser_recognizes_installer_progress() {
        let text = "kOS install: now\n\
                    Источник: ядро /boot/vmlinuz, initramfs /boot/initrd.gz\n\
                    Разметка /dev/vda: p1=1024MB, p2=...\n\
                    Форматирование /dev/vda1 (KOSBOOT)...\n\
                    Копирование ядра и initramfs...\n\
                    Установка syslinux (BIOS)...\n\
                    Раздел /persist.\n\
                    Готово! kOS установлен на /dev/vda.\n";
        let (pct, stage) = stage_from_text(text).unwrap();
        assert_eq!(pct, 100);
        assert_eq!(stage, "Готово");
        assert_eq!(stage_for_line("Форматирование /dev/vda1").unwrap().0, 46);
        assert_eq!(stage_for_line("Копирование ядра и initramfs...").unwrap().0, 60);
        assert_eq!(stage_for_line("Установка syslinux (BIOS)...").unwrap().0, 74);
        assert_eq!(stage_for_line("Раздел /persist.").unwrap().0, 86);
        assert!(stage_from_text("обычная строка").is_none());
    }

    #[test]
    fn percent_stage_names_cover_every_value() {
        for pct in 0..=100u8 {
            assert!(!stage_for_percent(pct).is_empty());
        }
        assert_eq!(stage_for_percent(100), "Готово");
    }

    #[test]
    fn last_lines_keeps_tail_and_skips_empty() {
        let lines = last_lines("one\n\ntwo\nthree\nfour\n", 2);
        assert_eq!(lines, vec!["three".to_string(), "four".to_string()]);
        assert!(last_lines("", 4).is_empty());
    }

    #[test]
    fn arg_parser_supports_flags_and_explicit_disks() {
        let args = parse_args(
            ["--dry-run", "--list-disks", "--disk", "/dev/vda", "/dev/sdb"]
                .into_iter()
                .map(String::from),
        )
        .unwrap();
        assert!(args.dry_run && args.list_disks);
        assert_eq!(args.disks, vec!["/dev/vda".to_string(), "/dev/sdb".to_string()]);
        let args = parse_args(["--disks", "/dev/vda,/dev/vdb"].into_iter().map(String::from)).unwrap();
        assert_eq!(args.disks, vec!["/dev/vda".to_string(), "/dev/vdb".to_string()]);
        assert!(parse_args(["--wat"].into_iter().map(String::from)).is_err());
    }

    #[test]
    fn focused_button_offset_accounts_for_disk_rows() {
        assert_eq!(step_buttons_offset(Screen::ChooseDisk, 3), 3);
        assert_eq!(step_buttons_offset(Screen::Confirm, 3), 0);
        assert_eq!(visible_start(0, 12), 0);
        assert_eq!(visible_start(11, 12), 7);
        assert_eq!(visible_start(1, 3), 0);
    }
}
