//! Retained component instances and keyed structure controls (ADR-0026).
//! Each body builds its output once in its own scope. A source change
//! marks its control and the path to it from the root.
//!
//! [`provide`] and [`use_context`] follow the instance tree, each instance
//! sharing its parent's table until it provides something of its own
//! (copy-on-write), as Vue's `provides` does.

use crate::hash::Map;
use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::fmt;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use crate::element::{Element, ElementKey, IntoElement};
use crate::reactive::{RenderNode, Scope, Signal, SignalRef};

mod children;
mod control;
mod lost;
pub mod once;
mod presence;
mod present;

use children::Children;

#[cfg(debug_assertions)]
pub(crate) use control::report_duplicate;

/// Reports an ambiguous key through the current engine's frame report and
/// devtools. Call on the UI thread once for a new ambiguity.
pub fn report_ambiguous_key(node: &'static str, site: &'static std::panic::Location<'static>, key: String, count: u32) {
    control::report_duplicate(DuplicateKey { node, site, key, count });
}
pub use control::{
    Choice, DuplicateKey, Dynamic, Each, Row, Show, StructureStats, dynamic_view, each, keyed, redraw, show,
    structure_stats, take_duplicate_keys,
};
pub(crate) use control::{end_exits_due, end_hidden_exits, exits_froze, leaving_until, publish_exits_play};
pub use lost::LostState;
pub(crate) use lost::{Losses, take_replaced};
pub(crate) use presence::leave_style;
pub use present::present;

/// An immutable event callback invoked untracked under its maker's scope.
/// It compares by identity: a clone is equal, a new one is not (D220).
pub struct Callback<A: 'static, R: 'static = ()> {
    f: Rc<dyn Fn(A) -> R>,
    owner: Option<crate::reactive::OwnerId>,
}

impl<A: 'static, R: 'static> Callback<A, R> {
    /// Wrap a callback so its clones invoke the same function.
    pub fn new(f: impl Fn(A) -> R + 'static) -> Self {
        crate::engine::stored_kind(crate::engine::Site::Callback);
        Self {
            f: Rc::new(f),
            owner: handler_owner(),
        }
    }

    /// Call it, untracked, in the instance that made it; through the one
    /// gate a caller's closure is reached by ([`crate::engine::call_out`]).
    /// `None` when it did not run (ADR-0026): its owner was disposed (a
    /// call into a disposed owner has a defined result, not a run with no
    /// owner), a fork is open (what it writes is the outside world's, which
    /// no rollback puts back, ADR-0028 rule 5), or it panicked inside a
    /// dispatch, which keeps the panic. A caller that asks for a veto
    /// treats `None` as no veto. One whose answer a fork would need is a
    /// bug there, loud in a debug build. An owner that leaves (frozen,
    /// ADR-0026 "Leaving") answers `None` too: nothing of it runs while its
    /// exit plays.
    pub fn call(&self, arg: A) -> Option<R> {
        // A callback answers now or never: one the gate holds (its owner
        // gone or leaving, ADR-0036) answers `None`.
        let called = crate::engine::call_out_of(crate::engine::Site::Callback, self.owner, || match self.owner {
            Some(owner) => crate::reactive::run_owned(Some(owner), || (self.f)(arg)),
            None => crate::reactive::untracked(|| (self.f)(arg)),
        });
        debug_assert!(
            called.is_some()
                || !crate::engine::forking()
                || std::any::TypeId::of::<R>() == std::any::TypeId::of::<()>(),
            "a fork needs the answer of a caller's callback, which it never calls"
        );
        called
    }
}

impl<A: 'static, R: 'static> Clone for Callback<A, R> {
    fn clone(&self) -> Self {
        Self {
            f: Rc::clone(&self.f),
            owner: self.owner,
        }
    }
}

/// Equal when both are the same handler: a clone of one callback (D220).
/// A closure has no equality but its identity, so two callbacks made apart
/// differ even when their code is the same, as React's `Object.is` on
/// props, Solid's `===` and Vue's `hasChanged` compare. A `Signal` or a
/// `Computed` holding a callback therefore hears a new handler, and keeps
/// one cloned from the last. The owner is not compared: it is fixed when
/// the handler is made, and a clone copies it.
impl<A: 'static, R: 'static> PartialEq for Callback<A, R> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.f, &other.f)
    }
}

impl<A: 'static, R: 'static> fmt::Debug for Callback<A, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Callback")
    }
}

impl<A: 'static, R: 'static, F: Fn(A) -> R + 'static> From<F> for Callback<A, R> {
    fn from(f: F) -> Self {
        Self::new(f)
    }
}

/// A function a component calls while it renders, to compute what it
/// shows: a predicate (a calendar's `is_date_disabled`), a formatter, a
/// derivation. Called inline, tracked as the render that calls it: the
/// signals it reads render that again when they change. Props holding one
/// compare by pointer: a parent passing a new closure renders the child
/// again (one made once, in setup, does not).
pub struct Derive<A: 'static, R: 'static = ()>(Rc<dyn Fn(A) -> R>);

impl<A: 'static, R: 'static> Derive<A, R> {
    /// Its kind is registered ([`crate::engine::Site::Derive`]): a render
    /// calls it inline, and its panic is that render's, contained at the
    /// instance (ADR-0015).
    pub fn new(f: impl Fn(A) -> R + 'static) -> Self {
        crate::engine::stored_kind(crate::engine::Site::Derive);
        Self(Rc::new(f))
    }

    /// Call it here, tracked as the caller.
    pub fn call(&self, arg: A) -> R {
        (self.0)(arg)
    }
}

impl<A: 'static, R: 'static> Clone for Derive<A, R> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<A: 'static, R: 'static> PartialEq for Derive<A, R> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl<A: 'static, R: 'static> fmt::Debug for Derive<A, R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Derive")
    }
}

impl<A: 'static, R: 'static, F: Fn(A) -> R + 'static> From<F> for Derive<A, R> {
    fn from(f: F) -> Self {
        Self::new(f)
    }
}

/// An immutable shared value whose equality compares its `Rc` pointers.
pub struct Shared<T: ?Sized>(Rc<T>);

impl<T: ?Sized> Shared<T> {
    /// Share an existing allocation using its pointer identity.
    #[must_use]
    pub fn from_rc(value: Rc<T>) -> Self {
        Self(value)
    }

    /// Borrow the shared allocation.
    #[must_use]
    pub fn as_rc(&self) -> &Rc<T> {
        &self.0
    }
}

impl<T: ?Sized> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Self(Rc::clone(&self.0))
    }
}

impl<T: ?Sized> PartialEq for Shared<T> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl<T: ?Sized> std::ops::Deref for Shared<T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T> Shared<T> {
    /// Share this value with pointer identity across clones.
    pub fn new(value: T) -> Self {
        Self(Rc::new(value))
    }
}

impl<T: ?Sized + fmt::Debug> fmt::Debug for Shared<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// A value two components share both ways (Vue's `v-model`): bound to a
/// parent's signal, writes go up; unbound, the child keeps it. `on_change`
/// hears every write either way.
pub struct Model<T: 'static> {
    signal: Signal<T>,
    on_change: Option<Callback<T>>,
}

impl<T: 'static> Clone for Model<T> {
    fn clone(&self) -> Self {
        Self {
            signal: self.signal,
            on_change: self.on_change.clone(),
        }
    }
}

impl<T: 'static> PartialEq for Model<T> {
    fn eq(&self, other: &Self) -> bool {
        self.signal == other.signal
    }
}

impl<T: 'static> fmt::Debug for Model<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Model").finish_non_exhaustive()
    }
}

impl<T: Clone + PartialEq + 'static> Model<T> {
    /// Bound to `signal`: what the child writes, the parent sees.
    #[must_use]
    pub fn bind(signal: Signal<T>) -> Self {
        Self {
            signal,
            on_change: None,
        }
    }

    /// Kept by whoever makes it, starting at `value` (owned by the scope that
    /// runs now: a component's setup).
    #[must_use]
    #[track_caller]
    pub fn local(value: T) -> Self {
        Self {
            signal: Signal::new(value),
            on_change: None,
        }
    }

    /// Call `f` with each new value written through the model.
    /// A closure becomes a [`Callback`] here, run as the owner that gave
    /// it: what it makes outlives the child that writes.
    #[must_use]
    pub fn on_change(mut self, f: impl Into<Callback<T>>) -> Self {
        self.on_change = Some(f.into());
        self
    }

    /// The value, tracked.
    #[must_use]
    #[cfg_attr(debug_assertions, track_caller)]
    pub fn get(&self) -> T {
        self.signal.get()
    }

    /// Borrow the current value and track this read in the active observer.
    #[cfg_attr(debug_assertions, track_caller)]
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        self.signal.with(f)
    }

    /// Clone the current value without subscribing the active observer.
    #[must_use]
    pub fn get_untracked(&self) -> T {
        self.signal.get_untracked()
    }

    /// Write `value` (nothing happens when it equals the current one).
    pub fn set(&self, value: T) {
        if self.signal.with_untracked(|v| *v == value) {
            return;
        }
        self.signal.set(value.clone());
        if let Some(f) = &self.on_change {
            f.call(value);
        }
    }

    /// Mutate the model through its shared signal and notify its change listener.
    pub fn update(&self, f: impl FnOnce(&mut T)) {
        let mut v = self.get_untracked();
        f(&mut v);
        self.set(v);
    }

    /// The signal behind it.
    #[must_use]
    pub fn signal(&self) -> Signal<T> {
        self.signal
    }
}

impl<T: Default + Clone + PartialEq + 'static> Default for Model<T> {
    #[track_caller]
    fn default() -> Self {
        Self::local(T::default())
    }
}

impl<T: Clone + PartialEq + 'static> From<Signal<T>> for Model<T> {
    fn from(signal: Signal<T>) -> Self {
        Self::bind(signal)
    }
}

/// A component's `v-model` prop, as reka's `useVModel` reads one: bound to
/// the caller's [`Model`] (`v-model`), held by the caller as a plain value
/// whose writes only call `on_change` (`:model-value` with
/// `@update:model-value`), or kept by the component, starting at a default
/// (`default-value`). `on_change` hears every write in each case.
pub struct Bind<T: 'static> {
    source: Source<T>,
    on_change: Option<Callback<T>>,
}

#[derive(Clone)]
struct BindGetter<T>(Rc<dyn Fn() -> T>);

impl<T> BindGetter<T> {
    fn read(&self) -> T {
        // A guard, not a closure per `T` (GUI-MONO, D264 form G).
        let _getting = crate::reactive::BindGetting::enter();
        (self.0)()
    }
}

enum Source<T: 'static> {
    Model(Model<T>),
    Value(T),
    Getter(BindGetter<T>),
    Default(T),
}

impl<T> Source<T> {
    fn from_value(value: crate::value::Value<T>) -> Self {
        match value {
            crate::value::Value::Fixed(v) => Self::Value(v),
            crate::value::Value::Bound(f) => Self::Getter(BindGetter(f)),
        }
    }
}

impl<T: Clone + 'static> Clone for Bind<T> {
    fn clone(&self) -> Self {
        Self {
            source: match &self.source {
                Source::Model(m) => Source::Model(m.clone()),
                Source::Value(v) => Source::Value(v.clone()),
                Source::Getter(f) => Source::Getter(f.clone()),
                Source::Default(v) => Source::Default(v.clone()),
            },
            on_change: self.on_change.clone(),
        }
    }
}

/// Equal when both the source and the handler are: a handler is equal only
/// to its own clones (D220), so a `Bind` whose only change is a new
/// `on_change` is a change, and what holds it never keeps the stale one.
impl<T: PartialEq + 'static> PartialEq for Bind<T> {
    fn eq(&self, other: &Self) -> bool {
        let source = match (&self.source, &other.source) {
            (Source::Model(a), Source::Model(b)) => a == b,
            (Source::Getter(a), Source::Getter(b)) => Rc::ptr_eq(&a.0, &b.0),
            (Source::Value(a), Source::Value(b)) | (Source::Default(a), Source::Default(b)) => a == b,
            _ => false,
        };
        source && self.on_change == other.on_change
    }
}

impl<T: 'static> fmt::Debug for Bind<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.source {
            Source::Model(_) => "Bind::Model",
            Source::Value(_) | Source::Getter(_) => "Bind::Value",
            Source::Default(_) => "Bind::Default",
        })
    }
}

/// Bound both ways to `model` ([`Bind::model`]).
impl<T: Clone + PartialEq + 'static> From<Model<T>> for Bind<T> {
    fn from(model: Model<T>) -> Self {
        Self::model(model)
    }
}

/// Bound both ways to `signal` ([`Bind::model`]).
impl<T: Clone + PartialEq + 'static> From<Signal<T>> for Bind<T> {
    fn from(signal: Signal<T>) -> Self {
        Self::model(signal)
    }
}

impl<T: Default + 'static> Default for Bind<T> {
    fn default() -> Self {
        Self::default_value(T::default())
    }
}

impl<T: 'static> Bind<T> {
    /// Kept by the component, starting at `value`.
    #[must_use]
    pub fn default_value(value: T) -> Self {
        Self {
            source: Source::Default(value),
            on_change: None,
        }
    }

    /// Bound both ways to `model`.
    #[must_use]
    pub fn model(model: impl Into<Model<T>>) -> Self {
        Self {
            source: Source::Model(model.into()),
            on_change: None,
        }
    }

    /// Shown as `value`, which the caller keeps: a write only calls
    /// `on_change`.
    #[must_use]
    pub fn value<M>(value: impl crate::value::IntoValue<T, M>) -> Self {
        Self {
            source: Source::from_value(value.into_value()),
            on_change: None,
        }
    }

    /// This bind, bound to `model` instead.
    #[must_use]
    pub fn with_model(self, model: impl Into<Model<T>>) -> Self {
        Self {
            source: Source::Model(model.into()),
            ..self
        }
    }

    /// This bind, shown as `value` instead.
    #[must_use]
    pub fn with_value<M>(self, value: impl crate::value::IntoValue<T, M>) -> Self {
        Self {
            source: Source::from_value(value.into_value()),
            ..self
        }
    }

    /// This bind, kept by the component from `value` instead.
    #[must_use]
    pub fn with_default(self, value: T) -> Self {
        Self {
            source: Source::Default(value),
            ..self
        }
    }

    /// Call `f` with each value written (`@update:model-value`).
    /// A closure becomes a [`Callback`] here, run as the owner that gave
    /// it: what it makes outlives the child that writes.
    #[must_use]
    pub fn on_change(mut self, f: impl Into<Callback<T>>) -> Self {
        self.on_change = Some(f.into());
        self
    }

    /// The value, when the caller keeps it as a plain value: the component
    /// then holds no state and may render as part of its caller.
    #[must_use]
    pub fn as_value(&self) -> Option<&T> {
        match &self.source {
            Source::Value(v) => Some(v),
            Source::Model(_) | Source::Getter(_) | Source::Default(_) => None,
        }
    }

    /// Tell `on_change` of `value` (a write to a bind shown as a value).
    pub fn emit(&self, value: T) {
        if let Some(f) = &self.on_change {
            f.call(value);
        }
    }
}

pub use once::{UseModel, component, use_model};

/// What is mounted at this place in the element tree.
enum Mount {
    Body(Box<dyn Fn() -> Element>),
    Control(Rc<dyn control::Control>),
}

/// A component placeholder in an element tree (see [`component`]).
pub struct ComponentElement {
    pub(crate) key: Option<ElementKey>,
    /// The name the debug tools show: its label, else its type's short name.
    pub(crate) name: &'static str,
    /// What it is (D395, issue 118): its body's key (type, constructor call
    /// site, label), or a control's engine name. Field
    /// sites and incident signatures take it, never its name alone.
    pub(crate) site: crate::profile::site::Key,
    mount: Mount,
    /// Failure to mount the application body invalidates the whole window, including its decoration.
    retry_window: bool,
    type_id: TypeId,
    /// The style its parent gives its output's root (Vue's attribute
    /// fallthrough: a parent that joins or sizes its children by position
    /// styles a component's root as it would a node's).
    pub(crate) fallthrough: Option<Fallthrough>,
    /// The slot a typed parent gives it (ADR-0027): its output's root's,
    /// through every component whose root it is, with no box of its own.
    pub(crate) slot: Option<crate::layout::engine::Item>,
}

/// A parent's change to a component's root style, applied after the
/// component's own.
pub(crate) type Fallthrough = Rc<dyn Fn(crate::Style) -> crate::Style>;

impl ComponentElement {
    pub(crate) fn app_body(mut self) -> Self {
        self.retry_window = true;
        // The engine's root over every app's body: one engine site, `app`,
        // not the engine closure that wraps the app's.
        self.site = crate::profile::site::Key::Engine("app");
        self
    }

    /// Its identity among its siblings.
    #[must_use]
    pub fn key(mut self, key: impl Into<ElementKey>) -> Self {
        self.key = Some(key.into());
        self
    }

    /// The name the debug tools show for it. Field data shows it by this
    /// name too, and keeps it apart by its body and this label together
    /// (ADR-0051 §3.1).
    #[must_use]
    pub fn named(mut self, name: &'static str) -> Self {
        self.name = name;
        if let crate::profile::site::Key::Body(body) = &mut self.site {
            body.label = Some(name);
        }
        self
    }
}

impl IntoElement for ComponentElement {
    fn into_element(self) -> Element {
        Element::Instance(Rc::new(self))
    }
}

fn short_name<S>() -> &'static str {
    let full = std::any::type_name::<S>();
    // `crate::module::function::{{closure}}` names the function.
    let trimmed = full.trim_end_matches("::{{closure}}");
    trimmed.rsplit("::").next().unwrap_or(trimmed)
}

/// An instance's place in the tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct InstanceKey {
    path: u64,
    type_id: TypeId,
}

crate::engine::fork_data_struct! {
    /// An instance: its slot and the generation the slot had when it was
    /// made. A slot freed and used again has a new generation, so an id kept
    /// past its instance (a parent's, a root's) finds nothing, never the
    /// instance made in its place.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    struct Id {
        slot: usize,
        generation: u32,
    }
}

crate::engine::parts_whole!(Id);

type Context = Rc<ContextValues>;

#[derive(Clone, Default)]
struct ContextValues(crate::hash::Map<TypeId, Rc<dyn Any>>);

impl Drop for ContextValues {
    fn drop(&mut self) {
        if self.0.len() > 1 {
            let mut values: Vec<_> = self.0.drain().collect();
            values.sort_unstable_by_key(|(ty, _)| *ty);
            let mut drops = crate::engine::Gather::new();
            for (_, value) in values {
                drops.run(|| drop(value));
            }
            drops.finish();
        }
    }
}

struct Instance {
    generation: u32,
    /// The structural path to this instance within its window, independent of arena allocation.
    namespace: u64,
    /// Structural path using the row key and occurrence across separate mounts.
    logical_place: u64,
    /// The key its output's root is placed by ([`Chain`]): every keyed
    /// component in the chain whose root it is, nested. Its output's root
    /// keeps its place (its path) as keyed siblings move.
    key: Option<ElementKey>,
    /// The place among its siblings of the outermost component in that
    /// chain: what tells apart the roots of unkeyed siblings that key
    /// theirs alike.
    at: usize,
    /// That outermost's static place beside a range, when it is unkeyed
    /// there: its output's root is placed by it
    /// ([`crate::element::Common::place`]).
    place: Option<u32>,
    /// The slot its output's root takes (ADR-0027): its placeholder's, or
    /// the instance's whose root it is.
    slot: Option<crate::layout::engine::Item>,
    /// The original and placed copies of a shared output root ([`marked`]).
    /// Resolving the same root again can reuse its placed copy.
    marked: Option<(Element, Element)>,
    parent: Option<Id>,
    depth: u32,
    name: &'static str,
    scope: Scope,
    node: Option<RenderNode>,
    /// Its structure tracker has work to commit.
    dirty: bool,
    /// A descendant has structure to resolve.
    below: bool,
    /// The mounted declaration before resolving its children.
    raw: Option<Element>,
    /// `raw` with every placeholder replaced by its instance's output.
    output: Option<Element>,
    /// In the order they were placed: torn down the last first.
    children: Children,
    /// Applied once to a concrete output or inherited by its root placeholder.
    fallthrough: Option<Fallthrough>,
    context: Context,
    mounted: Vec<Box<dyn FnOnce()>>,
    /// The mounted declaration, held weakly so the structure referee can
    /// inspect the instance without extending the declaration’s lifetime.
    met: std::rc::Weak<ComponentElement>,
    /// What panics of user code caught at it in turns left it holding
    /// ([`contain`]): part of its root's state, so one root's hold is
    /// nothing to another's, and what a cold frame of its root reuses as
    /// it is ([`Holds`]).
    holds: Holds,
    /// A control node's rows and description ([`control`]); its rows are
    /// its children, each holding the output its view built at mount.
    control: Option<Box<dyn control::State>>,
    /// A control node's last range: its rows' outputs, in order. For
    /// another instance, its output's range when its output is a control
    /// node (a row whose view is a list).
    range: Option<Rc<[Element]>>,
    /// A control node's range as placed where no box takes it ([`boxed`]).
    boxed: Option<(Rc<[Element]>, Element)>,
    /// Its component path (ADR-0051 §3.1): what its ops are charged to.
    site: crate::profile::site::Site,
    /// What mounted it (§3.2): what its children mounting with it inherit.
    cause: crate::profile::Cause,
}

/// What an instance holds over panics of its user code caught in turns
/// ([`contain`], ADR-0015). A cold frame treats each as opaque: it
/// reuses the held output or empty slot while checking the rest of the tree.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
struct Holds {
    /// Its structure source panicked. The previous output remains visible.
    render: bool,
    /// The setups of the children made at these slots of its output
    /// panicked: each slot is empty until its output is expanded again.
    setups: Vec<InstanceKey>,
}

#[cfg(debug_assertions)]
impl Instance {
    fn cold_copy(&self) -> Self {
        Self {
            generation: self.generation,
            namespace: self.namespace,
            logical_place: self.logical_place,
            key: self.key,
            at: self.at,
            place: self.place,
            slot: self.slot,
            marked: self.marked.clone(),
            parent: self.parent,
            depth: self.depth,
            name: self.name,
            scope: self.scope,
            node: self.node,
            dirty: self.dirty,
            below: self.below,
            raw: self.raw.clone(),
            output: self.output.clone(),
            children: self.children.clone(),
            fallthrough: self.fallthrough.clone(),
            context: Rc::clone(&self.context),
            mounted: Vec::new(),
            met: self.met.clone(),
            holds: self.holds.clone(),
            control: self.control.as_ref().map(|c| c.clone_box()),
            range: self.range.clone(),
            boxed: self.boxed.clone(),
            site: self.site,
            cause: self.cause,
        }
    }
}

#[derive(Default)]
struct Tree {
    slab: Vec<Option<Instance>>,
    /// Each slot's next generations, by the one slot rule of every arena
    /// ([`crate::engine::Generations`], ADR-0028 rule 3): never put back,
    /// so an instance id a cold frame made names nothing after it, and the
    /// live ids are as without it.
    generations: crate::engine::Generations,
    free: Vec<usize>,
    /// The instance whose setup or render runs now.
    current: Vec<Id>,
    /// While a cold frame runs: its undo log ([`TreeLog`]).
    #[cfg(debug_assertions)]
    cold: Option<Box<TreeLog>>,
    /// The instances cold frames make, in a region of their own (slots
    /// numbered `FORK_INSTANCE | index`), so the live slots, the free ones
    /// and their numbering are as without the frame; emptied by each
    /// rollback, their next generations never put back.
    #[cfg(debug_assertions)]
    fork_slab: Vec<Option<Instance>>,
    #[cfg(debug_assertions)]
    fork_generations: crate::engine::Generations,
}

/// The top bit of a slot: an instance a cold frame made.
const FORK_INSTANCE: usize = 1 << (usize::BITS - 1);

/// One step a cold frame took on the instances, undone at its end.
#[cfg(debug_assertions)]
enum TreeUndo {
    /// A slot that was there before the frame, as it was then.
    Slot(usize, Option<Box<Instance>>),
}

/// What a cold frame did to the instance tree (decision B): each slot that
/// was there before it, kept as it was on its first write.
#[cfg(debug_assertions)]
struct TreeLog {
    undo: Vec<TreeUndo>,
    logged: crate::hash::Set<usize>,
    /// The live instances running while the frame runs.
    current: Vec<Id>,
}

/// The tree's cold policy ([`TREE`], Fork by undo log): the log starts.
#[cfg(debug_assertions)]
fn tree_cold_enter() -> Box<dyn Any> {
    with_tree(|t| {
        t.cold = Some(Box::new(TreeLog {
            undo: Vec::new(),
            logged: crate::hash::Set::default(),
            current: std::mem::take(&mut t.current),
        }));
    });
    Box::new(())
}

/// What the frame made, taken out of the tree while it still runs: the
/// instances in the slots it wrote or added.
#[cfg(debug_assertions)]
fn tree_cold_drain(_: &dyn Any) -> Vec<Box<dyn Any>> {
    let made = TREE.try_with(|t| t.try_borrow_mut().map(|mut t| t.drain_cold()).unwrap_or_default());
    made.unwrap_or_default()
}

/// The tree put back as it was, by moves (ADR-0034, S1).
#[cfg(debug_assertions)]
fn tree_cold_exit(_: Box<dyn Any>) {
    TREE.switch_with(|t| {
        if let Ok(mut t) = t.try_borrow_mut() {
            t.rollback();
        }
    });
}

/// How many steps the running cold frame's tree log holds (its cost).
#[cfg(all(debug_assertions, test))]
pub(crate) fn cold_tree_steps() -> usize {
    with_tree(|t| t.cold.as_ref().map_or(0, |l| l.undo.len()))
}

/// Work due after layout (ADR-0036): a hook after layout, or a mail
/// delivery or port post held for its owner, kept in the window it was
/// queued in (it runs there; once that window closed, never) with its
/// owner, which the gate asks as it would run ([`crate::engine::Stored`]):
/// held, it waits at its place; gone, it is dropped.
type PostHook = crate::engine::Stored<Box<dyn FnOnce()>>;

crate::engine::engine_local! {
    /// The instances. A cold frame writes them in place, each slot's live
    /// instance kept on its first write and put back at the end.
    [Fork(tree_cold_enter, tree_cold_drain, tree_cold_exit)] static TREE: RefCell<Tree> = RefCell::new(Tree::default());
    /// Instances whose render was marked since the last resolve: their
    /// generation and the signal whose write marked them.
    [Fresh] static MARKED: RefCell<Vec<Id>> = const { RefCell::new(Vec::new()) };
    /// Hooks due after the frame is laid out (`on_mounted`).
    /// Each by the scope that owns it: one whose owner was disposed
    /// meanwhile never runs.
    /// In the order queued, each with its place in that order
    /// ([`POST_NEXT`]): a run takes them one by one, in place, up to the
    /// last queued as it began, so a close made by one of them cancels
    /// the rest of its window's still in the queue (CLIP P1).
    [Fresh] static POST: RefCell<std::collections::VecDeque<(u64, PostHook)>> = RefCell::new(std::collections::VecDeque::new());
    /// The place of the next hook queued in [`POST`]: an order, not an
    /// identity (a fork's queue is its own, and runs nothing).
    [Fresh] static POST_NEXT: Cell<u64> = const { Cell::new(0) };
    /// Whether [`run_post`] runs: one a hook asks for inside it runs none.
    [Fresh] static POST_RUNNING: Cell<bool> = const { Cell::new(false) };
    /// How many entries at the front of [`POST`] the gate held at the
    /// hold epoch given ([`crate::reactive::hold_epoch`]): while it has
    /// not moved they are held still, and neither [`run_post`] nor
    /// [`take_due`] asks them again (ADR-0036; class 13).
    [Fresh] static POST_HELD: Cell<(u64, usize)> = const { Cell::new((0, 0)) };
    /// While a resolve that leaves disposal to its caller runs
    /// ([`Root::resolve_leaving`]): the scopes of the instances it unmounted,
    /// disposed once the caller let go of what they hold.
    [Fresh] static LEAVING: RefCell<Option<Vec<LeavingScope>>> = const { RefCell::new(None) };
    /// Something outside a render that the frame read changed.
    [Fresh] static FRAME_DUE: Cell<bool> = const { Cell::new(false) };
    /// The last resolve left an instance due below the root (marked as
    /// its siblings resolved): another pass is.
    [Fresh] static STRANDED: Cell<bool> = const { Cell::new(false) };
    /// Component bodies that finished mounting since the last frame report.
    [Fresh] static SETUPS: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    [Fork] static STATS: Cell<Stats> = const { Cell::new(Stats { setups: 0, unmounts: 0 }) };
}

/// A panic of user code the layout ran (a binding) caught in a turn: to
/// the arbiter, the binding to hold what it last gave; outside a turn,
/// on to the caller. A cold frame runs no binding the live tree holds
/// (it reuses what it holds, [`crate::layout`]'s held values), so one
/// that panics there panicked where the live one did not: on, a mismatch.
pub(crate) fn contain_binding(failed: crate::engine::Failed) {
    if !crate::engine::dispatching() {
        failed.go_on();
    }
    failed.report();
}

/// What a panic of user code caught at an instance, in a turn, left it
/// holding ([`contain`], [`Holds`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fault {
    /// Its render panicked: it shows its last output.
    Render,
    /// The setup of the child at this slot of its output panicked: the
    /// slot is empty until its output is expanded again.
    Setup(InstanceKey),
}

/// A panic of user code caught at instance `id` (`fault`, ADR-0015, the
/// turn rule). In a turn, as Flutter puts an error widget in the place of
/// the one element whose build threw and draws the rest: the panic goes
/// to the arbiter, and what it left is held by the instance alone
/// ([`Holds`]): the rest of the tree resolves, lays out and draws as it
/// would. Outside a turn, on to the caller: the root is torn down. A cold
/// frame never runs what the live tree holds (it reuses it), so a panic
/// it catches is one the live tree did not have: on, a mismatch.
fn contain(failed: crate::engine::Failed, id: Id, fault: Fault) {
    if !crate::engine::dispatching() {
        failed.go_on();
    }
    failed.report();
    with_tree(|t| {
        let Some(i) = t.get_mut(id) else { return };
        match fault {
            Fault::Render => i.holds.render = true,
            Fault::Setup(slot) => {
                if !i.holds.setups.contains(&slot) {
                    i.holds.setups.push(slot);
                }
            }
        }
    });
}

/// Clear a fault after the live operation succeeds. A cold check reads the live holds.
fn cleared(id: Id, fault: Fault) {
    if crate::engine::is_cold() {
        return;
    }
    with_tree(|t| {
        let Some(i) = t.get_mut(id) else { return };
        match fault {
            Fault::Render => i.holds.render = false,
            Fault::Setup(slot) => i.holds.setups.retain(|s| *s != slot),
        }
    });
}

/// Instance `id`'s output is expanded again: every slot a setup's panic
/// left empty mounts anew ([`cleared`], a cold frame's excepted).
fn cleared_setups(id: Id) {
    if crate::engine::is_cold() {
        return;
    }
    with_tree(|t| {
        if let Some(i) = t.get_mut(id)
            && !i.holds.setups.is_empty()
        {
            i.holds.setups.clear();
        }
    });
}

/// Whether a cold frame reuses what instance `id` holds (`fault`) rather
/// than run its user code: the live tree holds it ([`Holds`]).
fn opaque(id: Id, fault: Fault) -> bool {
    crate::engine::is_cold()
        && with_tree(|t| {
            t.get(id).is_some_and(|i| match fault {
                Fault::Render => i.holds.render,
                Fault::Setup(slot) => i.holds.setups.contains(&slot),
            })
        })
}

/// Counts since the thread started (devtools, tests, benches).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Stats {
    /// Number of component bodies entered on this thread, including a body that unwinds.
    pub setups: u64,
    /// Number of component unmounts recorded on this thread.
    pub unmounts: u64,
}

crate::engine::engine_local! {
    [Fresh] static BINDINGS: Cell<u64> = const { Cell::new(0) };
}

/// A bound closure ran (a style or text binding, at layout).
pub(crate) fn count_binding() {
    BINDINGS.set(BINDINGS.get().saturating_add(1));
    crate::profile::wire::binding();
}

/// How many bound closures ran since the last call.
#[must_use]
pub fn take_bindings() -> u64 {
    BINDINGS.replace(0)
}

/// What the instances did so far.
#[must_use]
pub fn stats() -> Stats {
    STATS.get()
}

fn count(f: impl FnOnce(&mut Stats)) {
    let mut s = STATS.get();
    f(&mut s);
    STATS.set(s);
}

/// Whether a frame is due: an instance must render, or something the last
/// frame read outside renders changed. Clears the second.
#[must_use]
pub fn take_due() -> bool {
    let frame = FRAME_DUE.replace(false);
    frame || MARKED.with(|m| !m.borrow().is_empty()) || is_due_unmarked()
}

/// What makes a frame due that no mark tells the window of: a stranded
/// structure, a hook waiting for layout. The profile's turn end gives it
/// to the turn's window (D334 D1); a marked instance and a written read of
/// the last frame name theirs as they are marked (`profile::wire::
/// frame_requested_in`).
pub(crate) fn is_due_unmarked() -> bool {
    STRANDED.get()
        // A hook waiting for layout: the next input is routed after it ran.
        // One the gate holds (its owner leaves or is pending) waits for
        // its release, not for a layout.
        || POST.with(|p| {
            let p = p.borrow();
            p.iter()
                .skip(post_held(p.len()))
                .any(|(_, f)| f.hold().is_none_or(|h| h == crate::engine::Hold::Gone))
        })
}

/// How many entries at the front of a [`POST`] of `len` are known held
/// still ([`POST_HELD`]).
fn post_held(len: usize) -> usize {
    let (epoch, n) = POST_HELD.get();
    if epoch == crate::reactive::hold_epoch() {
        n.min(len)
    } else {
        0
    }
}

/// Mark the frame due (a tracker of what layout and paint read).
pub(crate) fn frame_due() {
    FRAME_DUE.set(true);
    crate::profile::wire::frame_requested();
}

/// Whether `f` changes what a layout, a paint or a render has read. A frame
/// due before it stays due.
pub(crate) fn makes_due(f: impl FnOnce()) -> bool {
    let marked = || MARKED.with(|m| m.borrow().len());
    let (was, before) = (FRAME_DUE.replace(false), marked());
    f();
    let now = FRAME_DUE.get();
    FRAME_DUE.set(was || now);
    now || marked() > before
}

fn with_tree<R>(f: impl FnOnce(&mut Tree) -> R) -> R {
    #[cfg(debug_assertions)]
    crate::engine::no_component_context();
    TREE.with(|t| f(&mut t.borrow_mut()))
}

impl Tree {
    /// Slot `slot`, in the live region or the frames'.
    fn slot(&self, slot: usize) -> Option<&Option<Instance>> {
        if slot & FORK_INSTANCE != 0 {
            #[cfg(debug_assertions)]
            return self.fork_slab.get(slot & !FORK_INSTANCE);
            #[cfg(not(debug_assertions))]
            return None;
        }
        self.slab.get(slot)
    }

    fn slot_mut(&mut self, slot: usize) -> Option<&mut Option<Instance>> {
        if slot & FORK_INSTANCE != 0 {
            #[cfg(debug_assertions)]
            return self.fork_slab.get_mut(slot & !FORK_INSTANCE);
            #[cfg(not(debug_assertions))]
            return None;
        }
        self.slab.get_mut(slot)
    }

    fn get(&self, id: Id) -> Option<&Instance> {
        self.slot(id.slot)
            .and_then(Option::as_ref)
            .filter(|i| i.generation == id.generation)
    }

    fn get_mut(&mut self, id: Id) -> Option<&mut Instance> {
        self.log(id.slot);
        self.slot_mut(id.slot)
            .and_then(Option::as_mut)
            .filter(|i| i.generation == id.generation)
    }

    /// In a cold frame, live slot `id` as it
    /// was, kept on its first write.
    #[cfg(debug_assertions)]
    fn log(&mut self, id: usize) {
        if crate::engine::forking()
            && let Some(log) = self.cold.as_deref_mut()
            && id & FORK_INSTANCE == 0
            && log.logged.insert(id)
            && let Some(slot) = self.slab.get_mut(id)
        {
            let copy = slot.as_ref().map(Instance::cold_copy);
            let old = std::mem::replace(slot, copy).map(Box::new);
            log.undo.push(TreeUndo::Slot(id, old));
            crate::engine::fork_work(1);
        }
    }

    #[cfg(not(debug_assertions))]
    #[inline]
    fn log(&mut self, _: usize) {}

    /// The instances the cold frame wrote or added, taken out while it
    /// still runs (each slot's live instance is in the log).
    #[cfg(debug_assertions)]
    fn drain_cold(&mut self) -> Vec<Box<dyn Any>> {
        let Some(log) = self.cold.as_deref() else {
            return Vec::new();
        };
        // Both the created slots and the first-write records carry their
        // sequence already. Drain each latest first (D280).
        self.fork_slab
            .iter_mut()
            .rev()
            .filter_map(Option::take)
            .chain(log.undo.iter().rev().filter_map(|step| {
                let TreeUndo::Slot(i, _) = *step;
                self.slab.get_mut(i).and_then(Option::take)
            }))
            .map(|instance| -> Box<dyn Any> { Box::new(instance) })
            .collect()
    }

    /// Put back what the cold frame changed, by moves (ADR-0034, S1): the
    /// slots it wrote and its own were emptied by the drain, so what is
    /// replaced holds no instance; one left is quarantined, never dropped
    /// here.
    #[cfg(debug_assertions)]
    fn rollback(&mut self) {
        let Some(log) = self.cold.take() else { return };
        let TreeLog { undo, current, .. } = *log;
        for step in undo.into_iter().rev() {
            let TreeUndo::Slot(id, old) = step;
            if let Some(slot) = self.slab.get_mut(id)
                && let Some(left) = std::mem::replace(slot, old.map(|b| *b))
            {
                crate::engine::quarantined("TREE", Box::new(left));
            }
        }
        // The live free slots were never touched; the frame's own go.
        let own: Vec<Instance> = self.fork_slab.drain(..).flatten().collect();
        if !own.is_empty() {
            crate::engine::quarantined("TREE", Box::new(own));
        }
        // Ids of the instances current: data.
        self.current = current;
    }

    /// Take instance `id` out (it unmounts): its slot freed; the next
    /// instance there takes a generation none had.
    fn take(&mut self, id: Id) -> Option<Instance> {
        self.get(id)?;
        self.log(id.slot);
        let inst = self.slot_mut(id.slot).and_then(Option::take)?;
        // The frame's own slots, and a live one a running frame empties
        // (the log puts it back), are never freed: the live free slots
        // are as without the frame. A slot whose generations ran out is
        // retired, never reused: an id from before could not be told from
        // one issued after.
        if id.slot & FORK_INSTANCE == 0 && !crate::engine::forking() && self.generations.reusable(id.slot) {
            self.free.push(id.slot);
        }
        Some(inst)
    }

    fn insert(&mut self, inst: Instance) -> Id {
        // The frame's if one runs (the one answer, at the moment it is
        // made): in its own region, under the forks' generations.
        #[cfg(debug_assertions)]
        if crate::engine::forking() && self.cold.is_some() {
            loop {
                let index = self.fork_slab.len();
                if let Some(generation) = self.fork_generations.take(index, true) {
                    self.fork_slab.push(Some(Instance { generation, ..inst }));
                    return Id {
                        slot: index | FORK_INSTANCE,
                        generation,
                    };
                }
                self.fork_slab.push(None);
            }
        }
        while let Some(slot) = self.free.pop() {
            let Some(generation) = self.generations.take(slot, false) else {
                continue;
            };
            if let Some(s) = self.slab.get_mut(slot) {
                *s = Some(Instance { generation, ..inst });
            }
            return Id { slot, generation };
        }
        loop {
            let slot = self.slab.len();
            if let Some(generation) = self.generations.take(slot, false) {
                self.slab.push(Some(Instance { generation, ..inst }));
                return Id { slot, generation };
            }
            // Retired (a rollback cut it off after its generations ran out).
            self.slab.push(None);
        }
    }

    /// Mark `id` to render and its ancestors as having work below.
    fn mark(&mut self, id: Id) {
        let Some(inst) = self.get_mut(id) else { return };
        inst.dirty = true;
        let mut up = inst.parent;
        while let Some(p) = up {
            let Some(parent) = self.get_mut(p) else { break };
            if parent.below {
                break;
            }
            parent.below = true;
            up = parent.parent;
        }
    }
}

/// Apply the marks queued by render nodes.
fn apply_marks() {
    let marked = MARKED.with(|m| std::mem::take(&mut *m.borrow_mut()));
    if marked.is_empty() {
        return;
    }
    with_tree(|t| {
        for id in marked {
            t.mark(id);
        }
    });
}

/// A tree of instances under one root, which a pipeline resolves each frame.
///
/// A failing control source keeps its previous output. A failing child setup
/// tears down the partial instance and leaves its slot empty. A failure at
/// the application body tears down the root so the next resolve can remount it.
/// The registry holds this handle's current mount and teardown state
/// (`ROOTS`, ADR-0034 S1).
pub struct Root {
    life: Rc<Life>,
    element: Element,
    /// Its last handle's end ([`RootEnd`]).
    _end: crate::engine::Ends<RootEnd>,
}

crate::engine::fork_data_struct! {
    /// What a root is now, by its id ([`Root`]).
    #[derive(Clone, Copy)]
    struct RootState {
        /// The tree's root instance (a poisoned root mounts a new one).
        id: Id,
        /// Unmounted, for good: a resolve after gives nothing.
        ended: bool,
        /// A panic tore the tree down since the last resolve.
        poisoned: bool,
        /// The turn a panic tore the tree down in: down until it is done.
        down: crate::engine::ThisTurn,
    }
}

crate::engine::engine_local! {
    /// Every root's state, by its id: a check's writes are its own.
    [Fork(log)] static ROOTS: RefCell<crate::engine::ForkSlab<RootState>> = RefCell::default();
}

impl Root {
    /// A root that mounts `body` once, owned by what runs now: the
    /// scope running, else the window whose code runs. Its tree unmounts
    /// as the first of that owner and its last handle ends (`Life`,
    /// ADR-0034 S4), so a handle something else pins (a value a runaway
    /// check set aside) never keeps it mounted past its owner. One a check
    /// makes is the check's own.
    ///
    /// # Panics
    /// In a debug build, with neither a scope running nor a window's code
    /// (a test's top level): make it in a [`Scope`], whose `dispose` ends
    /// it, or in a window.
    #[track_caller]
    pub fn new<E: IntoElement>(body: impl FnOnce() -> E + Clone + 'static) -> Self {
        let root = Self::of_pipeline(body);
        let as_owned: Rc<dyn crate::focus::WindowOwned> = Rc::<Life>::clone(&root.life);
        crate::engine::own("gui::Root::new", &as_owned);
        drop(as_owned);
        root
    }

    /// A pipeline's root: its pipeline is its owner, and unmounts it as
    /// its window closes ([`Self::close`]).
    pub(crate) fn of_pipeline<E: IntoElement>(body: impl FnOnce() -> E + Clone + 'static) -> Self {
        let root = once::component(body).named("app").app_body().into_element();
        let id = new_root_slot();
        install(id, root.clone());
        let key = crate::engine::allocate(
            &ROOTS,
            RootState {
                id,
                ended: false,
                poisoned: false,
                down: crate::engine::ThisTurn::default(),
            },
        );
        Self {
            life: Rc::new(Life { key }),
            element: root,
            _end: crate::engine::Ends::new(RootEnd(key)),
        }
    }

    /// Whether a panic tore the tree down since the last resolve: the next
    /// mounts it again.
    #[must_use]
    pub fn is_poisoned(&self) -> bool {
        self.life.state().is_some_and(|s| s.poisoned)
    }

    /// The tree's root instance now (a stale id, naming nothing, once the
    /// root's state is gone).
    fn id(&self) -> Id {
        self.life.state().map_or(
            Id {
                slot: usize::MAX,
                generation: 0,
            },
            |s| s.id,
        )
    }

    /// Expand the tree: render what is dirty, reuse what is not. The root's
    /// output with every placeholder replaced.
    ///
    /// In a turn, a panic of user code is held by the instance it failed
    /// at (`contain`, ADR-0015, the turn rule): the rest of the tree
    /// resolves as it would, and nothing unwinds here. What does (outside
    /// a turn, any panic; in one, the engine's own) poisons the root
    /// ([`Root`]). In a turn, its panic goes to the arbiter and the tree
    /// stays down, its output empty, for the rest of that turn, mounted
    /// again at the first resolve of a later one: never in the turn that
    /// failed, which would run the same code over the same state again.
    /// Outside a turn, the panic goes on to the caller, once, and the next
    /// resolve mounts the tree again.
    pub fn resolve(&self) -> Element {
        let out = match crate::engine::attempt(|| self.resolve_fresh()) {
            Ok(out) => out,
            Err(failed) => {
                self.failed(failed);
                Element::Empty
            }
        };
        // Effects parked for a control node run as that node's commit
        // ends (`control::commit_control`), never here: another root's,
        // or a resolve that did not reach the node, releases none (K4d r1,
        // A).
        out
    }

    /// Resolve, the tree mounted again first if a panic tore it down in
    /// an earlier turn (or outside any); empty while the turn it failed in
    /// runs.
    fn resolve_fresh(&self) -> Element {
        let Some(state) = self.life.state() else {
            return Element::Empty;
        };
        // Its owner ended it: nothing is mounted again.
        if state.ended {
            return Element::Empty;
        }
        if state.poisoned {
            if state.down.is_now() {
                return Element::Empty;
            }
            let id = new_root_slot();
            install(id, self.element.clone());
            self.life.write(|s| {
                s.poisoned = false;
                s.id = id;
            });
        }
        self.resolve_live()
    }

    /// A resolve, or the layout of what it built, panicked: the root
    /// poisoned, the panic to the arbiter first, as it came before any of
    /// its teardown's (inside a turn; outside one, it goes on once the tree
    /// is down).
    pub(crate) fn failed(&self, failed: crate::engine::Failed) {
        if crate::engine::dispatching() {
            failed.report();
            self.poison();
        } else {
            self.poison();
            failed.report();
        }
    }

    /// Tear the whole tree down in one pass, every teardown run though one
    /// panics (those panics later than the one that poisoned it: to the
    /// arbiter after it, inside a turn; dropped outside one).
    fn poison(&self) {
        STRANDED.set(false);
        // What this resolve left its caller to dispose goes now, with the
        // rest: nothing of the tree outlives it.
        let left = LEAVING.with(|l| l.borrow_mut().as_mut().map(std::mem::take));
        let outer = LEAVING.with(|l| l.borrow_mut().take());
        let id = self.id();
        // The engine's re-run retirement of a failed render (ADR-0035, D3):
        // the root keeps its owner and mounts again at a later resolve.
        crate::engine::contained(|| unmount_by(id, Scope::retire));
        crate::engine::contained(|| {
            each_to_completion(left.unwrap_or_default(), |s| s.scope.retire());
        });
        LEAVING.with(|l| *l.borrow_mut() = outer);
        // The hooks queued for the instances torn down are cancelled.
        // Taken out, their drops run with no borrow held; the rest keep
        // their places, and what a drop queued stays after them.
        let queued = POST.with(|p| std::mem::take(&mut *p.borrow_mut()));
        POST_HELD.set((0, 0));
        let (live, gone): (std::collections::VecDeque<_>, std::collections::VecDeque<_>) = queued
            .into_iter()
            .partition(|(_, f)| f.hold() != Some(crate::engine::Hold::Gone));
        drop(gone);
        POST.with(|p| {
            let mut p = p.borrow_mut();
            let since = std::mem::replace(&mut *p, live);
            p.extend(since);
        });
        self.life.write(|s| {
            s.poisoned = true;
            s.down = crate::engine::ThisTurn::now();
        });
    }

    fn resolve_live(&self) -> Element {
        let root = self.id();
        apply_marks();
        let out = resolve(root, false, &mut Default::default());
        let left = with_tree(|t| t.get(root).is_some_and(|i| i.dirty || i.below));
        STRANDED.set(left);
        out
    }

    /// [`Self::resolve`], the instances it unmounted left undisposed: the
    /// engine first cancels what their nodes captured (a drag, a touch),
    /// each handler run while its instance is alive, then drops the
    /// [`Leaving`], which disposes them.
    pub(crate) fn resolve_leaving(&self) -> (Element, Leaving) {
        let outer = LEAVING.with(|l| l.borrow_mut().replace(Vec::new()));
        let guard = LeaveGuard(outer);
        let out = self.resolve();
        let left = LEAVING.with(|l| l.borrow_mut().take()).unwrap_or_default();
        drop(guard);
        (out, Leaving::new(left))
    }

    /// Run `f` in a cold frame of this tree ([`ColdFrame`]), the debug
    /// check that incremental equals cold: its result if it stands, `None`
    /// if the fork was doomed. The frame is scoped by the closure (ADR-0028,
    /// F1 review 11): `f` gets it by reference, so no use of engine state
    /// it made can outlast the fork, which ends as `f` returns or unwinds.
    /// The frame cannot leave the closure (its lifetime is the closure's),
    /// so no fork ends inside a use of a piece it made. Engine-private
    /// (ADR-0034, S10): the pipeline's check of a frame is the production
    /// operation.
    ///
    /// `None` too when the thread's checks are off: an earlier one faulted
    /// (ADR-0034, S2).
    ///
    /// # Panics
    /// `f` panicked: its panic goes on, as a string, once the fork has
    /// ended. Or disposing of what the fork made faulted (ADR-0034, S2).
    /// The tests' form of [`Self::check`].
    #[cfg(all(test, debug_assertions))]
    #[expect(
        clippy::panic,
        reason = "a faulted check fails the debug build's check, as a mismatch does"
    )]
    pub(crate) fn cold<R>(&self, f: impl FnOnce(&ColdFrame) -> R) -> Option<R> {
        match self.check(f) {
            Ok(out) => Some(out),
            Err(crate::engine::CheckReport::Mismatch(crate::engine::Mismatch::Panicked(said))) => {
                std::panic::resume_unwind(Box::new(said))
            }
            Err(crate::engine::CheckReport::Faulted(fault)) => panic!("{fault}"),
            Err(_) => None,
        }
    }

    /// Run `f` in a cold frame of this tree, as [`Self::cold`], its end
    /// said in the closed report (ADR-0034, S10): its result if it stands,
    /// else why not. Never panics for what the check did.
    #[cfg(debug_assertions)]
    pub(crate) fn check<R>(&self, f: impl FnOnce(&ColdFrame) -> R) -> Result<R, crate::engine::CheckReport> {
        use crate::engine::{CheckReport, Ended, Mismatch};
        // What an instance holds over a panic of its user code, the cold
        // frame reuses as the live tree holds it ([`Holds`]): a hold never
        // switches the check off, and checks the rest of the tree.
        let root = self.id();
        match crate::engine::fork(|| f(&ColdFrame::begin(root))) {
            Ended::Kept(out) => Ok(out),
            Ended::Dropped(site) => Err(CheckReport::Skipped(format!(
                "the check reached `{site}`, which cannot answer inside one"
            ))),
            Ended::Cancelled => Err(CheckReport::Cancelled),
            Ended::Poisoned => Err(CheckReport::Skipped(String::from(
                "checks are off on this thread: an earlier one faulted",
            ))),
            Ended::Panicked(said) => Err(CheckReport::Mismatch(Mismatch::Panicked(said))),
            Ended::Faulted(fault) => Err(CheckReport::Faulted(fault.to_string())),
        }
    }
}

/// The fork used by a cold check (ADR-0028). It resolves every descendant
/// and verifies its structure sources. Mounts, hooks, layout, bindings and
/// paint in the fork are discarded when the check finishes.
#[cfg(debug_assertions)]
pub(crate) struct ColdFrame {
    root: Id,
}

#[cfg(debug_assertions)]
impl ColdFrame {
    fn begin(root: Id) -> Self {
        // Revisit the full mounted tree in the fork.
        with_tree(|t| {
            let mut todo = vec![root];
            while let Some(id) = todo.pop() {
                let Some(inst) = t.get(id) else { continue };
                todo.extend(inst.children.values().copied());
                t.mark(id);
            }
        });
        Self { root }
    }

    /// The root's output, the tree resolved cold.
    ///
    /// First the structural referee (ADR-0026): every control node's source
    /// listed again against what its commit gave the parent. A difference
    /// fails the check as a panic of the cold build does: the cold path
    /// differs where the live one did not.
    pub fn resolve(&self) -> Element {
        let wrong = control::referee(self.root);
        if !wrong.is_empty() {
            std::panic::resume_unwind(Box::new(format!(
                "the structural referee: the live structure differs from its sources:\n{}",
                wrong.join("\n")
            )));
        }
        apply_marks();
        resolve(self.root, false, &mut Default::default())
    }

    /// The live signals the frame tried to write (none: a render, a
    /// getter or a binding is pure).
    #[must_use]
    pub fn wrote(&self) -> Vec<String> {
        crate::reactive::cold_wrote()
    }
}

impl Root {
    /// Unmount the tree now, as its window closes inside its own turn
    /// (`Pipeline::close`): every instance's cleanups and unmount hooks
    /// run there, in that window. Its drop then finds nothing to unmount.
    /// In a check, in the check's world: its state and tree are the
    /// check's copies (review r17, decision 3).
    pub(crate) fn close(&self) {
        self.life.end();
    }

    /// [`Self::close`], for later: what its pipeline's drop queues to run
    /// live, as the window's close turn runs (review r18, decision 4).
    pub(crate) fn closer(&self) -> impl FnOnce() + 'static {
        let life = Rc::clone(&self.life);
        move || life.end()
    }
}

/// What a root owes the live world: its tree's unmount, once, by the first
/// of its owners to end (ADR-0034, S4): the scope or window it was made
/// in ([`Root::new`]), its pipeline ([`Root::of_pipeline`]), or its last
/// handle's drop. Never only the last: a handle a runaway check set aside
/// pins the count, not the unmount (review r16, Codex 2). It holds only the
/// root's id: whether it ended is the registry's ([`ROOTS`]).
struct Life {
    key: crate::engine::SlabId,
}

impl Life {
    /// The root's state as the running world sees it (`None`: gone).
    fn state(&self) -> Option<RootState> {
        ROOTS.with_borrow(|s| s.read(self.key, |s| *s))
    }

    /// Change the root's state, in the running world.
    fn write(&self, f: impl FnOnce(&mut RootState)) {
        ROOTS.with_borrow(|s| s.write(self.key, f));
    }

    /// Unmount the tree, once, in the running world. A check never ends a
    /// live root: since ADR-0035 D3, an explicit end (its scope's dispose,
    /// its window's close, `Root::close`) made inside a check that would
    /// dispose live nodes is refused as a fault of the check. A root the
    /// check made itself ends in the check's world, with its tree.
    fn end(&self) {
        end_root(self.key);
    }
}

/// Unmount root `key`'s tree, once, in the running world.
fn end_root(key: crate::engine::SlabId) {
    // The thread's engine torn down (a root an app's thread-local held):
    // nothing is left to unmount.
    let id = ROOTS
        .try_with(|s| {
            s.with(|s| {
                s.write(key, |s| {
                    if s.ended {
                        None
                    } else {
                        s.ended = true;
                        Some(s.id)
                    }
                })
            })
        })
        .ok()
        .flatten()
        .flatten();
    let Some(id) = id else { return };
    if std::thread::panicking() {
        // Ended as a panic unwinds: torn down all the same, a panic of
        // its teardown dropped, never raised over the one going on.
        if let Err(later) = crate::engine::attempt(|| unmount(id)) {
            later.dismiss();
        }
    } else {
        unmount(id);
    }
}

impl crate::focus::WindowOwned for Life {
    /// Its window closed: in a check, the check's copy of the window
    /// (review r17, decision 3).
    fn end_with_window(&self) {
        self.end();
    }
}

/// A root's last handle: the tree unmounted, then its state let go, in the
/// world that made it ([`crate::engine::Ends`], ADR-0035). A live root a
/// check lets go is ended once the check has switched back, never in the
/// check's world, however the check lets it go, by a normal drop or as
/// its body unwinds (Codex r15-4).
struct RootEnd(crate::engine::SlabId);

impl crate::engine::Ending for RootEnd {
    fn end(self) {
        let key = self.0;
        let end = move || {
            end_root(key);
            let _gone = ROOTS.try_with(|s| s.with_mut(|s| s.remove(key)));
        };
        if std::thread::panicking() {
            if let Err(later) = crate::engine::attempt(end) {
                later.dismiss();
            }
        } else {
            end();
        }
    }
}

/// The hooks due after layout as the live registry holds them: what V2
/// compares between two engines (review r18, decision 6).
#[cfg(test)]
pub(crate) fn post_summary() -> usize {
    POST.with(|p| p.borrow().len())
}

/// The site and cause of an instance `name` mounting under `parent`
/// (ADR-0051 §3.1, §3.2): its path interned under its parent's, and the
/// cause of what runs now, else its parent's when that mounted it (rows a
/// scroll mounts, and their children, are the scroll's), else its own
/// mount, a root cause of the frame. The root slot has the root site.
fn mount_site(parent: Option<Id>, name: &'static str) -> (crate::profile::site::Site, crate::profile::Cause) {
    mount_site_as(parent, crate::profile::site::Key::Engine(name))
}

/// [`mount_site`] for a component of key `key` (D395): its site is its
/// key under its parent's, never its name (issue 118).
fn mount_site_as(
    parent: Option<Id>,
    key: crate::profile::site::Key,
) -> (crate::profile::site::Site, crate::profile::Cause) {
    use crate::profile::Cause;
    let Some(parent) = parent else {
        return (crate::profile::site::Site::ROOT, crate::profile::wire::now().1);
    };
    let (parent_site, parent_cause) = with_tree(|t| t.get(parent).map(|p| (p.site, p.cause))).unwrap_or_default();
    let site = crate::profile::wire::intern_key(parent_site, key);
    let now = crate::profile::wire::now().1;
    let cause = if now != Cause::UNKNOWN {
        now
    } else if parent_cause != Cause::UNKNOWN {
        parent_cause
    } else {
        crate::profile::wire::caused(crate::profile::CauseKind::Mount);
        Cause::mount(site)
    };
    (site, cause)
}

/// A root's slot: an instance at the root site.
fn new_root_slot() -> Id {
    create(
        None,
        Scope::detached(),
        "root slot",
        false,
        mount_site(None, "root slot"),
    )
}

/// The site and cause instance `id` was made with ([`mount_site`]).
fn site_of(id: Id) -> (crate::profile::site::Site, crate::profile::Cause) {
    with_tree(|t| t.get(id).map(|i| (i.site, i.cause))).unwrap_or_default()
}

/// Make an instance at `at`, its site and cause ([`mount_site`]; its
/// setup runs in [`mount_child`]).
fn create(
    placement: Option<(Id, u64, u64)>,
    scope: Scope,
    name: &'static str,
    tracked: bool,
    at: (crate::profile::site::Site, crate::profile::Cause),
) -> Id {
    let parent = placement.map(|(parent, _, _)| parent);
    let (site, cause) = at;
    let (depth, context, namespace, logical_place) = with_tree(|t| {
        placement
            .and_then(|(parent, step, logical)| Some((t.get(parent)?, step, logical)))
            .map_or_else(
                || (0, Context::default(), 0, 0),
                |(p, step, logical)| {
                    let namespace = path_step(p.namespace, step);
                    let logical_place = if step == logical && p.namespace == p.logical_place {
                        namespace
                    } else {
                        path_step(p.logical_place, logical)
                    };
                    (
                        p.depth.saturating_add(1),
                        Rc::clone(&p.context),
                        namespace,
                        logical_place,
                    )
                },
            )
    });
    if parent.is_some() {
        crate::profile::wire::mounted(site, logical_place, cause);
    }
    let id = with_tree(|t| {
        t.insert(Instance {
            generation: 0,
            namespace,
            logical_place,
            key: None,
            at: 0,
            place: None,
            slot: None,
            marked: None,
            parent,
            depth,
            name,
            scope,
            node: None,
            dirty: true,
            below: false,
            raw: None,
            output: None,
            children: Children::default(),
            fallthrough: None,
            context,
            mounted: Vec::new(),
            met: std::rc::Weak::new(),
            holds: Holds::default(),
            control: None,
            range: None,
            boxed: None,
            site,
            cause,
        })
    });
    if !tracked {
        return id;
    }
    // Its render node runs at its site.
    let _at = crate::profile::wire::enter(site, cause);
    // A mark makes a frame due in the instance's window (D334 D1).
    let window = crate::focus::window_id().get();
    let node = scope.run(|| {
        RenderNode::new(move || {
            MARKED.with(|m| m.borrow_mut().push(id));
            crate::profile::wire::frame_requested_in(window);
        })
    });
    with_tree(|t| {
        if let Some(inst) = t.get_mut(id) {
            inst.node = Some(node);
        }
    });
    id
}

/// Child components and keyed rows both count setup at entry, including an unwind.
fn begin_setup(
    name: &'static str,
    site: crate::profile::site::Site,
    cause: crate::profile::Cause,
) -> crate::profile::wire::Within {
    SETUPS.with(|names| names.borrow_mut().push(name));
    crate::profile::wire::run(site, cause, crate::profile::Phase::Build, crate::profile::Op::Setup)
}

/// Mount a child from `mount` under `parent`, at `slot` among its children.
fn mount_child(parent: Id, slot: InstanceKey, body: &dyn Fn() -> Element, c: &Rc<ComponentElement>) -> Id {
    let name = c.name;
    let (site, cause) = mount_site_as(Some(parent), c.site);
    // Its scope's node, as all its setup makes, is stamped with its site.
    let _here = crate::profile::wire::enter(site, cause);
    let scope = with_tree(|t| t.get(parent).map(|p| p.scope));
    let scope = scope.map_or_else(Scope::detached, |s| s.run(Scope::new));
    // The field recorder groups what fails in it by what it is, not its
    // name alone (issue 118).
    crate::field::name_owner(scope.id().owner_id(), name, c.site);
    // Setup runs as the instance, so `provide`, hooks and context find it;
    // it is pushed before it exists and filled in after.
    let id = create(Some((parent, slot.path, slot.path)), scope, name, false, (site, cause));
    let modifier = output_modifier(parent, c);
    // Register the child before invoking its body so teardown reaches even
    // a partially mounted instance.
    with_tree(|t| {
        if let Some(i) = t.get_mut(id) {
            i.fallthrough = modifier;
        }
        if let Some(p) = t.get_mut(parent) {
            p.children.insert(slot, id);
        }
    });
    with_tree(|t| t.current.push(id));
    let guard = PopCurrent;
    // Its setup is an op at its site (ADR-0051 §3.3), for what mounted it.
    let op = begin_setup(name, site, cause);
    count(|s| s.setups = s.setups.saturating_add(1));
    let raw = crate::reactive::body(scope, name, body);
    drop(op);
    install(id, raw);
    drop(guard);
    id
}

/// Retain the output built in the instance scope. Only structure sources
/// have a tracker. A cold traversal reads the same mounted description.
fn install(id: Id, mut raw: Element) {
    with_tree(|t| {
        let Some(i) = t.get_mut(id) else { return };
        if let Some(f) = &i.fallthrough
            && let Some(common) = raw.common_mut()
        {
            common.bindings.restyle(Rc::clone(f));
        }
        let owner = i.scope.id().owner_id();
        i.raw = Some(mark_root(
            &mut i.marked,
            mark_statics(raw),
            (i.key, i.place, i.slot),
            owner,
        ));
        let hooks = std::mem::take(&mut i.mounted);
        if let Some(admitted) = crate::engine::admit().admitted() {
            queue_post(hooks.into_iter().map(|f| {
                crate::engine::Stored::owned(crate::engine::Site::AfterLayout, Some(owner), f, admitted.clone())
            }));
        }
    });
}

struct PopCurrent;

impl Drop for PopCurrent {
    fn drop(&mut self) {
        TREE.with(|t| {
            if let Ok(mut t) = t.try_borrow_mut() {
                t.current.pop();
            }
        });
    }
}

/// Unmount `id` and everything below it: hooks, then its scope.
fn unmount(id: Id) {
    unmount_by(id, Scope::dispose);
}

/// [`unmount`], its scopes ended by `end` (the engine's retirement of a
/// failed render's tree passes [`Scope::retire`], ADR-0035, D3).
fn unmount_by(id: Id, end: fn(Scope)) {
    let Some(inst) = with_tree(|t| t.take(id)) else {
        return;
    };
    // Each child, then each scope, though one's hooks panic: the first
    // panic goes on once all are down (inside a turn, to its arbiter).
    // One order (ADR-0026, "Teardown has one order"): the children the
    // last placed first, as a scope runs its cleanups the last made first.
    let mut all = crate::engine::Gather::new();
    for child in inst.children.values().rev() {
        all.run(|| unmount_by(*child, end));
    }

    // Left to the resolve's caller, or disposed now: `on_unmounted` and
    // `on_cleanup` run as the scope is disposed.
    let kept = LEAVING.with(|l| match l.borrow_mut().as_mut() {
        Some(leaving) => {
            leaving.push(LeavingScope {
                scope: inst.scope,
                natural_exit: false,
            });
            true
        }
        None => false,
    });
    if !kept {
        all.run(|| end(inst.scope));
    }
    count(|s| s.unmounts = s.unmounts.saturating_add(1));
    if inst.parent.is_some() {
        crate::profile::wire::unmounted(inst.site, inst.logical_place);
    } else {
        crate::profile::wire::count(inst.site, crate::profile::Phase::Build, crate::profile::Op::Unmount, 1);
    }
    all.finish();
}

/// The instances a resolve unmounted, their scopes not yet disposed
/// ([`Root::resolve_leaving`]): what they own is alive until it is dropped,
/// which disposes the instance scopes deepest first.
#[must_use]
pub(crate) struct Leaving(crate::engine::Ends<Scopes>);

/// The scopes of a [`Leaving`], disposed in the world that made it
/// ([`crate::engine::Ends`], ADR-0035).
pub(crate) struct Scopes {
    order: Vec<LeavingScope>,
    terminal: Map<crate::reactive::OwnerId, Vec<(crate::motion::StageReport, crate::motion::Stage)>>,
}

pub(crate) struct LeavingScope {
    scope: Scope,
    natural_exit: bool,
}

crate::engine::parts_whole!(LeavingScope);

impl Leaving {
    fn new(scopes: Vec<LeavingScope>) -> Self {
        Self(crate::engine::Ends::new(Scopes {
            order: scopes,
            terminal: Map::default(),
        }))
    }

    /// Whether no instance left.
    pub(crate) fn is_empty(&self) -> bool {
        self.0.order.is_empty()
    }

    /// Whether `owner` (as [`handler_owner`] gives it) is what a leaving
    /// instance owns its handlers by.
    pub(crate) fn holds(&self, owner: crate::reactive::OwnerId) -> bool {
        self.0.order.iter().any(|s| s.scope.id().owner_id() == owner)
    }

    /// Capture cancellation has run. Retiring scopes perform no ordinary
    /// work during the layout that determines their final stages.
    pub(crate) fn freeze(&self) {
        for s in &self.0.order {
            s.scope.freeze();
        }
    }

    /// Assign terminal stages to the scopes that naturally left. Dropping
    /// the single tree-ordered list delivers them at disposal, before the
    /// post-layout queue runs replacement mount hooks.
    pub(crate) fn end_with_stages(
        mut self,
        stages: impl Iterator<Item = (crate::motion::StageReport, crate::motion::Stage)>,
    ) {
        use crate::motion::{Stage, StageReport};
        let mut stages = stages.peekable();
        if stages.peek().is_none() {
            return;
        }
        let Scopes { order, terminal } = &mut *self.0;
        for s in order.iter() {
            if s.natural_exit {
                terminal.insert(s.scope.id().owner_id(), Vec::new());
            }
        }
        for (report, stage) in stages {
            if matches!(stage, Stage::Exiting | Stage::Exited)
                && let Some(stages) = report.1.and_then(|owner| terminal.get_mut(&owner.0))
            {
                stages.push((report, stage));
            } else {
                let StageReport(f, owner) = report;
                queue_after_layout(crate::engine::Site::Stage, owner, move || f(stage));
            }
        }
    }
}

impl crate::engine::Ending for Scopes {
    fn end(self) {
        // Every one is disposed, though one's cleanup panics. Ended as a
        // panic unwinds, a cleanup's panic is dropped: raised over the one
        // going on, it would abort the process.
        let Self { order, mut terminal } = self;
        let end = |s: LeavingScope| {
            let owner = s.scope.id().owner_id();
            let mut all = crate::engine::Gather::new();
            for (report, stage) in terminal.remove(&owner).into_iter().flatten() {
                all.run(|| {
                    crate::engine::call_out_of(crate::engine::Site::Stage, Some(owner), || {
                        crate::reactive::run_owned(Some(owner), || (report.0)(stage));
                    })
                });
            }
            all.run(|| s.scope.dispose());
            all.finish();
        };
        if std::thread::panicking() {
            if let Err(later) = crate::engine::attempt(|| each_to_completion(order, end)) {
                later.dismiss();
            }
        } else {
            each_to_completion(order, end);
        }
    }
}

/// Run `f` on every item, though one panics: the first panic goes on once
/// all have run (a teardown a panic skipped would never run).
pub(crate) fn each_to_completion<T>(items: impl IntoIterator<Item = T>, mut f: impl FnMut(T)) {
    let mut all = crate::engine::Gather::new();
    for item in items {
        all.run(|| f(item));
    }
    all.finish();
}

/// Puts back the disposal a resolve left to its caller, should it unwind.
struct LeaveGuard(Option<Vec<LeavingScope>>);

impl Drop for LeaveGuard {
    fn drop(&mut self) {
        let left = LEAVING.with(|l| std::mem::replace(&mut *l.borrow_mut(), self.0.take()));
        drop(left.map(Leaving::new));
    }
}

/// Instance `id`, held by the gate, and every instance below it marked
/// due: not due now (left due, the frame would loop on it); the render
/// node of each that was marked is held in the runtime (ADR-0036), so its
/// mark runs again as it is released and it renders then. O(the marked
/// part of the subtree), once per hold.
fn hold_renders(id: Id) {
    let marked = with_tree(|t| {
        let mut nodes = Vec::new();
        let mut todo = vec![id];
        while let Some(at) = todo.pop() {
            let Some(i) = t.get_mut(at) else { continue };
            if !(i.dirty || i.below) {
                continue;
            }
            if i.dirty
                && let Some(node) = i.node
            {
                nodes.push(node);
            }
            if i.below {
                todo.extend(i.children.values().copied());
            }
            i.dirty = false;
            i.below = false;
        }
        nodes
    });
    for node in marked {
        node.hold();
    }
}

fn resolve(id: Id, splice: bool, published: &mut crate::profile::Cause) -> Element {
    let (dirty, below, cached) = with_tree(|t| {
        t.get(id).map_or((false, false, None), |i| {
            // Inside a leaving row (frozen, ADR-0026 "Leaving"): its last
            // output, live and cold alike (a cold frame, which marks every
            // instance due, renders none of it again).
            // The gate holds its render (ADR-0036): frozen, or under a
            // control node whose commit is pending.
            let frozen = (i.dirty || i.below)
                && i.output.is_some()
                && crate::engine::hold(crate::engine::Site::Render, Some(i.scope.id().owner_id())).is_some();
            let dirty = i.dirty && !frozen;
            let cached = (frozen || (!dirty && !i.below)).then(|| i.output.clone()).flatten();
            (dirty, i.below, cached.map(|c| (c, frozen)))
        })
    });
    if let Some((out, frozen)) = cached {
        if frozen {
            hold_renders(id);
        }
        return out;
    }
    if dirty {
        crate::engine::cancel_point();
        with_tree(|t| {
            if let Some(i) = t.get_mut(id) {
                i.dirty = false;
            }
        });
    } else if !below {
        return Element::Empty;
    }
    // Expand the raw output: placeholders become their instance's output.
    // Shared, not taken (an `Rc` clone): the children's setups, renders and
    // effects run within, and one that panics leaves it in place.
    let raw = with_tree(|t| t.get(id).and_then(|i| i.raw.clone()));
    let Some(raw) = raw else {
        return Element::Empty;
    };
    let before: Children = with_tree(|t| t.get(id).map(|i| i.children.clone()).unwrap_or_default());
    let mut seen = Children::with_capacity(before.len());
    // A component that is the root of this output is placed by this
    // instance's key, its own nested in it.
    let chain = with_tree(|t| t.get(id).map(|i| Chain::Root(i.key, i.at, i.place))).unwrap_or(Chain::Child(0));
    // Expanded again: a slot a setup's panic left empty mounts anew.
    cleared_setups(id);
    // An output that is a control node is a range: kept whole for a
    // parent that splices it (a row of a control node), and given to any
    // other in one implicit box.
    let (out, range) = match &raw {
        Element::Instance(c) if matches!(c.mount, Mount::Control(_)) => {
            let mut cause = crate::profile::Cause::UNKNOWN;
            let (ctl, range) = expand_control(id, c, 0, &before, &mut seen, &mut cause);
            published.mark(cause);
            let out = if splice {
                Element::Empty
            } else {
                let place = with_tree(|t| t.get(id).map(|i| (i.key, i.place, i.scope.id().owner_id(), i.slot)));
                let (key, at, owner, slot) = place.map_or((None, None, None, None), |(k, p, o, s)| (k, p, Some(o), s));
                boxed(ctl, &range, (key, at, slot), owner, cause)
            };
            (out, Some(range))
        }
        _ => {
            let mut range = None;
            let out = resolve_element(id, &raw, 0, chain, &before, &mut seen, (splice, &mut range, published))
                .unwrap_or_else(|| raw.clone());
            (out, range)
        }
    };
    // Those that left, the last placed first (the teardown order).
    each_to_completion(
        before
            .iter()
            .rev()
            .filter(|(slot, child)| seen.get(slot) != Some(*child)),
        |(_, child)| unmount(*child),
    );
    with_tree(|t| {
        // A child marked while its siblings resolved (an effect of a later
        // one's wrote what it read) is still due: the work below stays
        // marked, so the next pass reaches it (never cleared while one is).
        let pending = seen.values().any(|&c| t.get(c).is_some_and(|c| c.dirty || c.below));
        if let Some(i) = t.get_mut(id) {
            i.raw = Some(raw);
            i.children = seen;
            i.output = Some(out.clone());
            if i.control.is_none() {
                i.range = range;
            }
            i.below = pending;
        }
    });
    out
}

/// The range of control node `ctl` in one box, where no box takes it (the
/// window's root, a layer's content, a paragraph's inline): the same
/// box while the range and its place are the same, so layout patches it as
/// kept. The box takes the place of what it stands in for (`key`: the
/// owning instance's key, or the static slot or key of the layer it is the
/// content of), so its path is the one that root would have had.
fn boxed(
    ctl: Id,
    range: &Rc<[Element]>,
    (key, place, slot): (Option<ElementKey>, Option<u32>, Option<crate::layout::engine::Item>),
    owner: Option<crate::reactive::OwnerId>,
    cause: crate::profile::Cause,
) -> Element {
    let (key, place) = if control::suppressed(control::Suppress::Unplaced) {
        (None, None)
    } else {
        (key, place)
    };
    let cached = with_tree(|t| {
        t.get(ctl)
            .and_then(|i| i.boxed.as_ref())
            .filter(|(r, b)| {
                Rc::ptr_eq(r, range)
                    && b.common().map(|c| (c.component_key, c.place, c.slot)) == Some((key, place, slot))
            })
            .map(|(_, b)| b.clone())
    });
    if let Some(b) = cached {
        return b;
    }
    let mut b = crate::element::div().children(range.iter().cloned()).into_element();
    if let Some(c) = b.common_mut() {
        c.range_cause = cause;
        c.component_key = key;
        c.place = place;
        // The slot of the instance whose root it stands in for.
        c.slot = slot;
        if owner.is_some() {
            c.handlers.instance = owner;
        }
    }
    with_tree(|t| {
        if let Some(i) = t.get_mut(ctl) {
            i.boxed = Some((Rc::clone(range), b.clone()));
        }
    });
    b
}

/// What instance `id` gives a parent that splices: its range when its
/// output is a control node's, else its one output.
fn resolve_into(id: Id, out: &mut Vec<Element>, published: &mut crate::profile::Cause) {
    let one = resolve(id, true, published);
    match with_tree(|t| t.get(id).and_then(|i| i.range.clone())) {
        Some(range) if control::truncated(range.len()) => out.extend(range.iter().take(1).cloned()),
        Some(range) => out.extend(range.iter().cloned()),
        None => out.push(one),
    }
}

/// Where a component sits, for the key its output's root is placed by.
#[derive(Clone, Copy)]
enum Chain {
    /// Child `n` of a node.
    Child(usize),
    /// The root of an instance's output: that instance's key (the chain's
    /// so far), its outermost's place, and that one's static place beside
    /// a range when it is unkeyed there.
    Root(Option<ElementKey>, usize, Option<u32>),
}

impl Chain {
    /// The key a component keyed `own` placed here is placed by, its
    /// outermost's place, and that one's static place. Every component of
    /// a chain of roots adds its own: wrappers keyed 1 and 2 whose roots
    /// are each keyed 7 place them apart, as do unkeyed wrappers side by
    /// side, by their places.
    fn place(self, own: Option<ElementKey>) -> (Option<ElementKey>, usize, Option<u32>) {
        match (self, own) {
            (Self::Child(n), own) => (own, n, None),
            (Self::Root(outer, n, p), None) => (outer, n, p),
            (Self::Root(Some(outer), n, _), Some(own)) => {
                (Some(path_step(path_step(0x6e65_7374, outer), own)), n, None)
            }
            (Self::Root(None, n, _), Some(own)) => (
                Some(path_step(
                    path_step(0x0070_6c63, u64::try_from(n).unwrap_or(u64::MAX)),
                    own,
                )),
                n,
                None,
            ),
        }
    }
}

fn path_step(path: u64, step: u64) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut h);
    step.hash(&mut h);
    h.finish()
}

/// `raw` (an instance's own output) with every placeholder replaced by its
/// instance's output, or `None` when `raw` holds no placeholder. What holds
/// none is shared, not copied: only the boxes on the way to a placeholder
/// are new. In `raw` they stay placeholders, with their mounts consumed.
fn resolve_element(
    parent: Id,
    raw: &Element,
    path: u64,
    chain: Chain,
    before: &Children,
    seen: &mut Children,
    (splice, range, published): (bool, &mut Option<Rc<[Element]>>, &mut crate::profile::Cause),
) -> Option<Element> {
    match raw {
        // A control node where no box takes a range (a layer's content, a
        // paragraph's inline): its rows in one implicit box, all of them,
        // live and cold alike (ADR-0026, "Control nodes").
        // The box takes the place the chain gives (a component's key, a
        // static slot beside a range), else its position.
        Element::Instance(c) if matches!(c.mount, Mount::Control(_)) => {
            let mut cause = crate::profile::Cause::UNKNOWN;
            let (ctl, range) = expand_control(parent, c, path, before, seen, &mut cause);
            published.mark(cause);
            let (key, place) = match chain {
                Chain::Root(key, _, place) => (key, place),
                Chain::Child(_) => (None, None),
            };
            Some(boxed(
                ctl,
                &range,
                (key, place, root_slot(parent, path, chain)),
                None,
                cause,
            ))
        }
        Element::Instance(c) => {
            let slot = InstanceKey {
                path,
                type_id: c.type_id,
            };
            if seen.contains_key(&slot) {
                eprintln!(
                    "gui: two `{}` components share one key under one parent; the second is not shown",
                    c.name
                );
                return Some(Element::Empty);
            }
            // The placeholder its instance last met (its parent's render
            // reused it) passes nothing new; one whose instance left mounts
            // again.
            let child = match before.get(&slot) {
                Some(&child) => child,
                None => {
                    // A setup that panics in a turn leaves nothing of the
                    // instance it was making: torn down, its slot empty
                    // until its parent's output is expanded again. A cold
                    // frame leaves empty the slot the live one holds empty.
                    if opaque(parent, Fault::Setup(slot)) {
                        return Some(Element::Empty);
                    }
                    let Mount::Body(body) = &c.mount else { return None };
                    let made = crate::engine::attempt(|| mount_child(parent, slot, &**body, c));
                    let child = match made {
                        Ok(child) => child,
                        Err(failed) => {
                            // The application body owns the entire window. Root::failed
                            // tears down its partial mount and retries on the next turn.
                            if c.retry_window {
                                failed.go_on();
                            }
                            // Outside a turn, on to the caller first: the
                            // root's teardown reaches the half-made one
                            // through its parent.
                            contain(failed, parent, Fault::Setup(slot));
                            let half = with_tree(|t| t.get_mut(parent).and_then(|p| p.children.remove(&slot)));
                            if let Some(half) = half {
                                unmount(half);
                            }
                            return Some(Element::Empty);
                        }
                    };
                    with_tree(|t| {
                        if let Some(i) = t.get_mut(child) {
                            i.met = Rc::downgrade(c);
                        }
                    });
                    child
                }
            };
            seen.insert(slot, child);
            let (key, at, place) = chain.place(c.key);
            // Its root's slot: the instance's whose root it is, else its own.
            let slot_of = root_slot(parent, path, chain).or(c.slot);
            with_tree(|t| {
                if let Some(i) = t.get_mut(child)
                    && (i.key, i.at, i.place, i.slot) != (key, at, place, slot_of)
                {
                    i.key = key;
                    i.at = at;
                    i.place = place;
                    i.slot = slot_of;
                    // Kept, its place changed: its root marked again from
                    // the chain as it is now, and its output expanded
                    // again (a root component of its takes the new chain),
                    // with no render.
                    if let Some(raw) = i.raw.take() {
                        let owner = i.scope.id().owner_id();
                        i.raw = Some(mark_root(&mut i.marked, raw, (key, place, slot_of), owner));
                        i.below = true;
                    }
                }
            });
            apply_marks();
            let out = resolve(child, splice, published);
            *range = with_tree(|t| t.get(child).and_then(|i| i.range.clone()));
            Some(out)
        }
        // A box's children and a paragraph's atomic inlines alike.
        // A control node among a box's children gives its rows in its
        // place, with no box of its own (ADR-0026). A paragraph's atomic
        // inlines stand on its content's object marks, one each: there it
        // gives one.
        Element::Div(_) | Element::Text(_) => {
            let all = raw.kids()?;
            let splices = matches!(raw, Element::Div(_));
            let mut cause = crate::profile::Cause::UNKNOWN;
            let mut kids: Option<Vec<Element>> = None;
            let copied = |i: usize| {
                let mut v = Vec::with_capacity(all.len());
                v.extend(all.iter().take(i).cloned());
                v
            };
            // Beside a range, an unkeyed component's root is placed by its
            // static place, as [`mark_statics`] places the other nodes.
            let ranged = splices && all.iter().any(|kid| matches!(kid, Element::Instance(_)));
            for (i, rc) in all.iter().enumerate() {
                let at = path_step(path, child_step(rc, i));
                if let Element::Instance(c) = rc
                    && matches!(c.mount, Mount::Control(_))
                    && splices
                {
                    let (_, range) = expand_control(parent, c, at, before, seen, &mut cause);
                    kids.get_or_insert_with(|| copied(i)).extend(range.iter().cloned());
                    continue;
                }
                let chain = match rc {
                    Element::Instance(c) if ranged && c.key.is_none() => Chain::Root(None, i, u32::try_from(i).ok()),
                    // A layer whose content is a range: its box is placed
                    // by the layer's static slot.
                    Element::Deferred(d) if ranged && is_control(&d.child) => {
                        Chain::Root(None, i, u32::try_from(i).ok())
                    }
                    _ => Chain::Child(i),
                };
                let mut range = None;
                match resolve_element(parent, rc, at, chain, before, seen, (splices, &mut range, &mut cause)) {
                    Some(_) if splices && range.is_some() => {
                        if let Some(rows) = range {
                            kids.get_or_insert_with(|| copied(i)).extend(rows.iter().cloned());
                        }
                    }
                    Some(new) => kids.get_or_insert_with(|| copied(i)).push(new),
                    None => {
                        if let Some(kids) = kids.as_mut() {
                            kids.push(rc.clone());
                        }
                    }
                }
            }
            kids.map(|kids| {
                let mut element = raw.with_kids(kids);
                if cause != crate::profile::Cause::UNKNOWN {
                    published.mark(cause);
                    if let Some(common) = element.common_mut() {
                        common.range_cause = cause;
                    }
                }
                element
            })
        }
        // A layer adds no step: what moves between its place in the flow and
        // a floating layer keeps its instances (Vue's `Teleport`).
        Element::Deferred(r) => resolve_element(
            parent,
            &r.child,
            path,
            chain,
            before,
            seen,
            (false, &mut None, published),
        )
        .map(|child| {
            Element::Deferred(Rc::new(crate::element::Deferred {
                positioning: r.positioning,
                bound: r.bound.clone(),
                placed: r.placed,
                anchor: r.anchor,
                tab_after: r.tab_after.clone(),
                child,
            }))
        }),
        _ => None,
    }
}

/// The range of the control node `c` places at `path` under `parent`: its
/// instance made on first sight (a scope under the parent's, its source
/// tracked by its own node), given the newer description when a parent on
/// the old path rendered again, and resolved ([`control::resolve_control`]).
fn expand_control(
    parent: Id,
    c: &Rc<ComponentElement>,
    path: u64,
    before: &Children,
    seen: &mut Children,
    published: &mut crate::profile::Cause,
) -> (Id, Rc<[Element]>) {
    let none = || {
        (
            Id {
                slot: usize::MAX,
                generation: 0,
            },
            Rc::from(Vec::new()),
        )
    };
    let Mount::Control(desc) = &c.mount else {
        return none();
    };
    let slot = InstanceKey {
        path,
        type_id: c.type_id,
    };
    if seen.contains_key(&slot) {
        eprintln!(
            "gui: two `{}` nodes share one key under one parent; the second is not shown",
            c.name
        );
        return none();
    }
    let child = match before.get(&slot) {
        Some(&child) => child,
        None => {
            let at = mount_site_as(Some(parent), c.site);
            // Its scope's node, as all it makes, is stamped with its site.
            let _here = crate::profile::wire::enter(at.0, at.1);
            let scope = with_tree(|t| t.get(parent).map(|p| p.scope));
            let scope = scope.map_or_else(Scope::detached, |s| s.run(Scope::new));
            let child = create(Some((parent, slot.path, slot.path)), scope, c.name, true, at);
            // D037: what its rows make is controlled (their effects wait
            // while its commit is pending), and a write to its source
            // means a commit is pending.
            scope.control();
            let modifier = output_modifier(parent, c);
            with_tree(|t| {
                if let Some(i) = t.get_mut(child) {
                    if let Some(node) = i.node {
                        node.structure(scope);
                    }
                    i.fallthrough = modifier;
                    i.control = Some(desc.fresh());
                    i.met = Rc::downgrade(c);
                }
                if let Some(p) = t.get_mut(parent) {
                    p.children.insert(slot, child);
                }
            });
            child
        }
    };
    seen.insert(slot, child);
    apply_marks();
    (child, control::resolve_control(child, published))
}

fn is_control(el: &Element) -> bool {
    matches!(el, Element::Instance(c) if matches!(c.mount, Mount::Control(_)))
}

/// Whether `el` holds a control node, not looking into components (each
/// marks its own output).
fn holds_control(el: &Element) -> bool {
    match el {
        Element::Deferred(d) => holds_control(&d.child),
        other => other
            .kids()
            .is_some_and(|k| k.iter().any(|k| matches!(k, Element::Instance(_)) || holds_control(k))),
    }
}

/// `raw` with each unkeyed node beside a range in a box placed by its
/// static place among its parent's elements
/// ([`crate::element::Common::place`], ADR-0026,
/// "the node's static child position"): the place it had before any
/// range, so a range added, a branch opened or rows inserted before it
/// leave its path, and with it its node id, as they were. Done once per render, so the marked nodes are the
/// same between renders. What holds no control node is not copied.
fn mark_statics(mut raw: Element) -> Element {
    if !holds_control(&raw) {
        return raw;
    }
    if let Element::Deferred(d) = &mut raw {
        let d = Rc::make_mut(d);
        d.child = mark_statics(std::mem::take(&mut d.child));
        return raw;
    }
    let ranged = matches!(raw, Element::Div(_))
        && raw
            .kids()
            .is_some_and(|k| k.iter().any(|kid| matches!(kid, Element::Instance(_))));
    if let Some(kids) = raw.kids_mut() {
        for (i, kid) in kids.iter_mut().enumerate() {
            if ranged {
                let place = u32::try_from(i).ok();
                let unkeyed =
                    |c: &crate::element::Common| c.key.is_none() && c.component_key.is_none() && c.place != place;
                if let Element::Deferred(d) = &mut *kid {
                    if d.child.common().is_some_and(unkeyed)
                        && let Some(c) = Rc::make_mut(d).child.common_mut()
                    {
                        c.place = place;
                    }
                } else if kid.common().is_some_and(unkeyed)
                    && let Some(c) = kid.common_mut()
                {
                    c.place = place;
                }
            }
            *kid = mark_statics(std::mem::take(kid));
        }
    }
    raw
}

/// Instance's render output `raw`, its root marked ([`marked`]) where it
/// is not yet: written in place when the output is its own; copied when
/// shared (a cached output), the copy kept in `cache`, so the same output
/// given again is the same marked node.
fn mark_root(
    cache: &mut Option<(Element, Element)>,
    raw: Element,
    mark: RootMark,
    owner: crate::reactive::OwnerId,
) -> Element {
    if !unmarked(&raw, mark, owner) {
        return raw;
    }
    if !raw.is_shared() {
        *cache = None;
        return marked(raw, mark, owner);
    }
    if let Some((from, to)) = cache.as_ref()
        && from.ptr_eq(&raw)
        && !unmarked(to, mark, owner)
    {
        return to.clone();
    }
    let to = marked(raw.clone(), mark, owner);
    *cache = Some((raw, to.clone()));
    to
}

/// What an instance's output's root is marked with: the key and the
/// static place it is placed by, and the slot a typed parent gave the
/// instance (ADR-0027).
type RootMark = (Option<ElementKey>, Option<u32>, Option<crate::layout::engine::Item>);

/// The slot of `parent`'s instance when what sits at `path` under it, in
/// `chain`, is its output's root (a component, or a control node's box,
/// with no box of its own between them).
fn root_slot(parent: Id, path: u64, chain: Chain) -> Option<crate::layout::engine::Item> {
    if path != 0 || !matches!(chain, Chain::Root(..)) {
        return None;
    }
    with_tree(|t| t.get(parent).and_then(|i| i.slot))
}

/// Whether `raw`'s root (through a layer around it) lacks the mark
/// [`marked`] writes.
fn unmarked(raw: &Element, mark @ (key, place, slot): RootMark, owner: crate::reactive::OwnerId) -> bool {
    match raw {
        // A component at the root marks its own, placed by this key.
        Element::Instance(_) => false,
        Element::Deferred(d) => unmarked(&d.child, mark, owner),
        other => other.common().is_some_and(|c| {
            c.component_key != key
                || c.place != place
                || slot.is_some_and(|s| c.slot != Some(s))
                || c.handlers.instance != Some(owner)
        }),
    }
}

/// An instance's render output `raw` with its root (through a layer around
/// it) marked: placed by the instance's key when it is keyed (its own
/// path segment, [`crate::geometry::PathSeg::Component`]: the root keeps
/// its path as keyed siblings are reordered, as React keeps a keyed
/// component's DOM, and shares it with no sibling), and made by the
/// instance (`owner`, its scope): what tells a node it made from one
/// another instance made at its path.
fn marked(mut raw: Element, mark @ (key, place, slot): RootMark, owner: crate::reactive::OwnerId) -> Element {
    if let Element::Deferred(d) = &raw {
        return Element::Deferred(Rc::new(crate::element::Deferred {
            positioning: d.positioning,
            bound: d.bound.clone(),
            placed: d.placed,
            anchor: d.anchor,
            tab_after: d.tab_after.clone(),
            child: marked(d.child.clone(), mark, owner),
        }));
    }
    if let Some(c) = raw.common_mut() {
        c.component_key = key;
        c.place = place;
        // A slot given to the instance; with none, the root keeps the one
        // its render gave it (a row's view under a typed parent).
        if slot.is_some() {
            c.slot = slot;
        }
        c.handlers.instance = Some(owner);
    }
    raw
}

/// A parent forwards its modifier only through its direct output. Once a
/// box or a layer intervenes its children have their own style boundary.
fn output_modifier(parent: Id, c: &Rc<ComponentElement>) -> Option<Fallthrough> {
    let outer = with_tree(|t| {
        let instance = t.get(parent)?;
        match instance.raw.as_ref()? {
            Element::Instance(root) if Rc::ptr_eq(root, c) => instance.fallthrough.clone(),
            _ => None,
        }
    });
    match (c.fallthrough.clone(), outer) {
        (Some(inner), Some(outer)) => Some(Rc::new(move |s| outer(inner(s)))),
        (inner, outer) => inner.or(outer),
    }
}

/// A child's step in a path: its key when it has one, else its position.
fn child_step(el: &Element, index: usize) -> u64 {
    if el.common().is_some_and(|common| common.span.is_some()) {
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        el.seg(index).hash(&mut hash);
        return hash.finish();
    }
    let key = match el {
        Element::Instance(c) => c.key,
        // A layer is its content's place: keyed as its content is.
        Element::Deferred(d) => return child_step(&d.child, index),
        other => other.common().and_then(|c| c.key),
    };
    key.map_or(u64::try_from(index).unwrap_or(u64::MAX), |k| path_step(0x006b_6579, k))
}

/// Names of the child and row setups entered since the last frame report.
pub(crate) fn take_setups() -> Vec<&'static str> {
    SETUPS.with(|names| std::mem::take(&mut *names.borrow_mut()))
}

/// Run the hooks due after the frame was laid out; whether there were any.
/// In a fork, none runs: a hook is a caller's closure, writing what it
/// captured, which no rollback puts back (ADR-0028, rule 5). The fork's
/// own hooks go with it (`POST` is Fresh).
pub fn run_post() -> bool {
    if crate::engine::forking() {
        return false;
    }
    // A hook that runs the hooks runs none: the ones this run has yet to
    // reach are its own, in order, and the next never runs inside the one
    // before (Codex K4g r2 2). They stay in the queue meanwhile, where a
    // window's close finds them. What is queued meanwhile waits for the
    // next run.
    if POST_RUNNING.with(Cell::get) {
        return false;
    }
    // The hooks queued before this run: one by one, each taken from the
    // queue as it runs, so what one of them does to the queue holds for
    // the rest. A window it closes cancels that window's hooks still
    // queued ([`cancel_hooks`]) in its own close turn, never to be dropped
    // in another's (CLIP P1). What they queue waits for the next run.
    // Held entries at the front, still held as the hold epoch has not
    // moved, are passed by without asking (ADR-0036; class 13).
    let (skip, last) = POST.with(|p| {
        let p = p.borrow();
        let skip = post_held(p.len());
        (skip, p.back().map(|(at, _)| *at).filter(|_| skip < p.len()))
    });
    let Some(last) = last else {
        return false;
    };
    /// The run under way ([`POST_RUNNING`]), ended however it ends.
    struct Running;
    impl Drop for Running {
        fn drop(&mut self) {
            POST_RUNNING.try_with(|r| r.set(false)).ok();
        }
    }
    POST_RUNNING.with(|r| r.set(true));
    let _running = Running;
    // Every one runs, though one panics: the first panic goes on once all
    // have; inside a turn, to its arbiter as it is caught
    // (`engine::Gather`).
    let mut all = crate::engine::Gather::new();
    let mut any = false;
    // Work the gate holds (its owner leaves, or is under a control node
    // whose commit is pending; ADR-0036): neither run nor dropped; it
    // waits at its place, asked again at each run, until its owner is
    // released (it runs then, in place order across every owner released)
    // or gone (dropped).
    let mut held: Vec<(u64, PostHook)> = POST.with(|p| p.borrow_mut().drain(..skip).collect());
    loop {
        let next = POST.with(|p| {
            let mut p = p.borrow_mut();
            // By place, not count: one cancelled meanwhile leaves no gap
            // a later hook could fill (2^64 places: never wrapped).
            if p.front().is_some_and(|(at, _)| *at <= last) {
                p.pop_front()
            } else {
                None
            }
        });
        let Some((at, f)) = next else { break };
        // In the window it was queued in, whichever window's layout runs
        // the hooks (ADR-0015); never once that window closed. Its owner
        // disposed since it was queued (its instance unmounted): dropped.
        match all.run(|| f.call_once(|f| f()).err()) {
            Some(Some(f)) => held.push((at, f)),
            Some(None) | None => any = true,
        }
    }
    // Back at the front, in their order: each queued before anything this
    // run queued.
    let n = held.len();
    if !held.is_empty() {
        POST.with(|p| {
            let mut p = p.borrow_mut();
            for hook in held.into_iter().rev() {
                p.push_front(hook);
            }
        });
    }
    POST_HELD.set((crate::reactive::hold_epoch(), n));
    all.finish();
    any
}

/// The release at thaw of K4d r1 (injected: `GateFault::ReleaseAtThaw`):
/// work held for owners no longer held lets go of its owner and moves to
/// the back of the queue, in this thaw's order, so nothing asks again.
#[cfg(debug_assertions)]
pub(crate) fn release_at_thaw() {
    let queued = POST.with(|p| std::mem::take(&mut *p.borrow_mut()));
    POST_HELD.set((0, 0));
    // K4d r1 asked nothing of the commit under way: what is no longer
    // frozen goes, pending or not.
    let (mut freed, kept): (Vec<_>, Vec<_>) = queued.into_iter().partition(|(_, f)| {
        f.owner().is_some() && !matches!(f.hold(), Some(crate::engine::Hold::Frozen | crate::engine::Hold::Gone))
    });
    POST.with(|p| *p.borrow_mut() = kept.into_iter().collect());
    for (_, f) in &mut freed {
        f.forget_owner();
    }
    queue_post(freed.into_iter().map(|(_, f)| f));
}

/// How much work the gate holds now (tests): queued posts it holds (mail,
/// a port's, hooks after layout) and the runtime's held runs.
#[cfg(test)]
pub(crate) fn held_work() -> usize {
    let posts = POST.with(|p| p.borrow().iter().filter(|(_, f)| f.hold().is_some()).count());
    posts.saturating_add(crate::reactive::held_len())
}

/// `window` closes: the hooks queued in it are cancelled (ADR-0015, the
/// close order), dropped once out of the queue, each under a catch, in its
/// close turn. How many were.
pub(crate) fn cancel_hooks(window: &crate::focus::FocusRoot) -> usize {
    let gone: Vec<PostHook> = POST
        .try_with(|p| {
            p.try_borrow_mut()
                .map(|mut p| {
                    let (gone, kept): (std::collections::VecDeque<_>, _) =
                        std::mem::take(&mut *p).into_iter().partition(|(_, f)| f.is_of(window));
                    *p = kept;
                    POST_HELD.try_with(|h| h.set((0, 0))).ok();
                    gone.into_iter().map(|(_, hook)| hook).collect()
                })
                .unwrap_or_default()
        })
        .unwrap_or_default();
    let n = gone.len();
    for hook in gone {
        crate::engine::contained(move || drop(hook));
    }
    n
}

fn current() -> Option<Id> {
    with_tree(|t| t.current.last().copied())
}

pub(crate) fn current_name() -> &'static str {
    with_tree(|t| {
        t.current
            .last()
            .and_then(|id| t.get(*id))
            .map_or("paragraph", |i| i.name)
    })
}

/// What a handler made now runs in ([`crate::Div::on_click`] and the
/// rest): the component instance rendering now, by its scope, which lives
/// as long as it does (not the render's own scope, which a later render
/// replaces); else what owns what is made now.
pub(crate) fn handler_owner() -> Option<crate::reactive::OwnerId> {
    current()
        .and_then(|id| with_tree(|t| t.get(id).map(|i| i.scope.id().owner_id())))
        .or_else(crate::reactive::owner)
}

/// Run `f` once, after the next layout pass (Vue's `nextTick`): what it
/// writes shows in the same frame. For code that needs what is on screen,
/// such as a menu that opens on its first item ([`crate::Members`]).
/// Owned by what runs now (the instance rendering, or the owner a handler
/// runs in): if that is disposed before the layout, `f` never runs. Called
/// with no owner, it is a bug (a debug build panics) and `f` never runs.
pub fn after_layout(f: impl FnOnce() + 'static) {
    // Refused (D083): a no-op, `f` dropped here.
    if let crate::engine::Admission::Refuse = crate::engine::admit() {
        drop(f);
        return;
    }
    match Owner::current() {
        Some(owner) => owner.after_layout(f),
        None => debug_assert!(false, "gui: `after_layout` outside any owner never runs"),
    }
}

/// What code runs in now, kept to queue work for it from code that runs
/// outside it (a part's unmounting, telling the whole it belongs to): the
/// instance rendering, or the owner a handler runs in. The work runs only
/// while it is not disposed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Owner(crate::reactive::OwnerId);

impl Owner {
    /// What runs now's owner, if any ([`after_layout`]'s).
    #[must_use]
    pub fn current() -> Option<Self> {
        handler_owner().map(Self)
    }

    /// [`after_layout`], for this owner: `f` never runs if it is disposed
    /// before the layout.
    pub fn after_layout(self, f: impl FnOnce() + 'static) {
        queue_after_layout(crate::engine::Site::AfterLayout, Some(self), f);
    }
}

pub(crate) fn queue_after_layout(site: crate::engine::Site, owner: Option<Owner>, f: impl FnOnce() + 'static) {
    if let Some(admitted) = crate::engine::admit().admitted() {
        let owner = owner.map(|o| o.0);
        let f: Box<dyn FnOnce()> = if site == crate::engine::Site::Stage {
            Box::new(move || crate::reactive::run_owned(owner, f))
        } else {
            Box::new(f)
        };
        queue_post([crate::engine::Stored::owned(site, owner, f, admitted)]);
    }
}

/// Keep `work` (a mail delivery or a port post whose owner the gate holds)
/// in [`POST`], at the next place: it runs from [`run_post`] once its owner
/// is released, in place order with the hooks after layout and the other
/// held work, or is dropped once its owner is gone (ADR-0036).
pub(crate) fn hold_post(work: PostHook) {
    queue_post([work]);
}

/// Queue `hooks` in [`POST`], each after all queued before it.
fn queue_post(hooks: impl IntoIterator<Item = PostHook>) {
    POST.with(|p| {
        let mut p = p.borrow_mut();
        for hook in hooks {
            let at = POST_NEXT.with(|n| {
                let at = n.get();
                n.set(at.wrapping_add(1));
                at
            });
            p.push_back((at, hook));
        }
    });
}

/// Run `f` after this instance's first frame is laid out.
pub fn on_mounted(f: impl FnOnce() + 'static) {
    // Refused (D083): kept by no instance, dropped here.
    if let crate::engine::Admission::Refuse = crate::engine::admit() {
        drop(f);
        return;
    }
    match current() {
        Some(id) => with_tree(|t| {
            if let Some(i) = t.get_mut(id) {
                i.mounted.push(Box::new(f));
            }
        }),
        None => eprintln!("gui: `on_mounted` outside a component's setup never runs"),
    }
}

/// Run `f` when this instance unmounts.
#[track_caller]
pub fn on_unmounted(f: impl FnOnce() + 'static) {
    crate::reactive::on_cleanup(f);
}

/// Make `value` what [`use_context`] of its type returns in this instance and
/// below it; outside any instance, everywhere.
pub fn provide<T: 'static>(value: T) {
    #[cfg(debug_assertions)]
    crate::engine::no_component_context();
    let value: Rc<dyn Any> = Rc::new(value);
    let Some(id) = current() else {
        GLOBAL.with_borrow_mut(|g| {
            g.insert(TypeId::of::<T>(), crate::engine::AppHandle::new(value));
        });
        return;
    };
    with_tree(|t| {
        if let Some(i) = t.get_mut(id) {
            Rc::make_mut(&mut i.context).0.insert(TypeId::of::<T>(), value);
        }
    });
}

crate::engine::engine_local! {
    /// What [`provide`] gave outside any instance: app objects by handle
    /// (ADR-0034 S7, "What a check isolates").
    [Fork(log)] static GLOBAL: RefCell<crate::engine::ForkMap<TypeId, crate::engine::AppHandle<dyn Any>>> = RefCell::default();
}

/// The nearest value provided for `T` above this instance (or globally).
#[must_use]
pub fn use_context<T: Clone + 'static>() -> Option<T> {
    #[cfg(debug_assertions)]
    crate::engine::no_component_context();
    let key = TypeId::of::<T>();
    let local = current().and_then(|id| with_tree(|t| t.get(id).and_then(|i| i.context.0.get(&key).cloned())));
    let any = local.or_else(|| GLOBAL.with_borrow(|g| g.get(&key).map(crate::engine::AppHandle::rc)))?;
    any.downcast_ref::<T>().cloned()
}

/// One instance as the devtools show it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct InstanceInfo {
    /// Component name shown in the inspection tree.
    pub name: &'static str,
    /// Nesting depth relative to the inspected root.
    pub depth: u32,
    /// The source dependencies of a structure control in this instance.
    pub reads: Vec<SignalRef>,
}

/// Every live instance, in slab order.
#[must_use]
pub fn instances() -> Vec<InstanceInfo> {
    with_tree(|t| {
        t.slab
            .iter()
            .flatten()
            .map(|i| InstanceInfo {
                name: i.name,
                depth: i.depth,
                reads: i.node.map(RenderNode::deps).unwrap_or_default(),
            })
            .collect()
    })
}

#[cfg(test)]
pub(crate) mod tests;

#[cfg(test)]
mod slice_tests;

/// D220: a callback compares by identity (issue 288).
#[cfg(test)]
mod callback_identity {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::*;
    use crate::reactive::{Computed, Effect, Scope, Signal};

    fn bump(c: &Cell<u32>) {
        c.set(c.get().saturating_add(1));
    }

    /// Counts the live runs only: a cold frame (`GUI_COLD_CHECK=1`) runs its
    /// own copies of the computeds and bindings.
    fn bump_live(c: &Cell<u32>) {
        if !crate::engine::is_cold() {
            bump(c);
        }
    }

    #[test]
    fn a_clone_is_equal_and_two_new_callbacks_are_not() {
        let a: Callback<u8, u8> = Callback::new(|x| x);
        let b: Callback<u8, u8> = Callback::new(|x| x);
        assert!(a == a.clone(), "a clone is the same handler");
        assert!(a != b, "two handlers made apart differ, even with the same code");
    }

    /// A signal holding a callback hears a new handler and keeps a clone.
    #[test]
    fn a_signal_of_a_callback_notifies_for_a_new_handler_only() {
        Scope::detached().run(|| {
            let a: Callback<(), u32> = Callback::new(|()| 1);
            let b: Callback<(), u32> = Callback::new(|()| 2);
            let slot = Signal::new(Some(a.clone()));
            let runs = Rc::new(Cell::new(0_u32));
            let got = Rc::new(Cell::new(0_u32));
            let (r, g) = (Rc::clone(&runs), Rc::clone(&got));
            let _effect = Effect::new(move || {
                bump(&r);
                g.set(slot.with(|c| c.as_ref().and_then(|c| c.call(()))).unwrap_or(0));
            });
            assert_eq!((runs.get(), got.get()), (1, 1));
            slot.set(Some(a));
            assert_eq!(runs.get(), 1, "a clone of the handler it holds changes nothing");
            slot.set(Some(b));
            assert_eq!((runs.get(), got.get()), (2, 2), "the new handler is heard and called");
        });
    }

    /// Issue 288: a Computed over props whose only change is the handler
    /// hands its reader the new one. Plain and under `GUI_COLD_CHECK=1`.
    #[test]
    fn a_computed_over_props_calls_the_handler_the_owner_gives_now() {
        type Props = (u8, Callback<()>);
        let called = Rc::new(Cell::new(0_u32));
        let handler = |n: u32| {
            let called = Rc::clone(&called);
            Callback::new(move |()| called.set(n))
        };
        let props: Signal<Props> = Signal::new((0, handler(1)));
        let held: Rc<Cell<Option<Computed<Props>>>> = Rc::default();
        let h = Rc::clone(&held);
        let mut s = crate::Scenario::measuring(
            move || {
                let h = Rc::clone(&h);
                once::component(move || {
                    let data = Computed::new(move || props.get());
                    h.set(Some(data));
                    crate::element::div().child(crate::text_bound(move || format!("at {}", data.with(|d| d.0))))
                })
            },
            200,
            100,
            1.0,
        )
        .unwrap_or_else(|e| panic!("scenario: {e:?}"));
        // The component's handler, called as its click would call it.
        let press = || {
            if let Some(data) = held.get() {
                let _ = data.with_untracked(|d| d.1.call(()));
            }
        };
        s.frame("mount").unwrap_or_else(|e| panic!("mount: {e:?}"));
        press();
        assert_eq!(called.get(), 1);
        s.act("new handler", || props.set((0, handler(2))));
        s.frame("swapped").unwrap_or_else(|e| panic!("swapped: {e:?}"));
        press();
        assert_eq!(called.get(), 2, "the reader calls the handler the owner gives now");
    }

    /// At rest, and when the owner passes the same handler again (a
    /// clone), nothing runs again: no setup, no recompute, no binding.
    #[test]
    fn the_same_handler_again_runs_nothing() {
        let handler: Callback<()> = Callback::new(|()| ());
        let props: Signal<(u8, Callback<()>)> = Signal::new((0, handler.clone()));
        let setups = Rc::new(Cell::new(0_u32));
        let computes = Rc::new(Cell::new(0_u32));
        let binds = Rc::new(Cell::new(0_u32));
        let (su, co, bi) = (Rc::clone(&setups), Rc::clone(&computes), Rc::clone(&binds));
        let mut s = crate::Scenario::measuring(
            move || {
                let (su, co, bi) = (Rc::clone(&su), Rc::clone(&co), Rc::clone(&bi));
                once::component(move || {
                    bump_live(&su);
                    let co = Rc::clone(&co);
                    let data = Computed::new(move || {
                        bump_live(&co);
                        props.get()
                    });
                    let bi = Rc::clone(&bi);
                    crate::element::div().child(crate::text_bound(move || {
                        bump_live(&bi);
                        format!("at {}", data.with(|d| d.0))
                    }))
                })
            },
            200,
            100,
            1.0,
        )
        .unwrap_or_else(|e| panic!("scenario: {e:?}"));
        let frame = |s: &mut crate::Scenario, name: &str| {
            s.frame(name).unwrap_or_else(|e| panic!("{name}: {e:?}"));
        };
        frame(&mut s, "mount");
        let mounted = (setups.get(), computes.get(), binds.get());
        assert_eq!(mounted.0, 1);
        assert!(mounted.1 >= 1 && mounted.2 >= 1, "mounted: {mounted:?}");
        frame(&mut s, "rest 1");
        frame(&mut s, "rest 2");
        assert_eq!(
            (setups.get(), computes.get(), binds.get()),
            mounted,
            "nothing runs at rest"
        );
        s.act("same handler", || props.set((0, handler.clone())));
        frame(&mut s, "same handler");
        assert_eq!(
            (setups.get(), computes.get(), binds.get()),
            mounted,
            "the same handler again is no change"
        );
        s.act("new handler", || props.set((0, Callback::new(|()| ()))));
        frame(&mut s, "new handler");
        assert!(s.locate("at 0").is_ok());
        assert_eq!(setups.get(), 1, "a new handler sets nothing up again");
        assert_eq!(
            (computes.get(), binds.get()),
            (mounted.1.saturating_add(1), mounted.2.saturating_add(1)),
            "a new handler recomputes and rebinds once"
        );
    }

    /// An effect that reads a callback and writes a new one each run (a
    /// loop the old always-equal rule hid) is stopped at the recursion
    /// limit, reported by its place, and the engine goes on.
    #[test]
    fn a_feedback_loop_through_new_callbacks_stops_and_the_engine_goes_on() {
        Scope::detached().run(|| {
            // Two effects, each passing a new handler to the other.
            let ping: Signal<Callback<()>> = Signal::new(Callback::new(|()| ()));
            let pong: Signal<Callback<()>> = Signal::new(Callback::new(|()| ()));
            let runs = Rc::new(Cell::new(0_u32));
            let r = Rc::clone(&runs);
            let _there = Effect::new(move || {
                bump(&r);
                let _ = ping.with(|c| c.call(()));
                pong.set(Callback::new(|()| ()));
            });
            let _back = Effect::new(move || {
                let _ = pong.with(|c| c.call(()));
                ping.set(Callback::new(|()| ()));
            });
            let made = runs.get();
            ping.set(Callback::new(|()| ()));
            let ran = runs.get().saturating_sub(made);
            eprintln!("runs: {made} as they were made, {ran} for the write");
            assert!((100..=103).contains(&made), "stopped as they were made: ran {made}");
            assert!((99..=103).contains(&ran), "stopped at the write: ran {ran}");
            let other = Signal::new(0_u8);
            let seen = Rc::new(Cell::new(0_u8));
            let s = Rc::clone(&seen);
            let _fine = Effect::new(move || s.set(other.get()));
            other.set(3);
            assert_eq!(seen.get(), 3, "other effects still run");
        });
    }
}
