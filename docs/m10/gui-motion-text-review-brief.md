# GUI-MOTION-TEXT review brief (engine lane: Codex + Claude, independent, round 1 hunts)

**Task.** Read `docs/m10/gui-motion-text-brief.md` (with the engineer's "Round 1 engineering results") and
`docs/research-2026-12-03-gui-motion-text.md`. Background: GUI-MOTION-VIEWPORT (commit 7055aba8, class 31,
`style::paints_as_identity`), GUI-MOTION-END (D188), `docs/research-2026-12-03-gui-motion-viewport.md`.

**The claim.** Playback inverted the easing cubic in f32. That rounding changed the sampled scale or rotation enough
for transformed glyph coverage to differ from the declared scene by up to six channel levels. Playback now solves the
cubic in f64 and rounds the ordinate to f32 once; the declaration keeps its own De Casteljau evaluator and the
two-level pixel threshold is unchanged. Class 26 covers it.

**Scope.** The uncommitted changes in `crates/gui/src/motion.rs`, `crates/gui/tests/motion_check.rs`,
`crates/gui/tests/presence_exit.rs`. Out of scope: crates/shadcn, crates/chatcn, issue 270 (seed 5 step 28 alpha
overshoot, filed).

**Rules.** Read-only. Repros go in a new `crates/gui/tests/repro_mtext_<tag>.rs`, deleted before you report. No
stash, restore, reset, clean, `checkout --`, branches, worktrees, /tmp or another target dir. Narrow tests, plain and
with `GUI_COLD_CHECK=1`.

**Report IMPORTANT findings only**, each with a code path and a repro you ran. Probe:
1. **Root cause or a narrower gap?** Is f32 inversion really the state that differs, or does the fix only shrink a
   difference that the referee's threshold now hides? Scan other times (1 ms over the whole flight), other easings
   (steep cubic-beziers, springs if they share the path), longer durations, large zoom ranges and big text where a
   small parameter error moves more ink. Does any mid-flight frame still fail declared-projection?
2. **One judgement.** Do playback and the declaration still compute the progress independently, so the referee can
   catch a real playback bug? Show that a broken variant (old f32 path, or a deliberately offset progress) fails the
   fixtures and the generator.
3. **Determinism.** The f64 solve then f32 rounding: same result across runs and between the UI and compositor
   threads; no platform-dependent math (fused multiply-add, `powf`) that could make replay differ.
4. **Generator.** Does the seeded case put text under single moving zoom, rotate and fractional translate and check
   interior samples and retirement? Is seed 17 / 35 ms red on the old code?
5. **Callers.** Every other caller of the changed sampler (transitions on opacity, colour, layout values, scroll):
   does any output change, and does any end value differ at the deadline (class 31)? Docs motion tests hold.

**Verdict:** PASS, or findings. Codex writes `docs/m10/gui-motion-text-review-codex.md`. Claude reports in its
final message.
