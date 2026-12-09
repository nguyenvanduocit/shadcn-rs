Status: CODED

# CHATCN-B37 Image Studio 1

All 19 batch rows have source modules, gallery pages and scenario source. This is a code-only checkpoint. Cargo, tests and visual verdicts were skipped. The implementation details still to verify or complete are listed below.

## Wiring

Add these lines to `crates/chatcn/src/image_studio/mod.rs`.

```rust
mod studio_parts;
pub use studio_parts::{StudioRaster, StudioStatus};
mod palette_extract;
pub use palette_extract::{PaletteExtractProps, PaletteSwatch, PaletteShift, PaletteStatus, PaletteRequest, extract_palette, palette_extract};
mod character_sheet;
pub use character_sheet::{CharacterSheetProps, CharacterView, CharacterGuides, character_sheet};
mod layer_stack;
pub use layer_stack::{LayerStackProps, StudioLayer, layer_stack};
mod remix_lineage;
pub use remix_lineage::{RemixLineageProps, LineageOrientation, LineageNode, remix_lineage};
mod describe_image;
pub use describe_image::{DescribeImageProps, DescribeImageSource, DescribeImageRequest, DescribeImageStatus, describe_image};
mod preference_pair;
pub use preference_pair::{PreferencePairProps, PreferenceImage, PreferencePairItem, PreferenceChoice, PreferenceHotkeys, preference_pair};
mod collection_board;
pub use collection_board::{CollectionBoardProps, CollectionImage, CollectionBoard, CollectionFolder, collection_board};
mod prompt_history;
pub use prompt_history::{PromptHistoryProps, PromptHistoryEntry, prompt_history};
mod node_canvas;
pub use node_canvas::{NodeCanvasProps, CanvasPortId, CanvasPort, CanvasNode, CanvasEdge, CanvasViewport, CanvasWireColor, NodeCanvasApi, NodeRenderContext, node_canvas};
mod node_card_set;
pub use node_card_set::{MEDIA_NODE_SPECS, MediaNodeSpec, NodeCardProps, NodePaletteProps, node_card, node_palette};
mod image_export_dialog;
pub use image_export_dialog::{ImageExportDialogProps, ExportFormat, ExportScale, ExportSettings, ExportStatus, ExportRequest, image_export_dialog};
mod mask_overlay;
pub use mask_overlay::{MaskOverlayProps, MaskSource, MaskMode, MaskMarch, mask_overlay};
mod click_segment;
pub use click_segment::{ClickSegmentProps, SegmentMode, SegmentPoint, SegmentResult, SegmentRequest, click_segment};
mod background_remover;
pub use background_remover::{BackgroundRemoverProps, CutoutTool, MaskStroke, CutoutBackground, CutoutExport, cutout, background_remover};
mod outpaint_canvas;
pub use outpaint_canvas::{OutpaintCanvasProps, OutpaintFrame, OutpaintAspect, outpaint_canvas};
mod relight_sphere;
pub use relight_sphere::{RelightSphereProps, RelightValue, RelightPreviewProps, relight_preview, relight_sphere};
mod camera_angle_gizmo;
pub use camera_angle_gizmo::{CameraAngleGizmoProps, CameraDistance, CameraAngle, camera_angle_gizmo};
mod sketch_pad;
pub use sketch_pad::{SketchPadProps, SketchTool, SketchColor, SketchItem, SketchSnapshot, sketch_pad};
mod realtime_canvas;
pub use realtime_canvas::{RealtimeCanvasProps, RealtimeStatus, RealtimeFrame, RealtimeOutput, realtime_canvas};
```

The new `crates/chatcn/src/gallery/image_studio/mod.rs` already lists the B37 pages and `PAGES`. B38 can append its own pages when wired. Add to `crates/chatcn/src/gallery/mod.rs`.

```rust
pub mod image_studio;
```

Add to the gallery registry.

```rust
    Category {
        title: "Image Studio",
        pages: image_studio::PAGES,
    },
```

Add to `crates/chatcn/tests/it/main.rs`.

```rust
mod image_studio;
```

## Per-element checks

The component and gallery each use the filename below. The scenarios live in `crates/chatcn/tests/it/image_studio.rs`, with exported types and functions listed above.

- `palette_extract.rs`, `palette_extract_scenario`. Check clipboard confirmation, locked swatches and supplied palettes. Extraction uses deterministic sorted five-bit buckets.
- `character_sheet.rs`, `character_sheet_scenario`. Check running and failed tiles, the reference limit and guide placement. Views use a windowed column.
- `layer_stack.rs`, `layer_stack_scenario`. Check retained keyboard focus after reorder and drag from the grip. A drag currently moves one adjacent layer.
- `remix_lineage.rs`, `remix_lineage_scenario`. Check folds and directional navigation. Verify breadcrumb navigation. Richer author/time details and the horizontal branch drawing need further work.
- `describe_image.rs`, `describe_image_scenario`. The host supplies pick and paste images. Check stale answers and IME composition. Candidate slots are keyed by candidate position.
- `preference_pair.rs`, `preference_pair_scenario`. Check end-of-session loading, invalid images, undo, and global dispatch in an app with editable fields.
- `collection_board.rs`, `collection_board_scenario`. Check deferred delete, board rename and keyboard range selection. The board add action is available from a button; drag-to-board and tile-grid geometry need verification or implementation.
- `prompt_history.rs`, `prompt_history_scenario`. Check IME reuse, keyboard scrolling and empty state. Verify double-click reuse. Date grouping and rich query marks need further work.
- `node_canvas.rs`, `node_canvas_scenario`. Check typed connections, displacement, keyboard removal and viewport transforms. Custom renderer, viewport and palette-drop adapters need integration verification. Port drag and a graphical minimap remain follow-up work.
- `node_card_set.rs`, `node_card_set_scenario`. Check all stock card controls and JSON update payloads. Model-list selection, source picking/drops and actual output saving need host integration.
- `image_export_dialog.rs`, `image_export_dialog_scenario`. Check held settings, max edge and progress transitions. Encoder work is host-owned. Estimate display, quality keyboard behavior and stop/retry visibility still need comparison with the spec.
- `mask_overlay.rs`, `mask_overlay_scenario`. Check masks against straight alpha and reduced motion. Raster masks are supported; vector sources need rasterization. Verify the owned contour tick stops under reduced motion and after the visibility deadline.
- `click_segment.rs`, `click_segment_scenario`. Check undo/redo, keyboard crosshair and stale results. Hover-clear and display-switch controls need attention.
- `background_remover.rs`, `background_remover_scenario`. Check matte alpha, original peek, and brush cancellation. Edits apply on stroke commit, and native PNG encoding is left to the host.
- `outpaint_canvas.rs`, `outpaint_canvas_scenario`. Check edge bounds and aspect locking. Pan, symmetric resize, center handles and rendering-progress interpolation need follow-up.
- `relight_sphere.rs`, `relight_sphere_scenario`. Check drag commits and all range bounds. The preview is an approximate tint and the sphere uses a positioned light marker.
- `camera_angle_gizmo.rs`, `camera_angle_gizmo_scenario`. Check distance shortcuts and drag cancellation. The native surface uses a projected marker and a decoded source tile for its drawing.
- `sketch_pad.rs`, `sketch_pad_scenario`. Check brush, shapes, eraser and export. Shape modifier tracking and allocation/performance on long drawings need further work.
- `realtime_canvas.rs`, `realtime_canvas_scenario`. Check pause, throttle and late replies with the deterministic clock. Transport and output persistence remain host-owned.

Additional checks are `palette_extract_ignores_transparent_pixels`, `background_remover_keeps_untouched_rgb` and `sketch_snapshot_eraser_reveals_the_paper`. The suite also covers stale description replies, pin limits, preference undo, partial mask alpha, and rejection of oversized exports.

## Engine gaps

- The source and mask contracts accept decoded pixels. Browser canvas, bitmap, vector mask import and ASYNC file/clipboard adapters require equivalents at the host boundary. The describe-image picker and paste gesture request input from the host.
- Instant raster operations consume straight-alpha `StudioRaster` pixels. File encoding, ZIP packaging and content credentials belong to a host encoder. No codec dependency was added.
- GUI drag events do not expose continuously updated modifiers. Centered or aspect-locked pointers need modifier state from the keyboard or an engine event extension.
- Live generation, segmentation, cutout, and relighting inference remain application callbacks. Segmentation and description replies are version checked. Real-time replies carry frame IDs.


## Self-check

Reviewed the 19 B37 component modules, shared studio parts, gallery pages, and scenarios against the local GUI, primitives, shadcn, and chatcn sources. Checked the binding and callback signatures, retained closure captures, keyed row bounds, enum variants, and scenario helper signatures.

- Realtime canvas now imports `Computed` and reads its live-state computed through `get_untracked`. The output alternative is “Finished image”.
- Character sheet consistency and image export failures now share computed values across the disclosure predicate and body, avoiding a second move of each reactive prop.
- Removed an unused camera gallery import and documented the scenario fixture assertions with the workspace's targeted Clippy expectation.

Rustfmt passed. No Cargo, compiler, or scenario run was performed. B37 remains unwired.
