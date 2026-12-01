# LAY-ORACLE round 2 verify (engine lane, cap 3)

Round 1 is committed in 787d97ec. Round 2 fixes issue 244. Read these first:
- `docs/m10/lay-oracle-r2-brief.md`;
- the "Round 2" section of `docs/m10/lay-oracle-r1-report.md`;
- the research note section "flow membership after a position switch".

Changed files (uncommitted):
- `crates/gui/src/layout/engine/*`, including the new `position_tests.rs`;
- `layout/patch.rs`;
- `crates/gui/tests/{block,flex_columns,flex_rows,flex_wrap,grid_rows}.rs`;
- `crates/gui/tests/common/positioned_edits.rs`.

The tree also holds the API task's large in-flight edits: D165/D166 setters, visibility and snapshots. They are out of scope. If they break a build you need, report it; it is not a LAY-ORACLE finding.

This round verifies only; do not hunt. Check:
1. **Issue 244 is fixed at the root.**
   - A box's own out-of-flow membership is now separate from "the subtree contains positioned boxes".
   - A switch of the box's own position notifies its parent as a membership change and drops the parent's item memo.
   - Both paths do this: bulk `settle` and indexed `settle_child`.
   - Rerun the original fixed-tree repro (Block and Grid parents, Static↔Absolute) and the seeded generator at 400 or more seeds, plain and with `GUI_COLD_CHECK=1`.
2. **The broken variant.** With the old `had_oof != self.oof` comparison restored, the new generator fails. The report says seed 3, step 7.
3. **The `oof` sweep table in the report.** Is each remaining use reading the right meaning?
4. **Round 1 NITs:**
   - the 240 positioned step runs in all five oracle files and all three schedules;
   - the held-layer Box allocation is gone (20 → 19).
5. **No collateral changes.**
   - The 117 layout counters are unchanged.
   - `Node::passes`, `NodeCache::passes` and `engine::Passes` are gated behind `testing`, and the default `cargo build -p gui` gives no warnings.

## Rules

- Read-only on source.
- PoC files: `poc_<tag>.rs` (Codex) or `repro_<tag>.rs` (Claude). Create them only with Write/Edit, and delete them before replying. No Bash file writes, no logs.
- Narrow tests: `cargo test -p gui --lib layout`, the five oracle files, and your repro.
- An IMPORTANT finding needs a code path and a repro that was run.
- For each round 1 or round 2 finding, give FIXED or NOT FIXED, then an overall PASS or FAIL.
- Codex writes `docs/m10/lay-oracle-r2-codex.md`. Claude replies in text.
