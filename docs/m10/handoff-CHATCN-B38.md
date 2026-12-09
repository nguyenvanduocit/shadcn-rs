Status: CODED

# CHATCN-B38 Image Studio 2

All 18 ledger elements have new source modules, gallery pages, and scenario source. Rustfmt and the inventory check passed. The shared modules are unwired. Cargo, tests, and visual verdicts were skipped. The behavior and preview checks still needed are listed below.

## Wiring

Append to `crates/chatcn/src/image_studio/mod.rs` after B37's entries.

```rust
mod generation_parts;
pub use generation_parts::{StudioAnswer, StudioImage};
mod text_in_image_edit;
pub use text_in_image_edit::{TextInImageEditProps, ImageTextBounds, ImageTextRegion, ImageTextRequest, ImageTextChange, text_in_image_edit};
mod generation_feed;
pub use generation_feed::{GenerationFeedProps, GenerationGroup, GenerationOpen, generation_feed};
mod generation_lightbox;
pub use generation_lightbox::{GenerationLightboxProps, generation_lightbox};
mod variation_actions;
pub use variation_actions::{VariationActionsProps, ActionShortcut, ActionStatus, VariationAction, VariationRequest, VariationVariant, variation_actions};
mod quad_grid_select;
pub use quad_grid_select::{QuadGridSelectProps, QuadAction, QuadRequest, quad_grid_select};
mod edit_history_strip;
pub use edit_history_strip::{EditHistoryStripProps, EditHistoryStep, edit_history_strip};
mod upscale_compare;
pub use upscale_compare::{UpscaleCompareProps, UpscaleStatus, upscale_compare};
mod inpaint_brush;
pub use inpaint_brush::{InpaintBrushProps, InpaintTool, InpaintMask, inpaint_brush};
mod imagine_bar;
pub use imagine_bar::{ImagineBarProps, ImagineParams, ImagineStyle, ImagineStatus, ImagineVariant, ImagineRequest, ImagineEnhance, parse_flags, imagine_bar};
mod prompt_builder;
pub use prompt_builder::{PromptBuilderProps, PromptBuilderRow, PromptTerms, TermWeight, WeightedTerm, WeightRange, compile_prompt, prompt_builder};
mod image_model_picker;
pub use image_model_picker::{ImageModelPickerProps, StudioImageModel, ImageModelLayout, image_model_picker};
mod resolution_picker;
pub use resolution_picker::{ResolutionPickerProps, ResolutionSize, ResolutionValue, ResolutionChoice, resolution_choice, resolution_picker};
mod batch_stepper;
pub use batch_stepper::{BatchStepperProps, BatchStepperVariant, BatchAspect, BatchFrame, batch_stepper};
mod reference_tray;
pub use reference_tray::{ReferenceTrayProps, ReferenceKind, StudioReference, ReferenceInput, ReferenceBatch, ReferenceRejection, reference_tray};
mod moodboard;
pub use moodboard::{MoodboardProps, MoodboardItem, MoodboardImport, moodboard_code, moodboard};
mod generation_metadata;
pub use generation_metadata::{GenerationMetadataProps, ImageParameters, MetadataField, MetadataVariant, generation_metadata};
mod moderation_blur_gate;
pub use moderation_blur_gate::{ModerationBlurGateProps, ModerationPolicy, moderation_blur_gate};
mod provenance_badge;
pub use provenance_badge::{ProvenanceBadgeProps, ProvenanceStatus, ProvenanceVariant, ProvenanceEntry, provenance_badge};
```

Append these declarations to `crates/chatcn/src/gallery/image_studio/mod.rs`.

```rust
mod b38_samples;
pub mod text_in_image_edit;
pub mod generation_feed;
pub mod generation_lightbox;
pub mod variation_actions;
pub mod quad_grid_select;
pub mod edit_history_strip;
pub mod upscale_compare;
pub mod inpaint_brush;
pub mod imagine_bar;
pub mod prompt_builder;
pub mod image_model_picker;
pub mod resolution_picker;
pub mod batch_stepper;
pub mod reference_tray;
pub mod moodboard;
pub mod generation_metadata;
pub mod moderation_blur_gate;
pub mod provenance_badge;
```

Append these entries to the category's existing `PAGES` array. The top-level gallery registration is in the B37 handoff.

```rust
    Page::new("text-in-image-edit", text_in_image_edit::render, text_in_image_edit::script),
    Page::new("generation-feed", generation_feed::render, generation_feed::script),
    Page::new("generation-lightbox", generation_lightbox::render, generation_lightbox::script),
    Page::new("variation-actions", variation_actions::render, variation_actions::script),
    Page::new("quad-grid-select", quad_grid_select::render, quad_grid_select::script),
    Page::new("edit-history-strip", edit_history_strip::render, edit_history_strip::script),
    Page::new("upscale-compare", upscale_compare::render, upscale_compare::script),
    Page::new("inpaint-brush", inpaint_brush::render, inpaint_brush::script),
    Page::new("imagine-bar", imagine_bar::render, imagine_bar::script),
    Page::new("prompt-builder", prompt_builder::render, prompt_builder::script),
    Page::new("image-model-picker", image_model_picker::render, image_model_picker::script),
    Page::new("resolution-picker", resolution_picker::render, resolution_picker::script),
    Page::new("batch-stepper", batch_stepper::render, batch_stepper::script),
    Page::new("reference-tray", reference_tray::render, reference_tray::script),
    Page::new("moodboard", moodboard::render, moodboard::script),
    Page::new("generation-metadata", generation_metadata::render, generation_metadata::script),
    Page::new("moderation-blur-gate", moderation_blur_gate::render, moderation_blur_gate::script),
    Page::new("provenance-badge", provenance_badge::render, provenance_badge::script),
```

Add to `crates/chatcn/tests/it/main.rs` after the B37 module.

```rust
mod image_studio_more;
```

## Element checks

The source and gallery pages share the filenames below. Scenarios are in `crates/chatcn/tests/it/image_studio_more.rs`. Public items appear in the wiring above.

- `text_in_image_edit.rs` and `text_in_image_edit_scenario`. Verify keyboard focus during editing, Enter and IME handling, stale line replies and reverting. Region drawing uses normalized axis-aligned rectangles. Text rotation and writing direction still need native parity.
- `generation_feed.rs` and `generation_feed_scenario`. Verify scrolling to an externally selected id, prefetch cancellation, keyboard focus across window boundaries and retry guards. The adaptive window uses rows of tiles. Masonry lane packing and sticky group headers remain follow-up work.
- `generation_lightbox.rs` and `generation_lightbox_scenario`. Verify modal focus return, wrapped navigation, zoom and panning. The comparison strip uses keyed siblings. A windowed sibling strip and synchronized comparison pan remain follow-up work.
- `variation_actions.rs` and `variation_actions_scenario`. Verify the in-flight guard, rejected actions, owned completion timer, and focus transitions. Icon mode supplies accessible names. Grouped action menus and shortcut tooltips need preview comparison.
- `quad_grid_select.rs` and `quad_grid_select_scenario`. Verify positional navigation, open on double press and per-image action guards. The grid handles four ready or pending results. Reroll loading and visual state details still need verification.
- `edit_history_strip.rs` and `edit_history_strip_scenario`. Verify branch navigation, restore suppression and current-version semantics. Creation times are stored for host formatting.
- `upscale_compare.rs` and `upscale_compare_scenario`. Verify the measured split width, full endpoint views, lens controls, RTL and loading state. Pinch and matching magnification of both halves inside the lens remain follow-up work.
- `inpaint_brush.rs` and `inpaint_brush_scenario`. Verify drag, feathering, clear, undo, redraw during paint and inverse export. The raster budget is 16,777,216 pixels. Pointer-heavy work at that size needs measurement.
- `imagine_bar.rs` and `imagine_bar_scenario`. Verify terminal flags, the exact custom credit quote, IME submit and stale enhancement answers. Parameter chips cycle or use the model picker. Translating a typed flag into an editable chip before submission remains follow-up work.
- `prompt_builder.rs` and `prompt_builder_scenario`. Verify category order, toggles, custom terms, weight changes and raw-edit conflict handling. Raw paste applies terms to the first declared category.
- `image_model_picker.rs` and `image_model_picker_scenario`. Verify roving selection, disabled models, model sample rendering and the two-item limit. The popover variant expands under its trigger and needs native overlay parity.
- `resolution_picker.rs` and `resolution_picker_scenario`. Verify snapped dimensions, integer multiply limits and keyboard selection. The current upgrade action is attached to a held over-limit selection.
- `batch_stepper.rs` and `batch_stepper_scenario`. Verify count bounds, budget announcements and contact-sheet activation. The contact sheet is capped at 128 displayed slots. Planned slot and focus geometry need preview verification.
- `reference_tray.rs` and `reference_tray_scenario`. Verify host file validation, capacity, drag reorder, weight and keyboard movement. The host sends a unique acquisition batch id through the bound incoming value.
- `moodboard.rs` and `moodboard_scenario`. Verify stable share code, asynchronous import, renaming and reordering. The board uses a scrolling strip of keyed images. Masonry and focus handoff after deletion remain follow-up work.
- `generation_metadata.rs` and `generation_metadata_scenario`. Verify row copy, disclosure, compact mode and optional fields. Creation time is currently displayed as a Unix timestamp.
- `moderation_blur_gate.rs` and `moderation_blur_gate_scenario`. Verify blocked policies with a held reveal value, age confirmation, focus return and review acknowledgement. Hidden media is unmounted. An obscured preview thumbnail requires a separate host-provided preview.
- `provenance_badge.rs` and `provenance_badge_scenario`. Verify credential states, history order and inspector callbacks. Cryptographic verification and external inspector navigation are supplied by the application.

Additional scenarios cover moderation concealment under controlled props, megapixel limits after upscale, terminal flag parsing, credit eligibility, inverted alpha, variation request suppression and retry, reference controls, and deterministic weighted prompt assembly.

## Engine gaps

- File, URL, and clipboard acquisitions enter through typed host results. The new controls consume decoded pixels and never fetch a remote media URL on their own.
- Credential verification, inference, age policy enforcement outside the local viewer, signed history collection and navigation are host services. Completion handles reject superseded requests where the visible operation has changed.
- Native comparison pinch and target-aligned lens clipping require further interaction and paint work. The divider follows the measured native frame.


## Self-check

Reviewed the 18 B38 component and gallery pairs, shared generation types, and scenarios against the local API declarations. Checked the dialog, popover, and accessibility signatures, the retained closure captures and key types, and the shared test helpers.

- Generation feed now derives next-page eligibility from the existing loading computed. Inpaint brush shares its submission computed between the lock and status. Both changes remove duplicate moves of reactive props.
- Removed the unused resolution picker prelude import and documented the scenario fixture assertions with the workspace's targeted Clippy expectation.

Rustfmt passed. No Cargo, compiler, or scenario run was performed. B38 remains unwired.
