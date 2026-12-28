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

## Notes

- lane: normal
- status: parked
- round: 0
- note: Designed, not built.

### Open issues

- #1255 (fixed, systemic) · 2026-12-28 · agent · from D561 · owner BACKDROP-ROOTS: a scaled group with an image, a shadow or a colour glyph, showing more than 16,384 of its own pixels a side, paints only a rectangle of the window's size in its own pixels: a board of 40,000 px at 1/200 in a 200 px window showed one pixel of it. Its layer is made at the group's own size and cut to the viewport where that passes the texture limit. | 2026-12-28 agent: D563; crates/gui/tests/large_group_under_a_scale.rs and gpu::tests::a_group_larger_than_a_texture_shows_whole fail without it
- #1256 (open, systemic) · 2026-12-28 · agent · from #1255 · owner BACKDROP-ROOTS: what D563 leaves over the texture limit is still cut to the window's size in the group's own pixels: a group that needs its layer (a blur or other filter, a mask, an opacity below one over what overlaps), and one that holds a data mark, a world, a backdrop, a blended item or text-through, with every image, shadow and colour glyph beside them. The next step is a layer drawn at a smaller raster scale. Two edges that meet inside a pixel (two images side by side, an image and its clip) also let what is behind show there once drawn straight, as two boxes do through a matrix; read in the shader, not measured.
- #774 (open, architectural) · 2026-12-09 · orchestrator · from BACKDROP-ISO · owner BACKDROP-ROOTS: Backdrop root selection for descendant reads still follows physical layer allocation. A fading ancestor that folds opacity for a single backdrop-filtered child has no layer, so that child can see the canvas beyond its opacity root. Conversely a transform-only ancestor isolated for a non-matrix drawable can make a descendant read stop at that layer. Issue 268 covers a backdrop owned by the isolated group itself. Follow-up: model logical backdrop roots independently of physical layers and add opacity-only and transform-only wrapper fixtures. | 2026-12-26 triage: re-homed POST-RELEASE->BACKDROP-ROOTS; designed or proposed, nothing built at a96aefa3
