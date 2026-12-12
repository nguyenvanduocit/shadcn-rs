# IMA-TRACE r1 review brief (engine lane, cap 3; round 1 hunts)

**Canonical design.** The task is defined by:
- ADR-0055 (`docs/adr/0055-a-node-answers-three-questions-each-bounded-by-construction.md`)
- decisions D416–D421
- `docs/research-2026-12-12-layout-bridge-root.md` §7, the "Rules for the next generator and referees" (around line 506), and the task row at line 561

IMA-TRACE builds the measuring tools only. It does not change engine behaviour:

| Item | What it is |
|---|---|
| R1 | A `Trace` observer outside the engine's own counters |
| R2 | An independent model scaffold, computed from the tree |
| R3 | An answer-equality referee |
| R4 | Engine variants 1–4, which the referees must catch |
| R5 | A complexity referee (marginal slope), which replaces D403's average-based tail rule (#1086), plus a pass-scoped trace (#1087) |
| 1085 diagnosis | A classification of each new question at each depth by origin (M1 / M2 / M3 / actual width) |

The engineer's report, with the diagnosis table and merge paths, is in [ima-trace-handoff](ima-trace-handoff.md).

## What to check

1. **No behaviour change.**
   - Engine answers and `LAYOUT-BENCH-MEASURE` (170,007 misses) are unchanged.
   - The trace costs nothing in release builds.
   - Check that it is debug/test-only, or that its release cost is zero by construction.
2. **Independence (class 35; this whole area looped on it).**
   - The model (R2) and the trace (R1) must not read `NodeCache` keys, counters or engine rules.
   - Inject a fabricated extra question, or a wrong count, into the live path and show that the referee catches it.
   - Constants must be derived, not calibrated from observed maxima (D417).
3. **Complexity referee (#1086).** The slope rule catches growth that averages hide. Show a synthetic O(depth) workload that D403's rule passes and R5 fails.
4. **Pass-scoped trace (#1087).** A steady pass reports zero, not the previous pass's count.
5. **The 1085 diagnosis.**
   - Is the classification sound? Reproduce at least two depths yourself.
   - ADR-0055 §"what refutes it" depends on it. If any new per-level question is at an actual final width, that is IMPORTANT and goes to the architect.
6. **Reported faults.** The handoff reports 144 cold-unequal merged pairs and 8 observations over the structural bound.
   - Are they real engine defects, filed with an owner (IMA-KEYS or IMA-INTRINSIC)?
   - Or are they artefacts of comparing fields the caller discards?
   - Unfiled real defects are a finding.

## Rules

- Read-only.
- Repros go only in `crates/gui/tests/poc_<tag>.rs` (Claude: `repro_<tag>.rs`); delete them when done.
- Use `SHADCN_RS_AGENT=IMA-TRACE` and filtered tests only (D238). No git writes.
- An IMPORTANT finding needs a code path and a repro that was run.
- End with a PASS or FAIL verdict.
