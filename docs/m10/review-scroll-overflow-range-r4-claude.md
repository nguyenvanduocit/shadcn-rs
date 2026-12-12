# SCROLL-OVERFLOW-RANGE r4: Claude verify

Saved by the orchestrator; the reviewer agent cannot write files.

**Verdict: PASS.** F1 and F2 are still FIXED. The leaf.rs fix for D424 / #1099 holds in LTR and RTL, and also when the
leaf is itself a scroll container. Every run passed plain and with `GUI_COLD_CHECK=1`. The repro file has been deleted.

## Round-1 findings

**F1: FIXED.** Range (300, 200). A sideways wheel leaves the offset at (0, 0). A diagonal wheel gives (0, 40). A jump
reaches (300, 0).

**F2: FIXED.** All four shapes equal Chrome 145:

| Shape | Range |
|---|---|
| block | (20, 30) |
| flex | (20, 30) |
| grid | (120, 220) |
| strut | (0, 30) |

## The leaf.rs fix

How it works:
- **leaf.rs:298–303.** A final layout whose available space differs from the content box measures the content again at
  the final box.
- **:306–316.** The content rect is built in the inline-start frame. Start padding is the right padding in RTL and the
  left padding in LTR. End padding is added only for a scroll container.
- **:322 and :346.** `cover_padding_box` raises the right and bottom edges to at least the padding box.

Results:

| Shape | LTR | RTL | Before the fix |
|---|---|---|---|
| #1099 shape: min-content leaf, min-width 60 | right 60, bottom 40 | the same | right 56 |
| Scroll-container leaf: max-width 50, padding 10 | right 76 (10 + 56 + 10) | the same | right 195 |

The task's own regression tests pass:
- `block::min_content_leaf_overflow_covers_its_clamped_width`
- `typed_layout::stretched_leaf_overflow_uses_the_placed_padding_box`

**Observation, not a finding.** The scroll-container leaf's box height (30) comes from the max-content line, as Taffy
sizes it, while its content at the final width is 40. Box sizes are outside this change. The overflow (bottom 60)
correctly follows the content at the final width.
