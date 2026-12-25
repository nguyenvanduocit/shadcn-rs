# Where the text of a single line input sits (#187, D529)

Chromium 145.0.7632.109 on macOS, our bundled Inter. Baselines are read from pixels.

## Blink's rule
`TextControlInnerEditorElement::CreateInnerEditorStyle` (`text_control_inner_elements.cc:170-200`). In an input that is
not a textarea, the inner box takes `line-height: normal` when either

1. the font size is at least the computed line height (a whole number), or
2. the input's *specified* `height` has a percentage, or is a length longer than the computed line height. It is
   compared as written, with border and padding under `border-box`.

An auto height keeps the style's line height, also when flex stretches the input or `min-height` makes it tall.
`normal` is `round(ascent) + round(descent) + round(line gap)` (`simple_font_data.cc:175`): 17px for Inter at 14px.
The inner box is centred in the content box and stands out above it where it is the taller. All of it is in device
pixels: metrics are rounded at font size times scale, and the baseline rounds once, half up.

## Measured
Eight pairs of font size and line height at ten heights, as value, placeholder and stretched: the rule gives the exact
baseline of all 232 cases in a browser started at 1x, at 1.5x and at 2x. A headed browser on a Mac's built-in Retina
screen gives the numbers of the one started at 2x in all seven cases tried.

A browser whose 2x is emulated (`Emulation.setDeviceMetricsOverride`, `set viewport 1280 900 2` in
`crates/shadcn/verdict/shoot.mjs`) rounds in CSS pixels: it shows the 1x layout, magnified. So the reference for where
text sits is Chrome on a real 2x screen.

14px text on a 20px line, 1px border, 4px padding, baseline in device pixels below the input's top at 2x:

| height | gui before | 2x emulated | 2x real, and gui now |
|---|---|---|---|
| 28 | 40 | 40 | 38 |
| 32 | 42 | 44 | 42 |
| 36 | 46 | 48 | 46 |
| 40 | 50 | 52 | 50 |
| auto, or stretched to 36 | 40, 46 | 40, 46 | 40, 46 |

At 1x, 32, 36 and 40 were 1px too high. The issue saw the text 1 CSS pixel high in the verdict; at 2x that is the
emulated reference, and at 1x it was ours.

## In gui
- `ResolvedText::input_line` carries the scale and whether the line is the font's own. It is set as the input resolves,
  from its style's `height` (`layout/patch.rs`), so measuring, paint, caret, selection, hit testing, the IME area and
  the accessible runs read one line. A new scale resolves every single line input again.
- `text::blink_box` rounds an input's metrics in device pixels. `text::input_baseline` cuts the baseline to 1/64 pixel
  and rounds it, taking a value a hair short for whole: six of the 1.5x cases are exact halves, and by way of logical
  pixels in `f32` they fall short.
- The box's own baseline is its line's (`MeasureReads::centred`), so what a flex row aligns by it stands on its text.
- Other text rounds its metrics in logical pixels, as before.

Tests: `crates/gui/src/layout/tests/input_line.rs`.

## Left out
- The caret's height: Chrome's is the font's own line, ours the line it stands on (`docs/m10/backlog.md`).
- Plain text differs between the two 2x browsers as well: 38 of 80 boxes are one device pixel apart
  (`docs/m10/backlog.md`).
- Not verified: Linux and Windows, fonts with a line gap, a value set in a fallback font.
