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
