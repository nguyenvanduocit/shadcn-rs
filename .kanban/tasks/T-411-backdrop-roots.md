# T-411: BACKDROP-ROOTS
> A backdrop read stops at the logical root, not at a physical layer (D360).

- **priority**: medium
- **effort**: M

## Criteria
- [ ] A backdrop read stops at the logical root, not at a physical layer (D360).

```gherkin
Scenario: Issue #1255
  Given a scaled group that shows more pixels of its own than a texture may hold
  When it holds an image, a shadow or a colour glyph
  Then all of the group paints, as smooth as its own pixels averaged
```

```gherkin
Scenario: Issue #1256
  Given a scaled group that shows more pixels of its own than a texture may hold
  When it has a blur, a mask or an opacity over what overlaps, or holds a data mark, a world, a backdrop, a blended item or text-through
  Then all of the group paints
```

```gherkin
Scenario: Issue #1262
  Given a group drawn through a layer at a small scale, with lines a pixel wide in it
  When it is composited
  Then each line shows its share of ink, wherever it falls between the pixels
```

```gherkin
Scenario: Issue #1263
  Given a scaled layer in another scaled layer
  When the outer one is composited
  Then the soft edge of the inner one shows whole, and input reads what shows
```

## Notes

- lane: normal
- status: parked
- round: 0
- note: Designed, not built.

### Open issues

- #1255 (fixed, systemic) · 2026-12-28 · agent · from D561 · owner BACKDROP-ROOTS: a scaled group with an image, a shadow or a colour glyph, showing more than 16,384 of its own pixels a side, paints only a rectangle of the window's size in its own pixels: a board of 40,000 px at 1/200 in a 200 px window showed one pixel of it. Its layer is made at the group's own size and cut to the viewport where that passes the texture limit. | 2026-12-28 agent: D563; crates/gui/tests/large_group_under_a_scale.rs and gpu::tests::a_group_larger_than_a_texture_shows_whole fail without it
- #1256 (open, systemic) · 2026-12-28 · agent · from #1255 · owner BACKDROP-ROOTS: what D563 leaves over the texture limit is still cut to the window's size in the group's own pixels: a group that needs its layer (a blur or other filter, a mask, an opacity below one over what overlaps), and one that holds a data mark, a world, a backdrop, a blended item or text-through, with every image, shadow and colour glyph beside them. The next step is a layer drawn at a smaller raster scale. Two edges that meet inside a pixel (two images side by side, an image and its clip) also let what is behind show there once drawn straight, as two boxes do through a matrix; read in the shader, not measured. | 2026-12-28 agent: measured at .1 (docs/m10/shrunk-layer-read-2026-12-28.md): touching boxes drawn straight are 16.7 levels off their average (80 at most) against 0.4 through a layer; crossing the limit steps by 3.9 levels for a photo, 3.5 for lines, 19.9 for text and 15.5 for touching images.
- #1262 (fixed, systemic) · 2026-12-28 · agent · from #1255 · owner BACKDROP-ROOTS: a layer drawn small is read by one bilinear tap a pixel, so thin lines in it break up or vanish and images go to speckle: the links of a passive tree at .06. | 2026-12-28 agent: D566; gpu::tests::thin_lines_in_a_shrunk_layer_all_show fails without it
- #1263 (open, minor) · 2026-12-28 · agent · from #1262 · owner BACKDROP-ROOTS: a layer's texture ends at its content's bounds, so the soft edge an enlarged layer in it has past them is cut, and input counts it: over layers scaled by .5 and 3 by turns, seven deep, input reads up to 0.2 more of the box than the edge pixel shows. Also, a layer whose scale is 0 along one axis is given an inverse of zeros and may show its corner texel over two pixels (Codex, by reading; it was so before).
- #774 (open, architectural) · 2026-12-09 · orchestrator · from BACKDROP-ISO · owner BACKDROP-ROOTS: Backdrop root selection for descendant reads still follows physical layer allocation. A fading ancestor that folds opacity for a single backdrop-filtered child has no layer, so that child can see the canvas beyond its opacity root. Conversely a transform-only ancestor isolated for a non-matrix drawable can make a descendant read stop at that layer. Issue 268 covers a backdrop owned by the isolated group itself. Follow-up: model logical backdrop roots independently of physical layers and add opacity-only and transform-only wrapper fixtures. | 2026-12-26 triage: re-homed POST-RELEASE->BACKDROP-ROOTS; designed or proposed, nothing built at a96aefa3
