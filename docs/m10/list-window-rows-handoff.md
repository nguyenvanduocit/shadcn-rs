# LIST-WINDOW-ROWS handoff (#1154)

This is an engine-lane task for the list window, with a cap of 3. D452 (architect) in `docs/decisions.tsv` is the
canonical decision; the contract text is in ADR-0014, section "Bounded heights" (amended). LIST-EXTENT-CAP (#1076) is
parked until this task merges.

## Problem (#1154)

Prefetch and compositor reach are pixel margins, so zero-height rows let the window cover an unbounded number of rows.
The repro uses a 300×400 viewport with row 0 at 401 px, followed by N zero-height rows and then a 500 px row. The
ordinary planner returns 1 key when prefetch is 0. With the default 400 px prefetch it returns 66, 8,194 and 65,538
keys for N = 64, 8,192 and 65,536. See `docs/m10/list-extent-cap-handoff.md`, section "Round 1 stop".

## Rule (D452)

1. **Visible window:** at most `ceil(viewport height in device px) + 1` rows. A row at least 1 device px tall can
   never use up this budget, so ordinary lists are unaffected.
2. **Prefetch and compositor reach:** each side gets `min(pixel margin, 256 rows)`.
3. **Zero-height rows:**
   - They are never collapsed into a single slot, because a row that is not built cannot report that it grew.
   - Within the budget, a zero-height row is built and live like any other row.
   - Beyond the budget, rows are not built, and the frame shows only rows within the budget. It still equals a cold
     rebuild.
   - Debug builds raise one fault per list. The fault names the list and points to filtering through the source or
     `list::View`.
4. **A viewport holding N zero-height rows:** it shows only what the row budget allows. Rows that are not built stay
   reachable by index:
   - the a11y row index and `ScrollIntoView`;
   - keyboard navigation;
   - `scroll_into_view`.

   Focus pins stay built.
5. **Where:** `compute_at` and `ListState::plan` (`crates/gui/src/list/virtual_list.rs`), and the slot construction in
   `crates/gui/src/list/virtual_list/windowed.rs`.

## Red tests

Each must fail before the change:
- The #1154 planner probe: the key count is bounded by the row budget and independent of N.
- A zero-height run that straddles the viewport.

Each must pass after the change:
- The list-window generator gains zero-height runs. Every step equals a cold rebuild.
- Index reachability still works for rows that are not built: a11y, keyboard and `scroll_into_view`.
- The fault fires once per list in debug.

## Budget

performance-dx-lead sets the final row budget and confirms the 256-row figure against the list_measure and slot
budgets on message-scroller and on lists of 1,000 and 100,000 rows. `score.py --measure` must show no REGRESS, and
the steady-list counters must stay at 0.

## Progress

### Round 1

The planner applies D453 before resolving the source's keys. The leading-edge extent query includes the first empty row at that coordinate. The visible interval takes at most `ceil(viewport × device scale) + 1` rows. The prefetch and compositor portions share 256 rows per side. Scroll placement supplies the device scale. The keyed list retains one slot per admitted index and the existing focus and active pins. A request for an unbuilt index at an already-visible pixel selects the corresponding slice. When every box has zero height, the current row's own box can confirm its anchor.

The debug diagnostic reports the list's declaration, its path, and the number of sub-device-pixel rows in that placement. The existing measurement loop counts them on the first clipped live placement. A cold fork cannot consume the report.

**Referees.** On the pixel-only planner the #1154 fixture returned 8,194 keys at N=8,192, and the straddling run returned 2,050 keys in a 400 px viewport. With the cap, the default-prefetch counts for N=64, 8,192 and 65,536 are 66, 257 and 257. Zero prefetch gives 1 at all three sizes. A 3,000 px compositor reach with zero prefetch gives 66, 257 and 257. The straddling run gives 401. Removing only the margin limit, removing only the visible limit, and dropping the index-only reveal each failed its respective assertion in both modes. The all-zero rest regression initially moved a 25-row window to indices 233–257 without input.

The seeded scenario compares each committed row's identity and box with an independent model, also enabling the cold-frame check. It grows individual zero-height rows, dispatches a keyboard reveal, reads the AccessKit row count and row index, and sends a real `ScrollIntoView` action to a pinned row outside the scrolling window. AccessKit addresses actions to nodes in its published tree. The indexed command additionally exercises a destination with no mounted node.

**Scoreboard command.** The comparison reads the committed ledger through git. Only the append goes to memory. IMA-EDGE owns the working ledger.

PERF-DX issue #1155 tracks adding built rows and planned keys to the release Select first-open fixture.

D453's premise that real lists never reach 256 rows does not hold above about 6,000 px of viewport height with 24 px rows. A 256-row margin still covers 6,144 px, more than a 3,000 px fling.

The 11,952 px `frame_slot_measure` warm-up plan fell from 997 to 755 keys. The measured one-row shift visited 500 built rows, issued 500 keys, retained 499 and ran one list measurement in both runs, with 0 setups, 1 unmount and 2 bindings. The orchestrator confirmed that the equality gate applies to the measured interaction.

```sh
SHADCN_RS_AGENT=LIST-WINDOW-ROWS python3 -B - <<'PY'
import io
import subprocess
import sys
from pathlib import Path
from unittest.mock import Mock, patch

sys.path.insert(0, "tools")
import score

baseline = Mock(spec=Path)
baseline.exists.return_value = True
baseline.read_text.return_value = subprocess.check_output(
    ["git", "show", "HEAD:docs/m10/measures.tsv"], text=True
)

def sink(path, mode):
    assert path is baseline and mode == "a"
    return io.StringIO()

with patch.multiple(score, MEASURES_TSV=baseline, open=sink, create=True):
    codes = []
    for name in ("steady_instr_measure", "steady_message_scroller_worklist", "slice_measure", "frame_slot_measure"):
        print(name, flush=True)
        codes.append(score.main(["--measure", "--only", name]))
    sys.exit(max(codes))
PY
```

### Release fixture counts

The same release executable ran each fixture twice with identical inputs. A temporary switch selected the original pixel planner or D453. The table counts the rows visited by live list measurements and the keys issued by live plans, including pins. A single value means the before and after counts were exactly equal. The last column samples the thread's cumulative component counters at its last measurement for that row count. Interaction deltas follow separately.

| Fixture | Source rows | Peak built rows | Built row visits | Keys | list_measure | Plans | Setups / unmounts at last measurement |
|---|---:|---:|---:|---:|---:|---:|---:|
| 100k messages | 100000 | 13 | 26 | 39 | 2 | 3 | 3 / 0 |
| steady message | 1000 | 13 | 26 | 26 | 2 | 2 | 3 / 0 |
| steady message | 100000 | 13 | 26 | 26 | 2 | 2 | 6 / 18 |
| steady lists | 10 | 10 | 20 | 20 | 2 | 2 | 1 / 0 |
| steady lists | 1000 | 61 | 336 | 336 | 6 | 6 | 6 / 345 |
| steady lists | 100000 | 61 | 112 | 112 | 2 | 2 | 3 / 179 |
| steady hooks | 1000 | 61 | 112 | 112 | 2 | 2 | 1 / 51 |
| slice_select_open_reads | 1000 | 39 | 362 | 220 | 10 | 6 | 4 / 227 |
| slice_select_open_reads | 10000 | 39 | 362 | 220 | 10 | 6 | 8 / 528 |
| slice_select_open_close | 10 | 10 | 30 | 20 | 3 | 2 | 2 / 0 |
| slice_select_open_close | 1000 | 38 | 2508 | 76 | 66 | 2 | 4 / 58 |
| slice_select_open_close | 10000 | 38 | 2508 | 76 | 66 | 2 | 6 / 172 |
| slice_select_first_open_allocations | 1000 | 59 | 156 | 156 | 3 | 3 | 2 / 0 |
| slice_select_first_open_allocations | 10000 | 59 | 156 | 156 | 3 | 3 | 4 / 123 |
| slice_item_aligned_select_open_close | 1000 | 59 | 4029 | 4029 | 69 | 69 | 4 / 199 |
| slice_item_aligned_select_open_close | 10000 | 59 | 4029 | 4029 | 69 | 69 | 8 / 521 |
| slice_command_filter | 1001 | 38 | 38 | 38 | 1 | 1 | 4 / 0 |
| slice_command_filter | 112 | 19 | 19 | 19 | 1 | 1 | 4 / 78 |
| slice_command_filter | 10001 | 38 | 38 | 38 | 1 | 1 | 8 / 140 |
| slice_command_filter | 1112 | 19 | 19 | 19 | 1 | 1 | 8 / 218 |
| frame slots | 1000000 | 999 → 756 | 32114 → 29451 | 32048 → 29385 | 201 | 198 | 42 / 14633 |

The 1,000-row steady-instruction row includes the normal, pointer and focused scenarios. The 100,000-message scenario built 13 messages at once. The command lists contain a group heading, and the filtered source sizes are 112 and 1,112. The frame-slot whole-fixture totals include warm-ups across all cases. The release frame-slot unit test needs debug assertions enabled for the gui package to compile its referee.

| Measured interaction | Setups before → after | Unmounts before → after | Bindings before → after |
|---|---:|---:|---:|
| Select open, 10 / 1,000 / 10,000 | 0 → 0 | 0 → 0 | 3 → 3 |
| Select close, 10 | 0 → 0 | 0 → 0 | 3 → 3 |
| Select close, 1,000 / 10,000 | 0 → 0 | 1 → 1 | 3 → 3 |
| Item-aligned first open, 1,000 / 10,000, first and far rows | 0 → 0 | 0 → 0 | 9 → 9 |
| Item-aligned warm open and close, same cases | 0 → 0 | 0 → 0 | 3 → 3 |
| Command filter, 1,000 | 0 → 0 | 78 → 78 | 132 → 132 |
| Command filter, 10,000 | 0 → 0 | 78 → 78 | 129 → 129 |
| Frame-slot insert, 64 / 1,024 / 4,096 | 0 → 0 | 0 → 0 | 0 → 0 |
| Frame-slot one-row shifts, ordinary or within a group, 5 / 50 / 500 | 0 → 0 | 1 → 1 | 2 → 2 |
| Group heading crossing down, group sizes 3 / 100, windows 5 / 50 / 500 | 0 → 0 | 1 → 1 | 2 → 2 |
| Group last-row crossing down, same sizes | 0 → 0 | 2 → 2 | 2 → 2 |
| Group crossing up, same sizes | 0 → 0 | 1 → 1 | 4 → 4 |
| Wheel within window, ordinary and grouped | 0 → 0 | 0 → 0 | 2 → 2 |
| Frame-slot steady frame | 0 → 0 | 0 → 0 | 0 → 0 |
| 1,000-row steady hook fixture | 0 → 0 | 0 → 0 | 0 → 0 |

Select opening with a disabled prefix and with a far selection took 440 → 440 and 441 → 441 bindings respectively at both sizes. Both read availability 104 → 104 times and values 113 → 113 times. The steady hook fixture recorded 0 → 0 list measurements and plan visits. In four resting message-scroller frames at both 1,000 and 100,000 messages, owner runs, handle visits, list steps and plan visits were each 0 → 0.

A second temporary probe read each scenario's completed frame report. Frame numbers, setup entries, bindings and component counters matched frame by frame across both planners. The table gives total bindings per scenario, including warm-up. Each number is the exact value in both runs.

| Scenario | Bindings before = after |
|---|---:|
| 100,000-message scenario, opening / resting / metadata edit | 74 / 0 / 2 |
| Steady messages, 1,000 and 100,000, opening / all later frames | 74 / 0 |
| Steady instructions, 1,000 / 100,000 / 1,000 pointer / 1,000 focus | 236 each, 0 in each final frame |
| Steady hook scenario, 1,000 | 236 |
| Select disabled / far per size, 1,000 and 10,000 | 974 / 975 |
| Select open-close, 10 / 1,000 / 10,000 | 365 / 729 / 729 |
| Select first open, 1,000 and 10,000 | 821 each |
| Item-aligned Select first / far row at both sizes | 1,010 / 1,504 |
| Command filter, 1,000 / 10,000 | 653 / 650 |

On the ordinary planner path the added bound checks the window length against the smaller of the visible and per-side budgets. A longer window uses extent seeks to locate the viewport boundaries and clips by index before any row keys are collected. The cap adds no per-row release check or allocation.

The three deliberately broken planners were tested individually. Removing the visible limit exceeded 401 keys in the straddling viewport. Removing the margin limit exceeded 257 keys in the #1154 fixture. Ignoring an index-only reveal left the requested zero-height row unbuilt. Each failure reproduced plain and with `GUI_COLD_CHECK=1`. The dormant Select case separately pins a zero-pixel viewport that still has a preparation margin. The frame referee also caught rounding a logical extent at the wrong precision at 1.5× scale.

### Verification

All eleven filtered list tests passed both plain and with `GUI_COLD_CHECK=1` after removal of the temporary counters. This includes all five `row_budget_` cases plus the six existing seeded, alignment, focus and reveal tests named below. Scoped `SHADCN_RS_AGENT=LIST-WINDOW-ROWS tools/check.sh` passed on the nine merge paths, including formatting and clippy with warnings denied.

The four scoped scoreboard comparisons against the committed ledger returned 0 regress and 0 failed commands. They covered 9 steady-instruction and hook cases, 2 steady message-scroller cases, 33 slice cases and 39 frame-slot cases. The append target was an in-memory stream. The working ledger retained IMA-EDGE’s 148 pending rows.

| Release steady instructions per frame | Before | After | Change |
|---|---:|---:|---:|
| list_1000 | 91,373 | 93,414 | +2.23% |
| list_100000 | 90,933 | 92,596 | +1.83% |
| list_1000_pointer | 91,203 | 93,137 | +2.12% |
| list_1000_focus | 92,376 | 95,007 | +2.85% |
| flat_same_nodes control | 86,690 | 88,791 | +2.42% |

PERF-DX #1156 tracks the instruction changes under D453’s 1% reporting rule. The control rose as well. Attribution remains open. During instrumented runs the steady-instruction harness occasionally exceeded its internal 1% comparison between 1,000 and 100,000 rows with either planner. The clean scoreboard and the separately sampled final release executable passed that comparison. Those runs recorded zero placements, chunks recorded and resolve visits in the steady list cases.

### Merge paths

- `crates/gui/src/layout/place.rs`
- `crates/gui/src/scroll.rs`
- `crates/gui/src/list/extent_tree.rs`
- `crates/gui/src/list/virtual_list.rs`
- `crates/gui/src/list/virtual_list/windowed.rs`
- `crates/gui/src/list/virtual_list/windowed/tests.rs`
- `crates/gui/src/list/virtual_list/windowed/tests/list_outputs.rs`
- `docs/research-2026-12-13-list-window-rows.md`
- `docs/m10/list-window-rows-handoff.md`

r1 contract-tests (superseded by the r2 line below): row_budget_prefetch_probe_1154, row_budget_visible_run_and_index_reach, row_budget_zero_viewport_keeps_the_opening_preparation_margin, row_budget_all_zero_keeps_its_slice_at_rest_and_after_a_jump, row_budget_seeded_zero_run_frame_and_growth, class9_11_13_seeded_list_window_outputs_and_duplicate_focus, list_anchor_seeded_opens_with_mixed_heights, list_anchor_zero_height_runs_align_on_frame_zero, list_anchor_second_extension_spends_only_remaining_counted_pixels, the_focused_row_stays_the_same_row_while_scrolled_away, scroll_into_view_moves_only_as_far_as_shows_the_row, a_hundred_thousand_messages_build_only_the_rows_in_view, steady_message_scroller_worklist, steady_instr_measure, steady_list_hook_counts, slice_select_open_reads, slice_select_open_close, slice_select_first_open_allocations, slice_item_aligned_select_open_close, slice_command_filter, frame_slot_measure

## r2 (D455, supersedes D452)

The r1 engineer's Codex account hit its limit (D456), so Claude continued r2 from the working tree.

### What changed

- **Selection from geometry** (`select` in `virtual_list.rs`). r1's contiguous cut is replaced. The rule:
  1. Build every visible row at least 1 device px tall.
  2. Then build rows below 1 px in index order from the top until V = ceil(viewport × scale) + 1 rows are built.
  3. Each side takes the planner's rows nearest the viewport, at most 256, and none at a prefetch of 0.
  4. Always build the pending request target and the `Stick::Row` row. Pins in a gap are built as pins.
- **Gaps.** Unbuilt runs between built segments become a sorted `Vec<Gap>`, carried on `Span`, `Plan` and `Built`.
  - Each gap is mounted as a keyed spacer (`SlotKey::Gap`, element `virtual-list-gap`) with the gap's own extent. The
    column stacks it, so each segment lies at `offset_of(first) - top`. `layout/engine` is untouched.
  - Keys, placement, the anchor, `row_of_child`, `pin_rows`, `reveal` and the cold plan all read one `Segments` view.
- **Trailing gap.** Visible rows that the budget leaves unbuilt at the viewport's bottom, with no built row below,
  end in a gap that reaches the visible end. The scroll position therefore clamps to the extent, never to the built
  rows.
  - Generator seed 4 found the bug: a `Stick::Row` over cut rows rested at top 0 while the list chose rows for top 11.
- **Anchor.** The anchor is the first built row at least 1 device px tall that is *in view*. Otherwise it is the first
  built row at the top. A tall row below sub-pixel rows keeps its negative offset.
  - Seed 128 found the bug: the anchor was a tall row below the viewport with its offset clamped to 0, which moved the
    view 117 px.
- **Request hand-back.** When a pending request is applied and the rows the geometry chooses differ from those built
  for it (the forced target), the list bumps once more. Live then equals the cold plan.
  - Codex's `index_reveal_survives_a_resting_frame` found this as a structural-referee mismatch.
- **Scale.** `laid_out` takes the scale from `ScrollLayout` (r1's plumbing in `place.rs` and `scroll.rs`), and
  `select` computes V from it.
  - A scale-only change did not run the list's hook at all: `structure = true` rebuilds the frame without placing
    anything.
  - `layout/mod.rs` now marks every scroll container for PLACE when the scale changes. This happens only on a scale
    change and allocates a small Vec then. I claimed `crates/gui/src/layout/mod.rs` through the guard for this one
    block.
- **Debug fault.** Fires once per list, named at `RowSource.site`, and only when rows below 1 device px were actually
  left unbuilt:
  - visible rows were left unbuilt, or
  - a trimmed margin range averages below 1 device px.

  Lists of 3 px rows in a 1,000 px viewport and 24 px rows in a 7,000 px viewport stay quiet.
- **Hysteresis.** Rows already built (inside `s.window`) keep up to `KEPT_ROWS` = 512 on a side before they are
  trimmed to 256. Newly chosen rows take at most 256.
  - Without this, `list_anchor_zero_height_runs_align_on_frame_zero` unmounted 12 rows in an opening.
  - The opening's 268 zero-height rows below had been planned at the estimated viewport, before it was measured at
    146 px.

### Deviations to review

- **Fast path.** For an ordinary list, `select` returns the pixel planner's window unchanged: equal output, at most 2
  integer compares a side and no tree seek. That window includes the planner's edge rows at y = top + viewport.
  - The slow path uses strict geometry.
  - The referee accepts edge rows at a prefetch of 0 only where all of them fit V.
- **Visible walk bound.** The visible walk is O(runs the viewport touches). D455 8's bound of 2V+1 holds when
  sub-pixel rows share heights. Distinct 1/64 px heights can reach about 64 runs per viewport pixel.
- **Kept rows.** The 512 cap on already-built rows (above) bends D455 3's "at most 256" for rows that are already
  built. The referee asserts at most 512 a side.

### Tests

The new module is `windowed/tests/row_budget.rs`, with 19 tests. It replaces r1's three row_budget scene tests and
the `row_budget_frame` call in `list_outputs.rs`. `row_budget_frame` agreed with the bug: it expected 0..limit and
never the 500 px tail.

- **Referee.** An independent model computes the expected rows from its own prefix sums, never through `ExtentTree`,
  `compute_at` or `select`. It checks:
  - the visible built set, and that each side is contiguous, nearest first and capped;
  - the margin band, and no rows at a prefetch of 0;
  - each built row's y and height in the frame;
  - that the held anchor is in view;
  - a pixel read-back that every visible row at least 1 device px tall is painted.
- **Reviewer repros.**
  - Claude: jump to row 30 lands at 720; ten wheel steps of 24; the top at 960 is painted; reveal in view keeps top 0;
    fault only when rows are left.
  - Codex: end shows the tail; following-tail growth; index reveal survives rest (cold); 1154 zero-prefetch start and
    release; scale 2 → 1 → 2 gives 49 / 25 / 49.
  - From r2's own findings: half-pixel gap placement; a `Stick::Row` past unbuilt zero rows reaches top 11 (cold).
- **Generator.** `class64_seeded_zero_runs_choose_rows_from_geometry` covers:
  - shapes: Claude's, the 1154 probe, the head-tail fixture, half-pixel rows, a zero run between 24 px rows;
  - scales 1, 1.5 and 2, plus switches through `Told::Resized`;
  - prefetch 0 and the default;
  - operations: scroll_to_row, edge-exact scroll_into_view, scroll_to, wheel ±, End, follow-end growth, inserts and
    edits in the zero run (asserting the row is unmeasured right after the splice), `Stick::Row`, active pins.

  It passed at ITERATIONS=200 plain and ITERATIONS=100 with `GUI_COLD_CHECK=1`.
- **Broken variants caught** (each a test that must panic):
  - ContiguousCut, by the top-960 paint;
  - FromAnchor, by the wheel steps;
  - ZeroMarginBuilds, by the 1154 start;
  - CachedScale, by the scale switch;
  - TopToBuilt (gap spacer at 0), by the half-pixel placement.
- **Failure class 64**, "A second bound that disagrees with the first's geometry", is now in
  `docs/failure-classes.md`. Class 63 is marked reserved for IMA-EXTENT.

### Gates

- **Contract tests, plain and cold.** The r1 contract tests in `gui` pass plain and cold, except two:
  - `list_anchor_referee_catches_over_deferring_widening` (plain). Its DefersRebuild variant panics on a missing
    scroll layout before the list is placed. The only list code it runs is the unchanged fast path. Filed as issue
    #1159 (LIST-ALIGN).
  - `frame_slot_measure` (cold). The sibling-insert frame allocates 5 over its ceiling at every size, in a fixture
    with no list or scroller. It stays the same with r2's layout/mod.rs block disabled. Filed as issue #1158
    (PERF-DX).
- **Other tests.**
  - `steady_list_hook_counts` and `a_hundred_thousand_messages_build_only_the_rows_in_view` pass.
  - The `slice_*` tests are measurement tests and run only through the score below.
- **`score.py --measure`** ran through the in-memory sink above. No REGRESS in any case:
  - steady_instr_measure: 9
  - steady_message_scroller_worklist: 2
  - slice_measure: 33
  - frame_slot_measure: 39
  - scroll_space_measure: 12
  - scroll_space_resolve: 1
- **D453 counts.** The release-fixture table from r1 was not re-taken. Its temporary planner switch is gone. The
  measured counts above are equal to HEAD.
- **`tools/check.sh`** on the claimed paths: PASS (fmt, clippy `-D warnings` on gui, all targets, edgescan, ratchets).
  - edgescan prints LOWER notices for `allow.tsv:124` (virtual_list.rs debt is now 10) and for six rows in other
    files. `tools/edgescan/allow.tsv` is not in my claims.

### Merge paths (r2)

- `crates/gui/src/layout/mod.rs`
- `crates/gui/src/layout/place.rs`
- `crates/gui/src/scroll.rs`
- `crates/gui/src/list/extent_tree.rs`
- `crates/gui/src/list/virtual_list.rs`
- `crates/gui/src/list/virtual_list/windowed.rs`
- `crates/gui/src/list/virtual_list/windowed/tests.rs`
- `crates/gui/src/list/virtual_list/windowed/tests/list_outputs.rs`
- `crates/gui/src/list/virtual_list/windowed/tests/row_budget.rs`
- `docs/failure-classes.md`
- `docs/research-2026-12-13-list-window-rows.md`
- `docs/m10/list-window-rows-handoff.md`

contract-tests: row_budget::{row_budget_jump_lands_its_row_at_the_top, row_budget_every_wheel_step_moves_the_view, row_budget_rows_past_a_long_zero_run_are_painted, row_budget_reveal_of_a_row_in_view_keeps_the_top, row_budget_fault_only_when_a_row_is_left_unbuilt, row_budget_sub_pixel_rows_leave_a_gap_of_their_height, stick_row_past_unbuilt_zero_rows_reaches_its_top, end_command_shows_the_positive_tail_after_zero_run, following_tail_growth_shows_the_new_positive_row, index_reveal_survives_a_resting_frame, zero_prefetch_1154_starts_with_only_the_visible_row, zero_prefetch_1154_releases_prefetched_zero_rows, scale_change_recomputes_the_visible_slice, class64_seeded_zero_runs_choose_rows_from_geometry, class64_broken_*}, row_budget_prefetch_probe_1154, row_budget_visible_run_and_index_reach, row_budget_zero_viewport_keeps_the_opening_preparation_margin, class9_11_13_seeded_list_window_outputs_and_duplicate_focus, list_anchor_seeded_opens_with_mixed_heights, list_anchor_zero_height_runs_align_on_frame_zero, list_anchor_second_extension_spends_only_remaining_counted_pixels, the_focused_row_stays_the_same_row_while_scrolled_away, scroll_into_view_moves_only_as_far_as_shows_the_row, a_hundred_thousand_messages_build_only_the_rows_in_view, steady_list_hook_counts, frame_slot_measure (plain), score --measure steady_instr_measure, steady_message_scroller_worklist, slice_measure, frame_slot_measure, scroll_space_measure, scroll_space_resolve (plain and cold where they run)

## r3 (D457, D458)

### Changes

- **D457 2: `KEPT_ROWS` is gone.** Each side of the window gets at most `MARGIN_ROWS` (256) rows, whether those
  rows were built before or not. An opening keeps the rows it measured through the prepared-window pins:
  - `prepared_window` returns the hull of `aligned.prepared` and `aligned.window` while the opening is current.
  - `pin_rows` now also pins prepared rows that fall in a gap.
  - New broken variant `Broken::KeptRows` lets a side keep rows it built before up to 512. The seeded generator
    catches it: `class64_broken_kept_rows_are_caught_by_the_generator`, seeds 0..12.
- **D457 1: one edge rule.** The slow path and the referee both choose from the planner's rows [b,c), and the
  referee's "only where all fit V" clause is deleted.
  - Must-build rows: tall rows that start above the bottom edge.
  - A row that starts on the bottom edge is not tall. It competes for V like a short row.
  - Why: the planner's edge row is often an unmeasured estimate at y == end. Counted as tall, it was always built,
    then measured at 0, and the window crept one row per pass. `list_anchor_zero_height_runs_align_on_frame_zero`
    went from 142 unmounts to 0 with this rule.
  - Test at the budget crossing: `row_budget_crossing_with_a_zero_row_at_the_bottom_edge`. It covers prefetch 0
    and the default, plain and cold. Below V the edge row is built; above V it is left in a gap at its own height.
- **D458: tall rows are found through the tree.**
  - `extent_tree::Sum` gains `max`, the tallest measured row.
  - `SumTree::find_from` takes `&mut dyn FnMut` (one dyn per call, per D116). It skips every subtree that `hit`
    refuses.
  - `ExtentTree::tall_runs(from, to, min)` yields only the runs of at least `tall_units(scale)`, plus estimated
    runs when the estimate is tall. Its oracle check is in `edits_agree_with_a_vector_of_heights`.
  - `visible_rows` takes the tall runs through that iterator and short rows by index in the intervals between
    them, so it never walks short runs one by one.
- **D457 NIT: the seek skip.** `choose` returns the planner's window without `Visible::at`'s two seeks when all of
  these hold:
  - the window is planned and both margins are on;
  - the forced rows are inside it;
  - `w.last - w.first <= min(V, MARGIN_ROWS)`.

  Count: on an ordinary list (10,000 rows of 24 px, 400 px viewport, 10 wheel steps of 100 px and a jump to row
  5,000), there were 18 seeks before and 0 after (`an_ordinary_list_chooses_its_rows_without_a_seek`). A list of
  3 px rows still seeks, as it should.

### D458 probe (`d458_visible_walk_stays_in_budget`)

Workload:
- 100k rows alternating 1/64 and 2/64 px, viewport 1,080 at 2× and at 1×, default prefetch;
- settle, 50 wheel steps of 100 px, a jump to row 60,000 and back;
- the budget binds on every computation;
- limits: ≤ 16,384 runs and ≤ 1M instructions per window computation (release).

| Build | Scale | Computations | Runs max / median | Instructions max / median |
|---|---|---:|---:|---:|
| before, release | 2× | 66 | 46,081 / 46,080 | 12,188,812 / 11,544,303 |
| after, release | 2× | 66 | 1 / 1 | 83,982 / 71,112 |
| after, release | 1× | 66 | 1 / 1 | 80,934 / 70,209 |
| after, debug, cold | 2× | 174 | 1 / 1 | 880,947 / 738,268 |
| after, debug, cold | 1× | 174 | 1 / 1 | 847,559 / 730,049 |

- The before run was the linear walk, debug at 2×, max 106.4M.
- Tree entries visited after the change: max 793, median 659 at 2×; max 756, median 652 at 1×.
- The machine's load was 5 to 6 on 10 CPUs. Instruction counts do not depend on load.

### Gates

- **row_budget and extent_tree.** All 30 pass plain; cold at ITERATIONS=100 they pass too.
- **Contract tests at ITERATIONS=200, plain.** The list (row_budget, class64_seeded, class9_11_13, list_anchor_*,
  focused row, scroll_into_view) gives 58 passed and 2 failed:
  - `list_anchor_referee_catches_over_deferring_widening`: issue #1159, from r2.
  - `list_anchor_seeded_opens_with_mixed_heights` at seed 185, which is outside the default seed set: the part
    centre lands at 124 instead of 138, at local scroll 4,192,038 px. It still fails with each of these reverted,
    one at a time and all together: the r2/r3 selection, the old anchor rule, respan, the prepared pins and the
    seek skip. So it does not come from this task. Filed as issue #1160 (LIST-ALIGN).
- **The same list, cold, default iterations:** 60/60 pass.
- **Other tests.** `steady_instr_measure` (steady list work 0) and `a_hundred_thousand_messages_build_only_the_rows_in_view`
  pass.
- **`score.py --measure`** through the in-memory sink: 0 REGRESS. Case counts: steady_instr_measure 9,
  steady_message_scroller_worklist 2, slice_measure 33, frame_slot_measure 39, scroll_space_measure 12,
  scroll_space_resolve 1.
- **D453 counts** are unchanged; they are the measured counts above.
- **`tools/check.sh`** on the claimed paths: PASS, with 0 edgescan violations once `find_from` took a `dyn` hit.

### Merge paths (r3)

- `crates/gui/src/layout/mod.rs`
- `crates/gui/src/layout/place.rs`
- `crates/gui/src/scroll.rs`
- `crates/gui/src/sum_tree.rs`
- `crates/gui/src/list/extent_tree.rs`
- `crates/gui/src/list/virtual_list.rs`
- `crates/gui/src/list/virtual_list/windowed.rs`
- `crates/gui/src/list/virtual_list/windowed/tests.rs`
- `crates/gui/src/list/virtual_list/windowed/tests/list_outputs.rs`
- `crates/gui/src/list/virtual_list/windowed/tests/row_budget.rs`
- `docs/failure-classes.md`
- `docs/research-2026-12-13-list-window-rows.md`
- `docs/m10/list-window-rows-handoff.md`

contract-tests: row_budget::{row_budget_jump_lands_its_row_at_the_top, row_budget_every_wheel_step_moves_the_view, row_budget_rows_past_a_long_zero_run_are_painted, row_budget_reveal_of_a_row_in_view_keeps_the_top, row_budget_fault_only_when_a_row_is_left_unbuilt, row_budget_sub_pixel_rows_leave_a_gap_of_their_height, row_budget_crossing_with_a_zero_row_at_the_bottom_edge, stick_row_past_unbuilt_zero_rows_reaches_its_top, end_command_shows_the_positive_tail_after_zero_run, following_tail_growth_shows_the_new_positive_row, index_reveal_survives_a_resting_frame, zero_prefetch_1154_starts_with_only_the_visible_row, zero_prefetch_1154_releases_prefetched_zero_rows, scale_change_recomputes_the_visible_slice, d458_visible_walk_stays_in_budget, an_ordinary_list_chooses_its_rows_without_a_seek, class64_seeded_zero_runs_choose_rows_from_geometry, class64_broken_*, class64_broken_kept_rows_are_caught_by_the_generator}, extent_tree::edits_agree_with_a_vector_of_heights, row_budget_prefetch_probe_1154, row_budget_visible_run_and_index_reach, row_budget_zero_viewport_keeps_the_opening_preparation_margin, class9_11_13_seeded_list_window_outputs_and_duplicate_focus, list_anchor_seeded_opens_with_mixed_heights (default seeds), list_anchor_zero_height_runs_align_on_frame_zero, list_anchor_second_extension_spends_only_remaining_counted_pixels, the_focused_row_stays_the_same_row_while_scrolled_away, scroll_into_view_moves_only_as_far_as_shows_the_row, a_hundred_thousand_messages_build_only_the_rows_in_view, steady_list_hook_counts, score --measure steady_instr_measure, steady_message_scroller_worklist, slice_measure, frame_slot_measure, scroll_space_measure, scroll_space_resolve (plain and cold where they run)
