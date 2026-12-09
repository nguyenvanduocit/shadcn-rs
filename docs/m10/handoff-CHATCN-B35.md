Status: CODED

Batch B35 contains all 22 Video entries, a gallery script per entry, and 28 scenario and invariant tests. The files are unwired. No Cargo, tests, scoreboard, or verdict ran. The handoff lists remaining differences and host requirements.

## Wiring

Add to `crates/chatcn/src/video/mod.rs`.

```rust
mod parts;
pub use parts::{ClipSource, VideoFrame, VideoMarker, VideoPoint, VideoSpan};

mod timecode;
pub use timecode::{timecode, TimecodeProps, FrameRate, TimecodeVariant, TimecodeSize, to_timecode, from_timecode, seconds_to_frame, frame_to_seconds};
mod loop_card;
pub use loop_card::{loop_card, LoopCardProps, LoopCardMode, LoopCardStatus};
mod audio_lanes;
pub use audio_lanes::{audio_lanes, AudioLanesProps, AudioLaneKind, AudioLaneClip, AudioLane};
mod caption_editor;
pub use caption_editor::{caption_editor, CaptionEditorProps, CaptionCue, trim_caption_cue};
mod reference_elements;
pub use reference_elements::{reference_elements, ReferenceElementsProps, ReferenceKind, ReferenceStatus, ReferenceElement};
mod lipsync_panel;
pub use lipsync_panel::{lipsync_panel, LipsyncPanelProps, LipsyncStatus, LipsyncFit, LipsyncView, LipsyncFace, LipsyncVoice, LipsyncIssue, LipsyncResult};
mod video_player_pro;
pub use video_player_pro::{video_player_pro, VideoPlayerProProps, VideoPlayerStatus, VideoPlayerLabels, clip_view, player_controls};
mod frame_scrubber;
pub use frame_scrubber::{frame_scrubber, FrameScrubberProps, ScrubberVariant, ScrubberStatus, VideoTimeFormat};
mod clip_timeline;
pub use clip_timeline::{clip_timeline, ClipTimelineProps, TimelineTrackKind, TimelineTrack, TimelineClip, ClipTimelineLabels};
mod render_filmstrip;
pub use render_filmstrip::{render_filmstrip, RenderFilmstripProps, FilmstripFrameStatus, FilmstripStatus, FilmstripLayout, FilmstripFrame};
mod video_compare;
pub use video_compare::{video_compare, VideoCompareProps, VideoCompareLayout, CompareTakeStatus, CompareVariant, VideoCompareLabels};
mod shot_storyboard;
pub use shot_storyboard::{shot_storyboard, ShotStoryboardProps, StoryboardStatus, StoryboardShot, ShotStoryboardLabels};
mod shot_sequencer;
pub use shot_sequencer::{shot_sequencer, ShotSequencerProps, SequenceTransition, SequenceExportStatus, SequenceShot, ShotSequencerLabels, SequenceExport, sequence_duration};
mod asset_viewer_3d;
pub use asset_viewer_3d::{asset_viewer_3d, AssetViewer3dProps, AssetViewerStatus, AssetShading, AssetMatcap, AssetMesh, AssetExport, AssetViewerLabels, parse_obj, lathe_mesh};
mod video_prompt_bar;
pub use video_prompt_bar::{video_prompt_bar, VideoPromptBarProps, VideoPromptVariant, VideoPromptStatus, VideoFrameSlot, VideoPromptParams, VideoGenerationRequest};
mod keyframe_strip;
pub use keyframe_strip::{keyframe_strip, KeyframeStripProps, Keyframe, KeyframeKind, KeyframeStatus, KeyframeStripLabels};
mod camera_motion_picker;
pub use camera_motion_picker::{camera_motion_picker, CameraMotionPickerProps, CameraMoveId, CameraDirection, CameraMove, CameraMoveInfo, describe_camera_moves};
mod motion_brush;
pub use motion_brush::{motion_brush, MotionBrushProps, MotionDab, MotionRegion, MotionBrushLabels, rasterize_regions};
mod motion_path;
pub use motion_path::{motion_path, MotionPathProps, MotionPathPoint, MotionPathLabels, EasingCurve, sample_path, cubic_bezier};
mod duration_picker;
pub use duration_picker::{duration_picker, DurationPickerProps, VideoModelLimits, duration_timeline};
mod extend_clip;
pub use extend_clip::{extend_clip, ExtendClipProps, ExtendClipStatus, ExtendClipRequest};
mod generation_queue;
pub use generation_queue::{generation_queue, GenerationQueueProps, QueueJobStatus, QueueJob, GenerationQueueLabels};
```

The new `crates/chatcn/src/gallery/video/mod.rs` declares the page modules and `PAGES`. Add `pub mod video;` to `crates/chatcn/src/gallery/mod.rs` and add this entry to that file's `PAGES`.

```rust
Category {
    title: "Video",
    pages: video::PAGES,
},
```

Add `mod video;` to `crates/chatcn/tests/it/main.rs`. The library already declares `pub mod video;`.

## Elements

Source is under `crates/chatcn/src/video/`. The public items are listed in the wiring above. Each entry has a same-named gallery file under `crates/chatcn/src/gallery/video/`. All tests are in `crates/chatcn/tests/it/video.rs`.

- `timecode.rs` adds `timecode_shows_drop_frame_after_the_minute_boundary`. Check the scripted path and its cold replay once wired.
- `loop_card.rs` adds `loop_card_shows_render_progress`. Raw file decoding is host-owned. Inject a ClipSource to enable playback.
- `audio_lanes.rs` adds `audio_lanes_labels_lanes_silenced_by_solo`. The lanes edit a mix description. Actual audio mixing stays in the host.
- `caption_editor.rs` adds `caption_editor_flags_fast_cues`. Check the scripted path and its cold replay once wired.
- `reference_elements.rs` adds `reference_elements_enforces_the_shot_selection_budget`. Check the scripted path and its cold replay once wired.
- `lipsync_panel.rs` adds `lipsync_panel_marks_low_confidence`. The host produces and aligns decoded takes. The panel draws the host's waveform and confidence samples.
- `video_player_pro.rs` adds `video_player_pro_cycles_the_time_readout`. Playback takes decoded frames from the host. Fullscreen and mute are host requests. The controls are built into the player.
- `frame_scrubber.rs` adds `frame_scrubber_seeks_to_the_last_frame_with_end`. Check the scripted path and its cold replay once wired.
- `clip_timeline.rs` adds `clip_timeline_moves_a_clip_by_keyboard`. Vertical lane moves are keyboard-driven. Horizontal drag and trim are applied on release and need pointer calibration for narrow clips.
- `render_filmstrip.rs` adds `render_filmstrip_counts_ready_frames`. Grid rows window their images. Row layout currently stacks a single frame per row rather than scrolling horizontally, and the reveal is a fade.
- `video_compare.rs` adds `video_compare_picks_a_take`. Check the scripted path and its cold replay once wired.
- `shot_storyboard.rs` adds `shot_storyboard_adds_a_stable_shot`. Check the scripted path and its cold replay once wired.
- `shot_sequencer.rs` adds `shot_sequencer_subtracts_the_transition_overlap`. Encoding and file output are supplied by the host. Preview uses buffered frames and two-layer dissolves.
- `asset_viewer_3d.rs` adds `asset_viewer_3d_cycles_to_wireframe`. This viewer projects the mesh into retained vector paths. File loading, video encoding, and large-mesh GPU depth rendering are host capabilities.
- `video_prompt_bar.rs` adds `video_prompt_bar_reports_insufficient_credits_on_enter`. Start/end image picking is host-owned. A spoken cost name is provided; the detailed cost tooltip remains.
- `keyframe_strip.rs` adds `keyframe_strip_inserts_between_endpoints`. The host handles file picking and image decoding. Native drag-over, format rejection feedback and drop delivery need the file ingress boundary.
- `camera_motion_picker.rs` adds `camera_motion_picker_describes_selected_strength`. The animated tile uses a compact vector indicator. Distinct illustrated camera scenes remain.
- `motion_brush.rs` adds `motion_brush_paints_by_keyboard`. Check the scripted path and its cold replay once wired.
- `motion_path.rs` adds `motion_path_adds_an_ordered_point`. Check the scripted path and its cold replay once wired.
- `duration_picker.rs` adds `duration_picker_reports_the_credit_shortfall`. Check the scripted path and its cold replay once wired.
- `extend_clip.rs` adds `extend_clip_reports_the_extension_progress`. Check the scripted path and its cold replay once wired.
- `generation_queue.rs` adds `generation_queue_counts_credits_for_rendering_jobs`. Pointer reorder uses drag distance relative to the grabbed row. Cross-row auto-scroll and FLIP motion need verification.

The additional tests cover SMPTE skipped labels at drop-frame boundaries, caption trim constraints, cubic timing overshoot, relative OBJ faces, a duration change while the frame scrubber is mounted, and live queue callbacks with a one-decision guard.

## Engine gaps

- Video draws host-decoded `ClipSource` frames. The player has no decoder, audio output or native fullscreen surface. The app handles file opening, playback audio, mute, fullscreen and encoding requests. Audio lanes and lip sync hold typed mix and sync data.
- Start and end frame slots require a host image picker. A native drop boundary needs to deliver file metadata before drop to enable early format rejection.
- Frame paint uses a retained drawing with the current decoded image, avoiding a remount when a frame changes. Verify retained frame cost. The 3D stage projects host mesh data to vector paths with painter ordering. Large or intersecting geometry needs a depth pipeline.
- Interactive and visual runs remain with the verifier. This pass checked the batch inventory, public signatures against local code, and Rust formatting. Gallery PNG comparisons and motion parity remain unverified.

## Self-check

- Reviewed all 22 component files, the shared video helpers, the gallery pages, and the scenario file. Checked imports, builders and callback signatures against the local GUI, primitives, shadcn and chatcn sources. Checked the handoff's exports, the scenario helpers in `tests/it/support/mod.rs`, and named click targets.
- Reworded the filmstrip gallery lead to start with “Finished frames” so the legacy scoreboard pattern does not count it.
- Rustfmt and source inspection were the checks for this pass. Cargo, scenarios, verdicts and the scoreboard were left to the verifier.
