# FAIL — DRAW-BATCH-COUNT r1

## Important

1. **Chart replay omits GPU calls (class 11).** `crates/gui/src/gpu/frame.rs:3662` charges one draw per replay. `crates/gui/src/chunk/runtime.rs:1771` binds group 0 and loops over commands. Each successful command sets a pipeline and issues a direct or indirect draw at lines 1732–1758. None of those calls feeds the tally. The harness compares two counts of the same outer op at `crates/shadcn/tests/draw_batch_measure.rs:157`, so it passes even when a chart reports zero pipeline and bind sets. Count at the issuing sites.

Full repro, `crates/shadcn/tests/poc_dbc_codex.rs`:

```rust
use gui::{Scenario, ScenarioError, div};
use gui::prelude::*;
use shadcn::{ChartMark, ChartRow, ChartSeries, ChartXy, chart_xy};

#[test]
fn chart_pipeline_and_bind_sets() -> Result<(), ScenarioError> {
    let mut s = Scenario::measuring(|| {
        div().width(480.0).child(chart_xy(ChartXy::new(
            ChartMark::Bar { group_padding: 0.1, bar_padding: 0.1 },
            vec![ChartSeries::new("A".into(), gui::Color::hex(0x2563eb))],
            vec![ChartRow::new(0.0, "0".into(), "G0".into(), vec![2.0])],
        ))).into_element()
    }, 640, 480, 1.0)?;
    let d = s.frame("chart")?.drawn;
    assert!(d.pipeline_sets > 0 && d.bind_sets > 0,
        "draws={} pipelines={} binds={}", d.draws, d.pipeline_sets, d.bind_sets);
    Ok(())
}
```

```text
$ SHADCN_RS_AGENT=REVIEW-DBC-codex GUI_DRAW_BOUND=1 cargo test -q --release --locked -p shadcn --test poc_dbc_codex -- --nocapture
thread 'chart_pipeline_and_bind_sets' (1542972) panicked at crates/shadcn/tests/poc_dbc_codex.rs:15:5:
draws=1 pipelines=0 binds=0
chart_pipeline_and_bind_sets --- FAILED
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.17s
```

2. **A ratio of 1 hides a legal reduction from four runs to three (class 28).** `crates/gui/src/gpu/batch.rs:141` takes the smaller of two achievable counts. Level ordering at line 195 forces an independent right-hand quad to precede left-hand draws on later levels. Moving it last preserves every overlap and groups both quads. Three distinct kinds require at least three runs, so the legal three-run order is optimal. The exhaustive referee independently catches values below the optimum on generated frames, but its inequality accepts this overestimate. Report a proven lower bound for the decision, with the achievable count separately labelled if retained.

Full repro, `crates/gui/tests/poc_dbc_codex.rs`. It imports the production batch and rectangle code. The shim satisfies unrelated private module dependencies.

```rust
#![allow(dead_code)]
use std::ops::Range;
#[path = "../../gui/src/convert.rs"] mod convert;
#[path = "../../gui/src/gpu/damage.rs"] mod damage;
#[path = "../../gui/src/gpu/batch.rs"] mod batch;

// Parent-module types needed to compile the private batch module in isolation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Extra { None }
enum Op {
    Quads { extra: Extra, instances: Range<u32> }, Path(Range<u32>),
    Slug(Range<u32>), Fill(u32), Data(u32), Read(u32), BackdropLayer(u32),
}
fn push_op(ops: &mut Vec<Op>, op: Op) { ops.push(op); }

#[test]
fn lower_bound_on_two_disjoint_regions() {
    use batch::Kind::{Path, Quads, Slug};
    let q = Quads(Extra::None);
    let at = |x| Some(damage::Rect { x0: x, x1: x + 1, y0: 0, y1: 1 });
    let (l, r) = (at(0), at(2));
    let given = batch::measure(&[Path, q, Slug, q], &[l, r, l, l]);
    // Move the right-hand quad last. All three left-hand draws keep their order.
    let legal = batch::measure(&[Path, Slug, q, q], &[l, l, l, r]);
    assert_eq!(legal.runs, 3);
    assert!(given.batches <= legal.runs, "given={given:?}, reachable={}", legal.runs);
}
```

```text
$ SHADCN_RS_AGENT=REVIEW-DBC-codex cargo test -q --release --locked -p gui --test poc_dbc_codex lower_bound_on_two_disjoint_regions
thread 'lower_bound_on_two_disjoint_regions' (1551208) panicked at crates/gui/tests/poc_dbc_codex.rs:26:5:
given=Counts { draws: 4, runs: 4, batches: 4 }, reachable=3
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 8 filtered out; finished in 0.00s
```

## Plausible

- **The ratio mixes pass scopes.** The mirror covers canvas damage parts (`frame.rs:2174`). The encoder adds non-backdrop top-level passes (line 3447) and recursively adds backdrop children (line 3635). Clip mask draws (line 3425), destination-read draws (`gpu/read.rs:689`) and the blit (`frame.rs:3565`) bypass the tally. Use the same pass population for the ratio and document which calls contribute to frame totals.
- **The harness covers too few draw kinds to decide on reordering.** The release harness passed on macOS, reporting base, table, chart and menu at 1, 1, 2 and 1 runs respectively. Measuring initial paint gives a meaningful whole-page sample and opening the menu measures interaction damage. All four fixtures are local constructors (`draw_batch_measure.rs:134`). Measure the actual verdict pages, including a frame with interleaved text, icons, paths or images, before drawing a workload-wide conclusion.

## Nit

- The public GPU call totals belong on `Drawn` per T4. `batch_draws` at `crates/gui/src/scene.rs:1014` only cross-checks the plan. Keep that check inside gui and expose the optional batching diagnostics through the measurement interface. Update `docs/api/gui.txt` for the agreed public fields.

With the flag unset, the canvas loop checks the cached flag per damage rectangle and branches at logged pushes. It allocates no mirror vectors and runs no quadratic scan. Encoder tallies still increment on issued work. An undamaged canvas skips the mirror loop at `frame.rs:2110`.

Both temporary repro files were removed.
