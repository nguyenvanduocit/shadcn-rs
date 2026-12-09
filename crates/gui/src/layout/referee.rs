//! The cross-frame identity referee (ADR-0026, "As built (K4e)", architect
//! ruling D039): on under `GUI_COLD_CHECK=1` in a debug build, it judges
//! each committed frame's ids against the element tree its last layout
//! pass was laid out from (exit ghosts spliced in), frame after frame. The
//! passes inside a frame are not shown, and are not judged, but each one's
//! element tree is seen ([`Referee::observe`]): a node one of them removed
//! left the element tree, and its exit's ghost, spliced back from the next
//! pass, is a declaration made again (C), with new ids.
//!
//! A single-frame cold check cannot referee identity: a rule that swaps or
//! inherits ids gives frames that are each consistent. So the referee keeps
//! its own account across frames, from the input alone. For every element
//! (hidden subtrees included) it derives a *declared chain*: root to node,
//! each step the element's own segment, computed here: its component key
//! with its instance, else its key, else its static place, else its index
//! among its parent's elements; with its kind, the instance that made it,
//! and how many layers (`Deferred`) wrap it. A layer's content is a child
//! of the element that declares it (the portal rule of Flutter's
//! `OverlayPortal` and Vue's `Teleport`); wrapping a child in a layer makes
//! another node, as a new widget type does there.
//!
//! It shares nothing with the live rule: it never calls `Element::seg`,
//! `new_id`, `Evidence`, `stands_for` or the correspondence, nor reads the
//! tree's homes or its `by_id`. It reads the element trees and the frame
//! laid out, the real output.
//!
//! Assertions, after each committed frame:
//! - A, kept: a chain declared in every element tree since it was last
//!   shown is shown with the id it had.
//! - B, never renamed: an id is never shown for a chain other than the one
//!   it was first shown for.
//! - C, removed is new: a chain that left the element tree and is declared
//!   again is shown with an id never shown before.
//! - D, paired: every node of the frame pairs with a declaration (its
//!   parent's chain and its own segment); one that pairs with none fails,
//!   as nothing else would judge it or what is below it (D046 §2). No
//!   node is exempt.
//! - and no two nodes of a frame share an id.
//!
//! Chains declared twice among one parent's elements (a duplicate key, a
//! user error) are judged only by the last.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::mem::Discriminant;

use crate::element::Element;
use crate::geometry::{NodeId, PathSeg};

use super::frame::{Content, Frame};

/// One step of a declared chain.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
struct Seg {
    /// How many layers wrap the element at this step.
    layers: u32,
    kind: Discriminant<Element>,
    at: PathSeg,
    instance: Option<crate::reactive::OwnerId>,
}

/// `kid`, at `index` among its parent's elements: its segment and the
/// element it declares (a layer's content); `None` for one that is no node.
fn seg_of(kid: &Element, index: usize) -> Option<(Seg, &Element)> {
    let mut layers = 0_u32;
    let mut el = kid;
    while let Element::Deferred(d) = el {
        layers = layers.saturating_add(1);
        el = &d.child;
    }
    let c = el.common()?;
    // A static place is the index the element had before a range came
    // beside it: one position, either way.
    let at = match (c.span.as_ref(), c.component_key, c.key, c.place) {
        (Some(span), _, _, _) if let Some(mark) = span.mark => PathSeg::MarkKey(mark),
        (Some(_), _, Some(k), _) => PathSeg::SpanKey(k),
        (Some(span), _, None, _) => PathSeg::SpanIndex(span.index),
        (None, Some(k), key, _) => PathSeg::Component(k, key),
        (None, None, Some(k), _) => PathSeg::Key(k),
        (None, None, None, Some(p)) => PathSeg::Index(usize::try_from(p).unwrap_or(usize::MAX)),
        (None, None, None, None) => PathSeg::Index(index),
    };
    Some((
        Seg {
            layers,
            kind: std::mem::discriminant(el),
            at,
            instance: c.handlers.instance,
        },
        el,
    ))
}

#[derive(Default)]
struct DeclaredText {
    spans: HashMap<Vec<PathSeg>, std::rc::Rc<[crate::element::SpanSpec]>>,
    marks: HashMap<Vec<PathSeg>, std::rc::Rc<[Element]>>,
}

fn declared_children<'a>(
    el: &'a Element,
    text: &'a DeclaredText,
    path: &[PathSeg],
) -> impl Iterator<Item = &'a Element> + use<'a> {
    let spans = match el {
        Element::Text(t) if t.kind.bound.is_some() => text.spans.get(path).map_or(&[][..], |s| s.as_ref()),
        _ => &[],
    };
    el.kids()
        .unwrap_or_default()
        .iter()
        .chain(spans.iter().filter_map(|s| s.node.as_ref()))
        .chain(
            el.common()
                .filter(|common| common.marks.is_some())
                .and_then(|_| text.marks.get(path))
                .into_iter()
                .flat_map(|marks| marks.iter()),
        )
}

fn chain_of(parent: u64, seg: &Seg) -> u64 {
    let mut h = DefaultHasher::new();
    parent.hash(&mut h);
    seg.hash(&mut h);
    h.finish()
}

/// Whether an element of `el`'s kind shows `content`.
fn shows(el: &Element, content: &Content) -> bool {
    match el {
        Element::Div(_) => matches!(content, Content::None),
        Element::Text(_) => matches!(content, Content::Text { .. }),
        Element::Icon(_) => matches!(content, Content::Icon { .. }),
        Element::Input(_) => matches!(content, Content::Input { .. }),
        Element::Figures(_) => matches!(content, Content::Figures(_)),
        Element::Image(_) => matches!(content, Content::Image { .. } | Content::None),
        Element::Drawn(_) => matches!(content, Content::Drawn(_) | Content::None),
        Element::Deferred(_) | Element::Instance(_) | Element::Empty => false,
    }
}

/// The referee's account, kept across frames.
#[derive(Default)]
pub(crate) struct Referee {
    text: DeclaredText,
    path: Vec<PathSeg>,
    /// Each chain declared since it was last shown, with the id it had.
    last: HashMap<u64, NodeId>,
    /// Each id ever shown, with the chain it was shown for.
    ever: HashMap<NodeId, u64>,
    /// Chains declared twice among one parent's elements since they were
    /// last undeclared: no id is owed them.
    twice: HashSet<u64>,
    /// Where each chain was first shown, for what a refutation says.
    shown_at: HashMap<u64, String>,
    /// Frames judged.
    pub(crate) frames: u64,
    /// The last frame's nodes paired with no element.
    pub(crate) unpaired: usize,
    /// The chains the last pass seen declared ([`Self::observe`]), kept
    /// for the next to fill again: a pass that declares what the last did
    /// allocates nothing in the referee (a layout's own budget, measured
    /// on a tree that has one, stays the layout's).
    observed: HashSet<u64>,
}

/// One frame's walk: each element's chain, and each frame node's.
struct Walk<'f> {
    frame: &'f Frame,
    text: &'f DeclaredText,
    /// Each node's in-flow children, in order.
    children: Vec<Vec<usize>>,
    /// The roots of the layers each node declares.
    layers: Vec<Vec<usize>>,
    /// Every chain declared, and whether twice.
    declared: HashMap<u64, bool>,
    /// Each frame node paired: its chain, and whether declared twice.
    shown: Vec<Option<(u64, bool, Seg)>>,
}

impl Walk<'_> {
    /// Walk `el`'s elements below it, whose chain is `chain`, laid out as
    /// frame node `at` (`None`: not shown).
    fn below(&mut self, el: &Element, at: Option<usize>, chain: u64, twice: bool, path: &mut Vec<PathSeg>) {
        let kids: Vec<_> = declared_children(el, self.text, path).collect();
        let segs: Vec<Option<(Seg, &Element)>> = kids.iter().enumerate().map(|(i, k)| seg_of(k, i)).collect();
        let mut count: HashMap<Seg, u32> = HashMap::new();
        for (s, _) in segs.iter().flatten() {
            let c = count.entry(*s).or_insert(0);
            *c = c.saturating_add(1);
        }
        let mut laid: Vec<Option<usize>> = vec![None; kids.len()];
        if let Some(at) = at {
            // In flow: the frame's children are the elements that took
            // space, in order.
            let mut next = 0_usize;
            for &c in self.children.get(at).map_or(&[][..], Vec::as_slice) {
                let Some(node) = self.frame.node(c) else { continue };
                let found = (next..kids.len()).find(|&i| {
                    kids.get(i).is_some_and(|k| !matches!(k, Element::Deferred(d) if d.bound.is_none() && d.positioning != crate::Positioning::InFlow))
                        && segs.get(i).copied().flatten().is_some_and(|(seg, e)| seg.at == node.seg && shows(e, &node.content))
                });
                if let Some(i) = found {
                    if let Some(l) = laid.get_mut(i) {
                        *l = Some(c);
                    }
                    next = i.saturating_add(1);
                }
            }
            // Its layers: each root by its declaration.
            for &r in self.layers.get(at).map_or(&[][..], Vec::as_slice) {
                let Some(node) = self.frame.node(r) else { continue };
                let found = (0..kids.len()).find(|&i| {
                    matches!(kids.get(i), Some(Element::Deferred(_)))
                        && laid.get(i).copied().flatten().is_none()
                        && segs
                            .get(i)
                            .copied()
                            .flatten()
                            .is_some_and(|(seg, e)| seg.at == node.seg && shows(e, &node.content))
                });
                if let Some(l) = found.and_then(|i| laid.get_mut(i)) {
                    *l = Some(r);
                }
            }
        }
        for (i, s) in segs.iter().enumerate() {
            let Some((seg, content)) = s else { continue };
            let h = chain_of(chain, seg);
            let t = twice || count.get(seg).is_some_and(|n| *n > 1);
            let d = self.declared.entry(h).or_insert(false);
            *d |= t;
            let node = laid.get(i).copied().flatten();
            if let Some(n) = node
                && let Some(slot) = self.shown.get_mut(n)
            {
                *slot = Some((h, t, *seg));
            }
            path.push(seg.at);
            self.below(content, node, h, t, path);
            path.pop();
        }
    }
}

/// Every chain `el`'s elements below it declare, its own chain `chain`.
fn declared_below(el: &Element, chain: u64, into: &mut HashSet<u64>, text: &DeclaredText, path: &mut Vec<PathSeg>) {
    for (i, k) in declared_children(el, text, path).enumerate() {
        if let Some((seg, e)) = seg_of(k, i) {
            let h = chain_of(chain, &seg);
            into.insert(h);
            path.push(seg.at);
            declared_below(e, h, into, text, path);
            path.pop();
        }
    }
}

impl Referee {
    /// Record the value the text source supplied, before its children are reconciled.
    pub(super) fn bound_spans(
        &mut self,
        path: &crate::geometry::NodePath,
        spans: Option<&std::rc::Rc<[crate::element::SpanSpec]>>,
    ) {
        if let Some(spans) = spans.filter(|spans| spans.iter().any(|s| s.node.is_some())) {
            if self
                .text
                .spans
                .get(&*path.0)
                .is_none_or(|old| !std::rc::Rc::ptr_eq(old, spans))
            {
                self.text.spans.insert(path.0.to_vec(), spans.clone());
            }
        } else {
            self.text.spans.remove(&*path.0);
        }
    }

    /// Record the acting annotation declarations before matching children.
    pub(super) fn acting_marks(&mut self, path: &crate::geometry::NodePath, marks: Option<&std::rc::Rc<[Element]>>) {
        if let Some(marks) = marks.filter(|m| !m.is_empty()) {
            self.text.marks.insert(path.0.to_vec(), marks.clone());
        } else {
            self.text.marks.remove(&*path.0);
        }
    }

    pub(super) fn has_bound_spans(&self) -> bool {
        !self.text.spans.is_empty() || !self.text.marks.is_empty()
    }

    /// See the element tree a layout pass lays out from, shown or not (a
    /// pass inside a frame): a chain it does not declare left the element
    /// tree, so no id is owed it any more (A), and declared again it is new
    /// (C). An exit's ghost is spliced back one pass after its node was
    /// removed (`Motion::splice`): the pass between does not declare it, so
    /// its ghost is judged as a declaration made again.
    pub(crate) fn observe(&mut self, root: &Element, viewport_anchor: bool) {
        let mut declared = std::mem::take(&mut self.observed);
        declared.clear();
        if let Some((seg, el)) = seg_of(root, 0) {
            // An implicit anchor and an ordinary page have separate identities.
            let h = chain_of(u64::from(viewport_anchor), &seg);
            declared.insert(h);
            self.path.push(seg.at);
            declared_below(el, h, &mut declared, &self.text, &mut self.path);
            self.path.pop();
        }
        self.last.retain(|c, _| declared.contains(c));
        self.twice.retain(|c| declared.contains(c));
        self.observed = declared;
    }

    /// Judge `frame`, laid out from `root`: the first assertion that fails.
    pub(crate) fn check_layout(&mut self, root: &Element, viewport_anchor: bool, frame: &Frame) -> Result<(), String> {
        let n = frame.capacity_used();
        let mut children = vec![Vec::new(); n];
        let mut layers = vec![Vec::new(); n];
        for (i, node) in frame.entries() {
            if let Some(c) = node.parent.and_then(|p| children.get_mut(p)) {
                c.push(i);
            }
        }
        for l in &frame.layers {
            if let Some(v) = l.owner.and_then(|o| layers.get_mut(o)) {
                v.push(l.root);
            }
        }
        let mut walk = Walk {
            frame,
            text: &self.text,
            children,
            layers,
            declared: HashMap::new(),
            shown: vec![None; n],
        };
        if let Some((seg, el)) = seg_of(root, 0) {
            let h = chain_of(u64::from(viewport_anchor), &seg);
            walk.declared.insert(h, false);
            let at = frame.first_root().filter(|&i| {
                frame
                    .node(i)
                    .is_some_and(|r| r.layer_root.is_none() && r.parent.is_none() && shows(el, &r.content))
            });
            if viewport_anchor && at.is_none() {
                return Err(String::from("a deferred root has no viewport anchor"));
            }
            if let Some(slot) = at.and_then(|a| walk.shown.get_mut(a)) {
                *slot = Some((h, false, seg));
            }
            self.path.push(seg.at);
            walk.below(el, at, h, false, &mut self.path);
            self.path.pop();
        }
        self.frames = self.frames.saturating_add(1);
        self.unpaired = frame
            .entries()
            .filter(|(i, _)| walk.shown.get(*i).is_none_or(Option::is_none))
            .count();
        let mut seen: HashSet<NodeId> = HashSet::with_capacity(frame.len());
        for (i, node) in frame.entries() {
            let id = node.id;
            let mine = walk.shown.get(i).copied().flatten();
            let at = || {
                format!(
                    "node {i} at {:?} ({:?}), declared as {:?}",
                    frame.path_of(i),
                    node.name,
                    mine.map(|m| m.2)
                )
            };
            if !seen.insert(id) {
                return Err(format!("two nodes show id {id:?}: {}", at()));
            }
            // D: every frame node stands for a declaration (D046 §2); one
            // that pairs with none is judged by nothing else, nor is what
            // is below it.
            let Some((chain, twice, _)) = mine else {
                return Err(format!(
                    "D: a frame node pairs with no declaration: {}, its segment {:?}",
                    at(),
                    node.seg
                ));
            };
            if twice {
                self.twice.insert(chain);
                self.last.remove(&chain);
                continue;
            }
            if let Some(&had) = self.last.get(&chain)
                && had != id
            {
                return Err(format!(
                    "A: a node declared since it was shown with {had:?} shows {id:?}: {}",
                    at()
                ));
            }
            match self.ever.get(&id) {
                Some(&c) if c != chain => {
                    return Err(format!(
                        "B: id {id:?} was shown for the declaration first shown {} and now names {}",
                        self.shown_at.get(&c).map_or("?", String::as_str),
                        at()
                    ));
                }
                Some(_) if !self.last.contains_key(&chain) && !self.twice.contains(&chain) => {
                    return Err(format!(
                        "C: a declaration removed and declared again took its old id {id:?}: {}",
                        at()
                    ));
                }
                _ => {}
            }
            self.last.insert(chain, id);
            self.ever.insert(id, chain);
            let frames = self.frames;
            self.shown_at
                .entry(chain)
                .or_insert_with(|| format!("in frame {frames} as {}", at()));
        }
        self.last.retain(|c, _| walk.declared.contains_key(c));
        self.twice.retain(|c| walk.declared.contains_key(c));
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn check(&mut self, root: &Element, frame: &Frame) -> Result<(), String> {
        self.check_layout(root, false, frame)
    }

    /// [`Self::check_layout`], failing as the cold check does.
    #[expect(
        clippy::panic,
        reason = "an identity the referee refutes fails the debug build's check"
    )]
    pub(crate) fn judge(&mut self, root: &Element, viewport_anchor: bool, frame: &Frame) {
        if let Err(why) = self.check_layout(root, viewport_anchor, frame) {
            panic!("identity referee, frame {}: {why}", self.frames);
        }
    }
}

crate::engine::engine_local! {
    /// Trees made on this thread get a referee whatever the environment
    /// says (tests: [`force`]). A fork makes no live tree: fresh there.
    [Fresh] static FORCED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether a live tree made now gets a referee: under `GUI_COLD_CHECK=1`,
/// or as a test asked on this thread.
pub(crate) fn wanted() -> bool {
    forced() || crate::app::cold_check_asked()
}

/// Whether a test asked every live tree made on this thread for a referee
/// ([`force`]), whatever its window's cold check says.
pub(crate) fn forced() -> bool {
    FORCED.with(std::cell::Cell::get)
}

/// Give every live tree made on this thread from now on a referee.
#[cfg(test)]
pub(crate) fn force(on: bool) {
    FORCED.with(|f| f.set(on));
}

#[cfg(test)]
#[expect(clippy::arithmetic_side_effects, reason = "tests: seeds, counts and steps are small")]
mod tests;
