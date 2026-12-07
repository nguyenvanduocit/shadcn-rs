# ADR-0027 final revision (after round 3, the last)

Round 3 verdicts: Codex Astra FAIL (4 important, 1 nit), Fable PASS (3 important text gaps, plus nits).

Both reviewers independently confirm:
- The shrink loop gives 0/50 and 0/60 on the reviewers' inputs.
- The `.typed` boxes recompute correctly.

No more review rounds. Apply the decisions below; I will verify the result.

1. **The CSS fallback unit is the container** (Codex 1, Fable 1). A typed container with any item that has an automatic minimum, a percentage, a ratio needing CSS, or an auto margin becomes `flex()`, and everything under it is CSS. A child that is CSS only because of its own display (grid, wrap) stays an ordinary slot. Fix the L3 table's last row. Check `tab_list_at_most` boxes 15–18 and `min_auto_box` row 1 against the corrected rule.

2. **Fills use outer shares, with the freeze loop on the grow side too** (Fable 2, Codex 2).
   - A fill's share is outer, including its padding and border. This follows the Compose/Flutter intent.
   - Write the grow-side freeze-and-redistribute loop for fills with `min`/`max`. It mirrors the shrink loop. `min_auto_padding` row 4 must give 60 / 0 / 150, so add its `.typed`.
   - Bit equality against `flex()` holds only when all of these are true:
     - the fill weights in a line sum to at least 1;
     - no fill has padding, border, min or max;
     - no fill freezes.
   - State this domain exactly, and add the capped `fill(0.5)` case (Codex 2) and the padded fills case (Fable 2) as fixture rows with `.typed` entries.

3. **`AtMost` and `Unbounded` respect floors and fixed sizes** (Codex 3).
   - The branch test sums each slot's size clamped to its [min, max], so a fit with content 10 and `min(80)` counts as 80.
   - `fixed(px)` stays fixed under `Unbounded`. Only hug, fit and fill content are asked at `Unbounded`.
   - Content is clamped up to `min(px)` in every branch.

4. **The pass bound is checked per node** (Codex 4).
   - In test and debug builds, keep per-node counters: kept measures per distinct limit, and layouts.
   - The gate asserts at most 2 measures + 1 layout per node, with the CSS-parent min-content exemption stated for the whole typed subtree (Fable nit).
   - The aggregate `asked` and `ran` populations must match: both include the root or both exclude it.
   - Say what L0 must add.

5. **A column item with no flex class is `hug`** (Fable 3). In a CSS column, the automatic minimum is the content height, so the item never shrinks. Only an item that clips is `fit`. Fix the port and L3 tables, and add a fixture row with an overflowing Exact column of default items.

6. **Nits, all to apply:**
   - Frozen slots leave `unfrozen`.
   - Under "Differences from Chrome", add: a padded shrinking `fit` shrinks by outer content, whereas CSS shrinks by inner base size.
   - Add the reviewers' exact test inputs to the table: 100/100 at weights 9/1 in 50 gives 0/50; 10/100 at weights 10/1 with a 50 px deficit gives 0/60.
   - "Boundaries by type" lists `spacer` as a fixed-size leaf. Fix it.
   - The `tab_list_at_most.html` comment is stale.
   - The pass table cites the wrong fixture. The case is `rows_under_each`, third list.
   - Add `order` to the "does not compile" list.
   - "A CSS container inside a typed one is given one final layout" must also mention the stretch-again measure.

Report briefly. Include anything that turned out to contradict a fixture.
