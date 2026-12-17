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
use crate::focus::FocusHandle;
use crate::geometry::Bounds;
use crate::layer::{PointerButton, PointerKind};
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
    scrollback: (u32, u32),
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
            scrollback: (0, 0),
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

    /// How far back the rows shown are scrolled, and how many rows there
    /// are above the screen to scroll back to: `(offset, history)`. The
    /// grid shows it as a thumb on its right edge while `offset` is not 0
    /// and while it is scrolled ([`Grid::on_scroll`]).
    #[must_use]
    pub const fn scrollback(&self) -> (u32, u32) {
        self.scrollback
    }

    /// Set how far back the rows shown are scrolled (kept within
    /// `history`) and how many rows there are to scroll back to.
    pub fn set_scrollback(&mut self, offset: u32, history: u32) {
        self.scrollback = (offset.min(history), history);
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
    /// What pressed: a mouse, a pen, or a finger's tap (a finger's pan
    /// scrolls instead, [`Grid::on_scroll`]).
    pub pointer: PointerKind,
}

/// A scroll over a [`grid`]: the wheel or a trackpad, or a finger's pan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct GridScroll {
    /// Whole rows, positive towards the bottom (the pixels kept until they
    /// make a row).
    pub lines: i32,
    /// The cell under the pointer or the finger, clamped to the grid.
    pub point: GridPoint,
    /// The modifiers held (none for a finger).
    pub mods: Modifiers,
    /// What scrolled: [`PointerKind::Mouse`] for the wheel or a trackpad,
    /// [`PointerKind::Touch`] for a finger.
    pub pointer: PointerKind,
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
    focus: Option<FocusHandle>,
    on_size: Handler<(u16, u16)>,
    on_key: Option<KeyHandler>,
    on_text: Option<TextHandler>,
    on_mouse: Handler<GridMouse>,
    on_scroll: Handler<GridScroll>,
    secondary: crate::value::Value<bool>,
}

/// The width and height of one cell of a grid in `family` at `size`, in
/// logical pixels: what a box of a given size fits before it is laid out
/// (a terminal scaling another's size into its box).
#[must_use]
pub fn cell_size(family: FontFamily, size: f32) -> (f32, f32) {
    let cell = cell_metrics(family, size);
    (cell.width, cell.height)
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
        focus: None,
        on_size: None,
        on_key: None,
        on_text: None,
        on_mouse: None,
        on_scroll: None,
        secondary: crate::value::Value::Fixed(true),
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

    /// Focus it through `handle` ([`FocusHandle::focus`]) and ask it
    /// whether it has focus ([`FocusHandle::is_focused`]). Without focus
    /// its cursor is drawn as a [`CursorShape::HollowBlock`] that does not
    /// blink, whatever its shape.
    pub const fn focus(mut self, handle: FocusHandle) -> Self {
        self.focus = Some(handle);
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

    /// Called with what an input method commits while it has focus. What
    /// it composes meanwhile is drawn at the cursor, underlined, and its
    /// candidates are placed there.
    pub fn on_text(mut self, f: impl Fn(&str) + 'static) -> Self {
        self.on_text = Some(Rc::new(f));
        self
    }

    /// Called as the mouse presses, drags, releases and moves over it, and
    /// as a finger taps it.
    pub fn on_mouse(mut self, f: impl Fn(GridMouse) + 'static) -> Self {
        self.on_mouse = Some(Rc::new(f));
        self
    }

    /// Whether it takes a secondary click (a right click) and tells
    /// [`Self::on_mouse`] of it (`true` by default); a closure is read as it
    /// changes, like [`crate::Div::window_drag`]. Off, the click goes on to
    /// the node around it, such as a context menu's area, as the web's
    /// `contextmenu` does when nothing inside takes it.
    pub fn secondary_clicks<M>(mut self, on: impl crate::value::IntoValue<bool, M>) -> Self {
        self.secondary = on.into_value();
        self
    }

    /// Called as the wheel, a trackpad or a finger's pan scrolls it, with
    /// whole rows and where.
    pub fn on_scroll(mut self, f: impl Fn(GridScroll) + 'static) -> Self {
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
            focus,
            on_size,
            on_key,
            on_text,
            on_mouse,
            on_scroll,
            secondary,
        } = self;
        let cell = cell_metrics(family, size);
        let focus = focus.unwrap_or_default();
        let blink = blink_phase(model, focus);
        // What an input method composes, drawn at the cursor until it commits.
        let preedit: Signal<Option<Arc<str>>> = Signal::new(None);
        let font = row::Font { family, size, cell };
        let rows = crate::layout::column(move |l| {
            l.each(
                move || (0..model.with(GridModel::rows)).collect::<Vec<u16>>(),
                |y| *y,
                move |l, r| {
                    let y = r.key();
                    l.fixed(
                        cell.height,
                        drawing(move || {
                            let look = row::Look {
                                font,
                                selection,
                                blink_on: blink.get(),
                                focused: focus.is_focused(),
                                preedit: preedit.get(),
                            };
                            model.with(|m| row::RowPicture::of(m, y, &look))
                        })
                        .named("grid-row"),
                    );
                },
            );
        });
        // Whether it was scrolled in the last moment, which shows the thumb.
        let scrolling = Signal::new(false);
        let mut node = crate::element::div()
            .named(name)
            .track_focus(focus)
            .position(crate::style::Position::Relative)
            // The box it is given, whatever its rows: they follow from it (`on_size`), not the other way.
            .size(crate::style::pct(100.0))
            .overflow(crate::style::Overflow::Hidden)
            .cursor(crate::style::Cursor::Text)
            .child(rows)
            .child(thumb(model, scrolling))
            .ime_area(move |b| {
                let (at, span) = (model.with_untracked(|m| m.cursor.point), preedit_cols(preedit));
                Bounds {
                    x: f32::from(at.col).mul_add(cell.width, b.x),
                    y: f32::from(at.row).mul_add(cell.height, b.y),
                    width: f32::from(span.max(1)) * cell.width,
                    height: cell.height,
                }
            })
            .on_ime(move |e| match e {
                ImeEvent::Preedit(p) => preedit.set((!p.text.is_empty()).then(|| Arc::from(p.text.as_str()))),
                ImeEvent::Commit(s) => {
                    preedit.set(None);
                    if let Some(f) = &on_text {
                        f(s);
                    }
                }
            });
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
        let point = point_of(model, cell);
        // Show the thumb, and hide it a moment after the last scroll.
        let scrolled = {
            let tick = Rc::new(Cell::new(0_u64));
            move || {
                let n = tick.get().wrapping_add(1);
                tick.set(n);
                scrolling.set(true);
                let tick = Rc::clone(&tick);
                crate::clock::after(THUMB_SHOWN, move || {
                    if tick.get() == n {
                        scrolling.set(false);
                    }
                });
            }
        };
        let on_scroll: Handler<GridScroll> = on_scroll.map(|f| -> Rc<dyn Fn(GridScroll)> {
            Rc::new(move |s: GridScroll| {
                scrolled();
                f(s);
            })
        });
        if let Some(f) = on_scroll.clone() {
            let rest = Cell::new(0.0_f32);
            node = node.on_wheel(move |e| {
                if let Some(lines) = whole_rows(&rest, e.dy, cell.height) {
                    f(GridScroll {
                        lines,
                        point: point(e.x - e.bounds.x, e.y - e.bounds.y),
                        mods: e.modifiers,
                        pointer: PointerKind::Mouse,
                    });
                }
                true
            });
        }
        node = pointer(node, point, cell, on_mouse, on_scroll, secondary);
        node.into_element()
    }
}

/// How long the scroll thumb stays shown after the last scroll, as a
/// virtual list's overlay scrollbar.
const THUMB_SHOWN: Duration = Duration::from_millis(500);

/// The scroll thumb of `model`: a bar at the right edge as tall as the rows
/// shown are of all the rows, as far down as they are, shown while it is
/// scrolled back or `scrolling`.
fn thumb(model: Signal<GridModel>, scrolling: Signal<bool>) -> crate::Div {
    // Its top and height, percent of the grid's box.
    let place = move || {
        model.with(|m| {
            let (offset, history) = m.scrollback;
            let rows = crate::convert::u32_to_f32(u32::from(m.rows()));
            let all = rows + crate::convert::u32_to_f32(history);
            let above = crate::convert::u32_to_f32(history.saturating_sub(offset));
            (history > 0 && all > 0.0).then(|| (above / all * 100.0, rows / all * 100.0))
        })
    };
    let shown = move || model.with(|m| m.scrollback.0 > 0) || scrolling.get();
    crate::element::div()
        .named("grid-thumb")
        .position(crate::style::Position::Absolute)
        .right(2.0)
        .width(6.0)
        .radius(3.0)
        .background(Color::hex(0x80_80_80).opacity(0.6))
        .top(move || crate::style::pct(place().map_or(0.0, |(top, _)| top)))
        .height(move || crate::style::pct(place().map_or(0.0, |(_, h)| h)))
        .display(move || {
            if shown() && place().is_some() {
                crate::style::Display::Block
            } else {
                crate::style::Display::None
            }
        })
}

/// The cells the composition takes at the cursor, none without one.
fn preedit_cols(preedit: Signal<Option<Arc<str>>>) -> u16 {
    preedit.with_untracked(|p| p.as_deref().map_or(0, row::preedit_width))
}

/// Whole rows of `cell` that `rest` plus `px` make, the remainder kept in
/// `rest`; none while it makes none.
fn whole_rows(rest: &Cell<f32>, px: f32, cell: f32) -> Option<i32> {
    let px = rest.get() + px;
    let rows = (px / cell).trunc();
    rest.set(rows.mul_add(-cell, px));
    (rows != 0.0).then(|| crate::convert::f32_to_i32(rows))
}

/// How many cells of `cell` fit `len`, at least one.
fn fit(len: f32, cell: f32) -> u16 {
    u16::try_from(crate::convert::f32_to_u32((len / cell).floor()))
        .unwrap_or(u16::MAX)
        .max(1)
}

/// Whether a blinking cursor shows now: true while it does not blink or
/// the grid has no focus, flipped every [`BLINK`] while it does.
fn blink_phase(model: Signal<GridModel>, focus: FocusHandle) -> Signal<bool> {
    let shown = Signal::new(true);
    let blinking = Computed::new(move || model.with(|m| m.cursor.visible && m.cursor.blinking) && focus.is_focused());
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

/// The cell at `(x, y)` in a grid's box, clamped to the grid.
fn point_of(model: Signal<GridModel>, cell: CellMetrics) -> impl Fn(f32, f32) -> GridPoint + Copy {
    move |x: f32, y: f32| {
        let (cols, rows) = model.with_untracked(|m| (m.cols(), m.rows()));
        let at = |v: f32, size: f32, n: u16| {
            u16::try_from(crate::convert::f32_to_u32((v / size).floor().max(0.0)))
                .unwrap_or(u16::MAX)
                .min(n.saturating_sub(1))
        };
        GridPoint::new(at(x, cell.width, cols), at(y, cell.height, rows))
    }
}

/// The pointer handlers of `node`: the mouse and a pen to `mouse` in cells,
/// a finger's tap to `mouse` and its pan to `scroll`.
fn pointer(
    node: crate::Div,
    point: impl Fn(f32, f32) -> GridPoint + Copy + 'static,
    cell: CellMetrics,
    mouse: Handler<GridMouse>,
    scroll: Handler<GridScroll>,
    secondary: crate::value::Value<bool>,
) -> crate::Div {
    if mouse.is_none() && scroll.is_none() {
        return node;
    }
    // What is down: a contact's kind from the moment it touches until it
    // lifts (its tap's press and release run in between), else the mouse.
    let kind = Rc::new(Cell::new(PointerKind::Mouse));
    // The modifiers of the press a drag goes on from, while one is down.
    let held: Rc<Cell<Option<Modifiers>>> = Rc::default();
    // Where a finger's pan was, and the pixels it moved short of a row.
    let pan = Rc::new(Cell::new(0.0_f32));
    let rest = Rc::new(Cell::new(0.0_f32));
    let at = move |x: f32, y: f32, b: &Bounds| point(x - b.x, y - b.y);
    let send = {
        let mouse = mouse.clone();
        move |m: GridMouse| {
            if let Some(f) = &mouse {
                f(m);
            }
        }
    };
    let ev = move |kind_now: PointerKind, kind: MouseKind, button, mods, point| GridMouse {
        point,
        button,
        kind,
        mods,
        pointer: kind_now,
    };
    let primary = Some(PointerButton::Primary);
    let node = {
        let kind = Rc::clone(&kind);
        node.on_touch(move |e| match e.phase {
            crate::events::TouchPhase::Started => kind.set(e.kind),
            crate::events::TouchPhase::Moved => {}
            crate::events::TouchPhase::Ended | crate::events::TouchPhase::Cancelled => kind.set(PointerKind::Mouse),
        })
    };
    let (down, up, drag, moved, right) = (send.clone(), send.clone(), send.clone(), send.clone(), send);
    let (k1, k2, k3, k4) = (Rc::clone(&kind), Rc::clone(&kind), Rc::clone(&kind), Rc::clone(&kind));
    let node = node.on_secondary_click(move |e| {
        right(ev(
            k4.get(),
            MouseKind::Press,
            Some(PointerButton::Secondary),
            e.modifiers,
            at(e.x, e.y, &e.bounds),
        ));
    });
    let node = match secondary {
        crate::value::Value::Fixed(on) => node.passes_secondary(!on),
        crate::value::Value::Bound(on) => node.passes_secondary(move || !on()),
    };
    let (h1, h2, h3, h4) = (Rc::clone(&held), Rc::clone(&held), Rc::clone(&held), held);
    node.on_mouse_down(move |e| {
        h1.set(Some(e.modifiers));
        down(ev(
            k1.get(),
            MouseKind::Press,
            primary,
            e.modifiers,
            at(e.x, e.y, &e.bounds),
        ));
    })
    .on_click(move |e| {
        if let Some(mods) = h2.take() {
            up(ev(k2.get(), MouseKind::Release, primary, mods, at(e.x, e.y, &e.bounds)));
        }
    })
    .on_drag(move |e| {
        let here = at(e.x, e.y, &e.bounds);
        if e.kind == PointerKind::Touch {
            // A finger's pan scrolls, content following the finger.
            match e.phase {
                crate::events::DragPhase::Start => {
                    pan.set(e.y);
                    rest.set(0.0);
                }
                crate::events::DragPhase::Move => {
                    let dy = pan.replace(e.y) - e.y;
                    if let (Some(f), Some(lines)) = (&scroll, whole_rows(&rest, dy, cell.height)) {
                        f(GridScroll {
                            lines,
                            point: here,
                            mods: Modifiers::default(),
                            pointer: PointerKind::Touch,
                        });
                    }
                }
                crate::events::DragPhase::End | crate::events::DragPhase::Cancel => {}
            }
            return;
        }
        let Some(mods) = h3.get() else {
            return;
        };
        match e.phase {
            crate::events::DragPhase::Start => {}
            crate::events::DragPhase::Move => drag(ev(e.kind, MouseKind::Drag, primary, mods, here)),
            crate::events::DragPhase::End | crate::events::DragPhase::Cancel => {
                h3.set(None);
                drag(ev(e.kind, MouseKind::Release, primary, mods, here));
            }
        }
    })
    .on_pointer_move(move |e| {
        if h4.get().is_none() {
            moved(ev(
                k3.get(),
                MouseKind::Move,
                None,
                Modifiers::default(),
                at(e.x, e.y, &e.bounds),
            ));
        }
    })
}
