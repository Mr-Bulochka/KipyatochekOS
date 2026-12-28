// ==============================================================================
// kOS «Косынка» — локальное превью без SDL (для проверки вёрстки и шрифта)
// ==============================================================================
// Собирается обычным rustc под Windows/Linux и пишет PPM-картинку:
//   rustc --edition 2021 tools/preview.rs -o preview.exe
//   preview.exe out.ppm start|draw|demo|held|win|font|theme-dark|theme-alert

#[path = "../src/font.rs"]
mod font;
#[path = "../src/game.rs"]
mod game;
#[path = "../src/render.rs"]
mod render;
#[path = "../src/app.rs"]
mod app;

use app::{App, InputEvent};
use game::{Board, Card, Suit, Target};
use render::{Canvas, Color, Layout, Theme};

struct PixelCanvas {
    w: i32,
    h: i32,
    px: Vec<u8>,
}

impl PixelCanvas {
    fn new(w: i32, h: i32) -> PixelCanvas {
        PixelCanvas {
            w,
            h,
            px: vec![0; (w * h * 4) as usize],
        }
    }

    fn save_ppm(&self, path: &str) {
        let mut out = Vec::with_capacity((self.w * self.h * 3 + 32) as usize);
        out.extend_from_slice(format!("P6\n{} {}\n255\n", self.w, self.h).as_bytes());
        for i in 0..(self.w * self.h) as usize {
            out.push(self.px[i * 4]);
            out.push(self.px[i * 4 + 1]);
            out.push(self.px[i * 4 + 2]);
        }
        std::fs::write(path, out).unwrap();
    }
}

impl Canvas for PixelCanvas {
    fn width(&self) -> i32 {
        self.w
    }

    fn height(&self) -> i32 {
        self.h
    }

    fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Color) {
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(self.w);
        let y1 = (y + h).min(self.h);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let a = color.a as u32;
        let inv = 255 - a;
        for py in y0..y1 {
            for px in x0..x1 {
                let idx = ((py * self.w + px) * 4) as usize;
                if a == 255 {
                    self.px[idx] = color.r;
                    self.px[idx + 1] = color.g;
                    self.px[idx + 2] = color.b;
                    self.px[idx + 3] = 255;
                } else {
                    let r = (color.r as u32 * a + self.px[idx] as u32 * inv) / 255;
                    let g = (color.g as u32 * a + self.px[idx + 1] as u32 * inv) / 255;
                    let b = (color.b as u32 * a + self.px[idx + 2] as u32 * inv) / 255;
                    self.px[idx] = r as u8;
                    self.px[idx + 1] = g as u8;
                    self.px[idx + 2] = b as u8;
                    self.px[idx + 3] = 255;
                }
            }
        }
    }
}

fn greedy_play(app: &mut App, steps: usize) {
    for _ in 0..steps {
        if app.game.auto_move_all().is_ok() {
            continue;
        }
        let mut moved = false;
        if let Some(card) = app.game.board.waste.last().copied() {
            for col in 0..7 {
                if app.game.board.can_place_on_tableau(card, col) {
                    if app.game.pick_up(game::Source::Waste, None).is_ok()
                        && app.game.drop_on(Target::Tableau(col)).is_ok()
                    {
                        moved = true;
                        break;
                    }
                    app.game.cancel_held();
                }
            }
        }
        if moved {
            continue;
        }
        'outer: for from in 0..7 {
            let len = app.game.board.tableau[from].len();
            if len == 0 {
                continue;
            }
            let start = app.game.board.tableau[from]
                .iter()
                .position(|c| c.face_up)
                .unwrap_or(len);
            for idx in start..len {
                if !Board::is_valid_sequence(&app.game.board.tableau[from][idx..]) {
                    continue;
                }
                let card = app.game.board.tableau[from][idx];
                for to in 0..7 {
                    if to == from {
                        continue;
                    }
                    if app.game.board.can_place_on_tableau(card, to) {
                        if app.game.pick_up(game::Source::Tableau(from), Some(idx)).is_ok()
                            && app.game.drop_on(Target::Tableau(to)).is_ok()
                        {
                            moved = true;
                            break 'outer;
                        }
                        app.game.cancel_held();
                    }
                }
            }
        }
        if moved {
            continue;
        }
        if app.game.draw_stock().is_err() {
            break;
        }
    }
    app.game.undo.clear();
}

fn render_font_sheet() -> PixelCanvas {
    let mut c = PixelCanvas::new(1000, 520);
    let bg = Color {
        r: 13,
        g: 9,
        b: 6,
        a: 255,
    };
    c.fill_rect(0, 0, 1000, 520, bg);
    let fg = Color {
        r: 246,
        g: 236,
        b: 223,
        a: 255,
    };
    let acc = Color {
        r: 239,
        g: 177,
        b: 133,
        a: 255,
    };
    let chars: Vec<char> = "АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789!?.,:;-+–—/()[]«»·%=<>*'\"_|~•←→↑↓".chars().collect();
    let mut x = 16;
    let mut y = 16;
    for ch in chars {
        if x > 960 {
            x = 16;
            y += 36;
        }
        c.text(x, y, &ch.to_string(), 3, acc);
        x += 30;
    }
    c.text(16, 300, "КОСЫНКА — ПАСЬЯНС KOS", 3, fg);
    c.text(16, 340, "ВРЕМЯ 01:23 · ХОДЫ 45 · СЧЁТ 120", 2, fg);
    c.text(16, 370, "←→ ВЫБОР · ↑↓ КАРТА · ENTER/ПРОБЕЛ ВЗЯТЬ/ПОЛОЖИТЬ · N НОВАЯ · U ОТМЕНА · ESC ВЫХОД", 1, fg);
    c.text(16, 400, "1–7 СТОЛБЦЫ · 8 КОЛОДА · 9 СБРОС · 0 ДОМ · A АВТО · F11 ПОЛНЫЙ ЭКРАН", 1, acc);
    c.text(16, 440, "СЮДА НЕЛЬЗЯ ПОЛОЖИТЬ · В ДОМ КЛАДУТ ТОЛЬКО ОДНУ КАРТУ · ПОБЕДА!", 2, fg);
    c
}

fn sim_click(app: &mut App, layout: &Layout, x: i32, y: i32, now_ms: u64) {
    app.handle_event(InputEvent::MouseMove(x, y), now_ms, layout);
    app.handle_event(InputEvent::MouseDown(x, y), now_ms, layout);
    app.handle_event(InputEvent::MouseUp(x, y), now_ms + 40, layout);
}

fn sim_drag(app: &mut App, layout: &Layout, from: (i32, i32), to: (i32, i32), now_ms: u64) {
    app.handle_event(InputEvent::MouseMove(from.0, from.1), now_ms, layout);
    app.handle_event(InputEvent::MouseDown(from.0, from.1), now_ms, layout);
    app.handle_event(InputEvent::MouseMove((from.0 + to.0) / 2, (from.1 + to.1) / 2), now_ms + 30, layout);
    app.handle_event(InputEvent::MouseMove(to.0, to.1), now_ms + 60, layout);
    app.handle_event(InputEvent::MouseUp(to.0, to.1), now_ms + 90, layout);
}

fn run_sim() {
    let layout = Layout::new(1280, 800);
    let mut app = App::new(1);
    let mut now = 1000u64;

    // 1. Автосбор тузов (в seed 1 их три наверху).
    app.handle_event(InputEvent::KeyDown(97), now, &layout); // A
    assert_eq!(app.game.board.foundation_count(), 3, "auto should move 3 aces");
    assert!(app.game.board.won == false);

    // 2. Клавиатурный перенос: столбец 5 -> столбец 6 (9 треф на 10? проверим по правилам).
    let col5_top = *app.game.board.tableau[4].last().unwrap();
    let col6_top = *app.game.board.tableau[5].last().unwrap();
    assert!(app.game.board.can_place_on_tableau(col5_top, 5), "seed 1: col5 -> col6 should be valid");
    let col5_len = app.game.board.tableau[4].len();
    let col6_len = app.game.board.tableau[5].len();
    app.handle_event(InputEvent::KeyDown(53), now, &layout); // '5'
    app.handle_event(InputEvent::KeyDown(app::KEY_RETURN), now, &layout);
    assert!(app.game.held.is_some(), "should hold col5 top");
    app.handle_event(InputEvent::KeyDown(54), now, &layout); // '6'
    app.handle_event(InputEvent::KeyDown(app::KEY_RETURN), now, &layout);
    assert!(app.game.held.is_none(), "should drop");
    assert_eq!(app.game.board.tableau[4].len(), col5_len - 1);
    assert_eq!(app.game.board.tableau[5].len(), col6_len + 1);
    assert_eq!(app.game.board.tableau[5].last().unwrap().rank, col5_top.rank);
    let _ = col6_top;

    // 3. Колода: клавиша 8 + Enter, затем отмена U.
    let stock_before = app.game.board.stock.len();
    app.handle_event(InputEvent::KeyDown(56), now, &layout); // '8'
    app.handle_event(InputEvent::KeyDown(app::KEY_RETURN), now, &layout);
    assert_eq!(app.game.board.stock.len(), stock_before - 1);
    assert_eq!(app.game.board.waste.len(), 1);
    app.handle_event(InputEvent::KeyDown(117), now, &layout); // U
    assert_eq!(app.game.board.stock.len(), stock_before);
    assert_eq!(app.game.board.waste.len(), 0);

    // 4. Клик мышью по колоде.
    let sx = layout.stock.x + layout.card_w / 2;
    let sy = layout.stock.y + layout.card_h / 2;
    sim_click(&mut app, &layout, sx, sy, now);
    assert_eq!(app.game.board.waste.len(), 1, "mouse click on stock should draw");

    // 5. Перетаскивание мышью: найдём допустимый ход из столбца в столбец.
    let mut drag_move: Option<(usize, usize, (i32, i32), (i32, i32))> = None;
    'find: for from in 0..7 {
        let len = app.game.board.tableau[from].len();
        if len == 0 {
            continue;
        }
        let card = app.game.board.tableau[from][len - 1];
        if !card.face_up {
            continue;
        }
        for to in 0..7 {
            if to != from && app.game.board.can_place_on_tableau(card, to) {
                let r = layout.tableau_card_rect(from, len - 1, &app.game).unwrap();
                let tx = layout.col_x[to] + layout.card_w / 2;
                let ty = layout.tableau_y + layout.card_h / 2;
                drag_move = Some((from, to, (r.x + r.w / 2, r.y + r.h / 2), (tx, ty)));
                break 'find;
            }
        }
    }
    if let Some((from, to, p1, p2)) = drag_move {
        let from_len = app.game.board.tableau[from].len();
        let to_len = app.game.board.tableau[to].len();
        sim_drag(&mut app, &layout, p1, p2, now);
        assert!(app.game.held.is_none(), "drag should finish");
        assert_eq!(app.game.board.tableau[from].len(), from_len - 1, "drag source");
        assert_eq!(app.game.board.tableau[to].len(), to_len + 1, "drag target");
    } else {
        println!("sim: no tableau drag move available (ok)");
    }

    // 6. Новая игра и выход.
    app.handle_event(InputEvent::KeyDown(110), now, &layout); // N
    assert_eq!(app.game.board.moves, 0);
    assert_eq!(app.game.board.foundation_count(), 0);
    assert!(app.game.undo.is_empty());
    app.handle_event(InputEvent::KeyDown(app::KEY_ESCAPE), now, &layout);
    assert!(!app.running, "Esc should quit");

    println!("sim: OK");
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let out = args.get(1).cloned().unwrap_or_else(|| "preview.ppm".to_string());
    let mode = args.get(2).cloned().unwrap_or_else(|| "start".to_string());
    let seed: u64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(20261227);

    if mode == "sim" {
        run_sim();
        return;
    }

    if mode == "font" {
        let c = render_font_sheet();
        c.save_ppm(&out);
        println!("saved {}", out);
        return;
    }

    let mut app = App::new(seed);
    let layout = Layout::new(1280, 800);
    let mut now_ms: u64 = 0;

    match mode.as_str() {
        "start" => {}
        "draw" => {
            app.handle_event(InputEvent::KeyDown(56), now_ms, &layout);
            for _ in 0..3 {
                app.handle_event(InputEvent::KeyDown(13), now_ms, &layout);
            }
            now_ms = 5000;
        }
        "demo" => {
            greedy_play(&mut app, 40);
            app.ui.selected = game::Source::Tableau(2);
            app.ui.sel_card = app.game.board.tableau[2].len().saturating_sub(1);
            app.ui.message = Some(("В ДОМ: 2".to_string(), 5000));
            now_ms = 3000;
        }
        "held" => {
            greedy_play(&mut app, 25);
            let mut chosen: Option<(game::Source, Option<usize>, game::Source)> = None;
            if let Some(card) = app.game.board.waste.last().copied() {
                let mut target = None;
                for col in 0..7 {
                    if app.game.board.can_place_on_tableau(card, col) {
                        target = Some(game::Source::Tableau(col));
                        break;
                    }
                }
                if target.is_none() && app.game.board.can_place_on_foundation(card) {
                    target = Some(game::Source::Foundation(card.suit.index()));
                }
                if let Some(t) = target {
                    chosen = Some((game::Source::Waste, None, t));
                }
            }
            if chosen.is_none() {
                'find: for col in 0..7 {
                    let len = app.game.board.tableau[col].len();
                    if len == 0 {
                        continue;
                    }
                    let start = app.game.board.tableau[col]
                        .iter()
                        .position(|c| c.face_up)
                        .unwrap_or(len);
                    for idx in start..len {
                        if !Board::is_valid_sequence(&app.game.board.tableau[col][idx..]) {
                            continue;
                        }
                        let card = app.game.board.tableau[col][idx];
                        for to in 0..7 {
                            if to != col && app.game.board.can_place_on_tableau(card, to) {
                                chosen = Some((
                                    game::Source::Tableau(col),
                                    Some(idx),
                                    game::Source::Tableau(to),
                                ));
                                break 'find;
                            }
                        }
                        if idx == len - 1 && app.game.board.can_place_on_foundation(card) {
                            chosen = Some((
                                game::Source::Tableau(col),
                                Some(idx),
                                game::Source::Foundation(card.suit.index()),
                            ));
                            break 'find;
                        }
                    }
                }
            }
            if let Some((src, idx, target)) = chosen {
                if app.game.pick_up(src, idx).is_ok() {
                    app.ui.selected = target;
                }
            }
            app.ui.mouse_down = false;
            now_ms = 4000;
        }
        "win" => {
            app.game.board = Board {
                stock: Vec::new(),
                waste: Vec::new(),
                foundations: Default::default(),
                tableau: Default::default(),
                score: 520,
                moves: 118,
                won: true,
            };
            for suit in Suit::ALL {
                for rank in 1..=13 {
                    app.game.board.foundations[suit.index()].push(Card::new(suit, rank, true));
                }
            }
            app.start_ms = 0;
            app.ui.mouse = (640, 500);
            now_ms = 83_000;
        }
        "theme-dark" => {
            app.ui.theme = Theme::from_name("dark");
            greedy_play(&mut app, 20);
            now_ms = 2000;
        }
        "theme-alert" => {
            app.ui.theme = Theme::from_name("alert");
            greedy_play(&mut app, 20);
            now_ms = 2000;
        }
        _ => {}
    }

    app.update(now_ms);
    let mut canvas = PixelCanvas::new(1280, 800);
    app.draw(&mut canvas, &layout, now_ms);
    canvas.save_ppm(&out);
    println!("saved {} (mode={})", out, mode);
}
