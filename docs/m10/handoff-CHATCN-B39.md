Status: CODED

# CHATCN-B39 Frames 1

The batch has nineteen component modules, nineteen gallery pages and a scenario for each element. The files are unwired. The coder pass used direct rustfmt and source inspection. The build, scenarios and visual comparison are pending the verifier.

## Wiring

Add to `crates/chatcn/src/frames/mod.rs`. The crate root already declares `pub mod frames;`.

```rust
mod plain_screen;
mod site_widget;
mod phone_keyboard;
mod search_page;
mod text_thread;
mod issue_thread;
mod control_glow;
mod touch_playback;
mod inbox_frame;
mod home_widgets;
mod meeting_grid;
mod car_display;
mod keyboard;
mod spatial_window;
mod team_chat_frame;
mod menubar_popover;
mod paper_frame;
mod device_stack;
mod annotated_screenshot;

pub use plain_screen::{FrameSize, FrameBezel, FrameWidth, FrameSlot, FrameOptions, FrameInsets, FrameComposer, FrameChrome, frame_viewport, FrameStatusBar, PlainScreenProps, plain_screen, FrameStep, FrameScriptOptions, FrameScript, use_frame_script, frame_script};
pub use site_widget::{SiteWidgetProps, WidgetAuthor, WidgetSource, widget_message, widget_sources, widget_chips, widget_handoff, site_widget};
pub use phone_keyboard::{PhoneKeyboardMode, PhoneKeyboardProps, phone_keyboard, PhoneKeyboardEvent, PhoneKeyboardStory, use_keyboard_script};
pub use search_page::{SearchFrameResult, SearchFrameAnswer, SearchCitation, parse_citations, matches_domain, SearchPageProps, search_page};
pub use text_thread::{TextThreadProps, ThreadTint, ThreadCard, TextThreadMessage, text_thread, ThreadScriptEvent, ThreadScriptState, thread_at, use_thread_script};
pub use issue_thread::{IssueFrameStatus, IssueFrameActor, IssueFrameCheck, IssueFrameEventKind, IssueFrameEvent, IssueFrameIssue, IssueThreadProps, issue_thread};
pub use control_glow::{ControlGlowState, ControlGlowProps, control_glow};
pub use touch_playback::{TouchPlaybackKind, TouchPlaybackAction, TouchPlaybackState, TouchPlaybackProps, swipe_duration, touch_playback};
pub use inbox_frame::{InboxThread, InboxDraftState, InboxDraft, InboxFrameProps, inbox_frame};
pub use home_widgets::{HomeWidgetSize, HomeWidgetTone, HomeWidgetPlacement, HomeScreenProps, LockScreenProps, home_widget, home_screen, lock_screen, widget_gauge, widget_progress, widget_list, widget_label, widget_swap};
pub use meeting_grid::{MeetingPerson, MeetingAssistant, MeetingCaption, MeetingNoteKind, MeetingNote, MeetingGridProps, meeting_grid};
pub use car_display::{CarScreen, CarTilePlace, CarDockItem, CarMapStop, CarDisplayProps, CarDockProps, CarMapProps, CarVoiceBarProps, car_display, car_grid, car_tile, car_action, car_dock, car_map, car_voice_bar};
pub use keyboard::{KeyboardVariant, KeyboardView, KeyboardModifiers, KeyboardFunctionRow, KeyboardProps, keyboard, TypeAlongState, use_type_along};
pub use spatial_window::{SpatialOffset, SpatialWindowProps, spatial_ornament_button, spatial_window};
pub use team_chat_frame::{TeamFrameChannel, TeamFrameStatus, TeamFrameReaction, TeamFrameMessage, TeamChatFrameProps, team_chat_frame};
pub use menubar_popover::{MenubarPopoverProps, menubar_popover};
pub use paper_frame::{PaperSize, PaperOrientation, PaperTone, PaperFrameProps, paper_frame};
pub use device_stack::{DeviceStackSide, DeviceStackFinish, DeviceStackProps, device_stack};
pub use annotated_screenshot::{ScreenshotRegion, ScreenshotCallout, ScreenshotNotes, AnnotatedScreenshotProps, annotated_screenshot};
```

The new `crates/chatcn/src/gallery/frames/mod.rs` declares these pages and their `PAGES`. In `crates/chatcn/src/gallery/mod.rs`, add:

```rust
pub mod frames;
```

In the category `PAGES` array of the same file, add:

```rust
Category {
    title: "Frames",
    pages: frames::PAGES,
},
```

Add `mod frames;` to `crates/chatcn/tests/it/main.rs`. The scenario files use `chatcn::frames` and stay under the existing `it` binary.

## Elements and scenarios

Each basename identifies both the element in `src/frames/` and gallery page in `src/gallery/frames/`. Public items appear in the wiring above.

- `plain_screen.rs` and scenario `plain_screen_phone_status_and_home_indicator`
- `site_widget.rs` and scenario `site_widget_launcher_opens_and_escape_dismisses`
- `phone_keyboard.rs` and scenario `phone_keyboard_undo_expires`
- `search_page.rs` and scenario `search_page_matches_subdomains_and_marks_cited_result`
- `text_thread.rs` and scenario `text_thread_delays_the_typing_label`
- `issue_thread.rs` and scenario `issue_thread_renders_the_explicit_status_and_title`
- `control_glow.rs` and scenario `control_glow_takeover_notice_expires`
- `touch_playback.rs` and scenario `touch_playback_lifts_the_finger_after_idle`
- `inbox_frame.rs` and scenario `inbox_frame_narrow_back_returns_to_list`
- `home_widgets.rs` and scenario `home_widgets_marks_the_completed_prefix`
- `meeting_grid.rs` and scenario `meeting_grid_caption_control_toggles_log`
- `car_display.rs` and scenario `car_display_positions_a_stop_and_shows_eta`
- `keyboard.rs` and scenario `keyboard_type_along_completes`
- `spatial_window.rs` and scenario `spatial_window_arrow_moves_the_focused_grabber`
- `team_chat_frame.rs` and scenario `team_chat_frame_failed_agent_reply_has_retry`
- `menubar_popover.rs` and scenario `menubar_popover_escape_returns_to_the_closed_menubar`
- `paper_frame.rs` and scenario `paper_frame_shows_the_print_footer`
- `device_stack.rs` and scenario `device_stack_both_viewports_render_when_inert`
- `annotated_screenshot.rs` and scenario `annotated_screenshot_marker_selects_and_escape_clears`

Additional scenarios cover malformed-citation recovery (`search_page_recovers_a_citation_after_an_unclosed_mark`) and stable reaction targets (`text_thread_still_updates_only_the_reaction_target`).

## Integration notes

- The reusable frame uses a logical viewport plus a measured outer box and a GUI scale transform. Verify the first frame and live resize, and verify focus and pointer coordinates through nested transforms.
- Live previews and named content use `FrameSlot` or positional children. Links are exposed through caller actions. The app supplies decoded images and controls external navigation.
- The three timed overlays and the frame player are driven by the GUI clock. Verify lifecycle cancellation, reduced motion, and controlled models after mount.
- The gallery and tests are fixtures for the verifier. No executable check has established their behavior.

## Engine gaps and visual follow-up

- Playback has an explicit pause source. Automatic pausing when the frame is out of view or the host tab is hidden needs a viewport/host visibility source.
- The desktop keyboard mirrors logical key events delivered to its subtree. Physical scan codes and global observation of keys need a window-level input source.
- The spatial and angled case art uses 2D transforms. True perspective, specular glass and the device contact shadow remain visual follow-up.
- The dashboard route is schematic. The caller supplies turn, ETA and stop data.
- Verify the native overlays and viewport-specific variants against the reference captures, especially scaled focus traps, fixed text footprints as streams arrive, and conditional motion. The native implementation uses a bound word reveal for answers, issue comments, meeting notes and mail drafts. Caption rolls, authored CSS material effects and fully interpolated gesture tails still need visual follow-up.

## Self-check

- Reviewed component, gallery and scenario source against the local GUI, primitives, shadcn and chatcn definitions. Checked run-once and branch closure captures, keyed and windowed list bounds, match arms, exported names, and the scenario helpers in `crates/chatcn/tests/it/support`.
- Added the `Debug` implementations needed for dynamic-view keys and the lifetime bound required by `FrameStep`'s `gui::Derive`. Fixed the menubar popover import path and made text and accessibility label conversions explicit where the target type was ambiguous.
- Direct `rustfmt --check` passed. Compilation and scenario execution remain with the verifier under D252.
