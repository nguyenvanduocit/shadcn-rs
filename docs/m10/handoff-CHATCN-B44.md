Status: CODED

# CHATCN-B44 Effects 4

All 18 manifest entries have new component and gallery files. The scenario file contains 27 authored scenarios. Scoped rustfmt and the manifest file check passed. The batch remains unwired. First compilation, plain and cold scenarios, and gallery frame review remain with the verifier.

## Wiring after B43

Append to `crates/chatcn/src/effects/mod.rs`.

```rust
mod pixel_grid_loader;
pub use pixel_grid_loader::{pixel_grid_loader, PixelGridLoaderProps, LoaderPattern};
mod bayer_loader;
pub use bayer_loader::{bayer_loader, BayerLoaderProps, BayerMatrix};
mod dot_matrix_loader;
pub use dot_matrix_loader::{dot_matrix_loader, DotMatrixLoaderProps, DotMatrixVariant};
mod led_matrix;
pub use led_matrix::{led_matrix, LedMatrixProps, MatrixValue, MatrixAlign, MatrixSize};
mod split_flap;
pub use split_flap::{split_flap, SplitFlapProps};
mod ascii_spinner_set;
pub use ascii_spinner_set::{ascii_spinner_set, AsciiSpinnerSetProps, AsciiSpinnerKind, AsciiSpinnerDefinition};
mod braille_progress;
pub use braille_progress::{braille_progress, BrailleProgressProps, ProgressDisplayStatus, BrailleTrack, braille_cell};
mod segmented_progress;
pub use segmented_progress::{segmented_progress, SegmentedProgressProps, SegmentedProgressSize, SegmentedStatusLabels};
mod effect_engine;
pub use effect_engine::{effect_engine, EffectEngineProps, EffectBackingStore, fit_effect_backing_store, effect_cell_pixels, use_effect_colors, use_effect_clock, use_effect_progress, create_effect_drawing};
mod dither_image;
pub use dither_image::{dither_image, DitherImageProps, EffectImageInput, EffectImageView, effect_image_frame, ImageDither};
mod dither_gradient;
pub use dither_gradient::{dither_gradient, DitherGradientProps, DitherGradientKind, gradient_coverage, dither_gradient_with};
mod dither_field;
pub use dither_field::{dither_field, DitherFieldProps, DitherFieldMode};
mod halftone_image;
pub use halftone_image::{halftone_image, HalftoneImageProps, HalftoneImageShape};
mod ascii_image;
pub use ascii_image::{ascii_image, AsciiImageProps, AsciiImageRenderer};
mod ascii_heading;
pub use ascii_heading::{ascii_heading, AsciiHeadingProps, AsciiHeadingFont, AsciiHeadingFallback, render_ascii_heading};
mod film_grain;
pub use film_grain::{film_grain, FilmGrainProps, FilmGrainBlend, film_grain_with};
mod loupe;
pub use loupe::{loupe, LoupeProps, LoupeShape};
mod dither_avatar;
pub use dither_avatar::{dither_avatar, DitherAvatarProps, DitherAvatarLook, AvatarPrintShape, AvatarPresence};
```

Append to `crates/chatcn/src/gallery/effects/mod.rs` after the B43 page slice.

```rust
pub mod pixel_grid_loader;
pub mod bayer_loader;
pub mod dot_matrix_loader;
pub mod led_matrix;
pub mod split_flap;
pub mod ascii_spinner_set;
pub mod braille_progress;
pub mod segmented_progress;
pub mod effect_engine;
pub mod dither_image;
pub mod dither_gradient;
pub mod dither_field;
pub mod halftone_image;
pub mod ascii_image;
pub mod ascii_heading;
pub mod film_grain;
pub mod loupe;
pub mod dither_avatar;

/// Effects 4 pages, in manifest order.
pub const PAGES_4: &[Page] = &[
    Page::new("pixel-grid-loader", pixel_grid_loader::render, pixel_grid_loader::script),
    Page::new("bayer-loader", bayer_loader::render, bayer_loader::script),
    Page::new("dot-matrix-loader", dot_matrix_loader::render, dot_matrix_loader::script),
    Page::new("led-matrix", led_matrix::render, led_matrix::script),
    Page::new("split-flap", split_flap::render, split_flap::script),
    Page::new("ascii-spinner-set", ascii_spinner_set::render, ascii_spinner_set::script),
    Page::new("braille-progress", braille_progress::render, braille_progress::script),
    Page::new("segmented-progress", segmented_progress::render, segmented_progress::script),
    Page::new("effect-engine", effect_engine::render, effect_engine::script),
    Page::new("dither-image", dither_image::render, dither_image::script),
    Page::new("dither-gradient", dither_gradient::render, dither_gradient::script),
    Page::new("dither-field", dither_field::render, dither_field::script),
    Page::new("halftone-image", halftone_image::render, halftone_image::script),
    Page::new("ascii-image", ascii_image::render, ascii_image::script),
    Page::new("ascii-heading", ascii_heading::render, ascii_heading::script),
    Page::new("film-grain", film_grain::render, film_grain::script),
    Page::new("loupe", loupe::render, loupe::script),
    Page::new("dither-avatar", dither_avatar::render, dither_avatar::script),
];
```

Add this entry to `PAGES` in `crates/chatcn/src/gallery/mod.rs` after Effects 3. It uses the existing `pub mod effects;` declaration.

```rust
Category {
    title: "Effects 4",
    pages: effects::PAGES_4,
},
```

Add `mod effects_4;` to `crates/chatcn/tests/it/main.rs`.

## Coverage

The file column applies to both `crates/chatcn/src/effects/` and `crates/chatcn/src/gallery/effects/`. Scenarios live in `crates/chatcn/tests/it/effects_4.rs`.

| File | Public items | Scenario |
| --- | --- | --- |
| `pixel_grid_loader.rs` | `pixel_grid_loader`, `PixelGridLoaderProps`, `LoaderPattern` | `pixel_grid_loader_exposes_a_single_named_pattern` |
| `bayer_loader.rs` | `bayer_loader`, `BayerLoaderProps`, `BayerMatrix` | `bayer_loader_names_the_ordered_matrix` |
| `dot_matrix_loader.rs` | `dot_matrix_loader`, `DotMatrixLoaderProps`, `DotMatrixVariant` | `dot_matrix_loader_announces_the_whole_scrolling_label` |
| `led_matrix.rs` | `led_matrix`, `LedMatrixProps`, `MatrixValue`, `MatrixAlign`, `MatrixSize` | `led_matrix_keeps_real_readable_text` |
| `split_flap.rs` | `split_flap`, `SplitFlapProps` | `split_flap_retains_the_departure_label` |
| `ascii_spinner_set.rs` | `ascii_spinner_set`, `AsciiSpinnerSetProps`, `AsciiSpinnerKind`, `AsciiSpinnerDefinition` | `ascii_spinner_set_keeps_glyphs_out_of_the_accessible_name` |
| `braille_progress.rs` | `braille_progress`, `BrailleProgressProps`, `ProgressDisplayStatus`, `BrailleTrack`, `braille_cell` | `braille_progress_reports_the_fraction_and_failed_state` |
| `segmented_progress.rs` | `segmented_progress`, `SegmentedProgressProps`, `SegmentedProgressSize`, `SegmentedStatusLabels` | `segmented_progress_announces_percent_and_status` |
| `effect_engine.rs` | `effect_engine`, `EffectEngineProps`, `EffectBackingStore`, `fit_effect_backing_store`, `effect_cell_pixels`, `use_effect_colors`, `use_effect_clock`, `use_effect_progress`, `create_effect_drawing` | `effect_engine_names_the_shared_frame_preview` |
| `dither_image.rs` | `dither_image`, `DitherImageProps`, `EffectImageInput`, `EffectImageView`, `effect_image_frame`, `ImageDither` | `dither_image_names_the_still_image` |
| `dither_gradient.rs` | `dither_gradient`, `DitherGradientProps`, `DitherGradientKind`, `gradient_coverage`, `dither_gradient_with` | `dither_gradient_keeps_the_overlay_as_text` |
| `dither_field.rs` | `dither_field`, `DitherFieldProps`, `DitherFieldMode` | `dither_field_names_the_ripple_field` |
| `halftone_image.rs` | `halftone_image`, `HalftoneImageProps`, `HalftoneImageShape` | `halftone_image_preserves_the_image_name` |
| `ascii_image.rs` | `ascii_image`, `AsciiImageProps`, `AsciiImageRenderer` | `ascii_image_names_the_whole_grid` |
| `ascii_heading.rs` | `ascii_heading`, `AsciiHeadingProps`, `AsciiHeadingFont`, `AsciiHeadingFallback`, `render_ascii_heading` | `ascii_heading_preserves_a_real_heading` |
| `film_grain.rs` | `film_grain`, `FilmGrainProps`, `FilmGrainBlend`, `film_grain_with` | `film_grain_keeps_underlying_text_readable` |
| `loupe.rs` | `loupe`, `LoupeProps`, `LoupeShape` | `loupe_exposes_keyboard_help_with_the_image_name` |
| `dither_avatar.rs` | `dither_avatar`, `DitherAvatarProps`, `DitherAvatarLook`, `AvatarPrintShape`, `AvatarPresence` | `dither_avatar_names_the_person_and_presence` |

Additional scenarios cover delayed entry and reserved geometry, unique definitions for the 30 spinner kinds, braille bit order, the backing pixel cap, mounted LED updates, loupe keyboard focus and dismissal, a bound field pause, gradient direction, and the host image reload callback. The galleries also script retained board updates and magnifier controls.

## Engine gaps and verification notes

- Native image effects take a decoded `EffectRaster` and optional host status and retry callbacks. The retained drawing implementation covers the sampled luminance paths and native image reveal. Browser image decoding and capture, WebGL renderers, worker transfers, and color-preserving intermediate sampling need host or engine support.
- The Effect Engine preview shares one owned clock across its tiles. Callers can pass that clock to several effects in one mount. Native window visibility and the provided offscreen flags suspend applicable effects. Precise viewport-driven suspension, an application-wide effect clock registry and device pixel ratio discovery require host integration.
- Film Grain approximates its blend variants with tinted normal-alpha paint. The loupe draws a grid from the decoded image dimensions and clips through native layout. Verify device-pixel alignment and touch press arbitration on the target host.
- Dither Field's Simplex variant uses layered waves. Verify its appearance against the reference preview along with the retained print effects and the font fallbacks. Forced colors and increased-contrast media preferences need native host bindings.
- No Cargo command or scenario was run. Verify the pointer, focus, press, and reduced-motion paths after wiring, including status and retry callbacks changed while mounted.

## Self-check

- Corrected the segment label row to use `Justify::Between`, switched image and flap interpolation to `Color::mix_oklab`, and removed an unused import. Pausing the Effect Engine preview now suspends its progress creep as well as its tile clock.
- Checked frame callbacks, loupe drag and keyboard fields, drawing and image methods, gallery scripts, and scenario helpers against the local API definitions.
- Scoped rustfmt and the export and scenario name checks passed. No Cargo command or scenario was run. Compile, runtime and frame verification remain with the verifier.
