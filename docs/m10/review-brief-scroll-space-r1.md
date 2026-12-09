# Review brief: SCROLL-SPACE r1 (engine lane, cap 3)

## Canonical design

- **ADR-0048** (`docs/adr/0048-boxes-under-a-scroller-stay-in-its-content-space.md`, D272).
- **Perf gates:** D273, with every gate FRAME_EXACT and accessibility on. D270 and D271 are the background.
- **D275:** `on_measured` takes `&Placed`. `Placed` holds the layout-space bounds and the scroller slot, and
  `Placed::to_window()` maps them; the callback does not re-fire on scroll.
- The handoff and the r1 reports (the engineering report and the continuation) are in
  `docs/m10/handoff-scroll-space.md`, from line 41 on.

## Scope

The scope is the uncommitted diff of SCROLL-SPACE's claimed paths. `python3 .claude/guard/guard.py status` lists them;
they cover gui layout, compositor, interact, access, clip, scroll, paint, list, element and focus, primitives
`menu.rs` and `select.rs`, the shadcn callers, gui-pbt, `tools/measures.txt`, `tools/score.py`, the API snapshots
and ADR-0048.

Ignore chatcn batch files and the GUI-MONO-ROWS work.

## Hunt for

1. **Coordinate correctness.** Every consumer that compares a box with a window point must map through the scroll
   chain. Check:
   - pointer hits, including nested scrollers, overlays, clips and scaled layers;
   - AccessKit bounds;
   - anchors and popovers anchored inside a scroller;
   - the caret and IME;
   - text-range hits;
   - menu, context-menu, navigation-menu, tooltip and select hits (D275);
   - drag and drop;
   - `Frame::to_window`.

   Look for any remaining reader of placed boxes that assumes window space.
2. **Resolve.**
   - Does the render thread resolve only the moved scroller's subtree?
   - Is `totals()` absent from commit apply?
   - Are device-pixel sums snapped and deterministic?
   - Are topology changes rebuilt correctly?
   - What happens with a retired slot?
3. **Interest band.** Can a band move skip drawing content that came into view? Check that band moves stay within
   ceil(travel/4000) + 1.
4. **Cold equality.**
   - Do both referees compute independently?
   - Is the committed scroll translation fault really caught?
   - Do the nested-scroller generator steps match a cold rebuild?
5. **Gates.** Check the D273 table: placed 1, offset_writes 1, access_sent 1, rebases 0, prop_writes 1 (2 with the
   thumb shown), chunks 0, table_walks 0, interest_moves 0, and resolve_visits equal to the subtree entries at 1e3
   and 1e6. Also check for a REGRESS in the scoped FRAME measure.
6. **Interaction with LIST-COORDS (7487dba7).** Check built bounds, fling-cancel (D274), and item alignment with
   overlay insets.

## Rules

- Source is read-only. You may write only a PoC test, `crates/gui/tests/poc_ss_<you>.rs`, which you delete afterwards.
- An IMPORTANT finding needs a code path and a repro that you ran. A finding without both is PLAUSIBLE.
- Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-SS-<you>`. Run only filtered tests, plain and with
  `GUI_COLD_CHECK=1`. Never run a full suite or the all-page bench.
- The verdict is PASS or FAIL. List the findings as IMPORTANT, NIT or PLAUSIBLE, each with file:line.
