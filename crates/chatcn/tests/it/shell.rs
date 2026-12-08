//! Scenarios for the chat shell.

use crate::support::*;
use chatcn::shell::*;
use gui::{IntoElement, NamedKey, text};

#[test]
fn chat_layout_scenario() {
    let mut s = mount(|| {
        chat_layout(
            ChatLayoutProps::default()
                .children(Some(text("Conversation").into_element()))
                .sidebar(Some(text("Recent chats").into_element()))
                .layout(ChatLayoutMode::Mobile),
        )
    });
    assert!(!has(&s, "chat-layout-drawer"));
    click(&mut s, "chat-layout-sidebar-toggle");
    assert!(has(&s, "chat-layout-drawer"));
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "chat-layout-drawer"));
}

#[test]
fn chat_sidebar_scenario() {
    let mut s = mount(|| {
        chat_sidebar(ChatSidebarProps::default().threads(vec![ChatThread {
            id: "shipping".into(),
            title: "Shipping notes".into(),
            ..Default::default()
        }]))
    });
    assert!(shows(&s, "Shipping notes"));
    click(&mut s, "chat-sidebar-toggle");
    assert!(!shows(&s, "Shipping notes"));
}

/// A NaN minimum width is no bound: the expanded sidebar lays out instead of panicking in `f32::clamp`.
#[test]
fn chat_sidebar_nan_min_width_lays_out() {
    let mut s = mount(|| {
        chat_sidebar(
            ChatSidebarProps::default()
                .min_width(f32::NAN)
                .threads(vec![ChatThread {
                    id: "shipping".into(),
                    title: "Shipping notes".into(),
                    ..Default::default()
                }]),
        )
    });
    step(&mut s, 16);
    assert!(shows(&s, "Shipping notes"));
}

#[test]
fn thread_list_scenario() {
    let mut s = mount(|| {
        thread_list(
            ThreadListProps::default()
                .title("Shipping notes".to_owned())
                .status(ThreadStatus::Streaming)
                .on_rename(|_| {}),
        )
    });
    assert!(shows(&s, "Generating"));
    click(&mut s, "thread-list-select");
    press(&mut s, NamedKey::F2);
    assert!(has(&s, "thread-list-rename"));
    press(&mut s, NamedKey::Escape);
    assert!(has(&s, "thread-list-select"));
}

#[test]
fn project_switcher_scenario() {
    let mut s = mount(|| {
        project_switcher(ProjectSwitcherProps::default().projects(vec![ChatProject {
            id: "studio".into(),
            name: "Studio".into(),
            files_count: Some(4),
            ..Default::default()
        }]))
    });
    assert!(shows(&s, "No project"));
    click(&mut s, "project-switcher-trigger");
    assert!(shows(&s, "Studio · 4 files"));
    press(&mut s, NamedKey::Escape);
    assert!(!shows(&s, "Studio"));
}

#[test]
fn app_mode_switcher_scenario() {
    let mut s = mount(|| {
        app_mode_switcher(
            AppModeSwitcherProps::default()
                .modes(vec![
                    AppMode {
                        id: "chat".into(),
                        label: "Chat".into(),
                        ..Default::default()
                    },
                    AppMode {
                        id: "build".into(),
                        label: "Build".into(),
                        ..Default::default()
                    },
                ])
                .default_value("chat".into()),
        )
    });
    assert!(shows(&s, "Build"));
    assert_eq!(with_role(&mut s, "RadioButton").len(), 2);
}

#[test]
fn chat_header_scenario() {
    let mut s = mount(|| {
        chat_header(
            ChatHeaderProps::default()
                .title("Shipping notes".to_owned())
                .on_title_change(|_| {})
                .temporary(true),
        )
    });
    click(&mut s, "chat-header-title");
    assert!(has(&s, "chat-header-title-field"));
    press(&mut s, NamedKey::Escape);
    assert!(shows(&s, "Shipping notes"));
}

#[test]
fn command_palette_scenario() {
    let mut s = mount(|| {
        command_palette(CommandPaletteProps::default().items(vec![CommandPaletteItem {
            id: "new".into(),
            label: "New conversation".into(),
            ..Default::default()
        }]))
    });
    click(&mut s, "command-palette-trigger");
    assert!(shows(&s, "New conversation"));
    click(&mut s, "command-palette-query");
    type_text(&mut s, "different");
    assert!(!shows(&s, "New conversation"));
}

#[test]
fn chat_search_scenario() {
    let mut s = mount(|| {
        chat_search(ChatSearchProps::default().chats(vec![ChatSearchChat {
            id: "shipping".into(),
            title: "Shipping notes".into(),
            messages: vec![ChatSearchMessage {
                id: "eta".into(),
                role: ChatSearchRole::Assistant,
                text: "The shipment arrives Tuesday.".into(),
            }],
            ..Default::default()
        }]))
    });
    assert!(shows(&s, "Shipping notes"));
    click(&mut s, "chat-search-query");
    type_text(&mut s, "railway");
    step(&mut s, 149);
    assert!(shows(&s, "Shipping notes"));
    step(&mut s, 2);
    assert!(!shows(&s, "Shipping notes"));
}

#[test]
fn keyboard_shortcuts_scenario() {
    let mut s = mount(|| keyboard_shortcuts(KeyboardShortcutsProps::default()));
    click(&mut s, "keyboard-shortcuts-trigger");
    assert!(shows(&s, "Navigation · Toggle sidebar"));
    click(&mut s, "keyboard-shortcuts-filter");
    type_text(&mut s, "sidebar");
    assert!(!shows(&s, "Navigation · Command palette"));
}

#[test]
fn composer_mobile_scenario() {
    let mut s = mount(|| composer_mobile(ComposerMobileProps::default()));
    click(&mut s, "composer-mobile-add");
    assert!(has(&s, "composer-mobile-sheet"));
    assert!(shows(&s, "Web search"));
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "composer-mobile-sheet"));
}

#[test]
fn onboarding_scenario() {
    let mut s = mount(|| {
        onboarding(
            OnboardingProps::default()
                .variant(OnboardingVariant::Inline)
                .steps(vec![
                    OnboardingStep {
                        id: "welcome".into(),
                        title: "Welcome to your workspace".into(),
                        description: "Set up a project for your first chat.".into(),
                    },
                    OnboardingStep {
                        id: "ready".into(),
                        title: "Ready to chat".into(),
                        description: "Start a new conversation.".into(),
                    },
                ]),
        )
    });
    assert!(shows(&s, "Welcome to your workspace"));
    click(&mut s, "onboarding-next");
    assert!(shows(&s, "Ready to chat"));
    click(&mut s, "onboarding-back");
    assert!(shows(&s, "Welcome to your workspace"));
}

#[test]
fn sheet_model_picker_scenario() {
    let mut s = mount(|| {
        sheet_model_picker(SheetModelPickerProps::default().models(vec![SheetModel {
            id: "swift".into(),
            label: "Swift".into(),
            provider: "Studio".into(),
            recommended: true,
            ..Default::default()
        }]))
    });
    click(&mut s, "sheet-model-picker-trigger");
    assert!(has(&s, "sheet-model-picker-panel"));
    click(&mut s, "sheet-model-picker-model");
    assert!(shows(&s, "Swift"));
}

#[test]
fn artifact_sheet_scenario() {
    let mut s = mount(|| {
        artifact_sheet(
            ArtifactSheetProps::default()
                .default_open(true)
                .title("Trip notes".to_owned())
                .content(Some(text("Bring the route map.").into_element())),
        )
    });
    assert!(has(&s, "artifact-sheet-panel"));
    click(&mut s, "artifact-sheet-grabber");
    assert!(!has(&s, "artifact-sheet-panel"));
}

#[test]
fn swipe_actions_scenario() {
    let mut s = mount(|| {
        swipe_actions(
            SwipeActionsProps::default()
                .children(Some(text("Design notes").into_element()))
                .trailing(vec![SwipeAction {
                    id: "archive".into(),
                    label: "Archive".into(),
                    disabled: false,
                    on_action: gui::Callback::from(|()| {}),
                }]),
        )
    });
    assert!(shows(&s, "Design notes"));
    click(&mut s, "swipe-actions-menu");
    assert!(shows(&s, "Archive"));
}

#[test]
fn long_press_menu_scenario() {
    let mut s = mount(|| {
        long_press_menu(
            LongPressMenuProps::default()
                .children(Some(text("The shipment arrives Tuesday.").into_element()))
                .actions(vec![LongPressAction {
                    id: "copy".into(),
                    label: "Copy message".into(),
                    destructive: false,
                    disabled: false,
                    on_action: gui::Callback::from(|()| {}),
                }]),
        )
    });
    click(&mut s, "long-press-menu-trigger");
    assert!(shows(&s, "Copy message"));
    press(&mut s, NamedKey::Escape);
    assert!(!shows(&s, "Copy message"));
}

#[test]
fn voice_sheet_scenario() {
    let mut s = mount(|| {
        voice_sheet(
            VoiceSheetProps::default()
                .default_open(true)
                .state(VoiceSheetState::Speaking)
                .elapsed(82)
                .segments(vec![VoiceSheetSegment {
                    id: "reply".into(),
                    speaker: "Assistant".into(),
                    text: "Your package has cleared customs.".into(),
                }]),
        )
    });
    assert!(shows(&s, "01:22"));
    click(&mut s, "voice-sheet-grabber");
    assert!(shows(&s, "Assistant: Your package has cleared customs."));
    click(&mut s, "voice-sheet-mute");
    assert!(shows(&s, "Unmute"));
}

#[test]
fn mobile_shell_scenario() {
    let mut s = mount(|| {
        mobile_shell(
            MobileShellProps::default()
                .sidebar(Some(text("Recent chats").into_element()))
                .children(Some(text("Conversation").into_element())),
        )
    });
    assert!(!has(&s, "mobile-shell-drawer"));
    click(&mut s, "mobile-shell-toggle");
    assert!(has(&s, "mobile-shell-drawer"));
    press(&mut s, NamedKey::Escape);
    assert!(!has(&s, "mobile-shell-drawer"));
}

#[test]
fn camera_capture_scenario() {
    let mut s = mount(|| {
        camera_capture(
            CameraCaptureProps::default()
                .suggestions(vec!["Describe this image".into()])
                .still(
                    gui::ImageSource::from_rgba(
                        2,
                        2,
                        &[
                            40, 80, 110, 255, 84, 124, 144, 255, 125, 160, 130, 255, 82, 124, 109, 255,
                        ],
                    )
                    .map(|image| CameraFrame {
                        image,
                        alt: "Camera sample".into(),
                    }),
                ),
        )
    });
    assert!(!has(&s, "camera-capture-crop"));
    click(&mut s, "camera-capture-shutter");
    assert!(has(&s, "camera-capture-crop"));
    click(&mut s, "camera-capture-suggestion");
    click(&mut s, "camera-capture-retake");
    assert!(!has(&s, "camera-capture-crop"));
}

#[test]
fn mobile_tab_bar_scenario() {
    let mut s = mount(|| {
        mobile_tab_bar(MobileTabBarProps::default().tabs(vec![
            MobileTab {
                id: "chats".into(),
                label: "Chats".into(),
                badge: None,
            },
            MobileTab {
                id: "agents".into(),
                label: "Agents".into(),
                badge: Some(3),
            },
        ]))
    });
    assert!(shows(&s, "Agents"));
    assert_eq!(with_role(&mut s, "Tab").len(), 2);
}

#[test]
fn chat_sidebar_undo_cancels_deferred_delete() {
    let removed = std::rc::Rc::new(std::cell::Cell::new(0));
    let count = removed.clone();
    let mut s = mount(move || {
        chat_sidebar(
            ChatSidebarProps::default()
                .threads(vec![ChatThread {
                    id: "thread".into(),
                    title: "Draft itinerary".into(),
                    ..Default::default()
                }])
                .undo_ms(1000)
                .on_delete(move |_| count.set(count.get() + 1)),
        )
    });
    click(&mut s, "thread-list-select");
    press(&mut s, NamedKey::Delete);
    assert!(has(&s, "chat-sidebar-undo"));
    assert!(!shows(&s, "Draft itinerary"));
    click(&mut s, "chat-sidebar-undo");
    step(&mut s, 1100);
    assert!(shows(&s, "Draft itinerary"));
    assert_eq!(removed.get(), 0);
}

#[test]
fn thread_list_groups_by_calendar_day_and_keeps_pin_order() {
    let now = 3 * 86_400;
    let groups = group_threads_by_date(
        vec![
            ChatThread {
                id: "1".into(),
                title: "Yesterday".into(),
                updated_at: now - 1,
                ..Default::default()
            },
            ChatThread {
                id: "2".into(),
                title: "Pinned".into(),
                pinned: true,
                ..Default::default()
            },
            ChatThread {
                id: "3".into(),
                title: "Today".into(),
                updated_at: now,
                ..Default::default()
            },
        ],
        &GroupThreadsOptions {
            now: Some(now),
            ..Default::default()
        },
    );
    assert_eq!(
        groups.iter().map(|(label, _)| label.as_str()).collect::<Vec<_>>(),
        ["Pinned", "Today", "Yesterday"]
    );
}

#[test]
fn command_palette_keyboard_runs_an_enabled_match() {
    let picked = std::rc::Rc::new(std::cell::Cell::new(0));
    let count = picked.clone();
    let mut s = mount(move || {
        command_palette(
            CommandPaletteProps::default()
                .items(vec![
                    CommandPaletteItem {
                        id: "locked".into(),
                        label: "New disabled".into(),
                        disabled: true,
                        ..Default::default()
                    },
                    CommandPaletteItem {
                        id: "new".into(),
                        label: "New chat".into(),
                        ..Default::default()
                    },
                ])
                .on_select(move |item| {
                    if item.id == "new" {
                        count.set(count.get() + 1);
                    }
                }),
        )
    });
    click(&mut s, "command-palette-trigger");
    click(&mut s, "command-palette-query");
    type_text(&mut s, "new");
    press(&mut s, NamedKey::ArrowDown);
    press(&mut s, NamedKey::Enter);
    assert_eq!(picked.get(), 1);
    assert!(!has(&s, "command-palette-dialog"));
}

#[test]
fn composer_mobile_streaming_replaces_send_with_stop() {
    let stopped = std::rc::Rc::new(std::cell::Cell::new(0));
    let count = stopped.clone();
    let mut s = mount(move || {
        composer_mobile(
            ComposerMobileProps::default()
                .status(ComposerMobileStatus::Streaming)
                .on_stop(move |_| count.set(count.get() + 1)),
        )
    });
    assert!(!has(&s, "composer-mobile-send"));
    click(&mut s, "composer-mobile-stop");
    assert_eq!(stopped.get(), 1);
}

#[test]
fn artifact_sheet_honors_a_held_open_value() {
    let wanted = std::rc::Rc::new(std::cell::Cell::new(None));
    let change = wanted.clone();
    let mut s = mount(move || {
        artifact_sheet(
            ArtifactSheetProps::default()
                .open(true)
                .on_open_change(move |value| change.set(Some(value))),
        )
    });
    click(&mut s, "artifact-sheet-grabber");
    assert_eq!(wanted.get(), Some(false));
    assert!(has(&s, "artifact-sheet-panel"));
}

#[test]
fn camera_capture_without_a_frame_cannot_enter_review() {
    let mut s = mount(|| camera_capture(CameraCaptureProps::default()));
    assert!(shows(&s, "Camera unavailable"));
    click(&mut s, "camera-capture-shutter");
    assert!(!has(&s, "camera-capture-crop"));
}
