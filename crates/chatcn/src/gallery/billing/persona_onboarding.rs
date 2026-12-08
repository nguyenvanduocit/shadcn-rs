//! Persona onboarding gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::billing::{PersonaOnboardingProps, PersonaOption, PersonaPreview, PersonaQuestion, persona_onboarding};
use crate::gallery::{example, page_frame};

/// Renders the example.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Persona onboarding",
        "",
        [
            example(
                "Persona onboarding",
                persona_onboarding(PersonaOnboardingProps::default().questions(vec![PersonaQuestion {
                    id: "role".to_owned(),
                    title: "What are you working on?".to_owned(),
                    options: vec![PersonaOption {
                        value: "research".to_owned(),
                        label: "Research".to_owned(),
                    }],
                    ..PersonaQuestion::default()
                }])),
            ),
            example(
                "Tailored preview",
                persona_onboarding(
                    PersonaOnboardingProps::default()
                        .questions(vec![PersonaQuestion {
                            id: "job".to_owned(),
                            title: "What is your role?".to_owned(),
                            options: vec![PersonaOption {
                                value: "writer".to_owned(),
                                label: "Writer".to_owned(),
                            }],
                            ..PersonaQuestion::default()
                        }])
                        .default_value(std::collections::BTreeMap::from([(
                            "job".to_owned(),
                            vec!["writer".to_owned()],
                        )]))
                        .tailor(|_| PersonaPreview {
                            greeting: "Ready to work on your first draft?".to_owned(),
                            starters: vec!["Outline a newsletter".to_owned()],
                            ..PersonaPreview::default()
                        })
                        .on_done(|_, _| {}),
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
