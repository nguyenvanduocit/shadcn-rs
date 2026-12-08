//! Hero terminal agent gallery page.
use crate::gallery::{example, page_frame};
use crate::marketing::{HeroTerminalAgentProps, TerminalAgentBeat, TerminalAgentKind, hero_terminal_agent};
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

/// Build the page.
pub fn render() -> Element {
    page_frame(
        "Hero terminal agent",
        "Play a short session and skip to its result.",
        [
            example(
                "Demo",
                hero_terminal_agent(
                    HeroTerminalAgentProps::default()
                        .title("Find the flaky test.".to_owned())
                        .autoplay(false)
                        .height(180.0)
                        .session(vec![
                            TerminalAgentBeat {
                                kind: TerminalAgentKind::Command,
                                text: "cargo test parser".to_owned(),
                                delay: 200,
                            },
                            TerminalAgentBeat {
                                kind: TerminalAgentKind::Pass,
                                text: "Parser tests".to_owned(),
                                delay: 400,
                            },
                        ]),
                ),
            ),
            example(
                "Failed session",
                hero_terminal_agent(
                    HeroTerminalAgentProps::default()
                        .title("Find the mismatch.".to_owned())
                        .autoplay(false)
                        .speed(2.0)
                        .height(170.0)
                        .install(Some("agent --help".to_owned()))
                        .session(vec![TerminalAgentBeat {
                            kind: TerminalAgentKind::Fail,
                            text: "Expected three rows".to_owned(),
                            delay: 400,
                        }]),
                ),
            ),
        ],
    )
    .into_element()
}

/// Capture the demonstration.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    crate::gallery::click_named(s, "hero-terminal-agent-play")?;

    s.frame("playing")?;
    Ok(())
}
