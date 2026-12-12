# L2F-GATES r1: Codex review (paseo e3bde15b)

**Verdict: FAIL**

## Findings

**1. IMPORTANT: the 1084 skip drops the cold checks along with the count (typed_layout.rs:4191).**
- **Repro:** the generator with `TYPED_FROM=2000009 TYPED_SEEDS=2000010` passed in 0.00 s.
- **Cause:** the filter removes the only seed asked for before `four_schedules` runs.
- **Effect:** all 31 listed seeds lose their live-vs-cold, overflow and G4 checks at every edit.
- **Wanted:** keep those checks running, and isolate only the known #1084 pass faults.

**2. IMPORTANT: the D398 exemption accepts an absolutely positioned child (typed.rs:610).**
- **Repro:** `poc_absolute_child`. An absolutely positioned child with a percentage height, under a baseline flex
  row, ran layout twice, and `check_passes` accepted it.
- **Why this is wrong:** flex excludes out-of-flow children before the baseline step (flex.rs:805), so the
  exemption can never legitimately apply to them.

**3. IMPORTANT: the 1085 ignore also removes the typed-first chain, which passes (typed_layout.rs:6738).**
- **Result of the ignored test:**
  - CSS-first fails at 1.17× for both misses and measures, on all four schedules.
  - Typed-first passes at 0.96× and 0.91×, on all four schedules.
- **Effect:** the active gate covers neither order, so the passing typed-first workload is no longer protected.
- **Wanted:** keep typed-first active and ignore only CSS-first.

**4. IMPORTANT: the tripwire counts the `MinContent` keyword as a finite height (cache.rs:685).**
- **Repro:** `poc_intrinsic_height` recorded 8 distinct finite probe heights plus `MinContent`, and `Passes::fault`
  reported 9 finite heights.
- **Cause:** the predicate counts every kind except `MaxContent`.
- **Reach:** reproduced at the counter API. Codex did not find a generated tree that produces this trace.

**PLAUSIBLE: the depth-tail comparison mixes text workloads and admits slow growth (typed_layout.rs:5652).**
- **Text workload:** the container kinds are in phase at depths 12 and 24, but `label(depth)` repeats every 7. At
  depth 12 the terminal label has six words; at depth 24 it has four.
- **Slow growth:** with only two points, a cost of `100 + log₂(depth)` gives 1.010× and passes.
- No flipped verdict was shown.

## What held
- **The G1(a) ratchet works.** With synthetic harness output against the recorded baseline, `score.measure` accepted
  170,006 and 170,007 misses and reported REGRESS at 170,008.
- The repro file was deleted.

## Round 2 verify (Codex, same agent)

**Verdict: PASS. All four round-1 findings are fixed.**

1. **The #1084 skip.** Seed 2000009 runs all 24 steps on all four schedules and passes. The broken boundary is still
   caught: seed 3000000, step 19, box 138 at y 225 live vs 257.5 cold.
2. **The absolute child.** The gate now reports `2 layouts (1 allowed)`. The two-pass case is filed as #1087.
3. **The typed-first chain.** It is back in the active gate and passes at 0.96× and 0.91×. CSS-first still fails at
   1.17×, as filed.
4. **MinContent.** It no longer counts as a finite height; a ninth finite height still trips the gate.
