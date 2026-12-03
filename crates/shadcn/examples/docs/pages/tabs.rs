use gui::prelude::*;
use gui::{Bind, Modifiers, NamedKey, ScenarioError};
use shadcn::tabs;

use crate::{Render, Shot, demo, page};

pub fn render() -> Render {
    const PANELS: [(&str, &str, &str, &str); 4] = [
        (
            "overview",
            "Overview",
            "View your key metrics and recent project activity. Track progress across all your active projects.",
            "You have 12 active projects and 3 pending tasks.",
        ),
        (
            "analytics",
            "Analytics",
            "Track performance and user engagement metrics. Monitor trends and identify growth opportunities.",
            "Page views are up 25% compared to last month.",
        ),
        (
            "reports",
            "Reports",
            "Generate and download your detailed reports. Export data in multiple formats for analysis.",
            "You have 5 reports ready and available to export.",
        ),
        (
            "settings",
            "Settings",
            "Manage your account preferences and options. Customize your experience to fit your needs.",
            "Configure notifications, security, and themes.",
        ),
    ];
    page(
        "Tabs",
        demo(
            "TabsDemo.vue",
            tabs(Bind::default_value("overview"), |cx| {
                let mut parts = vec![cx.list(|l| PANELS.map(|(key, title, _, _)| l.trigger(key, title)).into())];
                parts.extend(PANELS.map(|(key, title, description, body)| {
                    cx.content(key)
                        .child(shadcn::card(|card| {
                            card.header(|header| header.title(title).description(description))
                                .content(|content| {
                                    content
                                        .text_size(14.0)
                                        .line_height(20.0)
                                        .text_color(crate::palette_color(shadcn::theme::ColorRole::MutedForeground))
                                        .child(body)
                                })
                        }))
                        .finish()
                }));
                parts
            })
            .width(400.0),
        ),
    )
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("overview")?;
    s.click_text("Analytics")?;
    s.frame("clicked analytics")?;
    s.press(NamedKey::ArrowRight, Modifiers::default());
    s.frame("arrow right selects reports")?;
    s.press(NamedKey::End, Modifiers::default());
    s.frame("end selects settings")?;
    Ok(())
}
