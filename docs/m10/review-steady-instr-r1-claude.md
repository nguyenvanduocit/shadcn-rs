# STEADY-INSTR r1, Claude review (sonnet, read-only)

Verdict: **PASS**. No IMPORTANT findings.

Ran (all green, plain and with `GUI_COLD_CHECK=1` where it applies):
- `steady_instr_focus`: 1 passed.
- `pointer_scope_entry`: 19 passed.
- `gui --lib scroll_space`: 11 passed.
- Repro tests (an ancestor made invisible, an ancestor made inert, each after 20 steady frames
  with focus on a descendant): focus drops correctly. Deleted afterwards.

Key correctness:
- `publish` and `scope_chain_in` already key by `(epoch, focus_revision)`; `node_of` now trusts the
  table in the same cases, so it adds no staleness.
- `focus_revision` bumps on every non-scroll `Frame::changed` (`frame.rs:1737`); inserted,
  removed and moved nodes bump `epoch` through `changed_order` (`write.rs:813`).
- A scroll-only commit requires the node to equal the fresh one apart from its scroll
  (`place.rs:479-488`), so `shown` and focus are unchanged.
- Every `node_of` caller runs after layout.
- `phase` and every mark are gated on `feature = "testing"`; no cost or allocation in default
  builds; the `app.rs` hook rewrite keeps the evaluation order.
- No new generic closure fn.

Nits:
- The harness's focus cases (`list_1000_focus`, `flat_20x_nodes_focus`) only print; the
  1,000 vs 100,000 row gate uses unfocused pages. Only `steady_instr_focus` catches the `node_of`
  bug.
- `steady_instr_measure` is `#[ignore]`, so it needs `--ignored`.
- In a debug build the focus test reads 32,970 (40 nodes) and 33,945 (800); 2,203 is the release
  number.

Out of scope: a parse error in `path_compute.wgsl` from another session (fixed since).
