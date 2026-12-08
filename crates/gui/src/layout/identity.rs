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
use std::num::NonZeroU32;

use super::LayoutTree;

/// Address of one entry in a frame. It is valid only while that frame
/// holds the entry at this generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Slot {
    index: u32,
    generation: NonZeroU32,
}

const _: () = assert!(std::mem::size_of::<Option<Slot>>() == 8);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SlotExhausted;

impl Slot {
    pub(crate) fn index(self) -> usize {
        usize::try_from(self.index).unwrap_or(usize::MAX)
    }
}

#[derive(Clone, Debug)]
enum Entry<T> {
    Live { generation: NonZeroU32, value: T },
    Free { generation: NonZeroU32, next: Option<u32> },
    Retired,
}

/// Generations and values are kept together for the hot lookup. A vacant
/// entry holds the free-list link, so removing a node needs no allocation.
#[derive(Clone, Debug)]
pub(super) struct SlotTable<T> {
    entries: Vec<Entry<T>>,
    free: Option<u32>,
    live: usize,
}

impl<T> Default for SlotTable<T> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            free: None,
            live: 0,
        }
    }
}

impl<T> SlotTable<T> {
    pub(super) fn reserve(&mut self, nodes: usize) {
        self.entries.reserve(nodes);
    }
    pub(super) fn len(&self) -> usize {
        self.live
    }

    pub(super) fn capacity_used(&self) -> usize {
        self.entries.len()
    }

    pub(super) fn held_bytes(&self) -> usize {
        self.entries.capacity().saturating_mul(std::mem::size_of::<Entry<T>>())
    }

    pub(super) fn live_slot(&self, index: usize) -> Option<Slot> {
        let Entry::Live { generation, .. } = self.entries.get(index)? else {
            return None;
        };
        Some(Slot {
            index: u32::try_from(index).ok()?,
            generation: *generation,
        })
    }

    pub(super) fn insert(&mut self, value: T) -> Result<Slot, SlotExhausted> {
        let slot = if let Some(index) = self.free
            && let Some(entry) = usize::try_from(index).ok().and_then(|i| self.entries.get_mut(i))
            && let Entry::Free { generation, next } = *entry
        {
            self.free = next;
            *entry = Entry::Live { generation, value };
            Slot { index, generation }
        } else {
            let index = u32::try_from(self.entries.len()).map_err(|_| SlotExhausted)?;
            let generation = NonZeroU32::MIN;
            self.entries.push(Entry::Live { generation, value });
            Slot { index, generation }
        };
        self.live = self.live.saturating_add(1);
        Ok(slot)
    }

    pub(super) fn get(&self, slot: Slot) -> Option<&T> {
        match self.entries.get(slot.index())? {
            Entry::Live { generation, value } if *generation == slot.generation => Some(value),
            _ => None,
        }
    }

    pub(super) fn get_mut(&mut self, slot: Slot) -> Option<&mut T> {
        match self.entries.get_mut(slot.index())? {
            Entry::Live { generation, value } if *generation == slot.generation => Some(value),
            _ => None,
        }
    }

    pub(super) fn remove(&mut self, slot: Slot) -> Option<T> {
        let entry = self.entries.get_mut(slot.index())?;
        if !matches!(entry, Entry::Live { generation, .. } if *generation == slot.generation) {
            return None;
        }
        let vacant = if let Some(generation) = slot.generation.checked_add(1) {
            let next = self.free.replace(slot.index);
            Entry::Free { generation, next }
        } else {
            Entry::Retired
        };
        let Entry::Live { value, .. } = std::mem::replace(entry, vacant) else {
            return None;
        };
        self.live = self.live.saturating_sub(1);
        Some(value)
    }

    pub(super) fn clear(&mut self) {
        for i in 0..self.entries.len() {
            if let Some(Entry::Live { generation, .. }) = self.entries.get(i)
                && let Ok(index) = u32::try_from(i)
            {
                self.remove(Slot {
                    index,
                    generation: *generation,
                });
            }
        }
    }
}

#[cfg(test)]
#[test]
fn frame_slot_stale_generation_and_wrap_do_not_resolve() {
    let mut table = SlotTable::default();
    let original = table.insert(1).expect("original slot");
    assert_eq!(table.remove(original), Some(1));
    let mut broken = table.clone();
    if let Some(Entry::Free { generation, .. }) = broken.entries.get_mut(original.index()) {
        *generation = original.generation;
    }
    assert_eq!(broken.insert(2), Ok(original));
    let retired = |entries: &SlotTable<u32>| entries.get(original).is_none();
    assert!(
        !retired(&broken),
        "the check exposed an address reused at the same generation"
    );
    let replacement = table.insert(2).expect("replacement slot");
    assert_eq!(replacement.index(), original.index());
    assert!(retired(&table));
    assert_eq!(table.remove(original), None);
    assert_eq!(table.get(replacement), Some(&2));
    assert_eq!(table.get_mut(original), None);
    *table.get_mut(replacement).expect("live replacement slot") = 3;
    assert_eq!(table.get(replacement), Some(&3));

    let last = Slot {
        generation: NonZeroU32::MAX,
        ..replacement
    };
    *table.entries.get_mut(last.index()).expect("replacement slot") = Entry::Live {
        generation: last.generation,
        value: 2,
    };
    assert_eq!(table.remove(last), Some(2));
    assert_ne!(table.insert(3).expect("fresh slot").index(), last.index());
    assert_eq!(table.get(last), None);
}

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
        Element::Instance(_) => 8,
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
        Element::Deferred(_) | Element::Instance(_) | Element::Empty => false,
    }
}
