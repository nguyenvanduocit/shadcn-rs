//! Gallery for reference elements.
use crate::gallery::{click_named, example, page_frame};
use crate::video::{ReferenceElement, ReferenceElementsProps, ReferenceKind, reference_elements};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Render the page.
pub fn render() -> Element {
    page_frame(
        "Reference Elements",
        "A windowed reference library with shot selection and editable consistency tags.",
        [example(
            "Interactive preview",
            reference_elements(
                ReferenceElementsProps::default()
                    .elements(vec![
                        ReferenceElement::default().id("pilot".into()).name("Pilot".into()),
                        ReferenceElement::default()
                            .id("hangar".into())
                            .name("Hangar".into())
                            .kind(ReferenceKind::Scene),
                    ])
                    .max_selected(1),
            ),
        )],
    )
    .into_element()
}

/// Capture the initial state and exercise the main control.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("library")?;
    click_named(s, "reference-elements-use")?;
    s.frame("selected")?;
    Ok(())
}
