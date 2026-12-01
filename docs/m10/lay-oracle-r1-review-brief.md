# LAY-ORACLE round 1 review (engine lane, cap 3)

Read first:
- `docs/m10/lay-oracle-r1-brief.md`;
- `docs/m10/lay-oracle-r1-report.md`;
- `docs/research-2026-12-01-lay-oracle.md`;
- issues 240 (Taffy oracle regressions) and 235 (debug cold stack overflow) in `docs/issues.tsv`;
- ADR-0042 and D124, D127–D129 in `docs/decisions.tsv`.

The changed files:
- `crates/gui/src/layout/engine/*`, `layout/patch.rs`, `layout/referee*`;
- `crates/gui/tests/{block,flex_columns,flex_rows,flex_wrap,grid_rows}.rs`.

Out of scope:
- the doc comments and `testing` cfg gates in these files, which were added for the API task;
- other tasks' changes.

Round 1 hunts. Later rounds verify only.

## Check

1. **Issue 240: the root cause.**
   - The report says a missing out-of-flow reposition request in `finish_settle` let an absolute box skip re-placement when it lost the cached answers needed to verify an edit.
   - Is that the real rule that broke since LAY-OVERFLOW (`1b473264`) and LAY-DIRTY (`3dae0ce5`), or a symptom?
   - Do all 7 seeds come from it, including baseline alignment and flex-wrap?
   - Is there any skip or tolerance added to the oracle comparison instead of a fix? There must be none.
   - Look for other paths with the same omission: a relayout that keeps a cached answer, an absolute child under a dirty-indexed parent (LAY-DIRTY's changed-children index), overflow clip and scroll containers.
2. **Issue 235: the stack overflow.**
   - The recursion in `hold_layers`, `patch_children` and `patch` no longer has a 53 KB frame, or is iterative.
   - Depth 120 on an 8 MiB stack and the debug cold `stress --run tree` pass.
   - What is the new depth limit? Try 1,000 levels in debug.
   - The behaviour is unchanged: identity, order, layers and presence.
3. **Counters.** All 117 layout counters are identical, and `score.py --measure` shows no rise.
4. **Generator.** The seeded layout generator gained the step kinds that exposed 240. A broken variant, with the assignment removed, fails it. Its referee is the Taffy oracle and the cold rebuild, both independent of the live path.
5. **Failure classes.** Probe the classes this touches: layout invalidation and caching, identity across change, and out-of-flow placement. Name them.

## Rules

- Read-only on source.
- PoC files: `poc_<tag>.rs` (Codex) or `repro_<tag>.rs` (Claude). Create them only with Write/Edit, and delete them before replying. No Bash file writes, no logs.
- Run narrow tests, plain and with `GUI_COLD_CHECK=1`.
- An IMPORTANT finding needs a code path and a repro that was run.
- Verdict: PASS or FAIL.
- Codex writes `docs/m10/lay-oracle-r1-codex.md`. Claude replies in text.
