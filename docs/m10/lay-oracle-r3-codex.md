# LAY-ORACLE round 3 verification

**Issue 248 — NOT FIXED.** Live layout now agrees with a cold GUI rebuild on seeds 212 and 470. The remaining failure is visible in a cold tree. Changing only an absolutely positioned child’s width from 60 px to 50% shrinks its in-flow sibling by 17 px. The new regression test explicitly requires that shrink. CSS Flexbox §4.1 excludes absolutely positioned children from flex layout. [Flexbox Level 1, §4.1](https://www.w3.org/TR/css-flexbox-1/#abspos-items)

| Seed 212 fixture, first in-flow sibling | Before the absolute-child edit | After | Change |
|---|---:|---:|---:|
| Cold GUI | 60 px | 43 px | −17 px |
| Repository Taffy oracle with its intrinsic-row override | 60 px | 43 px | −17 px |
| Taffy flex algorithm with the override bypassed | 60 px | 60 px | 0 |
| Chromium 156, equivalent CSS tree | 42.984375 px | 42.984375 px | 0 |

I ran the Rust fixture with the same tree, text measure and available space for both GUI and Taffy. To get the raw Taffy result, the temporary oracle dispatched flex nodes directly to `compute_flexbox_layout(tree, id, inputs)` and kept the other algorithms and leaf measurement intact. I also built the seed-212 tree in Chromium with a relative, no-wrap flex row at `width: min-content`, a monospace font and 20 px line height. I recorded rectangles before the edit, after changing width alone, and after applying the remaining height, padding, border and overflow edits. The root and all three in-flow siblings kept identical rectangles throughout. Chromium shaped real text, so the cross-engine comparison is the **change** in geometry.

The dependency enters at `engine/row.rs:447`. The scan visits every direct child. A percentage on the absolute child can therefore switch `settled_width` to a second pass with a known width and change how the real flex items shrink. The general flex path calls the same scan. The retained placement now snapshots that predicate in `engine/mod.rs:861`, and both placement shortcuts compare it. This covers the current implementation’s percentage reads in width, min/max width, horizontal inset, margins, padding, border and flex basis. Fixed height, pixel padding/border and overflow in this fixture leave the predicate unchanged. The defect is the inclusion of the out-of-flow child in the parent’s sizing decision. The test oracle repeats that inclusion at `tests/common/oracle.rs:93`. Taffy filters out-of-flow children when collecting flex items at `references/taffy/src/compute/flexbox.rs:855`. ADR-0027’s `percent_indefinite` exception concerns an in-flow paragraph.

The acceptance check for 248 should preserve in-flow geometry when only the absolute child changes, while still resolving that child’s own size and placement. The existing in-flow percentage paragraph remains a separate check on intrinsic row sizing.

**Issue 248 replay and negative control.** Seeds 212 and 470 passed through bulk and indexed settle, plain and cold. The permanent 1,000-seed generator passed in both modes. I reran all 1,000 seeds with the settle paths reversed for each seed, also plain and cold. Against the archived library with the old decision, the same generator reproduced seed 212 step 17 (60 versus 43) and seed 470 step 23 (235.32388 versus 216) through both paths in both modes. The engineer separately recorded the constant-false snapshot mutation.

**Issue 246 — FIXED.** I reran the structural identity generator with `SEED=10 ITERATIONS=1` and my original two-frame Scenario, plain and cold. Both passed. In the Scenario a three-row `each` precedes the unkeyed child that switches from InFlow to At and an existing unkeyed layer. The permanent regression independently locates the declarations through two `NodeRef` values in each committed frame. Their IDs stay distinct and stable at static places 2 and 4. The old referee’s physical-index fallback caused the false positive. The corrected referee compares the declared segment and content kind and consumes each matching declaration once. The injected `merge_layer_lists` fault still makes a layer take the in-flow child’s ID, and the referee rejects that frame.

**Issue 244 — FIXED.** The Block/Grid Static ↔ Absolute fixture passed through both settle paths. I extended the round-two position-switch generator to 1,000 seeds for this verification. It passed plain and cold.

**Step 0 — VERIFIED.** All 17 declarations match the classification. Anchor, Offset and Place are closed values. Row, Column and Stack have private constructors. Asks and Stats are non-exhaustive reports. Answer, Reads, CalcSum, Measured, InlineBox, MeasureReads, Schedule, Item and Typed are absent from the default public engine surface. The snapshot comparison `python3 tools/public_api.py` regenerated the three crates’ API listings and exited zero.

**Collateral checks.** The 117 layout counter keys and values in the December 2 00:03 measurement equal the December 1 18:32 baseline. The layout library passed 183 tests with one existing ignore in each mode. All five oracle targets passed, 25 tests plain and 25 cold. The macOS linker emitted its large unwind-table warning for the test binary.

FAIL
