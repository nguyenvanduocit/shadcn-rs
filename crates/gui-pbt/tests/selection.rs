//! `gui::list::Selection` against a model: a vector of flags for the first
//! rows and one flag for every row past them. "Correct" is the type's docs:
//! `select`/`deselect` set a range, `toggle` inverts one row, `select_all`
//! selects every row, rows added later too, `clear` deselects every row,
//! `splice` replaces `at..at + removed` with `inserted` rows "not selected;
//! rows after them move", `count(len)` counts the selected among the first
//! `len`, and the listed ranges stay "sorted, disjoint, none empty, none
//! touching".

#![expect(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "a test harness: small numbers, a failure is a failed test"
)]

mod common;

use ephyra::{Config, check, gens};
use gui::list::Selection;

#[derive(Clone, Debug, ephyra::Arbitrary)]
enum Op {
    Clear,
    SelectAll,
    Select(
        #[ephyra(gen = gens::int(0u64..=60))] u64,
        #[ephyra(gen = gens::int(0u64..=20))] u64,
    ),
    Deselect(
        #[ephyra(gen = gens::int(0u64..=60))] u64,
        #[ephyra(gen = gens::int(0u64..=20))] u64,
    ),
    Toggle(#[ephyra(gen = gens::int(0u64..=70))] u64),
    Splice(
        #[ephyra(gen = gens::int(0u64..=60))] u64,
        #[ephyra(gen = gens::int(0u64..=20))] u64,
        #[ephyra(gen = gens::int(0u64..=20))] u64,
    ),
}

/// Rows `0..rows.len()` by flag; every later row is `tail`.
#[derive(Clone, Debug)]
struct Model {
    rows: Vec<bool>,
    tail: bool,
}

impl Model {
    fn grow(&mut self, to: u64) {
        let to = usize::try_from(to).unwrap_or(usize::MAX);
        if self.rows.len() < to {
            self.rows.resize(to, self.tail);
        }
    }

    fn get(&self, row: u64) -> bool {
        usize::try_from(row)
            .ok()
            .and_then(|r| self.rows.get(r).copied())
            .unwrap_or(self.tail)
    }

    fn set(&mut self, start: u64, n: u64, on: bool) {
        self.grow(start + n);
        for r in start..start + n {
            self.rows[usize::try_from(r).unwrap_or(0)] = on;
        }
    }

    fn splice(&mut self, at: u64, removed: u64, inserted: u64) {
        self.grow(at + removed);
        let at = usize::try_from(at).unwrap_or(0);
        let removed = usize::try_from(removed).unwrap_or(0);
        let inserted = usize::try_from(inserted).unwrap_or(0);
        self.rows.splice(at..at + removed, std::iter::repeat_n(false, inserted));
    }
}

fn run_case(ops: &[Op]) {
    let mut sel = Selection::new();
    let mut model = Model {
        rows: Vec::new(),
        tail: false,
    };
    for (step, op) in ops.iter().enumerate() {
        match *op {
            Op::Clear => {
                sel.clear();
                model = Model {
                    rows: Vec::new(),
                    tail: false,
                };
            }
            Op::SelectAll => {
                sel.select_all();
                model = Model {
                    rows: Vec::new(),
                    tail: true,
                };
            }
            Op::Select(s, n) => {
                sel.select(s..s + n);
                model.set(s, n, true);
            }
            Op::Deselect(s, n) => {
                sel.deselect(s..s + n);
                model.set(s, n, false);
            }
            Op::Toggle(r) => {
                sel.toggle(r);
                let was = model.get(r);
                model.set(r, 1, !was);
            }
            Op::Splice(at, removed, inserted) => {
                sel.splice(at, removed, inserted);
                model.splice(at, removed, inserted);
            }
        }
        // Failures are told apart by the step's kind, so one known bug does
        // not hide another in a long run (`EPHYRA_FAILURES=n`).
        ephyra::signature(match *op {
            Op::Splice(_, 0, _) => "after an insert-only splice",
            Op::Splice(..) => "after a splice",
            Op::Toggle(_) => "after a toggle",
            _ => "after a set",
        });
        let (_, ranges) = sel.ranges();
        assert!(
            ranges.iter().all(|r| r.start < r.end) && ranges.windows(2).all(|w| w[0].end < w[1].start),
            "step {step} {op:?}: ranges not sorted, disjoint, non-empty and apart: {ranges:?}"
        );
        let span = u64::try_from(model.rows.len()).unwrap_or(0) + 5;
        for r in 0..span {
            assert_eq!(
                sel.contains(r),
                model.get(r),
                "step {step} {op:?}: contains({r}) in {sel:?}"
            );
        }
        for len in [0, 1, span / 2, span] {
            let want = (0..len).filter(|&r| model.get(r)).count();
            assert_eq!(
                sel.count(len),
                u64::try_from(want).unwrap_or(0),
                "step {step} {op:?}: count({len})"
            );
        }
    }
}

#[test]
#[ignore = "issue (EPHYRA, S8-data): Selection::splice selects rows inserted right after a selected range (tests/repros.rs)"]
fn selection_matches_a_flag_model_after_every_edit() {
    let config = Config::default().name("selection_model").tests(3_000);
    common::done(&check(
        &config,
        gens::vec(ephyra::any::<Op>()).len(0..=30),
        |ops: Vec<Op>| run_case(&ops),
    ));
}
