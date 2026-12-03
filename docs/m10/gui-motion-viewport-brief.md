# GUI-MOTION-VIEWPORT: the navigation-menu viewport's projected frame equals its UI frame (engine lane, 2026-12-03)

**Why.** DOCS-REACT switched the navigation-menu demo to the shared viewport, as React's menu does. The motion
gate (`cargo test -p shadcn --example docs motion_check`, default since GUI-MOTION-END) now fails, plain and cold:

- NavigationMenu enter, seed 17, at 500 ms: `previous-commit-ui` differs on 8,391 pixels in x49..393 y147..290
  (the open panel), max channel delta 90. Evidence:
  `target/motion-check/navigation-menu-enter-17-500000000-previous-commit-ui.png`.
- The check (`crates/gui/src/app.rs` ~2845) compares the compositor's projected frame with the next UI commit at the
  same time, when the UI's structure, paint epoch and poses did not change. So the compositor shows one image and the
  next UI commit shows another, with nothing in between: a visible jump (the class GUI-MOTION-END closed for
  transforms; D188). The panel looks identical at a glance, which suggests a sub-pixel shift of the panel content
  (text and borders), e.g. the viewport's size or position motion resting on a different pixel grid from its flight.
- Issue row: `docs/issues.tsv` "NavigationMenu enter seed 17" (filed POST-RELEASE; this task supersedes that).

**Goal.** Find the state transition that makes projection and UI disagree, and fix it where the invariant is owned
(compositor projection vs paint of a size/position or clip motion on the shared viewport). A motion's frames, its
last frame and its first resting frame must agree byte for byte, as D188 holds for transforms.

## Deliver
1. **Research.** Read `docs/research-2026-12-03-gui-motion-end.md`, ADR / D188 and
   `docs/m10/gui-motion-end-grid-decision.md` first; they cover the transform case. Peer research only if the
   size/clip case needs a rule they don't give (refx, two peers at most). Note in `docs/research-2026-12-03-gui-motion-viewport.md`.
2. **Red test first** in `crates/gui/tests/motion_check.rs` (or `presence_exit.rs`): a minimal gui-only fixture with
   the same motion kind as the shared viewport (size and/or clip, fractional positions), failing plain and cold.
   Add the class to `docs/failure-classes.md` if it's not covered.
3. **Generator.** Extend the seeded motion generator with this motion kind; show a broken variant is caught.
4. **The fix** in gui. If the cause is in `crates/primitives` or `crates/shadcn/src/navigation_menu.rs`, ask the
   orchestrator before editing.
5. The docs motion gate passes plain and cold, including navigation-menu with the shared viewport. Vega
   navigation-menu demos hold their floors (`VERDICT_PORT=5640`).

**Lane: engine, cap 3.** Codex + Claude review; round 1 hunts, later rounds verify. Claims: `crates/gui/src`,
`crates/gui/tests/motion_check.rs`, `crates/gui/tests/presence_exit.rs`, `docs/failure-classes.md`, this brief and
the research note. GUI-PRESET's files (`value.rs`, `value/`, `layout/binding.rs`, `styled.rs`) are under review: don't
edit them. Keep the tree compiling. Test narrowly (D106). Don't commit.

## Round 1 engineering results

The previous navigation-menu commit still carried the panel's zoom matrix when its sample reached identity. The GPU drew glyph outlines and paths through that matrix. The next UI commit removed the matrix and drew the same geometry with atlas glyphs and quads. GPU matrix composition now maps an exactly identity result to the ordinary raster path. The component, motion evaluator and endpoint recordings required no edits. See [the research note](../research-2026-12-03-gui-motion-viewport.md).

Failure class 31 maps to `clipped_viewport_nested_zoom_retires_continuously`. With the original renderer it failed plain and cold at the outer zoom's 100 ms deadline. The real menu failed at 500 ms. The regression compares the projected frame with a UI commit at both 100 and 300 ms, byte for byte with the scenario's glyph resources. The seeded presence generator now includes a clipped fractional child with text and an independently timed zoom. The original renderer failed its seed 17 at 149,999,999 ns. Both checks exercise the real GPU.

Local verification passed in plain and `GUI_COLD_CHECK=1` modes for all 10 docs motion tests (including the full gallery walk), all 11 GUI motion tests and the four-seed presence generator. All 10 GPU clip unit tests, focused Clippy with `-D warnings`, and formatting of the three changed Rust files passed.

Vega navigation-menu held its 100/100 floor on port 5640. The mapped React example and the toolkit demo both measured 307 × 14, with 0.0% difference under the verdict tolerance.

## Round 2

Round 1 failed both class 26 regression tests, plain and with `GUI_COLD_CHECK=1`. At the 180 ms transform deadline, `whole_turn_deadline` differed on 718 pixels and `near_unit_scale_deadline` on 714. Both tests compared the previous commit's projection with the next UI commit and a fresh mount at the destination. The two resting images agreed in every byte. The generator now draws whole turns and near-unit scales alongside fractional translations and ordinary transforms. It also caught round 1 at seed 17, frame 149,999,999 ns.

Paint, motion and scene transforms now share the existing paint tolerance through `style::paints_as_identity`. A retained group at visual identity produces the exact identity matrix before sine, cosine or pivot arithmetic. GPU composition therefore selects the same glyph and quad routes as resting paint, including when a parent or child still carries a transform.

All 13 GUI motion scenarios, all 10 docs motion tests (including the full gallery walk) and the four-seed presence generator passed plain and cold. All 10 GPU clip tests, focused Clippy and formatting checks passed. Vega navigation-menu scored 100/100 on port 5640, with 0.0% difference under the verdict tolerance. The run began at a one-minute load of 6.82 on 10 CPUs.

An additional motion unit-test run reproduced the previously filed alpha overshoot at seed 5, step 28, on both the pre-round binary and the round-2 binary. The other 14 tests passed. [Existing POST-RELEASE issue](../issues.tsv#L270)
