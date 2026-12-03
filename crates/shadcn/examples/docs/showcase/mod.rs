//! Worked examples shared by the component pages and the headless walkthrough.
use gui::prelude::*;
use gui::{Div, Element, div, text};

pub mod dashboard;
pub mod data;
pub mod form;
pub mod workplace;

type WorkedExample = (&'static str, fn() -> Element);

pub fn example(page: &str) -> Option<WorkedExample> {
    Some(match page {
        "table" => ("Customer directory", || data::body(data::ROWS)),
        "form" => ("Member profile", form::body),
        "tabs" => ("Revenue dashboard", dashboard::body),
        "input-group" => ("Inbox triage", workplace::inbox),
        "chat" => ("Streaming summary", workplace::assistant),
        "chart" => ("Telemetry explorer", workplace::analytics),
        "input-otp" => ("Device pairing", workplace::settings),
        "carousel" => ("Launch plan", workplace::onboarding),
        _ => return None,
    })
}

/// A page's frame: its title over `content`, filling the page area and
/// scrolling when taller.
pub fn frame(title: &str, description: &str, content: impl IntoElement) -> Div {
    let t = shadcn::use_theme();
    div()
        .named("showcase")
        .width(pct(100.0))
        .height(pct(100.0))
        .overflow_y(Overflow::Scroll)
        .overflow_x(Overflow::Hidden)
        .padding(24.0)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(16.0)
        .child(
            div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(4.0)
                .child(
                    text(title)
                        .text_size(24.0)
                        .line_height(32.0)
                        .font_weight(600)
                        .tracking(-0.025),
                )
                .child(text(description).text_color(move || t.colors().muted_foreground)),
        )
        .child(content)
}
