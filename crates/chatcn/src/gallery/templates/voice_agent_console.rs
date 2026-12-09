//! Voice Agent Console gallery.

use crate::gallery::{click_named, example, page_frame};
use crate::templates::{ConsoleAgent, TemplateLayout, VoiceAgentConsoleProps, voice_agent_console};
use gui::{Element, IntoElement, Scenario, ScenarioError};

/// Build the interactive gallery example.
pub fn render() -> Element {
    page_frame(
        "Voice Agent Console",
        "Edit a draft agent, run a timed scripted call, and open the recording transcript for review.",
        [example(
            "Voice Agent Console",
            voice_agent_console(
                VoiceAgentConsoleProps::default()
                    .workspace("Support operations".into())
                    .agents(vec![
                        ConsoleAgent::default()
                            .id("support".into())
                            .name("Support assistant".into()),
                    ])
                    .layout(TemplateLayout::Desktop),
            ),
        )],
    )
    .into_element()
}

/// Exercise the gallery example in a scenario.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("draft")?;
    click_named(s, "voice-console-publish")?;
    s.frame("published")?;
    Ok(())
}
