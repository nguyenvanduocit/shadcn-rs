# Review brief: GUI-FX-BLUR r1

This is an engine-lane review, round 1 of 3. This round hunts for problems; later rounds only verify the fixes.

## Canonical design

The canonical design is D244 in docs/decisions.tsv and **§3c** of docs/m10/design-2026-12-07-gui-gaps.md. Judge
the work against those two documents. The engineer's report is the r1 section of docs/m10/handoff-gui-fx-blur.md,
and it lists every changed file. The issues are 274 and 653.

## What the engineer claims

- **Blur filter.** `Filter::Blur` and `Pose.blur` reuse the backdrop Gaussian passes, working in premultiplied
  colour with transparent surroundings.
- **Bounds and damage.** Output and damage grow by 3σ. Damage includes both the old and the new bounds. Nested
  halos are not cut off by the parent layer.
- **Compositor animation.** The compositor samples `Pose.blur`, and the source layer is retained. Across 4 ticks
  there are 0 setups, unmounts, bindings, layouts, recordings and source redraws.
- **Non-finite inputs.** Non-finite transform and filter inputs normalize to identity values, under a documented
  rule. Foreground sigma is capped at 128 physical px.
- **Tests and verdict.**
  - Seven focused tests pass plain and with `GUI_COLD_CHECK=1`.
  - The seeded retained-frame generator runs 24 edits.
  - A Gaussian referee checks the halo.
  - The Maia dialog verdict scores 100.

## Look hardest at

1. **Pixel correctness at the halo edge.**
   - Check scale factors 1, 2 and fractional.
   - Check blur under rotation and non-uniform scale.
   - Check blur inside a clip, and inside a scrolled container.
   - Check blur combined with opacity, and with a backdrop blur beneath it.
2. **Damage and invalidation.**
   - When the blurred node moves, or sigma animates up and down, no stale halo pixels may remain.
   - The signature hash must include sigma.
3. **The NaN/inf rule.**
   - Look for any float style value still left out of the rule.
   - Check whether the rule silently changes a valid value.
   - Issue 653 needs the cold check to agree. Confirm that it now does.
4. **Cost.**
   - A page with no blur pays nothing new per frame.
   - Animating `Pose.blur` never redraws the source layer.
5. **Failure classes.** Cover a node removed mid-animation, and a retarget of `Pose.blur`.

## Rules

- **Read-only.** Do not edit source.
- **PoCs.** Put all PoCs in one file, `crates/gui/tests/poc_bl_<tag>.rs`, and delete it when you finish.
- **Cargo.** Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-BL-<cx|cl>`.
- **Tests.** Run only filtered tests, plain and with `GUI_COLD_CHECK=1`.
- **IMPORTANT findings.** Each one needs a code path and a PoC you actually ran. Without a run PoC, mark it
  PLAUSIBLE.
- **Report.** Give a PASS or FAIL verdict. For each finding, give its severity, CONFIRMED or PLAUSIBLE, file:line,
  the failure scenario, and the PoC command with its output. Keep it short.
