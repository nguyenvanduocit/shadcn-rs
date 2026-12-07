//! Onboarding gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::shell::{OnboardingProps, OnboardingStep, OnboardingVariant, onboarding};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Render the onboarding example.
pub fn render() -> Element {
    page_frame(
        "Onboarding",
        "Guide a user through the first steps of a workspace.",
        [example(
            "Onboarding",
            onboarding(
                OnboardingProps::default()
                    .variant(OnboardingVariant::Inline)
                    .steps(vec![
                        OnboardingStep {
                            id: "welcome".into(),
                            title: "Welcome to your workspace".into(),
                            description: "Set up a project for your first chat.".into(),
                        },
                        OnboardingStep {
                            id: "ready".into(),
                            title: "Ready to chat".into(),
                            description: "Start a new conversation.".into(),
                        },
                    ]),
            ),
        )],
    )
    .into_element()
}

/// Exercise the example and capture both states.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "onboarding-next")?;
    s.frame("interaction")?;
    Ok(())
}
