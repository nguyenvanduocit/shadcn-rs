//! Typed containers on the element path (ADR-0027): [`row`], [`column()`] and
//! [`stack`] build a box whose children are added through slots, and the
//! layout pass lays it out by `engine::typed` alone (no CSS, no fallback).
//!
//! A slot is an item parameter the parent owns: [`Lay`] writes it on the
//! child's element (`Common::slot`), and no style setter or restyle can
//! reach it. A row's view under [`Lay::each`], [`Lay::show`] or
//! [`Lay::dynamic_view`] runs once per key, in the run-once control nodes
//! of ADR-0026 (`component::control`); the elements it emitted, slots on
//! them, are what the key keeps, so a cold rebuild replays them instead of
//! calling the view again (the control node's cold listing takes the live
//! row as it is).

use std::fmt::Debug;
use std::hash::Hash;
use std::rc::Rc;

use super::engine::typed::{Column as ColumnKind, Row as RowKind, Stack as StackKind};
use super::engine::{self, Child, Item, Slot, Typed};
use crate::component::Row;
use crate::element::{Div, Element, IntoElement, div};

/// A child of a typed container, as its [`Lay`] holds it.
#[derive(Clone)]
pub enum Entry {
    /// A child in the slot of its entry.
    Slotted(Element),
    /// The rows of a control node, each in the slot its view gave it: no
    /// box of its own (a control node has none), so the parent sees its
    /// rows as children of its own.
    Rows(Element),
}

impl<E: IntoElement> Child<Entry> for E {
    fn into_child(self) -> Entry {
        Entry::Slotted(self.into_element())
    }
}

/// What a typed container's builder is given: `row(|r: &mut Lay<_>| …)`.
pub type Lay<C> = engine::Lay<C, Entry>;

/// The kinds of [`Lay`], as `gui::layout::lay::kind::Row`.
pub mod kind {
    pub use super::super::engine::typed::{Column, Row, Stack};
}

/// Children along a line, left to right (right to left where the
/// direction is), each in a slot.
#[must_use]
pub fn row(build: impl FnOnce(&mut Lay<RowKind>)) -> Div {
    let mut lay = Lay::new();
    build(&mut lay);
    container(RowKind::TYPED, lay)
}

/// Children from top to bottom, each in a slot.
#[must_use]
pub fn column(build: impl FnOnce(&mut Lay<ColumnKind>)) -> Div {
    let mut lay = Lay::new();
    build(&mut lay);
    container(ColumnKind::TYPED, lay)
}

/// Children over one another in one box.
#[must_use]
pub fn stack(build: impl FnOnce(&mut Lay<StackKind>)) -> Div {
    let mut lay = Lay::new();
    build(&mut lay);
    container(Typed::stack(), lay)
}

/// `row(…).reverse()`: a row or column placing its children from the other end.
pub trait Reverse {
    /// Reverse the order in which the container places its children.
    #[must_use]
    fn reverse(self) -> Self;
}

impl Reverse for Div {
    fn reverse(mut self) -> Self {
        self.common.typed = self.common.typed.map(Typed::reverse);
        self
    }
}

fn container<C>(typed: Typed, lay: Lay<C>) -> Div {
    let mut d = div();
    d.common.typed = Some(typed);
    d.kind.extend(entries(lay));
    d
}

/// The elements of `lay`'s entries, each in its slot. Nothing
/// (`Element::Empty`) in a slot is no child: no item, no gap.
fn entries<C>(lay: Lay<C>) -> impl Iterator<Item = Element> {
    lay.into_entries().into_iter().filter_map(|(item, entry)| match entry {
        Some(Entry::Rows(range)) => Some(range),
        Some(Entry::Slotted(Element::Empty)) => None,
        Some(Entry::Slotted(el)) => Some(slotted(el, item)),
        None => Some(slotted(div().into_element(), item)),
    })
}

/// `el` in the slot `item`, on the box that is its: its own, a layer's
/// content's, or (a component) its output's root's, which the component
/// gives the slot as it marks its root. No box is added.
fn slotted(mut el: Element, item: Item) -> Element {
    match &mut el {
        Element::Deferred(d) => {
            let d = Rc::make_mut(d);
            d.child = slotted(std::mem::take(&mut d.child), item);
        }
        Element::Instance(c) => match Rc::get_mut(c) {
            Some(c) => c.slot = Some(item),
            None => eprintln!("gui: `{}` is placed twice; only its first place takes a slot", c.name),
        },
        other => {
            if let Some(c) = other.common_mut() {
                c.slot = Some(item);
            }
        }
    }
    el
}

/// What a row's view emitted, as the one element its control row keeps:
/// nothing, its one child, or several children as a range of their own.
fn rows_of<C>(lay: Lay<C>) -> Element {
    let mut out: Vec<Element> = entries(lay).collect();
    match out.len() {
        0 => Element::Empty,
        1 => out.pop().unwrap_or_default(),
        _ => {
            let out: Rc<[Element]> = out.into();
            let n = out.len();
            crate::component::each(
                move || (0..n).collect::<Vec<usize>>(),
                |i| *i,
                move |r| out.get(r.index()).cloned().unwrap_or_default(),
            )
            .into_element()
        }
    }
}

/// A [`Lay::show`] being given: its control node goes into the container
/// when this is dropped (at the end of the statement), after
/// [`ShowSlots::or_else`] if one follows, in the place the `show` was
/// called (the borrow of the builder lets nothing in between).
pub struct ShowSlots<'a, C> {
    lay: &'a mut Lay<C>,
    show: Option<crate::component::Show>,
}

impl<C: 'static> ShowSlots<'_, C> {
    /// The other branch, given the same builder.
    pub fn or_else(mut self, view: impl Fn(&mut Lay<C>) + 'static) {
        self.show = self.show.take().map(|s| {
            s.or_else(move || {
                let mut lay = Lay::new();
                view(&mut lay);
                rows_of(lay)
            })
        });
    }
}

impl<C> Drop for ShowSlots<'_, C> {
    fn drop(&mut self) {
        if let Some(show) = self.show.take() {
            self.lay.push(Slot::Hug, Some(Entry::Rows(show.into_element())));
        }
    }
}

impl<C: 'static> engine::Lay<C, Entry> {
    /// One row per item of `items`, told apart by `key` (the free
    /// [`crate::component::each`]): each row's view adds its slots to the
    /// container, once per key.
    #[track_caller]
    pub fn each<T, K>(
        &mut self,
        items: impl Fn() -> Vec<T> + 'static,
        key: impl Fn(&T) -> K + 'static,
        view: impl Fn(&mut Self, Row<T, K>) + 'static,
    ) where
        T: Clone + Eq + 'static,
        K: Clone + Eq + Hash + Debug + 'static,
    {
        let range = crate::component::each(items, key, move |row| {
            let mut lay = Self::new();
            view(&mut lay, row);
            rows_of(lay)
        });
        self.push(Slot::Hug, Some(Entry::Rows(range.into_element())));
    }

    /// The slots `view` adds while `when()` holds ([`crate::component::show`]);
    /// [`ShowSlots::or_else`] gives the other branch.
    #[track_caller]
    pub fn show(&mut self, when: impl Fn() -> bool + 'static, view: impl Fn(&mut Self) + 'static) -> ShowSlots<'_, C> {
        let show = crate::component::show(when, move || {
            let mut lay = Self::new();
            view(&mut lay);
            rows_of(lay)
        });
        ShowSlots {
            lay: self,
            show: Some(show),
        }
    }

    /// The slots `view(&k)` adds for the `k` that `which()` gives, mounted
    /// again only when it is not equal ([`crate::component::dynamic_view`]).
    #[track_caller]
    pub fn dynamic_view<K>(&mut self, which: impl Fn() -> K + 'static, view: impl Fn(&mut Self, &K) + 'static)
    where
        K: Clone + Eq + Debug + 'static,
    {
        let range = crate::component::dynamic_view(which, move |k| {
            let mut lay = Self::new();
            view(&mut lay, k);
            rows_of(lay)
        });
        self.push(Slot::Hug, Some(Entry::Rows(range.into_element())));
    }
}
