PASS

I reran the four round-one repros at their original integer pointer coordinates. Plain and `GUI_COLD_CHECK=1` runs produced identical values.

| Repro | Result | Observed |
|---|---|---|
| adjacent_rows | FIXED | At (60, 30), red [255, 0, 0, 255], mark 0, row 1. |
| mismatched_stack | FIXED | At (25, 75), red [255, 0, 0, 255], mark 1, row 0. |
| rounded_corner | FIXED | At (31, 21), black [0, 0, 0, 255], mark 0, row 0. |
| width_value_or_closure | FIXED | At (50, 60), both fixed and bound width 4 produced fill [153, 153, 153, 255]. |

2. **Geometry verified.** GPU packing and hit testing call `BarParams::geometry` at `crates/gui/src/chunk/kinds/mod.rs:729` and `:292`. Hit testing uses continuous device-pixel x to select candidate columns and test the silhouette. The Rust distance test at `:379` and the shader at `crates/gui/src/chunk/kinds/bars.wgsl:46` round only the value-end corners and cap the radius by both half extents. The mounted floor flag and M4 preparation use the same page-alignment predicate at `crates/gui/src/chunk/plot.rs:625` and `crates/gui/src/chunk/kinds/m4.rs:318`. Dispatch checks that flag before passing the floor to the hit test.
3. **Colour routing verified.** `crates/gui/src/chunk/plot.rs:411` documents the order. An area starts with its edge flag clear. Width and stroke set it, and colour reads it at `:417`.
4. **Referee verified by inspection.** `crates/gui/tests/plot_marks.rs:19` derives the expected owner from screenshot colours, including white gaps, and independently identifies adjacent rows by pixel x. The first probe in each scene covers the original failure coordinate. Seeded pixel centres exercise the silhouettes, including top and bottom corners and aligned and uneven floors. At `:110`, the generator varies line, area, bar, setter order, and fixed or bound inputs. Its first area probe compares fixed and bound output and checks the edge colour explicitly. These assertions distinguish each of the four reported mutations. The mutation runs themselves were the implementer's round-two evidence.
5. **Round-one guarantees verified.** The scenarios passed their assertions for one repaint, zero layout measures and placements, and zero chunks recorded in a steady frame. Bar hover queries candidate columns and tests at most four M4 representatives per column via page summaries (`crates/gui/src/chunk/kinds/mod.rs:309`). The lookup still visits series pages. This was a source check of per-point work, without a timing measurement.

In each mode, all nine `plot_marks` scenarios, all 38 `--lib chunk` tests and both individual dispatch checks passed. The temporary repro target was removed.
