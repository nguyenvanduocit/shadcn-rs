//! Keyboard and focus across a dropdown, a dialog, and the toaster.

use gui::prelude::*;
use gui::{FocusHandle, Modifiers, NamedKey, Scenario, Signal, div};
use shadcn::{
    CommandItem, CommandSection, MenuItem, command, command_input, command_list, dialog, dropdown_menu,
    dropdown_menu_content, dropdown_menu_item, dropdown_menu_trigger, toast, toaster,
};

#[test]
fn dropdown_dialog_toast_returns_focus_to_the_menu_trigger() -> Result<(), gui::ScenarioError> {
    let open = Signal::new(false);
    let confirm = FocusHandle::new();
    let mut s = Scenario::measuring(
        move || {
            div()
                .child(
                    dropdown_menu()
                        .child(dropdown_menu_trigger(div().width(140.0).height(32.0).child("Actions")))
                        .child(
                            dropdown_menu_content().child(
                                dropdown_menu_item("Publish", MenuItem::default())
                                    .child("Publish")
                                    .on_select(move |_| open.set(true)),
                            ),
                        ),
                )
                .child(
                    dialog("Publish changes?", |panel| {
                        panel.description("Confirm publication.").child(
                            div()
                                .track_focus(confirm)
                                .on_click(move |_| {
                                    toast("Published");
                                    open.set(false);
                                })
                                .child("Confirm"),
                        )
                    })
                    .open(open),
                )
                .child(toaster())
                .into_element()
        },
        640,
        480,
        1.0,
    )?;
    s.settle()?;
    s.press(NamedKey::Tab, Modifiers::default());
    s.settle()?;
    let trigger = s.read(gui::focus::focused);
    assert!(trigger.is_some());
    s.press(NamedKey::ArrowDown, Modifiers::default());
    s.settle()?;
    s.locate("Publish")?;
    s.press(NamedKey::Enter, Modifiers::default());
    s.settle()?;
    s.locate("Publish changes?")?;
    s.click_text("Confirm")?;
    s.settle()?;
    s.locate("Published")?;
    assert_eq!(s.read(gui::focus::focused), trigger);
    Ok(())
}

#[test]
fn command_k_opens_the_palette_and_enter_runs_the_action() -> Result<(), gui::ScenarioError> {
    let open = Signal::new(false);
    let selected = Signal::new(None);
    let mut s = Scenario::measuring(
        move || {
            div()
                .on_window_key(move |key| {
                    let shortcut = key.modifiers.command
                        && matches!(&key.key, gui::Key::Character(c) if c.eq_ignore_ascii_case("k"));
                    if shortcut {
                        open.set(true);
                    }
                    shortcut
                })
                .child(
                    dialog("Command palette", |panel| {
                        panel.description("Choose an action.").child(
                            command().child(command_input("Find a command")).child(
                                command_list(
                                    vec![CommandSection::group(Some("Actions"), [CommandItem::new("Publish")])],
                                    |item, row| row.child(item.value.clone()),
                                )
                                .on_select(move |item: CommandItem| {
                                    selected.set(Some(item.value));
                                    open.set(false);
                                }),
                            ),
                        )
                    })
                    .open(open),
                )
                .into_element()
        },
        640,
        480,
        1.0,
    )?;
    s.settle()?;
    assert!(s.locate("Command palette").is_err());
    s.shortcut('k', Modifiers::default().command(true));
    s.settle()?;
    s.locate("Publish")?;
    s.press(NamedKey::Enter, Modifiers::default());
    s.settle()?;
    assert_eq!(selected.get_untracked().as_deref(), Some("Publish"));
    assert!(!open.get_untracked());
    Ok(())
}

/// Closing the navigation menu plays the viewport's exit (zoom out, 100ms)
/// with the panel kept in it, unfaded, as Radix keeps the last content
/// mounted while the viewport animates out and gives it no motion when the
/// menu closes (navigation-menu.tsx:1144, :1004). The panel's own fade is
/// for moving between panels (D486).
#[test]
fn closing_the_navigation_menu_plays_the_viewport_exit_only() -> Result<(), gui::ScenarioError> {
    use shadcn::{
        navigation_menu, navigation_menu_content, navigation_menu_item, navigation_menu_list, navigation_menu_trigger,
    };
    use std::time::Duration;
    let value = Signal::new(Some("one".to_owned()));
    let mut s = Scenario::measuring(
        move || {
            navigation_menu()
                .model(value)
                .child(
                    navigation_menu_list().child(
                        navigation_menu_item("one")
                            .child(navigation_menu_trigger("One"))
                            .child(navigation_menu_content().child(gui::text("Panel one"))),
                    ),
                )
                .into_element()
        },
        800,
        600,
        1.0,
    )?;
    s.play_motion();
    s.settle()?;
    s.wait(Duration::from_millis(600));
    s.settle()?;
    s.locate("Panel one")?;
    s.act("close", || value.set(None));
    s.settle()?;
    let moving = |s: &Scenario, name| s.last().walk().any(|n| n.name == Some(name) && n.moving.is_some());
    assert!(moving(&s, "navigation-menu-viewport"), "the viewport zooms out");
    assert!(
        !moving(&s, "navigation-menu-content"),
        "the panel fades as the menu closes"
    );
    s.wait(Duration::from_millis(90));
    s.settle()?;
    s.locate("Panel one")?;
    s.wait(Duration::from_millis(20));
    s.settle()?;
    s.settle()?;
    assert!(s.locate("Panel one").is_err(), "the menu outlived its viewport's exit");
    Ok(())
}
