//! Hero composer gallery page.
use crate::gallery::{example, page_frame};
use crate::marketing::{HeroComposerProps, hero_composer};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Hero composer",
        "Start with an example or write a new message.",
        [
            example(
                "Demo",
                hero_composer(
                    HeroComposerProps::default()
                        .title("Start with a question.".to_owned())
                        .examples(vec!["Summarize the handoff.".to_owned()])
                        .on_submit(|_| {}),
                ),
            ),
            example(
                "Submitting",
                hero_composer(
                    HeroComposerProps::default()
                        .title("Getting your workspace ready.".to_owned())
                        .default_value("Summarize today's notes.".to_owned())
                        .status(crate::composer::SendStatus::Submitting)
                        .models(vec![crate::composer::ModelOption::new(
                            "balanced", "Balanced", "default",
                        )]),
                ),
            ),
            example(
                "Disabled",
                hero_composer(
                    HeroComposerProps::default()
                        .title("Scheduled maintenance.".to_owned())
                        .placeholder("Try again shortly".to_owned())
                        .disabled(true)
                        .attachments(false),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the demonstration.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "hero-composer-example")?;

    s.frame("filled")?;
    Ok(())
}
