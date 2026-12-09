Status: CODED

## Wiring

Add the following to `crates/chatcn/src/media/mod.rs`.

```rust
mod image_generation;
pub use image_generation::{GenerationStatus, ImageGenerationAction, GeneratedImage, ImageGenerationProps, image_generation};
mod image_edit_region;
pub use image_edit_region::{ImageEditMode, MaskPoint, MaskRect, MaskStroke, ChatcnMaskSelection, ImageRegionEdit, ImageEditRegionProps, image_edit_region};
mod video_generation;
pub use video_generation::{VideoResolution, VideoPlayerProps, VideoGenerationProps, video_player, video_generation};
mod media_gallery;
pub use media_gallery::{MediaKind, MediaFilter, MediaItem, MediaVideoView, MediaGalleryProps, media_gallery};
mod tool_image_gen;
pub use tool_image_gen::{ToolImageGenProps, tool_image_gen, tool_image_gen_renderers};
mod image_loader;
pub use image_loader::{MediaRatio, ImageLoaderStatus, ImageLoaderVariant, ImageLoaderProps, image_loader};
mod image_compare;
pub use image_compare::{CompareImage, ImageCompareOrientation, ImageCompareProps, image_compare};
mod aspect_ratio_picker;
pub use aspect_ratio_picker::{AspectRatioOption, AspectRatioLayout, AspectRatioPickerProps, aspect_ratio_picker};
mod style_picker;
pub use style_picker::{StylePreview, StylePreset, StylePickerProps, style_picker};
mod generation_settings;
pub use generation_settings::{GenerationModel, GenerationRange, GenerationSettingsValue, GenerationSettingsVariant, GenerationSettingsProps, generation_settings};
```

The new [gallery media module](../../crates/chatcn/src/gallery/media/mod.rs) already contains the page declarations and `PAGES`. Add `pub mod media;` to `crates/chatcn/src/gallery/mod.rs` and add this entry to its category slice.

```rust
Category {
    title: "Media",
    pages: media::PAGES,
},
```

Add `mod media;` to `crates/chatcn/tests/it/main.rs`. The crate already declares the media category in `lib.rs`. Apps can opt into `tool_image_gen_renderers()` with `ToolRenderers::extend`. Register that extension in `ToolRenderers::all()` if the verifier is also wiring the standard renderer set.

## Elements

- [image_generation.rs](../../crates/chatcn/src/media/image_generation.rs) exports `GenerationStatus, ImageGenerationAction, GeneratedImage, ImageGenerationProps, image_generation`. Scenario `image_generation_announces_state_and_preserves_provider_frame`. Progress, per-image frames, provider and inferred ETA, variation focus, viewer, and guarded actions.
- [image_edit_region.rs](../../crates/chatcn/src/media/image_edit_region.rs) exports `ImageEditMode, MaskPoint, MaskRect, MaskStroke, ChatcnMaskSelection, ImageRegionEdit, ImageEditRegionProps, image_edit_region`. Scenario `image_edit_region_keyboard_marks_submit_and_undo_keep_the_prompt`. Normalized rectangle and brush coordinates, pointer editing, independent tool marks, gesture undo, and composition-aware submission.
- [video_generation.rs](../../crates/chatcn/src/media/video_generation.rs) exports `VideoResolution, VideoPlayerProps, VideoGenerationProps, video_player, video_generation`. Scenario `video_player_clamps_seek_again_when_duration_shrinks`. Poster rendering, host playback state, media shortcuts, seek bounds, mute and full-screen dialog.
- [media_gallery.rs](../../crates/chatcn/src/media/media_gallery.rs) exports `MediaKind, MediaFilter, MediaItem, MediaVideoView, MediaGalleryProps, media_gallery`. Scenario `media_gallery_windows_thumbnails_and_space_selects_the_focused_item`. Date grouping, virtual rows, keyed tiles, range and filter selection, focus across rows, and image/video viewer.
- [tool_image_gen.rs](../../crates/chatcn/src/media/tool_image_gen.rs) exports `ToolImageGenProps, tool_image_gen, tool_image_gen_renderers`. Scenario `tool_image_gen_policy_failure_uses_refusal_copy`. ToolCall disclosure, lifecycle and refusal mapping, JSON shapes, bounded PNG decode, and revised prompt.
- [image_loader.rs](../../crates/chatcn/src/media/image_loader.rs) exports `MediaRatio, ImageLoaderStatus, ImageLoaderVariant, ImageLoaderProps, image_loader`. Scenario `image_loader_completion_keeps_geometry_and_removes_progress`. Distinct bounded patterns, scan reveal, stable dimensions, accessible progress and terminal announcements.
- [image_compare.rs](../../crates/chatcn/src/media/image_compare.rs) exports `CompareImage, ImageCompareOrientation, ImageCompareProps, image_compare`. Scenario `image_compare_keyboard_changes_position_and_reports_the_settled_value`. Shared geometry for both images, tap animation, drag threshold, axis and key handling, and one settled commit.
- [aspect_ratio_picker.rs](../../crates/chatcn/src/media/aspect_ratio_picker.rs) exports `AspectRatioOption, AspectRatioLayout, AspectRatioPickerProps, aspect_ratio_picker`. Scenario `aspect_ratio_custom_step_snaps_and_preserves_locked_shape`. Presets, roving focus, anchored popover, editable custom dimensions, snapping, invalid input and ratio lock.
- [style_picker.rs](../../crates/chatcn/src/media/style_picker.rs) exports `StylePreview, StylePreset, StylePickerProps, style_picker`. Scenario `style_picker_keyboard_keeps_unselected_tiles_unavailable_at_cap`. Responsive windowed rows, keyed tiles, custom previews, capped multiselect and keyboard navigation.
- [generation_settings.rs](../../crates/chatcn/src/media/generation_settings.rs) exports `GenerationModel, GenerationRange, GenerationSettingsValue, GenerationSettingsVariant, GenerationSettingsProps, generation_settings`. Scenario `generation_settings_lock_follows_mounted_provider_state`. Reactive model options and provider lock, normalized editable settings, reset, Advanced, seed and prompt limits.

## Engine gaps

- URL fetch, non-PNG remote decoding, video decode, and native file save are host capabilities. Image components accept decoded `ImageSource` values. The image tool decodes bounded inline PNG and preserves remote URLs. Video accepts a host playback binding, clock position, decoded frame and seek callback. The gallery accepts a host video viewer. Image generation exposes download callbacks and can copy an original URL when given one.
- Native absolute clipping supplies the progressive reveal and comparison wipe. Viewport-aware animated grain, adaptive blur, and a compositor-only moving image clip need verification and further engine work. The current pattern is a bounded theme-bound drawing with no timer running for off-screen placeholders.
- Full screen is an application-level dialog. UTC day boundaries are used for gallery grouping.
- Windowed keyboard navigation depends on the measured viewport, scroller positioning, and focus registration after layout. Verify cross-row Home and End and pointer/keyboard viewer focus return after wiring.
- The gallery uses original decoded raster fixtures and scripted tool states. It has no remote image or video assets.

## Verification

The ten element modules, ten gallery pages and ten focused scenario functions are present and unwired. Rustfmt was used on the new Rust files. Compilation, plain and cold scenarios, and visual comparison remain for the verifier. No Cargo, tests, score, or verdict was run.

## Self-check

- Image and video generation now pass reactive poster, ratio, queue and playback values through the receiving component's getter or props fields. The image prompt visibility and text have separate captures.
- The ratio input's invalid border and ARIA binding, and generation settings' reset visibility and handler, each retain their own captures. The media and style picker scenarios explicitly collect typed vectors. Optional gallery strings and accessibility labels use concrete inputs at generic setters.
- Checked the local declarations, enum cases, gallery script APIs and scenario helpers. The files remain unwired and compilation and scenarios remain for the verifier.
