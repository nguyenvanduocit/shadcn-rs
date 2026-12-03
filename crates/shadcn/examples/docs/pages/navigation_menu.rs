use gui::prelude::*;
use gui::{Modifiers, NamedKey, ScenarioError, Signal, div, text, text_bound};
use shadcn::theme::ColorRole;
use shadcn::{
    navigation_menu, navigation_menu_content, navigation_menu_item, navigation_menu_link_as, navigation_menu_list,
    navigation_menu_trigger, navigation_menu_trigger_style, use_theme,
};

use crate::{Render, Shot, demo, motion_frames, page};

/// How long the pointer moves on a trigger before its panel opens.
const OPEN_DELAY: std::time::Duration = primitives::navigation_menu::OPEN_DELAY;

const COMPONENTS: [(&str, &str); 6] = [
    (
        "Alert Dialog",
        "A modal dialog that interrupts the user with important content and expects a response.",
    ),
    (
        "Hover Card",
        "For sighted users to preview content available behind a link.",
    ),
    (
        "Progress",
        "Displays an indicator showing the completion progress of a task, typically displayed as a progress bar.",
    ),
    ("Scroll-area", "Visually or semantically separates content."),
    (
        "Tabs",
        "A set of layered sections of content—known as tab panels—that are displayed one at a time.",
    ),
    (
        "Tooltip",
        "A popup that displays information related to an element when the element receives keyboard focus or the mouse hovers over it.",
    ),
];

pub fn render() -> Render {
    let visited = Signal::labeled("visited", String::from("nowhere yet"));
    let t = use_theme();
    let go = move |to: &'static str| move |()| visited.set(to.to_owned());
    // `NavigationMenuItem.vue`, the demo's list item.
    let list_item = move |title: &'static str, body: &'static str| {
        move |link: shadcn::navigation_menu::NavigationLink| {
            link.child(
                text(title)
                    .text_size(14.0)
                    .line_height(20.0)
                    .line_height(LineHeight::Relative(1.0))
                    .font_weight(500),
            )
            .child(
                text(body)
                    .text_color(move || t.color(ColorRole::MutedForeground))
                    .line_clamp(2)
                    .text_size(14.0)
                    .line_height(20.0)
                    .line_height(LineHeight::Relative(1.375)),
            )
        }
    };
    let home = navigation_menu_content().body(move |panel| {
        panel.group(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .width(384.0),
            [
                panel.link(
                    false,
                    go("Introduction"),
                    list_item("Introduction", "Re-usable components built with Tailwind CSS."),
                ),
                panel.link(
                    false,
                    go("Installation"),
                    list_item("Installation", "How to install dependencies and structure your app."),
                ),
                panel.link(
                    false,
                    go("Typography"),
                    list_item("Typography", "Styles for headings, paragraphs, lists...etc"),
                ),
            ],
        )
    });
    let components = navigation_menu_content().body(move |panel| {
        panel.group(
            div()
                .display(Display::Grid)
                .width(|| match gui::environment::window_size() {
                    Some((width, _)) if width >= 1024.0 => 600.0,
                    Some((width, _)) if width < 768.0 => 400.0,
                    _ => 500.0,
                })
                .gap(8.0)
                .grid_columns(Tracks::repeat(2, Track::Fr(1.0))),
            COMPONENTS.map(|(title, body)| panel.link(false, go(title), list_item(title, body))),
        )
    });
    let docs = navigation_menu_link_as(navigation_menu_trigger_style(false), false, go("Docs"));

    let entry = |value: &str, label: &str, content| {
        navigation_menu_item(value)
            .child(navigation_menu_trigger(label))
            .child(content)
    };
    let menu = navigation_menu().child(
        navigation_menu_list()
            .child(entry("home", "Getting started", home))
            .child(entry("components", "Components", components))
            .child(navigation_menu_item("docs").child(docs.child("Docs"))),
    );
    page(
        "Navigation Menu",
        gui::column(|lay| {
            lay.hug(demo("NavigationMenuDemo.vue", menu));
            lay.hug(
                text_bound(move || format!("Visited: {}.", visited.get()))
                    .text_size(14.0)
                    .line_height(20.0)
                    .text_color(move || t.color(ColorRole::MutedForeground)),
            );
        })
        .gap(24.0),
    )
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    // The pointer moving on a trigger opens it after 200 ms, and a click
    // within 300 ms of that move is ignored (reka's): it opens by the hover.
    motion_frames(s, "opening", &[0, 50, 100, 200], |s| {
        let (x, y) = s.locate("Getting started")?;
        s.hover(x, y);
        s.wait(OPEN_DELAY);
        Ok(())
    })?;
    motion_frames(s, "closing", &[0, 50, 100, 200], |s| {
        s.press(NamedKey::Escape, Modifiers::default());
        Ok(())
    })?;
    s.hover(900.0, 600.0);
    let (x, y) = s.locate("Docs")?;
    s.hover(x, y);
    s.frame("hover docs")?;
    s.click_text("Getting started")?;
    s.rest(OPEN_DELAY.saturating_mul(2))?;
    s.frame("home open")?;
    let (x, y) = s.locate("Installation")?;
    s.hover(x, y);
    s.frame("hover installation")?;
    let (x, y) = s.locate("Components")?;
    s.hover(x, y);
    s.frame("hover switches to components")?;
    s.press(NamedKey::Escape, Modifiers::default());
    s.frame("escape closes")?;
    s.click_text("Getting started")?;
    s.rest(OPEN_DELAY.saturating_mul(2))?;
    s.frame("getting started reopened")?;
    s.click(900.0, 600.0);
    s.frame("click outside closes")?;
    Ok(())
}
