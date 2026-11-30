# LAY-DIRTY round 2 (codex)

**PASS.** All three items passed plain and with `GUI_COLD_CHECK=1`. The output excerpts below were identical across both runs.

1. **FIXED. Positioned grid item.** Changing the absolute child's grid line from 1 to 2 moved it to x = 50 in both layouts. Taffy 0.15.1 reads the child's box generation, positioning scheme, direction, self-alignments and full row and column placements when constructing the grid candidate (`src/compute/grid/mod.rs:765–809,971–983`). The snapshot covers those child inputs, with the positioning scheme checked separately. The owner supplies track geometry, and placement reads current sizing and insets. The generator changes both row and column and compares the child's full layout with a fresh tree after each edit. See `crates/gui/src/layout/engine/mod.rs:825,1334` and `crates/gui/tests/typed_layout.rs:568`.

   ```text
   grid live=50 cold=50
   test positioned_grid_column_change ... ok
   test positioned_grid_edits_follow_current_tracks ... ok
   ```

2. **FIXED. Offstage sibling.** The original width-binding edit took six scans at every list size. The indexed walk now resolves each dirty declaration to its shown or offstage slot (`crates/gui/src/layout/patch.rs:756`).

   ```text
   n=100 scans=6 calls=3 misses=2 walks=0
   n=1000 scans=6 calls=3 misses=2 walks=0
   n=10000 scans=6 calls=3 misses=2 walks=0
   test one_offstage_sibling ... ok
   ```

3. **FIXED. Mounted patch-index generator.** On 16 seeds of 48 steps each, width edits mix with keyed reorders, visibility toggles, insertions and removals. Every step checks frame order, paths, bounds and content boxes against a new declaration mounted in a fresh `LayoutTree`. Dropping a queued slot in the retained tree caused a mismatch on every seed. See `crates/gui/src/layout/patch.rs:753,1911,1924`.

   ```text
   test layout::patch::mounted_patch_index::mounted_edits_match_fresh_and_detect_a_dropped_patch_slot ... ok
   ```

Deleted the temporary check file `crates/gui/tests/qa_laydirty_codex.rs` after both runs.
