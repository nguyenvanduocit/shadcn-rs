use std::collections::HashMap;
use std::rc::Rc;

use taffy::AvailableSpace;

use crate::element::{ElementKey, Positioning};
use crate::geometry::{Bounds, NodeId, PathSeg};
use crate::placement::{EDGE_MARGIN, fitted_height, over, placed, position};
use crate::scroll::{PartAt, ScrollHandle, ScrollOwner};
use crate::text::TextSystem;

use super::{BoxStyle, Frame, LayerTodo, LayoutTree, Len, Node, set_style};

pub(super) enum LayerScroll {
    Owned {
        owner: Rc<dyn ScrollOwner>,
        part: PartAt,
        y: f32,
        exact: bool,
    },
    Pixels(ScrollHandle, f32),
}

impl LayerScroll {
    /// Both measures are complete. Adopt the offset before the scroll
    /// container is placed and its normal after-layout hooks run.
    pub(super) fn apply(self) {
        crate::reactive::untracked(|| match self {
            Self::Owned { owner, part, y, exact } => {
                if exact || !owner.extend_alignment_window(part) {
                    owner.align(part, y);
                }
            }
            Self::Pixels(handle, offset) => {
                if handle.layout().is_none() {
                    handle.scroll_to((0.0, offset));
                }
            }
        });
    }
}

impl LayoutTree {
    /// The declared layer that opened first: one held from an earlier
    /// pass, oldest first (or one a cold build carries the window's order
    /// for), else the first new one found.
    pub(super) fn take_oldest(
        &self,
        todo: &mut std::collections::VecDeque<LayerTodo>,
        carried: &HashMap<(NodeId, PathSeg), u64>,
    ) -> Option<LayerTodo> {
        let opened = |t: &LayerTodo| {
            self.extra(t.declarer)
                .and_then(|e| e.layers.get(t.held))
                .map(|h| h.opened)
                .filter(|&o| o != 0)
                .or_else(|| self.carried_opened(t, carried))
                .unwrap_or(u64::MAX)
        };
        let (i, _) = todo.iter().enumerate().min_by_key(|(_, t)| opened(t))?;
        todo.remove(i)
    }

    /// Two live declarers can have the same path during an exit. Their
    /// opening histories belong to the separate declarers.
    pub(super) fn carried_opened(&self, t: &LayerTodo, carried: &HashMap<(NodeId, PathSeg), u64>) -> Option<u64> {
        let owner = self.extra(t.declarer)?;
        carried.get(&(owner.id, owner.layers.get(t.held)?.seg)).copied()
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
        alignment: (Option<Bounds>, Option<crate::NodeRef>),
        viewport: Bounds,
        text: &mut TextSystem,
    ) -> ((f32, f32), Option<crate::placement::Placement>, Option<LayerScroll>) {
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
        let mut scroll_on_open = None;
        let origin = match (placement, anchor) {
            (
                Positioning::Over {
                    direction, min_height, ..
                },
                Some(a),
            ) => {
                let (part_at, layer_part) = alignment;
                let part_bounds = layer_part.and_then(|r| self.bounds_by_ref(node, r, (0.0, 0.0)));
                let anchor_part = part_at.unwrap_or(a);
                let part = part_bounds.unwrap_or_default();
                let scroll = self.first_scroll(node);
                let owner = scroll.and_then(|h| h.owner());
                let room = owner.as_ref().and_then(|owner| {
                    let (handle, part, scroller) = self.scroll_part(node, layer_part?, (0.0, 0.0))?;
                    if Some(handle) != scroll {
                        return None;
                    }
                    let mut room = owner.room(part)?;
                    room.above += f64::from(scroller.y + part.content_start);
                    room.below += f64::from((size.1 - scroller.y - part.content_start - part.viewport).max(0.0));
                    Some(room)
                });
                let o = over(a, anchor_part, part, size, viewport, direction, min_height, room);
                let mut s = base;
                s.min_size.width = Len::Px(o.min_width.max(size.0));
                if let Some(h) = o.height {
                    s.max_size.height = Len::Px(h);
                }
                lay(self, node, s);
                let awake = self.extra(node.user).is_some_and(|e| !e.dormant && !e.invisible);
                if !self.detached {
                    if let Some(owner) = owner {
                        if awake
                            && let (Some(room), Some(target)) = (room, layer_part)
                            && owner.needs_alignment()
                            && let Some((handle, part, scroller)) = self.scroll_part(node, target, (0.0, 0.0))
                            && Some(handle) == scroll
                        {
                            scroll_on_open = Some(LayerScroll::Owned {
                                owner,
                                part,
                                y: o.part_y - scroller.y,
                                exact: room.exact,
                            });
                        }
                    } else if let Some(handle) = scroll {
                        scroll_on_open = Some(LayerScroll::Pixels(handle, o.scroll));
                    }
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
        (origin, placed(placement, anchor, size, viewport), scroll_on_open)
    }

    /// The first scroll handle in `node`'s subtree, in tree order.
    fn first_scroll(&self, node: &Node) -> Option<ScrollHandle> {
        if let Some(h) = self.extra(node.user).and_then(|e| e.behaviour.scroll) {
            return Some(h);
        }
        node.children.iter().find_map(|c| self.first_scroll(c))
    }

    /// The part's measured position inside its direct scrolling child.
    fn scroll_part(
        &self,
        node: &Node,
        target: crate::NodeRef,
        at: (f32, f32),
    ) -> Option<(ScrollHandle, PartAt, Bounds)> {
        let layout = node.layout();
        if let Some(handle) = self.extra(node.user).and_then(|e| e.behaviour.scroll) {
            let content_start = layout.border.top + layout.padding.top;
            let viewport = (layout.size.height - content_start - layout.border.bottom - layout.padding.bottom).max(0.0);
            let built_end = node
                .children
                .iter()
                .filter(|c| c.style.position != taffy::Position::Absolute)
                .map(|c| c.layout().location.y + c.layout().size.height)
                .fold(content_start, f32::max);
            let (child, row_top, in_row) = node.children.iter().enumerate().find_map(|(i, child)| {
                let b = self.bounds_by_ref(child, target, (0.0, 0.0))?;
                Some((i, child.layout().location.y, b.y + b.height / 2.0))
            })?;
            return Some((
                handle,
                PartAt {
                    child,
                    in_row,
                    row_top,
                    built_end,
                    content_start,
                    viewport,
                },
                Bounds {
                    x: at.0,
                    y: at.1,
                    width: layout.size.width,
                    height: layout.size.height,
                },
            ));
        }
        node.children.iter().find_map(|child| {
            let loc = child.layout().location;
            self.scroll_part(child, target, (at.0 + loc.x, at.1 + loc.y))
        })
    }

    /// The referenced box relative to the layer's origin, before placement.
    fn bounds_by_ref(&self, node: &Node, target: crate::NodeRef, at: (f32, f32)) -> Option<Bounds> {
        if self.extra(node.user)?.behaviour.semantics.node == Some(target) {
            let size = node.layout().size;
            return Some(Bounds {
                x: at.0,
                y: at.1,
                width: size.width,
                height: size.height,
            });
        }
        node.children.iter().find_map(|child| {
            let loc = child.layout().location;
            self.bounds_by_ref(child, target, (at.0 + loc.x, at.1 + loc.y))
        })
    }
}

pub(super) fn frame_bounds_by_ref(frame: &Frame, owner: usize, target: crate::NodeRef) -> Option<Bounds> {
    let i = frame.ref_index(target)?;
    let n = frame.nodes.get(i)?;
    (frame.nodes.get(owner)?.layer == n.layer && frame.is_below(i, owner)).then_some(n.bounds)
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
