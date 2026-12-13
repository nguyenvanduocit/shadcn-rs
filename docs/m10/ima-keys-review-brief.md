# IMA-KEYS r1 review brief

This is an engine-lane review, cap 3. Codex and Claude review independently. Round 1 hunts; later rounds only verify.

## Canonical sources

- **Main brief:** `docs/m10/ima-keys-brief.md`, decision D439.
- **D440 amends D439.** Read the row in `docs/decisions.tsv` and the note `docs/research-2026-12-13-measure-bound.md`.
  - D440 withdraws D439's "0 over-bound nodes" clause and its per-axis e(v) clause.
  - It replaces the ADR-0055 §5 per-node model with the edge law.
  - The edge law belongs to the next task, IMA-EDGE (`docs/m10/ima-edge-brief.md`), together with #1127 and #1133.
  - **Do not fail IMA-KEYS for over-bound counts that the edge law now owns.**
- **Engineer's report:** `docs/m10/ima-keys-handoff.md`, which also lists the merge paths.
- **Issues IMA-KEYS closes:** #1085, #1110, #1126 and #1132.

## What to review

The uncommitted changes in the handoff's merge paths, mostly `crates/gui/src/layout/engine/*`, cover four steps:

- **K1:** one `Key::project(input, reads)`, compared with `==`, used for lookup, insertion, history, retained placement, the D397 cells and the trace identity.
- **K2:** declared reads. Every algorithm declares what it reads, and debug builds fault on an undeclared read.
- **K3:** nothing is evicted within a pass. Overflow goes to the tail, and second chance runs on invalidation or on the next pass.
- **K4:** `flex_item::content_main_size` is shared by the row path and the general flex path (#1132).
- **New failure class 62:** a key that disagrees with what the answer reads.

## Questions to hunt in round 1

1. **Over-wide key.** Can the projected key leave out an input the answer actually reads? That would let two different questions merge into one wrong answer. Check the custom-measure `MeasureReads` path, percentage block reads, and baseline reads (D430).
2. **Over-narrow key.** Can the key include an input the answer never reads? That splits one question into repeats and grows work.
3. **Declared reads.** Are they derived from the spec for each algorithm (flex, grid, block, inline, ratio, typed row/column/stack, leaf)? Does the debug fault fire on every undeclared read path, or only on some?
4. **K2's normalisation.** An unused open block limit is turned into MaxContent. Can that change an answer when a child does read the limit? Compare against Chrome 145 or the Taffy fixtures.
5. **Eviction.** Can K3's "no eviction within a pass" be broken by a pass that inserts more than 16 entries? Is memory still bounded across passes (the r2 bound of 16 per node over 1,000 resizes)?
6. **Cold check and generator.** Are both independent of the live key, and does each broken variant really go red? The variants are KeyHeight, a dropped column-wrap limit, a dropped centred line height, a forced undeclared read, and mid-pass eviction.
7. **Claimed numbers.** Verify that layout_bench 5000 shows 145,005 misses and instructions ×0.994. Verify R5 marginal growth ≤ 0 on the #1085 and #1110 chains at depths 8 to 64.

## Rules

- Read-only. You may write repros only in your own `crates/gui/tests/poc_ima_keys_*.rs`, and must delete them when done.
- Use `SHADCN_RS_AGENT=IMA-KEYS`.
- Filtered tests only (D238).
- An IMPORTANT finding needs a code path and a repro you ran. Without a repro it is PLAUSIBLE.
- Another writer (LIST-ALLOC-SLUG) is editing `crates/gui/src/list` and `gpu/slug.rs`. That work is out of scope.
- Give the verdict as PASS or FAIL.
