//! The windowed list (ADR-0026, K4c): a virtual list whose rows are a
//! keyed [`each`] and whose source is the window.
//!
//! - **Built once.** [`virtual_each`] builds the list's boxes once; what
//!   changes after is the [`each`] of its rows. Its source is the window:
//!   the rows in view and prefetched, the rows pinned outside it (the one
//!   holding focus and those kept around it, the active row, the rows
//!   between the ends of a selection), and the room
//!   below the last row, in data order. It reads the list's state (the
//!   anchor, the window, the heights) and the data (`rows`, `key`), so a
//!   window moved by the list's layout hook, a scroll asked for or data
//!   that changed marks the [`each`] alone, and its commit mounts the rows
//!   that came and disposes the ones that left. Nothing else is built
//!   again, and the owner's body does not run.
//! - **A row is its key.** A kept key is the same row: its scope, its state,
//!   its focus and its node, wherever data moves it, pinned or in the
//!   window. Its row of the data and whether it is pinned are its item, so a
//!   row moved by data is written its new index ([`ListRow::index`]) and a
//!   row that scrolls out while it holds focus is placed outside the
//!   viewport by its own bindings. A key that leaves the window is
//!   unmounted and its scope disposed; one that comes back is a new mount
//!   (no row is pooled across keys, ADR-0026).
//! - **The plan** the source works out (the window, the keys, the pins, the
//!   anchor followed onto its key's new row) is what the layout hook takes
//!   in after the rows it built are laid out, as a render's is
//!   ([`super::ListState::take`]). The source keeps it in the list's state
//!   ([`super::State::planned`]), the one it kept while an equal one comes
//!   again, so a plan is taken once; a cold frame keeps its own in its copy
//!   of the state.

#[cfg(debug_assertions)]
use crate::hash::Map;
use std::rc::Rc;

use super::{LISTS, ListState, Plan, pixels, resize, row_wrapper, thumb, total};
#[cfg(debug_assertions)]
use crate::component::{DuplicateKey, report_duplicate};
use crate::component::{Row, each};
use crate::element::{Div, Element, ElementKey, IntoElement, Role, div};
use crate::prelude::*;

/// What a row of the window is: a row of the data, in the window or pinned
/// outside it, or the room below the last row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Slot {
    /// Row `row` of the data, keyed `key`; `pinned`: kept built outside
    /// the window, above the viewport where nothing shows it.
    Row { row: u64, key: ElementKey, pinned: bool },
    /// The spacer standing for the window's `index`-th gap, rows not built
    /// (D455 4): as tall as they are, so the next rows lie at their offsets.
    /// Its height's bits, in pixels.
    Gap { index: usize, height: u32 },
    /// The room below the last row: its height's bits, in pixels.
    End { height: u32 },
}

/// A slot's key in the [`each`]: a row's own, a gap's place, the room below.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum SlotKey {
    Row(ElementKey),
    Gap(usize),
    End,
}

/// Diagnostics (a duplicate key) name a row by its own key.
impl std::fmt::Debug for SlotKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Row(key) => write!(f, "{key:?}"),
            Self::Gap(index) => write!(f, "gap {index}"),
            Self::End => f.write_str("end"),
        }
    }
}

impl Slot {
    fn key(&self) -> SlotKey {
        match *self {
            Self::Row { key, .. } => SlotKey::Row(key),
            Self::Gap { index, .. } => SlotKey::Gap(index),
            Self::End { .. } => SlotKey::End,
        }
    }
}

/// The most rows a windowed list's debug check of its whole source reads
/// ([`check_keys`], D033): about a million keys hashed, tens of
/// milliseconds in a debug build, per change of what it read. Larger
/// sources are told once as not checked whole (their window's [`each`]
/// still tells what it shows). The change log (K5) lifts it.
#[cfg(debug_assertions)]
const KEYS_CHECKED_MAX: u64 = 1 << 20;

/// A row of a windowed list's [`each`].
pub(super) type RowOf = Row<Slot, SlotKey>;

/// Row `r`'s row of the data, tracked.
pub(super) fn row_of(r: RowOf) -> u64 {
    r.with_item(|s| match *s {
        Slot::Row { row, .. } => row,
        Slot::Gap { .. } | Slot::End { .. } => 0,
    })
}

/// What a windowed list's scroll container hands its layout hook: the
/// plan is the one the list's state keeps ([`super::State::planned`]).
pub(crate) struct Windowed(pub(super) ListState);

/// A row of a [`virtual_each`], handed to its view once, when its key comes
/// into the window: a `Copy` handle.
#[derive(Clone, Copy, Debug)]
pub struct ListRow {
    row: RowOf,
    key: ElementKey,
}

impl ListRow {
    /// Its row of the data, tracked: a binding that reads it runs again
    /// when data moves its key to another row.
    #[must_use]
    pub fn index(&self) -> u64 {
        row_of(self.row)
    }

    /// Its row of the data, untracked (what a view reads as it builds).
    #[must_use]
    pub fn index_untracked(&self) -> u64 {
        crate::reactive::untracked(|| row_of(self.row))
    }

    /// Its key, fixed for the row's life.
    #[must_use]
    pub fn key(&self) -> ElementKey {
        self.key
    }

    /// Whether it is kept built outside the window (it holds focus, is
    /// next to the row that does, is the active row, or holds selected
    /// text), tracked.
    #[must_use]
    pub fn is_pinned(&self) -> bool {
        self.row.with_item(|s| matches!(s, Slot::Row { pinned: true, .. }))
    }
}

impl ListState {
    /// The window as the source of a windowed list's [`each`], over `rows`
    /// rows keyed `key`: the rows pinned before it, its rows, those pinned
    /// after it, and the room below the last row once the window reaches
    /// it. Tracks what moves the window ([`super::State::version`]) and
    /// what `rows` and `key` read. The plan it is worked out from is kept
    /// for the layout hook.
    fn slots(self, rows: &dyn ListRows, key: &dyn Fn(u64) -> ElementKey) -> Vec<Slot> {
        // Its owner ended: it holds no rows.
        let Some(version) = self.peek(|s| s.version) else {
            return Vec::new();
        };
        let at = version.with(|v| *v);
        let plan = self.plan(rows, key);
        if !self.is_alive() {
            return Vec::new();
        }
        let w = plan.window;
        let (before, after) = plan.pins.split_at(plan.pins_before.min(plan.pins.len()));
        let pin = |&(row, key): &(u64, ElementKey)| Slot::Row { row, key, pinned: true };
        let mut out = Vec::with_capacity(
            plan.keys
                .len()
                .saturating_add(plan.gaps.len())
                .saturating_add(plan.pins.len())
                .saturating_add(1),
        );
        out.extend(before.iter().map(pin));
        out.extend(plan.segments().each_child().filter_map(|child| match child {
            super::Child::Row(i, row) => Some(Slot::Row {
                row,
                key: *plan.keys.get(i)?,
                pinned: false,
            }),
            super::Child::Gap(index) => {
                let extent = plan.gaps.get(index)?.extent;
                #[cfg(test)]
                let extent = if super::broken(super::Broken::TopToBuilt) {
                    0
                } else {
                    extent
                };
                Some(Slot::Gap {
                    index,
                    height: crate::convert::f64_to_f32(pixels(extent)).to_bits(),
                })
            }
        }));
        // The pins continuing the window are laid in its column, in the
        // scroll range (an opening's rows past the side's cap, D457 2); the
        // others stay out of it.
        let continuing = plan.continuing();
        out.extend(after.iter().enumerate().map(|(i, &(row, key))| Slot::Row {
            row,
            key,
            pinned: i >= continuing,
        }));
        let laid = w.last.saturating_add(u64::try_from(continuing).unwrap_or(u64::MAX));
        let end_space = plan.end_space.height();
        if laid >= plan.rows && end_space > 0.0 {
            out.push(Slot::End {
                height: end_space.to_bits(),
            });
        }
        self.keep_plan(plan, at);
        out
    }

    /// Keep `plan`, worked out at version `at`, for the layout hook, under a
    /// new number, unless an equal one is kept: that one stays, with its
    /// number, so it is taken once (and again when the rows built were let
    /// go, [`super::forget_built`]). Either way the plan standing is now
    /// the one for version `at` ([`super::State::planned_at`]). Moves
    /// nothing (no reader's scroll is taken in, as [`Self::poke`] does): a
    /// cache of what the source worked out.
    fn keep_plan(self, plan: Plan, at: u64) {
        let kept = self
            .peek(|s| s.planned.as_ref().is_some_and(|(_, p)| **p == plan))
            .unwrap_or(true);
        LISTS.with_borrow(|l| {
            l.write(self.0, |s| {
                s.planned_at = at;
                if !kept {
                    s.scroll.mark_feedback();
                    s.plans = s.plans.wrapping_add(1);
                    s.planned = Some((s.plans, Rc::new(plan)));
                }
            })
        });
    }
}

/// Debug builds: the list's check of its whole source for keys two rows
/// share (ADR-0026, D033), which the window's [`each`] cannot see while
/// one of them is outside it. An effect the list's owner owns: it reads
/// `rows()` and every `key(i)`, tracked, so it runs again when one of them
/// changes (a key changed in place at the same row count too), never on a
/// scroll. One snapshot, checked whole in one turn, up to
/// [`KEYS_CHECKED_MAX`] rows; over it, told once that it is not checked.
/// A key is told once while it stays duplicated, and not when the window
/// shows it twice (its [`each`] tells that one).
#[cfg(debug_assertions)]
fn check_keys(
    s: ListState,
    rows: Rc<dyn ListRows>,
    key: Rc<dyn Fn(u64) -> ElementKey>,
    source: crate::access::RowSource,
) {
    use std::cell::{Cell, RefCell};
    let reported: RefCell<Vec<ElementKey>> = RefCell::new(Vec::new());
    let too_large = Cell::new(false);
    let group_fault = Cell::new(false);
    let _check = crate::reactive::Effect::new(move || {
        // Its state was disposed: no list to check (nor plan to work out).
        if s.peek(|_| ()).is_none() {
            return;
        }
        let n = rows.row_count();
        if n > KEYS_CHECKED_MAX {
            if !too_large.replace(true) {
                report_duplicate(DuplicateKey {
                    node: "virtual_each",
                    site: source.site,
                    key: format!("not checked: {n} rows, over {KEYS_CHECKED_MAX}"),
                    count: 0,
                });
            }
            return;
        }
        let mut seen: Map<ElementKey, u32> =
            Map::with_capacity_and_hasher(usize::try_from(n).unwrap_or(0), crate::hash::Fixed::default());
        for i in 0..n {
            let c = seen.entry(key(i)).or_insert(0);
            *c = c.saturating_add(1);
        }
        // A speculative check must not fail the source or report a grouping
        // fault for a snapshot the application could not finish reading.
        if let Ok(bad) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| noncontiguous(&*rows, n)))
            && !group_fault.replace(bad)
            && bad
        {
            crate::access::report_row_fault(crate::access::RowFault {
                list: source.list,
                component: source.component,
                site: source.site,
                reason: "group-not-contiguous",
            });
        }
        let mut repeated: Vec<(ElementKey, u32)> = seen.into_iter().filter(|&(_, c)| c > 1).collect();
        repeated.sort_unstable();
        // What the window builds as things stand (worked out as its source
        // does, before or after it ran), read untracked: a scroll is no
        // reason to run again.
        let shown = if repeated.is_empty() {
            Vec::new()
        } else {
            let plan = crate::reactive::untracked(|| s.plan(&*rows, &*key));
            plan.keys
                .into_iter()
                .chain(plan.pins.into_iter().map(|(_, k)| k))
                .collect()
        };
        let mut was = reported.borrow_mut();
        for &(k, count) in &repeated {
            let twice = shown.iter().filter(|&&x| x == k).count() >= 2;
            if twice || was.contains(&k) {
                continue;
            }
            report_duplicate(DuplicateKey {
                node: "virtual_each",
                site: source.site,
                key: format!("{k:?}"),
                count,
            });
        }
        was.clear();
        was.extend(repeated.iter().map(|&(k, _)| k));
    });
}

#[cfg(debug_assertions)]
fn noncontiguous(rows: &dyn ListRows, count: u64) -> bool {
    let mut previous = None;
    let mut bad = false;
    for row in 0..count {
        let heading = rows.group_heading(row);
        bad |= heading.is_some_and(|h| h > row || (h != row && heading != previous));
        previous = heading;
    }
    bad
}

/// The display rows of a virtual list and their positions among accessible items.
pub trait ListRows {
    /// Number of display rows contributing to the virtual scroll range.
    fn row_count(&self) -> u64;

    /// Number of logical items used for accessibility set size.
    fn item_count(&self) -> usize {
        usize::try_from(self.row_count()).unwrap_or(usize::MAX)
    }

    /// One-based rank in the item set, or None for a decorative row.
    fn item_position(&self, index: usize) -> Option<usize> {
        index.checked_add(1)
    }

    /// The heading row of this row's group, or none for an ungrouped row.
    /// A heading returns its own index, and every member follows it contiguously.
    /// Both the window and each mounted row track this read.
    fn group_heading(&self, _row: u64) -> Option<u64> {
        None
    }
}

impl<F: Fn() -> u64> ListRows for F {
    fn row_count(&self) -> u64 {
        self()
    }
}

/// A list of `rows()` rows, each built by `view` once, when its key comes
/// into view or the prefetch margin around it, and disposed when it leaves
/// (ADR-0026, K4c): a windowed [`each`] keyed `key(i)`. Size it as any box
/// (it fills what it is given: give it a height, or
/// [`ListState::fit_rows`] before building it); it scrolls by itself.
///
/// `rows` and `key` are the source of the rows, tracked by the list's
/// [`each`] alone: data that changes what they give moves, mounts and
/// disposes rows, and runs nothing else. A row's view runs once per mount:
/// what it shows of changing data it reads in bindings, its row of the
/// data through [`ListRow::index`]. The active row is the one
/// [`ListState::active_from`] gives (read by the source, tracked).
#[track_caller]
pub fn virtual_each<E: IntoElement>(
    state: &ListState,
    rows: impl ListRows + 'static,
    key: impl Fn(u64) -> ElementKey + 'static,
    view: impl Fn(ListRow) -> E + 'static,
) -> Div {
    virtual_each_in(state, rows, key, view, |viewport| viewport)
}

/// [`virtual_each`] with its scroll container (`virtual-list-viewport`)
/// styled by `viewport`: a fade over its edge, a gap's worth of padding.
#[track_caller]
pub fn virtual_each_in<E: IntoElement>(
    state: &ListState,
    rows: impl ListRows + 'static,
    key: impl Fn(u64) -> ElementKey + 'static,
    view: impl Fn(ListRow) -> E + 'static,
    viewport: impl FnOnce(Div) -> Div,
) -> Div {
    let s = *state;
    let Some((scroll, fit)) = s.peek(|st| (st.scroll, st.fit)) else {
        // Its owner ended: it holds no rows.
        return div().named("virtual-list");
    };
    let row_source = crate::access::RowSource::of(&view);
    LISTS.with_borrow(|lists| {
        lists.write(s.0, |st| {
            st.scroll.mark_feedback();
            st.windowed = true;
            #[cfg(debug_assertions)]
            {
                st.row_budget.source = Some(row_source);
            }
        })
    });
    let rows: Rc<dyn ListRows> = Rc::new(rows);
    let key: Rc<dyn Fn(u64) -> ElementKey> = Rc::new(key);
    #[cfg(debug_assertions)]
    check_keys(s, Rc::clone(&rows), Rc::clone(&key), row_source);
    let source = {
        let rows = Rc::clone(&rows);
        let key = Rc::clone(&key);
        move || s.slots(&*rows, &*key)
    };
    let positions = Rc::clone(&rows);
    let built = each(source, Slot::key, move |r: RowOf| match r.item_untracked() {
        Slot::Row { key: row_key, .. } => placed(r, row_key, &view, row_source, Rc::clone(&positions), Rc::clone(&key)),
        Slot::Gap { .. } => gap(r),
        Slot::End { .. } => end(r),
    });
    let scroller = viewport(
        crate::column(|_| {})
            .named("virtual-list-viewport")
            .position(Position::Absolute)
            .inset(0.0)
            .overflow_y(Overflow::Scroll)
            .overflow_x(Overflow::Hidden)
            .scrollbar_hidden(true),
    )
    .child(built)
    .track_scroll_built(&scroll, Rc::new(Windowed(s)));
    let count = Rc::clone(&rows);
    let hidden = move || s.peek(|st| st.no_scrollbar).is_none_or(|n| n.get());
    let list = div()
        .named("virtual-list")
        .position(Position::Relative)
        .overflow(Overflow::Hidden)
        .role(Role::List)
        .aria_row_count(move || count.item_count())
        .child(scroller)
        .child(thumb(s, hidden));
    match fit {
        Some(max) => {
            // Its rows' height so far; measured after layout, bound there.
            // Before its first layout, from the heights it starts with.
            let n = crate::reactive::untracked(|| rows.row_count());
            let rows_h = s
                .peek(|st| {
                    let mut ext = st.extents.clone();
                    if ext.len() != n {
                        resize(&mut ext, n);
                    }
                    crate::convert::f64_to_f32(pixels(total(st, &ext)))
                })
                .unwrap_or(0.0)
                .min(max);
            LISTS.with_borrow(|lists| lists.write(s.0, |st| st.initial_fit = rows_h));
            list.flex(Flex::NONE)
                .height(move || s.peek(|st| st.height).and_then(|h| h.get()).unwrap_or(rows_h))
        }
        None => list,
    }
}

/// Row `r`, keyed `k`, built by `view`: laid in the window's column, or,
/// pinned, kept built with its bottom on the viewport's top, out of the
/// scroll range. Where it is placed is bound to its item, so the same row
/// goes from one to the other.
fn placed<E: IntoElement>(
    r: RowOf,
    k: ElementKey,
    view: &impl Fn(ListRow) -> E,
    source: crate::access::RowSource,
    rows: Rc<dyn ListRows>,
    key: Rc<dyn Fn(u64) -> ElementKey>,
) -> Element {
    let pinned = move || r.with_item(|s| matches!(s, Slot::Row { pinned: true, .. }));
    let built = view(ListRow { row: r, key: k }).into_element();
    let wrapper = div().key(k).virtual_row_place(move || row_place(r, &*rows, &*key));
    row_wrapper(wrapper, built, source)
        .flex(Flex::NONE)
        .width(pct(100.0))
        .position(move || {
            if pinned() {
                Position::Absolute
            } else {
                Position::Relative
            }
        })
        .into_element()
}

fn row_place(r: RowOf, rows: &dyn ListRows, key: &dyn Fn(u64) -> ElementKey) -> crate::element::VirtualRowPlace {
    use crate::element::RowGroup;
    let row = row_of(r);
    let rank = usize::try_from(row).ok().and_then(|i| rows.item_position(i));
    let group = match crate::engine::attempt(|| {
        let heading = rows.group_heading(row).filter(|&h| h <= row)?;
        Some(RowGroup::Member {
            key: key(heading),
            heading: heading == row,
        })
    }) {
        Ok(group) => group,
        Err(failure) => {
            failure.dismiss();
            Some(RowGroup::Fault)
        }
    };
    (rank, group)
}

/// Read the earlier heading a row needs pinned. On failure the plan can
/// ask the next healthy row instead.
pub(super) fn read_group_heading(rows: &dyn ListRows, row: u64) -> Option<Option<u64>> {
    match crate::engine::attempt(|| rows.group_heading(row)) {
        Ok(heading) => Some(heading.filter(|&h| h < row)),
        Err(failure) => {
            failure.dismiss();
            None
        }
    }
}

/// The room below the last row, as tall as its item says.
fn end(r: RowOf) -> Element {
    spacer(r, "virtual-list-end")
}

/// The spacer standing for a gap of rows not built, as tall as they are.
fn gap(r: RowOf) -> Element {
    spacer(r, "virtual-list-gap")
}

fn spacer(r: RowOf, name: &'static str) -> Element {
    div()
        .named(name)
        .flex(Flex::NONE)
        .height(move || {
            r.with_item(|s| match *s {
                Slot::End { height } | Slot::Gap { height, .. } => f32::from_bits(height),
                Slot::Row { .. } => 0.0,
            })
        })
        .into_element()
}

#[cfg(test)]
mod tests;
