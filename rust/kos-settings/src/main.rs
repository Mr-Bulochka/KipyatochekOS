// ==============================================================================
// kOS Settings — пиксельные настройки (Rust + SDL2, musl)
// ==============================================================================
// Окно SDL2 (app_id=kos-settings-pixel, 760x520, без рамки) в цветах темы из
// /run/kos/theme.env (дневная палитра по умолчанию, как у kos-desktop),
// шрифт kOS Pixel 20/40px, цветные пиксельные иконки 24/32px.
//
// Слева меню разделов: «Тема», «Ярлыки», «Система», «Пасхалки», «Выход».
//   Тема     — режим и фаза дня/ночи, кнопки Авто/День/Ночь/Выкл
//              (/usr/bin/kos-daynight mode ...), палитра обновляется сразу.
//   Ярлыки   — видимые приложения из /usr/share/kos/apps (Hidden, Requires),
//              переключатели [Таскбар] и [Стол] (/usr/bin/kos-shortcuts toggle),
//              сброс к набору по умолчанию (/usr/bin/kos-shortcuts reset).
//   Система  — хост, ядро, память, uptime, диск /persist, версия kOS.
//   Пасхалки — «Косынка» (/usr/bin/kos-solitaire-toggle) и Doom
//              (/usr/bin/kos-doom-set on|off), подсказка про секретный раздел.
//   Выход    — закрыть окно.
//
// Мышь: наведение и клик, колесо — прокрутка списка ярлыков.
// Клавиатура: Esc/q — выход, стрелки — разделы, 1..4 — раздел, 5 — выход.
// ==============================================================================

use std::collections::{HashMap, HashSet};
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::ptr;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant, SystemTime};

const WIN_W: i32 = 760;
const WIN_H: i32 = 520;

const ICONS_DIR: &str = "/usr/share/kos/icons";
const FONT_PIXEL: &str = "/usr/share/fonts/kos/kos-pixel.ttf";
const THEME_ENV: &str = "/run/kos/theme.env";
const DAYNIGHT: &str = "/usr/bin/kos-daynight";
const SHORTCUTS: &str = "/usr/bin/kos-shortcuts";
const SOLITAIRE_TOGGLE: &str = "/usr/bin/kos-solitaire-toggle";
const DOOM_SET: &str = "/usr/bin/kos-doom-set";
const DOOM_ENABLED: &str = "/usr/bin/kos-doom-enabled";

const WATCH_SHORTCUTS: [&str; 7] = [
    "/usr/share/kos/apps",
    "/persist/kos-shortcuts.conf",
    "/run/kos/kos-shortcuts.conf",
    "/run/kos/solitaire",
    "/persist/solitaire",
    "/run/kos/doom",
    "/persist/doom",
];
const WATCH_EGGS: [&str; 4] = [
    "/run/kos/solitaire",
    "/persist/solitaire",
    "/run/kos/doom",
    "/persist/doom",
];

// --- константы SDL2 -----------------------------------------------------------
const SDL_INIT_VIDEO: u32 = 0x20;
const SDL_INIT_EVENTS: u32 = 0x4000;
const SDL_WINDOW_SHOWN: u32 = 0x4;
const SDL_WINDOW_BORDERLESS: u32 = 0x10;
const SDL_WINDOWPOS_UNDEFINED: c_int = 0x1fff0000;
const SDL_RENDERER_SOFTWARE: u32 = 0x1;
const SDL_BLENDMODE_BLEND: c_int = 1;

const SDL_QUIT: u32 = 0x100;
const SDL_WINDOWEVENT: u32 = 0x200;
const SDL_KEYDOWN: u32 = 0x300;
const SDL_MOUSEMOTION: u32 = 0x400;
const SDL_MOUSEBUTTONDOWN: u32 = 0x401;
const SDL_MOUSEWHEEL: u32 = 0x403;

const SDL_WINDOWEVENT_EXPOSED: u8 = 3;
const SDL_WINDOWEVENT_RESIZED: u8 = 5;
const SDL_WINDOWEVENT_SIZE_CHANGED: u8 = 6;
const SDL_WINDOWEVENT_CLOSE: u8 = 14;

const SDLK_ESCAPE: i32 = 27;
const SDLK_1: i32 = 49;
const SDLK_4: i32 = 52;
const SDLK_5: i32 = 53;
const SDLK_Q_UPPER: i32 = 81;
const SDLK_Q_LOWER: i32 = 113;
const SDLK_RIGHT: i32 = 0x4000_004F;
const SDLK_LEFT: i32 = 0x4000_0050;
const SDLK_DOWN: i32 = 0x4000_0051;
const SDLK_UP: i32 = 0x4000_0052;
const SDLK_CYR_YO_UPPER: i32 = 0x0419; // Й
const SDLK_CYR_YO_LOWER: i32 = 0x0439; // й

const IMG_INIT_PNG: c_int = 0x2;

// --- структуры SDL2 -----------------------------------------------------------
#[repr(C)]
#[derive(Clone, Copy)]
struct SdlRect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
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
    fn SDL_SetHint(name: *const c_char, value: *const c_char) -> c_int;
    fn SDL_CreateWindow(
        title: *const c_char,
        x: c_int,
        y: c_int,
        w: c_int,
        h: c_int,
        flags: u32,
    ) -> *mut c_void;
    fn SDL_DestroyWindow(window: *mut c_void);
    fn SDL_GetWindowSize(window: *mut c_void, w: *mut c_int, h: *mut c_int);
    fn SDL_CreateRenderer(window: *mut c_void, index: c_int, flags: u32) -> *mut c_void;
    fn SDL_DestroyRenderer(renderer: *mut c_void);
    fn SDL_SetRenderDrawColor(renderer: *mut c_void, r: u8, g: u8, b: u8, a: u8) -> c_int;
    fn SDL_SetRenderDrawBlendMode(renderer: *mut c_void, blend: c_int) -> c_int;
    fn SDL_RenderClear(renderer: *mut c_void) -> c_int;
    fn SDL_RenderFillRect(renderer: *mut c_void, rect: *const SdlRect) -> c_int;
    fn SDL_RenderSetClipRect(renderer: *mut c_void, rect: *const SdlRect) -> c_int;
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

    fn IMG_Init(flags: c_int) -> c_int;
    fn IMG_Quit();
    fn IMG_Load(file: *const c_char) -> *mut c_void;

    fn statvfs(path: *const c_char, buf: *mut c_void) -> c_int;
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

// --- тема ---------------------------------------------------------------------
type Rgb = (u8, u8, u8);

#[derive(Clone)]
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
    mode: String,
    phase: String,
    hour: String,
    min: String,
    night: i32,
}

impl Default for Theme {
    fn default() -> Theme {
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
            mode: "auto".to_string(),
            phase: "day".to_string(),
            hour: "12".to_string(),
            min: "00".to_string(),
            night: 0,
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

fn parse_night_value(v: &str) -> i32 {
    let v = unquote(v);
    match v.to_ascii_lowercase().as_str() {
        "true" | "yes" | "on" => 1000,
        "false" | "no" | "off" => 0,
        _ => v.parse::<i32>().unwrap_or(0).clamp(0, 1000),
    }
}

fn parse_theme(text: &str) -> Theme {
    let mut t = Theme::default();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let v = v.trim();
            match k.trim() {
                "KOS_BG" => if let Some(c) = parse_hex(v) { t.bg = c },
                "KOS_BG_DEEP" => if let Some(c) = parse_hex(v) { t.bg_deep = c },
                "KOS_PANEL" => if let Some(c) = parse_hex(v) { t.panel = c },
                "KOS_PANEL_ALT" => if let Some(c) = parse_hex(v) { t.panel_alt = c },
                "KOS_BORDER" => if let Some(c) = parse_hex(v) { t.border = c },
                "KOS_BORDER_HI" => if let Some(c) = parse_hex(v) { t.border_hi = c },
                "KOS_ACCENT" => if let Some(c) = parse_hex(v) { t.accent = c },
                "KOS_ACCENT2" => if let Some(c) = parse_hex(v) { t.accent2 = c },
                "KOS_TEXT" => if let Some(c) = parse_hex(v) { t.text = c },
                "KOS_TEXT_BRIGHT" => if let Some(c) = parse_hex(v) { t.text_bright = c },
                "KOS_MUTED" => if let Some(c) = parse_hex(v) { t.muted = c },
                "KOS_DIM" => if let Some(c) = parse_hex(v) { t.dim = c },
                "KOS_URGENT" => if let Some(c) = parse_hex(v) { t.urgent = c },
                "KOS_MODE" => t.mode = unquote(v).to_string(),
                "KOS_PHASE" => t.phase = unquote(v).to_string(),
                "KOS_HOUR" => t.hour = unquote(v).to_string(),
                "KOS_MIN" => t.min = unquote(v).to_string(),
                "KOS_NIGHT" => t.night = parse_night_value(v),
                _ => {}
            }
        }
    }
    t
}

fn load_theme() -> Theme {
    match fs::read_to_string(THEME_ENV) {
        Ok(text) => parse_theme(&text),
        Err(_) => Theme::default(),
    }
}

fn mode_ru(m: &str) -> &'static str {
    match m {
        "auto" => "авто",
        "day" => "день",
        "night" => "ночь",
        "off" => "выкл",
        _ => "авто",
    }
}

fn phase_ru(p: &str) -> &'static str {
    match p {
        "morning" => "утро",
        "day" => "день",
        "evening" => "вечер",
        "night" => "ночь",
        _ => "день",
    }
}

fn time_text(t: &Theme) -> String {
    match (t.hour.parse::<u32>(), t.min.parse::<u32>()) {
        (Ok(h), Ok(m)) => format!("{:02}:{:02}", h, m),
        _ => format!("{}:{}", t.hour, t.min),
    }
}

fn night_percent(night: i32) -> i32 {
    ((night.clamp(0, 1000) + 5) / 10).clamp(0, 100)
}

fn rgb_hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2)
}

// --- шрифты и иконки ----------------------------------------------------------
struct Fonts {
    f20: *mut c_void,
    f40: *mut c_void,
    inited: bool,
}

fn open_first(paths: &[&str], size: c_int) -> *mut c_void {
    for p in paths {
        let cpath = match CString::new(*p) {
            Ok(c) => c,
            Err(_) => continue,
        };
        let f = unsafe { TTF_OpenFont(cpath.as_ptr(), size) };
        if !f.is_null() {
            return f;
        }
    }
    ptr::null_mut()
}

impl Fonts {
    fn open() -> Fonts {
        let mut f20 = ptr::null_mut();
        let mut f40 = ptr::null_mut();
        let inited = unsafe { TTF_Init() } == 0;
        if inited {
            let pixel = [FONT_PIXEL];
            let fallback = [
                "/usr/share/fonts/cascadia-code-nerd/CaskaydiaCoveNerdFont-Regular.ttf",
                "/usr/share/fonts/dejavu/DejaVuSans.ttf",
            ];
            f20 = open_first(&pixel, 20);
            if f20.is_null() {
                f20 = open_first(&fallback, 16);
            }
            f40 = open_first(&pixel, 40);
            if f40.is_null() {
                f40 = open_first(&fallback, 28);
            }
        }
        Fonts { f20, f40, inited }
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        unsafe {
            if !self.f20.is_null() {
                TTF_CloseFont(self.f20);
            }
            if !self.f40.is_null() {
                TTF_CloseFont(self.f40);
            }
            if self.inited {
                TTF_Quit();
            }
        }
    }
}

fn sanitize_icon(name: &str) -> &str {
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        "app"
    } else {
        name
    }
}

struct Icons {
    textures: HashMap<String, *mut c_void>,
    failed: HashSet<String>,
}

impl Icons {
    fn new() -> Icons {
        Icons {
            textures: HashMap::new(),
            failed: HashSet::new(),
        }
    }

    fn draw_path(&mut self, renderer: *mut c_void, path: &str, x: i32, y: i32, size: i32) -> bool {
        if let Some(&tex) = self.textures.get(path) {
            let dst = SdlRect { x, y, w: size, h: size };
            unsafe {
                SDL_RenderCopy(renderer, tex, ptr::null(), &dst);
            }
            return true;
        }
        if self.failed.contains(path) {
            return false;
        }
        let cpath = match CString::new(path) {
            Ok(c) => c,
            Err(_) => return false,
        };
        unsafe {
            let surf = IMG_Load(cpath.as_ptr());
            if surf.is_null() {
                self.failed.insert(path.to_string());
                return false;
            }
            let tex = SDL_CreateTextureFromSurface(renderer, surf);
            SDL_FreeSurface(surf);
            if tex.is_null() {
                self.failed.insert(path.to_string());
                return false;
            }
            let dst = SdlRect { x, y, w: size, h: size };
            SDL_RenderCopy(renderer, tex, ptr::null(), &dst);
            self.textures.insert(path.to_string(), tex);
        }
        true
    }

    fn draw(&mut self, renderer: *mut c_void, size: i32, name: &str, x: i32, y: i32) {
        let path = format!("{}/{}/{}.png", ICONS_DIR, size, sanitize_icon(name));
        if !self.draw_path(renderer, &path, x, y, size) {
            let fb = format!("{}/{}/app.png", ICONS_DIR, size);
            self.draw_path(renderer, &fb, x, y, size);
        }
    }
}

impl Drop for Icons {
    fn drop(&mut self) {
        for (_, tex) in self.textures.drain() {
            if !tex.is_null() {
                unsafe {
                    SDL_DestroyTexture(tex);
                }
            }
        }
    }
}

// --- приложения и состояние ---------------------------------------------------
#[derive(Clone)]
struct AppEntry {
    id: String,
    name: String,
    icon: String,
    taskbar: bool,
    desktop: bool,
}

#[derive(Clone, Copy)]
struct EggsState {
    solitaire: bool,
    doom: bool,
}

struct SysInfo {
    host: String,
    kernel: String,
    mem: String,
    uptime: String,
    disk: String,
    version: String,
}

fn read_trim(path: &str) -> String {
    fs::read_to_string(path)
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn clean_text(s: &str) -> String {
    s.replace('\n', " ").replace('\r', " ").trim().to_string()
}

fn run_tool(program: &str, args: &[&str]) -> Result<String, String> {
    match Command::new(program).args(args).output() {
        Ok(out) => {
            if out.status.success() {
                Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
            } else {
                let err = clean_text(&String::from_utf8_lossy(&out.stderr));
                if err.is_empty() {
                    Err(format!("код выхода {}", out.status.code().unwrap_or(-1)))
                } else {
                    Err(err)
                }
            }
        }
        Err(_) => Err(format!("не удалось запустить {}", program)),
    }
}

fn run_tool_timeout(program: &str, args: &[&str], timeout: Duration) -> Result<String, String> {
    let program_owned = program.to_string();
    let args_owned: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let arg_refs: Vec<&str> = args_owned.iter().map(String::as_str).collect();
        let _ = tx.send(run_tool(&program_owned, &arg_refs));
    });
    match rx.recv_timeout(timeout) {
        Ok(res) => res,
        Err(mpsc::RecvTimeoutError::Timeout) => Err(format!("{} не ответил вовремя", program)),
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            Err(format!("{} завершился аварийно", program))
        }
    }
}

fn tool_succeeds(program: &str, timeout: Duration) -> bool {
    let program_owned = program.to_string();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let ok = Command::new(&program_owned)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        let _ = tx.send(ok);
    });
    rx.recv_timeout(timeout).unwrap_or(false)
}

fn parse_shortcuts_list(text: &str) -> Vec<AppEntry> {
    let mut apps = Vec::new();
    for line in text.lines() {
        let mut right = line.rsplitn(4, '|');
        let (Some(desktop), Some(taskbar), Some(icon), Some(id_name)) =
            (right.next(), right.next(), right.next(), right.next())
        else {
            continue;
        };
        let Some((id, name)) = id_name.split_once('|') else {
            continue;
        };
        let id = id.trim();
        if id.is_empty() {
            continue;
        }
        let name = name.trim();
        let icon = icon.trim();
        apps.push(AppEntry {
            id: id.to_string(),
            name: if name.is_empty() { id.to_string() } else { name.to_string() },
            icon: if icon.is_empty() { "app".to_string() } else { icon.to_string() },
            taskbar: taskbar.trim() == "1",
            desktop: desktop.trim() == "1",
        });
    }
    apps
}

fn load_shortcuts() -> Vec<AppEntry> {
    match run_tool_timeout(SHORTCUTS, &["list"], Duration::from_secs(5)) {
        Ok(text) => parse_shortcuts_list(&text),
        Err(_) => Vec::new(),
    }
}

fn solitaire_on() -> bool {
    if Path::new("/run/kos/solitaire").exists() {
        read_trim("/run/kos/solitaire") == "on"
    } else {
        read_trim("/persist/solitaire") == "on"
    }
}

fn doom_on() -> bool {
    tool_succeeds(DOOM_ENABLED, Duration::from_secs(3))
}

fn load_eggs() -> EggsState {
    EggsState {
        solitaire: solitaire_on(),
        doom: doom_on(),
    }
}

fn read_host() -> String {
    let h = read_trim("/proc/sys/kernel/hostname");
    if !h.is_empty() {
        return h;
    }
    let e = read_trim("/etc/hostname");
    if e.is_empty() {
        "kOS".to_string()
    } else {
        e
    }
}

fn read_kernel() -> String {
    let k = read_trim("/proc/sys/kernel/osrelease");
    if k.is_empty() {
        "неизвестно".to_string()
    } else {
        k
    }
}

fn parse_meminfo(text: &str) -> String {
    let mut total_kb: u64 = 0;
    let mut avail_kb: u64 = 0;
    let mut free_kb: u64 = 0;
    let mut buffers_kb: u64 = 0;
    let mut cached_kb: u64 = 0;
    for line in text.lines() {
        let mut it = line.split_whitespace();
        let key = it.next().unwrap_or("");
        let val: u64 = it.next().and_then(|v| v.parse().ok()).unwrap_or(0);
        match key {
            "MemTotal:" => total_kb = val,
            "MemAvailable:" => avail_kb = val,
            "MemFree:" => free_kb = val,
            "Buffers:" => buffers_kb = val,
            "Cached:" => cached_kb = val,
            _ => {}
        }
    }
    if total_kb == 0 {
        return "нет данных".to_string();
    }
    if avail_kb == 0 {
        avail_kb = free_kb.saturating_add(buffers_kb).saturating_add(cached_kb);
    }
    let used_kb = total_kb.saturating_sub(avail_kb);
    format!("{} из {} МиБ", used_kb / 1024, total_kb / 1024)
}

fn read_mem() -> String {
    match fs::read_to_string("/proc/meminfo") {
        Ok(text) => parse_meminfo(&text),
        Err(_) => "нет данных".to_string(),
    }
}

fn format_uptime(secs: u64) -> String {
    let d = secs / 86400;
    let h = (secs % 86400) / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if d > 0 {
        format!("{} д {} ч {} мин", d, h, m)
    } else if h > 0 {
        format!("{} ч {} мин", h, m)
    } else if m > 0 {
        format!("{} мин {} с", m, s)
    } else {
        format!("{} с", s)
    }
}

fn read_uptime() -> String {
    let text = read_trim("/proc/uptime");
    let secs = text
        .split_whitespace()
        .next()
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(0.0)
        .max(0.0) as u64;
    format_uptime(secs)
}

fn persist_mounted() -> bool {
    let text = match fs::read_to_string("/proc/mounts") {
        Ok(t) => t,
        Err(_) => return false,
    };
    for line in text.lines() {
        let mut it = line.split_whitespace();
        let _dev = it.next();
        if let Some(mp) = it.next() {
            if mp == "/persist" {
                return true;
            }
        }
    }
    false
}

fn disk_usage(path: &str) -> Option<(u64, u64)> {
    let cpath = CString::new(path).ok()?;
    // С запасом под struct statvfs musl (112 байт); нужны только первые 5 полей.
    let mut raw = [0u64; 32];
    let rc = unsafe { statvfs(cpath.as_ptr(), raw.as_mut_ptr() as *mut c_void) };
    if rc != 0 {
        return None;
    }
    let bsize = raw[0];
    let frsize = raw[1];
    let blocks = raw[2];
    let bavail = raw[4];
    let unit = if frsize > 0 { frsize } else { bsize };
    if unit == 0 || blocks == 0 {
        return None;
    }
    let total = blocks.saturating_mul(unit);
    let free = bavail.saturating_mul(unit);
    Some((total.saturating_sub(free), total))
}

fn format_bytes(bytes: u64) -> String {
    const KIB: u64 = 1024;
    const MIB: u64 = 1024 * 1024;
    const GIB: u64 = 1024 * 1024 * 1024;
    if bytes >= GIB {
        format!("{:.1} ГиБ", bytes as f64 / GIB as f64)
    } else if bytes >= MIB {
        format!("{} МиБ", bytes / MIB)
    } else {
        format!("{} КиБ", bytes / KIB)
    }
}

fn read_disk() -> String {
    if !persist_mounted() {
        return "не смонтирован".to_string();
    }
    match disk_usage("/persist") {
        Some((used, total)) if total > 0 => {
            format!("{} из {}", format_bytes(used), format_bytes(total))
        }
        _ => "нет данных".to_string(),
    }
}

fn load_sysinfo() -> SysInfo {
    SysInfo {
        host: read_host(),
        kernel: read_kernel(),
        mem: read_mem(),
        uptime: read_uptime(),
        disk: read_disk(),
        version: format!("kOS {}", kos_version()),
    }
}

fn mtime_of(path: &str) -> Option<SystemTime> {
    fs::metadata(path).ok().and_then(|m| m.modified().ok())
}

fn mtime_many(paths: &[&str]) -> Vec<Option<SystemTime>> {
    paths.iter().map(|p| mtime_of(p)).collect()
}

// --- разделы, меню и раскладка ------------------------------------------------
const MENU: [(&str, &str); 5] = [
    ("Тема", "settings"),
    ("Ярлыки", "files"),
    ("Система", "monitor"),
    ("Пасхалки", "cup"),
    ("Выход", "power"),
];

const MODES: [(&str, &str); 4] = [
    ("auto", "Авто"),
    ("day", "День"),
    ("night", "Ночь"),
    ("off", "Выкл"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Theme = 0,
    Shortcuts = 1,
    System = 2,
    Eggs = 3,
}

impl Section {
    fn from_index(i: usize) -> Section {
        match i {
            0 => Section::Theme,
            1 => Section::Shortcuts,
            2 => Section::System,
            _ => Section::Eggs,
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Hot {
    None,
    Menu(usize),
    Mode(usize),
    Shortcut(usize, usize),
    ResetShortcuts,
    CloseApp,
    Egg(usize),
}

const SIDEBAR_W: i32 = 188;
const CONTENT_X: i32 = SIDEBAR_W + 18;
const CONTENT_R_MARGIN: i32 = 14;
const TITLE_Y: i32 = 6;
const HEADER_SEP_Y: i32 = 58;
const BODY_TOP: i32 = 68;
const FOOTER_H: i32 = 36;

struct Layout {
    sw: i32,
    sh: i32,
    menu: [SdlRect; 5],
    mode_btns: [SdlRect; 4],
    reset_btn: SdlRect,
    close_btn: SdlRect,
    egg_cards: [SdlRect; 2],
    egg_switches: [SdlRect; 2],
    list_top: i32,
    list_bottom: i32,
    row_h: i32,
    row_gap: i32,
}

fn content_w(l: &Layout) -> i32 {
    l.sw - CONTENT_R_MARGIN - CONTENT_X
}

fn compute_layout(sw: i32, sh: i32) -> Layout {
    let cw = sw - CONTENT_R_MARGIN - CONTENT_X;
    let mut menu = [SdlRect { x: 0, y: 0, w: 0, h: 0 }; 5];
    for (i, item) in menu.iter_mut().enumerate() {
        *item = SdlRect {
            x: 10,
            y: 16 + i as i32 * (52 + 8),
            w: SIDEBAR_W - 20,
            h: 52,
        };
    }
    let mode_w = (cw - 3 * 12) / 4;
    let mut mode_btns = [SdlRect { x: 0, y: 0, w: 0, h: 0 }; 4];
    for (i, b) in mode_btns.iter_mut().enumerate() {
        *b = SdlRect {
            x: CONTENT_X + i as i32 * (mode_w + 12),
            y: 170,
            w: mode_w,
            h: 46,
        };
    }
    let reset_btn = SdlRect {
        x: CONTENT_X,
        y: sh - 80,
        w: 220,
        h: 34,
    };
    let close_btn = SdlRect {
        x: CONTENT_X,
        y: 344,
        w: 180,
        h: 40,
    };
    let egg_cards = [
        SdlRect { x: CONTENT_X, y: BODY_TOP, w: cw, h: 64 },
        SdlRect { x: CONTENT_X, y: BODY_TOP + 74, w: cw, h: 64 },
    ];
    let egg_switches = [
        SdlRect { x: CONTENT_X + cw - 14 - 96, y: BODY_TOP + 16, w: 96, h: 32 },
        SdlRect { x: CONTENT_X + cw - 14 - 96, y: BODY_TOP + 74 + 16, w: 96, h: 32 },
    ];
    Layout {
        sw,
        sh,
        menu,
        mode_btns,
        reset_btn,
        close_btn,
        egg_cards,
        egg_switches,
        list_top: BODY_TOP + 24,
        list_bottom: reset_btn.y - 8,
        row_h: 31,
        row_gap: 3,
    }
}

fn in_rect(r: SdlRect, x: i32, y: i32) -> bool {
    x >= r.x && y >= r.y && x < r.x + r.w && y < r.y + r.h
}

fn row_rect(l: &Layout, idx: usize, scroll: i32) -> SdlRect {
    SdlRect {
        x: CONTENT_X,
        y: l.list_top + idx as i32 * (l.row_h + l.row_gap) - scroll,
        w: content_w(l),
        h: l.row_h,
    }
}

fn row_tb_rect(row: SdlRect) -> SdlRect {
    SdlRect {
        x: row.x + row.w - 6 - 72 - 8 - 96,
        y: row.y + 3,
        w: 96,
        h: 24,
    }
}

fn row_dt_rect(row: SdlRect) -> SdlRect {
    SdlRect {
        x: row.x + row.w - 6 - 72,
        y: row.y + 3,
        w: 72,
        h: 24,
    }
}

fn max_scroll(l: &Layout, count: usize) -> i32 {
    if count == 0 {
        return 0;
    }
    let n = count as i32;
    let total = n * l.row_h + (n - 1) * l.row_gap;
    let view = (l.list_bottom - l.list_top).max(0);
    (total - view).max(0)
}

fn hit_test(l: &Layout, st: &State, mx: i32, my: i32) -> Hot {
    for (i, item) in l.menu.iter().enumerate() {
        if in_rect(*item, mx, my) {
            return Hot::Menu(i);
        }
    }
    match st.section {
        Section::Theme => {
            for (i, b) in l.mode_btns.iter().enumerate() {
                if in_rect(*b, mx, my) {
                    return Hot::Mode(i);
                }
            }
        }
        Section::Shortcuts => {
            if in_rect(l.reset_btn, mx, my) {
                return Hot::ResetShortcuts;
            }
            if mx >= CONTENT_X && mx < l.sw - CONTENT_R_MARGIN && my >= l.list_top && my < l.list_bottom {
                for (i, _) in st.apps.iter().enumerate() {
                    let row = row_rect(l, i, st.scroll);
                    if my < row.y || my >= row.y + row.h {
                        continue;
                    }
                    if in_rect(row_tb_rect(row), mx, my) {
                        return Hot::Shortcut(i, 0);
                    }
                    if in_rect(row_dt_rect(row), mx, my) {
                        return Hot::Shortcut(i, 1);
                    }
                }
            }
        }
        Section::System => {
            if in_rect(l.close_btn, mx, my) {
                return Hot::CloseApp;
            }
        }
        Section::Eggs => {
            for (i, sw) in l.egg_switches.iter().enumerate() {
                if in_rect(*sw, mx, my) {
                    return Hot::Egg(i);
                }
            }
            for (i, card) in l.egg_cards.iter().enumerate() {
                if in_rect(*card, mx, my) {
                    return Hot::Egg(i);
                }
            }
        }
    }
    Hot::None
}

// --- состояние приложения -----------------------------------------------------
struct State {
    section: Section,
    theme: Theme,
    apps: Vec<AppEntry>,
    eggs: EggsState,
    info: SysInfo,
    scroll: i32,
    hot: Hot,
    notice: String,
    notice_ok: bool,
    last_theme_mtime: Option<SystemTime>,
    last_shortcuts_mtimes: Vec<Option<SystemTime>>,
    last_eggs_mtimes: Vec<Option<SystemTime>>,
    last_theme_check: Instant,
    last_info_check: Instant,
    mode_rx: Option<Receiver<Result<String, String>>>,
    mode_label: &'static str,
    mode_started: Instant,
}

impl State {
    fn new() -> State {
        State {
            section: Section::Theme,
            theme: load_theme(),
            apps: load_shortcuts(),
            eggs: load_eggs(),
            info: load_sysinfo(),
            scroll: 0,
            hot: Hot::None,
            notice: String::new(),
            notice_ok: true,
            last_theme_mtime: mtime_of(THEME_ENV),
            last_shortcuts_mtimes: mtime_many(&WATCH_SHORTCUTS),
            last_eggs_mtimes: mtime_many(&WATCH_EGGS),
            last_theme_check: Instant::now(),
            last_info_check: Instant::now(),
            mode_rx: None,
            mode_label: "",
            mode_started: Instant::now(),
        }
    }

    fn clamp_scroll(&mut self, l: &Layout) {
        let ms = max_scroll(l, self.apps.len());
        self.scroll = self.scroll.clamp(0, ms);
    }

    fn goto(&mut self, sec: Section, l: &Layout) {
        if self.section != sec {
            self.notice.clear();
            self.notice_ok = true;
            self.scroll = 0;
        }
        self.section = sec;
        self.hot = Hot::None;
        match sec {
            Section::Theme => {
                self.theme = load_theme();
                self.last_theme_mtime = mtime_of(THEME_ENV);
            }
            Section::Shortcuts => {
                self.apps = load_shortcuts();
                self.last_shortcuts_mtimes = mtime_many(&WATCH_SHORTCUTS);
                self.clamp_scroll(l);
            }
            Section::System => {
                self.info = load_sysinfo();
                self.last_info_check = Instant::now();
            }
            Section::Eggs => {
                self.eggs = load_eggs();
                self.last_eggs_mtimes = mtime_many(&WATCH_EGGS);
            }
        }
    }

    fn step_section(&mut self, delta: i32, l: &Layout) {
        let idx = (self.section.index() as i32 + delta).rem_euclid(4) as usize;
        self.goto(Section::from_index(idx), l);
    }

    fn start_mode(&mut self, idx: usize) {
        if self.mode_rx.is_some() {
            return;
        }
        let (mode, label) = MODES[idx];
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let res = run_tool(DAYNIGHT, &["mode", mode]);
            let _ = tx.send(res);
        });
        self.mode_rx = Some(rx);
        self.mode_label = label;
        self.mode_started = Instant::now();
        self.notice = "Применяется...".to_string();
        self.notice_ok = true;
    }

    fn poll_mode(&mut self) -> bool {
        let outcome = match &self.mode_rx {
            Some(rx) => match rx.try_recv() {
                Ok(res) => Some(Some(res)),
                Err(TryRecvError::Empty) => {
                    if self.mode_started.elapsed() > Duration::from_secs(15) {
                        Some(None)
                    } else {
                        None
                    }
                }
                Err(TryRecvError::Disconnected) => Some(None),
            },
            None => None,
        };
        let outcome = match outcome {
            Some(o) => o,
            None => return false,
        };
        self.mode_rx = None;
        let (text, ok) = match outcome {
            Some(Ok(_)) => (
                format!("Режим переключён: {}", self.mode_label.to_lowercase()),
                true,
            ),
            Some(Err(e)) => (format!("Ошибка: {}", e), false),
            None => ("Ошибка: kos-daynight не ответил".to_string(), false),
        };
        if self.section == Section::Theme {
            self.notice = text;
            self.notice_ok = ok;
        }
        self.theme = load_theme();
        self.last_theme_mtime = mtime_of(THEME_ENV);
        true
    }

    fn toggle_shortcut(&mut self, idx: usize, which: usize, l: &Layout) {
        let app = match self.apps.get(idx) {
            Some(a) => a.clone(),
            None => return,
        };
        let where_arg = if which == 0 { "taskbar" } else { "desktop" };
        let where_ru = if which == 0 { "таскбар" } else { "стол" };
        let was = if which == 0 { app.taskbar } else { app.desktop };
        let item = format!("app:{}", app.id);
        match run_tool_timeout(
            SHORTCUTS,
            &["toggle", where_arg, &item],
            Duration::from_secs(8),
        ) {
            Ok(_) => {
                self.notice = if was {
                    format!("Откреплено ({}): {}", where_ru, app.name)
                } else {
                    format!("Закреплено ({}): {}", where_ru, app.name)
                };
                self.notice_ok = true;
            }
            Err(e) => {
                self.notice = format!("Ошибка: {}", e);
                self.notice_ok = false;
            }
        }
        self.apps = load_shortcuts();
        self.last_shortcuts_mtimes = mtime_many(&WATCH_SHORTCUTS);
        self.clamp_scroll(l);
    }

    fn reset_shortcuts(&mut self, l: &Layout) {
        match run_tool_timeout(SHORTCUTS, &["reset"], Duration::from_secs(8)) {
            Ok(out) => {
                self.notice = if out.is_empty() {
                    "Ярлыки сброшены к набору по умолчанию".to_string()
                } else {
                    out
                };
                self.notice_ok = true;
            }
            Err(e) => {
                self.notice = format!("Ошибка: {}", e);
                self.notice_ok = false;
            }
        }
        self.apps = load_shortcuts();
        self.last_shortcuts_mtimes = mtime_many(&WATCH_SHORTCUTS);
        self.scroll = 0;
        self.clamp_scroll(l);
    }

    fn toggle_egg(&mut self, idx: usize, l: &Layout) {
        if idx == 0 {
            match run_tool_timeout(SOLITAIRE_TOGGLE, &[], Duration::from_secs(8)) {
                Ok(out) => {
                    self.notice = if out.is_empty() {
                        "Косынка переключена".to_string()
                    } else {
                        out
                    };
                    self.notice_ok = true;
                }
                Err(e) => {
                    self.notice = format!("Ошибка: {}", e);
                    self.notice_ok = false;
                }
            }
        } else {
            let target = if doom_on() { "off" } else { "on" };
            match run_tool_timeout(DOOM_SET, &[target], Duration::from_secs(8)) {
                Ok(_) => {
                    self.notice = if target == "on" {
                        "Doom: включён".to_string()
                    } else {
                        "Doom: выключен".to_string()
                    };
                    self.notice_ok = true;
                }
                Err(e) => {
                    self.notice = format!("Ошибка: {}", e);
                    self.notice_ok = false;
                }
            }
        }
        self.eggs = load_eggs();
        self.last_eggs_mtimes = mtime_many(&WATCH_EGGS);
        self.apps = load_shortcuts();
        self.last_shortcuts_mtimes = mtime_many(&WATCH_SHORTCUTS);
        self.clamp_scroll(l);
    }

    fn poll(&mut self, l: &Layout) -> bool {
        let mut dirty = self.poll_mode();
        if self.last_theme_check.elapsed() >= Duration::from_millis(500) {
            self.last_theme_check = Instant::now();
            let m = mtime_of(THEME_ENV);
            if m != self.last_theme_mtime {
                self.last_theme_mtime = m;
                self.theme = load_theme();
                dirty = true;
            }
            match self.section {
                Section::Shortcuts => {
                    let ms = mtime_many(&WATCH_SHORTCUTS);
                    if ms != self.last_shortcuts_mtimes {
                        self.last_shortcuts_mtimes = ms;
                        self.apps = load_shortcuts();
                        self.clamp_scroll(l);
                        dirty = true;
                    }
                }
                Section::Eggs => {
                    let ms = mtime_many(&WATCH_EGGS);
                    if ms != self.last_eggs_mtimes {
                        self.last_eggs_mtimes = ms;
                        let e = load_eggs();
                        if e.solitaire != self.eggs.solitaire || e.doom != self.eggs.doom {
                            self.eggs = e;
                            dirty = true;
                        }
                    }
                }
                _ => {}
            }
        }
        if self.section == Section::System
            && self.last_info_check.elapsed() >= Duration::from_millis(2000)
        {
            self.last_info_check = Instant::now();
            self.info = load_sysinfo();
            dirty = true;
        }
        dirty
    }
}

// --- рисование ----------------------------------------------------------------
fn set_color(renderer: *mut c_void, c: Rgb, a: u8) {
    unsafe {
        SDL_SetRenderDrawColor(renderer, c.0, c.1, c.2, a);
    }
}

fn fill(renderer: *mut c_void, x: i32, y: i32, w: i32, h: i32, c: Rgb, a: u8) {
    if w <= 0 || h <= 0 {
        return;
    }
    set_color(renderer, c, a);
    let r = SdlRect { x, y, w, h };
    unsafe {
        SDL_RenderFillRect(renderer, &r);
    }
}

fn frame(renderer: *mut c_void, x: i32, y: i32, w: i32, h: i32, c: Rgb, a: u8, t: i32) {
    fill(renderer, x, y, w, t, c, a);
    fill(renderer, x, y + h - t, w, t, c, a);
    fill(renderer, x, y, t, h, c, a);
    fill(renderer, x + w - t, y, t, h, c, a);
}

fn text_size(font: *mut c_void, text: &str) -> (i32, i32) {
    if font.is_null() || text.is_empty() {
        return (0, 0);
    }
    let ctext = match CString::new(text) {
        Ok(c) => c,
        Err(_) => return (0, 0),
    };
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

fn truncate_to_width(font: *mut c_void, text: &str, max_w: i32) -> String {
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
    let ctext = match CString::new(text) {
        Ok(c) => c,
        Err(_) => return 0,
    };
    let col = SdlColor {
        r: color.0,
        g: color.1,
        b: color.2,
        a: 255,
    };
    unsafe {
        if let Some(sh) = shadow {
            let scol = SdlColor {
                r: sh.0,
                g: sh.1,
                b: sh.2,
                a: 255,
            };
            let surf = TTF_RenderUTF8_Blended(font, ctext.as_ptr(), scol);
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

fn draw_text_rect(
    renderer: *mut c_void,
    font: *mut c_void,
    text: &str,
    r: SdlRect,
    color: Rgb,
    shadow: Option<Rgb>,
) {
    let (w, h) = text_size(font, text);
    draw_text(
        renderer,
        font,
        text,
        r.x + (r.w - w) / 2,
        r.y + (r.h - h) / 2,
        color,
        shadow,
    );
}

fn draw_kv(
    renderer: *mut c_void,
    font: *mut c_void,
    x: i32,
    y: i32,
    label: &str,
    value: &str,
    t: &Theme,
) -> i32 {
    let w1 = draw_text(renderer, font, label, x, y, t.muted, None);
    let w2 = draw_text(renderer, font, value, x + w1, y, t.accent2, None);
    x + w1 + w2
}

fn draw_sep(renderer: *mut c_void, font: *mut c_void, x: i32, y: i32, t: &Theme) -> i32 {
    let w = draw_text(renderer, font, "  ·  ", x, y, t.dim, None);
    x + w
}

fn notice_style<'a>(notice: &'a str, ok: bool, default: &'a str, t: &Theme) -> (&'a str, Rgb) {
    if notice.is_empty() {
        (default, t.muted)
    } else if ok {
        (notice, t.accent2)
    } else {
        (notice, t.urgent)
    }
}

fn draw_button(
    renderer: *mut c_void,
    font: *mut c_void,
    t: &Theme,
    r: SdlRect,
    label: &str,
    hovered: bool,
    accent_text: bool,
) {
    fill(renderer, r.x, r.y, r.w, r.h, t.panel_alt, 255);
    let border = if hovered { t.border_hi } else { t.border };
    frame(renderer, r.x, r.y, r.w, r.h, border, 255, 2);
    if hovered {
        fill(renderer, r.x + 4, r.y + r.h - 6, r.w - 8, 2, t.accent, 255);
    }
    let col = if hovered {
        t.accent2
    } else if accent_text {
        t.accent
    } else {
        t.text
    };
    draw_text_rect(renderer, font, label, r, col, None);
}

fn draw_toggle(
    renderer: *mut c_void,
    font: *mut c_void,
    t: &Theme,
    r: SdlRect,
    label: &str,
    on: bool,
    hovered: bool,
) {
    if on {
        let bg = if hovered { t.accent2 } else { t.accent };
        fill(renderer, r.x, r.y, r.w, r.h, bg, 255);
        frame(renderer, r.x, r.y, r.w, r.h, t.accent2, 255, 2);
        draw_text_rect(renderer, font, label, r, t.bg_deep, None);
    } else {
        fill(renderer, r.x, r.y, r.w, r.h, t.panel, 255);
        let border = if hovered { t.border_hi } else { t.border };
        frame(renderer, r.x, r.y, r.w, r.h, border, 255, 2);
        let col = if hovered { t.accent2 } else { t.muted };
        draw_text_rect(renderer, font, label, r, col, None);
    }
}

fn draw_switch(
    renderer: *mut c_void,
    font: *mut c_void,
    t: &Theme,
    r: SdlRect,
    on: bool,
    hovered: bool,
) {
    let knob = 20;
    if on {
        let bg = if hovered { t.accent2 } else { t.accent };
        fill(renderer, r.x, r.y, r.w, r.h, bg, 255);
        frame(renderer, r.x, r.y, r.w, r.h, t.accent2, 255, 2);
        let kx = r.x + r.w - 4 - knob;
        fill(renderer, kx, r.y + (r.h - knob) / 2, knob, knob, t.bg_deep, 255);
        let (_, th) = text_size(font, "вкл");
        draw_text(
            renderer,
            font,
            "вкл",
            r.x + 12,
            r.y + (r.h - th) / 2,
            t.bg_deep,
            None,
        );
    } else {
        fill(renderer, r.x, r.y, r.w, r.h, t.panel, 255);
        let border = if hovered { t.border_hi } else { t.border };
        frame(renderer, r.x, r.y, r.w, r.h, border, 255, 2);
        let kcol = if hovered { t.muted } else { t.dim };
        fill(renderer, r.x + 4, r.y + (r.h - knob) / 2, knob, knob, kcol, 255);
        let label = "выкл";
        let (tw, th) = text_size(font, label);
        let col = if hovered { t.accent2 } else { t.muted };
        draw_text(
            renderer,
            font,
            label,
            r.x + r.w - 10 - tw,
            r.y + (r.h - th) / 2,
            col,
            None,
        );
    }
}

fn draw_sidebar(
    renderer: *mut c_void,
    l: &Layout,
    t: &Theme,
    fonts: &Fonts,
    icons: &mut Icons,
    section: Section,
    hot: Hot,
) {
    fill(renderer, 2, 2, SIDEBAR_W - 2, l.sh - 4, t.panel, 255);
    fill(renderer, SIDEBAR_W, 2, 2, l.sh - 4, t.border, 255);
    for (i, label) in MENU.iter().enumerate() {
        let r = l.menu[i];
        let active = i == section.index();
        let hov = hot == Hot::Menu(i);
        if active {
            fill(renderer, r.x, r.y, r.w, r.h, t.panel_alt, 255);
            frame(renderer, r.x, r.y, r.w, r.h, t.border, 255, 2);
            fill(renderer, r.x, r.y, 4, r.h, t.accent, 255);
        } else if hov {
            fill(renderer, r.x, r.y, r.w, r.h, t.panel_alt, 180);
            frame(renderer, r.x, r.y, r.w, r.h, t.border_hi, 255, 2);
        }
        icons.draw(renderer, 24, label.1, r.x + 12, r.y + (r.h - 24) / 2);
        let col = if active {
            t.accent2
        } else if hov {
            t.text_bright
        } else {
            t.text
        };
        let (_, th) = text_size(fonts.f20, label.0);
        draw_text(
            renderer,
            fonts.f20,
            label.0,
            r.x + 46,
            r.y + (r.h - th) / 2,
            col,
            None,
        );
    }
    let ver = format!("kOS {}", kos_version());
    let (vw, vh) = text_size(fonts.f20, &ver);
    draw_text(
        renderer,
        fonts.f20,
        &ver,
        (SIDEBAR_W - vw) / 2,
        l.sh - 14 - vh,
        t.dim,
        None,
    );
}

fn draw_header(
    renderer: *mut c_void,
    l: &Layout,
    t: &Theme,
    fonts: &Fonts,
    icons: &mut Icons,
    st: &State,
) {
    let sec = st.section.index();
    let title = MENU[sec].0;
    let cy = (TITLE_Y + HEADER_SEP_Y) / 2;
    icons.draw(renderer, 32, MENU[sec].1, CONTENT_X, cy - 16);
    let (_, th) = text_size(fonts.f40, title);
    draw_text(
        renderer,
        fonts.f40,
        title,
        CONTENT_X + 32 + 12,
        cy - th / 2,
        t.accent,
        Some(t.bg_deep),
    );
    if st.section == Section::Shortcuts {
        let tb = st.apps.iter().filter(|a| a.taskbar).count();
        let dt = st.apps.iter().filter(|a| a.desktop).count();
        let right = format!("таскбар {} · стол {}", tb, dt);
        let (rw, rh) = text_size(fonts.f20, &right);
        draw_text(
            renderer,
            fonts.f20,
            &right,
            l.sw - CONTENT_R_MARGIN - rw,
            cy - rh / 2,
            t.muted,
            None,
        );
    }
    fill(
        renderer,
        CONTENT_X,
        HEADER_SEP_Y,
        content_w(l),
        2,
        t.border,
        255,
    );
}

fn draw_footer(
    renderer: *mut c_void,
    l: &Layout,
    t: &Theme,
    fonts: &Fonts,
    hint: &str,
) {
    let y = l.sh - FOOTER_H;
    fill(renderer, CONTENT_X, y, content_w(l), 2, t.border, 255);
    let (tw, th) = text_size(fonts.f20, hint);
    draw_text(
        renderer,
        fonts.f20,
        hint,
        CONTENT_X + (content_w(l) - tw) / 2,
        y + (FOOTER_H - th) / 2,
        t.muted,
        None,
    );
}

fn footer_hint(section: Section) -> &'static str {
    match section {
        Section::Theme => "Выберите режим · Esc/q — выход",
        Section::Shortcuts => "Колесо мыши — прокрутка · Esc/q — выход",
        Section::System => "Данные из /proc · Esc/q — выход",
        Section::Eggs => "← → разделы · Esc/q — выход",
    }
}

fn draw_theme(
    renderer: *mut c_void,
    l: &Layout,
    t: &Theme,
    fonts: &Fonts,
    st: &State,
) {
    let card = SdlRect {
        x: CONTENT_X,
        y: BODY_TOP,
        w: content_w(l),
        h: 88,
    };
    fill(renderer, card.x, card.y, card.w, card.h, t.panel_alt, 255);
    frame(renderer, card.x, card.y, card.w, card.h, t.border, 255, 2);

    let lx = card.x + 16;
    let y1 = card.y + 14;
    let y2 = card.y + 48;

    let mut x = lx;
    x = draw_kv(renderer, fonts.f20, x, y1, "Режим: ", mode_ru(&t.mode), t);
    x = draw_sep(renderer, fonts.f20, x, y1, t);
    let _ = draw_kv(renderer, fonts.f20, x, y1, "Фаза: ", phase_ru(&t.phase), t);

    let mut x = lx;
    x = draw_kv(renderer, fonts.f20, x, y2, "Время: ", &time_text(t), t);
    x = draw_sep(renderer, fonts.f20, x, y2, t);
    let _ = draw_kv(
        renderer,
        fonts.f20,
        x,
        y2,
        "Ночь: ",
        &format!("{}%", night_percent(t.night)),
        t,
    );

    for (i, b) in l.mode_btns.iter().enumerate() {
        let active = t.mode == MODES[i].0;
        let hov = st.hot == Hot::Mode(i);
        if active {
            fill(renderer, b.x, b.y, b.w, b.h, t.accent, 255);
            frame(renderer, b.x, b.y, b.w, b.h, t.accent2, 255, 2);
            draw_text_rect(renderer, fonts.f20, MODES[i].1, *b, t.bg_deep, None);
        } else {
            fill(renderer, b.x, b.y, b.w, b.h, t.panel_alt, 255);
            let border = if hov { t.border_hi } else { t.border };
            frame(renderer, b.x, b.y, b.w, b.h, border, 255, 2);
            if hov {
                fill(renderer, b.x + 4, b.y + b.h - 6, b.w - 8, 2, t.accent, 255);
            }
            let col = if hov { t.accent2 } else { t.text };
            draw_text_rect(renderer, fonts.f20, MODES[i].1, *b, col, None);
        }
    }

    let (line, col) = notice_style(
        &st.notice,
        st.notice_ok,
        "Выберите режим — палитра применится сразу.",
        t,
    );
    let line = truncate_to_width(fonts.f20, line, content_w(l));
    draw_text(renderer, fonts.f20, &line, CONTENT_X, 230, col, None);

    draw_text(renderer, fonts.f20, "Палитра темы", CONTENT_X, 270, t.muted, None);
    let swatches: [(&str, Rgb); 6] = [
        ("bg", t.bg),
        ("panel", t.panel),
        ("border", t.border),
        ("accent", t.accent),
        ("text", t.text),
        ("muted", t.muted),
    ];
    let sw_w = 84;
    let sw_gap = 6;
    for (i, (_, c)) in swatches.iter().enumerate() {
        let sx = CONTENT_X + i as i32 * (sw_w + sw_gap);
        let sy = 298;
        fill(renderer, sx, sy, sw_w, 42, *c, 255);
        frame(renderer, sx, sy, sw_w, 42, t.border_hi, 255, 2);
        let hex = rgb_hex(*c);
        let (hw, _) = text_size(fonts.f20, &hex);
        draw_text(
            renderer,
            fonts.f20,
            &hex,
            sx + (sw_w - hw) / 2,
            sy + 42 + 6,
            t.muted,
            None,
        );
    }
}

fn draw_shortcuts(
    renderer: *mut c_void,
    l: &Layout,
    t: &Theme,
    fonts: &Fonts,
    icons: &mut Icons,
    st: &State,
) {
    let (line, col) = notice_style(
        &st.notice,
        st.notice_ok,
        "Клик — закрепить или открепить приложение",
        t,
    );
    let line = truncate_to_width(fonts.f20, line, content_w(l));
    draw_text(renderer, fonts.f20, &line, CONTENT_X, BODY_TOP - 2, col, None);

    let view = SdlRect {
        x: CONTENT_X,
        y: l.list_top,
        w: content_w(l),
        h: (l.list_bottom - l.list_top).max(0),
    };
    unsafe {
        SDL_RenderSetClipRect(renderer, &view);
    }
    if st.apps.is_empty() {
        draw_text(
            renderer,
            fonts.f20,
            "Нет доступных приложений",
            CONTENT_X + 8,
            l.list_top + 8,
            t.muted,
            None,
        );
    }
    for (i, app) in st.apps.iter().enumerate() {
        let row = row_rect(l, i, st.scroll);
        if row.y + row.h <= l.list_top || row.y >= l.list_bottom {
            continue;
        }
        let row_hot = matches!(st.hot, Hot::Shortcut(j, _) if j == i);
        fill(renderer, row.x, row.y, row.w, row.h, t.panel_alt, 255);
        let border = if row_hot { t.border_hi } else { t.border };
        frame(renderer, row.x, row.y, row.w, row.h, border, 255, 2);
        icons.draw(renderer, 24, &app.icon, row.x + 6, row.y + (row.h - 24) / 2);
        let name = truncate_to_width(fonts.f20, &app.name, 300);
        let (_, nh) = text_size(fonts.f20, &name);
        draw_text(
            renderer,
            fonts.f20,
            &name,
            row.x + 38,
            row.y + (row.h - nh) / 2,
            t.text,
            None,
        );
        draw_toggle(
            renderer,
            fonts.f20,
            t,
            row_tb_rect(row),
            "Таскбар",
            app.taskbar,
            st.hot == Hot::Shortcut(i, 0),
        );
        draw_toggle(
            renderer,
            fonts.f20,
            t,
            row_dt_rect(row),
            "Стол",
            app.desktop,
            st.hot == Hot::Shortcut(i, 1),
        );
    }
    unsafe {
        SDL_RenderSetClipRect(renderer, ptr::null());
    }

    let ms = max_scroll(l, st.apps.len());
    let track_h = l.list_bottom - l.list_top;
    if ms > 0 && !st.apps.is_empty() && track_h > 0 {
        let track_x = l.sw - 9;
        let track_y = l.list_top;
        fill(renderer, track_x, track_y, 4, track_h, t.panel_alt, 255);
        let n = st.apps.len() as i32;
        let total = (n * l.row_h + (n - 1) * l.row_gap).max(1);
        let thumb_h = if track_h <= 24 {
            track_h
        } else {
            ((track_h * track_h) / total).clamp(24, track_h)
        };
        let thumb_y = track_y + ((track_h - thumb_h) * st.scroll) / ms;
        fill(renderer, track_x, thumb_y, 4, thumb_h, t.accent, 255);
    }

    draw_button(
        renderer,
        fonts.f20,
        t,
        l.reset_btn,
        "Сбросить ярлыки",
        st.hot == Hot::ResetShortcuts,
        false,
    );
}

fn draw_system(
    renderer: *mut c_void,
    l: &Layout,
    t: &Theme,
    fonts: &Fonts,
    st: &State,
) {
    let card = SdlRect {
        x: CONTENT_X,
        y: BODY_TOP,
        w: content_w(l),
        h: 6 * 42 + 8,
    };
    fill(renderer, card.x, card.y, card.w, card.h, t.panel_alt, 255);
    frame(renderer, card.x, card.y, card.w, card.h, t.border, 255, 2);
    let info = &st.info;
    let rows: [(&str, &str); 6] = [
        ("Хост", &info.host),
        ("Ядро", &info.kernel),
        ("Память", &info.mem),
        ("Время работы", &info.uptime),
        ("Диск /persist", &info.disk),
        ("Версия", &info.version),
    ];
    for (i, (label, value)) in rows.iter().enumerate() {
        let ry = card.y + 4 + i as i32 * 42;
        if i > 0 {
            fill(renderer, card.x + 14, ry, card.w - 28, 1, t.border, 255);
        }
        let (_, lh) = text_size(fonts.f20, label);
        draw_text(
            renderer,
            fonts.f20,
            label,
            card.x + 16,
            ry + (42 - lh) / 2,
            t.muted,
            None,
        );
        let val = truncate_to_width(fonts.f20, value, card.w - 32 - 170);
        let (vw, vh) = text_size(fonts.f20, &val);
        let vcol = if i == 5 { t.accent2 } else { t.text_bright };
        draw_text(
            renderer,
            fonts.f20,
            &val,
            card.x + card.w - 16 - vw,
            ry + (42 - vh) / 2,
            vcol,
            None,
        );
    }
    draw_button(
        renderer,
        fonts.f20,
        t,
        l.close_btn,
        "Закрыть",
        st.hot == Hot::CloseApp,
        true,
    );
    let hint = "Esc/q — выход";
    let (_, hh) = text_size(fonts.f20, hint);
    draw_text(
        renderer,
        fonts.f20,
        hint,
        l.close_btn.x + l.close_btn.w + 16,
        l.close_btn.y + (l.close_btn.h - hh) / 2,
        t.muted,
        None,
    );
}

fn draw_eggs(
    renderer: *mut c_void,
    l: &Layout,
    t: &Theme,
    fonts: &Fonts,
    icons: &mut Icons,
    st: &State,
) {
    let eggs: [(&str, &str, &str, bool); 2] = [
        ("Косынка", "solitaire", "Ярлык в сайдбаре и меню", st.eggs.solitaire),
        ("Doom", "doom", "Пасхалка Doom в сайдбаре и меню", st.eggs.doom),
    ];
    for (i, (title, icon, subtitle, on)) in eggs.iter().enumerate() {
        let card = l.egg_cards[i];
        let sw = l.egg_switches[i];
        let card_hot = st.hot == Hot::Egg(i);
        fill(renderer, card.x, card.y, card.w, card.h, t.panel_alt, 255);
        let border = if card_hot { t.border_hi } else { t.border };
        frame(renderer, card.x, card.y, card.w, card.h, border, 255, 2);
        icons.draw(renderer, 32, icon, card.x + 12, card.y + (card.h - 32) / 2);
        draw_text(
            renderer,
            fonts.f20,
            title,
            card.x + 58,
            card.y + 12,
            t.text_bright,
            None,
        );
        draw_text(
            renderer,
            fonts.f20,
            subtitle,
            card.x + 58,
            card.y + 36,
            t.muted,
            None,
        );
        draw_switch(renderer, fonts.f20, t, sw, *on, card_hot);
    }

    let hint = SdlRect {
        x: CONTENT_X,
        y: 220,
        w: content_w(l),
        h: 132,
    };
    fill(renderer, hint.x, hint.y, hint.w, hint.h, t.panel, 255);
    frame(renderer, hint.x, hint.y, hint.w, hint.h, t.border, 255, 2);
    draw_text(
        renderer,
        fonts.f20,
        "Секретный раздел",
        hint.x + 16,
        hint.y + 14,
        t.accent2,
        None,
    );
    draw_text(
        renderer,
        fonts.f20,
        "Говорят, в 1993 здесь открывали портал.",
        hint.x + 16,
        hint.y + 46,
        t.muted,
        None,
    );
    draw_text(
        renderer,
        fonts.f20,
        "Код бессмертия из Doom (5 букв):",
        hint.x + 16,
        hint.y + 74,
        t.muted,
        None,
    );
    draw_text(
        renderer,
        fonts.f20,
        "IDDQD или IDKFA — в kos-settings.",
        hint.x + 16,
        hint.y + 102,
        t.muted,
        None,
    );

    let (line, col) = notice_style(
        &st.notice,
        st.notice_ok,
        "Ярлыки в сайдбаре и меню обновляются сразу.",
        t,
    );
    let line = truncate_to_width(fonts.f20, line, content_w(l));
    draw_text(renderer, fonts.f20, &line, CONTENT_X, 364, col, None);
}

fn draw_ui(
    renderer: *mut c_void,
    l: &Layout,
    st: &State,
    fonts: &Fonts,
    icons: &mut Icons,
) {
    let t = &st.theme;
    set_color(renderer, t.bg, 255);
    unsafe {
        SDL_RenderClear(renderer);
    }
    fill(renderer, 0, 0, l.sw, l.sh, t.panel, 255);
    fill(renderer, 2, 2, l.sw - 4, 1, t.panel_alt, 255);
    let shadow_a = if t.night >= 500 { 200 } else { 140 };
    fill(renderer, 2, l.sh - 5, l.sw - 4, 3, t.bg_deep, shadow_a);
    frame(renderer, 0, 0, l.sw, l.sh, t.border, 255, 2);

    draw_sidebar(renderer, l, t, fonts, icons, st.section, st.hot);
    draw_header(renderer, l, t, fonts, icons, st);
    match st.section {
        Section::Theme => draw_theme(renderer, l, t, fonts, st),
        Section::Shortcuts => draw_shortcuts(renderer, l, t, fonts, icons, st),
        Section::System => draw_system(renderer, l, t, fonts, st),
        Section::Eggs => draw_eggs(renderer, l, t, fonts, icons, st),
    }
    draw_footer(renderer, l, t, fonts, footer_hint(st.section));
}

// --- цикл приложения ----------------------------------------------------------
struct SdlGuard;

impl Drop for SdlGuard {
    fn drop(&mut self) {
        unsafe { SDL_Quit() };
    }
}

struct ImgGuard {
    inited: bool,
}

impl Drop for ImgGuard {
    fn drop(&mut self) {
        if self.inited {
            unsafe { IMG_Quit() };
        }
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

fn run() -> Result<(), String> {
    for (k, v) in [
        ("SDL_APP_NAME", "kos-settings-pixel"),
        ("SDL_VIDEO_WAYLAND_WMCLASS", "kos-settings-pixel"),
        ("SDL_VIDEO_X11_WMCLASS", "kos-settings-pixel"),
    ] {
        if let (Ok(ck), Ok(cv)) = (CString::new(k), CString::new(v)) {
            unsafe {
                SDL_SetHint(ck.as_ptr(), cv.as_ptr());
            }
        }
    }

    if unsafe { SDL_InitSubSystem(SDL_INIT_VIDEO | SDL_INIT_EVENTS) } != 0 {
        return Err(format!("SDL_Init: {}", sdl_error()));
    }
    let _sdl = SdlGuard;
    let img_inited = unsafe { IMG_Init(IMG_INIT_PNG) } != 0;
    let _img = ImgGuard { inited: img_inited };

    let fonts = Fonts::open();

    let title = CString::new("kOS Settings").map_err(|_| "неверный заголовок окна".to_string())?;
    let window = unsafe {
        SDL_CreateWindow(
            title.as_ptr(),
            SDL_WINDOWPOS_UNDEFINED,
            SDL_WINDOWPOS_UNDEFINED,
            WIN_W,
            WIN_H,
            SDL_WINDOW_SHOWN | SDL_WINDOW_BORDERLESS,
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

    let mut sw = WIN_W;
    let mut sh = WIN_H;
    unsafe {
        SDL_GetWindowSize(window, &mut sw, &mut sh);
    }
    if sw <= 0 || sh <= 0 {
        sw = WIN_W;
        sh = WIN_H;
    }

    let mut layout = compute_layout(sw, sh);
    let mut state = State::new();
    let mut icons = Icons::new();
    let mut mouse = (0, 0);
    let mut dirty = true;
    let mut running = true;

    while running {
        let mut ev = EventBuf([0; 64]);
        unsafe {
            while SDL_PollEvent(ev.0.as_mut_ptr() as *mut c_void) != 0 {
                let et = buf_u32(&ev.0, 0);
                match et {
                    SDL_QUIT => running = false,
                    SDL_WINDOWEVENT => {
                        let we = ev.0[12];
                        match we {
                            SDL_WINDOWEVENT_CLOSE => running = false,
                            SDL_WINDOWEVENT_SIZE_CHANGED | SDL_WINDOWEVENT_RESIZED => {
                                SDL_GetWindowSize(window, &mut sw, &mut sh);
                                if sw <= 0 || sh <= 0 {
                                    sw = WIN_W;
                                    sh = WIN_H;
                                }
                                layout = compute_layout(sw, sh);
                                state.clamp_scroll(&layout);
                                dirty = true;
                            }
                            SDL_WINDOWEVENT_EXPOSED => dirty = true,
                            _ => {}
                        }
                    }
                    SDL_MOUSEMOTION => {
                        let mx = buf_i32(&ev.0, 20);
                        let my = buf_i32(&ev.0, 24);
                        mouse = (mx, my);
                        let h = hit_test(&layout, &state, mx, my);
                        if h != state.hot {
                            state.hot = h;
                            dirty = true;
                        }
                    }
                    SDL_MOUSEBUTTONDOWN => {
                        let button = ev.0[16];
                        let mx = buf_i32(&ev.0, 20);
                        let my = buf_i32(&ev.0, 24);
                        if button == 1 {
                            mouse = (mx, my);
                            let h = hit_test(&layout, &state, mx, my);
                            state.hot = h;
                            match h {
                                Hot::Menu(i) => {
                                    if i == MENU.len() - 1 {
                                        running = false;
                                    } else {
                                        state.goto(Section::from_index(i), &layout);
                                        dirty = true;
                                    }
                                }
                                Hot::Mode(i) => {
                                    state.start_mode(i);
                                    dirty = true;
                                }
                                Hot::Shortcut(idx, which) => {
                                    state.toggle_shortcut(idx, which, &layout);
                                    dirty = true;
                                }
                                Hot::ResetShortcuts => {
                                    state.reset_shortcuts(&layout);
                                    dirty = true;
                                }
                                Hot::CloseApp => running = false,
                                Hot::Egg(i) => {
                                    state.toggle_egg(i, &layout);
                                    dirty = true;
                                }
                                Hot::None => {}
                            }
                            if running {
                                state.hot = hit_test(&layout, &state, mouse.0, mouse.1);
                            }
                        }
                    }
                    SDL_MOUSEWHEEL => {
                        let dy = buf_i32(&ev.0, 20);
                        if state.section == Section::Shortcuts && dy != 0 {
                            let step = layout.row_h + layout.row_gap;
                            let ms = max_scroll(&layout, state.apps.len());
                            state.scroll = state
                                .scroll
                                .saturating_sub(dy.saturating_mul(step))
                                .clamp(0, ms);
                            state.hot = hit_test(&layout, &state, mouse.0, mouse.1);
                            dirty = true;
                        }
                    }
                    SDL_KEYDOWN => {
                        let sym = buf_i32(&ev.0, 20);
                        let repeat = ev.0[13] != 0;
                        match sym {
                            SDLK_ESCAPE
                            | SDLK_Q_LOWER
                            | SDLK_Q_UPPER
                            | SDLK_CYR_YO_LOWER
                            | SDLK_CYR_YO_UPPER => running = false,
                            SDLK_1..=SDLK_4 => {
                                if !repeat {
                                    let idx = (sym - SDLK_1) as usize;
                                    state.goto(Section::from_index(idx), &layout);
                                    dirty = true;
                                }
                            }
                            SDLK_5 => running = false,
                            SDLK_LEFT | SDLK_UP => {
                                if !repeat {
                                    state.step_section(-1, &layout);
                                    dirty = true;
                                }
                            }
                            SDLK_RIGHT | SDLK_DOWN => {
                                if !repeat {
                                    state.step_section(1, &layout);
                                    dirty = true;
                                }
                            }
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
        }

        if state.poll(&layout) {
            dirty = true;
        }
        if dirty {
            draw_ui(renderer, &layout, &state, &fonts, &mut icons);
            unsafe {
                SDL_RenderPresent(renderer);
            }
            dirty = false;
        }
        unsafe {
            SDL_Delay(16);
        }
    }

    Ok(())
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
    if std::env::args().skip(1).any(|a| a == "-h" || a == "--help") {
        println!("kos-settings-pixel — пиксельные настройки kOS (SDL2)");
        println!("Управление: мышь/колесо, стрелки или 1..4 — разделы, 5/Esc/q — выход");
        return;
    }
    // В kOS окно рисует Wayland (Sway). Если драйвер не задан, выбираем по
    // окружению. SDL_APP_NAME задаёт app_id=kos-settings-pixel для Sway.
    if std::env::var_os("SDL_VIDEODRIVER").is_none()
        && std::env::var_os("WAYLAND_DISPLAY").is_some()
    {
        std::env::set_var("SDL_VIDEODRIVER", "wayland");
    }
    std::env::set_var("SDL_APP_NAME", "kos-settings-pixel");
    std::env::set_var("SDL_VIDEO_WAYLAND_WMCLASS", "kos-settings-pixel");
    std::env::set_var("SDL_VIDEO_X11_WMCLASS", "kos-settings-pixel");

    if let Err(e) = run() {
        eprintln!("kos-settings-pixel: {}", e);
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_parsing_reads_values_and_clamps_night() {
        let t = parse_theme(
            "KOS_BG=\"#010203\"\nKOS_ACCENT='#a0b0c0'\nKOS_MODE=night\nKOS_PHASE='evening'\nKOS_HOUR=\"07\"\nKOS_MIN=09\nKOS_NIGHT=1200\nKOS_URGENT=#ff0000\n",
        );
        assert_eq!(t.bg, (1, 2, 3));
        assert_eq!(t.accent, (0xa0, 0xb0, 0xc0));
        assert_eq!(t.mode, "night");
        assert_eq!(t.phase, "evening");
        assert_eq!(t.hour, "07");
        assert_eq!(t.min, "09");
        assert_eq!(t.night, 1000);
        assert_eq!(t.urgent, (255, 0, 0));
        assert_eq!(parse_night_value("true"), 1000);
        assert_eq!(parse_night_value("off"), 0);
        assert_eq!(parse_night_value("-5"), 0);
        assert_eq!(parse_hex("#12345"), None);
    }

    #[test]
    fn russian_labels_and_time_helpers() {
        assert_eq!(mode_ru("auto"), "авто");
        assert_eq!(mode_ru("day"), "день");
        assert_eq!(mode_ru("night"), "ночь");
        assert_eq!(mode_ru("off"), "выкл");
        assert_eq!(mode_ru("???"), "авто");
        assert_eq!(phase_ru("morning"), "утро");
        assert_eq!(phase_ru("day"), "день");
        assert_eq!(phase_ru("evening"), "вечер");
        assert_eq!(phase_ru("night"), "ночь");
        assert_eq!(phase_ru("???"), "день");

        let t = parse_theme("KOS_HOUR=5\nKOS_MIN=7\n");
        assert_eq!(time_text(&t), "05:07");
        let bad = parse_theme("KOS_HOUR=x\nKOS_MIN=y\n");
        assert_eq!(time_text(&bad), "x:y");
    }

    #[test]
    fn night_percent_rounds_and_clamps() {
        assert_eq!(night_percent(-10), 0);
        assert_eq!(night_percent(0), 0);
        assert_eq!(night_percent(4), 0);
        assert_eq!(night_percent(5), 1);
        assert_eq!(night_percent(500), 50);
        assert_eq!(night_percent(995), 100);
        assert_eq!(night_percent(1000), 100);
        assert_eq!(night_percent(5000), 100);
        assert_eq!(rgb_hex((0x0d, 0x09, 0x06)), "#0d0906");
    }

    #[test]
    fn clean_text_flattens_newlines_and_trims() {
        assert_eq!(clean_text("  a\nb\r\nc  "), "a b  c");
        assert_eq!(clean_text(""), "");
    }

    #[test]
    fn meminfo_parsing_uses_available_or_fallback() {
        let with_avail = "MemTotal:        2048000 kB\nMemAvailable:     512000 kB\nMemFree:  100000 kB\n";
        assert_eq!(parse_meminfo(with_avail), "1500 из 2000 МиБ");
        let without_avail =
            "MemTotal: 4096000 kB\nMemFree: 1024000 kB\nBuffers: 512000 kB\nCached: 512000 kB\n";
        assert_eq!(parse_meminfo(without_avail), "2000 из 4000 МиБ");
        let over = "MemTotal: 1024000 kB\nMemAvailable: 999999999 kB\n";
        assert_eq!(parse_meminfo(over), "0 из 1000 МиБ");
        assert_eq!(parse_meminfo("MemFree: 10 kB\n"), "нет данных");
    }

    #[test]
    fn uptime_formatting() {
        assert_eq!(format_uptime(0), "0 с");
        assert_eq!(format_uptime(59), "59 с");
        assert_eq!(format_uptime(60), "1 мин 0 с");
        assert_eq!(format_uptime(3661), "1 ч 1 мин");
        assert_eq!(format_uptime(90061), "1 д 1 ч 1 мин");
    }

    #[test]
    fn byte_formatting() {
        assert_eq!(format_bytes(0), "0 КиБ");
        assert_eq!(format_bytes(1023), "0 КиБ");
        assert_eq!(format_bytes(1024), "1 КиБ");
        assert_eq!(format_bytes(1024 * 1024), "1 МиБ");
        assert_eq!(format_bytes(3 * 1024 * 1024), "3 МиБ");
        assert_eq!(format_bytes(3 * 1024 * 1024 * 1024), "3.0 ГиБ");
    }

    #[test]
    fn shortcuts_list_parsing() {
        let text = "term|Терминал|term|1|1\nfiles|Files||0|1\nbad|line\n|noname|app|1|0\ndoom|Doom|doom|1|0\npipe|A|B|icon|0|1\n";
        let apps = parse_shortcuts_list(text);
        assert_eq!(apps.len(), 4);
        assert_eq!(apps[3].id, "pipe");
        assert_eq!(apps[3].name, "A|B");
        assert_eq!(apps[3].icon, "icon");
        assert!(!apps[3].taskbar && apps[3].desktop);
        assert_eq!(apps[0].id, "term");
        assert_eq!(apps[0].name, "Терминал");
        assert_eq!(apps[0].icon, "term");
        assert!(apps[0].taskbar && apps[0].desktop);
        assert_eq!(apps[1].icon, "app");
        assert!(!apps[1].taskbar && apps[1].desktop);
        assert_eq!(apps[2].name, "Doom");
    }

    #[test]
    fn tool_timeout_reports_missing_binary() {
        let res = run_tool_timeout("/nonexistent/kos-tool", &[], Duration::from_millis(200));
        assert!(res.is_err());
        assert!(!tool_succeeds("/nonexistent/kos-tool", Duration::from_millis(200)));
    }

    #[test]
    fn layout_geometry_and_scroll_limits() {
        let l = compute_layout(760, 520);
        assert_eq!(content_w(&l), 760 - CONTENT_R_MARGIN - CONTENT_X);
        assert_eq!(l.menu[0].y, 16);
        assert_eq!(l.menu[4].y, 16 + 4 * 60);
        assert_eq!(l.list_top, BODY_TOP + 24);
        assert_eq!(l.list_bottom, 520 - 80 - 8);
        assert_eq!(max_scroll(&l, 0), 0);
        let total = 12 * l.row_h + 11 * l.row_gap;
        assert_eq!(max_scroll(&l, 12), total - (l.list_bottom - l.list_top));
        let small = compute_layout(760, 100);
        assert!(max_scroll(&small, 12) >= 0);

        let row = row_rect(&l, 0, 0);
        assert_eq!(row.y, l.list_top);
        let tb = row_tb_rect(row);
        let dt = row_dt_rect(row);
        assert!(tb.x >= row.x && tb.x + tb.w <= row.x + row.w);
        assert!(dt.x >= tb.x + tb.w && dt.x + dt.w <= row.x + row.w);
        assert!(tb.y >= row.y && tb.y + tb.h <= row.y + row.h);
    }

    fn test_state(section: Section, apps: usize, scroll: i32) -> State {
        State {
            section,
            theme: Theme::default(),
            apps: (0..apps)
                .map(|i| AppEntry {
                    id: format!("app{}", i),
                    name: format!("App {}", i),
                    icon: "app".to_string(),
                    taskbar: false,
                    desktop: false,
                })
                .collect(),
            eggs: EggsState { solitaire: false, doom: false },
            info: SysInfo {
                host: String::new(),
                kernel: String::new(),
                mem: String::new(),
                uptime: String::new(),
                disk: String::new(),
                version: String::new(),
            },
            scroll,
            hot: Hot::None,
            notice: String::new(),
            notice_ok: true,
            last_theme_mtime: None,
            last_shortcuts_mtimes: Vec::new(),
            last_eggs_mtimes: Vec::new(),
            last_theme_check: Instant::now(),
            last_info_check: Instant::now(),
            mode_rx: None,
            mode_label: "",
            mode_started: Instant::now(),
        }
    }

    #[test]
    fn hit_test_covers_sections_buttons_and_scroll() {
        let l = compute_layout(760, 520);

        for i in 0..5 {
            let r = l.menu[i];
            let st = test_state(Section::Theme, 0, 0);
            assert_eq!(hit_test(&l, &st, r.x + 2, r.y + 2), Hot::Menu(i));
        }

        let st = test_state(Section::Theme, 0, 0);
        let b = l.mode_btns[2];
        assert_eq!(hit_test(&l, &st, b.x + 2, b.y + 2), Hot::Mode(2));
        assert_eq!(hit_test(&l, &st, CONTENT_X, BODY_TOP), Hot::None);

        let st = test_state(Section::System, 0, 0);
        assert_eq!(
            hit_test(&l, &st, l.close_btn.x + 2, l.close_btn.y + 2),
            Hot::CloseApp
        );

        let st = test_state(Section::Eggs, 0, 0);
        assert_eq!(
            hit_test(&l, &st, l.egg_switches[0].x + 2, l.egg_switches[0].y + 2),
            Hot::Egg(0)
        );
        assert_eq!(
            hit_test(&l, &st, l.egg_cards[1].x + 2, l.egg_cards[1].y + 2),
            Hot::Egg(1)
        );

        let st = test_state(Section::Shortcuts, 12, 0);
        let row0 = row_rect(&l, 0, 0);
        let tb0 = row_tb_rect(row0);
        let dt0 = row_dt_rect(row0);
        assert_eq!(
            hit_test(&l, &st, tb0.x + 2, tb0.y + 2),
            Hot::Shortcut(0, 0)
        );
        assert_eq!(
            hit_test(&l, &st, dt0.x + 2, dt0.y + 2),
            Hot::Shortcut(0, 1)
        );
        assert_eq!(
            hit_test(&l, &st, l.reset_btn.x + 2, l.reset_btn.y + 2),
            Hot::ResetShortcuts
        );
        let row11 = row_rect(&l, 11, 0);
        assert!(row11.y >= l.list_bottom);
        assert_eq!(
            hit_test(&l, &st, CONTENT_X + 10, l.list_bottom + 2),
            Hot::None
        );

        let scrolled = test_state(Section::Shortcuts, 12, max_scroll(&l, 12));
        let row11 = row_rect(&l, 11, scrolled.scroll);
        let tb11 = row_tb_rect(row11);
        assert_eq!(
            hit_test(&l, &scrolled, tb11.x + 2, tb11.y + 2),
            Hot::Shortcut(11, 0)
        );
    }

    #[test]
    fn clamp_scroll_bounds_scroll_position() {
        let l = compute_layout(760, 520);
        let mut st = test_state(Section::Shortcuts, 12, 999);
        st.clamp_scroll(&l);
        assert_eq!(st.scroll, max_scroll(&l, 12));
        let mut st = test_state(Section::Shortcuts, 12, -50);
        st.clamp_scroll(&l);
        assert_eq!(st.scroll, 0);
    }
}
