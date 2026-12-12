//! Retained union of the border boxes and the edges that escape them (ADR-0042).
use std::cmp::Ordering;
use std::collections::BTreeSet;
use taffy::{Contain, Overflow, Point, Rect, Size};

/// Taffy's `compute_scrollable_overflow_contribution`.
fn overflow_contribution(
    location: Point<f32>,
    size: Size<f32>,
    rect: Rect<f32>,
    overflow: Point<Overflow>,
    contain: Contain,
    clip: ScrollClip,
) -> Rect<f32> {
    let is_scroll_container = overflow.x.is_scroll_container() || overflow.y.is_scroll_container();
    let contained = contain.contains_scrollable_overflow();
    let propagates = Point {
        x: !is_scroll_container && !contained && overflow.x == Overflow::Visible,
        y: !is_scroll_container && !contained && overflow.y == Overflow::Visible,
    };
    let end = Size {
        width: if propagates.x {
            size.width.max(rect.right)
        } else {
            size.width
        },
        height: if propagates.y {
            size.height.max(rect.bottom)
        } else {
            size.height
        },
    };
    if end.width <= 0.0 || end.height <= 0.0 {
        return Rect::ZERO;
    }
    let start = Point {
        x: if propagates.x { 0.0_f32.min(rect.left) } else { 0.0 },
        y: if propagates.y { 0.0_f32.min(rect.top) } else { 0.0 },
    };
    let contribution = Rect {
        left: location.x + start.x,
        right: location.x + end.width,
        top: location.y + start.y,
        bottom: location.y + end.height,
    };
    if clip.unreachable(contribution) {
        Rect::ZERO
    } else {
        contribution
    }
}

#[cfg(test)]
crate::engine::engine_local! {
    [Fresh] static KEEP_REMOVED_EXTREME: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    [Fresh] pub(super) static SKIP_CACHE_PATCH: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    pub origin: Point<f32>,
    pub size: Size<f32>,
    pub overflow: Point<Overflow>,
    pub contain: Contain,
    pub scroll: ScrollClip,
    pub child: ChildSpace,
}

/// Origin against which wholly unreachable children are excluded. The
/// rectangle itself stays in the parent's inline-start coordinate system.
#[derive(Clone, Copy, Debug)]
pub(super) enum ScrollClip {
    None,
    Forward,
    Reverse { x: Option<f32>, y: Option<f32> },
}

impl From<bool> for ScrollClip {
    fn from(scroll: bool) -> Self {
        if scroll { Self::Forward } else { Self::None }
    }
}

impl ScrollClip {
    pub fn flex(scroll: bool, reverse: (bool, bool), client: Size<f32>) -> Self {
        if scroll && (reverse.0 || reverse.1) {
            Self::Reverse {
                x: reverse.0.then_some(client.width),
                y: reverse.1.then_some(client.height),
            }
        } else {
            scroll.into()
        }
    }

    fn unreachable(self, r: Rect<f32>) -> bool {
        match self {
            Self::None => false,
            Self::Forward => r.right <= 0.0 || r.bottom <= 0.0,
            Self::Reverse { x, y } => {
                x.map_or(r.right <= 0.0, |end| r.left >= end) || y.map_or(r.bottom <= 0.0, |end| r.top >= end)
            }
        }
    }
}

/// Map a child's padding-box coordinates to its border box in the parent's direction.
#[derive(Clone, Copy, Debug)]
pub(super) struct ChildSpace {
    start: Point<f32>,
    reversed: bool,
}

impl ChildSpace {
    pub fn new(border: Rect<f32>, parent_rtl: bool, child_rtl: bool) -> Self {
        Self {
            start: Point {
                x: if child_rtl { border.right } else { border.left },
                y: border.top,
            },
            reversed: parent_rtl != child_rtl,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Hoisted {
    pub owner: u64,
    pub slot: usize,
    pub frame: Frame,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Delta {
    pub target: Hoisted,
    pub old: Rect<f32>,
    pub new: Rect<f32>,
}

impl Frame {
    pub fn contribution(self, mut rect: Rect<f32>) -> Rect<f32> {
        rect.left += self.child.start.x;
        rect.right += self.child.start.x;
        rect.top += self.child.start.y;
        rect.bottom += self.child.start.y;
        if self.child.reversed {
            (rect.left, rect.right) = (self.size.width - rect.right, self.size.width - rect.left);
        }
        overflow_contribution(self.origin, self.size, rect, self.overflow, self.contain, self.scroll)
    }
}

#[derive(Debug, Copy, Clone)]
struct Edge(f32, usize);
impl PartialEq for Edge {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}
impl Eq for Edge {}
impl PartialOrd for Edge {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Edge {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0).then(self.1.cmp(&other.1))
    }
}

pub(super) fn padding_origin(
    at: Point<f32>,
    width: f32,
    parent_width: f32,
    border: Rect<f32>,
    rtl: bool,
) -> Point<f32> {
    Point {
        x: if rtl {
            parent_width - (at.x + width) - border.right
        } else {
            at.x - border.left
        },
        y: at.y - border.top,
    }
}

pub(super) fn reverse_axes(dir: taffy::FlexDirection, wrap_reverse: bool) -> (bool, bool) {
    if super::axes::is_row(dir) {
        (super::axes::is_reverse(dir), wrap_reverse)
    } else {
        (wrap_reverse, super::axes::is_reverse(dir))
    }
}

/// Blink's BoxFragmentBuilder::AddChild in the parent's inline-start frame.
pub(super) fn inflow_bounds(
    at: Point<f32>,
    size: Size<f32>,
    margin: Rect<f32>,
    end_strut: Option<f32>,
    padding: Rect<f32>,
    rtl: bool,
    reversed: (bool, bool),
) -> Rect<f32> {
    let axis = |at: f32, size: f32, start: f32, end: f32, before: f32, after: f32, reverse: bool| {
        if reverse {
            (at - start.max(-size) - before, at + size + end.max(0.))
        } else {
            (at - start.max(0.), at + (size + end).max(0.) + after)
        }
    };
    let (left, right) = if rtl {
        axis(
            at.x,
            size.width,
            margin.right,
            margin.left,
            padding.right,
            padding.left,
            reversed.0,
        )
    } else {
        axis(
            at.x,
            size.width,
            margin.left,
            margin.right,
            padding.left,
            padding.right,
            reversed.0,
        )
    };
    let (top, bottom) = axis(
        at.y,
        size.height,
        margin.top,
        end_strut.unwrap_or(margin.bottom),
        padding.top,
        padding.bottom,
        reversed.1,
    );
    Rect {
        left,
        right,
        top,
        bottom,
    }
}

#[derive(Debug, Default)]
pub(super) struct Union {
    pub base: Rect<f32>,
    edges: Option<Box<[BTreeSet<Edge>; 4]>>,
    pub positioned: Rect<f32>,
    #[cfg(any(debug_assertions, test))]
    placed_by: Option<&'static std::panic::Location<'static>>,
    #[cfg(any(debug_assertions, test))]
    recorded_inflow: bool,
}

impl Union {
    fn edit(&mut self, index: usize, base: Rect<f32>, rect: Rect<f32>, add: bool) {
        #[cfg(test)]
        if !add && KEEP_REMOVED_EXTREME.get() {
            return;
        }
        for (axis, (edge, escapes)) in [
            (rect.left, rect.left < base.left),
            (rect.top, rect.top < base.top),
            (rect.right, rect.right > base.right),
            (rect.bottom, rect.bottom > base.bottom),
        ]
        .into_iter()
        .enumerate()
        {
            if !escapes {
                continue;
            }
            let key = Edge(edge, index);
            if add {
                if let Some(set) = self.edges.get_or_insert_with(Box::default).get_mut(axis) {
                    set.insert(key);
                }
            } else if let Some(set) = self.edges.as_mut().and_then(|sets| sets.get_mut(axis)) {
                set.remove(&key);
            }
        }
    }

    #[cfg_attr(any(debug_assertions, test), track_caller)]
    pub fn record(&mut self, index: usize, frame: Frame, rect: Rect<f32>, in_flow: bool) -> Rect<f32> {
        #[cfg(any(debug_assertions, test))]
        if in_flow && !matches!(frame.scroll, ScrollClip::None) {
            self.placed_by = Some(std::panic::Location::caller());
        }
        #[cfg(not(any(debug_assertions, test)))]
        let _ = in_flow;
        let base = frame.contribution(Rect::ZERO);
        self.base = self.base.union(base);
        let full = frame.contribution(rect);
        self.edit(index, base, full, true);
        full
    }

    /// A scroll container's in-flow child's padded margin box
    /// ([`inflow_bounds`]), into the base: it holds until the container's
    /// algorithm runs again, as the child's box does. The bounds back, for
    /// the algorithm's own union.
    pub fn record_inflow(&mut self, bounds: Rect<f32>) -> Rect<f32> {
        #[cfg(any(debug_assertions, test))]
        {
            self.recorded_inflow = true;
        }
        self.base = self.base.union(bounds);
        bounds
    }

    pub fn replace(&mut self, index: usize, frame: Frame, old: Rect<f32>, new: Rect<f32>) -> bool {
        let (old, new) = (frame.contribution(old), frame.contribution(new));
        if old == new {
            return false;
        }
        let base = frame.contribution(Rect::ZERO);
        self.edit(index, base, old, false);
        self.edit(index, base, new, true);
        if self
            .edges
            .as_ref()
            .is_some_and(|edges| edges.iter().all(BTreeSet::is_empty))
        {
            self.edges = None;
        }
        true
    }

    /// A positioned border box can move or shrink independently of in-flow
    /// layout. Keep its full contribution removable at each extreme.
    pub fn positioned_edge(&mut self, slot: usize, contribution: Rect<f32>, add: bool) {
        self.edit(slot, Rect::ZERO, contribution, add);
    }

    pub fn apply_hoisted(&mut self, owner: u64, deltas: &mut Vec<Delta>) -> bool {
        let mut changed = false;
        deltas.retain(|d| {
            if d.target.owner != owner {
                return true;
            }
            let old = d.target.frame.contribution(d.old);
            let new = d.target.frame.contribution(d.new);
            if old != new {
                self.positioned_edge(d.target.slot, old, false);
                self.positioned_edge(d.target.slot, new, true);
                changed = true;
            }
            false
        });
        changed
    }

    #[cfg(any(debug_assertions, test))]
    pub fn finish(&self) {
        if let Some(algorithm) = self.missing_inflow() {
            crate::field::fault("missing-inflow-bounds", algorithm.file(), "layout");
            debug_assert!(
                false,
                "{algorithm}: placed an in-flow scroll child without recording in-flow bounds"
            );
        }
    }

    #[cfg(any(debug_assertions, test))]
    fn missing_inflow(&self) -> Option<&'static std::panic::Location<'static>> {
        self.placed_by.filter(|_| !self.recorded_inflow)
    }

    pub fn rect(&self) -> Rect<f32> {
        let mut r = self.base;
        if let Some(sets) = self.edges.as_deref() {
            let [left, top, right, bottom] = sets;
            if let Some(key) = left.first() {
                r.left = r.left.min(key.0);
            }
            if let Some(key) = top.first() {
                r.top = r.top.min(key.0);
            }
            if let Some(key) = right.last() {
                r.right = r.right.max(key.0);
            }
            if let Some(key) = bottom.last() {
                r.bottom = r.bottom.max(key.0);
            }
        }
        r.union(self.positioned)
    }
}

#[cfg(test)]
mod tests {
    use super::{KEEP_REMOVED_EXTREME, SKIP_CACHE_PATCH};
    use crate::layout::engine::{Change, Measure, Measured, Node, Schedule};
    use taffy::prelude::*;

    struct Label(f32);
    impl Measure for Label {
        type Cx = ();
        fn measure(&self, (): &mut (), _: Size<Option<f32>>, _: Size<AvailableSpace>) -> Measured {
            Size {
                width: self.0,
                height: 20.0,
            }
            .into()
        }
    }
    type N = Node<taffy::Style<String>, Label>;

    #[test]
    fn scroll_inflow_contract_names_the_algorithm_that_omits_its_bounds() {
        let mut union = super::Union::default();
        let frame = super::Frame {
            origin: taffy::Point::ZERO,
            size: Size::ZERO,
            contain: taffy::Contain::NONE,
            overflow: taffy::Point {
                x: taffy::Overflow::Visible,
                y: taffy::Overflow::Visible,
            },
            scroll: super::ScrollClip::Forward,
            child: super::ChildSpace::new(Rect::ZERO, false, false),
        };
        union.record(0, frame, Rect::ZERO, false);
        assert!(union.missing_inflow().is_none(), "positioned child");
        union.record(0, frame, Rect::ZERO, true);
        assert_eq!(union.missing_inflow().map(std::panic::Location::file), Some(file!()));
        union.record_inflow(Rect::ZERO);
        assert!(union.missing_inflow().is_none(), "empty in-flow bounds are valid");
    }

    #[test]
    fn typed_scroll_row_pads_its_in_flow_end_in_either_direction() {
        for direction in [taffy::Direction::Ltr, taffy::Direction::Rtl] {
            let mut root = N::row(
                Style {
                    direction,
                    padding: Rect {
                        left: length(20.),
                        right: length(10.),
                        ..Rect::zero()
                    },
                    overflow: taffy::Point {
                        x: taffy::Overflow::Scroll,
                        y: taffy::Overflow::Hidden,
                    },
                    size: Size {
                        width: length(200.),
                        height: length(40.),
                    },
                    ..Style::default()
                },
                |row| {
                    row.fixed(
                        230.,
                        N::new(
                            Style {
                                direction,
                                ..Style::default()
                            },
                            Some(Label(20.)),
                        ),
                    );
                },
            );
            root.recount();
            root.compute_root(Size::MAX_CONTENT, &mut (), Schedule::default());
            assert_eq!(root.layout().scrollable_overflow_rect.right, 260., "{direction:?}");
        }
    }
    fn column(width: f32) -> N {
        let mut n = N::column(Style::default(), |slots| {
            for w in [width, 180.0] {
                slots.fixed(
                    20.0,
                    N::row(Style::default(), |row| {
                        row.hug(N::new(Style::default(), Some(Label(w))));
                    }),
                );
            }
        });
        n.style.size.width = length(100.0);
        n.recount();
        n
    }

    // The root's final lookup reads the cache after the delta has been applied.
    // Either broken variant resurrects the old right edge there.
    fn shrink() -> (f32, f32) {
        let space = Size {
            width: AvailableSpace::Definite(100.0),
            height: AvailableSpace::MaxContent,
        };
        let schedule = Schedule {
            parallel: false,
            reverse: false,
        };
        let mut live = column(250.0);
        live.compute_root(space, &mut (), schedule);
        let row = &mut live.children[0];
        row.children[0].leaf = Some(Label(40.0));
        let change = row.children[0].settle(false, true, Change::None);
        let change = row.settle(false, false, change);
        live.settle(false, false, change);
        live.compute_root(space, &mut (), schedule);
        let mut cold = column(40.0);
        cold.compute_root(space, &mut (), schedule);
        (
            live.layout().scrollable_overflow_rect.right,
            cold.layout().scrollable_overflow_rect.right,
        )
    }
    #[test]
    fn cold_catches_a_retained_extremum_and_a_stale_final_answer() {
        assert_eq!(shrink(), (180.0, 180.0));
        for fault in [&KEEP_REMOVED_EXTREME, &SKIP_CACHE_PATCH] {
            fault.set(true);
            let result = shrink();
            fault.set(false);
            assert_eq!(result, (250.0, 180.0));
        }
    }

    #[test]
    fn viewport_owned_overflow_updates_its_own_index() {
        let space = Size {
            width: AvailableSpace::Definite(100.0),
            height: AvailableSpace::MaxContent,
        };
        for position in [Position::Absolute, Position::Fixed] {
            let mut root = N::new(
                Style {
                    position: Position::Static,
                    ..Style::default()
                },
                None,
            );
            let mut col = column(250.0);
            col.style.position = position;
            root.children.push(col);
            root.recount();
            root.compute_root(space, &mut (), Schedule::default());
            let right = |n: &N| n.initial_block.as_ref().map(|icb| icb.union.rect().right);
            assert_eq!(right(&root), Some(250.0));
            let col = &mut root.children[0];
            let row = &mut col.children[0];
            row.children[0].leaf = Some(Label(40.0));
            let change = row.children[0].settle(false, true, Change::None);
            let change = row.settle(false, false, change);
            let change = col.settle(false, false, change);
            root.settle(false, false, change);
            let stats = root.compute_root(space, &mut (), Schedule::default());
            assert_eq!(right(&root), Some(180.0));
            assert_eq!(stats.placements, 1);
            assert_eq!(stats.overflow_walk, 2);
        }
    }
}
