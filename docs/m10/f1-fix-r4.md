# F1 registry — fix round 4 (root cause; no round cap). Reviews r4: Codex FAIL 6 (/tmp/m10/f1-codex-r4.md), Opus FAIL 2 + nits (below). Rules: /tmp/m10/rules.md, AGENTS.md (cite evidence).
Both confirm round-3 A–E hold; the two scroll tests pass now; generations compared only by equality; LAST_JUMP restore correct.

## Root cause 1 — id cursors are still per-module forked state
Counters seeded at 1 hand out block 0 on every thread (Codex 1, Opus 2); a Shared initializer run during a check takes a live id but rollback restores the counter (Codex 2). Both because each module owns a [Fork] Cell cursor and unique_id trusts it. Decision (PostgreSQL sequences / ARIES LSN are the model you cited — apply it fully): **the live cursor is not forked state at all.** unique_id owns its cursors (one per id kind, keyed by a static descriptor) outside the fork registry; they start at "none", are never restored by rollback, and modules no longer hold id Cells. Inside a fork, ids come from the fork block as now. Lint: no module may advance an id counter itself (any `[Fork] Cell<u64>` passed to unique_id fails). Tests: two threads' first TimerId/FocusId/NodeRef differ; Codex 2's Shared-initializer-in-a-check scenario → next live handle gets a new id.

## Root cause 2 — generations reused across checks / fork bit leaking to live
Reactive arena: two successive checks allocating the same slot get the same generation (Codex 3); a slot freed at rollback keeps the fork bit and live code reuses it with that bit (Opus 1). Decision: **one slot-generation rule for every arena/slab — ForkSlab's**: a slot's generation only grows, including through rollback (the rollback frees fork-made slots at a generation above any the fork handed out), and the live/fork distinction is not encoded in a generation bit that survives a free. Tests: Codex 3 (signal kept from check 1 is dead in check 2); Opus 1's kept path (Shared node above the frame's nodes, two checks) — the kept fork handle names nothing.

## Root cause 3 — two owners for one list's heights
Holder ownership and loan ownership are checked separately (Codex 4, Opus nit 8); a refused second Views loses its request (Opus nit 1). Decision: **a loan belongs to a holder**: lend_heights requires a holder (direct callers get one), release ends only that holder's loans, ending a loan never clears another's notes; a refused request is kept and re-asked when the heights are released (latest request wins per holder). Tests: Codex 4 scenario (B survives Views drop); remount order (new Views sorts before old scope disposed → list ends sorted, no error).

## Root cause 4 — the commit validates part of the state the mapping can change
Codex 5, Opus nits 3, 4: validate everything the transaction read and will write — loan, shape, measured rows, AND anchor/scroll generation; plain reorder validates the same way (one commit function for both). Tests: mapping calls scroll_to_row(7) → reorder refused (or retried), row 7 stands; splice inside plain reorder's mapping → not lost.

## Root cause 5 — side effects run inside a check
Codex 6: inside a fork, run_due_timers / take_due must not run callbacks (timers made or due inside a fork are fork-silent, like Sender::send). Audit every other "run callbacks now" entry (after_layout queues, watchers flush, mailbox deliver, effects) for the same rule and list them in ADR-0028. Test: Codex's zero-delay timer in a check → callback not run, cell unchanged after rollback.

## Also
- Held::fork_policy enforced, not text: a checkable `fn forks(&self) -> bool` (or policy enum) + debug assert in Bound::set while forking (Opus nit 2).
- Minor: drop large reordered heights off the UI thread or document; FocusRoot::drop never leaks on a busy borrow (defer); ADR-0028 COUNTS text; Views::failure doc.

Each fix: a test failing without it. Checks: fmt own files; clippy own files (--no-deps); cargo test -p gui --lib -- engine:: list:: scroll:: clock focus access holder reactive; --test process_state; cargo test -p primitives; shadcn; GUI_COLD_CHECK=1 gui lib narrow. Report: evidence then per root cause fix + test.
