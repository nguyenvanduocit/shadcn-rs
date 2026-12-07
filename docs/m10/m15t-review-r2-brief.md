# M15 timing review, round 2 of 3

Read /tmp/m10/m15t-review-brief.md for the rules, which are unchanged. It is STRICTLY READ-ONLY. Other agents are editing value.rs, layout/ (binding, row, leaf, engine), and test files for V2 (seeded.rs, reactive/tests.rs, the stress example), so ignore churn in those.

Round 1 had two reviews, both FAIL:
- Codex: 7 important findings.
- Opus: 2 important findings plus nits.

The implementer then fixed 11 items:
1. **Resize.** `Resize` is restored and the surface is configured to the window size at once. The last frame draws in the corner and the rest is filled with the root background. Virtual surface strict mode was added.
2. **Failed blit.** A failed blit leaves the present owed: `dirty` is kept and the next vblank retries without spinning.
3. **Lost vs Outdated.** `Lost` remakes the surface and `Outdated` reconfigures.
4. **Vsync sample.** It times only the successful acquire.
5. **Choosing a vblank.** One function, `aim`, picks the vblank for both the frame and `serve`'s grant. A frame that presented nothing and acquired nothing does not reserve its vblank.
6. **Overlays.** An overlay's content generation is bumped by content comparison, and a present happens only when it changes.
7. **Wayland.** Frame callbacks are vsync samples: the shortest of the last 8 gaps sets the interval when it is off by more than 3%. After 8 frames that present nothing, one present is forced to get a callback, then the thread sleeps.
8. **`input_otp`.** `fake_caret` shows only while the window is active and restarts on refocus.
9. **`follow_caret`.** It compares `edit::ShownMark` revisions and counts activations.
10. **Tests.** A `retold` helper with a test was added, and the `instance()` doc was fixed.
11. **ADRs.** 0011, 0015 and 0016 were updated.

Files changed:
- crates/gui/src/{compositor/thread.rs, compositor/mod.rs, gpu/mod.rs, gpu/frame.rs, gpu/tests.rs, clock.rs, paint.rs, edit.rs, window.rs, motion.rs, app.rs, text/tests.rs}
- crates/shadcn/src/input_otp.rs and crates/shadcn/tests/caret_blink.rs
- docs/adr/0011, 0015, 0016

Use `git diff` (base is HEAD acffa19).

## This round
1. Check that each round-1 finding is resolved correctly. Pay special attention to:
   - the resize corner-draw on Metal, Vulkan and Wayland, and whether the scroll path draws at the right size;
   - the pending-present retry, which must not loop on a minimized or occluded window;
   - the Wayland forced present every 8 frames: is that a busy wake for a hidden window?
   - the `aim` invariants.
2. Look for NEW important problems the fixes introduced.
3. Check the ADR text against the code.

Do not re-raise resolved items. Final: PASS or FAIL, then findings with file:line and a failure scenario. Be concise.
