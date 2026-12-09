Status: CODED

# CHATCN-B43 Effects 3

All 19 B43 elements have new source and gallery files. `crates/chatcn/tests/it/effects_3.rs` contains 28 authored scenarios. The files are unwired. Scoped rustfmt and the batch manifest check passed. No Cargo command or scenario was run.

## Wiring after B42

Append to `crates/chatcn/src/effects/mod.rs`:

```rust
mod dither_reveal;
pub use dither_reveal::{dither_reveal, DitherRevealProps, ImageRevealStatus, ImageReveal};
mod error_diffusion_reveal;
pub use error_diffusion_reveal::{error_diffusion_reveal, ErrorDiffusionRevealProps, DiffusionKernel, diffuse_monochrome};
mod pixelate_reveal;
pub use pixelate_reveal::{pixelate_reveal, PixelateRevealProps};
mod interlace_reveal;
pub use interlace_reveal::{interlace_reveal, InterlaceRevealProps, InterlacePattern, interlace_pass};
mod scan_reveal;
pub use scan_reveal::{scan_reveal, ScanRevealProps};
mod denoise_reveal;
pub use denoise_reveal::{denoise_reveal, DenoiseRevealProps};
mod halftone_reveal;
pub use halftone_reveal::{halftone_reveal, HalftoneRevealProps};
mod ascii_reveal;
pub use ascii_reveal::{ascii_reveal, AsciiRevealProps, AsciiRevealMode};
mod tile_reveal;
pub use tile_reveal::{tile_reveal, TileRevealProps};
mod mosaic_shuffle;
pub use mosaic_shuffle::{mosaic_shuffle, MosaicShuffleProps};
mod number_flow;
pub use number_flow::{number_flow, NumberFlowProps, NumberFlowNotation, NumberFlowFormat, NumberFlowTrend, format_number_flow};
mod text_morph;
pub use text_morph::{text_morph, TextMorphProps, TextMorphAlign};
mod progress_ring_eta;
pub use progress_ring_eta::{progress_ring_eta, ProgressRingEtaProps, WaitEstimate, ProgressRingStatus, ProgressRingSize};
mod queue_position;
pub use queue_position::{queue_position, QueuePositionProps, QueuePositionStatus, queue_ordinal};
mod stage_label_cycler;
pub use stage_label_cycler::{stage_label_cycler, StageLabelCyclerProps, StageCyclerStatus, StageSteps};
mod long_wait_escalation;
pub use long_wait_escalation::{long_wait_escalation, LongWaitEscalationProps, WaitThresholds, WaitLabels};
mod skeleton_media_set;
pub use skeleton_media_set::{skeleton_media_set, SkeletonMediaSetProps, MediaSkeletonKind};
mod favicon_loader;
pub use favicon_loader::{favicon_loader, FaviconLoaderProps, FaviconStatus, FaviconFrame};
mod batch_progress_grid;
pub use batch_progress_grid::{batch_progress_grid, BatchProgressGridProps, BatchTileStatus, BatchTile, BatchGridLabels};
```

Append to `crates/chatcn/src/gallery/effects/mod.rs` after the B42 slice:

```rust
pub mod dither_reveal;
pub mod error_diffusion_reveal;
pub mod pixelate_reveal;
pub mod interlace_reveal;
pub mod scan_reveal;
pub mod denoise_reveal;
pub mod halftone_reveal;
pub mod ascii_reveal;
pub mod tile_reveal;
pub mod mosaic_shuffle;
pub mod number_flow;
pub mod text_morph;
pub mod progress_ring_eta;
pub mod queue_position;
pub mod stage_label_cycler;
pub mod long_wait_escalation;
pub mod skeleton_media_set;
pub mod favicon_loader;
pub mod batch_progress_grid;

/// Effects 3 pages, in manifest order.
pub const PAGES_3: &[Page] = &[
    Page::new("dither-reveal", dither_reveal::render, dither_reveal::script),
    Page::new("error-diffusion-reveal", error_diffusion_reveal::render, error_diffusion_reveal::script),
    Page::new("pixelate-reveal", pixelate_reveal::render, pixelate_reveal::script),
    Page::new("interlace-reveal", interlace_reveal::render, interlace_reveal::script),
    Page::new("scan-reveal", scan_reveal::render, scan_reveal::script),
    Page::new("denoise-reveal", denoise_reveal::render, denoise_reveal::script),
    Page::new("halftone-reveal", halftone_reveal::render, halftone_reveal::script),
    Page::new("ascii-reveal", ascii_reveal::render, ascii_reveal::script),
    Page::new("tile-reveal", tile_reveal::render, tile_reveal::script),
    Page::new("mosaic-shuffle", mosaic_shuffle::render, mosaic_shuffle::script),
    Page::new("number-flow", number_flow::render, number_flow::script),
    Page::new("text-morph", text_morph::render, text_morph::script),
    Page::new("progress-ring-eta", progress_ring_eta::render, progress_ring_eta::script),
    Page::new("queue-position", queue_position::render, queue_position::script),
    Page::new("stage-label-cycler", stage_label_cycler::render, stage_label_cycler::script),
    Page::new("long-wait-escalation", long_wait_escalation::render, long_wait_escalation::script),
    Page::new("skeleton-media-set", skeleton_media_set::render, skeleton_media_set::script),
    Page::new("favicon-loader", favicon_loader::render, favicon_loader::script),
    Page::new("batch-progress-grid", batch_progress_grid::render, batch_progress_grid::script),
];
```

Append to `PAGES` in `crates/chatcn/src/gallery/mod.rs` after the Effects 2 entry. Reuse the existing declaration `pub mod effects;`.

```rust
Category {
    title: "Effects 3",
    pages: effects::PAGES_3,
},
```

Add `mod effects_3;` to `crates/chatcn/tests/it/main.rs`.

## Coverage

Source and gallery filenames are relative to `crates/chatcn/src/effects/` and `crates/chatcn/src/gallery/effects/` respectively. Scenarios are in `crates/chatcn/tests/it/effects_3.rs`.

| File | Public items | Scenario |
| --- | --- | --- |
| `dither_reveal.rs` | `dither_reveal`, `DitherRevealProps`, `ImageRevealStatus`, `ImageReveal` | `dither_reveal_names_the_stenciled_image` |
| `error_diffusion_reveal.rs` | `error_diffusion_reveal`, `ErrorDiffusionRevealProps`, `DiffusionKernel`, `diffuse_monochrome` | `error_diffusion_reveal_names_the_diffused_image` |
| `pixelate_reveal.rs` | `pixelate_reveal`, `PixelateRevealProps` | `pixelate_reveal_preserves_a_stable_photo_slot` |
| `interlace_reveal.rs` | `interlace_reveal`, `InterlaceRevealProps`, `InterlacePattern`, `interlace_pass` | `interlace_reveal_names_the_partial_image` |
| `scan_reveal.rs` | `scan_reveal`, `ScanRevealProps` | `scan_reveal_keeps_the_full_crop_during_scan` |
| `denoise_reveal.rs` | `denoise_reveal`, `DenoiseRevealProps` | `denoise_reveal_names_the_denoising_print` |
| `halftone_reveal.rs` | `halftone_reveal`, `HalftoneRevealProps` | `halftone_reveal_names_the_halftone_print` |
| `ascii_reveal.rs` | `ascii_reveal`, `AsciiRevealProps`, `AsciiRevealMode` | `ascii_reveal_keeps_glyphs_out_of_the_name` |
| `tile_reveal.rs` | `tile_reveal`, `TileRevealProps` | `tile_reveal_names_the_tiled_image` |
| `mosaic_shuffle.rs` | `mosaic_shuffle`, `MosaicShuffleProps` | `mosaic_shuffle_names_the_visible_mosaic` |
| `number_flow.rs` | `number_flow`, `NumberFlowProps`, `NumberFlowNotation`, `NumberFlowFormat`, `NumberFlowTrend`, `format_number_flow` | `number_flow_retains_the_formatted_currency` |
| `text_morph.rs` | `text_morph`, `TextMorphProps`, `TextMorphAlign` | `text_morph_reserves_the_widest_label` |
| `progress_ring_eta.rs` | `progress_ring_eta`, `ProgressRingEtaProps`, `WaitEstimate`, `ProgressRingStatus`, `ProgressRingSize` | `progress_ring_eta_reports_the_eta_range` |
| `queue_position.rs` | `queue_position`, `QueuePositionProps`, `QueuePositionStatus`, `queue_ordinal` | `queue_position_formats_the_ordinal_and_wait` |
| `stage_label_cycler.rs` | `stage_label_cycler`, `StageLabelCyclerProps`, `StageCyclerStatus`, `StageSteps` | `stage_label_cycler_renders_the_active_stage` |
| `long_wait_escalation.rs` | `long_wait_escalation`, `LongWaitEscalationProps`, `WaitThresholds`, `WaitLabels` | `long_wait_escalation_shows_the_offer_after_the_deadline` |
| `skeleton_media_set.rs` | `skeleton_media_set`, `SkeletonMediaSetProps`, `MediaSkeletonKind` | `skeleton_media_set_reserves_video_geometry` |
| `favicon_loader.rs` | `favicon_loader`, `FaviconLoaderProps`, `FaviconStatus`, `FaviconFrame` | `favicon_loader_names_the_tab_mark` |
| `batch_progress_grid.rs` | `batch_progress_grid`, `BatchProgressGridProps`, `BatchTileStatus`, `BatchTile`, `BatchGridLabels` | `batch_progress_grid_reports_the_running_and_failed_tiles` |

Extra scenarios cover timed completion, host reload, malformed diffusion grids, Adam7 coordinates, numeric formatting, reserved text width, a restarted wait, a bound notification toggle, and the selected retry id. The Number Flow gallery drives a changed value, the Mosaic Shuffle gallery captures a timed pass, and the Stage Label Cycler gallery drives stages from a scripted stream.

## Engine gaps and verification notes

- The reveals take decoded `EffectRaster` data, a decode state, and host reload callbacks. Ordered and diffused mono stages, interlace passes, denoise, and pixelation work from luminance samples. The native image supplies the finished color. Color-preserving intermediate cell sampling, the programmable shader paths, forced colors, increased contrast and exact device-pixel snapping need host or engine integration.
- Scan, Tile and Mosaic crop the decoded native image through retained boxes. Tile identity stays tied to its source coordinate. Mosaic uses seeded coordinate ordering for the initial permutation. No effect reads a framebuffer snapshot.
- Viewport suspension uses the host's `offscreen` flag and gui window visibility. Timers and pending deadlines are owned by the mounted scope. Reduced motion holds the intermediate picture and uses the final fade.
- Number Flow has typed decimal, compact, percent and currency formatting with locale separator selection. Full locale-specific number formats and selectable digit paint need further integration. Text Morph moves matched ASCII letters in a reserved slot and keeps other scripts intact as whole labels. Shaped cluster metrics are needed for grapheme-level morphs beyond that slot model.
- Favicon Loader publishes an optional host frame and title prefix. A native host must install those values and restore its own icon and title when it gets `None`. The preview operates without changing host state.
- First compilation, normal and cold scenarios, and gallery frame parity remain with the verifier. Check the callback lifecycle and host bindings when wiring the batch.

## Self-check

- Corrected `Color` interpolation in the image and skeleton painters. Favicon Loader holds a fixed frame under reduced motion, and the ETA sampler suspends while the window is hidden.
- Checked the ownership of timer callbacks and the reveal, paint, gallery and scenario signatures against the shared helpers and local API definitions.
- Scoped rustfmt and the export and scenario name checks passed. No Cargo command or scenario was run. Compile, runtime and frame verification remain with the verifier.
