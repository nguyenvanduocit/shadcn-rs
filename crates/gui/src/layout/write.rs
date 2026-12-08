use taffy::AvailableSpace;

use crate::element::{Element, Positioning};
use crate::geometry::Bounds;
use crate::motion::Motion;
use crate::style::Display;
use crate::text::TextSystem;

use super::layers::frame_bounds_by_key;
use super::{
    Before, Frame, Inherit, Layer, LayerMemo, LayerTodo, LayoutTree, Len, NO_SLOT, Pass, Stats, UiState, Visits,
    engine, leaf, need, set_style,
};

/// How a pass writes a layer's part of the frame: every node pushed anew
/// (nodes came, went or moved), or in place, only nodes that changed.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Write {
    All,
    Changed,
    /// Keep earlier frame entries in place, append the rebuilt suffix.
    Prefix(usize),
}

#[cfg(test)]
crate::engine::engine_local! {
    [Fresh] static LIVE_PASSES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
#[test]
fn presence_bound_no_exit_passes() -> Result<(), crate::ScenarioError> {
    use crate::prelude::*;
    for count in [1, 64] {
        let measure = |bound| -> Result<u64, crate::ScenarioError> {
            let shown = crate::Signal::new(true);
            let mut scene = crate::Scenario::measuring(
                move || {
                    crate::div()
                        .child(crate::component::each(
                            move || if shown.get() { (0..count).collect() } else { Vec::new() },
                            |k| *k,
                            move |_| {
                                if bound {
                                    crate::div().height(|| 4.0)
                                } else {
                                    crate::div().height(4.0)
                                }
                            },
                        ))
                        .into_element()
                },
                100,
                300,
                1.0,
            )?;
            scene.play_motion();
            scene.settle()?;
            let before = LIVE_PASSES.get();
            scene.act("clear", || shown.set(false));
            scene.frame("clear")?;
            Ok(LIVE_PASSES.get().saturating_sub(before))
        };
        let fixed = measure(false)?;
        let bound = measure(true)?;
        assert!(
            bound <= fixed.saturating_add(1),
            "removing {count} rows took {bound} passes with bindings and {fixed} with fixed heights"
        );
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn exit_visibility_queries_only_nominated_roots() {
    use crate::element::IntoElement;
    use crate::styled::Styled;
    use crate::{Div, Scope, div};

    fn checks(unrelated: usize) -> (usize, usize) {
        let scope = Scope::detached();
        let owner = scope.id().owner_id();
        let stamped = |node: Div| {
            let mut element = node.into_element();
            if let Some(common) = element.common_mut() {
                common.exit_root = Some(owner);
            }
            element
        };
        let shown = stamped(div().size(10.0));
        let others: Vec<_> = (0..unrelated).map(|_| div().size(1.0).into_element()).collect();
        let tree_for = |hidden_width| {
            div()
                .child(shown.clone())
                .child(stamped(div().display(Display::None).width(hidden_width)))
                .children(others.iter().cloned())
                .into_element()
        };
        let mut tree = LayoutTree::new();
        let mut motion = Motion::default();
        let mut text = TextSystem::default();
        let state = UiState::default();
        let first = tree_for(10.0);
        tree.layout(&first, 400.0, 300.0, &state, &mut motion, &mut text);
        tree.layout(&first, 400.0, 300.0, &state, &mut motion, &mut text);
        let idle = tree.exit_checks;
        tree.layout(&tree_for(20.0), 400.0, 300.0, &state, &mut motion, &mut text);
        let quiet = tree.exit_checks;
        assert_eq!(tree.exit_roots.get(&owner).map(foldhash::HashSet::len), Some(2));
        scope.dispose();
        (idle, quiet)
    }

    for unrelated in [0, 1_000] {
        let (idle, quiet) = checks(unrelated);
        assert_eq!(idle, 0, "a clean pass asks nothing");
        assert!((1..=2).contains(&quiet), "only this owner's two roots can be visited");
    }
}

impl LayoutTree {
    fn tab_target(&mut self, layer: &LayerTodo, root: u32) -> Option<crate::NodeRef> {
        use crate::element::TabTarget;
        let (owner, read) = match &layer.deferred.tab_after {
            TabTarget::Fixed(name) => {
                self.extra_mut(root)?.tab_binding = None;
                return *name;
            }
            TabTarget::Bound { owner, read } => (owner, read),
        };
        if let Some(held) = self.held.get(&layer.path).and_then(|h| h.tab_after) {
            return held;
        }
        let probe = *self.probe;
        let marks = std::rc::Rc::clone(&self.marks);
        let ex = self.extra_mut(root)?;
        let hold = |o| crate::engine::hold(crate::engine::Site::Binding, o);
        match hold(*owner).or_else(|| hold(ex.element.common().and_then(|c| c.held_by))) {
            Some(crate::engine::Hold::Gone) => {
                ex.tab_binding = None;
                None
            }
            Some(_) => ex.tab_binding.as_mut().and_then(|b| b.hold()).flatten(),
            None => crate::reactive::run_owned(*owner, || {
                super::binding::TabBinding::evaluate(&mut ex.tab_binding, read, probe, &marks, root, need::PLACE)
            })
            .flatten(),
        }
    }

    /// Lay `root` out in a `width`×`height` window: patch the tree from it
    /// along the paths that lead to what changed, lay out what changed, and
    /// write the frame's nodes that changed (all of them when nodes came,
    /// went or moved).
    ///
    /// A pass that panics (a binding's closure, a measure) keeps every node
    /// it retains (ADR-0026, "As built (K4e)": no node is left homeless as
    /// the pass unwinds), repairs what the unwind dropped, and has the next
    /// pass resolve every node again (`Self::repair`): identity survives
    /// the panic, and no tracker of a node gone stays subscribed.
    pub fn layout(
        &mut self,
        root: &Element,
        width: f32,
        height: f32,
        state: &UiState,
        motion: &mut Motion,
        text: &mut TextSystem,
    ) -> &Frame {
        #[cfg(test)]
        if !self.detached && !crate::reactive::is_cold() {
            LIVE_PASSES.set(LIVE_PASSES.get().saturating_add(1));
        }
        // The referee sees every pass's elements, a pass inside a frame too
        // (it judges only the frame): what one pass removed is gone.
        #[cfg(debug_assertions)]
        let had_bound = self
            .referee
            .as_deref()
            .is_some_and(super::referee::Referee::has_bound_spans);
        #[cfg(debug_assertions)]
        if let Some(r) = self.referee.as_deref_mut() {
            r.observe(root);
        }
        if let Err(failed) = crate::engine::attempt(|| self.pass(root, width, height, state, motion, text)) {
            self.recover(motion);
            failed.go_on();
        }
        #[cfg(debug_assertions)]
        if let Some(r) = self.referee.as_deref_mut()
            && (had_bound || r.has_bound_spans())
        {
            r.observe(root);
        }
        if !self.exit_nominees.is_empty() {
            self.report_exit_visibility();
        }
        &self.frame
    }

    /// A successful pass can see roots a quiet patch skipped, and roots
    /// placed only after normal layout in the deferred layer loop.
    fn report_exit_visibility(&mut self) {
        let mut nominees = std::mem::take(&mut self.exit_nominees);
        #[cfg(test)]
        let mut checks = 0_usize;
        for owner in nominees.drain() {
            let duration = self.exit_roots.get(&owner).and_then(|roots| {
                roots
                    .iter()
                    .filter_map(|&slot| {
                        #[cfg(test)]
                        {
                            checks = checks.saturating_add(1);
                        }
                        self.resolved_exit_duration(slot)
                    })
                    .max()
            });
            crate::component::leaving_until(owner, duration);
        }
        self.exit_nominees = nominees;
        #[cfg(test)]
        {
            self.exit_checks = checks;
        }
    }

    /// Each placed subtree is a contiguous frame range, plus its deferred layers.
    fn resolved_exit_duration(&self, slot: u32) -> Option<u64> {
        let start = self.placed_at(&self.frame, slot)?;
        let end = self.extra(slot)?.frame_end;
        let mut duration = None;
        for node in self.frame.nodes.get(start..end)? {
            let ex = self.by_id.get(&node.id).and_then(|&(u, _)| self.extra(u))?;
            let style = ex
                .style_binding
                .as_deref()
                .and_then(super::binding::StyleBinding::resolved)
                .or_else(|| ex.element.common().map(|c| &c.style));
            let own = style
                .and_then(|s| s.motion.as_deref())
                .and_then(|m| m.exit_end(0))
                .filter(|&d| d > 0);
            duration = duration.max(own);
            for layer in ex.layers.iter().filter_map(|l| l.node.as_ref()) {
                duration = duration.max(self.resolved_exit_duration(layer.user));
            }
        }
        duration
    }

    /// After a pass that panicked: what it released left the tree, as
    /// `motion` is told; every node retained stays, repaired; what the pass
    /// was doing (marks, fields, lists, the frame) starts over.
    fn recover(&mut self, motion: &mut Motion) {
        let released = std::mem::take(&mut self.released);
        motion.left(&released, &|_| false);
        self.repair();
        // Repair forgets each extra's last declaration, so the next
        // patch rebuilds the sparse index from its stamped roots.
        self.row_nominees.clear();
        self.row_targets.clear();
        self.retired_rows.clear();
        self.exit_roots.clear();
        self.exit_nominees.clear();
        self.focused_slots.clear();
        self.focused = None;
        self.carried.clear();
        self.mounting.clear();
        self.joining.clear();
        self.marks.try_with_mut(Vec::clear);
        self.measured_due.try_with_mut(Vec::clear);
        self.fields.try_with_mut(Vec::clear);
        self.motion_seen = 0;
        self.frame = Frame::default();
        self.seen = None;
        self.structure = true;
        self.size = (-1.0, -1.0);
        self.layer_ids.clear();
        leaf::end_pass();
    }

    #[expect(
        clippy::too_many_lines,
        reason = "one pass: the window's tree, then each layer in order"
    )]
    fn pass(
        &mut self,
        root: &Element,
        width: f32,
        height: f32,
        state: &UiState,
        motion: &mut Motion,
        text: &mut TextSystem,
    ) {
        let viewport = Bounds {
            x: 0.0,
            y: 0.0,
            width,
            height,
        };
        self.lists.begin_pass();
        self.passes = self.passes.wrapping_add(1);
        self.stats = Stats::default();
        self.visits = Visits::default();
        #[cfg(test)]
        {
            self.exit_checks = 0;
        }
        self.take_marks(state);
        if motion.generation() != self.motion_seen {
            // What runs changed for every node at once: each is sampled again.
            self.motion_seen = motion.generation();
            let ids: Vec<crate::geometry::NodeId> = motion.kept().map(|(id, _)| id).collect();
            for id in ids {
                self.mark_id(id, need::RESOLVE);
            }
        }
        let mut frame = std::mem::take(&mut self.frame);
        frame.viewport = viewport;
        frame.scale = state.scale;
        // The queue the last pass emptied, for its memory: what a pass that
        // stopped part-way left in it is no layer of this one.
        let mut todo = std::mem::take(&mut self.layer_todo);
        todo.clear();
        let inherit = Inherit::root();
        // The window root's place is its own segment, derived each pass
        // (D046, rule 2): a key changed is another root.
        let seg = root.seg(0);
        if self.root_path.0.last() != Some(&seg) {
            self.root_path = crate::geometry::NodePath::new([seg].into());
        }
        let path = self.root_path.clone();
        let resized = self.size != (width, height);
        self.size = (width, height);
        let structure_before = std::mem::replace(&mut self.structure, false);
        self.relocation_from = None;
        // The root, out of its slot while it is patched and placed, and put
        // back whatever happens: a panic leaves it retained.
        let mut slot = self.root.take();
        let laid = crate::engine::attempt(|| {
            let shown = self
                .renew(
                    &mut Pass {
                        state,
                        motion: &mut *motion,
                        todo: &mut todo,
                    },
                    &mut slot,
                    root,
                    &path,
                    &inherit,
                    0,
                    NO_SLOT,
                )
                .is_some();
            // Patched: where the walk found focus, for placing it.
            self.find_focus(state);
            let mut write = if std::mem::take(&mut self.structure) || structure_before || frame.nodes.is_empty() {
                Write::All
            } else {
                Write::Changed
            };
            // A pass that rebuilds starts from the frame as it was, for
            // what the frame report says changed.
            let mut rebuilt_from: Option<usize> = None;
            let mut root_inherit = inherit.clone();
            match slot.as_mut().filter(|_| shown) {
                Some(node) => {
                    // The root fills the window.
                    let base = self.extra(node.user).and_then(|e| e.base.as_deref());
                    let window = taffy::Size {
                        width: Len::Px(width),
                        height: Len::Px(height),
                    };
                    // Resolved again, it holds its own size, not the window's.
                    let stale = resized
                        || node.style.size != window
                        || base.is_some_and(|b| {
                            let mut s = node.style.clone();
                            s.size = b.size;
                            *b != s
                        });
                    if stale || write == Write::All {
                        let mut s = base.cloned().unwrap_or_default();
                        s.size = window;
                        set_style(node, s);
                    }
                    self.stats.add(node.compute_root(
                        taffy::Size {
                            width: AvailableSpace::Definite(width),
                            height: AvailableSpace::Definite(height),
                        },
                        text,
                        self.schedule,
                    ));
                    if let Some(e) = self.extra(node.user) {
                        root_inherit = Inherit {
                            text: e.text.clone(),
                            invisible: e.invisible,
                            dormant: e.dormant,
                            inert: false,
                            passes: false,
                            disabled: false,
                            block: e.style.display == Display::Block,
                        };
                    }
                    if write == Write::All {
                        rebuilt_from = Some(0);
                        Self::rebuild_from(&mut frame, 0);
                    } else if let Some(start) = self.relocation_from.take() {
                        let start = start.min(frame.layers.first().map_or(frame.nodes.len(), |l| l.root));
                        rebuilt_from = Some(start);
                        Self::rebuild_from(&mut frame, start);
                        write = Write::Prefix(start);
                    }
                    self.place(&mut frame, node, (0.0, 0.0), None, false, state, motion, text, write);
                    if matches!(write, Write::Prefix(_)) {
                        write = Write::All;
                    }
                    self.join_lists(&frame);
                }
                // None, or hidden (retained offstage): the frame is empty.
                None if !frame.nodes.is_empty() => {
                    rebuilt_from = Some(0);
                    Self::rebuild_from(&mut frame, 0);
                    write = Write::All;
                }
                None => {}
            }
            (write, rebuilt_from, root_inherit)
        });
        self.root = slot;
        let (mut write, mut rebuilt_from, root_inherit) = match laid {
            Ok(laid) => laid,
            Err(failed) => failed.go_on(),
        };

        let mut layer = 0_usize;
        let mut placed = std::mem::take(&mut self.layer_ids_now);
        placed.clear();
        let carried = std::mem::take(&mut self.carried);
        // Layers paint in the order they opened, as portals appended to
        // `<body>` do (ADR-0024): of those declared, the one open longest
        // goes next, then the new ones in the order they were found. A
        // nested layer opens after the layer it is in, so it comes later.
        while let Some(t) = self.take_oldest(&mut todo, &carried) {
            // The layer, out of its declaring node while it is laid out, and
            // put back whatever happens.
            let Some(h) = self.extra_mut(t.declarer).and_then(|e| e.layers.get_mut(t.held)) else {
                continue;
            };
            h.unbuilt = None;
            let (mut slot, memo, opened, placement) = (h.node.take(), h.memo.take(), h.opened, h.placement);
            let opened = if opened == 0 {
                self.carried_opened(&t, &carried).unwrap_or_else(|| {
                    self.opened = self.opened.wrapping_add(1);
                    self.opened
                })
            } else {
                opened
            };
            let mut awake = true;
            let laid = crate::engine::attempt(|| -> Option<LayerMemo> {
                // The node it was declared in, as placed.
                let owner = self.placed_at(&frame, t.declarer);
                let anchor = t
                    .deferred
                    .anchor_part
                    .and_then(|k| frame_bounds_by_key(&frame, owner, k))
                    .or_else(|| self.bounds_at(&frame, t.declarer));
                // A layer inherits its look from the window's root, not its
                // anchor, as content portalled to `<body>` does: a menu
                // opened from a bold button is not bold. Whether it shows
                // is its owner's, all of it (hidden, dormant, inert): a
                // dialog opened from a slide that goes to sleep sleeps with it.
                let (hidden, dormant, inert) = self.shown_at(&frame, t.declarer);
                let inherit = Inherit {
                    inert: t.inert || inert,
                    disabled: t.disabled,
                    invisible: hidden,
                    dormant,
                    ..root_inherit.clone()
                };
                let had = slot.is_some();
                // Its number, taken only once its root is shown: a hidden
                // root is no layer of the frame.
                let next = layer.saturating_add(1);
                let change = self.renew(
                    &mut Pass {
                        state,
                        motion: &mut *motion,
                        todo: &mut todo,
                    },
                    &mut slot,
                    &t.deferred.child,
                    &t.path,
                    &inherit,
                    next,
                    NO_SLOT,
                )?;
                layer = next;
                let node = slot.as_mut()?;
                // Its root continues "is below" through the node it was
                // declared in.
                let id = self.extra_mut(node.user).map(|e| {
                    e.anchor = t.declarer;
                    e.id
                })?;
                self.find_focus(state);
                let placement = if t.deferred.bound.is_some() {
                    placement
                } else {
                    t.deferred.positioning
                };
                let (part_at, layer_part) = match placement {
                    Positioning::Over { part, anchor_part, .. } => {
                        let earlier = frame
                            .ref_index(part)
                            .and_then(|i| frame.nodes.get(i))
                            .is_some_and(|n| n.layer < layer);
                        (
                            owner.and_then(|i| super::layers::frame_bounds_by_ref(&frame, i, anchor_part)),
                            (!earlier).then_some(part),
                        )
                    }
                    _ => (None, None),
                };
                let reuse = memo.filter(|m| {
                    had && change == engine::Change::None
                        && (!matches!(placement, Positioning::Over { .. })
                            || (!self.structure
                                && self
                                    .extra(node.user)
                                    .is_some_and(|e| (e.own | e.below) & need::PLACE == 0)))
                        && m.positioning == placement
                        && m.anchor == anchor
                        && m.part == part_at
                        && m.layer_part == layer_part
                        && m.viewport == (width, height)
                });
                let mut over_budget = memo.and_then(|m| m.over_budget);
                let (origin, opened, extending) = match reuse {
                    Some(m) => (m.origin, m.placed, false),
                    None => {
                        let (origin, opened, scroll) = self.place_layer(
                            node,
                            placement,
                            anchor,
                            (part_at, layer_part, &mut over_budget),
                            viewport,
                            text,
                        );
                        let extending = matches!(scroll, Some(super::layers::LayerScroll::Extend { .. }));
                        if let Some(scroll) = scroll {
                            scroll.apply();
                        }
                        (origin, opened, extending)
                    }
                };
                // A layer that is new, or at another place in the order, or
                // whose nodes came or went, is written anew from its start on.
                let moved_in_order = self.layer_ids.get(layer.saturating_sub(1)) != Some(&id);
                let root_at = frame
                    .layers
                    .get(layer.saturating_sub(1))
                    .map_or(frame.nodes.len(), |l| l.root);
                if write == Write::Changed && (std::mem::take(&mut self.structure) || moved_in_order || !had) {
                    write = Write::All;
                    rebuilt_from = Some(rebuilt_from.map_or(root_at, |r| r.min(root_at)));
                    Self::rebuild_from(&mut frame, root_at);
                } else if let Some(start) = self.relocation_from.take().filter(|_| write == Write::Changed) {
                    let end = frame.layers.get(layer).map_or(frame.nodes.len(), |l| l.root);
                    let start = start.max(root_at).min(end);
                    rebuilt_from = Some(rebuilt_from.map_or(start, |r| r.min(start)));
                    Self::rebuild_from(&mut frame, start);
                    write = Write::Prefix(start);
                }
                self.structure = false;
                let tab_after = self.tab_target(&t, node.user);
                let at = Layer {
                    root: if matches!(write, Write::Prefix(_)) {
                        root_at
                    } else {
                        frame.nodes.len()
                    },
                    owner,
                    anchor,
                    tab_after,
                };
                let moved = memo.is_none_or(|m| m.origin != origin || m.placed != opened);
                match write {
                    Write::All | Write::Prefix(_) => {
                        frame.layers.truncate(layer.saturating_sub(1));
                        frame.layers.push(at);
                    }
                    Write::Changed => {
                        let mut retabbed = None;
                        if let Some(l) = frame.layers.get_mut(layer.saturating_sub(1)) {
                            l.anchor = anchor;
                            l.owner = owner;
                            if l.tab_after != tab_after {
                                l.tab_after = tab_after;
                                retabbed = Some(l.root);
                            }
                        }
                        // Report an in-place change of focus metadata at the layer root.
                        if let Some(root) = retabbed {
                            frame.changes.log.push(super::Changed {
                                index: u32::try_from(root).unwrap_or(u32::MAX),
                                before: frame.nodes.get(root).map_or_else(Bounds::default, |n| n.bounds),
                                repainted: false,
                            });
                        }
                    }
                }
                self.place(&mut frame, node, origin, opened, moved, state, motion, text, write);
                if matches!(write, Write::Prefix(_)) {
                    write = Write::All;
                }
                // A root that sleeps (dormant, hidden) holds no place in
                // the stack: it takes one as it wakes, above the layers
                // opened while it slept (ADR-0037, A1).
                let root = frame.layers.get(layer.saturating_sub(1)).map_or(at.root, |l| l.root);
                awake = frame
                    .nodes
                    .get(root)
                    .is_none_or(|n| !n.look.dormant && !n.look.invisible);
                self.join_lists(&frame);
                // What a look in the layer reads: how it was placed.
                if let Some(report) = t.deferred.placed.filter(|_| !self.detached && !extending) {
                    crate::reactive::untracked(|| report.set(opened));
                }
                placed.push(id);
                Some(LayerMemo {
                    positioning: placement,
                    anchor,
                    part: part_at,
                    layer_part,
                    viewport: (width, height),
                    origin,
                    placed: opened,
                    over_budget,
                })
            });
            let memo = laid.as_ref().ok().copied().flatten();
            match self.extra_mut(t.declarer).and_then(|e| e.layers.get_mut(t.held)) {
                Some(h) => {
                    h.node = slot;
                    h.memo = memo;
                    h.opened = if awake { opened } else { 0 };
                }
                None => {
                    if let Some(n) = slot {
                        self.release(n);
                    }
                }
            }
            if let Err(failed) = laid {
                failed.go_on();
            }
        }
        // Every tree is reconciled and every leaving node gone: the fields
        // that came claim their handles.
        self.claim_fields(&frame);
        // Layers that closed: the frame ends where the last open one does.
        if frame.layers.len() > placed.len() || std::mem::take(&mut self.structure) {
            let end = frame.layers.get(placed.len()).map_or(frame.nodes.len(), |l| l.root);
            if write == Write::Changed || end < frame.nodes.len() {
                rebuilt_from = Some(rebuilt_from.map_or(end, |r| r.min(end)));
                Self::rebuild_from(&mut frame, end);
                frame.layers.truncate(placed.len());
            }
        }
        if let Some(start) = rebuilt_from {
            self.visits.rebuilt = self.visits.rebuilt.saturating_add(1);
            frame.changes.rebuilt(start);
            frame.handles = (0..frame.behaviour.len())
                .filter(|&i| frame.behaviour.get(i).is_some_and(|b| b.scroll.is_some()))
                .collect();
        }
        self.layer_ids_now = std::mem::replace(&mut self.layer_ids, placed);
        todo.clear();
        self.layer_todo = todo;
        self.resolve_row_roles(&mut frame);
        frame.changes.trim(frame.nodes.len());
        // What is shown now, before anything after layout (a list's
        // watcher, a hook) asks for focus.
        if !self.detached {
            frame
                .refs
                .report(|name| eprintln!("gui: multiple live nodes carry {name:?}; using the first in tree order"));
            crate::focus::publish(&frame);
            // Every member has joined: lists watched see them whole.
            crate::reactive::untracked(|| self.lists.end_pass());
        }
        leaf::end_pass();
        motion.left(&self.released, &|id| self.by_id.contains_key(&id));
        self.released.clear();
        self.frame = frame;
    }

    /// Only a newly placed row, a changed subtree, or a bound role/index
    /// change nominates a row. Scroll offsets leave these projections intact.
    fn resolve_row_roles(&mut self, frame: &mut Frame) {
        use crate::access::RowRole;
        for id in self.retired_rows.drain(..) {
            frame.row_roles.remove(&id);
            frame.row_faults.remove(&id);
        }
        let mut pending = std::mem::take(&mut self.row_nominees);
        for slot in pending.drain() {
            let Some(ex) = self.extra(slot) else { continue };
            let Some(source) = ex.element.common().and_then(|c| c.virtual_row) else {
                continue;
            };
            let id = ex.id;
            let end = ex.frame_end;
            let Some(start) = self.placed_at(frame, slot) else {
                continue;
            };
            let index = frame.behaviour(start).and_then(|b| b.semantics.row_index);
            self.visits.row_role_checks = self.visits.row_role_checks.saturating_add(1);
            let mut targets = Vec::new();
            let (roots, decorative_root) = self.collect_row_roles(frame, start, end, true, &mut targets);
            let old = self.row_targets.remove(&id).unwrap_or_default();
            let one = targets.len() == 1;
            let decorative = targets.is_empty() && roots == 1 && decorative_root;
            let reason = match (targets.len(), decorative, index) {
                (2.., _, _) => Some("multiple-row-roles"),
                (_, true, Some(_)) => Some("decorative-row-with-position"),
                (_, false, None) => Some("item-row-without-position"),
                _ => None,
            };
            // During a fault the wrapper is the sole semantic item. Its newly generic
            // children can expose item-role grandchildren that the outermost walk skipped.
            if reason.is_some() && !targets.is_empty() {
                targets.clear();
                self.collect_row_roles(frame, start, end, false, &mut targets);
            }
            self.set_row_role(
                frame,
                id,
                (reason.is_none() && (one || decorative)).then_some(RowRole::Generic),
            );
            for &target in &old {
                if !targets.contains(&target) {
                    self.set_row_role(frame, target, None);
                }
            }
            for &target in &targets {
                self.set_row_role(
                    frame,
                    target,
                    if one && reason.is_none() {
                        index.map(RowRole::Item)
                    } else {
                        Some(RowRole::Generic)
                    },
                );
            }
            if let Some(reason) = reason {
                let fault = crate::access::RowFault {
                    list: source.list,
                    component: source.component,
                    site: source.site,
                    reason,
                };
                if frame.row_faults.insert(id, fault) != Some(fault) && !self.detached {
                    eprintln!(
                        "gui: {} in list `{}`, row `{}` at {}",
                        reason, source.list, source.component, source.site
                    );
                    crate::field::row_role_fault(fault);
                }
            } else {
                frame.row_faults.remove(&id);
            }
            if !targets.is_empty() {
                self.row_targets.insert(id, targets);
            }
        }
        self.row_nominees = pending;
    }

    /// Collect visible item roles within this list's row, stopping at nested lists.
    fn collect_row_roles(
        &self,
        frame: &Frame,
        start: usize,
        end: usize,
        outermost: bool,
        targets: &mut Vec<crate::geometry::NodeId>,
    ) -> (usize, bool) {
        use crate::access::is_row_role;

        let mut roots = 0_usize;
        let mut decorative_root = false;
        let mut at = start.saturating_add(1);
        while at < end {
            let Some(n) = frame.nodes.get(at) else { break };
            let Some(b) = frame.behaviour(at) else { break };
            if n.parent == Some(start) {
                roots = roots.saturating_add(1);
                decorative_root = b.semantics.role.is_some_and(|role| !is_row_role(role));
            }
            let item = b.semantics.role.is_some_and(is_row_role);
            let shown = frame.shown(at) && !b.semantics.hidden;
            if shown && item {
                targets.push(n.id);
            }
            if !shown || (outermost && item) || b.semantics.row_count.is_some() {
                at = self
                    .by_id
                    .get(&n.id)
                    .and_then(|&(u, _)| self.extra(u))
                    .map_or(at, |e| e.frame_end.saturating_sub(1))
                    .max(at);
            }
            at = at.saturating_add(1);
        }
        (roots, decorative_root)
    }

    fn set_row_role(&self, frame: &mut Frame, id: crate::geometry::NodeId, role: Option<crate::access::RowRole>) {
        if frame.row_roles.get(&id).copied() == role {
            return;
        }
        match role {
            Some(value) => {
                frame.row_roles.insert(id, value);
            }
            None => {
                frame.row_roles.remove(&id);
            }
        }
        if let Some(at) = self.by_id.get(&id).and_then(|&(u, _)| self.placed_at(frame, u))
            && let Some(node) = frame.nodes.get(at)
            && let Ok(index) = u32::try_from(at)
        {
            frame.changes.log.push(super::Changed {
                index,
                before: node.bounds,
                repainted: false,
            });
        }
    }

    /// Drop the frame's nodes from `start` on, keeping them as they were
    /// when the frame was last painted, for the frame report's diff: as they
    /// are now, with what earlier passes wrote into them in place undone
    /// (each node's first box before, and whether one repainted it).
    pub(super) fn rebuild_from(frame: &mut Frame, start: usize) {
        let start = start.min(frame.nodes.len());
        let mut was = frame.nodes.split_off(start);
        for (index, b) in frame.behaviour.iter().enumerate().skip(start) {
            if let Some(name) = b.semantics.node {
                frame.refs.detach(name, index);
            }
        }
        frame.behaviour.truncate(start);
        let keep = frame.window_keys.partition_point(|&i| i < start);
        frame.window_keys.truncate(keep);
        frame.layers.retain(|l| l.root < start);
        // Of what is dropped, the nodes not kept yet: from `at` on they are.
        let fresh = match &frame.before {
            Some(b) if b.at <= start => return,
            Some(b) => b.at.saturating_sub(start).min(was.len()),
            None => was.len(),
        };
        was.truncate(fresh);
        let mut repainted = Vec::new();
        // Only boxes are undone: a repaint mark stands for look and content.
        frame.changes.unread_back(start..start.saturating_add(fresh), |k, c| {
            if let Some(n) = was.get_mut(k) {
                n.bounds = c.before;
            }
            if c.repainted {
                repainted.push(k);
            }
        });
        repainted.sort_unstable();
        repainted.dedup();
        match &mut frame.before {
            Some(b) => {
                was.append(&mut b.nodes);
                repainted.extend(b.repainted.iter().map(|k| k.saturating_add(fresh)));
                *b = Before {
                    at: start,
                    nodes: was,
                    repainted,
                };
            }
            None => {
                frame.before = Some(Before {
                    at: start,
                    nodes: was,
                    repainted,
                });
            }
        }
    }

    /// Add the member nodes patched or walked since the last call to their
    /// lists, in tree order, once placed in `frame`: those navigable
    /// ([`Frame::navigable`]: shown, or dormant alone) only, so a list's
    /// handlers (arrow keys, typeahead) never reach a member hidden for
    /// any other reason. A member's index names it only while the frame
    /// node there is it (the frame-index rule).
    fn join_lists(&mut self, frame: &Frame) {
        let joining = std::mem::take(&mut self.joining);
        // A detached tree leaves the window's lists as its own tree filled them.
        for &u in joining.iter().filter(|_| !self.detached) {
            let Some(e) = self.extra(u) else { continue };
            let placed = usize::try_from(e.index)
                .is_ok_and(|i| frame.nodes.get(i).is_some_and(|n| n.id == e.id) && frame.navigable(i));
            if !placed {
                continue;
            }
            let value_of = |name: &'static str, f: &mut dyn FnMut(&dyn std::any::Any)| {
                if let Some(b) = e.attr_binding.as_deref() {
                    b.value_of(name, f);
                }
            };
            for join in e.element.common().map_or(&[][..], |c| &c.joins[..]) {
                join(&self.lists, &value_of);
            }
        }
        self.joining = joining;
        self.joining.clear();
        let due = self.measured_due.with_mut(std::mem::take);
        // Callers' closures, through the one gate (ADR-0028, rule 5).
        for (f, bounds) in &due {
            crate::engine::call_out(crate::engine::Site::Measured, || {
                crate::reactive::untracked(|| f(bounds));
            });
        }
        let mut due = due;
        due.clear();
        self.measured_due.with_mut(|d| *d = due);
    }
}
