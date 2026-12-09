//! Scroll-relative geometry shared by layout publication and composition.

use crate::geometry::{Bounds, device_rounded};
use crate::layout::Slot;
use crate::style::Sticky;

// ADR-0045 keeps the constraint off the transform property's hot entry.
const _: () = assert!(std::mem::size_of::<crate::scene::TransformNode>() == 44);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Constraint {
    pub(crate) bounds: Bounds,
    pub(crate) cage: Bounds,
    pub(crate) port: Bounds,
    pub(crate) insets: Sticky,
}

impl Constraint {
    /// Fit opposing insets by yielding the logical end edge.
    pub(crate) fn resolve_insets(mut self, rtl: bool) -> Self {
        fn fit(start: Option<f32>, end: &mut Option<f32>, room: f32) {
            if let (Some(a), Some(b)) = (start, end)
                && a.is_finite()
                && b.is_finite()
            {
                *b = b.min(room - a);
            }
        }
        let width = self.port.width - self.bounds.width;
        if rtl {
            fit(self.insets.right, &mut self.insets.left, width);
        } else {
            fit(self.insets.left, &mut self.insets.right, width);
        }
        fit(
            self.insets.top,
            &mut self.insets.bottom,
            self.port.height - self.bounds.height,
        );
        self
    }

    /// `applied` is the signed translation of the shown scroll content.
    /// `above` is the displacement of sticky ancestors in this scroll space.
    pub(crate) fn displacement(self, applied: (f32, f32), above: (f32, f32), scale: f32) -> (f32, f32) {
        let port = self.port.translated(-applied.0, -applied.1);
        let bounds = self.bounds.translated(above.0, above.1);
        let cage = self.cage.translated(above.0, above.1);
        let start = |port: f32, bounds: f32, room: f32, inset: Option<f32>| {
            inset
                .filter(|v| v.is_finite())
                .map_or(0.0, |inset| (port + inset - bounds).max(0.0).min(room.max(0.0)))
        };
        let end = |port: f32, bounds: f32, room: f32, inset: Option<f32>| {
            inset
                .filter(|v| v.is_finite())
                .map_or(0.0, |inset| (port - inset - bounds).min(0.0).max(room.min(0.0)))
        };
        let x = start(port.x, bounds.x, cage.right() - bounds.right(), self.insets.left)
            + end(port.right(), bounds.right(), cage.x - bounds.x, self.insets.right);
        let y = start(port.y, bounds.y, cage.bottom() - bounds.bottom(), self.insets.top)
            + end(port.bottom(), bounds.bottom(), cage.y - bounds.y, self.insets.bottom);
        if scale.is_finite() {
            device_rounded((x, y), scale)
        } else {
            (x, y)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Entry {
    pub(crate) transform: u32,
    pub(crate) ancestor: Option<Slot>,
    pub(crate) constraint: Constraint,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Group {
    pub(crate) content: u32,
    /// Parent before child, so nested sticky boxes share the ancestor's shift.
    pub(crate) slots: Vec<Slot>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Table {
    pub(crate) entries: foldhash::HashMap<Slot, Entry>,
    pub(crate) groups: foldhash::HashMap<Slot, Group>,
    pub(crate) by_content: foldhash::HashMap<u32, Slot>,
    #[cfg(debug_assertions)]
    pub(crate) reference: foldhash::HashMap<Slot, (Option<Slot>, Constraint)>,
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Shift {
    pub(super) own: (f32, f32),
    total: (f32, f32),
}

impl Table {
    pub(super) fn group_eq(&self, other: &Self, scroller: Slot) -> bool {
        let group = self.groups.get(&scroller);
        group == other.groups.get(&scroller)
            && group.is_none_or(|group| {
                group
                    .slots
                    .iter()
                    .all(|slot| self.entries.get(slot) == other.entries.get(slot))
            })
    }

    pub(super) fn evaluate(
        &self,
        scroller: Slot,
        applied: (f32, f32),
        scale: f32,
        shifts: &mut foldhash::HashMap<Slot, Shift>,
        mut evaluated: impl FnMut(Entry, Option<Shift>, Shift),
    ) {
        let Some(group) = self.groups.get(&scroller) else {
            return;
        };
        for slot in &group.slots {
            let Some(entry) = self.entries.get(slot).copied() else {
                continue;
            };
            let above = entry
                .ancestor
                .and_then(|slot| shifts.get(&slot))
                .map_or((0.0, 0.0), |s| s.total);
            let own = entry.constraint.displacement(applied, above, scale);
            let shift = Shift {
                own,
                total: (above.0 + own.0, above.1 + own.1),
            };
            let old = shifts.get(slot).copied();
            if old != Some(shift) {
                shifts.insert(*slot, shift);
            }
            evaluated(entry, old, shift);
        }
    }

    /// Cold oracle. Walk independently constructed constraints up the ancestor chain.
    #[cfg(debug_assertions)]
    pub(super) fn reference(&self, slot: Slot, applied: (f32, f32), scale: f32) -> Option<(f32, f32)> {
        let &(mut ancestor, entry) = self.reference.get(&slot)?;
        let mut chain = vec![entry];
        while let Some(&(next, parent)) = ancestor.and_then(|s| self.reference.get(&s)) {
            chain.push(parent);
            ancestor = next;
        }
        let mut above = (0.0, 0.0);
        let mut last = (0.0, 0.0);
        for c in chain.into_iter().rev() {
            last = c.reference_displacement(applied, above, scale);
            above.0 += last.0;
            above.1 += last.1;
        }
        Some(last)
    }
}

#[cfg(debug_assertions)]
impl Constraint {
    pub(crate) fn reference_displacement(self, applied: (f32, f32), above: (f32, f32), scale: f32) -> (f32, f32) {
        let c = self;
        let laid = c.bounds.translated(above.0, above.1);
        let limit = c.cage.translated(above.0, above.1);
        let view = c.port.translated(-applied.0, -applied.1);
        let first = |edge: f32, target: f32, max: f32, inset: Option<f32>| match inset {
            Some(v) if v.is_finite() && target + v > edge && max > 0.0 => (target + v - edge).min(max),
            _ => 0.0,
        };
        let last_edge = |edge: f32, target: f32, min: f32, inset: Option<f32>| match inset {
            Some(v) if v.is_finite() && target - v < edge && min < 0.0 => (target - v - edge).max(min),
            _ => 0.0,
        };
        let round = |v: f32| {
            if scale.is_finite() && scale > 0.0 {
                (v * scale).round() / scale
            } else {
                v
            }
        };
        (
            round(
                first(laid.x, view.x, limit.right() - laid.right(), c.insets.left)
                    + last_edge(laid.right(), view.right(), limit.x - laid.x, c.insets.right),
            ),
            round(
                first(laid.y, view.y, limit.bottom() - laid.bottom(), c.insets.top)
                    + last_edge(laid.bottom(), view.bottom(), limit.y - laid.y, c.insets.bottom),
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PORT: Bounds = Bounds {
        x: 0.0,
        y: 0.0,
        width: 100.0,
        height: 100.0,
    };
    const CAGE: Bounds = Bounds {
        x: 0.0,
        y: 0.0,
        width: 200.0,
        height: 200.0,
    };

    #[test]
    fn sticky_four_edges_release_at_the_containing_block() {
        let near = Bounds {
            x: 20.0,
            y: 20.0,
            width: 10.0,
            height: 10.0,
        };
        let far = near.translated(150.0, 150.0);
        for (bounds, insets, applied, expected) in [
            (near, Sticky::top(5.0), (0.0, -120.0), (0.0, 105.0)),
            (near, Sticky::top(5.0), (0.0, -250.0), (0.0, 170.0)),
            (near, Sticky::default().left(5.0), (-120.0, 0.0), (105.0, 0.0)),
            (near, Sticky::default().left(5.0), (-250.0, 0.0), (170.0, 0.0)),
            (far, Sticky::default().bottom(5.0), (0.0, -40.0), (0.0, -45.0)),
            (far, Sticky::default().bottom(200.0), (0.0, 0.0), (0.0, -170.0)),
            (far, Sticky::default().right(5.0), (-40.0, 0.0), (-45.0, 0.0)),
            (far, Sticky::default().right(200.0), (0.0, 0.0), (-170.0, 0.0)),
        ] {
            let constraint = Constraint {
                bounds,
                cage: CAGE,
                port: PORT,
                insets,
            };
            assert_eq!(constraint.displacement(applied, (0.0, 0.0), 1.0), expected);
        }
    }

    #[test]
    fn sticky_nested_ancestor_shifts_box_and_cage() {
        let constraint = Constraint {
            bounds: Bounds {
                x: 0.0,
                y: 30.0,
                width: 10.0,
                height: 10.0,
            },
            cage: Bounds {
                x: 0.0,
                y: 20.0,
                width: 40.0,
                height: 30.0,
            },
            port: PORT,
            insets: Sticky::top(0.0),
        };
        assert_eq!(constraint.displacement((0.0, -90.0), (0.0, 55.0), 1.0), (0.0, 5.0));
        assert_eq!(constraint.displacement((0.0, -105.0), (0.0, 55.0), 1.0), (0.0, 10.0));
    }

    #[test]
    fn sticky_constraint_rtl_preserves_the_right_inset() {
        let constraint = Constraint {
            bounds: Bounds {
                x: 20.0,
                y: 0.0,
                width: 150.0,
                height: 10.0,
            },
            cage: CAGE,
            port: PORT,
            insets: Sticky::default().left(10.0).right(10.0),
        };
        let ltr = constraint.resolve_insets(false);
        assert_eq!((ltr.insets.left, ltr.insets.right), (Some(10.0), Some(-60.0)));
        let rtl = constraint.resolve_insets(true);
        assert_eq!((rtl.insets.left, rtl.insets.right), (Some(-60.0), Some(10.0)));
    }
}
