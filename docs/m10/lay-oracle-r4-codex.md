# LAY-ORACLE round 4 verification

**Issue 248 — FIXED.** In seed 212, changing only the absolute child from 60 px to 50% preserved every visible in-flow rectangle. The child itself resized and moved when its width and left inset changed. Bulk and indexed settle gave the same results, plain and with `GUI_COLD_CHECK=1`.

| Seed 212 measurement, CSS px | GUI and raw Taffy | Chromium 156 |
|---|---:|---:|
| Containing-block width | 182 | 190.9375 |
| First in-flow sibling, before → after | 60 → 60 | 42.984375 → 42.984375 |
| Absolute child at 50% width | 91 | 95.46875 |
| Absolute child’s offset at 20% left inset | 36.4 | 38.1875 |

The Rust fixture uses a deterministic text measure. Chromium shapes real text. In the browser I recorded the root and six in-flow boxes before the edit, after the width-only edit, after the full style edit, and after setting the left inset. All seven rectangles remained identical. The Rust test compares every node’s position, size and scrollable overflow with a fresh raw `TaffyTree` and the repository oracle. I restored the old all-children predicate in a temporary build of the oracle alone. The fixture rejected its 43 px sibling against raw Taffy’s 60 px, exiting 101. [Seed 212 regression](../../crates/gui/src/layout/engine/position_tests/intrinsic.rs) · [CSS Flexbox §4.1](https://www.w3.org/TR/css-flexbox-1/#abspos-items)

**Container sweep — FIXED.** I traced the sizing and placement paths identified in the engineer’s report.

| Path | Verified behavior |
|---|---|
| CSS row | Both flex implementations use `row::items_read_width`, which filters out-of-flow children and children that generate no box before reading percentage dependencies. The oracle applies its own filter. The round-three placement snapshot no longer carries `reads_row_width`. |
| CSS column and wrapping flex | The optimized column declines the positioned item. General flex filters such children before computing flex bases or collecting ordinary or balanced lines. |
| Typed row, column and stack | `Member::in_line` excludes hidden members and overlay slots from sizing. `overlays` receives the resolved container size for placement. |
| Block and flow-root | The intrinsic-width loop filters positioned children. The final layout records their static position and continues before advancing the in-flow cursor. The collapse-through check also excludes them. |
| Grid | The fast path declines a positioned child or a child with positioned descendants. Taffy’s fallback excludes positioned children from track sizing and handles positioned areas separately. |
| Retained parent summaries | `account_child` gates row and grid height dependencies on visible in-flow membership. It independently records whether a subtree needs positioned placement. |

**Generator — FIXED.** For edits confined to a child that stays absolute, the generator compares both live and cold rectangles with the previous cold tree. It traverses outside the edited subtree, including in-flow siblings inside a positioned ancestor. It also compares all nodes’ post-edit geometry and scrollable overflow against a fresh rebuild. The generator passed seeds 1–1,000. My second run reversed the settle-path choice for every seed, exercising each seed through both paths. Both runs passed plain and cold. The engineer separately recorded that restoring the round-three engine rule failed the pre-edit comparison at seed 212 step 17 and seed 470 step 23.

**Issue 244 — FIXED.** The Static ↔ Absolute regression passed with Block and Grid parents through both settle paths. **Issue 246 — FIXED.** The seed-10 structural identity replay passed. The layout suite also exercised the independent static-place checks at indexes 2 and 4 and the injected layer-ID fault.

**Step 0 — VERIFIED.** The snapshot retains the three closed geometry values, three opaque markers and two non-exhaustive reports. The nine engine details remain outside the default public API. I compared all three crates’ shared rustdoc JSON outputs with the checked-in snapshots using the gate’s renderer and shape checks. All matched, with zero unapproved literals.

**Counters — VERIFIED.** All 117 unique layout (case, counter) pairs in the December 2 00:46 rows match the December 1 18:32 baseline. Each pair occurs twice at 00:46, and both readings equal its baseline.

**Local reruns.** The shared layout library executable passed 183 tests with one existing ignore in each mode. All five Taffy targets passed, 25 tests plain and 25 cold. The separate Chrome fixture suite passed, including the in-flow percentage paragraph. I used the shared build artifacts and removed my temporary verification executables.

PASS
