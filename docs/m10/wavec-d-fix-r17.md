# Clip/dispatch — fix round 17. Reviews r17:
- Verify: Opus r16 I1–I5 FIXED; Codex r16 seven RESOLVED, #4 CHANGED by design (accepted).
- Hunt: Codex FAIL 4 (/tmp/m10/wavec-d-codex-r17.md; full repro target: paseo get_agent_activity 74031357-8d59-44c7-948d-874f76e483dd limit 1). Opus FAIL 2 (/tmp/m10/wavec-d-opus-r17.md; full code in /private/tmp/claude-502/-Users-firegroup-projects-shadcn-rs/39db7698-b1de-49e7-ab38-ae5d702e2229/tasks/a70d6615e5b4dd133.output, last assistant message). Codex 2 = Opus I2.
FIRST STEP: every repro as a regression test, shown failing.

## Why round 16 did not close the class
The window's life is still a set of steps and saved pointers, not one state machine:
- Close is several passes. Some of them run after the window's turn has ended (Codex 1). The effect list is drained once, so work registered during close escapes (Codex 2 / Opus I2).
- "Closed" is a flag that entries do not check (Codex 4).
- The current window is a pointer saved in each guard. Close clears only the live one, so a guard can restore a closed window (Opus I1). The implicit turn opens without entering a window at all (Codex 3).
- Outside writes with no turn land in "the last top-level window", which is arbitrary (Opus NIT; the precondition for Opus I1).

## Decisions
1. **A window's life is one state machine owned in one place: Open → Closing → Closed.**
   - The state lives with the window's registry record. F1 round 17 moves FocusRoot's mutable state into the registry, so coordinate on the record shape (F1 agent a0c1d8a9ef0f3b141).
   - Close is ONE turn of the window, entered once. Inside it, the sequence runs to a fixed point: unmount the root, dispose effects (running cleanups), cancel and DROP timers, mail handlers and after-layout hooks, and dispose scopes and window-owned Views/Senders. Every drop of window-owned work happens inside that turn, in the window's context.
   - Repeat until every window-owned work list is empty, with a bound. Exceeding the bound is reported as a fault of the close; never loop forever.
   - Only then does the state become Closed, and the window's work record is removed. Removing a record that still holds work is a debug panic.
   - Tests: Codex 1, Codex 2 / Opus I2, plus a cleanup that schedules a timer, mail and an after-layout hook during close.
2. **A Closed window is never entered again.**
   - `turn`/`act`/`in_turn`/`Here::run` on a Closed window run no work. Public entries (Pipeline::act etc.) return an error (or debug-panic, whichever ADR-0015 already specifies for misuse; state it).
   - Registering work to a Closing window goes into the fixed point; registering to a Closed window drops the work at once, in no window's user context. Say what that means for a Drop that reads window state, and test it.
   - Test: Codex 4.
3. **The current window is a single stack, owned by the engine.**
   - Replace "each guard saves an Rc" with one engine-owned stack of entered windows. A guard pushes and pops; it does not hold a pointer to restore.
   - Close removes the window from every position in the stack and marks it Closed. A pop that would expose a Closed window skips to the next open entry (or the thread window).
   - Every turn, implicit ones included, enters exactly one window through the same push, so nesting depth is always right.
   - Tests: Codex 3 and Opus I1.
4. **Outside work with no turn has a defined window: the thread window.**
   - An entry from outside any turn that does not name a window (a public setter called at top level, a raw signal write) runs in the thread window. It never runs in "the last top-level window".
   - Window-specific setters called with no turn and no window debug-panic, or take the window explicitly. Choose one, state it in ADR-0015, and fix the tests that relied on "last window".
   - Test: two windows, an outside write, and assert which window's effects saw it.
5. **close reports its own panic even when nested.**
   - Pipeline::close returns the first panic of its close turn as Err in every case. When nested inside another turn, it also hands the same panic to the outer arbiter in order, with one report.
   - Document this, and test it nested and top-level (Opus plausible).
6. **The kept-closure lint works on types, not text, across all crates.**
   - Parse with `syn` (check the lockfile first; it is very likely already there through derive macros). Scan gui, primitives and shadcn src.
   - Flag:
     - every struct/enum field whose type contains `dyn Fn`/`FnMut`/`FnOnce`;
     - a type parameter bounded by Fn* (in the generics or a where clause);
     - a type alias to one of those.
   - Each hit must be inside Stored or in the allowlist with a reason; stale entries fail.
   - Tooltip closers (primitives/src/tooltip.rs:175,205): decide their window. They should run in their own tooltip's window: store them via Stored or record their window. Write a cross-window test.
7. **Codex plausible: a whole-style hold may hide a stale height.** First write the repro (held width plus a changed height on the same node) and run it. If it fails, hold per setter, not the whole resolved style, so the cold rebuild still checks unheld setters. Report the result either way.

ADR-0015: the window state machine, the close fixed point, the single window stack, the thread-window rule for outside work, close's error reporting, and the type-based lint. Record the alternatives (saved-pointer guards, single-pass close).

Files others edit:
- F1 (a0c1d8a9ef0f3b141, round 17): moving handle state into the registry (Root, FocusRoot, Views, ScrollHandle fields), LiveDrop token, Pipeline::close/Root::close acting in the check's world during a check, ForkData/AppHandle. Decisions 1–3 here overlap F1's decisions 1 and 3 on FocusRoot/Pipeline::close: agree the record shape with F1 first, via a note in /tmp/m10/coord-window-record.md that both of you edit with Edit only, and tell me if you disagree.
- Scroll (aa21c065995515c55): compositor/*, window.rs loop, scroll.rs input path.
Reference: /tmp/m10/prior-agents.md (Clip section). Do not resume old agents.
Checks: fail-without for each decision (revert only your own lines); fmt own lines; clippy -p gui -p primitives -p shadcn --all-targets -D warnings; gui lib plain + GUI_COLD_CHECK=1; window_owns_work, dispatch_turn/kinds/rules/faults, components, shown_frames, shown_reads, presented_routing, compose_alloc, layers, interaction, process_state; primitives; shadcn lib. CARGO_BUILD_JOBS=4, one cargo at a time.
Report as before, with the state machine diagram, the stack rules and the lint's allowlist.
