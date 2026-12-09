//! Speech settings example.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::audio::{SpeechSettingKey, SpeechSettingsProps, SpeechValues, speech_settings};
use crate::gallery::{example, page_frame};

fn preview() -> Element {
    speech_settings(
        SpeechSettingsProps::default().value(gui::Bind::default_value(SpeechValues {
            style: 0.85,
            stability: 0.25,
            ..SpeechValues::default()
        })),
    )
}

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Speech settings",
        "Tune how a voice delivers its lines.",
        [
            example("Speech settings", preview()),
            example(
                "Compact and disabled",
                speech_settings(
                    SpeechSettingsProps::default()
                        .compact(true)
                        .disabled(true)
                        .fields(vec![SpeechSettingKey::Speed, SpeechSettingKey::Style]),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the example.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "speech-settings-reset")?;
    s.frame("interaction").map(|_| ())
}
