use std::rc::Rc;
use std::sync::Arc;

use taffy::Layout;

use crate::color::Color;
use crate::geometry::Bounds;
use crate::motion::Motion;
use crate::scroll::{ScrollChild, ScrollLayout};
use crate::style::{Corners, Direction, Display, Edges, Overflow, Position, ResolvedText};
use crate::text::{InlineSlot, Paragraph, PlacedMarks, RangeGeometry, Run, TextMount, TextSystem};

use super::write::Write;
use super::{
    Changed, Content, Extra, FieldSettled, Frame, FrameNode, LayoutTree, Leaf, Look, Moving, Node, Pending, Scroll,
    UiState, caret_reveal, field_reach, keep_spare, leaf, need, text_width,
};

/// Where a placed node puts its children.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Placed {
    /// The node's index in the frame.
    index: usize,
    /// The children's origin in their paint space: the node's box there.
    origin: (f32, f32),
    /// What takes the children's paint space to the window: the node's,
    /// less its scroll offset.
    offset: (f32, f32),
    /// The clip its children paint inside, its corners, and the node that set it.
    clip: Option<Bounds>,
    clip_radius: Corners,
    clip_curve: f32,
    clipper: Option<usize>,
    /// It lays its children out in block flow, right to left: the content
    /// box's right edge its in-flow children keep their margin to.
    rtl_block: Option<f32>,
    /// It or an ancestor is an atomic inline its paragraph's clamp or cut
    /// hides ([`engine::Node::inline_hidden`](super::engine::Node::inline_hidden)): its children paint nothing
    /// and take no hit.
    hidden: bool,
}

/// How far a node's children reach from its border box's top-left corner.
#[derive(Clone, Copy)]
struct Reach {
    left: f32,
    right: f32,
    down: f32,
}

impl Default for Reach {
    /// No children: nothing reaches anywhere.
    fn default() -> Self {
        Self {
            left: f32::INFINITY,
            right: 0.0,
            down: 0.0,
        }
    }
}

/// Where a node's border box sits in its parent's: Taffy's place for it,
/// mirrored in a right-to-left block container (Taffy lays block children
/// out from the left whatever the `direction`), where an in-flow child keeps
/// its right margin to the content box's right edge, as CSS places it.
fn location(rtl_block: Option<f32>, position: Position, l: &Layout) -> (f32, f32) {
    match rtl_block {
        Some(right) if position == Position::Relative => (right - l.margin.right - l.size.width, l.location.y),
        _ => (l.location.x, l.location.y),
    }
}

/// Where a node is placed from: its parent's placing, or the layer's origin.
#[derive(Clone, Copy)]
struct From<'p> {
    parent: Option<&'p Placed>,
    origin: (f32, f32),
    opened: Option<crate::placement::Placement>,
}

/// The inputs to text geometry in a text box starting at (0, 0).
/// A field's viewport offset is deliberately absent.
struct TextGeometryInput {
    source: Arc<str>,
    runs: Option<Rc<[Run]>>,
    boxes: Vec<InlineSlot>,
    text: ResolvedText,
    width: Option<f32>,
    origin: (f32, f32),
}

impl TextGeometryInput {
    fn new(node: &FrameNode, text: &mut TextSystem) -> Option<Self> {
        let area = Bounds {
            x: 0.0,
            y: 0.0,
            ..node.content_box
        };
        match &node.content {
            Content::Text {
                content,
                text,
                runs,
                boxes,
            } => Some(Self {
                source: content.clone(),
                runs: Some(runs.clone()),
                boxes: boxes.clone(),
                text: text.clone().shape(),
                width: text_width(text, &area),
                origin: (0.0, 0.0),
            }),
            Content::Input {
                edit,
                text: style,
                multiline,
                focused,
                ..
            } => {
                let input = super::input_text(text, &edit.text, style, area, *multiline, *focused, (0.0, 0.0));
                Some(Self {
                    source: edit.text.clone(),
                    runs: None,
                    boxes: Vec::new(),
                    text: input.t.shape(),
                    width: input.width,
                    origin: input.origin,
                })
            }
            _ => None,
        }
    }

    fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.source, &other.source)
            && self.text == other.text
            && self.width == other.width
            && self.origin == other.origin
            && self.boxes == other.boxes
            && match (&self.runs, &other.runs) {
                (Some(a), Some(b)) => {
                    Rc::ptr_eq(a, b)
                        || (a.len() == b.len()
                            && a.iter()
                                .zip(b.iter())
                                .all(|(a, b)| Leaf::measuring_run(a) == Leaf::measuring_run(b)))
                }
                (None, None) => true,
                _ => false,
            }
    }

    fn geometry(&self, text: &mut TextSystem) -> Rc<RangeGeometry> {
        let p = Paragraph {
            content: &self.source,
            runs: self.runs.as_deref().unwrap_or_default(),
            boxes: &self.boxes,
        };
        Rc::new(text.range_geometry(self.source.clone(), p, &self.text, self.width, self.origin))
    }
}

#[derive(Default)]
pub(super) struct Annotations {
    pub(super) binding: Option<Box<super::binding::MarkBinding>>,
    pub(super) value: Option<crate::edit::RangeValue>,
    pub(super) marks: Option<Rc<[crate::TextMark]>>,
    pub(super) write: Option<Box<super::MarkWrite>>,
    reference: Option<TextMount>,
    geometry: Option<(TextGeometryInput, Rc<RangeGeometry>)>,
    placed: Option<(Rc<[crate::TextMark]>, Rc<PlacedMarks>)>,
}

impl Annotations {
    pub(super) fn held_marks(&self) -> Option<Option<Rc<[crate::TextMark]>>> {
        (self.mark_write().is_some() || self.binding.as_ref().is_some_and(|binding| binding.is_held()))
            .then(|| self.marks.clone())
    }

    pub(super) fn mark_write(&self) -> Option<&super::MarkWrite> {
        self.write
            .as_deref()
            .filter(|write| write.frame == crate::reactive::frame_number())
    }

    pub(super) fn leave_frame(&self) {
        if let Some(reference) = &self.reference {
            reference.unpublish();
        }
    }

    pub(super) fn place(
        &mut self,
        node: &mut FrameNode,
        common: &crate::element::Common,
        field: Option<crate::TextField>,
        text: &mut TextSystem,
        detached: bool,
    ) {
        let Some(key) = TextGeometryInput::new(node, text) else {
            return;
        };
        let remap = self.geometry.as_ref().is_none_or(|(old, _)| !old.same(&key));
        if remap {
            let geometry = key.geometry(text);
            self.geometry = Some((key, geometry));
        }
        let Some((_, geometry)) = &self.geometry else { return };
        let shown = match &node.content {
            Content::Input { edit, .. } => Some(edit),
            _ => None,
        };
        let input = field.zip(self.value.as_ref());
        if !detached {
            let reference = common.text_ref.filter(|_| !node.look.invisible);
            if self.reference.as_ref().map(|r| r.reference) != reference {
                self.reference = reference
                    .zip(common.text_ref_site)
                    .map(|(r, site)| r.mount(node.id, site));
            }
            if let Some(reference) = &self.reference {
                reference.publish(
                    input
                        .zip(shown)
                        .map(|((field, value), shown)| (field, shown.clone(), value.clone())),
                    geometry.clone(),
                );
            }
        }
        let Some((marks, source)) = self.marks.as_ref().zip(common.marks.as_deref()) else {
            self.placed = None;
            return;
        };
        if remap || self.placed.as_ref().is_none_or(|(m, _)| !Rc::ptr_eq(m, marks)) {
            let mut cache = PlacedMarks::default();
            for mark in marks.iter() {
                let bytes = if let Some(((_, value), shown)) = input.zip(shown) {
                    value
                        .map(mark.range, source.site)
                        .and_then(|range| value.shown_range(range, shown))
                } else {
                    mark.range.validate(geometry.len(), source.site)
                };
                if let Some(bytes) = bytes {
                    cache.push(geometry, mark, bytes);
                }
            }
            cache.sort_by_line();
            self.placed = Some((marks.clone(), Rc::new(cache)));
        }
        node.text_marks = self.placed.as_ref().map(|(_, cache)| Rc::clone(cache));
    }
}

impl LayoutTree {
    /// Write `root`'s subtree (one layer, depth-first) into `frame`, with
    /// the root at `origin`: every node pushed anew (`Write::All`), or in
    /// place, only the nodes that need it (`Write::Changed`). `moved` says
    /// the layer's origin moved: every node of it is written.
    #[expect(clippy::too_many_arguments, reason = "a layer, where it goes and what places it")]
    pub(super) fn place(
        &mut self,
        frame: &mut Frame,
        root: &mut Node,
        origin: (f32, f32),
        opened: Option<crate::placement::Placement>,
        moved: bool,
        state: &UiState,
        motion: &mut Motion,
        text: &mut TextSystem,
        write: Write,
    ) {
        let from = From {
            parent: None,
            origin,
            opened,
        };
        let force = write == Write::All || moved;
        self.place_node(frame, root, from, force, force, state, motion, text, write, None);
    }

    /// Place `node`: write its frame node when `again` (or it needs it, or
    /// layout moved it), then its children that need it; with `all`, its
    /// whole subtree.
    #[expect(clippy::too_many_arguments, reason = "a node, where it goes and what places it")]
    fn place_node(
        &mut self,
        frame: &mut Frame,
        node: &mut Node,
        from: From<'_>,
        again: bool,
        all: bool,
        state: &UiState,
        motion: &mut Motion,
        text: &mut TextSystem,
        write: Write,
        fragments: Option<Vec<Bounds>>,
    ) {
        let u = node.user;
        let Some(mut ex) = self.take_extra(u) else { return };
        let append = match write {
            Write::All => true,
            Write::Changed => false,
            Write::Prefix(end) => usize::try_from(ex.index)
                .ok()
                .is_none_or(|i| i >= end || frame.nodes.get(i).is_none_or(|n| n.id != ex.id)),
        };
        let moved = node.take_moved();
        let ran = node.run();
        let ran_again = ran != ex.ran;
        let recompute = append
            || again
            || all
            || ex.own & need::PLACE != 0
            || moved
            || ran_again
            // A positioned child can move without rerunning this node's
            // layout. Its tracked scroll snapshot still reads that box.
            || (ex.behaviour.scroll.is_some() && node.children.iter().any(Node::moved));
        let mut kids_changed = false;
        let mut text_moved = append;
        if recompute {
            self.visits.placed = self.visits.placed.saturating_add(1);
            let index = if append {
                frame.nodes.len()
            } else {
                usize::try_from(ex.index).unwrap_or(usize::MAX)
            };
            let mut tracker = std::mem::take(&mut ex.place);
            let (probe, marks) = (*self.probe, Rc::clone(&self.marks));
            let boxes = std::mem::take(&mut ex.spare_boxes);
            let span = ex.element.common().and_then(|c| c.span.as_ref()).and_then(|span| {
                if !again
                    && !append
                    && let Some(old) = frame.nodes.get(index)
                    && let Some(geometry) = old.span.as_ref().filter(|s| s.range == span.range)
                {
                    return Some((old.bounds, geometry.clone()));
                }
                span_geometry(frame, from.parent?, span, text, fragments)
            });
            let (mut fresh, kids) = tracker.run(probe, &marks, u, need::PLACE, || {
                crate::TextRef::during_layout(ex.element.common().and_then(|c| c.text_ref), || {
                    self.frame_node(&ex, node, from, index, state, boxes, text, span)
                })
            });
            ex.place = tracker;
            if let (Some(annotations), Some(common)) = (&mut ex.annotations, ex.element.common()) {
                let field = match &ex.content {
                    Pending::Input(input) => Some(input.field),
                    _ => None,
                };
                annotations.place(&mut fresh, common, field, text, self.detached);
            }
            if ex.measures {
                motion.natural(ex.id, fresh.bounds.height);
            }
            let fresh_behaviour = std::mem::take(&mut ex.fresh_behaviour);
            let spans = !ex.behaviour.spans.is_empty();
            match append {
                true => {
                    if let Some(name) = ex.behaviour.semantics.node {
                        frame.refs.attach(name, index);
                    }
                    frame.nodes.push(fresh);
                    frame.behaviour.push(Rc::clone(&ex.behaviour));
                    if ex.behaviour.handlers.window_key.is_some() {
                        frame.window_keys.push(index);
                    }
                    if spans {
                        locate_spans(frame, index, text);
                    }
                }
                false => {
                    let (Some(slot), Some(b)) = (frame.nodes.get_mut(index), frame.behaviour.get_mut(index)) else {
                        self.put_extra(u, ex);
                        return;
                    };
                    debug_assert!(slot.id == fresh.id, "a frame node written in place is another node");
                    let mut changed = false;
                    // Its spans lie where they did unless its text or
                    // where it lies changed: a colour changing finds none.
                    text_moved = !lays_text_alike(slot, &fresh)
                        || match (&slot.text_marks, &fresh.text_marks) {
                            (Some(old), Some(new)) => !Rc::ptr_eq(old, new) && old.actions != new.actions,
                            (Some(marks), None) | (None, Some(marks)) => !marks.actions.is_empty(),
                            (None, None) => false,
                        };
                    let relocate = fresh_behaviour || text_moved;
                    if *slot == fresh {
                        if let Content::Text { boxes, .. } = fresh.content {
                            ex.spare_boxes = boxes;
                        }
                    } else {
                        let repainted = slot.look != fresh.look
                            || slot.content != fresh.content
                            || slot.span != fresh.span
                            || slot.text_marks != fresh.text_marks;
                        frame.changes.log.push(Changed {
                            index: u32::try_from(index).unwrap_or(u32::MAX),
                            before: slot.bounds,
                            repainted,
                        });
                        let old = std::mem::replace(slot, fresh);
                        // What it showed is the node's spare: it writes the
                        // next frame node's there.
                        if let Content::Text { runs, boxes, .. } = old.content {
                            ex.spare_boxes = boxes;
                            if matches!(&ex.content, Pending::Text { runs: now, .. }
                                if !Rc::ptr_eq(now, &runs) && now.len() == runs.len())
                            {
                                keep_spare(&mut ex.spare_runs, runs);
                            }
                        }
                        changed = true;
                    }
                    if fresh_behaviour {
                        if b.semantics.node != ex.behaviour.semantics.node {
                            if let Some(old) = b.semantics.node {
                                frame.refs.detach(old, index);
                            }
                            if let Some(new) = ex.behaviour.semantics.node {
                                frame.refs.attach(new, index);
                            }
                        }
                        let handles = b.scroll.is_some() != ex.behaviour.scroll.is_some();
                        let window_key = ex.behaviour.handlers.window_key.is_some();
                        if b.handlers.window_key.is_some() != window_key {
                            match (frame.window_keys.binary_search(&index), window_key) {
                                (Ok(at), false) => {
                                    frame.window_keys.remove(at);
                                }
                                (Err(at), true) => frame.window_keys.insert(at, index),
                                _ => {}
                            }
                        }
                        *b = Rc::clone(&ex.behaviour);
                        if !changed {
                            frame.changes.log.push(Changed {
                                index: u32::try_from(index).unwrap_or(u32::MAX),
                                before: frame.nodes.get(index).map_or_else(Bounds::default, |n| n.bounds),
                                repainted: false,
                            });
                        }
                        changed = true;
                        if handles {
                            frame.handles = (0..frame.behaviour.len())
                                .filter(|&i| frame.behaviour.get(i).is_some_and(|b| b.scroll.is_some()))
                                .collect();
                        }
                    }
                    if changed && spans && relocate {
                        locate_spans_at(frame, index, text);
                    }
                }
            }
            ex.index = u32::try_from(index).unwrap_or(u32::MAX);
            ex.ran = ran;
            kids_changed = ex.kids != Some(kids);
            ex.kids = Some(kids);
            ex.own &= !need::PLACE;
        }
        let Some(kids) = ex.kids else {
            self.put_extra(u, ex);
            return;
        };
        self.put_extra(u, ex);
        // Out-of-flow boxes below are placed by this node's run, wherever
        // they lie in its subtree: a run places the whole subtree again.
        let all_below = append || all || (ran_again && !node.hoisted().is_empty());
        let from = From {
            parent: Some(&kids),
            origin: from.origin,
            opened: from.opened,
        };
        let mut parts = Vec::new().into_iter();
        if (text_moved || all_below || kids_changed)
            && let Some(parent) = frame.nodes.get(kids.index).filter(|n| n.acting_text)
            && let Content::Text {
                content,
                text: style,
                runs,
                boxes,
            } = &parent.content
        {
            let selecting = text.selecting(
                Paragraph { content, runs, boxes },
                style,
                text_width(style, &parent.content_box),
            );
            parts = node
                .children
                .iter()
                .filter(|c| c.span_overlay)
                .map(|c| {
                    self.extra(c.user)
                        .and_then(|e| e.element.common()?.span.as_ref())
                        .filter(|s| !s.range.is_empty())
                        .map_or_else(Vec::new, |s| selecting(s.range.clone()))
                })
                .collect::<Vec<_>>()
                .into_iter();
        }
        for c in &mut node.children {
            let fragments = if c.span_overlay { parts.next() } else { None };
            let fragments_moved = c.span_overlay && text_moved;
            let go = all_below
                || kids_changed
                || fragments_moved
                || self.extra(c.user).is_some_and(|e| {
                    matches!(write, Write::Prefix(end) if e.frame_end > end || e.frame_end == 0)
                        || (e.own | e.below) & need::PLACE != 0
                        || (ran_again && (c.moved() || c.run() != e.ran))
                });
            if go {
                self.place_node(
                    frame,
                    c,
                    from,
                    kids_changed || fragments_moved,
                    all_below,
                    state,
                    motion,
                    text,
                    write,
                    fragments,
                );
            }
        }
        let end = node
            .children
            .last()
            .and_then(|n| self.extra(n.user))
            .map_or(kids.index.saturating_add(1), |e| e.frame_end);
        if let Some(e) = self.extra_mut(u) {
            e.frame_end = end;
        }
        if !node.children.is_empty() {
            let below = node
                .children
                .iter()
                .fold(0, |b, c| b | self.extra(c.user).map_or(0, |e| e.own | e.below));
            if let Some(e) = self.extra_mut(u) {
                e.below = below;
            }
        }
    }

    /// The frame node `ex` is now, at `index` (where it is or goes), and
    /// what it passes its children; runs a scroll handle's and a measure
    /// handler's hooks.
    #[expect(
        clippy::too_many_arguments,
        reason = "a node, where it goes, and what lays out a field's text"
    )]
    fn frame_node(
        &self,
        ex: &Extra,
        node: &Node,
        from: From<'_>,
        index: usize,
        state: &UiState,
        mut boxes: Vec<InlineSlot>,
        text: &mut TextSystem,
        span: Option<(Bounds, super::frame::FrameSpan)>,
    ) -> (FrameNode, Placed) {
        let l = node.layout();
        let parent = from.parent;
        let opened = from.opened;
        let hidden = parent.is_some_and(|p| p.hidden)
            || node.inline_hidden()
            || span.as_ref().is_some_and(|(_, s)| s.fragments.is_empty());
        let (x, y) = location(parent.and_then(|p| p.rtl_block), ex.style.position, l);
        let (base, above, clip, clip_radius, clip_curve, clipper) = parent
            .map_or((from.origin, (0.0, 0.0), None, Corners::default(), 1.0, None), |p| {
                (p.origin, p.offset, p.clip, p.clip_radius, p.clip_curve, p.clipper)
            });
        let shift = ex.style.transform.offset((l.size.width, l.size.height), opened);
        // Keep the flight recording's origin across retargets. A resting
        // transform contributes its full fractional displacement to layout.
        let (still, moving) = if let Some(c) = ex.curves.as_ref().filter(|_| ex.translating) {
            let origin = c
                .recording_transform(ex.style.transform)
                .offset((l.size.width, l.size.height), opened);
            (
                origin,
                crate::geometry::device_rounded((shift.0 - origin.0, shift.1 - origin.1), state.scale),
            )
        } else {
            (shift, (0.0, 0.0))
        };
        let space = Bounds {
            x: base.0 + x + still.0,
            y: base.1 + y + still.1,
            width: l.size.width,
            height: l.size.height,
        };
        let offset = (above.0 + moving.0, above.1 + moving.1);
        let space = span
            .as_ref()
            .map_or(space, |(bounds, _)| bounds.translated(-offset.0, -offset.1));
        let bounds = Bounds {
            x: space.x + offset.0,
            y: space.y + offset.1,
            ..space
        };
        // A detached tree tells the window's code nothing it laid out.
        if let Some(f) = ex.behaviour.handlers.measured.as_ref().filter(|_| !self.detached) {
            // Run once its tree's lists are filled (`join_lists`), which it
            // may read; what it writes is read again by the pass it asks
            // for, not by this one.
            self.measured_due.with_mut(|d| d.push((Rc::clone(f), bounds)));
        }
        let padding_box = bounds.inset(l.border.top, l.border.right, l.border.bottom, l.border.left);
        let content_box = padding_box.inset(l.padding.top, l.padding.right, l.padding.bottom, l.padding.left);
        let space_content = space
            .inset(l.border.top, l.border.right, l.border.bottom, l.border.left)
            .inset(l.padding.top, l.padding.right, l.padding.bottom, l.padding.left);
        let rtl = ex.text.direction == Direction::Rtl;
        // A paragraph's children are where its lines put them.
        let rtl_block = (ex.style.display == Display::Block && rtl && node.leaf.is_none())
            .then_some(l.size.width - l.padding.right - l.border.right);

        let scrolls = ex.style.overflow_x == Overflow::Scroll || ex.style.overflow_y == Overflow::Scroll;
        let mut scroll: Option<Scroll> = None;
        if scrolls || ex.behaviour.scroll.is_some() {
            // How far the children reach (left, right, down), for scroll
            // limits, and where they lie for a scroll handle.
            let mut e = Reach::default();
            let mut tracked = Vec::new();
            for c in &node.children {
                let Some(ce) = self.extra(c.user) else { continue };
                let cl = c.layout();
                let (cx, cy) = location(rtl_block, ce.style.position, cl);
                e.left = e.left.min(cx - cl.margin.left);
                e.right = e.right.max(cx + cl.size.width + cl.margin.right);
                e.down = e.down.max(cy + cl.size.height + cl.margin.bottom);
                if ex.behaviour.scroll.is_some() {
                    tracked.push(ScrollChild {
                        key: ce.seg().element_key(),
                        bounds: Bounds {
                            x: cx,
                            y: cy,
                            width: cl.size.width,
                            height: cl.size.height,
                        },
                        // Where the walk found it this pass, not where the
                        // pass was built over: a row focus moved to is the
                        // one kept.
                        focus_within: self.focus_below(c.user),
                    });
                }
            }
            scroll = scrolls.then(|| {
                // Offsets run from the inline start: right to left content
                // overflows to the left, and scrolls that way from 0.
                let max = (
                    if rtl {
                        (l.border.left + l.padding.left - e.left).max(0.0)
                    } else {
                        (e.right + l.padding.right + l.border.right - l.size.width).max(0.0)
                    },
                    (e.down + l.padding.bottom + l.border.bottom - l.size.height).max(0.0),
                );
                let id = || ex.id;
                // Exactly ([`crate::compositor::motion`]): the place held,
                // clamped to the range's end on the same grid; its pixels
                // are what is drawn.
                let want = match &ex.behaviour.scroll {
                    Some(h) => h.wanted(),
                    None => state.scroll.get(&id()).copied().unwrap_or_default(),
                };
                let generation = match &ex.behaviour.scroll {
                    Some(h) => h.generation(),
                    None => state.scroll_generation.get(&id()).copied().unwrap_or_default(),
                };
                let end = crate::compositor::motion::units2(max);
                let pos = crate::compositor::motion::clamp2(want, end);
                Scroll {
                    offset: crate::compositor::motion::px2(pos),
                    applied: (0.0, 0.0),
                    max,
                    pos,
                    end,
                    generation,
                    thumb: if ex.style.scrollbar_hidden {
                        Color::TRANSPARENT
                    } else {
                        ex.text.color.opacity(0.25)
                    },
                }
            });
            if let (Some(h), Some(s)) = (&ex.behaviour.scroll, scroll) {
                let laid = ScrollLayout {
                    id: ex.id,
                    path: ex.path.clone(),
                    bounds,
                    padding: Edges {
                        top: l.padding.top,
                        right: l.padding.right,
                        bottom: l.padding.bottom,
                        left: l.padding.left,
                    },
                    offset: s.offset,
                    max: s.max,
                    children: tracked,
                    pos: s.pos,
                    end: s.end,
                };
                if !self.detached {
                    crate::reactive::untracked(|| h.laid_out(laid));
                }
            }
        }
        // A text input scrolls its own content (its text, not children), as
        // a scroll container does: its offset is the window's state, as far
        // as its text reaches past its content box (`field_reach`), with no
        // scrollbar; paint draws its text under the offset, clipped.
        if let Pending::Input(input) = &ex.content
            && input.field.is_alive()
        {
            // A text field's scroll has one owner, its field's view: a text
            // input takes no scroll handle ([`crate::Div::track_scroll`]).
            let edit = &input.shown;
            let focused = ex.focus_id.is_some() && ex.focus_id == state.focused;
            let max = field_reach(text, &edit.text, &ex.text, content_box, input.multiline, focused);
            // Its offset: its handle's (one field shows a handle), clamped:
            // one its text shrank under is written back, so a regrowth does
            // not bring the old one back. An edit asked to show its caret
            // since it last took an ask: it shows it as laid out now (its
            // box and value); the window's own tree, not a cold one, takes
            // it. Placing reads the view: a change of it places the node
            // again (not resolves it).
            let (asked, want, applied, generation) =
                input.field.view.with(|v| (v.reveal, v.pos, v.applied, v.generation));
            // Exactly, as a scroll container's ([`crate::compositor::motion`]).
            let end = crate::compositor::motion::units2(max);
            let mut pos = crate::compositor::motion::clamp2(want, end);
            let reveal = asked != applied
                && ex.annotations.as_deref().and_then(Annotations::mark_write).is_none()
                && self.held.get(&ex.path).is_none_or(|h| h.mark_write.is_none());
            if reveal && !self.detached {
                let t = &ex.text;
                let reveal = (crate::compositor::motion::px2(pos), max);
                let shown = caret_reveal(
                    text,
                    &edit.text,
                    edit.caret,
                    t,
                    content_box,
                    input.multiline,
                    focused,
                    reveal,
                );
                // A reveal that kept it there keeps it exactly.
                if shown != reveal.0 {
                    pos = crate::compositor::motion::clamp2(crate::compositor::motion::units2(shown), end);
                }
            }
            let offset = crate::compositor::motion::px2(pos);
            if (pos != want || reveal) && !self.detached {
                self.fields.with_mut(|fields| {
                    #[cfg(test)]
                    if fields.len() == fields.capacity() {
                        crate::edit::FIELD_GROWS.with(|n| n.set(n.get().saturating_add(1)));
                    }
                    fields.push(FieldSettled {
                        field: input.field,
                        pos,
                        applied: asked,
                    });
                });
            }
            scroll = Some(Scroll {
                offset,
                applied: (0.0, 0.0),
                max,
                pos,
                end,
                // Its view's own: what the UI wrote, each write a new one.
                generation,
                thumb: Color::TRANSPARENT,
            });
        }
        let scrolled = scroll.map_or((0.0, 0.0), |s| crate::geometry::device_snapped(s.offset, state.scale));
        let applied = (if rtl { scrolled.0 } else { -scrolled.0 }, -scrolled.1);
        if let Some(s) = &mut scroll {
            s.applied = applied;
        }
        let (child_clip, child_radius, child_curve, child_clipper) =
            if ex.style.clips() || matches!(ex.content, Pending::Input(_)) {
                let r = ex.style.shape.used(bounds.width, bounds.height);
                let inner = Corners {
                    top_left: (r.top_left - l.border.top.max(l.border.left)).max(0.0),
                    top_right: (r.top_right - l.border.top.max(l.border.right)).max(0.0),
                    bottom_right: (r.bottom_right - l.border.bottom.max(l.border.right)).max(0.0),
                    bottom_left: (r.bottom_left - l.border.bottom.max(l.border.left)).max(0.0),
                };
                (
                    Some(clip.map_or(padding_box, |c| c.intersect(&padding_box))),
                    inner,
                    ex.style.shape.curve(),
                    Some(index),
                )
            } else {
                (clip, clip_radius, clip_curve, clipper)
            };

        let content = match &ex.content {
            Pending::None => Content::None,
            Pending::Text { content, runs } => Content::Text {
                content: Arc::clone(content),
                text: ex.text.clone(),
                runs: Rc::clone(runs),
                boxes: match &node.leaf {
                    Some(Leaf::Text { objects, .. }) if !objects.is_empty() => {
                        boxes.clear();
                        boxes.extend(leaf::slots(objects, node.inline_boxes()));
                        boxes
                    }
                    _ => Vec::new(),
                },
            },
            Pending::Icon { icon, stroke_width } => Content::Icon {
                icon: *icon,
                color: ex.text.color,
                stroke_width: *stroke_width,
            },
            Pending::Figures(shapes) => Content::Figures(shapes.clone()),
            Pending::Drawn(d) => Content::Drawn(d.clone()),
            Pending::Image(source) => Content::Image {
                source: source.clone(),
                radius: ex.style.shape.used(bounds.width, bounds.height),
            },
            Pending::Input(input) => Content::Input {
                edit: input.shown.clone(),
                preedit: input.preedit,
                placeholder: input.placeholder.clone(),
                placeholder_color: input.placeholder_color.unwrap_or(ex.text.color.opacity(0.5)),
                selection_color: input.selection_color.unwrap_or(Color::hex(0x0003_66d6).opacity(0.3)),
                text: ex.text.clone(),
                focused: ex.focus_id.is_some() && ex.focus_id == state.focused,
                multiline: input.multiline,
                mode: input.mode,
            },
        };
        let seg = ex.seg();
        // The test fault (h): a keyed node written at another place.
        #[cfg(test)]
        let seg = if self.faults.misplaced_segment && matches!(seg, crate::geometry::PathSeg::Key(_)) {
            crate::geometry::PathSeg::Index(0)
        } else {
            seg
        };
        let marked_empty = span
            .as_ref()
            .is_some_and(|(_, span)| span.mark.is_some() && span.fragments.is_empty());
        let fresh = FrameNode {
            span: span.map(|(_, s)| s),
            acting_text: ex.paragraph_children.is_some(),
            text_marks: None,
            id: ex.id,
            seg,
            name: ex.name,
            bounds,
            content_box,
            space,
            space_content,
            offset,
            translating: ex.translating,
            moving: ex.curves.as_ref().map(|curves| Moving {
                curves: std::sync::Arc::clone(curves),
                transform: ex.style.transform,
                above,
                opened,
            }),
            clip,
            clip_radius,
            clip_curve,
            clipper,
            layer: ex.layer,
            parent: parent.map(|p| p.index),
            look: Look {
                background: ex.style.background,
                border: ex.style.border_widths,
                border_color: ex.style.border_color,
                border_style: ex.style.border_style,
                shape: ex.style.shape,
                shadows: ex.style.shadows.clone(),
                ring: if node.span_overlay
                    && ex.focus_id.is_some()
                    && ex.focus_id == state.focused
                    && state.focus_visible
                {
                    Some(crate::style::Ring::outline(2.0, ex.text.color))
                } else {
                    ex.style.ring
                },
                decoration: ex.style.decoration.clone(),
                hit_slop: ex.style.hit_slop,
                opacity: ex.opacity,
                invisible: ex.invisible || hidden || ex.dormant || marked_empty,
                dormant: ex.dormant && !ex.invisible && !hidden,
                effects: ex.style.effects.clone(),
                transform: ex.style.transform.painted(bounds, opened),
                // Its effects alone read the colour (`currentColor`): a box
                // without them keeps none, and a provider's colour
                // changing above it repaints only what reads it.
                text: if ex.effects_read_color() {
                    ex.text.clone()
                } else {
                    ex.text.clone().shape()
                },
            },
            content,
            scroll,
        };
        let kids = Placed {
            index,
            origin: (space.x, space.y),
            offset: (offset.0 + applied.0, offset.1 + applied.1),
            clip: child_clip,
            clip_radius: child_radius,
            clip_curve: child_curve,
            clipper: child_clipper,
            rtl_block,
            hidden,
        };
        (fresh, kids)
    }
}

fn span_geometry(
    frame: &Frame,
    parent: &Placed,
    span: &crate::element::SpanNode,
    text: &mut TextSystem,
    fragments: Option<Vec<Bounds>>,
) -> Option<(Bounds, super::frame::FrameSpan)> {
    let mut range = span.range.clone();
    let node = frame.nodes.get(parent.index)?;
    let area = node.content_box;
    let mut fragments = if let Some(mark) = span.mark {
        node.text_marks
            .as_ref()
            .and_then(|m| m.actions.get(&mark))
            .map_or_else(Vec::new, |a| {
                range.clone_from(&a.range);
                a.fragments.clone()
            })
    } else if let Some(fragments) = fragments {
        fragments
    } else if range.is_empty() {
        Vec::new()
    } else {
        let Content::Text {
            content,
            text: style,
            runs,
            boxes,
        } = &node.content
        else {
            return None;
        };
        text.selection(
            Paragraph { content, runs, boxes },
            style,
            text_width(style, &area),
            range.start,
            range.end,
        )
    };
    fragments.retain(|b| !b.is_empty());
    let union = fragments.iter().copied().reduce(|a, b| a.union(&b)).unwrap_or_default();
    for b in &mut fragments {
        *b = b.translated(-union.x, -union.y);
    }
    let bounds = union.translated(
        area.x + parent.offset.0 - node.offset.0,
        area.y + parent.offset.1 - node.offset.1,
    );
    Some((
        bounds,
        super::frame::FrameSpan {
            range,
            mark: span.mark,
            fragments: fragments.into(),
        },
    ))
}

impl FrameNode {
    /// Paint coordinates for an alternate recording of the same window box.
    pub(crate) fn shifted_recording(&self, shift: (f32, f32)) -> Self {
        let mut node = self.clone();
        node.space = node.space.translated(shift.0, shift.1);
        node.space_content = node.space_content.translated(shift.0, shift.1);
        node.offset = (node.offset.0 - shift.0, node.offset.1 - shift.1);
        node
    }
}

/// Frame nodes `a` and `b` lay their text out alike, in the same place:
/// what is drawn differs at most in what only paints.
fn lays_text_alike(a: &FrameNode, b: &FrameNode) -> bool {
    a.content_box == b.content_box
        && match (&a.content, &b.content) {
            (
                Content::Text {
                    content: c0,
                    text: t0,
                    runs: r0,
                    boxes: b0,
                },
                Content::Text {
                    content: c1,
                    text: t1,
                    runs: r1,
                    boxes: b1,
                },
            ) => {
                c0 == c1
                    && ResolvedText::shape(t0.clone()) == ResolvedText::shape(t1.clone())
                    && b0 == b1
                    && (Rc::ptr_eq(r0, r1)
                        || (r0.len() == r1.len()
                            && r0
                                .iter()
                                .zip(r1.iter())
                                .all(|(x, y)| Leaf::measuring_run(x) == Leaf::measuring_run(y))))
            }
            (
                Content::Input {
                    edit: a,
                    text: a_text,
                    focused: a_focused,
                    multiline: a_multiline,
                    ..
                },
                Content::Input {
                    edit: b,
                    text: b_text,
                    focused: b_focused,
                    multiline: b_multiline,
                    ..
                },
            ) => {
                a.same_source(b)
                    && a_focused == b_focused
                    && a_multiline == b_multiline
                    && ResolvedText::shape(a_text.clone()) == ResolvedText::shape(b_text.clone())
            }
            _ => false,
        }
}

/// Find where the pointer-taking spans of frame node `i` lie.
fn locate_spans_at(frame: &mut Frame, i: usize, text: &mut TextSystem) {
    let (Some(node), Some(behaviour)) = (frame.nodes.get(i), frame.behaviour.get_mut(i)) else {
        return;
    };
    if behaviour.spans.is_empty() {
        return;
    }
    let Content::Text {
        content,
        text: t,
        runs,
        boxes,
    } = &node.content
    else {
        return;
    };
    let area = node.content_box;
    let p = Paragraph { content, runs, boxes };
    let selecting = text.selecting(p, t, text_width(t, &area));
    for span in &mut Rc::make_mut(behaviour).spans {
        span.boxes = selecting(span.range.clone())
            .into_iter()
            .map(|b| Bounds {
                x: area.x + b.x,
                y: area.y + b.y,
                ..b
            })
            .collect();
    }
}

/// Find where the pointer-taking spans of the frame node just pushed at `i` lie.
fn locate_spans(frame: &mut Frame, i: usize, text: &mut TextSystem) {
    locate_spans_at(frame, i, text);
}

#[cfg(test)]
mod tests {
    use crate::Signal;
    use crate::app::Scenario;
    use crate::element::div;
    use crate::inspect::OUTSIDE;
    use crate::prelude::*;
    use crate::scroll::ScrollHandle;

    #[test]
    fn pin_measure_scroll_snapshot_follows_a_resized_absolute_child() {
        let height = Signal::new(24.0);
        let scroll = ScrollHandle::new();
        let mut s = Scenario::measuring(
            move || {
                div()
                    .width(300.0)
                    .height(400.0)
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .overflow_y(Overflow::Scroll)
                    .track_scroll(&scroll)
                    .child(div().flex(Flex::NONE).height(600.0))
                    .child(
                        div()
                            .key(1_u64)
                            .named("absolute-child")
                            .position(Position::Absolute)
                            .width(pct(100.0))
                            .left(0.0)
                            .bottom(pct(100.0))
                            .child(div().height(move || height.get())),
                    )
            },
            300,
            400,
            1.0,
        )
        .unwrap();
        s.settle().unwrap();
        s.act("resize the absolute child", || height.set(48.0));
        s.settle().unwrap();
        let frame = s.last();
        let actual = frame.nodes.iter().find(|n| n.name == Some("absolute-child")).unwrap();
        assert_eq!(actual.bounds(OUTSIDE).height, 48.0);
        let snapshot = scroll.layout().unwrap();
        let child = snapshot.children.iter().find(|c| c.key == Some(1_u64)).unwrap();
        assert_eq!(child.bounds.height, 48.0);
        assert_eq!(snapshot.max.1, 200.0);
    }
}
