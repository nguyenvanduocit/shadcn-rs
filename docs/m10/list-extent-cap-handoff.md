# LIST-EXTENT-CAP handoff (#1076)

This is an engine-lane task, list window, cap 3. The canonical decisions are D450 (performance-dx-lead) and D451
(the architect's co-sign with conditions), both in `docs/decisions.tsv`. The contract text is ADR-0014, section
"Bounded heights".

## Goal

A virtual list's live heap stays bounded however many distinct rows a session visits. Today the `ExtentTree`
(`crates/gui/src/list/extent_tree.rs`) keeps one measured run for every row ever laid out. That is about 15 B per
visited row of mixed height, so a 10M-row list visited end to end holds about 100 MB.

## Rule (D450 + D451)

**Cap.** A list keeps at most 8,192 measured runs. When it goes over, it evicts back to 6,144 runs in one batch,
which happens about once per 2,048 new runs and never per frame.

**Protected rows.** These are never evicted:
- the window and its prefetch margin;
- the anchor;
- pinned rows;
- the target of a pending scroll request (`scroll_to(index)`);
- the `Stick::Row` row.

**Order.** The origin is the anchor row, or the request target while a request is pending. At each step the engine
compares the outermost unprotected run at each end and drops the one farther from the origin. Ties go to the lower
index. Pinned rows are skipped and are never used as origins. While follow-end is active, every row between the
viewport and the end is in the window, so `at_end` and the arm state cannot change.

**When.** Eviction runs inside the measure step, before the next window and placement are computed, so the existing
rebase compensates in that same step. It never runs on the last permitted pass (D432). In that case it waits for the
next frame.

**Exactness.**
- Visible rows move 0 px.
- Offsets above the anchor, the total extent and the scrollbar thumb may move only through the estimate, the same
  way a new measure moves them today.
- Eviction is deterministic.

## Referee (D451, class 11)

The cold rebuild receives the post-eviction tree. Heights are state, just as the scroll position is. That alone would
repeat the live choice, so the list-window generator's model computes the expected eviction set independently and
checks the live tree's measured rows against it.

Add a cap-64 variant of the generator, run plain and cold. It must catch these broken variants:
- dropping a window row;
- skipping the anchor compensation;
- dropping a request target;
- evicting on the last pass.

## Budget (D450)

Measured in release, in `crates/gui/tests/list_heap.rs`, with the tree no longer exempt from the heap check:
- the tree is at most 512 KiB and at most 8,192 runs at every round;
- the peak live heap over rounds 384–512 is at most the peak over rounds 256–384.

Hot path: one comparison per measure commit, and nothing in a steady frame. `score.py --measure` shows no REGRESS,
and the steady-list counters stay at 0.

## D451 clarification, orchestrator: an oversized protected set

Protected runs take precedence. If they alone exceed 8,192, evict every eligible run and keep every protected run. The bound is `max(8,192, protected runs)`. Reconsider the normal batch trigger on the next measure commit after protection shrinks. The cap-64 referee must exercise more than 64 protected runs and check the exact retained set.

## Round 1 stop — fixed prefetch crosses an unbounded number of rows

Architect issue #1154 records the prefetch stop condition. The probe used the ordinary planner with a 300 × 400 px viewport, anchor at row zero, zero reach and no pins or alignment. On a fresh list of N+2 rows, it installed measured heights via `lend_heights` and `reorder_with` using an identity mapping. The first row was 401 px tall, the next N were zero-height and the last was 500 px. The only visible row was the first.

| Collapsed rows (N) | Keys with prefetch 0 px | Keys with the default 400 px prefetch |
|---:|---:|---:|
| 64 | 1 | 66 |
| 8,192 | 1 | 8,194 |
| 65,536 | 1 | 65,538 |

The temporary probe `fixed_prefetch_crosses_a_measured_zero_height_run` called `ListState::plan(&|| rows, &|i| i).keys.len()` before and after `set_prefetch(0.0)`. It reproduced all three pairs plain and with `GUI_COLD_CHECK=1`. These are measured plan lengths. The ordinary window includes every index between its start and end. The default pixel margin reaches the last row for any N, and the row source creates a slot for each key. The fixture's height tree has only three measured runs. The growth here is in protected window rows and keys. See `crates/gui/src/list/virtual_list.rs` in `compute_at` and `ListState::plan`, and `crates/gui/src/list/virtual_list/windowed.rs` in the row-slot construction.

Work stopped before the eviction implementation. Issue #1076, its independent cap-64 referee, heap budget and gates remain pending.

Merge paths (documentation only): `docs/research-2026-12-13-list-extent-cap.md`, `docs/m10/list-extent-cap-handoff.md`

contract-tests: none, stopped at the planner reproduction before changing the engine contract

## r1 — the cap with eviction, #1161, #1162 (D450, D451, D459)

Round 1 covers issues #1076, #1161 and #1162. The canonical decisions are D450 and D451 (bound = max(8,192, protected runs)) and D459, which amends D457(1). The contract is ADR-0014 "Bounded heights", updated in this round.

### The cap (#1076)

- **Where.** `ExtentTree::evict(keep, origin, protected)` lives in `crates/gui/src/list/extent_tree.rs` and runs from `evict_heights` in `crates/gui/src/list/virtual_list.rs`.
  - After a measure write leaves more than `MAX_RUNS = 8_192` runs, the tree forgets measured stretches until it holds `KEEP_RUNS = 6_144`.
  - A stretch is forgotten by being made unmeasured and merged with its neighbours.
  - At each step it compares the outermost unprotected measured stretch at each end and forgets the one farther from the origin. Ties go to the lower index.
  - A batch costs O(log n) entries per stretch forgotten. A 10M-row tree with 20k measured rows forgets about 1,024 stretches in 676,569 entry visits.
- **Protected (C1).**
  - the whole built span `[w.first, w.last)`, gaps included (so the margin is covered);
  - every pin;
  - the origin row (`Position::anchor().row`, which is the request's target while `Position::Asked` holds);
  - the Stick::Row row.

  Protected runs are never forgotten, so the bound is max(8,192, protected runs).
- **When (C2).**
  - Eviction runs only inside the `laid_out` measure write and only when `LayoutFeedback::can_relayout()` holds.
  - On the last permitted pass it is deferred: `State.evict_due` stays set, and the next pass that can relayout evicts.
  - A frame therefore never shows an evicted estimate it can no longer correct.
- **Compensation.**
  - Window rows are placed relative to the LIST-COORDS pivot, so forgetting a far stretch moves no row on screen.
  - A pivot shift goes through the existing `placed` / `Move::Rebase` retry.
- **Loans.** An eviction during a live `lend_heights` loan ends the loan (`lent = None`), so a later `reorder_with` on it is refused rather than applied to a tree that changed under it. `record_height_structure` reports the eviction as a structural height change.
- **Bytes.**
  - The tree alone was 550,552 B at 8,188 runs, over the 512 KiB budget, because `Vec` doubling grew full leaves from 32 to 64 slots.
  - `sum_tree::Node::insert` now splits a full leaf before it inserts, so a leaf never reallocates past MAX.
  - The tree is now 324,912 B at the same run count, about 40 B per run (was about 67).

### Referee and generator (C5)

- **Model.** `extent_tree::model` is a vector of `Option<height>`. `model::evict` finds the outer stretches of equal entries outside the kept set and forgets the farther one, without touching the tree.
  - `eviction_forgets_what_the_vector_model_forgets` covers 400 seeds with random protected ranges, origins and keep targets.
- **Generator.** `windowed/tests/extent_cap.rs` uses 3,000 rows and a cap of (64, 48) through the test override `RUN_CAP`.
  - At every measure write, the `EVICT_HOOK` reports the origin, whether a request was pending, whether the pass was the last one, and the measured rows kept.
  - The model rebuilds the expected kept set on its own. It measures mounted rows, takes its own request target or the reported anchor (which must be mounted), and applies the vector eviction with kept = mounted ∪ origin. It then requires the same measured rows and the same `evicted` flag. A last-pass overflow must stay deferred.
  - Each seed runs 24 steps of wheel, pin and unpin, feedback bursts, settles and jumps.
    - A wheel step moves its reference row by exactly −d.
    - A jump lands its row at y = 0 (Start) or at vp − h (End).
    - Every frame equals a cold rebuild.
  - Coverage over 6 seeds: 111 evictions, 62 overflows (kept runs > 64, so the max(cap, protected) bound is exercised), 11 deferrals, 84 asked origins.
- **Tie probe.** A pending request's target is always built at any measure write, so dropping the target from the protected set alone never shows. The origin choice does show.
  - Each seed starts with an exact tie probe: rows a = m − 400 and b = m + 400 are pinned once to measure them, then the cap is set to runs + 1 and the list jumps to m.
  - The probe requires that a is forgotten and b is kept. With the target dropped, the origin falls back to the window's top, and the order flips.
- **Broken variants caught** (`class11_cap64_broken_*`):
  - EvictWindowRow is caught at "tie: clear": a window row was forgotten.
  - EvictNoCompensation is caught by "row lands at its edge".
  - EvictDropTarget is caught by the tie probe: row 776 vs 1576.
  - EvictLastPass is caught as an eviction with `last = true`.
- **Red before green.** With eviction disabled, the generator failed at once: rows 0..7 were kept while the model forgot them.

### Heap (list_heap.rs, release)

`class13_the_extent_tree_is_capped_on_rows_never_visited`: each round is JumpAfresh + 50 × Wheel(100) with two heights, run for 512 rounds.

| | runs max | tree bytes max | live peak 256–384 | live peak 384–512 |
|---|---:|---:|---:|---:|
| before (no eviction) | 21,515 | 1,452,576 | 12,509,245 | 12,875,313 (FAIL, rising) |
| eviction, old leaf growth | 8,188 | 550,552 (FAIL > 512 KiB) | 11,972,837 | 11,972,137 |
| r1 | 8,188 | 324,912 | 11,747,197 | 11,746,673 |

- Runs at rounds 128, 256 and 512 were 5,388, 6,676 and 7,202.
- The other list_heap cases still pass, and their leak referees still catch the planted leaks (32 B a round, 32 B a row, 2 bits a new row).

### #1161

`d458_visible_walk_stays_in_budget` now asserts that ExtentTree entries visited ≤ 16,384, in addition to WALK. Release results:

| Scale | Runs | Entries, max / median | Instructions, max / median |
|---|---:|---:|---:|
| 2× | 1 | 1,054 / 799 | 102,383 / 79,885 |
| 1× | 1 | 1,054 / 831 | 102,383 / 82,817 |

### #1162 (D459)

- **Rule.** `Visible::at` now returns `edge`, the first row the planner sees starting at or below the viewport's bottom. Such a row shows 0 px.
  - The visible budget V is spent only on `[first, edge)`.
  - The trailing side starts at `edge`. With a margin it covers `[edge, min(max(w.last, c), edge + cap))`, so the edge rows are the first of the 256. With margin 0 it covers exactly `[edge, min(c, edge + cap))`.
  - The fast path tests `edge − first ≤ V` and `w.last − edge ≤ cap`. The slow path, the fast path and the referee (`row_budget::check`) use the same edge.
- **Tests.** `row_budget_crossing_with_a_zero_row_at_the_bottom_edge` is flipped: row 25 is built over V, and with prefetch 0 the built rows are exactly 0..26.
  - The new `class64_broken_edge_row_spending_v_is_caught` (Broken::EdgeSpendsV) is caught.
  - The ADR-0014 lines "Visible rows" and "Prefetch and reach" are rewritten.

### Gates (my tests only; load about 5–6 on 10 CPUs)

- **Library tests**, plain and `GUI_COLD_CHECK=1`: row_budget::*, extent_cap::*, extent_tree::*, sum_tree::*, class9_11_13_seeded_list_window_outputs_and_duplicate_focus, list_anchor_* (default seeds), the_focused_row_stays_the_same_row_while_scrolled_away, scroll_into_view_moves_only_as_far_as_shows_the_row. All pass except two failures that belong to other tasks:
  - `list_anchor_referee_catches_over_deferring_widening` (plain): pre-existing #1159.
  - `list_anchor_enough_room_after_a_very_tall_row_preserves_the_trigger_centre` (plain and cold): a 2^25 px row with IMA-EXTENT's uncommitted layout edits. It still fails with D459 reverted, with the leaf split reverted, and with no eviction run. Filed as #1168 (IMA-EXTENT).
- **Other tests and the gate:**
  - `list_heap::class13_list_heap` passes (release).
  - steady_list_hook_counts, `steady_instr_measure` and shadcn's `a_hundred_thousand_messages_build_only_the_rows_in_view` pass.
  - `score.py --measure` through the in-memory sink (measures.tsv not written): 0 REGRESS over steady_instr_measure (9), steady_message_scroller_worklist (2), slice_measure (33), frame_slot_measure (39), scroll_space_measure (12) and scroll_space_resolve (1). EXIT 0.
  - `tools/check.sh` on the claimed paths: PASS.
- **Filed:** #1167 (PERF-DX). `tests/extent_alloc.rs` fails at `measured_list` because `list.runs()` is 0 after `reorder_with`: the published heights stay frozen on the old tree until a layout, as the c22f0463 held publication does. This is unrelated to the cap.

### Failure classes

No new class is needed. The cap is class 11 (a list window drops a row it must keep) and class 13 (heap grows with rows never visited), and the edge rule is class 64.

Merge paths: `crates/gui/src/list/extent_tree.rs`, `crates/gui/src/list/virtual_list.rs`, `crates/gui/src/list/virtual_list/windowed/tests.rs`, `crates/gui/src/list/virtual_list/windowed/tests/extent_cap.rs`, `crates/gui/src/list/virtual_list/windowed/tests/row_budget.rs`, `crates/gui/src/sum_tree.rs`, `crates/gui/tests/list_heap.rs`, `docs/adr/0014-layout-runs-on-a-retained-tree-in-parallel-islands.md`, `docs/research-2026-12-13-list-extent-cap.md`, `docs/m10/list-extent-cap-handoff.md`

contract-tests: extent_cap::{class11_cap64_evictions_match_the_model, class11_cap64_broken_window_row_is_caught, class11_cap64_broken_compensation_is_caught, class11_cap64_broken_request_target_is_caught, class11_cap64_broken_last_pass_is_caught}, extent_tree::{eviction_forgets_what_the_vector_model_forgets, an_eviction_batch_visits_log_entries_per_stretch, edits_agree_with_a_vector_of_heights}, row_budget::{row_budget_crossing_with_a_zero_row_at_the_bottom_edge, class64_broken_edge_row_spending_v_is_caught, d458_visible_walk_stays_in_budget, class64_seeded_zero_runs_choose_rows_from_geometry, class64_broken_*}, class9_11_13_seeded_list_window_outputs_and_duplicate_focus, list_anchor_* (default seeds), list_heap::class13_list_heap (release), steady_list_hook_counts, a_hundred_thousand_messages_build_only_the_rows_in_view, score --measure (plain and cold)
