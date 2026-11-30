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
    parent_is_scroll_container: bool,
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
    let unreachable = contribution.right <= 0.0 || contribution.bottom <= 0.0;
    if parent_is_scroll_container && unreachable {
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
    pub scroll: bool,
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
    pub fn contribution(self, rect: Rect<f32>) -> Rect<f32> {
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

#[derive(Debug, Default)]
pub(super) struct Union {
    pub base: Rect<f32>,
    edges: Option<Box<[BTreeSet<Edge>; 4]>>,
    pub padding: Size<f32>,
    pub positioned: Rect<f32>,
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

    pub fn record(&mut self, index: usize, frame: Frame, rect: Rect<f32>) -> Rect<f32> {
        let base = frame.contribution(Rect::ZERO);
        self.base = self.base.union(base);
        let full = frame.contribution(rect);
        self.edit(index, base, full, true);
        full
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
        r.right += self.padding.width;
        r.bottom += self.padding.height;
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
