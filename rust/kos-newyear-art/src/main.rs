// kOS — новогодние спрайты (PNG) в лёгких окнах SDL2.
// Режимы: dash (ёлка+подпись на фоне обоев), welcome (ёлка+подарки),
// salute (анимация салюта по PNG-кадрам; --seconds/--until — авто-закрытие).
// Вся графика — готовые PNG-спрайты.
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_void};
use std::path::Path;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const SDL_INIT_VIDEO: u32 = 0x20;
const SDL_INIT_EVENTS: u32 = 0x4000;
const SDL_WINDOW_SHOWN: u32 = 0x4;
const SDL_WINDOW_BORDERLESS: u32 = 0x10;
const SDL_RENDERER_SOFTWARE: u32 = 1;
const SDL_BLENDMODE_BLEND: c_int = 1;
const IMG_INIT_PNG: c_int = 2;
const SDL_QUIT: u32 = 0x100;
const SDL_KEYDOWN: u32 = 0x300;
const SDLK_RETURN: i32 = 13;
const SDLK_ESCAPE: i32 = 27;
const SDLK_Q: i32 = 113;

#[repr(C)]
struct SdlRect { x: i32, y: i32, w: i32, h: i32 }

extern "C" {
    fn SDL_InitSubSystem(flags: u32) -> c_int;
    fn SDL_GetError() -> *const c_char;
    fn SDL_SetHint(name: *const c_char, value: *const c_char) -> c_int;
    fn SDL_CreateWindow(title: *const c_char, x: c_int, y: c_int, w: c_int, h: c_int, flags: u32) -> *mut c_void;
    fn SDL_DestroyWindow(window: *mut c_void);
    fn SDL_CreateRenderer(window: *mut c_void, index: c_int, flags: u32) -> *mut c_void;
    fn SDL_DestroyRenderer(renderer: *mut c_void);
    fn SDL_SetRenderDrawColor(renderer: *mut c_void, r: u8, g: u8, b: u8, a: u8) -> c_int;
    fn SDL_SetRenderDrawBlendMode(renderer: *mut c_void, blend: c_int) -> c_int;
    fn SDL_RenderClear(renderer: *mut c_void) -> c_int;
    fn SDL_RenderPresent(renderer: *mut c_void);
    fn SDL_PollEvent(event: *mut c_void) -> c_int;
    fn SDL_Delay(ms: u32);
    fn SDL_CreateTextureFromSurface(renderer: *mut c_void, surface: *mut c_void) -> *mut c_void;
    fn SDL_FreeSurface(surface: *mut c_void);
    fn SDL_QueryTexture(texture: *mut c_void, format: *mut u32, access: *mut c_int, w: *mut c_int, h: *mut c_int) -> c_int;
    fn SDL_RenderCopy(renderer: *mut c_void, texture: *mut c_void, srcrect: *const SdlRect, dstrect: *const SdlRect) -> c_int;
    fn SDL_DestroyTexture(texture: *mut c_void);
    fn IMG_Init(flags: c_int) -> c_int;
    fn IMG_Load(file: *const c_char) -> *mut c_void;
    fn IMG_SavePNG(surface: *mut c_void, file: *const c_char) -> c_int;
    fn SDL_CreateRGBSurfaceWithFormat(flags: u32, w: c_int, h: c_int, depth: c_int, format: u32) -> *mut c_void;
    fn SDL_CreateSoftwareRenderer(surface: *mut c_void) -> *mut c_void;
    fn getppid() -> i32;
}

fn sdl_error() -> String {
    unsafe {
        let e = SDL_GetError();
        if e.is_null() { "unknown SDL error".into() } else { CStr::from_ptr(e).to_string_lossy().into_owned() }
    }
}

struct WindowGuard(*mut c_void);
impl Drop for WindowGuard { fn drop(&mut self) { unsafe { SDL_DestroyWindow(self.0) } } }
struct RendererGuard(*mut c_void);
impl Drop for RendererGuard { fn drop(&mut self) { unsafe { SDL_DestroyRenderer(self.0) } } }
struct TexGuard(*mut c_void);
impl Drop for TexGuard { fn drop(&mut self) { unsafe { SDL_DestroyTexture(self.0) } } }

fn load_tex(renderer: *mut c_void, path: &str) -> Result<TexGuard, String> {
    let cpath = CString::new(path).map_err(|_| "bad path".to_string())?;
    unsafe {
        let surf = IMG_Load(cpath.as_ptr());
        if surf.is_null() { return Err(format!("IMG_Load {}: {}", path, sdl_error())); }
        let tex = SDL_CreateTextureFromSurface(renderer, surf);
        SDL_FreeSurface(surf);
        if tex.is_null() { return Err(format!("texture {}: {}", path, sdl_error())); }
        Ok(TexGuard(tex))
    }
}

fn tex_size(tex: *mut c_void) -> (i32, i32) {
    let (mut w, mut h) = (0, 0);
    unsafe { SDL_QueryTexture(tex, std::ptr::null_mut(), std::ptr::null_mut(), &mut w, &mut h); }
    (w, h)
}

fn theme_value(key: &str, default: &str) -> String {
    if let Ok(text) = std::fs::read_to_string("/run/kos/theme.env") {
        for line in text.lines() {
            if let Some(v) = line.strip_prefix(&format!("{}=", key)) {
                let v = v.trim().trim_matches('"').trim_matches('\'');
                if !v.is_empty() { return v.to_string(); }
            }
        }
    }
    default.to_string()
}

fn draw_png(renderer: *mut c_void, tex: *mut c_void, dst: SdlRect) {
    unsafe { SDL_RenderCopy(renderer, tex, std::ptr::null(), &dst); }
}

fn open_window(app_id: &str, title: &str, w: i32, h: i32) -> Result<(*mut c_void, *mut c_void), String> {
    if std::env::var_os("SDL_VIDEODRIVER").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_some() {
        std::env::set_var("SDL_VIDEODRIVER", "wayland");
    }
    std::env::set_var("SDL_APP_NAME", app_id);
    std::env::set_var("SDL_VIDEO_WAYLAND_WMCLASS", app_id);
    std::env::set_var("SDL_VIDEO_X11_WMCLASS", app_id);
    unsafe {
        if SDL_InitSubSystem(SDL_INIT_VIDEO | SDL_INIT_EVENTS) != 0 {
            return Err(format!("SDL_Init: {}", sdl_error()));
        }
        let hn = CString::new("SDL_RENDER_SCALE_QUALITY").unwrap();
        let hv = CString::new("0").unwrap();
        SDL_SetHint(hn.as_ptr(), hv.as_ptr());
        IMG_Init(IMG_INIT_PNG);
        let ctitle = CString::new(title).unwrap();
        let window = SDL_CreateWindow(ctitle.as_ptr(), 0, 0, w, h, SDL_WINDOW_SHOWN | SDL_WINDOW_BORDERLESS);
        if window.is_null() { return Err(format!("window: {}", sdl_error())); }
        let mut renderer = SDL_CreateRenderer(window, -1, SDL_RENDERER_SOFTWARE);
        if renderer.is_null() { renderer = SDL_CreateRenderer(window, -1, 0); }
        if renderer.is_null() { SDL_DestroyWindow(window); return Err(format!("renderer: {}", sdl_error())); }
        SDL_SetRenderDrawBlendMode(renderer, SDL_BLENDMODE_BLEND);
        Ok((window, renderer))
    }
}

fn run_dash() -> Result<(), String> {
    const W: i32 = 360;
    const H: i32 = 200;
    const X: f64 = 204.0;
    const Y: f64 = 324.0;
    let (window, renderer) = open_window("kos-newyear-dash", "kOS — Новый год", W, H)?;
    let _wg = WindowGuard(window);
    let _rg = RendererGuard(renderer);
    let sprite = load_tex(renderer, "/usr/share/kos/festive/dash-newyear.png")?;
    let wp_path = theme_value("KOS_WALLPAPER", "/etc/kos/wallpaper.png");
    let wallpaper = load_tex(renderer, &wp_path).ok();
    let mut running = true;
    while running {
        let mut ev = [0u8; 64];
        unsafe {
            while SDL_PollEvent(ev.as_mut_ptr() as *mut c_void) != 0 {
                let et = u32::from_ne_bytes([ev[0], ev[1], ev[2], ev[3]]);
                if et == SDL_QUIT { running = false; }
            }
            SDL_SetRenderDrawColor(renderer, 10, 8, 6, 255);
            SDL_RenderClear(renderer);
        }
        if let Some(wp) = &wallpaper {
            let (ww, wh) = tex_size(wp.0);
            if ww > 0 && wh > 0 {
                // wbg -s растягивает обои на весь экран 1280x800 — берём
                // соответствующий прямоугольник обоев, чтобы окно сливалось с фоном.
                let kx = ww as f64 / 1280.0;
                let ky = wh as f64 / 800.0;
                let sx = (X * kx).floor() as i32;
                let sy = (Y * ky).floor() as i32;
                let src_w = ((W as f64) * kx).ceil() as i32;
                let src_h = ((H as f64) * ky).ceil() as i32;
                let src = SdlRect { x: sx.max(0), y: sy.max(0), w: src_w.min(ww), h: src_h.min(wh) };
                let dst = SdlRect { x: 0, y: 0, w: W, h: H };
                unsafe { SDL_RenderCopy(renderer, wp.0, &src, &dst); }
            }
        }
        draw_png(renderer, sprite.0, SdlRect { x: 0, y: 0, w: W, h: H });
        unsafe { SDL_RenderPresent(renderer); }
        unsafe { SDL_Delay(50); }
    }
    Ok(())
}

fn run_welcome() -> Result<(), String> {
    const W: i32 = 320;
    const H: i32 = 240;
    let (window, renderer) = open_window("kos-newyear-welcome", "kOS — Новый год", W, H)?;
    let _wg = WindowGuard(window);
    let _rg = RendererGuard(renderer);
    let sprite = load_tex(renderer, "/usr/share/kos/festive/welcome-newyear.png")?;
    let mut running = true;
    while running {
        if unsafe { getppid() } == 1 { break; }
        let mut ev = [0u8; 64];
        unsafe {
            while SDL_PollEvent(ev.as_mut_ptr() as *mut c_void) != 0 {
                let et = u32::from_ne_bytes([ev[0], ev[1], ev[2], ev[3]]);
                if et == SDL_QUIT { running = false; }
            }
            SDL_SetRenderDrawColor(renderer, 18, 12, 8, 255);
            SDL_RenderClear(renderer);
        }
        draw_png(renderer, sprite.0, SdlRect { x: 0, y: 0, w: W, h: H });
        unsafe { SDL_RenderPresent(renderer); SDL_Delay(80); }
    }
    Ok(())
}

fn run_salute(args: &[String]) -> Result<(), String> {
    let mut auto_stop_secs: Option<u64> = None;
    let mut until_epoch: Option<u64> = None;
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        match flag {
            "--seconds" => {
                i += 1;
                let v = args.get(i).ok_or_else(|| "--seconds: нужно число секунд".to_string())?;
                auto_stop_secs = Some(v.parse::<u64>().map_err(|_| format!("--seconds: не число: {}", v))?);
            }
            "--until" => {
                i += 1;
                let v = args.get(i).ok_or_else(|| "--until: нужна эпоха в секундах".to_string())?;
                until_epoch = Some(v.parse::<u64>().map_err(|_| format!("--until: не число: {}", v))?);
            }
            other => return Err(format!("salute: неизвестный аргумент: {}", other)),
        }
        i += 1;
    }

    // Авто-закрытие: по монотонному таймеру от старта, чтобы окно салюта
    // гарантированно закрылось в дедлайн (00:02:00) и не осталось процессом.
    let auto_stop: Option<Instant> = if let Some(secs) = auto_stop_secs {
        if secs == 0 { return Ok(()); }
        let dur = Duration::from_secs(secs);
        Some(Instant::now().checked_add(dur).ok_or_else(|| "--seconds: слишком большой интервал".to_string())?)
    } else if let Some(until) = until_epoch {
        let deadline = UNIX_EPOCH + Duration::from_secs(until);
        let now = SystemTime::now();
        if deadline <= now { return Ok(()); }
        let dur = deadline.duration_since(now).unwrap_or(Duration::from_secs(0));
        Some(Instant::now().checked_add(dur).ok_or_else(|| "--until: слишком далёкий дедлайн".to_string())?)
    } else {
        None
    };

    const W: i32 = 740;
    const H: i32 = 550;
    let (window, renderer) = open_window("kos-newyear-salute", "kOS — салют", W, H)?;
    let _wg = WindowGuard(window);
    let _rg = RendererGuard(renderer);
    let mut frames: Vec<TexGuard> = Vec::new();
    for i in 0..12 {
        let p = format!("/usr/share/kos/festive/salute/salute-{:02}.png", i);
        if Path::new(&p).exists() {
            frames.push(load_tex(renderer, &p)?);
        }
    }
    if frames.is_empty() { return Err("нет PNG-кадров салюта".into()); }
    let mut running = true;
    let mut idx: usize = 0;
    let mut ticks: u32 = 0;
    while running {
        if let Some(dl) = auto_stop {
            if Instant::now() >= dl { break; }
        }
        let mut ev = [0u8; 64];
        unsafe {
            while SDL_PollEvent(ev.as_mut_ptr() as *mut c_void) != 0 {
                let et = u32::from_ne_bytes([ev[0], ev[1], ev[2], ev[3]]);
                if et == SDL_QUIT { running = false; }
                if et == SDL_KEYDOWN {
                    let sym = i32::from_ne_bytes([ev[20], ev[21], ev[22], ev[23]]);
                    if sym == SDLK_Q || sym == SDLK_ESCAPE { running = false; }
                    if sym == SDLK_RETURN { idx = 0; ticks = 0; }
                }
            }
            SDL_SetRenderDrawColor(renderer, 16, 10, 7, 255);
            SDL_RenderClear(renderer);
        }
        draw_png(renderer, frames[idx].0, SdlRect { x: 0, y: 0, w: W, h: H });
        let mut delay_ms: u32 = 30;
        if let Some(dl) = auto_stop {
            let now = Instant::now();
            if now >= dl { break; }
            let rem_ms = dl.duration_since(now).as_millis();
            if rem_ms < delay_ms as u128 {
                delay_ms = if rem_ms > 0 { rem_ms as u32 } else { 1 };
            }
        }
        unsafe { SDL_RenderPresent(renderer); SDL_Delay(delay_ms); }
        ticks += 1;
        if ticks % 4 == 0 { idx = (idx + 1) % frames.len(); }
    }
    Ok(())
}

fn run_wallpaper(args: &[String]) -> Result<(), String> {
    if args.len() < 8 {
        return Err("wallpaper: base out W H DX DY DW DH".into());
    }
    let base_path = &args[0];
    let out_path = &args[1];
    let w: i32 = args[2].parse().map_err(|_| "W")?;
    let h: i32 = args[3].parse().map_err(|_| "H")?;
    let dx: i32 = args[4].parse().map_err(|_| "DX")?;
    let dy: i32 = args[5].parse().map_err(|_| "DY")?;
    let dw: i32 = args[6].parse().map_err(|_| "DW")?;
    let dh: i32 = args[7].parse().map_err(|_| "DH")?;
    unsafe {
        IMG_Init(IMG_INIT_PNG);
        // 32-битная RGBA-поверхность + программный рендерер: композитим
        // обои под текущее разрешение экрана и вставляем PNG-спрайт dash.
        let surf = SDL_CreateRGBSurfaceWithFormat(0, w, h, 32, 0x16362004);
        if surf.is_null() { return Err(format!("surface: {}", sdl_error())); }
        let renderer = SDL_CreateSoftwareRenderer(surf);
        if renderer.is_null() { SDL_FreeSurface(surf); return Err(format!("sw renderer: {}", sdl_error())); }
        SDL_SetRenderDrawBlendMode(renderer, SDL_BLENDMODE_BLEND);
        SDL_SetRenderDrawColor(renderer, 10, 8, 6, 255);
        SDL_RenderClear(renderer);
        let base = load_tex(renderer, base_path)?;
        draw_png(renderer, base.0, SdlRect { x: 0, y: 0, w, h });
        let sprite = load_tex(renderer, "/usr/share/kos/festive/dash-newyear.png")?;
        // Как в kos-dash: содержимое чуть левее центра окна и ниже центра.
        let left = dx + (dw - 360) / 2 - 38;
        let top = dy + (dh - 200) / 2 + 35;
        draw_png(renderer, sprite.0, SdlRect { x: left.max(0), y: top.max(0), w: 360, h: 200 });
        drop(sprite);
        drop(base);
        let cpath = CString::new(out_path.as_str()).map_err(|_| "bad out")?;
        let rc = IMG_SavePNG(surf, cpath.as_ptr());
        SDL_DestroyRenderer(renderer);
        SDL_FreeSurface(surf);
        if rc != 0 { return Err(format!("IMG_SavePNG: {}", sdl_error())); }
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first().cloned().unwrap_or_else(|| "dash".to_string());
    let res = match mode.as_str() {
        "dash" => run_dash(),
        "welcome" => run_welcome(),
        "salute" => run_salute(&args[1..]),
        "wallpaper" => run_wallpaper(&args[1..]),
        _ => Err(format!("неизвестный режим: {}", mode)),
    };
    if let Err(e) = res {
        eprintln!("kos-newyear-art: {}", e);
        std::process::exit(1);
    }
}
