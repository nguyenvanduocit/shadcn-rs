//! Control nodes (ADR-0026, K4a): [`show`], [`each`], [`dynamic_view`],
//! [`keyed`] and [`redraw`], the only places where structure changes after a
//! mount.
//!
//! A control node has no box: what it holds is a range of its parent's
//! children, spliced in where it was placed ([`super::resolve_element`]). Each row
//! (a branch of `show` or `dynamic_view` is a row too) has a scope of its
//! own, a child of the control node's, and its view runs in it **once**,
//! untracked: the element it returns is kept and given back every frame,
//! so nothing of a kept row runs again, moves included. Values inside a
//! row change through its bindings, and through the row's signals
//! ([`Row::item`], [`Row::index`]) the commit writes.
//!
//! **The commit** ([`Rows::commit`]) runs when the node's source changed:
//! it reads the source tracked by the node alone, skips the common prefix
//! and suffix of the old and new rows, and moves only the kept rows outside
//! the longest increasing subsequence of their old places (Vue Vapor's
//! `createFor`). A kept key is the same row: same scope, same state, same
//! instance, the same key its root is placed by ([`super::Instance::key`]),
//! so its layout node is kept through a move. Rows are told apart by key and
//! occurrence: the n-th row with an equal key is (key, n), every item is
//! shown, and the duplicate is reported in every build ([`take_duplicate_keys`]).
//!
//! **One store per item and key type** (GUI-MONO 2b, D264/D265): what reads
//! an item or a key (the key matching, the occurrences, the item and index
//! writes, a row's mount, the cold listing and the referee's own listing) is
//! compiled per `(T, K)` in [`Rows`]; everything that works on row identities
//! alone (the longest increasing run, the teardown, the exits and their
//! order, the referee's checks) is compiled once, in [`Core`]. The store is
//! entered once per commit and once per mounted row, never per kept row
//! (after Leptos's keyed diff, `tachys/src/view/keyed.rs`: generic over the
//! key only, it yields an index mapping that the rest applies).
//!
//! **A cold frame never runs the commit** ([`Rows::cold`]): it lists the
//! source again, takes the live row of each (key, occurrence) as it is and
//! mounts the ones the live tree lacks inside the fork (ADR-0026, "What a cold
//! frame runs"). The cold tree is built beside the live one (ADR-0028), so the
//! commit keeps no undo log of the retained tree. **The structural referee**
//! lists every control node's source and compares it with the
//! range the node gave its parent and with each row's signals. It shares no
//! code with the diff, the LIS or the commit: its mapping from identity to
//! record is its own.

use crate::hash::{Map, Set};
use std::any::TypeId;
use std::cell::{Cell, RefCell};
use std::fmt::{self, Debug};
use std::hash::{Hash, Hasher};
use std::panic::Location;
use std::rc::Rc;

use super::presence::{Exit, Exits, leaving_copy, may_exit, successors};
use super::{
    ComponentElement, Fault, Id, InstanceKey, PopCurrent, apply_marks, cleared, contain, contain_binding, create,
    opaque, path_step, resolve_into, unmount, with_tree,
};
use crate::element::{Element, ElementKey, IntoElement};
use crate::reactive::{Scope, Signal};

/// A row of an [`each`]: a `Copy` handle on what the commit keeps for it.
///
/// Its item and its index are signals of the row, written by the commit
/// when they changed (a kept key gets its new data; a moved row its new
/// index). Read them inside a binding to follow them; a view reads them
/// untracked, as it runs once.
pub struct Row<T: 'static, K: 'static> {
    item: Signal<T>,
    place: Signal<Place<K>>,
}

impl<T: 'static, K: 'static> Clone for Row<T, K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: 'static, K: 'static> Copy for Row<T, K> {}

impl<T: 'static, K: 'static> Debug for Row<T, K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Row").finish_non_exhaustive()
    }
}

/// A row's key, fixed for its life, and its index among the present rows.
#[derive(Clone, PartialEq, Eq)]
struct Place<K> {
    key: K,
    index: usize,
}

impl<T: Clone + 'static, K: Clone + 'static> Row<T, K> {
    /// The row's item, tracked: a binding that reads it runs again when a
    /// commit gives this key new data.
    #[must_use]
    #[cfg_attr(debug_assertions, track_caller)]
    pub fn item(&self) -> T {
        self.item.get()
    }

    /// The row's item, tracked, by reference.
    #[cfg_attr(debug_assertions, track_caller)]
    pub fn with_item<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        self.item.with(f)
    }

    /// The row's item, untracked (what a view reads as it builds).
    #[must_use]
    pub fn item_untracked(&self) -> T {
        self.item.get_untracked()
    }

    /// Its index among the rows present now, tracked: written by a commit
    /// that moved it, never by one that did not.
    #[must_use]
    #[cfg_attr(debug_assertions, track_caller)]
    pub fn index(&self) -> usize {
        self.place.with(|p| p.index)
    }

    /// Its key, fixed for the row's life.
    #[must_use]
    pub fn key(&self) -> K {
        self.place.with_untracked(|p| p.key.clone())
    }
}

/// A list kept by key (see [`each`]). An element: place it among a box's
/// children.
#[must_use]
pub struct Each(Element);

impl IntoElement for Each {
    fn into_element(self) -> Element {
        self.0
    }
}

/// One row per item of `items`, told apart by `key`: the view of a key runs
/// once, when it first comes; a key kept is the same row, with its state,
/// focus and layout node, wherever it moves; a key gone is unmounted, its
/// scope disposed and its cleanups run, once.
///
/// `items` and `key` are the node's source, tracked by the node alone: a
/// write to what they read marks the node for the next structure commit and
/// nothing else. `view` is called untracked, in the row's own scope.
///
/// Equal keys are reported ([`take_duplicate_keys`]) and shown all the
/// same: the n-th row with a key is that key's n-th occurrence.
///
/// Items are `Eq`: equality decides whether a kept row's item is written,
/// and an item that is not equal to itself (a float's NaN) would be written
/// every commit and could never be checked. Wrap such data in a type whose
/// equality is total (ADR-0026, "Lists"):
///
/// ```compile_fail,E0277
/// use gui::component::each;
/// let _ = each(|| vec![f32::NAN], |_| 0_u32, |_| gui::text("nan"));
/// ```
#[track_caller]
pub fn each<T, K, E>(
    items: impl Fn() -> Vec<T> + 'static,
    key: impl Fn(&T) -> K + 'static,
    view: impl Fn(Row<T, K>) -> E + 'static,
) -> Each
where
    T: Clone + Eq + 'static,
    K: Clone + Eq + Hash + Debug + 'static,
    E: IntoElement,
{
    Each(node(
        "each",
        Location::caller(),
        Rc::new(items),
        Rc::new(key),
        Rc::new(move |row| {
            store_call();
            view(row).into_element()
        }),
    ))
}

/// A branch shown while a condition holds (see [`show`]).
#[must_use]
pub struct Show {
    when: Rc<dyn Fn() -> bool>,
    then: Rc<dyn Fn() -> Element>,
    otherwise: Option<Rc<dyn Fn() -> Element>>,
    site: &'static Location<'static>,
}

impl Show {
    /// The branch mounted while the condition does not hold.
    pub fn or_else<E: IntoElement>(mut self, view: impl Fn() -> E + 'static) -> Self {
        self.otherwise = Some(Rc::new(move || view().into_element()));
        self
    }
}

impl IntoElement for Show {
    fn into_element(self) -> Element {
        let Self {
            when,
            then,
            otherwise,
            site,
        } = self;
        let has_else = otherwise.is_some();
        node(
            "show",
            site,
            Rc::new(move || match (when(), has_else) {
                (true, _) => vec![true],
                (false, true) => vec![false],
                (false, false) => Vec::new(),
            }),
            Rc::new(|branch: &bool| *branch),
            Rc::new(move |row: Row<bool, bool>| {
                store_call();
                if row.key() {
                    then()
                } else {
                    otherwise.as_ref().map_or(Element::Empty, |v| v())
                }
            }),
        )
    }
}

/// Mount `view` while `when()` holds; [`Show::or_else`] gives the other
/// branch. A branch mounts when its condition starts to hold and is
/// unmounted (its scope disposed) when it stops: its view runs once per
/// mount. `when` is tracked by the node alone.
#[track_caller]
pub fn show<E: IntoElement>(when: impl Fn() -> bool + 'static, view: impl Fn() -> E + 'static) -> Show {
    Show {
        when: Rc::new(when),
        then: Rc::new(move || view().into_element()),
        otherwise: None,
        site: Location::caller(),
    }
}

/// What may say *which* view shows (to [`dynamic_view`] or [`keyed`]): a value
/// that names something and is equal only to itself. A view goes with its
/// scroll offset, focus and drags when its choice changes, so data has no
/// place here: collections and shared pointers are not choices.
///
/// Implement it for an enum of yours that names a view. One whose variants
/// carry data says two things at once: give its kind here, and show the
/// data. The key of a [`keyed`] is `Hash` too.
///
/// ```compile_fail,E0277
/// use gui::component::keyed;
/// let _ = keyed(|| Some(vec![1]), |rows| rows.clone(), |_| gui::text("rows"));
/// ```
#[diagnostic::on_unimplemented(
    message = "`{Self}` is data, not a choice of view",
    label = "a change of this value would throw the view away with its scroll, focus and drags",
    note = "to show data in a view that stays: `keyed(value, key, view)`, or `each` for a list",
    note = "to draw a small piece again from its data: `redraw(value, view)`",
    note = "for an enum of yours that names a view: `impl gui::component::Choice for {Self} {{}}`"
)]
pub trait Choice: Clone + Eq + Debug + 'static {}

macro_rules! choices {
    ($($t:ty),* $(,)?) => { $(impl Choice for $t {})* };
}

choices!(
    (),
    bool,
    char,
    u8,
    u16,
    u32,
    u64,
    u128,
    usize,
    i8,
    i16,
    i32,
    i64,
    i128,
    isize,
    &'static str,
    String,
    Rc<str>,
    std::sync::Arc<str>,
);

impl<T: Choice> Choice for Option<T> {}
impl<A: Choice, B: Choice> Choice for (A, B) {}
impl<A: Choice, B: Choice, C: Choice> Choice for (A, B, C) {}
impl<A: Choice, B: Choice, C: Choice, D: Choice> Choice for (A, B, C, D) {}

/// One view at a time (see [`dynamic_view`], [`keyed`] and [`redraw`]).
#[must_use]
pub struct Dynamic(Element);

impl IntoElement for Dynamic {
    fn into_element(self) -> Element {
        self.0
    }
}

/// `view(&k)` for the `k` that `which()` gives, mounted again only when
/// `which()` gives a value that is not equal: the old one is unmounted, its
/// scope disposed, and `view` runs once for the new one. `which` is tracked
/// by the node alone.
///
/// The value says which view shows, and the old one's scroll offset, focus
/// and drags go with it. Data shown by a view that stays goes to [`keyed`],
/// so data does not compile here ([`Choice`]):
///
/// ```compile_fail,E0277
/// use gui::component::dynamic_view;
/// let _ = dynamic_view(|| vec![1], |rows| gui::text(format!("{rows:?}")));
/// ```
#[track_caller]
pub fn dynamic_view<K, E>(which: impl Fn() -> K + 'static, view: impl Fn(&K) -> E + 'static) -> Dynamic
where
    K: Choice,
    E: IntoElement,
{
    chosen("dynamic_view", Location::caller(), which, view)
}

/// `view` while `value()` gives something, kept for as long as `key` says
/// it is the same thing: it runs once per key, and reads what it shows from
/// its [`Row`], which gets each new value. Its scroll offset, focus, drags
/// and signals stay while its data changes. Another key, or `None`, unmounts
/// it. It is an [`each`] of at most one row; `value` and `key` are tracked by
/// the node alone.
///
/// ```
/// use gui::component::{Row, each, keyed};
/// #[derive(Clone, PartialEq, Eq)]
/// struct Folder {
///     id: u64,
///     files: Vec<String>,
/// }
/// let open = gui::Signal::new(None::<Folder>);
/// let _ = keyed(
///     move || open.get(),
///     |folder| folder.id,
///     |row: Row<Folder, u64>| {
///         gui::div().child(each(
///             move || row.with_item(|folder| folder.files.clone()),
///             String::clone,
///             |file| gui::text(file.key()),
///         ))
///     },
/// );
/// ```
#[track_caller]
pub fn keyed<T, K, E>(
    value: impl Fn() -> Option<T> + 'static,
    key: impl Fn(&T) -> K + 'static,
    view: impl Fn(Row<T, K>) -> E + 'static,
) -> Dynamic
where
    T: Clone + Eq + 'static,
    K: Choice + Hash,
    E: IntoElement,
{
    Dynamic(node(
        "keyed",
        Location::caller(),
        Rc::new(move || value().into_iter().collect()),
        Rc::new(key),
        Rc::new(move |row| {
            store_call();
            view(row).into_element()
        }),
    ))
}

/// `view(&t)` for the `t` that `value()` gives, thrown away and run again
/// for every value that is not equal: for a small piece made from its data
/// whole, such as a label of several runs.
///
/// Whatever the engine keeps for the old view goes with it. A redraw that
/// took a scroll offset, the focus or a drag with it is reported
/// ([`super::LostState`], in the frame's report): show that data with
/// [`keyed`] or [`each`].
///
/// An old view with an exit animation plays it, and a value that comes back
/// meanwhile brings that view back as it was, as every control node does.
#[track_caller]
pub fn redraw<T, E>(value: impl Fn() -> T + 'static, view: impl Fn(&T) -> E + 'static) -> Dynamic
where
    T: Clone + Eq + Debug + 'static,
    E: IntoElement,
{
    chosen(REDRAW, Location::caller(), value, view)
}

/// The name of a [`redraw`]'s node.
const REDRAW: &str = "redraw";

/// One view at a time, made again for every value that is not equal.
fn chosen<K, E>(
    name: &'static str,
    site: &'static Location<'static>,
    which: impl Fn() -> K + 'static,
    view: impl Fn(&K) -> E + 'static,
) -> Dynamic
where
    K: Clone + Eq + Debug + 'static,
    E: IntoElement,
{
    Dynamic(node(
        name,
        site,
        Rc::new(move || vec![Chosen(which())]),
        Rc::new(Chosen::clone),
        Rc::new(move |row: Row<Chosen<K>, Chosen<K>>| {
            store_call();
            view(&row.key().0).into_element()
        }),
    ))
}

/// The value of a [`dynamic_view`] or a [`redraw`], as the key of its one
/// row. Hashed to one value, which a list of one row never minds.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Chosen<K>(K);

impl<K> Hash for Chosen<K> {
    fn hash<H: Hasher>(&self, _: &mut H) {}
}

/// The placeholder of a control node, its description kept for its mount.
fn node<T, K>(
    name: &'static str,
    site: &'static Location<'static>,
    items: Rc<dyn Fn() -> Vec<T>>,
    key: Rc<dyn Fn(&T) -> K>,
    view: Rc<dyn Fn(Row<T, K>) -> Element>,
) -> Element
where
    T: Clone + Eq + 'static,
    K: Clone + Eq + Hash + Debug + 'static,
{
    let desc: Rc<dyn Control> = Rc::new(Desc {
        items,
        key,
        view,
        site,
        name,
    });
    ComponentElement {
        retry_window: false,
        key: None,
        name,
        site: crate::profile::site::Key::Engine(name),
        mount: super::Mount::Control(desc),
        type_id: TypeId::of::<Desc<T, K>>(),
        fallthrough: None,
        slot: None,
    }
    .into_element()
}

/// A control node's description: immutable, shared by every mount of it.
pub(super) trait Control {
    /// The state of a new mount of it.
    fn fresh(&self) -> Box<dyn State>;
}

/// What a control node's instance keeps ([`super::Instance::control`]).
/// Taken out of the tree while its user code runs, put back after.
pub(super) trait State {
    /// A copy, for a cold frame's log of the instance.
    #[cfg(debug_assertions)]
    fn clone_box(&self) -> Box<dyn State>;
    /// Read the source (the caller tracks it), kept for the commit.
    fn read(&mut self);
    /// The live row instances in order. Set `changed` when the commit edits the range.
    fn commit(&mut self, me: Id, scope: Scope, changed: &mut bool) -> Vec<Id>;
    /// The cold listing; the row instances in source order.
    fn cold(&mut self, me: Id, scope: Scope) -> Vec<Id>;
    /// Tear down the leaving rows whose exits ended, whatever the source
    /// does: an exit's end is the clock's (K4d r1, C).
    fn end_exits(&mut self, me: Id);
    /// Apply resolved exit durations and return the earliest reported deadline.
    fn report_exits(&mut self, reports: &[(Id, Option<u64>)]) -> Option<u64>;
    /// The rows as the last commit left them, the leaving ones at their
    /// places among them (ADR-0026, "Leaving").
    fn order(&self) -> Vec<Id>;
    /// The rows that leave, playing their exits (none: empty, no
    /// allocation).
    fn leaving(&self) -> Vec<Id>;
    /// The referee's findings for node `me` against `tree`, what the live
    /// root last gave layout ([`referee`]).
    #[cfg(debug_assertions)]
    fn referee(&self, me: Id, tree: &Physical) -> Vec<String>;
}

struct Desc<T: 'static, K: 'static> {
    items: Rc<dyn Fn() -> Vec<T>>,
    key: Rc<dyn Fn(&T) -> K>,
    view: Rc<dyn Fn(Row<T, K>) -> Element>,
    site: &'static Location<'static>,
    name: &'static str,
}

impl<T: 'static, K: 'static> Desc<T, K> {
    /// Where it was made, of a [`redraw`]: what a view it replaces lost is
    /// reported by.
    fn redraws_at(&self) -> Option<&'static Location<'static>> {
        (self.name == REDRAW).then_some(self.site)
    }
}

impl<T: 'static, K: 'static> Clone for Desc<T, K> {
    fn clone(&self) -> Self {
        Self {
            items: Rc::clone(&self.items),
            key: Rc::clone(&self.key),
            view: Rc::clone(&self.view),
            site: self.site,
            name: self.name,
        }
    }
}

impl<T, K> Control for Desc<T, K>
where
    T: Clone + Eq + 'static,
    K: Clone + Eq + Hash + Debug + 'static,
{
    fn fresh(&self) -> Box<dyn State> {
        Box::new(Rows {
            desc: self.clone(),
            rows: Vec::new(),
            retired: None,
            read: None,
            held: Vec::new(),
            reported: Vec::new(),
            left: Vec::new(),
            leaving_by_key: LeavingIndex::default(),
            core: Core::default(),
        })
    }
}

/// A row as the commit keeps it.
struct Kept<T: 'static, K: 'static> {
    key: K,
    /// Which occurrence of `key` it is (0 unless keys repeat).
    occ: u32,
    /// The key its root is placed by: its layout identity.
    ident: ElementKey,
    logical: ElementKey,
    inst: Id,
    item: Signal<T>,
    place: Signal<Place<K>>,
}

impl<T: 'static, K: Clone + 'static> Clone for Kept<T, K> {
    fn clone(&self) -> Self {
        Self {
            key: self.key.clone(),
            occ: self.occ,
            ident: self.ident,
            logical: self.logical,
            inst: self.inst,
            item: self.item,
            place: self.place,
        }
    }
}

/// The source as the last read gave it.
#[derive(Clone)]
struct Read<T, K> {
    items: Vec<T>,
    keys: Vec<K>,
}

type Retired<K> = Rc<RefCell<Vec<(K, u32, ElementKey)>>>;

/// The store of a keyed node: what reads its items and keys, compiled per
/// `(T, K)` (GUI-MONO 2b). Its identity work goes to [`Core`].
struct Rows<T: 'static, K: 'static> {
    desc: Desc<T, K>,
    /// The rows, in the order the parent is given them.
    rows: Vec<Kept<T, K>>,
    retired: Option<Retired<K>>,
    read: Option<Read<T, K>>,
    /// Identities whose view panicked in a turn (ADR-0015): absent until
    /// the next commit tries them again; a cold frame leaves them absent.
    held: Vec<(K, u32)>,
    /// The keys duplicated at the last commit, reported once while they
    /// stay so.
    reported: Vec<K>,
    /// The leaving rows' records, each at the slot its exit names
    /// ([`Leave::slot`]).
    left: Vec<Option<Kept<T, K>>>,
    /// Each leaving row's slot and instance by its identity in the source
    /// (key, occurrence): a revival finds it in O(1) (K4d r1, D).
    leaving_by_key: LeavingIndex<K>,
    core: Core,
}

impl<T: Clone + 'static, K: Clone + 'static> Clone for Rows<T, K> {
    fn clone(&self) -> Self {
        Self {
            desc: self.desc.clone(),
            rows: self.rows.clone(),
            retired: None,
            read: self.read.clone(),
            held: self.held.clone(),
            reported: self.reported.clone(),
            left: self.left.clone(),
            leaving_by_key: self.leaving_by_key.clone(),
            core: self.core.clone(),
        }
    }
}

type LeavingEntry<K> = (Rc<(K, u32)>, (usize, Id));

struct LeavingIndex<K>(crate::hash::Map<Rc<(K, u32)>, (usize, Id)>);

impl<K> Default for LeavingIndex<K> {
    fn default() -> Self {
        Self(crate::hash::Map::default())
    }
}

fn leaving_instance_order<K>((_, (_, instance)): &LeavingEntry<K>) -> (usize, u32) {
    (instance.slot, instance.generation)
}

impl<K> Clone for LeavingIndex<K> {
    fn clone(&self) -> Self {
        // A check's copy shares the keys. No caller Clone, Hash or Eq
        // runs when the instance copies this index.
        Self(self.0.clone())
    }
}

impl<K> Drop for LeavingIndex<K> {
    fn drop(&mut self) {
        if std::mem::needs_drop::<K>() {
            let mut keys: Vec<_> = self.0.drain().collect();
            keys.sort_unstable_by_key(leaving_instance_order);
            let mut drops = crate::engine::Gather::new();
            for (key, _) in keys {
                drops.run(|| drop(key));
            }
            drops.finish();
        }
    }
}

#[cfg(test)]
#[test]
fn audit_r2_leaving_index_shares_keys_and_drops_in_instance_order() {
    struct Key(u8, Rc<RefCell<Vec<(bool, u8)>>>);
    impl Clone for Key {
        fn clone(&self) -> Self {
            self.1.borrow_mut().push((true, self.0));
            Self(self.0, Rc::clone(&self.1))
        }
    }
    impl PartialEq for Key {
        fn eq(&self, other: &Self) -> bool {
            self.0 == other.0
        }
    }
    impl Eq for Key {}
    impl Hash for Key {
        fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
            self.0.hash(h);
        }
    }
    impl Drop for Key {
        fn drop(&mut self) {
            self.1.borrow_mut().push((false, self.0));
        }
    }
    for seed in crate::testing::DRAIN_HASH_SEEDS {
        crate::testing::with_hash_seed(seed, || {
            let log = Rc::default();
            let mut index = LeavingIndex::default();
            for id in crate::testing::drain_order_keys() {
                let slot = usize::from(id);
                index.0.insert(
                    Rc::new((Key(id, Rc::clone(&log)), 0)),
                    (slot, Id { slot, generation: 1 }),
                );
            }
            let copy = index.clone();
            assert!(log.take().is_empty());
            drop(copy);
            assert!(log.take().is_empty());
            drop(index);
            assert_eq!(log.take(), (0..64).map(|id| (false, id)).collect::<Vec<_>>());
        });
    }
}

/// The exits that ended, the last placed first, and each shown row's place.
type Ended = (Vec<Exit<Id, Leave>>, Map<Id, usize>);

/// What a keyed node keeps that no item or key type touches: the rows'
/// order, their exits and the referee's record. Compiled once (GUI-MONO 2b).
#[derive(Clone, Default)]
struct Core {
    /// Mount order within this control. The keyed diff keeps each placement through moves and revival.
    next_row: u64,
    /// The rows that left with an exit to play, frozen, by instance, each
    /// at the place it held ([`Exits`], ADR-0026 "Leaving").
    exits: Exits<Id, Leave>,
    /// How many record slots the leaving rows have used, and those free
    /// again (reset once none leaves).
    slots: usize,
    free: Vec<usize>,
    /// What the node showed as its last live commit began, read from the
    /// range it gave its parent (debug builds): the referee's own record of
    /// the order a commit started from (K4d r1, E).
    #[cfg(debug_assertions)]
    shown: Option<Rc<Shown>>,
    /// The order last given, the leaving rows at their places: what a row
    /// that starts leaving finds its place in.
    merged: Vec<Id>,
}

/// A row that leaves: its layout identity, the slot of its record in the
/// store, and when its exits end.
#[derive(Clone, Debug)]
struct Leave {
    ident: ElementKey,
    slot: usize,
    /// Pending until layout reports the resolved deadline.
    until: Option<u64>,
}

/// The commit's mapping from the old rows to the new places: the common
/// prefix `..start`, the suffix (`old_end..` to `new_end..`), each middle
/// place's old row (or [`NONE`]) and the old rows that left, by their
/// places among the old rows (one word per row, as before the split).
struct Diff {
    start: usize,
    old_end: usize,
    new_end: usize,
    from: Vec<usize>,
    gone: Vec<usize>,
}

impl Diff {
    /// The old row new place `j` keeps, and whether it moves (off the
    /// longest increasing run `stays`).
    fn source(&self, j: usize, stays: &[bool]) -> (Option<usize>, bool) {
        if j < self.start {
            return (Some(j), false);
        }
        if j >= self.new_end {
            return (Some(self.old_end.saturating_add(j.saturating_sub(self.new_end))), false);
        }
        let m = j.saturating_sub(self.start);
        let f = self.from.get(m).copied().filter(|&f| f != NONE);
        (f, f.is_some() && !stays.get(m).copied().unwrap_or(false))
    }
}

/// A record as the referee reads it (non-generic): what [`Core::referee`]
/// checks against the tree and the source listing.
#[cfg(debug_assertions)]
struct Record {
    inst: Id,
    ident: ElementKey,
    occ: u32,
    /// The index its row's signal says.
    index: usize,
    /// Whether its row's signal says another key than the record.
    other_key: bool,
}

/// A place of the source as the referee lists it (non-generic).
#[cfg(debug_assertions)]
struct Listed {
    /// Its place in the source (for its key's text).
    at: usize,
    occ: u32,
    /// The record of its identity, by the referee's own mapping.
    row: Option<usize>,
    /// Whether its identity is also leaving.
    leaving: bool,
    /// Whether the record's item differs from the source's.
    stale: bool,
}

/// A text made only when it is printed (a finding's key).
#[cfg(debug_assertions)]
struct Lazy<F>(F);

#[cfg(debug_assertions)]
impl<F: Fn() -> String> fmt::Display for Lazy<F> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&(self.0)())
    }
}

/// Whose key [`Core::referee`] says in a finding.
#[derive(Clone, Copy)]
#[cfg(debug_assertions)]
enum KeyOf {
    Record(usize),
    Exit(usize),
    Source(usize),
}

/// No old row: a new place's row is mounted.
const NONE: usize = usize::MAX;

impl<T, K> Rows<T, K>
where
    T: Clone + Eq + 'static,
    K: Clone + Eq + Hash + Debug + 'static,
{
    /// Mount the row of (`key`, `occ`) at `index`: its view runs once, in
    /// a scope of its own under the node's. `None` when the view panicked
    /// in a turn (held, [`Self::held`]).
    fn mount(
        desc: &Desc<T, K>,
        core: &mut Core,
        me: Id,
        scope: Scope,
        (key, occ, previous): (K, u32, Option<ElementKey>),
        item: T,
        index: usize,
    ) -> Option<Kept<T, K>> {
        let ident = core.next_ident(me)?;
        let view = Rc::clone(&desc.view);
        let place = Place {
            key: key.clone(),
            index,
        };
        let mut made = None;
        let logical = previous.unwrap_or(ident);
        let inst = mount_row(me, scope, (ident, logical), desc.name, || {
            let item = Signal::new(item);
            let place = Signal::new(place);
            made = Some((item, place));
            view(Row { item, place })
        })?;
        let (item, place) = made?;
        tally(Tally::Mount);
        Some(Kept {
            key,
            occ,
            ident,
            logical,
            inst,
            item,
            place,
        })
    }

    fn take_retired(&self, key: &K, occurrence: u32) -> Option<ElementKey> {
        let mut rows = self.retired.as_ref()?.borrow_mut();
        let at = rows.iter().position(|(old, n, _)| old == key && *n == occurrence)?;
        Some(rows.swap_remove(at).2)
    }

    fn retire(&mut self, row: Kept<T, K>) {
        let mut key = Some(row.key);
        crate::profile::wire::remember_row(&mut || {
            let rows = self.retired.get_or_insert_with(Default::default);
            if let Some(key) = key.take() {
                rows.borrow_mut().push((key, row.occ, row.logical));
            }
            rows.clone()
        });
    }

    /// The order given from now on: the present rows, each leaving one
    /// put back at its place. None leaving (most lists, most commits): the
    /// rows, into the buffer kept, no list of them made first (K4d r1, F).
    fn merge(&mut self) {
        let merged = &mut self.core.merged;
        merged.clear();
        merged.extend(self.rows.iter().map(|r| r.inst));
        self.core.merge_exits();
    }

    /// Tear down the leaving rows whose exits ended, the last placed first;
    /// each one's record goes right after its own teardown (as before the
    /// split: class 4).
    fn end_exits(&mut self, me: Id) {
        let Some((ended, mut at)) = self.core.ended(me) else {
            return;
        };
        let mut all = crate::engine::Gather::new();
        for (n, e) in ended.into_iter().enumerate() {
            let kept = self.left.get_mut(e.row.slot).and_then(Option::take);
            let identity = kept.as_ref().map(|k| (k.key.clone(), k.occ));
            if let Some(identity) = &identity
                && self.leaving_by_key.0.get(identity) == Some(&(e.row.slot, e.id))
            {
                self.leaving_by_key.0.remove(identity);
            }
            self.core.end_one(me, &mut all, n, &e, &mut at);
            if let Some(row) = kept {
                self.retire(row);
            }
        }
        self.core.after_ended(me, &at);
        self.forget_left();
        all.finish();
    }

    /// What left goes, the last placed first (the teardown order), each
    /// row's record dropped right after its own teardown (class 4): a row
    /// whose output declares an exit that plays leaves (frozen, its scope
    /// alive, at its place) and its record is kept for its revival; any
    /// other is unmounted, its scope disposed. One word and one byte per
    /// removed row, as before the split.
    fn tear_down(&mut self, me: Id, gone: &[usize], old: &mut [Option<Kept<T, K>>]) {
        let now = crate::clock::frame_nanos();
        let play = EXITS_PLAY.get();
        let nominated: Vec<bool> = gone
            .iter()
            .map(|&i| {
                play && !suppressed(Suppress::NoLeave)
                    && old
                        .get(i)
                        .and_then(Option::as_ref)
                        .is_some_and(|r| row_may_exit(r.inst))
            })
            .collect();
        let anchored = !self.core.exits.is_empty() || nominated.contains(&true);
        let next: Map<Id, Option<Id>> = if anchored {
            let torn: Set<Id> = gone
                .iter()
                .zip(&nominated)
                .filter(|(_, n)| !**n)
                .filter_map(|(&i, _)| old.get(i).and_then(Option::as_ref).map(|r| r.inst))
                .collect();
            let gone_ids: Set<Id> = gone
                .iter()
                .filter_map(|&i| old.get(i).and_then(Option::as_ref).map(|r| r.inst))
                .collect();
            self.core.next_of(&torn, &gone_ids)
        } else {
            Map::default()
        };
        let mut torn_now: Map<Id, Option<Id>> = Map::default();
        for (n, (&i, nominated)) in gone.iter().zip(nominated).rev().enumerate() {
            let Some(row) = old.get_mut(i).and_then(Option::take) else {
                continue;
            };
            if n == 0 && suppressed(Suppress::DropRecord) {
                continue;
            }
            if let Some(site) = self.desc.redraws_at()
                && let Some(view) = with_tree(|t| t.get(row.inst).map(|i| i.scope))
            {
                super::lost::replaced(site, view);
            }
            let before = next.get(&row.inst).copied().flatten();
            if nominated {
                let slot = self.core.start_exit(me, row.inst, row.ident, before, now);
                self.leaving_by_key
                    .0
                    .insert(Rc::new((row.key.clone(), row.occ)), (slot, row.inst));
                if self.left.len() <= slot {
                    self.left.resize_with(slot.saturating_add(1), || None);
                }
                if let Some(at) = self.left.get_mut(slot) {
                    *at = Some(row);
                }
            } else {
                if anchored {
                    torn_now.insert(row.inst, before);
                }
                finish_row(me, row.inst, row.ident);
                self.retire(row);
                tally(Tally::Unmount);
            }
        }
        self.core.exits.removed(&torn_now);
    }

    /// None leaving: the leaving records' slots start again.
    fn forget_left(&mut self) {
        if self.core.exits.is_empty() && self.core.slots > 0 {
            self.left.clear();
            drop(std::mem::take(&mut self.leaving_by_key));
            self.core.free.clear();
            self.core.slots = 0;
        }
    }

    /// Back before its exit ended: the same row, thawed, never a new mount
    /// (ADR-0026, "Leaving").
    fn revive(&mut self, me: Id, key: &K, occ: u32) -> Option<Kept<T, K>> {
        if self.core.exits.is_empty() || suppressed(Suppress::Revive) {
            return None;
        }
        let (slot, inst) = self.leaving_by_key.0.remove(&(key.clone(), occ))?;
        if self.left.get(slot).and_then(Option::as_ref).map(|k| k.inst) != Some(inst) {
            return None;
        }
        let slot = self.core.revive(me, inst)?;
        let row = self.left.get_mut(slot).and_then(Option::take);
        self.forget_left();
        row
    }

    /// The commit's mapping (the store's one pass over the keys per commit).
    fn diff(old: &[Kept<T, K>], keys: &[K], occ: &[u32]) -> Diff {
        let n = keys.len();
        let same = |o: Option<&Kept<T, K>>, j: usize| {
            o.is_some_and(|o| keys.get(j) == Some(&o.key) && occ.get(j) == Some(&o.occ))
        };
        // The common prefix and suffix are kept in place.
        let mut start = 0_usize;
        while start < n && same(old.get(start), start) {
            start = start.saturating_add(1);
        }
        let (mut old_end, mut new_end) = (old.len(), n);
        while old_end > start && new_end > start && same(old.get(old_end.saturating_sub(1)), new_end.saturating_sub(1))
        {
            old_end = old_end.saturating_sub(1);
            new_end = new_end.saturating_sub(1);
        }
        // The middle: each new place's old row, by identity.
        let mid = new_end.saturating_sub(start);
        let mut from = vec![NONE; mid];
        let mut gone = Vec::new();
        let mut wanted: Map<(&K, u32), usize> = Map::with_capacity_and_hasher(mid, crate::hash::Fixed::default());
        for j in start..new_end {
            if let (Some(k), Some(&o)) = (keys.get(j), occ.get(j)) {
                wanted.insert((k, o), j.saturating_sub(start));
            }
        }
        for (i, row) in old.iter().enumerate().take(old_end).skip(start) {
            match wanted.get(&(&row.key, row.occ)).and_then(|&j| from.get_mut(j)) {
                Some(at) => *at = i,
                None => gone.push(i),
            }
        }
        Diff {
            start,
            old_end,
            new_end,
            from,
            gone,
        }
    }

    /// A kept or revived row gets its new item and index, each written only
    /// when it changed.
    fn write(row: &Kept<T, K>, item: T, index: usize) {
        if !row.item.with_untracked(|was| *was == item) {
            row.item.set(item);
        }
        if row.place.with_untracked(|p| p.index != index) {
            row.place.update(|p| p.index = index);
        }
    }

    /// The referee's record of what node `me` shows as a live commit
    /// begins (exits play, else none starts and those left end now).
    #[cfg(debug_assertions)]
    fn record_shown(&mut self, me: Id) {
        if !EXITS_PLAY.get() {
            self.core.shown = None;
            return;
        }
        let mut by_ident = Map::with_capacity_and_hasher(
            self.rows.len().saturating_add(self.core.exits.len()),
            crate::hash::Fixed::default(),
        );
        for r in &self.rows {
            by_ident.insert(r.ident, (r.inst, false));
        }
        self.core.shown = Some(Rc::new(self.core.shown_now(me, by_ident)));
    }
}

impl Core {
    /// The key the next row under node `me` is placed by. A structural
    /// placement can be reproduced in another window or thread; the
    /// generational instance and scope remain the identities for callbacks.
    fn next_ident(&mut self, me: Id) -> Option<ElementKey> {
        let namespace = with_tree(|tree| tree.get(me).map(|node| node.namespace))?;
        let serial = self.next_row;
        let ident = path_step(namespace, serial);
        self.next_row = serial.checked_add(1).unwrap_or_else(|| crate::engine::exhausted_ids());
        Some(ident)
    }

    fn order(&self) -> Vec<Id> {
        self.merged.clone()
    }

    /// `merged` holds the present rows: each leaving one put back at its
    /// place among them.
    fn merge_exits(&mut self) {
        if self.exits.is_empty() {
            return;
        }
        let present = self.merged.clone();
        self.exits.order_into(&present, &mut self.merged);
        self.misplace();
    }

    /// A test's fault: the first leaving row one place off.
    fn misplace(&mut self) {
        if suppressed(Suppress::Misplace)
            && let Some(at) = self.merged.iter().position(|id| self.exits.iter().any(|e| e.id == *id))
        {
            let other = if at.saturating_add(1) < self.merged.len() {
                at.saturating_add(1)
            } else {
                at.saturating_sub(1)
            };
            self.merged.swap(at, other);
        }
    }

    /// Where each row of `gone` stands as it leaves, and where the exits
    /// before a row torn down now go: what follows it in the order given
    /// among what stays (`torn` goes at once). Only asked when an exit is
    /// in play: a list with none pays nothing.
    fn next_of(&self, torn: &Set<Id>, gone: &Set<Id>) -> Map<Id, Option<Id>> {
        self.merged
            .iter()
            .copied()
            .zip(successors(&self.merged, |id| !torn.contains(&id)))
            .filter(|(id, _)| gone.contains(id))
            .collect()
    }

    /// Freeze a nominated row at its old place until layout reports its
    /// exits; the slot its record goes to.
    fn start_exit(&mut self, me: Id, inst: Id, ident: ElementKey, before: Option<Id>, now: u64) -> usize {
        if let Some(own) = with_tree(|t| t.get(inst).map(|i| i.scope)) {
            own.freeze();
        }
        let slot = self.free.pop().unwrap_or_else(|| {
            let slot = self.slots;
            self.slots = slot.saturating_add(1);
            slot
        });
        self.exits.leave(
            inst,
            Leave {
                ident,
                slot,
                until: None,
            },
            before,
            now,
        );
        due_by(me, None);
        FROZE.set(true);
        bump_presence(|s| s.leaves = s.leaves.saturating_add(1));
        slot
    }

    /// Exit `inst` taken out: its identity is back. Its record's slot.
    fn revive(&mut self, me: Id, inst: Id) -> Option<usize> {
        let back = self.exits.revive(inst)?;
        self.free.push(back.row.slot);
        if self.exits.is_empty() {
            DUE.with_borrow_mut(|due| due.retain(|(_, node)| *node != me));
        }
        Some(back.row.slot)
    }

    /// The rows whose exits ended by now (all of them once exits stop
    /// playing: instant or reduced motion), the last placed first, and the
    /// places of the order given; `None` when none ended.
    fn ended(&mut self, me: Id) -> Option<Ended> {
        if self.exits.is_empty() {
            return None;
        }
        let now = crate::clock::frame_nanos();
        let play = EXITS_PLAY.get();
        let mut ended = self
            .exits
            .end_where(|e| !play || e.row.until.is_some_and(|end| end <= now));
        if ended.is_empty() {
            // Due for an end that went with a revival: the next one's.
            due_by(me, self.exits.iter().filter_map(|e| e.row.until).min());
            return None;
        }
        let at: Map<Id, usize> = self.merged.iter().enumerate().map(|(n, &id)| (id, n)).collect();
        ended.sort_by_key(|e| std::cmp::Reverse(at.get(&e.id).copied().unwrap_or(usize::MAX)));
        Some((ended, at))
    }

    /// Tear down the `n`-th row whose exit ended; its record slot is free.
    fn end_one(
        &mut self,
        me: Id,
        all: &mut crate::engine::Gather,
        n: usize,
        e: &Exit<Id, Leave>,
        at: &mut Map<Id, usize>,
    ) {
        at.remove(&e.id);
        self.free.push(e.row.slot);
        if n == 0 && suppressed(Suppress::DropExit) {
            return;
        }
        all.run(|| finish_row(me, e.id, e.row.ident));
        tally(Tally::Unmount);
        bump_presence(|s| s.exits_ended = s.exits_ended.saturating_add(1));
    }

    /// After the ended rows went: the next end of those still leaving, and
    /// the order from now on (what was given less what ended, the leaving
    /// at their places).
    fn after_ended(&mut self, me: Id, at: &Map<Id, usize>) {
        if !self.exits.is_empty() {
            due_by(me, self.exits.iter().filter_map(|e| e.row.until).min());
        }
        if self.exits.is_empty() {
            self.merged.retain(|id| at.contains_key(id));
        } else {
            let exits = &mut self.exits;
            let present: Vec<Id> = self
                .merged
                .iter()
                .copied()
                .filter(|id| at.contains_key(id) && exits.get_mut(*id).is_none())
                .collect();
            exits.order_into(&present, &mut self.merged);
            self.misplace();
        }
    }

    fn report_exits(&mut self, reports: &[(Id, Option<u64>)]) -> Option<u64> {
        let mut earliest = None;
        for &(id, duration) in reports {
            #[cfg(test)]
            count_hidden_lookup();
            if let Some(exit) = self.exits.get_mut(id) {
                let end = exit.since.saturating_add(duration.unwrap_or(0));
                exit.row.until = Some(end);
                earliest = Some(earliest.map_or(end, |e: u64| e.min(end)));
            }
        }
        earliest
    }
}

/// What a control node showed as a live commit began (K4d r1, E), read
/// from the range it gave its parent, not from its order's making: the
/// referee places each leaving row by it ([`Core::placement`]).
#[cfg(debug_assertions)]
#[derive(Debug, Default)]
struct Shown {
    /// The rows, in the order the range gave them.
    order: Vec<Id>,
    /// Those of them leaving then.
    leaving: Set<Id>,
    /// Those present then whose output declares an exit that takes time.
    exiting: Set<Id>,
}

/// Whether `el` or a node under it declares an exit that takes time
/// (motion's own reading, not the commit's).
#[cfg(debug_assertions)]
fn declares_exit<'a>(el: &'a Element, todo: &mut Vec<&'a Element>) -> bool {
    todo.clear();
    todo.push(el);
    while let Some(el) = todo.pop() {
        if let Element::Deferred(d) = el {
            todo.push(&d.child);
            continue;
        }
        // A descendant already leaving belongs to its own ledger. Its exit
        // cannot start a second lifetime for the parent being removed.
        if el.common().is_some_and(|c| c.exit_root.is_some()) {
            continue;
        }
        if el
            .common()
            .and_then(|c| c.style.motion.as_deref())
            .and_then(|m| m.exit_end(0))
            .is_some_and(|end| end > 0)
        {
            return true;
        }
        todo.extend(el.kids().unwrap_or_default());
    }
    false
}

#[cfg(debug_assertions)]
impl Core {
    /// What node `me` shows now: its range's rows, in order. `by_ident`
    /// holds the present rows by the key they are placed by.
    fn shown_now(&self, me: Id, mut by_ident: Map<ElementKey, (Id, bool)>) -> Shown {
        by_ident.extend(self.exits.iter().map(|e| (e.row.ident, (e.id, true))));
        let range = with_tree(|t| t.get(me).and_then(|i| i.range.clone()));
        let mut shown = Shown {
            order: Vec::with_capacity(by_ident.len()),
            ..Shown::default()
        };
        // One walk buffer for every row: a commit's record allocates a
        // fixed few, not one per row.
        let mut todo = Vec::new();
        for el in range.iter().flat_map(|r| r.iter()) {
            let mut el = el;
            while let Element::Deferred(d) = el {
                el = &d.child;
            }
            let Some(&(id, leaving)) = el.common().and_then(|c| c.component_key).and_then(|k| by_ident.get(&k)) else {
                continue;
            };
            shown.order.push(id);
            if leaving {
                shown.leaving.insert(id);
            } else if declares_exit(el, &mut todo) {
                shown.exiting.insert(id);
            }
        }
        shown
    }

    /// The referee's check of the leaving rows' places (K4d r1, E),
    /// computed from what the node showed as its last commit began
    /// (`before`) and what layout got now (`tree`), never from the order's
    /// making: a leaving row stands just before the first row that
    /// followed it then and is still shown, a revived row skipped (a
    /// revival takes its place to whoever stood before it). And a row
    /// shown then, present, declaring an exit, while exits play, is not
    /// torn down at once.
    fn placement(
        &self,
        (name, site): (&str, &Location<'_>),
        records: &[Record],
        before: &Shown,
        tree: &Physical,
        key: &dyn Fn(KeyOf) -> String,
    ) -> Vec<String> {
        let mut wrong = Vec::new();
        let present: Set<Id> = records.iter().map(|r| r.inst).collect();
        let leaving: Map<Id, usize> = self.exits.iter().map(|e| (e.id, e.row.slot)).collect();
        // Now: every row whose node layout got, in the tree's order.
        let mut now: Vec<(usize, Id)> = records
            .iter()
            .map(|r| (r.ident, r.inst))
            .chain(self.exits.iter().map(|e| (e.row.ident, e.id)))
            .filter_map(|(k, id)| tree.at(k).map(|(at, _)| (at, id)))
            .collect();
        now.sort_unstable_by_key(|(at, _)| *at);
        let shown_now: Set<Id> = now.iter().map(|(_, id)| *id).collect();
        // Then: for each place, the first row after it still shown, a
        // revived one (leaving then, present now) passed over.
        let counts = |id: &Id| shown_now.contains(id) && !(before.leaving.contains(id) && present.contains(id));
        let mut follows: Map<Id, Option<Id>> =
            Map::with_capacity_and_hasher(before.order.len(), crate::hash::Fixed::default());
        let mut next: Option<Id> = None;
        for id in before.order.iter().rev() {
            follows.insert(*id, next);
            if counts(id) {
                next = Some(*id);
            }
        }
        for (n, (_, id)) in now.iter().enumerate() {
            let Some(&slot) = leaving.get(id) else { continue };
            // Not shown then (no record yet): nothing to place it by.
            let Some(&expected) = follows.get(id) else { continue };
            let actual = now.get(n.saturating_add(1)).map(|(_, id)| *id);
            if actual != expected {
                wrong.push(format!(
                    "{name} at {site}: the leaving row of key {} stands before {actual:?}, where it left it stood before {expected:?}",
                    key(KeyOf::Exit(slot))
                ));
            }
        }
        // An exit to play, playing exits: never torn down at once.
        if EXITS_PLAY.get() {
            for id in &before.exiting {
                if !present.contains(id) && !leaving.contains_key(id) {
                    wrong.push(format!(
                        "{name} at {site}: a row that left with an exit to play was torn down at once"
                    ));
                }
            }
        }
        wrong
    }
}

#[cfg(debug_assertions)]
impl Core {
    /// The referee's checks for node `me` (see [`referee`]): each record
    /// against the instance it names, each leaving row, the rows mounted
    /// under the node, and the source as the store listed it (`listed`,
    /// by its own mapping) against the records and `tree`. `key` gives a
    /// key's text for a finding.
    fn referee(
        &self,
        (name, site): (&str, &Location<'_>),
        me: Id,
        tree: &Physical,
        records: &[Record],
        listed: &[Listed],
        key: &dyn Fn(KeyOf) -> String,
    ) -> Vec<String> {
        let mut wrong = Vec::new();
        // The live row instances: what the instance tree holds under the
        // node, whatever its records say.
        let live: Set<Id> =
            with_tree(|t| t.get(me).map(|i| i.children.values().copied().collect())).unwrap_or_default();
        // Each record checked against the instance it names.
        for (at, r) in records.iter().enumerate() {
            let named = with_tree(|t| t.get(r.inst).map(|i| (i.key, i.scope.is_alive())));
            match named {
                None | Some((_, false)) => wrong.push(format!(
                    "{name} at {site}: the record of key {} names an instance that is gone",
                    key(KeyOf::Record(at))
                )),
                Some((ident, true)) if ident != Some(r.ident) => wrong.push(format!(
                    "{name} at {site}: the record of key {} names the instance of another row",
                    key(KeyOf::Record(at))
                )),
                Some(_) => {}
            }
            if r.other_key {
                wrong.push(format!(
                    "{name} at {site}: the row of key {} says another key",
                    key(KeyOf::Record(at))
                ));
            }
            if !live.contains(&r.inst) {
                wrong.push(format!(
                    "{name} at {site}: the record of key {} names no row of the node",
                    key(KeyOf::Record(at))
                ));
            }
        }
        // Each leaving row: a live instance under the node, frozen, never
        // also present, its node in the tree where it was placed.
        let present_ids: Set<Id> = records.iter().map(|r| r.inst).collect();
        for e in self.exits.iter() {
            // A key's text only for a finding.
            let k = Lazy(|| key(KeyOf::Exit(e.row.slot)));
            let named = with_tree(|t| t.get(e.id).map(|i| (i.key, i.scope.is_alive(), i.scope.is_frozen())));
            match named {
                None | Some((_, false, _)) => wrong.push(format!(
                    "{name} at {site}: the leaving row of key {k} names an instance that is gone"
                )),
                Some((ident, true, frozen)) => {
                    if ident != Some(e.row.ident) {
                        wrong.push(format!(
                            "{name} at {site}: the leaving row of key {k} names the instance of another row"
                        ));
                    }
                    if !frozen {
                        wrong.push(format!("{name} at {site}: the leaving row of key {k} is not frozen"));
                    }
                }
            }
            if !live.contains(&e.id) {
                wrong.push(format!(
                    "{name} at {site}: the leaving row of key {k} is not a row of the node"
                ));
            }
            if present_ids.contains(&e.id) {
                wrong.push(format!(
                    "{name} at {site}: the row of key {k} is both present and leaving"
                ));
            }
            if places_node(e.id) && tree.at(e.row.ident).is_none() {
                wrong.push(format!(
                    "{name} at {site}: the leaving row of key {k} is not in the tree while its exit plays"
                ));
            }
        }
        if let Some(before) = &self.shown {
            wrong.extend(self.placement((name, site), records, before, tree, key));
        }
        let leaving_ids: Set<Id> = self.exits.iter().map(|e| e.id).collect();
        for id in &live {
            if !present_ids.contains(id) && !leaving_ids.contains(id) {
                wrong.push(format!(
                    "{name} at {site}: a row is mounted under the node and not in the node's rows (present or leaving)"
                ));
            }
        }
        // The source, row by row, against the records and the tree.
        let mut last: Option<(usize, usize)> = None;
        let mut visited: Set<Id> = Set::with_capacity_and_hasher(records.len(), crate::hash::Fixed::default());
        for (index, l) in listed.iter().enumerate() {
            let k = Lazy(|| key(KeyOf::Source(l.at)));
            let occ = l.occ;
            if l.leaving {
                wrong.push(format!(
                    "{name} at {site}: key {k} (#{occ}) is in the source and still leaving: it came back and was not revived"
                ));
            }
            let Some(row) = l.row.and_then(|r| records.get(r)) else {
                wrong.push(format!(
                    "{name} at {site}: key {k} (#{occ}) is in the source and not mounted"
                ));
                continue;
            };
            visited.insert(row.inst);
            if tree.twice.contains(&row.ident) {
                wrong.push(format!(
                    "{name} at {site}: the row of key {k} is placed twice in the tree"
                ));
            }
            if l.stale {
                wrong.push(format!(
                    "{name} at {site}: the row of key {k} holds an item the source no longer has"
                ));
            }
            if row.index != index {
                wrong.push(format!(
                    "{name} at {site}: the row of key {k} says index {}, the source {index}",
                    row.index
                ));
            }
            if places_node(row.inst) && tree.at(row.ident).is_none() {
                wrong.push(format!(
                    "{name} at {site}: the row of key {k} is mounted and its node is not in the tree"
                ));
            }
            // Its first node in the tree: after the row before's, under the
            // same parent.
            let Some((pos, parent)) = anchor(row.inst, tree) else {
                continue;
            };
            if let Some((before, under)) = last {
                if pos <= before {
                    wrong.push(format!(
                        "{name} at {site}: the row of key {k} is out of the source's order in the tree"
                    ));
                }
                if parent != under {
                    wrong.push(format!(
                        "{name} at {site}: the row of key {k} is under another parent than the rows before it"
                    ));
                }
            }
            last = Some((pos, parent));
        }
        // Nothing left over: every record and every row under the node is
        // one the source has.
        for (at, r) in records.iter().enumerate() {
            if !visited.contains(&r.inst) {
                wrong.push(format!(
                    "{name} at {site}: the row of key {} (#{}) is not in the source",
                    key(KeyOf::Record(at)),
                    r.occ
                ));
            }
        }
        wrong
    }
}

/// Node `me` commits by `until` at the latest: one pending end per node,
/// its earliest (each commit that ends exits asks for the next).
fn due_by(me: Id, until: Option<u64>) {
    DUE.with(|d| {
        let mut d = d.borrow_mut();
        match d.iter_mut().find(|(_, id)| *id == me) {
            Some(at) => at.0 = at.0.into_iter().chain(until).min(),
            None => d.push((until, me)),
        }
    });
}

/// Nominate rows from their descriptions. Layout owns the deadline.
fn row_may_exit(inst: Id) -> bool {
    with_tree(|t| {
        t.get(inst).is_some_and(|i| match &i.range {
            Some(range) => may_exit(range),
            None => i.output.as_ref().is_some_and(|out| may_exit(std::slice::from_ref(out))),
        })
    })
}

/// The instances below row `row` that a nested control node's branch holds
/// (its rows and every instance under them), by owner: where the row's own
/// elements end (D486). An exit is local to its block, as Svelte's
/// (`pause_children` passes `local` through a component, not through a
/// nested block): the row's leaving copy plays and waits for the exits of
/// its own elements only.
fn nested_branches(row: Id) -> Set<crate::reactive::OwnerId> {
    with_tree(|t| {
        let mut nested = Set::default();
        let mut todo = vec![(row, false)];
        while let Some((at, inside)) = todo.pop() {
            let Some(i) = t.get(at) else { continue };
            let below = inside || i.control.is_some();
            for &child in i.children.values() {
                if below && let Some(c) = t.get(child) {
                    nested.insert(c.scope.id().owner_id());
                }
                todo.push((child, below));
            }
        }
        nested
    })
}

/// A revived row: its scope thawed.
fn thaw(inst: Id) {
    if let Some(own) = with_tree(|t| t.get(inst).map(|i| i.scope)) {
        own.thaw();
    }
    bump_presence(|s| s.revives = s.revives.saturating_add(1));
}

impl<T, K> State for Rows<T, K>
where
    T: Clone + Eq + 'static,
    K: Clone + Eq + Hash + Debug + 'static,
{
    #[cfg(debug_assertions)]
    fn clone_box(&self) -> Box<dyn State> {
        Box::new(self.clone())
    }

    fn read(&mut self) {
        let items = (self.desc.items)();
        let keys = items.iter().map(|t| (self.desc.key)(t)).collect();
        self.read = Some(Read { items, keys });
    }

    fn commit(&mut self, me: Id, scope: Scope, changed: &mut bool) -> Vec<Id> {
        store_call();
        #[cfg(debug_assertions)]
        self.record_shown(me);
        // Exits that played out go first: their rows are torn down.
        let prior_len = self.core.merged.len();
        self.end_exits(me);
        *changed = self.core.merged.len() != prior_len;
        let Some(Read { items, keys }) = self.read.take() else {
            return self.core.order();
        };
        tally(Tally::Commit);
        let occ = occurrences(&keys, Some((&self.desc, &mut self.reported)));
        if keys.is_empty() && suppressed(Suppress::KeepStale) {
            return self.core.order();
        }
        // Held identities are tried again.
        self.held.clear();
        let old = std::mem::take(&mut self.rows);
        let diff = Self::diff(&old, &keys, &occ);
        // A nonempty middle changes the range. The diff already found its
        // boundaries, including for a reorder with the same length.
        *changed |= diff.start != diff.old_end || diff.start != diff.new_end;
        let stays = longest_increasing(&diff.from);
        let mut old: Vec<Option<Kept<T, K>>> = old.into_iter().map(Some).collect();
        // What left goes first, before anything new mounts; the records of
        // those that leave are kept for their revival.
        self.tear_down(me, &diff.gone, &mut old);
        let mut rows = Vec::with_capacity(keys.len());
        let mut moved = 0_u64;
        // The first row moved (its place now, its place before): what a
        // suppressed move leaves where it was (tests).
        let mut first_moved: Option<(usize, usize)> = None;
        for (j, item) in items.into_iter().enumerate() {
            let (source, moves) = diff.source(j, &stays);
            if moves {
                moved = moved.saturating_add(1);
                if first_moved.is_none() {
                    first_moved = source.map(|f| (rows.len(), f));
                }
            }
            let index = rows.len();
            if let Some(row) = source.and_then(|i| old.get_mut(i).and_then(Option::take)) {
                Self::write(&row, item, index);
                rows.push(row);
                continue;
            }
            let (Some(key), Some(&o)) = (keys.get(j), occ.get(j)) else {
                continue;
            };
            if let Some(row) = self.revive(me, key, o) {
                Self::write(&row, item, index);
                thaw(row.inst);
                rows.push(row);
                continue;
            }
            if suppressed(Suppress::Insert) {
                continue;
            }
            let previous = self.take_retired(key, o);
            match Self::mount(
                &self.desc,
                &mut self.core,
                me,
                scope,
                (key.clone(), o, previous),
                item,
                index,
            ) {
                Some(row) => rows.push(row),
                None => self.held.push((key.clone(), o)),
            }
        }
        if let Some((now, before)) = first_moved
            && suppressed(Suppress::Move)
            && now < rows.len()
        {
            let row = rows.remove(now);
            rows.insert(before.min(rows.len()), row);
        }
        if suppressed(Suppress::SwapInstances)
            && let [a, b, ..] = rows.as_mut_slice()
        {
            std::mem::swap(&mut a.inst, &mut b.inst);
        }
        tally(Tally::Moves(moved));
        self.rows = rows;
        self.merge();
        self.core.order()
    }

    fn cold(&mut self, me: Id, scope: Scope) -> Vec<Id> {
        let Some(Read { items, keys }) = self.read.take() else {
            return self.core.order();
        };
        let occ = occurrences::<T, K>(&keys, None);
        let live: Map<(&K, u32), usize> = self
            .rows
            .iter()
            .enumerate()
            .map(|(at, r)| ((&r.key, r.occ), at))
            .collect();
        let mut order = Vec::with_capacity(keys.len());
        for ((item, key), &o) in items.into_iter().zip(&keys).zip(&occ) {
            if let Some(row) = live.get(&(key, o)).and_then(|&at| self.rows.get(at)) {
                order.push(row.inst);
            } else if !self.held.iter().any(|(k, h)| k == key && *h == o)
                && let Some(row) = Self::mount(
                    &self.desc,
                    &mut self.core,
                    me,
                    scope,
                    (key.clone(), o, None),
                    item,
                    order.len(),
                )
            {
                order.push(row.inst);
            }
        }
        // The leaving rows, as the live node holds them (a cold frame never
        // freezes, thaws or ends one), at their places among the rows.
        let mut merged = Vec::with_capacity(order.len().saturating_add(self.core.exits.len()));
        self.core.exits.order_into(&order, &mut merged);
        merged
    }

    fn end_exits(&mut self, me: Id) {
        Rows::end_exits(self, me);
    }

    fn order(&self) -> Vec<Id> {
        self.core.order()
    }

    fn leaving(&self) -> Vec<Id> {
        self.core.exits.iter().map(|e| e.id).collect()
    }

    fn report_exits(&mut self, reports: &[(Id, Option<u64>)]) -> Option<u64> {
        self.core.report_exits(reports)
    }

    #[cfg(debug_assertions)]
    fn referee(&self, me: Id, tree: &Physical) -> Vec<String> {
        let (items, keys): (Vec<T>, Vec<K>) = crate::reactive::untracked(|| {
            let items = (self.desc.items)();
            let keys = items.iter().map(|t| (self.desc.key)(t)).collect();
            (items, keys)
        });
        // The referee's own mapping (failure class 11): the records and the
        // leaving rows by identity, made here, never the commit's.
        let by_identity: Map<(&K, u32), usize> = self
            .rows
            .iter()
            .enumerate()
            .map(|(at, r)| ((&r.key, r.occ), at))
            .collect();
        let leaving: Map<(&K, u32), usize> = self
            .left
            .iter()
            .enumerate()
            .filter_map(|(slot, r)| r.as_ref().map(|r| ((&r.key, r.occ), slot)))
            .collect();
        let mut counted: Map<&K, u32> = Map::default();
        let mut listed = Vec::with_capacity(keys.len());
        for (at, (item, key)) in items.iter().zip(&keys).enumerate() {
            let n = counted.entry(key).or_insert(0);
            let occ = *n;
            *n = n.saturating_add(1);
            if self.held.iter().any(|(k, h)| k == key && *h == occ) {
                continue;
            }
            let row = by_identity.get(&(key, occ)).copied();
            listed.push(Listed {
                at,
                occ,
                row,
                leaving: leaving.contains_key(&(key, occ)),
                stale: row
                    .and_then(|r| self.rows.get(r))
                    .is_some_and(|r| r.item.with_untracked(|v| v != item)),
            });
        }
        let records: Vec<Record> = self
            .rows
            .iter()
            .map(|r| {
                let (index, other_key) = r.place.with_untracked(|p| (p.index, p.key != r.key));
                Record {
                    inst: r.inst,
                    ident: r.ident,
                    occ: r.occ,
                    index,
                    other_key,
                }
            })
            .collect();
        let text = |of: KeyOf| -> String {
            let key = match of {
                KeyOf::Record(at) => self.rows.get(at).map(|r| &r.key),
                KeyOf::Exit(slot) => self.left.get(slot).and_then(Option::as_ref).map(|r| &r.key),
                KeyOf::Source(at) => keys.get(at),
            };
            key.map_or_else(|| "(no record)".to_owned(), |k| format!("{k:?}"))
        };
        let node = (self.desc.name, self.desc.site);
        let mut wrong = self.core.referee(node, me, tree, &records, &listed, &text);
        // Each leaving row's record is at the slot its exit names.
        for e in self.core.exits.iter() {
            if self.left.get(e.row.slot).and_then(Option::as_ref).map(|r| r.inst) != Some(e.id) {
                wrong.push(format!(
                    "{} at {}: a leaving row has no record of its key",
                    self.desc.name, self.desc.site
                ));
            }
        }
        wrong
    }
}

/// Each key's occurrence (0 for the first): what tells equal keys apart.
/// With `report`, a key that repeats is reported against the node.
/// A key is reported when it becomes duplicated: once while it stays so,
/// again only after it was resolved and came back (`reported`: the keys
/// duplicated at the last commit).
fn occurrences<T, K: Clone + Eq + Hash + Debug>(keys: &[K], report: Option<(&Desc<T, K>, &mut Vec<K>)>) -> Vec<u32> {
    let mut seen: Map<&K, u32> = Map::with_capacity_and_hasher(keys.len(), crate::hash::Fixed::default());
    let mut repeated = Vec::new();
    let occ = keys
        .iter()
        .map(|k| {
            let n = seen.entry(k).or_insert(0);
            let o = *n;
            *n = n.saturating_add(1);
            if o == 1 {
                repeated.push(k);
            }
            o
        })
        .collect();
    if let Some((desc, reported)) = report {
        if repeated.is_empty() && reported.is_empty() {
            return occ;
        }
        for &key in &repeated {
            if reported.contains(key) {
                continue;
            }
            let count = seen.get(key).copied().unwrap_or(0);
            let found = DuplicateKey {
                node: desc.name,
                site: desc.site,
                key: format!("{key:?}"),
                count,
            };
            report_duplicate(found);
        }
        reported.clear();
        reported.extend(repeated.into_iter().cloned());
    }
    occ
}

/// Tell `found`: through the frame's report and devtools, never on stderr
/// (a list that keeps a duplicate would print per commit). A commit's, or
/// one found outside a commit (a windowed list's debug scan of its whole
/// source); bounded, the oldest go first.
pub(crate) fn report_duplicate(found: DuplicateKey) {
    DUPLICATES.with(|d| {
        let mut d = d.borrow_mut();
        if d.len() >= DUPLICATES_KEPT {
            d.remove(0);
        }
        d.push(found);
    });
}

/// How many duplicate-key reports wait for [`take_duplicate_keys`].
const DUPLICATES_KEPT: usize = 64;

/// For each place of `from` (an old index, or [`NONE`]), whether it is on
/// one longest strictly increasing run of old indices: the rows that stay
/// while the others move around them. O(n log n), patience sorting.
fn longest_increasing(from: &[usize]) -> Vec<bool> {
    let mut stays = vec![false; from.len()];
    // `tails[k]`: the place ending the run of length `k + 1` whose last
    // value is smallest; `prev[p]`: the place before `p` on its run.
    let mut tails: Vec<usize> = Vec::new();
    let mut prev = vec![NONE; from.len()];
    for (p, &v) in from.iter().enumerate() {
        if v == NONE {
            continue;
        }
        let k = tails.partition_point(|&t| from.get(t).is_some_and(|&tv| tv < v));
        if let Some(&before) = k.checked_sub(1).and_then(|b| tails.get(b))
            && let Some(slot) = prev.get_mut(p)
        {
            *slot = before;
        }
        match tails.get_mut(k) {
            Some(t) => *t = p,
            None => tails.push(p),
        }
    }
    let mut at = tails.last().copied();
    while let Some(p) = at {
        if let Some(s) = stays.get_mut(p) {
            *s = true;
        }
        at = prev.get(p).copied().filter(|&q| q != NONE);
    }
    stays
}

/// A row's slot among its control node's children.
fn row_slot(ident: ElementKey) -> InstanceKey {
    struct RowSlot;
    InstanceKey {
        path: ident,
        type_id: TypeId::of::<RowSlot>(),
    }
}

/// Mount a row under control node `control`, `setup` (its view) run once,
/// untracked, in a new scope under `scope`. `None` when it panicked in a
/// turn: the half-made row is torn down, the panic goes to the arbiter.
/// Only the call of `setup` is compiled per row type.
fn mount_row(
    control: Id,
    scope: Scope,
    place: (ElementKey, u64),
    name: &'static str,
    setup: impl FnOnce() -> Element,
) -> Option<Id> {
    let (id, own, op) = row_instance(control, scope, place, name);
    let pop = PopCurrent;
    let made = crate::engine::attempt(|| crate::reactive::body(own, name, setup));
    drop(pop);
    drop(op);
    row_made(control, id, place.0, made)
}

/// A new row instance under `control`, current; its scope, and its setup's
/// op (ADR-0051 §3.3), open until the view has run.
fn row_instance(
    control: Id,
    scope: Scope,
    (ident, logical): (ElementKey, u64),
    name: &'static str,
) -> (Id, Scope, crate::profile::wire::Within) {
    let (site, cause) = super::mount_site(Some(control), name);
    // Its scope's node is stamped with its site, as all its view makes
    // (the op below).
    let own = {
        let _here = crate::profile::wire::enter(site, cause);
        scope.run(Scope::new)
    };
    let id = create(Some((control, ident, logical)), own, name, false, (site, cause));
    with_tree(|t| {
        let modifier = t.get(control).and_then(|p| p.fallthrough.clone());
        if let Some(i) = t.get_mut(id) {
            i.fallthrough = modifier;
            i.key = Some(ident);
        }
        if let Some(p) = t.get_mut(control) {
            p.children.insert(row_slot(ident), id);
        }
    });
    with_tree(|t| t.current.push(id));
    let op = super::begin_setup(name, site, cause);
    (id, own, op)
}

/// What a row's view made: installed, or the half-made row torn down.
fn row_made(control: Id, id: Id, ident: ElementKey, made: Result<Element, crate::engine::Failed>) -> Option<Id> {
    match made {
        Ok(element) => {
            super::install(id, element);
            Some(id)
        }
        Err(failed) => {
            remove_row(control, id, ident);
            contain_binding(failed);
            None
        }
    }
}

/// Mark the scopes retired by this natural removal. Motion can tell them
/// their final stages at disposal. Explicit teardown cancels pending work.
fn finish_row(control: Id, id: Id, ident: ElementKey) {
    let from = super::LEAVING.with(|l| l.borrow().as_ref().map(Vec::len));
    remove_row(control, id, ident);
    if let Some(from) = from {
        super::LEAVING.with(|l| {
            if let Some(scopes) = l.borrow_mut().as_mut().and_then(|v| v.get_mut(from..)) {
                for s in scopes {
                    s.natural_exit = true;
                }
            }
        });
    }
}

/// Take row `id` out of its control node and unmount it.
fn remove_row(control: Id, id: Id, ident: ElementKey) {
    with_tree(|t| {
        if let Some(p) = t.get_mut(control) {
            p.children.remove(&row_slot(ident));
        }
    });
    unmount(id);
}

/// The tree the live root last gave layout, as the referee reads it: each
/// node placed by a key, at its place in document order and under its
/// parent's place. Built from the elements alone.
#[cfg(debug_assertions)]
pub(super) struct Physical {
    placed: Map<ElementKey, (usize, usize)>,
    /// Keys placed on more than one node.
    twice: Vec<ElementKey>,
}

#[cfg(debug_assertions)]
impl Physical {
    pub(super) fn of(root: Option<&Element>) -> Self {
        let mut tree = Self {
            placed: Map::default(),
            twice: Vec::new(),
        };
        let mut next = 0_usize;
        if let Some(root) = root {
            tree.walk(root, usize::MAX, &mut next);
        }
        tree
    }

    /// Where the node placed by `key` is: its place, its parent's place.
    pub(super) fn at(&self, key: ElementKey) -> Option<(usize, usize)> {
        self.placed.get(&key).copied()
    }

    fn walk(&mut self, el: &Element, parent: usize, next: &mut usize) {
        // A layer wraps its content where it stands: the content is placed
        // in the list as the layer is, so it is walked as the layer's own
        // node, under the layer's parent.
        if let Element::Deferred(d) = el {
            self.walk(&d.child, parent, next);
            return;
        }
        let me = *next;
        *next = next.saturating_add(1);
        if let Some(key) = el.common().and_then(|c| c.component_key) {
            match self.placed.entry(key) {
                std::collections::hash_map::Entry::Occupied(_) => self.twice.push(key),
                std::collections::hash_map::Entry::Vacant(v) => {
                    v.insert((me, parent));
                }
            }
        }
        for kid in el.kids().unwrap_or_default() {
            self.walk(kid, me, next);
        }
    }
}

/// Whether instance `id`'s output is one node of its own, placed by its
/// key: a row whose view gave a node (not nothing, not a list, not a
/// component, which places its root by its own key).
#[cfg(debug_assertions)]
fn places_node(id: Id) -> bool {
    with_tree(|t| {
        t.get(id)
            .and_then(|i| i.raw.as_ref())
            .is_some_and(|raw| raw.common().is_some())
    })
}

/// Where instance `id` first shows in `tree`: its own node, else the first
/// of what the instances below it placed.
#[cfg(debug_assertions)]
fn anchor(id: Id, tree: &Physical) -> Option<(usize, usize)> {
    let (key, below): (Option<ElementKey>, Vec<Id>) =
        with_tree(|t| t.get(id).map(|i| (i.key, i.children.values().copied().collect())))?;
    if let Some(at) = key.and_then(|k| tree.at(k)) {
        return Some(at);
    }
    below.into_iter().filter_map(|c| anchor(c, tree)).min()
}

#[cfg(debug_assertions)]
fn declaration_splices(raw: &Element, desc: &Rc<ComponentElement>) -> Option<bool> {
    if let Element::Deferred(layer) = raw {
        if matches!(&layer.child, Element::Instance(c) if Rc::ptr_eq(c, desc)) {
            return Some(false);
        }
        return declaration_splices(&layer.child, desc);
    }
    for child in raw.kids()? {
        if matches!(child, Element::Instance(c) if Rc::ptr_eq(c, desc)) {
            return Some(matches!(raw, Element::Div(_)));
        }
        if let Some(spliced) = declaration_splices(child, desc) {
            return Some(spliced);
        }
    }
    None
}

/// For an instance whose output is a range placed in an implicit box (its
/// parent is no control node, which would splice it): the box must be at
/// the place the instance is assigned (its key), holding the range's rows.
/// Read from the instance tree and the elements, not from the box's making.
#[cfg(debug_assertions)]
fn unplaced(id: Id, tree: &Physical) -> Option<String> {
    let (key, name, ctl) = with_tree(|t| {
        let i = t.get(id)?;
        if i.control.is_some() || i.range.is_none() {
            return None;
        }
        // A component in a box contributes its rows to that box. A layer
        // or inline still needs the physical box whose placement we check here.
        let mut current = i;
        while let Some(parent) = current.parent.and_then(|p| t.get(p)) {
            if parent.control.is_some() {
                return None;
            }
            let raw = parent.raw.as_ref()?;
            let desc = current.met.upgrade()?;
            if matches!(raw, Element::Instance(c) if Rc::ptr_eq(c, &desc)) {
                current = parent;
                continue;
            }
            if declaration_splices(raw, &desc)? {
                return None;
            }
            break;
        }
        let ctl = i
            .children
            .values()
            .copied()
            .find(|c| t.get(*c).is_some_and(|c| c.control.is_some()));
        Some((i.key?, i.name, ctl))
    })?;
    let Some((at, _)) = tree.at(key) else {
        return Some(format!(
            "`{name}`'s output is a range whose box is not at its owner's place"
        ));
    };
    let rows = ctl.and_then(|c| anchor(c, tree));
    match rows {
        Some((_, parent)) if parent != at => Some(format!("`{name}`'s range is not in the box at its owner's place")),
        _ => None,
    }
}

/// Whether a nested range of `len` reaches its parent cut (a test's fault).
pub(super) fn truncated(len: usize) -> bool {
    len > 1 && suppressed(Suppress::Truncate)
}

/// The range of control node `id`: its rows' outputs in order, committing
/// first when its source changed; the last range when nothing below it is
/// due.
pub(super) fn resolve_control(id: Id, published: &mut crate::profile::Cause) -> Rc<[Element]> {
    crate::engine::cancel_point();
    let (dirty, below, cached) = with_tree(|t| {
        t.get(id).map_or((false, false, None), |i| {
            let cached = if i.dirty || i.below { None } else { i.range.clone() };
            (i.dirty, i.below, cached)
        })
    });
    if let Some(range) = cached {
        return range;
    }
    let order = if dirty {
        commit_control(id, published)
    } else if below {
        with_tree(|t| t.get(id).and_then(|i| i.control.as_ref().map(|c| c.order()))).unwrap_or_default()
    } else {
        Vec::new()
    };
    // The rows that leave show frozen and inert, their exits playing.
    let leaving: Set<Id> = with_tree(|t| {
        t.get(id)
            .and_then(|i| i.control.as_ref())
            .map(|c| c.leaving().into_iter().collect())
    })
    .unwrap_or_default();
    let mut out = Vec::with_capacity(order.len());
    for &row in &order {
        apply_marks();
        // A row whose view is a list gives its rows, spliced in turn.
        let from = out.len();
        resolve_into(row, &mut out, published);
        if leaving.contains(&row) {
            let owner = with_tree(|t| t.get(row).map(|i| i.scope.id().owner_id()));
            let nested = nested_branches(row);
            for el in out.get_mut(from..).unwrap_or_default() {
                leaving_copy(el, owner, &nested);
            }
        }
    }
    let range: Rc<[Element]> = Rc::from(out);
    with_tree(|t| {
        // A row marked as its siblings resolved is still due.
        let pending = order.iter().any(|&r| t.get(r).is_some_and(|r| r.dirty || r.below));
        if let Some(i) = t.get_mut(id) {
            i.range = Some(Rc::clone(&range));
            i.below = pending;
        }
    });
    range
}

/// Read control node `id`'s source, tracked by its node alone, and commit
/// (in a cold frame: list) its rows. Its rows in order.
fn commit_control(id: Id, published: &mut crate::profile::Cause) -> Vec<Id> {
    // A cold frame reuses what the live node holds over its source's panic.
    let held = opaque(id, Fault::Render);
    let taken = with_tree(|t| {
        let i = t.get_mut(id)?;
        i.dirty = false;
        let node = i.node?;
        let state = i.control.take()?;
        Some((node, i.scope, i.name, state))
    });
    let Some((node, scope, name, mut state)) = taken else {
        return Vec::new();
    };
    // Inside a leaving row (frozen; the gate, ADR-0036): no read, no
    // commit, live or cold; it gives what it last committed until it is
    // thawed or torn down. Its source tracker, if marked, is held, so it
    // commits once released.
    if crate::engine::hold(crate::engine::Site::Render, Some(scope.id().owner_id())).is_some() {
        node.hold();
        let order = state.order();
        put_back(id, state);
        return order;
    }
    // Its commit starts: a write this commit makes to the source keeps it
    // pending past its end (K4d r1, A; ADR-0036).
    scope.begin_structure();
    let cold = crate::engine::is_cold();
    // A public Root::resolve can reconcile during input, outside the pipeline's
    // Render phase. Its tracked read consumes the mark without opening a Body
    // span, so take that tracker’s cause before reading the source.
    let direct =
        (!held && crate::reactive::field_phase() != crate::reactive::Phase::Render).then(|| node.field_cause());
    if !held {
        let read = crate::engine::attempt(|| crate::reactive::rendering(name, || node.track(|| state.read())));
        match read {
            Ok(()) => cleared(id, Fault::Render),
            Err(failed) => {
                // The rows stay as the last commit left them, until what the
                // source read before it panicked changes. Exits that ended
                // end all the same: an end is the clock's, not the
                // source's (K4d r1, C).
                if !cold {
                    crate::reactive::batch(|| state.end_exits(id));
                }
                let order = state.order();
                put_back(id, state);
                with_tree(|t| {
                    if let Some(i) = t.get_mut(id) {
                        i.children.reorder(&order);
                    }
                });
                scope.end_structure();
                contain(failed, id, Fault::Render);
                return order;
            }
        }
    }
    // What the commit mounts and writes is for what woke its source (ADR-0051
    // §3.2), at its site: a row a scroll's range mounts is the scroll's.
    let caused = if held {
        crate::profile::Cause::UNKNOWN
    } else if let Some(mark) = direct {
        mark
    } else {
        crate::profile::wire::last_body()
    };
    let mut changed = false;
    let _at = crate::profile::wire::enter(super::site_of(id).0, caused);
    // The rows' signals are written in one batch: what reads them runs
    // once the commit is whole.
    let order = crate::reactive::batch(|| {
        if cold {
            state.cold(id, scope)
        } else {
            state.commit(id, scope, &mut changed)
        }
    });
    if changed {
        published.mark(caused);
    }
    put_back(id, state);
    // Its rows in list order among its children: the teardown order.
    with_tree(|t| {
        if let Some(i) = t.get_mut(id) {
            i.children.reorder(&order);
        }
    });
    // The commit is whole: what waited for this node, and only that, runs
    // (rows it froze or disposed skipped), parent first as commits run.
    scope.end_structure();
    order
}

fn put_back(id: Id, state: Box<dyn State>) {
    with_tree(|t| {
        if let Some(i) = t.get_mut(id) {
            i.control = Some(state);
        }
    });
}

/// The structural referee of the cold check (ADR-0026, "What a cold frame
/// runs"): for every control node under `root` whose commit is not due,
/// the source listed again, untracked, against what the tree shows: the
/// nodes the live root last gave layout (each row's node there, in the
/// source's order, under one parent), the row instances the instance
/// tree holds under the node, and each record's instance, key, item and
/// index. It shares no code with the diff, the LIS, the commit's order or
/// the ranges it cached. What differs, said.
#[cfg(debug_assertions)]
pub(super) fn referee(root: Id) -> Vec<String> {
    let mut wrong = Vec::new();
    #[cfg(test)]
    if REFEREE_OFF.get() {
        return wrong;
    }
    let shown = with_tree(|t| t.get(root).and_then(|i| i.output.clone()));
    let tree = Physical::of(shown.as_ref());
    let mut todo = vec![root];
    while let Some(id) = todo.pop() {
        if let Some(said) = unplaced(id, &tree) {
            wrong.push(said);
        }
        let found = with_tree(|t| {
            let i = t.get(id)?;
            todo.extend(i.children.values().copied());
            // Due (its source changed since its commit) or held over a
            // panic: nothing to compare yet. (Not `dirty`: the cold frame
            // marks every instance so.)
            let due = i.node.is_some_and(crate::reactive::RenderNode::is_marked);
            // Inside a leaving row (frozen): it shows what it last
            // committed, whatever its source says now (ADR-0026, "Leaving").
            if due || i.holds.render || i.scope.is_frozen() {
                return None;
            }
            i.control.as_ref().map(|c| c.clone_box())
        });
        if let Some(state) = found {
            wrong.extend(state.referee(id, &tree));
        }
    }
    wrong
}

/// A key given twice to one [`each`] (or the like): every row is shown,
/// the second as the key's second occurrence.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct DuplicateKey {
    /// The source of the report, such as `each` or a command list.
    pub node: &'static str,
    /// Where the node was made.
    pub site: &'static Location<'static>,
    /// The key, as `Debug` prints it.
    pub key: String,
    /// How many rows have it.
    pub count: u32,
}

crate::engine::parts_whole!(DuplicateKey);

impl fmt::Display for DuplicateKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "`{}` at {} has {} rows with key {}; each is shown, told apart by occurrence",
            self.node, self.site, self.count, self.key
        )
    }
}

/// The duplicate keys commits found since the last call, in every build.
#[must_use]
pub fn take_duplicate_keys() -> Vec<DuplicateKey> {
    DUPLICATES.with(|d| std::mem::take(&mut *d.borrow_mut()))
}

/// What control nodes did since the thread started: structure counts, in
/// place of renders (ADR-0026).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct StructureStats {
    /// Commits run (a source changed).
    pub commits: u64,
    /// Rows (and branches) mounted: views run.
    pub mounts: u64,
    /// Rows unmounted.
    pub unmounts: u64,
    /// Kept rows moved: those off the longest increasing run.
    pub moves: u64,
}

impl StructureStats {
    /// Counts accumulated since a previous sample from the same thread.
    #[must_use]
    pub const fn since(self, before: Self) -> Self {
        Self {
            commits: self.commits.saturating_sub(before.commits),
            mounts: self.mounts.saturating_sub(before.mounts),
            unmounts: self.unmounts.saturating_sub(before.unmounts),
            moves: self.moves.saturating_sub(before.moves),
        }
    }

    /// `dyn` calls into a keyed node's per-`(T, K)` store since the thread
    /// started (GUI-MONO 2b, D265), counted by the callee: the store's live
    /// commit and a row's view behind `desc.view`. One per commit and one
    /// per mounted row, never per kept row (measures).
    #[cfg(feature = "testing")]
    #[must_use]
    pub fn store_calls() -> u64 {
        STORE_CALLS.get()
    }
}

/// What leaving rows did since the thread started (ADR-0026, "Leaving").
/// Apart from [`StructureStats`] until K4f folds both into its devtools
/// events (its literal is built in K4e-held tests).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PresenceStats {
    /// Rows that left with an exit to play.
    pub(crate) leaves: u64,
    /// Leaving rows whose identity came back before their exit ended:
    /// the same row again, no mount.
    pub(crate) revives: u64,
    /// Leaving rows torn down as their exits ended (counted in
    /// [`StructureStats::unmounts`] too).
    pub(crate) exits_ended: u64,
    /// Membership work needed to mark hidden rows' deadlines.
    #[cfg(test)]
    pub(crate) hidden_lookups: u64,
}

/// [`PresenceStats`] so far.
#[cfg_attr(not(test), expect(dead_code, reason = "K4f reads it for devtools; tests now"))]
pub(crate) fn presence_stats() -> PresenceStats {
    PRESENCE.get()
}

/// How many allocations a commit's merge of `n` kept rows makes, none of
/// them leaving, its buffer warm (K4d r1, F; tests).
#[cfg(test)]
pub(crate) fn merge_allocations(n: usize) -> u64 {
    let desc: Desc<usize, usize> = Desc {
        items: Rc::new(Vec::new),
        key: Rc::new(|t| *t),
        view: Rc::new(|_| Element::default()),
        site: Location::caller(),
        name: "merge",
    };
    let rows = (0..n)
        .map(|k| Kept {
            key: k,
            occ: 0,
            ident: u64::try_from(k).unwrap_or_default(),
            logical: u64::try_from(k).unwrap_or_default(),
            inst: Id { slot: k, generation: 0 },
            item: Signal::new(k),
            place: Signal::new(Place { key: k, index: k }),
        })
        .collect();
    let core = Core {
        next_row: u64::try_from(n).unwrap_or_default(),
        ..Core::default()
    };
    let mut state = Rows {
        desc,
        rows,
        retired: None,
        read: None,
        held: Vec::new(),
        reported: Vec::new(),
        left: Vec::new(),
        leaving_by_key: LeavingIndex::default(),
        core,
    };
    state.merge();
    crate::heap::allocations(|| state.merge()).1
}

fn bump_presence(f: impl FnOnce(&mut PresenceStats)) {
    let mut s = PRESENCE.get();
    f(&mut s);
    PRESENCE.set(s);
}

#[cfg(test)]
fn count_hidden_lookup() {
    bump_presence(|s| s.hidden_lookups = s.hidden_lookups.saturating_add(1));
}

/// [`StructureStats`] so far.
#[must_use]
pub fn structure_stats() -> StructureStats {
    STRUCTURE.get()
}

/// What a structure count records.
#[derive(Clone, Copy)]
enum Tally {
    /// A live commit.
    Commit,
    /// A row mounted.
    Mount,
    Unmount,
    Moves(u64),
}

/// Count `what` (not per row type: GUI-MONO 2b).
fn tally(what: Tally) {
    let mut s = STRUCTURE.get();
    match what {
        Tally::Commit => s.commits = s.commits.saturating_add(1),
        Tally::Mount => s.mounts = s.mounts.saturating_add(1),
        Tally::Unmount => s.unmounts = s.unmounts.saturating_add(1),
        Tally::Moves(n) => s.moves = s.moves.saturating_add(n),
    }
    STRUCTURE.set(s);
}

/// A `dyn` call into a keyed node's typed store has begun: counted by the
/// callee, the store's [`State::commit`] and a row view behind `desc.view`
/// (testing builds; [`StructureStats::store_calls`]).
#[inline]
fn store_call() {
    #[cfg(feature = "testing")]
    STORE_CALLS.set(STORE_CALLS.get().saturating_add(1));
}

#[cfg(feature = "testing")]
crate::engine::engine_local! {
    /// [`StructureStats::store_calls`].
    [Fork] static STORE_CALLS: Cell<u64> = const { Cell::new(0) };
}

crate::engine::engine_local! {
    [Fork] static STRUCTURE: Cell<StructureStats> = const {
        Cell::new(StructureStats { commits: 0, mounts: 0, unmounts: 0, moves: 0 })
    };
    [Fork] static PRESENCE: Cell<PresenceStats> = const {
        Cell::new(PresenceStats { leaves: 0, revives: 0, exits_ended: 0, #[cfg(test)] hidden_lookups: 0 })
    };
    /// Duplicate keys found since the last [`take_duplicate_keys`].
    [Fresh] static DUPLICATES: RefCell<Vec<DuplicateKey>> = const { RefCell::new(Vec::new()) };
    /// Whether exits take time ([`crate::motion::Motion::exits_play`]),
    /// as the pipeline published it before the frame's resolve. Not
    /// instant, not reduced: a removed row with an exit leaves only then.
    [Fork] static EXITS_PLAY: Cell<bool> = const { Cell::new(true) };
    /// When a control node's leaving rows end (until, node), live: the
    /// pipeline marks each node whose end came ([`end_exits_due`]). A
    /// fork's commits are its own, and so are their ends.
    [Fresh] static DUE: RefCell<Vec<(Option<u64>, Id)>> = const { RefCell::new(Vec::new()) };
    /// A row started leaving since the last [`exits_froze`]: what its
    /// nodes captured (a drag, a touch) is released.
    [Fresh] static FROZE: Cell<bool> = const { Cell::new(false) };
    /// Per-owner exit durations from the completed live layout (D058, D144).
    [Fresh] static REPORTED: RefCell<crate::hash::Map<crate::reactive::OwnerId, Option<u64>>> = RefCell::default();
}

/// Layout reports the longest placed exit. Cold uses its copy of the ledger.
pub(crate) fn leaving_until(owner: crate::reactive::OwnerId, duration: Option<u64>) {
    if !crate::engine::forking() && !crate::reactive::is_cold() {
        REPORTED.with_borrow_mut(|r| r.insert(owner, duration));
    }
}

/// Arm deadlines. All rows with elapsed deadlines share one additional pass.
pub(crate) fn end_hidden_exits() -> bool {
    let reports = REPORTED.with_borrow_mut(std::mem::take);
    if reports.is_empty() {
        return false;
    }
    let now = crate::clock::frame_nanos();
    DUE.with_borrow_mut(|due| {
        with_tree(|t| {
            let mut again = false;
            for (until, node) in due {
                let Some(control) = t.get(*node).and_then(|i| i.control.as_ref()) else {
                    continue;
                };
                let resolved: Vec<_> = control
                    .leaving()
                    .into_iter()
                    .filter_map(|id| {
                        let owner = t.get(id)?.scope.id().owner_id();
                        #[cfg(test)]
                        count_hidden_lookup();
                        Some((id, *reports.get(&owner)?))
                    })
                    .collect();
                if let Some(next) = t
                    .get_mut(*node)
                    .and_then(|i| i.control.as_mut())
                    .and_then(|c| c.report_exits(&resolved))
                {
                    *until = Some(until.map_or(next, |end| end.min(next)));
                    again |= next <= now;
                }
            }
            again
        })
    })
}

/// Publish whether exits take time this frame (the pipeline, before its
/// resolve): with none, a removed row is torn down at once and every
/// leaving one ends at its node's next commit.
pub(crate) fn publish_exits_play(play: bool) {
    if EXITS_PLAY.replace(play) && !play {
        // Every leaving row ends now: each node holding one commits.
        DUE.with(|d| {
            for (until, _) in d.borrow_mut().iter_mut() {
                *until = Some(0);
            }
        });
    }
}

/// Mark each control node whose leaving rows' exits ended by `now` for its
/// next commit, which tears them down (in the frame they end).
/// An end whose node is gone (unmounted with its rows, its window closed)
/// is dropped as it is met: nothing waits on it.
pub(crate) fn end_exits_due(now: u64) {
    let due: Vec<Id> = DUE.with(|d| {
        let mut d = d.borrow_mut();
        if d.is_empty() {
            return Vec::new();
        }
        let mut due = Vec::new();
        with_tree(|t| {
            d.retain(|&(until, id)| {
                if t.get(id).is_none() {
                    false
                } else if until.is_some_and(|end| end <= now) {
                    due.push(id);
                    false
                } else {
                    true
                }
            });
        });
        due
    });
    if due.is_empty() {
        return;
    }
    with_tree(|t| {
        for id in due {
            t.mark(id);
        }
    });
}

/// Whether a row started leaving since the last call.
pub(crate) fn exits_froze() -> bool {
    FROZE.replace(false)
}

/// A fault a test injects into the live commit, to prove the cold check
/// sees it (ADR-0026, K4a).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Suppress {
    /// The first row a commit would mount is not.
    Insert,
    /// The first row a commit would move stays where it was.
    Move,
    /// The first row a commit removes is dropped from its records and
    /// left mounted.
    DropRecord,
    /// The first two kept rows' records name each other's instance.
    SwapInstances,
    /// A nested range reaches its parent cut to its first element.
    Truncate,
    /// An implicit box is made without its owner's place.
    Unplaced,
    /// A commit to an empty source keeps every row as it was.
    KeepStale,
    /// A leaving row's identity back in the source mounts anew, its exit
    /// left playing (K4d).
    Revive,
    /// The first leaving row whose exit ends leaves the node's records and
    /// stays mounted (K4d).
    DropExit,
    /// Every removed row is torn down at once, whatever its exit: the
    /// tree before K4d, for the failure-class tests' red runs.
    NoLeave,
    /// The first leaving row in the node's order is given one place off,
    /// swapped with its neighbour (K4d r1, E).
    Misplace,
}

/// How many exit ends wait for the pipeline (tests: drained, never grown).
#[cfg(test)]
pub(crate) fn due_len() -> usize {
    DUE.with(|d| d.borrow().len())
}

#[cfg(test)]
crate::engine::engine_local! {
    [Fresh] static SUPPRESS: Cell<Option<Suppress>> = const { Cell::new(None) };
    /// The referee off, to show the cold rows alone differ (tests). Fork:
    /// the check reads what live set.
    [Fork] static REFEREE_OFF: Cell<bool> = const { Cell::new(false) };
}

/// Inject `fault` into the next live commits until `None` (tests).
#[cfg(test)]
pub(crate) fn suppress(fault: Option<Suppress>) {
    SUPPRESS.set(fault);
}

/// Turn the referee off or on again (tests).
#[cfg(test)]
pub(crate) fn referee_off(off: bool) {
    REFEREE_OFF.set(off);
}

/// Whether the live commit is to skip `fault`'s step (tests; never cold).
pub(super) fn suppressed(fault: Suppress) -> bool {
    #[cfg(test)]
    {
        !crate::engine::is_cold() && SUPPRESS.get() == Some(fault)
    }
    #[cfg(not(test))]
    {
        let _ = fault;
        false
    }
}

#[cfg(test)]
mod tests;
