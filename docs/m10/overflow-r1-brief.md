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
   - Assert `Stats.calls` and `Stats.misses` are equal across the three n. Budget (D128, performance-dx-lead): the
     width-changing in-box rename makes at most **4 calls and 2 misses** (label verify, row algorithm, the row's
     lookup of the verified label, root hit), and the equal-width rename at most **2 calls and 1 miss**. Assert both
     bounds at each n. Today this fails at 1,005 calls for n = 1,000. The fused verify-parent handoff that would
     remove the third call is not part of this task; it is filed against LAY-DIRTY.
   - Also assert a steady frame afterwards makes 0 calls.
2. **`a_shrinking_label_that_held_the_overflow_gives_the_next_one`** (shrink of the maximum).
   - Setup: a column with no clip of n `fixed(100 × 20)` rows. Row a's label is 250 px, row b's is 180 px, and the rest
     fit. Both overflow their rows.
   - Shrink a to 40 px. The column's overflow right must be b's edge.
   - Shrink b to 40 px. It must be the column's box.
   - Grow a row to exactly b's old edge and shrink it again, to cover ties.
   - Assert cold equality at each step, and calls equal across n in {100, 1,000, 10,000}.
3. **`overflow_stops_at_a_box_that_clips`** (per-axis rule, ADR-0042 amendment D127 §2, CSS Overflow 3 §3.1).
   - Use the same setup as test 2, with the column inside a parent whose overflow is `Clip` on x and `Visible`
     on y. Assert that the walk stops on left and right and continues on top and bottom.
   - Run it again with `Hidden`/`Visible`. That parent is a scroll container, so it stops both axes. Its
     contribution is its border box, and `overflow_walk` does not pass it.
   - Assert cold equality in both cases. The engineer's cold repro gives these values: bottom 90 for
     `Clip`/`Visible`, and bottom 20 for `Hidden`/`Visible`.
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
  scrollable-overflow rule. It applies the §3.1 computed-value fixup itself: if either axis is neither `visible`
  nor `clip`, both axes clip. It must not read the engine's `is_scroll_container`. Write it in the test file: it must not call `overflow_contribution` or any engine
  function. Check `cold == model_overflow` on pure typed trees, so the cold path is judged too (class 11).
- **New edits:**
  - step kind 9: grow a label beyond its `fixed` slot so that its overflow escapes;
  - step kind 10: shrink the label that holds its container's extreme edge (find it from the model);
  - step kind 11: toggle a container's overflow per axis, drawn from {`Visible`, `Clip`, `Hidden`} for each axis. This covers `Clip` on one axis, `Hidden` on one axis (which stops both), and both axes. Add `clip` to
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
LAYOUT-MEASURE in-box rename n=1000: layout_calls 4 layout_misses 2 overflow_walk 0 alloc 0
LAYOUT-MEASURE escaping shrink n=1000: layout_calls 2 layout_misses 2 overflow_walk 2 alloc 0
LAYOUT-MEASURE same-width rename n=1000: layout_calls 2 layout_misses 1 overflow_walk 0 alloc 0
```

`overflow_walk` is a new `Stats` counter: the nodes the overflow walk visited. `layout_scan` is a second new
counter, `Stats.scanned`: the children that `relayout()` examined while finding jobs. It is expected to be about n
(D127 parks it to LAY-DIRTY). Print it on every line, for example `... overflow_walk 2 layout_scan 1000 alloc 0`.
The in-box and same-width rename lines carry the D128 budget (4/2 and 2/1); the escaping-shrink numbers are
illustrative. Record what the fix gives. The harness asserts that every count **except `layout_scan`** is equal
across the three n, and that the two rename cases stay within the D128 budget. It asserts
`layout_scan` only to be at most the parent's child count plus the ancestors' child counts. That stops the walk
from adding a second scan.

D125 already makes `layout_calls`, `layout_misses` and `overflow_walk` EXACT in `score.py`. Whether `layout_scan`
also becomes EXACT is up to performance-dx-lead. Because it is compared per line, a stable O(n) value does not
REGRESS. The architect recommends making it EXACT, so that no change adds a scan before LAY-DIRTY removes them.

## Scope of "sibling-independent" (D127)

Read ADR-0042's amendment D127 before coding. In short:
- This task bounds the **calls into rows**: layout calls, misses, cache hits, overflow-walk visits and escape-index
  updates.
- It does **not** remove the flag scans that find dirty children. These are `settle`'s folds (`mod.rs:977-990`),
  `relayout()`'s job filter and `failed` sweep (`mod.rs:1215-1230`), and the kid loop in `patch.rs`. They are
  counted as `layout_scan`, parked, and built in **LAY-DIRTY**.
- The overflow walk must not add a scan. It runs as deltas returned up `relayout()`'s recursion: each job returns
  (index, old contribution, new contribution), and the parent applies the delta to its escape index. There is no
  separate descent that looks for bits.
- Store the contribution's whole parent frame: location, `parent_is_scroll_container`, padding and `reversed`.
  Derive the box-only contribution and the full contribution from the one shared function.

## Out of scope (file, do not fix)

- `place.rs:318-345` computes a scroll container's range from its children's margin boxes and ignores descendant
  overflow. Chrome includes it. That is filed as its own issue, and ADR-0042 "Revisit when" covers it.
- Bridge-only defects follow the bridge rule (owner K8).
- The dirty-child index (LAY-DIRTY, ADR-0042 amendment D127). It is filed. Do not build it here.
- The fused verify-parent handoff (the row reusing its label's fresh verify result, 4 calls to 3). Filed against
  LAY-DIRTY as minor (D128).

## Done when

- Tests 1–6 are red before the change and green after, plain and cold. Test 3 covers both `Clip`/`Visible` and
  `Hidden`/`Visible`.
- `layout_calls`, `layout_misses` and `overflow_walk` are equal at 100, 1,000 and 10,000 rows. `layout_scan` is
  recorded at each n. The in-box rename is at most 4 calls / 2 misses and the equal-width rename at most 2 / 1 (D128).
- Out-of-flow cases (D129, ADR-0042 amendment D129). Each case is measured with n = 100, 1,000 and 10,000 in-flow
  siblings at every level: beside the wrapper under the root, beside the column under the wrapper, and as rows in
  the column. In both cases below, `layout_calls`, `layout_misses` and `overflow_walk` must be equal across the
  three n.
  - **H1, hoisted shrink.** Relative root > Static wrapper > Absolute 100px column. The edit shrinks the label
    in a row so that root right goes from 252 to 182.
    - Cold geometry is equal.
    - The counts are at most 4 calls / 2 misses.
    - The edit makes exactly 1 placement (the row).
    - The wrapper adds nothing to `overflow_walk`.
  - **H2, in-row edit beside an unclaimed out-of-flow box.** A Static row holds an Absolute box, the containing
    block is above the list, and the Absolute box comes before the label. The equal-width rename is at most 2 / 1,
    and the width-changing rename at most 4 / 2.

  The re-placement case is recorded, not gated: the out-of-flow box's own size changes. It stays O(N) and is
  filed to LAY-DIRTY.
- The generator, with the overflow referee and the new steps, passes 300 debug seeds × 4 schedules, and both
  referee proofs fail as intended.
- The `LAYOUT-MEASURE` rows are written to `docs/m10/measures.tsv` by `score.py --measure` (none exist yet, so this
  run sets the ratchet at 4/2), and it shows no REGRESS.
- `tools/check.sh` is green.
- Review: Codex and Claude, one hunt in round 1, verify only after that.

## GATE

Re-run GATE-LAY (D122, cap 1, measurement only). Re-run only the Lay contract: the issue 145 repro at 100, 1,000 and
10,000 rows, cold geometry including overflow, and the `LAYOUT-MEASURE` rows. The other four contracts passed and
this change does not touch them:
- run-once, list window and reactive do not touch `layout::engine`;
- the typed pass bound is re-checked by the generator above.

A full GATE re-run is needed only if the fix changes `Lay`'s public API or the pass bound.
