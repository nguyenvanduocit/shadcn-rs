//! Pronunciation dictionary example.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::audio::{PronunciationDictionaryProps, PronunciationKind, PronunciationRule, pronunciation_dictionary};
use crate::gallery::{example, page_frame};

fn preview() -> Element {
    pronunciation_dictionary(PronunciationDictionaryProps::default().rules(vec![PronunciationRule {
        id: "harbor".into(),
        word: "harbour".into(),
        kind: PronunciationKind::Phoneme,
        value: "hɑːbə".into(),
    }]))
}

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Pronunciation dictionary",
        "Edit and audition pronunciation rules.",
        [
            example("Pronunciation dictionary", preview()),
            example(
                "Playback failure",
                pronunciation_dictionary(
                    PronunciationDictionaryProps::default()
                        .error(Some("Voice unavailable. Check the playback connection.".into())),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready").map(|_| ())
}
