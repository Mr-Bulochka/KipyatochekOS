// ==============================================================================
// kOS Snake — маленькая игра для kOS (SDL2, Rust, musl)
// ==============================================================================
// Змейка в тёплых кофейных цветах kOS. Управление:
//   стрелки / WASD — поворот;
//   мышь — змейка сама поворачивает к курсору, ЛКМ — цель/рестарт;
//   Space или ПКМ — пауза; R / Enter — заново; Esc — выход.
//
// Бинарник динамический (musl + SDL2): так он использует системные
// libSDL2-2.0.so.0 и libSDL2_ttf-2.0.so.0 из kOS. Текст рисует SDL2_ttf,
// звук — SDL2 Audio (ALSA). Сборка: build/build-snake.ps1 или
// rust/build-snake.sh (см. rust/build-snake.py).
// ==============================================================================

use std::collections::VecDeque;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::fs;
use std::ptr;

// --- размеры окна и поля ------------------------------------------------------
const WIN_W: i32 = 800;
const WIN_H: i32 = 600;
const CELL: i32 = 24;
const COLS: i32 = 30;
const ROWS: i32 = 20;
const FIELD_X: i32 = (WIN_W - COLS * CELL) / 2; // 40
const FIELD_Y: i32 = 76;

// --- палитра kOS --------------------------------------------------------------
const C_BG: (u8, u8, u8) = (0x12, 0x0c, 0x08);
const C_FIELD: (u8, u8, u8) = (0x1a, 0x12, 0x0c);
const C_GRID: (u8, u8, u8) = (0x22, 0x18, 0x10);
const C_BORDER: (u8, u8, u8) = (0x3a, 0x28, 0x19);
const C_ACCENT: (u8, u8, u8) = (0xef, 0xb1, 0x85);
const C_SNAKE: (u8, u8, u8) = (0xd9, 0x8b, 0x5f);
const C_SNAKE_TAIL: (u8, u8, u8) = (0x8a, 0x56, 0x38);
const C_FOOD: (u8, u8, u8) = (0xe0, 0xa9, 0x7a);
const C_TEXT: (u8, u8, u8) = (0xea, 0xdc, 0xcb);
const C_MUTE: (u8, u8, u8) = (0xa6, 0x92, 0x7e);

// --- константы SDL2 -----------------------------------------------------------
const SDL_INIT_AUDIO: u32 = 0x10;
const SDL_INIT_VIDEO: u32 = 0x20;
const SDL_INIT_EVENTS: u32 = 0x4000;
const SDL_WINDOW_SHOWN: u32 = 0x4;
const SDL_WINDOWPOS_CENTERED: c_int = 0x2fff0000;
const SDL_RENDERER_SOFTWARE: u32 = 0x1;
const SDL_BLENDMODE_BLEND: c_int = 1;
const SDL_AUDIO_S16LSB: u16 = 0x8010;
const SDL_AUDIO_ALLOW_FREQ_CHANNELS_SAMPLES: c_int = 0x1 | 0x4 | 0x8;

const SDL_QUIT: u32 = 0x100;
const SDL_KEYDOWN: u32 = 0x300;
const SDL_MOUSEMOTION: u32 = 0x400;
const SDL_MOUSEBUTTONDOWN: u32 = 0x401;

const SDLK_ESCAPE: u32 = 27;
const SDLK_RETURN: u32 = 13;
const SDLK_SPACE: u32 = 32;
const SDLK_A: u32 = 97;
const SDLK_D: u32 = 100;
const SDLK_P: u32 = 112;
const SDLK_R: u32 = 114;
const SDLK_S: u32 = 115;
const SDLK_W: u32 = 119;
const SDLK_RIGHT: u32 = 0x4000_004f;
const SDLK_LEFT: u32 = 0x4000_0050;
const SDLK_DOWN: u32 = 0x4000_0051;
const SDLK_UP: u32 = 0x4000_0052;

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

#[repr(C)]
struct SdlAudioSpec {
    freq: i32,
    format: u16,
    channels: u8,
    silence: u8,
    samples: u16,
    padding: u16,
    size: u32,
    callback: *mut c_void,
    userdata: *mut c_void,
}

// SDL_Event — 56 байт на 64-битных системах; берём с запасом и выравниванием.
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
    fn SDL_CreateRenderer(window: *mut c_void, index: c_int, flags: u32) -> *mut c_void;
    fn SDL_DestroyRenderer(renderer: *mut c_void);
    fn SDL_SetRenderDrawColor(renderer: *mut c_void, r: u8, g: u8, b: u8, a: u8) -> c_int;
    fn SDL_SetRenderDrawBlendMode(renderer: *mut c_void, blend: c_int) -> c_int;
    fn SDL_RenderClear(renderer: *mut c_void) -> c_int;
    fn SDL_RenderFillRect(renderer: *mut c_void, rect: *const SdlRect) -> c_int;
    fn SDL_RenderDrawRect(renderer: *mut c_void, rect: *const SdlRect) -> c_int;
    fn SDL_RenderDrawLine(renderer: *mut c_void, x1: c_int, y1: c_int, x2: c_int, y2: c_int) -> c_int;
    fn SDL_RenderPresent(renderer: *mut c_void);
    fn SDL_PollEvent(event: *mut c_void) -> c_int;
    fn SDL_Delay(ms: u32);
    fn SDL_GetTicks() -> u32;
    fn SDL_OpenAudioDevice(
        device: *const c_char,
        iscapture: c_int,
        desired: *const SdlAudioSpec,
        obtained: *mut SdlAudioSpec,
        allowed_changes: c_int,
    ) -> u32;
    fn SDL_QueueAudio(dev: u32, data: *const c_void, len: u32) -> c_int;
    fn SDL_PauseAudioDevice(dev: u32, pause_on: c_int);
    fn SDL_CloseAudioDevice(dev: u32);
    fn SDL_GetQueuedAudioSize(dev: u32) -> u32;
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

// --- шрифты SDL2_ttf ----------------------------------------------------------
struct Fonts {
    big: *mut c_void,
    med: *mut c_void,
    small: *mut c_void,
}

impl Fonts {
    fn open() -> Option<Fonts> {
        if unsafe { TTF_Init() } != 0 {
            return None;
        }
        // JetBrains Mono есть в kOS, DejaVu — запасной вариант.
        let bold = [
            "/usr/share/fonts/jetbrains-mono/JetBrainsMono-Bold.ttf",
            "/usr/share/fonts/dejavu/DejaVuSans-Bold.ttf",
            "/usr/share/fonts/dejavu/DejaVuSans.ttf",
        ];
        let regular = [
            "/usr/share/fonts/jetbrains-mono/JetBrainsMono-Regular.ttf",
            "/usr/share/fonts/dejavu/DejaVuSans.ttf",
        ];
        let big = open_first(&bold, 30);
        let med = open_first(&bold, 22);
        let small = open_first(&regular, 15);
        if big.is_null() || med.is_null() || small.is_null() {
            unsafe {
                if !big.is_null() {
                    TTF_CloseFont(big);
                }
                if !med.is_null() {
                    TTF_CloseFont(med);
                }
                if !small.is_null() {
                    TTF_CloseFont(small);
                }
                TTF_Quit();
            }
            return None;
        }
        Some(Fonts { big, med, small })
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        unsafe {
            TTF_CloseFont(self.big);
            TTF_CloseFont(self.med);
            TTF_CloseFont(self.small);
            TTF_Quit();
        }
    }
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

#[derive(Clone, Copy)]
enum Align {
    Left,
    Center,
    Right,
}

fn draw_text(
    renderer: *mut c_void,
    font: *mut c_void,
    text: &str,
    x: i32,
    y: i32,
    color: (u8, u8, u8),
    align: Align,
) {
    let ctext = match CString::new(text) {
        Ok(c) => c,
        Err(_) => return,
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
            return;
        }
        let tex = SDL_CreateTextureFromSurface(renderer, surf);
        SDL_FreeSurface(surf);
        if tex.is_null() {
            return;
        }
        let mut w = 0;
        let mut h = 0;
        SDL_QueryTexture(tex, ptr::null_mut(), ptr::null_mut(), &mut w, &mut h);
        let dx = match align {
            Align::Left => x,
            Align::Center => x - w / 2,
            Align::Right => x - w,
        };
        let dst = SdlRect { x: dx, y, w, h };
        SDL_RenderCopy(renderer, tex, ptr::null(), &dst);
        SDL_DestroyTexture(tex);
    }
}

// Запасные цифры 5x7 на случай, если шрифт не открылся.
const DIGITS: [[u8; 7]; 10] = [
    [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
    [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
    [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
    [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
    [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
    [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
    [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
    [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
    [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
    [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
];

fn draw_digits(renderer: *mut c_void, text: &str, x: i32, y: i32, scale: i32, color: (u8, u8, u8)) {
    unsafe {
        SDL_SetRenderDrawColor(renderer, color.0, color.1, color.2, 255);
    }
    let mut cx = x;
    for ch in text.chars() {
        if let Some(d) = ch.to_digit(10) {
            let rows = &DIGITS[d as usize];
            for (ry, row) in rows.iter().enumerate() {
                for rx in 0..5 {
                    if row & (1 << (4 - rx)) != 0 {
                        let r = SdlRect {
                            x: cx + rx * scale,
                            y: y + ry as i32 * scale,
                            w: scale,
                            h: scale,
                        };
                        unsafe {
                            SDL_RenderFillRect(renderer, &r);
                        }
                    }
                }
            }
        }
        cx += 6 * scale;
    }
}

// --- звук ---------------------------------------------------------------------
struct Audio {
    dev: u32,
    freq: i32,
    channels: u8,
}

impl Audio {
    fn open() -> Audio {
        let want = SdlAudioSpec {
            freq: 44100,
            format: SDL_AUDIO_S16LSB,
            channels: 1,
            silence: 0,
            samples: 1024,
            padding: 0,
            size: 0,
            callback: ptr::null_mut(),
            userdata: ptr::null_mut(),
        };
        let mut have = SdlAudioSpec {
            freq: 0,
            format: 0,
            channels: 0,
            silence: 0,
            samples: 0,
            padding: 0,
            size: 0,
            callback: ptr::null_mut(),
            userdata: ptr::null_mut(),
        };
        let dev = unsafe {
            SDL_OpenAudioDevice(
                ptr::null(),
                0,
                &want,
                &mut have,
                SDL_AUDIO_ALLOW_FREQ_CHANNELS_SAMPLES,
            )
        };
        if dev == 0 || have.format != SDL_AUDIO_S16LSB {
            if dev != 0 {
                unsafe { SDL_CloseAudioDevice(dev) };
            }
            return Audio {
                dev: 0,
                freq: 44100,
                channels: 1,
            };
        }
        unsafe { SDL_PauseAudioDevice(dev, 0) };
        Audio {
            dev,
            freq: have.freq,
            channels: have.channels,
        }
    }

    // Короткий квадратный сигнал с мягкими краями (чтобы не щёлкало).
    fn beep(&self, freq: f32, ms: u32, volume: f32) {
        if self.dev == 0 {
            return;
        }
        let queued = unsafe { SDL_GetQueuedAudioSize(self.dev) };
        if queued > (self.freq as u32) * 2 {
            return; // не копим очередь, если звук не успевает проигрываться
        }
        let n = (self.freq as u32 * ms / 1000).max(1) as usize;
        let mut samples: Vec<i16> = Vec::with_capacity(n * self.channels as usize);
        for i in 0..n {
            let t = i as f32 / self.freq as f32;
            let phase = (t * freq).fract();
            let wave = if phase < 0.5 { 1.0 } else { -1.0 };
            let edge = (i as f32 / 200.0).min(1.0) * ((n - i) as f32 / 200.0).min(1.0);
            let v = (wave * volume * edge * 32767.0 * 0.35) as i16;
            for _ in 0..self.channels {
                samples.push(v);
            }
        }
        unsafe {
            SDL_QueueAudio(
                self.dev,
                samples.as_ptr() as *const c_void,
                (samples.len() * 2) as u32,
            );
        }
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        if self.dev != 0 {
            unsafe { SDL_CloseAudioDevice(self.dev) };
        }
    }
}

// --- игровая логика -----------------------------------------------------------
#[derive(Clone, Copy, PartialEq, Debug)]
enum Dir {
    Up,
    Down,
    Left,
    Right,
}

impl Dir {
    fn delta(self) -> (i32, i32) {
        match self {
            Dir::Up => (0, -1),
            Dir::Down => (0, 1),
            Dir::Left => (-1, 0),
            Dir::Right => (1, 0),
        }
    }

    fn opposite(self) -> Dir {
        match self {
            Dir::Up => Dir::Down,
            Dir::Down => Dir::Up,
            Dir::Left => Dir::Right,
            Dir::Right => Dir::Left,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    Playing,
    Paused,
    GameOver,
}

#[derive(Clone, Copy)]
enum Sound {
    Eat,
    GameOver,
    Pause,
    Start,
}

struct Game {
    snake: VecDeque<(i32, i32)>,
    dir: Dir,
    next_dir: Dir,
    food: (i32, i32),
    score: u32,
    best: u32,
    state: State,
    tick_ms: u32,
    acc: u32,
    rng: u64,
    mouse_target: Option<(i32, i32)>,
    mouse_until: Option<u32>,
}

fn mouse_deadline_active(now: u32, until: u32) -> bool {
    (now.wrapping_sub(until) as i32) < 0
}

impl Game {
    fn new(now: u32, best: u32) -> Game {
        let mut g = Game {
            snake: VecDeque::new(),
            dir: Dir::Right,
            next_dir: Dir::Right,
            food: (0, 0),
            score: 0,
            best,
            state: State::Playing,
            tick_ms: 150,
            acc: 0,
            rng: (now as u64) ^ 0x9e37_79b9_7f4a_7c15,
            mouse_target: None,
            mouse_until: None,
        };
        g.reset();
        g
    }

    fn reset(&mut self) {
        self.snake.clear();
        let cx = COLS / 2;
        let cy = ROWS / 2;
        for i in 0..4 {
            self.snake.push_back((cx - i, cy));
        }
        self.dir = Dir::Right;
        self.next_dir = Dir::Right;
        self.score = 0;
        self.tick_ms = 150;
        self.acc = 0;
        self.state = State::Playing;
        self.mouse_target = None;
        self.mouse_until = None;
        self.spawn_food();
    }

    fn rand(&mut self) -> u64 {
        // xorshift64*: простой и предсказуемый генератор без зависимостей.
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn spawn_food(&mut self) {
        let mut free: Vec<(i32, i32)> = Vec::new();
        for y in 0..ROWS {
            for x in 0..COLS {
                if !self.snake.contains(&(x, y)) {
                    free.push((x, y));
                }
            }
        }
        if free.is_empty() {
            return;
        }
        let idx = (self.rand() % free.len() as u64) as usize;
        self.food = free[idx];
    }

    fn set_dir(&mut self, d: Dir) {
        if self.state != State::Playing {
            return;
        }
        if d != self.dir.opposite() {
            self.next_dir = d;
        }
    }

    fn toggle_pause(&mut self) -> Option<Sound> {
        match self.state {
            State::Playing => {
                self.state = State::Paused;
                Some(Sound::Pause)
            }
            State::Paused => {
                self.state = State::Playing;
                Some(Sound::Pause)
            }
            State::GameOver => None,
        }
    }

    fn restart(&mut self) -> Sound {
        self.reset();
        Sound::Start
    }

    // Мышь: если курсор недавно двигали, поворачиваем к нему на каждом шаге.
    fn steer_to_mouse(&mut self, now: u32) {
        let until = match self.mouse_until {
            Some(u) => u,
            None => return,
        };
        if !mouse_deadline_active(now, until) {
            return;
        }
        let (mx, my) = match self.mouse_target {
            Some(p) => p,
            None => return,
        };
        let (hx, hy) = match self.snake.front() {
            Some(p) => *p,
            None => return,
        };
        let cx = FIELD_X + hx * CELL + CELL / 2;
        let cy = FIELD_Y + hy * CELL + CELL / 2;
        let dx = mx - cx;
        let dy = my - cy;
        if dx.abs() <= CELL / 2 && dy.abs() <= CELL / 2 {
            return;
        }
        let horizontal = if dx > 0 {
            Some(Dir::Right)
        } else if dx < 0 {
            Some(Dir::Left)
        } else {
            None
        };
        let vertical = if dy > 0 {
            Some(Dir::Down)
        } else if dy < 0 {
            Some(Dir::Up)
        } else {
            None
        };
        let (first, second) = match (horizontal, vertical) {
            (Some(h), Some(v)) => {
                if dx.abs() >= dy.abs() {
                    (Some(h), Some(v))
                } else {
                    (Some(v), Some(h))
                }
            }
            (Some(h), None) => (Some(h), None),
            (None, Some(v)) => (Some(v), None),
            (None, None) => return,
        };
        for cand in [first, second].into_iter().flatten() {
            if cand != self.dir.opposite() {
                self.next_dir = cand;
                break;
            }
        }
    }

    fn step(&mut self, now: u32) -> Option<Sound> {
        self.steer_to_mouse(now);
        if self.next_dir != self.dir.opposite() {
            self.dir = self.next_dir;
        }
        let (dx, dy) = self.dir.delta();
        let (hx, hy) = *self.snake.front().unwrap();
        let head = (hx + dx, hy + dy);

        let eating = head == self.food;
        // Хвост в этом шаге уйдёт, поэтому в него врезаться можно.
        let mut body = self.snake.clone();
        if !eating {
            body.pop_back();
        }
        let hit_wall = head.0 < 0 || head.0 >= COLS || head.1 < 0 || head.1 >= ROWS;
        if hit_wall || body.contains(&head) {
            self.state = State::GameOver;
            if self.score > self.best {
                self.best = self.score;
                save_best(self.best);
            }
            return Some(Sound::GameOver);
        }

        self.snake.push_front(head);
        if eating {
            self.score += 10;
            if self.score > self.best {
                self.best = self.score;
                save_best(self.best);
            }
            self.tick_ms = (self.tick_ms - 4).max(70);
            if self.snake.len() >= (COLS * ROWS) as usize {
                self.state = State::GameOver;
                return Some(Sound::GameOver);
            }
            self.spawn_food();
            Some(Sound::Eat)
        } else {
            self.snake.pop_back();
            None
        }
    }
}

// Рекорд переживает перезагрузку, если есть диск /persist.
fn load_best() -> u32 {
    fs::read_to_string("/persist/snake.best")
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
        .unwrap_or(0)
}

fn save_best(best: u32) {
    let content = format!("{}\n", best);
    let tmp = "/persist/snake.best.tmp";
    if fs::write(tmp, &content).is_ok() {
        if fs::rename(tmp, "/persist/snake.best").is_err() {
            let _ = fs::remove_file(tmp);
            let _ = fs::write("/persist/snake.best", &content);
        }
    }
}

// --- отрисовка ----------------------------------------------------------------
fn set_color(renderer: *mut c_void, c: (u8, u8, u8), a: u8) {
    unsafe {
        SDL_SetRenderDrawColor(renderer, c.0, c.1, c.2, a);
    }
}

fn fill(renderer: *mut c_void, x: i32, y: i32, w: i32, h: i32) {
    let r = SdlRect { x, y, w, h };
    unsafe {
        SDL_RenderFillRect(renderer, &r);
    }
}

fn mix(a: (u8, u8, u8), b: (u8, u8, u8), t: f32) -> (u8, u8, u8) {
    let t = t.clamp(0.0, 1.0);
    (
        (a.0 as f32 + (b.0 as f32 - a.0 as f32) * t) as u8,
        (a.1 as f32 + (b.1 as f32 - a.1 as f32) * t) as u8,
        (a.2 as f32 + (b.2 as f32 - a.2 as f32) * t) as u8,
    )
}

fn render(renderer: *mut c_void, fonts: Option<&Fonts>, game: &Game, now: u32) {
    // Фон окна.
    set_color(renderer, C_BG, 255);
    unsafe {
        SDL_RenderClear(renderer);
    }

    // Поле и сетка.
    set_color(renderer, C_FIELD, 255);
    fill(
        renderer,
        FIELD_X - 4,
        FIELD_Y - 4,
        COLS * CELL + 8,
        ROWS * CELL + 8,
    );
    set_color(renderer, C_GRID, 255);
    for c in 1..COLS {
        let x = FIELD_X + c * CELL;
        unsafe {
            SDL_RenderDrawLine(renderer, x, FIELD_Y, x, FIELD_Y + ROWS * CELL);
        }
    }
    for r in 1..ROWS {
        let y = FIELD_Y + r * CELL;
        unsafe {
            SDL_RenderDrawLine(renderer, FIELD_X, y, FIELD_X + COLS * CELL, y);
        }
    }
    set_color(renderer, C_BORDER, 255);
    let border = SdlRect {
        x: FIELD_X - 4,
        y: FIELD_Y - 4,
        w: COLS * CELL + 8,
        h: ROWS * CELL + 8,
    };
    unsafe {
        SDL_RenderDrawRect(renderer, &border);
    }

    // Еда: пульсирующий квадратик с бликом.
    let pulse = ((now / 160) % 4) as i32;
    let inset = 4 + if pulse > 2 { 4 - pulse } else { pulse };
    let fx = FIELD_X + game.food.0 * CELL + inset;
    let fy = FIELD_Y + game.food.1 * CELL + inset;
    let fs = CELL - inset * 2;
    set_color(renderer, C_FOOD, 255);
    fill(renderer, fx, fy, fs, fs);
    set_color(renderer, C_TEXT, 255);
    fill(renderer, fx + 3, fy + 3, 4, 4);

    // Змейка: голова ярче, хвост темнее.
    let len = game.snake.len().max(1);
    for (i, (sx, sy)) in game.snake.iter().enumerate() {
        let t = i as f32 / (len - 1).max(1) as f32;
        let color = if i == 0 {
            C_ACCENT
        } else {
            mix(C_SNAKE, C_SNAKE_TAIL, t)
        };
        set_color(renderer, color, 255);
        fill(
            renderer,
            FIELD_X + sx * CELL + 2,
            FIELD_Y + sy * CELL + 2,
            CELL - 4,
            CELL - 4,
        );
    }

    // Глаза головы — чтобы было видно направление.
    if let Some((hx, hy)) = game.snake.front() {
        let bx = FIELD_X + hx * CELL;
        let by = FIELD_Y + hy * CELL;
        let (dx, dy) = game.dir.delta();
        let (ex, ey) = if dx != 0 {
            (if dx > 0 { bx + 15 } else { bx + 5 }, by + 7)
        } else {
            (bx + 7, if dy > 0 { by + 15 } else { by + 5 })
        };
        set_color(renderer, C_BG, 255);
        if dx != 0 {
            fill(renderer, ex, ey, 4, 4);
            fill(renderer, ex, ey + 6, 4, 4);
        } else {
            fill(renderer, ex, ey, 4, 4);
            fill(renderer, ex + 6, ey, 4, 4);
        }
    }

    // Шапка: название, счёт, рекорд.
    match fonts {
        Some(f) => {
            draw_text(renderer, f.big, "kOS Snake", 40, 12, C_ACCENT, Align::Left);
            let score = format!("Счёт: {}", game.score);
            draw_text(renderer, f.med, &score, 420, 18, C_TEXT, Align::Center);
            let best = format!("Рекорд: {}", game.best);
            draw_text(renderer, f.small, &best, 760, 22, C_MUTE, Align::Right);
        }
        None => {
            draw_digits(renderer, &format!("{}", game.score), 400, 20, 3, C_TEXT);
        }
    }
    set_color(renderer, C_BORDER, 255);
    unsafe {
        SDL_RenderDrawLine(renderer, 40, 64, 760, 64);
    }

    // Подсказка внизу.
    if let Some(f) = fonts {
        draw_text(
            renderer,
            f.small,
            "Стрелки / WASD / мышь — движение · Space — пауза · R — заново · Esc — выход",
            WIN_W / 2,
            566,
            C_MUTE,
            Align::Center,
        );
    }

    // Затемнение и надписи для паузы и конца игры.
    if game.state != State::Playing {
        set_color(renderer, C_BG, 205);
        fill(
            renderer,
            FIELD_X - 4,
            FIELD_Y - 4,
            COLS * CELL + 8,
            ROWS * CELL + 8,
        );
        let cy = FIELD_Y + ROWS * CELL / 2;
        match game.state {
            State::Paused => {
                if let Some(f) = fonts {
                    draw_text(renderer, f.big, "Пауза", WIN_W / 2, cy - 44, C_ACCENT, Align::Center);
                    draw_text(
                        renderer,
                        f.small,
                        "Space или ПКМ — продолжить",
                        WIN_W / 2,
                        cy + 8,
                        C_TEXT,
                        Align::Center,
                    );
                }
            }
            State::GameOver => {
                if let Some(f) = fonts {
                    draw_text(
                        renderer,
                        f.big,
                        "Игра окончена",
                        WIN_W / 2,
                        cy - 70,
                        C_FOOD,
                        Align::Center,
                    );
                    let score = format!("Счёт: {}", game.score);
                    draw_text(renderer, f.med, &score, WIN_W / 2, cy - 16, C_TEXT, Align::Center);
                    draw_text(
                        renderer,
                        f.small,
                        "Enter / ЛКМ — заново · Esc — выход",
                        WIN_W / 2,
                        cy + 32,
                        C_MUTE,
                        Align::Center,
                    );
                } else {
                    draw_digits(renderer, &format!("{}", game.score), WIN_W / 2 - 30, cy - 20, 4, C_TEXT);
                }
            }
            State::Playing => {}
        }
    }

    unsafe {
        SDL_RenderPresent(renderer);
    }
}

fn play_sound(audio: &Audio, sound: Sound) {
    match sound {
        Sound::Eat => audio.beep(880.0, 70, 0.8),
        Sound::GameOver => {
            audio.beep(220.0, 160, 0.9);
            audio.beep(165.0, 240, 0.9);
        }
        Sound::Pause => audio.beep(520.0, 50, 0.5),
        Sound::Start => audio.beep(660.0, 60, 0.6),
    }
}

fn read_u32(buf: &[u8], off: usize) -> u32 {
    u32::from_ne_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
}

fn read_i32(buf: &[u8], off: usize) -> i32 {
    i32::from_ne_bytes([buf[off], buf[off + 1], buf[off + 2], buf[off + 3]])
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

fn run() -> Result<(), String> {
    // Видео и события обязательны, звук — по возможности.
    if unsafe { SDL_InitSubSystem(SDL_INIT_VIDEO | SDL_INIT_EVENTS) } != 0 {
        return Err(format!("SDL_Init: {}", sdl_error()));
    }
    let _sdl = SdlGuard;
    let audio_ok = unsafe { SDL_InitSubSystem(SDL_INIT_AUDIO) } == 0;

    // Имя приложения для Wayland (app_id окна в Sway).
    for (k, v) in [
        ("SDL_APP_ID", "kos-snake"),
        ("SDL_VIDEO_WAYLAND_WMCLASS", "kos-snake"),
        ("SDL_VIDEO_X11_WMCLASS", "kos-snake"),
    ] {
        let ck = CString::new(k).unwrap();
        let cv = CString::new(v).unwrap();
        unsafe {
            SDL_SetHint(ck.as_ptr(), cv.as_ptr());
        }
    }

    let title = CString::new("kOS Snake").unwrap();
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
        return Err(format!("SDL_CreateWindow: {}", sdl_error()));
    }
    let _window = WindowGuard(window);

    // Сначала программный рендер (в QEMU он быстрее и надёжнее), потом общий.
    let mut renderer = unsafe { SDL_CreateRenderer(window, -1, SDL_RENDERER_SOFTWARE) };
    if renderer.is_null() {
        renderer = unsafe { SDL_CreateRenderer(window, -1, 0) };
    }
    if renderer.is_null() {
        return Err(format!("SDL_CreateRenderer: {}", sdl_error()));
    }
    let _renderer = RendererGuard(renderer);
    unsafe {
        SDL_SetRenderDrawBlendMode(renderer, SDL_BLENDMODE_BLEND);
    }

    // Шрифты: если SDL2_ttf не открыла шрифт, останутся встроенные цифры.
    let fonts = Fonts::open();

    let audio = if audio_ok {
        Audio::open()
    } else {
        Audio {
            dev: 0,
            freq: 44100,
            channels: 1,
        }
    };

    let mut game = Game::new(unsafe { SDL_GetTicks() }, load_best());
    let mut last = unsafe { SDL_GetTicks() };
    let mut running = true;

    while running {
        let now = unsafe { SDL_GetTicks() };

        // События: клавиатура, мышь, закрытие окна.
        let mut ev = EventBuf([0; 64]);
        while unsafe { SDL_PollEvent(ev.0.as_mut_ptr() as *mut c_void) } != 0 {
            let etype = read_u32(&ev.0, 0);
            match etype {
                SDL_QUIT => running = false,
                SDL_KEYDOWN => {
                    let sym = read_u32(&ev.0, 20);
                    let repeat = ev.0[13] != 0;
                    match sym {
                        SDLK_ESCAPE => running = false,
                        SDLK_UP | SDLK_W => {
                            game.set_dir(Dir::Up);
                            game.mouse_until = None;
                        }
                        SDLK_DOWN | SDLK_S => {
                            game.set_dir(Dir::Down);
                            game.mouse_until = None;
                        }
                        SDLK_LEFT | SDLK_A => {
                            game.set_dir(Dir::Left);
                            game.mouse_until = None;
                        }
                        SDLK_RIGHT | SDLK_D => {
                            game.set_dir(Dir::Right);
                            game.mouse_until = None;
                        }
                        SDLK_SPACE | SDLK_P => {
                            if !repeat {
                                if let Some(s) = game.toggle_pause() {
                                    play_sound(&audio, s);
                                }
                            }
                        }
                        SDLK_R => {
                            if !repeat {
                                let s = game.restart();
                                play_sound(&audio, s);
                            }
                        }
                        SDLK_RETURN => {
                            if !repeat && game.state == State::GameOver {
                                let s = game.restart();
                                play_sound(&audio, s);
                            }
                        }
                        _ => {}
                    }
                }
                SDL_MOUSEMOTION => {
                    let x = read_i32(&ev.0, 20);
                    let y = read_i32(&ev.0, 24);
                    game.mouse_target = Some((x, y));
                    game.mouse_until = Some(now.wrapping_add(2500));
                }
                SDL_MOUSEBUTTONDOWN => {
                    let button = ev.0[16];
                    let x = read_i32(&ev.0, 20);
                    let y = read_i32(&ev.0, 24);
                    if button == 1 {
                        if game.state == State::GameOver {
                            let s = game.restart();
                            play_sound(&audio, s);
                        } else {
                            game.mouse_target = Some((x, y));
                            game.mouse_until = Some(now.wrapping_add(2500));
                        }
                    } else if button == 3 {
                        if let Some(s) = game.toggle_pause() {
                            play_sound(&audio, s);
                        }
                    }
                }
                _ => {}
            }
        }

        // Шаги игры по таймеру.
        let dt = now.wrapping_sub(last);
        last = now;
        if game.state == State::Playing {
            game.acc = game.acc.saturating_add(dt);
            while game.acc >= game.tick_ms {
                game.acc -= game.tick_ms;
                if let Some(s) = game.step(now) {
                    play_sound(&audio, s);
                }
                if game.state != State::Playing {
                    break;
                }
            }
        }

        render(renderer, fonts.as_ref(), &game, now);

        // Ограничение ~60 кадров в секунду, чтобы не жечь CPU в QEMU.
        let spent = unsafe { SDL_GetTicks() }.wrapping_sub(now);
        if spent < 16 {
            unsafe { SDL_Delay(16 - spent) };
        }
    }

    Ok(())
}

fn main() {
    if std::env::args().skip(1).any(|a| a == "-h" || a == "--help") {
        println!("kos-snake — змейка kOS (SDL2)");
        println!("Управление: стрелки/WASD/мышь — движение, Space/ПКМ — пауза, R/Enter — заново, Esc — выход");
        return;
    }
    // В kOS окно рисует Wayland (Sway), звук — ALSA. Если пользователь не
    // задал драйверы сам, выбираем их по окружению.
    if std::env::var_os("SDL_VIDEODRIVER").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_some() {
        std::env::set_var("SDL_VIDEODRIVER", "wayland");
    }
    if std::env::var_os("SDL_AUDIODRIVER").is_none() {
        std::env::set_var("SDL_AUDIODRIVER", "alsa");
    }
    std::env::set_var("SDL_APP_NAME", "kos-snake");

    if let Err(e) = run() {
        eprintln!("kos-snake: {}", e);
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_game(best: u32) -> Game {
        let mut g = Game::new(0, best);
        g.food = (0, 0);
        g
    }

    #[test]
    fn direction_opposites() {
        assert_eq!(Dir::Up.opposite(), Dir::Down);
        assert_eq!(Dir::Down.opposite(), Dir::Up);
        assert_eq!(Dir::Left.opposite(), Dir::Right);
        assert_eq!(Dir::Right.opposite(), Dir::Left);
    }

    #[test]
    fn new_game_starts_playing_with_four_cells_and_free_food() {
        let g = Game::new(12345, 7);
        assert_eq!(g.state, State::Playing);
        assert_eq!(g.snake.len(), 4);
        assert_eq!(g.snake.front().copied(), Some((COLS / 2, ROWS / 2)));
        assert_eq!(g.dir, Dir::Right);
        assert_eq!(g.score, 0);
        assert_eq!(g.tick_ms, 150);
        assert_eq!(g.best, 7);
        assert!(!g.snake.contains(&g.food));
    }

    #[test]
    fn set_dir_rejects_reverse_turn() {
        let mut g = empty_game(1000);
        g.set_dir(Dir::Left);
        assert_eq!(g.next_dir, Dir::Right);
        g.set_dir(Dir::Up);
        assert_eq!(g.next_dir, Dir::Up);
        g.set_dir(Dir::Left);
        assert_eq!(g.next_dir, Dir::Up);
    }

    #[test]
    fn step_moves_and_pops_tail() {
        let mut g = empty_game(1000);
        let head = g.snake.front().copied().unwrap();
        assert!(g.step(0).is_none());
        assert_eq!(g.snake.front().copied(), Some((head.0 + 1, head.1)));
        assert_eq!(g.snake.len(), 4);
        assert_eq!(g.score, 0);
        assert_eq!(g.state, State::Playing);
    }

    #[test]
    fn eating_grows_snake_and_accelerates() {
        let mut g = empty_game(1000);
        let head = g.snake.front().copied().unwrap();
        g.food = (head.0 + 1, head.1);
        assert!(matches!(g.step(0), Some(Sound::Eat)));
        assert_eq!(g.snake.len(), 5);
        assert_eq!(g.score, 10);
        assert_eq!(g.tick_ms, 146);
        assert!(!g.snake.contains(&g.food));
    }

    #[test]
    fn wall_collision_ends_game() {
        let mut g = empty_game(1000);
        g.snake.clear();
        for x in (0..=COLS - 1).rev() {
            g.snake.push_back((x, 0));
        }
        g.dir = Dir::Up;
        g.next_dir = Dir::Up;
        assert!(matches!(g.step(0), Some(Sound::GameOver)));
        assert_eq!(g.state, State::GameOver);
    }

    #[test]
    fn self_collision_ends_game_but_tail_follow_is_allowed() {
        let mut g = empty_game(1000);
        g.snake = VecDeque::from([(5, 5), (4, 5), (4, 6), (5, 6), (6, 6)]);
        g.dir = Dir::Down;
        g.next_dir = Dir::Down;
        assert!(matches!(g.step(0), Some(Sound::GameOver)));
        assert_eq!(g.state, State::GameOver);

        let mut g = empty_game(1000);
        g.snake = VecDeque::from([(5, 5), (4, 5), (4, 6), (5, 6)]);
        g.dir = Dir::Down;
        g.next_dir = Dir::Down;
        assert!(g.step(0).is_none());
        assert_eq!(g.state, State::Playing);
        assert_eq!(g.snake.front().copied(), Some((5, 6)));
    }

    #[test]
    fn full_board_after_last_food_is_game_over() {
        let mut g = empty_game(u32::MAX);
        g.snake.clear();
        g.snake.push_back((28, 19));
        for y in 0..ROWS {
            for x in 0..COLS {
                if (x, y) != (28, 19) && (x, y) != (29, 19) {
                    g.snake.push_back((x, y));
                }
            }
        }
        g.dir = Dir::Right;
        g.next_dir = Dir::Right;
        g.food = (29, 19);
        assert!(matches!(g.step(0), Some(Sound::GameOver)));
        assert_eq!(g.state, State::GameOver);
        assert_eq!(g.snake.len(), (COLS * ROWS) as usize);
    }

    #[test]
    fn steer_to_mouse_turns_toward_cursor() {
        let mut g = empty_game(1000);
        let (hx, hy) = g.snake.front().copied().unwrap();
        let cx = FIELD_X + hx * CELL + CELL / 2;
        let cy = FIELD_Y + hy * CELL + CELL / 2;
        g.mouse_target = Some((cx - 100, cy - 100));
        g.mouse_until = Some(100 + 2500);
        g.steer_to_mouse(100);
        assert_eq!(g.next_dir, Dir::Up);
    }

    #[test]
    fn steer_to_mouse_does_not_turn_when_cursor_is_directly_behind() {
        let mut g = empty_game(1000);
        let (hx, hy) = g.snake.front().copied().unwrap();
        let cx = FIELD_X + hx * CELL + CELL / 2;
        let cy = FIELD_Y + hy * CELL + CELL / 2;
        g.mouse_target = Some((cx - 100, cy));
        g.mouse_until = Some(100 + 2500);
        g.steer_to_mouse(100);
        assert_eq!(g.next_dir, Dir::Right);

        g.dir = Dir::Up;
        g.next_dir = Dir::Up;
        g.mouse_target = Some((cx, cy + 100));
        g.steer_to_mouse(100);
        assert_eq!(g.next_dir, Dir::Up);

        g.dir = Dir::Right;
        g.next_dir = Dir::Right;
        g.mouse_target = Some((cx, cy - 100));
        g.steer_to_mouse(100);
        assert_eq!(g.next_dir, Dir::Up);
    }

    #[test]
    fn steer_to_mouse_ignores_opposite_axis() {
        let mut g = empty_game(1000);
        let (hx, hy) = g.snake.front().copied().unwrap();
        let cx = FIELD_X + hx * CELL + CELL / 2;
        let cy = FIELD_Y + hy * CELL + CELL / 2;
        g.mouse_target = Some((cx - 100, cy + 20));
        g.mouse_until = Some(100 + 2500);
        g.steer_to_mouse(100);
        assert_eq!(g.next_dir, Dir::Down);
    }

    #[test]
    fn mouse_deadline_wraps_with_u32_ticks() {
        assert!(mouse_deadline_active(100, 2600));
        assert!(!mouse_deadline_active(2600, 2600));
        assert!(!mouse_deadline_active(2601, 2600));
        let now = u32::MAX - 1000;
        let until = now.wrapping_add(2500);
        assert!(mouse_deadline_active(now, until));
        assert!(mouse_deadline_active(now.wrapping_add(1500), until));
        assert!(!mouse_deadline_active(until, until));
        assert!(!mouse_deadline_active(until.wrapping_add(1), until));
    }

    #[test]
    fn pause_toggles_only_while_playing_or_paused() {
        let mut g = empty_game(1000);
        assert!(g.toggle_pause().is_some());
        assert_eq!(g.state, State::Paused);
        assert!(g.toggle_pause().is_some());
        assert_eq!(g.state, State::Playing);
        g.state = State::GameOver;
        assert!(g.toggle_pause().is_none());
        assert_eq!(g.state, State::GameOver);
    }

    #[test]
    fn restart_resets_score_speed_and_state() {
        let mut g = empty_game(1000);
        g.score = 50;
        g.tick_ms = 90;
        g.state = State::GameOver;
        assert!(matches!(g.restart(), Sound::Start));
        assert_eq!(g.state, State::Playing);
        assert_eq!(g.score, 0);
        assert_eq!(g.tick_ms, 150);
        assert_eq!(g.snake.len(), 4);
    }

    #[test]
    fn color_mix_clamps_and_blends() {
        assert_eq!(mix((0, 100, 255), (255, 0, 0), 0.0), (0, 100, 255));
        assert_eq!(mix((0, 100, 255), (255, 0, 0), 1.0), (255, 0, 0));
        assert_eq!(mix((0, 0, 0), (255, 255, 255), 0.5), (127, 127, 127));
        assert_eq!(mix((0, 0, 0), (255, 255, 255), -1.0), (0, 0, 0));
    }
}
