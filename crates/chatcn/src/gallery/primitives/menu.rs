//! Menu: actions with shortcuts, a checkbox row and a destructive row, on the chatcn surface.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, NamedKey, Scenario, ScenarioError, Signal, div};
use shadcn::{ButtonSize, ButtonVariant, MenuItem, button};

use crate::gallery::{click_named, example, page_frame};
use crate::primitives::menu::{
    menu, menu_checkbox_item, menu_content, menu_item, menu_label, menu_separator, menu_shortcut, menu_trigger,
};
use crate::theme::use_chatcn;

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let last = Signal::labeled("menu last action", String::from("Nothing chosen yet"));
        let wrap = Signal::labeled("menu wrap lines", true);
        let item = move |name: &'static str, keys: &'static str| {
            menu_item(name, MenuItem::default())
                .on_select(move |_| last.set(name.to_owned()))
                .child(name)
                .child(menu_shortcut(keys))
        };
        let actions = menu()
            .child(menu_trigger(
                button(ButtonVariant::Outline, ButtonSize::Default)
                    .named("menu-trigger")
                    .child("Message actions"),
            ))
            .child(
                menu_content()
                    .child(menu_label("Message"))
                    .child(item("Copy", "⌘C"))
                    .child(item("Edit", "E"))
                    .child(item("Regenerate", "R"))
                    .child(menu_separator())
                    .child(menu_checkbox_item("Wrap long lines", false).model(wrap))
                    .child(menu_separator())
                    .child(
                        menu_item("Delete", MenuItem::default())
                            .on_select(move |_| last.set("Delete".to_owned()))
                            .text_color(move || c.get().status.red.fg)
                            .child("Delete"),
                    ),
            );
        let preview = div()
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(16.0)
            .child(actions)
            .child(
                gui::text_bound(move || last.get())
                    .named("menu-last")
                    .text_size(13.0)
                    .text_color(move || c.get().fg_muted),
            );
        page_frame(
            "Menu",
            "A list of actions under a trigger: arrows move, typing jumps, Escape returns to the trigger.",
            [example("Actions", preview)],
        )
    })
    .into_element()
}

/// Closed, open, an item picked.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("closed")?;
    click_named(s, "menu-trigger")?;
    s.wait(std::time::Duration::from_millis(300));
    s.frame("open")?;
    s.press(NamedKey::ArrowDown, gui::Modifiers::default());
    s.settle()?;
    s.frame("highlighted")?;
    s.click_text("Regenerate")?;
    s.wait(std::time::Duration::from_millis(300));
    s.frame("picked")?;
    Ok(())
}
