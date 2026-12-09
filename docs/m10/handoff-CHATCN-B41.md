Status: CODED

# CHATCN-B41 Effects 1

All 19 B41 rows have new source, gallery and scenario coverage. The files remain unwired. No Cargo command or scenario was run.

## Wiring

Add to `crates/chatcn/src/effects/mod.rs`:

```rust
mod line_draw_reveal;
pub use line_draw_reveal::{line_draw_reveal, LineDrawRevealProps, DrawOrder, DrawStroke};
mod highlight_sweep;
pub use highlight_sweep::{highlight_sweep, HighlightSweepProps, HighlightLine, HighlightTone, HighlightVariant, HighlightSweepGroup, highlight_sweep_trigger};
mod glyph_morph;
pub use glyph_morph::{glyph_morph, GlyphMorphProps, MorphGlyph};
mod engrave_image;
pub use engrave_image::{engrave_image, EngraveImageProps};
mod flip_dot_display;
pub use flip_dot_display::{flip_dot_display, FlipDotDisplayProps, FlipDotOverflow, FlipDotSweep};
mod e_ink_panel;
pub use e_ink_panel::{e_ink_panel, EInkPanelProps, EInkRefresh, EInkRow, e_ink_text};
mod contour_field;
pub use contour_field::{contour_field, ContourFieldProps};
mod particle_text;
pub use particle_text::{particle_text, ParticleTextProps};
mod particle_image;
pub use particle_image::{particle_image, ParticleImageProps};
mod wireframe_globe;
pub use wireframe_globe::{wireframe_globe, WireframeGlobeProps, GlobeVariant, GlobeBackface, GlobeMarker};
mod oscilloscope;
pub use oscilloscope::{oscilloscope, OscilloscopeProps, ScopeMode};
mod text_scramble;
pub use text_scramble::{text_scramble, TextScrambleProps, ScrambleTrigger, ScrambleGlyphs, ScrambleElement};
mod text_roll;
pub use text_roll::{text_roll, TextRollProps, TextRollDirection};
mod word_sync_captions;
pub use word_sync_captions::{word_sync_captions, WordSyncCaptionsProps, SyncWord, WordSyncVariant};
mod dither_video;
pub use dither_video::{dither_video, DitherVideoProps, VideoEffectStatus, VideoEffectLabels, VideoEffectInput, DitherAlgorithm};
mod ascii_video;
pub use ascii_video::{AsciiVideoProps, ASCII_FINE_RAMP, ascii_video};
mod ascii_3d;
pub use ascii_3d::{ascii_3d, Ascii3dProps, AsciiShape, AsciiMotion, AsciiPose};
mod pixel_image;
pub use pixel_image::{pixel_image, PixelImageProps, EffectRaster, EffectImageStatus};
mod pixel_font;
pub use pixel_font::{pixel_font, PixelFontProps, PixelFace, PixelDot, PixelTextLayout, pixel_glyph, layout_pixel_text};
```

Add `pub mod effects;` and this new entry inside `PAGES` in `crates/chatcn/src/gallery/mod.rs`:

```rust
Category {
    title: "Effects 1",
    pages: effects::PAGES,
},
```

The new `crates/chatcn/src/gallery/effects/mod.rs` contains the module and `Page::new` entry for every effect, in manifest order. Add `mod effects;` to `crates/chatcn/tests/it/main.rs`.

## Coverage

Source and gallery filenames below are relative to `crates/chatcn/src/effects/` and `crates/chatcn/src/gallery/effects/`. All test names are in `crates/chatcn/tests/it/effects.rs`.

| File | Public items | Scenario |
| --- | --- | --- |
| `line_draw_reveal.rs` | `line_draw_reveal`, `LineDrawRevealProps`, `DrawOrder`, `DrawStroke` | `line_draw_reveal_reports_the_drawing_name` |
| `highlight_sweep.rs` | `highlight_sweep`, `HighlightSweepProps`, `HighlightLine`, `HighlightTone`, `HighlightVariant`, `HighlightSweepGroup`, `highlight_sweep_trigger` | `highlight_sweep_keeps_the_phrase_readable` |
| `glyph_morph.rs` | `glyph_morph`, `GlyphMorphProps`, `MorphGlyph` | `glyph_morph_honors_the_accessible_glyph_name` |
| `engrave_image.rs` | `engrave_image`, `EngraveImageProps` | `engrave_image_names_the_engraving` |
| `flip_dot_display.rs` | `flip_dot_display`, `FlipDotDisplayProps`, `FlipDotOverflow`, `FlipDotSweep` | `flip_dot_display_announces_the_board_value` |
| `e_ink_panel.rs` | `e_ink_panel`, `EInkPanelProps`, `EInkRefresh`, `EInkRow`, `e_ink_text` | `e_ink_panel_keeps_the_brief_as_real_text` |
| `contour_field.rs` | `contour_field`, `ContourFieldProps` | `contour_field_names_the_contour_map` |
| `particle_text.rs` | `particle_text`, `ParticleTextProps` | `particle_text_names_the_particle_words` |
| `particle_image.rs` | `particle_image`, `ParticleImageProps` | `particle_image_names_the_particle_image` |
| `wireframe_globe.rs` | `wireframe_globe`, `WireframeGlobeProps`, `GlobeVariant`, `GlobeBackface`, `GlobeMarker` | `wireframe_globe_includes_marker_names` |
| `oscilloscope.rs` | `oscilloscope`, `OscilloscopeProps`, `ScopeMode` | `oscilloscope_names_the_scope` |
| `text_scramble.rs` | `text_scramble`, `TextScrambleProps`, `ScrambleTrigger`, `ScrambleGlyphs`, `ScrambleElement` | `text_scramble_preserves_final_heading` |
| `text_roll.rs` | `text_roll`, `TextRollProps`, `TextRollDirection` | `text_roll_announces_only_the_current_label` |
| `word_sync_captions.rs` | `word_sync_captions`, `WordSyncCaptionsProps`, `SyncWord`, `WordSyncVariant` | `word_sync_captions_keeps_words_in_reading_order` |
| `dither_video.rs` | `dither_video`, `DitherVideoProps`, `VideoEffectStatus`, `VideoEffectLabels`, `VideoEffectInput`, `DitherAlgorithm` | `dither_video_names_the_frame` |
| `ascii_video.rs` | `ascii_video`, `AsciiVideoProps`, `ASCII_FINE_RAMP` | `ascii_video_names_the_ascii_frame` |
| `ascii_3d.rs` | `ascii_3d`, `Ascii3dProps`, `AsciiShape`, `AsciiMotion`, `AsciiPose` | `ascii_3d_names_the_ray_marched_shape` |
| `pixel_image.rs` | `pixel_image`, `PixelImageProps`, `EffectRaster`, `EffectImageStatus` | `pixel_image_exposes_the_image_description` |
| `pixel_font.rs` | `pixel_font`, `PixelFontProps`, `PixelFace`, `PixelDot`, `PixelTextLayout`, `pixel_glyph`, `layout_pixel_text` | `pixel_font_keeps_the_real_text` |

Extra scenarios cover timed completion, live text, e-ink chunking, video host pause and paused text selection, changed-dot counts, fixed-width digits, and malformed pixel buffers.

## Engine gaps and verification notes

- Image effects take a decoded RGBA raster. Video effects take decoded frames, camera and decode status, and host capture or playback callbacks. The shared WebGL backend, acquisition, decoder visibility and stream lifetime belong to the host. The frame pacing is entirely event driven.
- Line Draw Reveal and Glyph Morph take normalized polylines. Hosted SVG import, inherited SVG transforms, and access to native icon stroke geometry would require an engine API. Native icons that are supplied are used at rest.
- Highlight Sweep takes line boxes when a phrase wraps. The fallback measures the whole phrase once per layout. Particle Text samples the pixel face. Sampling shaped font outlines into points would require a text engine API.
- E-ink Panel keeps keyed real text and its changed-row layer independent. Full refresh uses a bounded low-contrast wash rather than page inversion or an inert snapshot of arbitrary children. Capture of arbitrary retained descendants and per-window flash budgeting would need an engine contract.
- Contour Field, Wireframe Globe, Oscilloscope and ASCII 3D use owned `gui::clock` ticks. They honor the window visibility flag and caller-supplied viewport visibility. The engine has no general viewport-intersection binding for drawing nodes.
- Forced colors, high contrast preferences, display-pixel snapping, native end-stroke alignment, flick inertia, and exact visual parity still need verification or follow-through. Check normal and cold scenarios and compare the gallery frames to the captured references after wiring.

## Self-check

- Replaced calls to `Color::mix` in the retained painters with `Color::mix_oklab`. The former method belongs to `Oklch`.
- Checked the timer callbacks, run-once captures, and gallery and scenario signatures against the local sources. Shared timeline and tween helpers schedule through `gui::clock` and gate decorative motion and window visibility.
- Scoped rustfmt and the export and scenario name checks passed. No Cargo command or scenario was run. Compile, runtime and frame verification remain with the verifier.
