# L2 round 4 brief (fresh engineer)

[guard:L2 r4] You take over ledger task L2 (typed one-pass layout, ADR-0027) at round 4 of cap 5. The previous engineer did rounds 1-3 and stopped under the rotation rule; the same failure class (the work bound under CSS) came back. Read first, in this order:

1. `docs/m10/handoff-L2.md`: the tree state, what each round built, the tests and generators, the traps. Read the code yourself; the handoff is facts, not design.
2. D091 in `docs/decisions.tsv` and `docs/adr/0039-a-parent-runs-in-parallel-only-the-questions-it-asks.md`, plus the "Amended (L2 r4, D091)" note in ADR-0027 Counts. This is the design you implement.
3. D092 in `docs/decisions.tsv`: the perf gate (performance-dx-lead). It is binding.
4. D084-D088 and D090 (item fields are task L2F, not yours).
5. The three open L2 issues from the round-3 review: `python3 .claude/guard/guard.py issues L2`.

Older agents are read-only references (`docs/m10/prior-agents.md`). Do not resume or message them.

## What to build (D091, rules 1-6)

Every rule needs its tests red first, shown in your report.

1. Delete `speculate()` (crates/gui/src/layout/engine/mod.rs). Parents batch only the exact questions they will ask next. Add `View::batch` before the base-size probe loop and the final item-layout loop in `row.rs`, `stack.rs` and `flex.rs`, and before the cell probes at column widths and the final cell layouts in `grid.rs`. `block.rs` and `inline.rs` stay sequential. Per D092, the batch and the loop after it take their inputs from one computation, filled once into reused scratch, with no per-frame allocation, and `View::batch` stays `pub(crate)`. Red-first tests:
   - `a_css_row_of_typed_rows_measures_each_child_as_often_in_parallel`: Codex's repro, a CSS row of 16 and of 32 typed rows of 8 `fixed(w)` leaves, width `Definite(500)`, height `MaxContent`. Parallel must measure as sequential (2); today it is 17 and 33.
   - `a_css_row_asks_each_css_child_only_its_own_questions_in_parallel`: 16 CSS columns of different widths, each with at least 8 nodes.
   - `work_is_the_same_on_every_schedule`: on generator trees, every node's `Passes` and `Stats::misses` are identical across `{parallel, reverse}`.
2. Key a typed node by the limits `frame()` reads. Move the clamp into one function `typed::limits`, used by both `frame()` and `Node::asked`; `asked` writes `Exact(clamped)` / `AtMost(min(v, max))` / `Unbounded` back. Red-first tests:
   - `two_widths_clamped_to_one_max_are_one_question`: max-width 100, asked at `Definite(300)` then `Definite(400)`, gives one measure.
   - A property test that `asked` is idempotent and that `frame(asked(i)) == frame(i)`.
3. The gate counts width groups by kind at a region root: at most 1 Unbounded and at most 3 finite, counted separately (`root_fault`, cache.rs:357-380). Red-first test: `a_region_root_at_four_finite_widths_is_a_fault`.
4. Min-content probes are counted per height limit. A node whose width reads its height may run one probe per distinct height. Each height must be Unbounded or a height the node itself was measured or laid out at, and there are at most `ROOT_WIDTHS` of them. This applies to region roots and the nodes below them; strict nodes keep 0. `Passes` keeps the probe heights; grow `KEPT` as needed. Red-first tests:
   - Claude's ratio-leaf shape passes the gate. The repro is in the round-3 review; shapes: flex row > flex column(max-height 45) > typed row/stack > ratio leaf, and grid(auto 1fr) > [text, column > typed row > wrap].
   - A `Passes` unit test: a probe at a height never asked is a fault.
5. The wrap flag is exact. A row-wrap's `width_reads_height` follows the single-line row rule (`items_read`, plus the stretched-item clause only where flex.rs's multi-line path passes a known cross size to an item's width probe; cite that line). A column-wrap stays true. Red-first tests:
   - `a_wrap_row_of_text_reads_no_height_for_its_width` (1 probe, not 2).
   - A referee comparing the uncached width answer at three heights for each generated wrap whose flag is false, plus a deliberately broken variant (column-wrap forced to false) that the referee catches.
6. Extend the generator with:
   - ratio leaves and aspect ratio on CSS containers;
   - row-wrap and column-wrap;
   - `fr` and `auto 1fr` grids;
   - typed max-width and max-height;
   - text whose width reads its height;
   - CSS parents of 16 or more typed children above `BATCH_NODES`, on all 4 schedules.
   Coverage counters fail when a kind never occurs across the seeds. Run at raised seeds (5000 release, 1500 debug, 3-4 schedules) and report the seeds, steps and result.

Then resolve the three L2 issues: `guard.py resolve N fixed "<test name> — <note>" --as engineer`.

## Perf gate (D092)

Before you edit, snapshot the release `layout_bench` and stress binaries built from the current tree (which still has `speculate()`) into `target/l2-before/`, and save a `bench.sh` run over all 85 pages as the `--prev` reference.

Run rules:
- Alternate before and after runs, same release build, same machine.
- A run is valid only if the 1-minute load is below 10 at the start and end of each set and no cargo build or test runs beside it. Record the 1/5/15-minute loads; rerun when a run is invalid.

G1, `layout_bench` cold, 5000-row table, 7 alternating runs, median:
- (a) misses equal 170,007 exactly, on both schedules;
- (b) 1-thread instructions at most before × 1.03;
- (c) pool wall time at most the before pool median × 1.10;
- (d) pool CPU at most before × 1.10;
- (e) pool wall time at most 15 ms, which blocks only when the load is at most 2.

G2, every stress scene, 3 alternating runs, median of the frame CPU p50:
- (a) pool at most 1-thread × 1.10 + 0.5 ms;
- (b) 1-thread at most before × 1.10 + 0.5 ms;
- (c) without a 1.25× wall-time gain, pool user CPU at most 1-thread × 1.25;
- (d) no CI stress budget goes from PASS to FAIL, and steady allocations are unchanged.

G3: `bench.sh --prev` shows 0 SLOWER with allocations and bytes +0, and the D080 caps hold.

G4: `Passes` and misses are identical across the 4 schedules (a test).

## Paths and rules

Your claim covers:
- `crates/gui/src/layout/engine/` (all of it);
- `crates/gui/src/layout/{lay.rs, patch.rs}`;
- `crates/gui/tests/{typed_layout, typed_elements, chrome_layout, block, flex_*, grid_rows}.rs` and `common/`;
- `chrome_one_pass/`;
- `AGENTS.md`.

Anything else, ask the engineering manager first.

Follow AGENTS.md:
- Edit/Write only: no sed/python rewrites, no stash/restore/reset.
- Narrow tests while fixing; once at the end, the full workspace plain and `GUI_COLD_CHECK=1`, plus fmt and clippy.
- Never pkill other processes, and use unique log names under `docs/m10/runs/L2/`.

Do not commit. Report per rule:
- the change;
- the test names, and red without the fix (yes/no, how shown);
- the files touched;
- G1-G4 with numbers and loads;
- the generator seeds and result;
- the issue dispositions.
