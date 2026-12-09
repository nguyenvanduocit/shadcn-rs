//! Provenance badge gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{ProvenanceBadgeProps, ProvenanceEntry, ProvenanceStatus, provenance_badge};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the provenance badge example.
pub fn render() -> Element {
    page_frame(
        "Provenance badge",
        "Inspect the issuer and credential history.",
        [example(
            "Provenance badge",
            provenance_badge(
                ProvenanceBadgeProps::default()
                    .status(ProvenanceStatus::Verified)
                    .issuer(Some("Studio".into()))
                    .history(vec![ProvenanceEntry {
                        id: "initial".into(),
                        action: "Generated".into(),
                        tool: "Studio".into(),
                        generative: true,
                        ..Default::default()
                    }]),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the new state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "provenance-badge-trigger")?;
    s.frame("interaction")?;
    Ok(())
}
