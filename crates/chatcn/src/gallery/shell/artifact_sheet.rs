//! Artifact sheet gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::shell::{ArtifactSheetProps, artifact_sheet};
use gui::{Element, IntoElement, Scenario, ScenarioError, text};

/// Render the artifact sheet example.
pub fn render() -> Element {
    page_frame(
        "Artifact sheet",
        "Inspect an artifact without leaving the conversation.",
        [example(
            "Artifact sheet",
            artifact_sheet(
                ArtifactSheetProps::default()
                    .default_open(true)
                    .title("Trip notes".to_owned())
                    .content(Some(text("Bring the route map.").into_element())),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture both states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "artifact-sheet-grabber")?;
    s.frame("interaction")?;
    Ok(())
}
