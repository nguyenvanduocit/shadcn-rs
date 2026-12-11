# L2-COUNTS-C handoff (issues 97, 98, 100; D095, D105, ADR-0027, ADR-0039; follows L2-COUNTS-B)

Count class of the bridge region plus one API seal. The scaling test `the_bridge_region_scales_by_a_constant_factor`
(crates/gui/tests/typed_layout.rs) stays the gate and must not get worse on any shape; boxes equal a cold rebuild
(layout generator, seeded, plain and GUI_COLD_CHECK=1). Read docs/m10/l2-counts-a-handoff.md and
l2-counts-b-handoff.md for how the previous two tasks proved their gates.

## 97 (minor): four finite widths where D095 allows three
A typed root under grid(auto 1fr) > row-wrap is measured at 4 finite widths with no ratio, past D095's 3; seed 86
also gets 3 min-content probes. grid.rs:1190-1245/1680-1715, flex.rs:1139-1165/2302-2350. Shape covered by the scaling
test 'grid(auto 1fr) > row-wrap > typed rows' (misses/node 3.48 -> 3.50 from 10 to 1000: a per-node constant). Find
which question is the fourth and whether a cached answer can serve it (as L2-COUNTS-A did for known heights);
red test on the per-node width count first.

## 98 (minor): preliminary layout run twice with aspect-ratio
A typed root under a CSS column-wrap with aspect-ratio is laid out twice in one pass: sizing.rs:216-222 `with_ratio`
runs the preliminary twice; flex.rs:322-331. Shape 'column-wrap with aspect-ratio > typed rows' (misses/node 2.43 ->
2.50). Red test counting runs per node in one pass first.

## 100 (minor, PLAUSIBLE): plan_jobs is public
`NodeStyle::plan_jobs` and `PlanChunk` (engine/mod.rs) are public, so a NodeStyle outside the crate could override
`plan_jobs` and skip or reorder chunks, leaving items unplanned. Seal the method (a crate-private token argument) or
move planning off the trait. Public API change: check docs/api/gui.txt snapshot and ask the architect (api-dx owner)
through the orchestrator if the shape is not obvious.

Rules: engine lane, cap 3; red tests first; extend the layout generator where a hole is found (with a broken
variant); one writer (D340); Edit/Write only; no git writes, no /tmp; filtered tests only; prefix cargo with
SHADCN_RS_AGENT=L2-COUNTS-C; timing only below load 10; `tools/check.sh <paths>`; report merge paths and a
`contract-tests:` line.

## Results
(engineer appends here)

### r1 (engineer, 2026-12-12)

**98 (fixed): a ratio's first run lays out nothing it drops.**
- Cause: `sizing::with_ratio` runs a flex container whose ratio sizes its height at the ratio's height first.
  When the content needs more, it runs again at the content's height. In a final layout, that first run was a
  whole `PerformLayout`. Its `final_layout_pass` laid the children out at lines that do not stand. At the
  taller height the lines break elsewhere, and a stretched item gets another cross size, so the second run
  laid them out again: `layouts 2`.
- The scaling shape 'column-wrap with aspect-ratio > typed rows' never showed it. Its wrap is the tree root,
  so the wrap has no known width and no ratio applies. Its 2.43 -> 2.50 misses per node is the fixed root
  cost spread thinner.
- Repro: a wrap with `width: 40/60px; aspect-ratio: 2` holding typed rows that hug boxes of 30x20, 10x20 and
  20x60.
- Fix:
  - A flex run knows its content before it lays a child out: a column right after `collect_flex_lines`, a
    row after its cross sizes.
  - The first run (`Report::Until(ratio)`, flex.rs) stops there when `Ratio::stands` says the ratio's height
    does not stand. `with_ratio` reads only its content, and the run at the content's height lays the
    children out once.
  - `Ratio::stands` is the one judgement `with_ratio` keeps a run by and the flex run stops by (class 26).
    The last run reports nothing, since its content was never read.
- (r1 said a block with a ratio was not covered. r2 dropped that claim: see N3 below.)
- Red first:
  - `a_wrap_whose_content_outgrows_its_ratio_lays_each_child_out_once` failed on HEAD with 16 faults: `[1]: 2
    measures, 2 layouts` for column 40, and every row for column 60, on all four schedules.
  - It now covers each shape alone (boxes are literals taken on HEAD before the fix) and under a flex
    column, a flex row and a typed column. There the boxes are those of the old whole run
    (`set_whole_ratio_runs`), which lays out more but nowhere else.
  - It also checks the pass bound and `same_work` on four schedules.
- Generator:
  - A new seed range, `RATIO_SEEDS` (2,000,000; `generator_seeds` adds n/4 of them).
  - `ratio_wraps` turns CSS containers into row- or column-wraps with a style width of 40, 60 or 120 and a
    ratio of 2 or 4, so a 20 px line outgrows the ratio's height. A ratio seed's tree is put under CSS
    first.
  - Kind 16 counts these wraps; there are 194 over 300 seeds.
  - The check now gates one layout a node everywhere, the bridge region included (`laid_out_twice`). That
    rule is ADR-0027's, not one of D095's per-node constants, which D105 left as reports.
  - Before the fix, a cold scan of 24,000 seeds found 7 nodes laid out twice, none of them among the seeds
    a 300-seed run covers. Now it finds none.
- Broken variant: `engine::set_whole_ratio_runs(true)` is testing only, a `[Fresh]` engine local per
  thread, and restores HEAD's whole first run. `the_referees_catch_a_ratio_run_that_lays_out_what_it_drops`
  shows that both the shape test (`2 layouts`) and the generator (a ratio seed in the first 75, "laid out
  twice") catch it.

**97 (closed, not reproducible on its stated shape; the deeper class filed as 1027).**
- 'grid(auto 1fr) > row-wrap > typed rows' gives each typed root `W(U)`, one `B(=w x U)` and `M(min x U)`:
  one finite width.
- Its 3.48 -> 3.50 misses per node is dilution of the fixed top cost, not a per-node extra. At both sizes
  each row and its text cost 7 misses: 80 / 23 nodes at n=10, 7,010 / 2,003 at n=1,000.
- Nothing faults there:
  - 20,000 random instances (side text lengths; 1-4 roots that are rows with fit, fill or hug, columns or
    stacks of seeded texts; widths 10..400, max- and min-content; heights max-content or definite);
  - the scaling shape under a flex column or row, a typed column or row, and a block, at widths 10..400 and
    three heights.
- Regression test: `a_typed_root_under_an_auto_fr_grid_and_a_row_wrap_keeps_to_three_finite_widths` runs 400
  seeded cases in debug and 2,000 in release, plus the scaling shape at 3, 10 and 60 wide on four
  schedules. It holds the bound and cannot be shown red on HEAD, for the reason above.
- The class still lives deeper, and the 300-seed generator reports 0 of it. A cold scan of 24,000 seeds (the
  ignored test `bridge_region_seed_scan`; list in [l2-counts-c-seedscan.txt](l2-counts-c-seedscan.txt))
  finds 20 bridge faults:
  - 11 roots at 4 finite widths with no ratio above;
  - 1 at 5;
  - 4 at 5 under a CSS ratio;
  - 4 nodes whose width reads their height, at 4 or 5 finite heights.
- Seed 9700 shows the mechanism. A grid with one auto track is asked only at widths U and 54, but its typed
  child is asked `W(<=90 x U)`, `B(=66 x U)`, `B(=10 x U)` and `B(=54 x U)`. Taffy 0.15.1's grid track
  sizing asks at a min-content estimate, at the max-content width and at the final width.
- Other seeds have flex-only chains (8900, 18295). Each is a distinct question for a node whose height reads
  its width, so no kept answer serves it.
- Serving it needs a new cache rule, for example "a height at any known width at or above the max-content
  width is the max-content one", with its own flag, referee and broken variant. Under D095's revisit
  clause that goes to the architect, so main filed it as issue 1027 (owner L2F, architectural) rather than
  build it here.

**100 (fixed): the scheduling hooks are sealed, both of them (main, 2026-12-12).**
- `NodeStyle::run_jobs` and `NodeStyle::plan_jobs` take a last argument, `Token`. Its type is public inside a
  private module of `layout::engine` (`mod seal`), as std seals `Error::type_id`. It is re-exported
  `pub(crate)`, with a crate-made `TOKEN`.
- No code outside `gui` can name the type, so no outside code can write either method's signature (no
  override) or make a token (no call). `BoxStyle` keeps its pool overrides.
- `NodeStyle` is public only under `testing`, so docs/api/gui.txt does not change; check.sh's public API
  step passes.
- Proof, three doctests on the trait:
  - an outside style that overrides `run_jobs` is `compile_fail,E0050` (a method with 3 parameters where
    the trait's has 4);
  - one that overrides `plan_jobs` is `compile_fail,E0050` too;
  - the same style without either override compiles.
- The pinned rustdoc checks the code: changed to E0277, the `plan_jobs` doctest fails with "expected error
  codes were not found". On HEAD those overrides compile, because they are BoxStyle's own HEAD signatures.
- crates/gui/src/layout/boxstyle.rs was added to the claim (main, 2026-12-12).

**Failure classes.**

| Class | Test |
|---|---|
| 26, a second path to one judgement | `Ratio::stands` is the only judgement `with_ratio` keeps a run by and the flex run stops by; the shape test's literal HEAD boxes |
| 11, a referee sharing the path | boxes against HEAD literals and against the whole-run variant (`set_whole_ratio_runs`), never against the stop; proof `the_referees_catch_a_ratio_run_that_lays_out_what_it_drops` |
| 4, schedule invariance | `same_work` on four schedules in `ratio_wrap_faults`; generator `work_is_the_same_on_every_schedule` over the ratio seeds |
| 9, introduced later | the generator's live edits on ratio seeds, each step against a cold rebuild |
| 28, a ratchet looser than its step | one layout a node gated in the bridge region by the generator (`laid_out_twice`); before, only reported |
| 12, check touching live work | the switch is a testing-only `[Fresh]` engine local, so cold frames see the stop on |
| Threat model, hostile style | the seal is a compile error (E0050 doctests), not a runtime check |

Skipped classes:
- 1-3: the stop is an early return before any child layout, and it runs no user code.
- 5: `stands` compares f32 bits as `with_ratio` did; NaN content was settled the same way before.
- 6-8, 10: no setters or identity are involved.
- 13: no new storage.
- 14-46: reactive, dispatch, present and time areas, not touched.

**Gates.**
- `the_bridge_region_scales_by_a_constant_factor`: all 40 lines are identical before and after (logs
  `l2-counts-c-bridge-{before,after}.log`, git-ignored). No shape got worse.
- Boxes equal a cold rebuild: the generator `typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit`
  runs 300 seeds plus 150 block seeds plus 75 ratio seeds, 24 steps, four schedules, plain and cold.
- Measures: the stop only removes runs. `layout_bench` has no ratio container, so its misses are unchanged
  by construction. The token is a zero-sized argument, and no bench was taken.

**Tests**, all plain and with `GUI_COLD_CHECK=1`:
- typed_layout: 81 pass, 1 ignored (the scan).
- gui lib: `layout::engine` 40/40, and `ratio` 35/35.
- `--doc NodeStyle`: 3/3.
- Test files: taffy_fixtures 1, flex_rows 8, flex_columns 3, flex_wrap 3, chrome_layout 6,
  layout_measure_count 3, block 3, grid_rows 8, typed_elements 14, lay_dirty 6, overflow_measure 4,
  relocate 7.

**Check.** `tools/check.sh` on the paths below: PASS.

**Merge paths:**
- crates/gui/src/layout/engine/flex.rs
- crates/gui/src/layout/engine/sizing.rs
- crates/gui/src/layout/engine/mod.rs
- crates/gui/src/layout/engine/stack.rs
- crates/gui/src/layout/boxstyle.rs
- crates/gui/tests/typed_layout.rs
- docs/adr/0027-a-typed-container-lays-out-in-one-pass.md
- docs/m10/l2-counts-c-handoff.md
- docs/m10/l2-counts-c-seedscan.txt (new)

contract-tests: typed_layout::{a_wrap_whose_content_outgrows_its_ratio_lays_each_child_out_once,
the_referees_catch_a_ratio_run_that_lays_out_what_it_drops,
a_typed_root_under_an_auto_fr_grid_and_a_row_wrap_keeps_to_three_finite_widths,
the_bridge_region_scales_by_a_constant_factor, typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit
(+ ratio seeds, one-layout gate), work_is_the_same_on_every_schedule} (typed_layout 81/81 plain and cold);
gui doc NodeStyle::run_jobs (compile_fail E0050 + compiling twin), NodeStyle::plan_jobs (compile_fail E0050)
3/3 plain and cold; gui lib layout::engine 40/40 and ratio 35/35 plain and cold; taffy_fixtures, flex_rows,
flex_columns, flex_wrap, chrome_layout, layout_measure_count, block, grid_rows, typed_elements, lay_dirty,
overflow_measure, relocate plain and cold (issues 97 closed, 98 fixed, 100 fixed with run_jobs; 1027 filed)

## Round 2 (review r1: docs/m10/review-l2-counts-c-r1-findings.md)

**F1 (IMPORTANT): a baseline row laid its `50%` child out twice.**
- Cause: a row with `align-items: baseline` runs `calculate_children_base_lines`, a PerformLayout of each
  baseline item on a line of two or more. The r1 stop came after that pass, so the run at the ratio's height
  laid the `50%` child out at that height and again at the content's (Codex: layouts `[2, 1]`).
- Fix (the sound subset main chose): the row's content (`row_content`, the one formula both places use) is
  known before the baseline pass unless baselines move lines (`baselines_move_lines`: a wrap with a line of
  two or more baseline items). There the run now stops before the pass. A wrap with two baseline items on a
  line still needs their baselines for its line heights. Only a layout answers a baseline today.
- Red first: `a_baseline_row_whose_content_outgrows_its_ratio_lays_each_child_out_once` covers one line, and
  a wrap with a line for each item. Each runs with the `50%` child first and last, alone and under a flex
  column, a flex row and a typed column. It checks that boxes equal the whole run's (`set_whole_ratio_runs`)
  on all four schedules, plus `check_passes` and `same_work`. With the stop put back after the pass it failed
  with 32 faults (`2 layouts`), all in the one-line cases.
- Issue **1031** (L2F, architectural, for the architect) holds what is left: a baseline question in the
  measure protocol, where size and first baseline are answered and cached like a measure. It carries two
  repros. One is Codex's wrap (two baseline items on a line, with a ratio). The other has no ratio: a flex
  column over a CSS baseline row of [typed 20 x 50%, typed 20 x 60] gives layouts 2. The ignored test
  `a_baseline_pass_lays_a_percentage_child_out_once` holds both and is red today. The protocol is unchanged
  here.
- Generator, option (a), with the limits stated next to `RATIO_SEEDS`:
  - `ratio_wraps` makes some ratio `FlexRow`s align on baselines. Each such row gets at least one `50%` child
    and a box 40 or 80 tall, which outgrows most of the ratio's heights.
  - Percentage children go only into a one-line baseline row, never a wrap with two baseline items on a line
    (1031).
  - That row sits under a block, because a parent that stretches or fills it past the height it measured
    lays the `50%` child out again in that layout's baseline pass (1031's no-ratio repro). The first try
    without the block failed at seed 2000001 for exactly that.
  - A tree holding such a row is judged as built, on the four schedules, by the cold referee and the
    one-layout gate, and gets no edits (`generator_steps`). Edits under a baseline row leave an item at a
    stale baseline, live against cold. That is issue **1033** (L2F, systemic), main's call: seeds 2000032
    (step 11) and 2000062 (step 22), 2 of 150 ratio seeds. It fails the same with `set_whole_ratio_runs`,
    passes with baseline off, and passes on a fresh build of the pre-edit tree plus the same edit. The
    ignored repro `edits_under_a_baseline_row_match_a_cold_rebuild` is red. It becomes its own engine task
    next.
  - `KINDS` is 17. Kind 17 is a baseline ratio row with a `50%` child, and it occurs over the seeds.
- Referee proof: `the_referees_catch_a_ratio_run_that_lays_out_what_it_drops` now also shows the broken
  variant (`set_whole_ratio_runs`) is caught on the baseline row shape (`2 layouts`) and by the generator on
  a seed whose only ratio is a baseline row (kind 17, no ratio wrap). The first such seed, 2000009, is caught.

**N1.**
- typed_layout.rs now cites `docs/m10/l2-counts-c-seedscan.txt` with issue 1027.
- Issue 1027's scenario (its acceptance criteria, refined with `guard.py ac` in r1) names the `.txt`.
- Its one-line title still says `.log`, because the guard has no command to edit an issue's text and the
  kanban files are not hand-edited. The scenario is what is checked.

**N2.**
- `LAYOUTS_COUNTED = cfg!(debug_assertions)`. In a release build the generator prints that the one-layout
  gate is skipped.
- The referee proof returns with a message, and the issue 1031 repro panics and says to use a debug build.
- `Passes::layouts` is counted only under `debug_assertions`.

**N3.**
- The claim "blocks still lay their children out to find their content" is dropped from the ADR and from
  this handoff.
- A probe found no double layout: a block, and a flex column, with `aspect-ratio: 2`, width 60 and the
  [50%, 60] children, alone and under a flex column or row, lays each child out once.
- The probe also found that the block as the layout root is 30 tall, but 75 under a flex parent (CSS Sizing
  4's automatic minimum gives 75). Filed as **1034** (L2F, minor).

**Also in r2.** On a mismatch, the generator's scrollable-overflow message now names the first node that
differs, every node that differs, and whether the boxes differ too. That is how 1033 was told apart from the
stop.

**Gates (r2).**
- The bridge scaling test's 40 lines are identical to `l2-counts-c-bridge-before.log`.
- The generator runs 300 seeds, 150 block seeds and 75 ratio seeds for 24 steps (no edits on baseline-row
  seeds), on four schedules, plain and cold.

**Tests (r2)**, all plain and with `GUI_COLD_CHECK=1`:
- typed_layout: 82 pass, 3 ignored (the scan and the 1031 and 1033 repros, both red with `--ignored`).
- gui lib: `layout::engine` 40/40 and `ratio` 35/35.
- `--doc NodeStyle`: 3/3.
- taffy_fixtures 1, flex_rows 8, flex_columns 3, flex_wrap 3, chrome_layout 6, layout_measure_count 3,
  block 3, grid_rows 8, typed_elements 14, lay_dirty 6, overflow_measure 4, relocate 7.

**Check.** `tools/check.sh` on the merge paths: PASS.

**Merge paths (r2):** the same as r1.

contract-tests (r2): typed_layout::{a_baseline_row_whose_content_outgrows_its_ratio_lays_each_child_out_once,
a_wrap_whose_content_outgrows_its_ratio_lays_each_child_out_once,
the_referees_catch_a_ratio_run_that_lays_out_what_it_drops (+ baseline row shape and seeds),
a_typed_root_under_an_auto_fr_grid_and_a_row_wrap_keeps_to_three_finite_widths,
the_bridge_region_scales_by_a_constant_factor, typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit
(+ ratio and baseline-row seeds, one-layout gate), work_is_the_same_on_every_schedule} (typed_layout 82/82,
3 ignored, plain and cold); gui doc NodeStyle::run_jobs (compile_fail E0050 + compiling twin),
NodeStyle::plan_jobs (compile_fail E0050) 3/3 plain and cold; gui lib layout::engine 40/40 and ratio 35/35
plain and cold; taffy_fixtures, flex_rows, flex_columns, flex_wrap, chrome_layout, layout_measure_count, block,
grid_rows, typed_elements, lay_dirty, overflow_measure, relocate plain and cold (issues 97 closed, 98 fixed incl.
the baseline pass, 100 fixed; 1027, 1031, 1033, 1034 filed)
