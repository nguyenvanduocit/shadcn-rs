use std::rc::Rc;
use std::sync::Arc;

use crate::color::Color;
use crate::geometry::Bounds;
use crate::motion::Motion;
use crate::scroll::{ScrollChild, ScrollLayout};
use crate::selection::Highlight;
use crate::style::{Corners, Direction, Edges, Overflow, Position, ResolvedText};
use crate::text::band::{Band, Lines, behind};
use crate::text::handle::{End, Handle};
use crate::text::{InlineSlot, Paragraph, PlacedMarks, RangeGeometry, RangeRect, Run, TextMount, TextSystem};

use super::write::Write;
use super::{
    Changed, Content, Extra, FieldSettled, Frame, FrameNode, LayoutTree, Leaf, Look, Moving, Node, Pending, Scroll,
    UiState, caret_reveal, field_reach, keep_spare, leaf, need, text_width,
};

/// Where a placed node puts its children.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct ChildPlacement {
    /// The node's index in the frame.
    index: usize,
    layer_root: Option<super::Slot>,
    scroller: Option<super::Slot>,
    /// The children's origin in their paint space: the node's box there.
    origin: (f32, f32),
    /// What takes the children's paint space to layout space.
    offset: (f32, f32),
    /// The clip its children paint inside, its corners, and the node that set it.
    clip: Option<Bounds>,
    clip_radius: Corners,
    clip_curve: f32,
    clipper: Option<usize>,
    /// It or an ancestor is an atomic inline its paragraph's clamp or cut
    /// hides ([`engine::Node::inline_hidden`](super::engine::Node::inline_hidden)): its children paint nothing
    /// and take no hit.
    hidden: bool,
}

/// Where a node is placed from: its parent's placing, or the layer's origin.
#[derive(Clone, Copy)]
struct From<'p> {
    parent: Option<&'p ChildPlacement>,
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
        previous: Option<super::Slot>,
    ) {
        let from = From {
            parent: None,
            origin,
            opened,
        };
        let force = write == Write::All || moved;
        super::write::publication_step(|| {
            self.place_node(frame, root, from, force, force, state, motion, text, None, previous);
        });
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
        fragments: Option<Vec<Bounds>>,
        previous: Option<super::Slot>,
    ) {
        // Its children inherit its cause, its siblings their asker's.
        let asker = self.placing;
        let marked = self
            .extra(node.user)
            .filter(|ex| ex.cause_pass == super::engine::attr::pass())
            .map_or(crate::profile::Cause::UNKNOWN, |ex| ex.cause);
        self.placing = [node.marked_cause(), marked, asker]
            .into_iter()
            .find(|c| *c != crate::profile::Cause::UNKNOWN)
            .unwrap_or_else(super::engine::attr::cause_now);
        let scope = super::engine::attr::Placing::enter(node.site, self.placing, node.shape_key, node.row_stamp);
        self.place_node_for(frame, node, from, again, all, state, motion, text, fragments, previous);
        scope.finish(&mut node.shape_key);
        self.placing = asker;
    }

    /// [`Self::place_node`], with the cause it is placed for set
    /// ([`super::LayoutTree::placing`]).
    #[expect(clippy::too_many_arguments, reason = "a node, where it goes and what places it")]
    fn place_node_for(
        &mut self,
        frame: &mut Frame,
        node: &mut Node,
        from: From<'_>,
        again: bool,
        all: bool,
        state: &UiState,
        motion: &mut Motion,
        text: &mut TextSystem,
        fragments: Option<Vec<Bounds>>,
        previous: Option<super::Slot>,
    ) {
        let u = node.user;
        let Some(mut ex) = self.take_extra(u) else { return };
        let old = ex.frame_slot.filter(|&slot| frame.at_address(slot).is_some());
        let append = old.is_none();
        let parent = from.parent.and_then(|p| frame.address(p.index));
        let Ok(address) = frame.set_address(old, parent, previous) else {
            crate::field::fault("frame-slot-exhausted", "slot-table", "layout");
            self.put_extra(u, ex);
            return;
        };
        let index = address.index();
        ex.frame_slot = Some(address);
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
        let mut scroll_only = false;
        let mut measure_due = true;
        if recompute {
            self.visits.placed = self.visits.placed.saturating_add(1);
            let mut tracker = std::mem::take(&mut ex.place);
            let (probe, marks) = (*self.probe, Rc::clone(&self.marks));
            let boxes = std::mem::take(&mut ex.spare_boxes);
            let previous_interest = frame.node(index).and_then(|n| n.scroll.map(|s| s.interest));
            let native_scroll = frame
                .node(index)
                .filter(|old| {
                    !again
                        && !all
                        && !moved
                        && !ran_again
                        && !self.structure
                        && ex.below & (need::PLACE | need::RESOLVE) == 0
                        && ex.behaviour.scroll.is_none()
                        && old.look.text.direction == ex.text.direction
                })
                .and_then(|n| n.scroll);
            let span = ex.element.common().and_then(|c| c.span.as_ref()).and_then(|span| {
                if !again
                    && !append
                    && let Some(old) = frame.node(index)
                    && let Some(geometry) = old.span.as_ref().filter(|s| s.range == span.range)
                {
                    return Some((old.bounds, geometry.clone()));
                }
                span_geometry(frame, from.parent?, span, text, fragments)
            });
            let ((mut fresh, kids), selected) = tracker.run(probe, &marks, u, need::PLACE, || {
                let selected = ex.text_part.as_ref().and_then(crate::selection::TextPart::selected);
                let placed = crate::TextRef::during_layout(ex.element.common().and_then(|c| c.text_ref), || {
                    self.frame_node(
                        &ex,
                        node,
                        from,
                        address,
                        state,
                        boxes,
                        text,
                        span,
                        previous_interest,
                        native_scroll,
                    )
                });
                (placed, selected)
            });
            ex.place = tracker;
            if let (Some(annotations), Some(common)) = (&mut ex.annotations, ex.element.common()) {
                let field = match &ex.content {
                    Pending::Input(input) => Some(input.field),
                    _ => None,
                };
                annotations.place(&mut fresh, common, field, text, self.detached);
            }
            if let Some(selected) = selected {
                highlight(&mut fresh, selected, text);
            }
            if let Pending::Input(input) = &ex.content
                && input.handles
            {
                input_handles(&mut fresh, text);
            }
            if ex.measures {
                motion.natural(ex.id, fresh.bounds.height);
            }
            let placed = super::Placed::new(fresh.bounds, address, fresh.scroller, ex.id);
            let mut sticky = ex.style.sticky;
            if sticky != crate::style::Sticky::default() && ex.style.position == Position::Absolute {
                if !self.detached {
                    crate::field::fault("sticky-absolute", ex.name.unwrap_or("Styled::sticky"), "layout");
                }
                sticky = crate::style::Sticky::default();
            }
            let margin = node.layout().margin;
            let sticky_changed = frame.set_sticky(
                address,
                fresh.scroller,
                sticky,
                crate::style::Edges {
                    top: margin.top,
                    right: margin.right,
                    bottom: margin.bottom,
                    left: margin.left,
                },
            );
            let fresh_behaviour = std::mem::take(&mut ex.fresh_behaviour);
            let spans = !ex.behaviour.spans.is_empty();
            match append {
                true => {
                    frame.insert_node(address, fresh, Rc::clone(&ex.behaviour));
                    if spans {
                        locate_spans(frame, index, text);
                    }
                }
                false => {
                    let Some((slot, behaviour)) = frame.entry_mut(index) else {
                        self.put_extra(u, ex);
                        return;
                    };
                    debug_assert!(slot.id == fresh.id, "a frame node written in place is another node");
                    let mut changed = None;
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
                        // Shows the same, written again for this pass's
                        // cause: what its paint is charged to (ADR-0051 §3.2).
                        if fresh.charged.cause != crate::profile::Cause::UNKNOWN {
                            slot.charged = fresh.charged;
                        }
                        if let Content::Text { boxes, .. } = fresh.content {
                            ex.spare_boxes = boxes;
                        }
                    } else {
                        let repainted = slot.look != fresh.look
                            || slot.content != fresh.content
                            || slot.span != fresh.span
                            || slot.text_marks != fresh.text_marks;
                        let old_scroll = std::mem::replace(&mut slot.scroll, fresh.scroll);
                        if !fresh_behaviour
                            && !sticky_changed
                            && *slot == fresh
                            && let Some((old, next)) = old_scroll.zip(fresh.scroll)
                        {
                            // A jump changes the scroll generation and has
                            // to republish paint state. Its box is still the
                            // same measurement.
                            measure_due = false;
                            scroll_only = old.same_configuration(next);
                        }
                        slot.scroll = old_scroll;
                        let interest_changed = old_scroll.map(|s| s.interest) != fresh.scroll.map(|s| s.interest);
                        #[cfg(test)]
                        if interest_changed && old_scroll.is_some() && fresh.scroll.is_some() {
                            self.visits.interest_moves = self.visits.interest_moves.saturating_add(1);
                        }
                        changed = Some(Changed {
                            index: u32::try_from(index).unwrap_or(u32::MAX),
                            before: slot.bounds,
                            repainted,
                            scroll_only,
                            interest_changed,
                        });
                        if fresh.charged.cause == crate::profile::Cause::UNKNOWN {
                            fresh.charged = slot.charged.clone();
                        }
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
                    }
                    if sticky_changed && changed.is_none() {
                        changed = Some(Changed {
                            index: u32::try_from(index).unwrap_or(u32::MAX),
                            before: slot.bounds,
                            repainted: false,
                            scroll_only: false,
                            interest_changed: false,
                        });
                    }
                    if fresh_behaviour {
                        let old_name = behaviour.semantics.node;
                        let had_scroll = behaviour.scroll;
                        let had_window_key = behaviour.handlers.window_key.is_some();
                        let had_layer_policy = behaviour.handlers.layer.is_some();
                        *behaviour = Rc::clone(&ex.behaviour);
                        if changed.is_none() {
                            changed = Some(Changed {
                                index: u32::try_from(index).unwrap_or(u32::MAX),
                                before: slot.bounds,
                                repainted: false,
                                scroll_only: false,
                                interest_changed: false,
                            });
                        }
                        if old_name != ex.behaviour.semantics.node {
                            if let Some(old) = old_name {
                                frame.refs.detach(old, address);
                            }
                            if let Some(new) = ex.behaviour.semantics.node {
                                frame.refs.attach(new, address);
                            }
                        }
                        let window_key = ex.behaviour.handlers.window_key.is_some();
                        let scroll = ex.behaviour.scroll;
                        frame.change_subscriptions(
                            address,
                            (had_window_key != window_key).then_some(window_key),
                            (had_scroll != scroll).then_some(scroll.is_some()),
                        );
                        let layer_policy = ex.behaviour.handlers.layer.is_some();
                        if had_layer_policy != layer_policy {
                            frame.track_layer_policy(address, layer_policy);
                        }
                    }
                    if let Some(change) = changed {
                        frame.changed(change);
                        if spans && relocate {
                            locate_spans_at(frame, index, text);
                        }
                    }
                }
            }
            if measure_due
                && !self.detached
                && let Some(f) = &ex.behaviour.handlers.measured
            {
                self.measured_due.with_mut(|d| d.push((Rc::clone(f), placed)));
            }
            ex.ran = ran;
            kids_changed = ex.kids != Some(kids);
            ex.kids = Some(kids);
            ex.own &= !need::PLACE;
        }
        if scroll_only
            && !kids_changed
            && !all
            && !ran_again
            && !self.structure
            && ex.below & (need::PLACE | need::RESOLVE) == 0
        {
            self.put_extra(u, ex);
            return;
        }
        let Some(kids) = ex.kids else {
            self.put_extra(u, ex);
            return;
        };
        self.put_extra(u, ex);
        // An out-of-flow box deeper than this node's children is placed by
        // this node's run, and no node between says so: a run places the
        // whole subtree again. An out-of-flow child is seen to have moved
        // as any child is, below.
        let all_below = append || all || (ran_again && node.hoists_from_below());
        let from = From {
            parent: Some(&kids),
            origin: from.origin,
            opened: from.opened,
        };
        let mut parts = Vec::new().into_iter();
        if (text_moved || all_below || kids_changed)
            && let Some(parent) = frame.node(kids.index).filter(|n| n.acting_text)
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
        let mut previous = None;
        for c in &mut node.children {
            let fragments = if c.span_overlay { parts.next() } else { None };
            let fragments_moved = c.span_overlay && text_moved;
            let go = all_below
                || kids_changed
                || fragments_moved
                || self.extra(c.user).is_some_and(|e| {
                    e.frame_slot.is_none_or(|slot| !frame.follows(slot, address, previous))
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
                    fragments,
                    previous,
                );
            }
            previous = self.extra(c.user).and_then(|e| e.frame_slot).or(previous);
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
        address: super::Slot,
        state: &UiState,
        mut boxes: Vec<InlineSlot>,
        text: &mut TextSystem,
        span: Option<(Bounds, super::frame::FrameSpan)>,
        previous_interest: Option<Bounds>,
        native_scroll: Option<Scroll>,
    ) -> (FrameNode, ChildPlacement) {
        let index = address.index();
        let l = node.layout();
        let parent = from.parent;
        let opened = from.opened;
        let hidden = parent.is_some_and(|p| p.hidden)
            || node.inline_hidden()
            || span.as_ref().is_some_and(|(_, s)| s.fragments.is_empty());
        let (x, y) = (l.location.x, l.location.y);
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
        let padding_box = bounds.inset(l.border.top, l.border.right, l.border.bottom, l.border.left);
        let content_box = padding_box.inset(l.padding.top, l.padding.right, l.padding.bottom, l.padding.left);
        let space_content = space
            .inset(l.border.top, l.border.right, l.border.bottom, l.border.left)
            .inset(l.padding.top, l.padding.right, l.padding.bottom, l.padding.left);
        let rtl = ex.text.direction == Direction::Rtl;

        let user_scroll = Scroll::user_axes(node.style.overflow);
        let tracked_hidden = ex.behaviour.scroll.is_some()
            && (ex.style.overflow_x == Overflow::Hidden || ex.style.overflow_y == Overflow::Hidden);
        let scrolls =
            ex.style.overflow_x == Overflow::Scroll || ex.style.overflow_y == Overflow::Scroll || tracked_hidden;
        let mut scroll: Option<Scroll> = None;
        if let Some(mut last) = native_scroll.filter(|_| scrolls) {
            use crate::compositor::motion;
            let wanted = state.scroll.get(&ex.id).copied().unwrap_or_default();
            last.pos = last.program_range().clamp(wanted);
            last.input = super::frame::ScrollInput::new(user_scroll, last.built_y());
            last.offset = motion::px2(last.pos);
            last.generation = state.scroll_generation.get(&ex.id).copied().unwrap_or_default();
            last.thumb = if ex.style.scrollbar_hidden {
                Color::TRANSPARENT
            } else {
                ex.text.color.opacity(0.25)
            };
            scroll = Some(last);
        } else if scrolls || ex.behaviour.scroll.is_some() {
            let list = ex
                .behaviour
                .scroll_built
                .as_deref()
                .and_then(|b| b.downcast_ref::<crate::list::virtual_list::Windowed>());
            let mut reading_moved = false;
            // Where the children lie, for a scroll handle and a list's
            // first row; the range is the engine's (below).
            let mut tracked = Vec::new();
            let mut first_list_row = None;
            let walk = ex.behaviour.scroll.is_some() || node.list_origin.is_some();
            for c in if walk { node.children.as_slice() } else { &[] } {
                let Some(ce) = self.extra(c.user) else { continue };
                let cl = c.layout();
                let (cx, cy) = (cl.location.x, cl.location.y);
                if node.list_origin.is_some() && !matches!(c.item.slot, super::engine::Slot::Overlay(_)) {
                    first_list_row.get_or_insert(cy);
                }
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
                // The range is how far its scrollable overflow reaches past
                // its padding box (CSS Overflow 3 §2.2): the engine's own
                // rect, which holds its descendants' overflow and its in-flow
                // children's margin boxes padded at the end (ADR-0042, as
                // Blink's `ScrollableOverflowCalculator`). Its x runs from the
                // inline start: right to left content reaches to the left,
                // and scrolls that way from 0. A reversed flex axis starts
                // at the opposite edge and has negative logical offsets.
                let own = l.scrollable_overflow_rect;
                let client_width = (padding_box.width - l.scrollbar_size.width).max(0.0);
                let client_height = (padding_box.height - l.scrollbar_size.height).max(0.0);
                let built_bottom = own.bottom - client_height;
                let (reverse_x, reverse_y) = node.scroll_reversed();
                let max = (
                    if reverse_x { -own.left } else { own.right - client_width }.max(0.0),
                    if reverse_y { -own.top } else { built_bottom }.max(0.0),
                );
                let id = || ex.id;
                // Exactly ([`crate::compositor::motion`]): the place held,
                // clamped to the range's end on the same grid; its pixels
                // are what is drawn.
                use crate::compositor::{motion, scroll_within_built};
                let mut start = (0, 0);
                let mut end = motion::units2(max);
                if reverse_x {
                    start.0 = end.0.saturating_neg();
                    end.0 = 0;
                }
                if reverse_y {
                    start.1 = end.1.saturating_neg();
                    end.1 = 0;
                }
                let built_y = list.map(|list| {
                    let (head, tail) = list.outside_motion_units();
                    let first = first_list_row.map_or(0, |y| motion::units(y - l.padding.top - l.border.top));
                    start.1 = first.saturating_sub(head);
                    let first = first.max(0);
                    let last = end.1.max(first);
                    end.1 = motion::units(built_bottom).saturating_add(tail).max(last);
                    (first, last)
                });
                let mut want = match &ex.behaviour.scroll {
                    Some(h) => h.wanted_for_end(end.1),
                    None => state.scroll.get(&id()).copied().unwrap_or_default(),
                };
                if let Some(h) = ex.behaviour.scroll.as_ref().filter(|_| list.is_some_and(|l| l.rests()))
                    && let Some(now) = h.reading().now(self, node, l.size.width, want)
                {
                    reading_moved = true;
                    want = now;
                }
                let pos = motion::Range { start, end }.clamp(want);
                let generation = match &ex.behaviour.scroll {
                    Some(h) => h.generation_at(pos),
                    None => state.scroll_generation.get(&id()).copied().unwrap_or_default(),
                };
                Scroll {
                    input: super::frame::ScrollInput::new(user_scroll, built_y),
                    interest: Bounds::default(),
                    offset: motion::px2(scroll_within_built(pos, built_y)),
                    applied: (0.0, 0.0),
                    max: if built_y.is_some() { motion::px2(end) } else { max },
                    pos,
                    start,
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
                let range = s.program_range();
                let laid = ScrollLayout {
                    scale: state.scale,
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
                    start: range.start,
                    end: range.end,
                    reading_moved,
                };
                if !self.detached {
                    if list.is_some() {
                        let top = crate::compositor::motion::px2(s.pos).1 + l.padding.top;
                        h.set_reading(super::reading::note(self, node, l.size.width, s.pos, top));
                    }
                    let _publication = crate::profile::wire::enter(ex.site, self.placing);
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
            // A leaving copy follows the offset within its own reach and
            // writes none back: the field that shows the handle does.
            let shows_handle = ex.behaviour.field.is_some();
            let reveal = shows_handle
                && asked != applied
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
            if shows_handle && (pos != want || reveal) && !self.detached {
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
                input: super::frame::ScrollInput::Ordinary(
                    if ex.style.overflow_x == Overflow::Visible && ex.style.overflow_y == Overflow::Visible {
                        (true, input.multiline)
                    } else {
                        user_scroll
                    },
                ),
                interest: Bounds::default(),
                offset,
                applied: (0.0, 0.0),
                max,
                pos,
                start: (0, 0),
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
            let viewport = padding_box.translated(-applied.0, -applied.1);
            // The list already budgeted and built these rows for motion
            // before the next commit. The recording has to cover their
            // whole displayed range even at the edge of an old band.
            let needed = s.built_y().map_or(viewport, |(first, last)| {
                use crate::compositor::motion::px;
                let snap = |pos| crate::geometry::device_snapped((0.0, px(pos)), state.scale).1;
                let x = -applied.0;
                padding_box
                    .translated(x, snap(first))
                    .union(&padding_box.translated(x, snap(last)))
            });
            s.interest = previous_interest
                .filter(|interest| interest.holds(&needed))
                .unwrap_or_else(|| viewport.outset(crate::paint::CULL_MARGIN).union(&needed));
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
                    scroll
                        .is_none()
                        .then(|| clip.map_or(padding_box, |c| c.intersect(&padding_box))),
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
            Pending::Input(input) => {
                let focused = ex.focus_id.is_some() && ex.focus_id == state.focused;
                // Read only where it shows: a window losing the focus places
                // no other input again.
                let active = !(focused && input.shown.has_selection()) || crate::interact::window_active();
                Content::Input {
                    edit: input.shown.clone(),
                    preedit: input.preedit,
                    placeholder: input.placeholder.clone(),
                    placeholder_color: input.placeholder_color.unwrap_or(ex.text.color.opacity(0.5)),
                    selection_color: behind(input.selection_color, ex.text.color, active),
                    line_colors: input.line_colors.clone(),
                    text: ex.text.clone(),
                    focused,
                    multiline: input.multiline,
                    mode: input.mode,
                }
            }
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
            slides: ex.curves.as_ref().is_some_and(|curves| curves.slides()),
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
            layer_root: parent.map_or((ex.layer != 0).then_some(address), |p| p.layer_root),
            scroller: parent.and_then(|p| p.scroller),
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
            row_stamp: node.row_stamp,
            charged: super::frame::Charged {
                site: ex.site,
                cause: self.placing,
                recorded_in: Default::default(),
            },
        };
        let kids = ChildPlacement {
            index,
            layer_root: fresh.layer_root,
            scroller: scroll.map(|_| address).or(fresh.scroller),
            origin: (space.x, space.y),
            offset,
            clip: child_clip,
            clip_radius: child_radius,
            clip_curve: child_curve,
            clipper: child_clipper,
            hidden,
        };
        (fresh, kids)
    }
}

/// Paint the part of a paragraph that is selected, under its other marks, and
/// the handles of the selection's ends that lie in it.
fn highlight(node: &mut FrameNode, Highlight { shows, color, active }: Highlight, text: &mut TextSystem) {
    let Some(input) = TextGeometryInput::new(node, text) else {
        return;
    };
    let band = shows.band.unwrap_or_default();
    let Band { from, to, .. } = band;
    // The geometry counts bytes without the paragraph's inline objects.
    let readable = |at: usize| {
        let objects = input.boxes.iter().filter(|b| b.at < at).count();
        at.saturating_sub(objects.saturating_mul(crate::text::OBJECT.len_utf8()))
    };
    let geometry = input.geometry(text);
    let mut rects = match shows.band {
        Some(_) => geometry.rects(readable(from)..readable(to)),
        None => Vec::new(),
    };
    let ends = [(End::First, shows.first), (End::Last, shows.last)];
    let ends: Vec<(End, Bounds)> = ends
        .into_iter()
        .filter_map(|(end, at)| {
            let at = readable(at?);
            // Beside what is selected; alone where that is in other texts.
            let place = if from < to {
                end_of(&rects, end)?
            } else {
                side(geometry.rects(at..at).first()?, false)
            };
            Some((end, place))
        })
        .collect();
    band.fill(
        rects.iter_mut().map(|r| &mut r.bounds),
        Lines {
            width: node.content_box.width,
            height: node.content_box.height,
            rtl: input.text.direction == Direction::Rtl,
        },
    );
    let fill = match &node.content {
        Content::Text { text, .. } => Some(behind(color, text.color, active)),
        _ => None,
    };
    let mut marks = node.text_marks.as_deref().cloned().unwrap_or_default();
    marks.fragments.splice(
        0..0,
        rects
            .into_iter()
            .map(|rect| crate::text::MarkFragment { rect, fill, line: None }),
    );
    marks.sort_by_line();
    marks.selected = (from < to).then_some((from, to));
    if let Some(fill) = fill {
        let color = Color { a: 1.0, ..fill };
        marks.handles = ends.into_iter().map(|(end, at)| Handle { end, at, color }).collect();
    }
    node.text_marks = Some(Rc::new(marks));
}

/// The side of `r` its text starts at, or ends at (`after`): no width.
fn side(r: &RangeRect, after: bool) -> Bounds {
    let x = if after == r.rtl { r.bounds.x } else { r.bounds.right() };
    Bounds {
        x,
        width: 0.0,
        ..r.bounds
    }
}

/// Where `end` of what `rects` cover, in reading order, lies.
fn end_of(rects: &[RangeRect], end: End) -> Option<Bounds> {
    match end {
        End::First => rects.first().map(|r| side(r, false)),
        End::Last => rects.last().map(|r| side(r, true)),
    }
}

/// Place the handles of what a finger selected in the input that has the
/// focus, where its text is scrolled to: none for an end scrolled out of the
/// input's box.
fn input_handles(node: &mut FrameNode, text: &mut TextSystem) {
    let Content::Input {
        edit,
        selection_color,
        focused: true,
        ..
    } = &node.content
    else {
        return;
    };
    let color = Color {
        a: 1.0,
        ..*selection_color
    };
    let (from, to) = edit.selection();
    let Some(input) = TextGeometryInput::new(node, text).filter(|_| from < to) else {
        return;
    };
    let rects = input.geometry(text).rects(from..to);
    let (dx, dy) = node.scroll.map_or((0.0, 0.0), |s| s.applied);
    let field = crate::clip::clip_box(node).translated(-node.content_box.x, -node.content_box.y);
    let handles = [End::First, End::Last]
        .into_iter()
        .filter_map(|end| {
            let at = end_of(&rects, end)?.translated(dx, dy);
            let middle = at.y + at.height / 2.0;
            let seen = (field.x..=field.right()).contains(&at.x) && (field.y..=field.bottom()).contains(&middle);
            seen.then_some(Handle { end, at, color })
        })
        .collect();
    let mut marks = node.text_marks.as_deref().cloned().unwrap_or_default();
    marks.handles = handles;
    node.text_marks = Some(Rc::new(marks));
}

fn span_geometry(
    frame: &Frame,
    parent: &ChildPlacement,
    span: &crate::element::SpanNode,
    text: &mut TextSystem,
    fragments: Option<Vec<Bounds>>,
) -> Option<(Bounds, super::frame::FrameSpan)> {
    let mut range = span.range.clone();
    let node = frame.node(parent.index)?;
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
    let Some((node, behaviour)) = frame.split_entry(i) else {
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
    fn scroll_inflow_publishes_hidden_axis_range_and_user_permission() {
        let mut scene = Scenario::measuring(
            || {
                div()
                    .width(200.)
                    .height(100.)
                    .overflow_x(Overflow::Hidden)
                    .overflow_y(Overflow::Scroll)
                    .child(div().width(100.).height(300.).child(div().width(500.).height(20.)))
            },
            200,
            100,
            1.,
        )
        .unwrap();
        scene.settle().unwrap();
        let scroll = scene.last().walk().find_map(|n| n.scroll(OUTSIDE)).unwrap();
        assert_eq!(scroll.max, (300., 200.));
        assert_eq!(scroll.user_scroll(), (false, true));
    }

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
        let actual = frame.walk().find(|n| n.name == Some("absolute-child")).unwrap();
        assert_eq!(actual.bounds(OUTSIDE).height, 48.0);
        let snapshot = scroll.layout().unwrap();
        let child = snapshot.children.iter().find(|c| c.key == Some(1_u64)).unwrap();
        assert_eq!(child.bounds.height, 48.0);
        assert_eq!(snapshot.max.1, 200.0);
    }
}
