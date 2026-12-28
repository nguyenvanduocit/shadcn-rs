# T-427: TEXT-PIXELS
> Text baselines and boxes round as Chrome rounds them.

- **priority**: medium
- **effort**: M

## Criteria
- [ ] Text baselines and boxes round as Chrome rounds them.

```gherkin
Scenario: Issue #1254
  Given a glyph whose parts are wound in opposite directions, as the slash and rings of Fontin's "%"
  When it is drawn in a synthetic bold
  Then every part of it is thicker
```

## Notes

- lane: normal
- status: parked
- round: 0
- note: Behind many of the scores under 99.

### Open issues

- #1254 (open, minor) · 2026-12-28 · agent · from D560 · owner TEXT-PIXELS: a synthetic bold thins the parts of a glyph that are wound against the rest. `Outline::embolden` (crates/gui/src/text/raster.rs:141) takes one direction from the area of the whole outline, so a filled part wound the other way shrinks. Seen with the Fontin italic file (weight 700, no bold italic file, 28 px at 2x): the slash of "%" is almost gone. Its signed area is -451 against +751 for the rings, and the regular and small caps files have the same. By reading, macOS stem darkening goes through the same function, so such a slash is also a little too thin in ordinary text.
- #187 (fixed, minor) · 2026-11-30 · orchestrator · from S9D · owner TEXT-PIXELS: Input/InputGroup/NumberField/Kbd text sits 1 css px higher than Chrome inside fixed-height controls (38 demos at 91-98, triage-vega-2 TEXTY). Probe (S9D): crates/gui/src/layout/field.rs:134 centres the input's own 20px line in the 26px content box. Chrome resets a single-line inner editor's line-height to normal when the input's fixed height exceeds it (TextControlInnerEditorElement::CreateInnerEditorStyle; html/forms is not in references/chromium) and centres that normal-height block. By arithmetic with rounded Inter ascent/descent (14+3), both give baseline 23.5px, so this rule alone does not explain the 1px; glyph baseline snapping in gui text is the other candidate. Cause not settled: an engine-lane probe (bounds dump vs Chrome getBoundingClientRect of the inner editor) is needed before any change; caret height also follows this rule. Maia KbdWithInputGroup: shifting just the native placeholder down one logical pixel reduces its grayscale error by 77.5% (85,296 to 19,194). The key glyphs and search icon align best without a shift. | 2026-12-26 triage: re-homed S9->TEXT-PIXELS; the committed score floor of 2026-12-12 still shows it, no run since | 2026-12-26 agent: D529, crates/gui/src/layout/tests/input_line.rs holds inputs to Chrome's baselines at 1x, 1.5x and 2x. The verdict still shows the 1 px at 36px: its 2x is emulated and rounds in CSS pixels, a real 2x browser puts the text where gui does (docs/research-2026-12-26-input-text-place.md, docs/m10/backlog.md)
- #378 (open, minor) · 2026-12-03 · engineer · from STY-API · owner TEXT-PIXELS: NIT after #321. Likely GUI text baseline snapping at 2x. With both specimens isolated at (32,32), Vega/Nova/Maia BubbleAlignment is 99.9 and CodeBlockHeight/Highlighting are 99.4/99.2. On the second Vega bubble the best native-to-Chrome match is one physical pixel up on one line and down on the next. Native rounds the scaled baseline (gui/src/text/mod.rs:3908); Blink rounds the line top in text_fragment_painter.cc:98 before adding ascent. Fractional preceding heights now produce byte-identical native crops. See docs/m10/sty-api-brief.md and target/sty-api-r2-vega. | 2026-12-26 triage: re-homed POST-RELEASE->TEXT-PIXELS; the committed score floor of 2026-12-12 still shows it, no run since
- #1025 (open, minor) · 2026-12-12 · triage · from SHAPE6-FLOORS · owner TEXT-PIXELS: Chrome's weight 500 Arabic fallback is wider than ours (79 against 67 px); seven CodeBlockRTLDemo scores wait on it (D391). | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; kept open, needs a run or a closer read to confirm
- #1026 (open, minor) · 2026-12-12 · triage · from SHAPE6-FLOORS · owner TEXT-PIXELS: Positions round to device pixels where Chrome rounds to CSS pixels, one device pixel off in the questionnaires. | 2026-12-26 triage: rebuilt from docs/m10 and the commits, the old wording is lost; kept open, needs a run or a closer read to confirm
