# GPU peers, topic C: what the pixels look like and cost (text, vector paths, colour)

Date 2026-12-11. Read-only research for GPU-PEER-BENCH (T-311). Peers are read at the commits in `references/`.
Limits of the clones: `references/skia` holds only `src/gpu` (Ganesh and Graphite), not `src/core` (no `SkMaskGamma.cpp`,
no `SkScalerContext`); `references/chromium` holds `cc`, no `ui/gfx` and no `skia/BUILD.gn`. Chrome's text numbers are
therefore taken from our own port of them (ADR-0019, `crates/gui/src/text/gamma.rs`), not re-read at the source here.
`GPUI` is `references/zed/crates/{gpui,gpui_apple,gpui_wgpu}` (macOS draws through Metal and CoreText in `gpui_apple`,
Linux and Windows through wgpu and cosmic-text in `gpui_wgpu`).

Goal of the note: for each sub-problem, what peers do, what we do, where a peer is better, adoption risk, what settles it.
Finding in one line: on text and paths we are already at or past the peers' technique (we ported Skia's mask gamma, Chrome's
LCD rules, hb-gpu's Slug with its low-ppem MSAA, vello's exact area). The open gaps are (1) light-on-dark text is never
measured and macOS dilation does not depend on colour, (2) gradients are not dithered, (3) the surface is 8-bit sRGB only,
so there is no wide gamut or EDR, (4) three known path-coverage defects (ADR-0031) and a dense-tile loop.

---

## 1. Text rasterization

### What peers do

| Peer | Rasterizer | Gamma / contrast | Subpixel positions | Large or transformed text | Source |
| --- | --- | --- | --- | --- | --- |
| GPUI macOS | CoreText/CoreGraphics bitmap per glyph, A8 atlas; grayscale only (`TextRenderingMode::Grayscale`) | None in the shader; CoreGraphics thickens strokes and GPUI picks one of 5 dilation levels from the text colour's luminance, `level = floor(4*L + 0.5)`, and puts it in the glyph key; off when `AppleFontSmoothing` is 0 | 4 x, 1 y (`SUBPIXEL_VARIANTS_X/Y`) | atlas only | `references/zed/crates/gpui_apple/src/text_system.rs:218-262`, `:499-512`; `references/zed/crates/gpui/src/text_system.rs:50-53`; `references/zed/crates/gpui/src/window.rs:5273-5282` |
| GPUI Linux/Windows | cosmic-text bitmaps, grayscale or LCD (`shaders_subpixel.wgsl`) | Windows Terminal's DirectWrite formula: `enhance_contrast`, then `apply_alpha_correction` with 4 gamma ratios, luminance-dependent light-on-dark contrast; gamma 1.8, grayscale contrast 1.0, subpixel contrast 0.5, tunable by env | same 4x1 | atlas only | `references/zed/crates/gpui_wgpu/src/shaders.wgsl:30-78`; `references/zed/crates/gpui_wgpu/src/wgpu_renderer.rs:2534-2566` |
| Impeller | Platform glyph bitmaps in an atlas; subpixel positions in quarters | On Linux and Windows only, an exponent from 1.0 (black text) to 1.0+`kMaxGammaCorrection` (1.2, Windows 1.6) by text luminance, "because we render in linear space"; macOS and others none | quarters (`kSubpixel00..`) | atlas | `references/flutter/engine/src/flutter/impeller/entity/contents/text_contents.cc:20-45`; `references/flutter/engine/src/flutter/impeller/typographer/font_glyph_pair.h:86-99` |
| Makepad | Four routes: grayscale SDF atlas, MSDF atlas, colour atlas, Slug curves; the SDF is scale-independent, so one entry serves every size class | `sdf_sharpness` and `sdf_luma_bias` uniforms (a bias by luminance), not a measured table | none needed (distance field) | SDF/MSDF and Slug; the curve scan is the full scan, bands "shown correctness issues in some GPU shader compilers" | `references/makepad/draw/src/shader/draw_text.rs:85-86`, `:228-272`, `:1842`; `references/makepad/platform/script/resources/glyph_coverage.splash:270-283` |
| vello (glifo) | skrifa outlines rendered by vello's own rasterizer into an atlas cache | none | 4 x buckets (`SUBPIXEL_BUCKETS = 4`), vertical-only hinting, COLR and bitmap glyphs keyed apart | outline path | `references/vello/glifo/src/atlas/key.rs:20-26`; `references/vello/glifo/src/glyph.rs:1010` |
| Skia Graphite | Bitmap atlas (`BitmapTextRenderStep`), SDF (`SDFTextRenderStep`) and LCD SDF (`SDFTextLCDRenderStep`) | SDF: distance adjustment table by luminance colour (per channel for LCD); bitmap: the CPU `SkMaskGamma` preblend (Chrome's source of our tables) | atlas keyed by subpixel | SDF for large or transformed | `references/skia/src/gpu/graphite/render/SDFTextRenderStep.cpp:185-195`; `.../SDFTextLCDRenderStep.cpp:211-217` |
| hb-gpu | Slug in WGSL over a storage buffer, no atlas bitmaps | `hb_gpu_stem_darken(coverage, brightness, ppem)`: `pow(coverage, mix(2^(brightness-0.5), 1, smoothstep(8, 48, ppem)))`, an optional helper; 4 extra samples below 16 ppem blended by `smoothstep(16, 8, ppem)` | n/a (analytic) | everything | `references/harfbuzz/src/hb-gpu-fragment.wgsl:307-340` |

### What we do

- Parley shapes; skrifa outlines are filled by our own exact-area filler (`crates/gui/src/text/raster.rs`) into R8 or
  RGBA atlas pages, up to 128 device ppem, 4 x bins and 1 y bin (ADR-0019 "Decision").
- Skia's `SkTMaskGamma<3,3,3>` is ported byte for byte (8 rows x 256, uploaded as one R8 texture) and read in the shader
  (`crates/gui/src/text/gamma.rs:1-37`, per-OS parameters `:90-118`; `crates/gui/src/gpu/shaders.wgsl:276-280`). The text colour
  is not in the glyph key; the row is chosen per draw.
- LCD with dual-source blending on Windows and Linux under Chrome's conditions (ADR-0019 "As built"). macOS is grayscale.
- macOS stem darkening is fitted to Chrome, `min(0.1 + 0.0085 ppem, 0.45)` px horizontally, 1.25x vertically, none from 256 ppem
  (`crates/gui/src/text/raster.rs:625-633`; applied in `crates/gui/src/text/fonts.rs:601-607`, `:686-691`). It is a function of ppem only.
- Slug above 128 ppem or when transformed: a port of hb-gpu including the sub-16 ppem four-sample blend
  (`crates/gui/src/gpu/slug.wgsl:276-286`), through the same gamma table (ADR-0017 "As built").
- The measured Chrome comparison is `crates/shadcn/verdict/text-sample.tsv` against Chrome 145 on macOS: ink 0.976 to 1.026,
  OKLab mean 0.016 to 0.086, glyph shift 0 (ADR-0019 table). One open line: 13 px at 1x (ink 0.942, OKLab 0.130).

### Where a peer is better, and why

1. **Colour-dependent dilation (GPUI macOS).** CoreGraphics dilates by an amount that depends on the foreground colour, and GPUI
   reproduces five levels (`gpui_apple/src/text_system.rs:226-237`). Ours is one fitted curve in ppem. The sample page is
   black on white only (`crates/shadcn/verdict/text-sample.html:10`: `background:#fff; color:#000`), so the fit says nothing about
   white on dark, which is every dark-mode shadcn page. Skia's `luminance_scale: Half` (gamma.rs:77-86) bends the coverage on
   the blend side, but Chrome on macOS also gets CoreText's own colour-dependent dilation in the bitmap. Evidence that this
   matters is missing, not present: this is a hypothesis to measure, not a defect.
2. **Gamma model.** We use Skia's table, Zed uses Windows Terminal's formula, Impeller a luminance exponent. Chrome is the
   reference (D185), so Skia's table is the right choice and ADR-0019 option 4 (Zed's formula) is already the stated loser unless a
   side-by-side says otherwise. No peer beats it on correctness against Chrome. Zed's formula is cheaper (no texture fetch) but
   the fetch is one R8 load; not a cost gap.
3. **Cost.** Our atlas path is one sample plus one table load per glyph pixel; GPUI's is one sample plus ALU. Slug is much
   dearer per pixel (ADR-0017 cites about 40x an atlas sample at 32 ppem), which is why it starts above 128 ppem. A peer cheaper
   for the same quality: Makepad's SDF atlas serves all scales from one entry, which suits an animated or zooming canvas (no
   atlas churn on a scale animation); we send animated-scale text to Slug instead. That is more per-pixel work for the animation's
   duration but fewer rasterized glyphs. No evidence yet which wins on a zooming canvas of many labels.
4. **Atlas bins.** vello, GPUI, Impeller and we all use 4 x bins. No gap.
5. **Hinting.** vello hints vertically only (`glyph.rs:1010`); so do we on Windows and Linux. No gap.

### Adoption risk

- Colour-dependent dilation: glyph key grows by the dilation level (GPUI has 5 levels, so at most 5x atlas entries for text in
  five luminance bands; real pages use 2 or 3). Alternatively apply it at draw time through the gamma row only, with no key change.
  Low risk if kept to macOS.
- SDF atlas (Makepad): corner rounding at small sizes, a second glyph pipeline. Not recommended for UI text; at most for the canvas.

### Measure or judge

- **Pixel test / verdict**: extend `text-sample` with white on `#0a0a0a`, `#18181b` and mid-grey on white, at 12 to 48 px, and run
  `crates/shadcn/verdict/text.sh` (ink ratio, stem width, OKLab). If the light-on-dark ink ratio leaves 0.95 to 1.05, add the
  colour-dependent term. This is cheap and decisive.
- **Bench (T-311)**: glyph atlas hit rate and per-frame text cost on a 10k-row list scroll, GPUI vs gui. No quality claim; cost only.
- **Judge**: the open 13 px 1x line first.

---

## 2. Vector paths

### What peers do

| Peer | Method | Anti-aliasing | Cost shape | Source |
| --- | --- | --- | --- | --- |
| vello compute | about 20 dispatches, 16x16 tiles, exact area in the fine shader | exact area | whole scene redone each frame, fixed bump buffers | `references/vello/research/vello_shaders/shader/shared/config.wgsl:46-47`, `fine.wgsl:1011-1061` (as cited in ADR-0017) |
| vello sparse strips (`vello_cpu`, `vello_gpu`) | strips and winding computed on the CPU, GPU only composites | exact area on the CPU | CPU cost per path per zoom step | `references/vello/vello_common/src/strip.rs:580-597` (area as the integral of winding) |
| Skia Graphite | strategy chosen at start: compute MSAA8 (a vello port) preferred, then raster atlas if MSAA is avoided, tessellation plus a CPU small-path atlas, else tessellation | MSAA 8 or 16, or analytic AA in compute | `kTessellationAndSmallAtlas` sends up to 256 paths no larger than `minPathSizeForMSAA` to a CPU raster atlas "for higher quality"; compute falls back to tessellation when the atlas is not suitable | `references/skia/src/gpu/graphite/RendererProvider.cpp:88-106`; `.../Device.cpp:2265-2295`; `.../compute/VelloRenderer.cpp` |
| Impeller | tessellation of fills and strokes, stencil-then-cover for complex paths, an "uber SDF" pipeline for circle, rect, oval, rrect, superellipse | MSAA (a 4 sample option, `SampleCount` in the pipeline key) | cheap for UI shapes | `references/flutter/engine/src/flutter/impeller/entity/contents/uber_sdf_contents.cc:19-40`; `.../content_context.h:78` |
| GPUI | CPU bins monotone quadratics into cells, fragment shader casts two Slug rays, partial winding approximates coverage | approximate on thin features and sharp corners | CPU binning per path | `references/zed/crates/gpui/src/path_winding.rs:1-26` |
| Makepad | Slug-style curve scan shared by glyphs and path distance queries; `calc_coverage` weights the two ray coverages and takes `max(weighted, min(|x|,|y|))` | analytic, approximate | full curve scan per pixel | `references/makepad/platform/script/resources/glyph_coverage.splash:270-283` |

### What we do

- GPU compute passes for dirty jobs only (`transform`, `flatten`, `joins`, `count`, `scan`, `write`, `compact`), then exact signed area
  per pixel in the main pass (`crates/gui/src/gpu/path_compute.wgsl`; `crates/gui/src/gpu/path_render.wgsl:96-170`). Upper bounds are
  computed on the CPU so nothing overflows or is read back; at most 4096 segments per curve (`crates/gui/src/gpu/path.rs:49`).
- A whole-pixel scroll or pan reuses the binned job; zoom re-bins on the GPU (ADR-0017 "Reuse").
- Closed forms (rect, rrect) are SDF quads and not paths (ADR-0017 "Closed forms stay").
- Thin strokes: below 1 device px, drawn 1 px wide at alpha equal to the width, as Skia draws hairlines (ADR-0017 "As built").
- Charts of millions of points are not paths here: they are GPU data chunks with M4 decimation (ADR-0018). Paths carry shapes,
  icons and moderate polylines.

### Where a peer is better, and why

1. **Quality, with an exception.** Exact area beats MSAA 8 and 16 on thin strokes and small shapes (5 to 17 grey levels against
   256). Skia's own code admits it: small paths go to a CPU raster atlas "for higher quality" (`Device.cpp:2279-2287`, strategy
   `kTessellationAndSmallAtlas`). So no peer's GPU path is better than ours on thin features. The exception is correctness, not
   sharpness: our own ADR-0031 table shows three wrong results (opposite-orientation disjoint strips give 0 instead of 128,
   even-odd on a doubled contour gives 255 instead of 0, clips lose subpixel position). vello's fine shader has the same signed
   accumulation, so this is shared with the best peer, not a lag behind it. Skia sidesteps it with MSAA samples, which are
   point-sampled and cannot cancel. The fix direction in ADR-0031 (per-band interval integration) is unsolved in the peers.
2. **Small-path cost.** Skia's small-path CPU atlas caps at 256 paths per frame; we have no such cache for small non-icon paths
   (icons are cached in the mask atlas, ADR-0017). A page of many small identical paths (chart markers, tick marks) pays
   flatten plus binning per distinct job each time it changes. Reuse is keyed by path, style and linear matrix, so identical
   markers share a job only if they share the key. Unmeasured.
3. **Dense tiles.** Ours loops over all lines of a dense tile (ADR-0017 "Not met": the 8x8 split is not built). vello compute
   bounds this with its tile layout. Hits a huge single path (a map outline, a million-vertex polyline) where one tile holds many
   lines. Reading: `crates/gui/src/gpu/path_render.wgsl:142-160` iterates `n` sorted lines with early exit past the pixel, so cost
   scales with lines left of the pixel in the tile.
4. **Stroke expansion.** We offset flattened segments with round joins inside curves; Levien and Uguray's Euler-spiral offsets use
   fewer segments (ADR-0017 "Not met"). Skia has dedicated stroke tessellation steps (`TessellateStrokesRenderStep`). Cost, not
   quality: wide curved strokes emit more segments.
5. **Analytic closed shapes.** Impeller's uber SDF covers ellipse, circle and superellipse in one pipeline
   (`uber_sdf_contents.cc:19-40`); ours leaves ellipse, capsule and arc as paths (ADR-0017 "Not met"). Spinners and avatars are
   such shapes. Cost only.
6. **Where we are behind on architecture: nothing for the main goal.** Stencil-then-cover (Impeller, Ganesh) needs MSAA to
   antialias and cannot do exact area; we should not adopt it. Sparse strips pay CPU on zoom, against the canvas goal.

### Adoption risk

- Fixing ADR-0031 is an engine-lane task (own research note, failure-class tests, generator edit). It changes the fragment
  coverage formula, so it touches every path pixel and the cold referee. High effort, medium risk, bounded by the independent
  band oracle ADR-0031 already specifies.
- 8x8 split of dense tiles: compute-side change in `compact`; contained.
- Ellipse/capsule/arc closed forms: contained, shader-only.

### Measure or judge

- **Pixel test**: the ADR-0031 fixtures (they exist as a table; turn them into tests that run against the GPU and fail today).
- **Verdict**: thin-stroke demos (chart lines, 1 px borders drawn as paths, spinner) against Chrome; already scored (ADR-0017 table),
  no demo lower.
- **Bench (T-311)**: a scene of 5k small paths (markers) and one 200k-vertex polyline, GPUI vs gui: CPU time to encode, GPU time,
  and for gui the compute pass times. GPUI's CPU binning is the thing to compare against our GPU binning at that size.
- **Judge**: whether a bounded small-path cache is worth it only if the markers scene shows flatten and bin dominating.

---

## 3. Colour and HDR

### What peers do

| Peer | Surface | Colour model | Gradients | Dither | Source |
| --- | --- | --- | --- | --- | --- |
| GPUI macOS | `BGRA8Unorm` CAMetalLayer; optionally the layer's colourspace is set to Display P3 (`use_display_p3`); no EDR | sRGB-encoded blending, values reinterpreted by the layer's colourspace | per-background flag `color_space == 1` mixes in OKLab (`srgb_to_oklab`) else sRGB | Bayer 4x4 ordered dither, +-1/255 on rgb, 1.5/255 on alpha | `references/zed/crates/gpui_apple/src/metal_renderer.rs:158-195`; `.../shaders.metal:1216-1287` |
| GPUI wgpu | wgpu surface default | same, OKLab flag | same | same Bayer dither | `references/zed/crates/gpui_wgpu/src/shaders.wgsl:425-440`, `:483-484` |
| Impeller/Flutter | Metal `BGR10_XR` and `BGR10_XR_sRGB` wide-gamut formats and `RGBA16Float`, on Apple3+ GPU families only; colours carry a space (`DlColorSpace`: sRGB, ExtendedSRGB, DisplayP3) | wide-gamut aware gradient generator | `IsWideGamut()` picks a different ramp | not found in this read | `references/flutter/engine/src/flutter/impeller/renderer/backend/metal/formats_mtl.h:37-70`, `:117-128`; `.../context_mtl.mm:48-51`; `references/flutter/engine/src/flutter/display_list/dl_color.h:13`; `.../impeller/entity/contents/gradient_generator.cc:58-63` |
| Chromium | `cc::TargetColorParams` carries a colour space and an optional `hdr_headroom` through paint; `PaintFlags` has a `dither` bit | colour-managed, content tagged | CSS default sRGB (Tailwind v4 uses `in oklab`) | `PaintFlags::isDither` | `references/chromium/cc/paint/target_color_params.h:18-36`; `references/chromium/cc/paint/paint_flags.h:91-92`, `:221` |
| wgpu 30 (our substrate) | `SurfaceConfiguration.color_space`: Metal reports Srgb, DisplayP3, PassThrough for 8-bit formats, adds ExtendedSrgb(Linear) and ExtendedDisplayP3 for `Rgba16Float`, and Bt2100Pq/Hlg for `Rgba16Float` and `Rgb10a2Unorm`; it sets `wantsExtendedDynamicRangeContent` for the HDR spaces and `CAMetalLayer.colorspace`; a `display_hdr_info` gives the EDR headroom multiplier | n/a | n/a | n/a | `references/wgpu/wgpu-hal/src/metal/adapter.rs:503-545`; `references/wgpu/wgpu-hal/src/metal/surface.rs:55-70`, `:286-342` |

### What we do

- Surface: first of `Bgra8Unorm` or `Rgba8Unorm`, never an sRGB view, so blending is on sRGB-encoded values as browsers blend
  (`crates/gui/src/gpu/mod.rs:1074-1081`; `crates/gui/src/gpu/shaders.wgsl:25-31`). `color_space: SurfaceColorSpace::Auto`
  (`crates/gui/src/gpu/mod.rs:1099`, `:1139`), which wgpu documents as "never a wide-gamut or HDR colour space"
  (`references/wgpu/CHANGELOG.md:565-567`), so macOS gets an sRGB layer.
- Gradients mix in OKLab with premultiplied alpha on the GPU (`crates/gui/src/gpu/common.wgsl:242-280`, `stops.wgsl:20`), as Tailwind v4 and CSS do
  (ADR-0003). Faithful to the reference.
- **No dither anywhere in `crates/gui/src/gpu`** (grep for dither and noise finds nothing). ADR-0017 promised blue-noise dithering of
  gradients and lists it under "Not built".
- No HDR or P3 path, no EDR headroom query; `crates/gui-display/src/macos.rs` has the CAMetalLayer plumbing for resize only.
- The canvas is a persistent texture blitted to the surface (`crates/gui/src/gpu/blit.wgsl`), so there is one natural place for an
  output transform.

### Where a peer is better, and why

1. **Dithering (GPUI, Chromium): a concrete, cheap gap.** Ordered Bayer dither at +-1/255 removes banding in dark, large or alpha
   gradients; Chromium sets a paint dither bit and GPUI does it in every gradient fragment. We have large gradients (shadcn
   backgrounds, charts' area fills, shadows blurred over dark themes). Chrome on this Mac dithers its gradients, so any banding we
   show is a verdict diff we cannot explain by layout. Risk: determinism. A position-keyed ordered dither is deterministic
   (no randomness, so `gui::random` is not touched) and fits replay; a blue-noise texture also is. The cold referee must tolerate or
   apply the same dither.
2. **Wide gamut.** Flutter and GPUI (optional) tag the layer or format with P3. Chrome on a P3 Mac shows CSS sRGB colours through
   colour management, so sRGB is correct for shadcn's palette; P3 only adds value for colours specified in `color(display-p3 ...)`,
   `oklch()` outside sRGB (shadcn v4 themes are authored in OKLCH, many chroma values near or beyond the sRGB edge are clipped
   by browsers on sRGB but shown in P3 on P3 displays in Chrome), images and video. Our colours already go through OKLab, so
   gamut mapping at the end is the natural place. Gain is real for OKLCH themes on P3 displays; whether Chrome shows them wider
   needs measuring (verdict compares Chrome's screenshot on this Mac; if Chrome's pixel output is wider than ours for a
   high-chroma token, we lose).
3. **HDR/EDR.** Only wgpu 30 offers the plumbing, no UI toolkit peer ships EDR UI. Targets named in AGENTS.md (colour and HDR) are
   met only with `Rgba16Float` and `ExtendedSrgbLinear` or `ExtendedDisplayP3` plus headroom from `display_hdr_info`
   (`surface.rs:55-70`). Cost: 2x memory and bandwidth on a retained full-window canvas (ADR-0016), more display power (wgpu's own
   comment at `surface.rs:286` says EDR costs power and memory), and blending semantics change (extended linear is linear, ours is
   encoded). That conflicts with ADR-0011 "blend sRGB-encoded as browsers do" for the HDR path only.
4. **Blend space.** Impeller says it blends in linear space and compensates text with a gamma exponent
   (`text_contents.cc:23-45`); browsers and we blend encoded. Chrome is the reference; no change.

### Adoption risk

- Dither: low. One function in the shared gradient code and the shadow, glow and filter outputs, plus the cold referee. Affects
  goldens once.
- P3 8-bit (`SurfaceColorSpace::DisplayP3`, Bgra8Unorm): medium. Every sRGB colour must be converted by a matrix at output
  (or in the blit), or colours appear oversaturated (GPUI's `use_display_p3` reinterprets values; copying that without a matrix
  would fail verdict). Needs `Bgra8Unorm` only, no memory cost. wgpu does the layer setting on Metal.
- HDR (`Rgba16Float`): high. A second target format for the canvas, the atlas path (R8 coverage is unaffected), the gamma row
  selection (luminance of an extended colour), readback tests, and Windows and Linux assumed-working rules (D302) with no way to
  verify here.

### Measure or judge

- **Pixel test**: render a dark `linear-gradient` and a large `radial-gradient` full-window; count distinct 8-bit values along a
  line and the maximum run length (banding metric). Chrome screenshot as the reference (same metric).
- **Verdict**: add one demo page of OKLCH tokens beyond sRGB (e.g. `oklch(0.7 0.3 150)`) and compare to Chrome on this display;
  decides whether P3 output is a gap or Chrome also clips.
- **Bench (T-311)**: for HDR, only frame time and power of `Rgba16Float` vs `Bgra8Unorm` for the same scene.
- **Judge**: whether an EDR UI is wanted at all before the release standard; AGENTS.md names HDR as an ambition, but
  `docs/release-standard.md` has no R-row for it (grep finds none).

---

## Gaps worth closing, ranked

| # | Gap | Expected gain | Cost | Evidence needed first |
| --- | --- | --- | --- | --- |
| 1 | **Light-on-dark text is unmeasured; macOS dilation ignores text colour** (GPUI picks one of 5 levels from luminance, `gpui_apple/src/text_system.rs:226-237`) | Dark mode is half of shadcn; a 5 to 15% ink error on every dark page if the black-on-white fit does not transfer (the earlier fit was 5 to 17% off before correction) | Small: add rows to `text-sample.tsv`/`.html`, run `text.sh`; fix is a colour term in the dilation or the gamma row, possibly a glyph-key field | `text.sh` on white-on-dark and grey-on-white: ink ratio outside 0.95 to 1.05 |
| 2 | **Gradients are not dithered** (GPUI Bayer 4x4, `shaders.metal:1227-1287`, `shaders.wgsl:425-484`; Chromium `PaintFlags::isDither`) | Removes visible banding on dark and large gradients and shadows; deterministic ordered dither costs a few ALU ops per gradient fragment | Small to medium: one WGSL function in `common.wgsl`/`stops.wgsl`, referee must apply the same offset | Banding metric against a Chrome screenshot of the same gradient; if Chrome shows none and we show steps, confirmed |
| 3 | **Path coverage defects (ADR-0031)**: disjoint opposite-orientation strips cancel, doubled even-odd contours give 255, clips lose subpixel position | Correctness at joins, self-overlapping strokes and clipped partial pixels; the item no peer solves exactly | High (engine lane, new oracle, fragment formula change) | The ADR-0031 fixtures as failing GPU tests; visual impact on real stroke joins is "unmeasured" per the ADR |
| 4 | **Wide gamut output on macOS** (wgpu `SurfaceColorSpace::DisplayP3` at `adapter.rs:513-515`; Flutter `DlColorSpace`) | OKLCH theme tokens beyond sRGB look as Chrome shows them on P3 displays; no memory cost on `Bgra8Unorm` | Medium: matrix at the blit, surface colour space choice, verdict fixtures, goldens | One OKLCH out-of-sRGB demo; Chrome's screenshot on this Mac wider than ours |
| 5 | **Dense-tile loop and no small-path reuse** (ADR-0017 "Not met"; Skia's small-path atlas `Device.cpp:2279-2287`) | Bounded cost for huge single paths and for many identical markers | Medium: 8x8 tile split in `compact`; a cache keyed by (path, style, matrix) shared across instances | GPU-PEER-BENCH markers scene (5k small paths) and one 200k-vertex polyline: pass time share of flatten and bin |
| 6 | **HDR/EDR** (`Rgba16Float`, `wantsExtendedDynamicRangeContent`, `display_hdr_info`: all inside wgpu 30, `surface.rs:55-70`, `:286-342`) | Fulfils the HDR ambition; no peer UI toolkit ships it, so a differentiator, but no release row asks for it | High: second target format, blend-space split, power and memory (retained full-window canvas doubles) | A product decision (release standard row) and a quiet-machine power/bandwidth measurement |
| 7 | **Closed forms for ellipse, capsule, arc** (Impeller `uber_sdf_contents.cc:19-40`) | Cheaper spinners and avatars; no quality change (exact area already) | Small to medium | Path-pass time on spinner and avatar demos from GPU-PEER-BENCH |
| 8 | **Stroke expansion by Euler spirals** (Levien and Uguray; Skia `TessellateStrokesRenderStep`) | Fewer segments on wide curved strokes | Medium | Segment counts on a chart line scene |

Not worth chasing from this evidence: Zed's contrast/gamma formula (Skia's table is the Chrome reference and already ported), an
SDF text atlas (Makepad; worse at small sizes, a second pipeline), stencil-then-cover or MSAA paths (lower quality than exact area,
Skia itself routes small paths away from it), vello compute or sparse strips as renderers (rejected in ADR-0017).

Uncertain and flagged: Impeller's "we render in linear space" comment was read from text_contents.cc only, not from the
compositor; Chromium's colour-managed blend space was not re-read (clone lacks `ui/gfx`); whether macOS Chrome 145 applies
colour-dependent CoreText dilation to its A8 glyph masks was inferred from GPUI's code and from our own fit, not verified in
Skia (`src/core` absent). Gap 1's evidence step is how to settle it.
