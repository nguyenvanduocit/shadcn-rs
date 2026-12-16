//! The column rules against Blink's own unit tests
//! (`references/chromium/third_party/blink/renderer/core/layout/table/
//! table_layout_utils_test.cc`), their numbers kept, and against the
//! failure TABLE-LAYOUT fixes (#290, #1174): a column narrower than the
//! unbreakable content of one of its cells.

#![expect(
    clippy::indexing_slicing,
    clippy::float_cmp,
    reason = "tests: small fixed vectors, and numbers that are exact in f32"
)]

use super::*;

fn column(min: f32, max: f32, percent: Option<f32>, constrained: bool) -> Column {
    Column {
        min,
        max,
        percent,
        constrained,
        mergeable: false,
    }
}

fn spanning(span: usize, min: f32, max: f32, percent: Option<f32>) -> Spanning {
    Spanning {
        start: 0,
        span,
        widths: CellWidths {
            min,
            max,
            percent,
            constrained: false,
        },
    }
}

/// `:55` DistributeColspanAutoPercent.
#[test]
fn blink_colspan_percent_goes_to_columns_by_max() {
    let mut sizes = Vec::new();
    let mut columns = [
        column(0.0, 10.0, None, false),
        column(0.0, 20.0, None, false),
        column(0.0, 10.0, Some(30.0), false),
    ];
    spread(&spanning(3, 0.0, 0.0, Some(60.0)), 0.0, &mut columns, &mut sizes);
    assert_eq!(columns[0].percent, Some(10.0));
    assert_eq!(columns[1].percent, Some(20.0));

    let mut columns = [
        column(0.0, 0.0, None, false),
        column(0.0, 0.0, None, false),
        column(0.0, 10.0, Some(10.0), false),
    ];
    spread(&spanning(3, 0.0, 0.0, Some(60.0)), 0.0, &mut columns, &mut sizes);
    assert_eq!(columns[0].percent, Some(25.0));
    assert_eq!(columns[1].percent, Some(25.0));
}

/// `:93` DistributeColspanAutoSizeUnconstrained.
#[test]
fn blink_colspan_min_goes_to_auto_columns_by_max() {
    let mut sizes = Vec::new();
    let mut columns = [
        column(0.0, 10.0, None, false),
        column(0.0, 10.0, None, false),
        column(0.0, 20.0, None, false),
    ];
    spread(&spanning(3, 100.0, 100.0, None), 0.0, &mut columns, &mut sizes);
    assert_eq!([columns[0].min, columns[1].min, columns[2].min], [25.0, 25.0, 50.0]);
}

/// `:121` DistributeColspanAutoSizeConstrained.
#[test]
fn blink_colspan_min_goes_to_fixed_columns_by_max() {
    let mut sizes = Vec::new();
    let mut columns = [
        column(0.0, 10.0, None, true),
        column(10.0, 10.0, None, true),
        column(0.0, 20.0, None, true),
    ];
    spread(&spanning(3, 100.0, 100.0, None), 0.0, &mut columns, &mut sizes);
    assert_eq!([columns[0].min, columns[1].min, columns[2].min], [25.0, 25.0, 50.0]);
}

/// `:149` DistributeColspanAutoExactMaxSize: a target equal to the max
/// guess gives every column its max, untouched by distribution math.
#[test]
fn blink_exact_max_target_keeps_every_max() {
    let widths = [0.1_f32, 22.123_456, 33.789_012, 2000.345_7];
    let columns = [
        column(0.0, widths[0], None, false),
        column(3.333_33, widths[1], None, false),
        column(3.333_33, widths[2], None, false),
        column(0.0, widths[3], None, false),
    ];
    let mut sizes = Vec::new();
    distribute(widths.iter().sum(), &columns, true, &mut sizes);
    assert_eq!(sizes, widths);
}

/// `:187` ComputeGridInlineMinMax (layout pass).
#[test]
fn blink_grid_min_max() {
    let plain = [
        column(10.0, 100.0, None, false),
        column(20.0, 200.0, None, false),
        column(30.0, 300.0, None, false),
    ];
    assert_eq!(grid_min_max(&plain, 0.0), (60.0, 600.0));

    let percent = [
        column(10.0, 99.0, Some(10.0), false),
        column(10.0, 10.0, None, false),
        column(10.0, 10.0, None, false),
    ];
    let (min, max) = grid_min_max(&percent, 0.0);
    assert_eq!(min, 30.0);
    assert!((max - 990.0).abs() < 1e-3, "{max}");

    let mixed = [
        column(10.0, 100.0, Some(10.0), false),
        column(10.0, 10.0, Some(10.0), false),
        column(10.0, 800.0, None, false),
    ];
    let (min, max) = grid_min_max(&mixed, 0.0);
    assert_eq!(min, 30.0);
    assert!((max - 1000.0).abs() < 1e-3, "{max}");
}

/// #1174: a column whose cell holds an unbreakable 420 px identifier, in a
/// table given 400 px, is never narrower than 420: the table grows past its
/// width (its scroll container scrolls) instead of the cell painting into
/// the next column. The old per-row `Fr(1)` grids gave it 133 px.
#[test]
fn unbreakable_cell_widens_its_column_past_the_table() {
    let mut c = Constraints::default();
    // Header row, then two body rows: the identifier, and short text.
    for cells in [
        [(30.0, 30.0), (50.0, 50.0), (40.0, 40.0)],
        [(420.0, 420.0), (24.0, 24.0), (24.0, 24.0)],
        [(60.0, 120.0), (24.0, 24.0), (24.0, 24.0)],
    ] {
        for (i, (min, max)) in cells.iter().enumerate() {
            c.add(i, 1, CellWidths::new(*min, *max, None, Some(96.0), None, None));
        }
    }
    let columns = c.finish(0.0).to_vec();
    let (grid_min, _) = grid_min_max(&columns, 0.0);
    let target = 400.0_f32.max(grid_min);
    let mut sizes = Vec::new();
    distribute(target, &columns, true, &mut sizes);
    assert!(sizes[0] >= 420.0, "{sizes:?}");
    assert!(sizes.iter().all(|s| *s >= 96.0), "min-w-24 holds: {sizes:?}");
    assert_eq!(sizes.iter().sum::<f32>(), target);
}

/// Surplus past every max goes to auto columns by their max (§3.9.4, the
/// "above max" case), so a wide table keeps its columns' proportions.
#[test]
fn surplus_goes_by_max() {
    let columns = [column(10.0, 100.0, None, false), column(10.0, 300.0, None, false)];
    let mut sizes = Vec::new();
    distribute(800.0, &columns, true, &mut sizes);
    assert_eq!(sizes, [200.0, 600.0]);
}

/// Between min and max, each auto column grows by what it lacks of its max.
#[test]
fn between_min_and_max_by_shortfall() {
    let columns = [column(100.0, 200.0, None, false), column(100.0, 400.0, None, false)];
    let mut sizes = Vec::new();
    distribute(300.0, &columns, true, &mut sizes);
    assert_eq!(sizes, [125.0, 175.0]);
}

/// A spanning cell wider than its columns widens them; one that is not
/// leaves them as they are. A span past the last column is clipped.
#[test]
fn colspan_widens_only_when_wider() {
    let mut c = Constraints::default();
    c.add(0, 1, CellWidths::new(50.0, 50.0, None, None, None, None));
    c.add(1, 1, CellWidths::new(50.0, 50.0, None, None, None, None));
    c.add(0, 2, CellWidths::new(60.0, 60.0, None, None, None, None));
    assert_eq!(c.finish(0.0).iter().map(|c| c.min).collect::<Vec<_>>(), [50.0, 50.0]);

    let mut c = Constraints::default();
    c.add(0, 1, CellWidths::new(50.0, 50.0, None, None, None, None));
    c.add(1, 1, CellWidths::new(50.0, 50.0, None, None, None, None));
    c.add(0, 9, CellWidths::new(300.0, 300.0, None, None, None, None));
    let columns = c.finish(0.0);
    assert_eq!(columns.len(), 2);
    assert_eq!(columns.iter().map(|c| c.min).sum::<f32>(), 300.0);
}

/// A fixed `width` is the column's max; an unconstrained cell of the same
/// column adds only its min (Blink `:245-251`).
#[test]
fn fixed_width_cell_caps_column_max() {
    let mut c = Constraints::default();
    c.add(0, 1, CellWidths::new(20.0, 500.0, None, None, None, None));
    c.add(0, 1, CellWidths::new(10.0, 10.0, Some(100.0), None, None, None));
    let columns = c.finish(0.0);
    assert!(columns[0].constrained);
    assert_eq!((columns[0].min, columns[0].max), (20.0, 100.0));
}

/// Border spacing sits between columns that take room, not at the edges
/// of the grid (the table's padding holds those).
#[test]
fn locations_put_spacing_between() {
    let columns = [column(0.0, 0.0, None, false); 3];
    let mut out = Vec::new();
    locations(&columns, &[10.0, 20.0, 30.0], 2.0, &mut out);
    assert_eq!(out, [(0.0, 10.0), (12.0, 20.0), (34.0, 30.0)]);
}
