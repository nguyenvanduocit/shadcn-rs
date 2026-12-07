//! A note covered by the person's own filter, with the reason and the choice. And the states.

use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, IntoElement, Scenario, ScenarioError, div, text};

use super::{grid, labelled};
use crate::gallery::{click_named, example, page_frame};
use crate::safety::{ContentGateProps, ContentGateSize, ContentGateState, content_gate};
use crate::theme::use_chatcn;

fn note() -> gui::Div {
    let c = use_chatcn();
    div()
        .padding(16.0)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(8.0)
        .text_size(13.0)
        .text_color(move || c.get().fg)
        .child(text(
            "Day 3 after the appendectomy: the incision is 6 cm, closed with 9 staples, with light redness along the edges.",
        ))
        .child(text("Clean it once a day with saline, pat dry, and keep the dressing on until day 10."))
}

/// The demo and the states.
pub fn render() -> Element {
    component(|| {
        page_frame(
            "Content gate",
            "Sensitive content gate with the reason and a choice to view, blurred until chosen.",
            [
                example(
                    "A covered note",
                    div().max_width(Length::Px(560.0)).child(
                        content_gate(
                            ContentGateProps::new("Describes a surgical wound in detail")
                                .source(Some("Flagged by the medical content check".to_owned())),
                        )
                        .child(note()),
                    ),
                ),
                example(
                    "States",
                    grid()
                        .child(labelled(
                            "Viewed",
                            content_gate(ContentGateProps::new("Describes a surgical wound in detail"))
                                .default_state(ContentGateState::Shown)
                                .child(note()),
                        ))
                        .child(labelled(
                            "Kept hidden",
                            content_gate(ContentGateProps::new("Close up of a large predator"))
                                .default_state(ContentGateState::Hidden)
                                .child(note()),
                        ))
                        .child(labelled(
                            "Small",
                            content_gate(ContentGateProps::new("Spoiler for episode 6").size(ContentGateSize::Sm))
                                .child(note()),
                        )),
                ),
            ],
        )
    })
    .into_element()
}

/// View the note.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "content-gate-view")?;
    s.wait(std::time::Duration::from_millis(400));
    s.frame("viewed")?;
    Ok(())
}
