# GUI-BACKDROP round 1 Codex review

## IMPORTANT — A delayed, zero-duration scrim stays opaque after its deadline

Close a `show` row containing a black scrim over white. Give the scrim `duration_ms(0.)` and `Animation::exit().fade(0.).delay(0.025)`, and give a sibling a 200 ms exit. At 25 ms the scrim should switch to its transparent endpoint while the sibling finishes. The actual compositor pixel at (20, 20) remained black at 0, 25 and 80 ms. A UI frame at 80 ms also drew black. The four red-channel values were `[0, 0, 0, 0]` against `[0, 255, 255, 255]` in both ordinary and cold runs of `cargo test -p gui --test repro_backdrop_codex`. The temporary test was removed after both runs.

`MotionStyle::exit_end` includes the delay, so `component::presence::leave_style` installs this finite exit. In `motion.rs`, `Playing::ended` immediately considers zero duration finished, so `Motion::sample` omits the compositor curve. On the UI path `progress` returns at its duration guard before reaching the new retained-terminal branch. Both the deadline check and the sampler need to agree on the instantaneous step at the end of the delay. Extend the generator with this timing and a longer sibling, sampling before, at and after the step.

## Verification

- With the temporary debug comparison switch `GUI_MENU_COMPARE_OLD=1`, the same popup assertion failed at exactly 100 ms and the GPU stripe assertion failed on frame 1 (red 0, expected 65.25 at opacity 0.68236). Both assertions passed with the fixes active.
- All 20 presence tests and the three new motion, compositor and GPU unit tests passed plain and cold. The presence generator samples compositor-only frames and checks actual pixels against an independent expected fade. Its stage oracle covers disposal and revival. The production change adds a flag per playing animation and replaces two paint segments with one. It introduces no per-frame accumulation or new cancellation path.
- A second pixel repro passed plain and cold with stacked scrims, a nested popup, resize during exit, and reopening before the upper scrim retired. It checked the resized area and the former popup location at the exit deadline.
- For full-window scrims the filter and same-shape solid tint share one draw, with group opacity multiplying their combined source. Black tint over white and white tint over black both matched the analytic pixel within one level at opacity 0, 0.5 and 1. The stripe test covers the blur contribution. The shared shadcn dialog overlay has this shape. The research note and filed issue identify the separate limitation for isolated groups with additional overlapping content.
- The specified Vega verdict on port 5330 matched all seven rows of `baseline/vega.tsv`: card 99.5, every dialog, dropdown-menu and sheet demo 100.0. These screenshots cover the resting demos. The animated opacity checks above use the analytic group blend as their reference.
- The filed motion seed 5 failed at step 28 with alpha 1.0 versus 1.0588634. The test exercises the unchanged transition and easing code directly. Neither retained-exit sampling nor backdrop rendering participates.

## Round 2

**FIXED.** The recreated round 1 repro passed plain and with `GUI_COLD_CHECK=1`. With the 200 ms sibling retaining the row, compositor pixel (20, 20) was black at close and one nanosecond before 25 ms, then white at exactly 25 ms and at 80 ms. The UI frame at 80 ms also showed white. Seeds 73 and 997 in the presence generator exercise the delayed step at 24, 25 and 26 ms. The temporary repro was removed.
