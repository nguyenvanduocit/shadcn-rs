use gui::prelude::*;
use gui::{Modifiers, NamedKey, ScenarioError, Signal, div, text_bound};
use shadcn::{
    MenuItem, context_menu, context_menu_checkbox_item, context_menu_content, context_menu_group, context_menu_item,
    context_menu_label, context_menu_radio_group, context_menu_radio_item, context_menu_separator,
    context_menu_shortcut, context_menu_sub, context_menu_sub_content, context_menu_sub_trigger, context_menu_trigger,
};

use crate::{Render, Shot, demo, page};

pub fn render() -> Render {
    let last = Signal::labeled("last action", String::from("nothing yet"));
    let bookmarks = Signal::labeled("show bookmarks", true);
    let full_urls = Signal::labeled("show full urls", false);
    let person = Signal::labeled("person", String::from("pedro"));
    let t = shadcn::use_theme();
    let act = |name: &'static str| move |_| last.set(name.to_owned());
    let item = |name: &'static str, opts: MenuItem| context_menu_item(name, opts).on_select(act(name)).child(name);
    let submenu = context_menu_sub()
        .child(context_menu_sub_trigger("More Tools", MenuItem::default()))
        .child(
            context_menu_sub_content()
                .width(176.0)
                .child(
                    context_menu_group()
                        .child(item("Save Page...", MenuItem::default()))
                        .child(item("Create Shortcut...", MenuItem::default()))
                        .child(item("Name Window...", MenuItem::default())),
                )
                .child(context_menu_separator())
                .child(context_menu_group().child(item("Developer Tools", MenuItem::default())))
                .child(context_menu_separator())
                .child(context_menu_group().child(item("Delete", MenuItem::DESTRUCTIVE))),
        );
    let content = context_menu_content()
        .width(192.0)
        .child(
            context_menu_group()
                .child(item("Back", MenuItem::default()).child(context_menu_shortcut("⌘[")))
                .child(item("Forward", MenuItem::DISABLED).child(context_menu_shortcut("⌘]")))
                .child(item("Reload", MenuItem::default()).child(context_menu_shortcut("⌘R")))
                .child(submenu),
        )
        .child(context_menu_separator())
        .child(
            context_menu_group()
                .child(context_menu_checkbox_item("Show Bookmarks", false).model(bookmarks))
                .child(context_menu_checkbox_item("Show Full URLs", false).model(full_urls)),
        )
        .child(context_menu_separator())
        .child(
            context_menu_group().child(
                context_menu_radio_group()
                    .model(person)
                    .child(context_menu_label("People", false))
                    .child(context_menu_radio_item("Pedro Duarte", "pedro", false))
                    .child(context_menu_radio_item("Colm Tuite", "colm", false)),
            ),
        );

    let area = div()
        .display(Display::Flex)
        .aspect_ratio(16.0 / 9.0)
        .width(pct(100.0))
        .max_width(320.0)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .radius(14.0)
        // `border-dashed`: gui strokes borders solid only.
        .border(1.0)
        .border_color(move || t.color(shadcn::theme::ColorRole::Border))
        .text_size(14.0)
        .line_height(20.0)
        .child("Right click here");
    page(
        "Context Menu",
        gui::column(|lay| {
            lay.hug(demo(
                "ContextMenuDemo.vue",
                context_menu()
                    .width(pct(100.0))
                    .max_width(320.0)
                    .child(context_menu_trigger(area))
                    .child(content),
            ));
            lay.hug(
                text_bound(move || {
                    format!(
                        "Last action: {}. Bookmarks: {}. Person: {}.",
                        last.get(),
                        bookmarks.get(),
                        person.get()
                    )
                })
                .text_size(14.0)
                .line_height(20.0)
                .text_color(move || t.color(shadcn::theme::ColorRole::MutedForeground)),
            );
        })
        .gap(24.0),
    )
}

fn key(s: &mut Shot, k: NamedKey) {
    s.press(k, Modifiers::default());
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    let (ax, ay) = s.locate("Right click here")?;
    s.secondary_click(ax - 100.0, ay - 40.0);
    s.frame("open at pointer")?;
    let (x, y) = s.locate("Reload")?;
    s.hover(x, y);
    s.frame("hover reload")?;
    key(s, NamedKey::ArrowDown);
    key(s, NamedKey::ArrowRight);
    s.frame("submenu by keyboard")?;
    key(s, NamedKey::End);
    s.frame("destructive highlighted")?;
    key(s, NamedKey::Escape);
    s.frame("escape closes")?;
    s.secondary_click(ax + 60.0, ay + 20.0);
    s.settle()?;
    s.click_text("Show Full URLs")?;
    s.settle()?;
    s.secondary_click(ax + 60.0, ay + 20.0);
    s.settle()?;
    s.click_text("Colm Tuite")?;
    s.settle()?;
    s.secondary_click(ax + 60.0, ay + 20.0);
    s.settle()?;
    let (hx, hy) = s.locate("Colm Tuite")?;
    s.hover(hx, hy);
    s.frame("checkbox and radio picked")?;
    s.click(ax - 120.0, ay + 60.0);
    s.frame("left click in the area closes")?;
    Ok(())
}
