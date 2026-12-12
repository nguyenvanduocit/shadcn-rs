# STEADY-LIST-HOOK handoff (engine lane, cap 3)

**Task:** STEADY-LIST-HOOK, issues 922 and 923 (queue task 20 in docs/m10/issue-burn-2026-12-11.md).

**Invariant (AGENTS.md):** no redraw and no per-row work in a steady frame.
- Measures: `score.py --measure` and STEADY-INSTR's per-phase instruction counts.

**Context:**
- STEADY-INSTR (commit 6459ad81) and its reviews: `docs/m10/review-steady-instr-r1-*.md`.
- D333: the SCROLL-COST budget call. It says `best_instructions` is per steady frame at rest.

## Issues

**922 (long-term): the after-layout hook runs every steady frame.**
- On message-scroller at rest, a steady frame retires about 200K of about 400K instructions in the virtual list's
  after-layout hook.
- The cost is per window row, not per row of the list. By phase:

  | Phase | Instructions |
  |---|---|
  | list_measure | 32K |
  | list_settle | 44K |
  | list_hook | 19K |
  | list_user | 90K (the message_scroller `on_layout` hook) |
  | hook/handle | 13K |

- On a 1000-row list, list_measure costs 17.7K per frame for about 94 realised rows.
- Candidate fix: skip the hook when layout, window and offset are unchanged.
- Goal: a steady frame at rest runs none of this. The hook runs only when something it reads changed.
- The engine must prove the hook's inputs are unchanged, not guess:
  - layout of the window rows;
  - the window;
  - the offset;
  - the measured heights;
  - anything the user `on_layout` hook reads.

**923 (minor): hover re-runs every frame while the pointer rests.**
- With the pointer resting on the page, a steady frame re-runs `hover_at` on every presented frame.
- Cost: rehover_run is 11.9K, against 2.6K with no pointer, on a 1000-row list.
- Cause: `hover_key` holds `shown.seen()`.
- Goal: no re-hover while the pointer, the hit table and the layout under it are unchanged.

## How (engine lane)

**Research.** Write a short peer note, `docs/research-2026-12-12-steady-list-hook.md`.
- How 2–3 peers skip post-layout callbacks and re-hover on an idle frame. Candidates: Flutter
  `RenderSliver`/`performLayout` dirtiness, GPUI's hover on mouse move only, Chromium's hover update on layout change.
- Use refx first.
- Name the failure classes involved, at least:
  - 9: stale read;
  - 37: a latch that outlives its reason;
  - the reactive classes, if the hook's inputs are signals.

**Red tests first.**
- **Deterministic counts:** in a steady frame at rest, the list hook runs 0 times and hover_at runs 0 times. Use the
  existing STEADY-INSTR harness or a `<NAME>-MEASURE` harness.
- **Correctness:**
  - The hook still runs when a row's height changes, when the window moves, or when the offset changes.
  - Hover updates when the content under a resting pointer moves.
  - Each step equals a cold rebuild (`GUI_COLD_CHECK=1`).

**Broken variant.** A skip that ignores one of the inputs, for example measured heights, must be caught.

**Measures.**
- `score.py --measure`: setups, unmounts and bindings do not rise.
- Instructions per steady frame should fall. Record before and after on message-scroller and a 1000-row list, on a
  quiet machine (load below the CPU count).

## Rules
- Edit only with Edit/Write. No git writes, no /tmp.
- Prefix cargo with `SHADCN_RS_AGENT=STEADY-LIST-HOOK`.
- Run filtered tests only, plain and with `GUI_COLD_CHECK=1`. Keep the tree compiling.
- **Claimed:** `crates/gui/src/list`, `crates/gui/src/interact.rs`, this handoff, the research note.
- **Do not touch** the layout engine, `place.rs`, `chrome_layout.rs` or `typed_layout.rs`. SCROLL-OVERFLOW-RANGE is
  in review on them.
- **Handback:** append "Round 1 (engineer)" here with:
  - the class → test table;
  - the referee and broken variant;
  - measures before and after;
  - the merge paths;
  - a `contract-tests:` line.
- Do not request the merge.

## Round 1 (engineer)

Issue 923's resting-pointer scenario passes. The compositor certifies runs of unchanged property trees from its write delta. The UI checks the presentation tables, pointer, and live tree revision before reusing hover. It still publishes the current snapshot for cursor and subsequent input. A held pointer keeps its cancellation and drag checks.

Issue 922 is partially implemented. A settled list reuses geometry until a list write, plan, scroll layout version, pending input, reach, scrollbar mode or other checked input invalidates it. A fresh mount and a fork start without a cached result. An owner still runs after layout. The public callback can read a captured Cell, and message-scroller queries arbitrary row metadata through an untracked closure. The seeded test observes a changed Cell with identical geometry. The architect confirmed that sleeping this callback needs a change-driven owner and observable metadata contract. Issue 922 stays open.

| Failure class | Filtered test | Evidence |
|---|---|---|
| 9, later edit and stale geometry | `steady_list_hook_seeded_geometry_and_owner_reads` | Window jumps, row-height changes, one-pixel offsets and external owner edits. The supplied row height and expected offset judge the callback output. |
| 11, independent referee | Same seeded test | Replacing geometry-stamp equality with “a stamp exists” failed on seed 0, step 1 at the row-height assertion. The comparison was restored. |
| 13, steady work | `steady_list_hook_counts` | Before the change, four frames called hover four times. With hover fixed alone they still entered list measurement four times. Both counts are now zero. |
| 37, expired latch | Seeded test above, `a_box_moved_under_a_resting_pointer_is_hovered_once_its_frame_presents`, `a_compositor_scroll_wakes_the_ui_only_when_what_is_under_the_pointer_changes` | Each wheel intent reaches the owner once. New content gains hover when presented. The compositor fixture compares hits in frames certified equal. |

All four contract tests passed plain and with `GUI_COLD_CHECK=1` on macOS. The scoped scoreboard measure reported zero setups, unmounts and bindings, with zero regressions.

| Workload, release build | Before | After |
|---|---:|---:|
| Message-scroller, instructions per steady frame | 335,720 | 270,342 |
| Message-scroller, allocations per steady frame | 25 | 9 |
| 1,000 rows, instructions per steady frame | 113,604 | 92,960 |
| 1,000 rows, list measurement instructions | 17,716 | 0 |
| 1,000 rows, resting pointer, full rehover instructions | 15,194 | 0 |

The release runs used the toolkit's thread instruction counter on a 10-CPU machine below its load threshold. The final 1,000-row pointer case took 92,965 instructions in total. Message-scroller still spent 86,701 instructions in `list_user`. Its page benchmark failed both before and after, with script p95 of 48.599 and 38.269 ms against 18 ms, and peak commit allocations of 660 against 24.

Merge paths for this partial implementation:

```text
crates/gui/src/app.rs
crates/gui/src/compositor/compose.rs
crates/gui/src/compositor/mod.rs
crates/gui/src/compositor/tests.rs
crates/gui/src/interact.rs
crates/gui/src/list/virtual_list.rs
crates/gui/src/list/virtual_list/windowed.rs
crates/gui/src/list/virtual_list/windowed/tests.rs
crates/gui/src/scroll.rs
crates/gui/tests/steady_instr_measure.rs
docs/m10/measures.tsv
docs/m10/steady-list-hook-handoff.md
docs/research-2026-12-12-steady-list-hook.md
tools/measures.txt
```

contract-tests: steady_list_hook_counts, steady_list_hook_seeded_geometry_and_owner_reads, a_box_moved_under_a_resting_pointer_is_hovered_once_its_frame_presents, a_compositor_scroll_wakes_the_ui_only_when_what_is_under_the_pointer_changes

## Round 2 (engineer)

D413 makes an outstanding scroll request and a held viewport anchor two states of one position. The settling pass reads the applied offset, padding and laid-out scrolling rows. It publishes the resulting row, built key and inset together before it can cache the layout. An aligned opening retains the selected part separately from the visible row.

| Failure class | Test | Observation |
|---|---|---|
| 9 and 37, stale anchor retained at rest | `resting_clamped_anchor` | Requests for rows 99 and 98 both place row 90 at the top. The original implementation failed plain and cold with row 98, no key. The corrected position is row 90, key 90, inset 0. |
| 11, independent anchor referee | `steady_list_hook_seeded_geometry_and_owner_reads` | The referee reads logical scroll, viewport and keyed row boxes from the frame tree and uses the fixture's row heights. The generator includes top, bottom and centred requests beyond the reachable viewport top. |
| 11 and 37, missed hover change | `hover_key_must_miss_when_scrolling_changes_the_row_under_the_pointer` | A scroll changes the hit under a resting pointer. Reusing the old property revision creates a false cache hit that the independent hit test detects. |
| 13, steady work | `steady_list_hook_counts` | Over four steady frames, `hover_at` and `list_measure` each fell from four calls to zero. The harness records both counts in `docs/m10/measures.tsv` alongside setups, unmounts and bindings. |

The remaining owner-output and scheduling work for issue 922 belongs to LIST-OUTPUTS and HANDLE-WORKLIST under ADR-0054.

Merge paths for rounds 1 and 2:

```text
crates/gui/src/app.rs
crates/gui/src/compositor/compose.rs
crates/gui/src/compositor/mod.rs
crates/gui/src/compositor/tests.rs
crates/gui/src/interact.rs
crates/gui/src/list/virtual_list.rs
crates/gui/src/list/virtual_list/windowed.rs
crates/gui/src/list/virtual_list/windowed/tests.rs
crates/gui/src/scroll.rs
crates/gui/tests/steady_instr_measure.rs
docs/m10/measures.tsv
docs/m10/steady-list-hook-handoff.md
docs/research-2026-12-12-steady-list-hook.md
tools/measures.txt
```

contract-tests: resting_clamped_anchor, steady_list_hook_seeded_geometry_and_owner_reads, hover_key_must_miss_when_scrolling_changes_the_row_under_the_pointer, steady_list_hook_counts, a_box_moved_under_a_resting_pointer_is_hovered_once_its_frame_presents, a_compositor_scroll_wakes_the_ui_only_when_what_is_under_the_pointer_changes
