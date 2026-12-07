# F1b fix, round 3 (cap 5)

## Round 2 results
- **Kept Codex verifier (f7840550):** the four original repros are fixed. Three variants are CHANGED. In each one, a check is admitted while live state is borrowed, through a trait method the engine calls:
  - PartialEq::eq inside Signal::set;
  - Debug of WorldRefCell / Actions;
  - Debug of Page.
- **Fresh Codex (dff0fd38):** FAIL, 5 repros that ran. Full code: paseo get_agent_activity dff0fd38-f90e-4c73-b3fc-81ac2656511e limit 1.
  1. A scoped thread opens a check while another thread holds a counted with_mut lend. LENDS is per thread, so the check is admitted, and the live value goes 7 → 9.
  2. Trait calls under a live borrow: Signal::set's PartialEq, WorldRefCell's Debug, and Page / PageData Debug under the RwLock read lock.
  3. Collection::snapshot lends `&T` into the shared Arc tree. A `Cell<u8>` row is written in a check, and live reads 9.
- **Fresh Opus (a81f17b4):** PASS. Nit: the same trait-call class (PartialEq; Drop of old and garbage values). Key observation: in production a check opens only from the engine's frame loop. Every one of these paths needs the public test hook `gui::testing::check`, opened from inside user code.

## Root cause
Check admission is reachable from user code. Counting every way the engine reaches user code (closures, trait methods, Drop, other threads) is enumeration again, and each round finds the next way.

## Decisions
**A. Admission is engine-only, by construction.**
- No public API opens a check from arbitrary code.
- Checks open only at the engine's own points: the frame loop / cold check, and the test harness that drives a whole frame, such as Scenario::check_cold. At those points no user frame is on the stack, by construction.
- `gui::testing::check` must go, or become something user code cannot call from inside a callback. Possible shapes:
  - a token only the frame loop and Scenario hold;
  - `pub(crate)`, with tests moved inside gui;
  - cfg(test) for gui's own tests.
- Convert the existing tests that open checks from closures (fork_*, f1b2, V2) to the engine entry points, or to crate-internal tests.
- Keep the LENDS depth as a debug assertion (defense in depth), not the guarantee. Make it process-wide or tie it to the UI thread, so that a worker thread cannot slip past it. Engine checks run on the UI thread, so a check on another thread should be refused outright.
- Rewrite D4 in ADR-0035: the guarantee is "a check opens only at an engine point"; the lend count is a backstop.
- Every round-2 repro must become unreachable, either as a compile-fail doctest showing user code cannot open a check, or as refused, and stay as tests.

**B. Lent data must not be writable through shared storage (Codex 3).**
Collection snapshot rows are `&T` into an Arc tree shared with live, and T may hold a Cell. A write from a pure engine-opened check can only come from an impure render (T3). But ADR-0035 D6 claims that lent engine data is immutable for any code (T1).

Choose one and record it in ADR-0035:
- (i) Bound row types so they have no interior mutability. This is not expressible in stable Rust except through a sealed data trait, such as ForkData or Copy.
- (ii) Narrow D6 to say that writes through interior mutability in app-chosen types are T3, the same as any app heap.
- (iii) Copy-on-check.

The architect decides. Propose with `python3 .claude/guard/guard.py propose architecture "..." "..." --as engineer`, and implement (ii) in the meantime only if the architect agrees.

**C. Cheap fixes regardless of A:**
- Run Signal::set's comparison outside the live borrow, or inside the lend.
- Implement Debug for WorldRefCell and Page without calling payload code under a live borrow, for example by showing only the name or an id.

## Checks
Same set as round 2:
- fork suites, obligations, process_state, cell_fields, window_owns_work;
- gui lib engine::, reactive::, list::, chunk:: and component::, plain and with GUI_COLD_CHECK=1;
- primitives; shadcn lib;
- workspace clippy (K4a's files may be red; report them, don't touch them).

Try the teardown_cost release run once more. If the machine load is still too high, say so.
