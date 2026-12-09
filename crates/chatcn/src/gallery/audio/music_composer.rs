//! Music composer example.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::audio::{AudioStatus, MusicComposerProps, music_composer};
use crate::gallery::{example, page_frame};

fn preview() -> Element {
    music_composer(
        MusicComposerProps::default()
            .value(gui::Bind::default_value("A quiet harbor at dusk".into()))
            .genres(vec!["Jazz".into(), "Ambient".into()])
            .moods(vec!["Warm".into(), "Reflective".into()])
            .on_compose(|_| {}),
    )
}

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Music composer",
        "Describe a song and choose its musical parameters.",
        [
            example("Music composer", preview()),
            example(
                "Composing",
                music_composer(
                    MusicComposerProps::default()
                        .status(AudioStatus::Generating)
                        .on_stop(|()| {}),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "music-composer-tempo")?;
    s.frame("interaction").map(|_| ())
}
