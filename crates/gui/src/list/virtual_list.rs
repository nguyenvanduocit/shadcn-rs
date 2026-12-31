//! A list of any number of rows, of any heights, that builds only the rows
//! in view and a prefetch margin around them (ADR-0014).
//!
//! - **Heights** live in an [`ExtentTree`]: rows not yet seen take an
//!   estimate (the mean of the rows measured), rows laid out keep their
//!   measured height, and offset to row is O(log n).
//! - **Scroll position** is an [`Anchor`]: a row, its key, and how far its
//!   top lies above the viewport's (below it when negative). It is never an
//!   absolute `y`: the windowed column places rows around a retained
//!   pivot in bounded list coordinates, so a list ten million rows long
//!   scrolls as exactly as a short one. A row above the anchor measured
//!   taller does not move what is in view; data inserted above it finds it
//!   again by its key.
//! - **Going to a row** ([`ListState::scroll_to`], [`ListState::scroll_into_view`])
//!   lands exactly where asked: the anchor asked for is held until the rows
//!   around it are measured and the viewport shows it, estimates or not.
//! - **The window** (the rows built) is the viewport plus the prefetch
//!   margin above and below. The source of the keyed window reads the anchor
//!   and the viewport last laid out ([`virtual_each`],
//!   ADR-0026: a moved window mounts and disposes rows and runs nothing
//!   else). The rows are the children of a scroll
//!   container whose offset is in list coordinates; after each layout the
//!   list measures them, moves its anchor to where the wheel left the
//!   viewport, and asks for another pass when the window must move. Owners
//!   observe the settled [`ListState::view`] and [`ListState::rows`].
//! - **Its scrollbar** is its own, drawn as a scroll container's: the thumb
//!   is placed from the anchor's offset over the whole extent (a `u64` in
//!   1/64 px), and dragging it puts the anchor at the row under that
//!   fraction, measured or not. The rows measured after that do not move
//!   the anchor, so the view does not jump.
//! - **Tail follow** ([`ListState::follow_tail`]): a list at its end stays
//!   at its end as rows are added (a chat, a log). Room below the last row
//!   ([`ListState::set_end_space`]) lets the last rows scroll to the top.
//! - **Sized by its rows** ([`ListState::fit_rows`]): a list as tall as its
//!   rows up to a limit (a menu, a command palette), measured, not built whole.
//! - **Data** changes: the caller reports splices ([`ListState::splice`]),
//!   or the list sees its row count change at the end. The keyed diff of
//!   the layout tree then runs over the window only.
//! - **Accessibility** (ADR-0021): the list carries the whole row count and
//!   each row its index, so a screen reader announces "row 4 812 of
//!   10 000 000". A row whose element names a row's role (a table's row,
//!   an option) carries them itself; one that names another (a heading
//!   among options) is left as it is; any other is wrapped in a row of the
//!   role the list's implies (a list item, a table's row, an option). The row holding focus
//!   and the row its owner calls active ([`ListState::set_active`]) stay
//!   built when they scroll out of the window, above the viewport where
//!   nothing shows them, so focus, a caret, a composition and a screen
//!   reader's place survive scrolling; a screen reader's `ScrollIntoView`
//!   on a row brings it into view by its index.

use std::fmt;
use std::rc::Rc;

use super::extent_tree::{ExtentTree, UNITS, pixels, units};
use crate::element::{Div, Element, ElementKey, div};
use crate::engine::{ForkSlab, SlabId};
use crate::events::{DragEvent, DragPhase};
use crate::prelude::*;
use crate::reactive::{Signal, detached};
use crate::scroll::{EndHold, Fill, Move, OverOpening, PartAt, Reach, Room, ScrollHandle, ScrollLayout, ScrollOwner};
use crate::style::{BackgroundImage, Calc, LinearGradient, Stop, StopColor};

mod outputs;
mod pins;
mod windowed;

pub use outputs::{Edge, Hold, ListView, Stick};
use outputs::{EndSpace, Outputs};

pub(crate) use windowed::Windowed;
pub use windowed::{ListRow, ListRows, virtual_each, virtual_each_in};

/// The viewport height a list assumes before its first layout.
const FIRST_VIEWPORT: f32 = 600.0;
/// Fewest pixels the thumb is tall (a scroll container's).
const MIN_THUMB: f32 = 20.0;
/// The thumb's inset from the track's ends.
const THUMB_INSET: f32 = 2.0;
/// The thumb's inset from the viewport's right edge.
const THUMB_RIGHT: f32 = 2.0;
const THUMB_WIDTH: f32 = 6.0;
/// How long the thumb stays shown after the reader last scrolled or
/// dragged, then how long it fades (an overlay scrollbar, as the
/// compositor shows a scroll container's), milliseconds.
const THUMB_SHOWN_MS: u64 = 500;
const THUMB_FADE_MS: f32 = 200.0;
/// How far keys are looked for around the anchor's old row after the data changed.
const KEY_SEARCH: u64 = 512;
/// How close a placement must come to the one asked for.
const PLACED: f32 = 0.01;

/// Where a list is scrolled to: `offset` pixels of row `row` lie above the
/// viewport's top (a negative `offset`: its top lies that far below the
/// viewport's). `key` is the row's key, so the anchor follows its row when
/// rows are inserted or removed before it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct Anchor {
    /// Index of the row anchoring the viewport.
    pub row: u64,
    /// Stable row identity used to follow the anchor across edits, when available.
    pub key: Option<ElementKey>,
    /// Pixels from the row's top to the viewport's top, negative when the row starts below it.
    pub offset: f32,
}

impl Anchor {
    gui_api!(
        /// Set [`row`](Self::row).
        row: u64 => [const],
        /// Set [`key`](Self::key).
        key: Option<ElementKey> => [],
        /// Set [`offset`](Self::offset).
        offset: f32 => [const],
    );
}

/// The rows built: `first..last`, and how far the viewport's top lies
/// below the first's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Window {
    first: u64,
    last: u64,
    local: f32,
    /// Top of the first ordinary row in list space. Zero in the legacy column.
    top: i64,
}

impl Window {
    fn offset(self) -> f32 {
        list_pixels(self.top) + self.local
    }
}

const LIST_BAND: i64 = 1 << 22;

/// D453. Prefetch and compositor travel share the same row allowance on
/// each side.
const MARGIN_ROWS: u64 = 256;

/// D450: the runs a list's heights hold at most, unless the rows it must
/// keep hold more (D451, its bound is the larger of the two)...
const MAX_RUNS: usize = 8_192;
/// ...and the runs an eviction leaves, so one comes about once per 2,048
/// runs measured anew, never in a steady frame.
const KEEP_RUNS: usize = 6_144;

/// The cap in force: D450's, or a test's smaller one (the cap-64 generator).
fn run_cap() -> (usize, usize) {
    #[cfg(test)]
    if let Some(cap) = RUN_CAP.get() {
        return cap;
    }
    (MAX_RUNS, KEEP_RUNS)
}

/// A test's model of the eviction, told what each measure write left.
#[cfg(test)]
pub(crate) type EvictHook = Rc<dyn Fn(EvictCheck)>;

/// What a measure write left, for a test's model of the eviction (D451 C5):
/// the state it read and the heights the list kept.
#[cfg(test)]
#[derive(Clone, Debug)]
pub(crate) struct EvictCheck {
    /// The anchor's row, or the target's while a request is pending.
    pub(crate) origin: u64,
    pub(crate) asked: bool,
    /// The last permitted pass: no eviction may run.
    pub(crate) last: bool,
    pub(crate) measured: Vec<(u64, u32)>,
    pub(crate) evicted: bool,
}

/// D450, D451: after a measure write, forget the heights farthest from the
/// anchor (or the target of a pending request) once the tree holds more
/// than its cap, down to [`KEEP_RUNS`]. Never the rows the plan builds
/// (the window's span, gaps included, and its pins), the anchor or target
/// row, or the `Stick::Row` row. `can`: this pass may lay out again (never
/// the last permitted one, ADR-0054 D432); else it is due on the next that
/// can. One compare when nothing is due. Whether it evicted.
fn evict_heights(s: &mut State, measured: bool, can: bool) -> bool {
    s.evict_due |= measured;
    let (max, keep) = run_cap();
    if !s.evict_due || s.extents.runs() <= max {
        s.evict_due = false;
        return false;
    }
    #[cfg(test)]
    let can = can || broken(Broken::EvictLastPass);
    if !can {
        return false;
    }
    s.evict_due = false;
    let w = s.window;
    #[cfg(test)]
    let first = if broken(Broken::EvictWindowRow) {
        w.first.saturating_add(1)
    } else {
        w.first
    };
    #[cfg(not(test))]
    let first = w.first;
    #[cfg(test)]
    let dropped = broken(Broken::EvictDropTarget) && s.position.request().is_some();
    #[cfg(not(test))]
    let dropped = false;
    let origin = if dropped { w.first } else { s.position.anchor().row };
    let mut protected: Vec<std::ops::Range<u64>> = Vec::with_capacity(s.built.pins.len().saturating_add(3));
    protected.push(first..w.last);
    protected.extend(s.built.pins.iter().map(|&(r, _)| r..r.saturating_add(1)));
    if !dropped {
        protected.push(origin..origin.saturating_add(1));
    }
    if let Stick::Row { row, .. } = s.stick {
        protected.push(row..row.saturating_add(1));
    }
    protected.sort_unstable_by_key(|r| r.start);
    let mut merged: Vec<std::ops::Range<u64>> = Vec::with_capacity(protected.len());
    for r in protected {
        match merged.last_mut() {
            Some(last) if r.start <= last.end => last.end = last.end.max(r.end),
            _ => merged.push(r),
        }
    }
    let before = s.extents.clone();
    if !s.extents.evict(keep, origin, &merged) {
        return false;
    }
    record_height_structure(s, &before);
    // A loan holds the heights forgotten: its commit is refused, as after
    // any write it did not see, and its holder asks again (D451 C4).
    if s.lent.is_some() {
        s.lent = None;
        s.since_lent.release();
    }
    true
}

/// The device scale the window is chosen at, as last laid out, and the
/// debug fault's latch (D455 7, 9).
#[derive(Clone, Copy)]
struct RowBudget {
    scale: f32,
    /// Where the rows are declared: what names the list in a report.
    source: Option<crate::access::RowSource>,
    /// The fault was raised: once per list.
    #[cfg(debug_assertions)]
    raised: bool,
}

/// D453's visible budget V: `ceil(viewport device px) + 1` rows.
fn visible_row_budget(height: f32, scale: f32) -> u64 {
    // Convert back to device coordinates at layout precision. Widening
    // first would turn 38 / 1.5 logical pixels back into 38.00000095.
    crate::convert::f64_to_u64(f64::from((height * scale).ceil())).saturating_add(1)
}

/// A row of `height` units is at least one device pixel tall.
fn device_tall(height: u32, scale: f32) -> bool {
    f64::from(height) * f64::from(scale) >= f64::from(UNITS)
}

/// Rows inside a window's span that are not built (D455 4): `first..last`,
/// and their extent in units, which the spacer standing for them takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Gap {
    first: u64,
    last: u64,
    extent: u64,
}

/// What the window builds: its span and the gaps in it, which every
/// ordinary list leaves empty. `unbuilt`: the budget left a row below one
/// device pixel unbuilt, the misuse the debug fault names.
#[derive(Clone, Debug, Default, PartialEq)]
struct Span {
    window: Window,
    gaps: Vec<Gap>,
    unbuilt: bool,
}

/// A container child of a window's rows: a built row (its index among the
/// rows built, and the row), or the spacer standing for a gap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Child {
    Row(usize, u64),
    Gap(usize),
}

/// The rows a window builds, `first..last` less its gaps, in order. Keys,
/// placement, the anchor and the cold plan all read these (D455 4). With no
/// gaps every lookup is arithmetic.
#[derive(Clone, Copy)]
struct Segments<'a> {
    first: u64,
    last: u64,
    gaps: &'a [Gap],
}

impl<'a> Segments<'a> {
    fn of(w: Window, gaps: &'a [Gap]) -> Self {
        Self {
            first: w.first,
            last: w.last,
            gaps,
        }
    }

    /// Each segment of built rows, in order.
    fn segments(self) -> impl Iterator<Item = std::ops::Range<u64>> + 'a {
        let mut start = self.first;
        let last = self.last;
        self.gaps
            .iter()
            .map(|g| (g.first, g.last))
            .chain(std::iter::once((last, last)))
            .map(move |(stop, next)| {
                let segment = start..stop.max(start);
                start = next;
                segment
            })
    }

    fn rows(self) -> impl Iterator<Item = u64> + 'a {
        self.segments().flatten()
    }

    fn contains(self, row: u64) -> bool {
        (self.first..self.last).contains(&row) && !self.gaps.iter().any(|g| (g.first..g.last).contains(&row))
    }

    /// The `i`-th row built.
    fn row(self, i: usize) -> Option<u64> {
        let mut i = u64::try_from(i).ok()?;
        for segment in self.segments() {
            let n = segment.end.saturating_sub(segment.start);
            if i < n {
                return Some(segment.start.saturating_add(i));
            }
            i = i.saturating_sub(n);
        }
        None
    }

    /// `row`'s index among the rows built.
    fn index(self, row: u64) -> Option<usize> {
        let mut before = 0_u64;
        for segment in self.segments() {
            if segment.contains(&row) {
                return usize::try_from(before.saturating_add(row.saturating_sub(segment.start))).ok();
            }
            before = before.saturating_add(segment.end.saturating_sub(segment.start));
        }
        None
    }

    /// The index of the first row built at or after `row`, else the last.
    fn index_from(self, row: u64) -> Option<usize> {
        let mut before = 0_u64;
        let mut last = None;
        for segment in self.segments() {
            let n = segment.end.saturating_sub(segment.start);
            if n > 0 && row < segment.end {
                let into = row.saturating_sub(segment.start);
                return usize::try_from(before.saturating_add(into)).ok();
            }
            before = before.saturating_add(n);
            last = before.checked_sub(1);
        }
        last.and_then(|i| usize::try_from(i).ok())
    }

    /// What the window's `j`-th child is.
    fn child(self, j: usize) -> Option<Child> {
        let mut j = u64::try_from(j).ok()?;
        let mut index = 0_u64;
        for (k, segment) in self.segments().enumerate() {
            let n = segment.end.saturating_sub(segment.start);
            if j < n {
                return Some(Child::Row(
                    usize::try_from(index.saturating_add(j)).ok()?,
                    segment.start.saturating_add(j),
                ));
            }
            j = j.saturating_sub(n);
            index = index.saturating_add(n);
            if k < self.gaps.len() {
                if j == 0 {
                    return Some(Child::Gap(k));
                }
                j = j.saturating_sub(1);
            }
        }
        None
    }

    /// Each of the window's children in order, without a search per child.
    fn each_child(self) -> impl Iterator<Item = Child> + 'a {
        let gaps = self.gaps.len();
        self.segments()
            .enumerate()
            .scan(0_usize, move |base, (k, segment)| {
                let start = segment.start;
                let n = usize::try_from(segment.end.saturating_sub(start)).unwrap_or(0);
                let from = *base;
                *base = base.saturating_add(n);
                Some(
                    (0..n)
                        .map(move |i| {
                            Child::Row(
                                from.saturating_add(i),
                                start.saturating_add(u64::try_from(i).unwrap_or(0)),
                            )
                        })
                        .chain((k < gaps).then_some(Child::Gap(k))),
                )
            })
            .flatten()
    }
}

#[cfg(test)]
crate::engine::engine_local! {
    [Shared("test instrumentation counts live list rebases on this thread")]
    pub(crate) static REBASES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    [Fork] static LIST_STEPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    [Shared("a test's deliberately broken window selection, which its referee must catch")]
    pub(crate) static BROKEN: std::cell::Cell<Option<Broken>> = const { std::cell::Cell::new(None) };
    [Shared("test instrumentation counts the runs a window choice walks and its seeks (D458)")]
    pub(crate) static WALK: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    [Shared("test instrumentation counts the viewport seeks a window choice makes (D457 NIT)")]
    pub(crate) static SEEKS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    [Shared("a test's smaller cap on the runs a list's heights hold (D451 C5, the cap-64 generator)")]
    pub(crate) static RUN_CAP: std::cell::Cell<Option<(usize, usize)>> = const { std::cell::Cell::new(None) };
    [Shared("a test's model of the eviction, told what each measure write left (D451 C5)")]
    pub(crate) static EVICT_HOOK: std::cell::RefCell<Option<EvictHook>> = const { std::cell::RefCell::new(None) };
    [Shared("a broken eviction's pass that skips its placement (Broken::EvictNoCompensation)")]
    static UNPLACED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Broken window selections a referee must catch (LIST-WINDOW-ROWS r2).
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Broken {
    /// r1: one contiguous block of V rows from the top of the viewport.
    ContiguousCut,
    /// The visible rows taken as V rows ending at the anchor's row.
    FromAnchor,
    /// A margin of 0 still builds its side.
    ZeroMarginBuilds,
    /// The scale read at the first layout, kept after.
    CachedScale,
    /// The rows after a gap placed against the rows before it, so the top
    /// clamps to the rows built.
    TopToBuilt,
    /// Rows a side built before kept past [`MARGIN_ROWS`] (D457 2: history
    /// a cold plan does not have).
    KeptRows,
    /// D451: the eviction forgets the window's first row.
    EvictWindowRow,
    /// D451: an eviction moves the pivot by what it forgot above it, as a
    /// placement by absolute offset would, with no compensation.
    EvictNoCompensation,
    /// D451: a pending request's target is neither kept nor the origin.
    EvictDropTarget,
    /// D451: an eviction runs on the last permitted pass.
    EvictLastPass,
    /// D459: a row starting on the bottom edge spends V, as D457 1 had it.
    EdgeSpendsV,
    /// A list that never finds itself placed: it wants another offset after
    /// every layout.
    NeverPlaced,
}

#[cfg(test)]
fn broken(b: Broken) -> bool {
    BROKEN.get() == Some(b)
}

fn list_pixels(units: i64) -> f32 {
    crate::convert::f64_to_f32(crate::convert::i64_to_f64(units) / f64::from(UNITS))
}

fn extent_delta(ext: &ExtentTree, from: u64, to: u64) -> i64 {
    offset_delta(ext.offset_of(from), ext.offset_of(to))
}

fn offset_delta(from: u64, to: u64) -> i64 {
    let delta = i64::try_from(from.abs_diff(to)).unwrap_or(i64::MAX);
    if from <= to { delta } else { delta.saturating_neg() }
}

fn rebased_top(extents: &ExtentTree, first: u64) -> i64 {
    i64::try_from(extents.offset_of(first))
        .unwrap_or(i64::MAX)
        .min(LIST_BAND / 2)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pivot {
    key: ElementKey,
    row: u64,
    y: i64,
}

impl Pivot {
    fn at(self, extents: &ExtentTree, row: u64) -> i64 {
        self.y.saturating_add(extent_delta(extents, self.row, row))
    }
}

/// Geometry of the last laid-out window. The snapshot survives a splice
/// or reorder so the next plan can recover a retained key's old position.
#[derive(Clone)]
struct Coordinates {
    pivot: Pivot,
    plan: Rc<Plan>,
    heights: outputs::HeightSnapshot,
}

impl Coordinates {
    fn find(&self, row: u64, key: ElementKey) -> Option<u64> {
        let rows = self.plan.segments();
        let keys = &self.plan.keys;
        if rows.index(row).and_then(|i| keys.get(i)) == Some(&key) {
            return Some(row);
        }
        keys.iter().position(|&old| old == key).and_then(|i| rows.row(i))
    }

    fn nearest(&self, rows: Segments<'_>, keys: &[ElementKey], row: u64) -> Option<(u64, u64)> {
        let previous: crate::hash::Map<_, _> = self
            .plan
            .keys
            .iter()
            .copied()
            .zip(self.plan.segments().rows())
            .collect();
        keys.iter()
            .zip(rows.rows())
            .filter_map(|(key, next)| Some((next, *previous.get(key)?)))
            .min_by_key(|&(next, _)| next.abs_diff(row))
    }
}

fn fits_list_band(window: Window, extents: &ExtentTree) -> bool {
    window.top >= 0
        && (window.first != 0 || window.top == 0)
        && window
            .top
            .saturating_add(extent_delta(extents, window.first, window.last))
            <= LIST_BAND * 2
}

fn window_pivot(
    old: Option<&(Coordinates, ExtentTree)>,
    window: &mut Window,
    gaps: &[Gap],
    extents: &ExtentTree,
    keys: &[ElementKey],
    anchor: Anchor,
) -> (Option<Pivot>, bool) {
    let rows = Segments::of(*window, gaps);
    // The pivot is a row built: the anchor's, or the next one built.
    let Some((row, &key)) = rows
        .index_from(anchor.row)
        .and_then(|i| Some((rows.row(i)?, keys.get(i)?)))
    else {
        return (None, false);
    };
    let retained = old.and_then(|(old, old_heights)| {
        let retained = old
            .find(row, key)
            .map(|previous| (row, previous))
            .or_else(|| old.nearest(rows, keys, row))?;
        let matched = keys
            .iter()
            .position(|&k| k == old.pivot.key)
            .and_then(|i| Some((rows.row(i)?, old.pivot.row)));
        let (next, previous) = matched.unwrap_or(retained);
        let top = old
            .pivot
            .at(old_heights, previous)
            .saturating_add(extent_delta(extents, next, window.first));
        Some((top, retained.0))
    });
    window.top = retained.map_or(0, |(top, _)| top);
    let fresh = rebased_top(extents, window.first);
    let rebased = retained.is_none() || (!fits_list_band(*window, extents) && window.top != fresh);
    if rebased {
        window.top = fresh;
    }
    let row = if rebased {
        row
    } else {
        retained.map_or(row, |(_, row)| row)
    };
    let key = rows.index(row).and_then(|i| keys.get(i)).copied().unwrap_or(key);
    let y = window.top.saturating_add(extent_delta(extents, window.first, row));
    (Some(Pivot { key, row, y }), rebased)
}

/// A scroll asked for, held until the viewport shows it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Request {
    target: Anchor,
    /// It holds the anchored row's bottom this many pixels above the
    /// viewport's, whatever height the row is measured at; `None`: the
    /// anchor's own offset from its top.
    bottom: Option<f32>,
    /// Centre at the measured row and viewport heights.
    centred: bool,
}

/// An outstanding placement owns its target until a layout publishes the
/// row that actually reached the viewport top (D413).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Position {
    Asked(Request),
    Held(Anchor),
}

impl Position {
    fn anchor(self) -> Anchor {
        match self {
            Self::Asked(r) => r.target,
            Self::Held(a) => a,
        }
    }

    fn anchor_mut(&mut self) -> &mut Anchor {
        match self {
            Self::Asked(r) => &mut r.target,
            Self::Held(a) => a,
        }
    }

    fn request(self) -> Option<Request> {
        match self {
            Self::Asked(r) => Some(r),
            Self::Held(_) => None,
        }
    }
}

/// The rows a render built, taken into the list when that render is laid out.
#[derive(Debug, PartialEq)]
struct Plan {
    /// A keyed hold resolved against this source, independently of the
    /// first visible row (which may have a different key).
    stick: Stick,
    end_space: EndSpace,
    /// The rows the data holds.
    rows: u64,
    /// The anchor moved to its key's row, the data having moved under it;
    /// `None`: it stays.
    followed: Option<Anchor>,
    window: Window,
    pivot: Option<Pivot>,
    rebased: bool,
    /// The keys of the window's rows built, in order.
    keys: Vec<ElementKey>,
    /// The rows of the window's span not built (D455), empty for every
    /// ordinary list; `unbuilt`: the budget left a sub-pixel row unbuilt.
    gaps: Vec<Gap>,
    unbuilt: bool,
    /// The rows built outside the window, in order, and how many come before it.
    pins: Vec<(u64, ElementKey)>,
    pins_before: usize,
    /// The row holding focus, as the render found it by its key.
    focus: Option<(u64, ElementKey)>,
    /// The rows of the first and the last text selected, and their keys.
    selected: Option<(KeyedRow, KeyedRow)>,
    /// The rows' extent and the end space, in units, over `rows` rows.
    total: u64,
    /// Estimated extent before the window, in extent units.
    head: u64,
    /// Estimated extent of the rows after this window, in extent units.
    tail: u64,
    /// The scroll request revision it was built against: a request made
    /// since (an effect that ran after the render) wins over its anchor.
    rev: u64,
    shape: u64,
    /// What it pinned from that its own signals tell, not the version.
    read: Signalled,
}

/// The inputs a plan's pins were worked out from that are told by their
/// own signals, not by the list's version (the source tracks them): the
/// row count `rows()` gave, and the active row [`ListState::active_from`]'s
/// closure gave (`None` when the active row is [`ListState::set_active`]'s,
/// behind the version), and the rows the window's selection is in. The pins check compares the rows built with these
/// as the plan read them ([`ListState::check_pins`]): one of them changed
/// mid-pass (a sibling's layout callback writing its signal) reruns the
/// source, and is no stale plan.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Signalled {
    rows: u64,
    active: Option<Option<u64>>,
    /// The first and the last row with selected text.
    selected: Option<(u64, u64)>,
    headings: Vec<u64>,
}

/// A list's heights lent to be reordered off the UI thread
/// ([`ListState::lend_heights`]): `Send`, a snapshot sharing the list's.
#[derive(Debug)]
pub struct Heights {
    extents: ExtentTree,
    /// Which loan it is: only the latest is taken back.
    loan: u64,
    /// Which row was where when lent.
    shape: u64,
    /// Whose loan it is.
    holder: u64,
}

/// The loans of heights made, numbered.
static LOANS: crate::engine::IdKind = crate::engine::IdKind::new("heights loan");
/// The holders of lists' heights ([`ListState::lend_heights_for`]), numbered.
pub(crate) static HOLDERS: crate::engine::IdKind = crate::engine::IdKind::new("heights holder");

impl Heights {
    /// Which loan it is ([`ListState::end_loan`] ends only its own).
    pub(crate) fn loan(&self) -> u64 {
        self.loan
    }

    /// The heights, as [`ListState::reorder`] moves them: `rows` rows now,
    /// the row at each old position `p` at `to(p)`. O(m log m) for the `m`
    /// rows measured: work for the thread that sorts.
    pub fn reorder(&mut self, rows: u64, to: impl Fn(u64) -> Option<u64>) {
        self.extents.reorder(rows, to);
    }

    /// [`Self::reorder`], given up (`false`, the heights as they were) once
    /// `stale` says it is no longer wanted: asked every few thousand rows.
    pub(crate) fn reorder_until(
        &mut self,
        rows: u64,
        to: impl Fn(u64) -> Option<u64>,
        stale: &dyn Fn() -> bool,
    ) -> bool {
        self.extents.reorder_until(rows, to, stale)
    }

    /// `rows` rows, none measured, at the estimate they have: the heights
    /// for rows whose old places are not known.
    pub(crate) fn forget(&mut self, rows: u64) {
        self.extents = ExtentTree::new(rows, self.extents.estimate());
    }

    /// Borrow the row extents in the order of this height snapshot.
    #[must_use]
    pub fn extents(&self) -> &ExtentTree {
        &self.extents
    }

    /// The heights to change before they come back (a measurement the
    /// worker knows of); what [`ListState::reorder_with`] puts in place.
    pub fn extents_mut(&mut self) -> &mut ExtentTree {
        &mut self.extents
    }
}

/// Heights `ext` matched to `rows` rows: rows added or removed at the end.
fn resize(ext: &mut ExtentTree, rows: u64) {
    let len = ext.len();
    if rows > len {
        ext.splice(len, 0, rows.saturating_sub(len));
    } else if rows < len {
        ext.splice(rows, len.saturating_sub(rows), 0);
    }
}

/// One row built, as last laid out.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct RowLayout {
    /// Index of the laid-out row.
    pub row: u64,
    /// Its top from the viewport's top (negative above it). For a pinned
    /// row this is its position in the list, before offscreen placement.
    pub top: f32,
    /// Height of the row in logical pixels.
    pub height: f32,
}

/// What tells the row its owner treats as current ([`ListState::active_from`]).
type ActiveFrom = Rc<dyn Fn() -> Option<u64>>;
/// A row and its key.
type KeyedRow = (u64, ElementKey);
/// What asks a refused holder's request again ([`ListState::wait_for_heights`]).
pub(crate) type Waiter = std::rc::Weak<dyn Fn()>;

/// Ends `loan` of `list` if dropped while unwinding: the loan a panicking
/// caller's closure took down with it ([`ListState::reorder_with`]).
struct EndLoanOnUnwind {
    list: ListState,
    loan: u64,
}

impl Drop for EndLoanOnUnwind {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.list.end_loan(self.loan);
        }
    }
}

/// A loan of a list's heights: which, at what shape, and whose. A loan
/// belongs to its holder: only it, or the loan's own end, takes it back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Lent {
    loan: u64,
    shape: u64,
    holder: u64,
}

/// A list's state, in [`LISTS`].
struct State {
    /// Bumped when the window moves: the list renders again.
    version: Signal<u64>,
    /// The heights: a persistent tree, so the fork's copy of the state is
    /// O(1) in them and its writes copy only the paths they walk.
    extents: ExtentTree,
    height_changes: outputs::HeightChanges,
    /// Bumped by every change to which row is where (a splice, rows added
    /// or removed at the end, a reorder, a reset): heights lent before one
    /// no longer match ([`ListState::reorder_with`]).
    shape: u64,
    /// The live loan of the heights, if any ([`ListState::lend_heights_for`]):
    /// its id, the shape it was made at and the holder it belongs to. A
    /// newer loan voids it.
    lent: Option<Lent>,
    /// Who holds the heights ([`ListState::claim_heights`]): one holder at
    /// a time, so two never void each other's loans in turn for ever.
    holder: Option<u64>,
    /// Holders refused the heights, each woken once to ask again when they
    /// are let go ([`ListState::release_heights`]); one entry per holder.
    /// Rarely written: a check's copy shares it, copied on its first write
    /// there (each waiter by identity, a `Weak`).
    waiting: Rc<Vec<(u64, Waiter)>>,
    /// The rows measured since the live loan, and at what height: what its
    /// heights lack. Kept, cleared, for the next loan.
    since_lent: Noted,
    position: Position,
    /// The revision the next request takes.
    requests: u64,
    alignment: Option<Alignment>,
    aligned: Option<Aligned>,
    alignment_overlays: (Option<crate::NodeRef>, Option<crate::NodeRef>),
    window: Window,
    windowed: bool,
    coordinates: Option<Coordinates>,
    /// The keys of the window's rows and the rows pinned, as the last
    /// render built them: a check's copy shares them ([`Built::set`]).
    built: Rc<Built>,
    /// The scroll container's content box as last laid out: width, height.
    viewport: (f32, f32),
    row_budget: RowBudget,
    /// A measure added heights past [`MAX_RUNS`] on a pass that could not
    /// evict them (D451 C2, the last permitted one): the next pass that
    /// can does, whether it measures anything or not.
    evict_due: bool,
    /// Its top in window pixels (where a thumb drag is measured from).
    top: f32,
    scroll: ScrollHandle,
    /// Pixels built beyond the viewport, above and below; `None`: one viewport.
    prefetch: Option<f32>,
    outputs: Outputs,
    /// The active policy. Follow permission survives a reader's release.
    stick: Stick,
    follow: bool,
    /// Retained through release, including a growing Row's hand-off.
    within: f32,
    /// The applied placement is independent of pending edits to rows or end space.
    settled_end: Option<SettledEnd>,
    /// Data-space maximum when the reader stopped just short of it.
    /// Rebuilding the same window must preserve that reader's anchor.
    near_end: Option<u64>,
    /// The view is at the end (where a following list stays).
    pinned: bool,
    /// An end command remains active through the frame that reaches it.
    to_end: EndJump,
    /// Placement support, or explicit room supplied by a legacy owner.
    end_space: EndSpace,
    /// As tall as its rows, up to this many pixels; `None`: sized by its parent.
    fit: Option<f32>,
    /// Its height when sized by its rows, as last laid out; `None` before.
    height: Signal<Option<f32>>,
    /// The height the first layout used, before measurement set `height`.
    initial_fit: f32,
    /// The thumb is not drawn (`scrollbar-width: none`): read as the list
    /// renders, so a scroller that hides it as it scrolls itself (an
    /// effect on its own state) builds the list again.
    no_scrollbar: Signal<bool>,
    /// Where on the thumb a drag took hold, from its top.
    grab: f32,
    /// The thumb's top and height in the viewport; `None` when all rows fit.
    thumb: Signal<Option<(f32, f32)>>,
    /// The thumb shows: the reader scrolled or dragged it lately. At rest
    /// it is hidden, an overlay scrollbar.
    thumb_shown: Signal<bool>,
    /// When the thumb hides again (on the clock), the latest showing's
    /// deadline; and whether a timer is out for it. One timer at most: it
    /// hides the thumb at the deadline, or, moved since, waits again for
    /// the latest.
    hide_at: std::time::Duration,
    hiding: bool,
    /// The thumb is held: it stays shown until let go.
    dragging: bool,
    /// Where the scroll container sits, as last laid out: its rows are
    /// its children.
    viewport_path: Option<crate::geometry::NodePath>,
    /// The focused row, the rows around it and the active row: what pins
    /// rows outside the window, written through its setters alone, each
    /// change told to the version ([`pins`]).
    pins: pins::Pins,
    /// Or what tells the active row, read as the list renders
    /// ([`ListState::active_from`]): a tracked read of its own.
    /// Held by the owner's instance while it is mounted: a list state that
    /// outlives it (reused by another list) never calls it once it left.
    active_from: crate::Holder<ActiveFrom>,
    /// The plan last taken in, cleared when the rows built are let go
    /// ([`forget_built`]).
    taken: Option<u64>,
    /// The plan a windowed list's last commit built its rows from
    /// ([`virtual_each`]) and its number: its source's result, kept while
    /// an equal one comes again, never written in part.
    planned: Option<(u64, Rc<Plan>)>,
    /// The number the next plan kept takes.
    plans: u64,
    /// The version ([`Self::version`]) the plan standing was worked out
    /// at: the pins check compares only a plan as new as the inputs
    /// ([`ListState::check_pins`]).
    planned_at: u64,
    /// The measured model is ahead of the current frame's window.
    /// Keep its layout inputs until the next feedback step.
    rewindow: bool,
    /// Where its last frames were cut, while each ended unsettled.
    cut: Option<Cuts>,
}

/// The window laid out, the one wanted instead, and the rows' extent.
type Cut = (Window, Window, u64);

/// Tells a list that goes round from one that gets nearer with each frame,
/// over any length of round (Brent's cycle detection): one past state is
/// kept, replaced after 1, 2, 4, ... frames.
#[derive(Clone, Copy, Default)]
struct Cuts {
    kept: Option<Cut>,
    since: u32,
    keep_for: u32,
}

impl Cuts {
    /// A frame ended unsettled in `cut`: whether one did before.
    fn stalled(&mut self, cut: Cut) -> bool {
        if self.kept == Some(cut) {
            return true;
        }
        if self.since == self.keep_for {
            *self = Self {
                kept: Some(cut),
                since: 0,
                keep_for: self.keep_for.saturating_mul(2).max(1),
            };
        }
        self.since = self.since.saturating_add(1);
        false
    }
}

#[derive(Clone, Copy)]
struct Alignment {
    revision: u64,
    row: u64,
    extension: Option<(Window, f32)>,
    prepared: Window,
}

#[derive(Clone, Copy)]
struct Aligned {
    room: Room,
    /// The measured part stays aligned even when the held top is in another row.
    part: Anchor,
    /// Hold the measured window until a new scroll takes over.
    window: Window,
    rev: Option<u64>,
    prepared: Window,
}

/// The rows an opening holds: the window prepared before it, and, once it
/// is aligned, the window it measured. Two ranges, never their hull: a
/// dormant window far from the row opened holds its own rows, not every
/// row between.
fn prepared_rows(s: &State) -> [std::ops::Range<u64>; 2] {
    let rows = |w: Window| w.first..w.last;
    if let Some(a) = s.alignment {
        // The rows an extension asked for past a side's cap (D457 2).
        let extension = a.extension.map_or(0..0, |(w, _)| rows(w));
        return [rows(a.prepared), extension];
    }
    // The rows an opening measured stay mounted until a new scroll takes
    // over, as pins where the row budget cuts them (D457 2).
    s.aligned
        .filter(|a| a.rev == Some(s.requests))
        .map_or_else(Default::default, |a| [rows(a.prepared), rows(a.window)])
}

/// The row holding focus now, found among the rows built while they are
/// still known by place ([`ListState::focus_now`]), carried through what
/// moves the rows ([`Self::map`]). The one way to let go of the rows
/// built ([`forget_built`]) takes it: focus moved this turn, after the
/// last layout noted it, is not lost with the places it was found by.
#[derive(Clone, Copy, Debug)]
struct FocusNow(Option<KeyedRow>);

impl FocusNow {
    /// Where the rows moved it: `to` its new row, `None` if it went.
    fn map(self, to: impl FnOnce(u64) -> Option<u64>) -> Self {
        Self(self.0.and_then(|(row, key)| to(row).map(|r| (r, key))))
    }
}

/// The rows the ends of a selection are in, where `to` moved them: `None`
/// once either went, and the next plan finds them by key.
fn moved_ends(ends: Option<(KeyedRow, KeyedRow)>, to: impl Fn(u64) -> Option<u64>) -> Option<(KeyedRow, KeyedRow)> {
    let ((a, first), (b, last)) = ends?;
    Some(((to(a)?, first), (to(b)?, last)))
}

/// Row `row` after `removed` rows at `at` were replaced by `inserted`:
/// `None` for a row removed.
fn spliced_row(row: u64, at: u64, removed: u64, inserted: u64) -> Option<u64> {
    if row >= at.saturating_add(removed) {
        Some(row.saturating_sub(removed).saturating_add(inserted))
    } else if row >= at {
        None
    } else {
        Some(row)
    }
}

/// Keep identity at the same position first (also deterministic for
/// duplicates). Large edits have explicit splice and reorder maps.
fn locate(row: u64, wanted: ElementKey, len: u64, key: &dyn Fn(u64) -> ElementKey) -> Option<u64> {
    if row < len && key(row) == wanted {
        return Some(row);
    }
    let from = row.saturating_sub(KEY_SEARCH);
    let to = row.saturating_add(KEY_SEARCH).min(len);
    (from..to).find(|&r| key(r) == wanted)
}

/// The rows built, and those pinned, were found by position and no longer
/// are (a splice, a reorder): the window is decided anew and a plan with
/// pinned boxes is discarded. Focus is where `focus`, found before and
/// carried through the move, says.
fn forget_built(s: &mut State, focus: FocusNow) {
    s.pins.set_focus_row(focus.0);
    s.window = Window::default();
    if let Some(alignment) = &mut s.alignment {
        alignment.prepared = Window::default();
    }
    if let Some(aligned) = &mut s.aligned {
        aligned.rev = None;
    }
    Built::set(&mut s.built, BuiltRows::default(), Signalled::default());
    s.taken = None;
    // The off-window boxes belong to the items the source built. A
    // sibling's layout hook can replace those items before this hook runs.
    if s.planned.as_ref().is_some_and(|(_, plan)| !plan.pins.is_empty()) {
        s.planned = None;
    }
}

/// The rows the last render built ([`State::built`]): replaced whole when
/// a render's plan is taken in, never written in part.
#[derive(Default)]
struct Built {
    /// The keys of the window's rows built, in order.
    keys: Vec<ElementKey>,
    /// The window's gaps (D455), the plan's: reused scratch, empty for
    /// every ordinary list.
    gaps: Vec<Gap>,
    /// The plan left a sub-pixel row unbuilt (the debug fault).
    unbuilt: bool,
    /// The rows built outside the window (pinned), in order, and how many
    /// of them come before it.
    pins: Vec<(u64, ElementKey)>,
    pins_before: usize,
    /// What the plan it came from read that its own signals tell
    /// ([`Signalled`]).
    read: Signalled,
}

/// The rows a plan builds, as [`Built::set`] takes them.
#[derive(Clone, Copy, Default)]
struct BuiltRows<'a> {
    keys: &'a [ElementKey],
    gaps: &'a [Gap],
    unbuilt: bool,
    pins: &'a [(u64, ElementKey)],
    pins_before: usize,
}

impl Built {
    /// `built` made these rows: in place while live holds it alone (its
    /// room kept, no allocation once it has enough); a new one where a
    /// check's copy shares it, which costs what it holds, not what it
    /// replaces, and leaves live's as it was.
    fn set(built: &mut Rc<Self>, rows: BuiltRows<'_>, read: Signalled) {
        match Rc::get_mut(built) {
            Some(b) => {
                b.keys.clear();
                b.keys.extend_from_slice(rows.keys);
                b.gaps.clear();
                b.gaps.extend_from_slice(rows.gaps);
                b.unbuilt = rows.unbuilt;
                b.pins.clear();
                b.pins.extend_from_slice(rows.pins);
                b.pins_before = rows.pins_before;
                b.read = read;
            }
            None => {
                *built = Rc::new(Self {
                    keys: rows.keys.to_vec(),
                    gaps: rows.gaps.to_vec(),
                    unbuilt: rows.unbuilt,
                    pins: rows.pins.to_vec(),
                    pins_before: rows.pins_before,
                    read,
                });
            }
        }
    }

    /// The window `w`'s rows built, as these were.
    fn segments(&self, w: Window) -> Segments<'_> {
        Segments::of(w, &self.gaps)
    }
}

impl Plan {
    fn segments(&self) -> Segments<'_> {
        Segments::of(self.window, &self.gaps)
    }

    /// The pins after the window that continue it row by row: an
    /// opening's rows past the side's cap, held while it is in flight
    /// (D457 2). They are laid in the window's column, so the scroll range
    /// reaches them.
    fn continuing(&self) -> usize {
        continuing_pins(self.window.last, self.pins.get(self.pins_before..).unwrap_or_default())
    }

    /// What an opening measures: the window's children (its rows built and
    /// its gaps' spacers) and the pins that continue it row by row on
    /// either side (D457 2): above it in the room the window's top leaves,
    /// below it laid in its column ([`Self::continuing`]). The children,
    /// and the rows they cover.
    fn held(&self) -> (std::ops::Range<usize>, std::ops::Range<u64>) {
        let w = self.window;
        let before = self.pins.get(..self.pins_before).unwrap_or_default();
        let up = before
            .iter()
            .rev()
            .zip(1_u64..)
            .take_while(|((row, _), k)| w.first.checked_sub(*k) == Some(*row))
            .count();
        let down = self.continuing();
        let end = self
            .pins_before
            .saturating_add(self.keys.len())
            .saturating_add(self.gaps.len())
            .saturating_add(down);
        let count = |n: usize| u64::try_from(n).unwrap_or(u64::MAX);
        let rows = w.first.saturating_sub(count(up))..w.last.saturating_add(count(down));
        (self.pins_before.saturating_sub(up)..end, rows)
    }
}

/// How many of `after`, the pins after a window ending at `last`, continue
/// it row by row.
fn continuing_pins(last: u64, after: &[(u64, ElementKey)]) -> usize {
    after
        .iter()
        .zip(0_u64..)
        .take_while(|((row, _), k)| last.checked_add(*k) == Some(*row))
        .count()
}

// A logged value (ADR-0034 S7, audited): `&State` changes nothing.
crate::engine::fork_value_audited!(State);
impl crate::engine::parts_seal::Sealed for State {}
#[derive(Clone, Copy)]
struct SettledEnd {
    pos: i64,
    max: i64,
    data_max: u64,
}

impl crate::engine::Parts for State {
    /// Each field that drops anything on its own box (S9, review r17): the
    /// shared ones let go of at once if live holds them too. Every field is
    /// named, none dropped by the pattern's rest: a captured callback
    /// left to drop with this frame would panic outside the drain's catch,
    /// into the unwind of the rest (the drain lint, `obligations.rs`).
    fn parts(self, out: &mut Vec<Box<dyn std::any::Any>>) {
        use crate::engine::whole;
        let Self {
            version,
            extents,
            height_changes,
            shape,
            lent,
            holder,
            waiting,
            since_lent,
            position,
            requests,
            alignment,
            aligned,
            alignment_overlays,
            window,
            windowed,
            coordinates,
            built,
            viewport,
            row_budget,
            evict_due,
            top,
            scroll,
            prefetch,
            outputs,
            stick,
            follow,
            within,
            settled_end,
            near_end,
            pinned,
            to_end,
            end_space,
            fit,
            height,
            initial_fit,
            no_scrollbar,
            grab,
            thumb,
            thumb_shown,
            hide_at,
            hiding,
            dragging,
            viewport_path,
            pins,
            active_from,
            taken,
            planned,
            plans,
            planned_at,
            rewindow,
            cut,
        } = self;
        waiting.parts(out);
        built.parts(out);
        planned.map(|(_, plan)| plan).parts(out);
        // The engine's own: memory, a box each where it has drop glue.
        whole(extents, out);
        whole(height_changes, out);
        whole(coordinates, out);
        whole(since_lent, out);
        whole(viewport_path, out);
        // Data: nothing to drop.
        let _data = (
            version,
            shape,
            lent,
            holder,
            position,
            requests,
            alignment,
            aligned,
            alignment_overlays,
            window,
            windowed,
            viewport,
            row_budget,
            evict_due,
            top,
            scroll,
            prefetch,
            outputs,
            stick,
            follow,
            within,
            settled_end,
            near_end,
            pinned,
            to_end,
            end_space,
            fit,
            height,
            initial_fit,
            no_scrollbar,
            grab,
            thumb,
            thumb_shown,
            hide_at,
            hiding,
            dragging,
            pins,
            active_from,
            taken,
            plans,
            planned_at,
            rewindow,
            cut,
        );
    }
}
impl crate::engine::sealed::Sealed for State {}
impl crate::engine::ForkClone for State {
    /// O(1) in the rows and the holders: the heights are a persistent tree
    /// (a count bumped); the rows built and the holders waiting are shared,
    /// copied only by a write to them there ([`Built::set`], copy-on-write);
    /// the rows noted since a loan share their entries ([`Noted`]: O(its
    /// own tail), empty live). Callbacks are held by identity: each waiter and the plan taken a `Weak`, what tells the active
    /// row a [`crate::Holder`] (an id), so the copy holds no callback live
    /// does not. The rest is `Copy`. Every field is named, so one added
    /// states its cost.
    fn fork_clone(&self) -> Self {
        let Self {
            version,
            extents,
            height_changes,
            shape,
            lent,
            holder,
            waiting,
            since_lent,
            position,
            requests,
            alignment,
            aligned,
            alignment_overlays,
            window,
            windowed,
            coordinates,
            built,
            viewport,
            row_budget,
            evict_due,
            top,
            scroll,
            prefetch,
            outputs,
            stick,
            follow,
            within,
            settled_end,
            near_end,
            pinned,
            to_end,
            end_space,
            fit,
            height,
            initial_fit,
            no_scrollbar,
            grab,
            thumb,
            thumb_shown,
            hide_at,
            hiding,
            dragging,
            viewport_path,
            pins,
            active_from,
            taken,
            planned,
            plans,
            planned_at,
            rewindow,
            cut,
        } = self;
        Self {
            version: *version,
            extents: extents.clone(),
            height_changes: height_changes.clone(),
            shape: *shape,
            lent: *lent,
            holder: *holder,
            waiting: Rc::clone(waiting),
            since_lent: since_lent.clone(),
            position: *position,
            requests: *requests,
            alignment: *alignment,
            aligned: *aligned,
            alignment_overlays: *alignment_overlays,
            window: *window,
            windowed: *windowed,
            coordinates: coordinates.clone(),
            built: Rc::clone(built),
            viewport: *viewport,
            row_budget: *row_budget,
            evict_due: *evict_due,
            top: *top,
            scroll: *scroll,
            prefetch: *prefetch,
            outputs: *outputs,
            stick: *stick,
            follow: *follow,
            within: *within,
            settled_end: *settled_end,
            near_end: *near_end,
            pinned: *pinned,
            to_end: *to_end,
            end_space: *end_space,
            fit: *fit,
            height: *height,
            initial_fit: *initial_fit,
            no_scrollbar: *no_scrollbar,
            grab: *grab,
            thumb: *thumb,
            thumb_shown: *thumb_shown,
            hide_at: *hide_at,
            hiding: *hiding,
            dragging: *dragging,
            viewport_path: viewport_path.clone(),
            pins: *pins,
            active_from: *active_from,
            taken: *taken,
            planned: planned.as_ref().map(|(n, plan)| (*n, Rc::clone(plan))),
            plans: *plans,
            planned_at: *planned_at,
            rewindow: *rewindow,
            cut: *cut,
        }
    }
}

crate::engine::engine_local! {
    /// Every list's state, by its id (ADR-0028, rule 4: a handle is an
    /// id): what a cold layout writes through a list (its anchor, its
    /// window, the heights it measures) is the fork's, put back after.
    [Fork(log)] static LISTS: std::cell::RefCell<ForkSlab<State>> = std::cell::RefCell::default();
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EndJump {
    Idle,
    Pending,
    Reached(u32),
}

impl EndJump {
    /// A reached jump can move again in a later pass of the same frame.
    /// The next frame uses the measured anchor.
    fn active(self) -> bool {
        match self {
            Self::Idle => false,
            Self::Pending => true,
            Self::Reached(frame) => frame == crate::reactive::frame_number(),
        }
    }
}

/// A virtual list's state: heights, anchor, window. A `Copy` handle, owned
/// by the scope it is made in (made outside any, it lives until
/// [`Self::dispose`]). Once its owner ended it is inert: it holds no rows,
/// builds none and writes nothing.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ListState(SlabId);

/// It names the list whose rows show.
impl crate::component::Choice for ListState {}

impl fmt::Debug for ListState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Quiet: a disposed list prints as one, it is no bug to print it.
        match self.peek(|s| (s.extents.len(), s.position.anchor(), s.window)) {
            Some((rows, anchor, window)) => f
                .debug_struct("ListState")
                .field("rows", &rows)
                .field("anchor", &anchor)
                .field("window", &window)
                .finish_non_exhaustive(),
            None => f.write_str("ListState(disposed)"),
        }
    }
}

impl Default for ListState {
    fn default() -> Self {
        Self::new(32.0)
    }
}

/// Pixels as units, signed (an anchor's offset).
fn signed_units(px: f64) -> f64 {
    (px * f64::from(UNITS)).round()
}

/// The rows measured since a loan, at their heights, appended only. A copy
/// is O(1): it shares the entries and keeps its own length, so a fork's
/// copy of a list's state costs nothing here however many there are. An
/// entry past a copy's length is another copy's (a rolled-back fork's),
/// cut off at its next push; a clear while another copy shares the entries
/// starts anew.
///
/// A shared allocation never grows: a copy that pushes while another
/// shares the entries writes in their spare room, or, with none, to a tail
/// of its own (`tail`, after the shared `len`). A fork's copy so costs
/// O(its pushes) and leaves the live copy's allocation as it was, whatever
/// its room (Driscoll et al. 1989: the fork appends a version, it never
/// moves the one it shares).
///
/// The shared entries are the world's that made them ([`WorldRefCell`],
/// review r18, decision 2): only a copy of that world writes into them, in
/// place or in their spare room; a check's copy of live entries writes to
/// its tail, or to entries of its own.
#[derive(Clone)]
struct Noted {
    items: Rc<crate::engine::WorldRefCell<Vec<(u64, u32)>>>,
    len: usize,
    /// Entries after the shared `len`, pushed while the shared ones had no
    /// room and another copy shared them.
    tail: Vec<(u64, u32)>,
}

impl Default for Noted {
    fn default() -> Self {
        Self {
            items: Self::fresh(),
            len: 0,
            tail: Vec::new(),
        }
    }
}

impl Noted {
    /// New entries, of the running world.
    fn fresh() -> Rc<crate::engine::WorldRefCell<Vec<(u64, u32)>>> {
        Rc::new(crate::engine::WorldRefCell::new(
            "a list's rows measured since a loan (`Noted`)",
            Vec::new(),
        ))
    }

    /// The entries, when this copy alone holds them and its world made them.
    fn alone(&mut self) -> Option<&mut Vec<(u64, u32)>> {
        Rc::get_mut(&mut self.items)
            .filter(|i| i.is_here())
            .map(crate::engine::WorldRefCell::get_mut)
    }

    fn push(&mut self, entry: (u64, u32)) {
        let len = self.len;
        if let Some(items) = Rc::get_mut(&mut self.items).filter(|i| i.is_here()) {
            // Alone: the tail, if any, joins the entries, which may grow.
            let items = items.get_mut();
            items.truncate(len);
            items.append(&mut self.tail);
            items.push(entry);
            self.len = items.len();
            return;
        }
        if self.tail.is_empty() && self.items.is_here() {
            let len = self.len;
            let grown = self.items.with_mut(|items| {
                (items.capacity() > len).then(|| {
                    items.truncate(len);
                    items.push(entry);
                    items.len()
                })
            });
            if let Some(grown) = grown {
                self.len = grown;
                return;
            }
        }
        self.tail.push(entry);
    }

    /// Empty, its room kept while no other copy shares it.
    fn clear(&mut self) {
        match self.alone() {
            Some(items) => items.clear(),
            None => self.items = Self::fresh(),
        }
        self.len = 0;
        self.tail.clear();
    }

    /// Empty, its room let go.
    fn release(&mut self) {
        self.items = Self::fresh();
        self.len = 0;
        self.tail = Vec::new();
    }

    /// The entries, in order, taken out: it is empty after. Its room goes
    /// with them while no other copy shares it (no allocation), to come
    /// back through [`Self::recycle`].
    fn take(&mut self) -> Vec<(u64, u32)> {
        let len = std::mem::take(&mut self.len);
        let mut taken = match self.alone() {
            Some(items) => {
                let mut taken = std::mem::take(items);
                taken.truncate(len);
                taken
            }
            None => {
                let taken = self.items.with(|i| i.get(..len).map(<[_]>::to_vec).unwrap_or_default());
                self.items = Self::fresh();
                taken
            }
        };
        taken.append(&mut self.tail);
        taken
    }

    /// Empty, with the room of `spent` (what [`Self::take`] gave) if it
    /// has none and no other copy shares it.
    fn recycle(&mut self, mut spent: Vec<(u64, u32)>) {
        self.len = 0;
        self.tail.clear();
        if let Some(items) = self.alone() {
            items.clear();
            if items.capacity() < spent.capacity() {
                spent.clear();
                *items = spent;
            }
        } else {
            self.items = Self::fresh();
        }
    }

    fn is_empty(&self) -> bool {
        self.len == 0 && self.tail.is_empty()
    }

    /// The entries, in order.
    fn to_vec(&self) -> Vec<(u64, u32)> {
        let mut entries = self
            .items
            .with(|i| i.get(..self.len).map(<[_]>::to_vec))
            .unwrap_or_default();
        entries.extend_from_slice(&self.tail);
        entries
    }
}

impl fmt::Debug for Noted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.to_vec()).finish()
    }
}

/// Where a reorder puts the anchor and the focused row, worked out before
/// the write that applies it ([`ListState::follow_reorder`]).
struct Follow {
    stick: Stick,
    anchor: Anchor,
    opening_row: Option<u64>,
    focus_row: FocusNow,
    selected: Option<(KeyedRow, KeyedRow)>,
}

impl Follow {
    fn apply(self, s: &mut State) {
        s.stick = self.stick;
        *s.position.anchor_mut() = self.anchor;
        s.alignment = s
            .alignment
            .zip(self.opening_row)
            .map(|(opening, row)| Alignment { row, ..opening });
        // The rows built, and those pinned, were found by position: the
        // window is decided anew, and the plan taken in again.
        forget_built(s, self.focus_row);
        s.pins.adopt_selected(self.selected);
        // The rows around the anchor may be estimates: it holds, as a row
        // scrolled to does, until the viewport shows it measured, aligned
        // as a scroll still pending asked (its bottom, say).
        if !wants_end(s) {
            let request = s.position.request();
            ask(s, request.and_then(|r| r.bottom), request.is_some_and(|r| r.centred));
        }
    }
}

/// What a reorder read its heights from, validated where it commits
/// ([`ListState::commit_reorder`]).
enum Read {
    /// A loan (`reorder_with`), and the notes it took, to recycle.
    Loan(Lent, Vec<(u64, u32)>),
    /// The list's own heights (plain `reorder`), as read, and its shape.
    Own { heights: ExtentTree, shape: u64 },
}

/// What a reorder worked the anchor and the focused row out from
/// ([`ListState::follow_reorder`]): a mapping that scrolls the list, asks
/// for its end or moves the focused row changes it, and the commit is
/// refused, the change standing.
#[derive(PartialEq)]
struct Seen {
    stick: Stick,
    position: Position,
    opening_row: Option<u64>,
    requests: u64,
    focus_row: Option<KeyedRow>,
    selected: Option<(KeyedRow, KeyedRow)>,
    window: Window,
    pinned: bool,
    to_end: EndJump,
}

/// A reorder's read set: what it validates ([`Seen`]) and the focused row
/// as found by key, taken before any call of the caller's `to`.
struct ReadSet {
    seen: Seen,
    focus: FocusNow,
    /// The window's focused node `focus` was worked out from: state of the
    /// window's, not the list's, so validated beside [`Seen`] (a `to` that
    /// moves focus refuses the reorder).
    focused: Option<crate::focus::FocusId>,
}

impl Seen {
    fn of(s: &State) -> Self {
        Self {
            stick: s.stick,
            position: s.position,
            opening_row: s.alignment.map(|a| a.row),
            requests: s.requests,
            focus_row: s.pins.focus_row(),
            selected: s.pins.selected(),
            window: s.window,
            pinned: s.pinned,
            to_end: s.to_end,
        }
    }
}

/// `row` was measured at `height` (units): heights lent lack it.
fn measure_row(s: &mut State, row: u64, height: u32) -> bool {
    let previous = s.extents.measured_height(row);
    if previous == Some(height) || row >= s.extents.len() {
        return false;
    }
    s.height_changes.published.before_row(&s.extents, row, previous);
    if let Some(coords) = &mut s.coordinates {
        coords.heights.before_row(&s.extents, row, previous);
    }
    s.extents.set(row, height);
    s.height_changes.revision = s.height_changes.revision.wrapping_add(1);
    if s.lent.is_some() {
        s.since_lent.push((row, height));
    }
    true
}

/// A structural operation can return the identical root (including a cancelled sort).
/// Only a changed root advances the publication or detaches the last window's geometry.
fn record_height_structure(s: &mut State, before: &ExtentTree) {
    if !before.same(&s.extents) {
        s.height_changes.published.freeze(before);
        if let Some(coords) = &mut s.coordinates {
            coords.heights.freeze(before);
        }
        s.height_changes.revision = s.height_changes.revision.wrapping_add(1);
    }
}

/// Which row is where changed: heights lent no longer match.
fn reshaped(s: &mut State) {
    s.shape = s.shape.wrapping_add(1);
}

/// Ask for a scroll, in place of any asked before.
fn ask(s: &mut State, bottom: Option<f32>, centred: bool) {
    s.requests = s.requests.wrapping_add(1);
    s.position = Position::Asked(Request {
        target: s.position.anchor(),
        bottom,
        centred,
    });
}

/// The viewport's height as last laid out (a first guess before that).
fn viewport_height(s: &State) -> f32 {
    match s.viewport.1 {
        h if h > 0.0 => h,
        _ => FIRST_VIEWPORT,
    }
}

/// The rows' extent and the end space, in units.
fn total(s: &State, ext: &ExtentTree) -> u64 {
    ext.extent().saturating_add(s.end_space.units())
}

/// Jumps choose a new place. Releasing a hold instead keeps the room
/// supporting the existing presented anchor.
fn replace_stick(s: &mut State, stick: Stick) {
    s.near_end = None;
    s.stick = stick;
    s.end_space = s.end_space.without_hold();
}

/// Resolve the placement against measured data before selecting a new
/// window. A free reader may consume the previous hold by moving up, or
/// by letting incoming content fill it. The old room bounds that movement.
fn resolve_space(s: &mut State) -> bool {
    let previous = s.end_space;
    let vp = viewport_height(s);
    let next = match s.stick {
        Stick::Row {
            row, hold, then_end, ..
        } => {
            let Some(room) = s.stick.space(&s.extents, vp) else {
                return false;
            };
            if room == EndSpace::Natural && hold == Hold::WhileGrowing && then_end && s.extents.is_measured(row) {
                s.stick = Stick::End;
            }
            room
        }
        Stick::Free if matches!(previous, EndSpace::Held(_)) && !s.extents.is_empty() => {
            let top = top_units_at(s, &s.extents, s.position.anchor());
            EndSpace::at(top, u64::from(units(vp)), s.extents.extent())
        }
        _ => previous.without_hold(),
    };
    s.end_space = next;
    previous.units() != next.units()
}

/// Whether the view is to show the end, wherever the rows' measured
/// heights put it.
fn wants_end(s: &State) -> bool {
    wants_end_for(s, &s.extents)
}

fn wants_end_for(s: &State, ext: &ExtentTree) -> bool {
    s.to_end.active()
        || (s.stick == Stick::End
            && s.near_end
                .is_none_or(|previous| total(s, ext).saturating_sub(u64::from(units(viewport_height(s)))) > previous))
}

/// Release the placed offset and the prepared rows. The measured room
/// still determines the open layer's geometry.
fn end_alignment(s: &mut State) -> bool {
    let prepared = prepared_rows(s);
    s.alignment = None;
    if let Some(aligned) = &mut s.aligned {
        aligned.rev = None;
    }
    prepared
        .iter()
        .any(|r| r.start < r.end && (r.start < s.window.first || r.end > s.window.last))
}

/// The reader's scroll its handle took in, `added` pixels down, laid on the
/// anchor ([`ListState::poke`]): on the bottom asked for, or the anchor's
/// offset, while a jump waits to be shown; on the anchor's offset, its row
/// (and key) kept, otherwise; and a list held at its end scrolled up from
/// it is let go of it there.
fn absorb(s: &mut State, added: f32) {
    if added == 0.0 {
        return;
    }
    let at_end = wants_end(s);
    if !at_end {
        s.stick = Stick::Free;
        s.near_end = None;
    }
    if !at_end && let Position::Asked(r) = &mut s.position {
        match &mut r.bottom {
            Some(b) => *b += added,
            None => r.target.offset += added,
        }
        return;
    }
    if !at_end {
        s.position.anchor_mut().offset += added;
        return;
    }
    if added > 0.0 {
        // Held at its end, pushed on past it: still at its end.
        return;
    }
    let room = top_units_at(s, &s.extents, s.position.anchor());
    let up = crate::convert::f64_to_u64(signed_units(f64::from(-added)));
    let (row, into) = s.extents.row_at(room.saturating_sub(up));
    s.pinned = false;
    s.near_end = None;
    s.stick = Stick::Free;
    s.to_end = EndJump::Idle;
    *s.position.anchor_mut() = Anchor {
        row,
        key: None,
        offset: crate::convert::f64_to_f32(pixels(into)),
    };
}

/// The viewport's top in units with the anchor at `a`, within the extent.
fn top_units_at(s: &State, ext: &ExtentTree, a: Anchor) -> u64 {
    top_for(s, ext, a, s.stick)
}

fn top_for(s: &State, ext: &ExtentTree, a: Anchor, stick: Stick) -> u64 {
    let len = ext.len();
    if len == 0 {
        return 0;
    }
    let vp = u64::from(units(viewport_height(s)));
    let room = total(s, ext).saturating_sub(vp);
    if wants_end_for(s, ext) {
        return room;
    }
    if let Some(target) = stick.target(ext, vp) {
        return target;
    }
    let row = a.row.min(len.saturating_sub(1));
    let base = crate::convert::u64_to_f64(ext.offset_of(row));
    let offset = request_offset(s.position.request(), ext, a, row, vp);
    let top = (base + offset).max(0.0);
    crate::convert::f64_to_u64(top).min(room)
}

/// A request's offset from its anchor row, in extent units.
fn request_offset(request: Option<Request>, ext: &ExtentTree, a: Anchor, row: u64, vp: u64) -> f64 {
    match request.and_then(|r| r.bottom) {
        Some(above) => {
            let height = crate::convert::u64_to_f64(u64::from(ext.height(row).unwrap_or(0)));
            height - crate::convert::u64_to_f64(vp) + signed_units(f64::from(above))
        }
        None if request.is_some_and(|r| r.centred) => {
            let height = f64::from(ext.height(row).unwrap_or_else(|| ext.estimate()));
            (height - crate::convert::u64_to_f64(vp)) / 2.0 + signed_units(f64::from(a.offset))
        }
        None => signed_units(f64::from(a.offset)),
    }
}

/// The window over heights `ext`, the anchor at `anchor`, the compositor
/// able to scroll `reach` pixels before the next commit shows
/// ([`ListState::compute`]).
fn compute_at(s: &State, ext: &ExtentTree, anchor: Anchor, reach: f32, stick: Stick) -> Span {
    #[cfg(test)]
    if let Some(span) = walk_probe::record(|| choose_at(s, ext, anchor, reach, stick)) {
        return span;
    }
    choose_at(s, ext, anchor, reach, stick)
}

/// D458's probe (tests): each window computation's runs walked, retired
/// instructions, and whether the row budget bound (the slow path).
#[cfg(test)]
pub(crate) mod walk_probe {
    use std::cell::{Cell, RefCell};

    /// One window computation: runs walked, tree entries looked at,
    /// instructions, budget bound.
    pub(crate) type Sample = (u64, u64, Option<u64>, bool);

    crate::engine::engine_local! {
        [Shared("a test's recording of window computations (D458 probe)")]
        static SAMPLES: RefCell<Option<Vec<Sample>>> = const { RefCell::new(None) };
        [Shared("set by the slow path while a window computation is recorded")]
        pub(super) static BOUND: Cell<bool> = const { Cell::new(false) };
    }

    /// Record from now on (drops what was recorded).
    pub(crate) fn start() {
        SAMPLES.with_borrow_mut(|s| *s = Some(Vec::new()));
    }

    /// What was recorded; stops recording.
    pub(crate) fn take() -> Vec<Sample> {
        SAMPLES.with_borrow_mut(Option::take).unwrap_or_default()
    }

    /// Run `f` under the recorder when recording (`None` otherwise).
    pub(super) fn record(f: impl FnOnce() -> super::Span) -> Option<super::Span> {
        if SAMPLES.with_borrow_mut(|s| s.is_none()) {
            return None;
        }
        BOUND.with(|b| b.set(false));
        let walked = super::WALK.with(Cell::get);
        let entries = crate::sum_tree::visits();
        let mut counter = crate::instructions::Instructions::start().ok();
        let _ = counter.as_mut().and_then(crate::instructions::Instructions::read);
        let before = counter.as_mut().and_then(crate::instructions::Instructions::read);
        let span = f();
        let after = counter.as_mut().and_then(crate::instructions::Instructions::read);
        let runs = super::WALK.with(Cell::get).saturating_sub(walked);
        let entries = crate::sum_tree::visits().saturating_sub(entries);
        let instructions = before.zip(after).map(|(b, a)| a.saturating_sub(b));
        let bound = BOUND.with(Cell::get);
        SAMPLES.with_borrow_mut(|s| {
            if let Some(s) = s {
                s.push((runs, entries, instructions, bound));
            }
        });
        Some(span)
    }
}

/// [`compute_at`] itself.
fn choose_at(s: &State, ext: &ExtentTree, anchor: Anchor, reach: f32, stick: Stick) -> Span {
    let len = ext.len();
    if len == 0 {
        return Span::default();
    }
    let vp_px = viewport_height(s);
    let vp = u64::from(units(vp_px));
    let rows_end = ext.extent();
    let top = top_for(s, ext, anchor, stick);
    // D455 5: built besides what the geometry chooses, when they place the
    // top (an end jump places it at the end, not at its target).
    let forced = [
        s.position
            .request()
            .filter(|_| !wants_end_for(s, ext))
            .map(|_| anchor.row),
        match stick {
            Stick::Row { row, .. } => Some(row),
            Stick::Free | Stick::End => None,
        },
    ];
    // `planned`: `w` is the planner's span, which covers the viewport by
    // construction; one that holds no more than V and the margin allowance
    // rows already fits, so the viewport's two seeks are skipped.
    let choose = |w: Window, viewport_top: u64, margin: bool, planned: bool| {
        #[cfg(test)]
        let margin = margin || broken(Broken::ZeroMarginBuilds);
        let margins = (margin || reach < 0.0, margin || reach > 0.0);
        let inside = |row: Option<u64>| row.is_none_or(|r| r >= len || (w.first..w.last).contains(&r));
        if planned
            && margins.0
            && margins.1
            && inside(forced[0])
            && inside(forced[1])
            && w.last.saturating_sub(w.first)
                <= visible_row_budget(Visible::height(s), s.row_budget.scale).min(MARGIN_ROWS)
        {
            return Span {
                window: w,
                gaps: Vec::new(),
                unbuilt: false,
            };
        }
        let seen = Visible::at(s, ext, viewport_top);
        select(s, ext, w, seen, margins, forced)
    };
    let over = u64::from(units(s.prefetch.unwrap_or(vp_px)));
    if let Some((mut window, _)) = s.alignment.and_then(|a| a.extension)
        && window.last <= len
    {
        if s.windowed {
            window.local = crate::convert::f64_to_f32(pixels(top.saturating_sub(ext.offset_of(window.first))));
        }
        return choose(window, top, true, false);
    }
    if let Some(mut aligned) = s.aligned.filter(|a| a.rev == Some(s.requests))
        && aligned.window.last <= len
    {
        if s.windowed {
            // Alignment holds the measured part's offset from its row.
            // Recover the viewport in whatever coordinate band is used
            // after measuring or extending the window.
            let relative = extent_delta(ext, aligned.window.first, aligned.part.row);
            aligned.window.local = list_pixels(relative) + aligned.part.offset;
        }
        let part = aligned.part;
        let viewport_top = ext
            .offset_of(part.row)
            .saturating_add_signed(crate::convert::f64_to_i64(signed_units(f64::from(part.offset))));
        return choose(aligned.window, viewport_top, true, false);
    }
    let open_margin = if s.alignment.is_some() {
        over.max(vp).saturating_add(u64::from(ext.estimate()))
    } else {
        over
    };
    let up = u64::from(units((-reach).max(0.0)));
    let down = u64::from(units(reach.max(0.0)));
    let range = |start: u64, end: u64| {
        // The leading edge includes the zero-height rows at it.
        let first = ext.first_reaching(start).min(len.saturating_sub(1));
        let last = if end >= rows_end {
            len
        } else {
            ext.row_at(end).0.saturating_add(1).min(len)
        };
        (first, last)
    };
    let span = |above: u64, below: u64| range(top.saturating_sub(above), top.saturating_add(vp).saturating_add(below));
    let (need_first, need_last) = span((over / 2).saturating_add(up), (over / 2).saturating_add(down));
    let w = s.window;
    let row = s.alignment.map_or(anchor.row, |a| a.row).min(len.saturating_sub(1));
    let need_open_window = s.alignment.is_some_and(|a| {
        !(a.prepared.first..a.prepared.last).contains(&row)
            && s.planned.as_ref().is_none_or(|(_, p)| p.rev != s.requests)
    });
    let (first, last) = if !need_open_window
        && w.first < w.last
        && w.last <= len
        && w.first <= need_first
        && w.last >= need_last
        && (s.alignment.is_none() || (w.first..w.last).contains(&row))
    {
        (w.first, w.last)
    } else if s.alignment.is_some() {
        // Keep the same opening budget at the ends by using the spare
        // margin on the side that still has rows.
        let size = open_margin
            .saturating_mul(2)
            .saturating_add(vp)
            .saturating_add(up)
            .saturating_add(down);
        let start = top
            .saturating_sub(open_margin.saturating_add(up))
            .min(rows_end.saturating_sub(size));
        let (first, last) = range(start, start.saturating_add(size));
        // The 1 px opening budget also applies when prior measurement
        // put a run of zero-height rows at the same extent coordinate.
        let max_rows = size
            .saturating_sub(u64::from(ext.estimate()).saturating_mul(2))
            .div_ceil(u64::from(units(1.0)))
            .saturating_add(1);
        (
            first.min(row).max(row.saturating_sub(max_rows)),
            last.max(row.saturating_add(1))
                .min(row.saturating_add(max_rows).saturating_add(1)),
        )
    } else {
        span(open_margin.saturating_add(up), open_margin.saturating_add(down))
    };
    let origin = ext.offset_of(first);
    let margin = s.prefetch != Some(0.0) || s.alignment.is_some();
    choose(
        Window {
            first,
            last,
            local: crate::convert::f64_to_f32(pixels(top.saturating_sub(origin))),
            top: 0,
        },
        top,
        margin,
        s.alignment.is_none(),
    )
}

/// The viewport the rows are chosen for (D455 1), at its top `top`: the
/// rows reaching into it from the top as the pixel planner reaches them,
/// `first..last` (`last` past the row its bottom edge falls on, as the
/// planner's span ends), the edge in units, and the visible budget V at the
/// scale this placement reads (D455 7). `edge..last` are the planner's edge
/// rows, those starting on the bottom edge: they show nothing (D459).
#[derive(Clone, Copy)]
struct Visible {
    top: u64,
    end: u64,
    first: u64,
    edge: u64,
    last: u64,
    budget: u64,
}

impl Visible {
    /// The viewport height the rows are chosen for. Before opening, a
    /// dormant popup can have a measured zero-height viewport and a
    /// provisional preparation margin. Its rows are outside the viewport
    /// and spend the margin allowance.
    fn height(s: &State) -> f32 {
        if s.viewport_path.is_some() {
            s.viewport.1
        } else {
            viewport_height(s)
        }
    }

    fn at(s: &State, ext: &ExtentTree, top: u64) -> Self {
        #[cfg(test)]
        SEEKS.with(|c| c.set(c.get().saturating_add(1)));
        let height = Self::height(s);
        let end = top.saturating_add(u64::from(units(height)));
        let len = ext.len();
        let first = ext.first_reaching(top);
        let last = if end >= ext.extent() {
            len
        } else {
            ext.row_at(end).0.saturating_add(1).min(len)
        }
        .max(first);
        // The first row reaching past the edge: one it falls inside shows,
        // a row starting on it (zero-height ones included) does not.
        let reaching = ext.first_reaching(end).clamp(first, last);
        let edge = if reaching < last && ext.offset_of(reaching) < end {
            reaching.saturating_add(1)
        } else {
            reaching
        };
        Self {
            top,
            end,
            first,
            edge,
            last,
            budget: visible_row_budget(height, s.row_budget.scale),
        }
    }
}

/// The rows window `w` (the pixel planner's span) builds, chosen from
/// geometry alone (D455 1-5): every visible row at least one device pixel
/// tall, then the visible rows below it from the top until V is spent, and
/// on each side the planner's rows nearest the viewport, at most
/// [`MARGIN_ROWS`], none at a margin of 0 (`margins`); the `forced` rows
/// besides (the asked target, the `Stick::Row` row). Whether rows were
/// built before plays no part (D457 2): an opening holds its rows through
/// its prepared-window pins.
///
/// One edge rule (D457 1, D459): the viewport's rows are the planner's,
/// `seen.first..seen.last`. Those starting on the bottom edge (zero-height
/// rows there and the row starting there) show nothing and spend no V:
/// they head the side below, first of its [`MARGIN_ROWS`], and are all of
/// it at a margin of 0. The fast path keeps the planner's span when that
/// fits, the slow path cuts the same rows by the same budgets.
///
/// Fast path: the planner's counts against the budgets, two compares a side
/// and no seek; every ordinary list keeps the planner's span as it was.
fn select(
    s: &State,
    ext: &ExtentTree,
    mut w: Window,
    seen: Visible,
    margins: (bool, bool),
    forced: [Option<u64>; 2],
) -> Span {
    let len = ext.len();
    let (b, c) = (seen.first, seen.last);
    // D459: the edge rows `e..c` spend no V and head the side below.
    #[cfg(test)]
    let e = if broken(Broken::EdgeSpendsV) { c } else { seen.edge };
    #[cfg(not(test))]
    let e = seen.edge;
    let cap = |(from, to): (u64, u64)| {
        #[cfg(test)]
        if broken(Broken::KeptRows) && s.window.first <= from && to <= s.window.last {
            return MARGIN_ROWS.saturating_mul(2);
        }
        let _ = (from, to);
        MARGIN_ROWS
    };
    let side = |(from, to): (u64, u64), on: bool| {
        let n = to.saturating_sub(from);
        (on || n == 0) && n <= cap((from, to))
    };
    let built = |row: Option<u64>| row.is_none_or(|r| r >= len || (w.first..w.last).contains(&r));
    // The side below: the edge rows, then the margin's (none at a margin
    // of 0: the planner's span ends with the edge rows).
    let below = w.last.saturating_sub(e) <= cap((e, w.last)) && (margins.1 || w.last == c);
    if w.first <= b
        && c <= w.last
        && e.saturating_sub(b) <= seen.budget
        && side((w.first, b), margins.0)
        && below
        && built(forced[0])
        && built(forced[1])
    {
        return Span {
            window: w,
            gaps: Vec::new(),
            unbuilt: false,
        };
    }
    #[cfg(test)]
    walk_probe::BOUND.with(|b| b.set(true));
    let scale = s.row_budget.scale;
    let mut segments: Vec<std::ops::Range<u64>> = Vec::new();
    let first = if margins.0 {
        w.first.min(b).max(b.saturating_sub(cap((w.first, b))))
    } else {
        b
    };
    let mut unbuilt = margins.0 && sub_pixel(ext, w.first.min(first), first, scale);
    add_segment(&mut segments, first..b);
    unbuilt |= visible_rows(ext, seen, e, scale, &mut segments);
    #[cfg(test)]
    if broken(Broken::ContiguousCut) || broken(Broken::FromAnchor) {
        segments.retain(|r| r.end <= b);
        let a = s.position.anchor().row;
        let visible = if broken(Broken::FromAnchor) && (b..c).contains(&a) {
            a.saturating_add(1).saturating_sub(seen.budget).max(b)..a.saturating_add(1)
        } else {
            b..b.saturating_add(seen.budget).min(c)
        };
        add_segment(&mut segments, visible);
    }
    let last = if margins.1 { w.last.max(c) } else { c }.min(e.saturating_add(cap((e, w.last))));
    unbuilt |= last < c || (margins.1 && sub_pixel(ext, last, w.last.max(last), scale));
    add_segment(&mut segments, e..last);
    for row in forced.into_iter().flatten().filter(|&r| r < len) {
        segments.push(row..row.saturating_add(1));
    }
    segments.sort_unstable_by_key(|r| r.start);
    let mut merged: Vec<std::ops::Range<u64>> = Vec::with_capacity(segments.len());
    for r in segments {
        match merged.last_mut() {
            Some(m) if r.start <= m.end => m.end = m.end.max(r.end),
            _ => merged.push(r),
        }
    }
    // D455 2: rows the budget leaves unbuilt at the viewport's bottom, with
    // no row built below them, stay covered by a gap to the visible end, so
    // the scroll position never clamps to the rows built.
    if merged.last().is_some_and(|m| m.end < c) {
        merged.push(c..c);
    }
    let (first, last) = match (merged.first(), merged.last()) {
        (Some(head), Some(tail)) => (head.start, tail.end),
        _ => (b.min(len), b.min(len)),
    };
    let gaps = merged
        .iter()
        .zip(merged.iter().skip(1))
        .map(|(a, z)| Gap {
            first: a.end,
            last: z.start,
            extent: ext.offset_of(z.start).saturating_sub(ext.offset_of(a.end)),
        })
        .collect();
    if first != w.first {
        w.local = list_pixels(offset_delta(ext.offset_of(first), seen.top));
    }
    w.first = first;
    w.last = last;
    Span {
        window: w,
        gaps,
        unbuilt,
    }
}

/// Debug builds: the list `source` declared left rows below one device
/// pixel unbuilt (D455 9). Named at its declaration, as a row fault is.
#[cfg(debug_assertions)]
fn budget_fault(source: Option<crate::access::RowSource>, path: &crate::geometry::NodePath) {
    const REASON: &str = "list-window-row-budget";
    let Some(source) = source else {
        eprintln!("gui: {REASON}: a virtual list at {path:?} left rows below one device pixel unbuilt");
        crate::field::fault(REASON, "virtual list", "layout");
        return;
    };
    eprintln!(
        "gui: {REASON}: list `{}` at {} left rows below one device pixel unbuilt; filter them in the source or use list::View",
        source.list, source.site
    );
    crate::field::row_role_fault(crate::access::RowFault {
        list: source.list,
        component: source.component,
        site: source.site,
        reason: REASON,
    });
}

/// Append `r` to sorted `segments`, joining the last when they touch.
fn add_segment(segments: &mut Vec<std::ops::Range<u64>>, r: std::ops::Range<u64>) {
    if r.is_empty() {
        return;
    }
    match segments.last_mut() {
        Some(last) if last.end == r.start => last.end = r.end,
        _ => segments.push(r),
    }
}

/// Whether rows `from..to`, left unbuilt by a margin's allowance, average
/// below one device pixel: the misuse the debug fault names (D455 9), not a
/// margin of ordinary rows longer than the allowance.
fn sub_pixel(ext: &ExtentTree, from: u64, to: u64, scale: f32) -> bool {
    let rows = to.saturating_sub(from);
    if rows == 0 {
        return false;
    }
    let extent = ext.offset_of(to).saturating_sub(ext.offset_of(from));
    crate::convert::u64_to_f64(extent) * f64::from(scale) < crate::convert::u64_to_f64(rows) * f64::from(UNITS)
}

/// The fewest units [`device_tall`] accepts at `scale` (`u32::MAX`: none).
fn tall_units(scale: f32) -> u32 {
    if scale.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        return u32::MAX;
    }
    let mut h = crate::convert::f32_to_u32((UNITS / scale).ceil());
    // The division rounds; settle on the exact threshold.
    while h > 0 && device_tall(h.saturating_sub(1), scale) {
        h = h.saturating_sub(1);
    }
    while h < u32::MAX && !device_tall(h, scale) {
        h = h.saturating_add(1);
    }
    h
}

/// D455 2: the viewport's rows that show, `seen.first..edge` (the planner's,
/// D457 1, short of the rows starting on the bottom edge, D459): every row
/// at least one device pixel tall (these always fit V), then the others in
/// index order from the top until V is spent. Appends what it builds to
/// `segments`; returns whether a row was left unbuilt.
///
/// D458: the tall runs are found through the tree, which skips a subtree
/// with no tall row, and the short rows between them are taken as ranges,
/// so a choice costs O(k log n) for the k tall runs in view (k is at most
/// the viewport's device pixels), not a pass over every short run.
fn visible_rows(
    ext: &ExtentTree,
    seen: Visible,
    edge: u64,
    scale: f32,
    segments: &mut Vec<std::ops::Range<u64>>,
) -> bool {
    let (b, c) = (seen.first, edge);
    // The rows each tall run shows: those starting above the edge.
    let mut talls: Vec<std::ops::Range<u64>> = Vec::new();
    let mut tall = 0_u64;
    for (first, n, height) in ext.tall_runs(b, c, tall_units(scale)) {
        #[cfg(test)]
        WALK.with(|w| w.set(w.get().saturating_add(1)));
        let y = ext.offset_of(first);
        let shown = seen.end.saturating_sub(y).div_ceil(u64::from(height.max(1))).min(n);
        if shown > 0 {
            talls.push(first..first.saturating_add(shown));
            tall = tall.saturating_add(shown);
        }
        if shown < n {
            // The rest start at or below the edge: none of the later runs shows.
            break;
        }
    }
    let mut spare = seen.budget.saturating_sub(tall);
    let mut left = false;
    let mut at = b;
    // The short rows before each tall run, then those after the last.
    for run in talls.into_iter().map(Some).chain(std::iter::once(None)) {
        #[cfg(test)]
        WALK.with(|w| w.set(w.get().saturating_add(1)));
        let to = run.as_ref().map_or(c, |r| r.start);
        let n = to.saturating_sub(at);
        let take = n.min(spare);
        spare = spare.saturating_sub(take);
        left |= take < n;
        add_segment(segments, at..at.saturating_add(take));
        if let Some(run) = run {
            at = run.end;
            add_segment(segments, run);
        }
    }
    left
}

/// The rows pinned outside window `w`, in data order, each once. Keep the
/// focused row and its neighbours, the active row, the rows from the first
/// text selected to the last (a selection is copied, and extended, through
/// all of them), and any outgoing rows still held by an opening.
/// A pinned row in a gap of the window is built as a pin (D455 5).
fn pin_rows(
    focus: Option<u64>,
    active: Option<u64>,
    around: u64,
    selected: Option<(u64, u64)>,
    w: Segments<'_>,
    rows: u64,
    prepared: [std::ops::Range<u64>; 2],
) -> Vec<u64> {
    let neighbours = focus
        .into_iter()
        .flat_map(|row| row.saturating_sub(around)..row.saturating_add(around).saturating_add(1).min(rows));
    let mut pins: Vec<u64> = focus
        .into_iter()
        .chain(neighbours)
        .chain(active.filter(|&r| r < rows))
        .chain(selected.into_iter().flat_map(|(a, b)| a..b.saturating_add(1).min(rows)))
        // Keep outgoing prepared keys mounted outside the rows built, in a
        // gap too (D457 2): an opening holds its rows until it settles.
        .chain(prepared.into_iter().flat_map(|r| r.start..r.end.min(rows)))
        .filter(|&r| !w.contains(r))
        .collect();
    pins.sort_unstable();
    pins.dedup();
    pins
}

/// The row of a window's rows `rows` whose key is `k` among `keys`, or
/// among the rows `pins` holds.
fn row_keyed(rows: Segments<'_>, keys: &[ElementKey], pins: &[(u64, ElementKey)], k: ElementKey) -> Option<u64> {
    keys.iter()
        .position(|key| *key == k)
        .and_then(|j| rows.row(j))
        .or_else(|| pins.iter().find(|(_, key)| *key == k).map(|(r, _)| *r))
}

/// The row, and its key, of the container's child `j` when `built` built
/// window `w`: the pinned rows before the window, the window's rows and
/// the spacers of its gaps (no row), the pinned rows after it (and nothing
/// for the room below them). By place, so two rows sharing a key stay two.
fn row_of_child(w: Window, built: &Built, j: usize) -> Option<KeyedRow> {
    let before = built.pins_before.min(built.pins.len());
    let Some(i) = j.checked_sub(before) else {
        return built.pins.get(j).copied();
    };
    let children = built.keys.len().saturating_add(built.gaps.len());
    if i < children {
        return match built.segments(w).child(i)? {
            Child::Row(index, row) => built.keys.get(index).map(|&k| (row, k)),
            Child::Gap(_) => None,
        };
    }
    let after = i.saturating_sub(children).saturating_add(before);
    built.pins.get(after).copied()
}

/// Find the visible row in the geometry the scroll offset was applied to.
/// Restore height changes in the prefix while retaining the actual gaps
/// and the sizes of rows being laid out for the first time.
fn layout_anchor(s: &State, children: &[crate::scroll::ScrollChild], y: f32, padding: f32) -> Option<Anchor> {
    let mut previous_shift = if let Some(coords) = &s.coordinates {
        let first = children.first()?.bounds.y;
        let previous = padding + list_pixels(coords.pivot.at(&coords.heights.tree(&s.extents), s.window.first));
        if y < previous {
            // A compositor scroll can reveal space before the old window.
            // Keep the delta already absorbed by poke so the plan covers it.
            return None;
        }
        previous - first
    } else {
        0.0
    };
    // D455 5: the first row built at least one device pixel tall in view,
    // else the first built at the top, so plan, anchor, plan is a fixed point.
    let scale = s.row_budget.scale;
    let end = y + s.viewport.1;
    let (mut at_top, mut last) = (None, None);
    for (child, slot) in children.iter().zip(s.built.segments(s.window).each_child()) {
        let Child::Row(i, row) = slot else { continue };
        let height = if s.windowed {
            list_pixels(i64::from(units(child.bounds.height)))
        } else {
            child.bounds.height
        };
        let previous_height = s
            .extents
            .measured_height(row)
            .filter(|&old| old != units(height))
            .map_or(height, |old| crate::convert::f64_to_f32(pixels(u64::from(old))));
        let top = child.bounds.y + previous_shift;
        let anchor = Anchor {
            row,
            key: s.built.keys.get(i).copied(),
            offset: (y - top).max(0.0),
        };
        if top + previous_height > y && top < end && device_tall(units(previous_height), scale) {
            // A tall row below sub-pixel rows at the top holds the view
            // from below it: a negative offset.
            return Some(Anchor {
                offset: y - top,
                ..anchor
            });
        }
        if at_top.is_none() && top + previous_height >= y {
            at_top = Some(anchor);
        }
        last = Some(anchor);
        previous_shift += previous_height - height;
    }
    at_top.or(last)
}

/// The final placement uses this pass's actual boxes. Earlier measurement
/// uses the old prefix to compensate for resizes; that prefix cannot say
/// where a request ultimately landed. The anchor is chosen as
/// [`layout_anchor`] chooses it (D455 5).
fn applied_anchor(s: &State, children: &[crate::scroll::ScrollChild], y: f32) -> Option<Anchor> {
    if s.extents.is_empty() {
        return Some(Anchor::default());
    }
    let scale = s.row_budget.scale;
    let end = y + s.viewport.1;
    let (mut at_top, mut last) = (None, None);
    let mut hit = None;
    for (child, slot) in children.iter().zip(s.built.segments(s.window).each_child()) {
        let Child::Row(i, row) = slot else { continue };
        if child.bounds.bottom() > y && child.bounds.y < end && device_tall(units(child.bounds.height), scale) {
            hit = Some((i, row, child));
            break;
        }
        if at_top.is_none() && child.bounds.bottom() >= y {
            at_top = Some((i, row, child));
        }
        last = Some((i, row, child));
    }
    // End space may put the top beyond every row.
    let (i, row, child) = hit
        .or(at_top)
        .or_else(|| last.filter(|_| s.window.last == s.extents.len()))?;
    let key = *s.built.keys.get(i)?;
    if s.windowed && child.key != Some(key) {
        return None;
    }
    Some(Anchor {
        row,
        key: Some(key),
        offset: y - child.bounds.y,
    })
}

/// What a layout found, measured into the state ([`ListState::laid_out`]).
enum Measured {
    /// Focus left the row kept built for it: the list renders again.
    Unpinned,
    /// The window laid out, the scroll asked for when it was, which of the
    /// container's children are the window's rows, and whether focus moved
    /// to another row (the rows pinned for it are built next).
    Rows {
        w: Window,
        revision: u64,
        rows: std::ops::Range<usize>,
        refocused: bool,
    },
}

/// A thumb's top and height in its viewport.
type Thumb = (f32, f32);

/// What a layout settled once its rows were measured
/// ([`ListState::laid_out`]): read in one step, applied outside it.
struct Settled {
    space_changed: bool,
    /// The thumb's signal and where it goes.
    thumb: Option<(Signal<Option<Thumb>>, Option<Thumb>)>,
    /// A list sized by its rows: its height's signal and that height.
    fit: Option<(Signal<Option<f32>>, f32, f32)>,
    at_end: bool,
    wants_end: bool,
    hold_end: Option<EndHold>,
    /// The window that shows the viewport.
    next: Window,
    /// Its rows built differ from those built in the same span (D455 4).
    regapped: bool,
}

/// The thumb's top and height over a viewport `viewport` tall whose top is
/// `local` pixels below the first row built, as a scroll container places
/// its own; `None` when every row fits.
fn thumb_geometry(s: &State, local: f32, viewport: f32) -> Option<(f32, f32)> {
    let total = total(s, &s.extents);
    let vp = u64::from(units(viewport));
    (viewport > 0.0 && total > vp.saturating_add(32)).then(|| {
        let height = thumb_height(viewport, pixels(total));
        let room = total.saturating_sub(vp);
        let local = i64::from(units(local)).saturating_sub(s.window.top);
        let top = s
            .extents
            .offset_of(s.window.first)
            .saturating_add_signed(local)
            .min(room);
        let fraction = if room == 0 {
            0.0
        } else {
            crate::convert::u64_to_f64(top) / crate::convert::u64_to_f64(room)
        };
        let travel = (viewport - height - 2.0 * THUMB_INSET).max(0.0);
        (THUMB_INSET + crate::convert::f64_to_f32(fraction) * travel, height)
    })
}

/// Set `signal` to `value`; whether it changed (the frame is laid out
/// again to show it).
fn set_changed<T: Clone + PartialEq + 'static>(signal: Signal<T>, value: T) -> bool {
    use crate::reactive::LayoutFeedback;
    let changed = signal.with_untracked(|v| *v != value);
    if LayoutFeedback::can_relayout() {
        if changed {
            signal.set(value);
        }
    } else if changed || LayoutFeedback::holds() {
        // An earlier round of the frame may hold another value: the last one
        // held wins, also when it is the one shown now.
        LayoutFeedback::defer(Box::new(move || {
            if signal.is_alive() {
                signal.set(value);
            }
        }));
    }
    changed
}

impl ListState {
    /// A list whose rows are about `estimate` pixels tall until measured.
    #[must_use]
    pub fn new(estimate: f32) -> Self {
        let scroll = ScrollHandle::new();
        let state = State {
            version: detached(|| Signal::labeled("virtual list", 0)),
            extents: ExtentTree::new(0, units(estimate)),
            height_changes: Default::default(),
            shape: 0,
            lent: None,
            holder: None,
            waiting: Rc::default(),
            since_lent: Noted::default(),
            position: Position::Held(Anchor::default()),
            requests: 0,
            alignment: None,
            aligned: None,
            alignment_overlays: (None, None),
            window: Window::default(),
            windowed: false,
            coordinates: None,
            built: Rc::default(),
            viewport: (0.0, 0.0),
            row_budget: RowBudget {
                scale: 1.0,
                source: None,
                #[cfg(debug_assertions)]
                raised: false,
            },
            evict_due: false,
            top: 0.0,
            scroll,
            prefetch: None,
            outputs: Outputs::new(),
            stick: Stick::Free,
            follow: false,
            within: crate::scroll::DEFAULT_END_TOLERANCE,
            settled_end: None,
            near_end: None,
            pinned: false,
            to_end: EndJump::Idle,
            end_space: EndSpace::Natural,
            fit: None,
            height: detached(|| Signal::labeled("virtual list height", None)),
            initial_fit: 0.0,
            no_scrollbar: detached(|| Signal::labeled("virtual list no scrollbar", false)),
            grab: 0.0,
            thumb: detached(|| Signal::labeled("virtual list thumb", None)),
            thumb_shown: detached(|| Signal::labeled("virtual list thumb shown", false)),
            hide_at: std::time::Duration::ZERO,
            hiding: false,
            dragging: false,
            pins: pins::Pins::default(),
            active_from: detached(crate::Holder::new),
            viewport_path: None,
            taken: None,
            planned: None,
            plans: 0,
            planned_at: 0,
            rewindow: false,
            cut: None,
        };
        let me = Self(crate::engine::allocate(&LISTS, state));
        scroll.set_owner(me);
        scroll.on_layout_built(move |l, built| me.laid_out(scroll, l, built));
        scroll.on_built(move |built| me.take(built).unwrap_or(false));
        scroll.on_reveal(move |k| me.reveal(k));
        // The reader scrolled it, moved or held against an edge (which lays
        // nothing out again): the thumb shows.
        scroll.on_wheel(move || me.show_thumb());
        crate::engine::owned_by_scope(move || me.dispose());
        me
    }

    /// Let its state go. A request made while rendering is applied after layout,
    /// when teardown can wake the readers of the list.
    pub fn dispose(self) {
        // At thread teardown the list slab may already be gone.
        let Ok(Some((version, thumb, thumb_shown, height, no_scrollbar, outputs))) = LISTS.try_with(|lists| {
            lists.with(|lists| {
                lists.read(self.0, |s| {
                    (s.version, s.thumb, s.thumb_shown, s.height, s.no_scrollbar, s.outputs)
                })
            })
        }) else {
            return;
        };
        if crate::reactive::field_phase() == crate::reactive::Phase::Render {
            self.defer_disposal();
            return;
        }
        crate::reactive::batch(|| {
            // Preflight and wake readers before removing the state. If
            // disposal re-enters from a pure getter, leave the entire list
            // alive until the queued teardown can wake those readers.
            let wake = crate::engine::attempt(|| {
                crate::reactive::trigger(|| {
                    version.with(|_| ());
                    thumb.with(|_| ());
                    thumb_shown.with(|_| ());
                    height.with(|_| ());
                    no_scrollbar.with(|_| ());
                    outputs.wake();
                });
            });
            if let Err(failure) = wake {
                self.defer_disposal();
                failure.dismiss();
                return;
            }
            let Ok(Some(s)) = LISTS.try_with(|l| l.with_mut(|l| l.remove(self.0))) else {
                return;
            };
            s.version.dispose_quietly();
            s.thumb.dispose_quietly();
            s.thumb_shown.dispose_quietly();
            s.height.dispose_quietly();
            s.no_scrollbar.dispose_quietly();
            s.outputs.dispose();
            s.active_from.dispose_quietly();
            s.scroll.dispose();
        });
    }

    fn defer_disposal(self) {
        crate::component::queue_after_layout(crate::engine::Site::AfterLayout, None, move || self.dispose());
    }

    /// Whether its owner has not ended.
    #[must_use]
    pub fn is_alive(self) -> bool {
        LISTS.with_borrow(|l| l.contains(self.0))
    }

    /// Read its state; `None` once it is gone, which its owner's code
    /// reaching it is a bug, loud in a debug build
    /// ([`crate::engine::check_alive`]). `f` reaches no list.
    #[track_caller]
    fn read<R>(self, f: impl FnOnce(&State) -> R) -> Option<R> {
        let read = self.peek(f);
        #[cfg(debug_assertions)]
        crate::engine::check_alive(read.is_some(), "list state");
        read
    }

    /// [`Self::read`], quiet once it is gone: for the engine's own paths
    /// that may run once after its owner ended (a binding of an element
    /// still in a tree being replaced, a timer it set).
    fn peek<R>(self, f: impl FnOnce(&State) -> R) -> Option<R> {
        LISTS.with_borrow(|l| l.read(self.0, f))
    }

    /// Write its state (nothing once it is gone, loud in a debug build as
    /// [`Self::read`]). `f` reaches no list.
    #[track_caller]
    fn write<R>(self, f: impl FnOnce(&mut State) -> R) -> Option<R> {
        let wrote = self.poke(f);
        #[cfg(debug_assertions)]
        crate::engine::check_alive(wrote.is_some(), "list state");
        wrote
    }

    /// [`Self::write`], quiet once it is gone (the engine's own paths, as
    /// [`Self::peek`]).
    ///
    /// Every write starts from where the reader has the list: the reader's
    /// scroll its handle took in since it was last placed
    /// ([`ScrollHandle::take_added`]) goes into the anchor first
    /// ([`absorb`]), so a write between a take and the list's layout (a
    /// splice, a reorder, a height measured, a tail followed, a rebase of
    /// any kind) moves the content under the place the reader scrolled to,
    /// not under the one before (ADR-0032 I5: a rebase is additive; a jump,
    /// which assigns the anchor after, drops it).
    fn poke<R>(self, f: impl FnOnce(&mut State) -> R) -> Option<R> {
        let added = self.peek(|s| s.scroll).map_or((0.0, 0.0), |h| h.take_added());
        // The list scrolls on y alone: its container's x range is 0, and
        // what the handle took in is clamped to its range as it came.
        debug_assert!(added.0 == 0.0, "a vertical list took in {added:?}");
        let added = added.1;
        // A render may not write the version it reads (a render that sets
        // the active row as it builds, the old path): the change waits,
        // noted, for the next write outside one, the list's layout hook's
        // at the latest, in the same frame.
        let tell = crate::reactive::phase() != crate::reactive::Phase::Render;
        let wrote = LISTS.with_borrow(|l| {
            l.write(self.0, |s| {
                let stick = s.stick;
                let released_rows = added != 0.0 && end_alignment(s);
                absorb(s, added);
                let out = f(s);
                let changed = if tell { s.pins.take_changed() } else { s.pins.changed() } || released_rows;
                // A policy can change without a new plan or any motion.
                if changed || s.stick != stick {
                    s.scroll.mark_feedback();
                }
                (out, (tell && changed).then_some(s.version))
            })
        });
        let (out, version) = wrote?;
        // Every change to what pins rows reaches the window's source.
        if let Some(version) = version {
            version.update(|v| *v = v.wrapping_add(1));
        }
        Some(out)
    }

    /// Its scroll container's handle.
    pub(crate) fn scroll(self) -> Option<ScrollHandle> {
        self.read(|s| s.scroll)
    }

    /// Rows it holds.
    #[must_use]
    pub fn len(&self) -> u64 {
        self.published_heights().map_or(0, |h| h.len())
    }

    /// Whether the list contains zero rows.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Where it is scrolled to.
    #[must_use]
    pub fn anchor(&self) -> Anchor {
        self.peek(|s| s.outputs.anchor).map(|v| v.get()).unwrap_or_default()
    }

    /// The rows built (in view or prefetched).
    #[must_use]
    pub fn window(&self) -> std::ops::Range<u64> {
        self.peek(|s| s.outputs.window).map(|v| v.get()).unwrap_or_default()
    }

    /// The rows' total height in pixels, measured and estimated.
    #[must_use]
    pub fn extent(&self) -> f64 {
        self.view().extent
    }

    /// The top of `row` in pixels from the first row's top (the extent for `row == len`).
    #[must_use]
    pub fn offset_of(&self, row: u64) -> f64 {
        self.published_heights().map_or(0.0, |h| pixels(h.offset_of(row)))
    }

    /// `row`'s height in pixels, measured or estimated; 0 past the end.
    #[must_use]
    pub fn row_height(&self, row: u64) -> f32 {
        let height = self.published_heights().and_then(|h| h.height(row)).unwrap_or(0);
        crate::convert::f64_to_f32(pixels(u64::from(height)))
    }

    /// Change measured `row`'s height by `delta` pixels without laying it
    /// out: its owner changed the room it holds (a gap added below it as a
    /// row comes in after it), and a row not built is not measured again
    /// until it is. A row not measured keeps its estimate.
    pub fn adjust_row_height(&self, row: u64, delta: f32) {
        let _command = crate::reactive::LayoutFeedback::command("ListState::adjust_row_height");
        let changed = self.write(|s| {
            if !s.extents.is_measured(row) {
                return false;
            }
            let h = s.extents.height(row).unwrap_or(0);
            let d = units(delta.abs());
            let next = if delta >= 0.0 {
                h.saturating_add(d)
            } else {
                h.saturating_sub(d)
            };
            measure_row(s, row, next)
        });
        if changed == Some(true) {
            // The anchor holds its row: the content moved under the place.
            self.moved(Move::Rebase);
        }
    }

    /// Which rows are where, as a count bumped by each change to it: what
    /// [`Views`](super::Views) checks its view still describes.
    pub(crate) fn shape(&self) -> u64 {
        self.peek(|s| s.shape).unwrap_or(0)
    }

    /// Lend the heights to be reordered off the UI thread ([`Heights::reorder`],
    /// as [`Views`](super::Views) does with each sort), in O(1): a snapshot,
    /// shared, not copied. The rows measured from now on are noted for this
    /// loan, so [`Self::reorder_with`] adds them to what comes back. A loan
    /// voids the one before: only the latest is taken back. The loan has a
    /// holder of its own (`Self::lend_heights_for`).
    #[must_use]
    pub fn lend_heights(&self) -> Heights {
        let _command = crate::reactive::LayoutFeedback::command("ListState::lend_heights");
        self.lend_heights_for(crate::engine::unique_id(&HOLDERS))
    }

    /// [`Self::lend_heights`] for `holder`: the loan is its, and only its
    /// release ([`Self::release_heights`]) or the loan's own end takes it
    /// back, never another holder's.
    pub(crate) fn lend_heights_for(&self, holder: u64) -> Heights {
        self.write(|s| {
            let shape = s.shape;
            // A unique id, not a count the list keeps: a fork's loan is
            // named in the forks' space, so a loan it kept never matches
            // one lent live after it (ADR-0028, rule 3).
            let loan = crate::engine::unique_id(&LOANS);
            s.lent = Some(Lent { loan, shape, holder });
            s.since_lent.clear();
            Heights {
                extents: s.extents.clone(),
                loan,
                shape,
                holder,
            }
        })
        // Gone: heights no list takes back (no loan is live).
        .unwrap_or_else(|| Heights {
            extents: ExtentTree::default(),
            loan: 0,
            shape: 0,
            holder,
        })
    }

    /// Whether `holder` may lend the heights: it holds them already, or
    /// none does and it takes them. One holder at a time ([`Views`](super::Views)
    /// asking again when refused would else void another's loan in turn,
    /// for ever); quiet once the list is gone.
    pub(crate) fn claim_heights(&self, holder: u64) -> bool {
        self.poke(|s| match s.holder {
            None => {
                s.holder = Some(holder);
                true
            }
            Some(h) => h == holder,
        })
        .unwrap_or(false)
    }

    /// `holder`, refused the heights, is woken through `wake` once when
    /// they are let go, to ask again; in place of what it left before (the
    /// latest request it holds is what it asks).
    pub(crate) fn wait_for_heights(&self, holder: u64, wake: Waiter) {
        self.poke(|s| {
            // Copied here alone in a check's copy (each waiter a `Weak`).
            let waiting = Rc::make_mut(&mut s.waiting);
            waiting.retain(|(h, _)| *h != holder);
            waiting.push((holder, wake));
        });
    }

    /// `holder` lets the heights go: its claim, its own loan (only its: a
    /// loan another holder made, and its notes, stand), and its place among
    /// those waiting. If it held them, every holder waiting is woken to ask
    /// again, outside the list (they lend), and never in a fork: a waiter
    /// is a caller's closure (ADR-0028, rule 5), and what the fork let go
    /// is put back by its rollback.
    pub(crate) fn release_heights(&self, holder: u64) {
        let woken = self.poke(|s| {
            if s.lent.is_some_and(|l| l.holder == holder) {
                s.lent = None;
                s.since_lent.release();
            }
            // Written (so, in a check's copy, copied) only if it waits.
            if s.waiting.iter().any(|(h, _)| *h == holder) {
                Rc::make_mut(&mut s.waiting).retain(|(h, _)| *h != holder);
            }
            if s.holder != Some(holder) {
                return Vec::new();
            }
            s.holder = None;
            if crate::engine::forking() || s.waiting.is_empty() {
                return Vec::new();
            }
            std::mem::take(Rc::make_mut(&mut s.waiting))
        });
        for (_, wake) in woken.into_iter().flatten() {
            if let Some(wake) = wake.upgrade() {
                wake();
            }
        }
    }

    /// `row`'s height in the working tree, 0 past the end (tests): an edit
    /// made without another layout pass shows here, while [`Self::row_height`]
    /// still describes the last publication.
    #[cfg(test)]
    pub(crate) fn live_height(&self, row: u64) -> f32 {
        let height = self.peek(|s| s.extents.height(row)).flatten().unwrap_or(0);
        crate::convert::f64_to_f32(pixels(u64::from(height)))
    }

    /// Whether a loan of the heights is live.
    #[cfg(test)]
    pub(crate) fn is_lent(&self) -> bool {
        self.read(|s| s.lent.is_some()).unwrap_or(false)
    }

    /// Set the heights by hand (tests).
    #[cfg(test)]
    pub(crate) fn heights_mut(&self, f: impl FnOnce(&mut ExtentTree)) {
        self.write(|s| {
            let before = s.extents.clone();
            f(&mut s.extents);
            record_height_structure(s, &before);
        });
    }

    /// End loan `loan` if it is the live one: nothing is noted for it any
    /// more, and what it lent is not taken back. Another holder's loan is
    /// left alone. Quiet once the list is gone: a list's views may let go
    /// after it.
    pub(crate) fn end_loan(&self, loan: u64) {
        self.poke(|s| {
            if s.lent.is_some_and(|l| l.loan == loan) {
                s.lent = None;
                s.since_lent.release();
            }
        });
    }

    /// [`Self::reorder`] with the heights already reordered off the UI
    /// thread (`heights`, lent by [`Self::lend_heights`] and given
    /// [`Heights::reorder`] with the same `rows` and `to`): they are put in
    /// place in O(1) and the rows measured since the loan added (O(those
    /// rows)), allocating nothing once warm; the heights replaced come back
    /// (`Ok`) to be dropped off the UI thread.
    ///
    /// Taken back only from the live loan, and only while no row moved
    /// since it was made (no splice, no rows removed at the end, no reset,
    /// no reorder): else nothing changes, the loan ends if it was the live
    /// one, and `heights` come back (`Err`), to be dropped off the UI thread
    /// too. Heights are never moved by positions that no longer hold; the
    /// caller asks again.
    ///
    /// One transaction, as an optimistic one commits (Kung and Robinson,
    /// 1981): every call of `to` runs first, reading only the loan's own
    /// notes (each taken only while the loan is still the list's), and one
    /// write (`Self::commit_reorder`, plain [`Self::reorder`]'s too) then
    /// validates everything the mapping could have changed — the loan, the
    /// shape, the rows measured, the anchor, the scroll asked for and the
    /// focused row — and puts the heights, the anchor and the focused row
    /// in place and ends the loan together; else it writes nothing but the
    /// loan's end. Rows `to` measures get one more pass; a `to` that still
    /// measures after it is refused, the list's heights as they are. A `to`
    /// that scrolls the list refuses the reorder: the scroll stands.
    pub fn reorder_with(
        &self,
        heights: Heights,
        rows: u64,
        to: impl Fn(u64) -> Option<u64>,
    ) -> Result<Heights, Heights> {
        let _command = crate::reactive::LayoutFeedback::command("ListState::reorder_with");
        let Heights {
            mut extents,
            loan,
            shape,
            holder,
        } = heights;
        let lent = Lent { loan, shape, holder };
        // The loan is ended if `to` panics: the heights it lent are gone
        // with the unwind, so nothing could take them back, and a loan
        // left live would note every row measured from then on, for ever
        // (Codex 6, F1 review 7). Ended as a refusal ends it.
        let _unwind = EndLoanOnUnwind { list: *self, loan };
        let refused = |extents: ExtentTree| {
            self.end_loan(loan);
            Err(Heights {
                extents,
                loan,
                shape,
                holder,
            })
        };
        let live = self.read(|s| s.lent == Some(lent) && s.shape == shape);
        if live != Some(true) || extents.len() != rows {
            return refused(extents);
        }
        // The read set, taken before any call of `to`.
        let Some(read) = self.read_set() else {
            return refused(extents);
        };
        // Prepare: the caller's `to` runs with no list borrowed (it may read
        // this list, measure its rows, lend anew or splice). The rows
        // measured since the loan, then those `to` measured, mapped; a
        // newer loan's notes are its own, never taken here.
        let mut spent = Vec::new();
        let mut settled = false;
        for pass in 0..3 {
            // Quiet: a list `to` disposed is a refusal, never a failure.
            let measured = self.poke(|s| (s.lent == Some(lent)).then(|| s.since_lent.take()));
            let Some(Some(measured)) = measured else {
                return refused(extents);
            };
            if measured.is_empty() {
                settled = true;
                break;
            }
            if pass == 2 {
                break;
            }
            for &(row, height) in &measured {
                if let Some(at) = to(row).filter(|&r| r < rows) {
                    extents.set(at, height);
                }
            }
            spent = measured;
        }
        if !settled {
            // Measured again after the second pass: bounded, refused.
            return refused(extents);
        }
        let follow = Self::follow_reorder(rows, &to, &read);
        match self.commit_reorder(Read::Loan(lent, spent), &read, extents, follow) {
            Ok(old) => Ok(Heights {
                extents: old,
                loan,
                shape,
                holder,
            }),
            Err(extents) => refused(extents),
        }
    }

    /// The one commit of a reorder, [`Self::reorder`]'s and
    /// [`Self::reorder_with`]'s: nothing of the caller's runs from here to
    /// the write, which validates the transaction's read set (Kung and
    /// Robinson, 1981) — what it read the heights from (`read`: the loan,
    /// its shape and that no row was measured unseen; or the list's own
    /// heights, unwritten since), and what the anchor and the focused row
    /// were worked out from (`seen`) — and writes the heights, the anchor
    /// and the focused row together, or nothing (`Err`: the heights it was
    /// given). `Ok`: the heights replaced.
    fn commit_reorder(
        &self,
        read: Read,
        set: &ReadSet,
        extents: ExtentTree,
        follow: Follow,
    ) -> Result<ExtentTree, ExtentTree> {
        // The window's focus, read outside the list's borrow.
        if crate::untracked(crate::focus::focused) != set.focused {
            return Err(extents);
        }
        let seen = &set.seen;
        // Given to the write only once it runs: a list the caller's `to`
        // disposed takes nothing, and the caller's heights come back whole
        // (Codex 4, F1 review 8), quietly (a disposed list is a refusal).
        let mut given = Some(extents);
        let committed = self.poke(|s| {
            let extents = given.take()?;
            let valid = match &read {
                Read::Loan(lent, _) => s.lent == Some(*lent) && s.shape == lent.shape && s.since_lent.is_empty(),
                Read::Own { heights, shape } => s.extents.same(heights) && s.shape == *shape,
            };
            if !valid || Seen::of(s) != *seen {
                return Some(Err(extents));
            }
            if let Read::Loan(_, spent) = read {
                s.lent = None;
                s.since_lent.recycle(spent);
            }
            let old = std::mem::replace(&mut s.extents, extents);
            record_height_structure(s, &old);
            reshaped(s);
            follow.apply(s);
            Some(Ok(old))
        });
        match committed.flatten() {
            Some(Ok(old)) => {
                // The anchor follows its row: the rows moved under the place shown.
                self.moved(Move::Rebase);
                Ok(old)
            }
            Some(Err(extents)) => Err(extents),
            None => Err(given.unwrap_or_default()),
        }
    }

    /// Whether `row`'s height was measured.
    #[must_use]
    pub fn is_measured(&self, row: u64) -> bool {
        self.published_heights().is_some_and(|h| h.is_measured(row))
    }

    /// The viewport height at the last publication, initially zero.
    #[must_use]
    pub fn viewport_height(&self) -> f32 {
        self.view().viewport
    }

    /// Runs its height tree holds (rows measured apart, not rows).
    #[must_use]
    pub fn runs(&self) -> usize {
        self.published_heights().map_or(0, |h| h.runs())
    }

    /// The heap bytes its height tree holds ([`ExtentTree::heap_bytes`]).
    #[cfg(any(test, feature = "testing"))]
    #[doc(hidden)]
    #[must_use]
    pub fn extent_heap_bytes(&self) -> usize {
        self.published_heights().map_or(0, |h| h.heap_bytes())
    }

    /// Build `px` pixels of rows beyond the viewport on each side (one
    /// viewport by default).
    pub fn set_prefetch(&self, px: f32) {
        let _command = crate::reactive::LayoutFeedback::command("ListState::set_prefetch");
        let px = Some(px.max(0.0));
        if self.write(|s| std::mem::replace(&mut s.prefetch, px) != px) == Some(true) {
            // The window is decided anew from it.
            self.bump();
        }
    }

    /// Replace the current scroll command. A row may be requested in the
    /// same turn that adds it to the data. Its key is checked by the source.
    pub fn set_stick(&self, stick: Stick) {
        let _command = crate::reactive::LayoutFeedback::command("ListState::set_stick");
        if stick == Stick::End {
            self.configure_end(Some(true), None);
            return;
        }
        if matches!(stick, Stick::Row { margin, .. } if !margin.is_finite()) {
            crate::field::fault("nonfinite-list-margin", "ListState::set_stick", "scroll");
            return;
        }
        if self
            .poke(|s| {
                end_alignment(s);
                s.to_end = EndJump::Idle;
                s.stick = stick;
                s.near_end = None;
                if let Stick::Row { hold, then_end, .. } = stick {
                    if hold == Hold::WhileGrowing {
                        s.follow = then_end;
                    }
                    s.end_space = stick.space(&s.extents, viewport_height(s)).unwrap_or_default();
                } else {
                    s.follow = false;
                }
                ask(s, None, false);
                if let Stick::Row { row, key, .. } = stick {
                    *s.position.anchor_mut() = Anchor { row, key, offset: 0.0 };
                }
            })
            .is_some()
        {
            self.moved(Move::Jump);
        }
    }

    /// Set the logical pixel tolerance for [Self::is_at_end] and following
    /// growth. The default is 0.5 px, including when follow is disabled.
    pub fn set_end_tolerance(&self, within: f32) {
        let _command = crate::reactive::LayoutFeedback::command("ListState::set_end_tolerance");
        if !within.is_finite() || within < 0.0 {
            crate::field::fault("invalid-end-tolerance", "ListState::set_end_tolerance", "scroll");
            return;
        }
        self.configure_end(None, Some(within));
    }

    /// Allow following growth at the end, preserving the reader's place.
    /// Use [Self::scroll_to_end] for an explicit jump.
    pub fn follow_tail(&self, follow: bool) {
        let _command = crate::reactive::LayoutFeedback::command("ListState::follow_tail");
        self.configure_end(Some(follow), None);
    }

    fn configure_end(&self, follow: Option<bool>, within: Option<f32>) {
        let changed = self.write(|s| {
            let follow = follow.unwrap_or(s.follow);
            let within = within.unwrap_or(s.within);
            if s.follow == follow && s.within == within {
                return None;
            }
            s.follow = follow;
            s.within = within;
            if let Stick::Row {
                hold: Hold::WhileGrowing,
                then_end,
                ..
            } = &mut s.stick
            {
                *then_end = follow;
            }
            let hold = if s.to_end.active() {
                // A one-shot jump still owns this frame, even with follow off.
                s.stick = if follow { Stick::End } else { Stick::Free };
                match s.to_end {
                    EndJump::Reached(frame) if !follow => Some(EndHold::ThroughFrame(frame)),
                    _ => None,
                }
            } else if matches!(s.stick, Stick::Row { .. }) || s.position.request().is_some() {
                None
            } else {
                // D436. Neither a pending append nor a changed spacer can
                // move the boundary against which this setter is judged.
                let hold = match s.settled_end {
                    Some(last) if follow => EndHold::following(last.pos, last.max, within),
                    _ => EndHold::Released,
                };
                s.stick = if hold == EndHold::Released {
                    Stick::Free
                } else {
                    Stick::End
                };
                s.near_end = s
                    .settled_end
                    .filter(|_| matches!(hold, EndHold::Near(_)))
                    .map(|last| last.data_max);
                Some(hold)
            };
            Some((s.scroll, hold))
        });
        if let Some(Some((scroll, hold))) = changed {
            if let Some(hold) = hold {
                scroll.hold_end_y(hold);
            }
            self.bump();
        }
    }

    /// Whether it follows its tail.
    #[must_use]
    pub fn follows_tail(&self) -> bool {
        self.peek(|s| s.outputs.follow).is_some_and(|v| v.get())
    }

    /// Whether the view is at the end.
    #[must_use]
    pub fn is_at_end(&self) -> bool {
        self.peek(|s| s.outputs.at_end).is_some_and(|v| v.get())
    }

    /// Leave `px` pixels of room below the last row (so the last rows can
    /// scroll up to the top); 0 by default.
    pub fn set_end_space(&self, px: f32) {
        let _command = crate::reactive::LayoutFeedback::command("ListState::set_end_space");
        let room = units(px);
        if self.write(|s| {
            let space = if room > 0 {
                EndSpace::Manual(room)
            } else {
                EndSpace::Natural
            };
            std::mem::replace(&mut s.end_space, space) != space
        }) == Some(true)
        {
            self.moved(Move::Rebase);
        }
    }

    /// Room below the last row in the last settled [`ListView`], in logical pixels.
    #[must_use]
    pub fn end_space(&self) -> f32 {
        crate::convert::f64_to_f32(self.view().end_space)
    }

    /// Size the list by its rows (measured, the rows not built estimated),
    /// up to `max` pixels, as a box of `max-height` and `overflow: auto`
    /// does; `None`: it fills the height its parent gives it.
    pub fn fit_rows(&self, max: Option<f32>) {
        let _command = crate::reactive::LayoutFeedback::command("ListState::fit_rows");
        self.write(|s| {
            if std::mem::replace(&mut s.fit, max) != max {
                s.scroll.mark_feedback();
            }
        });
    }

    /// Draw no scrollbar (`scrollbar-width: none`), or draw it again.
    pub fn hide_scrollbar(&self, hide: bool) {
        let _command = crate::reactive::LayoutFeedback::command("ListState::hide_scrollbar");
        if let Some((no_scrollbar, scroll)) = self.read(|s| (s.no_scrollbar, s.scroll))
            && no_scrollbar.get_untracked() != hide
        {
            scroll.mark_feedback();
            no_scrollbar.set(hide);
        }
    }

    /// The row its owner treats as current, kept built (and in what a
    /// screen reader holds) while it is scrolled out of view: an option
    /// highlighted by the keyboard (`aria-activedescendant`). A change
    /// builds the list's rows again.
    pub fn set_active(&self, row: Option<u64>) {
        let _command = crate::reactive::LayoutFeedback::command("ListState::set_active");
        self.write(|s| s.pins.set_active(row));
    }

    /// The row its owner treats as current is what `f` gives, read (tracked)
    /// as the list renders: an owner whose highlight lives in its own state
    /// says so once, in its setup, rather than setting it as it renders
    /// (where a list built before the call would read the last one).
    /// It stands in for [`Self::set_active`] while the calling setup's
    /// instance is mounted (from its mount, [`crate::while_mounted`]): its
    /// unmounting lets go of `f` unless another owner gave one since.
    #[track_caller]
    pub fn active_from(&self, f: impl Fn() -> Option<u64> + 'static) {
        let _command = crate::reactive::LayoutFeedback::command("ListState::active_from");
        let f: ActiveFrom = Rc::new(f);
        if let Some(active_from) = self.read(|s| s.active_from) {
            active_from.hold(f);
        }
    }

    /// Keep `rows` rows on each side of the focused one built with it (0 by
    /// default), so Tab and Shift+Tab from a row scrolled away reach its
    /// neighbours, not the rows in view. A change builds the list's rows
    /// again.
    pub fn keep_around_focus(&self, rows: u64) {
        let _command = crate::reactive::LayoutFeedback::command("ListState::keep_around_focus");
        self.write(|s| s.pins.set_around(rows));
    }

    /// The rows built outside the window, kept for focus, the active row,
    /// selected text or an item-aligned opening.
    #[must_use]
    pub fn pinned(&self) -> Vec<u64> {
        self.peek(|s| s.outputs.pins).map(|v| v.get()).unwrap_or_default()
    }

    /// Bring the row keyed `key` into view (a screen reader asked); whether
    /// it is a row of this list.
    fn reveal(&self, key: ElementKey) -> bool {
        let row = self
            .read(|s| row_keyed(s.built.segments(s.window), &s.built.keys, &s.built.pins, key))
            .flatten();
        match row {
            Some(r) => {
                self.scroll_into_view(r);
                true
            }
            None => false,
        }
    }

    /// The row holding focus now, if built in the last frame or in window
    /// `w` (its rows keyed `keys`): found as the list renders, not at the
    /// next layout, so a window that jumps before then (a scroll asked in
    /// the same turn) keeps it built.
    fn noted_focus(&self, w: Segments<'_>, keys: &[ElementKey]) -> Option<(u64, ElementKey)> {
        let path = crate::untracked(crate::focus::focused).and_then(crate::focus::path_of)?;
        let k = self.key_on(&path)?;
        // The row the layout found holding it, by its place among the
        // rows built (keys may repeat): when that row has this key.
        let laid = self.read(|s| s.pins.focus_row()).flatten().filter(|&(_, key)| key == k);
        let row = laid.map(|(r, _)| r).or_else(|| self.built_row(k, w, keys));
        row.map(|r| (r, k))
    }

    /// The first and the last row with text selected in the window's area,
    /// each found again by key over the `rows` rows keyed `key`. Tracks
    /// which texts those are. An end outside this list counts for nothing:
    /// the rows on the way to it are not known.
    fn selected_rows(
        &self,
        w: Segments<'_>,
        keys: &[ElementKey],
        rows: u64,
        key: &dyn Fn(u64) -> ElementKey,
    ) -> Option<(KeyedRow, KeyedRow)> {
        let (first, last) = crate::focus::window_signals().selected.get()?;
        let held = self.read(|s| s.pins.selected()).flatten();
        let row = |path: &crate::geometry::NodePath| {
            let k = self.key_on(path)?;
            let near = held
                .and_then(|(a, b)| [a, b].into_iter().find(|&(_, key)| key == k))
                .map(|(r, _)| r)
                .or_else(|| self.built_row(k, w, keys))?;
            Some((locate(near, k, rows, key)?, k))
        };
        let (first, last) = (row(&first), row(&last));
        let (first, last) = (first.or(last)?, last.or(first)?);
        Some(if first.0 <= last.0 {
            (first, last)
        } else {
            (last, first)
        })
    }

    /// The key of this list's row that the node at `path` is in.
    fn key_on(&self, path: &crate::geometry::NodePath) -> Option<ElementKey> {
        // A row is a child of this list's scroll container: the segment
        // past the container's in the node's path, and no other.
        let seg = self
            .read(|s| {
                s.viewport_path.as_ref().and_then(|v| {
                    path.0
                        .starts_with(&v.0)
                        .then(|| path.0.get(v.0.len()).copied())
                        .flatten()
                })
            })
            .flatten();
        // A row the list keyed: as a node (a windowed list's row is also
        // the root of its row's instance, and keeps its own key), or as a
        // component's root.
        match seg? {
            crate::geometry::PathSeg::Key(k) | crate::geometry::PathSeg::Component(_, Some(k)) => Some(k),
            crate::geometry::PathSeg::Component(k, None) => Some(k),
            crate::geometry::PathSeg::Index(_)
            | crate::geometry::PathSeg::SpanIndex(_)
            | crate::geometry::PathSeg::SpanKey(_)
            | crate::geometry::PathSeg::MarkKey(_) => None,
        }
    }

    /// The row keyed `k` among those built in the last frame, in its window
    /// or pinned, or in the window `w` this render builds (keyed `keys`).
    fn built_row(&self, k: ElementKey, w: Segments<'_>, keys: &[ElementKey]) -> Option<u64> {
        self.read(|s| row_keyed(s.built.segments(s.window), &s.built.keys, &s.built.pins, k))
            .flatten()
            .or_else(|| keys.iter().position(|key| *key == k).and_then(|j| w.row(j)))
    }

    /// The pinned rows for this render, outside the window `w`. The
    /// focused row is found again by key after the data moved.
    fn pins_for(
        &self,
        focus: Option<(u64, ElementKey)>,
        selected: Option<(u64, u64)>,
        w: Segments<'_>,
        rows: u64,
        source: &dyn ListRows,
        key: &dyn Fn(u64) -> ElementKey,
    ) -> (Option<KeyedRow>, Vec<KeyedRow>, Signalled) {
        let focus = focus.and_then(|(row, k)| locate(row, k, rows, key).map(|r| (r, k)));
        let Some((active, from_signal)) = self.active_read() else {
            return (None, Vec::new(), Signalled::default());
        };
        let (around, prepared) = self.read(|s| (s.pins.around(), prepared_rows(s))).unwrap_or_default();
        let mut pins = pin_rows(focus.map(|(r, _)| r), active, around, selected, w, rows, prepared);
        // In valid data only the first row can need a heading above the
        // window. A failed read leaves that answer unknown, so use the
        // first successful row's answer.
        let first_heading = w.rows().find_map(|row| windowed::read_group_heading(source, row));
        let headings = pins
            .iter()
            .copied()
            .filter_map(|row| windowed::read_group_heading(source, row).flatten())
            .chain(first_heading.flatten())
            .filter(|&h| !w.contains(h))
            .collect::<Vec<_>>();
        if !headings.is_empty() {
            pins.extend_from_slice(&headings);
            pins.sort_unstable();
            pins.dedup();
        }
        let read = Signalled {
            rows,
            active: from_signal.then_some(active),
            selected,
            headings,
        };
        let pins = pins
            .into_iter()
            .map(|r| match focus {
                Some((f, k)) if f == r => (r, k),
                _ => (r, key(r)),
            })
            .collect();
        (focus, pins, read)
    }

    /// The active row: what [`Self::active_from`]'s closure gives (a
    /// tracked read, called with no list borrowed), else what
    /// [`Self::set_active`] set; `None` once the list is gone. And whether
    /// it came from the closure (an input its own signals tell, not the
    /// version).
    fn active_read(&self) -> Option<(Option<u64>, bool)> {
        let (active_from, active) = self.read(|s| (s.active_from, s.pins.active()))?;
        Some(match active_from.get() {
            Some(f) => (f(), true),
            None => (active, false),
        })
    }

    /// Scroll so `row`'s top is the viewport's.
    pub fn scroll_to_row(&self, row: u64) {
        let _command = crate::reactive::LayoutFeedback::command("ListState::scroll_to_row");
        self.scroll_to(Anchor {
            row,
            key: None,
            offset: 0.0,
        });
    }

    /// Centre a row in the viewport, building room around it for an
    /// item-aligned layer to place a part of the row over its trigger.
    pub fn scroll_to_row_centred(&self, row: u64) {
        let _command = crate::reactive::LayoutFeedback::command("ListState::scroll_to_row_centred");
        self.write(|s| {
            let prepared = if s.alignment.is_some() || s.aligned.is_some_and(|a| a.rev == Some(s.requests)) {
                s.window
            } else {
                Window::default()
            };
            replace_stick(s, Stick::Free);
            s.pinned = false;
            s.to_end = EndJump::Idle;
            *s.position.anchor_mut() = Anchor {
                row,
                ..Anchor::default()
            };
            s.aligned = None;
            ask(s, None, true);
            s.alignment = Some(Alignment {
                revision: s.requests,
                row,
                extension: None,
                prepared,
            });
        });
        self.moved(Move::Jump);
    }

    /// Replace the top and bottom overlays for the next
    /// [`crate::Positioning::Over`] alignment. Each ref names a node in the
    /// same layer outside the scroller and its ancestor chain. An invalid ref
    /// reports a field fault and contributes zero depth. `None` omits an edge.
    ///
    /// Placement reads their laid-out depths from the scroll viewport's
    /// content edges. An edge without scroll room contributes zero. When
    /// both insets cannot fit, the top takes priority. An open layer keeps
    /// its alignment when an overlay resizes. A disposed list ignores this call.
    pub fn set_alignment_overlays(&self, top: Option<crate::NodeRef>, bottom: Option<crate::NodeRef>) {
        let _command = crate::reactive::LayoutFeedback::command("ListState::set_alignment_overlays");
        LISTS.with_borrow(|lists| lists.write(self.0, |s| s.alignment_overlays = (top, bottom)));
    }

    /// Scroll to `anchor`: the viewport shows it exactly once the rows
    /// around it are measured (within the extent: the start and the end
    /// clamp it).
    pub fn scroll_to(&self, anchor: Anchor) {
        let _command = crate::reactive::LayoutFeedback::command("ListState::scroll_to");
        self.jump_to(anchor, None);
    }

    /// Scroll so `row`'s bottom lies `above` pixels above the viewport's,
    /// at whatever height the row is measured.
    pub fn scroll_to_row_bottom(&self, row: u64, above: f32) {
        let _command = crate::reactive::LayoutFeedback::command("ListState::scroll_to_row_bottom");
        self.jump_to(
            Anchor {
                row,
                key: None,
                offset: 0.0,
            },
            Some(above),
        );
    }

    /// The one jump a program's scroll makes: the anchor and the bottom
    /// asked for (`above`, if any) put in one write, then one
    /// [`Move::Jump`] (an assignment, ADR-0032 I5), so the container's
    /// offset and the rows the next layout builds come from the same
    /// anchor and go out in the same commit.
    fn jump_to(&self, anchor: Anchor, above: Option<f32>) {
        self.write(|s| {
            end_alignment(s);
            replace_stick(s, Stick::Free);
            s.pinned = false;
            s.to_end = EndJump::Idle;
            ask(s, above, false);
            *s.position.anchor_mut() = Anchor {
                row: anchor.row.min(s.extents.len().saturating_sub(1)),
                ..anchor
            };
        });
        self.moved(Move::Jump);
    }

    /// Scroll as little as shows `row` whole (its top when it is taller than
    /// the viewport); nothing when it shows already.
    pub fn scroll_into_view(&self, row: u64) {
        let _command = crate::reactive::LayoutFeedback::command("ListState::scroll_into_view");
        self.scroll_into_view_inset(row, 0.0, 0.0);
    }

    /// Run a component command against the live viewport, optional row's
    /// (absolute top, height) and stick policy, including this turn's edits.
    /// No list borrow is held while the component issues its request.
    #[inline]
    pub fn command<R>(
        &self,
        name: &'static str,
        row: Option<u64>,
        run: impl FnOnce(ListView, Option<(f64, f32)>, Stick) -> R,
    ) -> R {
        let _command = crate::reactive::LayoutFeedback::command(name);
        let (view, row, stick) = self.command_inputs(row);
        run(view, row, stick)
    }

    fn command_inputs(&self, row: Option<u64>) -> (ListView, Option<(f64, f32)>, Stick) {
        self.read(|s| {
            let e = &s.extents;
            let view = ListView {
                width: s.viewport.0,
                viewport: s.viewport.1,
                top: pixels(top_units_at(s, e, s.position.anchor())),
                extent: pixels(e.extent()),
                end_space: pixels(s.end_space.units()),
            };
            let bounds = row.and_then(|index| {
                let height = e.height(index)?;
                Some((
                    pixels(e.offset_of(index)),
                    crate::convert::f64_to_f32(pixels(u64::from(height))),
                ))
            });
            (view, bounds, s.stick)
        })
        .unwrap_or_default()
    }

    /// Reveal a row between overlays at the top and bottom of the viewport.
    /// Returns whether this command requested a move.
    pub fn scroll_into_view_inset(&self, row: u64, above: f32, below: f32) -> bool {
        let _command = crate::reactive::LayoutFeedback::command("ListState::scroll_into_view_inset");
        let Some((top, bottom, view, viewport, built)) = self
            .read(|s| {
                let e = &s.extents;
                let height = e.height(row)?;
                let top = pixels(e.offset_of(row));
                Some((
                    top,
                    top + pixels(u64::from(height)),
                    pixels(top_units_at(s, e, s.position.anchor())),
                    viewport_height(s),
                    s.built.segments(s.window).contains(row),
                ))
            })
            .flatten()
        else {
            return false;
        };
        if top < view + f64::from(above) || bottom - top > f64::from(viewport - above - below) {
            self.jump_to(Anchor::default().row(row).offset(-above), None);
        } else if bottom > view + f64::from(viewport - below) {
            self.jump_to(Anchor::default().row(row), Some(below));
        } else if !built {
            // Several unbuilt indices can occupy this very pixel. Keep the
            // viewport offset and let the index choose the built slice.
            self.jump_to(
                Anchor::default()
                    .row(row)
                    .offset(crate::convert::f64_to_f32(view - top)),
                None,
            );
        } else {
            return false;
        }
        true
    }

    /// Scroll by one measured item height, using the supplied estimate
    /// until the reference row has been built.
    pub fn scroll_by_item(&self, row: Option<u64>, estimate: f32, up: bool) {
        let _command = crate::reactive::LayoutFeedback::command("ListState::scroll_by_item");
        let Some(fraction) = self
            .read(|s| {
                let extent = &s.extents;
                let room = total(s, extent).saturating_sub(u64::from(units(viewport_height(s))));
                if room == 0 {
                    return None;
                }
                let dy = row
                    .and_then(|r| extent.measured_height(r))
                    .map_or(f64::from(estimate), |h| pixels(u64::from(h)));
                let top = pixels(top_units_at(s, extent, s.position.anchor()));
                Some((top + if up { -dy } else { dy }) / pixels(room))
            })
            .flatten()
        else {
            return;
        };
        self.scroll_to_fraction(fraction);
    }

    /// Published viewport top in pixels from the first row.
    #[must_use]
    pub fn view_top(&self) -> f64 {
        self.view().top
    }

    /// Scroll to the end (and follow it if [`Self::follow_tail`] is on).
    pub fn scroll_to_end(&self) {
        let _command = crate::reactive::LayoutFeedback::command("ListState::scroll_to_end");
        self.write(|s| {
            end_alignment(s);
            ask(s, None, false);
            replace_stick(s, if s.follow { Stick::End } else { Stick::Free });
            s.pinned = true;
            s.to_end = EndJump::Pending;
        });
        self.moved(Move::Jump);
    }

    /// Scroll so a `fraction` of the whole extent lies above the viewport.
    pub fn scroll_to_fraction(&self, fraction: f64) {
        let _command = crate::reactive::LayoutFeedback::command("ListState::scroll_to_fraction");
        self.write(|s| {
            replace_stick(
                s,
                if fraction >= 1.0 && s.follow {
                    Stick::End
                } else {
                    Stick::Free
                },
            );
            let vp = u64::from(units(viewport_height(s)));
            let room = total(s, &s.extents).saturating_sub(vp);
            let top = crate::convert::f64_to_u64(fraction.clamp(0.0, 1.0) * crate::convert::u64_to_f64(room));
            let (row, into) = s.extents.row_at(top);
            end_alignment(s);
            ask(s, None, false);
            s.pinned = fraction >= 1.0 && s.follow;
            s.to_end = if fraction >= 1.0 {
                EndJump::Pending
            } else {
                EndJump::Idle
            };
            *s.position.anchor_mut() = Anchor {
                row,
                key: None,
                offset: crate::convert::f64_to_f32(pixels(into)),
            };
        });
        self.moved(Move::Jump);
    }

    /// Rows `at..at + removed` were replaced by `inserted` new ones (not
    /// yet measured); the anchor keeps its row. If it was removed, the
    /// next surviving row keeps its position in the viewport.
    pub fn splice(&self, at: u64, removed: u64, inserted: u64) {
        let _command = crate::reactive::LayoutFeedback::command("ListState::splice");
        // The row holding focus now, found while the rows built are known
        // by place, and where the splice puts it.
        let focus = self.focus_now().map(|row| spliced_row(row, at, removed, inserted));
        self.write(|s| {
            let end = at.saturating_add(removed);
            let removed_anchor = (at..end).contains(&s.position.anchor().row);
            let successor = (removed_anchor && end < s.extents.len()).then(|| {
                let top = top_units_at(s, &s.extents, s.position.anchor());
                let start = s.extents.offset_of(end);
                let offset = pixels(top.saturating_sub(start)) - pixels(start.saturating_sub(top));
                let key = end
                    .checked_sub(s.window.first)
                    .and_then(|i| usize::try_from(i).ok())
                    .and_then(|i| s.built.keys.get(i).copied());
                Anchor {
                    row: at.saturating_add(inserted),
                    key,
                    offset: crate::convert::f64_to_f32(offset),
                }
            });
            let before = s.extents.clone();
            s.extents.splice(at, removed, inserted);
            record_height_structure(s, &before);
            s.stick = s.stick.map(|row| spliced_row(row, at, removed, inserted));
            let selected = moved_ends(s.pins.selected(), |row| spliced_row(row, at, removed, inserted));
            s.pins.adopt_selected(selected);
            s.alignment = s
                .alignment
                .and_then(|a| spliced_row(a.row, at, removed, inserted).map(|row| Alignment { row, ..a }));
            reshaped(s);
            let a = s.position.anchor_mut();
            let follows_splice = a.row >= end;
            if let Some(successor) = successor {
                *a = successor;
                // The removed row's pending alignment no longer has a target.
                if !wants_end(s) {
                    ask(s, None, false);
                }
            } else if follows_splice {
                a.row = a.row.saturating_sub(removed).saturating_add(inserted);
            } else if removed_anchor {
                *a = Anchor {
                    row: at,
                    ..Anchor::default()
                };
            }
            let pinned_after = s.built.pins.iter().any(|&(r, _)| r >= at);
            if s.window.last > at || pinned_after {
                // The rows built moved: the window is decided anew.
                forget_built(s, focus);
                if follows_splice && s.position.request().is_none() && !wants_end(s) {
                    // Keep the mapped row through the layout that measures
                    // the new window. Its estimated prefix can still move.
                    ask(s, None, false);
                }
            } else {
                // The focused row follows its row, wherever it is.
                s.pins.set_focus_row(focus.0);
            }
        });
        // The anchor holds its row: the rows moved under the place shown.
        self.moved(Move::Rebase);
    }

    /// The rows were reordered or filtered (a sort, a new
    /// [`View`](super::View)): it holds `rows` rows now, and the row at each
    /// old position `p` is at `to(p)` (`None`: left out;
    /// [`View::moved_to`](super::View::moved_to) gives it). The heights
    /// measured follow their rows, the rows new to it take the estimate,
    /// and the anchor and the focused row follow theirs (a row left out
    /// leaves the anchor at its old index, its top). O(m log m) for the
    /// `m` rows measured, whatever the rows, on the calling thread; the
    /// heights it replaces are dropped there too, in O(m), less than the
    /// reorder itself ([`Self::reorder_with`] does both off the UI thread).
    ///
    /// One transaction with [`Self::reorder_with`]'s commit: every call of
    /// `to` runs first, then one write validates that nothing it read
    /// changed — the heights (unwritten since: no row measured, spliced,
    /// added or removed), the anchor, the scroll asked for and the focused
    /// row — and writes all of it, or nothing. `false`: refused, as a `to`
    /// that writes the list (scrolls it, splices it) is; what it wrote
    /// stands, and the caller asks again.
    pub fn reorder(&self, rows: u64, to: impl Fn(u64) -> Option<u64>) -> bool {
        let _command = crate::reactive::LayoutFeedback::command("ListState::reorder");
        // The caller's mapping runs with no list borrowed (it may read this
        // list, or make another): the heights are a persistent tree, taken
        // out in O(1), reordered, put back.
        // Everything read first, before any call of `to`.
        let Some((heights, shape)) = self.read(|s| (s.extents.clone(), s.shape)) else {
            return false;
        };
        let Some(read) = self.read_set() else {
            return false;
        };
        let mut extents = heights.clone();
        extents.reorder(rows, &to);
        let follow = Self::follow_reorder(rows, &to, &read);
        self.commit_reorder(Read::Own { heights, shape }, &read, extents, follow)
            .is_ok()
    }

    /// Where the anchor and the focused row go after the rows moved (`to`,
    /// as [`Self::reorder`] takes it), worked out with nothing written, and
    /// what it was worked out from: the caller's `to` runs here, before the
    /// one write that validates that and applies it.
    fn follow_reorder(rows: u64, to: &dyn Fn(u64) -> Option<u64>, read: &ReadSet) -> Follow {
        let (a, focus) = (read.seen.position.anchor(), read.focus);
        let anchor = match to(a.row).filter(|&r| r < rows) {
            Some(row) => Anchor { row, ..a },
            None => Anchor {
                row: a.row.min(rows.saturating_sub(1)),
                key: None,
                offset: 0.0,
            },
        };
        let focus_row = focus.map(|r| to(r).filter(|&r| r < rows));
        let opening_row = read.seen.opening_row.and_then(|r| to(r).filter(|&r| r < rows));
        Follow {
            stick: read.seen.stick.map(|r| to(r).filter(|&r| r < rows)),
            anchor,
            opening_row,
            focus_row,
            selected: moved_ends(read.seen.selected, |r| to(r).filter(|&r| r < rows)),
        }
    }

    /// The row holding focus now, moved this turn or not: found by the
    /// focused node's key among the rows built while they are still known
    /// by place, else as the last layout noted it. What every operation
    /// that lets go of the rows built reads first ([`forget_built`]).
    fn focus_now(&self) -> FocusNow {
        let Some((window, held)) = self.read(|s| (s.window, s.pins.focus_row())) else {
            return FocusNow(None);
        };
        FocusNow(self.noted_focus(Segments::of(window, &[]), &[]).or(held))
    }

    /// What a reorder reads of the list, taken before any call of the
    /// caller's `to` (Kung and Robinson: the read set is recorded as the
    /// read phase starts), so a `to` that writes the list changes it and
    /// the commit refuses.
    fn read_set(&self) -> Option<ReadSet> {
        let seen = self.read(Seen::of)?;
        let focused = crate::untracked(crate::focus::focused);
        let focus = self.focus_now();
        Some(ReadSet { seen, focus, focused })
    }

    fn bump(&self) {
        if let Some((version, scroll)) = self.read(|s| (s.version, s.scroll)) {
            scroll.mark_feedback();
            version.update(|v| *v = v.wrapping_add(1));
        }
    }

    /// Where the view is to be changed (a scroll asked for, rows moved
    /// under it): the scroll container is put where the window the next
    /// render builds has it, and the list renders again. `kind` is what
    /// the change is to the reader ([`Move`]): a place asked for (every
    /// `scroll_to*`) is a jump; rows moved, spliced, reordered or measured
    /// under the place shown, a window built again, a list held at its
    /// end are rebases, which a gesture and its fling go on through.
    fn moved(&self, kind: Move) {
        // A distant jump writes the window signal before its new band has an offset.
        let _jump = (kind == Move::Jump).then(|| self.peek(|s| s.scroll).map(|scroll| scroll.scroll_scope()));
        let mut window = self.compute();
        let placement = self.peek(|s| {
            if !s.windowed {
                return Some(window);
            }
            let coords = s.coordinates.as_ref()?;
            // A nearby request can assign its new offset in the existing
            // space before the source changes the window. A fresh space
            // is assigned only once its plan has selected an origin.
            if kind != Move::Jump || s.shape != coords.plan.shape {
                return None;
            }
            window.top = coords.pivot.at(&s.extents, window.first);
            let overlaps = window.first < coords.plan.window.last && window.last > coords.plan.window.first;
            (overlaps && fits_list_band(window, &s.extents)).then_some(window)
        });
        if let Some(window) = placement.flatten() {
            self.place(window, kind);
        } else if kind == Move::Jump
            && let Some(scroll) = self.peek(|s| s.scroll)
        {
            // The compositor must retire the old gesture even while the
            // jump waits for the new window's coordinate band.
            scroll.retire_motion();
        }
        self.bump();
    }

    /// Put the scroll container where window `w` shows the viewport (at
    /// the end, as far as the rows reach once measured: the container
    /// clamps it), as `kind` says.
    fn place(&self, w: Window, kind: Move) {
        let Some((end, scroll)) = self.read(|s| (wants_end(s), s.scroll)) else {
            return;
        };
        let local = if end { f32::MAX } else { w.offset() };
        scroll.keep_at((0.0, local), kind);
    }

    /// The window for the anchor as it is. The rows built stay built while
    /// they cover the viewport and half the prefetch margin on each side,
    /// so a scroll back and forth builds nothing (rows that left the
    /// viewport are kept as a pool of their own: their nodes, their caches
    /// and their text, ADR-0008's two-frame rule counting them in use).
    ///
    /// While the compositor scrolls the list, the window also covers how
    /// far it may scroll before the commit after this frame's shows (the
    /// scroll handle's reach, ADR-0015): the compositor scrolls only the
    /// rows committed, and a fling or a busy UI must not reach past them.
    /// Chromium's interest rect and Flutter's `cacheExtent` are the same
    /// margin; this one is sized by the scroll's speed and the UI's latency.
    fn compute(&self) -> Window {
        let reach = self.scroll().map_or(0.0, |h| h.reach().1);
        self.read(|s| compute_at(s, &s.extents, s.position.anchor(), reach, s.stick).window)
            .unwrap_or_default()
    }

    /// After a layout: measure the rows built, move the anchor to where the
    /// viewport is, and whether the window must move (another pass).
    /// `scroll` is its scroll container's handle (its own for life).
    fn laid_out(&self, scroll: ScrollHandle, l: &ScrollLayout, built: Option<&crate::scroll::Built>) -> bool {
        #[cfg(test)]
        LIST_STEPS.with(|c| c.set(c.get().saturating_add(1)));
        #[cfg(feature = "testing")]
        crate::testing::phase::mark("list_take");
        if let Some(b) = built
            && self.take(b).is_none()
        {
            // A structural edit discarded the plan and woke its source.
            // The *next* layout will report the new items' boxes.
            return false;
        }
        let width = l.bounds.width;
        let height = (l.bounds.height - l.padding.top - l.padding.bottom).max(0.0);
        // The anchor: the row at the viewport's top, unless one asked for is
        // not shown yet; the reader's scroll since it was asked is on top
        // of it already ([`Self::poke`], ADR-0032 I5: a jump is an
        // assignment, the reader's scroll after it adds to it).
        let target = crate::compositor::motion::px2(l.pos).1;
        let y = target + l.padding.top;
        #[cfg(feature = "testing")]
        crate::testing::phase::mark("list_measure");
        let publish = crate::reactive::LayoutFeedback::can_relayout();
        let measured = self.write(|s| {
            let (old_width, _) = s.viewport;
            s.viewport = (width, height);
            // The scale this placement was laid out at: the next window is
            // chosen at it (D455 7), so a scale-only change chooses again.
            let scale = if l.scale > 0.0 { l.scale } else { 1.0 };
            #[cfg(test)]
            let scale = if broken(Broken::CachedScale) && s.viewport_path.is_some() {
                s.row_budget.scale
            } else {
                scale
            };
            s.row_budget.scale = scale;
            if s.viewport_path.as_ref() != Some(&l.path) {
                s.viewport_path = Some(l.path.clone());
            }
            s.top = l.bounds.y;
            let w = s.window;
            let built = if s.windowed {
                s.built.keys.len().saturating_add(s.built.gaps.len())
            } else {
                usize::try_from(w.last.saturating_sub(w.first)).unwrap_or(usize::MAX)
            };
            // Only scrolling children can name the viewport's anchor.
            let before = s.built.pins_before.min(l.children.len());
            let rows = before..before.saturating_add(built).min(l.children.len());
            let children = l.children.get(rows.clone()).unwrap_or_default();
            // The row holding focus, by its place among the rows built (a
            // key two rows share names one of them only), in the window or
            // pinned.
            let focus = l
                .children
                .iter()
                .position(|c| c.focus_within)
                .and_then(|j| row_of_child(w, &s.built, j));
            let held = s.pins.focus_row();
            let unpinned = held.is_some_and(|(r, _)| !s.built.segments(w).contains(r)) && focus != held;
            // Through its setter: the window's source reads it, and runs
            // again for it (the rows kept around it, [`Pins`]).
            s.pins.set_focus_row(focus);
            let asked = s.position.request();
            if asked.is_none()
                && !unpinned
                && !s.aligned.is_some_and(|a| a.rev == Some(s.requests))
                && let Some(anchor) = if l.reading_moved {
                    // Placed by the boxes of this layout already.
                    applied_anchor(s, children, y)
                } else {
                    layout_anchor(s, children, y, l.padding.top)
                }
            {
                s.position = Position::Held(anchor);
            }
            // The anchor consumed the old coordinates. This pass will immediately install
            // the measured ones, so none of its row writes needs to preserve the old index.
            let coordinates = s.coordinates.take().map(|mut coords| {
                coords.heights = outputs::HeightSnapshot::Current;
                coords
            });
            if old_width > 0.0 && old_width != width {
                // Heights measured at another width: estimates again.
                let before = s.extents.clone();
                s.extents.reset();
                record_height_structure(s, &before);
                reshaped(s);
            }
            // The rows not built take the mean of those measured, which the
            // heights keep themselves ([`ExtentTree::estimate`]). Every
            // laid-out row contributes, including pins outside the window.
            #[cfg(feature = "testing")]
            let mut laid_out_rows = 0_u64;
            let mut remeasured = false;
            for (j, child) in l.children.iter().enumerate() {
                let item = row_of_child(w, &s.built, j);
                let Some(row) = (if !s.windowed || item.map(|(_, key)| key) == child.key {
                    item.map(|(row, _)| row)
                } else {
                    child
                        .key
                        .and_then(|key| row_keyed(s.built.segments(w), &s.built.keys, &s.built.pins, key))
                }) else {
                    continue;
                };
                #[cfg(feature = "testing")]
                {
                    laid_out_rows = laid_out_rows.saturating_add(1);
                }
                let height = units(child.bounds.height);
                remeasured |= measure_row(s, row, height);
            }
            // D450, D451 C2: in the measure write, before this step chooses
            // the next window and places it; the pivot keeps the rows built
            // where they are, and a list without one is placed again
            // (`Move::Rebase`) from the anchor, which is kept.
            #[cfg(test)]
            let pivot_before = coordinates.as_ref().map(|c| s.extents.offset_of(c.pivot.row));
            let evicted = evict_heights(s, remeasured, publish);
            #[cfg(not(test))]
            let _ = evicted;
            #[cfg(test)]
            if !crate::engine::forking()
                && let Some(hook) = EVICT_HOOK.with(|h| h.borrow().clone())
            {
                hook(EvictCheck {
                    origin: s.position.anchor().row,
                    asked: s.position.request().is_some(),
                    last: !publish,
                    measured: s.extents.measured_rows(),
                    evicted,
                });
            }
            // D455 9: once per list, only when the budget left a row below
            // one device pixel unbuilt, never in a check's fork.
            #[cfg(debug_assertions)]
            if s.built.unbuilt && !s.row_budget.raised && !crate::engine::forking() {
                s.row_budget.raised = true;
                budget_fault(s.row_budget.source, &l.path);
            }
            #[cfg(feature = "testing")]
            crate::testing::note_resize_rows(laid_out_rows);
            s.coordinates = coordinates;
            #[cfg(test)]
            if evicted
                && broken(Broken::EvictNoCompensation)
                && let (Some(coords), Some(before)) = (&mut s.coordinates, pivot_before)
            {
                let moved = offset_delta(before, s.extents.offset_of(coords.pivot.row));
                coords.pivot.y = coords.pivot.y.saturating_add(moved);
                UNPLACED.set(true);
            }
            if let Some(coords) = &s.coordinates {
                s.window.top = coords.pivot.at(&s.extents, w.first);
            }
            if unpinned && publish {
                return Measured::Unpinned;
            }
            Measured::Rows {
                w: s.window,
                revision: s.requests,
                rows,
                refocused: focus != held,
            }
        });
        let (w, revision, rows, refocused) = match measured {
            None => return false,
            Some(Measured::Unpinned) => {
                // Focus left the row kept built for it: it goes.
                self.bump();
                return true;
            }
            Some(Measured::Rows {
                w,
                revision,
                rows,
                refocused,
            }) => (w, revision, rows, refocused),
        };
        #[cfg(feature = "testing")]
        crate::testing::phase::mark("list_settle");
        let (_, reach) = scroll.reach();
        // One step for what the layout settles: run every layout pass of
        // every list, it reads the state once.
        let Some(settled) = self.write(|s| {
            let space_changed = resolve_space(s);
            let follow = EndHold::following(l.pos.1, l.end.1, s.within);
            let at_end = follow != EndHold::Released && (s.windowed || w.last >= s.extents.len());
            // Manual space is part of the scrollable end. A positive
            // anchor hold is only a temporary limit on the reader's range.
            if at_end
                && s.follow
                && s.stick == Stick::Free
                && !space_changed
                && !matches!(s.end_space, EndSpace::Held(room) if room > 0)
            {
                s.stick = Stick::End;
            }
            // The wheel lands where the reader put it. A later increase
            // of the range, including an append outside this window, follows.
            let following = s.stick == Stick::End;
            s.near_end = (following && at_end && matches!(follow, EndHold::Near(_)))
                .then(|| total(s, &s.extents).saturating_sub(u64::from(units(height))));
            let wants_end = wants_end(s);
            s.to_end = match (s.to_end.active(), at_end) {
                (true, true) => EndJump::Reached(crate::reactive::frame_number()),
                (true, false) => EndJump::Pending,
                (false, _) => EndJump::Idle,
            };
            let hold_end = match (at_end, following, s.to_end) {
                (true, true, _) => Some(follow),
                (true, false, EndJump::Reached(frame)) => Some(EndHold::ThroughFrame(frame)),
                _ => None,
            };
            let settled = Settled {
                space_changed,
                thumb: (!s.no_scrollbar.get_untracked()).then(|| (s.thumb, thumb_geometry(s, l.offset.1, height))),
                fit: s.fit.map(|max| {
                    let rows = crate::convert::f64_to_f32(pixels(total(s, &s.extents))).min(max);
                    (s.height, rows, s.initial_fit)
                }),
                at_end,
                wants_end,
                hold_end,
                next: Window::default(),
                regapped: false,
            };
            s.pinned = at_end;
            let span = compute_at(s, &s.extents, s.position.anchor(), reach, s.stick);
            // Another choice of the rows in the same span builds again.
            let regapped = s.windowed && span.gaps != s.built.gaps;
            let mut next = span.window;
            if let Some(coords) = &s.coordinates {
                next.top = coords.pivot.at(&s.extents, next.first);
            }
            Settled {
                next,
                regapped,
                ..settled
            }
        }) else {
            return false;
        };
        if let Some(hold) = settled.hold_end {
            // Re-arm persistent follow when a wheel lands back at the end.
            scroll.hold_end_y(hold);
        }
        let thumb_moved = settled
            .thumb
            .is_some_and(|(signal, geometry)| set_changed(signal, geometry));
        let fitted = settled.fit.is_some_and(|(signal, h, initial)| {
            let changed = signal.get_untracked().unwrap_or(initial) != h;
            if changed || crate::reactive::LayoutFeedback::holds() {
                set_changed(signal, Some(h));
            }
            changed
        });
        let (at_end, wants_end, next, regapped) = (settled.at_end, settled.wants_end, settled.next, settled.regapped);
        let placed = if wants_end {
            at_end
        } else {
            (next.offset() - target).abs() <= PLACED
        };
        // Broken::EvictNoCompensation: the rows the eviction moved are not
        // placed again.
        #[cfg(test)]
        let placed = (placed || UNPLACED.replace(false)) && !broken(Broken::NeverPlaced);

        let windowed = self.peek(|s| s.windowed) == Some(true);
        let rewindow = next.first != w.first || next.last != w.last || regapped;
        let needs_origin = windowed
            && self.peek(|s| {
                s.coordinates.is_some()
                    && !fits_list_band(next, &s.extents)
                    && next.top != rebased_top(&s.extents, next.first)
            }) == Some(true);
        let rebuild = windowed && (rewindow || needs_origin || settled.space_changed);
        let retry = rebuild || rewindow || !placed;
        if retry && crate::reactive::LayoutFeedback::ask_round() {
            // The window held since a frame that was cut is chosen again.
            self.poke(|s| s.rewindow = false);
            if !rebuild {
                // A windowed rebuild places its own plan on the next pass.
                if !windowed {
                    self.write(|s| s.window = next);
                }
                self.place(next, Move::Rebase);
            }
            self.bump();
            return true;
        }
        // The rows built still cover it: nothing to build. Unless focus
        // moved, the rows they pin are those built.
        if cfg!(debug_assertions) && !refocused && !retry {
            self.check_pins(w);
        }
        #[cfg(feature = "testing")]
        crate::testing::phase::mark("list_hook");
        let Some(outputs) = self.write(|s| {
            // The cap defers a different window, never measurement of
            // the rows in this one. Derive the anchor from the actual boxes.
            s.rewindow = retry;
            // Cut in a state it was cut in before, it only goes round: it
            // keeps this window until something changes.
            let stalled = if retry {
                let cut = (w, next, s.extents.extent());
                s.cut.get_or_insert_default().stalled(cut)
            } else {
                s.cut = None;
                false
            };
            s.window = if retry { w } else { next };
            s.settled_end = (s.windowed || w.last >= s.extents.len()).then(|| SettledEnd {
                pos: l.pos.1,
                max: l.end.1,
                data_max: total(s, &s.extents).saturating_sub(u64::from(units(height))),
            });
            let visible_top = l.offset.1 + l.padding.top;
            let applied = (s.requests == revision)
                .then(|| applied_anchor(s, l.children.get(rows.clone()).unwrap_or_default(), visible_top))
                .flatten();
            let mut respan = false;
            if let Some(anchor) = applied {
                let asked = s.position.request().is_some();
                s.position = Position::Held(anchor);
                // D455 5: the target was built because the request placed
                // the top. Applied, the rows built are the geometry's again,
                // as a cold plan builds them: another pass when they differ.
                if asked && s.windowed {
                    let span = compute_at(s, &s.extents, anchor, reach, s.stick);
                    respan = span.window.first != w.first || span.window.last != w.last || span.gaps != s.built.gaps;
                }
            }
            if let Stick::Row {
                row,
                hold: Hold::UntilPlaced,
                ..
            } = s.stick
                && applied.is_some()
                && s.extents.is_measured(row)
            {
                s.stick = Stick::Free;
            }
            let top = pixels(s.extents.offset_of(w.first)) + f64::from(l.offset.1) - f64::from(list_pixels(w.top));
            let view = ListView {
                width,
                viewport: height,
                top,
                extent: pixels(s.extents.extent()),
                // A sibling may have changed the request since this plan was laid out.
                end_space: s
                    .planned
                    .as_ref()
                    .map_or(0.0, |(_, plan)| pixels(plan.end_space.units())),
            };
            let laid_out: Rc<[RowLayout]> = l
                .children
                .iter()
                .enumerate()
                .filter_map(|(j, child)| {
                    let (row, _) = row_of_child(w, &s.built, j)?;
                    let row_top = if rows.contains(&j) {
                        child.bounds.y - visible_top
                    } else {
                        crate::convert::f64_to_f32(pixels(s.extents.offset_of(row)) - top)
                    };
                    Some(RowLayout {
                        row,
                        top: row_top,
                        height: child.bounds.height,
                    })
                })
                .collect();
            (
                s.outputs,
                outputs::Publication::capture(s, view, laid_out),
                respan,
                stalled,
            )
        }) else {
            return false;
        };
        let (outputs, publication, respan, stalled) = outputs;
        let wheels = scroll.accepted_steps();
        if !publish {
            let list = *self;
            if retry {
                let rows = self.peek(|s| s.row_budget.source.map(|source| source.site));
                crate::reactive::LayoutFeedback::cut(rows.flatten());
            }
            crate::reactive::LayoutFeedback::defer(Box::new(move || {
                if list.is_alive() {
                    if retry && !stalled {
                        list.poke(|s| s.rewindow = false);
                    }
                    outputs.publish(list, publication, wheels);
                    if list.is_alive() && (refocused || (!stalled && (retry || respan))) {
                        list.bump();
                    }
                }
            }));
            return true;
        }
        outputs.publish(*self, publication, wheels);
        if respan {
            self.bump();
            return true;
        }
        thumb_moved | fitted | refocused
    }

    /// The referee of what a plan reads (debug builds): once a layout
    /// settles on window `w` with focus where it was, and the plan built
    /// was worked out at the version standing (no input told a change
    /// since, which a sibling's layout callback may have through a setter:
    /// the source runs again for it), the rows built outside it are those
    /// the pins name ([`pin_rows`], the plan's own rule): the inputs
    /// behind the version as they stand, those the source tracks by their
    /// own signals as the plan read them ([`Signalled`]). A pin input
    /// that changed without telling the version leaves the rows built for
    /// the old one, and this says so here instead of a row going missing
    /// later.
    fn check_pins(&self, w: Window) {
        let Some((focus, around, set_active, built, version, at, prepared)) = self.read(|s| {
            (
                s.pins.focus_row(),
                s.pins.around(),
                s.pins.active(),
                Rc::clone(&s.built),
                s.version,
                s.planned_at,
                prepared_rows(s),
            )
        }) else {
            return;
        };
        if crate::reactive::untracked(|| version.get()) != at {
            return;
        }
        // The inputs the source tracks by their own signals, as the plan
        // read them (a change of one since reruns it); those behind the
        // version, as they stand.
        let read = &built.read;
        let active = read.active.unwrap_or(set_active);
        let mut want = pin_rows(
            focus.map(|(r, _)| r),
            active,
            around,
            read.selected,
            built.segments(w),
            read.rows,
            prepared,
        );
        want.extend_from_slice(&read.headings);
        want.sort_unstable();
        want.dedup();
        let have: Vec<u64> = built.pins.iter().map(|(r, _)| *r).collect();
        assert_eq!(
            have, want,
            "a list's pinned rows are not those its pins name: a plan input changed without bumping its version"
        );
    }

    /// The anchor kept on its key after the data moved under it, over
    /// `len` rows; `None` when it stays where it is.
    fn followed(&self, len: u64, key: &dyn Fn(u64) -> ElementKey) -> Option<Anchor> {
        let a = self.read(|s| s.position.anchor())?;
        let k = a.key?;
        let row = locate(a.row, k, len, key)?;
        (row != a.row).then_some(Anchor { row, ..a })
    }

    /// Match the heights to `rows` rows: rows added or removed at the end.
    fn sync_len(&self, rows: u64) {
        self.write(|s| {
            let len = s.extents.len();
            if len != rows {
                let before = s.extents.clone();
                resize(&mut s.extents, rows);
                record_height_structure(s, &before);
                // Rows added at the end move none; rows removed there go.
                if rows < len {
                    reshaped(s);
                }
            }
        });
    }

    /// What a render builds from the state as it stands and the data it is
    /// given, `rows` rows keyed `key`: worked out, nothing written (the
    /// layout hook takes it in, [`Self::take`]).
    fn plan(&self, source: &dyn ListRows, key: &dyn Fn(u64) -> ElementKey) -> Plan {
        let rows = source.row_count();
        let followed = self.followed(rows, key);
        let policy = self.peek(|s| s.stick).unwrap_or_default();
        let stick = match policy {
            Stick::Row { key: Some(k), .. } => policy.map(|row| locate(row, k, rows, key)),
            _ => policy.map(|row| (row < rows).then_some(row)),
        };
        let reach = self.scroll().map_or(0.0, |h| h.reach().1);
        let (span, total, focus_row, rev, shape, ext, coordinates, anchor, end_space) = self
            .read(|s| {
                // The heights as the data has them: rows added or removed at the end.
                let resized = (s.extents.len() != rows).then(|| {
                    let mut ext = s.extents.clone();
                    resize(&mut ext, rows);
                    ext
                });
                let ext = resized.as_ref().unwrap_or(&s.extents);
                let window = compute_at(s, ext, followed.unwrap_or(s.position.anchor()), reach, stick);
                let end_space = stick.space(ext, viewport_height(s)).unwrap_or(s.end_space);
                (
                    window,
                    ext.extent().saturating_add(end_space.units()),
                    s.pins.focus_row(),
                    s.requests,
                    s.shape,
                    Some(ext.clone()),
                    s.coordinates
                        .as_ref()
                        .map(|coords| (coords.clone(), coords.heights.tree(&s.extents).into_owned())),
                    followed.unwrap_or(s.position.anchor()),
                    end_space,
                )
            })
            .unwrap_or_default();
        // During the last placement only the engine's measured model
        // advances. Keep the applied range and origin until the next frame,
        // still resolving the source's keys and pins independently.
        let held = self
            .peek(|s| {
                let p = &s.planned.as_ref()?.1;
                (s.rewindow && p.rows == rows && p.shape == shape && p.rev == rev).then(|| Rc::clone(p))
            })
            .flatten();
        let Span {
            mut window,
            mut gaps,
            mut unbuilt,
        } = span;
        if let Some(p) = &held {
            window = p.window;
            gaps.clone_from(&p.gaps);
            unbuilt = p.unbuilt;
        }
        let keys: Vec<ElementKey> = Segments::of(window, &gaps).rows().map(key).collect();
        let (pivot, rebased) = if let Some(p) = &held {
            (p.pivot, p.rebased)
        } else {
            ext.as_ref().map_or((None, false), |ext| {
                window_pivot(coordinates.as_ref(), &mut window, &gaps, ext, &keys, anchor)
            })
        };
        let segments = Segments::of(window, &gaps);
        let focus = self.noted_focus(segments, &keys).or(focus_row);
        let selected = self.selected_rows(segments, &keys, rows, key);
        let ends = selected.map(|((a, _), (b, _))| (a, b));
        let (focus, pins, read) = self.pins_for(focus, ends, segments, rows, source, key);
        let pins_before = pins.iter().take_while(|(r, _)| *r < window.first).count();
        // The rows below the column: past the window and the pins laid in it.
        let laid = window.last.saturating_add(
            u64::try_from(continuing_pins(
                window.last,
                pins.get(pins_before..).unwrap_or_default(),
            ))
            .unwrap_or(u64::MAX),
        );
        let tail = ext
            .as_ref()
            .filter(|_| laid < rows)
            .map_or(0, |ext| total.saturating_sub(ext.offset_of(laid)));
        let head = ext.as_ref().map_or(0, |ext| ext.offset_of(window.first));
        let (head, tail, end_space) = held
            .as_ref()
            .map_or((head, tail, end_space), |p| (p.head, p.tail, p.end_space));
        Plan {
            stick,
            end_space,
            rows,
            followed,
            window,
            pivot,
            rebased,
            shape,
            keys,
            gaps,
            unbuilt,
            pins,
            pins_before,
            focus,
            selected,
            total,
            head,
            tail,
            rev,
            read,
        }
    }

    /// The typed column takes its plan at reconciliation, before laying
    /// out the rows. A later hook can only use geometry from that plan.
    fn take(&self, built: &crate::scroll::Built) -> Option<bool> {
        if built.is::<Windowed>() {
            let took = self.peek(|s| s.planned.as_ref().is_some_and(|(n, _)| s.taken == Some(*n)))?;
            return took.then_some(false);
        }
        Some(false)
    }

    fn take_window(&self, pivot: Option<Pivot>) -> Option<()> {
        let (number, p) = self.peek(|s| s.planned.clone()).flatten()?;
        let (taken, current) = self.peek(|s| (s.taken, s.requests == p.rev && s.shape == p.shape))?;
        if taken == Some(number) {
            return Some(());
        }
        // A row view can issue a newer request while the children mount.
        if !current {
            return None;
        }
        self.sync_len(p.rows);
        #[cfg(test)]
        if p.rebased && !crate::engine::forking() {
            REBASES.set(REBASES.get().saturating_add(1));
        }
        let kind = self.poke(|s| {
            s.taken = Some(number);
            // A wheel may have released the policy since the source ran.
            if matches!(s.stick, Stick::Row { .. }) {
                s.stick = p.stick;
                s.end_space = p.end_space;
            }
            if let Some(a) = p.followed {
                *s.position.anchor_mut() = a;
                ask(s, None, false);
            }
            s.window = p.window;
            s.coordinates = pivot.map(|pivot| Coordinates {
                pivot,
                plan: Rc::clone(&p),
                heights: outputs::HeightSnapshot::Current,
            });
            let rows = BuiltRows {
                keys: &p.keys,
                gaps: &p.gaps,
                unbuilt: p.unbuilt,
                pins: &p.pins,
                pins_before: p.pins_before,
            };
            Built::set(&mut s.built, rows, p.read.clone());
            s.pins.adopt_focus_row(p.focus);
            s.pins.adopt_selected(p.selected);
            p.rebased
                || p.followed.is_some()
                || s.position.request().is_some()
                || s.to_end.active()
                || s.stick != Stick::Free
        })?;
        if kind {
            // Scroll requests already in the old coordinate band were
            // assigned by moved(). Equal offsets do not cause a write.
            self.place(p.window, Move::Rebase);
        }
        Some(())
    }

    /// Show the thumb, and hide it [`THUMB_SHOWN_MS`] after the last call:
    /// each call moves the deadline, and one timer at most is out for it
    /// (a wheel at 120 Hz queues one, not one an event).
    fn show_thumb(&self) {
        let shown_for = std::time::Duration::from_millis(THUMB_SHOWN_MS);
        let deadline = crate::clock::current_time().saturating_add(shown_for);
        let Some((shown, out, released_rows)) = self.write(|s| {
            // A wheel against an edge takes over even if it added no pixels.
            let released_rows = end_alignment(s);
            if matches!(s.stick, Stick::Row { .. }) {
                s.stick = Stick::Free;
            }
            s.hide_at = deadline;
            (s.thumb_shown, std::mem::replace(&mut s.hiding, true), released_rows)
        }) else {
            return;
        };
        if !shown.get_untracked() {
            shown.set(true);
        }
        if released_rows {
            self.bump();
        }
        if !out {
            self.hide_thumb_after(shown_for);
        }
    }

    /// The one timer hiding the thumb: at the latest deadline, or, moved
    /// since it was set, again for what is left of it.
    fn hide_thumb_after(&self, wait: std::time::Duration) {
        let me = *self;
        crate::clock::after(wait, move || {
            let now = crate::clock::current_time();
            let Some((shown, left, dragging)) = me.peek(|s| (s.thumb_shown, s.hide_at.saturating_sub(now), s.dragging))
            else {
                return;
            };
            if left > std::time::Duration::ZERO {
                me.hide_thumb_after(left);
                return;
            }
            me.write(|s| s.hiding = false);
            if !dragging {
                shown.set(false);
            }
        });
    }

    /// Move the thumb to put its top at `y` (window pixels).
    fn drag_thumb(&self, e: &DragEvent) {
        self.write(|s| s.dragging = !e.phase.is_last());
        self.show_thumb();
        match e.phase {
            DragPhase::Start => {
                self.write(|s| s.grab = e.y - e.bounds.y);
            }
            // Cancelled, the list stays where the moves put it.
            DragPhase::Cancel => {}
            DragPhase::Move | DragPhase::End => {
                let fraction = self.read(|s| {
                    let (_, vp) = s.viewport;
                    let thumb = thumb_height(vp, pixels(total(s, &s.extents)));
                    let track = (vp - thumb - 2.0 * THUMB_INSET).max(1.0);
                    let top = e.y - s.grab - s.top - THUMB_INSET;
                    f64::from((top / track).clamp(0.0, 1.0))
                });
                if let Some(fraction) = fraction {
                    self.scroll_to_fraction(fraction);
                }
            }
        }
    }
}

impl Windowed {
    /// Whether the list stays where its reader is: nothing has asked it for
    /// a place, and it holds no row at one.
    pub(crate) fn rests(&self) -> bool {
        self.0
            .peek(|s| {
                s.position.request().is_none()
                    && s.alignment.is_none()
                    && !s.to_end.active()
                    && !matches!(s.stick, Stick::Row { .. })
            })
            .unwrap_or(false)
    }

    pub(crate) fn outside_motion_units(&self) -> (i64, i64) {
        let per_unit = crate::compositor::motion::PER_PX
            .checked_div(i64::from(units(1.0)))
            .unwrap_or(0);
        let motion = |n| i64::try_from(n).unwrap_or(i64::MAX).saturating_mul(per_unit);
        self.0
            .peek(|s| s.planned.as_ref().map(|(_, p)| (motion(p.head), motion(p.tail))))
            .flatten()
            .unwrap_or_default()
    }

    pub(crate) fn watch_plan(&self) {
        if let Some(version) = self.0.peek(|s| s.version) {
            version.with(|_| ());
        }
    }

    /// Resolve a pivot against mounted, in-flow children before the
    /// solver asks the column for its final layout.
    pub(crate) fn layout_origin(
        &self,
        children: impl Iterator<Item = (usize, ElementKey)>,
        detached: bool,
    ) -> (usize, i64) {
        let origin = self
            .0
            .peek(|s| {
                let p = &s.planned.as_ref()?.1;
                let pivot = p.pivot?;
                let mut first = None;
                for (index, key) in children {
                    if key == pivot.key {
                        return Some((index, pivot));
                    }
                    first = first.or(Some((index, key)));
                }
                // A panicking view is absent. Use a mounted key's position
                // as described by the same plan.
                let (index, key) = first?;
                let row = row_keyed(p.segments(), &p.keys, &[], key)?;
                let y = pivot.at(&s.extents, row);
                Some((index, Pivot { key, row, y }))
            })
            .flatten();
        if !detached {
            self.0.take_window(origin.map(|(_, pivot)| pivot));
        }
        origin.map_or((0, 0), |(index, pivot)| (index, pivot.y))
    }
}

fn planned_part(s: &State, part: PartAt) -> Option<(&Plan, KeyedRow)> {
    let plan = s.planned.as_ref()?.1.as_ref();
    let children = plan.keys.len().saturating_add(plan.gaps.len());
    let row = match part.child.checked_sub(plan.pins_before) {
        None => plan.pins.get(part.child).copied(),
        Some(i) if i < children => match plan.segments().child(i)? {
            Child::Row(index, row) => Some((row, *plan.keys.get(index)?)),
            Child::Gap(_) => None,
        },
        Some(i) => plan
            .pins
            .get(plan.pins_before.saturating_add(i.saturating_sub(children)))
            .copied(),
    }?;
    Some((plan, row))
}

impl ScrollOwner for ListState {
    fn alignment_overlays(&self) -> (Option<crate::NodeRef>, Option<crate::NodeRef>) {
        self.peek(|s| s.alignment_overlays).unwrap_or_default()
    }

    fn overlay_insets(&self, part: PartAt, y: f32, (top, bottom): (f32, f32)) -> (f32, f32) {
        self.peek(|s| {
            if (top, bottom) == (0.0, 0.0) {
                return None;
            }
            let (plan, _) = planned_part(s, part)?;
            let (local, max) = part.scroll_at(y);
            // The scan's room saturates before the actual edges. Use the
            // measured window for its own scroll range and the extents
            // for the rows outside it, as the list does for its controls.
            let ext = &s.extents;
            let at = |row: u64| {
                let missing = row.saturating_sub(ext.len()).saturating_mul(u64::from(ext.estimate()));
                ext.offset_of(row.min(ext.len())).saturating_add(missing)
            };
            let top =
                if top > 0.0 && pixels(at(plan.window.first)) + local - f64::from(list_pixels(plan.window.top)) > 0.5 {
                    top
                } else {
                    0.0
                };
            let bottom =
                if bottom > 0.0 && pixels(at(plan.rows).saturating_sub(at(plan.window.last))) + (max - local) > 0.5 {
                    bottom
                } else {
                    0.0
                };
            Some((top, bottom))
        })
        .flatten()
        .unwrap_or_default()
    }

    fn room(&self) -> Option<Room> {
        self.peek(|s| s.aligned.map(|a| a.room)).flatten()
    }

    fn opening(&self) -> Option<OverOpening> {
        self.peek(|s| {
            let alignment = s.alignment?;
            Some(OverOpening {
                revision: alignment.revision,
                width: alignment.extension.map(|(_, width)| width),
            })
        })
        .flatten()
    }

    fn fill(
        &self,
        part: PartAt,
        needs: (f64, f64),
        available: f64,
        (top, bottom): (f32, f32),
        height: &dyn Fn(usize) -> Option<f32>,
        rebuilds: u8,
    ) -> Option<Fill> {
        self.peek(|s| {
            let alignment = s.alignment?;
            let (plan, (row, _)) = planned_part(s, part)?;
            let w = plan.window;
            if plan.rev != s.requests
                || row != alignment.row.min(plan.rows.saturating_sub(1))
                || !(w.first..w.last).contains(&row)
            {
                return None;
            }
            let (children, held) = plan.held();
            let half = (f64::from(part.height) / 2.0).min(available / 2.0);
            let overlay = |inset: f32, room_in_row: f64| {
                let inset = f64::from(inset).min(available);
                let need = (inset + half).min(available - half) - room_in_row;
                (inset > 0.0 && need > 0.0).then_some((need, available + inset))
            };
            let (above, up, add_up) = scan_alignment_side(
                (children.start..part.child).rev().map_while(height),
                needs.0,
                overlay(top, f64::from(part.in_row)),
                held.start,
                rebuilds,
            );
            let (below, down, add_down) = scan_alignment_side(
                (part.child.saturating_add(1)..children.end).map_while(height),
                needs.1,
                overlay(bottom, f64::from(part.row_height) - f64::from(part.in_row)),
                plan.rows.saturating_sub(held.end),
                rebuilds,
            );
            Some(Fill {
                room: Room {
                    above: above + f64::from(part.in_row),
                    below: below + f64::from(part.row_height) - f64::from(part.in_row)
                        + if down == Reach::End {
                            pixels(plan.end_space.units())
                        } else {
                            0.0
                        },
                    up,
                    down,
                },
                more: (add_up, add_down),
            })
        })
        .flatten()
    }

    fn align(&self, part: PartAt, y: f32, room: Room) {
        let Some((scroll, local)) = self
            .poke(|s| {
                let (plan, (row, key)) = planned_part(s, part)?;
                let alignment = s.alignment?;
                if plan.rev != s.requests || row != alignment.row.min(plan.rows.saturating_sub(1)) {
                    return None;
                }
                let local = crate::convert::f64_to_f32(part.scroll_at(y).0);
                // The rows it measured, pinned ones past a side's cap
                // included, stay held until a new scroll takes over.
                let (_, held) = plan.held();
                let window = Window {
                    first: held.start,
                    last: held.end,
                    local: local - list_pixels(plan.window.top),
                    ..plan.window
                };
                *s.position.anchor_mut() = Anchor {
                    row,
                    key: Some(key),
                    offset: crate::convert::f64_to_f32(
                        f64::from(local) - f64::from(part.row_top) + f64::from(part.content_start),
                    ),
                };
                s.alignment = None;
                ask(s, None, false);
                s.aligned = Some(Aligned {
                    room,
                    part: s.position.anchor(),
                    window,
                    rev: Some(s.requests),
                    prepared: alignment.prepared,
                });
                Some((s.scroll, local))
            })
            .flatten()
        else {
            return;
        };
        scroll.keep_at((0.0, local), Move::Jump);
    }

    fn extend_alignment_window(&self, part: PartAt, width: f32, more: (u64, u64)) {
        let widened = self
            .poke(|s| {
                let (plan, (row, _)) = planned_part(s, part)?;
                let alignment = s.alignment?;
                if plan.rev != s.requests || row != alignment.row.min(plan.rows.saturating_sub(1)) {
                    return None;
                }
                let w = plan.window;
                let (_, held) = plan.held();
                s.alignment = Some(Alignment {
                    extension: Some((
                        Window {
                            first: held.start.saturating_sub(more.0),
                            last: held.end.saturating_add(more.1).min(plan.rows),
                            ..w
                        },
                        width,
                    )),
                    ..alignment
                });
                Some(())
            })
            .flatten()
            .is_some();
        if widened {
            self.bump();
        }
    }
}

/// Keep the original room scan's answer for placement. An overlay may
/// request more rows in the same extension rounds for the final scroll.
fn scan_alignment_side(
    heights: impl Iterator<Item = f32> + Clone,
    need: f64,
    overlay: Option<(f64, f64)>,
    unseen: u64,
    round: u8,
) -> (f64, Reach, u64) {
    let (sum, reach, mut more) = scan_alignment(heights.clone(), need, need, unseen, round);
    if let Some((need, budget)) = overlay
        && need > sum
        && reach != Reach::End
    {
        more = more.max(scan_alignment(heights, need, budget, unseen, round).2);
    }
    (sum, reach, more)
}

/// Measure outward from the part. The second extension spends the
/// remaining counted pixels one row at a time, so it cannot need a third.
fn scan_alignment(
    heights: impl Iterator<Item = f32>,
    need: f64,
    budget: f64,
    unseen: u64,
    round: u8,
) -> (f64, Reach, u64) {
    let mut sum = 0.0;
    let mut counted = 0.0;
    let mut least = f64::INFINITY;
    if need <= 0.0 {
        return (0.0, Reach::Enough, 0);
    }
    let mut heights = heights.peekable();
    while let Some(height) = heights.next() {
        let height = f64::from(height);
        sum += height;
        let cost = height.max(1.0);
        counted += cost;
        least = least.min(cost);
        if sum >= need {
            return (sum, Reach::Enough, 0);
        }
        if unseen == 0 && heights.peek().is_none() {
            return (sum, Reach::End, 0);
        }
        if counted >= budget {
            return (sum, Reach::Capped, 0);
        }
    }
    if unseen == 0 {
        return (sum, Reach::End, 0);
    }
    let remaining = budget - counted;
    let add = if round == 0 {
        (need - sum) / if least.is_finite() { least } else { 1.0 }
    } else {
        remaining
    };
    (
        sum,
        Reach::Capped,
        crate::convert::f64_to_u64(add.min(remaining).ceil()).min(unseen),
    )
}

/// A scroll container's thumb height over `extent` pixels of content.
fn thumb_height(viewport: f32, extent: f64) -> f32 {
    if extent <= 0.0 {
        return viewport;
    }
    crate::convert::f64_to_f32(f64::from(viewport) * f64::from(viewport) / extent).max(MIN_THUMB)
}

/// The thumb's paint: the text colour at a quarter, as a scroll container's.
fn thumb_ink() -> BackgroundImage {
    let ink = StopColor::Current {
        lightness_floor: 0.0,
        lightness_lift: 0.0,
        alpha_scale: 0.25,
        alpha_add: 0.0,
    };
    LinearGradient {
        angle: 180.0,
        stops: [
            Stop {
                color: ink,
                at: Calc::fraction(0.0),
            },
            Stop {
                color: ink,
                at: Calc::fraction(1.0),
            },
        ]
        .into(),
    }
    .into()
}

/// The physical row owns the slot. Layout assigns it to the outermost
/// semantic item after component and control ranges have been placed.
fn row_wrapper(mut d: Div, el: Element, mut source: crate::access::RowSource) -> Div {
    if let Element::Instance(component) = &el {
        source.component = component.name;
    }
    d.common.virtual_row = Some(source);
    d.child(el)
}

/// List `s`'s scrollbar thumb, drawn while `hidden()` does not hold.
fn thumb(s: ListState, hidden: impl Fn() -> bool + 'static) -> Div {
    // The bindings read through the handle, not the signals it holds: a
    // binding may run once more after the list's owner ended (its element
    // still in a tree being replaced), and a list gone is inert.
    let geometry = move || s.peek(|st| st.thumb).and_then(|t| t.get());
    let shown = move || s.peek(|st| st.thumb_shown).is_some_and(|t| t.get());
    div()
        .named("virtual-list-thumb")
        .position(crate::prelude::Position::Absolute)
        .right(THUMB_RIGHT)
        .width(THUMB_WIDTH)
        .radius(THUMB_WIDTH / 2.0)
        .background_image(thumb_ink())
        .top(move || geometry().map_or(0.0, |(y, _)| y))
        .height(move || geometry().map_or(0.0, |(_, h)| h))
        // Shown at once, faded out.
        .opacity(move || if shown() { 1.0 } else { 0.0 })
        .duration_ms(move || if shown() { 0.0 } else { THUMB_FADE_MS })
        .ease(Easing::Linear)
        .transition(crate::motion::Properties::OPACITY)
        .display(move || {
            if !hidden() && geometry().is_some() {
                Display::Block
            } else {
                Display::None
            }
        })
        .on_drag(move |e| s.drag_thumb(e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Scenario;
    use crate::element::{IntoElement, text};
    use crate::inspect::OUTSIDE;
    use crate::layout::Content;
    use std::cell::Cell;

    const ROWS: u64 = 10_000_000;

    pub(super) fn zero_run(n: u64, head: f32) -> ListState {
        let list = ListState::new(24.0);
        list.sync_len(n.saturating_add(2));
        list.write(|s| {
            s.viewport = (300.0, 400.0);
            s.extents.set(0, units(head));
            for row in 1..=n {
                s.extents.set(row, 0);
            }
            s.extents.set(n.saturating_add(1), units(500.0));
        });
        list
    }

    #[test]
    fn row_budget_prefetch_probe_1154() {
        for n in [64, 8_192, 65_536] {
            let list = zero_run(n, 401.0);
            let plan = || list.plan(&|| n + 2, &|i| i);
            assert_eq!(plan().keys.len(), usize::try_from((n + 2).min(257)).unwrap(), "N={n}");
            list.set_prefetch(0.0);
            assert_eq!(plan().keys, [0]);
            let w = list
                .peek(|s| compute_at(s, &s.extents, s.position.anchor(), 3000.0, s.stick).window)
                .unwrap();
            assert_eq!(w.last - w.first, (n + 2).min(257), "compositor reach, N={n}");
            list.scroll_to_end();
            let w = list
                .peek(|s| compute_at(s, &s.extents, s.position.anchor(), -3000.0, s.stick).window)
                .unwrap();
            assert_eq!(
                (w.first, w.last),
                ((n + 2).saturating_sub(257), n + 2),
                "upward reach, N={n}"
            );
            list.dispose();
        }
    }

    #[test]
    fn row_budget_visible_run_and_index_reach() {
        let list = zero_run(2048, 100.0);
        list.set_prefetch(0.0);
        let plan = || list.plan(&|| 2050, &|i| i);
        let first = plan();
        // D455 2: both rows a device pixel tall, then 399 empty rows from
        // the top; the 500 px row past the gap is built, at its offset.
        let expected: Vec<u64> = (0..400).chain([2049]).collect();
        assert_eq!(first.keys, expected);
        assert_eq!(
            first.gaps,
            [Gap {
                first: 400,
                last: 2049,
                extent: 0
            }]
        );
        list.write(|s| {
            s.window = first.window;
            let rows = BuiltRows {
                keys: &first.keys,
                gaps: &first.gaps,
                ..BuiltRows::default()
            };
            Built::set(&mut s.built, rows, Signalled::default());
        });
        // Row 1700 is in view but not built: the asked target is built
        // besides V while the request stands (D455 5).
        assert!(list.scroll_into_view_inset(1700, 0.0, 0.0));
        let next = plan();
        assert!(next.keys.contains(&1700));
        assert_eq!(next.keys.len(), 402);
        list.dispose();
    }

    #[test]
    fn row_budget_zero_viewport_keeps_the_opening_preparation_margin() {
        let list = ListState::new(24.0);
        list.sync_len(1000);
        list.write(|s| {
            s.viewport_path = Some(crate::geometry::NodePath::default());
            s.viewport = (300.0, 0.0);
        });
        // The unopened popup prepares two provisional 600 px bands.
        // Its 50 offscreen neighbours fit within the margin allowance.
        assert_eq!(list.plan(&|| 1000, &|i| i).keys, (0..51).collect::<Vec<_>>());
        list.dispose();
    }

    #[test]
    fn list_coords_plan_cannot_publish_a_pivot_after_a_request_or_disposal() {
        let list = ListState::new(24.0);
        list.sync_len(1_000);
        let marker = Windowed(list);
        let plan = list.plan(&|| 1_000, &|i| i);
        let pivot = plan.pivot.expect("plan pivot");
        LISTS.with_borrow(|lists| {
            lists.write(list.0, |s| {
                s.planned = Some((1, Rc::new(plan)));
            })
        });
        list.scroll_to_row(500);
        let _ = marker.layout_origin([(0, pivot.key)].into_iter(), false);
        assert!(list.peek(|s| s.coordinates.is_none() && s.taken.is_none()).unwrap());
        assert_eq!(list.peek(|s| s.position.anchor().row), Some(500));
        assert_eq!(list.anchor().row, 0, "no publication before placement");

        list.dispose();
        assert_eq!(marker.layout_origin([(0, pivot.key)].into_iter(), false), (0, 0));
        assert!(list.take_window(Some(pivot)).is_none());
    }

    #[test]
    fn list_coords_a_panicking_view_cannot_be_the_mounted_pivot() {
        let list = ListState::new(24.0);
        let mut s = Scenario::measuring(
            move || {
                virtual_each(
                    &list,
                    || 10_000,
                    |i| i,
                    |row| {
                        assert_ne!(row.key(), 500, "row view panicked");
                        div().height(24.0)
                    },
                )
            },
            96,
            96,
            1.0,
        )
        .unwrap();
        s.settle().unwrap();
        s.act("jump onto the panicking row", || list.scroll_to_row(500));
        let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| s.settle()));
        assert!(failed.is_err(), "the test pipeline reports the contained view panic");
        let pivot = s
            .read(|| list.peek(|s| s.coordinates.as_ref().map(|c| c.pivot)).flatten())
            .expect("another mounted row is the pivot");
        assert_ne!(pivot.key, 500);
        s.act("scroll again after the fault", || list.scroll_to_row(8_000));
        s.check_cold(true);
        s.settle().unwrap();
        assert_eq!(s.read(|| list.anchor().row), 8_000);
    }

    #[cfg(debug_assertions)]
    #[test]
    fn list_coords_cold_plan_leaves_the_live_pivot_untouched() {
        let list = ListState::new(24.0);
        let mut s = Scenario::measuring(
            move || virtual_each(&list, || 1_000, |i| i, |_| div().height(24.0)),
            96,
            96,
            1.0,
        )
        .unwrap();
        s.settle().unwrap();
        s.act("interior", || list.scroll_to_row(500));
        s.settle().unwrap();
        let pivot = || list.peek(|s| s.coordinates.as_ref().map(|c| c.pivot)).flatten();
        let live = s.read(pivot).expect("live pivot");
        s.check_now();
        assert_eq!(s.read(pivot), Some(live));
    }

    fn list(state: &ListState) -> Element {
        div()
            .width(300.0)
            .child(
                virtual_each(
                    state,
                    move || ROWS,
                    |i| i,
                    move |row| {
                        let i = row.key();
                        div()
                            .height(if i % 3 == 0 { 40.0 } else { 24.0 })
                            .child(text(format!("row {i}")))
                            .into_element()
                    },
                )
                .height(400.0),
            )
            .into_element()
    }

    /// The rows laid out: their number and their box's top and bottom in
    /// the viewport's logical space, where the list puts what it is asked
    /// to show exactly. A row's box is in list space (1/64 px units, D266)
    /// and the window shows it through its scrollers' offsets floored to a
    /// device pixel (ADR-0048 §2, D272), so its drawn top is up to a device
    /// pixel below its logical one (D257, as the list generator judges it):
    /// each row's drawn top is checked against that bound here.
    fn rows(s: &Scenario) -> Vec<(u64, f32, f32)> {
        let frame = s.last();
        let scroller_of = |n: &crate::layout::FrameNode| {
            n.scroller
                .and_then(|slot| frame.at_address(slot))
                .and_then(|i| frame.node(i))
        };
        frame
            .walk()
            .filter_map(|n| match &n.content {
                Content::Text { content, .. } => {
                    let row = content.strip_prefix("row ")?.parse().ok()?;
                    let laid = n.bounds(OUTSIDE);
                    // Logical: the layout box less each scroller's exact
                    // offset (not the drawn translation it is floored to).
                    let scale = frame.scale;
                    let (offset, floored, scrollers) = std::iter::successors(scroller_of(n), |p| scroller_of(p))
                        .filter_map(|p| p.scroll(OUTSIDE))
                        .fold((0.0_f32, 0.0_f32, 0.0_f32), |(sum, whole, k), scroll| {
                            let y = scroll.offset.1;
                            (sum + y, whole + (y * scale).floor() / scale, k + 1.0)
                        });
                    let logical = laid.y - offset;
                    let drawn = crate::testing::window_bounds(frame, n).y;
                    // Drawn where the floored offsets put it, computed here
                    // apart from the frame's own `applied`.
                    assert!(
                        (drawn - (laid.y - floored)).abs() < 1e-3,
                        "row {row} drawn at {drawn}, the floored offsets put it at {}",
                        laid.y - floored
                    );
                    let floor = drawn - logical;
                    assert!(
                        (-1e-3..(scrollers / frame.scale).max(1e-3)).contains(&floor),
                        "row {row} drawn at {drawn}, logical {logical}: 0 <= drawn - logical < 1 device px per scroller"
                    );
                    Some((row, logical, logical + laid.height))
                }
                _ => None,
            })
            .collect()
    }

    /// The row at the viewport's top (y = 0).
    fn top(s: &Scenario) -> u64 {
        rows(s)
            .into_iter()
            .find(|&(_, y, bottom)| y <= 0.0 && bottom > 0.0)
            .map_or(u64::MAX, |r| r.0)
    }

    fn scenario(state: &ListState) -> Scenario {
        let st = *state;
        let mut s = Scenario::measuring(move || list(&st), 300, 400, 1.0).unwrap();
        s.settle().unwrap();
        s
    }

    /// Focus moved to a row and a scroll far away asked in the same turn:
    /// the row is kept built from when focus moved, so focus stays on it.
    #[test]
    fn a_row_focused_then_scrolled_away_at_once_keeps_focus() {
        let state = ListState::new(30.0);
        let h = crate::FocusHandle::new();
        let st = state;
        let ui = move || {
            div()
                .width(300.0)
                .child(
                    virtual_each(
                        &st,
                        move || ROWS,
                        |i| i,
                        move |row| {
                            let i = row.key();
                            let d = div().height(24.0).child(text(format!("row {i}")));
                            let d = if i == 3 { d.track_focus(h) } else { d };
                            d.into_element()
                        },
                    )
                    .height(400.0),
                )
                .into_element()
        };
        let mut s = Scenario::measuring(ui, 300, 400, 1.0).unwrap();
        s.settle().unwrap();
        s.act("focus row 3 and jump away", || {
            h.focus();
            state.scroll_to_row(5_000);
        });
        s.settle().unwrap();
        assert!(top(&s) > 4_000, "the window moved");
        assert_eq!(s.read(crate::focus::focused), Some(h.id()), "row 3 keeps focus");
        assert_eq!(state.focused_row(), Some(3), "kept built, pinned");
    }

    /// Focus on a row of another list keyed as one of this list's rows
    /// pins nothing here: only a node under this list's container is its.
    #[test]
    fn focus_in_a_sibling_list_pins_no_row_here() {
        let b = ListState::new(30.0);
        let h = crate::FocusHandle::new();
        let (sa, sb) = (ListState::new(30.0), b);
        let ui = move || {
            let rows = |focus: Option<crate::FocusHandle>| {
                move |i: u64| {
                    let d = div().height(24.0).child(text(format!("row {i}")));
                    match focus {
                        Some(h) if i == 3 => d.track_focus(h).into_element(),
                        _ => d.into_element(),
                    }
                }
            };
            div()
                .width(300.0)
                .child(virtual_each(&sa, || ROWS, |i| i, move |r| rows(Some(h))(r.key())).height(200.0))
                .child(virtual_each(&sb, || ROWS, |i| i, move |r| rows(None)(r.key())).height(200.0))
                .into_element()
        };
        let mut s = Scenario::measuring(ui, 300, 400, 1.0).unwrap();
        s.settle().unwrap();
        s.act("focus the first list's row 3, and scroll the second", || {
            h.focus();
            b.scroll_to_row(5_000);
        });
        s.settle().unwrap();
        assert_eq!(s.read(crate::focus::focused), Some(h.id()));
        assert_eq!(b.focused_row(), None, "the second list holds no focus");
        assert!(b.pinned().is_empty(), "and pins none of its rows");
    }

    #[test]
    fn ten_million_rows_build_only_the_window() {
        let state = ListState::new(30.0);
        let mut s = scenario(&state);
        let built = rows(&s);
        assert!(built.len() < 80, "{} rows built", built.len());
        assert_eq!(top(&s), 0);
        assert!(
            state.extent() > f64::from(1_u32 << 24),
            "the extent is past f32's exact range"
        );
        // Measured rows are exact: row 3 lies under rows 0..3 (40 + 24 + 24).
        let r3 = built.iter().find(|r| r.0 == 3).unwrap();
        assert_eq!(r3.1, 88.0);
        // The wheel moves through the window and the window follows.
        s.hover(100.0, 200.0);
        for _ in 0..30 {
            s.wheel(100.0);
            s.settle().unwrap();
        }
        let a = state.anchor();
        assert!(a.row > 50, "{a:?}");
        assert_eq!(top(&s), a.row);
        assert!(rows(&s).len() < 80);
    }

    /// Whether its thumb is shown.
    fn thumb_shown(state: &ListState) -> bool {
        state.read(|s| s.thumb_shown).is_some_and(|shown| shown.get_untracked())
    }

    #[test]
    fn the_thumb_shows_while_the_reader_scrolls_and_hides_at_rest() {
        let state = ListState::new(30.0);
        let mut s = scenario(&state);
        assert!(!thumb_shown(&state), "hidden at rest, as an overlay scrollbar");
        s.act("to the middle", || state.scroll_to_fraction(0.5));
        s.settle().unwrap();
        assert!(!thumb_shown(&state), "a program's scroll shows none");
        s.hover(100.0, 200.0);
        s.wheel(100.0);
        s.settle().unwrap();
        assert!(thumb_shown(&state), "the reader scrolled it");
        s.wait(std::time::Duration::from_millis(THUMB_SHOWN_MS.saturating_sub(100)));
        s.wheel(100.0);
        s.settle().unwrap();
        s.wait(std::time::Duration::from_millis(THUMB_SHOWN_MS.saturating_sub(100)));
        s.settle().unwrap();
        assert!(thumb_shown(&state), "shown from the last scroll on");
        s.wait(std::time::Duration::from_millis(200));
        s.settle().unwrap();
        assert!(!thumb_shown(&state), "hidden once the reader stopped");
    }

    /// Many wheel notifications while the thumb shows keep one timer out
    /// to hide it (moved on to the last deadline), not one per wheel.
    #[test]
    fn many_wheels_keep_one_hide_timer() {
        let state = ListState::new(30.0);
        let mut s = scenario(&state);
        s.hover(100.0, 200.0);
        s.wheel(10.0);
        s.settle().unwrap();
        assert!(state.read(|s| s.hiding).unwrap_or(false), "a timer is out");
        let one = crate::clock::pending_timers();
        for _ in 0..20 {
            s.wheel(10.0);
            s.settle().unwrap();
        }
        assert_eq!(crate::clock::pending_timers(), one, "still one for twenty more wheels");
    }

    /// `scroll_to_row_bottom` is one jump (ADR-0032 I5): one assignment,
    /// its generation counted once, however many writes it makes, and the
    /// list lands with the row's bottom at the viewport's.
    #[test]
    fn a_scroll_to_a_rows_bottom_is_one_jump() {
        let state = ListState::new(30.0);
        let mut s = scenario(&state);
        s.settle().unwrap();
        let h = state.scroll().expect("a scroll container");
        let before = h.generation();
        s.act("row 40's bottom at the viewport's", || {
            state.scroll_to_row_bottom(40, 0.0)
        });
        assert_eq!(h.generation(), before + 1, "one jump");
        s.settle().unwrap();
        assert_eq!(h.generation(), before + 1, "landing on it is no other");
        let vp = f64::from(state.viewport_height());
        let bottom = state.offset_of(40) + f64::from(state.row_height(40));
        assert!(
            (state.view_top() + vp - bottom).abs() < 0.5,
            "row 40's bottom at the viewport's: {} + {vp} vs {bottom}",
            state.view_top()
        );
    }

    #[test]
    fn the_far_end_and_the_middle_land_where_asked_and_stay() {
        let state = ListState::new(30.0);
        let mut s = scenario(&state);
        s.act("to the middle", || state.scroll_to_fraction(0.5));
        s.settle().unwrap();
        let landed = top(&s);
        assert!(landed.abs_diff(ROWS / 2) < ROWS / 50, "landed on {landed}");
        // Rows measured after landing do not move what is in view.
        for _ in 0..3 {
            s.settle().unwrap();
            assert!(top(&s).abs_diff(landed) <= 1, "{} after {landed}", top(&s));
        }
        s.act("to the end", || state.scroll_to_end());
        s.settle().unwrap();
        let last = rows(&s)
            .into_iter()
            .find(|r| r.0 == ROWS - 1)
            .expect("the last row is built");
        // Its box (40 px tall, row 9 999 999 being a multiple of 3) ends at the viewport's end.
        assert!((last.1 + 40.0 - 400.0).abs() < 0.5, "the last row starts at {}", last.1);
    }

    #[test]
    fn a_followed_tail_stays_in_view_as_rows_arrive() {
        let state = ListState::new(30.0);
        state.follow_tail(true);
        state.scroll_to_end();
        let n = Signal::new(50_u64);
        let st = state;
        let mut s = Scenario::measuring(
            move || {
                div()
                    .width(300.0)
                    .child(
                        virtual_each(
                            &st,
                            move || n.get(),
                            |i| i,
                            move |row| {
                                let i = row.key();
                                text(format!("row {i}")).into_element()
                            },
                        )
                        .height(400.0),
                    )
                    .into_element()
            },
            300,
            400,
            1.0,
        )
        .unwrap();
        s.settle().unwrap();
        assert!(rows(&s).iter().any(|r| r.0 == 49 && r.2 <= 400.5 && r.2 > 390.0));
        s.act("more", || n.set(80));
        s.settle().unwrap();
        assert!(rows(&s).iter().any(|r| r.0 == 79 && r.2 <= 400.5 && r.2 > 390.0));
        assert!(state.is_at_end());
    }

    /// A million rows of 24 px in a 300 px viewport.
    fn million(state: &ListState) -> Scenario {
        let st = *state;
        Scenario::measuring(
            move || {
                div()
                    .width(300.0)
                    .child(
                        virtual_each(
                            &st,
                            move || 1_000_000,
                            |i| i,
                            move |row| {
                                let i = row.key();
                                div().height(24.0).child(text(format!("row {i}"))).into_element()
                            },
                        )
                        .height(300.0),
                    )
                    .into_element()
            },
            300,
            300,
            1.0,
        )
        .unwrap()
    }

    /// Wheels turning fast, the last turn not yet taken by the UI, when
    /// the program jumps far (ADR-0032 I5, Codex r7 #2): the turn lands on
    /// the jump, and the rows built are those around where the list lands,
    /// the viewport's offset and its rows from the same anchor in the same
    /// commit (every frame checked against a cold one).
    #[test]
    fn a_jump_during_fast_wheels_lands_them_on_it_with_its_rows() {
        let built = |s: &Scenario| rows(s).into_iter().map(|r| r.0).collect::<Vec<_>>();
        let calm = ListState::new(30.0);
        let mut r = million(&calm);
        r.settle().unwrap();
        r.act("far", || calm.scroll_to_row(5_000));
        r.frame("jumped").unwrap();
        let from_rest = built(&r);
        let state = ListState::new(30.0);
        let mut s = million(&state);
        s.settle().unwrap();
        s.hover(150.0, 150.0);
        s.frame("hovered").unwrap();
        let dt = 1.0 / 60.0;
        let mut t = crate::clock::current_seconds();
        let mut wheel = |s: &mut Scenario| {
            t += dt;
            crate::clock::advance_to(std::time::Duration::from_secs_f32(t));
            let (_, headless) = s.parts();
            assert!(headless.wheel((150.0, 150.0), (0.0, 80.0), t), "the list scrolls");
        };
        for _ in 0..6 {
            wheel(&mut s);
            s.frame("flung").unwrap();
        }
        let fast = built(&s).len();
        assert!(
            fast > from_rest.len(),
            "a fast scroll's reach builds rows past the viewport's margin"
        );
        wheel(&mut s);
        s.act("far", || state.scroll_to_row(5_000));
        s.frame("jumped").unwrap();
        s.settle().unwrap();
        let landed = state.offset_of(5_000) + 80.0;
        assert_eq!(state.view_top(), landed, "the turn on the jump");
        let shown = built(&s);
        let (first, last) = (shown[0], shown[shown.len() - 1]);
        assert!(
            first <= 5_003 && last > 5_003 && shown.len() <= fast,
            "the rows around where it landed: {first}..={last}"
        );
        // 80 px into rows of 24: row 5,003 holds the viewport's top.
        assert_eq!(top(&s), 5_003, "the viewport's first row");
    }

    /// A list with a button above it whose click writes the list (`edit`),
    /// as a live list's data changes in an input's handler.
    fn edited(state: &ListState, edit: impl Fn(ListState) + 'static) -> Scenario {
        let st = *state;
        let edit = std::rc::Rc::new(edit);
        Scenario::measuring(
            move || {
                let edit = std::rc::Rc::clone(&edit);
                div()
                    .width(300.0)
                    .child(div().height(40.0).on_click(move |_| edit(st)).child(text("Edit")))
                    .child(
                        virtual_each(
                            &st,
                            move || 1_000_000,
                            |i| i,
                            move |row| {
                                let i = row.key();
                                div().height(24.0).child(text(format!("row {i}"))).into_element()
                            },
                        )
                        .height(300.0),
                    )
                    .into_element()
            },
            300,
            340,
            1.0,
        )
        .unwrap()
    }

    /// Opus r8 I2: a wheel the compositor scrolled, taken in before a
    /// click's handler, which splices rows far below: the splice moves
    /// nothing under the place shown, so the wheel stays (ADR-0032 I5: a
    /// rebase is additive). The input's take lays the list out before the
    /// handler runs, so this path kept the wheel before the anchor took
    /// it in at every write too; the frame's take does not (the test
    /// after).
    #[test]
    fn a_splice_in_a_handler_after_a_take_keeps_the_wheel() {
        let state = ListState::new(30.0);
        let mut s = edited(&state, |l| l.splice(500_000, 0, 3));
        s.settle().unwrap();
        s.hover(150.0, 200.0);
        s.settle().unwrap();
        assert!(s.wheel(80.0));
        let down = s.queue(crate::window::Input::MouseDown { x: 150.0, y: 20.0 });
        let up = s.queue(crate::window::Input::MouseUp { x: 150.0, y: 20.0 });
        s.handle(down);
        s.handle(up);
        assert_eq!(state.peek(|s| s.extents.len()).unwrap(), 1_000_003, "spliced");
        s.settle().unwrap();
        s.settle().unwrap();
        assert_eq!(state.view_top(), 80.0, "the wheel kept");
    }

    /// Opus r8 I2: a live-sorted list re-sorted in each input's handler,
    /// and in each frame by another list's layout hook laid out above it,
    /// while the reader wheels it: every wheel moves it on.
    #[test]
    fn a_list_re_sorted_as_it_is_wheeled_scrolls_on() {
        let state = ListState::new(30.0);
        let mut s = edited(&state, |l| {
            assert!(l.reorder(1_000_000, Some));
        });
        s.settle().unwrap();
        for k in 1..=5_u8 {
            s.hover(150.0, 200.0);
            assert!(s.wheel(30.0));
            s.click(150.0, 20.0);
            s.settle().unwrap();
            s.settle().unwrap();
            assert_eq!(state.view_top(), 30.0 * f64::from(k), "wheel {k} moved it on");
        }
        let (a, b) = (ListState::new(30.0), ListState::new(30.0));
        crate::watch(
            move || b.view(),
            move |_, _| {
                a.reorder(1_000_000, Some);
            },
        );
        let row = |i: u64| div().height(24.0).child(text(format!("row {i}"))).into_element();
        let mut s = Scenario::measuring(
            move || {
                div()
                    .width(300.0)
                    .child(virtual_each(&b, || 10, |i| i, move |r| row(r.key())).height(100.0))
                    .child(virtual_each(&a, || 1_000_000, |i| i, move |r| row(r.key())).height(200.0))
                    .into_element()
            },
            300,
            300,
            1.0,
        )
        .unwrap();
        s.settle().unwrap();
        s.hover(150.0, 200.0);
        s.settle().unwrap();
        for k in 1..=5_u8 {
            assert!(s.wheel(30.0));
            s.act("move the sibling", || b.scroll_to_row(u64::from(k)));
            s.settle().unwrap();
            assert_eq!(a.view_top(), 30.0 * f64::from(k), "frame {k} moved it on");
        }
    }

    /// Opus r8 I2, on the frame's take: a jump to row 5,000 asked while a
    /// wheel the UI has not taken waits; the frame takes the wheel, and
    /// before the list's own layout hook runs, another list's hook (laid
    /// out above it) splices rows far below its place. The splice is a
    /// rebase: the wheel still lands on the jump.
    #[test]
    fn a_splice_before_the_lists_hook_keeps_the_wheel_taken_on_its_jump() {
        let (a, b) = (ListState::new(30.0), ListState::new(30.0));
        let splice = Rc::new(Cell::new(false));
        let asked = Rc::clone(&splice);
        crate::watch(
            move || b.view(),
            move |_, _| {
                if asked.take() {
                    a.splice(900_000, 0, 1);
                }
            },
        );
        let row = |i: u64| div().height(24.0).child(text(format!("row {i}"))).into_element();
        let mut s = Scenario::measuring(
            move || {
                div()
                    .width(300.0)
                    .child(virtual_each(&b, || 10, |i| i, move |r| row(r.key())).height(100.0))
                    .child(virtual_each(&a, || 1_000_000, |i| i, move |r| row(r.key())).height(200.0))
                    .into_element()
            },
            300,
            300,
            1.0,
        )
        .unwrap();
        s.settle().unwrap();
        s.hover(150.0, 200.0);
        s.settle().unwrap();
        assert!(s.wheel(80.0));
        s.act("far", || a.scroll_to_row(5_000));
        splice.set(true);
        s.act("move the splicing sibling", || b.scroll_to_row(1));
        s.settle().unwrap();
        s.settle().unwrap();
        assert!(!splice.get(), "spliced in the frame");
        assert_eq!(a.view_top(), a.offset_of(5_000) + 80.0, "the wheel on the jump");
    }

    /// The list's render writes nothing: the window it builds is taken in
    /// by its layout hook, so the cold check's render of every instance
    /// (which asserts no live write) leaves it as it was, through a scroll
    /// asked for, the wheel, rows added and a followed tail.
    #[test]
    fn a_list_renders_purely_under_the_cold_check() {
        let state = ListState::new(30.0);
        let n = Signal::new(1_000_000_u64);
        let st = state;
        let mut s = Scenario::measuring(
            move || {
                div()
                    .width(300.0)
                    .child(
                        virtual_each(
                            &st,
                            move || n.get(),
                            |i| i,
                            move |row| {
                                let i = row.key();
                                div().height(24.0).child(text(format!("row {i}"))).into_element()
                            },
                        )
                        .height(300.0),
                    )
                    .into_element()
            },
            300,
            300,
            1.0,
        )
        .unwrap();
        s.check_cold(true);
        s.settle().unwrap();
        // A fling the compositor scrolls between the UI's frames: the
        // window reaches as far as it may go before the next commit.
        s.hover(150.0, 150.0);
        s.frame("hovered").unwrap();
        // A UI busy for six frames: the compositor scrolls on meanwhile.
        let dt = 1.0 / 60.0;
        s.parts().1.set_ui_late(std::time::Duration::from_secs_f32(dt * 6.0));
        let mut t = crate::clock::current_seconds();
        for _ in 0..12 {
            for _ in 0..7 {
                t += dt;
                crate::clock::advance_to(std::time::Duration::from_secs_f32(t));
                let (_, headless) = s.parts();
                assert!(headless.wheel((150.0, 150.0), (0.0, 50.0), t), "the list scrolls");
            }
            s.frame("the UI's commit").unwrap();
        }
        s.settle().unwrap();
        s.act("far", || state.scroll_to_row(30));
        s.settle().unwrap();
        assert_eq!(top(&s), 30, "where it was asked to go");
        s.act("more", || n.set(2_000_000));
        s.settle().unwrap();
        s.act("tail", || {
            state.follow_tail(true);
            state.scroll_to_end();
        });
        s.settle().unwrap();
        s.act("more again", || n.set(2_000_010));
        s.settle().unwrap();
        assert!(rows(&s).iter().any(|r| r.0 == 2_000_009), "the tail followed");
    }

    /// The top of `row`'s box, if built.
    fn top_of(s: &Scenario, row: u64) -> Option<f32> {
        rows(s).into_iter().find(|r| r.0 == row).map(|r| r.1)
    }

    /// A list of 200 rows 24 px tall in a 300 px viewport, each showing
    /// the id `ids` holds at its index, keyed by it.
    fn swappable_list(state: ListState, ids: Signal<Vec<u64>>) -> Div {
        virtual_each(
            &state,
            move || ids.with(|items| u64::try_from(items.len()).unwrap_or(0)),
            move |i| {
                ids.with(|items| {
                    usize::try_from(i)
                        .ok()
                        .and_then(|index| items.get(index))
                        .copied()
                        .unwrap_or(0)
                })
            },
            |row| div().height(24.0).child(text(format!("row {}", row.key()))),
        )
        .height(300.0)
    }

    fn swappable(state: &ListState, ids: Signal<Vec<u64>>) -> Scenario {
        let state = *state;
        Scenario::measuring(
            move || div().width(300.0).child(swappable_list(state, ids)),
            300,
            300,
            1.0,
        )
        .unwrap()
    }

    /// A bottom alignment asked for once, then the reader wheels to anchor
    /// a row at the top, and the data swaps that row with the next: the
    /// plan's anchor replaces every earlier request, so the old bottom
    /// alignment does not come back and the reader's row stays at the top.
    #[test]
    fn a_reorder_after_the_wheel_brings_back_no_earlier_request() {
        let state = ListState::new(24.0);
        let ids: Signal<Vec<u64>> = Signal::new((0..200).collect());
        let mut s = swappable(&state, ids);
        s.settle().unwrap();
        s.act("row 40's bottom at the viewport's", || {
            state.scroll_to_row_bottom(40, 0.0)
        });
        s.settle().unwrap();
        s.hover(150.0, 150.0);
        s.wheel(120.0);
        s.settle().unwrap();
        let reader = top(&s);
        let shown = top_of(&s, reader);
        let at = usize::try_from(state.anchor().row).unwrap();
        s.act("swap it with the next", || ids.update(|v| v.swap(at, at + 1)));
        s.settle().unwrap();
        assert_eq!(top(&s), reader, "the reader's row stays at the top");
        assert_eq!(top_of(&s, reader), shown, "where it was on screen");
        assert_eq!(state.anchor().row, u64::try_from(at + 1).unwrap());
    }

    /// The data reorders under the reader: the row at the viewport's top
    /// swaps places with the next one, of the same height. The reader's row
    /// (by key) stays at the top, now at the next index: the plan moves the
    /// container with it, and the hook does not take the row now at the old
    /// offset for the anchor.
    #[test]
    fn a_row_moved_to_another_index_stays_where_the_reader_sees_it() {
        let state = ListState::new(24.0);
        let ids: Signal<Vec<u64>> = Signal::new((0..200).collect());
        let mut s = swappable(&state, ids);
        s.settle().unwrap();
        s.act("to row 30", || state.scroll_to_row(30));
        s.settle().unwrap();
        assert_eq!(top(&s), 30);
        s.act("swap 30 and 31", || ids.update(|v| v.swap(30, 31)));
        s.settle().unwrap();
        assert_eq!(top(&s), 30, "the reader's row stays at the top");
        assert_eq!(state.anchor().row, 31, "at its new index");
        assert_eq!(state.len(), 200, "what the list holds is what it shows");
    }

    /// The data reorders under the reader, and in the same resolve a later
    /// sibling, mounting, asks (from its setup's effect, which runs after
    /// the list rendered) for row 100: the plan the list built follows the
    /// reader's row against an older request, so the newer one wins and
    /// row 100 is at the top.
    #[test]
    fn a_scroll_asked_after_the_render_wins_over_the_plans_anchor() {
        let state = ListState::new(24.0);
        let ids: Signal<Vec<u64>> = Signal::new((0..200).collect());
        let go = Signal::new(false);
        let st = state;
        let mut s = Scenario::measuring(
            move || {
                div()
                    .width(300.0)
                    .child(swappable_list(st, ids))
                    .child(crate::component::show(
                        move || go.get(),
                        move || {
                            let _ask = crate::Effect::new(move || st.scroll_to_row(100));
                            Element::Empty
                        },
                    ))
                    .into_element()
            },
            300,
            300,
            1.0,
        )
        .unwrap();
        s.settle().unwrap();
        s.act("to row 30", || state.scroll_to_row(30));
        s.settle().unwrap();
        assert_eq!(top(&s), 30);
        s.act("swap 30 and 31, and ask for row 100 after", || {
            ids.update(|v| v.swap(30, 31));
            go.set(true);
        });
        s.settle().unwrap();
        assert_eq!(state.anchor().row, 100, "the newer request holds");
        assert_eq!(top(&s), 100, "row 100 at the top");
    }

    /// A frame whose pass lays out again (a plan moved the container): what
    /// the frame reports of its layout counts both layouts, the first of
    /// which rebuilt the frame for the rows that moved among their
    /// siblings, not only the repeat (which only moved the container).
    #[test]
    fn a_pass_laid_out_again_reports_both_layouts() {
        let state = ListState::new(24.0);
        let ids: Signal<Vec<u64>> = Signal::new((0..200).collect());
        let mut s = swappable(&state, ids);
        s.settle().unwrap();
        s.act("to row 30", || state.scroll_to_row(30));
        s.settle().unwrap();
        s.act("swap 30 and 31", || ids.update(|v| v.swap(30, 31)));
        let report = s.frame("swapped").unwrap();
        assert!(
            report.visits.rebuilt >= 1,
            "the first layout's rebuild is counted: {}",
            report.visits
        );
    }

    /// A binding read in a pass's repeat layout: what the renders built is
    /// taken in between each pass's two layouts, and the taking moves
    /// `gate` on, which the binding reads, so the repeat runs it again and
    /// it reads the signal `gate` now picks. The frame ends with the
    /// repeat's read, and that read is tracked: the signal it picked
    /// changing lays the node out again.
    #[test]
    fn a_binding_read_in_the_repeat_layout_is_tracked() {
        let gate = Signal::new(0_u32);
        let picks = [Signal::new(30.0_f32), Signal::new(60.0_f32)];
        let handle = ScrollHandle::new();
        let armed = Rc::new(Cell::new(true));
        let a = Rc::clone(&armed);
        handle.on_built(move |_| {
            if !a.get() {
                return false;
            }
            gate.set(gate.get_untracked() + 1);
            // The container moved: the pass lays out again.
            true
        });
        let mut s = Scenario::measuring(
            move || {
                let built: Rc<dyn std::any::Any> = Rc::new(());
                div()
                    .width(300.0)
                    .child(
                        div()
                            .height(100.0)
                            .overflow_y(crate::Overflow::Scroll)
                            .track_scroll_built(&handle, built)
                            .child(div().height(400.0)),
                    )
                    .child(div().named("gauge").height(10.0).width(move || {
                        let g = gate.get();
                        if g == 0 {
                            10.0
                        } else {
                            picks[usize::from(g % 2 == 1)].get()
                        }
                    }))
                    .into_element()
            },
            300,
            400,
            1.0,
        )
        .unwrap();
        let width = |s: &Scenario| {
            s.last()
                .walk()
                .find(|n| n.name == Some("gauge"))
                .map(|n| n.bounds(OUTSIDE).width)
        };
        s.frame("armed").unwrap();
        armed.set(false);
        let g = gate.get_untracked();
        assert!(g >= 1, "the frame took in what was built");
        let picked = picks[usize::from(g % 2 == 1)];
        assert_eq!(
            width(&s),
            Some(picked.get_untracked()),
            "the frame ends with the repeat's layout of the gauge"
        );
        s.act("change the pick", || picked.set(90.0));
        s.settle().unwrap();
        assert_eq!(width(&s), Some(90.0), "what the repeat read lays the gauge out again");
    }

    /// A frame whose passes run out: a hook prepends a row after every
    /// pass, so the reader's row moves down an index each time, the last
    /// pass too. The plan the last pass built is taken in all the same, and
    /// the container placed for it within that pass: what the list holds is
    /// what it shows, and the reader's row is painted where it was.
    #[test]
    fn the_last_layout_pass_takes_in_its_plan() {
        let state = ListState::new(24.0);
        let ids: Signal<Vec<u64>> = Signal::new((1000..1200).collect());
        let armed = Rc::new(Cell::new(false));
        let other = ScrollHandle::new();
        let (a, next) = (Rc::clone(&armed), Rc::new(Cell::new(0_u64)));
        crate::watch(
            move || other.layout(),
            move |_, _| {
                if !a.get() {
                    return;
                }
                let id = next.get();
                next.set(id + 1);
                ids.update(|v| v.insert(0, id));
            },
        );
        let st = state;
        let mut s = Scenario::measuring(
            move || {
                let at = move |v: &[u64], i: u64| usize::try_from(i).ok().and_then(|i| v.get(i)).copied().unwrap_or(0);
                div()
                    .width(300.0)
                    .child(
                        virtual_each(
                            &st,
                            move || ids.with(|v| u64::try_from(v.len()).unwrap_or(0)),
                            move |i| ids.with(|v| at(v, i)),
                            move |row| {
                                div()
                                    .height(24.0)
                                    .child(text(format!("row {}", row.key())))
                                    .into_element()
                            },
                        )
                        .height(288.0),
                    )
                    .child(
                        div()
                            .height(10.0)
                            .overflow_y(Overflow::Scroll)
                            .track_scroll(&other)
                            .child(div().height(move || 20.0 + f32::from(u16::try_from(ids.with(Vec::len)).unwrap()))),
                    )
                    .into_element()
            },
            300,
            298,
            1.0,
        )
        .unwrap();
        s.settle().unwrap();
        s.act("to id 1050", || state.scroll_to_row(50));
        s.settle().unwrap();
        assert_eq!(top(&s), 1050);
        let shown = top_of(&s, 1050);
        armed.set(true);
        s.act("change the sibling geometry", || other.scroll_to((0.0, 1.0)));
        s.frame("passes run out").unwrap();
        armed.set(false);
        let held = ids.with_untracked(Vec::len);
        assert!(held > 200, "rows came in during the frame");
        assert_eq!(
            state.peek(|s| s.extents.len()),
            u64::try_from(held).ok(),
            "the list holds the rows the frame built"
        );
        assert_eq!(top(&s), 1050, "the reader's row is painted at the top");
        assert_eq!(top_of(&s, 1050), shown, "at the offset it was");
        s.frame("publish the final plan").unwrap();
        assert_eq!(state.len(), u64::try_from(held).unwrap());
    }

    #[test]
    fn a_row_asked_for_lands_exactly_though_its_neighbours_were_estimates() {
        let state = ListState::new(30.0);
        let mut s = scenario(&state);
        // Below the viewport's top by 50 px: the rows above it in view are
        // estimates (30 px) until laid out, then 24 or 40.
        s.act("to a far row", || {
            state.scroll_to(Anchor {
                row: 5_000_001,
                key: None,
                offset: -50.0,
            });
        });
        s.settle().unwrap();
        assert_eq!(top_of(&s, 5_000_001), Some(50.0));
        // It stays there as more frames measure more rows.
        s.settle().unwrap();
        assert_eq!(top_of(&s, 5_000_001), Some(50.0));
    }

    #[test]
    fn scroll_into_view_moves_only_as_far_as_shows_the_row() {
        let state = ListState::new(30.0);
        let mut s = scenario(&state);
        // Row 2 shows already: nothing moves.
        s.act("row 2", || state.scroll_into_view(2));
        s.settle().unwrap();
        assert_eq!(top(&s), 0);
        // A row far below comes in at the bottom edge.
        s.act("row 1000", || state.scroll_into_view(1000));
        s.settle().unwrap();
        let r = rows(&s).into_iter().find(|r| r.0 == 1000).unwrap();
        assert!((r.2 - 400.0).abs() < 0.01, "{r:?}");
        // One above comes in at the top edge.
        s.act("row 900", || state.scroll_into_view(900));
        s.settle().unwrap();
        assert_eq!(top_of(&s, 900), Some(0.0));
    }

    #[test]
    fn a_list_fitted_to_its_rows_is_as_tall_as_they_are_up_to_its_limit() {
        let state = ListState::new(30.0);
        state.fit_rows(Some(300.0));
        let n = Signal::new(4_u64);
        let mut s = Scenario::measuring(
            move || {
                div()
                    .width(300.0)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .child(virtual_each(
                        &state,
                        move || n.get(),
                        |i| i,
                        move |row| {
                            let i = row.key();
                            div().height(25.0).child(text(format!("row {i}"))).into_element()
                        },
                    ))
                    .child(text("below"))
                    .into_element()
            },
            300,
            400,
            1.0,
        )
        .unwrap();
        s.settle().unwrap();
        let below = |s: &Scenario| {
            s.last()
                .walk()
                .find(|n| matches!(&n.content, Content::Text { content, .. } if &**content == "below"))
                .map(|n| n.bounds(OUTSIDE).y)
        };
        assert_eq!(below(&s), Some(100.0));
        s.act("more", || n.set(1000));
        s.settle().unwrap();
        assert_eq!(below(&s), Some(300.0));
        assert!(rows(&s).len() < 40);
    }

    #[test]
    fn room_below_the_last_row_lets_it_scroll_to_the_top() {
        let state = ListState::new(30.0);
        let st = state;
        let mut s = Scenario::measuring(
            move || {
                div()
                    .width(300.0)
                    .child(
                        virtual_each(
                            &st,
                            move || 30,
                            |i| i,
                            move |row| {
                                let i = row.key();
                                div().height(25.0).child(text(format!("row {i}"))).into_element()
                            },
                        )
                        .height(400.0),
                    )
                    .into_element()
            },
            300,
            400,
            1.0,
        )
        .unwrap();
        s.settle().unwrap();
        s.act("room and the last row", || {
            state.set_end_space(375.0);
            state.scroll_to_row(29);
        });
        s.settle().unwrap();
        assert_eq!(top_of(&s, 29), Some(0.0));
    }

    #[test]
    fn a_measured_row_adjusted_keeps_its_new_height_until_laid_out_again() {
        let state = ListState::new(30.0);
        let _s = scenario(&state);
        assert!(state.is_measured(3));
        let far = ROWS - 10;
        let (h, extent, mean) = (state.row_height(3), state.extent(), state.row_height(far));
        state.adjust_row_height(3, 32.0);
        assert_eq!(state.live_height(3), h + 32.0);
        // A measured height moved, so did the mean the rows not built take.
        assert!(state.live_height(far) > mean);
        state.adjust_row_height(3, -32.0);
        assert_eq!(state.live_height(3), h);
        assert_eq!(
            state.peek(|s| pixels(s.extents.extent())).unwrap(),
            extent,
            "back where it was, the mean too"
        );
        // A row not measured keeps its estimate.
        let estimate = state.live_height(far);
        state.adjust_row_height(far, 32.0);
        assert_eq!(state.live_height(far), estimate);
    }

    /// Rows measured once and laid out again at another height: the
    /// estimate the rows not yet built take is the mean of the heights the
    /// rows measured have now, not of the ones they had when first seen.
    #[test]
    fn the_estimate_follows_measured_rows_that_change_height() {
        let state = ListState::new(24.0);
        let height = Signal::new(24.0_f32);
        let st = state;
        let mut s = Scenario::measuring(
            move || {
                div()
                    .width(300.0)
                    .child(
                        virtual_each(
                            &st,
                            || 1_000,
                            |i| i,
                            move |row| {
                                div()
                                    .height(move || height.get())
                                    .child(text(format!("row {}", row.key())))
                            },
                        )
                        .height(300.0),
                    )
                    .into_element()
            },
            300,
            300,
            1.0,
        )
        .unwrap();
        s.settle().unwrap();
        assert_eq!(state.row_height(999), 24.0);
        s.act("every row twice as tall", || height.set(48.0));
        s.settle().unwrap();
        assert!(state.is_measured(0) && state.row_height(0) == 48.0);
        assert_eq!(state.row_height(999), 48.0, "the rows not built take the new mean");
    }

    /// Frontiers 7.3 item 5: rows measured, then the data reordered so they
    /// lie far from the viewport. Their heights went with them: a row off
    /// screen has its own height, not the one measured at its new index.
    #[test]
    fn heights_measured_follow_their_rows_through_a_sort() {
        let state = ListState::new(30.0);
        let ids: Signal<Vec<u64>> = Signal::new((0..200).collect());
        let tall = |id: u64| if id.is_multiple_of(2) { 40.0 } else { 24.0 };
        let st = state;
        let mut s = Scenario::measuring(
            move || {
                let at = move |v: &[u64], i: u64| usize::try_from(i).ok().and_then(|i| v.get(i)).copied().unwrap_or(0);
                div()
                    .width(300.0)
                    .child(
                        virtual_each(
                            &st,
                            move || 200,
                            move |i| ids.with(|v| at(v, i)),
                            move |row| {
                                let id = row.key();
                                div().height(tall(id)).child(text(format!("row {id}"))).into_element()
                            },
                        )
                        .height(300.0),
                    )
                    .into_element()
            },
            300,
            300,
            1.0,
        )
        .unwrap();
        s.settle().unwrap();
        let measured: Vec<u64> = (0..200).filter(|&p| state.is_measured(p)).collect();
        assert!(measured.len() > 4 && measured.len() < 60, "{measured:?}");
        // Rotated by an odd count: each row's new neighbour has the other height.
        let to = |p: u64| Some((p + 101) % 200);
        s.act("rotate the data, back to the top", || {
            ids.update(|v| v.rotate_right(101));
            state.reorder(200, to);
            state.scroll_to_row(0);
        });
        s.settle().unwrap();
        for &p in &measured {
            let q = to(p).unwrap();
            assert!(state.is_measured(q), "row {p} measured, now at {q}");
            assert_eq!(state.row_height(q), tall(p), "row {p}'s height, now at {q}");
        }
    }

    /// Codex (M15 review 1): a sort applied on the UI thread costs what
    /// changed since the heights were lent, not the rows measured: the
    /// heights reordered off the thread go in place, and the rows measured
    /// meanwhile are added to them.
    #[test]
    fn heights_reordered_off_the_ui_thread_go_in_place_with_what_was_measured_since() {
        let state = ListState::new(30.0);
        let n = 100_000_u64;
        state.heights_mut(|ext| {
            *ext = ExtentTree::new(n, units(30.0));
            for r in 0..n {
                ext.set(r, units(if r.is_multiple_of(2) { 20.0 } else { 21.0 }));
            }
        });
        let reverse = move |p: u64| Some(n - 1 - p);
        let mut lent = state.lend_heights();
        state.adjust_row_height(4, 10.0);
        // The worker's part.
        lent.reorder(n, reverse);
        let before = crate::sum_tree::visits();
        let replaced = state.reorder_with(lent, n, reverse);
        let seen = crate::sum_tree::visits() - before;
        assert!(replaced.is_ok(), "put in place, the old heights handed back");
        assert!(seen < 2_000, "{seen} entries looked at");
        assert_eq!(state.live_height(n - 1 - 4), 30.0, "measured since the loan");
        assert_eq!(state.live_height(n - 1 - 5), 21.0);
    }

    /// Three rows measured A 10, B 20, C 30; one of them sorted into C, B
    /// is still being built when its owner splices A out: B and C keep
    /// their heights, the result is refused, not moved by places that no
    /// longer hold (Codex, M15 review 2).
    #[test]
    fn heights_lent_before_a_splice_are_refused_and_rows_keep_theirs() {
        let state = ListState::new(30.0);
        state.heights_mut(|ext| {
            *ext = ExtentTree::new(3, units(30.0));
            for (row, h) in [(0, 10.0), (1, 20.0), (2, 30.0)] {
                ext.set(row, units(h));
            }
        });
        // [A, B, C] sorted to [C, B]: A left out.
        let to = |p: u64| match p {
            1 => Some(1),
            2 => Some(0),
            _ => None,
        };
        let mut lent = state.lend_heights();
        state.splice(0, 1, 0);
        lent.reorder(2, to);
        assert!(state.reorder_with(lent, 2, to).is_err(), "refused");
        assert_eq!((state.live_height(0), state.live_height(1)), (20.0, 30.0), "B, C");
    }

    /// Loan A, a row measured 20 then 30, loan B, then A comes back: A is
    /// void, so the 30 measured since stays (Codex, M15 review 2).
    #[test]
    fn a_loan_voided_by_a_newer_one_is_not_taken_back() {
        let state = ListState::new(30.0);
        state.heights_mut(|ext| {
            *ext = ExtentTree::new(10, units(30.0));
            ext.set(0, units(20.0));
        });
        let mut a = state.lend_heights();
        state.adjust_row_height(0, 10.0);
        let b = state.lend_heights();
        a.reorder(10, Some);
        assert!(state.reorder_with(a, 10, Some).is_err(), "A is void");
        assert_eq!(state.live_height(0), 30.0);
        assert!(state.reorder_with(b, 10, Some).is_ok(), "B is live");
        assert_eq!(state.live_height(0), 30.0, "noted for B, kept");
    }

    /// The caller's mapping runs with no list borrowed (Codex, F1 review
    /// 1): one that reads the list and makes another, given to `reorder`
    /// and to `reorder_with` with a row measured since the loan, runs.
    #[test]
    fn a_reorder_mapping_may_read_the_list_and_make_another() {
        let state = ListState::new(30.0);
        state.heights_mut(|ext| {
            *ext = ExtentTree::new(10, units(30.0));
            ext.set(2, units(20.0));
        });
        let made = std::cell::RefCell::new(Vec::new());
        let reverse = |p: u64| {
            let n = state.peek(|s| s.extents.len()).unwrap();
            made.borrow_mut().push(ListState::new(10.0));
            n.checked_sub(1).and_then(|last| last.checked_sub(p))
        };
        let mut lent = state.lend_heights();
        state.adjust_row_height(2, 10.0);
        lent.reorder(10, reverse);
        assert!(state.reorder_with(lent, 10, reverse).is_ok());
        assert_eq!(state.live_height(7), 30.0, "the row measured since, mapped");
        state.reorder(10, reverse);
        assert_eq!(state.live_height(2), 30.0, "and back");
        assert!(made.borrow().iter().all(|l| l.is_alive()));
        for l in made.take() {
            l.dispose();
        }
    }

    /// A loan a fork made and kept past its rollback, handed back after a
    /// live loan at the same shape, is refused, and the live one stands
    /// (Codex, F1 review 2): loans are named by ids the rollback does not
    /// give out again.
    #[cfg(debug_assertions)]
    #[test]
    fn a_loan_a_fork_kept_is_refused_after_a_live_one() {
        let state = ListState::new(30.0);
        state.heights_mut(|ext| *ext = ExtentTree::new(10, units(30.0)));
        let mut kept = {
            let _cold = crate::engine::ColdFrame::begin();
            state.lend_heights()
        };
        let live = state.lend_heights();
        assert_ne!(kept.loan(), live.loan());
        kept.reorder(10, Some);
        assert!(state.reorder_with(kept, 10, Some).is_err(), "the fork's loan");
        assert!(state.reorder_with(live, 10, Some).is_ok(), "the live one stands");
    }

    /// A mapping that lends the heights anew makes the call it runs in
    /// refused, and the newer loan stands (Codex, F1 review 2): checked
    /// where the heights are put in place, after the mapping.
    #[test]
    fn a_mapping_that_lends_anew_is_refused_and_the_newer_loan_stands() {
        let state = ListState::new(30.0);
        state.heights_mut(|ext| {
            *ext = ExtentTree::new(10, units(30.0));
            ext.set(3, units(30.0));
        });
        let newer = std::cell::RefCell::new(None);
        let lend = |p: u64| {
            if newer.borrow().is_none() {
                *newer.borrow_mut() = Some(state.lend_heights());
            }
            Some(p)
        };
        let mut lent = state.lend_heights();
        state.adjust_row_height(3, 5.0);
        lent.reorder(10, Some);
        assert!(state.reorder_with(lent, 10, lend).is_err(), "superseded within");
        let mut newer = newer.take().expect("lent within");
        newer.reorder(10, Some);
        assert!(state.reorder_with(newer, 10, Some).is_ok(), "the newer loan stands");
        assert_eq!(state.live_height(3), 35.0);
    }

    /// Loan A's mapping lends B and measures row 3 again, 35 to 40 px
    /// (Codex 1 and Opus, F1 review 3): A never takes B's notes, so A is
    /// refused and B, taken back, keeps the 40.
    #[test]
    fn a_newer_loans_notes_are_never_taken_by_an_older_one() {
        let state = ListState::new(30.0);
        state.heights_mut(|ext| {
            *ext = ExtentTree::new(10, units(30.0));
            ext.set(3, units(30.0));
        });
        let newer = std::cell::RefCell::new(None);
        let lend = |p: u64| {
            if newer.borrow().is_none() {
                *newer.borrow_mut() = Some(state.lend_heights());
                state.adjust_row_height(3, 5.0);
            }
            Some(p)
        };
        let mut a = state.lend_heights();
        state.adjust_row_height(3, 5.0);
        a.reorder(10, Some);
        assert!(state.reorder_with(a, 10, lend).is_err(), "A, superseded");
        let mut b = newer.take().expect("lent within");
        b.reorder(10, Some);
        assert!(state.reorder_with(b, 10, Some).is_ok(), "B stands");
        assert_eq!(state.live_height(3), 40.0, "measured for B, kept");
    }

    /// A splice while the anchor is mapped refuses the reorder, and the
    /// splice's anchor stands; a splice while the rows measured are mapped
    /// refuses it and ends the loan, so nothing is noted for it after
    /// (Codex 2, F1 review 3): one commit, after every call of the mapping.
    #[test]
    fn a_splice_inside_either_mapping_refuses_the_reorder() {
        for in_measured in [false, true] {
            let state = ListState::new(30.0);
            state.heights_mut(|ext| {
                *ext = ExtentTree::new(10, units(30.0));
                ext.set(2, units(30.0));
            });
            let spliced = std::cell::Cell::new(None);
            let splice = |p: u64| {
                if spliced.get().is_none() {
                    state.splice(0, 1, 0);
                    spliced.set(Some(state.peek(|s| s.position.anchor()).unwrap()));
                }
                Some(9 - p)
            };
            let mut lent = state.lend_heights();
            if in_measured {
                state.adjust_row_height(2, 5.0);
            }
            lent.reorder(10, |p| Some(9 - p));
            assert!(state.reorder_with(lent, 10, splice).is_err(), "refused");
            assert_eq!(
                Some(state.peek(|s| s.position.anchor()).unwrap()),
                spliced.get(),
                "the splice's anchor"
            );
            assert_eq!(state.peek(|s| s.extents.len()).unwrap(), 9);
            assert!(!state.is_lent(), "the refused loan ended");
        }
    }

    /// A mapping that measures a row on each call, +1 then -1, never
    /// settles: refused after one more pass, the loan ended and the
    /// list's heights as the mapping left them (Codex 5, F1 review 3).
    #[test]
    fn a_mapping_that_never_stops_measuring_is_refused() {
        let state = ListState::new(30.0);
        state.heights_mut(|ext| {
            *ext = ExtentTree::new(10, units(30.0));
            ext.set(0, units(30.0));
        });
        let up = std::cell::Cell::new(true);
        let wobble = |p: u64| {
            state.adjust_row_height(0, if up.replace(!up.get()) { 1.0 } else { -1.0 });
            Some(p)
        };
        let mut lent = state.lend_heights();
        state.adjust_row_height(0, 1.0);
        lent.reorder(10, Some);
        assert!(state.reorder_with(lent, 10, wobble).is_err());
        assert!(!state.is_lent());
        let h = state.live_height(0);
        assert!(h == 30.0 || h == 31.0 || h == 32.0, "{h}");
    }

    /// A row the mapping measures is kept (Opus, F1 review 2): it is
    /// noted, and mapped with the rest.
    #[test]
    fn a_row_the_mapping_measures_is_kept() {
        let state = ListState::new(30.0);
        state.heights_mut(|ext| {
            *ext = ExtentTree::new(10, units(30.0));
            for r in [1, 2] {
                ext.set(r, units(30.0));
            }
        });
        let measured = std::cell::Cell::new(false);
        let reverse = |p: u64| {
            if !measured.replace(true) {
                state.adjust_row_height(1, 10.0);
            }
            Some(9 - p)
        };
        let mut lent = state.lend_heights();
        state.adjust_row_height(2, 5.0);
        lent.reorder(10, |p| Some(9 - p));
        assert!(state.reorder_with(lent, 10, reverse).is_ok());
        assert_eq!(state.live_height(7), 35.0, "measured since the loan");
        assert_eq!(state.live_height(8), 40.0, "measured by the mapping");
    }

    /// Codex 5 (F1 review 4): a mapping that scrolls the list to row 7
    /// changes what the anchor was worked out from: the commit, one for
    /// both reorders, refuses, and the scroll stands (the restored anchor
    /// never overwrites it).
    #[test]
    fn a_mapping_that_scrolls_refuses_either_reorder_and_the_scroll_stands() {
        let state = ListState::new(30.0);
        state.heights_mut(|ext| *ext = ExtentTree::new(10, units(30.0)));
        let scrolls = |p: u64| {
            state.scroll_to_row(7);
            Some(p)
        };
        let mut lent = state.lend_heights();
        lent.reorder(10, Some);
        assert!(state.reorder_with(lent, 10, scrolls).is_err(), "reorder_with refused");
        assert_eq!(state.peek(|s| s.position.anchor()).unwrap().row, 7, "row 7 stands");
        state.scroll_to_row(0);
        assert!(!state.reorder(10, scrolls), "plain reorder refused");
        assert_eq!(state.peek(|s| s.position.anchor()).unwrap().row, 7, "row 7 stands");
        assert!(state.reorder(10, |p| Some(9 - p)), "a mapping that only maps commits");
        assert_eq!(
            state.peek(|s| s.position.anchor()).unwrap().row,
            2,
            "the anchor follows its row"
        );
    }

    /// Codex 3 (F1 review 5): the read set is taken before any call of
    /// `to`. Ten rows, one measured since the loan; only the first call of
    /// `to` (the measured row's, or the heights') scrolls to row 7, the
    /// rest map `9 - p`. Either reorder refuses, and row 7 stands.
    #[test]
    fn a_first_call_of_to_that_scrolls_refuses_either_reorder() {
        for with_loan in [true, false] {
            let state = ListState::new(30.0);
            state.heights_mut(|ext| {
                *ext = ExtentTree::new(10, units(30.0));
                ext.set(3, units(30.0));
            });
            let first = std::cell::Cell::new(true);
            let to = |p: u64| {
                if first.replace(false) {
                    state.scroll_to_row(7);
                }
                Some(9 - p)
            };
            if with_loan {
                let mut lent = state.lend_heights();
                state.adjust_row_height(3, 16.0);
                lent.reorder(10, |p| Some(9 - p));
                assert!(state.reorder_with(lent, 10, to).is_err(), "reorder_with refused");
            } else {
                state.adjust_row_height(3, 16.0);
                assert!(!state.reorder(10, to), "plain reorder refused");
            }
            assert!(!first.get(), "`to` ran");
            assert_eq!(state.peek(|s| s.position.anchor()).unwrap().row, 7, "row 7 stands");
        }
    }

    /// Codex 2 (F1 review 6): the window's focus is in the read set. The
    /// first call of `to` moves focus from A to B (the window's state, the
    /// list's unchanged): either reorder refuses, and focus stays on B.
    #[test]
    fn a_first_call_of_to_that_moves_focus_refuses_either_reorder() {
        for with_loan in [true, false] {
            let state = ListState::new(30.0);
            state.heights_mut(|ext| {
                *ext = ExtentTree::new(10, units(30.0));
                ext.set(3, units(30.0));
            });
            let (a, b) = (crate::FocusHandle::new(), crate::FocusHandle::new());
            crate::focus::set_focus(Some(a.id()), false);
            let first = std::cell::Cell::new(true);
            let to = |p: u64| {
                if first.replace(false) {
                    crate::focus::set_focus(Some(b.id()), false);
                }
                Some(9 - p)
            };
            if with_loan {
                let mut lent = state.lend_heights();
                state.adjust_row_height(3, 16.0);
                lent.reorder(10, |p| Some(9 - p));
                assert!(state.reorder_with(lent, 10, to).is_err(), "reorder_with refused");
            } else {
                assert!(!state.reorder(10, to), "plain reorder refused");
            }
            assert_eq!(
                crate::untracked(crate::focus::focused),
                Some(b.id()),
                "focus stays on B"
            );
        }
    }

    /// Codex 6 (F1 review 7): a `to` that panics ends the loan it was
    /// given, so no row measured after it is noted for a loan nothing can
    /// take back.
    #[test]
    fn a_panicking_to_ends_the_loan_it_was_given() {
        let state = ListState::new(30.0);
        state.heights_mut(|ext| *ext = ExtentTree::new(10, units(30.0)));
        let mut lent = state.lend_heights();
        state.adjust_row_height(3, 16.0);
        lent.reorder(10, |p| Some(9 - p));
        let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            state.reorder_with(lent, 10, |_| panic!("a mapping fails")).is_ok()
        }));
        assert!(ran.is_err(), "the panic is raised");
        assert!(!state.is_lent(), "the loan ended");
        state.adjust_row_height(4, 16.0);
        assert!(
            state.read(|s| s.since_lent.is_empty()).unwrap_or(false),
            "nothing is noted for it"
        );
    }

    /// Codex 4 (F1 review 8): a `to` that disposes the list refuses the
    /// reorder quietly (no failure in a debug build) and hands the
    /// caller's heights back whole, never a default tree in their place:
    /// whether it disposes it while the measured rows are mapped (a row
    /// measured since the loan) or as the anchor is followed (none).
    #[test]
    fn a_to_that_disposes_the_list_gets_the_callers_heights_back() {
        for measured in [true, false] {
            let state = ListState::new(30.0);
            state.heights_mut(|ext| *ext = ExtentTree::new(10, units(30.0)));
            let mut lent = state.lend_heights();
            if measured {
                state.adjust_row_height(3, 16.0);
            }
            lent.reorder(10, |p| Some(9 - p));
            let called = std::cell::Cell::new(false);
            let refused = state.reorder_with(lent, 10, |p| {
                if !called.replace(true) {
                    state.dispose();
                }
                Some(9 - p)
            });
            assert!(called.get(), "`to` ran");
            let back = refused.expect_err("refused");
            assert_eq!(back.extents.len(), 10, "the caller's heights, not a default tree");
            assert_eq!(back.extents.height(0), Some(units(30.0)));
        }
    }

    /// Opus 3 (F1 review 4): a splice inside plain reorder's mapping is
    /// not lost under heights reordered from before it: the commit sees the
    /// heights written since it read them and refuses.
    #[test]
    fn a_splice_inside_plain_reorders_mapping_is_not_lost() {
        let state = ListState::new(30.0);
        state.heights_mut(|ext| *ext = ExtentTree::new(10, units(30.0)));
        let spliced = std::cell::Cell::new(false);
        let splices = |p: u64| {
            if !spliced.replace(true) {
                state.splice(0, 0, 5);
            }
            Some(9 - p)
        };
        assert!(!state.reorder(10, splices), "refused");
        assert_eq!(state.peek(|s| s.extents.len()).unwrap(), 15, "the splice stands");
    }

    /// A fork's first write of a list copies its state in O(1), however
    /// many rows were measured since a loan (Codex, F1 review 1), and
    /// putting it back costs what it touched.
    #[cfg(debug_assertions)]
    #[test]
    fn a_fork_copies_a_list_with_many_rows_measured_since_a_loan_in_o_1() {
        let state = ListState::new(30.0);
        let n = 100_000_u64;
        state.heights_mut(|ext| {
            *ext = ExtentTree::new(n, units(30.0));
            for r in 0..n {
                ext.set(r, units(20.0));
            }
        });
        let _lent = state.lend_heights();
        for r in 0..n {
            state.adjust_row_height(r, 1.0);
        }
        let ((), bytes) = crate::heap::allocated_bytes(|| {
            let _cold = crate::engine::ColdFrame::begin();
            state.adjust_row_height(0, 1.0);
        });
        assert!(bytes < 64 * 1024, "{bytes} bytes for one write of one list");
        assert_eq!(state.live_height(0), 21.0, "put back");
    }

    /// The rows noted since a loan fill their allocation, then a fork notes
    /// one more (Codex, F1 review 2): the fork's note goes to a tail of its
    /// own, O(its notes), and after the rollback the live allocation is the
    /// one it was, at the room it had.
    #[cfg(debug_assertions)]
    #[test]
    fn a_fork_never_grows_the_live_notes() {
        let state = ListState::new(30.0);
        let n = 16_384_u64;
        state.heights_mut(|ext| {
            *ext = ExtentTree::new(n + 1, units(30.0));
            for r in 0..=n {
                ext.set(r, units(30.0));
            }
        });
        let _lent = state.lend_heights();
        for r in 0..n {
            state.adjust_row_height(r, 1.0);
        }
        let room = |state: &ListState| {
            state
                .peek(|s| {
                    let (at, room) = s
                        .since_lent
                        .items
                        .with(|items| (items.as_ptr().addr(), items.capacity()));
                    (at, room, s.since_lent.len)
                })
                .expect("alive")
        };
        let before = room(&state);
        assert_eq!(before.1, before.2, "full");
        let ((), bytes) = crate::heap::allocated_bytes(|| {
            let _cold = crate::engine::ColdFrame::begin();
            state.adjust_row_height(n, 1.0);
            let noted = state.peek(|s| (s.since_lent.len, s.since_lent.tail.len()));
            assert_eq!(noted, Some((16_384, 1)), "the shared ones, and its own");
        });
        // The fork's own bookkeeping, not a copy of the 16384 notes (256 KB).
        assert!(bytes < 32 * 1024, "{bytes} bytes for one note in a fork");
        assert_eq!(room(&state), before, "the live allocation, as it was");
        assert_eq!(state.peek(|s| s.since_lent.to_vec().len()), Some(16_384));
    }

    /// ADR-0034, S7: a check's first write of one small field of a list
    /// with many rows built, pinned and holders waiting copies none of
    /// them: its copy shares the rows built and the holders waiting (each
    /// waiter by identity), and live is as it was after.
    #[cfg(debug_assertions)]
    #[test]
    fn a_checks_first_write_to_a_list_shares_its_rows_and_waiters() {
        let state = ListState::new(30.0);
        let n = 20_000_u64;
        let keys: Vec<ElementKey> = (0..n).collect();
        let pins: Vec<(u64, ElementKey)> = (0..n).map(|r| (r, r)).collect();
        state.write(|s| {
            let rows = BuiltRows {
                keys: &keys,
                pins: &pins,
                pins_before: 7,
                ..BuiltRows::default()
            };
            Built::set(&mut s.built, rows, Signalled::default());
        });
        let wake: Rc<dyn Fn()> = Rc::new(|| ());
        for holder in 1..=1_000 {
            state.wait_for_heights(holder, Rc::downgrade(&wake));
        }
        let roots = |state: ListState| {
            state
                .peek(|s| (Rc::clone(&s.built), Rc::clone(&s.waiting), s.holder))
                .expect("alive")
        };
        let (built, waiting, holder) = roots(state);
        assert_eq!(holder, None);
        let (shared, bytes) = crate::engine::in_cold_frame(|| {
            crate::heap::allocated_bytes(|| {
                assert!(state.claim_heights(5_000), "claimed in the check");
                let (b, w, h) = roots(state);
                assert_eq!(h, Some(5_000), "the check reads its write");
                Rc::ptr_eq(&b, &built) && Rc::ptr_eq(&w, &waiting)
            })
        });
        assert!(shared, "the check's copy shares the rows built and the waiters");
        // The rows built and pinned are 480 KB, the waiters 24 KB: the
        // copy is the fork's own bookkeeping.
        assert!(bytes < 16 * 1024, "{bytes} bytes for one write of one field");
        let (b, w, h) = roots(state);
        assert_eq!(h, None, "live is as it was");
        assert!(Rc::ptr_eq(&b, &built) && Rc::ptr_eq(&w, &waiting));
        assert_eq!(
            (b.keys.len(), b.pins.len(), b.pins_before, w.len()),
            (20_000, 20_000, 7, 1_000)
        );
        assert!(
            w.iter().all(|(_, waiter)| waiter.ptr_eq(&Rc::downgrade(&wake))),
            "the waiters by identity"
        );
        drop((b, w));
        assert_eq!(
            (Rc::strong_count(&built), Rc::strong_count(&waiting)),
            (2, 2),
            "live's and this test's: the check's copy is gone"
        );
    }

    /// A list of the rows `ids` holds, keyed and labelled by id, `tall(id)`
    /// pixels each, in a 300 px viewport; the row `focus` names tracks its handle.
    fn by_id(
        state: &ListState,
        ids: Signal<Vec<u64>>,
        tall: fn(u64) -> f32,
        focus: Option<(u64, crate::FocusHandle)>,
    ) -> Scenario {
        let st = *state;
        Scenario::measuring(
            move || {
                let at = move |v: &[u64], i: u64| usize::try_from(i).ok().and_then(|i| v.get(i)).copied().unwrap_or(0);
                div()
                    .width(300.0)
                    .child(
                        virtual_each(
                            &st,
                            move || ids.with(|v| u64::try_from(v.len()).unwrap_or(0)),
                            move |i| ids.with(|v| at(v, i)),
                            move |row| {
                                let id = row.key();
                                let d = div().height(tall(id)).child(text(format!("row {id}")));
                                match focus {
                                    Some((f, h)) if f == id => d.track_focus(h),
                                    _ => d,
                                }
                                .into_element()
                            },
                        )
                        .height(300.0),
                    )
                    .into_element()
            },
            300,
            300,
            1.0,
        )
        .unwrap()
    }

    /// Codex (M15 review 1): the reader's row sorted deep behind rows never
    /// measured, estimated 24 px, that lay out at 48: the anchor holds at
    /// its offset through the layouts that measure them, as a row scrolled
    /// to does, and no row above it is taken for the anchor.
    #[test]
    fn the_readers_row_sorted_behind_taller_rows_stays_at_its_offset() {
        let state = ListState::new(24.0);
        let ids: Signal<Vec<u64>> = Signal::new((0..1_000).collect());
        let mut s = by_id(&state, ids, |id| if id < 50 { 24.0 } else { 48.0 }, None);
        s.settle().unwrap();
        s.act("row 10, 5 px above the top", || {
            state.scroll_to(Anchor {
                row: 10,
                key: None,
                offset: 5.0,
            });
        });
        s.settle().unwrap();
        assert_eq!(top_of(&s, 10), Some(-5.0));
        // Ids 50..850 first, then 0..50: id 10 goes to 810, behind 800
        // rows that lay out twice as tall as the estimate.
        let to = |p: u64| {
            Some(if p < 50 {
                p + 800
            } else if p < 850 {
                p - 50
            } else {
                p
            })
        };
        s.act("sort", || {
            ids.update(|v| v[..850].rotate_left(50));
            state.reorder(1_000, to);
        });
        s.settle().unwrap();
        assert_eq!(state.anchor().row, 810);
        assert_eq!(top_of(&s, 10), Some(-5.0), "the reader's row where it was");
    }

    /// Codex (M15 review 2): a row below the viewport brought into view
    /// (its bottom at the viewport's), and the data sorted before the
    /// layout: the row is found at its new index and its bottom is still
    /// the viewport's.
    #[test]
    fn a_reorder_keeps_the_alignment_of_a_pending_scroll() {
        let state = ListState::new(24.0);
        let ids: Signal<Vec<u64>> = Signal::new((0..1_000).collect());
        let mut s = by_id(&state, ids, |_| 24.0, None);
        s.settle().unwrap();
        let to = |p: u64| {
            Some(match p {
                40 => 60,
                60 => 40,
                p => p,
            })
        };
        s.act("row 40 into view, then sorted to 60", || {
            state.scroll_into_view(40);
            ids.update(|v| v.swap(40, 60));
            state.reorder(1_000, to);
        });
        s.settle().unwrap();
        assert_eq!(top_of(&s, 40), Some(300.0 - 24.0), "its bottom at the viewport's");
    }

    /// Codex (M15 review 1): focus moved to a row and the data sorted in
    /// the same turn, the row going far from the window: the row is found
    /// from what holds focus now, not from the last layout, and is kept
    /// built and focused.
    #[test]
    fn a_row_focused_then_sorted_away_in_the_same_turn_keeps_focus() {
        let state = ListState::new(24.0);
        let ids: Signal<Vec<u64>> = Signal::new((0..1_000).collect());
        let h = crate::FocusHandle::new();
        let mut s = by_id(&state, ids, |_| 24.0, Some((3, h)));
        s.settle().unwrap();
        // Rows 3 and 900 trade places; the reader's row (0) stays.
        let to = |p: u64| {
            Some(match p {
                3 => 900,
                900 => 3,
                p => p,
            })
        };
        s.act("focus row 3 and sort it away", || {
            h.focus();
            ids.update(|v| v.swap(3, 900));
            state.reorder(1_000, to);
        });
        s.settle().unwrap();
        assert_eq!(top(&s), 0, "the window stayed at the top");
        assert_eq!(s.read(crate::focus::focused), Some(h.id()), "row 3 keeps focus");
        assert_eq!(state.focused_row(), Some(900), "kept built at its new index");
    }

    #[test]
    fn scrolling_back_and_forth_shapes_nothing_again() {
        let state = ListState::new(30.0);
        let mut s = scenario(&state);
        s.hover(100.0, 200.0);
        let mut shaped = Vec::new();
        for _ in 0..8 {
            for dy in [150.0, -150.0] {
                s.wheel(dy);
                shaped.push(s.frame("wheel").unwrap().shaped);
                s.settle().unwrap();
            }
        }
        // Rows leaving the viewport stay prefetched, their text kept shaped.
        assert_eq!(shaped.iter().skip(4).sum::<u64>(), 0, "{shaped:?}");
    }

    /// A list built while its owner ran and laid out after the owner ended
    /// (a layer's content mounted late) is inert: its bindings read through
    /// the handle, never a signal the owner disposed.
    #[test]
    fn a_list_laid_out_after_its_owner_ended_is_inert() {
        let scope = crate::Scope::new();
        let built = scope.run(|| {
            let state = ListState::new(24.0);
            state.fit_rows(Some(200.0));
            virtual_each(
                &state,
                move || 50,
                |i| i,
                move |row| {
                    let i = row.key();
                    div().height(24.0).child(text(format!("row {i}"))).into_element()
                },
            )
            .into_element()
        });
        scope.dispose();
        let built = Rc::new(std::cell::RefCell::new(Some(built)));
        let mut s = Scenario::measuring(
            move || {
                div()
                    .width(300.0)
                    .child(built.borrow_mut().take().unwrap_or_else(|| div().into_element()))
                    .into_element()
            },
            300,
            300,
            1.0,
        )
        .unwrap();
        // The view hands over one element built before: a cold build of
        // it has nothing to build again.
        s.check_cold(false);
        s.settle().unwrap();
    }

    /// What a list and its scroll container hold, as their readers see it.
    #[cfg(debug_assertions)]
    fn held(state: ListState) -> String {
        let list = state
            .read(|s| {
                format!(
                    "{:?} {:?} {:?} {:?} {:?} {} {} {:?} {} {} {:?} {:?} {:?} {}",
                    s.position.anchor(),
                    s.window,
                    s.position.request(),
                    s.built.keys,
                    s.viewport,
                    s.extents.extent(),
                    s.extents.runs(),
                    s.extents.height(3),
                    s.follow,
                    s.pinned,
                    s.to_end,
                    s.built.pins,
                    s.since_lent,
                    s.shape,
                )
            })
            .unwrap_or_default();
        let scroll = state.scroll().expect("alive");
        format!(
            "{list} | {:?} {} {:?} {:?} {}",
            scroll.offset(),
            scroll.wheels(),
            scroll.reach(),
            scroll.layout(),
            scroll.is_alive()
        )
    }

    /// A list written through inside a fork (ADR-0028, the alias test):
    /// its anchor, window, heights and scroll moved there are put back
    /// after, and a copy of the handle made before the fork reads the
    /// same as the handle. A list the fork made is gone with it.
    #[cfg(debug_assertions)]
    #[test]
    fn what_a_fork_writes_through_a_list_is_put_back() {
        let state = ListState::new(30.0);
        let mut s = scenario(&state);
        s.act("down", || state.scroll_to_row(400));
        s.settle().unwrap();
        let alias = state;
        let before = held(state);
        let made = {
            let _cold = crate::engine::ColdFrame::begin();
            state.scroll_to_row(9_000);
            state.follow_tail(true);
            state.heights_mut(|e| {
                e.set(3, 99);
                e.splice(0, 1, 5);
            });
            let mut laid = state.scroll().and_then(|h| h.layout()).expect("laid out");
            laid.bounds.height = 123.0;
            laid.offset.1 += 50.0;
            let _moved = state.laid_out(state.scroll().expect("alive"), &laid, None);
            state.scroll().expect("alive").scroll_to((0.0, 5_000.0));
            assert_ne!(held(alias), before, "the fork sees its own writes through any copy");
            ListState::new(10.0)
        };
        assert_eq!(held(state), before, "put back");
        assert_eq!(held(alias), before, "the copy made before reads the same");
        assert!(!made.is_alive(), "what the fork made went with it");
        // The fork's id never names a live list made after it (Codex, F1
        // review 1): its slot is reused under a later generation.
        let later = ListState::new(10.0);
        assert!(!made.is_alive(), "the fork's handle does not alias the later list");
        made.dispose();
        assert!(later.is_alive(), "disposing the fork's handle leaves the later list");
        later.dispose();
        s.settle().unwrap();
        assert_eq!(top(&s), 400, "the live list is where it was");
    }
}
