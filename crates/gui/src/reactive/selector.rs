//! `Selector<K>`: which one key, if any, is selected, read per key
//! (D224, D225, D226; research-2026-12-05-engine-cost.md).
//!
//! A row asking "am I the selected one?" of a plain signal re-runs on every
//! move of the selection, whichever row it was: a list of `n` rows pays `n`
//! re-runs to move a highlight by one. A selector keeps one flag per key
//! some reader asked about, and a [`Selector::set`] writes only the old
//! key's flag and the new key's, so a move re-runs the readers of two keys
//! (Vue Vapor's `createSelector`, Leptos's `Selector`).
//!
//! - The writer flips the flags itself, in one batch with the whole value:
//!   no effect stands between the write and the rows, so the readers run
//!   in the writer's phase and no reader sees one flag flipped and not the
//!   other. A `set` never walks the keys.
//! - A flag is made on the first tracked [`Selector::is`] of its key, owned
//!   by the selector, not by the reader (a binding's re-run does not drop
//!   it). An untracked `is` makes none.
//! - Flags nothing reads any more are let go as new ones come: once the
//!   map holds `max(16, 2 x live at the last sweep)` flags, the next insert
//!   drops and disposes those with no subscriber. Each flag made costs
//!   amortised O(1), and the map stays within twice the most flags read at
//!   once plus 16, so it follows the rows mounted, not every key ever read
//!   (Leptos keeps every key until `remove`).
//! - A check (ADR-0034) reads a live selector's whole value instead of a
//!   flag: it makes no flag in the live map, and its answer is the same.

use std::fmt;
use std::hash::Hash;
use std::rc::Rc;

use super::{Signal, runtime};
use crate::engine::WorldRefCell;
use crate::hash::Map;

#[cfg(test)]
#[path = "selector_tests.rs"]
mod tests;

/// The fewest flags the map holds before it is first swept.
const SWEEP_FROM: usize = 16;

/// A selector's flags by key, and the size at which the next insert sweeps.
struct Flags<K> {
    map: Map<K, Signal<bool>>,
    sweep_at: usize,
    closed: bool,
}

impl<K> Drop for Flags<K> {
    fn drop(&mut self) {
        if std::mem::needs_drop::<K>() {
            // A check-created selector may reach its last table handle
            // in the runtime drain. The runtime owns its signals there.
            let mut keys: Vec<_> = self.map.drain().collect();
            keys.sort_unstable_by_key(|(_, flag)| flag.key());
            let mut drops = crate::engine::Gather::new();
            for (key, _) in keys {
                drops.run(|| drop(key));
            }
            drops.finish();
        }
    }
}

type Table<K> = Rc<WorldRefCell<Flags<K>>>;

/// Which one key, if any, is selected: per-key reads ([`Self::is`]) re-run
/// only when that key's answer flips, so moving the selection over a list
/// of `n` rows re-runs the rows of two keys, not `n`.
///
/// A `Copy` handle, made in a setup and owned by the scope running then,
/// as a [`Signal`] is: used after that scope ended (or after
/// [`Self::dispose`]), it faults naming where it was made.
///
/// ```
/// use gui::reactive::Selector;
/// let s = Selector::new();
/// s.set(Some(3_u32));
/// assert!(s.is(&3) && !s.is(&4));
/// assert_eq!(s.get(), Some(3));
/// ```
pub struct Selector<K: 'static> {
    value: Signal<Option<K>>,
    table: Signal<Table<K>>,
}

impl<K> Clone for Selector<K> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<K> Copy for Selector<K> {}

impl<K: Eq + Hash + Clone + fmt::Debug + 'static> fmt::Debug for Selector<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.value.is_alive() {
            self.value
                .with_untracked(|v| f.debug_tuple("Selector").field(v).finish())
        } else {
            write!(f, "Selector(disposed, made at {})", self.value.created_at())
        }
    }
}

impl<K: Eq + Hash + Clone + 'static> Default for Selector<K> {
    #[track_caller]
    fn default() -> Self {
        Self::new()
    }
}

impl<K: Eq + Hash + Clone + 'static> Selector<K> {
    /// A selector with nothing selected.
    #[track_caller]
    #[must_use]
    pub fn new() -> Self {
        let owned = super::owner().is_some();
        Self::holding(Signal::new(None), owned)
    }

    /// A selector whose value is `value`, its flags owned by the scope
    /// running now when `owned` (else until [`Self::dispose`]).
    #[track_caller]
    fn holding(value: Signal<Option<K>>, owned: bool) -> Self {
        let table: Table<K> = Rc::new(WorldRefCell::new(
            "a selector's flags",
            Flags {
                map: Map::default(),
                sweep_at: SWEEP_FROM,
                closed: false,
            },
        ));
        // The flags are the selector's, not their readers': they go with
        // the scope that owns it (made outside any, it lives until
        // [`Self::dispose`], as a signal does).
        if owned {
            let held = Rc::clone(&table);
            super::on_release(move || release(&held));
        }
        Self {
            value,
            table: Signal::new(table),
        }
    }

    /// One with nothing selected whose value is labelled `label` for the
    /// devtools ([`Signal::labeled`]): an engine-owned one (focus), owned by
    /// no scope (its owner disposes it: [`Self::dispose_quietly`]). It
    /// reads no runtime state, so a Shared piece's init may make it (the
    /// thread's own window's focus).
    #[track_caller]
    pub(crate) fn labeled(label: &'static str) -> Self
    where
        K: fmt::Debug,
    {
        Self::holding(Signal::labeled(label, None), false)
    }

    /// Whether it lives (not disposed, its scope not ended).
    pub(crate) fn is_alive(&self) -> bool {
        self.value.is_alive()
    }

    /// [`Self::dispose`] as its owner goes, quietly: from a teardown that
    /// may run as the thread ends (the runtime gone, nothing to do) or
    /// twice (the second does nothing).
    pub(crate) fn dispose_quietly(self) {
        // Read quietly: a check's stand-in ends after the check took its
        // signals' values, and then there is nothing to release.
        if let Some(table) = self.table.get_quietly() {
            release(&table);
        }
        self.table.dispose_quietly();
        self.value.dispose_quietly();
    }

    /// The flags held now (tests: each disposed as the selector ends).
    #[cfg(test)]
    pub(crate) fn flag_signals(&self) -> Vec<Signal<bool>> {
        self.table.get_untracked().with(|f| f.map.values().copied().collect())
    }

    /// Select `key` (`None`: nothing). Equal to what is selected, nothing
    /// runs; else the whole value, the old key's flag and the new key's are
    /// written in one batch, and only their readers run.
    pub fn set(&self, key: Option<K>) {
        let old = self.value.with_untracked(|v| (v != &key).then(|| v.clone()));
        let Some(old) = old else {
            return;
        };
        let table = self.table.get_untracked();
        let (was, now) = table.with(|f| {
            (
                old.as_ref().and_then(|k| f.map.get(k).copied()),
                key.as_ref().and_then(|k| f.map.get(k).copied()),
            )
        });
        super::batch(|| {
            self.value.set(key);
            if let Some(flag) = was.filter(Signal::is_alive)
                && !broken()
            {
                flag.set(false);
            }
            if let Some(flag) = now.filter(Signal::is_alive) {
                flag.set(true);
            }
        });
    }

    /// Whether `key` is selected; read by a binding, effect or computed, it
    /// re-runs only when this key's answer flips.
    #[must_use]
    pub fn is(&self, key: &K) -> bool {
        let table = self.table.get_untracked();
        let tracking = runtime::with(|rt| rt.active_sub != runtime::NONE);
        if !tracking {
            return self.value.with_untracked(|v| v.as_ref() == Some(key));
        }
        if !table.is_here() {
            // A check: the live map is not its to write.
            return self.value.with(|v| v.as_ref() == Some(key));
        }
        let mut dropped = Vec::new();
        let flag = table.with_mut(|f| {
            if f.closed {
                return None;
            }
            if let Some(flag) = f.map.get(key).copied().filter(Signal::is_alive) {
                return Some(flag);
            }
            if f.map.len() >= f.sweep_at {
                dropped = sweep(f);
            }
            let on = self.value.with_untracked(|v| v.as_ref() == Some(key));
            let flag = super::detached(|| Signal::new(on));
            if let Some(stale) = f.map.remove_entry(key) {
                dropped.push(stale);
            }
            f.map.insert(key.clone(), flag);
            Some(flag)
        });
        dispose_flags(dropped);
        flag.map_or_else(|| self.value.with(|v| v.as_ref() == Some(key)), |flag| flag.get())
    }

    /// What is selected (tracked whole: re-runs on every move).
    #[must_use]
    pub fn get(&self) -> Option<K> {
        self.value.get()
    }

    /// What is selected, subscribing nothing.
    #[must_use]
    pub fn get_untracked(&self) -> Option<K> {
        self.value.get_untracked()
    }

    /// Flags held now (tests and the generator: the map's bound).
    #[cfg(any(test, feature = "testing"))]
    #[must_use]
    pub fn flags_held(&self) -> usize {
        self.table.get_untracked().with(|f| f.map.len())
    }

    /// Take the selector out of the graph now, before its scope ends; a use
    /// after faults as a disposed signal's does.
    pub fn dispose(self) {
        if self.table.is_alive() {
            release(&self.table.get_untracked());
        }
        self.table.dispose();
        self.value.dispose();
    }
}

#[cfg(test)]
crate::engine::engine_local! {
    /// Tests: a broken `set` that leaves the old key's flag on, the variant
    /// the seeded referee must catch.
    [Fresh] static BROKEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Tests: run `f` with the broken `set` ([`BROKEN`]).
#[cfg(test)]
pub(crate) fn broken_set<R>(f: impl FnOnce() -> R) -> R {
    /// Puts the right `set` back however `f` ends, a panic included.
    struct Mended;
    impl Drop for Mended {
        fn drop(&mut self) {
            BROKEN.set(false);
        }
    }
    BROKEN.set(true);
    let _mended = Mended;
    f()
}

#[cfg(test)]
fn broken() -> bool {
    BROKEN.get()
}

#[cfg(not(test))]
const fn broken() -> bool {
    false
}

/// Drop the flags nothing reads from `f`; the next sweep waits for twice
/// those kept. The dropped ones, to dispose once `f` is let go.
fn sweep<K: Eq + Hash>(f: &mut Flags<K>) -> Vec<(K, Signal<bool>)> {
    let dropped = f
        .map
        .extract_if(|_, flag| {
            let (index, _) = flag.key();
            !flag.is_alive() || runtime::with(|rt| rt.sub_count(index) == 0)
        })
        .collect();
    f.sweep_at = f.map.len().saturating_mul(2).max(SWEEP_FROM);
    dropped
}

/// Drop caller keys and dispose their flags in arena order, with the
/// table borrow released so a destructor can re-enter the selector.
fn dispose_flags<K>(mut flags: Vec<(K, Signal<bool>)>) {
    flags.sort_unstable_by_key(|(_, flag)| flag.key());
    let mut drops = crate::engine::Gather::new();
    for (key, flag) in flags {
        drops.run(|| drop(key));
        drops.run(|| flag.dispose_quietly());
    }
    drops.finish();
}

/// Dispose every flag of `table` (its selector ends).
fn release<K>(table: &Table<K>) {
    if !table.is_here() {
        return;
    }
    let flags = table.with_mut(|f| {
        f.closed = true;
        f.map.drain().collect()
    });
    dispose_flags(flags);
}
