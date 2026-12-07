# ADR-0027 revision, round 2 → 3 (the last review round)

Both reviewers failed round 2: Codex with 8 important findings, Fable with 4 important findings plus nits. Here are my decisions. Apply them as decided text, then fix every passage, fixture and `.typed` file they touch.

1. **Pass bound.**
   - Replace "one measure + one layout" and "its measure is its layout" with: at most two kept measures at distinct limits, plus one layout, per node, at any depth.
   - A leaf's layout may reuse its measure. A non-leaf always lays out separately.
   - Define a width-only measure (the key already has `axis`) for the cases that need no height, and list which cases need heights.
   - L0's counters report calls, cache hits and placements separately. The gate counts each.
   - Check `engine/cache.rs` `NodeCache::get` against this and say what L3 changes there.

2. **`fit` shrink is the freeze-and-redistribute loop.**
   - Each step shrinks every unfrozen fit by weight × content.
   - A fit is clamped at its floor: its padding plus border, or an explicit `min(px)`. The clamped fit is frozen and the remaining deficit is redistributed among the unfrozen fits.
   - If every remaining weight is zero, the row overflows.
   - `max(px)` caps the content.
   - A fit that keeps its size is laid out at `Exact(content)`.
   - Write the loop as an algorithm, and include both reviewers' numeric examples as test cases: Codex 9/1 in 50 px gives 0/50; Fable 10w/1w.

3. **`AtMost` branch test, and the end of the jump.**
   - The test sums the outer slot sizes: `fixed` px, plus the content of `hug`/`fit`/`fill`, plus gaps, plus insets.
   - If the sum fits, the row hugs.
   - Otherwise `fixed` and `hug` keep their size, and the fills and fits shrink from their content by the same loop as item 2, with fills' weight as their shrink weight.
   - This removes the discontinuity: 20/20/161 in 200 shrinks the long label by 1 px, not 94.
   - `fixed(px)` holds under every limit.
   - Update `tab_list_at_most.typed` to match.

4. **A child's own main-axis px size.**
   - Under `hug` and `fit`, it IS the child's content size: no report, no cost. `button` `height(36)` and the `height(1)` separators are fine.
   - It conflicts only under `fixed` and `fill`, where the slot wins and a debug report is emitted.
   - L3 mapping: a CSS item with no flex property and a main px size maps to `fit` with that content. This covers `hug_shrink` row 5, which Chrome gives 71 px.
   - `min_auto_box` box 14: CSS's automatic minimum from a specified size (80 px) differs from our fit floor (40 px). Record it as a deliberate difference in a new `min_auto_box.typed`, with the reason.

5. **The L3 format is unambiguous.**
   - The reader rule alone derives the CSS subtrees. Ranges are whole subtrees.
   - `.typed` lists only geometry exceptions. A box listed there must differ from Chrome; the reader's CSS marks are construction instructions, not exceptions.
   - CSS boxes are still compared with Chrome, with tolerance. Example: `fill_in_hug_row` 10–12 after the bridge fix.
   - Extend the mapping:
     - `min-height: 0` in a column maps to `fill`.
     - A grower with overflow hidden or scroll has no automatic minimum, so it maps to a typed `fill`. This covers the scroll shell, `min_auto_text_nowrap` row 3 and `min_auto_box` row 3.
   - Add a typed stretch fixture: a variant of `stretch_cross` with `min-height: 0`, so the stretch-again path is covered.

6. **The bit-equality domain.** Typed against `flex()`, bit for bit, holds only where the weights are equivalent, meaning the sum of fill weights in a line is at least 1. Add the lone `fill(0.5)` case to the typed oracle, with its expected 200 px.

7. **Item parameters leave `Style`.**
   - Flex and grid item fields (`flex_grow`, `flex_shrink`, `flex_basis`, `grid_*`, `order`, `align_self`, `justify_self`) move out of `Style` into container-owned item parameters. `style_mut`, `restyle` and `style_and_bindings` cannot reach them.
   - Under `flex()` and `css_grid()`, they are set through the container's scope.
   - Under typed slots: `align_self` becomes a slot parameter (`r.hug(child).align(…)`); `order` is gone (source order); `position`/`inset` become `overlay`; `min`/`max` main sizes become fit and fill parameters; `Display::None` becomes `show`.
   - Use the real setter names (`flex_grow`, …).
   - A conflict report stores the setter's location in the op at the call (`#[track_caller]`). Say so.

8. **Retained `each` keys and cold replay.** A key's saved description is the list of slots it emitted: each slot's kind, its parameters and its child description. The list may be empty. Cold replay rebuilds from that list without calling the view again. The slot kind is fixed per key, and a debug assert compares the kind on rebuild. Amend ADR-0026's cold-tree text to say so.

9. **`spacer()`.**
   - It takes no gap; gaps apply between non-spacer neighbours.
   - It gets only the space left after fills grow. Beside a fill it gets 0, as a CSS auto margin does.
   - It is not a fill.
   - The port table states both differences from a plain empty fill.

10. **Nits to apply:**
    - One signature for a row view, everywhere.
    - `Lay::show` gets `or_else`.
    - Record two amendments to round 1 explicitly: the aspect-ratio rule as accepted, and the `fit` site count deferred to S8.
    - Break down the 44 absolute sites (overlay or not) and the 2 non-`margin_left` auto margins.
    - Remove stale line counts.
    - Update AGENTS.md:69 (ADR-0027 is written and accepted, not built).

After round 3 no more review rounds will run; I will verify. Report briefly.
