// ==============================================================================
// kOS Panel — пиксельные меню верхней панели (Rust + SDL2, musl)
// ==============================================================================
// Одно приложение с режимами:
//   kos-panel-pixel power    меню питания (app_id=kos-power-pixel)
//   kos-panel-pixel net      Wi-Fi / NetworkManager (app_id=kos-net-pixel)
//   kos-panel-pixel lang     раскладка и язык (app_id=kos-lang-pixel)
//   kos-panel-pixel volume   громкость (app_id=kos-volume-pixel)
//
// Оформление — как у kos-cal-pixel/kos-menu-pixel: тёмная пиксельная палитра
// из /run/kos/theme.env, шрифт kOS Pixel, Nerd-иконки, кнопки с подсветкой.
// Мышь: клик по кнопкам/строкам/слайдеру. Клавиатура: цифры, стрелки, Enter,
// Esc, ввод пароля с физической клавиатуры (SDL keydown -> Unicode).
// ==============================================================================

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::ptr;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const FONT_PIXEL: &str = "/usr/share/fonts/kos/kos-pixel.ttf";
const FONT_ICON: &str = "/usr/share/fonts/cascadia-code-nerd/CaskaydiaCoveNerdFont-Regular.ttf";
const FONT_FALLBACK: &str = "/usr/share/fonts/dejavu/DejaVuSans.ttf";
const THEME_ENV: &str = "/run/kos/theme.env";
const POWER_LOG: &str = "/run/kos/kos-power.log";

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
const SDL_MOUSEBUTTONUP: u32 = 0x402;
const SDL_MOUSEWHEEL: u32 = 0x403;

const SDL_WINDOWEVENT_EXPOSED: u8 = 3;
const SDL_WINDOWEVENT_RESIZED: u8 = 5;
const SDL_WINDOWEVENT_SIZE_CHANGED: u8 = 6;
const SDL_WINDOWEVENT_FOCUS_GAINED: u8 = 12;
const SDL_WINDOWEVENT_FOCUS_LOST: u8 = 13;
const SDL_WINDOWEVENT_CLOSE: u8 = 14;

const SDLK_BACKSPACE: i32 = 8;
const SDLK_TAB: i32 = 9;
const SDLK_RETURN: i32 = 13;
const SDLK_ESCAPE: i32 = 27;
const SDLK_1: i32 = 49;
const SDLK_2: i32 = 50;
const SDLK_3: i32 = 51;
const SDLK_4: i32 = 52;
const SDLK_KP_ENTER: i32 = 0x4000_0058;
const SDLK_KP_1: i32 = 0x4000_0059;
const SDLK_KP_2: i32 = 0x4000_005A;
const SDLK_KP_3: i32 = 0x4000_005B;
const SDLK_KP_4: i32 = 0x4000_005C;
const SDLK_UP: i32 = 0x4000_0052;
const SDLK_DOWN: i32 = 0x4000_0051;
const SDLK_RIGHT: i32 = 0x4000_004F;
const SDLK_LEFT: i32 = 0x4000_0050;
const SDLK_R_LOWER: i32 = 114;
const SDLK_R_UPPER: i32 = 82;
const SDLK_M_LOWER: i32 = 109;
const SDLK_M_UPPER: i32 = 77;
const SDLK_Q_LOWER: i32 = 113;
const SDLK_Q_UPPER: i32 = 81;
const SDLK_CYR_YO_LOWER: i32 = 0x0439;
const SDLK_CYR_YO_UPPER: i32 = 0x0419;
const SDLK_CYR_KA_LOWER: i32 = 0x043A;
const SDLK_CYR_KA_UPPER: i32 = 0x041A;
const SDLK_CYR_O_LOWER: i32 = 0x043E;
const SDLK_CYR_O_UPPER: i32 = 0x041E;
const SDLK_CYR_SOFT_LOWER: i32 = 0x044C;
const SDLK_CYR_SOFT_UPPER: i32 = 0x042C;

const KMOD_LSHIFT: u16 = 0x0001;
const KMOD_RSHIFT: u16 = 0x0002;
const KMOD_CAPS: u16 = 0x2000;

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

    fn TTF_Init() -> c_int;
    fn TTF_OpenFont(path: *const c_char, ptsize: c_int) -> *mut c_void;
    fn TTF_RenderUTF8_Blended(font: *mut c_void, text: *const c_char, fg: SdlColor) -> *mut c_void;
    fn TTF_SizeUTF8(font: *mut c_void, text: *const c_char, w: *mut c_int, h: *mut c_int) -> c_int;
    fn TTF_CloseFont(font: *mut c_void);
    fn TTF_Quit();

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

fn buf_u16(b: &[u8; 64], off: usize) -> u16 {
    u16::from_ne_bytes([b[off], b[off + 1]])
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
    night: bool,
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
            urgent: (0xd3, 0x7e, 0x60),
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
                "KOS_URGENT" => if let Some(c) = parse_hex(v) { t.urgent = c },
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

// --- шрифты -------------------------------------------------------------------
struct Fonts {
    f20: *mut c_void,
    f40: *mut c_void,
    i16: *mut c_void,
    i20: *mut c_void,
    i28: *mut c_void,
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
        let mut i16 = ptr::null_mut();
        let mut i20 = ptr::null_mut();
        let mut i28 = ptr::null_mut();
        let inited = unsafe { TTF_Init() } == 0;
        if inited {
            let pixel = [FONT_PIXEL];
            let fallback = [FONT_FALLBACK];
            f20 = open_first(&pixel, 20);
            if f20.is_null() {
                f20 = open_first(&fallback, 16);
            }
            f40 = open_first(&pixel, 40);
            if f40.is_null() {
                f40 = open_first(&fallback, 28);
            }
            let icons = [FONT_ICON, FONT_FALLBACK];
            i16 = open_first(&icons, 16);
            i20 = open_first(&icons, 20);
            i28 = open_first(&icons, 28);
        }
        Fonts { f20, f40, i16, i20, i28, inited }
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        unsafe {
            for f in [self.f20, self.f40, self.i16, self.i20, self.i28] {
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
) -> i32 {
    if font.is_null() || text.is_empty() {
        return 0;
    }
    let ctext = match CString::new(text) {
        Ok(c) => c,
        Err(_) => return 0,
    };
    let col = SdlColor { r: color.0, g: color.1, b: color.2, a: 255 };
    unsafe {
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

fn ellipsize(font: *mut c_void, text: &str, max_w: i32) -> String {
    if max_w <= 0 || text_width(font, text) <= max_w {
        return text.to_string();
    }
    let dots = "..";
    let dots_w = text_width(font, dots);
    let mut out = String::new();
    for ch in text.chars() {
        let mut trial = out.clone();
        trial.push(ch);
        if text_width(font, &trial) + dots_w > max_w {
            break;
        }
        out.push(ch);
    }
    out.push_str(dots);
    out
}

fn draw_text_clipped(
    renderer: *mut c_void,
    font: *mut c_void,
    text: &str,
    x: i32,
    y: i32,
    max_w: i32,
    color: Rgb,
) -> i32 {
    let s = ellipsize(font, text, max_w);
    draw_text(renderer, font, &s, x, y, color)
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
    draw_text(renderer, font, text, cx - w / 2, y, color);
}

fn wrap_text(font: *mut c_void, text: &str, max_w: i32) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let trial = if cur.is_empty() {
            word.to_string()
        } else {
            format!("{} {}", cur, word)
        };
        if !cur.is_empty() && text_width(font, &trial) > max_w {
            lines.push(cur);
            cur = word.to_string();
        } else {
            cur = trial;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

fn draw_icon(
    renderer: *mut c_void,
    fonts: &Fonts,
    glyph: &str,
    x: i32,
    y: i32,
    color: Rgb,
    big: bool,
) -> i32 {
    let font = if big { fonts.i28 } else { fonts.i20 };
    draw_text(renderer, font, glyph, x, y, color)
}

fn draw_header(
    renderer: *mut c_void,
    sw: i32,
    theme: &Theme,
    fonts: &Fonts,
    glyph: &str,
    title: &str,
    title_color: Rgb,
) {
    let gw = draw_icon(renderer, fonts, glyph, 18, 16, theme.accent2, true);
    let _ = gw;
    draw_text(renderer, fonts.f20, title, 54, 20, title_color);
    fill(renderer, 10, 58, sw - 20, 2, theme.border, 255);
}

fn draw_hint(renderer: *mut c_void, sw: i32, sh: i32, theme: &Theme, fonts: &Fonts, text: &str) {
    draw_text_centered(renderer, fonts.f20, text, sw / 2, sh - 28, theme.muted);
}

#[derive(Clone, Copy, PartialEq)]
enum BtnStyle {
    Normal,
    Accent,
    Danger,
    Ghost,
}

fn draw_button(
    renderer: *mut c_void,
    fonts: &Fonts,
    theme: &Theme,
    r: SdlRect,
    glyph: &str,
    label: &str,
    hovered: bool,
    style: BtnStyle,
) {
    let (bg, border, text_col) = match style {
        BtnStyle::Accent => {
            if hovered {
                (theme.accent2, theme.accent2, theme.bg_deep)
            } else {
                (theme.accent, theme.accent2, theme.bg_deep)
            }
        }
        BtnStyle::Danger => {
            if hovered {
                (theme.urgent, theme.urgent, theme.bg_deep)
            } else {
                (theme.panel_alt, theme.urgent, theme.urgent)
            }
        }
        BtnStyle::Ghost => {
            if hovered {
                (theme.panel_alt, theme.border_hi, theme.accent2)
            } else {
                (theme.panel, theme.border, theme.muted)
            }
        }
        BtnStyle::Normal => {
            if hovered {
                (theme.panel_alt, theme.accent, theme.accent2)
            } else {
                (theme.panel_alt, theme.border, theme.text)
            }
        }
    };
    fill(renderer, r.x, r.y, r.w, r.h, bg, 255);
    frame(renderer, r.x, r.y, r.w, r.h, border, 255, 2);
    if hovered && style != BtnStyle::Accent && style != BtnStyle::Danger {
        fill(renderer, r.x + 4, r.y + r.h - 5, r.w - 8, 2, theme.accent, 255);
    }
    let gw = if glyph.is_empty() {
        0
    } else {
        text_width(fonts.i20, glyph)
    };
    let lw = text_width(fonts.f20, label);
    let gap = if gw > 0 && lw > 0 { 8 } else { 0 };
    let total = gw + gap + lw;
    let start_x = r.x + (r.w - total) / 2;
    let text_y = r.y + (r.h - 20) / 2;
    if gw > 0 {
        draw_text(renderer, fonts.i20, glyph, start_x, text_y, text_col);
    }
    if lw > 0 {
        draw_text(renderer, fonts.f20, label, start_x + gw + gap, text_y, text_col);
    }
}

fn draw_backdrop(renderer: *mut c_void, sw: i32, sh: i32, theme: &Theme) {
    set_color(renderer, theme.bg, 255);
    unsafe {
        SDL_RenderClear(renderer);
    }
    fill(renderer, 0, 0, sw, sh, theme.panel, 255);
    fill(renderer, 2, 2, sw - 4, 1, theme.panel_alt, 255);
    fill(renderer, 0, 0, sw, 4, theme.panel_alt, 255);
    let shadow_a = if theme.night { 200 } else { 140 };
    fill(renderer, 2, sh - 5, sw - 4, 3, theme.bg_deep, shadow_a);
    frame(renderer, 0, 0, sw, sh, theme.border, 255, 2);
}

fn in_rect(r: SdlRect, x: i32, y: i32) -> bool {
    x >= r.x && y >= r.y && x < r.x + r.w && y < r.y + r.h
}

fn draw_signal_bars(renderer: *mut c_void, x: i32, y: i32, signal: i32, theme: &Theme, hot: bool) {
    let levels = [6, 10, 14, 18];
    let count = if signal <= 0 {
        0
    } else {
        ((signal + 24) / 25).clamp(1, 4) as usize
    };
    for (i, h) in levels.iter().enumerate() {
        let col = if i < count {
            if hot { theme.accent2 } else { theme.text }
        } else {
            theme.dim
        };
        fill(renderer, x + i as i32 * 7, y + 18 - *h, 4, *h, col, 255);
    }
}

fn draw_input(
    renderer: *mut c_void,
    fonts: &Fonts,
    theme: &Theme,
    r: SdlRect,
    text: &str,
    masked: bool,
    focused: bool,
) {
    fill(renderer, r.x, r.y, r.w, r.h, theme.bg_deep, 255);
    frame(
        renderer,
        r.x,
        r.y,
        r.w,
        r.h,
        if focused { theme.accent } else { theme.border },
        255,
        2,
    );
    let shown: String = if masked {
        let n = text.chars().count();
        let mut s = String::new();
        for _ in 0..n {
            s.push('•');
        }
        s
    } else {
        text.to_string()
    };
    let ty = r.y + (r.h - 20) / 2;
    if shown.is_empty() {
        draw_text(renderer, fonts.f20, "Введите пароль", r.x + 12, ty, theme.dim);
    } else {
        let max_w = r.w - 30;
        let s = ellipsize(fonts.f20, &shown, max_w);
        let w = draw_text(renderer, fonts.f20, &s, r.x + 12, ty, theme.text_bright);
        if focused {
            fill(renderer, r.x + 12 + w + 2, r.y + 10, 2, r.h - 20, theme.accent, 255);
        }
    }
}

// --- вспомогательные команды --------------------------------------------------
fn run_output(prog: &str, args: &[&str]) -> Result<(i32, String, String), String> {
    let out = Command::new(prog)
        .args(args)
        .env("LC_ALL", "C")
        .output()
        .map_err(|e| format!("{}: {}", prog, e))?;
    Ok((
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    ))
}

fn run_ok(prog: &str, args: &[&str]) -> Option<String> {
    match run_output(prog, args) {
        Ok((0, out, _)) => Some(out),
        _ => None,
    }
}

fn spawn_detached(prog: &str, args: &[&str]) -> std::io::Result<()> {
    Command::new("setsid")
        .arg(prog)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(|_| ())
}

fn log_line(path: &str, msg: &str) {
    if let Some(dir) = Path::new(path).parent() {
        let _ = fs::create_dir_all(dir);
    }
    let ts = Command::new("date")
        .arg("+%Y-%m-%d %H:%M:%S")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            format!(
                "{}",
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_secs())
                    .unwrap_or(0)
            )
        });
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{} {}", ts, msg);
    }
}

fn key_to_char(sym: i32, mods: u16) -> Option<char> {
    if sym < 32 || sym == 127 {
        return None;
    }
    let mut ch = char::from_u32(sym as u32)?;
    if ch.is_control() {
        return None;
    }
    let shift = mods & (KMOD_LSHIFT | KMOD_RSHIFT) != 0;
    let caps = mods & KMOD_CAPS != 0;
    if shift {
        if ch.is_alphabetic() {
            ch = ch.to_uppercase().next().unwrap_or(ch);
        } else {
            ch = match ch {
                '0'..='9' => match ch {
                    '0' => ')',
                    '1' => '!',
                    '2' => '@',
                    '3' => '#',
                    '4' => '$',
                    '5' => '%',
                    '6' => '^',
                    '7' => '&',
                    '8' => '*',
                    '9' => '(',
                    other => other,
                },
                '-' => '_',
                '=' => '+',
                '[' => '{',
                ']' => '}',
                '\\' => '|',
                ';' => ':',
                '\'' => '"',
                ',' => '<',
                '.' => '>',
                '/' => '?',
                '`' => '~',
                other => other,
            };
        }
    } else if caps && ch.is_alphabetic() {
        ch = ch.to_uppercase().next().unwrap_or(ch);
    }
    Some(ch)
}

// --- события ------------------------------------------------------------------
enum Ev {
    MouseMove(i32, i32),
    MouseDown(u8, i32, i32),
    MouseUp(u8, i32, i32),
    Wheel(i32),
    Key { sym: i32, mods: u16 },
}

struct Handled {
    dirty: bool,
    close: bool,
}

impl Handled {
    fn none() -> Handled {
        Handled { dirty: false, close: false }
    }
    fn dirty() -> Handled {
        Handled { dirty: true, close: false }
    }
    fn close() -> Handled {
        Handled { dirty: true, close: true }
    }
}

// ==============================================================================
// Режим «power» — меню питания
// ==============================================================================
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum PowerAction {
    Lock,
    Exit,
    Reboot,
    Poweroff,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PowerView {
    Menu,
    Confirm(PowerAction),
}

const POWER_W: i32 = 380;
const POWER_H: i32 = 460;

fn power_action_name(a: PowerAction) -> &'static str {
    match a {
        PowerAction::Lock => "lock",
        PowerAction::Exit => "exit",
        PowerAction::Reboot => "reboot",
        PowerAction::Poweroff => "poweroff",
    }
}

fn power_action_execute(a: PowerAction) {
    let dry = std::env::var("KOS_POWER_DRY_RUN")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    log_line(
        POWER_LOG,
        &format!("action={} dry_run={}", power_action_name(a), if dry { 1 } else { 0 }),
    );
    if dry {
        return;
    }
    let res = match a {
        PowerAction::Lock => spawn_detached("/usr/bin/kos-screenlock", &["lock"]),
        PowerAction::Exit => spawn_detached("swaymsg", &["exit"]),
        PowerAction::Reboot => spawn_detached("/usr/bin/kos", &["reboot"]),
        PowerAction::Poweroff => spawn_detached("/usr/bin/kos", &["poweroff"]),
    };
    if let Err(e) = res {
        log_line(POWER_LOG, &format!("action={} error={}", power_action_name(a), e));
    }
}

fn power_menu_buttons(sw: i32, sh: i32) -> Vec<(SdlRect, PowerAction)> {
    let x = 22;
    let w = sw - 44;
    let h = 58;
    let gap = 10;
    let y0 = 116;
    let _ = sh;
    vec![
        (SdlRect { x, y: y0, w, h }, PowerAction::Lock),
        (SdlRect { x, y: y0 + (h + gap), w, h }, PowerAction::Exit),
        (SdlRect { x, y: y0 + 2 * (h + gap), w, h }, PowerAction::Reboot),
        (SdlRect { x, y: y0 + 3 * (h + gap), w, h }, PowerAction::Poweroff),
    ]
}

fn power_confirm_buttons(sw: i32, sh: i32) -> (SdlRect, SdlRect) {
    let confirm = SdlRect { x: 22, y: sh - 146, w: sw - 44, h: 54 };
    let cancel = SdlRect { x: 22, y: sh - 82, w: sw - 44, h: 44 };
    (confirm, cancel)
}

fn power_confirm_title(a: PowerAction) -> &'static str {
    match a {
        PowerAction::Lock => "Заблокировать экран?",
        PowerAction::Exit => "Выйти из kOS?",
        PowerAction::Reboot => "Перезагрузить компьютер?",
        PowerAction::Poweroff => "Выключить компьютер?",
    }
}

fn power_confirm_text(a: PowerAction) -> &'static str {
    match a {
        PowerAction::Lock => "Экран будет заблокирован. Разблокировка — паролем kOS.",
        PowerAction::Exit => "Сессия Sway завершится, вы попадёте в консоль kOS.",
        PowerAction::Reboot => "Несохранённые данные будут потеряны. Продолжить?",
        PowerAction::Poweroff => "Питание компьютера будет отключено. Продолжить?",
    }
}

fn power_confirm_yes(a: PowerAction) -> &'static str {
    match a {
        PowerAction::Lock => "Да, заблокировать",
        PowerAction::Exit => "Да, выйти",
        PowerAction::Reboot => "Да, перезагрузить",
        PowerAction::Poweroff => "Да, выключить",
    }
}

struct PowerApp {
    view: PowerView,
    mouse: (i32, i32),
}

impl PowerApp {
    fn new() -> PowerApp {
        PowerApp { view: PowerView::Menu, mouse: (0, 0) }
    }

    fn activate(&mut self, a: PowerAction) -> Handled {
        match a {
            PowerAction::Lock => {
                power_action_execute(PowerAction::Lock);
                Handled::close()
            }
            other => {
                self.view = PowerView::Confirm(other);
                Handled::dirty()
            }
        }
    }

    fn confirm(&mut self, a: PowerAction) -> Handled {
        power_action_execute(a);
        Handled::close()
    }

    fn handle(&mut self, ev: &Ev, sw: i32, sh: i32) -> Handled {
        match *ev {
            Ev::MouseMove(x, y) => {
                self.mouse = (x, y);
                Handled::dirty()
            }
            Ev::MouseDown(1, x, y) => {
                self.mouse = (x, y);
                match self.view {
                    PowerView::Menu => {
                        for (r, a) in power_menu_buttons(sw, sh) {
                            if in_rect(r, x, y) {
                                return self.activate(a);
                            }
                        }
                        Handled::dirty()
                    }
                    PowerView::Confirm(a) => {
                        let (yes, cancel) = power_confirm_buttons(sw, sh);
                        if in_rect(yes, x, y) {
                            return self.confirm(a);
                        }
                        if in_rect(cancel, x, y) {
                            self.view = PowerView::Menu;
                        }
                        Handled::dirty()
                    }
                }
            }
            Ev::Key { sym, .. } => match self.view {
                PowerView::Menu => match sym {
                    SDLK_1 | SDLK_KP_1 => self.activate(PowerAction::Lock),
                    SDLK_2 | SDLK_KP_2 => self.activate(PowerAction::Exit),
                    SDLK_3 | SDLK_KP_3 => self.activate(PowerAction::Reboot),
                    SDLK_4 | SDLK_KP_4 => self.activate(PowerAction::Poweroff),
                    SDLK_ESCAPE | SDLK_Q_LOWER | SDLK_Q_UPPER | SDLK_CYR_YO_LOWER
                    | SDLK_CYR_YO_UPPER => Handled::close(),
                    _ => Handled::none(),
                },
                PowerView::Confirm(a) => match sym {
                    SDLK_RETURN | SDLK_KP_ENTER => self.confirm(a),
                    SDLK_ESCAPE | SDLK_Q_LOWER | SDLK_Q_UPPER | SDLK_CYR_YO_LOWER
                    | SDLK_CYR_YO_UPPER => {
                        self.view = PowerView::Menu;
                        Handled::dirty()
                    }
                    SDLK_1 | SDLK_KP_1 if a == PowerAction::Lock => self.confirm(a),
                    SDLK_2 | SDLK_KP_2 if a == PowerAction::Exit => self.confirm(a),
                    SDLK_3 | SDLK_KP_3 if a == PowerAction::Reboot => self.confirm(a),
                    SDLK_4 | SDLK_KP_4 if a == PowerAction::Poweroff => self.confirm(a),
                    _ => Handled::none(),
                },
            },
            _ => Handled::none(),
        }
    }

    fn tick(&mut self) -> bool {
        false
    }

    fn draw(&mut self, renderer: *mut c_void, sw: i32, sh: i32, theme: &Theme, fonts: &Fonts) {
        draw_backdrop(renderer, sw, sh, theme);
        let (mx, my) = self.mouse;
        match self.view {
            PowerView::Menu => {
                draw_header(renderer, sw, theme, fonts, "\u{F011}", "Питание", theme.accent);
                draw_text(renderer, fonts.f20, "Выберите действие", 22, 76, theme.muted);
                for (i, (r, a)) in power_menu_buttons(sw, sh).iter().enumerate() {
                    let (glyph, label) = match a {
                        PowerAction::Lock => ("\u{F023}", "Заблокировать"),
                        PowerAction::Exit => ("\u{F08B}", "Выйти"),
                        PowerAction::Reboot => ("\u{F021}", "Перезагрузить"),
                        PowerAction::Poweroff => ("\u{F011}", "Выключить"),
                    };
                    let hovered = in_rect(*r, mx, my);
                    let style = if *a == PowerAction::Poweroff {
                        BtnStyle::Danger
                    } else {
                        BtnStyle::Normal
                    };
                    draw_button(
                        renderer,
                        fonts,
                        theme,
                        *r,
                        glyph,
                        &format!("{}  {}", i + 1, label),
                        hovered,
                        style,
                    );
                }
                draw_hint(renderer, sw, sh, theme, fonts, "1–4 — выбрать · Esc — закрыть");
            }
            PowerView::Confirm(a) => {
                draw_header(renderer, sw, theme, fonts, "\u{F071}", "Подтверждение", theme.accent);
                draw_text_centered(
                    renderer,
                    fonts.f20,
                    power_confirm_title(a),
                    sw / 2,
                    88,
                    theme.accent2,
                );
                let lines = wrap_text(fonts.f20, power_confirm_text(a), sw - 60);
                let mut y = 130;
                for line in &lines {
                    draw_text_centered(renderer, fonts.f20, line, sw / 2, y, theme.muted);
                    y += 26;
                }
                let (yes, cancel) = power_confirm_buttons(sw, sh);
                let yes_style = if a == PowerAction::Poweroff || a == PowerAction::Reboot {
                    BtnStyle::Danger
                } else {
                    BtnStyle::Accent
                };
                draw_button(
                    renderer,
                    fonts,
                    theme,
                    yes,
                    "\u{F00C}",
                    power_confirm_yes(a),
                    in_rect(yes, mx, my),
                    yes_style,
                );
                draw_button(
                    renderer,
                    fonts,
                    theme,
                    cancel,
                    "\u{F00D}",
                    "Отмена",
                    in_rect(cancel, mx, my),
                    BtnStyle::Normal,
                );
                draw_hint(renderer, sw, sh, theme, fonts, "Enter — подтвердить · Esc — назад");
            }
        }
    }
}

// ==============================================================================
// Режим «lang» — раскладка клавиатуры и язык интерфейса
// ==============================================================================
const LANG_W: i32 = 400;
const LANG_H: i32 = 440;

fn layout_display_name(code: &str) -> &'static str {
    match code {
        "us" => "English (US)",
        "ru" => "Русский",
        "gb" => "English (UK)",
        "de" => "Deutsch",
        "fr" => "Français",
        "ua" => "Українська",
        _ => "",
    }
}

fn parse_layout_conf() -> (Vec<String>, Vec<String>) {
    let mut layouts = vec!["us".to_string(), "ru".to_string()];
    let mut labels = vec!["EN".to_string(), "RU".to_string()];
    if let Ok(text) = fs::read_to_string("/etc/kos/layout.conf") {
        for raw in text.lines() {
            let line = raw.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                let key = k.trim();
                let val = unquote(v.trim());
                match key {
                    "layouts" => {
                        let v: Vec<String> = val
                            .split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        if !v.is_empty() {
                            layouts = v;
                        }
                    }
                    "labels" => {
                        let v: Vec<String> = val
                            .split(',')
                            .map(|s| s.trim().to_string())
                            .filter(|s| !s.is_empty())
                            .collect();
                        if !v.is_empty() {
                            labels = v;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    while labels.len() < layouts.len() {
        let code = layouts[labels.len()].to_uppercase();
        labels.push(code);
    }
    (layouts, labels)
}

struct LangApp {
    layouts: Vec<String>,
    labels: Vec<String>,
    active: usize,
    lang: String,
    mouse: (i32, i32),
    message: Option<(String, bool)>,
    last_refresh: Instant,
}

impl LangApp {
    fn new() -> LangApp {
        let (layouts, labels) = parse_layout_conf();
        let mut app = LangApp {
            layouts,
            labels,
            active: 0,
            lang: "ru".to_string(),
            mouse: (0, 0),
            message: None,
            last_refresh: Instant::now() - Duration::from_secs(10),
        };
        app.refresh();
        app
    }

    fn refresh(&mut self) {
        if let Some(out) = run_ok("/usr/bin/kos-layout-get", &["--index"]) {
            if let Ok(idx) = out.trim().parse::<usize>() {
                if idx < self.layouts.len() {
                    self.active = idx;
                }
            }
        } else if let Ok(state) = fs::read_to_string("/run/kos/layout") {
            let st = state.trim();
            if let Some(pos) = self.labels.iter().position(|l| l == st) {
                self.active = pos;
            }
        }
        if let Some(out) = run_ok("/usr/bin/kos-lang", &["get"]) {
            let l = out.trim();
            if l == "en" || l == "ru" {
                self.lang = l.to_string();
            }
        }
    }

    fn layout_buttons(&self, sw: i32) -> Vec<SdlRect> {
        let x = 22;
        let w = sw - 44;
        let h = 46;
        let gap = 8;
        let y0 = 98;
        (0..self.layouts.len())
            .map(|i| SdlRect { x, y: y0 + i as i32 * (h + gap), w, h })
            .collect()
    }

    fn lang_section_y(&self) -> i32 {
        98 + self.layouts.len() as i32 * 54 + 14
    }

    fn lang_buttons(&self, sw: i32) -> Vec<(SdlRect, &'static str, &'static str)> {
        let x = 22;
        let w = sw - 44;
        let h = 44;
        let gap = 8;
        let y0 = self.lang_section_y() + 30;
        vec![
            (SdlRect { x, y: y0, w, h }, "ru", "Русский"),
            (SdlRect { x, y: y0 + (h + gap), w, h }, "en", "English"),
        ]
    }

    fn set_layout(&mut self, idx: usize) {
        if idx >= self.layouts.len() {
            return;
        }
        let idx_s = idx.to_string();
        match run_output("/usr/bin/kos-layout-set", &[&idx_s]) {
            Ok((0, out, _)) => {
                self.active = idx;
                let lbl = out.trim();
                self.message = Some((
                    if lbl.is_empty() {
                        format!("Раскладка: {}", self.labels.get(idx).cloned().unwrap_or_default())
                    } else {
                        format!("Раскладка: {}", lbl)
                    },
                    false,
                ));
            }
            Ok((_, out, err)) => {
                let msg = if !err.trim().is_empty() { err.trim().to_string() } else { out.trim().to_string() };
                self.message = Some((format!("Не удалось сменить раскладку: {}", msg), true));
            }
            Err(e) => self.message = Some((e, true)),
        }
        self.refresh();
    }

    fn set_lang(&mut self, lang: &str) {
        match run_output("/usr/bin/kos-lang", &["set", lang]) {
            Ok((0, _, _)) => {
                self.lang = lang.to_string();
                self.message = Some((
                    if lang == "en" {
                        "Язык интерфейса: English".to_string()
                    } else {
                        "Язык интерфейса: Русский".to_string()
                    },
                    false,
                ));
            }
            Ok((_, out, err)) => {
                let msg = if !err.trim().is_empty() { err.trim().to_string() } else { out.trim().to_string() };
                self.message = Some((format!("Не удалось сменить язык: {}", msg), true));
            }
            Err(e) => self.message = Some((e, true)),
        }
        self.refresh();
    }

    fn handle(&mut self, ev: &Ev, sw: i32, sh: i32) -> Handled {
        match *ev {
            Ev::MouseMove(x, y) => {
                self.mouse = (x, y);
                Handled::dirty()
            }
            Ev::MouseDown(1, x, y) => {
                self.mouse = (x, y);
                for (i, r) in self.layout_buttons(sw).iter().enumerate() {
                    if in_rect(*r, x, y) {
                        self.set_layout(i);
                        return Handled::dirty();
                    }
                }
                for (r, code, _) in self.lang_buttons(sw) {
                    if in_rect(r, x, y) {
                        if self.lang != code {
                            self.set_lang(code);
                        }
                        return Handled::dirty();
                    }
                }
                let _ = sh;
                Handled::dirty()
            }
            Ev::Key { sym, .. } => match sym {
                SDLK_ESCAPE | SDLK_Q_LOWER | SDLK_Q_UPPER | SDLK_CYR_YO_LOWER
                | SDLK_CYR_YO_UPPER => Handled::close(),
                SDLK_1 | SDLK_KP_1 => {
                    self.set_layout(0);
                    Handled::dirty()
                }
                SDLK_2 | SDLK_KP_2 => {
                    self.set_layout(1);
                    Handled::dirty()
                }
                SDLK_3 | SDLK_KP_3 => {
                    self.set_layout(2);
                    Handled::dirty()
                }
                _ => Handled::none(),
            },
            _ => Handled::none(),
        }
    }

    fn tick(&mut self) -> bool {
        if self.last_refresh.elapsed() > Duration::from_millis(1500) {
            self.last_refresh = Instant::now();
            let before = (self.active, self.lang.clone());
            self.refresh();
            return before != (self.active, self.lang.clone());
        }
        false
    }

    fn draw(&mut self, renderer: *mut c_void, sw: i32, sh: i32, theme: &Theme, fonts: &Fonts) {
        draw_backdrop(renderer, sw, sh, theme);
        let (mx, my) = self.mouse;
        draw_header(
            renderer,
            sw,
            theme,
            fonts,
            "\u{F1AB}",
            "Язык и раскладка",
            theme.accent,
        );
        draw_text(renderer, fonts.f20, "Раскладка клавиатуры", 22, 70, theme.muted);
        for (i, r) in self.layout_buttons(sw).iter().enumerate() {
            let active = i == self.active;
            let code = &self.layouts[i];
            let name = layout_display_name(code);
            let label = if name.is_empty() {
                format!("{}  {}", self.labels[i], code)
            } else {
                format!("{}  {}", self.labels[i], name)
            };
            draw_button(
                renderer,
                fonts,
                theme,
                *r,
                if active { "\u{F00C}" } else { "" },
                &format!("{}  {}", i + 1, label),
                in_rect(*r, mx, my),
                if active { BtnStyle::Accent } else { BtnStyle::Normal },
            );
        }
        let sec_y = self.lang_section_y();
        draw_text(renderer, fonts.f20, "Язык интерфейса", 22, sec_y, theme.muted);
        for (r, code, label) in self.lang_buttons(sw) {
            let active = self.lang == code;
            draw_button(
                renderer,
                fonts,
                theme,
                r,
                if active { "\u{F00C}" } else { "" },
                label,
                in_rect(r, mx, my),
                if active { BtnStyle::Accent } else { BtnStyle::Normal },
            );
        }
        let msg_y = self.lang_section_y() + 30 + 2 * 52 + 12;
        if let Some((msg, err)) = &self.message {
            let col = if *err { theme.urgent } else { theme.accent2 };
            draw_text_clipped(renderer, fonts.f20, msg, 22, msg_y, sw - 44, col);
        }
        draw_hint(renderer, sw, sh, theme, fonts, "1–N — раскладка · Esc — закрыть");
    }
}

// ==============================================================================
// Режим «volume» — громкость
// ==============================================================================
const VOL_W: i32 = 380;
const VOL_H: i32 = 360;

struct VolumeApp {
    available: bool,
    vol: i32,
    muted: bool,
    mouse: (i32, i32),
    dragging: bool,
    message: Option<(String, bool)>,
    last_refresh: Instant,
}

impl VolumeApp {
    fn new() -> VolumeApp {
        let mut app = VolumeApp {
            available: false,
            vol: 0,
            muted: false,
            mouse: (0, 0),
            dragging: false,
            message: None,
            last_refresh: Instant::now() - Duration::from_secs(10),
        };
        app.refresh();
        app
    }

    fn refresh(&mut self) {
        match run_output("/usr/bin/kos-volume", &["status"]) {
            Ok((0, out, _)) => {
                let line = out.trim();
                let tok = line.split_whitespace().next().unwrap_or("0%");
                let num: String = tok.chars().filter(|c| c.is_ascii_digit()).collect();
                self.vol = num.parse::<i32>().unwrap_or(0).clamp(0, 100);
                self.muted = line.contains("muted");
                self.available = true;
            }
            Ok((3, _, _)) => {
                self.available = false;
                self.muted = false;
            }
            Ok((_, _, err)) => {
                self.available = false;
                if !err.trim().is_empty() {
                    self.message = Some((err.trim().to_string(), true));
                }
            }
            Err(e) => {
                self.available = false;
                self.message = Some((e, true));
            }
        }
    }

    fn apply(&mut self, args: &[&str]) {
        match run_output("/usr/bin/kos-volume", args) {
            Ok((0, _, _)) => {
                self.message = None;
            }
            Ok((3, _, err)) => {
                self.available = false;
                let msg = err.trim();
                self.message = Some((
                    if msg.is_empty() { "Звук недоступен".to_string() } else { msg.to_string() },
                    true,
                ));
            }
            Ok((_, _, err)) => {
                let msg = err.trim();
                self.message = Some((
                    if msg.is_empty() { "Не удалось изменить громкость".to_string() } else { msg.to_string() },
                    true,
                ));
            }
            Err(e) => self.message = Some((e, true)),
        }
        self.refresh();
    }

    fn slider_rect(&self, sw: i32) -> SdlRect {
        SdlRect { x: 24, y: 158, w: sw - 48, h: 16 }
    }

    fn row_buttons(&self, sw: i32) -> (SdlRect, SdlRect, SdlRect) {
        let minus = SdlRect { x: 24, y: 192, w: 78, h: 50 };
        let mute = SdlRect { x: 112, y: 192, w: sw - 224, h: 50 };
        let plus = SdlRect { x: sw - 102, y: 192, w: 78, h: 50 };
        (minus, mute, plus)
    }

    fn preset_buttons(&self, sw: i32) -> Vec<(SdlRect, i32)> {
        let x0 = 24;
        let gap = 6;
        let total = sw - 48;
        let w = (total - gap * 4) / 5;
        let y = 254;
        let h = 34;
        let vals = [0, 25, 50, 75, 100];
        vals.iter()
            .enumerate()
            .map(|(i, v)| (SdlRect { x: x0 + i as i32 * (w + gap), y, w, h }, *v))
            .collect()
    }

    fn set_from_x(&mut self, sw: i32, x: i32) {
        let r = self.slider_rect(sw);
        let rel = ((x - r.x).clamp(0, r.w)) as f32 / r.w as f32;
        let pct = (rel * 100.0).round() as i32;
        let s = pct.to_string();
        self.apply(&["set", &s]);
    }

    fn handle(&mut self, ev: &Ev, sw: i32, _sh: i32) -> Handled {
        match *ev {
            Ev::MouseMove(x, y) => {
                self.mouse = (x, y);
                if self.dragging {
                    let r = self.slider_rect(sw);
                    if x >= r.x - 12 && x <= r.x + r.w + 12 {
                        let rel = ((x - r.x).clamp(0, r.w)) as f32 / r.w as f32;
                        let pct = (rel * 100.0).round() as i32;
                        if pct != self.vol {
                            let s = pct.to_string();
                            self.apply(&["set", &s]);
                        }
                    }
                }
                Handled::dirty()
            }
            Ev::MouseDown(1, x, y) => {
                self.mouse = (x, y);
                let (minus, mute, plus) = self.row_buttons(sw);
                if in_rect(minus, x, y) {
                    self.apply(&["down", "5"]);
                    return Handled::dirty();
                }
                if in_rect(plus, x, y) {
                    self.apply(&["up", "5"]);
                    return Handled::dirty();
                }
                if in_rect(mute, x, y) {
                    self.apply(&["mute"]);
                    return Handled::dirty();
                }
                for (r, v) in self.preset_buttons(sw) {
                    if in_rect(r, x, y) {
                        let s = v.to_string();
                        self.apply(&["set", &s]);
                        return Handled::dirty();
                    }
                }
                let sr = self.slider_rect(sw);
                if in_rect(SdlRect { x: sr.x, y: sr.y - 10, w: sr.w, h: sr.h + 20 }, x, y) {
                    self.dragging = true;
                    self.set_from_x(sw, x);
                    return Handled::dirty();
                }
                Handled::dirty()
            }
            Ev::MouseUp(1, _, _) => {
                self.dragging = false;
                Handled::none()
            }
            Ev::Key { sym, .. } => match sym {
                SDLK_ESCAPE | SDLK_Q_LOWER | SDLK_Q_UPPER | SDLK_CYR_YO_LOWER
                | SDLK_CYR_YO_UPPER => Handled::close(),
                SDLK_LEFT | SDLK_DOWN => {
                    self.apply(&["down", "5"]);
                    Handled::dirty()
                }
                SDLK_RIGHT | SDLK_UP => {
                    self.apply(&["up", "5"]);
                    Handled::dirty()
                }
                SDLK_M_LOWER | SDLK_M_UPPER | SDLK_CYR_SOFT_LOWER | SDLK_CYR_SOFT_UPPER => {
                    self.apply(&["mute"]);
                    Handled::dirty()
                }
                _ => Handled::none(),
            },
            _ => Handled::none(),
        }
    }

    fn tick(&mut self) -> bool {
        if self.last_refresh.elapsed() > Duration::from_millis(1500) {
            self.last_refresh = Instant::now();
            let before = (self.available, self.vol, self.muted);
            self.refresh();
            return before != (self.available, self.vol, self.muted);
        }
        false
    }

    fn draw(&mut self, renderer: *mut c_void, sw: i32, sh: i32, theme: &Theme, fonts: &Fonts) {
        draw_backdrop(renderer, sw, sh, theme);
        let (mx, my) = self.mouse;
        let glyph = if !self.available || self.muted {
            "\u{F026}"
        } else if self.vol <= 30 {
            "\u{F027}"
        } else {
            "\u{F028}"
        };
        draw_header(renderer, sw, theme, fonts, glyph, "Звук", theme.accent);

        if self.available {
            draw_text_centered(
                renderer,
                fonts.f40,
                &format!("{}%", self.vol),
                sw / 2,
                74,
                if self.muted { theme.muted } else { theme.accent },
            );
            draw_text_centered(
                renderer,
                fonts.f20,
                if self.muted { "Звук выключен" } else { "Звук включён" },
                sw / 2,
                124,
                if self.muted { theme.urgent } else { theme.muted },
            );
        } else {
            draw_text_centered(renderer, fonts.f20, "Нет звука", sw / 2, 84, theme.muted);
            draw_text_centered(
                renderer,
                fonts.f20,
                "Микшер не найден",
                sw / 2,
                124,
                theme.dim,
            );
        }

        // Полоса громкости.
        let sr = self.slider_rect(sw);
        fill(renderer, sr.x, sr.y, sr.w, sr.h, theme.bg_deep, 255);
        frame(renderer, sr.x, sr.y, sr.w, sr.h, theme.border, 255, 2);
        let fill_w = ((sr.w - 4) as f32 * (self.vol as f32 / 100.0)).round() as i32;
        let bar_col = if self.muted || !self.available { theme.dim } else { theme.accent };
        fill(renderer, sr.x + 2, sr.y + 2, fill_w, sr.h - 4, bar_col, 255);
        let hx = sr.x + 2 + fill_w - 4;
        let hover_slider = in_rect(
            SdlRect { x: sr.x, y: sr.y - 10, w: sr.w, h: sr.h + 20 },
            mx,
            my,
        );
        fill(
            renderer,
            hx.clamp(sr.x + 2, sr.x + sr.w - 10),
            sr.y - 4,
            8,
            sr.h + 8,
            if hover_slider { theme.accent2 } else { theme.accent },
            255,
        );

        let (minus, mute, plus) = self.row_buttons(sw);
        draw_button(renderer, fonts, theme, minus, "\u{F068}", "", in_rect(minus, mx, my), BtnStyle::Normal);
        draw_button(
            renderer,
            fonts,
            theme,
            mute,
            if self.muted { "\u{F028}" } else { "\u{F026}" },
            if self.muted { "Включить" } else { "Выключить" },
            in_rect(mute, mx, my),
            if self.muted { BtnStyle::Accent } else { BtnStyle::Normal },
        );
        draw_button(renderer, fonts, theme, plus, "\u{F067}", "", in_rect(plus, mx, my), BtnStyle::Normal);

        for (r, v) in self.preset_buttons(sw) {
            let active = self.available && !self.muted && self.vol == v;
            draw_button(
                renderer,
                fonts,
                theme,
                r,
                "",
                &format!("{}%", v),
                in_rect(r, mx, my),
                if active { BtnStyle::Accent } else { BtnStyle::Normal },
            );
        }

        let msg_y = 296;
        if let Some((msg, err)) = &self.message {
            let col = if *err { theme.urgent } else { theme.accent2 };
            draw_text_clipped(renderer, fonts.f20, msg, 22, msg_y, sw - 44, col);
        }
        draw_hint(renderer, sw, sh, theme, fonts, "← → громкость · M · Esc");
    }
}

// ==============================================================================
// Режим «net» — Wi-Fi и NetworkManager
// ==============================================================================
const NET_W: i32 = 500;
const NET_H: i32 = 620;
const NET_VISIBLE: usize = 7;

#[derive(Clone, Default)]
struct WifiNet {
    ssid: String,
    signal: i32,
    security: String,
    in_use: bool,
}

#[derive(Clone)]
enum NetView {
    List,
    Password {
        ssid: String,
        security: String,
        input: String,
        show: bool,
        error: Option<String>,
    },
}

enum NetMsg {
    ScanDone(Result<Vec<WifiNet>, String>),
    ConnectDone {
        ssid: String,
        ok: bool,
        msg: String,
        from_password: bool,
    },
    RadioDone(Result<(), String>),
    SimpleDone(Result<String, String>),
}

fn is_open_security(sec: &str) -> bool {
    let s = sec.trim().to_ascii_lowercase();
    s.is_empty() || s == "--" || s == "none" || s == "open" || s == "opn"
}

fn parse_wifi_multiline(text: &str) -> Vec<WifiNet> {
    let mut nets: Vec<WifiNet> = Vec::new();
    let mut cur: Option<WifiNet> = None;
    let mut has_ssid = false;
    for raw in text.lines() {
        let line = raw.trim_end_matches('\r');
        if line.trim().is_empty() {
            if let Some(n) = cur.take() {
                if has_ssid && !n.ssid.is_empty() {
                    nets.push(n);
                }
            }
            has_ssid = false;
            continue;
        }
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim();
            let val = v.trim();
            let n = cur.get_or_insert_with(WifiNet::default);
            match key {
                "IN-USE" => {
                    n.in_use = val == "*" || val.eq_ignore_ascii_case("yes");
                }
                "SSID" => {
                    n.ssid = val.to_string();
                    has_ssid = true;
                }
                "SIGNAL" => {
                    n.signal = val.parse().unwrap_or(0);
                }
                "SECURITY" => {
                    n.security = val.to_string();
                }
                _ => {}
            }
        }
    }
    if let Some(n) = cur.take() {
        if has_ssid && !n.ssid.is_empty() {
            nets.push(n);
        }
    }
    nets.sort_by(|a, b| {
        b.in_use
            .cmp(&a.in_use)
            .then(b.signal.cmp(&a.signal))
            .then(a.ssid.cmp(&b.ssid))
    });
    let mut out: Vec<WifiNet> = Vec::new();
    for n in nets {
        if let Some(existing) = out.iter_mut().find(|x| x.ssid == n.ssid) {
            if n.signal > existing.signal && !existing.in_use {
                existing.signal = n.signal;
            }
            existing.in_use |= n.in_use;
            if existing.security.is_empty() {
                existing.security = n.security.clone();
            }
        } else {
            out.push(n);
        }
    }
    out.sort_by(|a, b| b.in_use.cmp(&a.in_use).then(b.signal.cmp(&a.signal)));
    out
}

fn clean_nm_error(out: &str, err: &str) -> String {
    let raw = format!("{}\n{}", out.trim(), err.trim());
    let first = raw
        .lines()
        .map(|l| l.trim())
        .find(|l| !l.is_empty())
        .unwrap_or("")
        .trim_start_matches("Error:")
        .trim()
        .to_string();
    if first.is_empty() {
        "Ошибка NetworkManager".to_string()
    } else {
        first
    }
}

fn map_connect_error(out: &str, err: &str) -> String {
    let raw = format!("{}\n{}", out.trim(), err.trim());
    let low = raw.to_lowercase();
    let first = clean_nm_error(out, err);
    if low.contains("no network with ssid") {
        "Сеть не найдена. Обновите список и попробуйте снова.".to_string()
    } else if low.contains("secrets were required")
        || (low.contains("password") && low.contains("required"))
    {
        "Неверный пароль или сеть требует другие данные.".to_string()
    } else if low.contains("ip configuration") || low.contains("dhcp") {
        "Не удалось получить IP-адрес (таймаут DHCP).".to_string()
    } else if low.contains("not authorized") {
        "Нет прав на управление сетью (запустите от root).".to_string()
    } else if low.contains("networkmanager is not running")
        || low.contains("could not create nmclient")
    {
        "NetworkManager не запущен.".to_string()
    } else if low.contains("timed out") || low.contains("timeout") {
        "Превышено время ожидания подключения.".to_string()
    } else if low.contains("no wi-fi device") || low.contains("no wifi device") {
        "Wi-Fi адаптер не найден.".to_string()
    } else {
        format!("Не удалось подключиться: {}", first)
    }
}

fn ip_for_dev(dev: &str) -> String {
    if let Ok((0, out, _)) = run_output("ip", &["-4", "-o", "addr", "show", "dev", dev]) {
        for line in out.lines() {
            let mut it = line.split_whitespace();
            while let Some(tok) = it.next() {
                if tok == "inet" {
                    if let Some(a) = it.next() {
                        return a.split('/').next().unwrap_or(a).to_string();
                    }
                }
            }
        }
    }
    String::new()
}

fn net_list_geom(sw: i32, sh: i32) -> (i32, i32, i32, i32, i32) {
    let _ = sw;
    (16, 170, sh - 40, 48, 4)
}

fn net_row_rect(sw: i32, sh: i32, idx: usize) -> SdlRect {
    let (x, y0, _bottom, row_h, gap) = net_list_geom(sw, sh);
    let w = sw - 32;
    SdlRect { x, y: y0 + idx as i32 * (row_h + gap), w, h: row_h }
}

fn net_toggle_rect(sw: i32) -> SdlRect {
    SdlRect { x: sw - 126, y: 14, w: 108, h: 34 }
}

fn net_disconnect_rect(sw: i32) -> SdlRect {
    SdlRect { x: sw - 140, y: 64, w: 122, h: 32 }
}

fn net_scan_rect() -> SdlRect {
    SdlRect { x: 22, y: 120, w: 160, h: 36 }
}

struct NetPwRects {
    input: SdlRect,
    show: SdlRect,
    connect: SdlRect,
    cancel: SdlRect,
}

fn net_password_rects(sw: i32, sh: i32) -> NetPwRects {
    NetPwRects {
        input: SdlRect { x: 22, y: 170, w: sw - 44, h: 48 },
        show: SdlRect { x: 22, y: 228, w: 220, h: 34 },
        connect: SdlRect { x: 22, y: sh - 146, w: sw - 44, h: 54 },
        cancel: SdlRect { x: 22, y: sh - 82, w: sw - 44, h: 42 },
    }
}

struct NetApp {
    nm_ok: bool,
    nm_state: String,
    wifi_enabled: bool,
    wifi_dev: Option<String>,
    connected_ssid: Option<String>,
    connected_eth: Option<String>,
    connected_ip: String,
    networks: Vec<WifiNet>,
    view: NetView,
    mouse: (i32, i32),
    selected: usize,
    scroll: usize,
    scanning: bool,
    scan_requested: bool,
    connecting: Option<String>,
    message: Option<(String, bool)>,
    tx: Sender<NetMsg>,
    rx: Receiver<NetMsg>,
    last_refresh: Instant,
}

impl NetApp {
    fn new() -> NetApp {
        let (tx, rx) = mpsc::channel();
        let mut app = NetApp {
            nm_ok: false,
            nm_state: String::new(),
            wifi_enabled: true,
            wifi_dev: None,
            connected_ssid: None,
            connected_eth: None,
            connected_ip: String::new(),
            networks: Vec::new(),
            view: NetView::List,
            mouse: (0, 0),
            selected: 0,
            scroll: 0,
            scanning: false,
            scan_requested: false,
            connecting: None,
            message: None,
            tx,
            rx,
            last_refresh: Instant::now() - Duration::from_secs(10),
        };
        app.refresh_state(true);
        app.spawn_scan(false);
        app
    }

    fn clamp_selection(&mut self) {
        if self.networks.is_empty() {
            self.selected = 0;
            self.scroll = 0;
            return;
        }
        if self.selected >= self.networks.len() {
            self.selected = self.networks.len() - 1;
        }
        let max_scroll = self.networks.len().saturating_sub(NET_VISIBLE);
        if self.scroll > max_scroll {
            self.scroll = max_scroll;
        }
        if self.selected < self.scroll {
            self.scroll = self.selected;
        }
        if self.selected >= self.scroll + NET_VISIBLE {
            self.scroll = self.selected + 1 - NET_VISIBLE;
        }
    }

    fn refresh_state(&mut self, with_list: bool) {
        let (code, out, _err) = match run_output("nmcli", &["-t", "general", "status"]) {
            Ok(v) => v,
            Err(_) => {
                self.nm_ok = false;
                self.connected_ssid = None;
                self.connected_eth = None;
                self.connected_ip.clear();
                self.networks.clear();
                return;
            }
        };
        if code != 0 || out.trim().is_empty() {
            self.nm_ok = false;
            self.connected_ssid = None;
            self.connected_eth = None;
            self.connected_ip.clear();
            self.networks.clear();
            return;
        }
        self.nm_ok = true;
        self.nm_state = out
            .lines()
            .next()
            .unwrap_or("")
            .split(':')
            .next()
            .unwrap_or("")
            .trim()
            .to_string();

        self.wifi_enabled = match run_output("nmcli", &["radio", "wifi"]) {
            Ok((0, o, _)) => o.trim() != "disabled",
            _ => true,
        };

        let mut wifi_dev: Option<String> = None;
        let mut connected_ssid: Option<String> = None;
        let mut connected_eth: Option<String> = None;
        let mut wifi_ip = String::new();
        let mut eth_ip = String::new();
        if let Ok((0, devs, _)) = run_output(
            "nmcli",
            &["-t", "-f", "DEVICE,TYPE,STATE,CONNECTION", "device", "status"],
        ) {
            for line in devs.lines() {
                let mut parts = line.splitn(4, ':');
                let dev = parts.next().unwrap_or("").trim();
                let typ = parts.next().unwrap_or("").trim();
                let state = parts.next().unwrap_or("").trim();
                let conn = parts.next().unwrap_or("").replace("\\:", ":");
                if typ == "wifi" {
                    if wifi_dev.is_none() {
                        wifi_dev = Some(dev.to_string());
                    }
                    if state.starts_with("connected") {
                        connected_ssid = Some(conn.clone());
                        let ip = ip_for_dev(dev);
                        if !ip.is_empty() {
                            wifi_ip = ip;
                        }
                    }
                } else if (typ == "ethernet" || typ == "802-3-ethernet")
                    && state.starts_with("connected")
                    && connected_eth.is_none()
                {
                    connected_eth = Some(conn.clone());
                    let ip = ip_for_dev(dev);
                    if !ip.is_empty() {
                        eth_ip = ip;
                    }
                }
            }
        }
        // Порядок строк nmcli не гарантирован; при активном Wi-Fi показываем его IP.
        let connected_ip = if connected_ssid.is_some() && !wifi_ip.is_empty() {
            wifi_ip
        } else if !eth_ip.is_empty() {
            eth_ip
        } else {
            wifi_ip
        };
        self.wifi_dev = wifi_dev;
        self.connected_ssid = connected_ssid;
        self.connected_eth = connected_eth;
        self.connected_ip = connected_ip;

        if !self.wifi_enabled {
            self.networks.clear();
            self.clamp_selection();
            return;
        }
        if with_list && self.connecting.is_none() {
            if let Ok((0, out, _)) = run_output(
                "nmcli",
                &[
                    "-m",
                    "multiline",
                    "-f",
                    "IN-USE,SSID,SIGNAL,SECURITY",
                    "device",
                    "wifi",
                    "list",
                ],
            ) {
                self.networks = parse_wifi_multiline(&out);
                self.clamp_selection();
            }
        }
    }

    fn spawn_scan(&mut self, user: bool) {
        if self.scanning {
            return;
        }
        self.scanning = true;
        self.scan_requested = user;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = run_output(
                "nmcli",
                &[
                    "-m",
                    "multiline",
                    "-f",
                    "IN-USE,SSID,SIGNAL,SECURITY",
                    "device",
                    "wifi",
                    "list",
                    "--rescan",
                    "yes",
                ],
            );
            let msg = match res {
                Ok((0, out, _)) => NetMsg::ScanDone(Ok(parse_wifi_multiline(&out))),
                Ok((_, out, err)) => NetMsg::ScanDone(Err(clean_nm_error(&out, &err))),
                Err(e) => NetMsg::ScanDone(Err(e)),
            };
            let _ = tx.send(msg);
        });
    }

    fn spawn_radio(&mut self, on: bool) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let arg = if on { "on" } else { "off" };
            let res = match run_output("nmcli", &["radio", "wifi", arg]) {
                Ok((0, _, _)) => Ok(()),
                Ok((_, out, err)) => Err(format!("Не удалось переключить Wi-Fi: {}", clean_nm_error(&out, &err))),
                Err(e) => Err(e),
            };
            let _ = tx.send(NetMsg::RadioDone(res));
        });
    }

    fn spawn_disconnect(&mut self) {
        let dev = match &self.wifi_dev {
            Some(d) => d.clone(),
            None => return,
        };
        let tx = self.tx.clone();
        thread::spawn(move || {
            let res = match run_output("nmcli", &["device", "disconnect", &dev]) {
                Ok((0, _, _)) => Ok("Отключено".to_string()),
                Ok((_, out, err)) => Err(clean_nm_error(&out, &err)),
                Err(e) => Err(e),
            };
            let _ = tx.send(NetMsg::SimpleDone(res));
        });
    }

    fn spawn_connect(&mut self, ssid: String, password: Option<String>, from_password: bool) {
        if self.connecting.is_some() {
            return;
        }
        self.connecting = Some(ssid.clone());
        self.message = None;
        let tx = self.tx.clone();
        thread::spawn(move || {
            let pw = password.filter(|p| !p.is_empty());
            // nmcli device wifi connect падает с "key-mgmt: property is missing",
            // если профиль с таким именем уже сохранён (например, после неверного
            // пароля), поэтому существующий профиль обновляем и поднимаем вручную.
            let mut exists = match run_output(
                "nmcli",
                &["-g", "connection.uuid", "connection", "show", "id", ssid.as_str()],
            ) {
                Ok((0, out, _)) => !out.trim().is_empty(),
                _ => false,
            };
            if exists {
                if let Some(p) = &pw {
                    let modified = matches!(
                        run_output(
                            "nmcli",
                            &["connection", "modify", "id", ssid.as_str(), "wifi-sec.psk", p.as_str()],
                        ),
                        Ok((0, _, _))
                    );
                    if !modified {
                        let _ = run_output(
                            "nmcli",
                            &["connection", "delete", "id", ssid.as_str()],
                        );
                        exists = false;
                    }
                }
            }
            let (ok, msg) = if exists {
                match run_output(
                    "nmcli",
                    &["--wait", "40", "connection", "up", "id", ssid.as_str()],
                ) {
                    Ok((0, _, _)) => (true, format!("Подключено: {}", ssid)),
                    Ok((_, out, err)) => (false, map_connect_error(&out, &err)),
                    Err(e) => (false, e),
                }
            } else {
                let mut args: Vec<String> = vec![
                    "--wait".into(),
                    "40".into(),
                    "device".into(),
                    "wifi".into(),
                    "connect".into(),
                    ssid.clone(),
                ];
                if let Some(p) = pw {
                    args.push("password".into());
                    args.push(p);
                }
                let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
                match run_output("nmcli", &refs) {
                    Ok((0, _, _)) => (true, format!("Подключено: {}", ssid)),
                    Ok((_, out, err)) => (false, map_connect_error(&out, &err)),
                    Err(e) => (false, e),
                }
            };
            let _ = tx.send(NetMsg::ConnectDone {
                ssid,
                ok,
                msg,
                from_password,
            });
        });
    }

    fn activate_network(&mut self, idx: usize) {
        if self.connecting.is_some() {
            return;
        }
        let net = match self.networks.get(idx) {
            Some(n) => n.clone(),
            None => return,
        };
        if net.in_use {
            self.message = Some((format!("Уже подключено: {}", net.ssid), false));
            return;
        }
        if is_open_security(&net.security) {
            self.spawn_connect(net.ssid, None, false);
        } else {
            self.view = NetView::Password {
                ssid: net.ssid,
                security: net.security,
                input: String::new(),
                show: false,
                error: None,
            };
            self.message = None;
        }
    }

    fn try_connect_from_password(&mut self) {
        if self.connecting.is_some() {
            return;
        }
        let (ssid, input) = match &self.view {
            NetView::Password { ssid, input, .. } => (ssid.clone(), input.clone()),
            _ => return,
        };
        let pw = if input.is_empty() { None } else { Some(input) };
        self.spawn_connect(ssid, pw, true);
    }

    fn handle(&mut self, ev: &Ev, sw: i32, sh: i32) -> Handled {
        match *ev {
            Ev::MouseMove(x, y) => {
                self.mouse = (x, y);
                Handled::dirty()
            }
            Ev::Wheel(dy) => {
                if matches!(self.view, NetView::List) && !self.networks.is_empty() {
                    let max_scroll = self.networks.len().saturating_sub(NET_VISIBLE);
                    if dy < 0 {
                        self.scroll = (self.scroll + 1).min(max_scroll);
                    } else if dy > 0 {
                        self.scroll = self.scroll.saturating_sub(1);
                    }
                    return Handled::dirty();
                }
                Handled::none()
            }
            Ev::MouseDown(1, x, y) => {
                self.mouse = (x, y);
                if matches!(self.view, NetView::Password { .. }) {
                    let r = net_password_rects(sw, sh);
                    if in_rect(r.show, x, y) {
                        if let NetView::Password { show, .. } = &mut self.view {
                            *show = !*show;
                        }
                        return Handled::dirty();
                    }
                    if in_rect(r.connect, x, y) {
                        self.try_connect_from_password();
                        return Handled::dirty();
                    }
                    if in_rect(r.cancel, x, y) {
                        self.view = NetView::List;
                        return Handled::dirty();
                    }
                    return Handled::dirty();
                }
                if in_rect(net_toggle_rect(sw), x, y) {
                    if self.nm_ok {
                        self.spawn_radio(!self.wifi_enabled);
                    }
                    return Handled::dirty();
                }
                if self.connected_ssid.is_some() && in_rect(net_disconnect_rect(sw), x, y) {
                    self.spawn_disconnect();
                    return Handled::dirty();
                }
                if in_rect(net_scan_rect(), x, y) {
                    if !self.scanning && self.nm_ok {
                        self.message = None;
                        self.spawn_scan(true);
                    }
                    return Handled::dirty();
                }
                let (x0, y0, bottom, row_h, gap) = net_list_geom(sw, sh);
                if x >= x0 && x < x0 + (sw - 32) && y >= y0 && y < bottom {
                    let row = ((y - y0) / (row_h + gap)) as usize;
                    let idx = self.scroll + row;
                    if idx < self.networks.len() {
                        self.selected = idx;
                        self.activate_network(idx);
                    }
                }
                Handled::dirty()
            }
            Ev::Key { sym, mods } => {
                if matches!(self.view, NetView::Password { .. }) {
                    match sym {
                        SDLK_ESCAPE => {
                            self.view = NetView::List;
                            Handled::dirty()
                        }
                        SDLK_RETURN | SDLK_KP_ENTER => {
                            self.try_connect_from_password();
                            Handled::dirty()
                        }
                        SDLK_BACKSPACE => {
                            if let NetView::Password { input, error, .. } = &mut self.view {
                                input.pop();
                                *error = None;
                            }
                            Handled::dirty()
                        }
                        SDLK_TAB => {
                            if let NetView::Password { show, .. } = &mut self.view {
                                *show = !*show;
                            }
                            Handled::dirty()
                        }
                        _ => {
                            if let Some(ch) = key_to_char(sym, mods) {
                                if let NetView::Password { input, error, .. } = &mut self.view {
                                    if input.chars().count() < 128 {
                                        input.push(ch);
                                        *error = None;
                                    }
                                }
                                Handled::dirty()
                            } else {
                                Handled::none()
                            }
                        }
                    }
                } else {
                    match sym {
                        SDLK_ESCAPE => Handled::close(),
                        SDLK_UP => {
                            if self.selected > 0 {
                                self.selected -= 1;
                                self.clamp_selection();
                            }
                            Handled::dirty()
                        }
                        SDLK_DOWN => {
                            if !self.networks.is_empty() && self.selected + 1 < self.networks.len() {
                                self.selected += 1;
                                self.clamp_selection();
                            }
                            Handled::dirty()
                        }
                        SDLK_RETURN | SDLK_KP_ENTER => {
                            let i = self.selected;
                            self.activate_network(i);
                            Handled::dirty()
                        }
                        SDLK_R_LOWER | SDLK_R_UPPER | SDLK_CYR_KA_LOWER | SDLK_CYR_KA_UPPER => {
                            if !self.scanning && self.nm_ok {
                                self.message = None;
                                self.spawn_scan(true);
                            }
                            Handled::dirty()
                        }
                        _ => Handled::none(),
                    }
                }
            }
            _ => Handled::none(),
        }
    }

    fn tick(&mut self) -> bool {
        let mut dirty = false;
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                NetMsg::ScanDone(res) => {
                    self.scanning = false;
                    match res {
                        Ok(list) => {
                            self.networks = list;
                            self.clamp_selection();
                            if self.scan_requested {
                                self.message = Some((
                                    if self.networks.is_empty() {
                                        "Сети не найдены".to_string()
                                    } else {
                                        format!("Найдено сетей: {}", self.networks.len())
                                    },
                                    false,
                                ));
                                self.scan_requested = false;
                            }
                        }
                        Err(e) => {
                            let low = e.to_lowercase();
                            if low.contains("no wi-fi device") || low.contains("no wifi device") {
                                self.networks.clear();
                                if self.scan_requested {
                                    self.message = Some(("Wi-Fi адаптер не найден".to_string(), true));
                                    self.scan_requested = false;
                                }
                            } else if self.scan_requested {
                                self.message = Some((e, true));
                                self.scan_requested = false;
                            }
                        }
                    }
                    self.refresh_state(false);
                    self.last_refresh = Instant::now();
                    dirty = true;
                }
                NetMsg::ConnectDone {
                    ssid,
                    ok,
                    msg,
                    from_password,
                } => {
                    self.connecting = None;
                    if ok {
                        let _ = ssid;
                        self.message = Some((msg, false));
                        self.view = NetView::List;
                        self.refresh_state(true);
                        self.last_refresh = Instant::now();
                    } else if from_password {
                        if let NetView::Password { error, .. } = &mut self.view {
                            *error = Some(msg);
                        } else {
                            self.message = Some((msg, true));
                        }
                    } else {
                        self.message = Some((msg, true));
                        self.view = NetView::List;
                    }
                    dirty = true;
                }
                NetMsg::RadioDone(res) => {
                    self.refresh_state(true);
                    self.last_refresh = Instant::now();
                    match res {
                        Ok(()) => {
                            self.message = Some((
                                if self.wifi_enabled {
                                    "Wi-Fi включён".to_string()
                                } else {
                                    "Wi-Fi выключен".to_string()
                                },
                                false,
                            ));
                        }
                        Err(e) => self.message = Some((e, true)),
                    }
                    dirty = true;
                }
                NetMsg::SimpleDone(res) => {
                    self.refresh_state(true);
                    self.last_refresh = Instant::now();
                    match res {
                        Ok(m) => {
                            if !m.is_empty() {
                                self.message = Some((m, false));
                            }
                        }
                        Err(e) => self.message = Some((e, true)),
                    }
                    dirty = true;
                }
            }
        }
        if self.last_refresh.elapsed() > Duration::from_millis(2000) {
            self.last_refresh = Instant::now();
            self.refresh_state(true);
            dirty = true;
        }
        dirty
    }

    fn draw(&mut self, renderer: *mut c_void, sw: i32, sh: i32, theme: &Theme, fonts: &Fonts) {
        draw_backdrop(renderer, sw, sh, theme);
        let (mx, my) = self.mouse;
        match self.view.clone() {
            NetView::List => self.draw_list(renderer, sw, sh, theme, fonts, mx, my),
            NetView::Password {
                ssid,
                security,
                input,
                show,
                error,
            } => self.draw_password(
                renderer, sw, sh, theme, fonts, mx, my, &ssid, &security, &input, show, &error,
            ),
        }
    }

    fn draw_list(
        &self,
        renderer: *mut c_void,
        sw: i32,
        sh: i32,
        theme: &Theme,
        fonts: &Fonts,
        mx: i32,
        my: i32,
    ) {
        draw_header(renderer, sw, theme, fonts, "\u{F1EB}", "Wi-Fi", theme.accent);

        // Переключатель Wi-Fi.
        let tr = net_toggle_rect(sw);
        draw_button(
            renderer,
            fonts,
            theme,
            tr,
            if self.wifi_enabled { "\u{F00C}" } else { "\u{F05E}" },
            if self.wifi_enabled { "Вкл" } else { "Выкл" },
            in_rect(tr, mx, my),
            if self.wifi_enabled { BtnStyle::Accent } else { BtnStyle::Normal },
        );

        // Строка состояния.
        let (status, status_col) = if !self.nm_ok {
            ("NetworkManager не запущен".to_string(), theme.urgent)
        } else if let Some(ssid) = &self.connected_ssid {
            (format!("Подключено: {}", ssid), theme.accent2)
        } else if let Some(eth) = &self.connected_eth {
            (format!("Проводная сеть: {}", eth), theme.accent2)
        } else if self.nm_state == "connecting" || self.connecting.is_some() {
            ("Подключение…".to_string(), theme.accent)
        } else if !self.wifi_enabled {
            ("Wi-Fi выключен".to_string(), theme.muted)
        } else if self.wifi_dev.is_none() {
            ("Wi-Fi адаптер не найден".to_string(), theme.urgent)
        } else {
            ("Нет подключения".to_string(), theme.muted)
        };
        let status_w = if self.connected_ssid.is_some() { sw - 160 } else { sw - 44 };
        draw_text_clipped(renderer, fonts.f20, &status, 22, 68, status_w, status_col);

        if let Some(ssid) = &self.connected_ssid {
            let ip_txt = if self.connected_ip.is_empty() {
                "Получение IP…".to_string()
            } else {
                format!("IP: {}", self.connected_ip)
            };
            draw_text_clipped(renderer, fonts.f20, &ip_txt, 22, 94, sw - 170, theme.muted);
            let dr = net_disconnect_rect(sw);
            draw_button(
                renderer,
                fonts,
                theme,
                dr,
                "",
                "Отключиться",
                in_rect(dr, mx, my),
                BtnStyle::Normal,
            );
            let _ = ssid;
        } else if self.connected_eth.is_some() && !self.connected_ip.is_empty() {
            draw_text(renderer, fonts.f20, &format!("IP: {}", self.connected_ip), 22, 94, theme.muted);
        }

        // Кнопка сканирования и сообщение.
        let sr = net_scan_rect();
        let scan_label = if self.scanning { "Сканирование…" } else { "Сканировать" };
        draw_button(
            renderer,
            fonts,
            theme,
            sr,
            "\u{F021}",
            scan_label,
            in_rect(sr, mx, my),
            BtnStyle::Normal,
        );
        if let Some((msg, err)) = &self.message {
            let col = if *err { theme.urgent } else { theme.accent2 };
            draw_text_clipped(renderer, fonts.f20, msg, 196, 128, sw - 196 - 20, col);
        }

        // Список сетей.
        let (_x0, y0, bottom, row_h, gap) = net_list_geom(sw, sh);
        if self.nm_ok && self.wifi_enabled && self.wifi_dev.is_none() {
            let cy = (y0 + bottom) / 2;
            draw_text_centered(
                renderer,
                fonts.f20,
                "Wi-Fi адаптер не найден",
                sw / 2,
                cy - 30,
                theme.urgent,
            );
            draw_text_centered(
                renderer,
                fonts.f20,
                "Проверьте драйвер и прошивку",
                sw / 2,
                cy + 2,
                theme.dim,
            );
        } else if self.nm_ok && self.wifi_enabled && self.wifi_dev.is_some() && self.networks.is_empty() {
            let cy = (y0 + bottom) / 2;
            draw_text_centered(
                renderer,
                fonts.f20,
                if self.scanning { "Сканирование сетей…" } else { "Сети не найдены" },
                sw / 2,
                cy - 30,
                theme.muted,
            );
            if !self.scanning {
                draw_text_centered(
                    renderer,
                    fonts.f20,
                    "Нажмите «Сканировать»",
                    sw / 2,
                    cy + 2,
                    theme.dim,
                );
            }
        }
        let visible = ((bottom - y0) / (row_h + gap)).max(1) as usize;
        let visible = visible.min(NET_VISIBLE);
        for j in 0..visible {
            let idx = self.scroll + j;
            if idx >= self.networks.len() {
                break;
            }
            let net = &self.networks[idx];
            let r = net_row_rect(sw, sh, j);
            let hovered = in_rect(r, mx, my);
            let selected = idx == self.selected;
            let bg = if hovered || selected { theme.panel_alt } else { theme.panel };
            fill(renderer, r.x, r.y, r.w, r.h, bg, 255);
            let border = if selected && !hovered {
                theme.accent
            } else if hovered {
                theme.border_hi
            } else {
                theme.border
            };
            frame(renderer, r.x, r.y, r.w, r.h, border, 255, if selected { 2 } else { 1 });
            if net.in_use {
                fill(renderer, r.x, r.y, 4, r.h, theme.accent, 255);
            }
            // Иконка Wi-Fi + уровень сигнала.
            let icon_col = if net.in_use { theme.accent2 } else { theme.muted };
            draw_text(renderer, fonts.i20, "\u{F1EB}", r.x + 12, r.y + 14, icon_col);
            draw_signal_bars(renderer, r.x + 42, r.y + 14, net.signal, theme, net.in_use);
            // Имя сети.
            let ssid_x = r.x + 80;
            let right_w = 130;
            draw_text_clipped(
                renderer,
                fonts.f20,
                &net.ssid,
                ssid_x,
                r.y + 14,
                r.w - 80 - right_w,
                if net.in_use { theme.accent2 } else { theme.text_bright },
            );
            // Замок и тип защиты.
            let mut rx = r.x + r.w - 14;
            if net.in_use {
                let cw = text_width(fonts.i20, "\u{F00C}");
                draw_text(renderer, fonts.i20, "\u{F00C}", rx - cw, r.y + 14, theme.accent);
                rx -= cw + 10;
            }
            if !is_open_security(&net.security) {
                let lw = text_width(fonts.i20, "\u{F023}");
                draw_text(renderer, fonts.i20, "\u{F023}", rx - lw, r.y + 14, theme.muted);
                rx -= lw + 8;
                let sec = if net.security.len() > 9 {
                    &net.security[..9]
                } else {
                    &net.security
                };
                let swidth = text_width(fonts.f20, sec);
                if rx - swidth > ssid_x + 40 {
                    draw_text(renderer, fonts.f20, sec, rx - swidth, r.y + 14, theme.muted);
                }
            }
        }

        // Индикатор прокрутки.
        if self.networks.len() > visible {
            let sx = sw - 12;
            fill(renderer, sx, y0 + 4, 3, 14, if self.scroll > 0 { theme.accent } else { theme.dim }, 255);
            fill(renderer, sx, bottom - 18, 3, 14, if self.scroll + visible < self.networks.len() { theme.accent } else { theme.dim }, 255);
        }

        let hint = if self.connecting.is_some() {
            format!("Подключение к {}…", self.connecting.clone().unwrap_or_default())
        } else {
            "Esc · ↑↓ выбор · Enter · R скан".to_string()
        };
        draw_hint(renderer, sw, sh, theme, fonts, &hint);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_password(
        &self,
        renderer: *mut c_void,
        sw: i32,
        sh: i32,
        theme: &Theme,
        fonts: &Fonts,
        mx: i32,
        my: i32,
        ssid: &str,
        security: &str,
        input: &str,
        show: bool,
        error: &Option<String>,
    ) {
        draw_header(renderer, sw, theme, fonts, "\u{F023}", "Пароль Wi-Fi", theme.accent);
        draw_text(renderer, fonts.i20, "\u{F1EB}", 22, 74, theme.accent2);
        draw_text_clipped(renderer, fonts.f20, ssid, 52, 74, sw - 74, theme.text_bright);
        draw_text(
            renderer,
            fonts.f20,
            &format!("Защита: {}", if security.is_empty() { "WPA" } else { security }),
            22,
            104,
            theme.muted,
        );
        draw_text(renderer, fonts.f20, "Пароль:", 22, 146, theme.muted);
        let r = net_password_rects(sw, sh);
        draw_input(renderer, fonts, theme, r.input, input, !show, true);

        draw_button(
            renderer,
            fonts,
            theme,
            r.show,
            if show { "\u{F070}" } else { "\u{F06E}" },
            if show { "Скрыть пароль" } else { "Показать пароль" },
            in_rect(r.show, mx, my),
            BtnStyle::Ghost,
        );

        if let Some(err) = error {
            let lines = wrap_text(fonts.f20, err, sw - 44);
            let mut y = 276;
            for line in lines.iter().take(2) {
                draw_text(renderer, fonts.f20, line, 22, y, theme.urgent);
                y += 24;
            }
        } else if let Some(c) = &self.connecting {
            draw_text_clipped(
                renderer,
                fonts.f20,
                &format!("Подключение к {}…", c),
                22,
                280,
                sw - 44,
                theme.accent,
            );
        }

        let connecting = self.connecting.is_some();
        draw_button(
            renderer,
            fonts,
            theme,
            r.connect,
            "\u{F1EB}",
            if connecting { "Подключение…" } else { "Подключиться" },
            in_rect(r.connect, mx, my),
            BtnStyle::Accent,
        );
        draw_button(
            renderer,
            fonts,
            theme,
            r.cancel,
            "\u{F00D}",
            "Отмена",
            in_rect(r.cancel, mx, my),
            BtnStyle::Normal,
        );
        draw_hint(renderer, sw, sh, theme, fonts, "Enter — подключиться · Esc — назад");
    }
}

// ==============================================================================
// Приложение и главный цикл
// ==============================================================================
enum App {
    Power(PowerApp),
    Net(NetApp),
    Lang(LangApp),
    Volume(VolumeApp),
}

impl App {
    fn handle(&mut self, ev: &Ev, sw: i32, sh: i32) -> Handled {
        match self {
            App::Power(a) => a.handle(ev, sw, sh),
            App::Net(a) => a.handle(ev, sw, sh),
            App::Lang(a) => a.handle(ev, sw, sh),
            App::Volume(a) => a.handle(ev, sw, sh),
        }
    }

    fn tick(&mut self) -> bool {
        match self {
            App::Power(a) => a.tick(),
            App::Net(a) => a.tick(),
            App::Lang(a) => a.tick(),
            App::Volume(a) => a.tick(),
        }
    }

    fn draw(&mut self, renderer: *mut c_void, sw: i32, sh: i32, theme: &Theme, fonts: &Fonts) {
        match self {
            App::Power(a) => a.draw(renderer, sw, sh, theme, fonts),
            App::Net(a) => a.draw(renderer, sw, sh, theme, fonts),
            App::Lang(a) => a.draw(renderer, sw, sh, theme, fonts),
            App::Volume(a) => a.draw(renderer, sw, sh, theme, fonts),
        }
    }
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

fn print_help() {
    println!("kos-panel-pixel — пиксельные меню верхней панели kOS (SDL2)");
    println!("Использование: kos-panel-pixel <power|net|lang|volume>");
    println!("  power   меню питания (блокировка, выход, перезагрузка, выключение)");
    println!("  net     Wi-Fi: список сетей, сканирование, пароль, подключение (nmcli)");
    println!("  lang    раскладка клавиатуры и язык интерфейса");
    println!("  volume  громкость: слайдер, mute, шаг 5%");
}

fn run(mode: &str, app_id: &str, win_w: i32, win_h: i32, title_text: &str) -> Result<(), String> {
    for (k, v) in [
        ("SDL_APP_NAME", app_id),
        ("SDL_VIDEO_WAYLAND_WMCLASS", app_id),
        ("SDL_VIDEO_X11_WMCLASS", app_id),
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
    let fonts = Fonts::open();

    let title = CString::new(title_text).map_err(|_| "неверный заголовок окна".to_string())?;
    let window = unsafe {
        SDL_CreateWindow(
            title.as_ptr(),
            SDL_WINDOWPOS_UNDEFINED,
            SDL_WINDOWPOS_UNDEFINED,
            win_w,
            win_h,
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

    let mut sw = win_w;
    let mut sh = win_h;
    unsafe {
        SDL_GetWindowSize(window, &mut sw, &mut sh);
    }
    if sw <= 0 || sh <= 0 {
        sw = win_w;
        sh = win_h;
    }

    let mut app = match mode {
        "power" => App::Power(PowerApp::new()),
        "net" => App::Net(NetApp::new()),
        "lang" => App::Lang(LangApp::new()),
        "volume" => App::Volume(VolumeApp::new()),
        _ => return Err(format!("неизвестный режим: {}", mode)),
    };

    let mut theme = load_theme();
    let mut dirty = true;
    let mut running = true;
    let mut had_focus = false;
    let mut focus_at: Option<Instant> = None;
    let mut last_theme_mtime = fs::metadata(THEME_ENV).ok().and_then(|m| m.modified().ok());
    let mut last_theme_check = Instant::now();
    let mut last_tick = Instant::now();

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
                                if had_focus
                                    && focus_at
                                        .map(|t| t.elapsed() > Duration::from_millis(350))
                                        .unwrap_or(false)
                                {
                                    running = false;
                                }
                            }
                            SDL_WINDOWEVENT_CLOSE => running = false,
                            SDL_WINDOWEVENT_SIZE_CHANGED | SDL_WINDOWEVENT_RESIZED => {
                                SDL_GetWindowSize(window, &mut sw, &mut sh);
                                if sw <= 0 || sh <= 0 {
                                    sw = win_w;
                                    sh = win_h;
                                }
                                dirty = true;
                            }
                            SDL_WINDOWEVENT_EXPOSED => dirty = true,
                            _ => {}
                        }
                    }
                    SDL_MOUSEMOTION => {
                        let mx = buf_i32(&ev.0, 20);
                        let my = buf_i32(&ev.0, 24);
                        if app.handle(&Ev::MouseMove(mx, my), sw, sh).dirty {
                            dirty = true;
                        }
                    }
                    SDL_MOUSEBUTTONDOWN => {
                        let btn = ev.0[16];
                        let mx = buf_i32(&ev.0, 20);
                        let my = buf_i32(&ev.0, 24);
                        let h = app.handle(&Ev::MouseDown(btn, mx, my), sw, sh);
                        if h.dirty {
                            dirty = true;
                        }
                        if h.close {
                            running = false;
                        }
                    }
                    SDL_MOUSEBUTTONUP => {
                        let btn = ev.0[16];
                        let mx = buf_i32(&ev.0, 20);
                        let my = buf_i32(&ev.0, 24);
                        if app.handle(&Ev::MouseUp(btn, mx, my), sw, sh).dirty {
                            dirty = true;
                        }
                    }
                    SDL_MOUSEWHEEL => {
                        let wy = buf_i32(&ev.0, 20);
                        if app.handle(&Ev::Wheel(wy), sw, sh).dirty {
                            dirty = true;
                        }
                    }
                    SDL_KEYDOWN => {
                        let sym = buf_i32(&ev.0, 20);
                        let mods = buf_u16(&ev.0, 24);
                        let h = app.handle(&Ev::Key { sym, mods }, sw, sh);
                        if h.dirty {
                            dirty = true;
                        }
                        if h.close {
                            running = false;
                        }
                    }
                    _ => {}
                }
            }
        }

        if last_tick.elapsed() > Duration::from_millis(120) {
            last_tick = Instant::now();
            if app.tick() {
                dirty = true;
            }
        }
        if last_theme_check.elapsed() > Duration::from_millis(500) {
            last_theme_check = Instant::now();
            let m = fs::metadata(THEME_ENV).ok().and_then(|x| x.modified().ok());
            if m != last_theme_mtime {
                last_theme_mtime = m;
                theme = load_theme();
                dirty = true;
            }
        }

        if dirty {
            app.draw(renderer, sw, sh, &theme, &fonts);
            unsafe {
                SDL_RenderPresent(renderer);
            }
            dirty = false;
        }
        unsafe {
            SDL_Delay(10);
        }
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().skip(1).any(|a| a == "-h" || a == "--help") || args.len() < 2 {
        print_help();
        return;
    }
    let mode = args[1].as_str();
    let (app_id, w, h, title) = match mode {
        "power" => ("kos-power-pixel", POWER_W, POWER_H, "kOS Power"),
        "net" => ("kos-net-pixel", NET_W, NET_H, "kOS Wi-Fi"),
        "lang" => ("kos-lang-pixel", LANG_W, LANG_H, "kOS Language"),
        "volume" => ("kos-volume-pixel", VOL_W, VOL_H, "kOS Volume"),
        _ => {
            eprintln!("kos-panel-pixel: неизвестный режим '{}'", mode);
            print_help();
            std::process::exit(2);
        }
    };
    if std::env::var_os("SDL_VIDEODRIVER").is_none()
        && std::env::var_os("WAYLAND_DISPLAY").is_some()
    {
        std::env::set_var("SDL_VIDEODRIVER", "wayland");
    }
    std::env::set_var("SDL_APP_NAME", app_id);
    std::env::set_var("SDL_VIDEO_WAYLAND_WMCLASS", app_id);
    std::env::set_var("SDL_VIDEO_X11_WMCLASS", app_id);
    if let Err(e) = run(mode, app_id, w, h, title) {
        eprintln!("kos-panel-pixel: {}", e);
        std::process::exit(1);
    }
}
