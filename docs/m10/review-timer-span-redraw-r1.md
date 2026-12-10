You are an independent code reviewer. Repo: /Users/firegroup/projects/shadcn-rs, a Rust GPU GUI library (crates gui ← primitives ← shadcn). You review the uncommitted working tree. Read AGENTS.md first.

READ-ONLY, except repro tests.
- You may add a temporary repro inside crates/gui/src/profile/wire/turn_tests.rs in a marked block `// REVIEW-REPRO <tag> BEGIN ... END`, or as a new file `crates/gui/tests/poc_tsr_<you>.rs` (<you> = codex or claude). Remove it when done.
- No git writes.
- Prefix every cargo command with SHADCN_RS_AGENT=REVIEW-TSR-<you>.
- No /tmp. No full suites.
- Other agents are editing clip, text, canvas and layout right now. Ignore their diffs.

EVIDENCE. Every IMPORTANT finding needs:
1. the code path (file:line);
2. a repro test, in full;
3. its run output, pasted.
Without a run repro, a finding is at most PLAUSIBLE.

SCOPE. Task TIMER-SPAN-REDRAW. Decision D337, split from TIMER-SPAN (committed 314d0ef2, D334 R1+R2). The design rule is TIMER-SPAN's D1: frame-pending is per window and level-triggered (docs/m10/review-timer-span-r1-findings.md).
- Issue 943 (docs/issues.tsv) is the bug this task fixes. A redraw that only app.rs knows about (rehover, held scroll, motion) never told the profiler that a frame was due. A turn that drained a 75 ms timer inside a rehover hover callback then published a commit-0 record, and the next frame's jank class was wrong.
- The Codex repro is in docs/m10/review-timer-span-r2-codex.md.

IMPORTANT is a real bug inside that scope:
- a lost record, a double-counted record or a misdated record;
- a frame due that is never cleared (a steady-frame wake or a timed op at idle);
- a redraw source still invisible to the profiler;
- a change in what the app draws or when, caused by the fix. See the `draw_frame` change below. The profile must never change engine behaviour, and an app.rs scheduling change needs its own justification.
- a panic, re-entry or disposal path that corrupts the pending state;
- a referee that reads wire.rs.

Problems outside the scope are OUT-OF-SCOPE, one line each. Minor ones are NIT. The verdict is PASS when there is no IMPORTANT finding.

Engineer's claims (all changes are in crates/gui/src/app.rs, plus tests in profile/wire/turn_tests.rs):
1. **The call.** `turn_with`, which every pipeline turn goes through, ends with one `tell_frame_due()`. That calls `profile::wire::frame_requested()` when `self.dirty || self.animating`, before the turn is resolved. These all set `dirty`: rehover, pulls taken in, a press at a held scroll edge, and refresh. A UI-run motion sets `animating`.
2. **Second source.** A redraw that comes only from the engine's own state (a hover boundary or a press) is now kept as `dirty |= out.redraw` in `input_on`.
3. **Behaviour change.** `draw_frame` now clears `dirty` at its start. Before, `dirty` stayed set after a frame until `idle()` took it. Side effect: the live loop no longer draws an extra frame after an idle rehover.
4. **Not covered.** Resize is excluded because the platform grants that frame. The end of a compositor-run motion is excluded because it would need a clock read.
5. **Tests.** Three tests were red before the fix and are green after: the Codex rehover repro, a hover-only input redraw, and motion. A class-1 panic-in-hover test passes. The generator gained a `Rehover` step: 64×32 agree and the broken variant disagrees. Commenting out the call or dropping the draw-time clear turns them red.
6. **Measures.** FIELD-OBS-MEASURE steady idle is 0/0/0 and bindings are unchanged. The filtered `profile::` (173) and `timer_span_` (22) tests pass plain and cold.

Look for:
- Claim 3. Can clearing `dirty` at draw start drop a needed frame? For example, `dirty` set during the draw by a callback, an effect or a re-entrant turn, or set by a second window. Does any test or scenario rely on the extra frame? Run the filtered scenario tests that cover rehover and idle, if any.
- Claim 2. Does `dirty |= out.redraw` add frames that were not drawn before (a steady-frame redraw, class 13)? Check the input paths that return `redraw` but were deliberately not drawn.
- Claim 4. Is a compositor-run motion end a lost frame-due in practice? Give a repro, or say why not.
- Held scroll is covered only by sharing the `dirty` path. Is that true (file:line)?
- A two-window case: window B's redraw caused inside window A's turn. Is it marked for B, not for A?

You may run the filtered `profile::wire` and `timer_span_` tests plain and with GUI_COLD_CHECK=1, the FIELD-OBS-MEASURE (`cargo test -p gui --release --test field_obs_measure -- --ignored --nocapture --test-threads=1`), and your repro.

Final answer: verdict PASS or FAIL, then findings ranked important / plausible / nit / out-of-scope. Each important finding needs its class, code path, repro code and repro output. Confirm the repro is removed. Be concise. Write the report to docs/m10/review-timer-span-redraw-r1-<you>.md as well, if you can write files.
