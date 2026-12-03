# GUI-MOTION-VIEWPORT review brief (engine lane: Codex + Claude, independent, round 1 hunts)

**Task.** Read `docs/m10/gui-motion-viewport-brief.md` (with the engineer's results) and
`docs/research-2026-12-03-gui-motion-viewport.md`. Background: GUI-MOTION-END (D188, commit 41894cb1),
`docs/research-2026-12-03-gui-motion-end.md`.

**The claim.** GPU compose classified a retained identity matrix as "transformed", so a node whose nested
transforms had retired still drew through the path/curve rasterizer instead of the resting quad/atlas path. The
projected deadline frame and the next UI commit then picked different primitives and differed by sub-pixel ink
(navigation-menu enter, seed 17, 500 ms). The fix is a one-line change in `crates/gui/src/gpu/clips.rs`. New failure
class 31 in `docs/failure-classes.md`.

**Scope.** The uncommitted changes in `crates/gui/src/gpu/clips.rs`, `crates/gui/tests/motion_check.rs`,
`crates/gui/tests/presence_exit.rs`, class 31 in `docs/failure-classes.md`. Out of scope: GUI-PRESET files
(value.rs, value/, styled.rs, layout/binding.rs), crates/shadcn, crates/chatcn.

**Rules.** Read-only. Repros go in a new `crates/gui/tests/repro_viewport_<tag>.rs`, deleted before you report. No
stash, restore, reset, clean, `checkout --`, branches, worktrees, /tmp or another target dir. Narrow tests, plain and
with `GUI_COLD_CHECK=1`.

**Report IMPORTANT findings only**, each with a code path and a repro you ran. Probe:
1. **Is "identity" decided right?** Exact identity vs near-identity (a float residue of 1e-7 after retire), a pure
   integer translation, a fractional translation, a 1× scale with a non-zero pivot, a negative-zero term. Does any
   of these now take the quad path while it should draw transformed (or the reverse), giving a wrong frame or a
   jump at the deadline?
2. **Both directions.** Enter and exit, a reversal mid-flight, and nested transforms retiring in either order.
   The deadline frame and the next UI commit agree byte for byte; a cold mount agrees too.
3. **Clips.** A clipped subtree (rounded clip, scroll clip) under a retired identity transform: same edges in
   projection and UI.
4. **Generator.** Does the generated case really draw nested transforms that retire independently, and does a
   broken variant (the old classification) fail it? Confirm.
5. **Scope of the change.** Any caller of the changed classification outside motion (static transforms, text
   rasterization, hit testing) whose output changes? Vega pages with transforms hold their floors.

**Verdict:** PASS, or findings. Codex writes `docs/m10/gui-motion-viewport-review-codex.md`. Claude reports in its
final message.
