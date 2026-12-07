# Clip — fix round 16. Reviews r16: Codex FAIL 8 (/tmp/m10/wavec-d-codex-r16.md; full repro code: paseo get_agent_activity c495ccf8-5bca-4bb2-bd12-968ad236bb56 limit 1), Opus FAIL 5 (/tmp/m10/wavec-d-opus-r16.md; full repro code in /private/tmp/claude-502/-Users-firegroup-projects-shadcn-rs/39db7698-b1de-49e7-ab38-ae5d702e2229/tasks/a5d897936f6970aeb.output, last assistant message). Overlap: Codex 3 = Opus I1, Codex 4 = Opus I3, Codex 5 = Opus I4, Codex 7 = Opus I5.
FIRST STEP: every repro as a regression test, shown failing. Opus I1/I2 use the live offscreen loop: keep that (it is the production path).

## Why round 15 did not close the class
Round 15 put the rules in the right places, but three things are still enforced by lists and convention, not by types:
- **Entry into a turn is a convention at each call site.** The live ui_loop calls setters directly (window.rs:704-731), and setup runs before the window exists (app.rs:1806). `reach` outside a turn silently runs bare.
- **The context a stored closure needs is attached per queue.** Timers carry Here; POST hooks, cleanups, unmount hooks and Derive do not. Nothing ties a window's scheduled work to the window's life.
- **Holds and the registry are thread-wide lists kept by hand.** One held fault skips every window's check. `sites!` is hand-declared, so Derive is missing.
Plus two local mechanisms with wrong rules: arbiter ordering by arrival (Codex 2), and binding replay re-evaluation (Codex 1).

## Decisions: make each rule a capability or a type
1. **A turn is a capability, not a convention.**
   - `engine::turn` hands the work a `&Turn` token (zero-sized, not constructible outside turn.rs).
   - Every API that can wake user code requires it: commit (and so every engine-signal setter: environment size/visible/scale/focus/chrome, pointer, flags), reach, call_out, flush entry, run_post, timer advance, mail delivery, root unmount/close, and the a11y/devtools actions.
   - The live ui_loop (window.rs) therefore cannot call a setter without opening a turn: compile error. That covers every Told arm, chrome, focused, take_gesture/hand_gesture and renderer_lost.
   - App setup runs inside the window's first turn, after the window (FocusRoot) exists (Opus I2).
   - `reach` outside a turn is impossible by type. If some engine-internal path genuinely runs with no outside entry, it gets its own turn; there is no "bare" mode left.
   - Public test API (Scenario/Pipeline/env setters used by tests) opens a turn internally; tests keep working.
   - Lint test: no `Turn` constructor outside turn.rs; no `pub` engine-signal setter without `&Turn` (or one that opens its own turn).
2. **A window owns everything scheduled in it; closing is a turn of that window.**
   - All stored user closures go through ONE engine constructor, `engine::Stored::new(kind, f)`. It (a) registers the kind (decision 5's registry, now discovered by type, not by a list), (b) captures Here (window + reactive owner), and (c) links the entry to the window's lifetime.
   - It covers timers, effects, effect cleanups, on_unmounted, POST/after_layout hooks, mail handlers, deferred callbacks, Derive, Bound values, make, row recipes and Callback.
   - Lint test: no `Rc<dyn Fn`, `Box<dyn FnMut` or similar stored in gui src outside Stored, except an allowlist with reasons.
   - Here holds a Weak window. Work whose window has closed never runs: it is cancelled when the window closes, not discovered at fire time.
   - Work scheduled with no current window (`Here(None)`) is impossible after decision 1, because every scheduling site is inside a turn of some window. Make it a debug panic plus a test.
   - Closing a window (Pipeline::drop, Said::Quit/shutdown, Offscreen drop) is `turn(window, close)`. Inside that turn it unmounts the root and runs cleanups and unmount hooks in the window's own context. Then it cancels the window's remaining Stored work. Only then does it dispose the window's signals and forget the window. The order is a single function with a test for each step.
   - Panics from closing are ordered by the arbiter like any other turn. Never panic out of a Drop: a close fault is reported through the turn's result (Pipeline::close() -> Result, with Drop calling it and logging).
3. **Arbiter order is unwind-start order.**
   - A panic caught while `std::thread::panicking()` is true (raised by a Drop during another unwind) always loses to the panic already unwinding. Record it as secondary and never resume it.
   - Generalise the rule to "order by when the unwind began". Write the proof in ADR-0015, with Chrome/Rust references (Rust aborts on a double panic; we keep the first).
   - Test: Codex 2, plus nested turns, plus a Drop that panics during the first unwind inside a fork.
4. **A contained getter is evaluated once per pass, and its failure has a defined value.**
   - After a contained failure, every binding kind (style, text, tab stop, make, a11y text, row recipes) yields its held last value, or "absent" (the property's default / no contribution) when there is none. It is never re-evaluated in the same pass.
   - Fix binding replay (binding.rs:355-357) so a held binding with no `last` never falls back to op.apply.
   - Harness: for each Site kind, inject one panic and assert the closure ran exactly once in that pass and the rest of the tree rendered (node count = fault-free minus the failed contribution).
5. **Holds are per root, and a hold never switches the oracle off.**
   - FAULTS/HELD are keyed by root, and are part of the root's state.
   - Better than skipping: the cold rebuild treats a held instance as opaque. It reuses the held output (and held binding values) exactly as the incremental tree does, and checks everything else. Then no frame needs `Skipped` because of a hold.
   - If any Skipped remains (for other reasons), it is reported and counted with a coverage floor: a frame checker that only ever skips fails the test, as in F1's V2.
   - Test: Codex 7 / Opus I5 (B checked while A holds), plus the same within one tree (a sibling's missed dependency is still caught while another sibling is held), plus a held render with no dependencies (must not disable checking forever).
6. **The harness finds kinds by type.** It enumerates the registry built by Stored::new at runtime (plus a compile-time list derived from the Stored kinds enum), so a new kind with no harness case fails. Derive is added. Check that primitives and shadcn store closures only through gui types that use Stored.

ADR-0015: the Turn capability, the window-owned Stored work and close order, unwind-start ordering, once-per-pass containment, and per-root holds with the opaque cold rebuild. Record the alternatives (per-site convention, which failed in r14–r16) and the revisit conditions.

Files others edit:
- F1: engine.rs fork/registry/release, engine/log_key.rs, engine/frame.rs, Root::drop's check path (F1's decision 9 makes Root::drop queue on the live release queue during a check; coordinate with your close order).
- Scroll: compositor/*, window.rs loop, input_log/replay, mail delivery.
Decision 1 touches window.rs ui_loop and mail delivery. Re-read before each edit, and tell me about conflicts.
Checks: fail-without for each decision; fmt own lines; clippy -p gui --all-targets -D warnings; gui lib plain + GUI_COLD_CHECK=1; dispatch_turn/kinds/rules/faults, components, shown_frames, shown_reads, presented_routing, compose_alloc, layers, interaction, process_state; primitives; shadcn lib.
Report as before, plus: the list of APIs that now require &Turn, the Stored kinds list, and the lint allowlists with reasons.
