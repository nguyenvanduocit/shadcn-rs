//! The table container's grid is part of its groups' and rows' cache keys
//! (D468 A1): seeded edits of a table's cells, each step laid out live and
//! judged against a cold rebuild of the same cells, and the broken variant
//! the referee must catch (`set_grid_unkeyed`: the grid left out of the
//! key, so a group whose rows did not change hits the answer it made on the
//! old grid).
//!
//! Peers test the same contract this way: Blink keys section and row layout
//! on the table's `TableConstraintSpaceData` and its tests change one cell
//! and compare the whole table (`table_layout_utils_test.cc`); here the
//! comparison is against the engine's own cold layout, as `lay_dirty.rs`
//! does for typed rows.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "a test harness over small fixed trees"
)]

use gui::layout::engine::{Change, Measure, MeasureReads, Measured, Node, Schedule, Typed, set_grid_unkeyed};
use taffy::prelude::*;

/// A cell's content: an unbreakable label this many px wide, 20 tall.
struct Label(u16);

impl Measure for Label {
    type Cx = ();
    fn reads(&self) -> MeasureReads {
        MeasureReads::TEXT
    }
    fn measure(&self, _: &mut (), _: Size<Option<f32>>, _: Size<AvailableSpace>) -> Measured {
        Size {
            width: f32::from(self.0),
            height: 20.0,
        }
        .into()
    }
}

type Tree = Node<Style<String>, Label>;

const COLUMNS: usize = 3;
const WIDTH: f32 = 600.0;

/// The cells' label widths: a header row, then the body rows.
type Cells = Vec<[u16; COLUMNS]>;

fn typed(kind: Typed, children: Vec<Tree>) -> Tree {
    let mut node = Tree::new(Style::default(), None);
    node.typed = Some(kind);
    node.children = children;
    node
}

fn row(widths: &[u16; COLUMNS]) -> Tree {
    typed(
        Typed::table_row(),
        widths
            .iter()
            .map(|&w| Tree::new(Style::default(), Some(Label(w))))
            .collect(),
    )
}

/// A table `WIDTH` wide of a header group (the first row of `cells`) and a
/// body group (the rest).
fn table(cells: &Cells) -> Tree {
    let header = typed(Typed::table_rows(), vec![row(&cells[0])]);
    let body = typed(Typed::table_rows(), cells[1..].iter().map(row).collect());
    let mut root = typed(Typed::table(), vec![header, body]);
    root.style.size.width = length(WIDTH);
    root.recount();
    root
}

fn run(tree: &mut Tree) {
    tree.compute_root(Size::MAX_CONTENT, &mut (), Schedule::default());
}

/// Give the cell at `(row, column)` of `cells` a label `width` wide, in the
/// live tree, and settle the change up to the table.
fn edit(root: &mut Tree, cells: &mut Cells, at: (usize, usize), width: u16) {
    let (r, c) = at;
    cells[r][c] = width;
    let (group, index) = if r == 0 { (0, 0) } else { (1, r - 1) };
    let g = &mut root.children[group];
    let row = &mut g.children[index];
    let cell = &mut row.children[c];
    cell.leaf = Some(Label(width));
    let change = cell.settle(false, true, Change::None);
    let change = row.settle_child(c, change);
    let change = g.settle_child(index, change);
    root.settle_child(group, change);
}

/// Where the live tree and a cold one first differ, if they do.
fn differ(live: &Tree, cold: &Tree, path: &str) -> Option<String> {
    if live.layout() != cold.layout() {
        return Some(format!("{path}: live {:?} cold {:?}", live.layout(), cold.layout()));
    }
    if live.children.len() != cold.children.len() {
        return Some(format!(
            "{path}: {} children live, {} cold",
            live.children.len(),
            cold.children.len()
        ));
    }
    live.children
        .iter()
        .zip(&cold.children)
        .enumerate()
        .find_map(|(i, (a, b))| differ(a, b, &format!("{path}/{i}")))
}

/// A small deterministic generator (xorshift), seeded.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

/// `steps` seeded edits of the table of `seed`; the first step whose live
/// layout differs from a cold rebuild.
fn first_fault(seed: u64, steps: usize) -> Option<String> {
    let mut rng = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    let mut cells: Cells = vec![[40, 40, 40]; 4];
    let mut live = table(&cells);
    run(&mut live);
    for step in 0..steps {
        let rows = u64::try_from(cells.len()).unwrap_or(1);
        let columns = u64::try_from(COLUMNS).unwrap_or(1);
        let at = (
            usize::try_from(rng.below(rows)).unwrap_or(0),
            usize::try_from(rng.below(columns)).unwrap_or(0),
        );
        // Widths from narrow to wider than the table: the grid changes on
        // most steps, and the header's row on few.
        let width = u16::try_from(10 + rng.below(400)).unwrap_or(10);
        edit(&mut live, &mut cells, at, width);
        run(&mut live);
        let mut cold = table(&cells);
        run(&mut cold);
        if let Some(d) = differ(&live, &cold, "table") {
            return Some(format!("seed {seed} step {step} (cell {at:?} to {width}): {d}"));
        }
    }
    None
}

#[test]
fn table_edits_match_a_cold_rebuild() {
    for seed in 1..=8 {
        if let Some(fault) = first_fault(seed, 40) {
            panic!("{fault}");
        }
    }
}

/// The broken arm (D468 A1): with the grid out of the key, a group whose
/// rows did not change (the header, when a body cell widened its column)
/// hits its layout on the old grid, and the referee sees its cells where
/// the old columns were.
#[test]
fn the_referee_catches_a_grid_left_out_of_the_key() {
    let old = set_grid_unkeyed(true);
    let caught = (1..=8).find_map(|seed| first_fault(seed, 40));
    set_grid_unkeyed(old);
    assert!(
        caught.is_some(),
        "no seed showed a stale grid with the grid out of the key"
    );
}
