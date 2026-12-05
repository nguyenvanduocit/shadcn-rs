//! Copilot drawer: closed, open with starters, one part left out, floating over the page, and a failed answer.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div, text};

use super::stack;
use crate::chat_layouts::{CopilotContextItem, CopilotMode, copilot_drawer, copilot_drawer_trigger, copilot_target};
use crate::contract::{ChatcnMessage, ChatcnPart, Role};
use crate::gallery::{example, page_frame};
use crate::stream::StreamStatus;
use crate::theme::use_chatcn;

fn say(id: &str, role: Role, text: &str) -> ChatcnMessage {
    ChatcnMessage::new(id, role).part(ChatcnPart::text(text))
}

fn items() -> Vec<CopilotContextItem> {
    vec![
        CopilotContextItem::new("summary", "RTM-4471")
            .kind("page")
            .target("summary"),
        CopilotContextItem::new("charges", "Charges")
            .detail("3 lines")
            .target("charges"),
    ]
}

/// The shipment page the copilot sits beside.
fn shipment() -> gui::Div {
    let c = use_chatcn();
    let line = move |a: &'static str, b: &'static str| {
        div()
            .display(Display::Flex)
            .justify_content(Justify::Between)
            .padding_y(6.0)
            .border_bottom(1.0)
            .border_color(move || c.get().border)
            .text_size(12.0)
            .child(text(a))
            .child(text(b).tabular_nums(true))
    };
    stack(12.0)
        .padding(16.0)
        .text_color(move || c.get().fg)
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .child(text("RTM-4471").text_size(16.0).font_weight(600).flex_grow(1.0))
                .child(copilot_drawer_trigger()),
        )
        .child(copilot_target(
            "summary",
            stack(2.0)
                .child(text("Rotterdam to Gda\u{144}sk").text_size(13.0))
                .child(
                    text("Held at customs: commercial invoice incomplete")
                        .text_size(12.0)
                        .text_color(move || c.get().fg_muted),
                ),
        ))
        .child(copilot_target(
            "charges",
            stack(0.0)
                .child(line("Ocean freight", "\u{20ac}1,840.00"))
                .child(line("Terminal handling", "\u{20ac}215.00"))
                .child(line("Customs storage", "\u{20ac}96.00")),
        ))
}

fn demo(open: bool, mode: CopilotMode, out: &[&str], status: StreamStatus, error: Option<&str>) -> gui::Div {
    let c = use_chatcn();
    let messages = if status == StreamStatus::Error {
        vec![say("u1", Role::User, "Why is this shipment held?")]
    } else if !out.is_empty() {
        vec![
            say("u1", Role::User, "Why is this shipment held?"),
            say(
                "a1",
                Role::Assistant,
                "Customs in Gda\u{144}sk need a complete commercial invoice: the HS codes are missing for two lines.",
            ),
        ]
    } else {
        Vec::new()
    };
    let error = error.map(str::to_owned);
    stack(0.0)
        .height(420.0)
        .border(1.0)
        .border_color(move || c.get().border)
        .radius(12.0)
        .overflow(Overflow::Hidden)
        .child(
            copilot_drawer(shipment)
                .context(items())
                .default_excluded(out.iter().map(|s| (*s).to_owned()).collect())
                .default_open(open)
                .default_mode(mode)
                .storage_key(None)
                // Many drawers share this page: none takes the window's shortcut.
                .hotkey(None)
                .messages(messages)
                .status(status)
                .error(error)
                .on_retry(|| {})
                .suggestions(vec![
                    "Why is this shipment held?".to_owned(),
                    "Which charges can be disputed?".to_owned(),
                ])
                .on_send(|_, _| {}),
        )
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        page_frame(
            "Copilot drawer",
            "An in-app copilot beside the page: it shows what it reads as chips, rings each part on the page, lets \
             you leave parts out, and docks or floats.",
            [
                example("Closed", demo(false, CopilotMode::Push, &[], StreamStatus::Ready, None)),
                example(
                    "Open with starters",
                    demo(true, CopilotMode::Push, &[], StreamStatus::Ready, None),
                ),
                example(
                    "One part left out",
                    demo(true, CopilotMode::Push, &["charges"], StreamStatus::Ready, None),
                ),
                example(
                    "Floating over the page",
                    demo(true, CopilotMode::Overlay, &["charges"], StreamStatus::Ready, None),
                ),
                example(
                    "A failed answer",
                    demo(
                        true,
                        CopilotMode::Push,
                        &[],
                        StreamStatus::Error,
                        Some("The copilot could not read this page."),
                    ),
                ),
            ],
        )
    })
    .into_element()
}

/// The states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    s.wait(Duration::from_millis(400));
    s.frame("settled")?;
    Ok(())
}
