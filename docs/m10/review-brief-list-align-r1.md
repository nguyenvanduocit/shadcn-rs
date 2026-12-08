# Review brief: LIST-ALIGN r1

This is an engine-lane task with a cap of 3 rounds. This round hunts for problems; later rounds only verify fixes.

## Canonical design

The design is **D255 as amended by D256 and D257**. Read it in docs/m10/handoff-list-anchor.md under "681 bounded
alignment" and "D255 amendment (D256)", and in docs/m10/handoff-list-align.md under "D256 amendment (D257)". D257
takes precedence.

The issue is 681. The engineer's report is the "r1 engineering report" in handoff-list-align.md.

The Select wiring is not part of this task. It belongs to the follow-up port task SELECT-ALIGN, so drive the engine
API directly.

## Claimed by the engineer

- At 10k and at 1M rows, the frame-0 repro aligns, building 95 rows over 2 alignment passes with 0 unmounts.
- The worst-case scan and the `over-alignment-rounds` fault are verified.
- 26 filtered tests pass, both plain and cold.

## Look hardest at

1. **Frame-0 correctness on the first presented frame.** Within one device pixel after snapping, at scale 1, 0.75
   and 2. Cover:
   - mixed heights before k (2, 24 and 48 px);
   - zero-height runs;
   - rows at the ends, k = 0, 1, n−2 and n−1;
   - widths that wrap and change row heights between measure 1 and measure 2;
   - a tall row near 2^22.

   Above 2^22, allow up to one f32 step.
2. **Bounds.**
   - Rows built per side stay at or below one viewport, at 1 px per row minimum.
   - At most 3 alignment passes, kept separate from the general pass budget.
   - The fault fires on a 4th request.
   - Nothing in the work scales with n.
3. **Cold referee.** The three broken variants (Over writes pixels, align on every layout, deferred widening) each
   fail. A reader scroll after open is never realigned.
4. **Lifecycle.**
   - The Select closes while alignment is pending.
   - The Select reopens at a different k.
   - The source is spliced between open and the first frame.
   - Reduced motion is on.
5. **Cost.**
   - A steady frame after open does no work.
   - Opening at row 9000 costs the same as opening at row 0.

## Rules

- Read-only.
- PoCs go in `crates/gui/tests/poc_al_<tag>.rs`. Delete it when you are done.
- Prefix cargo with `SHADCN_RS_AGENT=REVIEW-AL-<cx|cl>`.
- Run filtered tests only, plain and with `GUI_COLD_CHECK=1`.
- An IMPORTANT finding needs a code path and a PoC you actually ran. Without that, mark it PLAUSIBLE.
- Per D257, a difference under one device pixel is a NIT.
- Report PASS or FAIL. For each finding give severity, CONFIRMED or PLAUSIBLE, file:line, the scenario and the
  output. Keep the report short.
