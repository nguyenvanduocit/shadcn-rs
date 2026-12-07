# Review brief: GUI-GLIDE r1

Engine lane, round 1 of at most 3. Round 1 hunts for findings; later rounds only verify fixes.

## Canonical design

The canonical design is decision **D244** in docs/decisions.tsv and design note **§3a** in
docs/m10/design-2026-12-07-gui-gaps.md. Judge the implementation against those two documents, not only
against this brief.

## What the engineer claims

The full report is the r1 section of docs/m10/handoff-gui-glide.md. It lists every changed file.

- `scroll_to_smooth` is removed and replaced by `ScrollHandle::glide_to` on the render thread.
- The compositor takes the origin from the last presented offset and starts the curve on its presentation
  clock.
- The curve is a cubic ease-in-out. Its duration is 80–400 ms, scaled with the square root of the distance.
- A retarget keeps the velocity continuous.
- Intermediate samples ride the existing scroll pulls. The presented endpoint asks for one synchronization
  frame.
- A wheel or drag on the same scroller takes over from the glide.
- `scroll_to` jumps.
- When the range shrinks, the glide ends at the new end.
- With reduced motion on, `glide_to` jumps.
- These cases are covered: a re-entrant handler, an unmount, a late call on a handle whose window or
  scroller is gone, and Fork.
- Glide state survives a renderer recovery through `Accepted`.
- Replay respects logged draws that did not present.
- Evidence:
  - 20 tests pass plain and with `GUI_COLD_CHECK=1`.
  - `GLIDE-MEASURE display ticks: frames 5 bindings 0 ui_redraws 0`.
  - The seeded referee checks against an independent cubic Bézier.

## Look hardest at

- **Zero UI work per glide frame.** Check this on the real path, not only in the measure. Look for anything
  that still wakes the UI or runs layout during flight. Check that a steady page with no glide pays nothing.
- **Determinism and replay.**
  - Presentation times come from ADR-0040 `obs` lines and from `clock::script`.
  - A recorded glide replays the same offsets, plain and cold.
  - The cold check reads the committed offset (ADR-0032).
- **Ending a glide.**
  - Input on another scroller must not end it.
  - Input on the same scroller ends it where it is shown.
  - A retarget, a `scroll_to` and a content-end change during flight each give the offset that §3a describes.
- **The synchronization frame.** After the endpoint presents, the UI-visible offset (`ScrollHandle` reads,
  `on_scroll`) matches the shown offset. No stale value lingers, and nothing is reported twice.
- **Failure classes in docs/failure-classes.md.** Cover re-entry, disposal mid-flight, a panicking scroll
  handler, a late call, and two or nested scrollers.

## Rules

- **Read-only.** Do not edit source.
- **PoCs.** Put PoC tests in `crates/gui/tests/poc_gl_<tag>.rs` (or `crates/gui/src/compositor/tests.rs`-style
  in-crate only if unavoidable). Batch them into one file and delete it afterwards.
- **Cargo.** Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-GL-<cx|cl>`.
- **Tests.** Run only filtered tests, never a full suite. Run each one plain and with `GUI_COLD_CHECK=1`.
- **IMPORTANT findings.** Each one needs a code path and a PoC you actually ran. Without a run PoC, mark it
  PLAUSIBLE.
- **Report.**
  - Verdict: PASS or FAIL.
  - Per finding: severity (IMPORTANT or NIT), CONFIRMED or PLAUSIBLE, file:line, the failure scenario, and
    the PoC command with its output.
  - Keep it short.
