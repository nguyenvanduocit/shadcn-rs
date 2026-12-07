You are an independent reviewer. This is round 2 of the review of task B0 in /Users/firegroup/projects/shadcn-rs. A second reviewer from another model family reviews in parallel; neither of you sees the other's report.

Read /tmp/m10/b0-review-brief.md first for the context, rules, scope and classes. All of it still applies: strictly read-only, and do not re-run the full verdict, bench or stress.

## Round 1 findings
Both round-1 reviewers returned FAIL:
1. Per-demo verdict scores lived only in /tmp; there was no committed per-demo floor.
2. The bench baseline rotated in /tmp, so it was not durable.
3. The gate metrics were undefined.
4. Some facts were wrong: stress has 18 scenes, not 19; the bench allocation leaders were misattributed; some numbers had no supporting artifact.

## Claims of the fix round
1. `crates/shadcn/verdict/baseline/vega.tsv` holds 389 rows (`page`, `demo`, `score`), byte-identical to `/tmp/shadcn-verdict/vega/all/verdict.json`.
2. `compare.mjs` has a new `--baseline <tsv> <verdict.json> [--full]` mode:
   - A demo below its row fails as LOWER-THAN-BASELINE.
   - A demo with no row is reported as NO-BASELINE.
   - The previous-run mode is unchanged.
3. `run.sh` runs this check for full runs and for page subsets. The check applies only to light theme, default theme and default tolerance.
4. The agent tested the comparator:
   - the real run passes;
   - a copy with one demo lowered fails;
   - a lowered subset fails;
   - the `badge` subset passes.
5. `crates/shadcn/bench.baseline.json` holds, per page, `page`, `best_p50_ms`, `best_instructions`, `allocations` and `allocated_bytes`. `bench.sh` defaults to comparing against it. `--prev` and `--dark` compare with the previous run instead, and an explicit `--baseline=` wins over both.
6. `docs/baseline-2026-11-24.md` is rewritten:
   - It defines the gates and corrects the facts.
   - Each stress number is labelled with its source run.
   - Six message-scroller drops are recorded as an open wave C regression for M15.
   - Numbers without artifacts are marked unverified.
7. `docs/plan-2026-11-21.md` now names the committed per-demo baseline (5 places) instead of `floor.tsv`.
8. Caveats the agent admitted:
   - `bench.rs` does not compare allocations automatically.
   - The instruction tolerance (5% or 200,000 instructions) is coarse for small pages, whose whole-process counts are 40–100k, so the gate only catches large changes.

## Look for
- Whether the new compare mode really fails on a lowered demo. Check the code paths, including the subset runs, and whether skipping the check for dark mode, other themes or other tolerances leaves a hole for the later tasks.
- Whether the round-1 findings are actually fixed.
- **Caveat 8: is the bench gate good enough to be called a gate?**
  - Instruction counts of 40–100k under a 200k absolute tolerance can never fail.
  - Allocations are not compared at all.
  - Decide whether this is IMPORTANT for B0's scope ("the baseline must serve as a regression gate"), and if so, what the minimal correct fix is. For example, a relative tolerance, or an automatic allocation comparison in `bench.rs`.
- Any new error in the doc's numbers.

## Final answer
Give the verdict, PASS or FAIL, then the findings ranked important / nit / out-of-scope, each with its class, file:line and the concrete issue. Be concise.

