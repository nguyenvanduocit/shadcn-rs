//! Shell: the elements of chatcn's Shell category, laid out as [`crate::composer`] is.

mod chat_layout;
mod shell_parts;
pub use chat_layout::{ChatLayoutMode, ChatLayoutProps, chat_layout};
mod chat_sidebar;
pub use chat_sidebar::{ChatSidebarProps, chat_sidebar};
mod thread_list;
pub use thread_list::{
    ChatThread, GroupThreadsOptions, MatchRange, ThreadListProps, ThreadStatus, group_threads_by_date, thread_list,
};
mod project_switcher;
pub use project_switcher::{ChatProject, ProjectSwitcherProps, project_switcher};
mod app_mode_switcher;
pub use app_mode_switcher::{AppMode, AppModeSize, AppModeSwitcherProps, app_mode_switcher};
mod chat_header;
pub use chat_header::{ChatHeaderProps, chat_header};
mod command_palette;
pub use command_palette::{CommandPaletteGroup, CommandPaletteItem, CommandPaletteProps, command_palette};
mod chat_search;
pub use chat_search::{
    ChatSearchChat, ChatSearchDialogProps, ChatSearchMessage, ChatSearchProps, ChatSearchResult, ChatSearchRole,
    chat_search, chat_search_dialog, search_chats,
};
mod keyboard_shortcuts;
pub use keyboard_shortcuts::{KeyboardShortcutsProps, Shortcut, default_shortcuts, keyboard_shortcuts};
mod composer_mobile;
pub use composer_mobile::{
    ComposerMobileProps, ComposerMobileSource, ComposerMobileStatus, ComposerMobileSubmission, ComposerMobileTool,
    composer_mobile,
};
mod onboarding;
pub use onboarding::{
    OnboardingChecklistProps, OnboardingProps, OnboardingStep, OnboardingTask, OnboardingTourProps, OnboardingTourStep,
    OnboardingVariant, onboarding, onboarding_checklist, onboarding_tour,
};
mod sheet_model_picker;
pub use sheet_model_picker::{SheetMode, SheetModel, SheetModelPickerProps, sheet_model_picker};
mod artifact_sheet;
pub use artifact_sheet::{ArtifactSheetProps, artifact_sheet};
mod swipe_actions;
pub use swipe_actions::{SwipeAction, SwipeActionsProps, swipe_actions};
mod long_press_menu;
pub use long_press_menu::{LongPressAction, LongPressMenuProps, long_press_menu};
mod voice_sheet;
pub use voice_sheet::{VoiceSheetProps, VoiceSheetSegment, VoiceSheetState, voice_sheet};
mod mobile_shell;
pub use mobile_shell::{MobileShellProps, MobileShellSwipe, mobile_shell};
mod camera_capture;
pub use camera_capture::{CameraCaptureProps, CameraCaptureResult, CameraCrop, CameraFrame, camera_capture};
mod mobile_tab_bar;
pub use mobile_tab_bar::{MobileTab, MobileTabBarProps, mobile_tab_bar};
