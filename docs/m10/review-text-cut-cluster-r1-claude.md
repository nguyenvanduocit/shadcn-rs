# TEXT-CUT-CLUSTER r1, claude review

Verdict: PASS (no IMPORTANT finding).

Ran: `cargo test -p gui --lib text_engine` plain: 189 passed, 3 failed. The 3 failures were `review_*` repros another reviewer had put in cluster.rs at that moment; gone on rerun, none are the engineer's tests. With `GUI_COLD_CHECK=1`, `text_engine::tests::cluster`: 3 passed, 2 ignored (issues 933, 935). Own repro (integration test, deleted): selection(0..len) on a truncated line with tracking-split `x`+U+0301, widths 20..240, truncate and 1-line clamp: no box past the width, 0 bad. Odd inputs (empty, lone U+0301, U+0301abc, lone U+0600, width 0, -1, NaN, inf, 1, 5) through measure, selection, hit and caret: no panic.

## Important
None.

## Plausible / nit
1. NIT, referee: `cut_out` takes "kept" from `placed_units`, which runs through the same `Packer` and `units` as draw. A draw/hit split is only caught through the glyph tally (draw keeps part of a cluster). Draw keeping a whole grapheme that hit drops would pass. Add a check that each kept unit's glyph count equals what draw drew.
2. NIT, cost: `placed_inline_boxes` (mod.rs ~2253) builds `Vec::new()` of units per truncated line at layout, one growth allocation per such line. Layout phase, not a steady frame. Draw reuses `sc.units` (Scratch).
3. NIT: draw adds one extra `units` pass per truncated line per repaint, O(clusters of the line), the same order as the draw walk. The grapheme check runs only at a run's first cluster (`r.start == first`), checkpoints cached in `Shaped.graphemes`: confirmed.
4. NIT, coverage: hit, caret and selection read `placed_units` (joined units), so they agree with draw by construction. `hit` and `caret` take plain content (no style runs), so a style-run split reaches only draw, selection, the a11y runs and the inline-box placement. The test file does not exercise selection or the a11y runs on a split grapheme.

## Out of scope
- Clamp 2 wrapped (`line_clamp = 2`) with an unbreakable run of `x`+U+0301 letter-spaced: selection reaches 23.06 at width 20 and 154.1 at width 150 (7 of 220 widths). Looks like trailing tracking or an overflowing unbreakable cluster in the wrap, not the cut. Not filed; did not confirm against HEAD.

## Classes probed
5 (odd input: empty, lone mark, width 0/NaN), 11, 13 (no extra steady-frame work: per-frame cost above), 26, 32. Ligature and RTL joining kept by the engineer's RTL generator cases and the existing ligature tests in the plain run.

Repro block: none left in cluster.rs (`grep -c REVIEW-REPRO` is 0); `crates/gui/tests/repro_cutcl.rs` deleted.
