//! Character sheet gallery.

use super::sample;
use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{CharacterSheetProps, CharacterView, character_sheet};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the character sheet example.
pub fn render() -> Element {
    page_frame(
        "Character sheet",
        "Pin reference views and track character consistency.",
        [example(
            "Character sheet",
            character_sheet(
                CharacterSheetProps::default()
                    .name("Mara".to_owned())
                    .views(vec![CharacterView {
                        id: "front".into(),
                        label: "Front".into(),
                        kind: "Angle".into(),
                        content: sample().and_then(|r| r.image()),
                        ..Default::default()
                    }])
                    .max_pinned(1)
                    .consistency(Some(0.89)),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the result.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "character-sheet-pin")?;
    s.frame("interaction")?;
    Ok(())
}
