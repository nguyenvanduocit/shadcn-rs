# LIST-WINDOW-ROWS r1 review brief (#1154)

Engine lane (list window), cap 3. Round 1 hunts. Codex and Claude review independently.

## Decisions and handoff
- **D452** (architect). ADR-0014 "Bounded heights" has been amended.
  - The visible window holds at most `ceil(viewport device px) + 1` rows.
  - Prefetch and compositor reach are each `min(pixel margin, 256 rows)` per side.
  - Zero-height rows are never collapsed. Within the budget they are built and live. Beyond it they are not built,
    yet the frame still equals a cold rebuild.
  - A row that is not built stays reachable by index: a11y row index and `ScrollIntoView`, keyboard navigation and
    `scroll_into_view`. Focus pins stay built.
  - Debug builds raise one fault per list.
- **D453** (performance-dx-lead). The budget: exact before/after release counts on every list workload, and no more
  than 2 integer compares per side per `compute_at` or `plan` call.
- **Handoff:** `docs/m10/list-window-rows-handoff.md`. It covers r1, the release counts, the merge paths and the
  contract-tests. Research note: `docs/research-2026-12-13-list-window-rows.md`.
- Reference for the problem: `docs/m10/list-extent-cap-handoff.md`, section "Round 1 stop".

## What the change claims
- **The #1154 probe.** With N = 64, 8,192 and 65,536 zero-height rows, it builds 66, 257 and 257 keys. Before the
  change it built 66, 8,194 and 65,538. With zero prefetch it builds 1.
- **A zero-height run straddling the viewport.** It builds 401 keys (before: 2,050).
- **Broken variants are caught.** A removed margin limit, a removed visible limit, and a dropped index-only reveal each
  fail their assertion.
- **The seeded scenario.**
  - It compares each committed row's identity and box with an independent model, with the cold check on.
  - It grows zero-height rows, dispatches a keyboard reveal, reads the AccessKit row count and index, and sends a real
    `ScrollIntoView` to a pinned row outside the window.
- **Scoreboard.** 83 cases with 0 REGRESS, and steady list work stays 0. In frame_slot, warm-up goes from 997 to 755
  keys (a decrease), and the measured interaction is unchanged.
- **Issues filed:** #1155 (Select fixture counters) and #1156 (instructions up 1.83–2.85%, while the flat control also
  rose 2.42%).

## Hunt for (each needs a code path and a repro you ran, or it is PLAUSIBLE)
1. **Stability.** Can the row cap ever move a visible row, or move the window, without input? The engineer found and
   fixed a case where a 25-row window jumped to rows 233–257 at rest. Look for more at-rest drift, and for drift on
   anchor moves, `scroll_to(index)`, follow-end (D435), `Stick::Row`, resize and changes to device scale.
2. **Rows that are not built.**
   - Is every index-reachability path correct for an index outside the built set? That means a11y, keyboard (Home,
     End, PageDown across a zero run) and `scroll_into_view` to an unbuilt index.
   - Does focus survive when a focused row leaves the budget?
3. **Cold equality.** Does every step equal a cold rebuild? Is the referee independent of the planner, or does it
   reuse the planner's own cap (class 11)?
4. **Cost.** Is there any per-row or per-frame work in a steady frame? Is any allocation added? Judge #1156: is the
   1.83–2.85% instruction rise real for this diff, or measurement drift? The flat control also rose. Measure it if
   you can, on a quiet machine, with interleaved runs.
5. **The fault.** Is it raised exactly once per list in debug, absent in release, and does it name the list?
6. **Library rules.** No panics, and no silent value changes.

## Rules
- Read-only. Put repros only in your own `crates/gui/tests/poc_list_window_rows_<you>.rs`, and delete them afterwards.
- Prefix cargo commands with `SHADCN_RS_AGENT=LIST-WINDOW-ROWS`.
- Run filtered tests, plain and with `GUI_COLD_CHECK=1`.
- No full suites, no git writes, no /tmp. Do not write to `docs/m10/measures.tsv`, which belongs to IMA-EDGE.
- Classify each finding as IMPORTANT, NIT or PLAUSIBLE, and give a verdict of PASS or FAIL.
- Codex writes its report to `docs/m10/review-list-window-rows-r1-codex.md`. Claude returns its report as text.
