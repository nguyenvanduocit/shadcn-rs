# GUI-MOTION-END review brief (engine lane: Codex + Claude, independent)

**Task.** `docs/m10/gui-motion-end-brief.md`, including its verification record, and the research note
`docs/research-2026-12-03-gui-motion-end.md`. The engineer's own review passes are not recorded as files. This is
the first independent round, so it hunts.

**Scope.** The uncommitted changes in:
- `crates/gui/src/{compositor/mod.rs, effects.rs, gpu/frame.rs, layout/place.rs, motion.rs, motion/referee.rs, paint.rs}`;
- `crates/gui/tests/{motion_check.rs, presence_exit.rs}`;
- `crates/shadcn/examples/docs/motion_check.rs`;
- `tools/check.sh`.

Out of scope:
- `crates/shadcn/src` (style tasks), together with the public API snapshot drift those tasks cause;
- the rest of `examples/docs` (APP-DOCS);
- `crates/chatcn`.

**Rules.**
- Read-only. Put repros in a new `crates/gui/tests/repro_<tag>.rs` and delete it before you report.
- No stash, restore, reset, clean, `checkout --`, branches, worktrees, `/tmp`, or another target dir.
- Run narrow tests, plain and with `GUI_COLD_CHECK=1`. Use `VERDICT_PORT=5610` (Codex) or `5620` (Claude).

**Report IMPORTANT findings only**, each with a code path and a repro you ran; otherwise mark it PLAUSIBLE. Probe:
1. **The snap rule.** The engineer records the snapped resting geometry and moves it as a unit. Check that:
   - the last frame of a motion equals the first resting frame;
   - a resting cold mount does not depend on history;
   - a retarget mid-motion, a re-entry during exit, and a nested transform (a popup inside a moving dialog) stay
     consistent;
   - rotation and non-integer scale are excluded the way the research says.
2. **The effect region.** The extent is carried while entering the viewport and clipped at consumption. Check:
   - shadows at the viewport edge;
   - texture allocation bounds (the 1536² case) and texture reuse;
   - class 13: nothing is retained per frame without a bound.
3. **The gate.**
   - Default `tools/check.sh` runs the bounded motion subset. Check its wall time and its coverage (overlay pages,
     Sonner, a hover page).
   - Exemptions are gone, or no longer stop a page's walk.
   - Each of the four pinned reds fails on the parent commit's code and passes now.
4. **No regression at rest.**
   - The vega verdict on dialog, alert-dialog, sheet, drawer, sonner, popover, dropdown-menu, card, button and input
     equals `baseline/vega.tsv`.
   - Resting pages don't move by a pixel.

**Verdict:** PASS, or a list of findings. Codex writes `docs/m10/gui-motion-end-review-codex.md`. Claude reports in its
final message.
