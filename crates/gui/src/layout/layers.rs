use crate::hash::Map;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::rc::Rc;

use taffy::AvailableSpace;

use crate::element::{ElementKey, Positioning};
use crate::geometry::{Bounds, NodeId, PathSeg};
use crate::interact::laid_painted_rect;
use crate::placement::{EDGE_MARGIN, OVER_MARGIN, fitted_height, over, placed, position};
use crate::scroll::{Fill, PartAt, Room, ScrollHandle, ScrollOwner};
use crate::text::TextSystem;

use super::{BoxStyle, Frame, LayerTodo, LayoutTree, Len, Node, set_style};

struct ScrollPart<'a> {
    handle: ScrollHandle,
    part: PartAt,
    bounds: Bounds,
    scroller: &'a Node,
}

impl ScrollPart<'_> {
    fn content_bounds(&self) -> Bounds {
        Bounds {
            y: self.bounds.y + self.part.content_start,
            height: self.part.viewport,
            ..self.bounds
        }
    }
}

struct OverTarget {
    part: PartAt,
    viewport: Bounds,
    content: Bounds,
    below: f32,
    depths: (f32, f32),
}

impl OverTarget {
    fn same_scan_inputs(&self, next: &Self) -> bool {
        let row = |p: PartAt| (p.child, p.row_height, p.in_row, p.height);
        row(self.part) == row(next.part)
            && self.content.y == next.content.y
            && self.below == next.below
            && self.depths == next.depths
    }
}

/// Each layer retains the two rebuilds for the current request on its own
/// scroll handle. The owner can replace that request without replacing the layer.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct OverBudget {
    layer: NodeId,
    scroll: ScrollHandle,
    revision: u64,
    rebuilds: u8,
    faulted: bool,
}

impl OverBudget {
    fn reserve(&mut self) -> bool {
        if self.rebuilds == 2 {
            return false;
        }
        self.rebuilds = self.rebuilds.saturating_add(1);
        true
    }
}

pub(super) enum LayerScroll {
    Owned {
        owner: Rc<dyn ScrollOwner>,
        part: PartAt,
        y: f32,
        room: Room,
    },
    Extend {
        owner: Rc<dyn ScrollOwner>,
        part: PartAt,
        width: f32,
        more: (u64, u64),
    },
    Pixels(ScrollHandle, f32),
    #[cfg(test)]
    Realign(ScrollHandle, f32),
}

impl LayerScroll {
    /// Both measures are complete. Adopt the offset before the scroll
    /// container is placed and its normal after-layout hooks run.
    pub(super) fn apply(self) {
        crate::reactive::untracked(|| match self {
            Self::Owned { owner, part, y, room } => owner.align(part, y, room),
            Self::Extend {
                owner,
                part,
                width,
                more,
            } => crate::reactive::in_phase(crate::reactive::Phase::Layout, true, || {
                owner.extend_alignment_window(part, width, more);
            }),
            Self::Pixels(handle, offset) => {
                if handle.layout().is_none() {
                    handle.scroll_to((0.0, offset));
                }
            }
            #[cfg(test)]
            Self::Realign(handle, offset) => handle.keep_at((0.0, offset), crate::scroll::Move::Jump),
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
        carried: &Map<(NodeId, PathSeg), u64>,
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
    pub(super) fn carried_opened(&self, t: &LayerTodo, carried: &Map<(NodeId, PathSeg), u64>) -> Option<u64> {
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
        frame.node(i).map_or((false, false, inert), |n| {
            (n.look.invisible && !n.look.dormant, n.look.dormant, inert)
        })
    }

    /// The box of node `u`, as placed.
    pub(super) fn bounds_at(&self, frame: &Frame, u: u32) -> Option<Bounds> {
        let e = self.extra(u)?;
        let i = self.placed_at(frame, u).or_else(|| frame.index_of(e.id))?;
        frame.node(i).map(|n| laid_painted_rect(frame, i, n.bounds))
    }

    /// Where node `u` is placed, while its frame slot is live.
    pub(super) fn placed_at(&self, frame: &Frame, u: u32) -> Option<usize> {
        let e = self.extra(u)?;
        frame
            .at_address(e.frame_slot?)
            .filter(|&i| frame.node(i).is_some_and(|n| n.id == e.id))
    }

    /// Lay a layer's root out against its anchor; where it goes and how it opened.
    pub(super) fn place_layer(
        &mut self,
        node: &mut Node,
        placement: Positioning,
        anchor: Option<Bounds>,
        alignment: (Option<Bounds>, Option<crate::NodeRef>, &mut Option<OverBudget>),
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
                let (part_at, layer_part, budget) = alignment;
                let anchor_part = part_at.unwrap_or(a);
                let scroller = self.first_scroll(node);
                let scroll = scroller.map(|(handle, _)| handle);
                let owner = scroll.and_then(|h| h.owner());
                let opening = owner.as_ref().and_then(|o| o.opening());
                let layer = self.extra(node.user).map(|e| e.id);
                *budget = scroll
                    .zip(opening.as_ref())
                    .zip(layer)
                    .map(|((scroll, opening), layer)| {
                        (*budget)
                            .filter(|b| b.layer == layer && b.scroll == scroll && b.revision == opening.revision)
                            .unwrap_or(OverBudget {
                                layer,
                                scroll,
                                revision: opening.revision,
                                rebuilds: 0,
                                faulted: false,
                            })
                    });
                let rebuilds = budget.map_or(0, |b| b.rebuilds);
                let bounds = |tree: &Self, node: &Node| {
                    layer_part
                        .and_then(|r| tree.bounds_by_ref(node, r, (0.0, 0.0), None))
                        .unwrap_or_default()
                };
                let mut part = bounds(self, node);
                let natural = over(a, anchor_part, part, size, viewport, direction, min_height, None);
                let width = opening
                    .as_ref()
                    .and_then(|o| o.width)
                    .unwrap_or_else(|| natural.min_width.max(size.0));
                let mut s = base;
                s.min_size.width = Len::Px(width);
                // The scan reads the width that the cut layout will use.
                if owner.is_some() {
                    s.size.width = Len::Px(width);
                    if width != size.0 {
                        size = lay(self, node, s.clone());
                        part = bounds(self, node);
                    }
                }
                let awake = self.extra(node.user).is_some_and(|e| !e.dormant && !e.invisible);
                let aligning = owner.as_ref().filter(|_| awake && !self.detached && opening.is_some());
                let overlays = aligning.map(|owner| owner.alignment_overlays()).unwrap_or_default();
                let target = |tree: &Self, node: &Node, measured: &ScrollPart<'_>, report_faults| {
                    let content = measured.content_bounds();
                    OverTarget {
                        part: measured.part,
                        viewport: measured.bounds,
                        content,
                        below: (node.layout().size.height - content.bottom()).max(0.0),
                        depths: tree.alignment_overlay_depths(node, measured, overlays, report_faults),
                    }
                };
                let scan = |measured: &ScrollPart<'_>, target: &OverTarget| {
                    let owner = aligning?;
                    let part = target.part;
                    let top = f64::from(target.content.y);
                    let bottom = f64::from(target.below);
                    let middle = f64::from(a.y + a.height / 2.0);
                    let margin = f64::from(viewport.y + OVER_MARGIN);
                    let limit = f64::from(viewport.bottom() - OVER_MARGIN);
                    let available = (limit - margin).max(0.0);
                    let needs = (
                        (middle - margin - top - f64::from(part.in_row)).clamp(0.0, available),
                        (available - top - bottom).max(0.0),
                    );
                    let mut fill = owner.fill(
                        part,
                        needs,
                        available,
                        target.depths,
                        &|index| measured.scroller.children.get(index).map(|c| c.layout().size.height),
                        rebuilds,
                    )?;
                    fill.room.above += top;
                    fill.room.below += bottom;
                    Some(fill)
                };
                let fill = layer_part.filter(|_| aligning.is_some()).and_then(|reference| {
                    let measured = self.scroll_part(node, reference, (0.0, 0.0))?;
                    if Some(measured.handle) != scroll {
                        return None;
                    }
                    let target = target(self, node, &measured, true);
                    let fill = scan(&measured, &target)?;
                    Some((target, fill))
                });
                let room = fill
                    .as_ref()
                    .map(|(_, f)| f.room)
                    .or_else(|| owner.as_ref().and_then(|o| o.room()));
                let decide = |part, room| over(a, anchor_part, part, size, viewport, direction, min_height, room);
                let mut o = decide(part, room);
                let mut cut = |tree: &mut Self, node: &mut Node, height, owned| {
                    let mut style = s.clone();
                    if let Some(h) = height {
                        // Written after `settled`, so admitted here (D462 (4)).
                        let h = crate::layout::engine::style_length(h);
                        style.max_size.height = Len::Px(h);
                        if owned {
                            style.size.height = Len::Px(h);
                        }
                    }
                    lay(tree, node, style);
                };
                cut(self, node, o.height, room.is_some());
                // The width scan proposes the cut. Only its still-current
                // measurements can decide which rows to mount.
                let refresh = |tree: &Self, node: &Node, prior: &mut OverTarget, fill: &mut Fill| {
                    let measured = tree.scroll_part(node, layer_part?, (0.0, 0.0))?;
                    let next = target(tree, node, &measured, false);
                    let changed = !prior.same_scan_inputs(&next);
                    if changed {
                        *fill = scan(&measured, &next)?;
                    }
                    *prior = next;
                    Some(changed)
                };
                #[cfg(test)]
                let already_aligned = fill.is_none() && room.is_some();
                let fill = fill.and_then(|(mut target, mut fill)| {
                    if refresh(self, node, &mut target, &mut fill)? {
                        let updated = decide(bounds(self, node), Some(fill.room));
                        if updated.height != o.height {
                            cut(self, node, updated.height, true);
                            refresh(self, node, &mut target, &mut fill)?;
                        }
                        o = updated;
                    }
                    Some((target, fill))
                });
                if !self.detached {
                    if let Some(owner) = owner {
                        if let Some((target, fill)) = fill {
                            if fill.more != (0, 0) && budget.as_mut().is_some_and(OverBudget::reserve) {
                                self.rebuild_over = true;
                                scroll_on_open = Some(LayerScroll::Extend {
                                    owner,
                                    part: target.part,
                                    width,
                                    more: fill.more,
                                });
                            } else {
                                if fill.more != (0, 0)
                                    && let Some(budget) = budget.as_mut().filter(|b| !b.faulted)
                                    && let Some((_, owner_id)) = scroller
                                {
                                    budget.faulted = true;
                                    eprintln!(
                                        "gui: over-alignment-rounds: scroll owner {owner_id} in layer {}",
                                        budget.layer
                                    );
                                    crate::field::fault("over-alignment-rounds", "Positioning::Over", "layout");
                                    #[cfg(test)]
                                    {
                                        self.over_alignment_round_fault = Some(owner_id);
                                    }
                                }
                                let part = target.part;
                                let y = o.part_y - target.viewport.y;
                                let insets = owner.overlay_insets(part, y, target.depths);
                                let y = if insets == (0.0, 0.0) {
                                    y
                                } else {
                                    part.content_start + o.overlay_target(target.content, part.height, insets)
                                };
                                scroll_on_open = Some(LayerScroll::Owned {
                                    owner,
                                    part,
                                    y,
                                    room: fill.room,
                                });
                            }
                        }
                    } else if let Some(handle) = scroll {
                        scroll_on_open = Some(LayerScroll::Pixels(handle, o.scroll));
                    }
                }
                #[cfg(test)]
                if !self.detached
                    && let Some(handle) = scroll
                {
                    match self.faults.over {
                        Some(super::OverFault::WritesPixels)
                            if matches!(scroll_on_open, Some(LayerScroll::Owned { .. })) =>
                        {
                            scroll_on_open = Some(LayerScroll::Pixels(handle, o.scroll));
                        }
                        Some(super::OverFault::Realigns) if already_aligned => {
                            if let Some(measured) = layer_part.and_then(|r| self.scroll_part(node, r, (0.0, 0.0))) {
                                let part = measured.part;
                                let local =
                                    f64::from(part.row_top) + f64::from(part.in_row) + f64::from(measured.bounds.y)
                                        - f64::from(o.part_y);
                                scroll_on_open =
                                    Some(LayerScroll::Realign(handle, crate::convert::f64_to_f32(local.max(0.0))));
                            }
                        }
                        _ => {}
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
    fn first_scroll(&self, node: &Node) -> Option<(ScrollHandle, NodeId)> {
        if let Some(extra) = self.extra(node.user)
            && let Some(handle) = extra.behaviour.scroll
        {
            return Some((handle, extra.id));
        }
        node.children.iter().find_map(|c| self.first_scroll(c))
    }

    /// The part's measured position inside its direct scrolling child.
    fn scroll_part<'a>(&self, node: &'a Node, target: crate::NodeRef, at: (f32, f32)) -> Option<ScrollPart<'a>> {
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
            let (child, row_top, row_height, in_row, height) =
                node.children.iter().enumerate().find_map(|(i, child)| {
                    let b = self.bounds_by_ref(child, target, (0.0, 0.0), None)?;
                    Some((
                        i,
                        child.layout().location.y,
                        child.layout().size.height,
                        b.y + b.height / 2.0,
                        b.height,
                    ))
                })?;
            return Some(ScrollPart {
                handle,
                part: PartAt {
                    child,
                    in_row,
                    height,
                    row_top,
                    row_height,
                    built_end,
                    content_start,
                    viewport,
                },
                bounds: Bounds {
                    x: at.0,
                    y: at.1,
                    width: layout.size.width,
                    height: layout.size.height,
                },
                scroller: node,
            });
        }
        node.children.iter().find_map(|child| {
            let loc = child.layout().location;
            self.scroll_part(child, target, (at.0 + loc.x, at.1 + loc.y))
        })
    }

    /// Measure the two overlaid edges in the same layer space as the viewport.
    /// A cut changes geometry, so only the first lookup reports invalid refs.
    fn alignment_overlay_depths(
        &self,
        layer: &Node,
        measured: &ScrollPart<'_>,
        (top, bottom): (Option<crate::NodeRef>, Option<crate::NodeRef>),
        report_faults: bool,
    ) -> (f32, f32) {
        let content = measured.content_bounds();
        let read = |reference, site| {
            let reference = reference?;
            let bounds = self.bounds_by_ref(layer, reference, (0.0, 0.0), Some(measured.scroller.user));
            if bounds.is_none() && report_faults {
                crate::field::fault("over-overlay-ref", site, "layout");
            }
            bounds
        };
        let top = read(top, "Positioning::Over.top_overlay")
            .map_or(0.0, |b| (b.bottom() - content.y).clamp(0.0, content.height));
        let bottom = read(bottom, "Positioning::Over.bottom_overlay")
            .map_or(0.0, |b| (content.bottom() - b.y).clamp(0.0, content.height));
        (top, bottom)
    }

    /// The referenced box relative to the layer's origin, before placement.
    fn bounds_by_ref(
        &self,
        node: &Node,
        target: crate::NodeRef,
        at: (f32, f32),
        excluded: Option<u32>,
    ) -> Option<Bounds> {
        if excluded == Some(node.user) {
            return None;
        }
        if self.extra(node.user)?.behaviour.semantics.node == Some(target) {
            if excluded.is_some_and(|child| self.is_layout_ancestor(node.user, child)) {
                return None;
            }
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
            self.bounds_by_ref(child, target, (at.0 + loc.x, at.1 + loc.y), excluded)
        })
    }

    fn is_layout_ancestor(&self, ancestor: u32, mut child: u32) -> bool {
        while let Some(extra) = self.extra(child) {
            child = extra.parent;
            if child == ancestor {
                return true;
            }
        }
        false
    }
}

pub(super) fn frame_bounds_by_ref(frame: &Frame, owner: usize, target: crate::NodeRef) -> Option<Bounds> {
    let i = frame.ref_index(target)?;
    let n = frame.node(i)?;
    (frame.node(owner)?.layer_root == n.layer_root && frame.is_below(i, owner))
        .then(|| laid_painted_rect(frame, i, n.bounds))
}

impl LayoutTree {
    /// Walk the declarer's subtree, then its earlier owned layers in paint
    /// order. A held root only counts once the current pass has published it.
    pub(super) fn frame_bounds_by_key(
        &self,
        frame: &Frame,
        anchor: Option<usize>,
        earlier: usize,
        key: ElementKey,
    ) -> Option<usize> {
        let mut root = anchor?;
        let mut owned = BinaryHeap::new();
        loop {
            for (at, node) in frame.subtree(root) {
                if node.seg.element_key() == Some(key) {
                    return Some(at);
                }
                if earlier == 0 {
                    continue;
                }
                let Some(extra) = self.by_id.get(&node.id).and_then(|(slot, _)| self.extra(*slot)) else {
                    continue;
                };
                for held in &extra.layers {
                    let Some(child) = held.node.as_ref().and_then(|node| self.placed_at(frame, node.user)) else {
                        continue;
                    };
                    if let Some(order) = frame.layer_of(child)
                        && order <= earlier
                        && order
                            .checked_sub(1)
                            .and_then(|i| frame.layers.get(i))
                            .is_some_and(|layer| layer.root == child && layer.owner == Some(at))
                    {
                        owned.push(Reverse((order, child)));
                    }
                }
            }
            let Reverse((_, next)) = owned.pop()?;
            root = next;
        }
    }
}

pub(super) fn frame_span_anchor(
    frame: &Frame,
    owner: Option<usize>,
    text: crate::NodeRef,
    key: ElementKey,
    visits: &mut u64,
) -> Option<(NodeId, Bounds)> {
    *visits = visits.saturating_add(1);
    let owner = owner?;
    let paragraph = frame.ref_index(text)?;
    let node = frame.node(paragraph)?;
    if !node.acting_text
        || node.look.invisible
        || node.layer_root != frame.node(owner)?.layer_root
        || !frame.is_below(paragraph, owner)
    {
        return None;
    }
    let (_, span) = frame.children(paragraph).find(|(_, child)| {
        *visits = visits.saturating_add(1);
        child.seg == PathSeg::SpanKey(key) && child.span.is_some()
    })?;
    (!span.span.as_ref()?.fragments.is_empty()).then_some((span.id, span.bounds))
}

#[cfg(test)]
#[test]
fn gui_span_layer_part_miss_stops_at_declarer_subtree() {
    use crate::styled::Styled;
    use crate::{IntoElement, Motion, deferred, div};

    let owner = crate::NodeRef::new();
    let root = div()
        .child(deferred(
            Positioning::At { x: 70.0, y: 50.0 },
            div().size(12.0).key(127),
        ))
        .child(
            div()
                .node_ref(owner)
                .child(div().key(1))
                .child(deferred(Positioning::At { x: 90.0, y: 60.0 }, div().size(12.0).key(2))),
        )
        .children((2..128).map(|key| div().key(key)))
        .into_element();
    let mut tree = super::LayoutTree::new();
    tree.layout(
        &root,
        320.0,
        260.0,
        &crate::layout::UiState::default(),
        &mut Motion::default(),
        &mut crate::text::TextSystem::new(),
    );
    let frame = tree.frame();
    let at = frame.ref_index(owner).expect("declarer laid out");
    let start = super::frame::walk_visits();
    let earlier = frame.layers.len();
    assert_eq!(earlier, 2);
    assert_eq!(tree.frame_bounds_by_key(frame, Some(at), earlier, 127), None);
    assert_eq!(super::frame::walk_visits() - start, 3);
}

#[cfg(test)]
#[test]
fn gui_span_layer_search_stays_in_its_paragraph_without_allocating() {
    use crate::{IntoElement, Motion, Side, SideAlign, Signal, deferred, div, span, text_spans};
    let paragraph = crate::NodeRef::new();
    let revision = Signal::new(false);
    let root = div()
        .child(
            text_spans(move || {
                let first = if revision.get() { "First extended " } else { "First " };
                vec![
                    span(first).key(1).on_click(|_| {}),
                    span("Second").key(2).on_click(|_| {}),
                ]
            })
            .node_ref(paragraph),
        )
        .children((3..200).map(|key| crate::text("").span(span("decoy").key(key).on_click(|_| {}))))
        .child(
            deferred(
                Positioning::Anchored {
                    side: Side::Bottom,
                    align: SideAlign::Start,
                    offset: 0.0,
                    match_width: false,
                    fit_height: false,
                },
                div(),
            )
            .anchor_span(paragraph, 2),
        )
        .into_element();
    let mut tree = super::LayoutTree::new();
    let state = crate::layout::UiState::default();
    let mut motion = Motion::default();
    let mut text = crate::text::TextSystem::new();
    let frame = tree.layout(&root, 320.0, 260.0, &state, &mut motion, &mut text);
    let owner = frame.first_root();
    let start = super::frame::walk_visits();
    let mut visits = 0;
    let ((), allocations) = crate::heap::allocations(|| {
        for _ in 0..1_000 {
            let found = frame_span_anchor(std::hint::black_box(frame), owner, paragraph, 2, &mut visits);
            assert!(found.is_some());
        }
    });
    assert_eq!(allocations, 0);
    assert_eq!(visits, 3_000);
    assert_eq!(super::frame::walk_visits() - start, 2_000);
    let layer = frame.layers[0];
    let id = frame.node(layer.root).expect("layer root").id;
    for step in 1..=1_000 {
        revision.set(step % 2 == 1);
        let frame = tree.layout(&root, 320.0, 260.0, &state, &mut motion, &mut text);
        assert_eq!(frame.node(frame.layers[0].root).expect("retained layer").id, id);
        assert_eq!(frame.layers[0].anchor == layer.anchor, step % 2 == 0);
    }
}
