# 0038. Code that outlives its window's close runs in no window

Status: accepted 2026-11-29 (architect, K4GREEN, open issue 3 from CLIP; D-number in `docs/decisions.tsv`).
Supersedes in part ADR-0015 rule 14 ("the top entry, skipping `Gone`, is the current window") and its test
`a_window_closed_but_held_inside_another_turn_is_never_current_again`. Applies ADR-0036's `Held(Gone)` to
registration made after the close. Built in K4GREEN (see "As built").

## Context

Rule 14 strikes a closed window's stack entries to `Gone` so a guard popping down to it never makes it
current again (Opus r17 I1). Because `top()` skips `Gone`, a window X that closes itself inside its own
scheduled work, entered from Y's turn (stack `[Y, X]` -> `[Y, Gone]`), runs the rest of that Rust closure with
Y current. An `Effect`, timer, hook or focus write made there is registered in Y, runs in Y's turn, reads Y's
ambient state and outlives X. That is X's code leaking into Y: it breaks rule 4 ("work keeps the window it was
scheduled in") and ADR-0036's invariant ("user code whose owner is gone never starts").

Only an entry whose frame is still live can be `Gone`: a guard cuts the stack back below its index when it
returns, so a `Gone` entry exists exactly while the closed window's own code is still on the Rust stack.

Peer rule (HTML, "fully active"): script in a discarded browsing context keeps running to the end of its task,
but in its own realm, never its opener's; its timers and tasks are never run, because the event loop skips
tasks of a document that is not fully active. We adopt the same: the remainder keeps its window, which is
closed.

## Decision

1. **A `Gone` on top means the closed window's code runs.** `Stack::top` reads the top entry only: `Thread`,
   `Window(salt)`, or `Gone` = "a closed window" (no skipping; a `Gone` below the top is never consulted).
2. **Registration under a closed window is `Held(Gone)`, dropped at once by its registrar**, the existing
   rule 13 path for "work registered with no record": `own_effect` disposes the effect, `owned_by_window`
   refuses the obligation, a timer, mailbox handler or hook after layout is dropped unrun. Its captures are
   released where the code runs. Nothing is handed to Y or to the thread window.
3. **Ambient state under a closed window.** Reads return the thread window's (`NOWHERE`) values, which never
   close, so they are defined and deterministic. Engine writes (focus, ring) through the closed window are
   no-ops. Nothing reaches Y.
4. **Code after a close that is not the closed window's own is unchanged.** If Y's code closes X (stack
   `[Y]`, or `[Y, X, Z]` with Z closing X), the rest runs in Y (or Z) as before; when Z returns into X's frame
   (`[Y, Gone]`), rule 1 applies.

## Invariant and owner

No user code made by a closed window's code runs, in any window. Owner: `focus::cx` (the stack's top) and the
registrars of ADR-0015 rule 13, behind ADR-0036's gate.

## Cost

`top()` stops scanning, so it is O(1) instead of O(depth). No allocation. Not on a measured budget.

## Tests (K4GREEN)

- `a_window_closed_but_held_inside_another_turn_is_never_current_again` becomes
  `work_made_after_a_window_closes_itself_is_dropped`: the effect made after `close()` never runs, its capture's
  `Rc::strong_count` returns to 1 before `y` drops, an ambient read there sees the thread window, and a
  `set_focus` there leaves Y's focus unchanged.
- New `a_window_closed_by_a_nested_turn_drops_its_own_remainder`: stack `[Y, X, Z]`, Z closes X; an effect Z makes
  runs in Z, one X makes after Z returns is dropped.
- `a_window_closed_inside_a_scheduled_entry_is_put_back_current` keeps its assertions (the code after the
  close there is Y's, and the effect is made at the top).
- Broken variant: restore the skip in `top()`; the first two fail.

## Alternatives

- **Keep the rule (remainder runs in the window below).** Simplest, but X's work outlives X in another
  window, against rule 4 and ADR-0036. Rejected.
- **Unwind X's code at close (panic-like abort).** Stops the remainder, but turns a normal close into an
  unwind through user code and its destructors; no peer does it. Rejected.
- **Keep the closed window's last ambient values for reads.** Its signals are ended at `finish_close`;
  keeping them alive for this case adds state for no named guarantee. Rejected in favour of rule 3.

## Revisit when

A real app needs code after a self-close to schedule follow-up work (for example "close, then open another
window"); that work must then be made through an explicit app-level handle, never by ambient registration.

## As built (K4GREEN)

- `focus::cx::Stack::top` reads the top entry only; `focus::in_closed_window()` is `Gone` on top, and
  `focus::in_thread_window()` is an empty stack or `Thread` on top (thread work entered from a closed
  window's code enters the thread window, `engine::turn::Here::run`).
- Registrars (K4GREEN r2, D083, replacing r1's per-registrar `Owner::Closed` arms, which let a port,
  mailbox, spawn, timer and window writes escape): one admission, `engine::admit()` in
  `engine/turn.rs`, answers `Run(Admitted)` or `Refuse`. `Admitted` carries the window work is kept
  in, and `Stored::owned` takes it, so no closure is kept without the admission (`Here::now` is asked
  only there). Refused: `port` returns a port never opened, its `deliver` dropped; `mailbox`/
  `closed_by` a sender closed from the start (its cancel flag set), made nowhere; `spawn` a cancelled
  `Task`, no thread; `clock::after` a timer never pushed (`is_pending` false); `after_layout`,
  `Owner::after_layout`, `on_mounted`, `on_updated`, `on_cleanup` drop their closure (no panic);
  `Effect::new` a disposed effect; `engine::own` ends the obligation; the clipboard writes nothing.
  Engine writes resolve through `focus::window_to_write()` (`None` refused): `set_focus`, `hand_on`,
  window size, visibility, pointer and activity are no-ops there; the thread-window fallback stays
  for reads only. A held mail or port post is kept beside its own handler (`Stored::beside`).
- Tests: `work_made_after_a_window_closes_itself_is_dropped`,
  `a_window_closed_by_a_nested_turn_drops_its_own_remainder`,
  `every_registrar_refuses_work_made_after_a_window_closes_itself` and its control
  `a_spawn_made_in_an_open_window_is_cancelled_by_its_close` (`crates/gui/tests/window_owns_work.rs`);
  with the `Gone` skip restored in `top()` the first two fail
  (`docs/m10/runs/K4GREEN/r1-broken-variants.output`); with `spawn`'s admission removed the third
  and the lint fail (`r2-gate-revert-spawn.output`). The lint
  `every_registrar_goes_through_the_one_admission` (`crates/gui/tests/obligations.rs`) fails a body
  that asks an owner, keeps a `Stored` or writes ambient window state without the admission, any
  `Here::now` outside it, and a listed public registrar that does not ask it.
