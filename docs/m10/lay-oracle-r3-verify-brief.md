# LAY-ORACLE round 3 verify (engine lane, final round under the cap)

Read first:
- `docs/m10/lay-oracle-r3-brief.md`;
- the "Round 3" section of `docs/m10/lay-oracle-r1-report.md` (~line 115);
- `docs/m10/lay-oracle-r2-claude-seed212.md`.

The round 3 changes are uncommitted, in `layout/engine/*`, `layout/referee*`, `patch.rs` and the oracle tests. API's uncommitted round 2 edits are out of scope, except step 0: the visibility of the 17 layout types.

This round verifies only; do not hunt. Check:

1. **Issue 248.** A style edit on a child that stays absolute now updates its in-flow siblings.
   - Rerun seeds 212 and 470, and your own generator at 1,000 or more seeds, plain and with `GUI_COLD_CHECK=1`.
   - Is the root rule right? The report says an absolute child's percentage-width dependency now invalidates its parent's intrinsic flex layout. Check this against Taffy and CSS. Is it the full set of inputs the parent's pass reads (width, height, padding, border, overflow, inset), or only width percentages?
   - The broken variant: the old decision restored reproduces 212 and 470.
2. **Issue 246.** The identity referee pairs each layer with its declared static place, one-to-one.
   - `SEED=10 ITERATIONS=1 cargo test -p gui --lib seeded_structural_edits_keep_every_declared_nodes_id` passes.
   - An injected ID swap is still caught.
   - Was the referee the culprit, or does the engine have an identity bug? Check the report's evidence.
3. **Step 0.** The 17 layout types follow D166–D168, and the snapshot gate is clean.
4. **No collateral damage.**
   - The 117 layout counters are unchanged.
   - The 5 oracle files and `cargo test -p gui --lib layout` pass, plain and cold.
   - The 244 fix still holds.

## Rules

- Read-only on source.
- PoC files: `poc_<tag>.rs` (Codex) or `repro_<tag>.rs` (Claude). Create them only with Write/Edit, and delete them before replying. No Bash file writes, no logs.
- An IMPORTANT finding needs a code path and a repro that was run.
- Give FIXED or NOT FIXED for each finding from round 2, then PASS or FAIL.
- Codex writes `docs/m10/lay-oracle-r3-codex.md`. Claude replies in text.
