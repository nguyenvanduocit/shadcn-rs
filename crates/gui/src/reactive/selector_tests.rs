//! `Selector`'s guarantees (D226): a move re-runs the readers of the two
//! keys it touches, the failure classes it meets (docs/failure-classes.md
//! 1, 2, 3, 5, 12, 13), and a seeded comparison with a value that
//! recomputes every answer, which a broken `set` fails.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::super::{Effect, Scope, Signal, batch, graph};
use super::{SWEEP_FROM, Selector, broken_set};

fn caught<R>(f: impl FnOnce() -> R) -> Result<R, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).map_err(|e| {
        e.downcast_ref::<String>()
            .cloned()
            .or_else(|| e.downcast_ref::<&str>().map(|s| (*s).to_owned()))
            .unwrap_or_default()
    })
}

/// A reader's runs and last answer.
type Probe = (Rc<Cell<u32>>, Rc<Cell<bool>>);

/// One effect per key reading `is(&k)`, counting its runs and keeping its
/// last answer.
fn readers(s: Selector<u32>, keys: u32) -> Vec<Probe> {
    (0..keys)
        .map(|k| {
            let (runs, seen) = (Rc::new(Cell::new(0_u32)), Rc::new(Cell::new(false)));
            let (r, v) = (Rc::clone(&runs), Rc::clone(&seen));
            Effect::new(move || {
                v.set(s.is(&k));
                r.set(r.get().saturating_add(1));
            });
            (runs, seen)
        })
        .collect()
}

fn runs(r: &[Probe]) -> Vec<u32> {
    r.iter().map(|(n, _)| n.get()).collect()
}

#[test]
fn a_move_reruns_only_the_readers_of_the_old_and_the_new_key() {
    let scope = Scope::new();
    scope.run(|| {
        let s = Selector::new();
        let r = readers(s, 100);
        assert!(runs(&r).iter().all(|&n| n == 1));
        s.set(Some(3));
        let after: Vec<u32> = (0..100).map(|k| if k == 3 { 2 } else { 1 }).collect();
        assert_eq!(runs(&r), after);
        s.set(Some(7));
        assert_eq!((r[3].0.get(), r[7].0.get(), r[5].0.get()), (3, 2, 1));
        assert!(!r[3].1.get() && r[7].1.get());
        s.set(Some(7));
        assert_eq!(r[7].0.get(), 2, "an equal set runs nothing");
        s.set(None);
        assert_eq!((r[7].0.get(), r[7].1.get()), (3, false));
        assert_eq!(s.get_untracked(), None);
    });
    scope.dispose();
    assert_eq!(
        graph(),
        super::super::Graph::default(),
        "the scope took the flags with it"
    );
}

#[test]
fn a_reader_of_the_whole_value_runs_on_every_move_and_an_untracked_is_makes_no_flag() {
    let s = Selector::new();
    let whole = Rc::new(Cell::new(0_u32));
    let w = Rc::clone(&whole);
    let _e = Effect::new(move || {
        let _seen = s.get();
        w.set(w.get().saturating_add(1));
    });
    for k in [1_u32, 2, 3] {
        s.set(Some(k));
    }
    assert_eq!(whole.get(), 4);
    assert!(s.is(&3) && !s.is(&2));
    assert_eq!(s.flags_held(), 0, "outside a reader no flag is made");
    s.dispose();
}

/// Class 1: a reader that panics as its key turns on. The other key's
/// reader still turns off in the same move, and the next move behaves as
/// if the panicking run were absent.
#[test]
fn a_reader_that_panics_on_its_flip_leaves_the_other_flip_and_the_next_move_whole() {
    let s = Selector::new();
    s.set(Some(0_u32));
    let zero = Rc::new(Cell::new(true));
    let z = Rc::clone(&zero);
    let _a = Effect::new(move || z.set(s.is(&0)));
    let blow = Rc::new(Cell::new(true));
    let b = Rc::clone(&blow);
    let one = Rc::new(Cell::new(false));
    let o = Rc::clone(&one);
    let _b = Effect::new(move || {
        let on = s.is(&1);
        if on && b.replace(false) {
            panic!("reader panics as its key turns on");
        }
        o.set(on);
    });
    assert!(
        caught(|| s.set(Some(1))).is_err(),
        "the reader's panic reaches the writer"
    );
    assert_eq!(s.get_untracked(), Some(1));
    assert!(!zero.get(), "the old key's reader ran in the same move");
    s.set(Some(0));
    assert!(zero.get() && !one.get());
    s.set(Some(1));
    assert!(
        one.get() && !zero.get(),
        "the reader that panicked follows its key again"
    );
}

/// Class 1 and 5: a key whose `PartialEq` panics inside `set`. Nothing is
/// written: the value and every flag stay as they were.
#[test]
fn a_key_whose_eq_panics_in_set_writes_nothing() {
    #[derive(Clone, Debug)]
    struct Key(u32, bool);
    impl std::hash::Hash for Key {
        fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
            self.0.hash(state);
        }
    }
    impl PartialEq for Key {
        fn eq(&self, other: &Self) -> bool {
            assert!(!(self.1 || other.1), "eq panics");
            self.0 == other.0
        }
    }
    impl Eq for Key {}
    let s = Selector::new();
    s.set(Some(Key(1, false)));
    let seen = Rc::new(Cell::new(false));
    let v = Rc::clone(&seen);
    let _e = Effect::new(move || v.set(s.is(&Key(1, false))));
    assert!(seen.get());
    assert!(caught(|| s.set(Some(Key(2, true)))).is_err());
    assert_eq!(s.get_untracked().map(|k| k.0), Some(1));
    assert!(seen.get(), "the flag kept its answer");
    s.set(Some(Key(2, false)));
    assert!(!seen.get());
}

/// Class 2: a reader that moves the selection as its key turns on. The
/// write lands after the move it reacts to, and every flag ends on the
/// final value.
#[test]
fn a_reader_that_sets_again_as_its_key_turns_on_ends_on_the_last_value() {
    let s = Selector::new();
    let r = readers(s, 4);
    let _hop = Effect::new(move || {
        if s.is(&1) {
            s.set(Some(2));
        }
    });
    s.set(Some(1));
    assert_eq!(s.get_untracked(), Some(2));
    let seen: Vec<bool> = r.iter().map(|(_, v)| v.get()).collect();
    assert_eq!(seen, [false, false, true, false]);
}

/// Class 3: a reader disposed while it runs, the selector disposed while
/// readers live, and a read after that, which faults naming where the
/// selector was made.
#[test]
fn disposal_mid_run_and_after_leaves_no_flag_and_a_later_read_faults() {
    let s = Selector::new();
    let own = Scope::new();
    let gone = own;
    own.run(|| {
        Effect::new(move || {
            if s.is(&5) {
                gone.dispose();
            }
        });
    });
    assert_eq!(s.flags_held(), 1);
    s.set(Some(5));
    assert!(!own.is_alive());
    s.set(Some(6));
    s.set(Some(5));
    let later = Rc::new(Cell::new(0_u32));
    let l = Rc::clone(&later);
    let reader = Scope::new();
    reader.run(|| {
        Effect::new(move || {
            let _read = caught(|| s.is(&1));
            l.set(l.get().saturating_add(1));
        });
    });
    s.dispose();
    let fault = caught(|| s.is(&1)).expect_err("a read after dispose faults");
    assert!(
        fault.contains("disposed") && fault.contains("selector_tests.rs"),
        "the fault names where the selector was made: {fault}"
    );
    assert!(caught(|| s.set(Some(1))).is_err(), "a write after dispose faults");
    reader.dispose();
    assert_eq!(graph().signals, 0, "no flag outlives its selector");
}

/// Class 12: a check reads a live selector without writing its map.
#[cfg(debug_assertions)]
#[test]
fn a_check_reads_a_live_selector_without_making_a_live_flag() {
    let s = Selector::new();
    s.set(Some(9_u32));
    let answer = crate::testing::in_check(move || {
        let c = super::super::Computed::new(move || s.is(&9));
        c.get()
    });
    assert!(answer);
    assert_eq!(s.flags_held(), 0, "the check made no flag in the live map");
    s.dispose();
}

/// Class 13: readers mount and unmount over many keys; the map follows
/// those mounted at once, never every key read.
#[test]
fn flags_follow_the_readers_mounted_not_every_key_read() {
    let s = Selector::new();
    let mut peak = 0_usize;
    for round in 0..200_u32 {
        let rows = Scope::new();
        rows.run(|| {
            for k in 0..10 {
                let key = round.saturating_mul(10).saturating_add(k);
                Effect::new(move || {
                    let _read = s.is(&key);
                });
            }
        });
        peak = peak.max(10);
        assert!(
            s.flags_held() <= peak.saturating_mul(2).saturating_add(SWEEP_FROM),
            "round {round}: {} flags for {peak} readers",
            s.flags_held()
        );
        rows.dispose();
    }
    s.dispose();
    assert_eq!(graph().signals, 0);
}

/// The ids of `n` signals made now (slot and generation): what a run's
/// later id stream looks like (ADR-0034, S6).
fn next_ids(n: usize) -> Vec<(usize, u32)> {
    (0..n).map(|_| Signal::new(0_u8).key()).collect()
}

/// `f` run on four threads (each its own arena and its own hash seeds):
/// whether every run gave the same result.
fn same_on_threads<R: PartialEq + Send + std::fmt::Debug + 'static>(f: fn() -> R) -> Result<R, Vec<R>> {
    let runs: Vec<R> = (0..4)
        .map(|_| std::thread::spawn(f))
        .collect::<Vec<_>>()
        .into_iter()
        .map(|t| t.join().expect("a run"))
        .collect();
    let mut all = runs.into_iter();
    let first = all.next().expect("four runs");
    let rest: Vec<R> = all.collect();
    if rest.iter().all(|r| *r == first) {
        Ok(first)
    } else {
        Err(std::iter::once(first).chain(rest).collect())
    }
}

/// Class 4 (Reviewer A, ENGINE-COST r1): flags let go by a sweep or by the
/// selector's end are disposed in a fixed order, so the ids made after
/// are the same in every run, whatever the map's hash seed. Before, both
/// went in `HashMap` order, and the arena's free list handed their slots
/// out in that order.
#[test]
fn flags_let_go_leave_the_same_id_stream_in_every_run() {
    fn swept() -> Vec<(usize, u32)> {
        let s = Selector::new();
        let rows = Scope::new();
        rows.run(|| {
            for k in 0..32_u32 {
                Effect::new(move || {
                    let _read = s.is(&k);
                });
            }
        });
        rows.dispose();
        let last = Scope::new();
        last.run(|| {
            Effect::new(move || {
                let _read = s.is(&1000);
            });
        });
        next_ids(32)
    }
    fn released() -> Vec<(usize, u32)> {
        let owner = Scope::new();
        let rows = Scope::new();
        owner.run(|| {
            let s = Selector::new();
            rows.run(|| {
                for k in 0..32_u32 {
                    Effect::new(move || {
                        let _read = s.is(&k);
                    });
                }
            });
        });
        rows.dispose();
        owner.dispose();
        next_ids(32)
    }
    let (swept, released) = (same_on_threads(swept).is_ok(), same_on_threads(released).is_ok());
    assert_eq!(
        (swept, released),
        (true, true),
        "(sweep, release) gave the same id stream in every run"
    );
}

/// xorshift64*: the same sequence for a seed on every machine.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let r = self.0.wrapping_mul(0x2545_F491_4F6C_DD1D);
        let n = u64::try_from(n.max(1)).unwrap_or(1);
        usize::try_from(r.checked_rem(n).unwrap_or(0)).unwrap_or(0)
    }
}

/// What a reader reads: one key's answer, the whole value, or both.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Read {
    Is(u32),
    Get,
    Both(u32),
}

impl Read {
    /// Whether it reads the whole value.
    fn whole(self) -> bool {
        !matches!(self, Self::Is(_))
    }
}

/// A reader's answer: its key's flag, and the whole value when it reads it.
type Answer = (Option<bool>, Option<u32>);

/// A reader: a scope with one effect reading as its [`Read`] says, its
/// runs and last answer.
struct Reader {
    read: Read,
    scope: Scope,
    runs: Rc<Cell<u32>>,
    seen: Rc<RefCell<Option<Answer>>>,
    alive: bool,
}

fn mount(s: Selector<u32>, read: Read) -> Reader {
    let scope = Scope::new();
    let (runs, seen) = (Rc::new(Cell::new(0_u32)), Rc::new(RefCell::new(None)));
    let (r, v) = (Rc::clone(&runs), Rc::clone(&seen));
    scope.run(|| {
        Effect::new(move || {
            let answer = match read {
                Read::Is(k) => (Some(s.is(&k)), None),
                Read::Get => (None, s.get()),
                Read::Both(k) => (Some(s.is(&k)), s.get()),
            };
            *v.borrow_mut() = Some(answer);
            r.set(r.get().saturating_add(1));
        });
    });
    Reader {
        read,
        scope,
        runs,
        seen,
        alive: true,
    }
}

/// What a reader answers when `value` is selected.
fn oracle(read: Read, value: Option<u32>) -> Answer {
    match read {
        Read::Is(k) => (Some(value == Some(k)), None),
        Read::Get => (None, value),
        Read::Both(k) => (Some(value == Some(k)), value),
    }
}

fn pick(rng: &mut Rng, keys: usize) -> Read {
    let k = u32::try_from(rng.below(keys)).unwrap_or(0);
    match rng.below(8) {
        0 => Read::Get,
        1 => Read::Both(k),
        _ => Read::Is(k),
    }
}

/// What a seeded run found wrong (`None`: nothing), and the ids of the
/// nodes it made after each step (its id stream).
type Outcome = (Option<String>, Vec<(usize, u32)>);

/// One seeded run: readers mount and unmount, sets land alone and in
/// batches, and after every step each live reader ran exactly when its
/// answer changed and holds the answer a full recompute gives; the map
/// stays within its bound; an untracked `is` answers as the oracle and
/// makes no flag; the selector disposed mid-run runs no reader and faults
/// on a later read. Each step ends by making one node, whose id goes in
/// the run's id stream (compared across threads: class 4).
fn seeded_selector(seed: u64) -> Outcome {
    let mut rng = Rng(seed.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let keys = 2_usize.saturating_add(rng.below(30));
    let key = |rng: &mut Rng| u32::try_from(rng.below(keys)).unwrap_or(0);
    let s: Selector<u32> = Selector::new();
    let mut value: Option<u32> = None;
    let mut readers: Vec<Reader> = (0..rng.below(20)).map(|_| mount(s, pick(&mut rng, keys))).collect();
    let mut why: Option<String> = None;
    let mut made: Vec<Signal<u8>> = Vec::new();
    let mut disposed = false;
    for step in 0..80 {
        match rng.below(10) {
            0 => readers.push(mount(s, pick(&mut rng, keys))),
            1 => {
                let at = rng.below(readers.len().max(1));
                if let Some(r) = readers.get_mut(at) {
                    r.scope.dispose();
                    r.alive = false;
                }
            }
            2 => {
                // An untracked `is`: the oracle's answer, and no flag made.
                let k = key(&mut rng);
                let held = s.flags_held();
                if s.is(&k) != (value == Some(k)) || s.flags_held() != held {
                    why.get_or_insert_with(|| format!("step {step}: untracked is({k}) with {value:?}"));
                }
            }
            3 if rng.below(10) == 0 => {
                // The selector disposed with readers live: none runs, and
                // a read or write after faults.
                let before: Vec<u32> = readers.iter().map(|r| r.runs.get()).collect();
                s.dispose();
                disposed = true;
                let ran = readers.iter().zip(&before).any(|(r, &b)| r.runs.get() != b);
                let reads = caught(|| s.is(&0)).is_err() && caught(|| s.get_untracked()).is_err();
                if ran || !reads || caught(|| s.set(None)).is_ok() {
                    why.get_or_insert_with(|| {
                        format!("step {step}: disposed mid-run: a reader ran {ran}, reads fault {reads}")
                    });
                }
                break;
            }
            _ => {}
        }
        let before: Vec<u32> = readers.iter().map(|r| r.runs.get()).collect();
        let was = value;
        let sets = 1_usize.saturating_add(rng.below(3));
        let mut write = |rng: &mut Rng| {
            let next = (rng.below(5) != 0).then(|| key(rng));
            value = next;
            s.set(next);
        };
        if sets == 1 {
            write(&mut rng);
        } else {
            batch(|| {
                for _ in 0..sets {
                    write(&mut rng);
                }
            });
        }
        for (n, (r, &b)) in readers.iter().zip(&before).enumerate() {
            let ran = r.runs.get().saturating_sub(b);
            let changed = oracle(r.read, was) != oracle(r.read, value);
            let want = u32::from(r.alive && changed);
            // A whole-value reader may run once for a batch that moved the
            // value and moved it back: each `set` reads what is selected,
            // and a read inside a batch settles the signal ("reads inside
            // it are fresh", `batch`), as a plain signal's reader does.
            // A per-key reader never does: its flag is written, not read.
            let spare = u32::from(r.alive && !changed && r.read.whole() && sets > 1);
            let seen = *r.seen.borrow();
            if !(want..=want.saturating_add(spare)).contains(&ran) || (r.alive && seen != Some(oracle(r.read, value))) {
                why.get_or_insert_with(|| {
                    format!(
                        "step {step}: reader {n} {:?} (alive {}) ran {ran}, want {want}; saw {seen:?}, {was:?} -> {value:?}",
                        r.read, r.alive
                    )
                });
            }
        }
        let live = readers.iter().filter(|r| r.alive && r.read != Read::Get).count();
        if s.flags_held() > readers.len().max(live).saturating_mul(2).saturating_add(SWEEP_FROM) {
            why.get_or_insert_with(|| format!("step {step}: {} flags for {live} readers", s.flags_held()));
        }
        made.push(Signal::new(0));
        if why.is_some() {
            break;
        }
    }
    for r in readers {
        r.scope.dispose();
    }
    if !disposed {
        s.dispose();
    }
    let ids = made.iter().map(Signal::key).collect();
    for m in made {
        m.dispose();
    }
    (why, ids)
}

#[test]
fn seeded_selectors_match_a_full_recompute_after_every_step() {
    crate::testing::run_seeded(500, &[], |seed| {
        assert_eq!(seeded_selector(seed).0, None, "seed {seed}");
    });
    assert_eq!(graph().signals, 0);
}

/// Class 4: each seed run on two threads (two arenas, two hash seeds)
/// makes the same nodes under the same ids after every step.
#[test]
fn seeded_selectors_make_the_same_id_stream_on_every_thread() {
    crate::testing::run_seeded(200, &[], |seed| {
        let runs: Vec<Outcome> = (0..2)
            .map(|_| std::thread::spawn(move || seeded_selector(seed)))
            .collect::<Vec<_>>()
            .into_iter()
            .map(|t| t.join().expect("a run"))
            .collect();
        assert_eq!(runs.first(), runs.get(1), "seed {seed}: two threads, two id streams");
    });
}

/// The referee catches a deliberately broken `set` (the old key's flag
/// left on): class 11.
#[test]
fn the_seeded_referee_catches_a_set_that_leaves_the_old_flag_on() {
    let caught_it = broken_set(|| (0..64).any(|seed| seeded_selector(seed).0.is_some()));
    assert!(caught_it, "the broken variant passed every seed");
}

/// Writes inside a reader's run of another signal do not reach the flags:
/// a reader that reads a plain signal beside its flag runs for either.
#[test]
fn a_reader_of_a_flag_and_a_signal_runs_for_each() {
    let s = Selector::new();
    let other = Signal::new(0_u32);
    let runs = Rc::new(Cell::new(0_u32));
    let r = Rc::clone(&runs);
    let _e = Effect::new(move || {
        let _ = (s.is(&1), other.get());
        r.set(r.get().saturating_add(1));
    });
    s.set(Some(1));
    other.set(1);
    s.set(Some(2));
    s.set(Some(3));
    assert_eq!(
        runs.get(),
        4,
        "mount, flip on, the signal, flip off; the move 2 -> 3 runs nothing"
    );
}

/// Issue 623 (threat model: a fault that names it, never a silent skip):
/// a teardown read whose slot is held by a write under way cannot release
/// the selector's flags; it fails naming the signal and what was not
/// released, instead of leaving the flags held unseen.
#[test]
fn a_release_its_flags_cannot_reach_is_a_named_fault() {
    let s = Selector::<u32>::new();
    let _e = Effect::new(move || {
        let _read: bool = s.is(&1);
    });
    let table = s.table;
    let said = caught(|| table.update(|_| s.dispose_quietly())).expect_err("a skipped release is reported");
    assert!(said.contains("was not released"), "{said}");
    // What the fault left is released as it should be, once reachable.
    s.dispose_quietly();
    assert!(!s.is_alive());
}
#[test]
fn audit_r2_selector_sweeps_and_releases_keys_in_flag_order() {
    use std::{cell::RefCell, rc::Rc};
    struct Key(u8, Rc<RefCell<Vec<u8>>>, bool);
    impl Clone for Key {
        fn clone(&self) -> Self {
            Self(self.0, Rc::clone(&self.1), true)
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
    impl Drop for Key {
        fn drop(&mut self) {
            if self.2 {
                self.1.borrow_mut().push(self.0);
            }
        }
    }
    for (seed, count) in crate::testing::DRAIN_HASH_SEEDS
        .into_iter()
        .flat_map(|seed| [(seed, 12), (seed, 17)])
    {
        std::thread::spawn(move || {
            crate::testing::with_hash_seed(seed, || {
                let selector = super::Selector::new();
                let log = Rc::default();
                let order: Vec<_> = crate::testing::drain_order_keys().into_iter().take(count).collect();
                for &id in &order {
                    let owner = crate::Scope::detached();
                    let key = Key(id, Rc::clone(&log), false);
                    owner.run(|| {
                        crate::reactive::Effect::new(move || {
                            assert!(!selector.is(&key));
                        })
                    });
                    owner.dispose();
                }
                // The 17th query sweeps the first sixteen. The final flag
                // lives until explicit disposal.
                let swept = if count == 17 { 16 } else { 0 };
                assert_eq!(log.take(), order.iter().copied().take(swept).collect::<Vec<_>>());
                selector.dispose();
                assert_eq!(log.take(), order.into_iter().skip(swept).collect::<Vec<_>>());
            })
        })
        .join()
        .expect("selector fixture completed");
    }
}
