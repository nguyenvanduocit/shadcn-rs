//! A settled list publishes one atomic snapshot, with separate dependencies
//! for each projection. No user code runs under the list's slab borrow.
use super::{ElementKey, ExtentTree, ListState, Rc, RowLayout, Signal, pixels, signed_units, units};
use crate::reactive::{Computed, detached};

/// The settled viewport in logical pixels, in data coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct ListView {
    /// Width of the scroll container.
    pub width: f32,
    /// Visible height inside the padding.
    pub viewport: f32,
    /// Distance from the first data row to the viewport top.
    pub top: f64,
    /// Total row height including estimates, excluding end space.
    pub extent: f64,
    /// Room below the last row applied by the settled layout, in logical pixels.
    pub end_space: f64,
}

/// Which edge of the row to align with the viewport.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    /// The row starts below the top margin.
    Start,
    /// The row is centred, shifted down by the margin.
    Center,
    /// The row ends above the bottom margin.
    End,
}

/// How long a list keeps placing a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// Release once the measured row has been placed.
    UntilPlaced,
    /// Keep aligning as the rows or viewport change size.
    WhileGrowing,
}

/// The list's vertical scroll policy. Reader input takes over from a hold.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Stick {
    /// Keep the reader's place by the presented anchor.
    #[default]
    Free,
    /// Enable tail follow without moving. Use ListState::scroll_to_end to jump.
    End,
    /// Place a data row, creating room below the last row as needed.
    Row {
        /// Current data index.
        row: u64,
        /// Optional stable identity across edits.
        key: Option<ElementKey>,
        /// Alignment in the viewport.
        edge: Edge,
        /// Inset in logical pixels.
        margin: f32,
        /// Whether measurement completes the request.
        hold: Hold,
        /// Follow the end when growing content exceeds the room below.
        then_end: bool,
    },
}

/// The room below the data belongs to a placement. A zero-sized hold
/// records an exact fit. Only a natural end beyond the target can take
/// over from a growing row. Like a row height, both forms of room are
/// stored in the bounded extent units that the plan can actually use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum EndSpace {
    #[default]
    Natural,
    Held(u32),
    Manual(u32),
}

impl EndSpace {
    pub(super) fn at(top: u64, viewport: u64, extent: u64) -> Self {
        match top.saturating_add(viewport).checked_sub(extent) {
            Some(room) => Self::Held(u32::try_from(room).unwrap_or(u32::MAX)),
            None => Self::Natural,
        }
    }

    pub(super) fn units(self) -> u64 {
        match self {
            Self::Natural => 0,
            Self::Held(room) | Self::Manual(room) => u64::from(room),
        }
    }

    pub(super) fn height(self) -> f32 {
        crate::convert::f64_to_f32(pixels(self.units()))
    }

    /// A new jump leaves behind the previous anchor's support.
    pub(super) fn without_hold(self) -> Self {
        match self {
            Self::Held(_) => Self::Natural,
            other => other,
        }
    }
}

impl Stick {
    pub(super) fn map(self, to: impl FnOnce(u64) -> Option<u64>) -> Self {
        let mut next = self;
        if let Self::Row { row, .. } = &mut next {
            let Some(mapped) = to(*row) else { return Self::Free };
            *row = mapped;
        }
        next
    }

    /// Unclamped target in extent units. Only the difference between
    /// viewport and row is local. Never round the prefix to f32.
    pub(super) fn target(self, ext: &ExtentTree, viewport: u64) -> Option<u64> {
        let Self::Row { row, edge, margin, .. } = self else {
            return None;
        };
        let height = f64::from(ext.height(row)?);
        let delta = height - crate::convert::u64_to_f64(viewport);
        let inset = signed_units(f64::from(margin));
        let offset = match edge {
            Edge::Start => -inset,
            Edge::Center => delta * 0.5 - inset,
            Edge::End => delta + inset,
        };
        Some(
            ext.offset_of(row)
                .saturating_add_signed(crate::convert::f64_to_i64(offset.round())),
        )
    }

    pub(super) fn space(self, ext: &ExtentTree, viewport: f32) -> Option<EndSpace> {
        let vp = u64::from(units(viewport));
        self.target(ext, vp).map(|top| EndSpace::at(top, vp, ext.extent()))
    }
}

/// Between publications, keep the previous value of one changed row inline.
/// A second distinct edit, or a structural change, materializes the prior root.
/// Settled lists own only one growing index, including lists without readers.
#[derive(Clone, Default)]
pub(super) struct HeightChanges {
    pub(super) revision: u64,
    pub(super) published: HeightSnapshot,
}

/// A retained view of a list's live index, detached only when the two diverge.
#[derive(Clone, Default)]
pub(super) enum HeightSnapshot {
    #[default]
    Current,
    BeforeRow(u64, Option<u32>),
    Frozen(ExtentTree),
}

impl HeightSnapshot {
    pub(super) fn before_row(&mut self, live: &ExtentTree, row: u64, previous: Option<u32>) {
        match self {
            Self::Current => *self = Self::BeforeRow(row, previous),
            Self::BeforeRow(first, _) if *first != row => self.freeze(live),
            _ => {}
        }
    }

    pub(super) fn tree<'a>(&'a self, live: &'a ExtentTree) -> std::borrow::Cow<'a, ExtentTree> {
        use std::borrow::Cow;
        match self {
            Self::Current => Cow::Borrowed(live),
            Self::Frozen(tree) => Cow::Borrowed(tree),
            Self::BeforeRow(row, height) => {
                let mut root = live.clone();
                root.set_height(*row, *height);
                Cow::Owned(root)
            }
        }
    }

    pub(super) fn freeze(&mut self, live: &ExtentTree) {
        if !matches!(self, Self::Frozen(_)) {
            *self = Self::Frozen(self.tree(live).into_owned());
        }
    }
}

pub(super) struct Publication {
    view: ListView,
    rows: Rc<[RowLayout]>,
    stick: Stick,
    focus: Option<u64>,
    anchor: super::Anchor,
    window: std::ops::Range<u64>,
    at_end: bool,
    follow: bool,
    pins: Vec<u64>,
    revision: u64,
    heights: ExtentTree,
}

impl Publication {
    pub(super) fn capture(s: &super::State, view: ListView, rows: Rc<[RowLayout]>) -> Self {
        Self {
            view,
            rows,
            stick: s.stick,
            focus: s.pins.focus_row().map(|(row, _)| row),
            anchor: s.position.anchor(),
            window: s.window.first..s.window.last,
            at_end: s.pinned,
            follow: s.follow,
            pins: s.built.pins.iter().map(|(row, _)| *row).collect(),
            revision: s.height_changes.revision,
            heights: s.extents.clone(),
        }
    }
}

#[cfg(test)]
mod allocation_tests {
    use super::*;

    #[test]
    fn deferred_publication_keeps_the_captured_height_until_the_next_pass() {
        let list = ListState::new(20.0);
        list.sync_len(100);
        let capture = || {
            list.write(|s| (s.outputs, Publication::capture(s, ListView::default(), Rc::default())))
                .unwrap()
        };
        let (outputs, initial) = capture();
        outputs.publish(list, initial, 0);
        list.write(|s| super::super::measure_row(s, 4, 128));
        let (outputs, earlier) = capture();
        list.write(|s| super::super::measure_row(s, 7, 384));
        assert!(!list.is_measured(4));
        assert!(!list.is_measured(7));
        outputs.publish(list, earlier, 0);
        assert!(list.is_measured(4));
        assert!(!list.is_measured(7));
        assert_eq!(list.row_height(8), 2.0);
        let (outputs, later) = capture();
        outputs.publish(list, later, 0);
        assert_eq!(list.row_height(8), 4.0);
        assert!(list.is_measured(7));
    }

    #[test]
    fn a_list_without_a_feedback_pass_keeps_one_published_snapshot() {
        let list = ListState::new(20.0);
        list.sync_len(10_000_000);
        let (outputs, pass) = list
            .write(|s| {
                for value in 1..=10_000 {
                    super::super::measure_row(s, 8, value);
                }
                assert_eq!(s.extents.runs(), 3);
                assert!(matches!(s.height_changes.published, HeightSnapshot::Frozen(_)));
                (s.outputs, Publication::capture(s, ListView::default(), Rc::default()))
            })
            .unwrap();
        assert_eq!(list.len(), 0);
        outputs.publish(list, pass, 0);
        assert_eq!(list.len(), 10_000_000);
        assert_eq!(list.row_height(8), 156.25);
        assert_eq!(
            list.peek(|s| matches!(s.height_changes.published, HeightSnapshot::Current)),
            Some(true)
        );
    }

    #[test]
    fn successive_height_publications_leave_single_row_edits_unshared() {
        let list = ListState::new(20.0);
        list.sync_len(10_000);
        list.write(|s| {
            for row in 0..2_000 {
                let height = 20 + u32::try_from(row % 2).unwrap();
                super::super::measure_row(s, row, height);
            }
        });
        let publish = || {
            let (outputs, pass) = list
                .write(|s| (s.outputs, Publication::capture(s, ListView::default(), Rc::default())))
                .unwrap();
            outputs.publish(list, pass, 0);
        };
        publish();
        let mut total = 0u64;
        for row in 0..10 {
            let before = list.row_height(row);
            let allocations = list
                .write(|s| {
                    let ((), count) = crate::heap::allocations(|| {
                        assert!(super::super::measure_row(s, row, 48));
                    });
                    count
                })
                .unwrap();
            total = total.saturating_add(allocations);
            assert_eq!(list.row_height(row), before, "old publication survives a live write");
            publish();
            assert_eq!(list.row_height(row), 0.75);
        }
        assert!(total <= 10, "ten edits under held publications allocated {total} times");
        println!("ten measured row edits under held publications: {total} allocations");
    }
}

#[derive(Clone, Copy)]
pub(super) struct Outputs {
    view: Signal<ListView>,
    rows: Signal<Rc<[RowLayout]>>,
    stick: Signal<Stick>,
    wheels: Signal<u64>,
    focus: Signal<Option<u64>>,
    pub(super) anchor: Signal<super::Anchor>,
    pub(super) window: Signal<std::ops::Range<u64>>,
    pub(super) at_end: Signal<bool>,
    pub(super) follow: Signal<bool>,
    pub(super) pins: Signal<Vec<u64>>,
    heights: Signal<u64>,
}

impl Outputs {
    pub(super) fn new() -> Self {
        detached(|| Self {
            view: Signal::labeled("list view", ListView::default()),
            rows: Signal::labeled("list rows", Rc::default()),
            stick: Signal::labeled("list stick", Stick::Free),
            wheels: Signal::labeled("list wheels", 0),
            focus: Signal::labeled("list focus", None),
            anchor: Signal::labeled("list anchor", super::Anchor::default()),
            window: Signal::labeled("list window", 0..0),
            at_end: Signal::labeled("list at end", false),
            follow: Signal::labeled("list follow permission", false),
            pins: Signal::labeled("list pins", Vec::new()),
            heights: Signal::labeled("list heights", 0),
        })
    }

    pub(super) fn wake(self) {
        self.view.with(|_| ());
        self.rows.with(|_| ());
        self.stick.with(|_| ());
        self.wheels.with(|_| ());
        self.focus.with(|_| ());
        self.anchor.with(|_| ());
        self.window.with(|_| ());
        self.at_end.with(|_| ());
        self.follow.with(|_| ());
        self.pins.with(|_| ());
        self.heights.with(|_| ());
    }

    pub(super) fn dispose(self) {
        self.view.dispose_quietly();
        self.rows.dispose_quietly();
        self.stick.dispose_quietly();
        self.wheels.dispose_quietly();
        self.focus.dispose_quietly();
        self.anchor.dispose_quietly();
        self.window.dispose_quietly();
        self.at_end.dispose_quietly();
        self.follow.dispose_quietly();
        self.pins.dispose_quietly();
        self.heights.dispose_quietly();
    }

    pub(super) fn publish(self, list: ListState, pass: Publication, wheels: u64) {
        // Signal::set compares structurally before writing. Batching also
        // deduplicates an owner subscribed to more than one output.
        crate::reactive::batch(|| {
            self.view.set(pass.view);
            self.rows.set(pass.rows);
            self.stick.set(pass.stick);
            self.wheels.set(wheels);
            self.focus.set(pass.focus);
            self.anchor.set(pass.anchor);
            self.window.set(pass.window);
            self.at_end.set(pass.at_end);
            self.follow.set(pass.follow);
            self.pins.set(pass.pins);
            if self.heights.get_untracked() != pass.revision {
                self.heights.update(|revision| {
                    super::LISTS.with_borrow(|lists| {
                        lists.write(list.0, |s| {
                            s.height_changes.published = if s.extents.same(&pass.heights) {
                                HeightSnapshot::Current
                            } else {
                                HeightSnapshot::Frozen(pass.heights)
                            };
                        })
                    });
                    *revision = pass.revision;
                });
            }
        });
    }
}

impl ListState {
    pub(super) fn published_heights(&self) -> Option<ExtentTree> {
        let (revision, pending_row) = self.peek(|s| {
            (
                s.outputs.heights,
                matches!(s.height_changes.published, HeightSnapshot::BeforeRow(..)),
            )
        })?;
        revision.get();
        if pending_row {
            super::LISTS.with_borrow(|lists| lists.write(self.0, |s| s.height_changes.published.freeze(&s.extents)));
        }
        self.peek(|s| s.height_changes.published.tree(&s.extents).into_owned())
    }

    /// The last settled viewport, tracked independently of the row window.
    #[must_use]
    pub fn view(&self) -> ListView {
        self.peek(|s| s.outputs.view).map(|v| v.get()).unwrap_or_default()
    }

    /// Rows laid out in data order, including offscreen pins.
    #[must_use]
    pub fn rows(&self) -> Rc<[RowLayout]> {
        self.peek(|s| s.outputs.rows).map(|v| v.get()).unwrap_or_default()
    }

    /// Policy at the last settled layout.
    #[must_use]
    pub fn stick(&self) -> Stick {
        self.peek(|s| s.outputs.stick).map(|v| v.get()).unwrap_or_default()
    }

    /// Reader wheel steps through the last layout, including edge gestures.
    #[must_use]
    pub fn wheels(&self) -> u64 {
        self.peek(|s| s.outputs.wheels).map_or(0, |v| v.get())
    }

    /// The focused data row at the last settled layout.
    #[must_use]
    pub fn focused_row(&self) -> Option<u64> {
        self.peek(|s| s.outputs.focus).and_then(|v| v.get())
    }

    /// Lazily project geometry and any other signals read by the closure.
    /// An equal result leaves this computation's readers asleep.
    #[track_caller]
    pub fn derive<T: PartialEq + 'static>(&self, f: impl Fn(&ListView, &[RowLayout]) -> T + 'static) -> Computed<T> {
        Computed::new(self.projection(f))
    }

    fn projection<T>(self, f: impl Fn(&ListView, &[RowLayout]) -> T) -> impl Fn() -> T {
        move || f(&self.view(), &self.rows())
    }
}
