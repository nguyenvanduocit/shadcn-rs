//! `Computed<T>`: a value derived from others, lazy and cached.

use std::cell::RefCell;
use std::fmt;
use std::marker::PhantomData;
use std::panic::Location;
use std::rc::Rc;

use super::runtime::{self, Kind, NodeId, Update, flag};

/// A value computed from signals and other computeds. It computes when read
/// and is cached until something it read changes; a recomputation that gives
/// an equal value does not wake its readers. With no reader left it lets go
/// of what it read, and computes again when next read.
pub struct Computed<T> {
    id: NodeId,
    created_at: &'static Location<'static>,
    ty: PhantomData<fn() -> T>,
}

impl<T> Clone for Computed<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Computed<T> {}

impl<T> PartialEq for Computed<T> {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl<T> Eq for Computed<T> {}

impl<T> fmt::Debug for Computed<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Computed(made at {})", self.created_at)
    }
}

type Cell<T> = RefCell<Option<T>>;

/// Subscribes the running reader to computed `.0` if computing it panics:
/// the reader still hears what changes it next (Vue 3.6's
/// `ComputedRefImpl.value`, which links in its `catch`), so one that caught
/// the panic, or panicked with it, runs again once the computed can.
/// Does nothing when dropped on return.
/// Only the node this handle names, live: a disposed handle's panic follows
/// nothing, or it would follow whatever reuses the slot (EPHYRA-FIX r2,
/// decision B).
struct FollowOnPanic(NodeId);

impl Drop for FollowOnPanic {
    fn drop(&mut self) {
        if std::thread::panicking() {
            let id = self.0;
            runtime::try_with(|rt| {
                if rt.live(id).is_some() {
                    rt.track(id.index);
                }
            });
        }
    }
}

impl<T: PartialEq + 'static> Computed<T> {
    /// Derive a cached value from the signals read by the supplied function.
    #[track_caller]
    pub fn new(f: impl Fn() -> T + 'static) -> Self {
        let created_at = Location::caller();
        let cell: Rc<Cell<T>> = Rc::new(RefCell::new(None));
        // Making a handle: the arena's own bookkeeping ([`crate::engine::allocating`]).
        let id = crate::engine::allocating(|| {
            runtime::with(|rt| {
                let id = rt.alloc(Kind::Computed, flag::NONE, created_at);
                if let Some(n) = rt.live_mut(id) {
                    n.value = Some(cell);
                }
                rt.adopt(id);
                id
            })
        });
        // The value is the node's, found as it computes: a cold frame's copy
        // of the node keeps its own ([`runtime::cold_owns`]).
        let update: Update = Rc::new(move || {
            let new = f();
            let Some(Ok(store)) =
                runtime::with(|rt| rt.live(id).and_then(|n| n.value.clone())).map(Rc::downcast::<Cell<T>>)
            else {
                runtime::disposed("computed", created_at);
            };
            let Ok(mut slot) = store.try_borrow_mut() else {
                runtime::misuse(&format!("the computed made at {created_at} read itself"));
            };
            // `T::eq` is app code run with the slot borrowed: a lend.
            if crate::engine::lend(|| slot.as_ref() == Some(&new)) {
                return false;
            }
            if runtime::cold_owns(id) {
                drop(slot);
                runtime::replace_value(id, Rc::new(RefCell::new(Some(new))));
                return true;
            }
            let old = slot.replace(new);
            drop(slot);
            drop(old);
            true
        });
        crate::engine::allocating(|| {
            runtime::with(|rt| {
                if let Some(n) = rt.live_mut(id) {
                    n.update = Some(update);
                }
            });
        });
        Self {
            id,
            created_at,
            ty: PhantomData,
        }
    }
}

impl<T: 'static> Computed<T> {
    /// Up to date, with the batch its computing holds open
    /// ([`runtime::refresh_computed`]): the caller drops it once it has
    /// linked the node. A Shared init reads none: [`runtime::with`] refuses
    /// it (ADR-0028, R4).
    fn fresh(&self) -> (Rc<Cell<T>>, Option<runtime::RunBatch>) {
        let i = self.id.index;
        if runtime::with(|rt| rt.live(self.id).is_none()) {
            runtime::disposed("computed", self.created_at);
        }
        let batch = runtime::refresh_computed(i);
        // Fetched once computed: computing may give the node a value of
        // its own (a cold frame's).
        let value = runtime::with(|rt| rt.live(self.id).and_then(|n| n.value.clone()));
        let Some(Ok(cell)) = value.map(Rc::downcast::<Cell<T>>) else {
            runtime::disposed("computed", self.created_at);
        };
        (cell, batch)
    }

    /// Borrow the value, subscribing the running reader.
    #[cfg_attr(debug_assertions, track_caller)]
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        let follow = FollowOnPanic(self.id);
        let (cell, batch) = self.fresh();
        drop(follow);
        #[cfg(debug_assertions)]
        let site = Location::caller();
        runtime::with(|rt| {
            rt.track(self.id.index);
            #[cfg(debug_assertions)]
            rt.capture(self.id, site);
        });
        // Linked: what its computing queued runs now, and reaches this
        // reader if it changes the node again.
        drop(batch);
        self.with_borrow(&cell, f)
    }

    /// Borrow this value without subscribing to it. Other reads made by `f` keep their context.
    pub fn with_untracked<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        let (cell, batch) = self.fresh();
        drop(batch);
        self.with_borrow(&cell, f)
    }

    fn with_borrow<R>(&self, cell: &Cell<T>, f: impl FnOnce(&T) -> R) -> R {
        let _batch = runtime::BatchGuard::new();
        let value = cell.try_borrow().ok();
        match value.as_deref() {
            // A lend to user code: no check opens inside it (ADR-0035, D4).
            Some(Some(v)) => crate::engine::lend(|| f(v)),
            _ => runtime::misuse(&format!(
                "the computed made at {} was read while it computes (it reads itself)",
                self.created_at
            )),
        }
    }

    /// The value, subscribing the running reader.
    #[cfg_attr(debug_assertions, track_caller)]
    pub fn get(&self) -> T
    where
        T: Clone,
    {
        self.with(T::clone)
    }

    /// The value without subscribing anything.
    pub fn get_untracked(&self) -> T
    where
        T: Clone,
    {
        super::untracked(|| self.get())
    }

    /// Whether its scope still lives.
    #[must_use]
    pub fn is_alive(&self) -> bool {
        runtime::with(|rt| rt.live(self.id).is_some())
    }

    /// Take it out of the graph now, before its scope ends.
    pub fn dispose(self) {
        runtime::with(|rt| rt.dispose(self.id));
        runtime::settle();
    }
}
