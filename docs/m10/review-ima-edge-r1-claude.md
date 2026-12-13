# IMA-EDGE (IMA-EDGE-A) r1: Claude review

**Verdict: FAIL.** One IMPORTANT finding.

## IMPORTANT F1: a row-wrap stretch uses the forwarded height as a child's known height and does not record the read (class 62, D446)

**Class.** Systemic. A container counts a forwarded height as read in two ways only: through a style rule (`child_totals[3]`), or through a LIMIT bit the child recorded. When the parent's own stretch turns the forwarded value into the child's known height, the child records HEIGHT, not LIMIT. Nothing carries that read back up to the parent.

**Code path.**
1. `flex.rs:456-459`: `preliminary` takes the available height through `inputs.forwarded_height()`, which records nothing.
2. `flex.rs:479-484`: the limit is consumed only for a column, or when `child_totals[3] != 0`.
3. `mod.rs:1567-1584`: `intrinsic_block` comes from style and requires a single-line row. Under a row-wrap it is therefore always 0.
4. `flex.rs:1002-1033` (`determine_flex_base_size`): in a multi-line row, `definite` is false. A stretched item without a ratio still gets `ckd.set_cross(cross_axis_available_space)`, so the forwarded value becomes the child's known height in the basis probe.
5. `flex.rs:1180-1188` (`View::answers`): the basis probes propagate no reads.
6. `flex.rs:1927-1933`: the cross probe propagates only the child's LIMIT bit. A typed child reads no available height, so it never sets LIMIT, but its width depends on its known height through a stretched column-wrap child.
7. Result: the row-wrap's run mask lacks LIMIT, and a later question at a different available height hits the first entry.

**Repro** (`poc_ima_edge_claude.rs`, now deleted). Tree: R = flex row wrap → T = `N::row(.., |r| r.hug(W))` → W = flex column wrap with min-height 0 and four `sized(10, 20)` children. Two `ComputeSize` Both questions with available heights 40 and 80, asked in one `question_pass` in both orders, each compared with `cold_answer`. Plain and `GUI_COLD_CHECK=1` give the same output:

```
single-line row > typed row > column-wrap: [40, 80]: cold [10×80, 10×80] live [10×80, 10×80]
row-wrap > typed row > column-wrap: [40, 80]: cold [20×80, 10×80] live [20×80, 20×80]  <-- MERGED
row-wrap > typed row > column-wrap: [80, 40]: cold [10×80, 20×80] live [10×80, 10×80]  <-- MERGED
row-wrap > column-wrap: cold [20×80, 10×80] live [20×80, 10×80]   (both orders correct)
```

**What the repro does not show.** I could not turn this into a stale layout through a real parent across passes. A parent row going from height 40 to 80, and an absolutely positioned row-wrap inside a flex, block or grid parent, both matched the cold tree. The bug shows today when one pass asks the same row-wrap two such questions.

**Fix direction.** Record the read where the value is used: when `set_cross` takes the forwarded value, call `consume_limit()` if the child recorded HEIGHT. Alternatively, have the basis probe propagate the child's HEIGHT bit as LIMIT whenever the known cross was forwarded. Then add the multi-line-row and typed-child shapes to the D446 generator.

## PLAUSIBLE
- **P1 (K2, class 50).** The refusal behaves the same in every build, and the fault names the layout, the child, both proposals and the call site. No public dispatcher exists yet (#1138, PROTO-CORE), so the threat-model cases are covered only by unit tests.
- **P2 (class 11, D449 referee).** `Lengths::tree` classifies chains from the engine's own observed questions and answers. The pinned exact list (`domain_pins_are_unique_and_reachable`, `ima-edge-d449.tsv`) makes a class change fail, and the handoff shows a swapped pin going red. I did not try inflating lengths.

## Verified
- **#1153.** `layout_bench 5000` reports 140,005 misses and 60,000 leaf measures on the sequential and parallel schedules. The trace tests still record.
- **Mutations and gates.** 12/12 pass in release, plain and cold: the 4 mutations, eviction without a re-ask, domain pins, the strict domain boundary, `forwarding_height_requires_a_reader`, both grid baseline tests, and both trace tests.
- **Grid contributors.** `Dry::line` matches Taffy 0.15.1 (`grid/mod.rs:935-947`, `grid_item.rs:171-183`). I found no grid that picks the wrong contributor.
- **LIMIT on cache hits.** `cached()` sets `last_reads = hit.reads`, so the mask is exact on both probes.

Classes probed: 62 (F1), 11 (P2), 50 (P1), 13. Class 63 belongs to IMA-EXTENT. No new class is needed.
