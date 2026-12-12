# L2F-FIX r1 — Claude review (round-1 hunt; saved by the orchestrator)

**Verdict: FAIL.** One IMPORTANT finding.

## Checked
- **Task tests, plain and cold:** all pass. That covers both `l2f_*` tests, `flex_columns` (300 seeds × 3 schedules), `layout_matches_chrome` with `engine/ratio_block`, and both `taffy_fixtures`.
- **LAYOUT-BENCH-MEASURE:** unchanged, at 170,007 misses and 60,000 leaf measures.
- **Chrome 145:** 33 neighbour cases were measured, through agent-browser with layout.mjs CSS.
  - These match: percentage children under a definite-height column item; flex-basis 40/100/0 with grow; column 20/200; row stretch, flex-start, max-height, and a height-gives-width item; row and column wrap; block-in-block; a root whose height gives its width; a root with overflow hidden.
- **Column regression:** a seeded live-vs-cold generator for ratio items ran 200 seeds × 4 schedules × 20 edits, for 16,000 steps with 0 faults, plain and cold. The new cache-key bit is sound.
  - `flex_columns` has no ratio items, so it never reaches the indefinite percentage basis in block.rs.
- **Hidden write:** every Layout field equals a cold build under six parent kinds (40 seeds × 4 schedules).
  - A 1000-node hidden child costs 1004–1005 layout calls per sibling edit, against 4–6 when shown.
  - Measures stay at 0 and the steady state is 0/0/0.
- **Class 35:** #1034 is judged against the Chrome golden and #1040 against a cold build. Gap (NIT): the #1034 test does not compare the container's own box.
- **ADR-0055:** the change is local (`indefinite_block_probe` plus one cache-key bit). It does not get ahead of IMA-INTRINSIC.

## IMPORTANT
**F1. A ratio box with `min-height: 0` still takes the content minimum.** The root regressed from Chrome's 60×30 to 60×75.
- **Rule:** CSS Sizing 4 applies the automatic minimum only when `min-height` is `auto`. Blink does the same in `length_utils.cc:687`, with `HasAuto()` called at `:850-890`.
- **Code path:**
  1. `mod.rs:2778` (new) clears the root's Taffy-resolved height.
  2. `block.rs:379` calls `with_ratio`.
  3. `sizing.rs:214` sets `content_minimum: !scroll_container` and never reads `min_size`.
  4. `sizing.rs:333` computes `settle` as max(30, 75) = 75.
- **Two cases were already wrong before this change, for the same reason:**
  - under a block: 75 against Chrome's 30;
  - in an auto-height flex column around the box: 60 against 30, via `content_contribution` at `flex.rs:1522`.
- **Fix:** at `sizing.rs:214`, `content_minimum` also requires the minimum on the ratio's axis to be `auto`.
- **Repro:** `repro_l2f_ratio_min_height_zero`. Chrome gives 30 / 30 / 30; we give 75 / 75 / 60.
- **Proposed failure class:** "A spec rule ported without its precondition."

## NIT
- The #1034 test does not compare the container box.
- `Stats.moves` is not raised for a hidden child's own write.

## Out of scope (filed)
- **1102:** a grid item with a ratio gets no content minimum (60×30 against Chrome's 60×75).
- **1103:** a root ratio box with `max-height: 20` gets 40×20 against Chrome's 60×20. The max passes through the ratio into the width. This predates the change.
- **1104:** a flex-container ratio box resolves percentages against 75 and then shrinks them (28.85 / 46.15 against 15 / 60). This predates the change.
- **1105 (long-term):** the hidden walk costs O(subtree) per parent relayout.
- **1106:** `scroll_reversed` keeps its shown value on a hidden node.
