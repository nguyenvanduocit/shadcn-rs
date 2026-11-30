# LAY-DIRTY round 1 (codex)

**FAIL — two IMPORTANT findings.**

1. **A positioned grid item stays in its old column** (classes 9 and 18). Moving an absolute child from grid line 1 to 2 leaves it at x = 0. A fresh build puts it at x = 50. `crates/gui/src/layout/engine/mod.rs:820` omits grid placement from the style comparison. At line 1315 that comparison lets the edit bypass the grid algorithm. Line 1584 then reuses the candidate and area computed for column 1. The positioning decision needs the current grid placement.
2. **One unchanged offstage sibling restores per-row work** (class 13). A width binding changes inside one fixed row. At 100, 1,000 and 10,000 children, discovery scans 303, 3,003 and 30,003 slots. Neither membership nor sibling geometry changes. `crates/gui/src/layout/patch.rs:415` disables direct indexing for the entire parent when any child is offstage. Line 218 selects the fallback, line 788 walks all declarations, and line 400 sums the children again. Scanning N rows is justified when their geometry actually changes, as in the positioned-column resize fixture. This binding changes one leaf.

The seeded generator compares retained output with a fresh tree and detects its deliberately stale slot after reorder. Its positioned model uses flex columns, so that check does not cover grid-line changes. Other coverage reviewed included panic recovery (class 1), structural reindexing after removal or reorder (classes 3 and 18), two edits before layout, overflow-edge removal, and the independent referee (class 11). No additional ranked findings.

The existing suites passed plain and cold (5 dirty-child tests, 64 typed-layout tests, 174 layout library tests with one ignored). All four ignored release measurement tests passed, including the 4/2 and 2/1 rename budgets.

## Check file

Both tests below ran together. The temporary file `crates/gui/tests/qa_laydirty_codex.rs` was deleted after both runs.

```rust
use gui::layout::engine::{Change, Measure, Measured, Node, Schedule};
use taffy::prelude::*;

struct Leaf;
impl Measure for Leaf {
    type Cx = ();
    fn measure(&self, _: &mut (), _: Size<Option<f32>>, _: Size<AvailableSpace>) -> Measured {
        Size::ZERO.into()
    }
}

#[test]
fn positioned_grid_column_change() {
    let fixture = |col: i16| {
        let mut root = Node::<Style<String>, Leaf>::new(Style {
            display: Display::Grid, position: Position::Relative,
            grid_template_columns: vec![length(50.0), length(50.0)],
            size: Size { width: length(100.0), height: length(20.0) },
            ..Style::default()
        }, None);
        root.children.push(Node::new(Style {
            position: Position::Absolute,
            grid_column: Line { start: line(col), end: auto() },
            size: Size { width: length(8.0), height: length(8.0) },
            ..Style::default()
        }, None));
        root.recount();
        root
    };
    let mut live = fixture(1);
    let mut cold = fixture(2);
    let run = |n: &mut Node<Style<String>, Leaf>| n.compute_root(Size::MAX_CONTENT, &mut (), Schedule::default());
    run(&mut live);
    live.children[0].style.grid_column.start = line(2);
    let c = live.children[0].settle(true, false, Change::None);
    live.settle_child(0, c);
    run(&mut live);
    run(&mut cold);
    assert_eq!(live.children[0].layout().location.x, cold.children[0].layout().location.x);
}

#[test]
fn one_offstage_sibling() {
    use gui::layout::{LayoutTree, UiState};
    use gui::prelude::*;
    let mut counts = Vec::new();
    for n in [100, 1000, 10000] {
        let w = gui::reactive::Signal::new(20.0);
        let root = gui::column(|c| {
            c.fixed(20.0, gui::div().display(gui::Display::None));
            c.fixed(20.0, gui::row(|r| { r.hug(gui::div().width(move || w.get()).height(10.0)); }));
            for _ in 2..n { c.fixed(20.0, gui::div().size(10.0)); }
        }).into_element();
        let mut tree = LayoutTree::new();
        let mut motion = gui::Motion::default();
        let mut text = gui::text::TextSystem::new();
        let state = UiState::default();
        tree.layout(&root, 300.0, 600.0, &state, &mut motion, &mut text);
        w.set(42.0);
        tree.layout(&root, 300.0, 600.0, &state, &mut motion, &mut text);
        counts.push(tree.stats().scanned);
    }
    assert_eq!(counts, vec![counts[0]; 3]);
}
```

## Plain run

`cargo test --locked -p gui --test qa_laydirty_codex`

```text
running 2 tests
test positioned_grid_column_change ... FAILED
test one_offstage_sibling ... FAILED

failures:

---- positioned_grid_column_change stdout ----

thread 'positioned_grid_column_change' (15770454) panicked at crates/gui/tests/qa_laydirty_codex.rs:39:5:
assertion `left == right` failed
  left: 0.0
 right: 50.0
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- one_offstage_sibling stdout ----

thread 'one_offstage_sibling' (15770453) panicked at crates/gui/tests/qa_laydirty_codex.rs:63:5:
assertion `left == right` failed
  left: [303, 3003, 30003]
 right: [303, 303, 303]


failures:
    one_offstage_sibling
    positioned_grid_column_change

test result: FAILED. 0 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.23s
```

## Cold run

`GUI_COLD_CHECK=1 cargo test --locked -p gui --test qa_laydirty_codex`

```text
running 2 tests
test positioned_grid_column_change ... FAILED
test one_offstage_sibling ... FAILED

failures:

---- positioned_grid_column_change stdout ----

thread 'positioned_grid_column_change' (15775911) panicked at crates/gui/tests/qa_laydirty_codex.rs:39:5:
assertion `left == right` failed
  left: 0.0
 right: 50.0
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- one_offstage_sibling stdout ----

thread 'one_offstage_sibling' (15775910) panicked at crates/gui/tests/qa_laydirty_codex.rs:63:5:
assertion `left == right` failed
  left: [303, 3003, 30003]
 right: [303, 303, 303]


failures:
    one_offstage_sibling
    positioned_grid_column_change

test result: FAILED. 0 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.58s
```
