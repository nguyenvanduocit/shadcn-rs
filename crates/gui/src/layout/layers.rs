use std::collections::HashMap;

use taffy::AvailableSpace;

use crate::element::{ElementKey, Positioning};
use crate::geometry::{Bounds, NodePath};
use crate::placement::{EDGE_MARGIN, fitted_height, over, placed, position};
use crate::scroll::ScrollHandle;
use crate::text::TextSystem;

use super::{BoxStyle, Frame, LayerTodo, LayoutTree, Len, Node, set_style};

impl LayoutTree {
    /// The declared layer that opened first: one held from an earlier
    /// pass, oldest first (or one a cold build carries the window's order
    /// for), else the first new one found.
    pub(super) fn take_oldest(
        &self,
        todo: &mut std::collections::VecDeque<LayerTodo>,
        carried: &HashMap<NodePath, u64>,
    ) -> Option<LayerTodo> {
        let opened = |t: &LayerTodo| {
            self.extra(t.declarer)
                .and_then(|e| e.layers.get(t.held))
                .map(|h| h.opened)
                .filter(|&o| o != 0)
                .or_else(|| carried.get(&t.path).copied())
                .unwrap_or(u64::MAX)
        };
        let (i, _) = todo.iter().enumerate().min_by_key(|(_, t)| opened(t))?;
        todo.remove(i)
    }

    /// Whether node `u`, placed in `frame`, is hidden other than by
    /// sleeping, dormant alone, and inert.
    pub(super) fn shown_at(&self, frame: &Frame, u: u32) -> (bool, bool, bool) {
        let Some(i) = self.placed_at(frame, u) else {
            return (false, false, false);
        };
        let inert = frame.behaviour(i).is_some_and(|b| b.inert);
        frame.nodes.get(i).map_or((false, false, inert), |n| {
            (n.look.invisible && !n.look.dormant, n.look.dormant, inert)
        })
    }

    /// The box of node `u`, as placed.
    pub(super) fn bounds_at(&self, frame: &Frame, u: u32) -> Option<Bounds> {
        let e = self.extra(u)?;
        let i = self.placed_at(frame, u).or_else(|| frame.index_of(e.id))?;
        frame.nodes.get(i).map(|n| n.bounds)
    }

    /// Where node `u` is placed in `frame`, if it is: its index, valid only
    /// while the frame node there is it (the frame-index rule).
    pub(super) fn placed_at(&self, frame: &Frame, u: u32) -> Option<usize> {
        let e = self.extra(u)?;
        usize::try_from(e.index)
            .ok()
            .filter(|&i| frame.nodes.get(i).is_some_and(|n| n.id == e.id))
    }

    /// Lay a layer's root out against its anchor; where it goes and how it opened.
    pub(super) fn place_layer(
        &mut self,
        node: &mut Node,
        placement: Positioning,
        anchor: Option<Bounds>,
        part_at: Option<Bounds>,
        viewport: Bounds,
        text: &mut TextSystem,
    ) -> ((f32, f32), Option<crate::placement::Placement>) {
        let (width, height) = (viewport.width, viewport.height);
        let mut base = self
            .extra(node.user)
            .and_then(|e| e.base.as_deref().cloned())
            .unwrap_or_default();
        if placement == Positioning::Fill {
            base.size = taffy::Size {
                width: Len::Px(width),
                height: Len::Px(height),
            };
            base.position = taffy::Position::Relative;
        } else {
            base.max_size = taffy::Size {
                width: Len::Px(width - 2.0 * EDGE_MARGIN),
                height: Len::Px(height - 2.0 * EDGE_MARGIN),
            };
        }
        let mut lay = |tree: &mut Self, node: &mut Node, s: BoxStyle| {
            set_style(node, s);
            tree.stats.add(node.compute_root(
                taffy::Size {
                    width: AvailableSpace::MaxContent,
                    height: AvailableSpace::MaxContent,
                },
                text,
                tree.schedule,
            ));
            let size = node.layout().size;
            (size.width, size.height)
        };
        let mut size = lay(self, node, base.clone());
        // At least as wide as the anchor, and still as wide as its own min
        // width asks: the width laid out so far already holds that.
        if let (Positioning::Anchored { match_width: true, .. }, Some(a)) = (placement, anchor)
            && a.width > size.0
        {
            let mut s = base.clone();
            s.min_size.width = Len::Px(a.width);
            size = lay(self, node, s);
        }
        let origin = match (placement, anchor) {
            (
                Positioning::Over {
                    part,
                    direction,
                    min_height,
                    ..
                },
                Some(a),
            ) => {
                let anchor_part = part_at.unwrap_or(a);
                let part = self.bounds_by_key(node, part).unwrap_or_default();
                let o = over(a, anchor_part, part, size, viewport, direction, min_height);
                let mut s = base;
                s.min_size.width = Len::Px(o.min_width.max(size.0));
                if let Some(h) = o.height {
                    s.max_size.height = Len::Px(h);
                }
                lay(self, node, s);
                // Scrolled once, as it opens: the reader scrolls it after that
                // (by the window's layout: a detached one writes nothing).
                if !self.detached
                    && let Some(handle) = self.first_scroll(node)
                    && handle.layout().is_none()
                {
                    handle.scroll_to((0.0, o.scroll));
                }
                o.origin
            }
            _ => {
                let size = match fitted_height(placement, anchor, size, viewport) {
                    Some(h) => {
                        let mut s = base;
                        s.max_size.height = Len::Px(h);
                        lay(self, node, s)
                    }
                    None => size,
                };
                position(placement, anchor, size, viewport)
            }
        };
        let size = (node.layout().size.width, node.layout().size.height);
        (origin, placed(placement, anchor, size, viewport))
    }

    /// The first scroll handle in `node`'s subtree, in tree order.
    fn first_scroll(&self, node: &Node) -> Option<ScrollHandle> {
        if let Some(h) = self.extra(node.user).and_then(|e| e.behaviour.scroll) {
            return Some(h);
        }
        node.children.iter().find_map(|c| self.first_scroll(c))
    }

    /// The box of the node keyed `key` in `root`'s subtree, from the root's
    /// top-left corner, as laid out (not yet placed).
    fn bounds_by_key(&self, root: &Node, key: ElementKey) -> Option<Bounds> {
        fn find(tree: &LayoutTree, n: &Node, key: ElementKey, at: (f32, f32)) -> Option<Bounds> {
            for c in &n.children {
                let l = c.layout();
                let here = (at.0 + l.location.x, at.1 + l.location.y);
                if tree
                    .extra(c.user)
                    .and_then(|e| e.path.0.last())
                    .and_then(|s| s.element_key())
                    == Some(key)
                {
                    return Some(Bounds {
                        x: here.0,
                        y: here.1,
                        width: l.size.width,
                        height: l.size.height,
                    });
                }
                if let Some(b) = find(tree, c, key, here) {
                    return Some(b);
                }
            }
            None
        }
        find(self, root, key, (0.0, 0.0))
    }
}

/// The box of the node keyed `key` at or below node `anchor` of `frame`,
/// through layers, once placed.
pub(super) fn frame_bounds_by_key(frame: &Frame, anchor: Option<usize>, key: ElementKey) -> Option<Bounds> {
    let anchor = anchor?;
    (anchor..frame.nodes.len())
        .find(|&i| frame.nodes.get(i).is_some_and(|n| n.seg.element_key() == Some(key)) && frame.is_below(i, anchor))
        .and_then(|i| frame.nodes.get(i))
        .map(|n| n.bounds)
}
