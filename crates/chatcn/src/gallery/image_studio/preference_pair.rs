//! Preference pair gallery.

use super::sample;
use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{PreferenceImage, PreferencePairItem, PreferencePairProps, preference_pair};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the preference pair example.
pub fn render() -> Element {
    page_frame(
        "Preference pair",
        "Choose or skip a pair and undo your choice.",
        [example(
            "Preference pair",
            preference_pair(PreferencePairProps::default().pairs(vec![PreferencePairItem {
                id: "study".into(),
                a: PreferenceImage {
                    image: sample().and_then(|r| r.image()),
                    alt: "Desert study".into(),
                },
                b: PreferenceImage {
                    image: sample().and_then(|r| r.image()),
                    alt: "Second view".into(),
                },
                prompt: Some("Evening color study".into()),
            }])),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the result.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "preference-pair-skip")?;
    s.frame("interaction")?;
    Ok(())
}
