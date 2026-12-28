// ==============================================================================
// kOS «Косынка» — правила пасьянса (без графики и без SDL)
// ==============================================================================
// Классическая Klondike: 52 карты, 7 столбцов, 4 дома по мастям, колода и
// сброс. Здесь только состояние и правила — всё это удобно проверять тестами.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Suit {
    Spades = 0,
    Hearts = 1,
    Diamonds = 2,
    Clubs = 3,
}

impl Suit {
    pub const ALL: [Suit; 4] = [Suit::Spades, Suit::Hearts, Suit::Diamonds, Suit::Clubs];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn is_red(self) -> bool {
        matches!(self, Suit::Hearts | Suit::Diamonds)
    }

    pub fn name_ru(self) -> &'static str {
        match self {
            Suit::Spades => "ПИКИ",
            Suit::Hearts => "ЧЕРВИ",
            Suit::Diamonds => "БУБНЫ",
            Suit::Clubs => "ТРЕФЫ",
        }
    }
}

const RANK_LABELS: [&str; 14] = [
    "", "A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Card {
    pub suit: Suit,
    pub rank: u8, // 1 = туз, 11 = валет, 12 = дама, 13 = король
    pub face_up: bool,
}

impl Card {
    pub fn new(suit: Suit, rank: u8, face_up: bool) -> Card {
        Card { suit, rank, face_up }
    }

    pub fn rank_label(&self) -> &'static str {
        RANK_LABELS[self.rank as usize]
    }
}

/// Откуда взяли карты (для отмены и возврата).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Stock,
    Waste,
    Foundation(usize),
    Tableau(usize),
}

/// Куда кладём карты.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Target {
    Foundation(usize),
    Tableau(usize),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Board {
    pub stock: Vec<Card>,
    pub waste: Vec<Card>,
    pub foundations: [Vec<Card>; 4],
    pub tableau: [Vec<Card>; 7],
    pub score: i32,
    pub moves: u32,
    pub won: bool,
}

impl Board {
    pub fn foundation_count(&self) -> usize {
        self.foundations.iter().map(|f| f.len()).sum()
    }

    pub fn is_won(&self) -> bool {
        self.foundation_count() == 52
    }

    /// Можно ли положить карту в её дом (по масти, от туза вверх).
    pub fn can_place_on_foundation(&self, card: Card) -> bool {
        let pile = &self.foundations[card.suit.index()];
        match pile.last() {
            None => card.rank == 1,
            Some(top) => top.rank + 1 == card.rank,
        }
    }

    /// Можно ли положить карту на столбец: на старшую по рангу и другого цвета,
    /// а на пустой столбец — только короля.
    pub fn can_place_on_tableau(&self, card: Card, col: usize) -> bool {
        match self.tableau[col].last() {
            None => card.rank == 13,
            Some(top) => {
                top.face_up
                    && top.rank == card.rank + 1
                    && top.suit.is_red() != card.suit.is_red()
            }
        }
    }

    /// Проверяет, что последовательность открытых карт убывает по рангу
    /// и чередует цвета (её можно переносить целиком).
    pub fn is_valid_sequence(cards: &[Card]) -> bool {
        if cards.is_empty() || !cards.iter().all(|c| c.face_up) {
            return false;
        }
        cards
            .windows(2)
            .all(|w| w[0].rank == w[1].rank + 1 && w[0].suit.is_red() != w[1].suit.is_red())
    }
}

/// Карты, которые игрок сейчас «держит» (перетаскивает или выбрал с клавиатуры).
pub struct Held {
    pub cards: Vec<Card>,
    pub origin: Source,
    pub origin_index: usize,
    pre_board: Board,
}

pub struct Game {
    pub board: Board,
    pub undo: Vec<Board>,
    pub held: Option<Held>,
    pub seed: u64,
}

const MAX_UNDO: usize = 300;

fn next_rand(state: &mut u64) -> u64 {
    let mut x = *state;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    *state = x;
    x.wrapping_mul(0x2545F4914F6CDD1D)
}

fn shuffle(deck: &mut [Card], state: &mut u64) {
    for i in (1..deck.len()).rev() {
        let j = (next_rand(state) % (i as u64 + 1)) as usize;
        deck.swap(i, j);
    }
}

impl Game {
    pub fn new(seed: u64) -> Game {
        let mut rng = if seed == 0 { 0x9E3779B97F4A7C15 } else { seed };
        let mut deck = Vec::with_capacity(52);
        for suit in Suit::ALL {
            for rank in 1..=13 {
                deck.push(Card::new(suit, rank, false));
            }
        }
        shuffle(&mut deck, &mut rng);

        let mut tableau: [Vec<Card>; 7] = Default::default();
        let mut idx = 0;
        for col in 0..7 {
            for row in 0..=col {
                let mut card = deck[idx];
                card.face_up = row == col;
                tableau[col].push(card);
                idx += 1;
            }
        }
        let mut stock = Vec::with_capacity(24);
        for k in idx..52 {
            let mut card = deck[k];
            card.face_up = false;
            stock.push(card);
        }

        Game {
            board: Board {
                stock,
                waste: Vec::new(),
                foundations: Default::default(),
                tableau,
                score: 0,
                moves: 0,
                won: false,
            },
            undo: Vec::new(),
            held: None,
            seed,
        }
    }

    pub fn new_game(&mut self, seed: u64) {
        *self = Game::new(seed);
    }

    fn push_undo(&mut self, snapshot: Board) {
        if self.undo.len() >= MAX_UNDO {
            self.undo.remove(0);
        }
        self.undo.push(snapshot);
    }

    /// Клик по колоде: открыть карту в сброс или перевернуть сброс обратно.
    pub fn draw_stock(&mut self) -> Result<(), &'static str> {
        if self.held.is_some() {
            return Err("СНАЧАЛА ПОЛОЖИТЕ КАРТЫ");
        }
        if !self.board.stock.is_empty() {
            let pre = self.board.clone();
            let mut card = self.board.stock.pop().unwrap();
            card.face_up = true;
            self.board.waste.push(card);
            self.board.moves += 1;
            self.push_undo(pre);
            return Ok(());
        }
        if !self.board.waste.is_empty() {
            let pre = self.board.clone();
            while let Some(mut card) = self.board.waste.pop() {
                card.face_up = false;
                self.board.stock.push(card);
            }
            self.board.score = (self.board.score - 20).max(0);
            self.board.moves += 1;
            self.push_undo(pre);
            return Ok(());
        }
        Err("КОЛОДА И СБРОС ПУСТЫ")
    }

    /// Взять карты из источника в руку. Для столбца можно указать индекс
    /// карты (по умолчанию — верхняя).
    pub fn pick_up(&mut self, source: Source, tableau_index: Option<usize>) -> Result<(), &'static str> {
        if self.held.is_some() {
            return Err("КАРТЫ УЖЕ В РУКЕ");
        }
        match source {
            Source::Stock => Err("КОЛОДА ОТКРЫВАЕТСЯ КЛИКОМ"),
            Source::Waste => {
                let card = *self.board.waste.last().ok_or("СБРОС ПУСТ")?;
                let pre = self.board.clone();
                self.board.waste.pop();
                self.held = Some(Held {
                    cards: vec![card],
                    origin: Source::Waste,
                    origin_index: 0,
                    pre_board: pre,
                });
                Ok(())
            }
            Source::Foundation(i) => {
                if i >= 4 {
                    return Err("НЕТ ТАКОГО ДОМА");
                }
                let card = *self.board.foundations[i].last().ok_or("ДОМ ПУСТ")?;
                let pre = self.board.clone();
                self.board.foundations[i].pop();
                self.held = Some(Held {
                    cards: vec![card],
                    origin: Source::Foundation(i),
                    origin_index: 0,
                    pre_board: pre,
                });
                Ok(())
            }
            Source::Tableau(col) => {
                if col >= 7 {
                    return Err("НЕТ ТАКОГО СТОЛБЦА");
                }
                let len = self.board.tableau[col].len();
                if len == 0 {
                    return Err("СТОЛБЕЦ ПУСТ");
                }
                let idx = tableau_index.unwrap_or(len - 1);
                if idx >= len {
                    return Err("НЕТ ТАКОЙ КАРТЫ");
                }
                if !self.board.tableau[col][idx].face_up {
                    return Err("КАРТА ЗАКРЫТА");
                }
                if !Board::is_valid_sequence(&self.board.tableau[col][idx..]) {
                    return Err("ЭТУ ПОСЛЕДОВАТЕЛЬНОСТЬ НЕЛЬЗЯ ПЕРЕНЕСТИ");
                }
                let pre = self.board.clone();
                let cards = self.board.tableau[col].split_off(idx);
                self.held = Some(Held {
                    cards,
                    origin: Source::Tableau(col),
                    origin_index: idx,
                    pre_board: pre,
                });
                Ok(())
            }
        }
    }

    /// Вернуть взятые карты на место (отмена незавершённого хода).
    pub fn cancel_held(&mut self) -> bool {
        if let Some(held) = self.held.take() {
            self.board = held.pre_board;
            true
        } else {
            false
        }
    }

    /// Положить взятые карты в дом или на столбец.
    pub fn drop_on(&mut self, target: Target) -> Result<(), &'static str> {
        let held = self.held.as_ref().ok_or("НЕЧЕГО КЛАСТЬ")?;
        let first = *held.cards.first().ok_or("НЕЧЕГО КЛАСТЬ")?;

        // Возврат на то же место — просто отменяем перенос.
        match (held.origin, target) {
            (Source::Tableau(a), Target::Tableau(b)) if a == b => {
                self.cancel_held();
                return Ok(());
            }
            (Source::Foundation(a), Target::Foundation(b)) if a == b => {
                self.cancel_held();
                return Ok(());
            }
            _ => {}
        }

        let (dest_foundation, dest_tableau) = match target {
            Target::Foundation(i) => {
                if i >= 4 {
                    return Err("НЕТ ТАКОГО ДОМА");
                }
                if held.cards.len() != 1 {
                    return Err("В ДОМ КЛАДУТ ТОЛЬКО ОДНУ КАРТУ");
                }
                if matches!(held.origin, Source::Foundation(_)) {
                    return Err("ИЗ ДОМА В ДОМ НЕЛЬЗЯ");
                }
                if !self.board.can_place_on_foundation(first) {
                    return Err("НЕ ТА КАРТА ДЛЯ ДОМА");
                }
                (Some(first.suit.index()), None)
            }
            Target::Tableau(col) => {
                if col >= 7 {
                    return Err("НЕТ ТАКОГО СТОЛБЦА");
                }
                if !self.board.can_place_on_tableau(first, col) {
                    return Err("СЮДА НЕЛЬЗЯ ПОЛОЖИТЬ");
                }
                (None, Some(col))
            }
        };

        let held = self.held.take().unwrap();
        let origin = held.origin;
        let origin_index = held.origin_index;
        let pre = held.pre_board;
        let cards = held.cards;

        let mut delta: i32 = 0;
        match origin {
            Source::Waste => {
                if dest_tableau.is_some() {
                    delta += 10;
                }
            }
            Source::Foundation(_) => {
                if dest_tableau.is_some() {
                    delta -= 15;
                }
            }
            Source::Tableau(_) => {}
            Source::Stock => {}
        }
        if dest_foundation.is_some() {
            delta += 10;
        }

        if let Some(fi) = dest_foundation {
            self.board.foundations[fi].push(first);
        } else if let Some(col) = dest_tableau {
            self.board.tableau[col].extend(cards.iter().copied());
        }

        // Если из столбца ушли карты и открылась закрытая — переворачиваем.
        if let Source::Tableau(col) = origin {
            if let Some(top) = self.board.tableau[col].last_mut() {
                if !top.face_up {
                    top.face_up = true;
                    delta += 5;
                }
            }
            let _ = origin_index;
        }

        self.board.score = (self.board.score + delta).max(0);
        self.board.moves += 1;
        if self.board.is_won() {
            self.board.won = true;
        }
        self.push_undo(pre);
        Ok(())
    }

    /// Отмена последнего хода. Если карты в руке — просто возвращаем их.
    pub fn undo(&mut self) -> Result<(), &'static str> {
        if self.cancel_held() {
            return Ok(());
        }
        let prev = self.undo.pop().ok_or("ОТМЕНЯТЬ НЕЧЕГО")?;
        self.board = prev;
        self.board.won = false;
        self.board.score = (self.board.score - 2).max(0);
        Ok(())
    }

    /// Есть ли сейчас карта, которую можно отправить в дом.
    pub fn can_auto_move(&self) -> bool {
        if self.held.is_some() {
            return false;
        }
        if let Some(card) = self.board.waste.last() {
            if self.board.can_place_on_foundation(*card) {
                return true;
            }
        }
        for col in 0..7 {
            if let Some(card) = self.board.tableau[col].last() {
                if card.face_up && self.board.can_place_on_foundation(*card) {
                    return true;
                }
            }
        }
        false
    }

    /// Собрать все безопасные карты в дома (кнопка «Авто» / клавиша A).
    pub fn auto_move_all(&mut self) -> Result<usize, &'static str> {
        if self.held.is_some() {
            return Err("СНАЧАЛА ПОЛОЖИТЕ КАРТЫ");
        }
        let pre = self.board.clone();
        let mut count = 0usize;
        loop {
            let mut moved = false;
            if let Some(card) = self.board.waste.last().copied() {
                if self.board.can_place_on_foundation(card) {
                    self.board.waste.pop();
                    self.board.foundations[card.suit.index()].push(card);
                    count += 1;
                    moved = true;
                }
            }
            if moved {
                continue;
            }
            for col in 0..7 {
                if let Some(card) = self.board.tableau[col].last().copied() {
                    if card.face_up && self.board.can_place_on_foundation(card) {
                        self.board.tableau[col].pop();
                        self.board.foundations[card.suit.index()].push(card);
                        if let Some(top) = self.board.tableau[col].last_mut() {
                            if !top.face_up {
                                top.face_up = true;
                                self.board.score += 5;
                            }
                        }
                        count += 1;
                        moved = true;
                        break;
                    }
                }
            }
            if !moved {
                break;
            }
        }
        if count == 0 {
            self.board = pre;
            return Err("ХОДОВ В ДОМ НЕТ");
        }
        self.board.score = (self.board.score + 10 * count as i32).max(0);
        self.board.moves += 1;
        if self.board.is_won() {
            self.board.won = true;
        }
        self.push_undo(pre);
        Ok(count)
    }

    /// Все ли карты открыты, а колода и сброс пусты — можно собирать пасьянс.
    pub fn is_auto_finish_ready(&self) -> bool {
        !self.board.won
            && self.held.is_none()
            && self.board.stock.is_empty()
            && self.board.waste.is_empty()
            && self.board.foundation_count() < 52
            && self
                .board
                .tableau
                .iter()
                .all(|col| col.iter().all(|c| c.face_up))
    }

    /// Автосбор: когда все карты открыты, раскладываем их по домам.
    pub fn auto_finish(&mut self) -> Result<usize, &'static str> {
        if self.held.is_some() {
            return Err("СНАЧАЛА ПОЛОЖИТЕ КАРТЫ");
        }
        if !self.is_auto_finish_ready() {
            return Err("АВТОСБОР НЕДОСТУПЕН");
        }
        let pre = self.board.clone();
        let mut count = 0usize;
        loop {
            let mut moved = false;
            for col in 0..7 {
                if let Some(card) = self.board.tableau[col].last().copied() {
                    if card.face_up && self.board.can_place_on_foundation(card) {
                        self.board.tableau[col].pop();
                        self.board.foundations[card.suit.index()].push(card);
                        count += 1;
                        moved = true;
                        break;
                    }
                }
            }
            if !moved {
                break;
            }
        }
        if count == 0 {
            self.board = pre;
            return Err("АВТОСБОР НЕДОСТУПЕН");
        }
        self.board.score = (self.board.score + 10 * count as i32).max(0);
        self.board.moves += 1;
        if self.board.is_won() {
            self.board.won = true;
        }
        self.push_undo(pre);
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(suit: Suit, rank: u8) -> Card {
        Card::new(suit, rank, true)
    }

    fn empty_board() -> Board {
        Board {
            stock: Vec::new(),
            waste: Vec::new(),
            foundations: Default::default(),
            tableau: Default::default(),
            score: 0,
            moves: 0,
            won: false,
        }
    }

    #[test]
    fn deck_has_52_unique_cards() {
        let g = Game::new(42);
        let mut all = Vec::new();
        all.extend_from_slice(&g.board.stock);
        for f in &g.board.foundations {
            all.extend_from_slice(f);
        }
        for col in &g.board.tableau {
            all.extend_from_slice(col);
        }
        assert_eq!(all.len(), 52);
        let mut keys: Vec<(u8, u8)> = all.iter().map(|c| (c.suit as u8, c.rank)).collect();
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), 52);
    }

    #[test]
    fn deal_layout_is_correct() {
        let g = Game::new(7);
        assert_eq!(g.board.stock.len(), 24);
        assert!(g.board.stock.iter().all(|c| !c.face_up));
        assert!(g.board.waste.is_empty());
        for col in 0..7 {
            assert_eq!(g.board.tableau[col].len(), col + 1);
            for (i, c) in g.board.tableau[col].iter().enumerate() {
                assert_eq!(c.face_up, i == col);
            }
        }
    }

    #[test]
    fn same_seed_same_deal() {
        let a = Game::new(12345);
        let b = Game::new(12345);
        assert_eq!(a.board, b.board);
        let c = Game::new(54321);
        assert_ne!(a.board, c.board);
    }

    #[test]
    fn draw_and_recycle_stock() {
        let mut g = Game::new(1);
        let first = *g.board.stock.last().unwrap();
        g.draw_stock().unwrap();
        assert_eq!(g.board.stock.len(), 23);
        assert_eq!(g.board.waste.len(), 1);
        assert!(g.board.waste[0].face_up);
        assert_eq!(g.board.waste[0].suit, first.suit);
        assert_eq!(g.board.waste[0].rank, first.rank);

        for _ in 0..23 {
            g.draw_stock().unwrap();
        }
        assert!(g.board.stock.is_empty());
        assert_eq!(g.board.waste.len(), 24);
        g.draw_stock().unwrap(); // перевернуть сброс
        assert_eq!(g.board.stock.len(), 24);
        assert!(g.board.waste.is_empty());
        assert!(g.board.stock.iter().all(|c| !c.face_up));
        // После переворота колода снова лежит в исходном порядке:
        // следующей откроется та же карта, что и в первый раз.
        let top_after = *g.board.stock.last().unwrap();
        assert_eq!(first.suit, top_after.suit);
        assert_eq!(first.rank, top_after.rank);
    }

    #[test]
    fn tableau_rules() {
        let mut b = empty_board();
        assert!(b.can_place_on_tableau(card(Suit::Spades, 13), 0));
        assert!(!b.can_place_on_tableau(card(Suit::Spades, 12), 0));
        b.tableau[0].push(card(Suit::Hearts, 8));
        assert!(b.can_place_on_tableau(card(Suit::Spades, 7), 0));
        assert!(!b.can_place_on_tableau(card(Suit::Diamonds, 7), 0));
        assert!(!b.can_place_on_tableau(card(Suit::Spades, 6), 0));
        assert!(!b.can_place_on_tableau(card(Suit::Spades, 9), 0));
    }

    #[test]
    fn foundation_rules() {
        let mut b = empty_board();
        assert!(b.can_place_on_foundation(card(Suit::Hearts, 1)));
        assert!(!b.can_place_on_foundation(card(Suit::Hearts, 2)));
        b.foundations[Suit::Hearts.index()].push(card(Suit::Hearts, 1));
        assert!(b.can_place_on_foundation(card(Suit::Hearts, 2)));
        assert!(!b.can_place_on_foundation(card(Suit::Hearts, 3)));
        assert!(!b.can_place_on_foundation(card(Suit::Spades, 2)));
    }

    #[test]
    fn sequence_validation() {
        let ok = [card(Suit::Hearts, 7), card(Suit::Spades, 6), card(Suit::Diamonds, 5)];
        assert!(Board::is_valid_sequence(&ok));
        let bad_color = [card(Suit::Hearts, 7), card(Suit::Diamonds, 6)];
        assert!(!Board::is_valid_sequence(&bad_color));
        let bad_rank = [card(Suit::Hearts, 7), card(Suit::Spades, 5)];
        assert!(!Board::is_valid_sequence(&bad_rank));
        let closed = [Card::new(Suit::Hearts, 7, false), card(Suit::Spades, 6)];
        assert!(!Board::is_valid_sequence(&closed));
    }

    #[test]
    fn move_sequence_and_flip() {
        let mut g = Game::new(1);
        g.board = empty_board();
        g.board.tableau[0] = vec![
            Card::new(Suit::Clubs, 9, false),
            card(Suit::Hearts, 7),
            card(Suit::Spades, 6),
        ];
        g.board.tableau[1] = vec![card(Suit::Clubs, 8)];
        g.pick_up(Source::Tableau(0), Some(1)).unwrap();
        assert_eq!(g.held.as_ref().unwrap().cards.len(), 2);
        g.drop_on(Target::Tableau(1)).unwrap();
        assert_eq!(g.board.tableau[1].len(), 3);
        assert_eq!(g.board.tableau[0].len(), 1);
        assert!(g.board.tableau[0][0].face_up);
        assert!(g.board.score >= 5);
        // отмена возвращает всё как было
        g.undo().unwrap();
        assert_eq!(g.board.tableau[0].len(), 3);
        assert!(!g.board.tableau[0][0].face_up);
        assert_eq!(g.board.tableau[1].len(), 1);
    }

    #[test]
    fn foundation_move_and_win() {
        let mut g = Game::new(1);
        g.board = empty_board();
        for suit in Suit::ALL {
            let max_rank = if suit == Suit::Spades { 12 } else { 13 };
            for rank in 1..=max_rank {
                g.board.foundations[suit.index()].push(card(suit, rank));
            }
        }
        g.board.tableau[0] = vec![card(Suit::Spades, 13)];
        assert_eq!(g.board.foundation_count(), 51);
        g.pick_up(Source::Tableau(0), None).unwrap();
        g.drop_on(Target::Foundation(Suit::Spades.index())).unwrap();
        assert!(g.board.won);
        assert_eq!(g.board.foundation_count(), 52);
    }

    #[test]
    fn win_requires_all_52() {
        let mut g = Game::new(1);
        g.board = empty_board();
        for suit in Suit::ALL {
            for rank in 1..=13 {
                g.board.foundations[suit.index()].push(card(suit, rank));
            }
        }
        assert!(g.board.is_won());
        g.board.foundations[0].pop();
        assert!(!g.board.is_won());
    }

    #[test]
    fn auto_move_and_auto_finish() {
        let mut g = Game::new(1);
        g.board = empty_board();
        g.board.waste.push(card(Suit::Hearts, 1));
        g.board.tableau[0] = vec![card(Suit::Spades, 1)];
        g.board.tableau[1] = vec![card(Suit::Diamonds, 1)];
        let n = g.auto_move_all().unwrap();
        assert_eq!(n, 3);
        assert_eq!(g.board.foundation_count(), 3);

        // Автосбор: все карты открыты, колода и сброс пусты.
        let mut g2 = Game::new(1);
        g2.board = empty_board();
        let mut ranks: Vec<(Suit, u8)> = Vec::new();
        for suit in Suit::ALL {
            for rank in 1..=13 {
                ranks.push((suit, rank));
            }
        }
        // Раскладываем по столбцам в порядке, при котором верхние карты
        // можно снимать в дома: сначала тузы, потом двойки и т.д.
        ranks.sort_by_key(|&(_, rank)| rank);
        for (i, &(suit, rank)) in ranks.iter().enumerate() {
            g2.board.tableau[i % 7].push(card(suit, rank));
        }
        // В каждом столбце верхняя карта должна быть минимальной по рангу.
        for col in 0..7 {
            g2.board.tableau[col].sort_by_key(|c| std::cmp::Reverse(c.rank));
        }
        assert!(g2.is_auto_finish_ready());
        let n = g2.auto_finish().unwrap();
        assert_eq!(n, 52);
        assert!(g2.board.won);
    }

    #[test]
    fn undo_restores_draw() {
        let mut g = Game::new(99);
        let before = g.board.clone();
        g.draw_stock().unwrap();
        assert_ne!(g.board, before);
        g.undo().unwrap();
        assert_eq!(g.board.stock.len(), before.stock.len());
        assert_eq!(g.board.waste.len(), before.waste.len());
        assert_eq!(g.board.tableau, before.tableau);
    }

    #[test]
    fn cancel_held_restores_board() {
        let mut g = Game::new(5);
        let before = g.board.clone();
        g.draw_stock().unwrap();
        let after_draw = g.board.clone();
        g.pick_up(Source::Waste, None).unwrap();
        assert!(g.held.is_some());
        g.cancel_held();
        assert!(g.held.is_none());
        assert_eq!(g.board, after_draw);
        assert_ne!(g.board, before);
    }
}
