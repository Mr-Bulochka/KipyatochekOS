// ==============================================================================
// kOS «Косынка» (Klondike Solitaire) — точка входа
// ==============================================================================
// Запуск: kos-solitaire [--seed N]
// Окно SDL2, app_id = kos-solitaire (Sway разворачивает на весь экран).
// Управление: мышь (перетаскивание, клики, двойной клик — в дом) и
// клавиатура (стрелки/цифры, Enter/Пробел, N — новая, U — отмена, Esc — выход).

mod app;
mod font;
mod game;
mod render;
mod sdl;

use std::time::Instant;

use app::{App, InputEvent};
use render::{Canvas, Layout};
use sdl::SdlBackend;

fn print_help() {
    println!("kOS «Косынка» — пасьянс Klondike");
    println!();
    println!("Запуск: kos-solitaire [--seed N]");
    println!();
    println!("Мышь:");
    println!("  клик по колоде       — открыть карту / перевернуть сброс");
    println!("  перетаскивание       — перенести карту или последовательность");
    println!("  двойной клик по карте — отправить в дом");
    println!();
    println!("Клавиатура:");
    println!("  ← →                  — выбрать зону (колода, сброс, дома, столбцы)");
    println!("  ↑ ↓                  — выбрать карту в столбце / дом");
    println!("  1..7                 — столбец, 8 — колода, 9 — сброс, 0 — дом");
    println!("  Enter / Пробел       — взять карты / положить в выбранную зону");
    println!("  N                    — новая игра");
    println!("  U                    — отменить ход");
    println!("  A                    — собрать безопасные карты в дома");
    println!("  F11                  — полный экран");
    println!("  Esc                  — отменить перенос или выйти");
}

fn handle_sdl_event(ev: &sdl::SdlEvent, app: &mut App, now_ms: u64, layout: &Layout) {
    match ev.kind() {
        sdl::SDL_QUIT => app.running = false,
        sdl::SDL_WINDOWEVENT => {
            if ev.window_event() == sdl::SDL_WINDOWEVENT_CLOSE {
                app.running = false;
            }
        }
        sdl::SDL_KEYDOWN => {
            if !ev.key_repeat() {
                app.handle_event(InputEvent::KeyDown(ev.key_sym()), now_ms, layout);
            }
        }
        sdl::SDL_MOUSEMOTION => {
            app.handle_event(
                InputEvent::MouseMove(ev.mouse_x(), ev.mouse_y()),
                now_ms,
                layout,
            );
        }
        sdl::SDL_MOUSEBUTTONDOWN => {
            if ev.mouse_button() == sdl::SDL_BUTTON_LEFT {
                app.handle_event(
                    InputEvent::MouseDown(ev.mouse_x(), ev.mouse_y()),
                    now_ms,
                    layout,
                );
            }
        }
        sdl::SDL_MOUSEBUTTONUP => {
            if ev.mouse_button() == sdl::SDL_BUTTON_LEFT {
                app.handle_event(
                    InputEvent::MouseUp(ev.mouse_x(), ev.mouse_y()),
                    now_ms,
                    layout,
                );
            }
        }
        _ => {}
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut seed: Option<u64> = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--seed" => {
                if i + 1 < args.len() {
                    seed = args[i + 1].parse().ok();
                    i += 1;
                }
            }
            "--help" | "-h" => {
                print_help();
                return;
            }
            _ => {}
        }
        i += 1;
    }
    let seed = seed.unwrap_or_else(|| {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x1234_5678);
        nanos ^ ((std::process::id() as u64) << 32) ^ 0x9E37_79B9_7F4A_7C15
    });

    // app_id для Wayland/Sway — kos-solitaire (см. for_window в sway/config).
    std::env::set_var("SDL_VIDEO_WAYLAND_WMCLASS", "kos-solitaire");
    std::env::set_var("SDL_VIDEO_X11_WMCLASS", "kos-solitaire");

    let mut backend = match SdlBackend::new(1280, 800) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("kos-solitaire: {}", e);
            std::process::exit(1);
        }
    };

    let mut app = App::new(seed);
    let start = Instant::now();
    let mut layout = Layout::new(backend.width(), backend.height());

    while app.running {
        let now_ms = start.elapsed().as_millis() as u64;
        app.update(now_ms);

        let (w, h) = backend.size();
        if w != layout.w || h != layout.h {
            layout = Layout::new(w, h);
        }

        while let Some(ev) = backend.poll_event() {
            handle_sdl_event(&ev, &mut app, now_ms, &layout);
            if !app.running {
                break;
            }
        }
        if !app.running {
            break;
        }
        if app.toggle_fullscreen {
            app.toggle_fullscreen = false;
            backend.toggle_fullscreen();
        }

        backend.begin_frame();
        app.draw(&mut backend, &layout, now_ms);
        backend.present();

        // Ждём следующее событие или 16 мс (≈60 кадров в секунду).
        if let Some(ev) = backend.wait_event_timeout(16) {
            handle_sdl_event(&ev, &mut app, now_ms, &layout);
        }
    }

    backend.shutdown();
}
