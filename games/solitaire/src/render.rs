// ==============================================================================
// kOS «Косынка» — раскладка, палитра и рисование (без SDL)
// ==============================================================================
// Всё рисование идёт через трейт Canvas: в игре это SDL2, в локальном
// превью — простой буфер пикселей. Так интерфейс можно проверять без QEMU.

use crate::app::UiState;
use crate::font;
use crate::game::{Card, Game, Source, Suit, Target};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color { r, g, b, a: 255 }
}

pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Color {
    Color { r, g, b, a }
}

fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color {
        r: (a.r as f32 + (b.r as f32 - a.r as f32) * t).round() as u8,
        g: (a.g as f32 + (b.g as f32 - a.g as f32) * t).round() as u8,
        b: (a.b as f32 + (b.b as f32 - a.b as f32) * t).round() as u8,
        a: 255,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Rect {
        Rect { x, y, w, h }
    }

    pub fn contains(&self, px: i32, py: i32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
}

/// Скругление: на сколько пикселей строка `row` (0..r) уже прямоугольника.
fn round_inset(row: i32, r: i32) -> i32 {
    if r <= 0 {
        return 0;
    }
    let rr = r as f32;
    let dy = rr - (row as f32 + 0.5);
    let half = (rr * rr - dy * dy).max(0.0).sqrt();
    (rr - half).ceil() as i32
}

pub trait Canvas {
    fn width(&self) -> i32;
    fn height(&self) -> i32;
    fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Color);

    fn fill_round_rect(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, color: Color) {
        if w <= 0 || h <= 0 {
            return;
        }
        let r = r.max(0).min(w / 2).min(h / 2);
        if r == 0 {
            self.fill_rect(x, y, w, h, color);
            return;
        }
        self.fill_rect(x, y + r, w, h - 2 * r, color);
        for row in 0..r {
            let inset = round_inset(row, r);
            if inset < w / 2 {
                self.fill_rect(x + inset, y + row, w - 2 * inset, 1, color);
                self.fill_rect(x + inset, y + h - 1 - row, w - 2 * inset, 1, color);
            }
        }
    }

    fn stroke_round_rect(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, thickness: i32, color: Color) {
        if w <= 0 || h <= 0 || thickness <= 0 {
            return;
        }
        let r = r.max(0).min(w / 2).min(h / 2);
        let t = thickness.min(w / 2).min(h / 2);
        if r == 0 {
            self.fill_rect(x, y, w, t, color);
            self.fill_rect(x, y + h - t, w, t, color);
            self.fill_rect(x, y + t, t, h - 2 * t, color);
            self.fill_rect(x + w - t, y + t, t, h - 2 * t, color);
            return;
        }
        let t = t.min(r);
        for row in 0..r {
            let outer = round_inset(row, r);
            let inner = if row >= t {
                (t + round_inset(row - t, r - t)).min(w / 2)
            } else {
                w / 2 + 1
            };
            if inner > outer {
                self.fill_rect(x + outer, y + row, inner - outer, 1, color);
                self.fill_rect(x + w - inner, y + row, inner - outer, 1, color);
                let brow = h - 1 - row;
                self.fill_rect(x + outer, y + brow, inner - outer, 1, color);
                self.fill_rect(x + w - inner, y + brow, inner - outer, 1, color);
            } else {
                self.fill_rect(x + outer, y + row, w - 2 * outer, 1, color);
                let brow = h - 1 - row;
                self.fill_rect(x + outer, y + brow, w - 2 * outer, 1, color);
            }
        }
        let mid_h = h - 2 * r;
        if mid_h > 0 {
            self.fill_rect(x, y + r, t, mid_h, color);
            self.fill_rect(x + w - t, y + r, t, mid_h, color);
        }
    }

    fn draw_line(&mut self, x1: i32, y1: i32, x2: i32, y2: i32, thickness: i32, color: Color) {
        let t = thickness.max(1);
        let dx = (x2 - x1).abs();
        let dy = -(y2 - y1).abs();
        let sx = if x1 < x2 { 1 } else { -1 };
        let sy = if y1 < y2 { 1 } else { -1 };
        let mut err = dx + dy;
        let mut x = x1;
        let mut y = y1;
        loop {
            self.fill_rect(x - t / 2, y - t / 2, t, t, color);
            if x == x2 && y == y2 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }

    fn draw_arc(
        &mut self,
        cx: i32,
        cy: i32,
        radius: i32,
        start_deg: f32,
        end_deg: f32,
        thickness: i32,
        color: Color,
    ) {
        let steps = ((end_deg - start_deg).abs() * radius as f32 * 0.03).max(8.0) as i32;
        let mut prev: Option<(i32, i32)> = None;
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let ang = (start_deg + (end_deg - start_deg) * t).to_radians();
            let px = cx + (radius as f32 * ang.cos()).round() as i32;
            let py = cy + (radius as f32 * ang.sin()).round() as i32;
            if let Some((qx, qy)) = prev {
                self.draw_line(qx, qy, px, py, thickness, color);
            }
            prev = Some((px, py));
        }
    }

    fn text(&mut self, x: i32, y: i32, s: &str, scale: i32, color: Color) -> i32 {
        let mut cx = x;
        for ch in s.chars() {
            let rows = font::glyph(ch);
            for (ry, bits) in rows.iter().enumerate() {
                for rx in 0..5 {
                    if bits & (1 << (4 - rx)) != 0 {
                        self.fill_rect(cx + rx * scale, y + ry as i32 * scale, scale, scale, color);
                    }
                }
            }
            cx += font::advance(ch, scale);
        }
        if cx > x {
            cx - x - scale
        } else {
            0
        }
    }
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub accent: Color,
    pub accent2: Color,
    pub accent_light: Color,
    pub bg_top: Color,
    pub bg_bottom: Color,
    pub panel: Color,
    pub panel_border: Color,
    pub play_bg: Color,
    pub play_border: Color,
    pub cream: Color,
    pub muted: Color,
    pub dim: Color,
    pub card_bg: Color,
    pub card_border: Color,
    pub card_panel: Color,
    pub ink: Color,
    pub red: Color,
    pub card_back: Color,
    pub card_back_dark: Color,
    pub card_back_light: Color,
    pub slot_bg: Color,
    pub slot_border: Color,
    pub slot_symbol: Color,
    pub button_bg: Color,
    pub button_hover: Color,
    pub shadow: Color,
    pub overlay: Color,
}

impl Theme {
    pub fn from_name(name: &str) -> Theme {
        let (accent, accent2, accent_light) = match name.trim() {
            "dark" => (
                rgb(0x8a, 0xb4, 0xff),
                rgb(0x5f, 0x7f, 0xd9),
                rgb(0xb8, 0xd0, 0xff),
            ),
            "alert" => (
                rgb(0xff, 0x55, 0x55),
                rgb(0xc0, 0x40, 0x40),
                rgb(0xff, 0x8a, 0x8a),
            ),
            _ => (
                rgb(0xef, 0xb1, 0x85),
                rgb(0xd9, 0x8b, 0x5f),
                rgb(0xf6, 0xc9, 0xa8),
            ),
        };
        Theme {
            accent,
            accent2,
            accent_light,
            bg_top: rgb(0x1a, 0x11, 0x0b),
            bg_bottom: rgb(0x0d, 0x09, 0x06),
            panel: rgb(0x0d, 0x09, 0x06),
            panel_border: rgb(0x2a, 0x1d, 0x13),
            play_bg: rgb(0x12, 0x0b, 0x07),
            play_border: rgb(0x24, 0x18, 0x10),
            cream: rgb(0xf6, 0xec, 0xdf),
            muted: rgb(0xa6, 0x92, 0x7e),
            dim: rgb(0x5f, 0x4c, 0x3e),
            card_bg: rgb(0xf6, 0xec, 0xdf),
            card_border: rgb(0xc9, 0xb5, 0x9b),
            card_panel: rgb(0xef, 0xe2, 0xcf),
            ink: rgb(0x2a, 0x1d, 0x13),
            red: rgb(0xc0, 0x4a, 0x3a),
            card_back: rgb(0x7a, 0x3f, 0x2a),
            card_back_dark: rgb(0x5a, 0x2c, 0x1d),
            card_back_light: rgb(0xd9, 0x8b, 0x5f),
            slot_bg: rgb(0x14, 0x0d, 0x08),
            slot_border: rgb(0x2a, 0x1d, 0x13),
            slot_symbol: rgb(0x4a, 0x36, 0x26),
            button_bg: rgb(0x1a, 0x11, 0x0b),
            button_hover: rgb(0x2a, 0x1d, 0x13),
            shadow: rgba(0, 0, 0, 95),
            overlay: rgba(8, 5, 3, 205),
        }
    }

    pub fn load() -> Theme {
        let name = std::fs::read_to_string("/run/kos/theme").unwrap_or_default();
        Theme::from_name(&name)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ButtonAction {
    NewGame,
    Undo,
    Auto,
    Quit,
}

#[derive(Clone, Copy, Debug)]
pub struct ButtonRect {
    pub rect: Rect,
    pub action: ButtonAction,
    pub label: &'static str,
}

#[derive(Clone, Debug)]
pub struct Layout {
    pub w: i32,
    pub h: i32,
    pub card_w: i32,
    pub card_h: i32,
    pub gap: i32,
    pub left: i32,
    pub top_bar_h: i32,
    pub bottom_bar_h: i32,
    pub top_row_y: i32,
    pub tableau_y: i32,
    pub bottom_bar_y: i32,
    pub tableau_max_h: i32,
    pub col_x: [i32; 7],
    pub stock: Rect,
    pub waste: Rect,
    pub foundations: [Rect; 4],
    pub tableau: [Rect; 7],
    pub play_area: Rect,
    pub buttons: [ButtonRect; 4],
    pub win_panel: Rect,
    pub win_button: Rect,
    pub ui_scale: i32,
}

impl Layout {
    pub fn new(w: i32, h: i32) -> Layout {
        let w = w.max(640);
        let h = h.max(480);
        let top_bar_h = 64;
        let bottom_bar_h = 46;
        let gap = 14;
        let side_margin = 24;
        let card_w = ((w - 2 * side_margin - 6 * gap) / 7).clamp(60, 124);
        let card_h = card_w * 7 / 5;
        let left = (w - (7 * card_w + 6 * gap)) / 2;
        let mut col_x = [0; 7];
        for i in 0..7 {
            col_x[i] = left + i as i32 * (card_w + gap);
        }
        let top_row_y = top_bar_h + 20;
        let tableau_y = top_row_y + card_h + 18;
        let bottom_bar_y = h - bottom_bar_h;
        let tableau_max_h = (bottom_bar_y - tableau_y - 12).max(card_h + 40);

        let stock = Rect::new(col_x[0], top_row_y, card_w, card_h);
        let waste = Rect::new(col_x[1], top_row_y, card_w, card_h);
        let mut foundations = [Rect::new(0, 0, 0, 0); 4];
        for i in 0..4 {
            foundations[i] = Rect::new(col_x[3 + i], top_row_y, card_w, card_h);
        }
        let mut tableau = [Rect::new(0, 0, 0, 0); 7];
        for i in 0..7 {
            tableau[i] = Rect::new(col_x[i], tableau_y, card_w, card_h);
        }
        let play_area = Rect::new(
            left - 18,
            top_row_y - 14,
            7 * card_w + 6 * gap + 36,
            bottom_bar_y - (top_row_y - 14) - 10,
        );

        let ui_scale = if w >= 1100 { 2 } else { 1 };
        let btn_h = if ui_scale == 2 { 34 } else { 26 };
        let btn_pad = if ui_scale == 2 { 12 } else { 8 };
        let btn_gap = if ui_scale == 2 { 8 } else { 6 };
        let labels: [(&'static str, ButtonAction); 4] = [
            ("НОВАЯ (N)", ButtonAction::NewGame),
            ("ОТМЕНА (U)", ButtonAction::Undo),
            ("АВТО (A)", ButtonAction::Auto),
            ("ВЫХОД (ESC)", ButtonAction::Quit),
        ];
        let widths: [i32; 4] = [
            font::text_width(labels[0].0, ui_scale) + 2 * btn_pad,
            font::text_width(labels[1].0, ui_scale) + 2 * btn_pad,
            font::text_width(labels[2].0, ui_scale) + 2 * btn_pad,
            font::text_width(labels[3].0, ui_scale) + 2 * btn_pad,
        ];
        let total = widths.iter().sum::<i32>() + btn_gap * 3;
        let mut bx = w - 24 - total;
        let by = (top_bar_h - btn_h) / 2;
        let mut buttons = [ButtonRect {
            rect: Rect::new(0, 0, 0, 0),
            action: ButtonAction::NewGame,
            label: "",
        }; 4];
        for i in 0..4 {
            buttons[i] = ButtonRect {
                rect: Rect::new(bx, by, widths[i], btn_h),
                action: labels[i].1,
                label: labels[i].0,
            };
            bx += widths[i] + btn_gap;
        }

        let panel_w = (w - 80).min(560);
        let panel_h = 300;
        let panel_x = (w - panel_w) / 2;
        let panel_y = (h - panel_h) / 2;
        let win_panel = Rect::new(panel_x, panel_y, panel_w, panel_h);
        let win_text = "НОВАЯ ИГРА (N)";
        let win_w = font::text_width(win_text, 2) + 44;
        let win_button = Rect::new((w - win_w) / 2, panel_y + 176, win_w, 42);

        Layout {
            w,
            h,
            card_w,
            card_h,
            gap,
            left,
            top_bar_h,
            bottom_bar_h,
            top_row_y,
            tableau_y,
            bottom_bar_y,
            tableau_max_h,
            col_x,
            stock,
            waste,
            foundations,
            tableau,
            play_area,
            buttons,
            win_panel,
            win_button,
            ui_scale,
        }
    }

    pub fn zone_at(&self, x: i32, y: i32) -> Option<Source> {
        if self.stock.contains(x, y) {
            return Some(Source::Stock);
        }
        if self.waste.contains(x, y) {
            return Some(Source::Waste);
        }
        for i in 0..4 {
            if self.foundations[i].contains(x, y) {
                return Some(Source::Foundation(i));
            }
        }
        for col in 0..7 {
            if x >= self.col_x[col]
                && x < self.col_x[col] + self.card_w
                && y >= self.tableau_y
                && y < self.bottom_bar_y
            {
                return Some(Source::Tableau(col));
            }
        }
        None
    }

    pub fn target_at(&self, x: i32, y: i32) -> Option<Target> {
        for i in 0..4 {
            if self.foundations[i].contains(x, y) {
                return Some(Target::Foundation(i));
            }
        }
        for col in 0..7 {
            if x >= self.col_x[col]
                && x < self.col_x[col] + self.card_w
                && y >= self.tableau_y
                && y < self.bottom_bar_y
            {
                return Some(Target::Tableau(col));
            }
        }
        None
    }

    pub fn button_at(&self, x: i32, y: i32) -> Option<ButtonAction> {
        for b in &self.buttons {
            if b.rect.contains(x, y) {
                return Some(b.action);
            }
        }
        None
    }

    pub fn tableau_card_at(&self, col: usize, x: i32, y: i32, game: &Game) -> Option<usize> {
        let cards = &game.board.tableau[col];
        if cards.is_empty() {
            return None;
        }
        let ys = tableau_offsets(cards, self);
        for i in (0..cards.len()).rev() {
            let r = Rect::new(self.col_x[col], self.tableau_y + ys[i], self.card_w, self.card_h);
            if r.contains(x, y) {
                return Some(i);
            }
        }
        None
    }

    pub fn tableau_card_rect(&self, col: usize, idx: usize, game: &Game) -> Option<Rect> {
        let cards = &game.board.tableau[col];
        if idx >= cards.len() {
            return None;
        }
        let ys = tableau_offsets(cards, self);
        Some(Rect::new(
            self.col_x[col],
            self.tableau_y + ys[idx],
            self.card_w,
            self.card_h,
        ))
    }
}

pub fn tableau_offsets(cards: &[Card], layout: &Layout) -> Vec<i32> {
    let n = cards.len();
    if n == 0 {
        return Vec::new();
    }
    let down = ((layout.card_h as f32) * 0.058).round() as i32;
    let up = ((layout.card_h as f32) * 0.15).round() as i32;
    let down = down.max(4);
    let up = up.max(down + 4);
    let mut steps: Vec<i32> = (0..n - 1)
        .map(|i| if cards[i].face_up { up } else { down })
        .collect();
    let sum: i32 = steps.iter().sum();
    let max_sum = (layout.tableau_max_h - layout.card_h).max(0);
    if sum > max_sum && sum > 0 {
        let scale = max_sum as f32 / sum as f32;
        for s in &mut steps {
            *s = ((*s as f32 * scale).floor() as i32).max(2);
        }
    }
    let mut ys = vec![0; n];
    for i in 1..n {
        ys[i] = ys[i - 1] + steps[i - 1];
    }
    ys
}

pub fn waste_fan(layout: &Layout) -> i32 {
    ((layout.card_w as f32) * 0.145).round().max(10.0) as i32
}

pub fn waste_top_rect(game: &Game, layout: &Layout) -> Option<Rect> {
    let n = game.board.waste.len();
    if n == 0 {
        return None;
    }
    let shown = n.min(4);
    let fan = waste_fan(layout);
    let x = layout.waste.x + (shown as i32 - 1) * fan;
    Some(Rect::new(x, layout.waste.y, layout.card_w, layout.card_h))
}

pub fn waste_hit(game: &Game, layout: &Layout, x: i32, y: i32) -> bool {
    if layout.waste.contains(x, y) {
        return true;
    }
    if let Some(r) = waste_top_rect(game, layout) {
        if r.contains(x, y) {
            return true;
        }
    }
    false
}

// --- пиксельные масти 9×9 ----------------------------------------------------

const SUIT_SPADES: [&str; 9] = [
    "....#....",
    "...###...",
    "..#####..",
    ".#######.",
    "#########",
    "#########",
    "...###...",
    "...###...",
    "..#####..",
];

const SUIT_HEARTS: [&str; 9] = [
    ".##...##.",
    "####.####",
    "#########",
    "#########",
    "#########",
    ".#######.",
    "..#####..",
    "...###...",
    "....#....",
];

const SUIT_DIAMONDS: [&str; 9] = [
    "....#....",
    "...###...",
    "..#####..",
    ".#######.",
    "#########",
    ".#######.",
    "..#####..",
    "...###...",
    "....#....",
];

const SUIT_CLUBS: [&str; 9] = [
    "...###...",
    "...###...",
    "..#####..",
    ".##.#.##.",
    "#########",
    "#########",
    "...###...",
    "...###...",
    "..#####..",
];

const PATTERN_DIAMOND: [&str; 5] = [
    "..#..",
    ".###.",
    "#####",
    ".###.",
    "..#..",
];

fn draw_bitmap<C: Canvas>(canvas: &mut C, rows: &[&str], x: i32, y: i32, scale: i32, color: Color) {
    for (ry, row) in rows.iter().enumerate() {
        let bytes = row.as_bytes();
        let mut rx = 0;
        while rx < bytes.len() {
            if bytes[rx] == b'#' {
                let start = rx;
                while rx < bytes.len() && bytes[rx] == b'#' {
                    rx += 1;
                }
                canvas.fill_rect(
                    x + start as i32 * scale,
                    y + ry as i32 * scale,
                    (rx - start) as i32 * scale,
                    scale,
                    color,
                );
            } else {
                rx += 1;
            }
        }
    }
}

pub fn draw_suit<C: Canvas>(canvas: &mut C, suit: Suit, x: i32, y: i32, scale: i32, color: Color) {
    let rows: &[&str] = match suit {
        Suit::Spades => &SUIT_SPADES,
        Suit::Hearts => &SUIT_HEARTS,
        Suit::Diamonds => &SUIT_DIAMONDS,
        Suit::Clubs => &SUIT_CLUBS,
    };
    draw_bitmap(canvas, rows, x, y, scale, color);
}

// --- карты -------------------------------------------------------------------

fn draw_card_back<C: Canvas>(canvas: &mut C, rect: Rect, theme: &Theme) {
    let r = (rect.w / 16).max(4);
    canvas.fill_round_rect(rect.x + 3, rect.y + 4, rect.w, rect.h, r, theme.shadow);
    canvas.fill_round_rect(rect.x, rect.y, rect.w, rect.h, r, theme.card_back_light);
    canvas.fill_round_rect(
        rect.x + 2,
        rect.y + 2,
        rect.w - 4,
        rect.h - 4,
        (r - 2).max(0),
        theme.card_back,
    );
    // Тонкая внутренняя рамка.
    canvas.stroke_round_rect(
        rect.x + 7,
        rect.y + 7,
        rect.w - 14,
        rect.h - 14,
        (r - 4).max(0),
        1,
        theme.card_back_light,
    );
    // Узор из маленьких ромбов, кроме центра.
    let cx = rect.x + rect.w / 2;
    let cy = rect.y + rect.h / 2;
    let step = 16;
    let mut py = rect.y + 16;
    while py + 5 < rect.y + rect.h - 14 {
        let mut px = rect.x + 16;
        while px + 5 < rect.x + rect.w - 14 {
            let dx = px + 2 - cx;
            let dy = py + 2 - cy;
            if dx * dx + dy * dy > 24 * 24 {
                draw_bitmap(canvas, &PATTERN_DIAMOND, px, py, 1, theme.card_back_dark);
            }
            px += step;
        }
        py += step;
    }
    // Центральный ромб.
    let s = 2;
    let size = 9 * s;
    draw_suit(
        canvas,
        Suit::Diamonds,
        cx - size / 2,
        cy - size / 2,
        s,
        theme.card_back_light,
    );
}

fn draw_card_face<C: Canvas>(canvas: &mut C, rect: Rect, card: Card, theme: &Theme) {
    let r = (rect.w / 16).max(4);
    let suit_color = if card.suit.is_red() { theme.red } else { theme.ink };
    canvas.fill_round_rect(rect.x + 3, rect.y + 4, rect.w, rect.h, r, theme.shadow);
    canvas.fill_round_rect(rect.x, rect.y, rect.w, rect.h, r, theme.card_border);
    canvas.fill_round_rect(
        rect.x + 2,
        rect.y + 2,
        rect.w - 4,
        rect.h - 4,
        (r - 2).max(0),
        theme.card_bg,
    );

    let rank_scale = if rect.w >= 80 { 2 } else { 1 };
    let label = card.rank_label();
    let pad = (rect.w / 16).max(6);
    let rank_w = font::text_width(label, rank_scale);
    let rank_h = 7 * rank_scale;

    // Верхний левый угол: ранг и маленькая масть.
    canvas.text(rect.x + pad, rect.y + pad - 2, label, rank_scale, suit_color);
    draw_suit(
        canvas,
        card.suit,
        rect.x + pad,
        rect.y + pad - 2 + rank_h + 4,
        1,
        suit_color,
    );

    // Нижний правый угол: ранг и масть над ним.
    let br_x = rect.x + rect.w - pad - rank_w;
    let br_y = rect.y + rect.h - pad - rank_h + 2;
    canvas.text(br_x, br_y, label, rank_scale, suit_color);
    draw_suit(
        canvas,
        card.suit,
        rect.x + rect.w - pad - 9,
        br_y - 4 - 9,
        1,
        suit_color,
    );

    // Центр.
    if card.rank == 1 {
        let s = if rect.w >= 110 { 5 } else { 4 };
        let size = 9 * s;
        draw_suit(
            canvas,
            card.suit,
            rect.x + (rect.w - size) / 2,
            rect.y + (rect.h - size) / 2,
            s,
            suit_color,
        );
    } else if card.rank >= 11 {
        let pw = (rect.w - 44).max(30);
        let ph = (rect.h - 68).max(40);
        let px = rect.x + (rect.w - pw) / 2;
        let py = rect.y + (rect.h - ph) / 2;
        canvas.fill_round_rect(px, py, pw, ph, 6, theme.card_border);
        canvas.fill_round_rect(px + 2, py + 2, pw - 4, ph - 4, 4, theme.card_panel);
        let ls = if rect.w >= 110 { 4 } else { 3 };
        let lw = font::text_width(label, ls);
        canvas.text(px + (pw - lw) / 2, py + 14, label, ls, suit_color);
        let ps = if rect.w >= 110 { 2 } else { 1 };
        let psize = 9 * ps;
        draw_suit(
            canvas,
            card.suit,
            px + (pw - psize) / 2,
            py + ph - psize - 14,
            ps,
            suit_color,
        );
    } else {
        let s = if rect.w >= 110 { 4 } else { 3 };
        let size = 9 * s;
        draw_suit(
            canvas,
            card.suit,
            rect.x + (rect.w - size) / 2,
            rect.y + (rect.h - size) / 2,
            s,
            suit_color,
        );
    }
}

enum SlotKind {
    Stock,
    Waste,
    Foundation(Suit),
    Tableau,
}

fn draw_slot<C: Canvas>(canvas: &mut C, rect: Rect, theme: &Theme, kind: SlotKind) {
    let r = (rect.w / 16).max(4);
    canvas.fill_round_rect(rect.x, rect.y, rect.w, rect.h, r, theme.slot_border);
    canvas.fill_round_rect(
        rect.x + 2,
        rect.y + 2,
        rect.w - 4,
        rect.h - 4,
        (r - 2).max(0),
        theme.slot_bg,
    );
    let cx = rect.x + rect.w / 2;
    let cy = rect.y + rect.h / 2;
    match kind {
        SlotKind::Stock => {
            let rad = (rect.w / 7).max(10);
            canvas.draw_arc(cx, cy, rad, -55.0, 235.0, 3, theme.slot_symbol);
            // Наконечник стрелки в конце дуги (угол 235°).
            let ang = 235.0_f32.to_radians();
            let ex = cx + (rad as f32 * ang.cos()).round() as i32;
            let ey = cy + (rad as f32 * ang.sin()).round() as i32;
            let tang = ang + std::f32::consts::FRAC_PI_2;
            let tx = tang.cos();
            let ty = tang.sin();
            let nx = -ty;
            let ny = tx;
            let tip_x = ex + (tx * 4.0).round() as i32;
            let tip_y = ey + (ty * 4.0).round() as i32;
            let bx = ex - (tx * 5.0).round() as i32;
            let by = ey - (ty * 5.0).round() as i32;
            let b1x = bx + (nx * 6.0).round() as i32;
            let b1y = by + (ny * 6.0).round() as i32;
            let b2x = bx - (nx * 6.0).round() as i32;
            let b2y = by - (ny * 6.0).round() as i32;
            canvas.draw_line(tip_x, tip_y, b1x, b1y, 3, theme.slot_symbol);
            canvas.draw_line(tip_x, tip_y, b2x, b2y, 3, theme.slot_symbol);
        }
        SlotKind::Waste => {}
        SlotKind::Foundation(suit) => {
            let s = 2;
            let size = 9 * s;
            draw_suit(
                canvas,
                suit,
                cx - size / 2,
                cy - size / 2,
                s,
                theme.slot_symbol,
            );
        }
        SlotKind::Tableau => {
            let s = 3;
            let w = font::text_width("К", s);
            canvas.text(cx - w / 2, cy - 7 * s / 2, "К", s, theme.slot_symbol);
        }
    }
}

fn draw_highlight<C: Canvas>(canvas: &mut C, rect: Rect, color: Color, thickness: i32) {
    let r = (rect.w / 16).max(4) + 3;
    canvas.stroke_round_rect(
        rect.x - 3,
        rect.y - 3,
        rect.w + 6,
        rect.h + 6,
        r,
        thickness,
        color,
    );
}

// --- отрисовка всего экрана --------------------------------------------------

fn draw_background<C: Canvas>(canvas: &mut C, layout: &Layout, theme: &Theme) {
    let bands = 32;
    for i in 0..bands {
        let t = i as f32 / (bands - 1) as f32;
        let c = lerp_color(theme.bg_top, theme.bg_bottom, t);
        let y0 = layout.h * i / bands;
        let y1 = layout.h * (i + 1) / bands;
        canvas.fill_rect(0, y0, layout.w, y1 - y0, c);
    }
}

fn draw_play_area<C: Canvas>(canvas: &mut C, layout: &Layout, theme: &Theme) {
    let p = layout.play_area;
    canvas.fill_round_rect(p.x, p.y, p.w, p.h, 18, theme.play_bg);
    canvas.stroke_round_rect(p.x, p.y, p.w, p.h, 18, 2, theme.play_border);
}

fn draw_stat<C: Canvas>(
    canvas: &mut C,
    x: i32,
    y: i32,
    label: &str,
    value: &str,
    scale: i32,
    theme: &Theme,
) -> i32 {
    let lw = canvas.text(x, y, label, scale, theme.dim);
    let mut cx = x + lw + 4 * scale;
    let vw = canvas.text(cx, y, value, scale, theme.cream);
    cx += vw;
    cx
}

fn draw_sep<C: Canvas>(canvas: &mut C, x: i32, y: i32, scale: i32, theme: &Theme) -> i32 {
    let mut cx = x + 4 * scale;
    cx += canvas.text(cx, y, "·", scale, theme.dim);
    cx + 4 * scale
}

fn draw_top_bar<C: Canvas>(
    canvas: &mut C,
    game: &Game,
    ui: &UiState,
    layout: &Layout,
    elapsed_secs: u64,
    theme: &Theme,
) {
    canvas.fill_rect(0, 0, layout.w, layout.top_bar_h, theme.panel);
    canvas.fill_rect(0, layout.top_bar_h - 1, layout.w, 1, theme.panel_border);

    // Мини-карта с бубновым тузом.
    let ix = 24;
    let iy = (layout.top_bar_h - 28) / 2;
    canvas.fill_round_rect(ix + 2, iy + 3, 20, 28, 4, theme.shadow);
    canvas.fill_round_rect(ix, iy, 20, 28, 4, theme.card_border);
    canvas.fill_round_rect(ix + 2, iy + 2, 16, 24, 2, theme.card_bg);
    draw_suit(canvas, Suit::Diamonds, ix + 6, iy + 10, 1, theme.red);

    let scale = layout.ui_scale;
    let title = "КОСЫНКА";
    let title_x = 54;
    let title_y = (layout.top_bar_h - 7 * scale) / 2;
    let tw = canvas.text(title_x, title_y, title, scale, theme.cream);

    let time_str = format!("{:02}:{:02}", elapsed_secs / 60, elapsed_secs % 60);
    let mut sx = title_x + tw + 36;
    let sy = title_y;
    sx = draw_stat(canvas, sx, sy, "ВРЕМЯ", &time_str, scale, theme);
    sx = draw_sep(canvas, sx, sy, scale, theme);
    sx = draw_stat(canvas, sx, sy, "ХОДЫ", &game.board.moves.to_string(), scale, theme);
    sx = draw_sep(canvas, sx, sy, scale, theme);
    let _ = draw_stat(canvas, sx, sy, "СЧЁТ", &game.board.score.to_string(), scale, theme);

    for b in &layout.buttons {
        let enabled = match b.action {
            ButtonAction::NewGame | ButtonAction::Quit => true,
            ButtonAction::Undo => !game.undo.is_empty() || game.held.is_some(),
            ButtonAction::Auto => game.can_auto_move(),
        };
        let hovered = b.rect.contains(ui.mouse.0, ui.mouse.1);
        let (bg, border, fg) = if !enabled {
            (theme.button_bg, theme.panel_border, theme.dim)
        } else if hovered {
            (theme.button_hover, theme.accent2, theme.accent)
        } else {
            (theme.button_bg, theme.panel_border, theme.cream)
        };
        canvas.fill_round_rect(b.rect.x, b.rect.y, b.rect.w, b.rect.h, 8, border);
        canvas.fill_round_rect(
            b.rect.x + 2,
            b.rect.y + 2,
            b.rect.w - 4,
            b.rect.h - 4,
            6,
            bg,
        );
        let bw = font::text_width(b.label, scale);
        let tx = b.rect.x + (b.rect.w - bw) / 2;
        let ty = b.rect.y + (b.rect.h - 7 * scale) / 2;
        canvas.text(tx, ty, b.label, scale, fg);
    }
}

fn draw_bottom_bar<C: Canvas>(canvas: &mut C, layout: &Layout, theme: &Theme) {
    canvas.fill_rect(0, layout.bottom_bar_y, layout.w, layout.bottom_bar_h, theme.panel);
    canvas.fill_rect(0, layout.bottom_bar_y, layout.w, 1, theme.panel_border);

    let help1 = "←→ ВЫБОР · ↑↓ КАРТА · ENTER/ПРОБЕЛ ВЗЯТЬ/ПОЛОЖИТЬ · N НОВАЯ · U ОТМЕНА · ESC ВЫХОД";
    let mut s1 = layout.ui_scale;
    let mut w1 = font::text_width(help1, s1);
    if w1 > layout.w - 24 {
        s1 = 1;
        w1 = font::text_width(help1, s1);
    }
    let y1 = layout.bottom_bar_y + if s1 == 2 { 8 } else { 10 };
    canvas.text((layout.w - w1) / 2, y1, help1, s1, theme.muted);

    let help2_full = "1–7 СТОЛБЦЫ · 8 КОЛОДА · 9 СБРОС · 0 ДОМ · A АВТО · F11 ПОЛНЫЙ ЭКРАН · МЫШЬ: ПЕРЕТАЩИТЬ ИЛИ ДВОЙНОЙ КЛИК — В ДОМ";
    let help2_short = "1–7 СТОЛБЦЫ · 8 КОЛОДА · 9 СБРОС · 0 ДОМ · A АВТО · F11 ЭКРАН";
    let help2 = if font::text_width(help2_full, 1) <= layout.w - 24 {
        help2_full
    } else {
        help2_short
    };
    let w2 = font::text_width(help2, 1);
    let y2 = layout.bottom_bar_y + if s1 == 2 { 28 } else { 24 };
    canvas.text((layout.w - w2) / 2, y2, help2, 1, theme.dim);
}

fn draw_stock<C: Canvas>(
    canvas: &mut C,
    game: &Game,
    ui: &UiState,
    layout: &Layout,
    theme: &Theme,
) {
    if game.board.stock.is_empty() {
        draw_slot(canvas, layout.stock, theme, SlotKind::Stock);
    } else {
        let n = game.board.stock.len().min(3);
        for i in (0..n).rev() {
            let off = i as i32 * 3;
            draw_card_back(
                canvas,
                Rect::new(
                    layout.stock.x + off,
                    layout.stock.y + off,
                    layout.card_w,
                    layout.card_h,
                ),
                theme,
            );
        }
    }
    if game.held.is_none() && ui.selected == Source::Stock {
        draw_highlight(canvas, layout.stock, theme.accent, 3);
    }
}

fn draw_waste<C: Canvas>(
    canvas: &mut C,
    game: &Game,
    ui: &UiState,
    layout: &Layout,
    theme: &Theme,
) {
    let n = game.board.waste.len();
    if n == 0 {
        draw_slot(canvas, layout.waste, theme, SlotKind::Waste);
        if game.held.is_none() && ui.selected == Source::Waste {
            draw_highlight(canvas, layout.waste, theme.accent, 3);
        }
        return;
    }
    let fan = waste_fan(layout);
    let shown = n.min(4);
    let start = n - shown;
    for k in 0..shown {
        let card = game.board.waste[start + k];
        let r = Rect::new(
            layout.waste.x + k as i32 * fan,
            layout.waste.y,
            layout.card_w,
            layout.card_h,
        );
        draw_card_face(canvas, r, card, theme);
    }
    if game.held.is_none() && ui.selected == Source::Waste {
        if let Some(r) = waste_top_rect(game, layout) {
            draw_highlight(canvas, r, theme.accent, 3);
        }
    }
}

fn draw_foundations<C: Canvas>(
    canvas: &mut C,
    game: &Game,
    ui: &UiState,
    layout: &Layout,
    theme: &Theme,
) {
    for i in 0..4 {
        let rect = layout.foundations[i];
        if let Some(card) = game.board.foundations[i].last() {
            draw_card_face(canvas, rect, *card, theme);
        } else {
            draw_slot(canvas, rect, theme, SlotKind::Foundation(Suit::ALL[i]));
        }
        if game.held.is_none() && ui.selected == Source::Foundation(i) {
            draw_highlight(canvas, rect, theme.accent, 3);
        }
    }
}

fn draw_tableau<C: Canvas>(
    canvas: &mut C,
    game: &Game,
    ui: &UiState,
    layout: &Layout,
    theme: &Theme,
) {
    for col in 0..7 {
        let cards = &game.board.tableau[col];
        if cards.is_empty() {
            draw_slot(canvas, layout.tableau[col], theme, SlotKind::Tableau);
            if game.held.is_none() && ui.selected == Source::Tableau(col) {
                draw_highlight(canvas, layout.tableau[col], theme.accent, 3);
            }
            continue;
        }
        let ys = tableau_offsets(cards, layout);
        for (i, card) in cards.iter().enumerate() {
            let r = Rect::new(
                layout.col_x[col],
                layout.tableau_y + ys[i],
                layout.card_w,
                layout.card_h,
            );
            if card.face_up {
                draw_card_face(canvas, r, *card, theme);
            } else {
                draw_card_back(canvas, r, theme);
            }
            if game.held.is_none()
                && ui.selected == Source::Tableau(col)
                && i == ui.sel_card
                && card.face_up
            {
                draw_highlight(canvas, r, theme.accent, 3);
            }
        }
    }
}

fn draw_drop_highlights<C: Canvas>(
    canvas: &mut C,
    game: &Game,
    ui: &UiState,
    layout: &Layout,
    theme: &Theme,
) {
    let held = match &game.held {
        Some(h) => h,
        None => return,
    };
    let first = match held.cards.first() {
        Some(c) => *c,
        None => return,
    };
    let target = if ui.mouse_down {
        layout.target_at(ui.mouse.0, ui.mouse.1)
    } else {
        match ui.selected {
            Source::Foundation(i) => Some(Target::Foundation(i)),
            Source::Tableau(col) => Some(Target::Tableau(col)),
            _ => None,
        }
    };

    // Дома: подсвечиваем подходящий дом.
    for i in 0..4 {
        let valid = held.cards.len() == 1
            && i == first.suit.index()
            && game.board.can_place_on_foundation(first);
        if valid {
            let color = if target == Some(Target::Foundation(i)) {
                theme.accent
            } else {
                theme.accent2
            };
            draw_highlight(canvas, layout.foundations[i], color, 3);
        } else if target == Some(Target::Foundation(i)) {
            draw_highlight(canvas, layout.foundations[i], theme.red, 3);
        }
    }

    // Столбцы: подсвечиваем те, куда можно положить.
    for col in 0..7 {
        let valid = game.board.can_place_on_tableau(first, col);
        let rect = if game.board.tableau[col].is_empty() {
            layout.tableau[col]
        } else {
            let top = game.board.tableau[col].len() - 1;
            layout
                .tableau_card_rect(col, top, game)
                .unwrap_or(layout.tableau[col])
        };
        if valid {
            let color = if target == Some(Target::Tableau(col)) {
                theme.accent
            } else {
                theme.accent2
            };
            draw_highlight(canvas, rect, color, 3);
        } else if target == Some(Target::Tableau(col)) {
            draw_highlight(canvas, rect, theme.red, 3);
        }
    }
}

fn draw_held<C: Canvas>(
    canvas: &mut C,
    game: &Game,
    ui: &UiState,
    layout: &Layout,
    theme: &Theme,
) {
    let held = match &game.held {
        Some(h) => h,
        None => return,
    };
    let (hx, hy) = if ui.mouse_down {
        (ui.mouse.0 - ui.drag_offset.0, ui.mouse.1 - ui.drag_offset.1)
    } else {
        match ui.selected {
            Source::Tableau(col) => (layout.col_x[col] + 14, layout.tableau_y + 14),
            Source::Foundation(i) => (layout.foundations[i].x + 14, layout.foundations[i].y + 14),
            Source::Waste => (layout.waste.x + 14, layout.waste.y + 14),
            Source::Stock => (layout.stock.x + 14, layout.stock.y + 14),
        }
    };
    let step = ((layout.card_h as f32) * 0.15).round() as i32;
    for (i, card) in held.cards.iter().enumerate() {
        let r = Rect::new(hx, hy + i as i32 * step, layout.card_w, layout.card_h);
        draw_card_face(canvas, r, *card, theme);
    }
}

fn draw_toast<C: Canvas>(
    canvas: &mut C,
    ui: &UiState,
    layout: &Layout,
    now_ms: u64,
    theme: &Theme,
) {
    let (msg, until) = match &ui.message {
        Some((m, u)) => (m, *u),
        None => return,
    };
    if now_ms >= until {
        return;
    }
    let mut scale = 2;
    let mut tw = font::text_width(msg, scale);
    if tw + 32 > layout.w - 40 {
        scale = 1;
        tw = font::text_width(msg, scale);
    }
    let w = tw + 32;
    let h = 7 * scale + 16;
    let x = (layout.w - w) / 2;
    let y = layout.bottom_bar_y - h - 12;
    canvas.fill_round_rect(x, y, w, h, 8, theme.accent2);
    canvas.fill_round_rect(x + 2, y + 2, w - 4, h - 4, 6, theme.panel);
    canvas.text(
        x + (w - tw) / 2,
        y + (h - 7 * scale) / 2,
        msg,
        scale,
        theme.cream,
    );
}

fn draw_stats_centered<C: Canvas>(
    canvas: &mut C,
    cx: i32,
    y: i32,
    scale: i32,
    elapsed_secs: u64,
    moves: u32,
    score: i32,
    theme: &Theme,
) {
    let time_str = format!("{:02}:{:02}", elapsed_secs / 60, elapsed_secs % 60);
    let moves_str = moves.to_string();
    let score_str = score.to_string();
    let parts: [(&str, &str); 3] = [("ВРЕМЯ", &time_str), ("ХОДЫ", &moves_str), ("СЧЁТ", &score_str)];
    let sep_w = 4 * scale + font::text_width("·", scale) + 4 * scale;
    let mut total = 0;
    for (i, (label, value)) in parts.iter().enumerate() {
        if i > 0 {
            total += sep_w;
        }
        total += font::text_width(label, scale) + 4 * scale + font::text_width(value, scale);
    }
    let mut x = cx - total / 2;
    for (i, (label, value)) in parts.iter().enumerate() {
        if i > 0 {
            x += 4 * scale;
            x += canvas.text(x, y, "·", scale, theme.dim);
            x += 4 * scale;
        }
        x += canvas.text(x, y, label, scale, theme.dim);
        x += 4 * scale;
        x += canvas.text(x, y, value, scale, theme.cream);
    }
}

fn draw_win_overlay<C: Canvas>(
    canvas: &mut C,
    game: &Game,
    ui: &UiState,
    layout: &Layout,
    elapsed_secs: u64,
    theme: &Theme,
) {
    canvas.fill_rect(0, 0, layout.w, layout.h, theme.overlay);
    let p = layout.win_panel;
    canvas.fill_round_rect(p.x, p.y, p.w, p.h, 18, theme.accent2);
    canvas.fill_round_rect(p.x + 3, p.y + 3, p.w - 6, p.h - 6, 15, theme.panel);

    // Ромбики по углам панели.
    draw_suit(canvas, Suit::Diamonds, p.x + 22, p.y + 22, 2, theme.accent2);
    draw_suit(canvas, Suit::Diamonds, p.x + p.w - 22 - 18, p.y + 22, 2, theme.accent2);
    draw_suit(canvas, Suit::Diamonds, p.x + 22, p.y + p.h - 22 - 18, 2, theme.accent2);
    draw_suit(
        canvas,
        Suit::Diamonds,
        p.x + p.w - 22 - 18,
        p.y + p.h - 22 - 18,
        2,
        theme.accent2,
    );

    let title = "ПОБЕДА!";
    let ts = 5;
    let tw = font::text_width(title, ts);
    canvas.text(p.x + (p.w - tw) / 2, p.y + 34, title, ts, theme.accent);

    let sub = "ВСЕ 52 КАРТЫ В ДОМАХ";
    let sw = font::text_width(sub, 2);
    canvas.text(p.x + (p.w - sw) / 2, p.y + 92, sub, 2, theme.cream);

    draw_stats_centered(
        canvas,
        p.x + p.w / 2,
        p.y + 124,
        2,
        elapsed_secs,
        game.board.moves,
        game.board.score,
        theme,
    );

    let b = layout.win_button;
    let hovered = b.contains(ui.mouse.0, ui.mouse.1);
    let fill = if hovered { theme.accent_light } else { theme.accent };
    canvas.fill_round_rect(b.x, b.y, b.w, b.h, 10, fill);
    let label = "НОВАЯ ИГРА (N)";
    let lw = font::text_width(label, 2);
    canvas.text(
        b.x + (b.w - lw) / 2,
        b.y + (b.h - 14) / 2,
        label,
        2,
        theme.panel,
    );

    let hint = "N — НОВАЯ · U — ОТМЕНА · ESC — ВЫХОД";
    let mut hs = 2;
    let mut hw = font::text_width(hint, hs);
    if hw > p.w - 40 {
        hs = 1;
        hw = font::text_width(hint, hs);
    }
    canvas.text(p.x + (p.w - hw) / 2, p.y + 240, hint, hs, theme.dim);
}

pub fn draw_app<C: Canvas>(
    canvas: &mut C,
    game: &Game,
    ui: &UiState,
    layout: &Layout,
    elapsed_secs: u64,
    now_ms: u64,
) {
    let theme = &ui.theme;
    draw_background(canvas, layout, theme);
    draw_play_area(canvas, layout, theme);
    draw_top_bar(canvas, game, ui, layout, elapsed_secs, theme);
    draw_bottom_bar(canvas, layout, theme);
    draw_stock(canvas, game, ui, layout, theme);
    draw_waste(canvas, game, ui, layout, theme);
    draw_foundations(canvas, game, ui, layout, theme);
    draw_tableau(canvas, game, ui, layout, theme);
    draw_drop_highlights(canvas, game, ui, layout, theme);
    draw_held(canvas, game, ui, layout, theme);
    draw_toast(canvas, ui, layout, now_ms, theme);
    if game.board.won {
        draw_win_overlay(canvas, game, ui, layout, elapsed_secs, theme);
    }
}
