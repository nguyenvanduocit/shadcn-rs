# Review brief: LIST-PIN-MEASURE r1

Engine lane, round 1 of at most 3. This round hunts for findings; later rounds only verify.

## Scope

- **Issue:** 666. It blocks SELECT-WINDOW (design D253, docs/m10/design-2026-12-07-select-window.md).
- **Contract:** the contract section of docs/m10/handoff-list-pin-measure.md. A pinned row is a laid-out row, and it
  is measured the same way a window row is.
- **Engineer's report:** the r1 section of the same handoff, which lists every changed file.

## Claimed by the engineer

- Pinned heights are recorded through the same extent and estimate update as window rows.
- The settled hook reports pins in data order, at their logical positions.
- Only window rows choose the scroll anchor.
- Placement refreshes a tracked scroll snapshot whenever a direct child moves, including when an absolute child
  resizes on its own. This change is in layout/place.rs.
- Evidence:
  - All 9 tests plus the Select repro pass, both plain and cold.
  - A seeded referee runs 5 seeds against a fresh cold column.
  - A pin resize costs 0 setups, 0 mounts, 0 unmounts and 1 binding, at both 10k and 10M rows.

## Look hardest at

1. **Scroll anchoring when a pin far away changes size.** Check a pin above the viewport, one below it, and one
   inside the window. The visible rows must not jump.
2. **A pin that moves into the window, out of it, and back.** Measurements must not be counted twice or lost.
3. **Removing the pinned row, or changing its data, while the list scrolls.**
4. **The place.rs snapshot refresh.**
   - Does it fire only when a direct child moves, so a steady frame does no work?
   - Does it cover every kind of scroll container?
5. **Estimate adjustment.** Can one large pinned row skew the estimate for millions of unmeasured rows in a way a
   cold build would not?
6. **Failure classes.** Cover disposal mid-layout and re-entry from the settled hook.

## Rules

- Read-only. Do not edit source.
- Put PoCs in a single file, `crates/gui/tests/poc_lp_<tag>.rs`, and delete it when you are done.
- Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-LP-<cx|cl>`.
- Run only filtered tests, plain and with `GUI_COLD_CHECK=1`.
- An IMPORTANT finding needs a code path and a PoC that you actually ran. If you have no run PoC, mark it PLAUSIBLE.
- Report:
  - verdict: PASS or FAIL;
  - for each finding: severity, CONFIRMED or PLAUSIBLE, file:line, the scenario, and the PoC command with its output.

  Keep it short.
