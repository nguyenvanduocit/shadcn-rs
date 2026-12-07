You are an independent reviewer. The repo is /Users/firegroup/projects/shadcn-rs, branch m10-style. A second reviewer from another model family is reviewing the same change.

Rules:
- STRICTLY READ-ONLY. Do not edit files or change git state.
- You may run narrow tests. Never run `cargo clean`.
- Ignore churn from other agents in gpu/, compositor/, layout/ and value.rs.

## The change under review: V2
Plan row V2 (docs/plan-2026-11-21.md): CI runs every stress scenario and every `Scenario` test with the cold check; raise the seed count; add dynamic dependencies and dispose to the oracle.

Files, see `git diff`:
- .github/workflows/ci.yml: four new steps.
- crates/shadcn/examples/stress/main.rs: a new `--cold` flag that prints budgets without judging them, requires `GUI_COLD_CHECK=1`, and skips `threads`.
- crates/gui/src/reactive/tests.rs: oracle with dynamic deps and dispose. The `GUI_REACTIVE_*` vars are replaced by `ITERATIONS` through `gui::testing::seeds`.
- crates/gui/tests/seeded.rs: default 16 seeds.

The implementer mutation-proved the oracle:
- a no-op `purge_deps` is caught;
- a no-op `Effect::dispose` is caught.

Known issue: the cold check fails 2 tests in shadcn/tests/callbacks.rs (tags_input). I verified it is pre-existing; it is not V2's fault.

## Check at least
1. Does CI actually run every stress scenario and every `Scenario` test with the cold check?
   - Is skipping `threads` justified?
   - Does `--cold` hide failures it shouldn't? Examples: a cold diff, a panic, a wrong frame.
   - Is release plus debug-assertions the right build?
   - CI time: is the job acceptable?
2. Oracle soundness:
   - Does the model of dynamic deps match the engine's contract exactly? Look for false positives and false negatives.
   - Is dispose tested through both paths?
   - Is the final "graph empty" check real?
3. Seed knob: one place? Do the defaults stay fast locally? Is reproducing a failing seed documented?
4. Anything that makes CI flaky, e.g. timing-based assertions under cold check, or parallelism.

Tag each finding with a class: systemic, architectural, long-term or minor.

Final answer: PASS or FAIL, then findings ranked important or nit, with file:line. Be concise.

