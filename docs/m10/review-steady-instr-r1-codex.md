# STEADY-INSTR r1, Codex review (gpt-6.2-sol, high)

Verdict: **PASS**. No IMPORTANT findings.

Reviewer: Codex agent be44e117, read-only, brief: D333 and `docs/m10/list-bench-recheck.md`
(SCROLL-COST and the STEADY-INSTR addenda).

What it ran:
- `cargo test -p gui --test steady_instr_focus`: passed, `drop_lost` 2,203 instructions per
  frame at both 40 and 800 nodes (release number the task claims).
- `cargo check -p gui --no-default-features`: passes, so the `testing`-only `phase` module and
  its marks do not leak into a build without the `testing` feature.
- The message-scroller bench was excluded by the brief.
- Its temporary repro file was deleted; the review changed nothing in the tree.

Claim checked: `focus::node_of` keys its lookup by `(frame.epoch(), frame.focus_revision)`,
the pair `publish` stores, so a steady frame finds the focused node in one lookup.
