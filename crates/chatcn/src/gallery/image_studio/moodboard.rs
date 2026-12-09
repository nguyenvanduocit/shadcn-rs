//! Moodboard gallery.

use super::b38_samples::sample;
use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{MoodboardItem, MoodboardProps, moodboard};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the moodboard example.
pub fn render() -> Element {
    page_frame(
        "Moodboard",
        "Rename and share a small board of images.",
        [example(
            "Moodboard",
            moodboard(
                MoodboardProps::default()
                    .default_name("Desert palette".into())
                    .default_items(vec![MoodboardItem {
                        id: "dunes".into(),
                        src: sample(),
                        alt: "Violet dunes".into(),
                        width: 64,
                        height: 48,
                    }]),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the new state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "moodboard-name")?;
    s.frame("interaction")?;
    Ok(())
}
