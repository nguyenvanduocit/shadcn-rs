# GUI-FX-STROKE peer research

The paint recorder owns decoration and border geometry. A style edit should
record just the affected node, and an idle frame should record nothing. The
contract covers long decorated lines and large boxes as well as ordinary labels
and controls. Pixel probes and independent cold frames should catch a phase,
coverage, or invalidation error.

- Blink takes the declaring line's geometry into the styled-stroke code.
  Narrow dotted text uses short butt strokes. Wider dots are zero-length
  marks with round caps, inset half the stroke width so their ink fits the
  line's extent. The solid case stays a snapped rectangle. Logical pixel
  snapping and the odd-width half-pixel center are distinct from device scale.
  See `references/chromium/third_party/blink/renderer/core/paint/decoration_line_painter.cc:52-101,110-129,398-478`
  and `references/chromium/third_party/blink/renderer/platform/graphics/styled_stroke_data.cc:52-132,174-176`.
- Blink fixes the wavelength and control points from thickness alone and
  translates the repeating cubic with the line origin. Resizing the run,
  splitting it by colour, or cutting out ink must keep the phase on the
  surviving part. WebRender also derives its wave tile from thickness
  and reuses a tile across widths. See Blink's
  `decoration_line_painter.cc:136-204,220-243,286-306` and
  `references/webrender/gfx/wr/webrender/src/prim_store/line_dec.rs:193-238`.
  Blink also offsets wavy underlines by thickness plus one pixel, with
  a half-pixel centerline inside the tile. See
  `references/chromium/third_party/blink/renderer/core/paint/text_decoration_info.cc:437-462`.
- Blink fits dash gaps with different counts for open and closed paths and
  explicitly keeps the endpoint marks on short or narrow sides. A rounded
  border needs one phase around its perimeter so a corner cannot restart
  the pattern. Fractional widths should keep coverage through the existing
  path rasterizer. See
  `references/chromium/third_party/blink/renderer/core/paint/box_border_painter.cc:401-419,504-596`
  and `references/chromium/third_party/blink/renderer/platform/graphics/styled_stroke_data.cc:38-132`.
- A path with a non-finite length or a zero period cannot make progress.
  Work also needs a bound when a huge box or tiny width would expand to
  millions of marks. A scale change must invalidate retained raster data,
  while a paint-only edit keeps layout measurements and sibling chunks.
