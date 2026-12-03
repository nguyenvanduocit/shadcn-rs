//! Keyed `each` (ADR-0026, K4a/K4e) under random edits to its items:
//! inserts, removals, moves, payload changes, duplicate keys, reversals,
//! whole replacements, several per frame.
//!
//! "Correct" is `each`'s docs: "the view of a key runs once, when it first
//! comes; a key kept is the same row, with its state, focus and layout node,
//! wherever it moves; a key gone is unmounted ... once", "Equal keys are
//! ... shown all the same: the n-th row with a key is that key's n-th
//! occurrence", `Row::item` and `Row::index` are tracked and follow the
//! commit; and the project's referee: every frame equals a cold rebuild
//! (`Scenario::check_cold`, ADR-0013/0028). Checked after every frame: the
//! cold check, the rows' text in order (key, payload, index), each kept
//! row's layout node id, and the commit's mounts and unmounts.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::expect_used,
    clippy::panic,
    reason = "a test harness: small numbers, and a scenario that cannot run is a failed test"
)]

use std::collections::BTreeMap;

mod common;

use ephyra::{Config, check, gens};
use gui::app::Scenario;
use gui::component::{each, structure_stats};
use gui::geometry::NodeId;
use gui::layout::Content;
use gui::prelude::*;
use gui::{Signal, div, text_bound};

type Item = (u8, u8);

#[derive(Clone, Debug, ephyra::Arbitrary)]
enum Op {
    Clear,
    Insert(
        #[ephyra(gen = gens::int(0usize..=12))] usize,
        #[ephyra(gen = gens::int(0u8..=9))] u8,
        #[ephyra(gen = gens::int(0u8..=3))] u8,
    ),
    Remove(#[ephyra(gen = gens::int(0usize..=12))] usize),
    Move(
        #[ephyra(gen = gens::int(0usize..=12))] usize,
        #[ephyra(gen = gens::int(0usize..=12))] usize,
    ),
    Payload(
        #[ephyra(gen = gens::int(0usize..=12))] usize,
        #[ephyra(gen = gens::int(0u8..=3))] u8,
    ),
    Reverse,
    Rotate(#[ephyra(gen = gens::int(0usize..=6))] usize),
    Replace(#[ephyra(gen = gens::vec((gens::int(0u8..=9), gens::int(0u8..=3))).len(0..=10))] Vec<Item>),
}

fn apply(items: &mut Vec<Item>, op: &Op) {
    let n = items.len();
    match op {
        Op::Clear => items.clear(),
        Op::Insert(at, k, p) => items.insert((*at).min(n), (*k, *p)),
        Op::Remove(at) => {
            if *at < n {
                items.remove(*at);
            }
        }
        Op::Move(from, to) => {
            if *from < n {
                let it = items.remove(*from);
                items.insert((*to).min(n - 1), it);
            }
        }
        Op::Payload(at, p) => {
            if let Some(it) = items.get_mut(*at) {
                it.1 = *p;
            }
        }
        Op::Reverse => items.reverse(),
        Op::Rotate(k) => {
            if n > 0 {
                items.rotate_left(k % n);
            }
        }
        Op::Replace(v) => items.clone_from(v),
    }
}

/// Each key's occurrences, in order.
fn occurrences(items: &[Item]) -> BTreeMap<u8, usize> {
    let mut m = BTreeMap::new();
    for it in items {
        *m.entry(it.0).or_insert(0) += 1;
    }
    m
}

/// The rows' texts in order, with their node ids.
fn rows(s: &Scenario) -> Vec<(String, NodeId)> {
    s.last()
        .nodes
        .iter()
        .filter_map(|n| match &n.content {
            Content::Text { content, .. } if content.starts_with('k') => Some((content.to_string(), n.id)),
            _ => None,
        })
        .collect()
}

fn run_case(start: &[Item], frames: &[Vec<Op>]) {
    let items = Signal::new(start.to_vec());
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(each(
                    move || items.get(),
                    |it: &Item| it.0,
                    |r| text_bound(move || format!("k{} p{} i{}", r.key(), r.item().1, r.index())),
                ))
                .into_element()
        },
        320,
        480,
        1.0,
    )
    .expect("a scenario");
    s.check_cold(true);
    s.settle().expect("the first frame matches a cold build");
    let mut model = start.to_vec();
    // (key, occurrence) -> the row's node id.
    let mut ids: BTreeMap<(u8, usize), NodeId> = BTreeMap::new();
    let seen = |model: &[Item], s: &Scenario, ids: &mut BTreeMap<(u8, usize), NodeId>, step: usize, keep: bool| {
        let got = rows(s);
        let want: Vec<String> = model
            .iter()
            .enumerate()
            .map(|(i, (k, p))| format!("k{k} p{p} i{i}"))
            .collect();
        let texts: Vec<&str> = got.iter().map(|(t, _)| t.as_str()).collect();
        assert_eq!(texts, want, "frame {step}: the rows in order");
        let mut count: BTreeMap<u8, usize> = BTreeMap::new();
        let mut next = BTreeMap::new();
        for ((k, _), (_, id)) in model.iter().zip(&got) {
            let n = count.entry(*k).or_insert(0);
            if keep && let Some(old) = ids.get(&(*k, *n)) {
                assert_eq!(old, id, "frame {step}: key {k}'s row {n} kept its layout node");
            }
            next.insert((*k, *n), *id);
            *n += 1;
        }
        *ids = next;
    };
    seen(&model, &s, &mut ids, 0, false);
    for (f, ops) in frames.iter().enumerate() {
        let step = f + 1;
        let before = occurrences(&model);
        for op in ops {
            apply(&mut model, op);
        }
        let after = occurrences(&model);
        let mut mounts = 0;
        let mut unmounts = 0;
        for k in 0..=u8::MAX {
            let (b, a) = (
                before.get(&k).copied().unwrap_or(0),
                after.get(&k).copied().unwrap_or(0),
            );
            mounts += a.saturating_sub(b);
            unmounts += b.saturating_sub(a);
        }
        let stats = structure_stats();
        let next = model.clone();
        s.act("edit", move || items.set(next));
        s.frame("edit")
            .unwrap_or_else(|e| panic!("frame {step} {ops:?}: does not match a cold rebuild: {e}"));
        let did = structure_stats().since(stats);
        seen(&model, &s, &mut ids, step, true);
        assert_eq!(
            (did.mounts, did.unmounts),
            (u64::try_from(mounts).unwrap_or(0), u64::try_from(unmounts).unwrap_or(0)),
            "frame {step} {ops:?}: rows mounted and unmounted"
        );
    }
}

#[test]
fn keyed_each_matches_a_cold_rebuild_and_keeps_its_rows() {
    // A deep scenario needs more than a test thread's 2 MB in a debug build.
    std::thread::Builder::new()
        .stack_size(16 << 20)
        .spawn(|| {
            let config = Config::default().name("keyed_each").tests(200);
            common::done(&check(
                &config,
                (
                    gens::vec((gens::int(0u8..=9), gens::int(0u8..=3))).len(0..=8),
                    gens::vec(gens::vec(ephyra::any::<Op>()).len(1..=3)).len(1..=8),
                ),
                |(start, frames): (Vec<Item>, Vec<Vec<Op>>)| run_case(&start, &frames),
            ));
        })
        .expect("a thread")
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic));
}
