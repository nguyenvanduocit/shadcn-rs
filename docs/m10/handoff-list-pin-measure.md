# LIST-PIN-MEASURE: handoff (engine lane, cap 3)

Owner: orchestrator. Engineer: Codex via paseo. Build key: `SHADCN_RS_AGENT=LIST-PIN-MEASURE`.

## Why this task exists

This task fixes issue 666 (`grep -n LIST-PIN-MEASURE docs/issues.tsv`). It blocks SELECT-WINDOW, whose design is
decision **D253** in docs/m10/design-2026-12-07-select-window.md.

D253's item-aligned Select pins the selected option with `active_from`. It then needs that option's measured
offset and extent before it reveals and places the option. Today the engine does this:

- `virtual_each_in` builds a pinned row outside the window.
- `virtual_list.rs` `laid_out` measures only the window's children.
- `ListState::on_layout` skips pinned rows.
- `adjust_row_height` ignores rows that have no measurement.

As a result, `is_measured(9000)` is false and `offset_of(9001) - offset_of(9000)` stays at the estimated 24 px, even
though the row laid out at 48 px.

There is already a red repro: `crates/shadcn/tests/slice_measure.rs`
`select_window_measures_pinned_alignment_anchor`. It is ignored while the issue is open. Un-ignore it when the fix
lands.

## Contract

A pinned row is a laid-out row. It is measured the same way a window row is: same rules, same frame.

- Its size goes into the extent tree.
- `is_measured` and `offset_of` reflect its real size.
- Its measurement adjusts estimates by the same rule as any measured row.

Scroll anchoring must stay correct when a pinned row far below the viewport changes size. Rows above the anchor
must not jump.

Read how the peers handle off-window measured rows and where they break. One or two of these are enough:
- TanStack Virtual (`measureElement` for an item outside range)
- Flutter `SliverList` with a kept-alive child
- Chromium content-visibility

Use refx with the list area.

## Rules (AGENTS.md engine lane)

1. Write a research note: `docs/research-2026-12-07-list-pin-measure.md`. Keep it short and cite file:line.
2. Write failure-class tests first and show them red:
   - the pinned row resizes;
   - the pinned row's data changes;
   - the pin moves to another row;
   - the pinned row later enters the window, then leaves it again;
   - a pinned row is removed;
   - a measurement arrives while the user is scrolling.
3. Extend the list-window seeded generator with pins and pin moves. The referee compares extents and offsets
   against a cold layout.
4. The deterministic counts must not rise. The pinned row adds O(1) work, not per-row work.
5. Run your filtered tests plain and with `GUI_COLD_CHECK=1`. No full suites. Run `tools/check.sh <claimed paths>`.
   If chatcn compile errors from other sessions block the workspace check, report them as the blocker.
6. Claims:
   - `crates/gui/src/list/`
   - `crates/shadcn/tests/slice_measure.rs` (only to un-ignore the repro)
   - `docs/api/gui.txt`
   - the research note

   Edit only with file-edit tools. No /tmp. No commit.

## Report

Add an "r1" section here and write a short report. Include:
- the fix;
- red-before evidence;
- test counts plain and cold;
- measures;
- the check.sh result;
- every changed file.

## r1

- List layout records pinned heights through the same extent and estimate
  update as window rows. The settled hook reports pins in data order at
  their logical list positions. Only window rows determine the scroll
  anchor. Placement refreshes a tracked scroll snapshot when a direct
  child moves, including when an absolute child resizes independently.
- Before the fix, the existing Select repro saw row 9,000 at 48 px in the
  frame and 24 px in the extent tree. All eight list tests failed before
  the list fix. The separate placement regression also failed before its
  fix, with 48 px in the frame and 24 px in the scroll snapshot.
- Nine GUI tests and the Select repro passed plain and with
  `GUI_COLD_CHECK=1`, for 10 passes in each mode. The seeded referee
  checks five seeds against a fresh cold column and retains measurements
  from intermediate layout passes.
- Resizing a pin used 0 setups, 0 mounts, 0 unmounts and 1 binding at both
  10,000 and 10,000,000 rows, matching the before-fix sample at 10,000.
- Scoped `tools/check.sh` passed the workspace type check, formatting,
  Clippy, API snapshots, motion checks and doctests. It exited 1 at the
  scoreboard because `legacy_total` rose from 0 to 1. The remaining
  false positive is ChatCN's “Rendered image” label in
  `crates/chatcn/src/image_studio/realtime_canvas.rs:285` (issue 671).
- Files edited for the fix and handoff
  - `crates/gui/src/layout/place.rs`
  - `crates/gui/src/list/virtual_list.rs`
  - `crates/gui/src/list/virtual_list/windowed/tests.rs`
  - `crates/shadcn/tests/slice_measure.rs`
  - `docs/research-2026-12-07-list-pin-measure.md`
  - `docs/m10/handoff-list-pin-measure.md`
- Guard bookkeeping updated `docs/issues.tsv` and `.claude/guard/log.tsv`.
  The scoreboard finding filed during r1 was superseded by existing issue
  671.

## r2

- A splice or reorder that releases built rows discards the cached plan
  when it contains off-window pins. The layout hook takes measurements
  once the rebuilt plan is available.
- Anchor selection uses the previous measured heights of window rows
  before recording their new heights. An active row growing in the
  overscan keeps the visible row and its offset in place.
- Both regressions ran red. A replaced pin carried its old 72 px height
  into the replacement, and an overscan resize moved the anchor from row
  102 to 100. The seeded referee now varies rows, heights and offsets
  across both transitions.
- Eleven focused GUI tests and the Select repro passed plain and with
  `GUI_COLD_CHECK=1`, for 12 passes in each mode.
- The resize measure still reported 0 setups, 0 mounts, 0 unmounts and
  1 binding at 10,000 and 10,000,000 rows.
- Scoped `tools/check.sh` passed. The scoreboard reported zero legacy
  sites.
- Round 2 edits
  - `crates/gui/src/list/extent_tree.rs`
  - `crates/gui/src/list/virtual_list.rs`
  - `crates/gui/src/list/virtual_list/windowed/tests.rs`
  - `docs/m10/handoff-list-pin-measure.md`
