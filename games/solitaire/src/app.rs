// ==============================================================================
// kOS «Косынка» — управление игрой (клавиатура, мышь, автосбор)
// ==============================================================================
// Здесь нет SDL: на вход приходят события ввода, на выходе — состояние игры
// и интерфейса. Благодаря этому логику можно гонять локально, без QEMU.

use crate::game::{Game, Source, Target};
use crate::render::{self, ButtonAction, Canvas, Layout, Theme};

pub const KEY_ESCAPE: i32 = 27;
pub const KEY_RETURN: i32 = 13;
pub const KEY_SPACE: i32 = 32;
pub const KEY_LEFT: i32 = 0x4000_0050;
pub const KEY_RIGHT: i32 = 0x4000_004F;
pub const KEY_UP: i32 = 0x4000_0052;
pub const KEY_DOWN: i32 = 0x4000_0051;
pub const KEY_F11: i32 = 0x4000_0044;

pub enum InputEvent {
    KeyDown(i32),
    MouseMove(i32, i32),
    MouseDown(i32, i32),
    MouseUp(i32, i32),
}

pub struct UiState {
    pub selected: Source,
    pub sel_card: usize,
    pub mouse: (i32, i32),
    pub mouse_down: bool,
    pub drag_offset: (i32, i32),
    pub drag_start: (i32, i32),
    pub last_click: Option<(u64, i32, i32, Source)>,
    pub message: Option<(String, u64)>,
    pub auto_finish_at: Option<u64>,
    pub auto_finish_done: bool,
    pub theme: Theme,
}

impl UiState {
    pub fn new() -> UiState {
        UiState {
            selected: Source::Stock,
            sel_card: 0,
            mouse: (0, 0),
            mouse_down: false,
            drag_offset: (0, 0),
            drag_start: (0, 0),
            last_click: None,
            message: None,
            auto_finish_at: None,
            auto_finish_done: false,
            theme: Theme::load(),
        }
    }
}

pub struct App {
    pub game: Game,
    pub ui: UiState,
    pub running: bool,
    pub seed: u64,
    pub start_ms: u64,
    pub toggle_fullscreen: bool,
    next_seed: u64,
}

fn is_key(sym: i32, latin: u8, cyr_lower: u32, cyr_upper: u32) -> bool {
    sym == latin as i32 || sym == cyr_lower as i32 || sym == cyr_upper as i32
}

fn is_new_game(sym: i32) -> bool {
    is_key(sym, b'n', 0x43D, 0x41D)
}

fn is_undo(sym: i32) -> bool {
    is_key(sym, b'u', 0x433, 0x413)
}

fn is_auto(sym: i32) -> bool {
    is_key(sym, b'a', 0x444, 0x424)
}

impl App {
    pub fn new(seed: u64) -> App {
        let mut app = App {
            game: Game::new(seed),
            ui: UiState::new(),
            running: true,
            seed,
            start_ms: 0,
            toggle_fullscreen: false,
            next_seed: seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407),
        };
        app.select_zone(Source::Stock);
        app
    }

    pub fn elapsed_secs(&self, now_ms: u64) -> u64 {
        now_ms.saturating_sub(self.start_ms) / 1000
    }

    fn reset_ui(&mut self, now_ms: u64) {
        self.start_ms = now_ms;
        self.ui.selected = Source::Stock;
        self.ui.sel_card = 0;
        self.ui.mouse_down = false;
        self.ui.last_click = None;
        self.ui.message = None;
        self.ui.auto_finish_at = None;
        self.ui.auto_finish_done = false;
    }

    pub fn new_game(&mut self, now_ms: u64) {
        self.next_seed = self
            .next_seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.seed = self.next_seed;
        self.game.new_game(self.seed);
        self.reset_ui(now_ms);
    }

    pub fn new_game_with_seed(&mut self, seed: u64, now_ms: u64) {
        self.seed = seed;
        self.game.new_game(seed);
        self.reset_ui(now_ms);
    }

    fn show_message(&mut self, text: &str, now_ms: u64) {
        self.ui.message = Some((text.to_string(), now_ms + 1600));
    }

    fn select_zone(&mut self, source: Source) {
        self.ui.selected = source;
        match source {
            Source::Tableau(col) if col < 7 => {
                let len = self.game.board.tableau[col].len();
                self.ui.sel_card = if len > 0 { len - 1 } else { 0 };
            }
            _ => self.ui.sel_card = 0,
        }
    }

    fn clamp_selection(&mut self) {
        if let Source::Tableau(col) = self.ui.selected {
            if col < 7 {
                let cards = &self.game.board.tableau[col];
                if cards.is_empty() {
                    self.ui.sel_card = 0;
                } else {
                    if self.ui.sel_card >= cards.len() {
                        self.ui.sel_card = cards.len() - 1;
                    }
                    if !cards[self.ui.sel_card].face_up {
                        if let Some(pos) = cards.iter().rposition(|c| c.face_up) {
                            self.ui.sel_card = pos;
                        } else {
                            self.ui.sel_card = cards.len() - 1;
                        }
                    }
                }
            }
        }
    }

    fn cycle_selection(&mut self, dir: i32) {
        let mut zones: Vec<Source> = Vec::new();
        if self.game.held.is_none() {
            zones.push(Source::Stock);
            zones.push(Source::Waste);
        }
        for i in 0..4 {
            zones.push(Source::Foundation(i));
        }
        for col in 0..7 {
            zones.push(Source::Tableau(col));
        }
        let cur = zones.iter().position(|&z| z == self.ui.selected);
        let next = match cur {
            Some(i) => ((i as i32 + dir).rem_euclid(zones.len() as i32)) as usize,
            None => {
                if dir >= 0 {
                    0
                } else {
                    zones.len() - 1
                }
            }
        };
        self.select_zone(zones[next]);
    }

    fn move_selection_card(&mut self, dir: i32) {
        match self.ui.selected {
            Source::Tableau(col) if col < 7 => {
                let cards = &self.game.board.tableau[col];
                if cards.is_empty() {
                    return;
                }
                let first_up = cards
                    .iter()
                    .position(|c| c.face_up)
                    .unwrap_or(cards.len() - 1);
                let mut idx = self.ui.sel_card.min(cards.len() - 1).max(first_up);
                if dir > 0 && idx + 1 < cards.len() {
                    idx += 1;
                } else if dir < 0 && idx > first_up {
                    idx -= 1;
                }
                self.ui.sel_card = idx;
            }
            Source::Foundation(i) => {
                let ni = ((i as i32 + dir).rem_euclid(4)) as usize;
                self.ui.selected = Source::Foundation(ni);
                self.ui.sel_card = 0;
            }
            _ => {}
        }
    }

    fn is_double_click(&self, now_ms: u64, x: i32, y: i32, source: Source) -> bool {
        if let Some((t, lx, ly, s)) = self.ui.last_click {
            now_ms.saturating_sub(t) <= 350
                && s == source
                && (x - lx).abs() <= 12
                && (y - ly).abs() <= 12
        } else {
            false
        }
    }

    fn do_undo(&mut self, now_ms: u64) {
        let was_won = self.game.board.won;
        if self.game.held.is_some() {
            self.game.cancel_held();
            self.ui.mouse_down = false;
            self.ui.auto_finish_at = None;
            self.clamp_selection();
            return;
        }
        match self.game.undo() {
            Ok(()) => {
                if was_won || self.game.is_auto_finish_ready() {
                    self.ui.auto_finish_done = true;
                }
                self.ui.auto_finish_at = None;
                self.ui.mouse_down = false;
                self.clamp_selection();
            }
            Err(msg) => self.show_message(msg, now_ms),
        }
    }

    fn do_auto(&mut self, now_ms: u64) {
        if self.game.held.is_some() {
            self.show_message("СНАЧАЛА ПОЛОЖИТЕ КАРТЫ", now_ms);
            return;
        }
        match self.game.auto_move_all() {
            Ok(n) => {
                self.show_message(&format!("В ДОМ: {}", n), now_ms);
                self.ui.auto_finish_at = None;
                self.clamp_selection();
            }
            Err(msg) => self.show_message(msg, now_ms),
        }
    }

    fn try_drop(&mut self, target: Target, now_ms: u64) {
        match self.game.drop_on(target) {
            Ok(()) => {
                self.ui.auto_finish_at = None;
                match target {
                    Target::Foundation(i) => self.select_zone(Source::Foundation(i)),
                    Target::Tableau(col) => self.select_zone(Source::Tableau(col)),
                }
            }
            Err(msg) => self.show_message(msg, now_ms),
        }
    }

    fn try_auto_to_foundation(&mut self, source: Source, tableau_index: Option<usize>, now_ms: u64) {
        if let Err(msg) = self.game.pick_up(source, tableau_index) {
            self.show_message(msg, now_ms);
            return;
        }
        let card = match self.game.held.as_ref().and_then(|h| h.cards.first().copied()) {
            Some(c) => c,
            None => {
                self.game.cancel_held();
                return;
            }
        };
        if self.game.held.as_ref().map(|h| h.cards.len()).unwrap_or(0) != 1 {
            self.game.cancel_held();
            self.show_message("В ДОМ КЛАДУТ ТОЛЬКО ОДНУ КАРТУ", now_ms);
            return;
        }
        let target = Target::Foundation(card.suit.index());
        match self.game.drop_on(target) {
            Ok(()) => {
                self.ui.auto_finish_at = None;
                self.select_zone(Source::Foundation(card.suit.index()));
            }
            Err(msg) => {
                self.show_message(msg, now_ms);
                self.game.cancel_held();
                self.clamp_selection();
            }
        }
    }

    fn handle_enter(&mut self, now_ms: u64) {
        if self.game.held.is_none() {
            let source = self.ui.selected;
            if source == Source::Stock {
                match self.game.draw_stock() {
                    Ok(()) => self.ui.auto_finish_at = None,
                    Err(msg) => self.show_message(msg, now_ms),
                }
                return;
            }
            let idx = if matches!(source, Source::Tableau(_)) {
                Some(self.ui.sel_card)
            } else {
                None
            };
            match self.game.pick_up(source, idx) {
                Ok(()) => {
                    self.ui.auto_finish_at = None;
                }
                Err(msg) => self.show_message(msg, now_ms),
            }
        } else {
            let target = match self.ui.selected {
                Source::Foundation(_) => {
                    let held = self.game.held.as_ref().unwrap();
                    if held.cards.len() != 1 {
                        self.show_message("В ДОМ КЛАДУТ ТОЛЬКО ОДНУ КАРТУ", now_ms);
                        return;
                    }
                    Some(Target::Foundation(held.cards[0].suit.index()))
                }
                Source::Tableau(col) => Some(Target::Tableau(col)),
                _ => None,
            };
            let target = match target {
                Some(t) => t,
                None => {
                    self.show_message("ВЫБЕРИТЕ СТОЛБЕЦ ИЛИ ДОМ", now_ms);
                    return;
                }
            };
            match self.game.drop_on(target) {
                Ok(()) => {
                    self.ui.auto_finish_at = None;
                    match target {
                        Target::Foundation(i) => self.select_zone(Source::Foundation(i)),
                        Target::Tableau(col) => self.select_zone(Source::Tableau(col)),
                    }
                }
                Err(msg) => self.show_message(msg, now_ms),
            }
        }
    }

    fn handle_key(&mut self, sym: i32, now_ms: u64) {
        if sym == KEY_F11 {
            self.toggle_fullscreen = true;
            return;
        }
        if self.game.board.won {
            if is_new_game(sym) {
                self.new_game(now_ms);
            } else if is_undo(sym) {
                self.do_undo(now_ms);
            } else if sym == KEY_ESCAPE {
                self.running = false;
            }
            return;
        }
        if sym == KEY_ESCAPE {
            if self.game.held.is_some() {
                self.game.cancel_held();
                self.ui.mouse_down = false;
                self.ui.auto_finish_at = None;
                self.clamp_selection();
            } else {
                self.running = false;
            }
            return;
        }
        if is_new_game(sym) {
            self.new_game(now_ms);
            return;
        }
        if is_undo(sym) {
            self.do_undo(now_ms);
            return;
        }
        if is_auto(sym) {
            self.do_auto(now_ms);
            return;
        }
        if sym == KEY_LEFT {
            self.cycle_selection(-1);
            return;
        }
        if sym == KEY_RIGHT {
            self.cycle_selection(1);
            return;
        }
        if sym == KEY_UP {
            self.move_selection_card(1);
            return;
        }
        if sym == KEY_DOWN {
            self.move_selection_card(-1);
            return;
        }
        if sym == KEY_RETURN || sym == KEY_SPACE {
            self.handle_enter(now_ms);
            return;
        }
        if (49..=55).contains(&sym) {
            self.select_zone(Source::Tableau((sym - 49) as usize));
            return;
        }
        if sym == 56 {
            self.select_zone(Source::Stock);
            return;
        }
        if sym == 57 {
            self.select_zone(Source::Waste);
            return;
        }
        if sym == 48 {
            if let Some(held) = &self.game.held {
                if held.cards.len() == 1 {
                    self.select_zone(Source::Foundation(held.cards[0].suit.index()));
                    return;
                }
            }
            self.select_zone(Source::Foundation(0));
        }
    }

    fn handle_mouse_down(&mut self, x: i32, y: i32, now_ms: u64, layout: &Layout) {
        self.ui.mouse = (x, y);
        if self.game.board.won {
            if layout.win_button.contains(x, y) {
                self.new_game(now_ms);
            }
            return;
        }
        if let Some(action) = layout.button_at(x, y) {
            self.ui.last_click = None;
            match action {
                ButtonAction::NewGame => self.new_game(now_ms),
                ButtonAction::Undo => self.do_undo(now_ms),
                ButtonAction::Auto => self.do_auto(now_ms),
                ButtonAction::Quit => self.running = false,
            }
            return;
        }
        if self.game.held.is_some() {
            if self.ui.mouse_down {
                return;
            }
            if let Some(t) = layout.target_at(x, y) {
                self.try_drop(t, now_ms);
            } else {
                self.game.cancel_held();
                self.ui.auto_finish_at = None;
                self.clamp_selection();
            }
            return;
        }

        // Колода.
        if layout.stock.contains(x, y) {
            self.ui.last_click = None;
            self.select_zone(Source::Stock);
            match self.game.draw_stock() {
                Ok(()) => self.ui.auto_finish_at = None,
                Err(msg) => self.show_message(msg, now_ms),
            }
            return;
        }

        // Сброс (включая веер).
        if render::waste_hit(&self.game, layout, x, y) {
            self.select_zone(Source::Waste);
            if self.game.board.waste.is_empty() {
                return;
            }
            if self.is_double_click(now_ms, x, y, Source::Waste) {
                self.ui.last_click = None;
                self.try_auto_to_foundation(Source::Waste, None, now_ms);
                return;
            }
            self.ui.last_click = Some((now_ms, x, y, Source::Waste));
            if let Some(r) = render::waste_top_rect(&self.game, layout) {
                if self.game.pick_up(Source::Waste, None).is_ok() {
                    self.ui.mouse_down = true;
                    self.ui.drag_offset = (x - r.x, y - r.y);
                    self.ui.drag_start = (x, y);
                } else {
                    self.show_message("НЕЛЬЗЯ ВЗЯТЬ КАРТУ", now_ms);
                }
            }
            return;
        }

        // Дома.
        for i in 0..4 {
            if layout.foundations[i].contains(x, y) {
                self.select_zone(Source::Foundation(i));
                if !self.game.board.foundations[i].is_empty()
                    && self.game.pick_up(Source::Foundation(i), None).is_ok()
                {
                    self.ui.mouse_down = true;
                    self.ui.drag_offset = (x - layout.foundations[i].x, y - layout.foundations[i].y);
                    self.ui.drag_start = (x, y);
                }
                return;
            }
        }

        // Столбцы.
        for col in 0..7 {
            if x >= layout.col_x[col]
                && x < layout.col_x[col] + layout.card_w
                && y >= layout.tableau_y
                && y < layout.bottom_bar_y
            {
                self.select_zone(Source::Tableau(col));
                if let Some(idx) = layout.tableau_card_at(col, x, y, &self.game) {
                    let card = self.game.board.tableau[col][idx];
                    if card.face_up {
                        self.ui.sel_card = idx;
                        let is_top = idx + 1 == self.game.board.tableau[col].len();
                        if is_top && self.is_double_click(now_ms, x, y, Source::Tableau(col)) {
                            self.ui.last_click = None;
                            self.try_auto_to_foundation(Source::Tableau(col), Some(idx), now_ms);
                            return;
                        }
                        self.ui.last_click = Some((now_ms, x, y, Source::Tableau(col)));
                        if let Some(r) = layout.tableau_card_rect(col, idx, &self.game) {
                            if self.game.pick_up(Source::Tableau(col), Some(idx)).is_ok() {
                                self.ui.mouse_down = true;
                                self.ui.drag_offset = (x - r.x, y - r.y);
                                self.ui.drag_start = (x, y);
                            } else {
                                self.show_message("ЭТУ ПОСЛЕДОВАТЕЛЬНОСТЬ НЕЛЬЗЯ ПЕРЕНЕСТИ", now_ms);
                            }
                        }
                    }
                }
                return;
            }
        }
    }

    fn handle_mouse_up(&mut self, x: i32, y: i32, now_ms: u64, layout: &Layout) {
        self.ui.mouse = (x, y);
        if !self.ui.mouse_down {
            return;
        }
        self.ui.mouse_down = false;
        if self.game.held.is_none() {
            return;
        }
        let dx = x - self.ui.drag_start.0;
        let dy = y - self.ui.drag_start.1;
        if dx * dx + dy * dy < 36 {
            // Это был клик, а не перетаскивание.
            self.game.cancel_held();
            self.ui.auto_finish_at = None;
            self.clamp_selection();
            return;
        }
        if let Some(t) = layout.target_at(x, y) {
            match self.game.drop_on(t) {
                Ok(()) => {
                    self.ui.auto_finish_at = None;
                    match t {
                        Target::Foundation(i) => self.select_zone(Source::Foundation(i)),
                        Target::Tableau(col) => self.select_zone(Source::Tableau(col)),
                    }
                }
                Err(msg) => {
                    self.show_message(msg, now_ms);
                    self.game.cancel_held();
                    self.clamp_selection();
                }
            }
        } else {
            self.game.cancel_held();
            self.ui.auto_finish_at = None;
            self.clamp_selection();
        }
    }

    pub fn handle_event(&mut self, ev: InputEvent, now_ms: u64, layout: &Layout) {
        match ev {
            InputEvent::KeyDown(sym) => self.handle_key(sym, now_ms),
            InputEvent::MouseMove(x, y) => self.ui.mouse = (x, y),
            InputEvent::MouseDown(x, y) => self.handle_mouse_down(x, y, now_ms, layout),
            InputEvent::MouseUp(x, y) => self.handle_mouse_up(x, y, now_ms, layout),
        }
    }

    pub fn update(&mut self, now_ms: u64) {
        if let Some((_, until)) = &self.ui.message {
            if now_ms >= *until {
                self.ui.message = None;
            }
        }
        if self.game.board.won {
            self.ui.auto_finish_done = true;
            self.ui.auto_finish_at = None;
            return;
        }
        if !self.ui.auto_finish_done && self.game.is_auto_finish_ready() {
            match self.ui.auto_finish_at {
                None => self.ui.auto_finish_at = Some(now_ms + 600),
                Some(t) if now_ms >= t => {
                    self.ui.auto_finish_at = None;
                    self.ui.auto_finish_done = true;
                    if let Ok(n) = self.game.auto_finish() {
                        self.show_message(&format!("АВТОСБОР: {} КАРТ", n), now_ms);
                        self.clamp_selection();
                    }
                }
                _ => {}
            }
        } else {
            self.ui.auto_finish_at = None;
        }
    }

    pub fn draw<C: Canvas>(&self, canvas: &mut C, layout: &Layout, now_ms: u64) {
        render::draw_app(
            canvas,
            &self.game,
            &self.ui,
            layout,
            self.elapsed_secs(now_ms),
            now_ms,
        );
    }
}
