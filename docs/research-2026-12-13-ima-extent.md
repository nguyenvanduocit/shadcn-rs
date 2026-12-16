# IMA-EXTENT: lengths stay finite and within ±2^25 px (issues #1147, #1149; D447, D449, D460, D461)

Engine lane, layout contract. Owner of the contract: the architect (ADR-0055 §7). Owner of the budget:
performance-dx-lead (D461). Failure class 63.

## Goal and workload

Every layout length that crosses a node boundary is finite and within ±E, with E = 2^25 = 33,554,432 px.
This covers questions, answers, the margin pair, placements, overflow and baselines. Legal CSS reaches past f32
max. In #1147, a 1fr/2fr grid over a column-wrap chain triples per level. It reaches 9.6e31 px at 128 levels
and infinity near 156. After that, NaN free space turns every cache hit into a miss and breaks R3 and R5. The
workload is `layout_bench 5000` (7 cold layouts, about 1M runs, 0.5M leaf measures and 1M placements), plus
chains at ten repetitions of the #1145 and #1147 blocks and of seeds 8, 1000045, 167 and 261.

## Peers (how they bound a length, and where they break)

- **Blink and WebKit.** `LayoutUnit` is 26.6 fixed point. It saturates inside its constructors and operators:
  WebKit `references/webkit/Source/WebCore/platform/LayoutUnit.h:77-85` (`clampTo<int>`) and `:278-284` (a 64-bit
  multiply with a saturation check). So a sum or a placement offset is bounded because the add that made it
  was. CSS lengths are clamped at style time to `kMaxValueForCssLength`; Chrome 145 reports 33,554,428.
  Where saturation would change the answer, Blink declines the operation:
  - an fr expansion into a saturated width (`grid_track_sizing_algorithm.cc:1298-1307`);
  - a saturated grid area is zeroed (`grid_item.cc:482-497`);
  - a block's margin strut is guarded (`block_layout_algorithm.cc:1388-1390`).

  Peer tests: `grid_layout_algorithm_test.cc:308-325` (huge track sizes), `box_strut_test.cc:105-123`.
- **Ladybird.** `CSSPixels` is the same 26.6 type. Add and subtract saturate
  (`references/ladybird/Libraries/LibWebCommon/PixelUnits.h:187-192`), and the constructor clamps (`:154`).
  `max_dimension_value` is 17,895,700, taken from Firefox (`:78`).
- **Servo.** `Au` clamps at the translate add (`geom.rs:836-840`), not at the placement.
- **Taffy.** It has no bound and stays f32 throughout. Its `balance_row_large_sizes` test only covers sizes that
  fit.

Their lesson is to put the bound in the arithmetic and not in a check on every field. We keep f32 inside a run,
in Taffy's order, so that the 6,688 Taffy fixtures stay bit-identical. We then bound at the producing operation.
A sum of k bounded f32 values is finite, since k·E is far below f32 max. A value can therefore only leave the
domain through an operation that compounds across nodes.

## Design (D460, D461)

Each length is guarded once in release, at its producer (`crates/gui/src/layout/engine/domain.rs`, one `Site`
per kind; the `saturated` counter in `Stats`).

| Kind | Site | Where | Release cost |
|---|---|---|---|
| Absolute style length, percentage over 1, calc | `Style`, `Percent` | `BoxStyle::settled` with a cold repair; `calc::resolve` | off the layout path (about 170 instr per built style) |
| Leaf measure (NaN becomes 0) | `Measure` | `domain::measured`, one integer-max branch | about 10 instr |
| Taffy grid answer, `grid_widths` | `GridAnswer` | `grid::fallback`, `intrinsic::grid_widths` | one branch per struct |
| Taffy's questions, Taffy's placements | `ForeignQuestion`, `ForeignPlacement` | `compute_child_layout`, `set_unrounded_layout` | one branch per struct |
| Container size before its children run | `Sum` | flex, typed outer and line sums, block outer | per container |
| Intrinsic outer and fixed sum | `Size` | `BoxWidths::outer`, `Widths::fixed` | per pair |
| Ratio multiply | `Ratio` | `ratio::transfer` | per transfer |
| Placement location | `Placement` | `View::place_own` | 2 fields |
| Run-exit size, for row, stack, own grid, inline and leaf; lines everywhere | `Size` | `run_own` | one branch |
| Overflow union | `Placement` | `domain::overflowed` | one branch per run |

Debug assertions only:
- all 22 placement fields of an own placement;
- every question and answer field at a crossing (`reads::answer_child`);
- the run-exit size of an algorithm that saturated its own size (typed, block, flow-root, flex with a ratio, flex
  fallback, grid fallback).

The integer-max check (`max(bits & 0x7fff_ffff) <= E.to_bits()`) is one branch per struct, and it also rejects
NaN. Iterating an array by value was not unrolled and cost ×1.038. Short-circuit float compares cost ×1.019.

## What was learnt

- **The size must saturate before the children run (seed 261).** A block resolved its size, laid out the
  children at that size, and only then saturated. The children had already been placed past E.
- **Release re-checks mask producers.** With the run-exit size check kept in release for every algorithm,
  skipping the `Sum` or `GridAnswer` guard stayed green. That is why R4 keeps the exit check only where no
  producer saturated.
- **Taffy writes item sizes of 2E into its own grid placements.** Foreign placements are therefore entered in
  full (22 fields), and own placements check only their location.
- **The ratio transfer is redundant on every chain we have.** Skipping `Site::Ratio` is not caught, because the
  downstream `Sum` and `Size` producers saturate the same value. The guard is kept, because a ratio multiply
  from bounded operands can leave E, and `ratio_transfer_stays_in_the_extent` pins the bounded result. A chain
  that isolates it would need a ratio whose transfer is not followed by a sum. None of the generated chains has
  one.
- **Style entry.** Clamping in `From<Length>` cost +216M on the bench, because `BoxStyle::default()` stopped
  constant-folding. The check now sits in `settled()`, with a cold repair, and `default()` skips it; a test pins
  the default inside the domain.

## Chrome controls (Chromium 145, `crates/gui/tests/chrome_layout/extent_*.html`)

- `extent_flex_sum`, `extent_percent`, `extent_ratio` and `extent_block_sum` match.
- `extent_style` is BETTER: one bound of 2^25, against Blink's `kMaxValueForCssLength` of 33,554,428 for a CSS
  length and its `LayoutUnit` maximum of 2^25 − 1/64.
- `extent_fr_grid` is a known bug, #1163 on GRID-RATIO: Taffy expands 1fr/2fr into the saturated width, and
  Blink declines.

## #1149 (seed 1000045 against Chrome)

The traces are in `docs/m10/ima-extent-1149/` (`ima-extent-1149.sh`, `compare.py`, `trace.log`).
- At width 0 and at 400, gui's root is 2348 × 5,592,530.5 and Chrome's is 2348 × 1249. 54 boxes differ in
  size, all at or above level 115.
- The value that reaches E is the chain's max-content sum. It saturates as Blink's does, and E/3^k widths flow
  down through the fr levels.
- The divergence itself is level 115, a FrGrid with 1fr 2fr columns. Asked a fit-content width of 286 with no
  known width, it answers 10,710 × 628, where Chrome gives 286 × 208.
  - Taffy maps definite available space without a known size to MaxContent before Expand Flexible Tracks
    (`references/taffy/src/compute/grid/track_sizing.rs:339-349`). The 1fr track therefore takes the item's
    max-content contribution.
  - Blink lays the grid out at a definite fit-content inline size (`grid_layout_algorithm.cc:332-345, 367`).
- This is Taffy's grid sizing, not an extent producer. It is filed as #1164 on GRID-RATIO.

## Budget (D461)

`layout_bench 5000` cold, one thread, median of 7 interleaved runs (`docs/m10/ima-extent-d448.sh`). The numbers
are in the handoff. Counts: 140,005 misses, 60,000 leaf measures, 0 saturated, no allocation.

## Revisit when

- GRID-RATIO adopts Blink's declined fr expansion (#1163) or fit-content grid sizing (#1164). Recheck the
  `extent_fr_grid` known bug and seed 1000045 then.
- A chain is found in which the ratio transfer is the only producer. Give `Site::Ratio` its broken variant then.
- The scroll container takes over content-size saturation. Overflow can then drop its per-run branch (D461).
