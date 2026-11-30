# PLOT-MARKS r1

## Mounted colour

`Mark::color` and the colour argument of `Mark::stroke` accept
`IntoValue<Color, M>`. The drawing resolves bound colours when it packs
the mark parameters. A flat area fill and its edge own separate bindings,
so setting the edge preserves the fill. A later fixed colour replaces the
reader for that field. A fixed gradient replaces the flat fill reader.

The scheme-switch integration test first produced four E0308 errors for
the closure arguments. It exercises a line and bar plus both the fill and
edge of a stacked area. It samples each painted feature and compares the
whole recoloured image with a newly mounted fixed-colour plot.

## PORT-content caller

Keep the mounted plot's existing `x_with` and `y_with` view bindings.
In `Geometry::marks`, use the port's `geometry: Computed<Self>` for the
width, left edge and series colour. The complete per-series selection is

```rust
let color = move || geometry.with(|g| g.chart.config.get(j).map_or(Color::TRANSPARENT, |s| s.color));
p = p.mark(match chart.mark {
    ChartMark::Area => {
        let a = area(*s).natural().color(move || color().opacity(0.4)).stroke(color, 1.0);
        match j.checked_sub(1).and_then(|i| data.get(i)) {
            Some(below) => a.on(*below),
            None => a,
        }
    }
    ChartMark::Line => line(*s).natural().color(color).width(2.0),
    ChartMark::Bar { bar_padding, .. } => bars(*s)
        .width(move || geometry.with(|g| g.bar(j, bar_padding).1))
        .offset(move || geometry.with(|g| g.bar(j, bar_padding).0))
        .radius(BAR_RADIUS)
        .color(color),
});
```

PORT-content owns the caller. Its current checkout already reads the colour
from the computed geometry; the two bar setters replace the fixed pair.

## Geometry and hit testing

The [research note](../research-2026-11-30-plot-marks.md) records the peer
behaviour. Width and left offset resolve under the node's existing drawing
tracker. Setting width recentres a bar until an explicit offset follows.
The same resolved numbers feed the GPU parameter block and paint reach.
No setter maps over points. The drawing keeps the frame's view and series
snapshots. Pointer dispatch gives the handler the receiving node's drawing
and content box. Hover searches the snapshot's existing index, accounts
for each group's offset and width, and reports the selected bar's centre
at its value end. A handler can change the data during dispatch and the
rest of that dispatch still reads the mounted picture.

## Regression tests and referee

Width and offset closures produced E0308 on the original API. With working
geometry setters and the old hit path deliberately retained, seed 615 found
a red pixel for group 0; hover returned group 1, row 0. Both the live and
cold plots shared that hit bug. The independent group/row assertion caught it.

| Failure classes | Evidence |
|---|---|
| 1 | A second mark's reader panics while the first mark changes width. The previous pixels survive and the width change appears after recovery. |
| 2, 6 | A pointer-enter callback appends a point and changes width before the move handler. Hover reports the old snapshot until paint and then reports the new point. A superseded offset reader would panic if evaluated. |
| 3, 19 | Removing the plot, then writing its width source, invokes zero readers and records zero chunks. |
| 8, 9, 11, 13, 18 | Nine seeded slot and append edits. At every step a fresh fixed plot with fresh series provides the pixel and hover reference. Interior pixels, group, row, and centre are checked independently. Node IDs remain stable and the steady frame records zero chunks. |
| 18 | A scheme change updates line, bar, stacked fill, and stroke. See the colour test above. |

## Final gate

All five integration tests in `cargo test --locked -p gui --test plot_marks`
passed plain and with `GUI_COLD_CHECK=1`. The existing five
`chunk::tests::plots` tests, the plot hover handler ordering test, and the
stationary-pointer dispatch test also passed in both modes. This gives
12 tests in each mode. `cargo clippy --locked -p gui --all-targets --
-D warnings` passed. Rustfmt check passed for all four touched Rust files.

## Earlier workspace checks for the colour change

- The new `plot_marks` test and the five `chunk::tests::plots` library
  tests passed plain and with `GUI_COLD_CHECK=1`. The colour change
  recorded one repaint, zero layout measures and placements, preserved
  every frame node ID, and recorded zero chunks on the next steady frame.
- `python3 tools/score.py --measure` exited 0 with 57 cases, zero
  regressions, and one failed command. Running the content harness directly
  reproduced the failure in `adding_a_chart_point`: 35 bindings versus
  the expected 1, with zero setups and unmounts.
- `tools/check.sh` built the workspace, passed gui Clippy and dependency
  bans, and exited 1. Shared shadcn files failed formatting and its docs
  example failed Clippy at docs/component.rs:241 and docs/mod.rs:694.
  Filed with PORT-content in the issue ledger.

## Round 2

The four review probes reproduced on the round-one tree. The mounted bar
parameter block now records whether the floor spans the same rows page by
page. GPU preparation uses that same alignment rule, including for direct
chunk callers. The buffers can have different capacities because the shader
receives each buffer's own offsets.

Paint and hover use `BarParams::geometry` for the device-pixel width, left
edge and radius limit, and the same view scales, base and M4 column
boundaries. Hover queries the columns whose bars could contain the
continuous pointer, visits their reduced instances in reverse paint order,
and tests the bar silhouette. The Rust distance test mirrors the shader's
rounded-rectangle distance at the value end. A gap between bars has no
bar hit. The plot's line, area and scatter point-selection contracts remain
available. The pointer event carries the mounted drawing, its content box
and scale in a crate-private field. This makes `PointerEvent` cloneable
and removes its former `Copy` implementation.

An area's colour sets the fill until a width or stroke setter requests its
edge. Later colour setters target the edge, including when its width
resolves to zero. The rule is documented on `Mark::color`. The chart
caller example above already applies fill, then stroke, in that order.

The bar referee reads the GPU screenshot. It samples the review coordinates
and 179 seeded pixel centres per scene, maps opaque red, black and white
to their expected owner (white has none), and compares that result with
actual pointer dispatch. Mixed antialiased pixels have no unique colour
owner and are excluded. The scenes include adjacent rows, compatible
and short stack floors, and rounded bars extending in either direction.
A separate 12-step generator compares line, area and bar pixels under
fixed and bound widths and colours in different setter orders with fresh
fixed plots and explicit colour probes.

Each defect was also reintroduced **in isolation** after the new referee
passed. Each mutation failed its named test both plain and cold, and was
removed before testing the next mutation.

| Mutation | Independent pixel evidence |
|---|---|
| Restrict the bar candidate to the nearest rounded integer x | `adjacent_pixel_owner`: red pixel (60, 30) lost its hit. Round one had returned row 0 there instead of row 1. |
| Accept the available floor row even when the floor is short | `uneven_floor_pixel_owner`: red pixel (25, 75) reported black mark 0. |
| Set the hit radius to zero | `rounded_pixel_owner`: black pixel (31, 21) reported red mark 1. |
| Select fill or edge from the stored width | `seeded_edge_intent_pixels`: the bound area's edge painted black at (50, 20); the fixed area's edge painted red. |

Final verification passed plain and with `GUI_COLD_CHECK=1`: all nine
`--test plot_marks` scenarios, all 38 `--lib chunk` tests, and the two
named dispatch tests (hover-handler ordering and stationary-pointer
dispatch). All-target gui Clippy passed with `-D warnings`. Rustfmt
passed on the seven touched Rust files. The macOS linker emitted its
compact-unwind size warning when linking the gui library tests.
