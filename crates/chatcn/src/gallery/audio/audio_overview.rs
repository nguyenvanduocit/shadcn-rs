//! Audio overview example.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::audio::{
    AudioOverviewProps, AudioOverviewStatus, OverviewHost, OverviewSource, OverviewTurn, audio_overview,
};
use crate::gallery::{example, page_frame};

fn preview() -> Element {
    gui::component::once::component(|| {
        let stream = crate::stream::ChatcnStream::play(
            crate::stream::script()
                .assistant()
                .text("Here is what we found.")
                .build(),
        );
        audio_overview(move || {
            AudioOverviewProps::default()
                .hosts(vec![OverviewHost {
                    id: "ina".into(),
                    name: "Ina".into(),
                }])
                .sources(vec![OverviewSource {
                    id: "f".into(),
                    title: "Harbor report".into(),
                }])
                .turns(stream.with_messages(|messages| {
                    messages
                        .last()
                        .map(|message| OverviewTurn {
                            id: "intro".into(),
                            speaker: "ina".into(),
                            text: message.text(),
                            start: 0.0,
                            end: 5.0,
                        })
                        .into_iter()
                        .collect()
                }))
        })
    })
    .into_element()
}

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Audio overview",
        "Listen to a two-host summary and ask a follow-up question.",
        [
            example("Audio overview", preview()),
            example(
                "Writing the episode",
                audio_overview(
                    AudioOverviewProps::default()
                        .status(AudioOverviewStatus::Generating)
                        .stage(1),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.wait(std::time::Duration::from_millis(750));
    s.frame("ready")?;
    crate::gallery::click_named(s, "audio-overview-transcript")?;
    s.frame("interaction").map(|_| ())
}
