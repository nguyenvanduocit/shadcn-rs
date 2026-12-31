//! Where in a row the reader is: a virtual list's row can be many screens
//! tall, and a new width or an edit inside it moves what is read without
//! moving the row's top.
//!
//! As a list is placed, the boxes at its viewport's top are noted from the
//! row down to the deepest one ([`note`]). The next placement finds them
//! again and says where that place is now ([`Reading::now`]), before the
//! offset is clamped to the new range. Chromium's scroll anchoring descends
//! to the deepest node in the same way (`scroll_anchor.cc`); a paragraph
//! that wraps anew is one box to both, so here the share of it above the
//! viewport's top is kept too.

use smallvec::SmallVec;

use super::{LayoutTree, Node};
use crate::compositor::motion::{self, Exact};
use crate::geometry::NodeId;
use crate::style::Overflow;

/// A box at the viewport's top.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Part {
    id: NodeId,
    /// Its top from the top of the one before it (the first: from the container's).
    top: f32,
    /// How much of it lies above the viewport's top; negative when it starts below.
    above: f32,
    width: f32,
    height: f32,
    /// It holds no other box: text, an image.
    leaf: bool,
}

/// The boxes at a list's viewport's top, outermost first, as it was placed at `at`.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Reading {
    at: Exact,
    width: f32,
    parts: SmallVec<[Part; 12]>,
}

impl Part {
    /// How much of it lies above the viewport's top once it is `new`;
    /// `deepest`: the reader's place is known no closer than in it.
    fn above_in(&self, new: &Node, deepest: bool) -> f32 {
        let size = new.layout().size;
        if self.above <= 0.0 {
            self.above
        } else if !deepest {
            // The box read in it is gone.
            self.above.min(size.height)
        } else if self.leaf && size.width != self.width && self.height > 0.0 {
            self.above * size.height / self.height
        } else if self.leaf {
            self.above.min(size.height)
        } else {
            // Past its last box: in its end padding.
            (size.height - (self.height - self.above)).max(0.0)
        }
    }
}

impl Reading {
    /// The offset that shows what was read where it was, when the list
    /// `node` was `width` wide and something in the row read moved it;
    /// `want` is where the list is to be placed. `None`: it stays, or
    /// something else has put the list elsewhere.
    pub(super) fn now(&self, tree: &LayoutTree, node: &Node, width: f32, want: Exact) -> Option<Exact> {
        if want != self.at {
            return None;
        }
        let mut within = node;
        let (mut old_top, mut new_top) = (0.0, 0.0);
        // The row's own top, and the place last found.
        let mut row = None;
        let mut found = None;
        for (i, part) in self.parts.iter().enumerate() {
            let Some(child) = within
                .children
                .iter()
                .find(|c| tree.extra(c.user).is_some_and(|e| e.id == part.id))
            else {
                break;
            };
            old_top += part.top;
            new_top += child.layout().location.y;
            row.get_or_insert((old_top, new_top));
            let deepest = i.saturating_add(1) == self.parts.len();
            found = Some((old_top + part.above, new_top + part.above_in(child, deepest)));
            within = child;
        }
        let ((old_row, new_row), (old, new)) = (row?, found?);
        // The list itself keeps a row where it is as others change.
        let in_row = (new - new_row) - (old - old_row);
        (width != self.width || in_row != 0.0).then(|| (want.0, want.1.saturating_add(motion::units(new - old))))
    }
}

/// The boxes at the viewport's top of the list `node`, `width` wide, placed
/// at `at`: `y` in its children's coordinates.
pub(super) fn note(tree: &LayoutTree, node: &Node, width: f32, at: Exact, mut y: f32) -> Reading {
    let mut parts = SmallVec::new();
    let mut within = node;
    while let Some((child, id, scrolls)) = within.children.iter().find_map(|c| {
        let l = c.layout();
        let in_flow = !c.span_overlay
            && !c.out_of_flow()
            && !matches!(c.item.slot, super::engine::Slot::Overlay(_))
            && l.size.height > 0.0;
        let ex = tree
            .extra(c.user)
            .filter(|_| in_flow && l.location.y + l.size.height > y)?;
        Some((c, ex.id, ex.style.overflow_y == Overflow::Scroll))
    }) {
        let l = child.layout();
        let above = y - l.location.y;
        parts.push(Part {
            id,
            top: l.location.y,
            above,
            width: l.size.width,
            height: l.size.height,
            leaf: child.children.is_empty(),
        });
        // What scrolls inside has a place of its own.
        if above <= 0.0 || scrolls {
            break;
        }
        y = above;
        within = child;
    }
    Reading { at, width, parts }
}
