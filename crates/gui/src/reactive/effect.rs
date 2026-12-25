//! Effects, watchers and cleanups.

use std::cell::RefCell;
use std::panic::Location;
use std::rc::Rc;

use super::runtime::{self, Kind, NodeId, Run, flag};

/// Code that runs now and again whenever something it read changes. It
/// lives as long as the scope (or effect, or computed) running when it was
/// made; one made outside any lives until [`Effect::dispose`].
///
/// An effect made while another runs belongs to it: the owner runs first,
/// and disposes the effects of its last run before it runs again.
///
/// One that writes what it read does not run again for that write. It runs
/// for the next change after it. The computeds it read and changed compute
/// once as its run ends. ([`watch`] does run again.)
///
/// The effects its writes wake run once its run is over, its first run
/// included.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effect {
    id: NodeId,
    created_at: &'static Location<'static>,
}

impl Effect {
    /// Run the function under the current owner and subscribe it to the values it reads.
    #[track_caller]
    pub fn new(f: impl Fn() + 'static) -> Self {
        Self::make(Location::caller(), f, false)
    }

    /// [`Self::new`], and whether it runs again for its own writes, which
    /// holds from its first run on.
    fn make(created_at: &'static Location<'static>, f: impl Fn() + 'static, follows_own_writes: bool) -> Self {
        // A Shared init makes no effect, live or in a fork alike: its run
        // is code that reads state, and a fork never runs it, so allowed it
        // would differ between the two (ADR-0028, R4, F1 review 13).
        #[cfg(debug_assertions)]
        crate::engine::no_forked_read("an effect (its run reads state)");
        // It runs in the window current where it is made, as it runs as
        // its owner, whichever window's write wakes it (ADR-0015, the turn
        // rule).
        // Kept in its window ([`crate::engine::Stored`]): each run there,
        // in a turn, and none once that window closed.
        // Refused (D083: a closed window's own code after its close): it
        // never runs, in any window; `f` and what it captured go now, and
        // the handle names an effect already disposed.
        let Some(admitted) = crate::engine::admit().admitted() else {
            drop(f);
            return Self::refused(created_at);
        };
        // The runtime gates its runs by its own node (ADR-0036).
        let f = crate::engine::Stored::by_runtime(crate::engine::Site::Effect, f, admitted);
        let run: Run = Rc::new(move || {
            f.run(|f| f());
        });
        // The rest is not per `f` (GUI-MONO 2a, D264).
        Self::install(created_at, run, follows_own_writes)
    }

    /// The handle of an effect refused at once: made and disposed.
    fn refused(created_at: &'static Location<'static>) -> Self {
        let id = runtime::make_bare(Kind::Effect, flag::WATCHING, created_at);
        let effect = Self { id, created_at };
        effect.dispose();
        effect
    }

    /// An effect running `run`, owned like any, run now or once the
    /// running work lets it.
    fn install(created_at: &'static Location<'static>, run: Run, follows_own_writes: bool) -> Self {
        let owned = crate::reactive::has_owner();
        // Making a handle: the arena's own bookkeeping
        // ([`crate::engine::allocating`]); its run below is checked. Not a
        // closure per `f` (GUI-MONO, D269).
        let id = runtime::make_node(Kind::Effect, flag::WATCHING, created_at, None, Some(run));
        if follows_own_writes {
            runtime::follow_own_writes(id);
        }
        let effect = Self { id, created_at };
        // One no scope owns is its window's: disposed as it closes. With
        // none current it is the thread's own, which never closes.
        if !owned && let Some(window) = crate::focus::entered_window() {
            window.own_effect(effect);
        }
        runtime::first_run_or_defer(id);
        effect
    }

    /// Whether it still runs.
    #[must_use]
    pub fn is_alive(&self) -> bool {
        runtime::alive(self.id)
    }

    /// Where it was made.
    #[must_use]
    pub fn created_at(&self) -> &'static Location<'static> {
        self.created_at
    }

    /// Stop it: its cleanups run and what it owns is disposed.
    pub fn dispose(self) {
        runtime::with(|rt| rt.dispose(self.id));
        runtime::settle();
    }
}

/// Call `callback(new, old)` whenever `source` gives a value unequal to the
/// last. `source` is tracked, `callback` is not; it is not called for the
/// first value. A `callback` that writes what `source` reads is called again
/// if that changes its value. Returns the effect, owned like any.
#[track_caller]
pub fn watch<T: PartialEq + 'static>(
    source: impl Fn() -> T + 'static,
    callback: impl FnMut(&T, &T) + 'static,
) -> Effect {
    let last: RefCell<Option<Rc<T>>> = RefCell::new(None);
    let callback = RefCell::new(callback);
    let run = move || {
        let new = Rc::new(source());
        let old = last.borrow().clone();
        let changed = old.as_ref().is_some_and(|old| *old != new);
        // Before the callback, which may panic: the next call is told from
        // this value on. After the comparison, whose panic keeps the old one.
        *last.borrow_mut() = Some(Rc::clone(&new));
        if let Some(old) = &old
            && changed
        {
            // `untracked` as a guard, not a closure per pair (GUI-MONO 2a).
            let _untracked = runtime::OwnerGuard::enter(None, false);
            if let Ok(mut cb) = callback.try_borrow_mut() {
                cb(&new, old);
            }
        }
    };
    Effect::make(Location::caller(), run, true)
}

/// Run `f` before the running effect or computed runs again or is disposed,
/// or when the running scope is disposed. Cleanups run last first.
///
/// It runs in the window current where it was registered, in a turn
/// (ADR-0015): user code, reached through the gate. A window's own scopes
/// end, their cleanups run, as it closes and before it is gone; a cleanup
/// of a scope that outlived its window (a detached one a caller kept) is
/// cancelled with the window, never run in another.
#[track_caller]
pub fn on_cleanup(f: impl FnOnce() + 'static) {
    // Refused (D083): it would run in no window; dropped here.
    let Some(admitted) = crate::engine::admit().admitted() else {
        drop(f);
        return;
    };
    // A teardown: never held (ADR-0036).
    let f = crate::engine::Stored::by_runtime(crate::engine::Site::Cleanup, f, admitted);
    register(Location::caller(), move || {
        f.run_once(|f| f());
    });
}

/// [`on_cleanup`] for the engine's own bookkeeping (a timer cancelled, a
/// mailbox retired, a memo freed): no user code, run as the owner ends,
/// whatever window it was made in.
#[track_caller]
pub(crate) fn on_release(f: impl FnOnce() + 'static) {
    register(Location::caller(), f);
}

fn register(at: &'static Location<'static>, f: impl FnOnce() + 'static) {
    // The runtime steps are not generic over `f` (GUI-MONO, D269); boxed
    // only for a live owner, as before.
    let registered = match runtime::running_owner() {
        Some(owner) => runtime::push_cleanup(owner, Box::new(f)),
        None => {
            drop(f);
            false
        }
    };
    if !registered {
        eprintln!("gui: `on_cleanup` at {at} has no effect, computed or scope running; it will never run");
    }
}
