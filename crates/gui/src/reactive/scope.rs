//! `Scope`: owns what is made inside it, and disposes it all at once.

use std::panic::Location;

use super::runtime::{self, Kind, NodeId, flag};

/// An owner. Signals, computeds, effects and scopes made inside
/// [`Scope::run`] belong to it, and [`Scope::dispose`] disposes them all,
/// last made first, after the scopes and effects it owns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scope {
    id: NodeId,
    created_at: &'static Location<'static>,
}

impl Scope {
    /// A scope owned by what runs now (an effect, a computed or a scope), or
    /// a root scope if nothing does.
    #[track_caller]
    #[expect(clippy::new_without_default, reason = "a scope records where it was made")]
    pub fn new() -> Self {
        let created_at = Location::caller();
        let id = crate::engine::allocating(|| {
            runtime::with(|rt| {
                let id = rt.alloc(Kind::Scope, flag::NONE, created_at);
                rt.adopt(id);
                id
            })
        });
        Self { id, created_at }
    }

    /// A root scope, owned by nothing, whatever runs now.
    #[track_caller]
    pub fn detached() -> Self {
        let created_at = Location::caller();
        let id = crate::engine::allocating(|| runtime::with(|rt| rt.alloc(Kind::Scope, flag::NONE, created_at)));
        Self { id, created_at }
    }

    /// Run `f` with this scope as the owner of what it makes. Reads in `f`
    /// subscribe nothing. A synchronous read while constructing a run-once
    /// body still belongs to that body for the debug stale-snapshot check.
    pub fn run<R>(&self, f: impl FnOnce() -> R) -> R {
        // Not a closure per `f` (GUI-MONO, D269).
        if !runtime::alive(self.id) {
            runtime::disposed("scope", self.created_at);
        }
        let _guard = runtime::OwnerGuard::enter(Some(self.id), true);
        f()
    }

    /// Its node in the runtime: what owns what it makes.
    pub(crate) fn id(&self) -> NodeId {
        self.id
    }

    /// Whether it was not disposed.
    #[must_use]
    pub fn is_alive(&self) -> bool {
        runtime::with(|rt| rt.live(self.id).is_some())
    }

    /// Dispose everything it owns, then itself.
    pub fn dispose(self) {
        runtime::with(|rt| rt.dispose(self.id));
        runtime::settle();
    }

    /// Freeze it (ADR-0026, "Leaving"; ADR-0036): every node it owns, at
    /// any depth, is marked frozen and keeps what it read (Vue 3.5's
    /// `pause`); a run of an effect or render node that falls due waits in
    /// the runtime's held list, and other user code it owns is held by the
    /// gate. Its control node calls it as the branch starts to leave; a
    /// cold frame never does (it replays the leaving ledger). A bit flip
    /// over what it owns, once.
    pub(crate) fn freeze(self) {
        runtime::with(|rt| rt.freeze(self.id));
    }

    /// Thaw it (ADR-0036): only its bits flip. What fell due while it was
    /// frozen (notified, and its sources changed) runs at the next flush,
    /// in the order it fell due, across every scope thawed meanwhile; the
    /// rest keeps running state (and the jobs it started). A part frozen
    /// on its own stays frozen; so does all of it while what owns it is.
    pub(crate) fn thaw(self) {
        if runtime::with(|rt| rt.thaw(self.id)) {
            runtime::flush();
        }
        // The release at thaw of K4d r1, injected (tests): held work let
        // go of its owner now, in this thaw's order.
        #[cfg(debug_assertions)]
        if crate::engine::injected(crate::engine::GateFault::ReleaseAtThaw) {
            crate::component::release_at_thaw();
        }
    }

    /// Whether it is frozen.
    #[cfg(any(test, debug_assertions))]
    pub(crate) fn is_frozen(&self) -> bool {
        runtime::is_frozen(self.id)
    }

    /// Mark it a control node's scope (D037): what is made under it from
    /// now on is controlled, its effects parked while a structure commit
    /// is pending.
    pub(crate) fn control(self) {
        runtime::mark_state(self.id, runtime::state::CONTROLLED);
    }

    /// Its control node's structure commit starts (K4d r1, A): it is no
    /// longer pending; a write the commit makes to its source marks it
    /// again.
    pub(crate) fn begin_structure(self) {
        runtime::begin_structure(self.id);
    }

    /// Its control node's structure commit is whole (K4d r1, A): the
    /// effects parked for this node, and for no other, run now, in the
    /// order they were due (each frozen meanwhile, or under another node
    /// still pending, waits on).
    pub(crate) fn end_structure(self) {
        runtime::end_structure(self.id);
    }

    /// [`Self::dispose`], as the engine's re-run retirement of this scope
    /// (ADR-0035, D3): a live instance's old render scope, a failed
    /// render's tree. It permits this scope's disposal alone, in a check;
    /// what its settle drops (cleanups, captured app values) is not.
    pub(crate) fn retire(self) {
        runtime::with(|rt| rt.retire(self.id));
        runtime::settle();
    }
}
