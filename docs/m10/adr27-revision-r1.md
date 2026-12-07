# ADR-0027 revision, round 1 → 2

Both reviewers FAILED round 1: Codex had 6 important findings, Fable 8. Both agree on three points and keep them:
- `fill()` has a minimum of 0;
- gui owns its layout engine;
- the fixtures and the generator are sound. Fable regenerated them and got byte-identical output, and checked that the overflow-wrap difference is harmless.

I made the decisions below; approval of the ADR is delegated to me. Write them as decided text. Fix every passage each one touches, and the plan rows it names.

## Slots
1. **A fourth slot, `r.fit(w, child)`.** It is the default CSS item `0 1 auto`, and Flutter's loose `Flexible`. It takes its content width while there is room and shrinks by weight × content when the row overflows, never below zero.
   - It costs one measure per child, plus a final layout only for the children that shrink. State that cost in the pass table.
   - Count the shadcn sites that need it.
   - Drop "there is no third kind of slot".
2. **Fills in an `AtMost` row** (the tab list in a 200 px column) behave like `fit`. The row first takes each fill's content. If the total fits, those are the widths and the row hugs. Otherwise the available width is shared by weight with minimum 0. No leftover is stranded.
   - Use the fixture's tab case at 200 px as an explicit typed acceptance case, and add that fixture.
   - Under `Exact`, a fill stays proportional.
   - State that a lone `fill(0.5)` takes the whole row, unlike CSS `flex-grow: 0.5`. This is a deliberate difference, recorded per box for L3.
3. **A hugging column with stretched rows** (every menu, select and command list) is named and given a typed answer.
   - The column measures each row's max-content once. That measure is memoized per constraint in L3's `CacheTree`. The column then lays each row out once at `Exact(width)`.
   - A leaf therefore gets at most 2 calls whatever the nesting depth, not k+1.
   - Add a fixture with a hugging column of stretched rows, 2 levels deep.
4. **Grid, stack and wrap.**
   - Remove the unconditional one-pass claim. The stretch-again rule applies wherever a sibling supplies the final cross size: grid rows sized by content with stretched cells, wrapped lines, stack.
   - `stack()`: name which children size it (all, by default the largest) and which match it (`r.matching(child)`).
   - Note that `engine/stack.rs` is a column today, so L2 builds the real z-stack.
   - Align with the plan's M12 "không hứa một lượt".
5. **Aspect ratio in both directions.** A leaf with a ratio stretched in a content-sized line makes the axes depend on each other. Route that combination to `flex()`. Inside a typed row, a ratio is allowed only with a definite cross size. Make this a debug report.

## Children outside slots, and style precedence
6. **Children outside slots.**
   - `r.overlay(child, anchor)` covers absolute children: the tabs indicator, the slider thumb, badges. They are laid out after the slots, against the container's box, and take no space.
   - `r.spacer()` replaces `ml-auto`. It is a `fill(1)` with no child.
   - `row().reverse()` reverses the order.
   - RTL follows the direction from the environment, as `row.rs` does today.
   - Count each case against the 44, 13 and 2 sites.
7. **The slot wins, checked at debug time.**
   - Flex and grid item setters (`flex`, `grow`, `shrink`, `basis`, `grid_*`) move off `Styled`, into the `flex()` and `css_grid()` scopes.
   - On a child in a typed slot, a main-axis `width`, `height` or `pct` conflicts with the slot. The slot wins, with a debug report naming the call site.
   - Rewrite "a wrong parameter is a compile error" to say exactly what is a compile error and what is a report.

## The boxless control API
8. **Reconcile it with ADR-0026.**
   - `show`, `each` and `dynamic_view` stay free functions returning `Element`. They are used under CSS containers and as the content of a slot (`r.hug(each(...))`, where the slot wraps the range as one box).
   - Under a typed container, a range whose rows take their own slots uses the scope method: `r.each(items, key, |r, row| …)`. The same holds for `r.show` and `r.dynamic_view`.
   - **A component's root is always a box.** A boxless range can appear only inline in its parent's body. This settles reusable parts with a `show` root: they get a box.
   - The slot kind of a row is read untracked and fixed per key. A row whose slot kind depends on its item must make the kind part of the key.
   - One signature everywhere: `Fn(&mut Scope, Row<T, K>)`. `Row` is a `Copy` handle. Update ADR-0026's signatures to match, and call it a small amendment to ADR-0026.
   - Rename the builder so it is not confused with the reactive scope: `Lay` / `r: &mut Lay`, or another name that does not clash.

## The CSS bridge, L3 and fixtures
9. **The CSS bridge.**
   - A CSS parent asking a typed subtree for min-content or max-content gets it through the same memoized measure. That measure is invalidated by the subtree's layout marks. Count this at the boundary.
   - A column's min-content is the largest of its children's min-content. Fix the wrong "ends the recursion" sentence.
10. **L3 expectations.**
    - Chrome boxes are compared with tolerance, through the existing CSS reader.
    - Typed cases carry explicit expectations.
    - `flex()` against the typed path is compared bit-for-bit on the `Exact` domain.
    - Known differences and known bugs are listed per box, never per fixture.
    - Decide the expectation format now. Update the plan's L3 row and the "pixel bằng B0" text to the ADR's narrower scope.
11. **Fixtures to add:**
    - a replaced element (`<img>`, which takes the smaller of the content and transferred size suggestions), with reader support;
    - the 200 px tab list;
    - the hugging column of stretched rows;
    - a hug label inside a fill: in `rows_under_each`, text paints over its neighbours. Say that a fill is cut only when every level down to the label is a fill or clips.

## Bugs, pins and nits
12. **The two Chrome differences are bugs L2 fixes,** and they are inside the typed `AtMost` promise.
    - **`fill_in_hug_row`:** the `Definite(_)` arm (row.rs:794, flex.rs:1183) must clamp to fit-content. It also covers boxes 10–12.
    - **`percent_indefinite`:** the height is measured before the width settles. Note that the typed protocol avoids it by construction.
    - The "Mixing" rule `AtMost(v) → Definite(v)` must not carry the first bug.
13. **Pins and nits:**
    - Pin `taffy = "=0.15.1"` (crates/gui/Cargo.toml). This is a one-line edit; you may make it.
    - Status consistency: the ADR is accepted under delegation, so update plan line ~721.
    - Fix the stale `mod.rs` line refs: cite symbols, not lines.
    - Fold in the L0 counts once docs/l0-measure-counts-2026-11-24.md exists. It is being written now; if it is there, use it.

When you are done, report the sections you changed and anything left undecided. Keep the report brief.
