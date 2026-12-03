use gui::prelude::*;
use gui::{Icon, Modifiers, NamedKey, ScenarioError, div, icon};
use shadcn::{ToggleSize, ToggleVariant, toggle};

use crate::{Render, Shot, demo, page};

/// The centre of the `nth` node named `name` in the last frame.
fn spot(s: &Shot, name: &str, nth: usize) -> Result<(f32, f32), ScenarioError> {
    s.last()
        .nodes
        .iter()
        .filter(|n| n.name == Some(name))
        .nth(nth)
        .map(|n| n.bounds(gui::inspect::OUTSIDE))
        .map(|b| (b.x + b.width / 2.0, b.y + b.height / 2.0))
        .ok_or_else(|| ScenarioError::TextNotFound(format!("{name} #{nth}")))
}

pub fn render() -> Render {
    // Lucide Bookmark, ISC. The filled state follows the pressed control.
    const OUTLINE: &str = r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"><path d="m19 21-7-4-7 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v16z"/></svg>"#;
    const FILLED: &str = r#"<svg viewBox="0 0 24 24" fill="currentColor" stroke="currentColor" stroke-width="2" stroke-linejoin="round"><path d="m19 21-7-4-7 4V5a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v16z"/></svg>"#;
    static BOOKMARK: gui::SvgIcon = gui::SvgIcon::new("lucide/bookmark", OUTLINE);
    static FILLED_BOOKMARK: gui::SvgIcon = gui::SvgIcon::new("lucide/bookmark-filled", FILLED);
    let saved = gui::Signal::new(false);
    let group = || {
        div()
            .display(Display::Flex)
            .flex_wrap(true)
            .align_items(Align::Center)
            .gap(8.0)
    };
    page(
        "Toggle",
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(24.0)
            .child(demo(
                "ToggleDemo.vue",
                toggle(ToggleVariant::Outline, ToggleSize::Sm)
                    .model(saved)
                    .child(gui::component::dynamic_view(
                        move || saved.get(),
                        |on| icon(Icon::Svg(if *on { &FILLED_BOOKMARK } else { &BOOKMARK })),
                    ))
                    .child("Bookmark"),
            ))
            .child(demo(
                "ToggleOutlineDemo.vue",
                group().children([(Icon::Italic, "Italic"), (Icon::Bold, "Bold")].map(|(glyph, title)| {
                    toggle(ToggleVariant::Outline, ToggleSize::Default)
                        .child(icon(glyph))
                        .child(title)
                })),
            ))
            .child(demo(
                "ToggleDisabledDemo.vue",
                group().children(
                    [ToggleVariant::Default, ToggleVariant::Outline]
                        .map(|variant| toggle(variant, ToggleSize::Default).disabled(true).child("Disabled")),
                ),
            ))
            .child(demo(
                "ToggleSmallDemo.vue",
                toggle(ToggleVariant::Default, ToggleSize::Sm).child(icon(Icon::Italic)),
            ))
            .child(demo(
                "ToggleLargeDemo.vue",
                toggle(ToggleVariant::Default, ToggleSize::Lg).child(icon(Icon::Italic)),
            ))
            .child(demo(
                "ToggleTextDemo.vue",
                toggle(ToggleVariant::Default, ToggleSize::Default)
                    .child(icon(Icon::Italic))
                    .child("Italic"),
            )),
    )
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    let (x, y) = spot(s, "toggle", 0)?;
    s.hover(x, y);
    s.frame("hover default")?;
    s.click(x, y);
    s.frame("pressed default")?;
    let (x, y) = spot(s, "toggle", 1)?;
    s.hover(x, y);
    s.frame("hover outline")?;
    s.click(x, y);
    s.hover(0.0, 0.0);
    s.frame("pressed outline")?;
    let (x, y) = spot(s, "toggle", 3)?;
    s.click(x, y);
    s.frame("disabled ignores click")?;
    s.click(0.0, 0.0);
    s.press(NamedKey::Tab, Modifiers::default());
    s.frame("tab focus")?;
    s.press(NamedKey::Tab, Modifiers::default());
    s.press(NamedKey::Tab, Modifiers::default());
    s.press(NamedKey::Space, Modifiers::default());
    s.frame("space presses small")?;
    let (x, y) = spot(s, "toggle", 7)?;
    s.click(x, y);
    s.frame("text toggle pressed")?;
    Ok(())
}
