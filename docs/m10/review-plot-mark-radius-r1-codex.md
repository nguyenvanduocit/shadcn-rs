# PLOT-MARK-RADIUS r1, Codex review (copied by the orchestrator)

FAIL — two IMPORTANT findings.

1. [IMPORTANT] crates/shadcn/src/chart.rs:342 — a radius change reloads every chart row. The row watcher compares the
   whole `ChartMark`, so changing `Bar.radius` calls `load_series`, which rebuilds the sample vectors and calls
   `Series::set` (chart.rs:1108; gui chunk/series.rs:973). At a fixed 200 × 200 viewport the radius-change frame
   uploaded 2,200 bytes for 8 rows and 52,792 bytes for 4,096 rows. The mounted-chart test checks pixels, node
   identity and layout, so a full data reload passes it.
   Fix: make series loading depend on row data and mark kind only; keep radius out of the inputs that trigger row
   cloning, domain and position work or resident series replacement. Keep the fixed-viewport regression.
2. [IMPORTANT] crates/gui/src/chunk/kinds/mod.rs:779 — a radius change reruns M4 even when the source samples and
   their projection are unchanged. `Bars::update` always calls `state.m4.update`, which rebuilds and uploads the
   column-boundary table (m4.rs:424), and `Bars::compute` dispatches M4 again (mod.rs:797). A direct gui repro
   uploaded 1,280 bytes at 100 px and 6,880 bytes at 800 px: 8 bytes per extra column. The existing test
   (plot_marks.rs:1156) compares radius with a colour change, which takes the same path, so a colour change has the
   same per-column cost.
   Fix: keep the M4 buffers and skip their upload and compute when the source, floor and projection are unchanged.
   A radius-only (or colour-only) update writes the bar style uniform and draws with the retained points.

Checked by inspection, no finding: the CPU hit test and the shader agree on corner order, mirroring, device scale and
the half-short-side clamp; the Rust upload and the WGSL struct agree on the 48-byte layout (radii at 16, colour at 32).

## Repro (crates/shadcn/tests/poc_pmr_codex.rs, removed)

```rust
use gui::chunk::plot::{bars, plot, series};
use gui::prelude::*;
use gui::{Color, Corners, Scenario, ScenarioError, Signal};
use shadcn::{ChartMark, ChartRow, ChartSeries, ChartXy, chart_xy};

fn mark(r: f32) -> ChartMark {
    ChartMark::Bar { group_padding: 0.2, bar_padding: 0.0, radius: Corners::all(r) }
}

#[test]
fn radius_upload_is_independent_of_rows() -> Result<(), ScenarioError> {
    let measure = |n: u16| -> Result<u64, ScenarioError> {
        let rows = (0..n).map(|i| ChartRow::new(f32::from(i), String::new(), String::new(), vec![1.0])).collect();
        let chart = Signal::new(ChartXy::new(mark(0.0), vec![ChartSeries::new("A".into(), Color::BLACK)], rows));
        let mut s = Scenario::measuring(move || chart_xy(move || chart.get()).size(200.0), 200, 200, 1.0)?;
        s.settle()?;
        s.act("radius", || chart.update(|c| c.mark = mark(4.0)));
        Ok(s.frame("radius")?.drawn.uploaded)
    };
    assert_eq!(measure(8)?, measure(4096)?);
    Ok(())
}

#[test]
fn radius_upload_is_independent_of_columns() -> Result<(), ScenarioError> {
    let measure = |width: u16| -> Result<u64, ScenarioError> {
        let data = series();
        data.append(&[1, 2], &[0.8, 0.6]);
        let r = Signal::new(0.0);
        let mut s = Scenario::measuring(move || {
            plot().x(0, 3).y(0.0, 1.0).mark(bars(data).radius(move || r.get()))
                .build().width(f32::from(width)).height(64.0)
        }, u32::from(width), 64, 1.0)?;
        s.settle()?;
        s.act("radius", || r.set(4.0));
        Ok(s.frame("radius")?.drawn.uploaded)
    };
    assert_eq!(measure(100)?, measure(800)?);
    Ok(())
}
```

Output: `radius_upload_is_independent_of_columns` left 1280 right 6880 (FAILED); `radius_upload_is_independent_of_rows`
left 2200 right 52792 (FAILED).
