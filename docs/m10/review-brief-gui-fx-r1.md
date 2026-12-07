# Review brief: GUI-FX r1 (engine lane, round 1 of at most 3; this round hunts, later rounds only verify)

## What the task claims

The task covers issues 457 and 424. The engineer's report is the "r1" section of
docs/m10/handoff-gui-fx.md, and the research note is docs/research-2026-12-07-gui-fx.md.

- **457.** `ScrollHandle::scroll_to_smooth` runs a 250 ms ease-out on the presentation clock.
  - Active runs live in the per-window `WindowWork` (focus.rs), which Fork snapshots. There is no static.
  - app.rs samples the runs before layout.
  - A second smooth request retargets from the current offset.
  - A user scroll or an instant `scroll_to` takes over.
  - A content shrink clamps the destination.
  - Unmount or window close stops the run.
  - Reduced motion jumps.
  - The engine's own keyboard scrolls stay instant.
- **424.** `scale_x` and `scale_y` compose with uniform scale and rotation in the shared compositor affine.
  - Paint, hit testing and AccessKit bounds all use that one matrix. Before this change, the AccessKit bridge ignored scale and rotation.
  - The AccessKit delta resends only the transformed node.
  - The GPU matrix fingerprint covers both axes.
- **Evidence.**
  - 9 focused tests pass plain and with GUI_COLD_CHECK=1. All of them were red before the fix.
  - A seeded referee ran 192 steps over 8 seeds.
  - `AXIS_SCALE-MEASURE playback: setups 0 unmounts 0 bindings 0 measures 0 placements 0`.
  - The scoped check.sh passes.

## Files

GUI-FX files in crates/gui/src:
- access.rs, compositor/mod.rs, focus.rs
- gpu/{clips,frame,tests}.rs
- motion.rs, motion/referee.rs
- paint.rs, scene.rs, scroll.rs, style.rs, styled.rs, value.rs

GUI-FX edits inside files owned by GUI-INPUT-EVENTS, reviewed only at these lines:
- app.rs ~434 (close) and ~1230 (frame sampling)
- interact.rs ~7591-7592
- interact/shown.rs ~272
- testing/motion_check.rs:151

GUI-INPUT-EVENTS is editing app.rs, interact*, events.rs, element.rs, window*, testing*, input_log.rs and the
layout writers at the same time. Those changes are not part of this review.

## Look hardest at

- Determinism and replay:
  - every time source goes through gui::clock and the presentation timestamp;
  - a Fork mid-flight snapshots and restores the run;
  - a cold rebuild matches each animation step.
- Failure classes (docs/failure-classes.md) in the smooth-scroll path:
  - re-entry (`scroll_to_smooth` called from a scroll handler);
  - disposal mid-flight;
  - a panicking handler;
  - a late call on a dropped or closed window's handle;
  - two scrollers;
  - a nested scroller.
- Hit testing and AccessKit:
  - check them under non-uniform scale combined with rotation and nested transforms;
  - check that a transform change resends nothing else.
- Performance:
  - the frame hook does no work when no run is active;
  - there are no per-frame allocations in a steady frame.

## Rules

- **Read-only.** Do not edit source.
- **PoC tests.** Put them in `crates/gui/tests/poc_fx_<tag>.rs` and delete them after.
- **Cargo.** Prefix every cargo command with `SHADCN_RS_AGENT=REVIEW-FX-<cx|cl>`.
- **Test scope.** Run filtered tests only, never a full suite. Run each plain and with GUI_COLD_CHECK=1.
- **IMPORTANT findings.** Each needs a code path and a PoC you actually ran. Without a run PoC, mark it PLAUSIBLE.
- **Report.**
  - Verdict PASS or FAIL.
  - For each finding: severity (IMPORTANT, NIT), CONFIRMED or PLAUSIBLE, file:line, failure scenario, and the PoC command with its output.
  - Keep it short.
