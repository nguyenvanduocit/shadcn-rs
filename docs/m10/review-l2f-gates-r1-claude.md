# L2F-GATES r1: Claude review

**Verdict: PASS.** No IMPORTANT findings. There are 2 PLAUSIBLE notes and 5 NITs. The repro file is deleted.

## Runs
- **Generator, scaling test and both referees:** 4/4 in 135 s, debug.
- **Gate tests:** 8/8.
- **`issue_1085_…`:** red as filed, CSS-first only. It is x1.17 from depth 12 to 24 on all four schedules; typed-first
  is x0.96.
- **`issue_1084_…` in release:** `Passes` counts nothing in release.
  - On all 31 skipped seeds × 24 steps × 4 schedules, these all hold: the model, cold boxes, overflow, boxes across
    schedules, and misses.
  - So the skip hides no cold-check failure today.
- **`layout_bench 5000 measure`:** 170,007 on both schedules.
- **score.py:** `layout_misses` is in EXACT. A rise is a REGRESS; a drop becomes the new baseline.
- **Repro 1:** 7 all-CSS shapes on four schedules, 0 slipped repeats.
- **Repro 2:** per-chain depth profile at depths 12, 24, 36 and 48. Results are under P1.

## Answers to the brief
- **(a)** is sound in a bridge region. One width under two keys is caught by the (b) cell.
- **(b)** is the stricter reading where a width reads no height.
- **(c)** counts widths from measures, and heights from measures and probes. PROBES was raised from 5 to 10.
- **The 1084 skip** removes exactly the 31 logged seeds, and the boundary referee's exclusion is justified.
- **G4** compares the whole `Passes` of every node at every step, including parallel and parallel-reverse.
- **The G1(a) ratchet** is a real gate.
- **D403:** the chain period is 2, so depths 12 and 24 are both in phase.
- **Engine behaviour is unchanged:** the edits are check code under `cfg(debug_assertions)` or `test`/`testing`.

## PLAUSIBLE

**P1 (long-term): the tail rule compares averages, and that halves the growth it gates.**
- With linear growth b per level, the ratio is (a+11.5b)/(a+5.5b). That stays at or below 1.05 while b ≤ 0.0087a.
- Today every chain agrees with its marginal cost:

  | Chain | Average at 12 / 24 / 48 | Marginal | Gate |
  |---|---|---|---|
  | fr-grid chain | 5.16 / 5.34 / 5.52 | — | passes |
  | ratio CSS-first | 6.26 / 7.30 / 9.11 | 8.4, 10.4, 11.5 | fails, x1.17 |

- This is the decision's wording, so it goes to the architect.

**P2 (minor): the reads-height clause of D398 has no broken variant that it catches.** It is short-lived, because
L2F-BASELINE removes the exemption.

## NIT
1. **The 1084 skip is unconditional, so it also drops the cold, model and G4 checks for those seeds.** A cold failure
   from another task's engine change would go unseen. Run them with every check except `check_passes`.
2. **(b) and (c) are proven only with hand-fed counters.** G1(a) was never shown red with an engine variant.
3. **Gates narrowed:**
   - the tree root is no longer held to one layout;
   - (a) does not cover CSS nodes under a CSS parent;
   - the typed-first ratio chain is now ungated.
4. **ADR-0027 wording:**
   - the "What keeps CSS" baseline row does not note that D402 supersedes D398;
   - the (d) bullet still says "2 to 20" before the D403 amendment.
5. **`KEPT = 20` acts as a fixed cap** inside the range D397 allows. This is consistent with rule 5.
