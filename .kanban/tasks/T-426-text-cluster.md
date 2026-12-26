# T-426: TEXT-CLUSTER
> Wrapping, truncation and selection keep graphemes whole.

- **priority**: medium
- **effort**: M

## Criteria
- [ ] Wrapping, truncation and selection keep graphemes whole.

```gherkin
Scenario: Issue #1231
  Given a text in Inter, which has ✓ and not U+FE0E
  When it draws ✓ followed by U+FE0E
  Then the glyph is Inter's ✓
```

## Notes

- lane: normal
- status: parked
- round: 0
- note: Two ignored tests in text/tests/cluster.rs reproduce #933 and #935.

### Open issues

- #455 (open, minor) · 2026-12-04 · owner · from GUI-TEXTCASE · owner TEXT-CLUSTER: Investigate mixed-style inline spans: text_runs, hit, caret and step receive paragraph text/style while shaping may use inline run styles. Claude found the geometry mismatch by code inspection; reproduce with distinct span font/size/case before treating it as a confirmed defect. | 2026-12-07 orchestrator: re-homed text/a11y->POST-RELEASE: user-approved triage 2026-12-07: owner milestone has no ledger task (old M-plan, BACKLOG, F3/F4, text/a11y); field data ranks it after release | 2026-12-26 triage: re-homed POST-RELEASE->TEXT-CLUSTER; kept open, needs a run or a closer read to confirm
- #933 (open, minor) · 2026-12-10 · orchestrator · from TEXT-CUT-CLUSTER · owner TEXT-CLUSTER: Wrap (not the cut) breaks a line inside a grapheme a style run splits: Parley forces a cluster boundary at an item split (parley_engine itemize.rs:50, 'Grapheme boundaries are forced at item boundaries'), and an emergency break (overflow-wrap) lands there. Repro: 'ab 👍🏽👍🏽 👍🏽 cd' with tabular-nums on each U+1F3FD, line_clamp 2 at width 29.7: line 2 is 3..7 (Emergency), so 👍 shows without its modifier and the clamp keeps it. Ignored repro text_engine::tests::cluster::an_emergency_break_falls_inside_no_grapheme_a_style_run_splits; the TEXT-CUT-CLUSTER generator counts these widths apart (line_breaks). Fix belongs in breaking (break_piece / Parley's emergency break candidates should skip non-grapheme starts), owner text. | 2026-12-26 triage: re-homed text->TEXT-CLUSTER; read in the code at a96aefa3, still there
- #935 (open, minor) · 2026-12-10 · orchestrator · from TEXT-CUT-CLUSTER · owner TEXT-CLUSTER: A grapheme bidi draws in two places is not kept or dropped whole by text-overflow truncation: in an LTR line 'ab ' + ('؀!' x n) + ' cd', the last U+0600 (AN, level 2) sits at the left end of the reversed number run and its '!' (level 0, between AN and L) at the right end, so no unit (a run of visually adjacent clusters) holds the grapheme and the visual cut can keep one part. Keep::Visual is an x-range; whole-grapheme keeps across bidi need a unit set, not a range. GPUI has no bidi so its '؀!' case never meets this. Ignored repro text_engine::tests::cluster::a_grapheme_bidi_splits_is_kept_or_dropped_whole. Owner text. | 2026-12-26 triage: re-homed text->TEXT-CLUSTER; read in the code at a96aefa3, still there
- #951 (open, minor) · 2026-12-10 · orchestrator · from TEXT-CUT-CLUSTER · owner TEXT-CLUSTER: Selection of a line_clamp=2 wrapped paragraph reaches past the box width at a few widths, with no style run at all (so not TEXT-CUT-CLUSTER's): 'ab ' + 'x́'x10 + ' cd', 16px, selection(0..len) right edge 23.06 at widths 20-22 and 114.1 at 110-113 (plain), 154.1 at 150-153 with the accents letter-spaced. Likely the selection box of a line's hanging trailing space or an overflowing first word; check against Chrome (whether Chrome's selection also hangs past the box) before calling it a bug. Found by the TEXT-CUT-CLUSTER r1 Claude review (out of scope), reproduced at HEAD with and without the task's switches. | 2026-12-26 triage: re-homed text->TEXT-CLUSTER; kept open, needs a run or a closer read to confirm
- #1012 (open, minor) · 2026-12-11 · triage · from NOVA-CODE-WRAP · owner TEXT-CLUSTER: A soft hyphen draws no hyphen, and min-content leaves its width out. The same task filed that Blink also breaks a line after a tab and gui does not; that number is lost. | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; read in the code at a96aefa3, still there
- #1231 (open, minor) · 2026-12-26 · agent · from cove T-095 · owner TEXT-CLUSTER: A symbol that is no emoji, followed by U+FE0E, is drawn from a symbol font (fonts::SYMBOLS) though its text's own font has it: '✓︎' in Inter is Lucida Grande's ✓, and '✓' Inter's. Parley 0.13 counts the selector as a character the font must have (parley_engine 0.13.0 shape/cluster.rs:445, where a CharCluster is filled, read by CharCluster::calculate_coverage: the selector is left out only after an emoji or pictograph), and Lucida Grande and Apple Symbols map U+FE0E. A symbol before a zero-width joiner or non-joiner reads the same way in the code, not run. The fix is Parley's: leave default ignorable characters out of the coverage.
