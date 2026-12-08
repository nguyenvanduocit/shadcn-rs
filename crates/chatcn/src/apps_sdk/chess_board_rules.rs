//! Orthodox chess position and move rules for the board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Side {
    White,
    Black,
}
impl Side {
    pub(super) fn other(self) -> Self {
        if self == Self::White { Self::Black } else { Self::White }
    }
    pub(super) fn label(self) -> &'static str {
        if self == Self::White { "White" } else { "Black" }
    }
    fn forward(self) -> i8 {
        if self == Self::White { 1 } else { -1 }
    }
    fn home(self) -> i8 {
        if self == Self::White { 0 } else { 7 }
    }
    fn castling(self) -> u8 {
        if self == Self::White { 1 } else { 4 }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Pawn,
    Knight,
    Bishop,
    Rook,
    Queen,
    King,
}
impl Kind {
    fn parse(c: char) -> Option<Self> {
        Some(match c.to_ascii_lowercase() {
            'p' => Self::Pawn,
            'n' => Self::Knight,
            'b' => Self::Bishop,
            'r' => Self::Rook,
            'q' => Self::Queen,
            'k' => Self::King,
            _ => return None,
        })
    }
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Pawn => "pawn",
            Self::Knight => "knight",
            Self::Bishop => "bishop",
            Self::Rook => "rook",
            Self::Queen => "queen",
            Self::King => "king",
        }
    }
    fn letter(self) -> char {
        match self {
            Self::Pawn => 'P',
            Self::Knight => 'N',
            Self::Bishop => 'B',
            Self::Rook => 'R',
            Self::Queen => 'Q',
            Self::King => 'K',
        }
    }
    fn promotion(c: char) -> Option<Self> {
        Self::parse(c).filter(|kind| matches!(kind, Self::Knight | Self::Bishop | Self::Rook | Self::Queen))
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Man {
    pub side: Side,
    pub kind: Kind,
}
impl Man {
    pub(super) fn glyph(self) -> &'static str {
        match (self.side, self.kind) {
            (Side::White, Kind::King) => "♔",
            (Side::White, Kind::Queen) => "♕",
            (Side::White, Kind::Rook) => "♖",
            (Side::White, Kind::Bishop) => "♗",
            (Side::White, Kind::Knight) => "♘",
            (Side::White, Kind::Pawn) => "♙",
            (Side::Black, Kind::King) => "♚",
            (Side::Black, Kind::Queen) => "♛",
            (Side::Black, Kind::Rook) => "♜",
            (Side::Black, Kind::Bishop) => "♝",
            (Side::Black, Kind::Knight) => "♞",
            (Side::Black, Kind::Pawn) => "♟",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Move {
    pub from: u8,
    pub to: u8,
    pub promote: Option<Kind>,
}
impl Move {
    pub(super) fn parse(input: &str) -> Option<Self> {
        let mut chars = input.chars();
        let from = parse_square(chars.next()?, chars.next()?)?;
        let to = parse_square(chars.next()?, chars.next()?)?;
        let promote = if let Some(kind) = chars.next() {
            Some(Kind::promotion(kind)?)
        } else {
            None
        };
        chars.next().is_none().then_some(Self { from, to, promote })
    }
    pub(super) fn uci(self) -> String {
        format!(
            "{}{}{}",
            name(self.from),
            name(self.to),
            self.promote
                .map_or_else(String::new, |kind| kind.letter().to_ascii_lowercase().to_string())
        )
    }
}
fn parse_square(file: char, rank: char) -> Option<u8> {
    let x = u8::try_from(u32::from(file).checked_sub(u32::from('a'))?).ok()?;
    let y = u8::try_from(rank.to_digit(10)?.checked_sub(1)?).ok()?;
    square(i8::try_from(x).ok()?, i8::try_from(y).ok()?)
}
pub(super) fn square(x: i8, y: i8) -> Option<u8> {
    if !(0..8).contains(&x) || !(0..8).contains(&y) {
        return None;
    }
    u8::try_from(y.saturating_mul(8).saturating_add(x)).ok()
}
pub(super) fn xy(index: u8) -> (i8, i8) {
    (
        i8::try_from(index % 8).unwrap_or(0),
        i8::try_from(index / 8).unwrap_or(0),
    )
}
pub(super) fn name(index: u8) -> String {
    format!(
        "{}{}",
        char::from(b'a'.saturating_add(index % 8)),
        index.div_euclid(8).saturating_add(1)
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Position {
    board: [Option<Man>; 64],
    pub turn: Side,
    rights: u8,
    ep: Option<u8>,
}
impl Position {
    pub(super) fn fen(fen: &str) -> Option<Self> {
        let mut tokens = fen.split_whitespace();
        let ranks = tokens.next()?;
        let turn = match tokens.next()? {
            "w" => Side::White,
            "b" => Side::Black,
            _ => return None,
        };
        let castling = tokens.next()?;
        let ep = tokens.next()?;
        let mut result = Self {
            board: [None; 64],
            turn,
            rights: 0,
            ep: None,
        };
        let mut count = 0_i8;
        for rank in ranks.split('/') {
            let y = 7_i8.checked_sub(count)?;
            if y < 0 {
                return None;
            }
            let mut x = 0_i8;
            for c in rank.chars() {
                if let Some(empty) = c.to_digit(10) {
                    if !(1..=8).contains(&empty) {
                        return None;
                    }
                    x = x.checked_add(i8::try_from(empty).ok()?)?;
                } else {
                    let man = Man {
                        side: if c.is_ascii_uppercase() {
                            Side::White
                        } else {
                            Side::Black
                        },
                        kind: Kind::parse(c)?,
                    };
                    result.put(square(x, y)?, Some(man));
                    x = x.saturating_add(1);
                }
            }
            if x != 8 {
                return None;
            }
            count = count.saturating_add(1);
        }
        if count != 8
            || [Side::White, Side::Black].iter().any(|side| {
                result
                    .board
                    .iter()
                    .filter(|m| {
                        **m == Some(Man {
                            side: *side,
                            kind: Kind::King,
                        })
                    })
                    .count()
                    != 1
            })
        {
            return None;
        }
        if castling != "-" {
            for c in castling.chars() {
                result.rights |= match c {
                    'K' => 1,
                    'Q' => 2,
                    'k' => 4,
                    'q' => 8,
                    _ => return None,
                };
            }
        }
        if ep != "-" {
            let mut chars = ep.chars();
            let at = parse_square(chars.next()?, chars.next()?)?;
            if chars.next().is_some() || xy(at).1 != if turn == Side::White { 5 } else { 2 } {
                return None;
            }
            result.ep = Some(at);
        }
        if result.check(turn.other()) {
            return None;
        }
        Some(result)
    }
    pub(super) fn at(&self, index: u8) -> Option<Man> {
        self.board.get(usize::from(index)).copied().flatten()
    }
    fn put(&mut self, index: u8, man: Option<Man>) {
        if let Some(cell) = self.board.get_mut(usize::from(index)) {
            *cell = man;
        }
    }
    fn line_clear(&self, a: u8, b: u8) -> bool {
        let (mut x, mut y) = xy(a);
        let (end_x, end_y) = xy(b);
        let (dx, dy) = (end_x.saturating_sub(x).signum(), end_y.saturating_sub(y).signum());
        if dx == 0 && dy == 0 {
            return false;
        }
        for _ in 0..8 {
            x = x.saturating_add(dx);
            y = y.saturating_add(dy);
            let Some(at) = square(x, y) else {
                return false;
            };
            if at == b {
                return true;
            }
            if self.at(at).is_some() {
                return false;
            }
        }
        false
    }
    fn geometry(&self, man: Man, from: u8, to: u8) -> bool {
        if from == to {
            return false;
        }
        let (x, y) = xy(from);
        let (tx, ty) = xy(to);
        let dx = tx.saturating_sub(x);
        let dy = ty.saturating_sub(y);
        let (ax, ay) = (dx.abs(), dy.abs());
        match man.kind {
            Kind::Pawn => ax == 1 && dy == man.side.forward(),
            Kind::Knight => matches!((ax, ay), (1, 2) | (2, 1)),
            Kind::King => ax <= 1 && ay <= 1,
            Kind::Bishop => ax == ay && self.line_clear(from, to),
            Kind::Rook => (ax == 0 || ay == 0) && self.line_clear(from, to),
            Kind::Queen => (ax == ay || ax == 0 || ay == 0) && self.line_clear(from, to),
        }
    }
    fn attacked(&self, to: u8, by: Side) -> bool {
        (0_u8..64).any(|from| {
            self.at(from)
                .is_some_and(|man| man.side == by && self.geometry(man, from, to))
        })
    }
    pub(super) fn check(&self, side: Side) -> bool {
        (0_u8..64)
            .find(|&index| self.at(index) == Some(Man { side, kind: Kind::King }))
            .is_none_or(|king| self.attacked(king, side.other()))
    }
    pub(super) fn legal(&self, m: Move) -> Option<Self> {
        let man = self.at(m.from)?;
        let side = man.side;
        let target = self.at(m.to);
        if side != self.turn || m.from == m.to || target.is_some_and(|man| man.kind == Kind::King || man.side == side) {
            return None;
        }
        let (x, y) = xy(m.from);
        let (tx, ty) = xy(m.to);
        let forward = side.forward();
        let mut next = self.clone();
        next.ep = None;
        if man.kind == Kind::Pawn {
            let final_rank = side.other().home();
            if (ty == final_rank) != m.promote.is_some() {
                return None;
            }
            if m.promote.is_some_and(|kind| matches!(kind, Kind::Pawn | Kind::King)) {
                return None;
            }
            let dy = ty.saturating_sub(y);
            if x == tx && target.is_none() && dy == forward {
                // Normal advance.
            } else if x == tx
                && target.is_none()
                && dy == forward.saturating_mul(2)
                && y == side.home().saturating_add(forward)
            {
                let pass = square(x, y.saturating_add(forward))?;
                if self.at(pass).is_some() {
                    return None;
                }
                next.ep = Some(pass);
            } else if self.geometry(man, m.from, m.to) {
                if target.is_none() {
                    if self.ep != Some(m.to) {
                        return None;
                    }
                    let captured = square(tx, y)?;
                    if self.at(captured)
                        != Some(Man {
                            side: side.other(),
                            kind: Kind::Pawn,
                        })
                    {
                        return None;
                    }
                    next.put(captured, None);
                }
            } else {
                return None;
            }
        } else if m.promote.is_some() {
            return None;
        } else if man.kind == Kind::King && x == 4 && y == side.home() && ty == y && matches!(tx, 2 | 6) {
            let short = tx == 6;
            let mask = if short { side.castling() } else { side.castling() << 1 };
            let rook = square(if short { 7 } else { 0 }, y)?;
            let between = square(if short { 5 } else { 3 }, y)?;
            if self.rights & mask == 0
                || self.at(rook) != Some(Man { side, kind: Kind::Rook })
                || !self.line_clear(m.from, rook)
                || self.check(side)
            {
                return None;
            }
            let mut intermediate = self.clone();
            intermediate.put(m.from, None);
            intermediate.put(between, Some(man));
            if intermediate.check(side) {
                return None;
            }
            next.put(rook, None);
            next.put(between, Some(Man { side, kind: Kind::Rook }));
        } else if !self.geometry(man, m.from, m.to) {
            return None;
        }
        if man.kind == Kind::King {
            next.rights &= !(side.castling() | (side.castling() << 1));
        }
        for (square, mask) in [(0, 2), (7, 1), (56, 8), (63, 4)] {
            if m.from == square || m.to == square {
                next.rights &= !mask;
            }
        }
        next.put(m.from, None);
        next.put(
            m.to,
            Some(Man {
                side,
                kind: m.promote.unwrap_or(man.kind),
            }),
        );
        if next.check(side) {
            return None;
        }
        next.turn = side.other();
        Some(next)
    }
    pub(super) fn has_moves(&self) -> bool {
        (0_u8..64).any(|from| {
            self.at(from).is_some_and(|man| {
                man.side == self.turn
                    && (0_u8..64).any(|to| {
                        let promote =
                            (man.kind == Kind::Pawn && xy(to).1 == man.side.other().home()).then_some(Kind::Queen);
                        self.legal(Move { from, to, promote }).is_some()
                    })
            })
        })
    }
    pub(super) fn san(&self, m: Move, next: &Self) -> String {
        let Some(man) = self.at(m.from) else {
            return m.uci();
        };
        let (file, rank) = xy(m.from);
        let (dest, _) = xy(m.to);
        let mut san = String::new();
        if man.kind == Kind::King && file.abs_diff(dest) == 2 {
            san.push_str(if dest == 6 { "O-O" } else { "O-O-O" });
        } else {
            let capture = self.at(m.to).is_some() || (man.kind == Kind::Pawn && file != dest);
            if man.kind != Kind::Pawn {
                san.push(man.kind.letter());
                let same: Vec<_> = (0_u8..64)
                    .filter(|&from| {
                        from != m.from && self.at(from) == Some(man) && self.legal(Move { from, ..m }).is_some()
                    })
                    .map(xy)
                    .collect();
                if !same.is_empty() {
                    if same.iter().all(|(x, _)| *x != file) {
                        san.push(char::from(b'a'.saturating_add(u8::try_from(file).unwrap_or(0))));
                    } else if same.iter().all(|(_, y)| *y != rank) {
                        san.push(char::from(b'1'.saturating_add(u8::try_from(rank).unwrap_or(0))));
                    } else {
                        san.push_str(&name(m.from));
                    }
                }
            } else if capture {
                san.push(char::from(b'a'.saturating_add(u8::try_from(file).unwrap_or(0))));
            }
            if capture {
                san.push('x');
            }
            san.push_str(&name(m.to));
            if let Some(promote) = m.promote {
                san.push('=');
                san.push(promote.letter());
            }
        }
        if next.check(next.turn) {
            san.push(if next.has_moves() { '+' } else { '#' });
        }
        san
    }
}
