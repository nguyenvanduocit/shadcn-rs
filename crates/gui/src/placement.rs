//! Where a layer goes ([`Positioning`]): beside its anchor, on the side
//! with room and kept on screen (floating-ui's `flip`, `shift` and `size`,
//! which reka's popper content uses), over its anchor with one of its parts
//! on the anchor's (reka's item-aligned select), at a point, or over the
//! window; and how it went ([`Placement`]), which a look reads.

use crate::element::{Positioning, Side, SideAlign};
use crate::geometry::Bounds;

/// How layout placed an anchored layer (floating-ui's result, as reka's
/// popper content exposes it: `data-side`, `data-align`,
/// `--reka-popper-available-width/height`, the anchor's rectangle and
/// `--reka-popper-transform-origin`). A look reads it through
/// [`crate::Deferred::placement`]; `gui` moves and scales a layer by it
/// itself ([`crate::style::Origin::Anchor`], `Slide::FromAnchor`).
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Placement {
    /// The side of the anchor it opened on, after flipping.
    pub side: Side,
    /// How it lines up with the anchor along that side.
    pub align: SideAlign,
    /// The room it may take, width and height: on its side, to the
    /// window's edge less the margin kept there; across, the window less
    /// both margins.
    pub available: (f32, f32),
    /// The anchor's border box in the window (a point, for a layer at one).
    pub anchor: Bounds,
    /// The point of the layer facing the anchor, from its top-left corner:
    /// the middle of the edge nearest the anchor for a centred layer, the
    /// edge's start or end for one aligned there.
    pub origin: (f32, f32),
    /// The layer's own box in the window, where it went after flipping and
    /// being kept on screen: what an arrow is placed on (floating-ui's
    /// `rects.floating` and its coordinates).
    pub bounds: Bounds,
}

#[cfg(any(test, feature = "testing"))]
impl Placement {
    /// Construct the measured placement supplied to a test layer.
    #[must_use]
    pub const fn for_test(
        side: Side,
        align: SideAlign,
        available: (f32, f32),
        anchor: Bounds,
        origin: (f32, f32),
        bounds: Bounds,
    ) -> Self {
        Self {
            side,
            align,
            available,
            anchor,
            origin,
            bounds,
        }
    }
}

/// Space kept between a placed layer and the window edge.
pub(crate) const EDGE_MARGIN: f32 = 8.0;
/// reka's `CONTENT_MARGIN`: the space an item-aligned layer keeps to the window edge.
pub(crate) const OVER_MARGIN: f32 = 10.0;

const fn opposite(side: Side) -> Side {
    match side {
        Side::Top => Side::Bottom,
        Side::Bottom => Side::Top,
        Side::Left => Side::Right,
        Side::Right => Side::Left,
    }
}

/// The room on `side` of `anchor`, `offset` away from it, to the window's
/// edge less its margin.
fn room(side: Side, offset: f32, anchor: Bounds, viewport: Bounds) -> f32 {
    let room = match side {
        Side::Bottom => viewport.bottom() - EDGE_MARGIN - anchor.bottom() - offset,
        Side::Top => anchor.y - offset - viewport.y - EDGE_MARGIN,
        Side::Right => viewport.right() - EDGE_MARGIN - anchor.right() - offset,
        Side::Left => anchor.x - offset - viewport.x - EDGE_MARGIN,
    };
    room.max(0.0)
}

/// The side a layer of `size` opens on: `side` when it fits there, else the
/// opposite one when that fits, else the one with more room (floating-ui's
/// `flip` with its `bestFit` fallback).
fn flip(side: Side, offset: f32, anchor: Bounds, size: (f32, f32), viewport: Bounds) -> Side {
    let len = |s: Side| match s {
        Side::Top | Side::Bottom => size.1,
        Side::Left | Side::Right => size.0,
    };
    let other = opposite(side);
    let (here, there) = (
        room(side, offset, anchor, viewport),
        room(other, offset, anchor, viewport),
    );
    if len(side) <= here || (len(other) > there && here >= there) {
        side
    } else {
        other
    }
}

/// Whether a layer `height` tall opened at `y` ([`Positioning::OpenAt`]) goes
/// up from it: it does not fit below, and does above.
fn opens_up(y: f32, height: f32, viewport: Bounds) -> bool {
    y + height > viewport.bottom() - EDGE_MARGIN && y - height >= viewport.y + EDGE_MARGIN
}

/// How tall a layer of `size` placed by `placement` may be, when it is less
/// than it would take: the room on the side it opens on, for one that fits
/// its height to it (floating-ui's `size`).
pub(crate) fn fitted_height(
    placement: Positioning,
    anchor: Option<Bounds>,
    size: (f32, f32),
    viewport: Bounds,
) -> Option<f32> {
    let Positioning::Anchored {
        side,
        offset,
        fit_height: true,
        ..
    } = placement
    else {
        return None;
    };
    let anchor = anchor?;
    let side = flip(side, offset, anchor, size, viewport);
    let room = match side {
        Side::Top | Side::Bottom => room(side, offset, anchor, viewport),
        Side::Left | Side::Right => return None,
    };
    (size.1 > room).then_some(room)
}

/// Where a layer of `size` placed by `placement` goes (not [`Positioning::Over`],
/// which [`over`] places).
pub(crate) fn position(
    placement: Positioning,
    anchor: Option<Bounds>,
    size: (f32, f32),
    viewport: Bounds,
) -> (f32, f32) {
    let (w, h) = size;
    let clamp = |v: f32, len: f32, min: f32, max: f32| v.min(max - len - EDGE_MARGIN).max(min + EDGE_MARGIN);
    let inside = |x: f32, y: f32| {
        (
            clamp(x, w, viewport.x, viewport.right()),
            clamp(y, h, viewport.y, viewport.bottom()),
        )
    };
    match placement {
        Positioning::InFlow | Positioning::Fill | Positioning::Over { .. } => (0.0, 0.0),
        Positioning::At { x, y } => inside(x, y),
        Positioning::OpenAt { x, y } => inside(x, if opens_up(y, h, viewport) { y - h } else { y }),
        Positioning::Anchored {
            side, align, offset, ..
        } => {
            let a = anchor.unwrap_or_default();
            let cross = |start: f32, len: f32, own: f32| match align {
                SideAlign::Start => start,
                SideAlign::Center => start + (len - own) / 2.0,
                SideAlign::End => start + len - own,
            };
            let (x, y) = match flip(side, offset, a, size, viewport) {
                Side::Bottom => (cross(a.x, a.width, w), a.bottom() + offset),
                Side::Top => (cross(a.x, a.width, w), a.y - offset - h),
                Side::Right => (a.right() + offset, cross(a.y, a.height, h)),
                Side::Left => (a.x - offset - w, cross(a.y, a.height, h)),
            };
            inside(x, y)
        }
    }
}

/// Where a layer placed by `placement` may go in a window: all of it for one
/// that fills it or stays in flow, and for one beside an anchor, over one or at
/// a point what the system draws nothing over (`safe`: a phone's status bar,
/// notch and home indicator), as UIKit keeps its popovers and menus.
pub(crate) fn room_for(placement: Positioning, window: Bounds, safe: crate::Edges<f32>) -> Bounds {
    match placement {
        Positioning::InFlow | Positioning::Fill => window,
        Positioning::At { .. }
        | Positioning::OpenAt { .. }
        | Positioning::Anchored { .. }
        | Positioning::Over { .. } => window.inset(safe.top, safe.right, safe.bottom, safe.left),
    }
}

/// How a layer of `size` placed by `placement` went: an anchored layer's
/// side after flipping and its alignment, and a layer at a point opens to
/// its right, as reka's context menu does (lined up at its end when it opens
/// up); `None` for the rest.
pub(crate) fn placed(
    placement: Positioning,
    anchor: Option<Bounds>,
    size: (f32, f32),
    viewport: Bounds,
) -> Option<Placement> {
    let (side, align, offset, anchor) = match placement {
        Positioning::Anchored {
            side, align, offset, ..
        } => {
            let a = anchor?;
            (flip(side, offset, a, size, viewport), align, offset, a)
        }
        Positioning::At { x, y } | Positioning::OpenAt { x, y } => (
            Side::Right,
            if matches!(placement, Positioning::OpenAt { .. }) && opens_up(y, size.1, viewport) {
                SideAlign::End
            } else {
                SideAlign::Start
            },
            0.0,
            Bounds {
                x,
                y,
                width: 0.0,
                height: 0.0,
            },
        ),
        Positioning::InFlow | Positioning::Fill | Positioning::Over { .. } => return None,
    };
    let across_x = (viewport.width - 2.0 * EDGE_MARGIN).max(0.0);
    let across_y = (viewport.height - 2.0 * EDGE_MARGIN).max(0.0);
    let here = room(side, offset, anchor, viewport);
    let available = match side {
        Side::Top | Side::Bottom => (across_x, here),
        Side::Left | Side::Right => (here, across_y),
    };
    let (x, y) = position(placement, Some(anchor), size, viewport);
    let mut placed = Placement {
        side,
        align,
        available,
        anchor,
        origin: (0.0, 0.0),
        bounds: Bounds {
            x,
            y,
            width: size.0,
            height: size.1,
        },
    };
    placed.origin = placed.facing(size.0, size.1);
    Some(placed)
}

impl Placement {
    /// The point of a box of `width` × `height` in this layer that faces
    /// the anchor, from its top-left corner: [`Placement::origin`] for the
    /// layer itself, and the anchor origin ([`crate::style::Origin::Anchor`])
    /// of any node in it.
    #[must_use]
    pub fn facing(&self, width: f32, height: f32) -> (f32, f32) {
        let along = match self.align {
            SideAlign::Start => 0.0,
            SideAlign::Center => 0.5,
            SideAlign::End => 1.0,
        };
        match self.side {
            Side::Bottom => (width * along, 0.0),
            Side::Top => (width * along, height),
            Side::Right => (0.0, height * along),
            Side::Left => (width, height * along),
        }
    }
}

/// Where a [`Positioning::Over`] layer goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Over {
    pub origin: (f32, f32),
    /// The layer reaches at least to the anchor's right edge.
    pub min_width: f32,
    /// The height it is cut to, when the window cannot hold all of it.
    pub height: Option<f32>,
    /// How far its content scrolls so the part stays over the anchor when
    /// the room above runs out.
    pub scroll: f32,
    /// The part's centre from the placed layer's top edge.
    pub part_y: f32,
}

impl Over {
    /// Clamp the final target inside the scroll viewport. A scroll overlay
    /// at a content edge has no occlusion when the viewport reaches that
    /// edge. The room used to choose the layer box was measured without
    /// either overlay. Prefer the top inset when both cannot be honoured.
    pub(crate) fn overlay_target(self, viewport: Bounds, part_height: f32, insets: (f32, f32)) -> f32 {
        let half = part_height.min(viewport.height) / 2.0;
        let far_edge = viewport.height - half;
        let (top, bottom) = insets;
        let first = (top + half).min(far_edge);
        let last = (far_edge - bottom).max(first);
        (self.part_y - viewport.y).clamp(first, last)
    }
}

/// Place a layer of `size` over `anchor` so `part` (its box from the
/// layer's top-left corner) lies on `anchor_part`, as reka's
/// `SelectItemAlignedPosition` does.
#[expect(
    clippy::too_many_arguments,
    reason = "two anchor boxes, one part and the placement constraints"
)]
pub(crate) fn over(
    anchor: Bounds,
    anchor_part: Bounds,
    part: Bounds,
    size: (f32, f32),
    viewport: Bounds,
    direction: crate::Direction,
    min_height: f32,
    room: Option<crate::scroll::Room>,
) -> Over {
    // Left to right the left edges line up and the layer reaches the
    // anchor's right edge; right to left, mirrored (`SelectItemAlignedPosition.vue:68-95`).
    let (left, min_width) = if direction == crate::Direction::Rtl {
        let right = anchor_part.right() + (size.0 - part.right());
        let min_width = right - anchor.x;
        (right - size.0.max(min_width), min_width)
    } else {
        let left = anchor_part.x - part.x;
        (left, anchor.right() - left)
    };
    let width = size.0.max(min_width);
    let x = left
        .min(viewport.right() - OVER_MARGIN - width)
        .max(viewport.x + OVER_MARGIN);
    let half = f64::from(part.height) / 2.0;
    let middle = f64::from(anchor.y + anchor.height / 2.0);
    let limit = f64::from(viewport.bottom() - OVER_MARGIN);
    let margin = f64::from(viewport.y + OVER_MARGIN);
    let (above, full) = room.map_or_else(
        || (f64::from(part.y) + half, f64::from(size.1)),
        |r| {
            use crate::scroll::Reach;
            let above = if r.up == Reach::Enough {
                (middle - margin).max(half)
            } else {
                r.above
            };
            let below = if r.down == Reach::Enough {
                r.below.min((limit - margin).max(0.0))
            } else {
                r.below
            };
            (above, above + below)
        },
    );
    let top = middle - above;
    let overflow = top < margin || room.is_some_and(|r| r.up == crate::scroll::Reach::Enough);
    let mut y = top.max(margin);
    let part_y = if overflow {
        if room.is_some() {
            // When the trigger is too close to an edge, keep the part whole.
            (middle - y).min(limit - y - half).max(half)
        } else {
            middle - y
        }
    } else {
        above
    };
    if !overflow {
        // Pinned to the bottom edge (`:144-164`): the least height and the
        // part shown whole are made up above.
        let short = (f64::from(min_height).min(full) - (limit - y)).max(y + above + half - limit);
        if short > 0.0 {
            y = (y - short).max(margin);
        }
    }
    let scroll = (above - part_y).max(0.0);
    let height = (full - scroll).min(limit - y);
    Over {
        origin: (x, crate::convert::f64_to_f32(y)),
        min_width,
        height: (room.is_some() || height < f64::from(size.1)).then(|| crate::convert::f64_to_f32(height.max(0.0))),
        scroll: if room.is_some() {
            0.0
        } else {
            crate::convert::f64_to_f32(scroll)
        },
        part_y: crate::convert::f64_to_f32(part_y),
    }
}

#[cfg(test)]
#[test]
fn a_layer_beside_an_anchor_or_at_a_point_keeps_out_of_the_status_bar() {
    let window = Bounds {
        width: 390.0,
        height: 800.0,
        ..Bounds::default()
    };
    let safe = crate::Edges {
        top: 59.0,
        bottom: 34.0,
        ..crate::Edges::default()
    };
    let above = Positioning::Anchored {
        side: Side::Top,
        align: SideAlign::Center,
        offset: 8.0,
        match_width: false,
        fit_height: false,
    };
    let at = |placement, y| {
        let anchor = Bounds {
            x: 100.0,
            y,
            width: 60.0,
            height: 20.0,
        };
        position(
            placement,
            Some(anchor),
            (200.0, 40.0),
            room_for(placement, window, safe),
        )
        .1
    };
    // Room for 40 and both gaps ends at 59 + 8 + 40 + 8 = 115.
    assert_eq!((at(above, 115.0), at(above, 114.0)), (67.0, 142.0));
    let point = |y| Positioning::At { x: 10.0, y };
    assert_eq!((at(point(0.0), 0.0), at(point(790.0), 0.0)), (67.0, 718.0));
    let opened = Positioning::OpenAt { x: 10.0, y: 730.0 };
    assert_eq!(at(opened, 0.0), 690.0, "up from the home indicator");
    assert_eq!(room_for(Positioning::Fill, window, safe), window);
}

#[cfg(test)]
#[test]
fn list_anchor_over_geometry_uses_logical_room_at_both_ends() {
    let trigger = Bounds {
        x: 60.0,
        y: 126.0,
        width: 100.0,
        height: 24.0,
    };
    let part = Bounds {
        x: 4.0,
        y: 64.0,
        width: 80.0,
        height: 16.0,
    };
    let viewport = Bounds {
        width: 300.0,
        height: 300.0,
        ..Bounds::default()
    };
    let place = |above, below| {
        over(
            trigger,
            trigger,
            part,
            (140.0, 284.0),
            viewport,
            crate::Direction::Ltr,
            48.0,
            Some(crate::scroll::Room {
                above,
                below,
                up: if above >= 128.0 {
                    crate::scroll::Reach::Enough
                } else {
                    crate::scroll::Reach::End
                },
                down: if below >= 280.0 {
                    crate::scroll::Reach::Enough
                } else {
                    crate::scroll::Reach::End
                },
            }),
        )
    };
    let first = place(18.0, 20_000_000.0);
    assert_eq!(
        (first.origin.1, first.part_y, first.scroll, first.height),
        (120.0, 18.0, 0.0, Some(170.0))
    );
    let last = place(20_000_000.0, 18.0);
    assert_eq!((last.origin.1, last.part_y, last.height), (10.0, 128.0, Some(146.0)));
    let middle = place(10_000_000.0, 10_000_000.0);
    assert_eq!(
        (middle.origin.1, middle.part_y, middle.height),
        (10.0, 128.0, Some(280.0))
    );
}

#[cfg(test)]
#[test]
fn list_anchor_enough_room_has_saturated_output() {
    let viewport = Bounds {
        width: 300.0,
        height: 300.0,
        ..Bounds::default()
    };
    let trigger = Bounds {
        x: 60.0,
        y: 126.0,
        width: 100.0,
        height: 24.0,
    };
    let part = Bounds {
        x: 4.0,
        y: 64.0,
        width: 80.0,
        height: 16.0,
    };
    let place = |above, below| {
        over(
            trigger,
            trigger,
            part,
            (140.0, 284.0),
            viewport,
            crate::Direction::Ltr,
            48.0,
            Some(crate::scroll::Room {
                above,
                below,
                up: crate::scroll::Reach::Enough,
                down: crate::scroll::Reach::Enough,
            }),
        )
    };
    let saturated = place(128.0, 280.0);
    let mut rng = crate::testing::Rng::new(681);
    for _ in 0..16 {
        let x = crate::convert::u64_to_f64(rng.below(1_000_000_001));
        assert_eq!(place(128.0 + x, 280.0), saturated);
        assert_eq!(place(128.0, 280.0 + x), saturated);
    }
}

#[cfg(test)]
#[test]
fn list_anchor_enough_room_stays_saturated_after_minimum_height_shift() {
    let viewport = Bounds {
        width: 300.0,
        height: 300.0,
        ..Bounds::default()
    };
    let trigger = Bounds {
        x: 60.0,
        y: 258.0,
        width: 100.0,
        height: 24.0,
    };
    let part = Bounds {
        x: 4.0,
        y: 10.0,
        width: 80.0,
        height: 16.0,
    };
    let place = |below| {
        over(
            trigger,
            trigger,
            part,
            (140.0, 280.0),
            viewport,
            crate::Direction::Ltr,
            48.0,
            Some(crate::scroll::Room {
                above: 18.0,
                below,
                up: crate::scroll::Reach::End,
                down: if below >= 280.0 {
                    crate::scroll::Reach::Enough
                } else {
                    crate::scroll::Reach::End
                },
            }),
        )
    };
    let saturated = place(280.0);
    let mut rng = crate::testing::Rng::new(681);
    for _ in 0..16 {
        let x = crate::convert::u64_to_f64(rng.below(1_000_000_001));
        assert_eq!(place(280.0 + x), saturated);
    }
    assert_eq!(saturated.origin.1 + saturated.part_y, 260.0);
    assert_eq!(saturated.height, Some(48.0));
    assert_eq!(place(20.0).height, Some(38.0));
}
