# GUI-MOTION-TEXT: text under a moving transform draws the same in projection and in the declared scene (engine lane, 2026-12-03)

**Why.** Found by the Claude reviewer in GUI-MOTION-VIEWPORT round 1 (issue 352 in `docs/issues.tsv`; that row was
closed by mistake with another issue's note, this task owns it). Mid-flight frames of text under a single moving
transform fail the motion referee's `declared-projection` check:

- a rounded 60.5 px panel at (8.49, 8.25) with text "Abc" and `Animation::enter().zoom(0.9)` over 300 ms fails
  `check_motion_tick` at exactly 49 ms and 147 ms (1 ms scan);
- `.transition(TRANSFORM).rotate` 0 → 360 over 150 ms fails at 35, 68 and 99 ms;
- without the text both pass. Plain and with `GUI_COLD_CHECK=1`.

On those frames the composed matrix is not identity, so the compositor's projected frame and the declared scene
disagree on glyphs drawn through a matrix. A visible difference mid-motion is a glitch the user asked us to remove
(MOTION-CHECK, GUI-MOTION-END, GUI-MOTION-VIEWPORT).

**Goal.** Find the state that differs between the compositor's projected frame and the declared scene for glyphs
under a non-identity matrix (sampling time, glyph raster path, subpixel offset, atlas vs outline, rounding of the
matrix), and make both draw from one judgement, as GUI-MOTION-VIEWPORT did for identity (`style::paints_as_identity`).

## Deliver
1. **Research.** Read `docs/research-2026-12-03-gui-motion-viewport.md` and `docs/research-2026-12-03-gui-motion-end.md`
   first, plus D188. Peer research only if the glyph-under-matrix rule needs it (refx, two peers at most, e.g. how
   Chromium/Skia or WebRender rasterize glyphs under an animated transform and keep the compositor and main frame
   consistent). Note: `docs/research-2026-12-03-gui-motion-text.md`.
2. **Red tests first** in `crates/gui/tests/motion_check.rs`: the zoom and rotate fixtures above, failing plain and
   cold. Add a failure class to `docs/failure-classes.md` if 26/31 don't cover it.
3. **Generator.** Extend the seeded presence/motion generator so it puts text under single moving transforms (zoom,
   rotate, fractional translate) and checks mid-flight frames; show the current code fails it.
4. **The fix** in gui.
5. Docs motion gate plain and cold, gui motion tests, generator, GPU clip tests; vega pages with animated text hold
   their floors (`VERDICT_PORT=5650`, only if the 1-minute load is below the CPU count).

**Lane: engine, cap 3.** Codex + Claude review; round 1 hunts, later rounds verify. Claims: `crates/gui/src/compositor`,
`crates/gui/src/paint.rs`, `crates/gui/src/motion.rs`, `crates/gui/src/motion`, `crates/gui/src/gpu`,
`crates/gui/src/scene.rs`, `crates/gui/src/style.rs`, `crates/gui/src/text`, `crates/gui/src/app.rs`,
`crates/gui/tests/motion_check.rs`, `crates/gui/tests/presence_exit.rs`, `docs/failure-classes.md`, this brief and the
research note. Keep the tree compiling. Test narrowly (D106). Don't run `score.py --measure` unless asked. Don't commit.

## Round 1 engineering results

The motion sampler rounded its cubic inversion in single precision. That rounding changed the sampled scale or rotation enough for transformed glyph coverage to differ by up to six channel levels in the two fixtures. Playback now evaluates the cubic in double precision and rounds the ordinate to `f32` once. The declaration keeps its independent De Casteljau evaluator. The two-level pixel threshold still applies. [Research and code paths](../research-2026-12-03-gui-motion-text.md)

Failure class 26 is covered by `moving_text_zoom` and `moving_text_rotation`. Both failed on the original engine plain and cold, at 49 ms and 35 ms respectively. Both now pass at all five requested times. The presence generator also failed on the original engine at seed 17, 35 ms. Its single-panel sequence checks rotation, zoom and fractional translation through multiple interior samples and retirement.

All 15 GUI motion scenarios and the four-seed presence generator passed plain and cold. All 10 GPU clip tests, focused Clippy with warnings denied, and formatting checks passed. The motion unit suite passed 14 of 15. The remaining case reproduced the existing seed 5, step 28 alpha overshoot, with exactly the filed values of 1.0 and 1.0588634. [Existing issue](../issues.tsv#L270)

All 10 docs motion tests passed plain and cold, including the full gallery walk. Both runs used the same compiled docs test binary. The light Vega verdict on port 5650 scored 100/100 across 17 demos from alert-dialog, dialog, drawer, dropdown-menu, hover-card, navigation-menu, popover, sheet, sonner and tooltip. All held their committed floors. The run began at a one-minute load of 9.61 on 10 CPUs.

## Round 2 engineering results

On round 1, the ten-turn `stationary_midpoint` fixture failed at 1 s and the extended presence generator failed at seed 17, 528 ms. Both failed the declared-projection comparison plain and cold. A direct progress comparison also failed at input 0.5, with binary32 encodings 1056964503 in playback and 1056964512 in the referee.

Both implementations now follow the documented binary64 Bernstein evaluation and bisection order. The first exact abscissa match selects its parameter, which gives the analytic result of 0.5 at the stationary midpoint. The referee computes this from the declaration in its own code. The seeded bitwise test checks endpoints, midpoint and adjacent inputs, and random control points and times. The GPU generator draws the order of stationary, steep and random curves, rotates by 100–163 turns per transition, and samples each midpoint and retirement. [Inversion rule](../research-2026-12-03-gui-motion-text.md#round-2-inversion-rule)

All 16 motion scenarios, 22 presence tests and 10 docs motion tests passed plain and cold, including the full gallery walk. Focused Clippy and formatting passed. The motion unit suite passed 15 of 16, including the new bitwise test. The one failure reproduced the previously filed alpha overshoot with the same seed, step and values as round 1. [Existing issue](../issues.tsv#L270)
