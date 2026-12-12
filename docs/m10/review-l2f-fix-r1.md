# L2F-FIX r1 review brief

Engine lane, cap 3. Round 1 is a hunt within the scope below.

## Scope

**#1034: a ratio box takes its content-based minimum.** The canonical rulings are D400 and D425. D425 replaces #1034's
Gherkin. Chrome 145's golden `crates/gui/tests/chrome_layout/engine/ratio_block.*` is the standard in all three
placements:

| Placement | Expected size |
|---|---|
| Root | 60×75 |
| Under a flex row | 60×75 |
| Under an auto-height flex column | 60×60, with children 30 and 60 |

The column fix measures the column item's flex base size and content-size suggestion with an indefinite block size and
an indefinite percentage block basis. Blink does the same at `flex_layout_algorithm.cc:799-810` and `:886-894`.

**#1040: a hidden subtree is written in full.** A display:none subtree's layout, including `Layout.order` in grid, is
written in full while hidden, so the live result equals the cold one on all four schedules (D400).

The engineer's notes, with evidence and merge paths, are in [l2f-fix-handoff](l2f-fix-handoff.md).

## What to check

1. **Chrome match.** Does each placement match Chrome?
   - Hunt the neighbours of the changed rules for divergence from Chrome:
     - a percentage child under a column item with a definite height;
     - `min-height: auto` together with an explicit `flex-basis`;
     - a row-direction item whose ratio crosses into the block axis;
     - wrap.
   - For each, measure Chrome with `node crates/shadcn/verdict/layout.mjs` in the style of the existing fixtures, or reason
     from Blink with a citation.
2. **Column regression.** Did the column change move any other flex-column result? Look at the flex_columns seeded
   generator and the taffy fixtures.
3. **Hidden write.** Is the hidden write complete: order, size, location and the scrollable overflow rect? Does it stay
   cheap? A hidden subtree should not be laid out at real cost each pass. Check the measure counts.
4. **Class 35.** Is each referee independent of the engine?
   - #1034's expected value comes from the Chrome golden.
   - #1040's expected value comes from a cold build.
   - A broken variant was shown for each.
5. **Interaction with ADR-0055 (IMA).** The fix should stay local and not pre-empt IMA-INTRINSIC.

## Rules

- Read-only.
- Repros go only in `crates/gui/tests/poc_<tag>.rs` (Claude: `repro_<tag>.rs`). Delete them when you are done.
- Prefix cargo with `SHADCN_RS_AGENT=L2F-FIX`.
- Run filtered tests only (D238).
- No git writes.
- An IMPORTANT finding needs a code path and a repro that was run.
- End with a PASS or FAIL verdict.
