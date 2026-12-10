# INSTR-THREAD r2: verify only (D334 R11; review skill §2b)

The r1 brief, `docs/m10/review-instr-thread-r1.md`, and its scope still apply. Results of r1:
- Claude: PASS.
- Codex: FAIL, with one IMPORTANT finding. A thread-scoped counter moved to another thread gave a wrong delta,
  because `read()` on thread B subtracted thread A's baseline from B's count.

The fix in `crates/gui/src/instructions.rs`:
- `Inner::Thread(ThreadId)` remembers the thread a counter started on.
- `read()` on any other thread returns `None`.
- The regression test `moving_a_counter_preserves_its_baseline` was red before the fix and is green after.
- The SAFETY note in `crates/gui-display/src/counts.rs` now records that `kind` is fixed to THSC_CPI (1) and `size`
  to 16, and cites the macOS 11 SDK evidence.
- The tests read with `expect`.

The scoped check fails only in STEADY-INSTR's `crates/gui/tests/steady_instr_focus.rs`, which is another task's file.

Your job, verify only, no new hunt:
1. Rerun the r1 repro (a counter started on one thread, read on another) as `crates/gui/tests/poc_instr_thread_r2.rs`
   against the current tree, and answer FIXED or NOT FIXED with its output. Delete the file afterwards.
2. Report a regression only if you hit it while verifying: a process-scoped counter that is now wrong, or an unsafe
   site that breaks the ADR-0029 rules.
3. Run the filtered `instructions::` tests and the gui-display `sites` test.

Rules:
- Read only, except the PoC file.
- Use filtered cargo, prefixed with `SHADCN_RS_AGENT=REVIEW-INSTR-THREAD`.
- No full suites. No git writes.

Verdict: PASS or FAIL, in 12 lines or fewer.
