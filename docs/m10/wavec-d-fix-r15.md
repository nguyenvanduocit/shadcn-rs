# Clip tree — fix round 15. Reviews r15: Codex FAIL 6 (public repro tests run; full code: paseo get_agent_activity 192be745-e31e-461c-a144-d5e32c7fa2de limit 1), Opus FAIL 2 (/tmp/m10/wavec-d-opus-r15.md, 4 PoCs run).
FIRST STEP: every repro as a regression test, shown failing.

## Why round 14 did not close the class (both reviewers, same root)
- **Each site opts in.** Every site that wants the rule must opt in: callers open dispatch, catch sites call `caught`, callers enter the window. Any site that does not is outside the rule. That covers:
  - Scenario mail (Opus I1);
  - the scroll pull before dispatch (Codex 1);
  - mailbox's and Root::resolve's own catch and resume (Opus I2, Codex 2);
  - timers and effects not restoring their window (Codex 3, 4);
  - FocusRoot::new switching CURRENT (Codex 5).
- **The arbiter has two flaws.** It drops user payloads while holding its borrow (Codex 6), and `Close` drops a held panic when another unwind reaches it (Opus I2).
- **The harness checks only part of it.** It counts only literal `call_out(` text (both reviewers).

## Decisions: make opting out impossible
1. **One turn primitive owns every entry from outside.**
   - `engine::turn(window, work)` is the only way work from the outside world enters the UI thread.
   - That covers: platform input INCLUDING the compositor pull hand-off (app.rs:2212, window.rs:600: pull and event are one turn), mail delivery (both the Scenario and platform paths), timers, frames (draw_with), devtools, window creation, and accessibility actions.
   - It enters the window's ambient context (one guard), opens the dispatch, and runs work.
   - `Pipeline` / `Scenario` / `window.rs` call only `turn`.
   - Make `dispatch` and window entering crate-private to engine plus turn.
2. **One arbiter, total over unwinds.**
   - Any unwind that reaches `turn` or `dispatch` is treated as one more caught panic, ordered by time. That includes resumes from other catch sites and engine panics. `Close` never drops a held panic.
   - The arbiter never drops user data while borrowed: take the losing payload out, release the borrow, then drop it under its own catch. Use the same normalisation F1 uses for payloads at its boundary, or keep it typed but drop it outside the borrow. Coordinate with F1's S3: live dispatch keeps typed payloads.
   - Remove local catch-and-resume sites: mailbox.rs:261-290, component.rs:1421-1426 Root::resolve, and any `catch_unwind` / `resume_unwind` outside engine.rs. Each reports through `engine::caught` and continues its loop (mail drain continues to the next value).
   - Add a lint test: no `catch_unwind` or `resume_unwind` in crates/gui/src outside engine.rs (and F1's fork module), except a reviewed allowlist with reasons.
3. **Window context is captured where work is scheduled and restored where it runs.**
   - A timer, an effect, a mail handler and a deferred callback each carry their owner's window, in the same place they carry the reactive owner (clock.rs:474, reactive owner restore reactive/mod.rs:118, runtime.rs:1546-1562).
   - Running them enters that window via the same guard.
   - `FocusRoot::new` does not change CURRENT (focus.rs:148): construction never switches the caller's window.
   - Lint: CURRENT is written only by the guard.
4. **Ungated user code.** These still panic straight through the turn:
   - render bodies;
   - Value::Bound and TabStop::Bound;
   - drawing make (element.rs:419);
   - a11y bound text (427);
   - list row recipes (list/view.rs:209-214);
   - Derive.

   With decision 2 such a panic is still ordered correctly, but define what each one does to the rest of the turn. Chrome's model: a script error in one task does not stop the next task, and layout continues. For render: a panicking render poisons that root (as today) and the turn finishes its other work: input routing, other roots, the closing flush. Specifically, a render panic during input routing must not drop the input (Opus: refresh took `stale` at app.rs:592/610-612). Route first, or restore `stale`.
5. **The harness derives its site list from the code, not from text.**
   - Replace the `call_out(` text count with a structural registry: every user-closure type the engine stores (`Rc<dyn Fn..>`, Box<dyn FnMut..>, Callback, mail handlers, timers, effects, render, Bound, make, row recipes) is constructed through one engine constructor that registers its kind.
   - The harness enumerates the registered kinds; a test fails if a kind has no harness case.
   - Add the turn entries (pull hand-off, mail, timers, window creation, a11y actions) to the paths.
   - The end-state comparison adds IME geometry and the layer stack.
6. **Commit coverage.** Make commit the only way engine code writes the engine-owned signals (focus, flags, pointer, window signals): a sealed writer type available only inside `commit`. That makes a missed batch a compile error rather than a debug_assert.

## Not yours (sent to scroll)
The mail replay cold failure is a ScrollHandle created inside render in the replay fixture (compositor/replay.rs:2252): a cold rebuild makes a new handle at 0 (scroll.rs:160).

Files others edit:
- F1 (new design): engine.rs fork/registry/release, engine/release.rs, engine/r14.rs, reactive fork parts.
- scroll r12: compositor/*, window.rs loop, input_log/replay, mailbox delivery path.

`turn` touches window.rs and app.rs entry paths and mailbox delivery: coordinate by re-reading before each edit; tell me if a conflict appears.
Checks: fail-without; fmt own lines; clippy -p gui --all-targets -D warnings; gui lib plain + GUI_COLD_CHECK=1; dispatch_rules/kinds/faults, shown_frames, shown_reads, presented_routing, compose_alloc, layers, interaction, process_state; primitives; shadcn lib.
Report as before, plus: the list of entries into turn, and the lint allowlists with reasons.
