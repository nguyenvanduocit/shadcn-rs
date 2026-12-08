//! Capability card gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::billing::{Capability, CapabilityCardProps, capability_card};
use crate::gallery::{example, page_frame};

/// Renders the example.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Capability card",
        "",
        [
            example(
                "Capability card",
                capability_card(
                    CapabilityCardProps::default()
                        .subtitle("Answers questions about your books.".to_owned())
                        .can(vec![Capability {
                            id: "report".to_owned(),
                            title: "Draft a report".to_owned(),
                            ..Capability::default()
                        }]),
                ),
            ),
            example(
                "Scope and example prompts",
                capability_card(
                    CapabilityCardProps::default()
                        .title("Studio assistant".to_owned())
                        .can(vec![Capability {
                            id: "draft".to_owned(),
                            title: "Draft a release note".to_owned(),
                            detail: "Starts from the changes you provide.".to_owned(),
                            example: Some("Draft a release note from these changes".to_owned()),
                        }])
                        .cannot(vec![Capability {
                            id: "publish".to_owned(),
                            title: "Publish a release".to_owned(),
                            ..Capability::default()
                        }])
                        .on_try(|_| {}),
                ),
            ),
        ],
    )
    .into_element()
}

/// Captures the mounted state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    Ok(())
}
