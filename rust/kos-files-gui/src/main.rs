// ==============================================================================
// kOS Файлы — графический файловый менеджер (Rust + SDL2, musl)
// ==============================================================================
// Окно 960x600 в тёплой кофейной теме kOS (палитра из /run/kos/theme.env,
// fallback /etc/kos/theme.conf), шрифт CaskaydiaCove NF с fallback.
//
// Слева — места (Дом, /persist, /disk, /run/kos, /etc/kos, /usr/share/kos,
// корень, Корзина), но показываются только реально существующие каталоги;
// справа — список файлов и папок (папки сверху, затем по имени; скрытые — по
// переключателю). Двойной клик по папке — вход, по файлу — открытие через
// /usr/bin/kos-open. На панели — только иконки, подписи во всплывающих
// подсказках при наведении.
//
// Клавиатура: стрелки, Enter, Backspace (вверх), F2 — переименовать, F5 —
// обновить, Delete — в корзину (с подтверждением), Ctrl+Shift+N — новая
// папка, Ctrl+C/Ctrl+V — копировать/вставить, Esc — отмена/выход.
// ==============================================================================

use std::collections::HashSet;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::ptr;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const VERSION: &str = "1.0.0";
const WIN_W: i32 = 960;
const WIN_H: i32 = 600;
const MAX_ENTRIES: usize = 500;
const MAX_SCAN: usize = 5000;
const VISIBLE_ROWS: usize = 16;
const ROW_H: i32 = 27;
const LIST_HEAD_H: i32 = 24;

const APP_ID: &str = "kos-files-gui";
const THEME_ENV: &str = "/run/kos/theme.env";
const THEME_CONF: &str = "/etc/kos/theme.conf";
const ICONS_DIR: &str = "/usr/share/kos/icons";
const KOS_OPEN: &str = "/usr/bin/kos-open";
const KOS_TERM: &str = "/usr/bin/kos-term";
const HOME_DIR: &str = "/root";
const TRASH_CANDIDATES: [&str; 2] = ["/persist/.Trash", "/run/kos/.Trash"];

const FONTS: [&str; 3] = [
    "/usr/share/fonts/cascadia-code-nerd/CaskaydiaCoveNerdFont-Regular.ttf",
    "/usr/share/fonts/kos/kos-pixel.ttf",
    "/usr/share/fonts/dejavu/DejaVuSans.ttf",
];

// --- константы SDL2 -----------------------------------------------------------
const SDL_INIT_VIDEO: u32 = 0x20;
const SDL_INIT_EVENTS: u32 = 0x4000;
const SDL_WINDOW_SHOWN: u32 = 0x4;
const SDL_WINDOW_RESIZABLE: u32 = 0x20;
const SDL_WINDOWPOS_CENTERED: c_int = 0x2fff0000;
const SDL_RENDERER_SOFTWARE: u32 = 0x1;
const SDL_BLENDMODE_BLEND: c_int = 1;

const SDL_QUIT: u32 = 0x100;
const SDL_WINDOWEVENT: u32 = 0x200;
const SDL_KEYDOWN: u32 = 0x300;
const SDL_TEXTINPUT: u32 = 0x303;
const SDL_MOUSEMOTION: u32 = 0x400;
const SDL_MOUSEBUTTONDOWN: u32 = 0x401;
const SDL_MOUSEWHEEL: u32 = 0x403;

const SDL_WINDOWEVENT_EXPOSED: u8 = 3;
const SDL_WINDOWEVENT_SIZE_CHANGED: u8 = 6;
const SDL_WINDOWEVENT_CLOSE: u8 = 14;

const SDLK_BACKSPACE: i32 = 8;
const SDLK_RETURN: i32 = 13;
const SDLK_ESCAPE: i32 = 27;
const SDLK_DELETE: i32 = 127;
const SDLK_F2: i32 = 0x4000_003B;
const SDLK_F5: i32 = 0x4000_003E;
const SDLK_HOME: i32 = 0x4000_004A;
const SDLK_END: i32 = 0x4000_004D;
const SDLK_RIGHT: i32 = 0x4000_004F;
const SDLK_LEFT: i32 = 0x4000_0050;
const SDLK_DOWN: i32 = 0x4000_0051;
const SDLK_UP: i32 = 0x4000_0052;

const KMOD_CTRL: u16 = 0x00C0;
const KMOD_SHIFT: u16 = 0x0003;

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
    fn SDL_RenderFillRect(renderer: *mut c_void, rect: *const SdlRect) -> c_int;
    fn SDL_RenderPresent(renderer: *mut c_void);
    fn SDL_PollEvent(event: *mut c_void) -> c_int;
    fn SDL_Delay(ms: u32);
    fn SDL_StartTextInput();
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
                _ => {}
            }
        }
    }
    t
}

fn load_theme() -> Theme {
    if let Ok(text) = fs::read_to_string(THEME_ENV) {
        return parse_theme(&text);
    }
    if let Ok(text) = fs::read_to_string(THEME_CONF) {
        return parse_theme(&text);
    }
    Theme::default()
}

// --- чистые вспомогательные функции (пути, имена, форматирование) -------------
fn normalize_path(input: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for seg in input.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    if parts.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", parts.join("/"))
    }
}

fn parent_path(path: &str) -> Option<String> {
    let p = normalize_path(path);
    if p == "/" {
        return None;
    }
    match p.rfind('/') {
        Some(0) => Some("/".to_string()),
        Some(i) => Some(normalize_path(&p[..i])),
        None => None,
    }
}

fn join_path(base: &str, name: &str) -> String {
    if name.starts_with('/') {
        return normalize_path(name);
    }
    normalize_path(&format!("{}/{}", normalize_path(base), name))
}

fn is_existing_dir(path: &str) -> bool {
    fs::metadata(path).map(|m| m.is_dir()).unwrap_or(false)
}

fn nearest_existing_dir(path: &str) -> String {
    let mut p = normalize_path(path);
    loop {
        if is_existing_dir(&p) {
            return p;
        }
        match parent_path(&p) {
            Some(parent) => p = parent,
            None => return "/".to_string(),
        }
    }
}

fn sanitize_name(input: &str) -> Result<String, String> {
    let name = input.trim();
    if name.is_empty() {
        return Err("Имя не может быть пустым".to_string());
    }
    if name == "." || name == ".." {
        return Err("Недопустимое имя".to_string());
    }
    if name.contains('/') || name.contains('\\') || name.contains('\0') {
        return Err("Имя не должно содержать / \\ и служебные символы".to_string());
    }
    if name.chars().count() > 255 {
        return Err("Слишком длинное имя".to_string());
    }
    Ok(name.to_string())
}

fn resolve_input(cwd: &str, input: &str) -> String {
    let s = input.trim();
    if s.is_empty() {
        return normalize_path(cwd);
    }
    if s == "~" {
        return HOME_DIR.to_string();
    }
    if let Some(rest) = s.strip_prefix("~/") {
        return join_path(HOME_DIR, rest);
    }
    if s.starts_with('/') {
        normalize_path(s)
    } else {
        join_path(cwd, s)
    }
}

fn format_size(n: u64) -> String {
    if n < 1024 {
        format!("{} Б", n)
    } else if n < 1024 * 1024 {
        format!("{:.1} КБ", n as f64 / 1024.0)
    } else if n < 1024 * 1024 * 1024 {
        format!("{:.1} МБ", n as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.1} ГБ", n as f64 / (1024.0 * 1024.0 * 1024.0))
    }
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn format_date(secs: u64) -> String {
    let days = (secs / 86400) as i64;
    let rem = secs % 86400;
    let (y, m, d) = civil_from_days(days);
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        y,
        m,
        d,
        rem / 3600,
        (rem % 3600) / 60
    )
}

fn to_secs(t: SystemTime) -> Option<u64> {
    t.duration_since(UNIX_EPOCH).ok().map(|d| d.as_secs())
}

// --- записи каталога ----------------------------------------------------------
#[derive(Clone)]
struct Entry {
    name: String,
    is_dir: bool,
    is_link: bool,
    broken: bool,
    size: u64,
    mtime: Option<u64>,
}

impl Entry {
    fn icon(&self) -> &'static str {
        if self.broken {
            return "file";
        }
        if self.is_dir {
            return "folder";
        }
        let lower = self.name.to_lowercase();
        let ext = lower.rsplit('.').next().unwrap_or("");
        match ext {
            "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "svg" | "xpm" => "file-image",
            "txt" | "md" | "conf" | "cfg" | "ini" | "log" | "json" | "toml" | "yaml" | "yml"
            | "rs" | "py" | "sh" | "c" | "h" | "html" | "css" | "js" | "xml" | "desktop" => {
                "file-text"
            }
            _ => "file",
        }
    }

    fn size_text(&self) -> String {
        if self.is_dir {
            "—".to_string()
        } else if self.broken {
            "битая ссылка".to_string()
        } else {
            format_size(self.size)
        }
    }

    fn date_text(&self) -> String {
        match self.mtime {
            Some(s) => format_date(s),
            None => "—".to_string(),
        }
    }
}

fn sort_entries(list: &mut [Entry]) {
    list.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.name.cmp(&b.name))
    });
}

fn visible_entries(all: &[Entry], show_hidden: bool) -> (Vec<Entry>, usize) {
    let mut v: Vec<Entry> = all
        .iter()
        .filter(|e| show_hidden || !e.name.starts_with('.'))
        .cloned()
        .collect();
    let total = v.len();
    if v.len() > MAX_ENTRIES {
        v.truncate(MAX_ENTRIES);
    }
    (v, total)
}

fn list_dir(path: &str) -> Result<Vec<Entry>, String> {
    let rd = fs::read_dir(path).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for de in rd.flatten().take(MAX_SCAN) {
        let name = de.file_name().to_string_lossy().into_owned();
        if name.is_empty() || name.contains('/') || name.contains('\0') {
            continue;
        }
        let full = de.path();
        let lmeta = match fs::symlink_metadata(&full) {
            Ok(m) => m,
            Err(_) => continue,
        };
        let is_link = lmeta.file_type().is_symlink();
        let (is_dir, broken, size, mtime) = if is_link {
            match fs::metadata(&full) {
                Ok(m) => {
                    let dir = m.is_dir();
                    (
                        dir,
                        false,
                        if dir { 0 } else { m.len() },
                        m.modified().ok().and_then(to_secs),
                    )
                }
                Err(_) => (false, true, 0, lmeta.modified().ok().and_then(to_secs)),
            }
        } else {
            let dir = lmeta.is_dir();
            (
                dir,
                false,
                if dir { 0 } else { lmeta.len() },
                lmeta.modified().ok().and_then(to_secs),
            )
        };
        out.push(Entry {
            name,
            is_dir,
            is_link,
            broken,
            size,
            mtime,
        });
    }
    sort_entries(&mut out);
    Ok(out)
}

fn unique_path(dir: &str, name: &str, taken: &HashSet<String>) -> String {
    if name.is_empty() {
        return join_path(dir, "kopya");
    }
    let cand = join_path(dir, name);
    if !Path::new(&cand).exists() && !taken.contains(name) {
        return cand;
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    for n in 2..10000 {
        let cand_name = format!("{} ({}){}", stem, n, ext);
        let p = join_path(dir, &cand_name);
        if !Path::new(&p).exists() && !taken.contains(&cand_name) {
            return p;
        }
    }
    join_path(dir, &format!("{}-{}", stem, Instant::now().elapsed().as_nanos()))
}

fn basename(path: &str) -> String {
    let p = normalize_path(path);
    match p.rfind('/') {
        Some(i) if i + 1 < p.len() => p[i + 1..].to_string(),
        _ => p,
    }
}

fn trash_dir() -> Option<PathBuf> {
    for cand in TRASH_CANDIDATES {
        if fs::create_dir_all(cand).is_ok() {
            return Some(PathBuf::from(cand));
        }
    }
    None
}

fn trash_display_path() -> String {
    for cand in TRASH_CANDIDATES {
        if is_existing_dir(cand) {
            return cand.to_string();
        }
    }
    TRASH_CANDIDATES[0].to_string()
}

fn copy_recursive(src: &Path, dst: &Path, depth: usize) -> io::Result<()> {
    if depth > 32 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "слишком глубокая вложенность",
        ));
    }
    let meta = fs::symlink_metadata(src)?;
    let ft = meta.file_type();
    if ft.is_symlink() {
        let target = fs::read_link(src)?;
        match fs::metadata(src) {
            Ok(m) if m.is_file() => {
                fs::copy(src, dst)?;
            }
            _ => {
                let _ = target;
                return Err(io::Error::new(
                    io::ErrorKind::Unsupported,
                    "символические ссылки не копируются",
                ));
            }
        }
        return Ok(());
    }
    if ft.is_dir() {
        fs::create_dir_all(dst)?;
        for de in fs::read_dir(src)? {
            let de = de?;
            let name = de.file_name();
            copy_recursive(&de.path(), &dst.join(name), depth + 1)?;
        }
        Ok(())
    } else if ft.is_file() {
        fs::copy(src, dst)?;
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "специальный файл пропущен",
        ))
    }
}

fn remove_recursive(path: &Path) -> io::Result<()> {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(_) => return Ok(()),
    };
    if meta.file_type().is_dir() && !meta.file_type().is_symlink() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

fn move_to_trash(path: &Path) -> Result<PathBuf, String> {
    let dir = trash_dir().ok_or_else(|| "Корзина недоступна".to_string())?;
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "file".to_string());
    let dest = unique_path(&dir.to_string_lossy(), &name, &HashSet::new());
    let src_str = path.to_string_lossy().into_owned();
    if normalize_path(&src_str) == "/persist" || normalize_path(&src_str) == "/" {
        return Err("Этот каталог нельзя переместить в корзину".to_string());
    }
    match fs::rename(path, &dest) {
        Ok(_) => Ok(PathBuf::from(dest)),
        Err(_) => {
            copy_recursive(path, Path::new(&dest), 0)
                .map_err(|e| format!("Не удалось перенести: {}", e))?;
            if let Err(e) = remove_recursive(path) {
                let _ = remove_recursive(Path::new(&dest));
                return Err(format!("Не удалось удалить исходник: {}", e));
            }
            Ok(PathBuf::from(dest))
        }
    }
}

// --- шрифты и иконки ----------------------------------------------------------
struct Fonts {
    f_small: *mut c_void,
    f_main: *mut c_void,
    f_title: *mut c_void,
    inited: bool,
}

fn open_first(size: c_int) -> *mut c_void {
    for p in FONTS {
        if let Ok(cpath) = CString::new(p) {
            let f = unsafe { TTF_OpenFont(cpath.as_ptr(), size) };
            if !f.is_null() {
                return f;
            }
        }
    }
    ptr::null_mut()
}

impl Fonts {
    fn open() -> Fonts {
        let inited = unsafe { TTF_Init() } == 0;
        unsafe { IMG_Init(IMG_INIT_PNG) };
        let (mut f_small, mut f_main, mut f_title) =
            (ptr::null_mut(), ptr::null_mut(), ptr::null_mut());
        if inited {
            f_small = open_first(12);
            f_main = open_first(15);
            f_title = open_first(17);
            if f_main.is_null() {
                f_main = f_small;
            }
            if f_title.is_null() {
                f_title = f_main;
            }
        }
        Fonts {
            f_small,
            f_main,
            f_title,
            inited,
        }
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        unsafe {
            for f in [self.f_small, self.f_main, self.f_title] {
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
    textures: std::collections::HashMap<String, *mut c_void>,
    failed: HashSet<String>,
}

impl Icons {
    fn new() -> Icons {
        Icons {
            textures: std::collections::HashMap::new(),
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

    fn draw(&mut self, renderer: *mut c_void, dir_size: i32, name: &str, x: i32, y: i32, size: i32) {
        let path = format!("{}/{}/{}.png", ICONS_DIR, dir_size, sanitize_icon(name));
        if !self.draw_path(renderer, &path, x, y, size) {
            let fb = format!("{}/{}/app.png", ICONS_DIR, dir_size);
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

// --- отрисовка ----------------------------------------------------------------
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

fn truncate_start(font: *mut c_void, text: &str, max_w: i32) -> String {
    if max_w <= 0 {
        return String::new();
    }
    if text_width(font, text) <= max_w {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut start = 0;
    while start < chars.len() {
        let mut s = String::from("..");
        s.extend(chars[start..].iter());
        if text_width(font, &s) <= max_w {
            return s;
        }
        start += 1;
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

fn draw_text_vcenter(
    renderer: *mut c_void,
    font: *mut c_void,
    text: &str,
    x: i32,
    cy: i32,
    color: Rgb,
) {
    let (_, h) = text_size(font, text);
    draw_text(renderer, font, text, x, cy - h / 2, color);
}

fn draw_text_right(
    renderer: *mut c_void,
    font: *mut c_void,
    text: &str,
    right_x: i32,
    cy: i32,
    color: Rgb,
) {
    let (w, h) = text_size(font, text);
    draw_text(renderer, font, text, right_x - w, cy - h / 2, color);
}

// --- состояние ----------------------------------------------------------------
#[derive(Clone, PartialEq)]
enum Mode {
    Normal,
    PathInput(String),
    Rename(String),
    NewFolder(String),
    ConfirmDelete,
}


struct State {
    cwd: String,
    all: Vec<Entry>,
    vis: Vec<Entry>,
    total_visible: usize,
    selected: usize,
    scroll: usize,
    show_hidden: bool,
    back: Vec<String>,
    fwd: Vec<String>,
    mode: Mode,
    clipboard: Option<String>,
    message: Option<(String, Instant)>,
    last_click: Option<(usize, Instant)>,
    hover_btn: Option<(Btn, Instant)>,
}

impl State {
    fn new(start: String) -> State {
        let mut s = State {
            cwd: "/".to_string(),
            all: Vec::new(),
            vis: Vec::new(),
            total_visible: 0,
            selected: 0,
            scroll: 0,
            show_hidden: false,
            back: Vec::new(),
            fwd: Vec::new(),
            mode: Mode::Normal,
            clipboard: None,
            message: None,
            last_click: None,
            hover_btn: None,
        };
        let p = normalize_path(&start);
        if is_existing_dir(&p) {
            s.cwd = p;
        } else {
            let fallback = if is_existing_dir(HOME_DIR) {
                HOME_DIR.to_string()
            } else {
                nearest_existing_dir(&p)
            };
            s.cwd = fallback;
            s.set_message(format!("Каталог не найден: {}", p));
        }
        s.reload();
        s
    }

    fn set_message(&mut self, msg: impl Into<String>) {
        self.message = Some((msg.into(), Instant::now()));
    }

    fn set_view(&mut self) {
        let (v, total) = visible_entries(&self.all, self.show_hidden);
        self.total_visible = total;
        self.vis = v;
        if self.vis.is_empty() {
            self.selected = 0;
        } else if self.selected >= self.vis.len() {
            self.selected = self.vis.len() - 1;
        }
        self.clamp_scroll();
    }

    fn clamp_scroll(&mut self) {
        let max = self.vis.len().saturating_sub(VISIBLE_ROWS);
        if self.scroll > max {
            self.scroll = max;
        }
        if self.scroll > self.selected {
            self.scroll = self.selected;
        }
        if self.selected >= self.scroll + VISIBLE_ROWS {
            self.scroll = self.selected + 1 - VISIBLE_ROWS;
        }
    }

    fn reload(&mut self) {
        match list_dir(&self.cwd) {
            Ok(all) => {
                self.all = all;
            }
            Err(e) => {
                self.all.clear();
                self.set_message(format!("Не удалось открыть {}: {}", self.cwd, e));
            }
        }
        self.set_view();
    }

    fn go_to(&mut self, path: &str) {
        let p = normalize_path(path);
        if !is_existing_dir(&p) {
            if fs::metadata(&p).map(|m| m.is_file()).unwrap_or(false) {
                self.set_message(format!("Это файл, а не папка: {}", p));
                return;
            }
            let fallback = nearest_existing_dir(&p);
            if fallback == self.cwd {
                self.set_message(format!("Нет такой папки: {}", p));
                self.reload();
                return;
            }
            self.back.push(self.cwd.clone());
            self.fwd.clear();
            self.cwd = fallback.clone();
            self.selected = 0;
            self.scroll = 0;
            self.set_message(format!("Нет такой папки: {} — открываю {}", p, fallback));
            self.reload();
            return;
        }
        if p == self.cwd {
            self.message = None;
            self.reload();
            return;
        }
        self.back.push(self.cwd.clone());
        self.fwd.clear();
        self.cwd = p;
        self.selected = 0;
        self.scroll = 0;
        self.message = None;
        self.reload();
    }

    fn navigate_history(&mut self, back: bool) {
        let mut skipped: Option<String> = None;
        loop {
            let next = if back { self.back.pop() } else { self.fwd.pop() };
            let p = match next {
                Some(p) => normalize_path(&p),
                None => {
                    if let Some(s) = skipped {
                        self.set_message(format!("Папка больше не существует: {}", s));
                    }
                    return;
                }
            };
            if is_existing_dir(&p) {
                if back {
                    self.fwd.push(self.cwd.clone());
                } else {
                    self.back.push(self.cwd.clone());
                }
                self.cwd = p;
                self.selected = 0;
                self.scroll = 0;
                self.message = None;
                self.reload();
                if let Some(s) = skipped {
                    self.set_message(format!("Пропущена исчезнувшая папка: {}", s));
                }
                return;
            }
            if skipped.is_none() {
                skipped = Some(p);
            }
        }
    }

    fn go_back(&mut self) {
        self.navigate_history(true);
    }

    fn go_forward(&mut self) {
        self.navigate_history(false);
    }

    fn go_up(&mut self) {
        if let Some(p) = parent_path(&self.cwd) {
            self.go_to(&p);
        }
    }

    fn go_home(&mut self) {
        self.go_to(HOME_DIR);
    }

    fn open_trash(&mut self) {
        match trash_dir() {
            Some(p) => {
                let path = normalize_path(&p.to_string_lossy());
                self.go_to(&path);
            }
            None => self.set_message("Корзина недоступна: не удалось создать каталог"),
        }
    }

    fn selected_entry(&self) -> Option<Entry> {
        self.vis.get(self.selected).cloned()
    }

    fn open_selected(&mut self) {
        let e = match self.selected_entry() {
            Some(e) => e,
            None => return,
        };
        let p = join_path(&self.cwd, &e.name);
        if e.is_dir {
            self.go_to(&p);
            return;
        }
        if e.broken {
            self.set_message(format!("Битая ссылка: {}", e.name));
            return;
        }
        match Command::new(KOS_OPEN)
            .arg(&p)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(_) => self.set_message(format!("Открываю: {}", e.name)),
            Err(err) => self.set_message(format!("Не удалось открыть {}: {}", e.name, err)),
        }
    }

    fn open_terminal(&mut self) {
        match Command::new(KOS_TERM)
            .arg("-D")
            .arg(&self.cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
        {
            Ok(_) => {}
            Err(err) => self.set_message(format!("Не удалось запустить терминал: {}", err)),
        }
    }

    fn copy_selected(&mut self) {
        if let Some(e) = self.selected_entry() {
            let p = join_path(&self.cwd, &e.name);
            self.clipboard = Some(p.clone());
            self.set_message(format!("Скопировано: {}", e.name));
        }
    }

    fn paste(&mut self) {
        let src = match self.clipboard.clone() {
            Some(s) => s,
            None => {
                self.set_message("Буфер обмена пуст");
                return;
            }
        };
        let src_path = Path::new(&src);
        if !src_path.exists() && fs::symlink_metadata(src_path).is_err() {
            self.set_message(format!("Источник не найден: {}", src));
            return;
        }
        let name = basename(&src);
        let dest = unique_path(&self.cwd, &name, &HashSet::new());
        if normalize_path(&dest) == normalize_path(&src) {
            self.set_message("Файл уже находится в этой папке");
            return;
        }
        let dest_path = Path::new(&dest);
        let is_dir_src = fs::symlink_metadata(src_path)
            .map(|m| m.is_dir())
            .unwrap_or(false);
        if is_dir_src && normalize_path(&self.cwd).starts_with(&normalize_path(&src)) {
            self.set_message("Нельзя копировать папку внутрь себя");
            return;
        }
        match copy_recursive(src_path, dest_path, 0) {
            Ok(_) => {
                self.set_message(format!("Вставлено: {}", basename(&dest)));
                self.reload();
            }
            Err(e) => {
                let _ = remove_recursive(dest_path);
                self.set_message(format!("Не удалось вставить: {}", e));
                self.reload();
            }
        }
    }

    fn start_delete(&mut self) {
        if self.selected_entry().is_some() {
            self.mode = Mode::ConfirmDelete;
        }
    }

    fn confirm_delete(&mut self) {
        self.mode = Mode::Normal;
        let e = match self.selected_entry() {
            Some(e) => e,
            None => return,
        };
        let p = join_path(&self.cwd, &e.name);
        let np = normalize_path(&p);
        if np == "/" || np == "/persist" || np == "/disk" || np == "/root" || np == "/etc" {
            self.set_message(format!("Нельзя удалить системный каталог: {}", np));
            return;
        }
        match move_to_trash(Path::new(&p)) {
            Ok(dest) => {
                self.set_message(format!(
                    "В корзине: {}",
                    dest.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
                ));
                self.reload();
            }
            Err(err) => {
                self.set_message(err);
                self.reload();
            }
        }
    }

    fn start_rename(&mut self) {
        if let Some(e) = self.selected_entry() {
            self.mode = Mode::Rename(e.name);
        }
    }

    fn commit_rename(&mut self, new_name: &str) {
        self.mode = Mode::Normal;
        let e = match self.selected_entry() {
            Some(e) => e,
            None => return,
        };
        let name = match sanitize_name(new_name) {
            Ok(n) => n,
            Err(err) => {
                self.set_message(err);
                return;
            }
        };
        if name == e.name {
            return;
        }
        let src = join_path(&self.cwd, &e.name);
        let dst = join_path(&self.cwd, &name);
        if fs::symlink_metadata(&dst).is_ok() {
            self.set_message(format!("Уже существует: {}", name));
            return;
        }
        match fs::rename(&src, &dst) {
            Ok(_) => {
                self.reload();
                if let Some(pos) = self.vis.iter().position(|x| x.name == name) {
                    self.selected = pos;
                    self.clamp_scroll();
                }
                self.set_message(format!("Переименовано: {}", name));
            }
            Err(err) => self.set_message(format!("Не удалось переименовать: {}", err)),
        }
    }

    fn start_new_folder(&mut self) {
        self.mode = Mode::NewFolder("Новая папка".to_string());
    }

    fn commit_new_folder(&mut self, name: &str) {
        self.mode = Mode::Normal;
        let name = match sanitize_name(name) {
            Ok(n) => n,
            Err(err) => {
                self.set_message(err);
                return;
            }
        };
        let dest = unique_path(&self.cwd, &name, &HashSet::new());
        match fs::create_dir(&dest) {
            Ok(_) => {
                let made = basename(&dest);
                self.reload();
                if let Some(pos) = self.vis.iter().position(|x| x.name == made) {
                    self.selected = pos;
                    self.clamp_scroll();
                }
                self.set_message(format!("Создана папка: {}", made));
            }
            Err(err) => self.set_message(format!("Не удалось создать папку: {}", err)),
        }
    }

    fn refresh_theme(&mut self) -> Theme {
        load_theme()
    }

    fn step_selection(&mut self, delta: i32) {
        if self.vis.is_empty() {
            return;
        }
        let n = self.vis.len() as i32;
        let next = (self.selected as i32 + delta).clamp(0, n - 1) as usize;
        self.selected = next;
        self.clamp_scroll();
    }
}

// --- раскладка и кнопки --------------------------------------------------------
#[derive(Clone, Copy, PartialEq)]
enum Btn {
    Back,
    Forward,
    Up,
    Home,
    Refresh,
    NewFolder,
    Delete,
    Terminal,
}

struct Layout {
    w: i32,
    h: i32,
    addr: SdlRect,
    sidebar: SdlRect,
    list: SdlRect,
    rows_y: i32,
    buttons: Vec<(Btn, SdlRect)>,
    hidden_btn: SdlRect,
}

const BTN_Y: i32 = 36;
const BTN_H: i32 = 32;
const ADDR_Y: i32 = 72;
const ADDR_H: i32 = 28;
const BODY_Y: i32 = 108;
const SIDEBAR_X: i32 = 12;
const SIDEBAR_W: i32 = 180;
const LIST_X: i32 = 204;
const SIDEBAR_ROW: i32 = 30;

fn compute_layout(win_w: i32, win_h: i32) -> Layout {
    let w = win_w.max(320);
    let h = win_h.max(260);
    let (btn_w, gap) = if w < 400 { (30, 4) } else { (36, 6) };
    let mut buttons = Vec::new();
    let mut x = 12;
    for b in [Btn::Back, Btn::Forward, Btn::Up, Btn::Home, Btn::Refresh] {
        buttons.push((b, SdlRect { x, y: BTN_Y, w: btn_w, h: BTN_H }));
        x += btn_w + gap;
    }
    let mut rx = (w - 12).max(12);
    for b in [Btn::Terminal, Btn::Delete, Btn::NewFolder] {
        rx -= btn_w;
        buttons.push((b, SdlRect { x: rx, y: BTN_Y, w: btn_w, h: BTN_H }));
        rx -= gap;
    }
    let list_w = (w - 12 - LIST_X).max(240);
    let body_h = (h - BODY_Y - 28).max(160);
    Layout {
        w,
        h,
        addr: SdlRect { x: 12, y: ADDR_Y, w: (w - 24).max(240), h: ADDR_H },
        sidebar: SdlRect { x: SIDEBAR_X, y: BODY_Y, w: SIDEBAR_W, h: body_h },
        list: SdlRect { x: LIST_X, y: BODY_Y, w: list_w, h: body_h },
        rows_y: BODY_Y + LIST_HEAD_H,
        buttons,
        hidden_btn: SdlRect { x: (w - 24 - 158).max(12), y: 7, w: 158, h: 22 },
    }
}

struct SidebarItem {
    label: &'static str,
    icon: &'static str,
    path: String,
    trash: bool,
}

const PLACES: [(&str, &str, &str); 7] = [
    ("Дом", "home", HOME_DIR),
    ("/persist", "folder", "/persist"),
    ("/disk", "folder", "/disk"),
    ("/run/kos", "folder", "/run/kos"),
    ("/etc/kos", "folder", "/etc/kos"),
    ("/usr/share/kos", "folder", "/usr/share/kos"),
    ("Корень /", "files", "/"),
];

fn sidebar_items() -> Vec<SidebarItem> {
    let mut items: Vec<SidebarItem> = PLACES
        .iter()
        .filter(|(_, _, path)| is_existing_dir(path))
        .map(|(label, icon, path)| SidebarItem {
            label,
            icon,
            path: (*path).to_string(),
            trash: false,
        })
        .collect();
    items.push(SidebarItem {
        label: "Корзина",
        icon: "trash",
        path: trash_display_path(),
        trash: true,
    });
    items
}

fn sidebar_row_rect(l: &Layout, i: usize) -> Option<SdlRect> {
    let sb = l.sidebar;
    let y = sb.y + 24 + i as i32 * SIDEBAR_ROW;
    if y + SIDEBAR_ROW > sb.y + sb.h {
        return None;
    }
    Some(SdlRect { x: sb.x + 4, y, w: sb.w - 8, h: SIDEBAR_ROW - 2 })
}

fn button_label(b: Btn) -> &'static str {
    match b {
        Btn::Back => "Назад",
        Btn::Forward => "Вперёд",
        Btn::Up => "Вверх",
        Btn::Home => "Домой",
        Btn::Refresh => "Обновить",
        Btn::NewFolder => "Новая папка",
        Btn::Delete => "Удалить",
        Btn::Terminal => "Терминал",
    }
}

fn button_icon(b: Btn) -> &'static str {
    match b {
        Btn::Back => "back",
        Btn::Forward => "forward",
        Btn::Up => "up",
        Btn::Home => "home",
        Btn::Refresh => "refresh",
        Btn::NewFolder => "folder",
        Btn::Delete => "trash",
        Btn::Terminal => "term",
    }
}

fn btn_is_enabled(b: Btn, st: &State) -> bool {
    match b {
        Btn::Back => !st.back.is_empty(),
        Btn::Forward => !st.fwd.is_empty(),
        Btn::Up => parent_path(&st.cwd).is_some(),
        Btn::Delete => st.selected_entry().is_some(),
        _ => true,
    }
}

fn in_rect(r: SdlRect, x: i32, y: i32) -> bool {
    x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h
}

fn scroll_bar(renderer: *mut c_void, l: &Layout, st: &State, t: &Theme) {
    let total = st.vis.len();
    if total <= VISIBLE_ROWS {
        return;
    }
    let track_h = VISIBLE_ROWS as i32 * ROW_H;
    let bx = l.list.x + l.list.w - 6;
    fill(renderer, bx, l.rows_y, 4, track_h, t.bg_deep, 255);
    let thumb_h = ((VISIBLE_ROWS as i32 * track_h) / total as i32).max(20);
    let max_scroll = (total - VISIBLE_ROWS) as i32;
    let ty = l.rows_y + ((track_h - thumb_h) * st.scroll as i32) / max_scroll.max(1);
    fill(renderer, bx, ty, 4, thumb_h, t.border_hi, 255);
}

fn draw_ui(
    renderer: *mut c_void,
    l: &Layout,
    st: &State,
    t: &Theme,
    fonts: &Fonts,
    icons: &mut Icons,
    mouse: (i32, i32),
) {
    fill(renderer, 0, 0, l.w, l.h, t.bg, 255);

    // Заголовок
    fill(renderer, 0, 0, l.w, 36, t.bg_deep, 255);
    fill(renderer, 0, 35, l.w, 1, t.border, 255);
    icons.draw(renderer, 24, "files", 10, 6, 24);
    draw_text_vcenter(renderer, fonts.f_title, "kOS Файлы", 42, 18, t.accent);
    let ht = if st.show_hidden { "Скрытые: вкл" } else { "Скрытые: выкл" };
    let hover_hidden = in_rect(l.hidden_btn, mouse.0, mouse.1);
    fill(renderer, l.hidden_btn.x, l.hidden_btn.y, l.hidden_btn.w, l.hidden_btn.h,
        if hover_hidden { t.panel_alt } else { t.panel }, 255);
    frame(renderer, l.hidden_btn.x, l.hidden_btn.y, l.hidden_btn.w, l.hidden_btn.h,
        if st.show_hidden { t.accent } else { t.border }, 255, 1);
    draw_text_vcenter(renderer, fonts.f_small, ht, l.hidden_btn.x + 8, l.hidden_btn.y + 11,
        if st.show_hidden { t.accent } else { t.muted });

    // Тулбар: только иконки, подписи — во всплывающей подсказке.
    for &(b, r) in &l.buttons {
        let hover = in_rect(r, mouse.0, mouse.1) && st.mode == Mode::Normal;
        let enabled = btn_is_enabled(b, st);
        let hot = hover && enabled;
        fill(renderer, r.x, r.y, r.w, r.h, if hot { t.panel_alt } else { t.panel }, 255);
        frame(renderer, r.x, r.y, r.w, r.h, if hot { t.accent } else { t.border }, 255, 1);
        icons.draw(renderer, 24, button_icon(b), r.x + (r.w - 18) / 2, r.y + (r.h - 18) / 2, 18);
    }

    // Адресная строка
    let editing_path = matches!(st.mode, Mode::PathInput(_));
    fill(renderer, l.addr.x, l.addr.y, l.addr.w, l.addr.h, t.bg_deep, 255);
    frame(renderer, l.addr.x, l.addr.y, l.addr.w, l.addr.h,
        if editing_path { t.accent } else { t.border }, 255, 1);
    match &st.mode {
        Mode::PathInput(s) => {
            let shown = truncate_start(fonts.f_main, &format!("{}|", s), l.addr.w - 20);
            draw_text_vcenter(renderer, fonts.f_main, &shown, l.addr.x + 10, l.addr.y + l.addr.h / 2, t.text_bright);
        }
        _ => {
            let p = truncate_start(fonts.f_main, &st.cwd, l.addr.w - 20);
            draw_text_vcenter(renderer, fonts.f_main, &p, l.addr.x + 10, l.addr.y + l.addr.h / 2, t.text);
        }
    }

    // Сайдбар
    let sb = l.sidebar;
    fill(renderer, sb.x, sb.y, sb.w, sb.h, t.panel, 255);
    frame(renderer, sb.x, sb.y, sb.w, sb.h, t.border, 255, 1);
    draw_text(renderer, fonts.f_small, "МЕСТА", sb.x + 10, sb.y + 6, t.muted);
    let cwd_norm = normalize_path(&st.cwd);
    for (i, item) in sidebar_items().iter().enumerate() {
        let r = match sidebar_row_rect(l, i) {
            Some(r) => r,
            None => break,
        };
        let active = normalize_path(&item.path) == cwd_norm;
        let hover = in_rect(r, mouse.0, mouse.1);
        if active || hover {
            fill(renderer, r.x, r.y, r.w, r.h,
                if active { t.panel_alt } else { t.panel }, 255);
        }
        if active {
            fill(renderer, r.x, r.y, 3, r.h, t.accent, 255);
        }
        icons.draw(renderer, 24, item.icon, r.x + 8, r.y + (r.h - 20) / 2, 20);
        let txt = truncate_to_width(fonts.f_main, item.label, r.w - 40);
        draw_text_vcenter(renderer, fonts.f_main, &txt, r.x + 34, r.y + r.h / 2,
            if active { t.text_bright } else { t.text });
    }

    // Список
    let li = l.list;
    fill(renderer, li.x, li.y, li.w, li.h, t.panel, 255);
    frame(renderer, li.x, li.y, li.w, li.h, t.border, 255, 1);
    draw_text(renderer, fonts.f_small, "Имя", li.x + 34, li.y + 5, t.muted);
    draw_text_right(renderer, fonts.f_small, "Размер", li.x + li.w - 150, li.y + 11, t.muted);
    draw_text_right(renderer, fonts.f_small, "Изменён", li.x + li.w - 18, li.y + 11, t.muted);
    fill(renderer, li.x + 1, li.y + LIST_HEAD_H - 1, li.w - 2, 1, t.border, 255);

    if st.vis.is_empty() {
        draw_text_vcenter(renderer, fonts.f_main, "Папка пуста", li.x + 34, l.rows_y + 24, t.dim);
    }
    for row in 0..VISIBLE_ROWS {
        let idx = st.scroll + row;
        let e = match st.vis.get(idx) {
            Some(e) => e,
            None => break,
        };
        let y = l.rows_y + row as i32 * ROW_H;
        let r = SdlRect { x: li.x + 2, y, w: li.w - 8, h: ROW_H - 1 };
        let selected = idx == st.selected;
        let hover = in_rect(r, mouse.0, mouse.1);
        if selected {
            fill(renderer, r.x, r.y, r.w, r.h, t.panel_alt, 255);
            fill(renderer, r.x, r.y, 3, r.h, t.accent, 255);
        } else if hover {
            fill(renderer, r.x, r.y, r.w, r.h, t.bg_deep, 180);
        }
        icons.draw(renderer, 24, e.icon(), r.x + 8, r.y + (r.h - 20) / 2, 20);
        let name_color = if e.broken {
            t.urgent
        } else if e.is_dir {
            t.accent2
        } else if selected {
            t.text_bright
        } else {
            t.text
        };
        let name = truncate_to_width(fonts.f_main, &e.name, li.w - 34 - 170);
        draw_text_vcenter(renderer, fonts.f_main, &name, r.x + 34, r.y + r.h / 2, name_color);
        if e.is_link && !e.broken && e.is_dir {
            let mark = truncate_to_width(fonts.f_small, "→", 16);
            draw_text_vcenter(renderer, fonts.f_small, &mark, r.x + 34 + text_width(fonts.f_main, &name) + 4, r.y + r.h / 2, t.muted);
        }
        let size = truncate_to_width(fonts.f_main, &e.size_text(), 110);
        draw_text_right(renderer, fonts.f_main, &size, li.x + li.w - 150, r.y + r.h / 2, t.muted);
        let date = e.date_text();
        draw_text_right(renderer, fonts.f_main, &date, li.x + li.w - 18, r.y + r.h / 2, t.muted);
    }
    scroll_bar(renderer, l, st, t);

    // Строка состояния
    let status_y = l.h - 24;
    fill(renderer, 12, status_y, (l.w - 24).max(240), 20, t.bg_deep, 255);
    let mut left = if st.total_visible > MAX_ENTRIES {
        format!("Показаны первые {} из {} (папка большая)", MAX_ENTRIES, st.total_visible)
    } else {
        format!("Объектов: {}", st.vis.len())
    };
    if let Some(e) = st.selected_entry() {
        left.push_str(&format!("  •  {}", e.name));
    }
    let left = truncate_to_width(fonts.f_small, &left, 660);
    draw_text_vcenter(renderer, fonts.f_small, &left, 16, status_y + 10, t.muted);
    if let Some(c) = &st.clipboard {
        let right = format!("Буфер: {}", basename(c));
        let right = truncate_to_width(fonts.f_small, &right, 240);
        draw_text_right(renderer, fonts.f_small, &right, l.w - 16, status_y + 10, t.dim);
    }

    // Модальные окна
    match &st.mode {
        Mode::Normal => {}
        Mode::PathInput(s) => modal_input(renderer, t, fonts, l, "Перейти к пути", s, "Enter — перейти, Esc — отмена"),
        Mode::Rename(s) => modal_input(renderer, t, fonts, l, "Переименовать", s, "Enter — сохранить, Esc — отмена"),
        Mode::NewFolder(s) => modal_input(renderer, t, fonts, l, "Новая папка", s, "Enter — создать, Esc — отмена"),
        Mode::ConfirmDelete => {
            let e = st.selected_entry();
            let name = e.map(|x| x.name).unwrap_or_default();
            modal_confirm(renderer, t, fonts, l, &format!("В корзину: {}?", name));
        }
    }

    // Сообщение
    if let Some((msg, at)) = &st.message {
        if at.elapsed() < Duration::from_secs(5) {
            let w = 520.min(l.w - 40);
            let x = (l.w - w) / 2;
            let y = l.h - 64;
            fill(renderer, x, y, w, 30, t.panel_alt, 245);
            frame(renderer, x, y, w, 30, t.accent, 255, 1);
            let txt = truncate_to_width(fonts.f_small, msg, w - 20);
            draw_text_vcenter(renderer, fonts.f_small, &txt, x + 10, y + 15, t.text_bright);
        }
    }

    // Всплывающая подсказка кнопки тулбара.
    if let Some((b, at)) = st.hover_btn {
        if st.mode == Mode::Normal && at.elapsed() >= Duration::from_millis(350) {
            if let Some(&(_, r)) = l.buttons.iter().find(|(bb, _)| *bb == b) {
                let label = button_label(b);
                let (tw, th) = text_size(fonts.f_small, label);
                let w = tw + 16;
                let h = th + 8;
                let x = (r.x + (r.w - w) / 2).clamp(4, (l.w - w - 4).max(4));
                let y = r.y + r.h + 4;
                fill(renderer, x, y, w, h, t.panel_alt, 250);
                frame(renderer, x, y, w, h, t.border_hi, 255, 1);
                draw_text_vcenter(renderer, fonts.f_small, label, x + 8, y + h / 2, t.text_bright);
            }
        }
    }
}

fn modal_rect(l: &Layout) -> SdlRect {
    SdlRect { x: (l.w - 480) / 2, y: (l.h - 150) / 2, w: 480, h: 150 }
}

fn modal_input(renderer: *mut c_void, t: &Theme, fonts: &Fonts, l: &Layout, title: &str, value: &str, hint: &str) {
    let r = modal_rect(l);
    fill(renderer, r.x, r.y, r.w, r.h, t.panel, 255);
    frame(renderer, r.x, r.y, r.w, r.h, t.accent, 255, 2);
    draw_text(renderer, fonts.f_title, title, r.x + 16, r.y + 12, t.accent);
    let field = SdlRect { x: r.x + 16, y: r.y + 48, w: r.w - 32, h: 32 };
    fill(renderer, field.x, field.y, field.w, field.h, t.bg_deep, 255);
    frame(renderer, field.x, field.y, field.w, field.h, t.border_hi, 255, 1);
    let shown = truncate_start(fonts.f_main, &format!("{}|", value), field.w - 16);
    draw_text_vcenter(renderer, fonts.f_main, &shown, field.x + 8, field.y + field.h / 2, t.text_bright);
    draw_text(renderer, fonts.f_small, hint, r.x + 16, r.y + 96, t.muted);
}

fn modal_confirm(renderer: *mut c_void, t: &Theme, fonts: &Fonts, l: &Layout, question: &str) {
    let r = modal_rect(l);
    fill(renderer, r.x, r.y, r.w, r.h, t.panel, 255);
    frame(renderer, r.x, r.y, r.w, r.h, t.accent, 255, 2);
    draw_text(renderer, fonts.f_title, "Удалить в корзину", r.x + 16, r.y + 12, t.accent);
    let q = truncate_to_width(fonts.f_main, question, r.w - 32);
    draw_text(renderer, fonts.f_main, &q, r.x + 16, r.y + 48, t.text_bright);
    draw_text(renderer, fonts.f_small, "Файл можно вернуть из Корзины.", r.x + 16, r.y + 82, t.muted);
    let yes = SdlRect { x: r.x + 16, y: r.y + 106, w: 180, h: 30 };
    let no = SdlRect { x: r.x + 208, y: r.y + 106, w: 180, h: 30 };
    fill(renderer, yes.x, yes.y, yes.w, yes.h, t.panel_alt, 255);
    frame(renderer, yes.x, yes.y, yes.w, yes.h, t.accent, 255, 1);
    draw_text_vcenter(renderer, fonts.f_main, "Enter — удалить", yes.x + 16, yes.y + 15, t.text_bright);
    fill(renderer, no.x, no.y, no.w, no.h, t.panel, 255);
    frame(renderer, no.x, no.y, no.w, no.h, t.border, 255, 1);
    draw_text_vcenter(renderer, fonts.f_main, "Esc — отмена", no.x + 16, no.y + 15, t.text);
}

// --- цикл событий --------------------------------------------------------------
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

fn handle_click(l: &Layout, st: &mut State, mx: i32, my: i32, clicks: u8) {
    if in_rect(l.hidden_btn, mx, my) {
        st.show_hidden = !st.show_hidden;
        st.set_view();
        return;
    }
    for &(b, r) in &l.buttons {
        if in_rect(r, mx, my) {
            match b {
                Btn::Back => st.go_back(),
                Btn::Forward => st.go_forward(),
                Btn::Up => st.go_up(),
                Btn::Home => st.go_home(),
                Btn::Refresh => st.reload(),
                Btn::NewFolder => st.start_new_folder(),
                Btn::Delete => st.start_delete(),
                Btn::Terminal => st.open_terminal(),
            }
            return;
        }
    }
    if in_rect(l.addr, mx, my) {
        st.mode = Mode::PathInput(st.cwd.clone());
        return;
    }
    if in_rect(l.sidebar, mx, my) {
        for (i, item) in sidebar_items().iter().enumerate() {
            let r = match sidebar_row_rect(l, i) {
                Some(r) => r,
                None => break,
            };
            if in_rect(r, mx, my) {
                if item.trash {
                    st.open_trash();
                } else {
                    st.go_to(&item.path);
                }
                break;
            }
        }
        return;
    }
    if in_rect(l.list, mx, my) && my >= l.rows_y {
        let row = ((my - l.rows_y) / ROW_H) as usize;
        let idx = st.scroll + row;
        if idx < st.vis.len() {
            let now = Instant::now();
            let is_double = clicks >= 2
                || st
                    .last_click
                    .map(|(i, t)| i == idx && now.duration_since(t) < Duration::from_millis(400))
                    .unwrap_or(false);
            st.selected = idx;
            st.clamp_scroll();
            if is_double {
                st.last_click = None;
                st.open_selected();
            } else {
                st.last_click = Some((idx, now));
            }
        }
    }
}

fn handle_key(st: &mut State, sym: i32, mods: u16, running: &mut bool) {
    match &st.mode {
        Mode::PathInput(_) | Mode::Rename(_) | Mode::NewFolder(_) => {
            match sym {
                SDLK_ESCAPE => st.mode = Mode::Normal,
                SDLK_RETURN => {
                    let mode = st.mode.clone();
                    match mode {
                        Mode::PathInput(s) => {
                            st.mode = Mode::Normal;
                            let p = resolve_input(&st.cwd, &s);
                            st.go_to(&p);
                        }
                        Mode::Rename(s) => st.commit_rename(&s),
                        Mode::NewFolder(s) => st.commit_new_folder(&s),
                        _ => {}
                    }
                }
                SDLK_BACKSPACE => {
                    if let Mode::PathInput(s) | Mode::Rename(s) | Mode::NewFolder(s) = &mut st.mode {
                        s.pop();
                    }
                }
                _ => {}
            }
            return;
        }
        Mode::ConfirmDelete => {
            match sym {
                SDLK_RETURN => st.confirm_delete(),
                SDLK_ESCAPE => st.mode = Mode::Normal,
                _ => {}
            }
            return;
        }
        Mode::Normal => {}
    }
    let ctrl = mods & KMOD_CTRL != 0;
    let shift = mods & KMOD_SHIFT != 0;
    match sym {
        SDLK_ESCAPE => *running = false,
        SDLK_UP => st.step_selection(-1),
        SDLK_DOWN => st.step_selection(1),
        SDLK_HOME => st.step_selection(-(VISIBLE_ROWS as i32)),
        SDLK_END => st.step_selection(VISIBLE_ROWS as i32),
        SDLK_RETURN => st.open_selected(),
        SDLK_RIGHT => st.open_selected(),
        SDLK_BACKSPACE => st.go_up(),
        SDLK_LEFT => st.go_back(),
        SDLK_F2 => st.start_rename(),
        SDLK_F5 => st.reload(),
        SDLK_DELETE => st.start_delete(),
        _ => {
            if ctrl && shift && (sym == 'n' as i32 || sym == 'N' as i32) {
                st.start_new_folder();
            } else if ctrl && (sym == 'c' as i32 || sym == 'C' as i32) {
                st.copy_selected();
            } else if ctrl && (sym == 'v' as i32 || sym == 'V' as i32) {
                st.paste();
            } else if ctrl && (sym == 'r' as i32 || sym == 'R' as i32) {
                st.reload();
            } else if ctrl && (sym == 'h' as i32 || sym == 'H' as i32) {
                st.show_hidden = !st.show_hidden;
                st.set_view();
            }
        }
    }
}

fn run(start: String) -> Result<(), String> {
    unsafe {
        if SDL_InitSubSystem(SDL_INIT_VIDEO | SDL_INIT_EVENTS) != 0 {
            return Err(format!("SDL_Init: {}", sdl_error()));
        }
        let hint_name = CString::new("SDL_RENDER_SCALE_QUALITY").unwrap();
        let hint_val = CString::new("1").unwrap();
        SDL_SetHint(hint_name.as_ptr(), hint_val.as_ptr());
    }
    let fonts = Fonts::open();
    let title = CString::new("kOS Файлы").unwrap();
    let window = unsafe {
        SDL_CreateWindow(
            title.as_ptr(),
            SDL_WINDOWPOS_CENTERED,
            SDL_WINDOWPOS_CENTERED,
            WIN_W,
            WIN_H,
            SDL_WINDOW_SHOWN | SDL_WINDOW_RESIZABLE,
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
        SDL_StartTextInput();
    }

    let mut win_w = WIN_W;
    let mut win_h = WIN_H;
    unsafe {
        SDL_GetWindowSize(window, &mut win_w, &mut win_h);
    }
    if win_w <= 0 || win_h <= 0 {
        win_w = WIN_W;
        win_h = WIN_H;
    }
    let mut layout = compute_layout(win_w, win_h);
    let mut state = State::new(start);
    let mut theme = state.refresh_theme();
    let mut icons = Icons::new();
    let mut mouse = (0, 0);
    let mut dirty = true;
    let mut hover_ready = false;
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
                            SDL_WINDOWEVENT_SIZE_CHANGED => {
                                SDL_GetWindowSize(window, &mut win_w, &mut win_h);
                                if win_w > 0 && win_h > 0 {
                                    layout = compute_layout(win_w, win_h);
                                }
                                dirty = true;
                            }
                            SDL_WINDOWEVENT_EXPOSED => dirty = true,
                            _ => {}
                        }
                    }
                    SDL_MOUSEMOTION => {
                        mouse = (buf_i32(&ev.0, 20), buf_i32(&ev.0, 24));
                        dirty = true;
                    }
                    SDL_MOUSEBUTTONDOWN => {
                        let button = ev.0[16];
                        let clicks = ev.0[18];
                        let mx = buf_i32(&ev.0, 20);
                        let my = buf_i32(&ev.0, 24);
                        if button == 1 {
                            mouse = (mx, my);
                            if matches!(state.mode, Mode::Normal) {
                                handle_click(&layout, &mut state, mx, my, clicks);
                            } else if matches!(state.mode, Mode::ConfirmDelete) {
                                let r = modal_rect(&layout);
                                let yes = SdlRect { x: r.x + 16, y: r.y + 106, w: 180, h: 30 };
                                let no = SdlRect { x: r.x + 208, y: r.y + 106, w: 180, h: 30 };
                                if in_rect(yes, mx, my) {
                                    state.confirm_delete();
                                } else if in_rect(no, mx, my) {
                                    state.mode = Mode::Normal;
                                }
                            } else {
                                state.mode = Mode::Normal;
                            }
                            dirty = true;
                        }
                    }
                    SDL_MOUSEWHEEL => {
                        let dy = buf_i32(&ev.0, 20);
                        if dy != 0 && state.mode == Mode::Normal {
                            let max = state.vis.len().saturating_sub(VISIBLE_ROWS) as i32;
                            let next = (state.scroll as i32 - dy * 3).clamp(0, max.max(0));
                            state.scroll = next as usize;
                            dirty = true;
                        }
                    }
                    SDL_TEXTINPUT => {
                        let bytes = &ev.0[12..44];
                        let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
                        if let Ok(s) = std::str::from_utf8(&bytes[..end]) {
                            let clean: String = s.chars().filter(|c| !c.is_control()).collect();
                            if let Mode::PathInput(t) | Mode::Rename(t) | Mode::NewFolder(t) =
                                &mut state.mode
                            {
                                if t.chars().count() < 180 {
                                    t.push_str(&clean);
                                }
                                dirty = true;
                            }
                        }
                    }
                    SDL_KEYDOWN => {
                        let sym = buf_i32(&ev.0, 20);
                        let mods = buf_u16(&ev.0, 24);
                        handle_key(&mut state, sym, mods, &mut running);
                        dirty = true;
                    }
                    _ => {}
                }
            }
        }

        let hover_now = if state.mode == Mode::Normal {
            layout
                .buttons
                .iter()
                .find(|(_, r)| in_rect(*r, mouse.0, mouse.1))
                .map(|(b, _)| *b)
        } else {
            None
        };
        match (state.hover_btn, hover_now) {
            (Some((b, _)), Some(nb)) if b == nb => {}
            (_, Some(nb)) => {
                state.hover_btn = Some((nb, Instant::now()));
                hover_ready = false;
                dirty = true;
            }
            (_, None) => {
                if state.hover_btn.take().is_some() {
                    hover_ready = false;
                    dirty = true;
                }
            }
        }
        if let Some((_, at)) = state.hover_btn {
            if !hover_ready && at.elapsed() >= Duration::from_millis(350) {
                hover_ready = true;
                dirty = true;
            }
        }

        if let Some((_, at)) = &state.message {
            if at.elapsed() >= Duration::from_secs(5) {
                state.message = None;
                dirty = true;
            }
        }

        if dirty {
            // подхватить смену темы день/ночь
            let fresh = load_theme();
            if fresh.bg != theme.bg || fresh.panel != theme.panel || fresh.accent != theme.accent {
                theme = fresh;
            }
            draw_ui(renderer, &layout, &state, &theme, &fonts, &mut icons, mouse);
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

fn print_help() {
    println!("kos-files-gui {} — графический файловый менеджер kOS (SDL2)", VERSION);
    println!("Использование: kos-files-gui [--path DIR] [--help] [--version]");
    println!();
    println!("Клавиатура:");
    println!("  стрелки        — выбор файла");
    println!("  Enter / двойной клик — открыть папку или файл (/usr/bin/kos-open)");
    println!("  Backspace      — на уровень вверх");
    println!("  F2             — переименовать");
    println!("  F5 / Ctrl+R    — обновить");
    println!("  Delete         — переместить в корзину (с подтверждением)");
    println!("  Ctrl+Shift+N   — новая папка");
    println!("  Ctrl+C/Ctrl+V  — копировать/вставить");
    println!("  Ctrl+H         — показать скрытые файлы");
    println!("  Esc            — отмена / выход");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut start = HOME_DIR.to_string();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print_help();
                return;
            }
            "-V" | "--version" => {
                println!("kos-files-gui {}", VERSION);
                return;
            }
            "--path" => {
                if i + 1 < args.len() {
                    start = args[i + 1].clone();
                    i += 1;
                } else {
                    eprintln!("kos-files-gui: --path требует каталог");
                    std::process::exit(2);
                }
            }
            other => {
                if let Some(p) = other.strip_prefix("--path=") {
                    start = p.to_string();
                } else if !other.starts_with('-') {
                    start = other.to_string();
                }
            }
        }
        i += 1;
    }

    if std::env::var_os("SDL_VIDEODRIVER").is_none()
        && std::env::var_os("WAYLAND_DISPLAY").is_some()
    {
        std::env::set_var("SDL_VIDEODRIVER", "wayland");
    }
    std::env::set_var("SDL_APP_NAME", APP_ID);
    std::env::set_var("SDL_VIDEO_WAYLAND_WMCLASS", APP_ID);
    std::env::set_var("SDL_VIDEO_X11_WMCLASS", APP_ID);

    if let Err(e) = run(start) {
        eprintln!("kos-files-gui: {}", e);
        std::process::exit(1);
    }
}

// --- тесты --------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, is_dir: bool, size: u64) -> Entry {
        Entry {
            name: name.to_string(),
            is_dir,
            is_link: false,
            broken: false,
            size,
            mtime: None,
        }
    }

    #[test]
    fn theme_parsing_reads_values_and_ignores_garbage() {
        let t = parse_theme(
            "# comment\nKOS_BG=\"#010203\"\nKOS_ACCENT='#a0b0c0'\nKOS_PANEL_ALT=#112233\nBAD=x\nKOS_TEXT=nothex\n",
        );
        assert_eq!(t.bg, (1, 2, 3));
        assert_eq!(t.accent, (0xa0, 0xb0, 0xc0));
        assert_eq!(t.panel_alt, (0x11, 0x22, 0x33));
        assert_eq!(t.text, Theme::default().text);
        let d = parse_theme("");
        assert_eq!(d.bg, (0x0d, 0x09, 0x06));
    }

    #[test]
    fn normalize_path_clamps_above_root() {
        assert_eq!(normalize_path("/"), "/");
        assert_eq!(normalize_path("/../../etc/../etc/kos"), "/etc/kos");
        assert_eq!(normalize_path("/root//./projects/../docs/"), "/root/docs");
        assert_eq!(normalize_path(""), "/");
        assert_eq!(normalize_path("a/../.."), "/");
        assert_eq!(normalize_path("/.."), "/");
        assert_eq!(normalize_path("/persist/../persist"), "/persist");
    }

    #[test]
    fn parent_path_stops_at_root() {
        assert_eq!(parent_path("/"), None);
        assert_eq!(parent_path("/root"), Some("/".to_string()));
        assert_eq!(parent_path("/root/projects"), Some("/root".to_string()));
        assert_eq!(parent_path("/root/projects/"), Some("/root".to_string()));
        assert_eq!(parent_path("/.."), None);
    }

    #[test]
    fn join_path_handles_absolute_and_parent() {
        assert_eq!(join_path("/root", "file.txt"), "/root/file.txt");
        assert_eq!(join_path("/root", "../etc"), "/etc");
        assert_eq!(join_path("/", ".."), "/");
        assert_eq!(join_path("/root", "/etc/kos"), "/etc/kos");
        assert_eq!(join_path("/root", ""), "/root");
    }

    #[test]
    fn resolve_input_expands_home_and_relative() {
        assert_eq!(resolve_input("/root", "~/docs"), "/root/docs");
        assert_eq!(resolve_input("/root", "~"), "/root");
        assert_eq!(resolve_input("/root", "docs/../music"), "/root/music");
        assert_eq!(resolve_input("/root", "/etc/kos"), "/etc/kos");
        assert_eq!(resolve_input("/root", "  "), "/root");
        assert_eq!(resolve_input("/root", "../../x"), "/x");
    }

    #[test]
    fn sanitize_name_rejects_bad_input() {
        assert_eq!(sanitize_name("  report.txt ").unwrap(), "report.txt");
        assert_eq!(sanitize_name("Новая папка").unwrap(), "Новая папка");
        assert!(sanitize_name("").is_err());
        assert!(sanitize_name("   ").is_err());
        assert!(sanitize_name(".").is_err());
        assert!(sanitize_name("..").is_err());
        assert!(sanitize_name("a/b").is_err());
        assert!(sanitize_name("a\\b").is_err());
        assert!(sanitize_name("a\0b").is_err());
        assert!(sanitize_name(&"x".repeat(256)).is_err());
    }

    #[test]
    fn format_size_units() {
        assert_eq!(format_size(0), "0 Б");
        assert_eq!(format_size(512), "512 Б");
        assert_eq!(format_size(1023), "1023 Б");
        assert_eq!(format_size(1024), "1.0 КБ");
        assert_eq!(format_size(1536), "1.5 КБ");
        assert_eq!(format_size(1024 * 1024), "1.0 МБ");
        assert_eq!(format_size(5 * 1024 * 1024 * 1024), "5.0 ГБ");
    }

    #[test]
    fn format_date_known_dates() {
        assert_eq!(format_date(0), "1970-01-01 00:00");
        assert_eq!(format_date(86400 + 3661), "1970-01-02 01:01");
        // 2024-02-29 12:34 UTC (високосный год)
        assert_eq!(format_date(1709210040), "2024-02-29 12:34");
        assert_eq!(format_date(951782400), "2000-02-29 00:00");
    }

    #[test]
    fn sort_puts_dirs_first_then_case_insensitive_name() {
        let mut v = vec![
            entry("beta.txt", false, 1),
            entry("zeta", true, 0),
            entry("Alpha", false, 1),
            entry("alpha2", true, 0),
            entry("apple", false, 1),
        ];
        sort_entries(&mut v);
        let names: Vec<&str> = v.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["alpha2", "zeta", "Alpha", "apple", "beta.txt"]);
    }

    #[test]
    fn visible_entries_filters_hidden_and_limits() {
        let all = vec![
            entry(".bashrc", false, 1),
            entry("a", false, 1),
            entry(".config", true, 0),
            entry("b", false, 1),
        ];
        let (v, total) = visible_entries(&all, false);
        assert_eq!(total, 2);
        assert_eq!(v.len(), 2);
        assert!(v.iter().all(|e| !e.name.starts_with('.')));
        let (v, total) = visible_entries(&all, true);
        assert_eq!(total, 4);
        assert_eq!(v.len(), 4);

        let mut many: Vec<Entry> = (0..MAX_ENTRIES + 7)
            .map(|i| entry(&format!("f{:04}", i), false, 1))
            .collect();
        let (v, total) = visible_entries(&many, false);
        assert_eq!(total, MAX_ENTRIES + 7);
        assert_eq!(v.len(), MAX_ENTRIES);
        many.clear();
    }

    #[test]
    fn basename_and_unique_naming() {
        assert_eq!(basename("/root/docs/a.txt"), "a.txt");
        assert_eq!(basename("/root/"), "root");
        assert_eq!(basename("/"), "/");
        let taken: HashSet<String> = ["a.txt".to_string()].into_iter().collect();
        let u = unique_path("/nonexistent_dir_xyz", "a.txt", &taken);
        assert_eq!(u, "/nonexistent_dir_xyz/a (2).txt");
        let u = unique_path("/nonexistent_dir_xyz", "plain", &taken);
        assert_eq!(u, "/nonexistent_dir_xyz/plain");
    }

    #[test]
    fn entry_icon_classification() {
        assert_eq!(entry("docs", true, 0).icon(), "folder");
        assert_eq!(entry("photo.PNG", false, 10).icon(), "file-image");
        assert_eq!(entry("notes.txt", false, 10).icon(), "file-text");
        assert_eq!(entry("archive.bin", false, 10).icon(), "file");
        let mut broken = entry("link", false, 0);
        broken.broken = true;
        assert_eq!(broken.icon(), "file");
        assert_eq!(broken.size_text(), "битая ссылка");
        assert_eq!(entry("docs", true, 0).size_text(), "—");
    }

    #[test]
    fn trash_candidates_are_safe_paths() {
        assert_eq!(normalize_path(TRASH_CANDIDATES[0]), "/persist/.Trash");
        assert_eq!(normalize_path(TRASH_CANDIDATES[1]), "/run/kos/.Trash");
        assert_eq!(trash_display_path(), trash_display_path());
        assert!(TRASH_CANDIDATES.contains(&trash_display_path().as_str()));
    }

    #[test]
    fn nearest_existing_dir_walks_up_to_root() {
        assert_eq!(nearest_existing_dir("/"), "/");
        assert_eq!(nearest_existing_dir("/definitely/not/here"), "/");
        assert_eq!(nearest_existing_dir("/definitely/not/here/../../.."), "/");
    }

    #[test]
    fn sidebar_lists_only_existing_places_and_trash() {
        let items = sidebar_items();
        assert!(!items.is_empty());
        let last = items.last().unwrap();
        assert!(last.trash);
        assert_eq!(last.label, "Корзина");
        for item in &items[..items.len() - 1] {
            assert!(!item.trash);
            assert!(
                is_existing_dir(&item.path),
                "закладка ведёт в несуществующий каталог: {}",
                item.path
            );
        }
    }

    #[test]
    fn selection_steps_and_scroll_clamp() {
        let mut st = State {
            cwd: "/".to_string(),
            all: Vec::new(),
            vis: (0..40).map(|i| entry(&format!("f{}", i), false, 1)).collect(),
            total_visible: 40,
            selected: 0,
            scroll: 0,
            show_hidden: false,
            back: Vec::new(),
            fwd: Vec::new(),
            mode: Mode::Normal,
            clipboard: None,
            message: None,
            last_click: None,
            hover_btn: None,
        };
        st.step_selection(-1);
        assert_eq!(st.selected, 0);
        for _ in 0..25 {
            st.step_selection(1);
        }
        assert_eq!(st.selected, 25);
        assert_eq!(st.scroll, 25 + 1 - VISIBLE_ROWS);
        st.step_selection(-30);
        assert_eq!(st.selected, 0);
        assert_eq!(st.scroll, 0);
        st.selected = 39;
        st.clamp_scroll();
        assert_eq!(st.scroll, 40 - VISIBLE_ROWS);
    }

    #[test]
    fn go_to_missing_folder_falls_back_to_nearest_existing() {
        let mut st = State {
            cwd: "/".to_string(),
            all: Vec::new(),
            vis: Vec::new(),
            total_visible: 0,
            selected: 0,
            scroll: 0,
            show_hidden: false,
            back: Vec::new(),
            fwd: Vec::new(),
            mode: Mode::Normal,
            clipboard: None,
            message: None,
            last_click: None,
            hover_btn: None,
        };
        st.go_to("/definitely/not/here/child");
        assert_eq!(st.cwd, "/");
        assert!(st.back.is_empty());
        let msg = st.message.as_ref().map(|(m, _)| m.clone()).unwrap_or_default();
        assert!(msg.contains("Нет такой папки"), "{}", msg);

        st.message = None;
        st.back.push("/definitely/not/here".to_string());
        st.go_back();
        assert_eq!(st.cwd, "/");
        assert!(st.back.is_empty());
        assert!(st.fwd.is_empty());
        let msg = st.message.as_ref().map(|(m, _)| m.clone()).unwrap_or_default();
        assert!(msg.contains("больше не существует"), "{}", msg);
    }

    #[test]
    fn list_dir_sorts_and_handles_missing() {
        let dir = std::env::temp_dir().join(format!("kos-files-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("b_dir")).unwrap();
        fs::create_dir_all(dir.join("a_dir")).unwrap();
        fs::write(dir.join("z.txt"), b"hello").unwrap();
        fs::write(dir.join(".hidden"), b"x").unwrap();
        let list = list_dir(dir.to_str().unwrap()).unwrap();
        let names: Vec<&str> = list.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["a_dir", "b_dir", ".hidden", "z.txt"]);
        let (vis, total) = visible_entries(&list, false);
        assert_eq!(total, 3);
        assert_eq!(vis[0].name, "a_dir");
        assert!(vis[0].is_dir);
        let txt = list.iter().find(|e| e.name == "z.txt").unwrap();
        assert_eq!(txt.size, 5);
        assert!(list_dir("/definitely/not/here").is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}
