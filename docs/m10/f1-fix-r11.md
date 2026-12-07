# F1 — fix round 11. Reviews r11: Codex FAIL 4 (5 public PoCs run; /tmp/m10/f1-codex-r11.md; full code via paseo get_agent_activity b4132779-7f63-4c85-9806-ef2517922b21), Opus FAIL 1 (PoC run; = Codex 3) + P1 (PoC run) + nits.
Rules: /tmp/m10/rules.md, AGENTS.md. Edit/Write only. FIRST STEP: all PoCs become regression tests in fork_doom.rs, shown failing.

## Why it keeps looping
Rounds 9–11 each found an ordering hole in teardown: user code (destructors, Fresh inits) runs between steps that move values, read the verdict and stand down stand-ins, and a panic or touch in that code lands between two steps. The fix is structural: teardown becomes ONE function with a fixed sequence, user code runs only in phases that cannot break the undo state, and the undo state is restored last by infallible moves. Also remove the API that lets a caller end a fork from inside a borrow.

## Decision: ColdFrame::teardown, one sequence (owner: engine.rs)
T0. Undo records are never touched until T4. Live values saved for rollback are not moved, boxed, swapped or replaced before T4 (Codex 1: drain replaced the saved value with Box<()> then ran a fallible hook).
T1. Drain fork values (user code allowed): repeat rounds until a round moves nothing — move every fork-made and fork-written value out of its slot (no user code during the move), then drop them last-made-first, EACH under its own catch_unwind (first panic recorded, the rest still dropped). No inits run in the drain: a Fresh piece's fork value is just dropped (delete the drain's call into Fresh initialisers).
T2. Decide the result: Kept only if the verdict is Kept AND no panic so far. Otherwise drop the result now, under catch, while stand-ins are still alive (Codex 3, Opus I1), then run T1 again.
T3. Stand-ins last: drop them last-made-first, each under catch; after each, run T1 again (a stand-in's drop may free fork values). Reaching a dropped stand-in still panics (one stand-in per piece per fork).
T4. Restore: put every undo record back by infallible moves; mark fork-made pieces unset; close the fork. No user code.
T5. Resume the first panic, preferring the body's over any teardown panic. If no panic and Kept, return the result.
`close` and `end` call teardown once (Opus nit: settle ran twice). ForkMap drains through the same T1 (Opus nit).

## Forks are scoped by a closure, never by a guard (Codex 2)
Remove `Root::cold()` returning a guard and any public ColdFrame guard. Public entry points take a closure: `root.cold(|..| ..)` / `in_cold_frame(f)`. Then no EngineKey::with borrow or stand-in Rc can be live across the fork's end. Update callers and tests. Keep a debug assert in teardown that no piece is borrowed (should now be unreachable); delete the "value stays (logged)" path.

## R4 enforced at the source (Codex 4, Opus P1)
A Shared init may create handles and mint ids, and may read nothing that differs between a fork and live: put the guard where state is read, not per method — the arena read path (with_arena for reads: liveness, values, any node field), reactive::is_cold, component::is_cold_render, forking(). Internal reads by unique_id/handle creation go through an unchecked internal path. Tests: Codex liveness (is_alive), Opus P1 (is_cold_render; unique_id's fork vs live difference is fine: a stand-in's id is a fork id and dies with it — say so in the ADR).

## PoCs (Codex; imports per test)
- drain_error: [Fork] FAIL: Cell<bool>; [Fresh] VALUE: Cell<u32> = { assert!(!FAIL.replace(false), "drain failed"); Cell::new(0) }; VALUE.set(42); catch_unwind(in_cold_frame(|| { VALUE.set(9); FAIL.set(true); panic!("body failed") })) → message "body failed", VALUE 42. Observed ("drain failed", 0).
- borrowed_at_close: [Fork] SOURCE, COPY = Cell::new(SOURCE.get()); root = Root::new(div); SOURCE.set(1); frame = root.cold(); SOURCE.set(9); COPY.with(|_| drop(frame)); (SOURCE, COPY) == (1,1). Observed (1,9). → becomes a compile-time impossibility with closure scoping; keep a test that the closure API cannot leak (or a trybuild/doc compile-fail).
- borrowed_stand_in: struct Writes; Drop sets SOURCE 88; [Shared] MARKER: Writes; frame = root.cold(); MARKER.with(|_| drop(frame)); SOURCE == 1. Observed 88.
- result_before_stand_in: Fails (Drop panics); [Shared] S: Signal; [Fresh] QUEUE: RefCell<Vec<Fails>>; ResultGuard(S handle, Rc<Cell<bool>>) Drop sets matched = (S.with == handle); in_cold_frame pushes Fails, returns ResultGuard → panics; matched must be true.
- liveness: [Shared] S: Signal; [Shared] ALIVE: bool = S.with(|s| s.is_alive()); in fork dispose s, read ALIVE → must panic (R4). Observed Ok(false) vs live true.
Opus: result_not_kept_dropped_after_stand_ins (same as result_before_stand_in shape: Explodes in PENDING, Res(handle) compares NODE.with == handle; expect (same 1, diff 0); observed (0,0)). P1: [Shared] COLD = gui::component::is_cold_render() → must panic in init.

Write ADR-0028 round-11 section: the teardown sequence T0–T5 and why (rounds 9–11 holes were all user code between non-atomic steps; ARIES restart: undo is applied from the log with CLRs, never interleaved with arbitrary code; Rust std's catch per drop in Vec/HashMap drop guards). Closure scoping (like std::thread::scope: borrows cannot outlive the scope by construction).

Files others edit: scroll and clip fix r10 (compositor/*, window.rs, app.rs input loop/route_in, interact.rs, clip.rs, paint.rs). Root::cold callers may be in their tests — update them with targeted edits.
Checks: fail-without for each; fmt; clippy debug+release; gui lib plain + GUI_COLD_CHECK=1; release lib; fork_doom; process_state; doc reactive; primitives; shadcn.
Report: per item change + test + fails-without, files, command results, anything left.
