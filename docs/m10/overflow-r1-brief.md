# LAY-OVERFLOW r1: build brief (architect, 2026-11-30)

This is an engine-lane task under D122, with cap 3. The contract is in
[ADR-0042](../adr/0042-overflow-is-not-a-layout-answer.md). It closes issue 145 (and its duplicate in
`docs/issues.tsv`, filed under task LAYFIX for M12).

## Research note

The peer research is ADR-0042's section "Peers (research note for LAY-OVERFLOW)". It covers Blink's overflow-recalc
bits and walk, Servo, Taffy and Flutter, with file:line citations. Do not write a separate note. Re-read the
following before coding:
- Blink's `LayoutBox::RecalcScrollableOverflow`:
  `references/chromium/third_party/blink/renderer/core/layout/layout_box.cc:3269-3341`;
- its cache-hit hook: `layout_box_hot.cc:470-490`.

What we take from Blink, and the gap we solve ourselves:
- We take the two bits, the marked-chain walk, the in-place cache patch, and the rule that a box which clips or
  contains stops the walk.
- We solve the per-ancestor rescan with an escape index of our own.

## The contract in one paragraph

Overflow is not part of a layout answer. A changed child is compared on everything except
`scrollable_overflow_rect`:
- in `relayout()`, delete the `outer = true` at `mod.rs:1259-1261`;
- in `verify()`, the final-layout equality at `mod.rs:1300-1303`.

A node records its contribution in its parent's frame, and the origin of that frame, through one shared accumulator
used by every algorithm. When a node's contribution changes, its parent's overflow bit is set and the chain is marked.
After the pass's jobs, a bottom-up walk over the marked chain does the following for each node:
- updates its union: `finish(base ∪ extremes(escapes))`, where the escapes are per-edge ordered multisets of the
  children whose contribution goes beyond their box;
- patches `layout.scrollable_overflow_rect` and the overflow of the cached final answer;
- continues up only while the contribution changes.

## Failure-class tests (must be shown red on `17012c30` before any code)

Put these in `crates/gui/tests/typed_layout.rs`, or a new `crates/gui/tests/overflow.rs`. Each one runs plain and
with `GUI_COLD_CHECK=1`. Each one compares every node's box **and** `scrollable_overflow_rect` with a cold rebuild.

1. **`an_in_box_rename_costs_the_same_at_any_row_count`** (class 13).
   - Setup: a 300 px typed column of n `fixed(20)` rows. Each row is a typed row with one text label.
   - Run n in {100, 1,000, 10,000}. Rename row n/2 from "row 500" to "an edited row label", which stays inside 300 px.
   - Assert `Stats.calls` and `Stats.misses` are equal across the three n, and calls are at most the equal-width
     rename's count + 1. Today this fails at 1,005 calls for n = 1,000.
   - Also assert a steady frame afterwards makes 0 calls.
2. **`a_shrinking_label_that_held_the_overflow_gives_the_next_one`** (shrink of the maximum).
   - Setup: a column with no clip of n `fixed(100 × 20)` rows. Row a's label is 250 px, row b's is 180 px, and the rest
     fit. Both overflow their rows.
   - Shrink a to 40 px. The column's overflow right must be b's edge.
   - Shrink b to 40 px. It must be the column's box.
   - Grow a row to exactly b's old edge and shrink it again, to cover ties.
   - Assert cold equality at each step, and calls equal across n in {100, 1,000, 10,000}.
3. **`overflow_stops_at_a_box_that_clips`.**
   - The same as test 2, but the column is inside a parent with `overflow` hidden on x only.
   - Assert that the overflow walk stops on x and continues on y. The walk count is exposed in `Stats`; see "Measure"
     below.
   - Assert cold equality.
4. **`a_verified_child_whose_overflow_moved_does_not_rerun_its_parent`** (the verify path).
   - Setup: a CSS flex column of n items with `width: 300px; height: 20px`. Flex asks each item its basis, so no item
     is a boundary. Each item holds a label.
   - Rename one label inside the box.
   - Assert calls equal across n and cold equality. Today `verify()` compares the overflow and reruns the flex column.
5. **`an_overflow_change_survives_the_next_cache_hit`** (class 18: a kept copy read again).
   - After test 2's shrink, change only the column's parent's space so that the column is asked again from its cache.
   - Assert the overflow answered is the new one. This covers the `NodeCache.layout` patch.
   - Then edit a sibling, so that the stack memo `Final` is reused, and assert it does not bring back the old overflow.
6. **`a_panic_part_way_through_the_overflow_walk_leaves_the_next_pass_whole`** (class 1).
   - Panic in a label's measure during the pass that marks an overflow chain.
   - The next pass must match cold, including overflow. Use the existing `panic_part_way` pattern,
     `typed_layout.rs:1329`.

## Generator edit (typed layout generator, `tests/typed_layout.rs:2765-2905`)

- **Referee.** Extend `engine_boxes` (`:2490`), or add an `engine_overflow` beside it, so that `check` compares every
  node's `scrollable_overflow_rect` with the cold rebuild. Today the generator cannot see an overflow bug at all.
- **Independent model.** Add `model_overflow(cold tree, desc)` to the test. It is a recursive union of the children's
  border boxes and their overflow, clipped per axis by the description's clip style, following CSS Overflow 3's
  scrollable-overflow rule. Write it in the test file: it must not call `overflow_contribution` or any engine
  function. Check `cold == model_overflow` on pure typed trees, so the cold path is judged too (class 11).
- **New edits:**
  - step kind 9: grow a label beyond its `fixed` slot so that its overflow escapes;
  - step kind 10: shrink the label that holds its container's extreme edge (find it from the model);
  - step kind 11: toggle a container's clip per axis (`Overflow::Hidden` on x, on y, on both, or none). Add `clip` to
    `Desc` and `restyle` if they are missing.

  Draw these with the existing label step 8 so that the pass-bound check still runs.
- **Referee proof.** Add a `#[cfg(test)]` fault in the engine, an `overflow::KEEP_REMOVED_EXTREME` thread-local, that
  skips the multiset removal on a shrink. Add a unit test in `crates/gui/src/layout/engine/` that runs the generator's
  shrink step with the fault on and asserts the cold comparison fails. Add a second proof that skips the cache patch
  and is caught by test 5. Do not ship a fault that is not exercised.
- Keep `TYPED_SEEDS=300` (debug) and 4 schedules green, and run 600 extra seeds once before review.

## Measure (ratchet the bound)

Add to `tools/measures.txt`:

```
cargo test -q --release --locked -p gui --test overflow_measure -- --ignored --nocapture --test-threads=1
```

`crates/gui/tests/overflow_measure.rs` (`#[ignore]`) prints one line per case, for n in {100, 1,000, 10,000}:

```
LAYOUT-MEASURE in-box rename n=1000: layout_calls 2 layout_misses 2 overflow_walk 0 alloc 0
LAYOUT-MEASURE escaping shrink n=1000: layout_calls 2 layout_misses 2 overflow_walk 2 alloc 0
LAYOUT-MEASURE same-width rename n=1000: layout_calls 2 layout_misses 1 overflow_walk 0 alloc 0
```

`overflow_walk` is a new `Stats` counter: the nodes the overflow walk visited. The numbers above are illustrative.
Record what the fix gives. The harness itself asserts that every count is equal across the three n.

`score.py` ratchets only `setups`, `unmounts` and `bindings` exactly (`tools/score.py:76`). Adding `layout_calls`,
`layout_misses` and `overflow_walk` to `EXACT`, so that any rise is a REGRESS, is a measurement-budget change. Ask
performance-dx-lead before editing `score.py`; the architect recommends it.

## Out of scope (file, do not fix)

- `place.rs:318-345` computes a scroll container's range from its children's margin boxes and ignores descendant
  overflow. Chrome includes it. That is filed as its own issue, and ADR-0042 "Revisit when" covers it.
- Bridge-only defects follow the bridge rule (owner K8).

## Done when

- Tests 1–6 are red before the change and green after, plain and cold.
- The generator, with the overflow referee and the new steps, passes 300 debug seeds × 4 schedules, and both
  referee proofs fail as intended.
- The `LAYOUT-MEASURE` rows are recorded and `score.py --measure` shows no REGRESS.
- `tools/check.sh` is green.
- Review: Codex and Claude, one hunt in round 1, verify only after that.

## GATE

Re-run GATE-LAY (D122, cap 1, measurement only). Re-run only the Lay contract: the issue 145 repro at 100, 1,000 and
10,000 rows, cold geometry including overflow, and the `LAYOUT-MEASURE` rows. The other four contracts passed and
this change does not touch them:
- run-once, list window and reactive do not touch `layout::engine`;
- the typed pass bound is re-checked by the generator above.

A full GATE re-run is needed only if the fix changes `Lay`'s public API or the pass bound.
