Codex r8 (F1): FAIL 4
1. Systemic: swap_entered takes the whole undo vector out before swapping; a panic swapping a borrowed [Fresh] RefCell drops it, Suspension::enter never returns its guard → frame stays suspended, rollback can't restore. engine.rs:1498,1538.
2. Architectural: suspended code resolves fork-only handles (slot bit selects fork region without checking fork running): fork scope disposed via engine::live runs its cleanup during suspension; fork ListState alive inside live. runtime.rs:619, engine.rs:627.
3. Architectural: resume swaps fork's older generation back into a physical slot a Shared init reused (dispose a live, alloc b in its slot) → b reads disposed in the same cold frame. runtime.rs:754,2563.
4. Systemic: reorder_with whose `to` disposes the list: extents captured in a closure that never runs → debug panic / release returns Err(ExtentTree::default()), loan's tree dropped. virtual_list.rs:1217,1241.
Nit: closure lint misses multiline alias. Out-of-scope: scroll VISITS thread_local.
