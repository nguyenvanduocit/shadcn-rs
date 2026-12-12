# IMA-TRACE r1 — Claude review (round 1 hunt; saved by the orchestrator)

**Verdict: FAIL.** There are two IMPORTANT findings, both in R3. The rest holds:
- no engine behaviour change;
- the pass-scoped trace works;
- R5 catches growth that D403 passes;
- the 1085 diagnosis reproduces.

## IMPORTANT

**I1. R3 does not see a merge made by the D372 known-height derivation (class 11).**

Code path:
- `cache.rs` `NodeCache::get` ComputeSize miss calls `answer_at_known_height(...)` and maps it to `Hit { output, source: *input }`. That source is the request, not the entry that answered.
- `mod.rs` `Node::cached` puts `hit.source` into `trace.served`.
- `trace.rs:182-186, :206` records `key: TraceKey::observed(&representative)` = `Key::of(request)`.
- `ima.rs:115-135` judges merges only among questions that share a key. It never compares a hit's live answer with the cold answer to the hit's own question.

This is the research note's §5 row 2 again ("a merge the engine got wrong is invisible").

Repro `r3_misses_a_broken_known_height_merge` (a `Tall` leaf, seed-250 questions):

| Variant | q3 | live answer | cold answer | unequal merges reported |
|---|---|---|---|---|
| `Precision::On` | ran | 84 wide | 84 wide | 0 |
| `Precision::Broken` | did not run | 21 wide | 84 wide | 0 |

Fix:
- The hit reports the source input of the entry that answered.
- R3 compares every hit's live answer with the cold answer to its own question.

**I2. R3 compares fields the caller discards.**

Code path:
- `ima.rs:43-79` `same_answer` compares height bits whatever the axis.
- `Key::answers_at_width` soundly answers a Horizontal probe at any height when the width reads no height.

Repro `r3_flags_a_sound_width_probe_merge`: a leaf 50 wide whose height is the available height, probed for width at heights 100 and 200, is counted as 1 unequal merge.

Seeded report `[8, 36, 5660, 144]`: at all 104 affected nodes, the first unequal pair includes a Horizontal question:

| Pair | Nodes |
|---|---|
| H vs H | 64 |
| Both vs H | 36 |
| H vs H in ContentSize | 4 |

So the 144 are not shown to be defects, and none is filed. Fix: compare only what each question asks:
- width for H;
- height for V;
- the whole size for Both;
- the placements for a layout.

Then re-run the report and file what remains under IMA-KEYS.

Proposed failure class: "A referee that judges fields the contract leaves free."

## MINOR
- **M1.** The typed-first `fr grid > flex row > flex column` chain grows by marginal +0.080 per node per level, and per node +0.061, on all four schedules. D403 passes it, and no issue is filed. This is #1086's own symptom.
- **M2.** R5's per-node test estimates the fixed cost from the first interval with a threshold of `f64::EPSILON`. As a result:
  - a single one-off +1 at depth 32 fails it;
  - `grid(auto 1fr)` and `flex col > row > col` show per node about +0.025 while their marginal slope is negative.

  This will be wrong once IMA-GATES gates on it (class 20/28).
- **M3.** The R2 import lint bans only `cache`, `typed` and `gui`. `use super::{check_passes, Passes, TraceKey, ROOT_FINITE_CEILING}` passes, and `ima.rs` reads `q.key` (Key::of) through `super` (class 14).
- **M4.** The diagnosis has no M2 branch: a layout under an intrinsic ancestor is labelled M1, and any other layout is labelled actual. So "M2 zero" holds by construction. That is fine for RATIO_CHAIN, which has no baseline, but the note should say so. Separately, `inline.rs` `lay` never sets `trace.intrinsic_parent`.

## NIT
- A panic between setting `trace.raw` and running the measure leaves a stale raw value on the next question.
- `layout_bench` builds with `gui/testing`, so the release bench runs the observer code. Counts are unchanged; timings were not measured.

## Holding
- **No behaviour change.** LAYOUT-BENCH-MEASURE gives 170007 / 60000 on both schedules, and the trace sits behind `cfg(any(test, feature="testing"))`.
- **R5 vs D403.**

  | Work per node | D403 | R5 |
  |---|---|---|
  | 30 + d/16 | passes (x1.0244) | fails |
  | 100 + log2 d | passes (x1.0096) | fails |
  | constant | passes | passes |
- **#1087.** The epoch makes `valid()` return zeros for nodes not visited in the pass.
- **1085 diagnosis.** Reproduced at depths 8 and 20, and it matches the table. Actual-width runs are at most 2 per node at every level, so nothing sends ADR-0055 back.
- **Task tests.** 16 pass, 1 ignored.
