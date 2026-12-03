//! Pill composer: a trip planner where the thread gets the room (the pill opens, sends and folds back while the
//! reply streams), then closed, a kept draft, open, streaming with Stop in the pill, grown from the top, disabled.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div, text_bound};

use crate::composer::{PillAnchor, PillComposerProps, PromptInputProps, SendStatus, pill_composer};
use crate::gallery::{example, page_frame};
use crate::stream::{ChatcnStream, script as run};
use crate::theme::use_chatcn;

fn trip() -> PromptInputProps {
    PromptInputProps::default().placeholder("Ask about this trip\u{2026}")
}

/// A box `h` high with the pill at its foot (or head).
fn slot(h: f32, top: bool, child: impl IntoElement) -> gui::Div {
    div()
        .width(520.0)
        .height(h)
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .justify_content(if top { Justify::Start } else { Justify::End })
        .child(child)
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let c = use_chatcn();
        let reply = run()
            .user("Swap day 3 for the Hakone loop")
            .wait(Duration::from_millis(300))
            .assistant()
            .text("Done: day 3 is now the Hakone loop, with the ropeway in the morning and the onsen after.")
            .build();
        let stream = ChatcnStream::new(reply);
        let thread = text_bound(move || {
            if stream.status() == crate::stream::StreamStatus::Ready {
                "Kyoto, 5 days. Day 3: Nara and the deer park.".to_owned()
            } else {
                "Swapping day 3 for the Hakone loop\u{2026}".to_owned()
            }
        })
        .text_size(14.0)
        .text_color(move || c.get().fg_muted);
        let demo = div()
            .width(520.0)
            .height(260.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .justify_content(Justify::End)
            .gap(160.0)
            .child(thread)
            .child(pill_composer(
                PillComposerProps::default().input(
                    trip()
                        .status(move || SendStatus::from(stream.status()))
                        .on_submit(move |_| stream.start())
                        .on_stop(move || stream.stop()),
                ),
            ));
        let states = div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(24.0)
            .child(slot(
                44.0,
                false,
                pill_composer(PillComposerProps::default().input(trip())),
            ))
            .child(slot(
                44.0,
                false,
                pill_composer(PillComposerProps::default().input(trip()))
                    .default_value("Find a ryokan near the station"),
            ))
            .child(slot(
                170.0,
                false,
                pill_composer(PillComposerProps::default().input(trip()))
                    .default_value("Add a day trip to Nara")
                    .default_open(true),
            ))
            .child(slot(
                44.0,
                false,
                pill_composer(PillComposerProps::default().input(trip().status(SendStatus::Streaming))),
            ))
            .child(slot(
                170.0,
                true,
                pill_composer(PillComposerProps::default().input(trip()).anchor(PillAnchor::Top)).default_open(true),
            ))
            .child(slot(
                44.0,
                false,
                pill_composer(PillComposerProps::default().input(trip().disabled(true))),
            ));
        page_frame(
            "Pill composer",
            "A compact pill that opens into the full composer and folds back with the draft kept.",
            [example("A trip planner", demo), example("States", states)],
        )
    })
    .into_element()
}

/// Open the pill, type, send (it folds while the reply streams).
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "pill-composer-pill")?;
    s.frame("open")?;
    s.type_text("Swap day 3 for the Hakone loop");
    s.settle()?;
    s.press(gui::NamedKey::Enter, gui::Modifiers::default());
    s.settle()?;
    s.wait(Duration::from_millis(500));
    s.frame("streaming")?;
    Ok(())
}
