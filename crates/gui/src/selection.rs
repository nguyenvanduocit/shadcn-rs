//! Text that is no input, selected in an area (ADR-0059).
//!
//! Every text under a node with [`crate::Div::selection_area`] joins that
//! area's one selection, the nearest area's when they nest. The gestures are
//! in `interact.rs`; this holds what is selected, and what a text asks of it
//! where it is placed ([`TextPart`]).
//!
//! A selection is kept as the part of each text it covers, in the order of
//! the tree, with the text it was made in: a part whose text is another now
//! no longer stands for what was selected ([`SelectionArea::keep`]).

use std::rc::Rc;
use std::sync::Arc;

use crate::Color;
use crate::element::ElementKey;
use crate::geometry::NodeId;
use crate::hash::Map;
use crate::reactive::{Computed, Signal};
use crate::text::band::Band;

/// One selection over the texts of a subtree ([`crate::Div::selection_area`]).
/// A `Copy` handle, owned by the scope it is made in.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SelectionArea {
    held: Signal<Held>,
    actions: Signal<Option<Actions>>,
    color: Signal<Option<Color>>,
}

/// The commands an app has for what is selected ([`SelectionArea::actions`]).
#[derive(Clone)]
struct Actions(Rc<MakeActions>);

/// Reads what is selected, and what else the app has, into its commands.
type MakeActions = dyn Fn(&Selected) -> Vec<TextAction>;

impl PartialEq for Actions {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// A command of an app's own for what is selected in an area, on the bar of a
/// touch after Copy and Select all, and alone on the bar of a mouse
/// ([`SelectionArea::actions`]).
#[derive(Clone)]
pub struct TextAction {
    label: Rc<str>,
    run: Rc<dyn Fn()>,
}

impl TextAction {
    /// A command shown as `label`, which tells it from the others.
    #[must_use]
    pub fn new(label: impl Into<Rc<str>>, run: impl Fn() + 'static) -> Self {
        Self {
            label: label.into(),
            run: Rc::new(run),
        }
    }

    /// What it is shown as.
    #[must_use]
    pub fn label(&self) -> &Rc<str> {
        &self.label
    }

    pub(crate) fn run(&self) {
        let _ran = crate::engine::call_out(crate::engine::Site::Callback, || (self.run)());
    }
}

impl std::fmt::Debug for TextAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TextAction")
            .field("label", &self.label)
            .finish_non_exhaustive()
    }
}

/// What an area has selected.
#[derive(Clone, Default, PartialEq)]
struct Held {
    parts: Rc<[Piece]>,
    /// What is painted as selected of each text: each asks for its own.
    bands: Rc<Map<NodeId, Band>>,
    /// They are one group, all of it.
    whole_group: bool,
    /// The press that selects has ended.
    settled: bool,
    /// New for each selection made.
    revision: u64,
    /// Select all was asked for, and no layout has done it yet.
    all_asked: bool,
    /// A finger selects: its ends have handles.
    handles: bool,
}

/// What a text shows of its area's selection.
#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct Shows {
    pub(crate) band: Option<Band>,
    /// The bytes of the selection's ends that lie in it, where they have
    /// handles.
    pub(crate) first: Option<usize>,
    pub(crate) last: Option<usize>,
}

impl Held {
    fn shows(&self, id: NodeId) -> Option<Shows> {
        let mut shows = Shows {
            band: self.bands.get(&id).copied(),
            ..Shows::default()
        };
        if self.handles && !self.is_empty() {
            shows.first = self.parts.first().filter(|p| p.id == id).map(|p| p.from);
            shows.last = self.parts.last().filter(|p| p.id == id).map(|p| p.to);
        }
        (shows != Shows::default()).then_some(shows)
    }

    fn is_empty(&self) -> bool {
        self.parts.iter().all(|p| p.from == p.to)
    }

    /// The text Copy writes: a group selected whole gives what it says it
    /// copies.
    fn copied(&self) -> String {
        let group = self.parts.first().and_then(|p| p.group.as_ref());
        match group.and_then(|g| g.copies.as_ref()) {
            Some(typed) if self.whole_group => typed.to_string(),
            _ => joined(&self.parts),
        }
    }
}

/// The part of one text that is selected.
#[derive(Clone, PartialEq)]
pub(crate) struct Piece {
    pub(crate) id: NodeId,
    pub(crate) group: Option<SelectionGroup>,
    /// The node it is a line of ([`crate::Div::selection_lines`]).
    pub(crate) lines: Option<NodeId>,
    /// The cells it is in, the outermost first.
    pub(crate) cells: Rc<[Cell]>,
    /// The text it is of, inline objects included.
    pub(crate) content: Arc<str>,
    /// Bytes of `content`.
    pub(crate) from: usize,
    pub(crate) to: usize,
}

/// A cell a text is in.
#[derive(Clone, PartialEq)]
pub(crate) struct Cell {
    pub(crate) row: InRow,
    /// The columns of its row before it.
    pub(crate) column: usize,
    /// The columns its row has.
    pub(crate) columns: usize,
}

impl Piece {
    /// The row it is in and what that is a line of, `depth` rows down from
    /// the outermost; past its last row, what it is a line of itself.
    fn place(&self, depth: usize) -> (Option<NodeId>, Option<NodeId>) {
        self.cells
            .get(depth)
            .map_or((None, self.lines), |cell| (Some(cell.row.id), cell.row.lines))
    }

    fn column(&self, depth: usize) -> usize {
        self.cells.get(depth).map_or(0, |cell| cell.column)
    }

    fn text(&self) -> std::borrow::Cow<'_, str> {
        crate::text::readable(self.content.get(self.from..self.to).unwrap_or_default())
    }

    pub(crate) fn is_whole(&self) -> bool {
        self.from == 0 && self.to == self.content.len()
    }
}

/// Texts that are selected as one by Select all: a message of a chat
/// ([`crate::Div::selection_group`]).
#[derive(Clone, Debug, PartialEq)]
pub struct SelectionGroup {
    key: ElementKey,
    copies: Option<Rc<str>>,
}

impl SelectionGroup {
    /// The group an app knows as `key`.
    #[must_use]
    pub fn new(key: impl Into<ElementKey>) -> Self {
        Self {
            key: key.into(),
            copies: None,
        }
    }

    /// Copy `text` for the whole group in place of what it shows: a message
    /// as it was typed.
    #[must_use]
    pub fn copies(mut self, text: impl Into<Rc<str>>) -> Self {
        self.copies = Some(text.into());
        self
    }
}

/// What is selected in an area ([`SelectionArea::selected`]).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Selected {
    /// The text, separate paragraphs a blank line apart, the lines of one
    /// text ([`crate::Div::selection_lines`]) a line apart, the cells of a
    /// row ([`crate::Div::selection_cells`]) a tab apart.
    pub text: String,
    /// What Copy writes: `text`, or what a group selected whole says it
    /// copies ([`SelectionGroup::copies`]).
    pub copies: String,
    /// The keys of the groups it touches, in reading order.
    pub groups: Vec<ElementKey>,
    /// Whether the press that selects has ended.
    pub settled: bool,
}

impl std::fmt::Debug for SelectionArea {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SelectionArea").finish_non_exhaustive()
    }
}

impl Default for SelectionArea {
    #[track_caller]
    fn default() -> Self {
        Self::new()
    }
}

impl SelectionArea {
    /// An area with nothing selected.
    #[must_use]
    #[track_caller]
    pub fn new() -> Self {
        Self {
            held: Signal::new(Held::default()),
            actions: Signal::new(None),
            color: Signal::new(None),
        }
    }

    /// Paint `color` behind what is selected.
    pub fn color(&self, color: Color) {
        self.color.set(Some(color));
    }

    /// Offer commands of the app's own for what is selected, on the bar of a
    /// touch and on one that opens as the mouse has selected: `made` gives them, and is asked again for each selection and as
    /// what it reads changes. It only reads; a command writes as it is run.
    pub fn actions(&self, made: impl Fn(&Selected) -> Vec<TextAction> + 'static) {
        self.actions.set(Some(Actions(Rc::new(made))));
    }

    /// Whether the app has commands of its own for what is selected.
    pub(crate) fn has_actions(&self) -> bool {
        self.actions.with_untracked(Option::is_some)
    }

    /// The commands offered for what is selected now (tracked).
    pub(crate) fn actions_now(&self) -> Vec<TextAction> {
        if !self.is_alive() {
            return Vec::new();
        }
        match (self.actions.get(), self.selected()) {
            (Some(made), Some(selected)) => (made.0)(&selected),
            _ => Vec::new(),
        }
    }

    /// What is selected (tracked); `None` for nothing.
    #[must_use]
    pub fn selected(&self) -> Option<Selected> {
        self.held.with(|held| {
            let text = joined(&held.parts);
            if text.is_empty() {
                return None;
            }
            let mut groups: Vec<ElementKey> = Vec::new();
            for group in held.parts.iter().filter_map(|p| p.group.as_ref()) {
                if groups.last() != Some(&group.key) {
                    groups.push(group.key);
                }
            }
            Some(Selected {
                copies: held.copied(),
                text,
                groups,
                settled: held.settled,
            })
        })
    }

    /// Select nothing.
    pub fn clear(&self) {
        self.select(Vec::new(), |_, _| 0.0, false, true);
    }

    /// Put what is selected on the clipboard, as ⌘C does.
    pub fn copy(&self) {
        let text = self.held.with_untracked(Held::copied);
        if !text.is_empty() {
            crate::clipboard::answered(text, (), |_, ()| {});
        }
    }

    pub(crate) fn is_alive(&self) -> bool {
        self.held.is_alive()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.held.with_untracked(Held::is_empty)
    }

    /// Whether what is selected has handles at its ends.
    pub(crate) fn has_handles(&self) -> bool {
        self.held.with_untracked(|held| held.handles && !held.is_empty())
    }

    /// Give what is selected here handles (`true`: a finger selects), or none.
    pub(crate) fn give_handles(&self, handles: bool) {
        if self.held.with_untracked(|held| held.handles != handles) {
            self.held.update(|held| held.handles = handles);
        }
    }

    /// Select `parts`, in reading order, with the `gap` there is from one to
    /// the next below it; `whole_group`: they are all of one group.
    pub(crate) fn select(
        &self,
        parts: Vec<Piece>,
        gap: impl Fn(&Piece, &Piece) -> f32,
        whole_group: bool,
        settled: bool,
    ) {
        let bands = bands(&parts, gap);
        let (same, revision, handles) = self.held.with_untracked(|held| {
            let same = *held.parts == *parts && held.whole_group == whole_group;
            (same, held.revision, held.handles)
        });
        if same
            && self
                .held
                .with_untracked(|held| held.settled == settled && !held.all_asked && *held.bands == bands)
        {
            return;
        }
        self.held.set(Held {
            parts: parts.into(),
            bands: Rc::new(bands),
            whole_group,
            settled,
            revision: if same { revision } else { revision.wrapping_add(1) },
            all_asked: false,
            handles,
        });
    }

    /// Take the `gap` there is now from one part to the next: the selection
    /// stays the one it is.
    pub(crate) fn space(&self, gap: impl Fn(&Piece, &Piece) -> f32) {
        let bands = bands(&self.parts(), gap);
        if self.held.with_untracked(|held| *held.bands != bands) {
            self.held.update(|held| held.bands = Rc::new(bands));
        }
    }

    /// The parts selected, one with no bytes for a place alone (not tracked).
    pub(crate) fn parts(&self) -> Rc<[Piece]> {
        self.held.with_untracked(|held| Rc::clone(&held.parts))
    }

    /// Whether the press that selects has ended.
    pub(crate) fn is_settled(&self) -> bool {
        self.held.with_untracked(|held| held.settled)
    }

    /// Which selection it has: another once other text is selected.
    pub(crate) fn revision(&self) -> u64 {
        self.held.with_untracked(|held| held.revision)
    }

    /// Select all of the group last pressed as the next layout settles: which
    /// texts those are is the frame's to say.
    pub(crate) fn ask_all(&self) {
        self.held.update(|held| held.all_asked = true);
    }

    pub(crate) fn all_asked(&self) -> bool {
        self.held.with_untracked(|held| held.all_asked)
    }

    /// The press that selects has ended.
    pub(crate) fn settle(&self) {
        if self.held.with_untracked(|held| !held.settled) {
            self.held.update(|held| held.settled = true);
        }
    }

    /// Clear the selection unless `stands` holds for each of its parts.
    pub(crate) fn keep(&self, stands: impl FnMut(&Piece) -> bool) {
        if self.held.with_untracked(|held| !held.parts.iter().all(stands)) {
            self.clear();
        }
    }
}

/// What is painted as selected of each of `parts`.
fn bands(parts: &[Piece], gap: impl Fn(&Piece, &Piece) -> f32) -> Map<NodeId, Band> {
    let mut bands = Map::default();
    for (n, part) in parts.iter().enumerate() {
        let next = parts.get(n.saturating_add(1));
        let breaks = || part.content.get(part.from..part.to).is_some_and(|t| t.ends_with('\n'));
        let band = Band {
            from: part.from,
            to: part.to,
            before: n > 0,
            after: next.is_some() || breaks(),
            gap: next
                .filter(|next| next.from < next.to)
                .map_or(0.0, |next| gap(part, next)),
        };
        // From the end of a text into the next, its end alone is selected.
        if part.from < part.to || next.is_some() {
            bands.insert(part.id, band);
        }
    }
    bands
}

/// The text of `parts` as it shows: paragraphs a blank line apart, the lines
/// of one text ([`crate::Div::selection_lines`]) a line apart, and the cells
/// of a row ([`crate::Div::selection_cells`]) a tab apart.
fn joined(parts: &[Piece]) -> String {
    let shown: Vec<&Piece> = parts.iter().filter(|p| !p.text().is_empty()).collect();
    written(&shown, 0)
}

/// [`joined`] of `parts`, which have text, inside the cell all of them are in
/// `depth` rows down.
fn written(parts: &[&Piece], depth: usize) -> String {
    let mut all = String::new();
    let mut before: Option<&Piece> = None;
    let mut units = parts
        .chunk_by(|a, b| a.place(depth).0.is_some() && a.place(depth).0 == b.place(depth).0)
        .peekable();
    while let Some(unit) = units.next() {
        let (Some(first), Some(last)) = (unit.first(), unit.last()) else {
            continue;
        };
        let (row, lines) = first.place(depth);
        // Two rows of one table, or two lines of one text. A caption in the
        // table is neither: it is a paragraph beside the rows.
        let follows = |other: &Piece| {
            let (its_row, its_lines) = other.place(depth);
            lines.is_some() && lines == its_lines && row.is_some() == its_row.is_some()
        };
        if let Some(before) = before {
            all.push_str(if follows(before) { "\n" } else { "\n\n" });
        }
        let next = units.peek().and_then(|unit| unit.first());
        if row.is_none() {
            all.push_str(&first.text());
        } else if before.is_none() && next.is_none() && first.column(depth) == last.column(depth) {
            // Inside one cell there is no table.
            return written(unit, depth.saturating_add(1));
        } else {
            // One row begins at the first cell selected; with more rows, each
            // cell stays in its column.
            let from = if before.is_none() && !next.is_some_and(|next| follows(next)) {
                first.column(depth)
            } else {
                0
            };
            write_row(&mut all, unit, depth, from, next.is_some());
        }
        before = Some(first);
    }
    all
}

/// Write `parts` of one row, `depth` rows down, from column `from` on and,
/// when the selection goes on past it (`to_end`), to its last column.
fn write_row(all: &mut String, parts: &[&Piece], depth: usize, from: usize, to_end: bool) {
    let mut at = from;
    let mut go_to = |all: &mut String, column: usize| {
        all.extend((at..column).map(|_| '\t'));
        at = at.max(column);
    };
    for cell in parts.chunk_by(|a, b| a.column(depth) == b.column(depth)) {
        go_to(all, cell.first().map_or(0, |p| p.column(depth)));
        all.push_str(&one_line(written(cell, depth.saturating_add(1))));
    }
    let columns = parts.first().and_then(|p| p.cells.get(depth)).map_or(0, |c| c.columns);
    if to_end {
        go_to(all, columns.saturating_sub(1));
    }
}

/// `text` with a space for each break that would end a cell or its row.
fn one_line(text: String) -> String {
    let breaks = |c: char| {
        matches!(
            c,
            '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}'
        )
    };
    if !text.contains(breaks) {
        return text;
    }
    let lines: Vec<&str> = text.split(breaks).filter(|line| !line.is_empty()).collect();
    lines.join(" ")
}

/// The area and the group a node is in, handed down the tree.
#[derive(Clone, PartialEq)]
pub(crate) struct InArea {
    pub(crate) area: SelectionArea,
    pub(crate) group: Option<SelectionGroup>,
    /// The node whose texts are lines of one.
    pub(crate) lines: Option<NodeId>,
    /// The rows it is in a cell of, the outermost first.
    pub(crate) rows: Rc<[InRow]>,
}

/// A row of cells ([`crate::Div::selection_cells`]).
#[derive(Clone, PartialEq)]
pub(crate) struct InRow {
    pub(crate) id: NodeId,
    /// The table it is a line of.
    pub(crate) lines: Option<NodeId>,
}

/// A text's own part of its area's selection, held by its layout node: a
/// drag places again only the texts whose part changed.
pub(crate) struct TextPart(crate::engine::Ends<Mounted>);

struct Mounted {
    area: SelectionArea,
    shows: Computed<Option<Shows>>,
}

/// How a text shows what is selected of it.
#[derive(Clone, Copy)]
pub(crate) struct Highlight {
    pub(crate) shows: Shows,
    /// What the app says is painted behind it.
    pub(crate) color: Option<Color>,
    /// Whether the window has the keyboard.
    pub(crate) active: bool,
}

impl TextPart {
    pub(crate) fn mount(area: SelectionArea, id: NodeId) -> Self {
        let shows = crate::reactive::detached(|| Computed::new(move || area.held.with(|held| held.shows(id))));
        Self(crate::engine::Ends::new(Mounted { area, shows }))
    }

    pub(crate) fn is_of(&self, area: SelectionArea) -> bool {
        self.0.area == area
    }

    /// What shows as selected of it (tracked).
    pub(crate) fn selected(&self) -> Option<Highlight> {
        let area = Some(self.0.area).filter(SelectionArea::is_alive)?;
        Some(Highlight {
            shows: self.0.shows.get()?,
            color: area.color.get(),
            active: crate::interact::window_active(),
        })
    }
}

impl crate::engine::Ending for Mounted {
    fn end(self) {
        if self.shows.is_alive() {
            self.shows.dispose();
        }
    }
}
