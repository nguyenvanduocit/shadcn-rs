# Review brief: LIST-COORDS r1 (engine lane, cap 3)

## Canonical design

- **D266:** the design note `docs/m10/design-2026-12-09-list-coords.md`. D270 amends it in §2.4: issue 730 moved to
  SCROLL-SPACE, the shift ceiling is `size(entering row) + 2`, and issue 731 is fixed by publishing built bounds.
- **D267 and D271** give the perf conditions.
- The handoff and both r1 reports are in `docs/m10/handoff-list-coords.md`, from line 30 on.

## Scope

The scope is the uncommitted diff of LIST-COORDS's claimed paths. `python3 .claude/guard/guard.py status` lists them;
they cover gui list, layout write, place and layers, the referee, scroll, placement, access, clip, the compositor files
it claimed, gui-pbt `virtual_list.rs`, `tools/measures.txt`, `tools/score.py` and the design note.

Ignore the GUI-MONO work in `value.rs`, `value/`, `engine/turn.rs`, `reactive/` and its tests, and the chatcn batches.

## Hunt for

1. **Coordinate exactness.**
   - The 1/64 px quantization: can a retained row ever move on a shift, a splice above, or a reorder?
   - Pivot resolution when the pivot is removed, swapped or reordered.
   - Rebasing near the bounds: does a screen position stay the same across a rebase?
   - Fractional row heights.
   - Million-row travel.
2. **Issue 731, the built bounds.**
   - Do the compositor's drawn offset, UI hit testing and the owner's target ever disagree in a way that loses input
     or double-applies it?
   - What happens on a late commit during a fling, on disposal mid-fling, on a first impulse after rest, and when the
     content shrinks below the bounds?
3. **Interactions.**
   - Item alignment (LIST-ALIGN, D254–D257) and its overlay insets (`set_alignment_overlay_insets`), including at
     scales 0.75 and 2.
   - Anchors kept across splices.
   - Accessibility bounds.
   - The legacy-path compact coordinates.
4. **Cold equality.**
   - Does every generated step match a cold rebuild?
   - Is the coordinate snapshot copied into the cold frame in a way that hides a live bug? The referee must compute
     independently. Show that a broken variant is caught.
5. **Measure.**
   - The shift is 4 placements, 0 offset writes, 3 access updates and 0 rebases at 5, 50 and 500 rows in both
     directions.
   - The 0.25 px wheel case is 1 placement.
   - Steady is 0. Check for any REGRESS in the scoped `score.py` measure for the FRAME harness.

## Rules

- Source is read-only. You may write only a PoC test, `crates/gui/tests/poc_lc_<you>.rs`, which you delete afterwards.
- An IMPORTANT finding needs a code path and a repro that you ran. A finding without both is PLAUSIBLE.
- Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-LC-<you>`. Run only filtered tests, plain and with
  `GUI_COLD_CHECK=1`. Never run a full suite or the all-page bench.
- The verdict is PASS or FAIL. List the findings as IMPORTANT, NIT or PLAUSIBLE, each with file:line.
