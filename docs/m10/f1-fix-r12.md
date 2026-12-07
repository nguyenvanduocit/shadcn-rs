# F1 — fix round 12. Reviews r12: Codex FAIL 5 (public PoCs run; /tmp/m10/f1-codex-r12.md; full code via paseo get_agent_activity ff681e05-3f65-486b-8352-ee679e9c6b8d), Opus FAIL 1 (= Codex 5, broader: graph(), cleanups(), held_bytes()).
FIRST STEP: all PoCs as regression tests in fork_doom.rs, shown failing.

## The principle these violate (from research-f1.md: Compose snapshots, database transactions, STM)
In every reference system, ENTERING and LEAVING a transaction runs no user code and moves only data; user code (inits, destructors, callbacks) runs only inside the body. Our fork still runs user code at entry (Fresh inits while pieces are entered one by one — Codex 3) and interleaves user code with exit steps (Codex 2, 4, plausible verdict). Make it hold by construction:

E1. Entry is pure data and all-or-nothing. Before ANY change, check every registered piece is unborrowed; if one is borrowed, refuse to open the fork (panic naming the piece) with nothing changed (Codex 1 outer_borrow: expect 42 and a clean refusal). Then snapshot all pieces by moving data only. Fresh pieces get NO init at entry: they become "unset in this fork" and their init runs lazily at first touch inside the body (user code inside the body, like a Compose record created on first write). Codex 3 early_init then cannot change live state.
E2. Exit has one drain loop, still inside the fork, with the checks inside the loop:
    loop {
      take everything the fork owns that is outstanding: fork-made values, fork-written values, ForkMap log entries INCLUDING their key clones (Codex 4), and — only when nothing else is outstanding — one stand-in;
      if nothing: break;
      drop each under its own catch (record first panic);
      if (a panic was recorded OR the verdict is not Kept) and the result is still held: drop the result now, under catch (Codex 2 late_failure; Codex plausible late doom — the verdict is re-read every iteration);
    }
    Then (no user code from here): read the final verdict, restore undo records by moves, clear cold, return.
    No step after the loop may drop anything user-defined: logs are emptied of user values inside the loop (Codex 4).
E3. R4 has ONE gate: runtime::with (every access to the Runtime struct) checks no_forked_read; only engine::allocating bookkeeping is exempt, and allocating must not return any state to the caller (handles only). Covers graph(), cleanups(), held_bytes(), take_trace, take_late_writes, counts, nodes iteration (Codex 5 + Opus I1). Opus nit: Keyed::new uses engine::is_cold directly.
E4. ADR-0028 round-12 section: state the principle (entry/exit run no user code; cite Compose snapshot records created on first write — references/androidx Snapshot.kt; database commit/abort; STM), E1–E3, the PoCs; fix the engine.rs:35 doc (Codex nit).
Not F1: app.rs:1184 HANDLE_COMPARES raw thread_local (scroll agent's; they are told).

## PoCs: see /tmp/m10/f1-codex-r12.md and the Codex report (outer_borrow, late_failure, early_init, map_keys, aggregate_read); Opus: SIGNALS = graph().signals, CLEANUPS = cleanups(), BYTES = held_bytes() as Shared inits read in a fork must panic.

Files others edit: scroll and clip fix r11 (compositor/*, app.rs, window.rs, interact.rs, paint.rs, clip.rs). Targeted edits in shared files.
Checks: fail-without; fmt; clippy debug+release; gui lib plain + GUI_COLD_CHECK=1 + release; fork_doom; process_state; doc; primitives; shadcn.
Report as before.
