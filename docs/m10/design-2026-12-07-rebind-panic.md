# REBIND-PANIC (issue 635): what a bound property holds when its closure panics

## Rule
A bound write holds what its current closure last gave.
1. First run panics (first bind, or a rebind): the closure never gave, so it writes nothing. The property keeps what the setters before it in the chain left (`width(25)` gives 25), else the property default. This is the existing "absent" path in `layout/binding.rs` replay.
2. A later re-run panics: it holds the last good value of the same closure (existing HeldNode rule 12, ADR-0015). It re-runs only when what it read before the panic changes.
3. Rebind to another closure (`Mounted::rebind`, `value.rs`): the mount's cell is reused but its `last` and held value are cleared and `eval` reports "must run". The old closure's value never outlives that closure. Without this, case 635 shows 80 where a cold build shows 25.

## Cold-rebuild equivalence
A cold build has no history, so a closure that panics at its first run is absent: 25. After rule 3, a live rebind that panics is in the same state (never gave): 25. For rule 2, the cold check reuses the live node's held write (HeldNode, `GUI_COLD_CHECK`) and never runs the closure, so both sides write the same value. The referee must compare against a cold build that really runs the closure in the first-run panic cases (1, 3).

## Tests (failure class 1, panic part-way; red first)
1. First bind panics: `width(25).width(panicking)` lays out at 25; with no earlier setter, the default.
2. Re-run panics then recovers: 80, panic holds 80, the read changes, the closure gives a new value, the property follows. The panicked closure does not re-run on unrelated updates.
3. Rebind panics: bound closure gave 80, rebind to a closure that panics at its first run gives 25 (the issue 635 repro).
4. Rebind then a later re-run panics: holds the rebound closure's last good value, never the old one.
5. Panic during cold check: the cold build reuses the held write, so there is no divergence report and the check stays on; a first-run panic also compares equal.
6. Generator: add rebind-to-panicking-closure and panic-on-rerun edits to the reactive/structure generator, judged against a cold rebuild.
