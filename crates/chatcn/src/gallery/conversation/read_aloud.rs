//! Read aloud: the button that becomes a player, a synthesizer that prepares the audio, and the player's states.

use std::time::Duration;

use gui::clock;
use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div};

use super::stack;
use crate::conversation::{
    ReadAloudPlayerProps, ReadAloudStatus, message_actions, read_aloud, read_aloud_player, read_aloud_text,
};
use crate::gallery::{example, page_frame};
use crate::theme::use_chatcn;

const TEXT: &str = "Bloom the coffee with twice its weight in water. Wait thirty seconds. Then pour in slow circles \
until the scale reads two hundred and fifty grams. The whole brew should take about three minutes.";

fn row(label: &'static str, player: impl IntoElement) -> gui::Div {
    let c = use_chatcn();
    div()
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::End)
        .gap(12.0)
        .width(520.0)
        .child(
            gui::text(label)
                .flex_grow(1.0)
                .text_size(13.0)
                .text_color(move || c.get().fg_muted),
        )
        .child(player)
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let sentence: Signal<Option<usize>> = Signal::new(None);
        let demo = stack(8.0)
            .width(560.0)
            .child(
                read_aloud_text(TEXT.to_owned(), move || sentence.get())
                    .text_size(15.0)
                    .line_height(LineHeight::Px(24.0)),
            )
            .child(
                message_actions().visible(true).child(
                    read_aloud(TEXT.to_owned())
                        .duration(14.0)
                        .on_sentence_change(move |s| sentence.set(s)),
                ),
            );
        let synth = stack(8.0)
            .width(560.0)
            .child(read_aloud(TEXT.to_owned()).on_synthesize(|job| {
                // A stand-in voice: silent audio after 1.2 s.
                let _t = clock::after(Duration::from_millis(1_200), move || job.resolve(12.0, Vec::new()));
            }));
        let states = stack(12.0)
            .child(row("Idle", read_aloud_player(ReadAloudPlayerProps::default())))
            .child(row(
                "Preparing audio",
                read_aloud_player(ReadAloudPlayerProps::default().status(ReadAloudStatus::Preparing)),
            ))
            .child(row(
                "Playing",
                read_aloud_player(
                    ReadAloudPlayerProps::default()
                        .status(ReadAloudStatus::Playing)
                        .progress(0.35)
                        .elapsed(12.0)
                        .rate(1.25),
                ),
            ))
            .child(row(
                "Paused, known length",
                read_aloud_player(
                    ReadAloudPlayerProps::default()
                        .status(ReadAloudStatus::Paused)
                        .progress(0.62)
                        .elapsed(40.0)
                        .duration(Some(64.0))
                        .rate(2.0),
                ),
            ))
            .child(row(
                "Failed",
                read_aloud_player(
                    ReadAloudPlayerProps::default()
                        .status(ReadAloudStatus::Failed)
                        .error("Speech service timed out. Retry in a moment.".to_owned())
                        .on_retry(|| {}),
                ),
            ))
            .child(row(
                "No speech engine",
                read_aloud_player(
                    ReadAloudPlayerProps::default()
                        .unavailable(Some("No speech engine here. Pass audio or a synthesizer.".to_owned())),
                ),
            ));
        page_frame(
            "Read aloud",
            "Read a message aloud: the button becomes a compact player, and the sentence being read is marked.",
            [
                example("Read aloud", demo),
                example("Your own speech", synth),
                example("Player states", states),
            ],
        )
    })
    .into_element()
}

/// Start reading and let a few sentences pass.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("idle")?;
    crate::gallery::click_named(s, "read-aloud-button")?;
    s.wait(Duration::from_millis(4_000));
    s.frame("reading")?;
    Ok(())
}
