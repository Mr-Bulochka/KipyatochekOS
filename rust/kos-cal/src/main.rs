// ==============================================================================
// kOS Calendar — пиксельный календарь (Rust + SDL2, musl)
// ==============================================================================
// Окно SDL2 (app_id=kos-cal-pixel, 420x380, без рамки): шапка с иконкой
// calendar.png 24px и месяцем/годом по-русски шрифтом kOS Pixel 40px, сетка
// Пн..Вс и числа 20px. Сегодняшнее число подсвечено акцентом, выходные —
// акцентным цветом. Цвета — из /run/kos/theme.env (дневная палитра по
// умолчанию), тема обновляется на лету.
//
// Мышь: «<» и «>» переключают месяц, «Сегодня» возвращает текущий месяц.
// Клавиатура: стрелки — месяц, Home/T — сегодня, Esc/q — выход.
// Окно закрывается по потере фокуса (как kos-menu); KOS_CAL_PERSIST=1 или
// аргумент --persist оставляют окно открытым (календарь-виджет на столе).
// ==============================================================================

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::fs;
use std::path::Path;
use std::process::Command;
use std::ptr;
use std::time::{Duration, Instant};

const WIN_W: i32 = 420;
const WIN_H: i32 = 380;

const ICON_CALENDAR: &str = "/usr/share/kos/icons/24/calendar.png";
const ICON_FALLBACK: &str = "/usr/share/kos/icons/24/app.png";
const FONT_PIXEL: &str = "/usr/share/fonts/kos/kos-pixel.ttf";
const THEME_ENV: &str = "/run/kos/theme.env";

const MONTHS: [&str; 12] = [
    "Январь", "Февраль", "Март", "Апрель", "Май", "Июнь",
    "Июль", "Август", "Сентябрь", "Октябрь", "Ноябрь", "Декабрь",
];
const WEEKDAYS: [&str; 7] = ["Пн", "Вт", "Ср", "Чт", "Пт", "Сб", "Вс"];
const HINT: &str = "← → месяц · Esc/q выход";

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

const SDL_WINDOWEVENT_EXPOSED: u8 = 3;
const SDL_WINDOWEVENT_RESIZED: u8 = 5;
const SDL_WINDOWEVENT_SIZE_CHANGED: u8 = 6;
const SDL_WINDOWEVENT_FOCUS_GAINED: u8 = 12;
const SDL_WINDOWEVENT_FOCUS_LOST: u8 = 13;
const SDL_WINDOWEVENT_CLOSE: u8 = 14;

const SDLK_ESCAPE: i32 = 27;
const SDLK_Q_LOWER: i32 = 113;
const SDLK_Q_UPPER: i32 = 81;
const SDLK_T_LOWER: i32 = 116;
const SDLK_T_UPPER: i32 = 84;
const SDLK_RIGHT: i32 = 0x4000_004F;
const SDLK_LEFT: i32 = 0x4000_0050;
const SDLK_DOWN: i32 = 0x4000_0051;
const SDLK_UP: i32 = 0x4000_0052;
const SDLK_HOME: i32 = 0x4000_004A;
const SDLK_PAGEUP: i32 = 0x4000_004B;
const SDLK_PAGEDOWN: i32 = 0x4000_004E;
const SDLK_CYR_YO_LOWER: i32 = 0x0439; // й
const SDLK_CYR_YO_UPPER: i32 = 0x0419; // Й
const SDLK_CYR_E_LOWER: i32 = 0x0435; // е
const SDLK_CYR_E_UPPER: i32 = 0x0415; // Е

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
    timezone: String,
}

impl Default for Theme {
    fn default() -> Theme {
        Theme {
            bg: (0x0d, 0x09, 0x06),
            bg_deep: (0x08, 0x05, 0x03),
            panel: (0x1a, 0x11, 0x0b),
            panel_alt: (0x13, 0x0d, 0x08),
            border: (0x3a, 0x28, 0x19),
            border_hi: (0x58, 0x3f, 0x2a),
            accent: (0xe0, 0xa9, 0x7a),
            accent2: (0xe7, 0xbc, 0x97),
            text: (0xea, 0xdc, 0xcb),
            text_bright: (0xf1, 0xe8, 0xdd),
            muted: (0xa6, 0x92, 0x7e),
            dim: (0x61, 0x54, 0x48),
            night: false,
            timezone: String::new(),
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
                "KOS_TIMEZONE" => t.timezone = unquote(v).to_string(),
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

// --- календарная арифметика ---------------------------------------------------
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Today {
    y: i32,
    m: i32,
    d: i32,
    wd: i32, // 1=Пн .. 7=Вс (date +%u)
}

fn is_leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i32, m: i32) -> i32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => if is_leap(y) { 29 } else { 28 },
        _ => 30,
    }
}

// День недели первого числа месяца: 0=Пн .. 6=Вс (формула Сакамото).
fn weekday_first(y: i32, m: i32) -> i32 {
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let mm = m.clamp(1, 12);
    let yy = if mm < 3 { y - 1 } else { y };
    let w = (yy + yy / 4 - yy / 100 + yy / 400 + T[(mm - 1) as usize] + 1).rem_euclid(7);
    // Сакамото: 0=Вс .. 6=Сб -> 0=Пн .. 6=Вс
    (w + 6).rem_euclid(7)
}

fn month_first_wd(y: i32, m: i32, today: &Today) -> i32 {
    if y == today.y && m == today.m {
        // Для текущего месяца используем день недели из date +%u.
        (today.wd - 1 - (today.d - 1)).rem_euclid(7)
    } else {
        weekday_first(y, m)
    }
}

fn shift_month(y: i32, m: i32, delta: i32) -> (i32, i32) {
    let y = y.clamp(1, 9999);
    let m = m.clamp(1, 12);
    let idx = ((y - 1) * 12 + (m - 1))
        .saturating_add(delta)
        .clamp(0, 9999 * 12 - 1);
    (idx / 12 + 1, idx % 12 + 1)
}

fn parse_ymd(s: &str) -> Option<(i32, i32, i32)> {
    let mut it = s.trim().split('-');
    let y: i32 = it.next()?.parse().ok()?;
    let m: i32 = it.next()?.parse().ok()?;
    let d: i32 = it.next()?.parse().ok()?;
    if it.next().is_some() || !(1..=9999).contains(&y) || m < 1 || m > 12 {
        return None;
    }
    if d < 1 || d > days_in_month(y, m) {
        return None;
    }
    Some((y, m, d))
}

fn parse_offset(s: &str) -> Option<(u32, u32)> {
    if !s.is_ascii() {
        return None;
    }
    let (h, m) = if let Some((h, m)) = s.split_once(':') {
        (h, m)
    } else if s.len() == 4 {
        (&s[..2], &s[2..])
    } else {
        (s, "00")
    };
    let hh: u32 = h.parse().ok()?;
    let mm: u32 = m.parse().ok()?;
    if hh > 23 || mm > 59 {
        return None;
    }
    Some((hh, mm))
}

fn valid_zone_name(tz: &str) -> bool {
    !tz.is_empty()
        && !tz.starts_with('/')
        && !tz.contains("..")
        && tz
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '+' | '-' | '/'))
}

fn tz_env(tz: &str) -> Option<String> {
    let tz = unquote(tz);
    if tz.is_empty() || tz == "local" {
        return None;
    }
    if let Some(rest) = tz.strip_prefix('+') {
        return parse_offset(rest).map(|(h, m)| format!("UTC-{:02}:{:02}", h, m));
    }
    if let Some(rest) = tz.strip_prefix('-') {
        return parse_offset(rest).map(|(h, m)| format!("UTC+{:02}:{:02}", h, m));
    }
    if valid_zone_name(tz) {
        Some(tz.to_string())
    } else {
        None
    }
}

fn run_date(fmt: &str, tz: Option<&str>) -> Option<String> {
    let mut cmd = Command::new("date");
    cmd.arg(fmt);
    if let Some(z) = tz {
        cmd.env("TZ", z);
    }
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() { None } else { Some(s) }
}

fn date_output(fmt: &str, tz: &str) -> Option<String> {
    if let Some(z) = tz_env(tz) {
        if let Some(s) = run_date(fmt, Some(&z)) {
            return Some(s);
        }
    }
    run_date(fmt, None)
}

fn fallback_offset_secs(tz: &str) -> i64 {
    let tz = unquote(tz);
    if let Some(rest) = tz.strip_prefix('+') {
        parse_offset(rest)
            .map(|(h, m)| h as i64 * 3600 + m as i64 * 60)
            .unwrap_or(0)
    } else if let Some(rest) = tz.strip_prefix('-') {
        parse_offset(rest)
            .map(|(h, m)| -(h as i64 * 3600 + m as i64 * 60))
            .unwrap_or(0)
    } else {
        0
    }
}

fn today_from_unix(secs: i64, offset_secs: i64) -> Today {
    let days = secs.saturating_add(offset_secs).div_euclid(86400);
    // Гражданская дата из числа дней от 1970-01-01 (алгоритм Ховарда Хиннанта).
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    let wd0 = (days + 3).rem_euclid(7); // 1970-01-01 — четверг
    Today {
        y: y as i32,
        m: m as i32,
        d: d as i32,
        wd: (wd0 + 1) as i32,
    }
}

fn fallback_today(tz: &str) -> Today {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    today_from_unix(secs, fallback_offset_secs(tz))
}

fn parse_today_output(s: &str) -> Option<Today> {
    let mut it = s.split_whitespace();
    let (y, m, d) = parse_ymd(it.next()?)?;
    let wd_tok = it.next();
    if it.next().is_some() {
        return None;
    }
    let wd = wd_tok
        .and_then(|w| w.parse::<i32>().ok())
        .filter(|w| (1..=7).contains(w))
        .unwrap_or_else(|| (weekday_first(y, m) + d - 1).rem_euclid(7) + 1);
    Some(Today { y, m, d, wd })
}

fn read_today(tz: &str) -> Today {
    match date_output("+%Y-%m-%d %u", tz).and_then(|s| parse_today_output(&s)) {
        Some(today) => today,
        None => fallback_today(tz),
    }
}

fn apply_today(new_today: Today, today: &mut Today, view_y: &mut i32, view_m: &mut i32) -> bool {
    if new_today == *today {
        return false;
    }
    let followed = *view_y == today.y && *view_m == today.m;
    *today = new_today;
    if followed {
        *view_y = today.y;
        *view_m = today.m;
    }
    true
}

fn refresh_today(today: &mut Today, view_y: &mut i32, view_m: &mut i32, tz: &str) -> bool {
    apply_today(read_today(tz), today, view_y, view_m)
}

// --- шрифты и иконка ----------------------------------------------------------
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

struct Icon {
    tex: *mut c_void,
    failed: bool,
}

impl Icon {
    fn new() -> Icon {
        Icon {
            tex: ptr::null_mut(),
            failed: false,
        }
    }

    fn draw(&mut self, renderer: *mut c_void, x: i32, y: i32, size: i32) {
        if self.tex.is_null() && !self.failed {
            let path = if Path::new(ICON_CALENDAR).is_file() {
                ICON_CALENDAR
            } else {
                ICON_FALLBACK
            };
            if let Ok(cpath) = CString::new(path) {
                unsafe {
                    let surf = IMG_Load(cpath.as_ptr());
                    if !surf.is_null() {
                        let tex = SDL_CreateTextureFromSurface(renderer, surf);
                        SDL_FreeSurface(surf);
                        self.tex = tex;
                    }
                }
            }
            if self.tex.is_null() {
                self.failed = true;
            }
        }
        if !self.tex.is_null() {
            let dst = SdlRect { x, y, w: size, h: size };
            unsafe {
                SDL_RenderCopy(renderer, self.tex, ptr::null(), &dst);
            }
        }
    }
}

impl Drop for Icon {
    fn drop(&mut self) {
        if !self.tex.is_null() {
            unsafe {
                SDL_DestroyTexture(self.tex);
            }
            self.tex = ptr::null_mut();
        }
    }
}

// --- раскладка ----------------------------------------------------------------
#[derive(Clone, Copy, PartialEq, Eq)]
enum Button {
    Prev,
    Next,
    Today,
}

struct Layout {
    col_w: i32,
    grid_x: i32,
    cell_w: i32,
    grid_y: i32,
    row_h: i32,
    row_gap: i32,
    prev: SdlRect,
    next: SdlRect,
    today: SdlRect,
}

fn compute_layout(sw: i32, sh: i32, font20: *mut c_void) -> Layout {
    let margin = 14;
    let col_w = ((sw - margin * 2) / 7).max(24);
    let grid_x = (sw - col_w * 7) / 2;
    let cell_w = (col_w - 6).max(16);
    let grid_y = 130;
    let footer_sep_y = sh - 34;
    let row_gap = 4;
    let avail = (footer_sep_y - 4 - grid_y).max(6 * 20 + row_gap * 5);
    let row_h = ((avail - row_gap * 5) / 6).max(20);

    let nav_y = 68;
    let nav_h = 32;
    let arrow_w = 48;
    let prev = SdlRect {
        x: 12,
        y: nav_y,
        w: arrow_w,
        h: nav_h,
    };
    let next = SdlRect {
        x: sw - 12 - arrow_w,
        y: nav_y,
        w: arrow_w,
        h: nav_h,
    };
    let today_w = (text_width(font20, "Сегодня") + 40).max(96);
    let today = SdlRect {
        x: (sw - today_w) / 2,
        y: nav_y,
        w: today_w,
        h: nav_h,
    };

    Layout {
        col_w,
        grid_x,
        cell_w,
        grid_y,
        row_h,
        row_gap,
        prev,
        next,
        today,
    }
}

fn in_rect(r: SdlRect, x: i32, y: i32) -> bool {
    x >= r.x && y >= r.y && x < r.x + r.w && y < r.y + r.h
}

fn hit_button(l: &Layout, mx: i32, my: i32) -> Option<Button> {
    if in_rect(l.prev, mx, my) {
        Some(Button::Prev)
    } else if in_rect(l.next, mx, my) {
        Some(Button::Next)
    } else if in_rect(l.today, mx, my) {
        Some(Button::Today)
    } else {
        None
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
    let w = text_width(font, label);
    let ty = r.y + (r.h - 18) / 2;
    draw_text(renderer, font, label, r.x + (r.w - w) / 2, ty, col, None);
}

fn draw_ui(
    renderer: *mut c_void,
    sw: i32,
    sh: i32,
    t: &Theme,
    fonts: &Fonts,
    icon: &mut Icon,
    today: &Today,
    view_y: i32,
    view_m: i32,
    hover: Option<Button>,
    l: &Layout,
) {
    // Панель в стиле kos-menu/kos-desktop: фон, рамка, верхний блик, тень.
    set_color(renderer, t.bg, 255);
    unsafe {
        SDL_RenderClear(renderer);
    }
    fill(renderer, 0, 0, sw, sh, t.panel, 255);
    fill(renderer, 2, 2, sw - 4, 1, t.panel_alt, 255);
    let shadow_a = if t.night { 200 } else { 140 };
    fill(renderer, 2, sh - 5, sw - 4, 3, t.bg_deep, shadow_a);
    frame(renderer, 0, 0, sw, sh, t.border, 255, 2);

    // Шапка: иконка 24px и «Месяц Год» шрифтом 40px по центру.
    let month_idx = (view_m - 1).clamp(0, 11) as usize;
    let title = format!("{} {}", MONTHS[month_idx], view_y);
    let title_w = text_width(fonts.f40, &title);
    let icon_size = 24;
    let gap = 10;
    let total = if title_w > 0 {
        icon_size + gap + title_w
    } else {
        icon_size
    };
    let gx = ((sw - total) / 2).max(10);
    let header_mid = 2 + 30;
    icon.draw(renderer, gx, header_mid - icon_size / 2, icon_size);
    let title_y = header_mid - 18;
    draw_text(
        renderer,
        fonts.f40,
        &title,
        gx + icon_size + gap,
        title_y,
        t.accent,
        Some(t.bg_deep),
    );
    fill(renderer, 10, 62, sw - 20, 2, t.border, 255);

    // Кнопки навигации.
    let is_current = view_y == today.y && view_m == today.m;
    draw_button(renderer, fonts.f20, t, l.prev, "<", hover == Some(Button::Prev), false);
    draw_button(renderer, fonts.f20, t, l.next, ">", hover == Some(Button::Next), false);
    draw_button(
        renderer,
        fonts.f20,
        t,
        l.today,
        "Сегодня",
        hover == Some(Button::Today),
        !is_current,
    );

    // Дни недели: Пн..Вс, выходные — акцентным цветом.
    for (i, name) in WEEKDAYS.iter().enumerate() {
        let cx = l.grid_x + i as i32 * l.col_w + l.col_w / 2;
        let w = text_width(fonts.f20, name);
        let col = if i >= 5 { t.accent2 } else { t.muted };
        draw_text(renderer, fonts.f20, name, cx - w / 2, 107, col, None);
    }

    // Сетка чисел месяца.
    let days = days_in_month(view_y, view_m);
    let first = month_first_wd(view_y, view_m, today);
    for d in 1..=days {
        let idx = first + (d - 1);
        let col = idx % 7;
        let row = idx / 7;
        if row >= 6 {
            break;
        }
        let cell_x = l.grid_x + col * l.col_w + (l.col_w - l.cell_w) / 2;
        let cell_y = l.grid_y + row * (l.row_h + l.row_gap);
        let is_today = is_current && d == today.d;
        if is_today {
            fill(renderer, cell_x, cell_y, l.cell_w, l.row_h, t.accent, 255);
            frame(renderer, cell_x, cell_y, l.cell_w, l.row_h, t.accent2, 255, 2);
        }
        let num = d.to_string();
        let w = text_width(fonts.f20, &num);
        let num_col = if is_today {
            t.bg_deep
        } else if col >= 5 {
            t.accent2
        } else {
            t.text
        };
        let ty = cell_y + (l.row_h - 18) / 2;
        draw_text(renderer, fonts.f20, &num, cell_x + (l.cell_w - w) / 2, ty, num_col, None);
    }

    // Подвал с подсказкой по клавишам.
    let sep_y = sh - 34;
    fill(renderer, 10, sep_y, sw - 20, 2, t.border, 255);
    let hw = text_width(fonts.f20, HINT);
    draw_text(renderer, fonts.f20, HINT, (sw - hw) / 2, sh - 30, t.muted, None);
}

fn mtime_of(path: &str) -> Option<std::time::SystemTime> {
    fs::metadata(path).ok().and_then(|m| m.modified().ok())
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
    // Имя приложения для Wayland (app_id окна в Sway) и X11.
    for (k, v) in [
        ("SDL_APP_NAME", "kos-cal-pixel"),
        ("SDL_VIDEO_WAYLAND_WMCLASS", "kos-cal-pixel"),
        ("SDL_VIDEO_X11_WMCLASS", "kos-cal-pixel"),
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

    let title = CString::new("kOS Calendar").map_err(|_| "неверный заголовок окна".to_string())?;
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

    let mut theme = load_theme();
    let mut today = read_today(&theme.timezone);
    let mut view_y = today.y;
    let mut view_m = today.m;
    let mut layout = compute_layout(sw, sh, fonts.f20);
    let mut icon = Icon::new();
    let mut hover: Option<Button> = None;
    let mut dirty = true;
    let mut running = true;
    let mut had_focus = false;
    let mut focus_at: Option<Instant> = None;
    let mut last_theme_mtime = mtime_of(THEME_ENV);
    let mut last_theme_check = Instant::now();
    let mut last_date_check = Instant::now();
    let persist = std::env::var("KOS_CAL_PERSIST")
        .map(|v| matches!(v.trim(), "1" | "true" | "yes" | "on"))
        .unwrap_or(false)
        || std::env::args().any(|a| a == "--persist");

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
                            SDL_WINDOWEVENT_FOCUS_GAINED => {
                                had_focus = true;
                                focus_at = Some(Instant::now());
                            }
                            SDL_WINDOWEVENT_FOCUS_LOST => {
                                if !persist
                                    && had_focus
                                    && focus_at
                                        .map(|t| t.elapsed() > Duration::from_millis(350))
                                        .unwrap_or(false)
                                {
                                    running = false;
                                }
                            }
                            SDL_WINDOWEVENT_CLOSE => {
                                running = false;
                            }
                            SDL_WINDOWEVENT_SIZE_CHANGED | SDL_WINDOWEVENT_RESIZED => {
                                SDL_GetWindowSize(window, &mut sw, &mut sh);
                                if sw <= 0 || sh <= 0 {
                                    sw = WIN_W;
                                    sh = WIN_H;
                                }
                                layout = compute_layout(sw, sh, fonts.f20);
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
                        let hit = hit_button(&layout, mx, my);
                        if hit != hover {
                            hover = hit;
                            dirty = true;
                        }
                    }
                    SDL_MOUSEBUTTONDOWN => {
                        let button = ev.0[16];
                        let mx = buf_i32(&ev.0, 20);
                        let my = buf_i32(&ev.0, 24);
                        if button == 1 {
                            if let Some(b) = hit_button(&layout, mx, my) {
                                match b {
                                    Button::Prev => {
                                        let (ny, nm) = shift_month(view_y, view_m, -1);
                                        view_y = ny;
                                        view_m = nm;
                                        dirty = true;
                                    }
                                    Button::Next => {
                                        let (ny, nm) = shift_month(view_y, view_m, 1);
                                        view_y = ny;
                                        view_m = nm;
                                        dirty = true;
                                    }
                                    Button::Today => {
                                        if view_y != today.y || view_m != today.m {
                                            view_y = today.y;
                                            view_m = today.m;
                                        }
                                        dirty = true;
                                    }
                                }
                            }
                        }
                    }
                    SDL_KEYDOWN => {
                        let sym = buf_i32(&ev.0, 20);
                        match sym {
                            SDLK_ESCAPE
                            | SDLK_Q_LOWER
                            | SDLK_Q_UPPER
                            | SDLK_CYR_YO_LOWER
                            | SDLK_CYR_YO_UPPER => running = false,
                            SDLK_LEFT | SDLK_UP | SDLK_PAGEUP => {
                                let (ny, nm) = shift_month(view_y, view_m, -1);
                                view_y = ny;
                                view_m = nm;
                                dirty = true;
                            }
                            SDLK_RIGHT | SDLK_DOWN | SDLK_PAGEDOWN => {
                                let (ny, nm) = shift_month(view_y, view_m, 1);
                                view_y = ny;
                                view_m = nm;
                                dirty = true;
                            }
                            SDLK_HOME
                            | SDLK_T_LOWER
                            | SDLK_T_UPPER
                            | SDLK_CYR_E_LOWER
                            | SDLK_CYR_E_UPPER => {
                                if view_y != today.y || view_m != today.m {
                                    view_y = today.y;
                                    view_m = today.m;
                                }
                                dirty = true;
                            }
                            _ => {}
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
                refresh_today(&mut today, &mut view_y, &mut view_m, &theme.timezone);
                dirty = true;
            }
        }

        if last_date_check.elapsed() > Duration::from_millis(5000) {
            last_date_check = Instant::now();
            if refresh_today(&mut today, &mut view_y, &mut view_m, &theme.timezone) {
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
                &mut icon,
                &today,
                view_y,
                view_m,
                hover,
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
        println!("kos-cal-pixel — пиксельный календарь (SDL2)");
        println!("Использование: kos-cal-pixel [--persist]");
        return;
    }
    // В kOS окно рисует Wayland (Sway). Если драйвер не задан, выбираем по
    // окружению. SDL_APP_NAME задаёт app_id=kos-cal-pixel для Sway.
    if std::env::var_os("SDL_VIDEODRIVER").is_none()
        && std::env::var_os("WAYLAND_DISPLAY").is_some()
    {
        std::env::set_var("SDL_VIDEODRIVER", "wayland");
    }
    std::env::set_var("SDL_APP_NAME", "kos-cal-pixel");
    std::env::set_var("SDL_VIDEO_WAYLAND_WMCLASS", "kos-cal-pixel");
    std::env::set_var("SDL_VIDEO_X11_WMCLASS", "kos-cal-pixel");

    if let Err(e) = run() {
        eprintln!("kos-cal-pixel: {}", e);
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leap_years_and_month_lengths() {
        assert!(is_leap(2000));
        assert!(!is_leap(1900));
        assert!(is_leap(2024));
        assert!(!is_leap(2023));
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2023, 2), 28);
        assert_eq!(days_in_month(2026, 4), 30);
        assert_eq!(days_in_month(2026, 12), 31);
    }

    #[test]
    fn weekday_first_matches_known_dates() {
        // 0=Пн .. 6=Вс
        assert_eq!(weekday_first(1970, 1), 3);
        assert_eq!(weekday_first(2000, 1), 5);
        assert_eq!(weekday_first(2024, 2), 3);
        assert_eq!(weekday_first(2026, 12), 1);
    }

    #[test]
    fn month_first_wd_uses_today_weekday_for_current_month() {
        let today = Today { y: 2026, m: 12, d: 31, wd: 4 };
        assert_eq!(month_first_wd(2026, 12, &today), 1);
        assert_eq!(month_first_wd(2026, 12, &today), weekday_first(2026, 12));
        let other = Today { y: 2026, m: 12, d: 1, wd: 2 };
        assert_eq!(month_first_wd(2026, 12, &other), 1);
    }

    #[test]
    fn shift_month_wraps_and_clamps() {
        assert_eq!(shift_month(2026, 1, -1), (2025, 12));
        assert_eq!(shift_month(2026, 12, 1), (2027, 1));
        assert_eq!(shift_month(2026, 6, 13), (2027, 7));
        assert_eq!(shift_month(2026, 6, -13), (2025, 5));
        assert_eq!(shift_month(2026, 6, 0), (2026, 6));
        assert_eq!(shift_month(1, 1, -1), (1, 1));
        assert_eq!(shift_month(9999, 12, 1), (9999, 12));
    }

    #[test]
    fn parse_ymd_validates_calendar_and_bounds() {
        assert_eq!(parse_ymd("2026-12-31"), Some((2026, 12, 31)));
        assert_eq!(parse_ymd("2024-02-29"), Some((2024, 2, 29)));
        assert_eq!(parse_ymd("2023-02-29"), None);
        assert_eq!(parse_ymd("2026-13-01"), None);
        assert_eq!(parse_ymd("2026-00-01"), None);
        assert_eq!(parse_ymd("2026-12-00"), None);
        assert_eq!(parse_ymd("2026-12-32"), None);
        assert_eq!(parse_ymd("2026-12-31-1"), None);
        assert_eq!(parse_ymd("0-01-01"), None);
        assert_eq!(parse_ymd("10000-01-01"), None);
        assert_eq!(parse_ymd("not-a-date"), None);
    }

    #[test]
    fn parse_offset_handles_colon_compact_and_hour_only() {
        assert_eq!(parse_offset("05:00"), Some((5, 0)));
        assert_eq!(parse_offset("0530"), Some((5, 30)));
        assert_eq!(parse_offset("5"), Some((5, 0)));
        assert_eq!(parse_offset("23:59"), Some((23, 59)));
        assert_eq!(parse_offset("24:00"), None);
        assert_eq!(parse_offset("12:60"), None);
        assert_eq!(parse_offset("abc"), None);
        assert_eq!(parse_offset(""), None);
    }

    #[test]
    fn tz_env_converts_offsets_and_rejects_bad_names() {
        assert_eq!(tz_env(""), None);
        assert_eq!(tz_env("local"), None);
        assert_eq!(tz_env("+05:00"), Some("UTC-05:00".to_string()));
        assert_eq!(tz_env("-03:30"), Some("UTC+03:30".to_string()));
        assert_eq!(tz_env("Asia/Yekaterinburg"), Some("Asia/Yekaterinburg".to_string()));
        assert_eq!(tz_env("\"Europe/Moscow\""), Some("Europe/Moscow".to_string()));
        assert_eq!(tz_env("../etc/passwd"), None);
        assert_eq!(tz_env("/etc/localtime"), None);
        assert_eq!(tz_env("bad zone"), None);
    }

    #[test]
    fn theme_parsing_supports_quotes_and_defaults() {
        let t = parse_theme(
            "KOS_BG=\"#010203\"\nKOS_ACCENT='#a0b0c0'\nKOS_NIGHT=700\nKOS_TIMEZONE=\"+05:00\"\nKOS_DIM=zzzzzz\n",
        );
        assert_eq!(t.bg, (1, 2, 3));
        assert_eq!(t.accent, (0xa0, 0xb0, 0xc0));
        assert!(t.night);
        assert_eq!(t.timezone, "+05:00");
        assert_eq!(t.dim, Theme::default().dim);
        let day = parse_theme("KOS_NIGHT=499\n");
        assert!(!day.night);
    }

    #[test]
    fn parse_hex_handles_quotes_and_rejects_garbage() {
        assert_eq!(parse_hex("\"#0d0906\""), Some((0x0d, 0x09, 0x06)));
        assert_eq!(parse_hex("'#ffffff'"), Some((255, 255, 255)));
        assert_eq!(parse_hex("#12345"), None);
        assert_eq!(parse_hex("#gggggg"), None);
        assert_eq!(parse_hex("абвгдг"), None);
    }

    #[test]
    fn today_from_unix_matches_civil_calendar() {
        assert_eq!(today_from_unix(0, 0), Today { y: 1970, m: 1, d: 1, wd: 4 });
        assert_eq!(
            today_from_unix(951782400, 0),
            Today { y: 2000, m: 2, d: 29, wd: 2 }
        );
        assert_eq!(
            today_from_unix(1798675200, 0),
            Today { y: 2026, m: 12, d: 31, wd: 4 }
        );
        assert_eq!(
            today_from_unix(1798675200 + 20 * 3600, 5 * 3600),
            Today { y: 2027, m: 1, d: 1, wd: 5 }
        );
        assert_eq!(
            today_from_unix(1798675200, -3 * 3600),
            Today { y: 2026, m: 12, d: 30, wd: 3 }
        );
    }

    #[test]
    fn fallback_offset_parses_theme_timezone() {
        assert_eq!(fallback_offset_secs("+05:00"), 5 * 3600);
        assert_eq!(fallback_offset_secs("-03:30"), -(3 * 3600 + 30 * 60));
        assert_eq!(fallback_offset_secs("Asia/Yekaterinburg"), 0);
        assert_eq!(fallback_offset_secs("local"), 0);
    }

    #[test]
    fn parse_today_output_uses_date_and_weekday() {
        assert_eq!(
            parse_today_output("2026-12-31 4"),
            Some(Today { y: 2026, m: 12, d: 31, wd: 4 })
        );
        assert_eq!(
            parse_today_output("2026-12-31"),
            Some(Today { y: 2026, m: 12, d: 31, wd: 4 })
        );
        assert_eq!(
            parse_today_output("2026-12-31 bad"),
            Some(Today { y: 2026, m: 12, d: 31, wd: 4 })
        );
        assert_eq!(parse_today_output("2026-12-31 4 extra"), None);
        assert_eq!(parse_today_output("bad"), None);
        assert_eq!(parse_today_output(""), None);
    }

    #[test]
    fn apply_today_follows_current_month_only_when_viewing_it() {
        let old = Today { y: 2026, m: 12, d: 31, wd: 4 };
        let new = Today { y: 2027, m: 1, d: 1, wd: 5 };
        let mut today = old;
        let mut vy = 2026;
        let mut vm = 12;
        assert!(apply_today(new, &mut today, &mut vy, &mut vm));
        assert_eq!(today, new);
        assert_eq!((vy, vm), (2027, 1));

        let mut today = old;
        let mut vy = 2026;
        let mut vm = 10;
        assert!(apply_today(new, &mut today, &mut vy, &mut vm));
        assert_eq!((vy, vm), (2026, 10));

        let mut today = new;
        let mut vy = 2027;
        let mut vm = 1;
        assert!(!apply_today(new, &mut today, &mut vy, &mut vm));
        assert_eq!((vy, vm), (2027, 1));
    }
}
