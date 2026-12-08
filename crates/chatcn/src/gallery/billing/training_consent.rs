//! Training consent gallery.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::billing::{ConsentChoice, TrainingConsentProps, training_consent};
use crate::gallery::{example, page_frame};

/// Renders the example.
#[must_use]
pub fn render() -> Element {
    page_frame(
        "Training consent",
        "",
        [
            example(
                "Training consent",
                training_consent(
                    TrainingConsentProps::default()
                        .choices(vec![ConsentChoice {
                            id: "quality".to_owned(),
                            title: "Improve response quality".to_owned(),
                            description: "Share rated answers with the product team.".to_owned(),
                            ..ConsentChoice::default()
                        }])
                        .on_confirm(|_| {}),
                ),
            ),
            example(
                "Required and optional choices",
                training_consent(
                    TrainingConsentProps::default()
                        .choices(vec![
                            ConsentChoice {
                                id: "history".to_owned(),
                                title: "Keep chat history".to_owned(),
                                description: "Needed to show your previous conversations.".to_owned(),
                                required: true,
                                ..ConsentChoice::default()
                            },
                            ConsentChoice {
                                id: "training".to_owned(),
                                title: "Model improvement".to_owned(),
                                description: "Allow review of conversations you rate.".to_owned(),
                                detail: "You can turn this off in settings.".to_owned(),
                                ..ConsentChoice::default()
                            },
                        ])
                        .on_confirm(|_| {})
                        .on_later(|| {}),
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
