# F1 — fix after review r15 of the new design. Opus FAIL 1 (repro run; /tmp/m10/f1-opus-r15.md). The Codex review is still pending: its first three attempts were blocked by the provider's content filter. Codex findings will be appended here.
FIRST STEP: the Opus repro as a regression test, shown failing (Views behind Rc<..> in a [Fresh] Vec<Box<dyn Any>> with a Boom drop first; the live owner drops; the waiting views must wake).

## Root cause
S4 is per handle type (`Views` counts its own Live/Check clones), and the S2 set-aside forgets whole opaque values. Any opaque value that CONTAINS a live handle is therefore pinned, and the live obligation waits forever: the worker is never closed, loans never end, waiting views never wake. Real shape: stress/scenes.rs:597-631, a rebuild Rc closure cloned into on_click on every render.

## Decision (structural)
1. **Live obligations end with their live owner, never with a reference count.**
   - Every engine resource whose release is an obligation registers with the scope or root it was made in, as ListState, Columns and scroll already do via owned_by_scope. That covers Views (worker close, loan end, heights claim, waiter wake), FocusRoot, mailbox handlers and timers.
   - The scope's disposal runs the mandatory transition exactly once and idempotently. A later Drop of a clone, if it ever comes, finds it done.
   - Audit every `impl Drop` in gui/primitives/shadcn that performs a live obligation. List them in ADR-0034 S4 with their owner, and add a lint test that fails on a new obligation-bearing Drop with no registered owner.
2. **The set-aside retains nothing live it does not have to.** Parts for Vec, HashMap and the other containers recurse into element Parts, so a top-level-only let-go becomes a recursive one. Opaque values (closures, Box<dyn Any>) cannot be inspected, so decision 1 is what makes their pinning harmless. State that in the ADR.
3. **cancel_point checks std::thread::panicking() and does nothing while unwinding** (Opus P1). Test with a Drop that reaches a render point during an unwind inside a cancelled check: no abort (use a subprocess test if needed).
4. **The oracles must reach this.**
   - V2 generates teardown faults (not only body panics), followed by live owner drops, and compares worker closure, wakes, loans and claims.
   - V2 compares all id kinds: turn, interaction, focus-handle, chunk, font face, plus worker thread closure.
   - Add a mutant: "obligation released only on last Rc drop". V2 and the new test must catch it.
5. **Nit:** font face ids are handed out in order of first use from the shared font set (text/fonts.rs:250-262). Make check-time first use not shift live ids: allocate in the check's world, or pre-intern. Include face ids in V2.

Out of scope here, noted: release builds compile the check out; sampling in release is F2 in the plan.

Files others edit: clip (engine turn/dispatch, reactive flush, component turn-down), scroll (compositor/*, window.rs, mailbox delivery). Mailbox and focus obligations touch shared files: make targeted edits and re-read first.
Checks: fail-without; clippy and tests as before; no whole-file rustfmt on shared files.
Report as before.

