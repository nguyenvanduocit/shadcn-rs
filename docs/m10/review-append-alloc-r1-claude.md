# APPEND-ALLOC r1, Claude review (saved by the orchestrator)

**Verdict: PASS**, no IMPORTANT findings.

## What was run (SHADCN_RS_AGENT=APPEND-ALLOC)
1. Repro `crates/gui/tests/repro_append_alloc_claude.rs` (deleted): HEAD's `Rtree::pack` vs the working tree's, copied
   word for word, compared (items, every node bit for bit, level ends) on 1,308 seeded inputs: sizes 0, 1, 2,
   15/16/17, 31/32/33, 255/256/257, 271/272/273, 4095/4096/4097 and 200 random sizes < 5000; equal-width rows, identical
   boxes, ±0.0 zero-size boxes, ±f32::MAX boxes (centre overflows to ±inf), 3e-5-tall rows, random boxes with zero
   width or height; members in table order and shuffled. Allocations counted through `gui::heap::Counting`.
   ```
   (n, new allocations, old allocations): [(0, 1, 1), (1, 3, 4), (16, 3, 4), (17, 3, 8), (100, 3, 9), (700, 3, 17), (3000, 3, 35), (4096, 3, 38), (4097, 3, 43), (65537, 3, 123)]
   old == new on 1308 inputs
   test result: ok. 2 passed; 0 failed
   ```
2. The task's tests, plain: `an_edit_of_one_big_space_packs_it_in_allocations_independent_of_its_boxes` (13/12/12, strict
   equality across n); `rows_appended_and_inserted_into_one_big_space_are_found_as_a_fresh_index_finds_them` (480 steps,
   12,952 points); `the_referee_catches_an_index_that_forgot_to_place_a_row_put_in` (113/31/113). 10/10.
3. Cold: `GUI_COLD_CHECK=1 cargo test -p gui --lib -- clip::` 49/49.

## Checked
- Same tree: total order (distinct first fields); ±inf centres sort under total_cmp as before; in-place write of node c
  into below[c] is safe (run c starts at 16c ≥ c); count = min(under − first, 16) matches chunk.len(); empty tree gives
  ends = [0], no root; expected_cost root from nodes.last().
- Hit correctness: query_levels, visit, refit and Placement.levels read through `level()` using `ends`; refit builds
  levels in order. clip:: cold green.
- Pre-sizing exact (total, depth, loose, Grouped::of count before fill).
- No panics (`.get` + `unwrap_or(&[])`), no unsafe, no new closure-generic fn.
- Classes 4, 11, 13, 28, 45 probed; no new class.

## Findings
- [NIT long-term] crates/gui/src/clip/index_gen.rs (`judge_growth`): a pack that builds a valid tree but not in STR
  order would pass (equality shares `Rtree::pack`); only FRAME-MEASURE `hit_visits` pins packing quality. Fix: one
  unit test pinning `hit_visits` or node order for a fixed table.
- [NIT] handoff results lack a `contract-tests:` line (D375); put it in the merge message.
- [NIT] crates/gui/src/clip.rs:1222 (`SpaceTree::pack`): collect after filter grows by doubling with the number of
  spaces; pre-existing, not on the append path.

## Out of scope
- frame_slot_measure red at 119/123/125 vs 97/102/104 (D383, performance-dx-lead).
- engine_cost append residual +8 spread, within D382.
