// ==============================================================================
// kOS Menu — пиксельное меню приложений (Rust + SDL2, musl)
// ==============================================================================
// Окно SDL2 (app_id=kos-menu) поверх рабочего стола: шапка с кружкой и «kOS»,
// сетка видимых приложений из /usr/share/kos/apps в две колонки, цветные
// пиксельные иконки 24px (с запасной app.png) и шрифт kOS Pixel 20/30px.
// Цвета — из /run/kos/theme.env (дневная палитра по умолчанию, как у
// kos-desktop).
//
// Мышь: наведение, клик и колесо — выбор и запуск через /usr/bin/kos-launch
// <id>. Клавиатура: стрелки/WASD, Enter, Esc, 1..9 — быстрый запуск по номеру.
// Меню закрывается по Esc, клику вне пунктов и потере фокуса; процесс
// завершается, чтобы kos-menu-toggle мог открыть окно заново.
// ==============================================================================

use std::collections::{HashMap, HashSet};
use std::ffi::{c_char, c_int, c_void, CStr, CString, OsString};
use std::fs;
use std::process::{Command, Stdio};
use std::ptr;
use std::time::{Duration, Instant};

const WIN_W: i32 = 340;
const WIN_H: i32 = 420;

const ICON_SIZE: i32 = 24;
const HEADER_H: i32 = 46;
const FOOTER_H: i32 = 30;
const MARGIN_X: i32 = 8;
const COL_GAP: i32 = 6;
const ROW_GAP: i32 = 6;
const TILE_MIN_H: i32 = 50;
const TILE_MAX_H: i32 = 70;

const APPS_DIR: &str = "/usr/share/kos/apps";
const ICONS_DIR: &str = "/usr/share/kos/icons/24";
const FONT_PIXEL: &str = "/usr/share/fonts/kos/kos-pixel.ttf";
const THEME_ENV: &str = "/run/kos/theme.env";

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
const SDL_WINDOWEVENT_FOCUS_LOST: u8 = 13;
const SDL_WINDOWEVENT_CLOSE: u8 = 14;

const SDLK_RETURN: i32 = 13;
const SDLK_ESCAPE: i32 = 27;
const SDLK_KP_ENTER: i32 = 0x4000_0058;
const SDLK_RIGHT: i32 = 0x4000_004F;
const SDLK_LEFT: i32 = 0x4000_0050;
const SDLK_DOWN: i32 = 0x4000_0051;
const SDLK_UP: i32 = 0x4000_0052;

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

fn parse_night(v: &str) -> Option<bool> {
    let v = unquote(v);
    match v.to_ascii_lowercase().as_str() {
        "true" | "yes" | "on" => Some(true),
        "false" | "no" | "off" => Some(false),
        _ => v.parse::<i32>().ok().map(|n| n >= 500),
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
                "KOS_NIGHT" => if let Some(n) = parse_night(v) { t.night = n },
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

// --- реестр приложений --------------------------------------------------------
#[derive(Clone)]
struct App {
    id: String,
    name: String,
    icon: String,
}

fn read_trim(path: &str) -> String {
    fs::read_to_string(path)
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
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

fn valid_flag_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

fn requires_ok(req: &str) -> bool {
    match req {
        "doom" => Command::new("/usr/bin/kos-doom-enabled")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false),
        other => {
            if !valid_flag_name(other) {
                return false;
            }
            read_trim(&format!("/run/kos/{}", other)) == "on"
                || read_trim(&format!("/persist/{}", other)) == "on"
        }
    }
}


fn kos_lang() -> String {
    for p in ["/persist/kos-lang.conf", "/run/kos/kos-lang.conf"] {
        if let Ok(t) = fs::read_to_string(p) {
            for line in t.lines() {
                if let Some(v) = line.trim().strip_prefix("KOS_LANG=") {
                    let v = v.trim().trim_matches(|c| c == '"' || c == '\'');
                    if v == "en" || v == "ru" {
                        return v.to_string();
                    }
                }
            }
        }
    }
    if let Ok(v) = std::env::var("KOS_LANG") {
        if v == "en" || v == "ru" {
            return v;
        }
    }
    String::from("ru")
}

fn app_name(text: &str, id: &str) -> String {
    let key = format!("Name[{}]", kos_lang());
    let mut name = app_field(text, &key);
    if name.is_empty() {
        name = app_field(text, "Name");
    }
    if name.is_empty() {
        name = id.to_string();
    }
    name
}

fn load_apps() -> Vec<App> {
    let mut apps = Vec::new();
    if let Ok(rd) = fs::read_dir(APPS_DIR) {
        for ent in rd.flatten() {
            let fname = ent.file_name().to_string_lossy().to_string();
            let id = match fname.strip_suffix(".desktop") {
                Some(s) => s.to_string(),
                None => continue,
            };
            if id.is_empty()
                || !id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            {
                continue;
            }
            let text = match fs::read_to_string(ent.path()) {
                Ok(t) => t,
                Err(_) => continue,
            };
            match app_field(&text, "Hidden").to_ascii_lowercase().as_str() {
                "true" | "1" | "yes" => continue,
                _ => {}
            }
            let req = app_field(&text, "Requires");
            if !req.is_empty() && !requires_ok(&req) {
                continue;
            }
            let name = app_name(&text, &id);
            let mut icon = app_field(&text, "Icon");
            if icon.is_empty() {
                icon = "app".to_string();
            }
            apps.push(App { id, name, icon });
        }
    }
    apps.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.id.cmp(&b.id))
    });
    apps
}

fn launch_app(id: &str) {
    let mut child = match Command::new("/usr/bin/kos-launch").arg(id).spawn() {
        Ok(c) => c,
        Err(_) => return,
    };
    let deadline = Instant::now() + Duration::from_millis(500);
    loop {
        match child.try_wait() {
            Ok(Some(_)) | Err(_) => break,
            Ok(None) => {
                if Instant::now() >= deadline {
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
}

// --- шрифты и иконки ----------------------------------------------------------
struct Fonts {
    f20: *mut c_void,
    f30: *mut c_void,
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
        let mut f30 = ptr::null_mut();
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
            f30 = open_first(&pixel, 30);
            if f30.is_null() {
                f30 = open_first(&fallback, 24);
            }
        }
        Fonts { f20, f30, inited }
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        unsafe {
            if !self.f20.is_null() {
                TTF_CloseFont(self.f20);
            }
            if !self.f30.is_null() {
                TTF_CloseFont(self.f30);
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

    fn draw_path(
        &mut self,
        renderer: *mut c_void,
        path: &str,
        x: i32,
        y: i32,
        size: i32,
    ) -> bool {
        if let Some(tex) = self.get(renderer, path) {
            let dst = SdlRect {
                x,
                y,
                w: size,
                h: size,
            };
            unsafe {
                SDL_RenderCopy(renderer, tex, ptr::null(), &dst);
            }
            true
        } else {
            false
        }
    }

    fn draw(&mut self, renderer: *mut c_void, icon: &str, x: i32, y: i32, size: i32) {
        let name = sanitize_icon(icon);
        let path = format!("{}/{}.png", ICONS_DIR, name);
        if self.draw_path(renderer, &path, x, y, size) {
            return;
        }
        if name != "app" {
            let fallback = format!("{}/app.png", ICONS_DIR);
            self.draw_path(renderer, &fallback, x, y, size);
        }
    }
}

impl Drop for Icons {
    fn drop(&mut self) {
        for (_, tex) in self.textures.drain() {
            if !tex.is_null() {
                unsafe { SDL_DestroyTexture(tex) };
            }
        }
    }
}

// --- раскладка ----------------------------------------------------------------
struct Layout {
    tile_w: i32,
    tile_h: i32,
    x0: i32,
    y0: i32,
    rows: i32,
}

fn compute_layout(sw: i32, sh: i32, n: usize) -> Layout {
    let rows = if n == 0 { 1 } else { ((n + 1) / 2) as i32 };
    let top = 2 + HEADER_H + 2 + 4;
    let bottom = sh - (FOOTER_H + 4);
    let avail_h = (bottom - top).max(0);
    let tile_w = ((sw - MARGIN_X * 2 - COL_GAP) / 2).max(80);
    let mut tile_h = (avail_h - ROW_GAP * (rows - 1)) / rows;
    if tile_h > TILE_MAX_H {
        tile_h = TILE_MAX_H;
    }
    if tile_h < TILE_MIN_H {
        tile_h = TILE_MIN_H;
    }
    let grid_h = rows * tile_h + ROW_GAP * (rows - 1);
    let y0 = top + (avail_h - grid_h).max(0) / 2;
    Layout {
        tile_w,
        tile_h,
        x0: MARGIN_X,
        y0,
        rows,
    }
}

fn cell_rect(l: &Layout, idx: usize) -> (i32, i32, i32, i32) {
    let col = (idx % 2) as i32;
    let row = (idx / 2) as i32;
    let x = l.x0 + col * (l.tile_w + COL_GAP);
    let y = l.y0 + row * (l.tile_h + ROW_GAP);
    (x, y, l.tile_w, l.tile_h)
}

fn hit_test(l: &Layout, n: usize, mx: i32, my: i32) -> Option<usize> {
    if n == 0 || mx < l.x0 || my < l.y0 {
        return None;
    }
    let col = if mx < l.x0 + l.tile_w {
        0
    } else if mx >= l.x0 + l.tile_w + COL_GAP && mx < l.x0 + l.tile_w * 2 + COL_GAP {
        1
    } else {
        return None;
    };
    let step_y = l.tile_h + ROW_GAP;
    let dy = my - l.y0;
    let row = dy / step_y;
    if row < 0 || row >= l.rows {
        return None;
    }
    if dy % step_y >= l.tile_h {
        return None;
    }
    let idx = (row * 2 + col) as usize;
    if idx < n {
        Some(idx)
    } else {
        None
    }
}

fn move_selection(sel: Option<usize>, n: usize, dx: i32, dy: i32) -> Option<usize> {
    if n == 0 {
        return None;
    }
    let i = match sel {
        Some(i) if i < n => i,
        _ => return if dx > 0 || dy > 0 { Some(0) } else { Some(n - 1) },
    };
    let mut ni = i as i32;
    if dx != 0 {
        ni = (ni + dx).clamp(0, n as i32 - 1);
    }
    if dy != 0 {
        let target = i as i32 + dy * 2;
        if target >= 0 && target < n as i32 {
            ni = target;
        }
    }
    Some(ni as usize)
}

fn nav_key(sym: i32) -> Option<(i32, i32)> {
    let ch = char::from_u32(sym as u32);
    if sym == SDLK_UP || matches!(ch, Some('w' | 'W' | 'ц' | 'Ц')) {
        return Some((0, -1));
    }
    if sym == SDLK_DOWN || matches!(ch, Some('s' | 'S' | 'ы' | 'Ы')) {
        return Some((0, 1));
    }
    if sym == SDLK_LEFT || matches!(ch, Some('a' | 'A' | 'ф' | 'Ф')) {
        return Some((-1, 0));
    }
    if sym == SDLK_RIGHT || matches!(ch, Some('d' | 'D' | 'в' | 'В')) {
        return Some((1, 0));
    }
    None
}

fn digit_of(sym: i32) -> Option<usize> {
    if (49..=57).contains(&sym) {
        return Some((sym - 48) as usize);
    }
    if (0x4000_0059..=0x4000_0061).contains(&sym) {
        return Some((sym - 0x4000_0058) as usize);
    }
    None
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

fn fit_text(font: *mut c_void, text: &str, max_w: i32) -> String {
    if max_w <= 0 || font.is_null() {
        return String::new();
    }
    if text_width(font, text) <= max_w {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut n = chars.len().saturating_sub(1);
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
                    let dst = SdlRect {
                        x: x + 2,
                        y: y + 2,
                        w,
                        h,
                    };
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

fn draw_text_centered(
    renderer: *mut c_void,
    font: *mut c_void,
    text: &str,
    cx: i32,
    y: i32,
    color: Rgb,
) {
    let w = text_width(font, text);
    draw_text(renderer, font, text, cx - w / 2, y, color, None);
}

fn draw_ui(
    renderer: *mut c_void,
    sw: i32,
    sh: i32,
    t: &Theme,
    fonts: &Fonts,
    icons: &mut Icons,
    apps: &[App],
    selected: Option<usize>,
    l: &Layout,
) {
    // Панель в стиле kos-desktop: фон, рамка, верхний блик и нижняя тень.
    set_color(renderer, t.bg, 255);
    unsafe {
        SDL_RenderClear(renderer);
    }
    fill(renderer, 0, 0, sw, sh, t.panel, 255);
    fill(renderer, 2, 2, sw - 4, 1, t.panel_alt, 255);
    let shadow_a = if t.night { 200 } else { 140 };
    fill(renderer, 2, sh - 5, sw - 4, 3, t.bg_deep, shadow_a);
    frame(renderer, 0, 0, sw, sh, t.border, 255, 2);

    // Шапка: кружка, «kOS» и подпись «· меню».
    let title_x = 10 + ICON_SIZE + 8;
    icons.draw(
        renderer,
        "cup",
        10,
        2 + (HEADER_H - ICON_SIZE) / 2,
        ICON_SIZE,
    );
    let title_y = 2 + (HEADER_H - 30) / 2;
    let title_w = draw_text(
        renderer,
        fonts.f30,
        "kOS",
        title_x,
        title_y,
        t.accent2,
        Some(t.bg_deep),
    );
    draw_text(
        renderer,
        fonts.f20,
        "· меню",
        title_x + title_w + 4,
        title_y + 8,
        t.dim,
        None,
    );
    fill(renderer, 10, 2 + HEADER_H, sw - 20, 2, t.border, 255);

    // Подвал с подсказками.
    let sep_y = sh - FOOTER_H;
    fill(renderer, 10, sep_y, sw - 20, 2, t.border, 255);
    let foot_y = sep_y + 2 + (FOOTER_H - 2 - 20) / 2;
    let hints = ["↑↓ выбор", "Enter", "Esc закрыть"];
    let gap = 8;
    let widths: Vec<i32> = hints.iter().map(|s| text_width(fonts.f20, s)).collect();
    let total: i32 = widths.iter().sum::<i32>() + gap * (hints.len() as i32 - 1);
    let mut hx = ((sw - total) / 2).max(8);
    for (s, w) in hints.iter().zip(widths.iter()) {
        if hx + w > sw - 8 {
            break;
        }
        draw_text(renderer, fonts.f20, s, hx, foot_y, t.muted, None);
        hx += w + gap;
    }

    if apps.is_empty() {
        let top = 2 + HEADER_H + 2 + 4;
        let bottom = sh - (FOOTER_H + 4);
        draw_text_centered(
            renderer,
            fonts.f20,
            "Нет приложений",
            sw / 2,
            top + (bottom - top) / 2 - 10,
            t.muted,
        );
        return;
    }

    for (i, app) in apps.iter().enumerate() {
        let (tx, ty, tw, th) = cell_rect(l, i);
        let sel = selected == Some(i);
        if sel {
            fill(renderer, tx, ty, tw, th, t.panel_alt, 255);
            frame(renderer, tx, ty, tw, th, t.border_hi, 255, 2);
            fill(renderer, tx + 4, ty + th - 4, tw - 8, 2, t.accent, 255);
        }

        let block_h = ICON_SIZE + 2 + 20;
        let by = ty + (th - block_h) / 2;
        icons.draw(
            renderer,
            &app.icon,
            tx + (tw - ICON_SIZE) / 2,
            by,
            ICON_SIZE,
        );

        let label = fit_text(fonts.f20, &app.name, tw - 12);
        let lw = text_width(fonts.f20, &label);
        let label_col = if sel { t.text_bright } else { t.text };
        draw_text(
            renderer,
            fonts.f20,
            &label,
            tx + (tw - lw) / 2,
            by + ICON_SIZE + 2,
            label_col,
            None,
        );

        if i < 9 {
            let num = (i + 1).to_string();
            let nw = text_width(fonts.f20, &num);
            let num_col = if sel { t.accent2 } else { t.muted };
            draw_text(
                renderer,
                fonts.f20,
                &num,
                tx + tw - 8 - nw,
                ty + 4,
                num_col,
                None,
            );
        }
    }
}

fn mtime_of(path: &str) -> Option<std::time::SystemTime> {
    fs::metadata(path).ok().and_then(|m| m.modified().ok())
}

const SDL_ENV_KEYS: [&str; 4] = [
    "SDL_VIDEODRIVER",
    "SDL_APP_NAME",
    "SDL_VIDEO_WAYLAND_WMCLASS",
    "SDL_VIDEO_X11_WMCLASS",
];

fn save_sdl_env() -> Vec<(&'static str, Option<OsString>)> {
    SDL_ENV_KEYS
        .iter()
        .map(|k| (*k, std::env::var_os(k)))
        .collect()
}

fn restore_sdl_env(saved: &[(&'static str, Option<OsString>)]) {
    for (k, v) in saved {
        match v {
            Some(val) => std::env::set_var(k, val),
            None => std::env::remove_var(k),
        }
    }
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

fn run(saved_env: &[(&'static str, Option<OsString>)]) -> Result<(), String> {
    // Имя приложения для Wayland (app_id окна в Sway) и X11.
    for (k, v) in [
        ("SDL_APP_NAME", "kos-menu"),
        ("SDL_VIDEO_WAYLAND_WMCLASS", "kos-menu"),
        ("SDL_VIDEO_X11_WMCLASS", "kos-menu"),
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

    let title = CString::new("kOS Menu").map_err(|_| "неверный заголовок окна".to_string())?;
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
    restore_sdl_env(saved_env);

    let apps = load_apps();
    let mut layout = compute_layout(sw, sh, apps.len());
    let mut theme = load_theme();
    let mut icons = Icons::new();
    let mut selected: Option<usize> = None;
    let mut dirty = true;
    let mut running = true;
    let mut last_theme_mtime = mtime_of(THEME_ENV);
    let mut last_theme_check = Instant::now();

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
                            SDL_WINDOWEVENT_FOCUS_LOST | SDL_WINDOWEVENT_CLOSE => {
                                running = false;
                            }
                            SDL_WINDOWEVENT_SIZE_CHANGED | SDL_WINDOWEVENT_RESIZED => {
                                SDL_GetWindowSize(window, &mut sw, &mut sh);
                                if sw <= 0 || sh <= 0 {
                                    sw = WIN_W;
                                    sh = WIN_H;
                                }
                                layout = compute_layout(sw, sh, apps.len());
                                dirty = true;
                            }
                            SDL_WINDOWEVENT_EXPOSED => {
                                dirty = true;
                            }
                            _ => {}
                        }
                    }
                    SDL_MOUSEMOTION => {
                        let mx = buf_i32(&ev.0, 20);
                        let my = buf_i32(&ev.0, 24);
                        let hit = hit_test(&layout, apps.len(), mx, my);
                        if hit != selected {
                            selected = hit;
                            dirty = true;
                        }
                    }
                    SDL_MOUSEBUTTONDOWN => {
                        let button = ev.0[16];
                        let mx = buf_i32(&ev.0, 20);
                        let my = buf_i32(&ev.0, 24);
                        if button == 1 {
                            if let Some(i) = hit_test(&layout, apps.len(), mx, my) {
                                if let Some(app) = apps.get(i) {
                                    launch_app(&app.id);
                                }
                            }
                            running = false;
                        } else if button == 3 {
                            running = false;
                        }
                    }
                    SDL_MOUSEWHEEL => {
                        let dy = buf_i32(&ev.0, 20);
                        if dy != 0 {
                            let step = if dy > 0 { -1 } else { 1 };
                            let next = move_selection(selected, apps.len(), 0, step);
                            if next != selected {
                                selected = next;
                                dirty = true;
                            }
                        }
                    }
                    SDL_KEYDOWN => {
                        let sym = buf_i32(&ev.0, 20);
                        match sym {
                            SDLK_ESCAPE => running = false,
                            SDLK_RETURN | SDLK_KP_ENTER => {
                                if let Some(app) = selected.and_then(|i| apps.get(i)) {
                                    launch_app(&app.id);
                                    running = false;
                                }
                            }
                            _ => {
                                if let Some(d) = digit_of(sym) {
                                    if let Some(app) = apps.get(d - 1) {
                                        launch_app(&app.id);
                                        running = false;
                                    }
                                } else if let Some((dx, dy)) = nav_key(sym) {
                                    selected = move_selection(selected, apps.len(), dx, dy);
                                    dirty = true;
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        if last_theme_check.elapsed() > Duration::from_millis(500) {
            last_theme_check = Instant::now();
            let m = mtime_of(THEME_ENV);
            if m != last_theme_mtime {
                last_theme_mtime = m;
                theme = load_theme();
                dirty = true;
            }
        }

        if dirty {
            draw_ui(
                renderer,
                sw,
                sh,
                &theme,
                &fonts,
                &mut icons,
                &apps,
                selected,
                &layout,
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

    Ok(())
}

fn main() {
    if std::env::args().skip(1).any(|a| a == "-h" || a == "--help") {
        println!("kos-menu-pixel — пиксельное меню приложений (SDL2)");
        println!("Управление: стрелки/WASD/мышь — выбор, Enter/ЛКМ/1..9 — запуск, Esc/ПКМ — закрыть");
        return;
    }
    // В kOS окно рисует Wayland (Sway). Если драйвер не задан, выбираем по
    // окружению. SDL_VIDEO_WAYLAND_WMCLASS (и SDL_APP_NAME для sdl2-compat)
    // задают app_id=kos-menu для Sway. Исходное окружение вернём после
    // создания окна, чтобы запущенные приложения не унаследовали kos-menu.
    let saved_env = save_sdl_env();
    if std::env::var_os("SDL_VIDEODRIVER").is_none()
        && std::env::var_os("WAYLAND_DISPLAY").is_some()
    {
        std::env::set_var("SDL_VIDEODRIVER", "wayland");
    }
    std::env::set_var("SDL_APP_NAME", "kos-menu");
    std::env::set_var("SDL_VIDEO_WAYLAND_WMCLASS", "kos-menu");
    std::env::set_var("SDL_VIDEO_X11_WMCLASS", "kos-menu");

    if let Err(e) = run(&saved_env) {
        eprintln!("kos-menu: {}", e);
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_field_reads_trimmed_values_and_skips_comments() {
        let text = "# comment\n[Desktop Entry]\nName = kOS Files \nIcon=files\nHidden=true\n";
        assert_eq!(app_field(text, "Name"), "kOS Files");
        assert_eq!(app_field(text, "Icon"), "files");
        assert_eq!(app_field(text, "Hidden"), "true");
        assert_eq!(app_field(text, "Missing"), "");
    }

    #[test]
    fn sanitize_icon_rejects_path_traversal() {
        assert_eq!(sanitize_icon("files"), "files");
        assert_eq!(sanitize_icon("app-2_x"), "app-2_x");
        assert_eq!(sanitize_icon("../secret"), "app");
        assert_eq!(sanitize_icon("a/b"), "app");
        assert_eq!(sanitize_icon("a.png"), "app");
        assert_eq!(sanitize_icon(""), "app");
    }

    #[test]
    fn flag_names_are_restricted() {
        assert!(valid_flag_name("doom"));
        assert!(valid_flag_name("solitaire-2_x"));
        assert!(!valid_flag_name(""));
        assert!(!valid_flag_name("../doom"));
        assert!(!valid_flag_name("a b"));
        assert!(!valid_flag_name("a/b"));
    }

    #[test]
    fn theme_parsing_supports_quotes_and_night_threshold() {
        let t = parse_theme(
            "KOS_BG=\"#010203\"\nKOS_ACCENT='#a0b0c0'\nKOS_NIGHT=700\nKOS_MUTED=bad\n",
        );
        assert_eq!(t.bg, (1, 2, 3));
        assert_eq!(t.accent, (0xa0, 0xb0, 0xc0));
        assert!(t.night);
        assert_eq!(t.muted, Theme::default().muted);
        assert!(!parse_theme("KOS_NIGHT=499").night);
        assert!(parse_theme("KOS_NIGHT=true").night);
        assert_eq!(parse_hex("\"#ffffff\""), Some((255, 255, 255)));
        assert_eq!(parse_hex("#12345"), None);
    }

    #[test]
    fn layout_centers_tiles_and_fits_default_apps() {
        let l = compute_layout(340, 420, 10);
        assert_eq!(l.rows, 5);
        assert!(l.tile_h >= TILE_MIN_H && l.tile_h <= TILE_MAX_H);
        assert!(l.y0 >= 2 + HEADER_H + 2 + 4);
        let (x0, y0, w, h) = cell_rect(&l, 0);
        assert_eq!((x0, y0), (MARGIN_X, l.y0));
        assert_eq!((w, h), (l.tile_w, l.tile_h));
        let (x1, y1, _, _) = cell_rect(&l, 1);
        assert_eq!(x1, MARGIN_X + l.tile_w + COL_GAP);
        assert_eq!(y1, l.y0);
        let (x2, y2, _, _) = cell_rect(&l, 2);
        assert_eq!(x2, MARGIN_X);
        assert_eq!(y2, l.y0 + l.tile_h + ROW_GAP);
    }

    #[test]
    fn empty_menu_layout_has_one_row_and_no_crash() {
        let l = compute_layout(340, 420, 0);
        assert_eq!(l.rows, 1);
        assert!(hit_test(&l, 0, 20, 60).is_none());
    }

    #[test]
    fn hit_test_checks_tiles_and_gaps() {
        let l = compute_layout(340, 420, 10);
        let (x, y, w, h) = cell_rect(&l, 0);
        assert_eq!(hit_test(&l, 10, x + 1, y + 1), Some(0));
        assert_eq!(hit_test(&l, 10, x + w - 1, y + h - 1), Some(0));
        let (x1, y1, _, _) = cell_rect(&l, 1);
        assert_eq!(hit_test(&l, 10, x1 + 1, y1 + 1), Some(1));
        assert_eq!(hit_test(&l, 10, x + w + COL_GAP / 2, y + 1), None);
        assert_eq!(hit_test(&l, 10, x, y + h + ROW_GAP / 2), None);
        assert_eq!(hit_test(&l, 10, x, y - 1), None);
        assert_eq!(hit_test(&l, 10, x - 1, y), None);
        let (xl, yl, _, _) = cell_rect(&l, 9);
        assert_eq!(hit_test(&l, 10, xl + 1, yl + 1), Some(9));
        assert_eq!(hit_test(&l, 9, xl + 1, yl + 1), None);
    }

    #[test]
    fn move_selection_handles_edges_and_axis_moves() {
        assert_eq!(move_selection(None, 0, 1, 0), None);
        assert_eq!(move_selection(None, 5, 1, 0), Some(0));
        assert_eq!(move_selection(None, 5, 0, -1), Some(4));
        assert_eq!(move_selection(None, 5, -1, 0), Some(4));
        assert_eq!(move_selection(Some(0), 5, 1, 0), Some(1));
        assert_eq!(move_selection(Some(4), 5, 1, 0), Some(4));
        assert_eq!(move_selection(Some(0), 5, 0, 1), Some(2));
        assert_eq!(move_selection(Some(3), 5, 0, -1), Some(1));
        assert_eq!(move_selection(Some(4), 5, 0, 1), Some(4));
        assert_eq!(move_selection(Some(5), 5, 0, 1), Some(0));
    }

    #[test]
    fn keyboard_navigation_maps_arrows_wasd_and_russian_layout() {
        assert_eq!(nav_key(SDLK_UP), Some((0, -1)));
        assert_eq!(nav_key('w' as i32), Some((0, -1)));
        assert_eq!(nav_key('ц' as i32), Some((0, -1)));
        assert_eq!(nav_key('S' as i32), Some((0, 1)));
        assert_eq!(nav_key('ы' as i32), Some((0, 1)));
        assert_eq!(nav_key('a' as i32), Some((-1, 0)));
        assert_eq!(nav_key('ф' as i32), Some((-1, 0)));
        assert_eq!(nav_key('d' as i32), Some((1, 0)));
        assert_eq!(nav_key('в' as i32), Some((1, 0)));
        assert_eq!(nav_key('x' as i32), None);
    }

    #[test]
    fn digits_map_regular_and_keypad_without_zero() {
        assert_eq!(digit_of('1' as i32), Some(1));
        assert_eq!(digit_of('9' as i32), Some(9));
        assert_eq!(digit_of('0' as i32), None);
        assert_eq!(digit_of(0x4000_0059), Some(1));
        assert_eq!(digit_of(0x4000_0061), Some(9));
        assert_eq!(digit_of(0x4000_0058), None);
    }
}
