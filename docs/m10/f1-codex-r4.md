Codex Astra r4 on F1: FAIL 6 (251 scoped tests pass incl. the two scroll cases)
1. systemic: NEXT_TIMER (and other migrated counters) initialized at 1; allocator treats nonzero cursor as already leased → each thread's first live timer gets id 2 → cross-thread cancel collision. clock.rs:193, engine.rs:761.
2. systemic: Shared initializer run inside a check (e.g. Shared value initialized with FocusHandle::new()): suspension selects live allocation but rollback restores the counter; Shared handle survives; next live handle gets its id. engine.rs:800, 1115.
3. arch: two successive checks allocating at the same arena index get the same (cold-bit) generation → a Signal retained from check 1 is alive in check 2 and can overwrite. runtime.rs:643, 658. The cold bit marks cold allocation but carries no identity across rollbacks.
4. arch: Views drop: end_loan(A) preserves newer loan B, but release_heights(holder) clears B and its notes. Holder and loan ownership checked separately. view.rs:351, virtual_list.rs:942.
5. arch: reorder_with mapping calls scroll_to_row(7) and returns Some(0): commit validates shape+measured rows only, restores captured anchor 0 over 7. Plain reorder installs saved extents unconditionally (splice in mapping lost). virtual_list.rs:1459, 1050, 1447.
6. arch: in a check, schedule zero-delay timer + run_due_timers(): take_due serves the fork's timer, callback runs, captured cell increment survives rollback. clock.rs:409, 471.
Nits: Views::failure doc for competing holder refusal; Held::fork_policy is a declaration, not enforced.
