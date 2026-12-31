use crate::hash::Map;
use std::rc::Rc;
use std::sync::Arc;

use crate::element::{Common, Element, Positioning};
use crate::focus::FocusHandle;
use crate::geometry::{NodePath, PathSeg};
use crate::style::{Cursor, Display, Length, ResolvedText, Style};
use crate::text::Run;

#[cfg(feature = "testing")]
crate::engine::engine_local! {
    /// The broken variant's switch: a cold frame sees a fresh `false`, so
    /// the cold rebuild stays right.
    [Fresh] static BREAK_LEAF_CHANGED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A broken variant for tests (`testing` feature only): while the returned
/// guard lives, a leaf whose content changed is patched as unchanged, on
/// this thread. Dropping the guard, also by a panic, restores the previous
/// state.
#[cfg(feature = "testing")]
#[must_use = "the variant lasts while the guard lives"]
pub fn break_leaf_changed() -> BrokenLeafChanged {
    BrokenLeafChanged(BREAK_LEAF_CHANGED.with(|c| c.replace(true)))
}

/// See [`break_leaf_changed`].
#[cfg(feature = "testing")]
#[derive(Debug)]
pub struct BrokenLeafChanged(bool);

#[cfg(feature = "testing")]
impl Drop for BrokenLeafChanged {
    fn drop(&mut self) {
        BREAK_LEAF_CHANGED.with(|c| c.set(self.0));
    }
}

use super::attrs::AttrBinding;
use super::binding::{StyleBinding, Tracked};
use super::identity::{Evidence, Ident, kind_of};
use super::{
    Behaviour, BoxStyle, Extra, HeldLayer, ImageMeasure, Inherit, LayerTodo, LayoutTree, Leaf, Len, Node, PaintStyle,
    Pass, Pending, PendingInput, SpanTarget, UiState, engine, leaf, need, trim_scratch, writable,
};

fn list_column(common: &Common) -> Option<&crate::list::virtual_list::Windowed> {
    common.scroll_built.as_deref()?.downcast_ref()
}

/// The homes of the nodes a children patch moves (ADR-0026, "As built
/// (K4e)": a pass never leaves a retained node homeless, even while it
/// unwinds): the old children, in flow and offstage, and the new lists,
/// in declared order. Each node is patched in place in one of these, never
/// on the stack; if a panic unwinds through the patch, every node goes
/// back to its parent's children, for the repair to resolve again.
struct Homes<'a> {
    home: &'a mut Vec<Node>,
    old: Vec<Option<Node>>,
    out: Vec<Node>,
    off: Vec<Node>,
    /// Put back on a panic (a test's fault turns it off).
    restore: bool,
}

impl Homes<'_> {
    /// Move directly between the two heap-backed lists. Keep the temporary
    /// Node out of the frame that recursively patches the matched child.
    fn reuse(&mut self, index: usize) -> bool {
        if let Some(n) = self.old.get_mut(index).and_then(Option::take) {
            self.out.push(n);
            true
        } else {
            false
        }
    }

    fn park_last(&mut self) {
        if let Some(n) = self.out.pop() {
            self.off.push(n);
        }
    }

    /// The lists, taken: nothing is left to put back.
    fn finish(&mut self) -> (Vec<Option<Node>>, Vec<Node>, Vec<Node>) {
        (
            std::mem::take(&mut self.old),
            std::mem::take(&mut self.out),
            std::mem::take(&mut self.off),
        )
    }
}

impl Drop for Homes<'_> {
    fn drop(&mut self) {
        if self.restore && std::thread::panicking() {
            self.home.extend(self.old.drain(..).flatten());
            self.home.append(&mut self.out);
            self.home.append(&mut self.off);
        }
    }
}

impl LayoutTree {
    /// Whether retained node `e` stands for `el`, matched among one
    /// parent's children or one declaring node's held layers: the one
    /// correspondence rule ([`Evidence::stands_for`]). One another instance
    /// made at its place (a component replaced at its key) is another node,
    /// with an id of its own (ADR-0026, "As built (K4e)").
    fn corresponds(&self, e: &Extra, el: &Element) -> bool {
        #[cfg(test)]
        if self.faults.skip_correspondence {
            return true;
        }
        e.ev.stands_for(el)
            && e.element
                .common()
                .zip(el.common())
                .is_none_or(|(old, new)| old.docked == new.docked)
    }

    /// Whether retained node `n`, at segment `seg`, stands for `el`.
    fn fits(&self, n: &Node, el: &Element, seg: PathSeg) -> bool {
        self.extra(n.user)
            .is_some_and(|e| self.corresponds(e, el) && e.path.0.last() == Some(&seg))
    }

    /// Whether retained node `n` was last patched from `el` itself.
    fn patched_from(&self, n: &Node, el: &Element) -> bool {
        self.extra(n.user).is_some_and(|e| e.element.ptr_eq(el))
    }
}

/// The focus handle of a node: its own, or one from its id when it is
/// focusable by place.
fn focus_of(common: &Common, id: crate::geometry::NodeId) -> Option<FocusHandle> {
    common
        .focus
        .or_else(|| common.focusable.then(|| FocusHandle::for_node(id)))
}

/// What resolving a node's own style and content found.
struct Resolved {
    style_changed: bool,
    leaf_changed: bool,
    mine: Inherit,
    /// It takes no space (`display: none`): it goes offstage.
    hidden: bool,
}

/// Place the actionable subset beside the paragraph's own inline nodes.
/// Its logical ranges come from the same pinned input value as paint.
fn acting_mark_children(
    content: &Pending,
    source: &crate::element::MarkSource,
    marks: &[crate::TextMark],
    value: Option<&crate::edit::RangeValue>,
    inline_objects: usize,
) -> Vec<Element> {
    let mut keys = crate::hash::Set::default();
    marks
        .iter()
        .filter_map(|mark| {
            mark.acts.as_ref()?;
            let range = match content {
                Pending::Input(input) => {
                    let value = value?;
                    value.shown_range(value.map(mark.range, source.site)?, &input.shown)?
                }
                Pending::Text { content, .. } => {
                    let len = content
                        .len()
                        .saturating_sub(inline_objects.saturating_mul(crate::text::OBJECT.len_utf8()));
                    mark.range.validate(len, source.site)?
                }
                _ => return None,
            };
            if !keys.insert(mark.key) {
                crate::field::text_range_fault("duplicate-text-mark", source.site);
                return None;
            }
            mark.acting_node(range, source.owner)
        })
        .collect()
}

fn is_mark_child(el: &Element) -> bool {
    el.common()
        .and_then(|c| c.span.as_ref())
        .is_some_and(|span| span.mark.is_some())
}

impl LayoutTree {
    /// Patch the root held in `slot` (the window's, or a layer's held by
    /// its declaring node) into what `el` (at `path`) now is, patched in
    /// place there; or, when it does not stand for `el`, release it and
    /// build a new one there. How far its change reaches; `None` when it
    /// takes no space (it stays in `slot`, offstage) or there is none.
    #[expect(clippy::too_many_arguments, reason = "a node, where it is and what it inherits")]
    pub(super) fn renew(
        &mut self,
        pass: &mut Pass<'_>,
        slot: &mut Option<Node>,
        el: &Element,
        path: &NodePath,
        inherit: &Inherit,
        deferred: bool,
        parent: u32,
    ) -> Option<engine::Change> {
        // The one rule of every home: its segment and what it stands for
        // (`fits`), the window root's key included (D046, rule 2).
        let seg = path.0.last().copied().unwrap_or_else(|| el.seg(0));
        #[cfg(test)]
        let ignore_seg = self.faults.root_ignores_segment;
        #[cfg(not(test))]
        let ignore_seg = false;
        let same = slot.as_ref().is_some_and(|n| {
            if ignore_seg {
                self.extra(n.user).is_some_and(|e| self.corresponds(e, el))
            } else {
                self.fits(n, el, seg)
            }
        });
        if !same {
            if let Some(n) = slot.take() {
                self.release(n);
            }
            *slot = self.build(el, path.clone(), inherit, 0, parent);
        }
        let n = slot.as_mut()?;
        let layer = if deferred {
            self.extra(n.user)?.id.published()
        } else {
            0
        };
        let change = self.patch(pass, n, el, inherit, layer, !same, false);
        if !same || self.extra(n.user).is_some_and(|e| e.base.is_none()) {
            if let Some(e) = self.extra_mut(n.user) {
                e.base = Some(Box::new(n.style.clone()));
            }
            n.invalidate();
            return change.map(|_| engine::Change::Outer);
        }
        change
    }

    /// A new node for `el` at `path`, a child of `parent`, not resolved yet
    /// (the caller puts it in its home and patches it there); `None` for an
    /// element that is no node. A node built is a new node, with a new id.
    fn build(&mut self, el: &Element, path: NodePath, inherit: &Inherit, layer: u64, parent: u32) -> Option<Node> {
        let common = el.common()?;
        self.structure = true;
        let id = self.new_id(&path, el);
        let ev = Evidence::of(el);
        let mut extra = Extra::new(id, path.clone(), ev, inherit.clone(), layer, parent);
        let site = common.handlers.instance.map_or_else(
            || self.extra(parent).map_or_default(|e| e.site),
            crate::reactive::OwnerId::site,
        );
        extra.site = site;
        let under_scroll = self.extra(parent).is_some_and(|p| {
            let pinned = p.style.position == crate::style::Position::Absolute
                && p.element.common().is_some_and(|c| c.virtual_row.is_some());
            (p.row_stamp.is_row() && !pinned && p.style.sticky == crate::style::Sticky::default())
                || p.style.overflow_x == crate::style::Overflow::Scroll
                || p.style.overflow_y == crate::style::Overflow::Scroll
        });
        if common.virtual_row.is_some() || under_scroll {
            extra.row_stamp = engine::attr::RowStamp::new();
        }
        let row_stamp = extra.row_stamp;
        let u = self.alloc(Box::new(extra));
        self.by_id.insert(id, (u, Ident { path: path.clone(), ev }));
        self.by_path.insert(path, u);
        let mut node = Node::new(BoxStyle::default(), None);
        node.site = site;
        node.row_stamp = row_stamp;
        let current = super::mark_cause();
        node.mark_cause(if current == crate::profile::Cause::UNKNOWN {
            crate::profile::Cause::mount(site)
        } else {
            current
        });
        node.span_overlay = common.span.is_some();
        node.user = u;
        Some(node)
    }

    /// Bring `node` up to `el`; how far its change reaches, or `None` when
    /// it takes no space (it is offstage). A node whose element is the one
    /// it was patched from, with nothing marked on it, is not resolved
    /// again; its subtree is walked only where something below is marked,
    /// and skipped when nothing is.
    ///
    /// `hid`: an ancestor is offstage. What is marked waits until it is
    /// shown: a node patched from the element it was is left as it is; one
    /// whose element changed is resolved and its children reconciled (the
    /// structure kept eagerly, as Vue's `v-show` keeps patching), with no
    /// motion sampled, no list joined, no field claimed and no layer
    /// declared, and it stays marked to do those once shown.
    #[expect(clippy::too_many_arguments, reason = "a node, its element and what it inherits")]
    fn patch(
        &mut self,
        pass: &mut Pass<'_>,
        node: &mut Node,
        el: &Element,
        inherit: &Inherit,
        layer: u64,
        force: bool,
        hid: bool,
    ) -> Option<engine::Change> {
        let common = el.common()?;
        let u = node.user;
        if self.extra(u).is_some_and(|e| e.parent != super::NO_SLOT) {
            self.stats.scanned = self.stats.scanned.saturating_add(1);
        }
        let (same, own, below, offstage) = self.extra(u).map_or((false, need::RESOLVE, 0, false), |ex| {
            (
                el.ptr_eq(&ex.element) && ex.inherit.as_ref() == Some(inherit) && ex.layer == layer,
                ex.own,
                ex.below,
                ex.offstage,
            )
        });
        let shown = |change| (!offstage).then_some(change);
        if !force && same && (hid || own & need::RESOLVE == 0) {
            if hid || offstage || (own | below) & (need::RESOLVE | need::VISIT) == 0 {
                return shown(engine::Change::None);
            }
            if self.extra(u).is_some_and(|e| e.direct_children) {
                return self.walk_direct(pass, node, el, common);
            }
            return self.walk(pass, node, el, common);
        }
        // A provider above changed only what paints (its colour on hover):
        // the node takes it from what it provides itself, unresolved, and
        // passes it on to its children the same way. Only the text, icons
        // and inputs that show it are written again; nothing lays out.
        if !force
            && !hid
            && !offstage
            && own & need::RESOLVE == 0
            && let Some(ex) = self.extra_mut(u)
            && el.ptr_eq(&ex.element)
            && ex.layer == layer
            && ex.inherit.as_ref().is_some_and(|i| i.paints_as(inherit))
        {
            ex.repaint_content(inherit);
            self.visits.repainted = self.visits.repainted.saturating_add(1);
            return self.walk(pass, node, el, common);
        }
        self.visits.resolved = self.visits.resolved.saturating_add(1);
        let mut ex = self.take_extra(u)?;
        if ex.cause_pass == engine::attr::pass() {
            node.mark_cause(ex.cause);
        }
        if !el.ptr_eq(&ex.element) {
            node.mark_cause(common.range_cause);
        }
        let _site = crate::profile::wire::enter_node(ex.site, node.marked_cause(), node.row_stamp);
        let mut tracker = std::mem::take(&mut ex.resolve);
        let (probe, marks) = (*self.probe, Rc::clone(&self.marks));
        let policy = match &common.layer_read {
            Some(bound) => {
                // The outer Some means the live evaluation is held. A
                // first evaluation that panicked supplied no layer.
                if let Some(held) = self.held.get(&ex.path).and_then(|h| h.layer.as_ref()) {
                    held.clone()
                } else {
                    let hold = |o| crate::engine::hold(crate::engine::Site::Binding, o);
                    match hold(bound.owner).or_else(|| hold(common.held_by)) {
                        Some(crate::engine::Hold::Gone) => {
                            ex.layer_binding = None;
                            None
                        }
                        Some(_) => ex.layer_binding.as_mut().and_then(|b| b.hold()),
                        None => crate::reactive::run_owned(bound.owner, || {
                            super::binding::LayerBinding::evaluate(
                                &mut ex.layer_binding,
                                &bound.read,
                                probe,
                                &marks,
                                u,
                                need::RESOLVE,
                                Rc::ptr_eq,
                            )
                        }),
                    }
                }
            }
            None => {
                ex.layer_binding = None;
                common.handlers.layer.clone()
            }
        };
        let was_role = ex.behaviour.semantics.role;
        let was_hidden = ex.behaviour.inert || ex.behaviour.semantics.hidden || ex.invisible || ex.dormant;
        let was_index = ex.behaviour.semantics.row_index;
        let r = tracker.run(probe, &marks, u, need::RESOLVE, || {
            if let Some(list) = list_column(common) {
                list.watch_plan();
            }
            crate::TextRef::during_layout(common.text_ref, || {
                self.resolve_own(pass, node, el, common, inherit, layer, &mut ex, hid, policy)
            })
        });
        ex.resolve = tracker;
        // Dormant, with bound styles only paint reads: a write they read
        // asks for no frame until a pass shows it, and that pass resolves
        // it here again (ADR-0062). Not one motion keeps a state for: a
        // value changing starts its transition at the pass that sees it,
        // and that must be the pass of the write, not of the showing.
        self.marks.set_unshown(
            u,
            ex.dormant
                && !ex.motion
                && ex.style_binding.as_ref().is_none_or(|b| b.paints_only())
                && ex.span_bindings.iter().flatten().all(StyleBinding::paints_only),
        );
        if !hid {
            // Resolved with no hidden node above it: whatever the walks
            // of the hides and shows above left, its marks ask.
            self.marks.set_unseen(u, false);
        }
        let visibility_changed = offstage != r.hidden
            || was_hidden != (ex.behaviour.inert || ex.behaviour.semantics.hidden || ex.invisible || ex.dormant);
        if common.virtual_row.is_some()
            && (!ex.element.ptr_eq(el) || was_index != ex.behaviour.semantics.row_index || visibility_changed)
        {
            self.row_nominees.insert(u);
        }
        if was_role != ex.behaviour.semantics.role || visibility_changed {
            let mut up = ex.parent;
            while let Some(parent) = self.extra(up) {
                if parent.element.common().is_some_and(|c| c.virtual_row.is_some()) {
                    self.row_nominees.insert(up);
                    break;
                }
                up = parent.parent;
            }
        }
        // Hidden, or below a hidden node: what only a shown node does waits.
        let quiet = r.hidden || hid;
        self.set_exit_root(u, ex.element.common().and_then(|c| c.exit_root), common.exit_root);
        if quiet
            && !self.detached
            && let Some(o) = common.exit_root
        {
            self.exit_nominees.insert(o);
        }
        // What it passes on changed: a change of what paints alone reaches
        // its children unresolved (above), any other resolves them.
        let mine_changed = ex.inherit.is_none() || !ex.mine.paints_as(&r.mine);
        ex.mine = r.mine;
        ex.element = el.clone();
        ex.inherit = Some(inherit.clone());
        ex.offstage = r.hidden;
        let visit = !quiet
            && (!common.joins.is_empty()
                || el
                    .kids()
                    .is_some_and(|k| k.iter().any(|c| matches!(c, Element::Deferred(_)))));
        ex.own = (ex.own & !(need::RESOLVE | need::VISIT)) | need::PLACE;
        if visit {
            ex.own |= need::VISIT;
        }
        if !quiet && ex.motion && pass.motion.busy(ex.id) {
            // What moves is sampled again next pass.
            ex.own |= need::RESOLVE;
        }
        if hid {
            // Resolved again once shown, for what a shown node does.
            ex.own |= need::RESOLVE;
        }
        // Found by its focus while shown: a hidden one does not take the
        // handle from a shown one showing it.
        if let Some(f) = ex.focus_id.filter(|_| !quiet) {
            self.by_focus.insert(f, u);
        }
        let path = ex.path.clone();
        let mine = ex.mine.clone();
        let paragraph_children = ex.paragraph_children.clone();
        self.put_extra(u, ex);

        // What changes below a hidden node changes no frame.
        let structure_before = self.structure;
        let (structure, children) = match paragraph_children.as_deref().or_else(|| el.kids()) {
            Some(kids) => self.patch_children(pass, node, kids, &path, &mine, layer, force || mine_changed, quiet),
            None => {
                let gone = !node.children.is_empty() || !node.offstage.is_empty();
                self.release_all(std::mem::take(&mut node.children));
                self.release_all(std::mem::take(&mut node.offstage));
                // No kids, so no layer: each it held goes.
                self.match_layers(u, &[], None);
                (gone, engine::Change::None)
            }
        };
        if quiet {
            self.structure = structure_before;
        }
        if r.hidden && !offstage {
            // Hidden now: it and what it holds leave the frame, retained.
            self.withdraw_subtree(node, pass.motion);
        }
        if r.hidden != offstage {
            // What it holds is seen by no one while it is hidden, and by
            // the frame again once it is shown (ADR-0062).
            self.set_unseen(node, false, r.hidden);
        }
        let objects = self.lay_objects(node, el);
        self.sum_below(node);
        let list_changed = self.place_list_origin(node, common);
        let content = r.leaf_changed || structure || objects || list_changed;
        let change = if quiet {
            node.settle_unlaid(r.style_changed, content, children)
        } else {
            node.settle(r.style_changed, content, children)
        };
        (!r.hidden).then_some(change)
    }

    fn place_list_origin(&self, node: &mut Node, common: &Common) -> bool {
        let origin = list_column(common).map(|list| {
            let children = node.children.iter().enumerate().filter_map(|(i, child)| {
                let extra = self.extra(child.user)?;
                if matches!(child.item.slot, engine::Slot::Overlay(_)) {
                    return None;
                }
                Some((i, extra.seg().element_key()?))
            });
            crate::reactive::untracked(|| list.layout_origin(children, self.detached))
        });
        let changed = node.list_origin != origin;
        node.list_origin = origin;
        changed
    }

    /// Set which of a paragraph's atomic inlines took space (are its
    /// node's children) in its leaf; whether that changed.
    fn lay_objects(&self, node: &mut Node, el: &Element) -> bool {
        let Element::Text(t) = el else { return false };
        let Some(Leaf::Text { objects, .. }) = &mut node.leaf else {
            return false;
        };
        // Compared where they lie; written into the vector it had.
        if objects.len() == t.kind.objects.len() && self.laid(&node.children, t).eq(objects.iter().copied()) {
            return false;
        }
        objects.clear();
        objects.extend(self.laid(&node.children, t));
        true
    }

    /// Each of paragraph `t`'s atomic inlines, and whether it took space.
    /// `children` are those that did, in order: an inline took space when
    /// it is the next child.
    fn laid<'a>(
        &'a self,
        children: &'a [Node],
        t: &'a crate::element::Text,
    ) -> impl Iterator<Item = leaf::Object> + 'a {
        let mut next = children
            .iter()
            .filter(|child| !child.span_overlay)
            .map(|c| self.extra(c.user).and_then(|e| e.path.0.last().copied()))
            .peekable();
        t.kind
            .children
            .iter()
            .enumerate()
            .filter(|(_, kid)| !kid.common().is_some_and(|common| common.span.is_some()))
            .zip(&t.kind.objects)
            .map(move |((i, kid), &at)| {
                let seg = kid.seg(i);
                let laid = next.next_if(|s| *s == Some(seg)).is_some();
                leaf::Object { at, laid }
            })
    }

    /// Recount what `node`'s subtree needs from its children: all of what
    /// its children in flow need, and of its offstage children only their
    /// own resolve (one may be shown again); what waits below an offstage
    /// child is not walked to (a hidden subtree costs no visit).
    fn sum_below(&mut self, node: &Node) {
        self.stats.scanned = self
            .stats
            .scanned
            .saturating_add(u64::try_from(node.children.len().saturating_add(node.offstage.len())).unwrap_or(u64::MAX));
        let shown = node
            .children
            .iter()
            .fold(0, |b, c| b | self.extra(c.user).map_or(0, |e| e.own | e.below));
        let offstage = node
            .offstage
            .iter()
            .fold(0, |b, c| b | self.extra(c.user).map_or(0, |e| e.own & need::RESOLVE));
        let Some(e) = self.extra_mut(node.user) else { return };
        let element = e.element.clone();
        let paragraph_children = e.paragraph_children.clone();
        let mut index = std::mem::take(&mut e.patch_slots);
        index.dirty.clear();
        index.homes.clear();
        let mixed = !node.offstage.is_empty();
        let direct = e.layers.is_empty()
            && paragraph_children
                .as_deref()
                .or_else(|| element.kids())
                .is_some_and(|kids| {
                    if kids.len() != node.children.len().saturating_add(node.offstage.len()) {
                        return false;
                    }
                    let (mut shown, mut off) = (0_usize, 0_usize);
                    for (declared, kid) in kids.iter().enumerate() {
                        let (child, home) =
                            if let Some(c) = node.children.get(shown).filter(|c| self.patched_from(c, kid)) {
                                let home = super::ChildHome::Shown(shown);
                                shown = shown.saturating_add(1);
                                (c, home)
                            } else if let Some(c) = node.offstage.get(off).filter(|c| self.patched_from(c, kid)) {
                                let home = super::ChildHome::Offstage(off);
                                off = off.saturating_add(1);
                                (c, home)
                            } else {
                                return false;
                            };
                        if mixed {
                            index.homes.push(home);
                        }
                        if let Some(ex) = self.extra_mut(child.user) {
                            ex.parent_index = declared;
                            let needs = if ex.offstage {
                                ex.own & need::RESOLVE
                            } else {
                                ex.own | ex.below
                            };
                            if needs & (need::VISIT | need::RESOLVE) != 0 {
                                index.dirty.push(declared);
                            }
                        }
                    }
                    true
                });
        if let Some(e) = self.extra_mut(node.user) {
            e.direct_children = direct;
            e.patch_slots = index;
            e.below = shown | offstage;
        }
    }

    /// Hand on the layer the `held`-th deferred kid `d` of slot `declarer`
    /// declares (its root at `path`), to lay out once this tree is.
    fn declare(
        pass: &mut Pass<'_>,
        declarer: u32,
        held: usize,
        d: &Rc<crate::element::Deferred>,
        path: NodePath,
        mine: &Inherit,
    ) {
        pass.todo.push_back(LayerTodo {
            deferred: Rc::clone(d),
            path,
            declarer,
            held,
            inert: mine.inert,
            disabled: mine.disabled,
        });
    }

    /// Reconcile slot `declarer`'s held layers to the deferred kids among
    /// `kids`, in declared order: each kid keeps the held layer at its
    /// segment that stands for its content, else holds a new one; held
    /// layers no kid declares now go, at once. The decision is the
    /// declaring node's alone, as releasing a child that went is its
    /// parent's. `pool`: the node's old children (a test's fault looks
    /// there too).
    ///
    /// Then each held layer that keeps a node is handled this pass, one
    /// way or the other, never neither (D046, rule 1): `placed`, the
    /// declarer will be placed, so each is declared (the layer loop renews
    /// and places it); else each is patched where it is held, quiet (as
    /// below a hidden node), its placement let go if anything changed. One
    /// first declared while unplaced stays unbuilt until it is placed.
    /// `path` and `mine`: the declarer's path and what it passes on.
    #[expect(clippy::too_many_arguments, reason = "a declarer, its kids and how it stands")]
    fn hold_layers(
        &mut self,
        pass: &mut Pass<'_>,
        declarer: u32,
        kids: &[Element],
        pool: Option<&mut Vec<Option<Node>>>,
        placed: bool,
        path: &NodePath,
        mine: &Inherit,
    ) {
        self.match_layers(declarer, kids, pool);
        #[cfg(test)]
        if !placed && self.faults.unplaced_layers_wait {
            return;
        }
        if !placed {
            self.patch_unplaced_layers(pass, declarer, kids, mine);
            return;
        }
        let mut held = 0_usize;
        for (i, kid) in kids.iter().enumerate() {
            let Element::Deferred(d) = kid else { continue };
            let k = held;
            held = held.saturating_add(1);
            if self
                .extra(declarer)
                .and_then(|e| e.layers.get(k))
                .is_none_or(|h| h.placement != Positioning::InFlow)
            {
                let at = self.layer_path(declarer, k, path, kid.seg(i));
                Self::declare(pass, declarer, k, d, at, mine);
            }
        }
    }

    /// The path of the `held`-th layer of slot `declarer`, under `path` at
    /// `seg`: the one it was last declared at while that is the same, else
    /// made and kept for the next pass.
    fn layer_path(&mut self, declarer: u32, held: usize, path: &NodePath, seg: PathSeg) -> NodePath {
        let Some(h) = self.extra_mut(declarer).and_then(|e| e.layers.get_mut(held)) else {
            return path.child(seg);
        };
        if let Some(kept) = h.path.as_ref()
            && kept
                .0
                .split_last()
                .is_some_and(|(last, up)| *last == seg && *up == *path.0)
        {
            return kept.clone();
        }
        let made = path.child(seg);
        h.path = Some(made.clone());
        made
    }

    fn patch_unplaced_layers(&mut self, pass: &mut Pass<'_>, declarer: u32, kids: &[Element], mine: &Inherit) {
        let Some(owner) = self.extra_mut(declarer) else { return };
        if owner.layers.is_empty() {
            return;
        }
        // match_layers put these slots in declaration order. Borrow their
        // existing heap storage while patching descendants, then restore it
        // before an unwind reaches tree repair.
        let mut layers = std::mem::take(&mut owner.layers);
        let ran = crate::engine::attempt(|| {
            let deferred = kids.iter().filter_map(|kid| match kid {
                Element::Deferred(d) => Some(d),
                _ => None,
            });
            for (held, d) in layers.iter_mut().zip(deferred) {
                if held.placement == Positioning::InFlow {
                    continue;
                }
                self.clear_span_placement(d);
                let memo = held.memo.take();
                if self.patch_unplaced_layer(pass, held.node.as_mut(), &mut held.unbuilt, d, mine)
                    == Some(engine::Change::None)
                {
                    held.memo = memo;
                }
            }
        });
        if let Some(owner) = self.extra_mut(declarer) {
            owner.layers = layers;
        } else {
            for layer in layers {
                self.release_layer(layer);
            }
        }
        if let Err(failed) = ran {
            failed.go_on();
        }
    }

    pub(super) fn patch_unplaced_layer(
        &mut self,
        pass: &mut Pass<'_>,
        slot: Option<&mut Node>,
        unbuilt: &mut Option<Element>,
        deferred: &crate::Deferred,
        mine: &Inherit,
    ) -> Option<engine::Change> {
        let Some(node) = slot else {
            if !self.detached && unbuilt.as_ref().is_none_or(|was| !was.ptr_eq(&deferred.child)) {
                *unbuilt = Some(deferred.child.clone());
                self.nominate_unbuilt_exits(&deferred.child);
            }
            return None;
        };
        let extra = self.extra(node.user);
        let layer = extra.map_or(0, |e| e.layer);
        let inherit = extra.and_then(|e| e.inherit.clone()).unwrap_or_else(|| Inherit {
            invisible: true,
            ..mine.clone()
        });
        self.patch(pass, node, &deferred.child, &inherit, layer, false, true)
    }

    pub(super) fn clear_span_placement(&self, deferred: &crate::Deferred) {
        if matches!(deferred.anchor, crate::element::LayerAnchor::Span { .. }) {
            self.clear_layer_placement(deferred.placed);
        }
    }

    pub(super) fn clear_layer_placement(&self, report: Option<crate::Signal<Option<crate::placement::Placement>>>) {
        if !self.detached
            && let Some(report) = report.filter(crate::Signal::is_alive)
        {
            crate::reactive::untracked(|| report.set(None));
        }
    }

    pub(super) fn withdraw_subtree(&mut self, node: &Node, motion: &mut crate::Motion) {
        if !self.detached {
            // A retained descendant may not be patched during this hide.
            // Its layer won't reach the placement loop to clear its report.
            self.clear_span_placements_below(node);
        }
        let mut nominees = std::mem::take(&mut self.exit_nominees);
        let mut retired = std::mem::take(&mut self.retired_frame);
        self.leave_frame(node, motion, false, &mut nominees, &mut retired);
        self.retired_frame = retired;
        self.exit_nominees = nominees;
    }

    fn clear_span_placements_below(&self, node: &Node) {
        if let Some(extra) = self.extra(node.user)
            && !extra.layers.is_empty()
        {
            let kids = extra.paragraph_children.as_deref().or_else(|| extra.element.kids());
            for child in kids.into_iter().flatten() {
                if let Element::Deferred(deferred) = child {
                    self.clear_span_placement(deferred);
                }
            }
            for held in extra.layers.iter().filter_map(|held| held.node.as_ref()) {
                self.clear_span_placements_below(held);
            }
        }
        for child in &node.children {
            self.clear_span_placements_below(child);
        }
    }

    /// An unbuilt layer has no retained slots. Its resolved declaration
    /// still contains the output roots of any nested control nodes. Visit
    /// them without resolving bindings or creating layout nodes.
    fn nominate_unbuilt_exits(&mut self, root: &Element) {
        let mut todo = vec![root];
        while let Some(el) = todo.pop() {
            if let Element::Deferred(d) = el {
                todo.push(&d.child);
            } else {
                if let Some(owner) = el.common().and_then(|c| c.exit_root) {
                    self.exit_nominees.insert(owner);
                }
                if let Some(kids) = el.kids() {
                    todo.extend(kids);
                }
            }
        }
    }

    /// Match slot `declarer`'s held layers to the deferred kids among
    /// `kids` (the first half of [`Self::hold_layers`]).
    fn match_layers(&mut self, declarer: u32, kids: &[Element], pool: Option<&mut Vec<Option<Node>>>) {
        let Some(ex) = self.extra_mut(declarer) else { return };
        let mut held = std::mem::take(&mut ex.layers);
        let mut k = 0_usize;
        let mut aligned = true;
        for (i, kid) in kids.iter().enumerate() {
            let Element::Deferred(d) = kid else { continue };
            let seg = kid.seg(i);
            aligned &= held.get(k).is_some_and(|h| {
                h.seg == seg && h.report == d.placed && h.node.as_ref().is_none_or(|n| self.fits(n, &d.child, seg))
            });
            k = k.saturating_add(1);
        }
        if aligned && held.len() == k {
            if let Some(ex) = self.extra_mut(declarer) {
                ex.layers = held;
            }
            return;
        }
        #[cfg(test)]
        let merge = self.faults.merge_layer_lists;
        #[cfg(not(test))]
        let merge = false;
        let mut pool = pool;
        let mut now: Vec<HeldLayer> = Vec::with_capacity(k);
        for (i, kid) in kids.iter().enumerate() {
            let Element::Deferred(d) = kid else { continue };
            let seg = kid.seg(i);
            let at = held
                .iter()
                .position(|h| h.seg == seg && h.node.as_ref().is_none_or(|n| self.fits(n, &d.child, seg)));
            let mut layer = match at {
                Some(at) => held.remove(at),
                None => {
                    // The fault: an in-flow or offstage child at the
                    // segment stands for the layer's root.
                    let node = if merge {
                        pool.as_deref_mut().and_then(|p| {
                            let at = p
                                .iter()
                                .position(|n| n.as_ref().is_some_and(|n| self.fits(n, &d.child, seg)))?;
                            p.get_mut(at)?.take()
                        })
                    } else {
                        None
                    };
                    HeldLayer {
                        seg,
                        placement: d.positioning,
                        report: d.placed,
                        binding: None,
                        binding_root: None,
                        inline_child: None,
                        node,
                        unbuilt: None,
                        memo: None,
                        span_anchor: None,
                        path: None,
                        opened: 0,
                    }
                }
            };
            self.update_layer_report(&mut layer, d.placed);
            now.push(layer);
        }
        for h in held {
            self.release_layer(h);
        }
        if let Some(ex) = self.extra_mut(declarer) {
            ex.layers = now;
        }
    }

    fn update_layer_report(
        &self,
        layer: &mut HeldLayer,
        report: Option<crate::Signal<Option<crate::placement::Placement>>>,
    ) {
        if layer.report != report {
            self.clear_layer_placement(std::mem::replace(&mut layer.report, report));
        }
    }

    /// Put each of `node`'s retained children (in flow and offstage, each
    /// list in declared order, each node patched from its kid in `kids`)
    /// back in the list its last resolve says, in declared order: a child
    /// hidden or shown moves between the two lists, nothing else changes.
    /// Into the tree's spare lists, swapped with the node's: nothing is
    /// allocated once they have grown.
    fn rehome<'a>(&mut self, node: &mut Node, kids: impl IntoIterator<Item = &'a Element>) {
        self.structure = true;
        let (mut shown, mut off) = std::mem::take(&mut self.spare_homes);
        shown.clear();
        off.clear();
        {
            let mut c = node.children.drain(..).peekable();
            let mut o = node.offstage.drain(..).peekable();
            for kid in kids {
                if matches!(kid, Element::Deferred(_)) || kid.common().is_none() {
                    continue;
                }
                let n = if c.peek().is_some_and(|n| self.patched_from(n, kid)) {
                    c.next()
                } else if o.peek().is_some_and(|n| self.patched_from(n, kid)) {
                    o.next()
                } else {
                    None
                };
                if let Some(n) = n {
                    if self.extra(n.user).is_some_and(|e| e.offstage) {
                        off.push(n);
                    } else {
                        shown.push(n);
                    }
                }
            }
            // None is left (each was patched from its kid); kept if so.
            for n in c.chain(o) {
                if self.extra(n.user).is_some_and(|e| e.offstage) {
                    off.push(n);
                } else {
                    shown.push(n);
                }
            }
        }
        std::mem::swap(&mut node.children, &mut shown);
        std::mem::swap(&mut node.offstage, &mut off);
        self.drop_offstage_fault(node);
        self.spare_homes = (shown, off);
    }

    /// The test fault (d): offstage children released, not retained.
    fn drop_offstage_fault(&mut self, node: &mut Node) {
        #[cfg(test)]
        if self.faults.drop_offstage {
            for n in std::mem::take(&mut node.offstage) {
                self.release(n);
            }
        }
        let _ = node;
    }

    fn walk_direct(
        &mut self,
        pass: &mut Pass<'_>,
        node: &mut Node,
        el: &Element,
        common: &Common,
    ) -> Option<engine::Change> {
        self.visits.walked = self.visits.walked.saturating_add(1);
        if !common.joins.is_empty() {
            self.joining.push(node.user);
        }
        let e = self.extra_mut(node.user)?;
        let mine = e.mine.clone();
        let layer = e.layer;
        let paragraph_children = e.paragraph_children.clone();
        let mut index = std::mem::take(&mut e.patch_slots);
        index.dirty.sort_unstable();
        let kids = paragraph_children.as_deref().or_else(|| el.kids())?;
        let mut reach = engine::Change::None;
        let mut below = e.below & need::PLACE;
        let mut moved = false;
        #[cfg(test)]
        if self.faults.drop_patch_slot {
            index.dirty.pop();
        }
        index.dirty.retain(|slot| {
            let i = *slot;
            let Some(kid) = kids.get(i) else { return false };
            let home = index.homes.get(i).copied().unwrap_or(super::ChildHome::Shown(i));
            let child = match home {
                super::ChildHome::Shown(at) => node.children.get_mut(at),
                super::ChildHome::Offstage(at) => node.offstage.get_mut(at),
            };
            let Some(child) = child else { return false };
            let id = child.user;
            match (home, self.patch(pass, child, kid, &mine, layer, false, false)) {
                (super::ChildHome::Shown(at), Some(change)) => reach = reach.max(node.settle_child(at, change)),
                (super::ChildHome::Offstage(_), None) => {}
                _ => moved = true,
            }
            let needs = self.extra(id).map_or(0, |e| {
                if e.offstage {
                    e.own & need::RESOLVE
                } else {
                    e.own | e.below
                }
            });
            below |= needs;
            needs & (need::VISIT | need::RESOLVE) != 0
        });
        if moved {
            self.rehome(node, kids.iter());
        }
        let objects = self.lay_objects(node, el);
        let list_changed = self.place_list_origin(node, common);
        if moved || objects || list_changed {
            self.extra_mut(node.user)?.patch_slots = index;
            self.sum_below(node);
            return Some(node.settle(false, true, reach));
        }
        let e = self.extra_mut(node.user)?;
        e.below = below;
        e.patch_slots = index;
        Some(reach)
    }

    /// Walk a node that needs nothing itself to the children that need
    /// something, running what it does each pass (joining its lists,
    /// handing on its deferred subtrees). Its element is the one it was
    /// patched from, so each of its children is the next of its list in
    /// flow or of its offstage list patched from the kid: a merge of the
    /// two in declared order.
    fn walk(&mut self, pass: &mut Pass<'_>, node: &mut Node, el: &Element, common: &Common) -> Option<engine::Change> {
        self.visits.walked = self.visits.walked.saturating_add(1);
        if !common.joins.is_empty() {
            self.joining.push(node.user);
        }
        let paragraph_children = self.extra(node.user).and_then(|e| e.paragraph_children.clone());
        let Some(all) = paragraph_children.as_deref().or_else(|| el.kids()) else {
            return Some(engine::Change::None);
        };
        let Some((path, mine, layer)) = self.extra(node.user).map(|e| (e.path.clone(), e.mine.clone(), e.layer)) else {
            return Some(engine::Change::None);
        };
        let declares = all.iter().any(|k| matches!(k, Element::Deferred(_)));
        if self.relocatable(node.user, all) {
            let (structure, reach) = self.patch_children(pass, node, all, &path, &mine, layer, false, false);
            let objects = self.lay_objects(node, el);
            self.sum_below(node);
            let list_changed = self.place_list_origin(node, common);
            return Some(node.settle(false, structure || objects || list_changed, reach));
        }
        if declares || self.extra(node.user).is_some_and(|e| !e.layers.is_empty()) {
            // Walked, so shown and placed: its layers are declared.
            self.hold_layers(pass, node.user, all, None, true, &path, &mine);
        }
        let (mut ci, mut oi) = (0_usize, 0_usize);
        let mut reach = engine::Change::None;
        let mut moved = false;
        for kid in all {
            if matches!(kid, Element::Deferred(_)) || kid.common().is_none() {
                continue;
            }
            if node.children.get(ci).is_some_and(|c| self.patched_from(c, kid)) {
                let Some(c) = node.children.get_mut(ci) else { continue };
                ci = ci.saturating_add(1);
                match self.patch(pass, c, kid, &mine, layer, false, false) {
                    Some(change) => reach = reach.max(change),
                    None => moved = true,
                }
            } else if node.offstage.get(oi).is_some_and(|c| self.patched_from(c, kid)) {
                let Some(c) = node.offstage.get_mut(oi) else { continue };
                oi = oi.saturating_add(1);
                if self.patch(pass, c, kid, &mine, layer, false, false).is_some() {
                    moved = true;
                }
            }
        }
        if moved {
            self.rehome(node, all);
        }
        let list_changed = self.place_list_origin(node, common);
        let structure = self.lay_objects(node, el) || moved || list_changed;
        self.sum_below(node);
        if !structure && reach == engine::Change::None {
            return Some(engine::Change::None);
        }
        Some(node.settle(false, structure, reach))
    }

    /// Resolve `el`'s own style and content into `node` and `ex`: what
    /// changed, and whether it now takes no space. Resolved fully either
    /// way, so showing it again builds nothing; hidden (or `hid`, below a
    /// hidden node) it samples no motion, joins no list and claims no
    /// field.
    #[expect(clippy::too_many_arguments, reason = "a node, its element and what it inherits")]
    fn resolve_own(
        &mut self,
        pass: &mut Pass<'_>,
        node: &mut Node,
        el: &Element,
        common: &Common,
        inherit: &Inherit,
        layer: u64,
        ex: &mut Extra,
        hid: bool,
        policy: Option<Rc<crate::Layer>>,
    ) -> Resolved {
        let u = node.user;
        // A leaving copy's bindings ask the gate for its row's owner as they
        // would run (ADR-0036, K4d): held, each keeps what it gave.
        let _held = super::binding::Holding::enter(common.held_by);
        // The one order a node resolves in, so each binding reads the
        // node's flags bound and as they are (never an unbound handle,
        // whose late bind would be a write from the frame):
        //   1. bind its handle and write the flags that come from no
        //      attribute, `disabled` and `opens_popup` as they last resolved;
        //   2. run its attribute phase;
        //   3. write the flags that come from attributes (those two), if
        //      the phase changed them;
        //   4. run its style phase ([`Self::resolve_style`]).
        let (fixed, bound) = common.attrs_to_resolve();
        let was = ex.attr_binding.as_deref().map_or(fixed, AttrBinding::attrs);
        let was = (
            inherit.disabled || was.disabled,
            was.semantics.announce.has_popup.is_some(),
        );
        let declared_focus = focus_of(common, ex.id);
        let focus = declared_focus.or_else(|| {
            let layer = policy.as_ref()?;
            let region = FocusHandle::for_node(ex.id);
            // Releasing the scope leaves its fallback focus on the mounted
            // region until focus moves away.
            (layer.scope.is_some() || pass.state.focused == Some(region.id())).then_some(region)
        });
        let focused = focus.is_some_and(|h| Some(h.id()) == pass.state.focused);
        self.bind_flags(pass.state, el, common, was, ex, layer, focused);
        // Its attributes (ADR-0026's accessibility binding phase): the
        // fixed ones, each bound one written over them as its closure last
        // gave, run again here only when what it read changed.
        let attrs_changed = if bound.is_empty() {
            ex.attr_binding = None;
            false
        } else {
            let same = el.ptr_eq(&ex.element);
            // A cold build writes what the live node holds over a run
            // that panicked.
            let held = self.held.get(&ex.path).map_or(&[][..], |h| h.attrs.as_slice());
            ex.attr_binding
                .get_or_insert_with(|| Box::new(AttrBinding::new(&self.marks, u)))
                .resolve(fixed, bound, same, held)
        };
        let attrs = ex.attr_binding.as_deref().map_or(fixed, AttrBinding::attrs);
        let (own_disabled, own_inert, own_dormant, own_passes, tab_reversed, window_drag) = (
            attrs.disabled,
            attrs.inert,
            attrs.dormant(),
            attrs.pass_through_all,
            attrs.tab_reversed,
            attrs.window_drag,
        );
        let passes_secondary = attrs.passes_secondary;
        let secondary_first = attrs.secondary_first;
        let unselectable = attrs.unselectable;
        let disabled = inherit.disabled || own_disabled;
        let now = (disabled, attrs.semantics.announce.has_popup.is_some());
        if now != was {
            self.bind_flags(pass.state, el, common, now, ex, layer, focused);
        }
        let mut style = self.resolve_style(common, ex, u);
        match &self.trial {
            Some(super::TrialStyle::Width(path, width)) if path == &ex.path => style.width = crate::style::px(*width),
            Some(super::TrialStyle::Hide(path)) if path == &ex.path => style.display = Display::None,
            Some(super::TrialStyle::FontScale(k)) => {
                // Scale declarations once. Descendants already inherit scaled values.
                let t = &mut style.content.text;
                if ex.path == self.root_path {
                    t.size.get_or_insert(inherit.text.size);
                }
                if let Some(size) = &mut t.size {
                    *size *= *k;
                }
                if let Some(crate::style::LineHeight::Px(height)) = &mut t.line_height {
                    *height *= *k;
                }
            }
            _ => {}
        }
        // A leaving row's own element plays its exit; one a nested control
        // node's branch made stays as it was (D486).
        if common.exit_of.is_some() {
            crate::component::leave_style(&mut style);
        }
        let hidden = style.display == Display::None;
        let quiet = hidden || hid;
        if common.marks.is_some() || common.text_ref.is_some() {
            let annotations = ex.annotations.get_or_insert_with(Box::default);
            if annotations.write.is_some() && annotations.mark_write().is_none() {
                annotations.write = None;
            }
        } else {
            ex.annotations = None;
        }
        if !quiet {
            if !common.joins.is_empty() {
                self.joining.push(u);
            }
            if ex.motion && pass.motion.busy(ex.id) {
                crate::profile::wire::caused(crate::profile::CauseKind::Animation);
            }
            let sampled = pass
                .motion
                .sample(ex.id, &ex.path, &mut style, common.exit_of.is_some());
            ex.translating = sampled.translating;
            ex.curves = sampled.curves;
            ex.motion |= sampled.kept;
            ex.measures = sampled.measures;
        }
        // The content provided to it with what it provides itself, in its
        // direction (which alone flows to every node).
        let mut text = ResolvedText {
            direction: style.direction.unwrap_or(inherit.text.direction),
            ..style.content_in(&inherit.text)
        };
        ex.provides = style.content;
        ex.takes_decorations = style.takes_decorations();
        let invisible = inherit.invisible || style.invisible;
        let dormant = inherit.dormant || own_dormant;
        if matches!(el, Element::Input(_)) && style.cursor.is_none() {
            style.cursor = Some(Cursor::Text);
        }
        if style.sticky != crate::style::Sticky::default()
            || style.overflow_x == crate::style::Overflow::Scroll
            || style.overflow_y == crate::style::Overflow::Scroll
            || (common.virtual_row.is_some() && style.position == crate::style::Position::Absolute)
        {
            node.row_stamp = Default::default();
        } else {
            node.row_stamp = ex.row_stamp;
        }
        let mut b = style.box_style(text.direction);
        b.width_ignores_content = common.width_ignores_content;
        b.border_style = crate::style::BorderStyle::Solid;
        if matches!(el, Element::Icon(_)) {
            // Written after `settled`, so admitted here (D462 (4)).
            let size = Len::Px(crate::layout::engine::style_length(text.icon_size));
            if style.width == Length::Auto {
                b.size.width = size;
            }
            if style.height == Length::Auto {
                b.size.height = size;
            }
        }
        if style.inline && inherit.block && style.justify_self.is_none() {
            b.justify_self = Some(taffy::AlignItems::START);
        }
        // Its typed container and its slot in a typed parent (ADR-0027):
        // what its parent reads of it beside its style, so a change is one.
        let item = if common.virtual_row.is_some() && b.position == taffy::Position::Absolute {
            engine::Item::of(engine::Slot::Overlay(engine::Anchor::FILL))
        } else {
            common.slot.unwrap_or_default()
        };
        let typed_changed = node.typed != common.typed || node.item != item;
        if typed_changed {
            node.typed = common.typed;
            node.item = item;
        }
        let box_changed = match &mut ex.base {
            Some(base) => {
                let changed = **base != b;
                if changed {
                    (**base).clone_from(&b);
                    node.style = b;
                }
                changed
            }
            None => {
                let changed = node.style != b;
                if changed {
                    node.style = b;
                }
                changed
            }
        };
        let style_changed = box_changed || typed_changed;

        #[cfg(debug_assertions)]
        let was_bound = ex.text_binding.is_some();
        let bound_text = match el {
            Element::Text(n) if let Some(f) = &n.kind.bound => {
                let held = self.held.get(&ex.path).and_then(|h| h.text.clone());
                Some(match held {
                    Some(previous) => previous.unwrap_or_default(),
                    None => {
                        let binding = ex
                            .text_binding
                            .get_or_insert_with(|| Box::new(Tracked::new(&self.marks, u)));
                        crate::reactive::run_owned(n.kind.bound_owner, || {
                            binding.get_compared(
                                f,
                                &|| crate::element::BoundText::from_spans(f(), n.kind.bound_owner),
                                super::binding::same_bound_text,
                            )
                        })
                        .unwrap_or_default()
                    }
                })
            }
            _ => {
                ex.text_binding = None;
                None
            }
        };
        let specs = match (el, &bound_text) {
            (_, Some(t)) => t.spans.as_deref().unwrap_or_default(),
            (Element::Text(n), None) => n.kind.spans.as_slice(),
            _ => &[],
        };
        #[cfg(debug_assertions)]
        if let Some(r) = self.referee.as_deref_mut()
            && (bound_text.is_some() || was_bound)
        {
            r.bound_spans(&ex.path, bound_text.as_ref().and_then(|t| t.spans.as_ref()));
        }
        // What it holds. A span's bound properties replay here, under
        // the paragraph's own trackers: a signal they read resolves the
        // paragraph, not the instance that built it.
        // Into the buffer it kept from its last resolve: a span's colour
        // changing allocates nothing for it.
        let mut bound_spans = std::mem::take(&mut ex.span_styles);
        bound_spans.clear();
        if specs.iter().any(|sp| !sp.bindings.is_empty()) {
            ex.span_bindings.resize_with(specs.len(), || None);
            // A cold build reuses each span's held writes, the rest run.
            let held = self.held.get(&ex.path).map(|h| h.spans.as_slice()).unwrap_or_default();
            let styles = specs
                .iter()
                .zip(ex.span_bindings.iter_mut())
                .enumerate()
                .map(|(k, (sp, b))| {
                    // A span that no longer binds drops its trackers:
                    // what its old closures read resolves nothing.
                    let Some(ops) = sp.bindings.ops() else {
                        *b = None;
                        return None;
                    };
                    let held = held
                        .iter()
                        .find(|(at, _)| *at == k)
                        .map_or(&[][..], |(_, h)| h.as_slice());
                    Some(
                        b.get_or_insert_with(|| StyleBinding::new(&self.marks, u))
                            .get(ops, &sp.style, held),
                    )
                });
            bound_spans.extend(styles);
        } else {
            ex.span_bindings.clear();
        }
        ex.span_content.clear();
        // Into the buffer it kept from its last resolve: runs resolved
        // again equal are compared there, and nothing is allocated.
        let mut runs = std::mem::take(&mut ex.runs);
        runs.clear();
        {
            runs.extend(specs.iter().enumerate().map(|(k, sp)| {
                let own = match bound_spans.get(k).and_then(Option::as_ref) {
                    Some(st) => st,
                    None => &sp.style,
                };
                ex.span_content.push(own.content);
                Run {
                    range: sp.range.clone(),
                    text: Run::style_in(&text, &own.content),
                    background: own.background,
                    radius: own.shape.radii().top_left.max(0.0),
                    padding: own.padding,
                }
            }));
        }
        let cursor_of = |k, sp: &crate::element::SpanSpec| {
            bound_spans
                .get(k)
                .and_then(Option::as_ref)
                .map_or(sp.style.cursor, |st: &Style| st.cursor)
        };
        if specs.iter().any(|s| s.node.is_some()) {
            let spans = || {
                specs
                    .iter()
                    .enumerate()
                    .filter_map(|(k, s)| Some((s.node.as_ref()?, cursor_of(k, s))))
            };
            let children = || {
                let mut cursors = spans();
                el.kids()
                    .unwrap_or_default()
                    .iter()
                    .map(move |kid| {
                        let cursor = kid.common().and_then(|c| {
                            c.span.as_ref()?;
                            Some(cursors.next().map_or(c.style.cursor, |(_, cursor)| cursor))
                        });
                        (kid, cursor)
                    })
                    .chain(
                        bound_text
                            .is_some()
                            .then(|| spans().map(|(kid, cursor)| (kid, Some(cursor))))
                            .into_iter()
                            .flatten(),
                    )
            };
            if ex.paragraph_children.as_ref().is_none_or(|previous| {
                let ordinary = || previous.iter().take_while(|el| !is_mark_child(el));
                children().count() != ordinary().count()
                    || !children().zip(ordinary()).all(|((new, cursor), old)| {
                        let Some(cursor) = cursor else { return new.ptr_eq(old) };
                        new.common().zip(old.common()).is_some_and(|(new_common, old_common)| {
                            new_common
                                .span
                                .as_ref()
                                .zip(old_common.span.as_ref())
                                .is_some_and(|(a, b)| Rc::ptr_eq(a, b))
                                && old_common.style.cursor == cursor
                                && new.kids().unwrap_or_default().len() == old.kids().unwrap_or_default().len()
                                && new
                                    .kids()
                                    .unwrap_or_default()
                                    .iter()
                                    .zip(old.kids().unwrap_or_default())
                                    .all(|(a, b)| a.ptr_eq(b))
                        })
                    })
            }) {
                ex.paragraph_children = Some(
                    children()
                        .map(|(kid, cursor)| {
                            let mut kid = kid.clone();
                            if let Some(cursor) = cursor
                                && kid.common().is_some_and(|c| c.style.cursor != cursor)
                                && let Some(common) = kid.common_mut()
                            {
                                common.style.cursor = cursor;
                            }
                            kid
                        })
                        .collect(),
                );
            }
        } else {
            ex.paragraph_children = None;
        }
        let cursors = || {
            specs.iter().enumerate().filter_map(|(k, sp)| {
                (sp.node.is_none())
                    .then(|| Some((&sp.range, cursor_of(k, sp)?)))
                    .flatten()
            })
        };
        // Resolved again from the element it was built from (a binding
        // changed), it acts as it did unless its cursor or a bound span's
        // changes: the behaviour stands, and nothing is allocated for it.
        let same = el.ptr_eq(&ex.element)
            && policy.as_ref().map(Rc::as_ptr) == ex.behaviour.handlers.layer.as_ref().map(Rc::as_ptr)
            && !attrs_changed
            && ex.behaviour.cursor == style.cursor
            && ((bound_text.is_none() && bound_spans.is_empty())
                || cursors().eq(ex.behaviour.spans.iter().map(|t| (&t.range, t.cursor))));
        let spans: Vec<SpanTarget> = if same {
            Vec::new()
        } else {
            cursors()
                .map(|(range, cursor)| SpanTarget {
                    range: range.clone(),
                    cursor,
                    boxes: Vec::new(),
                })
                .collect()
        };
        ex.span_styles = bound_spans;
        let (mut content, mut leaf) = match el {
            Element::Text(n) => {
                let bound = bound_text.map(|t| t.content);
                let source = bound.as_deref().unwrap_or(&n.kind.content);
                // Resolved again with what it showed (a binding of its
                // style changed): what it held stays, copied nowhere; runs
                // as many as it showed are written into those (or the
                // spare the frame node gave back), not allocated anew.
                let (content, runs_shown) = match &mut ex.content {
                    Pending::Text { content, runs: shown } => (
                        Some(&*content).filter(|c| ***c == *source).map(Arc::clone),
                        if **shown == *runs {
                            Some(Rc::clone(shown))
                        } else if shown.len() == runs.len() {
                            writable(shown, &mut ex.spare_runs).clone_from_slice(&runs);
                            Some(Rc::clone(shown))
                        } else {
                            None
                        },
                    ),
                    _ => (None, None),
                };
                let content = content.or(bound).unwrap_or_else(|| Arc::from(n.kind.content.as_str()));
                let runs_shown = runs_shown.unwrap_or_else(|| Rc::from(runs.as_slice()));
                // A spare of another length is of no use.
                ex.spare_runs.retain(|s| s.len() == runs.len());
                // What it is measured by, shared with its last leaf while
                // equal.
                let measured = match &node.leaf {
                    Some(Leaf::Text { runs: old, .. })
                        if old.len() == runs.len()
                            && old.iter().zip(&runs).all(|(o, r)| *o == Leaf::measuring_run(r)) =>
                    {
                        Arc::clone(old)
                    }
                    _ => runs.iter().map(Leaf::measuring_run).collect(),
                };
                // Which inlines took space is known once its children are
                // patched (`lay_objects`): until then the leaf keeps what it
                // had, moved over below if the rest changed, not copied.
                let objects = Vec::new();
                (
                    Pending::Text {
                        content: Arc::clone(&content),
                        runs: runs_shown,
                    },
                    Some(Leaf::Text {
                        width_rounds_up: n.kind.width_rounds_up,
                        content,
                        text: text.clone(),
                        runs: measured,
                        objects,
                    }),
                )
            }
            Element::Icon(n) => (
                Pending::Icon {
                    icon: n.kind.icon,
                    stroke_width: style.stroke_width,
                },
                None,
            ),
            Element::Input(n) => {
                let (mode, placeholder, multiline, line_colors) = super::binding::InputBindings::resolve(
                    &mut ex.input_bindings,
                    &n.kind,
                    self.held.get(&ex.path).and_then(|h| h.input.as_ref()),
                    common.held_by,
                    *self.probe,
                    &self.marks,
                    u,
                );
                let alive = n.kind.field.is_alive();
                if alive && focused && !mode.composes() && n.kind.field.edit.with_untracked(|e| e.preedit().is_some()) {
                    n.kind.field.edit.update(crate::edit::TextEdit::end_composition);
                }
                // Its value read (not its scroll, which placing reads), and
                // what it shows made once, shared with what places it: the
                // text it showed before kept when the same (a caret moved).
                let last = match &ex.content {
                    Pending::Input(p) => Some(&p.shown),
                    _ => None,
                };
                // A leaving copy keeps what it showed: the field it left is
                // another's now, which may show it otherwise (a password).
                let frozen = super::FrozenInput::of(common, &ex.content, ex.annotations.as_deref())
                    .or_else(|| self.held.get(&ex.path)?.frozen_input.clone());
                let sample = |e: &crate::edit::TextEdit| {
                    let written = self.held.get(&ex.path).and_then(|h| h.mark_write.as_deref());
                    if let Some(mark) = written.or_else(|| ex.annotations.as_deref()?.mark_write()).cloned() {
                        if let Some(annotations) = &mut ex.annotations {
                            annotations.value = Some(mark.value);
                        }
                        return (mark.shown, mark.preedit);
                    }
                    let (shown, preedit) = mode.shown(e, last);
                    if let Some(annotations) = &mut ex.annotations {
                        annotations.value = Some(e.range_value(&shown, annotations.value.as_ref()));
                    }
                    (shown, preedit)
                };
                let (shown, preedit) = match frozen {
                    _ if !alive => Default::default(),
                    Some(frozen) => {
                        if let Some(annotations) = &mut ex.annotations {
                            annotations.value = frozen.value;
                        }
                        (frozen.shown, frozen.preedit)
                    }
                    None => n.kind.field.edit.with(sample),
                };
                let handles = alive
                    && common.held_by.is_none()
                    && n.kind.field.edit.with_untracked(crate::edit::TextEdit::has_handles);
                if !multiline {
                    text.input_line = Some(crate::style::InputLine::of(&text, style.height, pass.state.scale));
                }
                let placeholder: Arc<str> = placeholder.into();
                // An empty multiline field is as tall as the lines of its
                // placeholder, which it shows in place of text.
                let content = if multiline && shown.text.is_empty() {
                    Arc::clone(&placeholder)
                } else {
                    Arc::clone(&shown.text)
                };
                (
                    Pending::Input(Box::new(PendingInput {
                        field: n.kind.field,
                        shown,
                        preedit,
                        handles,
                        placeholder,
                        placeholder_color: style.placeholder_color,
                        selection_color: style.selection_color,
                        line_colors,
                        multiline,
                        mode,
                    })),
                    Some(Leaf::Input {
                        content,
                        text: text.clone(),
                        multiline,
                    }),
                )
            }
            Element::Figures(n) => (Pending::Figures(n.kind.clone()), None),
            Element::Drawn(n) => {
                let f = &n.kind.make;
                // A cold build reuses the drawing the live node holds.
                let d = match self.held.get(&ex.path).and_then(|h| h.draw.clone()) {
                    Some(held) => held,
                    None => ex
                        .draw_binding
                        .get_or_insert_with(|| Box::new(Tracked::new(&self.marks, u)))
                        .get_compared(f, &|| f(), PartialEq::eq),
                };
                // A `make` whose first run panicked has drawn nothing yet.
                (d.map_or(Pending::None, Pending::Drawn), None)
            }
            Element::Image(n) => {
                let (w, h) = n.kind.size();
                (
                    Pending::Image(n.kind.clone()),
                    Some(Leaf::Image(ImageMeasure {
                        natural: (crate::convert::u32_to_f32(w), crate::convert::u32_to_f32(h)),
                        sized: (style.width != Length::Auto, style.height != Length::Auto),
                    })),
                )
            }
            _ => (Pending::None, None),
        };
        let field_alive = !matches!(&content, Pending::Input(input) if !input.field.is_alive());
        let mut actors: Option<Rc<[Element]>> = match (&mut ex.annotations, common.marks.as_deref()) {
            (Some(annotations), Some(source)) if !quiet && field_alive => {
                let held = self.held.get(&ex.path).and_then(|h| h.marks.as_ref());
                if annotations.mark_write().is_none() {
                    annotations.marks = super::binding::resolve_marks(
                        &mut annotations.binding,
                        source,
                        held,
                        annotations.marks.as_ref(),
                        &self.marks,
                        u,
                    );
                }
                // In particular, the initial resolve has not yet attached
                // its field reader. A write by the mark getter can miss it.
                if !self.detached
                    && common.held_by.is_none()
                    && let (Pending::Input(input), Some(value)) = (&content, &annotations.value)
                    && input.field.is_alive()
                    && input.field.edit.with_untracked(crate::edit::TextEdit::revision) != value.revision()
                {
                    if annotations.write.is_none() && crate::reactive::phase() == crate::reactive::Phase::Layout {
                        annotations.write = Some(Box::new(super::MarkWrite {
                            frame: crate::reactive::frame_number(),
                            shown: input.shown.clone(),
                            preedit: input.preedit,
                            value: value.clone(),
                        }));
                    }
                    let cause = super::mark_cause();
                    self.marks.try_with_mut(|marks| marks.push((u, need::RESOLVE, cause)));
                    crate::clock::request_frame();
                }
                annotations.marks.as_ref().and_then(|marks| {
                    let inline_objects = match el {
                        Element::Text(text) => text.kind.objects.len(),
                        _ => 0,
                    };
                    let children =
                        acting_mark_children(&content, source, marks, annotations.value.as_ref(), inline_objects);
                    (!children.is_empty()).then(|| children.into())
                })
            }
            (Some(annotations), None) => {
                annotations.binding = None;
                annotations.marks = None;
                None
            }
            _ => None,
        };
        // A getter may dispose the input as it runs. The stale declaration
        // keeps a field box until its owner removes it, with no live input.
        if let Pending::Input(input) = &mut content
            && !input.field.is_alive()
        {
            input.shown = crate::edit::Shown::default();
            input.preedit = None;
            if let Some(Leaf::Input { content, .. }) = &mut leaf {
                *content = input.shown.text.clone();
            }
            ex.annotations = None;
            actors = None;
        }
        if actors.is_some()
            || ex
                .paragraph_children
                .as_ref()
                .and_then(|kids| kids.last())
                .is_some_and(is_mark_child)
        {
            let children = ex
                .paragraph_children
                .as_deref()
                .or_else(|| el.kids())
                .unwrap_or_default();
            let combined: Rc<[Element]> = children
                .iter()
                .take_while(|el| !is_mark_child(el))
                .cloned()
                .chain(actors.as_deref().unwrap_or_default().iter().cloned())
                .collect();
            ex.paragraph_children = (!combined.is_empty()).then_some(combined);
        }
        #[cfg(debug_assertions)]
        if let Some(referee) = self.referee.as_deref_mut()
            && (common.marks.is_some() || ex.element.common().is_some_and(|previous| previous.marks.is_some()))
        {
            referee.acting_marks(&ex.path, actors.as_ref());
        }
        let keep = runs.len().max(ex.last_spans);
        ex.last_spans = runs.len();
        trim_scratch(&mut runs, keep);
        trim_scratch(&mut ex.span_content, keep);
        trim_scratch(&mut ex.span_styles, keep);
        trim_scratch(&mut ex.span_bindings, keep);
        ex.runs = runs;
        if ex.runs.is_empty() {
            ex.spare_runs = Vec::new();
        }
        let mut leaf = leaf.map(Leaf::measuring);
        let leaf_changed = !Leaf::same_but_objects(node.leaf.as_ref(), leaf.as_ref());
        #[cfg(feature = "testing")]
        let leaf_changed = leaf_changed && !BREAK_LEAF_CHANGED.with(std::cell::Cell::get);
        if leaf_changed {
            if let (Some(Leaf::Text { objects: old, .. }), Some(Leaf::Text { objects, .. })) =
                (&mut node.leaf, &mut leaf)
            {
                std::mem::swap(old, objects);
            }
            node.leaf = leaf;
        }
        // A leaving copy paints the text it had but shows no handle: the
        // handle's focus, input method, caret and scroll are the mounted
        // field's, from the pass the copy starts to leave.
        let field = match &content {
            Pending::Input(i) if i.field.is_alive() && common.held_by.is_none() => Some(i.field),
            _ => None,
        };
        let inert = inherit.inert || own_inert;
        let keyboard_scope = if common.pointer_focus_scope {
            super::ScopeChain::entered(&inherit.keyboard_scope, ex.id, &ex.behaviour.keyboard_scope)
        } else {
            inherit.keyboard_scope.clone()
        };
        let passes = inherit.passes || own_passes;
        let scrolls = super::Scroll::user_axes(node.style.overflow) != (false, false);
        let selects = selects_in(common, inherit.selects.as_ref(), unselectable, scrolls, ex.id);
        let columns = if hidden || style.position == crate::style::Position::Absolute {
            0
        } else {
            style.grid_column.span.unwrap_or(1).max(1)
        };
        let area = selects
            .as_ref()
            .filter(|_| matches!(&content, Pending::Text { .. }))
            .map(|s| s.area);
        if ex.text_part.as_ref().is_none_or(|p| area.is_none_or(|a| !p.is_of(a))) {
            let id = self.held.get(&ex.path).and_then(|h| h.selects).unwrap_or(ex.id);
            ex.text_part = area.map(|a| crate::selection::TextPart::mount(a, id));
        }
        let pass_through = common.pass_through || inert || passes;
        // An inert node keeps its focus id: it holds no focus as one not
        // shown ([`Frame::shown`]), and focus asked for it is refused.
        let focus = focus.filter(|_| !disabled && (!matches!(&content, Pending::Input(_)) || field.is_some()));
        let focus_id = focus.map(|h| h.id());
        // Patched to another focus handle (a field shown with another
        // `TextField`): the old one is no longer found here.
        if let Some(old) = ex.focus_id.filter(|&f| Some(f) != focus_id)
            && self.by_focus.get(&old) == Some(&u)
        {
            self.by_focus.remove(&old);
        }
        ex.focus_id = focus_id;
        if !same
            || ex.behaviour.focus != focus
            || ex.behaviour.field != field
            || ex.behaviour.inert != inert
            || ex.behaviour.keyboard_scope != keyboard_scope
            || ex.behaviour.disabled != disabled
            || ex.behaviour.pass_through != pass_through
            || ex.behaviour.window_drag != window_drag
            || ex.behaviour.passes_secondary != passes_secondary
            || ex.behaviour.secondary_first != secondary_first
            || ex.behaviour.selects != selects
            || ex.behaviour.columns != columns
        {
            ex.behaviour = Rc::new(Behaviour {
                handlers: crate::element::Handlers {
                    layer: policy,
                    ..common.handlers.clone()
                },
                focus,
                keyboard_scope: keyboard_scope.clone(),
                disabled,
                pass_through,
                window_drag,
                passes_secondary,
                secondary_first,
                cursor: style.cursor,
                field,
                spans,
                scroll: common.scroll,
                scroll_built: common.scroll_built.clone(),
                semantics: ex
                    .attr_binding
                    .as_deref()
                    .map_or(common.attrs_to_resolve().0, AttrBinding::attrs)
                    .told(),
                interaction: ex.interaction.flags(),
                inert,
                tab_stop: if focus.is_some() && declared_focus.is_none() {
                    crate::element::TabStop::Never
                } else {
                    common.tab_stop.clone()
                },
                tab_reversed,
                selects: selects.clone(),
                columns,
            });
            ex.fresh_behaviour = true;
        }
        ex.name = common.name;
        ex.text = text.clone();
        ex.opacity = style.opacity;
        ex.invisible = invisible;
        ex.dormant = dormant;
        ex.content = content;
        let shows = field.map(|field| field.focus.id());
        if !quiet && ex.claim != shows {
            // Patched to show another handle (or none): it gives up the
            // old claim, and claims the new one once the frame is whole.
            // Hidden, it claims nothing until it is shown again.
            if let Some(old) = ex.claim.take()
                && self.by_field.get(&old) == Some(&u)
            {
                self.by_field.remove(&old);
            }
            if let Some(f) = shows {
                self.mounting.push((f, u));
            }
        }
        ex.layer = layer;
        let mine = Inherit {
            text,
            invisible,
            dormant,
            inert,
            keyboard_scope,
            passes,
            disabled,
            selects,
            // Hidden, it lays nothing out: its children keep the flow it
            // last gave them, so hiding and showing it again resolves none
            // of them.
            block: if hidden {
                ex.mine.block
            } else {
                style.display == Display::Block
            },
        };
        ex.style = PaintStyle::of(style);
        Resolved {
            style_changed,
            leaf_changed,
            mine,
            hidden,
        }
    }

    fn relocatable(&self, parent: u32, kids: &[Element]) -> bool {
        kids.iter()
            .any(|c| matches!(c, Element::Deferred(d) if d.bound.is_some() || d.positioning == Positioning::InFlow))
            || self.extra(parent).is_some_and(|e| {
                e.layers
                    .iter()
                    .any(|h| h.placement == Positioning::InFlow || h.binding.is_some())
            })
    }

    /// Reserve the retained root before the first tracked placement read.
    /// Its slot stays the tracker's target in either home.
    fn placement_root(&mut self, node: &Node, k: usize, child: &Element, path: &NodePath, seg: PathSeg) -> Option<u32> {
        let owner = self.extra(node.user)?;
        let h = owner.layers.get(k)?;
        if let Some(n) = &h.node {
            return Some(n.user);
        }
        if h.placement == Positioning::InFlow {
            if let Some((slot, ident)) = h.binding_root.and_then(|id| self.by_id.get(&id))
                && ident.ev.stands_for(child)
            {
                return Some(*slot);
            }
            if let Some(n) = node.children.iter().chain(&node.offstage).find(|n| {
                self.extra(n.user).is_some_and(|e| {
                    e.element.common().is_some_and(|c| c.docked)
                        && e.ev.stands_for(child)
                        && e.path.0.last() == Some(&seg)
                })
            }) {
                return Some(n.user);
            }
        }
        let inherit = owner.mine.clone();
        let built = self.build(child, path.child(seg), &inherit, 0, super::NO_SLOT)?;
        let slot = built.user;
        self.extra_mut(node.user)?.layers.get_mut(k)?.node = Some(built);
        Some(slot)
    }

    /// Resolve each declaration before layout. Only a change of membership
    /// transfers its retained root between the two homes.
    fn project_children(
        &mut self,
        node: &mut Node,
        declared: &[Element],
        path: &NodePath,
        hid: bool,
    ) -> (smallvec::SmallVec<[(usize, Element); 2]>, bool) {
        let mut kids = smallvec::SmallVec::new();
        let u = node.user;
        if !self.relocatable(u, declared) {
            return (kids, false);
        }
        self.match_layers(u, declared, None);
        let marks = Rc::clone(&self.marks);
        let probe = *self.probe;
        let mut moved = false;
        for (k, (i, d)) in declared
            .iter()
            .enumerate()
            .filter_map(|(i, c)| match c {
                Element::Deferred(d) => Some((i, d)),
                _ => None,
            })
            .enumerate()
        {
            let seg = d.child.seg(i);
            let slot = if d.bound.is_some() && !hid {
                self.placement_root(node, k, &d.child, path, seg)
            } else {
                None
            };
            let root_id = slot.and_then(|s| self.extra(s).map(|e| e.id));
            let live = !self.detached;
            let held = (!self.held.is_empty())
                .then(|| self.held.get(&path.child(seg)).and_then(|h| h.positioning))
                .flatten();
            let Some(h) = self.extra_mut(u).and_then(|e| e.layers.get_mut(k)) else {
                continue;
            };
            let was_inline = h.placement == Positioning::InFlow;
            if !hid && h.binding_root != root_id {
                h.binding = None;
                h.binding_root = root_id;
            }
            h.placement = match &d.bound {
                Some(_) if hid => h.placement,
                Some(_) if held.is_some() => held.flatten().unwrap_or(d.positioning),
                Some(read) => super::binding::PositionBinding::evaluate(
                    &mut h.binding,
                    read,
                    probe,
                    &marks,
                    slot.unwrap_or(u),
                    need::PLACE,
                    PartialEq::eq,
                )
                .unwrap_or(d.positioning),
                None => {
                    h.binding = None;
                    d.positioning
                }
            };
            let inline = h.placement == Positioning::InFlow;
            if inline {
                if let Some(report) = d.placed.filter(|_| live) {
                    crate::reactive::untracked(|| report.set(None));
                }
                if h.inline_child
                    .as_ref()
                    .is_none_or(|(source, _)| !source.ptr_eq(&d.child))
                {
                    let mut projected = d.child.clone();
                    if let Some(c) = projected.common_mut() {
                        c.docked = true;
                        c.handlers.layer = None;
                        c.layer_read = None;
                    }
                    h.inline_child = Some((d.child.clone(), projected));
                }
                if let Some((_, projected)) = &h.inline_child {
                    kids.push((i, projected.clone()));
                }
            } else {
                h.inline_child = None;
            }
            if inline == was_inline && !(inline && h.node.is_some()) {
                continue;
            }
            moved = true;
            h.memo = None;
            h.opened = 0;
            if inline {
                if let Some(mut child) = h.node.take() {
                    if let Some(ex) = self.extra_mut(child.user) {
                        ex.parent = u;
                        ex.element = Element::Empty;
                        ex.anchor = super::NO_SLOT;
                        if let Some(base) = ex.base.take() {
                            super::set_style(&mut child, *base);
                        }
                    }
                    // Insert before the next retained sibling. The parent's
                    // previous subtree end is the insertion point at its tail.
                    let mut next = node.children.len();
                    for (j, sibling) in declared.iter().enumerate().skip(i.saturating_add(1)).rev() {
                        let Some(prior) = next.checked_sub(1) else { break };
                        if node
                            .children
                            .get(prior)
                            .and_then(|n| self.extra(n.user))
                            .is_some_and(|e| e.path.0.last() == Some(&sibling.seg(j)))
                        {
                            next = prior;
                        }
                    }
                    node.children.insert(next, child);
                }
            } else {
                let child = [&mut node.children, &mut node.offstage].into_iter().find_map(|list| {
                    let at = list.iter().rposition(|n| {
                        self.extra(n.user).is_some_and(|e| {
                            e.element.common().is_some_and(|c| c.docked)
                                && e.ev.stands_for(&d.child)
                                && e.path.0.last() == Some(&seg)
                        })
                    })?;
                    Some(list.remove(at))
                });
                if let Some(child) = child {
                    if let Some(ex) = self.extra_mut(child.user) {
                        ex.parent = super::NO_SLOT;
                        ex.element = Element::Empty;
                        ex.anchor = u;
                        ex.base = Some(Box::new(child.style.clone()));
                    }
                    if let Some(h) = self.extra_mut(u).and_then(|e| e.layers.get_mut(k)) {
                        h.node = Some(child);
                    }
                }
            }
        }
        (kids, moved)
    }

    /// Patch `node`'s children to `kids`, matched by place or key and kind
    /// among its retained children alone, in flow and offstage; whether the
    /// list of children in flow changed, and the furthest a child's change
    /// reaches. With `force`, every child is resolved again (what it
    /// inherits changed). `hid`: `node` is hidden or below a hidden node
    /// (its children patch as [`Self::patch`] says, and declare no layer).
    #[expect(clippy::too_many_arguments, reason = "a node, its kids and what they inherit")]
    fn patch_children(
        &mut self,
        pass: &mut Pass<'_>,
        node: &mut Node,
        kids: &[Element],
        path: &NodePath,
        inherit: &Inherit,
        layer: u64,
        force: bool,
        hid: bool,
    ) -> (bool, engine::Change) {
        let parent = node.user;
        let declared = kids;
        let (projection, relocated) = self.project_children(node, declared, path, hid);
        let children = || {
            let mut inline = projection.iter().peekable();
            declared.iter().enumerate().map(move |(i, child)| {
                inline
                    .next_if(|(at, _)| *at == i)
                    .map_or(child, |(_, projected)| projected)
            })
        };
        // Most passes find the same children in the same places: patched
        // where they lie, nothing moved. Each kid is the next node of the
        // list in flow, else of the offstage list, and both end together.
        let same = {
            let (mut ci, mut oi) = (0_usize, 0_usize);
            children()
                .enumerate()
                .filter(|(_, c)| !matches!(c, Element::Deferred(_)) && c.common().is_some())
                .all(|(i, c)| {
                    let seg = c.seg(i);
                    if node.children.get(ci).is_some_and(|n| self.fits(n, c, seg)) {
                        ci = ci.saturating_add(1);
                        true
                    } else if node.offstage.get(oi).is_some_and(|n| self.fits(n, c, seg)) {
                        oi = oi.saturating_add(1);
                        true
                    } else {
                        false
                    }
                })
                && ci == node.children.len()
                && oi == node.offstage.len()
        };
        if same {
            self.hold_layers(pass, parent, declared, None, !hid, path, inherit);
            let mut reach = engine::Change::None;
            let mut moved = false;
            let (mut ci, mut oi) = (0_usize, 0_usize);
            for (i, child) in children().enumerate() {
                if matches!(child, Element::Deferred(_)) || child.common().is_none() {
                    continue;
                }
                let seg = child.seg(i);
                if node.children.get(ci).is_some_and(|n| self.fits(n, child, seg)) {
                    let Some(n) = node.children.get_mut(ci) else { continue };
                    ci = ci.saturating_add(1);
                    match self.patch(pass, n, child, inherit, layer, force, hid) {
                        Some(change) => reach = reach.max(change),
                        None => moved = true,
                    }
                } else if let Some(n) = node.offstage.get_mut(oi) {
                    oi = oi.saturating_add(1);
                    if self.patch(pass, n, child, inherit, layer, force, hid).is_some() {
                        moved = true;
                    }
                }
            }
            if moved {
                self.rehome(node, children());
            }
            return (moved || relocated, reach);
        }
        let shown_before = node.children.len();
        let old: Vec<Option<Node>> = std::mem::take(&mut node.children)
            .into_iter()
            .chain(std::mem::take(&mut node.offstage))
            .map(Some)
            .collect();
        #[cfg(test)]
        let restore = !self.faults.homeless_unwind;
        #[cfg(not(test))]
        let restore = true;
        let mut homes = Homes {
            home: &mut node.children,
            old,
            out: Vec::with_capacity(kids.len()),
            off: Vec::new(),
            restore,
        };
        self.hold_layers(pass, parent, declared, Some(&mut homes.old), !hid, path, inherit);
        // Children are found by place first (a list that did not reorder
        // matches child for child), by key and kind only past a mismatch.
        let mut index: Option<Map<(PathSeg, u8), usize>> = None;
        let mut structure = relocated;
        let mut last_taken: Option<usize> = None;
        let mut reach = engine::Change::None;
        for (i, child) in children().enumerate() {
            let seg = child.seg(i);
            if matches!(child, Element::Deferred(_)) || child.common().is_none() {
                continue;
            }
            let kind = kind_of(child);
            let here = homes.old.get(i).and_then(Option::as_ref);
            let at = if here.is_some_and(|n| self.fits(n, child, seg)) {
                Some(i)
            } else {
                index
                    .get_or_insert_with(|| {
                        homes
                            .old
                            .iter()
                            .enumerate()
                            .filter_map(|(i, n)| {
                                let e = self.extra(n.as_ref()?.user)?;
                                Some(((*e.path.0.last()?, e.kind), i))
                            })
                            .collect()
                    })
                    .get(&(seg, kind))
                    .copied()
                    // Another instance's node at its place is left to go.
                    .filter(|&at| {
                        homes
                            .old
                            .get(at)
                            .and_then(Option::as_ref)
                            .and_then(|n| self.extra(n.user))
                            .is_some_and(|e| self.corresponds(e, child))
                    })
            };
            // Into its home first, patched there.
            let was_shown = if let Some(at) = at.filter(|&at| homes.reuse(at)) {
                structure |= last_taken.is_some_and(|l| at < l);
                last_taken = Some(at);
                Some(at < shown_before)
            } else if self.build_into(&mut homes.out, child, path.child(seg), inherit, layer, parent) {
                None
            } else {
                continue;
            };
            let Some(n) = homes.out.last_mut() else { continue };
            match self.patch(pass, n, child, inherit, layer, force || was_shown.is_none(), hid) {
                Some(change) => {
                    reach = reach.max(change);
                    structure |= was_shown != Some(true);
                }
                None => {
                    structure |= was_shown == Some(true);
                    homes.park_last();
                }
            }
        }
        let (old, out, off) = homes.finish();
        drop(homes);
        structure |= self.release_all(old.into_iter().flatten());
        structure |= out.len() != shown_before;
        node.children = out;
        node.offstage = off;
        self.drop_offstage_fault(node);
        if structure {
            self.structure = true;
        }
        (structure, reach)
    }

    fn build_into(
        &mut self,
        out: &mut Vec<Node>,
        el: &Element,
        path: NodePath,
        inherit: &Inherit,
        layer: u64,
        parent: u32,
    ) -> bool {
        if let Some(n) = self.build(el, path, inherit, layer, parent) {
            out.push(n);
            true
        } else {
            false
        }
    }

    fn release_all(&mut self, nodes: impl IntoIterator<Item = Node>) -> bool {
        let mut released = false;
        for n in nodes {
            self.release(n);
            released = true;
        }
        released
    }

    /// Its style phase: its style with each bound write over it, run after
    /// its flags are bound and written ([`Self::resolve_own`]'s order).
    fn resolve_style(&self, common: &Common, ex: &mut Extra, u: u32) -> Style {
        match common.bindings.ops() {
            Some(ops) => {
                let base = &common.style;
                // A cold build writes each bound write the live node holds
                // over a panic as it last gave, never running it again;
                // every other write runs, so it is checked (ADR-0015, rule
                // 12: a hold per setter).
                let held = self.held.get(&ex.path).map_or(&[][..], |h| h.style.as_slice());
                ex.style_binding
                    .get_or_insert_with(|| Box::new(StyleBinding::new(&self.marks, u)))
                    .get(ops, base, held)
            }
            // Nothing bound any more: its trackers go, so what its old
            // closures read resolves nothing (as a span's do).
            None => {
                ex.style_binding = None;
                common.style.clone()
            }
        }
    }

    /// Bind the node's flags to the handle its element gives and write
    /// them as the window's input state has them, `disabled` and
    /// `opens_popup` as given: a handle a render made reads the node as it is. Hit testing and
    /// focus write them from then on. [`Self::resolve_own`] holds the
    /// order its bindings see them in.
    #[expect(clippy::too_many_arguments, reason = "the node and its resolved interaction flags")]
    fn bind_flags(
        &self,
        state: &UiState,
        el: &Element,
        common: &Common,
        (disabled, opens_popup): (bool, bool),
        ex: &mut Extra,
        layer: u64,
        focused: bool,
    ) {
        let id = ex.id;
        let enabled = !disabled;
        match common.interaction {
            // A detached tree binds no handle a live node holds: its
            // bindings read the flags the window's own tree bound and
            // wrote, which it leaves alone. A handle its own renders made
            // (no live node has it) it binds, until it goes, and writes as
            // any node writes its own: step 3 of the order writes the
            // `disabled` its attributes gave to the handle step 1 bound.
            Some(handle) if self.detached && handle.is_bound() && ex.interaction.handle() != Some(handle) => {}
            Some(handle) => {
                let i = ex.interaction.bind(handle);
                let (focused, focus_visible, focus_within) = crate::interact::focus_flags(
                    id,
                    layer,
                    focused,
                    matches!(el, Element::Input(_)),
                    state.focus_at.as_ref(),
                    state.focus_visible,
                );
                i.write(crate::interact::Flags {
                    hovered: enabled && state.hovered.contains(&id),
                    touched: enabled && state.touched.contains(&id),
                    pressed: enabled && state.active.contains(&id),
                    focused,
                    focus_visible,
                    focus_within,
                    disabled: !enabled,
                    opens_popup,
                });
            }
            None => ex.interaction.clear(),
        }
    }
}

/// What the text of a node is selected in: its own area or group over the
/// one around it, nothing where it is left out. The text of a control is
/// left out too, as a press on it is the control's. A box that takes focus
/// for its keys to scroll it (`scrolls`) is no control: its text is read.
fn selects_in(
    common: &crate::element::Common,
    around: Option<&Rc<crate::selection::InArea>>,
    unselectable: bool,
    scrolls: bool,
    id: crate::geometry::NodeId,
) -> Option<Rc<crate::selection::InArea>> {
    if unselectable {
        return None;
    }
    let takes_focus = common.focusable || common.focus.is_some();
    let control = common.handlers.click.is_some() || takes_focus && !(scrolls && common.handlers.key_down.is_none());
    if control && common.selection_area.is_none() && common.span.is_none() {
        return None;
    }
    if common.selection_area.is_none()
        && common.selection_group.is_none()
        && !common.selection_lines
        && !common.selection_cells
    {
        return around.cloned();
    }
    let area = common.selection_area.or(around.map(|a| a.area))?;
    let group = match (&common.selection_group, common.selection_area) {
        (Some(group), _) => Some(group.clone()),
        (None, Some(_)) => None,
        (None, None) => around.and_then(|a| a.group.clone()),
    };
    let lines = match (common.selection_lines, common.selection_area) {
        (true, _) => Some(id),
        (false, Some(_)) => None,
        (false, None) => around.and_then(|a| a.lines),
    };
    let rows = around
        .filter(|_| common.selection_area.is_none())
        .map(|a| Rc::clone(&a.rows))
        .unwrap_or_default();
    // What a cell holds is a text of its own, not a line of the table.
    let (lines, rows) = if common.selection_cells {
        let row = crate::selection::InRow { id, lines };
        (None, rows.iter().cloned().chain([row]).collect())
    } else {
        (lines, rows)
    };
    Some(Rc::new(crate::selection::InArea {
        area,
        group,
        lines,
        rows,
    }))
}

#[cfg(test)]
mod mounted_patch_index {
    use crate::layout::{Frame, LayoutTree, UiState};
    use crate::prelude::*;
    use crate::text::TextSystem;
    use crate::{Display, Element, Motion, Signal, div};

    /// The order owns membership. Bindings keep their identity until removed.
    fn declaration(order: &[usize], widths: &[Signal<f32>; 8], hidden: &[Signal<bool>; 8]) -> Element {
        div()
            .children(order.iter().map(|&id| {
                let (width, hide) = (widths[id], hidden[id]);
                div()
                    .key(u64::try_from(id).unwrap_or_default())
                    .display(move || if hide.get() { Display::None } else { Display::Block })
                    .child(div().height(10.0).width(move || width.get()))
            }))
            .into_element()
    }

    fn same(a: &Frame, b: &Frame) -> bool {
        a.len() == b.len()
            && a.entries().zip(b.entries()).all(|((i, x), (j, y))| {
                a.path_of(i) == b.path_of(j) && x.bounds == y.bounds && x.content_box == y.content_box
            })
    }

    fn first_difference(mut seed: usize, broken: bool) -> Option<usize> {
        let mut pick = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed.checked_rem(n).unwrap_or_default()
        };
        let widths = std::array::from_fn(|_| Signal::new(20.0));
        let hidden = std::array::from_fn(|_| Signal::new(false));
        let mut order = vec![1, 3, 4, 6];
        let mut el = declaration(&order, &widths, &hidden);
        let mut live = LayoutTree::new();
        let mut motion = Motion::default();
        let state = UiState::default();
        let mut text = TextSystem::new();
        live.layout(&el, 300.0, 200.0, &state, &mut motion, &mut text);
        for step in 0usize..48 {
            let index = pick(order.len());
            let id = order[index];
            match step % 4 {
                0 => {
                    let other = index.saturating_add(1).checked_rem(order.len()).unwrap_or_default();
                    order.swap(index, other);
                    el = declaration(&order, &widths, &hidden);
                }
                1 => hidden[id].set(!hidden[id].get()),
                2 => {
                    if step % 8 == 2 {
                        let absent: Vec<_> = (0..8).filter(|id| !order.contains(id)).collect();
                        order.insert(index, absent[pick(absent.len())]);
                    } else {
                        order.remove(index);
                    }
                    el = declaration(&order, &widths, &hidden);
                }
                _ => {}
            }
            let edited = order[pick(order.len())];
            widths[edited].set(30.0 + f32::from(u16::try_from(step).unwrap_or_default()));
            // Exercise actual dirty notifications on a retained declaration after
            // its slots were rebuilt. The cold tree always gets intact queues.
            live.faults.drop_patch_slot = broken && step % 4 == 3;
            let a = live.layout(&el, 300.0, 200.0, &state, &mut motion, &mut text);
            let mut fresh = LayoutTree::new();
            let cold_el = declaration(&order, &widths, &hidden);
            let b = fresh.layout(&cold_el, 300.0, 200.0, &state, &mut Motion::default(), &mut text);
            if !same(a, b) {
                return Some(step);
            }
        }
        None
    }

    #[test]
    fn mounted_edits_match_fresh_and_detect_a_dropped_patch_slot() {
        for seed in 1..=16 {
            assert_eq!(first_difference(seed, false), None, "seed {seed}");
            assert!(
                first_difference(seed, true).is_some(),
                "missed dropped slot for seed {seed}"
            );
        }
    }
}
