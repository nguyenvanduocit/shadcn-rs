Status: CODED

# CHATCN-B42 Effects 2

All 19 B42 elements have new source and gallery files and scenarios in `crates/chatcn/tests/it/effects_2.rs`. The files remain unwired. No Cargo command or scenario was run.

## Wiring after B41

Append to `crates/chatcn/src/effects/mod.rs`.

```rust
mod threshold_reveal;
pub use threshold_reveal::{threshold_reveal, ThresholdRevealProps, RevealProgress, RevealRenderer};
mod dissolve_transition;
pub use dissolve_transition::{dissolve_transition, DissolveTransitionProps, DissolveOrder, DissolveStatus};
mod iris_reveal;
pub use iris_reveal::{iris_reveal, IrisRevealProps, IrisOrigin, iris_reveal_with};
mod scanline_loader;
pub use scanline_loader::{scanline_loader, ScanlineLoaderProps, ScanDirection};
mod tile_flip_loader;
pub use tile_flip_loader::{tile_flip_loader, TileFlipLoaderProps, LoaderSize, TileGrid};
mod square_morph_loader;
pub use square_morph_loader::{square_morph_loader, SquareMorphLoaderProps};
mod token_rate_meter;
pub use token_rate_meter::{token_rate_meter, TokenRateMeterProps, TokenRateStatus, TokenRateVariant, TokenRateLabels};
mod skeleton_data_set;
pub use skeleton_data_set::{skeleton_data_set, SkeletonDataSetProps, SkeletonTableSpec, SkeletonKind, skeleton_code, skeleton_table, skeleton_chart, skeleton_map};
mod progress_toast_stack;
pub use progress_toast_stack::{progress_toast_stack, ProgressToastStackProps, ProgressToastStatus, ProgressToastItem, ProgressToastPosition, ProgressToastStrategy};
mod denoise_placeholder;
pub use denoise_placeholder::{denoise_placeholder, DenoisePlaceholderProps, ImageGenerationStatus, ImageGeneration};
mod dither_progress_placeholder;
pub use dither_progress_placeholder::{dither_progress_placeholder, DitherProgressPlaceholderProps, DitherStage};
mod contour_loader;
pub use contour_loader::{contour_loader, ContourLoaderProps};
mod halftone_loader;
pub use halftone_loader::{halftone_loader, HalftoneLoaderProps, HalftoneMode};
mod ascii_wave_loader;
pub use ascii_wave_loader::{ascii_wave_loader, AsciiWaveLoaderProps, AsciiWavePattern};
mod blur_up_image;
pub use blur_up_image::{blur_up_image, BlurUpImageProps, BlurUpTone};
mod variant_crossfade;
pub use variant_crossfade::{variant_crossfade, VariantCrossfadeProps, ImageVariant};
mod inpaint_reveal;
pub use inpaint_reveal::{inpaint_reveal, InpaintRevealProps, InpaintMask, InpaintEffect};
mod upscale_reveal;
pub use upscale_reveal::{upscale_reveal, UpscaleRevealProps, UpscaleFactor, UpscaleLowStyle};
mod gallery_view_transition;
pub use gallery_view_transition::{gallery_view_transition, GalleryViewTransitionProps, GalleryEffectItem, GalleryTransition};
```

Append to `crates/chatcn/src/gallery/effects/mod.rs`. The separate slice keeps the Effects 1 and Effects 2 category labels as recorded in the manifest.

```rust
pub mod threshold_reveal;
pub mod dissolve_transition;
pub mod iris_reveal;
pub mod scanline_loader;
pub mod tile_flip_loader;
pub mod square_morph_loader;
pub mod token_rate_meter;
pub mod skeleton_data_set;
pub mod progress_toast_stack;
pub mod denoise_placeholder;
pub mod dither_progress_placeholder;
pub mod contour_loader;
pub mod halftone_loader;
pub mod ascii_wave_loader;
pub mod blur_up_image;
pub mod variant_crossfade;
pub mod inpaint_reveal;
pub mod upscale_reveal;
pub mod gallery_view_transition;

/// Effects 2 pages, in manifest order.
pub const PAGES_2: &[Page] = &[
    Page::new("threshold-reveal", threshold_reveal::render, threshold_reveal::script),
    Page::new("dissolve-transition", dissolve_transition::render, dissolve_transition::script),
    Page::new("iris-reveal", iris_reveal::render, iris_reveal::script),
    Page::new("scanline-loader", scanline_loader::render, scanline_loader::script),
    Page::new("tile-flip-loader", tile_flip_loader::render, tile_flip_loader::script),
    Page::new("square-morph-loader", square_morph_loader::render, square_morph_loader::script),
    Page::new("token-rate-meter", token_rate_meter::render, token_rate_meter::script),
    Page::new("skeleton-data-set", skeleton_data_set::render, skeleton_data_set::script),
    Page::new("progress-toast-stack", progress_toast_stack::render, progress_toast_stack::script),
    Page::new("denoise-placeholder", denoise_placeholder::render, denoise_placeholder::script),
    Page::new("dither-progress-placeholder", dither_progress_placeholder::render, dither_progress_placeholder::script),
    Page::new("contour-loader", contour_loader::render, contour_loader::script),
    Page::new("halftone-loader", halftone_loader::render, halftone_loader::script),
    Page::new("ascii-wave-loader", ascii_wave_loader::render, ascii_wave_loader::script),
    Page::new("blur-up-image", blur_up_image::render, blur_up_image::script),
    Page::new("variant-crossfade", variant_crossfade::render, variant_crossfade::script),
    Page::new("inpaint-reveal", inpaint_reveal::render, inpaint_reveal::script),
    Page::new("upscale-reveal", upscale_reveal::render, upscale_reveal::script),
    Page::new("gallery-view-transition", gallery_view_transition::render, gallery_view_transition::script),
];
```

Append to `PAGES` in `crates/chatcn/src/gallery/mod.rs` after the Effects 1 entry. Reuse the declaration `pub mod effects;` from B41.

```rust
Category {
    title: "Effects 2",
    pages: effects::PAGES_2,
},
```

Add `mod effects_2;` to `crates/chatcn/tests/it/main.rs`.

## Coverage

Names below are relative to `crates/chatcn/src/effects/` and `crates/chatcn/src/gallery/effects/`. Scenarios are in `crates/chatcn/tests/it/effects_2.rs`.

| File | Public items | Scenario |
| --- | --- | --- |
| `threshold_reveal.rs` | `threshold_reveal`, `ThresholdRevealProps`, `RevealProgress`, `RevealRenderer` | `threshold_reveal_names_the_developing_image` |
| `dissolve_transition.rs` | `dissolve_transition`, `DissolveTransitionProps`, `DissolveOrder`, `DissolveStatus` | `dissolve_transition_names_the_decoded_variation` |
| `iris_reveal.rs` | `iris_reveal`, `IrisRevealProps`, `IrisOrigin`, `iris_reveal_with` | `iris_reveal_preserves_the_revealed_content` |
| `scanline_loader.rs` | `scanline_loader`, `ScanlineLoaderProps`, `ScanDirection` | `scanline_loader_keeps_the_frame_size` |
| `tile_flip_loader.rs` | `tile_flip_loader`, `TileFlipLoaderProps`, `LoaderSize`, `TileGrid` | `tile_flip_loader_reserves_nine_tile_board` |
| `square_morph_loader.rs` | `square_morph_loader`, `SquareMorphLoaderProps` | `square_morph_loader_holds_the_indicator_slot` |
| `token_rate_meter.rs` | `token_rate_meter`, `TokenRateMeterProps`, `TokenRateStatus`, `TokenRateVariant`, `TokenRateLabels` | `token_rate_meter_renders_the_wait_state` |
| `skeleton_data_set.rs` | `skeleton_data_set`, `SkeletonDataSetProps`, `SkeletonTableSpec`, `SkeletonKind`, `skeleton_code`, `skeleton_table`, `skeleton_chart`, `skeleton_map` | `skeleton_data_set_reserves_the_table_footprint` |
| `progress_toast_stack.rs` | `progress_toast_stack`, `ProgressToastStackProps`, `ProgressToastStatus`, `ProgressToastItem`, `ProgressToastPosition`, `ProgressToastStrategy` | `progress_toast_stack_names_each_progress_bar` |
| `denoise_placeholder.rs` | `denoise_placeholder`, `DenoisePlaceholderProps`, `ImageGenerationStatus`, `ImageGeneration` | `denoise_placeholder_reports_sampler_steps` |
| `dither_progress_placeholder.rs` | `dither_progress_placeholder`, `DitherProgressPlaceholderProps`, `DitherStage` | `dither_progress_placeholder_reports_the_tone_stage` |
| `contour_loader.rs` | `contour_loader`, `ContourLoaderProps` | `contour_loader_retains_the_loading_label` |
| `halftone_loader.rs` | `halftone_loader`, `HalftoneLoaderProps`, `HalftoneMode` | `halftone_loader_retains_the_print_label` |
| `ascii_wave_loader.rs` | `ascii_wave_loader`, `AsciiWaveLoaderProps`, `AsciiWavePattern` | `ascii_wave_loader_shows_the_loading_label` |
| `blur_up_image.rs` | `blur_up_image`, `BlurUpImageProps`, `BlurUpTone` | `blur_up_image_holds_the_preview_crop` |
| `variant_crossfade.rs` | `variant_crossfade`, `VariantCrossfadeProps`, `ImageVariant` | `variant_crossfade_labels_the_first_decoded_variant` |
| `inpaint_reveal.rs` | `inpaint_reveal`, `InpaintRevealProps`, `InpaintMask`, `InpaintEffect` | `inpaint_reveal_keeps_source_name_during_edit` |
| `upscale_reveal.rs` | `upscale_reveal`, `UpscaleRevealProps`, `UpscaleFactor`, `UpscaleLowStyle` | `upscale_reveal_reports_source_and_target_widths` |
| `gallery_view_transition.rs` | `gallery_view_transition`, `GalleryViewTransitionProps`, `GalleryEffectItem`, `GalleryTransition` | `gallery_view_transition_exposes_the_open_tile_controls` |

Additional scenarios exercise delayed presence and stable dimensions, the meter's terminal announcement, toast expiry, step precedence, inert iris content, keeping the previous variant on decode failure, modal navigation and image retry.

## Engine gaps and verification notes

- These effects consume decoded `EffectRaster` values. Source selection, fetching, HTML image attributes, ThumbHash decoding, canvas/WebGL selection and forced-colors media-query equivalents require host integration. Blur Up Image accepts the already decoded ThumbHash preview. The native image remains the final color layer.
- Iris clips a retained child using a rounded box with compensated child coordinates. Inpaint takes normalized contours or a grayscale raster and composites the decoded result in quantized scanline strips. General path masks, GPU color sampling and cross-layer snapshots remain engine gaps.
- Dissolve uses a stable luminance-cell stencil over the previous decoded picture and hands off to full color. A continuous full-color snapshot at mid-swap would require retained framebuffer sampling. Gallery uses a measured native FLIP for the shared/auto/FLIP choices. Its close path uses shadcn dialog presence and focus restoration.
- The pending loaders reuse B41 clock and pause controls and stop on reduced motion, pause and window visibility. An offscreen host can stop the patterns explicitly. Pausing in a still scene does not start an independent ticker. Contour Loader reuses the B41 terrain renderer, which shades its index lines by weight and opacity from one ink.
- Compilation and normal, cold and gallery verification remain with the B42 verifier. Compare discrete transitions and motion against the local captures after wiring.

## Self-check

- Corrected `Color` interpolation in the reveal and skeleton painters. Scanline Loader now keeps the band position in a computed value so repeated clock samples during its end hold leave layout clean.
- Checked the decoder and reveal helpers against B41, the retained branch and list APIs against gui, and gallery and scenario calls against their local definitions.
- Scoped rustfmt and the export and scenario name checks passed. No Cargo command or scenario was run. Compile, runtime and frame verification remain with the verifier.
