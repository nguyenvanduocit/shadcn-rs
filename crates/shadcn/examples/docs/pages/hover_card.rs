use std::time::Duration;

use gui::prelude::*;
use gui::{ScenarioError, text};
use shadcn::{ButtonSize, ButtonVariant, button, hover_card, use_theme};

use crate::{Render, Shot, demo, page};

pub fn render() -> Render {
    let t = use_theme();
    page(
        "Hover Card",
        demo(
            "HoverCardDemo.vue",
            hover_card(
                button(ButtonVariant::Link, ButtonSize::Default).child("Hover Here"),
                |panel| {
                    panel
                        .width(256.0)
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .gap(2.0)
                        .child(text("@nextjs").font_weight(600))
                        .child("The React Framework – created and maintained by @vercel.")
                        .child(
                            text("Joined December 2021")
                                .margin_top(4.0)
                                .text_size(12.0)
                                .line_height(16.0)
                                .text_color(move || t.color(shadcn::theme::ColorRole::MutedForeground)),
                        )
                },
            )
            .open_delay(Duration::from_millis(10))
            .close_delay(Duration::from_millis(100)),
        ),
    )
}

/// Let a hover delay pass, running the timers it started.
fn wait(s: &mut Shot, ms: u64) {
    s.wait(Duration::from_millis(ms));
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    let (x, y) = s.locate("Hover Here")?;
    s.hover(x, y);
    wait(s, 5);
    s.frame("hovered 5ms, still closed")?;
    wait(s, 10);
    s.frame("open after 10ms")?;
    s.hover(x, y + 60.0);
    s.settle()?;
    wait(s, 400);
    s.frame("pointer on card keeps it open")?;
    s.hover(800.0, 500.0);
    wait(s, 110);
    s.frame("closed after leaving")?;
    Ok(())
}
