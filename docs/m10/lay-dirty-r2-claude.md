# LAY-DIRTY round 2 · Claude verify · PASS

The orchestrator saved this from the reviewer's returned text. The reviewer deleted its check file `crates/gui/tests/repro_laydirty_claude.rs`.

| Item | Result | Run (plain and cold) |
|---|---|---|
| 1. Grid-positioned child stays in its old column | FIXED | x = 50 after the update and in the fresh build (was 0 vs 50) |
| 2. One hidden sibling makes the search O(N) | FIXED | 6 scans, 3 calls, 2 misses, 0 walks at 100, 1k and 10k (was 303 / 3,003 / 30,003 scans) |
| 3. Mounted patch-index generator | FIXED | `mounted_edits_match_fresh_and_detect_a_dropped_patch_slot` passes |

**Code checks.**
- `static_style` (`engine/mod.rs:824-839`) compares every field that decides where a positioned child goes: grid row and column start and end, grid alignment on both axes, box generation, direction, block and flex alignment, and display.
- `positioned_grid_edits_follow_current_tracks` steps grid placement and compares against a fresh layout each time.
- `mounted_patch_index` (`patch.rs:1843-1931`) runs 16 seeds of 48 steps, compared against a fresh `LayoutTree`. The broken variant `faults.drop_patch_slot` produces a mismatch on every seed.

**Suites**, plain and cold:
- `lay_dirty`: 6 passed;
- `typed_layout`: 65 passed;
- `--lib layout`: 175 passed, 1 ignored.

Classes probed: 3, 9, 13, 18.
