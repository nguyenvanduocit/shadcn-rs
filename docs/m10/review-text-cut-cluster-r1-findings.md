# TEXT-CUT-CLUSTER r1: review findings and fix decisions

The work is checkpointed in b8c45868 as WIP. The fixes land on top of it.

## Codex (gpt-6.2-astra high, paseo 255730e3): FAIL, 3 IMPORTANT, all reproduced

Shared setup: text `"👍🏽abcdefghij"`, `runs = [run(4..8, style(20.0, 24.0, 400))]`, `ResolvedText { truncate: true, ..style(16.0, 24.0, 400) }`, width 75. The full repros are in paseo 255730e3's final message; each one is summarized below.

### 1. Classes 32 and 26: hit and caret split a kept grapheme

- **Repro:** sweep x over 0..75 and call `ts.hit_cut(&laid, c, x, len)`.
- **Result:** at x=9 the hit returns byte 4, between 👍 and 🏽. `caret_cut` for byte 4 is at x=16.
- **Cause:** `hit_cut` (mod.rs:1908) clamps Parley's byte to the joined unit's range, which still admits interior bytes. `caret_cut` (mod.rs:2016) accepts the interior byte.
- **Passes:** a click past the ellipsis correctly returns `len`.

### 2. Classes 26 and 32: selection and accessibility disagree on the same range

- **Repro:** `ts.selection(p, &t, width, 4, len)` against `range_geometry(...).rects(4..len)`.
- **Result:** the selection starts at x=16.0. The a11y rect starts at x=0.0 and covers the whole emoji. Both end at 54.617.
- **Cause:** `unit_selection` (mod.rs:3576) uses an interior Parley caret. a11y (ranges.rs:797) snaps the start to a grapheme boundary.

### 3. Class 11: the referee accepts a draw that omits a whole kept grapheme

- **Repro:** text `"x\u{301}abcdefghijk"`, run 1..3 at size 20, width 60. The kept set contains (0,3). Remove both glyphs of x́ from `painted`, and `judge` reports no error.
- **Cause:** `cut_out` takes kept ranges from production `placed_units` (cluster.rs:89). `judge` (:135) accepts proportional glyph counts even when they are all zero, and never checks the drawn count against the kept range.

### What passed

- the plain-text cut sweep
- adjacent flags crossed by one run
- odd inputs: empty, a leading combining mark, ffi, RTL, width 0, width NaN

Steady-frame allocation was not measured.

## Claude (sonnet reviewer): PASS

Report: docs/m10/review-text-cut-cluster-r1-claude.md.

NITs:
- (1) The referee reads kept ranges from the same `Packer`/`units` it judges. This is Codex 3.
- (2) `placed_inline_boxes` (~mod.rs:2253) allocates a `Vec` of units per truncated line. This happens at layout, not on a steady frame.
- (3) Draw runs one extra `units` pass per truncated line per repaint.
- (4) Selection and a11y runs on a split grapheme are untested. This is Codex 2.

Out of scope, not confirmed against HEAD: with a two-line clamp and an unbreakable letter-spaced run of x + U+0301, the selection reaches past the width at 7 of 220 widths.

## Merge (orchestrator)

All three Codex findings are IMPORTANT: each has a run repro, and Claude's NITs 1 and 4 are the same gaps seen from the other side.

### Fix decisions

- **D1: one boundary rule for every offset the cut exposes.**
  - A unit joined by the cut is atomic. Every byte offset that hit, caret, selection ends, a11y ranges and inline-box placement produce or accept is snapped to a grapheme boundary by the same helper. The rule: the nearest boundary by x for a hit; the unit's start or end for an interior byte given to caret or selection, the same way a11y snaps it today.
  - Draw, hit, caret, selection and a11y then read one decision, with no second rule that happens to agree.
- **D2: the referee judges the output, not `Packer`.**
  - **Kept set.** It derives each grapheme's kept or dropped state from the drawn glyphs: per grapheme, the exact glyph tally of drawing that grapheme alone; drawn whole means equal counts, dropped means zero; anything else is an error. It then compares that set with the cut's claim.
  - **Agreement sweep.** It sweeps x across each line and checks that hit and caret land only on boundaries, and that selection and a11y rects for the same range agree.
  - **Broken variants.** The existing broken variant must still be caught. Add one for D1 (hit not snapped) that the new sweep catches.
- **Claude's out-of-scope item:** reproduce it on HEAD (b8c45868^ or 54bbe305). If it also fails there, file a minor issue owned by text. If this task caused it, fix it.
- **NITs 2 and 3:** no change needed, unless D1 touches that code anyway.
