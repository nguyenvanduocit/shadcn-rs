//! Seeded generator for keyed rows (GUI-MONO-ROWS, handoff "Generators to
//! extend", structure 2b): one keyed `each` under random edits, several per
//! frame (inserts, removals, moves, payload changes, reversals, duplicate
//! keys, whole replacements), with the failure classes the keyed split must
//! keep mixed in: rows whose view panics as it mounts (held, tried again at
//! the next commit), a key fn that panics for a frame (the rows stay), rows
//! that leave with an exit (revived when their key comes back in time, torn
//! down when it ends) and waits that end some exits and not others.
//!
//! Every frame is judged against a cold rebuild (`check_cold`: the cold
//! listing and the structural referee, which keeps its own mapping). After a
//! wait long enough for every exit to end, the rows shown are judged against
//! a model: the source's items in order, a held key's rows absent and the
//! indices closed up around them, and each kept (key, occurrence) on the
//! node it had. Views run and cleanups run balance: every row mounted is
//! torn down once when the list goes.
//!
//! `SEED=<n> ITERATIONS=1` runs one seed alone. The keyed generator in
//! `gui-pbt` (`keyed_each.rs`) covers the plain edits without faults.

#![expect(
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::expect_used,
    reason = "a generator's indices are drawn below their lengths; a scenario that cannot run is a failed test"
)]

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;
use std::time::Duration;

use gui::app::Scenario;
use gui::component::{Row, each, show};
use gui::geometry::NodeId;
use gui::layout::Content;
use gui::prelude::*;
use gui::reactive::on_cleanup;
use gui::testing::Rng;
use gui::{Animation, Element, Signal, div, text_bound};

type Item = (u8, u8);

const FRAMES: usize = 24;
/// An exit's length; waits are drawn well off it.
const EXIT_MS: f32 = 100.0;

/// Whether a row of `key` leaves with an exit.
fn exits(key: u8) -> bool {
    key.is_multiple_of(3)
}

/// The rows' texts in order, with their nodes. A row with an exit shows
/// `x`, the others `k`.
fn shown(s: &Scenario) -> Vec<(String, NodeId)> {
    s.last()
        .walk()
        .filter_map(|n| match &n.content {
            Content::Text { content, .. } if content.starts_with('k') || content.starts_with('x') => {
                Some((content.to_string(), n.id))
            }
            _ => None,
        })
        .collect()
}

fn text_of(key: u8, payload: u8, index: usize) -> String {
    let tag = if exits(key) { 'x' } else { 'k' };
    format!("{tag}{key} p{payload} i{index}")
}

/// The panic's text, if `settle` panicked or failed.
fn settled(s: &mut Scenario) -> String {
    match catch_unwind(AssertUnwindSafe(|| s.settle())) {
        Ok(Ok(())) => String::new(),
        Ok(Err(e)) => e.to_string(),
        Err(payload) => payload
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_owned()))
            .unwrap_or_default(),
    }
}

fn edit(rng: &mut Rng, items: &mut Vec<Item>) -> String {
    let n = items.len();
    let key = |rng: &mut Rng| u8::try_from(rng.below(10)).unwrap_or(0);
    let payload = |rng: &mut Rng| u8::try_from(rng.below(4)).unwrap_or(0);
    match rng.below(9) {
        0 | 1 => {
            let (at, k, p) = (rng.index(n + 1), key(rng), payload(rng));
            items.insert(at, (k, p));
            format!("insert {k} at {at}")
        }
        2 if n > 0 => {
            let at = rng.index(n);
            items.remove(at);
            format!("remove {at}")
        }
        3 if n > 1 => {
            let (from, to) = (rng.index(n), rng.index(n - 1));
            let it = items.remove(from);
            items.insert(to, it);
            format!("move {from} to {to}")
        }
        4 if n > 0 => {
            let at = rng.index(n);
            items[at].1 = payload(rng);
            format!("payload at {at}")
        }
        5 => {
            items.reverse();
            "reverse".to_owned()
        }
        6 if n > 0 => {
            let at = rng.index(n);
            let it = items[at];
            items.insert(rng.index(n + 1), it);
            format!("duplicate {at}")
        }
        7 => {
            let len = rng.index(7);
            *items = (0..len).map(|_| (key(rng), payload(rng))).collect();
            format!("replace with {len}")
        }
        _ => {
            items.clear();
            "clear".to_owned()
        }
    }
}

fn run(seed: u64) {
    let mut rng = Rng::new(seed);
    let start: Vec<Item> = (0..rng.index(6))
        .map(|_| {
            (
                u8::try_from(rng.below(10)).unwrap_or(0),
                u8::try_from(rng.below(4)).unwrap_or(0),
            )
        })
        .collect();
    let items = Signal::new(start.clone());
    let bad: Rc<RefCell<BTreeSet<u8>>> = Rc::default();
    let key_fails = Signal::new(false);
    let open = Signal::new(true);
    let (views, cleanups) = (Rc::new(Cell::new(0_u64)), Rc::new(Cell::new(0_u64)));
    let (b, v, c) = (Rc::clone(&bad), Rc::clone(&views), Rc::clone(&cleanups));
    let view = move |r: Row<Item, u8>| -> Element {
        let key = r.key();
        assert!(!b.borrow().contains(&key), "bad view {key}");
        v.set(v.get() + 1);
        let c = Rc::clone(&c);
        on_cleanup(move || c.set(c.get() + 1));
        let label = text_bound(move || text_of(r.key(), r.item().1, r.index()));
        if exits(key) {
            div()
                .duration_ms(EXIT_MS)
                .exit_animation(Animation::exit().fade(0.0))
                .child(label)
                .into_element()
        } else {
            label.into_element()
        }
    };
    let mut s = Scenario::measuring(
        move || {
            let view = view.clone();
            div()
                .child(show(
                    move || open.get(),
                    move || {
                        div().child(each(
                            move || items.get(),
                            move |it: &Item| {
                                assert!(!(key_fails.get() && it.0 % 2 == 1), "bad key fn");
                                it.0
                            },
                            view.clone(),
                        ))
                    },
                ))
                .into_element()
        },
        320,
        640,
        1.0,
    )
    .expect("a scenario");
    s.check_cold(true);
    s.play_motion();
    let first = settled(&mut s);
    assert!(first.is_empty(), "seed {seed}: the first frame: {first}");
    let mut list = start.clone();
    let mut model = Model::default();
    model.commit(&start, &bad.borrow());
    // What the source signal holds and whether the key fn fails: a write
    // that changes neither commits nothing.
    let mut set = start;
    // (key, occurrence) -> (the row's node, its mount) at the last checkpoint.
    let mut nodes: BTreeMap<(u8, usize), (NodeId, u64)> = BTreeMap::new();
    for frame in 0..FRAMES {
        let mut what = Vec::new();
        for _ in 0..=rng.index(3) {
            what.push(edit(&mut rng, &mut list));
        }
        if rng.chance(0.15) {
            let k = u8::try_from(rng.below(10)).unwrap_or(0);
            let mut b = bad.borrow_mut();
            if !b.remove(&k) {
                b.insert(k);
            }
            what.push(format!("bad views {b:?}"));
        }
        let fail_keys = rng.chance(0.1);
        if fail_keys {
            what.push("key fn fails".to_owned());
        }
        let next = list.clone();
        let commits = next != set || fail_keys;
        set.clone_from(&list);
        s.act(format!("frame {frame}"), move || {
            key_fails.set(fail_keys);
            items.set(next);
        });
        let out = settled(&mut s);
        assert!(
            out.is_empty() || out.contains("bad view") || out.contains("bad key fn"),
            "seed {seed} frame {frame} {what:?}: {out}"
        );
        // The read fails only when the key fn meets an odd key: the rows
        // stay as they were.
        if commits && !(fail_keys && list.iter().any(|(k, _)| k % 2 == 1)) {
            model.commit(&list, &bad.borrow());
        }
        if fail_keys {
            s.act("key fn mended", || key_fails.set(false));
            let out = settled(&mut s);
            assert!(
                out.is_empty() || out.contains("bad view"),
                "seed {seed} frame {frame} {what:?}: mended: {out}"
            );
            model.commit(&list, &bad.borrow());
        }
        // Time passes only here: until then every exit plays (a key back
        // revives its row); a long wait ends them all.
        if rng.chance(0.4) {
            s.wait(Duration::from_millis(400));
            let out = settled(&mut s);
            // Exits that end make their node commit: the held rows are tried
            // again then.
            assert!(
                out.is_empty() || out.contains("bad view"),
                "seed {seed} frame {frame} {what:?}: waiting: {out}"
            );
            if !model.leaving.is_empty() {
                model.leaving.clear();
                model.commit(&list, &bad.borrow());
            }
            s.wait(Duration::from_millis(400));
            let out = settled(&mut s);
            assert!(out.is_empty(), "seed {seed} frame {frame}: {out}");
            let got = shown(&s);
            let texts: Vec<&str> = got.iter().map(|(t, _)| t.as_str()).collect();
            let rows = model.rows();
            let want: Vec<String> = rows
                .iter()
                .enumerate()
                .map(|(i, (k, p, _))| text_of(*k, *p, i))
                .collect();
            assert_eq!(
                texts, want,
                "seed {seed} frame {frame} {what:?}: the rows once no exit plays"
            );
            // A row of the same mount since the last checkpoint is the same
            // row: the same node.
            let mut now = BTreeMap::new();
            for ((_, _, id), (_, node)) in rows.iter().zip(&got) {
                let mount = model.alive.get(id).copied().unwrap_or(0);
                if let Some((was, at)) = nodes.get(id)
                    && *at == mount
                {
                    assert_eq!(was, node, "seed {seed} frame {frame} {what:?}: {id:?} kept its node");
                }
                now.insert(*id, (*node, mount));
            }
            nodes = now;
        }
    }
    s.act("close", || open.set(false));
    let _ = settled(&mut s);
    s.wait(Duration::from_millis(1_000));
    let out = settled(&mut s);
    assert!(out.is_empty(), "seed {seed}: closing: {out}");
    assert!(shown(&s).is_empty(), "seed {seed}: no row left");
    assert_eq!(
        views.get(),
        cleanups.get(),
        "seed {seed}: every row mounted is torn down once"
    );
}

type Identity = (u8, usize);

/// What the commits must have made, by identity (key, occurrence), from
/// `each`'s docs: a kept identity is the same row, a leaving one with an
/// exit comes back as the same row while its exit plays, a new one mounts
/// unless its view panics (held, tried at the next commit).
#[derive(Default)]
struct Model {
    /// The identities with a row, each with the count of its mount.
    alive: BTreeMap<Identity, u64>,
    /// Those that left with an exit that still plays.
    leaving: BTreeMap<Identity, u64>,
    /// The last committed source.
    items: Vec<Item>,
    mounts: u64,
}

impl Model {
    fn commit(&mut self, items: &[Item], bad: &BTreeSet<u8>) {
        let ids = identities(items);
        let mut alive = BTreeMap::new();
        for id in &ids {
            if let Some(m) = self.alive.remove(id).or_else(|| self.leaving.remove(id)) {
                alive.insert(*id, m);
            } else if !bad.contains(&id.0) {
                self.mounts += 1;
                alive.insert(*id, self.mounts);
            }
        }
        for (id, m) in std::mem::take(&mut self.alive) {
            if exits(id.0) {
                self.leaving.insert(id, m);
            }
        }
        self.alive = alive;
        self.items = items.to_vec();
    }

    /// The rows present, in source order: (key, payload, identity).
    fn rows(&self) -> Vec<(u8, u8, Identity)> {
        self.items
            .iter()
            .zip(identities(&self.items))
            .filter(|(_, id)| self.alive.contains_key(id))
            .map(|((k, p), id)| (*k, *p, id))
            .collect()
    }
}

/// Each item's (key, occurrence).
fn identities(items: &[Item]) -> Vec<Identity> {
    let mut count: BTreeMap<u8, usize> = BTreeMap::new();
    items
        .iter()
        .map(|(k, _)| {
            let n = count.entry(*k).or_insert(0);
            *n += 1;
            (*k, *n - 1)
        })
        .collect()
}

#[test]
fn rows_seeded() {
    // A deep scenario needs more than a test thread's 2 MB in a debug build.
    std::thread::Builder::new()
        .stack_size(16 << 20)
        .spawn(|| gui::testing::run_seeded(48, &[], run))
        .expect("a thread")
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
}
