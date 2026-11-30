# LAY-OVERFLOW round 1 · Codex

**Verdict: FAIL**

**IMPORTANT — An in-box label edit costs N + 2 layout calls when the initial containing block owns N absolute row icons.** Each static row has an 8 × 8 absolute icon followed by an in-flow label. Widening one label from 30 to 40 px inside a 300 px row left all geometry equal to cold, including every scrollable overflow rect. The edit took 102, 1,002 and 10,002 calls at 100, 1,000 and 10,000 rows. Each run had one miss and zero container placements. D127 counts the icon cache lookups as per-row work. No icon changed size.

**Code path.** After local verification, `crates/gui/src/layout/engine/mod.rs:1186` calls Taffy's root layout. The positioned index at `mod.rs:1622` covers claims during a container's algorithm. For the still-unclaimed icons, pinned Taffy 0.15.1 starts the initial-containing-block pass at `src/compute/mod.rs:165`, including on a cached root answer. Its loop at `src/compute/oof.rs:778` lays out each candidate. The engine counts each child cache hit at `crates/gui/src/layout/engine/mod.rs:1836`. The submitted hoisted measure uses a relative root and puts an adornment in just one row.

**Other ranks.** No further IMPORTANT, PLAUSIBLE or NIT findings. The absolute box's own resize belongs to LAY-DIRTY, issue 153.

**Classes probed.** The independent check exercised 13 (scale) and compared every layout against a fresh tree. I inspected the submitted coverage for 1 (panic and retry), 7 (per-axis clipping), 9 (introduced and removed escapes), 11 (independent model and injected faults) and 18 (cache and ownership changes). I ran the dedicated check plain and cold. The temporary test file was deleted after both runs.

## Check test

```rust
use gui::layout::engine::{Change, Measure, Measured, Node, Schedule};
use taffy::prelude::*;

struct Label(u8);
impl Measure for Label {
    type Cx = ();
    fn measure(&self, _: &mut (), _: Size<Option<f32>>, _: Size<AvailableSpace>) -> Measured {
        Size { width: f32::from(self.0), height: 20.0 }.into()
    }
}
type N = Node<taffy::Style<String>, Label>;

fn rename(n: usize, width: u8) -> N {
    let mut root = N::column(Style::default(), |slots| {
        for i in 0..n {
            let mut row = N::new(Style {
                display: Display::Block, position: Position::Static, ..Style::default()
            }, None);
            let icon = N::new(Style {
                position: Position::Absolute,
                size: Size { width: length(8.0), height: length(8.0) }, ..Style::default()
            }, None);
            row.children = vec![icon, N::new(Style::default(), Some(Label(if i == 0 { width } else { 30 })))];
            slots.fixed(20.0, row);
        }
    });
    root.style.position = Position::Static;
    root.style.size.width = length(300.0);
    root.recount();
    root
}

#[test]
fn static_rows_with_absolute_icons() {
    let space = Size { width: AvailableSpace::Definite(300.0), height: AvailableSpace::Definite(600.0) };
    let mut counts = Vec::new();
    for n in [100, 1_000, 10_000] {
        let mut live = rename(n, 30);
        live.compute_root(space, &mut (), Schedule::default());
        let row = &mut live.children[0];
        row.children[1].leaf = Some(Label(40));
        let change = row.children[1].settle(false, true, Change::None);
        let change = row.settle(false, false, change);
        live.settle(false, false, change);
        let s = live.compute_root(space, &mut (), Schedule::default());
        let mut cold = rename(n, 40);
        cold.compute_root(space, &mut (), Schedule::default());
        assert_eq!(live.layout(), cold.layout());
        for (a, b) in live.children.iter().zip(&cold.children) {
            assert_eq!(a.layout(), b.layout());
            for (x, y) in a.children.iter().zip(&b.children) {
                assert_eq!(x.layout(), y.layout());
            }
        }
        counts.push((n, s.calls, s.misses, s.placements));
    }
    assert!(counts.iter().all(|x| x.1 <= 4), "(rows, calls, misses, placements) {counts:?}");
}
```

## Run output

`cargo test --locked -p gui --test qa_overflow_codex`

```text
thread 'static_rows_with_absolute_icons' (14719160) panicked at crates/gui/tests/qa_overflow_codex.rs:57:5:
(rows, calls, misses, placements) [(100, 102, 1, 0), (1000, 1002, 1, 0), (10000, 10002, 1, 0)]
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.96s
```

`GUI_COLD_CHECK=1 cargo test --locked -p gui --test qa_overflow_codex`

```text
thread 'static_rows_with_absolute_icons' (14719249) panicked at crates/gui/tests/qa_overflow_codex.rs:57:5:
(rows, calls, misses, placements) [(100, 102, 1, 0), (1000, 1002, 1, 0), (10000, 10002, 1, 0)]
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.74s
```

## r2 verify

**FIXED · PASS.** At 100, 1,000 and 10,000 static rows, the original check measured exactly one layout call, one miss and zero placements at each size, plain and with `GUI_COLD_CHECK=1`. Every box and scrollable overflow rect matched a fresh tree. The temporary QA file was deleted after both runs.

The permanent tests passed in both modes for absolute and fixed icons. Widening the edited icon from 8 to 24 px put its left edge at 276 px in a 300 px viewport and 376 px in a 400 px viewport. Every layout and the root’s hoisted list matched cold. The positioned generator also passed in both modes across 64 seeds, 24 edits per seed and four schedules, including switches between static and relative roots.
