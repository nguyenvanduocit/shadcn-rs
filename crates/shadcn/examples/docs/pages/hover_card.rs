use std::time::Duration;

use gui::prelude::*;
use gui::{Icon, ScenarioError, column, icon, row, text};
use shadcn::{ButtonSize, ButtonVariant, avatar, button, hover_card, use_theme};

use crate::{Render, Shot, demo, page, photo};

pub fn render() -> Render {
    let vercel = photo("vercel");
    Box::new(move || {
        let t = use_theme();
        page(
            "Hover Card",
            demo(
                "HoverCardDemo.vue",
                hover_card(
                    button(ButtonVariant::Link, ButtonSize::Default).child("@nuxt"),
                    |panel| {
                        panel.width(320.0).child(
                            row(|card| {
                                card.hug(avatar(|a| {
                                    a.image(vercel.as_ref());
                                    a.fallback("VC");
                                }));
                                card.fill(
                                    1.0,
                                    column(|body| {
                                        body.hug(text("@nuxt").text_size(14.0).line_height(20.0).font_weight(600));
                                        body.hug(
                                            text("The Vue Framework – The Progressive Web Framework.")
                                                .text_size(14.0)
                                                .line_height(20.0),
                                        );
                                        body.hug(
                                            row(|footer| {
                                                footer.hug(icon(Icon::CalendarDays).opacity(0.7));
                                                footer.hug(
                                                    text("Joined December 2021")
                                                        .text_size(12.0)
                                                        .line_height(16.0)
                                                        .text_color(move || {
                                                            t.color(shadcn::theme::ColorRole::MutedForeground)
                                                        }),
                                                );
                                            })
                                            .align_items(Align::Center)
                                            .gap(8.0)
                                            .padding_top(8.0),
                                        );
                                    })
                                    .gap(4.0),
                                );
                            })
                            .gap(16.0),
                        )
                    },
                ),
            ),
        )
    })
}

/// Let a hover delay pass, running the timers it started.
fn wait(s: &mut Shot, ms: u64) {
    s.wait(Duration::from_millis(ms));
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    let (x, y) = s.locate("@nuxt")?;
    s.hover(x, y);
    wait(s, 100);
    s.frame("hovered 100ms, still closed")?;
    wait(s, 650);
    s.frame("open after 700ms")?;
    s.hover(x, y + 60.0);
    s.settle()?;
    wait(s, 400);
    s.frame("pointer on card keeps it open")?;
    s.hover(800.0, 500.0);
    wait(s, 350);
    s.frame("closed 300ms after leaving")?;
    Ok(())
}
