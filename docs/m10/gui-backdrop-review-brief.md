# GUI-BACKDROP r1 review brief (engine lane: Codex + Claude, independent; round 1 hunts)

**Task.** See `docs/m10/gui-backdrop-brief.md`. In the sample app, a modal's dimmed, blurred backdrop reappeared for
2–5 frames after its exit ended, and its blur popped in at the end of the open instead of fading. Popups without a
scrim (dropdown, context menu) showed the same ghost after close on compositor-only frames.

**Scope.** The uncommitted gui diff:
- `crates/gui/src/{motion.rs, compositor/tests.rs, gpu/chunks.rs, gpu/frame.rs, gpu/read.rs, gpu/shaders.wgsl, gpu/tests.rs}`;
- `crates/gui/tests/presence_exit.rs`;
- the research note `docs/research-2026-12-02-gui-backdrop.md`;
- the issues GUI-BACKDROP filed in `docs/issues.tsv` (tail).

Other tasks have unrelated uncommitted work in the tree: `crates/shadcn/src` (STY-FRAME), `crates/shadcn/examples`
(APP-DOCS) and `crates/chatcn` (another session). They are out of scope. A workspace gate that fails on those paths
is not a finding against this task.

**Rules**
- Read-only.
- No shell rewrites. No stash, restore, reset, clean, branch, worktree, /tmp or other target dir.
- Put a repro test in a new file `crates/gui/tests/repro_<tag>.rs`, and delete it before you report.
- Narrow tests only: the gui tests this touches, plain and with `GUI_COLD_CHECK=1`.

**Report IMPORTANT findings only.** Each needs a code path and a repro you ran; otherwise mark it PLAUSIBLE. Probe:

1. **Root cause.** Does the fix address the stated cause: a retained child's exit progress fell back to opacity 1 on
   UI and compositor frames? Can a ghost still appear with:
   - a re-open during the exit;
   - two stacked modals;
   - a popup inside a modal;
   - a window resize mid-exit;
   - a compositor frame drawn exactly at the exit deadline?
2. **The blur at group opacity.** The backdrop and its same-shape tint now draw once at group opacity. Is that equal
   to Chrome's result (backdrop-filter inside an opacity group) for these scrims? Check light and dark, and an
   opacity of 0 or 1 at the ends. The engineer limited the fix to that shape and filed groups with other overlapping
   content as an issue. Is that limit stated honestly, and does any current shadcn overlay fall outside it?
3. **Referees and tests.**
   - Do the red tests fail without the fix (class 28)?
   - Do they read real output (pixels or the drawn frame) and compute independently (class 11)?
   - Did the seeded presence generator gain compositor-only frames?
   - The engineer filed a motion seed-5 oracle failure. Is it pre-existing, and does it hide a defect in this
     change?
4. **Classes 3, 9, 12 and 13.** Is the exit work cancelled exactly once? Does a check or a cold frame touch live
   compositor state? Is anything retained per frame without a bound?
5. **The shader and GPU changes.** Do they change the output of any non-overlay page? Run
   `VERDICT_PORT=5330 crates/shadcn/verdict/run.sh --style vega dialog sheet dropdown-menu card` and compare it with
   `baseline/vega.tsv`.

**Verdict:** PASS, or a list of findings. The Codex reviewer writes to `docs/m10/gui-backdrop-review-codex.md`; the
Claude reviewer writes to `docs/m10/gui-backdrop-review-claude.md`.
