//! Node identity in the retained tree (ADR-0026, "Node identity", "As built
//! (K4e)"): the retained tree is the identity.
//!
//! An id belongs to a retained node, and a retained node sits in one home:
//! its parent's in-flow children, its parent's offstage children (it takes
//! no space, `display: none`), its declaring node's held layers, or the
//! window's root slot. There is no second structure an id could come back
//! from. Correspondence happens in one place: a parent matches new elements
//! only against its own retained children (in flow and offstage), and a
//! declaring node only against its own held layers, each by segment and
//! [`Evidence::stands_for`] (Flutter's `Widget.canUpdate`, Vue's
//! `isSameVNodeType`). A node built is a new node ([`LayoutTree::new_id`]);
//! a node released lets its id go at once.

use crate::element::Element;
use crate::geometry::{NodeId, NodePath};

use super::LayoutTree;

/// What kind of element a node is, as the patch tells nodes apart.
pub(super) fn kind_of(el: &Element) -> u8 {
    match el {
        Element::Div(_) => 1,
        Element::Text(_) => 2,
        Element::Icon(_) => 3,
        Element::Input(_) => 4,
        Element::Figures(_) => 5,
        Element::Image(_) => 6,
        Element::Deferred(_) => 7,
        Element::Component(_) => 8,
        Element::Drawn(_) => 9,
        Element::Empty => 0,
    }
}

/// What a node is, besides where: its kind and the component instance whose
/// output's root it is. Fixed for the node's life: what reconciliation keeps
/// a retained node by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Evidence {
    kind: u8,
    instance: Option<crate::reactive::OwnerId>,
}

impl Evidence {
    pub(super) fn of(el: &Element) -> Self {
        Self {
            kind: kind_of(el),
            instance: el.common().and_then(|c| c.handlers.instance),
        }
    }

    /// Whether `el`, at the place of the node this was taken for among its
    /// parent's children (or its declaring node's layers), stands for that
    /// node. One another instance made at its place (a component replaced
    /// at its key), or of another kind, is another node, with an id of its
    /// own.
    pub(super) fn stands_for(self, el: &Element) -> bool {
        self == Self::of(el)
    }

    /// Its kind ([`kind_of`]).
    pub(super) fn kind(self) -> u8 {
        self.kind
    }
}

/// What a node was built as, kept beside its slot ([`LayoutTree`]'s
/// `by_id`): all a repair needs to give a retained node whose extra a
/// panicking pass dropped a fresh one with the same identity.
#[derive(Clone, Debug)]
pub(super) struct Ident {
    pub(super) path: NodePath,
    pub(super) ev: Evidence,
}

impl LayoutTree {
    /// The id of a node `build` makes for `el` at `path`: a new node, so a
    /// new id. A cold build names the node as the window's frame shows the
    /// same derived path for the same content kind (D039), else a cold id.
    /// Nothing is reused and no record is kept: correspondence lives in
    /// reconciliation alone.
    pub(super) fn new_id(&mut self, path: &NodePath, el: &Element) -> NodeId {
        if self.by_path.contains_key(path) {
            self.duplicates = self.duplicates.saturating_add(1);
        }
        let carried = self.carried_ids.get_mut(path).and_then(|v| {
            let i = v.iter().position(|&(_, k)| element_shows(el, k))?;
            Some(v.remove(i).0)
        });
        carried.unwrap_or_else(|| self.ids.mint())
    }
}

/// What kind of content a frame node shows, as a cold build matches it to
/// the element built at its path ([`element_shows`]).
pub(super) fn content_kind(content: &super::Content) -> u8 {
    use super::Content;
    match content {
        Content::None => 0,
        Content::Text { .. } => 1,
        Content::Icon { .. } => 2,
        Content::Figures(_) => 3,
        Content::Drawn(_) => 4,
        Content::Image { .. } => 5,
        Content::Input { .. } => 6,
    }
}

/// Whether a node built for `el` may show content of kind `kind`.
fn element_shows(el: &Element, kind: u8) -> bool {
    match el {
        Element::Div(_) => kind == 0,
        Element::Text(_) => kind == 1,
        Element::Icon(_) => kind == 2,
        Element::Figures(_) => kind == 3,
        Element::Drawn(_) => kind == 4 || kind == 0,
        Element::Image(_) => kind == 5 || kind == 0,
        Element::Input(_) => kind == 6,
        Element::Deferred(_) | Element::Component(_) | Element::Empty => false,
    }
}
