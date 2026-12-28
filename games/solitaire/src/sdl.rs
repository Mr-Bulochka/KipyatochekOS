// ==============================================================================
// kOS «Косынка» — минимальная обёртка над SDL2 (FFI без внешних крейтов)
// ==============================================================================
// Окно, программный рендерер, события клавиатуры/мыши. В QEMU нет GPU,
// поэтому по умолчанию берём SDL_RENDERER_SOFTWARE.

use std::ffi::{c_char, c_int, c_void, CStr, CString};

use crate::render::{Canvas, Color};

#[repr(C)]
#[derive(Copy, Clone)]
pub struct SdlRect {
    pub x: c_int,
    pub y: c_int,
    pub w: c_int,
    pub h: c_int,
}

/// SDL_Event — union размером 56 байт. Нам нужны только type/timestamp и
/// несколько полей из union; читаем их по смещениям.
#[repr(C, align(8))]
#[derive(Copy, Clone)]
pub struct SdlEvent {
    pub kind: u32,
    pub timestamp: u32,
    pub data: [u8; 48],
}

impl SdlEvent {
    pub fn kind(&self) -> u32 {
        self.kind
    }

    fn read_i32(&self, off: usize) -> i32 {
        i32::from_ne_bytes([
            self.data[off],
            self.data[off + 1],
            self.data[off + 2],
            self.data[off + 3],
        ])
    }

    fn read_u32(&self, off: usize) -> u32 {
        u32::from_ne_bytes([
            self.data[off],
            self.data[off + 1],
            self.data[off + 2],
            self.data[off + 3],
        ])
    }

    /// keysym.sym (SDL_KeyboardEvent: union начинается со смещения 8,
    /// keysym.sym лежит на смещении 20 от начала события).
    pub fn key_sym(&self) -> i32 {
        self.read_i32(12)
    }

    /// repeat (смещение 13 от начала события).
    pub fn key_repeat(&self) -> bool {
        self.data[5] != 0
    }

    /// SDL_MouseButtonEvent.button (смещение 16).
    pub fn mouse_button(&self) -> u8 {
        self.data[8]
    }

    /// SDL_MouseButtonEvent / SDL_MouseMotionEvent: x (смещение 20).
    pub fn mouse_x(&self) -> i32 {
        self.read_i32(12)
    }

    /// y (смещение 24).
    pub fn mouse_y(&self) -> i32 {
        self.read_i32(16)
    }

    /// SDL_WindowEvent.event (смещение 12).
    pub fn window_event(&self) -> u32 {
        self.read_u32(4)
    }
}

pub const SDL_QUIT: u32 = 0x100;
pub const SDL_WINDOWEVENT: u32 = 0x200;
pub const SDL_KEYDOWN: u32 = 0x300;
pub const SDL_MOUSEMOTION: u32 = 0x400;
pub const SDL_MOUSEBUTTONDOWN: u32 = 0x401;
pub const SDL_MOUSEBUTTONUP: u32 = 0x402;
pub const SDL_BUTTON_LEFT: u8 = 1;
pub const SDL_WINDOWEVENT_CLOSE: u32 = 14;

const SDL_INIT_VIDEO: u32 = 0x0000_0020;
const SDL_WINDOW_SHOWN: u32 = 0x0000_0004;
const SDL_WINDOW_RESIZABLE: u32 = 0x0000_0020;
const SDL_WINDOW_FULLSCREEN_DESKTOP: u32 = 0x0000_1001;
const SDL_WINDOWPOS_CENTERED: c_int = 0x2FFF_0000;
const SDL_RENDERER_SOFTWARE: u32 = 0x0000_0001;
const SDL_RENDERER_ACCELERATED: u32 = 0x0000_0002;
const SDL_RENDERER_PRESENTVSYNC: u32 = 0x0000_0004;
const SDL_BLENDMODE_BLEND: c_int = 1;

#[link(name = "SDL2-2.0")]
extern "C" {
    fn SDL_Init(flags: u32) -> c_int;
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
    fn SDL_SetWindowFullscreen(window: *mut c_void, flags: u32) -> c_int;
    fn SDL_GetWindowFlags(window: *mut c_void) -> u32;
    fn SDL_CreateRenderer(window: *mut c_void, index: c_int, flags: u32) -> *mut c_void;
    fn SDL_DestroyRenderer(renderer: *mut c_void);
    fn SDL_SetRenderDrawColor(renderer: *mut c_void, r: u8, g: u8, b: u8, a: u8) -> c_int;
    fn SDL_SetRenderDrawBlendMode(renderer: *mut c_void, blend_mode: c_int) -> c_int;
    fn SDL_RenderClear(renderer: *mut c_void) -> c_int;
    fn SDL_RenderFillRect(renderer: *mut c_void, rect: *const SdlRect) -> c_int;
    fn SDL_RenderPresent(renderer: *mut c_void);
    fn SDL_PollEvent(event: *mut SdlEvent) -> c_int;
    fn SDL_WaitEventTimeout(event: *mut SdlEvent, timeout: c_int) -> c_int;
    fn SDL_SetWindowTitle(window: *mut c_void, title: *const c_char);
}

fn error_string() -> String {
    unsafe {
        let p = SDL_GetError();
        if p.is_null() {
            "неизвестная ошибка SDL".to_string()
        } else {
            CStr::from_ptr(p).to_string_lossy().into_owned()
        }
    }
}

pub struct SdlBackend {
    window: *mut c_void,
    renderer: *mut c_void,
    width: i32,
    height: i32,
    fullscreen: bool,
    current_color: Option<Color>,
}

impl SdlBackend {
    pub fn new(width: i32, height: i32) -> Result<SdlBackend, String> {
        unsafe {
            let hint = |name: &str, value: &str| {
                if let (Ok(n), Ok(v)) = (CString::new(name), CString::new(value)) {
                    SDL_SetHint(n.as_ptr(), v.as_ptr());
                }
            };
            hint("SDL_VIDEO_WAYLAND_WMCLASS", "kos-solitaire");
            hint("SDL_VIDEO_X11_WMCLASS", "kos-solitaire");
            hint("SDL_APP_NAME", "kos-solitaire");
            hint("SDL_RENDER_SCALE_QUALITY", "0");
            hint("SDL_VIDEO_MINIMIZE_ON_FOCUS_LOSS", "0");

            if SDL_Init(SDL_INIT_VIDEO) != 0 {
                return Err(format!("SDL_Init: {}", error_string()));
            }

            let title = CString::new("kOS — Косынка").unwrap();
            let window = SDL_CreateWindow(
                title.as_ptr(),
                SDL_WINDOWPOS_CENTERED,
                SDL_WINDOWPOS_CENTERED,
                width,
                height,
                SDL_WINDOW_SHOWN | SDL_WINDOW_RESIZABLE,
            );
            if window.is_null() {
                let e = error_string();
                SDL_Quit();
                return Err(format!("SDL_CreateWindow: {}", e));
            }

            // Сначала программный рендерер (QEMU без GPU), потом пробуем GPU.
            let mut renderer = SDL_CreateRenderer(window, -1, SDL_RENDERER_SOFTWARE);
            if renderer.is_null() {
                renderer = SDL_CreateRenderer(
                    window,
                    -1,
                    SDL_RENDERER_ACCELERATED | SDL_RENDERER_PRESENTVSYNC,
                );
            }
            if renderer.is_null() {
                renderer = SDL_CreateRenderer(window, -1, 0);
            }
            if renderer.is_null() {
                let e = error_string();
                SDL_DestroyWindow(window);
                SDL_Quit();
                return Err(format!("SDL_CreateRenderer: {}", e));
            }
            SDL_SetRenderDrawBlendMode(renderer, SDL_BLENDMODE_BLEND);
            SDL_SetWindowTitle(window, title.as_ptr());

            let mut w = width;
            let mut h = height;
            SDL_GetWindowSize(window, &mut w, &mut h);

            Ok(SdlBackend {
                window,
                renderer,
                width: w,
                height: h,
                fullscreen: false,
                current_color: None,
            })
        }
    }

    pub fn size(&mut self) -> (i32, i32) {
        unsafe {
            let mut w = self.width;
            let mut h = self.height;
            SDL_GetWindowSize(self.window, &mut w, &mut h);
            if w > 0 && h > 0 {
                self.width = w;
                self.height = h;
            }
        }
        (self.width, self.height)
    }

    pub fn toggle_fullscreen(&mut self) {
        unsafe {
            self.fullscreen = !self.fullscreen;
            let flags = if self.fullscreen {
                SDL_WINDOW_FULLSCREEN_DESKTOP
            } else {
                0
            };
            SDL_SetWindowFullscreen(self.window, flags);
            let _ = SDL_GetWindowFlags(self.window);
        }
    }

    pub fn poll_event(&mut self) -> Option<SdlEvent> {
        unsafe {
            let mut ev = SdlEvent {
                kind: 0,
                timestamp: 0,
                data: [0; 48],
            };
            if SDL_PollEvent(&mut ev) != 0 {
                Some(ev)
            } else {
                None
            }
        }
    }

    pub fn wait_event_timeout(&mut self, timeout_ms: i32) -> Option<SdlEvent> {
        unsafe {
            let mut ev = SdlEvent {
                kind: 0,
                timestamp: 0,
                data: [0; 48],
            };
            if SDL_WaitEventTimeout(&mut ev, timeout_ms) != 0 {
                Some(ev)
            } else {
                None
            }
        }
    }

    pub fn begin_frame(&mut self) {
        unsafe {
            SDL_RenderClear(self.renderer);
        }
        self.current_color = None;
    }

    pub fn present(&mut self) {
        unsafe {
            SDL_RenderPresent(self.renderer);
        }
    }

    pub fn shutdown(&mut self) {
        unsafe {
            if !self.renderer.is_null() {
                SDL_DestroyRenderer(self.renderer);
                self.renderer = std::ptr::null_mut();
            }
            if !self.window.is_null() {
                SDL_DestroyWindow(self.window);
                self.window = std::ptr::null_mut();
            }
            SDL_Quit();
        }
    }
}

impl Canvas for SdlBackend {
    fn width(&self) -> i32 {
        self.width
    }

    fn height(&self) -> i32 {
        self.height
    }

    fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Color) {
        if w <= 0 || h <= 0 {
            return;
        }
        let rect = SdlRect { x, y, w, h };
        unsafe {
            if self.current_color != Some(color) {
                SDL_SetRenderDrawColor(self.renderer, color.r, color.g, color.b, color.a);
                self.current_color = Some(color);
            }
            SDL_RenderFillRect(self.renderer, &rect);
        }
    }
}
