# BASELINE-STALE r1, Claude review (copied by the orchestrator)

PASS. No IMPORTANT finding in scope. The repro `crates/gui/tests/repro_bs_claude.rs` was run plain and cold, then
deleted.

- **Propagation two levels up, on all four schedules.** The shape: a baseline row over a box and a list of n
  boundary rows. Row 0's label moves its first baseline but not its size or overflow.
  - n 4: new rule 50 calls / 11 misses, live == cold. The old rule: 19 / 5, live != cold.
  - n 300 (crosses BATCH_NODES): 346 / 11, live == cold. The old rule is wrong there too.
- **No regression when no baseline moves.**
  - The shape: root > P > [sibling text, boundary B]. Before B's same-size edit: nothing, a 400→500 resize, or
    growing the sibling.
  - New and old both give 3 calls / 2 misses in all three cases.
  - The fallback when no answer is found (propagate) was not reached by these triggers.
  - Codex's finding 1 does reach it, through a different cache-hit path.
- **The task's tests** pass 3/3 plain and cold; the cache unit test passes 1/1.

## NIT (filed, owner L2F, long-term): a baseline move nobody reads costs work for every row of a long list
- **Where:** `relayout` (mod.rs), `outer |= … !answers_as_before(&b, &out)`. It compares the whole answer, not what
  the parent read.
- **Why it happens:** a flex column takes its baseline from its first item only, so a middle row's baseline move is
  read by nobody. The new rule still reruns the whole column.
- **Measured:** list n 100, row 50: new 123 calls / 9 misses vs old 19 / 5. List n 1000, row 500: 1023 / 9 vs 19 / 5.
  Both are correct.
- **Possible fix:** record per child whether the parent read its baseline, as `parent_use` records a fixed size.

## Probes with no finding
- **Q1, fields compared:** the parent reads size, baselines, margins, collapse-through, the `oof_*` fields, and
  overflow (only through the union).
  - Boundaries never collapse margins.
  - `oof_candidates` is empty on this path.
  - A scroll container's `child_first_baseline` still reads the baseline, clamped.
- **Q2, `final_answer`:** it is kept past a clear. If a different question was asked, it returns `None` and the change
  goes up, which is conservative.
- **Q5, referee:** independent (class 11). The broken variant is test-only and compiles to `false` otherwise.
- **Allocation:** the `LayoutOutput` clone does not allocate.

**OUT-OF-SCOPE NIT:** profile attribution (`run()`, mod.rs ~2385) has a third "same answer" judgement
(`output == *old`, `same_output`) that includes scrollable overflow.
