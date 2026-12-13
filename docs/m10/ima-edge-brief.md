# IMA-EDGE brief (engine lane, cap 3; engineer: codex gpt-6.3-astra xhigh)

**The decisions that govern this task:**
- D440, the edge law;
- [research-2026-12-13-measure-bound.md](../research-2026-12-13-measure-bound.md) §4–§5, which are canonical;
- ADR-0055 §1 and §3, unchanged;
- D420 (R5), D417 R1–R7, ADR-0052 §3 (class 50).

**What it supersedes:**
- §5's `2 + 2·e(v)` model;
- D421's cap text;
- D439's `e(v)`-per-axis clause.

**Prerequisite.** IMA-KEYS r1 is merged. This task starts after the merger answers (one writer at a time, D340).

**Issues:** #1127 and #1133, re-homed from IMA-KEYS and ARCHITECT. #1098's cap text is drafted here, and applied in
IMA-GATES.

## The invariant

For every pass, parent `P` and child `c`:
- **E1.** `W(c) ≤ W(P) + k_w(alg P)`
- **E2.** `Q(c) ≤ Q(P) + k_q(alg P)·W(P) + 1`

**`Q`** counts distinct runs in the pass store that can ask a child a `Measure` or a `Layout`. That is the
`Measure` and `Layout` runs, plus a column-wrap's `Intrinsic` traversal. **`W`** counts their distinct inline
components.

**`k_w`** counts the inline values the algorithm asks a child that do not vary with its own inline proposal.
**`k_q`** counts the probes per own inline size that do not vary with its own block proposal. Each table value
cites its code path and spec step. No value is set from an observed maximum.

## Work

**K0. Report only, with no engine change except the counters.**
- Add pass-scoped `Q` and `W` per node, behind the test feature, and the trace referee in
  `crates/gui/tests/typed_layout/`.
  - The referee keeps its own table, keyed by `Desc` kinds, and imports no engine modules (R2).
- Run E1 and E2 over 674 seeds × 24 edits × 4 schedules, plain and cold.
- Report every violation with:
  - the parent's algorithm;
  - both question lists;
  - the run that asked two proposal-dependent questions.
- Report seeds 2000001, 3000000, 45, 250 and 25 by name.
- **Stop if** a violation's two questions are both needed by the CSS spec *and* Chrome lays out both. That goes
  to the architect with the spec step (D440 revisit 1).

**K1. Fix each violation in its algorithm, never in the table.** The expected case is the flex row's baseline
question at the hypothetical height (`flex.rs:1942-1995`).
- Ask the hypothetical-cross probe as `Both` at an indefinite block size.
- Take the baseline from that answer, as Blink does (`flex_layout_algorithm.cc:1599-1609`).
- Any other violation is moved to an indefinite-block probe, or to `Intrinsic`, in the same way. Each fix gets a
  test that fails without it, on that edge.

**K2. The check when a question is asked.**
- `View::child_layout` checks E1 and E2 against the engine's own table.
- Debug and test builds fault with the algorithm, the call site and both lists.
- The generator compares the engine table with the referee table on every tree.
- Release-mode refusal (ADR-0052 cap, class 50) is IMA-GATES's work. Its counter budget goes to
  performance-dx-lead first.

**K3. Delete the model:**
- `reads.rs` `measure_bounds`/`collect_bounds`, and the `proposals` fields used only for them;
- `ima::bounds`, `walk`, `reads_block` and `reads_width_from_height` where only the model uses them;
- the model == engine assertion in `keys::generated_proposal_sources`. That test becomes the edge report.
- Then add ADR-0055 §5, §6 and revisit 3 text from the research note §10.

## Failure-class tests, red first

- **Class 50 (a question past the cap).** Each of these must fault at depth 3 in the engine and in the referee:
  - `2w`/`2w+1` per run (ADR-0052's generator case, depths 1–5);
  - `h`/`h+1` per run at one width.
- **Class 11/35 (a referee that agrees with the bug).** With `k_q(typed column) = 0` in the referee table,
  generated trees must fail. Golden trees pin each table row: a three-level chain per algorithm, with
  hand-computed `Q` and `W`.
- **Class 62.** Unchanged, and stays green.

## Generator edit

- `generated_chains` gains every ordered pair of container kinds:
  - typed row, column and stack;
  - flex row and column;
  - row-wrap and column-wrap;
  - grid and fr-grid;
  - ratio, baseline row, and a percentage-height child.
- Each pair runs at depths 8, 16, 32 and 64 on four schedules.
- R5 judges marginal slope, keeping its "+1 per 16 levels" variant.
- The generator also gets the two doubling test layouts as rare edits.

## Acceptance

- E1 and E2 report 0 violations over 674 × 24 × 4, plain and cold.
- The doubling variants fault at depth 3, and the table perturbation fails.
- R5: slope ≤ 0 within resolution on every chain pair, or an architect finding naming the growing edge.
- R3: 0 unequal merges. 0 repeats. 0 second layouts.
- `layout_bench` 5000 cold:
  - misses at or below the IMA-KEYS value;
  - instructions within ×1.01, interleaved, on a quiet machine.
- Chrome goldens, the 661-case ratio matrix, the 6,688 Taffy fixtures and the five Taffy oracles stay green.
- #1127 and #1133 are resolved with the K0 lines for their seeds.

## Out of scope

- Deleting D084–D095 and D397, and making the law a release cap: IMA-GATES.
- Performance-only rules, such as Blink's size-based reuse of a fixed block size equal to the open answer. These
  are proposed separately to performance-dx-lead. They are not part of the bound.
