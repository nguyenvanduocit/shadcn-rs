# HIT-TABLE-MEASURE r1: merged review (2026-12-11)

Brief: docs/m10/review-hit-table-measure-r1.md. Verdict: **FAIL**, one IMPORTANT finding (from Codex). Claude returned PASS with NITs.

## Codex (334a5250): FAIL. Full report: docs/m10/review-hit-table-measure-r1-codex.md

**C1, IMPORTANT, class 11 (measurement independence) and class 45 (scope).** The `list wheel compositor` row includes the UI hover check that runs after presentation.
- On the second 4 px wheel event, the harness counted 34 candidates and 2 placements.
- The compositor's dispatch, composition and presentation alone counted 0 and 0.
- Walks and builds were 0 on both paths.
- Code path: `hit_table_measure.rs:163`, and the UI convergence call at `app.rs:3810`.
- Fix: end the compositor measurement at presentation, and count the UI hover in its own row.

**NIT:** the engine-local slot is boxed the first time a thread touches it (`engine.rs:572`). After that, the counters do not allocate.

Codex confirmed the rest:
- All 9 rows reproduce.
- Issues 956 and 957 are real.
- The 936 fix keeps spaces that have both finite and loose boxes.
- The generator check is independent of `spaces_at`.

## Claude (reviewer): PASS (its report, which it could not write itself)

Runs:
- The harness gives identical counts in release, release cold and debug cold.
- The 9 clip tests pass, plain and cold.
- A repro confirmed that each compositor wheel step returns `Scrolled` and presents a new frame on the same commit. The 0/0 comes from the real compositor path, and the window stays at 0..38, as issue 957 says.
- After every transform-only zoom step, `hit_presented` agrees with a fresh `hit`: 0 mismatches over 10 steps and 4 points.

NITs:
1. **The 0/0 assertions can pass vacuously (class 28).** The harness drops `s.wheel`'s return value and never checks that a frame was presented. Inside the counted step, assert that `presented().frame` went up while `commit` stayed the same.
2. **A real app may build the index twice per table** (long-term). `HIT_INDEX` is cached per thread, and the render thread and the UI thread each build their own. Headless runs share one index. File this as input to T3.
3. **The generator check is structural only.** Also run `spaces_at` at sample points and assert the result has no duplicates.
4. `docs/m10/measures.tsv` has no HIT-MEASURE rows yet. The next `score.py --measure --write` adds them.

## Fix decisions (r2)

- **D1 (C1): one scope per row.**
  - The `list wheel compositor` row counts only from wheel dispatch to presentation: compositor dispatch, composition and presentation.
  - The UI hover that runs after presentation becomes its own row, e.g. `list wheel compositor hover`.
  - Do the same split for any other row where a UI convergence follows a compositor-only frame.
  - The compositor-only row must be 0 candidates and 0 placements, as Codex measured. If it is not, explain why.
- **D2 (NIT 1):** in every row that claims a compositor-only or transform-only frame, assert inside the counted step that a frame was presented (`presented().frame` went up) and that `commit` did not change. Assert that `s.wheel` returned `Scrolled`.
- **D3 (NIT 3):** the generator also samples `spaces_at` and asserts there are no duplicates.
- **NIT 2:** file it with `guard.py issue`, owner T3 (HIT-TABLE-INCREMENTAL) or performance-dx-lead, and cite `compositor/mod.rs:2420`.
- **NIT 4:** none. The counts are recorded through `tools/measures.txt`.
- **Codex NIT:** none.
