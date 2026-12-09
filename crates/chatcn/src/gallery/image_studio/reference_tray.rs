//! Reference tray gallery.

use super::b38_samples::sample;
use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{ReferenceKind, ReferenceTrayProps, StudioReference, reference_tray};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the reference tray example.
pub fn render() -> Element {
    page_frame(
        "Reference tray",
        "Change the role and strength of an image reference.",
        [example(
            "Reference tray",
            reference_tray(ReferenceTrayProps::default().default_value(vec![StudioReference {
                id: "dunes".into(),
                src: sample(),
                alt: "Dunes".into(),
                kind: ReferenceKind::Style,
                weight: 75,
            }])),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the new state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "reference-tray-kind")?;
    s.frame("interaction")?;
    Ok(())
}
