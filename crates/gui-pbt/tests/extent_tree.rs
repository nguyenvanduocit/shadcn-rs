//! `gui::list::ExtentTree` (ADR-0014) against a sparse model: the measured
//! rows in a map, every other row at the estimate. "Correct" is the type's
//! own docs: the estimate is the rounded mean of the measured rows (the one
//! it was made with while none is), `offset_of` sums the heights above a row,
//! `row_at` names the row an offset falls in and how far into it, `set` says
//! whether it changed, `splice` replaces rows with unmeasured ones, `reset`
//! unmeasures every row at the estimate it had, `reorder` carries measured
//! heights with their rows, and `is_valid` holds after every step.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    reason = "a test harness: model arithmetic in u128, a failure is a failed test"
)]

use std::collections::BTreeMap;

mod common;

use ephyra::{BoxGen, Config, GenExt, check, gens};
use gui::list::ExtentTree;

/// How a reorder maps old positions to new ones; each is one-to-one, as the
/// docs say ("the row at each old position `p` is at `to(p)`").
#[derive(Clone, Debug, ephyra::Arbitrary)]
enum Map {
    Identity,
    /// Old rows shift down by `k` (the first `k` rows are new).
    Shift(#[ephyra(gen = gens::int(0u64..=40))] u64),
    /// Old rows reverse.
    Reverse,
    /// Rows in `from..from + n` are filtered out, later ones move up.
    Drop(
        #[ephyra(gen = gens::int(0u64..=60))] u64,
        #[ephyra(gen = gens::int(0u64..=20))] u64,
    ),
}

#[derive(Clone, Debug, ephyra::Arbitrary)]
enum Op {
    Reset,
    Set(
        #[ephyra(gen = gens::int(0u64..=80))] u64,
        #[ephyra(gen = heights())] u32,
    ),
    Splice(
        #[ephyra(gen = gens::int(0u64..=90))] u64,
        #[ephyra(gen = gens::int(0u64..=30))] u64,
        #[ephyra(gen = gens::int(0u64..=30))] u64,
    ),
    /// A splice far down a long list.
    SpliceFar(
        #[ephyra(gen = gens::int(0u64..=1_000_000))] u64,
        #[ephyra(gen = gens::int(0u64..=1_000))] u64,
        #[ephyra(gen = gens::int(0u64..=1_000))] u64,
    ),
    Reorder(
        /// New row count relative to the old: `old + delta - 20`, at least 0.
        #[ephyra(gen = gens::int(0u64..=40))]
        u64,
        Map,
    ),
}

fn heights() -> BoxGen<u32> {
    gens::frequency(vec![
        (6, gens::int(0u32..=200).boxed()),
        (2, gens::int(0u32..=100_000).boxed()),
        (1, gens::edges(0u32..=1 << 24).boxed()),
    ])
    .boxed()
}

#[derive(Clone, Debug, ephyra::Arbitrary)]
struct Case {
    #[ephyra(gen = gens::frequency(vec![(4, gens::int(0u64..=60).boxed()), (1, gens::int(0u64..=10_000_000).boxed())]).boxed())]
    rows: u64,
    #[ephyra(gen = heights())]
    initial: u32,
    #[ephyra(gen = gens::vec(ephyra::any::<Op>()).len(0..=30))]
    ops: Vec<Op>,
    #[ephyra(gen = gens::vec(gens::int(0u64..=12_000_000)).len(0..=8))]
    probes: Vec<u64>,
}

/// The model: `len` rows; `measured` holds the measured ones' heights.
struct Model {
    len: u64,
    initial: u32,
    measured: BTreeMap<u64, u32>,
}

impl Model {
    fn estimate(&self) -> u32 {
        let n = self.measured.len() as u128;
        if n == 0 {
            return self.initial;
        }
        let sum: u128 = self.measured.values().map(|&h| u128::from(h)).sum();
        u32::try_from((sum + n / 2) / n).unwrap_or(u32::MAX)
    }

    fn height(&self, row: u64) -> Option<u32> {
        (row < self.len).then(|| self.measured.get(&row).copied().unwrap_or_else(|| self.estimate()))
    }

    fn offset_of(&self, row: u64) -> u128 {
        let row = row.min(self.len);
        let est = u128::from(self.estimate());
        let above: Vec<u32> = self.measured.range(..row).map(|(_, &h)| h).collect();
        let sum: u128 = above.iter().map(|&h| u128::from(h)).sum();
        sum + (u128::from(row) - above.len() as u128) * est
    }

    fn extent(&self) -> u128 {
        self.offset_of(self.len)
    }

    /// The first row whose end lies past `offset`, and how far into it.
    fn row_at(&self, offset: u64) -> (u64, u64) {
        if self.len == 0 {
            return (0, 0);
        }
        let off = u128::from(offset);
        if off >= self.extent() {
            let last = self.len - 1;
            return (last, u64::from(self.height(last).unwrap_or(0)));
        }
        // Smallest r with offset_of(r + 1) > off.
        let (mut lo, mut hi) = (0_u64, self.len - 1);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            if self.offset_of(mid + 1) > off {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        let into = off - self.offset_of(lo);
        (lo, u64::try_from(into).unwrap_or(u64::MAX))
    }

    fn set(&mut self, row: u64, h: u32) -> bool {
        if row >= self.len || self.measured.get(&row) == Some(&h) {
            return false;
        }
        self.measured.insert(row, h);
        true
    }

    fn splice(&mut self, at: u64, removed: u64, inserted: u64) {
        let at = at.min(self.len);
        let removed = removed.min(self.len - at);
        let end = at + removed;
        let old = std::mem::take(&mut self.measured);
        for (r, h) in old {
            if r < at {
                self.measured.insert(r, h);
            } else if r >= end {
                self.measured.insert(r - removed + inserted, h);
            }
        }
        self.len = self.len - removed + inserted;
    }

    fn reset(&mut self) {
        self.initial = self.estimate();
        self.measured.clear();
    }

    fn reorder(&mut self, rows: u64, to: &dyn Fn(u64) -> Option<u64>) {
        let estimate = self.estimate();
        let old = std::mem::take(&mut self.measured);
        for (p, h) in old {
            if let Some(q) = to(p).filter(|&q| q < rows) {
                self.measured.insert(q, h);
            }
        }
        self.len = rows;
        self.initial = estimate;
    }
}

fn mapping(map: &Map, old_len: u64) -> Box<dyn Fn(u64) -> Option<u64>> {
    match *map {
        Map::Identity => Box::new(Some),
        Map::Shift(k) => Box::new(move |p| p.checked_add(k)),
        Map::Reverse => Box::new(move |p| old_len.checked_sub(1)?.checked_sub(p)),
        Map::Drop(from, n) => Box::new(move |p| {
            if p < from {
                Some(p)
            } else if p < from + n {
                None
            } else {
                Some(p - n)
            }
        }),
    }
}

fn compare(tree: &ExtentTree, model: &Model, probes: &[u64], step: usize) {
    assert!(tree.is_valid(), "step {step}: the tree broke an invariant");
    assert_eq!(tree.len(), model.len, "step {step}: len");
    assert_eq!(tree.estimate(), model.estimate(), "step {step}: estimate");
    assert_eq!(u128::from(tree.extent()), model.extent(), "step {step}: extent");
    let mut rows: Vec<u64> = model.measured.keys().copied().take(6).collect();
    rows.extend(probes.iter().map(|&p| p % (model.len + 2)));
    rows.extend([0, model.len.saturating_sub(1), model.len]);
    for &r in &rows {
        assert_eq!(tree.height(r), model.height(r), "step {step}: height({r})");
        assert_eq!(
            tree.is_measured(r),
            model.measured.contains_key(&r),
            "step {step}: is_measured({r})"
        );
        assert_eq!(
            u128::from(tree.offset_of(r)),
            model.offset_of(r),
            "step {step}: offset_of({r})"
        );
    }
    let extent = u64::try_from(model.extent()).unwrap_or(u64::MAX);
    let mut offsets: Vec<u64> = probes.iter().map(|&p| p % (extent + 3)).collect();
    offsets.extend([0, extent.saturating_sub(1), extent, extent + 1]);
    for &r in rows.iter().take(6) {
        let o = u64::try_from(model.offset_of(r)).unwrap_or(u64::MAX);
        offsets.extend([o, o.saturating_sub(1), o + 1]);
    }
    for &o in &offsets {
        assert_eq!(tree.row_at(o), model.row_at(o), "step {step}: row_at({o})");
    }
}

fn run_case(case: &Case) {
    let mut tree = ExtentTree::new(case.rows, case.initial);
    let mut model = Model {
        len: case.rows,
        initial: case.initial,
        measured: BTreeMap::new(),
    };
    compare(&tree, &model, &case.probes, 0);
    for (i, op) in case.ops.iter().enumerate() {
        let step = i + 1;
        match op {
            Op::Reset => {
                tree.reset();
                model.reset();
            }
            Op::Set(row, h) => {
                let row = if model.len == 0 { *row } else { row % (model.len + 1) };
                assert_eq!(
                    tree.set(row, *h),
                    model.set(row, *h),
                    "step {step}: set({row}, {h}) changed"
                );
            }
            Op::Splice(at, removed, inserted) | Op::SpliceFar(at, removed, inserted) => {
                tree.splice(*at, *removed, *inserted);
                model.splice(*at, *removed, *inserted);
            }
            Op::Reorder(delta, map) => {
                let rows = (model.len + delta).saturating_sub(20);
                let to = mapping(map, model.len);
                tree.reorder(rows, &to);
                model.reorder(rows, &to);
            }
        }
        compare(&tree, &model, &case.probes, step);
    }
}

#[test]
fn extent_tree_matches_a_sparse_model_after_every_edit() {
    let config = Config::default().name("extent_tree_model").tests(3_000);
    common::done(&check(&config, ephyra::any::<Case>(), |case: Case| run_case(&case)));
}
