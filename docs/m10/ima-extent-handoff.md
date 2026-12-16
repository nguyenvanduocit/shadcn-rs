# IMA-EXTENT handoff (#1147, #1149)

Engine lane (layout), cap 3. The canonical decision is D449, which keeps D447's finiteness contract and withdraws
D447's boundary clamp. Background is in `docs/research-2026-12-13-measure-bound.md` §15–§16, ADR-0055 §7, and the
committee brief `docs/m10/committee-r5-loop-brief.md`. D448 sets the instruction budget.

## Goal

Every layout length that crosses a node boundary (questions, answers, placement offsets) must be finite and within
±2^25 px (E = 33,554,432, Blink's LayoutUnit range). Today a legal 1fr/2fr grid over a column-wrap chain reaches
9.6e31 px at 128 levels. At about 156 levels it overflows to infinity. A 160-level trace showed 23,366 non-finite
observations. Once NaN appears, NaN ≠ NaN turns every cache hit into a miss (#1147).

## Rule (D449)

**Where to enforce it.** Enforce finiteness at the operation that produces the value, not with a blanket clamp at the
boundary. D447's clamp at every boundary was withdrawn for two reasons: it created new distinct values (an E/3^k and
E/9^k ladder) that broke R5, and it cost ×1.030 instructions against a budget of ×1.003.

**What Blink does.** `grid_track_sizing_algorithm.cc:1298-1307` refuses to expand a track once it would saturate, and
`grid_item.cc:495-497` sets a saturated grid area to zero. Find the matching producer sites in our engine:
- additions of insets, padding, gap or margin (e.g. `intrinsic.rs:713-714`);
- subtractions of possibly negative margins (e.g. `flex.rs:2617`);
- ratio multiplies and divides (`ratio.rs:104-108`);
- fr distribution and track growth;
- percentage resolution;
- sums of children.

Guard each site the way Blink handles it, and pin each site with a Chrome 145 control.

**Open design point (the committee members disagreed).** Choose one of these:
- every crossing still asserts ±E;
- producer sites alone are guarded, and only after a range invariant is shown, i.e. bounded operands imply a bounded
  result at each site.

Bounded operands do not by themselves imply bounded results, because add, subtract and ratio can still overflow. Keep
independent input and output checks in the test referee in either case.

**NaN.** NaN is outside the domain:
- built-in layouts: a debug assertion;
- user layouts: the class 50 fault.

**Failure class 63, "A length outside the layout domain".** It is already reserved in `docs/failure-classes.md` by
LIST-WINDOW-ROWS. That file is claimed by LIST-WINDOW-ROWS until it merges. Write the class text in this handoff and
add it to the file after that merge, claiming the file through guard first.

## #1149: seed 1000045 differs from Chrome

At width 0 and at width 400, Chrome gives root `[0,0,2348,1249]` and gui gives `[0,0,2348,5592530.5]`, on 4 boxes.
The side word sits at about E/6 + 105.

Trace saturation through descendant answers, not only through ancestors. `depth.rs:687-695` currently follows ancestors
only. Then either:
- gui matches Chrome on all four boxes, or
- the trace names the producing operation that reached 2^25, and Blink's handling of it is applied there.

## Gates

- **Red tests first.** Restore `depth::lengths_stay_in_the_layout_extent` from D447 history in this form: both pair
  orders at 10 repetitions, plus seeds 8 and 1000045, at MaxContent and 0, on four schedules, plain and cold. Assert
  that every observed question, answer and box is finite and within ±E. It fails on master today.
- **Broken variants.** One per guarded producer site: skip the guard, and the extent test or a Chrome control turns
  red.
- **R5 and the pinned out-of-domain list.**
  - The D449 R5 gate still passes, with D446 in-domain behaviour unchanged.
  - The pinned out-of-domain list in `docs/m10/ima-edge-d449.tsv` may change only if a chain truly moves into the
    domain. Report every change, and update the pins with the evidence.
- **Unchanged suites.** 674 seeds × 25 states with 0 repeats, 0 second layouts and 0 unequal merges. All 6,688
  `taffy_fixtures` bit-identical, since the largest is 2e7 px. Chrome goldens and the edit oracles pass. `keys::`
  passes.
- **D448 budget (`layout_bench` 5000 cold, GUI_LAYOUT_THREADS=1, median of 7 interleaved runs).**
  - At most ×1.003 against the tree just before this change, and at most ×1.005 cumulatively against the pre-IMA-KEYS
    base.
  - Misses stay at exactly 140,005, leaf measures at 60,000, and saturated fields at 0.
  - No new allocation. The sizes of Key, the cache entry, Answer and NodeCache are unchanged.
  - The rare path keeps a per-worker u32 counter, summed once per pass.

## Progress

(The engineer appends here.)

**r1 in progress (paused for the LIST-WINDOW-ROWS merge).**

- **Red on master.** `depth::lengths_stay_in_the_layout_extent` failed in all 32 combinations. ColumnWrap/FrGrid at
  MaxContent had 78,242 non-finite values; seed 1000045 reached 1.6e21.
- **Guards in `engine/domain.rs`.** It holds E, a saturating `bound`/`enter` on a cold path, a per-thread counter
  summed into `Stats::saturated`, and debug assertions where a question or answer crosses to another node.
- **Where the guards sit:**
  - **Values from code the engine does not own.** These are a leaf measure, Taffy's grid answer and the width in
    `intrinsic::grid_widths`, and the questions Taffy asks a child (`compute_child_layout`, also in `Columns`).
  - **Placements.** Every direct placement write and the scrollable-overflow rect.
  - **Ratio transfer.**
  - **Container sizes.** The intrinsic pair goes through `BoxWidths::outer` and `Widths::fixed`; each run's answer is
    bounded once in `run_own`.
- **FrGrid.** It is Taffy's own grid (`grid::fallback` and `size_tracks`), so its `fr` expansion can only be guarded
  where its numbers enter the engine. That guard saturates; it does not decline the expansion as Blink does.
- **Results so far:**
  - The extent test passes in release and in debug, and the debug crossing assertions stay silent.
  - The R5 sweep with the extent assertion added to `judge` leaves 25 chains failing.
  - Every one of the 25 fails on a question field only. A container's internal size (content plus insets, computed
    inside its run) reaches its children as `parent_size` or as a known size, and is not yet bounded. The next
    case is seed 167: Typed(Row), then FrGrid at level 1.
- **Next steps.** Bound those container sizes where the algorithms resolve them. Then write the research note,
  the broken variants and the Chrome controls, trace #1149, and run the gates and D448.

**r1, stopped at the D448 gate (2026-12-13).** The brief says to stop and report if a gate cannot be met. D448 (1)
cannot be met at the coverage D449 asks for. The perf-dx-lead and the architect own the next step.

- **The 25 R5 chains were missed guards, not a design question. All are closed.**
  - The producers were the flex container sizes (`set_main_size`, `form_lines`, `empty_container_layout`,
    `determine_container_cross_size`), typed `outer`, `line_sum` and the `line` main sum, and block
    `container_outer_width` and `container_outer_height` (`Site::Sum`).
  - Seed 261 (a Css(Block) root at MaxContent) taught one rule: a container must saturate its size before its
    children are laid out in it. Before the fix, block laid its first child out in E+6 and was cut to E only when its
    run returned, so the live layout gave E and the cold replay gave E−6. That broke R3.
- **Correctness passes.**
  - `depth::` in release: 26 of 26 pass. The R5 sweep with `bounded()` asserted on every chain holds the domain
    pins unchanged and R3 exact. The four growth mutations are caught. `lengths_stay_in_the_layout_extent` passes on
    all four schedules.
  - The debug crossing assertions stay silent, and `domain::tests` passes.
  - `layout_bench 5000 measure`: 140,005 misses and 60,000 leaf measures on one thread and on the pool, with
    saturated 0 (exit 0 on both).
  - Clippy is clean for the lib and all targets, and for typed_layout with the testing feature. fmt is clean.
- **D448 (1) fails.** Seven interleaved pairs, load about 5.5 on 10 CPUs (log in `docs/m10/ima-extent-d448-final.log`):

  | Build | Median instructions | Ratio |
  |---|---:|---:|
  | Guards as identity, same tree | 7,303,003,086 | |
  | Guards on | 7,407,515,898 | ×1.0143 (budget ×1.003) |
  | Against the pre-IMA-KEYS base | | ×1.0185 (ceiling ×1.005) |

  This is already the cheaper form:
  - Each struct is judged by one integer max over its sign-cleared bits, which also rejects NaN, with one branch and
    the repair on a `#[cold]` path. The first per-field form cost ×1.022.
  - Short-circuit float compares cost ×1.019.
  - Iterating an array by value builds a stack loop (×1.038).
- **Where the cost is.** Single-site ablation at the cheaper form, instructions over 7 layouts, built with the
  per-site switch that has since been removed (`docs/m10/ima-extent-ablate2.log`):
  - Placement, 22 fields per write: 47M.
  - Run-exit size and lines: 21M.
  - Leaf measure: 17M.
  - Run-exit overflow: 16M.
  - Intrinsic pair `Size`: 15M.
  - Everything else is within noise.
  - Total 109M. The budget is 22M.
  - Even with the placement check cut to location and size (4 fields), the total is ×1.0093
    (`ima-extent-ablate4.log`).
- **Why the gate cannot be met.** About 1M runs, 0.5M leaf measures and a similar number of placements happen per
  7-layout process. ×1.003 allows 22M instructions over the 7 layouts. That is about 50 per node per layout for every
  guard together. One checked field costs 2 to 4 instructions, and the ADR-0055 §7 referee reads every field: 22
  per placement (66 or more on their own), size and lines per answer, and the question fields. D448's own estimate counted 2 placement offsets per question and about 0.5M questions per
  process. Measured, there are more events, and each placement publishes 22 fields.
- **Options (not decided here):**
  - **(a) Raise D448 (1) to about ×1.015 for this contract.** Keep full coverage, which is the current tree.
  - **(b) Narrow the release guards.** Guard only location and size at placements (×1.0093 measured). Treat
    style-given insets, scrollbar and margin values beyond E as a style-entry rule: clamp absolute lengths when the
    style is built, and accept percentages over 100% of a basis near E as a known gap. This needs an ADR-0055 §7
    wording change, which is the architect's call.
  - **(c) Debug-only guards plus release saturation only at the foreign entries** (leaf measure and Taffy grid,
    about 17M). The own sums would then rely on the debug assertions and the referee. That contradicts D449's
    "held at the producer".
- **Not done yet, because the guard set depends on the choice:**
  - the broken variant for each site and the Chrome 145 controls;
  - the #1149 trace;
  - the research note and the class 63 text in `docs/failure-classes.md`, which is claimed;
  - the remaining filtered gates (typed generator shards, `keys::`, taffy_fixtures, chrome_layout, the edit
    oracles, USER-LAYOUT-MEASURE) and `tools/check.sh`.
- **The tree compiles and clippy is clean.** Merge paths so far:
  - `crates/gui/src/layout/engine/{domain,mod,reads,intrinsic,inline,grid,stack,row,typed,ratio,flex,block}.rs`
  - `crates/gui/examples/layout_bench.rs`
  - `crates/gui/tests/typed_layout/depth.rs`
  - `docs/api/gui.txt`
  - `docs/m10/ima-extent-handoff.md`
  - `docs/m10/ima-extent-d448.sh`
  - `docs/m10/ima-extent-producers.py`
  - `docs/m10/ima-extent-profdiff.py`

## r1, after D460 and D461 (2026-12-13): done, for review

The canonical rulings are D460 (architect, coverage) and D461 (performance-dx-lead, budget; supersedes D448 (1)).
ADR-0055 §7 is reworded to match them. The research note is `docs/research-2026-12-13-ima-extent.md`. Failure
class 63 is written in `docs/failure-classes.md`.

**Mechanism.** Each length is guarded once in release, at its producer (`engine/domain.rs`, one `Site` per kind,
`Stats::saturated`).
- **Entry.** Style lengths are clamped in `BoxStyle::settled` (`Site::Style`). `lengths_inside` checks the 15
  `Len` values and 10 `f32` values, and `bound_lengths` is the cold repair. A percentage with |p| > 1 becomes
  an interned calc, which saturates where `calc::resolve` evaluates it (`Site::Percent`; NaN becomes 0).
  `BoxStyle::default()` skips the check on its constants, and a test pins it inside the domain. That check costs
  about 170 instructions per built style, off the layout path. The bench builds 480k styles, and the cost is
  inside the measured budget.
- **Foreign entries.** Each is one integer-max branch per struct:
  - leaf measures (`domain::measured`, NaN becomes 0, about 10 instructions);
  - Taffy's grid answer and `grid_widths` (`GridAnswer`);
  - Taffy's questions (`ForeignQuestion`);
  - placements Taffy writes through `set_unrounded_layout` (`ForeignPlacement`, all 22 fields, because Taffy's
    grid writes 2E item sizes).
- **Own producers in release.**
  - Flex, typed and block container sizes, before their children run (`Sum`).
  - The intrinsic `outer` and `fixed` sums (`Size`).
  - `ratio::transfer` (`Ratio`).
  - Placement location only (`View::place_own`, `Placement`).
  - The run-exit size, only for row, stack, own grid, inline and leaf. The typed, block, flow-root, flex and
    grid-fallback arms set `sized`, so only their lines are checked in release (R4).
  - The overflow union, one branch per run.
- **Debug assertions.** All 22 own placement fields, every question and answer field at a crossing, and the
  run-exit size of a `sized` arm. They are bypassed while a broken variant is set.

**D461 budget, met.** `layout_bench 5000 cold1 7`, `GUI_LAYOUT_THREADS=1`, 7 interleaved pairs, load about 5 on
10 CPUs (`docs/m10/ima-extent-d461-final.log`).

| Build | Median instructions | Ratio |
|---|---:|---:|
| Same tree, guards as identity (`off15`) | 7,304,683,275 | |
| Guards on (`after15`) | 7,286,098,692 | ×0.9975 (budget ×1.006) |
| Against pre-IMA-KEYS (7,273,139,587) | | ×1.0018 (ceiling ×1.011) |
| Guards-off tree against pre-IMA-KEYS | | ×1.0043 |

The guards-on build is below the guards-off build by inlining noise (±0.3%). The guards add no measurable
instructions.

**Attribution of the guards-off tree's ×1.0043 (D461 asks for this).** The only older binary left
(`LAYOUT-BENCH`, 00:21) is a different tree: 170,007 misses, ×1.0787. A same-tree pair is therefore not possible.
The attribution uses the recorded IMA-EDGE run "saved before IMA-EDGE", 7,296,439,918 (×1.0032 against
pre-IMA-KEYS). On that basis, about ×1.0032 predates IMA-EDGE (IMA-KEYS through LIST-WINDOW-ROWS), and about
×1.0011 comes from IMA-EDGE onward: its D446 and D454 forwarding records, plus this task's non-guard code
(`place_own` and the `sized` flag). These are cross-session numbers.

**Counts.** On one thread and on the pool: 140,005 misses, 60,000 leaf measures, 0 saturated, exit 0. There is
no new allocation. The extent state is two `engine_local` `Cell<u32>` values. The `Key`/`Reads` size asserts
(`cache.rs:87`) are unchanged.

**Broken variants (R6).** `set_unguarded_site(Some(site))` skips one producer per thread, in test builds only.
- `depth::each_extent_guard_is_needed` catches `GridAnswer`, `ForeignQuestion`, `ForeignPlacement`,
  `Placement`, `Size` and `Sum`. Each turns the release referee red on a chain in `extent_cases` (seeds 167
  and 261 were added for `Sum` and for the size that must saturate before children).
- `depth::measure_guard_is_needed` catches `Measure`: a NaN baseline on a flex row aligned on baselines, and
  a huge leaf.
- `boxstyle::style_entry_guards_are_needed` catches `Style` (6e25 padding) and `Percent` (a 300% margin in a
  column 2^25 wide).
- `Ratio` cannot be caught. Skipping it is not seen, because the downstream `Sum` and `Size` producers saturate
  the same value. `depth::ratio_transfer_stays_in_the_extent` pins the bounded result. The guard stays, because
  a ratio multiply can leave E from bounded operands. This is noted for the architect in the research note.
- Each removed release re-check (20 placement fields, the run-exit size of a `sized` arm, crossing re-checks)
  is covered by the producer whose skip turns the referee red.

**Chrome 145 controls** (`crates/gui/tests/chrome_layout/extent_*.{html,chrome}`).
- `extent_flex_sum`, `extent_percent`, `extent_ratio` and `extent_block_sum` match.
- `extent_style` is BETTER (`better.tsv`-style entry in `chrome_layout.rs`). gui has one bound of 2^25. Blink
  clamps a CSS length to 33,554,428 and a `LayoutUnit` to 2^25 − 1/64.
- `extent_fr_grid` is in KNOWN_BUGS as #1163 (GRID-RATIO). Taffy expands 1fr/2fr into the saturated width, and
  Blink declines (`grid_track_sizing_algorithm.cc:1298-1307`).

**#1149, resolved.** The trace is in `docs/m10/ima-extent-1149/`: `ima-extent-1149.sh`, `compare.py`, Chrome
dumps at widths 0 and 400, `gui.log` and `trace.log`.
- The value that reaches 2^25 is the chain's max-content sum. It saturates as Blink's does, and E/3^k widths
  flow down through the fr levels.
- 54 boxes differ in size, all at or above level 115. That level is a 1fr/2fr FrGrid. Asked a fit-content width
  of 286 with no known width, it answers 10,710 × 628, where Chrome gives 286 × 208.
- Taffy maps definite available space without a known size to MaxContent before Expand Flexible Tracks
  (`track_sizing.rs:339-349`). Blink lays the grid out at a definite fit-content inline size
  (`grid_layout_algorithm.cc:332-345, 367`).
- Filed as #1164 on GRID-RATIO. The user-layout NaN entry is filed as #1165 on PROTO-CORE, because the dispatcher
  does not exist yet (#1138).

**Gates** (`docs/m10/ima-extent-gates.sh`; the log is ignored). Each was run plain and with `GUI_COLD_CHECK=1`.
- **Unit tests.** `domain`, `boxstyle`, `calc` and `user_layout_measure` (USER-LAYOUT-MEASURE): 5/5 in
  release and 5/5 in debug.
- **typed_layout.**
  - `depth::` in release: 29/29.
  - The extent tests in debug: 5/5, with the crossing assertions silent.
  - `keys::` and `forwarding::`: 30/30.
  - The edit generator with `TYPED_ALL=1 TYPED_SEEDS=300`, over four shards: 8/8.
- **Oracles.** In release: `taffy_fixtures` 2/2 (6,688 bit-identical), `chrome_layout` 10/10, `flex_columns`
  3/3, `grid_rows` 8/8 and `block` 5/5. `flex_rows` 9/9 and the three `flex_wrap` tests pass in debug, the same
  mode IMA-EDGE ran them in (ima-edge-handoff "Oracles, debug"). The release-only seeds are pre-existing:
  - `flex_wrap` seed 197 and others is open #1146: the same 36 differences, overflow 422.5 vs 454.5.
  - `flex_rows` seeds 388, 479 and 948 (absolute and baseline overflow) are filed as #1166 on IMA-INTRINSIC.
    With `saturate` and the NaN entry instrumented, no guard changed a value during the test.
  - The release `wrapping_flex_replays_limit_reads` and `oracle_regression_wrapping_edit` pass.
- **Static checks.** clippy `-D warnings`: gui all targets and typed_layout with `testing`, clean. rustfmt on
  every changed file, clean. `public_api.py --check` passes; `docs/api/gui.txt` gains the `saturated` counter.
- **`tools/check.sh <claimed paths>`:** PASS.

**Merge paths.**
- `crates/gui/src/layout/engine/{domain,mod,reads,intrinsic,inline,grid,stack,row,typed,ratio,flex,block,calc}.rs`
- `crates/gui/src/layout/boxstyle.rs`, `crates/gui/src/style.rs`
- `crates/gui/examples/layout_bench.rs`
- `crates/gui/tests/typed_layout/depth.rs`, `crates/gui/tests/chrome_layout.rs`
- `crates/gui/tests/chrome_layout/extent_{flex_sum,style,percent,ratio,block_sum,fr_grid}.{html,chrome}`
- `docs/api/gui.txt`, `docs/failure-classes.md`
- `docs/adr/0055-a-node-answers-three-questions-each-bounded-by-construction.md`
- `docs/research-2026-12-13-ima-extent.md`
- `docs/m10/ima-extent-handoff.md`, `docs/m10/ima-extent-d448.sh`, `docs/m10/ima-extent-gates.sh`,
  `docs/m10/ima-extent-1149.sh`, `docs/m10/ima-extent-1149/{compare.py,chrome-0.json,chrome-400.json}`,
  `docs/m10/ima-extent-producers.py`, `docs/m10/ima-extent-profdiff.py`

**contract-tests:** depth::{lengths_stay_in_the_layout_extent, each_extent_guard_is_needed,
measure_guard_is_needed, ratio_transfer_stays_in_the_extent, extent_boundary_is_closed_even_for_cancelling_margins,
ordered_pairs, seeded_blocks, catches_*, domain_pins_are_unique_and_reachable}, boxstyle::tests::{the_default_style_is_inside_the_layout_domain,
style_lengths_enter_the_layout_domain_when_built, style_entry_guards_are_needed},
domain::tests::saturates_counts_and_keeps_the_domain_unchanged, chrome_layout::layout_matches_chrome (extent_*),
typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit (TYPED_ALL=1, 300 seeds, 4 shards), keys::,
forwarding::, taffy_fixtures, flex_rows, flex_columns, flex_wrap::{wrapping_flex_lays_out_as_taffy_after_every_change,
wrapping_flex_replays_limit_reads, oracle_regression_wrapping_edit}, grid_rows, block, USER-LAYOUT-MEASURE,
LAYOUT-BENCH-MEASURE (plain and cold)
