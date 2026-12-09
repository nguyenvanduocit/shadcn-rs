Status: CODED

# CHATCN-B40 Frames 2

The batch adds nineteen component modules, nineteen gallery pages and twenty-one scenarios. The files remain unwired. Direct rustfmt and source inspection passed. Compilation, scenario execution and visual comparison remain with the verifier.

## Wiring after B39

Append these declarations and re-exports in `crates/chatcn/src/frames/mod.rs` after the B39 entries.

```rust
mod zoom_inset;
mod og_templates;
mod lock_screen_notification;
mod editor_window;
mod device_preview;
mod phone_island;
mod exploded_screen;
mod fold_frame;
mod phone_frame;
mod tablet_frame;
mod laptop_frame;
mod monitor_frame;
mod watch_frame;
mod browser_frame;
mod app_window;
mod terminal_window;
mod device_tilt;
mod screen_recording;
mod chat_share_card;

pub use zoom_inset::{ZoomRegion, ZoomInsetPlacement, ZoomInsetProps, zoom_inset};
pub use og_templates::{OgTheme, OgStyle, OgDocsProps, OgModelSpec, OgModelProps, OgChangeKind, OgChange, OgChangelogProps, OgTemplatePreviewProps, og_docs, og_model, og_changelog, og_template_preview};
pub use lock_screen_notification::{NotificationStatus, NotificationAction, LockScreenNotificationData, LockScreenNotificationProps, lock_screen_notification};
pub use editor_window::{EditorChange, EditorTab, EditorPosition, EditorChanges, EditorSeverity, EditorDiagnostic, EditorSuggestion, EditorWindowProps, EditorCodeProps, EditorStatusBarProps, editor_window, editor_code, editor_status_bar};
pub use device_preview::{PreviewDevice, DevicePreviewProps, device_preview};
pub use phone_island::{IslandStatus, IslandForm, IslandAssistant, IslandPlatform, IslandAction, PhoneIslandProps, phone_island};
pub use exploded_screen::{ExplodedLabels, ExplodedLayer, ExplodedScreenProps, exploded_screen};
pub use fold_frame::{FoldPosture, FoldFrameProps, fold_frame};
pub use phone_frame::{FrameFinish, DeviceOrientation, DeviceScreenTone, HardwareFrameOptions, PhoneView, PhoneCutout, PhoneStatusLayout, PhoneStatusBarProps, PhoneFrameProps, PhoneFlipProps, phone_status_bar, phone_frame, phone_flip};
pub use tablet_frame::{TabletFrameProps, tablet_frame};
pub use laptop_frame::{LaptopView, TrackpadTap, LaptopFrameProps, laptop_frame};
pub use monitor_frame::{MonitorVariant, MonitorFrameProps, monitor_frame};
pub use watch_frame::{WatchFace, WatchFrameProps, watch_frame};
pub use browser_frame::{BrowserTab, BrowserLoading, BrowserFrameProps, browser_address, browser_frame};
pub use app_window::{WindowControlStyle, WindowControlsProps, AppWindowProps, window_controls, app_window};
pub use terminal_window::{TerminalWindowTab, TerminalCursorShape, TerminalWindowProps, terminal_window, terminal_cursor};
pub use device_tilt::{DeviceTiltMode, TiltAngles, DeviceTiltProps, tilt_angles, device_tilt};
pub use screen_recording::{RecordingPoint, RecordingTarget, RecordingInput, RecordingScript, RecordingBuilder, recording, RecordingResolver, ScreenRecordingProps, screen_recording};
pub use chat_share_card::{ChatShareVariant, ChatShareSize, ChatShareTheme, ChatShareMessage, ChatShareCardProps, chat_share_card, export_chat_share_card};
```

Append the modules below in `crates/chatcn/src/gallery/frames/mod.rs` after its B39 declarations. The gallery examples reuse its `sample_screen` fixture.

```rust
pub mod zoom_inset;
pub mod og_templates;
pub mod lock_screen_notification;
pub mod editor_window;
pub mod device_preview;
pub mod phone_island;
pub mod exploded_screen;
pub mod fold_frame;
pub mod phone_frame;
pub mod tablet_frame;
pub mod laptop_frame;
pub mod monitor_frame;
pub mod watch_frame;
pub mod browser_frame;
pub mod app_window;
pub mod terminal_window;
pub mod device_tilt;
pub mod screen_recording;
pub mod chat_share_card;
```

Append these entries inside the existing `PAGES` slice after the B39 pages. B39's gallery category registration supplies the shared `Frames` category.

```rust
    Page::new("zoom-inset", zoom_inset::render, zoom_inset::script),
    Page::new("og-templates", og_templates::render, og_templates::script),
    Page::new("lock-screen-notification", lock_screen_notification::render, lock_screen_notification::script),
    Page::new("editor-window", editor_window::render, editor_window::script),
    Page::new("device-preview", device_preview::render, device_preview::script),
    Page::new("phone-island", phone_island::render, phone_island::script),
    Page::new("exploded-screen", exploded_screen::render, exploded_screen::script),
    Page::new("fold-frame", fold_frame::render, fold_frame::script),
    Page::new("phone-frame", phone_frame::render, phone_frame::script),
    Page::new("tablet-frame", tablet_frame::render, tablet_frame::script),
    Page::new("laptop-frame", laptop_frame::render, laptop_frame::script),
    Page::new("monitor-frame", monitor_frame::render, monitor_frame::script),
    Page::new("watch-frame", watch_frame::render, watch_frame::script),
    Page::new("browser-frame", browser_frame::render, browser_frame::script),
    Page::new("app-window", app_window::render, app_window::script),
    Page::new("terminal-window", terminal_window::render, terminal_window::script),
    Page::new("device-tilt", device_tilt::render, device_tilt::script),
    Page::new("screen-recording", screen_recording::render, screen_recording::script),
    Page::new("chat-share-card", chat_share_card::render, chat_share_card::script),
```

Append `mod frames_b40;` to `crates/chatcn/tests/it/main.rs` after the B39 test module declaration.

## Elements and scenarios

The source and gallery files have the same basenames. Public items appear in the wiring above. Scenarios live in `crates/chatcn/tests/it/frames_b40.rs`.

- `zoom_inset.rs` matches scenario `zoom_inset_arrow_moves_selected_region`.
- `og_templates.rs` matches scenario `og_templates_preview_contains_changelog_overflow`.
- `lock_screen_notification.rs` matches scenario `lock_screen_notification_opens_and_returns_to_stack`.
- `editor_window.rs` matches scenario `editor_window_arrow_selects_another_file`.
- `device_preview.rs` matches scenario `device_preview_arrow_switches_to_tablet`.
- `phone_island.rs` matches scenario `phone_island_escape_collapses_working_card`.
- `exploded_screen.rs` matches scenario `exploded_screen_focus_exposes_layer_names`.
- `fold_frame.rs` matches scenario `fold_frame_closed_posture_only_shows_cover`.
- `phone_frame.rs` matches scenario `phone_frame_rear_view_excludes_front_content`.
- `tablet_frame.rs` matches scenario `tablet_frame_landscape_shows_keyboard_case`.
- `laptop_frame.rs` matches scenario `laptop_frame_replays_trackpad_ripple`.
- `monitor_frame.rs` matches scenario `monitor_frame_stand_can_be_omitted`.
- `watch_frame.rs` matches scenario `watch_frame_round_face_keeps_live_content`.
- `browser_frame.rs` matches scenario `browser_frame_shows_determinate_loading`.
- `app_window.rs` matches scenario `app_window_glyph_invokes_close`.
- `terminal_window.rs` matches scenario `terminal_window_cursor_keeps_its_footprint`.
- `device_tilt.rs` matches scenario `device_tilt_interpolates_and_keeps_content_live`.
- `screen_recording.rs` matches scenario `screen_recording_pause_and_play_gate_timeline`.
- `chat_share_card.rs` matches scenario `chat_share_card_retains_readable_excerpt`.

The same module also contains `screen_recording_resume_finishes_the_remaining_wait` and `zoom_inset_clamps_a_region_without_changing_its_valid_extent`.

## Integration notes

- The hardware frames reuse B39's scaled viewport, safe-area context, keyboard and timed frame player. Window variants share the B40 tab strip and window controls. Test live viewport changes, retained control state across a fold or flip, keyboard focus after a tab closes, and hits through nested transforms.
- Recordings resolve named targets through the caller and emit typed `RecordingInput`. The gallery adapter focuses and updates a real text field and starts a scripted reply. The verifier should exercise pause and resume through an action delay and a callback that changes the recording.
- Zoom computes its region, crop and connector tangents from the same bounded rectangle. Verify the side placement and the transformed marker against both a decoded image and a live slot.
- Share-card PNG export uses the GUI headless snapshot at native card dimensions and the caller's scale. Exercise it outside active GUI dispatch and inspect dimensions and glyph rendering.

## Engine gaps and remaining visual work

- Hardware perspective and tilt use the available 2D transforms. True projective 3D, fold occlusion, and perspective-correct hardware hit testing need engine support. Spin is a timed presentation of the two faces.
- `ScreenRecording` exposes a visible source because a component cannot observe host visibility directly. Its host input adapter avoids assuming a component-scoped native hit-test and input injection API. `PhoneFlip` likewise accepts a pause source.
- The editor's windowed code view uses the native text renderer for problem spans and gutter marks. The shadcn syntax tokenizer is private to its code block. Reusing it in a windowed editor requires an incremental token interface.
- Verify motion timings, focus after virtualized updates, and native color and silhouette against the captures when wiring the batch.

## Self-check

- Reviewed component, gallery and scenario source against the local GUI, primitives, shadcn and chatcn definitions and B39's shared helpers. Checked run-once and branch closure captures, match arms, exported names, and the scenario helpers in `crates/chatcn/tests/it/support`.
- Added the `Debug` bounds needed by dynamic-view keys for zoom images, phone cutouts, OG rows and share-card messages. Passed the focus-handle constructor to `Keyed::hold` so it can allocate a handle when the key has none.
- Direct `rustfmt --check` passed. Compilation and scenario execution remain with the verifier under D252.
