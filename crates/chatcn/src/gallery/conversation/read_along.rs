//! Read along: directions read aloud with each word lit as it is spoken, and every state.

use std::time::Duration;

use gui::component::once;
use gui::prelude::*;
use gui::{Div, Element, Scenario, ScenarioError, div};

use super::stack;
use crate::conversation::{ReadAlongStatus, read_along_text, use_message_audio};
use crate::gallery::{example, page_frame};

const RECIPE: &str = "Brown the bones in a hot oven for forty minutes, then put them in a deep pot with an onion, a \
                      carrot and two sticks of celery. Cover with cold water, bring it to a bare simmer and skim \
                      the foam. Leave it for four hours, strain it, and chill it overnight so the fat sets on top.";
const WAY: &str = "Turn left out of the station and follow the river for ten minutes. The gallery is the brick \
                   building after the second bridge.";

/// A label over its example.
fn labelled(label: &'static str, body: impl IntoElement) -> Div {
    stack(12.0)
        .width(400.0)
        .child(div().text_size(12.0).font_weight(500).opacity(0.6).child(label))
        .child(body)
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let paused = use_message_audio(9.0);
        paused.seek(3.4);
        let done = use_message_audio(9.0);
        done.seek(9.0);
        let shared = use_message_audio(9.0);
        shared.seek(6.3);
        let states = div()
            .display(Display::Flex)
            .flex_wrap(true)
            .gap(40.0)
            .child(labelled("Not started", read_along_text(WAY.to_owned(), 9.0)))
            .child(labelled(
                "Paused part way",
                read_along_text(WAY.to_owned(), 9.0).audio(paused),
            ))
            .child(labelled("Finished", read_along_text(WAY.to_owned(), 9.0).audio(done)))
            .child(labelled(
                "Preparing audio",
                read_along_text(WAY.to_owned(), 9.0).status(ReadAlongStatus::Preparing),
            ))
            .child(labelled(
                "Could not read aloud",
                read_along_text(WAY.to_owned(), 9.0)
                    .status(ReadAlongStatus::Error)
                    .on_retry(|| {}),
            ))
            .child(labelled(
                "Text only, clock shared with another player",
                read_along_text(WAY.to_owned(), 9.0).audio(shared).controls(false),
            ));
        page_frame(
            "Read along",
            "A message read aloud with each word lit as it is spoken; click a word to start there.",
            [
                example(
                    "Stock recipe",
                    div().width(560.0).child(read_along_text(RECIPE.to_owned(), 21.0)),
                ),
                example("States", states),
            ],
        )
    })
    .into_element()
}

/// The recipe read for two seconds.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "read-along-play")?;
    s.wait(Duration::from_millis(2_000));
    s.frame("reading")?;
    crate::gallery::click_named(s, "read-along-play")?;
    s.frame("paused")?;
    Ok(())
}
