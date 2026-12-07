# SCROLL fix round 17 (PM decision D009: the last round, ONE item)

Both round-16 reviewers (Codex 2a8306ec, Opus ac759b9a) found the same IMPORTANT bug, each with a repro that ran.

**The bug.** After the terminal failure, the input receiver is never read:
- In window.rs, OwnFrames' due Begin is checked (window.rs:610) before the input receiver is read.
- A frame longer than one interval asks again (594), and ask() makes it due now (506-508).
- Measured: with 25 ms frames, a pointer move is never heard within 2 s. With 2 ms frames it is heard.
- On the live path, grants share the input FIFO (684), so input is taken between frames.

**Root cause.** The own clock's Begin bypasses the one queue instead of being ordered with it.

**Fix.** Order the own Begin WITH the queue, the way a grant is ordered. Either:
- drain what is already queued before running a due own frame, or
- put the own Begin through the same queue a grant uses.

Keep the change inside window.rs. If it needs more than a loop-ordering change, STOP and report; the PM closes SCROLL in that case.

**Regression tests.** Add both repros as permanent tests:
- Opus: in /tmp/m10/wavec-a-opus-r16.md. An offscreen window, a 1 ms clock-driven animation and a 25 ms frame cost, plus the 2 ms control.
- Codex `slow_frames_yield_to_input`: full code in paseo agent 2a8306ec-71ef-49fe-b895-afbafb85b474, read with get_agent_activity limit 1 (read-only). It queues a Blur during a 40 ms frame; 8 frames started without the Blur being delivered.

Show each test failing before the fix and passing after, then give the revert proof.

**Nit, only if cheap.** The depth test's steps are 1 logical px, which is 2 device px at scale 2. Say so in the test name or comment.

**Out of scope.** Own frames still build a Commit and send it to the dead channel. This is already filed in issues.tsv.

**Checks.**
- fmt on your own lines.
- clippy on gui, all targets, with warnings denied. Other tasks' files may break it; report that and do not touch them.
- The gui lib compositor tests, plain and with GUI_COLD_CHECK=1. Each full module run takes about 15 minutes, so run the new tests and the window/compositor terminal tests first, then the full module once.
