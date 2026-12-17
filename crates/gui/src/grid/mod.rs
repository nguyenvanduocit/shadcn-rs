//! A grid of cells drawn on the GPU (ADR-0057): every cell a glyph (one
//! character and the combining marks on it) in a monospace font, with its
//! colours and lines, a cursor and a selection, from a [`GridModel`] the
//! caller writes a row at a time. What fills the cells is the caller's
//! business (a terminal, a hex view, a game board); the grid only places
//! them.
//!
//! ```ignore
//! let model = Signal::new(GridModel::new(80, 24));
//! grid(model)
//!     .font_size(13.0)
//!     .on_size(move |cols, rows| model.update(|m| m.resize(cols, rows)))
//!     .on_key(|key| { /* send it */ true })
//! ```
//!
//! - Each row is a node of its own drawing one [`crate::chunk::Picture`],
//!   so a row whose cells did not change is not recorded again, and its
//!   instances stay on the GPU (ADR-0016's retained chunks).
//! - A row's cells of one weight and slant are shaped as one run, so
//!   fallback fonts (box drawing, symbols, emoji) and combining marks see
//!   their neighbours; each cluster is then drawn at its first cell's
//!   column, centred in the columns it owns: the model decides which
//!   column every cell is in, never the font's advance.
//! - Backgrounds are rectangles merged across cells of one colour, their
//!   edges on device pixels; lines (underline, strike) likewise.

mod boxes;
mod row;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use crate::color::Color;
use crate::element::{Element, IntoElement, drawing};
use crate::events::{ImeEvent, KeyEvent, Modifiers};
use crate::layer::PointerButton;
use crate::reactive::{Computed, Effect, Signal};
use crate::style::FontFamily;
use crate::styled::Styled;
use crate::text_engine::cells::{CellMetrics, cell_metrics};

/// How long a blinking cursor shows, and then hides.
pub const BLINK: Duration = Duration::from_millis(530);

/// What one cell shows: a character and the combining characters drawn on it
/// (an accent, a variation selector, the rest of a joined emoji).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellText {
    first: char,
    rest: Option<Box<str>>,
}

impl CellText {
    /// A space: nothing drawn but the cell's background.
    pub const BLANK: Self = Self { first: ' ', rest: None };

    /// `first` alone.
    #[must_use]
    pub const fn new(first: char) -> Self {
        Self { first, rest: None }
    }

    /// `first` with `rest` combined onto it.
    #[must_use]
    pub fn with_combining(first: char, rest: &str) -> Self {
        Self {
            first,
            rest: (!rest.is_empty()).then(|| rest.into()),
        }
    }

    /// Combine `c` onto the cell's character.
    pub fn push(&mut self, c: char) {
        let mut rest = self.rest.take().map(String::from).unwrap_or_default();
        rest.push(c);
        self.rest = Some(rest.into());
    }

    /// The cell's character.
    #[must_use]
    pub const fn first(&self) -> char {
        self.first
    }

    /// What is combined onto it.
    #[must_use]
    pub fn rest(&self) -> &str {
        self.rest.as_deref().unwrap_or("")
    }

    /// Whether it draws nothing: a space, or a control character.
    #[must_use]
    pub fn is_blank(&self) -> bool {
        self.rest.is_none() && (self.first == ' ' || self.first.is_control())
    }
}

impl Default for CellText {
    fn default() -> Self {
        Self::BLANK
    }
}

impl From<char> for CellText {
    fn from(c: char) -> Self {
        Self::new(c)
    }
}

/// How a cell's text is underlined.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Underline {
    /// No line.
    #[default]
    None,
    /// One straight line.
    Single,
    /// Two straight lines.
    Double,
    /// A wave.
    Curly,
    /// A row of dots.
    Dotted,
    /// A row of dashes.
    Dashed,
}

/// One cell of a [`GridModel`].
#[derive(Clone, Debug, PartialEq)]
pub struct GridCell {
    /// What it shows.
    pub text: CellText,
    /// The colour of its text and lines.
    pub fg: Color,
    /// The colour behind it; a transparent one draws nothing.
    pub bg: Color,
    /// In the font's bold face.
    pub bold: bool,
    /// In the font's italic face.
    pub italic: bool,
    /// The line under its text.
    pub underline: Underline,
    /// A line through its text.
    pub strike: bool,
    /// `fg` and `bg` swapped.
    pub inverse: bool,
    /// Its text takes this cell and the next: the next cell's text is not
    /// drawn (its background is).
    pub wide: bool,
}

impl Default for GridCell {
    fn default() -> Self {
        Self {
            text: CellText::BLANK,
            fg: Color::WHITE,
            bg: Color::TRANSPARENT,
            bold: false,
            italic: false,
            underline: Underline::None,
            strike: false,
            inverse: false,
            wide: false,
        }
    }
}

impl GridCell {
    /// The colours it is drawn in: `(text, background)`, `inverse` applied.
    #[must_use]
    pub fn colors(&self) -> (Color, Color) {
        if self.inverse {
            (self.bg, self.fg)
        } else {
            (self.fg, self.bg)
        }
    }
}

/// A cell's place: its column and its row, from the top left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GridPoint {
    /// From the top, first.
    pub row: u16,
    /// From the left.
    pub col: u16,
}

impl GridPoint {
    /// The cell at `col`, `row`.
    #[must_use]
    pub const fn new(col: u16, row: u16) -> Self {
        Self { row, col }
    }
}

/// How the cursor is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CursorShape {
    /// The whole cell, its text in the cell's background colour.
    #[default]
    Block,
    /// The cell's outline (a window without focus, as terminals show it).
    HollowBlock,
    /// A bar at the cell's left edge.
    Bar,
    /// A line at the cell's bottom.
    Underline,
}

/// The cursor of a [`GridModel`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cursor {
    /// The cell it is on.
    pub point: GridPoint,
    /// How it is drawn.
    pub shape: CursorShape,
    /// Its colour.
    pub color: Color,
    /// Whether it is drawn at all.
    pub visible: bool,
    /// Whether it blinks, [`BLINK`] on and [`BLINK`] off.
    pub blinking: bool,
}

impl Default for Cursor {
    fn default() -> Self {
        Self {
            point: GridPoint::default(),
            shape: CursorShape::Block,
            color: Color::WHITE,
            visible: true,
            blinking: false,
        }
    }
}

/// What a [`grid`] shows: `cols` × `rows` cells, a cursor and a selection.
/// Rows are kept apart, so writing one row ([`Self::set_row`]) leaves every
/// other row's cells shared, and only the rows whose cells changed are
/// drawn again.
#[derive(Clone, Debug, PartialEq)]
pub struct GridModel {
    cols: u16,
    lines: Vec<Arc<[GridCell]>>,
    cursor: Cursor,
    selection: Option<(GridPoint, GridPoint)>,
}

impl GridModel {
    /// `cols` × `rows` blank cells.
    #[must_use]
    pub fn new(cols: u16, rows: u16) -> Self {
        let blank: Arc<[GridCell]> = blank_row(cols);
        Self {
            cols,
            lines: (0..rows).map(|_| Arc::clone(&blank)).collect(),
            cursor: Cursor::default(),
            selection: None,
        }
    }

    /// How many cells a row has.
    #[must_use]
    pub const fn cols(&self) -> u16 {
        self.cols
    }

    /// How many rows it has.
    #[must_use]
    pub fn rows(&self) -> u16 {
        u16::try_from(self.lines.len()).unwrap_or(u16::MAX)
    }

    /// Row `y`'s cells.
    #[must_use]
    pub fn row(&self, y: u16) -> Option<&[GridCell]> {
        self.lines.get(usize::from(y)).map(AsRef::as_ref)
    }

    /// Set row `y` to `cells`, cut or filled with blank cells to
    /// [`Self::cols`]; returns whether it changed. A row set to the cells it
    /// holds is not drawn again.
    pub fn set_row(&mut self, y: u16, cells: &[GridCell]) -> bool {
        let cols = usize::from(self.cols);
        let Some(line) = self.lines.get_mut(usize::from(y)) else {
            return false;
        };
        let given = cells.get(..cols).unwrap_or(cells);
        let same = line.get(..given.len()) == Some(given)
            && line
                .get(given.len()..)
                .is_none_or(|r| r.iter().all(|c| *c == GridCell::default()));
        if same {
            return false;
        }
        let mut row = given.to_vec();
        row.resize(cols, GridCell::default());
        *line = row.into();
        true
    }

    /// Make it `cols` × `rows`: rows and cells past the new size are cut,
    /// new ones blank; the cursor and selection are kept within it.
    pub fn resize(&mut self, cols: u16, rows: u16) {
        if cols != self.cols {
            let n = usize::from(cols);
            for line in &mut self.lines {
                let mut row = line.to_vec();
                row.resize(n, GridCell::default());
                *line = row.into();
            }
            self.cols = cols;
        }
        let blank = blank_row(cols);
        self.lines.resize_with(usize::from(rows), || Arc::clone(&blank));
        let clamp = |p: GridPoint| GridPoint {
            col: p.col.min(cols.saturating_sub(1)),
            row: p.row.min(rows.saturating_sub(1)),
        };
        self.cursor.point = clamp(self.cursor.point);
        self.selection = self.selection.map(|(a, b)| (clamp(a), clamp(b)));
    }

    /// The cursor.
    #[must_use]
    pub const fn cursor(&self) -> Cursor {
        self.cursor
    }

    /// Set the cursor.
    pub fn set_cursor(&mut self, cursor: Cursor) {
        self.cursor = cursor;
    }

    /// The selection: the cells from the first point to the second, in
    /// reading order (either may come first), both included.
    #[must_use]
    pub const fn selection(&self) -> Option<(GridPoint, GridPoint)> {
        self.selection
    }

    /// Set the selection.
    pub fn set_selection(&mut self, selection: Option<(GridPoint, GridPoint)>) {
        self.selection = selection;
    }

    /// The columns of row `y` the selection covers, `start..end`.
    fn selected_in(&self, y: u16) -> Option<(u16, u16)> {
        let (a, b) = self.selection?;
        let (from, to) = if a <= b { (a, b) } else { (b, a) };
        if y < from.row || y > to.row {
            return None;
        }
        let start = if y == from.row { from.col } else { 0 };
        let end = if y == to.row {
            to.col.saturating_add(1)
        } else {
            self.cols
        };
        (start < end).then_some((start, end.min(self.cols)))
    }
}

fn blank_row(cols: u16) -> Arc<[GridCell]> {
    vec![GridCell::default(); usize::from(cols)].into()
}

/// What the mouse did over a [`grid`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseKind {
    /// A button went down.
    Press,
    /// The button went up.
    Release,
    /// It moved with a button down.
    Drag,
    /// It moved with no button down.
    Move,
}

/// The mouse over a [`grid`], in cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct GridMouse {
    /// The cell under the pointer, clamped to the grid.
    pub point: GridPoint,
    /// The button pressed or held; none for a [`MouseKind::Move`].
    pub button: Option<PointerButton>,
    /// What happened.
    pub kind: MouseKind,
    /// The modifiers held as the button went down (none for a move).
    pub mods: Modifiers,
}

type Handler<T> = Option<Rc<dyn Fn(T)>>;
type KeyHandler = Rc<dyn Fn(&KeyEvent) -> bool>;
type TextHandler = Rc<dyn Fn(&str)>;

/// A grid of cells showing a [`GridModel`] (see [`grid`]).
#[must_use]
pub struct Grid {
    model: Signal<GridModel>,
    family: FontFamily,
    size: f32,
    selection: Color,
    name: &'static str,
    on_size: Handler<(u16, u16)>,
    on_key: Option<KeyHandler>,
    on_text: Option<TextHandler>,
    on_mouse: Handler<GridMouse>,
    on_scroll: Handler<i32>,
}

/// A grid showing `model`: as many rows as it has, each a row of cells,
/// from the top left of the box it is given. It takes focus (Tab, a
/// press); give it its size from its parent (a `fill` slot).
pub fn grid(model: Signal<GridModel>) -> Grid {
    Grid {
        model,
        family: FontFamily::GEIST_MONO,
        size: 13.0,
        selection: Color::hex(0x3b_82_f6).opacity(0.4),
        name: "grid",
        on_size: None,
        on_key: None,
        on_text: None,
        on_mouse: None,
        on_scroll: None,
    }
}

impl Grid {
    /// The font: a monospace family, whose fallbacks give what it lacks
    /// (box drawing, symbols, emoji). Geist Mono by default.
    pub const fn font_family(mut self, family: FontFamily) -> Self {
        self.family = family;
        self
    }

    /// The font size in logical pixels (13 by default); a cell is the
    /// font's `0` wide and its ascent plus descent high.
    pub const fn font_size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    /// The colour laid over selected cells.
    pub const fn selection_color(mut self, color: Color) -> Self {
        self.selection = color;
        self
    }

    /// The node's name, for devtools ("grid" by default).
    pub const fn named(mut self, name: &'static str) -> Self {
        self.name = name;
        self
    }

    /// Called with how many columns and rows of cells fit its box, after
    /// layout, and again whenever that changes.
    pub fn on_size(mut self, f: impl Fn(u16, u16) + 'static) -> Self {
        self.on_size = Some(Rc::new(move |(c, r)| f(c, r)));
        self
    }

    /// Called with each key pressed while it has focus; return `true` when
    /// handled.
    pub fn on_key(mut self, f: impl Fn(&KeyEvent) -> bool + 'static) -> Self {
        self.on_key = Some(Rc::new(f));
        self
    }

    /// Called with what an input method commits while it has focus.
    pub fn on_text(mut self, f: impl Fn(&str) + 'static) -> Self {
        self.on_text = Some(Rc::new(f));
        self
    }

    /// Called as the mouse presses, drags, releases and moves over it.
    pub fn on_mouse(mut self, f: impl Fn(GridMouse) + 'static) -> Self {
        self.on_mouse = Some(Rc::new(f));
        self
    }

    /// Called with whole rows the wheel scrolled, positive towards the
    /// bottom (the wheel's pixels kept until they make a row).
    pub fn on_scroll(mut self, f: impl Fn(i32) + 'static) -> Self {
        self.on_scroll = Some(Rc::new(f));
        self
    }
}

impl IntoElement for Grid {
    fn into_element(self) -> Element {
        let Self {
            model,
            family,
            size,
            selection,
            name,
            on_size,
            on_key,
            on_text,
            on_mouse,
            on_scroll,
        } = self;
        let cell = cell_metrics(family, size);
        let blink = blink_phase(model);
        let font = row::Font { family, size, cell };
        let mut node = crate::layout::column(move |l| {
            l.each(
                move || (0..model.with(GridModel::rows)).collect::<Vec<u16>>(),
                |y| *y,
                move |l, r| {
                    let y = r.key();
                    l.fixed(
                        cell.height,
                        drawing(move || {
                            let shown = blink.get();
                            model.with(|m| row::RowPicture::of(m, y, font, selection, shown))
                        })
                        .named("grid-row"),
                    );
                },
            );
        })
        .named(name)
        .focusable()
        .overflow(crate::style::Overflow::Hidden)
        .cursor(crate::style::Cursor::Text);
        if let Some(f) = on_size {
            let last = Cell::new((0_u16, 0_u16));
            node = node.on_measured(move |p| {
                let fit = (fit(p.bounds.width, cell.width), fit(p.bounds.height, cell.height));
                if last.replace(fit) != fit {
                    f(fit);
                }
            });
        }
        if let Some(f) = on_key {
            node = node.on_key_down(move |e| f(e));
        }
        if let Some(f) = on_text {
            node = node.on_ime(move |e| {
                if let ImeEvent::Commit(s) = e {
                    f(s);
                }
            });
        }
        if let Some(f) = on_mouse {
            node = mouse(node, model, cell, &f);
        }
        if let Some(f) = on_scroll {
            let rest = Cell::new(0.0_f32);
            node = node.on_wheel(move |e| {
                let px = rest.get() + e.dy;
                let rows = (px / cell.height).trunc();
                rest.set(rows.mul_add(-cell.height, px));
                if rows != 0.0 {
                    f(crate::convert::f32_to_i32(rows));
                }
                true
            });
        }
        node.into_element()
    }
}

/// How many cells of `cell` fit `len`, at least one.
fn fit(len: f32, cell: f32) -> u16 {
    u16::try_from(crate::convert::f32_to_u32((len / cell).floor()))
        .unwrap_or(u16::MAX)
        .max(1)
}

/// Whether a blinking cursor shows now: true while it does not blink,
/// flipped every [`BLINK`] while it does.
fn blink_phase(model: Signal<GridModel>) -> Signal<bool> {
    let shown = Signal::new(true);
    let blinking = Computed::new(move || model.with(|m| m.cursor.visible && m.cursor.blinking));
    // Runs again on each flip (it reads `shown`), and when the cursor starts
    // or stops blinking; its timer is cancelled as it runs again.
    let _blink = Effect::new(move || {
        let on = shown.get();
        if blinking.get() {
            crate::clock::after(BLINK, move || shown.set(!on));
        } else if !on {
            shown.set(true);
        }
    });
    shown
}

/// The mouse handlers of `node`, telling `f` in cells.
fn mouse(node: crate::Div, model: Signal<GridModel>, cell: CellMetrics, f: &Rc<dyn Fn(GridMouse)>) -> crate::Div {
    let point = move |x: f32, y: f32| {
        let (cols, rows) = model.with_untracked(|m| (m.cols(), m.rows()));
        let at = |v: f32, size: f32, n: u16| {
            u16::try_from(crate::convert::f32_to_u32((v / size).floor().max(0.0)))
                .unwrap_or(u16::MAX)
                .min(n.saturating_sub(1))
        };
        GridPoint::new(at(x, cell.width, cols), at(y, cell.height, rows))
    };
    // The modifiers of the press a drag goes on from, while one is down.
    let held: Rc<Cell<Option<Modifiers>>> = Rc::default();
    let send = move |kind, button, mods, (x, y): (f32, f32)| GridMouse {
        point: point(x, y),
        button,
        kind,
        mods,
    };
    let (down, up, drag, moved, right) = (
        (Rc::clone(f), Rc::clone(&held)),
        (Rc::clone(f), Rc::clone(&held)),
        (Rc::clone(f), Rc::clone(&held)),
        (Rc::clone(f), Rc::clone(&held)),
        Rc::clone(f),
    );
    node.on_mouse_down(move |e| {
        down.1.set(Some(e.modifiers));
        let at = (e.x - e.bounds.x, e.y - e.bounds.y);
        (down.0)(send(MouseKind::Press, Some(PointerButton::Primary), e.modifiers, at));
    })
    .on_click(move |e| {
        if let Some(mods) = up.1.take() {
            let at = (e.x - e.bounds.x, e.y - e.bounds.y);
            (up.0)(send(MouseKind::Release, Some(PointerButton::Primary), mods, at));
        }
    })
    .on_drag(move |e| {
        let at = (e.x - e.bounds.x, e.y - e.bounds.y);
        let Some(mods) = drag.1.get() else {
            return;
        };
        match e.phase {
            crate::events::DragPhase::Start => {}
            crate::events::DragPhase::Move => {
                (drag.0)(send(MouseKind::Drag, Some(PointerButton::Primary), mods, at));
            }
            crate::events::DragPhase::End | crate::events::DragPhase::Cancel => {
                drag.1.set(None);
                (drag.0)(send(MouseKind::Release, Some(PointerButton::Primary), mods, at));
            }
        }
    })
    .on_pointer_move(move |e| {
        if moved.1.get().is_none() {
            let at = (e.x - e.bounds.x, e.y - e.bounds.y);
            (moved.0)(send(MouseKind::Move, None, Modifiers::default(), at));
        }
    })
    .on_secondary_click(move |e| {
        let at = (e.x - e.bounds.x, e.y - e.bounds.y);
        right(send(MouseKind::Press, Some(PointerButton::Secondary), e.modifiers, at));
    })
}
