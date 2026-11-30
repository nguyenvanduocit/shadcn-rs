# PLOT-MARKS round 1 · Claude review · FAIL

The orchestrator saved this from the reviewer's returned text. The reviewer deleted its repro `crates/gui/tests/repro_pmk.rs`.

## IMPORTANT 1: a bound width on an area sends a later `.color()` to a different part than a fixed width does

**Failure classes:** 8 and 12.

**Code path.**
1. `plot.rs` `area()` (~274) sets `p.width = 0.0`.
2. `Mark::width` (~437) with `Value::Bound` goes through `Reader::set` (~205). That stores the reader and leaves `p.width` at 0.
3. `Mark::color` (~404) chooses fill or edge by `p.width <= 0.0 && p.area.is_some()`, which reads the stale fixed field.

So `area(s).width(|| 3.0).color(red)` colours the fill, while `area(s).width(3.0).color(red)` colours the edge. The reverse case breaks the same way: `stroke(c, 2.0).width(|| 0.0).color(x)`.

**Repro.** The test drew `area(top).width(W).color(red)` on a 100×100 plot, once with W = 3.0 and once with W = || 3.0.

| Width | Edge pixel at (50, 40) | Fill pixel at (50, 80) |
|---|---|---|
| `3.0` (fixed) | `[204, 34, 34, 255]` | `[153, 153, 153, 255]` |
| `\|\| 3.0` (bound) | `[0, 0, 0, 255]` | `[204, 34, 34, 255]` |

The test FAILED.

**Fix direction.** The fill-or-edge choice must not depend on a value that is resolved only when paint runs. Record a "has an edge" flag that `stroke` and `width` set and `color` reads.

**Generator edit.** The seeded referee should also generate line and area marks, with a bound or fixed width and colour in random setter order, and compare them against a fresh plot with fixed values.

## NIT

- `events.rs:52`: `PointerEvent` is no longer `Copy`, and it has a `pub(crate)` field. This public API change is not in the report.
- On an area, the colour routing depends on setter order (`color` after `stroke`). This is unchanged, but it is not documented on `Mark::color`.

## Out of scope

None with evidence. Hover hit-tests the raw series, while paint draws M4-compacted columns. This predates the change and was not reproduced.

## Probed and passed

- **Classes 1, 2, 6, 3 and 19:** pass. Dispatch takes an `Arc` clone of the `Drawing` per handler, so there is no per-event copy of the series data.
- **Classes 8 and 18, bars:** pass. Stacked and grouped bars and setter order are correct.
- **Class 12:** only the group, row and centre assertion is independent, and it covers bars only.
- **Invalidation:** repaint 1, layout 0, steady 0.
- **Hover:** a binary search per mark.

## Runs

Each plain and with `GUI_COLD_CHECK=1`:

| Test | Result |
|---|---|
| `plot_marks` | 5 |
| `--lib chunk` | 38 |
| the 2 dispatch tests | 2 |

All passed.
