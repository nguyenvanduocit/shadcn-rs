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
    s.shortcut(
        'k',
        Modifiers {
            command: true,
            ..Modifiers::default()
        },
    );
    s.settle()?;
    s.locate("Publish")?;
    s.press(NamedKey::Enter, Modifiers::default());
    s.settle()?;
    assert_eq!(selected.get_untracked().as_deref(), Some("Publish"));
    assert!(!open.get_untracked());
    Ok(())
}
