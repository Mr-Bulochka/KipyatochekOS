// ==============================================================================
// kOS Desktop — пиксельный рабочий стол 1:home (Rust + SDL2, musl)
// ==============================================================================
// Рисует обои, виджеты (кружка, kOS, цитата, карточка системы и монитор) и
// ярлыки рабочего стола с цветными пиксельными иконками и подписями.
//
// Ярлыки берутся из /persist/kos-shortcuts.conf (или /run/kos/...), позиции
// хранятся в /persist/kos-desktop.conf. Мышь: перетаскивание ярлыка, двойной
// клик — запуск, правая кнопка — меню (открыть, убрать, добавить программу).
// Следит за theme.env и конфигами ярлыков и обновляется на лету.
// ==============================================================================

use std::collections::{HashMap, HashSet};
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::Command;
use std::ptr;
use std::time::{Duration, Instant};

const SIDEBAR_W: i32 = 160;
const TOP_H: i32 = 40;
const BOTTOM_H: i32 = 56;
const CELL_W: i32 = 104;
const CELL_H: i32 = 104;
const ICON: i32 = 48;
const CARD_W: i32 = 340;
const CARD_MARGIN: i32 = 24;

// --- константы SDL2 -----------------------------------------------------------
const SDL_INIT_VIDEO: u32 = 0x20;
const SDL_INIT_EVENTS: u32 = 0x4000;
const SDL_WINDOW_SHOWN: u32 = 0x4;
const SDL_WINDOW_RESIZABLE: u32 = 0x20;
const SDL_WINDOWPOS_UNDEFINED: c_int = 0x1fff0000;
const SDL_RENDERER_SOFTWARE: u32 = 0x1;
const SDL_BLENDMODE_BLEND: c_int = 1;

const SDL_QUIT: u32 = 0x100;
const SDL_WINDOWEVENT: u32 = 0x200;
const SDL_KEYDOWN: u32 = 0x300;
const SDL_MOUSEMOTION: u32 = 0x400;
const SDL_MOUSEBUTTONDOWN: u32 = 0x401;
const SDL_MOUSEBUTTONUP: u32 = 0x402;

const SDLK_RETURN: i32 = 13;
const SDLK_ESCAPE: i32 = 27;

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
    fn SDL_RenderDrawRect(renderer: *mut c_void, rect: *const SdlRect) -> c_int;
    fn SDL_RenderPresent(renderer: *mut c_void);
    fn SDL_PollEvent(event: *mut c_void) -> c_int;
    fn SDL_Delay(ms: u32);
    fn SDL_GetTicks() -> u32;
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
    night: bool,
    wallpaper: String,
    phase: String,
    hour: String,
    min: String,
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
            night: false,
            wallpaper: "/etc/kos/wallpaper.png".to_string(),
            phase: "day".to_string(),
            hour: "12".to_string(),
            min: "00".to_string(),
        }
    }
}

fn parse_hex(s: &str) -> Option<Rgb> {
    let s = s.trim().trim_matches('"').trim_start_matches('#');
    if s.len() != 6 || !s.is_ascii() {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some((r, g, b))
}

fn load_theme() -> Theme {
    let mut t = Theme::default();
    if let Ok(text) = fs::read_to_string("/run/kos/theme.env") {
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
                    "KOS_NIGHT" => {
                        t.night = v.trim_matches('"').parse::<i32>().unwrap_or(0) >= 500;
                    }
                    "KOS_WALLPAPER" => {
                        let p = v.trim_matches('"');
                        if !p.is_empty() {
                            t.wallpaper = p.to_string();
                        }
                    }
                    "KOS_PHASE" => t.phase = v.trim_matches('"').to_string(),
                    "KOS_HOUR" => t.hour = v.trim_matches('"').to_string(),
                    "KOS_MIN" => t.min = v.trim_matches('"').to_string(),
                    _ => {}
                }
            }
        }
    }
    t
}

impl Theme {
    fn phase_ru(&self) -> &'static str {
        match self.phase.as_str() {
            "morning" => "утро",
            "day" => "день",
            "evening" => "вечер",
            "night" => "ночь",
            _ => "день",
        }
    }
}

// --- шрифты и иконки ----------------------------------------------------------
struct Fonts {
    f20: *mut c_void,
    f40: *mut c_void,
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
        if unsafe { TTF_Init() } == 0 {
            let pixel = ["/usr/share/fonts/kos/kos-pixel.ttf"];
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
                f40 = open_first(&fallback, 30);
            }
        }
        Fonts { f20, f40 }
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

    fn get(&mut self, renderer: *mut c_void, path: &str) -> Option<*mut c_void> {
        if let Some(&tex) = self.textures.get(path) {
            return Some(tex);
        }
        if self.failed.contains(path) {
            return None;
        }
        let cpath = match CString::new(path) {
            Ok(c) => c,
            Err(_) => return None,
        };
        unsafe {
            let surf = IMG_Load(cpath.as_ptr());
            if surf.is_null() {
                self.failed.insert(path.to_string());
                return None;
            }
            let tex = SDL_CreateTextureFromSurface(renderer, surf);
            SDL_FreeSurface(surf);
            if tex.is_null() {
                self.failed.insert(path.to_string());
                return None;
            }
            self.textures.insert(path.to_string(), tex);
            Some(tex)
        }
    }

    fn draw(&mut self, renderer: *mut c_void, path: &str, x: i32, y: i32, size: i32) {
        if let Some(tex) = self.get(renderer, path) {
            let dst = SdlRect { x, y, w: size, h: size };
            unsafe {
                SDL_RenderCopy(renderer, tex, ptr::null(), &dst);
            }
        }
    }
}

struct Wallpaper {
    tex: *mut c_void,
    path: String,
}

impl Wallpaper {
    fn new() -> Wallpaper {
        Wallpaper {
            tex: ptr::null_mut(),
            path: String::new(),
        }
    }

    fn load(&mut self, renderer: *mut c_void, path: &str) {
        if self.path == path && !self.tex.is_null() {
            return;
        }
        if !self.tex.is_null() {
            unsafe { SDL_DestroyTexture(self.tex) };
            self.tex = ptr::null_mut();
        }
        self.path = path.to_string();
        let cpath = match CString::new(path) {
            Ok(c) => c,
            Err(_) => return,
        };
        unsafe {
            let surf = IMG_Load(cpath.as_ptr());
            if surf.is_null() {
                return;
            }
            let tex = SDL_CreateTextureFromSurface(renderer, surf);
            SDL_FreeSurface(surf);
            self.tex = tex;
        }
    }

    fn draw(&self, renderer: *mut c_void, w: i32, h: i32) {
        if self.tex.is_null() {
            return;
        }
        let dst = SdlRect { x: 0, y: 0, w, h };
        unsafe {
            SDL_RenderCopy(renderer, self.tex, ptr::null(), &dst);
        }
    }
}

// --- чтение данных системы ----------------------------------------------------
fn read_trim(path: &str) -> String {
    fs::read_to_string(path)
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

fn app_desktop(id: &str) -> Option<String> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return None;
    }
    fs::read_to_string(format!("/usr/share/kos/apps/{}.desktop", id)).ok()
}

fn app_field(text: &str, key: &str) -> String {
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('[') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            if k.trim() == key {
                return v.trim().to_string();
            }
        }
    }
    String::new()
}

fn app_visible(id: &str) -> bool {
    let text = match app_desktop(id) {
        Some(t) => t,
        None => return false,
    };
    match app_field(&text, "Hidden").as_str() {
        "true" | "1" | "yes" => return false,
        _ => {}
    }
    let req = app_field(&text, "Requires");
    if !req.is_empty() {
        match req.as_str() {
            "doom" => {
                let ok = Command::new("/usr/bin/kos-doom-enabled")
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                if !ok {
                    return false;
                }
            }
            other => {
                let on = read_trim(&format!("/run/kos/{}", other)) == "on"
                    || read_trim(&format!("/persist/{}", other)) == "on";
                if !on {
                    return false;
                }
            }
        }
    }
    true
}

fn basename(path: &str) -> String {
    let p = path.trim_end_matches('/');
    if p.is_empty() {
        return "/".to_string();
    }
    p.rsplit('/').next().unwrap_or(p).to_string()
}

fn file_icon(name: &str) -> &'static str {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "txt" | "md" | "conf" | "cfg" | "ini" | "log" | "json" | "sh" | "py" | "rs" | "c" | "h"
        | "toml" | "html" | "css" | "js" | "desktop" => "file-text",
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "svg" => "file-image",
        _ => "file",
    }
}

fn icon_png(dir: &str, icon: &str) -> String {
    let p = format!("/usr/share/kos/icons/{}/{}.png", dir, icon);
    if Path::new(&p).is_file() {
        p
    } else {
        format!("/usr/share/kos/icons/{}/app.png", dir)
    }
}

fn item_meta(key: &str) -> (String, String) {
    if let Some(id) = key.strip_prefix("app:") {
        if let Some(text) = app_desktop(id) {
            let mut name = app_field(&text, "Name");
            if name.is_empty() {
                name = id.to_string();
            }
            let mut icon = app_field(&text, "Icon");
            if icon.is_empty() {
                icon = "app".to_string();
            }
            return (name, icon);
        }
        return (id.to_string(), "app".to_string());
    }
    if let Some(path) = key.strip_prefix("dir:") {
        return (basename(path), "folder".to_string());
    }
    if let Some(path) = key.strip_prefix("file:") {
        let name = basename(path);
        let icon = file_icon(&name).to_string();
        return (name, icon);
    }
    (key.to_string(), "app".to_string())
}

fn shortcuts_conf() -> Option<String> {
    for p in [
        "/persist/kos-shortcuts.conf",
        "/run/kos/kos-shortcuts.conf",
        "/etc/kos/shortcuts.conf",
    ] {
        if let Ok(text) = fs::read_to_string(p) {
            return Some(text);
        }
    }
    None
}

fn read_desktop_keys() -> Vec<String> {
    let mut value = String::new();
    let mut have = false;
    if let Some(text) = shortcuts_conf() {
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                if k.trim() == "desktop" {
                    value = v.trim().to_string();
                    have = true;
                }
            }
        }
    }
    if !have {
        value = "app:term,app:files,app:web,app:settings".to_string();
    }
    let mut keys = Vec::new();
    for part in value.split(',') {
        let key = part.trim();
        if key.is_empty() {
            continue;
        }
        if let Some(id) = key.strip_prefix("app:") {
            if app_visible(id) {
                keys.push(key.to_string());
            }
        } else if let Some(path) = key.strip_prefix("dir:") {
            if Path::new(path).is_dir() {
                keys.push(key.to_string());
            }
        } else if let Some(path) = key.strip_prefix("file:") {
            if Path::new(path).is_file() {
                keys.push(key.to_string());
            }
        }
    }
    keys
}

fn desktop_conf_paths() -> [&'static str; 2] {
    ["/persist/kos-desktop.conf", "/run/kos/kos-desktop.conf"]
}

fn read_positions() -> HashMap<String, (i32, i32)> {
    let mut map = HashMap::new();
    for p in desktop_conf_paths() {
        if let Ok(text) = fs::read_to_string(p) {
            for line in text.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                if let Some((k, v)) = line.rsplit_once('=') {
                    if let Some((xs, ys)) = v.split_once(',') {
                        if let (Ok(x), Ok(y)) = (xs.trim().parse::<i32>(), ys.trim().parse::<i32>()) {
                            map.insert(k.trim().to_string(), (x, y));
                        }
                    }
                }
            }
            break;
        }
    }
    map
}

fn persist_mounted() -> bool {
    fs::read_to_string("/proc/mounts")
        .map(|m| m.lines().any(|l| l.split_whitespace().nth(1) == Some("/persist")))
        .unwrap_or(false)
}

fn save_positions(items: &[Item]) {
    let mut map = read_positions();
    for it in items {
        map.insert(it.key.clone(), (it.x, it.y));
    }
    let mut lines: Vec<String> = map
        .iter()
        .map(|(k, (x, y))| format!("{}={},{}", k, x, y))
        .collect();
    lines.sort();
    let content = lines.join("
") + "
";
    let mut done = false;
    if persist_mounted() {
        let tmp = "/persist/kos-desktop.conf.tmp";
        if fs::write(tmp, content.as_bytes()).is_ok() && fs::rename(tmp, "/persist/kos-desktop.conf").is_ok() {
            done = true;
        } else {
            let _ = fs::remove_file(tmp);
        }
    }
    if !done {
        let _ = fs::create_dir_all("/run/kos");
        let tmp = "/run/kos/kos-desktop.conf.tmp";
        if fs::write(tmp, content.as_bytes()).is_ok() {
            let _ = fs::rename(tmp, "/run/kos/kos-desktop.conf");
        }
    }
}

fn clamp_items(items: &mut [Item], sw: i32, sh: i32) {
    let min_x = SIDEBAR_W + 4;
    let max_x = (sw - CELL_W - 4).max(min_x);
    let min_y = TOP_H + 4;
    let max_y = (sh - BOTTOM_H - CELL_H - 4).max(min_y);
    for it in items.iter_mut() {
        it.x = it.x.clamp(min_x, max_x);
        it.y = it.y.clamp(min_y, max_y);
    }
}

#[derive(Clone)]
struct Item {
    key: String,
    name: String,
    icon: String,
    x: i32,
    y: i32,
}

fn auto_pos(idx: usize) -> (i32, i32) {
    let rows = 6usize;
    let col = (idx / rows) as i32;
    let row = (idx % rows) as i32;
    (
        SIDEBAR_W + 24 + col * 112,
        TOP_H + 24 + row * 108,
    )
}

fn load_items() -> Vec<Item> {
    let keys = read_desktop_keys();
    let pos = read_positions();
    let mut items = Vec::new();
    for (idx, key) in keys.iter().enumerate() {
        let (name, icon) = item_meta(key);
        let (x, y) = pos.get(key).copied().unwrap_or_else(|| auto_pos(idx));
        items.push(Item {
            key: key.clone(),
            name,
            icon,
            x,
            y,
        });
    }
    items
}

#[derive(Clone)]
struct Info {
    hostname: String,
    kernel: String,
    mem_used: u64,
    mem_total: u64,
    load: String,
    uptime: String,
    persist: bool,
}

fn read_ip() -> String {
    match Command::new("/usr/bin/kos-ip").output() {
        Ok(out) => {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if s.is_empty() { "offline".to_string() } else { s }
        }
        Err(_) => "offline".to_string(),
    }
}

fn read_info() -> Info {
    let mut hostname = read_trim("/proc/sys/kernel/hostname");
    if hostname.is_empty() {
        hostname = read_trim("/etc/hostname");
    }
    if hostname.is_empty() {
        hostname = "kos".to_string();
    }
    let mut kernel = read_trim("/proc/sys/kernel/osrelease");
    if kernel.is_empty() {
        kernel = "kOS".to_string();
    }
    let mut mem_total = 0u64;
    let mut mem_avail = 0u64;
    if let Ok(text) = fs::read_to_string("/proc/meminfo") {
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("MemTotal:") {
                mem_total = rest.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0);
            } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
                mem_avail = rest.split_whitespace().next().and_then(|v| v.parse().ok()).unwrap_or(0);
            }
        }
    }
    let (mem_total_mb, mem_used_mb) = if mem_total > 0 {
        let total = mem_total / 1024;
        let avail = mem_avail.min(mem_total) / 1024;
        (total, total.saturating_sub(avail))
    } else {
        (0, 0)
    };
    let load = fs::read_to_string("/proc/loadavg")
        .ok()
        .and_then(|s| s.split_whitespace().next().map(|v| v.to_string()))
        .unwrap_or_else(|| "0.00".to_string());
    let uptime = fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|s| s.split_whitespace().next().and_then(|v| v.parse::<f64>().ok()))
        .map(|secs| {
            let s = secs as u64;
            format!("{} ч {} мин", s / 3600, (s % 3600) / 60)
        })
        .unwrap_or_else(|| "0 ч 0 мин".to_string());
    let persist = fs::read_to_string("/proc/mounts")
        .map(|s| s.lines().any(|l| l.split_whitespace().nth(1) == Some("/persist")))
        .unwrap_or(false);
    Info {
        hostname,
        kernel,
        mem_used: mem_used_mb,
        mem_total: mem_total_mb,
        load,
        uptime,
        persist,
    }
}

// --- меню ---------------------------------------------------------------------
#[derive(Clone)]
enum Action {
    Open(String),
    Remove(String),
    AddApp(String),
    Reset,
}

#[derive(Clone)]
struct Entry {
    label: String,
    icon: Option<String>,
    action: Action,
    enabled: bool,
}

struct Menu {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    title: String,
    entries: Vec<Entry>,
    hover: Option<usize>,
    row_h: i32,
    head_h: i32,
}

fn trunc(s: &str, n: usize) -> String {
    let v: Vec<char> = s.chars().collect();
    if v.len() <= n {
        s.to_string()
    } else {
        let mut t: String = v[..n.saturating_sub(2)].iter().collect();
        t.push_str("..");
        t
    }
}

fn text_width(font: *mut c_void, text: &str) -> i32 {
    if font.is_null() {
        return 0;
    }
    let ctext = match CString::new(text) {
        Ok(c) => c,
        Err(_) => return 0,
    };
    let mut w = 0;
    let mut h = 0;
    unsafe {
        TTF_SizeUTF8(font, ctext.as_ptr(), &mut w, &mut h);
    }
    w
}

fn make_menu(
    title: String,
    entries: Vec<Entry>,
    mx: i32,
    my: i32,
    font: *mut c_void,
    sw: i32,
    sh: i32,
) -> Menu {
    let head_h = 30;
    let row_h = 30;
    let pad = 6;
    let mut width = text_width(font, &title) + 28;
    for e in &entries {
        let mut ew = text_width(font, &e.label) + 20;
        if e.icon.is_some() {
            ew += 32;
        } else {
            ew += 6;
        }
        if ew + 16 > width {
            width = ew + 16;
        }
    }
    if width < 190 {
        width = 190;
    }
    let height = head_h + entries.len() as i32 * row_h + pad;
    let mut x = mx;
    let mut y = my;
    if x + width > sw - 8 {
        x = sw - width - 8;
    }
    if y + height > sh - 8 {
        y = sh - height - 8;
    }
    if x < 8 {
        x = 8;
    }
    if y < 8 {
        y = 8;
    }
    Menu {
        x,
        y,
        w: width,
        h: height,
        title,
        entries,
        hover: None,
        row_h,
        head_h,
    }
}

fn menu_hit(menu: &Menu, mx: i32, my: i32) -> Option<usize> {
    if mx < menu.x || mx > menu.x + menu.w || my < menu.y || my > menu.y + menu.h {
        return None;
    }
    if my < menu.y + menu.head_h {
        return None;
    }
    let idx = ((my - (menu.y + menu.head_h)) / menu.row_h) as usize;
    if idx < menu.entries.len() && menu.entries[idx].enabled {
        Some(idx)
    } else {
        None
    }
}

fn open_item_menu(item: &Item, mx: i32, my: i32, font: *mut c_void, sw: i32, sh: i32) -> Menu {
    let entries = vec![
        Entry {
            label: "Открыть".to_string(),
            icon: Some(item.icon.clone()),
            action: Action::Open(item.key.clone()),
            enabled: true,
        },
        Entry {
            label: "Убрать с рабочего стола".to_string(),
            icon: Some("trash".to_string()),
            action: Action::Remove(item.key.clone()),
            enabled: true,
        },
    ];
    make_menu(item.name.clone(), entries, mx, my, font, sw, sh)
}

fn open_add_menu(items: &[Item], mx: i32, my: i32, font: *mut c_void, sw: i32, sh: i32) -> Menu {
    let existing: HashSet<&str> = items.iter().map(|i| i.key.as_str()).collect();
    let mut apps: Vec<(String, String, String)> = Vec::new();
    if let Ok(rd) = fs::read_dir("/usr/share/kos/apps") {
        for ent in rd.flatten() {
            let fname = ent.file_name().to_string_lossy().to_string();
            if let Some(id) = fname.strip_suffix(".desktop") {
                if !app_visible(id) {
                    continue;
                }
                let key = format!("app:{}", id);
                if existing.contains(key.as_str()) {
                    continue;
                }
                let (name, icon) = item_meta(&key);
                apps.push((name, id.to_string(), icon));
            }
        }
    }
    apps.sort_by(|a, b| a.0.cmp(&b.0));
    let mut entries: Vec<Entry> = apps
        .into_iter()
        .map(|(name, id, icon)| Entry {
            label: name,
            icon: Some(icon),
            action: Action::AddApp(id),
            enabled: true,
        })
        .collect();
    if entries.is_empty() {
        entries.push(Entry {
            label: "Все программы уже на столе".to_string(),
            icon: None,
            action: Action::Reset,
            enabled: false,
        });
    }
    entries.push(Entry {
        label: "Сбросить ярлыки".to_string(),
        icon: Some("settings".to_string()),
        action: Action::Reset,
        enabled: true,
    });
    make_menu("Добавить на стол".to_string(), entries, mx, my, font, sw, sh)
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

fn text_tex(
    renderer: *mut c_void,
    font: *mut c_void,
    text: &str,
    color: Rgb,
) -> Option<(*mut c_void, i32, i32)> {
    if font.is_null() {
        return None;
    }
    let ctext = CString::new(text).ok()?;
    let col = SdlColor {
        r: color.0,
        g: color.1,
        b: color.2,
        a: 255,
    };
    unsafe {
        let surf = TTF_RenderUTF8_Blended(font, ctext.as_ptr(), col);
        if surf.is_null() {
            return None;
        }
        let tex = SDL_CreateTextureFromSurface(renderer, surf);
        SDL_FreeSurface(surf);
        if tex.is_null() {
            return None;
        }
        let mut w = 0;
        let mut h = 0;
        SDL_QueryTexture(tex, ptr::null_mut(), ptr::null_mut(), &mut w, &mut h);
        Some((tex, w, h))
    }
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
    let mut width = 0;
    unsafe {
        if let Some(sh) = shadow {
            if let Some((tex, tw, th)) = text_tex(renderer, font, text, sh) {
                let dst = SdlRect { x: x + 2, y: y + 2, w: tw, h: th };
                SDL_RenderCopy(renderer, tex, ptr::null(), &dst);
                SDL_DestroyTexture(tex);
            }
        }
        if let Some((tex, tw, th)) = text_tex(renderer, font, text, color) {
            let dst = SdlRect { x, y, w: tw, h: th };
            SDL_RenderCopy(renderer, tex, ptr::null(), &dst);
            SDL_DestroyTexture(tex);
            width = tw;
        }
    }
    width
}

fn draw_text_centered(
    renderer: *mut c_void,
    font: *mut c_void,
    text: &str,
    cx: i32,
    y: i32,
    color: Rgb,
    shadow: Option<Rgb>,
) -> i32 {
    let w = text_width(font, text);
    draw_text(renderer, font, text, cx - w / 2, y, color, shadow);
    w
}

fn draw_panel(renderer: *mut c_void, x: i32, y: i32, w: i32, h: i32, t: &Theme) {
    fill(renderer, x + 4, y + 4, w, h, t.bg_deep, 150);
    fill(renderer, x, y, w, h, t.panel, 255);
    frame(renderer, x, y, w, h, t.border, 255, 2);
    fill(renderer, x + 2, y + 2, w - 4, 1, t.panel_alt, 255);
}

fn wrap_label(name: &str) -> Vec<String> {
    let maxc = 10usize;
    let chars: Vec<char> = name.chars().collect();
    if chars.len() <= maxc {
        return vec![name.to_string()];
    }
    let mut lines: Vec<String> = Vec::new();
    let mut start = 0usize;
    while start < chars.len() && lines.len() < 2 {
        let end = (start + maxc).min(chars.len());
        let mut br = end;
        for i in (start..end).rev() {
            if chars[i] == ' ' {
                br = i;
                break;
            }
        }
        let seg: String = chars[start..br].iter().collect();
        lines.push(seg);
        start = if br < chars.len() && chars[br] == ' ' { br + 1 } else { br };
        if br == start && br == end {
            break;
        }
    }
    if start < chars.len() {
        if let Some(last) = lines.last_mut() {
            let mut l: Vec<char> = last.chars().collect();
            if l.len() >= 2 {
                l.truncate(l.len() - 2);
            }
            let mut s: String = l.into_iter().collect();
            s.push_str("..");
            *last = s;
        }
    }
    lines
}

fn draw_item(
    renderer: *mut c_void,
    fonts: &Fonts,
    icons: &mut Icons,
    t: &Theme,
    it: &Item,
    selected: bool,
    hovered: bool,
) {
    if selected || hovered {
        fill(renderer, it.x - 2, it.y - 2, CELL_W + 4, CELL_H + 4, t.panel, 130);
        let c = if selected { t.accent } else { t.border_hi };
        frame(renderer, it.x - 2, it.y - 2, CELL_W + 4, CELL_H + 4, c, 220, 2);
    }
    let icon_path = icon_png("48", &it.icon);
    icons.draw(renderer, &icon_path, it.x + (CELL_W - ICON) / 2, it.y, ICON);
    let lines = wrap_label(&it.name);
    for (i, line) in lines.iter().enumerate() {
        draw_text_centered(
            renderer,
            fonts.f20,
            line,
            it.x + CELL_W / 2,
            it.y + 54 + i as i32 * 20,
            t.text_bright,
            Some(t.bg_deep),
        );
    }
}

fn draw_menu(
    renderer: *mut c_void,
    fonts: &Fonts,
    icons: &mut Icons,
    t: &Theme,
    m: &Menu,
) {
    draw_panel(renderer, m.x, m.y, m.w, m.h, t);
    draw_text(renderer, fonts.f20, &m.title, m.x + 12, m.y + 5, t.accent2, None);
    fill(renderer, m.x + 6, m.y + m.head_h - 5, m.w - 12, 2, t.border, 255);
    for (i, e) in m.entries.iter().enumerate() {
        let ry = m.y + m.head_h + i as i32 * m.row_h;
        if m.hover == Some(i) && e.enabled {
            fill(renderer, m.x + 4, ry, m.w - 8, m.row_h - 2, t.panel_alt, 255);
            frame(renderer, m.x + 4, ry, m.w - 8, m.row_h - 2, t.border_hi, 255, 1);
        }
        let tx = if let Some(icon) = &e.icon {
            let path = icon_png("24", icon);
            icons.draw(renderer, &path, m.x + 10, ry + 2, 24);
            m.x + 42
        } else {
            m.x + 12
        };
        let col = if e.enabled { t.text } else { t.dim };
        draw_text(renderer, fonts.f20, &e.label, tx, ry + 4, col, None);
    }
}

fn draw_all(
    renderer: *mut c_void,
    sw: i32,
    sh: i32,
    fonts: &Fonts,
    t: &Theme,
    wallpaper: &Wallpaper,
    icons: &mut Icons,
    items: &[Item],
    info: &Info,
    ip: &str,
    selected: Option<usize>,
    hovered: Option<usize>,
    drag_idx: Option<usize>,
    menu: Option<&Menu>,
) {
    set_color(renderer, t.bg, 255);
    unsafe {
        SDL_RenderClear(renderer);
    }
    wallpaper.draw(renderer, sw, sh);

    let right_x = sw - CARD_MARGIN - CARD_W;
    let center_x = (SIDEBAR_W + right_x) / 2;

    // Кружка, название и цитата.
    let cup_path = "/usr/share/kos/icons/64/cup.png";
    icons.draw(renderer, cup_path, center_x - 32, TOP_H + 68, 64);
    draw_text_centered(renderer, fonts.f40, "kOS", center_x, TOP_H + 148, t.text_bright, Some(t.bg_deep));
    draw_text_centered(
        renderer,
        fonts.f20,
        "Всё ещё кипяток.",
        center_x,
        TOP_H + 202,
        t.muted,
        Some(t.bg_deep),
    );
    let os_line = format!("KipyatochekOS {}", kos_version());
    draw_text_centered(
        renderer,
        fonts.f20,
        &os_line,
        center_x,
        TOP_H + 230,
        t.accent,
        Some(t.bg_deep),
    );

    // Карточка системы справа сверху.
    let fx = right_x;
    let fy = TOP_H + 24;
    draw_panel(renderer, fx, fy, CARD_W, 200, t);
    let card_title = format!("kOS {}", kos_version());
    draw_text(renderer, fonts.f20, &card_title, fx + 14, fy + 8, t.accent2, None);
    let lines = [
        format!("Хост: {}", trunc(&info.hostname, 21)),
        format!("Ядро: {}", trunc(&info.kernel, 21)),
        format!("Тема: {}", t.phase_ru()),
        format!("Экран: {}x{}", sw, sh),
        format!("Сеть: {}", trunc(ip, 21)),
        format!("Диск: {}", if info.persist { "/persist" } else { "live" }),
    ];
    for (i, line) in lines.iter().enumerate() {
        draw_text(renderer, fonts.f20, line, fx + 14, fy + 36 + i as i32 * 22, t.text, None);
    }
    draw_text(renderer, fonts.f20, "Всё ещё кипяток.", fx + 14, fy + 36 + 6 * 22, t.muted, None);

    // Системный монитор справа снизу.
    let sy = fy + 200 + 16;
    draw_panel(renderer, fx, sy, CARD_W, 156, t);
    draw_text(renderer, fonts.f20, "Система", fx + 14, sy + 8, t.accent2, None);
    draw_text(renderer, fonts.f20, &format!("ЦП: {}", trunc(&info.load, 20)), fx + 14, sy + 34, t.text, None);
    draw_text(
        renderer,
        fonts.f20,
        &format!("Память: {} / {} МБ", info.mem_used, info.mem_total),
        fx + 14,
        sy + 56,
        t.text,
        None,
    );
    let bar_x = fx + 14;
    let bar_y = sy + 82;
    let bar_w = CARD_W - 28;
    fill(renderer, bar_x, bar_y, bar_w, 12, t.bg_deep, 255);
    let pct = if info.mem_total > 0 {
        ((info.mem_used * 100) / info.mem_total).min(100)
    } else {
        0
    };
    let fill_w = (bar_w - 4) * pct as i32 / 100;
    if fill_w > 0 {
        fill(renderer, bar_x + 2, bar_y + 2, fill_w, 8, t.accent, 255);
    }
    frame(renderer, bar_x, bar_y, bar_w, 12, t.border, 255, 2);
    draw_text(renderer, fonts.f20, &format!("В работе: {}", info.uptime), fx + 14, sy + 102, t.text, None);
    draw_text(renderer, fonts.f20, &format!("Занято: {}%", pct), fx + 14, sy + 124, t.muted, None);

    // Ярлыки рабочего стола.
    for (i, it) in items.iter().enumerate() {
        if drag_idx == Some(i) {
            continue;
        }
        draw_item(
            renderer,
            fonts,
            icons,
            t,
            it,
            selected == Some(i),
            hovered == Some(i),
        );
    }
    if let Some(i) = drag_idx {
        if let Some(it) = items.get(i) {
            draw_item(renderer, fonts, icons, t, it, true, true);
        }
    }

    if let Some(m) = menu {
        draw_menu(renderer, fonts, icons, t, m);
    }
}

// --- действия -----------------------------------------------------------------
fn launch_key(key: &str) -> Option<std::process::Child> {
    if let Some(id) = key.strip_prefix("app:") {
        Command::new("/usr/bin/kos-launch").arg(id).spawn().ok()
    } else if let Some(p) = key.strip_prefix("dir:") {
        Command::new("/usr/bin/kos-open").arg(p).spawn().ok()
    } else if let Some(p) = key.strip_prefix("file:") {
        Command::new("/usr/bin/kos-open").arg(p).spawn().ok()
    } else {
        None
    }
}

fn reap_children(children: &mut Vec<std::process::Child>) {
    let mut i = 0;
    while i < children.len() {
        match children[i].try_wait() {
            Ok(Some(_)) | Err(_) => {
                children.remove(i);
            }
            Ok(None) => i += 1,
        }
    }
}

fn run_action(action: Action, children: &mut Vec<std::process::Child>) {
    match action {
        Action::Open(key) => {
            if let Some(c) = launch_key(&key) {
                children.push(c);
            }
        }
        Action::Remove(key) => {
            let _ = Command::new("/usr/bin/kos-shortcuts")
                .args(["remove", "desktop", &key])
                .status();
        }
        Action::AddApp(id) => {
            let key = format!("app:{}", id);
            let _ = Command::new("/usr/bin/kos-shortcuts")
                .args(["add", "desktop", &key])
                .status();
        }
        Action::Reset => {
            let _ = Command::new("/usr/bin/kos-shortcuts").arg("reset").status();
        }
    }
}

fn hit_item(items: &[Item], mx: i32, my: i32) -> Option<usize> {
    for (i, it) in items.iter().enumerate().rev() {
        if mx >= it.x && mx <= it.x + CELL_W && my >= it.y && my <= it.y + CELL_H {
            return Some(i);
        }
    }
    None
}

struct Drag {
    idx: usize,
    off_x: i32,
    off_y: i32,
    start_x: i32,
    start_y: i32,
    moved: bool,
}

fn mtime_of(paths: &[&str]) -> Vec<Option<std::time::SystemTime>> {
    paths
        .iter()
        .map(|p| fs::metadata(p).ok().and_then(|m| m.modified().ok()))
        .collect()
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
    unsafe {
        if SDL_InitSubSystem(SDL_INIT_VIDEO | SDL_INIT_EVENTS) != 0 {
            eprintln!("kos-desktop: SDL_Init: {}", sdl_error());
            return;
        }
        let _ = IMG_Init(IMG_INIT_PNG);
    }
    let fonts = Fonts::open();

    let title = match CString::new("kOS Desktop") {
        Ok(c) => c,
        Err(_) => return,
    };
    let window = unsafe {
        SDL_CreateWindow(
            title.as_ptr(),
            SDL_WINDOWPOS_UNDEFINED,
            SDL_WINDOWPOS_UNDEFINED,
            1280,
            800,
            SDL_WINDOW_SHOWN | SDL_WINDOW_RESIZABLE,
        )
    };
    if window.is_null() {
        eprintln!("kos-desktop: окно не создано: {}", sdl_error());
        return;
    }
    let renderer = unsafe { SDL_CreateRenderer(window, -1, SDL_RENDERER_SOFTWARE) };
    if renderer.is_null() {
        eprintln!("kos-desktop: рендерер не создан: {}", sdl_error());
        return;
    }
    unsafe {
        SDL_SetRenderDrawBlendMode(renderer, SDL_BLENDMODE_BLEND);
    }

    let mut sw = 1280;
    let mut sh = 800;
    unsafe {
        SDL_GetWindowSize(window, &mut sw, &mut sh);
    }

    let mut theme = load_theme();
    let mut items = load_items();
    let mut info = read_info();
    let mut ip = read_ip();
    let mut icons = Icons::new();
    let mut wallpaper = Wallpaper::new();
    wallpaper.load(renderer, &theme.wallpaper);

    let mut selected: Option<usize> = None;
    let mut hovered: Option<usize> = None;
    let mut drag: Option<Drag> = None;
    let mut last_click: Option<(usize, u32)> = None;
    let mut menu: Option<Menu> = None;
    let mut dirty = true;
    let mut running = true;
    let mut children: Vec<std::process::Child> = Vec::new();
    clamp_items(&mut items, sw, sh);

    let watch_paths = [
        "/run/kos/theme.env",
        "/persist/kos-shortcuts.conf",
        "/run/kos/kos-shortcuts.conf",
        "/etc/kos/shortcuts.conf",
        "/persist/kos-desktop.conf",
        "/run/kos/kos-desktop.conf",
        "/run/kos/doom",
        "/persist/doom",
        "/run/kos/solitaire",
        "/persist/solitaire",
    ];
    let mut last_mtimes = mtime_of(&watch_paths);
    let mut last_watch = Instant::now();
    let mut last_info = Instant::now();
    let mut last_ip = Instant::now();

    while running {
        let mut ev = EventBuf([0; 64]);
        unsafe {
            while SDL_PollEvent(ev.0.as_mut_ptr() as *mut c_void) != 0 {
                let et = buf_u32(&ev.0, 0);
                match et {
                    SDL_QUIT => running = false,
                    SDL_WINDOWEVENT => {
                        SDL_GetWindowSize(window, &mut sw, &mut sh);
                        clamp_items(&mut items, sw, sh);
                        dirty = true;
                    }
                    SDL_MOUSEMOTION => {
                        let mx = buf_i32(&ev.0, 20);
                        let my = buf_i32(&ev.0, 24);
                        if let Some(d) = drag.as_mut() {
                            let min_x = SIDEBAR_W + 4;
                            let max_x = (sw - CELL_W - 4).max(min_x);
                            let min_y = TOP_H + 4;
                            let max_y = (sh - BOTTOM_H - CELL_H - 4).max(min_y);
                            let nx = (mx - d.off_x).clamp(min_x, max_x);
                            let ny = (my - d.off_y).clamp(min_y, max_y);
                            if let Some(it) = items.get_mut(d.idx) {
                                if it.x != nx || it.y != ny {
                                    it.x = nx;
                                    it.y = ny;
                                    if (nx - d.start_x).abs() + (ny - d.start_y).abs() > 4 {
                                        d.moved = true;
                                    }
                                    dirty = true;
                                }
                            }
                        } else {
                            let hit = hit_item(&items, mx, my);
                            if hit != hovered {
                                hovered = hit;
                                dirty = true;
                            }
                            if let Some(m) = menu.as_mut() {
                                let h = menu_hit(m, mx, my);
                                if h != m.hover {
                                    m.hover = h;
                                    dirty = true;
                                }
                            }
                        }
                    }
                    SDL_MOUSEBUTTONDOWN => {
                        let button = ev.0[16];
                        let mx = buf_i32(&ev.0, 20);
                        let my = buf_i32(&ev.0, 24);
                        if button == 1 {
                            if let Some(m) = menu.take() {
                                if let Some(idx) = menu_hit(&m, mx, my) {
                                    let action = m.entries[idx].action.clone();
                                    run_action(action, &mut children);
                                    items = load_items();
                                    clamp_items(&mut items, sw, sh);
                                    selected = None;
                                }
                                dirty = true;
                            } else if let Some(idx) = hit_item(&items, mx, my) {
                                let now = SDL_GetTicks();
                                let mut dbl = false;
                                if let Some((li, t0)) = last_click {
                                    if li == idx && now.wrapping_sub(t0) < 450 {
                                        dbl = true;
                                    }
                                }
                                if dbl {
                                    last_click = None;
                                    let key = items[idx].key.clone();
                                    if let Some(c) = launch_key(&key) {
                                        children.push(c);
                                    }
                                } else {
                                    last_click = Some((idx, now));
                                    selected = Some(idx);
                                    let it = &items[idx];
                                    drag = Some(Drag {
                                        idx,
                                        off_x: mx - it.x,
                                        off_y: my - it.y,
                                        start_x: it.x,
                                        start_y: it.y,
                                        moved: false,
                                    });
                                }
                                dirty = true;
                            } else {
                                selected = None;
                                last_click = None;
                                dirty = true;
                            }
                        } else if button == 3 {
                            if menu.is_some() {
                                menu = None;
                                dirty = true;
                            } else if let Some(idx) = hit_item(&items, mx, my) {
                                menu = Some(open_item_menu(&items[idx], mx, my, fonts.f20, sw, sh));
                                selected = Some(idx);
                                dirty = true;
                            } else {
                                menu = Some(open_add_menu(&items, mx, my, fonts.f20, sw, sh));
                                dirty = true;
                            }
                        }
                    }
                    SDL_MOUSEBUTTONUP => {
                        let button = ev.0[16];
                        if button == 1 {
                            if let Some(d) = drag.take() {
                                if d.moved {
                                    save_positions(&items);
                                }
                                dirty = true;
                            }
                        }
                    }
                    SDL_KEYDOWN => {
                        let sym = buf_i32(&ev.0, 20);
                        if sym == SDLK_ESCAPE {
                            menu = None;
                            drag = None;
                            selected = None;
                            dirty = true;
                        } else if sym == SDLK_RETURN {
                            if let Some(i) = selected {
                                if let Some(it) = items.get(i) {
                                    let key = it.key.clone();
                                    if let Some(c) = launch_key(&key) {
                                        children.push(c);
                                    }
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        if !children.is_empty() {
            reap_children(&mut children);
        }

        if last_watch.elapsed() > Duration::from_millis(400) {
            last_watch = Instant::now();
            let now = mtime_of(&watch_paths);
            if now != last_mtimes {
                let old_wall = theme.wallpaper.clone();
                theme = load_theme();
                if theme.wallpaper != old_wall {
                    wallpaper.load(renderer, &theme.wallpaper);
                }
                if drag.is_none() {
                    last_mtimes = now;
                    items = load_items();
                    clamp_items(&mut items, sw, sh);
                    if let Some(sel) = selected {
                        if sel >= items.len() {
                            selected = None;
                        }
                    }
                    hovered = None;
                }
                dirty = true;
            }
        }
        if last_info.elapsed() > Duration::from_millis(1500) {
            last_info = Instant::now();
            let new_info = read_info();
            let changed = new_info.hostname != info.hostname
                || new_info.kernel != info.kernel
                || new_info.mem_used != info.mem_used
                || new_info.mem_total != info.mem_total
                || new_info.load != info.load
                || new_info.uptime != info.uptime
                || new_info.persist != info.persist;
            info = new_info;
            if changed {
                dirty = true;
            }
        }
        if last_ip.elapsed() > Duration::from_millis(10000) {
            last_ip = Instant::now();
            let new_ip = read_ip();
            if new_ip != ip {
                ip = new_ip;
                dirty = true;
            }
        }

        if dirty {
            draw_all(
                renderer,
                sw,
                sh,
                &fonts,
                &theme,
                &wallpaper,
                &mut icons,
                &items,
                &info,
                &ip,
                selected,
                hovered,
                drag.as_ref().map(|d| d.idx),
                menu.as_ref(),
            );
            unsafe {
                SDL_RenderPresent(renderer);
            }
            dirty = false;
        }
        unsafe {
            SDL_Delay(16);
        }
    }

    unsafe {
        SDL_DestroyRenderer(renderer);
        SDL_DestroyWindow(window);
        IMG_Quit();
        TTF_Quit();
        SDL_Quit();
    }
}
