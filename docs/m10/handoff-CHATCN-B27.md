Status: CODED

# CHATCN-B27 Shell

All 19 batch rows have new component files, gallery pages and scenarios. This is the D252 code-only checkpoint. Cargo, tests and visual verdicts were skipped. Rustfmt is the available syntax check. The verifier should exercise the cases below before accepting visual and behavioural parity.

## Wiring

Add the following to `crates/chatcn/src/shell/mod.rs`.

```rust
mod shell_parts;
mod chat_layout;
pub use chat_layout::{ChatLayoutProps, ChatLayoutMode, chat_layout};
mod chat_sidebar;
pub use chat_sidebar::{ChatSidebarProps, chat_sidebar};
mod thread_list;
pub use thread_list::{ThreadListProps, ThreadStatus, MatchRange, ChatThread, GroupThreadsOptions, group_threads_by_date, thread_list};
mod project_switcher;
pub use project_switcher::{ProjectSwitcherProps, ChatProject, project_switcher};
mod app_mode_switcher;
pub use app_mode_switcher::{AppModeSwitcherProps, AppMode, AppModeSize, app_mode_switcher};
mod chat_header;
pub use chat_header::{ChatHeaderProps, chat_header};
mod command_palette;
pub use command_palette::{CommandPaletteProps, CommandPaletteGroup, CommandPaletteItem, command_palette};
mod chat_search;
pub use chat_search::{ChatSearchProps, ChatSearchRole, ChatSearchMessage, ChatSearchChat, ChatSearchResult, ChatSearchDialogProps, chat_search, chat_search_dialog, search_chats};
mod keyboard_shortcuts;
pub use keyboard_shortcuts::{KeyboardShortcutsProps, Shortcut, default_shortcuts, keyboard_shortcuts};
mod composer_mobile;
pub use composer_mobile::{ComposerMobileProps, ComposerMobileStatus, ComposerMobileSource, ComposerMobileTool, ComposerMobileSubmission, composer_mobile};
mod onboarding;
pub use onboarding::{OnboardingProps, OnboardingVariant, OnboardingStep, OnboardingTask, OnboardingChecklistProps, OnboardingTourStep, OnboardingTourProps, onboarding_checklist, onboarding_tour, onboarding};
mod sheet_model_picker;
pub use sheet_model_picker::{SheetModelPickerProps, SheetModel, SheetMode, sheet_model_picker};
mod artifact_sheet;
pub use artifact_sheet::{ArtifactSheetProps, artifact_sheet};
mod swipe_actions;
pub use swipe_actions::{SwipeActionsProps, SwipeAction, swipe_actions};
mod long_press_menu;
pub use long_press_menu::{LongPressMenuProps, LongPressAction, long_press_menu};
mod voice_sheet;
pub use voice_sheet::{VoiceSheetProps, VoiceSheetState, VoiceSheetSegment, voice_sheet};
mod mobile_shell;
pub use mobile_shell::{MobileShellProps, MobileShellSwipe, mobile_shell};
mod camera_capture;
pub use camera_capture::{CameraCaptureProps, CameraFrame, CameraCrop, CameraCaptureResult, camera_capture};
mod mobile_tab_bar;
pub use mobile_tab_bar::{MobileTabBarProps, MobileTab, mobile_tab_bar};
```

The new `crates/chatcn/src/gallery/shell/mod.rs` already declares every page and its `PAGES` entries. Add to `crates/chatcn/src/gallery/mod.rs`.

```rust
pub mod shell;
```

Add to its `PAGES` array.

```rust
    Category {
        title: "Shell",
        pages: shell::PAGES,
    },
```

Add to `crates/chatcn/tests/it/main.rs`.

```rust
mod shell;
```

## Element checks

The component file and gallery page share the filename below, under `src/shell` and `src/gallery/shell` respectively. Scenario names refer to `tests/it/shell.rs`. Public items appear in the wiring above.

- `chat_layout.rs` and `chat_layout_scenario`. Verify the split with app-supplied storage. Contextual header toggle, RTL gestures and keyboard-aware safe area still need integration.
- `chat_sidebar.rs` and `chat_sidebar_scenario`. The filter, windowed history, resize and deferred delete are implemented. Verify roving focus, focus after removal, per-thread link/custom actions and locale grouping.
- `thread_list.rs` and `thread_list_scenario`. Verify rename focus against the running app, and complete link navigation and double-click semantics.
- `project_switcher.rs` and `project_switcher_scenario`. Verify that dynamic menu data preserves focus when projects change, and add a compact-trigger tooltip.
- `app_mode_switcher.rs` and `app_mode_switcher_scenario`. Verify single-stop roving focus, locked-mode descriptions and RTL arrow movement. The slide animation still needs comparison with the preview.
- `chat_header.rs` and `chat_header_scenario`. Verify rename focus and toggle accessibility. Model visibility uses the window width.
- `command_palette.rs` and `command_palette_scenario`. Verify focus return, server loading and active-result scrolling. Group labels and result announcements still need integration.
- `chat_search.rs` and `chat_search_scenario`. Local and remote results use a windowed list. Verify Unicode match highlighting. Date labels and middle-click activation still need integration.
- `keyboard_shortcuts.rs` and `keyboard_shortcuts_scenario`. Verify first focus, grouping and platform key rendering in both schemes.
- `composer_mobile.rs` and `composer_mobile_scenario`. The caller drives keyboard inset and send status. Verify status transitions, draft clearing policy and touch gestures.
- `onboarding.rs` and `onboarding_scenario`. Inline, modal and checklist flows are present. The tour anchors a coach mark and ring to app-supplied target bounds. Verify placement and focus across window sizes.
- `sheet_model_picker.rs` and `sheet_model_picker_scenario`. Verify focus return, active model/mode styling and adaptive half/full height. Drag detents still need integration.
- `artifact_sheet.rs` and `artifact_sheet_scenario`. Verify focus return from the grabber and Escape. Swipe dismissal still needs integration.
- `swipe_actions.rs` and `swipe_actions_scenario`. Verify drag arbitration and keyboard menu parity. RTL and swipe velocity still need integration.
- `long_press_menu.rs` and `long_press_menu_scenario`. Verify cancellation on pointer release, movement and disposal, and ensure keyboard and disabled states remain consistent.
- `voice_sheet.rs` and `voice_sheet_scenario`. The call phases, mute, timer, end action and windowed transcript are present. Verify Escape ordering and compare the orb and detents with the preview.
- `mobile_shell.rs` and `mobile_shell_scenario`. Verify the drawer's initiating edge, drag cancellation and focus return. RTL and proportional drag still need integration.
- `camera_capture.rs` and `camera_capture_scenario`. Uses a caller-provided image frame. The shutter freezes a frame and keys adjust its crop. Live camera and hardware flash need a platform host.
- `mobile_tab_bar.rs` and `mobile_tab_bar_scenario`. Verify roving focus and badge announcements. RTL, localized badge labels and the moving active pill still need integration.

## Engine gaps

- Camera capture takes a typed `CameraFrame` with `ImageSource` pixels from the app. Native camera permission, capture and hardware flash remain platform services.
- The app supplies a keyboard inset for the mobile composer. The window-size signal measures the window rather than a platform soft-keyboard inset.
- The voice sheet takes transcript, elapsed time, phase and level values from the app. Audio input and playback are owned by the host.
