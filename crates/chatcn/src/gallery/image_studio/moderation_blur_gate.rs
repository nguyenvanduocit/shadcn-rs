//! Moderation blur gate gallery.

use super::b38_samples::sample;
use crate::gallery::{click_named, example, page_frame};
use crate::image_studio::{ModerationBlurGateProps, ModerationPolicy, moderation_blur_gate};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the moderation blur gate example.
pub fn render() -> Element {
    page_frame(
        "Moderation blur gate",
        "Confirm the reveal policy before mounting the image.",
        [example(
            "Moderation blur gate",
            moderation_blur_gate(
                ModerationBlurGateProps::default()
                    .src(sample())
                    .alt("A gated preview".to_owned())
                    .policy(ModerationPolicy::AgeGate),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture the new state.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "moderation-blur-gate-show")?;
    s.frame("interaction")?;
    Ok(())
}
