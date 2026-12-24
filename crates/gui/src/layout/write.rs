use std::rc::Rc;

use taffy::AvailableSpace;

use crate::element::{Element, IntoElement, Positioning, div};
use crate::geometry::Bounds;
use crate::interact::laid_painted_rect;
use crate::motion::Motion;
use crate::style::Display;
use crate::text::TextSystem;

use super::layers::frame_span_anchor;
use super::{
    Frame, Inherit, Layer, LayerMemo, LayerTodo, LayoutTree, Len, NO_SLOT, Pass, Since, SpanAnchorMemo, Stats, UiState,
    Visits, engine, leaf, need, set_style,
};

/// How a pass writes a layer's part of the frame: every node pushed anew
/// (nodes came, went or moved), or in place, only nodes that changed.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Write {
    All,
    Changed,
}

#[cfg(test)]
crate::engine::engine_local! {
    [Fresh] static LIVE_PASSES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    [Fresh] static PUBLICATION_ALLOCATIONS: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
    [Fresh] static INDEX_ALLOCATIONS: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

/// Count the work that publishes a frame in the test harness, apart from
/// component reconciliation, layout solving and rasterization. The hit
/// index made with the table it publishes ([`index_step`]) is counted
/// apart.
pub(crate) fn publication_step<T>(write: impl FnOnce() -> T) -> T {
    #[cfg(test)]
    if PUBLICATION_ALLOCATIONS.get().is_some() {
        let index_before = INDEX_ALLOCATIONS.get().unwrap_or_default();
        let (value, used) = crate::heap::allocations(write);
        let index = INDEX_ALLOCATIONS.get().unwrap_or_default().saturating_sub(index_before);
        PUBLICATION_ALLOCATIONS.set(
            PUBLICATION_ALLOCATIONS
                .get()
                .map(|total| total.saturating_add(used.saturating_sub(index))),
        );
        return value;
    }
    write()
}

/// Count, in the test harness, the hit index packed with a published hit
/// table (D341, issue 958: made once, with its table, in the paint's
/// publication). An edit that changes a space's boxes packs that space
/// again, `O(its boxes)`; what publishes the frame around it allocates the
/// same however many entries the frame holds, so the two are counted
/// apart.
pub(crate) fn index_step<T>(make: impl FnOnce() -> T) -> T {
    #[cfg(test)]
    if INDEX_ALLOCATIONS.get().is_some() {
        let (value, used) = crate::heap::allocations(make);
        INDEX_ALLOCATIONS.set(INDEX_ALLOCATIONS.get().map(|total| total.saturating_add(used)));
        return value;
    }
    make()
}

/// What `run` allocated publishing frames, and apart from that, packing
/// their hit indexes ([`publication_step`], [`index_step`]).
#[cfg(test)]
pub(super) fn publication_allocations<T>(run: impl FnOnce() -> T) -> (T, u64, u64) {
    struct Restore(Option<u64>, Option<u64>);
    impl Drop for Restore {
        fn drop(&mut self) {
            PUBLICATION_ALLOCATIONS.set(self.0);
            INDEX_ALLOCATIONS.set(self.1);
        }
    }
    let _restore = Restore(
        PUBLICATION_ALLOCATIONS.with(|alloc| alloc.replace(Some(0))),
        INDEX_ALLOCATIONS.with(|alloc| alloc.replace(Some(0))),
    );
    let value = run();
    (
        value,
        PUBLICATION_ALLOCATIONS.get().unwrap_or_default(),
        INDEX_ALLOCATIONS.get().unwrap_or_default(),
    )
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
        assert_eq!(tree.exit_roots.get(&owner).map(crate::hash::Set::len), Some(2));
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
            TabTarget::Default => {
                self.extra_mut(root)?.tab_binding = None;
                return None;
            }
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
                super::binding::TabBinding::evaluate(
                    &mut ex.tab_binding,
                    read,
                    probe,
                    &marks,
                    root,
                    need::PLACE,
                    PartialEq::eq,
                )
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
        let anchor = matches!(root, Element::Deferred(_)).then(|| {
            self.viewport_anchor_for(root)
                .cloned()
                .unwrap_or_else(|| div().child(root.clone().nested_deferred()).into_element())
        });
        #[cfg(debug_assertions)]
        let placed_root = anchor.as_ref().unwrap_or(root);
        // The referee sees every pass's elements, a pass inside a frame too
        // (it judges only the frame): what one pass removed is gone.
        #[cfg(debug_assertions)]
        let had_bound = self
            .referee
            .as_deref()
            .is_some_and(super::referee::Referee::has_bound_spans);
        #[cfg(debug_assertions)]
        if let Some(r) = self.referee.as_deref_mut() {
            r.observe(placed_root, anchor.is_some());
        }
        let mut frame = std::mem::take(Rc::make_mut(&mut self.frame));
        let laid = crate::engine::attempt(|| {
            self.pass(root, anchor.as_ref(), width, height, state, motion, text, &mut frame);
        });
        *Rc::make_mut(&mut self.frame) = frame;
        if let Err(failed) = laid {
            self.recover(motion, text);
            failed.go_on();
        }
        #[cfg(debug_assertions)]
        if let Some(r) = self.referee.as_deref_mut()
            && (had_bound || r.has_bound_spans())
        {
            r.observe(placed_root, anchor.is_some());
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
                        self.resolved_exit_duration(slot, owner)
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

    /// Read the placed subtree and the deferred layers it owns: the exits
    /// of `owner`'s own elements (D486), not those of a nested control
    /// node's branch inside it.
    fn resolved_exit_duration(&self, slot: u32, owner: crate::reactive::OwnerId) -> Option<u64> {
        let start = self.placed_at(&self.frame, slot)?;
        let mut duration = None;
        for (_, node) in self.frame.subtree(start) {
            let ex = self.by_id.get(&node.id).and_then(|&(u, _)| self.extra(u))?;
            for layer in ex.layers.iter().filter_map(|l| l.node.as_ref()) {
                duration = duration.max(self.resolved_exit_duration(layer.user, owner));
            }
            if ex.element.common().and_then(|c| c.exit_of) != Some(owner) {
                continue;
            }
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
        }
        duration
    }

    /// After a pass that panicked: what it released left the tree, as
    /// `motion` is told; every node retained stays, repaired; what the pass
    /// was doing (marks, fields, lists, the frame) starts over.
    fn recover(&mut self, motion: &mut Motion, text: &mut TextSystem) {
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
        let frame = Rc::make_mut(&mut self.frame);
        *frame = frame.next_publication();
        self.retired_frame.clear();
        self.seen = None;
        self.structure = true;
        self.size = (-1.0, -1.0);
        self.layer_ids.clear();
        leaf::end_pass(text);
    }

    #[expect(
        clippy::too_many_lines,
        clippy::too_many_arguments,
        reason = "one pass: the window's tree, then each layer in order"
    )]
    fn pass(
        &mut self,
        declared: &Element,
        anchor: Option<&Element>,
        width: f32,
        height: f32,
        state: &UiState,
        motion: &mut Motion,
        text: &mut TextSystem,
        frame: &mut Frame,
    ) {
        let published = frame.slot_changes.end();
        let same_projection = frame.scale == state.scale
            && matches!(frame.slot_changes.since(&mut self.span_anchor_read), Since::Logged([]));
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
        // The pass's ops and marks are recorded from here (ADR-0051,
        // FIELD-ATTR): a mark names the pass it was taken in.
        engine::attr::begin(crate::profile::Cause::UNKNOWN);
        let _recorded = engine::attr::Finish;
        self.placing = crate::profile::Cause::UNKNOWN;
        self.take_marks(state);
        if motion.generation() != self.motion_seen {
            // What runs changed for every node at once: each is sampled again.
            self.motion_seen = motion.generation();
            let ids: Vec<crate::geometry::NodeId> = motion.kept().map(|(id, _)| id).collect();
            for id in ids {
                // Sampled for its motion: an animation at its site (§3.2).
                if let Some(&(u, _)) = self.by_id.get(&id) {
                    let site = self.extra(u).map_or(crate::profile::site::Site::ROOT, |e| e.site);
                    self.mark_by(u, need::RESOLVE, crate::profile::Cause::animation(site));
                }
            }
        }
        frame.viewport = viewport;
        frame.scale = state.scale;
        // The queue the last pass emptied, for its memory: what a pass that
        // stopped part-way left in it is no layer of this one.
        let mut todo = std::mem::take(&mut self.layer_todo);
        todo.clear();
        let inherit = Inherit::root();
        let root = anchor.unwrap_or(declared);
        // The window root's place is its own segment, derived each pass
        // (D046, rule 2): a key changed is another root.
        let seg = root.seg(0);
        if self.root_path.0.last() != Some(&seg) {
            self.root_path = crate::geometry::NodePath::new([seg].into());
        }
        let path = self.root_path.clone();
        let resized = self.size != (width, height);
        // A window resized lays out for its resize what nothing else marked.
        let base = if resized && frame.len() > 0 {
            crate::profile::Cause::resize(crate::profile::wire::window_number(crate::focus::window_id().get()))
        } else {
            crate::profile::Cause::UNKNOWN
        };
        engine::attr::base(base);
        self.size = (width, height);
        let invalidated = std::mem::take(&mut self.frame_invalidated);
        let full = resized || frame.len() == 0 || invalidated;
        let mut structural = std::mem::take(&mut self.structure);
        let write = if full { Write::All } else { Write::Changed };
        // The root, out of its slot while it is patched and placed, and put
        // back whatever happens: a panic leaves it retained.
        let mut slot = self.root.take();
        let laid = crate::engine::attempt(|| {
            // A page root and the implicit viewport anchor are different
            // owners even when both are unkeyed divs.
            if anchor.is_some() != self.viewport_anchor.is_some()
                && let Some(old) = slot.take()
            {
                self.release(old);
            }
            self.viewport_anchor = anchor.map(|anchor| (declared.clone(), anchor.clone()));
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
                    false,
                    NO_SLOT,
                )
                .is_some();
            self.retire_frame_slots(frame);
            // Patched: where the walk found focus, for placing it.
            self.find_focus(state);
            let mut root_inherit = inherit.clone();
            if let Some(node) = slot.as_mut().filter(|_| shown) {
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
                        keyboard_scope: super::ScopeChain::default(),
                        passes: false,
                        disabled: false,
                        selects: None,
                        block: e.style.display == Display::Block,
                    };
                }
                self.place(frame, node, (0.0, 0.0), None, false, state, motion, text, write, None);
                self.join_lists(frame);
            }
            root_inherit
        });
        self.root = slot;
        let root_inherit = match laid {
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
            let mut unbuilt = h.unbuilt.take();
            let mut span_anchor = h.span_anchor.take();
            if !matches!(t.deferred.anchor, crate::element::LayerAnchor::Span { .. }) {
                span_anchor = None;
            }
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
                use crate::element::{LayerAnchor, TabTarget};
                let owner = self.placed_at(frame, t.declarer);
                let mut span = None;
                let anchor = match t.deferred.anchor {
                    LayerAnchor::Declarer => self.bounds_at(frame, t.declarer),
                    LayerAnchor::Part(key) => self
                        .frame_bounds_by_key(frame, owner, layer, key)
                        .and_then(|i| frame.node(i).map(|n| laid_painted_rect(frame, i, n.bounds)))
                        .or_else(|| self.bounds_at(frame, t.declarer)),
                    LayerAnchor::Span { text: paragraph, key } => {
                        let owner_id = owner.and_then(|i| frame.node(i)).map(|n| n.id);
                        // Anchors are in the declarer's in-flow tree, already
                        // published in this pass. Writes to later layers
                        // cannot change that paragraph's geometry.
                        let held = span_anchor
                            .filter(|m| {
                                !full
                                    && same_projection
                                    && frame.slot_changes.end() == published
                                    && m.text == paragraph
                                    && m.key == key
                                    && m.owner == owner_id
                            })
                            .unwrap_or_else(|| {
                                publication_step(|| frame.order_duplicate_refs());
                                let resolved = frame_span_anchor(
                                    frame,
                                    owner,
                                    paragraph,
                                    key,
                                    &mut self.visits.span_anchor_visits,
                                );
                                SpanAnchorMemo {
                                    text: paragraph,
                                    key,
                                    owner: owner_id,
                                    resolved,
                                }
                            });
                        span_anchor = Some(held);
                        let Some((id, bounds)) = held.resolved else {
                            awake = false;
                            self.clear_span_placement(&t.deferred);
                            if let Some(node) = slot.as_ref().filter(|n| self.placed_at(frame, n.user).is_some()) {
                                self.withdraw_subtree(node, motion);
                                // The anchor can return without changing the layer's
                                // description. Resample the root's motion then too.
                                if let Some(extra) = self.extra_mut(node.user).filter(|extra| extra.motion) {
                                    extra.own |= need::RESOLVE;
                                }
                            }
                            self.patch_unplaced_layer(
                                &mut Pass {
                                    state,
                                    motion,
                                    todo: &mut todo,
                                },
                                slot.as_mut(),
                                &mut unbuilt,
                                &t.deferred,
                                &root_inherit,
                            );
                            self.retire_frame_slots(frame);
                            return None;
                        };
                        span = Some(id);
                        frame.index_of(id).map(|i| laid_painted_rect(frame, i, bounds))
                    }
                };
                unbuilt = None;
                // A layer inherits its look from the window's root, not its
                // anchor, as content portalled to `<body>` does: a menu
                // opened from a bold button is not bold. Whether it shows
                // is its owner's, all of it (hidden, dormant, inert): a
                // dialog opened from a slide that goes to sleep sleeps with it.
                let (hidden, dormant, inert) = self.shown_at(frame, t.declarer);
                let inherit = Inherit {
                    inert: t.inert || inert,
                    keyboard_scope: owner
                        .and_then(|i| frame.behaviour(i).map(|b| b.keyboard_scope.clone()))
                        .unwrap_or_default(),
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
                    true,
                    NO_SLOT,
                );
                self.retire_frame_slots(frame);
                let change = change?;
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
                            .and_then(|i| frame.node(i))
                            .is_some_and(|n| frame.layer_number(n) < layer);
                        (
                            owner.and_then(|i| super::layers::frame_bounds_by_ref(frame, i, anchor_part)),
                            (!earlier).then_some(part),
                        )
                    }
                    _ => (None, None),
                };
                let room = crate::placement::room_for(placement, viewport, state.safe_area);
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
                        && m.room == room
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
                            room,
                            text,
                        );
                        let extending = matches!(scroll, Some(super::layers::LayerScroll::Extend { .. }));
                        if let Some(scroll) = scroll {
                            scroll.apply();
                        }
                        (origin, opened, extending)
                    }
                };
                let position = layer.saturating_sub(1);
                structural |= self.layer_ids.get(position) != Some(&id);
                let tab_after = self.tab_target(&t, node.user);
                let tab_span = if matches!(t.deferred.tab_after, TabTarget::Default) {
                    span
                } else {
                    None
                };
                let moved = memo.is_none_or(|m| m.origin != origin || m.placed != opened);
                let anchor_moved = matches!(placement, Positioning::Anchored { .. } | Positioning::Over { .. })
                    && memo.is_some_and(|m| m.anchor != anchor || m.part != part_at);
                let previous = layer
                    .checked_sub(2)
                    .and_then(|n| frame.layers.get(n))
                    .map(|l| l.root)
                    .or_else(|| frame.first_root())
                    .and_then(|i| frame.address(i));
                #[cfg(test)]
                let placed_before = self.visits.placed;
                self.place(
                    frame,
                    node,
                    origin,
                    opened,
                    moved || anchor_moved,
                    state,
                    motion,
                    text,
                    write,
                    previous,
                );
                #[cfg(test)]
                if anchor_moved {
                    self.visits.anchored_placed = self
                        .visits
                        .anchored_placed
                        .saturating_add(self.visits.placed.saturating_sub(placed_before));
                }
                let root = self.placed_at(frame, node.user)?;
                if !self.detached
                    && matches!(placement, Positioning::Over { .. })
                    && let Some(ex) = self.extra(node.user)
                    && ex.style.sticky != crate::style::Sticky::default()
                {
                    crate::field::fault("sticky-over", ex.name.unwrap_or("Styled::sticky"), "layout");
                }
                let now = Layer {
                    root,
                    owner,
                    anchor,
                    tab_after,
                    tab_span,
                };
                publication_step(|| {
                    frame.number_layer(root, layer);
                    if let Some(layer) = frame.layers.get_mut(position) {
                        let retabbed = layer.tab_after != now.tab_after || layer.tab_span != now.tab_span;
                        *layer = now;
                        if retabbed {
                            frame.changed(super::Changed {
                                index: u32::try_from(root).unwrap_or(u32::MAX),
                                before: frame.node(root).map_or_else(Bounds::default, |n| n.bounds),
                                repainted: false,
                                scroll_only: false,
                                interest_changed: false,
                            });
                        }
                    } else {
                        frame.layers.push(now);
                    }
                });
                // A root that sleeps (dormant, hidden) holds no place in
                // the stack: it takes one as it wakes, above the layers
                // opened while it slept (ADR-0037, A1).
                awake = frame.node(root).is_none_or(|n| !n.look.dormant && !n.look.invisible);
                self.join_lists(frame);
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
                    room,
                    origin,
                    placed: opened,
                    over_budget,
                })
            });
            let memo = laid.as_ref().ok().copied().flatten();
            match self.extra_mut(t.declarer).and_then(|e| e.layers.get_mut(t.held)) {
                Some(h) => {
                    h.node = slot;
                    h.unbuilt = unbuilt;
                    h.memo = memo;
                    h.span_anchor = span_anchor;
                    h.opened = if awake { opened } else { 0 };
                }
                None => {
                    self.clear_layer_placement(t.deferred.placed);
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
        self.retire_frame_slots(frame);
        self.claim_fields(frame);
        structural |= frame.layers.len() > placed.len() || std::mem::take(&mut self.structure);
        frame.layers.truncate(placed.len());
        publication_step(|| {
            if structural || full {
                self.visits.rebuilt = self.visits.rebuilt.saturating_add(1);
                frame.changed_order();
            }
        });
        self.layer_ids_now = std::mem::replace(&mut self.layer_ids, placed);
        todo.clear();
        self.layer_todo = todo;
        publication_step(|| {
            frame.order_duplicate_refs();
            self.resolve_row_roles(frame);
            frame.slot_changes.trim(frame.len());
        });
        // What is shown now, before anything after layout (a list's
        // watcher, a hook) asks for focus.
        if !self.detached {
            frame.report_duplicate_refs();
            crate::focus::publish(frame);
        }
        publication_step(|| frame.order_subscriptions(!self.detached));
        if !self.detached {
            // Every member has joined: lists watched see them whole.
            crate::reactive::untracked(|| self.lists.end_pass());
        }
        leaf::end_pass(text);
        motion.left(&self.released, &|id| self.by_id.contains_key(&id));
        self.released.clear();
        let _changes = frame.slot_changes.since(&mut self.span_anchor_read);
    }

    fn retire_frame_slots(&mut self, frame: &mut Frame) {
        publication_step(|| {
            for slot in self.retired_frame.drain(..) {
                frame.retire_address(slot);
            }
        });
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
        let mut reports = Vec::new();
        for slot in pending.drain() {
            let Some(ex) = self.extra(slot) else { continue };
            let Some(source) = ex.element.common().and_then(|c| c.virtual_row) else {
                continue;
            };
            let id = ex.id;
            let Some(start) = self.placed_at(frame, slot) else {
                continue;
            };
            let index = frame.behaviour(start).and_then(|b| b.semantics.row_index);
            self.visits.row_role_checks = self.visits.row_role_checks.saturating_add(1);
            let mut targets = Vec::new();
            let (roots, decorative_root) = Self::collect_row_roles(frame, start, true, &mut targets);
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
                Self::collect_row_roles(frame, start, false, &mut targets);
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
                    reports.push((id, fault));
                }
            } else {
                frame.row_faults.remove(&id);
            }
            if !targets.is_empty() {
                self.row_targets.insert(id, targets);
            }
        }
        self.row_nominees = pending;
        super::frame::order_row_faults(&mut reports);
        for (_, fault) in reports {
            crate::access::report_row_fault(fault);
        }
    }

    /// Collect visible item roles within this list's row, stopping at nested lists.
    fn collect_row_roles(
        frame: &Frame,
        start: usize,
        outermost: bool,
        targets: &mut Vec<crate::geometry::NodeId>,
    ) -> (usize, bool) {
        use crate::access::is_row_role;

        let mut roots = 0_usize;
        let mut decorative_root = false;
        let end = frame.after_subtree_of(start);
        let mut next = frame.first_child_of(start);
        while let Some(at) = next.filter(|&i| Some(i) != end) {
            let Some(n) = frame.node(at) else { break };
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
            next = if !shown || (outermost && item) || b.semantics.row_count.is_some() {
                frame.after_subtree_of(at)
            } else {
                frame.next_of(at)
            };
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
            && let Some(node) = frame.node(at)
            && let Ok(index) = u32::try_from(at)
        {
            frame.changed(super::Changed {
                index,
                before: node.bounds,
                repainted: false,
                scroll_only: false,
                interest_changed: false,
            });
        }
    }

    /// Add the member nodes patched or walked since the last call to their
    /// lists, in tree order, once placed in `frame`: those navigable
    /// ([`Frame::navigable`]: shown, or dormant alone) only, so a list's
    /// handlers (arrow keys, typeahead) never reach a member hidden for
    /// any other reason.
    fn join_lists(&mut self, frame: &mut Frame) {
        let joining = std::mem::take(&mut self.joining);
        // A detached tree leaves the window's lists as its own tree filled them.
        for &u in joining.iter().filter(|_| !self.detached) {
            let Some(e) = self.extra(u) else { continue };
            let placed = self.placed_at(frame, u).is_some_and(|i| frame.navigable(i));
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
        if due.is_empty() {
            self.measured_due.with_mut(|d| *d = due);
            return;
        }
        // Lend the just-published frame without copying its entries. The
        // swap also keeps the writer's local frame intact on unwind.
        std::mem::swap(Rc::make_mut(&mut self.frame), frame);
        let delivered = crate::engine::attempt(|| {
            self.frame.with_current(|| {
                for (f, placed) in &due {
                    crate::engine::call_out(crate::engine::Site::Measured, || {
                        crate::reactive::untracked(|| f(placed));
                    });
                }
            });
        });
        std::mem::swap(Rc::make_mut(&mut self.frame), frame);
        let mut due = due;
        due.clear();
        self.measured_due.with_mut(|d| *d = due);
        if let Err(failed) = delivered {
            failed.go_on();
        }
    }
}
