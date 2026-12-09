//! ADR-0034's verification: V1, the collection model (seeded operations
//! on a `ForkMap` and a `ForkSlab` inside a check, against plain std
//! models, every observation compared; the live collection untouched
//! after); V3, the transition generator (short generated sequences of what
//! a check can do, each run's end asserted against the decisions).

#![expect(
    clippy::arithmetic_side_effects,
    clippy::panic,
    clippy::expect_used,
    reason = "test helpers: small known counts, and a failed precondition fails the test"
)]

use super::{ForkMap, ForkSlab, SlabId, in_cold_frame};
use crate::hash::Map;
use crate::testing::{DRAIN_HASH_SEEDS, Rng, run_seeded, with_hash_seed};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::mpsc::{Sender, channel};

use crate::holder::Keyed;
use crate::reactive::Scope;
use crate::testing::drain_order_keys;

/// Log an actual destructor, optionally faulting after its one record.
struct DropRecord {
    id: u8,
    panics: bool,
    log: Rc<RefCell<Vec<u8>>>,
}

impl Drop for DropRecord {
    fn drop(&mut self) {
        self.log.borrow_mut().push(self.id);
        assert!(!self.panics, "drop {}", self.id);
    }
}

impl super::FreshValue for DropRecord {}

/// Cloned handles share the final drop so the log identifies the stored
/// identity even when the fixture supplies an equivalent key to retain.
struct Key(u8, Rc<DropRecord>);

#[derive(Debug)]
struct TracedKey {
    id: u8,
    tag: u8,
    clones: Rc<RefCell<Vec<u8>>>,
}

impl Clone for TracedKey {
    fn clone(&self) -> Self {
        self.clones.borrow_mut().push(self.id);
        Self {
            id: self.id,
            tag: self.tag,
            clones: Rc::clone(&self.clones),
        }
    }
}

impl PartialEq for TracedKey {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
impl Eq for TracedKey {}
impl std::hash::Hash for TracedKey {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&self.id, state);
    }
}

#[test]
fn audit_r2_keyed_clones_in_issue_order() {
    for seed in DRAIN_HASH_SEEDS {
        with_hash_seed(seed, || {
            let scope = Scope::detached();
            let memo = scope.run(Keyed::new);
            let clones = Rc::default();
            for id in drain_order_keys() {
                memo.get(
                    &TracedKey {
                        id,
                        tag: 0,
                        clones: Rc::clone(&clones),
                    },
                    || id,
                );
            }
            let _ = clones.take();
            memo.retain(|_, _| true);
            assert_eq!(clones.take(), drain_order_keys());
            scope.dispose();
        });
    }
}

#[test]
fn audit_r2_keyed_reissue_stores_the_new_key_object() {
    for seed in DRAIN_HASH_SEEDS {
        with_hash_seed(seed, || {
            let scope = Scope::detached();
            let memo = scope.run(Keyed::new);
            let clones = Rc::default();
            for id in 0..65 {
                memo.get(
                    &TracedKey {
                        id,
                        tag: 0,
                        clones: Rc::clone(&clones),
                    },
                    || id,
                );
            }
            let reissue = || {
                memo.retain(|key, _| key.id != 0);
                let key = TracedKey {
                    id: 0,
                    tag: 1,
                    clones: Rc::clone(&clones),
                };
                memo.get(&key, || 99);
                memo.retain(|key, &value| {
                    if key.id == 0 {
                        assert_eq!((key.tag, value), (1, 99));
                    }
                    true
                });
            };
            in_cold_frame(reissue);
            reissue();
            scope.dispose();
        });
    }
}

#[test]
fn audit_r2_keyed_removals_allow_reentry_and_keep_the_memo_whole() {
    struct KeyWithDrop {
        id: u8,
        owned: bool,
        log: Rc<RefCell<Vec<(u8, usize)>>>,
        memo: Keyed<Self, u8>,
    }
    impl PartialEq for KeyWithDrop {
        fn eq(&self, other: &Self) -> bool {
            self.id == other.id
        }
    }
    impl Eq for KeyWithDrop {}
    impl std::hash::Hash for KeyWithDrop {
        fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
            std::hash::Hash::hash(&self.id, h);
        }
    }
    impl Clone for KeyWithDrop {
        fn clone(&self) -> Self {
            Self {
                id: self.id,
                owned: !self.owned,
                log: Rc::clone(&self.log),
                memo: self.memo,
            }
        }
    }
    impl Drop for KeyWithDrop {
        fn drop(&mut self) {
            if self.owned {
                let len = self.memo.len();
                self.log.borrow_mut().push((self.id, len));
                assert!(self.id != 1, "recorded key drop");
            }
        }
    }
    for seed in DRAIN_HASH_SEEDS {
        with_hash_seed(seed, || {
            let scope = Scope::detached();
            let memo = scope.run(Keyed::new);
            let log = Rc::default();
            let key = |id| KeyWithDrop {
                id,
                owned: false,
                log: Rc::clone(&log),
                memo,
            };
            // Cross the old 64-entry fold twice, including once during removal.
            for id in 0..128 {
                memo.get(&key(id), || id);
            }
            let fault = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                memo.retain(|k, _| k.id == 0);
            }));
            let trace = log.take();
            let live = (
                memo.len(),
                memo.peek(&key(0)),
                (1..128).all(|id| memo.peek(&key(id)).is_none()),
            );
            scope.dispose();
            let fault = fault.expect_err("one destructor panicked");
            assert_eq!(super::said_of(&fault), "recorded key drop");
            assert_eq!(trace, (1..128).rev().map(|id| (id, 1)).collect::<Vec<_>>());
            assert_eq!(live, (1, Some(0), true));
        });
    }
}

#[test]
fn audit_r2_fork_slab_drops_shadows_in_slot_order() {
    crate::engine_local! {
        [Fork(log)] static SHADOWS: RefCell<ForkSlab<Made>> = RefCell::default();
    }
    for seed in DRAIN_HASH_SEEDS {
        std::thread::spawn(move || {
            with_hash_seed(seed, || {
                let (tx, rx) = channel();
                let ids: Vec<_> =
                    SHADOWS.with_borrow_mut(|s| (0..8).map(|id| s.insert(Made(Kind::Quiet(id), tx.clone()))).collect());
                let ended = super::fork(|| {
                    for &index in &[4, 1, 6, 2, 7, 0, 5, 3] {
                        let id = ids.get(index).copied().expect("a live slot");
                        SHADOWS.with_borrow(|s| {
                            s.write(id, |v| {
                                v.0 = Kind::Panics(u8::try_from(index).expect("small index"));
                            })
                        });
                    }
                });
                assert_eq!(
                    rx.try_iter().collect::<Vec<_>>(),
                    (0..8).map(|id| format!("drop {id}")).collect::<Vec<_>>()
                );
                let super::Ended::Faulted(fault) = ended else {
                    panic!("drop faults expected")
                };
                assert_eq!(fault.message, "drop 0 fails");
                assert_eq!(
                    fault.later.into_iter().map(|f| f.message).collect::<Vec<_>>(),
                    (1..8).map(|id| format!("drop {id} fails")).collect::<Vec<_>>()
                );
            })
        })
        .join()
        .expect("the fixture ran");
    }
}

#[test]
fn audit_r2_live_fork_map_drops_in_key_order() {
    for seed in DRAIN_HASH_SEEDS {
        with_hash_seed(seed, || {
            let log = Rc::default();
            let mut map = ForkMap::<u8, super::AppHandle<dyn std::any::Any>>::default();
            for id in drain_order_keys() {
                map.replace(id, super::AppHandle::new(Rc::new(marker(id, &log, false))));
            }
            drop(map);
            assert_eq!(log.take(), (0..64).collect::<Vec<_>>());
        });
    }
}

impl Clone for Key {
    fn clone(&self) -> Self {
        Self(self.0, Rc::clone(&self.1))
    }
}

impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl Eq for Key {}

impl std::hash::Hash for Key {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        std::hash::Hash::hash(&self.0, h);
    }
}

impl Key {
    fn issue(memo: Keyed<Self, u8>, record: DropRecord) {
        let id = record.id;
        assert_eq!(memo.get(&Self(id, Rc::new(record)), || id), id);
    }
}

crate::engine_local! {
    [Fresh] static DRAIN_FRESH: RefCell<crate::hash::Map<u8, DropRecord>> = RefCell::default();
    [Fork(log)] static DRAIN_FORK: RefCell<ForkMap<u8, super::AppHandle<dyn std::any::Any>>> = RefCell::default();
    [Fork(log)] static DRAIN_SLAB: RefCell<ForkSlab<super::AppHandle<dyn std::any::Any>>> = RefCell::default();
}

fn record_fixture(
    hash_seed: u64,
    play: impl FnOnce(&[u8], Rc<RefCell<Vec<u8>>>, bool) -> super::Ended<()> + Send + 'static,
    panics: bool,
) -> (Vec<u8>, Vec<String>) {
    std::thread::spawn(move || {
        with_hash_seed(hash_seed, || {
            let log = Rc::default();
            let end = play(&drain_order_keys(), Rc::clone(&log), panics);
            let faults = match end {
                super::Ended::Kept(()) => Vec::new(),
                super::Ended::Faulted(f) => {
                    assert_eq!(f.phase, super::frame::Phase::Disposal);
                    std::iter::once(f.message)
                        .chain(f.later.into_iter().map(|f| f.message))
                        .collect()
                }
                _ => panic!("drain fixture did not finish"),
            };
            let said = log.take();
            (said, faults)
        })
    })
    .join()
    .expect("drain fixture ran")
}

fn assert_drain_order(
    play: impl FnOnce(&[u8], Rc<RefCell<Vec<u8>>>, bool) -> super::Ended<()> + Send + Copy + 'static,
    want: Vec<u8>,
    panics: bool,
) {
    let faults = want
        .iter()
        .filter(|&&id| panics && id < 2)
        .map(|id| format!("drop {id}"))
        .collect();
    let [a, b] = DRAIN_HASH_SEEDS.map(|seed| record_fixture(seed, play, panics));
    assert_eq!(a, (want, faults));
    assert_eq!(a, b);
}

fn marker(id: u8, log: &Rc<RefCell<Vec<u8>>>, panics: bool) -> DropRecord {
    DropRecord {
        id,
        panics: panics && id < 2,
        log: Rc::clone(log),
    }
}

fn hold_record(record: DropRecord) -> Box<dyn FnOnce()> {
    Box::new(move || drop(record))
}

#[test]
fn check_drain_drops_reactive_cleanups_in_reverse_first_write_order() {
    let want = (64..68).rev().chain(drain_order_keys().into_iter().rev()).collect();
    assert_drain_order(
        |keys, log, panics| {
            let live: Vec<_> = (0..64).map(|_| Scope::detached()).collect();
            super::fork(move || {
                for &id in keys {
                    live[usize::from(id)].run(|| crate::reactive::on_release(hold_record(marker(id, &log, panics))));
                }
                // A repeated write preserves the first position.
                live[usize::from(keys[0])].run(|| crate::reactive::on_release(|| {}));
                for id in 64..68 {
                    Scope::detached().run(|| crate::reactive::on_release(hold_record(marker(id, &log, panics))));
                }
            })
        },
        want,
        true,
    );
}

#[test]
fn check_drain_drops_component_instances_in_reverse_first_log_order() {
    assert_drain_order(
        |keys, log, panics| {
            use crate::component::tests::{live_instance_slot, log_instance_drop};
            let slots: Vec<_> = (0..64).map(|_| live_instance_slot()).collect();
            super::fork(move || {
                for &id in keys {
                    log_instance_drop(|| hold_record(marker(id, &log, panics)), slots[usize::from(id)]);
                }
                log_instance_drop(|| Box::new(|| {}), slots[usize::from(keys[0])]);
            })
        },
        drain_order_keys().into_iter().rev().collect(),
        true,
    );
}

#[test]
fn keyed_retain_asks_in_issue_order() {
    assert_drain_order(
        |keys, log, _| {
            let scope = Scope::detached();
            let memo = scope.run(Keyed::new);
            let storage_drops = Rc::default();
            let written = crate::Signal::new(None);
            for &id in keys {
                Key::issue(memo, marker(id, &storage_drops, false));
            }
            memo.retain(|key, &id| {
                assert_eq!(memo.peek(key), Some(id));
                written.set(Some(id));
                log.borrow_mut().push(id);
                true
            });
            assert_eq!(written.get(), keys.last().copied());
            scope.dispose();
            super::Ended::Kept(())
        },
        drain_order_keys(),
        false,
    );
}

#[test]
fn keyed_retain_preserves_an_identity_reissued_by_the_predicate() {
    let scope = Scope::detached();
    let memo = scope.run(Keyed::new);
    let signal = crate::Signal::new(0);
    for id in drain_order_keys() {
        assert_eq!(memo.get(&id, || u16::from(id)), u16::from(id));
    }
    let mut called = Vec::new();
    memo.retain(|&key, &identity| {
        called.push(key);
        assert_eq!(memo.peek(&key), Some(identity));
        signal.set(key);
        if key == 17 {
            memo.retain(|&other, _| other != key);
            assert_eq!(memo.get(&key, || 1000), 1000);
            return false;
        }
        true
    });
    assert_eq!(called, drain_order_keys());
    assert_eq!(memo.peek(&17), Some(1000));
    assert_eq!(Some(signal.get()), called.last().copied());
    scope.dispose();
}

#[test]
fn keyed_retain_ends_cleanly_if_its_scope_is_disposed() {
    assert_drain_order(
        |keys, log, _| {
            let scope = Scope::detached();
            let memo = scope.run(Keyed::new);
            for &id in keys {
                Key::issue(memo, marker(id, &log, false));
            }
            let mut scope = Some(scope);
            memo.retain(|_, _| {
                if let Some(scope) = scope.take() {
                    scope.dispose();
                }
                true
            });
            assert!(memo.is_empty());
            super::Ended::Kept(())
        },
        drain_order_keys().into_iter().rev().collect(),
        false,
    );
}

#[test]
fn keyed_retain_ten_thousand_keys_has_two_snapshot_allocations() {
    let scope = Scope::detached();
    let memo = scope.run(Keyed::new);
    for key in 0..10_000_u64 {
        assert_eq!(memo.get(&key, || key), key);
    }
    let ((), allocations) = crate::heap::allocations(|| memo.retain(|_, _| true));
    assert_eq!(allocations, 2);
    assert_eq!(memo.len(), 10_000);
    scope.dispose();
}

#[test]
fn keyed_keys_drop_in_reverse_issue_order() {
    let want: Vec<_> = drain_order_keys().into_iter().chain(64..68).rev().collect();
    assert_drain_order(
        |keys, log, _| {
            let scope = Scope::detached();
            let memo = scope.run(Keyed::new);
            // Cross the original layer's fold boundary.
            for id in keys.iter().copied().chain(64..68) {
                Key::issue(memo, marker(id, &log, false));
            }
            scope.dispose();
            super::Ended::Kept(())
        },
        want,
        false,
    );
}

#[test]
fn keyed_keys_drop_in_reverse_issue_order_in_a_check() {
    assert_drain_order(
        |keys, log, panics| {
            super::fork(move || {
                let memo = Scope::detached().run(Keyed::new);
                for id in keys.iter().copied().chain(64..68) {
                    Key::issue(memo, marker(id, &log, panics));
                }
            })
        },
        drain_order_keys().into_iter().chain(64..68).rev().collect(),
        true,
    );
}

#[test]
fn fork_map_drain_splits_values_in_key_order() {
    const DISPLACED: [u8; 4] = [67, 64, 66, 65];
    assert_drain_order(
        |keys, log, panics| {
            DRAIN_FORK.with(|_| ());
            super::fork(move || {
                DRAIN_FORK.with_borrow_mut(|m| {
                    for &id in keys {
                        m.replace(id, super::AppHandle::new(Rc::new(marker(id, &log, panics))));
                    }
                    for id in DISPLACED {
                        m.replace(id, super::AppHandle::new(Rc::new(marker(id, &log, false))));
                        m.forget(&id);
                    }
                })
            })
        },
        (0..64).chain(DISPLACED).collect(),
        true,
    );
}

#[test]
fn fresh_map_teardown_is_the_same_under_two_hash_seeds() {
    // Run successive constructions on one thread. A per-instance
    // counter could start at the same value on newly spawned threads.
    DRAIN_FRESH.with(|_| ());
    let run = |seed| {
        with_hash_seed(seed, || {
            let log = Rc::default();
            in_cold_frame(|| {
                DRAIN_FRESH.with_borrow_mut(|m| {
                    for id in drain_order_keys() {
                        m.insert(id, marker(id, &log, false));
                    }
                })
            });
            log.take()
        })
    };
    for seed in DRAIN_HASH_SEEDS {
        let a = run(seed);
        let b = run(seed);
        let mut ids = a.clone();
        ids.sort_unstable();
        assert_eq!(ids, (0..64).collect::<Vec<_>>());
        assert_eq!(a, b, "replay at the same hash seed {seed}");
    }
    assert_ne!(run(DRAIN_HASH_SEEDS[0]), run(DRAIN_HASH_SEEDS[1]));
}

crate::engine_local! {
    [Fork(log)] static MAP: RefCell<ForkMap<u64, u32>> = RefCell::default();
    [Fork(log)] static SLAB: RefCell<ForkSlab<u32>> = RefCell::default();
}

/// The map's observable state, as a sorted set of pairs.
fn map_seen(m: &ForkMap<u64, u32>) -> Vec<(u64, u32)> {
    let mut v: Vec<(u64, u32)> = m.iter().map(|(k, v)| (*k, *v)).collect();
    v.sort_unstable();
    v
}

/// V1, the map: insert, overwrite, remove, get, entry (write in place),
/// contains, len, is_empty and iteration as a set, keys drawn from a small
/// range so writes meet live keys, the overlay's own and removed ones.
#[test]
fn a_fork_map_in_a_check_is_the_std_map_and_live_is_untouched() {
    run_seeded(64, &[], |seed| {
        let mut rng = Rng::new(seed);
        let mut model: Map<u64, u32> = Map::default();
        MAP.with_borrow_mut(|m| {
            for k in m.iter().map(|(k, _)| *k).collect::<Vec<_>>() {
                m.remove(&k);
            }
            for _ in 0..rng.below(12) {
                let (k, v) = (rng.below(16), u32::try_from(rng.below(1000)).unwrap_or(0));
                m.insert(k, v);
                model.insert(k, v);
            }
        });
        let live = MAP.with_borrow(map_seen);
        let steps = in_cold_frame(|| {
            let mut model = model.clone();
            let mut steps = 0;
            for _ in 0..rng.below(200) {
                let k = rng.below(16);
                let v = u32::try_from(rng.below(1000)).unwrap_or(0);
                MAP.with_borrow_mut(|m| match rng.below(7) {
                    0 | 1 => assert_eq!(m.insert(k, v), model.insert(k, v), "insert {k}"),
                    2 => assert_eq!(m.remove(&k), model.remove(&k), "remove {k}"),
                    3 => assert_eq!(m.get(&k), model.get(&k), "get {k}"),
                    4 => {
                        *m.entry_mut(k) += 1;
                        *model.entry(k).or_default() += 1;
                    }
                    5 => assert_eq!(m.contains_key(&k), model.contains_key(&k)),
                    _ => assert_eq!((m.len(), m.is_empty()), (model.len(), model.is_empty())),
                });
                let mut want: Vec<(u64, u32)> = model.iter().map(|(k, v)| (*k, *v)).collect();
                want.sort_unstable();
                assert_eq!(MAP.with_borrow(map_seen), want, "seed {seed}: as a set");
                steps += 1;
            }
            steps
        });
        assert_eq!(
            MAP.with_borrow(map_seen),
            live,
            "seed {seed} ({steps} steps): live untouched"
        );
    });
}

/// V1, the slab: insert (free-slot reuse in the fork's own region),
/// remove, read, write, contains, len, live ids and the fork's own, and
/// handles escaped from the check (which name nothing after it).
#[test]
fn a_fork_slab_in_a_check_is_the_std_model_and_live_is_untouched() {
    run_seeded(64, &[], |seed| {
        let mut rng = Rng::new(seed);
        // The live entries, and the ids of some removed (stale handles).
        let mut live: BTreeMap<u64, (SlabId, u32)> = BTreeMap::new();
        let mut stale = Vec::new();
        SLAB.with_borrow_mut(|s| {
            for n in 0..rng.below(16) {
                let v = u32::try_from(rng.below(1000)).unwrap_or(0);
                let id = s.insert(v);
                if rng.chance(0.3) {
                    s.remove(id);
                    stale.push(id);
                } else {
                    live.insert(n, (id, v));
                }
            }
        });
        let before: Vec<Option<u32>> = live
            .values()
            .map(|(id, _)| SLAB.with_borrow(|s| s.read(*id, |v| *v)))
            .collect();
        let escaped = in_cold_frame(|| {
            // The model: each handle the check knows, and what it holds.
            let mut model: Vec<(SlabId, Option<u32>)> = live.values().map(|(id, v)| (*id, Some(*v))).collect();
            model.extend(stale.iter().map(|id| (*id, None)));
            for _ in 0..rng.below(200) {
                let v = u32::try_from(rng.below(1000)).unwrap_or(0);
                match rng.below(6) {
                    0 | 1 => {
                        let id = SLAB.with_borrow_mut(|s| s.insert(v));
                        assert!(model.iter().all(|(m, held)| *m != id || held.is_none()), "a fresh id");
                        model.push((id, Some(v)));
                    }
                    2 if !model.is_empty() => {
                        let at = rng.index(model.len());
                        let (id, held) = model[at];
                        assert_eq!(SLAB.with_borrow_mut(|s| s.remove(id)), held, "remove");
                        model[at].1 = None;
                    }
                    3 if !model.is_empty() => {
                        let (id, held) = model[rng.index(model.len())];
                        assert_eq!(SLAB.with_borrow(|s| s.read(id, |x| *x)), held, "read");
                        assert_eq!(SLAB.with_borrow(|s| s.contains(id)), held.is_some(), "contains");
                    }
                    4 if !model.is_empty() => {
                        let at = rng.index(model.len());
                        let (id, held) = model[at];
                        let wrote = SLAB.with_borrow(|s| s.write(id, |x| *x = v));
                        assert_eq!(wrote.is_some(), held.is_some(), "write");
                        if held.is_some() {
                            model[at].1 = Some(v);
                        }
                    }
                    _ => {
                        let held = model.iter().filter(|(_, h)| h.is_some()).count();
                        assert_eq!(SLAB.with_borrow(|s| s.len()), held, "len");
                    }
                }
            }
            model.iter().map(|(id, _)| *id).collect::<Vec<_>>()
        });
        let after: Vec<Option<u32>> = live
            .values()
            .map(|(id, _)| SLAB.with_borrow(|s| s.read(*id, |v| *v)))
            .collect();
        assert_eq!(after, before, "seed {seed}: live untouched");
        assert_eq!(SLAB.with_borrow(|s| s.len()), live.len(), "seed {seed}: live length");
        let live_ids: Vec<SlabId> = live.values().map(|(id, _)| *id).collect();
        for id in escaped.into_iter().filter(|id| !live_ids.contains(id)) {
            assert_eq!(
                SLAB.with_borrow(|s| s.read(id, |v| *v)),
                None,
                "seed {seed}: an escaped handle names nothing"
            );
        }
        SLAB.with_borrow_mut(|s| {
            for (id, _) in live.values() {
                s.remove(*id);
            }
        });
    });
}

// ── V3: the transition generator ─────────────────────────────────────────────

/// A value a generated check makes, by what its drop does.
#[derive(Clone, Copy, Debug)]
enum Kind {
    /// Says it dropped.
    Quiet(u8),
    /// Says it dropped, then panics.
    Panics(u8),
    /// Makes another of itself with one less, while any are left: a
    /// destructor that schedules work, and succeeds.
    Schedules(u8),
    /// Makes another of itself, always: runaway disposal.
    Runaway,
    /// Asks for a live release, numbered.
    Releases(u8),
}

/// A generated value: what its drop does, and where it says so.
#[derive(Clone)]
struct Made(Kind, Sender<String>);

crate::engine::fork_clone_by_clone!(Made);

crate::engine_local! {
    [Fork(log)] static V3: RefCell<ForkSlab<Made>> = RefCell::default();
    [Fork] static V3_LIVE: Cell<bool> = Cell::new(false);
}

impl Drop for Made {
    #[expect(clippy::panic, reason = "a generated destructor that panics")]
    fn drop(&mut self) {
        let tx = self.1.clone();
        match self.0 {
            Kind::Quiet(i) => {
                let _sent = tx.send(format!("drop {i}"));
            }
            Kind::Panics(i) => {
                let _sent = tx.send(format!("drop {i}"));
                panic!("drop {i} fails");
            }
            Kind::Schedules(n) => {
                let _sent = tx.send(format!("schedule {n}"));
                if n > 0 {
                    V3.with_borrow_mut(|s| s.insert(Made(Kind::Schedules(n - 1), tx)));
                }
            }
            Kind::Runaway => {
                V3.with_borrow_mut(|s| s.insert(Made(Kind::Runaway, tx)));
            }
            Kind::Releases(i) => {
                super::when_live(move || {
                    let _sent = tx.send(format!("release {i}"));
                });
            }
        }
    }
}

/// One step of a generated check's body.
#[derive(Clone, Copy, Debug)]
enum Step {
    Make(Kind),
    Drain {
        site: DrainSite,
        id: u8,
        panics: bool,
    },
    Retain(u8),
    Reissue(u8),
    Selector(u8),
    EndMemo,
    /// A write to live state, which the switch puts back.
    Write,
    /// A live release asked for by the body, numbered.
    Enqueue(u8),
    /// A site that cannot answer inside a check.
    Doom,
    /// The check cancelled by its owner (S10): wins over a doom.
    Cancel,
}

#[derive(Clone, Copy, Debug)]
enum DrainSite {
    Reactive,
    Component,
    Keyed,
    ForkMap(u8),
    SlabShadow(u8),
    Fresh,
}

#[derive(Debug, Default, PartialEq, Eq)]
struct DrainTrace {
    dropped: Vec<u8>,
    asked: Vec<u8>,
    faults: Vec<u8>,
    selector: Vec<u8>,
    reissued: Vec<u8>,
}

/// Model from the app's step history. The registration sequence in
/// `run` fixes the reverse order of pieces. Values within each piece
/// follow its own rule based on these steps.
fn expect_drain(steps: &[Step]) -> (DrainTrace, Vec<u8>) {
    let mut trace = DrainTrace::default();
    let mut reactive = Vec::new();
    let mut component = Vec::new();
    let mut memo = Vec::new();
    let mut fork = BTreeMap::new();
    let mut shadows = BTreeMap::new();
    let mut fresh = Vec::new();
    let mut fresh_fault = None;
    for step in steps {
        match *step {
            Step::Drain { site, id, panics } => match site {
                DrainSite::Reactive => reactive.push((id, panics)),
                DrainSite::Component => component.push((id, panics)),
                DrainSite::Keyed => memo.push((id, panics)),
                DrainSite::ForkMap(key) => {
                    fork.insert(key, (id, panics));
                }
                DrainSite::SlabShadow(slot) => {
                    shadows.insert(slot, (id, panics));
                }
                DrainSite::Fresh => {
                    fresh.push(id);
                    if panics {
                        assert!(fresh_fault.replace(id).is_none());
                    }
                }
            },
            Step::Selector(id) => trace.selector.push(id),
            Step::Reissue(id) => trace.reissued.push(id),
            Step::Retain(mask) => {
                trace.asked.extend(memo.iter().map(|&(id, _)| id));
                for &(id, panics) in memo.iter().rev() {
                    if !retained(id, panics, mask) {
                        trace.dropped.push(id);
                    }
                }
                memo.retain(|&(id, panics)| retained(id, panics, mask));
            }
            // The check owns its memo through the drain even if its
            // scope has ended, so the same owned keys are still pending.
            Step::EndMemo | Step::Make(_) | Step::Write | Step::Enqueue(_) | Step::Doom | Step::Cancel => {}
        }
    }
    trace.faults.extend(fresh_fault);
    for (id, panics) in fork
        .into_values()
        .chain(shadows.into_values())
        .chain(memo.into_iter().rev())
        .chain(component.into_iter().rev())
        .chain(reactive.into_iter().rev())
    {
        trace.dropped.push(id);
        if panics {
            trace.faults.push(id);
        }
    }
    (trace, fresh)
}

fn retained(id: u8, panics: bool, mask: u8) -> bool {
    // Panicking values are left for the check's drain so it can isolate
    // each panic and the body can finish all its steps.
    panics || id & mask != 0
}

/// What a run is expected to end as, by the decisions (S1, S2, S5, S9):
/// the model of the disposal loop, the order of the live releases, and
/// what was dropped.
#[derive(Debug, PartialEq, Eq)]
struct Expected {
    outcome: String,
    said: Vec<String>,
    poisoned: bool,
    /// How many faults the report holds (the first and the later ones).
    faults: usize,
}

fn expect(steps: &[Step], body_panics: bool, drain_faults: usize) -> Expected {
    let mut said = Vec::new();
    let mut released = Vec::new();
    let mut doomed = false;
    let mut cancelled = false;
    let mut pending: Vec<Kind> = Vec::new();
    for s in steps {
        match *s {
            Step::Make(k) => pending.push(k),
            Step::Enqueue(i) => released.push(format!("release {i}")),
            Step::Doom => doomed = true,
            Step::Cancel => cancelled = true,
            Step::Write
            | Step::Drain { .. }
            | Step::Retain(_)
            | Step::Reissue(_)
            | Step::Selector(_)
            | Step::EndMemo => {}
        }
    }
    // The disposal loop: a round drops what the last made, in order; a
    // round whose drops touched engine state is counted, and the 16th such
    // in a row is a runaway; a panicking drop is a fault, recorded, and the
    // disposal goes on (S2, review r16): the first fault is the report, and
    // only a runaway sets the rest aside (never dropped).
    let mut fault = (drain_faults != 0).then_some("Disposal");
    let mut faults = drain_faults;
    let mut rounds = 0;
    loop {
        let batch = std::mem::take(&mut pending);
        let mut touched = false;
        for k in batch {
            match k {
                Kind::Quiet(i) => said.push(format!("drop {i}")),
                Kind::Panics(i) => {
                    said.push(format!("drop {i}"));
                    fault.get_or_insert("Disposal");
                    faults += 1;
                }
                Kind::Schedules(n) => {
                    said.push(format!("schedule {n}"));
                    if n > 0 {
                        pending.push(Kind::Schedules(n - 1));
                        touched = true;
                    }
                }
                Kind::Runaway => {
                    pending.push(Kind::Runaway);
                    touched = true;
                }
                Kind::Releases(i) => {
                    released.push(format!("release {i}"));
                    touched = true;
                }
            }
        }
        if !touched {
            break;
        }
        rounds += 1;
        if rounds >= super::frame::DRAIN_ROUNDS {
            fault.get_or_insert("Runaway");
            faults += 1;
            break;
        }
    }
    said.extend(released);
    let outcome = match (fault, body_panics, cancelled, doomed) {
        (Some(phase), ..) => format!("faulted {phase}"),
        (None, true, ..) => String::from("panicked"),
        (None, false, true, _) => String::from("cancelled"),
        (None, false, false, true) => String::from("dropped"),
        (None, false, false, false) => String::from("kept"),
    };
    Expected {
        outcome,
        said,
        poisoned: fault.is_some(),
        faults,
    }
}

/// Run one generated check on a thread of its own, and say how it ended.
fn run(steps: Vec<Step>, body_panics: bool, hash_seed: u64) -> (Expected, DrainTrace, Vec<u8>) {
    std::thread::spawn(move || {
        with_hash_seed(hash_seed, || {
            let (tx, rx) = channel();
            let body = tx.clone();
            let dropped = Rc::default();
            let fresh = Rc::default();
            let asked = RefCell::new(Vec::new());
            let selector_log = Rc::default();
            let mut reissued = Vec::new();
            let selector = crate::reactive::Selector::new();
            for &step in &steps {
                if let Step::Selector(id) = step {
                    let owner = Scope::detached();
                    let key = Key(id, Rc::new(marker(id, &selector_log, false)));
                    owner.run(|| {
                        crate::reactive::Effect::new(move || {
                            assert!(!selector.is(&key));
                        })
                    });
                    owner.dispose();
                }
            }
            selector.dispose();
            let mut panicking_keys = [false; 256];
            // Register in one order, independent of the step ordering.
            let live_scopes: Vec<_> = (0..steps.len()).map(|_| Scope::detached()).collect();
            let live_instances: Vec<_> = (0..steps.len())
                .map(|_| crate::component::tests::live_instance_slot())
                .collect();
            Scope::detached().run(Keyed::<Key, u8>::new);
            let inherited_scope = Scope::detached();
            let inherited = inherited_scope.run(Keyed::new);
            let clones = Rc::default();
            let make_key = |id, tag| TracedKey {
                id,
                tag,
                clones: Rc::clone(&clones),
            };
            for id in 0..96 {
                inherited.get(&make_key(id, 0), || id);
            }
            let shadows: Vec<_> = DRAIN_SLAB.with_borrow_mut(|slab| {
                (0..32)
                    .map(|_| slab.insert(super::AppHandle::new(Rc::new(()))))
                    .collect()
            });
            DRAIN_FORK.with(|_| ());
            DRAIN_FRESH.with(|_| ());
            V3.with(|_| ());

            let ended = super::fork(|| {
                let memo_scope = Scope::detached();
                let memo = memo_scope.run(Keyed::new);
                for s in steps {
                    match s {
                        Step::Make(k) => {
                            V3.with_borrow_mut(|v| v.insert(Made(k, body.clone())));
                        }
                        Step::Write => V3_LIVE.set(true),
                        Step::Enqueue(i) => {
                            let tx = body.clone();
                            super::when_live(move || {
                                let _sent = tx.send(format!("release {i}"));
                            });
                        }
                        Step::Doom => super::drop_fork("v3"),
                        Step::Cancel => super::cancel_check(),
                        Step::Drain { site, id, panics } => {
                            let log = if matches!(site, DrainSite::Fresh) {
                                &fresh
                            } else {
                                &dropped
                            };
                            let record = DropRecord {
                                id,
                                panics,
                                log: Rc::clone(log),
                            };
                            let index = usize::from(id);
                            match site {
                                DrainSite::Reactive => live_scopes
                                    .get(index)
                                    .expect("a generated scope")
                                    .run(|| crate::reactive::on_release(hold_record(record))),
                                DrainSite::Component => crate::component::tests::log_instance_drop(
                                    || hold_record(record),
                                    *live_instances.get(index).expect("a generated instance"),
                                ),
                                DrainSite::Keyed => {
                                    *panicking_keys.get_mut(index).expect("a generated key") = panics;
                                    Key::issue(memo, record);
                                }
                                DrainSite::ForkMap(key) => DRAIN_FORK.with_borrow_mut(|m| {
                                    m.replace(key, super::AppHandle::new(Rc::new(record)));
                                }),
                                DrainSite::SlabShadow(slot) => DRAIN_SLAB.with_borrow(|slab| {
                                    let slot = *shadows.get(usize::from(slot)).expect("a shadow slot");
                                    slab.write(slot, |value| *value = super::AppHandle::new(Rc::new(record)));
                                }),
                                DrainSite::Fresh => DRAIN_FRESH.with_borrow_mut(|m| {
                                    m.insert(id, record);
                                }),
                            }
                        }
                        Step::Retain(mask) => memo.retain(|_, &id| {
                            asked.borrow_mut().push(id);
                            let panics = *panicking_keys.get(usize::from(id)).expect("an issued key");
                            retained(id, panics, mask)
                        }),
                        Step::Reissue(id) => {
                            inherited.retain(|key, _| key.id != id);
                            inherited.get(&make_key(id, 1), || 100);
                            inherited.retain(|key, &value| {
                                if key.id == id {
                                    assert_eq!((key.tag, value), (1, 100));
                                    reissued.push(key.id);
                                }
                                true
                            });
                        }
                        Step::Selector(_) => {}
                        Step::EndMemo => memo_scope.dispose(),
                    }
                }
                assert!(!body_panics, "the body fails");
            });
            let (faults, drain_faults) = match &ended {
                super::Ended::Faulted(f) => (
                    1 + f.later.len(),
                    std::iter::once(f)
                        .chain(&f.later)
                        .filter_map(|f| f.message.strip_prefix("drop ")?.parse().ok())
                        .collect(),
                ),
                _ => (0, Vec::new()),
            };
            let outcome = match &ended {
                super::Ended::Kept(()) => String::from("kept"),
                super::Ended::Dropped(_) => String::from("dropped"),
                super::Ended::Panicked(_) => String::from("panicked"),
                super::Ended::Faulted(f) => format!("faulted {:?}", f.phase),
                super::Ended::Poisoned => String::from("poisoned"),
                super::Ended::Cancelled => String::from("cancelled"),
            };
            // The live releases, after the switch, as the pipeline runs them.
            let _failed = std::panic::catch_unwind(super::run_releases);
            assert!(!V3_LIVE.get(), "the live state is whole");
            assert_eq!(V3.with_borrow(|v| v.len()), 0, "the live slab is whole");
            for id in 0..96 {
                assert_eq!(
                    inherited.peek(&make_key(id, 0)),
                    Some(id),
                    "the inherited memo is whole"
                );
            }
            inherited_scope.dispose();
            drop(tx);
            (
                Expected {
                    outcome,
                    said: rx.try_iter().collect(),
                    poisoned: super::frame::poisoned().is_some(),
                    faults,
                },
                DrainTrace {
                    dropped: dropped.take(),
                    asked: asked.into_inner(),
                    faults: drain_faults,
                    reissued,
                    selector: selector_log.take(),
                },
                fresh.take(),
            )
        })
    })
    .join()
    .expect("the generated check ran")
}

fn kind(rng: &mut Rng, i: u8) -> Kind {
    match rng.below(10) {
        0..=3 => Kind::Quiet(i),
        4 | 5 => Kind::Panics(i),
        6 => Kind::Schedules(u8::try_from(rng.below(20)).unwrap_or(0)),
        7 => Kind::Runaway,
        _ => Kind::Releases(i),
    }
}

/// V3: generated sequences of what a check can do (values made whose drops
/// succeed, panic, schedule more, run away or ask for a release; live
/// writes; releases asked for by the body; a doom; a body that panics),
/// several faults in one run included. Each ends exactly as the decisions
/// say: the winning (first) fault and its phase, how many faults the report
/// holds, what was dropped (everything, past each fault, unless a runaway
/// set the rest aside: S2 revised in review r16), the live releases in
/// order, poisoning, and the live state whole.
#[test]
fn generated_checks_end_as_the_decisions_say() {
    run_seeded(300, &[], |seed| {
        let mut rng = Rng::new(seed);
        let mut steps = Vec::new();
        for i in 0..u8::try_from(rng.below(7)).unwrap_or(0) {
            steps.push(match rng.below(6) {
                0..=2 => Step::Make(kind(&mut rng, i)),
                3 => Step::Write,
                4 => Step::Enqueue(i.wrapping_add(100)),
                5 if rng.chance(0.5) => Step::Cancel,
                _ => Step::Doom,
            });
        }
        let selector_count = if rng.chance(0.5) { 12 } else { 17 };
        steps.extend(drain_order_keys().into_iter().take(selector_count).map(Step::Selector));
        let mut fresh_fault = false;
        for id in 0..32_u8 {
            let site = match rng.below(9) {
                0 => DrainSite::Reactive,
                1 => DrainSite::Component,
                2 => DrainSite::Keyed,
                3 => DrainSite::ForkMap(id.rotate_left(3)),
                4 => DrainSite::Fresh,
                5 => DrainSite::SlabShadow(id.wrapping_mul(13) % 32),
                6 => {
                    steps.push(Step::Reissue(u8::try_from(rng.below(96)).expect("a live key")));
                    continue;
                }
                _ => {
                    steps.push(Step::Retain(u8::try_from(rng.below(8)).expect("a small mask")));
                    continue;
                }
            };
            let mut panics = rng.chance(0.25);
            if matches!(site, DrainSite::Fresh) {
                panics &= !fresh_fault;
                fresh_fault |= panics;
            }
            steps.push(Step::Drain { site, id, panics });
        }
        steps.push(Step::Reissue(u8::try_from(rng.below(96)).expect("a live key")));
        steps.push(Step::EndMemo);
        let body_panics = rng.chance(0.2);
        let (order, fresh) = expect_drain(&steps);
        let want = expect(&steps, body_panics, order.faults.len());
        let mut repeat = None;
        for hash_seed in [DRAIN_HASH_SEEDS[0], DRAIN_HASH_SEEDS[0], DRAIN_HASH_SEEDS[1]] {
            let (got, observed_order, mut observed_fresh) = run(steps.clone(), body_panics, hash_seed);
            assert_eq!(
                got, want,
                "seed {seed}/{hash_seed}: {steps:?}, body panics: {body_panics}"
            );
            assert_eq!(observed_order, order, "seed {seed}/{hash_seed}: {steps:?}");
            if hash_seed == DRAIN_HASH_SEEDS[0] {
                assert_eq!(
                    repeat.get_or_insert_with(|| observed_fresh.clone()),
                    &observed_fresh,
                    "fresh replay, seed {seed}"
                );
            }
            observed_fresh.sort_unstable();
            assert_eq!(observed_fresh, fresh, "fresh ownership, seed {seed}/{hash_seed}");
        }
    });
}

// ── V2: the whole-engine differential ────────────────────────────────────────

/// One generated input of the differential's page.
#[derive(Clone, Copy, Debug)]
enum Input {
    Wheel(f32),
    /// A click on the counter button.
    Bump,
    /// A write from outside a turn (an app's own act).
    Act(u32),
    /// The views' worker asked for a new order.
    Sort(bool),
    /// The views' live owner ends (once): the scope they were made in is
    /// disposed of and the app lets go of its `Rc` of them. The worker
    /// closes, their loan ends, their claim on the heights goes and the
    /// waiting views wake, whatever a faulted check still pins (S4).
    DropViews,
    /// The page shows text in a face and a variation it had not used
    /// (Geist Mono at 500): the ids live text gets next.
    Mono,
    /// A root the app holds (made in a scope of its own) resolves with its
    /// render failing: poisoned, live (review r17, decision 1).
    Poison,
    /// That root resolves again: mounted anew if poisoned, as live code
    /// alone decides.
    Remount,
    /// That root is closed live (`Root::close`), after any check closed it
    /// in its own world (review r17, decision 3).
    CloseRoot,
    /// The second window is closed live, whole (`Pipeline::close`, then
    /// dropped): its effects, timer and mailbox end (review r18, decision 6).
    CloseWindow,
}

/// Where a check goes between two inputs, in the checking engine.
#[derive(Clone, Copy, Debug)]
enum Probe {
    None,
    Check,
    /// A check a row of which panics once the fork has written.
    Interrupted,
    /// A check cancelled at its `n`th cancellation point, inside a phase
    /// (as input arriving cancels one, ADR-0028).
    CancelAt(u64),
    /// A check whose render draws text only a check draws (Geist Mono at
    /// 800): the first use of a face and a variation is the check's. It
    /// reports a layout mismatch.
    Stray,
    /// A check whose disposal faults twice (S2): its render writes a
    /// logged map's live handle (the engine's copy of it) and parks two
    /// values whose drops panic and the app's `Rc` of the live views, held
    /// opaquely (as a closure an app clones into a handler holds them).
    /// With `pins` the views sit between the two faults (fail-stop, the
    /// old S2, forgot them there and pinned the live views for the rest of
    /// the run), else before both. Both faults are reported, in order, and
    /// everything is dropped. Checks on the thread are off after it.
    Teardown {
        pins: bool,
    },
    /// A check whose render reaches the app's root (review r17): resolves
    /// it (a poisoned one mounted anew in the check's world). It is the
    /// check's: the live root stays as live code left it.
    Speculative,
    /// [`Probe::Speculative`], then the check closes the live root and
    /// disposes of the live scope that owns it: a value's end outside the
    /// world that made it, refused, the check faulted (ADR-0035, D3, as
    /// revised by D008), and checks off from there. The live root and its
    /// scope stand.
    CloseRootChecked,
    /// A check whose render closes the second, live window explicitly
    /// (`Pipeline::close`): its disposal of the live window's signals is
    /// refused and the check faults (ADR-0035, D3); the live window stays
    /// open (review r17, decision 3; r18, decision 6).
    CloseWindowChecked,
    /// A check whose render lets go of the second, live window (the app's
    /// last owner of it): its drop queues the window's close, which runs
    /// live once the check has switched back (review r18, decision 4). The
    /// engine that never checks drops it live at the same step
    /// ([`Probe::LiveDropWindow`]).
    DropWindow,
    /// The never-checking engine's side of [`Probe::DropWindow`]: the app
    /// lets go of the second window live, at the same step. No check.
    LiveDropWindow,
}

/// A value a check parks whose drop panics.
struct Boom;

impl Drop for Boom {
    #[expect(clippy::panic, reason = "a generated destructor that panics")]
    fn drop(&mut self) {
        panic!("a parked value's drop fails");
    }
}

crate::engine_local! {
    /// What a check parks for its disposal ([`Probe::Teardown`]).
    [Fresh] static PARKED: RefCell<Vec<Box<dyn std::any::Any>>> = RefCell::new(Vec::new());
    /// A live handle in a logged map, which a teardown check's first write
    /// copies into its overlay (review r16, Opus I1).
    [Fork(log)] static HELD: RefCell<ForkMap<u64, crate::engine::AppHandle<dyn std::any::Any>>> = RefCell::default();
}

/// Sets its flag as it drops: a live value's end, seen.
struct Flagged(std::rc::Rc<Cell<bool>>);

impl Drop for Flagged {
    fn drop(&mut self) {
        self.0.set(true);
    }
}

/// The live ids this thread handed out so far, of every kind (turns,
/// interactions, focus handles, chunks pushed, recordings, mailboxes,
/// loans, …): each kind by where it is declared, and its count (the id's
/// place in its block, which is the count modulo the block, as blocks are
/// used up in order). Two engines on two threads lease different blocks;
/// the counts compare.
fn live_ids() -> Vec<String> {
    let leases = std::ptr::from_ref(&super::ID_BLOCKS_LEASED).addr();
    let block = 1_u64 << 16;
    let mut ids: Vec<String> = super::ID_CURSORS.with(|c| {
        c.borrow()
            .iter()
            .filter(|((_, _, _, l), c)| *l == leases && c.live != 0)
            .map(|((file, line, column, _), c)| format!("{file}:{line}:{column} {}", c.live % block))
            .collect()
    });
    ids.sort_unstable();
    ids
}

/// The chunk ids of `scene` (those pushed, numbered, by their place in
/// their block), and the faces and variations its glyphs name, by id.
fn scene_ids(scene: &crate::scene::Scene) -> (Vec<u64>, Vec<(u32, u16)>) {
    let pushed = 1_u64 << 63;
    let chunks = scene
        .chunks
        .iter()
        .map(|c| {
            if c.id.get() & pushed == 0 {
                c.id.get()
            } else {
                pushed | ((c.id.get() & !pushed) % (1 << 16))
            }
        })
        .collect();
    let mut faces: Vec<(u32, u16)> = scene
        .chunks
        .iter()
        .flat_map(|c| c.display.items.iter())
        .filter_map(|i| match i {
            crate::scene::Item::Glyph { key, .. } => Some((key.font, key.axes)),
            _ => None,
        })
        .collect();
    faces.sort_unstable();
    faces.dedup();
    (chunks, faces)
}

/// Run `inputs` on a page (a virtual list over a worker's view, made in a
/// scope that owns them and shared by the app behind an `Rc`, views
/// waiting on the list's claim, a counter button and an effect tracing
/// it) in an engine of its own, checking where `probes` say, and give
/// back what each step showed and the checks' reports.
#[expect(clippy::too_many_lines, reason = "one page, its inputs and what each step shows")]
fn differential(
    inputs: &[Input],
    probes: &[Probe],
    prefix: Option<&crate::compositor::input_log::InputLog>,
) -> (Vec<String>, Vec<String>, Option<String>) {
    use crate::app::Scenario;
    use crate::element::{IntoElement, div, text};
    use crate::list::{ListState, View, Views, virtual_each};
    use crate::reactive::{Collection, Scope};
    use crate::style::FontFamily;
    use crate::styled::Styled;
    use std::rc::Rc;
    const ROWS: u32 = 500;
    static KIND: super::IdKind = super::IdKind::new("v2 differential");
    let first_id = super::unique_id(&KIND);
    let c = Collection::new((0..ROWS).map(|v| v.wrapping_mul(13) % ROWS));
    let list = ListState::new(24.0);
    let view = crate::Signal::new(View::identity(ROWS));
    let count = crate::Signal::new(0_u32);
    let mono = crate::Signal::new(false);
    let traced = Rc::new(RefCell::new(Vec::new()));
    let t = Rc::clone(&traced);
    let effect = crate::reactive::Effect::new(move || t.borrow_mut().push(count.get()));
    // The views' live owner, and the app's `Rc` of them (a rebuild
    // closure an app clones into a handler holds them so).
    let mut owner = Some(Scope::new());
    let old: Rc<RefCell<Option<Rc<Views>>>> =
        Rc::new(RefCell::new(owner.as_ref().map(|o| {
            Rc::new(o.run(|| Views::new(&list, View::identity(ROWS), move |v: View| view.set(v))))
        })));
    let woken = Rc::new(RefCell::new(Vec::new()));
    let w = Rc::clone(&woken);
    let waiting =
        crate::engine::owned(|| Views::new(&list, View::identity(ROWS), move |v: View| w.borrow_mut().push(v.len())));
    let id = |v: &u32| u64::from(*v);
    // Whether a view arrived within `ms` milliseconds.
    let arrive = |ms: u32| {
        for _ in 0..ms {
            if crate::mailbox::deliver() {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        false
    };
    let shown = || old.borrow().clone();
    if let Some(o) = shown() {
        o.spawn(c.snapshot(), id, |_: &u32| true, Some(|a: &u32, b: &u32| b.cmp(a)));
    }
    assert!(arrive(10_000), "no view arrived");
    waiting.spawn(c.snapshot(), id, |_: &u32| true, Some(|a: &u32, b: &u32| a.cmp(b)));
    // A live value the engine itself copies into a check's world (review
    // r16): a logged map's entry. It ends with its live owner, at
    // `DropViews`.
    let held_dropped = Rc::new(Cell::new(false));
    let held: Rc<dyn std::any::Any> = Rc::new(Flagged(Rc::clone(&held_dropped)));
    let held_weak = Rc::downgrade(&held);
    HELD.with_borrow_mut(|h| h.replace(1, crate::engine::AppHandle::new(held)));
    // Ownerless constructors are refused, in both engines alike (review
    // r17, decision 5): a debug build panics, and nothing is left made.
    let refused = [
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            drop(Views::new(&list, View::identity(ROWS), |_: View| {}));
        }))
        .is_err(),
        std::panic::catch_unwind(|| drop(crate::mailbox::mailbox(|_: u32| {}))).is_err(),
        std::panic::catch_unwind(|| drop(crate::component::Root::new(|| crate::element::Element::Empty))).is_err(),
    ];
    assert_eq!(refused, [true; 3], "an ownerless constructor was not refused");
    // A root the app holds, in a scope of its own (review r17, decisions
    // 1 and 3): its state is the registry's, so what a check does to it
    // (resolves it poisoned, closes it, disposes of its scope) is the
    // check's.
    let fail = crate::Signal::new(false);
    let mut root_scope = Some(Scope::new());
    let app_root = Rc::new(root_scope.as_ref().map(|o| {
        o.run(|| {
            crate::component::Root::new(move || {
                crate::component::dynamic_view(
                    move || {
                        assert!(!fail.get(), "the app's root fails");
                    },
                    |()| text("app root"),
                )
            })
        })
    }));
    // What a check does to the app's root: `Some(false)` resolves it,
    // `Some(true)` resolves it, closes it and disposes of its scope.
    let speculative: Rc<Cell<Option<bool>>> = Rc::new(Cell::new(None));
    // A second window the app holds, whose work (an effect owning an
    // hour's timer) and mailbox are its own (review r18, decision 6).
    let second: Rc<RefCell<Option<crate::app::Pipeline>>> = Rc::new(RefCell::new(None));
    let mut second_mail = None;
    {
        let mut w = crate::app::Pipeline::new(|| text("second window").into_element(), false);
        w.act("second window's setup", || {
            second_mail = Some(crate::mailbox::mailbox(|_: u8| {}));
            // The window's own effect (no scope owns it), owning the timer.
            let _effect = crate::reactive::Effect::new(|| {
                let _hour = crate::clock::after(std::time::Duration::from_secs(3600), || {});
            });
        });
        second.replace(Some(w));
    }
    let second_mail = second_mail.expect("made in the second window");
    // What a check does to the second window: `Some(true)` closes it,
    // `Some(false)` lets go of it.
    let window_probe: Rc<Cell<Option<bool>>> = Rc::new(Cell::new(None));
    let trip = Rc::new(crate::list::view::RowInterruption::default());
    let stray = Rc::new(Cell::new(false));
    let teardown: Rc<Cell<Option<bool>>> = Rc::new(Cell::new(None));
    let (st, armed) = (list, Rc::clone(&trip));
    let (stray_ui, teardown_ui, old_ui) = (Rc::clone(&stray), Rc::clone(&teardown), Rc::clone(&old));
    let (spec_ui, root_ui) = (Rc::clone(&speculative), Rc::clone(&app_root));
    let (second_ui, window_probe_ui) = (Rc::clone(&second), Rc::clone(&window_probe));
    let root_scope_ui = root_scope;
    let ui = move || {
        let armed = Rc::clone(&armed);
        let only_checked = div()
            .font_family(FontFamily::GEIST_MONO)
            .font_weight(800)
            .child(text("only the check"))
            .display(move || {
                if super::forking() {
                    match window_probe_ui.take() {
                        Some(true) => {
                            if let Some(w) = second_ui.borrow_mut().as_mut() {
                                // The check's copy of the window closes; what
                                // its close says is the check's too.
                                drop(w.close());
                            }
                        }
                        Some(false) => drop(second_ui.borrow_mut().take()),
                        None => {}
                    }
                }
                // In a check only: text no live frame shows, and the parked values
                // whose disposal faults.
                if super::forking()
                    && let Some(ends) = spec_ui.take()
                {
                    if let Some(r) = root_ui.as_ref() {
                        let _ = r.resolve();
                        if ends {
                            r.close();
                        }
                    }
                    if ends && let Some(o) = root_scope_ui {
                        o.dispose();
                    }
                }
                if super::forking()
                    && let Some(pins) = teardown_ui.take()
                {
                    // The engine's own writes first: its copies of live
                    // handles, which the disposal drops past every fault.
                    // (The list's own scroll handle is written by every
                    // check's layout: its shadow shares the live callbacks.)
                    HELD.with_borrow_mut(|h| {
                        if let Some(copied) = h.get(&1).cloned() {
                            h.insert(1, copied);
                        }
                    });
                    let boom: Box<dyn std::any::Any> = Box::new(Boom);
                    let again: Box<dyn std::any::Any> = Box::new(Boom);
                    let views: Box<dyn std::any::Any> = Box::new(old_ui.borrow().clone());
                    PARKED.with_borrow_mut(|v| {
                        // Two faults, the views between or after them.
                        if pins {
                            v.extend([boom, views, again]);
                        } else {
                            v.extend([views, boom, again]);
                        }
                    });
                }
                SLAB.with_borrow_mut(|s| {
                    let handle = s.insert(7);
                    s.remove(handle);
                });
                if super::forking() && stray_ui.get() {
                    crate::Display::Block
                } else {
                    crate::Display::None
                }
            });
        let mono_text = crate::component::show(
            move || mono.get(),
            || {
                div()
                    .font_family(FontFamily::GEIST_MONO)
                    .font_weight(500)
                    .child(text("mono"))
                    .into_element()
            },
        );
        let row = move |row: crate::list::ListRow| {
            div().height(24.0).child(armed.text(move || {
                let shown = view.with(|v| v.row(usize::try_from(row.index()).unwrap_or(usize::MAX)));
                format!("row {shown:?}")
            }))
        };
        div()
            .width(300.0)
            .child(
                div()
                    .height(40.0)
                    .child(crate::text_bound(move || format!("count {}", count.get())))
                    .on_click(move |_| count.update(|n| *n += 1)),
            )
            .child(mono_text)
            .child(only_checked)
            .child(virtual_each(&st, || u64::from(ROWS), |i| i, row).height(360.0))
            .into_element()
    };
    let mut s = Scenario::measuring(ui, 300, 400, 1.0).expect("a scenario");
    s.check_cold(false);
    s.settle().expect("settled");
    if let Some(prefix) = prefix {
        s.resize(prefix.header.size.0, prefix.header.size.1)
            .expect("corpus size");
        crate::compositor::replay::replay_observed(&mut s, prefix);
        s.mail_as_arrived();
    }
    let mut seen = Vec::new();
    let mut reports = Vec::new();
    for (input, probe) in inputs.iter().zip(probes) {
        match probe {
            Probe::None => {}
            Probe::Check => reports.push(format!("{:?}", s.check_report())),
            Probe::CancelAt(n) => {
                super::log_slices(Some(*n));
                reports.push(format!("{:?}", s.check_report()));
                super::log_slices(None);
            }
            Probe::Interrupted => {
                trip.after.set(Some(super::fork_work_done()));
                reports.push(format!("{:?}", s.check_report()));
                trip.after.set(None);
            }
            Probe::Stray => {
                stray.set(true);
                reports.push(format!("{:?}", s.check_report()));
                stray.set(false);
            }
            Probe::Teardown { pins } => {
                teardown.set(Some(*pins));
                reports.push(format!("{:?}", s.check_report()));
                teardown.set(None);
            }
            Probe::Speculative | Probe::CloseRootChecked => {
                speculative.set(Some(matches!(probe, Probe::CloseRootChecked)));
                reports.push(format!("{:?}", s.check_report()));
                speculative.set(None);
            }
            Probe::CloseWindowChecked => {
                window_probe.set(Some(true));
                reports.push(format!("{:?}", s.check_report()));
                window_probe.set(None);
            }
            Probe::DropWindow => {
                window_probe.set(Some(false));
                reports.push(format!("{:?}", s.check_report()));
                window_probe.set(None);
            }
            Probe::LiveDropWindow => drop(second.borrow_mut().take()),
        }
        match *input {
            Input::Wheel(dy) => {
                s.hover(150.0, 200.0);
                seen.push(format!("wheel {}", s.wheel(dy)));
            }
            Input::Bump => {
                let _ = s.click(150.0, 20.0);
            }
            Input::Act(n) => s.act("act", || count.set(n)),
            Input::Mono => s.act("mono", || mono.set(true)),
            Input::Poison => {
                if let Some(r) = app_root.as_ref() {
                    fail.set(true);
                    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| r.resolve())).is_err();
                    fail.set(false);
                    seen.push(format!("root failed {failed} poisoned {}", r.is_poisoned()));
                }
            }
            Input::Remount => {
                if let Some(r) = app_root.as_ref() {
                    let was = r.is_poisoned();
                    let shown = !matches!(r.resolve(), crate::element::Element::Empty);
                    seen.push(format!(
                        "root was poisoned {was} shows {shown} poisoned {}",
                        r.is_poisoned()
                    ));
                }
            }
            Input::CloseRoot => {
                if let Some(r) = app_root.as_ref() {
                    let unmounts = crate::component::stats().unmounts;
                    r.close();
                    let shown = !matches!(r.resolve(), crate::element::Element::Empty);
                    seen.push(format!(
                        "root closed: unmounted {} shows {shown}",
                        crate::component::stats().unmounts > unmounts
                    ));
                }
            }
            Input::CloseWindow => {
                let closed = second.borrow_mut().take().map(|mut w| {
                    let closed = w.close();
                    drop(w);
                    closed
                });
                seen.push(format!("window closed {closed:?}"));
            }
            Input::Sort(desc) => {
                if let Some(o) = shown() {
                    o.spawn(
                        c.snapshot(),
                        id,
                        |_: &u32| true,
                        Some(move |a: &u32, b: &u32| if desc { b.cmp(a) } else { a.cmp(b) }),
                    );
                    assert!(arrive(10_000), "no view arrived");
                }
            }
            Input::DropViews => {
                if let Some(o) = owner.take() {
                    o.dispose();
                    drop(old.borrow_mut().take());
                    // The map's live owner lets go of its entry too.
                    HELD.with_borrow_mut(|h| h.forget(&1));
                    super::run_releases();
                    // Bounded: views a check pinned that never woke show
                    // as a difference, not a hang.
                    seen.push(format!("woke {}", arrive(3_000)));
                    seen.push(format!(
                        "held strong {} dropped {}",
                        held_weak.strong_count(),
                        held_dropped.get()
                    ));
                }
            }
        }
        s.settle().expect("settled");
        let (chunks, faces) = scene_ids(s.parts().0);
        seen.push(format!(
            "lent {} ids {:?} chunks {chunks:?} faces {faces:?}",
            list.is_lent(),
            live_ids()
        ));
        // The windows' work and focus, the mailboxes, the timers and the
        // hooks due, as the live registry holds them, and whether the
        // second window still takes mail (review r18, decision 6).
        seen.push(format!(
            "{} | {} | {} | post {} | second open {} takes mail {}",
            crate::focus::registry_summary(),
            crate::mailbox::registry_summary(),
            crate::clock::registry_summary(),
            crate::component::post_summary(),
            second.borrow().is_some(),
            second_mail.send(0).is_ok(),
        ));
        // The handles' state, as the registry holds it (review r17,
        // decision 1): the app's root and the views'.
        seen.push(format!(
            "root poisoned {} views failure {:?} waiting failure {:?}",
            app_root
                .as_ref()
                .as_ref()
                .is_some_and(crate::component::Root::is_poisoned),
            shown().map(|o| o.failure()),
            waiting.failure(),
        ));
        let g = crate::reactive::graph();
        let slab = SLAB.with_borrow_mut(|s| {
            let id = s.insert(0);
            s.remove(id);
            id
        });
        seen.push(format!(
            "id +{} slab {slab:?} node {:?} pending {} graph {} {} {} {} traced {:?} woken {:?} top {:?}\n{}",
            super::unique_id(&KIND).wrapping_sub(first_id),
            {
                let probe = crate::Signal::new(0_u8);
                let at = probe.node_id();
                probe.dispose();
                at
            },
            super::releases_pending(),
            g.signals,
            g.computeds,
            g.effects,
            g.subscriptions,
            traced.borrow(),
            woken.borrow(),
            list.window(),
            crate::inspect::dump(&s.pipeline().frame().snapshot()),
        ));
    }
    effect.dispose();
    if let Some(o) = owner {
        o.dispose();
    }
    if let Some(o) = root_scope.take() {
        o.dispose();
    }
    drop(second.borrow_mut().take());
    drop((old, waiting, s, app_root, second_mail));
    c.dispose();
    (seen, reports, trip.expected())
}

/// V2: the same generated inputs in two engines on threads of their own,
/// one never checking, the other checking (or checking and being
/// interrupted after its first write, cancelled inside a phase, drawing
/// what only a check draws, or faulting as it disposes of what it made) at
/// generated boundaries. Every live step after shows the same: input
/// outcomes, the laid-out frame, every kind of live id handed out (turns,
/// interactions, focus handles, chunks pushed, recordings, mailboxes,
/// loans, …), the scene's chunk ids and the face and variation ids its
/// glyphs name, graph sizes (no growth the checks left), the effect's
/// trace, the worker's views, whether the list's heights are lent, the
/// waiting views' wake and releases pending.
///
/// Most runs have a teardown fault followed, later, by the live owner's
/// end: the views' worker must close (the release closes it, ends the
/// loan and lets go of the claim in one), and the waiting views wake, in
/// the engine that faulted as in the one that never checked (ADR-0034,
/// S4). The teardown check first makes the engine copy live handles into
/// its world (a logged map's entry holding an `Rc`; every check's layout
/// writes the list's scroll handle and list state, whose shadows share the
/// live callbacks), then faults twice: as the live owners let go, the
/// entry ends (its strong count and drop flag compared), since
/// the disposal goes on past each fault (S2, review r16). Checks are off
/// on the thread after a fault: each later one reports skipped.
///
/// The reports are counted, up to a fault: an interrupted check reports
/// its panic, a cancelled one its cancellation, a stray one a mismatch,
/// a teardown its fault, and at least half of the plain ones stand (a
/// coverage floor: skipping every hard sample fails).
#[test]
fn checks_at_generated_boundaries_change_no_live_step() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus");
    let mut corpus = Vec::new();
    for area in ["dispatch", "list-window"] {
        let dir = root.join(area);
        let mut paths: Vec<_> = std::fs::read_dir(dir)
            .expect("corpus directory")
            .map(|entry| entry.expect("corpus entry").path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "log"))
            .collect();
        paths.sort();
        corpus.extend(paths);
    }
    let check = |seed: u64, prefix: Option<crate::compositor::input_log::InputLog>| {
        let mut rng = Rng::new(seed);
        let mut inputs = Vec::new();
        let mut probes = Vec::new();
        for _ in 0..12 {
            inputs.push(match rng.below(10) {
                0 | 1 => Input::Wheel(if rng.chance(0.5) { 240.0 } else { -120.0 }),
                2 => Input::Bump,
                3 => Input::Act(u32::try_from(rng.below(9)).unwrap_or(0)),
                4 => Input::Sort(rng.chance(0.5)),
                5 => Input::Mono,
                6 => Input::Poison,
                7 => Input::Remount,
                8 => Input::CloseWindow,
                _ => Input::DropViews,
            });
            probes.push(match rng.below(7) {
                0 => Probe::None,
                1 => Probe::Interrupted,
                2 => Probe::CancelAt(rng.below(40).saturating_add(1)),
                3 => Probe::Stray,
                4 => Probe::Speculative,
                _ => Probe::Check,
            });
        }
        // The r17 sequence in every run, before any teardown fault turns
        // checks off: the app's root poisoned live, a check that resolves
        // it (mounting it anew in its world), then the live remount; and
        // at the end a live close (review r17, decision 1). A check that
        // closes it and disposes of its scope faults (ADR-0035, D3), so
        // that one runs first in the runs below that have no other fault.
        inputs[0] = Input::Poison;
        probes[1] = Probe::Speculative;
        inputs[1] = Input::Remount;
        let last = inputs.len() - 1;
        probes[last] = Probe::Speculative;
        inputs[last] = Input::CloseRoot;
        // The r18 sequence, before any teardown fault turns checks off: a
        // check that closes the second window explicitly (the live one
        // stays open), then one that lets go of it (the live close after
        // the switch back), or a live whole-window close (review r18,
        // decision 6).
        // A check that closes the live window explicitly disposes of its
        // live signals: refused, the check faulted (ADR-0035, D3), and
        // checks off from there; in runs with no teardown fault, its live
        // close follows.
        if seed % 5 == 4 {
            probes[0] = Probe::CloseWindowChecked;
            inputs[2] = Input::CloseWindow;
        } else if seed % 5 == 3 {
            probes[1] = Probe::CloseRootChecked;
            inputs[2] = Input::CloseWindow;
        } else if seed.is_multiple_of(2) {
            probes[2] = Probe::DropWindow;
        } else {
            inputs[2] = Input::CloseWindow;
        }
        // A teardown fault in most runs (the panicking value first, so
        // the views are pinned, in most of those), then the owner's end
        // at or after it; the views live until then.
        if seed % 5 < 3 {
            let at = 3 + rng.index(5);
            probes[at] = Probe::Teardown { pins: seed % 3 != 2 };
            for i in &mut inputs[..at] {
                if matches!(i, Input::DropViews) {
                    *i = Input::Bump;
                }
            }
            // Before the last step, the live close of the app's root.
            let end = at + rng.index(inputs.len() - 1 - at);
            inputs[end] = Input::DropViews;
        }
        let (i, p) = (inputs.clone(), probes.clone());
        // The engine that never checks does live what a check's drop
        // queues live: the app lets go of the second window there.
        let plain: Vec<Probe> = p
            .iter()
            .map(|p| match p {
                Probe::DropWindow => Probe::LiveDropWindow,
                _ => Probe::None,
            })
            .collect();
        let control_prefix = prefix.clone();
        let (never, _, _) = std::thread::spawn(move || differential(&i, &plain, control_prefix.as_ref()))
            .join()
            .expect("the plain engine ran");
        let (i, p) = (inputs.clone(), probes.clone());
        let (checked, reports, row_fault) = std::thread::spawn(move || differential(&i, &p, prefix.as_ref()))
            .join()
            .expect("the checking engine ran");
        for (step, (got, want)) in checked.iter().zip(&never).enumerate() {
            assert_eq!(got, want, "seed {seed}, step {step}: {inputs:?} {probes:?}");
        }
        assert_eq!(checked.len(), never.len(), "seed {seed}");
        let probed: Vec<&Probe> = probes.iter().filter(|p| !matches!(p, Probe::None)).collect();
        assert_eq!(probed.len(), reports.len(), "seed {seed}: one report a check");
        let (mut off, mut plain, mut stood) = (false, 0, 0);
        for (probe, report) in probed.iter().zip(&reports) {
            let r = report.as_str();
            let fits = if off {
                r.starts_with("Skipped(")
            } else {
                match probe {
                    Probe::None => false,
                    Probe::Check => {
                        plain += 1;
                        stood += usize::from(r == "Ok");
                        true
                    }
                    Probe::Interrupted => row_fault
                        .as_ref()
                        .is_some_and(|msg| r == format!("Mismatch(Panicked({msg:?}))")),
                    Probe::CancelAt(_) => r == "Cancelled",
                    Probe::Stray => r.starts_with("Mismatch(Layout("),
                    // Its closes and dispose are its own world's: it
                    // stands, as a check whose render did nothing else.
                    Probe::Speculative | Probe::DropWindow => r == "Ok",
                    // Its close disposes of the live window's signals, or
                    // of the live root's nodes and scope: refused, a fault
                    // (ADR-0035, D3); checks off after.
                    Probe::CloseWindowChecked | Probe::CloseRootChecked => {
                        off = true;
                        r.starts_with("Faulted(") && r.contains("(Foreign of")
                    }
                    Probe::LiveDropWindow => false,
                    Probe::Teardown { .. } => {
                        off = true;
                        // Both parked faults, the second after the first.
                        r.starts_with("Faulted(")
                            && r.contains("(Disposal of PARKED): a parked value's drop fails")
                            && r.contains("then (Disposal of PARKED): a parked value's drop fails")
                    }
                }
            };
            assert!(fits, "seed {seed}: {probe:?} reported {r}: {reports:?}");
        }
        assert!(stood * 2 >= plain, "seed {seed}: the coverage floor: {reports:?}");
    };
    run_seeded(6, &[], |seed| check(seed, None));
    for (seed, path) in corpus.into_iter().enumerate() {
        eprintln!("field corpus {}", path.display());
        let text = std::fs::read_to_string(path).expect("field corpus input");
        let prefix = crate::compositor::input_log::InputLog::parse(&text).expect("field corpus log");
        check(u64::try_from(seed).expect("corpus seed"), Some(prefix));
    }
}

/// S10: a check cancelled midway (as the release sampler cancels one when
/// input arrives, F2) stops at its next cancellation point, reports
/// `Cancelled`, and leaves live as a check that never ran: the next live
/// step and the next check are as without it.
#[test]
fn a_check_cancelled_midway_reports_cancelled_and_changes_nothing_live() {
    use crate::app::Scenario;
    use crate::element::{IntoElement, div, text_bound};
    use crate::styled::Styled;
    use std::rc::Rc;
    let armed = Rc::new(Cell::new(false));
    let a = Rc::clone(&armed);
    // Whether the cancelled check built past its next point: the text binding
    // belongs to layout, after the structure source's cancellation point.
    let reached = Rc::new(Cell::new(false));
    let r = Rc::clone(&reached);
    let count = crate::Signal::new(0_u32);
    let ui = move || {
        let a = Rc::clone(&a);
        let r = Rc::clone(&r);
        div()
            .width(200.0)
            .child(crate::component::show(
                move || {
                    if a.get() && super::forking() {
                        a.set(false);
                        super::cancel_check();
                    }
                    true
                },
                move || {
                    let r = Rc::clone(&r);
                    text_bound(move || {
                        if super::forking() {
                            r.set(true);
                        }
                        format!("count {}", count.get())
                    })
                },
            ))
            .on_click(move |_| count.update(|n| *n += 1))
            .into_element()
    };
    let mut s = Scenario::measuring(ui, 200, 100, 1.0).expect("a scenario");
    s.check_cold(false);
    s.settle().expect("settled");
    let before = crate::inspect::dump(&s.pipeline().frame().snapshot());
    armed.set(true);
    reached.set(false);
    assert_eq!(s.check_report(), super::CheckReport::Cancelled);
    assert!(!armed.get(), "the check ran up to its cancellation");
    assert!(!reached.get(), "and stopped before evaluating the child's binding");
    assert_eq!(
        crate::inspect::dump(&s.pipeline().frame().snapshot()),
        before,
        "live is untouched"
    );
    assert_eq!(super::releases_pending(), 0, "nothing waits");
    let _ = s.click(100.0, 10.0);
    s.settle().expect("settled");
    assert_eq!(count.get(), 1, "the next input runs live");
    assert_eq!(s.check_report(), super::CheckReport::Ok, "the next check stands");
    assert!(reached.get(), "a check that stands builds the child");
}

// ── V6: gates ────────────────────────────────────────────────────────────────

/// The `p`th percentile of `samples` (sorted here), in microseconds.
/// A live pipeline a check lets go of ends whole, live, as one the app lets
/// go of live: its trackers' scope and their two render nodes too (V2
/// found the scope disposed in the check's world, so never live), not
/// only its window's close.
#[test]
fn a_live_pipeline_dropped_in_a_check_ends_as_a_live_drop() {
    use crate::element::{IntoElement, text};
    // The whole graph (its scopes and renders too: the trackers' scope is
    // one) and the cleanups its owners hold.
    let size = || (crate::reactive::graph(), crate::reactive::cleanups());
    let make = || crate::app::Pipeline::new(|| text("window").into_element(), false);
    // A live drop first: the arena as a pipeline made and ended leaves it.
    drop(make());
    super::run_releases();
    let live = size();
    let w = make();
    in_cold_frame(move || drop(w));
    super::run_releases();
    assert_eq!(size(), live, "a live pipeline a check let go of left nodes behind");
}

/// What a rich window left once it ended ([`rich_window_ends`]).
#[derive(Debug, PartialEq)]
struct Left {
    /// The reactive graph and its cleanups left.
    graph: (crate::reactive::Graph, usize),
    /// `BOUND` holds its two handles, and their flags.
    bound: (bool, bool),
    hovered: bool,
    focused: bool,
    /// The workers' closures still held (their tokens' extra counts).
    workers: usize,
    /// A send to its mailbox after, and the handler's count of deliveries.
    mail: (bool, u32),
    /// Every live id cursor its end moved.
    ids: Vec<String>,
}

/// A window with interactive nodes hovered and focused, a list with a
/// worker and a waiting view, a mailbox and a chart series, ended live or
/// inside a check (ADR-0035, Verification, V2), on a thread of its own: an
/// engine of its own.
fn rich_window_ends(in_check: bool) -> Left {
    std::thread::spawn(move || {
        use crate::element::{IntoElement, div};
        use crate::list::{ListState, View, Views};
        use crate::styled::Styled;
        use std::rc::Rc;
        use std::sync::Arc;
        let size = || (crate::reactive::graph(), crate::reactive::cleanups());
        let (hover, focus) = (crate::Interaction::new(), crate::Interaction::new());
        let mut s = crate::app::Scenario::measuring(
            move || {
                div()
                    .display(crate::Display::Flex)
                    .flex_direction(crate::FlexDirection::Column)
                    .child(div().width(40.0).height(40.0).interaction(hover))
                    .child(div().width(40.0).height(40.0).focusable().interaction(focus))
                    .into_element()
            },
            100,
            100,
            1.0,
        )
        .expect("a scenario");
        s.settle().expect("settled");
        let token = Arc::new(());
        let delivered = Rc::new(Cell::new(0_u32));
        let mut sender = None;
        let mut series = None;
        let mut views = None;
        let arrived = Rc::new(Cell::new(false));
        let (t, d, a) = (Arc::clone(&token), Rc::clone(&delivered), Rc::clone(&arrived));
        s.act("the window's work", || {
            let list = ListState::new(24.0);
            let rows = crate::reactive::Collection::new(0..2_000_u32);
            let shown = Views::new(&list, View::identity(2_000), move |_: View| a.set(true));
            let t2 = Arc::clone(&t);
            shown.spawn(
                rows.snapshot(),
                |v: &u32| u64::from(*v),
                move |_: &u32| {
                    let _ = &t2;
                    true
                },
                Some(|a: &u32, b: &u32| b.cmp(a)),
            );
            // A second view, its result left waiting in its mailbox.
            let waiting = Views::new(&list, View::identity(2_000), |_: View| {});
            waiting.spawn(
                rows.snapshot(),
                |v: &u32| u64::from(*v),
                move |_: &u32| {
                    let _ = &t;
                    true
                },
                Some(|a: &u32, b: &u32| a.cmp(b)),
            );
            views = Some((shown, waiting));
            sender = Some(crate::mailbox::mailbox(move |n: u32| d.set(d.get() + n)));
            let plot = crate::chunk::plot::series();
            plot.push(1, 2.0);
            series = Some(plot);
        });
        s.click(10.0, 60.0);
        s.settle().expect("settled");
        s.hover(10.0, 10.0);
        s.settle().expect("settled");
        assert_eq!(
            (hover.hovered(), focus.focused()),
            (true, true),
            "hovered and focused before"
        );
        let sender = sender.expect("made");
        assert!(sender.send(1).is_ok());
        // The shown view arrives (its loan of heights made), so both
        // engines drop the same window.
        for _ in 0..10_000 {
            let _ = crate::mailbox::deliver();
            if arrived.get() && delivered.get() == 1 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert!(arrived.get(), "no view arrived");
        assert_eq!(delivered.get(), 1, "the mailbox delivers while the window lives");
        // The window, its list's views and its chart, let go of together.
        // (How many turns the arrival took varies: ids compare from here.)
        let made = live_ids();
        let all = (s, views, series);
        if in_check {
            in_cold_frame(move || drop(all));
        } else {
            drop(all);
        }
        super::run_releases();
        // A worker cancelled ends its closure once it sees so.
        for _ in 0..2_000 {
            if Arc::strong_count(&token) == 1 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let sent = sender.send(2).is_ok();
        let _ = crate::mailbox::deliver();
        Left {
            graph: size(),
            bound: (hover.is_bound(), focus.is_bound()),
            hovered: hover.hovered(),
            focused: focus.focused(),
            workers: Arc::strong_count(&token) - 1,
            mail: (sent, delivered.get()),
            // The turns' own count aside: a turn runs as each worker's
            // outcome arrives, which is the outside world's timing.
            ids: live_ids()
                .into_iter()
                .filter(|id| !made.contains(id) && !id.starts_with("crates/gui/src/engine/turn.rs:"))
                .collect(),
        }
    })
    .join()
    .expect("ran")
}

/// A rich window a check lets go of ends as one the app lets go of live
/// (ADR-0035, V2): no signal, binding, flag, worker closure, delivery or
/// id is left or made that the live drop does not leave or make.
#[test]
fn a_rich_window_dropped_in_a_check_ends_as_a_live_drop() {
    let live = rich_window_ends(false);
    assert!(
        !live.hovered && !live.focused && live.workers == 0,
        "the live drop itself leaves something: {live:?}"
    );
    assert_eq!(rich_window_ends(true), live);
}

/// The median time of `runs` checks each running `f(k)` for the next `k`.
fn median_check(runs: usize, f: impl Fn(usize)) -> std::time::Duration {
    let mut samples: Vec<std::time::Duration> = (0..runs)
        .map(|k| {
            let at = std::time::Instant::now();
            in_cold_frame(|| f(k));
            at.elapsed()
        })
        .collect();
    samples.sort_unstable();
    samples.get(samples.len() / 2).copied().unwrap_or_default()
}

/// What a check's first write to one entry of a logged slab and of
/// `VIEWS` costs, with 10 and with 10,000 live entries (review r18,
/// decision 6): the entry, not the table. A check that writes one of
/// 10,000 live entries (a root's state, as `ROOTS` holds it), or asks one
/// of 10,000 live views for a build, copies that entry alone; its cost
/// over an empty check stays within a small factor of the same check over
/// 10 entries. The numbers are printed (`--nocapture`). (A check that
/// closes a live root faults since ADR-0035, D3: the slab's write is the
/// one the close made first.)
#[test]
fn a_checks_first_write_costs_the_entry_not_the_table() {
    use crate::list::{ListState, View, Views};
    use crate::reactive::{Collection, Scope};
    const RUNS: usize = 41;
    let measure = |n: usize| {
        let scope = Scope::new();
        let list = ListState::new(24.0);
        let (roots, views): (Vec<SlabId>, Vec<Views>) = scope.run(|| {
            (0..n)
                .map(|_| {
                    let entry = super::allocate(&SLAB, 0_u32);
                    (entry, Views::new(&list, View::identity(4), |_: View| {}))
                })
                .unzip()
        });
        let c = Collection::new(0..4_u32);
        let empty = median_check(RUNS, |_| {});
        let root = median_check(RUNS, |k| {
            SLAB.with_borrow(|s| s.write(roots[(k * 7919) % n], |v| *v = v.wrapping_add(1)));
        });
        let view = median_check(RUNS, |k| {
            views[(k * 7919) % n].spawn(
                c.snapshot(),
                |v: &u32| u64::from(*v),
                |_: &u32| true,
                None::<fn(&u32, &u32) -> std::cmp::Ordering>,
            );
        });
        SLAB.with_borrow_mut(|s| {
            roots.into_iter().for_each(|id| {
                let _ = s.remove(id);
            })
        });
        drop(views);
        scope.dispose();
        c.dispose();
        (empty, root.saturating_sub(empty), view.saturating_sub(empty))
    };
    let (empty_small, root_small, view_small) = measure(10);
    let (empty_large, root_large, view_large) = measure(10_000);
    println!(
        "first write, 10 entries: empty check {empty_small:?}, a root {root_small:?}, a view {view_small:?}; \
         10,000 entries: empty check {empty_large:?}, a root {root_large:?}, a view {view_large:?}"
    );
    // The entry, not the table: a copy of 10,000 entries would cost 1,000
    // times one; noise on a busy machine stays well under 8.
    let floor = std::time::Duration::from_micros(50);
    assert!(
        root_large <= root_small.max(floor) * 8,
        "a root's first write grew with the table: {root_small:?} at 10, {root_large:?} at 10,000"
    );
    assert!(
        view_large <= view_small.max(floor) * 8,
        "a view's first write grew with the table: {view_small:?} at 10, {view_large:?} at 10,000"
    );
}

fn percentile(samples: &mut [std::time::Duration], p: usize) -> u128 {
    samples.sort_unstable();
    let at = (samples.len().saturating_mul(p) / 100).min(samples.len().saturating_sub(1));
    samples.get(at).map_or(0, std::time::Duration::as_micros)
}

/// V6: the check's costs at scale, in an optimized build with the check
/// compiled in (`CARGO_PROFILE_RELEASE_DEBUG_ASSERTIONS=true cargo test -p
/// gui --lib --release -- --ignored v6_gates --nocapture
/// --test-threads=1`). Asserted: what a check touches is the records written,
/// not the data's size; one key written 1,000 times copies once; repeated
/// checks retain nothing; and an input arriving during a page check waits
/// at most the ADR-0028 budget (the longest slice between two
/// cancellation points, resolve, layout and paint included, plus the
/// teardown after one), in thread CPU time.
#[test]
#[ignore = "a measurement: run in an optimized build, alone"]
fn v6_gates() {
    use std::time::Instant;
    const N: u64 = 1_000_000;
    crate::engine_local! {
        [Fork(log)] static BIG: RefCell<ForkMap<u64, u64>> = RefCell::default();
        [Fork(log)] static ONE: RefCell<ForkMap<u64, Vec<u64>>> = RefCell::default();
        [Fork(log)] static ROWS: RefCell<ForkSlab<u64>> = RefCell::default();
    }
    // A million-key map, a million-entry slab: one write each in a check.
    BIG.with_borrow_mut(|m| {
        for k in 0..N {
            let _was = m.insert(k, k);
        }
    });
    let ids: Vec<SlabId> = ROWS.with_borrow_mut(|s| (0..N).map(|v| s.insert(v)).collect());
    let mut times = Vec::new();
    let mut touched = Vec::new();
    for i in 0..50_u64 {
        let before = super::fork_work_done();
        let at = Instant::now();
        in_cold_frame(|| {
            let _was = BIG.with_borrow_mut(|m| m.insert(i, 0));
            let id = ids[usize::try_from(i).unwrap_or(0)];
            ROWS.with_borrow(|s| s.write(id, |v| *v = 0));
        });
        times.push(at.elapsed());
        touched.push(super::fork_work_done() - before);
    }
    let max_touched = touched.iter().copied().max().unwrap_or(0);
    println!(
        "V6 million-key map + million-entry slab, one write each: p50 {} us, p99 {} us, records touched (entry included) max {max_touched} of {}",
        percentile(&mut times.clone(), 50),
        percentile(&mut times, 99),
        2 * N
    );
    assert!(
        max_touched < 1_000,
        "a check touches what it writes, not the data: {max_touched}"
    );
    // A large value written 1,000 times under one key: one copy.
    ONE.with_borrow_mut(|m| drop(m.insert(1, (0..100_000).collect())));
    let before = super::fork_work_done();
    let at = Instant::now();
    in_cold_frame(|| {
        for i in 0..1_000 {
            ONE.with_borrow_mut(|m| m.entry_mut(1).push(i));
        }
    });
    let (spent, copies) = (at.elapsed(), super::fork_work_done() - before);
    println!(
        "V6 one key of 100,000 written 1,000 times: {} us, records touched {copies}",
        spent.as_micros()
    );
    assert!(
        copies < 100,
        "one copy of the key, however often it is written: {copies}"
    );
    // A million-key memo (`Keyed`): one key asked for in a check.
    let memo = crate::holder::Keyed::<u64, u64>::new();
    for k in 0..N {
        let _v = memo.get(&k, || k);
    }
    let mut times = Vec::new();
    let mut touched = Vec::new();
    for i in 0..50_u64 {
        let before = super::fork_work_done();
        let at = Instant::now();
        in_cold_frame(|| {
            let _new = memo.get(&N.wrapping_add(i), || i);
            let _old = memo.get(&i, || 0);
        });
        times.push(at.elapsed());
        touched.push(super::fork_work_done() - before);
    }
    let max_touched = touched.iter().copied().max().unwrap_or(0);
    println!(
        "V6 a million-key memo, one new key and one kept key per check: p50 {} us, p99 {} us, records touched max {max_touched} of {N}",
        percentile(&mut times.clone(), 50),
        percentile(&mut times, 99),
    );
    assert!(
        max_touched < 1_000,
        "a memo check touches what it writes: {max_touched}"
    );
    assert_eq!(memo.peek(&N), None, "the check's key is the check's");
    // Repeated checks of a page with a million-row list, plain and with a
    // worker whose view the list shows and a claimant waiting on the
    // list's heights: the gate, and nothing retained.
    for worker in [false, true] {
        let page = std::thread::spawn(move || page_checks(N, worker))
            .join()
            .expect("the page ran");
        let Page {
            mut times,
            reports,
            held,
            same_graph,
            touched,
            mut waited,
            cancelled,
            mut slices,
            mut torn,
            points,
            mut whole,
        } = page;
        let waited_p99 = percentile(&mut waited, 99);
        println!(
            "V6 input arriving during a check of that page (100, at 0 to 1.5 ms in, wall time on this machine as loaded): {cancelled} cancelled; input waited p50 {} us, p99 {waited_p99} us, max {} us",
            percentile(&mut waited.clone(), 50),
            percentile(&mut waited, 100),
        );
        let (slice_p99, torn_p99) = (percentile(&mut slices, 99), percentile(&mut torn, 99));
        println!(
            "V6 the same page in thread CPU time: a whole check p50 {} us, p99 {} us (what input waited with no cancellation point); {points} cancellation points a check; longest uninterruptible slice p50 {} us, p99 {slice_p99} us; cancel to live back p50 {} us, p99 {torn_p99} us; most input waits p99 {} us (ADR-0028 gate: +2,000 us)",
            percentile(&mut whole.clone(), 50),
            percentile(&mut whole, 99),
            percentile(&mut slices.clone(), 50),
            percentile(&mut torn.clone(), 50),
            slice_p99.saturating_add(torn_p99),
        );
        let stood = reports.iter().filter(|r| **r == super::CheckReport::Ok).count();
        let mut warm: Vec<_> = times.get(10..).unwrap_or_default().to_vec();
        println!(
            "V6 a page with a million-row list{}, 100 checks: {stood} stood; p50 {} us, p99 {} us, p99 after 10 warm-up checks {} us (ADR-0028 budget for the first input after idle: +2,000 us); allocations per check: first {}, last {}; records touched max {}; graph unchanged: {same_graph}",
            if worker {
                ", a worker and a waiting claimant"
            } else {
                ""
            },
            percentile(&mut times.clone(), 50),
            percentile(&mut times, 99),
            percentile(&mut warm, 99),
            held.first().copied().unwrap_or(0),
            held.last().copied().unwrap_or(0),
            touched.iter().max().copied().unwrap_or(0),
        );
        assert_eq!(stood, 100, "every check stood: {reports:?}");
        assert!(same_graph, "the checks left no reactive node or link");
        assert!(
            slice_p99.saturating_add(torn_p99) <= 2_000,
            "input waits at most 2 ms of the check's work at p99 (ADR-0028): slice {slice_p99} us + teardown {torn_p99} us"
        );
    }
}

/// What [`page_checks`] measured.
struct Page {
    times: Vec<std::time::Duration>,
    reports: Vec<super::CheckReport>,
    held: Vec<u64>,
    same_graph: bool,
    touched: Vec<u64>,
    /// What input arriving during a check waited for it: from its arrival
    /// to the live world back (zero if the check had ended).
    waited: Vec<std::time::Duration>,
    /// Checks the arriving input cancelled.
    cancelled: usize,
    /// Per check, the longest thread CPU time between two cancellation
    /// points: the most input arriving in it waits before the check stops.
    slices: Vec<std::time::Duration>,
    /// Per cancelled check, the thread CPU time from the cancel to the
    /// live world back.
    torn: Vec<std::time::Duration>,
    /// Cancellation points a check passes.
    points: u64,
    /// Per check, its whole thread CPU time: what input would wait with
    /// no cancellation point.
    whole: Vec<std::time::Duration>,
}

/// 100 checks of a page with an `n`-row virtual list; with `worker`, the
/// list shows a worker's order of the rows and a second view waits on the
/// list's heights (a claimant).
fn page_checks(n: u64, worker: bool) -> Page {
    use crate::element::{IntoElement, div};
    use crate::list::{ListState, View, Views, virtual_each};
    use crate::reactive::Collection;
    use crate::styled::Styled;
    use std::time::Instant;
    let list = ListState::new(24.0);
    let rows = u32::try_from(n).unwrap_or(u32::MAX);
    let view = crate::Signal::new(View::identity(rows));
    let mut keep = Vec::new();
    let c = Collection::new(0..rows);
    if worker {
        let arrive = || {
            for _ in 0..60_000 {
                if crate::mailbox::deliver() {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            panic!("no view arrived");
        };
        let shown = crate::engine::owned(|| Views::new(&list, View::identity(rows), move |v: View| view.set(v)));
        shown.spawn(
            c.snapshot(),
            |v: &u32| u64::from(*v),
            |_: &u32| true,
            Some(|a: &u32, b: &u32| b.cmp(a)),
        );
        arrive();
        let waiting = crate::engine::owned(|| Views::new(&list, View::identity(rows), |_: View| {}));
        waiting.spawn(
            c.snapshot(),
            |v: &u32| u64::from(*v),
            |_: &u32| true,
            Some(|a: &u32, b: &u32| a.cmp(b)),
        );
        keep.push(shown);
        keep.push(waiting);
    }
    let ui = move || {
        let row = move |r: crate::list::ListRow| {
            crate::text_bound(move || {
                let shown = view.with(|v| v.row(usize::try_from(r.index()).unwrap_or(usize::MAX)));
                format!("row {shown:?}")
            })
        };
        div()
            .width(300.0)
            .child(virtual_each(&list, move || n, |i| i, row).height(400.0))
            .into_element()
    };
    let mut s = crate::app::Scenario::measuring(ui, 300, 400, 1.0).expect("a scenario");
    s.check_cold(false);
    s.settle().expect("settled");
    let graph = crate::reactive::graph();
    let mut page = Page {
        times: Vec::new(),
        reports: Vec::new(),
        held: Vec::new(),
        same_graph: false,
        touched: Vec::new(),
        waited: Vec::new(),
        cancelled: 0,
        slices: Vec::new(),
        torn: Vec::new(),
        points: 0,
        whole: Vec::new(),
    };
    let mut points = 0;
    for _ in 0..100 {
        let before = super::fork_work_done();
        super::log_slices(None);
        let at = Instant::now();
        let (_, started) = super::slices();
        let (report, allocations) = crate::heap::allocations(|| s.check_report());
        page.times.push(at.elapsed());
        let (log, ended) = super::slices();
        if let (Some(a), Some(b)) = (started, ended) {
            page.whole.push(b.saturating_sub(a));
        }
        page.slices.push(log.max);
        points = log.seen;
        page.touched.push(super::fork_work_done() - before);
        page.reports.push(report);
        page.held.push(allocations);
    }
    // Cancelled at each of its cancellation points in turn: the thread CPU
    // time from the cancel to the live world back (the teardown).
    for i in 0..100_u64 {
        super::log_slices(Some(i % points.max(1) + 1));
        let report = s.check_report();
        let (log, now) = super::slices();
        if let (Some(fired), Some(now)) = (log.fired, now) {
            page.torn.push(now.saturating_sub(fired));
        }
        assert_eq!(report, super::CheckReport::Cancelled, "cancelled at point {i}");
    }
    page.points = points;
    // Input arriving during a check (ADR-0028's gate): from another
    // thread, at a generated moment, the check is cancelled; what input
    // waits is from that moment to the live world back.
    let mut rng = Rng::new(0x5eed);
    for _ in 0..100 {
        let flag = super::CancelFlag::default();
        let delay = std::time::Duration::from_micros(rng.below(1_500));
        let (f, set) = (flag.clone(), std::sync::Arc::new(std::sync::Mutex::new(None)));
        let at = std::sync::Arc::clone(&set);
        let input = std::thread::spawn(move || {
            std::thread::sleep(delay);
            f.cancel();
            if let Ok(mut at) = at.lock() {
                *at = Some(Instant::now());
            }
        });
        let report = s.check_report_cancelled_by(&flag);
        let back = Instant::now();
        let _joined = input.join();
        let arrived = set.lock().ok().and_then(|a| *a);
        page.waited
            .push(arrived.map_or(std::time::Duration::ZERO, |a| back.saturating_duration_since(a)));
        if report == super::CheckReport::Cancelled {
            page.cancelled = page.cancelled.saturating_add(1);
        }
    }
    page.same_graph = graph == crate::reactive::graph();
    drop((keep, s));
    c.dispose();
    page
}
