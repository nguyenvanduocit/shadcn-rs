//! `gui::reactive::Collection` (ADR-0012): a reader that keeps a mirror and
//! catches up with `changes_since` + `apply_changes` holds exactly the
//! collection's contents, whenever it catches up (a round trip through the
//! change log). The collection itself matches a `Vec` given the same edits.
//!
//! "Correct" is the module's docs: "A reader keeps the version it last saw
//! and asks for the changes since, so a list of a million rows redoes only
//! what changed; a reader too far behind is told to start again (`Reset`)",
//! and `apply_changes`: "Apply `changes` to `mirror`, a reader's copy,
//! taking new items from `now`". Every item is unique, so an item kept from
//! the mirror where a new one belongs shows.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "a test harness: small numbers, a failure is a failed test"
)]

mod common;

use ephyra::{Config, check, gens};
use gui::reactive::{Changes, Collection, Scope, apply_changes};

#[derive(Clone, Debug, ephyra::Arbitrary)]
enum Op {
    Push,
    Insert(#[ephyra(gen = gens::int(0usize..=40))] usize),
    Remove(#[ephyra(gen = gens::int(0usize..=40))] usize),
    Splice(
        #[ephyra(gen = gens::int(0usize..=40))] usize,
        #[ephyra(gen = gens::int(0usize..=10))] usize,
        #[ephyra(gen = gens::int(0usize..=6))] usize,
    ),
    Update(#[ephyra(gen = gens::int(0usize..=40))] usize),
    Move(
        #[ephyra(gen = gens::int(0usize..=40))] usize,
        #[ephyra(gen = gens::int(0usize..=10))] usize,
        #[ephyra(gen = gens::int(0usize..=40))] usize,
    ),
    Reset(#[ephyra(gen = gens::int(0usize..=12))] usize),
    /// Reader `r` catches up.
    CatchUp(#[ephyra(gen = gens::int(0usize..=2))] usize),
}

struct Reader {
    version: u64,
    mirror: Vec<u64>,
}

fn run_case(start: usize, ops: &[Op]) {
    let scope = Scope::new();
    let mut next = 0_u64;
    let mut fresh = |n: usize| -> Vec<u64> {
        (0..n)
            .map(|_| {
                next += 1;
                next
            })
            .collect()
    };
    let mut model = fresh(start);
    let list = scope.run(|| Collection::new(model.clone()));
    let mut readers: Vec<Reader> = (0..3)
        .map(|_| Reader {
            version: list.version(),
            mirror: model.clone(),
        })
        .collect();
    for (step, op) in ops.iter().enumerate() {
        match *op {
            Op::Push => {
                let item = fresh(1)[0];
                list.push(item);
                model.push(item);
            }
            Op::Insert(at) => {
                let item = fresh(1)[0];
                list.insert(at, item);
                model.insert(at.min(model.len()), item);
            }
            Op::Remove(at) => {
                list.remove(at);
                if at < model.len() {
                    model.remove(at);
                }
            }
            Op::Splice(at, removed, inserted) => {
                let items = fresh(inserted);
                list.splice(at, removed, items.clone());
                let at = at.min(model.len());
                let end = (at + removed).min(model.len());
                model.splice(at..end, items);
            }
            Op::Update(at) => {
                let item = fresh(1)[0];
                list.update(at, |v| *v = item);
                if let Some(slot) = model.get_mut(at) {
                    *slot = item;
                }
            }
            Op::Move(from, len, to) => {
                list.move_range(from, len, to);
                let from = from.min(model.len());
                let end = (from + len).min(model.len());
                let moved: Vec<u64> = model.drain(from..end).collect();
                let to = to.min(model.len());
                model.splice(to..to, moved);
            }
            Op::Reset(n) => {
                let items = fresh(n);
                list.reset(items.clone());
                model = items;
            }
            Op::CatchUp(r) => {
                let reader = &mut readers[r];
                let changes = list.changes_since(reader.version);
                let now = list.snapshot();
                let replayed = apply_changes(&mut reader.mirror, &changes, &now);
                assert_eq!(
                    replayed,
                    matches!(changes, Changes::Log(_)),
                    "step {step}: apply_changes says whether it replayed a log"
                );
                assert_eq!(
                    reader.mirror, model,
                    "step {step}: reader {r} caught up from {} with {changes:?}",
                    reader.version
                );
                reader.version = now.version();
            }
        }
        let now: Vec<u64> = list.snapshot().iter().copied().collect();
        assert_eq!(now, model, "step {step} {op:?}: the collection's contents");
        assert_eq!(list.len(), model.len(), "step {step}: len");
    }
    scope.dispose();
}

#[test]
fn a_reader_catching_up_through_the_change_log_holds_the_contents() {
    let config = Config::default().name("collection_round_trip").tests(3_000);
    common::done(&check(
        &config,
        (gens::int(0usize..=12), gens::vec(ephyra::any::<Op>()).len(0..=40)),
        |(start, ops): (usize, Vec<Op>)| run_case(start, &ops),
    ));
}
