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
    /// Follow the tail, resuming when the reader returns to it.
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

/// The persistent root also distinguishes measured rows from equal
/// estimates. A viewport or total-height comparison cannot detect that.
#[derive(Clone, Debug)]
pub(super) struct Heights(pub(super) ExtentTree);

impl PartialEq for Heights {
    fn eq(&self, other: &Self) -> bool {
        self.0.same(&other.0)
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
    heights: Heights,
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
            heights: Heights(s.extents.clone()),
        }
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
    pub(super) heights: Signal<Heights>,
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
            heights: Signal::labeled("list heights", Heights(ExtentTree::new(0, 0))),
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

    pub(super) fn publish(self, pass: Publication, wheels: u64) -> bool {
        let wheeled = self.wheels.get_untracked() != wheels;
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
            self.heights.set(pass.heights);
        });
        wheeled
    }
}

impl ListState {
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
