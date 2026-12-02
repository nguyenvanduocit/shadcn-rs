# MOTION-CHECK round 1 — Claude review (saved by the orchestrator)

**Verdict: FAIL, one IMPORTANT finding (class 11, architectural).**

## IMPORTANT 1 — the gallery referee shares the path it judges; invariant 3 does not check the curve

- `app.rs:1421` `check_frame` builds cold layout from `motion.clone()` (live records) and paints with the live painter.
- `app.rs:2750` `check_motion_tick` overwrites cold transforms/opacities with `compositor::moving_at`, the function the
  compositor uses (`compositor/compose.rs:138`). `moving_at` → `Curves::at` → `progress()` (`motion.rs:1627`); the UI
  sample uses the same `progress()` (`motion.rs:1404`), where the GUI-BACKDROP ghost and 150 ms menu flash lived.
- `testing/motion_check.rs:56-64`: "pop" = shown equals pose; `:85-94` excuse a flash when the pose flashes too.
- With the GUI-BACKDROP fix reverted, live and pose sample the same wrong opacity, the frame is not at rest, so
  nothing fires. The class-28 demos (gpu/tests.rs, motion.rs, scrim) feed `MotionCheck::frame` a hand-built reference;
  they don't go through `check_motion_tick`. Only the Sonner hover is caught with an independent reference.

Repro (`crates/gui/tests/repro_mc_claude.rs`, deleted), plain and cold, identical:
- shared pose: a 0.05 → 1.0 → gone menu flash passes `[(133,Ok),(150,Ok),(167,Ok)]`; with an independent pose it fails.
- opacity 0 → 0.05 → 0.1 → 0.9 → 0.92 → 0.4 (jump, reversal) passes every tick.
- end to end: an 80×48 scene with a fractional box zooming in over 200 ms fails at 200 ms `previous-commit-ui` (edge
  128 → 255 in 1 ns). Register `clock::after(200ms)` (a caret blink or toast timer) and every tick passes: a timer due
  on the tick makes `between` false (`!animating && last_due_by(at).is_none()`), invariant 4 is skipped, and 1–3 accept
  the jump.

Fix: the pose must be independent — evaluate the declared `Animation` analytically (not via `Curves::at`/`progress`),
or check per-property continuity and monotonicity over sampled values (opacity, offset, scale, blur) against the easing's
maximum slope. Then show each of the four reverted fixes red through `check_motion_tick` itself.

## PLAUSIBLE
- Invariant 4 is stated correctly for the five reds (no input, only motion changed). Dialog, alert-dialog and probably
  Sonner share one engine cause: an animated node paints edges unsnapped, the still paint after the deadline snaps them,
  so the deadline frame pops. Filed as the shared cause of rows 283–285. Drawer and sheet look separate and faint.
- A skipped fork in `check_motion_tick` becomes a false "cold-rebuild" red.

## NIT
- `sample_times` silently drops samples around a deadline later than the tick window.
- `examples/docs/motion_check.rs` is `#![cfg(debug_assertions)]`: `--release` runs zero checks silently.
- `check.sh --motion` default-on switch is not written down.
- `motion_capture` stays set if `settle` errors.

## Probed
Classes 11, 12, 13, 20, 28; determinism (dialog page twice plain, once cold: same verdict and PNG hash);
`--test motion_check` 3/3, `--test presence_exit` 22/22, plain and cold.
