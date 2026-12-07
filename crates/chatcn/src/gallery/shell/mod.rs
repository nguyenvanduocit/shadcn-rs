//! Shell gallery pages.

use super::Page;

/// Chat layout.
pub mod chat_layout;

/// Chat sidebar.
pub mod chat_sidebar;

/// Thread list.
pub mod thread_list;

/// Project switcher.
pub mod project_switcher;

/// App mode switcher.
pub mod app_mode_switcher;

/// Chat header.
pub mod chat_header;

/// Command palette.
pub mod command_palette;

/// Chat search.
pub mod chat_search;

/// Keyboard shortcuts.
pub mod keyboard_shortcuts;

/// Composer mobile.
pub mod composer_mobile;

/// Onboarding.
pub mod onboarding;

/// Sheet model picker.
pub mod sheet_model_picker;

/// Artifact sheet.
pub mod artifact_sheet;

/// Swipe actions.
pub mod swipe_actions;

/// Long press menu.
pub mod long_press_menu;

/// Voice sheet.
pub mod voice_sheet;

/// Mobile shell.
pub mod mobile_shell;

/// Camera capture.
pub mod camera_capture;

/// Mobile tab bar.
pub mod mobile_tab_bar;

/// Shell pages in batch order.
pub const PAGES: &[Page] = &[
    Page::new("chat-layout", chat_layout::render, chat_layout::script),
    Page::new("chat-sidebar", chat_sidebar::render, chat_sidebar::script),
    Page::new("thread-list", thread_list::render, thread_list::script),
    Page::new("project-switcher", project_switcher::render, project_switcher::script),
    Page::new(
        "app-mode-switcher",
        app_mode_switcher::render,
        app_mode_switcher::script,
    ),
    Page::new("chat-header", chat_header::render, chat_header::script),
    Page::new("command-palette", command_palette::render, command_palette::script),
    Page::new("chat-search", chat_search::render, chat_search::script),
    Page::new(
        "keyboard-shortcuts",
        keyboard_shortcuts::render,
        keyboard_shortcuts::script,
    ),
    Page::new("composer-mobile", composer_mobile::render, composer_mobile::script),
    Page::new("onboarding", onboarding::render, onboarding::script),
    Page::new(
        "sheet-model-picker",
        sheet_model_picker::render,
        sheet_model_picker::script,
    ),
    Page::new("artifact-sheet", artifact_sheet::render, artifact_sheet::script),
    Page::new("swipe-actions", swipe_actions::render, swipe_actions::script),
    Page::new("long-press-menu", long_press_menu::render, long_press_menu::script),
    Page::new("voice-sheet", voice_sheet::render, voice_sheet::script),
    Page::new("mobile-shell", mobile_shell::render, mobile_shell::script),
    Page::new("camera-capture", camera_capture::render, camera_capture::script),
    Page::new("mobile-tab-bar", mobile_tab_bar::render, mobile_tab_bar::script),
];
