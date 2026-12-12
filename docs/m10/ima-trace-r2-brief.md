# IMA-TRACE r2 fix brief

**Round 1 results.** Both reviews FAIL:
- [Codex](review-ima-trace-r1-codex.md)
- [Claude](review-ima-trace-r1-claude.md)

The verdict is the same on both sides. The referees take their notion of *which question was asked* and *which entry answered* from the engine, through `Key::of`, `hit.source` and the summary that `check_passes` reads. That is class 35 again, the exact lesson of this area (docs/process-loop-breaking.md). Fix it as one rule:

> **Each referee identifies a question by its own identity, built from the request (axis, available size per axis, sizing mode, run mode). Each referee judges every delivered answer against the cold answer to its own question, comparing only the fields that question asks for. Engine keys and sources may appear only as evidence, never as the grouping.**

## IMPORTANT

1. **R3 misses a wrong derived hit.** Codex and Claude I1 both found this.
   - Problem: the D372 known-height path reports the request as the hit's source (cache.rs:1272/1330), and R3 groups answers by that key. Under `Precision::Broken` the engine answers 21 wide where the cold answer is 84, and R3 reports 0.
   - Fix: every hit reports the source input of the entry that actually answered. R3 compares each delivered answer with the cold answer to its own question.
   - Tests: Claude's `r3_misses_a_broken_known_height_merge` and Codex's `review_derived_hit`. Both must flag the merge under Broken and accept it under On.
2. **The pass referee counts two distinct questions as one repeat.** Codex found this.
   - Problem: `Trace::observe` records into a summary keyed by the engine's `Key::of` (cache.rs:627), which omits the sizing mode.
   - Fix: derive the pass verdict from observed requests, using the referee's own question identity, which includes the mode.
   - Test: `review_observer_modes`, with an InherentSize/ContentSize pair. It must not be called a repeat, and a true repeated run must still be flagged.
3. **R3 compares fields the caller discards.** Claude found this as I2.
   - Problem: a sound Horizontal probe merge is counted as unequal because its height differs.
   - Fix: compare only what the question asks:
     - width for Horizontal;
     - height for Vertical;
     - the whole size for Both;
     - placements for a layout.
   - Test: `r3_flags_a_sound_width_probe_merge` must report 0.
   - Then re-run `IMA_REPORT=1` on the seeded report. File every unequal merge that remains, with `guard.py issue IMA-TRACE IMA-KEYS ...` and given/when/then. Put the new counts in the handoff.

## MINOR (fold in)

- **Claude M2.** R5's fixed-cost estimate and its `f64::EPSILON` threshold fail on a one-off +1. Use a robust fit, for example the marginal slope over the tail, or a fixed cost taken from all intervals. Use a tolerance derived from the measurement's integer resolution, not a calibrated one. Test the one-off +1 case.
- **Claude M3.** The R2 import lint must also ban `super::` engine items: `Key`, `TraceKey`, `check_passes`, `Passes`, the counters and `ROOT_FINITE_CEILING`. `ima.rs` must stop reading `q.key`. Add a test showing the lint catches the `use super::{...}` case.
- **Claude M4.**
  - The diagnosis note states that the M2 branch is absent by construction and why: RATIO_CHAIN has no baseline.
  - `inline.rs` `lay` sets `trace.intrinsic_parent`.
- **Codex MINOR.** Each of the two over-bound fixtures gets an explicit tracking entry.
- **Claude M1.** The orchestrator files the typed-first chain growth to IMA-KEYS. Leave it alone.
- **NITs.**
  - Clear `trace.raw` on unwind.
  - Keep the bench free of observer cost if that is cheap. Otherwise note it.

## Rules

- Write failing tests first, run them filtered, plain and cold.
- Confirm LAYOUT-BENCH-MEASURE is unchanged.
- Run scoped check.sh.
- Update the handoff with merge paths and a `contract-tests:` line.
