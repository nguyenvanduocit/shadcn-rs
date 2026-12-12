# L2F-FIX round 1 · Codex review

**IMPORTANT — Final row placement changes the percentage basis even when the item keeps its natural height.** The ratio block is 60 × 75 in all three failing cases below. Its 50% child should be 15 px tall, putting the following 60 px sibling at y = 15 relative to the item. The sibling instead starts at y = 0 or 37.5.

I measured Chrome 145 with the repository's `layout.mjs --stdout` harness, supplying the six fixture variants in memory. Each uses a 400 px wide flex parent and the golden's 60 px wide block with aspect ratio 2, containing two 20 px wide flex boxes with heights 50% and 60 px. The table gives heights in logical pixels.

| Variant | Chrome item / first child | gui item / first child |
| --- | --- | --- |
| Auto-height column, item height 80 px | 80 / 40 | 80 / 40 |
| 40 px high column, item flex-basis 10 px, min-height auto | 60 / 30 | 60 / 30 |
| 200 px high row, align-items flex-start | 75 / 15 | 75 / 0 |
| 200 px high wrapping row, align-content flex-start | 75 / 15 | 75 / 37.5 |
| Auto-height row | 75 / 15 | 75 / 15 |
| Auto-height row, item max-height 75 px | 75 / 15 | 75 / 37.5 |

In `crates/gui/src/layout/engine/flex.rs:2423`, `final_input` starts with both target dimensions known. Its natural-height exception excludes every definite-height row, including flex-start items and wrap lines that use their natural cross size. The strict comparison with the transferred maximum also excludes a maximum equal to the natural height. The resulting height and definiteness from `item_known_dimension_definiteness` (line 1286) lose the ratio basis used during hypothetical cross sizing (line 1749). Preserve that basis when the item's natural cross size governs placement, including when a bound equals the natural size. Keep genuinely imposed stretch and clamp sizes covered separately.

Repro output from `SHADCN_RS_AGENT=L2F-FIX cargo test -p gui --test poc_l2f_codex ratio_neighbors -- --exact`. Each tuple is item height, first-child height and second-child y, in table order.

```text
test ratio_neighbors ... FAILED
  left: [(80.0, 40.0, 40.0), (60.0, 30.0, 30.0), (75.0, 0.0, 0.0), (75.0, 37.5, 37.5), (75.0, 15.0, 15.0), (75.0, 37.5, 37.5)]
 right: [(80.0, 40.0, 40.0), (60.0, 30.0, 30.0), (75.0, 15.0, 15.0), (75.0, 15.0, 15.0), (75.0, 15.0, 15.0), (75.0, 15.0, 15.0)]
```

**Other checks**

- The three canonical placements matched a fresh Chrome run byte-for-byte against `engine/ratio_block.chrome`. The Rust regression reads the golden and compares each item and both children. The handoff records failures on the previous implementation, including the column's 75 px result against 60 px expected.
- Both additional column probes above matched Chrome. The flex-column generator compares live edits with fresh Taffy trees over 300 seeds, three schedules and 40 edits. It varies bases and percentages but does not generate aspect ratios. Taffy's `flex_percent_child_of_definite_basis_item_resolves` and `wrap_column_definite_main_size_percent_basis` fixtures cover related definiteness paths. The generator's plain and cold passes are engineer-reported.
- For #1040, the grid requests hidden layout at `grid.rs:1715`. Taffy's recursive writer installs a whole `Layout::with_order(0)` through `mod.rs:3018`, including location, size and scrollable overflow. The fresh tree in the regression has no prior visible geometry and compares whole layouts on all four schedules. The handoff records that skipping the writer produced live order 3 against cold order 0.
- I measured a visible sibling height edit under a grid with an already-hidden subtree. The filtered `hidden_cost` probe printed `0 hidden descendants, 6 calls, 0 measures, 2 placements` and `512 hidden descendants, 1030 calls, 0 measures, 2 placements`. D400's recursive write costs work proportional to hidden descendants on a parent layout pass. Leaf measurement and placement counts stayed flat.
- The column probe and its cache distinction are local to the block-axis question. ADR-0055's intrinsic inline-width pair remains a separate task.

FAIL
